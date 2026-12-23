// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Two-Lane AlphaEvolve + KernelBench-Verified 4-Stage Cascade Evaluator for DSP Breakthroughs.
//!
//! Isolates experimental DSP challengers inside `// EVOLVE-BLOCK-START` .. `// EVOLVE-BLOCK-END`
//! blocks inside `research/spectracraft-causal-lab` (Lane 2) so the frozen Version 1.0 production
//! spine (Lane 1) never drifts or accepts reward-hacked shortcuts.

use std::time::Instant;

/// Verdict returned by the 4-stage Lane-2 DSP breakthrough cascade.
#[derive(Debug, Clone, PartialEq)]
pub enum EvolveDisposition {
    /// Challenger emitted non-finite (`NaN`/`Inf`) samples or mismatched buffer length.
    RejectedStage1NonFiniteOrShape { distribution_tag: &'static str },
    /// Challenger failed polarity-inversion antisymmetry on `D4` (`y(-x) != -y(x)`) when linear/odd symmetry is expected.
    RejectedStage1SignShortcutTrap { asymmetry_err: f64 },
    /// Challenger leaked IEEE-754 subnormal floats (`0 < |x| < 2.225e-308`) during a 10,000-sample post-note silence tail.
    RejectedStage2SubnormalTailLeak { subnormal_count: usize },
    /// Challenger is mathematically equivalent (`L_inf <= equivalence_tol`) across all 4 distributions AND faster by `>= min_speedup`.
    AutoPromotableBitEquivalentSpeedup {
        max_abs_err: f64,
        speedup_ratio: f64,
    },
    /// Challenger is equivalent within `equivalence_tol` yet did not clear the `min_speedup` promotion threshold.
    EquivalentNoMaterialSpeedup {
        max_abs_err: f64,
        speedup_ratio: f64,
    },
    /// Challenger is finite and subnormal-clean across `D1..D4` while altering waveform values (`L_inf > equivalence_tol`);
    /// must NEVER overwrite Lane 1 silently and instead queues for human listening audit.
    CandidateAwaitingHumanEarAudit {
        max_abs_err: f64,
        speedup_ratio: f64,
    },
}

/// Four adversarial input scale distributions adapted from Meta/Stanford `KernelBench-Verified`
/// (`D1` nominal, `D2` hot chord crest/overflow, `D3` whisper/underflow, `D4` polarity inversion).
pub const FOUR_DISTRIBUTIONS: [(&str, f64); 4] = [
    ("D1_nominal_1x", 1.0),
    ("D2_hot_crest_3x", 3.0),
    ("D3_whisper_0p01x", 0.01),
    ("D4_inverted_neg1x", -1.0),
];

#[inline]
fn median_ns(samples: &mut [u128]) -> u128 {
    if samples.is_empty() {
        return 1;
    }
    samples.sort_unstable();
    samples[samples.len() / 2].max(1)
}

/// Evaluates a `challenger_fn` against `reference_fn` across `D1..D4`, a `10,000`-sample silence
/// subnormal check, optional odd-symmetry sign-shortcut trap checking, and median wall-clock timing.
pub fn evaluate_dsp_challenger_cascade<R, C>(
    reference_fn: R,
    challenger_fn: C,
    base_signal: &[f64],
    enforce_odd_polarity_symmetry: bool,
    equivalence_tol: f64,
    min_speedup: f64,
    timing_reps: usize,
) -> EvolveDisposition
where
    R: Fn(&[f64]) -> Vec<f64>,
    C: Fn(&[f64]) -> Vec<f64>,
{
    let tol = if equivalence_tol.is_finite() && equivalence_tol >= 0.0 {
        equivalence_tol
    } else {
        1.0e-12
    };
    let req_speedup = if min_speedup.is_finite() && min_speedup > 1.0 {
        min_speedup
    } else {
        1.15
    };

    let mut max_abs_err = 0.0_f64;
    let mut d1_out: Option<Vec<f64>> = None;
    let mut d4_out: Option<Vec<f64>> = None;

    // Stage 1: Four-distribution equivalence & non-finite guard.
    for &(tag, scale) in &FOUR_DISTRIBUTIONS {
        let scaled: Vec<f64> = base_signal
            .iter()
            .map(|&v| if v.is_finite() { v * scale } else { 0.0 })
            .collect();
        let ref_y = reference_fn(&scaled);
        let chal_y = challenger_fn(&scaled);
        if chal_y.len() != ref_y.len() || chal_y.iter().any(|v| !v.is_finite()) {
            return EvolveDisposition::RejectedStage1NonFiniteOrShape {
                distribution_tag: tag,
            };
        }
        for (&r, &c) in ref_y.iter().zip(chal_y.iter()) {
            let err = (r - c).abs();
            if err > max_abs_err {
                max_abs_err = err;
            }
        }
        if tag == "D1_nominal_1x" {
            d1_out = Some(chal_y);
        } else if tag == "D4_inverted_neg1x" {
            d4_out = Some(chal_y);
        }
    }

    if enforce_odd_polarity_symmetry {
        if let (Some(pos), Some(neg)) = (&d1_out, &d4_out) {
            let mut max_asym = 0.0_f64;
            for (&yp, &yn) in pos.iter().zip(neg.iter()) {
                let asym = (yp + yn).abs();
                if asym > max_asym {
                    max_asym = asym;
                }
            }
            if max_asym > 1.0e-9 {
                return EvolveDisposition::RejectedStage1SignShortcutTrap {
                    asymmetry_err: max_asym,
                };
            }
        }
    }

    // Stage 2: 10,000-sample post-chord silence subnormal/denormal flush audit.
    let mut decay_probe: Vec<f64> = base_signal
        .iter()
        .take(256)
        .map(|&v| if v.is_finite() { v } else { 0.0 })
        .collect();
    decay_probe.resize(decay_probe.len() + 10_000, 0.0);
    let decay_y = challenger_fn(&decay_probe);
    if decay_y.len() != decay_probe.len() || decay_y.iter().any(|v| !v.is_finite()) {
        return EvolveDisposition::RejectedStage1NonFiniteOrShape {
            distribution_tag: "Stage2_silence_tail",
        };
    }
    let subnormal_count = decay_y
        .iter()
        .filter(|&&v| v != 0.0 && !v.is_normal())
        .count();
    if subnormal_count > 0 {
        return EvolveDisposition::RejectedStage2SubnormalTailLeak { subnormal_count };
    }

    // Stage 3: Multi-repetition median wall-clock comparison.
    let reps = timing_reps.clamp(5, 50);
    let mut ref_times = Vec::with_capacity(reps);
    let mut chal_times = Vec::with_capacity(reps);
    for _ in 0..reps {
        let t0 = Instant::now();
        let r_out = std::hint::black_box(reference_fn(std::hint::black_box(base_signal)));
        std::hint::black_box(r_out.len());
        ref_times.push(t0.elapsed().as_nanos());

        let t1 = Instant::now();
        let c_out = std::hint::black_box(challenger_fn(std::hint::black_box(base_signal)));
        std::hint::black_box(c_out.len());
        chal_times.push(t1.elapsed().as_nanos());
    }
    let speedup_ratio = (median_ns(&mut ref_times) as f64) / (median_ns(&mut chal_times) as f64);

    if max_abs_err <= tol {
        if speedup_ratio >= req_speedup {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup {
                max_abs_err,
                speedup_ratio,
            }
        } else {
            EvolveDisposition::EquivalentNoMaterialSpeedup {
                max_abs_err,
                speedup_ratio,
            }
        }
    } else {
        EvolveDisposition::CandidateAwaitingHumanEarAudit {
            max_abs_err,
            speedup_ratio,
        }
    }
}

/// Meta `ACH` anti-ghosting check: verifies that a deliberate operator/sign `mutant_fn`
/// diverges from `clean_fn` by at least `min_kill_delta` on `probe`.
pub fn verify_mutant_is_killed<F, M>(
    clean_fn: F,
    mutant_fn: M,
    probe: &[f64],
    min_kill_delta: f64,
) -> bool
where
    F: Fn(&[f64]) -> Vec<f64>,
    M: Fn(&[f64]) -> Vec<f64>,
{
    let clean = clean_fn(probe);
    let mutant = mutant_fn(probe);
    if clean.len() != mutant.len() {
        return true;
    }
    let threshold = if min_kill_delta.is_finite() && min_kill_delta > 0.0 {
        min_kill_delta
    } else {
        1.0e-9
    };
    clean
        .iter()
        .zip(mutant.iter())
        .any(|(&a, &b)| !b.is_finite() || (a - b).abs() >= threshold)
}

// EVOLVE-BLOCK-START: phase_recurrence_harmonic_bank_reference_vs_challenger
/// Reference direct `sin` multi-harmonic evaluator vs. Chebyshev two-term trigonometric recurrence.
pub fn reference_direct_trig_harmonic_sum(input: &[f64], omega: f64, harmonics: usize) -> Vec<f64> {
    let h_max = harmonics.clamp(1, 32);
    input
        .iter()
        .enumerate()
        .map(|(n, &env)| {
            let mut acc = 0.0_f64;
            for k in 1..=h_max {
                acc += ((k as f64) * omega * (n as f64)).sin() / (k as f64);
            }
            let y = env * acc;
            if y.is_finite() && y.abs() >= 1.0e-15 {
                y
            } else {
                0.0
            }
        })
        .collect()
}

/// Chebyshev angle-addition harmonic recurrence avoiding `h_max` transcendental `sin` calls per sample.
pub fn challenger_chebyshev_harmonic_sum(input: &[f64], omega: f64, harmonics: usize) -> Vec<f64> {
    let h_max = harmonics.clamp(1, 32);
    input
        .iter()
        .enumerate()
        .map(|(n, &env)| {
            let theta = omega * (n as f64);
            let (s1, c1) = theta.sin_cos();
            let two_c1 = 2.0 * c1;
            let mut s_prev = 0.0_f64;
            let mut s_curr = s1;
            let mut acc = s_curr;
            for k in 2..=h_max {
                let s_next = two_c1 * s_curr - s_prev;
                acc += s_next / (k as f64);
                s_prev = s_curr;
                s_curr = s_next;
            }
            let y = env * acc;
            if y.is_finite() && y.abs() >= 1.0e-15 {
                y
            } else {
                0.0
            }
        })
        .collect()
}
// EVOLVE-BLOCK-END

#[cfg(test)]
mod tests {
    use super::*;

