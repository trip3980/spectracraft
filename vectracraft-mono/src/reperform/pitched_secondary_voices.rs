// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Sustained tail extension and secondary polyphonic voice extraction for pitched analysis.
use super::*;

pub(super) struct PitchedTailAndPolyCtx<'a> {
    pub(super) rate: u32,
    pub(super) hop_s: f64,
    pub(super) duration_s: f64,
    pub(super) cfg: PitchedAnalyzerConfig,
    pub(super) nfft: usize,
    pub(super) win: usize,
    pub(super) df: f64,
    pub(super) max_bin: usize,
    pub(super) max_eval_hz: f64,
    pub(super) frame_count: usize,
    pub(super) silence_floor: f64,
    pub(super) supports_dyad_voice: bool,
    pub(super) max_poly_voices: usize,
    pub(super) poly_hold_frames: usize,
    pub(super) source_sustained_kind: Option<crate::studio_catalog::SourceRegenKind>,
    pub(super) source_struck_kind: Option<crate::studio_catalog::SourceRegenKind>,
    pub(super) f: &'a [f64],
    pub(super) levels: &'a [f64],
    pub(super) raw_levels: &'a [f64],
    pub(super) frame_specs: &'a [Vec<f32>],
    pub(super) frame_hyps: &'a [Vec<PitchHypothesis>],
    pub(super) cancel: Option<&'a crate::app_jobs::CancellationToken>,
}

