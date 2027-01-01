// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Guided Studio DSP & Spatial Acoustic Engine composing `craft_audio_dsp` (`DeReverb`, `DeEsser`,
//! `Biquad`, `LoudnessMeter`, `Limiter`) with `vx_instruments` (`capture_paths_6band`,
//! `render_capture_6band`, `ProximityFilter`, `LateRoomFdn`).

use super::live_vector_grade::{clean_s, measure_layer_metrics, BeforeAfterMetricsComparison};
use super::smooth_transition_splice::{
    coherence_compensated_smooth_weights, measure_boundary_coherence,
};
use super::{AppSession, AudioArtifact};
use crate::acoustics_physics::{LateRoomFdn, ProximityFilter};
use crate::studio_catalog::{
    capture_paths_6band, render_capture_6band, MicEntry, RoomPreset, SourceEntry, StudioRig,
    SurfaceEntry, Timing,
};
use craft_audio_dsp::biquad::{Biquad, Coeffs, FilterType};
use craft_audio_dsp::create_effect;
use craft_audio_dsp::loudness::{measure as measure_bs1770, normalize_gain_db_peak_limited};
use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_1_SQRT_2;
use std::sync::Arc;

/// Distinguishes solo vocal/instrument catalog priors from wide stereo songs so full mixes
/// never collapse into a mono point source or receive solo vocal formant coloration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuidedSourceRouting {
    #[default]
    SoloCatalogSource,
    FullMixStereoTrack,
}

impl GuidedSourceRouting {
    pub const fn label(self) -> &'static str {
        match self {
            Self::SoloCatalogSource => "Solo Voice / Instrument",
            Self::FullMixStereoTrack => "Full Mix / Stereo Track",
        }
    }
}

/// Active target moved by the `X-Axis`, `Y-Axis`, and `Z-Axis` room-edge sliders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StageMoveTarget {
    #[default]
    Microphone,
    SoundSource,
}

impl StageMoveTarget {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Microphone => "Mic",
            Self::SoundSource => "Sound Source",
        }
    }
}

/// Authoritative Guided Studio parameters shared seamlessly with `Pro Surgical` via `AppSession`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GuidedStudioConfig {
    pub guided_pipeline_active: bool,
    pub source_routing: GuidedSourceRouting,
    pub debake_enabled: bool,
    pub original_reverb_remnant: f32,
    pub rebloom_air_amount: f32,
    pub stage_move_target: StageMoveTarget,
    pub distance_loudness_comp: f32,
    pub hear_studio_result: bool,
}

impl Default for GuidedStudioConfig {
    fn default() -> Self {
        Self {
            guided_pipeline_active: false,
            source_routing: GuidedSourceRouting::SoloCatalogSource,
            debake_enabled: true,
            original_reverb_remnant: 0.0,
            rebloom_air_amount: 0.45,
            stage_move_target: StageMoveTarget::Microphone,
            distance_loudness_comp: 0.85,
            hear_studio_result: true,
        }
    }
}

impl GuidedStudioConfig {
    pub fn sanitized(self) -> Self {
        let cl = |v: f32, lo: f32, hi: f32, fb: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                fb
            }
        };
        Self {
            guided_pipeline_active: self.guided_pipeline_active,
            source_routing: self.source_routing,
            debake_enabled: self.debake_enabled,
            original_reverb_remnant: cl(self.original_reverb_remnant, 0.0, 1.0, 0.0),
            rebloom_air_amount: cl(self.rebloom_air_amount, 0.0, 1.0, 0.45),
            stage_move_target: self.stage_move_target,
            distance_loudness_comp: cl(self.distance_loudness_comp, 0.0, 1.0, 0.85),
            hear_studio_result: self.hear_studio_result,
        }
    }
}

