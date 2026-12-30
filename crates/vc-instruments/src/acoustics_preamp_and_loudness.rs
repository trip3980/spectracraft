// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Stage-3 2x oversampled triode/transformer preamp coloration, ITU-R BS.1770-4 K-weighted
//! integrated LUFS and 4x true-peak metering, and deterministic 24-bit TPDF quantizer spoke
//! for `acoustics_physics`.

use super::*;

// ======================= 11. STAGE 3 OVERSAMPLED PREAMP STAGE =======================

/// 2× oversampled asymmetric triode/transformer studio preamp coloration stage.
///
/// Strictly bit-identical pass-through when `drive <= 1e-6`, and exact `0.0` on digital
/// silence (zero synthetic hum or hiss).
pub struct PreampStage {
    bypass: bool,
    drive: f64,
    dc_bias: f64,
    bias_offset: f64,
    aa_up: Biquad2,
    aa_dn: Biquad2,
    dc_block: Biquad2,
    attack_a: f64,
    release_a: f64,
    sag_env: f64,
    prev_x: f64,
}

impl PreampStage {
    pub fn new(sample_rate: u32, drive_0_to_1: f64) -> Self {
        let fs = f64::from(sample_rate.clamp(8_000, 384_000));
        let os_fs = fs * 2.0;
        let d = if drive_0_to_1.is_finite() {
            drive_0_to_1.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bypass = d <= 1e-6;
        let gain_drive = 1.0 + 3.2 * d;
        let dc_bias = 0.09 * d;
        Self {
            bypass,
            drive: gain_drive,
            dc_bias,
            bias_offset: dc_bias.tanh(),
            aa_up: Biquad2::lowpass_q(os_fs, fs * 0.43, 0.707),
            aa_dn: Biquad2::lowpass_q(os_fs, fs * 0.43, 0.707),
            dc_block: Biquad2::highpass_q(fs, 22.0, 0.707),
            attack_a: (-1.0 / (0.010 * os_fs)).exp(),
            release_a: (-1.0 / (0.120 * os_fs)).exp(),
            sag_env: 0.0,
            prev_x: 0.0,
        }
    }

    pub fn apply_slice(&mut self, input: &[f32]) -> Vec<f32> {
        if self.bypass {
            return input.to_vec();
        }
        let mut out = Vec::with_capacity(input.len());
        for &s in input {
            let cur_x = if s.is_finite() {
                flush_subnormal(f64::from(s))
            } else {
                0.0
            };
            let pair = [0.5 * (self.prev_x + cur_x), cur_x];
            self.prev_x = cur_x;
            let mut y = 0.0_f64;
            for &x_os in &pair {
                let xf = self.aa_up.tick(x_os);
                let abs_x = (xf * self.drive).abs();
                let coeff = if abs_x > self.sag_env {
                    self.attack_a
                } else {
                    self.release_a
                };
                self.sag_env = flush_subnormal(coeff * self.sag_env + (1.0 - coeff) * abs_x);
                let sag = 1.0 / (1.0 + 0.22 * self.sag_env);
                let driven = xf * self.drive * sag;
                // Asymmetric tube/transformer transfer: exact 0.0 when driven == 0.0
                let triode = ((driven + self.dc_bias).tanh() - self.bias_offset) / self.drive;
                let xformer = triode * (1.0 - 0.08 * (triode * self.drive).abs().min(1.0));
                y = self.aa_dn.tick(xformer);
            }
            let clean = self.dc_block.tick(y);
            out.push(if clean.is_finite() {
                flush_subnormal_f32(clean as f32)
            } else {
                0.0
            });
        }
        out
    }
}

// ======================= 12. ITU-R BS.1770-4 LUFS, 4X TRUE PEAK & 24-BIT TPDF =======================

/// Loudness and delivery metering readout conforming to ITU-R BS.1770-4.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoudnessMetrics {
    pub integrated_lufs: f64,
    pub sample_peak_dbfs: f64,
    pub true_peak_dbtp: f64,
}

