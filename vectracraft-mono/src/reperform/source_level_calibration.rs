// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Source-aware note level-step calibration spoke.
use super::*;
use std::f64::consts::TAU;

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