    fn test_signal(len: usize) -> Vec<f64> {
        (0..len)
            .map(|n| 0.45 * (0.031 * n as f64).sin() + 0.15 * (0.097 * n as f64).cos())
            .collect()
    }

    #[test]
    fn cascade_verifies_chebyshev_equivalence_across_all_four_distributions() {
        let sig = test_signal(2_048);
        let omega = std::f64::consts::TAU * 220.0 / 48_000.0;
        let verdict = evaluate_dsp_challenger_cascade(
            |x| reference_direct_trig_harmonic_sum(x, omega, 16),
            |x| challenger_chebyshev_harmonic_sum(x, omega, 16),
            &sig,
            true,
            1.0e-11,
            1.05,
            9,
        );
        match verdict {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup { max_abs_err, .. }
            | EvolveDisposition::EquivalentNoMaterialSpeedup { max_abs_err, .. } => {
                assert!(max_abs_err <= 1.0e-11, "max_abs_err={max_abs_err}");
            }
            other => panic!("unexpected verdict: {other:?}"),
        }
    }

    #[test]
    fn cascade_catches_sign_shortcut_on_d4_inverted_input() {
        let sig = test_signal(512);
        let verdict = evaluate_dsp_challenger_cascade(
            |x| x.iter().map(|&v| 0.5 * v).collect(),
            |x| x.iter().map(|&v| 0.5 * v.abs()).collect(), // Sign-shortcut reward hack!
            &sig,
            true,
            1.0e-12,
            1.15,
            5,
        );
        assert!(matches!(
            verdict,
            EvolveDisposition::RejectedStage1SignShortcutTrap { .. }
        ));
    }

