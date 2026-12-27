// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Source-routed WAV/buffer analyzers, calibration helpers, and percussion/low-register lanes.
use super::*;
use std::f64::consts::TAU;

/// Source-audio analysis for a predominantly monophonic guitar performance.
/// Cue packets contain only time, pitch, evidence metadata, and relative intensity —
/// never source PCM or phase.
pub fn analyze_guitar_wav(path: &Path) -> Result<Performance> {
    let mut wav = hound::WavReader::open(path)?;
    let spec = wav.spec();
    if spec.channels != 1
        || !valid_stage1_rate(spec.sample_rate)
        || wav.duration() == 0
        || wav.duration() > spec.sample_rate * 90
    {
        return Err("Expected a mono guitar WAV at 8–384 kHz, up to 90 seconds".into());
    }
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => wav
            .samples::<f32>()
            .collect::<std::result::Result<_, _>>()?,
        hound::SampleFormat::Int => {
            if !(8..=32).contains(&spec.bits_per_sample) {
                return Err(format!(
                    "Unsupported integer WAV bit depth {} (expected 8..=32)",
                    spec.bits_per_sample
                )
                .into());
            }
            let scale = 2_f32.powi(i32::from(spec.bits_per_sample) - 1);
            wav.samples::<i32>()
                .map(|v| v.map(|n| n as f32 / scale))
                .collect::<std::result::Result<_, _>>()?
        }
    };
    analyze_guitar(&samples, spec.sample_rate)
}

pub(super) fn is_continuously_driven_kind(kind: crate::studio_catalog::SourceRegenKind) -> bool {
    use crate::studio_catalog::SourceRegenKind;
    matches!(
        kind,
        SourceRegenKind::BowedLow
            | SourceRegenKind::BowedHigh
            | SourceRegenKind::WoodwindFlute
            | SourceRegenKind::WoodwindReed
            | SourceRegenKind::BrassBright
            | SourceRegenKind::BrassWarm
            | SourceRegenKind::KeyboardOrgan
            | SourceRegenKind::VoiceFemale
            | SourceRegenKind::VoiceMale
            | SourceRegenKind::VoiceEnsemble
    )
}

/// Calibrate per-hop `level_steps` for continuously driven families (bowed strings, woodwinds,
/// brass, sustained organs) against their steady non-decaying harmonic carrier RMS so performer
/// crescendos, decrescendos, and steady sustains reproduce without plucked-string ramp distortion.
pub(super) fn calibrate_sustained_level_steps(
    note: &Note,
    target_rms: &[f64],
    rate: u32,
    kind: crate::studio_catalog::SourceRegenKind,
) -> Vec<f64> {
    let n_frames = note.hz.len();
    if n_frames == 0 {
        return Vec::new();
    }
    let nyquist_margin = f64::from(rate) * 0.48;
    let median = median_of_slice(&note.hz);
    let modes = build_source_note_modes(note, median, kind);
    let inharm_b = crate::acoustics_physics::inharmonicity_b_for_source(kind);
    let mut sum_w_sq = 0.0_f64;
    for &(h, w, _) in &modes {
        let ratio = crate::acoustics_physics::stiff_string_ratio(h, inharm_b);
        if ratio * median < nyquist_margin {
            sum_w_sq += w * w;
        }
    }
    let carrier_rms = (1.53 * (0.5 * sum_w_sq).sqrt()).max(0.20);
    let mut steps: Vec<f64> = (0..n_frames)
        .map(|k| {
            let tgt = target_rms.get(k).copied().unwrap_or(0.0);
            (tgt / carrier_rms).clamp(0.0, 3.8)
        })
        .collect();
    for _ in 0..2 {
        let sm = smooth(&steps);
        for k in 0..n_frames {
            let tgt = target_rms.get(k).copied().unwrap_or(0.0);
            let pred = sm[k] * carrier_rms;
            if pred > 1e-5 {
                let corr = (tgt / pred).clamp(0.55, 1.75);
                steps[k] = (steps[k] * corr).clamp(0.0, 3.85);
            }
        }
    }
    steps
}

