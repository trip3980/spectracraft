// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Typed note-edit patching spoke for `Performance`.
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
        let mut staged = self.clone();
        let is_voice = staged.voice_track.is_some();
        let max_nyquist_hz = (f64::from(staged.rate) * 0.48).max(400.0);
        let mut min_required_samples = staged.samples;
        for patch in patches {
            let note = &mut staged.notes[patch.index];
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
                        vx_reperform::vector_bezier::decompose_note_pitch_spine(
                            &note.hz,
                            note_start,
                            staged.hop_s,
                            5,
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
                            let tk = note_start + (k as f64) * staged.hop_s;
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
                                let tk = note_start + (k as f64) * staged.hop_s;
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
                    let max_packet_samples = (staged.rate as usize).saturating_mul(90);
                    let max_duration_s = max_packet_samples as f64 / f64::from(staged.rate.max(1));
                    let remaining_s = (max_duration_s - note.end).max(0.0);
                    let capped_ext_s = ext_s.min(remaining_s);
                    if staged.hop_s.is_finite()
                        && staged.hop_s > 0.0
                        && !is_muted
                        && capped_ext_s >= staged.hop_s
                    {
                        let max_extra_hops = (remaining_s / staged.hop_s).floor() as usize;
                        let extra_hops = ((capped_ext_s / staged.hop_s).round() as usize)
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
                                let t_ext = base_end + (step as f64) * staged.hop_s;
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
                                (note.end + (extra_hops as f64) * staged.hop_s).min(max_duration_s);
                            let needed = ((note.end * f64::from(staged.rate)).ceil() as usize)
                                .min(max_packet_samples);
                            if needed > min_required_samples {
                                min_required_samples = needed;
                            }
                        }
                    }
                }
            }

            let eff_note_end = note.end;
            let dur = (eff_note_end - note_start).max(0.0);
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
                if let Some(track) = staged.voice_track.as_mut() {
                    let lo = note_start - 1e-6;
                    let hi = eff_note_end + 1e-6;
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
        if min_required_samples > staged.samples {
            staged.samples = min_required_samples;
            if let Some(track) = staged.voice_track.as_mut() {
                track.original_frames = min_required_samples;
                let rate_f64 = f64::from(staged.rate.max(1));
                let new_expected = crate::voice_model::VoiceTrack::expected_frame_count(
                    min_required_samples,
                    track.hop_samples,
                );
                for (idx, fr) in track.frames.iter_mut().enumerate() {
                    let center = (idx * track.hop_samples).min(min_required_samples);
                    fr.time_s = (center as f64 / rate_f64) as f32;
                }
                while track.frames.len() < new_expected {
                    let idx = track.frames.len();
                    let center = (idx * track.hop_samples).min(min_required_samples);
                    track.frames.push(crate::voice_model::VoiceFrame {
                        time_s: (center as f64 / rate_f64) as f32,
                        state: crate::voice_model::VoiceFrameState::Silence,
                        f0_hz: None,
                        voicing_confidence: 0.0,
                        rms: 0.0,
                        spectral_envelope_db: [-80.0; crate::voice_model::VOICE_ENVELOPE_BANDS],
                        aperiodicity: [0.5; crate::voice_model::VOICE_APERIODICITY_BANDS],
                    });
                }
            }
        }
        staged.validate_source_free_packet()?;
        *self = staged;
        Ok(())
    }
}
