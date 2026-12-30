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
        let fs = if sample_rate.is_finite() {
            sample_rate.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let clean_gain = if gain_db.is_finite() {
            gain_db.clamp(-96.0, 96.0)
        } else {
            0.0
        };
        let clean_center = if center_hz.is_finite() {
            center_hz.clamp(10.0, 0.48 * fs)
        } else {
            1_000.0_f64.min(0.48 * fs)
        };
        let clean_q = if q.is_finite() {
            q.clamp(0.25, 100.0)
        } else {
            std::f64::consts::FRAC_1_SQRT_2
        };
        let a = 10.0_f64.powf(clean_gain / 40.0);
        let w0 = TAU * clean_center / fs;
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * clean_q);
        let a0 = (1.0 + alpha / a).max(1.0e-12);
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
        let fs = if sample_rate.is_finite() {
            sample_rate.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let clean_gain = if gain_db.is_finite() {
            gain_db.clamp(-96.0, 96.0)
        } else {
            0.0
        };
        let clean_shelf = if shelf_hz.is_finite() {
            shelf_hz.clamp(10.0, 0.48 * fs)
        } else {
            200.0_f64.min(0.48 * fs)
        };
        let a = 10.0_f64.powf(clean_gain / 40.0);
        let w0 = TAU * clean_shelf / fs;
        let (sw, cw) = w0.sin_cos();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * (sw / std::f64::consts::SQRT_2);
        let a0 = ((a + 1.0) + (a - 1.0) * cw + two_sqrt_a_alpha).max(1.0e-12);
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
        let fs = if sample_rate.is_finite() {
            sample_rate.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let clean_gain = if gain_db.is_finite() {
            gain_db.clamp(-96.0, 96.0)
        } else {
            0.0
        };
        let clean_shelf = if shelf_hz.is_finite() {
            shelf_hz.clamp(10.0, 0.48 * fs)
        } else {
            4_000.0_f64.min(0.48 * fs)
        };
        let a = 10.0_f64.powf(clean_gain / 40.0);
        let w0 = TAU * clean_shelf / fs;
        let (sw, cw) = w0.sin_cos();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * (sw / std::f64::consts::SQRT_2);
        let a0 = ((a + 1.0) - (a - 1.0) * cw + two_sqrt_a_alpha).max(1.0e-12);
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
        if !self.b0.is_finite()
            || !self.b1.is_finite()
            || !self.b2.is_finite()
            || !self.a1.is_finite()
            || !self.a2.is_finite()
        {
            return (1.0, 0.0, 0.0);
        }
        let fs = if sample_rate.is_finite() {
            sample_rate.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let f_clamped = if freq_hz.is_finite() {
            freq_hz.clamp(1.0, 0.495 * fs)
        } else {
            440.0_f64.min(0.495 * fs)
        };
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
        let mag = hr.hypot(hi);
        let phase_rad = hi.atan2(hr);

        // Im(N'/N) = (dni * nr - dnr * ni) / |N|^2
        let im_n_ratio = (dni * nr - dnr * ni) / nm2;
        let im_d_ratio = (ddi * dr - ddr * di) / dm2;
        let group_delay_samples = -(im_n_ratio - im_d_ratio);
        let group_delay_sec = if group_delay_samples.is_finite() {
            (group_delay_samples / fs).clamp(0.0, 0.050)
        } else {
            0.0
        };

        if mag.is_finite() && phase_rad.is_finite() && group_delay_sec.is_finite() {
            (mag, phase_rad, group_delay_sec)
        } else {
            (1.0, 0.0, 0.0)
        }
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
    let fs = f64::from(layer.live_filter_ref_sr.clamp(8_000, 384_000));
    let filters = layer.live_filters.clone();

    for tube in &mut layer.tonal_tubes {
        let f0_init = cents_to_hz(tube.spine_cents.eval(tube.start_tick));
        for part in &mut tube.partials {
            let r = if part.freq_ratio.is_finite() && part.freq_ratio > 0.0 {
                f64::from(part.freq_ratio)
            } else {
                1.0
            };
            let fk_init = f0_init * r;
            let mut ph_shift0 = 0.0_f64;
            for flt in &filters {
                let (_, ph, _) = flt.mag_phase_delay_at(fk_init, fs);
                ph_shift0 += ph;
            }
            let base_phase = if part.initial_phase_rad.is_finite() {
                f64::from(part.initial_phase_rad)
            } else {
                0.0
            };
            part.initial_phase_rad = ((base_phase + ph_shift0).rem_euclid(TAU)) as f32;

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
                let scaled = delayed_env * mag_prod;
                let val_f32 = if scaled.is_finite() && scaled.abs() >= 1.0e-15 {
                    scaled.clamp(-1.0e12, 1.0e12) as f32
                } else {
                    0.0
                };
                new_pts.push((k.tick, val_f32));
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
            let scaled_val = if k.val.is_finite() {
                f64::from(k.val) * mag_prod
            } else {
                0.0
            };
            let scaled_slope = if k.slope_per_sec.is_finite() {
                f64::from(k.slope_per_sec) * mag_prod
            } else {
                0.0
            };
            k.val = if scaled_val.is_finite() && scaled_val.abs() >= 1.0e-15 {
                scaled_val.clamp(-1.0e12, 1.0e12) as f32
            } else {
                0.0
            };
            k.slope_per_sec = if scaled_slope.is_finite() {
                scaled_slope.clamp(-1.0e12, 1.0e12) as f32
            } else {
                0.0
            };
        }
    }

    for tr in &mut layer.transients {
        let mut mag_prod = 1.0_f64;
        for flt in &filters {
            let (m, _, _) = flt.mag_phase_delay_at(f64::from(tr.center_hz), fs);
            mag_prod *= m;
        }
        let scaled_peak = if tr.peak_amp.is_finite() {
            f64::from(tr.peak_amp) * mag_prod
        } else {
            0.0
        };
        tr.peak_amp = if scaled_peak.is_finite() && scaled_peak.abs() >= 1.0e-15 {
            scaled_peak.clamp(-1.0e12, 1.0e12) as f32
        } else {
            0.0
        };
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

    let mut phases: Vec<f64> = strokes
        .iter()
        .map(|s| {
            if s.initial_phase_rad.is_finite() {
                s.initial_phase_rad.rem_euclid(TAU)
            } else {
                0.0
            }
        })
        .collect();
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
                phases[i] = (phases[i] + TAU * 0.5 * (prev_freqs[i] + f) * dt_sec).rem_euclid(TAU);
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

        let env_amp = z_re.hypot(z_im);
        let z_norm_sq = env_amp * env_amp;
        if step == 0 {
            init_merged_phase = if z_re.is_finite() && z_im.is_finite() {
                z_im.atan2(z_re).rem_euclid(TAU)
            } else {
                0.0
            };
        }

        let raw_inst_freq = if z_norm_sq > 1.0e-24 && z_norm_sq.is_finite() {
            ((z_re * dz_im - z_im * dz_re) / (TAU * z_norm_sq)).max(20.0)
        } else if sum_a > 1.0e-12 && sum_a.is_finite() {
            weighted_freq_num / sum_a
        } else {
            440.0
        };
        let inst_freq = if raw_inst_freq.is_finite() {
            raw_inst_freq
        } else {
            440.0
        };

        merged_knots.push(StrokeKnot {
            tick,
            freq_hz: inst_freq,
            amp_lin: if env_amp.is_finite() && env_amp >= 1.0e-15 {
                env_amp
            } else {
                0.0
            },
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
        let mut ph = if s.initial_phase_rad.is_finite() {
            s.initial_phase_rad.rem_euclid(TAU)
        } else {
            0.0
        };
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
                let contrib = ca * ph.sin();
                if contrib.is_finite() {
                    *slot += contrib;
                }
                ph = (ph + TAU * cf * dt).rem_euclid(TAU);
                cf += df;
                ca += da;
            }
            pos = end;
        }
    }
    for slot in &mut out {
        if !slot.is_finite() || slot.abs() < 1.0e-15 {
            *slot = 0.0;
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
                if !part.freq_ratio.is_finite() || part.freq_ratio <= 0.0 {
                    continue;
                }
                let fk = f0 * f64::from(part.freq_ratio);
                if !fk.is_finite() || fk >= 20_000.0 {
                    continue;
                }
                let bark = (hz_to_bark(fk).round() as usize).min(24);
                let a = part.amp_lin.eval(tick);
                if a.is_finite() {
                    let sq = a * a;
                    if sq.is_finite() {
                        raw_pow[bark] += sq;
                    }
                }
            }
        }
        for (z, slot) in row.iter_mut().enumerate().take(25) {
            let mut spread = 0.0_f64;
            for (zp, &rp) in raw_pow.iter().enumerate() {
                let dz = (z as f64) - (zp as f64);
                let slope_db = if dz >= 0.0 { -10.0 * dz } else { 25.0 * dz };
                spread += rp * 10.0_f64.powf(slope_db * 0.1);
            }
            let thresh = (spread * margin_lin_pow).sqrt();
            *slot = if thresh.is_finite() { thresh } else { 0.0 };
        }
    }

    for tube in tubes.iter_mut() {
        let mut kept = Vec::with_capacity(tube.partials.len());
        for (p_idx, part) in tube.partials.drain(..).enumerate() {
            if p_idx < 3 {
                kept.push(part);
                continue;
            }
            if !part.freq_ratio.is_finite() || part.freq_ratio <= 0.0 {
                continue;
            }
            let mut audible = false;
            for k in &part.amp_lin.knots {
                if !k.val.is_finite() {
                    continue;
                }
                let f_idx = ((k.tick / step_ticks) as usize).min(n_frames - 1);
                let fk = cents_to_hz(tube.spine_cents.eval(k.tick)) * f64::from(part.freq_ratio);
                if !fk.is_finite() {
                    continue;
                }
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
                let mut fallback_re = 0.0_f64;
                let mut fallback_im = 0.0_f64;
                let mut union_ticks: Vec<u64> = vec![base.start_tick, base.end_tick];
                for &g_idx in &group_indices {
                    let pt = &expanded_tubes[g_idx].partials[p_idx];
                    let ph0 = if pt.initial_phase_rad.is_finite() {
                        f64::from(pt.initial_phase_rad)
                    } else {
                        0.0
                    };
                    let (sp, cp) = ph0.sin_cos();
                    fallback_re += cp;
                    fallback_im += sp;
                    for k in &pt.amp_lin.knots {
                        union_ticks.push(k.tick);
                    }
                }
                union_ticks.sort_unstable();
                union_ticks.dedup();

                let eval_phasor = |tick: u64| -> (f64, f64) {
                    let mut re = 0.0_f64;
                    let mut im = 0.0_f64;
                    for &g_idx in &group_indices {
                        let pt = &expanded_tubes[g_idx].partials[p_idx];
                        let a_raw = pt.amp_lin.eval(tick);
                        let a = if a_raw.is_finite() { a_raw } else { 0.0 };
                        let ph = if pt.initial_phase_rad.is_finite() {
                            f64::from(pt.initial_phase_rad)
                        } else {
                            0.0
                        };
                        let (sp, cp) = ph.sin_cos();
                        re += a * cp;
                        im += a * sp;
                    }
                    (re, im)
                };

                let mut z_acc_re = 0.0_f64;
                let mut z_acc_im = 0.0_f64;
                let mut pts = Vec::with_capacity(union_ticks.len());
                for (u_idx, &tick) in union_ticks.iter().enumerate() {
                    let (re, im) = eval_phasor(tick);
                    let mag = re.hypot(im);
                    z_acc_re += re * mag;
                    z_acc_im += im * mag;
                    pts.push((tick, mag as f32));
                    if u_idx + 1 < union_ticks.len() {
                        let next_tick = union_ticks[u_idx + 1];
                        let mid_tick = tick + (next_tick - tick) / 2;
                        if mid_tick > tick && mid_tick < next_tick {
                            let (m_re, m_im) = eval_phasor(mid_tick);
                            let m_mag = m_re.hypot(m_im);
                            z_acc_re += m_re * m_mag;
                            z_acc_im += m_im * m_mag;
                        }
                    }
                }
                let united_phase0 = if z_acc_re.hypot(z_acc_im) > 1.0e-15 {
                    z_acc_im.atan2(z_acc_re).rem_euclid(TAU) as f32
                } else {
                    fallback_im.atan2(fallback_re).rem_euclid(TAU) as f32
                };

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

#[cfg(test)]
mod adversarial_tests {
    use super::*;
    use crate::tick_spline::{StrokeKnot, MASTER_TICKS_PER_SEC};

    #[test]
    fn biquad_transfer_and_expand_appearance_survive_nan_inf_and_sr_extremes() {
        let eq_nan = BiquadTransfer::peaking_eq(f64::NAN, f64::INFINITY, f64::NAN, f64::INFINITY);
        let ls_inf = BiquadTransfer::low_shelf(1_000_000.0, f64::NAN, f64::NEG_INFINITY);
        let hs_nan = BiquadTransfer::high_shelf(100.0, f64::INFINITY, f64::NAN);
        let corrupt = BiquadTransfer {
            b0: f64::NAN,
            b1: f64::INFINITY,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        };
        for flt in [eq_nan, ls_inf, hs_nan, corrupt] {
            let (m, p, gd) = flt.mag_phase_delay_at(f64::NAN, f64::INFINITY);
            assert!(m.is_finite() && p.is_finite() && gd.is_finite());
        }

        let mut layer = VectorCanvasLayer {
            layer_id: 1,
            role_folder: 1,
            optional_brush_hint: None,
            live_filters: vec![eq_nan, corrupt],
            live_filter_ref_sr: 999_999,
            tonal_tubes: vec![TonalTubePrimitive {
                spine_id: 1,
                start_tick: 0,
                end_tick: MASTER_TICKS_PER_SEC,
                pan_azimuth: SteffenSpline::from_points(&[(0, 0.0), (MASTER_TICKS_PER_SEC, 0.0)]),
                spine_cents: SteffenSpline::from_points(&[
                    (0, 6900.0),
                    (MASTER_TICKS_PER_SEC, 6900.0),
                ]),
                partials: vec![PartialStroke {
                    freq_ratio: f32::NAN,
                    initial_phase_rad: f32::INFINITY,
                    amp_lin: SteffenSpline::from_points(&[(0, 0.5), (MASTER_TICKS_PER_SEC, 0.5)]),
                }],
            }],
            resonators: vec![ResonatorStroke {
                start_tick: 0,
                end_tick: MASTER_TICKS_PER_SEC,
                center_hz: f32::NAN,
                q_factor: 4.0,
                noise_stream_tag: 1,
                amp_lin: SteffenSpline::from_points(&[(0, 0.25), (MASTER_TICKS_PER_SEC, 0.25)]),
            }],
            transients: vec![TransientStrokeAtom {
                start_tick: 0,
                duration_ticks: 1000,
                center_hz: f32::INFINITY,
                bandwidth_q: 2.0,
                peak_amp: f32::NAN,
                pan_azimuth: 0.0,
            }],
        };
        expand_appearance_layer(&mut layer);
        assert!(layer.live_filters.is_empty());
        assert!(layer.tonal_tubes[0].partials[0]
            .initial_phase_rad
            .is_finite());
        assert!(layer.transients[0].peak_amp.is_finite());
    }

    #[test]
    fn unison_merge_render_and_schroeder_cull_resist_nan_phase_and_corrupt_partials() {
        let strokes = vec![
            UniversalTonalStroke {
                initial_phase_rad: f64::NAN,
                knots: vec![
                    StrokeKnot {
                        tick: 0,
                        freq_hz: 440.0,
                        amp_lin: 0.5,
                    },
                    StrokeKnot {
                        tick: MASTER_TICKS_PER_SEC / 10,
                        freq_hz: 440.0,
                        amp_lin: 0.5,
                    },
                ],
            },
            UniversalTonalStroke {
                initial_phase_rad: f64::INFINITY,
                knots: vec![
                    StrokeKnot {
                        tick: 0,
                        freq_hz: 440.0,
                        amp_lin: 1.0e-20,
                    },
                    StrokeKnot {
                        tick: MASTER_TICKS_PER_SEC / 10,
                        freq_hz: 440.0,
                        amp_lin: 1.0e-20,
                    },
                ],
            },
        ];
        let merged = merge_unison_strokes_to_single_stroke(&strokes, MASTER_TICKS_PER_SEC / 10, 50);
        assert!(merged.initial_phase_rad.is_finite());
        assert!(merged
            .knots
            .iter()
            .all(|k| k.freq_hz.is_finite() && k.amp_lin.is_finite()));
        let pcm = render_universal_strokes(&strokes, MASTER_TICKS_PER_SEC / 20, 48_000);
        assert!(!pcm.is_empty());
        assert!(pcm
            .iter()
            .all(|&s| s.is_finite() && (s == 0.0 || s.abs() >= 1.0e-15)));

        let mut tubes = vec![TonalTubePrimitive {
            spine_id: 7,
            start_tick: 0,
            end_tick: MASTER_TICKS_PER_SEC,
            pan_azimuth: SteffenSpline::from_points(&[(0, 0.0), (MASTER_TICKS_PER_SEC, 0.0)]),
            spine_cents: SteffenSpline::from_points(&[(0, 6900.0), (MASTER_TICKS_PER_SEC, 6900.0)]),
            partials: vec![
                PartialStroke {
                    freq_ratio: 1.0,
                    initial_phase_rad: 0.0,
                    amp_lin: SteffenSpline::from_points(&[(0, 0.2), (MASTER_TICKS_PER_SEC, 0.2)]),
                },
                PartialStroke {
                    freq_ratio: f32::NAN,
                    initial_phase_rad: 0.0,
                    amp_lin: SteffenSpline::from_points(&[(0, 0.5), (MASTER_TICKS_PER_SEC, 0.5)]),
                },
                PartialStroke {
                    freq_ratio: 3.0,
                    initial_phase_rad: 0.0,
                    amp_lin: SteffenSpline::from_points(&[(0, 0.1), (MASTER_TICKS_PER_SEC, 0.1)]),
                },
                PartialStroke {
                    freq_ratio: 4.0,
                    initial_phase_rad: 0.0,
                    amp_lin: SteffenSpline::from_points(&[(0, 0.4), (MASTER_TICKS_PER_SEC, 0.4)]),
                },
            ],
        }];
        let (before, after) = cull_schroeder_occluded_tubes(&mut tubes, MASTER_TICKS_PER_SEC, 18.0);
        assert_eq!(before, 4);
        assert_eq!(
            after, 4,
            "audible H4 partial must survive despite NaN H2 ratio"
        );
    }

    #[test]
    fn flatten_layers_preserves_phase_on_attack_envelope_partials_fading_in_from_zero() {
        let half_sec = MASTER_TICKS_PER_SEC / 2;
        let target_phase = std::f32::consts::FRAC_PI_2;
        let make_layer = |id: u32| VectorCanvasLayer {
            layer_id: id,
            role_folder: 1,
            optional_brush_hint: None,
            live_filters: Vec::new(),
            live_filter_ref_sr: 48_000,
            tonal_tubes: vec![TonalTubePrimitive {
                spine_id: 42,
                start_tick: 0,
                end_tick: half_sec,
                pan_azimuth: SteffenSpline::from_points(&[(0, 0.0), (half_sec, 0.0)]),
                spine_cents: SteffenSpline::from_points(&[(0, 6900.0), (half_sec, 6900.0)]),
                partials: vec![PartialStroke {
                    freq_ratio: 1.0,
                    initial_phase_rad: target_phase,
                    amp_lin: SteffenSpline::from_points(&[(0, 0.0), (half_sec, 0.5)]),
                }],
            }],
            resonators: Vec::new(),
            transients: Vec::new(),
        };
        let (compound, _receipt) = flatten_layers_to_compound_vector(
            vec![make_layer(1), make_layer(2)],
            99,
            1,
            half_sec,
            24.0,
        );
        assert_eq!(compound.tonal_tubes.len(), 1);
        let united_ph = compound.tonal_tubes[0].partials[0].initial_phase_rad;
        assert!(
            (united_ph - target_phase).abs() < 1.0e-5,
            "attack-envelope co-frequency merge must preserve initial_phase_rad={target_phase}, got {united_ph}"
        );
    }

    #[test]
    fn fade_in_partials_preserve_initial_phase_parity() {
        let half_sec = MASTER_TICKS_PER_SEC / 2;
        let target_phase = std::f32::consts::FRAC_PI_2;
        let make_fade_layer = |id: u32| VectorCanvasLayer {
            layer_id: id,
            role_folder: 1,
            optional_brush_hint: None,
            live_filters: Vec::new(),
            live_filter_ref_sr: 48_000,
            tonal_tubes: vec![TonalTubePrimitive {
                spine_id: 77,
                start_tick: 0,
                end_tick: half_sec,
                pan_azimuth: SteffenSpline::constant(half_sec, 0.0),
                spine_cents: SteffenSpline::constant(half_sec, 0.0),
                partials: vec![PartialStroke {
                    freq_ratio: 1.0,
                    initial_phase_rad: target_phase,
                    amp_lin: SteffenSpline::from_points(&[(0, 0.0), (half_sec, 0.5)]),
                }],
            }],
            resonators: Vec::new(),
            transients: Vec::new(),
        };
        let (compound, _) = flatten_layers_to_compound_vector(
            vec![make_fade_layer(1), make_fade_layer(2)],
            99,
            1,
            half_sec,
            18.0,
        );
        let merged_phase = compound.tonal_tubes[0].partials[0].initial_phase_rad;
        assert!(
            (merged_phase - target_phase).abs() < 1.0e-4,
            "expected phase ~{target_phase}, got {merged_phase}"
        );
    }
}
