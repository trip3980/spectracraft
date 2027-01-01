// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Clean Sequential Post-Dry Pipeline (Stages 3, 4, 5) + Crash-Safe Atomic WAV Export.
//!
//! Stage 1 (Dry Regeneration) and Stage 2 (Surgical Region Edits) produce the cached dry take.
//! This module executes the optional, independently bypassable downstream stages strictly from
//! that dry take (zero original audio ever opened or blended):
//!   - Stage 3: Optional Microphone Stage (OFF by default)
//!   - Stage 4: Optional Space / Room Stage (OFF by default; defaults to 10x10x10 ft padded room)
//!   - Stage 5: Optional Plugin / Processing Slot before final output (OFF / empty by default)
//!
//! Crash-safe file output uses pinned `craft_atomic::atomic_write` from `storytold/craft-libs`
//! (MIT OR Apache-2.0, pinned rev 96cf105d3ab38cb435426856d7dc7daa442517b5) via `report_export.rs`.

#[cfg(test)]
use crate::studio_catalog::{Pattern, RoomPreset};
use crate::{
    capture, digest,
    region_edit::{self, DryRegionEdit, RegionEditOutput},
    reperform::{self, Performance, VoicingControls},
    studio_catalog::{
        mic_catalog, source_catalog, surface_catalog, MicEntry, SourceEntry, StudioRig,
        SurfaceEntry,
    },
    Result,
};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginId {
    #[default]
    None,
    GentleEq,
    SoftDynamics,
    NoiseControl,
    PhaseLimiter,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginSlotConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub plugin_id: PluginId,
    /// Low-shelf / body gentle trim in dB (-4..+4 dB) for GentleEq.
    #[serde(default)]
    pub eq_low_db: f64,
    /// High-shelf / air gentle trim in dB (-4..+4 dB) for GentleEq.
    #[serde(default)]
    pub eq_high_db: f64,
    /// Processing intensity (0.0..=1.0) for SoftDynamics / NoiseControl / PhaseLimiter.
    #[serde(default = "default_plugin_amount")]
    pub amount: f64,
    /// Limiter output ceiling in dBFS (default -1.0 dBFS).
    #[serde(default = "default_ceiling_dbfs")]
    pub ceiling_dbfs: f64,
}

fn default_plugin_amount() -> f64 {
    0.45
}
fn default_ceiling_dbfs() -> f64 {
    -1.0
}

impl Default for PluginSlotConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            plugin_id: PluginId::None,
            eq_low_db: 0.0,
            eq_high_db: 0.0,
            amount: 0.45,
            ceiling_dbfs: -1.0,
        }
    }
}

