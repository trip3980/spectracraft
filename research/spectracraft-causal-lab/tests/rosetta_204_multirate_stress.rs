// SPDX-License-Identifier: LicenseRef-MITNC-1.0
#![forbid(unsafe_code)]

//! Lane-2 Consolidated Multi-Rate Stress Suite across all 9 `RosettaFamily` archetypes
//! and all 204 `CATALOG_204` specimens (`Laws 31–34`: `.scvec v2`, `MirrorReceiptV2`, `SCV2`).
//! Zero `.unwrap` / `.expect` calls anywhere in this file.

use std::f64::consts::TAU;

use spectracraft_causal_lab::rosetta_v2_contract::{
    ExcitationRegime, NoiseCouplingLaw, PhysicalDispersionKind, RosettaFamily, RosettaPriorView,
};
use spectracraft_causal_lab::scvec_v2_engine::{
    audit_outgest_with_rosetta_receipt, ingest_with_rosetta_prior, outgest_with_rosetta_prior,
    RosettaMirrorVerdict, ScvecDocumentV2, MASTER_TICKS_PER_SEC, MAX_SCVEC_DURATION_TICKS,
    SCVEC_MAGIC, SCVEC_SCHEMA_VERSION,
};

#[allow(dead_code)]
const STUDIO_RATES_FULL: [u32; 12] = [
    8_000, 11_025, 16_000, 22_050, 32_000, 44_100, 48_000, 88_200, 96_000, 176_400, 192_000,
    384_000,
];

#[allow(dead_code)]
const STRESS_OUTGEST_RATES: [u32; 7] = [8_000, 22_050, 44_100, 48_000, 96_000, 192_000, 384_000];

const HARMONIC_1_TO_8: &[f64] = &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
const CLARINET_ODD_MODES: &[f64] = &[1.0, 3.0, 5.0, 7.0, 9.0, 11.0];
const RHODES_CANTILEVER_MODES: &[f64] = &[1.0, 6.2669, 17.5475];
const MARIMBA_ARCH_MODES: &[f64] = &[1.0, 4.0, 10.0];
const XYLOPHONE_QUINT_MODES: &[f64] = &[1.0, 3.0, 6.0];
const FREE_BAR_GLOCK_MODES: &[f64] = &[1.0, 2.7565, 5.4039, 8.933];
const TUBULAR_CHIME_MODES: &[f64] = &[0.5, 1.0, 1.4938, 2.0864, 2.80];
const TIMPANI_AIR_LOADED_MODES: &[f64] = &[1.0, 1.50, 2.00, 2.50, 3.00];
const TABLA_SYAHI_MODES: &[f64] = &[1.0, 2.0, 3.0, 4.0, 5.0];
const STEELPAN_FACET_MODES: &[f64] = &[1.0, 2.0, 3.0, 4.0];
const HEMONY_CARILLON_MODES: &[f64] = &[0.5, 1.0, 1.2, 1.5, 2.0, 2.5];
const HAMMOND_DRAWBAR_MODES: &[f64] = &[0.5, 1.0, 1.4983, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0];

/// Deterministic xorshift64 PRNG emitting uniform values in `[-1.0, 1.0]`.
#[derive(Clone, Copy)]
struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn next_bipolar(&mut self) -> f64 {
        let u = (self.next_u64() >> 11) as f64 / ((1_u64 << 53) as f64);
        2.0 * u - 1.0
    }
}

/// Deterministic FNV-1a hash of specimen id for repeatable per-instrument excitation noise.
fn seed_from_id(id: &str, salt: u64) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ salt;
    for &b in id.as_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Picks a representative playable fundamental strictly below `0.36 * sample_rate` so multi-partial
/// physical waveforms avoid trivial aliasing while covering each specimen's real musical register.
fn pick_nominal_f0_hz(prior: &RosettaPriorView<'_>, sample_rate: u32) -> f64 {
    let lo = prior.f0_range_hz.0.max(20.0);
    let hi = prior.f0_range_hz.1.max(lo);
    let geo = (lo * hi).sqrt();
    let cap = 0.24 * f64::from(sample_rate);
    let chosen = geo.clamp(lo, hi).min(cap);
    if chosen.is_finite() && chosen > 20.0 {
        chosen
    } else {
        220.0_f64.min(0.25 * f64::from(sample_rate))
    }
}

/// Synthesizes a non-trivial physical test waveform per `RosettaPriorView` (`0.42s..=0.55s`).
fn synthesize_physical_probe(
    prior: &RosettaPriorView<'_>,
    sample_rate: u32,
    duration_sec: f64,
    salt: u64,
) -> (Vec<f64>, f64) {
    let fs = f64::from(sample_rate);
    let n = ((duration_sec.clamp(0.18, 0.75) * fs).round() as usize).max(64);
    let f0 = pick_nominal_f0_hz(prior, sample_rate);
    let contract = prior.acoustic_contract();
    let ratios = prior.partial_frequency_ratios(9);
    let nyquist_guard = 0.43 * fs;
    let mut rng = XorShift64::new(seed_from_id(prior.id, salt));
    let mut out = vec![0.0_f64; n];
    let onset_sec = (contract.onset_transient_window_ms * 0.001).clamp(0.0015, 0.025);
    let quiet_tail_sec = 0.06;
    let active_sec = (duration_sec - quiet_tail_sec).max(0.12);
    let (df_db_s, ds_db_s) = (
        prior.decay_fast_slow_db_per_s.0.max(0.0),
        prior.decay_fast_slow_db_per_s.1.max(0.5),
    );
    let release_amp_linear = 10.0_f64.powf(-32.0 / 20.0);

    let mut phase = 0.0_f64;
    let mut lp_noise = 0.0_f64;

    for (i, slot) in out.iter_mut().enumerate() {
        let t = (i as f64) / fs;
        let raw_n = rng.next_bipolar();
        lp_noise = 0.72 * lp_noise + 0.28 * raw_n;

        let f_inst = match contract.excitation {
            ExcitationRegime::ContinuousAeroAcousticJetOrReed
            | ExcitationRegime::ContinuousStickSlipBowed => {
                let vib_cents = 14.0 * (TAU * 5.6 * t).sin();
                f0 * (2.0_f64).powf(vib_cents / 1200.0)
            }
            ExcitationRegime::ImpulsiveFreeDecay
            | ExcitationRegime::ContinuousSynchronousElectromagnetic => f0,
        };
        phase += TAU * f_inst / fs;
        if phase > TAU * 1024.0 {
            phase -= TAU * 1024.0;
        }

        let mut s = 0.0_f64;
        for (idx, &ratio) in ratios.iter().enumerate() {
            let fk = f_inst * ratio;
            if fk >= nyquist_guard || fk <= 10.0 {
                continue;
            }
            let k = (idx + 1) as f64;
            let base_w = 1.0 / k.powf(0.95);
            let p_env = match contract.excitation {
                ExcitationRegime::ImpulsiveFreeDecay => {
                    if t >= active_sec {
                        let tr = t - active_sec;
                        let release = (-tr / 0.012).exp();
                        let decay_db = (df_db_s * 0.25 + ds_db_s * k * 0.65) * active_sec;
                        10.0_f64.powf(-decay_db.min(90.0) / 20.0) * release
                    } else {
                        let atk = (t / 0.002).min(1.0);
                        let fast = (-t * (df_db_s.max(4.0) * k * 0.04)).exp();
                        let slow =
                            10.0_f64.powf(-(ds_db_s * (0.4 + 0.35 * k) * t).min(80.0) / 20.0);
                        atk * (0.42 * fast + 0.58 * slow)
                    }
                }
                ExcitationRegime::ContinuousAeroAcousticJetOrReed
                | ExcitationRegime::ContinuousStickSlipBowed => {
                    let atk = (t / 0.028).min(1.0);
                    let rel = if t >= active_sec {
                        ((duration_sec - t).max(0.0) / quiet_tail_sec).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let breath = 1.0 + 0.08 * (TAU * 5.6 * t + 0.3 * k).sin();
                    atk * rel * breath
                }
                ExcitationRegime::ContinuousSynchronousElectromagnetic => {
                    let atk = (t / 0.003).min(1.0);
                    let rel = if t >= active_sec {
                        ((duration_sec - t).max(0.0) / 0.018).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    atk * rel
                }
            };
            s += base_w * p_env * (phase * ratio).sin();
        }

        // Physical excitation contact / cycle-locked turbulence coupling
        let noise_term = match contract.noise_law {
            NoiseCouplingLaw::SilentSustainOnsetContactOnly => {
                if t <= onset_sec {
                    let env = (1.0 - t / onset_sec).max(0.0);
                    0.18 * env * lp_noise
                } else {
                    0.0
                }
            }
            NoiseCouplingLaw::CycleLockedAeroVelocity {
                dc_floor,
                cos_depth,
                ..
            } => {
                let g = (dc_floor + cos_depth * phase.cos()).max(0.0);
                let amp = if t >= active_sec {
                    release_amp_linear * 0.5
                } else {
                    0.018
                };
                amp * g * lp_noise
            }
            NoiseCouplingLaw::HelmholtzCornerStickSlip {
                pulse_sharpness, ..
            } => {
                let pulse = (0.5 * (1.0 + phase.cos())).max(0.0).powf(pulse_sharpness);
                let amp = if t >= active_sec {
                    release_amp_linear * 0.45
                } else {
                    0.020
                };
                amp * pulse * lp_noise
            }
            NoiseCouplingLaw::ZeroSustainTurbulence => {
                if t <= 0.003 {
                    0.06 * (1.0 - t / 0.003).max(0.0) * raw_n
                } else {
                    0.0
                }
            }
        };

        let sample = 0.42 * (s + noise_term);
        *slot = if sample.is_finite() { sample } else { 0.0 };
    }

    // Normalize peak to -4 dBFS to keep consistent headroom across families.
    let peak = out.iter().fold(0.0_f64, |acc, &x| acc.max(x.abs()));
    if peak > 1.0e-9 {
        let gain = 0.63 / peak;
        for x in &mut out {
            *x *= gain;
        }
    }
    (out, f0)
}

#[derive(Default, Debug)]
struct FamilyTelemetry {
    specimens: usize,
    roundtrips: usize,
    outgest_renders: usize,
    mirror_audits: usize,
    mirror_passed: usize,
    mirror_rejected: usize,
    max_abs_peak: f64,
    worst_valley_excess_db: f64,
    subnormals: usize,
}

#[allow(dead_code)]
fn run_family_multirate_stress(
    label: &str,
    priors: &[RosettaPriorView<'static>],
    ingest_sr: u32,
    duration_sec: f64,
) -> Result<FamilyTelemetry, String> {
    if priors.is_empty() {
        return Err(format!("{label}: empty prior slice"));
    }
    let mut tel = FamilyTelemetry {
        specimens: priors.len(),
        worst_valley_excess_db: f64::NEG_INFINITY,
        ..Default::default()
    };

    for (idx, prior) in priors.iter().enumerate() {
        let (probe, f0) = synthesize_physical_probe(prior, ingest_sr, duration_sec, idx as u64 + 1);
        let doc = ingest_with_rosetta_prior(&probe, ingest_sr, prior);
        let encoded = doc.encode_binary();
        if encoded.len() < 8 || encoded[0..4] != SCVEC_MAGIC {
            return Err(format!("{label}/{}: invalid SCV2 header", prior.id));
        }
        let ver = u16::from_le_bytes([encoded[4], encoded[5]]);
        if ver != SCVEC_SCHEMA_VERSION {
            return Err(format!(
                "{label}/{}: unexpected schema version {ver}",
                prior.id
            ));
        }
        let decoded = ScvecDocumentV2::decode_binary(&encoded)
            .map_err(|e| format!("{label}/{}: decode failed: {e}", prior.id))?;
        if doc != decoded {
            return Err(format!(
                "{label}/{}: binary roundtrip structural mismatch",
                prior.id
            ));
        }
        if decoded.receipt.duration_ticks > MAX_SCVEC_DURATION_TICKS {
            return Err(format!("{label}/{}: duration exceeded MAX cap", prior.id));
        }
        tel.roundtrips += 1;

        for &target_sr in &STRESS_OUTGEST_RATES {
            let rendered = outgest_with_rosetta_prior(&decoded, target_sr, prior);
            if rendered.is_empty() {
                return Err(format!(
                    "{label}/{}@{target_sr}: empty outgest buffer",
                    prior.id
                ));
            }
            let mut local_peak = 0.0_f64;
            let mut energy = 0.0_f64;
            for &x in &rendered {
                if !x.is_finite() {
                    return Err(format!(
                        "{label}/{}@{target_sr}: non-finite sample",
                        prior.id
                    ));
                }
                let ax = x.abs();
                if ax > 0.0 && ax < 1.0e-300 {
                    tel.subnormals += 1;
                }
                if ax > local_peak {
                    local_peak = ax;
                }
                energy += x * x;
            }
            if local_peak > tel.max_abs_peak {
                tel.max_abs_peak = local_peak;
            }
            if local_peak > 32.0 {
                return Err(format!(
                    "{label}/{}@{target_sr}: unbounded peak crest {local_peak}",
                    prior.id
                ));
            }
            if f0 < 0.42 * f64::from(target_sr) && energy <= 1.0e-12 {
                return Err(format!(
                    "{label}/{}@{target_sr}: silent output for playable f0={f0:.2} Hz",
                    prior.id
                ));
            }
            tel.outgest_renders += 1;

            if target_sr == 44_100 || target_sr == 96_000 {
                let verdict = audit_outgest_with_rosetta_receipt(
                    &rendered,
                    target_sr,
                    &decoded.receipt,
                    prior,
                    f0,
                );
                tel.mirror_audits += 1;
                match verdict {
                    RosettaMirrorVerdict::PassedCleanPerceptualParity {
                        max_valley_excess_db,
                        ..
                    } => {
                        tel.mirror_passed += 1;
                        if max_valley_excess_db > tel.worst_valley_excess_db {
                            tel.worst_valley_excess_db = max_valley_excess_db;
                        }
                    }
                    RosettaMirrorVerdict::RejectedOceanSurfValleyHissExcess {
                        max_excess_db,
                        ..
                    } => {
                        tel.mirror_rejected += 1;
                        println!("  [MIRROR_REJECT] {label}/{}@{target_sr}: valley_excess={max_excess_db:.3} dB", prior.id);
                        if max_excess_db > tel.worst_valley_excess_db {
                            tel.worst_valley_excess_db = max_excess_db;
                        }
                    }
                    other => {
                        tel.mirror_rejected += 1;
                        println!(
                            "  [MIRROR_REJECT] {label}/{}@{target_sr}: {other:?}",
                            prior.id
                        );
                    }
                }
            }
        }
    }

    if tel.subnormals != 0 {
        return Err(format!(
            "{label}: detected {} IEEE-754 subnormals",
            tel.subnormals
        ));
    }
    if tel.worst_valley_excess_db == f64::NEG_INFINITY {
        tel.worst_valley_excess_db = 0.0;
    }

    println!(
        "TELEMETRY [{label}]: specimens={} roundtrips={} renders={} audits={} passed={} rejected={} max_peak={:.4} worst_valley_db={:.3} subnormals={}",
        tel.specimens,
        tel.roundtrips,
        tel.outgest_renders,
        tel.mirror_audits,
        tel.mirror_passed,
        tel.mirror_rejected,
        tel.max_abs_peak,
        tel.worst_valley_excess_db,
        tel.subnormals
    );
    Ok(tel)
}

#[test]
fn unit01_tick_grid_and_scaffolding_smoke() -> Result<(), String> {
    assert_eq!(MASTER_TICKS_PER_SEC, 56_448_000);
    for &sr in &STUDIO_RATES_FULL {
        let rem = MASTER_TICKS_PER_SEC % u64::from(sr);
        assert_eq!(
            rem, 0,
            "MASTER_TICKS_PER_SEC must divide {sr} Hz exactly (rem={rem})"
        );
    }

    let smoke_prior = RosettaPriorView {
        id: "steinway_model_b_211_uiowa",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_35),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1100.0,
        loaded_q_or_brassiness: 0.68,
        decay_fast_slow_db_per_s: (28.1, 2.45),
    };
    let tel = run_family_multirate_stress("Unit01_Smoke", &[smoke_prior], 44_100, 0.42)?;
    assert_eq!(tel.roundtrips, 1);
    assert_eq!(tel.outgest_renders, STRESS_OUTGEST_RATES.len());
    assert_eq!(tel.subnormals, 0);
    Ok(())
}

// Unit 02 — Family 1: GrandAndUprightPianos (18 specimens, catalog_204.rs:50..67)
// Exact B(60) derived from PianoScaleParameters::for_model in crates/sc-instruments/src/book_priors/solvers.rs.
const FAMILY_1_PRIORS: &[RosettaPriorView<'static>] = &[
    RosettaPriorView {
        id: "steinway_model_d_274",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_268_50),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1050.0,
        loaded_q_or_brassiness: 0.70,
        decay_fast_slow_db_per_s: (26.5, 1.95),
    },
    RosettaPriorView {
        id: "steinway_model_b_211_uiowa",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_326_86),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1100.0,
        loaded_q_or_brassiness: 0.68,
        decay_fast_slow_db_per_s: (28.1, 2.45),
    },
    RosettaPriorView {
        id: "steinway_model_o_180",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_416_79),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1180.0,
        loaded_q_or_brassiness: 0.65,
        decay_fast_slow_db_per_s: (30.2, 3.1),
    },
    RosettaPriorView {
        id: "steinway_model_m_170",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_485_47),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1220.0,
        loaded_q_or_brassiness: 0.64,
        decay_fast_slow_db_per_s: (31.5, 3.4),
    },
    RosettaPriorView {
        id: "steinway_k52_vertegrand_upright",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_623_59),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1280.0,
        loaded_q_or_brassiness: 0.63,
        decay_fast_slow_db_per_s: (33.0, 3.85),
    },
    RosettaPriorView {
        id: "boesendorfer_290_imperial",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_236_61),
        f0_range_hz: (16.35, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 980.0,
        loaded_q_or_brassiness: 0.72,
        decay_fast_slow_db_per_s: (24.5, 1.75),
    },
    RosettaPriorView {
        id: "boesendorfer_225_semi_concert",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_297_50),
        f0_range_hz: (21.83, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1030.0,
        loaded_q_or_brassiness: 0.69,
        decay_fast_slow_db_per_s: (26.8, 2.15),
    },
    RosettaPriorView {
        id: "fazioli_f308_concert_grand",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_213_31),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1020.0,
        loaded_q_or_brassiness: 0.74,
        decay_fast_slow_db_per_s: (23.8, 1.7),
    },
    RosettaPriorView {
        id: "yamaha_cfx_concert_grand",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_276_01),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1160.0,
        loaded_q_or_brassiness: 0.71,
        decay_fast_slow_db_per_s: (27.0, 2.05),
    },
    RosettaPriorView {
        id: "yamaha_c7x_studio_grand",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_360_12),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1240.0,
        loaded_q_or_brassiness: 0.70,
        decay_fast_slow_db_per_s: (28.8, 2.35),
    },
    RosettaPriorView {
        id: "yamaha_u3_studio_upright",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_647_73),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1320.0,
        loaded_q_or_brassiness: 0.63,
        decay_fast_slow_db_per_s: (33.5, 3.9),
    },
    RosettaPriorView {
        id: "yamaha_b1_compact_upright",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_827_89),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1390.0,
        loaded_q_or_brassiness: 0.59,
        decay_fast_slow_db_per_s: (36.5, 4.6),
    },
    RosettaPriorView {
        id: "bluethner_model_1_aliquot",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_259_99),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1040.0,
        loaded_q_or_brassiness: 0.73,
        decay_fast_slow_db_per_s: (25.5, 1.85),
    },
    RosettaPriorView {
        id: "bechstein_d282_concert_grand",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_258_59),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1060.0,
        loaded_q_or_brassiness: 0.70,
        decay_fast_slow_db_per_s: (25.8, 1.9),
    },
    RosettaPriorView {
        id: "shigeru_kawai_sk_ex",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_266_11),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1080.0,
        loaded_q_or_brassiness: 0.71,
        decay_fast_slow_db_per_s: (25.4, 1.88),
    },
    RosettaPriorView {
        id: "pleyel_1843_chopin_grand",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_186_72),
        f0_range_hz: (32.3, 3100.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1380.0,
        loaded_q_or_brassiness: 0.54,
        decay_fast_slow_db_per_s: (38.0, 4.8),
    },
    RosettaPriorView {
        id: "broadwood_1817_fortepiano",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_174_83),
        f0_range_hz: (32.7, 2093.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1480.0,
        loaded_q_or_brassiness: 0.50,
        decay_fast_slow_db_per_s: (42.0, 5.6),
    },
    RosettaPriorView {
        id: "cinematic_felt_rail_spinet",
        family: RosettaFamily::GrandAndUprightPianos,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.001_029_34),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 920.0,
        loaded_q_or_brassiness: 0.42,
        decay_fast_slow_db_per_s: (35.0, 4.9),
    },
];

