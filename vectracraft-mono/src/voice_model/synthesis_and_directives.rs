// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Solo voice directive editing, pitch-run straightening, and harmonic-stochastic synthesis spoke.
use super::*;

pub(super) fn apply_voice_straighten_runs(
    frames: &mut [VoiceFrame],
    mode: StraightenMode,
    preserve_bends: bool,
) {
    let pull = match mode {
        StraightenMode::Off => return,
        StraightenMode::Light => 0.38,
        StraightenMode::Moderate => 0.70,
    };
    let len = frames.len();
    let mut i = 0;
    while i < len {
        if frames[i].state != VoiceFrameState::Voiced || frames[i].f0_hz.is_none() {
            i += 1;
            continue;
        }
        let start = i;
        while i < len && frames[i].state == VoiceFrameState::Voiced && frames[i].f0_hz.is_some() {
            i += 1;
        }
        let end = i;
        let run_len = end - start;
        if run_len < 3 {
            continue;
        }
        let orig: Vec<f64> = frames[start..end]
            .iter()
            .map(|f| f64::from(f.f0_hz.unwrap_or(220.0)))
            .collect();
        let mut sorted = orig.clone();
        sorted.sort_by(f64::total_cmp);
        let p15 = sorted[run_len / 7];
        let p85 = sorted[(run_len * 6) / 7];
        let macro_span_st = (12.0 * (p85 / p15.max(1e-6)).log2()).abs();
        let median_hz = sorted[run_len / 2];
        let bend_run = preserve_bends && macro_span_st > 1.2;

        for k in 0..run_len {
            let prev = orig[k.saturating_sub(1)];
            let cur = orig[k];
            let next = orig[(k + 1).min(run_len - 1)];
            let local_avg = (prev + cur + next) / 3.0;
            let updated = if bend_run {
                let d1 = cur - prev;
                let d2 = next - cur;
                if d1 * d2 < 0.0 {
                    cur + (local_avg - cur) * (pull * 0.75)
                } else {
                    cur
                }
            } else {
                let target = 0.50 * local_avg + 0.50 * median_hz;
                cur + (target - cur) * pull
            };
            frames[start + k].f0_hz = Some(updated as f32);
        }
    }
}

