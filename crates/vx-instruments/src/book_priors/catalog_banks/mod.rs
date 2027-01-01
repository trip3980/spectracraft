// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Bank-switched Rosetta Stone per-family pure data cartridges (`<= 13 KiB` per bank)
//! plus `Bank 1..=254` open-ended R&D expansion bank socket.

use crate::book_priors::solvers::{PianoModelPreset, VocalRegisterStyle};
use crate::book_priors::{
    InstrumentBookPrior, InstrumentFamily, PhysicalDispersionLaw, ProvenanceTier,
};

pub(super) const HARMONIC_1_TO_8: &[f64] = &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
pub(super) const CLARINET_ODD_MODES: &[f64] = &[1.0, 3.0, 5.0, 7.0, 9.0, 11.0];
pub(super) const RHODES_CANTILEVER_MODES: &[f64] = &[1.0, 6.2669, 17.5475];
pub(super) const MARIMBA_ARCH_MODES: &[f64] = &[1.0, 4.0, 10.0];
pub(super) const XYLOPHONE_QUINT_MODES: &[f64] = &[1.0, 3.0, 6.0];
pub(super) const FREE_BAR_GLOCK_MODES: &[f64] = &[1.0, 2.7565, 5.4039, 8.933];
pub(super) const TUBULAR_CHIME_MODES: &[f64] = &[0.5, 1.0, 1.4938, 2.0864, 2.80];
pub(super) const TIMPANI_AIR_LOADED_MODES: &[f64] = &[1.0, 1.50, 2.00, 2.50, 3.00];
pub(super) const TABLA_SYAHI_MODES: &[f64] = &[1.0, 2.0, 3.0, 4.0, 5.0];
pub(super) const STEELPAN_FACET_MODES: &[f64] = &[1.0, 2.0, 3.0, 4.0];
pub(super) const HEMONY_CARILLON_MODES: &[f64] = &[0.5, 1.0, 1.2, 1.5, 2.0, 2.5];
pub(super) const HAMMOND_DRAWBAR_MODES: &[f64] = &[0.5, 1.0, 1.4983, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0];

macro_rules! prior {
    (
        $id:literal, $name:literal, $fam:ident, $disp:ident $( ( $($disp_arg:expr),* $(,)? ) )?, $prov:ident, $cit:literal,
        ($fmin:expr, $fmax:expr), $modes:expr, $ratios:ident, $cut:expr, $qb:expr, $bloom:expr,
        ($df:expr, $ds:expr), $tol:expr, $sum:literal
    ) => {
        InstrumentBookPrior {
            id: $id,
            display_name: $name,
            family: InstrumentFamily::$fam,
            dispersion: PhysicalDispersionLaw::$disp $( ( $($disp_arg),* ) )?,
            provenance: ProvenanceTier::$prov,
            primary_citation: $cit,
            f0_range_hz: ($fmin, $fmax),
            modal_or_formant_hz: $modes,
            overtone_ratios: $ratios,
            characteristic_cutoff_or_peak_hz: $cut,
            loaded_q_or_brassiness: $qb,
            dynamic_bloom_db_per_oct: $bloom,
            decay_fast_slow_db_per_s: ($df, $ds),
            pitch_or_tuning_tolerance_cents: $tol,
            physical_law_summary: $sum,
        }
    };
}

pub mod acoustic_plucked_strings;
pub mod bowed_strings;
pub mod brass;
pub mod electric_strings;
pub mod electromechanical_keys;
pub mod percussion;
pub mod pianos;
pub mod vocals;
pub mod woodwinds;

/// Nine frozen Bank-0 family slices in canonical `0..204` `RSB2` / `VCS1MSB1` wire order.
pub const FAMILY_CARTRIDGE_SLICES: [(InstrumentFamily, &[InstrumentBookPrior]); 9] = [
    (InstrumentFamily::GrandAndUprightPianos, &pianos::PIANO_BANK),
    (
        InstrumentFamily::ElectromechanicalAndPipeKeys,
        &electromechanical_keys::ELECTROMECH_KEY_BANK,
    ),
    (
        InstrumentFamily::BowedStrings,
        &bowed_strings::BOWED_STRING_BANK,
    ),
    (
        InstrumentFamily::AcousticAndWorldPluckedStrings,
        &acoustic_plucked_strings::PLUCKED_STRING_BANK,
    ),
    (
        InstrumentFamily::ElectricGuitarsAndBasses,
        &electric_strings::ELECTRIC_STRING_BANK,
    ),
    (
        InstrumentFamily::WoodwindsAndFreeReeds,
        &woodwinds::WOODWIND_BANK,
    ),
    (InstrumentFamily::BrassInstruments, &brass::BRASS_BANK),
    (
        InstrumentFamily::TunedAndAcousticPercussion,
        &percussion::PERCUSSION_BANK,
    ),
    (InstrumentFamily::HumanVocalArchetypes, &vocals::VOCAL_BANK),
];

/// Open-ended `Bank 1..=254` R&D expansion slot table (`(bank_id, family, slice)`).
/// Future R&D clusters mount here without mutating Bank-0 `0..204` indices or `0x963BDB25` CRC-32.
pub const EXPANSION_CARTRIDGE_BANKS: &[(u8, InstrumentFamily, &[InstrumentBookPrior])] = &[];
