// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Pure-physics, zero-AI layer-attribution and Spleeter-compatible (`2-stem`, `4-stem`, `5-stem`)
//! Partition-of-Unity brick conservation contract (`VectraCraft VX` Layer-5 Foundation Socket).
//!
//! Design scope and architectural honesty:
//! - **Zero Neural Weights Inside `VectraCraft VX`**: `VectraCraft` and `VectraCraft VX` do not
//!   ship neural masks or claim blind mixed-master stem separation today. By default,
//!   [`PassthroughObservationalFoundation`] preserves `100%` of every acoustic brick on
//!   [`VxStemRole::MasterUnassigned`] while exposing deterministic physical observables.
//! - **Fundamental Sorting & Conservation Socket Ready for Future Solvers**: Defines the exact
//!   fixed-point `Q16` (`65,535 = 1.0`) Partition-of-Unity simplex across canonical `2-stem`,
//!   `4-stem`, and `5-stem` topologies so future deterministic dispersion-clustering solvers or
//!   external research pipelines can assign soft brick shares that always sum back to the
//!   original complex wave-image master with zero energy loss and zero phase smear.

/// Maximum stem lanes supported inside a single Partition-of-Unity brick simplex.
pub const MAX_VX_STEM_LANES: usize = 6;

/// Exact `16-bit` unsigned integer unity quantum (`65,535 == 1.000000`) guaranteeing exact sum conservation.
pub const VX_SIMPLEX_UNITY_Q16: u16 = u16::MAX;

/// Canonical stem roles covering passthrough master and `2 / 4 / 5`-stem Spleeter-class layouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxStemRole {
    /// Intact unsplit master signal (default honest workstation behavior today).
    MasterUnassigned,
    /// Lead or backing vocal / primary centered melodic voice.
    VocalsOrLead,
    /// Broadband percussive attacks (kick, snare, cymbals, plucked transients).
    DrumsAndPercussion,
    /// Low-frequency harmonic foundation (`18–320 Hz` fundamentals and overtones).
    BassFoundation,
    /// Keyboard, piano, or dispersive struck-string harmonic accompaniment (`5-stem` layout).
    PianoOrKeys,
    /// Remaining harmonic instruments and ambient accompaniment.
    OtherHarmonicAccompaniment,
}

/// Canonical stem-lane topologies supported by the `VectraCraft VX` multi-signal `VCS1MSB1` socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxStemTopology {
    /// Default active mode (`1` lane): zero stem splitting claimed; `100%` intact master preservation.
    PassthroughSingleMaster,
    /// Classic `2-stem` layout (`VocalsOrLead` + `OtherHarmonicAccompaniment`).
    TwoStemCanonical,
    /// Classic `4-stem` Spleeter-compatible layout (`Vocals`, `Drums`, `Bass`, `Other`).
    FourStemCanonical,
    /// Classic `5-stem` Spleeter-compatible layout (`Vocals`, `Drums`, `Bass`, `PianoOrKeys`, `Other`).
    FiveStemCanonical,
}

impl VxStemTopology {
    /// Returns the ordered stem roles active for the selected topology.
    pub const fn roles(self) -> &'static [VxStemRole] {
        match self {
            Self::PassthroughSingleMaster => &[VxStemRole::MasterUnassigned],
            Self::TwoStemCanonical => &[
                VxStemRole::VocalsOrLead,
                VxStemRole::OtherHarmonicAccompaniment,
            ],
            Self::FourStemCanonical => &[
                VxStemRole::VocalsOrLead,
                VxStemRole::DrumsAndPercussion,
                VxStemRole::BassFoundation,
                VxStemRole::OtherHarmonicAccompaniment,
            ],
            Self::FiveStemCanonical => &[
                VxStemRole::VocalsOrLead,
                VxStemRole::DrumsAndPercussion,
                VxStemRole::BassFoundation,
                VxStemRole::PianoOrKeys,
                VxStemRole::OtherHarmonicAccompaniment,
            ],
        }
    }

    /// Number of active stem lanes (`1`, `2`, `4`, or `5`).
    pub const fn lane_count(self) -> usize {
        self.roles().len()
    }
}

/// Four zero-phase Volume V transducer frequency zones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxTransducerBand {
    Sub18To90Hz,
    LowBody90To320Hz,
    CoreMid320To3200Hz,
    Air3200HzPlus,
}