/// Apply a localized Stage 2 surgical [`VoiceRegionDirective`] over exact `VoiceTrack` frames
/// inside `[directive.start_s, directive.end_s]` (`A04`), returning `(patched_track, affected_count)`.
pub fn apply_voice_region_directive(
    track: &VoiceTrack,
    voicing: &VoicingControls,
    directive: &VoiceRegionDirective,
) -> (VoiceTrack, usize) {
    let mut base = derive_voice_track_for_render(track, &[], voicing, None);
    if !directive.strength.is_finite()
        || !directive.start_s.is_finite()
        || !directive.end_s.is_finite()
    {
        return (base, 0);
    }
    let strength = directive.strength.clamp(0.0, 1.0);
    if strength <= 1e-6 {
        return (base, 0);
    }

    let nyquist = f64::from(base.sample_rate) * 0.5;
    let frame_matches = |fr: &VoiceFrame| -> bool {
        let t = f64::from(fr.time_s);
        if t < directive.start_s || t > directive.end_s || fr.state == VoiceFrameState::Silence {
            return false;
        }
        let Some((flo, fhi)) = directive.band_bounds else {
            return true;
        };
        if let Some(f0) = fr.f0_hz {
            let f0_f = f64::from(f0);
            (1..=6).any(|h| {
                let fh = f0_f * h as f64;
                fh >= flo && fh <= fhi
            })
        } else {
            matches!(
                directive.action,
                RegionFixAction::ReduceNoise | RegionFixAction::Smooth
            ) && fhi >= 60.0
                && flo <= nyquist
        }
    };

    let matched_indices: Vec<usize> = base
        .frames
        .iter()
        .enumerate()
        .filter_map(|(idx, fr)| frame_matches(fr).then_some(idx))
        .collect();
    if matched_indices.is_empty() {
        return (base, 0);
    }

    let mut reg_f0: Vec<f64> = matched_indices
        .iter()
        .filter_map(|&idx| {
            let fr = &base.frames[idx];
            if fr.state == VoiceFrameState::Voiced {
                fr.f0_hz.map(f64::from)
            } else {
                None
            }
        })
        .collect();
    let reg_voiced_rms: Vec<f64> = matched_indices
        .iter()
        .filter_map(|&idx| {
            let fr = &base.frames[idx];
            if fr.state != VoiceFrameState::Silence && fr.rms > 0.0 {
                Some(f64::from(fr.rms))
            } else {
                None
            }
        })
        .collect();

    if matches!(directive.action, RegionFixAction::Straighten) && reg_f0.is_empty() {
        return (base, 0);
    }

    reg_f0.sort_by(f64::total_cmp);
    let median_f0 = if reg_f0.is_empty() {
        0.0
    } else {
        reg_f0[reg_f0.len() / 2]
    };
    let mean_rms = if reg_voiced_rms.is_empty() {
        0.0
    } else {
        reg_voiced_rms.iter().sum::<f64>() / reg_voiced_rms.len() as f64
    };

    if matches!(directive.action, RegionFixAction::NoteOnly) {
        return (base, 0);
    }

    let orig_frames = base.frames.clone();
    let total_len = orig_frames.len();
    let region_span = (directive.end_s - directive.start_s).max(1e-3);
    let normalize_envelope = |env_db: &mut [f32; VOICE_ENVELOPE_BANDS]| {
        let peak = env_db.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if peak.is_finite() {
            for v in env_db.iter_mut() {
                *v = (*v - peak).clamp(-80.0, 0.0);
            }
        }
    };
    for &idx in &matched_indices {
        let prev = &orig_frames[idx.saturating_sub(1)];
        let cur = &orig_frames[idx];
        let next = &orig_frames[(idx + 1).min(total_len - 1)];
        let dst = &mut base.frames[idx];

        match directive.action {
            RegionFixAction::Straighten => {
                if let Some(f0) = cur.f0_hz {
                    let cur_f = f64::from(f0);
                    let semi = (12.0 * (cur_f / median_f0.max(1e-6)).log2()).abs();
                    if semi < 2.0 && median_f0 > 0.0 {
                        let pull = (0.72 * strength).clamp(0.0, 0.88);
                        dst.f0_hz = Some((cur_f + (median_f0 - cur_f) * pull) as f32);
                    }
                }
            }
            RegionFixAction::Stabilize => {
                if let Some(cur_f0) = cur.f0_hz {
                    let cur_f = f64::from(cur_f0);
                    let prev_f = prev.f0_hz.map(f64::from).unwrap_or(cur_f);
                    let next_f = next.f0_hz.map(f64::from).unwrap_or(cur_f);
                    let avg_f = (prev_f + cur_f + next_f) / 3.0;
                    dst.f0_hz = Some((cur_f + (avg_f - cur_f) * (0.68 * strength)) as f32);
                }
                if mean_rms > 0.0 && cur.rms > 0.0 {
                    let cur_r = f64::from(cur.rms);
                    dst.rms =
                        (cur_r + (mean_rms - cur_r) * (0.42 * strength)).clamp(0.0, 3.85) as f32;
                }
            }
            RegionFixAction::Smooth => {
                let avg_r = (f64::from(prev.rms) + f64::from(cur.rms) + f64::from(next.rms)) / 3.0;
                let cur_r = f64::from(cur.rms);
                dst.rms = (cur_r + (avg_r - cur_r) * (0.68 * strength)).clamp(0.0, 3.85) as f32;
                // Soften upper Bark bands (>= 2.25 kHz, bands 14..24) to tame vocal sibilance/harshness,
                // then re-normalize the 24-band peak to 0.0 dB so sibilant frames are not double-attenuated.
                for (b, slot) in dst.spectral_envelope_db.iter_mut().enumerate().skip(14) {
                    let ramp = ((b - 13) as f64 / 10.0).clamp(0.0, 1.0);
                    let cut_db = -8.5 * strength * ramp;
                    *slot = (f64::from(*slot) + cut_db).clamp(-80.0, 0.0) as f32;
                }
                normalize_envelope(&mut dst.spectral_envelope_db);
            }
            RegionFixAction::ReduceNoise => {
                let ap_scale = (1.0 - 0.72 * strength).clamp(0.10, 1.0);
                for slot in &mut dst.aperiodicity {
                    *slot = (f64::from(*slot) * ap_scale).clamp(0.01, 1.0) as f32;
                }
                if dst.state == VoiceFrameState::Unvoiced
                    || (dst.state == VoiceFrameState::Uncertain && dst.f0_hz.is_none())
                {
                    let unv_scale = (1.0 - 0.65 * strength).clamp(0.05, 1.0);
                    dst.rms = (f64::from(dst.rms) * unv_scale).clamp(0.0, 3.85) as f32;
                }
            }
            RegionFixAction::HealGlitch => {
                let neighbor_r = 0.5 * (f64::from(prev.rms) + f64::from(next.rms));
                let cur_r = f64::from(cur.rms);
                dst.rms =
                    (cur_r + (neighbor_r - cur_r) * (0.78 * strength)).clamp(0.0, 3.85) as f32;
                if let (Some(p_f0), Some(n_f0)) = (prev.f0_hz, next.f0_hz) {
                    let interp_f0 = 0.5 * (f64::from(p_f0) + f64::from(n_f0));
                    let cur_f = cur.f0_hz.map(f64::from).unwrap_or(interp_f0);
                    dst.f0_hz = Some((cur_f + (interp_f0 - cur_f) * (0.80 * strength)) as f32);
                }
                for b in 0..VOICE_APERIODICITY_BANDS {
                    let neighbor_ap =
                        0.5 * (f64::from(prev.aperiodicity[b]) + f64::from(next.aperiodicity[b]));
                    let cur_ap = f64::from(cur.aperiodicity[b]);
                    dst.aperiodicity[b] = (cur_ap + (neighbor_ap - cur_ap) * (0.70 * strength))
                        .clamp(0.01, 1.0) as f32;
                }
            }
            RegionFixAction::TightenTail => {
                let frac =
                    ((f64::from(cur.time_s) - directive.start_s) / region_span).clamp(0.0, 1.0);
                let tail_scale = (1.0 - 0.72 * strength * frac).clamp(0.08, 1.0);
                dst.rms = (f64::from(cur.rms) * tail_scale).clamp(0.0, 3.85) as f32;
                for slot in dst.aperiodicity.iter_mut().skip(2) {
                    *slot =
                        (f64::from(*slot) * (1.0 - 0.40 * strength * frac)).clamp(0.01, 1.0) as f32;
                }
            }
            RegionFixAction::QuietHiss => {
                let ap_hi_scale = (1.0 - 0.75 * strength).clamp(0.08, 1.0);
                for slot in dst.aperiodicity.iter_mut().skip(2) {
                    *slot = (f64::from(*slot) * ap_hi_scale).clamp(0.01, 1.0) as f32;
                }
                for (b, slot) in dst.spectral_envelope_db.iter_mut().enumerate().skip(16) {
                    let ramp = ((b - 15) as f64 / 8.0).clamp(0.0, 1.0);
                    let cut_db = -10.0 * strength * ramp;
                    *slot = (f64::from(*slot) + cut_db).clamp(-80.0, 0.0) as f32;
                }
                normalize_envelope(&mut dst.spectral_envelope_db);
                if dst.state == VoiceFrameState::Unvoiced
                    || (dst.state == VoiceFrameState::Uncertain && dst.f0_hz.is_none())
                {
                    let unv_scale = (1.0 - 0.60 * strength).clamp(0.08, 1.0);
                    dst.rms = (f64::from(cur.rms) * unv_scale).clamp(0.0, 3.85) as f32;
                }
            }
            RegionFixAction::BalanceBody => {
                for (b, slot) in dst.spectral_envelope_db.iter_mut().enumerate() {
                    let delta_db = if (2..=8).contains(&b) {
                        3.5 * strength
                    } else if b >= 16 {
                        -2.0 * strength
                    } else {
                        0.0
                    };
                    *slot = (f64::from(*slot) + delta_db).clamp(-80.0, 0.0) as f32;
                }
                normalize_envelope(&mut dst.spectral_envelope_db);
            }
            RegionFixAction::NoteOnly => {}
        }
    }

    // Count distinct contiguous affected stretches inside the region for honest reporting.
    let mut stretches = 0_usize;
    let mut prev_idx: Option<usize> = None;
    for &idx in &matched_indices {
        if prev_idx.is_none_or(|p| idx > p + 1) {
            stretches += 1;
        }
        prev_idx = Some(idx);
    }

    (base, stretches.max(1))
}

