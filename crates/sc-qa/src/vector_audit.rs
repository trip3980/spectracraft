// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Constructive Vector Re-Bodying, 24-Bark Sonority Corridor, 7-Gate Perceptual Auditor
//! & Study 12 Pure-Mono Acoustic HDR Solidification Proof Suite
//! (`docs/MATH_SPEC.md` Laws 16, 18, 19, 23–28 & Sec. 29).
//!
//! Diagnostic and solo/mute/blend auditioning layer for production `AppSession`, GPUI Right
//! Inspector gauges, and `spectracraft-qa audit-vector-layer`. Zero `.unwrap()` / `.expect()`,
//! zero mutation of Stage 1 cues or protected dry buffers.

use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

pub const N_BARK: usize = 24;
pub const BARK_EDGES_HZ: [f64; 25] = [
    20.0, 100.0, 200.0, 300.0, 400.0, 510.0, 630.0, 770.0, 920.0, 1080.0, 1270.0, 1480.0, 1720.0,
    2000.0, 2320.0, 2700.0, 3150.0, 3700.0, 4400.0, 5300.0, 6400.0, 7700.0, 9500.0, 12000.0,
    15500.0,
];
const N_MAINS_HARMONICS: usize = 7;
const SUB_F0_NOTCH_SAFETY_RATIO: f64 = 0.78;
const LAW16_ETA_CLARITY: f64 = 0.42;

/// Solo / mute / blend controls for `BaseCleanHealMask` (`x_healed`) and `VectorSonorityLayer` (`v_mid`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct VectorLayerMixControls {
    pub base_clean_solo: bool,
    pub base_clean_mute: bool,
    pub vector_layer_solo: bool,
    pub vector_layer_mute: bool,
    pub vector_blend_gain: f64,
}

impl Default for VectorLayerMixControls {
    fn default() -> Self {
        Self {
            base_clean_solo: false,
            base_clean_mute: false,
            vector_layer_solo: false,
            vector_layer_mute: false,
            vector_blend_gain: 0.38,
        }
    }
}

impl VectorLayerMixControls {
    pub fn effective_gains(self) -> (f64, f64) {
        let g_vec = if self.vector_blend_gain.is_finite() {
            self.vector_blend_gain.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if self.base_clean_solo && !self.vector_layer_solo {
            return (1.0, 0.0);
        }
        if self.vector_layer_solo && !self.base_clean_solo {
            return (0.0, 1.0);
        }
        let g_base = if self.base_clean_mute { 0.0 } else { 1.0 };
        let g_v = if self.vector_layer_mute { 0.0 } else { g_vec };
        (g_base, g_v)
    }
}

/// Law 16 24-Bark sonority corridor readout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BarkSonorityCorridorReadout {
    pub occupied_bands_9_17: Vec<usize>,
    pub low_mid_floor_margin_db: f64,
    pub low_mid_ceiling_headroom_db: f64,
    pub corridor_gain_gamma: f64,
}

/// Mandatory 7-Gate perceptual audit report (`docs/MATH_SPEC.md` Sec. 25).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SevenGatesAuditReport {
    pub gate1_tin_can_pass: bool,
    pub gate1_margin_db: f64,
    pub gate2_smooth_shelf_pass: bool,
    pub gate2_max_prominence_db: f64,
    pub gate3_mono_compatibility_pass: bool,
    pub gate3_max_downmix_error: f64,
    pub gate3_correlation: f64,
    pub gate4_click_continuity_pass: bool,
    pub gate4_max_second_diff: f64,
    pub gate4_final_tail_rms_dbfs: f64,
    pub gate5_loudness_match_pass: bool,
    pub gate5_body_delta_db: f64,
    pub gate6_mains_hum_pass: bool,
    pub gate6_max_hum_dbfs: f64,
    pub gate7_anti_sine_stream_fusion_pass: bool,
    pub gate7_overtone_ratio_db: f64,
    pub gate7_pitch_relaxation_cents: f64,
    pub all_gates_passed: bool,
}

/// Complete live vector/sonority diagnostic snapshot exposed to `AppSession` and GPUI Right Inspector.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VectorDiagnosticsSnapshot {
    pub artifact_sha256: String,
    pub estimated_f0_hz: f64,
    pub detected_grid_hz: f64,
    pub tail_chop_healed: bool,
    pub bark_corridor: BarkSonorityCorridorReadout,
    pub gates: SevenGatesAuditReport,
}

