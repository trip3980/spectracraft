// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Frequency-dependent 6-band off-axis polar attenuation (`offaxis_6band_pressure`) and
//! energy-preserving 8-channel Householder Feedback Delay Network (`LateRoomFdn`, Jot & Chaigne 1991).

use std::f64::consts::PI;

use super::flush_subnormal;
use crate::studio_catalog::{Pattern, PublishedOffaxisTable, BANDS_HZ};

// ======================= 5. FREQUENCY-DEPENDENT OFF-AXIS POLAR =======================

fn sorted_unique_freq_pairs(freqs: &[f32], vals: &[f32]) -> Option<Vec<(f64, f64)>> {
    if freqs.is_empty()
        || freqs.len() != vals.len()
        || !freqs.iter().all(|f| f.is_finite() && *f > 0.0)
        || !vals.iter().all(|v| v.is_finite())
    {
        return None;
    }
    let mut pairs: Vec<(f64, f64)> = freqs
        .iter()
        .zip(vals.iter())
        .map(|(&f, &v)| (f64::from(f), f64::from(v)))
        .collect();
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut deduped: Vec<(f64, f64)> = Vec::with_capacity(pairs.len());
    let mut idx = 0_usize;
    while idx < pairs.len() {
        let f_anchor = pairs[idx].0;
        let mut sum_v = pairs[idx].1;
        let mut count = 1_usize;
        while idx + count < pairs.len() && (pairs[idx + count].0 - f_anchor).abs() <= 1e-6 {
            sum_v += pairs[idx + count].1;
            count += 1;
        }
        deduped.push((f_anchor, sum_v / count as f64));
        idx += count;
    }
    Some(deduped)
}

fn interp_table_db(freqs: &[f32], vals: &[f32], target_hz: f64) -> Option<f64> {
    if !target_hz.is_finite() {
        return None;
    }
    let pairs = sorted_unique_freq_pairs(freqs, vals)?;
    if pairs.is_empty() {
        return None;
    }
    if target_hz <= pairs[0].0 || pairs.len() == 1 {
        return Some(pairs[0].1.clamp(-36.0, 6.0));
    }
    let last = pairs.len() - 1;
    if target_hz >= pairs[last].0 {
        return Some(pairs[last].1.clamp(-36.0, 6.0));
    }
    let log_t = target_hz.max(1.0).ln();
    for i in 0..last {
        let f0 = pairs[i].0.max(1.0);
        let f1 = pairs[i + 1].0.max(f0 + 1e-6);
        if target_hz >= f0 && target_hz <= f1 {
            let u = ((log_t - f0.ln()) / (f1.ln() - f0.ln())).clamp(0.0, 1.0);
            let db = pairs[i].1 + u * (pairs[i + 1].1 - pairs[i].1);
            return Some(db.clamp(-36.0, 6.0));
        }
    }
    None
}

/// Evaluate frequency-dependent 6-band polar pressure gain for arrival cosine `cos_theta`
/// using a Mic Archive `PublishedOffaxisTable` (preserving polarity sign from `fallback_pattern`).
pub fn offaxis_6band_pressure(
    table: &PublishedOffaxisTable,
    cos_theta: f64,
    fallback_pattern: Pattern,
) -> Option<[f64; 6]> {
    if table.freqs_hz.len() < 2
        || table.atten_90deg_db.len() != table.freqs_hz.len()
        || table.atten_180deg_db.len() != table.freqs_hz.len()
    {
        return None;
    }
    let pairs_90 = sorted_unique_freq_pairs(&table.freqs_hz, &table.atten_90deg_db)?;
    let pairs_180 = sorted_unique_freq_pairs(&table.freqs_hz, &table.atten_180deg_db)?;
    if pairs_90.len() < 2 || pairs_180.len() < 2 {
        return None;
    }
    let c = if cos_theta.is_finite() {
        cos_theta.clamp(-1.0, 1.0)
    } else {
        1.0
    };
    let deg = c.acos().to_degrees();
    let sign = if fallback_pattern.pressure(c) < 0.0 {
        -1.0
    } else {
        1.0
    };

    let mut out = [0.0_f64; 6];
    for (b, &hz) in BANDS_HZ.iter().enumerate() {
        let db90 = interp_table_db(&table.freqs_hz, &table.atten_90deg_db, hz)?;
        let db180 = interp_table_db(&table.freqs_hz, &table.atten_180deg_db, hz)?;
        let g90 = 10.0_f64.powf(db90 / 20.0).clamp(0.0, 1.25);
        let g180 = 10.0_f64.powf(db180 / 20.0).clamp(0.0, 1.25);
        let mag = if deg <= 90.0 {
            let t = deg / 90.0;
            // Smooth cosine interpolation between 0° (1.0) and 90° (g90)
            let w = 0.5 * (1.0 - (PI * t).cos());
            1.0 + (g90 - 1.0) * w
        } else {
            let t = (deg - 90.0) / 90.0;
            let w = 0.5 * (1.0 - (PI * t).cos());
            g90 + (g180 - g90) * w
        };
        out[b] = sign * mag;
    }
    Some(out)
}