/// Freshly synthesize solo-voice dry audio strictly from `track` and `voicing` controls
/// using `track.seed` (zero original PCM, zero source phase, zero copied residuals).
pub fn synthesize_solo_voice(track: &VoiceTrack, voicing: &VoicingControls) -> Result<Vec<f32>> {
    let seed = voicing.render_seed_override.unwrap_or(track.seed);
    synthesize_solo_voice_with_seed_cancellable(track, voicing, seed, None)
}

/// Freshly synthesize solo-voice dry audio with `voicing` controls, optional rendering
/// `instructions`, and cooperative `cancel` checks (`A03`, `A04`, `A15`).
pub fn synthesize_solo_voice_with_instructions(
    track: &VoiceTrack,
    notes: &[Note],
    voicing: &VoicingControls,
    instructions: Option<&DryRenderInstructions>,
    cancel: Option<&CancellationToken>,
) -> Result<Vec<f32>> {
    synthesize_solo_voice_with_context(track, notes, &[], voicing, instructions, cancel)
}

/// Freshly synthesize solo-voice dry audio with `A0`/`A1` contextual shifts, `voicing` controls,
/// optional `instructions`, and cooperative `cancel` checks.
pub fn synthesize_solo_voice_with_context(
    track: &VoiceTrack,
    notes: &[Note],
    contextual_shifts_cents: &[f64],
    voicing: &VoicingControls,
    instructions: Option<&DryRenderInstructions>,
    cancel: Option<&CancellationToken>,
) -> Result<Vec<f32>> {
    track.validate_source_free()?;
    let effective = derive_voice_track_for_render_with_context(
        track,
        notes,
        contextual_shifts_cents,
        voicing,
        instructions,
    );
    synthesize_solo_voice_with_seed_cancellable(&effective, voicing, effective.seed, cancel)
}

