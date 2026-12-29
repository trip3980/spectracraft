// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Immutable `AudioArtifact` provenance and validated WAV import inspection leaf spoke.

use super::ArtifactId;
use crate::digest;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;

/// Maximum WAV duration permitted for interactive desktop import.
pub const MAX_IMPORT_SECONDS: u32 = 600;
/// Upper byte bound for a single imported WAV file (600 s * 96 kHz * stereo * f32 = ~461 MiB + header headroom).
const MAX_IMPORT_FILE_BYTES: u64 = 512 * 1024 * 1024;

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
