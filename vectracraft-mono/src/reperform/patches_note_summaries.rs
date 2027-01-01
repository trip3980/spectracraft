// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Non-destructive note summary reporting (`summarize_notes*`) with voicing and dry-render
//! instruction overlays, peeled from `patches_and_interpretation.rs`.

use super::super::*;

impl Performance {
    /// Summarize all notes in this `Performance` packet with median/min/max Hz, peak level,
    /// additive re-picks, and overlapping uncertain-frame counts (`O(frames + notes log frames)`).
    pub fn summarize_notes(&self) -> Vec<NoteSummaryReport> {
        self.summarize_notes_with_instructions(None)
    }

    /// Summarize all notes with optional non-destructive [`DryRenderInstructions`] overlaid (`A03`, `A13`).
    pub fn summarize_notes_with_instructions(
        &self,
        instructions: Option<&DryRenderInstructions>,
    ) -> Vec<NoteSummaryReport> {
        self.summarize_notes_with_context(&VoicingControls::default(), instructions)
    }

    /// Summarize all notes with both [`VoicingControls`] (`A0`/`A1` + `Note Consistency`) and
    /// [`DryRenderInstructions`] (`NoteEditPatch` manual overrides) overlaid non-destructively.
    pub fn summarize_notes_with_context(
        &self,
        voicing: &VoicingControls,
        instructions: Option<&DryRenderInstructions>,
    ) -> Vec<NoteSummaryReport> {
        let mut uncertain_times: Vec<f64> = self
            .frame_evidence
            .iter()
            .filter_map(|f| {
                (f.status == EvidenceStatus::Uncertain && f.time_s.is_finite()).then_some(f.time_s)
            })
            .collect();
        uncertain_times.sort_by(f64::total_cmp);
        let max_nyquist_hz = (f64::from(self.rate) * 0.48).max(400.0);
        let interp_diag = self.evaluate_pitch_interpretation(voicing, instructions);
        let ctx_shifts = &interp_diag.total_shifts_cents;

        self.notes
            .iter()
            .enumerate()
            .map(|(index, note)| {
                let patch_opt = instructions
                    .and_then(|instr| instr.note_patches.iter().find(|p| p.index == index));
                let muted = patch_opt.and_then(|p| p.muted).unwrap_or(false);
                let level_scale = if muted {
                    0.0
                } else {
                    patch_opt
                        .and_then(|p| p.level_scale)
                        .filter(|s| s.is_finite())
                        .map(|s| s.clamp(0.0, 2.0))
                        .unwrap_or(1.0)
                };
                let pitch_offset_cents = patch_opt
                    .and_then(|p| p.pitch_offset_cents)
                    .filter(|c| c.is_finite())
                    .map(|c| c.clamp(-2400.0, 2400.0))
                    .unwrap_or(0.0);
                let target_midi = patch_opt.and_then(|p| p.target_midi);
                let target_hz = patch_opt
                    .and_then(|p| p.target_hz)
                    .filter(|v| v.is_finite() && *v > 0.0);
                let explicit_target_hz = patch_opt
                    .and_then(NoteEditPatch::resolved_explicit_target_hz)
                    .filter(|v| v.is_finite() && *v > 0.0);
                let pitch_center_blend = patch_opt
                    .and_then(|p| p.pitch_center_blend)
                    .filter(|b| b.is_finite())
                    .map(|b| b.clamp(0.0, 1.0))
                    .unwrap_or(0.0);
                let damping_scale = patch_opt
                    .and_then(|p| p.damping_scale)
                    .filter(|d| d.is_finite())
                    .map(|d| d.clamp(0.25, 4.0))
                    .unwrap_or(1.0);

                let mut hzs: Vec<f64> = note
                    .hz
                    .iter()
                    .copied()
                    .filter(|x| x.is_finite() && *x > 0.0)
                    .collect();
                let mut sorted_base = hzs.clone();
                sorted_base.sort_by(f64::total_cmp);
                let base_med = if sorted_base.is_empty() {
                    0.0
                } else {
                    sorted_base[sorted_base.len() / 2]
                };
                if !note.shape.unpitched_transient && base_med > 0.0 {
                    let ctx_c = ctx_shifts.get(index).copied().unwrap_or(0.0);
                    if ctx_c.abs() > 1e-6 {
                        let ratio = 2.0_f64.powf(ctx_c / 1200.0);
                        for h in &mut hzs {
                            *h = (*h * ratio).clamp(20.0, max_nyquist_hz);
                        }
                    }
                    if let Some(thz) = explicit_target_hz {
                        let mut sorted_cur = hzs.clone();
                        sorted_cur.sort_by(f64::total_cmp);
                        let cur_med = sorted_cur[sorted_cur.len() / 2];
                        if cur_med > 0.0 {
                            let tr = thz.clamp(20.0, max_nyquist_hz) / cur_med;
                            for h in &mut hzs {
                                *h = (*h * tr).clamp(20.0, max_nyquist_hz);
                            }
                        }
                    }
                    if pitch_center_blend > 1e-6 {
                        let mut sorted_cur = hzs.clone();
                        sorted_cur.sort_by(f64::total_cmp);
                        let cur_med = sorted_cur[sorted_cur.len() / 2];
                        let p15 = sorted_cur[sorted_cur.len() / 7];
                        let p85 = sorted_cur[(sorted_cur.len() * 6) / 7];
                        let macro_span_cents = (1200.0 * (p85 / p15.max(1e-6)).log2()).abs();
                        if macro_span_cents > 115.0 && hzs.len() >= 5 {
                            let orig = hzs.clone();
                            for (k, h) in hzs.iter_mut().enumerate() {
                                let lo = k.saturating_sub(2);
                                let hi = (k + 2).min(orig.len() - 1);
                                let local_c =
                                    orig[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64;
                                *h = (local_c
                                    * (*h / local_c.max(1e-6))
                                        .powf(1.0 - pitch_center_blend * 0.65))
                                .clamp(20.0, max_nyquist_hz);
                            }
                        } else {
                            for h in &mut hzs {
                                *h = (cur_med
                                    * (*h / cur_med.max(1e-6)).powf(1.0 - pitch_center_blend))
                                .clamp(20.0, max_nyquist_hz);
                            }
                        }
                    }
                    if pitch_offset_cents.abs() > 1e-6 {
                        let ratio = 2.0_f64.powf(pitch_offset_cents / 1200.0);
                        for h in &mut hzs {
                            *h = (*h * ratio).clamp(20.0, max_nyquist_hz);
                        }
                    }
                    if let Some(vc) = patch_opt.and_then(|p| p.vector_curves.as_ref()) {
                        if vc.pitch_spine_hz.is_some() || vc.vibrato_micro_scale.is_some() {
                            if let Some(orig_decomp) =
                                vx_reperform::vector_bezier::decompose_note_pitch_spine(
                                    &hzs, note.start, self.hop_s, 5,
                                )
                            {
                                let v_scale_raw = vc.vibrato_micro_scale.unwrap_or(1.0);
                                let v_scale = if v_scale_raw.is_finite() {
                                    v_scale_raw.clamp(-1.0, 2.0)
                                } else {
                                    1.0
                                };
                                let active_spine =
                                    vc.pitch_spine_hz.as_ref().unwrap_or(&orig_decomp.spine_hz);
                                let res_len = orig_decomp.micro_residual_cents.len();
                                for (k, hz_slot) in hzs.iter_mut().enumerate() {
                                    let tk = note.start + (k as f64) * self.hop_s;
                                    let raw_spine = active_spine.eval_at(tk);
                                    let spine_val = if raw_spine.is_finite() {
                                        raw_spine.max(20.0)
                                    } else {
                                        *hz_slot
                                    };
                                    let res_cents = if res_len == 0 || v_scale.abs() <= 1.0e-9 {
                                        0.0
                                    } else {
                                        let pos = ((tk - orig_decomp.note_start_s)
                                            / orig_decomp.hop_s.max(1.0e-6))
                                        .max(0.0);
                                        let i0 = (pos.floor() as usize).min(res_len - 1);
                                        let i1 = (i0 + 1).min(res_len - 1);
                                        let frac = (pos - (i0 as f64)).clamp(0.0, 1.0);
                                        (1.0 - frac) * orig_decomp.micro_residual_cents[i0]
                                            + frac * orig_decomp.micro_residual_cents[i1]
                                    };
                                    let candidate_hz =
                                        spine_val * 2.0_f64.powf((v_scale * res_cents) / 1200.0);
                                    if candidate_hz.is_finite() {
                                        *hz_slot = candidate_hz.clamp(20.0, max_nyquist_hz);
                                    }
                                }
                            }
                        }
                    }
                    hzs.sort_by(f64::total_cmp);
                }
                let mut eff_end = note.end;
                let mut eff_frames = hzs.len();
                if let Some(vc) = patch_opt.and_then(|p| p.vector_curves.as_ref()) {
                    if let Some(ext_s) = vc
                        .tail_heal_extension_s
                        .filter(|&e| e.is_finite() && e > 1.0e-4)
                    {
                        let max_duration_s = (self.rate as usize).saturating_mul(90) as f64
                            / f64::from(self.rate.max(1));
                        let remaining_s = (max_duration_s - eff_end).max(0.0);
                        let capped_ext_s = ext_s.min(remaining_s);
                        if self.hop_s.is_finite()
                            && self.hop_s > 0.0
                            && !muted
                            && capped_ext_s >= self.hop_s
                        {
                            let extra_hops = ((capped_ext_s / self.hop_s).round() as usize)
                                .min((remaining_s / self.hop_s).floor() as usize)
                                .min(1000);
                            if extra_hops > 0 {
                                eff_end = (eff_end + (extra_hops as f64) * self.hop_s)
                                    .min(max_duration_s);
                                if !hzs.is_empty() {
                                    eff_frames += extra_hops;
                                }
                            }
                        }
                    }
                }
                let median_hz = if hzs.is_empty() {
                    0.0
                } else {
                    hzs[hzs.len() / 2]
                };
                let min_hz = hzs.first().copied().unwrap_or(0.0);
                let max_hz = hzs.last().copied().unwrap_or(0.0);
                let bloom_curve = patch_opt
                    .and_then(|p| p.vector_curves.as_ref())
                    .and_then(|vc| vc.timbre_bloom_gain_db.as_ref());
                let n_steps = note.level_steps.len();
                let apply_damp_tilt = !muted && n_steps >= 3 && (damping_scale - 1.0).abs() > 1e-6;
                let peak_level = if muted {
                    0.0
                } else {
                    note.level_steps
                        .iter()
                        .enumerate()
                        .filter_map(|(k, &x)| {
                            if !x.is_finite() {
                                return None;
                            }
                            let mut lv = (x * level_scale).clamp(0.0, 3.85);
                            if apply_damp_tilt {
                                let frac = k as f64 / (n_steps - 1) as f64;
                                let env_tilt =
                                    (1.0 - (damping_scale - 1.0) * 0.28 * frac).clamp(0.18, 1.55);
                                lv = (lv * env_tilt).clamp(0.0, 3.85);
                            }
                            if let Some(bc) = bloom_curve {
                                let tk = note.start + (k as f64) * self.hop_s;
                                let raw_db = bc.eval_at(tk);
                                let db = if raw_db.is_finite() {
                                    raw_db.clamp(-24.0, 18.0)
                                } else {
                                    0.0
                                };
                                let bloom_gain = 10.0_f64.powf(db / 20.0);
                                lv = (lv * bloom_gain).clamp(0.0, 3.85);
                            }
                            Some(lv)
                        })
                        .fold(0.0_f64, f64::max)
                };

                let dur = (eff_end - note.start).max(0.0);
                let re_picks = if let Some(patch) = patch_opt {
                    if let Some(ref list) = patch.re_picks {
                        let mut strikes: Vec<Strike> = list
                            .iter()
                            .take(64)
                            .filter(|s| {
                                s.offset_s.is_finite()
                                    && s.strength.is_finite()
                                    && s.offset_s >= 0.0
                                    && s.offset_s < dur
                                    && s.strength >= 0.0
                                    && s.strength <= 1.5
                            })
                            .map(|s| Strike {
                                offset_s: s.offset_s,
                                strength: s.strength,
                            })
                            .collect();
                        strikes.sort_by(|a, b| a.offset_s.total_cmp(&b.offset_s));
                        strikes
                    } else if let Some(rp) = patch.repick {
                        if rp.offset_s.is_finite()
                            && rp.strength.is_finite()
                            && rp.offset_s >= 0.0
                            && rp.offset_s < dur
                            && rp.strength >= 0.0
                            && rp.strength <= 1.5
                        {
                            vec![Strike {
                                offset_s: rp.offset_s,
                                strength: rp.strength,
                            }]
                        } else {
                            Vec::new()
                        }
                    } else {
                        note.re_picks.clone().unwrap_or_default()
                    }
                } else {
                    note.re_picks.clone().unwrap_or_default()
                };

                let lo_idx = uncertain_times.partition_point(|&t| t < note.start);
                let hi_idx = uncertain_times.partition_point(|&t| t <= note.end);
                let uncertain_overlap_count = hi_idx.saturating_sub(lo_idx);
                let auto_placement_cents = if note.shape.unpitched_transient || base_med <= 0.0 {
                    0.0
                } else {
                    ctx_shifts.get(index).copied().unwrap_or(0.0)
                };
                let consistency_shift_cents = if note.shape.unpitched_transient || base_med <= 0.0 {
                    0.0
                } else {
                    interp_diag
                        .consistency_shifts_cents
                        .get(index)
                        .copied()
                        .unwrap_or(0.0)
                };
                let interpretation_skip_reason =
                    interp_diag.skip_reasons.get(index).and_then(Option::clone);
                let chord_member_indices = self.overlapping_chord_notes(index);

                NoteSummaryReport {
                    index,
                    string_id: note.string_id,
                    start: note.start,
                    end: eff_end,
                    duration_s: dur,
                    median_hz,
                    min_hz,
                    max_hz,
                    peak_level,
                    re_picks,
                    frames: eff_frames,
                    uncertain_overlap_count,
                    level_scale,
                    pitch_offset_cents,
                    target_midi,
                    target_hz,
                    pitch_center_blend,
                    damping_scale,
                    muted,
                    auto_placement_cents,
                    consistency_shift_cents,
                    interpretation_skip_reason,
                    chord_member_indices,
                }
            })
            .collect()
    }
}