/// Pure deterministic physical observables attached to an individual wave-image or stroke brick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VxBrickPhysicalObservables {
    pub band: VxTransducerBand,
    /// Differential fast-over-slow envelope ratio (`E_fast / E_slow`) quantized to `0..=65535`.
    pub transient_crest_q16: u16,
    /// Mid-vs-Side center phase coherence (`65535` = dead-center mono, `0` = pure wide side).
    pub center_coherence_q16: u16,
    /// Stiff-string / modal inharmonic dispersion signature (`0..=65535`) from Rosetta priors.
    pub dispersion_stiffness_q16: u16,
    /// Pitch-independent vocal/bore formant envelope stability (`0..=65535`).
    pub formant_stability_q16: u16,
}

/// Non-destructive physical tendency label derived strictly from observable brick physics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxObservableLayerCue {
    BroadbandPercussiveAttack,
    SubOrBassFoundation,
    CenteredFormantSustained,
    DispersiveOrWideHarmonic,
}

impl VxBrickPhysicalObservables {
    /// Summarizes the dominant physical cue on a brick for inspection and downstream research
    /// without altering or splitting audio.
    pub const fn dominant_physical_cue(&self) -> VxObservableLayerCue {
        if self.transient_crest_q16 >= 42_598 {
            VxObservableLayerCue::BroadbandPercussiveAttack
        } else if matches!(
            self.band,
            VxTransducerBand::Sub18To90Hz | VxTransducerBand::LowBody90To320Hz
        ) && self.formant_stability_q16 < 32_768
        {
            VxObservableLayerCue::SubOrBassFoundation
        } else if self.center_coherence_q16 >= 39_321 && self.formant_stability_q16 >= 36_044 {
            VxObservableLayerCue::CenteredFormantSustained
        } else {
            VxObservableLayerCue::DispersiveOrWideHarmonic
        }
    }
}

/// Exact integer Partition-of-Unity stem weight simplex (`sum == 65,535`) for a single acoustic brick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VxBrickStemSimplex {
    topology: VxStemTopology,
    weights_q16: [u16; MAX_VX_STEM_LANES],
}

impl VxBrickStemSimplex {
    /// Places `100%` (`65,535`) of brick energy onto lane `0`, leaving all other lanes at `0`.
    pub const fn unity_on_first_lane(topology: VxStemTopology) -> Self {
        let mut weights_q16 = [0u16; MAX_VX_STEM_LANES];
        weights_q16[0] = VX_SIMPLEX_UNITY_Q16;
        Self {
            topology,
            weights_q16,
        }
    }

    /// Normalizes arbitrary non-negative candidate weights onto the exact `65,535` integer simplex
    /// via largest-remainder conservation. Non-finite, negative, or all-zero inputs safely fall
    /// back to `unity_on_first_lane` with zero panics and zero energy drift.
    pub fn from_candidate_weights(topology: VxStemTopology, raw_weights: &[f32]) -> Self {
        let k = topology.lane_count();
        let mut clean = [0.0f64; MAX_VX_STEM_LANES];
        let mut total = 0.0f64;
        let limit = k.min(raw_weights.len());
        for idx in 0..limit {
            let v = raw_weights[idx];
            if v.is_finite() && v > 0.0 {
                let vf = f64::from(v);
                clean[idx] = vf;
                total += vf;
            }
        }
        if !total.is_finite() || total <= 0.0 {
            return Self::unity_on_first_lane(topology);
        }

        let scale = f64::from(VX_SIMPLEX_UNITY_Q16) / total;
        let mut weights_q16 = [0u16; MAX_VX_STEM_LANES];
        let mut remainders = [0.0f64; MAX_VX_STEM_LANES];
        let mut assigned_sum: u32 = 0;

        for idx in 0..k {
            let exact = clean[idx] * scale;
            let floored = exact.floor();
            let q = (floored as u32).min(u32::from(VX_SIMPLEX_UNITY_Q16)) as u16;
            weights_q16[idx] = q;
            remainders[idx] = exact - floored;
            assigned_sum += u32::from(q);
        }

        let target = u32::from(VX_SIMPLEX_UNITY_Q16);
        while assigned_sum < target {
            let mut best_idx = 0usize;
            let mut best_rem = -1.0f64;
            for (idx, &rem) in remainders.iter().enumerate().take(k) {
                if rem > best_rem && weights_q16[idx] < VX_SIMPLEX_UNITY_Q16 {
                    best_rem = rem;
                    best_idx = idx;
                }
            }
            weights_q16[best_idx] = weights_q16[best_idx].saturating_add(1);
            remainders[best_idx] = -1.0;
            assigned_sum += 1;
        }

        Self {
            topology,
            weights_q16,
        }
    }

