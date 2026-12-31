// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Frame-level pitch classification, micro-dropout bridging, and wide-window boundary recovery spoke.
use super::pitched_analyzer::PitchedAnalyzerConfig;
use super::*;

pub(super) struct PitchedClassificationCtx<'a> {
    pub(super) cfg: &'a PitchedAnalyzerConfig,
    pub(super) hop_s: f64,
    pub(super) hop_ds: usize,
    pub(super) win: usize,
    pub(super) nfft: usize,
    pub(super) frame_count: usize,
    pub(super) max_eval_hz: f64,
    pub(super) df: f64,
    pub(super) max_bin: usize,
    pub(super) max_level: f64,
    pub(super) is_sustained_family: bool,
    pub(super) silence_floor: f64,
    pub(super) supports_dyad_voice: bool,
    pub(super) supports_triad_hold: bool,
    pub(super) poly_hold_frames: usize,
    pub(super) levels: &'a [f64],
    pub(super) edge_levels_10ms: &'a [f64],
    pub(super) frame_specs: &'a [Vec<f32>],
    pub(super) frame_hyps: &'a [Vec<PitchHypothesis>],
    pub(super) frame_tonal: &'a mut [f64],
    pub(super) frame_peak_hz: &'a [f64],
    pub(super) cancel: Option<&'a crate::app_jobs::CancellationToken>,
}

pub(super) struct PitchedClassificationOutput {
    pub(super) status: Vec<EvidenceStatus>,
    pub(super) selected: Vec<Option<f64>>,
    pub(super) f: Vec<f64>,
}

pub(super) fn classify_and_refine_pitched_frames(
    ctx: PitchedClassificationCtx<'_>,
) -> Result<PitchedClassificationOutput> {
    let PitchedClassificationCtx {
        cfg,
        hop_s,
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
        levels,
        edge_levels_10ms,
        frame_specs,
        frame_hyps,
        frame_tonal,
        frame_peak_hz,
        cancel,
    } = ctx;
    #[allow(non_snake_case)]
    let HOP_S = hop_s;
    let _ = (hop_ds, nfft, cancel);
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

    Ok(PitchedClassificationOutput {
        status,
        selected,
        f,
    })
}