/// Law 73 coherence-compensated $C^\infty$ smooth-transition stereo crossfade preventing clicks,
/// coherent `+3.01 dB` voltage bumps, and diffuse `-3.01 dB` power dips when transitioning from
/// `60 fps` live slider preview into a newly baked 3-D room buffer.
pub fn crossfade_stereo_equal_power(
    prev_l: &[f32],
    prev_r: &[f32],
    next_l: &mut [f32],
    next_r: &mut [f32],
    fade_frames: usize,
) {
    let len = prev_l
        .len()
        .min(prev_r.len())
        .min(next_l.len())
        .min(next_r.len())
        .min(fade_frames);
    if len == 0 {
        return;
    }
    let rho_l = measure_boundary_coherence(&prev_l[..len], &next_l[..len]);
    let rho_r = measure_boundary_coherence(&prev_r[..len], &next_r[..len]);
    let denom = len as f64;
    for i in 0..len {
        let u = (i as f64 + 0.5) / denom;
        let (gl_prev, gl_next) = coherence_compensated_smooth_weights(u, rho_l);
        let (gr_prev, gr_next) = coherence_compensated_smooth_weights(u, rho_r);
        next_l[i] = (gl_prev * clean_s(prev_l[i]) + gl_next * clean_s(next_l[i])) as f32;
        next_r[i] = (gr_prev * clean_s(prev_r[i]) + gr_next * clean_s(next_r[i])) as f32;
    }
}

