// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Track B Stage-4 `evolve_gate` adapter pairing numeric challenger checks with
//! `PerceptualAcousticSanityAuditor` physical decay sanity gates.

use crate::evolve_gate::{evaluate_dsp_challenger_cascade, EvolveDisposition};
use crate::real_recording_acoustic_guard_and_healer::{
    AcousticDecayVerdict, PerceptualAcousticSanityAuditor,
};

/// Combined Stage-4 guarded verdict pairing `evolve_gate` numerical checks with automated
/// perceptual and acoustic rejection so headless CI never passes `"boing"` or lifeless artifacts.
#[derive(Debug, Clone, PartialEq)]
pub enum AcousticGuardedEvolveVerdict {
    RejectedByNumericCascade(EvolveDisposition),
    RejectedByAcousticDecayGate(AcousticDecayVerdict),
    PassedNumericAndAcousticGates {
        cascade_verdict: EvolveDisposition,
        acoustic_verdict: AcousticDecayVerdict,
    },
}

impl PerceptualAcousticSanityAuditor {
    /// Stage-4 wrapper around `evolve_gate::evaluate_dsp_challenger_cascade` ensuring no DSP
    /// challenger in headless CI or Google AI Studio can earn `CandidateAwaitingHumanEarAudit`
    /// or auto-promotion when the rendered challenger note fails physical acoustic decay sanity.
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_challenger_with_acoustic_gate<R, C>(
        &self,
        reference_fn: R,
        challenger_fn: C,
        real_recording_probe: &[f64],
        sample_rate: u32,
        nominal_f0_hz: f64,
        enforce_odd_polarity_symmetry: bool,
        equivalence_tol: f64,
        min_speedup: f64,
        timing_reps: usize,
    ) -> AcousticGuardedEvolveVerdict
    where
        R: Fn(&[f64]) -> Vec<f64>,
        C: Fn(&[f64]) -> Vec<f64>,
    {
        let cascade = evaluate_dsp_challenger_cascade(
            reference_fn,
            &challenger_fn,
            real_recording_probe,
            enforce_odd_polarity_symmetry,
            equivalence_tol,
            min_speedup,
            timing_reps,
        );
        match cascade {
            EvolveDisposition::RejectedStage1NonFiniteOrShape { .. }
            | EvolveDisposition::RejectedStage1SignShortcutTrap { .. }
            | EvolveDisposition::RejectedStage2SubnormalTailLeak { .. } => {
                return AcousticGuardedEvolveVerdict::RejectedByNumericCascade(cascade);
            }
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup { .. }
            | EvolveDisposition::EquivalentNoMaterialSpeedup { .. }
            | EvolveDisposition::CandidateAwaitingHumanEarAudit { .. } => {}
        }

        let chal_audio = challenger_fn(real_recording_probe);
        let acoustic = self.audit_free_decay_note(&chal_audio, sample_rate, nominal_f0_hz);
        match acoustic {
            AcousticDecayVerdict::PassedNaturalAcousticDecay { .. } => {
                AcousticGuardedEvolveVerdict::PassedNumericAndAcousticGates {
                    cascade_verdict: cascade,
                    acoustic_verdict: acoustic,
                }
            }
            fail => AcousticGuardedEvolveVerdict::RejectedByAcousticDecayGate(fail),
        }
    }
}
