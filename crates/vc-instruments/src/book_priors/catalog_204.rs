// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Bank-switched Rosetta Stone routing spine (`ThinRoutingSpine`).
//!
//! Stitches the nine isolated per-family cartridges under `catalog_banks/` at compile time into
//! Bank-0 `CATALOG_204` (`RSB2` IEEE `CRC-32` `0x963BDB25` & `VCS1MSB1` `0..204` wire lock) while
//! exposing `O(1)` per-family slice access (`family_bank_slice`) and `Bank 1..=254` expansion
//! addressing (`BankedPriorAddress`, `encode_banked_wire_u16`, `decode_banked_wire_u16`).

#[path = "catalog_banks/mod.rs"]
pub mod catalog_banks;

use super::{InstrumentBookPrior, InstrumentFamily};
pub use catalog_banks::{EXPANSION_CARTRIDGE_BANKS, FAMILY_CARTRIDGE_SLICES};

/// Bank-switched instrument coordinate (`bank_id == 0` for canonical `0..204`, `1..=254` for R&D expansion banks).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BankedPriorAddress {
    pub bank_id: u8,
    pub slot: u16,
}

const fn assemble_canonical_204() -> [InstrumentBookPrior; 204] {
    let mut table = [catalog_banks::pianos::PIANO_BANK[0]; 204];
    let slices: [&[InstrumentBookPrior]; 9] = [
        &catalog_banks::pianos::PIANO_BANK,
        &catalog_banks::electromechanical_keys::ELECTROMECH_KEY_BANK,
        &catalog_banks::bowed_strings::BOWED_STRING_BANK,
        &catalog_banks::acoustic_plucked_strings::PLUCKED_STRING_BANK,
        &catalog_banks::electric_strings::ELECTRIC_STRING_BANK,
        &catalog_banks::woodwinds::WOODWIND_BANK,
        &catalog_banks::brass::BRASS_BANK,
        &catalog_banks::percussion::PERCUSSION_BANK,
        &catalog_banks::vocals::VOCAL_BANK,
    ];
    let mut out_idx = 0;
    let mut bank_i = 0;
    while bank_i < 9 {
        let s = slices[bank_i];
        let mut item_i = 0;
        while item_i < s.len() {
            table[out_idx] = s[item_i];
            out_idx += 1;
            item_i += 1;
        }
        bank_i += 1;
    }
    assert!(out_idx == 204);
    table
}

/// Complete Bank-0 base ROM catalog of 204 selectable instruments and vocal archetypes.
#[allow(clippy::large_const_arrays)]
pub const CATALOG_204: [InstrumentBookPrior; 204] = assemble_canonical_204();

/// Returns the isolated static cartridge slice for `family` in `O(1)` without scanning sibling banks.
#[inline]
pub const fn family_bank_slice(family: InstrumentFamily) -> &'static [InstrumentBookPrior] {
    match family {
        InstrumentFamily::GrandAndUprightPianos => &catalog_banks::pianos::PIANO_BANK,
        InstrumentFamily::ElectromechanicalAndPipeKeys => {
            &catalog_banks::electromechanical_keys::ELECTROMECH_KEY_BANK
        }
        InstrumentFamily::BowedStrings => &catalog_banks::bowed_strings::BOWED_STRING_BANK,
        InstrumentFamily::AcousticAndWorldPluckedStrings => {
            &catalog_banks::acoustic_plucked_strings::PLUCKED_STRING_BANK
        }
        InstrumentFamily::ElectricGuitarsAndBasses => {
            &catalog_banks::electric_strings::ELECTRIC_STRING_BANK
        }
        InstrumentFamily::WoodwindsAndFreeReeds => &catalog_banks::woodwinds::WOODWIND_BANK,
        InstrumentFamily::BrassInstruments => &catalog_banks::brass::BRASS_BANK,
        InstrumentFamily::TunedAndAcousticPercussion => &catalog_banks::percussion::PERCUSSION_BANK,
        InstrumentFamily::HumanVocalArchetypes => &catalog_banks::vocals::VOCAL_BANK,
    }
}

