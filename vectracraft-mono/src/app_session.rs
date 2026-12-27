// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Framework-neutral VectraCraft desktop session model and artifact provenance boundary.
//!
//! Shared by the native GPUI desktop workstation (`apps/vectracraft-gpui`) and
//! headless/CLI callers. Contains zero UI framework types.
//!
//! Enforces the canonical VectraCraft invariants:
//! 1. Single-source five-stage pipeline: Dry -> Surgical (dry only) -> Mic -> Room -> Plugin.
//! 2. Source-free synthesis: Stages 1–5 never open or blend original PCM; stage bypass never
//!    substitutes original PCM.
//! 3. Immutable `Arc`-backed audio artifacts carrying sample rate, channel count, frame count,
//!    origin stage, SHA-256 digest, parent artifact ID, and effective config digest.
//! 4. Stale-completion rejection: async job results are validated against session ID, epoch,
//!    request sequence, expected parent artifact ID, and effective config before publication.
//! 5. Revision-bound dry listening review (`SC-GOV-04`): approval is bound to the exact dry
//!    SHA-256 and never carries over across source swaps, dry regenerations, region edits, or
//!    settings-only preset loads.
//! 6. Display-only state is strictly isolated from audio buffers and transport playback clocks.

use crate::capture::DryReviewStatus;
use crate::digest;
use crate::pipeline::{
    self, AtomicWavReceipt, PipelineRenderOutput, PipelineStageSummary, PluginSlotConfig,
    PostDryPipelineConfig,
};
use crate::region_edit::{DryRegionEdit, RegionEditOutput, RegionFixAction};
use crate::reperform::{self, Performance, SourceAnalysisCapability, VoicingControls};
use crate::studio_catalog::{
    mic_catalog, source_catalog, surface_catalog, MicEntry, RoomPreset, SourceEntry, StudioRig,
    SurfaceEntry, Unit,
};
use crate::visualization::FrequencyScale;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub type SessionId = u64;
pub type SessionEpoch = u64;
pub type ArtifactId = u64;

/// Maximum WAV duration permitted for interactive desktop import.
pub const MAX_IMPORT_SECONDS: u32 = 600;
/// Maximum excerpt duration processed by Stage 1 dry regeneration (matches `lib.rs`).
pub const MAX_REGEN_SECONDS: f64 = 30.0;
const MAX_HISTORY_DEPTH: usize = 64;
const MAX_HISTORY_UNIQUE_DRY_BUFFERS: usize = 8;
const MAX_HISTORY_AUDIO_BYTES: usize = 128 * 1024 * 1024;

/// Compute deterministic SHA-256 hex digest of an `f32` PCM slice (little-endian IEEE 754).
pub fn sha256_f32_slice(samples: &[f32]) -> String {
    let mut bytes = Vec::with_capacity(samples.len().saturating_mul(4));
    for &s in samples {
        bytes.extend_from_slice(&s.to_le_bytes());
    }
    digest::sha256(&bytes)
}

/// Compute a deterministic digest for any serializable configuration value.
pub fn config_digest<T: Serialize>(value: &T) -> String {
    match serde_json::to_vec(value) {
        Ok(bytes) => digest::sha256(&bytes),
        Err(_) => "unserializable-config".to_owned(),
    }
}

/// Origin stage for an immutable audio artifact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioOrigin {
    OriginalSource,
    Stage1Dry,
    Stage2SurgicalDry,
    PostDryCapture,
}

impl AudioOrigin {
    pub const fn label(self) -> &'static str {
        match self {
            Self::OriginalSource => "Original Reference",
            Self::Stage1Dry => "Stage 1 Dry",
            Self::Stage2SurgicalDry => "Stage 2 Surgical Dry",
            Self::PostDryCapture => "Post-Dry Capture (Stages 3-5)",
        }
    }
}

/// Immutable `Arc`-backed audio buffer with explicit provenance and content identity.
#[derive(Clone, Debug)]
pub struct AudioArtifact {
    pub id: ArtifactId,
    pub origin: AudioOrigin,
    pub sample_rate: u32,
    pub channels: u16,
    pub frames: usize,
    pub sha256: String,
    pub parent_id: Option<ArtifactId>,
    pub config_digest: String,
    pub samples: Arc<[f32]>,
}

impl AudioArtifact {
    /// Construct a validated mono `AudioArtifact`.
    pub fn new_mono(
        id: ArtifactId,
        origin: AudioOrigin,
        sample_rate: u32,
        samples: Vec<f32>,
        parent_id: Option<ArtifactId>,
        config_digest: String,
    ) -> Result<Self, String> {
        if !(8_000..=96_000).contains(&sample_rate) {
            return Err(format!(
                "Unsupported sample rate {sample_rate} Hz (expected 8,000-96,000 Hz)"
            ));
        }
        if samples.is_empty() {
            return Err("Audio artifact cannot be empty".to_owned());
        }
        if samples.iter().any(|v| !v.is_finite()) {
            return Err("Audio artifact contains non-finite samples".to_owned());
        }
        let frames = samples.len();
        let sha256 = sha256_f32_slice(&samples);
        Ok(Self {
            id,
            origin,
            sample_rate,
            channels: 1,
            frames,
            sha256,
            parent_id,
            config_digest,
            samples: Arc::from(samples),
        })
    }

    pub fn duration_s(&self) -> f64 {
        self.frames as f64 / f64::from(self.sample_rate.max(1))
    }

    /// Rebind session-local provenance metadata on an already-validated, pre-hashed artifact
    /// without re-cloning or re-hashing the underlying `Arc<[f32]>` PCM buffer (`A13`).
    pub(crate) fn rebind_provenance(
        mut self,
        id: ArtifactId,
        origin: AudioOrigin,
        parent_id: Option<ArtifactId>,
        config_digest: String,
    ) -> Self {
        self.id = id;
        self.origin = origin;
        self.parent_id = parent_id;
        self.config_digest = config_digest;
        self
    }
}

/// Upper byte bound for a single imported WAV file (600 s * 96 kHz * stereo * f32 = ~461 MiB + header headroom).
const MAX_IMPORT_FILE_BYTES: u64 = 512 * 1024 * 1024;

/// Rich automatic file and acoustic inspection summary computed on WAV import.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportInspectionSummary {
    pub file_name: String,
    pub sha256: String,
    pub sample_rate: u32,
    pub nyquist_hz: f64,
    pub original_channels: u16,
    pub bits_per_sample: u16,
    pub sample_format_label: String,
    pub frames: usize,
    pub duration_s: f64,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub dc_offset: f64,
    pub headroom_db: f64,
    pub crest_db: f64,
    pub zero_crossing_hz: f64,
    pub character_hint: String,
    pub uncertainty_note: String,
    /// Explicit channel basis qualification so downmixed stereo/multichannel peak/RMS are never
    /// misstated as per-channel multichannel measurements (`Priority 6.1`).
    #[serde(default = "default_measurement_channel_basis")]
    pub measurement_channel_basis: String,
}

