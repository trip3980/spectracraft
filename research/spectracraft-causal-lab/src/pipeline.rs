//! Unified Track B Causal Evaluation & Conservative Repair Pipeline.
//!
//! Chains Laws 6, 8, 9, and 10 together with Milestone M2/M3 and Study 6 Discovery 4
//! into one ontology-gated, allocation-light decision and repair path:
//! 1. Law 6 Ontology Lock (`GenerativeInstrumentDesign` always preserves untouched).
//! 2. Law 9 Rayleigh `P98 - P50` Gate (`> 15 dB` disables subtractive cleanup and
//!    routes strictly to conservative modal inpainting `beta <= 0.50`).
//! 3. Law 8 Complex Phasor AR(3) Auditor (replaces log-dB curvature on periodic
//!    anomalies so coupled beating and expressive tremolo yield zero false alarms).
//! 4. Discovery 4 Coupled-Energy Passivity Auditor (catches delayed exogenous shimmer
//!    while keeping onset-locked passive mimics `CausallyAmbiguous`).
//! 5. Law 10 Convex-Hull Leverage Gate (prevents viscoelastic damping extrapolation
//!    blow-up beyond `m_max_anchor`).
//!
//! Track B isolated research module. Zero `.unwrap()` / `.expect()`, zero external crates.

use crate::frontier::{
    audit_complex_phasor, classify_rayleigh_nr_regime, convex_hull_gate, hull_gated_alpha,
    rayleigh_p98_p50_spread_db, Complex, NrRegime, PhasorAuditVerdict,
};
use crate::inpainting::{
    classify_contamination, decide_repair_action, extract_contamination_features,
    inpaint_eroded_envelope_db, ContaminationKind, RepairAction,
};
use crate::passivity::{
    audit_coupled_energy_passivity, classify_energy_with_ontology, EnergyAuditVerdict,
};
use crate::{CausalMode, ResidualDecision};

/// Inputs to the unified Track B causal pipeline for one audio region/partial.
pub struct PipelineInput<'a> {
    pub mode: &'a CausalMode,
    pub off_harmonic_db: &'a mut [f64],
    pub ridge_score: f64,
    pub phasor: &'a [Complex],
    pub drop_db: &'a [f64],
    pub vib_cents_std: f64,
    pub fm_am_corr: f64,
    pub energy_post_onset: &'a [f64],
    pub energy_jump_thresh: f64,
    pub is_periodic_anomaly: bool,
    pub is_coupled_body_resonance: bool,
    pub obs_db: &'a [f64],
    pub phys_db: &'a [f64],
    pub target_mode: usize,
    pub m_max_anchor: usize,
    pub sigma0_hat: f64,
    pub sigma1_hat: f64,
    pub alpha_prior: f64,
}

/// Complete, auditable decision returned by [`evaluate_causal_pipeline`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PipelineDecision {
    pub nr_regime: NrRegime,
    pub rayleigh_spread_db: f64,
    pub phasor_verdict: PhasorAuditVerdict,
    pub energy_verdict: EnergyAuditVerdict,
    pub energy_max_jump: f64,
    pub energy_decision: ResidualDecision,
    pub contamination: ContaminationKind,
    pub action: RepairAction,
    pub subtractive_locked_out: bool,
    pub hull_gamma: f64,
    pub gated_alpha: f64,
}

/// Parameters controlling conservative modal deficit inpainting (Law 9: `beta <= 0.50`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InpaintConfig {
    pub beta_max: f64,
    pub sigma_obs_sq: f64,
    pub sigma_phys_sq: f64,
}

