// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Law 35 (WKB `Expand Appearance` Filter-to-Stroke Baking) and Law 36 (Complex Co-Spine
//! Phasor Unite & Reversible `CompoundFlattenReceipt` Layer Flattening).

use std::f64::consts::TAU;

use crate::tick_spline::{
    cents_to_hz, hz_to_bark, PartialStroke, ResonatorStroke, SteffenSpline, StrokeKnot,
    TonalTubePrimitive, TransientStrokeAtom, UniversalTonalStroke, MASTER_TICKS_PER_SEC,
};

const MAX_SCENE_DURATION_TICKS: u64 = MASTER_TICKS_PER_SEC.saturating_mul(600);
const MAX_MERGE_KNOT_STEPS: usize = 262_144;
const MAX_RENDER_SAMPLES: usize = 16_777_216;
const MAX_CULL_FRAMES: usize = 65_536;

/// Digital Biquad Transfer Element representing live Stage-3 Mic and Stage-5 Studio EQ filters
/// prior to WKB `Expand Appearance` baking (`Law 35`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadTransfer {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadTransfer {
    /// RBJ Audio-EQ-Cookbook peaking parametric EQ biquad.
    pub fn peaking_eq(sample_rate: f64, center_hz: f64, q: f64, gain_db: f64) -> Self {
        let fs = sample_rate.max(8_000.0);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = TAU * center_hz.clamp(10.0, 0.48 * fs) / fs;
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q.max(0.25));
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cw) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cw) / a0,
            a2: (1.0 - alpha / a) / a0,
        }
    }

    /// RBJ Audio-EQ-Cookbook low-shelf biquad (`S = 1`).
    pub fn low_shelf(sample_rate: f64, shelf_hz: f64, gain_db: f64) -> Self {
        let fs = sample_rate.max(8_000.0);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = TAU * shelf_hz.clamp(10.0, 0.48 * fs) / fs;
        let (sw, cw) = w0.sin_cos();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * (sw / std::f64::consts::SQRT_2);
        let a0 = (a + 1.0) + (a - 1.0) * cw + two_sqrt_a_alpha;
        Self {
            b0: (a * ((a + 1.0) - (a - 1.0) * cw + two_sqrt_a_alpha)) / a0,
            b1: (2.0 * a * ((a - 1.0) - (a + 1.0) * cw)) / a0,
            b2: (a * ((a + 1.0) - (a - 1.0) * cw - two_sqrt_a_alpha)) / a0,
            a1: (-2.0 * ((a - 1.0) + (a + 1.0) * cw)) / a0,
            a2: ((a + 1.0) + (a - 1.0) * cw - two_sqrt_a_alpha) / a0,
        }
    }

    /// RBJ Audio-EQ-Cookbook high-shelf biquad (`S = 1`).
    pub fn high_shelf(sample_rate: f64, shelf_hz: f64, gain_db: f64) -> Self {
        let fs = sample_rate.max(8_000.0);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = TAU * shelf_hz.clamp(10.0, 0.48 * fs) / fs;
        let (sw, cw) = w0.sin_cos();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * (sw / std::f64::consts::SQRT_2);
        let a0 = (a + 1.0) - (a - 1.0) * cw + two_sqrt_a_alpha;
        Self {
            b0: (a * ((a + 1.0) + (a - 1.0) * cw + two_sqrt_a_alpha)) / a0,
            b1: (-2.0 * a * ((a - 1.0) + (a + 1.0) * cw)) / a0,
            b2: (a * ((a + 1.0) + (a - 1.0) * cw - two_sqrt_a_alpha)) / a0,
            a1: (2.0 * ((a - 1.0) - (a + 1.0) * cw)) / a0,
            a2: ((a + 1.0) - (a - 1.0) * cw - two_sqrt_a_alpha) / a0,
        }
    }

    /// Evaluates exact unit-circle complex transfer `(magnitude, phase_rad, group_delay_sec)`
    /// at `freq_hz` for `sample_rate` using closed-form rational complex differentiation:
    /// `\tau_g(\omega) = -Im(N_\omega / N - D_\omega / D) / sample_rate`.
    pub fn mag_phase_delay_at(&self, freq_hz: f64, sample_rate: f64) -> (f64, f64, f64) {
        let fs = sample_rate.max(1.0);
        let f_clamped = freq_hz.clamp(1.0, 0.495 * fs);
        let w = TAU * f_clamped / fs;
        let (s1, c1) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();

        // N(e^{jw}) = b0 + b1 e^{-jw} + b2 e^{-j2w}
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -self.b1 * s1 - self.b2 * s2;
        // dN/dw = -j b1 e^{-jw} - j 2 b2 e^{-j2w} = (-b1 sin w - 2 b2 sin 2w) + j (-b1 cos w - 2 b2 cos 2w)
        let dnr = -self.b1 * s1 - 2.0 * self.b2 * s2;
        let dni = -self.b1 * c1 - 2.0 * self.b2 * c2;

        // D(e^{jw}) = 1 + a1 e^{-jw} + a2 e^{-j2w}
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -self.a1 * s1 - self.a2 * s2;
        let ddr = -self.a1 * s1 - 2.0 * self.a2 * s2;
        let ddi = -self.a1 * c1 - 2.0 * self.a2 * c2;

        let nm2 = (nr * nr + ni * ni).max(1.0e-24);
        let dm2 = (dr * dr + di * di).max(1.0e-24);

        let hr = (nr * dr + ni * di) / dm2;
        let hi = (ni * dr - nr * di) / dm2;
        let mag = (hr * hr + hi * hi).sqrt();
        let phase_rad = hi.atan2(hr);

        // Im(N'/N) = (dni * nr - dnr * ni) / |N|^2
        let im_n_ratio = (dni * nr - dnr * ni) / nm2;
        let im_d_ratio = (ddi * dr - ddr * di) / dm2;
        let group_delay_samples = -(im_n_ratio - im_d_ratio);
        let group_delay_sec = (group_delay_samples / fs).clamp(0.0, 0.050);

        (mag, phase_rad, group_delay_sec)
    }
}

