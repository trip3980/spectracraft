// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Rosetta Stone v2 Multi-Family Physical Excitation, Resonance-Q, Noise-Coupling,
//! Onset Micro-Transient, and Dispersion-Branched Synthesis Contract (`Laws 33 & 34`).
//!
//! Upgrades all 204 selectable instruments in `CATALOG_204` (`rosetta_book_priors.rs`) from a
//! passive frequency-and-EQ table into an active physical traffic controller for `.scvec v2`
//! ingestion, dispersion-branched harmonic synthesis, and headless `MirrorReceiptV2` auditing.

/// Nine major musical families organizing the 204 selectable acoustic and studio benchmarks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RosettaFamily {
    GrandAndUprightPianos,
    ElectromechanicalAndPipeKeys,
    BowedStrings,
    AcousticAndWorldPluckedStrings,
    ElectricGuitarsAndBasses,
    WoodwindsAndFreeReeds,
    BrassInstruments,
    TunedAndAcousticPercussion,
    HumanVocalArchetypes,
}

/// Governing physical partial-dispersion law determining exact overtone locations `f_k`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PhysicalDispersionKind {
    /// Fletcher stiff-string dispersion `f_k = k * f0 * sqrt(1 + B * k^2)` with midrange `B`.
    StiffStringFletcher(f64),
    /// Clamped-free Euler-Bernoulli tine, reed, or lamella (`1 : 6.2669 : 17.5475`).
    CantileverTineOrReed,
    /// Arch-undercut or uniform free flexural bar (`1:4:10`, `1:3:6`, or `1:2.7565:5.4039`).
    UndercutArchBar,
    /// Free-free hollow orchestral chime tube (`81:121:169` modes 4-5-6 virtual strike pitch).
    FreeTubeVirtualPitch,
    /// Enclosed-kettle air-loaded membrane (`1 : 1.50 : 2.00 : 2.50` shifted Bessel modes).
    AirLoadedKettleMembrane,
    /// C. V. Raman concentric iron-paste syahi harmonic drumhead (`1 : 2 : 3 : 4 : 5`).
    SyahiHarmonicMembrane,
    /// Hammered concave steelpan / handpan oval shell facet (`1 : 2 : 3`).
    HammeredShellFacet,
    /// Cast-bronze carillon bell, tower bell, gong, or nonlinear cymbal shell (`0.5:1:1.2:1.5:2`).
    CarillonBellShell,
    /// Quarter-wave cylindrical closed reed or stopped pipe emphasizing odd modes (`1:3:5:7`).
    CylindricalClosedOdd,
    /// Conical bore, open flue pipe, bowed Helmholtz sawtooth, or synchronous tonewheel (`k * f0`).
    ConicalOrOpenHarmonic,
    /// Gunnar Fant LF glottal source coupled to nonlinear inertive vocal tract (`nominal_rd`).
    GlottalSourceFilterLf(f64),
}

impl PhysicalDispersionKind {
    /// Returns `true` when partials follow exact integer harmonic multiples (`k * f0`), allowing
    /// zero-trig three-term Chebyshev recurrence; returns `false` when string stiffness (`B > 0`)
    /// or non-integer modal ratios require dispersion-warped rotor phase accumulators (Law 33).
    #[inline]
    pub fn supports_integer_chebyshev_recurrence(self, overtone_ratios: &[f64]) -> bool {
        let integer_grid = overtone_ratios
            .iter()
            .all(|&r| r >= 1.0 && (r - r.round()).abs() <= 1.0e-6);
        if !integer_grid {
            return false;
        }
        match self {
            Self::ConicalOrOpenHarmonic
            | Self::CylindricalClosedOdd
            | Self::GlottalSourceFilterLf(_)
            | Self::SyahiHarmonicMembrane
            | Self::HammeredShellFacet => true,
            Self::StiffStringFletcher(b) => b <= 1.0e-9,
            Self::CantileverTineOrReed
            | Self::UndercutArchBar
            | Self::FreeTubeVirtualPitch
            | Self::AirLoadedKettleMembrane
            | Self::CarillonBellShell => false,
        }
    }
}

/// Physical energy-injection regime governing envelope monotonicity, centroid cooling, and tail checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
#[derive(Debug, Clone, Copy, PartialEq)]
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
#[derive(Debug, Clone, Copy, PartialEq)]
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
                    1.2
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
                    )
                {
                    // Rhodes, Wurlitzer, Clavinet, Harpsichord: impulsive free decay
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
        match self.dispersion {
            PhysicalDispersionKind::StiffStringFletcher(b_mid) => {
                let b = if b_mid.is_finite() {
                    b_mid.clamp(0.0, 0.25)
                } else {
                    0.0
                };
                self.overtone_ratios
                    .iter()
                    .take(cap)
                    .map(|&k| {
                        let safe_k = if k.is_finite() && k > 0.0 { k } else { 1.0 };
                        let ratio = safe_k * (1.0 + b * safe_k * safe_k).sqrt();
                        if ratio.is_finite() {
                            ratio
                        } else {
                            safe_k
                        }
                    })
                    .collect()
            }
            _ => self
                .overtone_ratios
                .iter()
                .take(cap)
                .map(|&k| if k.is_finite() && k > 0.0 { k } else { 1.0 })
                .collect(),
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
            350.0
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn electric_guitar_contract_guards_non_finite_loaded_q() {
        let prior = RosettaPriorView {
            id: "test-strat",
            family: RosettaFamily::ElectricGuitarsAndBasses,
            dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
            f0_range_hz: (82.41, 1318.51),
            overtone_ratios: &[1.0, 2.0, 3.0],
            characteristic_cutoff_or_peak_hz: 3_200.0,
            loaded_q_or_brassiness: f64::NAN,
            decay_fast_slow_db_per_s: (4.0, 1.2),
        };
        let contract = prior.acoustic_contract();
        assert!(contract.sub_fundamental_or_body_q.is_finite());
        assert!((0.7..=3.5).contains(&contract.sub_fundamental_or_body_q));
    }
}
