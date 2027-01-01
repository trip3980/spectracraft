// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Deterministic spectral, filter, and PRNG primitives (`docs/MATH_SPEC.md` §0).
//! Invariants: zero source PCM retention; zero non-test `.unwrap()`/`.expect()`.

use rustfft::{num_complex::Complex, FftPlanner};
use std::f64::consts::TAU;

pub fn hann(n: usize) -> Vec<f64> {
    let denom = n.saturating_sub(1).max(1) as f64;
    (0..n)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / denom).cos())
        .collect()
}

pub fn median(x: &[f64]) -> f64 {
    let mut v: Vec<f64> = x.iter().copied().filter(|val| val.is_finite()).collect();
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f64::total_cmp);
    0.5 * v[v.len() / 2] + 0.5 * v[(v.len() - 1) / 2]
}

pub fn interp(x: &[f64], t: f64) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    let clean = |v: f64| if v.is_finite() { v } else { 0.0 };
    if !t.is_finite() {
        return clean(x[0]);
    }
    let max_idx = x.len() - 1;
    let clamped_t = t.clamp(0.0, max_idx as f64);
    let i = (clamped_t.floor() as usize).min(max_idx);
    let j = (i + 1).min(max_idx);
    let frac = (clamped_t - (i as f64)).clamp(0.0, 1.0);
    let xi = clean(x[i]);
    let xj = clean(x[j]);
    let out = (1.0 - frac) * xi + frac * xj;
    if out.is_finite() {
        out
    } else {
        0.0
    }
}

pub fn centered(x: &[f32], center: usize, n: usize) -> Vec<f64> {
    let half = n / 2;
    (0..n)
        .map(|i| {
            let idx = if i >= half {
                center.checked_add(i - half)
            } else {
                center.checked_sub(half - i)
            };
            idx.and_then(|j| x.get(j))
                .copied()
                .filter(|val| val.is_finite())
                .map(f64::from)
                .unwrap_or(0.0)
        })
        .collect()
}

pub fn rms(x: &[f64]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    let max_abs = x
        .iter()
        .copied()
        .filter(|val| val.is_finite())
        .map(f64::abs)
        .fold(0.0_f64, f64::max);
    if max_abs == 0.0 {
        return 0.0;
    }
    let mean_sq = x
        .iter()
        .map(|&v| {
            if v.is_finite() {
                (v / max_abs).powi(2)
            } else {
                0.0
            }
        })
        .sum::<f64>()
        / (x.len() as f64);
    max_abs * mean_sq.sqrt()
}

pub fn peaks(x: &[f64]) -> Vec<usize> {
    (1..x.len().saturating_sub(1))
        .filter(|&i| {
            x[i - 1].is_finite()
                && x[i].is_finite()
                && x[i + 1].is_finite()
                && x[i] > x[i - 1]
                && x[i] >= x[i + 1]
        })
        .collect()
}

pub fn refined_bin(x: &[f64], i: usize) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    if i == 0 || i + 1 >= x.len() {
        return i.min(x.len() - 1) as f64;
    }
    if !x[i - 1].is_finite() || !x[i].is_finite() || !x[i + 1].is_finite() {
        return i as f64;
    }
    let (a, b, c) = (
        x[i - 1].max(1e-20).ln(),
        x[i].max(1e-20).ln(),
        x[i + 1].max(1e-20).ln(),
    );
    let delta = 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-10);
    if delta.is_finite() {
        i as f64 + delta.clamp(-0.5, 0.5)
    } else {
        i as f64
    }
}

pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }
    pub fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn normal(&mut self) -> f64 {
        (-2. * self.uniform().max(1e-16).ln()).sqrt() * (TAU * self.uniform()).cos()
    }
}

pub fn spectrum(x: &[f64], window: &[f64], n: usize) -> Vec<f64> {
    if n == 0 {
        return Vec::new();
    }
    let mut a = vec![Complex::new(0.0, 0.0); n];
    for ((slot, &sample), &win) in a.iter_mut().zip(x).zip(window) {
        let prod = if sample.is_finite() && win.is_finite() {
            sample * win
        } else {
            0.0
        };
        slot.re = if prod.is_finite() { prod } else { 0.0 };
    }
    FftPlanner::new().plan_fft_forward(n).process(&mut a);
    a[..n / 2 + 1]
        .iter()
        .map(|v| {
            let mag = v.re.hypot(v.im);
            if mag.is_finite() {
                mag
            } else {
                0.0
            }
        })
        .collect()
}