fn default_measurement_channel_basis() -> String {
    "mono working buffer".to_owned()
}

/// Compute deterministic acoustic and metadata summary for an imported `AudioArtifact`.
pub fn compute_import_inspection(
    file_name: &str,
    artifact: &AudioArtifact,
    original_channels: u16,
    bits_per_sample: u16,
    sample_format_label: &str,
) -> ImportInspectionSummary {
    let n = artifact.samples.len().max(1);
    let mut peak = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut sum = 0.0_f64;
    let mut zc = 0_usize;
    let mut prev = 0.0_f32;
    for (idx, &s) in artifact.samples.iter().enumerate() {
        let vf = f64::from(s);
        let a = vf.abs();
        if a > peak {
            peak = a;
        }
        sum_sq += vf * vf;
        sum += vf;
        if idx > 0 && ((s >= 0.0 && prev < 0.0) || (s < 0.0 && prev >= 0.0)) {
            zc += 1;
        }
        prev = s;
    }
    let rms = (sum_sq / n as f64).sqrt();
    let dc_offset = sum / n as f64;
    let peak_dbfs = if peak > 1e-12 {
        (20.0 * peak.log10()).max(-140.0)
    } else {
        -140.0
    };
    let rms_dbfs = if rms > 1e-12 {
        (20.0 * rms.log10()).max(-140.0)
    } else {
        -140.0
    };
    let headroom_db = (-peak_dbfs).max(-24.0);
    let crest_db = (peak_dbfs - rms_dbfs).max(0.0);
    let dur = artifact.duration_s().max(1e-6);
    let zc_hz = (zc as f64) / (2.0 * dur);
    let character_hint = if rms_dbfs < -65.0 {
        "Near-silent / room tone".to_owned()
    } else if crest_db > 19.0 && zc_hz > 1600.0 {
        "Transient-rich / percussive or bright pluck".to_owned()
    } else if zc_hz < 170.0 {
        "Low-register harmonic (bass / cello / low brass range)".to_owned()
    } else if zc_hz < 680.0 {
        "Mid-register harmonic (voice / guitar / reed range)".to_owned()
    } else if zc_hz < 2200.0 {
        "Upper-register harmonic (violin / flute / high voice range)".to_owned()
    } else {
        "Bright / broadband acoustic content".to_owned()
    };
    let clean_ch = original_channels.max(1);
    let measurement_channel_basis = if clean_ch == 1 {
        "native 1-ch mono".to_owned()
    } else {
        format!("mono-downmix from {clean_ch}-ch source (not per-channel multichannel peak/RMS)")
    };
    ImportInspectionSummary {
        file_name: file_name.to_owned(),
        sha256: artifact.sha256.clone(),
        sample_rate: artifact.sample_rate,
        nyquist_hz: f64::from(artifact.sample_rate) * 0.5,
        original_channels: clean_ch,
        bits_per_sample,
        sample_format_label: sample_format_label.to_owned(),
        frames: artifact.frames,
        duration_s: artifact.duration_s(),
        peak_dbfs,
        rms_dbfs,
        dc_offset,
        headroom_db,
        crest_db,
        zero_crossing_hz: zc_hz,
        character_hint,
        uncertainty_note: "Loose acoustic hint only (uncertain zero-crossing/crest heuristic; engineer selects source profile)".to_owned(),
        measurement_channel_basis,
    }
}

/// Load and validate a local WAV file into an immutable `AudioArtifact` plus rich header/level inspection.
pub fn load_validated_wav_artifact_with_inspection(
    path: &Path,
    artifact_id: ArtifactId,
) -> Result<(AudioArtifact, String, ImportInspectionSummary), String> {
    if path.to_string_lossy().chars().any(|c| c.is_control()) {
        return Err("Invalid WAV path containing control characters".to_owned());
    }
    let meta =
        std::fs::metadata(path).map_err(|e| format!("Failed to inspect WAV file metadata: {e}"))?;
    if !meta.is_file() {
        return Err("WAV path must refer to a regular file".to_owned());
    }
    if meta.len() < 44 || meta.len() > MAX_IMPORT_FILE_BYTES {
        return Err("WAV file size is outside supported bounds (44 bytes to 512 MiB)".to_owned());
    }

    let mut reader =
        hound::WavReader::open(path).map_err(|e| format!("Failed to open WAV: {e}"))?;
    let spec = reader.spec();
    let initial_cap = crate::validate_wav_spec(spec, reader.duration(), MAX_IMPORT_SECONDS, true)
        .map_err(|e| format!("{e}"))?;
    let max_frames = spec.sample_rate as usize * MAX_IMPORT_SECONDS as usize;
    let channels = spec.channels as usize;
    let mut mono = Vec::with_capacity(initial_cap.min(max_frames));
    let sample_format_label = match spec.sample_format {
        hound::SampleFormat::Float => format!("{}-bit IEEE Float", spec.bits_per_sample),
        hound::SampleFormat::Int => format!("{}-bit PCM Int", spec.bits_per_sample),
    };

    match spec.sample_format {
        hound::SampleFormat::Float => {
            let mut iter = reader.samples::<f32>();
            if channels == 1 {
                for s in iter {
                    if mono.len() >= max_frames {
                        return Err(format!(
                            "WAV exceeds maximum duration of {MAX_IMPORT_SECONDS} seconds"
                        ));
                    }
                    mono.push(s.map_err(|e| format!("WAV decode error: {e}"))?);
                }
            } else {
                while let Some(first) = iter.next() {
                    if mono.len() >= max_frames {
                        return Err(format!(
                            "WAV exceeds maximum duration of {MAX_IMPORT_SECONDS} seconds"
                        ));
                    }
                    let mut sum = f64::from(first.map_err(|e| format!("WAV decode error: {e}"))?);
                    let mut count = 1_usize;
                    for _ in 1..channels {
                        if let Some(ch) = iter
                            .next()
                            .transpose()
                            .map_err(|e| format!("WAV decode error: {e}"))?
                        {
                            sum += f64::from(ch);
                            count += 1;
                        }
                    }
                    mono.push((sum / (count as f64)) as f32);
                }
            }
        }
        hound::SampleFormat::Int => {
            let scale = 2_f64.powi(i32::from(spec.bits_per_sample) - 1);
            let mut iter = reader.samples::<i32>();
            if channels == 1 {
                for s in iter {
                    if mono.len() >= max_frames {
                        return Err(format!(
                            "WAV exceeds maximum duration of {MAX_IMPORT_SECONDS} seconds"
                        ));
                    }
                    let v = s.map_err(|e| format!("WAV decode error: {e}"))?;
                    mono.push((f64::from(v) / scale) as f32);
                }
            } else {
                while let Some(first) = iter.next() {
                    if mono.len() >= max_frames {
                        return Err(format!(
                            "WAV exceeds maximum duration of {MAX_IMPORT_SECONDS} seconds"
                        ));
                    }
                    let mut sum =
                        f64::from(first.map_err(|e| format!("WAV decode error: {e}"))?) / scale;
                    let mut count = 1_usize;
                    for _ in 1..channels {
                        if let Some(ch) = iter
                            .next()
                            .transpose()
                            .map_err(|e| format!("WAV decode error: {e}"))?
                        {
                            sum += f64::from(ch) / scale;
                            count += 1;
                        }
                    }
                    mono.push((sum / (count as f64)) as f32);
                }
            }
        }
    }

    if mono.is_empty() || mono.iter().any(|v| !v.is_finite() || v.abs() > 4.0) {
        return Err("Invalid or out-of-range WAV samples".to_owned());
    }

    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("source.wav")
        .to_owned();
    let cfg_hash = digest::sha256(
        format!("import:{}:{}ch:{}hz", name, spec.channels, spec.sample_rate).as_bytes(),
    );
    let artifact = AudioArtifact::new_mono(
        artifact_id,
        AudioOrigin::OriginalSource,
        spec.sample_rate,
        mono,
        None,
        cfg_hash,
    )?;
    let inspection = compute_import_inspection(
        &name,
        &artifact,
        spec.channels,
        spec.bits_per_sample,
        &sample_format_label,
    );
    Ok((artifact, name, inspection))
}

