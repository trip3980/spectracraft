// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Rosetta Stone v2 Multi-Family Physical Excitation, Resonance-Q, Noise-Coupling,
//! Onset Micro-Transient, and Dispersion-Branched Synthesis Contract (`Laws 33 & 34`).
//!
//! Upgrades all 204 selectable instruments in `CATALOG_204` (`book_priors`) from a passive
//! frequency-and-EQ table into an active physical traffic controller for `.scvec v2` ingestion,
//! dispersion-branched harmonic synthesis, and headless `MirrorReceiptV2` auditing.

use super::{
    InstrumentBookPrior, InstrumentFamily, PhysicalDispersionLaw, PianoScaleParameters, CATALOG_204,
};
use serde::{Deserialize, Serialize};

/// Alias re-using the single canonical 9-family enum in `vx_instruments::book_priors`.
pub type RosettaFamily = InstrumentFamily;

/// Alias re-using the single canonical physical dispersion law enum in `vx_instruments::book_priors`.
pub type PhysicalDispersionKind = PhysicalDispersionLaw;

/// Alias re-using the single canonical physical book prior struct in `vx_instruments::book_priors`.
pub type RosettaSpecimenPrior = InstrumentBookPrior;

/// Compile-time slice alias over all 204 selectable physical instrument and vocal specimens.
pub const ROSETTA_SPECIMEN_CATALOG: &[InstrumentBookPrior; 204] = &CATALOG_204;

impl PhysicalDispersionLaw {
    /// Returns `true` when partials follow exact integer harmonic multiples (`k * f0`), allowing
    /// zero-trig three-term Chebyshev recurrence; returns `false` when string stiffness (`B > 0`)
    /// or non-integer modal ratios require dispersion-warped rotor phase accumulators (Law 33).
    #[inline]
    pub fn supports_integer_chebyshev_recurrence(self, overtone_ratios: &[f64]) -> bool {
        if overtone_ratios.is_empty() {
            return false;
        }
        let integer_grid = overtone_ratios
            .iter()
            .all(|&r| r.is_finite() && r >= 1.0 && (r - r.round()).abs() <= 1.0e-6);
        if !integer_grid {
            return false;
        }
        match self {
            Self::ConicalOrOpenHarmonic
            | Self::CylindricalClosedOdd
            | Self::GlottalSourceFilterLf(_, _)
            | Self::SyahiHarmonicMembrane
            | Self::HammeredShellFacet => true,
            Self::ScaleMappedPiano(preset) => {
                let b = PianoScaleParameters::for_model(preset).predicted_inharmonicity_b(60);
                b.is_finite() && b <= 1.0e-9
            }
            Self::StiffStringFletcher(b) => b.is_finite() && b <= 1.0e-9,
            Self::CantileverTineOrReed
            | Self::UndercutArchBar
            | Self::FreeTubeVirtualPitch
            | Self::AirLoadedKettleMembrane
            | Self::CarillonBellShell => false,
        }
    }
}

/// Physical energy-injection regime governing envelope monotonicity, centroid cooling, and tail checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExcitationRegime {
    /// Single initial strike/pluck (`t_0`); post-attack energy and spectral centroid cool monotonically.
    ImpulsiveFreeDecay,
    /// Continuous lung, bellows, or lip-reed air column; vibrato and breath swells modulate harmonics.
    ContinuousAeroAcousticJetOrReed,
    /// Continuous rosin stick-slip Helmholtz sawtooth drive coupled to passive wooden corpus plates.
    ContinuousStickSlipBowed,
    /// Continuous synchronous electromagnetic tonewheel or transistor oscillator after contact click.
    ContinuousSynchronousElectromagnetic,
}

/// Family-specific non-harmonic turbulence & inter-harmonic valley synthesis contract.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum NoiseCouplingLaw {
    /// Plucked/struck strings, tines, mallets, bells, drums: zero sustain air added to valleys;
    /// physical noise lives strictly inside the initial `onset_transient_window_ms` contact atom.
    SilentSustainOnsetContactOnly,
    /// Flutes, shakuhachi, panpipes, brass, pipe organs, breathy/sung voice: steep `-24 dB/oct`
    /// inter-harmonic valley bands pulsed once per fundamental cycle `g(theta) = dc_floor + cos_depth * cos(theta)`
    /// (normalized to unit RMS) and clamped `release_clamp_below_h1_db` beneath `H1` during release.
    CycleLockedAeroVelocity {
        dc_floor: f64,
        cos_depth: f64,
        release_clamp_below_h1_db: f64,
    },
    /// Bowed strings: narrow rosin stick-slip impulse modulation locked to the once-per-period
    /// Helmholtz corner reversal `(0.5 * (1.0 + cos(theta))).powf(pulse_sharpness)`.
    HelmholtzCornerStickSlip {
        pulse_sharpness: f64,
        release_clamp_below_h1_db: f64,
    },
    /// Synchronous tonewheels after initial 9-busbar key-click: zero sustain turbulence.
    ZeroSustainTurbulence,
}