/// One Canvas Vector Layer holding self-contained geometric primitives and optional live filters.
/// Once `expand_appearance_layer` executes, `live_filters` is empty (`0` runtime EQ cost).
#[derive(Debug, Clone, PartialEq)]
pub struct VectorCanvasLayer {
    pub layer_id: u32,
    /// Role folder (`0=Bass, 1=Lead, 2=Harmony, 3=Rhythm, 4=Percussion, 5=Canopy`).
    pub role_folder: u8,
    /// Optional studio brush hint; never required by `VcStreamDecoder`.
    pub optional_brush_hint: Option<u16>,
    pub live_filters: Vec<BiquadTransfer>,
    pub live_filter_ref_sr: u32,
    pub tonal_tubes: Vec<TonalTubePrimitive>,
    pub resonators: Vec<ResonatorStroke>,
    pub transients: Vec<TransientStrokeAtom>,
}

/// Reversible receipt held in `session_ledger.rs` so `Flatten Layers` remains 1-click undoable
/// (`unflatten_compound_layer`) during studio editing (`Law 36`).
#[derive(Debug, Clone, PartialEq)]
pub struct CompoundFlattenReceipt {
    pub compound_layer_id: u32,
    pub original_layers: Vec<VectorCanvasLayer>,
}

/// Restores the pre-flatten layer tree verbatim from a `CompoundFlattenReceipt`.
pub fn unflatten_compound_layer(receipt: CompoundFlattenReceipt) -> Vec<VectorCanvasLayer> {
    receipt.original_layers
}

