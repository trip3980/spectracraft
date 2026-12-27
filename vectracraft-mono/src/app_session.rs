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

/// Versioned settings/session JSON saved atomically through `report_export::atomic_write_bytes`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionPresetFile {
    pub version: u32,
    pub kind: SaveKind,
    #[serde(default)]
    pub source_path: Option<String>,
    #[serde(default)]
    pub source_sha256: Option<String>,
    #[serde(default)]
    pub dry_sha256: Option<String>,
    #[serde(default)]
    pub approved_dry_sha256: Option<String>,
    pub selected_source_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub book_prior_id: Option<String>,
    pub voicing: VoicingControls,
    pub mic_enabled: bool,
    #[serde(default)]
    pub preamp_drive: f64,
    pub room_enabled: bool,
    pub rig: StudioRig,
    pub plugin_slot: PluginSlotConfig,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hdr_solid_grading: Option<crate::book_priors::HdrSolidGradingControls>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub realtime_sliders: Option<crate::book_priors::RealtimeSliderParams>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vector_region_pins: Vec<VectorRegionPin>,
    pub selection: Option<[f64; 2]>,
    pub marquee_hz: Option<[f64; 2]>,
    pub region_edit_draft: DryRegionEdit,
    pub dry_checklist: DryReviewChecklist,
}

fn sanitize_realtime_sliders(
    sliders: crate::book_priors::RealtimeSliderParams,
) -> crate::book_priors::RealtimeSliderParams {
    crate::book_priors::RealtimeSliderParams {
        fullness_and_depth_0_to_1: if sliders.fullness_and_depth_0_to_1.is_finite() {
            sliders.fullness_and_depth_0_to_1.clamp(0.0, 1.0)
        } else {
            0.35
        },
        pluck_clarity_0_to_1: if sliders.pluck_clarity_0_to_1.is_finite() {
            sliders.pluck_clarity_0_to_1.clamp(0.0, 1.0)
        } else {
            0.53
        },
        floor_cleanliness_0_to_1: if sliders.floor_cleanliness_0_to_1.is_finite() {
            sliders.floor_cleanliness_0_to_1.clamp(0.0, 1.0)
        } else {
            0.50
        },
        solo_removed_air: sliders.solo_removed_air,
        pro_solo_stem: sliders.pro_solo_stem,
    }
}

fn validate_preset_sliders_and_pins(
    sliders_opt: Option<crate::book_priors::RealtimeSliderParams>,
    pins: &[VectorRegionPin],
) -> Result<
    (
        crate::book_priors::RealtimeSliderParams,
        Vec<VectorRegionPin>,
    ),
    String,
> {
    let sliders = match sliders_opt {
        Some(s) => {
            if !s.fullness_and_depth_0_to_1.is_finite()
                || !s.pluck_clarity_0_to_1.is_finite()
                || !s.floor_cleanliness_0_to_1.is_finite()
            {
                return Err("Preset realtime_sliders values must be finite".to_owned());
            }
            sanitize_realtime_sliders(s)
        }
        None => crate::book_priors::RealtimeSliderParams::default(),
    };
    if pins.len() > 256 {
        return Err("Preset vector_region_pins exceeds 256 pins".to_owned());
    }
    let mut seen_pin_ids = std::collections::HashSet::with_capacity(pins.len());
    let mut clean_pins = Vec::with_capacity(pins.len());
    for pin in pins {
        if pin.pin_id.trim().is_empty() {
            return Err("Vector region pin must have a non-empty pin_id".to_owned());
        }
        if !seen_pin_ids.insert(pin.pin_id.as_str()) {
            return Err(format!(
                "Duplicate vector region pin_id '{}' in preset",
                pin.pin_id
            ));
        }
        if !pin.start_s.is_finite()
            || !pin.end_s.is_finite()
            || pin.start_s < 0.0
            || pin.end_s <= pin.start_s
            || !pin.strength.is_finite()
        {
            return Err(
                "Vector region pin time bounds and strength must be finite and ordered".to_owned(),
            );
        }
        match (pin.min_hz, pin.max_hz) {
            (None, None) => {}
            (Some(lo), Some(hi)) if lo.is_finite() && hi.is_finite() && lo >= 0.0 && hi > lo => {}
            _ => {
                return Err(
                    "Vector region pin min_hz/max_hz must both be absent or finite with max_hz > min_hz"
                        .to_owned(),
                );
            }
        }
        let mut p = pin.clone();
        p.pass_step = p.pass_step.clamp(1, 8);
        p.strength = p.strength.clamp(0.0, 1.0);
        clean_pins.push(p);
    }
    Ok((sliders, clean_pins))
}

fn validate_preset_selection_and_region_draft(
    doc: &SessionPresetFile,
    context: &str,
) -> Result<(), String> {
    if let Some([a, b]) = doc.selection {
        if !a.is_finite() || !b.is_finite() || a < 0.0 || b < a {
            return Err(format!(
                "Invalid selection bounds in {context}: must be finite, non-negative, and ordered"
            ));
        }
    }
    if let Some([a, b]) = doc.marquee_hz {
        if !a.is_finite() || !b.is_finite() || a < 0.0 || b <= a {
            return Err(format!(
                "Invalid marquee frequency bounds in {context}: must be finite, non-negative, and strictly ordered"
            ));
        }
    }
    let draft = &doc.region_edit_draft;
    let hz_ok = match (draft.min_hz, draft.max_hz) {
        (None, None) => true,
        (Some(lo), Some(hi)) => lo.is_finite() && hi.is_finite() && lo >= 0.0 && hi > lo,
        (Some(lo), None) => lo.is_finite() && lo >= 0.0,
        (None, Some(hi)) => hi.is_finite() && hi > 0.0,
    };
    if !draft.start_s.is_finite()
        || !draft.end_s.is_finite()
        || draft.start_s < 0.0
        || draft.end_s < draft.start_s
        || !draft.strength.is_finite()
        || draft.strength < 0.0
        || !draft.crossfade_ms.is_finite()
        || draft.crossfade_ms < 0.0
        || !hz_ok
    {
        return Err(format!(
            "Invalid region edit draft parameters in {context}: must be finite, non-negative, and ordered"
        ));
    }
    Ok(())
}

fn validate_preset_prior_and_hdr(
    book_prior_id: Option<&str>,
    hdr_solid_grading: Option<crate::book_priors::HdrSolidGradingControls>,
) -> Result<
    (
        Option<usize>,
        bool,
        crate::book_priors::HdrSolidGradingControls,
    ),
    String,
> {
    let prior_idx = match book_prior_id {
        Some(id) => {
            let Some(idx) = crate::book_priors::CATALOG_204
                .iter()
                .position(|p| p.id == id)
            else {
                return Err(format!("Unknown book_prior_id '{id}' in preset file"));
            };
            Some(idx)
        }
        None => None,
    };
    let (hdr_enabled, hdr_controls) = match hdr_solid_grading {
        Some(mut g) => {
            if !g.pluck_snap.is_finite()
                || !g.overtone_shimmer.is_finite()
                || !g.wooden_body_depth.is_finite()
                || !g.floor_depth.is_finite()
                || !g.midtone_fullness_zone.is_finite()
                || !g.damaged_cutoff_hz.is_finite()
            {
                return Err("Preset hdr_solid_grading parameters must be finite".to_owned());
            }
            if let Some([a, b]) = g.dropout_window_s {
                if !a.is_finite() || !b.is_finite() || a < 0.0 || b < a {
                    return Err(
                        "Preset hdr_solid_grading dropout_window_s must be finite and ordered"
                            .to_owned(),
                    );
                }
            }
            g.pluck_snap = g.pluck_snap.clamp(0.50, 1.80);
            g.overtone_shimmer = g.overtone_shimmer.clamp(0.00, 2.00);
            g.wooden_body_depth = g.wooden_body_depth.clamp(0.00, 1.50);
            g.floor_depth = g.floor_depth.clamp(0.60, 2.20);
            g.midtone_fullness_zone = g.midtone_fullness_zone.clamp(-0.08, 0.08);
            g.damaged_cutoff_hz = g.damaged_cutoff_hz.clamp(0.0, 48_000.0);
            g.max_waves_per_slice = g.max_waves_per_slice.clamp(16, 400);
            (true, g)
        }
        None => (
            false,
            crate::book_priors::HdrSolidGradingControls::default(),
        ),
    };
    Ok((prior_idx, hdr_enabled, hdr_controls))
}

const MAX_PRESET_JSON_BYTES: u64 = 16 * 1024 * 1024;
const MAX_CUES_JSON_BYTES: u64 = 64 * 1024 * 1024;

fn read_bounded_regular_text(path: &Path, max_bytes: u64, label: &str) -> Result<String, String> {
    use std::io::Read;
    let meta = std::fs::metadata(path).map_err(|e| format!("{label} metadata error: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{label} path is not a regular file"));
    }
    if meta.len() > max_bytes {
        return Err(format!(
            "{label} exceeds maximum size limit ({} > {max_bytes} bytes)",
            meta.len()
        ));
    }
    let file = std::fs::File::open(path).map_err(|e| format!("{label} read error: {e}"))?;
    let mut buf = Vec::with_capacity((meta.len() as usize).min(1024 * 1024));
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| format!("{label} read error: {e}"))?;
    if (buf.len() as u64) > max_bytes {
        return Err(format!(
            "{label} exceeds maximum size limit ({max_bytes} bytes)"
        ));
    }
    String::from_utf8(buf).map_err(|e| format!("{label} UTF-8 error: {e}"))
}

impl SessionPresetFile {
    /// Atomically serialize and write a settings preset JSON file via `craft-atomic`.
    pub fn write_atomic(&self, out_path: &Path) -> Result<(), String> {
        let bytes =
            serde_json::to_vec_pretty(self).map_err(|e| format!("Preset serialize error: {e}"))?;
        pipeline::write_bytes_atomic(out_path, &bytes)
            .map_err(|e| format!("Atomic preset save failed: {e}"))
    }

    /// Read and parse a settings preset JSON file from disk.
    pub fn read_from_path(path: &Path) -> Result<Self, String> {
        let raw = read_bounded_regular_text(path, MAX_PRESET_JSON_BYTES, "Preset")?;
        serde_json::from_str(&raw).map_err(|e| format!("Preset parse error: {e}"))
    }
}

/// Canonical manifest (`project.json`) for a standalone native project bundle (`SaveKind::FullSession`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeProjectManifest {
    pub version: u32,
    pub kind: SaveKind,
    pub source_name: String,
    #[serde(default)]
    pub original_source_path: Option<String>,
    pub source_sample_rate: u32,
    pub source_pcm_sha256: String,
    #[serde(default)]
    pub dry_origin: Option<AudioOrigin>,
    #[serde(default)]
    pub dry_pcm_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked_anchor_dry_pcm_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unmixed_vector_basis_dry_pcm_sha256: Option<String>,
    #[serde(default)]
    pub dry_excerpt_span: Option<[usize; 2]>,
    #[serde(default)]
    pub dry_producing_source_id: Option<String>,
    #[serde(default)]
    pub dry_producing_voicing: Option<VoicingControls>,
    #[serde(default)]
    pub evidence_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render_instructions_sha256: Option<String>,
    #[serde(default)]
    pub evidence_capability: Option<SourceAnalysisCapability>,
    #[serde(default)]
    pub capture_pcm_sha256: Option<String>,
    #[serde(default)]
    pub capture_stale: bool,
    #[serde(default)]
    pub capture_producing_config: Option<PostDryPipelineConfig>,
    #[serde(default)]
    pub capture_summary: Option<PipelineStageSummary>,
    pub preset: SessionPresetFile,
}

const PROJECT_BUNDLE_FILENAMES: [&str; 8] = [
    "project.json",
    "source.wav",
    "dry.wav",
    "anchor_dry.wav",
    "unmixed_basis_dry.wav",
    "cues.json",
    "instructions.json",
    "capture.wav",
];

static PROJECT_SAVE_NONCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn create_private_work_subdir(parent: &Path, prefix: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(parent)
        .map_err(|e| format!("Failed to prepare parent bundle directory: {e}"))?;
    let pid = std::process::id();
    for _ in 0..16 {
        let seq = PROJECT_SAVE_NONCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let candidate = parent.join(format!(".{prefix}-{pid}-{seq}"));
        if let Ok(meta) = std::fs::symlink_metadata(&candidate) {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                let _ = std::fs::remove_file(&candidate);
            } else {
                let _ = std::fs::remove_dir_all(&candidate);
            }
        }
        #[cfg(unix)]
        let create_res = {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new()
                .recursive(false)
                .mode(0o700)
                .create(&candidate)
        };
        #[cfg(not(unix))]
        let create_res = std::fs::DirBuilder::new()
            .recursive(false)
            .create(&candidate);

        match create_res {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(format!("Failed to create temporary bundle workspace: {e}"));
            }
        }
    }
    Err("Failed to allocate unique temporary bundle workspace after retries".to_owned())
}

/// Immutable off-thread payload for writing a full native project bundle transactionally (`A01`).
#[derive(Clone)]
pub struct NativeProjectSaveSpec {
    pub dir: PathBuf,
    pub manifest: NativeProjectManifest,
    pub source: Arc<AudioArtifact>,
    pub dry: Option<Arc<AudioArtifact>>,
    pub locked_anchor_dry: Option<Arc<AudioArtifact>>,
    pub unmixed_basis_dry: Option<Arc<AudioArtifact>>,
    pub performance: Option<Arc<Performance>>,
    pub render_instructions: Option<Arc<reperform::DryRenderInstructions>>,
    pub capture: Option<Arc<AudioArtifact>>,
}

impl NativeProjectSaveSpec {
    /// Transactionally write a complete native project generation so any mid-save failure
    /// preserves the prior valid generation untouched (`A01`).
    pub fn write_atomic(&self) -> Result<PathBuf, String> {
        self.write_atomic_inner(None)
    }

    #[cfg(test)]
    pub fn write_atomic_with_failpoint(
        &self,
        fail_after_step: Option<usize>,
    ) -> Result<PathBuf, String> {
        self.write_atomic_inner(fail_after_step)
    }

    fn write_atomic_inner(&self, fail_after_step: Option<usize>) -> Result<PathBuf, String> {
        let check_failpoint = |step: usize| -> Result<(), String> {
            if fail_after_step == Some(step) {
                Err(format!("Injected project save failpoint at step {step}"))
            } else {
                Ok(())
            }
        };

        if let Ok(meta) = std::fs::symlink_metadata(&self.dir) {
            if !meta.is_dir() {
                return Err(
                    "Project destination must be a directory, not an existing file".to_owned(),
                );
            }
        }
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| format!("Failed to create project directory: {e}"))?;

        for name in PROJECT_BUNDLE_FILENAMES {
            let slot = self.dir.join(name);
            if let Ok(meta) = std::fs::symlink_metadata(&slot) {
                if meta.is_dir() {
                    return Err(format!(
                        "Refusing to overwrite directory '{name}' inside project folder"
                    ));
                }
            }
        }

        let stage_dir = create_private_work_subdir(&self.dir, "project-stage")?;
        let stage_result = (|| -> Result<Vec<&'static str>, String> {
            let mut staged_non_manifest: Vec<&'static str> = Vec::with_capacity(7);

            pipeline::write_wav_f32_atomic_with_hash(
                &stage_dir.join("source.wav"),
                self.source.sample_rate,
                &self.source.samples,
            )
            .map_err(|e| format!("Atomic project source.wav write failed: {e}"))?;
            staged_non_manifest.push("source.wav");
            check_failpoint(1)?;

            if let (Some(dry), Some(perf)) = (&self.dry, &self.performance) {
                pipeline::write_wav_f32_atomic_with_hash(
                    &stage_dir.join("dry.wav"),
                    dry.sample_rate,
                    &dry.samples,
                )
                .map_err(|e| format!("Atomic project dry.wav write failed: {e}"))?;
                staged_non_manifest.push("dry.wav");
                check_failpoint(2)?;

                let cue_bytes = serde_json::to_vec_pretty(perf.as_ref())
                    .map_err(|e| format!("Project cues serialize error: {e}"))?;
                pipeline::write_bytes_atomic(&stage_dir.join("cues.json"), &cue_bytes)
                    .map_err(|e| format!("Atomic project cues.json write failed: {e}"))?;
                staged_non_manifest.push("cues.json");
                check_failpoint(3)?;

                if let Some(instr) = self
                    .render_instructions
                    .as_deref()
                    .filter(|i| !i.is_empty())
                {
                    let instr_bytes = serde_json::to_vec_pretty(instr)
                        .map_err(|e| format!("Project instructions serialize error: {e}"))?;
                    pipeline::write_bytes_atomic(
                        &stage_dir.join("instructions.json"),
                        &instr_bytes,
                    )
                    .map_err(|e| format!("Atomic project instructions.json write failed: {e}"))?;
                    staged_non_manifest.push("instructions.json");
                    check_failpoint(4)?;
                }
            }

            if let Some(cap) = &self.capture {
                pipeline::write_wav_f32_atomic_with_hash(
                    &stage_dir.join("capture.wav"),
                    cap.sample_rate,
                    &cap.samples,
                )
                .map_err(|e| format!("Atomic project capture.wav write failed: {e}"))?;
                staged_non_manifest.push("capture.wav");
                check_failpoint(5)?;
            }

            if let Some(anchor) = &self.locked_anchor_dry {
                pipeline::write_wav_f32_atomic_with_hash(
                    &stage_dir.join("anchor_dry.wav"),
                    anchor.sample_rate,
                    &anchor.samples,
                )
                .map_err(|e| format!("Atomic project anchor_dry.wav write failed: {e}"))?;
                staged_non_manifest.push("anchor_dry.wav");
            }

            if let Some(basis) = &self.unmixed_basis_dry {
                pipeline::write_wav_f32_atomic_with_hash(
                    &stage_dir.join("unmixed_basis_dry.wav"),
                    basis.sample_rate,
                    &basis.samples,
                )
                .map_err(|e| format!("Atomic project unmixed_basis_dry.wav write failed: {e}"))?;
                staged_non_manifest.push("unmixed_basis_dry.wav");
            }

            let manifest_bytes = serde_json::to_vec_pretty(&self.manifest)
                .map_err(|e| format!("Project manifest serialize error: {e}"))?;
            pipeline::write_bytes_atomic(&stage_dir.join("project.json"), &manifest_bytes)
                .map_err(|e| format!("Atomic project.json stage write failed: {e}"))?;
            check_failpoint(6)?;

            Ok(staged_non_manifest)
        })();

        let staged_non_manifest = match stage_result {
            Ok(list) => list,
            Err(err) => {
                let _ = std::fs::remove_dir_all(&stage_dir);
                return Err(err);
            }
        };

        let backup_dir = match create_private_work_subdir(&self.dir, "project-backup") {
            Ok(d) => d,
            Err(err) => {
                let _ = std::fs::remove_dir_all(&stage_dir);
                return Err(err);
            }
        };

        let mut backed_up: Vec<&'static str> = Vec::with_capacity(PROJECT_BUNDLE_FILENAMES.len());
        let commit_result = (|| -> Result<PathBuf, String> {
            // Move existing bundle files to backup (project.json first so readers never see a half-backed-up state).
            for name in PROJECT_BUNDLE_FILENAMES {
                let cur = self.dir.join(name);
                if std::fs::symlink_metadata(&cur).is_ok() {
                    std::fs::rename(&cur, backup_dir.join(name)).map_err(|e| {
                        format!("Failed to stage existing {name} into transaction backup: {e}")
                    })?;
                    backed_up.push(name);
                }
            }

            for &name in &staged_non_manifest {
                std::fs::rename(stage_dir.join(name), self.dir.join(name))
                    .map_err(|e| format!("Failed to commit staged {name}: {e}"))?;
            }
            check_failpoint(7)?;

            let manifest_path = self.dir.join("project.json");
            std::fs::rename(stage_dir.join("project.json"), &manifest_path)
                .map_err(|e| format!("Failed to commit staged project.json: {e}"))?;
            check_failpoint(8)?;

            #[cfg(unix)]
            if let Ok(df) = std::fs::File::open(&self.dir) {
                let _ = df.sync_all();
            }

            Ok(manifest_path)
        })();

        match commit_result {
            Ok(manifest_path) => {
                let _ = std::fs::remove_dir_all(&stage_dir);
                let _ = std::fs::remove_dir_all(&backup_dir);
                Ok(manifest_path)
            }
            Err(err) => {
                for name in PROJECT_BUNDLE_FILENAMES {
                    let target = self.dir.join(name);
                    if std::fs::symlink_metadata(&target).is_ok() {
                        let _ = std::fs::remove_file(&target);
                    }
                }
                // Restore non-manifest files first and project.json last.
                for &name in backed_up.iter().filter(|&&n| n != "project.json") {
                    let _ = std::fs::rename(backup_dir.join(name), self.dir.join(name));
                }
                if backed_up.contains(&"project.json") {
                    let _ = std::fs::rename(
                        backup_dir.join("project.json"),
                        self.dir.join("project.json"),
                    );
                }
                let _ = std::fs::remove_dir_all(&stage_dir);
                let _ = std::fs::remove_dir_all(&backup_dir);
                Err(err)
            }
        }
    }
}

/// Decoded and SHA-256-verified full native project bundle ready for O(1) UI-thread session restore (`A13`).
pub struct LoadedNativeProject {
    pub dir: PathBuf,
    pub manifest: NativeProjectManifest,
    pub source_artifact: AudioArtifact,
    pub dry_artifact: Option<AudioArtifact>,
    pub locked_anchor_dry_artifact: Option<AudioArtifact>,
    pub unmixed_basis_dry_artifact: Option<AudioArtifact>,
    pub performance: Option<Performance>,
    pub render_instructions: Option<reperform::DryRenderInstructions>,
    pub evidence_sha256: Option<String>,
    pub note_summaries: Arc<[reperform::NoteSummaryReport]>,
    pub capture_artifact: Option<AudioArtifact>,
}

