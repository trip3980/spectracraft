//! Study 6 Discovery 4 — Dynamic Coupled-Energy Passivity Auditor, Explicit-Euler
//! Instability Bound & Cross-Ontology Vocal-Tract / Chladni-Glass Constants
//! (`docs/bible/04_VECTRACRAFT_FRONTIER_DISCOVERY_ADDENDUM.md`).
//!
//! Covers:
//! - Explicit Forward-Euler amplification factor `|(1 - alpha * dt) + i * omega * dt|^2`
//!   demonstrating unconditional instability on stiff coupled modes.
//! - Observable post-onset total-energy passivity audit separating genuine passive
//!   string-to-glass energy exchange from delayed exogenous energy injection, while
//!   honestly classifying onset-locked passive mimics as `CausallyAmbiguous`.
//! - Exact 12-mode Chladni/Rayleigh glass shell ratios and continuous `/a/ -> /i/ -> /u/`
//!   3-formant vocal-tract interpolation parameters (zero allocations).
//!
//! Track B isolated research module. Zero `.unwrap()` / `.expect()`, zero external crates.

use crate::ResidualDecision;

/// Default threshold on normalized upward post-onset total-energy jump
/// from Study 6 Discovery 4 (`0.0045`).
pub const DEFAULT_ENERGY_JUMP_THRESH: f64 = 0.0045;

/// 12-mode Chladni/Rayleigh glass shell bending modal ratios (Discovery 4).
pub const GLASS_SHELL_12_RATIOS: [f64; 12] = [
    1.000, 2.281, 3.892, 5.795, 7.988, 9.140, 10.47, 12.11, 13.84, 15.62, 17.55, 19.48,
];

/// Vocal-tract formant centers `(F1, F2, F3)` Hz for `/a/`, `/i/`, and `/u/`.
pub const VOWEL_A_HZ: [f64; 3] = [730.0, 1090.0, 2440.0];
pub const VOWEL_I_HZ: [f64; 3] = [270.0, 2290.0, 3010.0];
pub const VOWEL_U_HZ: [f64; 3] = [300.0, 870.0, 2240.0];

/// Parallel vocal-tract resonator bandwidths (Hz) and linear gains.
pub const VOWEL_BANDWIDTHS_HZ: [f64; 3] = [85.0, 110.0, 160.0];
pub const VOWEL_GAINS: [f64; 3] = [1.0, 0.65, 0.38];

/// Outcome of auditing post-onset total observable energy `E_tot(t)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnergyAuditVerdict {
    PassiveCoupledExchange,
    ExogenousEnergyInjection,
    InsufficientWindow,
}

/// Explicit Forward-Euler one-step energy amplification factor
/// `|1 + dt * (-alpha + i * omega)|^2 = (1 - alpha * dt)^2 + (omega * dt)^2`.
/// Any value `> 1.0` proves exponential blow-up for that modal eigenvalue.
#[inline]
pub fn forward_euler_amplification_sq(alpha: f64, omega: f64, dt: f64) -> f64 {
    if !alpha.is_finite() || !omega.is_finite() || !dt.is_finite() {
        return 0.0;
    }
    let re = (1.0 - alpha * dt).clamp(-1.0e150, 1.0e150);
    let im = (omega * dt).clamp(-1.0e150, 1.0e150);
    let amp_sq = re * re + im * im;
    if amp_sq.is_finite() {
        amp_sq
    } else {
        1.0e300
    }
}

/// Linearly interpolate `/a/ -> /i/ -> /u/` formant centers for `pos in [0.0, 2.0]`.
#[inline]
pub fn interpolate_vowel_formants(pos: f64) -> [f64; 3] {
    if !pos.is_finite() {
        return VOWEL_A_HZ;
    }
    let p = pos.clamp(0.0, 2.0);
    let (from, to, t) = if p <= 1.0 {
        (VOWEL_A_HZ, VOWEL_I_HZ, p)
    } else {
        (VOWEL_I_HZ, VOWEL_U_HZ, p - 1.0)
    };
    [
        (1.0 - t) * from[0] + t * to[0],
        (1.0 - t) * from[1] + t * to[1],
        (1.0 - t) * from[2] + t * to[2],
    ]
}

/// Smooth a non-empty energy sequence with a symmetric moving average of half-width `radius`
/// into `out` (zero allocations when caller reuses `out`).
pub fn smooth_energy_window(input: &[f64], out: &mut [f64], radius: usize) {
    let n = input.len().min(out.len());
    if n == 0 {
        return;
    }
    if radius == 0 {
        for (dst, &v) in out[..n].iter_mut().zip(&input[..n]) {
            *dst = if v.is_finite() { v } else { 0.0 };
        }
        return;
    }
    for (i, dst) in out[..n].iter_mut().enumerate() {
        let lo = i.saturating_sub(radius);
        let hi = i.saturating_add(radius).saturating_add(1).min(n);
        let mut sum = 0.0;
        let mut count = 0usize;
        for &v in &input[lo..hi] {
            if v.is_finite() {
                sum += v.clamp(-1.0e150, 1.0e150);
                count += 1;
            }
        }
        let avg = if count > 0 { sum / count as f64 } else { 0.0 };
        *dst = if avg.is_finite() { avg } else { 0.0 };
    }
}