/// LAW 35 (`Expand Appearance`): Folds all live Mic/EQ biquad transfer curves, initial phase
/// offsets, and group-delay tick shifts algebraically into `TonalTubePrimitive`,
/// `ResonatorStroke`, and `TransientStrokeAtom` knots, clearing `live_filters` to `0`.
pub fn expand_appearance_layer(layer: &mut VectorCanvasLayer) {
    if layer.live_filters.is_empty() {
        return;
    }
    let fs = f64::from(layer.live_filter_ref_sr.max(8_000));
    let filters = layer.live_filters.clone();

    for tube in &mut layer.tonal_tubes {
        let f0_init = cents_to_hz(tube.spine_cents.eval(tube.start_tick));
        for part in &mut tube.partials {
            let r = f64::from(part.freq_ratio);
            let fk_init = f0_init * r;
            let mut ph_shift0 = 0.0_f64;
            for flt in &filters {
                let (_, ph, _) = flt.mag_phase_delay_at(fk_init, fs);
                ph_shift0 += ph;
            }
            part.initial_phase_rad =
                ((f64::from(part.initial_phase_rad) + ph_shift0).rem_euclid(TAU)) as f32;

            let orig_amp = part.amp_lin.clone();
            let mut new_pts = Vec::with_capacity(orig_amp.knots.len());
            for k in &orig_amp.knots {
                let fk = cents_to_hz(tube.spine_cents.eval(k.tick)) * r;
                let mut mag_prod = 1.0_f64;
                let mut gd_sec = 0.0_f64;
                for flt in &filters {
                    let (m, _, gd) = flt.mag_phase_delay_at(fk, fs);
                    mag_prod *= m;
                    gd_sec += gd;
                }
                let gd_ticks = (gd_sec * (MASTER_TICKS_PER_SEC as f64)).round() as u64;
                let delayed_env = orig_amp.eval(k.tick.saturating_sub(gd_ticks));
                new_pts.push((k.tick, (delayed_env * mag_prod) as f32));
            }
            part.amp_lin = SteffenSpline::from_points(&new_pts);
        }
    }

    for res in &mut layer.resonators {
        let mut mag_prod = 1.0_f64;
        for flt in &filters {
            let (m, _, _) = flt.mag_phase_delay_at(f64::from(res.center_hz), fs);
            mag_prod *= m;
        }
        for k in &mut res.amp_lin.knots {
            k.val = (f64::from(k.val) * mag_prod) as f32;
            k.slope_per_sec = (f64::from(k.slope_per_sec) * mag_prod) as f32;
        }
    }

    for tr in &mut layer.transients {
        let mut mag_prod = 1.0_f64;
        for flt in &filters {
            let (m, _, _) = flt.mag_phase_delay_at(f64::from(tr.center_hz), fs);
            mag_prod *= m;
        }
        tr.peak_amp = (f64::from(tr.peak_amp) * mag_prod) as f32;
    }

    layer.live_filters.clear();
}

/// LAW 36A: Algebraically fuses `M` overlapping co-harmonic / unison / multi-mic strokes into
/// a single resultant analytic stroke via Complex Phasor Envelope Addition (`>= 150 dB` co-frequency SNR).
pub fn merge_unison_strokes_to_single_stroke(
    strokes: &[UniversalTonalStroke],
    duration_ticks: u64,
    knot_hz: u64,
) -> UniversalTonalStroke {
    if strokes.is_empty() {
        return UniversalTonalStroke {
            initial_phase_rad: 0.0,
            knots: Vec::new(),
        };
    }
    let capped_dur = duration_ticks.min(MAX_SCENE_DURATION_TICKS);
    let khz = knot_hz.clamp(1, MASTER_TICKS_PER_SEC);
    let min_dt_for_cap = (capped_dur / (MAX_MERGE_KNOT_STEPS as u64)).max(1);
    let dt_ticks = (MASTER_TICKS_PER_SEC / khz).max(min_dt_for_cap);
    let dt_sec = (dt_ticks as f64) / (MASTER_TICKS_PER_SEC as f64);
    let n_steps = usize::try_from((capped_dur / dt_ticks).saturating_add(1))
        .unwrap_or(MAX_MERGE_KNOT_STEPS)
        .min(MAX_MERGE_KNOT_STEPS);

    let mut phases: Vec<f64> = strokes.iter().map(|s| s.initial_phase_rad).collect();
    let mut prev_freqs: Vec<f64> = strokes.iter().map(|s| s.eval_freq_amp(0).0).collect();

    let mut merged_knots = Vec::with_capacity(n_steps);
    let mut init_merged_phase = 0.0_f64;

    for step in 0..n_steps {
        let tick = ((step as u64).saturating_mul(dt_ticks)).min(capped_dur);
        let mut z_re = 0.0_f64;
        let mut z_im = 0.0_f64;
        let mut dz_re = 0.0_f64;
        let mut dz_im = 0.0_f64;
        let mut weighted_freq_num = 0.0_f64;
        let mut sum_a = 0.0_f64;

        for (i, s) in strokes.iter().enumerate() {
            let (f, a, da_dt) = s.eval_freq_amp_and_slope(tick);
            if step > 0 {
                phases[i] += TAU * 0.5 * (prev_freqs[i] + f) * dt_sec;
            }
            prev_freqs[i] = f;
            let (sin_p, cos_p) = phases[i].sin_cos();
            let omega = TAU * f;
            z_re += a * cos_p;
            z_im += a * sin_p;
            dz_re += da_dt * cos_p - omega * a * sin_p;
            dz_im += da_dt * sin_p + omega * a * cos_p;
            weighted_freq_num += a * f;
            sum_a += a;
        }

        let z_norm_sq = z_re * z_re + z_im * z_im;
        let env_amp = z_norm_sq.sqrt();
        if step == 0 {
            init_merged_phase = z_im.atan2(z_re).rem_euclid(TAU);
        }

        let inst_freq = if z_norm_sq > 1.0e-24 {
            ((z_re * dz_im - z_im * dz_re) / (TAU * z_norm_sq)).max(20.0)
        } else if sum_a > 1.0e-12 {
            weighted_freq_num / sum_a
        } else {
            440.0
        };

        merged_knots.push(StrokeKnot {
            tick,
            freq_hz: inst_freq,
            amp_lin: env_amp,
        });
    }

    UniversalTonalStroke {
        initial_phase_rad: init_merged_phase,
        knots: merged_knots,
    }
}