/// Stage 1A — Exact-residual `De-Bake` built on `craft_audio_dsp`'s latency-compensated `dereverb`
/// effect (`Polack / Lebart / Habets` exponential late-reverb PSD subtraction).
/// Returns `(out_l, out_r)` satisfying `Y = X_direct + remnant * (X - X_direct)` (`0-ULP` at `1.0`).
pub fn apply_debake_exact_remnant_stereo(
    in_l: &[f32],
    in_r: &[f32],
    sample_rate: u32,
    remnant_0_to_1: f32,
    preserve_panned_stereo: bool,
) -> (Vec<f32>, Vec<f32>) {
    let n = in_l.len().min(in_r.len());
    if n == 0 {
        return (Vec::new(), Vec::new());
    }
    let rem = if remnant_0_to_1.is_finite() {
        remnant_0_to_1.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if (rem - 1.0).abs() <= 1.0e-7 {
        return (in_l[..n].to_vec(), in_r[..n].to_vec());
    }
    let sr = sample_rate.clamp(8_000, 384_000) as f32;
    let Some(mut fx) = create_effect("dereverb", sr, 2) else {
        return (in_l[..n].to_vec(), in_r[..n].to_vec());
    };
    let _ = fx.set_param("amount", 88.0);
    let _ = fx.set_param("rt60", 0.85);
    let lat = fx.latency();

    let theta = if preserve_panned_stereo {
        let (mut s_ll, mut s_rr, mut s_lr) = (0.0_f64, 0.0_f64, 0.0_f64);
        for i in 0..n.min(96_000) {
            let l = clean_s(in_l[i]);
            let r = clean_s(in_r[i]);
            s_ll += l * l;
            s_rr += r * r;
            s_lr += l * r;
        }
        0.5 * (2.0 * s_lr).atan2(s_ll - s_rr)
    } else {
        0.0
    };
    let (ct, st) = (theta.cos(), theta.sin());

    let mut work_a = Vec::with_capacity(n + lat);
    let mut work_b = Vec::with_capacity(n + lat);
    for i in 0..n {
        let l = clean_s(in_l[i]);
        let r = clean_s(in_r[i]);
        work_a.push((ct * l + st * r) as f32);
        work_b.push((-st * l + ct * r) as f32);
    }
    work_a.resize(n + lat, 0.0);
    work_b.resize(n + lat, 0.0);

    fx.process(&mut [&mut work_a, &mut work_b]);

    let rem64 = f64::from(rem);
    let mut out_l = Vec::with_capacity(n);
    let mut out_r = Vec::with_capacity(n);
    for i in 0..n {
        let da = clean_s(work_a[i + lat]);
        let db = clean_s(work_b[i + lat]);
        let dir_l = ct * da - st * db;
        let dir_r = st * da + ct * db;
        let raw_l = clean_s(in_l[i]);
        let raw_r = clean_s(in_r[i]);
        let rev_l = raw_l - dir_l;
        let rev_r = raw_r - dir_r;
        out_l.push((dir_l + rem64 * rev_l) as f32);
        out_r.push((dir_r + rem64 * rev_r) as f32);
    }
    (out_l, out_r)
}

/// Stage 1B — Phase-coherent `8–18 kHz` `Re-Bloom` harmonic regrowth using `craft_audio_dsp::biquad`
/// sub-band donor extraction (`3.5–7.5 kHz`), envelope-linearized Chebyshev `T2`/`T3` phase
/// multiplication (avoiding quadratic waveshaper IMD explosion), `<= +6.0 dB` shelf cap, and
/// `craft_audio_dsp`'s `deesser` (`5.8 kHz`) sibilance guard.
pub fn apply_rebloom_upper_harmonics_stereo(
    buf_l: &mut [f32],
    buf_r: &mut [f32],
    sample_rate: u32,
    amount_0_to_1: f32,
) {
    let n = buf_l.len().min(buf_r.len());
    let amt = if amount_0_to_1.is_finite() {
        f64::from(amount_0_to_1.clamp(0.0, 1.0))
    } else {
        0.0
    };
    if n == 0 || amt <= 1.0e-4 || sample_rate < 22_050 {
        return;
    }
    let sr = f64::from(sample_rate.clamp(22_050, 384_000));
    let nyq_safe = (sr * 0.45).min(18_000.0);
    if nyq_safe <= 8_400.0 {
        return;
    }

    let bp_lo = Coeffs::design(FilterType::BandPass, sr, 4_350.0, 2.2, 0.0);
    let bp_hi = Coeffs::design(FilterType::BandPass, sr, 6_200.0, 2.2, 0.0);
    let hp_air = Coeffs::design(FilterType::HighPass, sr, 8_000.0, FRAC_1_SQRT_2, 0.0);
    let hp_detect = Coeffs::design(FilterType::HighPass, sr, 9_200.0, FRAC_1_SQRT_2, 0.0);
    let lp_air = Coeffs::design(FilterType::LowPass, sr, nyq_safe, FRAC_1_SQRT_2, 0.0);

    let env_att = (-1.0 / (0.0015 * sr)).exp();
    let env_rel = (-1.0 / (0.025 * sr)).exp();

    let synth_channel = |ch: &[f32]| -> (Vec<f32>, f64, f64) {
        let mut f_lo = Biquad::new();
        let mut f_hi = Biquad::new();
        let mut f_hp1 = Biquad::new();
        let mut f_hp2 = Biquad::new();
        let mut f_lp1 = Biquad::new();
        let mut f_lp2 = Biquad::new();
        let mut f_existing_hi = Biquad::new();
        let mut f_existing_hi2 = Biquad::new();
        let (mut e_lo, mut e_hi) = (1.0e-6_f64, 1.0e-6_f64);
        let (mut donor_sq, mut existing_hi_sq) = (0.0_f64, 0.0_f64);
        let mut air = Vec::with_capacity(n);

        for &raw in &ch[..n] {
            let x = clean_s(raw);
            let ex_hi = f_existing_hi2.tick(&hp_detect, f_existing_hi.tick(&hp_detect, x));
            existing_hi_sq += ex_hi * ex_hi;

            let b1 = f_lo.tick(&bp_lo, x);
            let b2 = f_hi.tick(&bp_hi, x);
            donor_sq += b1 * b1 + b2 * b2;

            let a1 = b1.abs();
            e_lo = if a1 > e_lo {
                env_att * e_lo + (1.0 - env_att) * a1
            } else {
                env_rel * e_lo + (1.0 - env_rel) * a1
            }
            .max(1.0e-6);
            let a2 = b2.abs();
            e_hi = if a2 > e_hi {
                env_att * e_hi + (1.0 - env_att) * a2
            } else {
                env_rel * e_hi + (1.0 - env_rel) * a2
            }
            .max(1.0e-6);

            let u1 = (b1 / e_lo).clamp(-1.0, 1.0);
            let u2 = (b2 / e_hi).clamp(-1.0, 1.0);
            let h1 = e_lo * (0.68 * (2.0 * u1 * u1 - 1.0) + 0.32 * (4.0 * u1 * u1 * u1 - 3.0 * u1));
            let h2 = e_hi * (0.75 * (2.0 * u2 * u2 - 1.0) + 0.25 * (4.0 * u2 * u2 * u2 - 3.0 * u2));

            let band = f_lp2.tick(
                &lp_air,
                f_lp1.tick(
                    &lp_air,
                    f_hp2.tick(&hp_air, f_hp1.tick(&hp_air, 0.55 * (h1 + h2))),
                ),
            );
            air.push(band as f32);
        }
        (air, donor_sq / (n as f64), existing_hi_sq / (n as f64))
    };

    let (air_l, don_l, hi_l) = synth_channel(buf_l);
    let (air_r, don_r, hi_r) = synth_channel(buf_r);

    let donor_rms = (0.5 * (don_l + don_r)).sqrt();
    let existing_hi_rms = (0.5 * (hi_l + hi_r)).sqrt();
    let air_rms = {
        let sq: f64 = air_l
            .iter()
            .zip(air_r.iter())
            .map(|(&l, &r)| 0.5 * (clean_s(l).powi(2) + clean_s(r).powi(2)))
            .sum();
        (sq / (n as f64)).sqrt().max(1.0e-7)
    };
    let deficit_ratio = if donor_rms > 1.0e-6 {
        (1.0 - (existing_hi_rms / (donor_rms * 0.45)).min(1.0)).clamp(0.20, 1.0)
    } else {
        0.25
    };
    let target_air_rms =
        (donor_rms * 0.42 * amt * deficit_ratio).min(existing_hi_rms + donor_rms * 0.45);
    let blend_gain = (target_air_rms / air_rms).clamp(0.0, 2.2 * amt);

    for i in 0..n {
        buf_l[i] = (clean_s(buf_l[i]) + blend_gain * clean_s(air_l[i])) as f32;
        buf_r[i] = (clean_s(buf_r[i]) + blend_gain * clean_s(air_r[i])) as f32;
    }

    if let Some(mut deesser) = create_effect("deesser", sr as f32, 2) {
        let _ = deesser.set_param("frequency", 5_800.0);
        let _ = deesser.set_param("threshold", -4.5);
        let _ = deesser.set_param("reduction", 12.0);
        deesser.process(&mut [buf_l, buf_r]);
    }
}

fn build_late_fdn_for_rig(
    rig: &StudioRig,
    surfaces: &[SurfaceEntry],
    sample_rate: u32,
    speed_mps: f64,
    dist_m: f64,
    first_refl_s: f64,
) -> Option<LateRoomFdn> {
    if matches!(rig.room_preset, RoomPreset::Direct | RoomPreset::Open) {
        return None;
    }
    let dims = rig.dimensions_m.map(f64::from);
    let faces_alpha: [[f64; 6]; 6] = std::array::from_fn(|f_idx| {
        surfaces
            .get(rig.surface_faces[f_idx])
            .map(SurfaceEntry::effective_absorption)
            .unwrap_or([0.95; 6])
    });
    LateRoomFdn::from_room_physics(
        sample_rate,
        dims,
        &faces_alpha,
        speed_mps,
        dist_m,
        first_refl_s,
    )
}

/// Fast `60 fps` O(N) live drag preview updating direct polar angle, proximity warmth, and
/// post-sum distance loudness compensation without rebuilding multi-order FDN delay lines mid-drag.
fn render_fast_drag_preview_stereo(
    in_l: &[f32],
    in_r: &[f32],
    sample_rate: u32,
    rig: &StudioRig,
    mics: &[MicEntry],
    comp_amount: f32,
) -> (Vec<f32>, Vec<f32>) {
    let n = in_l.len().min(in_r.len());
    let slot = rig.active_mic();
    let pat = slot.effective_pattern(mics);
    let off = slot.offset_m.map(f64::from);
    let dist = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2])
        .sqrt()
        .max(0.20);
    let aim = slot.aim.direction().map(f64::from);
    let cos_mic = -(off[0] * aim[0] + off[1] * aim[1] + off[2] * aim[2]) / dist;
    let polar_gain = pat.pressure(cos_mic);
    let raw_spread = (0.40 / dist).clamp(0.02, 2.0);
    let comp_gamma = 0.85 * f64::from(comp_amount.clamp(0.0, 1.0));
    let makeup = (dist / 0.6096).powf(comp_gamma).clamp(0.5, 12.0);
    let total_direct = (polar_gain * raw_spread * makeup).clamp(-2.5, 2.5);

    let mut prox_l = ProximityFilter::new(sample_rate, pat, dist, 343.4);
    let mut prox_r = ProximityFilter::new(sample_rate, pat, dist, 343.4);
    let mut out_l = Vec::with_capacity(n);
    let mut out_r = Vec::with_capacity(n);
    for i in 0..n {
        out_l.push((prox_l.process(clean_s(in_l[i])) * total_direct) as f32);
        out_r.push((prox_r.process(clean_s(in_r[i])) * total_direct) as f32);
    }
    (out_l, out_r)
}