/// Peak positive step-to-step change normalized by the mean of the initial 5 frames.
/// Returns `0.0` if fewer than 6 valid finite frames exist or initial energy is floor-bound.
pub fn max_normalized_energy_jump(energy_post_onset: &[f64]) -> f64 {
    if energy_post_onset.len() < 6 || energy_post_onset.iter().any(|e| !e.is_finite()) {
        return 0.0;
    }
    let mut init_sum = 0.0;
    for &e in &energy_post_onset[..5] {
        init_sum += e.clamp(0.0, 1.0e150);
    }
    let ref_e = init_sum * 0.2;
    if !ref_e.is_finite() || ref_e <= 1.0e-12 {
        return 0.0;
    }
    let mut max_diff = 0.0_f64;
    for pair in energy_post_onset.windows(2) {
        if pair[0].is_finite() && pair[1].is_finite() {
            let d = pair[1].clamp(-1.0e150, 1.0e150) - pair[0].clamp(-1.0e150, 1.0e150);
            if d.is_finite() && d > max_diff {
                max_diff = d;
            }
        }
    }
    let ratio = max_diff / ref_e;
    if ratio.is_finite() {
        ratio
    } else {
        0.0
    }
}

/// Audit whether post-onset total observable energy obeys passive monotonicity.
pub fn audit_coupled_energy_passivity(
    energy_post_onset: &[f64],
    jump_thresh: f64,
) -> (EnergyAuditVerdict, f64) {
    if energy_post_onset.len() < 6
        || !jump_thresh.is_finite()
        || energy_post_onset.iter().any(|e| !e.is_finite())
    {
        return (EnergyAuditVerdict::InsufficientWindow, 0.0);
    }
    let jump = max_normalized_energy_jump(energy_post_onset);
    let thresh = jump_thresh.max(0.0);
    if jump > thresh {
        (EnergyAuditVerdict::ExogenousEnergyInjection, jump)
    } else {
        (EnergyAuditVerdict::PassiveCoupledExchange, jump)
    }
}