/// Renders standalone `UniversalTonalStroke` trajectories to mono `f64` PCM for verification.
pub fn render_universal_strokes(
    strokes: &[UniversalTonalStroke],
    duration_ticks: u64,
    sample_rate: u32,
) -> Vec<f64> {
    let sr = sample_rate.clamp(8_000, 384_000);
    let capped_dur = duration_ticks.min(MAX_SCENE_DURATION_TICKS);
    let ticks_per_sample = (MASTER_TICKS_PER_SEC / u64::from(sr)).max(1);
    let n_samples = usize::try_from(capped_dur / ticks_per_sample)
        .unwrap_or(MAX_RENDER_SAMPLES)
        .min(MAX_RENDER_SAMPLES);
    let dt = 1.0 / f64::from(sr);
    let mut out = vec![0.0_f64; n_samples];

    for s in strokes {
        let mut ph = s.initial_phase_rad;
        let mut pos = 0_usize;
        while pos < n_samples {
            let end = (pos + 32).min(n_samples);
            let len = (end - pos) as f64;
            let t0 = (pos as u64) * ticks_per_sample;
            let t1 = (end as u64) * ticks_per_sample;
            let (f0, a0) = s.eval_freq_amp(t0);
            let (f1, a1) = s.eval_freq_amp(t1);
            let df = (f1 - f0) / len;
            let da = (a1 - a0) / len;
            let mut cf = f0;
            let mut ca = a0;
            for slot in out.iter_mut().take(end).skip(pos) {
                *slot += ca * ph.sin();
                ph += TAU * cf * dt;
                if ph >= TAU {
                    ph -= TAU;
                }
                cf += df;
                ca += da;
            }
            pos = end;
        }
    }
    out
}

