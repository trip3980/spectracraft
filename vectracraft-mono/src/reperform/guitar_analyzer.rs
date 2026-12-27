// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Monophonic and double-stop guitar cue analyzer spoke.
use super::*;
use rustfft::{num_complex::Complex, FftPlanner};
use std::f64::consts::TAU;

pub fn analyze_guitar(input: &[f32], rate: u32) -> Result<Performance> {
    analyze_guitar_for_source_cancellable(input, rate, None, None)
}

pub fn analyze_guitar_cancellable(
    input: &[f32],
    rate: u32,
    cancel: Option<&crate::app_jobs::CancellationToken>,
) -> Result<Performance> {
    analyze_guitar_for_source_cancellable(input, rate, None, cancel)
}

pub(super) fn analyze_guitar_for_source_cancellable(
    input: &[f32],
    rate: u32,
    source_for_headroom: Option<&crate::studio_catalog::SourceEntry>,
    cancel: Option<&crate::app_jobs::CancellationToken>,
) -> Result<Performance> {
    let is_plucked_acoustic = source_for_headroom.is_some_and(|src| {
        src.regen_model.family_kind == crate::studio_catalog::SourceRegenKind::PluckedAcoustic
    });
    if !valid_stage1_rate(rate)
        || input.is_empty()
        || input.len() > rate as usize * 90
        || input.iter().any(|v| !v.is_finite() || v.abs() > 4.)
    {
        return Err("Invalid guitar input".into());
    }
    const FS: f64 = 12000.;
    const H: usize = 60;
    const WIN: usize = 480;
    const NFFT: usize = 4096;
    const LAG: usize = 156;
    const HOP_S: f64 = 0.005;
    const MIN_F0: f64 = 75.0;
    const MAX_F0: f64 = 1400.0;

    let ratio = f64::from(rate) / FS;
    let ds_len = (input.len() as f64 / ratio).ceil() as usize;
    let mut s = Vec::with_capacity(ds_len + 1);
    let cutoff = 0.42 / ratio.max(1.);
    let half_taps: isize = if rate <= 96_000 {
        24
    } else {
        ((4.0 * ratio).ceil() as isize).clamp(24, 256)
    };
    let win_denom = (half_taps + 1) as f64;
    let mut smooth_dc = 0.;
    // 65 Hz DC/rumble filter preserves low E2 (82.41 Hz) fundamental energy.
    let hp = 1. - (-TAU * 65. / FS).exp();
    // Windowed sinc prevents high partials from aliasing during downsampling.
    for i in 0..(input.len() as f64 / ratio).ceil() as usize {
        if i.is_multiple_of(2048)
            && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
        {
            return Err("Guitar analysis cancelled".into());
        }
        let t = i as f64 * ratio;
        let c = t.floor() as isize;
        let mut v = 0.;
        let mut wsum = 0.;
        for j in -half_taps..=half_taps {
            let d = (c + j) as f64 - t;
            let w = 0.5 + 0.5 * (PI * d / win_denom).cos();
            let h = if d.abs() < 1e-12 {
                2. * cutoff
            } else {
                (TAU * cutoff * d).sin() / (PI * d)
            };
            if let Some(&a) = input.get((c + j) as usize) {
                v += a as f64 * h * w;
                wsum += h * w;
            }
        }
        let v = if wsum.abs() > 1e-6 { v / wsum } else { 0. };
        smooth_dc += hp * (v - smooth_dc);
        if smooth_dc.abs() < 1.0e-30 {
            smooth_dc = 0.;
        }
        s.push(v - smooth_dc);
    }

    let frame_count = s.len().div_ceil(H);
    let max_eval_hz = 5500.0_f64.min(f64::from(rate) * 0.45);
    let df = FS / NFFT as f64;
    let max_bin = ((max_eval_hz / df).floor() as usize).min(NFFT / 2 - 1);
    let hann_win = dsp::hann(WIN);
    let spec_scale = 2.0 / hann_win.iter().sum::<f64>();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(NFFT);
    let mut fft_buf = vec![Complex::new(0., 0.); NFFT];
    let mut fft_scratch = vec![Complex::new(0., 0.); fft.get_inplace_scratch_len()];
    let mut raw_peaks: Vec<(f64, f64, f64, usize)> = Vec::new();
    let mut covered = vec![false; max_bin + 2];
    let mut floor_scratch: Vec<f64> = Vec::with_capacity(128);

    let mut levels = Vec::with_capacity(frame_count);
    let mut raw_levels = Vec::with_capacity(frame_count);
    let mut frame_specs: Vec<Vec<f64>> = Vec::with_capacity(frame_count);
    let mut frame_hyps: Vec<Vec<PitchHypothesis>> = Vec::with_capacity(frame_count);
    let mut frame_tonal: Vec<f64> = Vec::with_capacity(frame_count);
    let mut frame_peak_hz: Vec<f64> = Vec::with_capacity(frame_count);
    let raw_half = ((0.005 * f64::from(rate)).round() as usize).max(1);

    for i in 0..frame_count {
        if i.is_multiple_of(32)
            && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
        {
            return Err("Guitar analysis cancelled".into());
        }
        let c = i * H;
        let get = |j: isize| s.get((c as isize + j) as usize).copied().unwrap_or(0.);
        let rms_10ms = ((-60..60).map(|j| get(j).powi(2)).sum::<f64>() / 120.).sqrt();
        levels.push(rms_10ms);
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

        let mut frame = [0.; WIN];
        for (j, x) in frame.iter_mut().enumerate() {
            *x = get(j as isize - WIN as isize / 2);
        }
        let mean = frame.iter().sum::<f64>() / WIN as f64;
        for j in 0..WIN {
            frame[j] -= mean;
            fft_buf[j] = Complex::new(frame[j] * hann_win[j], 0.0);
        }
        fft_buf[WIN..].fill(Complex::new(0., 0.));
        fft.process_with_scratch(&mut fft_buf, &mut fft_scratch);
        let spec: Vec<f64> = fft_buf[..=max_bin + 1]
            .iter()
            .map(|v| v.norm() * spec_scale)
            .collect();
        let total_power: f64 = spec[1..=max_bin].iter().map(|v| v * v).sum();
        let max_spec = spec[1..=max_bin].iter().copied().fold(0., f64::max);

        // Extract prominent spectral peaks with local median floor.
        let mut prom_peaks: Vec<(f64, f64, f64)> = Vec::new();
        let mut tonal_power = 0.0_f64;
        let mut strongest_peak_hz = 0.0_f64;
        let mut strongest_peak_amp = 0.0_f64;
        let pad_bins = NFFT / WIN;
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
                        if (65.0..=max_eval_hz).contains(&hz) {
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
        let tonal_fraction = (tonal_power / total_power.max(1e-18)).clamp(0., 1.);
        frame_tonal.push(tonal_fraction);
        frame_peak_hz.push(strongest_peak_hz);

        // Normalized autocorrelation (NSDF) without upper-harmonic lag penalty.
        let mut prefix = [0.; WIN + 1];
        for (j, x) in frame.iter().enumerate() {
            prefix[j + 1] = prefix[j] + x * x;
        }
        let mut nsdf = [0.; LAG + 1];
        if prefix[WIN] > 1e-11 {
            for lag in 8..=LAG {
                let cross = frame[..WIN - lag]
                    .iter()
                    .zip(&frame[lag..])
                    .map(|(a, b)| a * b)
                    .sum::<f64>();
                nsdf[lag] = 2. * cross / (prefix[WIN - lag] + prefix[WIN] - prefix[lag]).max(1e-12);
            }
        }
        let nsdf_at = |hz: f64| -> f64 {
            let lag = FS / hz;
            let lo = lag.floor() as usize;
            if lo < 8 || lo + 1 > LAG {
                return 0.0;
            }
            let frac = lag - lo as f64;
            (nsdf[lo] + frac * (nsdf[lo + 1] - nsdf[lo])).clamp(0.0, 1.0)
        };

        // Gather candidate fundamentals from spectral subharmonics and NSDF peaks.
        let mut raw_cands: Vec<f64> = Vec::new();
        for &(p_hz, _, _) in prom_peaks.iter().take(10) {
            for d in 1..=6 {
                let cand = p_hz / d as f64;
                if (MIN_F0..=MAX_F0).contains(&cand) {
                    raw_cands.push(cand);
                }
            }
        }
        for p in 10..LAG {
            if nsdf[p] > 0.30 && nsdf[p] > nsdf[p - 1] && nsdf[p] >= nsdf[p + 1] {
                let (a, b, c) = (nsdf[p - 1], nsdf[p], nsdf[p + 1]);
                let denom = (a - 2. * b + c).min(-1e-9);
                let lag = p as f64 + (0.5 * (a - c) / denom).clamp(-0.5, 0.5);
                let cand = FS / lag;
                if (MIN_F0..=MAX_F0).contains(&cand) {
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
        let mut scored: Vec<PitchHypothesis> = Vec::new();
        if total_peak_power > 1e-16 {
            for &f0 in &cands {
                let mut odd_power = 0.0;
                let mut even_power = 0.0;
                let mut harmonic_count = 0usize;
                let mut h1_present = false;
                let mut h5_or_h7_present = false;
                let mut refined_num = 0.0;
                let mut refined_den = 0.0;
                let max_h = ((max_eval_hz / f0).floor() as usize).clamp(1, 10);
                for h in 1..=max_h {
                    let target = h as f64 * f0;
                    let tol = (df * 1.9).max(target * 0.019);
                    let mut best_match: Option<(f64, f64)> = None;
                    for &(p_hz, amp, _) in &prom_peaks {
                        if (p_hz - target).abs() <= tol && best_match.is_none_or(|(_, ba)| amp > ba)
                        {
                            best_match = Some((p_hz, amp));
                        }
                    }
                    if let Some((p_hz, amp)) = best_match {
                        let pw = amp * amp;
                        if h == 1 {
                            h1_present = true;
                        }
                        if h == 5 || h == 7 {
                            h5_or_h7_present = true;
                        }
                        if h % 2 == 1 {
                            odd_power += pw;
                        } else {
                            even_power += pw;
                        }
                        harmonic_count += 1;
                        let w = pw / h as f64;
                        refined_num += (p_hz / h as f64) * w;
                        refined_den += w;
                    }
                }
                // Reject phantom fundamentals inferred from a single high-frequency peak:
                // require either the fundamental itself (h=1) or >= 2 supported harmonics.
                if harmonic_count == 0 || (harmonic_count < 2 && !h1_present) {
                    continue;
                }
                let f0_ref = if refined_den > 0. {
                    (refined_num / refined_den).clamp(MIN_F0, MAX_F0)
                } else {
                    f0
                };
                let matched_pw = odd_power + even_power;
                let explained = (matched_pw / total_peak_power).clamp(0., 1.);
                let odd_ratio = (odd_power / matched_pw.max(1e-18)).clamp(0., 1.);
                let ac = nsdf_at(f0_ref);

                // Penalize subharmonic aliases (e.g. f0/2 when true signal is f0) that lack
                // odd-harmonic support while leaving pure sines (h=1 => odd_ratio=1) intact.
                let mut odd_factor = if odd_ratio < 0.03 {
                    0.30
                } else if odd_ratio < 0.09 {
                    0.70
                } else {
                    1.0
                };
                // Guard against 2:3 dyad phantom subharmonics (e.g. G3+D4 mimicking G2):
                // all detected harmonics are multiples of 2 or 3 with h1, h5, and h7 absent.
                if !h1_present && !h5_or_h7_present && max_h >= 5 {
                    odd_factor *= 0.45;
                }

                // Guard against octave-up locking when true fundamental is weak: check if
                // odd half-harmonics (0.5, 1.5, 2.5, 3.5 * f0_ref) carry real tonal power.
                let mut sub_odd_power = 0.0;
                let mut sub_odd_count = 0usize;
                if f0_ref * 0.5 >= MIN_F0 {
                    for half_h in [0.5, 1.5, 2.5, 3.5, 4.5] {
                        let target = half_h * f0_ref;
                        if target >= max_eval_hz {
                            break;
                        }
                        let tol = (df * 1.9).max(target * 0.019);
                        if let Some(&(_, amp, _)) = prom_peaks
                            .iter()
                            .filter(|&&(p_hz, _, _)| (p_hz - target).abs() <= tol)
                            .max_by(|a, b| a.1.total_cmp(&b.1))
                        {
                            sub_odd_power += amp * amp;
                            sub_odd_count += 1;
                        }
                    }
                }
                let sub_odd_share = sub_odd_power / total_peak_power;
                let sub_guard =
                    if sub_odd_share > 0.14 || (sub_odd_count >= 2 && sub_odd_share > 0.05) {
                        0.50
                    } else if sub_odd_share > 0.06 {
                        0.75
                    } else {
                        1.0
                    };

                let density = (harmonic_count.min(5) as f64) / (max_h.clamp(1, 5) as f64);
                let h1_bonus = if h1_present { 0.04 } else { 0.0 };
                let score = (0.54 * explained
                    + 0.22 * ac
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
                    yin_confidence: None,
                });
            }
        }

        // Deduplicate hypotheses within 35 cents, keeping highest score.
        scored.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut hyps: Vec<PitchHypothesis> = Vec::new();
        for h in scored {
            if hyps
                .iter()
                .all(|prev| cents_diff(h.hz, prev.hz).abs() > 35.0)
            {
                hyps.push(h);
                if hyps.len() == 4 {
                    break;
                }
            }
        }
        frame_hyps.push(hyps);
        frame_specs.push(spec);
    }

    let max_level = levels.iter().copied().fold(0., f64::max);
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
    // Low enough to retain quiet attacks (~-30 dB vs peak) while staying above silence floor.
    let silence_floor = (max_level * 0.015).max(0.0008);

    // Frame-level classification separating Silence, OutOfTarget, Uncertain, and Supported.
    let mut status = vec![EvidenceStatus::Silence; frame_count];
    let mut selected = vec![None::<f64>; frame_count];
    let mut prev_hz: Option<f64> = None;

    for i in 0..frame_count {
        if levels[i] < silence_floor {
            status[i] = EvidenceStatus::Silence;
            prev_hz = None;
            continue;
        }
        let hyps = &frame_hyps[i];
        if hyps.is_empty() || frame_tonal[i] < 0.24 {
            status[i] = EvidenceStatus::OutOfTarget;
            prev_hz = None;
            continue;
        }
        let best = &hyps[0];
        // If strongest spectral peak is above guitar fundamental band and no multi-harmonic
        // guitar series explains it, classify as out-of-target.
        if frame_peak_hz[i] > MAX_F0 * 1.1 && best.harmonic_count < 2 {
            status[i] = EvidenceStatus::OutOfTarget;
            prev_hz = None;
            continue;
        }
        if best.score < 0.34 {
            status[i] = EvidenceStatus::OutOfTarget;
            prev_hz = None;
            continue;
        }
        if best.score < 0.44 {
            status[i] = EvidenceStatus::Uncertain;
            prev_hz = None;
            continue;
        }

        // Check competing hypotheses (> 100 cents apart).
        let competing = hyps
            .iter()
            .skip(1)
            .find(|h| cents_diff(h.hz, best.hz).abs() > 100.0);
        if let Some(alt) = competing {
            let ratio = alt.score / best.score.max(1e-9);
            // If two distant pitch hypotheses have nearly equal evidence and neither explains
            // the tonal spectrum alone, check whether temporal context clearly favors one;
            // if not (or if both carry comparable independent harmonic energy), abstain.
            if ratio >= 0.86 && best.explained_fraction < 0.72 {
                let min_cont_expl = if is_plucked_acoustic { 0.18 } else { 0.56 };
                let cont_tol = if is_plucked_acoustic { 55.0 } else { 45.0 };
                let chosen = prev_hz
                    .and_then(|p| {
                        let d0 = cents_diff(best.hz, p).abs();
                        let d1 = cents_diff(alt.hz, p).abs();
                        if d0 < cont_tol && d1 > 120.0 && best.explained_fraction >= min_cont_expl {
                            Some(best.hz)
                        } else if d1 < cont_tol
                            && d0 > 120.0
                            && alt.explained_fraction >= min_cont_expl
                            && (ratio >= 0.93 || is_plucked_acoustic)
                        {
                            Some(alt.hz)
                        } else if is_plucked_acoustic {
                            hyps.iter()
                                .find(|h| {
                                    h.score >= best.score * 0.55
                                        && h.score >= 0.38
                                        && h.harmonic_count >= 2
                                        && h.explained_fraction >= 0.18
                                        && cents_diff(h.hz, p).abs() < 55.0
                                })
                                .map(|h| h.hz)
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        if is_plucked_acoustic
                            && best.score >= 0.42
                            && best.harmonic_count >= 3
                            && alt.harmonic_count >= 3
                            && best.explained_fraction >= 0.20
                        {
                            // Anchor Voice 0 deterministically on the lower non-subharmonic plucked string.
                            hyps.iter()
                                .filter(|h| {
                                    h.score >= best.score * 0.78
                                        && h.harmonic_count >= 3
                                        && h.explained_fraction >= 0.18
                                        && h.autocorr >= 0.35
                                })
                                .min_by(|a, b| a.hz.total_cmp(&b.hz))
                                .map(|h| h.hz)
                        } else {
                            None
                        }
                    });
                if let Some(hz) = chosen {
                    status[i] = EvidenceStatus::Supported;
                    selected[i] = Some(hz);
                    prev_hz = Some(hz);
                } else {
                    status[i] = EvidenceStatus::Uncertain;
                    selected[i] = None;
                    prev_hz = None;
                }
                continue;
            }
        }

        // Gentle continuity tie-breaker only among top-scoring hypotheses within 6% of best.
        let chosen_hz = if let Some(p) = prev_hz {
            hyps.iter()
                .filter(|h| h.score >= best.score * 0.94)
                .min_by(|a, b| {
                    let ca = (1.0 - a.score) + 0.06 * (cents_diff(a.hz, p).abs() / 1200.).min(1.);
                    let cb = (1.0 - b.score) + 0.06 * (cents_diff(b.hz, p).abs() / 1200.).min(1.);
                    ca.total_cmp(&cb)
                })
                .map(|h| h.hz)
                .unwrap_or(best.hz)
        } else {
            best.hz
        };

        status[i] = EvidenceStatus::Supported;
        selected[i] = Some(chosen_hz);
        prev_hz = Some(chosen_hz);
    }

    // Reclassify isolated ultra-short islands (< 6 frames = 30 ms) or ultra-steep
    // single-partial sweeps (> 10,000 cents/s) as OutOfTarget rather than guitar notes.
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
        let max_rate_cents_per_s = if len >= 3 {
            (a..b - 1)
                .map(|k| match (selected[k + 1], selected[k]) {
                    (Some(f_next), Some(f_cur)) => cents_diff(f_next, f_cur).abs() / HOP_S,
                    _ => 0.0,
                })
                .fold(0., f64::max)
        } else {
            0.0
        };
        if len < 6 || (mean_harm < 1.5 && max_rate_cents_per_s > 9000.0) {
            for k in a..b {
                status[k] = EvidenceStatus::OutOfTarget;
                selected[k] = None;
            }
        }
    }

    // Build FrameEvidence before micro-gap bridging so raw abstentions remain visible!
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

    // Assemble continuous supported pitch array, bridging ONLY <= 3-frame (15 ms)
    // micro-glitches inside a continuing note where both sides agree within 100 cents
    // and energy remains active (NEVER bridge silence, OutOfTarget clicks/chirps, or
    // longer Uncertain regions).
    let mut f = vec![0.0_f64; frame_count];
    for i in 0..frame_count {
        if status[i] == EvidenceStatus::Supported {
            f[i] = selected[i].unwrap_or(0.0);
        }
    }
    let mut j = 0;
    while j < frame_count {
        if f[j] > 0. {
            j += 1;
            continue;
        }
        let a = j;
        while j < frame_count && f[j] == 0. {
            j += 1;
        }
        let gap_len = j - a;
        let non_silent =
            (a..j).all(|k| status[k] == EvidenceStatus::Uncertain && levels[k] >= silence_floor);
        let acoustic_decay_micro_dropout = is_plucked_acoustic
            && a > 0
            && j < frame_count
            && gap_len <= 2
            && cents_diff(f[a - 1], f[j]).abs() < 35.0
            && (a..j)
                .all(|k| status[k] != EvidenceStatus::Silence && levels[k] >= silence_floor * 1.35);
        if a > 0
            && j < frame_count
            && ((gap_len <= 3 && non_silent && cents_diff(f[a - 1], f[j]).abs() < 100.0)
                || acoustic_decay_micro_dropout)
        {
            let (l, r) = (f[a - 1], f[j]);
            for (offset, slot) in f[a..j].iter_mut().enumerate() {
                *slot = l + (r - l) * (offset + 1) as f64 / (gap_len + 1) as f64;
            }
        }
    }

    // Light 3-point median filter strictly inside supported runs (never across boundaries)
    // to reject single-frame glitches while preserving slides and bends.
    let f_raw = f.clone();
    for i in 1..frame_count.saturating_sub(1) {
        if f_raw[i - 1] > 0. && f_raw[i] > 0. && f_raw[i + 1] > 0. {
            let d_prev = cents_diff(f_raw[i], f_raw[i - 1]).abs();
            let d_next = cents_diff(f_raw[i], f_raw[i + 1]).abs();
            let d_span = cents_diff(f_raw[i - 1], f_raw[i + 1]).abs();
            if d_prev > 120. && d_next > 120. && d_span < 90. {
                f[i] = 0.5 * (f_raw[i - 1] + f_raw[i + 1]);
            }
        }
    }

    // Smoothed dB envelope for onset, repeated-strike, and pitch-transition segmentation.
    let db_env: Vec<f64> = levels.iter().map(|v| 20. * v.max(1e-5).log10()).collect();
    let mut smooth_db = vec![0.0_f64; frame_count];
    for (i, slot) in smooth_db.iter_mut().enumerate() {
        let lo = i.saturating_sub(2);
        let hi = (i + 2).min(frame_count - 1);
        *slot = db_env[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64;
    }

    let mut notes: Vec<Note> = Vec::new();
    let mut i = 0;
    while i < frame_count {
        if f[i] == 0. {
            i += 1;
            continue;
        }
        let start = i;
        while i < frame_count && f[i] > 0. {
            i += 1;
        }
        if i - start < 7 {
            continue;
        }

        // Segment into distinct notes on pitch steps (>= ~1 semitone plateau change) while
        // keeping same-pitch repeated strikes inside the same persistent-string note
        // as explicit `re_picks` events! Leave a 2-frame (10 ms) mechanical fret-release
        // guard [k-1..k+1] between plateaus while rejecting continuous slides/glissandi.
        let mut cuts = vec![start];
        for k in start + 8..i.saturating_sub(8) {
            if k - cuts.last().copied().unwrap_or(start) < 12 {
                continue;
            }
            let p_before = dsp::median(&f[k - 7..k - 1]);
            let p_after = dsp::median(&f[k + 1..k + 7]);
            let step_cents = cents_diff(p_after, p_before).abs();
            let before_stab = cents_diff(f[k - 6], f[k - 2]).abs();
            let after_stab = cents_diff(f[k + 2], f[k + 6]).abs();
            let outer_drift = before_stab + after_stab;
            let db_jump = smooth_db[(k + 4).min(i - 1)] - smooth_db[k.saturating_sub(4)];
            // Distinguish a fretted note change (including 1-semitone ~100c hammer-ons/pull-offs)
            // from a continuous slide: outer plateaus stay flat relative to the center step.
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
        cuts.push(i);

        for bounds in cuts.windows(2) {
            let (a, b) = (bounds[0], bounds[1]);
            if b - a < 6 {
                continue;
            }
            // Detect repeated strikes (same pitch, sharp energy re-attack without rest).
            let mut repicks: Vec<Strike> = Vec::new();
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

            let duration_s = input.len() as f64 / f64::from(rate);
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
            note.level_steps = if is_plucked_acoustic {
                calibrate_source_struck_level_steps(
                    &note,
                    &raw_levels[a..b],
                    rate,
                    HOP_S,
                    crate::studio_catalog::SourceRegenKind::PluckedAcoustic,
                )
            } else {
                calibrate_level_steps(&note, &raw_levels[a..b], rate, HOP_S)
            };
            notes.push(note);
        }
    }

    // Spectrogram-evidenced overlapping ringing: when note[n+1] starts at a different
    // pitch shortly after note[n], probe non-colliding harmonics of note[n]'s ending pitch
    // during note[n+1] and extend note[n] ONLY where residual harmonic ridges are observed.
    let note_len = notes.len();
    for idx in 0..note_len.saturating_sub(1) {
        let prev_end_f = (notes[idx].end / HOP_S).round() as usize;
        let next_start_f = (notes[idx + 1].start / HOP_S).round() as usize;
        if next_start_f > prev_end_f + 12 {
            continue;
        }
        let p_len = notes[idx].hz.len();
        let n_len = notes[idx + 1].hz.len();
        if p_len < 4 || n_len < 4 {
            continue;
        }
        let prev_hz = dsp::median(&notes[idx].hz[p_len.saturating_sub(8)..p_len - 2]);
        let next_hz = dsp::median(&notes[idx + 1].hz[2..n_len.min(8)]);
        if cents_diff(prev_hz, next_hz).abs() < 110.0 {
            continue;
        }
        // Pick harmonics of prev_hz (h=1..=5) that are well separated (> 32 Hz) from
        // every harmonic of next_hz.
        let probe_harmonics: Vec<usize> = (1..=5)
            .filter(|&h| {
                let fh = h as f64 * prev_hz;
                fh < max_eval_hz && (1..=10).all(|k| (fh - k as f64 * next_hz).abs() > 32.0)
            })
            .collect();
        if probe_harmonics.is_empty() {
            continue;
        }
        // Reference amplitude of those non-colliding harmonics safely inside note[idx].
        let ref_frame = prev_end_f.saturating_sub(6).min(frame_count - 1);
        let pad_bins = NFFT / WIN;
        let harm_amp = |frame_i: usize, h: usize| -> (f64, f64) {
            let sp = &frame_specs[frame_i];
            let bin = ((h as f64 * prev_hz / df).round() as usize).clamp(2, max_bin - 1);
            let peak = sp[bin - 1..=bin + 1].iter().copied().fold(0., f64::max);
            let guard = (2 * pad_bins).max(4);
            let span = (4 * pad_bins).max(16);
            let side_med = |lo: usize, hi: usize| -> Option<f64> {
                if lo >= hi {
                    return None;
                }
                let mut v = sp[lo..hi].to_vec();
                v.sort_by(f64::total_cmp);
                Some(v[v.len() / 2])
            };
            let left = side_med(bin.saturating_sub(span).max(1), bin.saturating_sub(guard));
            let right = side_med(
                (bin + guard + 1).min(max_bin),
                (bin + span + 1).min(max_bin + 1),
            );
            let fl = match (left, right) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => 1e-12,
            }
            .max(1e-12);
            (peak, peak / fl)
        };
        let ref_amp: f64 = probe_harmonics
            .iter()
            .map(|&h| harm_amp(ref_frame, h).0)
            .sum();
        if ref_amp < 1e-4 {
            continue;
        }
        let req_harmonics = if probe_harmonics.len() >= 2 { 2 } else { 1 };
        let max_ext = 100.min(frame_count.saturating_sub(prev_end_f));
        let mut ext_ratios = Vec::new();
        let mut miss_run = 0usize;
        for step in 0..max_ext {
            let fi = prev_end_f + step;
            let mut amp_sum = 0.0;
            let mut supported_h = 0usize;
            for &h in &probe_harmonics {
                let (a, prom) = harm_amp(fi, h);
                let min_prom = if req_harmonics == 1 { 7.5 } else { 4.8 };
                if prom >= min_prom && a >= ref_amp * 0.07 {
                    amp_sum += a;
                    supported_h += 1;
                }
            }
            if supported_h >= req_harmonics && amp_sum > ref_amp * 0.14 {
                ext_ratios.push((amp_sum / ref_amp).clamp(0.0, 0.85));
                miss_run = 0;
            } else {
                miss_run += 1;
                if miss_run >= 2 {
                    break;
                }
                ext_ratios.push(ext_ratios.last().copied().unwrap_or(0.) * 0.55);
            }
        }
        // Trim trailing misses.
        while ext_ratios.last().is_some_and(|&r| r < 0.12) {
            ext_ratios.pop();
        }
        if ext_ratios.len() >= 6 {
            let tail_lo = notes[idx].level_steps.len().saturating_sub(4);
            let last_lvl = dsp::median(&notes[idx].level_steps[tail_lo..]);
            let duration_s = input.len() as f64 / f64::from(rate);
            let ext_len = ext_ratios.len();
            notes[idx].end = (notes[idx].end + ext_len as f64 * HOP_S).min(duration_s);
            for (step, ratio) in ext_ratios.into_iter().enumerate() {
                let taper = ((ext_len - step) as f64 / 4.0).clamp(0.0, 1.0);
                notes[idx].hz.push(prev_hz);
                notes[idx]
                    .level_steps
                    .push((0.55 * last_lvl * ratio * taper).clamp(0.0, 2.5));
            }
        }
    }

    // Extract supported simultaneous second plucked string (`string_id = Some(1)`) on clean
    // `PluckedAcoustic` dyads/chords when an unshared non-harmonic fundamental carries >= 2
    // prominent unshared harmonics, strictly rejecting all overtones/subharmonics (`k = 1..=16`).
    if is_plucked_acoustic {
        let pad_bins = (NFFT / WIN).max(2);
        let local_harm_amp_prom = |frame_i: usize, target_hz: f64| -> (f64, f64) {
            let sp = &frame_specs[frame_i];
            let bin = ((target_hz / df).round() as usize).clamp(2, max_bin - 1);
            let peak = sp[bin - 1..=bin + 1].iter().copied().fold(0.0, f64::max);
            let guard = (2 * pad_bins).max(4);
            let span = (4 * pad_bins).max(16);
            let side_med = |lo: usize, hi: usize| -> Option<f64> {
                if lo >= hi {
                    return None;
                }
                let mut v = sp[lo..hi].to_vec();
                v.sort_by(f64::total_cmp);
                Some(v[v.len() / 2])
            };
            let left = side_med(bin.saturating_sub(span).max(1), bin.saturating_sub(guard));
            let right = side_med(
                (bin + guard + 1).min(max_bin),
                (bin + span + 1).min(max_bin + 1),
            );
            let fl = match (left, right) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => 1e-12,
            }
            .max(1e-12);
            (peak, peak / fl)
        };
        let mut fv = vec![0.0_f64; frame_count];
        let mut fv_ratio = vec![0.0_f64; frame_count];
        let mut prev_fv: Option<f64> = None;
        for fi in 0..frame_count {
            let f_prim = f[fi];
            if f_prim <= 0.0 || levels[fi] < silence_floor * 2.0 {
                prev_fv = None;
                continue;
            }
            let mut prim_pw = 0.0_f64;
            for k in 1..=6usize {
                let fk = k as f64 * f_prim;
                if fk >= max_eval_hz {
                    break;
                }
                let (a, _) = local_harm_amp_prom(fi, fk);
                prim_pw += a * a;
            }
            if prim_pw <= 1e-12 {
                prev_fv = None;
                continue;
            }
            let mut cand_hzs: Vec<f64> = frame_hyps[fi]
                .iter()
                .filter(|h| {
                    h.score >= 0.30
                        || (h.score >= 0.20
                            && h.harmonic_count >= 3
                            && h.explained_fraction >= 0.18
                            && h.odd_harmonic_ratio >= 0.55)
                })
                .map(|h| h.hz)
                .collect();
            if let Some(pfv) = prev_fv {
                if cand_hzs.iter().all(|&c| cents_diff(c, pfv).abs() > 35.0) {
                    cand_hzs.push(pfv);
                }
            }
            let mut best_sec: Option<(f64, f64, f64)> = None;
            for cand in cand_hzs {
                if !(MIN_F0..=MAX_F0).contains(&cand) {
                    continue;
                }
                let harmonically_related = (1..=16usize).any(|k| {
                    let kf = k as f64;
                    let over_hi = 105.0 + 3.5 * kf;
                    let over_cents = cents_diff(cand, f_prim * kf);
                    let sub_cents = cents_diff(cand * kf, f_prim);
                    (-95.0..=over_hi).contains(&over_cents)
                        || (-over_hi..=95.0).contains(&sub_cents)
                });
                if harmonically_related {
                    continue;
                }
                let (h1_amp, h1_prom) = local_harm_amp_prom(fi, cand);
                let h1_unshared = (1..=16usize).all(|k| {
                    let fk = k as f64 * f_prim;
                    (cand - fk).abs() > (35.0_f64).max(fk * 0.032)
                });
                if !h1_unshared || h1_prom < 3.2 {
                    continue;
                }
                let mut unshared_count = 0usize;
                let mut unshared_pw = 0.0_f64;
                for m in 1..=6usize {
                    let fm = m as f64 * cand;
                    if fm >= max_eval_hz {
                        break;
                    }
                    let fm_unshared = (1..=16usize).all(|k| {
                        let fk = k as f64 * f_prim;
                        (fm - fk).abs() > (35.0_f64).max(fk * 0.032)
                    });
                    if fm_unshared {
                        let (a, prom) = local_harm_amp_prom(fi, fm);
                        if prom >= 3.8 && (m == 1 || a >= h1_amp * 0.20) {
                            unshared_count += 1;
                            unshared_pw += a * a;
                        }
                    }
                }
                let pw_ratio = unshared_pw / prim_pw;
                if (unshared_count >= 2 && pw_ratio >= 0.08)
                    || (unshared_count >= 1 && h1_prom >= 8.0 && pw_ratio >= 0.12)
                {
                    let cont_bonus = prev_fv
                        .map(|pfv| {
                            if cents_diff(cand, pfv).abs() <= 45.0 {
                                1.25
                            } else {
                                1.0
                            }
                        })
                        .unwrap_or(1.0);
                    let rank = pw_ratio * cont_bonus;
                    if best_sec.is_none_or(|(_, _, br)| rank > br) {
                        best_sec = Some((cand, pw_ratio.sqrt().clamp(0.15, 0.85), rank));
                    }
                }
            }
            if let Some((sec_hz, amp_ratio, _)) = best_sec {
                fv[fi] = sec_hz;
                fv_ratio[fi] = amp_ratio;
                prev_fv = Some(sec_hz);
            } else {
                prev_fv = None;
            }
        }
        let mut j2 = 0usize;
        while j2 < frame_count {
            if fv[j2] > 0.0 {
                j2 += 1;
                continue;
            }
            let a = j2;
            while j2 < frame_count && fv[j2] == 0.0 {
                j2 += 1;
            }
            let gap = j2 - a;
            if a > 0
                && j2 < frame_count
                && gap <= 6
                && (a..j2).all(|k| f[k] > 0.0)
                && cents_diff(fv[a - 1], fv[j2]).abs() < 55.0
            {
                for offset in 0..gap {
                    let frac = (offset + 1) as f64 / (gap + 1) as f64;
                    fv[a + offset] = fv[a - 1] + (fv[j2] - fv[a - 1]) * frac;
                    fv_ratio[a + offset] =
                        fv_ratio[a - 1] + (fv_ratio[j2] - fv_ratio[a - 1]) * frac;
                }
            }
        }
        let duration_s = input.len() as f64 / f64::from(rate);
        let mut added_secondary = false;
        let mut s_idx = 0usize;
        while s_idx < frame_count {
            if fv[s_idx] <= 0.0 {
                s_idx += 1;
                continue;
            }
            let run_a = s_idx;
            while s_idx < frame_count && fv[s_idx] > 0.0 {
                s_idx += 1;
            }
            let run_b = s_idx;
            if run_b - run_a < 16 {
                continue;
            }
            let mut sec_cuts = vec![run_a];
            for k in run_a + 2..run_b.saturating_sub(2) {
                let prev_cut = sec_cuts.last().copied().unwrap_or(run_a);
                let is_edge_trim =
                    (prev_cut == run_a && k < run_a + 6) || k > run_b.saturating_sub(6);
                if !is_edge_trim && k - prev_cut < 10 {
                    continue;
                }
                let lo_w = k.saturating_sub(5).max(prev_cut);
                let hi_w = (k + 5).min(run_b);
                if lo_w >= k || k >= hi_w {
                    continue;
                }
                let p_before = dsp::median(&fv[lo_w..k]);
                let p_after = dsp::median(&fv[k..hi_w]);
                if cents_diff(p_after, p_before).abs() > 85.0 {
                    sec_cuts.push(k);
                }
            }
            sec_cuts.push(run_b);
            for sec_bounds in sec_cuts.windows(2) {
                let (sa, sb) = (sec_bounds[0], sec_bounds[1]);
                if sb - sa < 12 {
                    continue;
                }
                let start_s = (sa as f64 * HOP_S).min(duration_s);
                let end_s = (sb as f64 * HOP_S).min(duration_s);
                if end_s <= start_s {
                    continue;
                }
                let sec_raw: Vec<f64> = (sa..sb)
                    .map(|k| raw_levels[k] * fv_ratio[k] / (1.0 + fv_ratio[k] * fv_ratio[k]).sqrt())
                    .collect();
                let mut l_sorted = sec_raw.clone();
                l_sorted.sort_by(f64::total_cmp);
                let accent = l_sorted[((l_sorted.len() - 1) * 73) / 100];
                let mut sec_note = Note {
                    string_id: Some(1),
                    re_picks: None,
                    start: start_s,
                    end: end_s,
                    hz: fv[sa..sb].to_vec(),
                    level_steps: vec![accent; sb - sa],
                    _accent: Some(accent),
                    shape: Shape::default(),
                };
                sec_note.level_steps = calibrate_source_struck_level_steps(
                    &sec_note,
                    &sec_raw,
                    rate,
                    HOP_S,
                    crate::studio_catalog::SourceRegenKind::PluckedAcoustic,
                );
                notes.push(sec_note);
                added_secondary = true;
            }
        }
        if added_secondary {
            for n in &mut notes {
                if n.string_id.is_none() {
                    n.string_id = Some(0);
                }
            }
            notes.sort_by(|a, b| {
                a.start
                    .total_cmp(&b.start)
                    .then_with(|| a.string_id.cmp(&b.string_id))
            });
        }
    }

    // Ensure dry output stays safely within unmastered editing headroom (< 0.85 peak).
    let mut perf = Performance {
        rate,
        samples: input.len(),
        hop_s: HOP_S,
        notes,
        frame_evidence,
        voice_track: None,
    };
    let check = match source_for_headroom {
        Some(src) if is_plucked_acoustic => perf.synthesize_dry_for_source(src)?,
        _ => perf.synthesize_dry()?,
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