    /// Active stem topology for this brick simplex.
    pub const fn topology(&self) -> VxStemTopology {
        self.topology
    }

    /// Active `Q16` weights (`sum == 65,535`).
    pub fn active_weights_q16(&self) -> &[u16] {
        &self.weights_q16[..self.topology.lane_count()]
    }

    /// Splits a complex wave-image brick `(re, im)` across active stem lanes while preserving phase.
    pub fn project_complex_brick(&self, re: f32, im: f32) -> [(f32, f32); MAX_VX_STEM_LANES] {
        let mut out = [(0.0f32, 0.0f32); MAX_VX_STEM_LANES];
        let clean_re = if re.is_finite() && re.abs() >= 1.0e-15 {
            re
        } else {
            0.0
        };
        let clean_im = if im.is_finite() && im.abs() >= 1.0e-15 {
            im
        } else {
            0.0
        };
        let inv = 1.0f64 / f64::from(VX_SIMPLEX_UNITY_Q16);
        let k = self.topology.lane_count();
        for (slot, &wq) in out.iter_mut().zip(self.weights_q16.iter()).take(k) {
            let g = (f64::from(wq) * inv) as f32;
            let pr = clean_re * g;
            let pi = clean_im * g;
            *slot = (
                if pr.is_finite() && pr.abs() >= 1.0e-15 {
                    pr
                } else {
                    0.0
                },
                if pi.is_finite() && pi.abs() >= 1.0e-15 {
                    pi
                } else {
                    0.0
                },
            );
        }
        out
    }
}

/// Sums projected stem-lane complex bricks back into the master complex brick.
pub fn recombine_projected_stem_bricks(
    lanes: &[(f32, f32); MAX_VX_STEM_LANES],
    topology: VxStemTopology,
) -> (f32, f32) {
    let mut sum_re = 0.0f64;
    let mut sum_im = 0.0f64;
    for &(r, i) in lanes.iter().take(topology.lane_count()) {
        if r.is_finite() && r.abs() >= 1.0e-15 {
            sum_re += f64::from(r);
        }
        if i.is_finite() && i.abs() >= 1.0e-15 {
            sum_im += f64::from(i);
        }
    }
    let out_re = sum_re as f32;
    let out_im = sum_im as f32;
    (
        if out_re.is_finite() && out_re.abs() >= 1.0e-15 {
            out_re
        } else {
            0.0
        },
        if out_im.is_finite() && out_im.abs() >= 1.0e-15 {
            out_im
        } else {
            0.0
        },
    )
}

/// Open pure-Rust foundation trait for future deterministic or external Spleeter-class layer solvers.
pub trait VxLayerAttributionFoundation {
    /// Target stem-lane topology (`1`, `2`, `4`, or `5` lanes).
    fn topology(&self) -> VxStemTopology;

    /// Computes a Partition-of-Unity weight simplex for one brick from physical observables.
    fn attribute_brick(&self, observables: &VxBrickPhysicalObservables) -> VxBrickStemSimplex;
}

/// Default honest workstation implementation shipped today: exposes all four physical brick
/// observables while keeping `100%` of acoustic energy intact on `PassthroughSingleMaster`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassthroughObservationalFoundation;

impl VxLayerAttributionFoundation for PassthroughObservationalFoundation {
    fn topology(&self) -> VxStemTopology {
        VxStemTopology::PassthroughSingleMaster
    }