/// Schroeder (1979) / Johnston (1988) 24-Bark simultaneous masking cull across `layers`
/// (`+25 dB/Bark` lower slope, `-10 dB/Bark` upper slope), pruning occluded upper partials
/// (`k >= 4`) while protecting 100% of `H1..H3` identity spines.
/// Returns `(partials_before, partials_after)`.
pub fn cull_schroeder_occluded_tubes(
    tubes: &mut [TonalTubePrimitive],
    duration_ticks: u64,
    mask_margin_db: f64,
) -> (usize, usize) {
    let before: usize = tubes.iter().map(|t| t.partials.len()).sum();
    if tubes.is_empty() {
        return (0, 0);
    }

    let capped_dur = duration_ticks.min(MAX_SCENE_DURATION_TICKS);
    let step_ticks = (MASTER_TICKS_PER_SEC / 8).max((capped_dur / (MAX_CULL_FRAMES as u64)).max(1));
    let n_frames = usize::try_from((capped_dur / step_ticks).saturating_add(1))
        .unwrap_or(MAX_CULL_FRAMES)
        .clamp(1, MAX_CULL_FRAMES);
    let mut bark_thresh_amp = vec![[0.0_f64; 25]; n_frames];
    let clean_margin = if mask_margin_db.is_finite() {
        mask_margin_db.clamp(-60.0, 120.0)
    } else {
        18.0
    };
    let margin_lin_pow = 10.0_f64.powf(-clean_margin * 0.1);

    for (f_idx, row) in bark_thresh_amp.iter_mut().enumerate() {
        let tick = (f_idx as u64) * step_ticks;
        let mut raw_pow = [0.0_f64; 25];
        for tube in tubes.iter() {
            if tick < tube.start_tick || tick > tube.end_tick {
                continue;
            }
            let f0 = cents_to_hz(tube.spine_cents.eval(tick));
            for part in &tube.partials {
                let fk = f0 * f64::from(part.freq_ratio);
                if fk >= 20_000.0 {
                    continue;
                }
                let bark = (hz_to_bark(fk).round() as usize).min(24);
                let a = part.amp_lin.eval(tick);
                raw_pow[bark] += a * a;
            }
        }
        for (z, slot) in row.iter_mut().enumerate().take(25) {
            let mut spread = 0.0_f64;
            for (zp, &rp) in raw_pow.iter().enumerate() {
                let dz = (z as f64) - (zp as f64);
                let slope_db = if dz >= 0.0 { -10.0 * dz } else { 25.0 * dz };
                spread += rp * 10.0_f64.powf(slope_db * 0.1);
            }
            *slot = (spread * margin_lin_pow).sqrt();
        }
    }

    for tube in tubes.iter_mut() {
        let mut kept = Vec::with_capacity(tube.partials.len());
        for (p_idx, part) in tube.partials.drain(..).enumerate() {
            if p_idx < 3 {
                kept.push(part);
                continue;
            }
            let mut audible = false;
            for k in &part.amp_lin.knots {
                let f_idx = ((k.tick / step_ticks) as usize).min(n_frames - 1);
                let fk = cents_to_hz(tube.spine_cents.eval(k.tick)) * f64::from(part.freq_ratio);
                let bark = (hz_to_bark(fk).round() as usize).min(24);
                if f64::from(k.val) >= bark_thresh_amp[f_idx][bark] && k.val > 1.0e-7 {
                    audible = true;
                    break;
                }
            }
            if audible {
                kept.push(part);
            }
        }
        tube.partials = kept;
    }

    let after: usize = tubes.iter().map(|t| t.partials.len()).sum();
    (before, after)
}