// ======================= 6. HYBRID FDN LATE REVERBERATION =======================

/// Eyring reverberation time estimate (seconds) from room volume `V`, total surface area `S`,
/// and area-weighted mean effective absorption `alpha_bar`. Returns `None` if invalid or anechoic.
pub fn eyring_rt60_seconds(volume_m3: f64, area_m2: f64, alpha_bar: f64) -> Option<f64> {
    if !volume_m3.is_finite()
        || !area_m2.is_finite()
        || !alpha_bar.is_finite()
        || volume_m3 <= 0.1
        || area_m2 <= 0.1
        || alpha_bar <= 1e-4
        || alpha_bar >= 0.999
    {
        return None;
    }
    let denom = -area_m2 * (1.0 - alpha_bar).ln();
    if denom <= 1e-9 {
        return None;
    }
    let rt60 = 0.161 * volume_m3 / denom;
    rt60.is_finite().then_some(rt60.clamp(0.04, 12.0))
}

/// Physical diffuse mixing time estimate (seconds): `t_m ≈ sqrt(V) / 1000 * 20` (Polack / Lindau),
/// bounded cleanly to `[0.012, 0.12]` s.
pub fn mixing_time_seconds(volume_m3: f64) -> f64 {
    if !volume_m3.is_finite() || volume_m3 <= 0.1 {
        return 0.025;
    }
    (0.020 * volume_m3.sqrt()).clamp(0.012, 0.120)
}

/// Energy-preserving 8-channel Householder Feedback Delay Network (Jot & Chaigne 1991;
/// Schlecht & Habets 2017) calibrated strictly from room dimensions and 6-face absorption.
///
/// The Householder matrix `H = I - (2/N) * 1 * 1^T` is strictly orthogonal (`H^T H = I`),
/// ensuring lossless energy circulation whose decay rate is governed exclusively by the
/// per-channel 1-pole frequency-dependent Eyring absorption filters.
pub struct LateRoomFdn {
    delays: [Vec<f64>; 8],
    pos: [usize; 8],
    lp_state: [f64; 8],
    g_dc: [f64; 8],
    g_lp_coeff: [f64; 8],
    predelay: Vec<f64>,
    predelay_pos: usize,
    wet_gain: f64,
    rt60_max_s: f64,
    predelay_s: f64,
}

