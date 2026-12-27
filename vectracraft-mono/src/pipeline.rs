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

use crate::{
    capture, digest,
    region_edit::{self, DryRegionEdit, RegionEditOutput},
    reperform::{self, Performance, VoicingControls},
    studio_catalog::{
        mic_catalog, source_catalog, surface_catalog, MicEntry, Pattern, RoomPreset, SourceEntry,
        StudioRig, SurfaceEntry,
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

fn hash_f32_samples(samples: &[f32]) -> String {
    let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    digest::sha256(&bytes)
}

#[inline]
fn flush_subnormal_f64(x: f64) -> f64 {
    if x.is_finite() && x.abs() >= 1.0e-15 {
        x
    } else {
        0.0
    }
}

#[inline]
fn flush_subnormal_f32(x: f32) -> f32 {
    if x.is_finite() && x.abs() >= f32::MIN_POSITIVE {
        x
    } else {
        0.0
    }
}

fn sanitize_active_dry_input(dry_samples: &[f32]) -> std::borrow::Cow<'_, [f32]> {
    if dry_samples.iter().all(|s| s.is_finite()) {
        std::borrow::Cow::Borrowed(dry_samples)
    } else {
        std::borrow::Cow::Owned(
            dry_samples
                .iter()
                .map(|&s| {
                    if s.is_finite() && s.abs() >= 1.0e-15 {
                        s
                    } else {
                        0.0
                    }
                })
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
            w.write_sample(s)?;
        }
        Ok(())
    })
}

/// Write a 32-bit float mono WAV crash-safely via `craft_atomic::atomic_write`.
pub fn write_wav_f32_atomic(path: &Path, rate: u32, samples: &[f32]) -> Result<()> {
    write_wav_f32_atomic_with_hash(path, rate, samples).map(|_| ())
}