/// Evaluate all Track B causal laws in priority order and return a safe repair action.
pub fn evaluate_causal_pipeline(input: PipelineInput<'_>) -> PipelineDecision {
    let rayleigh_spread_db = rayleigh_p98_p50_spread_db(input.off_harmonic_db);
    let nr_regime = classify_rayleigh_nr_regime(rayleigh_spread_db, input.ridge_score);

    let phasor_verdict = audit_complex_phasor(
        input.phasor,
        input.drop_db,
        input.vib_cents_std,
        input.fm_am_corr,
    );

    let (energy_verdict, energy_max_jump) =
        audit_coupled_energy_passivity(input.energy_post_onset, input.energy_jump_thresh);
    let ontology_confirmed = matches!(input.mode, CausalMode::KnownInstrumentRestoration { .. })
        && input.is_coupled_body_resonance;
    let energy_decision = classify_energy_with_ontology(energy_verdict, ontology_confirmed);

    let cont_feat = extract_contamination_features(input.obs_db, input.phys_db, 4.5, 6.0, -45.0);
    let contamination = classify_contamination(cont_feat);

    let hull_gamma = convex_hull_gate(input.target_mode, input.m_max_anchor);
    let gated_alpha = hull_gated_alpha(
        input.target_mode,
        input.m_max_anchor,
        input.sigma0_hat,
        input.sigma1_hat,
        input.alpha_prior,
    );

    let is_generative = matches!(input.mode, CausalMode::GenerativeInstrumentDesign);
    let is_nr_erosion = nr_regime == NrRegime::SpectralGateNrErosion
        || contamination == ContaminationKind::SubtractiveNrErosion;
    let energy_exogenous = energy_verdict == EnergyAuditVerdict::ExogenousEnergyInjection;
    let periodic_physical = input.is_periodic_anomaly
        && matches!(
            phasor_verdict,
            PhasorAuditVerdict::CleanOrPhysical | PhasorAuditVerdict::FmAmVibratoCoupled
        );

    let action = if is_generative {
        RepairAction::PreserveUntouched
    } else if nr_regime == NrRegime::SpectralGateNrErosion {
        // Law 9: Spectral-gating erosion unconditionally locks out subtractive cleanup.
        RepairAction::ModalInpaintDeficitOnly
    } else if periodic_physical && !is_nr_erosion && !energy_exogenous {
        // Law 8: Legitimate beating, vibrato, and tremolo override log-dB cusp alarms.
        RepairAction::PreserveUntouched
    } else if energy_exogenous && !input.is_coupled_body_resonance {
        match input.mode {
            CausalMode::KnownInstrumentRestoration { .. } => RepairAction::AdditiveAttenuate,
            CausalMode::ConservativeArtifactOnly => RepairAction::FlagAmbiguousNoAutoEdit,
            CausalMode::GenerativeInstrumentDesign => RepairAction::PreserveUntouched,
        }
    } else if energy_verdict == EnergyAuditVerdict::PassiveCoupledExchange
        && input.is_coupled_body_resonance
        && !is_nr_erosion
    {
        RepairAction::PreserveUntouched
    } else if is_nr_erosion {
        RepairAction::ModalInpaintDeficitOnly
    } else if phasor_verdict == PhasorAuditVerdict::ArtificialDropoutDetected
        && contamination == ContaminationKind::Clean
    {
        match input.mode {
            CausalMode::KnownInstrumentRestoration { .. } => RepairAction::ModalInpaintDeficitOnly,
            _ => RepairAction::FlagAmbiguousNoAutoEdit,
        }
    } else {
        decide_repair_action(contamination, input.mode, input.is_coupled_body_resonance)
    };

    let subtractive_locked_out = is_generative
        || nr_regime == NrRegime::SpectralGateNrErosion
        || is_nr_erosion
        || energy_decision == ResidualDecision::CausallyAmbiguous
        || input.is_coupled_body_resonance;

    PipelineDecision {
        nr_regime,
        rayleigh_spread_db,
        phasor_verdict,
        energy_verdict,
        energy_max_jump,
        energy_decision,
        contamination,
        action,
        subtractive_locked_out,
        hull_gamma,
        gated_alpha,
    }
}