/// Resolves any `BankedPriorAddress` across Bank-0 (`0..204`) or `EXPANSION_CARTRIDGE_BANKS`.
pub fn resolve_banked_prior(addr: BankedPriorAddress) -> Option<&'static InstrumentBookPrior> {
    if addr.bank_id == 0 {
        return CATALOG_204.get(usize::from(addr.slot));
    }
    for &(bid, _fam, slice) in EXPANSION_CARTRIDGE_BANKS {
        if bid == addr.bank_id {
            return slice.get(usize::from(addr.slot));
        }
    }
    None
}

/// Locates a prior's `BankedPriorAddress` by canonical snake_case `id` across Bank-0 and expansion banks.
pub fn lookup_banked_address_by_id(instrument_id: &str) -> Option<BankedPriorAddress> {
    if let Some(idx) = CATALOG_204.iter().position(|p| p.id == instrument_id) {
        let slot = u16::try_from(idx).ok()?;
        return Some(BankedPriorAddress { bank_id: 0, slot });
    }
    for &(bid, _fam, slice) in EXPANSION_CARTRIDGE_BANKS {
        if bid != 0 && bid < 0xFF {
            if let Some(idx) = slice.iter().position(|p| p.id == instrument_id) {
                if let Ok(slot) = u16::try_from(idx) {
                    if slot <= 0x00FF {
                        return Some(BankedPriorAddress { bank_id: bid, slot });
                    }
                }
            }
        }
    }
    None
}

/// Encodes a `BankedPriorAddress` into a backward-compatible `VCS1MSB1` `u16` wire token
/// (`0..204` for Bank-0, `(bank_id << 8) | (slot & 0xFF)` for Bank `1..=254`, `0xFFFF` reserved unbound).
pub const fn encode_banked_wire_u16(addr: BankedPriorAddress) -> u16 {
    if addr.bank_id == 0 {
        if addr.slot < 204 {
            addr.slot
        } else {
            0xFFFF
        }
    } else if addr.bank_id < 0xFF && addr.slot <= 0x00FF {
        ((addr.bank_id as u16) << 8) | addr.slot
    } else {
        0xFFFF
    }
}

/// Decodes a `VCS1MSB1` `u16` wire token back into a `BankedPriorAddress` (`None` if `0xFFFF` or unmapped).
pub fn decode_banked_wire_u16(wire_u16: u16) -> Option<BankedPriorAddress> {
    if wire_u16 == 0xFFFF {
        return None;
    }
    if wire_u16 < 256 {
        let addr = BankedPriorAddress {
            bank_id: 0,
            slot: wire_u16,
        };
        resolve_banked_prior(addr)?;
        Some(addr)
    } else {
        let bank_id = (wire_u16 >> 8) as u8;
        let slot = wire_u16 & 0x00FF;
        let addr = BankedPriorAddress { bank_id, slot };
        resolve_banked_prior(addr)?;
        Some(addr)
    }
}

#[cfg(test)]
mod tests {
    use crate::book_priors::*;

    #[test]
    fn unified_catalog_has_204_unique_entries_across_nine_families() {
        assert_eq!(all_book_priors().len(), 204);
        let families = [
            InstrumentFamily::GrandAndUprightPianos,
            InstrumentFamily::ElectromechanicalAndPipeKeys,
            InstrumentFamily::BowedStrings,
            InstrumentFamily::AcousticAndWorldPluckedStrings,
            InstrumentFamily::ElectricGuitarsAndBasses,
            InstrumentFamily::WoodwindsAndFreeReeds,
            InstrumentFamily::BrassInstruments,
            InstrumentFamily::TunedAndAcousticPercussion,
            InstrumentFamily::HumanVocalArchetypes,
        ];
        let mut sum = 0_usize;
        for fam in families {
            let bucket = book_priors_by_family(fam);
            assert!(bucket.len() >= 18);
            sum += bucket.len();
        }
        assert_eq!(sum, 204);

        for (i, entry) in all_book_priors().iter().enumerate() {
            assert!(entry.f0_range_hz.0 > 10.0);
            assert!(entry.f0_range_hz.1 > entry.f0_range_hz.0);
            assert!(entry.characteristic_cutoff_or_peak_hz >= 350.0);
            assert!(entry.pitch_or_tuning_tolerance_cents > 0.0);
            assert!(!entry.modal_or_formant_hz.is_empty());
            assert!(!entry.overtone_ratios.is_empty());
            for later in all_book_priors().iter().skip(i + 1) {
                assert_ne!(entry.id, later.id);
            }
        }
    }