#[test]
fn unit02_family1_pianos_multirate_stress() -> Result<(), String> {
    assert_eq!(FAMILY_1_PRIORS.len(), 18);
    for prior in FAMILY_1_PRIORS {
        assert!(!prior
            .dispersion
            .supports_integer_chebyshev_recurrence(prior.overtone_ratios));
        let contract = prior.acoustic_contract();
        assert_eq!(contract.excitation, ExcitationRegime::ImpulsiveFreeDecay);
        assert_eq!(
            contract.noise_law,
            NoiseCouplingLaw::SilentSustainOnsetContactOnly
        );
        assert!(contract.max_allowed_valley_excess_db <= 1.2);
    }
    // Check Bosendorfer 290 Imperial low-register 16.35 Hz C0 edge explicitly
    let boes = &FAMILY_1_PRIORS[5];
    assert_eq!(boes.id, "boesendorfer_290_imperial");
    assert!((boes.f0_range_hz.0 - 16.35).abs() < 1.0e-6);
    let tel = run_family_multirate_stress("Unit02_Family1_Pianos", FAMILY_1_PRIORS, 44_100, 0.45)?;
    assert_eq!(tel.roundtrips, 18);
    assert_eq!(tel.outgest_renders, 18 * STRESS_OUTGEST_RATES.len());
    // Also exercise 96 kHz ingest + 16.35 Hz fundamental synthesis edge case
    let (low_c0, _) = synthesize_physical_probe(boes, 96_000, 0.45, 290);
    let doc_c0 = ingest_with_rosetta_prior(&low_c0, 96_000, boes);
    let enc_c0 = doc_c0.encode_binary();
    let dec_c0 = ScvecDocumentV2::decode_binary(&enc_c0)
        .map_err(|e| format!("boesendorfer C0 decode failed: {e}"))?;
    assert_eq!(doc_c0, dec_c0);
    Ok(())
}

