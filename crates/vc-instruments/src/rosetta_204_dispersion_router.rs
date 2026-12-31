// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Two-Stage Bank-Switched Physical-Dispersion Digesting & Outjesting Router (`Laws 33, 39 & 41`).
//!
//! Decouples human filesystem editing banks (`catalog_banks/*.rs` grouped by the 9 canonical
//! `InstrumentFamily` classifications) from physical audio routing:
//! 1. **Stage-1 Digesting (`PhysicalExcitationRegime`)**: Extracts a 100% neutral, pitch-invariant
//!    acoustic probe (`PitchInvariantDigestProbe`) using normalized autocorrelation `f0` discovery
//!    and exact pitch-locked quadrature harmonic/modal projections (zero `entries[0]` Steinway
//!    Model D probe-cloning bias and zero fixed-Hz pitch confusion). Routes incoming audio into
//!    the top physically compatible `PhysicalExcitationRegime` bucket(s) before Stage-2 specimen
//!    scoring, preventing mixed UI categories (such as `ElectromechanicalAndPipeKeys` combining
//!    sustained pipe organs with struck Rhodes cantilever tines and plucked harpsichords) from
//!    blurring physical invariants.
//! 2. **Banked Outjesting (`OutgestCartridgeBundle`)**: Resolves either a canonical slug or a
//!    `VCS1MSB1` `u16` banked wire identifier (`Bank 0` `0..204` or `Bank 1..=254` R&D expansion
//!    cartridges) directly to the single target prior, `RosettaAcousticContract`, and excitation
//!    regime without loading unrelated catalog clusters.

use std::cmp::Ordering;
use std::f64::consts::TAU;

use crate::book_priors::{
    InstrumentBookPrior, InstrumentFamily, PhysicalDispersionLaw, CATALOG_204,
};
use crate::rosetta_204_signature_bank::{
    Rosetta204AudioSignature, Rosetta204CatalogMatch, Rosetta204SignatureBank,
};

/// Six physically coherent excitation and dispersion regimes partitioning all Rosetta cartridges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PhysicalExcitationRegime {
    /// Sustained integer-harmonic bowed strings, open woodwinds, brass, and open flue/tonewheel organs.
    SustainedHarmonicAirOrBow,
    /// Quarter-wave cylindrical closed reed or stopped Gedackt organ pipe (`1 : 3 : 5 : 7` odd modes).
    SustainedClosedOddPipe,
    /// Gunnar Fant LF glottal source coupled into multi-formant human vocal tract registers.
    SustainedGlottalFormant,
    /// Hammer-struck scale-mapped piano strings exhibiting prompt-to-aftersound Weinreich double decay.
    DoubleDecayStruckScalePiano,
    /// Plucked or tangent-struck Fletcher stiff strings (classical/acoustic/electric guitars, harps, harpsichords).
    SingleDecayPluckedOrStruckStiffString,
    /// Non-integer modal vibrators: cantilever tines/reeds (`1:6.27`), arch bars (`1:4:10`, `1:2.76`), bells, membranes.
    InharmonicBarBellTineOrMembrane,
}

impl PhysicalExcitationRegime {
    pub const ALL: [Self; 6] = [
        Self::SustainedHarmonicAirOrBow,
        Self::SustainedClosedOddPipe,
        Self::SustainedGlottalFormant,
        Self::DoubleDecayStruckScalePiano,
        Self::SingleDecayPluckedOrStruckStiffString,
        Self::InharmonicBarBellTineOrMembrane,
    ];
}

/// Neutral, pitch-invariant physical excitation probe extracted from mono audio during digesting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchInvariantDigestProbe {
    pub valid_signal: bool,
    pub estimated_f0_hz: f64,
    pub periodicity_confidence: f64,
    pub even_to_odd_harmonic_db: f64,
    pub inharmonic_modal_jump_db: f64,
    pub harmonic_tilt_db_per_oct: f64,
    pub dominant_spectral_peak_hz: f64,
    pub early_to_late_decay_db: f64,
    pub is_sustained_envelope: bool,
    pub band_energy_share: [f64; 4],
}

