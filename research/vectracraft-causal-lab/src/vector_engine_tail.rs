// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Pre-Knee Multi-Harmonic Organic `Capture-Tail` Extrapolator and Physical Test Note Synthesizer
//! (`docs/bible/02_VECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md` Section 15, Laws 18 & 24.2–24.3).

use std::f64::consts::PI;

use super::{
    rms_db, BRIDGE_POLARIZATION_SPLIT_CENTS, BRIDGE_POL_WEIGHT_A, BRIDGE_POL_WEIGHT_B,
    CROSSFADE_WINDOW_S, MIN_TAIL_OVERTONE_RATIOS, NATURAL_PITCH_RELAX_CENTS, N_TAIL_HARMONICS,
    PRE_KNEE_LOOKBACK_S,
};

/// Harmonic Phasor Anchor for Organic Tail Extrapolation.
#[derive(Clone, Copy, Debug)]
pub struct HarmonicPhasorAnchor {
    pub m: usize,
    pub amplitude: f64,
    pub phase: f64,
    pub damping_alpha_a: f64,
    pub damping_alpha_b: f64,
}

/// Pre-Knee Multi-Harmonic Organic `Capture-Tail` Extrapolator (Laws 18 & 24.2–24.3, Sec. 15).
#[derive(Clone, Debug)]
pub struct OrganicTailExtrapolator {
    pub sample_rate: f64,
    pub f0_anchor: f64,
    pub lookback_samples: usize,
    pub crossfade_samples: usize,
    pub beta_rel: f64,
}