#[derive(Clone, Copy, Debug)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn notch(freq_hz: f64, q: f64, fs: f64) -> Self {
        let w0 = (2.0 * PI * freq_hz / fs).clamp(1.0e-5, PI - 1.0e-5);
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q.max(0.5));
        let a0 = 1.0 + alpha;
        Self {
            b0: 1.0 / a0,
            b1: (-2.0 * cw) / a0,
            b2: 1.0 / a0,
            a1: (-2.0 * cw) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn highpass2(freq_hz: f64, fs: f64) -> Self {
        Self::highpass2_q(freq_hz, 0.5 * 2.0_f64.sqrt(), fs)
    }

    fn highpass2_q(freq_hz: f64, q: f64, fs: f64) -> Self {
        let w0 = (2.0 * PI * freq_hz / fs).clamp(1.0e-5, PI - 1.0e-5);
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q.max(0.25));
        let a0 = 1.0 + alpha;
        let b0 = (1.0 + cw) * 0.5 / a0;
        Self {
            b0,
            b1: -(1.0 + cw) / a0,
            b2: b0,
            a1: (-2.0 * cw) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn bandpass2(center_hz: f64, q: f64, fs: f64) -> Self {
        let w0 = (2.0 * PI * center_hz / fs).clamp(1.0e-5, PI - 1.0e-5);
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q.max(0.4));
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: (-2.0 * cw) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn step(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Law 24: Faraday mains-comb pre-cleaning + sub-f0 4th-order HPF + 380–570 Hz boxiness notch.
pub struct BaseCleanHealMask {
    pub detected_grid_hz: f64,
    notches: Vec<Biquad>,
    hp_a: Biquad,
    hp_b: Biquad,
    box_bp: Biquad,
}

impl BaseCleanHealMask {
    pub fn from_auto_grid(x_raw: &[f64], f0_hz: f64, fs: f64) -> Self {
        let safe_fs = if fs.is_finite() && fs > 0.0 {
            fs.max(8000.0)
        } else {
            48_000.0
        };
        let grid_hz = detect_mains_grid_hz(x_raw, safe_fs);
        let safe_f0 = if f0_hz.is_finite() {
            f0_hz.clamp(40.0, 2000.0)
        } else {
            110.0
        };
        let mut notches = Vec::new();
        for k in 1..=N_MAINS_HARMONICS {
            let fh = (k as f64) * grid_hz;
            if fh < 0.45 * safe_fs
                && ((fh - safe_f0).abs() / safe_f0) > 0.06
                && fh < SUB_F0_NOTCH_SAFETY_RATIO * safe_f0
                && sc_core::dsp::classify_low_freq_line_from_pcm(x_raw, fh, safe_fs)
                    == sc_core::dsp::LowFreqLineVerdict::StationaryFaradayHum
            {
                // Two cascaded Q=20 notches eliminate sub-f0 transformer hum below -96 dBFS.
                notches.push(Biquad::notch(fh, 20.0, safe_fs));
                notches.push(Biquad::notch(fh, 20.0, safe_fs));
            }
        }
        let hp_cut = (0.74 * safe_f0).clamp(24.0, 220.0);
        Self {
            detected_grid_hz: grid_hz,
            notches,
            hp_a: Biquad::highpass2_q(hp_cut, 0.541_196_1, safe_fs),
            hp_b: Biquad::highpass2_q(hp_cut, 1.306_563_0, safe_fs),
            box_bp: Biquad::bandpass2(465.0, 2.2, safe_fs),
        }
    }

    pub fn process_clean(&mut self, x_raw: &[f64]) -> Vec<f64> {
        let mut out = Vec::with_capacity(x_raw.len());
        for &s in x_raw {
            let mut v = if s.is_finite() { s } else { 0.0 };
            for notch in &mut self.notches {
                v = notch.step(v);
            }
            v = self.hp_a.step(v);
            v = self.hp_b.step(v);
            let box_part = self.box_bp.step(v);
            out.push(v - 0.17 * box_part);
        }
        out
    }
}

/// Law 18: Pre-knee dual-polarization organic capture-tail extrapolator.
pub struct OrganicTailExtrapolator {
    pub f0_hz: f64,
    pub sample_rate: f64,
}

impl OrganicTailExtrapolator {
    pub fn new(f0_hz: f64, sample_rate: f64) -> Self {
        Self {
            f0_hz: if f0_hz.is_finite() {
                f0_hz.clamp(40.0, 2000.0)
            } else {
                110.0
            },
            sample_rate: if sample_rate.is_finite() && sample_rate > 0.0 {
                sample_rate.max(8000.0)
            } else {
                48_000.0
            },
        }
    }

    pub fn detect_gate_chop(&self, x_open: &[f64]) -> Option<usize> {
        let win = ((0.025 * self.sample_rate).round() as usize).max(64);
        if x_open.len() < win * 8 {
            return None;
        }
        let mut prev_db = rms_db(&x_open[..win]);
        let mut idx = win;
        while idx + win * 2 <= x_open.len() {
            let cur_db = rms_db(&x_open[idx..idx + win]);
            if prev_db > -52.0 && (prev_db - cur_db) > 22.0 && cur_db < -78.0 {
                return Some(idx);
            }
            prev_db = cur_db;
            idx += win / 2;
        }
        None
    }

    pub fn heal_if_chopped(&self, x_open: &[f64]) -> (Vec<f64>, bool) {
        let Some(cut_idx) = self.detect_gate_chop(x_open) else {
            // Apply smooth 35 ms cosine release guard at end if needed so final 35 ms is click-free.
            let mut y = x_open.to_vec();
            let fade = ((0.045 * self.sample_rate).round() as usize).min(y.len() / 4);
            if fade > 8 {
                let start = y.len() - fade;
                for i in 0..fade {
                    let u = (i as f64) / (fade as f64);
                    let w = 0.5 * (1.0 + (PI * u).cos());
                    y[start + i] *= w * w;
                }
            }
            return (y, false);
        };
        let pre = ((0.18 * self.sample_rate).round() as usize).min(cut_idx / 2);
        let hand_idx = cut_idx.saturating_sub(pre);
        let measure_len = ((0.045 * self.sample_rate).round() as usize)
            .min(cut_idx.saturating_sub(hand_idx))
            .max(32);
        let hand_slice = &x_open[hand_idx..(hand_idx + measure_len).min(x_open.len())];

        let mut amps = [0.0_f64; 6];
        let mut phases = [0.0_f64; 6];
        for m in 1..=6 {
            let fm = (m as f64) * self.f0_hz;
            if fm >= 0.44 * self.sample_rate {
                continue;
            }
            let (amp, ph) = heterodyne_amp_phase(hand_slice, fm, self.sample_rate);
            amps[m - 1] = amp;
            phases[m - 1] = ph;
        }

        let mut out = x_open.to_vec();
        let xf_samples = ((0.110 * self.sample_rate).round() as usize).max(16);
        let tail_total = out.len().saturating_sub(hand_idx).max(1);
        let mut phi_a = 0.0_f64;
        let mut phi_b = 0.0_f64;
        for k in 0..tail_total {
            let tau = (k as f64) / self.sample_rate;
            let dc_a = -2.4 * (1.0 - (-tau / 0.35).exp())
                + 1.1 * (-tau / 0.55).exp() * (2.0 * PI * 4.8 * tau).sin();
            let dc_b = dc_a + 0.60;
            phi_a += 2.0 * PI * self.f0_hz * (dc_a / 1200.0).exp2() / self.sample_rate;
            phi_b += 2.0 * PI * self.f0_hz * (dc_b / 1200.0).exp2() / self.sample_rate;

            let rem_frac = (k as f64) / (tail_total as f64);
            let w_rel = if rem_frac > 0.82 {
                let u = ((rem_frac - 0.82) / 0.18).clamp(0.0, 1.0);
                let c = 0.5 * (1.0 + (PI * u).cos());
                c * c * c
            } else {
                1.0
            };

            let mut s_tail = 0.0_f64;
            for m in 1..=6 {
                let a_m = amps[m - 1];
                if a_m <= 1.0e-9 {
                    continue;
                }
                let mf = m as f64;
                let alpha_a = 2.6 + 0.75 * mf;
                let alpha_b = 2.3 + 0.70 * mf;
                let env_a = 0.75 * (-alpha_a * tau - 1.9 * tau * tau).exp();
                let env_b = 0.25 * (-alpha_b * tau - 1.6 * tau * tau).exp();
                s_tail += a_m
                    * (env_a * (phases[m - 1] + mf * phi_a).cos()
                        + env_b * (phases[m - 1] + mf * phi_b).cos());
            }
            s_tail *= w_rel;
            let w_xf = 0.5 * (1.0 - (PI * ((k as f64) / (xf_samples as f64)).min(1.0)).cos());
            out[hand_idx + k] = (1.0 - w_xf) * out[hand_idx + k] + w_xf * s_tail;
        }
        (out, true)
    }
}

/// Laws 16, 19 & 23: Full-range smooth 1st-order shelf vector sonority layer bounded by 24-Bark corridor.
pub struct VectorSonorityLayer {
    pub sample_rate: f64,
}

impl VectorSonorityLayer {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate: if sample_rate.is_finite() && sample_rate > 0.0 {
                sample_rate.max(8000.0)
            } else {
                48_000.0
            },
        }
    }

    pub fn process_v_mid_with_corridor(
        &self,
        x_healed: &[f64],
    ) -> (Vec<f64>, BarkSonorityCorridorReadout) {
        let sanitized: Vec<f64> = x_healed
            .iter()
            .map(|&v| if v.is_finite() { v } else { 0.0 })
            .collect();
        let corridor = compute_bark_corridor(&sanitized, self.sample_rate);
        let n = sanitized.len();
        if n == 0 {
            return (Vec::new(), corridor);
        }
        let rms_total = (sanitized.iter().map(|v| v * v).sum::<f64>() / (n as f64))
            .sqrt()
            .max(1.0e-9);
        let a_12ms = (-1.0 / (0.012 * self.sample_rate)).exp();
        let a_96ms = (-1.0 / (0.096 * self.sample_rate)).exp();
        let a_lp14 = (-2.0 * PI * 14.0 / self.sample_rate).exp();
        let a_lp520 = (-2.0 * PI * 520.0 / self.sample_rate).exp();
        let a_lp1950 = (-2.0 * PI * 1950.0 / self.sample_rate).exp();
        let a_lp4800 = (-2.0 * PI * 4800.0 / self.sample_rate).exp();
        let a_lp11500 =
            (-2.0 * PI * (11500.0_f64.min(0.44 * self.sample_rate)) / self.sample_rate).exp();

        let mut p12 = 0.0_f64;
        let mut p96 = 0.0_f64;
        let mut c_lp = 0.0_f64;
        let mut lp520 = 0.0_f64;
        let mut lp1950 = 0.0_f64;
        let mut lp4800 = 0.0_f64;
        let mut lp11500 = 0.0_f64;
        let gamma = corridor.corridor_gain_gamma;

        let mut v_mid = Vec::with_capacity(n);
        for &x in x_healed {
            let xs = if x.is_finite() { x } else { 0.0 };
            let x2 = xs * xs;
            p12 = a_12ms * p12 + (1.0 - a_12ms) * x2;
            p96 = a_96ms * p96 + (1.0 - a_96ms) * x2;
            let c_trans = ((p12 / (p96 + 1.0e-18) - 1.35) / 2.5).clamp(0.0, 1.0);
            c_lp = a_lp14 * c_lp + (1.0 - a_lp14) * c_trans;
            let g_bloom = 1.0 - 0.45 * c_lp;
            let ratio = p96.sqrt() / rms_total;
            let d_vel = ratio.max(1.0e-6).powf(0.28).clamp(0.75, 1.42);
            let g_silk = ((ratio - 0.025) / 0.12).clamp(0.0, 1.0);

            lp520 = a_lp520 * lp520 + (1.0 - a_lp520) * xs;
            lp1950 = a_lp1950 * lp1950 + (1.0 - a_lp1950) * xs;
            let hp1950 = xs - lp1950;
            lp4800 = a_lp4800 * lp4800 + (1.0 - a_lp4800) * xs;
            lp11500 = a_lp11500 * lp11500 + (1.0 - a_lp11500) * xs;
            let silk = lp11500 - lp4800;

            let sample = gamma
                * (0.34 * g_bloom * d_vel * lp520
                    + 0.56 * xs
                    + 0.18 * d_vel * hp1950
                    + 0.10 * g_silk * silk);
            v_mid.push(sample);
        }
        (v_mid, corridor)
    }
}

/// Law 19: Diffusive 4-allpass Mid/Side early stereo air & loudness-matched M/S encoder.
pub struct KendallGerzonEarlyAir {
    sample_rate: f64,
    stereo_width: f64,
    hp_side: Biquad,
}

impl KendallGerzonEarlyAir {
    pub fn new(sample_rate: f64, stereo_width: f64) -> Self {
        let fs = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate.max(8000.0)
        } else {
            48_000.0
        };
        let width = if stereo_width.is_finite() {
            stereo_width.clamp(0.0, 0.85)
        } else {
            0.0
        };
        Self {
            sample_rate: fs,
            stereo_width: width,
            hp_side: Biquad::highpass2(340.0, fs),
        }
    }

    pub fn process_side_coupled(&mut self, x_healed: &[f64], v_mid: &[f64]) -> Vec<f64> {
        let n = x_healed.len().min(v_mid.len());
        if n == 0 {
            return Vec::new();
        }
        let mut hp_src = Vec::with_capacity(n);
        for i in 0..n {
            let xh = if x_healed[i].is_finite() {
                x_healed[i]
            } else {
                0.0
            };
            let vm = if v_mid[i].is_finite() { v_mid[i] } else { 0.0 };
            hp_src.push(self.hp_side.step(xh + 0.5 * vm));
        }
        let d1 = ((0.0113 * self.sample_rate).round() as usize).max(1);
        let d2 = ((0.0179 * self.sample_rate).round() as usize).max(1);
        let d3 = ((0.0263 * self.sample_rate).round() as usize).max(1);
        let mut early = vec![0.0_f64; n];
        for i in 0..n {
            let r1 = if i >= d1 { 0.58 * hp_src[i - d1] } else { 0.0 };
            let r2 = if i >= d2 { -0.46 * hp_src[i - d2] } else { 0.0 };
            let r3 = if i >= d3 { 0.32 * hp_src[i - d3] } else { 0.0 };
            early[i] = r1 + r2 + r3;
        }
        for &(delay, g) in &[
            (113_usize, 0.51_f64),
            (179, -0.49),
            (251, 0.53),
            (347, -0.50),
        ] {
            early = run_schroeder_allpass(&early, delay, g);
        }
        let fade = ((0.055 * self.sample_rate).round() as usize).min(n / 4);
        for (i, slot) in early.iter_mut().enumerate() {
            let w_rel = if fade > 8 && i >= n - fade {
                let u = ((i - (n - fade)) as f64) / (fade as f64);
                let c = 0.5 * (1.0 + (PI * u).cos());
                c * c
            } else {
                1.0
            };
            *slot *= self.stereo_width * w_rel;
        }
        early
    }

    pub fn encode_stereo_loudness_matched(
        &self,
        x_raw: &[f64],
        x_healed: &[f64],
        v_mid: &[f64],
        v_side: &[f64],
        g_vec: f64,
        body_end: usize,
    ) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>, f64) {
        let n = x_raw
            .len()
            .min(x_healed.len())
            .min(v_mid.len())
            .min(v_side.len());
        if n == 0 {
            return (Vec::new(), Vec::new(), Vec::new(), Vec::new(), 1.0);
        }
        let safe_g = if g_vec.is_finite() { g_vec } else { 0.0 };
        let b_end = body_end.clamp(1, n);
        let raw_e: f64 = x_raw[..b_end]
            .iter()
            .map(|&v| if v.is_finite() { v * v } else { 0.0 })
            .sum::<f64>()
            / (b_end as f64);
        let mid_e: f64 = (0..b_end)
            .map(|i| {
                let xh = if x_healed[i].is_finite() {
                    x_healed[i]
                } else {
                    0.0
                };
                let vm = if v_mid[i].is_finite() { v_mid[i] } else { 0.0 };
                let m = xh + safe_g * vm;
                m * m
            })
            .sum::<f64>()
            / (b_end as f64);
        let scale = if mid_e > 1.0e-18 && raw_e > 1.0e-18 && (raw_e / mid_e).is_finite() {
            (raw_e / mid_e).sqrt().clamp(0.25, 4.0)
        } else {
            1.0
        };
        let mut xh_m = Vec::with_capacity(n);
        let mut vm_m = Vec::with_capacity(n);
        let mut left = Vec::with_capacity(n);
        let mut right = Vec::with_capacity(n);
        for i in 0..n {
            let raw_xh = if x_healed[i].is_finite() {
                x_healed[i]
            } else {
                0.0
            };
            let raw_vm = if v_mid[i].is_finite() { v_mid[i] } else { 0.0 };
            let raw_vs = if v_side[i].is_finite() {
                v_side[i]
            } else {
                0.0
            };
            let xh = scale * raw_xh;
            let vm = scale * raw_vm;
            let vs = scale * safe_g * raw_vs;
            let mid = xh + safe_g * vm;
            xh_m.push(xh);
            vm_m.push(vm);
            left.push(mid + vs);
            right.push(mid - vs);
        }
        (xh_m, vm_m, left, right, scale)
    }
}

