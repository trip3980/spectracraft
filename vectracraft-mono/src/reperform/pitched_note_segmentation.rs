// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Subharmonic blip smoothing, frame-evidence assembly, and mono note/repick segmentation
//! leaf spoke for `pitched_analyzer`.

use super::*;

pub(super) struct PitchedNoteSegmentationCtx<'a> {
    pub(super) rate: u32,
    pub(super) hop_s: f64,
    pub(super) input_samples_len: usize,
    pub(super) frame_count: usize,
    pub(super) silence_floor: f64,
    pub(super) source_for_headroom: Option<&'a crate::studio_catalog::SourceEntry>,
    pub(super) cancel: Option<&'a crate::app_jobs::CancellationToken>,
    pub(super) levels: &'a [f64],
    pub(super) edge_levels_10ms: &'a [f64],
    pub(super) raw_levels: &'a [f64],
    pub(super) status: &'a [EvidenceStatus],
    pub(super) frame_tonal: &'a [f64],
    pub(super) frame_hyps: &'a [Vec<PitchHypothesis>],
    pub(super) f: &'a mut [f64],
    pub(super) selected: &'a mut [Option<f64>],
}

pub(super) struct PitchedNoteSegmentationOutput {
    pub(super) notes: Vec<Note>,
    pub(super) frame_evidence: Vec<FrameEvidence>,
    pub(super) duration_s: f64,
    pub(super) source_sustained_kind: Option<crate::studio_catalog::SourceRegenKind>,
    pub(super) source_struck_kind: Option<crate::studio_catalog::SourceRegenKind>,
}

pub(super) fn smooth_contour_and_segment_pitched_notes(
    ctx: PitchedNoteSegmentationCtx<'_>,
) -> Result<PitchedNoteSegmentationOutput> {
    let PitchedNoteSegmentationCtx {
        rate,
        hop_s,
        input_samples_len,
        frame_count,
        silence_floor,
        source_for_headroom,
        cancel,
        levels,
        edge_levels_10ms,
        raw_levels,
        status,
        frame_tonal,
        frame_hyps,
        f,
        selected,
    } = ctx;

    let f_raw = f.to_vec();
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
        let f_snap = f.to_vec();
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
            time_s: i as f64 * hop_s,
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

    let duration_s = input_samples_len as f64 / f64::from(rate);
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
                            offset_s: (k - a) as f64 * hop_s,
                            strength,
                        });
                        last_strike = k;
                    }
                }
            }

            let start_s = (a as f64 * hop_s).min(duration_s);
            let end_s = (b as f64 * hop_s).min(duration_s);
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
                calibrate_source_struck_level_steps(&note, &raw_levels[a..b], rate, hop_s, kind)
            } else {
                calibrate_level_steps(&note, &raw_levels[a..b], rate, hop_s)
            };
            notes.push(note);
        }
    }

    Ok(PitchedNoteSegmentationOutput {
        notes,
        frame_evidence,
        duration_s,
        source_sustained_kind,
        source_struck_kind,
    })
}