/// Freshly synthesize solo-voice dry audio strictly from `track`, `voicing`, and an explicit
/// synthesis `seed` (proving source-free seed-dependent stochastic generation and fresh phase).
pub fn synthesize_solo_voice_with_seed(
    track: &VoiceTrack,
    voicing: &VoicingControls,
    seed: u64,
) -> Result<Vec<f32>> {
    synthesize_solo_voice_with_seed_cancellable(track, voicing, seed, None)
}

/// Cooperative-cancellable synthesis core for [`VoiceTrack`] (`A15`).
pub fn synthesize_solo_voice_with_seed_cancellable(
    track: &VoiceTrack,
    voicing: &VoicingControls,
    seed: u64,
    cancel: Option<&CancellationToken>,
) -> Result<Vec<f32>> {
    track.validate_source_free()?;

    let rate = f64::from(track.sample_rate);
    let nyquist_limit = rate * 0.45;
    let total_samples = track.original_frames;
    let hop = track.hop_samples;

    // Voicing-derived spectral tilt and stochastic breathiness scaling (purely derived rendering).
    let tilt_db_per_oct = match voicing.source_variant {
        SourceCharacterVariant::Bright => 1.6,
        SourceCharacterVariant::Rich => 0.8,
        SourceCharacterVariant::Warm => -1.8,
        SourceCharacterVariant::Basic => -0.9,
        SourceCharacterVariant::Standard => 0.0,
    } + match voicing.character_target {
        CharacterTarget::Digital => 0.5,
        CharacterTarget::Analog => -0.7,
        CharacterTarget::Natural => 0.25,
        CharacterTarget::Keep => 0.0,
    };
    let smooth_hf_db = voicing
        .smooth_hf_override
        .filter(|s| s.is_finite())
        .map(|s| -6.0 * s.clamp(0.0, 1.0))
        .unwrap_or(0.0);
    let char_noise_scale = match voicing.character_target {
        CharacterTarget::Digital => 0.65,
        CharacterTarget::Analog => 0.95,
        CharacterTarget::Natural => 1.08,
        CharacterTarget::Keep => 1.0,
    };
    let nr_scale = voicing
        .noise_reduction_override
        .filter(|r| r.is_finite())
        .map(|r| (1.0 - r.clamp(0.0, 0.9)).clamp(0.1, 1.0))
        .unwrap_or(1.0);
    let noise_scale = char_noise_scale * nr_scale;

    let tilt_gain = |hz: f64| -> f64 {
        let oct = (hz.max(120.0) / 1000.0).log2();
        let hf_roll = if hz > 4000.0 {
            smooth_hf_db * ((hz - 4000.0) / 8000.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        10.0_f64.powf(((tilt_db_per_oct * oct + hf_roll).clamp(-18.0, 12.0)) / 20.0)
    };

    // 1. Fresh continuous-phase band-limited harmonic oscillator bank.
    let mut harmonic_out = vec![0.0_f64; total_samples];
    const MAX_HARMONICS: usize = 64;
    let harmonic_phase_offsets: [f64; MAX_HARMONICS] =
        std::array::from_fn(|k| seed_unit_phase(seed ^ 0x243f_6a88_85a3_08d3, 0, k + 1));

    let mut f0_phase = seed_unit_phase(seed, 0, 0);
    let mut was_voiced = false;

    for (frame_idx, pair) in track.frames.windows(2).enumerate() {
        if frame_idx.is_multiple_of(32) && cancel.is_some_and(CancellationToken::is_cancelled) {
            return Err("Solo-voice synthesis cancelled".into());
        }
        let start_s = frame_idx * hop;
        if start_s >= total_samples {
            break;
        }
        let end_s = (start_s + hop).min(total_samples);
        let block_len = end_s - start_s;
        let a = &pair[0];
        let b = &pair[1];

        let a_periodic = matches!(
            a.state,
            VoiceFrameState::Voiced | VoiceFrameState::Uncertain
        ) && a.f0_hz.is_some();
        let b_periodic = matches!(
            b.state,
            VoiceFrameState::Voiced | VoiceFrameState::Uncertain
        ) && b.f0_hz.is_some();

        if !a_periodic && !b_periodic {
            was_voiced = false;
            continue;
        }

        if !was_voiced {
            f0_phase = seed_unit_phase(seed, frame_idx + 1, 0);
            was_voiced = true;
        }

        let f0_a = f64::from(a.f0_hz.or(b.f0_hz).unwrap_or(220.0));
        let f0_b = f64::from(b.f0_hz.or(a.f0_hz).unwrap_or(f0_a as f32));

        let periodic_rms_of = |fr: &VoiceFrame, is_p: bool| -> f64 {
            if !is_p || fr.rms <= 0.0 {
                return 0.0;
            }
            let ap_eff = effective_energy_aperiodicity(&fr.spectral_envelope_db, &fr.aperiodicity);
            let periodic_share = (1.0 - ap_eff).clamp(0.0, 1.0).sqrt();
            let conf_scale = if fr.state == VoiceFrameState::Uncertain {
                (0.78 * f64::from(fr.voicing_confidence)).clamp(0.35, 0.85)
            } else {
                1.0
            };
            f64::from(fr.rms) * periodic_share * conf_scale
        };

        let rms_a = periodic_rms_of(a, a_periodic);
        let rms_b = periodic_rms_of(b, b_periodic);

        // Precompute harmonic amplitude weights at frame endpoints `a` and `b`.
        let compute_harm_amps =
            |fr: &VoiceFrame, f0: f64, target_rms: f64| -> [f64; MAX_HARMONICS] {
                let mut amps = [0.0_f64; MAX_HARMONICS];
                if target_rms <= 0.0 {
                    return amps;
                }
                let mut power_sum = 0.0_f64;
                for (idx, slot) in amps.iter_mut().enumerate() {
                    let k = (idx + 1) as f64;
                    let hz = k * f0;
                    if hz >= nyquist_limit {
                        break;
                    }
                    let env = sample_envelope_linear(&fr.spectral_envelope_db, hz);
                    let ap = sample_aperiodicity(&fr.aperiodicity, hz);
                    // Smooth Nyquist rolloff over top 10% below nyquist_limit to prevent step clicks.
                    let nyq_taper = if hz > nyquist_limit * 0.90 {
                        ((nyquist_limit - hz) / (nyquist_limit * 0.10)).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let amp = env * (1.0 - ap).clamp(0.0, 1.0).sqrt() * tilt_gain(hz) * nyq_taper;
                    *slot = amp;
                    power_sum += 0.5 * amp * amp;
                }
                if power_sum > 1e-20 {
                    let norm = target_rms / power_sum.sqrt();
                    for slot in &mut amps {
                        *slot *= norm;
                    }
                }
                amps
            };

        let amps_a = compute_harm_amps(a, f0_a, rms_a);
        let amps_b = compute_harm_amps(b, f0_b, rms_b);
        let active_harmonics =
            ((nyquist_limit / f0_a.min(f0_b)).floor() as usize).min(MAX_HARMONICS);

        for j in 0..block_len {
            let t = j as f64 / hop as f64;
            // Geometric pitch interpolation feels linear in semitones during glides/vibrato.
            let f0 = f0_a * (f0_b / f0_a).powf(t);
            let mut sample = 0.0_f64;
            for k_idx in 0..active_harmonics {
                let amp = amps_a[k_idx] + (amps_b[k_idx] - amps_a[k_idx]) * t;
                if amp > 1e-9 {
                    let k = (k_idx + 1) as f64;
                    sample += amp * (k * f0_phase + harmonic_phase_offsets[k_idx]).sin();
                }
            }
            harmonic_out[start_s + j] = sample;
            f0_phase = (f0_phase + TAU * f0 / rate) % TAU;
        }
    }

    // 2. Independently generated stochastic (breath + unvoiced consonant) layer via OLA IFFT.
    let ola_n = ((rate * 0.032).round() as usize)
        .max(512)
        .next_power_of_two();
    let ola_hop = ola_n / 4;
    let ifft = FftPlanner::<f64>::new().plan_fft_inverse(ola_n);
    let mut spec_buf = vec![Complex::new(0.0, 0.0); ola_n];
    let mut scratch = vec![Complex::new(0.0, 0.0); ifft.get_inplace_scratch_len()];
    let ola_win: Vec<f64> = (0..ola_n)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / ola_n as f64).cos())
        .collect();
    let bin_hz = rate / ola_n as f64;

    let mut stoch_out = vec![0.0_f64; total_samples];
    let mut stoch_cov = vec![0.0_f64; total_samples];
    let mut frame_time = vec![0.0_f64; ola_n];

    let ola_frames = total_samples.div_ceil(ola_hop) + 1;
    for ola_idx in 0..ola_frames {
        if ola_idx.is_multiple_of(32) && cancel.is_some_and(CancellationToken::is_cancelled) {
            return Err("Solo-voice synthesis cancelled".into());
        }
        let center = ola_idx * ola_hop;
        let f_pos = center as f64 / hop as f64;
        let idx0 = (f_pos.floor() as usize).min(track.frames.len() - 1);
        let idx1 = (idx0 + 1).min(track.frames.len() - 1);
        let alpha = (f_pos - idx0 as f64).clamp(0.0, 1.0);
        let fa = &track.frames[idx0];
        let fb = &track.frames[idx1];

        let rms_interp = f64::from(fa.rms) * (1.0 - alpha) + f64::from(fb.rms) * alpha;
        // Gate unvoiced/sub-floor stochastic synthesis below the deliberate `-80 dBFS` floor (`1e-4`)
        // so sub-floor `Uncertain` frames do not inject synthetic hiss into silent tails.
        let both_subfloor_or_silent =
            fa.f0_hz.is_none() && fb.f0_hz.is_none() && rms_interp <= VOICE_SYNTHESIS_FLOOR_RMS;
        if rms_interp <= 1e-6 || both_subfloor_or_silent {
            continue;
        }

        let mut env_interp = [0.0_f32; VOICE_ENVELOPE_BANDS];
        for (b, slot) in env_interp.iter_mut().enumerate() {
            *slot = (f64::from(fa.spectral_envelope_db[b]) * (1.0 - alpha)
                + f64::from(fb.spectral_envelope_db[b]) * alpha) as f32;
        }
        let mut ap_interp = [0.0_f32; VOICE_APERIODICITY_BANDS];
        for (b, slot) in ap_interp.iter_mut().enumerate() {
            *slot = (f64::from(fa.aperiodicity[b]) * (1.0 - alpha)
                + f64::from(fb.aperiodicity[b]) * alpha) as f32;
        }

        let ap_eff = effective_energy_aperiodicity(&env_interp, &ap_interp);
        let target_stoch_rms = rms_interp * ap_eff.clamp(0.0, 1.0).sqrt() * noise_scale;
        if target_stoch_rms <= 1e-6 {
            continue;
        }

        spec_buf.fill(Complex::new(0.0, 0.0));
        for k in 1..(ola_n / 2) {
            let hz = k as f64 * bin_hz;
            if hz < 60.0 || hz >= nyquist_limit {
                continue;
            }
            let env = sample_envelope_linear(&env_interp, hz);
            let ap = sample_aperiodicity(&ap_interp, hz);
            let mag = env * ap.sqrt() * tilt_gain(hz);
            // Fresh uncorrelated phase per OLA frame and bin from deterministic seed.
            let phase = seed_unit_phase(seed ^ 0xa076_1d64_78bd_642f, ola_idx + 1, k);
            let c = Complex::from_polar(mag, phase);
            spec_buf[k] = c;
            spec_buf[ola_n - k] = c.conj();
        }
        ifft.process_with_scratch(&mut spec_buf, &mut scratch);

        // Normalize this OLA frame's synthesized noise RMS to `target_stoch_rms`.
        let mut sq_sum = 0.0_f64;
        for (dst, c) in frame_time.iter_mut().zip(&spec_buf) {
            let v = c.re / ola_n as f64;
            *dst = v;
            sq_sum += v * v;
        }
        let raw_rms = (sq_sum / ola_n as f64).sqrt();
        if raw_rms <= 1e-18 {
            continue;
        }
        let gain = target_stoch_rms / raw_rms;

        let half_ola = ola_n / 2;
        for (k, &v) in frame_time.iter().enumerate() {
            if let Some(j) = (center + k)
                .checked_sub(half_ola)
                .filter(|&j| j < total_samples)
            {
                let w = ola_win[k];
                stoch_out[j] += v * gain * w;
                stoch_cov[j] += w * w;
            }
        }
    }

    // Combine harmonic and stochastic layers with exact COLA normalization and silence preservation.
    let mut out = Vec::with_capacity(total_samples);
    for i in 0..total_samples {
        let stoch = if stoch_cov[i] > 1e-9 {
            stoch_out[i] / stoch_cov[i].sqrt()
        } else {
            0.0
        };
        let combined = harmonic_out[i] + stoch;
        let sample = if combined.is_finite() && combined.abs() >= 1.0e-15 {
            combined.clamp(-2.0, 2.0) as f32
        } else {
            0.0
        };
        out.push(sample);
    }

    Ok(out)
}
