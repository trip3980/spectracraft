// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Guitar overlapping-ringing extension and simultaneous second-string polyphony spoke.
use super::*;

pub(super) struct GuitarPolyphonyCtx<'a> {
    pub(super) rate: u32,
    pub(super) hop_s: f64,
    pub(super) nfft: usize,
    pub(super) win: usize,
    pub(super) min_f0: f64,
    pub(super) max_f0: f64,
    pub(super) duration_s: f64,
    pub(super) is_plucked_acoustic: bool,
    pub(super) frame_count: usize,
    pub(super) max_eval_hz: f64,
    pub(super) df: f64,
    pub(super) max_bin: usize,
    pub(super) silence_floor: f64,
    pub(super) levels: &'a [f64],
    pub(super) raw_levels: &'a [f64],
    pub(super) frame_specs: &'a [Vec<f64>],
    pub(super) frame_hyps: &'a [Vec<PitchHypothesis>],
    pub(super) f: &'a [f64],
}

pub(super) fn extend_guitar_ringing_and_secondary_strings(
    notes: &mut Vec<Note>,
    ctx: GuitarPolyphonyCtx<'_>,
) {
    let GuitarPolyphonyCtx {
        rate,
        hop_s,
        nfft,
        win,
        min_f0,
        max_f0,
        duration_s,
        is_plucked_acoustic,
        frame_count,
        max_eval_hz,
        df,
        max_bin,
        silence_floor,
        levels,
        raw_levels,
        frame_specs,
        frame_hyps,
        f,
    } = ctx;
    #[allow(non_snake_case)]
    let (HOP_S, NFFT, WIN, MIN_F0, MAX_F0) = (hop_s, nfft, win, min_f0, max_f0);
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
            let _ = duration_s;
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
        let _ = duration_s;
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
            for n in notes.iter_mut() {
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
}