impl OrganicTailExtrapolator {
    /// Construct tail extrapolator with specified anchor fundamental and sample rate.
    pub fn new(f0_anchor: f64, sample_rate: f64) -> Self {
        let safe_fs = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate.clamp(1.0, 384_000.0)
        } else {
            44_100.0
        };
        let safe_f0 = if f0_anchor.is_finite() && f0_anchor > 0.0 {
            f0_anchor.clamp(20.0, (0.45 * safe_fs).max(20.0))
        } else {
            110.0
        };
        let lookback = ((PRE_KNEE_LOOKBACK_S * safe_fs).round() as usize).max(32);
        let xf = ((CROSSFADE_WINDOW_S * safe_fs).round() as usize).max(16);
        Self {
            sample_rate: safe_fs,
            f0_anchor: safe_f0,
            lookback_samples: lookback,
            crossfade_samples: xf,
            beta_rel: 1.85,
        }
    }

    /// Detect abrupt noise-gate chop (`> 18 dB` drop in `< 30 ms`) and return chop index.
    pub fn detect_gate_chop(&self, signal: &[f64]) -> Option<usize> {
        let n = signal.len();
        let safe_fs = if self.sample_rate.is_finite() && self.sample_rate > 0.0 {
            self.sample_rate.clamp(1.0, 384_000.0)
        } else {
            44_100.0
        };
        let win_30ms = ((0.030 * safe_fs) as usize).max(8);
        if n < win_30ms.saturating_mul(2) {
            return None;
        }

        let mut rms_curve = Vec::with_capacity(n / win_30ms);
        for chunk in signal.chunks(win_30ms) {
            rms_curve.push(rms_db(chunk));
        }

        for i in 1..rms_curve.len() {
            let drop = rms_curve[i - 1] - rms_curve[i];
            if drop >= 18.0 && rms_curve[i - 1] > -55.0 {
                return Some(i * win_30ms);
            }
        }

        None
    }

    /// Extract complex harmonic phasors ahead of the gate knee, enforcing the natural string
    /// overtone floor `|Z_m| >= rho_{m,min} |Z_1|` locked to measured phase `theta_m` (Sec. 15.2).
    pub fn extract_anchors(&self, signal: &[f64], anchor_idx: usize) -> Vec<HarmonicPhasorAnchor> {
        let mut anchors = Vec::with_capacity(N_TAIL_HARMONICS);
        let n = signal.len();
        let safe_fs = if self.sample_rate.is_finite() && self.sample_rate > 0.0 {
            self.sample_rate.clamp(1.0, 384_000.0)
        } else {
            44_100.0
        };
        let safe_f0 = if self.f0_anchor.is_finite() && self.f0_anchor > 0.0 {
            self.f0_anchor.clamp(20.0, (0.45 * safe_fs).max(20.0))
        } else {
            110.0
        };
        let win_size = ((0.045 * safe_fs) as usize).max(32);
        let start = anchor_idx.saturating_sub(win_size);
        let end = anchor_idx.saturating_add(win_size).min(n);
        let len = end.saturating_sub(start);
        if len == 0 {
            return anchors;
        }

        let b_stiff = 1.2e-4_f64;
        let mut fundamental_amp = 1.0e-5_f64;

        for m in 1..=N_TAIL_HARMONICS {
            let mf = m as f64;
            let psi_m = ((1.0 + b_stiff * mf * mf) / (1.0 + b_stiff)).sqrt();
            let freq = mf * psi_m * safe_f0;
            let mut sum_re = 0.0;
            let mut sum_im = 0.0;
            for (i, &sig_i) in signal.iter().enumerate().take(end).skip(start) {
                let s_clean = if sig_i.is_finite() {
                    sig_i.clamp(-1.0e6, 1.0e6)
                } else {
                    0.0
                };
                let t_rel = ((i as isize - anchor_idx as isize) as f64) / safe_fs;
                let phase = 2.0 * PI * (freq * t_rel).fract();
                let w = 0.5 * (1.0 - (2.0 * PI * (i - start) as f64 / (len as f64)).cos());
                let val = s_clean * w;
                let (s, c) = phase.sin_cos();
                sum_re += val * c;
                sum_im -= val * s;
            }
            let raw_amp = sum_re.hypot(sum_im) / (len as f64 * 0.25).max(1.0);
            let raw_amp = if raw_amp.is_finite() { raw_amp } else { 0.0 };
            let phase = if sum_im.is_finite() && sum_re.is_finite() {
                sum_im.atan2(sum_re)
            } else {
                0.0
            };
            if m == 1 {
                fundamental_amp = raw_amp.max(1.0e-5);
            }
            let min_floor = MIN_TAIL_OVERTONE_RATIOS[m - 1] * fundamental_amp;
            let amp = raw_amp.max(min_floor);

            let alpha_base = 2.5;
            let damping_a = alpha_base * (1.0 + 0.12 * ((m - 1) as f64).powf(1.30));
            let damping_b = alpha_base * 0.88 * (1.0 + 0.15 * ((m - 1) as f64).powf(1.30));

            anchors.push(HarmonicPhasorAnchor {
                m,
                amplitude: amp,
                phase,
                damping_alpha_a: damping_a,
                damping_alpha_b: damping_b,
            });
        }

        anchors
    }

    /// Synthesize organic tail resolving smoothly below `-79 dBFS` with sample-integrated
    /// wire-tension pitch relaxation, decaying micro-vibrato, stiff-string dispersion, and
    /// dual bridge polarizations (Sec. 15.2 Eq. 704–718).
    pub fn synthesize_tail(
        &self,
        anchors: &[HarmonicPhasorAnchor],
        tail_length: usize,
    ) -> Vec<f64> {
        let mut tail = vec![0.0; tail_length];
        if tail_length == 0 || anchors.is_empty() {
            return tail;
        }
        let fs = if self.sample_rate.is_finite() && self.sample_rate > 0.0 {
            self.sample_rate.clamp(1.0, 384_000.0)
        } else {
            44_100.0
        };
        let safe_f0 = if self.f0_anchor.is_finite() && self.f0_anchor > 0.0 {
            self.f0_anchor.clamp(20.0, (0.45 * fs).max(20.0))
        } else {
            110.0
        };
        let beta_rel = if self.beta_rel.is_finite() {
            self.beta_rel.max(0.0)
        } else {
            1.85
        };
        let c_rel = NATURAL_PITCH_RELAX_CENTS;
        let tau_rel = 0.45;
        let c_vib = 1.15;
        let tau_vib = 0.38;
        let f_vib = 5.2;
        let b_stiff = 1.2e-4_f64;

        let mut phi_a: Vec<f64> = anchors
            .iter()
            .map(|a| if a.phase.is_finite() { a.phase } else { 0.0 })
            .collect();
        let mut phi_b: Vec<f64> = phi_a.clone();
        let psi: Vec<f64> = anchors
            .iter()
            .map(|a| {
                let mf = a.m.max(1) as f64;
                ((1.0 + b_stiff * mf * mf) / (1.0 + b_stiff)).sqrt()
            })
            .collect();

        let release_len = ((0.220 * fs).round() as usize).min(tail_length / 2);
        let settle_len = ((0.045 * fs).round() as usize).min(tail_length / 4);
        let taper_end = tail_length.saturating_sub(settle_len);
        let taper_start = taper_end.saturating_sub(release_len);

        for (i, tail_slot) in tail.iter_mut().enumerate().take(tail_length) {
            let tau = (i as f64) / fs;
            let vib = c_vib * (-tau / tau_vib).exp() * (2.0 * PI * f_vib * tau).sin();
            let delta_c_a = -c_rel * (1.0 - (-tau / tau_rel).exp()) + vib;
            let delta_c_b = delta_c_a + BRIDGE_POLARIZATION_SPLIT_CENTS;

            let freq_scale_a = (delta_c_a / 1200.0).exp2();
            let freq_scale_b = (delta_c_b / 1200.0).exp2();

            let rel_env_a = (-beta_rel * tau * tau).exp();
            let rel_env_b = (-0.85 * beta_rel * tau * tau).exp();

            let w_rel = if release_len > 8 && i >= taper_start {
                if i >= taper_end {
                    0.0
                } else {
                    let u = (i - taper_start) as f64 / (taper_end - taper_start) as f64;
                    let h = 0.5 * (1.0 + (PI * u).cos());
                    h * h
                }
            } else {
                1.0
            };

            let mut sample_val = 0.0;
            for (idx, anchor) in anchors.iter().enumerate() {
                if !anchor.amplitude.is_finite() {
                    continue;
                }
                let mf = anchor.m.max(1) as f64;
                let alpha_a = if anchor.damping_alpha_a.is_finite() {
                    anchor.damping_alpha_a.max(0.0)
                } else {
                    2.5
                };
                let alpha_b = if anchor.damping_alpha_b.is_finite() {
                    anchor.damping_alpha_b.max(0.0)
                } else {
                    2.2
                };
                let decay_a = (-alpha_a * tau).exp() * rel_env_a;
                let decay_b = (-alpha_b * tau).exp() * rel_env_b;

                let pol_a = BRIDGE_POL_WEIGHT_A * decay_a * phi_a[idx].cos();
                let pol_b = BRIDGE_POL_WEIGHT_B * decay_b * phi_b[idx].cos();
                sample_val += anchor.amplitude.clamp(-1.0e6, 1.0e6) * (pol_a + pol_b);

                let cyc_a = (mf * psi[idx] * safe_f0 * freq_scale_a / fs).fract();
                let cyc_b = (mf * psi[idx] * safe_f0 * freq_scale_b / fs).fract();
                let dphi_a = 2.0 * PI * cyc_a;
                let dphi_b = 2.0 * PI * cyc_b;
                phi_a[idx] = (phi_a[idx] + dphi_a + PI).rem_euclid(2.0 * PI) - PI;
                phi_b[idx] = (phi_b[idx] + dphi_b + PI).rem_euclid(2.0 * PI) - PI;
            }

            let out_val = w_rel * sample_val;
            *tail_slot = if out_val.is_finite() && out_val.abs() >= 1.0e-15 {
                out_val
            } else {
                0.0
            };
        }

        tail
    }

    /// Heal truncated note by crossfading at pre-knee handover point `t_hand = t_cut - Delta_t_pre`.
    pub fn heal_truncated_note(&self, x_open: &[f64]) -> Vec<f64> {
        let mut x_healed: Vec<f64> = x_open
            .iter()
            .map(|&v| {
                if v.is_finite() && v.abs() >= 1.0e-15 {
                    v.clamp(-1.0e6, 1.0e6)
                } else {
                    0.0
                }
            })
            .collect();
        let Some(chop_idx) = self.detect_gate_chop(&x_healed) else {
            return x_healed;
        };

        let hand_idx = chop_idx.saturating_sub(self.lookback_samples);
        let anchors = self.extract_anchors(&x_healed, hand_idx);
        let tail_len = x_healed.len().saturating_sub(hand_idx);
        let synth_tail = self.synthesize_tail(&anchors, tail_len);
        let xf_len = self.crossfade_samples.min(tail_len);

        for (i, &st) in synth_tail.iter().enumerate().take(tail_len) {
            let target_idx = hand_idx + i;
            if target_idx >= x_healed.len() {
                break;
            }
            let blended = if i < xf_len {
                let w = 0.5 * (1.0 - (PI * (i as f64) / (xf_len as f64)).cos());
                (1.0 - w) * x_healed[target_idx] + w * st
            } else {
                st
            };
            x_healed[target_idx] = if blended.is_finite() && blended.abs() >= 1.0e-15 {
                blended
            } else {
                0.0
            };
        }

        x_healed
    }
}

