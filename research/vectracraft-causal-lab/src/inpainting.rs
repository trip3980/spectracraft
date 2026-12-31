//! Milestone M3 — NR-Erosion Classifier & Local Phase-Coherent Modal Inpainting (`02` §5.2, §6).
//!
//! Separates additive tonal interference from subtractive spectral-gating / NR erosion
//! so subtractive cleanup is NEVER applied to holes (`50/56` worsened in Study 4).
//! Guarantees bit-identical untouched output wherever `mask[i] == 0.0`.
//!
//! Track B isolated research module. Zero `.unwrap()` / `.expect()`.

use crate::{partial_shrinkage_beta, CausalMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContaminationKind {
    Clean,
    AdditiveTonalInterference,
    SubtractiveNrErosion,
    Ambiguous,
}

/// Safe action policy enforcing `01_VECTRACRAFT_BIBLE.md` Law 6 (`One Sound, Two Causes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepairAction {
    PreserveUntouched,
    AdditiveAttenuate,
    ModalInpaintDeficitOnly,
    FlagAmbiguousNoAutoEdit,
}

/// Gate repair action by both contamination type AND explicit `CausalMode` ontology prior.
/// Never auto-strips an additive-looking coupled resonance under `GenerativeInstrumentDesign`
/// or `ConservativeArtifactOnly` without confirmed physical residual certification.
pub fn decide_repair_action(
    kind: ContaminationKind,
    mode: &CausalMode,
    is_coupled_body_resonance: bool,
) -> RepairAction {
    match kind {
        ContaminationKind::Clean => RepairAction::PreserveUntouched,
        ContaminationKind::SubtractiveNrErosion => match mode {
            CausalMode::GenerativeInstrumentDesign => RepairAction::PreserveUntouched,
            _ => RepairAction::ModalInpaintDeficitOnly,
        },
        ContaminationKind::AdditiveTonalInterference => {
            if is_coupled_body_resonance {
                return RepairAction::PreserveUntouched;
            }
            match mode {
                CausalMode::KnownInstrumentRestoration { .. } => RepairAction::AdditiveAttenuate,
                CausalMode::ConservativeArtifactOnly => RepairAction::FlagAmbiguousNoAutoEdit,
                CausalMode::GenerativeInstrumentDesign => RepairAction::PreserveUntouched,
            }
        }
        ContaminationKind::Ambiguous => RepairAction::FlagAmbiguousNoAutoEdit,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContaminationFeatures {
    /// Fraction of evaluated bins/frames exceeding local passive model by `> excess_db`.
    pub excess_pos_ratio: f64,
    /// Fraction of bins/frames dropping below local passive model by `> deficit_db`.
    pub deficit_hole_ratio: f64,
    /// Fraction of active-neighborhood frames clamped near floor (`< floor_db`).
    pub floor_clamp_ratio: f64,
    /// Mean signed residual `(obs_db - phys_db)`.
    pub mean_signed_diff_db: f64,
}

/// Extract asymmetric positive-excess vs negative-deficit features comparing
/// `obs_db` against passive reference envelope `phys_db`.
pub fn extract_contamination_features(
    obs_db: &[f64],
    phys_db: &[f64],
    excess_db: f64,
    deficit_db: f64,
    floor_db: f64,
) -> ContaminationFeatures {
    let n = obs_db.len().min(phys_db.len());
    if n == 0 || !excess_db.is_finite() || !deficit_db.is_finite() || !floor_db.is_finite() {
        return ContaminationFeatures {
            excess_pos_ratio: 0.0,
            deficit_hole_ratio: 0.0,
            floor_clamp_ratio: 0.0,
            mean_signed_diff_db: 0.0,
        };
    }
    let safe_excess_db = excess_db.max(0.0);
    let safe_deficit_db = deficit_db.max(0.0);
    let mut pos = 0usize;
    let mut neg = 0usize;
    let mut clamped = 0usize;
    let mut valid = 0usize;
    let mut sum_diff = 0.0;
    for i in 0..n {
        if !obs_db[i].is_finite() || !phys_db[i].is_finite() {
            continue;
        }
        let obs = obs_db[i].clamp(-1.0e6, 1.0e6);
        let phys = phys_db[i].clamp(-1.0e6, 1.0e6);
        valid += 1;
        let diff = obs - phys;
        sum_diff += diff;
        if diff > safe_excess_db {
            pos += 1;
        }
        if diff < -safe_deficit_db && phys > floor_db + 6.0 {
            neg += 1;
        }
        if obs <= floor_db && phys > floor_db + 10.0 {
            clamped += 1;
        }
    }
    if valid == 0 {
        return ContaminationFeatures {
            excess_pos_ratio: 0.0,
            deficit_hole_ratio: 0.0,
            floor_clamp_ratio: 0.0,
            mean_signed_diff_db: 0.0,
        };
    }
    let inv = 1.0 / valid as f64;
    ContaminationFeatures {
        excess_pos_ratio: pos as f64 * inv,
        deficit_hole_ratio: neg as f64 * inv,
        floor_clamp_ratio: clamped as f64 * inv,
        mean_signed_diff_db: sum_diff * inv,
    }
}

/// Classify whether a detected anomaly is clean, additive interference, or subtractive NR erosion.
pub fn classify_contamination(f: ContaminationFeatures) -> ContaminationKind {
    if !f.excess_pos_ratio.is_finite()
        || !f.deficit_hole_ratio.is_finite()
        || !f.floor_clamp_ratio.is_finite()
        || !f.mean_signed_diff_db.is_finite()
    {
        return ContaminationKind::Ambiguous;
    }
    let has_additive = f.excess_pos_ratio >= 0.04 && f.mean_signed_diff_db > 0.35;
    let has_erosion = f.deficit_hole_ratio >= 0.05 || f.floor_clamp_ratio >= 0.03;

    match (has_additive, has_erosion) {
        (false, false) => ContaminationKind::Clean,
        (true, false) => ContaminationKind::AdditiveTonalInterference,
        (false, true) => ContaminationKind::SubtractiveNrErosion,
        (true, true) => {
            if f.deficit_hole_ratio >= f.excess_pos_ratio * 1.15 || f.floor_clamp_ratio >= 0.05 {
                ContaminationKind::SubtractiveNrErosion
            } else {
                ContaminationKind::Ambiguous
            }
        }
    }
}

/// Local phase-coherent modal energy inpainting for NR-eroded regions (`02` §6.1–6.2).
/// Untouched samples where `mask[i] == 0.0` are guaranteed bit-identical.
pub fn inpaint_eroded_envelope_db(
    obs_db: &[f64],
    phys_db: &[f64],
    mask: &[f64],
    out_db: &mut [f64],
    beta_max: f64,
    sigma_obs_sq: f64,
    sigma_phys_sq: f64,
) {
    let out_len = obs_db.len().min(out_db.len());
    let n = out_len.min(phys_db.len()).min(mask.len());
    for i in 0..n {
        let w = mask[i];
        if !w.is_finite() || w == 0.0 || !obs_db[i].is_finite() || !phys_db[i].is_finite() {
            out_db[i] = obs_db[i];
            continue;
        }
        // Only fill genuine deficits; never suppress intentional peaks above phys_db.
        if obs_db[i] >= phys_db[i] {
            out_db[i] = obs_db[i];
            continue;
        }
        let beta = partial_shrinkage_beta(beta_max, w, 1.0, sigma_obs_sq, sigma_phys_sq);
        let blended = if beta.is_finite() {
            let b = beta.clamp(0.0, 1.0);
            (1.0 - b) * obs_db[i] + b * phys_db[i]
        } else {
            obs_db[i]
        };
        out_db[i] = if blended.is_finite() {
            blended
        } else {
            obs_db[i]
        };
    }
    if n < out_len {
        out_db[n..out_len].copy_from_slice(&obs_db[n..out_len]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untouched_regions_are_bit_identical_and_erosion_is_detected() {
        let phys = vec![-12.0; 100];
        let mut eroded = phys.clone();
        for v in eroded.iter_mut().take(30).skip(15) {
            *v = -55.0; // spectral-gating hole
        }
        let feat = extract_contamination_features(&eroded, &phys, 4.5, 6.0, -45.0);
        assert_eq!(
            classify_contamination(feat),
            ContaminationKind::SubtractiveNrErosion
        );

        let mut mask = vec![0.0; 100];
        for m in mask.iter_mut().take(30).skip(15) {
            *m = 1.0;
        }
        let mut out = vec![0.0; 100];
        inpaint_eroded_envelope_db(&eroded, &phys, &mask, &mut out, 0.65, 9.0, 1.0);
        for i in 0..100 {
            if mask[i] == 0.0 {
                assert_eq!(out[i].to_bits(), eroded[i].to_bits());
            } else {
                assert!(out[i] > eroded[i]);
            }
        }
    }

    #[test]
    fn causal_mode_protects_coupled_resonance_from_auto_removal() {
        assert_eq!(
            decide_repair_action(
                ContaminationKind::AdditiveTonalInterference,
                &CausalMode::KnownInstrumentRestoration {
                    instrument_id: "guitar"
                },
                true
            ),
            RepairAction::PreserveUntouched
        );
        assert_eq!(
            decide_repair_action(
                ContaminationKind::AdditiveTonalInterference,
                &CausalMode::KnownInstrumentRestoration {
                    instrument_id: "guitar"
                },
                false
            ),
            RepairAction::AdditiveAttenuate
        );
        assert_eq!(
            decide_repair_action(
                ContaminationKind::AdditiveTonalInterference,
                &CausalMode::ConservativeArtifactOnly,
                false
            ),
            RepairAction::FlagAmbiguousNoAutoEdit
        );
        assert_eq!(
            decide_repair_action(
                ContaminationKind::SubtractiveNrErosion,
                &CausalMode::ConservativeArtifactOnly,
                false
            ),
            RepairAction::ModalInpaintDeficitOnly
        );
    }

    #[test]
    fn stage4_inpainting_guards_extreme_db_overflow_and_empty_slices() {
        let feat = extract_contamination_features(
            &[1.0e308, -1.0e308, f64::NAN],
            &[-1.0e308, 1.0e308, 0.0],
            4.5,
            6.0,
            -45.0,
        );
        assert!(feat.mean_signed_diff_db.is_finite());
        assert!(feat.excess_pos_ratio.is_finite());
        assert!(feat.deficit_hole_ratio.is_finite());

        let mut out = [0.0_f64; 3];
        inpaint_eroded_envelope_db(
            &[-1.0e308, -20.0, f64::NAN],
            &[1.0e308, -10.0, -10.0],
            &[1.0, 1.0, 1.0],
            &mut out,
            0.65,
            9.0,
            1.0,
        );
        assert!(out[0].is_finite());
        assert!(out[1].is_finite() && out[1] > -20.0);
        assert!(out[2].is_nan());
    }
}
