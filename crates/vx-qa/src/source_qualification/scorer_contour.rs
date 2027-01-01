// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Independent frame-level pitch-coverage and continuous reference-vs-dry contour scorers.

use super::super::types::{ContourEvaluationReport, PitchCoverageReport};
use super::{cents_diff, compute_audio_pitch_frames_for_capability};
use vx_reperform::reperform::SourceAnalysisCapability;

fn pearson_corr(xs: &[f64], ys: &[f64]) -> Option<f64> {
    if xs.len() != ys.len() || xs.len() < 3 {
        return None;
    }
    if xs.iter().any(|x| !x.is_finite()) || ys.iter().any(|y| !y.is_finite()) {
        return None;
    }
    let n = xs.len() as f64;
    let mx = xs.iter().sum::<f64>() / n;
    let my = ys.iter().sum::<f64>() / n;
    let mut num = 0.0_f64;
    let mut vx = 0.0_f64;
    let mut vy = 0.0_f64;
    for (&x, &y) in xs.iter().zip(ys.iter()) {
        let dx = x - mx;
        let dy = y - my;
        num += dx * dy;
        vx += dx * dx;
        vy += dy * dy;
    }
    let den = (vx * vy).sqrt();
    if !den.is_finite() || den <= 1e-15 || !num.is_finite() {
        return None;
    }
    let ratio = num / den;
    if !ratio.is_finite() {
        return None;
    }
    Some(ratio.clamp(-1.0, 1.0))
}

/// Explicit frame-level pitch-coverage decomposition from aligned `(reference, reconstructed)` F0 streams.
///
/// Enforces:
/// - `missed_reference_voicing = reference_voiced_frames - jointly_voiced_frames`
/// - `false_reconstructed_voicing = reconstructed_voiced_frames - jointly_voiced_frames`
/// - `conditional_pitch_accuracy = correct_jointly_voiced_frames / jointly_voiced_frames` (`None` when `0`)
/// - `correct_reference_pitch_coverage = correct_jointly_voiced_frames / reference_voiced_frames` (`None` when `0`)
pub fn evaluate_pitch_coverage_from_frames(
    ref_frames: &[(f64, Option<f64>)],
    rec_frames: &[(f64, Option<f64>)],
    pitch_tolerance_cents: f64,
) -> PitchCoverageReport {
    let total_frames = ref_frames.len().min(rec_frames.len());
    let mut reference_voiced_frames = 0usize;
    let mut reconstructed_voiced_frames = 0usize;
    let mut jointly_voiced_frames = 0usize;
    let mut correct_jointly_voiced_frames = 0usize;

    let valid_tol = pitch_tolerance_cents.is_finite() && pitch_tolerance_cents >= 0.0;
    for i in 0..total_frames {
        let r_opt = ref_frames[i].1.filter(|hz| hz.is_finite() && *hz > 0.0);
        let d_opt = rec_frames[i].1.filter(|hz| hz.is_finite() && *hz > 0.0);
        if r_opt.is_some() {
            reference_voiced_frames += 1;
        }
        if d_opt.is_some() {
            reconstructed_voiced_frames += 1;
        }
        if let (Some(r), Some(d)) = (r_opt, d_opt) {
            jointly_voiced_frames += 1;
            if valid_tol && cents_diff(d, r) <= pitch_tolerance_cents {
                correct_jointly_voiced_frames += 1;
            }
        }
    }

    let missed_reference_voicing = reference_voiced_frames.saturating_sub(jointly_voiced_frames);
    let false_reconstructed_voicing =
        reconstructed_voiced_frames.saturating_sub(jointly_voiced_frames);
    let reference_unvoiced_frames = total_frames.saturating_sub(reference_voiced_frames);

    PitchCoverageReport {
        comparison_basis:
            "independent_acoustic_reference_vs_reconstructed_yin_v1_1_no_octave_folding".to_string(),
        pitch_tolerance_cents,
        zero_denominator_policy: "explicit_null_when_denominator_zero_no_nan_no_octave_folding"
            .to_string(),
        total_frames,
        reference_voiced_frames,
        reconstructed_voiced_frames,
        jointly_voiced_frames,
        correct_jointly_voiced_frames,
        missed_reference_voicing,
        false_reconstructed_voicing,
        reference_unvoiced_frames,
        conditional_pitch_accuracy: if jointly_voiced_frames > 0 {
            Some(correct_jointly_voiced_frames as f64 / jointly_voiced_frames as f64)
        } else {
            None
        },
        correct_reference_pitch_coverage: if reference_voiced_frames > 0 {
            Some(correct_jointly_voiced_frames as f64 / reference_voiced_frames as f64)
        } else {
            None
        },
        missed_reference_voicing_rate: if reference_voiced_frames > 0 {
            Some(missed_reference_voicing as f64 / reference_voiced_frames as f64)
        } else {
            None
        },
        false_reconstructed_voicing_rate: if reference_unvoiced_frames > 0 {
            Some(false_reconstructed_voicing as f64 / reference_unvoiced_frames as f64)
        } else {
            None
        },
    }
}

