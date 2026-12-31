// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Curve fitting, psychoacoustic metrics, and subnormal-safe valley filter spoke.
use super::*;

pub fn bilateral_denoise_1d(
    values: &[f64],
    sigma_val: f64,
    radius: usize,
    passes: usize,
) -> Vec<f64> {
    if values.len() < 3 || !sigma_val.is_finite() || sigma_val <= 0.0 {
        return values
            .iter()
            .map(|&v| if v.is_finite() { v } else { 0.0 })
            .collect();
    }
    let mut cur: Vec<f64> = values
        .iter()
        .map(|&v| if v.is_finite() { v } else { 0.0 })
        .collect();
    let mut nxt = vec![0.0_f64; values.len()];
    let inv_sig = 1.0 / sigma_val;
    for _ in 0..passes {
        for i in 0..cur.len() {
            let center = cur[i];
            let lo = i.saturating_sub(radius);
            let hi = i.saturating_add(radius).min(cur.len() - 1);
            let mut w_sum = 0.0_f64;
            let mut v_sum = 0.0_f64;
            for (j, &vj) in cur.iter().enumerate().take(hi + 1).skip(lo) {
                if !vj.is_finite() {
                    continue;
                }
                let dt_idx = (i.abs_diff(j)) as f64;
                let w_space = 1.0 / (1.0 + 0.35 * dt_idx * dt_idx);
                let dv = (vj - center).abs() * inv_sig;
                let w_edge = if dv.is_finite() {
                    1.0 / (1.0 + dv * dv)
                } else {
                    0.0
                };
                let w = w_space * w_edge;
                let term = w * vj;
                if w.is_finite() && term.is_finite() {
                    w_sum += w;
                    v_sum += term;
                }
            }
            let out_v = if w_sum > 1.0e-15 {
                v_sum / w_sum
            } else {
                center
            };
            nxt[i] = if out_v.is_finite() { out_v } else { center };
        }
        cur.copy_from_slice(&nxt);
    }
    cur
}

/// Builds an overshoot-free M. Steffen (`Astron. Astrophys. 239:443-450, 1990`) monotone cubic
/// Hermite / Bezier curve across `selected` anchor indices (`Law 31`).
pub fn build_steffen_scvec_curve(
    ticks: &[u64],
    vals: &[f64],
    selected: &[(usize, AnchorKind)],
) -> ScvecCurve {
    let clamp_slope_f32 = |s: f64| -> f32 {
        if s.is_finite() {
            s.clamp(-1.0e18, 1.0e18) as f32
        } else {
            0.0
        }
    };
    let mut anchors: Vec<ScvecAnchor> = selected
        .iter()
        .filter_map(|&(idx, kind)| {
            let &tick = ticks.get(idx)?;
            let &v = vals.get(idx)?;
            let safe_v = if v.is_finite() {
                v.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32
            } else {
                0.0
            };
            Some(ScvecAnchor {
                tick,
                val: safe_v,
                slope_in: 0.0,
                slope_out: 0.0,
                kind,
            })
        })
        .collect();
    anchors.sort_by_key(|a| a.tick);
    anchors.dedup_by_key(|a| a.tick);
    let n = anchors.len();
    if n >= 2 {
        for i in 0..n {
            if i == 0 {
                let dt = ((anchors[1].tick.saturating_sub(anchors[0].tick)).max(1) as f64)
                    / (MASTER_TICKS_PER_SEC as f64);
                let sec =
                    clamp_slope_f32((f64::from(anchors[1].val) - f64::from(anchors[0].val)) / dt);
                anchors[0].slope_in = sec;
                anchors[0].slope_out = sec;
            } else if i == n - 1 {
                let dt = ((anchors[n - 1].tick.saturating_sub(anchors[n - 2].tick)).max(1) as f64)
                    / (MASTER_TICKS_PER_SEC as f64);
                let sec = clamp_slope_f32(
                    (f64::from(anchors[n - 1].val) - f64::from(anchors[n - 2].val)) / dt,
                );
                anchors[n - 1].slope_in = sec;
                anchors[n - 1].slope_out = sec;
            } else {
                let h0 = ((anchors[i].tick.saturating_sub(anchors[i - 1].tick)).max(1) as f64)
                    / (MASTER_TICKS_PER_SEC as f64);
                let h1 = ((anchors[i + 1].tick.saturating_sub(anchors[i].tick)).max(1) as f64)
                    / (MASTER_TICKS_PER_SEC as f64);
                let s0 = (f64::from(anchors[i].val) - f64::from(anchors[i - 1].val)) / h0;
                let s1 = (f64::from(anchors[i + 1].val) - f64::from(anchors[i].val)) / h1;
                if anchors[i].kind == AnchorKind::Corner {
                    anchors[i].slope_in = clamp_slope_f32(s0);
                    anchors[i].slope_out = clamp_slope_f32(s1);
                } else if !s0.is_finite() || !s1.is_finite() || s0 * s1 <= 0.0 {
                    anchors[i].slope_in = 0.0;
                    anchors[i].slope_out = 0.0;
                } else {
                    let p = (s0 * h1 + s1 * h0) / (h0 + h1);
                    let bound = 2.0 * s0.abs().min(s1.abs());
                    let m = clamp_slope_f32(p.signum() * p.abs().min(bound));
                    anchors[i].slope_in = m;
                    anchors[i].slope_out = m;
                }
            }
        }
    }
    ScvecCurve { anchors }
}

