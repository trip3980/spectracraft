// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Source-neutral parameterized spectral-comb and NSDF pitched analyzer spoke.
use super::*;
use rustfft::{num_complex::Complex, FftPlanner};
use std::f64::consts::TAU;

#[path = "pitched_note_segmentation.rs"]
mod pitched_note_segmentation;
use self::pitched_note_segmentation::{
    smooth_contour_and_segment_pitched_notes, PitchedNoteSegmentationCtx,
    PitchedNoteSegmentationOutput,
};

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
        if smooth_dc.abs() < 1.0e-15 {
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
            analysis_capability: source_for_headroom.map(source_analysis_capability),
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

    let PitchedClassificationOutput {
        status,
        mut selected,
        mut f,
    } = classify_and_refine_pitched_frames(PitchedClassificationCtx {
        cfg: &cfg,
        hop_s: HOP_S,
        hop_ds,
        win,
        nfft,
        frame_count,
        max_eval_hz,
        df,
        max_bin,
        max_level,
        is_sustained_family,
        silence_floor,
        supports_dyad_voice,
        supports_triad_hold,
        poly_hold_frames,
        levels: &levels,
        edge_levels_10ms: &edge_levels_10ms,
        frame_specs: &frame_specs,
        frame_hyps: &frame_hyps,
        frame_tonal: &mut frame_tonal,
        frame_peak_hz: &frame_peak_hz,
        cancel,
    })?;

    let PitchedNoteSegmentationOutput {
        mut notes,
        frame_evidence,
        duration_s,
        source_sustained_kind,
        source_struck_kind,
    } = smooth_contour_and_segment_pitched_notes(PitchedNoteSegmentationCtx {
        rate,
        hop_s: HOP_S,
        input_samples_len: input.len(),
        frame_count,
        silence_floor,
        source_for_headroom,
        cancel,
        levels: &levels,
        edge_levels_10ms: &edge_levels_10ms,
        raw_levels: &raw_levels,
        status: &status,
        frame_tonal: &frame_tonal,
        frame_hyps: &frame_hyps,
        f: &mut f,
        selected: &mut selected,
    })?;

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
        analysis_capability: source_for_headroom.map(source_analysis_capability),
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