fn run_schroeder_allpass(input: &[f64], delay: usize, g: f64) -> Vec<f64> {
    let d = delay.max(1);
    let mut buf = vec![0.0_f64; d];
    let mut idx = 0_usize;
    let mut out = Vec::with_capacity(input.len());
    for &x in input {
        let delayed = buf[idx];
        let v = x + g * delayed;
        let y = -g * v + delayed;
        buf[idx] = v;
        idx = (idx + 1) % d;
        out.push(y);
    }
    out
}

fn compute_bark_corridor(sig: &[f64], fs: f64) -> BarkSonorityCorridorReadout {
    let mut bark_p = [1.0e-16_f64; N_BARK];
    let win_n = sc_core::dsp::scale_invariant_window_size(4096, fs.round() as u32);
    let slice = &sig[..sig.len().min(win_n)];
    for z in 0..N_BARK {
        let f_lo = BARK_EDGES_HZ[z];
        let f_hi = BARK_EDGES_HZ[z + 1].min(0.45 * fs);
        if f_hi > f_lo {
            let db = band_energy_db(slice, f_lo, f_hi, fs);
            bark_p[z] = 10.0_f64.powf(db / 10.0);
        }
    }
    let peak_p = bark_p.iter().copied().fold(1.0e-12_f64, f64::max);
    let occ_thresh = peak_p * 10.0_f64.powf(-32.0 / 10.0);
    let mut occ: Vec<usize> = (9..=17).filter(|&z| bark_p[z] >= occ_thresh).collect();
    if occ.is_empty() {
        occ = vec![10, 11, 12];
    }

    // Law 16 SPL-dependent upward spreading ceiling for low-mid body band z_m = 3 (300-400 Hz)
    let z_m = 3_usize;
    let p_m = bark_p[z_m].max(1.0e-18);
    let l_spl_m = 10.0 * p_m.log10() + 90.0;
    let s_up_m = (-11.5 + 0.07 * (l_spl_m - 65.0).max(0.0)).clamp(-11.5, -7.0);
    let mut min_ceil = f64::INFINITY;
    for &z_art in &occ {
        let dz = (z_art as f64) - (z_m as f64);
        let spread = 10.0_f64.powf(s_up_m * dz / 10.0);
        let cand = (LAW16_ETA_CLARITY * bark_p[z_art]) / spread.max(1.0e-12);
        if cand < min_ceil {
            min_ceil = cand;
        }
    }
    let ceil_db = 10.0 * min_ceil.max(1.0e-16).log10();
    let mut raw_sim = 0.0_f64;
    for (zp, &p_zp) in bark_p.iter().enumerate() {
        let l_zp = 10.0 * p_zp.max(1.0e-18).log10() + 90.0;
        let dz = (z_m as f64) - (zp as f64);
        let spread = if z_m >= zp {
            let s_up = (-11.5 + 0.07 * (l_zp - 65.0).max(0.0)).clamp(-11.5, -7.0);
            10.0_f64.powf(s_up * dz / 10.0)
        } else {
            10.0_f64.powf(2.60 * dz)
        };
        raw_sim += p_zp * spread;
    }
    let e_sim = 0.25 * raw_sim;
    let mask_db = (-80.0_f64).max(10.0 * (1.32 * e_sim + 1.0e-18).log10());
    let floor_db = mask_db + 7.0;
    let body_db = 10.0 * p_m.log10();
    let headroom_db = ceil_db - body_db;
    let gamma = if headroom_db < 0.0 {
        10.0_f64.powf((headroom_db / 20.0).clamp(-0.6, 0.0))
    } else {
        1.0
    };

    BarkSonorityCorridorReadout {
        occupied_bands_9_17: occ,
        low_mid_floor_margin_db: body_db - floor_db,
        low_mid_ceiling_headroom_db: headroom_db,
        corridor_gain_gamma: gamma,
    }
}