/// Four-trait physical synthesis and perceptual-audit contract derived for any `CATALOG_204` prior.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RosettaAcousticContract {
    pub excitation: ExcitationRegime,
    pub sub_fundamental_or_body_q: f64,
    pub noise_law: NoiseCouplingLaw,
    pub onset_transient_window_ms: f64,
    pub max_allowed_valley_excess_db: f64,
    pub max_release_hf_excess_share: f64,
}

/// Minimal view of a `RosettaSpecimenPrior` sufficient to derive its exact `RosettaAcousticContract`
/// without breaking existing `CATALOG_204` static array initializers.
#[derive(Debug, Clone, Copy)]
pub struct RosettaPriorView<'a> {
    pub id: &'a str,
    pub family: RosettaFamily,
    pub dispersion: PhysicalDispersionKind,
    pub f0_range_hz: (f64, f64),
    pub overtone_ratios: &'a [f64],
    pub characteristic_cutoff_or_peak_hz: f64,
    pub loaded_q_or_brassiness: f64,
    pub decay_fast_slow_db_per_s: (f64, f64),
}

impl<'a> RosettaPriorView<'a> {
    /// Derives the deterministic multi-family `.scvec v2` and `MirrorReceiptV2` contract for any
    /// of the 204 Rosetta Stone specimens (`Law 33` & `Law 34`).
    pub fn acoustic_contract(&self) -> RosettaAcousticContract {
        match self.family {
            RosettaFamily::GrandAndUprightPianos => RosettaAcousticContract {
                excitation: ExcitationRegime::ImpulsiveFreeDecay,
                sub_fundamental_or_body_q: 0.72,
                noise_law: NoiseCouplingLaw::SilentSustainOnsetContactOnly,
                onset_transient_window_ms: 5.5,
                max_allowed_valley_excess_db: 1.2,
                max_release_hf_excess_share: 0.04,
            },
            RosettaFamily::AcousticAndWorldPluckedStrings => RosettaAcousticContract {
                excitation: ExcitationRegime::ImpulsiveFreeDecay,
                sub_fundamental_or_body_q: 0.78,
                noise_law: NoiseCouplingLaw::SilentSustainOnsetContactOnly,
                onset_transient_window_ms: 2.8,
                max_allowed_valley_excess_db: 1.2,
                max_release_hf_excess_share: 0.04,
            },
            RosettaFamily::ElectricGuitarsAndBasses => RosettaAcousticContract {
                excitation: ExcitationRegime::ImpulsiveFreeDecay,
                sub_fundamental_or_body_q: if self.loaded_q_or_brassiness.is_finite() {
                    self.loaded_q_or_brassiness.clamp(0.7, 3.5)
                } else {
                    1.4
                },
                noise_law: NoiseCouplingLaw::SilentSustainOnsetContactOnly,
                onset_transient_window_ms: 1.8,
                max_allowed_valley_excess_db: 1.0,
                max_release_hf_excess_share: 0.04,
            },
            RosettaFamily::TunedAndAcousticPercussion => RosettaAcousticContract {
                excitation: ExcitationRegime::ImpulsiveFreeDecay,
                sub_fundamental_or_body_q: 14.0,
                noise_law: NoiseCouplingLaw::SilentSustainOnsetContactOnly,
                onset_transient_window_ms: 4.5,
                max_allowed_valley_excess_db: 1.5,
                max_release_hf_excess_share: 0.05,
            },
            RosettaFamily::BowedStrings => RosettaAcousticContract {
                excitation: ExcitationRegime::ContinuousStickSlipBowed,
                sub_fundamental_or_body_q: 22.0,
                noise_law: NoiseCouplingLaw::HelmholtzCornerStickSlip {
                    pulse_sharpness: 6.0,
                    release_clamp_below_h1_db: 28.0,
                },
                onset_transient_window_ms: 24.0,
                max_allowed_valley_excess_db: 2.0,
                max_release_hf_excess_share: 0.07,
            },
            RosettaFamily::WoodwindsAndFreeReeds => {
                // Air-jet flutes/shakuhachi/panpipes/whistles exhibit narrow high-Q (`Q = 26`)
                // vented sub-fundamental bore modes and strong cycle-locked jet whisper.
                let is_flute_jet = self.id.contains("flute")
                    || self.id.contains("piccolo")
                    || self.id.contains("shakuhachi")
                    || self.id.contains("traverso")
                    || self.id.contains("recorder")
                    || self.id.contains("whistle")
                    || self.id.contains("panpipe");
                RosettaAcousticContract {
                    excitation: ExcitationRegime::ContinuousAeroAcousticJetOrReed,
                    sub_fundamental_or_body_q: if is_flute_jet { 26.0 } else { 18.0 },
                    noise_law: NoiseCouplingLaw::CycleLockedAeroVelocity {
                        dc_floor: if is_flute_jet { 0.69 } else { 0.76 },
                        cos_depth: if is_flute_jet { 0.31 } else { 0.24 },
                        release_clamp_below_h1_db: 24.0,
                    },
                    onset_transient_window_ms: 14.0,
                    max_allowed_valley_excess_db: 2.2,
                    max_release_hf_excess_share: 0.08,
                }
            }
            RosettaFamily::BrassInstruments => RosettaAcousticContract {
                excitation: ExcitationRegime::ContinuousAeroAcousticJetOrReed,
                sub_fundamental_or_body_q: 16.0,
                noise_law: NoiseCouplingLaw::CycleLockedAeroVelocity {
                    dc_floor: 0.74,
                    cos_depth: 0.26,
                    release_clamp_below_h1_db: 26.0,
                },
                onset_transient_window_ms: 12.0,
                max_allowed_valley_excess_db: 2.0,
                max_release_hf_excess_share: 0.07,
            },
            RosettaFamily::HumanVocalArchetypes => RosettaAcousticContract {
                excitation: ExcitationRegime::ContinuousAeroAcousticJetOrReed,
                sub_fundamental_or_body_q: if self.id.contains("sygyt") { 26.0 } else { 6.5 },
                noise_law: NoiseCouplingLaw::CycleLockedAeroVelocity {
                    dc_floor: 0.64,
                    cos_depth: 0.36,
                    release_clamp_below_h1_db: 24.0,
                },
                onset_transient_window_ms: 20.0,
                max_allowed_valley_excess_db: 2.2,
                max_release_hf_excess_share: 0.08,
            },
            RosettaFamily::ElectromechanicalAndPipeKeys => {
                if self.decay_fast_slow_db_per_s.0 > 0.0
                    || matches!(
                        self.dispersion,
                        PhysicalDispersionKind::CantileverTineOrReed
                            | PhysicalDispersionKind::StiffStringFletcher(_)
                            | PhysicalDispersionKind::ScaleMappedPiano(_)
                    )
                {
                    // Rhodes, Wurlitzer, Clavinet, Electric Grand, Harpsichord: impulsive free decay
                    RosettaAcousticContract {
                        excitation: ExcitationRegime::ImpulsiveFreeDecay,
                        sub_fundamental_or_body_q: 1.4,
                        noise_law: NoiseCouplingLaw::SilentSustainOnsetContactOnly,
                        onset_transient_window_ms: 2.2,
                        max_allowed_valley_excess_db: 1.2,
                        max_release_hf_excess_share: 0.04,
                    }
                } else if self.id.contains("hammond")
                    || self.id.contains("vox")
                    || self.id.contains("farfisa")
                {
                    RosettaAcousticContract {
                        excitation: ExcitationRegime::ContinuousSynchronousElectromagnetic,
                        sub_fundamental_or_body_q: 1.2,
                        noise_law: NoiseCouplingLaw::ZeroSustainTurbulence,
                        onset_transient_window_ms: 2.0,
                        max_allowed_valley_excess_db: 1.0,
                        max_release_hf_excess_share: 0.04,
                    }
                } else {
                    // Symphonic / Baroque / Gedackt Pipe Organs & Reed Harmoniums
                    RosettaAcousticContract {
                        excitation: ExcitationRegime::ContinuousAeroAcousticJetOrReed,
                        sub_fundamental_or_body_q: 24.0,
                        noise_law: NoiseCouplingLaw::CycleLockedAeroVelocity {
                            dc_floor: 0.72,
                            cos_depth: 0.28,
                            release_clamp_below_h1_db: 24.0,
                        },
                        onset_transient_window_ms: 16.0,
                        max_allowed_valley_excess_db: 2.2,
                        max_release_hf_excess_share: 0.08,
                    }
                }
            }
        }
    }