pub fn evaluate_pitch_coverage(
    reference: &[f32],
    dry: &[f32],
    rate: u32,
    source_cap: SourceAnalysisCapability,
) -> PitchCoverageReport {
    let ref_frames = compute_audio_pitch_frames_for_capability(reference, rate, source_cap);
    let dry_frames = compute_audio_pitch_frames_for_capability(dry, rate, source_cap);
    evaluate_pitch_coverage_from_frames(&ref_frames, &dry_frames, 50.0)
}

/// Independent continuous pitch-contour, expression-velocity (bend/vibrato), and envelope comparator
/// between original `reference` PCM and rendered `dry` PCM (kept distinct from human ground-truth JAMS).
pub fn evaluate_reference_vs_dry_contour(
    reference: &[f32],
    dry: &[f32],
    rate: u32,
    source_cap: SourceAnalysisCapability,
) -> ContourEvaluationReport {
    let ref_frames = compute_audio_pitch_frames_for_capability(reference, rate, source_cap);
    let dry_frames = compute_audio_pitch_frames_for_capability(dry, rate, source_cap);
    evaluate_reference_vs_dry_contour_from_frames(reference, dry, rate, &ref_frames, &dry_frames)
}

/// Evaluate continuous pitch-contour, expression-velocity, and envelope metrics from precomputed
/// `(reference, dry)` YIN F0 streams without recomputing FFT cross-correlations.
pub fn evaluate_reference_vs_dry_contour_from_frames(
    reference: &[f32],
    dry: &[f32],
    rate: u32,
    ref_frames: &[(f64, Option<f64>)],
    dry_frames: &[(f64, Option<f64>)],
) -> ContourEvaluationReport {
    let coverage = evaluate_pitch_coverage_from_frames(ref_frames, dry_frames, 50.0);
    let len = coverage.total_frames;
    let ref_voiced = coverage.reference_voiced_frames;
    let dry_voiced = coverage.reconstructed_voiced_frames;
    let both_voiced = coverage.jointly_voiced_frames;
    let within_50c = coverage.correct_jointly_voiced_frames;

    let mut agree_voicing = 0usize;
    let mut within_25c = 0usize;
    let mut oct_errors = 0usize;
    let mut non_oct_cents: Vec<f64> = Vec::new();
    let mut all_cents: Vec<f64> = Vec::new();

    let valid_hz = |opt: Option<f64>| opt.filter(|hz| hz.is_finite() && *hz > 0.0);
    for i in 0..len {
        let r_opt = valid_hz(ref_frames[i].1);
        let d_opt = valid_hz(dry_frames[i].1);
        if r_opt.is_some() == d_opt.is_some() {
            agree_voicing += 1;
        }
        if let (Some(r), Some(d)) = (r_opt, d_opt) {
            let c = cents_diff(d, r);
            all_cents.push(c);
            if c <= 25.0 {
                within_25c += 1;
            }
            if (c - 1200.0).abs() <= 100.0 || (c - 2400.0).abs() <= 120.0 {
                oct_errors += 1;
            } else {
                non_oct_cents.push(c);
            }
        }
    }

    // Evaluate bend/vibrato/transition pitch-velocity correlation on expressive contiguous voiced runs.
    let mut vel_ref = Vec::new();
    let mut vel_dry = Vec::new();
    let mut idx = 0usize;
    while idx < len {
        if valid_hz(ref_frames[idx].1).is_none() || valid_hz(dry_frames[idx].1).is_none() {
            idx += 1;
            continue;
        }
        let start = idx;
        while idx < len
            && valid_hz(ref_frames[idx].1).is_some()
            && valid_hz(dry_frames[idx].1).is_some()
        {
            idx += 1;
        }
        let end = idx;
        if end - start >= 6 {
            let r_run: Vec<f64> = (start..end)
                .filter_map(|k| valid_hz(ref_frames[k].1))
                .collect();
            let d_run: Vec<f64> = (start..end)
                .filter_map(|k| valid_hz(dry_frames[k].1))
                .collect();
            let run_len = r_run.len().min(d_run.len());
            if run_len >= 6 {
                let r_min = r_run[..run_len]
                    .iter()
                    .copied()
                    .fold(f64::INFINITY, f64::min);
                let r_max = r_run[..run_len].iter().copied().fold(0.0_f64, f64::max);
                let span_cents = cents_diff(r_max, r_min);
                // Include expressive runs (>= 16 cents span: vibrato, bends, slides, expressive portamento)
                // that are free of octave jumps inside the run.
                if (16.0..=700.0).contains(&span_cents) {
                    for k in 0..(run_len - 2) {
                        let dr = 1200.0 * (r_run[k + 2] / r_run[k]).log2();
                        let dd = 1200.0 * (d_run[k + 2] / d_run[k]).log2();
                        if dr.abs() <= 250.0 && dd.abs() <= 250.0 {
                            vel_ref.push(dr);
                            vel_dry.push(dd);
                        }
                    }
                }
            }
        }
    }
    let pitch_velocity_correlation = if vel_ref.len() >= 4 {
        let n = vel_ref.len() as f64;
        let mr = vel_ref.iter().sum::<f64>() / n;
        let vr = vel_ref.iter().map(|v| (v - mr).powi(2)).sum::<f64>() / n;
        let md = vel_dry.iter().sum::<f64>() / n;
        let vd = vel_dry.iter().map(|v| (v - md).powi(2)).sum::<f64>() / n;
        if vr.sqrt() >= 1.5 && vd.sqrt() < 0.15 {
            Some(0.0)
        } else {
            pearson_corr(&vel_ref, &vel_dry)
        }
    } else {
        None
    };

    // 10 ms RMS envelope correlation
    let hop = ((rate as usize) / 100).max(1);
    let n_env = reference.len().min(dry.len()) / hop;
    let mut ref_env = Vec::with_capacity(n_env);
    let mut dry_env = Vec::with_capacity(n_env);
    for k in 0..n_env {
        let a = k * hop;
        let b = a + hop;
        let r_rms = (reference[a..b]
            .iter()
            .map(|&s| {
                let x = if s.is_finite() { f64::from(s) } else { 0.0 };
                x * x
            })
            .sum::<f64>()
            / hop as f64)
            .sqrt();
        let d_rms = (dry[a..b]
            .iter()
            .map(|&s| {
                let x = if s.is_finite() { f64::from(s) } else { 0.0 };
                x * x
            })
            .sum::<f64>()
            / hop as f64)
            .sqrt();
        ref_env.push(r_rms);
        dry_env.push(d_rms);
    }

    let contour_median_abs_cents = if !all_cents.is_empty() {
        all_cents.sort_by(f64::total_cmp);
        Some(all_cents[all_cents.len() / 2])
    } else {
        None
    };

    ContourEvaluationReport {
        comparison_basis:
            "independent_acoustic_reference_vs_dry_yin_v1_1 (distinct from external human annotations)"
                .to_string(),
        total_frames: len,
        reference_voiced_frames: ref_voiced,
        dry_voiced_frames: dry_voiced,
        both_voiced_frames: both_voiced,
        reconstructed_voiced_frames: dry_voiced,
        jointly_voiced_frames: both_voiced,
        correct_jointly_voiced_frames: within_50c,
        missed_reference_voicing: coverage.missed_reference_voicing,
        false_reconstructed_voicing: coverage.false_reconstructed_voicing,
        voicing_agreement_rate: if len > 0 {
            agree_voicing as f64 / len as f64
        } else {
            0.0
        },
        conditional_pitch_accuracy: coverage.conditional_pitch_accuracy,
        correct_reference_pitch_coverage: coverage.correct_reference_pitch_coverage,
        contour_within_50c_rate: if both_voiced > 0 {
            Some(within_50c as f64 / both_voiced as f64)
        } else {
            None
        },
        contour_within_25c_rate: if both_voiced > 0 {
            Some(within_25c as f64 / both_voiced as f64)
        } else {
            None
        },
        contour_cents_mae: (!non_oct_cents.is_empty())
            .then(|| non_oct_cents.iter().sum::<f64>() / non_oct_cents.len() as f64),
        contour_median_abs_cents,
        contour_raw_octave_error_rate: if both_voiced > 0 {
            Some(oct_errors as f64 / both_voiced as f64)
        } else {
            None
        },
        pitch_velocity_correlation,
        envelope_correlation: pearson_corr(&ref_env, &dry_env),
    }
}
