// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Note-patch editing, contextual pitch interpretation, and packet validation spokes.
use super::*;

impl Performance {
    /// Apply bounded note-level `level_scale` and `re_picks` surgical patches directly to a typed
    /// `Performance` packet and re-validate the source-free contract.
    /// Note: interactive `AppSession` workflows keep `Performance` immutable via
    /// [`DryRenderInstructions`]; this mutating helper serves direct CLI/IPC `render-cues` callers
    /// and internal temporary synthesis clones.
    pub fn apply_note_patches(&mut self, patches: &[NoteEditPatch]) -> Result<()> {
        for patch in patches {
            validate_note_patch_against_notes(
                &self.notes,
                self.rate,
                self.voice_track.is_some(),
                patch,
            )?;
        }
        let is_voice = self.voice_track.is_some();
        let max_nyquist_hz = (f64::from(self.rate) * 0.48).max(400.0);
        let mut min_required_samples = self.samples;
        for patch in patches {
            let note = &mut self.notes[patch.index];
            let note_start = note.start;
            let note_end = note.end;
            let is_muted = patch.muted.unwrap_or(false);
            let raw_scale = if is_muted {
                Some(0.0)
            } else {
                patch.level_scale
            };
            let mut applied_scale: Option<f64> = None;
            if let Some(rs) = raw_scale {
                let scale = rs.clamp(0.0, 2.0);
                applied_scale = Some(scale);
                if (scale - 1.0).abs() > 1e-6 {
                    for lv in &mut note.level_steps {
                        if lv.is_finite() {
                            *lv = (*lv * scale).clamp(0.0, 3.85);
                        }
                    }
                }
            }

            if !note.shape.unpitched_transient && !note.hz.is_empty() {
                if let Some(target_hz_raw) = patch.resolved_explicit_target_hz() {
                    let target_hz = target_hz_raw.clamp(20.0, max_nyquist_hz);
                    let mut sorted: Vec<f64> = note
                        .hz
                        .iter()
                        .copied()
                        .filter(|v| v.is_finite() && *v > 0.0)
                        .collect();
                    sorted.sort_by(f64::total_cmp);
                    if !sorted.is_empty() {
                        let base_med = sorted[sorted.len() / 2];
                        if base_med > 0.0 {
                            let target_ratio = target_hz / base_med;
                            for hz in &mut note.hz {
                                if hz.is_finite() && *hz > 0.0 {
                                    *hz = (*hz * target_ratio).clamp(20.0, max_nyquist_hz);
                                }
                            }
                        }
                    }
                }
                if let Some(blend_raw) = patch.pitch_center_blend {
                    let blend = blend_raw.clamp(0.0, 1.0);
                    if blend > 1e-6 {
                        let mut sorted: Vec<f64> = note
                            .hz
                            .iter()
                            .copied()
                            .filter(|v| v.is_finite() && *v > 0.0)
                            .collect();
                        sorted.sort_by(f64::total_cmp);
                        if !sorted.is_empty() {
                            let med = sorted[sorted.len() / 2];
                            let p15 = sorted[sorted.len() / 7];
                            let p85 = sorted[(sorted.len() * 6) / 7];
                            let macro_span_cents = (1200.0 * (p85 / p15.max(1e-6)).log2()).abs();
                            // Preserve macroscopic bends/slides (> 115 cents) by blending locally
                            // around a 5-frame moving center when a note is an intentional slide/bend.
                            if macro_span_cents > 115.0 && note.hz.len() >= 5 {
                                let orig = note.hz.clone();
                                for (k, hz) in note.hz.iter_mut().enumerate() {
                                    if hz.is_finite() && *hz > 0.0 {
                                        let lo = k.saturating_sub(2);
                                        let hi = (k + 2).min(orig.len() - 1);
                                        let local_c = orig[lo..=hi].iter().sum::<f64>()
                                            / (hi - lo + 1) as f64;
                                        *hz = (local_c
                                            * (*hz / local_c.max(1e-6)).powf(1.0 - blend * 0.65))
                                        .clamp(20.0, max_nyquist_hz);
                                    }
                                }
                            } else {
                                for hz in &mut note.hz {
                                    if hz.is_finite() && *hz > 0.0 {
                                        *hz = (med * (*hz / med).powf(1.0 - blend))
                                            .clamp(20.0, max_nyquist_hz);
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(cents_raw) = patch.pitch_offset_cents {
                    let cents = cents_raw.clamp(-2400.0, 2400.0);
                    if cents.abs() > 1e-6 {
                        let ratio = 2.0_f64.powf(cents / 1200.0);
                        for hz in &mut note.hz {
                            if hz.is_finite() && *hz > 0.0 {
                                *hz = (*hz * ratio).clamp(20.0, max_nyquist_hz);
                            }
                        }
                    }
                }
            }

            if let Some(damp_raw) = patch.damping_scale {
                let damp = damp_raw.clamp(0.25, 4.0);
                if (damp - 1.0).abs() > 1e-6 {
                    for k in 1..20usize {
                        let h = k as f64;
                        let base_d = note
                            .shape
                            .decay_per_second
                            .get(&k)
                            .copied()
                            .unwrap_or_else(|| 0.65 + 0.35 * h.powf(0.82));
                        note.shape
                            .decay_per_second
                            .insert(k, (base_d * damp).clamp(0.02, 24.0));
                    }
                    let n_steps = note.level_steps.len();
                    if n_steps >= 3 && !is_muted {
                        for (idx_s, lv) in note.level_steps.iter_mut().enumerate() {
                            if lv.is_finite() {
                                let frac = idx_s as f64 / (n_steps - 1) as f64;
                                let env_tilt = (1.0 - (damp - 1.0) * 0.28 * frac).clamp(0.18, 1.55);
                                *lv = (*lv * env_tilt).clamp(0.0, 3.85);
                            }
                        }
                    }
                }
            }

            if let Some(ref vc) = patch.vector_curves {
                if !note.shape.unpitched_transient
                    && !note.hz.is_empty()
                    && (vc.pitch_spine_hz.is_some() || vc.vibrato_micro_scale.is_some())
                {
                    if let Some(orig_decomp) =
                        vc_reperform::vector_bezier::decompose_note_pitch_spine(
                            &note.hz, note_start, self.hop_s, 5,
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
                        for (k, hz_slot) in note.hz.iter_mut().enumerate() {
                            if !hz_slot.is_finite() || *hz_slot <= 0.0 {
                                continue;
                            }
                            let tk = note_start + (k as f64) * self.hop_s;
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
                if let Some(ref bloom_curve) = vc.timbre_bloom_gain_db {
                    if !is_muted {
                        for (k, lv) in note.level_steps.iter_mut().enumerate() {
                            if lv.is_finite() {
                                let tk = note_start + (k as f64) * self.hop_s;
                                let raw_gain = bloom_curve.eval_at(tk);
                                let gain_db = if raw_gain.is_finite() {
                                    raw_gain.clamp(-24.0, 18.0)
                                } else {
                                    0.0
                                };
                                let gain_lin = 10.0_f64.powf(gain_db / 20.0);
                                *lv = (*lv * gain_lin).clamp(0.0, 3.85);
                            }
                        }
                    }
                }
                if let Some(ref tilt_curve) = vc.harmonic_tilt_db_per_oct {
                    let mid_t = 0.5 * (note_start + note_end);
                    let raw_tilt = tilt_curve.eval_at(mid_t);
                    let tilt_db = if raw_tilt.is_finite() {
                        raw_tilt.clamp(-18.0, 18.0)
                    } else {
                        0.0
                    };
                    if tilt_db.abs() > 1.0e-6 {
                        for m in 2..20usize {
                            let base_w = note
                                .shape
                                .mode_weights
                                .get(&m)
                                .copied()
                                .filter(|v| v.is_finite())
                                .unwrap_or(1.0);
                            let octaves = (m as f64).log2();
                            let gain = 10.0_f64.powf((tilt_db * octaves) / 20.0);
                            note.shape
                                .mode_weights
                                .insert(m, (base_w * gain).clamp(0.0, 16.0));
                        }
                    }
                }
                if let Some(ext_s) = vc
                    .tail_heal_extension_s
                    .filter(|&e| e.is_finite() && e > 1.0e-4)
                {
                    let max_packet_samples = (self.rate as usize).saturating_mul(90);
                    let max_duration_s = max_packet_samples as f64 / f64::from(self.rate.max(1));
                    let remaining_s = (max_duration_s - note.end).max(0.0);
                    let capped_ext_s = ext_s.min(remaining_s);
                    if self.hop_s.is_finite()
                        && self.hop_s > 0.0
                        && !is_muted
                        && capped_ext_s >= self.hop_s
                    {
                        let max_extra_hops = (remaining_s / self.hop_s).floor() as usize;
                        let extra_hops = ((capped_ext_s / self.hop_s).round() as usize)
                            .min(max_extra_hops)
                            .min(1000);
                        if extra_hops > 0 {
                            let last_hz = note
                                .hz
                                .iter()
                                .rev()
                                .copied()
                                .find(|v| v.is_finite() && *v >= 20.0)
                                .unwrap_or(220.0);
                            let last_lv = note
                                .level_steps
                                .iter()
                                .rev()
                                .copied()
                                .find(|v| v.is_finite() && *v > 0.0)
                                .unwrap_or(0.0);
                            let has_hz = !note.hz.is_empty();
                            let has_lv = !note.level_steps.is_empty();
                            let base_end = note.end;
                            for step in 1..=extra_hops {
                                let frac = (step as f64) / (extra_hops as f64);
                                let t_ext = base_end + (step as f64) * self.hop_s;
                                if has_hz {
                                    let relax_cents = -4.0 * frac;
                                    let ext_hz = (last_hz * 2.0_f64.powf(relax_cents / 1200.0))
                                        .clamp(20.0, max_nyquist_hz);
                                    note.hz.push(ext_hz);
                                }
                                if has_lv {
                                    let fade = if let Some(ref tail_c) = vc.tail_heal_decay_db {
                                        let raw_td = tail_c.eval_at(t_ext);
                                        if raw_td.is_finite() {
                                            10.0_f64.powf(raw_td.clamp(-96.0, 6.0) / 20.0)
                                        } else {
                                            (1.0 - frac).powi(2)
                                        }
                                    } else {
                                        (1.0 - frac).powi(2)
                                    };
                                    note.level_steps.push((last_lv * fade).clamp(0.0, 3.85));
                                }
                            }
                            note.end =
                                (note.end + (extra_hops as f64) * self.hop_s).min(max_duration_s);
                            let needed = ((note.end * f64::from(self.rate)).ceil() as usize)
                                .min(max_packet_samples);
                            if needed > min_required_samples {
                                min_required_samples = needed;
                            }
                        }
                    }
                }
            }

            let dur = (note_end - note_start).max(0.0);
            let incoming: Option<Vec<RepickPatch>> = if let Some(ref list) = patch.re_picks {
                Some(list.clone())
            } else {
                patch.repick.map(|rp| vec![rp])
            };
            if let Some(list) = incoming {
                let mut clean: Vec<Strike> = list
                    .into_iter()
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
                clean.sort_by(|a, b| a.offset_s.total_cmp(&b.offset_s));
                note.re_picks = if clean.is_empty() { None } else { Some(clean) };
            }
            if is_voice {
                if let Some(track) = self.voice_track.as_mut() {
                    let lo = note_start - 1e-6;
                    let hi = note_end + 1e-6;
                    let explicit_target = patch
                        .resolved_explicit_target_hz()
                        .map(|h| h.clamp(20.0, max_nyquist_hz));
                    let pitch_ratio = patch
                        .pitch_offset_cents
                        .map(|c| 2.0_f64.powf(c.clamp(-2400.0, 2400.0) / 1200.0))
                        .unwrap_or(1.0);
                    let blend = patch.pitch_center_blend.unwrap_or(0.0).clamp(0.0, 1.0);
                    let damp = patch.damping_scale.unwrap_or(1.0).clamp(0.25, 4.0);
                    let mut note_f0s: Vec<f64> = if blend > 1e-6 || explicit_target.is_some() {
                        track
                            .frames
                            .iter()
                            .filter_map(|fr| {
                                let t = f64::from(fr.time_s);
                                (t >= lo && t <= hi)
                                    .then_some(fr.f0_hz.map(f64::from))
                                    .flatten()
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                    note_f0s.sort_by(f64::total_cmp);
                    let med_f0 = if note_f0s.is_empty() {
                        0.0
                    } else {
                        note_f0s[note_f0s.len() / 2]
                    };
                    let target_ratio = match explicit_target {
                        Some(thz) if med_f0 > 0.0 => thz / med_f0,
                        _ => 1.0,
                    };

                    for fr in &mut track.frames {
                        let t = f64::from(fr.time_s);
                        if t >= lo && t <= hi {
                            if let Some(scale) = applied_scale {
                                if (scale - 1.0).abs() > 1e-6 {
                                    let scaled =
                                        (f64::from(fr.rms) * scale).clamp(0.0, 3.85) as f32;
                                    if scaled <= 1e-7 {
                                        fr.rms = 0.0;
                                        fr.state = crate::voice_model::VoiceFrameState::Silence;
                                        fr.f0_hz = None;
                                        fr.voicing_confidence = 0.0;
                                        continue;
                                    } else {
                                        fr.rms = scaled;
                                    }
                                }
                            }
                            if (damp - 1.0).abs() > 1e-6 && dur > 1e-4 && fr.rms > 1e-7 {
                                let frac = ((t - note_start) / dur).clamp(0.0, 1.0);
                                let env_tilt = (1.0 - (damp - 1.0) * 0.28 * frac).clamp(0.18, 1.55);
                                fr.rms = (f64::from(fr.rms) * env_tilt).clamp(1e-6, 3.85) as f32;
                            }
                            if let Some(f0) = fr.f0_hz {
                                let mut f_val = f64::from(f0) * target_ratio;
                                let eff_med = med_f0 * target_ratio;
                                if blend > 1e-6 && eff_med > 0.0 {
                                    f_val = eff_med * (f_val / eff_med).powf(1.0 - blend);
                                }
                                if (pitch_ratio - 1.0).abs() > 1e-6 {
                                    f_val *= pitch_ratio;
                                }
                                fr.f0_hz = Some(f_val.clamp(
                                    crate::voice_model::SOLO_VOICE_MIN_F0_HZ * 0.82,
                                    max_nyquist_hz * 0.88,
                                ) as f32);
                            }
                        }
                    }
                }
            }
        }
        if min_required_samples > self.samples {
            self.samples = min_required_samples;
        }
        self.validate_source_free_packet()
    }

    /// Return sorted note indices (including `note_index`) that overlap `notes[note_index]` by
    /// `>= 25 ms` on pitched material, exposing simultaneous chord/dyad members on single-source
    /// polyphonic passages (guitar chords, double-stops, keyboard voicings).
    pub fn overlapping_chord_notes(&self, note_index: usize) -> Vec<usize> {
        let Some(anchor) = self.notes.get(note_index) else {
            return Vec::new();
        };
        if anchor.shape.unpitched_transient {
            return vec![note_index];
        }
        let min_overlap = (self.hop_s * 3.0).max(0.025);
        self.notes
            .iter()
            .enumerate()
            .filter_map(|(idx, cand)| {
                if cand.shape.unpitched_transient {
                    return None;
                }
                if idx == note_index {
                    return Some(idx);
                }
                let ov_start = anchor.start.max(cand.start);
                let ov_end = anchor.end.min(cand.end);
                (ov_end - ov_start >= min_overlap).then_some(idx)
            })
            .collect()
    }

    /// Compute derived per-note pitch shifts in cents for Automatic Pitch Placement (`A1`) and/or
    /// optional `Note Consistency` (`VECTRACRAFT_SPEC.md` §04) without mutating `self`.
    ///
    /// Invariants enforced:
    /// Detailed non-destructive diagnostics for `A1` Automatic Pitch Placement and `Profile B`
    /// Note Consistency (`Priority 5`), including inferred tuning, evidence-supported scale root
    /// suggestion, per-note shifts, and skipped-note feedback.
    pub fn evaluate_pitch_interpretation(
        &self,
        voicing: &VoicingControls,
        instructions: Option<&DryRenderInstructions>,
    ) -> PitchInterpretationDiagnostics {
        let n = self.notes.len();
        let cfg = voicing.pitch_interpretation.validated();
        let run_a1 = voicing.pitch_placement_mode == PitchPlacementMode::On;
        let run_consistency = cfg.note_consistency_enabled && cfg.note_consistency_strength > 1e-6;
        let mut diag = PitchInterpretationDiagnostics {
            total_shifts_cents: vec![0.0_f64; n],
            a1_shifts_cents: vec![0.0_f64; n],
            consistency_shifts_cents: vec![0.0_f64; n],
            skip_reasons: vec![None; n],
            inferred_tuning_cents: 0.0,
            suggested_scale_root_pc: None,
            placed_note_count: 0,
            consistency_adjusted_count: 0,
            skipped_uncertain_count: 0,
            skipped_bend_count: 0,
            skipped_manual_override_count: 0,
            skipped_deadband_count: 0,
        };
        if n == 0 {
            return diag;
        }

        struct NoteCtx {
            pitched: bool,
            muted: bool,
            manual_override: bool,
            med_hz: f64,
            macro_span_cents: f64,
            dur_s: f64,
            confidence: f64,
            uncertain_frac: f64,
        }

        let mut ctx = Vec::with_capacity(n);
        for (idx, note) in self.notes.iter().enumerate() {
            let patch_opt =
                instructions.and_then(|ins| ins.note_patches.iter().find(|p| p.index == idx));
            let muted = patch_opt.and_then(|p| p.muted).unwrap_or(false);
            let manual_override =
                muted || patch_opt.is_some_and(NoteEditPatch::has_authoritative_pitch_override);
            if note.shape.unpitched_transient || note.hz.is_empty() {
                ctx.push(NoteCtx {
                    pitched: false,
                    muted,
                    manual_override,
                    med_hz: 0.0,
                    macro_span_cents: 0.0,
                    dur_s: 0.0,
                    confidence: 0.0,
                    uncertain_frac: 1.0,
                });
                continue;
            }
            let mut sorted: Vec<f64> = note
                .hz
                .iter()
                .copied()
                .filter(|v| v.is_finite() && *v > 0.0)
                .collect();
            sorted.sort_by(f64::total_cmp);
            if sorted.is_empty() {
                ctx.push(NoteCtx {
                    pitched: false,
                    muted,
                    manual_override,
                    med_hz: 0.0,
                    macro_span_cents: 0.0,
                    dur_s: 0.0,
                    confidence: 0.0,
                    uncertain_frac: 1.0,
                });
                continue;
            }
            let med_hz = sorted[sorted.len() / 2];
            let p15 = sorted[sorted.len() / 7];
            let p85 = sorted[(sorted.len() * 6) / 7];
            let macro_span_cents = (1200.0 * (p85 / p15.max(1e-6)).log2()).abs();
            let dur_s = (note.end - note.start).max(self.hop_s);

            let (confidence, uncertain_frac) = if !self.frame_evidence.is_empty() {
                let mut total_fe = 0usize;
                let mut supp_fe = 0usize;
                let mut unc_fe = 0usize;
                let mut tonal_sum = 0.0_f64;
                for fe in &self.frame_evidence {
                    if fe.time_s >= note.start - 1e-6 && fe.time_s <= note.end + 1e-6 {
                        total_fe += 1;
                        match fe.status {
                            EvidenceStatus::Supported => {
                                supp_fe += 1;
                                tonal_sum += fe.tonal_fraction.clamp(0.0, 1.0);
                            }
                            EvidenceStatus::Uncertain => unc_fe += 1,
                            EvidenceStatus::OutOfTarget | EvidenceStatus::Silence => {}
                        }
                    }
                }
                if total_fe > 0 {
                    let supp_ratio = supp_fe as f64 / total_fe as f64;
                    let mean_tonal = if supp_fe > 0 {
                        tonal_sum / supp_fe as f64
                    } else {
                        0.0
                    };
                    (
                        (0.55 * supp_ratio + 0.45 * mean_tonal).clamp(0.0, 1.0),
                        unc_fe as f64 / total_fe as f64,
                    )
                } else {
                    (0.75, 0.0)
                }
            } else {
                (0.75, 0.0)
            };

            ctx.push(NoteCtx {
                pitched: true,
                muted,
                manual_override,
                med_hz,
                macro_span_cents,
                dur_s,
                confidence,
                uncertain_frac,
            });
        }

        // Compute whole-track pitch-class histogram for evidence-supported root/scale suggestion.
        let base_a4 = cfg.reference_a4_hz;
        let mut raw_pc_weights = [0.0_f64; 12];
        let mut total_pc_weight = 0.0_f64;
        for c in &ctx {
            if c.pitched
                && c.uncertain_frac <= 0.45
                && c.macro_span_cents <= cfg.preserve_bend_slide_threshold_cents
            {
                let exact_m = 69.0 + 12.0 * (c.med_hz / base_a4).log2();
                let nearest = exact_m.round().clamp(12.0, 127.0) as usize;
                let w = c.dur_s * c.confidence.max(0.25);
                raw_pc_weights[nearest % 12] += w;
                total_pc_weight += w;
            }
        }
        if total_pc_weight >= 0.25 {
            const MAJOR_DEGREES: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
            let mut best_root = 0_u8;
            let mut best_in_scale = 0.0_f64;
            for root in 0..12_usize {
                let in_w: f64 = MAJOR_DEGREES
                    .iter()
                    .map(|&deg| raw_pc_weights[(root + deg) % 12])
                    .sum();
                if in_w > best_in_scale {
                    best_in_scale = in_w;
                    best_root = root as u8;
                }
            }
            if best_in_scale / total_pc_weight >= 0.70 {
                diag.suggested_scale_root_pc = Some(best_root);
            }
        }

        if !run_a1 && !run_consistency {
            return diag;
        }

        for (i, c) in ctx.iter().enumerate().take(n) {
            if !c.pitched {
                diag.skip_reasons[i] = Some("unpitched_transient".to_owned());
            } else if c.muted {
                diag.skipped_manual_override_count += 1;
                diag.skip_reasons[i] = Some("muted".to_owned());
            } else if c.manual_override {
                diag.skipped_manual_override_count += 1;
                diag.skip_reasons[i] = Some("manual_pitch_override".to_owned());
            } else if c.uncertain_frac > 0.45 {
                diag.skipped_uncertain_count += 1;
                diag.skip_reasons[i] = Some("high_frame_uncertainty".to_owned());
            } else if c.macro_span_cents > cfg.preserve_bend_slide_threshold_cents {
                diag.skipped_bend_count += 1;
                diag.skip_reasons[i] = Some("preserved_bend_or_slide".to_owned());
            }
        }

        if run_a1 {
            // Estimate whole-track concert tuning offset `[-35, +35]` cents relative to `cfg.reference_a4_hz`
            // and 12-pitch-class weights strictly from high-confidence, non-bend pitched notes.
            let mut tuning_samples: Vec<(f64, f64)> = Vec::new();
            for c in &ctx {
                if c.pitched
                    && c.confidence >= cfg.min_placement_confidence
                    && c.uncertain_frac <= 0.45
                    && c.macro_span_cents <= cfg.preserve_bend_slide_threshold_cents
                {
                    let exact_midi = 69.0 + 12.0 * (c.med_hz / base_a4).log2();
                    let nearest_midi = exact_midi.round();
                    if (12.0..=127.0).contains(&nearest_midi) {
                        let cents_dev = (exact_midi - nearest_midi) * 100.0;
                        if cents_dev.abs() <= 42.0 {
                            tuning_samples.push((cents_dev, c.dur_s * c.confidence));
                        }
                    }
                }
            }
            let track_tuning_cents = if !tuning_samples.is_empty() {
                tuning_samples.sort_by(|a, b| a.0.total_cmp(&b.0));
                let total_w: f64 = tuning_samples.iter().map(|s| s.1).sum();
                let mut acc = 0.0_f64;
                let mut med_c = 0.0_f64;
                for &(cent, w) in &tuning_samples {
                    acc += w;
                    if acc >= total_w * 0.5 {
                        med_c = cent;
                        break;
                    }
                }
                med_c.clamp(-35.0, 35.0)
            } else {
                0.0
            };
            diag.inferred_tuning_cents = track_tuning_cents;

            let ref_a4 = base_a4 * 2.0_f64.powf(track_tuning_cents / 1200.0);
            let mut pc_weights = [0.0_f64; 12];
            for c in &ctx {
                if c.pitched
                    && c.confidence >= cfg.min_placement_confidence
                    && c.uncertain_frac <= 0.45
                    && c.macro_span_cents <= cfg.preserve_bend_slide_threshold_cents
                {
                    let exact_midi = 69.0 + 12.0 * (c.med_hz / ref_a4).log2();
                    let nearest = exact_midi.round().clamp(12.0, 127.0) as usize;
                    pc_weights[nearest % 12] += c.dur_s * c.confidence;
                }
            }
            let max_pc_w = pc_weights.iter().copied().fold(0.0_f64, f64::max).max(1e-6);

            for i in 0..n {
                let c = &ctx[i];
                if !c.pitched
                    || c.manual_override
                    || c.uncertain_frac > 0.45
                    || c.macro_span_cents > cfg.preserve_bend_slide_threshold_cents
                {
                    continue;
                }
                if c.confidence < cfg.min_placement_confidence {
                    if !run_consistency {
                        diag.skip_reasons[i] = Some("below_confidence_threshold".to_owned());
                    }
                    continue;
                }
                let exact_midi = 69.0 + 12.0 * (c.med_hz / ref_a4).log2();
                let base_m = exact_midi.round().clamp(12.0, 127.0) as i32;
                let chord_peers = self.overlapping_chord_notes(i);

                let mut best_target_m = base_m;
                let mut best_score = f64::NEG_INFINITY;
                for cand_m in (base_m - 1)..=(base_m + 1) {
                    if !(12..=127).contains(&cand_m) {
                        continue;
                    }
                    let cand_hz = ref_a4 * 2.0_f64.powf(f64::from(cand_m - 69) / 12.0);
                    let delta_c = 1200.0 * (cand_hz / c.med_hz).log2();
                    if delta_c.abs() > cfg.max_placement_pull_cents {
                        continue;
                    }
                    // Primary evidence term: Gaussian proximity to measured pitch (sigma = 38 cents).
                    let prox = (-(delta_c / 38.0).powi(2)).exp();
                    let pc = (cand_m as usize) % 12;
                    let direct_pc = pc_weights[pc] / max_pc_w;
                    // Harmonic fifth/fourth/major-minor third support in whole-track pitch-class profile.
                    let tonal_rel = (0.40 * pc_weights[(pc + 5) % 12]
                        + 0.40 * pc_weights[(pc + 7) % 12]
                        + 0.25 * pc_weights[(pc + 3) % 12]
                        + 0.25 * pc_weights[(pc + 4) % 12]
                        + 0.25 * pc_weights[(pc + 8) % 12]
                        + 0.25 * pc_weights[(pc + 9) % 12])
                        / max_pc_w;

                    // Nearest-neighbor melodic step coherence with adjacent supported notes.
                    let mut neighbor_bonus = 0.0_f64;
                    for nb_idx in [i.checked_sub(1), (i + 1 < n).then_some(i + 1)]
                        .into_iter()
                        .flatten()
                    {
                        if ctx[nb_idx].pitched
                            && ctx[nb_idx].confidence >= cfg.min_placement_confidence
                        {
                            let nb_m =
                                (69.0 + 12.0 * (ctx[nb_idx].med_hz / ref_a4).log2()).round() as i32;
                            let step = (cand_m - nb_m).abs();
                            if matches!(step, 0 | 1 | 2 | 3 | 4 | 5 | 7 | 12) {
                                neighbor_bonus += 0.08;
                            }
                        }
                    }

                    // Simultaneous polyphonic chord interval coherence (`3, 4, 5, 7, 8, 9, 12` semitones).
                    let mut chord_bonus = 0.0_f64;
                    for &peer_idx in &chord_peers {
                        if peer_idx == i || !ctx[peer_idx].pitched {
                            continue;
                        }
                        let peer_m =
                            (69.0 + 12.0 * (ctx[peer_idx].med_hz / ref_a4).log2()).round() as i32;
                        let iv = (cand_m - peer_m).abs() % 12;
                        if matches!(iv, 3 | 4 | 5 | 7 | 8 | 9 | 0) && cand_m != peer_m {
                            chord_bonus += 0.16 * ctx[peer_idx].confidence;
                        } else if iv == 1 {
                            chord_bonus -= 0.10;
                        }
                    }

                    let score = 0.64 * prox
                        + 0.16 * direct_pc
                        + 0.08 * tonal_rel.min(1.0)
                        + neighbor_bonus
                        + chord_bonus;
                    if score > best_score {
                        best_score = score;
                        best_target_m = cand_m;
                    }
                }

                let target_hz = ref_a4 * 2.0_f64.powf(f64::from(best_target_m - 69) / 12.0);
                let raw_delta = 1200.0 * (target_hz / c.med_hz).log2();
                if raw_delta.abs() <= cfg.max_placement_pull_cents {
                    let conf_gain = ((c.confidence - cfg.min_placement_confidence)
                        / (1.0 - cfg.min_placement_confidence).max(0.05))
                    .clamp(0.45, 0.94);
                    let shift = (raw_delta * conf_gain)
                        .clamp(-cfg.max_placement_pull_cents, cfg.max_placement_pull_cents);
                    diag.a1_shifts_cents[i] = shift;
                    diag.total_shifts_cents[i] = shift;
                    if shift.abs() >= 1e-4 {
                        diag.placed_note_count += 1;
                    }
                } else if !run_consistency {
                    diag.skip_reasons[i] = Some("exceeds_max_placement_pull".to_owned());
                }
            }
        }

        if run_consistency {
            // Separate optional Note Consistency (`Profile B`, `VECTRACRAFT_SPEC.md` §04 & Priority 5):
            // - Adjustable `0..=100%` correction amount (`cfg.note_consistency_strength`).
            // - `Auto` (repeated-note phrase median), `Chromatic` (12-TET around `reference_a4_hz`),
            //   and `ManualScale` (allowed scale mask around `manual_scale_root_pc` & `reference_a4_hz`).
            // - Configurable deadband (`note_consistency_deadband_cents`, default `3.0c`) and
            //   conservative displacement limit (`note_consistency_max_cents`, default `35.0c`).
            let strength = cfg.note_consistency_strength.clamp(0.0, 1.0);
            let deadband = cfg.note_consistency_deadband_cents;
            let max_disp = cfg.note_consistency_max_cents;

            let apply_bounded_consistency =
                |raw_diff_c: f64, diag_ref: &mut PitchInterpretationDiagnostics, idx: usize| {
                    let abs_c = raw_diff_c.abs();
                    if abs_c <= deadband {
                        diag_ref.skipped_deadband_count += 1;
                        if diag_ref.a1_shifts_cents[idx].abs() < 1e-4 {
                            diag_ref.skip_reasons[idx] = Some("within_deadband".to_owned());
                        }
                        return;
                    }
                    let excess = abs_c - deadband;
                    let step = (excess * strength).min(max_disp).copysign(raw_diff_c);
                    diag_ref.consistency_shifts_cents[idx] = step;
                    diag_ref.total_shifts_cents[idx] =
                        (diag_ref.total_shifts_cents[idx] + step).clamp(-100.0, 100.0);
                    if step.abs() >= 1e-4 {
                        diag_ref.consistency_adjusted_count += 1;
                        diag_ref.skip_reasons[idx] = None;
                    }
                };

            match cfg.note_consistency_mode {
                NoteConsistencyTargetMode::Auto => {
                    let mut by_midi: BTreeMap<i32, Vec<(usize, f64, f64)>> = BTreeMap::new();
                    for (i, c) in ctx.iter().enumerate().take(n) {
                        if !c.pitched
                            || c.manual_override
                            || c.uncertain_frac > 0.45
                            || c.macro_span_cents > cfg.preserve_bend_slide_threshold_cents
                        {
                            continue;
                        }
                        let eff_hz = c.med_hz * 2.0_f64.powf(diag.total_shifts_cents[i] / 1200.0);
                        let bucket = (69.0 + 12.0 * (eff_hz / base_a4).log2()).round() as i32;
                        by_midi.entry(bucket).or_default().push((
                            i,
                            eff_hz,
                            c.dur_s * c.confidence.max(0.25),
                        ));
                    }
                    for (_, mut group) in by_midi {
                        if group.len() < 2 {
                            let idx = group[0].0;
                            if diag.a1_shifts_cents[idx].abs() < 1e-4
                                && diag.skip_reasons[idx].is_none()
                            {
                                diag.skip_reasons[idx] = Some("singleton_phrase_pitch".to_owned());
                            }
                            continue;
                        }
                        group.sort_by(|a, b| a.1.total_cmp(&b.1));
                        let tot_w: f64 = group.iter().map(|g| g.2).sum();
                        let mut acc = 0.0_f64;
                        let mut group_med = group[group.len() / 2].1;
                        for (k, &(_, hz, w)) in group.iter().enumerate() {
                            acc += w;
                            if (acc - tot_w * 0.5).abs() <= 1e-9 && k + 1 < group.len() {
                                group_med = (hz * group[k + 1].1).sqrt();
                                break;
                            }
                            if acc >= tot_w * 0.5 {
                                group_med = hz;
                                break;
                            }
                        }
                        for &(idx, eff_hz, _) in &group {
                            let diff_c = 1200.0 * (group_med / eff_hz).log2();
                            if diff_c.abs() <= max_disp + 12.0 {
                                apply_bounded_consistency(diff_c, &mut diag, idx);
                            } else if diag.a1_shifts_cents[idx].abs() < 1e-4 {
                                diag.skip_reasons[idx] =
                                    Some("exceeds_consistency_limit".to_owned());
                            }
                        }
                    }
                }
                NoteConsistencyTargetMode::Chromatic => {
                    for (i, c) in ctx.iter().enumerate().take(n) {
                        if !c.pitched
                            || c.manual_override
                            || c.uncertain_frac > 0.45
                            || c.macro_span_cents > cfg.preserve_bend_slide_threshold_cents
                        {
                            continue;
                        }
                        let eff_hz = c.med_hz * 2.0_f64.powf(diag.total_shifts_cents[i] / 1200.0);
                        let exact_m = 69.0 + 12.0 * (eff_hz / base_a4).log2();
                        let target_m = exact_m.round().clamp(12.0, 127.0);
                        let target_hz = base_a4 * 2.0_f64.powf((target_m - 69.0) / 12.0);
                        let diff_c = 1200.0 * (target_hz / eff_hz).log2();
                        if diff_c.abs() <= max_disp + 10.0 {
                            apply_bounded_consistency(diff_c, &mut diag, i);
                        } else if diag.a1_shifts_cents[i].abs() < 1e-4 {
                            diag.skip_reasons[i] = Some("exceeds_consistency_limit".to_owned());
                        }
                    }
                }
                NoteConsistencyTargetMode::ManualScale => {
                    let root = (cfg.manual_scale_root_pc % 12) as i32;
                    let raw_mask = cfg.manual_scale_mask & 0x0fff;
                    let mask = if raw_mask == 0 { 0x0fff } else { raw_mask };
                    for (i, c) in ctx.iter().enumerate().take(n) {
                        if !c.pitched
                            || c.manual_override
                            || c.uncertain_frac > 0.45
                            || c.macro_span_cents > cfg.preserve_bend_slide_threshold_cents
                        {
                            continue;
                        }
                        let eff_hz = c.med_hz * 2.0_f64.powf(diag.total_shifts_cents[i] / 1200.0);
                        let exact_m = 69.0 + 12.0 * (eff_hz / base_a4).log2();
                        let center_m = exact_m.round().clamp(12.0, 127.0) as i32;
                        let mut best_diff_c: Option<f64> = None;
                        for cand_m in (center_m - 2)..=(center_m + 2) {
                            if !(12..=127).contains(&cand_m) {
                                continue;
                            }
                            let rel_pc = (cand_m - root).rem_euclid(12) as u16;
                            if (mask & (1_u16 << rel_pc)) == 0 {
                                continue;
                            }
                            let cand_hz = base_a4 * 2.0_f64.powf(f64::from(cand_m - 69) / 12.0);
                            let dc = 1200.0 * (cand_hz / eff_hz).log2();
                            if best_diff_c.is_none_or(|prev| dc.abs() < prev.abs()) {
                                best_diff_c = Some(dc);
                            }
                        }
                        match best_diff_c {
                            Some(dc) if dc.abs() <= max_disp => {
                                apply_bounded_consistency(dc, &mut diag, i);
                            }
                            _ if diag.a1_shifts_cents[i].abs() < 1e-4 => {
                                diag.skip_reasons[i] =
                                    Some("outside_manual_scale_limit".to_owned());
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        diag
    }

    /// Compute non-destructive contextual pitch shifts in cents (`A0`/`A1` + `Note Consistency`).
    ///
    /// - `A0` (`PitchPlacementMode::Off` and `!note_consistency_enabled`) returns all `0.0` shifts.
    /// - Measured `Performance` and `EvidenceStatus::Uncertain` frames are never mutated or promoted.
    /// - Notes with authoritative manual pitch overrides (`target_hz`, `target_midi`, `pitch_offset_cents`,
    ///   or `muted`) receive `0.0` contextual shift so manual overrides remain authoritative in both `A0` and `A1`.
    /// - Expressive bends, slides, and portamento (`macro_span_cents > preserve_bend_slide_threshold_cents`)
    ///   receive `0.0` shift, and placed notes are shifted multiplicatively so internal vibrato is preserved.
    pub fn compute_contextual_pitch_shifts_cents(
        &self,
        voicing: &VoicingControls,
        instructions: Option<&DryRenderInstructions>,
    ) -> Vec<f64> {
        self.evaluate_pitch_interpretation(voicing, instructions)
            .total_shifts_cents
    }

    pub(super) fn apply_contextual_pitch_shifts_in_place(&mut self, shifts_cents: &[f64]) {
        if shifts_cents.iter().all(|c| c.abs() < 1e-6) {
            return;
        }
        let max_nyquist_hz = (f64::from(self.rate) * 0.48).max(400.0);
        for (idx, note) in self.notes.iter_mut().enumerate() {
            let shift = shifts_cents.get(idx).copied().unwrap_or(0.0);
            if shift.abs() < 1e-6 || note.shape.unpitched_transient || note.hz.is_empty() {
                continue;
            }
            let ratio = 2.0_f64.powf(shift / 1200.0);
            for hz in &mut note.hz {
                if hz.is_finite() && *hz > 0.0 {
                    *hz = (*hz * ratio).clamp(20.0, max_nyquist_hz);
                }
            }
        }
    }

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
                        .map(|s| s.clamp(0.0, 2.0))
                        .unwrap_or(1.0)
                };
                let pitch_offset_cents = patch_opt
                    .and_then(|p| p.pitch_offset_cents)
                    .map(|c| c.clamp(-2400.0, 2400.0))
                    .unwrap_or(0.0);
                let target_midi = patch_opt.and_then(|p| p.target_midi);
                let target_hz = patch_opt.and_then(|p| p.target_hz);
                let explicit_target_hz =
                    patch_opt.and_then(NoteEditPatch::resolved_explicit_target_hz);
                let pitch_center_blend = patch_opt
                    .and_then(|p| p.pitch_center_blend)
                    .map(|b| b.clamp(0.0, 1.0))
                    .unwrap_or(0.0);
                let damping_scale = patch_opt
                    .and_then(|p| p.damping_scale)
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
                                vc_reperform::vector_bezier::decompose_note_pitch_spine(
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
                let raw_peak = note
                    .level_steps
                    .iter()
                    .enumerate()
                    .filter_map(|(k, &x)| {
                        if !x.is_finite() {
                            return None;
                        }
                        let bloom_gain = if let Some(bc) = bloom_curve {
                            let tk = note.start + (k as f64) * self.hop_s;
                            let raw_db = bc.eval_at(tk);
                            let db = if raw_db.is_finite() {
                                raw_db.clamp(-24.0, 18.0)
                            } else {
                                0.0
                            };
                            10.0_f64.powf(db / 20.0)
                        } else {
                            1.0
                        };
                        Some(x * bloom_gain)
                    })
                    .fold(0.0_f64, f64::max);
                let peak_level = (raw_peak * level_scale).clamp(0.0, 3.85);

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
    /// Extract bounded transition/diagnostic frame evidence (25.0–26.0 s reference window when
    /// present, otherwise up to 120 uncertain/out-of-target or representative frames).
    pub fn transition_evidence(&self) -> Vec<FrameEvidence> {
        let in_window: Vec<FrameEvidence> = self
            .frame_evidence
            .iter()
            .filter(|f| (25.0..=26.0).contains(&f.time_s))
            .cloned()
            .collect();
        if !in_window.is_empty() {
            return in_window;
        }
        let interesting: Vec<FrameEvidence> = self
            .frame_evidence
            .iter()
            .filter(|f| {
                matches!(
                    f.status,
                    EvidenceStatus::Uncertain | EvidenceStatus::OutOfTarget
                )
            })
            .take(120)
            .cloned()
            .collect();
        if !interesting.is_empty() {
            interesting
        } else {
            self.frame_evidence.iter().take(120).cloned().collect()
        }
    }
    /// Deterministic SHA-256 digest of this immutable source-free evidence packet (`SC-LIB-005`).
    pub fn evidence_sha256(&self) -> Result<String> {
        let bytes = serde_json::to_vec(self)?;
        Ok(crate::digest::sha256(&bytes))
    }
    /// Validate that this `Performance` packet is bounded, finite, and strictly adheres to the
    /// source-free parameter contract before synthesis or serialization reuse (`SC-LIB-004`, `A06`).
    pub fn validate_source_free_packet(&self) -> Result<()> {
        if !valid_stage1_rate(self.rate)
            || self.samples == 0
            || self.samples > self.rate as usize * 90
            || !self.hop_s.is_finite()
            || !(0.001..=0.100).contains(&self.hop_s)
        {
            return Err("Invalid Performance rate, duration, or hop_s".into());
        }
        if self.notes.len() > 18_000 || self.frame_evidence.len() > 120_000 {
            return Err("Performance packet exceeds supported note/frame bounds".into());
        }
        let nyquist = f64::from(self.rate) * 0.5;
        let max_dur = self.samples as f64 / f64::from(self.rate) + 0.25;
        for (idx, note) in self.notes.iter().enumerate() {
            if !note.start.is_finite()
                || !note.end.is_finite()
                || note.start < 0.0
                || note.end <= note.start
                || note.end > max_dur
            {
                return Err(format!("Note {idx} has invalid timing bounds").into());
            }
            if note.hz.is_empty() || note.hz.len() > 90_000 {
                return Err(format!("Note {idx} has empty or excessive hz trajectory").into());
            }
            if note.level_steps.len() != note.hz.len() {
                return Err(format!(
                    "Note {idx} level_steps length ({}) does not match hz length ({})",
                    note.level_steps.len(),
                    note.hz.len()
                )
                .into());
            }
            if note
                .hz
                .iter()
                .any(|&h| !h.is_finite() || h <= 0.0 || h >= nyquist)
            {
                return Err(format!("Note {idx} has non-finite or out-of-range frequency").into());
            }
            if note
                .level_steps
                .iter()
                .any(|&l| !l.is_finite() || !(0.0..=10.0).contains(&l))
            {
                return Err(
                    format!("Note {idx} has non-finite or out-of-range level_steps").into(),
                );
            }
        }
        let mut prev_fe_time: Option<f64> = None;
        for (idx, fe) in self.frame_evidence.iter().enumerate() {
            if !fe.time_s.is_finite()
                || fe.time_s < 0.0
                || fe.time_s > max_dur + 0.25
                || !fe.level_rms.is_finite()
                || !(0.0..=10.0).contains(&fe.level_rms)
                || !fe.tonal_fraction.is_finite()
                || !(0.0..=1.0).contains(&fe.tonal_fraction)
            {
                return Err(format!("FrameEvidence {idx} has out-of-bounds fields").into());
            }
            if let Some(prev) = prev_fe_time {
                if fe.time_s < prev {
                    return Err(format!("FrameEvidence {idx} has non-monotonic time_s").into());
                }
            }
            prev_fe_time = Some(fe.time_s);
        }
        if let Some(track) = &self.voice_track {
            track.validate_source_free()?;
            if track.sample_rate != self.rate {
                return Err(format!(
                    "VoiceTrack sample_rate ({}) does not match Performance rate ({})",
                    track.sample_rate, self.rate
                )
                .into());
            }
            if track.original_frames != self.samples {
                return Err(format!(
                    "VoiceTrack original_frames ({}) does not match Performance samples ({})",
                    track.original_frames, self.samples
                )
                .into());
            }
            let track_hop_s = track.hop_samples as f64 / f64::from(track.sample_rate);
            if (track_hop_s - self.hop_s).abs() > 1e-6 {
                return Err(format!(
                    "VoiceTrack hop_s ({:.6}) does not match Performance hop_s ({:.6})",
                    track_hop_s, self.hop_s
                )
                .into());
            }
        }
        Ok(())
    }
    pub fn summary(&self) -> PerformanceSummary {
        let mut supported = 0;
        let mut uncertain = 0;
        let mut out_of_target = 0;
        let mut silence = 0;
        for f in &self.frame_evidence {
            match f.status {
                EvidenceStatus::Supported => supported += 1,
                EvidenceStatus::Uncertain => uncertain += 1,
                EvidenceStatus::OutOfTarget => out_of_target += 1,
                EvidenceStatus::Silence => silence += 1,
            }
        }
        let total_repicks = self
            .notes
            .iter()
            .filter_map(|n| n.re_picks.as_ref())
            .map(Vec::len)
            .sum();
        let overlapping_ring_notes = self
            .notes
            .windows(2)
            .filter(|pair| pair[0].end > pair[1].start + self.hop_s * 1.5)
            .count();
        PerformanceSummary {
            rate: self.rate,
            samples: self.samples,
            duration_s: self.samples as f64 / f64::from(self.rate.max(1)),
            hop_s: self.hop_s,
            note_count: self.notes.len(),
            total_repicks,
            overlapping_ring_notes,
            supported_frames: supported,
            uncertain_frames: uncertain,
            out_of_target_frames: out_of_target,
            silence_frames: silence,
        }
    }
}