    /// Computes exact partial frequency ratios `f_k / f0` using the specimen's dispersion law
    /// so stiff piano/guitar wires (`B > 0`), Rhodes cantilever tines (`1 : 6.2669 : 17.5475`),
    /// undercut marimba bars (`1 : 4 : 10`), and carillon bells preserve authentic stretch.
    pub fn partial_frequency_ratios(&self, max_partials: usize) -> Vec<f64> {
        let cap = max_partials.clamp(1, 32);
        let clean_base: Vec<f64> = self
            .overtone_ratios
            .iter()
            .copied()
            .filter(|k| k.is_finite() && *k > 0.0 && *k <= 1.0e6)
            .take(cap)
            .collect();
        if clean_base.is_empty() {
            return vec![1.0];
        }
        match self.dispersion {
            PhysicalDispersionKind::ScaleMappedPiano(preset) => {
                let raw_b = PianoScaleParameters::for_model(preset).predicted_inharmonicity_b(60);
                let b = if raw_b.is_finite() {
                    raw_b.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                clean_base
                    .into_iter()
                    .map(|k| k * (1.0 + b * k * k).sqrt())
                    .collect()
            }
            PhysicalDispersionKind::StiffStringFletcher(b_mid) => {
                let b = if b_mid.is_finite() {
                    b_mid.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                clean_base
                    .into_iter()
                    .map(|k| k * (1.0 + b * k * k).sqrt())
                    .collect()
            }
            _ => clean_base,
        }
    }

    /// Computes the physically expected minimum upper-harmonic energy share (`> 2.5 * f0`) for
    /// headless auditing (`Law 34`). When `nominal_f0_hz` approaches or exceeds the specimen's
    /// `characteristic_cutoff_or_peak_hz` (such as a `2,150 Hz` `C7` note on a `2,050 Hz` cutoff
    /// Boehm concert flute), upper harmonics naturally roll off below `0.1%` without triggering
    /// a false "lifeless synthetic sine" rejection.
    pub fn expected_min_upper_harmonic_ratio(&self, nominal_f0_hz: f64, sample_rate: u32) -> f64 {
        if !nominal_f0_hz.is_finite() || nominal_f0_hz <= 0.0 {
            return 0.0;
        }
        let nyquist = 0.45 * f64::from(sample_rate.clamp(8_000, 384_000));
        if 2.2 * nominal_f0_hz >= nyquist {
            return 0.0;
        }
        let cutoff = if self.characteristic_cutoff_or_peak_hz.is_finite() {
            self.characteristic_cutoff_or_peak_hz.max(350.0)
        } else {
            2_000.0
        };
        if nominal_f0_hz >= 0.88 * cutoff {
            0.0001
        } else if nominal_f0_hz >= 0.55 * cutoff {
            0.015
        } else {
            0.11
        }
    }
}

impl InstrumentBookPrior {
    /// Projects this static `CATALOG_204` specimen into a lightweight `RosettaPriorView`.
    #[inline]
    pub const fn as_rosetta_view(&self) -> RosettaPriorView<'static> {
        RosettaPriorView {
            id: self.id,
            family: self.family,
            dispersion: self.dispersion,
            f0_range_hz: self.f0_range_hz,
            overtone_ratios: self.overtone_ratios,
            characteristic_cutoff_or_peak_hz: self.characteristic_cutoff_or_peak_hz,
            loaded_q_or_brassiness: self.loaded_q_or_brassiness,
            decay_fast_slow_db_per_s: self.decay_fast_slow_db_per_s,
        }
    }

    /// Derives the active 4-trait `.scvec v2` and `MirrorReceiptV2` physical synthesis contract.
    #[inline]
    pub fn acoustic_contract(&self) -> RosettaAcousticContract {
        self.as_rosetta_view().acoustic_contract()
    }

    /// Computes dispersed partial frequency ratios `f_k / f0` up to `max_partials`.
    #[inline]
    pub fn partial_frequency_ratios(&self, max_partials: usize) -> Vec<f64> {
        self.as_rosetta_view()
            .partial_frequency_ratios(max_partials)
    }

    /// Cutoff-aware expected minimum upper-harmonic energy share (`> 2.5 * f0`) for `Law 34`.
    #[inline]
    pub fn expected_min_upper_harmonic_ratio(&self, nominal_f0_hz: f64, sample_rate: u32) -> f64 {
        self.as_rosetta_view()
            .expected_min_upper_harmonic_ratio(nominal_f0_hz, sample_rate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book_priors::lookup_book_prior;

    #[test]
    fn all_204_rosetta_specimens_derive_valid_contracts_and_family_laws() {
        assert_eq!(ROSETTA_SPECIMEN_CATALOG.len(), 204);
        for specimen in ROSETTA_SPECIMEN_CATALOG.iter() {
            let c = specimen.acoustic_contract();
            assert!(
                c.sub_fundamental_or_body_q.is_finite()
                    && (0.5..=60.0).contains(&c.sub_fundamental_or_body_q),
                "invalid sub_fundamental_or_body_q for {}: {}",
                specimen.id,
                c.sub_fundamental_or_body_q
            );
            assert!(
                c.onset_transient_window_ms.is_finite()
                    && (1.0..=40.0).contains(&c.onset_transient_window_ms),
                "invalid onset_transient_window_ms for {}: {}",
                specimen.id,
                c.onset_transient_window_ms
            );
            assert!(
                c.max_allowed_valley_excess_db.is_finite()
                    && (0.5..=4.0).contains(&c.max_allowed_valley_excess_db),
                "invalid max_allowed_valley_excess_db for {}",
                specimen.id
            );
            assert!(
                c.max_release_hf_excess_share.is_finite()
                    && (0.01..=0.20).contains(&c.max_release_hf_excess_share),
                "invalid max_release_hf_excess_share for {}",
                specimen.id
            );
            let ratios = specimen.partial_frequency_ratios(8);
            assert!(!ratios.is_empty());
            assert!(ratios.iter().all(|r| r.is_finite() && *r > 0.0));
        }

        // Air-jet flutes & shakuhachi: Q = 26, CycleLockedAeroVelocity, Chebyshev integer harmonics,
        // and cutoff-aware upper-harmonic relaxation at C7 (2,150 Hz > 2,050 Hz tonehole cutoff).
        for flute_id in [
            "boehm_1847_unsw_pearl_concert_flute",
            "japanese_jiari_bamboo_shakuhachi",
        ] {
            let prior = lookup_book_prior(flute_id).expect("flute specimen exists");
            let c = prior.acoustic_contract();
            assert_eq!(
                c.excitation,
                ExcitationRegime::ContinuousAeroAcousticJetOrReed
            );
            assert!((c.sub_fundamental_or_body_q - 26.0).abs() < 1.0e-12);
            assert!(matches!(
                c.noise_law,
                NoiseCouplingLaw::CycleLockedAeroVelocity { .. }
            ));
            assert!(prior
                .dispersion
                .supports_integer_chebyshev_recurrence(prior.overtone_ratios));
        }
        let boehm = lookup_book_prior("boehm_1847_unsw_pearl_concert_flute").expect("boehm");
        assert!(boehm.expected_min_upper_harmonic_ratio(2150.0, 44_100) <= 0.001);

        // Impulsive dispersive/inharmonic specimens: Steinway B & D, Fender/Gibson electric guitars,
        // Rhodes cantilever tines, marimba undercut arch bars, timpani kettles, Hemony carillon bells.
        for dispersive_id in [
            "steinway_model_b_211_uiowa",
            "steinway_model_d_274",
            "fender_strat_vintage_neck_alnico5",
            "gibson_les_paul_1959_paf_bridge",
            "fender_rhodes_mark_i_stage_73",
            "concert_5octave_rosewood_marimba",
            "dresden_copper_air_loaded_pedal_timpani",
            "hemony_1650_25sector_carillon_bell",
        ] {
            let prior = lookup_book_prior(dispersive_id).expect("dispersive specimen exists");
            let c = prior.acoustic_contract();
            assert_eq!(
                c.excitation,
                ExcitationRegime::ImpulsiveFreeDecay,
                "{dispersive_id} expected ImpulsiveFreeDecay"
            );
            assert_eq!(
                c.noise_law,
                NoiseCouplingLaw::SilentSustainOnsetContactOnly,
                "{dispersive_id} expected SilentSustainOnsetContactOnly"
            );
            assert!(
                !prior
                    .dispersion
                    .supports_integer_chebyshev_recurrence(prior.overtone_ratios),
                "{dispersive_id} must NOT collapse onto integer Chebyshev harmonics"
            );
        }

        // Hammond B3 synchronous tonewheel: electromagnetic continuous + zero sustain turbulence.
        let hammond = lookup_book_prior("hammond_b3_tonewheel_full").expect("hammond");
        let hc = hammond.acoustic_contract();
        assert_eq!(
            hc.excitation,
            ExcitationRegime::ContinuousSynchronousElectromagnetic
        );
        assert_eq!(hc.noise_law, NoiseCouplingLaw::ZeroSustainTurbulence);

        // Bowed strings (violin & cello): continuous stick-slip + Helmholtz corner impulse law.
        for bowed_id in [
            "guarneri_1735_plowden_violin",
            "montagnana_cremonese_concert_cello",
        ] {
            let bowed = lookup_book_prior(bowed_id).expect("bowed specimen");
            assert_eq!(bowed.family, RosettaFamily::BowedStrings);
            let bc = bowed.acoustic_contract();
            assert_eq!(bc.excitation, ExcitationRegime::ContinuousStickSlipBowed);
            assert!(matches!(
                bc.noise_law,
                NoiseCouplingLaw::HelmholtzCornerStickSlip { .. }
            ));
        }
    }

    #[test]
    fn rosetta_branches_chebyshev_for_flute_and_fletcher_rotors_for_steinway() {
        let flute = lookup_book_prior("boehm_1847_unsw_pearl_concert_flute").expect("flute");
        let piano = lookup_book_prior("steinway_model_b_211_uiowa").expect("steinway");

        assert!(flute
            .dispersion
            .supports_integer_chebyshev_recurrence(flute.overtone_ratios));
        assert!(!piano
            .dispersion
            .supports_integer_chebyshev_recurrence(piano.overtone_ratios));

        let piano_ratios = piano.partial_frequency_ratios(8);
        assert!(
            piano_ratios[7] > 8.05,
            "expected Fletcher stiffness stretch on H8, got {}",
            piano_ratios[7]
        );
    }

    #[test]
    fn rosetta_v2_contract_handles_nan_loaded_q_empty_ratios_and_extreme_f0() {
        assert!(!PhysicalDispersionKind::ConicalOrOpenHarmonic
            .supports_integer_chebyshev_recurrence(&[]));
        assert!(!PhysicalDispersionKind::StiffStringFletcher(f64::NAN)
            .supports_integer_chebyshev_recurrence(&[1.0, 2.0]));
        assert!(!PhysicalDispersionKind::ConicalOrOpenHarmonic
            .supports_integer_chebyshev_recurrence(&[1.0, f64::NAN]));

        let poisoned_view = RosettaPriorView {
            id: "adversarial_electric_specimen",
            family: RosettaFamily::ElectricGuitarsAndBasses,
            dispersion: PhysicalDispersionKind::StiffStringFletcher(f64::INFINITY),
            f0_range_hz: (f64::NAN, f64::INFINITY),
            overtone_ratios: &[f64::NAN, -2.0, 1.0e200],
            characteristic_cutoff_or_peak_hz: f64::NAN,
            loaded_q_or_brassiness: f64::NAN,
            decay_fast_slow_db_per_s: (f64::NAN, f64::NAN),
        };
        let contract = poisoned_view.acoustic_contract();
        assert!(
            contract.sub_fundamental_or_body_q.is_finite()
                && (0.7..=3.5).contains(&contract.sub_fundamental_or_body_q)
        );
        let ratios = poisoned_view.partial_frequency_ratios(0);
        assert_eq!(ratios, vec![1.0]);

        for &sr in &[0_u32, 8_000, 384_000, u32::MAX] {
            assert_eq!(
                poisoned_view.expected_min_upper_harmonic_ratio(f64::NAN, sr),
                0.0
            );
            assert_eq!(
                poisoned_view.expected_min_upper_harmonic_ratio(-100.0, sr),
                0.0
            );
            assert!(poisoned_view
                .expected_min_upper_harmonic_ratio(440.0, sr)
                .is_finite());
        }
    }
}