/// Full Guided Studio stereo renderer executing `De-Bake` -> `Re-Bloom (8-18 kHz)` ->
/// `3-D Room + Signed Polar + Proximity` -> `Distance Loudness Guard + BS.1770 A/B Match + -1.0 dBTP Limiter`.
#[allow(clippy::too_many_arguments)]
pub fn render_guided_studio_stereo(
    raw_before: &AudioArtifact,
    config: GuidedStudioConfig,
    rig: &StudioRig,
    sources: &[SourceEntry],
    mics: &[MicEntry],
    surfaces: &[SurfaceEntry],
    fast_drag_preview: bool,
) -> (Vec<f32>, Vec<f32>, BeforeAfterMetricsComparison) {
    let cfg = config.sanitized();
    let sr = raw_before.sample_rate.clamp(8_000, 384_000);
    let raw_l = raw_before.samples.as_ref();
    let raw_r = raw_before.right_samples.as_deref().unwrap_or(raw_l);
    let n = raw_l.len().min(raw_r.len());
    let before_metrics =
        measure_layer_metrics(raw_l, raw_before.right_samples.as_deref(), sr, None);
    if n == 0 {
        return (
            Vec::new(),
            Vec::new(),
            BeforeAfterMetricsComparison {
                before: before_metrics,
                after: before_metrics,
                loudness_match_gain_db: 0.0,
                export_target_lufs: -14.0,
                export_ceiling_dbtp: -1.0,
                export_bit_depth: 24,
            },
        );
    }

    let is_full_mix = cfg.source_routing == GuidedSourceRouting::FullMixStereoTrack;

    let (mut stage1_l, mut stage1_r) = if cfg.debake_enabled {
        apply_debake_exact_remnant_stereo(
            raw_l,
            raw_r,
            sr,
            cfg.original_reverb_remnant,
            is_full_mix,
        )
    } else {
        (raw_l[..n].to_vec(), raw_r[..n].to_vec())
    };
    if cfg.rebloom_air_amount > 1.0e-4 {
        apply_rebloom_upper_harmonics_stereo(
            &mut stage1_l,
            &mut stage1_r,
            sr,
            cfg.rebloom_air_amount,
        );
    }

    let (mut stage2_l, mut stage2_r) = if fast_drag_preview {
        render_fast_drag_preview_stereo(
            &stage1_l,
            &stage1_r,
            sr,
            rig,
            mics,
            cfg.distance_loudness_comp,
        )
    } else {
        let mut rig_l = rig.clone();
        rig_l.clamp_all();
        let slot = rig_l.active_mic().clone();
        let pat = slot.effective_pattern(mics);
        let dist = (slot.offset_m[0].powi(2) + slot.offset_m[1].powi(2) + slot.offset_m[2].powi(2))
            .sqrt()
            .max(0.20) as f64;

        let (cap_l, cap_r, plan_ref) = if is_full_mix && raw_before.is_true_stereo() {
            let base_src = rig_l.source_pos_m();
            let mut rig_left = rig_l.clone();
            let mut rig_right = rig_l.clone();
            rig_left.source_lock_center_xy = false;
            rig_right.source_lock_center_xy = false;
            rig_left.set_source_pos_m([base_src[0] - 0.32, base_src[1], base_src[2]]);
            rig_right.set_source_pos_m([base_src[0] + 0.32, base_src[1], base_src[2]]);
            let plan_l =
                capture_paths_6band(&rig_left, sources, mics, surfaces, 2, Timing::Physical);
            let plan_r =
                capture_paths_6band(&rig_right, sources, mics, surfaces, 2, Timing::Physical);
            let rl = render_capture_6band(&stage1_l, sr, &plan_l);
            let rr = render_capture_6band(&stage1_r, sr, &plan_r);
            (rl, rr, plan_l)
        } else {
            let mono_in: Vec<f32> = (0..n)
                .map(|i| (0.5 * (clean_s(stage1_l[i]) + clean_s(stage1_r[i]))) as f32)
                .collect();
            let mut rig_ear_l = rig_l.clone();
            let mut rig_ear_r = rig_l.clone();
            if rig_l.room_preset != RoomPreset::Direct {
                rig_ear_l.active_mic_mut().offset_m[0] -= 0.08;
                rig_ear_r.active_mic_mut().offset_m[0] += 0.08;
                rig_ear_l.clamp_all();
                rig_ear_r.clamp_all();
            }
            let plan_l =
                capture_paths_6band(&rig_ear_l, sources, mics, surfaces, 3, Timing::Physical);
            let plan_r =
                capture_paths_6band(&rig_ear_r, sources, mics, surfaces, 3, Timing::Physical);
            let rl = render_capture_6band(&mono_in, sr, &plan_l);
            let rr = render_capture_6band(&mono_in, sr, &plan_r);
            (rl, rr, plan_l)
        };

        let mut prox_l = ProximityFilter::new(sr, pat, dist, plan_ref.speed_of_sound_mps);
        let mut prox_r = ProximityFilter::new(sr, pat, dist, plan_ref.speed_of_sound_mps);
        let mut fdn_l = build_late_fdn_for_rig(
            &rig_l,
            surfaces,
            sr,
            plan_ref.speed_of_sound_mps,
            dist,
            plan_ref.first_reflection_s.unwrap_or(0.018),
        );
        let mut fdn_r = build_late_fdn_for_rig(
            &rig_l,
            surfaces,
            sr,
            plan_ref.speed_of_sound_mps * 1.003,
            dist,
            plan_ref.first_reflection_s.unwrap_or(0.018) + 0.0013,
        );

        let comp_gamma = 0.85 * f64::from(cfg.distance_loudness_comp);
        let dist_makeup = (dist / 0.6096).powf(comp_gamma).clamp(0.5, 12.0);

        let mut out_l = Vec::with_capacity(n);
        let mut out_r = Vec::with_capacity(n);
        for i in 0..n {
            let dl = prox_l.process(clean_s(*cap_l.get(i).unwrap_or(&0.0)));
            let dr = prox_r.process(clean_s(*cap_r.get(i).unwrap_or(&0.0)));
            let tail_l = fdn_l.as_mut().map_or(0.0, |f| f.tick(clean_s(stage1_l[i])));
            let tail_r = fdn_r.as_mut().map_or(0.0, |f| f.tick(clean_s(stage1_r[i])));
            out_l.push(((dl + tail_l) * dist_makeup) as f32);
            out_r.push(((dr + tail_r) * dist_makeup) as f32);
        }
        (out_l, out_r)
    };

    let raw_bs = measure_bs1770(&[&raw_l[..n], &raw_r[..n]], f64::from(sr));
    let studio_bs = measure_bs1770(&[&stage2_l, &stage2_r], f64::from(sr));
    let match_db = if raw_bs.integrated_lufs.is_finite()
        && studio_bs.integrated_lufs.is_finite()
        && raw_bs.integrated_lufs > -65.0
        && studio_bs.integrated_lufs > -65.0
    {
        normalize_gain_db_peak_limited(
            studio_bs.integrated_lufs,
            raw_bs.integrated_lufs,
            studio_bs.true_peak_dbtp,
            -1.0,
        )
        .clamp(-12.0, 12.0)
    } else {
        0.0
    };
    let match_lin = 10.0_f64.powf(match_db / 20.0);
    for s in &mut stage2_l {
        *s = (clean_s(*s) * match_lin) as f32;
    }
    for s in &mut stage2_r {
        *s = (clean_s(*s) * match_lin) as f32;
    }

    if let Some(mut limiter) = create_effect("limiter", sr as f32, 2) {
        let _ = limiter.set_param("ceiling", -1.0);
        let _ = limiter.set_param("release", 60.0);
        let _ = limiter.set_param("true_peak", 1.0);
        let lim_lat = limiter.latency();
        if lim_lat == 0 {
            limiter.process(&mut [&mut stage2_l, &mut stage2_r]);
        } else {
            stage2_l.resize(n + lim_lat, 0.0);
            stage2_r.resize(n + lim_lat, 0.0);
            limiter.process(&mut [&mut stage2_l, &mut stage2_r]);
            stage2_l.drain(0..lim_lat);
            stage2_r.drain(0..lim_lat);
        }
    }

    let after_metrics = measure_layer_metrics(&stage2_l, Some(&stage2_r), sr, None);
    let cmp = BeforeAfterMetricsComparison {
        before: before_metrics,
        after: after_metrics,
        loudness_match_gain_db: match_db,
        export_target_lufs: raw_bs.integrated_lufs.clamp(-36.0, -9.0),
        export_ceiling_dbtp: -1.0,
        export_bit_depth: 24,
    };

    if cfg.hear_studio_result {
        (stage2_l, stage2_r, cmp)
    } else {
        (raw_l[..n].to_vec(), raw_r[..n].to_vec(), cmp)
    }
}