/// Apply conservative deficit-only modal inpainting (`beta <= 0.50`) only when permitted
/// by `decision.action`. Guarantees bit-identical copy of `obs_db` otherwise, and
/// bit-identical preservation wherever `mask[i] == 0.0`.
pub fn apply_safe_pipeline_repair(
    decision: &PipelineDecision,
    obs_db: &[f64],
    phys_db: &[f64],
    mask: &[f64],
    out_db: &mut [f64],
    cfg: InpaintConfig,
) {
    let n = obs_db.len().min(out_db.len());
    if decision.action != RepairAction::ModalInpaintDeficitOnly {
        out_db[..n].copy_from_slice(&obs_db[..n]);
        return;
    }
    let safe_beta = cfg.beta_max.clamp(0.0, 0.50);
    inpaint_eroded_envelope_db(
        obs_db,
        phys_db,
        mask,
        out_db,
        safe_beta,
        cfg.sigma_obs_sq,
        cfg.sigma_phys_sq,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::passivity::DEFAULT_ENERGY_JUMP_THRESH;
    use std::f64::consts::PI;

    fn beating_phasor(n: usize) -> Vec<Complex> {
        let dt = 0.008;
        (0..n)
            .map(|i| {
                let t = i as f64 * dt;
                let a = (-0.9 * t).exp();
                let b = 0.85 * (-0.95 * t).exp();
                let w = 2.0 * PI * 3.5 * t + 0.5;
                Complex::new(a + b * w.cos(), b * w.sin())
            })
            .collect()
    }

    #[test]
    fn law9_erosion_locks_out_subtractive_and_preserves_untouched_bits() {
        let mut off_bins = [
            -48.0, -47.0, -46.0, -45.0, -44.0, -43.0, -42.0, -41.0, -14.0, -10.0,
        ];
        let phasor = beating_phasor(48);
        let drops = vec![0.0; 48];
        let energy: Vec<f64> = (0..32).map(|i| (-0.04 * i as f64).exp()).collect();
        let phys = vec![-12.0; 40];
        let mut obs = phys.clone();
        for v in obs.iter_mut().take(20).skip(10) {
            *v = -50.0;
        }
        let mode = CausalMode::KnownInstrumentRestoration {
            instrument_id: "guitar",
        };
        let dec = evaluate_causal_pipeline(PipelineInput {
            mode: &mode,
            off_harmonic_db: &mut off_bins,
            ridge_score: 9.5,
            phasor: &phasor,
            drop_db: &drops,
            vib_cents_std: 0.0,
            fm_am_corr: 0.0,
            energy_post_onset: &energy,
            energy_jump_thresh: DEFAULT_ENERGY_JUMP_THRESH,
            is_periodic_anomaly: false,
            is_coupled_body_resonance: false,
            obs_db: &obs,
            phys_db: &phys,
            target_mode: 16,
            m_max_anchor: 2,
            sigma0_hat: 20.0,
            sigma1_hat: 1.5,
            alpha_prior: 4.2,
        });
        assert_eq!(dec.nr_regime, NrRegime::SpectralGateNrErosion);
        assert_eq!(dec.action, RepairAction::ModalInpaintDeficitOnly);
        assert!(dec.subtractive_locked_out);
        assert!(dec.hull_gamma < 0.002);

        let mut mask = vec![0.0; 40];
        for m in mask.iter_mut().take(20).skip(10) {
            *m = 1.0;
        }
        let mut out = vec![0.0; 40];
        apply_safe_pipeline_repair(
            &dec,
            &obs,
            &phys,
            &mask,
            &mut out,
            InpaintConfig {
                beta_max: 0.95,
                sigma_obs_sq: 9.0,
                sigma_phys_sq: 1.0,
            },
        );
        for i in 0..40 {
            if mask[i] == 0.0 {
                assert_eq!(out[i].to_bits(), obs[i].to_bits());
            } else {
                assert!(out[i] > obs[i]);
            }
        }
    }

    #[test]
    fn generative_mode_and_law8_beating_preserve_untouched() {
        let mut clean_bins = [-40.0, -39.0, -38.0, -37.0, -36.0, -35.0, -34.0, -33.0];
        let phasor = beating_phasor(48);
        let drops = vec![0.0; 48];
        let mut delayed: Vec<f64> = (0..32).map(|i| (-0.04 * i as f64).exp()).collect();
        delayed[16] += 0.5;
        let phys = vec![-12.0; 24];

        let gen = evaluate_causal_pipeline(PipelineInput {
            mode: &CausalMode::GenerativeInstrumentDesign,
            off_harmonic_db: &mut clean_bins,
            ridge_score: 10.0,
            phasor: &phasor,
            drop_db: &drops,
            vib_cents_std: 0.0,
            fm_am_corr: 0.0,
            energy_post_onset: &delayed,
            energy_jump_thresh: DEFAULT_ENERGY_JUMP_THRESH,
            is_periodic_anomaly: false,
            is_coupled_body_resonance: true,
            obs_db: &phys,
            phys_db: &phys,
            target_mode: 2,
            m_max_anchor: 2,
            sigma0_hat: 1.8,
            sigma1_hat: 0.05,
            alpha_prior: 1.9,
        });
        assert_eq!(gen.action, RepairAction::PreserveUntouched);
        assert!(gen.subtractive_locked_out);
        assert!((gen.hull_gamma - 1.0).abs() < 1.0e-12);

        let passive_e: Vec<f64> = (0..32).map(|i| (-0.04 * i as f64).exp()).collect();
        let beat = evaluate_causal_pipeline(PipelineInput {
            mode: &CausalMode::KnownInstrumentRestoration {
                instrument_id: "cello",
            },
            off_harmonic_db: &mut clean_bins,
            ridge_score: 1.0,
            phasor: &phasor,
            drop_db: &drops,
            vib_cents_std: 0.0,
            fm_am_corr: 0.0,
            energy_post_onset: &passive_e,
            energy_jump_thresh: DEFAULT_ENERGY_JUMP_THRESH,
            is_periodic_anomaly: true,
            is_coupled_body_resonance: false,
            obs_db: &phys,
            phys_db: &phys,
            target_mode: 4,
            m_max_anchor: 8,
            sigma0_hat: 1.8,
            sigma1_hat: 0.05,
            alpha_prior: 2.3,
        });
        assert_eq!(beat.phasor_verdict, PhasorAuditVerdict::CleanOrPhysical);
        assert_eq!(beat.action, RepairAction::PreserveUntouched);
    }
}
