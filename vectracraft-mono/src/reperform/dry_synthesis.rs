// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Dry acoustic re-performance synthesis and expressive gesture rendering spoke.
use super::*;
use std::f64::consts::TAU;

impl Performance {
    fn synthesize_dry_f64(&self) -> Result<Vec<f64>> {
        self.synthesize_dry_f64_cancellable(None)
    }

    fn synthesize_dry_f64_cancellable(
        &self,
        cancel: Option<&crate::app_jobs::CancellationToken>,
    ) -> Result<Vec<f64>> {
        let rate = f64::from(self.rate);
        if !valid_stage1_rate(self.rate)
            || self.samples == 0
            || self.samples > self.rate as usize * 90
            || !(0.001..=0.100).contains(&self.hop_s)
            || self.notes.len() > 18_000
        {
            return Err("Invalid performance duration, rate, or cue spacing".into());
        }
        let mut y = vec![0.0_f64; self.samples];
        let mut total = 0usize;
        let mut by_string: BTreeMap<StringKey, Vec<PreparedDryNote<'_>>> = BTreeMap::new();
        let mut unpitched_rng: u64 = 0x517c_c1b7_2722_0a95;

        for (note_idx, note) in self.notes.iter().enumerate() {
            if note_idx.is_multiple_of(16)
                && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
            {
                return Err("Stage 1 synthesis cancelled".into());
            }
            validate_dry_note(
                note,
                self.samples,
                rate,
                self.hop_s,
                "Invalid dry guitar event",
            )?;
            let start = (note.start * rate).round_ties_even() as usize;
            let end = ((note.end * rate).round_ties_even() as usize).min(self.samples);
            let count = end.saturating_sub(start);
            total += count;
            if total > 4 * self.samples {
                return Err("Too much overlapping synthesis".into());
            }
            if count < 10 {
                continue;
            }
            if note.shape.unpitched_transient {
                let inv_rate = 1.0 / rate;
                let inv_rate_hop = inv_rate / self.hop_s;
                let inv_atk = inv_rate / 0.0015;
                let inv_rel = inv_rate / 0.006;
                for (i, sample) in y[start..end].iter_mut().enumerate() {
                    let step_pos = i as f64 * inv_rate_hop;
                    let lvl = interp(&note.level_steps, step_pos);
                    let env =
                        (i as f64 * inv_atk).min(1.0) * ((count - 1 - i) as f64 * inv_rel).min(1.0);
                    let white = next_centered_white_noise(&mut unpitched_rng);
                    *sample += 1.45 * lvl * env * white;
                }
                continue;
            }
            let median = median_of_slice(&note.hz);
            let levels = smooth(&note.level_steps);
            let params = build_string_mode_params(note, median, rate);
            let (initial_strength, mid_repicks) =
                collect_note_repicks(note, count, rate, start, true)?;

            let key = note
                .string_id
                .map(StringKey::Physical)
                .unwrap_or(StringKey::NoteDefault(note_idx));
            by_string.entry(key).or_default().push(PreparedDryNote {
                start,
                end,
                hz: &note.hz,
                levels,
                params,
                initial_strength,
                mid_repicks,
            });
        }

        let inv_rate = 1.0 / rate;
        let inv_rate_hop = inv_rate / self.hop_s;
        let inv_attack = inv_rate / 0.008;
        let inv_release = inv_rate / 0.018;

        // One persistent StringState owned per physical string; independent strings sum cleanly.
        for (_, mut notes_on_string) in by_string {
            notes_on_string.sort_by_key(|n| n.start);
            let mut state = crate::string_state::StringState::new();
            let span_end = notes_on_string.iter().map(|n| n.end).max().unwrap_or(0);
            let mut sample_idx = notes_on_string[0].start;
            let mut next_note_start = 0usize;
            let mut active_idx: Option<usize> = None;
            let mut rp_cursors = vec![0usize; notes_on_string.len()];
            let mut last_f = notes_on_string[0].hz[0];
            let mut last_decays = notes_on_string[0].params.decays;

            while sample_idx < span_end {
                if sample_idx.is_multiple_of(8192)
                    && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
                {
                    return Err("Stage 1 synthesis cancelled".into());
                }
                // Re-pick path: any note starting at sample_idx excites the string additively.
                while next_note_start < notes_on_string.len()
                    && notes_on_string[next_note_start].start == sample_idx
                {
                    let n = &notes_on_string[next_note_start];
                    state.repick(n.initial_strength, &n.params.weights);
                    active_idx = Some(next_note_start);
                    next_note_start += 1;
                }
                if let Some(a) = active_idx {
                    if sample_idx >= notes_on_string[a].end {
                        active_idx = notes_on_string[..next_note_start]
                            .iter()
                            .rposition(|n| sample_idx >= n.start && sample_idx < n.end);
                    }
                }

                if let Some(a_idx) = active_idx {
                    let note = &notes_on_string[a_idx];
                    let i = sample_idx - note.start;
                    let rem = note.end - 1 - sample_idx;
                    let step_pos = i as f64 * inv_rate_hop;
                    let f = interp(note.hz, step_pos);
                    last_f = f;
                    last_decays = note.params.decays;
                    let envelope =
                        (i as f64 * inv_attack).min(1.0) * (rem as f64 * inv_release).min(1.0);
                    let modal_sum = state.tick_cached(
                        f,
                        rate,
                        &note.params.sample_losses,
                        &note.params.pickups,
                    );
                    y[sample_idx] += 1.53 * interp(&note.levels, step_pos) * envelope * modal_sum;
                    let cursor = &mut rp_cursors[a_idx];
                    while *cursor < note.mid_repicks.len()
                        && note.mid_repicks[*cursor].0 == sample_idx
                    {
                        state.repick(note.mid_repicks[*cursor].1, &note.params.weights);
                        *cursor += 1;
                    }
                    sample_idx += 1;
                } else if next_note_start < notes_on_string.len() {
                    let next_start = notes_on_string[next_note_start].start;
                    state.decay_only(next_start - sample_idx, last_f, rate, &last_decays);
                    sample_idx = next_start;
                } else {
                    break;
                }
            }
        }
        Ok(y)
    }