/// Synthesize a realistic deterministic dry string note (`duration_s >= 0.8 s`) with smooth
/// `20 ms` raised-cosine attack, multi-harmonic stiff-string dispersion, natural tension-sag
/// & downward wire-tension pitch relaxation, and smooth `C^3` phrase release resolving `< -95 dBFS`.
pub fn synthesize_physical_test_note(sample_rate: f64, f0_hz: f64, duration_s: f64) -> Vec<f64> {
    let fs = if sample_rate.is_finite() && sample_rate > 0.0 {
        sample_rate.clamp(1.0, 384_000.0)
    } else {
        44_100.0
    };
    let f0 = if f0_hz.is_finite() && f0_hz > 20.0 {
        f0_hz.clamp(20.0, (0.45 * fs).max(20.0))
    } else {
        110.0
    };
    let dur = if duration_s.is_finite() {
        duration_s.clamp(0.5, 60.0)
    } else {
        0.5
    };
    let n = ((fs * dur).round() as usize).clamp(1, 384_000 * 60);
    let weights: [f64; 16] = [
        0.50, 0.35, 0.22, 0.14, 0.095, 0.065, 0.048, 0.036, 0.028, 0.022, 0.017, 0.014, 0.011,
        0.009, 0.007, 0.006,
    ];
    let b_stiff = 1.2e-4_f64;
    let mut phases = [0.0_f64; 16];
    let mut psi = [1.0_f64; 16];
    for (idx, p_slot) in psi.iter_mut().enumerate() {
        let mf = (idx + 1) as f64;
        *p_slot = ((1.0 + b_stiff * mf * mf) / (1.0 + b_stiff)).sqrt();
    }

    let settle_len = ((0.065 * fs).round() as usize).min(n / 5);
    let release_len = ((0.240 * fs).round() as usize).min(n / 3);
    let taper_end = n.saturating_sub(settle_len);
    let taper_start = taper_end.saturating_sub(release_len);

    let mut out = vec![0.0; n];
    for (i, slot) in out.iter_mut().enumerate() {
        let t = (i as f64) / fs;
        let attack = 0.5 * (1.0 - (PI * (t / 0.020).min(1.0)).cos());
        let w_rel = if i >= taper_start {
            if i >= taper_end {
                0.0
            } else {
                let u = (i - taper_start) as f64 / (taper_end - taper_start) as f64;
                let h = 0.5 * (1.0 + (PI * u).cos());
                h * h
            }
        } else {
            1.0
        };

        let cents = 8.5 * (-t / 0.085).exp() - 5.2 * (1.0 - (-t / 0.70).exp())
            + 0.95 * (-t / 0.90).exp() * (2.0 * PI * 5.1 * t).sin();
        let f_inst = f0 * (cents / 1200.0).exp2();

        let mut acc = 0.0;
        for m_idx in 0..16 {
            let mf = (m_idx + 1) as f64;
            let alpha_m = 1.8 + 0.085 * (mf - 1.0).powf(1.45);
            acc += weights[m_idx] * (-alpha_m * t).exp() * phases[m_idx].sin();
            let dphi = 2.0 * PI * (mf * psi[m_idx] * f_inst / fs).fract();
            phases[m_idx] = (phases[m_idx] + dphi + PI).rem_euclid(2.0 * PI) - PI;
        }
        let sample = 0.55 * attack * w_rel * acc;
        *slot = if sample.is_finite() && sample.abs() >= 1.0e-15 {
            sample
        } else {
            0.0
        };
    }
    out
}