/// Evaluate all 7 perceptual & physical inequalities (`docs/MATH_SPEC.md` Sec. 25).
pub fn audit_seven_gates(
    x_raw: &[f64],
    x_healed: &[f64],
    left: &[f64],
    right: &[f64],
    v_mid: &[f64],
    f0_hz: f64,
    sample_rate: f64,
) -> SevenGatesAuditReport {
    let n = x_raw
        .len()
        .min(x_healed.len())
        .min(left.len())
        .min(right.len())
        .min(v_mid.len());
    if n < 128
        || !sample_rate.is_finite()
        || sample_rate <= 0.0
        || x_raw[..n].iter().any(|v| !v.is_finite())
        || x_healed[..n].iter().any(|v| !v.is_finite())
        || left[..n].iter().any(|v| !v.is_finite())
        || right[..n].iter().any(|v| !v.is_finite())
        || v_mid[..n].iter().any(|v| !v.is_finite())
    {
        return SevenGatesAuditReport {
            gate1_tin_can_pass: false,
            gate1_margin_db: -99.0,
            gate2_smooth_shelf_pass: false,
            gate2_max_prominence_db: 99.0,
            gate3_mono_compatibility_pass: false,
            gate3_max_downmix_error: 1.0,
            gate3_correlation: 0.0,
            gate4_click_continuity_pass: false,
            gate4_max_second_diff: 1.0,
            gate4_final_tail_rms_dbfs: 0.0,
            gate5_loudness_match_pass: false,
            gate5_body_delta_db: 99.0,
            gate6_mains_hum_pass: false,
            gate6_max_hum_dbfs: 0.0,
            gate7_anti_sine_stream_fusion_pass: false,
            gate7_overtone_ratio_db: -99.0,
            gate7_pitch_relaxation_cents: 0.0,
            all_gates_passed: false,
        };
    }
    let safe_f0 = if f0_hz.is_finite() && f0_hz > 20.0 {
        f0_hz
    } else {
        110.0
    };
    let body_end = (n / 2).max(64).min(n);
    let analysis_end = body_end.min(sc_core::dsp::scale_invariant_window_size(
        8192,
        sample_rate.round() as u32,
    ));
    let downmix: Vec<f64> = (0..n).map(|i| 0.5 * (left[i] + right[i])).collect();

    // Gate 1: E_dB(v_mid, 200-600 Hz) - E_dB(v_mid, 1400-4500 Hz) >= -8.0 dB (when E_dB(x_healed, 200-600) > -45 dBFS)
    let base_low_mid_db = band_energy_db(&x_healed[..analysis_end], 200.0, 600.0, sample_rate);
    let e_mid_body = band_energy_db(&v_mid[..analysis_end], 200.0, 600.0, sample_rate);
    let e_mid_pres = band_energy_db(&v_mid[..analysis_end], 1400.0, 4500.0, sample_rate);
    let gate1_margin_db = e_mid_body - e_mid_pres;
    let gate1_tin_can_pass = base_low_mid_db <= -45.0 || gate1_margin_db >= -8.0;

    // Gate 2: Smooth Shelf Prominence <= 4.5 dB
    let gate2_max_prominence_db = compute_transfer_prominence_db(
        &x_healed[..analysis_end],
        &v_mid[..analysis_end],
        sample_rate,
    );
    let gate2_smooth_shelf_pass = gate2_max_prominence_db <= 4.5;

    // Gate 3: Exact Mono Downmix <= 1e-12 & corr(x_healed, v_mid) >= 0.90
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    for i in 0..n {
        num += (downmix[i] - x_healed[i]) * v_mid[i];
        den += v_mid[i] * v_mid[i];
    }
    let g_vec = if den > 1.0e-18 {
        (num / den).clamp(0.0, 4.0)
    } else {
        0.0
    };
    let max_downmix_err = (0..n)
        .map(|i| (downmix[i] - (x_healed[i] + g_vec * v_mid[i])).abs())
        .fold(0.0_f64, f64::max);
    let corr = compute_correlation(&x_healed[..n], &v_mid[..n]);
    let gate3_mono_compatibility_pass = max_downmix_err <= 1.0e-12 && corr >= 0.90;

    // Gate 4: Click & Silent-Tail Continuity
    let max_d2_raw = max_second_diff(&x_raw[..n]);
    let max_d2_stereo = max_second_diff(&left[..n]).max(max_second_diff(&right[..n]));
    let d2_ratio = max_d2_stereo / max_d2_raw.max(1.0e-12);
    let win_35ms = ((0.035 * sample_rate).round() as usize).clamp(1, n);
    let tail_e = (n - win_35ms..n)
        .map(|i| 0.5 * (left[i] * left[i] + right[i] * right[i]))
        .sum::<f64>()
        / (win_35ms as f64);
    let tail_rms_dbfs = 10.0 * tail_e.max(1.0e-24).log10();
    let gate4_click_continuity_pass = d2_ratio <= 1.15 && tail_rms_dbfs <= -75.0;

    // Gate 5: Loudness-Matched Main-Body A/B <= 0.25 dB
    let gate5_body_delta_db = (rms_db(&downmix[..body_end]) - rms_db(&x_raw[..body_end])).abs();
    let gate5_loudness_match_pass = gate5_body_delta_db <= 0.25;

    // Gate 6: Zero Odd/Even Mains-Transformer Hum Survival (k * f_grid ± 6 Hz)
    let grid_hz = detect_mains_grid_hz(&x_raw[..n], sample_rate);
    let min_hum_win = sc_core::dsp::scale_invariant_window_size(4096, sample_rate.round() as u32);
    let hum_start = if n >= min_hum_win { (n * 2) / 3 } else { 0 };
    let mut max_dm_hum = -160.0_f64;
    let mut max_vm_hum = -160.0_f64;
    for k in 1..=N_MAINS_HARMONICS {
        let fh = (k as f64) * grid_hz;
        if fh < SUB_F0_NOTCH_SAFETY_RATIO * safe_f0 {
            max_dm_hum = max_dm_hum.max(narrowband_power_db(
                &downmix[hum_start..n],
                fh,
                6.0,
                sample_rate,
            ));
            max_vm_hum = max_vm_hum.max(narrowband_power_db(
                &v_mid[hum_start..n],
                fh,
                6.0,
                sample_rate,
            ));
        }
    }
    let gate6_max_hum_dbfs = max_dm_hum.max(max_vm_hum);
    let gate6_mains_hum_pass = max_dm_hum <= -90.0 && max_vm_hum <= -95.0;

    // Gate 7: Anti-Sine-Drone Stream-Fusion & Monotonic Solo-Tail Decay
    let decay_start = (n / 3).min(n - 32);
    let decay_end = ((n * 4) / 5).max(decay_start + 32).min(n);
    let e_f0 = band_energy_db(
        &downmix[decay_start..decay_end],
        0.88 * safe_f0,
        1.12 * safe_f0,
        sample_rate,
    );
    let e_ov = band_energy_db(
        &downmix[decay_start..decay_end],
        1.85 * safe_f0,
        4.15 * safe_f0,
        sample_rate,
    );
    let gate7_overtone_ratio_db = e_ov - e_f0;
    let gate7_pitch_relaxation_cents =
        estimate_tail_pitch_std_cents(&downmix[decay_start..n], safe_f0, sample_rate);
    let max_solo_step_db = max_solo_tail_window_step_db(&v_mid[(n / 5)..n], sample_rate);
    let gate7_anti_sine_stream_fusion_pass = gate7_overtone_ratio_db >= -24.0
        && gate7_pitch_relaxation_cents >= 0.35
        && max_solo_step_db <= 0.5;

    let all_gates_passed = gate1_tin_can_pass
        && gate2_smooth_shelf_pass
        && gate3_mono_compatibility_pass
        && gate4_click_continuity_pass
        && gate5_loudness_match_pass
        && gate6_mains_hum_pass
        && gate7_anti_sine_stream_fusion_pass;

    SevenGatesAuditReport {
        gate1_tin_can_pass,
        gate1_margin_db,
        gate2_smooth_shelf_pass,
        gate2_max_prominence_db,
        gate3_mono_compatibility_pass,
        gate3_max_downmix_error: max_downmix_err,
        gate3_correlation: corr,
        gate4_click_continuity_pass,
        gate4_max_second_diff: max_d2_stereo,
        gate4_final_tail_rms_dbfs: tail_rms_dbfs,
        gate5_loudness_match_pass,
        gate5_body_delta_db,
        gate6_mains_hum_pass,
        gate6_max_hum_dbfs,
        gate7_anti_sine_stream_fusion_pass,
        gate7_overtone_ratio_db,
        gate7_pitch_relaxation_cents,
        all_gates_passed,
    }
}

/// Compute live `VectorDiagnosticsSnapshot` for an active `AppSession` artifact (`f32` mono).
pub fn audit_mono_f32_buffer(
    artifact_sha256: &str,
    samples_f32: &[f32],
    sample_rate: u32,
    f0_hint_hz: Option<f64>,
    mix: VectorLayerMixControls,
) -> Option<VectorDiagnosticsSnapshot> {
    if samples_f32.len() < 256 || sample_rate < 8000 {
        return None;
    }
    let fs = f64::from(sample_rate);
    let max_frames = (sample_rate as usize)
        .saturating_mul(6)
        .min(samples_f32.len());
    let raw: Vec<f64> = samples_f32[..max_frames]
        .iter()
        .map(|&s| if s.is_finite() { f64::from(s) } else { 0.0 })
        .collect();
    let f0_hz = f0_hint_hz
        .filter(|v| v.is_finite() && *v >= 35.0 && *v <= 2000.0)
        .unwrap_or(110.0);

    let mut cleaner = BaseCleanHealMask::from_auto_grid(&raw, f0_hz, fs);
    let detected_grid_hz = cleaner.detected_grid_hz;
    let x_open = cleaner.process_clean(&raw);
    let extrap = OrganicTailExtrapolator::new(f0_hz, fs);
    let (x_healed, tail_chop_healed) = extrap.heal_if_chopped(&x_open);

    let vec_layer = VectorSonorityLayer::new(fs);
    let (v_mid, bark_corridor) = vec_layer.process_v_mid_with_corridor(&x_healed);
    let (_, eff_vec_gain) = mix.effective_gains();
    let g_vec = if (mix.base_clean_solo && !mix.vector_layer_solo) || mix.vector_layer_mute {
        0.0
    } else {
        eff_vec_gain.max(0.05)
    };
    let mut air = KendallGerzonEarlyAir::new(fs, 0.40);
    let v_side = air.process_side_coupled(&x_healed, &v_mid);
    let (xh_m, vm_m, left, right, _) = air.encode_stereo_loudness_matched(
        &raw,
        &x_healed,
        &v_mid,
        &v_side,
        g_vec,
        x_healed.len() / 2,
    );
    let gates = audit_seven_gates(&raw, &xh_m, &left, &right, &vm_m, f0_hz, fs);

    Some(VectorDiagnosticsSnapshot {
        artifact_sha256: artifact_sha256.to_owned(),
        estimated_f0_hz: f0_hz,
        detected_grid_hz,
        tail_chop_healed,
        bark_corridor,
        gates,
    })
}