pub(super) fn calibrate_level_steps(
    note: &Note,
    target_rms: &[f64],
    rate: u32,
    hop_s: f64,
) -> Vec<f64> {
    let n_frames = note.hz.len();
    if n_frames == 0
        || rate == 0
        || !hop_s.is_finite()
        || hop_s <= 0.0
        || !note.start.is_finite()
        || !note.end.is_finite()
        || note.end <= note.start
    {
        return vec![0.0; n_frames];
    }
    let fs = f64::from(rate);
    let inv_fs_hop = 1.0 / (fs * hop_s);
    let max_count = (rate as usize).saturating_mul(90).max(1);
    let dur_s = (note.end - note.start).min(90.0);
    let count = ((dur_s * fs).round_ties_even().max(1.) as usize).min(max_count);
    let median = median_of_slice(&note.hz);
    let params = build_string_mode_params(note, median, fs);
    let (initial_strength, mid_repicks) =
        collect_note_repicks(note, count, fs, 0, false).unwrap_or_else(|_| (1.0, Vec::new()));

    let mut state = crate::string_state::StringState::new();
    state.repick(initial_strength, &params.weights);
    let mut rp_cursor = 0usize;
    let mut prefix_sq = Vec::with_capacity(count + 1);
    prefix_sq.push(0.0_f64);
    let mut acc_sq = 0.0_f64;
    for i in 0..count {
        let f = interp(&note.hz, i as f64 * inv_fs_hop);
        let modal_sum = state.tick_cached(f, fs, &params.sample_losses, &params.pickups);
        // Calibrate against the un-enveloped modal carrier so boundary ramps are not inverted.
        let out = 1.53 * modal_sum;
        acc_sq += out * out;
        prefix_sq.push(acc_sq);
        while rp_cursor < mid_repicks.len() && mid_repicks[rp_cursor].0 == i {
            state.repick(mid_repicks[rp_cursor].1, &params.weights);
            rp_cursor += 1;
        }
    }
    let hop_samples = (hop_s * fs).round().max(1.) as usize;
    let half_w = ((0.010 * fs).round() as usize).max(hop_samples);
    let mut unit_rms = vec![0.0_f64; n_frames];
    for (k, slot) in unit_rms.iter_mut().enumerate() {
        let center = (k * hop_samples).min(count - 1);
        let mut lo = center.saturating_sub(half_w);
        let mut hi = (center + half_w).min(count);
        if hi - lo < 2 * half_w && count >= 2 * half_w {
            if lo == 0 {
                hi = 2 * half_w;
            } else if hi == count {
                lo = count - 2 * half_w;
            }
        }
        let len = (hi - lo).max(1) as f64;
        *slot = ((prefix_sq[hi] - prefix_sq[lo]).max(0.0) / len).sqrt();
    }
    let mut steps = vec![0.0_f64; n_frames];
    let mut fallback = 0.0_f64;
    for k in 0..n_frames {
        let tgt = target_rms.get(k).copied().unwrap_or(0.0);
        if unit_rms[k] > 1e-3 {
            let g = (tgt / unit_rms[k]).clamp(0.0, 3.8);
            steps[k] = g;
            fallback = g;
        } else {
            steps[k] = (fallback * 0.9).clamp(0.0, 3.8);
            fallback = steps[k];
        }
    }
    // Two multiplicative deconvolution passes compensate for synthesize_dry()'s smooth() kernel.
    for _ in 0..2 {
        let sm = smooth(&steps);
        for k in 0..n_frames {
            let tgt = target_rms.get(k).copied().unwrap_or(0.0);
            let pred = sm[k] * unit_rms[k];
            if pred > 1e-5 && unit_rms[k] > 2e-3 {
                let corr = (tgt / pred).clamp(0.5, 1.85);
                steps[k] = (steps[k] * corr).clamp(0.0, 3.85);
            }
        }
    }
    steps
}

