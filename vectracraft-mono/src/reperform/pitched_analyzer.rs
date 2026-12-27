// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Source-neutral parameterized spectral-comb and NSDF pitched analyzer spoke.
use super::*;
use rustfft::{num_complex::Complex, FftPlanner};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug)]
pub(super) struct PitchedAnalyzerConfig {
    pub(super) min_f0: f64,
    pub(super) max_f0: f64,
    pub(super) hp_hz: f64,
    pub(super) max_eval_hz_cap: f64,
}

/// Source-neutral parameterized spectral-comb + NSDF cue extractor for non-guitar pitched
/// single-source capability classes (`NeutralSingleSourcePitched`, `PluckedExtendedPitched`,
/// `BowedHighPitched`, `WoodwindFlutePitched`, `WoodwindReedPitched`, `BrassPitched`,
/// `KeyboardStruckPitched`, `KeyboardSustainedPitched`, `PitchedPercussionModal`).
/// Preserves zero original PCM/phase leakage while honoring each family's fundamental compass.
pub(super) fn analyze_pitched_with_config(
    input: &[f32],
    rate: u32,
    cfg: PitchedAnalyzerConfig,
    source_for_headroom: Option<&crate::studio_catalog::SourceEntry>,
    cancel: Option<&crate::app_jobs::CancellationToken>,
) -> Result<Performance> {
    if !valid_stage1_rate(rate)
        || input.is_empty()
        || input.len() > rate as usize * 90
        || input.iter().any(|v| !v.is_finite() || v.abs() > 4.)
    {
        return Err("Invalid pitched source input".into());
    }
    const HOP_S: f64 = 0.005;
    let fs: f64 = if cfg.max_f0 > 2200.0 && rate >= 16_000 {
        16_000.0
    } else {
        12_000.0
    };
    let hop_ds: usize = ((fs * HOP_S).round() as usize).max(1);
    let win: usize = ((3.1 * fs / cfg.min_f0.max(25.0)).ceil() as usize)
        .next_multiple_of(2)
        .clamp(480, 1024);
    let nfft: usize = (win * 8).next_power_of_two().max(4096);
    let min_lag: usize = ((fs / cfg.max_f0).floor() as usize).max(3);
    let max_lag: usize = ((fs / cfg.min_f0).ceil() as usize).min(win.saturating_sub(8));

    let ratio = f64::from(rate) / fs;
    let cutoff = 0.42 / ratio.max(1.0);
    let half_taps: isize = if rate <= 96_000 {
        24
    } else {
        ((4.0 * ratio).ceil() as isize).clamp(24, 256)
    };
    let win_denom = (half_taps + 1) as f64;
    let ds_len = (input.len() as f64 / ratio).ceil() as usize;
    let mut s = Vec::with_capacity(ds_len + 1);
    let mut smooth_dc = 0.0_f64;
    let hp = 1.0 - (-TAU * cfg.hp_hz / fs).exp();
    for i in 0..ds_len {
        if i.is_multiple_of(2048)
            && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
        {
            return Err("Pitched source analysis cancelled".into());
        }
        let t = i as f64 * ratio;
        let c = t.floor() as isize;
        let mut v = 0.0;
        let mut wsum = 0.0;
        for j in -half_taps..=half_taps {
            let d = (c + j) as f64 - t;
            let w = 0.5 + 0.5 * (PI * d / win_denom).cos();
            let h = if d.abs() < 1e-12 {
                2.0 * cutoff
            } else {
                (TAU * cutoff * d).sin() / (PI * d)
            };
            if let Some(&a) = input.get((c + j) as usize) {
                v += f64::from(a) * h * w;
                wsum += h * w;
            }
        }
        let v = if wsum.abs() > 1e-6 { v / wsum } else { 0.0 };
        smooth_dc += hp * (v - smooth_dc);
        if smooth_dc.abs() < 1.0e-30 {
            smooth_dc = 0.0;
        }
        s.push(v - smooth_dc);
    }

    let frame_count = s.len().div_ceil(hop_ds);
    let max_eval_hz = cfg
        .max_eval_hz_cap
        .min(fs * 0.46)
        .min(f64::from(rate) * 0.45);
    let df = fs / nfft as f64;
    let max_bin = ((max_eval_hz / df).floor() as usize).min(nfft / 2 - 1);
    let min_peak_hz = (cfg.min_f0 * 0.85).max(20.0);
    let hann_win = dsp::hann(win);
    let spec_scale = 2.0 / hann_win.iter().sum::<f64>();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(nfft);
    let mut fft_buf = vec![Complex::new(0.0, 0.0); nfft];
    let mut fft_scratch = vec![Complex::new(0.0, 0.0); fft.get_inplace_scratch_len()];
    let mut raw_peaks: Vec<(f64, f64, f64, usize)> = Vec::new();
    let mut covered = vec![false; max_bin + 2];
    let mut floor_scratch: Vec<f64> = Vec::with_capacity(128);
    let mut frame_buf = vec![0.0_f64; win];
    let mut prefix = vec![0.0_f64; win + 1];
    let mut nsdf = vec![0.0_f64; max_lag + 2];
    let yin_w = (win / 2).max(64);
    let max_yin_lag = max_lag.min(win.saturating_sub(yin_w + 2));
    let mut yin_cmndf = vec![1.0_f64; max_yin_lag + 2];

    let mut levels = Vec::with_capacity(frame_count);
    let mut edge_levels_10ms = Vec::with_capacity(frame_count);
    let mut raw_levels = Vec::with_capacity(frame_count);
    let mut frame_specs: Vec<Vec<f32>> = Vec::with_capacity(frame_count);
    let mut frame_hyps: Vec<Vec<PitchHypothesis>> = Vec::with_capacity(frame_count);
    let mut frame_tonal: Vec<f64> = Vec::with_capacity(frame_count);
    let mut frame_peak_hz: Vec<f64> = Vec::with_capacity(frame_count);
    // Use a 24 ms centered RMS window when `cfg.min_f0 < 75.0 Hz` so sub-75 Hz fundamentals
    // (e.g. 46.25 Hz F#1 tuba, T0 = 21.6 ms; 65.4 Hz C2 bassoon/piano, T0 = 15.3 ms) span >= 1.1
    // full wavecycles per hop without zero-crossing intra-cycle RMS dropouts or f0 AM sidebands.
    let rms_half_s = if cfg.min_f0 < 75.0 { 0.012 } else { 0.005 };
    let rms_half_ds = ((rms_half_s * fs).round() as isize).max(1);
    let rms_span_ds = (2 * rms_half_ds) as f64;
    let edge_half_ds = ((0.005 * fs).round() as isize).max(1);
    let edge_span_ds = (2 * edge_half_ds) as f64;
    let raw_half = ((rms_half_s * f64::from(rate)).round() as usize).max(1);

    for i in 0..frame_count {
        if i.is_multiple_of(32)
            && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
        {
            return Err("Pitched cue analysis cancelled".into());
        }
        let c = i * hop_ds;
        let get = |j: isize| s.get((c as isize + j) as usize).copied().unwrap_or(0.0);
        let rms_10ms = ((-rms_half_ds..rms_half_ds)
            .map(|j| get(j).powi(2))
            .sum::<f64>()
            / rms_span_ds)
            .sqrt();
        levels.push(rms_10ms);
        let edge_rms = if rms_half_ds == edge_half_ds {
            rms_10ms
        } else {
            ((-edge_half_ds..edge_half_ds)
                .map(|j| get(j).powi(2))
                .sum::<f64>()
                / edge_span_ds)
                .sqrt()
        };
        edge_levels_10ms.push(edge_rms);

        let raw_c = ((i as f64 * HOP_S * f64::from(rate)).round() as usize).min(input.len());
        let r_lo = raw_c.saturating_sub(raw_half);
        let r_hi = (raw_c + raw_half).min(input.len());
        let r_rms = if r_hi > r_lo {
            (input[r_lo..r_hi]
                .iter()
                .map(|&v| f64::from(v) * f64::from(v))
                .sum::<f64>()
                / (r_hi - r_lo) as f64)
                .sqrt()
        } else {
            0.0
        };
        raw_levels.push(r_rms);

        let half_win = (win / 2) as isize;
        for (j, x) in frame_buf.iter_mut().enumerate() {
            *x = get(j as isize - half_win);
        }
        let mean = frame_buf.iter().sum::<f64>() / win as f64;
        for j in 0..win {
            frame_buf[j] -= mean;
            fft_buf[j] = Complex::new(frame_buf[j] * hann_win[j], 0.0);
        }
        fft_buf[win..].fill(Complex::new(0.0, 0.0));
        fft.process_with_scratch(&mut fft_buf, &mut fft_scratch);
        let spec: Vec<f64> = fft_buf[..=max_bin + 1]
            .iter()
            .map(|v| v.norm() * spec_scale)
            .collect();
        let total_power: f64 = spec[1..=max_bin].iter().map(|v| v * v).sum();
        let max_spec = spec[1..=max_bin].iter().copied().fold(0.0, f64::max);

        let mut prom_peaks: Vec<(f64, f64, f64)> = Vec::new();
        let mut tonal_power = 0.0_f64;
        let mut strongest_peak_hz = 0.0_f64;
        let mut strongest_peak_amp = 0.0_f64;
        let pad_bins = (nfft / win).max(2);
        if max_spec > 1e-8 && total_power > 1e-16 {
            raw_peaks.clear();
            let min_peak = max_spec * 0.014;
            for k in 2..max_bin {
                let v = spec[k];
                if v > spec[k - 1] && v >= spec[k + 1] && v >= min_peak {
                    let floor =
                        local_floor_at_scratch(&spec, k, max_bin, pad_bins, &mut floor_scratch);
                    let prom = v / floor;
                    if prom >= 2.2 {
                        let hz = dsp::refined_bin(&spec, k) * df;
                        if (min_peak_hz..=max_eval_hz).contains(&hz) {
                            raw_peaks.push((hz, v, prom, k));
                        }
                    }
                }
            }
            raw_peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
            raw_peaks.truncate(24);
            let lobe_half = (pad_bins + 3).min(12);
            covered.fill(false);
            for &(hz, amp, prom, k) in &raw_peaks {
                if amp > strongest_peak_amp {
                    strongest_peak_amp = amp;
                    strongest_peak_hz = hz;
                }
                prom_peaks.push((hz, amp, prom));
                for b in k.saturating_sub(lobe_half)..=(k + lobe_half).min(max_bin) {
                    if !covered[b] {
                        covered[b] = true;
                        tonal_power += spec[b] * spec[b];
                    }
                }
            }
        }
        let tonal_fraction = (tonal_power / total_power.max(1e-18)).clamp(0.0, 1.0);
        frame_tonal.push(tonal_fraction);
        frame_peak_hz.push(strongest_peak_hz);

        prefix[0] = 0.0;
        for (j, &x) in frame_buf.iter().enumerate() {
            prefix[j + 1] = prefix[j] + x * x;
        }
        nsdf.fill(0.0);
        yin_cmndf.fill(1.0);
        if prefix[win] > 1e-11 {
            for lag in min_lag..=max_lag {
                let cross = frame_buf[..win - lag]
                    .iter()
                    .zip(&frame_buf[lag..])
                    .map(|(a, b)| a * b)
                    .sum::<f64>();
                nsdf[lag] =
                    2.0 * cross / (prefix[win - lag] + prefix[win] - prefix[lag]).max(1e-12);
            }
            let e0_yin = prefix[yin_w];
            if e0_yin > 1e-12 && max_yin_lag >= min_lag {
                let mut running_diff = 0.0_f64;
                for lag in 1..=max_yin_lag {
                    let cross_y = frame_buf[..yin_w]
                        .iter()
                        .zip(&frame_buf[lag..lag + yin_w])
                        .map(|(a, b)| a * b)
                        .sum::<f64>();
                    let et_yin = prefix[lag + yin_w] - prefix[lag];
                    let diff_lag = (e0_yin + et_yin - 2.0 * cross_y).max(0.0);
                    running_diff += diff_lag;
                    yin_cmndf[lag] = if running_diff > 1e-15 {
                        (diff_lag * lag as f64 / running_diff).clamp(0.0, 2.0)
                    } else {
                        1.0
                    };
                }
            }
        }
        let nsdf_at = |hz: f64| -> f64 {
            let lag = fs / hz;
            let lo = lag.floor() as usize;
            if lo < min_lag || lo + 1 > max_lag {
                return 0.0;
            }
            let frac = lag - lo as f64;
            (nsdf[lo] + frac * (nsdf[lo + 1] - nsdf[lo])).clamp(0.0, 1.0)
        };
        let yin_d_at = |hz: f64| -> Option<f64> {
            let lag = fs / hz;
            let lo = lag.floor() as usize;
            if lo < min_lag || lo + 1 > max_yin_lag {
                return None;
            }
            let frac = lag - lo as f64;
            Some((yin_cmndf[lo] + frac * (yin_cmndf[lo + 1] - yin_cmndf[lo])).clamp(0.0, 1.5))
        };

        let mut raw_cands: Vec<f64> = Vec::new();
        for &(p_hz, _, _) in prom_peaks.iter().take(12) {
            for d in 1..=6 {
                let cand = p_hz / d as f64;
                if (cfg.min_f0..=cfg.max_f0).contains(&cand) {
                    raw_cands.push(cand);
                }
            }
        }
        for p in (min_lag + 1)..max_lag {
            if nsdf[p] > 0.30 && nsdf[p] > nsdf[p - 1] && nsdf[p] >= nsdf[p + 1] {
                let (a, b, c_val) = (nsdf[p - 1], nsdf[p], nsdf[p + 1]);
                let denom = (a - 2.0 * b + c_val).min(-1e-9);
                let lag = p as f64 + (0.5 * (a - c_val) / denom).clamp(-0.5, 0.5);
                let cand = fs / lag;
                if (cfg.min_f0..=cfg.max_f0).contains(&cand) {
                    raw_cands.push(cand);
                }
            }
        }
        for p in (min_lag + 1)..max_yin_lag {
            if yin_cmndf[p] < 0.28
                && yin_cmndf[p] <= yin_cmndf[p - 1]
                && yin_cmndf[p] < yin_cmndf[p + 1]
            {
                let (y0, y1, y2) = (yin_cmndf[p - 1], yin_cmndf[p], yin_cmndf[p + 1]);
                let denom = (y0 - 2.0 * y1 + y2).max(1e-9);
                let lag = p as f64 + (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5);
                let cand = fs / lag;
                if (cfg.min_f0..=cfg.max_f0).contains(&cand) {
                    raw_cands.push(cand);
                }
            }
        }
        raw_cands.sort_by(f64::total_cmp);
        let mut cands: Vec<f64> = Vec::new();
        for c in raw_cands {
            if cands
                .last()
                .is_none_or(|&prev| cents_diff(c, prev).abs() > 25.0)
            {
                cands.push(c);
            }
        }

        let total_peak_power: f64 = prom_peaks.iter().map(|p| p.1 * p.1).sum();
        let total_peak_sal: f64 = prom_peaks.iter().map(|p| p.1.powf(0.60)).sum();
        let mut scored: Vec<PitchHypothesis> = Vec::new();
        if total_peak_power > 1e-16 {
            for &f0 in &cands {
                let mut odd_power = 0.0;
                let mut even_power = 0.0;
                let mut odd_sal = 0.0_f64;
                let mut even_sal = 0.0_f64;
                let mut harm_pw = [0.0_f64; 11];
                let mut harmonic_count = 0usize;
                let mut h1_present = false;
                let mut h5_or_h7_present = false;
                let mut refined_num = 0.0;
                let mut refined_den = 0.0;
                let max_h = ((max_eval_hz / f0).floor() as usize).clamp(1, 10);
                for (h, harm_slot) in harm_pw.iter_mut().enumerate().take(max_h + 1).skip(1) {
                    let target = h as f64 * f0;
                    let tol_lo = (df * 1.9).max(target * 0.019);
                    // Physical stiff-string upward inharmonicity allowance (f_h = h*f0*sqrt(1 + B*h^2)).
                    let stiff_rel = (0.019 + 0.00038 * (h * h) as f64).min(0.034);
                    let tol_hi = (df * 2.0).max(target * stiff_rel);
                    let mut best_match: Option<(f64, f64)> = None;
                    for &(p_hz, amp, _) in &prom_peaks {
                        let diff_hz = p_hz - target;
                        if diff_hz >= -tol_lo
                            && diff_hz <= tol_hi
                            && best_match.is_none_or(|(_, ba)| amp > ba)
                        {
                            best_match = Some((p_hz, amp));
                        }
                    }
                    if let Some((p_hz, amp)) = best_match {
                        let pw = amp * amp;
                        let sal = amp.powf(0.60);
                        *harm_slot = pw;
                        if h == 1 {
                            h1_present = true;
                        }
                        if h == 5 || h == 7 {
                            h5_or_h7_present = true;
                        }
                        if h % 2 == 1 {
                            odd_power += pw;
                            odd_sal += sal;
                        } else {
                            even_power += pw;
                            even_sal += sal;
                        }
                        harmonic_count += 1;
                        // Refine f0 primarily from low harmonics (h <= 4) so stiff-string upper
                        // partial stretch does not pull f0 sharp on low piano/harp notes.
                        let stiff_w = if h <= 4 {
                            sal / h as f64
                        } else {
                            0.18 * sal / (h * h) as f64
                        };
                        refined_num += (p_hz / h as f64) * stiff_w;
                        refined_den += stiff_w;
                    }
                }
                // Reject virtual-subharmonic chord/dyad ghosts (e.g. 4:5:6 triad @ 82.4 Hz,
                // E4/6 @ 54.6 Hz, or 3:4 dyad @ 212.9 Hz) where H1..H3 carry negligible power,
                // UNLESS H1 is physically present on a >=4-harmonic comb and YIN confirms the
                // fundamental period over its octave (preserving formant-dominated reed/brass/voice tones).
                let matched_pw = odd_power + even_power;
                let low2_pw = harm_pw[1] + harm_pw[2];
                let low3_pw = low2_pw + harm_pw[3];
                if harmonic_count == 0 || (harmonic_count < 2 && !h1_present) {
                    continue;
                }
                if low2_pw < matched_pw * 0.025 || low3_pw < matched_pw * 0.06 {
                    let formant_dominated_fundamental = h1_present
                        && harmonic_count >= 4
                        && low3_pw >= matched_pw * 0.004
                        && match (
                            yin_d_at(f0),
                            (f0 * 2.0 <= cfg.max_f0)
                                .then(|| yin_d_at(f0 * 2.0))
                                .flatten(),
                        ) {
                            (Some(d1), Some(d2)) => d1 <= 0.14 && d2 >= 0.35,
                            (Some(d1), None) => d1 <= 0.12,
                            _ => false,
                        };
                    if !formant_dominated_fundamental {
                        continue;
                    }
                }
                // Reject 2:3 / 3:4 polyphonic virtual subharmonics (e.g. f0 = 2u under simultaneous
                // real voices at 3u = 1.5*f0 and 4u = 2.0*f0, where H2=4u and H3=6u=2*f_low align on
                // 2u's comb so low2_pw/low3_pw pass, yet harmonics coprime to 6 carry negligible
                // energy and 1.5*f0 or 4.5*f0 — odd harmonics H1/H3 of 3u, never monophonic harmonics
                // of f0 — are prominent spectral peaks).
                let coprime6_pw = harm_pw[1] + harm_pw[5] + harm_pw[7];
                if !h1_present && harm_pw[2] > 0.0 && harm_pw[3] > 0.0 {
                    let has_dyad_odd_partner = coprime6_pw < matched_pw * 0.035
                        && [1.5_f64, 4.5_f64].into_iter().any(|mult| {
                            let target_p = mult * f0;
                            let tol_p = (df * 2.0).max(target_p * 0.022);
                            target_p < max_eval_hz
                                && prom_peaks.iter().any(|&(p_hz, amp, _)| {
                                    (p_hz - target_p).abs() <= tol_p && amp >= max_spec * 0.035
                                })
                        });
                    if has_dyad_odd_partner {
                        continue;
                    }
                }
                // Major triad (4:5:6, i.e. 2u : 2.5u : 3u) half-root virtual subharmonic `u`:
                // H2=2u (root), H3=3u (fifth), and 2*(2.5u)=5u (+14c equal-tempered major third
                // second harmonic) fall on `u`'s comb while H1=u and H7=7u carry negligible power
                // (< 0.4% of comb power) and the major-third fundamental sits at `2.5 * u`
                // (a half-integer multiple impossible for any monophonic harmonic series).
                if f0 > 95.0
                    && harm_pw[2] > 0.0
                    && harm_pw[3] > 0.0
                    && harm_pw[1] < matched_pw * 0.004
                    && harm_pw[7] < matched_pw * 0.004
                {
                    let target_p = 2.5 * f0;
                    let tol_p = (df * 2.0).max(target_p * 0.025);
                    let has_major_third_peak = target_p < max_eval_hz
                        && (prom_peaks.iter().any(|&(p_hz, amp, _)| {
                            (p_hz - target_p).abs() <= tol_p && amp >= max_spec * 0.015
                        }) || {
                            let lo_b = (((target_p - tol_p) / df).floor() as usize).max(2);
                            let hi_b = (((target_p + tol_p) / df).ceil() as usize)
                                .min(max_bin.saturating_sub(1));
                            (lo_b..=hi_b).any(|k| {
                                spec[k] > spec[k - 1]
                                    && spec[k] >= spec[k + 1]
                                    && spec[k] >= max_spec * 0.12
                            })
                        });
                    let late_chord_fifth_only = f0 > 110.0
                        && coprime6_pw < matched_pw * 0.030
                        && harm_pw[4] < (harm_pw[2] + harm_pw[3]) * 0.05;
                    if has_major_third_peak || late_chord_fifth_only {
                        continue;
                    }
                }
                let f0_ref = if refined_den > 0.0 {
                    (refined_num / refined_den).clamp(cfg.min_f0, cfg.max_f0)
                } else {
                    f0
                };
                let matched_sal = odd_sal + even_sal;
                let explained_pw = (matched_pw / total_peak_power).clamp(0.0, 1.0);
                let explained_sal = (matched_sal / total_peak_sal.max(1e-18)).clamp(0.0, 1.0);
                let explained = (0.55 * explained_pw + 0.45 * explained_sal).clamp(0.0, 1.0);
                let odd_ratio = (odd_power / matched_pw.max(1e-18)).clamp(0.0, 1.0);
                let comp_odd_ratio = (odd_sal / matched_sal.max(1e-18)).clamp(0.0, 1.0);
                let ac = nsdf_at(f0_ref);
                let yin_d = yin_d_at(f0_ref);
                let yin_conf = yin_d.map(|d| (1.0 - d).clamp(0.0, 1.0));
                let double_yin_d = if f0_ref * 2.0 <= cfg.max_f0 {
                    yin_d_at(f0_ref * 2.0)
                } else {
                    None
                };
                // Time-domain YIN confirmation of odd-period energy in the low register (`<= 115 Hz`),
                // where narrow harmonic bin spacing (`f0 / df < 80` bins) can mask H1 from
                // local-floor prominence (e.g. quiet low tuba F#1=46 Hz). Above 115 Hz, FFT bins
                // cleanly resolve H1 without annulus overlap.
                let yin_proves_odd_period = f0_ref <= 115.0
                    && match (yin_d, double_yin_d) {
                        (Some(d1), Some(d2)) => d1 <= 0.14 && d2 >= 0.38 && explained >= 0.75,
                        _ => false,
                    };

                let mut odd_factor = if yin_proves_odd_period {
                    0.92
                } else if comp_odd_ratio < 0.04 {
                    0.26
                } else if comp_odd_ratio < 0.12 {
                    0.70
                } else {
                    1.0
                };
                let prime_spec_support = h1_present
                    || h5_or_h7_present
                    || [1usize, 5, 7].into_iter().any(|hp| {
                        if hp > max_h {
                            return false;
                        }
                        let target = hp as f64 * f0_ref;
                        let tol_bins = (((df * 1.9).max(target * 0.019)) / df).ceil() as usize;
                        let center = (target / df).round() as usize;
                        let lo = center.saturating_sub(tol_bins).max(2);
                        let hi = (center + tol_bins).min(max_bin.saturating_sub(1));
                        if lo > hi {
                            return false;
                        }
                        let mut best_k = 0usize;
                        let mut best_v = 0.0_f64;
                        for k in lo..=hi {
                            let v = spec[k];
                            if v > spec[k - 1] && v >= spec[k + 1] && v > best_v {
                                best_v = v;
                                best_k = k;
                            }
                        }
                        if best_k == 0 || best_v < max_spec * 0.015 {
                            return false;
                        }
                        let fl = local_floor_at_scratch(
                            &spec,
                            best_k,
                            max_bin,
                            pad_bins,
                            &mut floor_scratch,
                        );
                        best_v >= fl * 3.0
                    });
                // When H1 is genuinely absent (`!h1_present`), distinguish a true missing-fundamental
                // single note (consecutive H2+H3+H5 prime harmonic support or YIN odd-period proof)
                // from polyphonic 2:3 / 3:4 / 4:5:6 chord virtual subharmonics.
                if !h1_present && !yin_proves_odd_period {
                    if harm_pw[3] <= 0.0 || (!prime_spec_support && f0_ref > 80.0) {
                        odd_factor *= 0.22;
                    } else if explained < 0.82 && f0_ref > 80.0 {
                        odd_factor *= 0.28;
                    } else if !prime_spec_support && max_h >= 5 {
                        odd_factor *= 0.45;
                    }
                }

                let mut sub_odd_sal = 0.0_f64;
                let mut sub_odd_count = 0usize;
                let mut sub_coprime3_count = 0usize;
                let mut sub_h1_amp = 0.0_f64;
                if f0_ref * 0.5 >= cfg.min_f0 {
                    for half_h in [0.5, 1.5, 2.5, 3.5, 4.5] {
                        let target = half_h * f0_ref;
                        if target >= max_eval_hz {
                            break;
                        }
                        let tol = (df * 2.0).max(target * 0.022);
                        if let Some(&(_, amp, _)) = prom_peaks
                            .iter()
                            .filter(|&&(p_hz, _, _)| (p_hz - target).abs() <= tol)
                            .max_by(|a, b| a.1.total_cmp(&b.1))
                        {
                            sub_odd_sal += amp.powf(0.60);
                            sub_odd_count += 1;
                            if (half_h - 0.5).abs() < 1e-6
                                || (half_h - 2.5).abs() < 1e-6
                                || (half_h - 3.5).abs() < 1e-6
                            {
                                sub_coprime3_count += 1;
                            }
                            if (half_h - 0.5).abs() < 1e-6 {
                                sub_h1_amp = amp;
                            }
                        }
                    }
                    // On a 3:4 fourth dyad (f_low = 0.75 * f0_ref, f_high = f0_ref), H2 and H6 of
                    // f_low land at 1.5 * f0_ref and 4.5 * f0_ref while 0.5, 2.5, and 3.5 * f0_ref
                    // are absent. Do not mistake a prominent 0.75 * f0_ref partner's even harmonics
                    // for odd harmonics of a non-existent 0.5 * f0_ref sub-octave.
                    if sub_coprime3_count == 0 && sub_h1_amp < max_spec * 0.022 {
                        let partner_hz = 0.75 * f0_ref;
                        let tol_p = (df * 2.0).max(partner_hz * 0.022);
                        let has_fourth_partner = partner_hz >= cfg.min_f0
                            && prom_peaks.iter().any(|&(p_hz, amp, _)| {
                                (p_hz - partner_hz).abs() <= tol_p && amp >= max_spec * 0.06
                            });
                        if has_fourth_partner {
                            sub_odd_sal = 0.0;
                            sub_odd_count = 0;
                        }
                    }
                }
                let sub_odd_sal_share = sub_odd_sal / total_peak_sal.max(1e-18);
                let sub_yin_d = if f0_ref * 0.5 >= cfg.min_f0 {
                    yin_d_at(f0_ref * 0.5)
                } else {
                    None
                };
                let yin_prefers_sub = match (yin_d, sub_yin_d) {
                    (Some(d_cur), Some(d_sub)) => {
                        d_sub < 0.24
                            && (d_sub + 0.035 < d_cur * 0.68
                                || (d_cur >= 0.10 && d_sub < d_cur * 0.50))
                    }
                    _ => false,
                };
                let yin_strongly_rejects_cur_for_sub = match (yin_d, sub_yin_d) {
                    (Some(d_cur), Some(d_sub)) => d_cur >= 0.38 && d_sub <= 0.14,
                    _ => false,
                };
                let sub_ac = if f0_ref * 0.5 >= cfg.min_f0 {
                    nsdf_at(f0_ref * 0.5)
                } else {
                    0.0
                };
                // Suppress false sub-octave penalties when YIN positively proves `f0_ref` itself
                // is a clean fundamental period (`d_cur <= 0.15` with weaker half-frequency support),
                // preventing aperiodic breath/bow/hammer noise near `0.5*f0` from flipping monophonic
                // notes down an octave while keeping full `2*f0`/`4*f0` overtone suppression in polyphony.
                let cur_is_clean_fundamental = match (yin_d, sub_yin_d) {
                    (Some(d_cur), Some(d_sub)) => {
                        d_cur <= 0.14 && d_sub >= d_cur && !yin_prefers_sub && sub_ac <= ac
                    }
                    (Some(d_cur), None) => d_cur <= 0.12 && sub_ac <= ac,
                    _ => false,
                };
                let sub_octave_plausible = !cur_is_clean_fundamental
                    && ((sub_h1_amp >= max_spec * 0.022
                        && (sub_odd_count >= 2 || yin_prefers_sub || sub_odd_sal_share >= 0.14))
                        || yin_strongly_rejects_cur_for_sub
                        || (sub_odd_count >= 2
                            && (yin_prefers_sub || (sub_ac >= 0.62 && sub_ac >= ac * 0.90))));
                let sub_guard = if sub_octave_plausible
                    && (sub_odd_sal_share >= 0.16
                        || (sub_odd_count >= 2 && sub_odd_sal_share >= 0.08)
                        || yin_prefers_sub
                        || yin_strongly_rejects_cur_for_sub)
                {
                    0.42
                } else if sub_octave_plausible && sub_odd_sal_share >= 0.08 {
                    0.70
                } else {
                    1.0
                };

                let density = (harmonic_count.min(5) as f64) / (max_h.clamp(1, 5) as f64);
                let h1_bonus = if h1_present { 0.04 } else { 0.0 };
                let period_quality = match yin_conf {
                    Some(yc) => 0.55 * ac + 0.45 * yc,
                    None => ac,
                };
                let score = (0.54 * explained
                    + 0.22 * period_quality
                    + 0.12 * density
                    + 0.08 * tonal_fraction
                    + h1_bonus)
                    * odd_factor
                    * sub_guard;
                scored.push(PitchHypothesis {
                    hz: f0_ref,
                    score,
                    explained_fraction: explained,
                    harmonic_count,
                    odd_harmonic_ratio: odd_ratio,
                    autocorr: ac,
                    yin_confidence: yin_conf,
                });
            }
        }

        scored.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut hyps: Vec<PitchHypothesis> = Vec::new();
        for h in scored {
            if hyps
                .iter()
                .all(|prev| cents_diff(h.hz, prev.hz).abs() > 35.0)
            {
                hyps.push(h);
                if hyps.len() == 6 {
                    break;
                }
            }
        }
        frame_hyps.push(hyps);
        frame_specs.push(spec.into_iter().map(|v| v as f32).collect());
    }

    let max_level = levels.iter().copied().fold(0.0, f64::max);
    if max_level < 1e-5 {
        let frame_evidence = (0..frame_count)
            .map(|i| FrameEvidence {
                time_s: i as f64 * HOP_S,
                level_rms: levels[i],
                status: EvidenceStatus::Silence,
                selected_hz: None,
                tonal_fraction: frame_tonal[i],
                hypotheses: Vec::new(),
            })
            .collect();
        return Ok(Performance {
            rate,
            samples: input.len(),
            hop_s: HOP_S,
            notes: Vec::new(),
            frame_evidence,
            voice_track: None,
        });
    }
    // Exclude zero-padded first/last window edge hops so high-noise-floor recordings (-54 dBFS)
    // measure true room floor rather than zero-padded boundary decay, while still using the 1st-2nd
    // percentile so pre-trimmed studio notes sustaining across >90% of frames do not self-mask.
    let interior_levels = if levels.len() > 16 {
        &levels[3..levels.len() - 3]
    } else {
        &levels[..]
    };
    let mut sorted_levels = interior_levels.to_vec();
    sorted_levels.sort_by(f64::total_cmp);
    let is_sustained_family = source_for_headroom
        .is_some_and(|src| is_continuously_driven_kind(src.regen_model.family_kind));
    let floor_rel_cap = if is_sustained_family { 0.17 } else { 0.06 };
    let edge_floor_est = sorted_levels[(sorted_levels.len() * 2) / 100];
    let silence_floor = (max_level * 0.015)
        .max((edge_floor_est * 2.35).min(max_level * floor_rel_cap))
        .clamp(0.00035, 0.0025);
    let max_poly_voices: usize = match source_for_headroom.map(source_analysis_capability) {
        Some(
            SourceAnalysisCapability::KeyboardStruckPitched
            | SourceAnalysisCapability::KeyboardSustainedPitched
            | SourceAnalysisCapability::PluckedExtendedPitched,
        ) => 3,
        Some(SourceAnalysisCapability::BowedHighPitched) => 2,
        _ => 1,
    };
    let supports_dyad_voice = max_poly_voices >= 2;
    let supports_triad_hold = max_poly_voices >= 3;
    let poly_hold_frames = (win / hop_ds.max(1)).clamp(5, 11);

    let mut status = vec![EvidenceStatus::Silence; frame_count];
    let mut selected = vec![None::<f64>; frame_count];
    let mut prev_hz: Option<f64> = None;
    let mut poly_miss_run = 0usize;
    let mut supported_streak = 0usize;

    for i in 0..frame_count {
        if levels[i] < silence_floor {
            status[i] = EvidenceStatus::Silence;
            prev_hz = None;
            poly_miss_run = 0;
            supported_streak = 0;
            continue;
        }
        let hyps = &frame_hyps[i];
        let coherent_quiet_period = hyps.first().is_some_and(|h| {
            h.autocorr >= 0.55 && h.yin_confidence.unwrap_or(0.0) >= 0.72 && h.harmonic_count >= 2
        });
        let min_tonal = if coherent_quiet_period { 0.14 } else { 0.24 };
        if hyps.is_empty() || frame_tonal[i] < min_tonal {
            status[i] = EvidenceStatus::OutOfTarget;
            prev_hz = None;
            poly_miss_run = 0;
            supported_streak = 0;
            continue;
        }
        let best = &hyps[0];
        if frame_peak_hz[i] > cfg.max_f0 * 1.1 && best.harmonic_count < 2 {
            status[i] = EvidenceStatus::OutOfTarget;
            prev_hz = None;
            poly_miss_run = 0;
            supported_streak = 0;
            continue;
        }
        if best.score < 0.34 {
            status[i] = EvidenceStatus::OutOfTarget;
            prev_hz = None;
            poly_miss_run = 0;
            supported_streak = 0;
            continue;
        }
        let has_poly_continuation = supports_dyad_voice
            && prev_hz.is_some_and(|p| {
                hyps.iter().any(|h| {
                    h.score >= 0.36
                        && h.harmonic_count >= 2
                        && h.explained_fraction >= 0.16
                        && cents_diff(h.hz, p).abs() < 65.0
                })
            });
        let min_sup_score = if has_poly_continuation { 0.36 } else { 0.44 };
        if best.score < min_sup_score {
            status[i] = EvidenceStatus::Uncertain;
            let hold_lim = if supported_streak < 3 {
                0
            } else if supports_triad_hold {
                poly_hold_frames
            } else if supports_dyad_voice && best.explained_fraction < 0.72 {
                poly_hold_frames.min(6)
            } else {
                0
            };
            if hold_lim == 0 || poly_miss_run >= hold_lim {
                prev_hz = None;
                poly_miss_run = 0;
                supported_streak = 0;
            } else {
                poly_miss_run += 1;
            }
            continue;
        }

        let is_reattack =
            i >= 2 && levels[i] > levels[i - 1] * 1.45 && levels[i] > levels[i - 2] * 1.60;
        let is_pure_dyad = supports_dyad_voice && !supports_triad_hold;
        let lower_non_subharm_chord_tone = if is_pure_dyad {
            hyps.iter()
                .filter(|h| {
                    h.hz < best.hz
                        && cents_diff(best.hz, h.hz) > 180.0
                        && (2..=10usize).all(|k| cents_diff(h.hz * k as f64, best.hz).abs() > 110.0)
                        && h.score >= 0.40
                        && h.score >= best.score * 0.50
                        && h.harmonic_count >= 4
                        && h.explained_fraction >= 0.25
                        && h.odd_harmonic_ratio >= 0.12
                        && (h.autocorr >= 0.35
                            || h.yin_confidence.unwrap_or(0.0) >= 0.62
                            || h.explained_fraction >= 0.32)
                })
                .min_by(|a, b| a.hz.total_cmp(&b.hz))
                .map(|h| h.hz)
        } else {
            None
        };
        let sub_octave_lock = prev_hz.is_some_and(|p| {
            (2..=4usize).any(|k| cents_diff(best.hz * k as f64, p).abs() < 90.0)
                && best.score >= 0.58
                && best.harmonic_count >= 5
                && best.odd_harmonic_ratio >= 0.16
        });
        let dyad_split_hold_lim = if supported_streak < 3 || sub_octave_lock {
            0
        } else if supports_triad_hold {
            poly_hold_frames
        } else if is_pure_dyad
            && (best.explained_fraction < 0.72 || lower_non_subharm_chord_tone.is_some())
        {
            poly_hold_frames.min(6)
        } else {
            0
        };

        let competing = hyps
            .iter()
            .skip(1)
            .find(|h| cents_diff(h.hz, best.hz).abs() > 100.0);
        if let Some(alt) = competing {
            let ratio = alt.score / best.score.max(1e-9);
            if ratio >= 0.86 && best.explained_fraction < 0.72 {
                let min_cont_expl = if supports_dyad_voice { 0.16 } else { 0.44 };
                let cont_match = prev_hz.and_then(|p| {
                    let d0 = cents_diff(best.hz, p).abs();
                    let d1 = cents_diff(alt.hz, p).abs();
                    if d0 < 65.0 && d1 > 110.0 && best.explained_fraction >= min_cont_expl {
                        Some(best.hz)
                    } else if d1 < 65.0
                        && d0 > 110.0
                        && alt.explained_fraction >= min_cont_expl
                        && (ratio >= 0.90 || supports_dyad_voice)
                    {
                        Some(alt.hz)
                    } else if supports_dyad_voice {
                        let min_ratio = if supports_triad_hold { 0.74 } else { 0.50 };
                        hyps.iter()
                            .find(|h| {
                                h.score >= best.score * min_ratio
                                    && (supports_triad_hold || h.score >= 0.38)
                                    && h.harmonic_count >= 2
                                    && h.explained_fraction >= min_cont_expl
                                    && cents_diff(h.hz, p).abs() < 65.0
                            })
                            .map(|h| h.hz)
                    } else {
                        None
                    }
                });
                if let Some(hz) = cont_match {
                    status[i] = EvidenceStatus::Supported;
                    selected[i] = Some(hz);
                    supported_streak = if prev_hz.is_some_and(|p| cents_diff(hz, p).abs() < 80.0) {
                        supported_streak + 1
                    } else {
                        1
                    };
                    prev_hz = Some(hz);
                    poly_miss_run = 0;
                    continue;
                }
                if dyad_split_hold_lim > 0
                    && prev_hz.is_some()
                    && !is_reattack
                    && poly_miss_run < dyad_split_hold_lim
                {
                    poly_miss_run += 1;
                    status[i] = EvidenceStatus::Uncertain;
                    selected[i] = None;
                    continue;
                }
                let anchor = if (best.score >= 0.58
                    && best.harmonic_count >= 4
                    && best.explained_fraction >= 0.46
                    && best.autocorr >= 0.42
                    && ratio < 0.96)
                    || (supports_dyad_voice
                        && best.score >= 0.42
                        && best.harmonic_count >= 2
                        && best.explained_fraction >= 0.20
                        && alt.harmonic_count >= 2)
                {
                    if supports_triad_hold {
                        // Anchor Voice 0 deterministically on the lowest strong chord tone.
                        hyps.iter()
                            .filter(|h| {
                                h.score >= best.score * 0.82
                                    && h.harmonic_count >= 2
                                    && h.explained_fraction >= 0.22
                                    && (h.autocorr >= 0.35
                                        || h.yin_confidence.unwrap_or(0.0) >= 0.62
                                        || h.explained_fraction >= 0.28)
                            })
                            .min_by(|a, b| a.hz.total_cmp(&b.hz))
                            .map(|h| h.hz)
                            .or(Some(best.hz))
                    } else if supports_dyad_voice {
                        lower_non_subharm_chord_tone
                            .or_else(|| {
                                hyps.iter()
                                    .filter(|h| {
                                        h.score >= best.score * 0.78
                                            && h.harmonic_count >= 2
                                            && h.explained_fraction >= 0.16
                                            && (h.autocorr >= 0.35
                                                || h.yin_confidence.unwrap_or(0.0) >= 0.62
                                                || h.explained_fraction >= 0.24)
                                    })
                                    .min_by(|a, b| a.hz.total_cmp(&b.hz))
                                    .map(|h| h.hz)
                            })
                            .or(Some(best.hz))
                    } else {
                        Some(best.hz)
                    }
                } else {
                    None
                };
                if let Some(hz) = anchor {
                    status[i] = EvidenceStatus::Supported;
                    selected[i] = Some(hz);
                    supported_streak = if prev_hz.is_some_and(|p| cents_diff(hz, p).abs() < 80.0) {
                        supported_streak + 1
                    } else {
                        1
                    };
                    prev_hz = Some(hz);
                    poly_miss_run = 0;
                } else {
                    status[i] = EvidenceStatus::Uncertain;
                    selected[i] = None;
                    prev_hz = None;
                    poly_miss_run = 0;
                    supported_streak = 0;
                }
                continue;
            }
        }

        let chosen_hz = if let Some(p) = prev_hz {
            if supports_dyad_voice {
                let cont_ok = |h: &&PitchHypothesis| {
                    let score_ok = if supports_triad_hold {
                        h.score >= best.score * 0.74
                    } else {
                        h.score >= (best.score * 0.74).min(0.40) && h.score >= best.score * 0.50
                    };
                    score_ok
                        && h.harmonic_count >= 2
                        && h.explained_fraction >= 0.16
                        && cents_diff(h.hz, p).abs() < 65.0
                };
                if let Some(h) = hyps.iter().find(cont_ok) {
                    h.hz
                } else if let Some(low_chord_hz) = lower_non_subharm_chord_tone {
                    low_chord_hz
                } else if dyad_split_hold_lim > 0
                    && !is_reattack
                    && poly_miss_run < dyad_split_hold_lim
                {
                    // Hold stream continuity across brief single-window phase-beating nulls when
                    // spectral energy is split across multiple voices instead of swapping Voice 0
                    // onto an upper chord tone.
                    poly_miss_run += 1;
                    status[i] = EvidenceStatus::Uncertain;
                    selected[i] = None;
                    continue;
                } else {
                    best.hz
                }
            } else {
                hyps.iter()
                    .filter(|h| h.score >= best.score * 0.94)
                    .min_by(|a, b| {
                        let ca =
                            (1.0 - a.score) + 0.06 * (cents_diff(a.hz, p).abs() / 1200.0).min(1.0);
                        let cb =
                            (1.0 - b.score) + 0.06 * (cents_diff(b.hz, p).abs() / 1200.0).min(1.0);
                        ca.total_cmp(&cb)
                    })
                    .map(|h| h.hz)
                    .unwrap_or(best.hz)
            }
        } else if let Some(low_chord_hz) = lower_non_subharm_chord_tone {
            low_chord_hz
        } else if supports_triad_hold && best.explained_fraction < 0.72 {
            hyps.iter()
                .filter(|h| {
                    h.score >= best.score * 0.82
                        && h.harmonic_count >= 2
                        && h.explained_fraction >= 0.22
                        && (h.autocorr >= 0.35
                            || h.yin_confidence.unwrap_or(0.0) >= 0.62
                            || h.explained_fraction >= 0.28)
                })
                .min_by(|a, b| a.hz.total_cmp(&b.hz))
                .map(|h| h.hz)
                .unwrap_or(best.hz)
        } else if is_pure_dyad
            && competing.is_some_and(|c| c.score >= best.score * 0.78)
            && best.explained_fraction < 0.72
        {
            hyps.iter()
                .filter(|h| {
                    h.score >= best.score * 0.78
                        && h.harmonic_count >= 2
                        && h.explained_fraction >= 0.16
                        && (h.autocorr >= 0.35
                            || h.yin_confidence.unwrap_or(0.0) >= 0.62
                            || h.explained_fraction >= 0.24)
                })
                .min_by(|a, b| a.hz.total_cmp(&b.hz))
                .map(|h| h.hz)
                .unwrap_or(best.hz)
        } else {
            best.hz
        };

        status[i] = EvidenceStatus::Supported;
        selected[i] = Some(chosen_hz);
        supported_streak = if prev_hz.is_some_and(|p| cents_diff(chosen_hz, p).abs() < 80.0) {
            supported_streak + 1
        } else {
            1
        };
        prev_hz = Some(chosen_hz);
        poly_miss_run = 0;
    }

    // Bridge isolated 1..=2-frame (<= 10 ms) non-silent micro-dropouts between pitch-consistent
    // Supported neighbors before island pruning so a single-hop dip near attack does not sever
    // the leading 15-20 ms of a valid note into a < 6-frame orphan.
    {
        let mut g = 1usize;
        while g + 1 < frame_count {
            if status[g] != EvidenceStatus::Supported && status[g - 1] == EvidenceStatus::Supported
            {
                let gap_end = if g + 2 < frame_count
                    && status[g + 1] != EvidenceStatus::Supported
                    && status[g + 2] == EvidenceStatus::Supported
                {
                    Some(g + 2)
                } else if status[g + 1] == EvidenceStatus::Supported {
                    Some(g + 1)
                } else {
                    None
                };
                if let Some(ge) = gap_end {
                    if let (Some(l_hz), Some(r_hz)) = (selected[g - 1], selected[ge]) {
                        let non_silent = (g..ge).all(|k| {
                            status[k] != EvidenceStatus::Silence && levels[k] >= silence_floor * 1.5
                        });
                        if non_silent && cents_diff(l_hz, r_hz).abs() < 45.0 {
                            let span = ge - g;
                            for off in 0..span {
                                let hz =
                                    l_hz + (r_hz - l_hz) * (off + 1) as f64 / (span + 1) as f64;
                                status[g + off] = EvidenceStatus::Supported;
                                selected[g + off] = Some(hz);
                            }
                        }
                    }
                    g = ge;
                    continue;
                }
            }
            g += 1;
        }
    }

    let mut idx = 0;
    while idx < frame_count {
        if status[idx] != EvidenceStatus::Supported {
            idx += 1;
            continue;
        }
        let a = idx;
        while idx < frame_count && status[idx] == EvidenceStatus::Supported {
            idx += 1;
        }
        let b = idx;
        let len = b - a;
        let mean_harm = (a..b)
            .map(|k| frame_hyps[k].first().map_or(0, |h| h.harmonic_count))
            .sum::<usize>() as f64
            / len as f64;
        let mean_rate_cents_per_s = if len >= 3 {
            (a..b - 1)
                .map(|k| match (selected[k + 1], selected[k]) {
                    (Some(f_next), Some(f_cur)) => cents_diff(f_next, f_cur).abs() / HOP_S,
                    _ => 0.0,
                })
                .sum::<f64>()
                / (len - 1) as f64
        } else {
            0.0
        };
        let seg_max_rms = levels[a..b].iter().copied().fold(0.0, f64::max);
        let unstable_preattack_burst =
            len <= 10 && seg_max_rms < max_level * 0.30 && mean_rate_cents_per_s > 6000.0;
        if len < 6
            || (mean_harm < 1.5 && mean_rate_cents_per_s > 9000.0)
            || unstable_preattack_burst
        {
            for k in a..b {
                status[k] = EvidenceStatus::OutOfTarget;
                selected[k] = None;
            }
        }
    }

    let mut f = vec![0.0_f64; frame_count];
    for i in 0..frame_count {
        if status[i] == EvidenceStatus::Supported {
            f[i] = selected[i].unwrap_or(0.0);
        }
    }
    let mut j = 0;
    while j < frame_count {
        if f[j] > 0.0 {
            j += 1;
            continue;
        }
        let a = j;
        while j < frame_count && f[j] == 0.0 {
            j += 1;
        }
        let gap_len = j - a;
        let neighbor_min_lvl = if a > 0 && j < frame_count {
            levels[a - 1].min(levels[j])
        } else {
            0.0
        };
        let bridgeable = (gap_len <= 3
            && (a..j)
                .all(|k| status[k] == EvidenceStatus::Uncertain && levels[k] >= silence_floor))
            || (supports_dyad_voice
                && a > 0
                && j < frame_count
                && gap_len
                    <= if supports_triad_hold {
                        poly_hold_frames
                    } else {
                        poly_hold_frames.min(6)
                    }
                && cents_diff(f[a - 1], f[j]).abs() < 55.0
                && (a..j).all(|k| {
                    status[k] == EvidenceStatus::Uncertain && levels[k] >= silence_floor * 1.5
                }))
            || (gap_len <= 6
                && (a..j).all(|k| {
                    status[k] != EvidenceStatus::Silence
                        && levels[k] >= silence_floor * 1.8
                        && frame_tonal[k] >= 0.50
                }))
            || (is_sustained_family
                && !supports_dyad_voice
                && a > 0
                && j < frame_count
                && gap_len <= 6
                && cents_diff(f[a - 1], f[j]).abs() < 45.0
                && (a..j).all(|k| {
                    status[k] != EvidenceStatus::Silence
                        && levels[k] >= silence_floor * 1.8
                        && levels[k] >= neighbor_min_lvl * 0.50
                        && frame_tonal[k] >= 0.24
                }));
        if a > 0 && j < frame_count && bridgeable && cents_diff(f[a - 1], f[j]).abs() < 100.0 {
            let (l, r) = (f[a - 1], f[j]);
            for (offset, slot) in f[a..j].iter_mut().enumerate() {
                let interp_hz = l + (r - l) * (offset + 1) as f64 / (gap_len + 1) as f64;
                *slot = interp_hz;
            }
        }
    }

    // Wide-window boundary recovery (`win > 600` for sub-60 Hz brass/reed/keyboard capabilities):
    // centered 65-85 ms windows depress NSDF across the half-window smear radius at note edges,
    // and for sub-65 Hz notes (`f0 / df <= 44` bins) truncated attack/release skirts overlap
    // `local_floor_at_scratch`'s 16..40-bin median annulus. Recover contiguous frames within
    // `half_win_frames` only when 10 ms local RMS proves physical signal presence AND either a
    // spectral hypothesis matches within <= 40 cents or direct FFT harmonic-comb power share at
    // `h * ref_hz` (`h = 1..=8`) is >= 0.50.
    if win > 600 {
        let max_boundary_frames = (win / (2 * hop_ds)).clamp(1, 8);
        let comb_half_bins = ((nfft / win) / 2 + 3).min(10);
        let comb_share_at = |spec: &[f32], ref_hz: f64| -> f64 {
            if ref_hz <= 0.0 || spec.len() <= max_bin {
                return 0.0;
            }
            let total_pw: f64 = spec[1..=max_bin]
                .iter()
                .map(|&v| f64::from(v) * f64::from(v))
                .sum();
            if total_pw <= 1e-16 {
                return 0.0;
            }
            let mut used = vec![false; max_bin + 1];
            let mut harm_pw = 0.0_f64;
            let mut low_harm_pw = 0.0_f64;
            let max_comb_h = if ref_hz < 95.0 { 10usize } else { 8usize };
            let max_low_h = if ref_hz < 95.0 { 4usize } else { 2usize };
            for h in 1..=max_comb_h {
                let center_hz = h as f64 * ref_hz;
                if center_hz > max_eval_hz {
                    break;
                }
                let center_bin = (center_hz / df).round() as usize;
                let lo = center_bin.saturating_sub(comb_half_bins).max(1);
                let hi = (center_bin + comb_half_bins).min(max_bin);
                for b in lo..=hi {
                    if !used[b] {
                        used[b] = true;
                        let sv = f64::from(spec[b]);
                        let pw = sv * sv;
                        harm_pw += pw;
                        if h <= max_low_h {
                            low_harm_pw += pw;
                        }
                    }
                }
            }
            if low_harm_pw < total_pw * 0.08 {
                return 0.0;
            }
            (harm_pw / total_pw).clamp(0.0, 1.0)
        };
        let f_seed = f.clone();
        let mut cur = 0usize;
        while cur < frame_count {
            if f_seed[cur] == 0.0 {
                cur += 1;
                continue;
            }
            let run_start = cur;
            while cur < frame_count && f_seed[cur] > 0.0 {
                cur += 1;
            }
            let run_end = cur;
            if run_end - run_start < 6 {
                continue;
            }
            let run_peak_rms = levels[run_start..run_end]
                .iter()
                .copied()
                .fold(0.0, f64::max);
            let min_edge_rms = (silence_floor * 2.5).max(run_peak_rms * 0.055);
            let onset_ref_hz = dsp::median(&f_seed[run_start..(run_start + 5).min(run_end)]);
            for step in 1..=max_boundary_frames {
                let Some(idx) = run_start.checked_sub(step) else {
                    break;
                };
                if f[idx] > 0.0
                    || levels[idx] < min_edge_rms
                    || edge_levels_10ms[idx] < silence_floor
                {
                    break;
                }
                let recovered = if frame_tonal[idx] >= 0.22 {
                    frame_hyps[idx]
                        .iter()
                        .find(|h| h.score >= 0.28 && cents_diff(h.hz, onset_ref_hz).abs() <= 40.0)
                        .map(|h| (h.hz, frame_tonal[idx]))
                } else {
                    None
                }
                .or_else(|| {
                    let share = comb_share_at(&frame_specs[idx], onset_ref_hz);
                    (share >= 0.50).then_some((onset_ref_hz, share))
                });
                if let Some((hz, tonal)) = recovered {
                    f[idx] = hz;
                    frame_tonal[idx] = frame_tonal[idx].max(tonal);
                } else {
                    break;
                }
            }
            let tail_lo = run_end.saturating_sub(5).max(run_start);
            let offset_ref_hz = dsp::median(&f_seed[tail_lo..run_end]);
            for step in 0..max_boundary_frames {
                let idx = run_end + step;
                if idx >= frame_count
                    || f[idx] > 0.0
                    || levels[idx] < min_edge_rms
                    || edge_levels_10ms[idx] < silence_floor
                {
                    break;
                }
                let recovered = if frame_tonal[idx] >= 0.22 {
                    frame_hyps[idx]
                        .iter()
                        .find(|h| h.score >= 0.28 && cents_diff(h.hz, offset_ref_hz).abs() <= 40.0)
                        .map(|h| (h.hz, frame_tonal[idx]))
                } else {
                    None
                }
                .or_else(|| {
                    let share = comb_share_at(&frame_specs[idx], offset_ref_hz);
                    (share >= 0.50).then_some((offset_ref_hz, share))
                });
                if let Some((hz, tonal)) = recovered {
                    f[idx] = hz;
                    frame_tonal[idx] = frame_tonal[idx].max(tonal);
                } else {
                    break;
                }
            }
        }
    }

    let f_raw = f.clone();
    for i in 1..frame_count.saturating_sub(1) {
        if f_raw[i - 1] > 0.0 && f_raw[i] > 0.0 && f_raw[i + 1] > 0.0 {
            let d_prev = cents_diff(f_raw[i], f_raw[i - 1]).abs();
            let d_next = cents_diff(f_raw[i], f_raw[i + 1]).abs();
            let d_span = cents_diff(f_raw[i - 1], f_raw[i + 1]).abs();
            if d_prev > 120.0 && d_next > 120.0 && d_span < 90.0 {
                let smoothed = 0.5 * (f_raw[i - 1] + f_raw[i + 1]);
                f[i] = smoothed;
                selected[i] = Some(smoothed);
            }
        }
    }
    // Because an STFT window spans multiple 5 ms hops, a single localized bow-hair subharmonic
    // grain (e.g. high violin E6 at 1320 Hz momentarily triggering 660 Hz for 2 frames = 10 ms)
    // can span 2-3 adjacent hops. Bridge 2..=3-frame (>450-cent) octave/subharmonic blips ONLY
    // when both 2-frame flanking contexts are active and mutually steady within <60 cents.
    for span in 2..=3usize {
        let f_snap = f.clone();
        if frame_count <= span + 3 {
            break;
        }
        let mut i = 2usize;
        while i + span + 1 < frame_count {
            let l0 = f_snap[i - 2];
            let l1 = f_snap[i - 1];
            let r0 = f_snap[i + span];
            let r1 = f_snap[i + span + 1];
            if l0 > 0.0
                && l1 > 0.0
                && r0 > 0.0
                && r1 > 0.0
                && cents_diff(l0, l1).abs() < 55.0
                && cents_diff(r0, r1).abs() < 55.0
                && cents_diff(l1, r0).abs() < 60.0
                && (0..span).all(|off| {
                    f_snap[i + off] > 0.0 && cents_diff(f_snap[i + off], l1).abs() > 450.0
                })
            {
                for off in 0..span {
                    let frac = (off + 1) as f64 / (span + 1) as f64;
                    let interp = l1 + (r0 - l1) * frac;
                    f[i + off] = interp;
                    selected[i + off] = Some(interp);
                }
                i += span;
            } else {
                i += 1;
            }
        }
    }
    // Clean single-frame boundary glitches at run start/end where window truncation caused a >150-cent jump.
    for i in 0..frame_count {
        if f[i] <= 0.0 {
            continue;
        }
        let at_start = i == 0 || f[i - 1] <= 0.0;
        let at_end = i + 1 >= frame_count || f[i + 1] <= 0.0;
        if at_start
            && i + 2 < frame_count
            && f[i + 1] > 0.0
            && f[i + 2] > 0.0
            && cents_diff(f[i + 1], f[i + 2]).abs() < 60.0
            && cents_diff(f[i], f[i + 1]).abs() > 150.0
        {
            f[i] = f[i + 1];
            selected[i] = Some(f[i + 1]);
        } else if at_end
            && i >= 2
            && f[i - 1] > 0.0
            && f[i - 2] > 0.0
            && cents_diff(f[i - 1], f[i - 2]).abs() < 60.0
            && cents_diff(f[i], f[i - 1]).abs() > 150.0
        {
            f[i] = f[i - 1];
            selected[i] = Some(f[i - 1]);
        }
    }

    let frame_evidence: Vec<FrameEvidence> = (0..frame_count)
        .map(|i| FrameEvidence {
            time_s: i as f64 * HOP_S,
            level_rms: levels[i],
            status: status[i],
            selected_hz: selected[i],
            tonal_fraction: frame_tonal[i],
            hypotheses: frame_hyps[i].clone(),
        })
        .collect();

    let db_env: Vec<f64> = levels.iter().map(|v| 20.0 * v.max(1e-5).log10()).collect();
    let mut smooth_db = vec![0.0_f64; frame_count];
    for (i, slot) in smooth_db.iter_mut().enumerate() {
        let lo = i.saturating_sub(2);
        let hi = (i + 2).min(frame_count - 1);
        *slot = db_env[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64;
    }

    let source_sustained_kind = source_for_headroom
        .map(|src| src.regen_model.family_kind)
        .filter(|&k| is_continuously_driven_kind(k));
    let source_struck_kind = source_for_headroom
        .map(|src| src.regen_model.family_kind)
        .filter(|&k| {
            !is_continuously_driven_kind(k)
                && !matches!(
                    k,
                    crate::studio_catalog::SourceRegenKind::Neutral
                        | crate::studio_catalog::SourceRegenKind::PluckedElectric
                        | crate::studio_catalog::SourceRegenKind::AmpCabinet
                )
        });

    let duration_s = input.len() as f64 / f64::from(rate);
    let mut notes: Vec<Note> = Vec::new();
    let mut i = 0;
    while i < frame_count {
        if i.is_multiple_of(64)
            && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
        {
            return Err("Pitched cue analysis cancelled".into());
        }
        if f[i] == 0.0 {
            i += 1;
            continue;
        }
        let start = i;
        while i < frame_count && f[i] > 0.0 {
            i += 1;
        }
        let mut run_hi = i;
        // Trim trailing centered-window smear hops when the final frame's own 10 ms window is
        // below silence (e.g. a 24 ms low-register sustain window looking back into a note tail),
        // or when the final frame sits just above `silence_floor` while `levels[run_hi]` drops sharply.
        while run_hi > start + 8 && edge_levels_10ms[run_hi - 1] < silence_floor * 0.5 {
            run_hi -= 1;
        }
        if run_hi > start + 8
            && run_hi < frame_count
            && levels[run_hi - 1] < silence_floor * 1.45
            && levels[run_hi] < silence_floor
            && levels[run_hi] < levels[run_hi - 1] * 0.72
        {
            run_hi -= 1;
        }
        if run_hi - start < 7 {
            continue;
        }

        let mut cuts = vec![start];
        for k in start + 8..run_hi.saturating_sub(8) {
            if k - cuts.last().copied().unwrap_or(start) < 12 {
                continue;
            }
            let p_before = dsp::median(&f[k - 7..k - 1]);
            let p_after = dsp::median(&f[k + 1..k + 7]);
            let step_cents = cents_diff(p_after, p_before).abs();
            let before_stab = cents_diff(f[k - 6], f[k - 2]).abs();
            let after_stab = cents_diff(f[k + 2], f[k + 6]).abs();
            let outer_drift = before_stab + after_stab;
            let db_jump = smooth_db[(k + 4).min(run_hi - 1)] - smooth_db[k.saturating_sub(4)];
            let plateau_jump = step_cents > 82.0
                && before_stab < 45.0
                && after_stab < 45.0
                && outer_drift < step_cents * 0.55;
            let attacked_step = step_cents > 80.0 && db_jump > 3.0;
            if plateau_jump || attacked_step {
                let best_k = ((k - 1)..=(k + 1))
                    .max_by(|&u, &v| {
                        let du = cents_diff(f[u + 1], f[u - 1]).abs();
                        let dv = cents_diff(f[v + 1], f[v - 1]).abs();
                        du.total_cmp(&dv)
                    })
                    .unwrap_or(k);
                if best_k - cuts.last().copied().unwrap_or(start) >= 10 {
                    cuts.push(best_k);
                }
            }
        }
        cuts.push(run_hi);

        for bounds in cuts.windows(2) {
            let (a, b) = (bounds[0], bounds[1]);
            if b - a < 6 {
                continue;
            }
            let mut repicks: Vec<Strike> = Vec::new();
            if source_sustained_kind.is_none() {
                let mut last_strike = a;
                for k in a + 10..b.saturating_sub(6) {
                    if k - last_strike < 16 {
                        continue;
                    }
                    let db_before = smooth_db[k.saturating_sub(6)..k.saturating_sub(1)]
                        .iter()
                        .copied()
                        .fold(f64::INFINITY, f64::min);
                    let db_after = smooth_db[k..(k + 5).min(b)]
                        .iter()
                        .copied()
                        .fold(f64::NEG_INFINITY, f64::max);
                    let rise_db = db_after - db_before;
                    let pitch_jump = cents_diff(f[k + 2], f[k - 2]).abs();
                    let is_local_rise = (smooth_db[(k + 2).min(b - 1)]
                        - smooth_db[k.saturating_sub(2)])
                        >= (smooth_db[(k + 1).min(b - 1)] - smooth_db[k.saturating_sub(3)]);
                    if rise_db >= 5.5
                        && pitch_jump < 65.0
                        && is_local_rise
                        && levels[k + 1] > silence_floor * 2.5
                    {
                        let strength = ((rise_db - 2.5) / 11.0).clamp(0.25, 1.15);
                        repicks.push(Strike {
                            offset_s: (k - a) as f64 * HOP_S,
                            strength,
                        });
                        last_strike = k;
                    }
                }
            }

            let start_s = (a as f64 * HOP_S).min(duration_s);
            let end_s = (b as f64 * HOP_S).min(duration_s);
            if end_s <= start_s {
                continue;
            }
            let mut l_sorted = raw_levels[a..b].to_vec();
            l_sorted.sort_by(f64::total_cmp);
            let accent = l_sorted[((l_sorted.len() - 1) * 73) / 100];
            let mut note = Note {
                string_id: None,
                re_picks: (!repicks.is_empty()).then_some(repicks),
                start: start_s,
                end: end_s,
                hz: f[a..b].to_vec(),
                level_steps: vec![accent; b - a],
                _accent: Some(accent),
                shape: Shape::default(),
            };
            note.level_steps = if let Some(kind) = source_sustained_kind {
                calibrate_sustained_level_steps(&note, &raw_levels[a..b], rate, kind)
            } else if let Some(kind) = source_struck_kind {
                calibrate_source_struck_level_steps(&note, &raw_levels[a..b], rate, HOP_S, kind)
            } else {
                calibrate_level_steps(&note, &raw_levels[a..b], rate, HOP_S)
            };
            notes.push(note);
        }
    }

    extend_pitched_tails_and_extract_poly_voices(
        &mut notes,
        PitchedTailAndPolyCtx {
            rate,
            hop_s: HOP_S,
            duration_s,
            cfg,
            nfft,
            win,
            df,
            max_bin,
            max_eval_hz,
            frame_count,
            silence_floor,
            supports_dyad_voice,
            max_poly_voices,
            poly_hold_frames,
            source_sustained_kind,
            source_struck_kind,
            f: &f,
            levels: &levels,
            raw_levels: &raw_levels,
            frame_specs: &frame_specs,
            frame_hyps: &frame_hyps,
            cancel,
        },
    )?;
    drop(frame_specs);

    let mut perf = Performance {
        rate,
        samples: input.len(),
        hop_s: HOP_S,
        notes,
        frame_evidence,
        voice_track: None,
    };
    let check = match source_for_headroom {
        Some(src) => perf.synthesize_dry_for_source(src)?,
        None => perf.synthesize_dry()?,
    };
    let peak = check.iter().map(|v| v.abs()).fold(0_f32, f32::max);
    if peak > 0.84 {
        let scale = 0.84 / f64::from(peak);
        for note in &mut perf.notes {
            for lvl in &mut note.level_steps {
                *lvl *= scale;
            }
        }
    }
    Ok(perf)
}
