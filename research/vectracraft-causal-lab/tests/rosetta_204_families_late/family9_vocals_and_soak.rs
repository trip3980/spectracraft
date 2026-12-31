// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit 10 (`FAMILY_9_PRIORS`, SCV2 torture) and Tier 5 elastic multi-rate seeded soak spoke.

use super::*;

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
    use std::collections::BTreeSet;
    use vectracraft_causal_lab::scvec_v2_engine::{
        ScvecDocumentV2, MAX_SCVEC_DURATION_TICKS, SCVEC_MAGIC, SCVEC_SCHEMA_VERSION,
    };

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
    use vectracraft_causal_lab::real_recording_acoustic_guard_and_healer::{
        PassiveSoundboardBodyCoupler, RealRecordingWassersteinHealer, SoundboardCouplerConfig,
    };
    use vectracraft_causal_lab::scvec_v2_engine::ScvecDocumentV2;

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
        let ingest_rate = TIER5_RATES_HZ[((rng.next_u64() as usize) % 4) + 5];
        let dur_s = 0.28 + 0.16 * next_unit(&mut rng);
        let (mut probe, f0) = synthesize_physical_probe(prior, ingest_rate, dur_s, rng.next_u64());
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

        let rot = (round as usize + k) % TIER5_RATES_HZ.len();
        let sample_rates = [
            TIER5_RATES_HZ[rot],
            TIER5_RATES_HZ[(rot + 3) % TIER5_RATES_HZ.len()],
            TIER5_RATES_HZ[6],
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