    #[test]
    fn unified_solvers_and_legacy_bridge_couple_cleanly_to_catalog_204() {
        let fazioli =
            PianoScaleParameters::for_model(PianoModelPreset::FazioliF308FourPedalConcert);
        let steinway_b = PianoScaleParameters::for_model(PianoModelPreset::SteinwayModelB211Uiowa);
        let spinet = PianoScaleParameters::for_model(PianoModelPreset::FeltRailMutedSpinetUpright);
        let bluethner =
            PianoScaleParameters::for_model(PianoModelPreset::BluethnerModel1Aliquot280);
        assert!(fazioli.predicted_inharmonicity_b(36) < steinway_b.predicted_inharmonicity_b(36));
        assert!(steinway_b.predicted_inharmonicity_b(36) < spinet.predicted_inharmonicity_b(36));
        assert_eq!(bluethner.total_strings_for_key(72), 4);

        let noisy_e4 = [
            (1, 331.70, 0.0),
            (2, 660.45, -5.0),
            (3, 990.80, -6.2),
            (4, 1321.50, -8.1),
            (5, 1652.80, -18.0),
        ];
        let (f0_e4, cents_e4, b_e4) =
            estimate_book_guided_piano_f0_and_b(64, &steinway_b, &noisy_e4);
        assert!((-6.0..=4.5).contains(&cents_e4));
        assert!((f0_e4 - 330.0).abs() < 1.5);
        assert!((0.000_25..=0.000_90).contains(&b_e4));

        let c4_note = lookup_piano_note_for_model(60, PianoModelPreset::SteinwayModelD274);
        let mut dry_buf = vec![0.0_f64; 11025];
        render_piano_dry_strings(&c4_note, &steinway_b, 0.85, 0.15, 44100.0, &mut dry_buf);
        assert!(dry_buf.last().copied().unwrap_or(1.0).abs() < 1e-6);

        let v_bounds = VocalBookBounds::default();
        let v_obs = VocalFrameObservation {
            f0_hz: 587.33,
            neutral_f1_hz: 500.0,
            estimated_spl_db: 90.0,
            measured_tilt_db_per_oct: -8.0,
            singers_band_rel_db: -7.5,
            vibrato_rate_hz: Some(12.0),
            vibrato_extent_cents: Some(240.0),
        };
        let v_state = estimate_book_guided_vocal_state(
            &v_bounds,
            VocalRegisterStyle::ContemporaryBelt,
            0.55,
            &v_obs,
        );
        assert!(v_state.target_f1_hz > 1000.0);
        assert!((5.2..=6.8).contains(&v_state.vibrato_rate_hz));

        if let Some(soprano) = lookup_book_prior("coloratura_queen_of_night_soprano") {
            let v_targets = compute_rebody_vector_targets(soprano, 880.0, 0.85);
            assert!(v_targets.warmth_foundation_hz >= 880.0);
        } else {
            panic!("missing coloratura_queen_of_night_soprano");
        }

        if let Some(tabla) = bridge_legacy_studio_source("tabla") {
            assert_eq!(tabla.id, "delhi_syahi_harmonic_dayan_tabla");
            assert_eq!(
                predict_partial_frequencies_hz(tabla, 200.0),
                vec![200.0, 400.0, 600.0, 800.0, 1000.0]
            );
        } else {
            panic!("legacy bridge failed on tabla");
        }
        assert!(bridge_legacy_studio_source("unknown_source").is_none());
        assert_eq!(
            bridge_legacy_studio_source("keyboards_&_free_reed_electric_piano__rhodes___tine_amp_")
                .map(|p| p.id),
            Some("fender_rhodes_mark_i_stage_73")
        );
        assert_eq!(
            bridge_legacy_studio_source("keyboards_&_free_reed_electric_piano__wurlitzer_reed_")
                .map(|p| p.id),
            Some("wurlitzer_200a_reed_ep")
        );
        assert_eq!(
            bridge_legacy_studio_source("winds___woodwinds_english_horn__cor_anglais_")
                .map(|p| p.id),
            Some("loree_pear_bulb_english_horn")
        );
        assert_eq!(
            bridge_legacy_studio_source("winds___woodwinds_bass_clarinet").map(|p| p.id),
            Some("buffet_prestige_low_c_bass_clarinet")
        );
        assert_eq!(
            bridge_legacy_studio_source("winds___woodwinds_alto_saxophone").map(|p| p.id),
            Some("selmer_mark_vi_alto_saxophone")
        );
        assert_eq!(
            bridge_legacy_studio_source("strings___plucked_&_fretted_concert_pedal_harp")
                .map(|p| p.id),
            Some("lyon_healy_style23_concert_pedal_harp")
        );
        assert_eq!(
            bridge_legacy_studio_source("hofner_violin_bass").map(|p| p.id),
            Some("hofner_500_1_hollow_violin_bass")
        );
        assert_eq!(
            bridge_legacy_studio_source("yamaha_electric_grand").map(|p| p.id),
            Some("yamaha_cp80_electric_grand")
        );

        let nan_piano = [
            (1, 330.0, f64::NAN),
            (2, 660.0, -5.0),
            (3, 990.0, -6.0),
            (4, 1320.0, -7.0),
        ];
        let (f0_nan, c_nan, b_nan) =
            estimate_book_guided_piano_f0_and_b(64, &steinway_b, &nan_piano);
        assert!(f0_nan.is_finite() && c_nan.is_finite() && b_nan.is_finite());

        let mut zero_sr_buf = [1.0_f64; 16];
        render_piano_dry_strings(&c4_note, &steinway_b, f64::NAN, 0.1, 0.0, &mut zero_sr_buf);
        assert!(zero_sr_buf.iter().all(|&s| s == 0.0));

        let nan_vocal_obs = VocalFrameObservation {
            f0_hz: f64::NAN,
            neutral_f1_hz: f64::NAN,
            estimated_spl_db: f64::NAN,
            measured_tilt_db_per_oct: f64::NAN,
            singers_band_rel_db: f64::NAN,
            vibrato_rate_hz: Some(f64::NAN),
            vibrato_extent_cents: Some(f64::NAN),
        };
        let nan_vs = estimate_book_guided_vocal_state(
            &v_bounds,
            VocalRegisterStyle::StudioModal,
            f64::NAN,
            &nan_vocal_obs,
        );
        assert!(
            nan_vs.f0_hz.is_finite()
                && nan_vs.lf_rd.is_finite()
                && nan_vs.target_f1_hz.is_finite()
                && nan_vs.singers_formant_target_db.is_finite()
        );
        if let Some(piano) = lookup_book_prior("steinway_model_b_211_uiowa") {
            let t = compute_rebody_vector_targets(piano, f64::NAN, f64::NAN);
            assert!(
                t.warmth_foundation_hz.is_finite() && t.dynamic_upper_tilt_boost_db.is_finite()
            );
        }
        assert!(electric_pickup_rlc_response_db(3200.0, 3200.0, f64::NAN).is_finite());
        assert!(electric_pickup_rlc_response_db(3200.0, 3200.0, 1.6) > 3.5);
        assert!((topfer_organ_pipe_diameter_ratio(f64::NAN) - 1.0).abs() < 1e-12);
        assert!((topfer_organ_pipe_diameter_ratio(16.0) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn all_204_priors_satisfy_monotonic_frequency_and_decay_invariants() {
        for prior in all_book_priors() {
            assert!(
                prior.f0_range_hz.0.is_finite()
                    && prior.f0_range_hz.1.is_finite()
                    && 0.0 < prior.f0_range_hz.0
                    && prior.f0_range_hz.0 < prior.f0_range_hz.1,
                "invalid f0_range_hz on {}",
                prior.id
            );
            assert!(
                !prior.overtone_ratios.is_empty(),
                "empty overtone_ratios on {}",
                prior.id
            );
            for (idx, &r) in prior.overtone_ratios.iter().enumerate() {
                assert!(
                    r.is_finite() && r > 0.0,
                    "non-positive overtone ratio on {}",
                    prior.id
                );
                if idx > 0 {
                    assert!(
                        r > prior.overtone_ratios[idx - 1],
                        "non-ascending overtone_ratios on {}",
                        prior.id
                    );
                }
            }
            assert!(
                !prior.modal_or_formant_hz.is_empty(),
                "empty modal_or_formant_hz on {}",
                prior.id
            );
            for (idx, &m) in prior.modal_or_formant_hz.iter().enumerate() {
                assert!(
                    m.is_finite() && m > 0.0,
                    "non-positive modal_or_formant_hz on {}",
                    prior.id
                );
                if idx > 0 {
                    assert!(
                        m > prior.modal_or_formant_hz[idx - 1],
                        "non-ascending modal_or_formant_hz on {}",
                        prior.id
                    );
                }
            }
            let (df, ds) = prior.decay_fast_slow_db_per_s;
            assert!(
                df.is_finite() && ds.is_finite() && ds > 0.0 && (df == 0.0 || df >= ds),
                "invalid decay_fast_slow_db_per_s ({df}, {ds}) on {}",
                prior.id
            );
            assert!(
                prior.characteristic_cutoff_or_peak_hz.is_finite()
                    && prior.characteristic_cutoff_or_peak_hz > 0.0
                    && prior.loaded_q_or_brassiness.is_finite()
                    && prior.loaded_q_or_brassiness > 0.0
                    && prior.dynamic_bloom_db_per_oct.is_finite()
                    && prior.pitch_or_tuning_tolerance_cents.is_finite()
                    && prior.pitch_or_tuning_tolerance_cents > 0.0,
                "invalid scalar invariants on {}",
                prior.id
            );
        }
    }

    #[test]
    fn all_138_legacy_studio_catalog_sources_bridge_accurately_without_collisions() {
        let sources = crate::studio_catalog::source_catalog();
        assert_eq!(sources.len(), 138);

        let mut neutral_indices = Vec::new();
        for (idx, src) in sources.iter().enumerate() {
            let rig = crate::studio_catalog::StudioRig {
                source_index: idx,
                ..crate::studio_catalog::StudioRig::default()
            };
            let resolved = resolve_stage1_prior_for_rig(None, &rig, &sources);
            match resolved {
                None => neutral_indices.push(idx),
                Some(prior) => {
                    // Verify specific notorious collision cases stay in their true physical families.
                    if src.id.contains("piano_accordion") {
                        assert_eq!(prior.id, "concert_free_reed_accordion");
                    } else if src.id.contains("flugelhorn") {
                        assert_eq!(prior.id, "couesnon_monopole_conical_flugelhorn");
                    } else if src.id.contains("baritone_horn") {
                        assert_eq!(prior.id, "besson_sovereign_be967_euphonium");
                    } else if src.id.contains("countertenor") {
                        assert_eq!(prior.id, "baroque_falsetto_countertenor");
                    } else if src.id.contains("mezzo_soprano") {
                        assert_eq!(prior.id, "operatic_warm_mezzo_soprano");
                    } else if src.id.contains("coloratura") {
                        assert_eq!(prior.id, "coloratura_queen_of_night_soprano");
                    } else if src.id.contains("guitar_combo")
                        || src.id.contains("guitar_cab")
                        || src.id.contains("bass_combo")
                        || src.id.contains("bass_cabinet")
                    {
                        assert_eq!(prior.family, InstrumentFamily::ElectricGuitarsAndBasses);
                    } else if src.id.contains("viola_da_gamba") {
                        assert_eq!(prior.id, "seven_string_bass_viola_da_gamba");
                    } else if src.id.contains("pan_flute") {
                        assert_eq!(prior.id, "andean_closed_bamboo_siku_panpipe");
                    } else if src.id.contains("vibraphone") {
                        assert_eq!(prior.id, "motorized_aluminum_jazz_vibraphone");
                    } else if src.id.contains("tubular_bells") {
                        assert_eq!(prior.id, "deagan_orchestral_brass_tubular_chimes");
                    } else if src.id.contains("celesta") {
                        assert_eq!(prior.id, "mustel_concert_celesta");
                    }
                }
            }
        }
        // Exactly index 0 (Unknown), index 77 (Full Overhead Drum Kit), and indices 133..=137
        // (multi-performer vocal/string/combo ensembles) remain neutral (`None`); all 131 solo
        // instruments, amps, and vocal profiles bridge cleanly onto CATALOG_204.
        assert_eq!(neutral_indices, vec![0, 77, 133, 134, 135, 136, 137]);
    }

    #[test]
    fn public_solvers_resist_plus_minus_infinity_nan_zero_and_negative_inputs() {
        let bad_vals = [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            0.0,
            -1.0,
            -1.0e9,
            1.0e9,
        ];
        let v_bounds = VocalBookBounds::default();
        let steinway_b = PianoScaleParameters::default();
        let c4_note = lookup_piano_note_for_model(60, PianoModelPreset::SteinwayModelB211Uiowa);

        for prior in all_book_priors().iter().step_by(17) {
            for &bad in &bad_vals {
                let partials = predict_partial_frequencies_hz(prior, bad);
                assert!(!partials.is_empty());
                assert!(
                    partials.iter().all(|f| f.is_finite() && *f > 0.0),
                    "non-finite partial on {} for f0={bad}",
                    prior.id
                );
                let targets = compute_rebody_vector_targets(prior, bad, bad);
                assert!(
                    targets.expected_partials_hz.iter().all(|f| f.is_finite())
                        && targets.warmth_foundation_hz.is_finite()
                        && targets.presence_bridge_hill_hz.is_finite()
                        && targets.dynamic_upper_tilt_boost_db.is_finite()
                        && targets.capture_tail_decay_db_per_s.is_finite()
                );
            }
        }

        for &a in &bad_vals {
            assert!(flattop_window_weight(usize::MAX, 64).is_finite());
            assert!(v_bounds.lf_return_phase_ra(a).is_finite());
            assert!(v_bounds.lf_spectral_tilt_db_per_oct(a).is_finite());
            assert!(topfer_organ_pipe_diameter_ratio(a).is_finite());
            assert!(topfer_organ_pipe_diameter_ratio(a) > 0.0);
            for &b in &bad_vals {
                assert!(v_bounds.lf_return_corner_hz(a, b).is_finite());
                assert!(v_bounds
                    .target_f1_resonance_hz(VocalRegisterStyle::ClassicalSoprano, a, b)
                    .is_finite());
                assert!(electric_pickup_rlc_response_db(a, b, a).is_finite());
            }
            let extreme_obs = [
                (1, a, a),
                (2, 660.0, 1.0e300),
                (3, 990.0, -5.0),
                (4, 1320.0, -6.0),
                (5, 1650.0, -7.0),
            ];
            let (f0_e, c_e, b_e) =
                estimate_book_guided_piano_f0_and_b(64, &steinway_b, &extreme_obs);
            assert!(f0_e.is_finite() && c_e.is_finite() && b_e.is_finite());

            let mut dry_buf = [0.0_f64; 64];
            render_piano_dry_strings(&c4_note, &steinway_b, a, a, 48_000.0, &mut dry_buf);
            assert!(dry_buf.iter().all(|s| s.is_finite()));
        }
    }
}
