//! Study 9 Laws 20–22: Real Acoustic Sample-Library Validation —
//! Solving the Electric Keyboard vs. Living Wood Engine Gap.
//!
//! Isolated Track B module (zero Track A `spectracraft-mono` coupling).
//! Zero `.unwrap()` / `.expect()`, zero `unsafe`, zero panics in production paths.
//! Maps verbatim to
//! `docs/bible/07_SPECTRACRAFT_STUDY9_REAL_SAMPLE_LIBRARY_WOOD_VS_KEYBOARD.md`.

use std::f64::consts::PI;

/// Law 20: Minimum phase-locking value (PLV) confidence required for full upper harmonic injection.
pub const LAW20_MIN_PLV_CONFIDENCE: f64 = 0.85;
/// Law 20: Upper harmonic threshold where PLV^3 gating activates.
pub const LAW20_UPPER_PARTIAL_THRESHOLD_M: usize = 7;
/// Law 20: Maximum allowable chorusing roughness excess (dB) for living wood restoration.
pub const LAW20_MAX_CHORUSING_EXCESS_DB: f64 = -2.0;
/// Law 20: Minimum phase-coherent correlation match (dB) against studio reference.
pub const LAW20_MIN_COHERENCE_MATCH_DB: f64 = 6.0;

/// Law 21: Lower clamp limit on micro-breathing amplitude modulation ratio (`0.45`, Eq. 624).
pub const LAW21_BREATHING_CLAMP_MIN: f64 = 0.45;
/// Law 21: Upper clamp limit on micro-breathing amplitude modulation ratio (`2.20`, Eq. 624).
pub const LAW21_BREATHING_CLAMP_MAX: f64 = 2.20;
/// Law 21: Delayed chamber body resonance bloom time constant (seconds).
pub const LAW21_CHAMBER_BLOOM_TAU_S: f64 = 0.022;

/// Law 22: Decay ratio threshold (dB) separating impulsive plucked strings
/// from sustained instruments.
pub const LAW22_PLUCK_DECAY_THRESHOLD_DB: f64 = 5.5;
/// Law 22: Envelope breathing threshold (dB) separating bowed wood plates from air columns.
pub const LAW22_BOW_BREATH_THRESHOLD_DB: f64 = 0.72;
/// Law 22: Multiplier for dynamic upper-harmonic de-fizz ceiling (1.15 * m_max * f0).
pub const LAW22_DEFIZZ_CUTOFF_MULTIPLIER: f64 = 1.15;
/// Law 22: Upper register fundamental threshold (Hz) where conservative blend applies.
pub const LAW22_HIGH_REGISTER_F0_HZ: f64 = 260.0;
/// Law 22: Conservative blend ceiling (35%) on uncalibrated high-register instruments.
pub const LAW22_CONSERVATIVE_BLEND_CEILING: f64 = 0.35;

/// Physical excitation family inferred via Law 22 zero-label mid-harmonic statistics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExcitationFamily {
    /// Impulsive wooden cavity (acoustic guitar): deep Helmholtz and soundboard chest resonance.
    PluckedWoodenCavity,
    /// Sustained wooden plate (cello, violin): strong bridge polarization envelope breathing.
    BowedWoodenPlate,
    /// Conical reed or brass horn air column (oboe, trumpet): steady air column, gentle
    /// fundamental.
    AirColumnReedBrass,
}

impl ExcitationFamily {
    /// Inferred chest body slope in dB per octave below surviving anchor frequencies.
    pub fn chest_slope_db_per_octave(&self) -> f64 {
        match self {
            ExcitationFamily::PluckedWoodenCavity => 13.5,
            ExcitationFamily::BowedWoodenPlate => 7.5,
            ExcitationFamily::AirColumnReedBrass => 2.2,
        }
    }

    /// Maximum permissible low-chest boost in dB when restoring missing body.
    pub fn max_chest_boost_db(&self) -> f64 {
        match self {
            ExcitationFamily::PluckedWoodenCavity => 25.0,
            ExcitationFamily::BowedWoodenPlate => 14.5,
            ExcitationFamily::AirColumnReedBrass => 4.5,
        }
    }
}