    pub fn synthesize_dry(&self) -> Result<Vec<f32>> {
        let y = self.synthesize_dry_f64()?;
        Ok(y.into_iter()
            .map(|x| flush_subnormal_f32(x as f32))
            .collect())
    }

    /// Optional Stage 1 dry render with parallel two-biquad body resonance
    /// (default: 70% dry + 20% ~100 Hz air cavity + 10% ~200 Hz top plate).
    pub fn synthesize_dry_with_body_resonance(
        &self,
        body: &crate::string_state::BodyResonanceConfig,
    ) -> Result<Vec<f32>> {
        let mut buf = self.synthesize_dry_f64()?;
        let mut resonator = crate::string_state::BodyResonator::new(f64::from(self.rate), *body);
        resonator.process_buffer(&mut buf);
        Ok(buf
            .into_iter()
            .map(|x| flush_subnormal_f32(x as f32))
            .collect())
    }

    pub fn write_dry_wav(&self, path: &Path) -> Result<()> {
        let y = self.synthesize_dry()?;
        write_dry_samples(self.rate, &y, path)
    }

    /// Synthesize a fresh, source-informed dry take purely from extracted performance cues
    /// (zero original audio blending) using default voicing controls.
    pub fn synthesize_dry_for_source(
        &self,
        source: &crate::studio_catalog::SourceEntry,
    ) -> Result<Vec<f32>> {
        self.synthesize_dry_for_source_with_voicing(source, &VoicingControls::default())
    }