/// Combine a passivity verdict with `One Sound, Two Causes` ontology priors.
///
/// Crucially, an onset-locked monotonically decaying exogenous tone passes passivity
/// (`PassiveCoupledExchange`) and therefore MUST remain `CausallyAmbiguous` unless
/// an explicit instrument ontology confirms a physical coupling path.
pub fn classify_energy_with_ontology(
    verdict: EnergyAuditVerdict,
    ontology_confirmed: bool,
) -> ResidualDecision {
    match verdict {
        EnergyAuditVerdict::ExogenousEnergyInjection => {
            ResidualDecision::CredibleArtificialInterference
        }
        EnergyAuditVerdict::InsufficientWindow => ResidualDecision::CausallyAmbiguous,
        EnergyAuditVerdict::PassiveCoupledExchange => {
            if ontology_confirmed {
                ResidualDecision::PhysicallyExplainable
            } else {
                ResidualDecision::CausallyAmbiguous
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{dispersion_string, CoupledModalResonator, ModalBodyConfig};
    use std::f64::consts::PI;

    #[test]
    fn explicit_euler_blows_up_while_sherman_morrison_stays_passive() {
        let fs = 22_050.0;
        let dt = 1.0 / fs;
        let f0 = 220.0;
        let w_max = 2.0 * PI * (f0 * 19.0 * dispersion_string(19, 1.8e-4));
        let alpha_hi = 0.65 + 0.028 * 19.0_f64.powf(1.72);
        let amp_sq = forward_euler_amplification_sq(alpha_hi, w_max, dt);
        assert!(amp_sq > 1.0001, "expected Euler blow-up, got {amp_sq}");

        let body_a = ModalBodyConfig {
            mass: vec![0.012; 6],
            omega: (1..=6)
                .map(|m| 2.0 * PI * f0 * m as f64 * dispersion_string(m, 1.8e-4))
                .collect(),
            alpha: (1..=6)
                .map(|m| 0.65 + 0.028 * (m as f64).powf(1.72))
                .collect(),
            psi_couple: (1..=6).map(|m| (m as f64 * PI * 0.09).sin()).collect(),
            psi_pickup: (1..=6).map(|m| (m as f64 * PI * 0.21).sin()).collect(),
        };
        let body_b = ModalBodyConfig {
            mass: vec![0.008; 4],
            omega: GLASS_SHELL_12_RATIOS[..4]
                .iter()
                .map(|r| 2.0 * PI * (f0 * 2.0) * r)
                .collect(),
            alpha: (1..=4)
                .map(|k| 0.22 + 0.014 * (k as f64).powf(1.15))
                .collect(),
            psi_couple: (1..=4)
                .map(|k| ((k as f64 + 0.35) * PI * 0.27).sin())
                .collect(),
            psi_pickup: (1..=4)
                .map(|k| ((k as f64 + 0.2) * PI * 0.37).sin())
                .collect(),
        };
        let mut res = match CoupledModalResonator::new(fs, &body_a, &body_b, 820.0, 0.18) {
            Ok(r) => r,
            Err(e) => panic!("resonator init failed: {e}"),
        };
        res.excite_body_a_displacement(&[0.01, -0.004, 0.002, -0.001, 0.0005, 0.0]);
        let zeros = [0.0; 6];
        let mut e_hist = Vec::with_capacity(64);
        for step in 0..640 {
            let _ = res.step_sample(&zeros, 0.75, 0.55);
            if step % 10 == 0 {
                e_hist.push(res.total_energy());
            }
        }
        let (verdict, jump) = audit_coupled_energy_passivity(&e_hist, DEFAULT_ENERGY_JUMP_THRESH);
        assert_eq!(verdict, EnergyAuditVerdict::PassiveCoupledExchange);
        assert!(jump <= 1.0e-11, "unexpected passive energy jump {jump}");
    }

    #[test]
    fn catches_delayed_exogenous_shimmer_and_flags_onset_mimic_ambiguous() {
        let n = 80;
        // True passive exponential decay
        let passive: Vec<f64> = (0..n).map(|i| (-0.04 * i as f64).exp()).collect();
        let (vp, jp) = audit_coupled_energy_passivity(&passive, DEFAULT_ENERGY_JUMP_THRESH);
        assert_eq!(vp, EnergyAuditVerdict::PassiveCoupledExchange);
        assert_eq!(jp, 0.0);
        assert_eq!(
            classify_energy_with_ontology(vp, true),
            ResidualDecision::PhysicallyExplainable
        );
        // Without confirmed ontology, onset-locked decay stays CausallyAmbiguous
        assert_eq!(
            classify_energy_with_ontology(vp, false),
            ResidualDecision::CausallyAmbiguous
        );

        // Delayed exogenous shimmer injected around frame 35
        let mut delayed = passive;
        for (i, e) in delayed.iter_mut().enumerate() {
            let t = i as f64 - 35.0;
            *e += 0.35 * (-(t * t) / 18.0).exp();
        }
        let (vd, jd) = audit_coupled_energy_passivity(&delayed, DEFAULT_ENERGY_JUMP_THRESH);
        assert_eq!(vd, EnergyAuditVerdict::ExogenousEnergyInjection);
        assert!(jd > DEFAULT_ENERGY_JUMP_THRESH);
        assert_eq!(
            classify_energy_with_ontology(vd, true),
            ResidualDecision::CredibleArtificialInterference
        );
    }

    #[test]
    fn interpolates_vowel_formants_smoothly_across_a_i_u() {
        assert_eq!(interpolate_vowel_formants(-1.0), VOWEL_A_HZ);
        assert_eq!(interpolate_vowel_formants(0.0), VOWEL_A_HZ);
        assert_eq!(interpolate_vowel_formants(1.0), VOWEL_I_HZ);
        assert_eq!(interpolate_vowel_formants(2.0), VOWEL_U_HZ);
        assert_eq!(interpolate_vowel_formants(5.0), VOWEL_U_HZ);
        let mid = interpolate_vowel_formants(0.5);
        assert!((mid[0] - 500.0).abs() < 1.0e-12);
        assert!((mid[1] - 1690.0).abs() < 1.0e-12);
        assert!((mid[2] - 2725.0).abs() < 1.0e-12);
    }

    #[test]
    fn passivity_audit_rejects_non_finite_energy_samples_and_thresh() {
        let mut with_nan = vec![1.0_f64; 16];
        with_nan[10] = f64::NAN;
        assert_eq!(max_normalized_energy_jump(&with_nan), 0.0);
        assert_eq!(
            audit_coupled_energy_passivity(&with_nan, DEFAULT_ENERGY_JUMP_THRESH),
            (EnergyAuditVerdict::InsufficientWindow, 0.0)
        );
        let clean = vec![1.0_f64; 16];
        assert_eq!(
            audit_coupled_energy_passivity(&clean, f64::NAN),
            (EnergyAuditVerdict::InsufficientWindow, 0.0)
        );
    }

    #[test]
    fn stage4_passivity_guards_f64_max_overflow_and_non_finite_euler_inputs() {
        assert_eq!(forward_euler_amplification_sq(f64::NAN, 100.0, 1.0e-4), 0.0);
        assert!(forward_euler_amplification_sq(1.0e300, 1.0e300, 1.0e10).is_finite());

        let huge_energy = [
            1.0e308, 1.0e308, 1.0e308, 1.0e308, 1.0e308, 1.0e308, 1.0e308,
        ];
        let jump = max_normalized_energy_jump(&huge_energy);
        assert!(jump.is_finite() && jump >= 0.0);
        let (verdict, audited_jump) =
            audit_coupled_energy_passivity(&huge_energy, DEFAULT_ENERGY_JUMP_THRESH);
        assert_eq!(verdict, EnergyAuditVerdict::PassiveCoupledExchange);
        assert!(audited_jump.is_finite());

        let mut smoothed = [0.0_f64; 7];
        smooth_energy_window(&huge_energy, &mut smoothed, 2);
        assert!(smoothed.iter().all(|v| v.is_finite()));
    }
}