/// Simultaneous-masking greedy worst-violation adaptive curve fitter (`Law 31`).
pub fn fit_adaptive_scvec_curve(
    ticks: &[u64],
    raw_vals: &[f64],
    per_hop_tol: &[Option<f64>],
    sigma_denoise: f64,
    corner_jump_thresh: f64,
    max_anchors_cap: usize,
) -> ScvecCurve {
    let n = ticks.len().min(raw_vals.len()).min(per_hop_tol.len());
    if n == 0 {
        return ScvecCurve {
            anchors: Vec::new(),
        };
    }
    if n == 1 {
        return build_steffen_scvec_curve(ticks, raw_vals, &[(0, AnchorKind::Corner)]);
    }
    let cap = max_anchors_cap.max(2);
    let clean = bilateral_denoise_1d(&raw_vals[..n], sigma_denoise, 3, 6);
    let mut pts: Vec<(usize, AnchorKind)> =
        vec![(0, AnchorKind::Corner), (n - 1, AnchorKind::Corner)];

    let mut interior_corners: Vec<(usize, f64)> = Vec::new();
    for i in 1..(n - 1) {
        let d_left = (clean[i] - clean[i - 1]).abs();
        let d_right = (clean[i + 1] - clean[i]).abs();
        let turn = ((clean[i + 1] - clean[i]) - (clean[i] - clean[i - 1])).abs();
        let gate_edge = per_hop_tol[i].is_some() != per_hop_tol[i - 1].is_some();
        if (d_left.max(d_right) >= corner_jump_thresh && turn >= 0.75 * corner_jump_thresh)
            || gate_edge
        {
            let score = if gate_edge {
                f64::MAX
            } else {
                d_left.max(d_right) + turn
            };
            interior_corners.push((i, score));
        }
    }
    let interior_budget = cap.saturating_sub(2);
    if interior_corners.len() > interior_budget {
        interior_corners.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        interior_corners.truncate(interior_budget);
    }
    for (idx, _) in interior_corners {
        pts.push((idx, AnchorKind::Corner));
    }
    pts.sort_by_key(|p| p.0);
    pts.dedup_by_key(|p| p.0);

    loop {
        let curve = build_steffen_scvec_curve(ticks, &clean, &pts);
        if pts.len() >= cap {
            return curve;
        }
        let mut added: Vec<(usize, f64)> = Vec::new();
        for w in pts.windows(2) {
            let i0 = w[0].0;
            let i1 = w[1].0;
            if i1 <= i0 + 1 {
                continue;
            }
            let mut worst_ratio = 0.0_f64;
            let mut worst_idx = i0;
            for idx in (i0 + 1)..i1 {
                let Some(tol) = per_hop_tol[idx] else {
                    continue;
                };
                let pred = curve.eval_at_tick(ticks[idx]);
                let ratio = (clean[idx] - pred).abs() / tol.max(1.0e-6);
                if ratio > worst_ratio {
                    worst_ratio = ratio;
                    worst_idx = idx;
                }
            }
            if worst_ratio > 1.0 && worst_idx > i0 && worst_idx < i1 {
                added.push((worst_idx, worst_ratio));
            }
        }
        if added.is_empty() {
            return curve;
        }
        let room = cap.saturating_sub(pts.len());
        if added.len() > room {
            added.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            added.truncate(room);
        }
        for (idx, _) in added {
            pts.push((idx, AnchorKind::Smooth));
        }
        pts.sort_by_key(|p| p.0);
        pts.dedup_by_key(|p| p.0);
    }
}

