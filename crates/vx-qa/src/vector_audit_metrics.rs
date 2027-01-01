// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Signal synthesis and spectral/perceptual measurement helpers for `crates/vx-qa/src/vector_audit.rs`.

use std::f64::consts::PI;

pub(super) fn synthesize_decayed_guitar_phrase(fs: f64, f0_hz: f64, duration_s: f64) -> Vec<f64> {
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
            let f_partial = mf * disp * f_inst;
            if f_partial >= 0.5 * fs {
                continue;
            }
            phases[m - 1] =
                (phases[m - 1] + 2.0 * PI * f_partial / fs + PI).rem_euclid(2.0 * PI) - PI;
            let comb = (0.30 + 0.70 * (PI * mf * 0.21).sin().abs()) / mf.powf(0.92);
            let alpha_m = 1.75 + 0.065 * (mf - 1.0).powf(1.38);
            let decay = (-alpha_m * t).exp();
            s += 0.36 * attack * w_rel * comb * decay * phases[m - 1].sin();
        }
        *slot = s;
    }
    out
}

pub(super) fn detect_mains_grid_hz(sig: &[f64], fs: f64) -> f64 {
    let p50 = single_freq_power(sig, 50.0, fs) + single_freq_power(sig, 150.0, fs);
    let p60 = single_freq_power(sig, 60.0, fs) + single_freq_power(sig, 180.0, fs);
    if p50 > p60 * 1.15 {
        50.0
    } else {
        60.0
    }
}

pub(super) fn heterodyne_amp_phase(sig: &[f64], freq_hz: f64, fs: f64) -> (f64, f64) {
    if sig.is_empty() || !freq_hz.is_finite() || !fs.is_finite() || fs <= 0.0 {
        return (0.0, 0.0);
    }
    let step = 2.0 * PI * freq_hz / fs;
    let (ss, cs) = step.sin_cos();
    let mut c = 1.0_f64;
    let mut s = 0.0_f64;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for &raw_v in sig {
        let v = if raw_v.is_finite() { raw_v } else { 0.0 };
        re += v * c;
        im -= v * s;
        let nc = c * cs - s * ss;
        let ns = s * cs + c * ss;
        c = nc;
        s = ns;
    }
    let scale = 2.0 / (sig.len() as f64);
    let amp = ((re * re + im * im).sqrt()) * scale;
    if !amp.is_finite() {
        return (0.0, 0.0);
    }
    (amp, (-im).atan2(re))
}

pub(super) fn band_energy_db(sig: &[f64], f_low: f64, f_high: f64, fs: f64) -> f64 {
    let n = sig.len().min(vx_core::dsp::scale_invariant_window_size(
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
    let denom_w = n as f64;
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

pub(super) fn single_freq_power(sig: &[f64], freq_hz: f64, fs: f64) -> f64 {
    let n = sig.len().min(vx_core::dsp::scale_invariant_window_size(
        16_384,
        fs.round() as u32,
    ));
    if n == 0 {
        return 0.0;
    }
    let step = 2.0 * PI * freq_hz / fs;
    let (ss, cs) = step.sin_cos();
    let denom_w = n as f64;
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

pub(super) fn narrowband_power_db(sig: &[f64], center_hz: f64, half_bw_hz: f64, fs: f64) -> f64 {
    let mut max_p = 1.0e-16_f64;
    for frac in [-1.0_f64, -0.5, 0.0, 0.5, 1.0] {
        let p = single_freq_power(sig, (center_hz + frac * half_bw_hz).max(1.0), fs);
        if p > max_p {
            max_p = p;
        }
    }
    10.0 * max_p.log10()
}

pub(super) fn compute_transfer_prominence_db(x_healed: &[f64], v_mid: &[f64], fs: f64) -> f64 {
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

pub(super) fn estimate_tail_pitch_std_cents(tail_sig: &[f64], f0_hz: f64, fs: f64) -> f64 {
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

pub(super) fn max_solo_tail_window_step_db(v_mid_tail: &[f64], fs: f64) -> f64 {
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

pub(super) fn compute_correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 || a[..n].iter().any(|v| !v.is_finite()) || b[..n].iter().any(|v| !v.is_finite()) {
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
    if den.is_finite() && num.is_finite() && den > 1.0e-12 {
        (num / den).clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

pub(super) fn max_second_diff(sig: &[f64]) -> f64 {
    let mut best = 0.0_f64;
    for w in sig.windows(3) {
        if !w[0].is_finite() || !w[1].is_finite() || !w[2].is_finite() {
            return f64::INFINITY;
        }
        let d2 = (w[2] - 2.0 * w[1] + w[0]).abs();
        if !d2.is_finite() {
            return f64::INFINITY;
        }
        if d2 > best {
            best = d2;
        }
    }
    best
}

pub(super) fn rms_db(sig: &[f64]) -> f64 {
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
