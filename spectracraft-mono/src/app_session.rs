//! Framework-neutral SpectraCraft desktop session model and artifact provenance boundary.
//!
//! Shared by the native GPUI desktop workstation (`apps/spectracraft-gpui`) and
//! headless/CLI callers. Contains zero UI framework types.
//!
//! Enforces the canonical SpectraCraft invariants:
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
                while let Some(l) = iter.next() {
                    if mono.len() >= max_frames {
                        return Err(format!(
                            "WAV exceeds maximum duration of {MAX_IMPORT_SECONDS} seconds"
                        ));
                    }
                    let l = l.map_err(|e| format!("WAV decode error: {e}"))?;
                    let r = iter
                        .next()
                        .transpose()
                        .map_err(|e| format!("WAV decode error: {e}"))?
                        .unwrap_or(l);
                    mono.push(0.5 * (l + r));
                }
            }
        }
        hound::SampleFormat::Int => {
            let scale = 2_f32.powi(i32::from(spec.bits_per_sample) - 1);
            let mut iter = reader.samples::<i32>();
            if channels == 1 {
                for s in iter {
                    if mono.len() >= max_frames {
                        return Err(format!(
                            "WAV exceeds maximum duration of {MAX_IMPORT_SECONDS} seconds"
                        ));
                    }
                    let v = s.map_err(|e| format!("WAV decode error: {e}"))?;
                    mono.push(v as f32 / scale);
                }
            } else {
                while let Some(l) = iter.next() {
                    if mono.len() >= max_frames {
                        return Err(format!(
                            "WAV exceeds maximum duration of {MAX_IMPORT_SECONDS} seconds"
                        ));
                    }
                    let lv = l.map_err(|e| format!("WAV decode error: {e}"))? as f32 / scale;
                    let rv = iter
                        .next()
                        .transpose()
                        .map_err(|e| format!("WAV decode error: {e}"))?
                        .map(|v| v as f32 / scale)
                        .unwrap_or(lv);
                    mono.push(0.5 * (lv + rv));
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
    pub voicing: VoicingControls,
    pub mic_enabled: bool,
    #[serde(default)]
    pub preamp_drive: f64,
    pub room_enabled: bool,
    pub rig: StudioRig,
    pub plugin_slot: PluginSlotConfig,
    pub selection: Option<[f64; 2]>,
    pub marquee_hz: Option<[f64; 2]>,
    pub region_edit_draft: DryRegionEdit,
    pub dry_checklist: DryReviewChecklist,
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
        let raw = std::fs::read_to_string(path).map_err(|e| format!("Preset read error: {e}"))?;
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

const PROJECT_BUNDLE_FILENAMES: [&str; 6] = [
    "project.json",
    "source.wav",
    "dry.wav",
    "cues.json",
    "instructions.json",
    "capture.wav",
];

static PROJECT_SAVE_NONCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn create_private_work_subdir(parent: &Path, prefix: &str) -> Result<PathBuf, String> {
    let seq = PROJECT_SAVE_NONCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let pid = std::process::id();
    let candidate = parent.join(format!(".{prefix}-{pid}-{seq}"));
    if candidate.exists() {
        let _ = std::fs::remove_dir_all(&candidate);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&candidate)
            .map_err(|e| format!("Failed to create temporary bundle workspace: {e}"))?;
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(&candidate)
            .map_err(|e| format!("Failed to create temporary bundle workspace: {e}"))?;
    }
    Ok(candidate)
}

/// Immutable off-thread payload for writing a full native project bundle transactionally (`A01`).
#[derive(Clone)]
pub struct NativeProjectSaveSpec {
    pub dir: PathBuf,
    pub manifest: NativeProjectManifest,
    pub source: Arc<AudioArtifact>,
    pub dry: Option<Arc<AudioArtifact>>,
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
            let mut staged_non_manifest: Vec<&'static str> = Vec::with_capacity(5);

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

        let raw = std::fs::read_to_string(&manifest_path)
            .map_err(|e| format!("Failed to read {}: {e}", manifest_path.display()))?;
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
                if &dry_art.sha256 != expected_dry_sha {
                    return Err("Project dry.wav PCM SHA-256 mismatch".to_owned());
                }
                let cues_raw = std::fs::read_to_string(bundle_dir.join("cues.json"))
                    .map_err(|e| format!("Missing or unreadable project cues.json: {e}"))?;
                let perf: Performance = serde_json::from_str(&cues_raw)
                    .map_err(|e| format!("Invalid project cues.json: {e}"))?;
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
                    let instr_raw = std::fs::read_to_string(&instr_path).map_err(|e| {
                        format!("Missing or unreadable project instructions.json: {e}")
                    })?;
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

/// Immutable snapshot of all inputs required to execute Stage 2 surgical region editing off-thread.
/// Note: strictly receives the cached dry artifact and performance cues, NEVER original PCM.
#[derive(Clone)]
pub struct RegionEditJobSpec {
    pub guard: CompletionGuard,
    pub dry_samples: Arc<[f32]>,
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
    pub voicing: VoicingControls,
    pub mic_enabled: bool,
    pub preamp_drive: f64,
    pub room_enabled: bool,
    pub rig: StudioRig,
    pub plugin_slot: PluginSlotConfig,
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
        let cap_same = match (&self.capture, &other.capture) {
            (None, None) => true,
            (Some(a), Some(b)) => a.id == b.id && a.sha256 == b.sha256,
            _ => false,
        };
        self.selected_source_idx == other.selected_source_idx
            && self.voicing == other.voicing
            && self.mic_enabled == other.mic_enabled
            && (self.preamp_drive - other.preamp_drive).abs() < 1e-9
            && self.room_enabled == other.room_enabled
            && self.rig == other.rig
            && self.plugin_slot == other.plugin_slot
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

/// Authoritative framework-neutral SpectraCraft desktop session.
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
    pub selected_note_idx: usize,
    pub voicing: VoicingControls,
    pub reconstruct_draft_voicing: VoicingControls,
    pub reconstruct_draft_seed: u64,
    pub mic_enabled: bool,
    pub preamp_drive: f64,
    pub room_enabled: bool,
    pub rig: StudioRig,
    pub plugin_slot: PluginSlotConfig,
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
            selected_note_idx: 0,
            voicing: VoicingControls::default(),
            reconstruct_draft_voicing: VoicingControls::default(),
            reconstruct_draft_seed: 1,
            mic_enabled: false,
            preamp_drive: 0.0,
            room_enabled: false,
            rig,
            plugin_slot: PluginSlotConfig::default(),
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
                action: RegionFixAction::Stabilize,
                strength: 0.55,
                crossfade_ms: 12.0,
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

    /// Effective post-dry configuration digest ignoring parameters of currently bypassed stages
    /// (Audit R21: changing bypassed preamp drive or room params does not mark capture stale).
    pub fn post_dry_config_digest(&self) -> String {
        let mut eff = self.post_dry_config();
        if !eff.mic_enabled {
            eff.preamp_drive = 0.0;
        }
        if !eff.mic_enabled && !eff.room_enabled {
            eff.rig = StudioRig::sm7b_foam_reference();
        }
        if !eff.plugin_slot.enabled || eff.plugin_slot.plugin_id == pipeline::PluginId::None {
            eff.plugin_slot = PluginSlotConfig::default();
        }
        config_digest(&eff)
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

    fn current_region_edit_config_digest(&self) -> String {
        let mut edit = self.region_edit_draft.clone();
        if let Some([s0, s1]) = self.selection {
            edit.start_s = s0;
            edit.end_s = s1;
        }
        self.region_edit_config_digest(&edit)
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
            voicing: self.voicing.clone(),
            mic_enabled: self.mic_enabled,
            preamp_drive: self.preamp_drive,
            room_enabled: self.room_enabled,
            rig: self.rig.clone(),
            plugin_slot: self.plugin_slot.clone(),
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
        self.selected_source_idx = snap
            .selected_source_idx
            .min(self.sources.len().saturating_sub(1));
        self.voicing = snap.voicing.clone();
        self.reconstruct_draft_voicing = snap.voicing;
        self.mic_enabled = snap.mic_enabled;
        self.preamp_drive = snap.preamp_drive;
        self.room_enabled = snap.room_enabled;
        self.rig = snap.rig;
        self.plugin_slot = snap.plugin_slot;
        self.selection = snap.selection;
        self.marquee_hz = snap.marquee_hz;
        self.region_edit_draft = snap.region_edit_draft;
        self.dry = snap.dry;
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
        self.marquee_hz = marquee_hz.map(|[a, b]| [a.min(b).max(0.0), a.max(b).max(1.0)]);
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
            source_entry: self.current_source_entry().clone(),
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
                "Multi-source ensemble '{}' ({}) is outside SpectraCraft's single-source Stage 1 scope; select a solo source profile.",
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
        self.reconstruct_draft_voicing = self.voicing.clone();
        self.candidate_preview = None;
        self.dry = Some(arc.clone());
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
                "Multi-source ensemble '{}' ({}) is outside SpectraCraft's single-source Stage 1 scope; select a solo source profile.",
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
        let dry = self.dry.clone().ok_or_else(|| {
            "Regenerate Stage 1 dry audio before applying Stage 2 edits".to_owned()
        })?;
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
        let mut edit = self.region_edit_draft.clone();
        if let Some([s0, s1]) = self.selection {
            edit.start_s = s0;
            edit.end_s = s1;
        }
        if edit.end_s <= edit.start_s {
            return Err(
                "Select a valid region (end_s > start_s) before applying Stage 2 edit".to_owned(),
            );
        }

        let seq = self.allocate_request_seq();
        self.latest_region_seq = seq;

        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(dry.id),
            config_digest: self.region_edit_config_digest(&edit),
        };

        Ok(RegionEditJobSpec {
            guard,
            dry_samples: dry.samples.clone(),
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
        let cur_cfg = self.current_region_edit_config_digest();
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

        Ok(PostDryJobSpec {
            guard,
            dry_samples: dry.samples.clone(),
            sample_rate: dry.sample_rate,
            config: cfg,
            sources: self.sources.clone(),
            mics: self.mics.clone(),
            surfaces: self.surfaces.clone(),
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
            "spectracraft-state.json",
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
        SessionPresetFile {
            version: 2,
            kind: SaveKind::SettingsPreset,
            source_path: self.source_path.as_ref().map(|p| p.display().to_string()),
            source_sha256: self.source.as_ref().map(|s| s.sha256.clone()),
            dry_sha256: self.dry.as_ref().map(|d| d.sha256.clone()),
            approved_dry_sha256: self.dry_review.approved_dry_sha256.clone(),
            selected_source_id: self.current_source_entry().id.clone(),
            voicing: self.voicing.clone(),
            mic_enabled: self.mic_enabled,
            preamp_drive: self.preamp_drive,
            room_enabled: self.room_enabled,
            rig: self.rig.clone(),
            plugin_slot: self.plugin_slot.clone(),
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
        if let Some([a, b]) = doc.selection {
            if !a.is_finite() || !b.is_finite() {
                return Err("Preset selection bounds must be finite".to_owned());
            }
        }
        if let Some([a, b]) = doc.marquee_hz {
            if !a.is_finite() || !b.is_finite() {
                return Err("Preset marquee frequency bounds must be finite".to_owned());
            }
        }
        if !doc.region_edit_draft.start_s.is_finite()
            || !doc.region_edit_draft.end_s.is_finite()
            || !doc.region_edit_draft.strength.is_finite()
            || !doc.region_edit_draft.crossfade_ms.is_finite()
            || doc.region_edit_draft.min_hz.is_some_and(|v| !v.is_finite())
            || doc.region_edit_draft.max_hz.is_some_and(|v| !v.is_finite())
        {
            return Err("Preset region edit draft parameters must be finite".to_owned());
        }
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
        self.selected_source_idx = source_idx;
        self.voicing = voicing.clone();
        self.reconstruct_draft_voicing = voicing;
        self.candidate_preview = None;
        self.mic_enabled = doc.mic_enabled;
        self.preamp_drive = doc.preamp_drive.clamp(0.0, 1.0);
        self.room_enabled = doc.room_enabled;
        self.rig = validated_rig;
        self.plugin_slot = doc.plugin_slot;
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

        let cap_art = if let Some(cap_loaded) = loaded.capture_artifact {
            let cap_id = self.allocate_artifact_id();
            let cap_cfg_digest = loaded
                .manifest
                .capture_producing_config
                .as_ref()
                .map(|cfg| {
                    let mut eff = cfg.clone();
                    if !eff.mic_enabled {
                        eff.preamp_drive = 0.0;
                    }
                    if !eff.mic_enabled && !eff.room_enabled {
                        eff.rig = StudioRig::sm7b_foam_reference();
                    }
                    if !eff.plugin_slot.enabled
                        || eff.plugin_slot.plugin_id == pipeline::PluginId::None
                    {
                        eff.plugin_slot = PluginSlotConfig::default();
                    }
                    config_digest(&eff)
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
        self.dry = dry_art;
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
        self.selected_note_idx = 0;
        self.voicing = voicing.clone();
        self.reconstruct_draft_voicing = voicing;
        self.mic_enabled = doc.mic_enabled;
        self.preamp_drive = doc.preamp_drive.clamp(0.0, 1.0);
        self.room_enabled = doc.room_enabled;
        self.rig = validated_rig;
        self.plugin_slot = doc.plugin_slot;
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
        self.selected_source_idx = state
            .post_dry
            .rig
            .source_index
            .min(self.sources.len().saturating_sub(1));
        self.voicing = state.voicing.clone();
        self.reconstruct_draft_voicing = state.voicing;
        self.candidate_preview = None;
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
}