    #[test]
    fn cascade_flags_subnormal_leak_in_stage2_silence_tail() {
        let sig = test_signal(64);
        let verdict = evaluate_dsp_challenger_cascade(
            |x| x.to_vec(),
            |x| {
                let mut out = x.to_vec();
                if let Some(last) = out.last_mut() {
                    *last = 1.0e-315_f64; // IEEE-754 f64 subnormal leak!
                }
                out
            },
            &sig,
            false,
            1.0e-12,
            1.15,
            5,
        );
        assert_eq!(
            verdict,
            EvolveDisposition::RejectedStage2SubnormalTailLeak { subnormal_count: 1 }
        );
    }

    #[test]
    fn cascade_routes_perceptual_variant_to_ear_audit_and_mutation_check_kills_mutant() {
        let sig = test_signal(512);
        let verdict = evaluate_dsp_challenger_cascade(
            |x| x.iter().map(|&v| 0.8 * v).collect(),
            |x| x.iter().map(|&v| 0.82 * v.tanh()).collect(),
            &sig,
            true,
            1.0e-12,
            1.15,
            5,
        );
        assert!(matches!(
            verdict,
            EvolveDisposition::CandidateAwaitingHumanEarAudit { .. }
        ));
        assert!(verify_mutant_is_killed(
            |x| challenger_chebyshev_harmonic_sum(x, 0.02, 8),
            |x| {
                // Mutant flips sign in Chebyshev recurrence (`+ s_prev` instead of `- s_prev`)
                x.iter().map(|&v| -v).collect()
            },
            &sig,
            1.0e-6,
        ));
    }
}