// Unit 03 — Family 2: ElectromechanicalAndPipeKeys (20 specimens, catalog_204.rs:68..87)
const FAMILY_2_PRIORS: &[RosettaPriorView<'static>] = &[
    RosettaPriorView {
        id: "fender_rhodes_mark_i_stage_73",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::CantileverTineOrReed,
        f0_range_hz: (41.2, 2637.0),
        overtone_ratios: RHODES_CANTILEVER_MODES,
        characteristic_cutoff_or_peak_hz: 2400.0,
        loaded_q_or_brassiness: 0.58,
        decay_fast_slow_db_per_s: (18.0, 2.1),
    },
    RosettaPriorView {
        id: "fender_rhodes_suitcase_88",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::CantileverTineOrReed,
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: RHODES_CANTILEVER_MODES,
        characteristic_cutoff_or_peak_hz: 2250.0,
        loaded_q_or_brassiness: 0.60,
        decay_fast_slow_db_per_s: (17.5, 2.05),
    },
    RosettaPriorView {
        id: "rhodes_mark_v_1984",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::CantileverTineOrReed,
        f0_range_hz: (41.2, 2637.0),
        overtone_ratios: RHODES_CANTILEVER_MODES,
        characteristic_cutoff_or_peak_hz: 2750.0,
        loaded_q_or_brassiness: 0.64,
        decay_fast_slow_db_per_s: (18.5, 2.15),
    },
    RosettaPriorView {
        id: "wurlitzer_200a_reed_ep",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::CantileverTineOrReed,
        f0_range_hz: (55.0, 2093.0),
        overtone_ratios: RHODES_CANTILEVER_MODES,
        characteristic_cutoff_or_peak_hz: 2100.0,
        loaded_q_or_brassiness: 0.66,
        decay_fast_slow_db_per_s: (24.0, 3.8),
    },
    RosettaPriorView {
        id: "wurlitzer_140b_tube_reed",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::CantileverTineOrReed,
        f0_range_hz: (55.0, 2093.0),
        overtone_ratios: RHODES_CANTILEVER_MODES,
        characteristic_cutoff_or_peak_hz: 1950.0,
        loaded_q_or_brassiness: 0.62,
        decay_fast_slow_db_per_s: (25.0, 4.1),
    },
    RosettaPriorView {
        id: "hohner_clavinet_d6_ab",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_65),
        f0_range_hz: (43.65, 1760.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3100.0,
        loaded_q_or_brassiness: 1.45,
        decay_fast_slow_db_per_s: (29.0, 4.5),
    },
    RosettaPriorView {
        id: "hohner_pianet_t",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::CantileverTineOrReed,
        f0_range_hz: (65.4, 2093.0),
        overtone_ratios: RHODES_CANTILEVER_MODES,
        characteristic_cutoff_or_peak_hz: 1650.0,
        loaded_q_or_brassiness: 0.45,
        decay_fast_slow_db_per_s: (22.0, 3.6),
    },
    RosettaPriorView {
        id: "yamaha_cp80_electric_grand",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_789_03),
        f0_range_hz: (27.5, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1850.0,
        loaded_q_or_brassiness: 0.67,
        decay_fast_slow_db_per_s: (26.0, 3.2),
    },
    RosettaPriorView {
        id: "mustel_concert_celesta",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::UndercutArchBar,
        f0_range_hz: (261.63, 4186.0),
        overtone_ratios: FREE_BAR_GLOCK_MODES,
        characteristic_cutoff_or_peak_hz: 2600.0,
        loaded_q_or_brassiness: 0.42,
        decay_fast_slow_db_per_s: (19.0, 2.8),
    },
    RosettaPriorView {
        id: "taskin_1769_double_harpsichord",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_09),
        f0_range_hz: (50.2, 1860.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3600.0,
        loaded_q_or_brassiness: 0.34,
        decay_fast_slow_db_per_s: (24.0, 3.9),
    },
    RosettaPriorView {
        id: "ruckers_1638_flemish_harpsichord",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_11),
        f0_range_hz: (55.0, 1760.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3400.0,
        loaded_q_or_brassiness: 0.36,
        decay_fast_slow_db_per_s: (26.0, 4.3),
    },
    RosettaPriorView {
        id: "italian_cypress_virginal",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_10),
        f0_range_hz: (65.4, 1568.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2900.0,
        loaded_q_or_brassiness: 0.38,
        decay_fast_slow_db_per_s: (30.0, 5.1),
    },
    RosettaPriorView {
        id: "silbermann_1746_clavichord",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_14),
        f0_range_hz: (55.0, 1568.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1950.0,
        loaded_q_or_brassiness: 0.40,
        decay_fast_slow_db_per_s: (34.0, 5.8),
    },
    RosettaPriorView {
        id: "schnitger_1693_st_jacobi_organ",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (16.35, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 4200.0,
        loaded_q_or_brassiness: 1.681793,
        decay_fast_slow_db_per_s: (0.0, 14.0),
    },
    RosettaPriorView {
        id: "cavaille_coll_1862_st_sulpice_organ",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (16.35, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3800.0,
        loaded_q_or_brassiness: 1.681793,
        decay_fast_slow_db_per_s: (0.0, 11.0),
    },
    RosettaPriorView {
        id: "topfer_principal_8ft_diapason",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (65.41, 2093.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3500.0,
        loaded_q_or_brassiness: 1.681793,
        decay_fast_slow_db_per_s: (0.0, 16.0),
    },
    RosettaPriorView {
        id: "stopped_gedackt_8ft_flute_rank",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::CylindricalClosedOdd,
        f0_range_hz: (65.41, 2093.0),
        overtone_ratios: CLARINET_ODD_MODES,
        characteristic_cutoff_or_peak_hz: 1850.0,
        loaded_q_or_brassiness: 0.40,
        decay_fast_slow_db_per_s: (0.0, 18.0),
    },
    RosettaPriorView {
        id: "hammond_b3_tonewheel_full",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (32.7, 5919.9),
        overtone_ratios: HAMMOND_DRAWBAR_MODES,
        characteristic_cutoff_or_peak_hz: 5900.0,
        loaded_q_or_brassiness: 0.28,
        decay_fast_slow_db_per_s: (0.0, 45.0),
    },
    RosettaPriorView {
        id: "vox_continental_transistor_combo",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (65.41, 2093.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3200.0,
        loaded_q_or_brassiness: 0.45,
        decay_fast_slow_db_per_s: (0.0, 55.0),
    },
    RosettaPriorView {
        id: "concert_free_reed_accordion",
        family: RosettaFamily::ElectromechanicalAndPipeKeys,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (55.0, 2093.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2450.0,
        loaded_q_or_brassiness: 0.54,
        decay_fast_slow_db_per_s: (0.0, 22.0),
    },
];

#[test]
fn unit03_family2_keys_multirate_stress() -> Result<(), String> {
    assert_eq!(FAMILY_2_PRIORS.len(), 20);
    // Spot-check key excitation & noise-coupling contracts
    let rhodes = &FAMILY_2_PRIORS[0];
    assert_eq!(
        rhodes.acoustic_contract().excitation,
        ExcitationRegime::ImpulsiveFreeDecay
    );
    assert_eq!(
        rhodes.dispersion,
        PhysicalDispersionKind::CantileverTineOrReed
    );
    let celesta = &FAMILY_2_PRIORS[8];
    assert_eq!(celesta.dispersion, PhysicalDispersionKind::UndercutArchBar);
    let hammond = &FAMILY_2_PRIORS[17];
    assert_eq!(
        hammond.acoustic_contract().noise_law,
        NoiseCouplingLaw::ZeroSustainTurbulence
    );
    assert!(!hammond
        .dispersion
        .supports_integer_chebyshev_recurrence(hammond.overtone_ratios));
    let vox = &FAMILY_2_PRIORS[18];
    assert_eq!(
        vox.acoustic_contract().noise_law,
        NoiseCouplingLaw::ZeroSustainTurbulence
    );
    let gedackt = &FAMILY_2_PRIORS[16];
    assert_eq!(
        gedackt.dispersion,
        PhysicalDispersionKind::CylindricalClosedOdd
    );
    let tel = run_family_multirate_stress("Unit03_Family2_Keys", FAMILY_2_PRIORS, 44_100, 0.44)?;
    assert_eq!(tel.roundtrips, 20);
    assert_eq!(tel.outgest_renders, 20 * STRESS_OUTGEST_RATES.len());
    Ok(())
}

// Unit 04 — Family 3: BowedStrings (22 specimens, catalog_204.rs:88..109)
const FAMILY_3_PRIORS: &[RosettaPriorView<'static>] = &[
    RosettaPriorView {
        id: "stradivari_1715_titian_violin",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (196.0, 3520.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2450.0,
        loaded_q_or_brassiness: 0.68,
        decay_fast_slow_db_per_s: (0.0, 14.0),
    },
    RosettaPriorView {
        id: "stradivari_1734_willemotte_violin",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (196.0, 3520.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2380.0,
        loaded_q_or_brassiness: 0.58,
        decay_fast_slow_db_per_s: (0.0, 14.0),
    },
    RosettaPriorView {
        id: "stradivari_1715_il_cremonese_violin",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (196.0, 3520.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2410.0,
        loaded_q_or_brassiness: 0.65,
        decay_fast_slow_db_per_s: (0.0, 14.0),
    },
    RosettaPriorView {
        id: "stradivari_1716_messiah_violin",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (196.0, 3520.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2430.0,
        loaded_q_or_brassiness: 0.66,
        decay_fast_slow_db_per_s: (0.0, 14.0),
    },
    RosettaPriorView {
        id: "stradivari_1708_davidoff_tua_violin",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (196.0, 3520.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2400.0,
        loaded_q_or_brassiness: 0.61,
        decay_fast_slow_db_per_s: (0.0, 14.0),
    },
    RosettaPriorView {
        id: "guarneri_1735_plowden_violin",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (196.0, 3520.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2320.0,
        loaded_q_or_brassiness: 0.64,
        decay_fast_slow_db_per_s: (0.0, 13.5),
    },
    RosettaPriorView {
        id: "guarneri_1743_il_cannone_violin",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (196.0, 3520.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2520.0,
        loaded_q_or_brassiness: 0.72,
        decay_fast_slow_db_per_s: (0.0, 13.0),
    },
    RosettaPriorView {
        id: "amati_1666_grand_pattern_violin",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (196.0, 3322.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2240.0,
        loaded_q_or_brassiness: 0.52,
        decay_fast_slow_db_per_s: (0.0, 15.0),
    },
    RosettaPriorView {
        id: "baroque_gut_strung_violin",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (185.0, 2960.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2150.0,
        loaded_q_or_brassiness: 0.48,
        decay_fast_slow_db_per_s: (0.0, 16.5),
    },
    RosettaPriorView {
        id: "hardanger_sympathetic_fiddle",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (220.0, 3136.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2650.0,
        loaded_q_or_brassiness: 0.67,
        decay_fast_slow_db_per_s: (0.0, 9.5),
    },
    RosettaPriorView {
        id: "stradivari_1690_medici_tenor_viola",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (130.81, 2093.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1820.0,
        loaded_q_or_brassiness: 0.58,
        decay_fast_slow_db_per_s: (0.0, 14.0),
    },
    RosettaPriorView {
        id: "gasparo_da_salo_brescian_viola",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (130.81, 2093.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1680.0,
        loaded_q_or_brassiness: 0.60,
        decay_fast_slow_db_per_s: (0.0, 13.5),
    },
    RosettaPriorView {
        id: "montagnana_cremonese_concert_cello",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (65.41, 1318.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1450.0,
        loaded_q_or_brassiness: 0.63,
        decay_fast_slow_db_per_s: (0.0, 11.5),
    },
    RosettaPriorView {
        id: "stradivari_1711_duport_forma_b_cello",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (65.41, 1318.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1580.0,
        loaded_q_or_brassiness: 0.67,
        decay_fast_slow_db_per_s: (0.0, 11.5),
    },
    RosettaPriorView {
        id: "goffriller_venetian_dark_cello",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (65.41, 1318.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1360.0,
        loaded_q_or_brassiness: 0.59,
        decay_fast_slow_db_per_s: (0.0, 11.0),
    },
    RosettaPriorView {
        id: "baroque_five_string_piccolo_cello",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (65.41, 1568.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1650.0,
        loaded_q_or_brassiness: 0.57,
        decay_fast_slow_db_per_s: (0.0, 12.5),
    },
    RosettaPriorView {
        id: "orchestral_3_4_flatback_double_bass",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (41.2, 392.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 780.0,
        loaded_q_or_brassiness: 0.55,
        decay_fast_slow_db_per_s: (0.0, 10.5),
    },
    RosettaPriorView {
        id: "five_string_low_c_symphonic_bass",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (32.7, 392.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 720.0,
        loaded_q_or_brassiness: 0.57,
        decay_fast_slow_db_per_s: (0.0, 9.8),
    },
    RosettaPriorView {
        id: "jazz_pizzicato_gut_upright_bass",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_35),
        f0_range_hz: (41.2, 349.2),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 680.0,
        loaded_q_or_brassiness: 0.48,
        decay_fast_slow_db_per_s: (16.5, 3.8),
    },
    RosettaPriorView {
        id: "seven_string_bass_viola_da_gamba",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (55.0, 1046.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1280.0,
        loaded_q_or_brassiness: 0.51,
        decay_fast_slow_db_per_s: (0.0, 13.0),
    },
    RosettaPriorView {
        id: "chinese_python_skin_erhu",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (293.66, 2349.3),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1480.0,
        loaded_q_or_brassiness: 0.66,
        decay_fast_slow_db_per_s: (0.0, 15.0),
    },
    RosettaPriorView {
        id: "indian_35_sympathetic_sarangi",
        family: RosettaFamily::BowedStrings,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (130.81, 1568.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1620.0,
        loaded_q_or_brassiness: 0.69,
        decay_fast_slow_db_per_s: (0.0, 8.5),
    },
];

#[test]
fn unit04_family3_bowed_multirate_stress() -> Result<(), String> {
    assert_eq!(FAMILY_3_PRIORS.len(), 22);
    for prior in FAMILY_3_PRIORS {
        let c = prior.acoustic_contract();
        assert_eq!(c.excitation, ExcitationRegime::ContinuousStickSlipBowed);
        assert!((c.sub_fundamental_or_body_q - 22.0).abs() < 1.0e-9);
        assert!(matches!(
            c.noise_law,
            NoiseCouplingLaw::HelmholtzCornerStickSlip { .. }
        ));
    }
    let tel = run_family_multirate_stress("Unit04_Family3_Bowed", FAMILY_3_PRIORS, 44_100, 0.44)?;
    assert_eq!(tel.roundtrips, 22);
    assert_eq!(tel.outgest_renders, 22 * STRESS_OUTGEST_RATES.len());
    Ok(())
}

// Unit 05 — Family 4: AcousticAndWorldPluckedStrings (28 specimens, catalog_204.rs:110..137)
const FAMILY_4_PRIORS: &[RosettaPriorView<'static>] = &[
    RosettaPriorView {
        id: "torres_1888_se114_classical",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_08),
        f0_range_hz: (82.41, 1046.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1850.0,
        loaded_q_or_brassiness: 0.44,
        decay_fast_slow_db_per_s: (15.5, 3.4),
    },
    RosettaPriorView {
        id: "hauser_1937_segovia_classical",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_08),
        f0_range_hz: (82.41, 1046.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1920.0,
        loaded_q_or_brassiness: 0.46,
        decay_fast_slow_db_per_s: (15.2, 3.3),
    },
    RosettaPriorView {
        id: "ramirez_1a_1960s_cedar_classical",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_09),
        f0_range_hz: (82.41, 1046.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1820.0,
        loaded_q_or_brassiness: 0.48,
        decay_fast_slow_db_per_s: (14.8, 3.2),
    },
    RosettaPriorView {
        id: "smallman_lattice_carbon_classical",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_08),
        f0_range_hz: (82.41, 1046.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2050.0,
        loaded_q_or_brassiness: 0.53,
        decay_fast_slow_db_per_s: (16.8, 3.8),
    },
    RosettaPriorView {
        id: "spanish_cypress_flamenco_blanca",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_09),
        f0_range_hz: (82.41, 987.77),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2150.0,
        loaded_q_or_brassiness: 0.51,
        decay_fast_slow_db_per_s: (19.5, 4.9),
    },
    RosettaPriorView {
        id: "martin_d28_rosewood_dreadnought",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_18),
        f0_range_hz: (82.41, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2150.0,
        loaded_q_or_brassiness: 0.54,
        decay_fast_slow_db_per_s: (13.8, 2.75),
    },
    RosettaPriorView {
        id: "martin_d18_mahogany_dreadnought",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_18),
        f0_range_hz: (82.41, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2080.0,
        loaded_q_or_brassiness: 0.52,
        decay_fast_slow_db_per_s: (14.5, 2.95),
    },
    RosettaPriorView {
        id: "martin_00028_auditorium_fingerstyle",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_17),
        f0_range_hz: (82.41, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2220.0,
        loaded_q_or_brassiness: 0.50,
        decay_fast_slow_db_per_s: (14.9, 3.1),
    },
    RosettaPriorView {
        id: "gibson_j45_round_shoulder_mahogany",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_19),
        f0_range_hz: (82.41, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1980.0,
        loaded_q_or_brassiness: 0.49,
        decay_fast_slow_db_per_s: (15.6, 3.45),
    },
    RosettaPriorView {
        id: "gibson_sj200_maple_jumbo",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_18),
        f0_range_hz: (82.41, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2320.0,
        loaded_q_or_brassiness: 0.55,
        decay_fast_slow_db_per_s: (13.5, 2.85),
    },
    RosettaPriorView {
        id: "taylor_814ce_v_class_auditorium",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_17),
        f0_range_hz: (82.41, 1318.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2450.0,
        loaded_q_or_brassiness: 0.56,
        decay_fast_slow_db_per_s: (13.2, 2.6),
    },
    RosettaPriorView {
        id: "guild_f512_rosewood_twelve_string",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_19),
        f0_range_hz: (82.41, 1318.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2550.0,
        loaded_q_or_brassiness: 0.60,
        decay_fast_slow_db_per_s: (14.0, 2.8),
    },
    RosettaPriorView {
        id: "selmer_maccaferri_oval_hole_gypsy",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_15),
        f0_range_hz: (82.41, 1318.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1950.0,
        loaded_q_or_brassiness: 0.57,
        decay_fast_slow_db_per_s: (18.5, 4.4),
    },
    RosettaPriorView {
        id: "national_style_o_brass_resonator",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_22),
        f0_range_hz: (73.42, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2750.0,
        loaded_q_or_brassiness: 0.68,
        decay_fast_slow_db_per_s: (17.0, 3.5),
    },
    RosettaPriorView {
        id: "gibson_l5_17inch_carved_archtop",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_21),
        f0_range_hz: (82.41, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1750.0,
        loaded_q_or_brassiness: 0.53,
        decay_fast_slow_db_per_s: (18.0, 4.2),
    },
    RosettaPriorView {
        id: "gibson_f5_loar_1923_mandolin",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_28),
        f0_range_hz: (196.0, 2637.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2950.0,
        loaded_q_or_brassiness: 0.62,
        decay_fast_slow_db_per_s: (22.0, 4.8),
    },
    RosettaPriorView {
        id: "neapolitan_bowlback_mandolin",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_25),
        f0_range_hz: (196.0, 2637.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3100.0,
        loaded_q_or_brassiness: 0.58,
        decay_fast_slow_db_per_s: (24.0, 5.2),
    },
    RosettaPriorView {
        id: "gibson_mastertone_5string_banjo",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_16),
        f0_range_hz: (146.83, 1568.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2650.0,
        loaded_q_or_brassiness: 0.72,
        decay_fast_slow_db_per_s: (26.0, 5.9),
    },
    RosettaPriorView {
        id: "openback_clawhammer_frailing_banjo",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_15),
        f0_range_hz: (130.81, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1750.0,
        loaded_q_or_brassiness: 0.50,
        decay_fast_slow_db_per_s: (24.0, 5.4),
    },
    RosettaPriorView {
        id: "kamaka_koaloha_soprano_ukulele",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_07),
        f0_range_hz: (261.63, 1568.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1850.0,
        loaded_q_or_brassiness: 0.45,
        decay_fast_slow_db_per_s: (21.0, 4.9),
    },
    RosettaPriorView {
        id: "concert_tenor_low_g_ukulele",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_08),
        f0_range_hz: (196.0, 1568.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1920.0,
        loaded_q_or_brassiness: 0.47,
        decay_fast_slow_db_per_s: (19.0, 4.4),
    },
    RosettaPriorView {
        id: "lyon_healy_style23_concert_pedal_harp",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_12),
        f0_range_hz: (32.7, 3136.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2250.0,
        loaded_q_or_brassiness: 0.56,
        decay_fast_slow_db_per_s: (12.5, 2.3),
    },
    RosettaPriorView {
        id: "celtic_34string_lever_harp",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_11),
        f0_range_hz: (65.41, 2093.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2100.0,
        loaded_q_or_brassiness: 0.52,
        decay_fast_slow_db_per_s: (14.0, 2.7),
    },
    RosettaPriorView {
        id: "renaissance_8course_pearwood_lute",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_06),
        f0_range_hz: (73.42, 987.77),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1680.0,
        loaded_q_or_brassiness: 0.41,
        decay_fast_slow_db_per_s: (18.5, 4.3),
    },
    RosettaPriorView {
        id: "ravi_shankar_jawari_concert_sitar",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_20),
        f0_range_hz: (98.0, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3600.0,
        loaded_q_or_brassiness: 0.75,
        decay_fast_slow_db_per_s: (13.0, 2.4),
    },
    RosettaPriorView {
        id: "arabic_11string_fretless_oud",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_07),
        f0_range_hz: (65.41, 783.99),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1550.0,
        loaded_q_or_brassiness: 0.46,
        decay_fast_slow_db_per_s: (17.5, 4.1),
    },
    RosettaPriorView {
        id: "japanese_13string_paulownia_koto",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_09),
        f0_range_hz: (110.0, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1950.0,
        loaded_q_or_brassiness: 0.51,
        decay_fast_slow_db_per_s: (15.0, 3.2),
    },
    RosettaPriorView {
        id: "chinese_21string_concert_guzheng",
        family: RosettaFamily::AcousticAndWorldPluckedStrings,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_11),
        f0_range_hz: (73.42, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2650.0,
        loaded_q_or_brassiness: 0.57,
        decay_fast_slow_db_per_s: (13.8, 2.85),
    },
];

#[test]
fn unit05_family4_plucked_multirate_stress() -> Result<(), String> {
    assert_eq!(FAMILY_4_PRIORS.len(), 28);
    for prior in FAMILY_4_PRIORS {
        let c = prior.acoustic_contract();
        assert_eq!(c.excitation, ExcitationRegime::ImpulsiveFreeDecay);
        assert!((c.onset_transient_window_ms - 2.8).abs() < 1.0e-9);
        assert_eq!(c.noise_law, NoiseCouplingLaw::SilentSustainOnsetContactOnly);
        assert!(c.max_allowed_valley_excess_db <= 1.2);
    }
    let tel = run_family_multirate_stress("Unit05_Family4_Plucked", FAMILY_4_PRIORS, 44_100, 0.44)?;
    assert_eq!(tel.roundtrips, 28);
    assert_eq!(tel.outgest_renders, 28 * STRESS_OUTGEST_RATES.len());
    Ok(())
}

// Unit 06 — Family 5: ElectricGuitarsAndBasses (26 specimens, catalog_204.rs:138..163)
const FAMILY_5_PRIORS: &[RosettaPriorView<'static>] = &[
    RosettaPriorView {
        id: "fender_strat_vintage_neck_alnico5",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_14),
        f0_range_hz: (82.41, 1396.9),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3200.0,
        loaded_q_or_brassiness: 1.60,
        decay_fast_slow_db_per_s: (11.5, 1.9),
    },
    RosettaPriorView {
        id: "fender_strat_vintage_middle_alnico5",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_14),
        f0_range_hz: (82.41, 1396.9),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3250.0,
        loaded_q_or_brassiness: 1.60,
        decay_fast_slow_db_per_s: (11.5, 1.9),
    },
    RosettaPriorView {
        id: "fender_strat_vintage_bridge_alnico5",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_14),
        f0_range_hz: (82.41, 1396.9),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3150.0,
        loaded_q_or_brassiness: 1.65,
        decay_fast_slow_db_per_s: (11.8, 1.95),
    },
    RosettaPriorView {
        id: "fender_strat_pos4_neck_mid_quack",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_14),
        f0_range_hz: (82.41, 1396.9),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 4200.0,
        loaded_q_or_brassiness: 1.85,
        decay_fast_slow_db_per_s: (11.5, 1.9),
    },
    RosettaPriorView {
        id: "fender_strat_pos2_mid_bridge_quack",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_14),
        f0_range_hz: (82.41, 1396.9),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 4150.0,
        loaded_q_or_brassiness: 1.85,
        decay_fast_slow_db_per_s: (11.6, 1.92),
    },
    RosettaPriorView {
        id: "fender_telecaster_52_bridge_baseplate",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_14),
        f0_range_hz: (82.41, 1318.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2950.0,
        loaded_q_or_brassiness: 1.75,
        decay_fast_slow_db_per_s: (11.4, 1.88),
    },
    RosettaPriorView {
        id: "fender_telecaster_chrome_cover_neck",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_14),
        f0_range_hz: (82.41, 1318.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1950.0,
        loaded_q_or_brassiness: 0.95,
        decay_fast_slow_db_per_s: (11.4, 1.88),
    },
    RosettaPriorView {
        id: "fender_jazzmaster_1meg_wide_coil",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_14),
        f0_range_hz: (82.41, 1318.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3650.0,
        loaded_q_or_brassiness: 2.95,
        decay_fast_slow_db_per_s: (12.2, 2.15),
    },
    RosettaPriorView {
        id: "fender_jaguar_24inch_claw_shield",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_16),
        f0_range_hz: (82.41, 1318.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3550.0,
        loaded_q_or_brassiness: 2.80,
        decay_fast_slow_db_per_s: (12.8, 2.3),
    },
    RosettaPriorView {
        id: "gibson_les_paul_1959_paf_bridge",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_15),
        f0_range_hz: (82.41, 1396.9),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2250.0,
        loaded_q_or_brassiness: 1.35,
        decay_fast_slow_db_per_s: (10.2, 1.65),
    },
    RosettaPriorView {
        id: "gibson_les_paul_1959_paf_neck",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_15),
        f0_range_hz: (82.41, 1396.9),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2350.0,
        loaded_q_or_brassiness: 1.30,
        decay_fast_slow_db_per_s: (10.2, 1.65),
    },
    RosettaPriorView {
        id: "gibson_les_paul_1956_p90_soapbar",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_15),
        f0_range_hz: (82.41, 1396.9),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1880.0,
        loaded_q_or_brassiness: 1.55,
        decay_fast_slow_db_per_s: (10.5, 1.7),
    },
    RosettaPriorView {
        id: "gibson_es335_semi_hollow_paf",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_15),
        f0_range_hz: (82.41, 1396.9),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2280.0,
        loaded_q_or_brassiness: 1.32,
        decay_fast_slow_db_per_s: (11.2, 1.85),
    },
    RosettaPriorView {
        id: "gibson_es175_hollow_jazz_neck",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_19),
        f0_range_hz: (82.41, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1650.0,
        loaded_q_or_brassiness: 1.05,
        decay_fast_slow_db_per_s: (14.5, 2.95),
    },
    RosettaPriorView {
        id: "gibson_sg_61_high_access_paf",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_15),
        f0_range_hz: (82.41, 1396.9),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2380.0,
        loaded_q_or_brassiness: 1.42,
        decay_fast_slow_db_per_s: (11.0, 1.8),
    },
    RosettaPriorView {
        id: "gretsch_6120_filtertron_hollow",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_15),
        f0_range_hz: (82.41, 1318.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 4100.0,
        loaded_q_or_brassiness: 1.70,
        decay_fast_slow_db_per_s: (13.5, 2.55),
    },
    RosettaPriorView {
        id: "rickenbacker_360_12_toaster_jangle",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_16),
        f0_range_hz: (82.41, 1318.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 4650.0,
        loaded_q_or_brassiness: 1.90,
        decay_fast_slow_db_per_s: (12.6, 2.25),
    },
    RosettaPriorView {
        id: "danelectro_alnico_lipstick_tube",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_15),
        f0_range_hz: (82.41, 1318.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3450.0,
        loaded_q_or_brassiness: 1.25,
        decay_fast_slow_db_per_s: (13.8, 2.65),
    },
    RosettaPriorView {
        id: "modern_high_gain_ceramic_humbucker",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_16),
        f0_range_hz: (65.41, 1568.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1550.0,
        loaded_q_or_brassiness: 1.48,
        decay_fast_slow_db_per_s: (10.0, 1.6),
    },
    RosettaPriorView {
        id: "active_emg81_low_z_blade_pickup",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_16),
        f0_range_hz: (55.0, 1568.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2600.0,
        loaded_q_or_brassiness: 0.90,
        decay_fast_slow_db_per_s: (10.0, 1.58),
    },
    RosettaPriorView {
        id: "fender_precision_bass_62_split_coil",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_26),
        f0_range_hz: (41.2, 392.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2100.0,
        loaded_q_or_brassiness: 1.45,
        decay_fast_slow_db_per_s: (9.8, 1.55),
    },
    RosettaPriorView {
        id: "fender_jazz_bass_both_coils_scoop",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_26),
        f0_range_hz: (41.2, 440.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3100.0,
        loaded_q_or_brassiness: 1.65,
        decay_fast_slow_db_per_s: (9.8, 1.55),
    },
    RosettaPriorView {
        id: "fender_jazz_bass_bridge_solo_jaco",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_25),
        f0_range_hz: (41.2, 523.25),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2830.0,
        loaded_q_or_brassiness: 1.55,
        decay_fast_slow_db_per_s: (10.4, 1.7),
    },
    RosettaPriorView {
        id: "music_man_stingray_parallel_alnico",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_26),
        f0_range_hz: (41.2, 440.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3800.0,
        loaded_q_or_brassiness: 1.70,
        decay_fast_slow_db_per_s: (9.9, 1.58),
    },
    RosettaPriorView {
        id: "hofner_500_1_hollow_violin_bass",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_38),
        f0_range_hz: (41.2, 329.63),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1350.0,
        loaded_q_or_brassiness: 1.05,
        decay_fast_slow_db_per_s: (14.2, 3.1),
    },
    RosettaPriorView {
        id: "rickenbacker_4001_horseshoe_bass",
        family: RosettaFamily::ElectricGuitarsAndBasses,
        dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_24),
        f0_range_hz: (41.2, 440.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3500.0,
        loaded_q_or_brassiness: 1.75,
        decay_fast_slow_db_per_s: (9.5, 1.5),
    },
];

#[test]
fn unit06_family5_electric_multirate_stress() -> Result<(), String> {
    assert_eq!(FAMILY_5_PRIORS.len(), 26);
    for prior in FAMILY_5_PRIORS {
        let c = prior.acoustic_contract();
        assert_eq!(c.excitation, ExcitationRegime::ImpulsiveFreeDecay);
        assert!(
            (0.7..=3.5).contains(&c.sub_fundamental_or_body_q),
            "pickup Q out of [0.7, 3.5] for {}: {}",
            prior.id,
            c.sub_fundamental_or_body_q
        );
        assert!(c.max_allowed_valley_excess_db <= 1.0);
    }
    let tel =
        run_family_multirate_stress("Unit06_Family5_Electric", FAMILY_5_PRIORS, 44_100, 0.44)?;
    assert_eq!(tel.roundtrips, 26);
    assert_eq!(tel.outgest_renders, 26 * STRESS_OUTGEST_RATES.len());
    Ok(())
}

// Unit 07 — Family 6: WoodwindsAndFreeReeds (26 specimens, catalog_204.rs:164..189)
const FAMILY_6_PRIORS: &[RosettaPriorView<'static>] = &[
    RosettaPriorView {
        id: "boehm_1847_unsw_pearl_concert_flute",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (246.94, 2349.3),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2050.0,
        loaded_q_or_brassiness: 0.35,
        decay_fast_slow_db_per_s: (0.0, 18.0),
    },
    RosettaPriorView {
        id: "powell_14k_gold_heavy_wall_flute",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (246.94, 2349.3),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1980.0,
        loaded_q_or_brassiness: 0.38,
        decay_fast_slow_db_per_s: (0.0, 17.5),
    },
    RosettaPriorView {
        id: "orchestral_grenadilla_conical_piccolo",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (587.33, 4186.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3650.0,
        loaded_q_or_brassiness: 0.42,
        decay_fast_slow_db_per_s: (0.0, 22.0),
    },
    RosettaPriorView {
        id: "boehm_alto_flute_in_g",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (196.0, 1568.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1450.0,
        loaded_q_or_brassiness: 0.33,
        decay_fast_slow_db_per_s: (0.0, 16.0),
    },
    RosettaPriorView {
        id: "boehm_bass_flute_in_c",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (130.81, 1046.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1080.0,
        loaded_q_or_brassiness: 0.30,
        decay_fast_slow_db_per_s: (0.0, 15.0),
    },
    RosettaPriorView {
        id: "baroque_one_key_boxwood_traverso",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (277.18, 1975.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1380.0,
        loaded_q_or_brassiness: 0.32,
        decay_fast_slow_db_per_s: (0.0, 19.0),
    },
    RosettaPriorView {
        id: "rottenburgh_alto_boxwood_recorder",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (349.23, 2093.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1950.0,
        loaded_q_or_brassiness: 0.29,
        decay_fast_slow_db_per_s: (0.0, 24.0),
    },
    RosettaPriorView {
        id: "japanese_jiari_bamboo_shakuhachi",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (293.66, 1760.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1780.0,
        loaded_q_or_brassiness: 0.46,
        decay_fast_slow_db_per_s: (0.0, 16.0),
    },
    RosettaPriorView {
        id: "andean_closed_bamboo_siku_panpipe",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::CylindricalClosedOdd,
        f0_range_hz: (196.0, 1760.0),
        overtone_ratios: CLARINET_ODD_MODES,
        characteristic_cutoff_or_peak_hz: 2200.0,
        loaded_q_or_brassiness: 0.34,
        decay_fast_slow_db_per_s: (0.0, 25.0),
    },
    RosettaPriorView {
        id: "irish_brass_d_tin_whistle",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (587.33, 2349.3),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2550.0,
        loaded_q_or_brassiness: 0.38,
        decay_fast_slow_db_per_s: (0.0, 24.0),
    },
    RosettaPriorView {
        id: "buffet_crampon_r13_bb_clarinet",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::CylindricalClosedOdd,
        f0_range_hz: (146.83, 1864.7),
        overtone_ratios: CLARINET_ODD_MODES,
        characteristic_cutoff_or_peak_hz: 1500.0,
        loaded_q_or_brassiness: 0.48,
        decay_fast_slow_db_per_s: (0.0, 17.0),
    },
    RosettaPriorView {
        id: "buffet_crampon_r13_a_clarinet",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::CylindricalClosedOdd,
        f0_range_hz: (138.59, 1760.0),
        overtone_ratios: CLARINET_ODD_MODES,
        characteristic_cutoff_or_peak_hz: 1420.0,
        loaded_q_or_brassiness: 0.47,
        decay_fast_slow_db_per_s: (0.0, 16.5),
    },
    RosettaPriorView {
        id: "german_oehler_system_bb_clarinet",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::CylindricalClosedOdd,
        f0_range_hz: (146.83, 1864.7),
        overtone_ratios: CLARINET_ODD_MODES,
        characteristic_cutoff_or_peak_hz: 1340.0,
        loaded_q_or_brassiness: 0.45,
        decay_fast_slow_db_per_s: (0.0, 16.5),
    },
    RosettaPriorView {
        id: "orchestral_eb_sopranino_clarinet",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::CylindricalClosedOdd,
        f0_range_hz: (196.0, 2349.3),
        overtone_ratios: CLARINET_ODD_MODES,
        characteristic_cutoff_or_peak_hz: 2150.0,
        loaded_q_or_brassiness: 0.54,
        decay_fast_slow_db_per_s: (0.0, 19.0),
    },
    RosettaPriorView {
        id: "buffet_prestige_low_c_bass_clarinet",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::CylindricalClosedOdd,
        f0_range_hz: (58.27, 880.0),
        overtone_ratios: CLARINET_ODD_MODES,
        characteristic_cutoff_or_peak_hz: 880.0,
        loaded_q_or_brassiness: 0.51,
        decay_fast_slow_db_per_s: (0.0, 13.5),
    },
    RosettaPriorView {
        id: "selmer_mark_vi_alto_saxophone",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (138.59, 1108.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1950.0,
        loaded_q_or_brassiness: 0.59,
        decay_fast_slow_db_per_s: (0.0, 15.5),
    },
    RosettaPriorView {
        id: "selmer_mark_vi_tenor_saxophone",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (103.83, 880.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1850.0,
        loaded_q_or_brassiness: 0.60,
        decay_fast_slow_db_per_s: (0.0, 14.5),
    },
    RosettaPriorView {
        id: "selmer_sa80_soprano_saxophone",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (207.65, 1480.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2350.0,
        loaded_q_or_brassiness: 0.61,
        decay_fast_slow_db_per_s: (0.0, 16.5),
    },
    RosettaPriorView {
        id: "selmer_low_a_baritone_saxophone",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (55.0, 587.33),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1420.0,
        loaded_q_or_brassiness: 0.63,
        decay_fast_slow_db_per_s: (0.0, 13.0),
    },
    RosettaPriorView {
        id: "loree_royal_ak_conservatory_oboe",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (233.08, 1661.2),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1650.0,
        loaded_q_or_brassiness: 0.62,
        decay_fast_slow_db_per_s: (0.0, 17.5),
    },
    RosettaPriorView {
        id: "loree_pear_bulb_english_horn",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (164.81, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1380.0,
        loaded_q_or_brassiness: 0.58,
        decay_fast_slow_db_per_s: (0.0, 16.5),
    },
    RosettaPriorView {
        id: "heckel_german_system_bassoon",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (58.27, 659.25),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2200.0,
        loaded_q_or_brassiness: 0.52,
        decay_fast_slow_db_per_s: (0.0, 14.5),
    },
    RosettaPriorView {
        id: "french_buffet_system_bassoon",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (58.27, 698.46),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2400.0,
        loaded_q_or_brassiness: 0.55,
        decay_fast_slow_db_per_s: (0.0, 15.0),
    },
    RosettaPriorView {
        id: "heckel_sub_bb0_contrabassoon",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (29.14, 311.13),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1350.0,
        loaded_q_or_brassiness: 0.54,
        decay_fast_slow_db_per_s: (0.0, 12.0),
    },
    RosettaPriorView {
        id: "armenian_apricot_wood_duduk",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::CylindricalClosedOdd,
        f0_range_hz: (220.0, 659.25),
        overtone_ratios: CLARINET_ODD_MODES,
        characteristic_cutoff_or_peak_hz: 1320.0,
        loaded_q_or_brassiness: 0.44,
        decay_fast_slow_db_per_s: (0.0, 18.0),
    },
    RosettaPriorView {
        id: "argentine_rheinische_bandoneon",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (65.41, 1975.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2700.0,
        loaded_q_or_brassiness: 0.57,
        decay_fast_slow_db_per_s: (0.0, 20.0),
    },
];

#[test]
fn unit07_family6_woodwinds_multirate_stress() -> Result<(), String> {
    assert_eq!(FAMILY_6_PRIORS.len(), 26);
    for prior in FAMILY_6_PRIORS {
        let c = prior.acoustic_contract();
        assert_eq!(
            c.excitation,
            ExcitationRegime::ContinuousAeroAcousticJetOrReed
        );
        let is_jet = prior.id.contains("flute")
            || prior.id.contains("piccolo")
            || prior.id.contains("shakuhachi")
            || prior.id.contains("traverso")
            || prior.id.contains("recorder")
            || prior.id.contains("whistle")
            || prior.id.contains("panpipe");
        let expected_q = if is_jet { 26.0 } else { 18.0 };
        assert!((c.sub_fundamental_or_body_q - expected_q).abs() < 1.0e-9);
        match c.noise_law {
            NoiseCouplingLaw::CycleLockedAeroVelocity {
                release_clamp_below_h1_db,
                ..
            } => assert!((release_clamp_below_h1_db - 24.0).abs() < 1.0e-9),
            other => return Err(format!("unexpected noise law for {}: {other:?}", prior.id)),
        }
    }
    // Piccolo high-register Nyquist guard at 8 kHz
    let piccolo = &FAMILY_6_PRIORS[2];
    assert_eq!(
        piccolo.expected_min_upper_harmonic_ratio(2500.0, 8_000),
        0.0
    );
    let tel =
        run_family_multirate_stress("Unit07_Family6_Woodwinds", FAMILY_6_PRIORS, 44_100, 0.44)?;
    assert_eq!(tel.roundtrips, 26);
    assert_eq!(tel.outgest_renders, 26 * STRESS_OUTGEST_RATES.len());
    Ok(())
}

// Unit 08 — Family 7: BrassInstruments (22 specimens, catalog_204.rs:190..211)
const FAMILY_7_PRIORS: &[RosettaPriorView<'static>] = &[
    RosettaPriorView {
        id: "bach_stradivarius_180s37_bb_trumpet",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (164.81, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1450.0,
        loaded_q_or_brassiness: 0.72,
        decay_fast_slow_db_per_s: (0.0, 18.0),
    },
    RosettaPriorView {
        id: "bach_stradivarius_229_25h_c_trumpet",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (185.0, 1318.5),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1560.0,
        loaded_q_or_brassiness: 0.74,
        decay_fast_slow_db_per_s: (0.0, 18.5),
    },
    RosettaPriorView {
        id: "schilke_p5_4_four_valve_piccolo_trumpet",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (311.13, 1760.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2250.0,
        loaded_q_or_brassiness: 0.76,
        decay_fast_slow_db_per_s: (0.0, 20.0),
    },
    RosettaPriorView {
        id: "monette_heavy_raja_jazz_trumpet",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (164.81, 1396.9),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1360.0,
        loaded_q_or_brassiness: 0.66,
        decay_fast_slow_db_per_s: (0.0, 17.0),
    },
    RosettaPriorView {
        id: "viennese_rotary_valve_bb_trumpet",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (164.81, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1380.0,
        loaded_q_or_brassiness: 0.68,
        decay_fast_slow_db_per_s: (0.0, 17.5),
    },
    RosettaPriorView {
        id: "harmon_stem_out_miles_muted_trumpet",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (164.81, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2950.0,
        loaded_q_or_brassiness: 0.78,
        decay_fast_slow_db_per_s: (0.0, 20.0),
    },
    RosettaPriorView {
        id: "besson_sovereign_928_shepherds_cornet",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (164.81, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1320.0,
        loaded_q_or_brassiness: 0.61,
        decay_fast_slow_db_per_s: (0.0, 18.0),
    },
    RosettaPriorView {
        id: "couesnon_monopole_conical_flugelhorn",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (164.81, 987.77),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1080.0,
        loaded_q_or_brassiness: 0.48,
        decay_fast_slow_db_per_s: (0.0, 17.0),
    },
    RosettaPriorView {
        id: "historical_baroque_natural_trumpet",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (146.83, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1620.0,
        loaded_q_or_brassiness: 0.81,
        decay_fast_slow_db_per_s: (0.0, 19.0),
    },
    RosettaPriorView {
        id: "conn_88h_rose_brass_tenor_trombone",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (58.27, 698.46),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 880.0,
        loaded_q_or_brassiness: 0.73,
        decay_fast_slow_db_per_s: (0.0, 15.5),
    },
    RosettaPriorView {
        id: "bach_42b_yellow_brass_tenor_trombone",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (58.27, 698.46),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 920.0,
        loaded_q_or_brassiness: 0.75,
        decay_fast_slow_db_per_s: (0.0, 15.5),
    },
    RosettaPriorView {
        id: "king_2b_small_bore_lead_jazz_trombone",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (58.27, 783.99),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 1050.0,
        loaded_q_or_brassiness: 0.79,
        decay_fast_slow_db_per_s: (0.0, 16.5),
    },
    RosettaPriorView {
        id: "bach_50b3_independent_bass_trombone",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (38.89, 523.25),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 740.0,
        loaded_q_or_brassiness: 0.71,
        decay_fast_slow_db_per_s: (0.0, 14.0),
    },
    RosettaPriorView {
        id: "renaissance_voigt_tenor_sackbut",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (58.27, 587.33),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 820.0,
        loaded_q_or_brassiness: 0.76,
        decay_fast_slow_db_per_s: (0.0, 16.5),
    },
    RosettaPriorView {
        id: "alexander_103_gold_brass_double_horn",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (61.74, 698.46),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 780.0,
        loaded_q_or_brassiness: 0.45,
        decay_fast_slow_db_per_s: (0.0, 14.5),
    },
    RosettaPriorView {
        id: "conn_8d_kruspe_nickel_silver_horn",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (61.74, 698.46),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 740.0,
        loaded_q_or_brassiness: 0.42,
        decay_fast_slow_db_per_s: (0.0, 14.0),
    },
    RosettaPriorView {
        id: "vienna_pumpenventil_single_f_horn",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (61.74, 698.46),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 800.0,
        loaded_q_or_brassiness: 0.51,
        decay_fast_slow_db_per_s: (0.0, 15.0),
    },
    RosettaPriorView {
        id: "bayreuth_bb_f_wagner_tuba",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (58.27, 587.33),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 700.0,
        loaded_q_or_brassiness: 0.44,
        decay_fast_slow_db_per_s: (0.0, 14.0),
    },
    RosettaPriorView {
        id: "besson_sovereign_be967_euphonium",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (46.25, 587.33),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 660.0,
        loaded_q_or_brassiness: 0.42,
        decay_fast_slow_db_per_s: (0.0, 14.0),
    },
    RosettaPriorView {
        id: "italian_verdi_f_contrabass_cimbasso",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (32.7, 349.23),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 620.0,
        loaded_q_or_brassiness: 0.72,
        decay_fast_slow_db_per_s: (0.0, 13.0),
    },
    RosettaPriorView {
        id: "b_and_s_pt6_rotary_f_solo_tuba",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (43.65, 440.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 480.0,
        loaded_q_or_brassiness: 0.38,
        decay_fast_slow_db_per_s: (0.0, 12.5),
    },
    RosettaPriorView {
        id: "york_style_6_4_cc_contrabass_tuba",
        family: RosettaFamily::BrassInstruments,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (29.14, 349.23),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 380.0,
        loaded_q_or_brassiness: 0.33,
        decay_fast_slow_db_per_s: (0.0, 11.5),
    },
];

#[test]
fn unit08_family7_brass_multirate_stress() -> Result<(), String> {
    assert_eq!(FAMILY_7_PRIORS.len(), 22);
    for prior in FAMILY_7_PRIORS {
        let c = prior.acoustic_contract();
        assert_eq!(
            c.excitation,
            ExcitationRegime::ContinuousAeroAcousticJetOrReed
        );
        assert!((c.sub_fundamental_or_body_q - 16.0).abs() < 1.0e-9);
    }
    let tel = run_family_multirate_stress("Unit08_Family7_Brass", FAMILY_7_PRIORS, 44_100, 0.44)?;
    assert_eq!(tel.roundtrips, 22);
    assert_eq!(tel.outgest_renders, 22 * STRESS_OUTGEST_RATES.len());
    // FM-vibrato 16-sample chirp-rotor continuity check across non-multiple-of-16 lengths
    let tpt = &FAMILY_7_PRIORS[0];
    let (probe, _) = synthesize_physical_probe(tpt, 48_000, 0.43, 808);
    let mut doc = ingest_with_rosetta_prior(&probe, 48_000, tpt);
    let ticks_per_sample = MASTER_TICKS_PER_SEC / 48_000;
    for rem in [1_u64, 3, 7, 15] {
        doc.receipt.duration_ticks = (16 * 120 + rem) * ticks_per_sample;
        let out = outgest_with_rosetta_prior(&doc, 48_000, tpt);
        assert_eq!(out.len(), (16 * 120 + rem) as usize);
        assert!(out.iter().all(|x| x.is_finite()));
    }
    Ok(())
}

// Unit 09 — Family 8: TunedAndAcousticPercussion (24 specimens, catalog_204.rs:212..235)
const FAMILY_8_PRIORS: &[RosettaPriorView<'static>] = &[
    RosettaPriorView {
        id: "concert_5octave_rosewood_marimba",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::UndercutArchBar,
        f0_range_hz: (65.41, 2093.0),
        overtone_ratios: MARIMBA_ARCH_MODES,
        characteristic_cutoff_or_peak_hz: 2800.0,
        loaded_q_or_brassiness: 0.38,
        decay_fast_slow_db_per_s: (22.0, 4.5),
    },
    RosettaPriorView {
        id: "motorized_aluminum_jazz_vibraphone",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::UndercutArchBar,
        f0_range_hz: (174.61, 1568.0),
        overtone_ratios: MARIMBA_ARCH_MODES,
        characteristic_cutoff_or_peak_hz: 2900.0,
        loaded_q_or_brassiness: 0.35,
        decay_fast_slow_db_per_s: (8.5, 1.4),
    },
    RosettaPriorView {
        id: "orchestral_rosewood_quint_xylophone",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::UndercutArchBar,
        f0_range_hz: (349.23, 4186.0),
        overtone_ratios: XYLOPHONE_QUINT_MODES,
        characteristic_cutoff_or_peak_hz: 3600.0,
        loaded_q_or_brassiness: 0.48,
        decay_fast_slow_db_per_s: (42.0, 9.5),
    },
    RosettaPriorView {
        id: "west_african_gourd_calabash_balafon",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::UndercutArchBar,
        f0_range_hz: (196.0, 1760.0),
        overtone_ratios: XYLOPHONE_QUINT_MODES,
        characteristic_cutoff_or_peak_hz: 2650.0,
        loaded_q_or_brassiness: 0.56,
        decay_fast_slow_db_per_s: (30.0, 6.8),
    },
    RosettaPriorView {
        id: "orchestral_high_carbon_glockenspiel",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::UndercutArchBar,
        f0_range_hz: (783.99, 4186.0),
        overtone_ratios: FREE_BAR_GLOCK_MODES,
        characteristic_cutoff_or_peak_hz: 5600.0,
        loaded_q_or_brassiness: 0.32,
        decay_fast_slow_db_per_s: (12.0, 1.95),
    },
    RosettaPriorView {
        id: "antique_bronze_2octave_crotales",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::UndercutArchBar,
        f0_range_hz: (1046.5, 4186.0),
        overtone_ratios: FREE_BAR_GLOCK_MODES,
        characteristic_cutoff_or_peak_hz: 6200.0,
        loaded_q_or_brassiness: 0.30,
        decay_fast_slow_db_per_s: (7.2, 1.15),
    },
    RosettaPriorView {
        id: "deagan_orchestral_brass_tubular_chimes",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::FreeTubeVirtualPitch,
        f0_range_hz: (261.63, 1046.5),
        overtone_ratios: TUBULAR_CHIME_MODES,
        characteristic_cutoff_or_peak_hz: 2850.0,
        loaded_q_or_brassiness: 0.44,
        decay_fast_slow_db_per_s: (9.5, 1.35),
    },
    RosettaPriorView {
        id: "dresden_copper_air_loaded_pedal_timpani",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::AirLoadedKettleMembrane,
        f0_range_hz: (73.42, 220.0),
        overtone_ratios: TIMPANI_AIR_LOADED_MODES,
        characteristic_cutoff_or_peak_hz: 680.0,
        loaded_q_or_brassiness: 0.49,
        decay_fast_slow_db_per_s: (11.0, 2.1),
    },
    RosettaPriorView {
        id: "baroque_calfskin_shallow_kettle_timpani",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::AirLoadedKettleMembrane,
        f0_range_hz: (98.0, 196.0),
        overtone_ratios: TIMPANI_AIR_LOADED_MODES,
        characteristic_cutoff_or_peak_hz: 760.0,
        loaded_q_or_brassiness: 0.52,
        decay_fast_slow_db_per_s: (16.5, 3.6),
    },
    RosettaPriorView {
        id: "hemony_1650_25sector_carillon_bell",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::CarillonBellShell,
        f0_range_hz: (130.81, 2093.0),
        overtone_ratios: HEMONY_CARILLON_MODES,
        characteristic_cutoff_or_peak_hz: 3200.0,
        loaded_q_or_brassiness: 0.41,
        decay_fast_slow_db_per_s: (7.5, 0.95),
    },
    RosettaPriorView {
        id: "english_whitechapel_change_ringing_bell",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::CarillonBellShell,
        f0_range_hz: (110.0, 1046.5),
        overtone_ratios: HEMONY_CARILLON_MODES,
        characteristic_cutoff_or_peak_hz: 2900.0,
        loaded_q_or_brassiness: 0.45,
        decay_fast_slow_db_per_s: (6.8, 0.85),
    },
    RosettaPriorView {
        id: "russian_zvon_heavy_profile_church_bell",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::CarillonBellShell,
        f0_range_hz: (65.41, 783.99),
        overtone_ratios: HEMONY_CARILLON_MODES,
        characteristic_cutoff_or_peak_hz: 2400.0,
        loaded_q_or_brassiness: 0.50,
        decay_fast_slow_db_per_s: (5.8, 0.72),
    },
    RosettaPriorView {
        id: "trinidad_low_c_tenor_lead_steelpan",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::HammeredShellFacet,
        f0_range_hz: (261.63, 1396.9),
        overtone_ratios: STEELPAN_FACET_MODES,
        characteristic_cutoff_or_peak_hz: 3400.0,
        loaded_q_or_brassiness: 0.62,
        decay_fast_slow_db_per_s: (18.0, 3.2),
    },
    RosettaPriorView {
        id: "swiss_nitrided_helmholtz_handpan",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::HammeredShellFacet,
        f0_range_hz: (146.83, 880.0),
        overtone_ratios: STEELPAN_FACET_MODES,
        characteristic_cutoff_or_peak_hz: 2150.0,
        loaded_q_or_brassiness: 0.48,
        decay_fast_slow_db_per_s: (12.5, 2.05),
    },
    RosettaPriorView {
        id: "delhi_syahi_harmonic_dayan_tabla",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::SyahiHarmonicMembrane,
        f0_range_hz: (220.0, 440.0),
        overtone_ratios: TABLA_SYAHI_MODES,
        characteristic_cutoff_or_peak_hz: 2100.0,
        loaded_q_or_brassiness: 0.54,
        decay_fast_slow_db_per_s: (16.0, 3.1),
    },
    RosettaPriorView {
        id: "copper_eccentric_syahi_bayan_drum",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::AirLoadedKettleMembrane,
        f0_range_hz: (65.41, 164.81),
        overtone_ratios: TIMPANI_AIR_LOADED_MODES,
        characteristic_cutoff_or_peak_hz: 460.0,
        loaded_q_or_brassiness: 0.52,
        decay_fast_slow_db_per_s: (14.5, 2.85),
    },
    RosettaPriorView {
        id: "carnatic_jackwood_double_head_mridangam",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::SyahiHarmonicMembrane,
        f0_range_hz: (130.81, 329.63),
        overtone_ratios: TABLA_SYAHI_MODES,
        characteristic_cutoff_or_peak_hz: 1850.0,
        loaded_q_or_brassiness: 0.55,
        decay_fast_slow_db_per_s: (15.5, 2.95),
    },
    RosettaPriorView {
        id: "shona_gourd_resonated_iron_mbira",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::CantileverTineOrReed,
        f0_range_hz: (110.0, 1046.5),
        overtone_ratios: RHODES_CANTILEVER_MODES,
        characteristic_cutoff_or_peak_hz: 2850.0,
        loaded_q_or_brassiness: 0.50,
        decay_fast_slow_db_per_s: (15.0, 2.6),
    },
    RosettaPriorView {
        id: "javanese_bronze_boss_bonang_gong",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::CarillonBellShell,
        f0_range_hz: (110.0, 880.0),
        overtone_ratios: TIMPANI_AIR_LOADED_MODES,
        characteristic_cutoff_or_peak_hz: 1650.0,
        loaded_q_or_brassiness: 0.46,
        decay_fast_slow_db_per_s: (11.0, 1.85),
    },
    RosettaPriorView {
        id: "wuhan_chau_nonlinear_36inch_tamtam",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::CarillonBellShell,
        f0_range_hz: (45.0, 320.0),
        overtone_ratios: HEMONY_CARILLON_MODES,
        characteristic_cutoff_or_peak_hz: 3200.0,
        loaded_q_or_brassiness: 0.85,
        decay_fast_slow_db_per_s: (4.5, 0.65),
    },
    RosettaPriorView {
        id: "turkish_b20_hand_hammered_jazz_ride",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::CarillonBellShell,
        f0_range_hz: (180.0, 1200.0),
        overtone_ratios: HEMONY_CARILLON_MODES,
        characteristic_cutoff_or_peak_hz: 5200.0,
        loaded_q_or_brassiness: 0.76,
        decay_fast_slow_db_per_s: (9.2, 1.45),
    },
    RosettaPriorView {
        id: "maple_shell_14x65_studio_snare_drum",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::AirLoadedKettleMembrane,
        f0_range_hz: (135.0, 260.0),
        overtone_ratios: TIMPANI_AIR_LOADED_MODES,
        characteristic_cutoff_or_peak_hz: 2600.0,
        loaded_q_or_brassiness: 0.64,
        decay_fast_slow_db_per_s: (38.0, 11.5),
    },
    RosettaPriorView {
        id: "birch_22x18_studio_kick_bass_drum",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::AirLoadedKettleMembrane,
        f0_range_hz: (42.0, 95.0),
        overtone_ratios: TIMPANI_AIR_LOADED_MODES,
        characteristic_cutoff_or_peak_hz: 1450.0,
        loaded_q_or_brassiness: 0.58,
        decay_fast_slow_db_per_s: (32.0, 9.2),
    },
    RosettaPriorView {
        id: "orchestral_36inch_calfskin_gran_cassa",
        family: RosettaFamily::TunedAndAcousticPercussion,
        dispersion: PhysicalDispersionKind::AirLoadedKettleMembrane,
        f0_range_hz: (30.0, 75.0),
        overtone_ratios: TIMPANI_AIR_LOADED_MODES,
        characteristic_cutoff_or_peak_hz: 420.0,
        loaded_q_or_brassiness: 0.54,
        decay_fast_slow_db_per_s: (12.0, 2.15),
    },
];

#[test]
fn unit09_family8_percussion_multirate_stress() -> Result<(), String> {
    assert_eq!(FAMILY_8_PRIORS.len(), 24);
    for prior in FAMILY_8_PRIORS {
        let c = prior.acoustic_contract();
        assert_eq!(c.excitation, ExcitationRegime::ImpulsiveFreeDecay);
        let cheb = prior
            .dispersion
            .supports_integer_chebyshev_recurrence(prior.overtone_ratios);
        match prior.dispersion {
            PhysicalDispersionKind::SyahiHarmonicMembrane
            | PhysicalDispersionKind::HammeredShellFacet => {
                assert!(cheb, "expected integer recurrence for {}", prior.id);
            }
            PhysicalDispersionKind::UndercutArchBar
            | PhysicalDispersionKind::FreeTubeVirtualPitch
            | PhysicalDispersionKind::AirLoadedKettleMembrane
            | PhysicalDispersionKind::CarillonBellShell
            | PhysicalDispersionKind::CantileverTineOrReed => {
                assert!(!cheb, "unexpected integer recurrence for {}", prior.id);
            }
            _ => {}
        }
    }
    let tel =
        run_family_multirate_stress("Unit09_Family8_Percussion", FAMILY_8_PRIORS, 44_100, 0.44)?;
    assert_eq!(tel.roundtrips, 24);
    assert_eq!(tel.outgest_renders, 24 * STRESS_OUTGEST_RATES.len());
    Ok(())
}

// Unit 10 — Family 9: HumanVocalArchetypes (18 specimens, catalog_204.rs:236..253)
const FAMILY_9_PRIORS: &[RosettaPriorView<'static>] = &[
    RosettaPriorView {
        id: "caruso_heroic_spinto_tenor_voice",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(0.72),
        f0_range_hz: (130.81, 523.25),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2800.0,
        loaded_q_or_brassiness: 0.72,
        decay_fast_slow_db_per_s: (0.0, 18.0),
    },
    RosettaPriorView {
        id: "pavarotti_lyric_tenor_voice",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(0.82),
        f0_range_hz: (130.81, 523.25),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2850.0,
        loaded_q_or_brassiness: 0.82,
        decay_fast_slow_db_per_s: (0.0, 18.0),
    },
    RosettaPriorView {
        id: "wagnerian_heldentenor_voice",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(0.66),
        f0_range_hz: (116.54, 493.88),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2580.0,
        loaded_q_or_brassiness: 0.66,
        decay_fast_slow_db_per_s: (0.0, 17.0),
    },
    RosettaPriorView {
        id: "coloratura_queen_of_night_soprano",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(0.92),
        f0_range_hz: (261.63, 1396.9),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3250.0,
        loaded_q_or_brassiness: 0.92,
        decay_fast_slow_db_per_s: (0.0, 19.0),
    },
    RosettaPriorView {
        id: "dramatic_verdi_pulpit_soprano",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(0.78),
        f0_range_hz: (220.0, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3050.0,
        loaded_q_or_brassiness: 0.78,
        decay_fast_slow_db_per_s: (0.0, 17.5),
    },
    RosettaPriorView {
        id: "lyric_mozart_soprano_voice",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(0.96),
        f0_range_hz: (246.94, 1174.7),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3100.0,
        loaded_q_or_brassiness: 0.96,
        decay_fast_slow_db_per_s: (0.0, 18.5),
    },
    RosettaPriorView {
        id: "operatic_warm_mezzo_soprano",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(0.88),
        f0_range_hz: (196.0, 932.33),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2900.0,
        loaded_q_or_brassiness: 0.88,
        decay_fast_slow_db_per_s: (0.0, 18.0),
    },
    RosettaPriorView {
        id: "deep_classical_contralto_voice",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(0.85),
        f0_range_hz: (164.81, 783.99),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2720.0,
        loaded_q_or_brassiness: 0.85,
        decay_fast_slow_db_per_s: (0.0, 17.5),
    },
    RosettaPriorView {
        id: "baroque_falsetto_countertenor",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(1.25),
        f0_range_hz: (196.0, 783.99),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2950.0,
        loaded_q_or_brassiness: 1.25,
        decay_fast_slow_db_per_s: (0.0, 19.0),
    },
    RosettaPriorView {
        id: "verdi_lyric_dramatic_baritone",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(0.76),
        f0_range_hz: (98.0, 392.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2650.0,
        loaded_q_or_brassiness: 0.76,
        decay_fast_slow_db_per_s: (0.0, 17.5),
    },
    RosettaPriorView {
        id: "russian_octavist_basso_profundo",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(0.74),
        f0_range_hz: (43.65, 293.66),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2350.0,
        loaded_q_or_brassiness: 0.74,
        decay_fast_slow_db_per_s: (0.0, 16.5),
    },
    RosettaPriorView {
        id: "broadway_contemporary_chest_belt",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(0.55),
        f0_range_hz: (174.61, 698.46),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2980.0,
        loaded_q_or_brassiness: 0.55,
        decay_fast_slow_db_per_s: (0.0, 19.0),
    },
    RosettaPriorView {
        id: "soul_gospel_power_head_mix_voice",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(0.62),
        f0_range_hz: (146.83, 880.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2950.0,
        loaded_q_or_brassiness: 0.62,
        decay_fast_slow_db_per_s: (0.0, 18.5),
    },
    RosettaPriorView {
        id: "intimate_close_mic_breathy_pop_voice",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(1.95),
        f0_range_hz: (130.81, 659.25),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3400.0,
        loaded_q_or_brassiness: 1.95,
        decay_fast_slow_db_per_s: (0.0, 21.0),
    },
    RosettaPriorView {
        id: "modern_studio_modal_lead_vocal",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(1.00),
        f0_range_hz: (98.0, 698.46),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2850.0,
        loaded_q_or_brassiness: 1.00,
        decay_fast_slow_db_per_s: (0.0, 19.5),
    },
    RosettaPriorView {
        id: "vintage_ribbon_mic_jazz_crooner",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(1.18),
        f0_range_hz: (87.31, 440.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2650.0,
        loaded_q_or_brassiness: 1.18,
        decay_fast_slow_db_per_s: (0.0, 19.0),
    },
    RosettaPriorView {
        id: "gritty_supraglottic_rock_lead_voice",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(0.52),
        f0_range_hz: (110.0, 659.25),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 3100.0,
        loaded_q_or_brassiness: 0.52,
        decay_fast_slow_db_per_s: (0.0, 20.0),
    },
    RosettaPriorView {
        id: "tuvan_sygyt_overtone_throat_singer",
        family: RosettaFamily::HumanVocalArchetypes,
        dispersion: PhysicalDispersionKind::GlottalSourceFilterLf(0.50),
        f0_range_hz: (65.41, 220.0),
        overtone_ratios: HARMONIC_1_TO_8,
        characteristic_cutoff_or_peak_hz: 2200.0,
        loaded_q_or_brassiness: 0.50,
        decay_fast_slow_db_per_s: (0.0, 17.0),
    },
];

fn all_204_priors() -> Vec<&'static RosettaPriorView<'static>> {
    let mut out = Vec::with_capacity(204);
    for fam in [
        FAMILY_1_PRIORS,
        FAMILY_2_PRIORS,
        FAMILY_3_PRIORS,
        FAMILY_4_PRIORS,
        FAMILY_5_PRIORS,
        FAMILY_6_PRIORS,
        FAMILY_7_PRIORS,
        FAMILY_8_PRIORS,
        FAMILY_9_PRIORS,
    ] {
        out.extend(fam.iter());
    }
    out
}

#[test]
fn unit10_family9_vocals_and_scv2_torture() -> Result<(), String> {
    use spectracraft_causal_lab::scvec_v2_engine::{
        ScvecDocumentV2, MAX_SCVEC_DURATION_TICKS, SCVEC_MAGIC, SCVEC_SCHEMA_VERSION,
    };
    use std::collections::BTreeSet;

    assert_eq!(FAMILY_9_PRIORS.len(), 18);
    let all = all_204_priors();
    assert_eq!(all.len(), 204, "total Rosetta v2 families must sum to 204");
    let unique_ids: BTreeSet<&'static str> = all.iter().map(|p| p.id).collect();
    assert_eq!(unique_ids.len(), 204, "all 204 Rosetta IDs must be unique");

    let tel = run_family_multirate_stress("Unit10_Family9_Vocals", FAMILY_9_PRIORS, 44_100, 0.44)?;
    assert_eq!(tel.roundtrips, 18);
    assert_eq!(tel.outgest_renders, 18 * STRESS_OUTGEST_RATES.len());

    // SCV2 binary decoder torture: truncated prefixes, bad magic, bad schema, varint overflow,
    // duration_ticks > MAX_SCVEC_DURATION_TICKS, and NaN/Inf payloads.
    let vocal = &FAMILY_9_PRIORS[14]; // modern_studio_modal_lead_vocal
    let (probe, _) = synthesize_physical_probe(vocal, 48_000, 0.25, 1001);
    let valid_doc = ingest_with_rosetta_prior(&probe, 48_000, vocal);
    let valid_bytes = valid_doc.encode_binary();
    let decoded = ScvecDocumentV2::decode_binary(&valid_bytes)
        .map_err(|e| format!("valid SCV2 decode failed: {e}"))?;
    assert_eq!(
        decoded.receipt.duration_ticks,
        valid_doc.receipt.duration_ticks
    );

    // Every truncated prefix must return Err without panic
    for cut in [
        0_usize,
        1,
        3,
        4,
        5,
        6,
        12,
        valid_bytes.len() / 2,
        valid_bytes.len() - 1,
    ] {
        assert!(
            ScvecDocumentV2::decode_binary(&valid_bytes[..cut]).is_err(),
            "truncated prefix cut={cut} must fail decode"
        );
    }
    // Bad magic
    let mut bad_magic = valid_bytes.clone();
    bad_magic[0..4].copy_from_slice(b"BAD!");
    assert_ne!(&bad_magic[0..4], &SCVEC_MAGIC);
    assert!(ScvecDocumentV2::decode_binary(&bad_magic).is_err());

    // Bad schema version
    let mut bad_ver = valid_bytes.clone();
    bad_ver[4..6].copy_from_slice(&(SCVEC_SCHEMA_VERSION + 1).to_le_bytes());
    assert!(ScvecDocumentV2::decode_binary(&bad_ver).is_err());

    // 10-byte 0x80 varint continuation overflow probe
    let mut bad_varint = valid_bytes[..16].to_vec();
    bad_varint.extend_from_slice(&[0x80_u8; 16]);
    assert!(ScvecDocumentV2::decode_binary(&bad_varint).is_err());

    // duration_ticks = u64::MAX must be rejected by decode_binary
    let mut oom_doc = valid_doc.clone();
    oom_doc.receipt.duration_ticks = u64::MAX;
    let oom_bytes = oom_doc.encode_binary();
    assert!(ScvecDocumentV2::decode_binary(&oom_bytes).is_err());

    // duration_ticks = MAX_SCVEC_DURATION_TICKS + 1 must also be rejected
    let mut just_over = valid_doc.clone();
    just_over.receipt.duration_ticks = MAX_SCVEC_DURATION_TICKS.saturating_add(1);
    assert!(ScvecDocumentV2::decode_binary(&just_over.encode_binary()).is_err());

    // Ingest/outgest micro-buffer torture (0..511 samples) + NaN/±Inf poison inputs
    let mut nonfinite_out = 0_usize;
    let mut micro_checked = 0_usize;
    for len in [0_usize, 1, 2, 3, 15, 16, 17, 31, 32, 33, 511] {
        let sig: Vec<f64> = (0..len)
            .map(|i| 0.25 * (2.0 * std::f64::consts::PI * 220.0 * (i as f64) / 48_000.0).sin())
            .collect();
        let d = ingest_with_rosetta_prior(&sig, 48_000, vocal);
        let r = outgest_with_rosetta_prior(&d, 48_000, vocal);
        if !r.iter().all(|x| x.is_finite()) {
            nonfinite_out += 1;
        }
        micro_checked += 1;
    }
    let poison_cases: [&[f64]; 3] = [
        &[f64::NAN; 64],
        &[f64::INFINITY; 64],
        &[f64::NEG_INFINITY; 64],
    ];
    let mut poison_nonfinite = 0_usize;
    for case in poison_cases {
        let d = ingest_with_rosetta_prior(case, 48_000, vocal);
        let b = d.encode_binary();
        let round = ScvecDocumentV2::decode_binary(&b);
        if let Ok(rd) = round {
            let out = outgest_with_rosetta_prior(&rd, 48_000, vocal);
            if !out.iter().all(|x| x.is_finite()) {
                poison_nonfinite += 1;
            }
        }
    }

    // Inject non-finite float bytes into a valid SCV2 payload at 8-byte strides
    let mut nan_decode_accepted = 0_usize;
    let mut nan_outgest_nonfinite = 0_usize;
    for off in (16..valid_bytes.len().saturating_sub(8)).step_by(8) {
        let mut mut_b = valid_bytes.clone();
        mut_b[off..off + 8].copy_from_slice(&f64::NAN.to_le_bytes());
        if let Ok(md) = ScvecDocumentV2::decode_binary(&mut_b) {
            nan_decode_accepted += 1;
            let o = outgest_with_rosetta_prior(&md, 48_000, vocal);
            if !o.iter().all(|x| x.is_finite()) {
                nan_outgest_nonfinite += 1;
            }
        }
    }

    println!(
        "TELEMETRY [Unit10_SCV2_Torture]: total_unique_priors=204 micro_checked={} micro_nonfinite={} poison_nonfinite={} nan_decode_accepted={} nan_outgest_nonfinite={}",
        micro_checked, nonfinite_out, poison_nonfinite, nan_decode_accepted, nan_outgest_nonfinite
    );
    assert_eq!(nonfinite_out, 0, "micro-buffers must stay strictly finite");
    assert_eq!(
        poison_nonfinite, 0,
        "NaN/Inf ingest->SCV2->outgest must stay finite"
    );
    assert_eq!(
        nan_outgest_nonfinite, 0,
        "mutated NaN SCV2 payload outgest must stay finite"
    );
    Ok(())
}

// Tier 5 — Deterministic Elastic Multi-Rate Seeded Soak Round (explicit `--ignored` invocation)
const TIER5_RATES_HZ: &[u32] = &[
    8_000, 11_025, 16_000, 22_050, 32_000, 44_100, 47_999, 48_000, 88_200, 96_000, 176_400,
    192_000, 384_000,
];

#[test]
#[ignore]
fn tier5_elastic_multirate_seeded_soak() -> Result<(), String> {
    use spectracraft_causal_lab::real_recording_acoustic_guard_and_healer::{
        PassiveSoundboardBodyCoupler, RealRecordingWassersteinHealer, SoundboardCouplerConfig,
    };
    use spectracraft_causal_lab::scvec_v2_engine::ScvecDocumentV2;

    let round: u64 = std::env::var("HELIUM_SOAK_ROUND")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let batch_size: usize = std::env::var("HELIUM_SOAK_BATCH_SIZE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(68)
        .clamp(8, 204);
    let seed_base = 0x5EC7_2AC0_0000_u64.wrapping_add(round.wrapping_mul(10_007));
    let mut rng = XorShift64::new(seed_base);
    let next_unit =
        |r: &mut XorShift64| -> f64 { ((r.next_u64() >> 11) as f64) / ((1_u64 << 53) as f64) };
    let all = all_204_priors();
    assert_eq!(all.len(), 204);

    let mut roundtrips = 0_usize;
    let mut renders = 0_usize;
    let mut mirror_passed = 0_usize;
    let mut mirror_rejected = 0_usize;
    let mut healer_cases = 0_usize;
    let mut coupler_energy_rises = 0_usize;
    let mut bitflip_decoded = 0_usize;
    let mut bitflip_nonfinite = 0_usize;
    let mut subnormals = 0_usize;
    let mut max_peak = 0.0_f64;

    let start_idx = ((round.wrapping_sub(1) as usize) * batch_size) % 204;
    for k in 0..batch_size {
        let prior = all[(start_idx + k) % 204];
        let ingest_rate = TIER5_RATES_HZ[((rng.next_u64() as usize) % 4) + 5]; // 44.1..88.2 kHz incl 47_999
        let dur_s = 0.28 + 0.16 * next_unit(&mut rng);
        let (mut probe, f0) = synthesize_physical_probe(prior, ingest_rate, dur_s, rng.next_u64());
        // Apply gentle pitch-glide/AM modulation + non-multiple-of-16 length remainder
        let rem = (rng.next_u64() % 16) as usize;
        let target_len = (probe.len() / 16) * 16 + rem;
        probe.truncate(target_len.max(64));
        let n_len = probe.len();
        for (i, s) in probe.iter_mut().enumerate() {
            let u = (i as f64) / (n_len.max(1) as f64);
            *s *= 0.85 + 0.15 * (2.0 * std::f64::consts::PI * 5.2 * u).sin();
        }

        let doc = ingest_with_rosetta_prior(&probe, ingest_rate, prior);
        let bytes = doc.encode_binary();
        let decoded = ScvecDocumentV2::decode_binary(&bytes)
            .map_err(|e| format!("Tier5 round={round} decode failed for {}: {e}", prior.id))?;
        roundtrips += 1;

        // Render across 4 rotating rates including prime 47_999 Hz & extremes
        let rot = (round as usize + k) % TIER5_RATES_HZ.len();
        let sample_rates = [
            TIER5_RATES_HZ[rot],
            TIER5_RATES_HZ[(rot + 3) % TIER5_RATES_HZ.len()],
            TIER5_RATES_HZ[6], // 47_999 Hz prime rate
            48_000,
        ];
        for &fs in &sample_rates {
            let out = outgest_with_rosetta_prior(&decoded, fs, prior);
            assert!(
                out.iter().all(|x| x.is_finite()),
                "non-finite Tier5 outgest {}@{fs}",
                prior.id
            );
            subnormals += out.iter().filter(|x| x.is_subnormal()).count();
            for &x in &out {
                max_peak = max_peak.max(x.abs());
            }
            if fs == 48_000 {
                let verdict =
                    audit_outgest_with_rosetta_receipt(&out, 48_000, &decoded.receipt, prior, f0);
                if matches!(
                    verdict,
                    RosettaMirrorVerdict::PassedCleanPerceptualParity { .. }
                ) {
                    mirror_passed += 1;
                } else {
                    mirror_rejected += 1;
                }
            }
            renders += 1;
        }

        // Scale/polarity invariant check on 1st 16 items per round: coupler + 18-48 ms dropout heal
        if k < 16 {
            let fs = 44_100_u32;
            let gap_ms = 18.0 + 30.0 * next_unit(&mut rng);
            let gap_len = ((gap_ms * 0.001 * f64::from(fs)).round() as usize).max(64);
            let heal_sig = synthesize_physical_probe(prior, fs, 0.36, rng.next_u64()).0;
            if heal_sig.len() > gap_len + 128 {
                let gs = heal_sig.len() / 2 - gap_len / 2;
                let ge = gs + gap_len;
                let mut dmg = heal_sig.clone();
                for s in &mut dmg[gs..ge] {
                    *s = 0.0;
                }
                let healer = RealRecordingWassersteinHealer::new(1024, fs);
                let (healed, _tel) = healer.heal_mid_bend_dropout(&dmg, gs, ge);
                assert!(healed.iter().all(|x| x.is_finite()));
                for i in 0..healed.len() {
                    if i < gs || i >= ge {
                        assert_eq!(healed[i], dmg[i], "Tier5 healer exterior mutated");
                    }
                }
                let mut coupler = PassiveSoundboardBodyCoupler::new(SoundboardCouplerConfig {
                    sample_rate: fs,
                    wet_body_blend: 0.14,
                    dry_headroom_trim: 0.04,
                });
                let coupled = coupler.process_real_buffer(&healed);
                assert!(coupled.iter().all(|x| x.is_finite()));
                let mut e_prev = coupler.stored_energy_joules();
                for _ in 0..512 {
                    let _ = coupler.step_unforced_body_only();
                    let e_now = coupler.stored_energy_joules();
                    if e_now - e_prev > 1.0e-12 {
                        coupler_energy_rises += 1;
                    }
                    e_prev = e_now;
                }
                healer_cases += 1;
            }
        }

        // Single-byte SCV2 bit-flip fuzzing on 1st item (256 flips)
        if k == 0 && !bytes.is_empty() {
            for flip in 0..256_usize {
                let mut mut_b = bytes.clone();
                let pos = (rng.next_u64() as usize) % mut_b.len();
                let mask = 1_u8 << (flip % 8);
                mut_b[pos] ^= mask;
                if let Ok(md) = ScvecDocumentV2::decode_binary(&mut_b) {
                    bitflip_decoded += 1;
                    if md.receipt.duration_ticks <= 2 * 56_448_000 {
                        let o = outgest_with_rosetta_prior(&md, 16_000, prior);
                        if !o.iter().all(|x| x.is_finite()) {
                            bitflip_nonfinite += 1;
                        }
                    }
                }
            }
        }
    }

    println!(
        "TELEMETRY [Tier5_Round_{round:02}]: seed=0x{seed_base:016x} batch={batch_size} roundtrips={roundtrips} renders={renders} mirror_pass={mirror_passed} mirror_reject={mirror_rejected} healer={healer_cases} coupler_rises={coupler_energy_rises} bitflip_dec={bitflip_decoded} bitflip_nf={bitflip_nonfinite} max_peak={max_peak:.4} subnormals={subnormals}"
    );
    assert_eq!(subnormals, 0, "Tier5 emitted subnormals");
    assert_eq!(coupler_energy_rises, 0, "Tier5 coupler gained energy");
    assert_eq!(
        bitflip_nonfinite, 0,
        "Tier5 bitflip produced non-finite outgest"
    );
    Ok(())
}

// Keep unused-import lints happy if any family constant is moved.
#[allow(dead_code)]
fn _keep_ratio_slices_referenced() -> usize {
    HAMMOND_DRAWBAR_MODES.len()
}
