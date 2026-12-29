// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Stateless post-dry sequential pipeline runners (Stages 3, 4, and 5) in mono and true stereo.

use super::{
    apply_plugin_slot_stereo_with_tail, apply_plugin_slot_with_tail, flush_subnormal_f32,
    hash_f32_samples, sanitize_active_dry_input, PipelineRenderOutput, PipelineStageSummary,
    PluginId, PostDryPipelineConfig,
};
use crate::{
    capture,
    studio_catalog::{MicEntry, Pattern, RoomPreset, SourceEntry, SurfaceEntry},
};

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