/// Load and validate a local WAV file into an immutable `AudioArtifact` without modifying disk.
/// Supports mono or stereo (downmixed to mono with equal 0.5 weights) at 8-96 kHz up to 600 s.
pub fn load_validated_wav_artifact(
    path: &Path,
    artifact_id: ArtifactId,
) -> Result<(AudioArtifact, String), String> {
    let (artifact, name, _) = load_validated_wav_artifact_with_inspection(path, artifact_id)?;
    Ok((artifact, name))
}

/// Five-criterion human listening checklist for Stage 1/2 dry review (`SC-GOV-04`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryReviewChecklist {
    pub rhythm: bool,
    pub phrasing: bool,
    pub dynamics: bool,
    pub sustain: bool,
    pub artifact_free: bool,
}

impl DryReviewChecklist {
    pub fn passed_count(&self) -> usize {
        [
            self.rhythm,
            self.phrasing,
            self.dynamics,
            self.sustain,
            self.artifact_free,
        ]
        .into_iter()
        .filter(|&v| v)
        .count()
    }

    pub fn all_passed(&self) -> bool {
        self.passed_count() == 5
    }
}

/// Revision-bound dry listening review record (`SC-GOV-04`).
/// Approval is valid ONLY when `approved_dry_sha256` matches the active dry artifact's SHA-256.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryReviewRecord {
    pub checklist: DryReviewChecklist,
    pub approved_dry_sha256: Option<String>,
}

impl DryReviewRecord {
    pub fn status_for(&self, current_dry_sha256: Option<&str>) -> DryReviewStatus {
        match (current_dry_sha256, self.approved_dry_sha256.as_deref()) {
            (Some(cur), Some(approved)) if cur == approved && self.checklist.all_passed() => {
                DryReviewStatus::ApprovedByHuman
            }
            _ => DryReviewStatus::NotReviewed,
        }
    }

    pub fn is_candidate_ready(&self, current_dry_sha256: Option<&str>) -> bool {
        self.status_for(current_dry_sha256) == DryReviewStatus::ApprovedByHuman
    }

    pub fn update_checklist(
        &mut self,
        checklist: DryReviewChecklist,
        current_dry_sha256: Option<&str>,
    ) {
        self.checklist = checklist;
        self.approved_dry_sha256 = if checklist.all_passed() {
            current_dry_sha256.map(ToOwned::to_owned)
        } else {
            None
        };
    }

    pub fn clear(&mut self) {
        self.checklist = DryReviewChecklist::default();
        self.approved_dry_sha256 = None;
    }
}

/// Explicit target selection for atomic WAV export.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportTarget {
    Dry,
    CurrentCapture,
}

/// Distinguishes settings-only presets from full sessions with verified audio provenance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveKind {
    SettingsPreset,
    FullSession,
}

/// Sampled screen-exact cubic Bezier pitch spine polyline, anchor knots, and selection flag:
/// `(polyline_time_hz, anchor_knots_time_hz, is_selected_note)`.
pub type BezierPitchStroke = (Vec<(f64, f32)>, Vec<(f64, f32)>, bool);

/// Editable Bezier pitch spine anchor knot on the spectrogram canvas:
/// `(note_idx, knot_idx, time_s, hz, is_selected_note)`.
pub type EditableBezierPitchKnot = (usize, usize, f64, f32, bool);

/// Editable 2-D cubic Bezier tangent control handle for the selected note's pitch spine:
/// `(note_idx, knot_idx, is_out_handle, anchor_time_s, anchor_hz, handle_time_s, handle_hz)`.
pub type EditableBezierPitchHandle = (usize, usize, bool, f64, f32, f64, f32);

/// Snap an arbitrary positive frequency `hz` to the nearest 12-TET equal-temperament semitone
/// (`A4 = 440.0 Hz`, MIDI note `69`), returning `(snapped_hz, midi_note_u8)`.
pub fn snap_hz_to_nearest_equal_temperament(hz: f64) -> (f64, u8) {
    if !hz.is_finite() || hz <= 0.0 {
        return (440.0, 69);
    }
    let clamped = hz.clamp(8.175_798_915_6, 12_543.853_951_4);
    let midi_f = 69.0 + 12.0 * (clamped / 440.0).log2();
    let midi_clamped = midi_f.round().clamp(0.0, 127.0) as u8;
    let snapped_hz = 440.0 * 2.0_f64.powf((f64::from(midi_clamped) - 69.0) / 12.0);
    (snapped_hz, midi_clamped)
}

/// Format a standard MIDI note number (`0..=127`) as an scientific pitch label (e.g. `69 -> "A4"`).
pub fn midi_note_label(midi: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let pitch_class = usize::from(midi % 12);
    let octave = i32::from(midi / 12) - 1;
    format!("{}{octave}", NAMES[pitch_class])
}

mod export_and_persistence;
mod hdr_and_bezier;
mod jobs_and_refinements;
mod presets_and_project_io;
mod session_controls_and_pins;
use self::presets_and_project_io::{
    sanitize_realtime_sliders, validate_preset_prior_and_hdr,
    validate_preset_selection_and_region_draft, validate_preset_sliders_and_pins,
};
pub use self::presets_and_project_io::{
    LoadedNativeProject, NativeProjectManifest, NativeProjectSaveSpec, SessionPresetFile,
};