/// Maps any `InstrumentBookPrior` deterministically onto one `PhysicalExcitationRegime`.
pub const fn classify_prior_excitation_regime(
    prior: &InstrumentBookPrior,
) -> PhysicalExcitationRegime {
    match prior.dispersion {
        PhysicalDispersionLaw::CylindricalClosedOdd => {
            PhysicalExcitationRegime::SustainedClosedOddPipe
        }
        PhysicalDispersionLaw::GlottalSourceFilterLf(_, _) => {
            PhysicalExcitationRegime::SustainedGlottalFormant
        }
        PhysicalDispersionLaw::ScaleMappedPiano(_) => {
            PhysicalExcitationRegime::DoubleDecayStruckScalePiano
        }
        PhysicalDispersionLaw::CantileverTineOrReed
        | PhysicalDispersionLaw::UndercutArchBar
        | PhysicalDispersionLaw::FreeTubeVirtualPitch
        | PhysicalDispersionLaw::AirLoadedKettleMembrane
        | PhysicalDispersionLaw::SyahiHarmonicMembrane
        | PhysicalDispersionLaw::HammeredShellFacet
        | PhysicalDispersionLaw::CarillonBellShell => {
            PhysicalExcitationRegime::InharmonicBarBellTineOrMembrane
        }
        PhysicalDispersionLaw::StiffStringFletcher(_) => {
            if prior.decay_fast_slow_db_per_s.0 == 0.0 {
                PhysicalExcitationRegime::SustainedHarmonicAirOrBow
            } else {
                PhysicalExcitationRegime::SingleDecayPluckedOrStruckStiffString
            }
        }
        PhysicalDispersionLaw::ConicalOrOpenHarmonic => {
            if prior.decay_fast_slow_db_per_s.0 > 0.0
                && matches!(prior.family, InstrumentFamily::TunedAndAcousticPercussion)
            {
                PhysicalExcitationRegime::InharmonicBarBellTineOrMembrane
            } else {
                PhysicalExcitationRegime::SustainedHarmonicAirOrBow
            }
        }
    }
}

#[inline]
fn safe_amp_db(amp: f64) -> f64 {
    if !amp.is_finite() || amp <= 1.0e-15 {
        -180.0
    } else {
        20.0 * amp.log10()
    }
}

/// Evaluates exact-frequency Hann-windowed quadrature energy at `target_hz` without FFT bin leakage.
fn quadrature_tone_energy(windowed: &[f64], fs: f64, target_hz: f64) -> f64 {
    if windowed.is_empty() || !target_hz.is_finite() || target_hz <= 12.0 || target_hz >= 0.47 * fs
    {
        return 0.0;
    }
    let omega = TAU * target_hz / fs;
    let cos_w = omega.cos();
    let sin_w = omega.sin();
    let mut c_n = 1.0_f64;
    let mut s_n = 0.0_f64;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for &x in windowed {
        re += x * c_n;
        im -= x * s_n;
        let next_c = c_n * cos_w - s_n * sin_w;
        let next_s = s_n * cos_w + c_n * sin_w;
        c_n = next_c;
        s_n = next_s;
    }
    let norm = (windowed.len() as f64).max(1.0);
    (re * re + im * im) / (norm * norm)
}

fn measure_probe_4band_shares(windowed: &[f64], fs: f64) -> [f64; 4] {
    if windowed.len() < 16 {
        return [0.25; 4];
    }
    let probe_freqs: [(usize, f64); 16] = [
        (0, 35.0),
        (0, 55.0),
        (0, 78.0),
        (1, 115.0),
        (1, 175.0),
        (1, 245.0),
        (1, 325.0),
        (2, 460.0),
        (2, 720.0),
        (2, 1100.0),
        (2, 1650.0),
        (2, 2250.0),
        (3, 3100.0),
        (3, 4400.0),
        (3, 6400.0),
        (3, 9200.0),
    ];
    let mut b_e = [1.0e-15_f64; 4];
    for &(band_idx, hz) in &probe_freqs {
        if hz < 0.47 * fs {
            b_e[band_idx] += quadrature_tone_energy(windowed, fs, hz);
        }
    }
    let tot = (b_e[0] + b_e[1] + b_e[2] + b_e[3]).max(1.0e-12);
    [b_e[0] / tot, b_e[1] / tot, b_e[2] / tot, b_e[3] / tot]
}