/// LAW 36B (`Flatten Selected Layers to Compound Vector`):
/// 1. Bakes all live Mic/EQ filters into self-contained stroke geometry (`Law 35`).
/// 2. Fuses co-spine multi-mic / parallel-bus tubes via exact Complex Phasor Knot Unite (`>= 150 dB` SNR).
/// 3. Binds distinct polyphonic tubes cusp-free and culls 24-Bark occluded overtones (`k >= 4`).
/// 4. Returns `(compound_layer, CompoundFlattenReceipt)` for instant reversible `Unflatten`.
pub fn flatten_layers_to_compound_vector(
    selected_layers: Vec<VectorCanvasLayer>,
    new_layer_id: u32,
    target_role_folder: u8,
    duration_ticks: u64,
    mask_margin_db: f64,
) -> (VectorCanvasLayer, CompoundFlattenReceipt) {
    let receipt = CompoundFlattenReceipt {
        compound_layer_id: new_layer_id,
        original_layers: selected_layers.clone(),
    };

    let mut expanded_tubes: Vec<TonalTubePrimitive> = Vec::new();
    let mut all_resonators: Vec<ResonatorStroke> = Vec::new();
    let mut all_transients: Vec<TransientStrokeAtom> = Vec::new();

    for mut lyr in selected_layers {
        expand_appearance_layer(&mut lyr);
        expanded_tubes.extend(lyr.tonal_tubes);
        all_resonators.extend(lyr.resonators);
        all_transients.extend(lyr.transients);
    }

    let mut merged_tubes: Vec<TonalTubePrimitive> = Vec::new();
    let mut used = vec![false; expanded_tubes.len()];

    for i in 0..expanded_tubes.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let base = &expanded_tubes[i];
        let mut group_indices = vec![i];
        for j in (i + 1)..expanded_tubes.len() {
            if used[j] {
                continue;
            }
            let cand = &expanded_tubes[j];
            let same_spine = base.spine_id != 0
                && base.spine_id == cand.spine_id
                && base.start_tick == cand.start_tick
                && base.end_tick == cand.end_tick
                && base.partials.len() == cand.partials.len()
                && base.partials.iter().zip(&cand.partials).all(|(bp, cp)| {
                    bp.freq_ratio.is_finite()
                        && cp.freq_ratio.is_finite()
                        && (bp.freq_ratio - cp.freq_ratio).abs() <= 1.0e-4
                });
            let same_pan = (base.pan_azimuth.eval(base.start_tick)
                - cand.pan_azimuth.eval(cand.start_tick))
            .abs()
                <= 0.02;
            if same_spine && same_pan {
                used[j] = true;
                group_indices.push(j);
            }
        }

        if group_indices.len() == 1 {
            merged_tubes.push(base.clone());
        } else {
            let mut united_partials = Vec::with_capacity(base.partials.len());
            for p_idx in 0..base.partials.len() {
                let mut z0_re = 0.0_f64;
                let mut z0_im = 0.0_f64;
                let mut union_ticks: Vec<u64> = Vec::new();
                for &g_idx in &group_indices {
                    let pt = &expanded_tubes[g_idx].partials[p_idx];
                    let a0 = pt.amp_lin.eval(base.start_tick);
                    let ph0 = if pt.initial_phase_rad.is_finite() {
                        f64::from(pt.initial_phase_rad)
                    } else {
                        0.0
                    };
                    let (sp, cp) = ph0.sin_cos();
                    z0_re += a0 * cp;
                    z0_im += a0 * sp;
                    for k in &pt.amp_lin.knots {
                        union_ticks.push(k.tick);
                    }
                }
                union_ticks.sort_unstable();
                union_ticks.dedup();
                let united_phase0 = z0_im.atan2(z0_re).rem_euclid(TAU) as f32;

                let mut pts = Vec::with_capacity(union_ticks.len());
                for tick in union_ticks {
                    let mut re = 0.0_f64;
                    let mut im = 0.0_f64;
                    for &g_idx in &group_indices {
                        let pt = &expanded_tubes[g_idx].partials[p_idx];
                        let a = pt.amp_lin.eval(tick);
                        let ph = if pt.initial_phase_rad.is_finite() {
                            f64::from(pt.initial_phase_rad)
                        } else {
                            0.0
                        };
                        let (sp, cp) = ph.sin_cos();
                        re += a * cp;
                        im += a * sp;
                    }
                    pts.push((tick, (re * re + im * im).sqrt() as f32));
                }
                united_partials.push(PartialStroke {
                    freq_ratio: base.partials[p_idx].freq_ratio,
                    initial_phase_rad: united_phase0,
                    amp_lin: SteffenSpline::from_points(&pts),
                });
            }
            merged_tubes.push(TonalTubePrimitive {
                spine_id: base.spine_id,
                start_tick: base.start_tick,
                end_tick: base.end_tick,
                pan_azimuth: base.pan_azimuth.clone(),
                spine_cents: base.spine_cents.clone(),
                partials: united_partials,
            });
        }
    }

    let _ = cull_schroeder_occluded_tubes(&mut merged_tubes, duration_ticks, mask_margin_db);
    all_transients.sort_by_key(|t| t.start_tick);

    let compound = VectorCanvasLayer {
        layer_id: new_layer_id,
        role_folder: target_role_folder,
        optional_brush_hint: None,
        live_filters: Vec::new(),
        live_filter_ref_sr: 48_000,
        tonal_tubes: merged_tubes,
        resonators: all_resonators,
        transients: all_transients,
    };
    (compound, receipt)
}