/// Receipt returned after an atomic WAV export.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportReceiptInfo {
    pub target: ExportTarget,
    pub artifact_id: ArtifactId,
    pub artifact_sha256: String,
    pub wav: AtomicWavReceipt,
    pub path: PathBuf,
}

/// Summary of the most recent Stage 2 surgical region edit.
#[derive(Clone, Debug)]
pub struct RegionEditSummary {
    pub start_sample: usize,
    pub end_sample: usize,
    pub affected_notes: usize,
    pub effective_action: RegionFixAction,
    pub unresolved_note: Option<String>,
    pub outside_bit_identical: bool,
}

/// Guard binding every asynchronous job completion to the exact session/epoch/parent/config
/// that initiated it. Validated at the publication boundary before mutating `AppSession`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionGuard {
    pub session_id: SessionId,
    pub epoch: SessionEpoch,
    pub request_seq: u64,
    pub expected_parent_id: Option<ArtifactId>,
    pub config_digest: String,
}

/// Reason a stale or mismatched async completion was rejected prior to publication.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StaleCompletionError {
    SessionMismatch {
        expected: SessionId,
        got: SessionId,
    },
    EpochMismatch {
        expected: SessionEpoch,
        got: SessionEpoch,
    },
    SupersededRequest {
        latest: u64,
        got: u64,
    },
    ParentMismatch {
        expected: Option<ArtifactId>,
        got: Option<ArtifactId>,
    },
    ConfigChanged {
        expected: String,
        got: String,
    },
    InvalidArtifact(String),
}

impl std::fmt::Display for StaleCompletionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SessionMismatch { expected, got } => {
                write!(f, "Stale result from session {got} (active {expected})")
            }
            Self::EpochMismatch { expected, got } => {
                write!(f, "Stale result from epoch {got} (active {expected})")
            }
            Self::SupersededRequest { latest, got } => {
                write!(f, "Superseded job sequence {got} (latest {latest})")
            }
            Self::ParentMismatch { expected, got } => {
                write!(
                    f,
                    "Parent artifact changed (expected {expected:?}, got {got:?})"
                )
            }
            Self::ConfigChanged { .. } => {
                write!(f, "Stage configuration changed before completion")
            }
            Self::InvalidArtifact(msg) => write!(f, "Invalid audio result: {msg}"),
        }
    }
}

impl std::error::Error for StaleCompletionError {}

/// Immutable snapshot of all inputs required to execute Stage 1 dry regeneration off-thread.
/// When `existing_evidence` is `Some`, rendering-only changes (such as voicing updates)
/// synthesize strictly from the existing immutable evidence packet without reanalyzing original PCM.
#[derive(Clone)]
pub struct DryJobSpec {
    pub guard: CompletionGuard,
    pub source_samples: Arc<[f32]>,
    pub sample_rate: u32,
    pub excerpt_span: [usize; 2],
    pub source_entry: SourceEntry,
    pub voicing: VoicingControls,
    pub existing_evidence: Option<Arc<Performance>>,
    pub render_instructions: Option<Arc<reperform::DryRenderInstructions>>,
}

/// Non-destructive anchor-locked vector healing pin displayed on the GPUI canvas (`Law 30`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VectorRegionPin {
    pub pin_id: String,
    pub start_s: f64,
    pub end_s: f64,
    pub min_hz: Option<f64>,
    pub max_hz: Option<f64>,
    pub action: RegionFixAction,
    pub pass_step: u8,
    pub strength: f64,
}

fn build_quick_visual_pyramid(
    samples: &[f32],
) -> crate::book_priors::hdr_solid_pipeline::VisualBloomEnvelopePyramid {
    use crate::book_priors::hdr_solid_pipeline::{
        VisualBloomColumn, VisualBloomEnvelopePyramid, VISUAL_BLOOM_COLUMNS,
    };
    let n_len = samples.len();
    if n_len == 0 {
        return VisualBloomEnvelopePyramid::default();
    }
    let mut columns = vec![VisualBloomColumn::default(); VISUAL_BLOOM_COLUMNS];
    let n_u128 = n_len as u128;
    let cols_u128 = VISUAL_BLOOM_COLUMNS as u128;
    for (col_idx, slot) in columns.iter_mut().enumerate() {
        let i0 = ((col_idx as u128 * n_u128) / cols_u128) as usize;
        let i1 = ((((col_idx + 1) as u128 * n_u128) / cols_u128) as usize)
            .max(i0.saturating_add(1))
            .min(n_len);
        let mut pk = 0.0_f32;
        let mut diff_pk = 0.0_f32;
        for idx in i0..i1 {
            let cur = if samples[idx].is_finite() {
                samples[idx]
            } else {
                0.0
            };
            pk = pk.max(cur.abs());
            if idx > 0 {
                let prev = if samples[idx - 1].is_finite() {
                    samples[idx - 1]
                } else {
                    0.0
                };
                diff_pk = diff_pk.max((cur - prev).abs());
            }
        }
        *slot = VisualBloomColumn {
            dry_peak: pk,
            halo_peak: pk * 0.08,
            pluck_peak: (diff_pk * 0.65).min(pk),
            wood_bloom_peak: pk * 0.48,
            stage_depth_peak: pk * 0.36,
            removed_air_peak: pk * 0.04,
        };
    }
    VisualBloomEnvelopePyramid { columns }
}

fn apply_zero_phase_rbj_bandpass(samples: &[f32], rate: u32, min_hz: f64, max_hz: f64) -> Vec<f32> {
    if samples.is_empty() || rate == 0 {
        return Vec::new();
    }
    if !min_hz.is_finite() || !max_hz.is_finite() || rate < 100 {
        return samples.to_vec();
    }
    let nyq = (f64::from(rate) * 0.48).max(40.0);
    let flo = min_hz.min(max_hz).clamp(20.0, nyq - 1.0);
    let fhi = max_hz.max(min_hz).clamp(flo + 1.0, nyq);
    let f0 = (flo * fhi).sqrt().clamp(20.0, nyq);
    let bw_oct = (fhi / flo).log2().max(0.15);
    let w0 = std::f64::consts::TAU * f0 / f64::from(rate);
    let sin_w0 = w0.sin();
    let cos_w0 = w0.cos();
    let alpha = if sin_w0.abs() > 1.0e-9 {
        let sinh_arg = (std::f64::consts::LN_2 * 0.5 * bw_oct * w0 / sin_w0).clamp(-20.0, 20.0);
        let a = sin_w0 * sinh_arg.sinh();
        if a.is_finite() {
            a
        } else {
            0.0
        }
    } else {
        0.0
    };
    let a0 = 1.0 + alpha;
    let b0 = alpha / a0;
    let b2 = -alpha / a0;
    let a1 = (-2.0 * cos_w0) / a0;
    let a2 = (1.0 - alpha) / a0;

    let run_pass = |input: &[f32]| -> Vec<f32> {
        let mut out = Vec::with_capacity(input.len());
        let (mut x1, mut x2, mut y1, mut y2) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        for &s in input {
            let x0 = if s.is_finite() { f64::from(s) } else { 0.0 };
            let y0 = b0 * x0 + b2 * x2 - a1 * y1 - a2 * y2;
            x2 = x1;
            x1 = x0;
            y2 = y1;
            y1 = y0;
            out.push(y0 as f32);
        }
        out
    };
    let mut fwd = run_pass(samples);
    fwd.reverse();
    let mut rev = run_pass(&fwd);
    rev.reverse();
    rev
}