/// Extracts a neutral, pitch-invariant physical excitation probe from arbitrary mono audio.
pub fn extract_pitch_invariant_digest_probe(
    mono_pcm: &[f64],
    sample_rate: u32,
) -> PitchInvariantDigestProbe {
    let fs = f64::from(sample_rate.clamp(8_000, 384_000));
    if mono_pcm.len() < 64 {
        return PitchInvariantDigestProbe {
            valid_signal: false,
            estimated_f0_hz: 220.0,
            periodicity_confidence: 0.0,
            even_to_odd_harmonic_db: 0.0,
            inharmonic_modal_jump_db: -18.0,
            harmonic_tilt_db_per_oct: -6.0,
            dominant_spectral_peak_hz: 440.0,
            early_to_late_decay_db: 0.0,
            is_sustained_envelope: true,
            band_energy_share: [0.25; 4],
        };
    }

    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let cap_len = mono_pcm.len().min(262_144);
    let mut clean = Vec::with_capacity(cap_len);
    let mut peak = 0.0_f64;
    for &raw in &mono_pcm[..cap_len] {
        let v = if raw.is_finite() {
            raw.clamp(-1.0e6, 1.0e6)
        } else {
            0.0
        };
        peak = peak.max(v.abs());
        clean.push(v);
    }

    if peak <= 1.0e-12 {
        return PitchInvariantDigestProbe {
            valid_signal: false,
            estimated_f0_hz: 220.0,
            periodicity_confidence: 0.0,
            even_to_odd_harmonic_db: 0.0,
            inharmonic_modal_jump_db: -18.0,
            harmonic_tilt_db_per_oct: -6.0,
            dominant_spectral_peak_hz: 440.0,
            early_to_late_decay_db: 0.0,
            is_sustained_envelope: true,
            band_energy_share: [0.25; 4],
        };
    }

    let inv_peak = 1.0 / peak;
    for v in &mut clean {
        *v *= inv_peak;
    }

    let onset_idx = clean.iter().position(|&v| v.abs() >= 0.05).unwrap_or(0);
    let active_slice = if clean.len().saturating_sub(onset_idx) >= 48 {
        &clean[onset_idx..]
    } else {
        clean.as_slice()
    };

    // Envelope sustain vs. decay measurement across early and late thirds of active audio
    let third = (active_slice.len() / 3).max(16);
    let early_slice = &active_slice[..third];
    let late_slice = &active_slice[active_slice.len() - third..];
    let early_rms =
        (early_slice.iter().map(|x| x * x).sum::<f64>() / (early_slice.len() as f64)).sqrt();
    let late_rms =
        (late_slice.iter().map(|x| x * x).sum::<f64>() / (late_slice.len() as f64)).sqrt();
    let early_to_late_decay_db =
        (safe_amp_db(early_rms) - safe_amp_db(late_rms)).clamp(-12.0, 48.0);
    let is_sustained_envelope = early_to_late_decay_db <= 0.35;

    // Scale analysis window proportionally with sample rate and anchor at active onset
    let scale_mult = (safe_sr as usize).div_ceil(48_000).next_power_of_two();
    let win_n = (1024 * scale_mult).clamp(1024, 16_384).min(clean.len());
    let settle_skip = (128 * scale_mult).min(win_n / 4);
    let start_off = if onset_idx + settle_skip + win_n <= clean.len() {
        onset_idx + settle_skip
    } else {
        onset_idx.min(clean.len().saturating_sub(win_n))
    };
    let frame = &clean[start_off..start_off + win_n];

    let mut windowed = Vec::with_capacity(win_n);
    let denom = (win_n.saturating_sub(1)).max(1) as f64;
    for (i, &x) in frame.iter().enumerate() {
        let w = 0.5 * (1.0 - (TAU * (i as f64) / denom).cos());
        windowed.push(x * w);
    }

    // Normalized autocorrelation pitch discovery across [45 Hz, 1600 Hz]
    let min_lag = ((fs / 1600.0).floor() as usize).max(2);
    let check_n = (win_n / 3).max(16);
    let max_lag = ((fs / 45.0).ceil() as usize)
        .min(frame.len().saturating_sub(check_n))
        .max(min_lag + 1);
    let mut best_corr = -1.0_f64;
    let mut best_lag = min_lag;

    let mut corrs = vec![0.0_f64; max_lag + 1];
    for lag in min_lag..=max_lag {
        if lag + check_n > frame.len() {
            break;
        }
        let mut num = 0.0_f64;
        let mut e0 = 0.0_f64;
        let mut e1 = 0.0_f64;
        for i in 0..check_n {
            let a = frame[i];
            let b = frame[i + lag];
            num += a * b;
            e0 += a * a;
            e1 += b * b;
        }
        let norm = (e0 * e1).sqrt();
        let r = if norm > 1.0e-12 { num / norm } else { 0.0 };
        corrs[lag] = r;
        if r > best_corr {
            best_corr = r;
            best_lag = lag;
        }
    }
    // Prefer first earliest strong peak (>= 0.88 * best_corr) to prevent sub-octave halving!
    let mut chosen_lag = best_lag;
    if best_corr > 0.25 {
        let thresh = 0.88 * best_corr;
        for lag in (min_lag + 1)..max_lag {
            if corrs[lag] >= thresh && corrs[lag] >= corrs[lag - 1] && corrs[lag] >= corrs[lag + 1]
            {
                chosen_lag = lag;
                break;
            }
        }
    }
    let estimated_f0_hz = (fs / (chosen_lag as f64)).clamp(40.0, 1800.0);
    let periodicity_confidence = best_corr.clamp(0.0, 1.0);

    // Exact pitch-locked harmonic energies H1..H8
    let mut h_e = [1.0e-15_f64; 8];
    let mut dom_hz = estimated_f0_hz;
    let mut dom_e = -1.0_f64;
    for (h_idx, slot) in h_e.iter_mut().enumerate() {
        let hz = ((h_idx + 1) as f64) * estimated_f0_hz;
        let e = quadrature_tone_energy(&windowed, fs, hz);
        *slot = e.max(1.0e-15);
        if e > dom_e {
            dom_e = e;
            dom_hz = hz;
        }
    }

    // Compare upper even harmonics (H2+H4+H6) against upper odd harmonics (H3+H5+H7), excluding H1
    let upper_odd_sum = (h_e[2] + h_e[4] + h_e[6]).max(1.0e-15);
    let upper_even_sum = (h_e[1] + h_e[3] + h_e[5]).max(1.0e-15);
    let even_to_odd_harmonic_db =
        (10.0 * (upper_even_sum / upper_odd_sum).log10()).clamp(-36.0, 24.0);

    // Probe flexural non-integer modes well outside H1 Hann mainlobe (2.7565, 5.4039, 6.2669 * f0)
    // plus undercut arch-bar signature (strong 4*f0 with suppressed 2*f0 and 3*f0).
    let non_int_ratios = [2.7565, 5.4039, 6.2669];
    let mut max_non_int_e = 1.0e-15_f64;
    for &r in &non_int_ratios {
        let e = quadrature_tone_energy(&windowed, fs, r * estimated_f0_hz);
        if e > max_non_int_e {
            max_non_int_e = e;
        }
    }
    let h2_h3_mean = ((h_e[1] + h_e[2]) * 0.5).max(1.0e-15);
    let flex_non_int_db = 10.0 * (max_non_int_e / h2_h3_mean).log10();
    let arch_bar_h4_jump_db = 10.0 * (h_e[3] / (h_e[1] + h_e[2]).max(1.0e-15)).log10() - 6.0;
    let inharmonic_modal_jump_db = flex_non_int_db.max(arch_bar_h4_jump_db).clamp(-36.0, 24.0);

    // Harmonic spectral tilt (H1+H2 vs H4+H5+H6 across ~2 octaves)
    let low_h = (h_e[0] + h_e[1]) * 0.5;
    let high_h = (h_e[3] + h_e[4] + h_e[5]) / 3.0;
    let harmonic_tilt_db_per_oct =
        ((10.0 * (high_h / low_h.max(1.0e-15)).log10()) / 2.0).clamp(-24.0, 6.0);

    let band_energy_share = measure_probe_4band_shares(&windowed, fs);

    PitchInvariantDigestProbe {
        valid_signal: true,
        estimated_f0_hz,
        periodicity_confidence,
        even_to_odd_harmonic_db,
        inharmonic_modal_jump_db,
        harmonic_tilt_db_per_oct,
        dominant_spectral_peak_hz: dom_hz,
        early_to_late_decay_db,
        is_sustained_envelope,
        band_energy_share,
    }
}