/// Pluck tension-sag physical parameter model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TensionSagModel {
    /// Initial attack pitch offset in cents relative to steady state.
    pub sag_cents: f64,
    /// Tension-sag exponential decay time constant in seconds.
    pub tau_sag_s: f64,
    /// Settled steady-state fundamental frequency in Hz.
    pub f0_steady_hz: f64,
}

impl TensionSagModel {
    /// Create a new validated tension sag model with finite bounds.
    pub fn new(sag_cents: f64, tau_sag_s: f64, f0_steady_hz: f64) -> Self {
        let sc = if sag_cents.is_finite() && sag_cents >= 0.0 {
            sag_cents.clamp(0.0, 1200.0)
        } else {
            0.0
        };
        let ts = if tau_sag_s.is_finite() && tau_sag_s > 0.005 {
            tau_sag_s
        } else {
            0.060
        };
        let f0 = if f0_steady_hz.is_finite() && f0_steady_hz > 20.0 {
            f0_steady_hz
        } else {
            110.0
        };
        Self {
            sag_cents: sc,
            tau_sag_s: ts,
            f0_steady_hz: f0,
        }
    }

    /// Evaluate instantaneous fundamental frequency at time `t_s`.
    pub fn instantaneous_f0(&self, t_s: f64) -> f64 {
        let f0 = if self.f0_steady_hz.is_finite() && self.f0_steady_hz > 0.0 {
            self.f0_steady_hz
        } else {
            110.0
        };
        if !t_s.is_finite() || t_s < 0.0 {
            return f0;
        }
        let sc = if self.sag_cents.is_finite() {
            self.sag_cents.clamp(0.0, 1200.0)
        } else {
            0.0
        };
        let tau = if self.tau_sag_s.is_finite() && self.tau_sag_s > 1.0e-6 {
            self.tau_sag_s
        } else {
            0.060
        };
        let ratio_sag = 2.0_f64.powf(sc / 1200.0);
        let decay = (-t_s / tau).exp();
        let sag_factor = 1.0 + (ratio_sag - 1.0) * decay;
        let out = f0 * sag_factor;
        if out.is_finite() {
            out
        } else {
            f0
        }
    }
}

/// Integrate instantaneous dispersive carrier phase sample-by-sample for harmonic `m`
/// (Sec. 13.1 Eq. 619: `Phi_m[n] = 2 * pi * sum_{r=0}^n m * psi_m * f0[r] / fs`).
pub fn accumulate_dispersive_carrier_phase(
    f0_track: &[f64],
    harmonic: usize,
    psi_m: f64,
    fs: f64,
) -> Vec<f64> {
    if f0_track.is_empty() || !fs.is_finite() || fs <= 0.0 || harmonic == 0 {
        return Vec::new();
    }
    let disp = if psi_m.is_finite() && psi_m > 0.0 {
        psi_m
    } else {
        1.0
    };
    let mut phases = Vec::with_capacity(f0_track.len());
    let mut current_phase = 0.0;
    let m_disp = (harmonic as f64) * disp;

    for &f0 in f0_track {
        let f = if f0.is_finite() && f0 > 0.0 { f0 } else { 0.0 };
        let cycles = (f / fs) * m_disp;
        if cycles.is_finite() {
            let step = 2.0 * PI * cycles.fract();
            current_phase = (current_phase + step + PI).rem_euclid(2.0 * PI) - PI;
        }
        phases.push(current_phase);
    }
    phases
}

/// Integrate instantaneous carrier phase sample-by-sample for harmonic `m` (`psi_m = 1.0`).
///
/// Accumulates `phi_m[n] = 2 * PI * sum_{k=0}^n (m * f0[k] / fs)`.
pub fn accumulate_carrier_phase(f0_track: &[f64], harmonic: usize, fs: f64) -> Vec<f64> {
    accumulate_dispersive_carrier_phase(f0_track, harmonic, 1.0, fs)
}