impl AppSession {
    /// Rebuild `live_graded_overlay` through the Guided Studio acoustic pipeline (`De-Bake` ->
    /// `Re-Bloom` -> `3-D Room + Constrained Polar + Proximity` -> `BS.1770 -1.0 dBTP`), applying
    /// a `60 ms` equal-power cosine crossfade when baking after a live slider drag.
    pub fn rebuild_guided_studio_artifact(
        &mut self,
        fast_drag_preview: bool,
        crossfade_from_prev: bool,
    ) -> Option<Arc<AudioArtifact>> {
        let before = self.source.clone()?;
        self.guided_studio.guided_pipeline_active = true;
        let prev_overlay = self.live_graded_overlay.clone();
        let (mut out_l, mut out_r, cmp) = render_guided_studio_stereo(
            &before,
            self.guided_studio,
            &self.rig,
            &self.sources,
            &self.mics,
            &self.surfaces,
            fast_drag_preview,
        );
        if let (true, Some(prev)) = (crossfade_from_prev, &prev_overlay) {
            let prev_l = prev.samples.as_ref();
            let prev_r = prev.right_samples.as_deref().unwrap_or(prev_l);
            let fade_frames = ((f64::from(before.sample_rate) * 0.060).round() as usize).max(64);
            crossfade_stereo_equal_power(prev_l, prev_r, &mut out_l, &mut out_r, fade_frames);
        }
        self.last_layer_comparison = Some(cmp);
        let id = self.allocate_artifact_id();
        let tag = format!(
            "guided_studio:{:?}:rem{:.2}:air{:.2}:mic{}:room{:?}",
            self.guided_studio.source_routing,
            self.guided_studio.original_reverb_remnant,
            self.guided_studio.rebloom_air_amount,
            self.rig.active_mic().catalog_index,
            self.rig.room_preset,
        );
        let art = AudioArtifact::new_stereo(
            id,
            before.origin,
            before.sample_rate,
            out_l,
            out_r,
            Some(before.id),
            tag,
        )
        .ok()?;
        let arc = Arc::new(art);
        self.live_graded_overlay = Some(arc.clone());
        Some(arc)
    }
}

#[cfg(test)]
#[path = "guided_studio_dsp_tests.rs"]
mod tests;