/// Stage-1 Physical Regime Classifier ranking the 6 `PhysicalExcitationRegime` buckets from a
/// `PitchInvariantDigestProbe` before Stage-2 specimen matching runs.
pub fn rank_excitation_regimes_for_probe(
    probe: &PitchInvariantDigestProbe,
) -> [(PhysicalExcitationRegime, f64); 6] {
    let odd_pipe_score = if probe.even_to_odd_harmonic_db < -8.5 {
        95.0 + (-8.5 - probe.even_to_odd_harmonic_db).min(15.0)
    } else {
        35.0
    };

    let inharm_score = if !probe.is_sustained_envelope && probe.inharmonic_modal_jump_db > 3.0 {
        96.0 + (probe.inharmonic_modal_jump_db - 3.0).min(14.0)
    } else if !probe.is_sustained_envelope && probe.periodicity_confidence < 0.55 {
        82.0
    } else {
        38.0
    };

    let sus_air_bow_score = if probe.is_sustained_envelope && probe.even_to_odd_harmonic_db >= -8.5
    {
        88.0 + if probe.harmonic_tilt_db_per_oct > -6.2 {
            6.0
        } else {
            0.0
        }
    } else {
        48.0
    };

    let glottal_score = if probe.is_sustained_envelope
        && probe.even_to_odd_harmonic_db >= -8.5
        && probe.harmonic_tilt_db_per_oct <= -5.8
        && (280.0..=3400.0).contains(&probe.dominant_spectral_peak_hz)
    {
        87.0
    } else if probe.is_sustained_envelope {
        66.0
    } else {
        42.0
    };

    let piano_score = if !probe.is_sustained_envelope && probe.inharmonic_modal_jump_db <= 3.0 {
        86.0 + if probe.early_to_late_decay_db >= 1.5 {
            3.0
        } else {
            0.0
        }
    } else if !probe.is_sustained_envelope {
        68.0
    } else {
        44.0
    };

    let stiff_string_score =
        if !probe.is_sustained_envelope && probe.inharmonic_modal_jump_db <= 3.0 {
            87.0 + if probe.early_to_late_decay_db < 1.5 {
                3.0
            } else {
                0.0
            }
        } else {
            45.0
        };

    let mut ranked = [
        (
            PhysicalExcitationRegime::SustainedClosedOddPipe,
            odd_pipe_score,
        ),
        (
            PhysicalExcitationRegime::InharmonicBarBellTineOrMembrane,
            inharm_score,
        ),
        (
            PhysicalExcitationRegime::SustainedHarmonicAirOrBow,
            sus_air_bow_score,
        ),
        (
            PhysicalExcitationRegime::SustainedGlottalFormant,
            glottal_score,
        ),
        (
            PhysicalExcitationRegime::DoubleDecayStruckScalePiano,
            piano_score,
        ),
        (
            PhysicalExcitationRegime::SingleDecayPluckedOrStruckStiffString,
            stiff_string_score,
        ),
    ];
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));
    ranked
}