/// Deterministic physical test phrase + 4 negative controls for `spectracraft-qa audit-vector-layer`.
pub fn run_vector_layer_self_audit_suite() -> serde_json::Value {
    let fs = 44_100.0_f64;
    let f0 = 110.0_f64;
    let mut phrase = synthesize_decayed_guitar_phrase(fs, f0, 1.8);
    // Inject sub-f0 60 Hz Faraday hum (-56 dBFS) to prove active comb cleaning
    for (i, slot) in phrase.iter_mut().enumerate() {
        let t = (i as f64) / fs;
        if 60.0 < SUB_F0_NOTCH_SAFETY_RATIO * f0 {
            *slot += 0.0015 * (2.0 * PI * 60.0 * t).sin();
        }
    }
    let mut cleaner = BaseCleanHealMask::from_auto_grid(&phrase, f0, fs);
    let x_open = cleaner.process_clean(&phrase);
    let (x_healed, _) = OrganicTailExtrapolator::new(f0, fs).heal_if_chopped(&x_open);
    let (v_mid, corridor) = VectorSonorityLayer::new(fs).process_v_mid_with_corridor(&x_healed);
    let mut air = KendallGerzonEarlyAir::new(fs, 0.40);
    let v_side = air.process_side_coupled(&x_healed, &v_mid);
    let (xh_m, vm_m, left, right, _) = air.encode_stereo_loudness_matched(
        &phrase,
        &x_healed,
        &v_mid,
        &v_side,
        0.38,
        x_healed.len() / 2,
    );
    let healthy_report = audit_seven_gates(&phrase, &xh_m, &left, &right, &vm_m, f0, fs);

    // Negative Control 1: Tin-can 4th-order highpass-only exciter v_mid (must fail Gate 1)
    let mut hp_tin_a = Biquad::highpass2(2200.0, fs);
    let mut hp_tin_b = Biquad::highpass2(2200.0, fs);
    let v_tin: Vec<f64> = xh_m
        .iter()
        .map(|&x| hp_tin_b.step(hp_tin_a.step(x)))
        .collect();
    let neg_tin_can = audit_seven_gates(&phrase, &xh_m, &left, &right, &v_tin, f0, fs);

    // Negative Control 2: Uncleaned 60 Hz hum comb (must fail Gate 6)
    let hum_sig: Vec<f64> = xh_m
        .iter()
        .enumerate()
        .map(|(i, &x)| x + 0.012 * (2.0 * PI * 60.0 * (i as f64) / fs).sin())
        .collect();
    let neg_hum = audit_seven_gates(&phrase, &hum_sig, &hum_sig, &hum_sig, &hum_sig, f0, fs);

    // Negative Control 3: Narrow Q=16 resonant ring at 1320 Hz in v_mid (must fail Gate 2)
    let mut res_bp = Biquad::bandpass2(1320.0, 16.0, fs);
    let v_ring: Vec<f64> = vm_m.iter().map(|&x| x + 12.0 * res_bp.step(x)).collect();
    let neg_ring = audit_seven_gates(&phrase, &xh_m, &left, &right, &v_ring, f0, fs);

    // Negative Control 4: Static unrelaxed pure-sine drone tail (must fail Gate 4 & Gate 7)
    let sine_drone: Vec<f64> = (0..phrase.len())
        .map(|i| 0.22 * (2.0 * PI * f0 * (i as f64) / fs).sin())
        .collect();
    let neg_drone = audit_seven_gates(
        &phrase,
        &sine_drone,
        &sine_drone,
        &sine_drone,
        &sine_drone,
        f0,
        fs,
    );

    let negative_controls_caught = !neg_tin_can.gate1_tin_can_pass
        && !neg_hum.gate6_mains_hum_pass
        && !neg_ring.gate2_smooth_shelf_pass
        && !neg_drone.gate4_click_continuity_pass
        && !neg_drone.gate7_anti_sine_stream_fusion_pass;
    let passed = healthy_report.all_gates_passed && negative_controls_caught;

    serde_json::json!({
        "passed": passed,
        "sample_rate_hz": fs,
        "phrase_duration_s": 1.8,
        "detected_grid_hz": cleaner.detected_grid_hz,
        "bark_corridor": corridor,
        "healthy_phrase_report": healthy_report,
        "negative_controls": {
            "all_caught": negative_controls_caught,
            "tin_can_gate1_failed": !neg_tin_can.gate1_tin_can_pass,
            "mains_hum_gate6_failed": !neg_hum.gate6_mains_hum_pass,
            "resonant_ring_gate2_failed": !neg_ring.gate2_smooth_shelf_pass,
            "static_sine_drone_gate4_and_7_failed": !neg_drone.gate4_click_continuity_pass && !neg_drone.gate7_anti_sine_stream_fusion_pass,
        }
    })
}

fn synthesize_decayed_guitar_phrase(fs: f64, f0_hz: f64, duration_s: f64) -> Vec<f64> {
    let n = ((duration_s * fs).round() as usize).max(1024);
    let mut out = vec![0.0_f64; n];
    let mut phases = [0.0_f64; 28];
    let taper_start = ((n as f64) * 0.88) as usize;
    let taper_end = ((n as f64) * 0.965) as usize;
    for (i, slot) in out.iter_mut().enumerate() {
        let t = (i as f64) / fs;
        // Law 20 wire-tension onset pitch-sag + gradual thermal/tension relaxation across sustain
        let sag_cents = 8.5 * (-t / 0.085).exp() - 5.2 * (1.0 - (-t / 0.70).exp())
            + 0.95 * (-t / 0.90).exp() * (2.0 * PI * 5.1 * t).sin();
        let f_inst = f0_hz * (sag_cents / 1200.0).exp2();
        let attack = 0.5 * (1.0 - (PI * (t / 0.018).min(1.0)).cos());
        let w_rel = if i >= taper_start {
            if i >= taper_end {
                0.0
            } else {
                let u = ((i - taper_start) as f64) / ((taper_end - taper_start).max(1) as f64);
                let h = 0.5 * (1.0 + (PI * u).cos());
                h * h
            }
        } else {
            1.0
        };
        let mut s = 0.0_f64;
        for m in 1..=28 {
            let mf = m as f64;
            let disp = (1.0 + 0.00018 * mf * mf).sqrt();
            phases[m - 1] =
                (phases[m - 1] + 2.0 * PI * mf * disp * f_inst / fs + PI).rem_euclid(2.0 * PI) - PI;
            let comb = (0.30 + 0.70 * (PI * mf * 0.21).sin().abs()) / mf.powf(0.92);
            let alpha_m = 1.75 + 0.065 * (mf - 1.0).powf(1.38);
            let decay = (-alpha_m * t).exp();
            s += 0.36 * attack * w_rel * comb * decay * phases[m - 1].sin();
        }
        *slot = s;
    }
    out
}

fn detect_mains_grid_hz(sig: &[f64], fs: f64) -> f64 {
    let p50 = single_freq_power(sig, 50.0, fs) + single_freq_power(sig, 150.0, fs);
    let p60 = single_freq_power(sig, 60.0, fs) + single_freq_power(sig, 180.0, fs);
    if p50 > p60 * 1.15 {
        50.0
    } else {
        60.0
    }
}

fn heterodyne_amp_phase(sig: &[f64], freq_hz: f64, fs: f64) -> (f64, f64) {
    if sig.is_empty() {
        return (0.0, 0.0);
    }
    let step = 2.0 * PI * freq_hz / fs;
    let (ss, cs) = step.sin_cos();
    let mut c = 1.0_f64;
    let mut s = 0.0_f64;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for &v in sig {
        re += v * c;
        im -= v * s;
        let nc = c * cs - s * ss;
        let ns = s * cs + c * ss;
        c = nc;
        s = ns;
    }
    let scale = 2.0 / (sig.len() as f64);
    let amp = ((re * re + im * im).sqrt()) * scale;
    (amp, (-im).atan2(re))
}

fn band_energy_db(sig: &[f64], f_low: f64, f_high: f64, fs: f64) -> f64 {
    let n = sig.len().min(sc_core::dsp::scale_invariant_window_size(
        4096,
        fs.round() as u32,
    ));
    if n == 0 || f_high < f_low {
        return -160.0;
    }
    let k_lo = ((f_low * (n as f64) / fs).floor() as usize).max(1);
    let k_hi = ((f_high * (n as f64) / fs).ceil() as usize).min(n / 2);
    if k_lo > k_hi {
        return -160.0;
    }
    let denom_w = (n.saturating_sub(1)).max(1) as f64;
    let windowed: Vec<f64> = sig
        .iter()
        .take(n)
        .enumerate()
        .map(|(i, &v)| {
            let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom_w).cos());
            if v.is_finite() {
                v * w
            } else {
                0.0
            }
        })
        .collect();
    let norm_sq = ((n as f64) * 0.5).powi(2).max(1.0);
    let mut energy = 0.0_f64;
    for k in k_lo..=k_hi {
        let step = 2.0 * PI * (k as f64) / (n as f64);
        let (ss, cs) = step.sin_cos();
        let mut c = 1.0_f64;
        let mut s = 0.0_f64;
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        for &wv in &windowed {
            re += wv * c;
            im -= wv * s;
            let nc = c * cs - s * ss;
            let ns = s * cs + c * ss;
            c = nc;
            s = ns;
        }
        energy += (re * re + im * im) / norm_sq;
    }
    10.0 * energy.max(1.0e-16).log10()
}

fn single_freq_power(sig: &[f64], freq_hz: f64, fs: f64) -> f64 {
    let n = sig.len().min(sc_core::dsp::scale_invariant_window_size(
        16_384,
        fs.round() as u32,
    ));
    if n == 0 {
        return 0.0;
    }
    let step = 2.0 * PI * freq_hz / fs;
    let (ss, cs) = step.sin_cos();
    let denom_w = (n.saturating_sub(1)).max(1) as f64;
    let mut c = 1.0_f64;
    let mut s = 0.0_f64;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for (i, &val) in sig.iter().take(n).enumerate() {
        let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom_w).cos());
        let wv = if val.is_finite() { val * w } else { 0.0 };
        re += wv * c;
        im -= wv * s;
        let nc = c * cs - s * ss;
        let ns = s * cs + c * ss;
        c = nc;
        s = ns;
    }
    (re * re + im * im) / ((n as f64) * 0.5).powi(2).max(1.0)
}

fn narrowband_power_db(sig: &[f64], center_hz: f64, half_bw_hz: f64, fs: f64) -> f64 {
    let mut max_p = 1.0e-16_f64;
    for frac in [-1.0_f64, -0.5, 0.0, 0.5, 1.0] {
        let p = single_freq_power(sig, (center_hz + frac * half_bw_hz).max(1.0), fs);
        if p > max_p {
            max_p = p;
        }
    }
    10.0 * max_p.log10()
}