    fn attribute_brick(&self, _observables: &VxBrickPhysicalObservables) -> VxBrickStemSimplex {
        VxBrickStemSimplex::unity_on_first_lane(VxStemTopology::PassthroughSingleMaster)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passthrough_foundation_preserves_master_bit_identically_without_claiming_split() {
        let foundation = PassthroughObservationalFoundation;
        let obs = VxBrickPhysicalObservables {
            band: VxTransducerBand::CoreMid320To3200Hz,
            transient_crest_q16: 12_000,
            center_coherence_q16: 52_000,
            dispersion_stiffness_q16: 8_000,
            formant_stability_q16: 48_000,
        };
        assert_eq!(
            obs.dominant_physical_cue(),
            VxObservableLayerCue::CenteredFormantSustained
        );
        let simplex = foundation.attribute_brick(&obs);
        assert_eq!(simplex.active_weights_q16(), &[VX_SIMPLEX_UNITY_Q16]);
        let projected = simplex.project_complex_brick(0.4125, -0.2875);
        let (rec_re, rec_im) = recombine_projected_stem_bricks(&projected, simplex.topology());
        assert_eq!(rec_re, 0.4125);
        assert_eq!(rec_im, -0.2875);
    }

    #[test]
    fn spleeter_two_four_and_five_stem_topologies_conserve_exact_unity_sum() {
        for (topo, weights) in [
            (VxStemTopology::TwoStemCanonical, &[0.63f32, 0.37][..]),
            (
                VxStemTopology::FourStemCanonical,
                &[0.333f32, 0.222, 0.111, 0.334][..],
            ),
            (
                VxStemTopology::FiveStemCanonical,
                &[0.19f32, 0.23, 0.17, 0.29, 0.12][..],
            ),
        ] {
            let simplex = VxBrickStemSimplex::from_candidate_weights(topo, weights);
            let sum_u32: u32 = simplex
                .active_weights_q16()
                .iter()
                .map(|&w| u32::from(w))
                .sum();
            assert_eq!(sum_u32, u32::from(VX_SIMPLEX_UNITY_Q16));

            let orig_re = -0.731_415f32;
            let orig_im = 0.519_265f32;
            let lanes = simplex.project_complex_brick(orig_re, orig_im);
            let (rec_re, rec_im) = recombine_projected_stem_bricks(&lanes, topo);
            assert!((rec_re - orig_re).abs() < 1.0e-6);
            assert!((rec_im - orig_im).abs() < 1.0e-6);
        }
    }

    #[test]
    fn malformed_nan_negative_or_zero_weights_never_panic_and_conserve_unity() {
        let simplex = VxBrickStemSimplex::from_candidate_weights(
            VxStemTopology::FourStemCanonical,
            &[f32::NAN, -4.0, 0.0, f32::INFINITY],
        );
        let sum_u32: u32 = simplex
            .active_weights_q16()
            .iter()
            .map(|&w| u32::from(w))
            .sum();
        assert_eq!(sum_u32, u32::from(VX_SIMPLEX_UNITY_Q16));
        assert_eq!(simplex.active_weights_q16()[0], VX_SIMPLEX_UNITY_Q16);
    }

    #[test]
    fn physical_observable_cues_distinguish_percussion_bass_vocal_formant_and_wide_harmonic() {
        let drum = VxBrickPhysicalObservables {
            band: VxTransducerBand::CoreMid320To3200Hz,
            transient_crest_q16: 55_000,
            center_coherence_q16: 45_000,
            dispersion_stiffness_q16: 10_000,
            formant_stability_q16: 5_000,
        };
        let bass = VxBrickPhysicalObservables {
            band: VxTransducerBand::Sub18To90Hz,
            transient_crest_q16: 15_000,
            center_coherence_q16: 60_000,
            dispersion_stiffness_q16: 12_000,
            formant_stability_q16: 10_000,
        };
        let wide_gtr = VxBrickPhysicalObservables {
            band: VxTransducerBand::CoreMid320To3200Hz,
            transient_crest_q16: 18_000,
            center_coherence_q16: 14_000,
            dispersion_stiffness_q16: 44_000,
            formant_stability_q16: 12_000,
        };
        assert_eq!(
            drum.dominant_physical_cue(),
            VxObservableLayerCue::BroadbandPercussiveAttack
        );
        assert_eq!(
            bass.dominant_physical_cue(),
            VxObservableLayerCue::SubOrBassFoundation
        );
        assert_eq!(
            wide_gtr.dominant_physical_cue(),
            VxObservableLayerCue::DispersiveOrWideHarmonic
        );
    }

    #[test]
    fn non_finite_complex_bricks_are_sanitized_across_all_stem_lanes() {
        let simplex = VxBrickStemSimplex::from_candidate_weights(
            VxStemTopology::FiveStemCanonical,
            &[1.0, 0.0, 0.0, 0.0, 0.0],
        );
        let projected = simplex.project_complex_brick(f32::NAN, f32::INFINITY);
        assert!(projected.iter().all(|&(r, i)| r == 0.0 && i == 0.0));

        let corrupted_lanes = [
            (f32::NAN, 0.5),
            (0.25, f32::NEG_INFINITY),
            (1.0e-20, -1.0e-20),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
        ];
        let (rec_re, rec_im) =
            recombine_projected_stem_bricks(&corrupted_lanes, VxStemTopology::FiveStemCanonical);
        assert_eq!(rec_re, 0.25);
        assert_eq!(rec_im, 0.5);
    }
}