fn score_entry_against_neutral_probe(
    probe: &PitchInvariantDigestProbe,
    obs_4band: &[f64; 4],
    prior: &InstrumentBookPrior,
    entry: &Rosetta204AudioSignature,
    regime_rank_bonus: f64,
) -> f64 {
    let l1_band: f64 = obs_4band
        .iter()
        .zip(entry.band_energy_share.iter())
        .map(|(&a, &b)| {
            let safe_a = if a.is_finite() {
                a.clamp(0.0, 1.0)
            } else {
                0.25
            };
            let safe_b = if b.is_finite() {
                b.clamp(0.0, 1.0)
            } else {
                0.25
            };
            (safe_a - safe_b).abs()
        })
        .sum();
    let band_sim = (100.0 * (1.0 - 0.5 * l1_band)).clamp(0.0, 100.0);

    if !probe.valid_signal {
        return band_sim;
    }

    // Pitch-compass plausibility bonus (soft — never hard-clips extended techniques)
    let (raw_lo, raw_hi) = prior.f0_range_hz;
    let f_lo = if raw_lo.is_finite() && raw_lo > 0.0 {
        raw_lo
    } else {
        20.0
    };
    let f_hi = if raw_hi.is_finite() && raw_hi >= f_lo {
        raw_hi
    } else {
        20_000.0
    };
    let compass_sim =
        if probe.estimated_f0_hz >= f_lo * 0.85 && probe.estimated_f0_hz <= f_hi * 1.15 {
            100.0
        } else {
            68.0
        };

    // Odd-harmonic closed-pipe fidelity
    let entry_is_odd = matches!(
        prior.dispersion,
        PhysicalDispersionLaw::CylindricalClosedOdd
    );
    let probe_is_odd = probe.even_to_odd_harmonic_db < -8.5;
    let odd_sim = if entry_is_odd == probe_is_odd {
        100.0
    } else {
        35.0
    };

    // Harmonic tilt & formant alignment without cloning entries[0]
    let safe_probe_tilt = if probe.harmonic_tilt_db_per_oct.is_finite() {
        probe.harmonic_tilt_db_per_oct.clamp(-60.0, 24.0)
    } else {
        -6.0
    };
    let safe_entry_tilt = if entry.signature_v1.harmonic_tilt_db_per_oct.is_finite() {
        entry
            .signature_v1
            .harmonic_tilt_db_per_oct
            .clamp(-60.0, 24.0)
    } else {
        -6.0
    };
    let tilt_diff = (safe_probe_tilt - safe_entry_tilt).abs();
    let tilt_sim = (100.0 - 5.5 * tilt_diff).clamp(25.0, 100.0);

    let formant_sim = if let Some(&fm0) = prior.modal_or_formant_hz.first() {
        if fm0.is_finite() && fm0 > 20.0 {
            let oct_dist = (probe.dominant_spectral_peak_hz / fm0)
                .max(1.0e-3)
                .log2()
                .abs();
            (100.0 - 16.0 * oct_dist).clamp(35.0, 100.0)
        } else {
            75.0
        }
    } else {
        75.0
    };

    let raw = 0.28 * band_sim
        + 0.20 * odd_sim
        + 0.18 * tilt_sim
        + 0.16 * formant_sim
        + 0.10 * compass_sim
        + 0.08 * regime_rank_bonus;
    raw.clamp(0.0, 100.0)
}

