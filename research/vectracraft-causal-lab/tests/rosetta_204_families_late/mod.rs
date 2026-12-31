// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Units 06–10 (`FAMILY_5_PRIORS..FAMILY_9_PRIORS`), SCV2 binary decoder torture,
//! and Tier 5 elastic multi-rate seeded soak tests for `rosetta_204_multirate_stress`.

use super::*;

#[test]
fn unit06_family5_electric_multirate_stress() -> Result<(), String> {
    assert_eq!(STUDIO_RATES_FULL.len(), 12);
    assert_eq!(HAMMOND_DRAWBAR_MODES.len(), 9);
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

mod family8_percussion;
use family8_percussion::FAMILY_8_PRIORS;

mod family9_vocals_and_soak;