/// Law 20: Canonical PLV^3 chorus-suppression gate `G_PLV(m)` (Sec. 13.1 Eq. 624):
/// `1.0` for `1 <= m < 7`, `PLV_anchor^3` for `m >= 7`.
pub fn chorus_suppression_gate(harmonic: usize, plv_anchor: f64) -> f64 {
    if harmonic == 0 {
        return 0.0;
    }
    let p = if plv_anchor.is_finite() {
        plv_anchor.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if harmonic < LAW20_UPPER_PARTIAL_THRESHOLD_M {
        1.0
    } else {
        p.powi(3)
    }
}

/// Law 20: Upper harmonic confidence gate factor based on Phase-Locking Value (PLV).
///
/// - For m <= 3: 0.92 (primary warm anchors)
/// - For m == 4: 0.85
/// - For 5 <= m < 8: 0.35 * (PLV ^ 1.5)
/// - For m >= 8: 0.30 * (PLV ^ 3.0)
pub fn upper_harmonic_confidence_gate(harmonic: usize, plv: f64) -> f64 {
    let p = if plv.is_finite() {
        plv.clamp(0.0, 1.0)
    } else {
        0.0
    };
    match harmonic {
        0 => 0.0,
        1..=3 => 0.92,
        4 => 0.85,
        5..=7 => 0.35 * p.powf(1.5),
        _ => 0.30 * p.powf(3.0),
    }
}

/// Law 20: Compute Phase-Locking Value (PLV) across local frame unit phasor differences.
///
/// `phasor_diffs` represents `u_m[k] * conj(u_m[k-1])`.
pub fn phase_locking_value(phasor_re: &[f64], phasor_im: &[f64]) -> f64 {
    if phasor_re.is_empty() || phasor_re.len() != phasor_im.len() {
        return 0.0;
    }
    let mut sum_re = 0.0;
    let mut sum_im = 0.0;
    let mut valid_count = 0_usize;

    for (&re, &im) in phasor_re.iter().zip(phasor_im.iter()) {
        if re.is_finite() && im.is_finite() {
            let norm = re.hypot(im);
            if norm.is_finite() && norm > 1.0e-15 {
                sum_re += re / norm;
                sum_im += im / norm;
                valid_count += 1;
            }
        }
    }
    if valid_count == 0 {
        return 0.0;
    }
    let inv = 1.0 / (valid_count as f64);
    let mean_re = sum_re * inv;
    let mean_im = sum_im * inv;
    let mag = mean_re.hypot(mean_im);
    if mag.is_finite() {
        mag.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Law 21: Extract organic micro-breathing ratio from mid-harmonic anchor and exponential skeleton.
///
/// Clamps ratio strictly to `[0.45, 2.20]` to prevent noise burst inflation.
pub fn extract_organic_breathing_ratio(anchor_envelope: &[f64], exp_skeleton: &[f64]) -> Vec<f64> {
    if anchor_envelope.is_empty() || anchor_envelope.len() != exp_skeleton.len() {
        return Vec::new();
    }
    let mut ratios = Vec::with_capacity(anchor_envelope.len());
    for (&anc, &exp) in anchor_envelope.iter().zip(exp_skeleton.iter()) {
        let ratio = if exp > 1.0e-12 && anc.is_finite() && exp.is_finite() {
            (anc / exp).clamp(LAW21_BREATHING_CLAMP_MIN, LAW21_BREATHING_CLAMP_MAX)
        } else {
            1.0
        };
        ratios.push(ratio);
    }
    ratios
}

/// Law 21: Delayed chamber body resonance bloom multiplier for harmonic `m` at time `t_s`.
///
/// Fundamental and 2nd harmonic swell gradually over 22 ms to preserve initial pluck/reed impulse.
pub fn chamber_bloom_envelope(harmonic: usize, t_s: f64) -> f64 {
    if !t_s.is_finite() || t_s < 0.0 {
        return 1.0;
    }
    if harmonic <= 2 {
        let decay = (-t_s / LAW21_CHAMBER_BLOOM_TAU_S).exp();
        (1.0 - 0.55 * decay).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// Law 22: Zero-label excitation family classifier based on surviving mid-harmonic statistics.
///
/// - `energy_decay_ratio_db`: 20 * log10(early_rms / late_rms) across notes.
/// - `envelope_breathing_std_db`: standard deviation of mid-harmonic breathing in dB.
pub fn classify_excitation_family(
    energy_decay_ratio_db: f64,
    envelope_breathing_std_db: f64,
) -> ExcitationFamily {
    if energy_decay_ratio_db.is_finite() && energy_decay_ratio_db > LAW22_PLUCK_DECAY_THRESHOLD_DB {
        ExcitationFamily::PluckedWoodenCavity
    } else if envelope_breathing_std_db.is_finite()
        && envelope_breathing_std_db > LAW22_BOW_BREATH_THRESHOLD_DB
    {
        ExcitationFamily::BowedWoodenPlate
    } else {
        ExcitationFamily::AirColumnReedBrass
    }
}

/// Law 22: Dynamic upper-harmonic de-fizz cutoff frequency in Hz.
///
/// Sets the low-pass ceiling dynamically at `1.15 * m_max_plv * f0` instead of a static 6.5 kHz.
pub fn dynamic_defizz_cutoff_hz(max_phase_locked_harmonic: usize, f0_hz: f64) -> f64 {
    let m = max_phase_locked_harmonic.max(1) as f64;
    let f0 = if f0_hz.is_finite() && f0_hz > 10.0 {
        f0_hz
    } else {
        110.0
    };
    (LAW22_DEFIZZ_CUTOFF_MULTIPLIER * m * f0).clamp(200.0, 20000.0)
}

/// Law 22: Recommended non-destructive vector slider blend factor.
///
/// Enforces conservative blend (<= 35%) on high-register reed and violin instruments
/// when low-register chest anchors are absent from the entire track.
pub fn recommended_vector_blend(
    f0_hz: f64,
    family: ExcitationFamily,
    has_low_anchors: bool,
) -> f64 {
    if !has_low_anchors
        && f0_hz.is_finite()
        && f0_hz > LAW22_HIGH_REGISTER_F0_HZ
        && (family == ExcitationFamily::BowedWoodenPlate
            || family == ExcitationFamily::AirColumnReedBrass)
    {
        LAW22_CONSERVATIVE_BLEND_CEILING
    } else {
        0.85
    }
}

/// Canonical instrument families for pluggable Track B physical-prior calibration (`SC-VALIDATE-01`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InstrumentFamilyId {
    Strings,
    Winds,
    Brass,
    Keys,
    Vocals,
}

impl InstrumentFamilyId {
    /// Ordered table of all five supported physical-prior families.
    pub const ALL: [Self; 5] = [
        Self::Strings,
        Self::Winds,
        Self::Brass,
        Self::Keys,
        Self::Vocals,
    ];

    /// Stable machine-readable family identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Strings => "strings",
            Self::Winds => "winds",
            Self::Brass => "brass",
            Self::Keys => "keys",
            Self::Vocals => "vocals",
        }
    }
}

/// Family-specific modal dispersion law (`psi_m`) governing overtone frequency ratios.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DispersionLaw {
    /// Stiff-string Fletcher dispersion `psi_m = sqrt((1 + B m^2) / (1 + B))`.
    StiffString { b_stiff_nominal: f64 },
    /// Cylindrical/conical acoustic bore with radiation end-correction factor.
    AcousticBore { end_correction_factor: f64 },
    /// Glottal harmonic source coupled to dynamic vocal-tract formants (`psi_m = 1.0`).
    VocalTractFormantLocked,
}

impl DispersionLaw {
    /// Evaluate modal dispersion factor `psi_m` for 1-based harmonic `m`.
    pub fn psi_for_harmonic(self, m: usize) -> f64 {
        let mf = m.max(1) as f64;
        match self {
            Self::StiffString { b_stiff_nominal } => {
                let b = if b_stiff_nominal.is_finite() {
                    b_stiff_nominal.clamp(0.0, 1.0e6)
                } else {
                    0.0
                };
                1.0_f64.hypot(b.sqrt() * mf) / (1.0 + b).sqrt()
            }
            Self::AcousticBore {
                end_correction_factor,
            } => {
                let e = if end_correction_factor.is_finite() {
                    end_correction_factor.clamp(0.0, 0.01)
                } else {
                    0.0
                };
                1.0 - e * (mf - 1.0) / (1.0 + 0.25 * mf)
            }
            Self::VocalTractFormantLocked => 1.0,
        }
    }
}

/// Typed physical-prior calibration record per instrument family (Sec. 10.3, 13.1–13.3, Meyer 2009).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InstrumentPhysicalPrior {
    pub family: InstrumentFamilyId,
    pub excitation_default: ExcitationFamily,
    /// Nominal attack pitch sag (`cents`, positive for plucked/struck tension sag, smaller for air).
    pub sag_cents_nominal: f64,
    pub sag_cents_range: (f64, f64),
    pub tau_sag_s: f64,
    /// Bridge polarization eigenfrequency split (`Strings`/`Keys`) or column mode coupling (`cents`).
    pub polarization_or_column_split_cents: f64,
    /// Micro-breathing amplitude envelope ratio clamp `(min, max)`.
    pub breathing_clamp: (f64, f64),
    /// Three-term damping `(sigma_neg1 [Hz/s], sigma0 [1/s], sigma1 [1/s])` per Law 10 Eq. (494).
    pub damping_three_term: (f64, f64, f64),
    pub dispersion: DispersionLaw,
    /// Primary Meyer (2009) upper presence formant center frequency (`Hz`).
    pub meyer_presence_formant_hz: f64,
    /// Secondary upper brilliance / singer's-ring formant center frequency (`Hz`).
    pub secondary_ring_formant_hz: f64,
    /// True only when frozen as a protected Track A regression family under `SC-VALIDATE-01`.
    pub strings_first_baseline_frozen: bool,
}