impl LateRoomFdn {
    /// Construct an 8-channel FDN strictly from physical room dimensions `dims_m` and
    /// 6-face effective absorption `[face][band]`. Returns `None` for non-reflective or
    /// open/anechoic spaces so zero artificial reverb is ever injected.
    pub fn from_room_physics(
        sample_rate: u32,
        dims_m: [f64; 3],
        faces_eff_alpha: &[[f64; 6]; 6],
        speed_of_sound_mps: f64,
        direct_distance_m: f64,
        first_late_delay_s: f64,
    ) -> Option<Self> {
        let [w, l, h] = dims_m;
        if !w.is_finite() || !l.is_finite() || !h.is_finite() || w <= 0.2 || l <= 0.2 || h <= 0.2 {
            return None;
        }
        let volume = w * l * h;
        let face_areas = [l * h, l * h, w * h, w * h, w * l, w * l];
        let total_area: f64 = face_areas.iter().sum();

        // Compute area-weighted low-band (125-500 Hz) and high-band (1-4 kHz) absorption
        let mut a_low = 0.0;
        let mut a_high = 0.0;
        for f in 0..6 {
            let safe_band = |v: f64| {
                if v.is_finite() {
                    v.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            };
            let low_avg = (safe_band(faces_eff_alpha[f][0])
                + safe_band(faces_eff_alpha[f][1])
                + safe_band(faces_eff_alpha[f][2]))
                / 3.0;
            let high_avg = (safe_band(faces_eff_alpha[f][3])
                + safe_band(faces_eff_alpha[f][4])
                + safe_band(faces_eff_alpha[f][5]))
                / 3.0;
            a_low += face_areas[f] * low_avg;
            a_high += face_areas[f] * high_avg;
        }
        let alpha_low = (a_low / total_area).clamp(0.0, 0.999);
        let alpha_high = (a_high / total_area).clamp(0.0, 0.999);

        // If the room is nearly anechoic (>92% average absorption), no diffuse tail exists
        if alpha_low > 0.92 && alpha_high > 0.92 {
            return None;
        }

        let rt_low = eyring_rt60_seconds(volume, total_area, alpha_low)?;
        let rt_high = eyring_rt60_seconds(volume, total_area, alpha_high).unwrap_or(rt_low * 0.65);

        let fs = f64::from(sample_rate.clamp(8_000, 384_000));
        let c = if speed_of_sound_mps.is_finite() {
            speed_of_sound_mps.clamp(250.0, 420.0)
        } else {
            343.0
        };
        // Mean free path L_mfp = 4V / S -> base delay scaled across 8 mutually prime lengths
        let mfp_samples = ((4.0 * volume / total_area) / c * fs).clamp(97.0, fs * 0.08);
        let prime_ratios: [f64; 8] = [0.71, 0.83, 0.97, 1.13, 1.29, 1.49, 1.73, 1.99];
        let base_primes: [usize; 8] = [149, 191, 239, 293, 353, 419, 499, 577];

        let max_delay = (fs as usize / 2).max(128);
        let mut delay_lens = [0_usize; 8];
        for i in 0..8 {
            let scaled = (mfp_samples * prime_ratios[i]).round() as usize;
            // Ensure mutually distinct odd/prime-like lengths
            delay_lens[i] = scaled.max(base_primes[i] / 2).min(max_delay) | 1;
        }

        let mut g_dc = [0.0_f64; 8];
        let mut g_lp_coeff = [0.0_f64; 8];
        for i in 0..8 {
            let tau_i = delay_lens[i] as f64 / fs;
            let gain_low = 10.0_f64.powf(-3.0 * tau_i / rt_low).clamp(0.0, 0.996);
            let gain_high = 10.0_f64
                .powf(-3.0 * tau_i / rt_high.min(rt_low))
                .clamp(0.0, gain_low);
            g_dc[i] = gain_low;
            // 1-pole Jot damping coefficient p in y[n] = (1 - p)*x[n] + p*y[n-1]
            let ratio = (gain_high / gain_low.max(1e-6)).clamp(0.05, 1.0);
            g_lp_coeff[i] = ((1.0 - ratio) / (1.0 + ratio)).clamp(0.0, 0.88);
        }

        // Physical diffuse-field energy scaling relative to direct field (critical distance r_c)
        let alpha_mean = 0.5 * (alpha_low + alpha_high);
        let room_const = total_area * alpha_mean / (1.0 - alpha_mean).max(0.02);
        let r_direct = if direct_distance_m.is_finite() {
            direct_distance_m.max(0.2)
        } else {
            0.40
        };
        // Diffuse-to-direct pressure ratio ~ sqrt(4 / (room_const / (4*pi*r^2))) = 4 * sqrt(pi) * r / sqrt(R)
        // Attenuated by 0.22 because early orders 1..4 are already synthesized by image-source.
        let diffuse_ratio =
            (0.22 * r_direct * (16.0 * PI / room_const.max(0.5)).sqrt()).clamp(0.0, 0.55);

        let safe_first_late = if first_late_delay_s.is_finite() {
            first_late_delay_s
        } else {
            0.0
        };
        let predelay_s = safe_first_late.max(mixing_time_seconds(volume));
        let predelay_len = ((predelay_s * fs).round() as usize).clamp(16, max_delay);

        Some(Self {
            delays: std::array::from_fn(|i| vec![0.0_f64; delay_lens[i]]),
            pos: [0; 8],
            lp_state: [0.0; 8],
            g_dc,
            g_lp_coeff,
            predelay: vec![0.0_f64; predelay_len],
            predelay_pos: 0,
            wet_gain: diffuse_ratio,
            rt60_max_s: rt_low.max(rt_high),
            predelay_s,
        })
    }

    /// Unbounded offline decay tail duration (seconds) needed to reach `-threshold_db`.
    pub fn unbounded_tail_seconds(&self, threshold_db: f64) -> f64 {
        let target_db = if threshold_db.is_finite() {
            threshold_db.clamp(24.0, 120.0)
        } else {
            90.0
        };
        (self.predelay_s + self.rt60_max_s * (target_db / 60.0)).max(0.15)
    }

    /// Recommended offline decay tail duration (seconds) to reach `-threshold_db`
    /// (e.g. `threshold_db = 90.0` for `-90 dBFS`), bounded by `max_tail_s`.
    pub fn recommended_tail_seconds(&self, threshold_db: f64, max_tail_s: f64) -> f64 {
        let cap_s = if max_tail_s.is_finite() {
            max_tail_s.max(0.5)
        } else {
            10.0
        };
        self.unbounded_tail_seconds(threshold_db).min(cap_s)
    }

    /// Upper-bound peak amplitude remaining inside the FDN predelay, delay lines, and damping
    /// filters (scaled by `wet_gain`) after rendering finishes (Audit F15).
    pub fn residual_peak(&self) -> f64 {
        let mut peak = 0.0_f64;
        for &s in &self.predelay {
            let a = s.abs();
            if a.is_finite() && a > peak {
                peak = a;
            }
        }
        for line in &self.delays {
            for &s in line {
                let a = s.abs();
                if a.is_finite() && a > peak {
                    peak = a;
                }
            }
        }
        for &s in &self.lp_state {
            let a = s.abs();
            if a.is_finite() && a > peak {
                peak = a;
            }
        }
        peak * self.wet_gain.abs()
    }

    /// Process one input sample and return the diffuse late-room contribution ONLY
    /// (caller sums this contribution with the early image-source capture output).
    #[inline]
    pub fn tick(&mut self, x: f64) -> f64 {
        let safe_x = if x.is_finite() {
            flush_subnormal(x)
        } else {
            0.0
        };
        let delayed_in = self.predelay[self.predelay_pos];
        self.predelay[self.predelay_pos] = safe_x;
        self.predelay_pos = (self.predelay_pos + 1) % self.predelay.len();

        let mut d_out = [0.0_f64; 8];
        let mut sum = 0.0_f64;
        for (i, slot) in d_out.iter_mut().enumerate() {
            let raw = self.delays[i][self.pos[i]];
            // Per-channel 1-pole frequency-dependent Eyring damping
            let p = self.g_lp_coeff[i];
            let filt = flush_subnormal((1.0 - p) * raw + p * self.lp_state[i]);
            self.lp_state[i] = filt;
            let damped = filt * self.g_dc[i];
            *slot = damped;
            sum += damped;
        }

        // Orthogonal 8x8 Householder mixing: H * v = v - (2/8) * sum(v)
        let mean2 = 0.25 * sum;
        let inj = delayed_in * (1.0 / 8.0_f64.sqrt());
        let signs: [f64; 8] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0];
        let mut out_sample = 0.0_f64;
        for i in 0..8 {
            let mixed = d_out[i] - mean2;
            self.delays[i][self.pos[i]] = flush_subnormal(mixed + inj * signs[i]);
            self.pos[i] = (self.pos[i] + 1) % self.delays[i].len();
            out_sample += d_out[i] * signs[i];
        }
        flush_subnormal(out_sample * (self.wet_gain / 8.0_f64.sqrt()))
    }

