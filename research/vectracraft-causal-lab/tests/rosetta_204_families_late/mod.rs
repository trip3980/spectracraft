// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Units 06–10 (`FAMILY_5_PRIORS..FAMILY_9_PRIORS`), SCV2 binary decoder torture,
//! and Tier 5 elastic multi-rate seeded soak tests for `rosetta_204_multirate_stress`.

use super::*;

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

#[allow(dead_code)]
fn _keep_ratio_slices_referenced() -> usize {
    HAMMOND_DRAWBAR_MODES.len()
}