fn compute_transfer_prominence_db(x_healed: &[f64], v_mid: &[f64], fs: f64) -> f64 {
    const N_SUB: usize = 27;
    let mut base_db = [-160.0_f64; N_SUB];
    let mut vec_db = [-160.0_f64; N_SUB];
    let mut peak_base = -160.0_f64;
    let half_band = (1.0_f64 / 12.0).exp2();
    for j in 0..N_SUB {
        let fc = 300.0 * ((j as f64) / 6.0).exp2();
        if fc * half_band >= 0.46 * fs {
            break;
        }
        base_db[j] = band_energy_db(x_healed, fc / half_band, fc * half_band, fs);
        vec_db[j] = band_energy_db(v_mid, fc / half_band, fc * half_band, fs);
        peak_base = peak_base.max(base_db[j]);
    }
    let floor = peak_base - 42.0;
    let mut active = Vec::new();
    let mut h_eff = [0.0_f64; N_SUB];
    for j in 0..N_SUB {
        if base_db[j] > floor && base_db[j] > -130.0 {
            h_eff[j] = vec_db[j] - base_db[j];
            active.push(j);
        }
    }
    if active.len() < 2 {
        return 0.0;
    }
    let mut max_prom = 0.0_f64;
    for &j in &active {
        let near: Vec<f64> = active
            .iter()
            .copied()
            .filter(|&k| k.abs_diff(j) <= 3)
            .map(|k| h_eff[k])
            .collect();
        if !near.is_empty() {
            let trend = near.iter().sum::<f64>() / (near.len() as f64);
            max_prom = max_prom.max(h_eff[j] - trend);
        }
    }
    max_prom
}

fn estimate_tail_pitch_std_cents(tail_sig: &[f64], f0_hz: f64, fs: f64) -> f64 {
    let sub_w = ((0.036 * fs).round() as usize).max(64);
    let delta = ((0.016 * fs).round() as usize).max(16);
    let frame_len = sub_w + delta;
    let hop = ((0.040 * fs).round() as usize).max(32);
    if tail_sig.len() < frame_len + hop {
        return 0.0;
    }
    let dt = (delta as f64) / fs;
    let step = 2.0 * PI * f0_hz / fs;
    let (ss, cs) = step.sin_cos();
    let denom_w = (sub_w.saturating_sub(1)).max(1) as f64;
    let heterodyne = |sl: &[f64]| -> (f64, f64) {
        let mut c = 1.0_f64;
        let mut s = 0.0_f64;
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        for (i, &val) in sl.iter().enumerate() {
            let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom_w).cos());
            let wv = if val.is_finite() { val * w } else { 0.0 };
            re += wv * c;
            im -= wv * s;
            let nc = c * cs - s * ss;
            let ns = s * cs + c * ss;
            c = nc;
            s = ns;
        }
        (re, im)
    };
    let mut cents = Vec::new();
    let mut start = 0_usize;
    while start + frame_len <= tail_sig.len() {
        let frame = &tail_sig[start..start + frame_len];
        if rms_db(frame) > -58.0 {
            let (re1, im1) = heterodyne(&frame[..sub_w]);
            let (re2, im2) = heterodyne(&frame[delta..delta + sub_w]);
            let (sa, ca) = (2.0 * PI * f0_hz * dt).sin_cos();
            let r1_re = re1 * ca - im1 * sa;
            let r1_im = im1 * ca + re1 * sa;
            let cr_re = re2 * r1_re + im2 * r1_im;
            let cr_im = im2 * r1_re - re2 * r1_im;
            if (cr_re * cr_re + cr_im * cr_im).sqrt() > 1.0e-14 {
                let df = cr_im.atan2(cr_re) / (2.0 * PI * dt);
                let c = 1200.0 * ((f0_hz + df).max(20.0) / f0_hz).log2();
                if c.is_finite() && c.abs() < 80.0 {
                    cents.push(c);
                }
            }
        }
        start += hop;
    }
    if cents.len() < 2 {
        return 0.0;
    }
    let mean = cents.iter().sum::<f64>() / (cents.len() as f64);
    let var = cents.iter().map(|&c| (c - mean).powi(2)).sum::<f64>() / (cents.len() as f64);
    var.max(0.0).sqrt()
}

fn max_solo_tail_window_step_db(v_mid_tail: &[f64], fs: f64) -> f64 {
    let win = ((0.250 * fs).round() as usize).max(64);
    let levels: Vec<f64> = v_mid_tail
        .chunks_exact(win)
        .map(rms_db)
        .filter(|&db| db > -90.0)
        .collect();
    if levels.len() < 2 {
        return 0.0;
    }
    levels
        .windows(2)
        .map(|w| w[1] - w[0])
        .fold(f64::NEG_INFINITY, f64::max)
}

fn compute_correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let ma = a[..n].iter().sum::<f64>() / (n as f64);
    let mb = b[..n].iter().sum::<f64>() / (n as f64);
    let mut num = 0.0_f64;
    let mut da2 = 0.0_f64;
    let mut db2 = 0.0_f64;
    for i in 0..n {
        let da = a[i] - ma;
        let db = b[i] - mb;
        num += da * db;
        da2 += da * da;
        db2 += db * db;
    }
    let den = (da2 * db2).sqrt();
    if den > 1.0e-12 {
        (num / den).clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn max_second_diff(sig: &[f64]) -> f64 {
    sig.windows(3)
        .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs())
        .fold(0.0_f64, f64::max)
}

fn rms_db(sig: &[f64]) -> f64 {
    if sig.is_empty() {
        return -160.0;
    }
    let e = sig
        .iter()
        .map(|&v| if v.is_finite() { v * v } else { 0.0 })
        .sum::<f64>()
        / (sig.len() as f64);
    10.0 * e.max(1.0e-24).log10()
}

/// 5-Gate physical & perceptual audit report for Laws 25, 27 & 28 pure-mono HDR solidification
/// on an arbitrary mono audio buffer (`spectracraft-qa audit-hdr-solid --input <WAV>`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HdrSolidBufferAuditReport {
    pub artifact_sha256: String,
    pub output_sha256: String,
    pub trash_bin_sha256: String,
    pub sample_rate_hz: u32,
    pub frames_audited: usize,
    pub book_prior_id: String,
    pub book_prior_display_name: String,
    pub telemetry: sc_instruments::book_priors::HdrSolidTelemetry,
    pub input_rms_dbfs: f64,
    pub solid_rms_dbfs: f64,
    pub midband_anchor_correlation: f64,
    pub upper_band_gain_db: f64,
    pub closed_loop_reingest_correlation: f64,
    pub closed_loop_rms_drift_db: f64,
    pub gate1_finite_and_bounded_pass: bool,
    pub gate2_passive_sherman_morrison_pass: bool,
    pub gate3_trash_bin_separation_pass: bool,
    pub gate4_anchor_or_upper_completion_pass: bool,
    pub gate5_closed_loop_idempotence_pass: bool,
    pub all_gates_passed: bool,
}

/// Deterministic Study 12 (`Laws 25–28`) 4-proof empirical benchmark report emitted by
/// `spectracraft-qa audit-hdr-solid` / `spectracraft-qa audit-hdr-solid --study12-suite`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HdrSolidStudy12SuiteReport {
    pub passed: bool,
    pub sample_rate_hz: u32,
    pub prior_id: String,
    pub proof1_staircase_hiss_peeling_pass: bool,
    pub proof1_clean_anchor_correlation: f64,
    pub proof1_peeled_shadow_atoms: usize,
    pub proof1_trash_bin_rms_dbfs: f64,
    pub proof2_dropout_biharmonic_healing_pass: bool,
    pub proof2_dropout_recovery_gain_db: f64,
    pub proof2_intact_outside_max_diff: f64,
    pub proof3_brickwall_rosetta_completion_pass: bool,
    pub proof3_healed_upper_partials: usize,
    pub proof3_upper_band_restoration_db: f64,
    pub proof4_passivity_and_law26_vibrato_pass: bool,
    pub proof4_max_passive_energy_delta: f64,
    pub proof4_stretched_vibrato_rate_hz: f64,
    pub proof4_vibrato_rate_error_hz: f64,
}

fn resolve_audit_book_prior(
    prior_hint: Option<&str>,
) -> &'static sc_instruments::book_priors::InstrumentBookPrior {
    if let Some(hint) = prior_hint {
        if let Some(exact) = sc_instruments::book_priors::lookup_book_prior(hint) {
            return exact;
        }
        if let Some(bridged) = sc_instruments::book_priors::bridge_legacy_studio_source(hint) {
            return bridged;
        }
    }
    sc_instruments::book_priors::lookup_book_prior("martin_d28_rosewood_dreadnought")
        .unwrap_or(&sc_instruments::book_priors::CATALOG_204[0])
}