fn region_pin_overlaps_60pct(
    pin: &VectorRegionPin,
    start_s: f64,
    end_s: f64,
    min_hz: Option<f64>,
    max_hz: Option<f64>,
) -> bool {
    let s0 = start_s.min(end_s);
    let s1 = end_s.max(start_s);
    let p0 = pin.start_s.min(pin.end_s);
    let p1 = pin.end_s.max(pin.start_s);
    let inter = (s1.min(p1) - s0.max(p0)).max(0.0);
    let span = (s1 - s0).max(p1 - p0).max(1.0e-6);
    if inter / span <= 0.60 {
        return false;
    }
    match ((min_hz, max_hz), (pin.min_hz, pin.max_hz)) {
        ((None, None), (None, None)) => true,
        ((Some(alo), Some(ahi)), (Some(blo), Some(bhi))) => {
            let flo_a = alo.min(ahi).max(1.0);
            let fhi_a = ahi.max(alo).max(flo_a + 1.0);
            let flo_b = blo.min(bhi).max(1.0);
            let fhi_b = bhi.max(blo).max(flo_b + 1.0);
            let log_inter = (fhi_a.ln().min(fhi_b.ln()) - flo_a.ln().max(flo_b.ln())).max(0.0);
            let log_span = (fhi_a.ln() - flo_a.ln())
                .max(fhi_b.ln() - flo_b.ln())
                .max(1.0e-4);
            log_inter / log_span > 0.50
        }
        _ => false,
    }
}

/// Immutable snapshot of all inputs required to execute Stage 2 surgical region editing off-thread.
/// Note: strictly receives the cached dry artifact and performance cues, NEVER original PCM.
#[derive(Clone)]
pub struct RegionEditJobSpec {
    pub guard: CompletionGuard,
    pub dry_samples: Arc<[f32]>,
    pub anchor_dry_samples: Option<Arc<[f32]>>,
    pub performance: Arc<Performance>,
    pub source_entry: SourceEntry,
    pub voicing: VoicingControls,
    pub edit: DryRegionEdit,
}

/// Immutable snapshot of all inputs required to execute Stages 3-5 post-dry capture off-thread.
/// Strictly receives the cached dry artifact, NEVER original PCM.
#[derive(Clone)]
pub struct PostDryJobSpec {
    pub guard: CompletionGuard,
    pub dry_samples: Arc<[f32]>,
    pub sample_rate: u32,
    pub config: PostDryPipelineConfig,
    pub sources: Arc<[SourceEntry]>,
    pub mics: Arc<[MicEntry]>,
    pub surfaces: Arc<[SurfaceEntry]>,
    /// Optional Laws 25-28 pure-mono Acoustic HDR Solidifier (`(book_prior_id, grading_controls)`).
    pub hdr_solid: Option<(String, crate::book_priors::HdrSolidGradingControls)>,
}

/// Which buffer is currently selected for display/auditioning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayTake {
    Original,
    Dry,
    CandidatePreview,
    Capture,
}

impl DisplayTake {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Dry => "Dry",
            Self::CandidatePreview => "Candidate Preview",
            Self::Capture => "Capture",
        }
    }
}

/// Display-only UI state strictly isolated from audio buffers and transport clocks.
/// Changing any field here NEVER alters audio artifacts, `SessionEpoch`, or playback time.
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayState {
    pub take: DisplayTake,
    pub view_range: [f64; 2],
    pub display_max_hz: f32,
    pub show_waveform: bool,
    pub show_spectrogram: bool,
    pub wave_spec_blend: f32,
    pub spectrum_floor_db: f32,
    pub compare_original_and_dry: bool,
    pub show_overview_bar: bool,
    pub show_piano_roll_overlay: bool,
    pub show_bezier_pitch_overlay: bool,
    pub unit: Unit,
    pub scale: FrequencyScale,
    pub color_map: crate::visualization::SpectrogramColorMap,
    pub spec_resolution: crate::visualization::SpectrogramResolution,
}

impl Default for DisplayState {
    fn default() -> Self {
        Self {
            take: DisplayTake::Original,
            view_range: [0.0, 1.0],
            display_max_hz: 12_000.0,
            show_waveform: true,
            show_spectrogram: true,
            wave_spec_blend: 0.36,
            spectrum_floor_db: -90.0,
            compare_original_and_dry: false,
            show_overview_bar: true,
            show_piano_roll_overlay: false,
            show_bezier_pitch_overlay: false,
            unit: Unit::Feet,
            scale: FrequencyScale::Linear,
            color_map: crate::visualization::SpectrogramColorMap::SpectraDark,
            spec_resolution: crate::visualization::SpectrogramResolution::Balanced,
        }
    }
}

/// Immutable Stage 1 producing configuration attached to a dry artifact (and inherited by Stage 2 edits).
#[derive(Clone, Debug, PartialEq)]
pub struct DryProducingConfig {
    pub source_idx: usize,
    pub source_id: String,
    pub voicing: VoicingControls,
    pub config_digest: String,
}

/// Uncommitted Stage 1 candidate preview artifact held transactionally outside `session.dry`
/// and `SessionHistory` until the engineer explicitly clicks `Apply` or `Cancel`.
#[derive(Clone)]
pub struct CandidateDryPreview {
    pub artifact: Arc<AudioArtifact>,
    pub performance: Arc<Performance>,
    pub evidence_sha256: String,
    pub evidence_capability: SourceAnalysisCapability,
    pub excerpt_span: [usize; 2],
    pub source_idx: usize,
    pub source_id: String,
    pub voicing: VoicingControls,
    pub render_instructions: Option<Arc<reperform::DryRenderInstructions>>,
    pub note_summaries: Arc<[reperform::NoteSummaryReport]>,
    pub config_digest: String,
}