/// Canonical 5-family Multi-Instrument Physical-Prior Registry (`Strings`, `Winds`, `Brass`, `Keys`, `Vocals`).
pub const MULTI_INSTRUMENT_PRIORS: [InstrumentPhysicalPrior; 5] = [
    InstrumentPhysicalPrior {
        family: InstrumentFamilyId::Strings,
        excitation_default: ExcitationFamily::PluckedWoodenCavity,
        sag_cents_nominal: 14.0,
        sag_cents_range: (4.0, 28.0),
        tau_sag_s: 0.060,
        polarization_or_column_split_cents: 1.9,
        breathing_clamp: (LAW21_BREATHING_CLAMP_MIN, LAW21_BREATHING_CLAMP_MAX),
        damping_three_term: (95.0, 1.35, 0.085),
        dispersion: DispersionLaw::StiffString {
            b_stiff_nominal: 1.2e-4,
        },
        meyer_presence_formant_hz: 958.0,
        secondary_ring_formant_hz: 2150.0,
        strings_first_baseline_frozen: true,
    },
    InstrumentPhysicalPrior {
        family: InstrumentFamilyId::Winds,
        excitation_default: ExcitationFamily::AirColumnReedBrass,
        sag_cents_nominal: 3.5,
        sag_cents_range: (0.0, 9.0),
        tau_sag_s: 0.035,
        polarization_or_column_split_cents: 0.45,
        breathing_clamp: (0.60, 1.65),
        damping_three_term: (45.0, 2.40, 0.110),
        dispersion: DispersionLaw::AcousticBore {
            end_correction_factor: 6.0e-4,
        },
        meyer_presence_formant_hz: 1800.0,
        secondary_ring_formant_hz: 3100.0,
        strings_first_baseline_frozen: false,
    },
    InstrumentPhysicalPrior {
        family: InstrumentFamilyId::Brass,
        excitation_default: ExcitationFamily::AirColumnReedBrass,
        sag_cents_nominal: 4.5,
        sag_cents_range: (0.0, 11.0),
        tau_sag_s: 0.030,
        polarization_or_column_split_cents: 0.55,
        breathing_clamp: (0.58, 1.75),
        damping_three_term: (52.0, 2.80, 0.095),
        dispersion: DispersionLaw::AcousticBore {
            end_correction_factor: 4.5e-4,
        },
        meyer_presence_formant_hz: 2160.0,
        secondary_ring_formant_hz: 3400.0,
        strings_first_baseline_frozen: false,
    },
    InstrumentPhysicalPrior {
        family: InstrumentFamilyId::Keys,
        excitation_default: ExcitationFamily::PluckedWoodenCavity,
        sag_cents_nominal: 7.5,
        sag_cents_range: (1.5, 16.0),
        tau_sag_s: 0.048,
        polarization_or_column_split_cents: 1.35,
        breathing_clamp: (0.50, 1.95),
        damping_three_term: (78.0, 0.92, 0.062),
        dispersion: DispersionLaw::StiffString {
            b_stiff_nominal: 3.4e-4,
        },
        meyer_presence_formant_hz: 1380.0,
        secondary_ring_formant_hz: 2750.0,
        strings_first_baseline_frozen: false,
    },
    InstrumentPhysicalPrior {
        family: InstrumentFamilyId::Vocals,
        excitation_default: ExcitationFamily::BowedWoodenPlate,
        sag_cents_nominal: 6.0,
        sag_cents_range: (0.0, 18.0),
        tau_sag_s: 0.055,
        polarization_or_column_split_cents: 0.80,
        breathing_clamp: (0.52, 2.05),
        damping_three_term: (38.0, 3.10, 0.130),
        dispersion: DispersionLaw::VocalTractFormantLocked,
        meyer_presence_formant_hz: 1300.0,
        secondary_ring_formant_hz: 2850.0,
        strings_first_baseline_frozen: false,
    },
];