/// 8-tap Hann-windowed sinc fractional-delay weights for phase `frac` in `(0.0, 1.0)`
/// across tap offsets `[-3, -2, -1, 0, +1, +2, +3, +4]` (ITU-R BS.1770-4 true-peak class).
pub fn sinc8_weights_phase(frac: f64) -> [f64; 8] {
    let f = if frac.is_finite() {
        frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut w = [0.0_f64; 8];
    let mut sum = 0.0_f64;
    for (idx, k) in (-3_i32..=4_i32).enumerate() {
        let d = f64::from(k) - f;
        let sinc = if d.abs() < 1e-12 {
            1.0
        } else {
            let x = PI * d;
            x.sin() / x
        };
        let win = 0.5 * (1.0 + (PI * d / 4.5).cos());
        w[idx] = sinc * win;
        sum += w[idx];
    }
    if sum.abs() > 1e-12 {
        for v in &mut w {
            *v /= sum;
        }
    }
    w
}

/// Measure 4× oversampled inter-sample true peak (linear amplitude) using an 8-tap
/// Hann-windowed sinc polyphase interpolator at phases `{0.0, 0.25, 0.50, 0.75}` with
/// zero-padded boundary taps and per-sample non-finite sanitization.
pub fn measure_true_peak_4x_linear(samples: &[f32]) -> f64 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let sample_at = |idx: isize| -> f64 {
        if idx >= 0 && (idx as usize) < n {
            let s = samples[idx as usize];
            if s.is_finite() {
                f64::from(s)
            } else {
                0.0
            }
        } else {
            0.0
        }
    };

    let mut peak = 0.0_f64;
    for &s in samples {
        if s.is_finite() {
            peak = peak.max(f64::from(s).abs());
        }
    }

    let phases = [
        sinc8_weights_phase(0.25),
        sinc8_weights_phase(0.50),
        sinc8_weights_phase(0.75),
    ];

    let start_i = -3_isize;
    let end_i = (n as isize) + 2;
    for i in start_i..=end_i {
        for w in &phases {
            let mut y = 0.0_f64;
            for (t, &wt) in w.iter().enumerate() {
                let tap_idx = i + (t as isize) - 3;
                y += sample_at(tap_idx) * wt;
            }
            if y.is_finite() {
                peak = peak.max(y.abs());
            }
        }
    }
    peak
}