/// Copy-on-write reversible snapshot for actual-audio Undo/Redo.
#[derive(Clone)]
pub struct SessionSnapshot {
    pub selected_source_idx: usize,
    pub book_prior_override_idx: Option<usize>,
    pub voicing: VoicingControls,
    pub mic_enabled: bool,
    pub preamp_drive: f64,
    pub room_enabled: bool,
    pub rig: StudioRig,
    pub plugin_slot: PluginSlotConfig,
    pub hdr_solid_enabled: bool,
    pub hdr_solid_controls: crate::book_priors::HdrSolidGradingControls,
    pub last_hdr_solid_telemetry: Option<crate::book_priors::HdrSolidTelemetry>,
    pub locked_vector_anchor_dry: Option<Arc<AudioArtifact>>,
    pub unmixed_vector_basis_dry: Option<Arc<AudioArtifact>>,
    pub cached_hdr_stems: Option<Arc<crate::book_priors::hdr_solid_pipeline::CachedHdrVectorStems>>,
    pub cached_hdr_stems_basis_id: Option<ArtifactId>,
    pub cached_hdr_stems_basis_sha256: Option<String>,
    pub realtime_sliders: crate::book_priors::hdr_solid_pipeline::RealtimeSliderParams,
    pub vector_region_pins: Vec<VectorRegionPin>,
    pub selection: Option<[f64; 2]>,
    pub marquee_hz: Option<[f64; 2]>,
    pub region_edit_draft: DryRegionEdit,
    pub dry: Option<Arc<AudioArtifact>>,
    pub dry_producing_config: Option<DryProducingConfig>,
    pub dry_excerpt_span: Option<[usize; 2]>,
    pub performance: Option<Arc<Performance>>,
    pub render_instructions: Option<Arc<reperform::DryRenderInstructions>>,
    pub note_summaries: Arc<[reperform::NoteSummaryReport]>,
    pub evidence_sha256: Option<String>,
    pub evidence_capability: Option<SourceAnalysisCapability>,
    pub capture: Option<Arc<AudioArtifact>>,
    pub capture_producing_config: Option<PostDryPipelineConfig>,
    pub capture_summary: Option<PipelineStageSummary>,
    pub capture_stale: bool,
    pub dry_review: DryReviewRecord,
}

impl PartialEq for SessionSnapshot {
    fn eq(&self, other: &Self) -> bool {
        let dry_same = match (&self.dry, &other.dry) {
            (None, None) => true,
            (Some(a), Some(b)) => a.id == b.id && a.sha256 == b.sha256,
            _ => false,
        };
        let anchor_same = match (
            &self.locked_vector_anchor_dry,
            &other.locked_vector_anchor_dry,
        ) {
            (None, None) => true,
            (Some(a), Some(b)) => a.id == b.id && a.sha256 == b.sha256,
            _ => false,
        };
        let unmixed_basis_same = match (
            &self.unmixed_vector_basis_dry,
            &other.unmixed_vector_basis_dry,
        ) {
            (None, None) => true,
            (Some(a), Some(b)) => a.id == b.id && a.sha256 == b.sha256,
            _ => false,
        };
        let cap_same = match (&self.capture, &other.capture) {
            (None, None) => true,
            (Some(a), Some(b)) => a.id == b.id && a.sha256 == b.sha256,
            _ => false,
        };
        self.selected_source_idx == other.selected_source_idx
            && self.book_prior_override_idx == other.book_prior_override_idx
            && self.voicing == other.voicing
            && self.mic_enabled == other.mic_enabled
            && (self.preamp_drive - other.preamp_drive).abs() < 1e-9
            && self.room_enabled == other.room_enabled
            && self.rig == other.rig
            && self.plugin_slot == other.plugin_slot
            && self.hdr_solid_enabled == other.hdr_solid_enabled
            && self.hdr_solid_controls == other.hdr_solid_controls
            && anchor_same
            && unmixed_basis_same
            && self.realtime_sliders == other.realtime_sliders
            && self.vector_region_pins == other.vector_region_pins
            && self.selection == other.selection
            && self.marquee_hz == other.marquee_hz
            && self.region_edit_draft == other.region_edit_draft
            && dry_same
            && self.render_instructions == other.render_instructions
            && self.evidence_sha256 == other.evidence_sha256
            && cap_same
            && self.capture_stale == other.capture_stale
            && self.dry_review == other.dry_review
    }
}

/// Bounded copy-on-write Undo/Redo stack capping both unique dry buffers and memory bytes.
pub struct SessionHistory {
    past: Vec<SessionSnapshot>,
    future: Vec<SessionSnapshot>,
    max_depth: usize,
    max_unique_dry: usize,
    max_audio_bytes: usize,
}

impl Default for SessionHistory {
    fn default() -> Self {
        Self {
            past: Vec::new(),
            future: Vec::new(),
            max_depth: MAX_HISTORY_DEPTH,
            max_unique_dry: MAX_HISTORY_UNIQUE_DRY_BUFFERS,
            max_audio_bytes: MAX_HISTORY_AUDIO_BYTES,
        }
    }
}

impl SessionHistory {
    pub fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn past_len(&self) -> usize {
        self.past.len()
    }

    pub fn future_len(&self) -> usize {
        self.future.len()
    }

    fn unique_audio_usage(&self) -> (usize, usize) {
        let mut seen_dry: Vec<(usize, usize)> = Vec::new();
        let mut seen_all: Vec<(usize, usize)> = Vec::new();
        for snap in self.past.iter().chain(self.future.iter()) {
            if let Some(art) = &snap.dry {
                let ptr = art.samples.as_ptr() as usize;
                let len = art.samples.len();
                if !seen_dry.iter().any(|&(p, l)| p == ptr && l == len) {
                    seen_dry.push((ptr, len));
                }
                if !seen_all.iter().any(|&(p, l)| p == ptr && l == len) {
                    seen_all.push((ptr, len));
                }
            }
            if let Some(cap) = &snap.capture {
                let ptr = cap.samples.as_ptr() as usize;
                let len = cap.samples.len();
                if !seen_all.iter().any(|&(p, l)| p == ptr && l == len) {
                    seen_all.push((ptr, len));
                }
            }
            if let Some(anchor) = &snap.locked_vector_anchor_dry {
                let ptr = anchor.samples.as_ptr() as usize;
                let len = anchor.samples.len();
                if !seen_all.iter().any(|&(p, l)| p == ptr && l == len) {
                    seen_all.push((ptr, len));
                }
            }
            if let Some(basis) = &snap.unmixed_vector_basis_dry {
                let ptr = basis.samples.as_ptr() as usize;
                let len = basis.samples.len();
                if !seen_all.iter().any(|&(p, l)| p == ptr && l == len) {
                    seen_all.push((ptr, len));
                }
            }
            if let Some(stems) = &snap.cached_hdr_stems {
                for buf in [
                    &stems.dry_core_strings_mono,
                    &stems.soft_persistence_halo_mono,
                    &stems.pluck_transient_detail_mono,
                    &stems.fullness_wood_bloom_mono,
                    &stems.wooden_stage_depth_mono,
                    &stems.discarded_trash_bin_mono,
                ] {
                    let ptr = buf.as_ptr() as usize;
                    let len = buf.len();
                    if !seen_all.iter().any(|&(p, l)| p == ptr && l == len) {
                        seen_all.push((ptr, len));
                    }
                }
            }
        }
        let bytes = seen_all
            .iter()
            .map(|&(_, len)| len.saturating_mul(std::mem::size_of::<f32>()))
            .sum();
        (seen_dry.len(), bytes)
    }