/// Look up the canonical physical-prior record for `family`.
pub const fn prior_for_family(family: InstrumentFamilyId) -> &'static InstrumentPhysicalPrior {
    match family {
        InstrumentFamilyId::Strings => &MULTI_INSTRUMENT_PRIORS[0],
        InstrumentFamilyId::Winds => &MULTI_INSTRUMENT_PRIORS[1],
        InstrumentFamilyId::Brass => &MULTI_INSTRUMENT_PRIORS[2],
        InstrumentFamilyId::Keys => &MULTI_INSTRUMENT_PRIORS[3],
        InstrumentFamilyId::Vocals => &MULTI_INSTRUMENT_PRIORS[4],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tension_sag_model_dynamics() {
        let model = TensionSagModel::new(24.59, 0.060, 110.0);
        let f_atk = model.instantaneous_f0(0.001);
        let f_mid = model.instantaneous_f0(0.060);
        let f_sus = model.instantaneous_f0(0.500);

        assert!(
            f_atk > 111.0,
            "Attack pitch must reflect positive tension sag"
        );
        assert!(f_mid < f_atk, "Pitch must decay towards sustain");
        assert!(
            (f_sus - 110.0).abs() < 0.05,
            "Sustain pitch must settle to nominal f0"
        );
    }

    #[test]
    fn test_carrier_phase_accumulation_continuity() {
        let f0_track = vec![110.0; 256];
        let phases = accumulate_carrier_phase(&f0_track, 1, 44100.0);
        assert_eq!(phases.len(), 256);
        for &ph in &phases {
            assert!((-PI..=PI).contains(&ph), "Phase must remain wrapped");
        }
    }

    #[test]
    fn test_upper_harmonic_confidence_gating() {
        // High PLV (clean tracking)
        let g3_clean = upper_harmonic_confidence_gate(3, 0.98);
        let g8_clean = upper_harmonic_confidence_gate(8, 0.98);
        assert!((g3_clean - 0.92).abs() < 1e-6);
        assert!(
            g8_clean > 0.25,
            "Clean PLV must permit upper harmonic energy"
        );

        // Low PLV (wobble / noise)
        let g8_wobble = upper_harmonic_confidence_gate(8, 0.50);
        assert!(
            g8_wobble < 0.05,
            "Wobble PLV must strongly gate upper harmonics"
        );
    }

    #[test]
    fn test_organic_breathing_ratio_clamping() {
        let anchor = vec![0.10, 0.50, 20.0];
        let exp_skel = vec![1.0, 1.0, 1.0];
        let ratios = extract_organic_breathing_ratio(&anchor, &exp_skel);

        assert_eq!(ratios.len(), 3);
        assert!((ratios[0] - LAW21_BREATHING_CLAMP_MIN).abs() < 1e-6);
        assert!((ratios[1] - 0.50).abs() < 1e-6);
        assert!((ratios[2] - LAW21_BREATHING_CLAMP_MAX).abs() < 1e-6);
    }

    #[test]
    fn test_chamber_bloom_envelope_timing() {
        let b_5ms = chamber_bloom_envelope(1, 0.005);
        let b_22ms = chamber_bloom_envelope(1, 0.022);
        let b_100ms = chamber_bloom_envelope(1, 0.100);

        assert!(
            b_5ms < 0.65,
            "Chamber bloom must be recessed during initial attack"
        );
        assert!(b_22ms > 0.70 && b_22ms < 0.85);
        assert!(
            b_100ms > 0.98,
            "Chamber bloom must fully open during sustain"
        );

        // Upper harmonic unaffected
        assert_eq!(chamber_bloom_envelope(3, 0.005), 1.0);
    }

    #[test]
    fn test_zero_label_excitation_family_classification() {
        let guitar = classify_excitation_family(8.5, 1.2);
        assert_eq!(guitar, ExcitationFamily::PluckedWoodenCavity);
        assert_eq!(guitar.chest_slope_db_per_octave(), 13.5);

        let cello = classify_excitation_family(2.1, 1.5);
        assert_eq!(cello, ExcitationFamily::BowedWoodenPlate);
        assert_eq!(cello.chest_slope_db_per_octave(), 7.5);

        let trumpet = classify_excitation_family(1.2, 0.35);
        assert_eq!(trumpet, ExcitationFamily::AirColumnReedBrass);
        assert_eq!(trumpet.chest_slope_db_per_octave(), 2.2);
    }

    #[test]
    fn test_dynamic_defizz_cutoff_frequency() {
        // Guitar bass note f0 = 90 Hz, harmonics end at m = 8 (720 Hz)
        let cut_guitar = dynamic_defizz_cutoff_hz(8, 90.0);
        assert!((cut_guitar - 1.15 * 720.0).abs() < 0.1);
        assert!(
            cut_guitar < 1000.0,
            "Dynamic cutoff must cleanly reject 2.5-6.0 kHz fizz"
        );
    }

    #[test]
    fn test_conservative_slider_blend() {
        // High-register violin note without low anchors
        let blend_hi = recommended_vector_blend(320.0, ExcitationFamily::BowedWoodenPlate, false);
        assert_eq!(blend_hi, LAW22_CONSERVATIVE_BLEND_CEILING);

        // Low-register guitar note
        let blend_lo =
            recommended_vector_blend(110.0, ExcitationFamily::PluckedWoodenCavity, false);
        assert_eq!(blend_lo, 0.85);
    }

    #[test]
    fn test_multi_instrument_physical_prior_registry_and_dispersive_phase() {
        let expected_formants = [
            (InstrumentFamilyId::Strings, 958.0, true),
            (InstrumentFamilyId::Winds, 1800.0, false),
            (InstrumentFamilyId::Brass, 2160.0, false),
            (InstrumentFamilyId::Keys, 1380.0, false),
            (InstrumentFamilyId::Vocals, 1300.0, false),
        ];
        for (fam, formant_hz, frozen) in expected_formants {
            let p = prior_for_family(fam);
            assert_eq!(p.family, fam);
            assert!((p.meyer_presence_formant_hz - formant_hz).abs() < 1.0e-9);
            assert_eq!(p.strings_first_baseline_frozen, frozen);
            assert!(p.damping_three_term.0 > 0.0 && p.damping_three_term.1 > 0.0);
            assert!(p.dispersion.psi_for_harmonic(5) > 0.98);
        }
        assert!((chorus_suppression_gate(4, 0.5) - 1.0).abs() < 1.0e-12);
        assert!((chorus_suppression_gate(8, 0.5) - 0.125).abs() < 1.0e-12);
    }

    #[test]
    fn study9_phase_plv_and_dispersion_guard_non_finite_inputs() {
        assert!(accumulate_dispersive_carrier_phase(&[440.0; 8], 1, 1.0, f64::NAN).is_empty());
        let plv = phase_locking_value(&[1.0, f64::NAN, 1.0], &[0.0, 0.0, 0.0]);
        assert!((plv - 1.0).abs() < 1.0e-12);
        assert_eq!(phase_locking_value(&[f64::NAN], &[f64::NAN]), 0.0);
        let bore = DispersionLaw::AcousticBore {
            end_correction_factor: f64::NAN,
        };
        assert_eq!(bore.psi_for_harmonic(4), 1.0);
        let stiff = DispersionLaw::StiffString {
            b_stiff_nominal: f64::NAN,
        };
        assert_eq!(stiff.psi_for_harmonic(4), 1.0);
    }
}