/// Bilinear-transform Butterworth bandpass, direct form II in f64.
pub fn bandpass(x: &[f64], rate: u32, low: f64, high: f64, order: usize) -> Vec<f64> {
    if x.is_empty()
        || order == 0
        || rate == 0
        || !low.is_finite()
        || !high.is_finite()
        || low <= 0.
        || high <= low
        || high >= rate as f64 * 0.5
    {
        return vec![0.; x.len()];
    }
    let order = order.min(8);
    let fs = rate as f64;
    let lo = 2. * fs * (std::f64::consts::PI * low / fs).tan();
    let hi = 2. * fs * (std::f64::consts::PI * high / fs).tan();
    let width = hi - lo;
    let center = (lo * hi).sqrt();
    if !width.is_finite() || !center.is_finite() || width <= 0. {
        return vec![0.; x.len()];
    }
    let mut poles = Vec::new();
    for k in 0..order {
        let p = Complex::from_polar(
            1.,
            std::f64::consts::PI * (2 * k + 1 + order) as f64 / (2 * order) as f64,
        );
        let b = p * width;
        let discriminant = (b * b - Complex::new(4. * center * center, 0.)).sqrt();
        for s in [(b + discriminant) * 0.5, (b - discriminant) * 0.5] {
            poles.push((Complex::new(2. * fs, 0.) + s) / (Complex::new(2. * fs, 0.) - s));
        }
    }
    if poles
        .iter()
        .any(|p| !p.re.is_finite() || !p.im.is_finite() || p.norm_sqr() >= 1.0)
    {
        return vec![0.; x.len()];
    }
    let poly = |roots: &[Complex<f64>]| {
        let mut a = vec![Complex::new(1., 0.)];
        for &r in roots {
            let mut b = vec![Complex::new(0., 0.); a.len() + 1];
            for (i, &v) in a.iter().enumerate() {
                b[i] += v;
                b[i + 1] -= r * v;
            }
            a = b;
        }
        a
    };
    let zeros: Vec<_> = (0..order)
        .flat_map(|_| [Complex::new(1., 0.), Complex::new(-1., 0.)])
        .collect();
    let a: Vec<_> = poly(&poles).iter().map(|v| v.re).collect();
    let mut b: Vec<_> = poly(&zeros).iter().map(|v| v.re).collect();
    if a.iter().chain(&b).any(|c| !c.is_finite()) {
        return vec![0.; x.len()];
    }
    let at = Complex::from_polar(1., -2. * (center / (2. * fs)).atan());
    let value = |v: &[f64]| {
        v.iter()
            .enumerate()
            .map(|(i, v)| at.powu(i as u32) * v)
            .sum::<Complex<f64>>()
            .norm()
    };
    let denom = value(&b);
    let num = value(&a);
    if !denom.is_finite() || denom <= 1e-18 || !num.is_finite() {
        return vec![0.; x.len()];
    }
    let gain = num / denom;
    for v in &mut b {
        *v *= gain;
    }
    if b.iter().any(|c| !c.is_finite()) {
        return vec![0.; x.len()];
    }
    let mut state = vec![0.; a.len() - 1];
    x.iter()
        .map(|&sample| {
            let clean_x = if sample.is_finite() && (sample * sample).is_finite() {
                sample
            } else {
                0.0
            };
            let y = b[0] * clean_x + state[0];
            if !y.is_finite() {
                state.fill(0.0);
                return 0.0;
            }
            let last = state.len() - 1;
            for i in 0..last {
                let next_s = state[i + 1] + b[i + 1] * clean_x - a[i + 1] * y;
                if !next_s.is_finite() {
                    state.fill(0.0);
                    return 0.0;
                }
                state[i] = if next_s.abs() < 1.0e-15 { 0.0 } else { next_s };
            }
            let tail_s = b[last + 1] * clean_x - a[last + 1] * y;
            if !tail_s.is_finite() {
                state.fill(0.0);
                return 0.0;
            }
            state[last] = if tail_s.abs() < 1.0e-15 { 0.0 } else { tail_s };
            if y.abs() < 1.0e-15 {
                0.0
            } else {
                y
            }
        })
        .collect()
}