    fn enforce_budget(&mut self) {
        while self.past.len() > self.max_depth {
            self.past.remove(0);
        }
        while self.future.len() > self.max_depth {
            self.future.remove(0);
        }
        loop {
            let (unique_count, total_bytes) = self.unique_audio_usage();
            if unique_count <= self.max_unique_dry && total_bytes <= self.max_audio_bytes {
                break;
            }
            if self.past.len() > 1 {
                self.past.remove(0);
            } else if !self.future.is_empty() {
                self.future.remove(0);
            } else {
                break;
            }
        }
    }

    pub fn push(&mut self, before: SessionSnapshot) {
        if self.past.last() == Some(&before) {
            return;
        }
        self.past.push(before);
        self.future.clear();
        self.enforce_budget();
    }

    pub fn undo(&mut self, current: SessionSnapshot) -> Option<SessionSnapshot> {
        let prev = self.past.pop()?;
        self.future.push(current);
        self.enforce_budget();
        Some(prev)
    }

    pub fn redo(&mut self, current: SessionSnapshot) -> Option<SessionSnapshot> {
        let next = self.future.pop()?;
        self.past.push(current);
        self.enforce_budget();
        Some(next)
    }
}

/// Authoritative framework-neutral VectraCraft desktop session.
pub struct AppSession {
    session_id: SessionId,
    epoch: SessionEpoch,
    next_artifact_id: ArtifactId,
    next_request_seq: u64,
    latest_load_seq: u64,
    latest_dry_seq: u64,
    latest_preview_seq: u64,
    latest_region_seq: u64,
    latest_post_dry_seq: u64,

    pub sources: Arc<[SourceEntry]>,
    pub mics: Arc<[MicEntry]>,
    pub surfaces: Arc<[SurfaceEntry]>,

    pub source_path: Option<PathBuf>,
    pub original_source_path: Option<PathBuf>,
    pub project_bundle_dir: Option<PathBuf>,
    pub source_name: Option<String>,
    pub source: Option<Arc<AudioArtifact>>,
    pub import_inspection: Option<ImportInspectionSummary>,
    pub performance: Option<Arc<Performance>>,
    pub render_instructions: Option<Arc<reperform::DryRenderInstructions>>,
    note_summaries: Arc<[reperform::NoteSummaryReport]>,
    pub evidence_sha256: Option<String>,
    pub evidence_capability: Option<SourceAnalysisCapability>,
    pub dry: Option<Arc<AudioArtifact>>,
    pub dry_producing_config: Option<DryProducingConfig>,
    pub dry_excerpt_span: Option<[usize; 2]>,
    pub candidate_preview: Option<CandidateDryPreview>,
    pub capture: Option<Arc<AudioArtifact>>,
    pub capture_producing_config: Option<PostDryPipelineConfig>,
    pub capture_summary: Option<PipelineStageSummary>,
    pub capture_stale: bool,

    pub selected_source_idx: usize,
    pub book_prior_override_idx: Option<usize>,
    pub selected_note_idx: usize,
    pub voicing: VoicingControls,
    pub reconstruct_draft_voicing: VoicingControls,
    pub reconstruct_draft_seed: u64,
    pub mic_enabled: bool,
    pub preamp_drive: f64,
    pub room_enabled: bool,
    pub rig: StudioRig,
    pub plugin_slot: PluginSlotConfig,
    pub hdr_solid_enabled: bool,
    pub hdr_solid_controls: crate::book_priors::HdrSolidGradingControls,
    pub last_hdr_solid_telemetry: Option<crate::book_priors::HdrSolidTelemetry>,
    pub locked_vector_anchor_dry: Option<Arc<AudioArtifact>>,
    unmixed_vector_basis_dry: Option<Arc<AudioArtifact>>,
    pub cached_hdr_stems: Option<Arc<crate::book_priors::hdr_solid_pipeline::CachedHdrVectorStems>>,
    cached_hdr_stems_basis_id: Option<ArtifactId>,
    cached_hdr_stems_basis_sha256: Option<String>,
    pub realtime_sliders: crate::book_priors::hdr_solid_pipeline::RealtimeSliderParams,
    realtime_slider_bus: Arc<crate::platform::AtomicRealtimeSliderBus>,
    slider_gesture_origin: Option<SessionSnapshot>,
    knot_gesture_origin: Option<SessionSnapshot>,
    pub vector_region_pins: Vec<VectorRegionPin>,
    fallback_visual_pyramid:
        Option<crate::book_priors::hdr_solid_pipeline::VisualBloomEnvelopePyramid>,
    pub selection: Option<[f64; 2]>,
    pub marquee_hz: Option<[f64; 2]>,
    pub region_edit_draft: DryRegionEdit,
    pub dry_review: DryReviewRecord,
    pub last_region_edit: Option<RegionEditSummary>,

    pub history: SessionHistory,
    pub display: DisplayState,
    pub vector_mix: crate::vector_audit::VectorLayerMixControls,
    pub vector_diagnostics: Option<crate::vector_audit::VectorDiagnosticsSnapshot>,
}

