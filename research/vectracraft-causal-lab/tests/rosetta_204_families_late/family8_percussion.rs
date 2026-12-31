// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit 09 (`FAMILY_8_PRIORS` — `TunedAndAcousticPercussion`, 24 specimens) multi-rate stress spoke.

use super::*;

// Unit 09 — Family 8: TunedAndAcousticPercussion (24 specimens, catalog_204.rs:212..235)
pub(super) const FAMILY_8_PRIORS: &[RosettaPriorView<'static>] = &[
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