/// Two-stage physical-dispersion-routed Top-3 Rosetta matcher (`0` `entries[0]` Steinway bias).
/// Returns `(top3_matches, candidates_scanned)`.
pub fn match_top3_rosetta_204_by_dispersion_regime(
    mono_pcm: &[f64],
    sample_rate: u32,
    obs_4band: &[f64; 4],
    bank: &Rosetta204SignatureBank,
) -> (Vec<Rosetta204CatalogMatch>, usize) {
    if bank.entries.is_empty() {
        return (Vec::new(), 0);
    }

    let probe = extract_pitch_invariant_digest_probe(mono_pcm, sample_rate);
    let ranked_regimes = rank_excitation_regimes_for_probe(&probe);
    let top_regime = ranked_regimes[0].0;
    let second_regime = ranked_regimes[1].0;
    let decisive_lead = (ranked_regimes[0].1 - ranked_regimes[1].1) >= 14.0;

    let mut candidates_scanned = 0_usize;
    let mut scored: Vec<Rosetta204CatalogMatch> = Vec::with_capacity(96);

    for (idx, entry) in bank.entries.iter().enumerate() {
        let Some(prior) = CATALOG_204.get(idx) else {
            continue;
        };
        let regime = classify_prior_excitation_regime(prior);
        let regime_bonus = if !probe.valid_signal {
            70.0
        } else if regime == top_regime {
            100.0
        } else if !decisive_lead && regime == second_regime {
            86.0
        } else {
            continue;
        };

        candidates_scanned += 1;
        let similarity_pct =
            score_entry_against_neutral_probe(&probe, obs_4band, prior, entry, regime_bonus);
        scored.push(Rosetta204CatalogMatch {
            id: entry.id,
            display_name: entry.display_name,
            family: entry.family,
            similarity_pct,
            band_energy_share: entry.band_energy_share,
        });
    }

    // Fallback safety net if a custom/truncated bank had fewer than 3 entries in active regimes
    if scored.len() < 3 {
        for (idx, entry) in bank.entries.iter().enumerate() {
            if scored.iter().any(|m| m.id == entry.id) {
                continue;
            }
            let prior = CATALOG_204.get(idx).unwrap_or(&CATALOG_204[0]);
            candidates_scanned += 1;
            let similarity_pct =
                score_entry_against_neutral_probe(&probe, obs_4band, prior, entry, 50.0);
            scored.push(Rosetta204CatalogMatch {
                id: entry.id,
                display_name: entry.display_name,
                family: entry.family,
                similarity_pct,
                band_energy_share: entry.band_energy_share,
            });
        }
    }

    scored.sort_by(|a, b| {
        b.similarity_pct
            .partial_cmp(&a.similarity_pct)
            .unwrap_or(Ordering::Equal)
    });
    scored.truncate(3);
    (scored, candidates_scanned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book_priors::catalog_204::{
        decode_banked_wire_u16, encode_banked_wire_u16, family_bank_slice,
        lookup_banked_address_by_id, resolve_banked_prior, BankedPriorAddress,
        FAMILY_CARTRIDGE_SLICES,
    };
    use crate::book_priors::RosettaAcousticContract;
    use crate::rosetta_204_signature_bank::{
        match_top3_rosetta_204_signatures, materialize_rosetta_204_signature_bank,
        EXPECTED_ROSETTA_204_RSB2_CRC32,
    };

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct OutgestCartridgeBundle {
        address: BankedPriorAddress,
        prior: &'static InstrumentBookPrior,
        contract: RosettaAcousticContract,
        regime: PhysicalExcitationRegime,
    }

    fn resolve_outgest_cartridge_by_id(instrument_id: &str) -> Option<OutgestCartridgeBundle> {
        let address = lookup_banked_address_by_id(instrument_id)?;
        let prior = resolve_banked_prior(address)?;
        let contract = prior.acoustic_contract();
        let regime = classify_prior_excitation_regime(prior);
        Some(OutgestCartridgeBundle {
            address,
            prior,
            contract,
            regime,
        })
    }

    fn resolve_outgest_cartridge_by_wire_u16(wire_u16: u16) -> Option<OutgestCartridgeBundle> {
        let address = decode_banked_wire_u16(wire_u16)?;
        let prior = resolve_banked_prior(address)?;
        let contract = prior.acoustic_contract();
        let regime = classify_prior_excitation_regime(prior);
        Some(OutgestCartridgeBundle {
            address,
            prior,
            contract,
            regime,
        })
    }

    fn synth_test_specimen(prior: &InstrumentBookPrior, sr: u32, f0_override: f64) -> Vec<f64> {
        let fs = f64::from(sr);
        let n = 4096_usize;
        let f0 = f0_override.clamp(
            prior.f0_range_hz.0.max(45.0),
            prior.f0_range_hz.1.min(1400.0),
        );
        let is_odd = matches!(
            prior.dispersion,
            PhysicalDispersionLaw::CylindricalClosedOdd
        );
        let is_sustained = prior.decay_fast_slow_db_per_s.0 == 0.0;
        let att_tau = if is_sustained { 0.025 } else { 0.002_5 };
        let dec_rate = if is_sustained {
            0.10
        } else {
            (prior.decay_fast_slow_db_per_s.0 * 0.22).clamp(2.2, 16.0)
        };
        let tilt_db = match prior.family {
            InstrumentFamily::BrassInstruments => -4.2,
            InstrumentFamily::HumanVocalArchetypes => -7.4,
            InstrumentFamily::BowedStrings => -5.2,
            _ => -6.0,
        };
        let mut out = vec![0.0_f64; n];
        for (i, slot) in out.iter_mut().enumerate() {
            let t = (i as f64) / fs;
            let env = (1.0 - (-t / att_tau).exp()) * (-dec_rate * t).exp();
            let mut acc = 0.0_f64;
            for h_idx in 0..8_usize {
                let h = h_idx + 1;
                if is_odd && (h % 2 == 0) {
                    continue;
                }
                let ratio = prior
                    .overtone_ratios
                    .get(h_idx)
                    .copied()
                    .unwrap_or(h as f64);
                let hz = ratio * f0;
                if hz >= 0.45 * fs {
                    break;
                }
                let mut amp = 10.0_f64.powf((tilt_db * (h as f64).log2()) / 20.0);
                for &fm in prior.modal_or_formant_hz.iter().take(3) {
                    if fm > 20.0 {
                        let bw = (0.22 * fm).max(45.0);
                        let u = (hz - fm) / bw;
                        amp *= 1.0 + 1.35 / (1.0 + u * u);
                    }
                }
                acc += amp * (TAU * hz * t + 0.13 * (h as f64)).sin();
            }
            *slot = env * acc;
        }
        out
    }

    #[test]
    fn verify_sharded_rosetta_cartridges_banked_wire_ids_and_two_stage_dispersion_routing() {
        // 1. All 9 sharded cartridges sum to 204 and match canonical families 100%
        let mut count = 0_usize;
        for &(fam, slice) in &FAMILY_CARTRIDGE_SLICES {
            assert_eq!(slice.len(), family_bank_slice(fam).len());
            assert!(slice.iter().all(|p| p.family == fam));
            count += slice.len();
        }
        assert_eq!(count, 204);

        // 2. Wire u16 round-trip across all 204 Bank-0 priors + 0xFFFF unbound sentinel
        assert!(decode_banked_wire_u16(0xFFFF).is_none());
        for idx in 0..204_u16 {
            let addr = BankedPriorAddress {
                bank_id: 0,
                slot: idx,
            };
            assert_eq!(encode_banked_wire_u16(addr), idx);
            let bundle = resolve_outgest_cartridge_by_wire_u16(idx).expect("valid Bank-0 bundle");
            assert_eq!(bundle.prior.id, CATALOG_204[usize::from(idx)].id);
            assert_eq!(bundle.contract, bundle.prior.acoustic_contract());
            let by_slug = resolve_outgest_cartridge_by_id(bundle.prior.id).expect("by slug");
            assert_eq!(by_slug.address, addr);
        }

        // 3. Frozen RSB2 CRC-32 stays bit-identical (0x963BDB25)
        let bank = materialize_rosetta_204_signature_bank();
        assert_eq!(bank.crc32, EXPECTED_ROSETTA_204_RSB2_CRC32);

        // 4. Verify two-stage dispersion routing isolates distinct physical excitation laws
        // (including mixed ElectromechanicalAndPipeKeys: Rhodes tine vs Stopped Gedackt organ pipe!)
        let test_ids_and_pitches = [
            ("steinway_model_d_274", 220.0),
            ("fender_rhodes_mark_i_stage_73", 261.63),
            ("stopped_gedackt_8ft_flute_rank", 293.66),
            ("buffet_crampon_r13_bb_clarinet", 329.63),
            ("stradivari_1715_titian_violin", 440.0),
            ("torres_1888_se114_classical", 196.0),
            ("bach_stradivarius_180s37_bb_trumpet", 466.16),
            ("concert_5octave_rosewood_marimba", 261.63),
            ("caruso_heroic_spinto_tenor_voice", 246.94),
        ];

        let mut regime_hits = 0_usize;
        let mut total_scanned = 0_usize;
        for (id, f0_hz) in test_ids_and_pitches {
            let bundle = resolve_outgest_cartridge_by_id(id).expect("known Rosetta specimen");
            let pcm = synth_test_specimen(bundle.prior, 48_000, f0_hz);
            let probe = extract_pitch_invariant_digest_probe(&pcm, 48_000);
            let ranked = rank_excitation_regimes_for_probe(&probe);
            if ranked[0].0 == bundle.regime || ranked[1].0 == bundle.regime {
                regime_hits += 1;
            }
            let (_, scanned) = match_top3_rosetta_204_by_dispersion_regime(
                &pcm,
                48_000,
                &probe.band_energy_share,
                &bank,
            );
            total_scanned += scanned;
            let top3 = match_top3_rosetta_204_signatures(&pcm, 48_000, &bank);
            assert_eq!(top3.len(), 3);
        }
        assert!(
            regime_hits >= 8,
            "Two-stage dispersion router must capture >= 8/9 excitation regimes in Top-2, got {regime_hits}/9"
        );
        let avg_scanned = (total_scanned as f64) / (test_ids_and_pitches.len() as f64);
        assert!(
            avg_scanned < 135.0,
            "Two-stage dispersion router must prune unrelated regimes (< 135/204 priors), scanned {avg_scanned:.1}"
        );
    }

    #[test]
    fn dispersion_router_sanitizes_non_finite_obs_4band_without_nan_similarity() {
        let bank = materialize_rosetta_204_signature_bank();
        let pcm = synth_test_specimen(&CATALOG_204[0], 48_000, 220.0);
        let (top3, scanned) = match_top3_rosetta_204_by_dispersion_regime(
            &pcm,
            48_000,
            &[f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.25],
            &bank,
        );
        assert_eq!(top3.len(), 3);
        assert!(scanned >= 3);
        for m in &top3 {
            assert!(m.similarity_pct.is_finite());
            assert!((0.0..=100.0).contains(&m.similarity_pct));
        }
        assert!(top3[0].similarity_pct >= top3[1].similarity_pct);
        assert!(top3[1].similarity_pct >= top3[2].similarity_pct);

        let mut nan_tilt_bank = bank;
        for entry in &mut nan_tilt_bank.entries {
            entry.signature_v1.harmonic_tilt_db_per_oct = f64::NAN;
        }
        let top3_nan_tilt = match_top3_rosetta_204_signatures(&pcm, 48_000, &nan_tilt_bank);
        assert_eq!(top3_nan_tilt.len(), 3);
        assert!(top3_nan_tilt.iter().all(|m| m.similarity_pct.is_finite()));
    }

    #[test]
    fn digest_probe_handles_leading_silence_and_384khz_pitch_detection() {
        let violin = resolve_outgest_cartridge_by_id("stradivari_1715_titian_violin")
            .expect("violin prior")
            .prior;
        let mut padded_48k = vec![0.0_f64; 2_048];
        padded_48k.extend(synth_test_specimen(violin, 48_000, 440.0));
        let p_padded = extract_pitch_invariant_digest_probe(&padded_48k, 48_000);
        assert!(p_padded.valid_signal);
        assert!(
            p_padded.periodicity_confidence > 0.70,
            "periodicity confidence dropped on 2048-zero padded input: {}",
            p_padded.periodicity_confidence
        );
        assert!(
            (p_padded.estimated_f0_hz - 440.0).abs() < 35.0,
            "f0 drifted on padded input: {}",
            p_padded.estimated_f0_hz
        );

        let sr_384 = 384_000_u32;
        let fs = f64::from(sr_384);
        let tone_384: Vec<f64> = (0..16_384_usize)
            .map(|i| {
                let t = (i as f64) / fs;
                0.65 * (TAU * 440.0 * t).sin() + 0.30 * (TAU * 880.0 * t).sin()
            })
            .collect();
        let p_384 = extract_pitch_invariant_digest_probe(&tone_384, sr_384);
        assert!(p_384.valid_signal);
        assert!(
            (p_384.estimated_f0_hz - 440.0).abs() < 25.0,
            "384 kHz 440 Hz probe misdetected f0 as {}",
            p_384.estimated_f0_hz
        );
    }
}