/// Write a 32-bit float stereo WAV crash-safely via `craft_atomic::atomic_write`.
pub fn write_wav_stereo_f32_atomic(
    path: &Path,
    rate: u32,
    audio: &capture::StereoAudio,
) -> Result<()> {
    check_valid_wav_rate(rate)?;
    check_finite_stereo(audio)?;
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    write_wav_buf_atomic(path, spec, audio.left.len() * 8 + 64, |w| {
        for (&l, &r) in audio.left.iter().zip(audio.right.iter()) {
            w.write_sample(l)?;
            w.write_sample(r)?;
        }
        Ok(())
    })
    .map(|_| ())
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

/// Execute Stages 3 (Optional Mic), 4 (Optional Room), and 5 (Optional Plugin Slot)
/// sequentially from the cached dry take using canonical physical capture timing and
/// dynamic un-truncated room decay tails (for offline rendering and export).
/// Any bypassed stage is a strict bit-identical pass-through.
pub fn run_post_dry_pipeline(
    dry_samples: &[f32],
    rate: u32,
    cfg: &PostDryPipelineConfig,
    sources: &[SourceEntry],
    mics: &[MicEntry],
    surfaces: &[SurfaceEntry],
) -> PipelineRenderOutput {
    run_post_dry_pipeline_with_options(
        dry_samples,
        rate,
        cfg,
        sources,
        mics,
        surfaces,
        crate::studio_catalog::Timing::Physical,
        true,
    )
}

/// Fixed-block auditioning/monitoring variant preserving exact `dry_samples.len()` and optional
/// sample-aligned direct timing so real-time audio callbacks never perform offline tail allocation.
pub fn run_post_dry_pipeline_fixed_block(
    dry_samples: &[f32],
    rate: u32,
    cfg: &PostDryPipelineConfig,
    sources: &[SourceEntry],
    mics: &[MicEntry],
    surfaces: &[SurfaceEntry],
) -> PipelineRenderOutput {
    run_post_dry_pipeline_with_options(
        dry_samples,
        rate,
        cfg,
        sources,
        mics,
        surfaces,
        crate::studio_catalog::Timing::AlignDirect,
        false,
    )
}

/// Execute Stages 3–5 with explicit timing mode (`Timing::Physical` vs `Timing::AlignDirect`)
/// and explicit tail preservation (`preserve_tail = true` for offline export, `false` for
/// fixed-block monitoring).
#[allow(clippy::too_many_arguments)]
pub fn run_post_dry_pipeline_with_options(
    dry_samples: &[f32],
    rate: u32,
    cfg: &PostDryPipelineConfig,
    sources: &[SourceEntry],
    mics: &[MicEntry],
    surfaces: &[SurfaceEntry],
    timing: crate::studio_catalog::Timing,
    preserve_tail: bool,
) -> PipelineRenderOutput {
    let dry_sha256 = hash_f32_samples(dry_samples);
    let mut bypassed_stages = Vec::new();

    // Stages 3 & 4: Optional Microphone + Optional Space/Room
    let eff_rate = rate.clamp(8_000, 384_000);
    let mut capture_tail_complete = true;
    let mut capture_tail_capped = false;
    let mut signal: Vec<f32> = if !cfg.mic_enabled && !cfg.room_enabled {
        bypassed_stages.push("microphone".into());
        bypassed_stages.push("space_room".into());
        dry_samples.to_vec()
    } else {
        let mut effective_rig = cfg.rig.clone();

        if !cfg.room_enabled {
            // Stage 3 ONLY: Apply microphone profile, polar pattern, distance, and 3D aim
            // with NO room walls/reflections (RoomPreset::Direct).
            bypassed_stages.push("space_room".into());
            effective_rig.room_preset = RoomPreset::Direct;
        }
        if !cfg.mic_enabled {
            // Stage 4 ONLY: Apply room size, 6-face materials, and free 3D source+mic geometry
            // using a strictly flat ideal omnidirectional pickup (zero mic capsule EQ coloration).
            bypassed_stages.push("microphone".into());
        }

        // Explicit all-disabled behavior: if every microphone slot is disabled (or empty),
        // produce clean silence rather than silently re-enabling an unmuted slot.
        if effective_rig.mics.iter().all(|m| !m.enabled) {
            bypassed_stages.push("all_mics_disabled".into());
            vec![0.0_f32; dry_samples.len()]
        } else if dry_samples.is_empty() {
            Vec::new()
        } else {
            effective_rig.clamp_all();
            if !cfg.room_enabled {
                effective_rig.room_preset = RoomPreset::Direct;
            }
            if !cfg.mic_enabled {
                for slot in &mut effective_rig.mics {
                    slot.pattern_override = Some(Pattern::Omni);
                }
            }
            let active_indices: Vec<usize> = effective_rig
                .mics
                .iter()
                .enumerate()
                .filter(|(_, m)| m.enabled)
                .map(|(i, _)| i)
                .collect();
            let clean_dry = sanitize_active_dry_input(dry_samples);
            let eff_preamp = if cfg.mic_enabled && cfg.preamp_drive.is_finite() {
                cfg.preamp_drive.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut per_mic_outputs: Vec<Vec<f32>> = Vec::with_capacity(active_indices.len());
            for &mi in &active_indices {
                let mut slot_rig = effective_rig.clone();
                slot_rig.selected_mic = mi;
                let (rendered, status) = capture::render_studio_rig_with_timing_and_status(
                    &clean_dry,
                    eff_rate,
                    &slot_rig,
                    sources,
                    mics,
                    surfaces,
                    timing,
                    cfg.mic_enabled,
                    eff_preamp,
                    preserve_tail,
                );
                capture_tail_complete &= status.tail_complete;
                capture_tail_capped |= status.tail_capped;
                per_mic_outputs.push(rendered);
            }
            let out_len = if preserve_tail {
                per_mic_outputs
                    .iter()
                    .map(Vec::len)
                    .max()
                    .unwrap_or(dry_samples.len())
            } else {
                dry_samples.len()
            };
            let mut mixed = vec![0.0_f32; out_len];
            let inv_count = 1.0 / (per_mic_outputs.len().max(1) as f32);
            for rendered in per_mic_outputs {
                for (dst, &v) in mixed.iter_mut().zip(rendered.iter()) {
                    if v.is_finite() {
                        *dst = flush_subnormal_f32(*dst + v * inv_count);
                    }
                }
            }
            mixed
        }
    };

    // Stage 5: Optional Plugin / Processing Slot (before final output)
    let plugin_active = cfg.plugin_slot.enabled && cfg.plugin_slot.plugin_id != PluginId::None;
    let (plugin_tail_complete, plugin_tail_capped) = if !plugin_active {
        bypassed_stages.push("plugin_slot".into());
        (true, false)
    } else {
        apply_plugin_slot_with_tail(&mut signal, rate, &cfg.plugin_slot, preserve_tail)
    };
    let tail_complete = capture_tail_complete && plugin_tail_complete;
    let tail_capped = capture_tail_capped || plugin_tail_capped;

    let output_sha256 = hash_f32_samples(&signal);
    let bit_identical_to_dry = signal == dry_samples;

    PipelineRenderOutput {
        samples: signal,
        summary: PipelineStageSummary {
            dry_sha256,
            output_sha256,
            mic_stage_active: cfg.mic_enabled,
            room_stage_active: cfg.room_enabled,
            plugin_slot_active: plugin_active,
            active_plugin: if plugin_active {
                cfg.plugin_slot.plugin_id
            } else {
                PluginId::None
            },
            bypassed_stages,
            bit_identical_to_dry,
            original_audio_opened: false,
            tail_complete,
            tail_capped,
        },
        hdr_telemetry: None,
    }
}

/// Complete studio-delivery stereo pipeline result with ITU-R BS.1770-4 loudness
/// and 4× oversampled true-peak metering.
pub struct StereoPipelineOutput {
    pub audio: capture::StereoAudio,
    pub loudness: crate::acoustics_physics::LoudnessMetrics,
    pub summary: PipelineStageSummary,
}

/// Execute Stages 3, 4, and 5 in true stereo with constant-power multi-mic spatial panning
/// (preserving physical inter-mic arrival time differences relative to the closest mic),
/// decorrelated stereo Householder FDN late reverberation, optional un-truncated full room
/// tail preservation (`preserve_tail = true` for offline studio WAV export), and ITU-R BS.1770-4
/// loudness + 4× true-peak metering.
pub fn run_post_dry_pipeline_stereo(
    dry_samples: &[f32],
    rate: u32,
    cfg: &PostDryPipelineConfig,
    sources: &[SourceEntry],
    mics: &[MicEntry],
    surfaces: &[SurfaceEntry],
    preserve_tail: bool,
) -> StereoPipelineOutput {
    let dry_sha256 = hash_f32_samples(dry_samples);
    let mut bypassed_stages = Vec::new();

    let eff_rate = rate.clamp(8_000, 384_000);
    let mut capture_tail_complete = true;
    let mut capture_tail_capped = false;
    let mut stereo = if !cfg.mic_enabled && !cfg.room_enabled {
        bypassed_stages.push("microphone".into());
        bypassed_stages.push("space_room".into());
        capture::StereoAudio {
            left: dry_samples.to_vec(),
            right: dry_samples.to_vec(),
        }
    } else {
        let mut effective_rig = cfg.rig.clone();
        if !cfg.room_enabled {
            bypassed_stages.push("space_room".into());
            effective_rig.room_preset = RoomPreset::Direct;
        }
        if !cfg.mic_enabled {
            bypassed_stages.push("microphone".into());
        }
        let eff_preamp = if cfg.mic_enabled && cfg.preamp_drive.is_finite() {
            cfg.preamp_drive.clamp(0.0, 1.0)
        } else {
            0.0
        };

        if effective_rig.mics.iter().all(|m| !m.enabled) {
            bypassed_stages.push("all_mics_disabled".into());
            capture::StereoAudio {
                left: vec![0.0_f32; dry_samples.len()],
                right: vec![0.0_f32; dry_samples.len()],
            }
        } else if dry_samples.is_empty() {
            capture::StereoAudio {
                left: Vec::new(),
                right: Vec::new(),
            }
        } else {
            effective_rig.clamp_all();
            if !cfg.room_enabled {
                effective_rig.room_preset = RoomPreset::Direct;
            }
            if !cfg.mic_enabled {
                for slot in &mut effective_rig.mics {
                    slot.pattern_override = Some(Pattern::Omni);
                }
            }
            let active_indices: Vec<usize> = effective_rig
                .mics
                .iter()
                .enumerate()
                .filter(|(_, m)| m.enabled)
                .map(|(i, _)| i)
                .collect();
            let clean_dry = sanitize_active_dry_input(dry_samples);

            if active_indices.len() == 1 {
                let mut slot_rig = effective_rig.clone();
                slot_rig.selected_mic = active_indices[0];
                let (st, status) = capture::render_studio_rig_stereo_with_options_and_status(
                    &clean_dry,
                    eff_rate,
                    &slot_rig,
                    sources,
                    mics,
                    surfaces,
                    cfg.mic_enabled,
                    eff_preamp,
                    preserve_tail,
                );
                capture_tail_complete &= status.tail_complete;
                capture_tail_capped |= status.tail_capped;
                st
            } else {
                let indices = active_indices;
                // Multi-mic stereo array: preserve physical inter-mic arrival delay relative to
                // closest mic and apply constant-power stereo panning from each mic's lateral X offset.
                let c = crate::studio_catalog::speed_of_sound_celsius(f64::from(
                    effective_rig.temperature_c,
                ))
                .max(200.0);
                let fs = f64::from(eff_rate);
                let mut per_mic = Vec::with_capacity(indices.len());
                let mut min_dist = f64::INFINITY;
                for &mi in &indices {
                    let off = effective_rig.mics[mi].offset_m;
                    let dist = (f64::from(off[0]).powi(2)
                        + f64::from(off[1]).powi(2)
                        + f64::from(off[2]).powi(2))
                    .sqrt()
                    .clamp(0.20, 80.0);
                    min_dist = min_dist.min(dist);
                    let mut slot_rig = effective_rig.clone();
                    slot_rig.selected_mic = mi;
                    let (st, status) = capture::render_studio_rig_stereo_with_options_and_status(
                        &clean_dry,
                        eff_rate,
                        &slot_rig,
                        sources,
                        mics,
                        surfaces,
                        cfg.mic_enabled,
                        eff_preamp,
                        preserve_tail,
                    );
                    capture_tail_complete &= status.tail_complete;
                    capture_tail_capped |= status.tail_capped;
                    let safe_x = if off[0].is_finite() {
                        f64::from(off[0])
                    } else {
                        0.0
                    };
                    per_mic.push((mi, dist, safe_x, st));
                }
                // When preserve_tail is true, render_studio_rig_stereo_with_options already applies
                // absolute Timing::Physical propagation (dist / c) for each mic slot; adding ITD again
                // would double inter-mic separation (Audit R16). Only apply relative ITD when aligned.
                let max_len = per_mic
                    .iter()
                    .map(|(_, d, _, st)| {
                        let itd = if preserve_tail {
                            0
                        } else {
                            (((*d - min_dist).clamp(0.0, 80.0) / c) * fs).round() as usize
                        };
                        st.left.len().saturating_add(itd)
                    })
                    .max()
                    .unwrap_or(dry_samples.len());
                let mut mix_l = vec![0.0_f32; max_len];
                let mut mix_r = vec![0.0_f32; max_len];
                let norm_scale = 1.0 / (per_mic.len().max(1) as f64).sqrt();
                let max_abs_x = per_mic
                    .iter()
                    .map(|(_, _, x, _)| x.abs())
                    .fold(0.25_f64, f64::max);

                for (_, dist, x_m, st) in per_mic {
                    let safe_x = if x_m.is_finite() { x_m } else { 0.0 };
                    let pan = (safe_x / max_abs_x).clamp(-1.0, 1.0); // -1 = left, +1 = right
                    let angle = (pan + 1.0) * 0.25 * std::f64::consts::PI; // [0, pi/2]
                    let gl = (angle.cos() * norm_scale) as f32;
                    let gr = (angle.sin() * norm_scale) as f32;
                    let itd_samp = if preserve_tail {
                        0
                    } else {
                        (((dist - min_dist).clamp(0.0, 80.0) / c) * fs).round() as usize
                    };
                    for i in 0..st.left.len().min(st.right.len()) {
                        let dst = i + itd_samp;
                        if dst < max_len {
                            let l_val = if st.left[i].is_finite() {
                                st.left[i]
                            } else {
                                0.0
                            };
                            let r_val = if st.right[i].is_finite() {
                                st.right[i]
                            } else {
                                0.0
                            };
                            mix_l[dst] = flush_subnormal_f32(mix_l[dst] + l_val * gl);
                            mix_r[dst] = flush_subnormal_f32(mix_r[dst] + r_val * gr);
                        }
                    }
                }
                capture::StereoAudio {
                    left: mix_l,
                    right: mix_r,
                }
            }
        }
    };

    let plugin_active = cfg.plugin_slot.enabled && cfg.plugin_slot.plugin_id != PluginId::None;
    let (plugin_tail_complete, plugin_tail_capped) = if !plugin_active {
        bypassed_stages.push("plugin_slot".into());
        (true, false)
    } else {
        apply_plugin_slot_stereo_with_tail(
            &mut stereo.left,
            &mut stereo.right,
            eff_rate,
            &cfg.plugin_slot,
            preserve_tail,
        )
    };
    let tail_complete = capture_tail_complete && plugin_tail_complete;
    let tail_capped = capture_tail_capped || plugin_tail_capped;

    let loudness =
        crate::acoustics_physics::measure_loudness_bs1770(&[&stereo.left, &stereo.right], eff_rate);
    let mut interleave = Vec::with_capacity(stereo.left.len() * 2);
    for (&l, &r) in stereo.left.iter().zip(stereo.right.iter()) {
        interleave.push(l);
        interleave.push(r);
    }
    let output_sha256 = hash_f32_samples(&interleave);
    let bit_identical_to_dry = stereo.left == dry_samples && stereo.right == dry_samples;

    StereoPipelineOutput {
        audio: stereo,
        loudness,
        summary: PipelineStageSummary {
            dry_sha256,
            output_sha256,
            mic_stage_active: cfg.mic_enabled,
            room_stage_active: cfg.room_enabled,
            plugin_slot_active: plugin_active,
            active_plugin: if plugin_active {
                cfg.plugin_slot.plugin_id
            } else {
                PluginId::None
            },
            bypassed_stages,
            bit_identical_to_dry,
            original_audio_opened: false,
            tail_complete,
            tail_capped,
        },
    }
}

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
    let a = 10.0_f64.powf(gain_db / 40.0);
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
        *s = y0 as f32;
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
    let a = 10.0_f64.powf(gain_db / 40.0);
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
        *s = y0 as f32;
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
        buf.push(y0 as f32);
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

fn apply_plugin_slot_with_tail(
    buf: &mut Vec<f32>,
    rate: u32,
    slot: &PluginSlotConfig,
    preserve_tail: bool,
) -> (bool, bool) {
    if preserve_tail && slot.plugin_id == PluginId::GentleEq {
        let fs = f64::from(rate.clamp(8_000, 384_000));
        let low = if slot.eq_low_db.is_finite() {
            slot.eq_low_db.clamp(-6.0, 6.0)
        } else {
            0.0
        };
        let high = if slot.eq_high_db.is_finite() {
            slot.eq_high_db.clamp(-6.0, 6.0)
        } else {
            0.0
        };
        let (c1, cap1) = apply_biquad_shelf_with_tail(buf, fs, 160.0, low, false, true);
        let (c2, cap2) = apply_biquad_shelf_with_tail(buf, fs, 4500.0, high, true, true);
        return (c1 && c2, cap1 || cap2);
    }
    apply_plugin_slot(buf, rate, slot);
    (true, false)
}

fn apply_plugin_slot_stereo_with_tail(
    left: &mut Vec<f32>,
    right: &mut Vec<f32>,
    rate: u32,
    slot: &PluginSlotConfig,
    preserve_tail: bool,
) -> (bool, bool) {
    if preserve_tail && slot.plugin_id == PluginId::GentleEq {
        let (cl, cap_l) = apply_plugin_slot_with_tail(left, rate, slot, true);
        let (cr, cap_r) = apply_plugin_slot_with_tail(right, rate, slot, true);
        let max_len = left.len().max(right.len());
        left.resize(max_len, 0.0);
        right.resize(max_len, 0.0);
        return (cl && cr, cap_l || cap_r);
    }
    apply_plugin_slot_stereo(left, right, rate, slot);
    (true, false)
}

fn apply_plugin_slot_stereo(
    left: &mut [f32],
    right: &mut [f32],
    rate: u32,
    slot: &PluginSlotConfig,
) {
    if slot.plugin_id == PluginId::PhaseLimiter {
        let fs = f64::from(rate.clamp(8_000, 384_000));
        let amount = if slot.amount.is_finite() {
            slot.amount.clamp(0.0, 1.0)
        } else {
            0.45
        };
        let ceiling_db = if slot.ceiling_dbfs.is_finite() {
            slot.ceiling_dbfs.clamp(-6.0, -0.1)
        } else {
            -1.0
        };
        let ceiling = 10.0_f64.powf(ceiling_db / 20.0);
        let drive = 10.0_f64.powf((3.5 * amount) / 20.0);
        let n = left.len().min(right.len());
        for s in &mut left[n..] {
            *s = if s.is_finite() {
                flush_subnormal_f64((f64::from(*s) * drive).clamp(-ceiling, ceiling)) as f32
            } else {
                0.0
            };
        }
        for s in &mut right[n..] {
            *s = if s.is_finite() {
                flush_subnormal_f64((f64::from(*s) * drive).clamp(-ceiling, ceiling)) as f32
            } else {
                0.0
            };
        }
        if n == 0 {
            return;
        }
        let lookahead = ((0.003 * fs).round() as usize).clamp(16, 1152);

        let driven_l: Vec<f64> = left[..n]
            .iter()
            .map(|&s| {
                if s.is_finite() {
                    flush_subnormal_f64(f64::from(s) * drive)
                } else {
                    0.0
                }
            })
            .collect();
        let driven_r: Vec<f64> = right[..n]
            .iter()
            .map(|&s| {
                if s.is_finite() {
                    flush_subnormal_f64(f64::from(s) * drive)
                } else {
                    0.0
                }
            })
            .collect();
        let phases = [
            crate::acoustics_physics::sinc8_weights_phase(0.25),
            crate::acoustics_physics::sinc8_weights_phase(0.50),
            crate::acoustics_physics::sinc8_weights_phase(0.75),
        ];
        let mut tp_env = vec![0.0_f64; n];
        for i in 0..n {
            let mut pk = driven_l[i].abs().max(driven_r[i].abs());
            if i >= 3 && i + 4 < n {
                for w in &phases {
                    let mut yl = 0.0_f64;
                    let mut yr = 0.0_f64;
                    for (t, &wt) in w.iter().enumerate() {
                        yl += driven_l[i + t - 3] * wt;
                        yr += driven_r[i + t - 3] * wt;
                    }
                    pk = pk.max(yl.abs()).max(yr.abs());
                }
            }
            tp_env[i] = pk;
        }
        let mut gain_curve = vec![1.0_f64; n];
        for i in 0..n {
            let end = (i + lookahead).min(n);
            let mut local_peak = 0.0_f64;
            for &v in &tp_env[i..end] {
                local_peak = local_peak.max(v);
            }
            if local_peak > ceiling {
                gain_curve[i] = ceiling / local_peak;
            }
        }
        let rel = (-1.0 / (0.060 * fs)).exp();
        let mut g = 1.0_f64;
        for i in 0..n {
            if gain_curve[i] < g {
                g = gain_curve[i];
            } else {
                g = rel * g + (1.0 - rel) * gain_curve[i];
                if (1.0 - g).abs() < 1.0e-15 && (1.0 - gain_curve[i]).abs() < 1.0e-15 {
                    g = 1.0;
                }
            }
            left[i] = flush_subnormal_f64((driven_l[i] * g).clamp(-ceiling, ceiling)) as f32;
            right[i] = flush_subnormal_f64((driven_r[i] * g).clamp(-ceiling, ceiling)) as f32;
        }
        return;
    }
    apply_plugin_slot(left, rate, slot);
    apply_plugin_slot(right, rate, slot);
}

fn apply_plugin_slot(buf: &mut [f32], rate: u32, slot: &PluginSlotConfig) {
    let fs = f64::from(rate.clamp(8_000, 384_000));
    let amount = if slot.amount.is_finite() {
        slot.amount.clamp(0.0, 1.0)
    } else {
        0.45
    };
    match slot.plugin_id {
        PluginId::None => {}
        PluginId::GentleEq => {
            let low = if slot.eq_low_db.is_finite() {
                slot.eq_low_db.clamp(-6.0, 6.0)
            } else {
                0.0
            };
            let high = if slot.eq_high_db.is_finite() {
                slot.eq_high_db.clamp(-6.0, 6.0)
            } else {
                0.0
            };
            apply_biquad_shelf(buf, fs, 160.0, low, false);
            apply_biquad_shelf(buf, fs, 4500.0, high, true);
        }
        PluginId::SoftDynamics => {
            // Smooth RMS feed-forward soft compressor (ratio ~2:1 to 3.5:1)
            let thresh = 10.0_f64.powf((-20.0 + (1.0 - amount) * 8.0) / 20.0);
            let ratio = 1.5 + 2.0 * amount;
            let atk = (-1.0 / (0.012 * fs)).exp();
            let rel = (-1.0 / (0.120 * fs)).exp();
            let mut env = 0.0_f64;
            let makeup = 1.0 + 0.18 * amount;
            for s in buf.iter_mut() {
                let sample = if s.is_finite() {
                    flush_subnormal_f64(f64::from(*s))
                } else {
                    0.0
                };
                let x = sample.abs();
                env = if x > env {
                    atk * env + (1.0 - atk) * x
                } else {
                    rel * env + (1.0 - rel) * x
                };
                env = flush_subnormal_f64(env);
                let g = if env > thresh {
                    let over = env / thresh;
                    over.powf(1.0 / ratio - 1.0)
                } else {
                    1.0
                };
                *s = flush_subnormal_f64((sample * g * makeup).clamp(-0.98, 0.98)) as f32;
            }
        }
        PluginId::NoiseControl => {
            // Smooth downward expander below noise threshold to gently clean quiet pauses
            let thresh = 10.0_f64.powf((-54.0 + amount * 14.0) / 20.0);
            let floor_gain = (1.0 - 0.85 * amount).clamp(0.1, 1.0);
            let atk = (-1.0 / (0.005 * fs)).exp();
            let rel = (-1.0 / (0.080 * fs)).exp();
            let mut env = 0.0_f64;
            for s in buf.iter_mut() {
                let sample = if s.is_finite() {
                    flush_subnormal_f64(f64::from(*s))
                } else {
                    0.0
                };
                let x = sample.abs();
                env = if x > env {
                    atk * env + (1.0 - atk) * x
                } else {
                    rel * env + (1.0 - rel) * x
                };
                env = flush_subnormal_f64(env);
                let g = if env >= thresh {
                    1.0
                } else {
                    let t = (env / thresh.max(1e-9)).clamp(0.0, 1.0);
                    floor_gain + (1.0 - floor_gain) * t * t
                };
                *s = flush_subnormal_f64(sample * g) as f32;
            }
        }
        PluginId::PhaseLimiter => {
            // Lookahead 4× oversampled true-peak limiter (catches ITU-R BS.1770-4 inter-sample peaks)
            let ceiling_db = if slot.ceiling_dbfs.is_finite() {
                slot.ceiling_dbfs.clamp(-6.0, -0.1)
            } else {
                -1.0
            };
            let ceiling = 10.0_f64.powf(ceiling_db / 20.0);
            let drive = 10.0_f64.powf((3.5 * amount) / 20.0);
            let lookahead = ((0.003 * fs).round() as usize).clamp(16, 1152);
            let n = buf.len();
            if n == 0 {
                return;
            }
            let driven: Vec<f64> = buf
                .iter()
                .map(|&s| {
                    if s.is_finite() {
                        flush_subnormal_f64(f64::from(s) * drive)
                    } else {
                        0.0
                    }
                })
                .collect();
            let phases = [
                crate::acoustics_physics::sinc8_weights_phase(0.25),
                crate::acoustics_physics::sinc8_weights_phase(0.50),
                crate::acoustics_physics::sinc8_weights_phase(0.75),
            ];
            let mut tp_env = vec![0.0_f64; n];
            for i in 0..n {
                let mut pk = driven[i].abs();
                if i >= 3 && i + 4 < n {
                    for w in &phases {
                        let mut y = 0.0_f64;
                        for (t, &wt) in w.iter().enumerate() {
                            y += driven[i + t - 3] * wt;
                        }
                        pk = pk.max(y.abs());
                    }
                }
                tp_env[i] = pk;
            }

            let mut gain_curve = vec![1.0_f64; n];
            for i in 0..n {
                let end = (i + lookahead).min(n);
                let mut local_peak = 0.0_f64;
                for &v in &tp_env[i..end] {
                    local_peak = local_peak.max(v);
                }
                if local_peak > ceiling {
                    gain_curve[i] = ceiling / local_peak;
                }
            }
            // Smooth gain release so true-peak limiting stays transparent and click-free
            let rel = (-1.0 / (0.060 * fs)).exp();
            let mut g = 1.0_f64;
            for i in 0..n {
                if gain_curve[i] < g {
                    g = gain_curve[i];
                } else {
                    g = rel * g + (1.0 - rel) * gain_curve[i];
                    if (1.0 - g).abs() < 1.0e-15 && (1.0 - gain_curve[i]).abs() < 1.0e-15 {
                        g = 1.0;
                    }
                }
                buf[i] = flush_subnormal_f64((driven[i] * g).clamp(-ceiling, ceiling)) as f32;
            }
        }
    }
}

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
mod tests {
    use super::*;
    use crate::studio_catalog::{mic_catalog, source_catalog, surface_catalog};
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_WAV_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempWavGuard(std::path::PathBuf);

    impl TempWavGuard {
        fn new(tag: &str) -> Self {
            let seq = TEST_WAV_SEQ.fetch_add(1, Ordering::Relaxed);
            Self(std::env::temp_dir().join(format!(
                "vectracraft-{tag}-{}-{seq}.wav",
                std::process::id()
            )))
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempWavGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[test]
    fn post_dry_pipeline_stages_are_off_by_default_and_independently_bypassable() {
        let sources = source_catalog();
        let mics = mic_catalog();
        let surfaces = surface_catalog();
        let rate = 48_000_u32;
        let dry: Vec<f32> = (0..4800)
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                (0.45 * (TAU * 330.0 * t).sin() + 0.15 * (TAU * 990.0 * t).sin()) as f32
            })
            .collect();

        // 1. Default config (Mic OFF, Room OFF, Plugin OFF) -> BIT-IDENTICAL to dry take!
        let def_cfg = PostDryPipelineConfig::default();
        assert!(!def_cfg.mic_enabled);
        assert!(!def_cfg.room_enabled);
        assert!(!def_cfg.plugin_slot.enabled);
        let out_def = run_post_dry_pipeline(&dry, rate, &def_cfg, &sources, &mics, &surfaces);
        assert!(out_def.summary.bit_identical_to_dry);
        assert_eq!(out_def.samples, dry);

        // 2. Stage 3 ONLY (Mic ON, Room OFF) alters signal
        let mut mic_only = def_cfg.clone();
        mic_only.mic_enabled = true;
        let out_mic = run_post_dry_pipeline(&dry, rate, &mic_only, &sources, &mics, &surfaces);
        assert!(out_mic.summary.mic_stage_active);
        assert!(!out_mic.summary.room_stage_active);
        assert_ne!(out_mic.samples, dry);

        // 3. Stage 4 ONLY (Mic OFF, Room ON: 10x10x10 padded room) alters signal independently
        let mut room_only = def_cfg.clone();
        room_only.room_enabled = true;
        let out_room = run_post_dry_pipeline(&dry, rate, &room_only, &sources, &mics, &surfaces);
        assert!(!out_room.summary.mic_stage_active);
        assert!(out_room.summary.room_stage_active);
        assert_ne!(out_room.samples, dry);
        assert_ne!(out_room.samples, out_mic.samples);

        // 4. Stage 5 ONLY (PhaseLimiter ON, Mic/Room OFF) respects ceiling
        let mut plug_only = def_cfg.clone();
        plug_only.plugin_slot.enabled = true;
        plug_only.plugin_slot.plugin_id = PluginId::PhaseLimiter;
        plug_only.plugin_slot.amount = 0.8;
        plug_only.plugin_slot.ceiling_dbfs = -3.0;
        let out_plug = run_post_dry_pipeline(&dry, rate, &plug_only, &sources, &mics, &surfaces);
        assert!(out_plug.summary.plugin_slot_active);
        let peak = out_plug
            .samples
            .iter()
            .fold(0.0_f32, |m, &v| m.max(v.abs()));
        let ceiling_lin = 10.0_f32.powf(-3.0 / 20.0);
        assert!(
            peak <= ceiling_lin + 1e-4,
            "limiter peak {peak} exceeded ceiling {ceiling_lin}"
        );

        // 5. Verify craft-atomic crash-safe WAV write produces readable WAV with no temp residue
        let tmp = TempWavGuard::new("atomic-test");
        write_wav_f32_atomic(tmp.path(), rate, &out_plug.samples).expect("atomic wav write");
        let reader = hound::WavReader::open(tmp.path()).expect("read back atomic wav");
        assert_eq!(reader.len() as usize, dry.len());
    }

    #[test]
    fn mic_bypass_with_room_enabled_has_zero_mic_eq_coloration() {
        let sources = source_catalog();
        let mics = mic_catalog();
        let surfaces = surface_catalog();
        let rate = 48_000_u32;
        let dry: Vec<f32> = (0..4800)
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                (0.35 * (TAU * 40.0 * t).sin() + 0.35 * (TAU * 9000.0 * t).sin()) as f32
            })
            .collect();

        // Compare two different colored mic catalog entries with Stage 3 bypassed and Stage 4 enabled:
        // both MUST produce bit-identical flat omni room-only output regardless of catalog_index.
        let mut cfg_a = PostDryPipelineConfig {
            mic_enabled: false,
            room_enabled: true,
            ..Default::default()
        };
        cfg_a.rig.mics[0].catalog_index = 0; // SM7B dynamic
        let out_a = run_post_dry_pipeline(&dry, rate, &cfg_a, &sources, &mics, &surfaces);

        let mut cfg_b = cfg_a.clone();
        cfg_b.rig.mics[0].catalog_index = mics.len().saturating_sub(1);
        let out_b = run_post_dry_pipeline(&dry, rate, &cfg_b, &sources, &mics, &surfaces);

        assert_eq!(
            out_a.samples, out_b.samples,
            "room-only render with bypassed mic must not depend on mic catalog EQ"
        );

        // Also match direct 6-band omni room rendering with canonical physical timing & tail.
        let mut omni_rig = cfg_a.rig.clone();
        omni_rig.mics[0].pattern_override = Some(Pattern::Omni);
        let expected = capture::render_studio_rig_with_tail(
            &dry, rate, &omni_rig, &sources, &mics, &surfaces, false,
        );
        assert_eq!(out_a.samples, expected);
    }

    #[test]
    fn gentle_eq_at_zero_db_is_bit_identical_pass_through() {
        let sources = source_catalog();
        let mics = mic_catalog();
        let surfaces = surface_catalog();
        let rate = 48_000_u32;
        let dry: Vec<f32> = (0..2400)
            .map(|i| (0.4 * (TAU * 440.0 * i as f64 / f64::from(rate)).sin()) as f32)
            .collect();

        let mut cfg = PostDryPipelineConfig::default();
        cfg.plugin_slot.enabled = true;
        cfg.plugin_slot.plugin_id = PluginId::GentleEq;
        cfg.plugin_slot.eq_low_db = 0.0;
        cfg.plugin_slot.eq_high_db = 0.0;
        cfg.plugin_slot.amount = 1.0;

        let out = run_post_dry_pipeline(&dry, rate, &cfg, &sources, &mics, &surfaces);
        assert!(
            out.summary.bit_identical_to_dry,
            "GentleEq at 0.0 / 0.0 dB must not apply a hidden boost"
        );
        assert_eq!(out.samples, dry);
    }

    #[test]
    fn write_wav_f32_atomic_rejects_non_finite_samples() {
        let tmp = TempWavGuard::new("nan-test");
        assert!(write_wav_f32_atomic(tmp.path(), 48_000, &[0.0, f32::NAN, 0.1]).is_err());
        assert!(write_wav_f32_atomic(tmp.path(), 48_000, &[0.0, f32::INFINITY, 0.1]).is_err());
        assert!(
            !tmp.path().exists(),
            "failed non-finite WAV write must not leave a file behind"
        );
    }

    #[test]
    fn write_wav_atomic_with_hash_matches_written_file_without_reread() {
        let samples = [0.0_f32, 0.25, -0.25, 0.5];
        let tmp_f32 = TempWavGuard::new("hash-f32");
        let receipt_f32 = write_wav_f32_atomic_with_hash(tmp_f32.path(), 48_000, &samples).unwrap();
        let disk_f32 = std::fs::read(tmp_f32.path()).unwrap();
        assert_eq!(receipt_f32.bytes, disk_f32.len() as u64);
        assert_eq!(receipt_f32.sha256, digest::sha256(&disk_f32));

        let tmp_i24 = TempWavGuard::new("hash-i24");
        let receipt_i24 =
            write_wav_i24_tpdf_atomic_with_hash(tmp_i24.path(), 48_000, &samples).unwrap();
        let disk_i24 = std::fs::read(tmp_i24.path()).unwrap();
        assert_eq!(receipt_i24.bytes, disk_i24.len() as u64);
        assert_eq!(receipt_i24.sha256, digest::sha256(&disk_i24));
    }

    #[test]
    fn audio_pipeline_engine_buffer_in_out_preserves_order_and_bypass_identity() {
        let rate = 48_000_u32;
        let dry: Vec<f32> = (0..4800)
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                (0.4 * (TAU * 330.0 * t).sin() + 0.12 * (TAU * 660.0 * t).sin()) as f32
            })
            .collect();

        let mut engine = AudioPipelineEngine::new(rate).expect("engine init");
        assert_eq!(engine.sample_rate(), rate);

        // Default state: all post-dry stages bypassed -> bit-identical pass-through
        let mut out_bypass = vec![0.0_f32; dry.len()];
        let summary_bypass = engine
            .process_post_dry_buffer(&dry, &mut out_bypass)
            .expect("bypass render");
        assert!(summary_bypass.bit_identical_to_dry);
        assert!(!summary_bypass.original_audio_opened);
        assert_eq!(out_bypass, dry);

        // Enable Stage 3 Mic only -> alters signal cleanly without Room or Plugin
        engine.post_dry_config_mut().mic_enabled = true;
        let mut out_mic = vec![0.0_f32; dry.len()];
        let summary_mic = engine
            .process_post_dry_buffer(&dry, &mut out_mic)
            .expect("mic render");
        assert!(summary_mic.mic_stage_active);
        assert!(!summary_mic.room_stage_active);
        assert!(!summary_mic.plugin_slot_active);
        assert_ne!(out_mic, dry);

        // State chunk round-trip (DAW preset save/recall)
        let chunk = engine.export_state_json().expect("export state");
        let mut restored = AudioPipelineEngine::new(rate).expect("restored engine");
        restored.import_state_json(&chunk).expect("import state");
        assert_eq!(restored.snapshot_state(), engine.snapshot_state());

        let mut out_restored = vec![0.0_f32; dry.len()];
        restored
            .process_post_dry_buffer(&dry, &mut out_restored)
            .expect("restored render");
        assert_eq!(out_restored, out_mic);
    }

    #[test]
    fn audio_pipeline_engine_rejects_mismatched_buffers_and_non_finite_input() {
        let mut engine = AudioPipelineEngine::new(48_000).expect("engine init");
        let mut short_out = vec![0.0_f32; 4];
        assert!(engine
            .process_post_dry_buffer(&[0.0; 8], &mut short_out)
            .is_err());
        assert!(engine
            .process_post_dry_buffer(&[0.0, f32::NAN, 0.1, 0.2], &mut short_out)
            .is_err());
        assert!(engine.prepare(200).is_err());
    }

    #[test]
    fn stereo_full_tail_preamp_and_24bit_export_preserve_invariants() {
        let sources = source_catalog();
        let mics = mic_catalog();
        let surfaces = surface_catalog();
        let rate = 48_000_u32;
        let dry: Vec<f32> = (0..4800)
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                let env = (-t * 10.0).exp();
                (env * 0.45 * (TAU * 330.0 * t).sin()) as f32
            })
            .collect();

        // Bypassed stereo matches dry bit-for-bit on both L & R
        let mut cfg = PostDryPipelineConfig::default();
        let bypass_st =
            run_post_dry_pipeline_stereo(&dry, rate, &cfg, &sources, &mics, &surfaces, true);
        assert!(bypass_st.summary.bit_identical_to_dry);
        assert_eq!(bypass_st.audio.left, dry);
        assert_eq!(bypass_st.audio.right, dry);

        // Enabled live room + mic + preamp + full tail produces decorrelated stereo > dry.len()
        cfg.mic_enabled = true;
        cfg.room_enabled = true;
        cfg.preamp_drive = 0.55;
        cfg.rig.apply_preset(RoomPreset::Medium);
        cfg.plugin_slot.enabled = true;
        cfg.plugin_slot.plugin_id = PluginId::PhaseLimiter;
        cfg.plugin_slot.ceiling_dbfs = -1.0;

        let out_st =
            run_post_dry_pipeline_stereo(&dry, rate, &cfg, &sources, &mics, &surfaces, true);
        assert!(
            out_st.audio.left.len() > dry.len(),
            "preserve_tail must retain full room decay tail"
        );
        assert_eq!(out_st.audio.left.len(), out_st.audio.right.len());
        assert_ne!(
            out_st.audio.left, out_st.audio.right,
            "stereo room FDN must decorrelate L vs R"
        );
        assert!(
            out_st.loudness.true_peak_dbtp <= -0.8,
            "4x true-peak limiter should hold ceiling"
        );

        // Crash-safe 24-bit TPDF stereo WAV export round-trip
        let tmp = TempWavGuard::new("stereo24");
        write_wav_stereo_i24_tpdf_atomic(tmp.path(), rate, &out_st.audio)
            .expect("24-bit stereo WAV");
        let reader = hound::WavReader::open(tmp.path()).expect("read 24-bit stereo WAV");
        assert_eq!(reader.spec().channels, 2);
        assert_eq!(reader.spec().bits_per_sample, 24);
    }

    #[test]
    fn malformed_rig_is_rejected_and_all_disabled_mics_output_explicit_silence() {
        let sources = source_catalog();
        let mics = mic_catalog();
        let surfaces = surface_catalog();
        let rate = 48_000_u32;

        // Empty mics vector must fail validation instead of panicking on mics[0]
        let mut empty_rig = StudioRig::default();
        empty_rig.mics.clear();
        assert!(empty_rig
            .validate(sources.len(), mics.len(), surfaces.len())
            .is_err());
        assert!(empty_rig.try_active_mic().is_none());

        // > 4 mics must fail validation
        let mut too_many = StudioRig::default();
        for _ in 0..StudioRig::MAX_MIC_SLOTS {
            too_many
                .mics
                .push(crate::studio_catalog::MicSlot::sm7_baseline());
        }
        assert!(too_many
            .validate(sources.len(), mics.len(), surfaces.len())
            .is_err());

        // Out-of-bounds selected_mic and non-finite coordinates must fail validation
        let bad_sel = StudioRig {
            selected_mic: 9,
            ..Default::default()
        };
        assert!(bad_sel
            .validate(sources.len(), mics.len(), surfaces.len())
            .is_err());
        let mut nan_rig = StudioRig::default();
        nan_rig.mics[0].offset_m[1] = f32::NAN;
        assert!(nan_rig
            .validate(sources.len(), mics.len(), surfaces.len())
            .is_err());

        // AudioPipelineEngine::apply_state rejects malformed rigs cleanly
        let mut engine = AudioPipelineEngine::new(rate).expect("engine init");
        let mut bad_snap = engine.snapshot_state();
        bad_snap.post_dry.rig = empty_rig;
        assert!(engine.apply_state(bad_snap).is_err());

        // All-disabled mic slots output explicit silence (never silently activating selected_mic)
        let dry: Vec<f32> = (0..2400)
            .map(|i| (0.4 * (TAU * 440.0 * i as f64 / f64::from(rate)).sin()) as f32)
            .collect();
        let mut cfg = PostDryPipelineConfig {
            mic_enabled: true,
            room_enabled: true,
            ..Default::default()
        };
        cfg.rig.mics[0].enabled = false;
        let out = run_post_dry_pipeline(&dry, rate, &cfg, &sources, &mics, &surfaces);
        assert!(out.samples.iter().all(|&s| s == 0.0));
        assert!(out
            .summary
            .bypassed_stages
            .iter()
            .any(|s| s == "all_mics_disabled"));
    }

    #[test]
    fn physical_distance_produces_inverse_square_attenuation_and_propagation_delay() {
        let sources = source_catalog();
        let mics = mic_catalog();
        let surfaces = surface_catalog();
        let rate = 48_000_u32;

        // Clean short pulse at sample 240 so arrival delay and peak amplitude are directly measurable
        let mut dry = vec![0.0_f32; 4800];
        for i in 0..64 {
            let w = 0.5 * (1.0 - (TAU * i as f64 / 64.0).cos());
            dry[240 + i] = (0.5 * w * (TAU * 1000.0 * i as f64 / f64::from(rate)).sin()) as f32;
        }

        // Room-only neutral omni capture at 0.40 m vs 0.80 m (Direct preset: pure direct path, no mic EQ)
        let mut near_cfg = PostDryPipelineConfig {
            mic_enabled: false,
            room_enabled: true,
            ..Default::default()
        };
        near_cfg.rig.apply_preset(RoomPreset::Direct);
        near_cfg.rig.mics[0].pattern_override = Some(Pattern::Omni);
        near_cfg.rig.mics[0].offset_m = [0.0, 0.40, 0.0];

        let mut far_cfg = near_cfg.clone();
        far_cfg.rig.mics[0].offset_m = [0.0, 0.80, 0.0];

        let near_out = run_post_dry_pipeline(&dry, rate, &near_cfg, &sources, &mics, &surfaces);
        let far_out = run_post_dry_pipeline(&dry, rate, &far_cfg, &sources, &mics, &surfaces);

        let energy = |xs: &[f32]| xs.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>();
        let ratio_db =
            10.0 * (energy(&far_out.samples) / energy(&near_out.samples).max(1e-24)).log10();
        assert!(
            (ratio_db - (-6.02)).abs() <= 0.35,
            "doubling physical distance (0.4 m -> 0.8 m) must attenuate by ~6.02 dB, got {ratio_db:.2} dB"
        );

        let peak_idx = |xs: &[f32]| {
            xs.iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .map(|(i, _)| i)
                .unwrap_or(0)
        };
        let delta_samples =
            peak_idx(&far_out.samples) as isize - peak_idx(&near_out.samples) as isize;
        let expected_samples = (0.40
            / crate::studio_catalog::speed_of_sound_celsius(f64::from(near_cfg.rig.temperature_c))
            * f64::from(rate))
        .round() as isize;
        assert!(
            (delta_samples - expected_samples).abs() <= 2,
            "expected physical arrival shift ~{expected_samples} samples, got {delta_samples}"
        );
    }

    #[test]
    fn reverberant_concrete_room_capture_preserves_decay_tail_past_legacy_cap() {
        let sources = source_catalog();
        let mics = mic_catalog();
        let surfaces = surface_catalog();
        let rate = 48_000_u32;

        // Short 0.25 s musical burst into a highly reflective concrete room
        let n = (rate as usize) / 4;
        let dry: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                let env = (-t * 12.0).exp();
                (env * 0.6 * (TAU * 440.0 * t).sin()) as f32
            })
            .collect();

        let mut cfg = PostDryPipelineConfig {
            mic_enabled: false,
            room_enabled: true,
            ..Default::default()
        };
        let concrete_idx = surfaces
            .iter()
            .position(|s| s.id.contains("concrete") || s.id.contains("plaster"))
            .unwrap_or(0);
        cfg.rig.surface_faces = [concrete_idx; 6];
        cfg.rig.dimensions_m = [8.0, 10.0, 5.0];

        let out = run_post_dry_pipeline(&dry, rate, &cfg, &sources, &mics, &surfaces);
        let tail_seconds = (out.samples.len().saturating_sub(dry.len())) as f64 / f64::from(rate);
        assert!(
            tail_seconds > 1.5,
            "reflective concrete room export must preserve decay tail beyond legacy 1.25 s cap, got {tail_seconds:.2} s"
        );
        let tail_start = dry.len() + (rate as usize);
        let late_tail_rms = if tail_start < out.samples.len() {
            let slice = &out.samples[tail_start..];
            (slice
                .iter()
                .map(|&v| f64::from(v) * f64::from(v))
                .sum::<f64>()
                / slice.len() as f64)
                .sqrt()
        } else {
            0.0
        };
        assert!(
            late_tail_rms > 1e-5,
            "preserved late tail after +1.0 s should carry real room decay energy, got {late_tail_rms:.2e}"
        );
    }

    #[test]
    fn pipeline_rejects_nan_plugin_state_and_invalid_wav_rates_and_links_stereo_limiter() {
        let mut engine = AudioPipelineEngine::new(48_000).expect("engine init");
        let mut nan_plugin = engine.snapshot_state();
        nan_plugin.post_dry.plugin_slot.eq_low_db = f64::NAN;
        assert!(engine.apply_state(nan_plugin).is_err());

        let mut nan_preamp = engine.snapshot_state();
        nan_preamp.post_dry.preamp_drive = f64::INFINITY;
        assert!(engine.apply_state(nan_preamp).is_err());

        let mut nan_voicing = engine.snapshot_state();
        nan_voicing.voicing.profile_guidance_strength = f64::NAN;
        assert!(engine.apply_state(nan_voicing).is_err());

        let tmp = TempWavGuard::new("badrate");
        assert!(write_wav_f32_atomic(tmp.path(), 0, &[0.0_f32; 8]).is_err());
        assert!(write_wav_i24_tpdf_atomic(tmp.path(), 200, &[0.0_f32; 8]).is_err());
        assert!(!tmp.path().exists());

        // Offline stereo PhaseLimiter links L/R gain reduction to preserve stereo balance.
        let mut left: Vec<f32> = (0..1024)
            .map(|i| (0.95 * (TAU * 500.0 * i as f64 / 48_000.0).sin()) as f32)
            .collect();
        let mut right: Vec<f32> = (0..1024)
            .map(|i| (0.20 * (TAU * 500.0 * i as f64 / 48_000.0).sin()) as f32)
            .collect();
        let slot = PluginSlotConfig {
            enabled: true,
            plugin_id: PluginId::PhaseLimiter,
            amount: 1.0,
            ceiling_dbfs: -3.0,
            ..PluginSlotConfig::default()
        };
        apply_plugin_slot_stereo(&mut left, &mut right, 48_000, &slot);
        let peak_l = left[256..].iter().map(|v| v.abs()).fold(0.0_f32, f32::max);
        let peak_r = right[256..].iter().map(|v| v.abs()).fold(0.0_f32, f32::max);
        let ratio = peak_l / peak_r.max(1e-6);
        assert!(
            (ratio - (0.95 / 0.20)).abs() < 0.25,
            "offline stereo PhaseLimiter must preserve L/R balance (~4.75), got {ratio:.3}"
        );
    }

    #[test]
    fn f02_production_pipeline_engine_uses_source_aware_analyzer_for_low_bass() {
        let rate = 48_000_u32;
        let mut engine = AudioPipelineEngine::new(rate).expect("engine init");
        let bass_idx = engine
            .sources
            .iter()
            .position(|s| s.id == "strings___plucked_&_fretted_bass_guitar__4_string_")
            .expect("bass guitar in catalog");
        let mut state = engine.snapshot_state();
        state.post_dry.rig.source_index = bass_idx;
        engine.apply_state(state).expect("select electric bass");

        // Two-note low-register bass fixture (E1 = 41.20 Hz, A1 = 55.00 Hz)
        let mut bass_sig = vec![0.0_f32; rate as usize * 2];
        for (onset, offset, hz) in [(0.15_f64, 0.90_f64, 41.20_f64), (1.00, 1.75, 55.00)] {
            let start = (onset * f64::from(rate)) as usize;
            let end = (offset * f64::from(rate)) as usize;
            for (k, sample) in bass_sig[start..end].iter_mut().enumerate() {
                let lt = k as f64 / f64::from(rate);
                let env = (lt / 0.012).min(1.0) * (-lt / 0.55).exp();
                *sample +=
                    (0.35 * env * ((TAU * hz * lt).sin() + 0.35 * (TAU * 2.0 * hz * lt).sin()))
                        as f32;
            }
        }

        let dry = engine
            .regenerate_dry_from_reference(&bass_sig)
            .expect("Stage 1 bass regen via production AudioPipelineEngine");
        assert_eq!(dry.len(), bass_sig.len());
        let rms = (dry
            .iter()
            .map(|&v| f64::from(v) * f64::from(v))
            .sum::<f64>()
            / dry.len() as f64)
            .sqrt();
        assert!(
            rms > 0.02,
            "expected nonzero low-bass dry synthesis, got rms={rms:.5}"
        );
        let cues = engine.cues.as_ref().expect("cues cached");
        assert_eq!(
            cues.notes().len(),
            2,
            "production AudioPipelineEngine must detect both 41.2/55 Hz bass notes, got {}",
            cues.notes().len()
        );
    }

    #[test]
    fn f15_room_tail_completeness_and_cap_propagate_through_mono_and_stereo_summaries() {
        let rate = 16_000_u32;
        let sources = crate::studio_catalog::source_catalog();
        let mics = crate::studio_catalog::mic_catalog();
        let surfaces = crate::studio_catalog::surface_catalog();
        let reflective_idx = surfaces
            .iter()
            .position(|s| s.id == "marble_slab")
            .expect("marble_slab surface in catalog");

        // Endpoint impulse right at the end of a short dry clip.
        let mut dry = vec![0.0_f32; 256];
        dry[255] = 0.9;

        // Longer zero-padded reference using the exact same timing mode.
        let mut padded = dry.clone();
        padded.resize(dry.len() + (rate as usize) * 14, 0.0);

        // Case 1: Large highly reflective concrete hall whose -96 dBFS tail exceeds the 10 s cap.
        let mut reflective_cfg = PostDryPipelineConfig {
            mic_enabled: false,
            room_enabled: true,
            ..PostDryPipelineConfig::default()
        };
        reflective_cfg.rig.room_preset = RoomPreset::Large;
        reflective_cfg.rig.dimensions_m = [16.0, 14.0, 8.0];
        reflective_cfg.rig.surface_faces = [reflective_idx; 6];
        reflective_cfg
            .rig
            .validate(sources.len(), mics.len(), surfaces.len())
            .expect("valid reflective rig");

        let mono_ref = run_post_dry_pipeline_with_options(
            &padded,
            rate,
            &reflective_cfg,
            &sources,
            &mics,
            &surfaces,
            crate::studio_catalog::Timing::Physical,
            false,
        );
        let mono_out = run_post_dry_pipeline_with_options(
            &dry,
            rate,
            &reflective_cfg,
            &sources,
            &mics,
            &surfaces,
            crate::studio_catalog::Timing::Physical,
            true,
        );
        let mono_truncated_peak = mono_ref
            .samples
            .get(mono_out.samples.len()..)
            .unwrap_or(&[])
            .iter()
            .map(|v| v.abs())
            .fold(0.0_f32, f32::max);
        assert!(
            mono_truncated_peak < capture::TAIL_FLOOR_LIN
                || (!mono_out.summary.tail_complete && mono_out.summary.tail_capped),
            "mono reflective room truncated peak={mono_truncated_peak:.6} must either be < -96 dBFS or flag tail_complete=false & tail_capped=true (got complete={}, capped={})",
            mono_out.summary.tail_complete,
            mono_out.summary.tail_capped
        );
        assert!(
            !mono_out.summary.tail_complete && mono_out.summary.tail_capped,
            "large concrete hall exceeding 10 s cap must explicitly report incomplete & capped mono tail"
        );

        let stereo_out = run_post_dry_pipeline_stereo(
            &dry,
            rate,
            &reflective_cfg,
            &sources,
            &mics,
            &surfaces,
            true,
        );
        assert!(
            !stereo_out.summary.tail_complete && stereo_out.summary.tail_capped,
            "large concrete hall exceeding 10 s cap must explicitly report incomplete & capped stereo tail"
        );

        // Case 2: Padded studio booth whose tail decays completely well under 10 s.
        let padded_cfg = PostDryPipelineConfig {
            mic_enabled: true,
            room_enabled: true,
            ..PostDryPipelineConfig::default()
        };
        let booth_mono = run_post_dry_pipeline_with_options(
            &dry,
            rate,
            &padded_cfg,
            &sources,
            &mics,
            &surfaces,
            crate::studio_catalog::Timing::Physical,
            true,
        );
        assert!(
            booth_mono.summary.tail_complete && !booth_mono.summary.tail_capped,
            "padded booth must drain cleanly below -96 dBFS with tail_complete=true, tail_capped=false"
        );
        let booth_stereo =
            run_post_dry_pipeline_stereo(&dry, rate, &padded_cfg, &sources, &mics, &surfaces, true);
        assert!(
            booth_stereo.summary.tail_complete && !booth_stereo.summary.tail_capped,
            "padded booth stereo must drain cleanly below -96 dBFS with tail_complete=true, tail_capped=false"
        );
    }

    #[test]
    fn post_dry_pipeline_handles_nan_rig_micro_buffers_extreme_rates_and_subnormal_decay() {
        let sources = source_catalog();
        let mics = mic_catalog();
        let surfaces = surface_catalog();

        // 1. Hostile multi-mic rig with NaN/Inf/huge coordinates and NaN temperature across
        //    micro-buffers (0, 1, 3 samples with embedded NaN) and extreme rates (0..=384_000 Hz).
        let mut hostile_cfg = PostDryPipelineConfig {
            mic_enabled: true,
            preamp_drive: f64::NAN,
            room_enabled: true,
            ..PostDryPipelineConfig::default()
        };
        hostile_cfg.rig.temperature_c = f32::NAN;
        hostile_cfg.rig.dimensions_m = [f32::NAN, f32::INFINITY, -5.0];
        hostile_cfg
            .rig
            .mics
            .push(crate::studio_catalog::MicSlot::sm7_baseline());
        hostile_cfg.rig.mics[0].offset_m = [f32::NAN, f32::INFINITY, 1.0e15];
        hostile_cfg.rig.mics[1].offset_m = [-1.0e15, f32::NEG_INFINITY, f32::NAN];
        hostile_cfg.plugin_slot.enabled = true;
        hostile_cfg.plugin_slot.plugin_id = PluginId::GentleEq;
        hostile_cfg.plugin_slot.eq_low_db = 3.5;
        hostile_cfg.plugin_slot.eq_high_db = 2.5;

        let micro_buffers: [&[f32]; 3] = [&[], &[0.45_f32], &[0.25_f32, f32::NAN, -0.25_f32]];
        for &rate in &[0_u32, 8_000, 44_100, 96_000, 384_000] {
            for micro in micro_buffers {
                let mono =
                    run_post_dry_pipeline(micro, rate, &hostile_cfg, &sources, &mics, &surfaces);
                assert!(
                    mono.samples.iter().all(|s| s.is_finite()),
                    "non-finite mono output at rate={rate}, len={}",
                    micro.len()
                );
                if micro.is_empty() {
                    assert!(mono.samples.is_empty() && mono.summary.tail_complete);
                }

                let stereo = run_post_dry_pipeline_stereo(
                    micro,
                    rate,
                    &hostile_cfg,
                    &sources,
                    &mics,
                    &surfaces,
                    false,
                );
                assert!(
                    stereo.audio.left.iter().all(|s| s.is_finite())
                        && stereo.audio.right.iter().all(|s| s.is_finite()),
                    "non-finite stereo output at rate={rate}, len={}",
                    micro.len()
                );
                if micro.is_empty() {
                    assert!(stereo.audio.left.is_empty() && stereo.summary.tail_complete);
                }
            }
        }

        // 2. >= 10,000-sample (>= 100 ms) post-note silence & subnormal input flush across all 4
        //    Stage-5 plugins at 48 kHz and 384 kHz: zero subnormals (< 1.0e-15) may survive.
        for &rate in &[48_000_u32, 384_000_u32] {
            let silence_len = ((rate as usize) / 10).max(10_000);
            for plugin_id in [
                PluginId::GentleEq,
                PluginId::SoftDynamics,
                PluginId::NoiseControl,
                PluginId::PhaseLimiter,
            ] {
                let mut sig = vec![0.0_f32; 256 + silence_len];
                for (i, s) in sig[..256].iter_mut().enumerate() {
                    let t = i as f64 / f64::from(rate);
                    *s = (0.85 * (TAU * 440.0 * t).sin()) as f32;
                }
                // Seed trailing silence with f32 subnormals to verify active subnormal flush.
                for s in &mut sig[256..512] {
                    *s = 1.0e-40_f32;
                }
                let slot = PluginSlotConfig {
                    enabled: true,
                    plugin_id,
                    eq_low_db: 4.0,
                    eq_high_db: 4.0,
                    amount: 0.75,
                    ceiling_dbfs: -1.5,
                };
                let mut mono_buf = sig.clone();
                let (complete, capped) =
                    apply_plugin_slot_with_tail(&mut mono_buf, rate, &slot, true);
                assert!(
                    complete && !capped,
                    "plugin {plugin_id:?} at {rate} Hz must complete tail without capping"
                );
                for (idx, &v) in mono_buf.iter().enumerate() {
                    assert!(v.is_finite(), "non-finite sample at {idx}");
                    assert!(
                        v == 0.0 || f64::from(v).abs() >= 1.0e-15,
                        "subnormal leak ({v:e}) in {plugin_id:?} at {rate} Hz index {idx}"
                    );
                }
                assert_eq!(
                    mono_buf.last().copied().unwrap_or(0.0),
                    0.0,
                    "post-note silence tail must decay to exact 0.0 for {plugin_id:?} at {rate} Hz"
                );

                let mut left_buf = sig.clone();
                let mut right_buf = sig[..512].to_vec();
                let (st_complete, st_capped) = apply_plugin_slot_stereo_with_tail(
                    &mut left_buf,
                    &mut right_buf,
                    rate,
                    &slot,
                    true,
                );
                assert!(st_complete && !st_capped);
                for &v in left_buf.iter().chain(right_buf.iter()) {
                    assert!(v.is_finite() && (v == 0.0 || f64::from(v).abs() >= 1.0e-15));
                }
            }
        }
    }
}