impl AppSession {
    pub fn new(session_id: SessionId) -> Self {
        let sources: Arc<[SourceEntry]> = Arc::from(source_catalog());
        let mics: Arc<[MicEntry]> = Arc::from(mic_catalog());
        let surfaces: Arc<[SurfaceEntry]> = Arc::from(surface_catalog());
        let selected_source_idx = crate::studio_catalog::default_unspecified_source_index(&sources);
        let mut rig = StudioRig::sm7b_foam_reference();
        rig.source_index = selected_source_idx;
        let default_sliders =
            crate::book_priors::hdr_solid_pipeline::RealtimeSliderParams::default();

        Self {
            session_id,
            epoch: 1,
            next_artifact_id: 1,
            next_request_seq: 1,
            latest_load_seq: 0,
            latest_dry_seq: 0,
            latest_preview_seq: 0,
            latest_region_seq: 0,
            latest_post_dry_seq: 0,
            sources,
            mics,
            surfaces,
            source_path: None,
            original_source_path: None,
            project_bundle_dir: None,
            source_name: None,
            source: None,
            import_inspection: None,
            performance: None,
            render_instructions: None,
            note_summaries: Arc::from([]),
            evidence_sha256: None,
            evidence_capability: None,
            dry: None,
            dry_producing_config: None,
            dry_excerpt_span: None,
            candidate_preview: None,
            capture: None,
            capture_producing_config: None,
            capture_summary: None,
            capture_stale: false,
            selected_source_idx,
            book_prior_override_idx: None,
            selected_note_idx: 0,
            voicing: VoicingControls::default(),
            reconstruct_draft_voicing: VoicingControls::default(),
            reconstruct_draft_seed: 1,
            mic_enabled: false,
            preamp_drive: 0.0,
            room_enabled: false,
            rig,
            plugin_slot: PluginSlotConfig::default(),
            hdr_solid_enabled: false,
            hdr_solid_controls: crate::book_priors::HdrSolidGradingControls::default(),
            last_hdr_solid_telemetry: None,
            locked_vector_anchor_dry: None,
            unmixed_vector_basis_dry: None,
            cached_hdr_stems: None,
            cached_hdr_stems_basis_id: None,
            cached_hdr_stems_basis_sha256: None,
            realtime_sliders: default_sliders,
            realtime_slider_bus: Arc::new(crate::platform::AtomicRealtimeSliderBus::new(
                default_sliders,
            )),
            slider_gesture_origin: None,
            knot_gesture_origin: None,
            vector_region_pins: Vec::new(),
            fallback_visual_pyramid: None,
            selection: None,
            marquee_hz: None,
            region_edit_draft: DryRegionEdit {
                id: "region-1".into(),
                kind: "range".into(),
                start_s: 0.0,
                end_s: 0.5,
                min_hz: None,
                max_hz: None,
                note: String::new(),
                action: RegionFixAction::HealGlitch,
                strength: 0.55,
                crossfade_ms: 12.0,
                pass_step: 1,
                target_partial_index: None,
            },
            dry_review: DryReviewRecord::default(),
            last_region_edit: None,
            history: SessionHistory::default(),
            display: DisplayState::default(),
            vector_mix: crate::vector_audit::VectorLayerMixControls::default(),
            vector_diagnostics: None,
        }
    }

    /// Recompute live 24-Bark sonority corridor and 7-Gate perceptual audit diagnostics
    /// from the highest active artifact (`capture` -> `dry` -> `source`) without mutating Stage 1 cues.
    pub fn recompute_vector_diagnostics(&mut self) {
        let target = self
            .capture
            .as_ref()
            .filter(|_| !self.capture_stale)
            .or(self.dry.as_ref())
            .or(self.source.as_ref());
        let Some(art) = target else {
            self.vector_diagnostics = None;
            return;
        };
        let f0_hint = self
            .note_summaries
            .get(self.selected_note_idx)
            .or_else(|| self.note_summaries.first())
            .map(|n| n.median_hz);
        self.vector_diagnostics = crate::vector_audit::audit_mono_f32_buffer(
            &art.sha256,
            &art.samples,
            art.sample_rate,
            f0_hint,
            self.vector_mix,
        );
    }

    pub fn toggle_base_clean_solo(&mut self) {
        self.vector_mix.base_clean_solo = !self.vector_mix.base_clean_solo;
        if self.vector_mix.base_clean_solo {
            self.vector_mix.base_clean_mute = false;
            self.vector_mix.vector_layer_solo = false;
        }
        self.recompute_vector_diagnostics();
    }

    pub fn toggle_base_clean_mute(&mut self) {
        self.vector_mix.base_clean_mute = !self.vector_mix.base_clean_mute;
        if self.vector_mix.base_clean_mute {
            self.vector_mix.base_clean_solo = false;
        }
        self.recompute_vector_diagnostics();
    }

    pub fn toggle_vector_layer_solo(&mut self) {
        self.vector_mix.vector_layer_solo = !self.vector_mix.vector_layer_solo;
        if self.vector_mix.vector_layer_solo {
            self.vector_mix.vector_layer_mute = false;
            self.vector_mix.base_clean_solo = false;
        }
        self.recompute_vector_diagnostics();
    }

    pub fn toggle_vector_layer_mute(&mut self) {
        self.vector_mix.vector_layer_mute = !self.vector_mix.vector_layer_mute;
        if self.vector_mix.vector_layer_mute {
            self.vector_mix.vector_layer_solo = false;
        }
        self.recompute_vector_diagnostics();
    }

    pub fn step_vector_blend_gain(&mut self, delta: f64) {
        if delta.is_finite() {
            self.vector_mix.vector_blend_gain =
                (self.vector_mix.vector_blend_gain + delta).clamp(0.05, 1.0);
            self.recompute_vector_diagnostics();
        }
    }

    pub fn session_id(&self) -> SessionId {
        self.session_id
    }

    pub fn epoch(&self) -> SessionEpoch {
        self.epoch
    }

    pub fn allocate_artifact_id(&mut self) -> ArtifactId {
        let id = self.next_artifact_id;
        self.next_artifact_id = self.next_artifact_id.wrapping_add(1).max(1);
        id
    }

    fn allocate_request_seq(&mut self) -> u64 {
        let seq = self.next_request_seq;
        self.next_request_seq = self.next_request_seq.wrapping_add(1).max(1);
        seq
    }

    pub fn current_source_entry(&self) -> &SourceEntry {
        &self.sources[self
            .selected_source_idx
            .min(self.sources.len().saturating_sub(1))]
    }
}

fn strip_windows_verbatim_prefix(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path
    }
}

/// Resolve a path for overwrite comparison even when the leaf file does not exist yet
/// (canonicalizes the deepest existing ancestor directory and reattaches remaining components).
fn normalize_for_overwrite_check(path: &Path) -> PathBuf {
    if let Ok(canon) = std::fs::canonicalize(path) {
        return strip_windows_verbatim_prefix(canon);
    }
    let abs = strip_windows_verbatim_prefix(if path.is_absolute() {
        path.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(path)
    } else {
        path.to_path_buf()
    });
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = abs.as_path();
    loop {
        if let Ok(canon_parent) = std::fs::canonicalize(cur) {
            let mut resolved = strip_windows_verbatim_prefix(canon_parent);
            for part in tail.into_iter().rev() {
                resolved.push(part);
            }
            return resolved;
        }
        let Some(name) = cur.file_name() else {
            return abs;
        };
        tail.push(name.to_os_string());
        match cur.parent() {
            Some(p) if !p.as_os_str().is_empty() && p != cur => cur = p,
            _ => return abs,
        }
    }
}

#[cfg(unix)]
fn same_file_inode_unix(na: &Path, nb: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    matches!(
        (std::fs::metadata(na), std::fs::metadata(nb)),
        (Ok(ma), Ok(mb)) if ma.dev() == mb.dev() && ma.ino() == mb.ino()
    )
}

#[cfg(not(unix))]
fn same_file_inode_unix(_na: &Path, _nb: &Path) -> bool {
    false
}

/// Returns true if two paths point to the same file (via exact path, canonical path,
/// symlinked parent alias, or same filesystem inode on Unix).
pub fn paths_refer_to_same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    let na = normalize_for_overwrite_check(a);
    let nb = normalize_for_overwrite_check(b);
    na == nb || same_file_inode_unix(&na, &nb)
}

#[cfg(test)]
mod project_transaction_tests;