/// Calibrate per-hop `level_steps` for non-guitar struck/plucked source families (`KeyboardStruck`,
/// `PluckedBass`, extended harp/mallets) against the exact `build_source_note_modes` modal carrier
/// rendered by `synthesize_non_voice_dry_cancellable`, avoiding double decay compensation in tails.
pub(super) fn calibrate_source_struck_level_steps(
    note: &Note,
    target_rms: &[f64],
    rate: u32,
    hop_s: f64,
    kind: crate::studio_catalog::SourceRegenKind,
) -> Vec<f64> {
    let n_frames = note.hz.len();
    if n_frames == 0
        || rate == 0
        || !hop_s.is_finite()
        || hop_s <= 0.0
        || !note.start.is_finite()
        || !note.end.is_finite()
        || note.end <= note.start
    {
        return vec![0.0; n_frames];
    }
    let fs = f64::from(rate);
    let inv_fs = 1.0 / fs;
    let inv_fs_hop = 1.0 / (fs * hop_s);
    let nyquist_margin = fs * 0.48;
    let max_count = (rate as usize).saturating_mul(90).max(1);
    let dur_s = (note.end - note.start).min(90.0);
    let count = ((dur_s * fs).round_ties_even().max(1.) as usize).min(max_count);
    let median = median_of_slice(&note.hz);
    let modes = build_source_note_modes(note, median, kind);
    let inharm_b = crate::acoustics_physics::inharmonicity_b_for_source(kind);
    let use_repick_modes = note.re_picks.is_some();
    let (initial_strength, mid_repicks) = if use_repick_modes {
        collect_note_repicks(note, count, fs, 0, false).unwrap_or_else(|_| (1.0, Vec::new()))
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
                crate::string_state::Mode::new_with_inharmonicity(h, w, d, inharm_b, fs)
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut rp_cursor = 0usize;
    let mut cycles = 0.0_f64;
    let mut prefix_sq = Vec::with_capacity(count + 1);
    prefix_sq.push(0.0_f64);
    let mut acc_sq = 0.0_f64;
    for i in 0..count {
        let t = i as f64 * inv_fs;
        let f = interp(&note.hz, i as f64 * inv_fs_hop);
        cycles += f;
        let phase = TAU * cycles * inv_fs;
        let modal_sum = if !use_repick_modes {
            let mut sum = 0.0_f64;
            for &(_, w, d, ratio) in &precomputed_modes {
                if ratio * f >= nyquist_margin {
                    continue;
                }
                sum += w * (ratio * phase).sin() * (-d * t).exp();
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
                .map(|m| m.advance(f, fs, kick))
                .sum::<f64>()
        };
        let out = 1.53 * modal_sum;
        acc_sq += out * out;
        prefix_sq.push(acc_sq);
    }
    let hop_samples = (hop_s * fs).round().max(1.) as usize;
    let half_w = ((0.010 * fs).round() as usize).max(hop_samples);
    let mut unit_rms = vec![0.0_f64; n_frames];
    for (k, slot) in unit_rms.iter_mut().enumerate() {
        let center = (k * hop_samples).min(count - 1);
        let mut lo = center.saturating_sub(half_w);
        let mut hi = (center + half_w).min(count);
        if hi - lo < 2 * half_w && count >= 2 * half_w {
            if lo == 0 {
                hi = 2 * half_w;
            } else if hi == count {
                lo = count - 2 * half_w;
            }
        }
        let len = (hi - lo).max(1) as f64;
        *slot = ((prefix_sq[hi] - prefix_sq[lo]).max(0.0) / len).sqrt();
    }
    let eff_unit_at = |k: usize, g: f64, onset_ref: f64| -> f64 {
        if use_repick_modes {
            return unit_rms[k];
        }
        let cue_growth = (g / onset_ref.max(1e-4)).clamp(0.0, 4.0);
        let sr = ((cue_growth - 0.90) / 0.80).clamp(0.0, 1.0);
        if sr <= 0.0 {
            return unit_rms[k];
        }
        let tk = k as f64 * hop_s;
        let fk = note.hz[k];
        let mut raw_pw = 0.0_f64;
        let mut rel_pw = 0.0_f64;
        for &(h, w, d, ratio) in &precomputed_modes {
            if ratio * fk >= nyquist_margin {
                continue;
            }
            let a_raw = 1.53 * w * (-d * tk).exp();
            let eff_d = if h <= 1.5 {
                d * (1.0 - 0.92 * sr)
            } else {
                d * (1.0 - 0.65 * sr)
            };
            let a_rel = 1.53 * w * (-eff_d * tk).exp();
            raw_pw += 0.5 * a_raw * a_raw;
            rel_pw += 0.5 * a_rel * a_rel;
        }
        if unit_rms[k] > 1e-4 && raw_pw > 1e-12 {
            unit_rms[k] * (rel_pw / raw_pw).sqrt()
        } else {
            rel_pw.sqrt()
        }
    };

    let mut onset_seed = 0.0_f64;
    for (k, &ur) in unit_rms.iter().enumerate().take(n_frames.min(12)) {
        let tgt = target_rms.get(k).copied().unwrap_or(0.0);
        if ur > 1e-3 {
            onset_seed = onset_seed.max((tgt / ur).clamp(0.0, 3.8));
        }
    }
    let mut onset_ref = onset_seed.max(1e-4);
    let mut steps = vec![0.0_f64; n_frames];
    for pass in 0..2 {
        for (k, step_slot) in steps.iter_mut().enumerate().take(n_frames) {
            let tgt = target_rms.get(k).copied().unwrap_or(0.0);
            if tgt <= 1e-7 {
                *step_slot = 0.0;
                continue;
            }
            let mut lo = 0.0_f64;
            let mut hi = 3.85_f64;
            for _ in 0..18 {
                let mid = 0.5 * (lo + hi);
                let pred = mid * eff_unit_at(k, mid, onset_ref);
                if pred < tgt {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            *step_slot = 0.5 * (lo + hi);
        }
        if pass == 0 {
            let sm0 = smooth(&steps);
            onset_ref = sm0
                .iter()
                .take(12)
                .copied()
                .fold(0.0_f64, f64::max)
                .max(1e-4);
        }
    }
    for _ in 0..2 {
        let sm = smooth(&steps);
        let onset_sm = sm
            .iter()
            .take(12)
            .copied()
            .fold(0.0_f64, f64::max)
            .max(1e-4);
        for k in 0..n_frames {
            let tgt = target_rms.get(k).copied().unwrap_or(0.0);
            let pred = sm[k] * eff_unit_at(k, sm[k], onset_sm);
            if pred > 1e-6 {
                let corr = (tgt / pred).sqrt().clamp(0.70, 1.42);
                steps[k] = (steps[k] * corr).clamp(0.0, 3.85);
            }
        }
    }
    steps
}

/// Source-aware Stage 1 cue analyzer dispatcher (Audit H09).
/// Preserves `analyze_guitar` untouched for guitar/mid-range pitched sources while routing
/// low-register bass sources to the sub-75 Hz extractor and percussion to the unpitched
/// transient extractor.
pub fn analyze_for_source(
    input: &[f32],
    rate: u32,
    source: &crate::studio_catalog::SourceEntry,
) -> Result<(Performance, &'static str)> {
    analyze_for_source_cancellable(input, rate, source, None)
}

/// Cooperative-cancellable Stage 1 cue analyzer dispatcher (`A15`).
pub fn analyze_for_source_cancellable(
    input: &[f32],
    rate: u32,
    source: &crate::studio_catalog::SourceEntry,
    cancel: Option<&crate::app_jobs::CancellationToken>,
) -> Result<(Performance, &'static str)> {
    if cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled) {
        return Err("Stage 1 cue analysis cancelled".into());
    }
    let cap = source_analysis_capability(source);
    let perf = match cap {
        SourceAnalysisCapability::GuitarPitched => {
            analyze_guitar_for_source_cancellable(input, rate, Some(source), cancel)?
        }
        SourceAnalysisCapability::NeutralSingleSourcePitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 32.0,
                max_f0: 2200.0,
                hp_hz: 24.0,
                max_eval_hz_cap: 6000.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::PluckedExtendedPitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 30.0,
                max_f0: 3200.0,
                hp_hz: 24.0,
                max_eval_hz_cap: 7000.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::LowRegisterBassPitched => analyze_yin_pitched_band(
            input, rate, 6000.0, 30, 480, 28.0, 420.0, 22.0, 0.24, None, cancel,
        )?,
        SourceAnalysisCapability::BowedLowWidePitched => analyze_yin_pitched_band(
            input,
            rate,
            12000.0,
            60,
            720,
            36.0,
            1600.0,
            28.0,
            0.22,
            Some(source.regen_model.family_kind),
            cancel,
        )?,
        SourceAnalysisCapability::BowedHighPitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 125.0,
                max_f0: 3200.0,
                hp_hz: 95.0,
                max_eval_hz_cap: 7500.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::WoodwindFlutePitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 120.0,
                max_f0: 4200.0,
                hp_hz: 95.0,
                max_eval_hz_cap: 7800.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::WoodwindReedPitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 28.0,
                max_f0: 1800.0,
                hp_hz: 22.0,
                max_eval_hz_cap: 6000.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::BrassPitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 28.0,
                max_f0: 1600.0,
                hp_hz: 22.0,
                max_eval_hz_cap: 6000.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::KeyboardStruckPitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 27.5,
                max_f0: 4200.0,
                hp_hz: 22.0,
                max_eval_hz_cap: 7800.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::KeyboardSustainedPitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 32.0,
                max_f0: 4200.0,
                hp_hz: 25.0,
                max_eval_hz_cap: 7800.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::PitchedPercussionModal => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 55.0,
                max_f0: 4200.0,
                hp_hz: 42.0,
                max_eval_hz_cap: 7800.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::SoloVoice => {
            crate::voice_model::analyze_solo_voice_performance_cancellable(input, rate, cancel)?
        }
        SourceAnalysisCapability::UnpitchedPercussionTransient => {
            analyze_unpitched_percussion_cancellable(input, rate, cancel)?
        }
        SourceAnalysisCapability::Unsupported => {
            return Err(format!(
                "Multi-source ensemble '{}' ({}) is outside VectraCraft's single-source Stage 1 scope; select a solo source profile.",
                source.name, source.id
            )
            .into());
        }
    };
    Ok((perf, cap.analyzer_label()))
}

/// Low-register pitched bass cue extractor (28-420 Hz, 22 Hz HPF, source-free).
/// Designed for 4/5-string electric bass and upright bass without modifying the
/// authoritative guitar analyzer (`analyze_guitar`).
pub fn analyze_low_register_bass(input: &[f32], rate: u32) -> Result<Performance> {
    analyze_yin_pitched_band(
        input, rate, 6000.0, 30, 480, 28.0, 420.0, 22.0, 0.24, None, None,
    )
}

/// Wide-register bowed-low cue extractor (36-1600 Hz, 28 Hz HPF, source-free) for double bass
/// arco (down to E1 ~41.2 Hz), cello (C2 ~65.4 Hz), and viola (up through 880+ Hz) without
/// ceiling clipping or octave folding (Audit F12).
pub fn analyze_bowed_low(input: &[f32], rate: u32) -> Result<Performance> {
    analyze_yin_pitched_band(
        input,
        rate,
        12000.0,
        60,
        720,
        36.0,
        1600.0,
        28.0,
        0.22,
        Some(crate::studio_catalog::SourceRegenKind::BowedLow),
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn analyze_yin_pitched_band(
    input: &[f32],
    rate: u32,
    fs: f64,
    hop_ds: usize,
    win_ds: usize,
    min_f0: f64,
    max_f0: f64,
    hp_hz: f64,
    cmndf_threshold: f64,
    sustained_kind: Option<crate::studio_catalog::SourceRegenKind>,
    cancel: Option<&crate::app_jobs::CancellationToken>,
) -> Result<Performance> {
    if !valid_stage1_rate(rate)
        || input.is_empty()
        || input.len() > rate as usize * 90
        || input.iter().any(|v| !v.is_finite() || v.abs() > 4.)
        || !fs.is_finite()
        || fs <= 0.0
        || hop_ds == 0
        || win_ds < 128
        || !min_f0.is_finite()
        || !max_f0.is_finite()
        || min_f0 <= 0.0
        || max_f0 <= min_f0
        || !hp_hz.is_finite()
        || hp_hz <= 0.0
        || !cmndf_threshold.is_finite()
        || cmndf_threshold <= 0.0
    {
        return Err("Invalid pitched-band input".into());
    }
    let hop_s = hop_ds as f64 / fs;
    let ratio = f64::from(rate) / fs;
    let cutoff = 0.42 / ratio.max(1.0);
    let half_taps: isize = if rate <= 96_000 {
        16
    } else {
        ((4.0 * ratio).ceil() as isize).clamp(16, 256)
    };
    let win_denom = (half_taps + 1) as f64;
    let mut smooth_dc = 0.0_f64;
    let hp = 1.0 - (-TAU * hp_hz / fs).exp();
    let ds_len = (input.len() as f64 / ratio).ceil() as usize;
    let mut s = Vec::with_capacity(ds_len + 1);
    for i in 0..ds_len {
        if i.is_multiple_of(2048)
            && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
        {
            return Err("Pitched-band analysis cancelled".into());
        }
        let t = i as f64 * ratio;
        let c = t.floor() as isize;
        let mut v = 0.0;
        let mut wsum = 0.0;
        for j in -half_taps..=half_taps {
            let d = (c + j) as f64 - t;
            let w = 0.5 + 0.5 * (PI * d / win_denom).cos();
            let h = if d.abs() < 1e-12 {
                2.0 * cutoff
            } else {
                (TAU * cutoff * d).sin() / (PI * d)
            };
            if let Some(&a) = input.get((c + j) as usize) {
                v += f64::from(a) * h * w;
                wsum += h * w;
            }
        }
        let v = if wsum.abs() > 1e-6 { v / wsum } else { 0.0 };
        smooth_dc += hp * (v - smooth_dc);
        if smooth_dc.abs() < 1.0e-30 {
            smooth_dc = 0.0;
        }
        s.push(v - smooth_dc);
    }

    let frame_count = s.len().div_ceil(hop_ds);
    let half = win_ds / 2;
    let min_lag = ((fs / max_f0).floor() as usize).max(4);
    let max_lag = ((fs / min_f0).ceil() as usize).min(half.saturating_sub(1));
    if min_lag > max_lag {
        return Err("Invalid pitched-band lag bounds".into());
    }
    let mut diff = vec![0.0_f64; max_lag + 1];
    let mut cmndf = vec![1.0_f64; max_lag + 1];
    let rms_half_win = ((fs * 0.006).round() as usize).max(16);
    let raw_half_win = ((f64::from(rate) * 0.006).round() as usize).max(16);

    let mut frame_rms = Vec::with_capacity(frame_count);
    let mut raw_frame_rms = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        let center = i * hop_ds;
        let r_lo = center.saturating_sub(rms_half_win);
        let r_hi = (center + rms_half_win).min(s.len());
        let rms = if r_hi > r_lo {
            (s[r_lo..r_hi].iter().map(|v| v * v).sum::<f64>() / (r_hi - r_lo) as f64).sqrt()
        } else {
            0.0
        };
        frame_rms.push(rms);

        let raw_c = ((i as f64 * hop_s * f64::from(rate)).round() as usize).min(input.len());
        let a_lo = raw_c.saturating_sub(raw_half_win);
        let a_hi = (raw_c + raw_half_win).min(input.len());
        let a_rms = if a_hi > a_lo {
            (input[a_lo..a_hi]
                .iter()
                .map(|&v| f64::from(v) * f64::from(v))
                .sum::<f64>()
                / (a_hi - a_lo) as f64)
                .sqrt()
        } else {
            0.0
        };
        raw_frame_rms.push(a_rms);
    }

    let max_rms = frame_rms.iter().copied().fold(0.0_f64, f64::max);
    let mut sorted_rms = frame_rms.clone();
    sorted_rms.sort_by(|a, b| a.total_cmp(b));
    let p05_rms = if sorted_rms.is_empty() {
        0.0
    } else {
        sorted_rms[(sorted_rms.len() * 5 / 100).min(sorted_rms.len() - 1)]
    };
    let gate_rms = (max_rms * 0.015).max(p05_rms * 2.8).clamp(0.00045, 0.0095);
    let silence_rms = (gate_rms * 0.65).max(0.00028);

    let mut frame_f0: Vec<Option<f64>> = Vec::with_capacity(frame_count);
    let mut frame_half_ok = vec![false; frame_count];

    for i in 0..frame_count {
        if i.is_multiple_of(32)
            && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
        {
            return Err("Pitched-band analysis cancelled".into());
        }
        let rms = frame_rms[i];
        if rms < gate_rms {
            frame_f0.push(None);
            continue;
        }
        let center = i * hop_ds;
        let win_start = center.saturating_sub(half);
        if win_start + win_ds > s.len() {
            frame_f0.push(None);
            continue;
        }
        let win = &s[win_start..win_start + win_ds];
        // Pre-onset silence guard: YIN integrates over `win[..half]`. Require active signal in
        // `win[..half]` so pre-attack silence never hallucinates pitch before physical onset.
        let half_rms = (win[..half].iter().map(|v| v * v).sum::<f64>() / half as f64).sqrt();
        if half_rms < gate_rms * 0.55 {
            frame_f0.push(None);
            continue;
        }
        frame_half_ok[i] = true;

        for tau in 1..=max_lag {
            let mut sum = 0.0;
            for k in 0..half {
                let d = win[k] - win[k + tau];
                sum += d * d;
            }
            diff[tau] = sum;
        }
        let mut running = 0.0;
        for tau in 1..=max_lag {
            running += diff[tau];
            cmndf[tau] = if running > 1e-18 {
                diff[tau] * (tau as f64) / running
            } else {
                1.0
            };
        }
        let mut best_tau: Option<usize> = None;
        let mut tau = min_lag;
        while tau <= max_lag {
            if cmndf[tau] < cmndf_threshold {
                while tau < max_lag && cmndf[tau + 1] < cmndf[tau] {
                    tau += 1;
                }
                let mut chosen_tau = tau;
                // YIN half-period disambiguation (de Cheveigne & Kawahara 2002): when H1 decays
                // below H2 (e.g. contrabass/bass release tails), T0/2 can dip below threshold with
                // elevated residual CMNDF (>= 0.075 from phase-inverted odd harmonics) while true
                // period T0 = 2 * tau has a substantially deeper period minimum AND real spectral
                // amplitude at 0.5*f_cur or 1.5*f_cur (preventing sub-octave drops on bow jitter).
                if cmndf[chosen_tau] >= 0.075 && chosen_tau * 2 <= max_lag {
                    let sub_lo = (chosen_tau * 2).saturating_sub(3).max(min_lag);
                    let sub_hi = (chosen_tau * 2 + 3).min(max_lag);
                    if let Some(t2) =
                        (sub_lo..=sub_hi).min_by(|&a, &b| cmndf[a].total_cmp(&cmndf[b]))
                    {
                        if cmndf[t2] < cmndf_threshold
                            && cmndf[t2] + 0.040 < cmndf[chosen_tau] * 0.60
                        {
                            let dft_amp = |freq_hz: f64| -> f64 {
                                let w_ang = TAU * freq_hz / fs;
                                let (mut re, mut im) = (0.0_f64, 0.0_f64);
                                for (idx_s, &sample_v) in win.iter().enumerate() {
                                    let ph = w_ang * idx_s as f64;
                                    re += sample_v * ph.cos();
                                    im -= sample_v * ph.sin();
                                }
                                (re * re + im * im).sqrt()
                            };
                            let f_cur = fs / chosen_tau as f64;
                            let a_cur = dft_amp(f_cur);
                            let a_sub1 = dft_amp(0.5 * f_cur);
                            let a_sub3 = dft_amp(1.5 * f_cur);
                            if a_cur > 1e-9
                                && (a_sub1 >= a_cur * 0.08
                                    || (a_sub1 >= a_cur * 0.03 && a_sub3 >= a_cur * 0.12))
                            {
                                chosen_tau = t2;
                            }
                        }
                    }
                }
                best_tau = Some(chosen_tau);
                break;
            }
            tau += 1;
        }
        let f0 = best_tau.and_then(|t0| {
            let refined = if t0 > min_lag && t0 < max_lag {
                let y0 = cmndf[t0 - 1];
                let y1 = cmndf[t0];
                let y2 = cmndf[t0 + 1];
                let denom = y0 - 2.0 * y1 + y2;
                if denom.abs() > 1e-12 {
                    (t0 as f64) + (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
                } else {
                    t0 as f64
                }
            } else {
                t0 as f64
            };
            let hz = fs / refined;
            if (min_f0..=max_f0).contains(&hz) {
                Some(hz)
            } else {
                None
            }
        });
        frame_f0.push(f0);
    }

    // Bounded <= 2-frame (10 ms) edge backfill ONLY where reference-half energy is already active
    // (replaces the earlier 8-frame blind smear into unvoiced bow/finger noise).
    for _ in 0..2 {
        let prev = frame_f0.clone();
        for i in 0..frame_count {
            if prev[i].is_none() && frame_rms[i] >= gate_rms * 1.6 && frame_half_ok[i] {
                if i + 1 < frame_count && prev[i + 1].is_some() {
                    frame_f0[i] = prev[i + 1];
                } else if i > 0 && prev[i - 1].is_some() {
                    frame_f0[i] = prev[i - 1];
                }
            }
        }
    }

    // 3-point single-frame pitch glitch suppressor (preserves continuous bends, slides, and vibrato).
    let raw_f0 = frame_f0.clone();
    for i in 1..frame_count.saturating_sub(1) {
        if let (Some(lp), Some(cp), Some(rp)) = (raw_f0[i - 1], raw_f0[i], raw_f0[i + 1]) {
            if cents_diff(cp, lp).abs() > 72.0
                && cents_diff(cp, rp).abs() > 72.0
                && cents_diff(lp, rp).abs() < 35.0
            {
                frame_f0[i] = Some(0.5 * (lp + rp));
            }
        }
    }

    // Bridge <= 3-frame (15 ms) bow-change or vibrato micro-dropouts inside active energy when
    // flanking pitches agree within < 85 cents.
    let mut k = 0usize;
    while k < frame_count {
        if frame_f0[k].is_some() {
            k += 1;
            continue;
        }
        let gap_a = k;
        while k < frame_count && frame_f0[k].is_none() {
            k += 1;
        }
        let gap_len = k - gap_a;
        if gap_a > 0
            && k < frame_count
            && gap_len <= 3
            && (gap_a..k).all(|m| frame_rms[m] >= gate_rms)
        {
            if let (Some(l_hz), Some(r_hz)) = (frame_f0[gap_a - 1], frame_f0[k]) {
                if cents_diff(l_hz, r_hz).abs() < 85.0 {
                    for off in 0..gap_len {
                        let frac = (off + 1) as f64 / (gap_len + 1) as f64;
                        frame_f0[gap_a + off] = Some(l_hz + (r_hz - l_hz) * frac);
                    }
                }
            }
        }
    }

    // Causal harmonic-comb onset backtrack for thick bowed/low strings: during the first 4-8
    // fundamental periods of bow-hair engagement (e.g. cello C2/C3, contrabass E1/E2), torsional
    // slip-stick motion and body modes above the Helmholtz resonance excite upper harmonics (H3..H18)
    // of `f0` before time-domain YIN CMNDF settles on the fundamental period. Prune orphan <7-frame
    // (<35 ms) bow-catch fragments that note assembly would discard anyway, stabilize initial <=40 ms
    // bow-pressure YIN lag skew when settled-pitch harmonic comb clearly dominates, and backtrack up
    // to 18 frames (90 ms) ONLY where local RMS proves active excitation AND Hann-windowed DFT
    // harmonic-comb share at `h * onset_ref_hz` (h = 1..=18) >= 0.45.
    let base_comb_win_ds = ((fs * 0.040).round() as usize).clamp(128, win_ds);
    let local_comb_share_ds = |center_sample: usize, f0_hz: f64| -> f64 {
        if f0_hz <= 0.0 || s.len() < 64 {
            return 0.0;
        }
        let period_win_ds = ((3.0 * fs / f0_hz).round() as usize).clamp(base_comb_win_ds, win_ds);
        let comb_half_ds = period_win_ds / 2;
        let lo = center_sample.saturating_sub(comb_half_ds);
        let hi = (lo + period_win_ds).min(s.len());
        let seg = &s[lo..hi];
        let n = seg.len();
        if n < 64 {
            return 0.0;
        }
        let mut wseg = Vec::with_capacity(n);
        let mut tot_pw = 0.0_f64;
        let denom = (n - 1) as f64;
        for (idx_s, &sv) in seg.iter().enumerate() {
            let hw = 0.5 - 0.5 * (TAU * idx_s as f64 / denom).cos();
            let wv = sv * hw;
            wseg.push(wv);
            tot_pw += wv * wv;
        }
        tot_pw *= n as f64 * 0.5;
        if tot_pw <= 1e-16 {
            return 0.0;
        }
        let nyq_eval = 0.44 * fs;
        let mut harm_pw = 0.0_f64;
        let mut low_harm_pw = 0.0_f64;
        for h in 1..=18usize {
            let fh = h as f64 * f0_hz;
            if fh >= nyq_eval {
                break;
            }
            let df_step = (fh * 0.018).clamp(1.5, 12.0);
            let mut best_lobe = 0.0_f64;
            for df_off in [-df_step, 0.0, df_step] {
                let f_probe = fh + df_off;
                if f_probe <= 15.0 || f_probe >= nyq_eval {
                    continue;
                }
                let w = TAU * f_probe / fs;
                let (mut re, mut im) = (0.0_f64, 0.0_f64);
                for (idx_s, &wv) in wseg.iter().enumerate() {
                    let ph = w * idx_s as f64;
                    re += wv * ph.cos();
                    im -= wv * ph.sin();
                }
                best_lobe = best_lobe.max(re * re + im * im);
            }
            let h_energy = 2.0 * best_lobe;
            harm_pw += h_energy;
            if h <= 4 {
                low_harm_pw += h_energy;
            }
        }
        if low_harm_pw < tot_pw * 0.025 {
            return 0.0;
        }
        (harm_pw / tot_pw).clamp(0.0, 1.0)
    };

    // Clear orphan <7-frame runs before onset backtracking so discarded sub-octave bow-catch blips
    // cannot block true fundamental onset backtracking.
    let mut prune_idx = 0usize;
    while prune_idx < frame_count {
        let Some(first_p) = frame_f0[prune_idx] else {
            prune_idx += 1;
            continue;
        };
        let r_start = prune_idx;
        let mut prev_p = first_p;
        prune_idx += 1;
        while prune_idx < frame_count {
            if let Some(p) = frame_f0[prune_idx] {
                if cents_diff(p, prev_p).abs() <= 90.0 {
                    prev_p = p;
                    prune_idx += 1;
                    continue;
                }
            }
            break;
        }
        if prune_idx - r_start < 7 {
            for slot in &mut frame_f0[r_start..prune_idx] {
                *slot = None;
            }
        }
    }

    let seed_f0 = frame_f0.clone();
    let mut scan = 0usize;
    while scan < frame_count {
        let Some(first_p) = seed_f0[scan] else {
            scan += 1;
            continue;
        };
        let run_start = scan;
        let mut prev_p = first_p;
        scan += 1;
        while scan < frame_count {
            if let Some(p) = seed_f0[scan] {
                if cents_diff(p, prev_p).abs() <= 90.0 {
                    prev_p = p;
                    scan += 1;
                    continue;
                }
            }
            break;
        }
        let run_end = scan;
        let run_len = run_end - run_start;
        if run_len >= 10 {
            let (ref_lo, ref_hi) = if run_len >= 16 {
                (run_start + 8, (run_start + 40).min(run_end))
            } else {
                (run_start, (run_start + 7).min(run_end))
            };
            let settled_vals: Vec<f64> =
                seed_f0[ref_lo..ref_hi].iter().filter_map(|&x| x).collect();
            let onset_ref_hz = dsp::median(&settled_vals);
            if run_len >= 16 && onset_ref_hz > 0.0 {
                let check_end = (run_start + 8).min(run_end);
                for (idx, slot) in frame_f0
                    .iter_mut()
                    .enumerate()
                    .take(check_end)
                    .skip(run_start)
                {
                    if let Some(raw_p) = *slot {
                        let dev_c = cents_diff(raw_p, onset_ref_hz).abs();
                        if (50.0..=165.0).contains(&dev_c) {
                            let ref_share = local_comb_share_ds(idx * hop_ds, onset_ref_hz);
                            let raw_share = local_comb_share_ds(idx * hop_ds, raw_p);
                            if ref_share >= 0.55 && ref_share >= raw_share + 0.06 {
                                *slot = Some(onset_ref_hz);
                            }
                        }
                    }
                }
            }
            let run_peak_rms = frame_rms[run_start..run_end]
                .iter()
                .copied()
                .fold(0.0_f64, f64::max);
            let min_onset_rms = (gate_rms * 2.0).max(run_peak_rms * 0.075);
            for step in 1..=18usize {
                let Some(idx) = run_start.checked_sub(step) else {
                    break;
                };
                if frame_f0[idx].is_some() || frame_rms[idx] < min_onset_rms {
                    break;
                }
                if local_comb_share_ds(idx * hop_ds, onset_ref_hz) >= 0.45 {
                    frame_f0[idx] = Some(onset_ref_hz);
                } else {
                    break;
                }
            }
        }
    }

    let mut frame_evidence = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        let status = if frame_rms[i] < silence_rms {
            EvidenceStatus::Silence
        } else if frame_f0[i].is_some() {
            EvidenceStatus::Supported
        } else {
            EvidenceStatus::Uncertain
        };
        frame_evidence.push(FrameEvidence {
            time_s: i as f64 * hop_s,
            level_rms: frame_rms[i],
            status,
            selected_hz: frame_f0[i],
            tonal_fraction: if frame_f0[i].is_some() { 0.92 } else { 0.0 },
            hypotheses: Vec::new(),
        });
    }

    let mut notes = Vec::new();
    let duration_s = input.len() as f64 / f64::from(rate);
    let min_note_peak_rms = gate_rms * 2.1;
    let mut i = 0usize;
    while i < frame_count {
        let Some(first_hz) = frame_f0[i] else {
            i += 1;
            continue;
        };
        let start_idx = i;
        let mut hz_vec = vec![first_hz];
        let mut last_hz = first_hz;
        let mut j = i + 1;
        while j < frame_count {
            if let Some(hz) = frame_f0[j] {
                let cents = 1200.0 * (hz / last_hz).log2().abs();
                if cents > 90.0 {
                    break;
                }
                hz_vec.push(hz);
                last_hz = hz;
                j += 1;
            } else {
                break;
            }
        }
        let seg_peak_rms = frame_rms[start_idx..j]
            .iter()
            .copied()
            .fold(0.0_f64, f64::max);
        if hz_vec.len() >= 7 && seg_peak_rms >= min_note_peak_rms {
            let start_s = (start_idx as f64 * hop_s).clamp(0.0, duration_s);
            let end_s = (j as f64 * hop_s).min(duration_s);
            if end_s > start_s + 0.030 {
                let mut note = Note {
                    string_id: None,
                    re_picks: None,
                    start: start_s,
                    end: end_s,
                    hz: hz_vec,
                    level_steps: vec![0.1; j - start_idx],
                    _accent: None,
                    shape: Shape::default(),
                };
                note.level_steps = if let Some(kind) = sustained_kind {
                    calibrate_sustained_level_steps(&note, &raw_frame_rms[start_idx..j], rate, kind)
                } else {
                    calibrate_source_struck_level_steps(
                        &note,
                        &raw_frame_rms[start_idx..j],
                        rate,
                        hop_s,
                        crate::studio_catalog::SourceRegenKind::PluckedBass,
                    )
                };
                notes.push(note);
            }
        }
        i = j;
    }

    Ok(Performance {
        rate,
        samples: input.len(),
        hop_s,
        notes,
        frame_evidence,
        voice_track: None,
    })
}

/// Unpitched percussion transient cue extractor (source-free broadband hit envelope).
/// Extracts transient onset times and RMS decay envelopes with `unpitched_transient = true`
/// so Stage 1 synthesizes deterministic broadband percussion transients with 0% false voicing.
pub fn analyze_unpitched_percussion(input: &[f32], rate: u32) -> Result<Performance> {
    analyze_unpitched_percussion_cancellable(input, rate, None)
}

fn analyze_unpitched_percussion_cancellable(
    input: &[f32],
    rate: u32,
    cancel: Option<&crate::app_jobs::CancellationToken>,
) -> Result<Performance> {
    if !valid_stage1_rate(rate)
        || input.is_empty()
        || input.len() > rate as usize * 90
        || input.iter().any(|v| !v.is_finite() || v.abs() > 4.)
    {
        return Err("Invalid percussion input".into());
    }
    const HOP_S: f64 = 0.005;
    let hop = ((f64::from(rate) * HOP_S).round() as usize).max(1);
    let win = hop * 2; // 10 ms RMS window
    let frame_count = input.len().div_ceil(hop);
    let mut energies = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        if i.is_multiple_of(64)
            && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
        {
            return Err("Percussion analysis cancelled".into());
        }
        let pos = i * hop;
        let end = (pos + win).min(input.len());
        let rms = if end > pos {
            (input[pos..end]
                .iter()
                .map(|&v| f64::from(v) * f64::from(v))
                .sum::<f64>()
                / (end - pos) as f64)
                .sqrt()
        } else {
            0.0
        };
        energies.push(rms);
    }

    let mut frame_evidence = Vec::with_capacity(frame_count);
    for (i, &rms) in energies.iter().enumerate() {
        frame_evidence.push(FrameEvidence {
            time_s: i as f64 * HOP_S,
            level_rms: rms,
            status: if rms < 0.005 {
                EvidenceStatus::Silence
            } else {
                EvidenceStatus::OutOfTarget
            },
            selected_hz: None,
            tonal_fraction: 0.0,
            hypotheses: Vec::new(),
        });
    }

    let duration_s = input.len() as f64 / f64::from(rate);
    let mut notes = Vec::new();
    let min_gap_frames = 8usize; // 40 ms refractory
    let mut last_onset: Option<usize> = None;
    for i in 0..energies.len() {
        let prev = if i == 0 { 0.0 } else { energies[i - 1] };
        let curr = energies[i];
        if curr > 0.025 && curr > prev * 2.5 && last_onset.is_none_or(|l| i >= l + min_gap_frames) {
            last_onset = Some(i);
            let start_frame = if i > 0 && prev > 0.010 { i - 1 } else { i };
            let peak_rms = curr
                .max(energies.get(i + 1).copied().unwrap_or(0.0))
                .max(0.03);
            let floor = (peak_rms * 0.08).max(0.005);
            let mut end_frame = (start_frame + 5).min(energies.len());
            while end_frame < energies.len()
                && end_frame < start_frame + 50
                && energies[end_frame] > floor
            {
                end_frame += 1;
            }
            let steps: Vec<f64> = energies[start_frame..end_frame]
                .iter()
                .map(|&e| (e * 1.15).clamp(0.005, 3.5))
                .collect();
            if !steps.is_empty() {
                let start_s = (start_frame as f64 * HOP_S).clamp(0.0, duration_s);
                let end_s = ((end_frame as f64 * HOP_S).max(start_s + 0.025)).min(duration_s);
                if end_s > start_s + 0.010 {
                    notes.push(Note {
                        string_id: None,
                        re_picks: None,
                        start: start_s,
                        end: end_s,
                        hz: vec![180.0; steps.len()],
                        level_steps: steps,
                        _accent: None,
                        shape: Shape {
                            mode_weights: BTreeMap::new(),
                            decay_per_second: BTreeMap::new(),
                            unpitched_transient: true,
                        },
                    });
                }
            }
        }
    }

    Ok(Performance {
        rate,
        samples: input.len(),
        hop_s: HOP_S,
        notes,
        frame_evidence,
        voice_track: None,
    })
}