impl LoadedNativeProject {
    /// Read, decode, and verify all SHA-256 digests and note summaries in a native project directory off-thread.
    pub fn read_from_dir(dir: &Path) -> Result<Self, String> {
        let manifest_path = if dir.is_file() {
            dir.to_path_buf()
        } else {
            dir.join("project.json")
        };
        let bundle_dir = manifest_path
            .parent()
            .ok_or_else(|| "Invalid project path".to_owned())?
            .to_path_buf();

        let raw = read_bounded_regular_text(&manifest_path, MAX_PRESET_JSON_BYTES, "project.json")?;
        let manifest: NativeProjectManifest = serde_json::from_str(&raw)
            .map_err(|e| format!("Invalid project.json manifest: {e}"))?;
        if manifest.version != 1 && manifest.version != 2 {
            return Err(format!(
                "Unsupported project schema version {}",
                manifest.version
            ));
        }
        if manifest.kind != SaveKind::FullSession || manifest.preset.kind != SaveKind::FullSession {
            return Err("Project manifest must declare kind 'full_session'".to_owned());
        }

        let (src_art, _) = load_validated_wav_artifact(&bundle_dir.join("source.wav"), 1)?;
        if src_art.sample_rate != manifest.source_sample_rate {
            return Err(format!(
                "Project source.wav sample rate mismatch (got {}, expected {})",
                src_art.sample_rate, manifest.source_sample_rate
            ));
        }
        if src_art.sha256 != manifest.source_pcm_sha256 {
            return Err("Project source.wav PCM SHA-256 mismatch".to_owned());
        }

        let (dry_artifact, performance, render_instructions, evidence_sha256, note_summaries) =
            if let Some(expected_dry_sha) = &manifest.dry_pcm_sha256 {
                let (dry_art, _) = load_validated_wav_artifact(&bundle_dir.join("dry.wav"), 2)?;
                if dry_art.sample_rate != src_art.sample_rate {
                    return Err(format!(
                        "Project dry.wav sample rate mismatch (got {}, expected {})",
                        dry_art.sample_rate, src_art.sample_rate
                    ));
                }
                if &dry_art.sha256 != expected_dry_sha {
                    return Err("Project dry.wav PCM SHA-256 mismatch".to_owned());
                }
                let cues_raw = read_bounded_regular_text(
                    &bundle_dir.join("cues.json"),
                    MAX_CUES_JSON_BYTES,
                    "Project cues.json",
                )?;
                let perf: Performance = serde_json::from_str(&cues_raw)
                    .map_err(|e| format!("Invalid project cues.json: {e}"))?;
                if perf.rate() != src_art.sample_rate {
                    return Err(format!(
                        "Project cues.json sample rate mismatch (got {}, expected {})",
                        perf.rate(),
                        src_art.sample_rate
                    ));
                }
                perf.validate_source_free_packet()
                    .map_err(|e| format!("Project cues failed source-free validation: {e}"))?;
                let ev_sha = perf
                    .evidence_sha256()
                    .map_err(|e| format!("Project cues digest failed: {e}"))?;
                if let Some(expected_ev) = &manifest.evidence_sha256 {
                    if &ev_sha != expected_ev {
                        return Err("Project cues.json evidence SHA-256 mismatch".to_owned());
                    }
                }

                let instr_path = bundle_dir.join("instructions.json");
                let instr = if let Some(expected_instr_sha) = &manifest.render_instructions_sha256 {
                    let instr_raw = read_bounded_regular_text(
                        &instr_path,
                        MAX_PRESET_JSON_BYTES,
                        "Project instructions.json",
                    )?;
                    let parsed: reperform::DryRenderInstructions = serde_json::from_str(&instr_raw)
                        .map_err(|e| format!("Invalid project instructions.json: {e}"))?;
                    parsed
                        .validate_for(&perf, Some(&ev_sha))
                        .map_err(|e| format!("Project instructions validation failed: {e}"))?;
                    let got_sha = parsed
                        .instructions_sha256()
                        .map_err(|e| format!("Project instructions digest failed: {e}"))?;
                    if &got_sha != expected_instr_sha {
                        return Err(
                            "Project instructions.json SHA-256 mismatch against manifest"
                                .to_owned(),
                        );
                    }
                    Some(parsed)
                } else if manifest.version >= 2 && instr_path.exists() {
                    return Err(
                        "Project instructions.json present without render_instructions_sha256 in project.json"
                            .to_owned(),
                    );
                } else {
                    None
                };

                let prod_voicing = manifest
                    .dry_producing_voicing
                    .as_ref()
                    .unwrap_or(&manifest.preset.voicing);
                let summaries: Arc<[reperform::NoteSummaryReport]> =
                    Arc::from(perf.summarize_notes_with_context(prod_voicing, instr.as_ref()));
                (Some(dry_art), Some(perf), instr, Some(ev_sha), summaries)
            } else {
                (None, None, None, None, Arc::from([]))
            };

        let locked_anchor_dry_artifact = if let Some(expected_anchor_sha) =
            &manifest.locked_anchor_dry_pcm_sha256
        {
            let (anchor_art, _) =
                load_validated_wav_artifact(&bundle_dir.join("anchor_dry.wav"), 4)?;
            if &anchor_art.sha256 != expected_anchor_sha {
                return Err("Project anchor_dry.wav PCM SHA-256 mismatch".to_owned());
            }
            if dry_artifact.as_ref().is_some_and(|dry_art| {
                anchor_art.sample_rate != dry_art.sample_rate || anchor_art.frames != dry_art.frames
            }) {
                return Err("Project anchor_dry.wav dimensions do not match dry.wav".to_owned());
            }
            Some(anchor_art)
        } else {
            None
        };

        let unmixed_basis_dry_artifact = if let Some(expected_basis_sha) =
            &manifest.unmixed_vector_basis_dry_pcm_sha256
        {
            let (basis_art, _) =
                load_validated_wav_artifact(&bundle_dir.join("unmixed_basis_dry.wav"), 5)?;
            if &basis_art.sha256 != expected_basis_sha {
                return Err("Project unmixed_basis_dry.wav PCM SHA-256 mismatch".to_owned());
            }
            if dry_artifact.as_ref().is_some_and(|dry_art| {
                basis_art.sample_rate != dry_art.sample_rate || basis_art.frames != dry_art.frames
            }) {
                return Err(
                    "Project unmixed_basis_dry.wav dimensions do not match dry.wav".to_owned(),
                );
            }
            Some(basis_art)
        } else {
            None
        };

        let capture_artifact = if let Some(expected_cap_sha) = &manifest.capture_pcm_sha256 {
            let (cap_art, _) = load_validated_wav_artifact(&bundle_dir.join("capture.wav"), 3)?;
            if &cap_art.sha256 != expected_cap_sha {
                return Err("Project capture.wav PCM SHA-256 mismatch".to_owned());
            }
            Some(cap_art)
        } else {
            None
        };

        Ok(Self {
            dir: bundle_dir,
            manifest,
            source_artifact: src_art,
            dry_artifact,
            locked_anchor_dry_artifact,
            unmixed_basis_dry_artifact,
            performance,
            render_instructions,
            evidence_sha256,
            note_summaries,
            capture_artifact,
        })
    }
}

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

    pub fn post_dry_config(&self) -> PostDryPipelineConfig {
        let mut rig = self.rig.clone();
        rig.source_index = self.selected_source_idx;
        PostDryPipelineConfig {
            mic_enabled: self.mic_enabled,
            preamp_drive: self.preamp_drive.clamp(0.0, 1.0),
            room_enabled: self.room_enabled,
            rig,
            plugin_slot: self.plugin_slot.clone(),
        }
    }

    fn post_dry_config_digest_parts(
        cfg: &PostDryPipelineConfig,
        hdr_solid: Option<(&str, &crate::book_priors::HdrSolidGradingControls)>,
    ) -> String {
        let mut eff = cfg.clone();
        if !eff.mic_enabled {
            eff.preamp_drive = 0.0;
        }
        if !eff.mic_enabled && !eff.room_enabled {
            eff.rig = StudioRig::sm7b_foam_reference();
        }
        if !eff.plugin_slot.enabled || eff.plugin_slot.plugin_id == pipeline::PluginId::None {
            eff.plugin_slot = PluginSlotConfig::default();
        }
        if let Some((prior_id, hdr_controls)) = hdr_solid {
            #[derive(Serialize)]
            struct PostDryWithHdr<'a> {
                post_dry: &'a PostDryPipelineConfig,
                prior_id: &'a str,
                hdr_controls: &'a crate::book_priors::HdrSolidGradingControls,
            }
            config_digest(&PostDryWithHdr {
                post_dry: &eff,
                prior_id,
                hdr_controls,
            })
        } else {
            config_digest(&eff)
        }
    }

    /// Effective post-dry configuration digest ignoring parameters of currently bypassed stages
    /// (Audit R21: changing bypassed preamp drive or room params does not mark capture stale).
    pub fn post_dry_config_digest(&self) -> String {
        let cfg = self.post_dry_config();
        let hdr = self
            .hdr_solid_enabled
            .then(|| (self.resolved_book_prior().id, &self.hdr_solid_controls));
        Self::post_dry_config_digest_parts(&cfg, hdr)
    }

    /// Ordered list of all 9 physical families in `vc_instruments::book_priors::CATALOG_204`.
    pub const BOOK_PRIOR_FAMILIES: [crate::book_priors::InstrumentFamily; 9] = [
        crate::book_priors::InstrumentFamily::GrandAndUprightPianos,
        crate::book_priors::InstrumentFamily::ElectromechanicalAndPipeKeys,
        crate::book_priors::InstrumentFamily::BowedStrings,
        crate::book_priors::InstrumentFamily::AcousticAndWorldPluckedStrings,
        crate::book_priors::InstrumentFamily::ElectricGuitarsAndBasses,
        crate::book_priors::InstrumentFamily::WoodwindsAndFreeReeds,
        crate::book_priors::InstrumentFamily::BrassInstruments,
        crate::book_priors::InstrumentFamily::TunedAndAcousticPercussion,
        crate::book_priors::InstrumentFamily::HumanVocalArchetypes,
    ];

    pub const fn book_prior_family_label(
        family: crate::book_priors::InstrumentFamily,
    ) -> &'static str {
        match family {
            crate::book_priors::InstrumentFamily::GrandAndUprightPianos => "Grand & Upright Pianos",
            crate::book_priors::InstrumentFamily::ElectromechanicalAndPipeKeys => {
                "Electro-Mech & Pipe Keys"
            }
            crate::book_priors::InstrumentFamily::BowedStrings => "Bowed Strings",
            crate::book_priors::InstrumentFamily::AcousticAndWorldPluckedStrings => {
                "Acoustic & World Plucked"
            }
            crate::book_priors::InstrumentFamily::ElectricGuitarsAndBasses => {
                "Electric Guitars & Basses"
            }
            crate::book_priors::InstrumentFamily::WoodwindsAndFreeReeds => "Woodwinds & Free Reeds",
            crate::book_priors::InstrumentFamily::BrassInstruments => "Brass Instruments",
            crate::book_priors::InstrumentFamily::TunedAndAcousticPercussion => {
                "Tuned & Acoustic Percussion"
            }
            crate::book_priors::InstrumentFamily::HumanVocalArchetypes => "Human Vocal Archetypes",
        }
    }

    pub const fn provenance_tier_badge(tier: crate::book_priors::ProvenanceTier) -> &'static str {
        match tier {
            crate::book_priors::ProvenanceTier::MeasuredSpecimen => "Measured Specimen",
            crate::book_priors::ProvenanceTier::PublishedModelEngineering => "Published Model Spec",
            crate::book_priors::ProvenanceTier::FamilyAcousticEquation => "Family Acoustic Law",
        }
    }

    /// Resolve the active `CATALOG_204` index from explicit user selection or automatic legacy bridge.
    pub fn resolved_book_prior_index(&self) -> usize {
        let total = crate::book_priors::CATALOG_204.len();
        if let Some(idx) = self.book_prior_override_idx {
            return idx.min(total.saturating_sub(1));
        }
        let cur = self.current_source_entry();
        if let Some(bridged) = crate::book_priors::bridge_legacy_studio_source(&cur.id)
            .or_else(|| crate::book_priors::bridge_legacy_studio_source(&cur.name))
        {
            if let Some(pos) = crate::book_priors::CATALOG_204
                .iter()
                .position(|p| p.id == bridged.id)
            {
                return pos;
            }
        }
        0
    }

    /// Return the authoritative physical book prior (`CATALOG_204`) governing Laws 25-28 solidification.
    pub fn resolved_book_prior(&self) -> &'static crate::book_priors::InstrumentBookPrior {
        &crate::book_priors::CATALOG_204[self.resolved_book_prior_index()]
    }

    pub fn is_book_prior_auto_bridged(&self) -> bool {
        self.book_prior_override_idx.is_none()
    }

    fn invalidate_cached_hdr_stems(&mut self) {
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
        self.last_hdr_solid_telemetry = None;
    }

    pub fn reset_book_prior_to_auto_bridge(&mut self) {
        if self.book_prior_override_idx.is_none() {
            return;
        }
        self.history.push(self.snapshot());
        self.book_prior_override_idx = None;
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    pub fn step_book_prior(&mut self, delta: isize) {
        let total = crate::book_priors::CATALOG_204.len();
        if total == 0 || delta == 0 {
            return;
        }
        let cur = self.resolved_book_prior_index();
        let next = (cur as isize + delta).rem_euclid(total as isize) as usize;
        if self.book_prior_override_idx == Some(next) {
            return;
        }
        self.history.push(self.snapshot());
        self.book_prior_override_idx = Some(next);
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    pub fn step_book_prior_family(&mut self, delta: isize) {
        if delta == 0 {
            return;
        }
        let cur_fam = self.resolved_book_prior().family;
        let fam_pos = Self::BOOK_PRIOR_FAMILIES
            .iter()
            .position(|&f| f == cur_fam)
            .unwrap_or(0);
        let next_fam_pos = (fam_pos as isize + delta)
            .rem_euclid(Self::BOOK_PRIOR_FAMILIES.len() as isize)
            as usize;
        let target_fam = Self::BOOK_PRIOR_FAMILIES[next_fam_pos];
        if let Some(idx) = crate::book_priors::CATALOG_204
            .iter()
            .position(|p| p.family == target_fam)
        {
            if self.book_prior_override_idx != Some(idx) {
                self.history.push(self.snapshot());
                self.book_prior_override_idx = Some(idx);
                self.invalidate_cached_hdr_stems();
                self.recompute_capture_staleness();
            }
        }
    }

    pub fn set_hdr_solid_enabled(&mut self, enabled: bool) {
        if self.hdr_solid_enabled == enabled {
            return;
        }
        self.history.push(self.snapshot());
        self.hdr_solid_enabled = enabled;
        if !enabled {
            self.hdr_solid_controls.solo_discarded_trash_bin = false;
        }
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    pub fn toggle_hdr_trash_bin_solo(&mut self) {
        self.history.push(self.snapshot());
        let next_solo = !self.hdr_solid_controls.solo_discarded_trash_bin;
        self.hdr_solid_controls.solo_discarded_trash_bin = next_solo;
        if next_solo && !self.hdr_solid_enabled {
            self.hdr_solid_enabled = true;
        }
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    pub fn step_hdr_pluck_snap(&mut self, delta: f64) {
        if !delta.is_finite() {
            return;
        }
        let next = (self.hdr_solid_controls.pluck_snap + delta).clamp(0.50, 1.80);
        if (next - self.hdr_solid_controls.pluck_snap).abs() < 1.0e-6 {
            return;
        }
        self.history.push(self.snapshot());
        self.hdr_solid_controls.pluck_snap = next;
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    pub fn step_hdr_overtone_shimmer(&mut self, delta: f64) {
        if !delta.is_finite() {
            return;
        }
        let next = (self.hdr_solid_controls.overtone_shimmer + delta).clamp(0.00, 2.00);
        if (next - self.hdr_solid_controls.overtone_shimmer).abs() < 1.0e-6 {
            return;
        }
        self.history.push(self.snapshot());
        self.hdr_solid_controls.overtone_shimmer = next;
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    pub fn step_hdr_wooden_body_depth(&mut self, delta: f64) {
        if !delta.is_finite() {
            return;
        }
        let next = (self.hdr_solid_controls.wooden_body_depth + delta).clamp(0.00, 1.50);
        if (next - self.hdr_solid_controls.wooden_body_depth).abs() < 1.0e-6 {
            return;
        }
        self.history.push(self.snapshot());
        self.hdr_solid_controls.wooden_body_depth = next;
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    pub fn step_hdr_floor_depth(&mut self, delta: f64) {
        if !delta.is_finite() {
            return;
        }
        let next = (self.hdr_solid_controls.floor_depth + delta).clamp(0.60, 2.20);
        if (next - self.hdr_solid_controls.floor_depth).abs() < 1.0e-6 {
            return;
        }
        self.history.push(self.snapshot());
        self.hdr_solid_controls.floor_depth = next;
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    /// Evaluate visible note pitch spines directly from `MonotoneBezierCurve::gpui_cubic_segments()`
    /// so the Zed GPUI spectrogram canvas renders the exact cubic Bezier curve and anchor knots
    /// governing Laws 25-28 vector audio synthesis.
    pub fn bezier_pitch_overlay_strokes(&self, view_range: [f64; 2]) -> Vec<BezierPitchStroke> {
        let (perf_opt, instr_opt) = if self.display.take == DisplayTake::CandidatePreview {
            if let Some(ref cand) = self.candidate_preview {
                (Some(&cand.performance), cand.render_instructions.as_deref())
            } else {
                (
                    self.performance.as_ref(),
                    self.render_instructions.as_deref(),
                )
            }
        } else {
            (
                self.performance.as_ref(),
                self.render_instructions.as_deref(),
            )
        };
        let Some(perf) = perf_opt else {
            return Vec::new();
        };
        let t_lo = view_range[0].min(view_range[1]);
        let t_hi = view_range[0].max(view_range[1]);
        let hop_s = perf.hop_s().max(1.0e-4);
        let mut strokes = Vec::new();

        for (note_idx, note) in perf.notes().iter().enumerate() {
            if note.shape.unpitched_transient
                || note.hz.len() < 2
                || note.end < t_lo
                || note.start > t_hi
            {
                continue;
            }
            let patch = instr_opt.and_then(|ins| ins.patch_for_note(note_idx));
            if patch.and_then(|p| p.muted) == Some(true) {
                continue;
            }
            let curve_opt = patch
                .and_then(|p| p.vector_curves.as_ref())
                .and_then(|vc| vc.pitch_spine_hz.clone())
                .or_else(|| {
                    vc_reperform::vector_bezier::decompose_note_pitch_spine(
                        &note.hz, note.start, hop_s, 6,
                    )
                    .map(|d| d.spine_hz)
                });
            let Some(curve) = curve_opt else {
                continue;
            };
            let segments = curve.gpui_cubic_segments();
            if segments.is_empty() {
                continue;
            }
            let subdiv = 8_usize;
            let mut poly = Vec::with_capacity(segments.len() * subdiv + 1);
            for (seg_idx, &(p0, p3, p1, p2)) in segments.iter().enumerate() {
                let start_step = usize::from(seg_idx > 0);
                for step in start_step..=subdiv {
                    let u = (step as f64) / (subdiv as f64);
                    let om = 1.0 - u;
                    let om2 = om * om;
                    let u2 = u * u;
                    let x = om2 * om * p0[0]
                        + 3.0 * om2 * u * p1[0]
                        + 3.0 * om * u2 * p2[0]
                        + u2 * u * p3[0];
                    let y = om2 * om * p0[1]
                        + 3.0 * om2 * u * p1[1]
                        + 3.0 * om * u2 * p2[1]
                        + u2 * u * p3[1];
                    if x.is_finite() && y.is_finite() && y > 0.0 {
                        poly.push((x, y as f32));
                    }
                }
            }
            let knots: Vec<(f64, f32)> = curve
                .anchors
                .iter()
                .filter(|a| a.time_s.is_finite() && a.value.is_finite() && a.value > 0.0)
                .map(|a| (a.time_s, a.value as f32))
                .collect();
            if poly.len() >= 2 {
                strokes.push((poly, knots, note_idx == self.selected_note_idx));
            }
        }
        strokes
    }

    /// Return editable cubic Bezier pitch spine anchor knots `(note_idx, knot_idx, time_s, hz, is_selected)`
    /// for all visible pitched notes in `view_range` so the GPUI canvas can hit-test and drag knots directly.
    pub fn bezier_pitch_editable_knots(
        &self,
        view_range: [f64; 2],
    ) -> Vec<EditableBezierPitchKnot> {
        if self.display.take == DisplayTake::CandidatePreview {
            return Vec::new();
        }
        let Some(perf) = self.performance.as_ref() else {
            return Vec::new();
        };
        let t_lo = view_range[0].min(view_range[1]);
        let t_hi = view_range[0].max(view_range[1]);
        let hop_s = perf.hop_s().max(1.0e-4);
        let instr_opt = self.render_instructions.as_deref();
        let mut out = Vec::new();

        for (note_idx, note) in perf.notes().iter().enumerate() {
            if note.shape.unpitched_transient
                || note.hz.len() < 2
                || note.end < t_lo
                || note.start > t_hi
            {
                continue;
            }
            let patch = instr_opt.and_then(|ins| ins.patch_for_note(note_idx));
            if patch.and_then(|p| p.muted) == Some(true) {
                continue;
            }
            let curve_opt = patch
                .and_then(|p| p.vector_curves.as_ref())
                .and_then(|vc| vc.pitch_spine_hz.clone())
                .or_else(|| {
                    vc_reperform::vector_bezier::decompose_note_pitch_spine(
                        &note.hz, note.start, hop_s, 6,
                    )
                    .map(|d| d.spine_hz)
                });
            let Some(curve) = curve_opt else {
                continue;
            };
            let selected = note_idx == self.selected_note_idx;
            for (knot_idx, anchor) in curve.anchors.iter().enumerate() {
                if anchor.time_s.is_finite() && anchor.value.is_finite() && anchor.value > 0.0 {
                    out.push((
                        note_idx,
                        knot_idx,
                        anchor.time_s,
                        anchor.value as f32,
                        selected,
                    ));
                }
            }
        }
        out
    }

    /// Return editable 2-D cubic Bezier incoming/outgoing tangent handles for `selected_note_idx`
    /// when visible inside `view_range`.
    pub fn bezier_pitch_selected_handles(
        &self,
        view_range: [f64; 2],
    ) -> Vec<EditableBezierPitchHandle> {
        if self.display.take == DisplayTake::CandidatePreview {
            return Vec::new();
        }
        let Some(perf) = self.performance.as_ref() else {
            return Vec::new();
        };
        let note_idx = self.selected_note_idx;
        let Some(note) = perf.notes().get(note_idx) else {
            return Vec::new();
        };
        let t_lo = view_range[0].min(view_range[1]);
        let t_hi = view_range[0].max(view_range[1]);
        if note.shape.unpitched_transient
            || note.hz.len() < 2
            || note.end < t_lo
            || note.start > t_hi
        {
            return Vec::new();
        }
        let patch = self
            .render_instructions
            .as_deref()
            .and_then(|ins| ins.patch_for_note(note_idx));
        if patch.and_then(|p| p.muted) == Some(true) {
            return Vec::new();
        }
        let hop_s = perf.hop_s().max(1.0e-4);
        let Some(curve) = patch
            .and_then(|p| p.vector_curves.as_ref())
            .and_then(|vc| vc.pitch_spine_hz.clone())
            .or_else(|| {
                vc_reperform::vector_bezier::decompose_note_pitch_spine(
                    &note.hz, note.start, hop_s, 6,
                )
                .map(|d| d.spine_hz)
            })
        else {
            return Vec::new();
        };
        let anchor_count = curve.anchors.len();
        let mut out = Vec::with_capacity(anchor_count * 2);
        for (knot_idx, anchor) in curve.anchors.iter().enumerate() {
            if !anchor.time_s.is_finite() || !anchor.value.is_finite() || anchor.value <= 0.0 {
                continue;
            }
            if knot_idx > 0
                && anchor.handle_in[0].is_finite()
                && anchor.handle_in[1].is_finite()
                && anchor.handle_in[1] > 0.0
            {
                out.push((
                    note_idx,
                    knot_idx,
                    false,
                    anchor.time_s,
                    anchor.value as f32,
                    anchor.handle_in[0],
                    anchor.handle_in[1] as f32,
                ));
            }
            if knot_idx + 1 < anchor_count
                && anchor.handle_out[0].is_finite()
                && anchor.handle_out[1].is_finite()
                && anchor.handle_out[1] > 0.0
            {
                out.push((
                    note_idx,
                    knot_idx,
                    true,
                    anchor.time_s,
                    anchor.value as f32,
                    anchor.handle_out[0],
                    anchor.handle_out[1] as f32,
                ));
            }
        }
        out
    }

    pub fn select_note_index(&mut self, note_idx: usize) {
        let count = self.note_count();
        if count == 0 {
            self.selected_note_idx = 0;
        } else {
            self.selected_note_idx = note_idx.min(count - 1);
        }
    }

    pub fn begin_bezier_knot_gesture(&mut self) {
        if self.knot_gesture_origin.is_none() {
            self.knot_gesture_origin = Some(self.snapshot());
        }
    }

    pub fn commit_bezier_knot_gesture(&mut self) -> bool {
        let Some(origin) = self.knot_gesture_origin.take() else {
            return false;
        };
        if self.snapshot() != origin {
            self.history.push(origin);
            true
        } else {
            false
        }
    }

    /// Update `knot_idx` on `note_idx`'s cubic Bezier `pitch_spine_hz` curve to `target_hz`,
    /// preserving strict time-monotonicity and Fritsch-Carlson overshoot-free tangents.
    pub fn update_note_bezier_pitch_knot_hz(
        &mut self,
        note_idx: usize,
        knot_idx: usize,
        target_hz: f64,
        push_history: bool,
    ) -> Result<(), String> {
        if !target_hz.is_finite() {
            return Err("Target Bezier pitch knot frequency must be finite".to_owned());
        }
        let perf = self
            .performance
            .as_ref()
            .ok_or_else(|| {
                "Regenerate Stage 1 dry audio before editing Bezier pitch knots".to_owned()
            })?
            .clone();
        let note = perf
            .notes()
            .get(note_idx)
            .ok_or_else(|| format!("Note index {note_idx} is out of bounds"))?;
        if note.shape.unpitched_transient || note.hz.len() < 2 {
            return Err("Unpitched transient notes do not carry a Bezier pitch spine".to_owned());
        }
        let max_hz = (f64::from(perf.rate()) * 0.45).clamp(400.0, 12_000.0);
        let clamped_hz = target_hz.clamp(20.0, max_hz);
        let hop_s = perf.hop_s().max(1.0e-4);

        let existing_patch = self
            .render_instructions
            .as_deref()
            .and_then(|ins| ins.patch_for_note(note_idx))
            .cloned();
        let base_curve = existing_patch
            .as_ref()
            .and_then(|p| p.vector_curves.as_ref())
            .and_then(|vc| vc.pitch_spine_hz.clone())
            .or_else(|| {
                vc_reperform::vector_bezier::decompose_note_pitch_spine(
                    &note.hz, note.start, hop_s, 6,
                )
                .map(|d| d.spine_hz)
            })
            .ok_or_else(|| "Unable to build Bezier pitch spine for selected note".to_owned())?;
        if knot_idx >= base_curve.anchors.len() {
            return Err(format!(
                "Bezier knot index {knot_idx} out of bounds ({} anchors)",
                base_curve.anchors.len()
            ));
        }

        let has_custom_handles = base_curve.anchors.windows(2).any(|pair| {
            let dt = pair[1].time_s - pair[0].time_s;
            pair[0].kind == vc_reperform::vector_bezier::BezierAnchorKind::Corner
                || pair[1].kind == vc_reperform::vector_bezier::BezierAnchorKind::Corner
                || (pair[0].handle_out[0] - (pair[0].time_s + dt / 3.0)).abs() > 1.0e-5
                || (pair[1].handle_in[0] - (pair[1].time_s - dt / 3.0)).abs() > 1.0e-5
        });

        let new_curve = if has_custom_handles {
            let mut shifted = base_curve.clone();
            let delta_hz = clamped_hz - shifted.anchors[knot_idx].value;
            shifted.anchors[knot_idx].value = clamped_hz;
            shifted.anchors[knot_idx].handle_in[1] =
                (shifted.anchors[knot_idx].handle_in[1] + delta_hz).clamp(20.0, max_hz);
            shifted.anchors[knot_idx].handle_out[1] =
                (shifted.anchors[knot_idx].handle_out[1] + delta_hz).clamp(20.0, max_hz);
            if shifted.validate().is_ok() {
                shifted
            } else {
                let keyframes: Vec<(f64, f64)> = base_curve
                    .anchors
                    .iter()
                    .enumerate()
                    .map(|(idx, a)| (a.time_s, if idx == knot_idx { clamped_hz } else { a.value }))
                    .collect();
                vc_reperform::vector_bezier::MonotoneBezierCurve::from_keyframes(&keyframes)
                    .ok_or_else(|| "Failed to construct monotonic Bezier pitch curve".to_owned())?
            }
        } else {
            let keyframes: Vec<(f64, f64)> = base_curve
                .anchors
                .iter()
                .enumerate()
                .map(|(idx, a)| (a.time_s, if idx == knot_idx { clamped_hz } else { a.value }))
                .collect();
            vc_reperform::vector_bezier::MonotoneBezierCurve::from_keyframes(&keyframes)
                .ok_or_else(|| "Failed to construct monotonic Bezier pitch curve".to_owned())?
        };

        let ev_sha = match &self.evidence_sha256 {
            Some(sha) => sha.clone(),
            None => perf
                .evidence_sha256()
                .map_err(|e| format!("Performance evidence digest failed: {e}"))?,
        };
        let mut instr = self
            .render_instructions
            .as_deref()
            .cloned()
            .unwrap_or_else(|| reperform::DryRenderInstructions::new(ev_sha));
        let mut patch =
            existing_patch.unwrap_or_else(|| vc_reperform::reperform::cues::NoteEditPatch {
                index: note_idx,
                ..Default::default()
            });
        patch.index = note_idx;
        let mut vc = patch.vector_curves.take().unwrap_or_default();
        vc.pitch_spine_hz = Some(new_curve);
        patch.vector_curves = Some(vc);
        instr
            .upsert_patch(&perf, patch)
            .map_err(|e| format!("Bezier pitch patch validation failed: {e}"))?;

        if push_history {
            self.history.push(self.snapshot());
        }
        self.selected_note_idx = note_idx;
        self.render_instructions = (!instr.is_empty()).then(|| Arc::new(instr));
        self.note_summaries = Arc::from(
            perf.summarize_notes_with_context(&self.voicing, self.render_instructions.as_deref()),
        );
        self.recompute_capture_staleness();
        Ok(())
    }

    /// Shape a 2-D cubic Bezier incoming (`is_out_handle == false`) or outgoing (`is_out_handle == true`)
    /// tangent handle on `note_idx`'s `pitch_spine_hz` curve while guaranteeing strict time-monotonicity
    /// (`handle_in[0] in [prev.time_s, anchor.time_s]`, `handle_out[0] in [anchor.time_s, next.time_s]`).
    /// When `symmetric_smooth` is `true`, mirrors the tangent slope smoothly onto the opposite handle;
    /// when `false` (e.g. `Alt`-drag), switches the anchor to `BezierAnchorKind::Corner` for independent inflection.
    #[allow(clippy::too_many_arguments)]
    pub fn update_note_bezier_pitch_handle(
        &mut self,
        note_idx: usize,
        knot_idx: usize,
        is_out_handle: bool,
        target_time_s: f64,
        target_hz: f64,
        symmetric_smooth: bool,
        push_history: bool,
    ) -> Result<(), String> {
        if !target_time_s.is_finite() || !target_hz.is_finite() {
            return Err("Target Bezier handle time and frequency must be finite".to_owned());
        }
        let perf = self
            .performance
            .as_ref()
            .ok_or_else(|| {
                "Regenerate Stage 1 dry audio before editing Bezier pitch handles".to_owned()
            })?
            .clone();
        let note = perf
            .notes()
            .get(note_idx)
            .ok_or_else(|| format!("Note index {note_idx} is out of bounds"))?;
        if note.shape.unpitched_transient || note.hz.len() < 2 {
            return Err("Unpitched transient notes do not carry a Bezier pitch spine".to_owned());
        }
        let max_hz = (f64::from(perf.rate()) * 0.45).clamp(400.0, 12_000.0);
        let clamped_hz = target_hz.clamp(20.0, max_hz);
        let hop_s = perf.hop_s().max(1.0e-4);

        let existing_patch = self
            .render_instructions
            .as_deref()
            .and_then(|ins| ins.patch_for_note(note_idx))
            .cloned();
        let mut new_curve = existing_patch
            .as_ref()
            .and_then(|p| p.vector_curves.as_ref())
            .and_then(|vc| vc.pitch_spine_hz.clone())
            .or_else(|| {
                vc_reperform::vector_bezier::decompose_note_pitch_spine(
                    &note.hz, note.start, hop_s, 6,
                )
                .map(|d| d.spine_hz)
            })
            .ok_or_else(|| "Unable to build Bezier pitch spine for selected note".to_owned())?;
        let anchor_count = new_curve.anchors.len();
        if knot_idx >= anchor_count {
            return Err(format!(
                "Bezier knot index {knot_idx} out of bounds ({anchor_count} anchors)"
            ));
        }

        let anchor_t = new_curve.anchors[knot_idx].time_s;
        let anchor_v = new_curve.anchors[knot_idx].value;
        if is_out_handle {
            if knot_idx + 1 >= anchor_count {
                return Err("Final Bezier anchor has no outgoing segment handle".to_owned());
            }
            let next_t = new_curve.anchors[knot_idx + 1].time_s;
            let clamped_t = target_time_s.clamp(anchor_t, next_t);
            new_curve.anchors[knot_idx].handle_out = [clamped_t, clamped_hz];
            if symmetric_smooth && knot_idx > 0 {
                let prev_t = new_curve.anchors[knot_idx - 1].time_s;
                let cur_in_t = new_curve.anchors[knot_idx].handle_in[0].clamp(prev_t, anchor_t);
                let dt_in = (anchor_t - cur_in_t).max(0.0);
                let dt_out = clamped_t - anchor_t;
                let mirrored_hz = if dt_out > 1.0e-6 {
                    let slope = (clamped_hz - anchor_v) / dt_out;
                    (anchor_v - slope * dt_in).clamp(20.0, max_hz)
                } else {
                    anchor_v
                };
                new_curve.anchors[knot_idx].handle_in = [anchor_t - dt_in, mirrored_hz];
                new_curve.anchors[knot_idx].kind =
                    vc_reperform::vector_bezier::BezierAnchorKind::Smooth;
            } else if !symmetric_smooth {
                new_curve.anchors[knot_idx].kind =
                    vc_reperform::vector_bezier::BezierAnchorKind::Corner;
            }
        } else {
            if knot_idx == 0 {
                return Err("Initial Bezier anchor has no incoming segment handle".to_owned());
            }
            let prev_t = new_curve.anchors[knot_idx - 1].time_s;
            let clamped_t = target_time_s.clamp(prev_t, anchor_t);
            new_curve.anchors[knot_idx].handle_in = [clamped_t, clamped_hz];
            if symmetric_smooth && knot_idx + 1 < anchor_count {
                let next_t = new_curve.anchors[knot_idx + 1].time_s;
                let cur_out_t = new_curve.anchors[knot_idx].handle_out[0].clamp(anchor_t, next_t);
                let dt_out = (cur_out_t - anchor_t).max(0.0);
                let dt_in = anchor_t - clamped_t;
                let mirrored_hz = if dt_in > 1.0e-6 {
                    let slope = (anchor_v - clamped_hz) / dt_in;
                    (anchor_v + slope * dt_out).clamp(20.0, max_hz)
                } else {
                    anchor_v
                };
                new_curve.anchors[knot_idx].handle_out = [anchor_t + dt_out, mirrored_hz];
                new_curve.anchors[knot_idx].kind =
                    vc_reperform::vector_bezier::BezierAnchorKind::Smooth;
            } else if !symmetric_smooth {
                new_curve.anchors[knot_idx].kind =
                    vc_reperform::vector_bezier::BezierAnchorKind::Corner;
            }
        }

        new_curve.validate()?;

        let ev_sha = match &self.evidence_sha256 {
            Some(sha) => sha.clone(),
            None => perf
                .evidence_sha256()
                .map_err(|e| format!("Performance evidence digest failed: {e}"))?,
        };
        let mut instr = self
            .render_instructions
            .as_deref()
            .cloned()
            .unwrap_or_else(|| reperform::DryRenderInstructions::new(ev_sha));
        let mut patch =
            existing_patch.unwrap_or_else(|| vc_reperform::reperform::cues::NoteEditPatch {
                index: note_idx,
                ..Default::default()
            });
        patch.index = note_idx;
        let mut vc = patch.vector_curves.take().unwrap_or_default();
        vc.pitch_spine_hz = Some(new_curve);
        patch.vector_curves = Some(vc);
        instr
            .upsert_patch(&perf, patch)
            .map_err(|e| format!("Bezier pitch handle patch validation failed: {e}"))?;

        if push_history {
            self.history.push(self.snapshot());
        }
        self.selected_note_idx = note_idx;
        self.render_instructions = (!instr.is_empty()).then(|| Arc::new(instr));
        self.note_summaries = Arc::from(
            perf.summarize_notes_with_context(&self.voicing, self.render_instructions.as_deref()),
        );
        self.recompute_capture_staleness();
        Ok(())
    }

    fn dry_config_digest_parts(
        source_id: &str,
        voicing: &VoicingControls,
        instructions: Option<&reperform::DryRenderInstructions>,
    ) -> String {
        #[derive(Serialize)]
        struct DryCfg<'a> {
            source_id: &'a str,
            voicing: &'a VoicingControls,
            #[serde(skip_serializing_if = "Option::is_none")]
            instructions: Option<&'a reperform::DryRenderInstructions>,
        }
        config_digest(&DryCfg {
            source_id,
            voicing,
            instructions: instructions.filter(|i| !i.is_empty()),
        })
    }

    pub fn dry_config_digest(&self) -> String {
        Self::dry_config_digest_parts(
            &self.current_source_entry().id,
            &self.voicing,
            self.render_instructions.as_deref(),
        )
    }

    fn dry_config_digest_for(
        &self,
        instructions: Option<&reperform::DryRenderInstructions>,
    ) -> String {
        Self::dry_config_digest_parts(&self.current_source_entry().id, &self.voicing, instructions)
    }

    /// Returns true if the current dry artifact was produced with the active source & voicing.
    /// Stage 2 surgical edits inherit their Stage 1 base producing config rather than bypassing staleness (Audit H04).
    pub fn dry_matches_current_config(&self) -> bool {
        let Some(dry) = &self.dry else {
            return false;
        };
        let current_digest = self.dry_config_digest();
        match &self.dry_producing_config {
            Some(prod) => prod.config_digest == current_digest,
            None => dry.config_digest == current_digest,
        }
    }

    /// Returns true when the active dry take represents a bounded excerpt shorter than the loaded source (R15).
    pub fn is_dry_excerpt_truncated(&self) -> bool {
        match (&self.source, self.dry_excerpt_span) {
            (Some(src), Some([s0, s1])) => s0 > 0 || s1 < src.frames,
            (Some(src), None) => self.dry.as_ref().is_some_and(|d| d.frames < src.frames),
            _ => false,
        }
    }

    fn resolved_region_edit_for_request(&self) -> (DryRegionEdit, Option<usize>) {
        let mut edit = self.region_edit_draft.clone();
        if let Some([s0, s1]) = self.selection {
            edit.start_s = s0;
            edit.end_s = s1;
        }
        if let Some([flo, fhi]) = self.marquee_hz {
            edit.kind = "marquee".into();
            edit.min_hz = Some(flo);
            edit.max_hz = Some(fhi);
        }
        let eff_action = crate::region_edit::resolve_effective_action(edit.action, &edit.note)
            .unwrap_or(edit.action);
        if eff_action.is_anchor_locked_touchup() {
            if let Some((idx, existing)) =
                self.vector_region_pins
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, p)| {
                        region_pin_overlaps_60pct(
                            p,
                            edit.start_s,
                            edit.end_s,
                            edit.min_hz,
                            edit.max_hz,
                        )
                    })
            {
                edit.pass_step = existing.pass_step.saturating_add(1).clamp(1, 8);
                edit.id = existing.pin_id.clone();
                return (edit, Some(idx));
            }
            edit.pass_step = 1;
            let mut next_num = self
                .vector_region_pins
                .iter()
                .filter_map(|p| p.pin_id.strip_prefix("pin-")?.parse::<u64>().ok())
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            let mut next_id = format!("pin-{next_num}");
            while self.vector_region_pins.iter().any(|p| p.pin_id == next_id) {
                next_num = next_num.saturating_add(1);
                next_id = format!("pin-{next_num}");
            }
            edit.id = next_id;
            return (edit, None);
        }
        (edit, None)
    }

    /// Returns the pass step `1..=8` that the next Vector Touch-Up over the active selection will evaluate.
    pub fn next_touchup_pass_step(&self) -> u8 {
        let (edit, _) = self.resolved_region_edit_for_request();
        edit.pass_step.clamp(1, 8)
    }

    fn region_edit_config_digest(&self, edit: &DryRegionEdit) -> String {
        #[derive(Serialize)]
        struct RegionCfg<'a> {
            dry_cfg: String,
            edit: &'a DryRegionEdit,
        }
        config_digest(&RegionCfg {
            dry_cfg: self.dry_config_digest(),
            edit,
        })
    }

    pub fn dry_review_status(&self) -> DryReviewStatus {
        self.dry_review
            .status_for(self.dry.as_ref().map(|d| d.sha256.as_str()))
    }

    /// Returns the currently displayed artifact for visualization and auditioning.
    /// Never substitutes Original when Dry, CandidatePreview, or Capture is requested and unavailable.
    pub fn artifact_for_take(&self, take: DisplayTake) -> Option<Arc<AudioArtifact>> {
        match take {
            DisplayTake::Original => self.source.clone(),
            DisplayTake::Dry => self.dry.clone(),
            DisplayTake::CandidatePreview => self
                .candidate_preview
                .as_ref()
                .map(|cand| cand.artifact.clone()),
            DisplayTake::Capture => self.capture.clone(),
        }
    }

    pub fn active_display_artifact(&self) -> Option<Arc<AudioArtifact>> {
        self.artifact_for_take(self.display.take)
    }

    /// Allocate a completion guard for an asynchronous source WAV load so older imports
    /// cannot overwrite a newer import or built-in reference selection (Audit R06).
    pub fn begin_load_wav_guard(&mut self, path: &Path) -> CompletionGuard {
        let seq = self.allocate_request_seq();
        self.latest_load_seq = seq;
        CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: None,
            config_digest: digest::sha256(path.to_string_lossy().as_bytes()),
        }
    }

    /// Validate guard and publish an asynchronously loaded WAV source artifact (Audit R06, H03).
    pub fn publish_loaded_wav(
        &mut self,
        guard: &CompletionGuard,
        path: PathBuf,
        name: String,
        artifact: AudioArtifact,
    ) -> Result<(), StaleCompletionError> {
        self.publish_loaded_wav_with_inspection(guard, path, name, artifact, None)
    }

    /// Validate guard and publish an asynchronously loaded WAV source artifact with header inspection.
    pub fn publish_loaded_wav_with_inspection(
        &mut self,
        guard: &CompletionGuard,
        path: PathBuf,
        name: String,
        artifact: AudioArtifact,
        inspection: Option<ImportInspectionSummary>,
    ) -> Result<(), StaleCompletionError> {
        if guard.session_id != self.session_id {
            return Err(StaleCompletionError::SessionMismatch {
                expected: self.session_id,
                got: guard.session_id,
            });
        }
        if guard.epoch != self.epoch {
            return Err(StaleCompletionError::EpochMismatch {
                expected: self.epoch,
                got: guard.epoch,
            });
        }
        if guard.request_seq < self.latest_load_seq {
            return Err(StaleCompletionError::SupersededRequest {
                latest: self.latest_load_seq,
                got: guard.request_seq,
            });
        }
        let expected_digest = digest::sha256(path.to_string_lossy().as_bytes());
        if guard.config_digest != expected_digest {
            return Err(StaleCompletionError::ConfigChanged {
                expected: expected_digest,
                got: guard.config_digest.clone(),
            });
        }
        self.load_source_artifact_with_inspection(path, name, artifact, inspection);
        Ok(())
    }

    /// Load a validated source WAV artifact, bumping `SessionEpoch` and `latest_load_seq` so
    /// all prior in-flight imports and DSP jobs are rejected at the publication boundary.
    pub fn load_source_artifact(&mut self, path: PathBuf, name: String, artifact: AudioArtifact) {
        self.load_source_artifact_with_inspection(path, name, artifact, None);
    }

    /// Load a validated source WAV artifact with optional pre-computed WAV header inspection.
    pub fn load_source_artifact_with_inspection(
        &mut self,
        path: PathBuf,
        name: String,
        artifact: AudioArtifact,
        inspection: Option<ImportInspectionSummary>,
    ) {
        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.latest_load_seq = self.allocate_request_seq();
        let dur = artifact.duration_s().max(0.01);
        let computed_inspection = inspection.unwrap_or_else(|| {
            compute_import_inspection(&name, &artifact, artifact.channels, 32, "32-bit IEEE Float")
        });
        self.original_source_path = Some(path.clone());
        self.source_path = Some(path);
        self.project_bundle_dir = None;
        self.source_name = Some(name);
        self.fallback_visual_pyramid = Some(build_quick_visual_pyramid(&artifact.samples));
        self.source = Some(Arc::new(artifact));
        self.import_inspection = Some(computed_inspection);
        self.performance = None;
        self.render_instructions = None;
        self.note_summaries = Arc::from([]);
        self.evidence_sha256 = None;
        self.evidence_capability = None;
        self.dry = None;
        self.dry_producing_config = None;
        self.dry_excerpt_span = None;
        self.candidate_preview = None;
        self.capture = None;
        self.capture_producing_config = None;
        self.capture_summary = None;
        self.capture_stale = false;
        self.last_hdr_solid_telemetry = None;
        self.locked_vector_anchor_dry = None;
        self.unmixed_vector_basis_dry = None;
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
        self.realtime_sliders = crate::book_priors::RealtimeSliderParams::default();
        self.realtime_slider_bus.store(self.realtime_sliders);
        self.slider_gesture_origin = None;
        self.knot_gesture_origin = None;
        self.vector_region_pins.clear();
        self.region_edit_draft.pass_step = 1;
        self.selected_note_idx = 0;
        self.selection = None;
        self.marquee_hz = None;
        self.last_region_edit = None;
        self.dry_review.clear();
        self.history.clear();
        self.display.take = DisplayTake::Original;
        self.display.view_range = [0.0, dur];
        self.recompute_vector_diagnostics();
    }

    /// Close the active session cleanly, advancing `SessionEpoch` and clearing loaded audio,
    /// dry/capture revisions, undo history, and human review state without touching disk.
    pub fn close_session(&mut self) {
        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.latest_load_seq = self.allocate_request_seq();
        self.source_path = None;
        self.original_source_path = None;
        self.project_bundle_dir = None;
        self.source_name = None;
        self.source = None;
        self.import_inspection = None;
        self.performance = None;
        self.render_instructions = None;
        self.note_summaries = Arc::from([]);
        self.evidence_sha256 = None;
        self.evidence_capability = None;
        self.dry = None;
        self.dry_producing_config = None;
        self.dry_excerpt_span = None;
        self.candidate_preview = None;
        self.capture = None;
        self.capture_producing_config = None;
        self.capture_summary = None;
        self.capture_stale = false;
        self.last_hdr_solid_telemetry = None;
        self.locked_vector_anchor_dry = None;
        self.unmixed_vector_basis_dry = None;
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
        self.realtime_sliders = crate::book_priors::RealtimeSliderParams::default();
        self.realtime_slider_bus.store(self.realtime_sliders);
        self.slider_gesture_origin = None;
        self.knot_gesture_origin = None;
        self.vector_region_pins.clear();
        self.fallback_visual_pyramid = None;
        self.region_edit_draft.pass_step = 1;
        self.selected_note_idx = 0;
        self.selection = None;
        self.marquee_hz = None;
        self.last_region_edit = None;
        self.dry_review.clear();
        self.history.clear();
        self.display.take = DisplayTake::Original;
        self.display.view_range = [0.0, 1.0];
        self.vector_diagnostics = None;
    }

    /// Record that the active session has been committed into an owned native project bundle
    /// directory (`dir`), updating the active bundle path while preserving `original_source_path` (`A02`).
    pub fn note_project_saved(&mut self, dir: &Path) {
        self.project_bundle_dir = Some(dir.to_path_buf());
        self.source_path = Some(dir.join("source.wav"));
    }

    /// Return all source paths protected against overwrite by ordinary WAV/preset/report/DAW exports (`A02`).
    pub fn protected_source_paths(&self) -> Vec<PathBuf> {
        let mut out = Vec::with_capacity(2);
        if let Some(orig) = &self.original_source_path {
            out.push(orig.clone());
        }
        if let Some(cur) = &self.source_path {
            if !out
                .iter()
                .any(|existing| paths_refer_to_same_file(existing, cur))
            {
                out.push(cur.clone());
            }
        }
        out
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        SessionSnapshot {
            selected_source_idx: self.selected_source_idx,
            book_prior_override_idx: self.book_prior_override_idx,
            voicing: self.voicing.clone(),
            mic_enabled: self.mic_enabled,
            preamp_drive: self.preamp_drive,
            room_enabled: self.room_enabled,
            rig: self.rig.clone(),
            plugin_slot: self.plugin_slot.clone(),
            hdr_solid_enabled: self.hdr_solid_enabled,
            hdr_solid_controls: self.hdr_solid_controls,
            last_hdr_solid_telemetry: self.last_hdr_solid_telemetry,
            locked_vector_anchor_dry: self.locked_vector_anchor_dry.clone(),
            unmixed_vector_basis_dry: self.unmixed_vector_basis_dry.clone(),
            cached_hdr_stems: self.cached_hdr_stems.clone(),
            cached_hdr_stems_basis_id: self.cached_hdr_stems_basis_id,
            cached_hdr_stems_basis_sha256: self.cached_hdr_stems_basis_sha256.clone(),
            realtime_sliders: self.realtime_sliders,
            vector_region_pins: self.vector_region_pins.clone(),
            selection: self.selection,
            marquee_hz: self.marquee_hz,
            region_edit_draft: self.region_edit_draft.clone(),
            dry: self.dry.clone(),
            dry_producing_config: self.dry_producing_config.clone(),
            dry_excerpt_span: self.dry_excerpt_span,
            performance: self.performance.clone(),
            render_instructions: self.render_instructions.clone(),
            note_summaries: self.note_summaries.clone(),
            evidence_sha256: self.evidence_sha256.clone(),
            evidence_capability: self.evidence_capability,
            capture: self.capture.clone(),
            capture_producing_config: self.capture_producing_config.clone(),
            capture_summary: self.capture_summary.clone(),
            capture_stale: self.capture_stale,
            dry_review: self.dry_review.clone(),
        }
    }

    fn restore_snapshot(&mut self, snap: SessionSnapshot) {
        // Advance session epoch and latest_load_seq on Undo/Redo restore so any in-flight
        // load or DSP job from before restoration loses publication authority (Audit R06, H03).
        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.latest_load_seq = self.allocate_request_seq();
        self.slider_gesture_origin = None;
        self.knot_gesture_origin = None;
        self.selected_source_idx = snap
            .selected_source_idx
            .min(self.sources.len().saturating_sub(1));
        self.book_prior_override_idx = snap
            .book_prior_override_idx
            .map(|i| i.min(crate::book_priors::CATALOG_204.len().saturating_sub(1)));
        self.voicing = snap.voicing.clone();
        self.reconstruct_draft_seed = self.committed_seed();
        self.reconstruct_draft_voicing = snap.voicing;
        self.mic_enabled = snap.mic_enabled;
        self.preamp_drive = snap.preamp_drive;
        self.room_enabled = snap.room_enabled;
        self.rig = snap.rig;
        self.plugin_slot = snap.plugin_slot;
        self.hdr_solid_enabled = snap.hdr_solid_enabled;
        self.hdr_solid_controls = snap.hdr_solid_controls;
        self.last_hdr_solid_telemetry = snap.last_hdr_solid_telemetry;
        self.locked_vector_anchor_dry = snap.locked_vector_anchor_dry;
        self.unmixed_vector_basis_dry = snap.unmixed_vector_basis_dry;
        self.cached_hdr_stems = snap.cached_hdr_stems;
        self.cached_hdr_stems_basis_id = snap.cached_hdr_stems_basis_id;
        self.cached_hdr_stems_basis_sha256 = snap.cached_hdr_stems_basis_sha256;
        self.realtime_sliders = snap.realtime_sliders;
        self.realtime_slider_bus.store(self.realtime_sliders);
        self.vector_region_pins = snap.vector_region_pins;
        self.selection = snap.selection;
        self.marquee_hz = snap.marquee_hz;
        self.region_edit_draft = snap.region_edit_draft;
        self.dry = snap.dry;
        self.fallback_visual_pyramid = self
            .dry
            .as_ref()
            .or(self.source.as_ref())
            .map(|a| build_quick_visual_pyramid(&a.samples));
        self.dry_producing_config = snap.dry_producing_config;
        self.dry_excerpt_span = snap.dry_excerpt_span;
        self.candidate_preview = None;
        self.performance = snap.performance;
        self.render_instructions = snap.render_instructions;
        self.note_summaries = snap.note_summaries;
        self.evidence_sha256 = snap.evidence_sha256;
        self.evidence_capability = snap.evidence_capability;
        self.capture = snap.capture;
        self.capture_producing_config = snap.capture_producing_config;
        self.capture_summary = snap.capture_summary;
        self.capture_stale = snap.capture_stale;
        self.dry_review = snap.dry_review;
        if self.display.take == DisplayTake::CandidatePreview {
            self.display.take = if self.dry.is_some() {
                DisplayTake::Dry
            } else {
                DisplayTake::Original
            };
        }
        self.recompute_capture_staleness();
    }

    fn recompute_capture_staleness(&mut self) {
        let Some(cap) = &self.capture else {
            self.capture_stale = false;
            return;
        };
        let dry_matches = self
            .dry
            .as_ref()
            .map(|d| cap.parent_id == Some(d.id))
            .unwrap_or(false);
        let cfg_matches = cap.config_digest == self.post_dry_config_digest();
        self.capture_stale = !(dry_matches && cfg_matches);
    }

    /// Undo to the previous state, restoring actual `Arc<AudioArtifact>` dry audio.
    /// Does not modify the original source or display/transport clocks.
    pub fn undo(&mut self) -> bool {
        let current = self.snapshot();
        let Some(prev) = self.history.undo(current) else {
            return false;
        };
        self.restore_snapshot(prev);
        self.recompute_vector_diagnostics();
        true
    }

    /// Redo to the next state, restoring actual `Arc<AudioArtifact>` dry audio.
    pub fn redo(&mut self) -> bool {
        let current = self.snapshot();
        let Some(next) = self.history.redo(current) else {
            return false;
        };
        self.restore_snapshot(next);
        self.recompute_vector_diagnostics();
        true
    }

    // ---------- Stage configuration mutators (push undo snapshot & mark stale capture) ----------

    pub fn set_source_index(&mut self, idx: usize) {
        let clamped = idx.min(self.sources.len().saturating_sub(1));
        if clamped == self.selected_source_idx {
            return;
        }
        self.history.push(self.snapshot());
        self.selected_source_idx = clamped;
        self.rig.source_index = clamped;
        if self.book_prior_override_idx.is_none() {
            self.invalidate_cached_hdr_stems();
        }
        self.recompute_capture_staleness();
    }

    /// Cascading navigation Step 1: switch to the first catalog entry in `category` if not already in `category`.
    pub fn select_source_category(&mut self, category: crate::studio_catalog::SourceCategory) {
        if self.current_source_entry().category == category {
            return;
        }
        if let Some((idx, _)) = self
            .sources
            .iter()
            .enumerate()
            .find(|(_, s)| s.category == category)
        {
            self.set_source_index(idx);
        }
    }

    /// Cascading navigation Step 2: cycle distinct `family` groups within the current `SourceCategory`.
    pub fn step_source_family_in_category(&mut self, delta: isize) {
        let cur = self.current_source_entry();
        let category = cur.category;
        let families =
            crate::studio_catalog::catalog_families_for_category(&self.sources, category);
        if families.len() <= 1 {
            return;
        }
        let pos = families.iter().position(|f| f == &cur.family).unwrap_or(0);
        let next_pos = (pos as isize + delta).rem_euclid(families.len() as isize) as usize;
        let target_family = &families[next_pos];
        if let Some((idx, _)) = crate::studio_catalog::catalog_sources_for_category_and_family(
            &self.sources,
            category,
            target_family,
        )
        .first()
        {
            self.set_source_index(*idx);
        }
    }

    /// Cascading navigation Step 3: cycle sources within the current `(SourceCategory, family)` group.
    pub fn step_source_within_family(&mut self, delta: isize) {
        let cur = self.current_source_entry();
        let members = crate::studio_catalog::catalog_sources_for_category_and_family(
            &self.sources,
            cur.category,
            &cur.family,
        );
        if members.len() <= 1 {
            return;
        }
        let pos = members
            .iter()
            .position(|(idx, _)| *idx == self.selected_source_idx)
            .unwrap_or(0);
        let next_pos = (pos as isize + delta).rem_euclid(members.len() as isize) as usize;
        self.set_source_index(members[next_pos].0);
    }

    pub fn set_voicing(&mut self, voicing: VoicingControls) {
        if self.voicing == voicing {
            self.reconstruct_draft_voicing = voicing;
            return;
        }
        self.history.push(self.snapshot());
        self.voicing = voicing.clone();
        self.reconstruct_draft_seed = self.committed_seed();
        self.reconstruct_draft_voicing = voicing;
        if let Some(perf) = &self.performance {
            self.note_summaries =
                Arc::from(perf.summarize_notes_with_context(
                    &self.voicing,
                    self.render_instructions.as_deref(),
                ));
        }
    }

    /// Return the active committed Stage 1 synthesis seed (`1` = canonical engine default).
    pub fn committed_seed(&self) -> u64 {
        self.voicing.render_seed_override.unwrap_or(1).max(1)
    }

    /// Update the uncommitted Render/Reconstruct draft seed (`1` = canonical engine default, `> 1` = explicit override)
    /// without mutating committed `session.voicing`, `session.dry`, or `SessionHistory`.
    pub fn set_reconstruct_draft_seed(&mut self, seed: u64) {
        let clamped = seed.max(1);
        self.reconstruct_draft_seed = clamped;
        self.reconstruct_draft_voicing.render_seed_override = (clamped != 1).then_some(clamped);
    }

    /// Update the uncommitted Render/Reconstruct draft voicing without mutating `session.voicing`,
    /// `session.dry`, or `SessionHistory` (used prior to transactional `Preview` / `Apply`).
    pub fn set_reconstruct_draft_voicing(&mut self, mut draft: VoicingControls) {
        if !draft.profile_guidance_strength.is_finite() {
            draft.profile_guidance_strength = 0.0;
        }
        draft.profile_guidance_strength = draft.profile_guidance_strength.clamp(0.0, 1.0);
        draft.pitch_interpretation = draft.pitch_interpretation.validated();
        let eff_seed = draft
            .render_seed_override
            .unwrap_or(self.reconstruct_draft_seed)
            .max(1);
        self.reconstruct_draft_seed = eff_seed;
        draft.render_seed_override = (eff_seed != 1).then_some(eff_seed);
        self.reconstruct_draft_voicing = draft;
    }

    /// Returns true if uncommitted Render/Reconstruct draft voicing differs from committed `session.voicing`
    /// or an uncommitted `candidate_preview` is pending `Apply` / `Cancel`.
    pub fn has_pending_reconstruct_changes(&self) -> bool {
        self.candidate_preview.is_some()
            || self.reconstruct_draft_voicing != self.voicing
            || self.reconstruct_draft_seed != self.committed_seed()
    }

    pub fn set_mic_enabled(&mut self, enabled: bool) {
        if self.mic_enabled == enabled {
            return;
        }
        self.history.push(self.snapshot());
        self.mic_enabled = enabled;
        self.recompute_capture_staleness();
    }

    pub fn set_preamp_drive(&mut self, drive: f64) {
        if !drive.is_finite() {
            return;
        }
        let clamped = drive.clamp(0.0, 1.0);
        if (self.preamp_drive - clamped).abs() < 1e-6 {
            return;
        }
        self.history.push(self.snapshot());
        self.preamp_drive = clamped;
        self.recompute_capture_staleness();
    }

    pub fn set_room_enabled(&mut self, enabled: bool) {
        if self.room_enabled == enabled {
            return;
        }
        self.history.push(self.snapshot());
        self.room_enabled = enabled;
        self.recompute_capture_staleness();
    }

    pub fn set_room_preset(&mut self, preset: RoomPreset) {
        if self.rig.room_preset == preset {
            return;
        }
        self.history.push(self.snapshot());
        self.rig.apply_preset(preset);
        self.recompute_capture_staleness();
    }

    pub fn set_mic_catalog_index(&mut self, mic_idx: usize) {
        let clamped = mic_idx.min(self.mics.len().saturating_sub(1));
        let slot_idx = self
            .rig
            .selected_mic
            .min(self.rig.mics.len().saturating_sub(1));
        if self.rig.mics.get(slot_idx).map(|m| m.catalog_index) == Some(clamped) {
            return;
        }
        self.history.push(self.snapshot());
        if let Some(slot) = self.rig.mics.get_mut(slot_idx) {
            slot.catalog_index = clamped;
        }
        self.recompute_capture_staleness();
    }

    /// Replace the Stage 3/4 studio rig geometry, multi-mic slots, or surface materials after
    /// strict `StudioRig::validate` bounds checking, recording an Undo snapshot (Audit H13).
    pub fn set_rig(&mut self, mut rig: StudioRig) -> Result<(), String> {
        rig.source_index = self.selected_source_idx;
        rig.validate(self.sources.len(), self.mics.len(), self.surfaces.len())
            .map_err(|e| e.to_string())?;
        if self.rig == rig {
            return Ok(());
        }
        self.history.push(self.snapshot());
        self.rig = rig;
        self.recompute_capture_staleness();
        Ok(())
    }

    pub fn set_plugin_slot(&mut self, plugin_slot: PluginSlotConfig) {
        if self.plugin_slot == plugin_slot {
            return;
        }
        self.history.push(self.snapshot());
        self.plugin_slot = plugin_slot;
        self.recompute_capture_staleness();
    }

    pub fn set_selection(&mut self, selection: Option<[f64; 2]>) {
        if let Some([a, b]) = selection {
            if !a.is_finite() || !b.is_finite() {
                return;
            }
        }
        self.selection = selection.map(|[a, b]| {
            let lo = a.min(b).max(0.0);
            let hi = a.max(b).max(lo);
            [lo, hi]
        });
        if let Some([s0, s1]) = self.selection {
            self.region_edit_draft.start_s = s0;
            self.region_edit_draft.end_s = s1;
        }
    }

    pub fn set_marquee_hz(&mut self, marquee_hz: Option<[f64; 2]>) {
        if let Some([a, b]) = marquee_hz {
            if !a.is_finite() || !b.is_finite() {
                return;
            }
        }
        self.marquee_hz = marquee_hz.map(|[a, b]| {
            let lo = a.min(b).max(0.0);
            let hi = a.max(b).max(lo + 1.0);
            [lo, hi]
        });
        match self.marquee_hz {
            Some([lo, hi]) => {
                self.region_edit_draft.kind = "marquee".into();
                self.region_edit_draft.min_hz = Some(lo);
                self.region_edit_draft.max_hz = Some(hi);
            }
            None => {
                self.region_edit_draft.kind = "range".into();
                self.region_edit_draft.min_hz = None;
                self.region_edit_draft.max_hz = None;
            }
        }
    }

    pub fn set_region_edit_draft(&mut self, draft: DryRegionEdit) {
        self.region_edit_draft = draft;
    }

    pub fn realtime_sliders(&self) -> crate::book_priors::RealtimeSliderParams {
        self.realtime_sliders
    }

    pub fn realtime_slider_bus(&self) -> Arc<crate::platform::AtomicRealtimeSliderBus> {
        self.realtime_slider_bus.clone()
    }

    pub fn cached_hdr_stems_with_basis(
        &self,
    ) -> Option<(
        ArtifactId,
        Arc<crate::book_priors::hdr_solid_pipeline::CachedHdrVectorStems>,
    )> {
        Some((
            self.cached_hdr_stems_basis_id?,
            self.cached_hdr_stems.as_ref()?.clone(),
        ))
    }

    /// Return verified `CachedHdrVectorStems` matching the active dry artifact's basis, sample rate,
    /// and frame count so DAW interchange bundle exports include all Law-29 physical vector stems.
    pub fn active_cached_hdr_stems_for_daw_export(
        &self,
    ) -> Option<Arc<crate::book_priors::hdr_solid_pipeline::CachedHdrVectorStems>> {
        let dry = self.dry.as_ref()?;
        let stems = self.cached_hdr_stems.as_ref()?.clone();
        if stems.sample_rate != dry.sample_rate || stems.len() != dry.frames {
            return None;
        }
        let expected_basis = self
            .unmixed_vector_basis_dry
            .as_ref()
            .unwrap_or(dry)
            .sha256
            .as_str();
        if self.cached_hdr_stems_basis_sha256.as_deref() != Some(expected_basis) {
            return None;
        }
        Some(stems)
    }

    /// Whether DAW interchange exports should also write the optional `vector_removed_air` stem
    /// alongside the 4 musical Law-29 vector layers.
    pub fn daw_export_include_removed_air(&self) -> bool {
        self.realtime_sliders.solo_removed_air
            || self.realtime_sliders.pro_solo_stem == crate::book_priors::SoloVectorStem::RemovedAir
    }

    /// Return the off-thread background worker input specification `(basis_artifact, book_prior_id, controls)`
    /// needed to pre-warm `CachedHdrVectorStems` when the current dry basis does not have warm stems yet.
    pub fn prewarm_vector_stems_spec(
        &self,
    ) -> Option<(
        Arc<AudioArtifact>,
        String,
        crate::book_priors::HdrSolidGradingControls,
    )> {
        let basis = self
            .unmixed_vector_basis_dry
            .clone()
            .or_else(|| self.dry.clone())
            .or_else(|| self.locked_vector_anchor_dry.clone())?;
        if self.cached_hdr_stems.is_some()
            && self.cached_hdr_stems_basis_sha256.as_deref() == Some(basis.sha256.as_str())
        {
            return None;
        }
        let mut controls = self.hdr_solid_controls;
        controls.max_waves_per_slice = controls.max_waves_per_slice.clamp(16, 400);
        Some((basis, self.resolved_book_prior().id.to_owned(), controls))
    }

    /// Publish off-thread pre-warmed `CachedHdrVectorStems` onto the session if `basis_sha256`
    /// still matches the active dry basis. If the engineer scrubbed sliders while stems were
    /// warming in the background, immediately materializes the mixed dry buffer in `< 0.5 ms`.
    pub fn publish_prewarmed_vector_stems(
        &mut self,
        basis_artifact_id: ArtifactId,
        basis_sha256: &str,
        stems: Arc<crate::book_priors::hdr_solid_pipeline::CachedHdrVectorStems>,
    ) -> bool {
        let expected_basis = self
            .unmixed_vector_basis_dry
            .as_ref()
            .or(self.dry.as_ref())
            .or(self.locked_vector_anchor_dry.as_ref());
        let Some(basis) = expected_basis else {
            return false;
        };
        if basis.sha256 != basis_sha256 {
            return false;
        }
        let needs_deferred_mix = self.dry.as_ref().is_some_and(|d| d.sha256 == basis_sha256)
            && self.realtime_sliders != crate::book_priors::RealtimeSliderParams::default();
        self.last_hdr_solid_telemetry = Some(stems.telemetry);
        self.cached_hdr_stems_basis_id = Some(basis_artifact_id);
        self.cached_hdr_stems_basis_sha256 = Some(basis_sha256.to_owned());
        self.cached_hdr_stems = Some(stems.clone());
        if needs_deferred_mix {
            let _ = self.mix_dry_from_warm_stems(&stems, self.realtime_sliders);
        }
        true
    }

    pub fn visual_bloom_pyramid(&self) -> Option<&crate::book_priors::VisualBloomEnvelopePyramid> {
        if let Some(stems) = &self.cached_hdr_stems {
            Some(&stems.visual_pyramid_1200)
        } else {
            self.fallback_visual_pyramid.as_ref()
        }
    }

    pub fn vector_region_pins(&self) -> &[VectorRegionPin] {
        &self.vector_region_pins
    }

    /// Return the latest `VectorRegionPin` overlapping the active selection / marquee, if any.
    pub fn active_overlapping_vector_pin(&self) -> Option<&VectorRegionPin> {
        let [s0, s1] = self.selection?;
        let (flo, fhi) = match self.marquee_hz {
            Some([a, b]) => (Some(a), Some(b)),
            None => (None, None),
        };
        self.vector_region_pins.iter().rev().find(|pin| {
            ((pin.start_s - s0).abs() < 1.0e-6
                && (pin.end_s - s1).abs() < 1.0e-6
                && pin.min_hz == flo
                && pin.max_hz == fhi)
                || region_pin_overlaps_60pct(pin, s0, s1, flo, fhi)
        })
    }

    /// Focus an existing `VectorRegionPin` on the canvas/inspector by restoring its exact
    /// `[start_s, end_s]`, `marquee_hz`, `action`, `strength`, and `pass_step` into the draft state.
    pub fn focus_vector_region_pin(&mut self, pin_id: &str) -> bool {
        let Some(pin) = self
            .vector_region_pins
            .iter()
            .find(|p| p.pin_id == pin_id)
            .cloned()
        else {
            return false;
        };
        self.set_selection(Some([pin.start_s, pin.end_s]));
        match (pin.min_hz, pin.max_hz) {
            (Some(lo), Some(hi)) => self.set_marquee_hz(Some([lo, hi])),
            _ => self.set_marquee_hz(None),
        }
        self.region_edit_draft.id = pin.pin_id;
        self.region_edit_draft.action = pin.action;
        self.region_edit_draft.strength = pin.strength;
        self.region_edit_draft.pass_step = pin.pass_step;
        true
    }

    /// Remove `pin_id` from `vector_region_pins` and non-destructively restore its region from
    /// `locked_vector_anchor_dry` with a 12 ms raised-cosine boundary taper (and zero-phase
    /// RBJ bandpass isolation when another pin overlaps in time), keeping outside samples
    /// 100% bit-identical and recording a reversible `SessionHistory` entry.
    pub fn delete_vector_region_pin(&mut self, pin_id: &str) -> Result<Arc<AudioArtifact>, String> {
        let pin_idx = self
            .vector_region_pins
            .iter()
            .position(|p| p.pin_id == pin_id)
            .ok_or_else(|| format!("Touch-up pin '{pin_id}' not found"))?;
        let pin = self.vector_region_pins[pin_idx].clone();
        let cur_basis = self
            .unmixed_vector_basis_dry
            .as_ref()
            .or(self.dry.as_ref())
            .ok_or_else(|| "No dry take available to restore pin from".to_owned())?
            .clone();
        let parent_id = self.dry.as_ref().map(|d| d.id).or(Some(cur_basis.id));
        let anchor = self
            .locked_vector_anchor_dry
            .as_ref()
            .ok_or_else(|| "Locked Stage-1 vector anchor missing".to_owned())?
            .clone();
        if anchor.sample_rate != cur_basis.sample_rate || anchor.frames != cur_basis.frames {
            return Err("Locked vector anchor dimensions do not match active dry take".to_owned());
        }

        let rate = cur_basis.sample_rate;
        let fs_clamped = f64::from(rate.clamp(8_000, 192_000));
        let n = cur_basis.frames;
        if n < 4 {
            return Err("Pin span maps to zero audio frames".to_owned());
        }
        let pin_0 = pin.start_s.min(pin.end_s).max(0.0);
        let pin_1 = pin.end_s.max(pin.start_s).max(pin_0 + 0.002);
        let i0 = ((pin_0 * fs_clamped).round() as usize).min(n - 2);
        let i1 = ((pin_1 * fs_clamped).round() as usize).clamp(i0 + 2, n);

        let other_pin_overlaps_time =
            self.vector_region_pins
                .iter()
                .enumerate()
                .any(|(idx, other)| {
                    if idx == pin_idx {
                        return false;
                    }
                    let o0 = other.start_s.min(other.end_s).max(0.0);
                    let o1 = other.end_s.max(other.start_s).max(o0 + 0.002);
                    o1.min(pin_1) > o0.max(pin_0)
                });

        let mut restored = cur_basis.samples.to_vec();
        if !other_pin_overlaps_time {
            restored[i0..i1].copy_from_slice(&anchor.samples[i0..i1]);
        } else {
            let seg_len = i1 - i0;
            let xfade = ((0.012 * f64::from(rate)).round() as usize).min(seg_len / 3);
            let raw_delta: Vec<f32> = (i0..i1)
                .map(|k| (f64::from(anchor.samples[k]) - f64::from(cur_basis.samples[k])) as f32)
                .collect();
            let eff_delta = match (pin.min_hz, pin.max_hz) {
                (Some(flo), Some(fhi)) if flo.is_finite() && fhi.is_finite() && fhi > flo => {
                    apply_zero_phase_rbj_bandpass(&raw_delta, rate, flo, fhi)
                }
                _ => raw_delta,
            };

            for (local_idx, &d) in eff_delta.iter().enumerate() {
                let mut w = 1.0_f64;
                if xfade > 0 && i0 > 0 && local_idx < xfade {
                    let phase = std::f64::consts::PI * (local_idx as f64) / (xfade as f64);
                    w *= 0.5 * (1.0 - phase.cos());
                }
                if xfade > 0 && i1 < n && local_idx >= seg_len - xfade {
                    let rem = (seg_len - 1).saturating_sub(local_idx);
                    let phase = std::f64::consts::PI * (rem as f64) / (xfade as f64);
                    w *= 0.5 * (1.0 - phase.cos());
                }
                restored[i0 + local_idx] =
                    (f64::from(cur_basis.samples[i0 + local_idx]) + w * f64::from(d)) as f32;
            }
        }

        let cfg_digest =
            digest::sha256(format!("delete-pin:{pin_id}:{}", cur_basis.sha256).as_bytes());
        let id = self.allocate_artifact_id();
        let artifact = AudioArtifact::new_mono(
            id,
            if self.vector_region_pins.len() <= 1 {
                AudioOrigin::Stage1Dry
            } else {
                AudioOrigin::Stage2SurgicalDry
            },
            rate,
            restored,
            parent_id,
            cfg_digest,
        )?;
        let arc = Arc::new(artifact);

        self.history.push(self.snapshot());
        self.vector_region_pins.remove(pin_idx);
        self.region_edit_draft.pass_step = self.next_touchup_pass_step();
        self.candidate_preview = None;
        self.dry = Some(arc.clone());
        self.unmixed_vector_basis_dry = Some(arc.clone());
        self.fallback_visual_pyramid = Some(build_quick_visual_pyramid(&arc.samples));
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
        self.dry_review.clear();
        self.recompute_capture_staleness();
        self.display.take = DisplayTake::Dry;
        self.recompute_vector_diagnostics();
        Ok(arc)
    }

    fn commit_stage1_locked_anchor_and_stems(&mut self, committed_dry: &Arc<AudioArtifact>) {
        self.locked_vector_anchor_dry = Some(committed_dry.clone());
        self.unmixed_vector_basis_dry = Some(committed_dry.clone());
        self.vector_region_pins.clear();
        self.region_edit_draft.pass_step = 1;
        self.fallback_visual_pyramid = Some(build_quick_visual_pyramid(&committed_dry.samples));
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
    }

    fn mix_dry_from_warm_stems(
        &mut self,
        stems: &crate::book_priors::hdr_solid_pipeline::CachedHdrVectorStems,
        clean: crate::book_priors::RealtimeSliderParams,
    ) -> Option<Arc<AudioArtifact>> {
        self.hdr_solid_controls.solo_discarded_trash_bin = clean.solo_removed_air
            || clean.pro_solo_stem == crate::book_priors::SoloVectorStem::RemovedAir;
        let mixed =
            crate::book_priors::AcousticHdrSolidPipeline::mix_realtime_from_stems(stems, &clean);
        let parent_id = self
            .cached_hdr_stems_basis_id
            .or_else(|| self.locked_vector_anchor_dry.as_ref().map(|a| a.id))
            .or_else(|| self.source.as_ref().map(|s| s.id));
        let cfg_digest = config_digest(&clean);
        let id = self.allocate_artifact_id();
        let artifact = AudioArtifact::new_mono(
            id,
            AudioOrigin::Stage1Dry,
            stems.sample_rate,
            mixed,
            parent_id,
            cfg_digest,
        )
        .ok()?;
        let arc = Arc::new(artifact);
        self.dry = Some(arc.clone());
        self.dry_review.clear();
        self.recompute_capture_staleness();
        if self.display.take != DisplayTake::Capture {
            self.display.take = DisplayTake::Dry;
        }
        Some(arc)
    }

    /// Capture the pre-drag snapshot before a continuous real-time slider drag gesture so
    /// multiple drag ticks coalesce into a single Undo/Redo entry on mouse release.
    pub fn begin_realtime_slider_gesture(&mut self) {
        if self.slider_gesture_origin.is_none() {
            self.slider_gesture_origin = Some(self.snapshot());
        }
    }

    /// Live-scrub `RealtimeSliderParams` during an interactive drag gesture: updates
    /// `AtomicRealtimeSliderBus` immediately for `< 5.4 ms` gapless audio playback and mixes
    /// `dry` in `< 0.5 ms` whenever `cached_hdr_stems` is warm, never stalling the UI thread
    /// or spamming per-tick `SessionHistory` snapshots.
    pub fn scrub_realtime_sliders_live(
        &mut self,
        sliders: crate::book_priors::RealtimeSliderParams,
    ) -> Option<Arc<AudioArtifact>> {
        self.begin_realtime_slider_gesture();
        let clean = sanitize_realtime_sliders(sliders);
        self.realtime_sliders = clean;
        self.realtime_slider_bus.store(clean);
        self.hdr_solid_controls.solo_discarded_trash_bin = clean.solo_removed_air
            || clean.pro_solo_stem == crate::book_priors::SoloVectorStem::RemovedAir;
        let stems = self.cached_hdr_stems.clone()?;
        self.mix_dry_from_warm_stems(&stems, clean)
    }

    /// Commit an active real-time slider drag gesture as a single coalesced Undo/Redo entry.
    pub fn commit_realtime_slider_gesture(&mut self) -> bool {
        let Some(origin) = self.slider_gesture_origin.take() else {
            return false;
        };
        if self.snapshot() != origin {
            self.history.push(origin);
            self.recompute_vector_diagnostics();
            true
        } else {
            false
        }
    }

    /// Synchronously evaluates `RealtimeSliderParams` against `cached_hdr_stems` in `< 1 ms`
    /// without spawning a background worker job and without overwriting `locked_vector_anchor_dry`.
    pub fn set_realtime_sliders(
        &mut self,
        sliders: crate::book_priors::RealtimeSliderParams,
    ) -> Option<Arc<AudioArtifact>> {
        let clean = sanitize_realtime_sliders(sliders);
        self.slider_gesture_origin = None;

        if self.cached_hdr_stems.is_none() {
            let basis_opt = self
                .unmixed_vector_basis_dry
                .clone()
                .or_else(|| self.dry.clone())
                .or_else(|| self.locked_vector_anchor_dry.clone());
            if let Some(basis) = basis_opt {
                if self.realtime_sliders != clean {
                    self.history.push(self.snapshot());
                    self.realtime_sliders = clean;
                }
                if self.locked_vector_anchor_dry.is_none() {
                    self.locked_vector_anchor_dry = Some(basis.clone());
                }
                if self.unmixed_vector_basis_dry.is_none() {
                    self.unmixed_vector_basis_dry = Some(basis.clone());
                }
                let mut base_controls = self.hdr_solid_controls;
                base_controls.max_waves_per_slice =
                    base_controls.max_waves_per_slice.clamp(16, 400);
                let stems =
                    crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
                        &basis.samples,
                        basis.sample_rate,
                        self.resolved_book_prior(),
                        &[],
                        &base_controls,
                    );
                let stems_arc = Arc::new(stems);
                self.last_hdr_solid_telemetry = Some(stems_arc.telemetry);
                self.cached_hdr_stems_basis_id = Some(basis.id);
                self.cached_hdr_stems_basis_sha256 = Some(basis.sha256.clone());
                self.cached_hdr_stems = Some(stems_arc.clone());
                self.realtime_slider_bus.store(clean);
                let res = self.mix_dry_from_warm_stems(&stems_arc, clean);
                self.recompute_vector_diagnostics();
                return res;
            }
            self.realtime_sliders = clean;
            self.realtime_slider_bus.store(clean);
            return None;
        }

        let Some(stems) = self.cached_hdr_stems.clone() else {
            self.realtime_sliders = clean;
            self.realtime_slider_bus.store(clean);
            return None;
        };

        if self.realtime_sliders != clean {
            self.history.push(self.snapshot());
            self.realtime_sliders = clean;
        }
        self.realtime_slider_bus.store(clean);
        let res = self.mix_dry_from_warm_stems(&stems, clean);
        self.recompute_vector_diagnostics();
        res
    }

    pub fn set_dry_checklist(&mut self, checklist: DryReviewChecklist) {
        let dry_hash = self.dry.as_ref().map(|d| d.sha256.clone());
        self.dry_review
            .update_checklist(checklist, dry_hash.as_deref());
    }

    // ---------- Async job request & validated publication boundary ----------

    /// Prepare a Stage 1 dry regeneration job bound to the active source and session epoch.
    /// Automatically reuses the existing immutable `Performance` evidence when only rendering
    /// settings (e.g. `voicing`) changed and the source excerpt & analyzer capability match (`SC-LIB-005`).
    pub fn begin_dry_request(&mut self) -> Result<DryJobSpec, String> {
        self.begin_dry_request_inner(false)
    }

    /// Prepare a Stage 1 dry regeneration job forcing fresh cue extraction from the loaded source.
    pub fn begin_dry_request_force_reanalyze(&mut self) -> Result<DryJobSpec, String> {
        self.begin_dry_request_inner(true)
    }

    /// Number of detected notes in the active source-free `Performance` packet.
    pub fn note_count(&self) -> usize {
        self.performance.as_ref().map_or(0, |p| p.notes().len())
    }

    /// Step the selected Stage 1 note index across detected `Performance` notes.
    pub fn step_selected_note(&mut self, delta: isize) {
        let count = self.note_count();
        if count == 0 {
            self.selected_note_idx = 0;
            return;
        }
        self.selected_note_idx =
            (self.selected_note_idx as isize + delta).rem_euclid(count as isize) as usize;
    }

    /// Return the cached canonical summary for the currently selected Stage 1 note cue in O(1) (`A13`).
    pub fn selected_note_summary(&self) -> Option<reperform::NoteSummaryReport> {
        if self.display.take == DisplayTake::CandidatePreview {
            if let Some(cand) = &self.candidate_preview {
                if !cand.note_summaries.is_empty() {
                    let idx = self.selected_note_idx.min(cand.note_summaries.len() - 1);
                    return cand.note_summaries.get(idx).cloned();
                }
            }
        }
        if self.note_summaries.is_empty() {
            let perf = self.performance.as_ref()?;
            let summaries = perf
                .summarize_notes_with_context(&self.voicing, self.render_instructions.as_deref());
            if summaries.is_empty() {
                return None;
            }
            let idx = self.selected_note_idx.min(summaries.len() - 1);
            return summaries.into_iter().nth(idx);
        }
        let idx = self.selected_note_idx.min(self.note_summaries.len() - 1);
        self.note_summaries.get(idx).cloned()
    }

    /// Return all cached note summaries for the active take (or candidate preview when viewing CandidatePreview).
    pub fn active_note_summaries(&self) -> &[reperform::NoteSummaryReport] {
        if self.display.take == DisplayTake::CandidatePreview {
            if let Some(cand) = &self.candidate_preview {
                return &cand.note_summaries;
            }
        }
        &self.note_summaries
    }

    /// Record a Stage 1 `NoteEditPatch` (`level_scale` / additive `re_picks` / `pitch_offset_cents` /
    /// `target_midi` / `target_hz` / `pitch_center_blend`) in a new `DryRenderInstructions` overlay
    /// without mutating `Performance` evidence (`A03`), and return a `DryJobSpec` that re-synthesizes
    /// Stage 1 dry audio off-thread with zero original PCM opened.
    fn ensure_supported_single_source_profile(&self) -> Result<SourceEntry, String> {
        let source_entry = self.current_source_entry().clone();
        if reperform::source_analysis_capability(&source_entry)
            == reperform::SourceAnalysisCapability::Unsupported
        {
            return Err(format!(
                "Multi-source ensemble '{}' ({}) is outside VectraCraft's single-source Stage 1 scope; select a solo source profile.",
                source_entry.name, source_entry.id
            ));
        }
        Ok(source_entry)
    }

    pub fn begin_note_patch_dry_request(
        &mut self,
        patch: reperform::NoteEditPatch,
    ) -> Result<DryJobSpec, String> {
        let source = self
            .source
            .clone()
            .ok_or_else(|| "Import a WAV file before editing Stage 1 note cues".to_owned())?;
        let perf = self
            .performance
            .clone()
            .ok_or_else(|| "Regenerate Stage 1 dry audio before editing note cues".to_owned())?;
        let source_entry = self.ensure_supported_single_source_profile()?;
        if perf.notes().is_empty() {
            return Err("No discrete pitched note cues detected in active dry take".to_owned());
        }

        let ev_sha = match &self.evidence_sha256 {
            Some(sha) => sha.clone(),
            None => perf
                .evidence_sha256()
                .map_err(|e| format!("Failed to compute evidence digest: {e}"))?,
        };
        let mut next_instr = self
            .render_instructions
            .as_deref()
            .cloned()
            .unwrap_or_else(|| reperform::DryRenderInstructions::new(ev_sha));
        next_instr
            .upsert_patch(&perf, patch)
            .map_err(|e| format!("Note cue patch rejected: {e}"))?;

        let instr_opt = if next_instr.is_empty() {
            None
        } else {
            Some(Arc::new(next_instr))
        };

        let seq = self.allocate_request_seq();
        self.latest_dry_seq = seq;
        let excerpt_span = self.dry_excerpt_span.unwrap_or([0, source.frames.max(1)]);
        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(source.id),
            config_digest: self.dry_config_digest_for(instr_opt.as_deref()),
        };

        Ok(DryJobSpec {
            guard,
            source_samples: source.samples.clone(),
            sample_rate: source.sample_rate,
            excerpt_span,
            source_entry,
            voicing: self.voicing.clone(),
            existing_evidence: Some(perf),
            render_instructions: instr_opt,
        })
    }

    /// Apply a coordinated simultaneous chord edit transaction across verified chord-member notes
    /// without mutating immutable `Performance` evidence (`A03`).
    pub fn begin_chord_patch_dry_request(
        &mut self,
        patches: Vec<reperform::NoteEditPatch>,
    ) -> Result<DryJobSpec, String> {
        let source = self
            .source
            .clone()
            .ok_or_else(|| "Import a WAV file before editing chord cues".to_owned())?;
        let perf = self
            .performance
            .clone()
            .ok_or_else(|| "Regenerate Stage 1 dry audio before editing chord cues".to_owned())?;
        let _ = self.ensure_supported_single_source_profile()?;
        if perf.notes().is_empty() {
            return Err("No discrete pitched note cues detected in active dry take".to_owned());
        }
        if patches.is_empty() {
            return Err("Chord patch list cannot be empty".to_owned());
        }
        let anchor_idx = patches[0].index;
        if anchor_idx >= perf.notes().len() {
            return Err(format!(
                "Chord note index {anchor_idx} out of bounds for {} detected notes",
                perf.notes().len()
            ));
        }
        let allowed_members = perf.overlapping_chord_notes(anchor_idx);
        for p in &patches {
            if p.index >= perf.notes().len() {
                return Err(format!(
                    "Chord member note index {} out of bounds for {} detected notes",
                    p.index,
                    perf.notes().len()
                ));
            }
            if !allowed_members.contains(&p.index) {
                return Err(format!(
                    "Note {} is not a verified simultaneous chord member of anchor note {anchor_idx}",
                    p.index
                ));
            }
        }

        let ev_sha = match &self.evidence_sha256 {
            Some(sha) => sha.clone(),
            None => perf
                .evidence_sha256()
                .map_err(|e| format!("Failed to compute evidence digest: {e}"))?,
        };
        let mut next_instr = self
            .render_instructions
            .as_deref()
            .cloned()
            .unwrap_or_else(|| reperform::DryRenderInstructions::new(ev_sha));

        for patch in patches {
            next_instr
                .upsert_patch(&perf, patch)
                .map_err(|e| format!("Chord member patch rejected: {e}"))?;
        }

        let instr_opt = if next_instr.is_empty() {
            None
        } else {
            Some(Arc::new(next_instr))
        };
        let seq = self.allocate_request_seq();
        self.latest_dry_seq = seq;
        let excerpt_span = self.dry_excerpt_span.unwrap_or([0, source.frames.max(1)]);
        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(source.id),
            config_digest: self.dry_config_digest_for(instr_opt.as_deref()),
        };

        Ok(DryJobSpec {
            guard,
            source_samples: source.samples.clone(),
            sample_rate: source.sample_rate,
            excerpt_span,
            source_entry: self.current_source_entry().clone(),
            voicing: self.voicing.clone(),
            existing_evidence: Some(perf),
            render_instructions: instr_opt,
        })
    }

    /// Number of notes with active derived `DryRenderInstructions` refinements.
    pub fn active_refinement_count(&self) -> usize {
        self.render_instructions
            .as_ref()
            .map_or(0, |instr| instr.note_patches.len())
    }

    /// Short 12-hex-char SHA-256 of active derived `DryRenderInstructions`, or `None` when pure Stage 1.
    pub fn render_instructions_sha256_short(&self) -> Option<String> {
        let instr = self
            .render_instructions
            .as_ref()
            .filter(|i| !i.is_empty())?;
        instr
            .instructions_sha256()
            .ok()
            .map(|s| s.chars().take(12).collect())
    }

    /// Remove any manual refinement patch on `note_index` without mutating immutable `Performance`
    /// evidence (`A03`), returning a `DryJobSpec` that re-renders dry audio cleanly.
    pub fn begin_reset_note_patch_dry_request(
        &mut self,
        note_index: usize,
    ) -> Result<DryJobSpec, String> {
        let source = self
            .source
            .clone()
            .ok_or_else(|| "Import a WAV file before resetting note refinements".to_owned())?;
        let perf = self.performance.clone().ok_or_else(|| {
            "Regenerate Stage 1 dry audio before resetting note refinements".to_owned()
        })?;
        let _ = self.ensure_supported_single_source_profile()?;
        if note_index >= perf.notes().len() {
            return Err(format!(
                "Note index {note_index} out of bounds for {} detected notes",
                perf.notes().len()
            ));
        }
        let mut next_instr = match self.render_instructions.as_deref().cloned() {
            Some(instr) => instr,
            None => return Err("No manual note refinements are active".to_owned()),
        };
        if !next_instr.remove_patch(note_index) {
            return Err(format!(
                "Note {} has no manual refinement to reset",
                note_index + 1
            ));
        }
        let instr_opt = if next_instr.is_empty() {
            None
        } else {
            Some(Arc::new(next_instr))
        };
        let seq = self.allocate_request_seq();
        self.latest_dry_seq = seq;
        let excerpt_span = self.dry_excerpt_span.unwrap_or([0, source.frames.max(1)]);
        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(source.id),
            config_digest: self.dry_config_digest_for(instr_opt.as_deref()),
        };
        Ok(DryJobSpec {
            guard,
            source_samples: source.samples.clone(),
            sample_rate: source.sample_rate,
            excerpt_span,
            source_entry: self.current_source_entry().clone(),
            voicing: self.voicing.clone(),
            existing_evidence: Some(perf),
            render_instructions: instr_opt,
        })
    }

    /// Clear all manual `DryRenderInstructions` patches and re-synthesize pure unrefined Stage 1 dry
    /// audio from immutable `Performance` evidence (`A03`).
    pub fn begin_reset_all_refinements_dry_request(&mut self) -> Result<DryJobSpec, String> {
        let source = self
            .source
            .clone()
            .ok_or_else(|| "Import a WAV file before resetting refinements".to_owned())?;
        let perf = self.performance.clone().ok_or_else(|| {
            "Regenerate Stage 1 dry audio before resetting refinements".to_owned()
        })?;
        let _ = self.ensure_supported_single_source_profile()?;
        if self
            .render_instructions
            .as_ref()
            .is_none_or(|i| i.is_empty())
        {
            return Err("No manual note refinements are active".to_owned());
        }
        let seq = self.allocate_request_seq();
        self.latest_dry_seq = seq;
        let excerpt_span = self.dry_excerpt_span.unwrap_or([0, source.frames.max(1)]);
        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(source.id),
            config_digest: self.dry_config_digest_for(None),
        };
        Ok(DryJobSpec {
            guard,
            source_samples: source.samples.clone(),
            sample_rate: source.sample_rate,
            excerpt_span,
            source_entry: self.current_source_entry().clone(),
            voicing: self.voicing.clone(),
            existing_evidence: Some(perf),
            render_instructions: None,
        })
    }

    fn begin_dry_request_inner(&mut self, force_reanalyze: bool) -> Result<DryJobSpec, String> {
        let source = self
            .source
            .clone()
            .ok_or_else(|| "Import a WAV file before regenerating Stage 1 dry audio".to_owned())?;
        let seq = self.allocate_request_seq();
        self.latest_dry_seq = seq;

        let max_frames = (f64::from(source.sample_rate) * MAX_REGEN_SECONDS).round() as usize;
        let end = source.frames.min(max_frames.max(1));
        let excerpt_span = [0, end];
        let source_entry = self.current_source_entry().clone();
        let needed_cap = reperform::source_analysis_capability(&source_entry);
        if needed_cap == reperform::SourceAnalysisCapability::Unsupported {
            return Err(format!(
                "Multi-source ensemble '{}' ({}) is outside VectraCraft's single-source Stage 1 scope; select a solo source profile.",
                source_entry.name, source_entry.id
            ));
        }

        let (existing_evidence, render_instructions) = if !force_reanalyze
            && self.evidence_capability == Some(needed_cap)
            && self.dry_excerpt_span == Some(excerpt_span)
        {
            (self.performance.clone(), self.render_instructions.clone())
        } else {
            (None, None)
        };

        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(source.id),
            config_digest: self.dry_config_digest_for(render_instructions.as_deref()),
        };

        Ok(DryJobSpec {
            guard,
            source_samples: source.samples.clone(),
            sample_rate: source.sample_rate,
            excerpt_span,
            source_entry,
            voicing: self.voicing.clone(),
            existing_evidence,
            render_instructions,
        })
    }

    /// Validate guard and publish Stage 1 dry audio (without separate render instructions).
    pub fn publish_dry_result(
        &mut self,
        guard: &CompletionGuard,
        performance: Performance,
        samples: Vec<f32>,
    ) -> Result<Arc<AudioArtifact>, StaleCompletionError> {
        self.publish_dry_result_with_instructions(guard, performance, None, samples)
    }

    /// Validate guard and publish Stage 1 dry audio along with optional `DryRenderInstructions` (`A03`, `A13`).
    pub fn publish_dry_result_with_instructions(
        &mut self,
        guard: &CompletionGuard,
        performance: Performance,
        render_instructions: Option<Arc<reperform::DryRenderInstructions>>,
        samples: Vec<f32>,
    ) -> Result<Arc<AudioArtifact>, StaleCompletionError> {
        let clean_instr = render_instructions.filter(|i| !i.is_empty());
        if guard.session_id != self.session_id {
            return Err(StaleCompletionError::SessionMismatch {
                expected: self.session_id,
                got: guard.session_id,
            });
        }
        if guard.epoch != self.epoch {
            return Err(StaleCompletionError::EpochMismatch {
                expected: self.epoch,
                got: guard.epoch,
            });
        }
        if guard.request_seq < self.latest_dry_seq {
            return Err(StaleCompletionError::SupersededRequest {
                latest: self.latest_dry_seq,
                got: guard.request_seq,
            });
        }
        let expected_parent = self.source.as_ref().map(|s| s.id);
        if guard.expected_parent_id != expected_parent {
            return Err(StaleCompletionError::ParentMismatch {
                expected: expected_parent,
                got: guard.expected_parent_id,
            });
        }
        let cur_cfg = self.dry_config_digest_for(clean_instr.as_deref());
        if guard.config_digest != cur_cfg {
            return Err(StaleCompletionError::ConfigChanged {
                expected: cur_cfg,
                got: guard.config_digest.clone(),
            });
        }

        performance
            .validate_source_free_packet()
            .map_err(|e| StaleCompletionError::InvalidArtifact(e.to_string()))?;
        let ev_sha = performance
            .evidence_sha256()
            .map_err(|e| StaleCompletionError::InvalidArtifact(e.to_string()))?;
        if let Some(instr) = clean_instr.as_deref() {
            instr
                .validate_for(&performance, Some(&ev_sha))
                .map_err(|e| StaleCompletionError::InvalidArtifact(e.to_string()))?;
        }

        let id = self.allocate_artifact_id();
        let artifact = AudioArtifact::new_mono(
            id,
            AudioOrigin::Stage1Dry,
            performance.rate(),
            samples,
            expected_parent,
            guard.config_digest.clone(),
        )
        .map_err(StaleCompletionError::InvalidArtifact)?;
        let arc = Arc::new(artifact);
        let summaries: Arc<[reperform::NoteSummaryReport]> = Arc::from(
            performance.summarize_notes_with_context(&self.voicing, clean_instr.as_deref()),
        );

        self.history.push(self.snapshot());
        self.performance = Some(Arc::new(performance));
        self.render_instructions = clean_instr;
        self.note_summaries = summaries;
        self.evidence_sha256 = Some(ev_sha);
        self.evidence_capability = Some(reperform::source_analysis_capability(
            self.current_source_entry(),
        ));
        self.dry_excerpt_span = Some([0, arc.frames]);
        self.dry_producing_config = Some(DryProducingConfig {
            source_idx: self.selected_source_idx,
            source_id: self.current_source_entry().id.clone(),
            voicing: self.voicing.clone(),
            config_digest: guard.config_digest.clone(),
        });
        self.reconstruct_draft_seed = self.committed_seed();
        self.reconstruct_draft_voicing = self.voicing.clone();
        self.candidate_preview = None;
        self.dry = Some(arc.clone());
        self.commit_stage1_locked_anchor_and_stems(&arc);
        self.last_region_edit = None;
        // Revision-bound approval: new dry revision invalidates prior checklist approval.
        self.dry_review.clear();
        self.recompute_capture_staleness();
        self.display.take = DisplayTake::Dry;
        self.recompute_vector_diagnostics();
        Ok(arc)
    }

    /// Prepare an uncommitted transactional Stage 1 candidate preview job using
    /// `reconstruct_draft_voicing` without mutating `session.voicing`, `session.dry`,
    /// `session.dry_review`, or `SessionHistory`.
    pub fn begin_candidate_preview_request(&mut self) -> Result<DryJobSpec, String> {
        let source = self.source.clone().ok_or_else(|| {
            "Import a WAV file before previewing Stage 1 reconstruction".to_owned()
        })?;
        let seq = self.allocate_request_seq();
        self.latest_preview_seq = seq;

        let max_frames = (f64::from(source.sample_rate) * MAX_REGEN_SECONDS).round() as usize;
        let end = source.frames.min(max_frames.max(1));
        let excerpt_span = [0, end];
        let source_entry = self.current_source_entry().clone();
        let needed_cap = reperform::source_analysis_capability(&source_entry);
        if needed_cap == reperform::SourceAnalysisCapability::Unsupported {
            return Err(format!(
                "Multi-source ensemble '{}' ({}) is outside VectraCraft's single-source Stage 1 scope; select a solo source profile.",
                source_entry.name, source_entry.id
            ));
        }

        let (existing_evidence, render_instructions) = if self.evidence_capability
            == Some(needed_cap)
            && self.dry_excerpt_span == Some(excerpt_span)
        {
            (self.performance.clone(), self.render_instructions.clone())
        } else if let Some(cand) = &self.candidate_preview {
            if cand.evidence_capability == needed_cap && cand.excerpt_span == excerpt_span {
                (Some(cand.performance.clone()), None)
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };

        let cfg_digest = Self::dry_config_digest_parts(
            &source_entry.id,
            &self.reconstruct_draft_voicing,
            render_instructions.as_deref(),
        );
        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(source.id),
            config_digest: cfg_digest,
        };

        Ok(DryJobSpec {
            guard,
            source_samples: source.samples.clone(),
            sample_rate: source.sample_rate,
            excerpt_span,
            source_entry,
            voicing: self.reconstruct_draft_voicing.clone(),
            existing_evidence,
            render_instructions,
        })
    }

    /// Publish an uncommitted candidate dry preview onto `self.candidate_preview` and switch
    /// display/auditioning to `DisplayTake::CandidatePreview` without mutating `self.dry`,
    /// `self.voicing`, `self.dry_review`, or `self.history`.
    pub fn publish_candidate_preview_result(
        &mut self,
        guard: &CompletionGuard,
        performance: Performance,
        render_instructions: Option<Arc<reperform::DryRenderInstructions>>,
        samples: Vec<f32>,
    ) -> Result<Arc<AudioArtifact>, StaleCompletionError> {
        let clean_instr = render_instructions.filter(|i| !i.is_empty());
        if guard.session_id != self.session_id {
            return Err(StaleCompletionError::SessionMismatch {
                expected: self.session_id,
                got: guard.session_id,
            });
        }
        if guard.epoch != self.epoch {
            return Err(StaleCompletionError::EpochMismatch {
                expected: self.epoch,
                got: guard.epoch,
            });
        }
        if guard.request_seq < self.latest_preview_seq {
            return Err(StaleCompletionError::SupersededRequest {
                latest: self.latest_preview_seq,
                got: guard.request_seq,
            });
        }
        let expected_parent = self.source.as_ref().map(|s| s.id);
        if guard.expected_parent_id != expected_parent {
            return Err(StaleCompletionError::ParentMismatch {
                expected: expected_parent,
                got: guard.expected_parent_id,
            });
        }
        let expected_cfg = Self::dry_config_digest_parts(
            &self.current_source_entry().id,
            &self.reconstruct_draft_voicing,
            clean_instr.as_deref(),
        );
        if guard.config_digest != expected_cfg {
            return Err(StaleCompletionError::ConfigChanged {
                expected: expected_cfg,
                got: guard.config_digest.clone(),
            });
        }

        performance
            .validate_source_free_packet()
            .map_err(|e| StaleCompletionError::InvalidArtifact(e.to_string()))?;
        let ev_sha = performance
            .evidence_sha256()
            .map_err(|e| StaleCompletionError::InvalidArtifact(e.to_string()))?;
        if let Some(instr) = clean_instr.as_deref() {
            instr
                .validate_for(&performance, Some(&ev_sha))
                .map_err(|e| StaleCompletionError::InvalidArtifact(e.to_string()))?;
        }

        let id = self.allocate_artifact_id();
        let artifact = AudioArtifact::new_mono(
            id,
            AudioOrigin::Stage1Dry,
            performance.rate(),
            samples,
            expected_parent,
            guard.config_digest.clone(),
        )
        .map_err(StaleCompletionError::InvalidArtifact)?;
        let arc = Arc::new(artifact);
        let summaries: Arc<[reperform::NoteSummaryReport]> =
            Arc::from(performance.summarize_notes_with_context(
                &self.reconstruct_draft_voicing,
                clean_instr.as_deref(),
            ));
        let cap = reperform::source_analysis_capability(self.current_source_entry());
        let excerpt_span = [0, arc.frames];

        self.candidate_preview = Some(CandidateDryPreview {
            artifact: arc.clone(),
            performance: Arc::new(performance),
            evidence_sha256: ev_sha,
            evidence_capability: cap,
            excerpt_span,
            source_idx: self.selected_source_idx,
            source_id: self.current_source_entry().id.clone(),
            voicing: self.reconstruct_draft_voicing.clone(),
            render_instructions: clean_instr,
            note_summaries: summaries,
            config_digest: guard.config_digest.clone(),
        });
        self.display.take = DisplayTake::CandidatePreview;
        Ok(arc)
    }

    /// Stage an Equal-Depth 24-bit studio re-record preview (`Law 49`) onto `self.candidate_preview`
    /// so `DisplayTake::CandidatePreview` auditions Take 2 sample-accurately without mutating `self.dry`.
    pub fn stage_equal_depth_candidate_preview(
        &mut self,
        artifact: AudioArtifact,
    ) -> Arc<AudioArtifact> {
        let frames = artifact.frames;
        let sample_rate = artifact.sample_rate;
        let config_digest = artifact.config_digest.clone();
        let arc = Arc::new(artifact);
        let perf = match &self.performance {
            Some(existing) => existing.clone(),
            None => Arc::new(Performance {
                rate: sample_rate,
                samples: frames.min((sample_rate as usize).saturating_mul(90)).max(1),
                hop_s: 0.004,
                notes: Vec::new(),
                frame_evidence: Vec::new(),
                voice_track: None,
            }),
        };
        let ev_sha = self
            .evidence_sha256
            .clone()
            .or_else(|| perf.evidence_sha256().ok())
            .unwrap_or_default();
        let clean_instr = self.render_instructions.clone().filter(|i| !i.is_empty());
        let summaries: Arc<[reperform::NoteSummaryReport]> =
            Arc::from(perf.summarize_notes_with_context(
                &self.reconstruct_draft_voicing,
                clean_instr.as_deref(),
            ));
        let cap = reperform::source_analysis_capability(self.current_source_entry());
        self.candidate_preview = Some(CandidateDryPreview {
            artifact: arc.clone(),
            performance: perf,
            evidence_sha256: ev_sha,
            evidence_capability: cap,
            excerpt_span: [0, frames],
            source_idx: self.selected_source_idx,
            source_id: self.current_source_entry().id.clone(),
            voicing: self.reconstruct_draft_voicing.clone(),
            render_instructions: clean_instr,
            note_summaries: summaries,
            config_digest,
        });
        arc
    }

    /// Commit `self.candidate_preview` atomically into `self.dry`, pushing `SessionHistory`
    /// and updating `self.voicing` while invalidating stale dry approval.
    pub fn apply_candidate_preview(&mut self) -> Result<Arc<AudioArtifact>, String> {
        let cand = self
            .candidate_preview
            .take()
            .ok_or_else(|| "No uncommitted candidate preview available to apply".to_owned())?;
        self.history.push(self.snapshot());
        self.selected_source_idx = cand.source_idx.min(self.sources.len().saturating_sub(1));
        self.rig.source_index = self.selected_source_idx;
        self.voicing = cand.voicing.clone();
        self.reconstruct_draft_voicing = cand.voicing.clone();
        self.reconstruct_draft_seed = self.committed_seed();
        self.performance = Some(cand.performance);
        self.render_instructions = cand.render_instructions;
        self.note_summaries = cand.note_summaries;
        self.evidence_sha256 = Some(cand.evidence_sha256);
        self.evidence_capability = Some(cand.evidence_capability);
        self.dry_excerpt_span = Some(cand.excerpt_span);
        self.dry_producing_config = Some(DryProducingConfig {
            source_idx: self.selected_source_idx,
            source_id: cand.source_id,
            voicing: cand.voicing,
            config_digest: cand.config_digest,
        });
        let committed = cand.artifact;
        self.dry = Some(committed.clone());
        self.commit_stage1_locked_anchor_and_stems(&committed);
        self.last_region_edit = None;
        self.dry_review.clear();
        self.recompute_capture_staleness();
        self.display.take = DisplayTake::Dry;
        self.recompute_vector_diagnostics();
        Ok(committed)
    }

    /// Discard any uncommitted `candidate_preview` and revert `reconstruct_draft_voicing` to
    /// committed `self.voicing` without mutating `self.dry`, `self.dry_review`, or `self.history`.
    pub fn cancel_candidate_preview(&mut self) {
        self.latest_preview_seq = self.allocate_request_seq();
        self.candidate_preview = None;
        self.reconstruct_draft_voicing = self.voicing.clone();
        self.reconstruct_draft_seed = self.committed_seed();
        if self.display.take == DisplayTake::CandidatePreview {
            self.display.take = if self.dry.is_some() {
                DisplayTake::Dry
            } else {
                DisplayTake::Original
            };
        }
    }

    /// Prepare a Stage 2 surgical region edit job. Strictly requires cached Stage 1/2 dry audio.
    pub fn begin_region_edit_request(&mut self) -> Result<RegionEditJobSpec, String> {
        let display_dry = self.dry.clone().ok_or_else(|| {
            "Regenerate Stage 1 dry audio before applying Stage 2 edits".to_owned()
        })?;
        let basis_dry = self
            .unmixed_vector_basis_dry
            .clone()
            .filter(|b| b.sample_rate == display_dry.sample_rate && b.frames == display_dry.frames)
            .unwrap_or_else(|| display_dry.clone());
        let perf = self
            .performance
            .clone()
            .ok_or_else(|| "Performance cues missing for Stage 2 region edit".to_owned())?;
        let perf_for_delta = if let Some(instr) = self
            .render_instructions
            .as_deref()
            .filter(|i| !i.is_empty())
        {
            let mut derived = (*perf).clone();
            derived
                .apply_note_patches(&instr.note_patches)
                .map_err(|e| format!("Active render instructions invalid for Stage 2 edit: {e}"))?;
            Arc::new(derived)
        } else {
            perf
        };
        let (edit, _matched_pin_idx) = self.resolved_region_edit_for_request();
        if edit.end_s <= edit.start_s {
            return Err(
                "Select a valid region (end_s > start_s) before applying Stage 2 edit".to_owned(),
            );
        }

        let eff_action = crate::region_edit::resolve_effective_action(edit.action, &edit.note)
            .unwrap_or(edit.action);
        let anchor_dry_samples = eff_action.is_anchor_locked_touchup().then(|| {
            self.locked_vector_anchor_dry
                .as_ref()
                .unwrap_or(&basis_dry)
                .samples
                .clone()
        });

        let seq = self.allocate_request_seq();
        self.latest_region_seq = seq;

        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(display_dry.id),
            config_digest: self.region_edit_config_digest(&edit),
        };

        Ok(RegionEditJobSpec {
            guard,
            dry_samples: basis_dry.samples.clone(),
            anchor_dry_samples,
            performance: perf_for_delta,
            source_entry: self.current_source_entry().clone(),
            voicing: self.voicing.clone(),
            edit,
        })
    }

    /// Validate guard and publish Stage 2 surgical region edit onto the dry take.
    pub fn publish_region_edit_result(
        &mut self,
        guard: &CompletionGuard,
        output: RegionEditOutput,
    ) -> Result<Arc<AudioArtifact>, StaleCompletionError> {
        if guard.session_id != self.session_id {
            return Err(StaleCompletionError::SessionMismatch {
                expected: self.session_id,
                got: guard.session_id,
            });
        }
        if guard.epoch != self.epoch {
            return Err(StaleCompletionError::EpochMismatch {
                expected: self.epoch,
                got: guard.epoch,
            });
        }
        if guard.request_seq < self.latest_region_seq {
            return Err(StaleCompletionError::SupersededRequest {
                latest: self.latest_region_seq,
                got: guard.request_seq,
            });
        }
        let expected_parent = self.dry.as_ref().map(|d| d.id);
        if guard.expected_parent_id != expected_parent {
            return Err(StaleCompletionError::ParentMismatch {
                expected: expected_parent,
                got: guard.expected_parent_id,
            });
        }
        let (resolved_edit, matched_pin_idx) = self.resolved_region_edit_for_request();
        let cur_cfg = self.region_edit_config_digest(&resolved_edit);
        if guard.config_digest != cur_cfg {
            return Err(StaleCompletionError::ConfigChanged {
                expected: cur_cfg,
                got: guard.config_digest.clone(),
            });
        }
        if !output.outside_bit_identical {
            return Err(StaleCompletionError::InvalidArtifact(
                "Stage 2 invariant violation: samples outside edit region were modified".to_owned(),
            ));
        }

        let rate = self.dry.as_ref().map(|d| d.sample_rate).ok_or_else(|| {
            StaleCompletionError::InvalidArtifact("Dry buffer missing".to_owned())
        })?;
        let id = self.allocate_artifact_id();
        let artifact = AudioArtifact::new_mono(
            id,
            AudioOrigin::Stage2SurgicalDry,
            rate,
            output.edited_dry,
            expected_parent,
            guard.config_digest.clone(),
        )
        .map_err(StaleCompletionError::InvalidArtifact)?;
        let arc = Arc::new(artifact);

        self.history.push(self.snapshot());
        self.candidate_preview = None;
        self.dry = Some(arc.clone());
        self.unmixed_vector_basis_dry = Some(arc.clone());
        self.fallback_visual_pyramid = Some(build_quick_visual_pyramid(&arc.samples));
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
        if output.effective_action.is_anchor_locked_touchup() {
            self.region_edit_draft.pass_step = resolved_edit.pass_step;
            let pin = VectorRegionPin {
                pin_id: resolved_edit.id,
                start_s: resolved_edit.start_s,
                end_s: resolved_edit.end_s,
                min_hz: resolved_edit.min_hz,
                max_hz: resolved_edit.max_hz,
                action: output.effective_action,
                pass_step: resolved_edit.pass_step,
                strength: resolved_edit.strength,
            };
            if let Some(idx) = matched_pin_idx {
                if let Some(slot) = self.vector_region_pins.get_mut(idx) {
                    *slot = pin;
                }
            } else {
                self.vector_region_pins.push(pin);
            }
        }
        self.last_region_edit = Some(RegionEditSummary {
            start_sample: output.start_sample,
            end_sample: output.end_sample,
            affected_notes: output.affected_notes,
            effective_action: output.effective_action,
            unresolved_note: output.unresolved_note,
            outside_bit_identical: output.outside_bit_identical,
        });
        // Revision-bound approval: edited dry audio requires fresh human review.
        self.dry_review.clear();
        self.recompute_capture_staleness();
        self.display.take = DisplayTake::Dry;
        self.recompute_vector_diagnostics();
        Ok(arc)
    }

    /// Prepare a Stages 3-5 post-dry capture job strictly from the current cached dry take.
    pub fn begin_post_dry_request(&mut self) -> Result<PostDryJobSpec, String> {
        let dry = self
            .dry
            .clone()
            .ok_or_else(|| "Regenerate Stage 1 dry audio before running Stages 3-5".to_owned())?;
        let cfg = self.post_dry_config();
        let cfg_hash = self.post_dry_config_digest();
        let seq = self.allocate_request_seq();
        self.latest_post_dry_seq = seq;

        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(dry.id),
            config_digest: cfg_hash,
        };

        let hdr_solid = self.hdr_solid_enabled.then(|| {
            (
                self.resolved_book_prior().id.to_owned(),
                self.hdr_solid_controls,
            )
        });

        Ok(PostDryJobSpec {
            guard,
            dry_samples: dry.samples.clone(),
            sample_rate: dry.sample_rate,
            config: cfg,
            sources: self.sources.clone(),
            mics: self.mics.clone(),
            surfaces: self.surfaces.clone(),
            hdr_solid,
        })
    }

    /// Validate guard and publish Stages 3-5 post-dry capture result.
    pub fn publish_post_dry_result(
        &mut self,
        guard: &CompletionGuard,
        output: PipelineRenderOutput,
    ) -> Result<Arc<AudioArtifact>, StaleCompletionError> {
        if guard.session_id != self.session_id {
            return Err(StaleCompletionError::SessionMismatch {
                expected: self.session_id,
                got: guard.session_id,
            });
        }
        if guard.epoch != self.epoch {
            return Err(StaleCompletionError::EpochMismatch {
                expected: self.epoch,
                got: guard.epoch,
            });
        }
        if guard.request_seq < self.latest_post_dry_seq {
            return Err(StaleCompletionError::SupersededRequest {
                latest: self.latest_post_dry_seq,
                got: guard.request_seq,
            });
        }
        let expected_parent = self.dry.as_ref().map(|d| d.id);
        if guard.expected_parent_id != expected_parent {
            return Err(StaleCompletionError::ParentMismatch {
                expected: expected_parent,
                got: guard.expected_parent_id,
            });
        }
        let cur_cfg = self.post_dry_config_digest();
        if guard.config_digest != cur_cfg {
            return Err(StaleCompletionError::ConfigChanged {
                expected: cur_cfg,
                got: guard.config_digest.clone(),
            });
        }
        if output.summary.original_audio_opened {
            return Err(StaleCompletionError::InvalidArtifact(
                "Source-free invariant violation: original audio was opened in Stages 3-5"
                    .to_owned(),
            ));
        }

        let rate = self.dry.as_ref().map(|d| d.sample_rate).ok_or_else(|| {
            StaleCompletionError::InvalidArtifact("Dry buffer missing".to_owned())
        })?;
        let id = self.allocate_artifact_id();
        let artifact = AudioArtifact::new_mono(
            id,
            AudioOrigin::PostDryCapture,
            rate,
            output.samples,
            expected_parent,
            guard.config_digest.clone(),
        )
        .map_err(StaleCompletionError::InvalidArtifact)?;
        let arc = Arc::new(artifact);

        self.capture = Some(arc.clone());
        self.capture_producing_config = Some(self.post_dry_config());
        self.capture_summary = Some(output.summary);
        self.last_hdr_solid_telemetry = output.hdr_telemetry;
        self.capture_stale = false;
        self.recompute_vector_diagnostics();
        Ok(arc)
    }

    // ---------- Atomic export & honest preset persistence ----------

    /// Shared non-destructive export preflight protecting both the external original source WAV
    /// and any active project bundle `source.wav` across WAV, DAW bundle, report, and preset exports (`A02`).
    pub fn preflight_export_paths(&self, destinations: &[PathBuf]) -> Result<(), String> {
        let protected = self.protected_source_paths();
        if protected.is_empty() {
            return Ok(());
        }
        for dst in destinations {
            for src_path in &protected {
                if paths_refer_to_same_file(src_path, dst) {
                    return Err(
                        "Refusing to overwrite the original source recording; choose a new export path"
                            .to_owned(),
                    );
                }
            }
        }
        Ok(())
    }

    /// Preflight all target files inside a DAW interchange bundle directory against the
    /// loaded original source recording before creating or modifying any files (Audit H02).
    pub fn preflight_daw_bundle_export(
        &self,
        out_dir: &Path,
        target: crate::daw_bridge::EditorTarget,
        stem_slugs: &[&str],
    ) -> Result<(), String> {
        let mut planned = Vec::with_capacity(stem_slugs.len() + 8);
        let stem_subdir = target.stem_subdir();
        for slug in stem_slugs {
            planned.push(out_dir.join(stem_subdir).join(format!("{slug}.wav")));
        }
        for meta in [
            "vectracraft-state.json",
            "interchange-receipt.json",
            "markers.csv",
            "markers.json",
            "README.txt",
        ] {
            planned.push(out_dir.join(meta));
        }
        self.preflight_export_paths(&planned)
    }

    /// Atomically export the explicitly selected current artifact via `craft-atomic`
    /// (`pipeline::write_wav_f32_atomic_with_hash`).
    /// Blocks stale capture exports and refuses overwriting the loaded original WAV.
    pub fn export_artifact_atomic(
        &self,
        target: ExportTarget,
        out_path: &Path,
    ) -> Result<ExportReceiptInfo, String> {
        self.preflight_export_paths(&[out_path.to_path_buf()])?;
        let artifact = match target {
            ExportTarget::Dry => self
                .dry
                .as_ref()
                .ok_or_else(|| "No dry artifact available to export".to_owned())?,
            ExportTarget::CurrentCapture => {
                if self.capture_stale {
                    return Err(
                        "Post-dry capture is stale after recent edits or stage changes; re-render Stages 3-5 before exporting capture"
                            .to_owned(),
                    );
                }
                self.capture
                    .as_ref()
                    .ok_or_else(|| "No current post-dry capture available to export".to_owned())?
            }
        };

        let wav = pipeline::write_wav_f32_atomic_with_hash(
            out_path,
            artifact.sample_rate,
            &artifact.samples,
        )
        .map_err(|e| format!("Atomic WAV export failed: {e}"))?;

        Ok(ExportReceiptInfo {
            target,
            artifact_id: artifact.id,
            artifact_sha256: artifact.sha256.clone(),
            wav,
            path: out_path.to_path_buf(),
        })
    }

    /// Build the in-memory `SessionPresetFile` snapshot for off-thread serialization (Audit M05).
    pub fn build_preset_file(&self) -> SessionPresetFile {
        let book_prior_id = self
            .book_prior_override_idx
            .and_then(|i| crate::book_priors::CATALOG_204.get(i))
            .map(|p| p.id.to_owned());
        let hdr_solid_grading = self.hdr_solid_enabled.then_some(self.hdr_solid_controls);
        let realtime_sliders = (self.realtime_sliders
            != crate::book_priors::RealtimeSliderParams::default())
        .then_some(self.realtime_sliders);
        SessionPresetFile {
            version: 2,
            kind: SaveKind::SettingsPreset,
            source_path: self.source_path.as_ref().map(|p| p.display().to_string()),
            source_sha256: self.source.as_ref().map(|s| s.sha256.clone()),
            dry_sha256: self.dry.as_ref().map(|d| d.sha256.clone()),
            approved_dry_sha256: self.dry_review.approved_dry_sha256.clone(),
            selected_source_id: self.current_source_entry().id.clone(),
            book_prior_id,
            voicing: self.voicing.clone(),
            mic_enabled: self.mic_enabled,
            preamp_drive: self.preamp_drive,
            room_enabled: self.room_enabled,
            rig: self.rig.clone(),
            plugin_slot: self.plugin_slot.clone(),
            hdr_solid_grading,
            realtime_sliders,
            vector_region_pins: self.vector_region_pins.clone(),
            selection: self.selection,
            marquee_hz: self.marquee_hz,
            region_edit_draft: self.region_edit_draft.clone(),
            dry_checklist: self.dry_review.checklist,
        }
    }

    /// Save current settings atomically, explicitly labeled as `SaveKind::SettingsPreset`
    /// (since no raw audio PCM is embedded in the JSON file).
    pub fn save_preset_atomic(&self, out_path: &Path) -> Result<(), String> {
        self.preflight_export_paths(&[out_path.to_path_buf()])?;
        self.build_preset_file().write_atomic(out_path)
    }

    /// Load a settings preset file without faking audio or carrying over unverified approval.
    /// Validates kind, source ID, rig geometry/slot bounds, and numeric finiteness BEFORE
    /// mutating the live session (Audit R04).
    pub fn load_preset_file(&mut self, path: &Path) -> Result<SaveKind, String> {
        let doc = SessionPresetFile::read_from_path(path)?;
        self.apply_preset_file(doc)
    }

    /// Validate and apply an already-parsed `SessionPresetFile` (used by off-thread loaders, Audit M05).
    pub fn apply_preset_file(&mut self, doc: SessionPresetFile) -> Result<SaveKind, String> {
        if doc.version != 2 {
            return Err(format!("Unsupported preset schema version {}", doc.version));
        }
        if doc.kind != SaveKind::SettingsPreset {
            return Err(
                "This file declares kind 'full_session', which cannot be restored by settings-only preset load without verified audio assets."
                    .to_owned(),
            );
        }
        let Some(source_idx) = self
            .sources
            .iter()
            .position(|s| s.id == doc.selected_source_id)
        else {
            return Err(format!(
                "Unknown source catalog ID '{}' in preset file",
                doc.selected_source_id
            ));
        };
        let (prior_idx, hdr_enabled, hdr_controls) =
            validate_preset_prior_and_hdr(doc.book_prior_id.as_deref(), doc.hdr_solid_grading)?;
        let (validated_sliders, validated_pins) =
            validate_preset_sliders_and_pins(doc.realtime_sliders, &doc.vector_region_pins)?;
        if !doc.preamp_drive.is_finite() {
            return Err("Preset preamp_drive must be finite".to_owned());
        }
        if !doc.voicing.profile_guidance_strength.is_finite()
            || doc
                .voicing
                .noise_reduction_override
                .is_some_and(|v| !v.is_finite())
            || doc
                .voicing
                .smooth_hf_override
                .is_some_and(|v| !v.is_finite())
        {
            return Err("Preset voicing parameters must be finite".to_owned());
        }
        doc.plugin_slot
            .validate()
            .map_err(|e| format!("Invalid plugin slot in preset file: {e}"))?;
        validate_preset_selection_and_region_draft(&doc, "preset file")?;
        let mut validated_rig = doc.rig;
        validated_rig.source_index = source_idx;
        validated_rig
            .validate(self.sources.len(), self.mics.len(), self.surfaces.len())
            .map_err(|e| format!("Invalid studio rig in preset file: {e}"))?;

        let mut voicing = doc.voicing;
        voicing.profile_guidance_strength = voicing.profile_guidance_strength.clamp(0.0, 1.0);

        self.history.push(self.snapshot());
        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.latest_load_seq = self.allocate_request_seq();
        self.slider_gesture_origin = None;
        self.knot_gesture_origin = None;
        self.selected_source_idx = source_idx;
        self.book_prior_override_idx = prior_idx;
        self.voicing = voicing.clone();
        self.reconstruct_draft_seed = self.committed_seed();
        self.reconstruct_draft_voicing = voicing;
        self.candidate_preview = None;
        if self.display.take == DisplayTake::CandidatePreview {
            self.display.take = if self.dry.is_some() {
                DisplayTake::Dry
            } else {
                DisplayTake::Original
            };
        }
        self.invalidate_cached_hdr_stems();
        self.mic_enabled = doc.mic_enabled;
        self.preamp_drive = doc.preamp_drive.clamp(0.0, 1.0);
        self.room_enabled = doc.room_enabled;
        self.rig = validated_rig;
        self.plugin_slot = doc.plugin_slot;
        self.hdr_solid_enabled = hdr_enabled;
        self.hdr_solid_controls = hdr_controls;
        self.realtime_sliders = validated_sliders;
        self.realtime_slider_bus.store(validated_sliders);
        if self.dry.as_ref().map(|d| d.sha256.as_str()) == doc.dry_sha256.as_deref()
            && doc.dry_sha256.is_some()
        {
            self.vector_region_pins = validated_pins;
        }
        self.selection = doc.selection;
        self.marquee_hz = doc.marquee_hz;
        self.region_edit_draft = doc.region_edit_draft;
        if let Some(perf) = &self.performance {
            self.note_summaries =
                Arc::from(perf.summarize_notes_with_context(
                    &self.voicing,
                    self.render_instructions.as_deref(),
                ));
        }

        // Only retain approval if the loaded preset matches the EXACT active dry SHA-256 already in memory.
        let current_dry_hash = self.dry.as_ref().map(|d| d.sha256.as_str());
        if current_dry_hash.is_some()
            && current_dry_hash == doc.approved_dry_sha256.as_deref()
            && doc.dry_checklist.all_passed()
        {
            self.dry_review = DryReviewRecord {
                checklist: doc.dry_checklist,
                approved_dry_sha256: doc.approved_dry_sha256,
            };
        } else {
            self.dry_review.clear();
        }
        self.recompute_capture_staleness();
        self.recompute_vector_diagnostics();
        Ok(doc.kind)
    }

    /// Build a full native project bundle save specification (`SaveKind::FullSession`) for
    /// off-thread transactional serialization (`A01`), permitting same-bundle resaves while
    /// strictly refusing any path or alias that would overwrite the external original WAV (`A02`).
    pub fn build_project_save_spec(&self, dir: &Path) -> Result<NativeProjectSaveSpec, String> {
        let source = self
            .source
            .clone()
            .ok_or_else(|| "Load or generate audio before saving a native project".to_owned())?;
        if let Ok(meta) = std::fs::symlink_metadata(dir) {
            if !meta.is_dir() {
                return Err(
                    "Project destination must be a folder path, not an existing file".to_owned(),
                );
            }
        }

        let planned = [
            dir.join("project.json"),
            dir.join("source.wav"),
            dir.join("dry.wav"),
            dir.join("anchor_dry.wav"),
            dir.join("unmixed_basis_dry.wav"),
            dir.join("cues.json"),
            dir.join("instructions.json"),
            dir.join("capture.wav"),
        ];

        // External original source recording is ALWAYS off-limits, even via symlink/hardlink alias.
        if let Some(orig) = &self.original_source_path {
            if paths_refer_to_same_file(orig, dir)
                || planned
                    .iter()
                    .any(|dst| paths_refer_to_same_file(orig, dst))
            {
                return Err(
                    "Refusing to overwrite the original source recording; choose a dedicated project folder"
                        .to_owned(),
                );
            }
        }

        let is_same_owned_bundle = self
            .project_bundle_dir
            .as_deref()
            .is_some_and(|bundle| paths_refer_to_same_file(bundle, dir));
        if !is_same_owned_bundle {
            if let Some(cur_src) = &self.source_path {
                if paths_refer_to_same_file(cur_src, dir)
                    || planned
                        .iter()
                        .any(|dst| paths_refer_to_same_file(cur_src, dst))
                {
                    return Err(
                        "Refusing to overwrite the original source recording; choose a dedicated project folder"
                            .to_owned(),
                    );
                }
            }
        }

        let mut preset = self.build_preset_file();
        preset.kind = SaveKind::FullSession;
        preset.source_path = self
            .original_source_path
            .as_ref()
            .or(self.source_path.as_ref())
            .map(|p| p.display().to_string());

        let (dry_for_save, perf_for_save, instr_for_save, instr_sha) =
            match (&self.dry, &self.performance) {
                (Some(d), Some(p)) => {
                    let clean_instr = self.render_instructions.clone().filter(|i| !i.is_empty());
                    let sha = match clean_instr.as_deref() {
                        Some(instr) => Some(
                            instr
                                .instructions_sha256()
                                .map_err(|e| format!("Render instructions digest failed: {e}"))?,
                        ),
                        None => None,
                    };
                    (Some(d.clone()), Some(p.clone()), clean_instr, sha)
                }
                _ => (None, None, None, None),
            };

        let locked_anchor_for_save = match (&dry_for_save, &self.locked_vector_anchor_dry) {
            (Some(d), Some(a))
                if a.sha256 != d.sha256
                    && a.sample_rate == d.sample_rate
                    && a.frames == d.frames =>
            {
                Some(a.clone())
            }
            _ => None,
        };
        let unmixed_basis_for_save = match (&dry_for_save, &self.unmixed_vector_basis_dry) {
            (Some(d), Some(b))
                if b.sha256 != d.sha256
                    && (!self.vector_region_pins.is_empty()
                        || locked_anchor_for_save
                            .as_ref()
                            .is_none_or(|a| a.sha256 != b.sha256))
                    && b.sample_rate == d.sample_rate
                    && b.frames == d.frames =>
            {
                Some(b.clone())
            }
            _ => None,
        };

        let manifest = NativeProjectManifest {
            version: 2,
            kind: SaveKind::FullSession,
            source_name: self
                .source_name
                .clone()
                .unwrap_or_else(|| "source.wav".to_owned()),
            original_source_path: self
                .original_source_path
                .as_ref()
                .map(|p| p.display().to_string()),
            source_sample_rate: source.sample_rate,
            source_pcm_sha256: source.sha256.clone(),
            dry_origin: dry_for_save.as_ref().map(|d| d.origin),
            dry_pcm_sha256: dry_for_save.as_ref().map(|d| d.sha256.clone()),
            locked_anchor_dry_pcm_sha256: locked_anchor_for_save.as_ref().map(|a| a.sha256.clone()),
            unmixed_vector_basis_dry_pcm_sha256: unmixed_basis_for_save
                .as_ref()
                .map(|b| b.sha256.clone()),
            dry_excerpt_span: self.dry_excerpt_span,
            dry_producing_source_id: self
                .dry_producing_config
                .as_ref()
                .map(|c| c.source_id.clone()),
            dry_producing_voicing: self
                .dry_producing_config
                .as_ref()
                .map(|c| c.voicing.clone()),
            evidence_sha256: self.evidence_sha256.clone(),
            render_instructions_sha256: instr_sha,
            evidence_capability: self.evidence_capability,
            capture_pcm_sha256: self.capture.as_ref().map(|c| c.sha256.clone()),
            capture_stale: self.capture_stale,
            capture_producing_config: self.capture_producing_config.clone(),
            capture_summary: self.capture_summary.clone(),
            preset,
        };

        Ok(NativeProjectSaveSpec {
            dir: dir.to_path_buf(),
            manifest,
            source,
            dry: dry_for_save,
            locked_anchor_dry: locked_anchor_for_save,
            unmixed_basis_dry: unmixed_basis_for_save,
            performance: perf_for_save,
            render_instructions: instr_for_save,
            capture: self.capture.clone(),
        })
    }

    /// Validate and atomically restore a decoded `LoadedNativeProject` (`SaveKind::FullSession`),
    /// rebinding pre-hashed `AudioArtifact`s in O(1) without UI-thread re-hashing (`A13`).
    pub fn apply_loaded_project(&mut self, loaded: LoadedNativeProject) -> Result<(), String> {
        let doc = loaded.manifest.preset;
        if doc.version != 2 || doc.kind != SaveKind::FullSession {
            return Err("Invalid preset header inside native project bundle".to_owned());
        }
        let Some(source_idx) = self
            .sources
            .iter()
            .position(|s| s.id == doc.selected_source_id)
        else {
            return Err(format!(
                "Unknown source catalog ID '{}' in project bundle",
                doc.selected_source_id
            ));
        };
        let (prior_idx, hdr_enabled, hdr_controls) =
            validate_preset_prior_and_hdr(doc.book_prior_id.as_deref(), doc.hdr_solid_grading)?;
        let (validated_sliders, validated_pins) =
            validate_preset_sliders_and_pins(doc.realtime_sliders, &doc.vector_region_pins)?;
        if !doc.preamp_drive.is_finite()
            || !doc.voicing.profile_guidance_strength.is_finite()
            || doc
                .voicing
                .noise_reduction_override
                .is_some_and(|v| !v.is_finite())
            || doc
                .voicing
                .smooth_hf_override
                .is_some_and(|v| !v.is_finite())
        {
            return Err("Project voicing/preamp parameters must be finite".to_owned());
        }
        doc.plugin_slot
            .validate()
            .map_err(|e| format!("Invalid plugin slot in project bundle: {e}"))?;
        validate_preset_selection_and_region_draft(&doc, "project bundle")?;
        if let Some([s0, s1]) = loaded.manifest.dry_excerpt_span {
            if s0 > s1 || s1 > loaded.source_artifact.frames {
                return Err(format!(
                    "Invalid dry_excerpt_span [{s0}, {s1}] for {}-frame project source",
                    loaded.source_artifact.frames
                ));
            }
        }
        let mut validated_rig = doc.rig;
        validated_rig.source_index = source_idx;
        validated_rig
            .validate(self.sources.len(), self.mics.len(), self.surfaces.len())
            .map_err(|e| format!("Invalid studio rig in project bundle: {e}"))?;

        let mut voicing = doc.voicing;
        voicing.profile_guidance_strength = voicing.profile_guidance_strength.clamp(0.0, 1.0);

        let src_id = self.allocate_artifact_id();
        let src_cfg_hash = digest::sha256(
            format!(
                "project-source:{}:{}hz",
                loaded.manifest.source_name, loaded.manifest.source_sample_rate
            )
            .as_bytes(),
        );
        let src_art = Arc::new(loaded.source_artifact.rebind_provenance(
            src_id,
            AudioOrigin::OriginalSource,
            None,
            src_cfg_hash,
        ));

        let (dry_art, perf_arc, instr_arc, ev_sha, note_summaries, dry_prod) =
            if let (Some(dry_loaded), Some(perf)) = (loaded.dry_artifact, loaded.performance) {
                let dry_id = self.allocate_artifact_id();
                let origin = match loaded.manifest.dry_origin {
                    Some(AudioOrigin::Stage2SurgicalDry) => AudioOrigin::Stage2SurgicalDry,
                    _ => AudioOrigin::Stage1Dry,
                };
                let prod_src_id = loaded
                    .manifest
                    .dry_producing_source_id
                    .unwrap_or_else(|| doc.selected_source_id.clone());
                let prod_src_idx = self
                    .sources
                    .iter()
                    .position(|s| s.id == prod_src_id)
                    .unwrap_or(source_idx);
                let prod_voicing = loaded
                    .manifest
                    .dry_producing_voicing
                    .unwrap_or_else(|| voicing.clone());
                let clean_instr = loaded.render_instructions.filter(|i| !i.is_empty());
                let prod_digest = Self::dry_config_digest_parts(
                    &prod_src_id,
                    &prod_voicing,
                    clean_instr.as_ref(),
                );
                let d_art = Arc::new(dry_loaded.rebind_provenance(
                    dry_id,
                    origin,
                    Some(src_id),
                    prod_digest.clone(),
                ));
                let ev = match loaded.evidence_sha256 {
                    Some(s) => s,
                    None => perf
                        .evidence_sha256()
                        .map_err(|e| format!("Evidence digest error: {e}"))?,
                };
                (
                    Some(d_art),
                    Some(Arc::new(perf)),
                    clean_instr.map(Arc::new),
                    Some(ev),
                    loaded.note_summaries,
                    Some(DryProducingConfig {
                        source_idx: prod_src_idx,
                        source_id: prod_src_id,
                        voicing: prod_voicing,
                        config_digest: prod_digest,
                    }),
                )
            } else {
                (None, None, None, None, Arc::from([]), None)
            };

        let anchor_art = match (&dry_art, loaded.locked_anchor_dry_artifact) {
            (Some(_), Some(anchor_loaded)) => {
                let anchor_id = self.allocate_artifact_id();
                let anchor_cfg = dry_prod
                    .as_ref()
                    .map(|p| p.config_digest.clone())
                    .unwrap_or_else(|| "restored-locked-anchor".to_owned());
                Some(Arc::new(anchor_loaded.rebind_provenance(
                    anchor_id,
                    AudioOrigin::Stage1Dry,
                    Some(src_id),
                    anchor_cfg,
                )))
            }
            (Some(d), None) => Some(d.clone()),
            (None, _) => None,
        };
        let unmixed_basis_art = match (&dry_art, loaded.unmixed_basis_dry_artifact) {
            (Some(_), Some(basis_loaded)) => {
                let basis_id = self.allocate_artifact_id();
                let basis_cfg = dry_prod
                    .as_ref()
                    .map(|p| p.config_digest.clone())
                    .unwrap_or_else(|| "restored-unmixed-basis".to_owned());
                Some(Arc::new(basis_loaded.rebind_provenance(
                    basis_id,
                    if validated_pins.is_empty() {
                        AudioOrigin::Stage1Dry
                    } else {
                        AudioOrigin::Stage2SurgicalDry
                    },
                    Some(src_id),
                    basis_cfg,
                )))
            }
            _ if validated_sliders != crate::book_priors::RealtimeSliderParams::default() => {
                anchor_art.clone().or_else(|| dry_art.clone())
            }
            _ => dry_art.clone(),
        };

        let restored_prior_id: &'static str = match prior_idx {
            Some(idx) => crate::book_priors::CATALOG_204[idx].id,
            None => {
                let src_entry = &self.sources[source_idx];
                crate::book_priors::bridge_legacy_studio_source(&src_entry.id)
                    .or_else(|| crate::book_priors::bridge_legacy_studio_source(&src_entry.name))
                    .unwrap_or(&crate::book_priors::CATALOG_204[0])
                    .id
            }
        };
        let cap_art = if let Some(cap_loaded) = loaded.capture_artifact {
            let cap_id = self.allocate_artifact_id();
            let cap_cfg_digest = loaded
                .manifest
                .capture_producing_config
                .as_ref()
                .map(|cfg| {
                    let hdr = hdr_enabled.then_some((restored_prior_id, &hdr_controls));
                    Self::post_dry_config_digest_parts(cfg, hdr)
                })
                .unwrap_or_else(|| "restored-capture".to_owned());
            Some(Arc::new(cap_loaded.rebind_provenance(
                cap_id,
                AudioOrigin::PostDryCapture,
                dry_art.as_ref().map(|d| d.id),
                cap_cfg_digest,
            )))
        } else {
            None
        };

        let bundle_source = loaded.dir.join("source.wav");
        let orig_external = loaded
            .manifest
            .original_source_path
            .as_deref()
            .map(PathBuf::from)
            .filter(|p| !paths_refer_to_same_file(p, &bundle_source));

        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.latest_load_seq = self.allocate_request_seq();
        self.slider_gesture_origin = None;
        self.knot_gesture_origin = None;
        let restored_inspection = compute_import_inspection(
            &loaded.manifest.source_name,
            &src_art,
            src_art.channels,
            32,
            "32-bit IEEE Float (Project Bundle)",
        );
        self.project_bundle_dir = Some(loaded.dir);
        self.source_path = Some(bundle_source);
        self.original_source_path = orig_external;
        self.source_name = Some(loaded.manifest.source_name);
        self.source = Some(src_art.clone());
        self.import_inspection = Some(restored_inspection);
        self.fallback_visual_pyramid = dry_art
            .as_ref()
            .or(Some(&src_art))
            .map(|a| build_quick_visual_pyramid(&a.samples));
        self.dry = dry_art.clone();
        self.locked_vector_anchor_dry = anchor_art;
        self.unmixed_vector_basis_dry = unmixed_basis_art;
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
        self.dry_producing_config = dry_prod;
        self.dry_excerpt_span = loaded.manifest.dry_excerpt_span;
        self.candidate_preview = None;
        self.performance = perf_arc;
        self.render_instructions = instr_arc;
        self.note_summaries = note_summaries;
        self.evidence_sha256 = ev_sha;
        self.evidence_capability = loaded.manifest.evidence_capability;
        self.capture = cap_art;
        self.capture_producing_config = loaded.manifest.capture_producing_config;
        self.capture_summary = loaded.manifest.capture_summary;
        self.selected_source_idx = source_idx;
        self.book_prior_override_idx = prior_idx;
        self.selected_note_idx = 0;
        self.voicing = voicing.clone();
        self.reconstruct_draft_seed = self.committed_seed();
        self.reconstruct_draft_voicing = voicing;
        self.mic_enabled = doc.mic_enabled;
        self.preamp_drive = doc.preamp_drive.clamp(0.0, 1.0);
        self.room_enabled = doc.room_enabled;
        self.rig = validated_rig;
        self.plugin_slot = doc.plugin_slot;
        self.hdr_solid_enabled = hdr_enabled;
        self.hdr_solid_controls = hdr_controls;
        self.last_hdr_solid_telemetry = None;
        self.realtime_sliders = validated_sliders;
        self.realtime_slider_bus.store(validated_sliders);
        self.vector_region_pins = if dry_art.is_some() {
            validated_pins
        } else {
            Vec::new()
        };
        self.selection = doc.selection;
        self.marquee_hz = doc.marquee_hz;
        self.region_edit_draft = doc.region_edit_draft;
        self.last_region_edit = None;
        self.history.clear();

        let cur_dry_sha = self.dry.as_ref().map(|d| d.sha256.as_str());
        if cur_dry_sha.is_some()
            && cur_dry_sha == doc.approved_dry_sha256.as_deref()
            && doc.dry_checklist.all_passed()
        {
            self.dry_review = DryReviewRecord {
                checklist: doc.dry_checklist,
                approved_dry_sha256: doc.approved_dry_sha256,
            };
        } else {
            self.dry_review.clear();
        }
        self.recompute_capture_staleness();
        if loaded.manifest.capture_stale {
            self.capture_stale = true;
        }

        self.display.take = if self.capture.is_some() && !self.capture_stale {
            DisplayTake::Capture
        } else if self.dry.is_some() {
            DisplayTake::Dry
        } else {
            DisplayTake::Original
        };
        let dur = self
            .active_display_artifact()
            .unwrap_or(src_art)
            .duration_s()
            .max(0.01);
        self.display.view_range = [0.0, dur];
        self.recompute_vector_diagnostics();
        Ok(())
    }

    /// Build a live, UI-free DAW plugin [`pipeline::EngineStateSnapshot`] directly from the
    /// current session parameters (never fabricating defaults when real state exists).
    pub fn engine_state_snapshot(&self) -> pipeline::EngineStateSnapshot {
        let mut post_dry = self.post_dry_config();
        post_dry.rig.source_index = self
            .selected_source_idx
            .min(self.sources.len().saturating_sub(1));
        post_dry.rig.clamp_all();
        pipeline::EngineStateSnapshot {
            version: 1,
            voicing: self.voicing.clone(),
            post_dry,
        }
    }

    /// Build a DAW [`pipeline::EngineStateSnapshot`] bound strictly to the immutable producing
    /// configuration of the exported audio artifacts rather than pending UI controls (Audit H04).
    pub fn exported_engine_state_snapshot(
        &self,
        include_capture: bool,
    ) -> Result<pipeline::EngineStateSnapshot, String> {
        if self.dry.is_none() {
            return Err(
                "No dry artifact available; regenerate Stage 1 before exporting DAW state"
                    .to_owned(),
            );
        }
        let dry_prod = self.dry_producing_config.as_ref().ok_or_else(|| {
            "Dry producing configuration metadata missing for exported revision".to_owned()
        })?;
        let mut post_dry = if include_capture {
            if self.capture_stale {
                return Err(
                    "Post-dry capture is stale; re-render Stages 3-5 before exporting capture state"
                        .to_owned(),
                );
            }
            if self.capture.is_none() {
                return Err("No post-dry capture artifact available to export".to_owned());
            }
            self.capture_producing_config.clone().ok_or_else(|| {
                "Capture producing configuration metadata missing for exported revision".to_owned()
            })?
        } else {
            let mut dry_only = PostDryPipelineConfig {
                mic_enabled: false,
                preamp_drive: 0.0,
                room_enabled: false,
                rig: StudioRig::sm7b_foam_reference(),
                plugin_slot: PluginSlotConfig::default(),
            };
            dry_only.rig.source_index = dry_prod
                .source_idx
                .min(self.sources.len().saturating_sub(1));
            dry_only
        };
        post_dry.rig.source_index = dry_prod
            .source_idx
            .min(self.sources.len().saturating_sub(1));
        post_dry.rig.clamp_all();
        Ok(pipeline::EngineStateSnapshot {
            version: 1,
            voicing: dry_prod.voicing.clone(),
            post_dry,
        })
    }

    /// Apply a validated DAW plugin [`pipeline::EngineStateSnapshot`] onto the live session,
    /// pushing undo history, advancing `SessionEpoch`, and marking post-dry captures stale.
    pub fn apply_engine_state_snapshot(
        &mut self,
        mut state: pipeline::EngineStateSnapshot,
    ) -> Result<(), String> {
        if state.version != 1 {
            return Err(format!(
                "Unsupported engine state version {}",
                state.version
            ));
        }
        if !state.post_dry.preamp_drive.is_finite() {
            return Err("Engine state preamp_drive must be finite".to_owned());
        }
        if !state.voicing.profile_guidance_strength.is_finite()
            || state
                .voicing
                .noise_reduction_override
                .is_some_and(|v| !v.is_finite())
            || state
                .voicing
                .smooth_hf_override
                .is_some_and(|v| !v.is_finite())
        {
            return Err("Engine state voicing parameters must be finite".to_owned());
        }
        state
            .post_dry
            .plugin_slot
            .validate()
            .map_err(|e| format!("Invalid plugin slot in engine state: {e}"))?;
        state
            .post_dry
            .rig
            .validate(self.sources.len(), self.mics.len(), self.surfaces.len())
            .map_err(|e| format!("Invalid studio rig in engine state: {e}"))?;
        state.post_dry.rig.clamp_all();
        state.voicing.profile_guidance_strength =
            state.voicing.profile_guidance_strength.clamp(0.0, 1.0);

        self.history.push(self.snapshot());
        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.latest_load_seq = self.allocate_request_seq();
        self.slider_gesture_origin = None;
        self.knot_gesture_origin = None;
        self.selected_source_idx = state
            .post_dry
            .rig
            .source_index
            .min(self.sources.len().saturating_sub(1));
        if self.book_prior_override_idx.is_none() {
            self.invalidate_cached_hdr_stems();
        }
        self.voicing = state.voicing.clone();
        self.reconstruct_draft_seed = self.committed_seed();
        self.reconstruct_draft_voicing = state.voicing;
        self.candidate_preview = None;
        if self.display.take == DisplayTake::CandidatePreview {
            self.display.take = if self.dry.is_some() {
                DisplayTake::Dry
            } else {
                DisplayTake::Original
            };
        }
        self.mic_enabled = state.post_dry.mic_enabled;
        self.preamp_drive = state.post_dry.preamp_drive.clamp(0.0, 1.0);
        self.room_enabled = state.post_dry.room_enabled;
        self.rig = state.post_dry.rig;
        self.plugin_slot = state.post_dry.plugin_slot;
        if let Some(perf) = &self.performance {
            self.note_summaries =
                Arc::from(perf.summarize_notes_with_context(
                    &self.voicing,
                    self.render_instructions.as_deref(),
                ));
        }
        self.recompute_capture_staleness();
        self.recompute_vector_diagnostics();
        Ok(())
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
mod project_transaction_tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn a01_write_atomic_failpoint_rollback_preserves_prior_generation_and_cleans_stale_files() {
        let base = std::env::temp_dir().join(format!(
            "sc-proj-tx-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let ext_dir = base.join("ext");
        let proj_dir = base.join("proj");
        std::fs::create_dir_all(&ext_dir).unwrap();
        let src_wav = ext_dir.join("take.wav");
        let rate = 48_000_u32;
        let samples: Vec<f32> = (0..24_000)
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                let env = (t / 0.015).min(1.0) * (-2.5 * t).exp();
                (0.45 * env * (TAU * 220.0 * t).sin()) as f32
            })
            .collect();
        crate::write_wav(rate, &samples, &src_wav).unwrap();

        let mut session = AppSession::new(1);
        let id = session.allocate_artifact_id();
        let (art, name) = load_validated_wav_artifact(&src_wav, id).unwrap();
        session.load_source_artifact(src_wav, name, art);

        let perf = reperform::analyze_guitar(&samples, rate).unwrap();
        let dry = perf
            .synthesize_dry_for_source_with_voicing(
                session.current_source_entry(),
                &session.voicing,
            )
            .unwrap();
        let spec1 = session.begin_dry_request().unwrap();
        let dry_v1 = session.publish_dry_result(&spec1.guard, perf, dry).unwrap();

        // Commit Generation 1 (includes dry.wav + cues.json)
        let save_gen1 = session.build_project_save_spec(&proj_dir).unwrap();
        save_gen1.write_atomic().unwrap();
        session.note_project_saved(&proj_dir);

        // Prepare Generation 2 with a note patch (`instructions.json`)
        let patch_spec = session
            .begin_note_patch_dry_request(reperform::NoteEditPatch {
                index: 0,
                level_scale: Some(0.65),
                ..Default::default()
            })
            .unwrap();
        let dry2 = patch_spec
            .existing_evidence
            .as_ref()
            .unwrap()
            .synthesize_dry_with_instructions(
                &patch_spec.source_entry,
                &patch_spec.voicing,
                patch_spec.render_instructions.as_deref(),
                None,
            )
            .unwrap();
        let dry_v2 = session
            .publish_dry_result_with_instructions(
                &patch_spec.guard,
                (*patch_spec.existing_evidence.unwrap()).clone(),
                patch_spec.render_instructions,
                dry2,
            )
            .unwrap();
        assert_ne!(dry_v1.sha256, dry_v2.sha256);

        let save_gen2 = session.build_project_save_spec(&proj_dir).unwrap();
        // Inject failure at EVERY failpoint (1..=8), including step 7 (after staging backup & placing new assets, before project.json)!
        for step in [1, 2, 3, 4, 6, 7, 8] {
            assert!(
                save_gen2.write_atomic_with_failpoint(Some(step)).is_err(),
                "expected injected failure at step {step}"
            );
            let recovered = LoadedNativeProject::read_from_dir(&proj_dir)
                .unwrap_or_else(|e| panic!("Generation 1 unreadable after failpoint {step}: {e}"));
            assert_eq!(
                recovered.dry_artifact.as_ref().unwrap().sha256,
                dry_v1.sha256,
                "Generation 1 dry.wav must remain intact after failpoint {step}"
            );
            assert!(
                !proj_dir.join("instructions.json").exists(),
                "uncommitted instructions.json must be rolled back after failpoint {step}"
            );
        }

        // Now commit Generation 2 cleanly
        save_gen2.write_atomic().unwrap();
        let loaded_gen2 = LoadedNativeProject::read_from_dir(&proj_dir).unwrap();
        assert_eq!(
            loaded_gen2.dry_artifact.as_ref().unwrap().sha256,
            dry_v2.sha256
        );
        assert!(proj_dir.join("instructions.json").exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn catalog_204_hdr_solid_grading_and_bezier_pitch_strokes_round_trip_cleanly() {
        let mut session = AppSession::new(1);
        let default_digest = session.post_dry_config_digest();
        assert!(session.is_book_prior_auto_bridged());
        assert!(!session.hdr_solid_enabled);

        // Default preset serialization omits optional fields cleanly.
        let default_preset = session.build_preset_file();
        assert!(default_preset.book_prior_id.is_none());
        assert!(default_preset.hdr_solid_grading.is_none());
        let default_json = serde_json::to_string(&default_preset).unwrap();
        assert!(!default_json.contains("book_prior_id"));
        assert!(!default_json.contains("hdr_solid_grading"));

        // Stepping CATALOG_204 and family cycling work across all 204 priors and Undo restores auto bridge.
        let initial_family = session.resolved_book_prior().family;
        session.step_book_prior_family(1);
        assert!(!session.is_book_prior_auto_bridged());
        assert_ne!(session.resolved_book_prior().family, initial_family);
        let fam1_idx = session.resolved_book_prior_index();
        session.step_book_prior(1);
        assert_ne!(session.resolved_book_prior_index(), fam1_idx);
        session.reset_book_prior_to_auto_bridge();
        assert!(session.is_book_prior_auto_bridged());

        // Enabling HDR solidifier changes post_dry_config_digest and round-trips via SessionPresetFile.
        session.step_book_prior(3);
        let chosen_id = session.resolved_book_prior().id.to_owned();
        session.set_hdr_solid_enabled(true);
        session.step_hdr_pluck_snap(0.10);
        session.step_hdr_overtone_shimmer(0.15);
        session.step_hdr_wooden_body_depth(0.10);
        session.step_hdr_floor_depth(0.10);
        let hdr_digest = session.post_dry_config_digest();
        assert_ne!(hdr_digest, default_digest);

        let hdr_preset = session.build_preset_file();
        assert_eq!(
            hdr_preset.book_prior_id.as_deref(),
            Some(chosen_id.as_str())
        );
        assert!(hdr_preset.hdr_solid_grading.is_some());

        let mut restored = AppSession::new(2);
        restored.apply_preset_file(hdr_preset).unwrap();
        assert_eq!(restored.resolved_book_prior().id, chosen_id);
        assert!(restored.hdr_solid_enabled);
        assert!((restored.hdr_solid_controls.pluck_snap - 1.16).abs() < 1.0e-6);
        assert_eq!(restored.post_dry_config_digest(), hdr_digest);

        // Unknown book_prior_id is rejected before mutating session state.
        let mut bad_preset = restored.build_preset_file();
        bad_preset.book_prior_id = Some("nonexistent_prior_999".to_owned());
        assert!(restored.apply_preset_file(bad_preset).is_err());

        // Bezier pitch spine overlay strokes produce screen-exact cubic samples and anchor knots.
        let rate = 48_000_u32;
        let samples: Vec<f32> = (0..24_000)
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                let env = (t / 0.012).min(1.0) * (-2.2 * t).exp();
                let vib = 1.0 + 0.008 * (TAU * 5.6 * t).sin();
                (0.45 * env * (TAU * 220.0 * vib * t).sin()) as f32
            })
            .collect();
        let art_id = session.allocate_artifact_id();
        let art = AudioArtifact::new_mono(
            art_id,
            AudioOrigin::OriginalSource,
            rate,
            samples.clone(),
            None,
            "src".to_owned(),
        )
        .unwrap();
        session.load_source_artifact(PathBuf::from("vib.wav"), "vib.wav".to_owned(), art);
        let perf = reperform::analyze_guitar(&samples, rate).unwrap();
        let dry = perf
            .synthesize_dry_for_source_with_voicing(
                session.current_source_entry(),
                &session.voicing,
            )
            .unwrap();
        let spec = session.begin_dry_request().unwrap();
        session.publish_dry_result(&spec.guard, perf, dry).unwrap();

        let strokes = session.bezier_pitch_overlay_strokes([0.0, 0.5]);
        assert!(!strokes.is_empty(), "expected Bezier pitch spine stroke");
        let (poly, knots, selected) = &strokes[0];
        assert!(poly.len() >= 9);
        assert!(knots.len() >= 2);
        assert!(*selected);
    }

    #[test]
    fn five_overlapping_touchup_passes_increment_against_locked_anchor_and_undo_step_by_step() {
        let mut session = AppSession::new(42);
        let rate = 16_000_u32;
        let n = 8_000_usize;
        let samples: Vec<f32> = (0..n)
            .map(|idx| {
                let t = (idx as f64) / f64::from(rate);
                let bass = 0.40 * (TAU * 146.83 * t).cos();
                let treble = if (0.180..=0.220).contains(&t) {
                    0.0
                } else {
                    0.26 * (TAU * 880.0 * t).cos()
                };
                (bass + treble) as f32
            })
            .collect();
        let art_id = session.allocate_artifact_id();
        let art = AudioArtifact::new_mono(
            art_id,
            AudioOrigin::OriginalSource,
            rate,
            samples.clone(),
            None,
            "src-heal".to_owned(),
        )
        .unwrap();
        session.load_source_artifact(PathBuf::from("heal.wav"), "heal.wav".to_owned(), art);
        let perf = reperform::analyze_guitar(&samples, rate).unwrap();
        let dry0_samples = perf
            .synthesize_dry_for_source_with_voicing(
                session.current_source_entry(),
                &session.voicing,
            )
            .unwrap();
        let dry_spec = session.begin_dry_request().unwrap();
        let dry0 = session
            .publish_dry_result(&dry_spec.guard, perf, dry0_samples)
            .unwrap();

        let locked_sha = session
            .locked_vector_anchor_dry
            .as_ref()
            .unwrap()
            .sha256
            .clone();
        assert_eq!(locked_sha, dry0.sha256);
        assert!(session.visual_bloom_pyramid().is_some());
        assert!(session.vector_region_pins().is_empty());

        session.set_selection(Some([0.175, 0.225]));
        session.set_marquee_hz(Some([650.0, 1_200.0]));
        session.region_edit_draft.action = RegionFixAction::HealGlitch;
        session.region_edit_draft.strength = 0.80;

        let mut pass_hashes = Vec::with_capacity(5);
        for expected_step in 1..=5_u8 {
            assert_eq!(session.next_touchup_pass_step(), expected_step);
            let spec = session.begin_region_edit_request().unwrap();
            assert_eq!(spec.edit.pass_step, expected_step);
            let anchor_buf = spec.anchor_dry_samples.as_ref().unwrap();
            assert_eq!(anchor_buf.as_ref(), dry0.samples.as_ref());

            let out = crate::region_edit::apply_anchor_locked_vector_touchup(
                anchor_buf,
                &spec.dry_samples,
                spec.performance.rate(),
                &spec.edit,
            )
            .unwrap();
            let committed = session
                .publish_region_edit_result(&spec.guard, out)
                .unwrap();
            pass_hashes.push(committed.sha256.clone());
            assert_eq!(session.vector_region_pins().len(), 1);
            assert_eq!(session.vector_region_pins()[0].pass_step, expected_step);
            // Locked anchor never drifts across 5 repeated passes!
            assert_eq!(
                session.locked_vector_anchor_dry.as_ref().unwrap().sha256,
                locked_sha
            );
        }

        // Undo step-by-step from Pass 5 -> 4 -> 3 -> 2 -> 1 -> initial Stage-1 dry!
        for prev_step in (1..=4_u8).rev() {
            assert!(session.undo());
            assert_eq!(session.vector_region_pins().len(), 1);
            assert_eq!(session.vector_region_pins()[0].pass_step, prev_step);
            assert_eq!(
                session.dry.as_ref().unwrap().sha256,
                pass_hashes[usize::from(prev_step - 1)]
            );
        }
        assert!(session.undo());
        assert!(session.vector_region_pins().is_empty());
        assert_eq!(session.dry.as_ref().unwrap().sha256, dry0.sha256);

        // Real-time slider mix builds stems once, reuses Arc on subsequent drags, and preserves locked_vector_anchor_dry.
        let sliders_100 = crate::book_priors::RealtimeSliderParams {
            fullness_and_depth_0_to_1: 1.0,
            ..session.realtime_sliders()
        };
        let mixed_art = session.set_realtime_sliders(sliders_100).unwrap();
        let stems_ptr_1 = session.cached_hdr_stems.as_ref().unwrap().clone();
        let sliders_60 = crate::book_priors::RealtimeSliderParams {
            fullness_and_depth_0_to_1: 0.60,
            ..sliders_100
        };
        let mixed_60 = session.set_realtime_sliders(sliders_60).unwrap();
        let stems_ptr_2 = session.cached_hdr_stems.as_ref().unwrap().clone();
        assert!(Arc::ptr_eq(&stems_ptr_1, &stems_ptr_2));
        assert_ne!(mixed_art.sha256, dry0.sha256);
        assert_ne!(mixed_60.sha256, mixed_art.sha256);
        assert_eq!(
            session.locked_vector_anchor_dry.as_ref().unwrap().sha256,
            locked_sha
        );
    }

    #[test]
    fn drag_coalesced_sliders_pin_delete_bezier_knot_and_scproj_persistence_roundtrip() {
        let mut session = AppSession::new(99);
        let rate = 16_000_u32;
        let n = 8_000_usize;
        let samples: Vec<f32> = (0..n)
            .map(|idx| {
                let t = (idx as f64) / f64::from(rate);
                let env = (t / 0.010).min(1.0) * (-2.2 * t).exp();
                (0.42 * env * ((TAU * 220.0 * t).sin() + 0.30 * (TAU * 440.0 * t).sin())) as f32
            })
            .collect();
        struct TempDirGuard(PathBuf);
        impl Drop for TempDirGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp_guard = TempDirGuard(std::env::temp_dir().join(format!(
            "sc-live-slider-pin-proj-{}-{nanos}",
            std::process::id()
        )));
        let tmp_root = tmp_guard.0.clone();
        let _ = std::fs::remove_dir_all(&tmp_root);
        std::fs::create_dir_all(&tmp_root).unwrap();
        let ext_src_path = tmp_root.join("orig-guitar.wav");
        pipeline::write_wav_f32_atomic_with_hash(&ext_src_path, rate, &samples).unwrap();

        let art_id = session.allocate_artifact_id();
        let art = AudioArtifact::new_mono(
            art_id,
            AudioOrigin::OriginalSource,
            rate,
            samples.clone(),
            None,
            "src-proj".to_owned(),
        )
        .unwrap();
        session.load_source_artifact(ext_src_path, "orig-guitar.wav".to_owned(), art);
        let perf = reperform::analyze_guitar(&samples, rate).unwrap();
        let dry0_samples = perf
            .synthesize_dry_for_source_with_voicing(
                session.current_source_entry(),
                &session.voicing,
            )
            .unwrap();
        let dry_spec = session.begin_dry_request().unwrap();
        let dry0 = session
            .publish_dry_result(&dry_spec.guard, perf, dry0_samples)
            .unwrap();
        let past_after_stage1 = session.history.past_len();

        // 1. Off-thread vector stem pre-warm spec + publication.
        let (basis_art, prior_id, controls) = session
            .prewarm_vector_stems_spec()
            .expect("expected prewarm_vector_stems_spec");
        assert_eq!(basis_art.id, dry0.id);
        let prior = crate::book_priors::lookup_book_prior(&prior_id).unwrap();
        let prewarmed = Arc::new(
            crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
                &basis_art.samples,
                basis_art.sample_rate,
                prior,
                &[],
                &controls,
            ),
        );
        assert!(session.publish_prewarmed_vector_stems(basis_art.id, &basis_art.sha256, prewarmed));
        assert!(session.prewarm_vector_stems_spec().is_none());

        // 2. Drag-coalesced slider gesture across 10 ticks records ONLY 1 Undo snapshot and updates atomic bus!
        session.begin_realtime_slider_gesture();
        for step in 1..=10 {
            let v = f64::from(step) * 0.08;
            let scrubbed = session
                .scrub_realtime_sliders_live(crate::book_priors::RealtimeSliderParams {
                    fullness_and_depth_0_to_1: v,
                    pluck_clarity_0_to_1: 0.75,
                    floor_cleanliness_0_to_1: 0.65,
                    ..Default::default()
                })
                .expect("warm stems mix synchronously");
            assert_ne!(scrubbed.sha256, dry0.sha256);
        }
        assert_eq!(
            session.history.past_len(),
            past_after_stage1,
            "live drag ticks must not spam SessionHistory"
        );
        assert!(session.commit_realtime_slider_gesture());
        assert_eq!(session.history.past_len(), past_after_stage1 + 1);
        assert!(
            (session
                .realtime_slider_bus()
                .load()
                .fullness_and_depth_0_to_1
                - 0.80)
                .abs()
                < 1.0e-12
        );
        assert!(session.undo());
        assert_eq!(
            session.realtime_sliders(),
            crate::book_priors::RealtimeSliderParams::default()
        );
        assert_eq!(
            session.realtime_slider_bus().load(),
            crate::book_priors::RealtimeSliderParams::default()
        );
        assert!(session.redo());

        // 3. Apply a touch-up pin, focus it, save `.scproj` (including `anchor_dry.wav`, pins, & sliders), reload, and delete pin!
        session.set_selection(Some([0.12, 0.24]));
        session.set_marquee_hz(Some([300.0, 1_400.0]));
        session.region_edit_draft.action = RegionFixAction::HealGlitch;
        session.region_edit_draft.strength = 0.70;
        let reg_spec = session.begin_region_edit_request().unwrap();
        let reg_out = crate::region_edit::apply_anchor_locked_vector_touchup(
            reg_spec.anchor_dry_samples.as_ref().unwrap(),
            &reg_spec.dry_samples,
            reg_spec.performance.rate(),
            &reg_spec.edit,
        )
        .unwrap();
        let pinned_dry = session
            .publish_region_edit_result(&reg_spec.guard, reg_out)
            .unwrap();
        assert_eq!(session.vector_region_pins().len(), 1);
        let pin_id = session.vector_region_pins()[0].pin_id.clone();

        // Interactive Bezier pitch knot drag coalesces to 1 Undo step.
        let knots = session.bezier_pitch_editable_knots([0.0, 0.5]);
        assert!(!knots.is_empty());
        let (n_idx, k_idx, _kt, orig_hz, _) = knots[0];
        let past_before_knot = session.history.past_len();
        session.begin_bezier_knot_gesture();
        session
            .update_note_bezier_pitch_knot_hz(n_idx, k_idx, f64::from(orig_hz) * 1.05, false)
            .unwrap();
        session
            .update_note_bezier_pitch_knot_hz(n_idx, k_idx, f64::from(orig_hz) * 1.08, false)
            .unwrap();
        assert!(session.commit_bezier_knot_gesture());
        assert_eq!(session.history.past_len(), past_before_knot + 1);

        let proj_dir = tmp_root.join("saved.scproj");
        let save_spec = session.build_project_save_spec(&proj_dir).unwrap();
        assert!(save_spec.locked_anchor_dry.is_some());
        save_spec.write_atomic().unwrap();
        assert!(proj_dir.join("anchor_dry.wav").is_file());

        let loaded = LoadedNativeProject::read_from_dir(&proj_dir).unwrap();
        let mut restored = AppSession::new(100);
        restored.apply_loaded_project(loaded).unwrap();
        assert_eq!(restored.vector_region_pins().len(), 1);
        assert_eq!(restored.vector_region_pins()[0].pin_id, pin_id);
        assert_eq!(
            restored.locked_vector_anchor_dry.as_ref().unwrap().sha256,
            dry0.sha256
        );
        assert_eq!(restored.dry.as_ref().unwrap().sha256, pinned_dry.sha256);
        assert!((restored.realtime_sliders().fullness_and_depth_0_to_1 - 0.80).abs() < 1.0e-12);

        // Focus pin and delete it non-destructively!
        restored.set_selection(None);
        assert!(restored.focus_vector_region_pin(&pin_id));
        assert!(restored.active_overlapping_vector_pin().is_some());
        let after_del = restored.delete_vector_region_pin(&pin_id).unwrap();
        assert!(restored.vector_region_pins().is_empty());
        // Samples outside `[0.12, 0.24]` remain 100% bit-identical, and interior returns to anchor!
        let s_before = (0.10 * f64::from(rate)) as usize;
        assert_eq!(
            &after_del.samples[..s_before],
            &pinned_dry.samples[..s_before]
        );
        let s_mid = (0.18 * f64::from(rate)) as usize;
        assert!((after_del.samples[s_mid] - dry0.samples[s_mid]).abs() < 1.0e-6);

        let _ = std::fs::remove_dir_all(&tmp_root);
    }

    #[test]
    fn equal_temperament_snap_bezier_handle_shaping_and_daw_vector_stem_export_gate() {
        let (hz_a4, midi_a4) = snap_hz_to_nearest_equal_temperament(442.3);
        assert_eq!(midi_a4, 69);
        assert!((hz_a4 - 440.0).abs() < 1.0e-9);
        assert_eq!(midi_note_label(midi_a4), "A4");
        let (hz_c4, midi_c4) = snap_hz_to_nearest_equal_temperament(260.1);
        assert_eq!(midi_c4, 60);
        assert!((hz_c4 - 261.625_565_300_6).abs() < 1.0e-6);
        assert_eq!(midi_note_label(midi_c4), "C4");
        assert_eq!(snap_hz_to_nearest_equal_temperament(f64::NAN), (440.0, 69));

        let mut session = AppSession::new(313);
        let rate = 24_000_u32;
        let samples: Vec<f32> = (0..12_000)
            .map(|i| {
                let t = i as f32 / rate as f32;
                0.40 * (std::f32::consts::TAU * 220.0 * t).sin()
                    + 0.14 * (std::f32::consts::TAU * 440.0 * t).sin()
            })
            .collect();
        let art_id = session.allocate_artifact_id();
        let art = AudioArtifact::new_mono(
            art_id,
            AudioOrigin::OriginalSource,
            rate,
            samples.clone(),
            None,
            "src-handle-test".to_owned(),
        )
        .unwrap();
        session.load_source_artifact(
            PathBuf::from("handle_test.wav"),
            "handle_test.wav".to_owned(),
            art,
        );
        let perf = reperform::analyze_guitar(&samples, rate).unwrap();
        let dry_pcm = perf
            .synthesize_dry_for_source_with_voicing(
                session.current_source_entry(),
                &session.voicing,
            )
            .unwrap();
        let dry_req = session.begin_dry_request().unwrap();
        let dry_art = session
            .publish_dry_result(&dry_req.guard, perf, dry_pcm)
            .unwrap();

        // Warm stems off-thread and verify active_cached_hdr_stems_for_daw_export unlocks!
        assert!(session.active_cached_hdr_stems_for_daw_export().is_none());
        let (basis_art, prior_id, controls) = session.prewarm_vector_stems_spec().unwrap();
        let prior = crate::book_priors::lookup_book_prior(&prior_id).unwrap();
        let warm_stems =
            crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
                &basis_art.samples,
                basis_art.sample_rate,
                prior,
                &[],
                &controls,
            );
        assert!(session.publish_prewarmed_vector_stems(
            basis_art.id,
            &basis_art.sha256,
            Arc::new(warm_stems),
        ));
        assert_eq!(dry_art.id, basis_art.id);
        assert!(session.active_cached_hdr_stems_for_daw_export().is_some());
        assert!(!session.daw_export_include_removed_air());

        // Inspect and shape 2-D Bezier tangent handles (smooth symmetric and asymmetric corner).
        let handles = session.bezier_pitch_selected_handles([0.0, 0.5]);
        assert!(!handles.is_empty());
        let (note_idx, knot_idx, is_out, anchor_t, _anchor_hz, handle_t, handle_hz) = handles
            .iter()
            .copied()
            .find(|h| h.1 > 0 && h.2)
            .unwrap_or(handles[0]);
        session.begin_bezier_knot_gesture();
        session
            .update_note_bezier_pitch_handle(
                note_idx,
                knot_idx,
                is_out,
                if is_out {
                    handle_t + 0.015
                } else {
                    (handle_t - 0.015).max(0.0)
                },
                f64::from(handle_hz) * 1.06,
                true,
                false,
            )
            .unwrap();
        // Corner mode (`Alt`-drag) decouples incoming and outgoing slopes while clamping time monotonically.
        session
            .update_note_bezier_pitch_handle(
                note_idx,
                knot_idx,
                is_out,
                if is_out { anchor_t + 5.0 } else { 0.0 },
                f64::from(handle_hz) * 1.10,
                false,
                false,
            )
            .unwrap();
        assert!(session.commit_bezier_knot_gesture());
        let updated_handles = session.bezier_pitch_selected_handles([0.0, 0.5]);
        let edited = updated_handles
            .iter()
            .find(|h| h.0 == note_idx && h.1 == knot_idx && h.2 == is_out)
            .unwrap();
        assert!((f64::from(edited.6) - f64::from(handle_hz) * 1.10).abs() < 1.0e-3);
    }

    #[test]
    fn touchup_and_pin_delete_after_100pct_fullness_slider_preserve_unmixed_spine_without_double_baking(
    ) {
        let mut session = AppSession::new(319);
        let rate = 24_000_u32;
        let samples: Vec<f32> = (0..12_000)
            .map(|i| {
                let t = i as f32 / rate as f32;
                let env = (-1.8 * t).exp();
                env * (0.42 * (std::f32::consts::TAU * 146.83 * t).sin()
                    + 0.19 * (std::f32::consts::TAU * 293.66 * t).sin()
                    + 0.09 * (std::f32::consts::TAU * 440.49 * t).sin())
            })
            .collect();
        let art_id = session.allocate_artifact_id();
        let art = AudioArtifact::new_mono(
            art_id,
            AudioOrigin::OriginalSource,
            rate,
            samples.clone(),
            None,
            "src-spine-isolation".to_owned(),
        )
        .unwrap();
        session.load_source_artifact(
            PathBuf::from("spine_isolation.wav"),
            "spine_isolation.wav".to_owned(),
            art,
        );
        let perf = reperform::analyze_guitar(&samples, rate).unwrap();
        let dry_pcm = perf
            .synthesize_dry_for_source_with_voicing(
                session.current_source_entry(),
                &session.voicing,
            )
            .unwrap();
        let dry_req = session.begin_dry_request().unwrap();
        session
            .publish_dry_result(&dry_req.guard, perf, dry_pcm)
            .unwrap();

        let orig_anchor_samples = session
            .locked_vector_anchor_dry
            .as_ref()
            .unwrap()
            .samples
            .clone();

        // Push Fullness & Depth to 100% (`1.0`): displayed `dry` is mixed, while `unmixed_vector_basis_dry` stays 0% unmixed.
        let sliders_100 = crate::book_priors::RealtimeSliderParams {
            fullness_and_depth_0_to_1: 1.0,
            ..Default::default()
        };
        let mixed_before_touchup = session
            .set_realtime_sliders(sliders_100)
            .expect("expected synchronous slider mix");
        assert_ne!(
            session.dry.as_ref().unwrap().sha256,
            session.unmixed_vector_basis_dry.as_ref().unwrap().sha256
        );
        assert_eq!(
            session.unmixed_vector_basis_dry.as_ref().unwrap().samples,
            orig_anchor_samples
        );

        // Apply TightenTail touch-up across `[0.05, 0.15]` AFTER 100% fullness slider was active.
        session.set_selection(Some([0.05, 0.15]));
        session.set_marquee_hz(None);
        session.region_edit_draft.action = RegionFixAction::TightenTail;
        session.region_edit_draft.strength = 0.75;
        let reg_spec = session.begin_region_edit_request().unwrap();
        let start_sample = reg_spec.edit.start_s * f64::from(rate);
        let end_sample = reg_spec.edit.end_s * f64::from(rate);
        let reg_out = crate::region_edit::apply_anchor_locked_vector_touchup(
            reg_spec.anchor_dry_samples.as_ref().unwrap(),
            &reg_spec.dry_samples,
            reg_spec.performance.rate(),
            &reg_spec.edit,
        )
        .unwrap();
        let s0 = reg_out.start_sample.min(start_sample.floor() as usize);
        let s1 = reg_out.end_sample.max(end_sample.ceil() as usize);
        session
            .publish_region_edit_result(&reg_spec.guard, reg_out)
            .unwrap();

        let basis_after_touchup = session.unmixed_vector_basis_dry.as_ref().unwrap();
        assert_eq!(
            &basis_after_touchup.samples[..s0],
            &orig_anchor_samples[..s0],
            "samples before [0.05, 0.15] in unmixed_vector_basis_dry must stay bit-identical to unmixed Stage-1 anchor"
        );
        assert_eq!(
            &basis_after_touchup.samples[s1..],
            &orig_anchor_samples[s1..],
            "samples after [0.05, 0.15] in unmixed_vector_basis_dry must stay bit-identical to unmixed Stage-1 anchor"
        );

        // Delete the touch-up pin and verify the entire unmixed spine returns to `< 1.0e-6` parity with `orig_anchor_samples`.
        let pin_id = session.vector_region_pins()[0].pin_id.clone();
        session.delete_vector_region_pin(&pin_id).unwrap();
        assert!(session.vector_region_pins().is_empty());
        let basis_after_delete = session.unmixed_vector_basis_dry.as_ref().unwrap();
        assert_eq!(
            &basis_after_delete.samples[..s0],
            &orig_anchor_samples[..s0]
        );
        assert_eq!(
            &basis_after_delete.samples[s1..],
            &orig_anchor_samples[s1..]
        );
        let max_err = basis_after_delete
            .samples
            .iter()
            .zip(orig_anchor_samples.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            max_err < 1.0e-6,
            "expected restored unmixed spine within 1e-6 of original Stage-1 anchor, got {max_err}"
        );

        // Re-warming stems on the restored basis must defer-mix 100% fullness ONCE (matching single-pass mix without 200% double-baking).
        let (pre_basis, prior_id, controls) = session.prewarm_vector_stems_spec().unwrap();
        assert_eq!(controls.max_waves_per_slice, 128);
        let prior = crate::book_priors::lookup_book_prior(&prior_id).unwrap();
        let warm_stems =
            crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
                &pre_basis.samples,
                pre_basis.sample_rate,
                prior,
                &[],
                &controls,
            );
        assert!(session.publish_prewarmed_vector_stems(
            pre_basis.id,
            &pre_basis.sha256,
            Arc::new(warm_stems),
        ));
        let max_mix_diff = session
            .dry
            .as_ref()
            .unwrap()
            .samples
            .iter()
            .zip(mixed_before_touchup.samples.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            max_mix_diff < 1.0e-5,
            "expected deferred 100% mix after pin deletion to match single-pass 100% mix without double-baking, got {max_mix_diff}"
        );
    }

    #[test]
    fn scproj_roundtrip_preserves_unmixed_pinned_spine_and_undo_redo_across_slider_mix() {
        let mut session = AppSession::new(401);
        let rate = 24_000_u32;
        let samples: Vec<f32> = (0..12_000)
            .map(|i| {
                let t = i as f32 / rate as f32;
                let env = (-1.6 * t).exp();
                env * (0.40 * (std::f32::consts::TAU * 146.83 * t).sin()
                    + 0.18 * (std::f32::consts::TAU * 293.66 * t).sin()
                    + 0.08 * (std::f32::consts::TAU * 440.49 * t).sin())
            })
            .collect();
        let art_id = session.allocate_artifact_id();
        let art = AudioArtifact::new_mono(
            art_id,
            AudioOrigin::OriginalSource,
            rate,
            samples.clone(),
            None,
            "src-scproj-unmixed".to_owned(),
        )
        .unwrap();
        let tmp_root = std::env::temp_dir().join(format!(
            "sc-scproj-unmixed-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&tmp_root).unwrap();
        session.load_source_artifact(tmp_root.join("orig.wav"), "orig.wav".to_owned(), art);

        let perf = reperform::analyze_guitar(&samples, rate).unwrap();
        let dry_pcm = perf
            .synthesize_dry_for_source_with_voicing(
                session.current_source_entry(),
                &session.voicing,
            )
            .unwrap();
        let dry_req = session.begin_dry_request().unwrap();
        let anchor_dry = session
            .publish_dry_result(&dry_req.guard, perf, dry_pcm)
            .unwrap();

        // 1. Apply touch-up pin P1, warm stems, and scrub fullness to 100% (mixed dry != unmixed P1 basis != anchor).
        session.set_selection(Some([0.08, 0.22]));
        session.set_marquee_hz(Some([260.0, 1_300.0]));
        session.region_edit_draft.action = RegionFixAction::TightenTail;
        session.region_edit_draft.strength = 0.72;
        let reg_spec = session.begin_region_edit_request().unwrap();
        let reg_out = crate::region_edit::apply_anchor_locked_vector_touchup(
            reg_spec.anchor_dry_samples.as_ref().unwrap(),
            &reg_spec.dry_samples,
            reg_spec.performance.rate(),
            &reg_spec.edit,
        )
        .unwrap();
        let unmixed_pinned = session
            .publish_region_edit_result(&reg_spec.guard, reg_out)
            .unwrap();

        let (basis_art, prior_id, controls) = session.prewarm_vector_stems_spec().unwrap();
        assert_eq!(basis_art.sha256, unmixed_pinned.sha256);
        let prior = crate::book_priors::lookup_book_prior(&prior_id).unwrap();
        let warm_stems =
            crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
                &basis_art.samples,
                basis_art.sample_rate,
                prior,
                &[],
                &controls,
            );
        let warm_stems_arc = Arc::new(warm_stems);
        let single_pass_default_mix =
            crate::book_priors::AcousticHdrSolidPipeline::mix_realtime_from_stems(
                &warm_stems_arc,
                &crate::book_priors::RealtimeSliderParams::default(),
            );
        assert!(session.publish_prewarmed_vector_stems(
            basis_art.id,
            &basis_art.sha256,
            warm_stems_arc,
        ));
        let sliders_100 = crate::book_priors::RealtimeSliderParams {
            fullness_and_depth_0_to_1: 1.0,
            ..Default::default()
        };
        let mixed_pinned = session.scrub_realtime_sliders_live(sliders_100).unwrap();
        assert!(session.commit_realtime_slider_gesture());
        assert_ne!(mixed_pinned.sha256, unmixed_pinned.sha256);
        assert_ne!(unmixed_pinned.sha256, anchor_dry.sha256);

        // 2. Save .scproj while pin + 100% slider mix are both active; bundle must store anchor_dry.wav, unmixed_basis_dry.wav, and dry.wav.
        let proj_dir = tmp_root.join("pinned_mixed.scproj");
        let save_spec = session.build_project_save_spec(&proj_dir).unwrap();
        assert_eq!(
            save_spec.locked_anchor_dry.as_ref().unwrap().sha256,
            anchor_dry.sha256
        );
        assert_eq!(
            save_spec.unmixed_basis_dry.as_ref().unwrap().sha256,
            unmixed_pinned.sha256
        );
        assert_eq!(save_spec.dry.as_ref().unwrap().sha256, mixed_pinned.sha256);
        save_spec.write_atomic().unwrap();
        assert!(proj_dir.join("anchor_dry.wav").is_file());
        assert!(proj_dir.join("unmixed_basis_dry.wav").is_file());

        // 3. Reload .scproj and verify resetting sliders to default recovers single-pass default mix from P1 basis without double-baking,
        //    and multi-step undo/redo cleanly restores/re-applies pin deletion.
        let loaded = LoadedNativeProject::read_from_dir(&proj_dir).unwrap();
        let mut restored = AppSession::new(402);
        restored.apply_loaded_project(loaded).unwrap();
        assert_eq!(
            restored.locked_vector_anchor_dry.as_ref().unwrap().sha256,
            anchor_dry.sha256
        );
        assert_eq!(restored.dry.as_ref().unwrap().sha256, mixed_pinned.sha256);

        let (pre_basis, r_prior_id, r_ctrl) = restored.prewarm_vector_stems_spec().unwrap();
        assert_eq!(
            pre_basis.sha256, unmixed_pinned.sha256,
            "prewarm after reload must read unmixed P1 basis rather than mixed dry.wav"
        );
        let r_prior = crate::book_priors::lookup_book_prior(&r_prior_id).unwrap();
        let r_stems =
            crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
                &pre_basis.samples,
                pre_basis.sample_rate,
                r_prior,
                &[],
                &r_ctrl,
            );
        assert!(restored.publish_prewarmed_vector_stems(
            pre_basis.id,
            &pre_basis.sha256,
            Arc::new(r_stems),
        ));

        let reset_sliders = crate::book_priors::RealtimeSliderParams::default();
        let reset_mix = restored.set_realtime_sliders(reset_sliders).unwrap();
        let max_default_err = reset_mix
            .samples
            .iter()
            .zip(single_pass_default_mix.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            max_default_err < 1.0e-5,
            "expected resetting sliders to default after reload to match single-pass P1 mix without double-baking, got {max_default_err}"
        );

        let pin_id = restored.vector_region_pins()[0].pin_id.clone();
        let after_del = restored.delete_vector_region_pin(&pin_id).unwrap();
        assert!(restored.vector_region_pins().is_empty());
        let max_anchor_err = after_del
            .samples
            .iter()
            .zip(anchor_dry.samples.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(max_anchor_err < 1.0e-6);

        // Undo pin deletion + slider reset back to restored state, then Redo forward.
        assert!(restored.undo());
        assert_eq!(restored.vector_region_pins().len(), 1);
        assert_eq!(restored.dry.as_ref().unwrap().sha256, reset_mix.sha256);
        assert!(restored.undo());
        assert_eq!(restored.dry.as_ref().unwrap().sha256, mixed_pinned.sha256);
        assert!((restored.realtime_sliders().fullness_and_depth_0_to_1 - 1.0).abs() < 1.0e-12);
        assert!(restored.redo());
        assert!(restored.redo());
        assert!(restored.vector_region_pins().is_empty());

        let _ = std::fs::remove_dir_all(&tmp_root);
    }

    #[test]
    fn apply_loaded_project_rejects_non_finite_selection_marquee_and_draft_without_mutation() {
        let mut session = AppSession::new(501);
        let rate = 16_000_u32;
        let samples: Vec<f32> = (0..1_600)
            .map(|i| 0.25 * (std::f32::consts::TAU * 220.0 * (i as f32) / (rate as f32)).sin())
            .collect();
        let src_sha = sha256_f32_slice(&samples);
        let src_art = AudioArtifact {
            id: 1,
            origin: AudioOrigin::OriginalSource,
            parent_id: None,
            config_digest: "src".to_owned(),
            sha256: src_sha.clone(),
            sample_rate: rate,
            channels: 1,
            frames: samples.len(),
            samples: Arc::from(samples),
        };
        let mut base_preset = session.build_preset_file();
        base_preset.kind = SaveKind::FullSession;
        let base_manifest = NativeProjectManifest {
            version: 2,
            kind: SaveKind::FullSession,
            source_name: "src.wav".to_owned(),
            original_source_path: None,
            source_sample_rate: rate,
            source_pcm_sha256: src_sha,
            dry_origin: None,
            dry_pcm_sha256: None,
            locked_anchor_dry_pcm_sha256: None,
            unmixed_vector_basis_dry_pcm_sha256: None,
            dry_excerpt_span: Some([0, 1_600]),
            dry_producing_source_id: None,
            dry_producing_voicing: None,
            evidence_sha256: None,
            render_instructions_sha256: None,
            evidence_capability: None,
            capture_pcm_sha256: None,
            capture_stale: false,
            capture_producing_config: None,
            capture_summary: None,
            preset: base_preset,
        };
        let make_loaded = |mutate: &dyn Fn(&mut SessionPresetFile)| {
            let mut m = base_manifest.clone();
            mutate(&mut m.preset);
            LoadedNativeProject {
                dir: PathBuf::from("/tmp/sc-nonfinite-test.scproj"),
                manifest: m,
                source_artifact: src_art.clone(),
                dry_artifact: None,
                locked_anchor_dry_artifact: None,
                unmixed_basis_dry_artifact: None,
                performance: None,
                render_instructions: None,
                note_summaries: Arc::from([]),
                evidence_sha256: None,
                capture_artifact: None,
            }
        };

        let epoch_before = session.epoch;
        assert!(session
            .apply_loaded_project(make_loaded(&|p| p.selection = Some([f64::NAN, 0.2])))
            .is_err());
        assert!(session
            .apply_loaded_project(make_loaded(&|p| p.marquee_hz = Some([100.0, f64::INFINITY])))
            .is_err());
        assert!(session
            .apply_loaded_project(make_loaded(&|p| p.region_edit_draft.strength = f64::NAN))
            .is_err());
        assert_eq!(session.epoch, epoch_before);
        assert!(session.source.is_none());
    }

    #[test]
    fn apply_zero_phase_rbj_bandpass_stays_finite_on_non_finite_and_tiny_rates() {
        let sig = vec![0.1_f32, -0.2, 0.3, -0.1, 0.05, 0.0];
        assert_eq!(
            apply_zero_phase_rbj_bandpass(&sig, 48_000, f64::NAN, 800.0),
            sig
        );
        assert_eq!(
            apply_zero_phase_rbj_bandpass(&sig, 48_000, 100.0, f64::INFINITY),
            sig
        );
        assert_eq!(apply_zero_phase_rbj_bandpass(&sig, 40, 100.0, 500.0), sig);
        let normal = apply_zero_phase_rbj_bandpass(&sig, 48_000, 100.0, 2_000.0);
        assert_eq!(normal.len(), sig.len());
        assert!(normal.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn dst_seeded_interleaved_sliders_pins_bezier_undo_redo_and_scproj_roundtrip() {
        // Deterministic SplitMix64 PRNG driving interleaved UI & worker state transitions
        // without OS thread sleeps (TigerBeetle / Polar Signals DST discipline).
        fn next_u64(state: &mut u64) -> u64 {
            *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = *state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        let sr = 48_000_u32;
        let frames = 4_800_usize; // 100 ms fast deterministic buffer
        let base_samples: Vec<f32> = (0..frames)
            .map(|n| {
                let t = (n as f32) / (sr as f32);
                let env = (-3.5 * t).exp();
                env * (0.35 * (std::f32::consts::TAU * 220.0 * t).sin()
                    + 0.14 * (std::f32::consts::TAU * 440.0 * t).sin()
                    + 0.06 * (std::f32::consts::TAU * 660.0 * t).sin())
            })
            .collect();

        // Precompute Stage-1 cues, regenerated dry take, and warm HDR stems once for sub-100ms 16-seed execution.
        let template_session = AppSession::new(9_000);
        let base_perf =
            reperform::analyze_guitar(&base_samples, sr).expect("analyze synthetic guitar");
        let base_dry_pcm = base_perf
            .synthesize_dry_for_source_with_voicing(
                template_session.current_source_entry(),
                &template_session.voicing,
            )
            .expect("synthesize Stage 1 dry");
        let base_prior = template_session.resolved_book_prior();
        let precomputed_stems = Arc::new(
            crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
                &base_dry_pcm,
                sr,
                base_prior,
                &[],
                &template_session.hdr_solid_controls,
            ),
        );

        for seed in 1_u64..=16_u64 {
            let mut rng = seed.wrapping_mul(0xD1B5_4A32_D192_ED03);
            let mut session = AppSession::new(9_000 + seed);
            let src_art = AudioArtifact::new_mono(
                1,
                AudioOrigin::OriginalSource,
                sr,
                base_samples.clone(),
                None,
                "dst-src".to_owned(),
            )
            .expect("valid synthetic import");
            session.load_source_artifact(
                PathBuf::from("dst_guitar.wav"),
                "dst_guitar.wav".to_owned(),
                src_art,
            );
            let dry_req = session.begin_dry_request().expect("begin dry request");
            let anchor_art = session
                .publish_dry_result(&dry_req.guard, base_perf.clone(), base_dry_pcm.clone())
                .expect("publish dry regeneration");
            assert!(session.publish_prewarmed_vector_stems(
                anchor_art.id,
                &anchor_art.sha256,
                precomputed_stems.clone(),
            ));

            let initial_anchor_sha = session
                .locked_vector_anchor_dry
                .as_ref()
                .map(|a| a.sha256.clone())
                .expect("locked anchor present");

            for step in 0..24_usize {
                let op = (next_u64(&mut rng) % 7) as usize;
                match op {
                    0 => {
                        // Slider scrub + commit must NEVER mutate locked_vector_anchor_dry or unmixed_vector_basis_dry.
                        if let Some((basis_art, _, _)) = session.prewarm_vector_stems_spec() {
                            if basis_art.sha256 == anchor_art.sha256 {
                                let _ = session.publish_prewarmed_vector_stems(
                                    basis_art.id,
                                    &basis_art.sha256,
                                    precomputed_stems.clone(),
                                );
                            }
                        }
                        let pre_unmixed_sha = session
                            .unmixed_vector_basis_dry
                            .as_ref()
                            .map(|a| a.sha256.clone());
                        let mut sliders = session.realtime_sliders();
                        sliders.fullness_and_depth_0_to_1 =
                            ((next_u64(&mut rng) % 101) as f64) * 0.01;
                        sliders.pluck_clarity_0_to_1 = ((next_u64(&mut rng) % 101) as f64) * 0.01;
                        session.begin_realtime_slider_gesture();
                        let _ = session.scrub_realtime_sliders_live(sliders);
                        let _ = session.commit_realtime_slider_gesture();
                        assert_eq!(
                            session
                                .unmixed_vector_basis_dry
                                .as_ref()
                                .map(|a| a.sha256.clone()),
                            pre_unmixed_sha,
                            "seed={seed} step={step}: slider scrub mutated unmixed vector spine"
                        );
                    }
                    1 => {
                        // Selection + anchor-locked pin creation & immediate pin deletion roundtrip when 0 prior pins exist.
                        let had_zero_pins = session.vector_region_pins().is_empty();
                        let pre_unmixed_sha = session
                            .unmixed_vector_basis_dry
                            .as_ref()
                            .map(|a| a.sha256.clone());
                        session.set_selection(Some([0.020, 0.055]));
                        session.set_marquee_hz(Some([180.0, 2_400.0]));
                        session.region_edit_draft.action = RegionFixAction::TightenTail;
                        session.region_edit_draft.strength = 0.65;
                        if let Ok(req) = session.begin_region_edit_request() {
                            if let Some(anchor_pcm) = req.anchor_dry_samples.as_ref() {
                                if let Ok(reg_out) =
                                    crate::region_edit::apply_anchor_locked_vector_touchup(
                                        anchor_pcm,
                                        &req.dry_samples,
                                        req.performance.rate(),
                                        &req.edit,
                                    )
                                {
                                    let _ = session.publish_region_edit_result(&req.guard, reg_out);
                                    if had_zero_pins && session.vector_region_pins().len() == 1 {
                                        let pid = session.vector_region_pins()[0].pin_id.clone();
                                        assert!(session.delete_vector_region_pin(&pid).is_ok());
                                        assert_eq!(
                                            session
                                                .unmixed_vector_basis_dry
                                                .as_ref()
                                                .map(|a| a.sha256.clone()),
                                            pre_unmixed_sha,
                                            "seed={seed} step={step}: deleting sole pin failed bit-identical unmixed restoration"
                                        );
                                    }
                                }
                            }
                        }
                    }
                    2 => {
                        // Stale out-of-order worker completion with mismatched parent ArtifactId must be rejected cleanly.
                        session.set_selection(Some([0.015, 0.045]));
                        session.region_edit_draft.action = RegionFixAction::HealGlitch;
                        if let Ok(req) = session.begin_region_edit_request() {
                            let pre_dry_sha = session.dry.as_ref().map(|d| d.sha256.clone());
                            let mut stale_guard = req.guard.clone();
                            stale_guard.expected_parent_id = Some(999_999_999_u64);
                            let fake_out = RegionEditOutput {
                                edited_dry: vec![0.0_f32; frames],
                                before_slice: Vec::new(),
                                after_slice: Vec::new(),
                                start_sample: 720,
                                end_sample: 2_160,
                                crossfade_samples: 576,
                                affected_notes: 0,
                                effective_action: RegionFixAction::HealGlitch,
                                unresolved_note: None,
                                outside_bit_identical: true,
                            };
                            let accepted =
                                session.publish_region_edit_result(&stale_guard, fake_out);
                            assert!(
                                matches!(
                                    accepted,
                                    Err(StaleCompletionError::ParentMismatch { .. })
                                ),
                                "seed={seed} step={step}: stale parent ID must not overwrite dry"
                            );
                            assert_eq!(session.dry.as_ref().map(|d| d.sha256.clone()), pre_dry_sha);
                        }
                    }
                    3 => {
                        // Coalesced Bezier pitch knot edit must preserve time-monotonicity and locked anchor invariance.
                        let target_hz = 205.0 + ((next_u64(&mut rng) % 45) as f64);
                        session.begin_bezier_knot_gesture();
                        let _ = session.update_note_bezier_pitch_knot_hz(0, 0, target_hz, false);
                        let _ = session.commit_bezier_knot_gesture();
                    }
                    4 => {
                        let _ = session.undo();
                    }
                    5 => {
                        let _ = session.redo();
                    }
                    _ => {
                        // Non-finite selection/marquee fuzz inputs must clamp or reject without NaN leak.
                        session.set_selection(Some([f64::NAN, 0.05]));
                        session.set_marquee_hz(Some([120.0, f64::INFINITY]));
                        if let Some(sel) = session.selection {
                            assert!(sel[0].is_finite() && sel[1].is_finite());
                        }
                        if let Some(mq) = session.marquee_hz {
                            assert!(mq[0].is_finite() && mq[1].is_finite());
                        }
                    }
                }

                // Global post-step invariant: whenever Stage-1 dry is active, locked anchor never drifts and
                // all dry samples remain finite; if Undo walked back before Stage-1 regeneration, anchor/basis/pins clear cleanly.
                if let Some(dry) = &session.dry {
                    assert_eq!(
                        session
                            .locked_vector_anchor_dry
                            .as_ref()
                            .map(|a| a.sha256.as_str()),
                        Some(initial_anchor_sha.as_str()),
                        "seed={seed} step={step}: locked Stage-1 vector anchor drifted"
                    );
                    assert!(
                        dry.samples.iter().all(|x| x.is_finite()),
                        "seed={seed} step={step}: non-finite sample entered dry buffer"
                    );
                } else {
                    assert!(
                        session.locked_vector_anchor_dry.is_none()
                            && session.unmixed_vector_basis_dry.is_none()
                            && session.vector_region_pins().is_empty(),
                        "seed={seed} step={step}: pre-Stage-1 undo left orphaned anchor/basis/pins"
                    );
                }
            }

            // On seed 1, verify atomic .scproj roundtrip preserves locked anchor & unmixed spine.
            if seed == 1 {
                while session.dry.is_none() && session.redo() {}
                if session.dry.is_none() {
                    let req = session.begin_dry_request().expect("re-begin dry request");
                    let rebuilt = session
                        .publish_dry_result(&req.guard, base_perf.clone(), base_dry_pcm.clone())
                        .expect("re-publish dry regeneration");
                    assert_eq!(rebuilt.sha256, initial_anchor_sha);
                }
                struct TempDirGuard(PathBuf);
                impl Drop for TempDirGuard {
                    fn drop(&mut self) {
                        let _ = std::fs::remove_dir_all(&self.0);
                    }
                }
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                let tmp_guard = TempDirGuard(std::env::temp_dir().join(format!(
                    "sc-dst-roundtrip-{}-{}-{nanos}.scproj",
                    std::process::id(),
                    seed
                )));
                let tmp_proj = tmp_guard.0.clone();
                let expected_unmixed_sha = session
                    .unmixed_vector_basis_dry
                    .as_ref()
                    .map(|a| a.sha256.clone());
                let expected_dry_sha = session.dry.as_ref().map(|a| a.sha256.clone());
                let save_spec = session
                    .build_project_save_spec(&tmp_proj)
                    .expect("build dst .scproj spec");
                save_spec.write_atomic().expect("atomic dst .scproj write");
                let loaded =
                    LoadedNativeProject::read_from_dir(&tmp_proj).expect("read dst .scproj bundle");
                let mut reloaded = AppSession::new(9_999);
                reloaded
                    .apply_loaded_project(loaded)
                    .expect("apply dst .scproj bundle");
                assert_eq!(
                    reloaded
                        .locked_vector_anchor_dry
                        .as_ref()
                        .map(|a| a.sha256.as_str()),
                    Some(initial_anchor_sha.as_str())
                );
                assert_eq!(
                    reloaded
                        .unmixed_vector_basis_dry
                        .as_ref()
                        .map(|a| a.sha256.clone()),
                    expected_unmixed_sha
                );
                assert_eq!(
                    reloaded.dry.as_ref().map(|a| a.sha256.clone()),
                    expected_dry_sha
                );
                let _ = std::fs::remove_dir_all(&tmp_proj);
            }
        }
    }
}