    /// Stage 1 DDSP-Style Harmonic-Plus-Noise Dry Synthesizer with practical character,
    /// signal-path, source-variant, loose-profile guidance, and mild bend-preserving
    /// straightening controls. Driven 100% by extracted cues (zero original audio blended).
    pub fn reusable_analysis_capability(&self) -> Option<SourceAnalysisCapability> {
        if let Some(cap) = self.analysis_capability {
            return Some(cap);
        }
        if self.voice_track.is_some() {
            return Some(SourceAnalysisCapability::SoloVoice);
        }
        if (self.hop_s - 0.002).abs() < 1e-9
            || (!self.notes.is_empty() && self.notes.iter().all(|n| n.shape.unpitched_transient))
        {
            return Some(SourceAnalysisCapability::UnpitchedPercussionTransient);
        }
        if (self.hop_s - 0.005).abs() < 1e-9 || (self.hop_s - 0.004).abs() < 1e-9 {
            if self.notes.is_empty()
                && !self.frame_evidence.is_empty()
                && self.frame_evidence.iter().all(|fe| {
                    matches!(
                        fe.status,
                        EvidenceStatus::Silence | EvidenceStatus::OutOfTarget
                    ) && fe.selected_hz.is_none()
                        && fe.hypotheses.is_empty()
                        && fe.tonal_fraction == 0.0
                })
            {
                return Some(SourceAnalysisCapability::UnpitchedPercussionTransient);
            }
            return Some(SourceAnalysisCapability::GuitarPitched);
        }
        None
    }

    pub fn synthesize_dry_for_source_with_voicing(
        &self,
        source: &crate::studio_catalog::SourceEntry,
        voicing: &VoicingControls,
    ) -> Result<Vec<f32>> {
        self.synthesize_dry_with_instructions(source, voicing, None, None)
    }