    /// Process one input sample and return genuinely decorrelated stereo `[left, right]`
    /// late-room diffuse contributions using mutually orthogonal Walsh-Hadamard read taps
    /// (`L · R == 0`), preserving passive Eyring decay energy across both channels.
    #[inline]
    pub fn tick_stereo(&mut self, x: f64) -> [f64; 2] {
        let safe_x = if x.is_finite() {
            flush_subnormal(x)
        } else {
            0.0
        };
        let delayed_in = self.predelay[self.predelay_pos];
        self.predelay[self.predelay_pos] = safe_x;
        self.predelay_pos = (self.predelay_pos + 1) % self.predelay.len();

        let mut d_out = [0.0_f64; 8];
        let mut sum = 0.0_f64;
        for (i, slot) in d_out.iter_mut().enumerate() {
            let raw = self.delays[i][self.pos[i]];
            let p = self.g_lp_coeff[i];
            let filt = flush_subnormal((1.0 - p) * raw + p * self.lp_state[i]);
            self.lp_state[i] = filt;
            let damped = filt * self.g_dc[i];
            *slot = damped;
            sum += damped;
        }

        let mean2 = 0.25 * sum;
        let inj = delayed_in * (1.0 / 8.0_f64.sqrt());
        let signs_l: [f64; 8] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0];
        let signs_r: [f64; 8] = [1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0];
        let mut out_l = 0.0_f64;
        let mut out_r = 0.0_f64;
        for i in 0..8 {
            let mixed = d_out[i] - mean2;
            self.delays[i][self.pos[i]] = flush_subnormal(mixed + inj * signs_l[i]);
            self.pos[i] = (self.pos[i] + 1) % self.delays[i].len();
            out_l += d_out[i] * signs_l[i];
            out_r += d_out[i] * signs_r[i];
        }
        let scale = self.wet_gain / 8.0_f64.sqrt();
        [
            flush_subnormal(out_l * scale),
            flush_subnormal(out_r * scale),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offaxis_6band_pressure_sorts_descending_and_unsorted_frequency_tables() {
        let descending = PublishedOffaxisTable {
            freqs_hz: vec![4000.0, 1000.0, 125.0],
            atten_90deg_db: vec![-12.0, -6.0, -1.0],
            atten_180deg_db: vec![-24.0, -18.0, -6.0],
        };
        let ascending = PublishedOffaxisTable {
            freqs_hz: vec![125.0, 1000.0, 4000.0],
            atten_90deg_db: vec![-1.0, -6.0, -12.0],
            atten_180deg_db: vec![-6.0, -18.0, -24.0],
        };
        let got_desc = offaxis_6band_pressure(&descending, 0.0, Pattern::Cardioid)
            .expect("descending offaxis table should interpolate");
        let got_asc = offaxis_6band_pressure(&ascending, 0.0, Pattern::Cardioid)
            .expect("ascending offaxis table should interpolate");
        for band_idx in 0..6 {
            assert!(
                (got_desc[band_idx] - got_asc[band_idx]).abs() < 1e-12,
                "band {band_idx} mismatch: desc={} asc={}",
                got_desc[band_idx],
                got_asc[band_idx]
            );
        }
        assert!(
            got_desc[0] > 0.85 && got_desc[5] < 0.30,
            "125 Hz band must retain -1 dB while 4 kHz band receives -12 dB: {got_desc:?}"
        );
    }
}