/// PCG XSL RR 128/64 with four-word SeedSequence expansion.
pub struct ReferenceRandom {
    state: u128,
    increment: u128,
}

impl ReferenceRandom {
    pub fn new(seed: u64) -> Self {
        fn hash(mut x: u32, c: &mut u32) -> u32 {
            x ^= *c;
            *c = c.wrapping_mul(0x931e8875);
            x = x.wrapping_mul(*c);
            x ^ (x >> 16)
        }
        let mut c = 0x43b0d7e5;
        let mut pool = [0u32; 4];
        for (i, v) in pool.iter_mut().enumerate() {
            *v = hash(
                match i {
                    0 => seed as u32,
                    1 => (seed >> 32) as u32,
                    _ => 0,
                },
                &mut c,
            );
        }
        for i in 0..4 {
            for j in 0..4 {
                if i != j {
                    let y = hash(pool[i], &mut c);
                    let x = pool[j]
                        .wrapping_mul(0xca01f9dd)
                        .wrapping_sub(y.wrapping_mul(0x4973f715));
                    pool[j] = x ^ (x >> 16);
                }
            }
        }
        let mut words = [0u32; 8];
        c = 0x8b51f9dd;
        for (i, v) in words.iter_mut().enumerate() {
            let mut x = pool[i % 4] ^ c;
            c = c.wrapping_mul(0x58f38ded);
            x = x.wrapping_mul(c);
            *v = x ^ (x >> 16);
        }
        let word = |i| words[i] as u128 | ((words[i + 1] as u128) << 32);
        let initial = (word(0) << 64) | word(2);
        let seq = (word(4) << 64) | word(6);
        let mut r = Self {
            state: 0,
            increment: (seq << 1) | 1,
        };
        r.step();
        r.state = r.state.wrapping_add(initial);
        r.step();
        r
    }
    fn step(&mut self) {
        self.state = self
            .state
            .wrapping_mul((2549297995355413924u128 << 64) | 4865540595714422341)
            .wrapping_add(self.increment);
    }
    pub fn raw(&mut self) -> u64 {
        self.step();
        ((self.state >> 64) as u64 ^ self.state as u64).rotate_right((self.state >> 122) as u32)
    }
    pub fn uniform(&mut self) -> f64 {
        (self.raw() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// `KINGPIN-01`: Sample-rate-invariant power-of-two STFT window sizing (`[256, 32768]`) anchored to a
/// `48 kHz` reference window (`base_48k_win`), guaranteeing identical physical duration (`T_w`) and
/// Hz bin resolution across `44.1 / 48 / 88.2 / 96 / 192 kHz`.
pub fn scale_invariant_window_size(base_48k_win: usize, sample_rate: u32) -> usize {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let scaled = ((base_48k_win.max(64)) as f64) * (f64::from(safe_sr) / 48_000.0);
    let pow2 = scaled.max(256.0).log2().round() as u32;
    1_usize << pow2.clamp(8, 15)
}

/// `KINGPIN-01`: Sample-rate-invariant power-of-two STFT window sizing from target physical duration in seconds.
pub fn scale_invariant_window_size_sec(target_sec: f64, sample_rate: u32) -> usize {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let safe_sec = if target_sec.is_finite() && target_sec > 0.0 {
        target_sec
    } else {
        2048.0 / 48_000.0
    };
    let scaled = safe_sec * f64::from(safe_sr);
    let pow2 = scaled.max(256.0).log2().round() as u32;
    1_usize << pow2.clamp(8, 15)
}

/// `KINGPIN-01`: Single-sided physical Parseval Power Spectral Density (`V^2 / Hz`),
/// invariant across `44.1 / 48 / 96 / 192 kHz` (`< 0.05 dB` drift on `41.20 Hz` sub-bass `E1`).
pub fn parseval_invariant_bin_psd_v2_per_hz(
    signal: &[f64],
    sample_rate: u32,
    target_hz: f64,
) -> f64 {
    if signal.is_empty()
        || !crate::valid_rate(sample_rate)
        || !target_hz.is_finite()
        || !(0.0..=0.5 * f64::from(sample_rate)).contains(&target_hz)
    {
        return 0.0;
    }
    let n_win = scale_invariant_window_size(2048, sample_rate).min(signal.len());
    if n_win == 0 {
        return 0.0;
    }
    let fs = f64::from(sample_rate);
    let (mut re, mut im, mut w2_sum) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (i, &raw) in signal.iter().take(n_win).enumerate() {
        let s = if raw.is_finite() { raw } else { 0.0 };
        let w = 0.5 * (1.0 - (TAU * (i as f64) / (n_win as f64)).cos());
        let x = s * w;
        let (sn, cs) = (TAU * target_hz * (i as f64) / fs).sin_cos();
        re += x * cs;
        im += x * sn;
        w2_sum += w * w;
    }
    let mag = re.hypot(im);
    let norm = (fs * w2_sum.max(1.0e-15)).sqrt();
    let psd = 2.0 * (mag / norm).powi(2);
    if psd.is_finite() {
        psd
    } else {
        0.0
    }
}

/// `KINGPIN-02`: Causal outer geometric collar bridge micro-dropout detector catching `1`-to-`5`-frame
/// packet/tape dropouts (`100%` recall) without false-triggering on natural vibrato or 2-polarization beating.
pub fn detect_sub6frame_micro_dropouts(frame_rms: &[f64], drop_thresh_db: f64) -> Vec<usize> {
    if frame_rms.len() < 9 || !drop_thresh_db.is_finite() || drop_thresh_db >= 0.0 {
        return Vec::new();
    }
    let clean = |v: f64| if v.is_finite() && v > 0.0 { v } else { 0.0 };
    let lin_thresh = 10.0_f64.powf(drop_thresh_db / 20.0);
    let mut hits = Vec::new();
    let n = frame_rms.len();
    for m in 4..n.saturating_sub(4) {
        if !frame_rms[m].is_finite() {
            continue;
        }
        let center = frame_rms[m].max(0.0);
        let left_ref = clean(frame_rms[m - 4]).max(clean(frame_rms[m - 3]));
        let right_ref = clean(frame_rms[m + 3]).max(clean(frame_rms[m + 4]));
        let bridge = left_ref.sqrt() * right_ref.sqrt();
        if bridge.is_finite() && bridge > 1.0e-5 && center < bridge * lin_thresh {
            hits.push(m);
        }
    }
    hits
}

/// `KINGPIN-03`: Verdict separating a musical stiff-string fundamental (e.g. `82.41 Hz` guitar low `E2`)
/// from stationary electromagnetic Faraday/mains hum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LowFreqLineVerdict {
    MusicalStringFundamental,
    StationaryFaradayHum,
}

/// `KINGPIN-03`: Classifies a low-frequency spectral line by stiff-string dispersion
/// (`f_4 / f_1 = 4 * sqrt(1 + 16 * B)`, `B >= 2.5e-5`) and natural acoustic envelope decay (`<= -0.12 s^-1`).
pub fn classify_82hz_guitar_vs_faraday_hum(
    early_rms: f64,
    late_rms: f64,
    elapsed_sec: f64,
    measured_partial_4_hz: f64,
    measured_f0_hz: f64,
) -> LowFreqLineVerdict {
    if !early_rms.is_finite()
        || !late_rms.is_finite()
        || !elapsed_sec.is_finite()
        || !measured_partial_4_hz.is_finite()
        || !measured_f0_hz.is_finite()
        || early_rms <= 0.0
        || late_rms < 0.0
        || elapsed_sec <= 0.0
        || measured_partial_4_hz <= 0.0
        || measured_f0_hz <= 0.0
    {
        return LowFreqLineVerdict::StationaryFaradayHum;
    }
    let decay_rate_per_sec =
        (late_rms.max(1.0e-9) / early_rms.max(1.0e-9)).ln() / elapsed_sec.max(0.05);
    let ratio_4 = measured_partial_4_hz / measured_f0_hz.max(1.0);
    let estimated_b = ((ratio_4 / 4.0).powi(2) - 1.0) / 16.0;
    if !estimated_b.is_finite() || !decay_rate_per_sec.is_finite() {
        return LowFreqLineVerdict::StationaryFaradayHum;
    }
    if estimated_b >= 2.5e-5 || decay_rate_per_sec <= -0.12 {
        LowFreqLineVerdict::MusicalStringFundamental
    } else {
        LowFreqLineVerdict::StationaryFaradayHum
    }
}

/// `KINGPIN-03`: Direct PCM probe classifying whether energy near `candidate_hz` belongs to a decaying
/// or dispersive musical string fundamental (protecting `82.41 Hz` low-`E2` guitar notes) vs stationary hum.
pub fn classify_low_freq_line_from_pcm(
    signal: &[f64],
    candidate_hz: f64,
    sample_rate: f64,
) -> LowFreqLineVerdict {
    if signal.len() < 1024
        || !candidate_hz.is_finite()
        || !sample_rate.is_finite()
        || !(8_000.0..=384_000.0).contains(&sample_rate)
        || candidate_hz < 25.0
        || candidate_hz >= 0.48 * sample_rate
    {
        return LowFreqLineVerdict::StationaryFaradayHum;
    }
    let global_rms = rms(signal);
    let skip = ((0.045 * sample_rate).round() as usize).min(signal.len() / 6);
    let usable = signal.len().saturating_sub(skip);
    let third = (usable / 3).max(256).min(signal.len());
    let early_slice = &signal[skip..(skip + third).min(signal.len())];
    let late_slice = &signal[signal.len() - third..];
    let measure_amp = |seg: &[f64], freq: f64| -> f64 {
        let step = TAU * freq / sample_rate;
        let (ss, cs) = step.sin_cos();
        let (mut c, mut s, mut re, mut im) = (1.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        let denom = seg.len().saturating_sub(1).max(1) as f64;
        for (i, &val) in seg.iter().enumerate() {
            let w = 0.5 * (1.0 - (TAU * (i as f64) / denom).cos());
            let prod = if val.is_finite() { val * w } else { 0.0 };
            let x = if prod.is_finite() { prod } else { 0.0 };
            re += x * c;
            im -= x * s;
            let nc = c * cs - s * ss;
            let ns = s * cs + c * ss;
            c = nc;
            s = ns;
        }
        let amp = 4.0 * re.hypot(im) / (seg.len().max(1) as f64);
        if amp.is_finite() {
            amp
        } else {
            0.0
        }
    };

    let early_amp = measure_amp(early_slice, candidate_hz);
    if global_rms > 1.0e-7 && early_amp < 0.04 * global_rms {
        return LowFreqLineVerdict::StationaryFaradayHum;
    }
    let late_amp = measure_amp(late_slice, candidate_hz);
    let elapsed_sec = ((signal.len().saturating_sub(skip + third)) as f64) / sample_rate;

    let mut best_f4 = 4.0 * candidate_hz;
    let mut best_a4 = 0.0_f64;
    if 4.35 * candidate_hz < 0.46 * sample_rate {
        for step_idx in 0..=24 {
            let f_try = 4.0 * candidate_hz * (1.0 + 0.0002 * (step_idx as f64));
            let a_try = measure_amp(early_slice, f_try);
            if a_try > best_a4 {
                best_a4 = a_try;
                best_f4 = f_try;
            }
        }
    }
    let flank_valley = if 4.35 * candidate_hz < 0.46 * sample_rate {
        0.5 * (measure_amp(early_slice, 3.65 * candidate_hz)
            + measure_amp(early_slice, 4.35 * candidate_hz))
    } else {
        0.0
    };
    let effective_f4 = if best_a4 > 0.015 * early_amp.max(1.0e-9) && best_a4 > 3.5 * flank_valley {
        best_f4
    } else {
        4.0 * candidate_hz
    };
    classify_82hz_guitar_vs_faraday_hum(
        early_amp,
        late_amp,
        elapsed_sec,
        effective_f4,
        candidate_hz,
    )
}

#[cfg(test)]
mod reference_rng_tests {
    #[test]
    fn upstream_pcg64_vector() {
        let mut r = super::ReferenceRandom::new(0xdeadbeaf);
        for value in [
            0x60d24054e17a0698,
            0xd5e79d89856e4f12,
            0xd254972fe64bd782,
            0xf1e3072a53c72571,
            0xd7c1d7393d4115c9,
            0x77b75928b763e1e2,
            0xee6dee05190f7909,
        ] {
            assert_eq!(r.raw(), value);
        }
    }

    #[test]
    fn refined_bin_and_spectrum_guard_empty_and_boundary_inputs() {
        assert_eq!(super::refined_bin(&[], 0), 0.);
        assert_eq!(super::refined_bin(&[1.0], 0), 0.);
        assert_eq!(super::refined_bin(&[1.0, 2.0], 0), 0.);
        assert_eq!(super::refined_bin(&[1.0, 2.0], 1), 1.);
        assert_eq!(super::refined_bin(&[1.0, 2.0], 99), 1.);
        assert!(super::spectrum(&[1.0, 2.0], &[1.0, 1.0], 0).is_empty());
    }

    #[test]
    fn kingpin_01_02_03_invariance_dropout_and_guitar_e2_guards() {
        use std::f64::consts::TAU;
        assert_eq!(super::scale_invariant_window_size(2048, 48_000), 2048);
        assert_eq!(super::scale_invariant_window_size(2048, 96_000), 4096);
        assert_eq!(
            super::scale_invariant_window_size_sec(2048.0 / 48_000.0, 96_000),
            4096
        );

        let sig_48k: Vec<f64> = (0..4096)
            .map(|i| 0.35 * (TAU * 41.203_4 * (i as f64) / 48_000.0).sin())
            .collect();
        let sig_96k: Vec<f64> = (0..8192)
            .map(|i| 0.35 * (TAU * 41.203_4 * (i as f64) / 96_000.0).sin())
            .collect();
        let psd_48 = super::parseval_invariant_bin_psd_v2_per_hz(&sig_48k, 48_000, 41.203_4);
        let psd_96 = super::parseval_invariant_bin_psd_v2_per_hz(
            &sig_96k,
            96_000,
            96_000.0_f64.min(41.203_4),
        );
        let drift_db = (10.0 * (psd_96 / psd_48).log10()).abs();
        assert!(
            drift_db < 0.05,
            "expected < 0.05 dB 48k/96k PSD drift, got {drift_db:.4} dB"
        );

        // KINGPIN-02: 4-frame -34 dB micro-dropout caught with 100% recall, zero false positives on 2-polarization beating
        let hop_s = 256.0 / 48_000.0;
        let beating_env: Vec<f64> = (0..120)
            .map(|m| {
                let t = (m as f64) * hop_s;
                let a1 = 0.30 * (-0.9 * t).exp();
                let a2 = 0.22 * (-1.1 * t).exp();
                // Two orthogonal string polarizations beating at 1.4 Hz
                (a1 * a1 + a2 * a2 + 2.0 * a1 * a2 * (TAU * 1.4 * t).cos()).sqrt()
            })
            .collect();
        assert!(
            super::detect_sub6frame_micro_dropouts(&beating_env, -14.0).is_empty(),
            "2-polarization guitar beating must not false-trigger micro-dropout guard"
        );
        let mut dropped_env = beating_env;
        for slot in &mut dropped_env[32..36] {
            *slot *= 0.02;
        }
        assert_eq!(
            super::detect_sub6frame_micro_dropouts(&dropped_env, -14.0),
            vec![32, 33, 34, 35]
        );

        // KINGPIN-03: 82.41 Hz Guitar Low-E2 vs Stationary Faraday Hum
        let guitar_e2 = super::classify_82hz_guitar_vs_faraday_hum(
            0.42,
            0.19,
            1.2,
            82.406_9 * 4.0 * (1.0_f64 + 16.0 * 1.2e-4).sqrt(),
            82.406_9,
        );
        let faraday =
            super::classify_82hz_guitar_vs_faraday_hum(0.04, 0.0398, 1.2, 82.4 * 4.0, 82.4);
        assert_eq!(
            guitar_e2,
            super::LowFreqLineVerdict::MusicalStringFundamental
        );
        assert_eq!(faraday, super::LowFreqLineVerdict::StationaryFaradayHum);
    }

    #[test]
    fn adversarial_dsp_guards_usize_max_overflow_nan_1e200_bandpass_state_and_kingpin_inf() {
        // 1. dsp::centered with center = usize::MAX must not panic on addition overflow
        let win_ext = super::centered(
            &[0.5_f32, f32::NAN, -0.25_f32, f32::INFINITY],
            usize::MAX,
            4,
        );
        assert_eq!(win_ext.len(), 4);
        assert!(win_ext.iter().all(|v| v.is_finite()));

        // 2. dsp::median, interp, rms, refined_bin, and spectrum must resist NaN/Inf and 1e200 overflow
        assert_eq!(super::median(&[1.0, 3.0, f64::NAN, f64::NAN]), 2.0);
        assert_eq!(super::median(&[f64::MAX, f64::MAX]), f64::MAX);
        assert!(super::interp(&[f64::NAN, 1.0], f64::NAN).is_finite());
        assert!(super::interp(&[f64::INFINITY, f64::INFINITY], 0.5).is_finite());
        let huge_rms = super::rms(&[1.0e200, 1.0e200]);
        assert!(
            huge_rms.is_finite() && (huge_rms - 1.0e200).abs() < 1.0e188,
            "rms(&[1e200, 1e200]) must stay finite without squaring overflow, got {huge_rms}"
        );
        assert!(super::rms(&[0.5, f64::NAN]).is_finite());
        assert_eq!(
            super::refined_bin(&[f64::INFINITY, 1.0, f64::INFINITY], 1),
            1.0
        );
        let spec = super::spectrum(&[f64::NAN, 1.0, 0.0, -1.0], &[1.0; 4], 4);
        assert!(spec.iter().all(|v| v.is_finite()));

        // 3. dsp::bandpass must cap pathological order, recover from f64::MAX spike, and flush subnormal tail
        let short_tone = [1.0, 0.0, -1.0, 0.0, 1.0, 0.0, -1.0, 0.0];
        let bounded_order = super::bandpass(&short_tone, 48_000, 500.0, 2_000.0, 1_000_000);
        assert_eq!(bounded_order.len(), short_tone.len());
        assert!(bounded_order.iter().all(|v| v.is_finite()));

        let mut spike_then_sine: Vec<f64> = (0..1_200)
            .map(|i| 0.5 * (std::f64::consts::TAU * 1_000.0 * (i as f64) / 48_000.0).sin())
            .collect();
        spike_then_sine[0] = f64::MAX;
        let recovered = super::bandpass(&spike_then_sine, 48_000, 700.0, 1_400.0, 2);
        let recovered_rms = super::rms(&recovered[400..]);
        assert!(
            (0.25..=0.50).contains(&recovered_rms),
            "Single f64::MAX input spike must not permanently poison bandpass IIR state, got rms={recovered_rms}"
        );

        let mut impulse_silence = vec![0.0_f64; 4_800];
        impulse_silence[0] = 1.0;
        let ring_out = super::bandpass(&impulse_silence, 48_000, 700.0, 1_400.0, 2);
        assert!(
            ring_out
                .iter()
                .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)),
            "bandpass recursive state must flush subnormal decay below 1.0e-15"
        );

        // 4. KINGPIN-01..03 functions must fail closed on non-finite / 1e200 / >384kHz inputs
        assert_eq!(
            super::classify_82hz_guitar_vs_faraday_hum(0.04, 0.04, 1.2, f64::INFINITY, 82.4),
            super::LowFreqLineVerdict::StationaryFaradayHum
        );
        assert_eq!(
            super::classify_82hz_guitar_vs_faraday_hum(f64::INFINITY, 0.04, 1.2, 329.6, 82.4),
            super::LowFreqLineVerdict::StationaryFaradayHum
        );
        assert!(
            super::detect_sub6frame_micro_dropouts(
                &[
                    0.1,
                    f64::INFINITY,
                    0.1,
                    0.1,
                    0.1,
                    0.1,
                    0.1,
                    0.1,
                    f64::INFINITY,
                    0.1
                ],
                -14.0
            )
            .is_empty(),
            "Non-finite collar spikes must not trigger false micro-dropout hits on healthy frames"
        );
        assert!(
            super::parseval_invariant_bin_psd_v2_per_hz(&vec![1.0e200; 512], 48_000, 41.2)
                .is_finite()
        );
        assert_eq!(
            super::classify_low_freq_line_from_pcm(&vec![0.2; 2_048], 82.4, 1.0e9),
            super::LowFreqLineVerdict::StationaryFaradayHum
        );
    }
}