impl PluginSlotConfig {
    /// Reject non-finite parameter values so NaN/Inf can never poison Stage 5 DSP filters.
    pub fn validate(&self) -> Result<()> {
        if !self.eq_low_db.is_finite()
            || !self.eq_high_db.is_finite()
            || !self.amount.is_finite()
            || !self.ceiling_dbfs.is_finite()
        {
            return Err("PluginSlotConfig parameters must be finite".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PostDryPipelineConfig {
    /// Stage 3: Optional Microphone Stage (OFF by default).
    pub mic_enabled: bool,
    /// Stage 3: Optional 2× oversampled studio tube/transformer preamp coloration (0.0..=1.0).
    /// Defaults to `0.0` (strictly bypassed / bit-identical).
    #[serde(default)]
    pub preamp_drive: f64,
    /// Stage 4: Optional Space / Room Stage (OFF by default; defaults to 10x10x10 ft padded room).
    pub room_enabled: bool,
    /// Full 3D rig parameters (mic model/position/aim + room size/materials/source position).
    pub rig: StudioRig,
    /// Stage 5: Optional Plugin / Processing Slot before final output (OFF / empty by default).
    pub plugin_slot: PluginSlotConfig,
}

impl Default for PostDryPipelineConfig {
    fn default() -> Self {
        Self {
            mic_enabled: false,
            preamp_drive: 0.0,
            room_enabled: false,
            rig: StudioRig::sm7b_foam_reference(), // 10x10x10 ft padded room starting point
            plugin_slot: PluginSlotConfig::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PipelineStageSummary {
    pub dry_sha256: String,
    pub output_sha256: String,
    pub mic_stage_active: bool,
    pub room_stage_active: bool,
    pub plugin_slot_active: bool,
    pub active_plugin: PluginId,
    pub bypassed_stages: Vec<String>,
    pub bit_identical_to_dry: bool,
    pub original_audio_opened: bool,
    #[serde(default)]
    pub tail_complete: bool,
    #[serde(default)]
    pub tail_capped: bool,
}

pub struct PipelineRenderOutput {
    pub samples: Vec<f32>,
    pub summary: PipelineStageSummary,
    pub hdr_telemetry: Option<crate::book_priors::HdrSolidTelemetry>,
}

pub(super) fn hash_f32_samples(samples: &[f32]) -> String {
    let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    digest::sha256(&bytes)
}

#[inline]
pub(super) fn flush_subnormal_f64(x: f64) -> f64 {
    if x.is_finite() && x.abs() >= 1.0e-15 {
        x
    } else {
        0.0
    }
}

#[inline]
pub(super) fn flush_subnormal_f32(x: f32) -> f32 {
    if x.is_finite() && f64::from(x).abs() >= 1.0e-15 {
        x
    } else {
        0.0
    }
}

pub(super) fn sanitize_active_dry_input(dry_samples: &[f32]) -> std::borrow::Cow<'_, [f32]> {
    if dry_samples
        .iter()
        .all(|&s| s.is_finite() && (s == 0.0 || f64::from(s).abs() >= 1.0e-15))
    {
        std::borrow::Cow::Borrowed(dry_samples)
    } else {
        std::borrow::Cow::Owned(
            dry_samples
                .iter()
                .map(|&s| flush_subnormal_f32(s))
                .collect(),
        )
    }
}

/// Integrity metadata computed from the in-memory WAV bytes written atomically to disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtomicWavReceipt {
    pub sha256: String,
    pub bytes: u64,
}

fn write_wav_buf_atomic(
    path: &Path,
    spec: hound::WavSpec,
    capacity: usize,
    fill: impl FnOnce(&mut hound::WavWriter<&mut Cursor<Vec<u8>>>) -> Result<()>,
) -> Result<AtomicWavReceipt> {
    let mut cursor = Cursor::new(Vec::<u8>::with_capacity(capacity));
    {
        let mut writer = hound::WavWriter::new(&mut cursor, spec)?;
        fill(&mut writer)?;
        writer.finalize()?;
    }
    let buf = cursor.get_ref();
    crate::report_export::atomic_write_bytes(path, buf)?;
    Ok(AtomicWavReceipt {
        sha256: digest::sha256(buf),
        bytes: buf.len() as u64,
    })
}

fn check_finite_mono(samples: &[f32]) -> Result<()> {
    if let Some((idx, &bad)) = samples.iter().enumerate().find(|(_, s)| !s.is_finite()) {
        return Err(format!("Refusing to write non-finite sample ({bad}) at index {idx}").into());
    }
    Ok(())
}

fn check_finite_stereo(audio: &capture::StereoAudio) -> Result<()> {
    if audio.left.len() != audio.right.len() {
        return Err("Stereo left and right channels must have equal length".into());
    }
    if audio.left.iter().any(|s| !s.is_finite()) || audio.right.iter().any(|s| !s.is_finite()) {
        return Err("Refusing to write non-finite sample in stereo WAV".into());
    }
    Ok(())
}

fn check_valid_wav_rate(rate: u32) -> Result<()> {
    if !(8_000..=384_000).contains(&rate) {
        return Err(
            format!("Unsupported WAV sample rate {rate} Hz (expected 8000..=384000)").into(),
        );
    }
    Ok(())
}

/// Write a 32-bit float mono WAV crash-safely and return its SHA-256 & byte length without re-reading disk.
pub fn write_wav_f32_atomic_with_hash(
    path: &Path,
    rate: u32,
    samples: &[f32],
) -> Result<AtomicWavReceipt> {
    check_valid_wav_rate(rate)?;
    check_finite_mono(samples)?;
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    write_wav_buf_atomic(path, spec, samples.len() * 4 + 64, |w| {
        for &s in samples {
            let clean = if s.is_finite() && s.abs() >= f32::MIN_POSITIVE {
                s
            } else {
                0.0
            };
            w.write_sample(clean)?;
        }
        Ok(())
    })
}

/// Write a 32-bit float mono WAV crash-safely via `craft_atomic::atomic_write`.
pub fn write_wav_f32_atomic(path: &Path, rate: u32, samples: &[f32]) -> Result<()> {
    write_wav_f32_atomic_with_hash(path, rate, samples).map(|_| ())
}

/// Write a 32-bit float stereo WAV crash-safely and return SHA-256 & byte length without re-reading disk.
pub fn write_wav_stereo_f32_atomic_with_hash(
    path: &Path,
    rate: u32,
    left: &[f32],
    right: &[f32],
) -> Result<AtomicWavReceipt> {
    check_valid_wav_rate(rate)?;
    if left.len() != right.len() {
        return Err("Stereo left and right channels must have equal length".into());
    }
    check_finite_mono(left)?;
    check_finite_mono(right)?;
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    write_wav_buf_atomic(path, spec, left.len() * 8 + 64, |w| {
        for (&l, &r) in left.iter().zip(right.iter()) {
            let clean_l = if l.is_finite() && l.abs() >= f32::MIN_POSITIVE {
                l
            } else {
                0.0
            };
            let clean_r = if r.is_finite() && r.abs() >= f32::MIN_POSITIVE {
                r
            } else {
                0.0
            };
            w.write_sample(clean_l)?;
            w.write_sample(clean_r)?;
        }
        Ok(())
    })
}

/// Dispatch 1-channel mono or 2-channel planar stereo 32-bit float atomic WAV write with receipt.
pub fn write_wav_planar_f32_atomic_with_hash(
    path: &Path,
    rate: u32,
    left: &[f32],
    right: Option<&[f32]>,
) -> Result<AtomicWavReceipt> {
    match right {
        Some(r) => write_wav_stereo_f32_atomic_with_hash(path, rate, left, r),
        None => write_wav_f32_atomic_with_hash(path, rate, left),
    }
}

/// Write a 32-bit float stereo WAV crash-safely via `craft_atomic::atomic_write`.
pub fn write_wav_stereo_f32_atomic(
    path: &Path,
    rate: u32,
    audio: &capture::StereoAudio,
) -> Result<()> {
    write_wav_stereo_f32_atomic_with_hash(path, rate, &audio.left, &audio.right).map(|_| ())
}

/// Write a 24-bit integer PCM mono WAV with TPDF dither crash-safely and return its SHA-256 & byte length.
pub fn write_wav_i24_tpdf_atomic_with_hash(
    path: &Path,
    rate: u32,
    samples: &[f32],
) -> Result<AtomicWavReceipt> {
    check_valid_wav_rate(rate)?;
    check_finite_mono(samples)?;
    let q = crate::acoustics_physics::quantize_i24_tpdf(samples, 0x51a7_2401_u64);
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: rate,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    write_wav_buf_atomic(path, spec, samples.len() * 3 + 64, |w| {
        for s in q {
            w.write_sample(s)?;
        }
        Ok(())
    })
}

/// Write a 24-bit integer PCM mono WAV with Triangular-PDF (TPDF) dither crash-safely.
pub fn write_wav_i24_tpdf_atomic(path: &Path, rate: u32, samples: &[f32]) -> Result<()> {
    write_wav_i24_tpdf_atomic_with_hash(path, rate, samples).map(|_| ())
}

/// Write a 24-bit integer PCM stereo WAV with uncorrelated per-channel TPDF dither crash-safely.
pub fn write_wav_stereo_i24_tpdf_atomic(
    path: &Path,
    rate: u32,
    audio: &capture::StereoAudio,
) -> Result<()> {
    check_valid_wav_rate(rate)?;
    check_finite_stereo(audio)?;
    let ql = crate::acoustics_physics::quantize_i24_tpdf(&audio.left, 0x51a7_2401_u64);
    let qr = crate::acoustics_physics::quantize_i24_tpdf(&audio.right, 0xa2c9_8843_u64);
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: rate,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    write_wav_buf_atomic(path, spec, audio.left.len() * 6 + 64, |w| {
        for (l, r) in ql.into_iter().zip(qr) {
            w.write_sample(l)?;
            w.write_sample(r)?;
        }
        Ok(())
    })
    .map(|_| ())
}

/// Write UTF-8 JSON bytes crash-safely via `report_export::atomic_write_bytes` (`craft-atomic`).
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    crate::report_export::atomic_write_bytes(path, bytes)
}

mod post_dry_runner;
pub use self::post_dry_runner::{
    run_post_dry_pipeline, run_post_dry_pipeline_fixed_block, run_post_dry_pipeline_stereo,
    run_post_dry_pipeline_with_options, StereoPipelineOutput,
};

fn apply_biquad_shelf(buf: &mut [f32], rate: f64, f0: f64, gain_db: f64, high_shelf: bool) {
    if !rate.is_finite()
        || !f0.is_finite()
        || !gain_db.is_finite()
        || gain_db.abs() < 1e-3
        || f0 <= 20.0
        || f0 >= rate * 0.45
    {
        return;
    }
    let a = 10.0_f64.powf(gain_db.clamp(-24.0, 24.0) / 40.0);
    let w0 = TAU * f0 / rate;
    let cos_w = w0.cos();
    let alpha = w0.sin() * 0.5 * 2.0_f64.sqrt();
    let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
    let (b0, b1, b2, a0, a1, a2) = if high_shelf {
        (
            a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w),
            a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha),
            (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha,
            2.0 * ((a - 1.0) - (a + 1.0) * cos_w),
            (a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha,
        )
    } else {
        (
            a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w),
            a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha),
            (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha,
            -2.0 * ((a - 1.0) + (a + 1.0) * cos_w),
            (a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha,
        )
    };
    if !a0.is_finite() || a0.abs() < 1e-12 {
        return;
    }
    let (b0, b1, b2, a1, a2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
    if !b0.is_finite() || !b1.is_finite() || !b2.is_finite() || !a1.is_finite() || !a2.is_finite() {
        return;
    }
    let (mut x1, mut x2, mut y1, mut y2) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for s in buf.iter_mut() {
        let x0 = if s.is_finite() {
            flush_subnormal_f64(f64::from(*s))
        } else {
            0.0
        };
        let raw_y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        let y0 = flush_subnormal_f64(raw_y0);
        x2 = x1;
        x1 = x0;
        y2 = y1;
        y1 = y0;
        let s_f32 = y0.clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32;
        *s = flush_subnormal_f32(s_f32);
    }
}

/// Apply biquad shelf and, when `preserve_tail` is true, drain the IIR ring-out tail
/// until energy settles below -96 dBFS (up to a bounded safety cap), returning
/// `(tail_complete, tail_capped)`.
fn apply_biquad_shelf_with_tail(
    buf: &mut Vec<f32>,
    rate: f64,
    f0: f64,
    gain_db: f64,
    high_shelf: bool,
    preserve_tail: bool,
) -> (bool, bool) {
    if !preserve_tail {
        apply_biquad_shelf(buf, rate, f0, gain_db, high_shelf);
        return (true, false);
    }
    if !rate.is_finite()
        || !f0.is_finite()
        || !gain_db.is_finite()
        || gain_db.abs() < 1e-3
        || f0 <= 20.0
        || f0 >= rate * 0.45
    {
        return (true, false);
    }
    let a = 10.0_f64.powf(gain_db.clamp(-24.0, 24.0) / 40.0);
    let w0 = TAU * f0 / rate;
    let cos_w = w0.cos();
    let alpha = w0.sin() * 0.5 * 2.0_f64.sqrt();
    let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
    let (b0, b1, b2, a0, a1, a2) = if high_shelf {
        (
            a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w),
            a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha),
            (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha,
            2.0 * ((a - 1.0) - (a + 1.0) * cos_w),
            (a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha,
        )
    } else {
        (
            a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w),
            a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha),
            (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha,
            -2.0 * ((a - 1.0) + (a + 1.0) * cos_w),
            (a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha,
        )
    };
    if !a0.is_finite() || a0.abs() < 1e-12 {
        return (true, false);
    }
    let (b0, b1, b2, a1, a2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
    if !b0.is_finite() || !b1.is_finite() || !b2.is_finite() || !a1.is_finite() || !a2.is_finite() {
        return (true, false);
    }
    let (mut x1, mut x2, mut y1, mut y2) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for s in buf.iter_mut() {
        let x0 = if s.is_finite() {
            flush_subnormal_f64(f64::from(*s))
        } else {
            0.0
        };
        let raw_y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        let y0 = flush_subnormal_f64(raw_y0);
        x2 = x1;
        x1 = x0;
        y2 = y1;
        y1 = y0;
        let s_f32 = y0.clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32;
        *s = flush_subnormal_f32(s_f32);
    }

    // Drain IIR impulse tail while state or output remains above -96 dBFS (up to 2.0 s at up to 384 kHz).
    const TAIL_FLOOR: f64 = 1.584_893_192e-5; // -96 dBFS
    const QUIET_HOLD_SAMPLES: usize = 64;
    let max_tail = ((rate.clamp(8_000.0, 384_000.0) * 2.0).round() as usize).min(768_000);
    let orig_len = buf.len();
    let mut quiet_run = 0usize;
    let mut last_active_tail = 0usize;
    let mut tail_complete = false;
    for step in 1..=max_tail {
        let raw_y0 = b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        let y0 = flush_subnormal_f64(raw_y0);
        x2 = x1;
        x1 = 0.0;
        y2 = y1;
        y1 = y0;
        let s_f32 = y0.clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32;
        buf.push(flush_subnormal_f32(s_f32));
        let state_peak = y0.abs().max(y1.abs()).max(y2.abs());
        if state_peak > TAIL_FLOOR {
            quiet_run = 0;
            last_active_tail = step;
        } else {
            quiet_run += 1;
            if quiet_run >= QUIET_HOLD_SAMPLES {
                tail_complete = true;
                break;
            }
        }
    }
    if tail_complete {
        buf.truncate(orig_len + last_active_tail);
        (true, false)
    } else {
        (false, true)
    }
}

mod plugin_slot_dsp;
#[cfg(test)]
use plugin_slot_dsp::apply_plugin_slot_stereo;
use plugin_slot_dsp::{apply_plugin_slot_stereo_with_tail, apply_plugin_slot_with_tail};

// ======================= PLUGIN-READY UI-FREE AUDIO ENGINE =======================

/// Serializable parameter/state chunk for DAW host preset save/recall
/// (VST3 `getState`/`setState`, Audio Unit `ClassInfo`, AAX chunk).
/// Contains zero UI or layout fields.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EngineStateSnapshot {
    pub version: u32,
    pub voicing: VoicingControls,
    pub post_dry: PostDryPipelineConfig,
}

impl Default for EngineStateSnapshot {
    fn default() -> Self {
        Self {
            version: 1,
            voicing: VoicingControls::default(),
            post_dry: PostDryPipelineConfig::default(),
        }
    }
}

/// UI-free, host-agnostic VectraCraft audio processor encapsulating the authoritative
/// five-stage pipeline (`VECTRACRAFT_SPEC.md`):
///
/// 1. Stage 1: Dry Regeneration (`regenerate_dry_from_reference` / `resynthesize_dry_from_cues`)
/// 2. Stage 2: Surgical Region Editing on the dry take only (`apply_dry_region_edit`)
/// 3. Stage 3: Optional Microphone (`post_dry.mic_enabled`, OFF by default)
/// 4. Stage 4: Optional Space / Room (`post_dry.room_enabled`, OFF by default)
/// 5. Stage 5: Optional Plugin Slot (`post_dry.plugin_slot`, OFF by default)
///
/// Designed so future VST3, AU, or AAX wrappers can drive the exact same processing path
/// via clean buffer-in / buffer-out entry points without pulling in `gpui`, `gpui_platform`,
/// file dialogs, or audio-device crates. Original reference samples are never stored or blended.
pub struct AudioPipelineEngine {
    sample_rate: u32,
    sources: Arc<[SourceEntry]>,
    mics: Arc<[MicEntry]>,
    surfaces: Arc<[SurfaceEntry]>,
    voicing: VoicingControls,
    post_dry: PostDryPipelineConfig,
    cues: Option<Performance>,
    dry_buffer: Option<Vec<f32>>,
}

impl AudioPipelineEngine {
    /// Create a new engine prepared for `sample_rate` (8–96 kHz) using the built-in catalogs.
    pub fn new(sample_rate: u32) -> Result<Self> {
        Self::with_catalogs(
            sample_rate,
            Arc::from(source_catalog()),
            Arc::from(mic_catalog()),
            Arc::from(surface_catalog()),
        )
    }

    /// Create an engine sharing pre-loaded immutable catalogs (zero per-instance catalog rebuild).
    pub fn with_catalogs(
        sample_rate: u32,
        sources: Arc<[SourceEntry]>,
        mics: Arc<[MicEntry]>,
        surfaces: Arc<[SurfaceEntry]>,
    ) -> Result<Self> {
        if !crate::valid_rate(sample_rate) {
            return Err(format!(
                "Unsupported sample rate {sample_rate} Hz (expected 8000..=96000)"
            )
            .into());
        }
        if sources.is_empty() || mics.is_empty() || surfaces.is_empty() {
            return Err(
                "AudioPipelineEngine requires non-empty source, mic, and surface catalogs".into(),
            );
        }
        Ok(Self {
            sample_rate,
            sources,
            mics,
            surfaces,
            voicing: VoicingControls::default(),
            post_dry: PostDryPipelineConfig::default(),
            cues: None,
            dry_buffer: None,
        })
    }

    /// Reconfigure sample rate (mirrors VST3 `setupProcessing` / AU `Initialize`).
    /// Invalidates cached Stage 1 cues and dry buffer when the rate changes.
    pub fn prepare(&mut self, sample_rate: u32) -> Result<()> {
        if !crate::valid_rate(sample_rate) {
            return Err(format!(
                "Unsupported sample rate {sample_rate} Hz (expected 8000..=96000)"
            )
            .into());
        }
        if self.sample_rate != sample_rate {
            self.sample_rate = sample_rate;
            self.cues = None;
            self.dry_buffer = None;
        }
        Ok(())
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn source_count(&self) -> usize {
        self.sources.len()
    }

    pub fn mic_count(&self) -> usize {
        self.mics.len()
    }

    pub fn voicing(&self) -> &VoicingControls {
        &self.voicing
    }

    fn sanitize_voicing(voicing: &mut VoicingControls) {
        if voicing.profile_guidance_strength.is_finite() {
            voicing.profile_guidance_strength = voicing.profile_guidance_strength.clamp(0.0, 1.0);
        } else {
            voicing.profile_guidance_strength =
                VoicingControls::default().profile_guidance_strength;
        }
        if voicing
            .noise_reduction_override
            .is_some_and(|v| !v.is_finite())
        {
            voicing.noise_reduction_override = None;
        }
        if voicing.smooth_hf_override.is_some_and(|v| !v.is_finite()) {
            voicing.smooth_hf_override = None;
        }
    }

    fn sanitize_post_dry(&self, cfg: &mut PostDryPipelineConfig) {
        cfg.preamp_drive = if cfg.preamp_drive.is_finite() {
            cfg.preamp_drive.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let def_slot = PluginSlotConfig::default();
        if !cfg.plugin_slot.eq_low_db.is_finite() {
            cfg.plugin_slot.eq_low_db = def_slot.eq_low_db;
        }
        if !cfg.plugin_slot.eq_high_db.is_finite() {
            cfg.plugin_slot.eq_high_db = def_slot.eq_high_db;
        }
        if !cfg.plugin_slot.amount.is_finite() {
            cfg.plugin_slot.amount = def_slot.amount;
        }
        if !cfg.plugin_slot.ceiling_dbfs.is_finite() {
            cfg.plugin_slot.ceiling_dbfs = def_slot.ceiling_dbfs;
        }
        if cfg.rig.mics.is_empty() {
            cfg.rig.mics = StudioRig::sm7b_foam_reference().mics;
        } else if cfg.rig.mics.len() > StudioRig::MAX_MIC_SLOTS {
            cfg.rig.mics.truncate(StudioRig::MAX_MIC_SLOTS);
        }
        cfg.rig.source_index = cfg
            .rig
            .source_index
            .min(self.sources.len().saturating_sub(1));
        cfg.rig.selected_mic = cfg
            .rig
            .selected_mic
            .min(cfg.rig.mics.len().saturating_sub(1));
        let max_mic = self.mics.len().saturating_sub(1);
        for slot in &mut cfg.rig.mics {
            slot.catalog_index = slot.catalog_index.min(max_mic);
        }
        let max_surf = self.surfaces.len().saturating_sub(1);
        for face in &mut cfg.rig.surface_faces {
            *face = (*face).min(max_surf);
        }
        cfg.rig.clamp_all();
    }

    fn validate_current_post_dry(&self) -> Result<()> {
        if !self.post_dry.preamp_drive.is_finite() {
            return Err("Post-dry preamp_drive must be finite".into());
        }
        self.post_dry.plugin_slot.validate()?;
        self.post_dry
            .rig
            .validate(self.sources.len(), self.mics.len(), self.surfaces.len())?;
        Ok(())
    }

    pub fn set_voicing(&mut self, mut voicing: VoicingControls) {
        Self::sanitize_voicing(&mut voicing);
        self.voicing = voicing;
    }

    pub fn post_dry_config(&self) -> &PostDryPipelineConfig {
        &self.post_dry
    }

    pub fn post_dry_config_mut(&mut self) -> &mut PostDryPipelineConfig {
        &mut self.post_dry
    }

    pub fn set_post_dry_config(&mut self, mut cfg: PostDryPipelineConfig) {
        self.sanitize_post_dry(&mut cfg);
        self.post_dry = cfg;
    }

    pub fn cues(&self) -> Option<&Performance> {
        self.cues.as_ref()
    }

    /// Deterministic SHA-256 digest of the immutable Stage 1 evidence currently cached in the engine.
    pub fn cues_evidence_sha256(&self) -> Option<String> {
        self.cues.as_ref().and_then(|c| c.evidence_sha256().ok())
    }

    pub fn dry_buffer(&self) -> Option<&[f32]> {
        self.dry_buffer.as_deref()
    }

    fn active_source(&self) -> &SourceEntry {
        let idx = self
            .post_dry
            .rig
            .source_index
            .min(self.sources.len().saturating_sub(1));
        &self.sources[idx]
    }

    /// Stage 1: Analyze `reference_mono` into performance cues and synthesize a fresh dry take.
    /// `reference_mono` is used strictly as shape reference and is never stored or blended.
    pub fn regenerate_dry_from_reference(&mut self, reference_mono: &[f32]) -> Result<&[f32]> {
        if reference_mono.is_empty() {
            return Err("Reference buffer must not be empty".into());
        }
        if let Some((idx, &bad)) = reference_mono
            .iter()
            .enumerate()
            .find(|(_, s)| !s.is_finite())
        {
            return Err(format!(
                "Reference buffer contains non-finite sample ({bad}) at index {idx}"
            )
            .into());
        }
        let source = self.active_source().clone();
        let (cues, _analyzer_label) =
            reperform::analyze_for_source(reference_mono, self.sample_rate, &source)?;
        cues.validate_source_free_packet()?;
        let dry = cues.synthesize_dry_for_source_with_voicing(&source, &self.voicing)?;
        self.cues = Some(cues);
        self.dry_buffer = Some(dry);
        Ok(self.dry_buffer.as_deref().unwrap_or(&[]))
    }

    /// Stage 1 re-synthesis from already-extracted cues (e.g., after changing Source or Voicing).
    pub fn resynthesize_dry_from_cues(&mut self) -> Result<&[f32]> {
        let cues = self
            .cues
            .as_ref()
            .ok_or("No extracted performance cues available; run Stage 1 first")?;
        cues.validate_source_free_packet()?;
        let dry =
            cues.synthesize_dry_for_source_with_voicing(self.active_source(), &self.voicing)?;
        self.dry_buffer = Some(dry);
        Ok(self.dry_buffer.as_deref().unwrap_or(&[]))
    }

    /// Stage 2: Apply a surgical region edit strictly to the cached dry take.
    /// Samples outside `[edit.start_s, edit.end_s]` remain bit-identical.
    pub fn apply_dry_region_edit(&mut self, edit: &DryRegionEdit) -> Result<RegionEditOutput> {
        let cues = self
            .cues
            .as_ref()
            .ok_or("No extracted performance cues available; run Stage 1 first")?;
        let dry = self
            .dry_buffer
            .as_deref()
            .ok_or("No cached dry take available; run Stage 1 first")?;
        let source = self.active_source();
        let output = region_edit::apply_dry_region_edit(dry, cues, source, &self.voicing, edit)?;
        self.dry_buffer = Some(output.edited_dry.clone());
        Ok(output)
    }

    /// Stages 3–5 buffer-in / buffer-out entry point.
    ///
    /// Reads mono dry audio from `dry_in`, executes only enabled post-dry stages
    /// (Stage 3 Mic -> Stage 4 Room -> Stage 5 Plugin Slot), and writes to `out_buf`.
    /// When all post-dry stages are bypassed, `out_buf` is bit-identical to `dry_in`.
    pub fn process_post_dry_buffer(
        &self,
        dry_in: &[f32],
        out_buf: &mut [f32],
    ) -> Result<PipelineStageSummary> {
        if dry_in.len() != out_buf.len() {
            return Err(format!(
                "Buffer length mismatch: dry_in has {} samples, out_buf has {} samples",
                dry_in.len(),
                out_buf.len()
            )
            .into());
        }
        if let Some((idx, &bad)) = dry_in.iter().enumerate().find(|(_, s)| !s.is_finite()) {
            return Err(format!(
                "Dry input buffer contains non-finite sample ({bad}) at index {idx}"
            )
            .into());
        }
        self.validate_current_post_dry()?;
        let mut cfg = self.post_dry.clone();
        cfg.rig.clamp_all();
        let rendered = run_post_dry_pipeline_fixed_block(
            dry_in,
            self.sample_rate,
            &cfg,
            &self.sources,
            &self.mics,
            &self.surfaces,
        );
        if rendered.samples.len() != out_buf.len() {
            return Err("Post-dry pipeline output length differed from input length".into());
        }
        out_buf.copy_from_slice(&rendered.samples);
        Ok(rendered.summary)
    }

    /// Stages 3–5 mono-in / stereo-out fixed-block entry point for stereo DAW plugin buses.
    ///
    /// When all post-dry stages are bypassed, both `out_left` and `out_right` are bit-identical
    /// to `dry_in`.
    pub fn process_post_dry_stereo_buffer(
        &self,
        dry_in: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<PipelineStageSummary> {
        if dry_in.len() != out_left.len() || dry_in.len() != out_right.len() {
            return Err(format!(
                "Stereo buffer length mismatch: dry_in={}, out_left={}, out_right={}",
                dry_in.len(),
                out_left.len(),
                out_right.len()
            )
            .into());
        }
        if let Some((idx, &bad)) = dry_in.iter().enumerate().find(|(_, s)| !s.is_finite()) {
            return Err(format!(
                "Dry input buffer contains non-finite sample ({bad}) at index {idx}"
            )
            .into());
        }
        self.validate_current_post_dry()?;
        let mut cfg = self.post_dry.clone();
        cfg.rig.clamp_all();
        let rendered = run_post_dry_pipeline_stereo(
            dry_in,
            self.sample_rate,
            &cfg,
            &self.sources,
            &self.mics,
            &self.surfaces,
            false,
        );
        let n = dry_in.len();
        if rendered.audio.left.len() < n || rendered.audio.right.len() < n {
            return Err("Post-dry stereo pipeline returned fewer frames than input".into());
        }
        out_left.copy_from_slice(&rendered.audio.left[..n]);
        out_right.copy_from_slice(&rendered.audio.right[..n]);
        Ok(rendered.summary)
    }

    /// Render Stages 3–5 from the engine's cached dry take into caller-supplied `out_buf`.
    pub fn process_cached_dry_into(&self, out_buf: &mut [f32]) -> Result<PipelineStageSummary> {
        let dry = self
            .dry_buffer
            .as_deref()
            .ok_or("No cached dry take available; run Stage 1 first")?;
        self.process_post_dry_buffer(dry, out_buf)
    }

    /// Execute the full five-stage pipeline (`Dry -> Surgical Edits -> Mic -> Room -> Plugin`)
    /// from `reference_mono` into `out_buf` in strict stage order.
    /// Original reference samples are never blended into `out_buf`.
    pub fn process_full_pipeline_buffer(
        &mut self,
        reference_mono: &[f32],
        region_edits: &[DryRegionEdit],
        out_buf: &mut [f32],
    ) -> Result<PipelineStageSummary> {
        if reference_mono.len() != out_buf.len() {
            return Err(format!(
                "Buffer length mismatch: reference_mono has {} samples, out_buf has {} samples",
                reference_mono.len(),
                out_buf.len()
            )
            .into());
        }
        self.regenerate_dry_from_reference(reference_mono)?;
        for edit in region_edits {
            self.apply_dry_region_edit(edit)?;
        }
        self.process_cached_dry_into(out_buf)
    }

    /// Capture serializable plugin parameter state (no UI layout fields).
    pub fn snapshot_state(&self) -> EngineStateSnapshot {
        let mut post_dry = self.post_dry.clone();
        post_dry.rig.clamp_all();
        EngineStateSnapshot {
            version: 1,
            voicing: self.voicing.clone(),
            post_dry,
        }
    }

    /// Restore validated plugin parameter state from a snapshot.
    pub fn apply_state(&mut self, mut state: EngineStateSnapshot) -> Result<()> {
        if state.version != 1 {
            return Err(format!("Unsupported engine state version {}", state.version).into());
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
            return Err("VoicingControls parameters must be finite".into());
        }
        if !state.post_dry.preamp_drive.is_finite() {
            return Err("Post-dry preamp_drive must be finite".into());
        }
        state.post_dry.plugin_slot.validate()?;
        state
            .post_dry
            .rig
            .validate(self.sources.len(), self.mics.len(), self.surfaces.len())?;
        state.post_dry.rig.clamp_all();
        state.post_dry.preamp_drive = state.post_dry.preamp_drive.clamp(0.0, 1.0);
        state.voicing.profile_guidance_strength =
            state.voicing.profile_guidance_strength.clamp(0.0, 1.0);
        self.voicing = state.voicing;
        self.post_dry = state.post_dry;
        Ok(())
    }

    pub fn export_state_json(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec(&self.snapshot_state())?)
    }

    pub fn import_state_json(&mut self, bytes: &[u8]) -> Result<()> {
        if bytes.len() > 2 * 1024 * 1024 {
            return Err("Engine state chunk exceeds 2 MiB limit".into());
        }
        let state: EngineStateSnapshot = serde_json::from_slice(bytes)?;
        self.apply_state(state)
    }
}

#[cfg(test)]
mod tests;