/// Run Laws 25, 27 & 28 pure-mono HDR solidification on `samples_f32` and return the solidified
/// buffer, discarded trash-bin residual, and 5-gate physical/perceptual audit report.
pub fn audit_hdr_solid_buffer_with_outputs(
    artifact_sha256: &str,
    samples_f32: &[f32],
    sample_rate: u32,
    prior_id: Option<&str>,
    controls: sc_instruments::book_priors::HdrSolidGradingControls,
) -> Option<(Vec<f32>, Vec<f32>, HdrSolidBufferAuditReport)> {
    if samples_f32.len() < 256 || !(8_000..=192_000).contains(&sample_rate) {
        return None;
    }
    let prior = resolve_audit_book_prior(prior_id);
    let max_frames = (sample_rate as usize)
        .saturating_mul(6)
        .min(samples_f32.len());
    let slice = &samples_f32[..max_frames];
    let mut eval_controls = controls;
    eval_controls.solo_discarded_trash_bin = false;

    let (solid, trash, telemetry) =
        sc_instruments::book_priors::AcousticHdrSolidPipeline::solidify_and_grade_mono(
            slice,
            sample_rate,
            prior,
            &[],
            &eval_controls,
        );
    if solid.len() != slice.len() || trash.len() != slice.len() {
        return None;
    }

    let in_f64: Vec<f64> = slice
        .iter()
        .map(|&s| if s.is_finite() { f64::from(s) } else { 0.0 })
        .collect();
    let solid_f64: Vec<f64> = solid.iter().map(|&s| f64::from(s)).collect();
    let fs = f64::from(sample_rate);
    let input_rms_dbfs = rms_db(&in_f64);
    let solid_rms_dbfs = rms_db(&solid_f64);

    let finite_bounded = solid.iter().all(|s| s.is_finite() && s.abs() <= 2.0)
        && trash.iter().all(|s| s.is_finite() && s.abs() <= 2.0);
    let gate1_finite_and_bounded_pass =
        finite_bounded && (input_rms_dbfs <= -70.0 || solid_rms_dbfs > -80.0);
    let gate2_passive_sherman_morrison_pass = telemetry.max_passive_energy_delta.is_finite()
        && telemetry.max_passive_energy_delta <= 1.0e-12;
    let total_atoms = telemetry
        .peeled_shadow_atoms
        .saturating_add(telemetry.peeled_highlight_atoms);
    let gate3_trash_bin_separation_pass =
        input_rms_dbfs <= -70.0 || (total_atoms > 0 && telemetry.trash_bin_rms_dbfs.is_finite());

    let midband_anchor_correlation = compute_correlation(&in_f64, &solid_f64);
    let upper_lo = if eval_controls.damaged_cutoff_hz > 250.0 {
        (eval_controls.damaged_cutoff_hz * 1.12).min(0.38 * fs)
    } else {
        1_800.0_f64.min(0.30 * fs)
    };
    let upper_hi = (0.44 * fs).max(upper_lo + 120.0);
    let upper_in_db = band_energy_db(&in_f64, upper_lo, upper_hi, fs);
    let upper_out_db = band_energy_db(&solid_f64, upper_lo, upper_hi, fs);
    let upper_band_gain_db = upper_out_db - upper_in_db;
    let gate4_anchor_or_upper_completion_pass = if eval_controls.damaged_cutoff_hz > 250.0 {
        telemetry.healed_upper_partials > 0 && upper_band_gain_db >= 4.0
    } else {
        input_rms_dbfs <= -70.0 || midband_anchor_correlation >= 0.72
    };

    // Gate 5: Closed-loop re-ingestion idempotence under neutral grading controls.
    let reingest_controls = sc_instruments::book_priors::HdrSolidGradingControls {
        pluck_snap: 1.0,
        overtone_shimmer: 0.0,
        wooden_body_depth: 0.0,
        floor_depth: 1.0,
        midtone_fullness_zone: 0.0,
        damaged_cutoff_hz: 0.0,
        dropout_window_s: None,
        max_waves_per_slice: eval_controls.max_waves_per_slice.clamp(8, 32),
        solo_discarded_trash_bin: false,
    };
    let (reingested, _, _) =
        sc_instruments::book_priors::AcousticHdrSolidPipeline::solidify_and_grade_mono(
            &solid,
            sample_rate,
            prior,
            &[],
            &reingest_controls,
        );
    let reingest_f64: Vec<f64> = reingested.iter().map(|&s| f64::from(s)).collect();
    let closed_loop_reingest_correlation = compute_correlation(&solid_f64, &reingest_f64);
    let closed_loop_rms_drift_db = (rms_db(&reingest_f64) - solid_rms_dbfs).abs();
    let gate5_closed_loop_idempotence_pass = input_rms_dbfs <= -70.0
        || (closed_loop_reingest_correlation >= 0.90 && closed_loop_rms_drift_db <= 1.75);

    let all_gates_passed = gate1_finite_and_bounded_pass
        && gate2_passive_sherman_morrison_pass
        && gate3_trash_bin_separation_pass
        && gate4_anchor_or_upper_completion_pass
        && gate5_closed_loop_idempotence_pass;

    let report = HdrSolidBufferAuditReport {
        artifact_sha256: artifact_sha256.to_owned(),
        output_sha256: crate::sha256_f32_slice(&solid),
        trash_bin_sha256: crate::sha256_f32_slice(&trash),
        sample_rate_hz: sample_rate,
        frames_audited: slice.len(),
        book_prior_id: prior.id.to_owned(),
        book_prior_display_name: prior.display_name.to_owned(),
        telemetry,
        input_rms_dbfs,
        solid_rms_dbfs,
        midband_anchor_correlation,
        upper_band_gain_db,
        closed_loop_reingest_correlation,
        closed_loop_rms_drift_db,
        gate1_finite_and_bounded_pass,
        gate2_passive_sherman_morrison_pass,
        gate3_trash_bin_separation_pass,
        gate4_anchor_or_upper_completion_pass,
        gate5_closed_loop_idempotence_pass,
        all_gates_passed,
    };
    Some((solid, trash, report))
}

/// Convenience wrapper returning only [`HdrSolidBufferAuditReport`].
pub fn audit_hdr_solid_buffer(
    artifact_sha256: &str,
    samples_f32: &[f32],
    sample_rate: u32,
    prior_id: Option<&str>,
    controls: sc_instruments::book_priors::HdrSolidGradingControls,
) -> Option<HdrSolidBufferAuditReport> {
    audit_hdr_solid_buffer_with_outputs(
        artifact_sha256,
        samples_f32,
        sample_rate,
        prior_id,
        controls,
    )
    .map(|(_, _, rep)| rep)
}