/// Apply ITU-R BS.1770-4 K-weighting pre-filter (Stage 1: +4 dB high-shelf @ 1681.97 Hz,
/// Stage 2: RLB high-pass @ 38.14 Hz) and compute gated integrated loudness (LUFS) plus
/// 4× oversampled true peak (dBTP) across one or two channels.
pub fn measure_loudness_bs1770(channels: &[&[f32]], rate: u32) -> LoudnessMetrics {
    if channels.is_empty() || channels.iter().all(|c| c.is_empty()) {
        return LoudnessMetrics {
            integrated_lufs: -120.0,
            sample_peak_dbfs: -120.0,
            true_peak_dbtp: -120.0,
        };
    }
    let fs = f64::from(rate.clamp(8_000, 384_000));
    let n = channels.iter().map(|c| c.len()).min().unwrap_or(0);
    let mut sample_peak = 0.0_f64;
    let mut true_peak = 0.0_f64;

    let mut weighted: Vec<Vec<f64>> = Vec::with_capacity(channels.len());
    for &ch in channels {
        for &s in ch {
            if s.is_finite() {
                sample_peak = sample_peak.max(f64::from(s).abs());
            }
        }
        true_peak = true_peak.max(measure_true_peak_4x_linear(ch));

        let mut shelf = Biquad2::high_shelf(fs, 1681.974450955533, 0.7071752369554196, 4.0);
        let mut rlb = Biquad2::highpass_q(fs, 38.13547087602444, 0.5003270373238773);
        let mut w_ch = Vec::with_capacity(n);
        for &s in ch.iter().take(n) {
            let v = if s.is_finite() { f64::from(s) } else { 0.0 };
            w_ch.push(rlb.tick(shelf.tick(v)));
        }
        weighted.push(w_ch);
    }

    // 400 ms gating blocks with 75% overlap (100 ms step) per ITU-R BS.1770-4
    let block_len = ((0.400 * fs).round() as usize).max(1).min(n.max(1));
    let step = ((0.100 * fs).round() as usize).max(1);
    let mut block_powers = Vec::new();
    let mut pos = 0_usize;
    while pos + block_len <= n {
        let mut z_sum = 0.0_f64;
        for ch in &weighted {
            let ms: f64 =
                ch[pos..pos + block_len].iter().map(|v| v * v).sum::<f64>() / block_len as f64;
            z_sum += ms; // L/R channel weighting G_i = 1.0
        }
        block_powers.push(z_sum);
        pos += step;
    }
    if block_powers.is_empty() && n > 0 {
        let mut z_sum = 0.0_f64;
        for ch in &weighted {
            z_sum += ch.iter().map(|v| v * v).sum::<f64>() / n as f64;
        }
        block_powers.push(z_sum);
    }

    // Absolute gate at -70 LUFS -> z_thresh_abs = 10^((-70 + 0.691) / 10)
    let abs_thresh = 10.0_f64.powf((-70.0 + 0.691) / 10.0);
    let above_abs: Vec<f64> = block_powers
        .iter()
        .copied()
        .filter(|&p| p > abs_thresh)
        .collect();

    let integrated_lufs = if above_abs.is_empty() {
        -120.0
    } else {
        let mean_abs = above_abs.iter().sum::<f64>() / above_abs.len() as f64;
        // Relative gate at -10 LU below ungated average
        let rel_thresh = mean_abs * 10.0_f64.powf(-10.0 / 10.0);
        let above_rel: Vec<f64> = above_abs
            .iter()
            .copied()
            .filter(|&p| p > rel_thresh)
            .collect();
        let final_mean = if above_rel.is_empty() {
            mean_abs
        } else {
            above_rel.iter().sum::<f64>() / above_rel.len() as f64
        };
        (-0.691 + 10.0 * final_mean.max(1e-12).log10()).clamp(-120.0, 12.0)
    };

    let to_db = |lin: f64| {
        if lin <= 1e-12 {
            -120.0
        } else {
            20.0 * lin.log10()
        }
    };

    LoudnessMetrics {
        integrated_lufs,
        sample_peak_dbfs: to_db(sample_peak),
        true_peak_dbtp: to_db(true_peak),
    }
}

/// Deterministic Triangular-PDF (TPDF) dithered 24-bit signed integer quantizer
/// (`[-8388608, 8388607]`) eliminating harmonic quantization distortion on quiet fade-outs.
pub fn quantize_i24_tpdf(samples: &[f32], seed: u64) -> Vec<i32> {
    let scale = 8_388_607.0_f64;
    let mut state = seed ^ 0x9e37_79b9_7f4a_7c15;
    let mut next_u = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 11) as f64) / ((1_u64 << 53) as f64)
    };
    samples
        .iter()
        .map(|&s| {
            let v = if s.is_finite() {
                f64::from(s).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            // TPDF dither in [-1.0, +1.0] LSB (difference of two uniform [0,1) variables)
            let dither_lsb = next_u() - next_u();
            (v * scale + dither_lsb)
                .round()
                .clamp(-8_388_608.0, 8_388_607.0) as i32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measure_true_peak_4x_detects_short_buffer_and_nan_adjacent_overshoot() {
        const S: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let short_overshoot = [S, S, -S, -S];
        let tp_short = measure_true_peak_4x_linear(&short_overshoot);
        assert!(
            tp_short > 0.90,
            "expected 4-sample inter-sample true-peak overshoot > 0.90, got {tp_short}"
        );

        let nan_neighbor = [0.0_f32, 0.0, 0.0, S, S, -S, f32::NAN, 0.0];
        let tp_nan = measure_true_peak_4x_linear(&nan_neighbor);
        assert!(
            tp_nan > 0.85,
            "expected NaN-adjacent inter-sample true-peak overshoot > 0.85, got {tp_nan}"
        );
    }
}