#[inline]
pub fn hz_to_cents(hz: f64) -> f64 {
    if !hz.is_finite() {
        return if hz.is_infinite() && hz.is_sign_positive() {
            16_000.0
        } else {
            0.0
        };
    }
    (6900.0 + 1200.0 * (hz.max(10.0) / 440.0).log2()).min(16_000.0)
}

#[inline]
pub fn cents_to_hz(cents: f64) -> f64 {
    if !cents.is_finite() {
        return 440.0;
    }
    440.0 * 2.0_f64.powf((cents.clamp(0.0, 16_000.0) - 6900.0) / 1200.0)
}

#[inline]
pub fn db_to_amp(db: f64) -> f64 {
    if !db.is_finite() || db <= -116.0 {
        0.0
    } else {
        10.0_f64.powf(db.min(24.0) / 20.0)
    }
}

#[inline]
pub fn amp_to_db(amp: f64) -> f64 {
    if !amp.is_finite() || amp <= 1.0e-6 {
        -120.0
    } else {
        20.0 * amp.log10()
    }
}

pub fn median_in_place(vals: &mut [f64]) -> f64 {
    if vals.is_empty() {
        return -120.0;
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    let mid = vals.len() / 2;
    if vals.len() % 2 == 1 {
        vals[mid]
    } else {
        0.5 * (vals[mid - 1] + vals[mid])
    }
}

/// `KINGPIN-01`: Sample-rate-invariant power-of-two STFT window sizing (`[256, 32768]`).
pub fn scale_invariant_window_size(base_48k_win: usize, sample_rate: u32) -> usize {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let scaled = ((base_48k_win.max(64)) as f64) * (f64::from(safe_sr) / 48_000.0);
    let pow2 = scaled.max(256.0).log2().round() as u32;
    1_usize << pow2.clamp(8, 15)
}

/// `KINGPIN-01`: Single-sided physical Parseval Power Spectral Density (`V^2 / Hz`),
/// invariant across `44.1 / 48 / 96 / 192 kHz`.
pub fn parseval_invariant_bin_psd_v2_per_hz(
    signal: &[f64],
    sample_rate: u32,
    target_hz: f64,
) -> f64 {
    if signal.is_empty() || sample_rate == 0 || !target_hz.is_finite() || target_hz < 0.0 {
        return 0.0;
    }
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let n_win = scale_invariant_window_size(2048, safe_sr).min(signal.len());
    if n_win == 0 {
        return 0.0;
    }
    let fs = f64::from(safe_sr);
    let (mut re, mut im, mut w2_sum) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (i, &raw) in signal.iter().take(n_win).enumerate() {
        let s = if raw.is_finite() {
            raw.clamp(-1.0e6, 1.0e6)
        } else {
            0.0
        };
        let w = 0.5 * (1.0 - (TAU * (i as f64) / (n_win as f64)).cos());
        let x = s * w;
        let (sn, cs) = (TAU * target_hz * (i as f64) / fs).sin_cos();
        re += x * cs;
        im += x * sn;
        w2_sum += w * w;
    }
    let psd = 2.0 * (re * re + im * im) / (fs * w2_sum.max(1.0e-15));
    if psd.is_finite() {
        psd
    } else {
        0.0
    }
}

/// Measures 5 inter-harmonic valley median PSD floors (`dB(V^2/Hz)`, `KINGPIN-01`) on a
/// sample-rate-invariant Blackman window (`16,384` @ `48 kHz`, `32,768` @ `96 kHz`)
/// centered in the primary sustained interior (`Law 34` Ocean-Surf HNR Detector).
pub fn measure_valley_median_psds_db(
    sig: &[f64],
    sample_rate: u32,
    center_sample: Option<usize>,
) -> [f64; 5] {
    let fs = f64::from(sample_rate.clamp(8_000, 384_000));
    let target_m = scale_invariant_window_size(16_384, sample_rate);
    let max_pow2 = if sig.is_empty() {
        0
    } else if sig.len().is_power_of_two() {
        sig.len()
    } else {
        sig.len().checked_next_power_of_two().unwrap_or(0) >> 1
    };
    let m = target_m.min(max_pow2);
    if m < 512 || sig.len() < m {
        return [-120.0; 5];
    }
    let default_start = ((1.10 * fs) as usize).min(sig.len() - m);
    let i0 = center_sample
        .map(|c| c.saturating_sub(m / 2).min(sig.len() - m))
        .unwrap_or(default_start);

    let mut p_sum = 0.0_f64;
    let mut buf = vec![Complex64::default(); m];
    for (i, slot) in buf.iter_mut().enumerate() {
        let ph = TAU * (i as f64) / (m as f64);
        let w = 0.42 - 0.50 * ph.cos() + 0.08 * (2.0 * ph).cos();
        p_sum += w * w;
        let x = if sig[i0 + i].is_finite() {
            sig[i0 + i].clamp(-1.0e6, 1.0e6)
        } else {
            0.0
        };
        *slot = Complex64::new(x * w, 0.0);
    }
    let _ = fft_radix2_inplace(&mut buf, false);
    let bin_hz = fs / (m as f64);
    let mut out = [-120.0_f64; 5];
    for (z_idx, &(flo, fhi)) in VALLEY_AUDIT_ZONES_HZ.iter().enumerate() {
        if flo >= 0.45 * fs {
            continue;
        }
        let k0 = ((flo / bin_hz).ceil() as usize).max(1);
        let k1 = ((fhi.min(0.47 * fs) / bin_hz).floor() as usize).min(m / 2 - 1);
        if k1 < k0 {
            continue;
        }
        let mut bins_db = Vec::with_capacity(k1 - k0 + 1);
        for c in buf.iter().take(k1 + 1).skip(k0) {
            let psd = (2.0 * c.norm_sq()) / (fs * p_sum.max(1.0e-15));
            bins_db.push(10.0 * psd.max(1.0e-24).log10());
        }
        out[z_idx] = median_in_place(&mut bins_db);
    }
    out
}

/// Measures `> 4 kHz` energy share during the final release fade window (`Law 34` Release Squeal Detector).
pub fn measure_release_tail_hf_ratio(
    sig: &[f64],
    sample_rate: u32,
    release_start_sample: usize,
) -> f64 {
    let fs = f64::from(sample_rate.clamp(8_000, 384_000));
    let m = scale_invariant_window_size(4096, sample_rate);
    if sig.len() < m || 4200.0 >= 0.48 * fs {
        return 0.0;
    }
    let i0 = release_start_sample.min(sig.len() - m);
    let mut buf = vec![Complex64::default(); m];
    for (i, slot) in buf.iter_mut().enumerate() {
        let w = 0.5 * (1.0 - (TAU * (i as f64) / (m as f64)).cos());
        let x = if sig[i0 + i].is_finite() {
            sig[i0 + i].clamp(-1.0e6, 1.0e6)
        } else {
            0.0
        };
        *slot = Complex64::new(x * w, 0.0);
    }
    let _ = fft_radix2_inplace(&mut buf, false);
    let bin_hz = fs / (m as f64);
    let mut tot = 0.0_f64;
    let mut hf = 0.0_f64;
    for (k, c) in buf.iter().enumerate().take(m / 2).skip(1) {
        let f = (k as f64) * bin_hz;
        let e = c.norm_sq();
        tot += e;
        if f > 4000.0 {
            hf += e;
        }
    }
    if tot.is_finite() && hf.is_finite() && tot > 1.0e-18 {
        (hf / tot).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Measures `3–9 Hz` vibrato amplitude modulation depth (in dB RMS) on the third partial band.
pub fn measure_h3_vibrato_mod_db(
    sig: &[f64],
    sample_rate: u32,
    nominal_f0_hz: f64,
    span_samples: (usize, usize),
) -> f64 {
    if !nominal_f0_hz.is_finite() || nominal_f0_hz <= 0.0 {
        return 0.0;
    }
    let fs = f64::from(sample_rate.clamp(8_000, 384_000));
    let h3_hz = 3.0 * nominal_f0_hz.max(40.0);
    if h3_hz >= 0.46 * fs || span_samples.1 <= span_samples.0 {
        return 0.0;
    }
    let s0 = span_samples.0.min(sig.len());
    let s1 = span_samples.1.min(sig.len());
    let win = ((0.0213 * fs).round() as usize)
        .next_power_of_two()
        .clamp(256, 8192);
    let hop = (win / 8).max(32);
    if s1.saturating_sub(s0) < win + 8 * hop {
        return 0.0;
    }
    let bin_hz = fs / (win as f64);
    let k_lo = (((0.94 * h3_hz) / bin_hz).floor() as usize).max(1);
    let k_hi = (((1.06 * h3_hz) / bin_hz).ceil() as usize).min(win / 2 - 1);
    if k_hi < k_lo {
        return 0.0;
    }

    let mut h3_trace = Vec::new();
    let mut buf = vec![Complex64::default(); win];
    let mut pos = s0;
    while pos + win <= s1 {
        for i in 0..win {
            let w = 0.5 * (1.0 - (TAU * (i as f64) / (win as f64)).cos());
            let x = if sig[pos + i].is_finite() {
                sig[pos + i].clamp(-1.0e6, 1.0e6)
            } else {
                0.0
            };
            buf[i] = Complex64::new(x * w, 0.0);
        }
        let _ = fft_radix2_inplace(&mut buf, false);
        let mut pk = 0.0_f64;
        for c in buf.iter().take(k_hi + 1).skip(k_lo) {
            pk = pk.max(c.norm());
        }
        h3_trace.push(20.0 * pk.clamp(1.0e-12, 1.0e12).log10());
        pos += hop;
    }
    if h3_trace.len() < 8 {
        return 0.0;
    }
    let mean = h3_trace.iter().sum::<f64>() / (h3_trace.len() as f64);
    if !mean.is_finite() {
        return 0.0;
    }
    let m = h3_trace.len().next_power_of_two();
    let mut m_buf = vec![Complex64::default(); m];
    for (i, &v) in h3_trace.iter().enumerate() {
        m_buf[i] = Complex64::new(v - mean, 0.0);
    }
    let _ = fft_radix2_inplace(&mut m_buf, false);
    let mod_fs = fs / (hop as f64);
    let mod_bin = mod_fs / (m as f64);
    for (k, slot) in m_buf.iter_mut().enumerate() {
        let f = if k <= m / 2 {
            (k as f64) * mod_bin
        } else {
            ((m - k) as f64) * mod_bin
        };
        if !(3.0..=9.0).contains(&f) {
            *slot = Complex64::default();
        }
    }
    let _ = fft_radix2_inplace(&mut m_buf, true);
    let sq: f64 = m_buf.iter().take(h3_trace.len()).map(|c| c.re * c.re).sum();
    if sq.is_finite() && sq >= 0.0 {
        (sq / (h3_trace.len() as f64)).sqrt()
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct SubnormalSafeBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    pub(super) z1: f64,
    pub(super) z2: f64,
}

impl SubnormalSafeBiquad {
    #[inline]
    fn safe_fs(fs: f64) -> f64 {
        if fs.is_finite() {
            fs.clamp(8_000.0, 384_000.0)
        } else {
            44_100.0
        }
    }

    pub(super) fn bandpass_q(fs: f64, fc_hz: f64, q: f64) -> Self {
        let sfs = Self::safe_fs(fs);
        let fc =
            (if fc_hz.is_finite() { fc_hz } else { 440.0 }).clamp(30.0, (0.46 * sfs).max(31.0));
        let q_safe = (if q.is_finite() { q } else { 1.0 }).clamp(0.4, 60.0);
        let w0 = TAU * fc / sfs;
        let alpha = w0.sin() / (2.0 * q_safe);
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: (-2.0 * w0.cos()) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn lowpass_butter2(fs: f64, fc_hz: f64) -> Self {
        let sfs = Self::safe_fs(fs);
        let fc =
            (if fc_hz.is_finite() { fc_hz } else { 440.0 }).clamp(30.0, (0.46 * sfs).max(31.0));
        let w0 = TAU * fc / sfs;
        let alpha = w0.sin() / 2.0_f64.sqrt();
        let cosw = w0.cos();
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cosw) * 0.5) / a0,
            b1: (1.0 - cosw) / a0,
            b2: ((1.0 - cosw) * 0.5) / a0,
            a1: (-2.0 * cosw) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn highpass_butter2(fs: f64, fc_hz: f64) -> Self {
        let sfs = Self::safe_fs(fs);
        let fc =
            (if fc_hz.is_finite() { fc_hz } else { 440.0 }).clamp(30.0, (0.46 * sfs).max(31.0));
        let w0 = TAU * fc / sfs;
        let alpha = w0.sin() / 2.0_f64.sqrt();
        let cosw = w0.cos();
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cosw) * 0.5) / a0,
            b1: (-(1.0 + cosw)) / a0,
            b2: ((1.0 + cosw) * 0.5) / a0,
            a1: (-2.0 * cosw) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    pub(super) fn step(&mut self, x: f64) -> f64 {
        let xc = if x.is_finite() { x } else { 0.0 };
        let y = flush_subnormal(self.b0 * xc + self.z1);
        self.z1 = flush_subnormal(self.b1 * xc - self.a1 * y + self.z2);
        self.z2 = flush_subnormal(self.b2 * xc - self.a2 * y);
        y
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct SteepValleyFilter {
    hp1: SubnormalSafeBiquad,
    hp2: SubnormalSafeBiquad,
    lp1: SubnormalSafeBiquad,
    lp2: SubnormalSafeBiquad,
    norm_gain: f64,
}

impl SteepValleyFilter {
    pub(super) fn new_calibrated(fs: f64, f_lo: f64, f_hi: f64, seed: u64) -> Self {
        if !fs.is_finite()
            || fs <= 0.0
            || !f_lo.is_finite()
            || !f_hi.is_finite()
            || f_lo + 120.0 >= 0.45 * fs
        {
            return Self::default();
        }
        let hi_safe = f_hi.min(0.45 * fs).max(f_lo + 120.0);
        let make = || {
            (
                SubnormalSafeBiquad::highpass_butter2(fs, f_lo),
                SubnormalSafeBiquad::highpass_butter2(fs, f_lo),
                SubnormalSafeBiquad::lowpass_butter2(fs, hi_safe),
                SubnormalSafeBiquad::lowpass_butter2(fs, hi_safe),
            )
        };
        let (mut h1, mut h2, mut l1, mut l2) = make();
        let mut rng = seed;
        let mut sq = 0.0_f64;
        for i in 0..8_192 {
            let w = next_splitmix_gaussian(&mut rng);
            let y = l2.step(l1.step(h2.step(h1.step(w))));
            if i >= 1_024 {
                sq += y * y;
            }
        }
        let rms = (sq / (8_192.0 - 1_024.0)).sqrt().max(1.0e-6);
        let (hp1, hp2, lp1, lp2) = make();
        Self {
            hp1,
            hp2,
            lp1,
            lp2,
            norm_gain: 1.0 / rms,
        }
    }

    #[inline]
    pub(super) fn step(&mut self, x: f64) -> f64 {
        if self.norm_gain == 0.0 {
            return 0.0;
        }
        flush_subnormal(
            self.lp2
                .step(self.lp1.step(self.hp2.step(self.hp1.step(x))))
                * self.norm_gain,
        )
    }
}

#[inline]
pub(super) fn next_splitmix_gaussian(state: &mut u64) -> f64 {
    let mut next_u = || -> f64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 11) as f64) * (1.0 / ((1_u64 << 53) as f64))
    };
    2.0 * ((next_u() - 0.5) + (next_u() - 0.5) + (next_u() - 0.5))
}