pub(super) fn extend_pitched_tails_and_extract_poly_voices(
    notes: &mut Vec<Note>,
    ctx: PitchedTailAndPolyCtx<'_>,
) -> Result<()> {
    let PitchedTailAndPolyCtx {
        rate,
        hop_s: _,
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
        f,
        levels,
        raw_levels,
        frame_specs,
        frame_hyps,
        cancel,
    } = ctx;
    let note_len = notes.len();
    let pad_bins = (nfft / win).max(2);
    let local_harm_amp_prom = |frame_i: usize, target_hz: f64| -> (f64, f64) {
        let sp = &frame_specs[frame_i];
        let bin = ((target_hz / df).round() as usize).clamp(2, max_bin - 1);
        let peak = sp[bin - 1..=bin + 1]
            .iter()
            .map(|&v| f64::from(v))
            .fold(0.0, f64::max);
        let guard = (2 * pad_bins).max(4);
        let span = (4 * pad_bins).max(16);
        let side_med = |lo: usize, hi: usize| -> Option<f64> {
            if lo >= hi {
                return None;
            }
            let mut v: Vec<f64> = sp[lo..hi].iter().map(|&x| f64::from(x)).collect();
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

    for idx in 0..note_len.saturating_sub(1) {
        if idx.is_multiple_of(8)
            && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
        {
            return Err("Pitched cue analysis cancelled".into());
        }
        let prev_end_f = (notes[idx].end / ctx.hop_s).round() as usize;
        let next_start_f = (notes[idx + 1].start / ctx.hop_s).round() as usize;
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
        let overall_next_hz = dsp::median(&notes[idx + 1].hz);
        if cents_diff(prev_hz, next_hz).abs() < 110.0
            || cents_diff(prev_hz, overall_next_hz).abs() < 110.0
        {
            continue;
        }
        let probe_harmonics: Vec<usize> = (1..=5)
            .filter(|&h| {
                let fh = h as f64 * prev_hz;
                fh < max_eval_hz && (1..=10).all(|k| (fh - k as f64 * next_hz).abs() > 32.0)
            })
            .collect();
        if probe_harmonics.is_empty() {
            continue;
        }
        let ref_frame = prev_end_f.saturating_sub(6).min(frame_count - 1);
        let ref_amp: f64 = probe_harmonics
            .iter()
            .map(|&h| local_harm_amp_prom(ref_frame, h as f64 * prev_hz).0)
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
            // Never extend in unison over a frame where the primary track returned to `prev_hz`.
            if f[fi] > 0.0 && cents_diff(f[fi], prev_hz).abs() < 90.0 {
                break;
            }
            let mut amp_sum = 0.0;
            let mut supported_h = 0usize;
            for &h in &probe_harmonics {
                let (a, prom) = local_harm_amp_prom(fi, h as f64 * prev_hz);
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
                ext_ratios.push(ext_ratios.last().copied().unwrap_or(0.0) * 0.55);
            }
        }
        while ext_ratios.last().is_some_and(|&r| r < 0.12) {
            ext_ratios.pop();
        }
        if ext_ratios.len() >= 6 {
            let tail_lo = notes[idx].level_steps.len().saturating_sub(4);
            let last_lvl = dsp::median(&notes[idx].level_steps[tail_lo..]);
            let ext_len = ext_ratios.len();
            notes[idx].end = (notes[idx].end + ext_len as f64 * ctx.hop_s).min(duration_s);
            for (step, ratio) in ext_ratios.into_iter().enumerate() {
                let taper = ((ext_len - step) as f64 / 4.0).clamp(0.0, 1.0);
                notes[idx].hz.push(prev_hz);
                notes[idx]
                    .level_steps
                    .push((0.55 * last_lvl * ratio * taper).clamp(0.0, 2.5));
            }
        }
    }

    // Extract supported simultaneous double-stop / chord secondary voices (`string_id = Some(1..)`)
    // on polyphonic-capable single-source capabilities, strictly rejecting harmonic/inharmonic
    // overtones and subharmonics of all already-claimed active fundamentals.
    if supports_dyad_voice {
        let mut claimed_voices: Vec<Vec<f64>> = vec![f.to_vec()];
        let mut added_secondary = false;
        for voice_idx in 1..max_poly_voices {
            let mut fv = vec![0.0_f64; frame_count];
            let mut fv_ratio = vec![0.0_f64; frame_count];
            let mut prev_fv: Option<f64> = None;
            for fi in 0..frame_count {
                if fi.is_multiple_of(64)
                    && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
                {
                    return Err("Pitched cue analysis cancelled".into());
                }
                let f_prim = claimed_voices[0][fi];
                if f_prim <= 0.0 || levels[fi] < silence_floor * 2.0 {
                    prev_fv = None;
                    continue;
                }
                let active_claimed: Vec<f64> = claimed_voices
                    .iter()
                    .filter_map(|tr| (tr[fi] > 0.0).then_some(tr[fi]))
                    .collect();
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
                // In a 2:3 perfect-fifth double-stop (e.g. A4=440 + E5=659.26 Hz) where the upper
                // voice wins primary selection, the upper voice's fundamental destructively cancels
                // monophonic autocorrelation at lag T_low = 1.5 * T_high, depressing the lower
                // voice's monophonic `h.score` into 0.22..0.29 despite strong independent spectral
                // comb and odd harmonics. Admit spectrally backed hypotheses (`score >= 0.20` with
                // >= 3 harmonics, >= 18% explained power, and >= 55% odd-harmonic ratio) into the
                // strict unshared-harmonic and overtone/subharmonic rejection pipeline below.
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
                    if !(cfg.min_f0..=cfg.max_f0).contains(&cand) {
                        continue;
                    }
                    // Reject unison, harmonics (including stiff-string stretched harmonics up to k=16),
                    // and subharmonics of every already-claimed voice in this frame.
                    let harmonically_related = active_claimed.iter().any(|&fc| {
                        (1..=16usize).any(|k| {
                            let kf = k as f64;
                            let over_hi = 105.0 + 3.5 * kf;
                            let over_cents = cents_diff(cand, fc * kf);
                            let sub_cents = cents_diff(cand * kf, fc);
                            (-95.0..=over_hi).contains(&over_cents)
                                || (-over_hi..=95.0).contains(&sub_cents)
                        })
                    });
                    if harmonically_related {
                        continue;
                    }
                    let (h1_amp, h1_prom) = local_harm_amp_prom(fi, cand);
                    let h1_unshared = active_claimed.iter().all(|&fc| {
                        (1..=16usize).all(|k| {
                            let fk = k as f64 * fc;
                            (cand - fk).abs() > (35.0_f64).max(fk * 0.032)
                        })
                    });
                    if !h1_unshared || h1_prom < 2.8 {
                        continue;
                    }
                    let mut unshared_count = 0usize;
                    let mut unshared_pw = 0.0_f64;
                    for m in 1..=6usize {
                        let fm = m as f64 * cand;
                        if fm >= max_eval_hz {
                            break;
                        }
                        let fm_unshared = active_claimed.iter().all(|&fc| {
                            (1..=16usize).all(|k| {
                                let fk = k as f64 * fc;
                                (fm - fk).abs() > (35.0_f64).max(fk * 0.032)
                            })
                        });
                        if fm_unshared {
                            let (a, prom) = local_harm_amp_prom(fi, fm);
                            if prom >= 3.6 && (m == 1 || a >= h1_amp * 0.22) {
                                unshared_count += 1;
                                unshared_pw += a * a;
                            }
                        }
                    }
                    let pw_ratio = unshared_pw / prim_pw;
                    let strong_independent_tone = (unshared_count >= 2 && pw_ratio >= 0.06)
                        || (unshared_count >= 1 && h1_prom >= 7.5 && pw_ratio >= 0.10);
                    if strong_independent_tone {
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
                    && (a..j2).all(|k| claimed_voices[0][k] > 0.0)
                    && ((gap <= 4 && cents_diff(fv[a - 1], fv[j2]).abs() < 65.0)
                        || (gap <= poly_hold_frames.min(6)
                            && cents_diff(fv[a - 1], fv[j2]).abs() < 55.0))
                {
                    for offset in 0..gap {
                        let frac = (offset + 1) as f64 / (gap + 1) as f64;
                        fv[a + offset] = fv[a - 1] + (fv[j2] - fv[a - 1]) * frac;
                        fv_ratio[a + offset] =
                            fv_ratio[a - 1] + (fv_ratio[j2] - fv_ratio[a - 1]) * frac;
                    }
                }
            }
            let mut s_idx = 0usize;
            let mut voice_emitted = false;
            while s_idx < frame_count {
                if fv[s_idx] <= 0.0 {
                    s_idx += 1;
                    continue;
                }
                let a = s_idx;
                while s_idx < frame_count && fv[s_idx] > 0.0 {
                    s_idx += 1;
                }
                let b = s_idx;
                let run_a = a;
                let run_b = b;
                if run_b - run_a < 14 {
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
                    let smoothed_sec: Vec<f64> = (sa..sb)
                        .map(|k| {
                            let w0 = k.saturating_sub(1).max(sa);
                            let w1 = (k + 2).min(sb);
                            dsp::median(&fv[w0..w1])
                        })
                        .collect();
                    let mean_rate = (0..smoothed_sec.len() - 1)
                        .map(|idx| {
                            cents_diff(smoothed_sec[idx + 1], smoothed_sec[idx]).abs() / ctx.hop_s
                        })
                        .sum::<f64>()
                        / (sb - sa - 1) as f64;
                    if mean_rate > 3500.0 {
                        continue;
                    }
                    let sec_raw: Vec<f64> = (sa..sb)
                        .map(|k| {
                            raw_levels[k] * fv_ratio[k] / (1.0 + fv_ratio[k] * fv_ratio[k]).sqrt()
                        })
                        .collect();
                    let mut l_sorted = sec_raw.clone();
                    l_sorted.sort_by(f64::total_cmp);
                    let accent = l_sorted[((l_sorted.len() - 1) * 73) / 100];
                    let start_s = (sa as f64 * ctx.hop_s).min(duration_s);
                    let end_s = (sb as f64 * ctx.hop_s).min(duration_s);
                    if end_s <= start_s {
                        continue;
                    }
                    let mut sec_note = Note {
                        string_id: Some(voice_idx),
                        re_picks: None,
                        start: start_s,
                        end: end_s,
                        hz: fv[sa..sb].to_vec(),
                        level_steps: vec![accent; sb - sa],
                        _accent: Some(accent),
                        shape: Shape::default(),
                    };
                    sec_note.level_steps = if let Some(kind) = source_sustained_kind {
                        calibrate_sustained_level_steps(&sec_note, &sec_raw, rate, kind)
                    } else if let Some(kind) = source_struck_kind {
                        calibrate_source_struck_level_steps(
                            &sec_note, &sec_raw, rate, ctx.hop_s, kind,
                        )
                    } else {
                        calibrate_level_steps(&sec_note, &sec_raw, rate, ctx.hop_s)
                    };
                    notes.push(sec_note);
                    added_secondary = true;
                    voice_emitted = true;
                }
            }
            if !voice_emitted {
                break;
            }
            claimed_voices.push(fv);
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
    Ok(())
}