/// Execute the deterministic Study 12 (`Laws 25–28`) 4-proof synthetic verification suite.
pub fn run_study12_hdr_solid_suite() -> HdrSolidStudy12SuiteReport {
    let sample_rate = 16_000_u32;
    let fs = f64::from(sample_rate);
    let n = 3_600_usize; // 0.225 s deterministic stiff-string note
    let prior = resolve_audit_book_prior(Some("martin_d28_rosewood_dreadnought"));
    let f0 = 196.0_f64;
    let b_disp = 0.00018_f64;

    // Reference clean dispersive stiff-string note + band-limited 1.25 kHz brickwall variant.
    let mut clean_ref = vec![0.0_f32; n];
    let mut brickwall_in = vec![0.0_f32; n];
    for i in 0..n {
        let t = (i as f64) / fs;
        let atk = (t / 0.003).min(1.0);
        let mut full = 0.0_f64;
        let mut low_only = 0.0_f64;
        for k in 1..=28_usize {
            let kf = k as f64;
            let fk = kf * f0 * (1.0 + b_disp * kf * kf).sqrt();
            if fk >= 0.44 * fs {
                break;
            }
            let env = atk * (-(2.1 + 0.34 * kf) * t).exp() / kf.powf(0.86);
            let wave = env * (2.0 * PI * fk * t + 0.17 * kf).cos();
            full += 0.38 * wave;
            if fk <= 1_250.0 {
                low_only += 0.38 * wave;
            }
        }
        clean_ref[i] = full as f32;
        brickwall_in[i] = low_only as f32;
    }

    // Proof 1: 9-bit quantization staircase + deterministic LCG white hiss -> peeling & anchor fidelity.
    let mut lcg = 0x5EED_1225_9876_4321_u64;
    let mut staircase_noisy = vec![0.0_f32; n];
    for i in 0..n {
        lcg = lcg
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let u = ((lcg >> 32) as f64) / (f64::from(u32::MAX)) - 0.5;
        let quant_9bit = (f64::from(clean_ref[i]) * 256.0).round() / 256.0;
        staircase_noisy[i] = (quant_9bit + 0.008 * u) as f32;
    }
    let neutral_hdr = sc_instruments::book_priors::HdrSolidGradingControls {
        pluck_snap: 1.0,
        overtone_shimmer: 0.0,
        wooden_body_depth: 0.25,
        floor_depth: 1.0,
        midtone_fullness_zone: 0.015,
        damaged_cutoff_hz: 0.0,
        dropout_window_s: None,
        max_waves_per_slice: 18,
        solo_discarded_trash_bin: false,
    };
    let (solid_p1, _trash_p1, tel_p1) =
        sc_instruments::book_priors::AcousticHdrSolidPipeline::solidify_and_grade_mono(
            &staircase_noisy,
            sample_rate,
            prior,
            &[82.41, 110.0, 146.83, 196.0, 246.94, 329.63],
            &neutral_hdr,
        );
    let clean_f64: Vec<f64> = clean_ref.iter().map(|&v| f64::from(v)).collect();
    let solid_p1_f64: Vec<f64> = solid_p1.iter().map(|&v| f64::from(v)).collect();
    let proof1_clean_anchor_correlation = compute_correlation(&clean_f64, &solid_p1_f64);
    let proof1_staircase_hiss_peeling_pass = tel_p1.peeled_shadow_atoms > 10
        && proof1_clean_anchor_correlation >= 0.85
        && tel_p1.trash_bin_rms_dbfs < -28.0;

    // Proof 2: 25-ms severed dropout [0.095, 0.120] s healed via Law 27.1 4th-order screened biharmonic ODE.
    let g0 = ((0.095 * fs).round() as usize).min(n);
    let g1 = ((0.120 * fs).round() as usize).min(n);
    let mut severed = clean_ref.clone();
    for s in &mut severed[g0..g1] {
        *s = 0.0;
    }
    let no_heal_cfg = sc_instruments::book_priors::HdrSolidGradingControls {
        wooden_body_depth: 0.0,
        midtone_fullness_zone: 0.0,
        pluck_snap: 1.0,
        overtone_shimmer: 0.0,
        dropout_window_s: None,
        ..neutral_hdr
    };
    let heal_cfg = sc_instruments::book_priors::HdrSolidGradingControls {
        dropout_window_s: Some([0.095, 0.120]),
        ..no_heal_cfg
    };
    let (unhealed_gap, _, _) =
        sc_instruments::book_priors::AcousticHdrSolidPipeline::solidify_and_grade_mono(
            &severed,
            sample_rate,
            prior,
            &[],
            &no_heal_cfg,
        );
    let (healed_gap, _, _) =
        sc_instruments::book_priors::AcousticHdrSolidPipeline::solidify_and_grade_mono(
            &severed,
            sample_rate,
            prior,
            &[],
            &heal_cfg,
        );
    let mid_g0 = g0 + (g1 - g0) / 4;
    let mid_g1 = g1 - (g1 - g0) / 4;
    let unhealed_gap_db = rms_db(
        &unhealed_gap[mid_g0..mid_g1]
            .iter()
            .map(|&v| f64::from(v))
            .collect::<Vec<_>>(),
    );
    let healed_gap_db = rms_db(
        &healed_gap[mid_g0..mid_g1]
            .iter()
            .map(|&v| f64::from(v))
            .collect::<Vec<_>>(),
    );
    let proof2_dropout_recovery_gain_db = healed_gap_db - unhealed_gap_db;
    let anchor_check_end = g0.saturating_sub(640).max(128);
    let healed_outside: Vec<f64> = healed_gap[..anchor_check_end]
        .iter()
        .map(|&v| f64::from(v))
        .collect();
    let unhealed_outside: Vec<f64> = unhealed_gap[..anchor_check_end]
        .iter()
        .map(|&v| f64::from(v))
        .collect();
    let intact_outside_corr = compute_correlation(&healed_outside, &unhealed_outside);
    let proof2_intact_outside_max_diff = (0..anchor_check_end)
        .map(|idx| (healed_outside[idx] - unhealed_outside[idx]).abs())
        .fold(0.0_f64, f64::max);
    let proof2_dropout_biharmonic_healing_pass = proof2_dropout_recovery_gain_db >= 15.0
        && intact_outside_corr >= 0.9995
        && proof2_intact_outside_max_diff <= 0.015;

    // Proof 3: Brickwall 1.28 kHz cutoff -> Law 27.2 Rosetta-Stone upper-harmonic completion.
    let rosetta_cfg = sc_instruments::book_priors::HdrSolidGradingControls {
        damaged_cutoff_hz: 1_280.0,
        overtone_shimmer: 1.25,
        wooden_body_depth: 0.20,
        ..neutral_hdr
    };
    let (completed, _, tel_p3) =
        sc_instruments::book_priors::AcousticHdrSolidPipeline::solidify_and_grade_mono(
            &brickwall_in,
            sample_rate,
            prior,
            &[],
            &rosetta_cfg,
        );
    let bw_in_f64: Vec<f64> = brickwall_in.iter().map(|&v| f64::from(v)).collect();
    let comp_f64: Vec<f64> = completed.iter().map(|&v| f64::from(v)).collect();
    let hi_before_db = band_energy_db(&bw_in_f64, 1_500.0, 5_800.0, fs);
    let hi_after_db = band_energy_db(&comp_f64, 1_500.0, 5_800.0, fs);
    let proof3_upper_band_restoration_db = hi_after_db - hi_before_db;
    let proof3_brickwall_rosetta_completion_pass =
        tel_p3.healed_upper_partials > 0 && proof3_upper_band_restoration_db >= 10.0;

    // Proof 4: Passive mono Sherman-Morrison energy bound (<= 1e-12) + Law 26 5.8 Hz vibrato invariance at 2.0x stretch.
    let hop_s = 0.010_f64;
    let pitch_hops: Vec<f64> = (0..90_usize)
        .map(|k| {
            let t = (k as f64) * hop_s;
            let cents = 28.0 * (2.0 * PI * 5.8 * t).sin();
            220.0 * 2.0_f64.powf(cents / 1200.0)
        })
        .collect();
    let (proof4_stretched_vibrato_rate_hz, proof4_vibrato_rate_error_hz) = if let Some(decomp) =
        sc_reperform::vector_bezier::decompose_note_pitch_spine(&pitch_hops, 0.0, hop_s, 6)
    {
        let stretched_samples: Vec<f64> = (0..180_usize)
            .map(|k| {
                let wt = (k as f64) * hop_s;
                let hz = decomp.eval_time_elastic_pitch_hz(wt, 2.0, 1.0);
                1200.0 * (hz / 220.0).log2()
            })
            .collect();
        let mut best_f = 0.0_f64;
        let mut best_p = -1.0_f64;
        for step_idx in 0..=80_usize {
            let cand_hz = 3.0 + (step_idx as f64) * 0.05;
            let p = single_freq_power(&stretched_samples, cand_hz, 1.0 / hop_s);
            if p > best_p {
                best_p = p;
                best_f = cand_hz;
            }
        }
        (best_f, (best_f - 5.8).abs())
    } else {
        (0.0, 5.8)
    };
    let max_passive = tel_p1
        .max_passive_energy_delta
        .max(tel_p3.max_passive_energy_delta);
    let proof4_passivity_and_law26_vibrato_pass =
        max_passive <= 1.0e-12 && proof4_vibrato_rate_error_hz <= 0.15;

    let passed = proof1_staircase_hiss_peeling_pass
        && proof2_dropout_biharmonic_healing_pass
        && proof3_brickwall_rosetta_completion_pass
        && proof4_passivity_and_law26_vibrato_pass;

    HdrSolidStudy12SuiteReport {
        passed,
        sample_rate_hz: sample_rate,
        prior_id: prior.id.to_owned(),
        proof1_staircase_hiss_peeling_pass,
        proof1_clean_anchor_correlation,
        proof1_peeled_shadow_atoms: tel_p1.peeled_shadow_atoms,
        proof1_trash_bin_rms_dbfs: tel_p1.trash_bin_rms_dbfs,
        proof2_dropout_biharmonic_healing_pass,
        proof2_dropout_recovery_gain_db,
        proof2_intact_outside_max_diff,
        proof3_brickwall_rosetta_completion_pass,
        proof3_healed_upper_partials: tel_p3.healed_upper_partials,
        proof3_upper_band_restoration_db,
        proof4_passivity_and_law26_vibrato_pass,
        proof4_max_passive_energy_delta: max_passive,
        proof4_stretched_vibrato_rate_hz,
        proof4_vibrato_rate_error_hz,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_audit_suite_passes_healthy_phrase_and_catches_all_negative_controls() {
        let report = run_vector_layer_self_audit_suite();
        assert_eq!(report["passed"], true, "self audit failed: {report}");
        assert_eq!(report["negative_controls"]["all_caught"], true);
    }

    #[test]
    fn study12_hdr_solid_suite_and_buffer_auditor_pass_all_gates() {
        let suite = run_study12_hdr_solid_suite();
        assert!(
            suite.passed,
            "Study 12 Laws 25-28 proof suite failed: {suite:?}"
        );

        let fs = 16_000_u32;
        let phrase_f64 = synthesize_decayed_guitar_phrase(f64::from(fs), 146.83, 0.22);
        let phrase_f32: Vec<f32> = phrase_f64.iter().map(|&v| v as f32).collect();
        let sha = crate::sha256_f32_slice(&phrase_f32);
        let controls = sc_instruments::book_priors::HdrSolidGradingControls {
            max_waves_per_slice: 18,
            ..sc_instruments::book_priors::HdrSolidGradingControls::default()
        };
        let buf_rep = audit_hdr_solid_buffer(
            &sha,
            &phrase_f32,
            fs,
            Some("martin_d28_rosewood_dreadnought"),
            controls,
        )
        .expect("buffer report present");
        assert!(
            buf_rep.all_gates_passed,
            "HDR solid buffer audit failed: {buf_rep:?}"
        );
    }

    #[test]
    fn kingpin_01_and_03_preserve_82hz_guitar_e2_and_keep_48k_96k_psd_invariant() {
        let sig_48: Vec<f64> = (0..4096)
            .map(|i| 0.35 * (2.0 * PI * 82.406_9 * (i as f64) / 48_000.0).sin())
            .collect();
        let sig_96: Vec<f64> = (0..8192)
            .map(|i| 0.35 * (2.0 * PI * 82.406_9 * (i as f64) / 96_000.0).sin())
            .collect();
        let p48 = sc_core::dsp::parseval_invariant_bin_psd_v2_per_hz(&sig_48, 48_000, 82.406_9);
        let p96 = sc_core::dsp::parseval_invariant_bin_psd_v2_per_hz(&sig_96, 96_000, 82.406_9);
        assert!((10.0 * (p96 / p48).log10()).abs() < 0.05);

        // Plucked 82.41 Hz guitar E2 note must be classified MusicalStringFundamental and never notched
        let fs = 48_000.0;
        let guitar_e2 = synthesize_decayed_guitar_phrase(fs, 82.406_9, 1.1);
        assert_eq!(
            sc_core::dsp::classify_low_freq_line_from_pcm(&guitar_e2, 82.406_9, fs),
            sc_core::dsp::LowFreqLineVerdict::MusicalStringFundamental
        );
        let mut cleaner = BaseCleanHealMask::from_auto_grid(&guitar_e2, 82.406_9, fs);
        let cleaned = cleaner.process_clean(&guitar_e2);
        let e_before = band_energy_db(&guitar_e2, 75.0, 90.0, fs);
        let e_after = band_energy_db(&cleaned, 75.0, 90.0, fs);
        assert!(
            (e_after - e_before).abs() < 1.5,
            "82.41 Hz guitar E2 fundamental was over-attenuated: before={e_before:.2} after={e_after:.2}"
        );
    }
}