    /// Synthesize Stage 1 dry audio from immutable measured [`Performance`] evidence layered
    /// with optional [`DryRenderInstructions`] and cooperative cancellation (`A03`, `A04`, `A15`).
    pub fn synthesize_dry_with_instructions(
        &self,
        source: &crate::studio_catalog::SourceEntry,
        voicing: &VoicingControls,
        instructions: Option<&DryRenderInstructions>,
        cancel: Option<&crate::app_jobs::CancellationToken>,
    ) -> Result<Vec<f32>> {
        self.validate_source_free_packet()?;
        if let Some(instr) = instructions {
            instr.validate_for(self, None)?;
        }
        let cap = source_analysis_capability(source);
        if cap == SourceAnalysisCapability::Unsupported {
            return Err(format!(
                "Multi-source ensemble '{}' ({}) is outside VectraCraft's single-source Stage 1 scope; select a solo source profile.",
                source.name, source.id
            )
            .into());
        }
        if cap == SourceAnalysisCapability::SoloVoice {
            if let Some(track) = &self.voice_track {
                let ctx_shifts = self.compute_contextual_pitch_shifts_cents(voicing, instructions);
                return crate::voice_model::synthesize_solo_voice_with_context(
                    track,
                    &self.notes,
                    &ctx_shifts,
                    voicing,
                    instructions,
                    cancel,
                );
            }
        }
        let ctx_shifts = self.compute_contextual_pitch_shifts_cents(voicing, instructions);
        let has_ctx_shifts = ctx_shifts.iter().any(|c| c.abs() >= 1e-6);
        let has_patches = instructions.is_some_and(|instr| !instr.is_empty());
        let effective_perf: Cow<'_, Performance> = if has_ctx_shifts || has_patches {
            let mut cloned = self.clone();
            if has_ctx_shifts {
                cloned.apply_contextual_pitch_shifts_in_place(&ctx_shifts);
            }
            if let Some(instr) = instructions.filter(|i| !i.is_empty()) {
                cloned.apply_note_patches(&instr.note_patches)?;
            }
            Cow::Owned(cloned)
        } else {
            Cow::Borrowed(self)
        };
        effective_perf.synthesize_non_voice_dry_cancellable(source, voicing, cancel)
    }

    /// Retargets the continuous time-and-Hz vector cue blueprint onto any valid output clock
    /// (`8_000..=384_000` Hz, such as `96_000` or `384_000` Hz studio master) with zero source PCM resampling.
    pub fn retarget_vector_clock(&self, target_output_rate: u32) -> Result<Self> {
        self.validate_source_free_packet()?;
        if !valid_stage1_rate(target_output_rate) {
            return Err(
                format!("Unsupported target output sample rate {target_output_rate} Hz").into(),
            );
        }
        if target_output_rate == self.rate {
            return Ok(self.clone());
        }
        let ratio = f64::from(target_output_rate) / f64::from(self.rate.max(1));
        let max_nyq = (f64::from(target_output_rate) * 0.48).max(400.0);
        let mut out = self.clone();
        out.rate = target_output_rate;
        out.samples = ((self.samples as f64 * ratio).round() as usize).max(1);
        for note in &mut out.notes {
            for hz in &mut note.hz {
                if hz.is_finite() && *hz > max_nyq {
                    *hz = max_nyq;
                }
            }
        }
        if let Some(ref mut vt) = out.voice_track {
            vt.sample_rate = target_output_rate;
            vt.original_frames = ((vt.original_frames as f64 * ratio).round() as usize).max(1);
            let min_hop =
                crate::voice_model::VoiceTrack::min_hop_samples_for_rate(target_output_rate);
            vt.hop_samples = ((vt.hop_samples as f64 * ratio).round() as usize).max(min_hop);
            out.hop_s = vt.hop_samples as f64 / f64::from(target_output_rate);
        }
        Ok(out)
    }

    /// Rasterizes continuous vector performance cues natively at `target_output_rate` (e.g. `96_000` Hz).
    pub fn synthesize_dry_with_instructions_at_rate(
        &self,
        source: &crate::studio_catalog::SourceEntry,
        voicing: &VoicingControls,
        instructions: Option<&DryRenderInstructions>,
        target_output_rate: u32,
        cancel: Option<&crate::app_jobs::CancellationToken>,
    ) -> Result<Vec<f32>> {
        let retargeted = self.retarget_vector_clock(target_output_rate)?;
        retargeted.synthesize_dry_with_instructions(source, voicing, instructions, cancel)
    }

    /// Writes a native 32-bit float studio WAV rasterized directly at `target_output_rate` (`96_000` Hz).
    pub fn write_dry_wav_for_source_at_rate(
        &self,
        source: &crate::studio_catalog::SourceEntry,
        target_output_rate: u32,
        path: &Path,
    ) -> Result<()> {
        let retargeted = self.retarget_vector_clock(target_output_rate)?;
        let y = retargeted.synthesize_dry_for_source(source)?;
        write_dry_samples(target_output_rate, &y, path)
    }

    fn synthesize_non_voice_dry_cancellable(
        &self,
        source: &crate::studio_catalog::SourceEntry,
        voicing: &VoicingControls,
        cancel: Option<&crate::app_jobs::CancellationToken>,
    ) -> Result<Vec<f32>> {
        use crate::studio_catalog::SourceRegenKind;
        let kind = source.regen_model.family_kind;
        let default_voicing = voicing.is_neutral_default();
        if default_voicing
            && matches!(
                kind,
                SourceRegenKind::Neutral | SourceRegenKind::PluckedElectric
            )
        {
            let y = self.synthesize_dry_f64_cancellable(cancel)?;
            return Ok(y
                .into_iter()
                .map(|x| flush_subnormal_f32(x as f32))
                .collect());
        }
        let rate = f64::from(self.rate);
        if !valid_stage1_rate(self.rate)
            || self.samples == 0
            || self.samples > self.rate as usize * 90
            || !(0.001..=0.100).contains(&self.hop_s)
            || self.notes.len() > 18_000
        {
            return Err("Invalid performance duration, rate, or cue spacing".into());
        }

        let phys = kind.physics_constraint();
        let attack_s = (phys.attack_ms / 1000.0).max(0.002);
        let release_s = (phys.release_ms / 1000.0).max(0.008);
        let char_noise_scale = match voicing.character_target {
            CharacterTarget::Digital => 0.45,
            CharacterTarget::Analog => 0.90,
            CharacterTarget::Natural => 1.08,
            CharacterTarget::Keep => 1.0,
        };
        let nr_scale = voicing
            .noise_reduction_override
            .filter(|r| r.is_finite())
            .map(|r| (1.0 - r.clamp(0.0, 0.9)).clamp(0.1, 1.0))
            .unwrap_or(1.0);
        let breath_amt = phys.breath_texture_amount * char_noise_scale * nr_scale;
        let dyn_bright = phys.dynamic_brightness_amount;
        let variant_tilt = match voicing.source_variant {
            SourceCharacterVariant::Rich => 1.18,
            SourceCharacterVariant::Basic => 0.78,
            SourceCharacterVariant::Bright => 1.28,
            SourceCharacterVariant::Warm => 0.74,
            SourceCharacterVariant::Standard => 1.0,
        };
        let smooth_hf_scale = voicing
            .smooth_hf_override
            .filter(|s| s.is_finite())
            .map(|s| (1.0 - 0.45 * s.clamp(0.0, 1.0)).clamp(0.4, 1.0))
            .unwrap_or(1.0);
        let guide_amt = if voicing.profile_guidance_strength.is_finite() {
            voicing.profile_guidance_strength.clamp(0.0, 1.0)
        } else {
            0.75
        };

        let mut y = vec![0.0_f64; self.samples];
        let mut total = 0;
        let mut noise_state: u64 = voicing
            .render_seed_override
            .unwrap_or(0x517c_c1b7_2722_0a95);
        let mut lp_noise = 0.0_f64;

        let inv_rate = 1.0 / rate;
        let inv_rate_hop = inv_rate / self.hop_s;
        let inv_attack = inv_rate / attack_s;
        let inv_release = inv_rate / release_s;
        let nyquist_margin = rate * 0.48;
        let inharm_b = crate::acoustics_physics::inharmonicity_b_for_source(kind);

        for (note_idx, note) in self.notes.iter().enumerate() {
            if note_idx.is_multiple_of(8)
                && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
            {
                return Err("Stage 1 synthesis cancelled".into());
            }
            validate_dry_note(
                note,
                self.samples,
                rate,
                self.hop_s,
                "Invalid dry performance event",
            )?;
            let start = (note.start * rate).round_ties_even() as usize;
            let end = ((note.end * rate).round_ties_even() as usize).min(self.samples);
            let count = end - start;
            total += count;
            if total > 4 * self.samples {
                return Err("Too much overlapping synthesis".into());
            }
            if count < 10 {
                continue;
            }
            if note.shape.unpitched_transient {
                let inv_atk = inv_rate / 0.0015;
                let inv_rel = inv_rate / 0.006;
                for (i, sample) in y[start..end].iter_mut().enumerate() {
                    if i.is_multiple_of(8192)
                        && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
                    {
                        return Err("Stage 1 synthesis cancelled".into());
                    }
                    let step_pos = i as f64 * inv_rate_hop;
                    let lvl = interp(&note.level_steps, step_pos);
                    let env =
                        (i as f64 * inv_atk).min(1.0) * ((count - 1 - i) as f64 * inv_rel).min(1.0);
                    let white = next_centered_white_noise(&mut noise_state);
                    *sample += 1.45 * lvl * env * char_noise_scale * nr_scale * white;
                }
                continue;
            }
            // Optional mild bend-preserving stabilization (never quantizes or transposes pitch).
            let effective_hz: Cow<'_, [f64]> = if voicing.straighten_mode != StraightenMode::Off {
                Cow::Owned(stabilize_note_pitch_mild(
                    &note.hz,
                    voicing.straighten_mode,
                    voicing.straighten_preserve_bends,
                ))
            } else {
                Cow::Borrowed(&note.hz)
            };
            let median = median_of_slice(&effective_hz);
            let levels = smooth(&note.level_steps);
            let modes = build_source_note_modes(note, median, kind);
            let use_repick_modes = note.re_picks.is_some();
            let (initial_strength, mid_repicks) = if use_repick_modes {
                collect_note_repicks(note, count, rate, 0, true)?
            } else {
                (1.0, Vec::new())
            };
            let precomputed_modes: Vec<(f64, f64, f64, f64)> = if !use_repick_modes {
                modes
                    .iter()
                    .map(|&(h, w, d)| {
                        (
                            h,
                            w,
                            d,
                            crate::acoustics_physics::stiff_string_ratio(h, inharm_b),
                        )
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let mut modes_state: Vec<_> = if use_repick_modes {
                modes
                    .iter()
                    .map(|&(h, w, d)| {
                        crate::string_state::Mode::new_with_inharmonicity(h, w, d, inharm_b, rate)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let mut rp_cursor = 0usize;
            // Measure attack reference level across the initial 120 ms (up to 12 frames) so a quiet
            // pre-hammer/pre-pluck edge frame never understates `onset_lvl` or triggers false `sustain_relief`.
            let onset_lvl = levels
                .iter()
                .take(12)
                .copied()
                .fold(0.0_f64, f64::max)
                .max(1e-4);
            let mut cycles = 0.0_f64;
            for (i, sample) in y[start..end].iter_mut().enumerate() {
                if i.is_multiple_of(8192)
                    && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
                {
                    return Err("Stage 1 synthesis cancelled".into());
                }
                let t = i as f64 * inv_rate;
                let step_pos = i as f64 * inv_rate_hop;
                let f = interp(&effective_hz, step_pos);
                cycles += f;
                let phase = TAU * cycles * inv_rate;
                let lvl = interp(&levels, step_pos);
                let envelope = (i as f64 * inv_attack).min(1.0)
                    * ((count - 1 - i) as f64 * inv_release).min(1.0);
                let bright_mod = 1.0 + dyn_bright * (lvl - 0.15).clamp(-0.2, 0.8);
                let cue_growth = (lvl / onset_lvl).clamp(0.0, 4.0);
                let sustain_relief = ((cue_growth - 0.90) / 0.80).clamp(0.0, 1.0);
                let is_sustained = is_continuously_driven_kind(kind);
                let modal_sum = if !use_repick_modes {
                    let hf_tilt = bright_mod * variant_tilt * smooth_hf_scale;
                    let mut sum = 0.0_f64;
                    for &(h, w, d, ratio) in &precomputed_modes {
                        if ratio * f >= nyquist_margin {
                            continue;
                        }
                        let tilt = if h > 2.5 { hf_tilt } else { 1.0 };
                        let eff_d = if is_sustained {
                            // Continuously driven bow/breath/air/organ families follow `lvl` directly
                            // without plucked-string exponential decay or mid-note sustain_relief swell.
                            0.0
                        } else if sustain_relief > 0.0 {
                            if h <= 1.5 {
                                d * (1.0 - 0.92 * sustain_relief)
                            } else {
                                d * (1.0 - 0.65 * sustain_relief)
                            }
                        } else {
                            d
                        };
                        sum += w * tilt * (ratio * phase).sin() * (-eff_d * t).exp();
                    }
                    sum
                } else {
                    let mut kick = if i == 0 { initial_strength } else { 0.0 };
                    while rp_cursor < mid_repicks.len() && mid_repicks[rp_cursor].0 == i {
                        kick += mid_repicks[rp_cursor].1;
                        rp_cursor += 1;
                    }
                    modes_state
                        .iter_mut()
                        .map(|m| m.advance(f, rate, kick))
                        .sum::<f64>()
                };
                let ref_texture_scale = if !self.frame_evidence.is_empty() {
                    let global_t = note.start + t;
                    let ev_idx = ((global_t / self.hop_s).round() as usize)
                        .min(self.frame_evidence.len().saturating_sub(1));
                    let ev = &self.frame_evidence[ev_idx];
                    if ev.status == EvidenceStatus::Supported {
                        let ref_noise = (1.0 - ev.tonal_fraction.clamp(0.0, 1.0)).clamp(0.0, 0.45);
                        (0.55 + 1.8 * ref_noise).clamp(0.55, 1.35)
                    } else {
                        0.55
                    }
                } else {
                    1.0
                };
                let air = if breath_amt > 0.0 || t <= 0.012 {
                    let white = next_centered_white_noise(&mut noise_state);
                    lp_noise = lp_noise * 0.65 + white * 0.35;
                    if lp_noise.abs() < 1.0e-15 {
                        lp_noise = 0.0;
                    }
                    let onset_boost = 1.0 + 1.5 * (-t / 0.045).exp();
                    let breath = if breath_amt > 0.0 {
                        breath_amt * ref_texture_scale * onset_boost * (white - lp_noise * 0.5)
                    } else {
                        0.0
                    };
                    let transient = crate::acoustics_physics::synthesize_onset_transient(
                        kind, t, white, onset_lvl,
                    );
                    breath + transient
                } else {
                    0.0
                };
                *sample += 1.53 * lvl * envelope * (modal_sum + air);
            }
        }

        let pre_contour_rms =
            (y.iter().map(|&v| v * v).sum::<f64>() / y.len().max(1) as f64).sqrt();

        // Apply broad, smooth source-family body / formant / cabinet contour filters
        let all_unpitched =
            !self.notes.is_empty() && self.notes.iter().all(|n| n.shape.unpitched_transient);
        if guide_amt > 0.05 && !all_unpitched {
            apply_source_body_contour(&mut y, rate, kind);
        }

        // Apply optional character target & signal-path style conditioning (Stage 1 only)
        apply_character_and_path_conditioning(&mut y, rate, voicing);

        // Level-match RMS: continuously driven sustained families and source-modal struck keyboards
        // preserve their calibrated pre-contour dynamics (compensating body-filter insertion loss),
        // while plucked/percussive guitar-calibrated families match baseline modal synthesis.
        let target_rms = if is_continuously_driven_kind(kind)
            || matches!(kind, SourceRegenKind::KeyboardStruck)
        {
            pre_contour_rms
        } else {
            let baseline = self.synthesize_dry_f64_cancellable(cancel)?;
            (baseline.iter().map(|&v| v * v).sum::<f64>() / baseline.len().max(1) as f64).sqrt()
        };
        let cur_rms = (y.iter().map(|&v| v * v).sum::<f64>() / y.len().max(1) as f64).sqrt();
        let cur_peak = y.iter().fold(0.0_f64, |m, &v| m.max(v.abs()));
        let mut gain = if cur_rms > 1e-9 && target_rms > 1e-9 {
            (target_rms / cur_rms).clamp(0.25, 3.0)
        } else {
            1.0
        };
        if cur_peak * gain > 0.94 {
            gain = 0.94 / cur_peak.max(1e-9);
        }
        Ok(y.into_iter()
            .map(|x| flush_subnormal_f32((x * gain) as f32))
            .collect())
    }

    pub fn write_dry_wav_for_source(
        &self,
        source: &crate::studio_catalog::SourceEntry,
        path: &Path,
    ) -> Result<()> {
        let y = self.synthesize_dry_for_source(source)?;
        write_dry_samples(self.rate, &y, path)
    }

    /// Pre-capture expressive performance transform: alters selected cues
    /// (dynamic phrasing contrast, subtle delayed sustain vibrato, and pick/re-pick
    /// articulation) BEFORE dry string synthesis and capture.
    pub fn apply_expressive_gestures(&self) -> Result<Self> {
        if !valid_stage1_rate(self.rate) {
            return Err("Invalid performance sample rate".into());
        }
        let mut out = self.clone();
        if out.notes.is_empty() {
            return Ok(out);
        }
        let peaks: Vec<f64> = out
            .notes
            .iter()
            .map(|n| n.level_steps.iter().copied().fold(0., f64::max))
            .collect();
        let median_peak = dsp::median(&peaks).max(1e-4);
        for note in &mut out.notes {
            let len = note.hz.len();
            if len < 4 {
                continue;
            }
            let note_peak = note.level_steps.iter().copied().fold(0., f64::max);
            let rel = (note_peak / median_peak).clamp(0.4, 2.2);
            // Expand dynamic phrasing contrast slightly while keeping strict headroom.
            let dyn_scale = (0.86 + 0.24 * rel).clamp(0.72, 1.18);
            for (k, lvl) in note.level_steps.iter_mut().enumerate() {
                let t = k as f64 * out.hop_s;
                // Slightly crisp pick accent on first 35 ms of accented notes.
                let accent_lift = if rel > 1.05 && t < 0.035 {
                    1.0 + 0.14 * (1.0 - t / 0.035)
                } else {
                    1.0
                };
                *lvl = (*lvl * dyn_scale * accent_lift).clamp(0.0, 2.4);
            }
            if let Some(strikes) = &mut note.re_picks {
                for strike in strikes.iter_mut() {
                    strike.strength = (strike.strength * 1.18).clamp(0.05, 1.35);
                }
            }
            // Add bright pick-articulation harmonic emphasis on accented events.
            if rel > 1.0 {
                for h in 2..=6 {
                    let cur = note.shape.mode_weights.get(&h).copied().unwrap_or(1.0);
                    let boost = 1.0 + 0.06 * (h as f64 - 1.0).min(4.0);
                    note.shape
                        .mode_weights
                        .insert(h, (cur * boost).clamp(0.2, 3.0));
                }
            }
            // Subtle delayed left-hand vibrato on steady sustained notes (> 280 ms).
            let dur = note.end - note.start;
            if dur >= 0.28 {
                let mut sorted_hz = note.hz.clone();
                sorted_hz.sort_by(f64::total_cmp);
                let lo = sorted_hz[len / 5];
                let hi = sorted_hz[(len * 4) / 5];
                let span_cents = (1200. * (hi / lo.max(1e-6)).log2()).abs();
                // Do not add synthetic vibrato onto active slides or bends.
                if span_cents < 55.0 {
                    for (k, hz) in note.hz.iter_mut().enumerate() {
                        let t = k as f64 * out.hop_s;
                        let fade_in = ((t - 0.11) / 0.12).clamp(0.0, 1.0);
                        let fade_out = ((dur - t) / 0.06).clamp(0.0, 1.0);
                        let depth_cents = 15.0 * fade_in * fade_out;
                        let shift = 2_f64.powf((depth_cents * (TAU * 5.2 * t).sin()) / 1200.0);
                        *hz = (*hz * shift).clamp(25.0, f64::from(out.rate) * 0.48);
                    }
                }
            }
        }
        // Keep synthesized expressive dry output within safe headroom (< 0.85).
        let probe = out.synthesize_dry()?;
        let peak = probe.iter().map(|v| v.abs()).fold(0_f32, f32::max);
        if peak > 0.82 {
            let scale = 0.82 / f64::from(peak);
            for note in &mut out.notes {
                for lvl in &mut note.level_steps {
                    *lvl *= scale;
                }
            }
        }
        Ok(out)
    }
}
