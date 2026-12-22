// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Single authoritative physical-instrument and vocal book-knowledge architecture for SpectraCraft.
//!
//! Architectural boundary going forward: `sc_instruments::book_priors` serves as the sole canonical
//! source of physical partial dispersion, scale inharmonicity, modal and formant frequencies,
//! electric pickup RLC transfer constants, and Law-23 Constructive Vector Re-Bodying targets across
//! 204 selectable instruments, specific maker models, pickup wirings, and vocal archetypes.
//! Meanwhile `studio_catalog` remains scoped to virtual room geometry, 972 microphones, and 32
//! surface materials, and `reference_profiles` remains legacy gentle tone-shaping slider hints.

pub mod catalog_204;
pub mod solvers;
pub mod studio_pipeline;

use serde::{Deserialize, Serialize};

pub use catalog_204::CATALOG_204;
pub use solvers::{
    compute_rebody_vector_targets, electric_pickup_rlc_response_db,
    estimate_book_guided_piano_f0_and_b, estimate_book_guided_vocal_state, flattop_window_weight,
    lookup_piano_note_for_model, predict_partial_frequencies_hz, render_piano_dry_strings,
    topfer_organ_pipe_diameter_ratio, IngestedVocalState, PianoModelPreset, PianoScaleParameters,
    SteinwayCalibratedNote, VocalBookBounds, VocalFrameObservation, VocalRegisterStyle,
    STEINWAY_B_UIOWA_ANCHORS,
};
pub use studio_pipeline::{
    analyze_way_in_decoloration, apply_character_macro_overlay, estimate_olson_proximity_excess_db,
    render_way_out_three_stage_studio, resolve_stage1_prior_for_rig, InputDecolorationGuard,
    ThreeStageRenderReport, ThreeStageSessionConfig,
};

/// Nine canonical musical families organizing all 204 selectable physical instrument models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InstrumentFamily {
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

/// Governing physical partial-dispersion law coupling catalog entries directly to `solvers.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum PhysicalDispersionLaw {
    /// Full 88/92/97-key two-asymptote Rigaud-Fletcher & Railsback piano scale model.
    ScaleMappedPiano(PianoModelPreset),
    /// Stiff-string Fletcher dispersion `f_k = k * f0 * sqrt(1 + B * k^2)` with midrange `B`.
    StiffStringFletcher(f64),
    /// Clamped-free Euler-Bernoulli tine, reed, or lamella (`1 : 6.2669 : 17.5475`).
    CantileverTineOrReed,
    /// Arch-undercut or free flexural bar (`1:4:10`, `1:3:6`, or `1:2.7565:5.4039`).
    UndercutArchBar,
    /// Free-free hollow orchestral chime tube (`81:121:169` modes 4-5-6 virtual strike pitch).
    FreeTubeVirtualPitch,
    /// Enclosed-kettle air-loaded membrane (`1 : 1.50 : 2.00 : 2.50` shifted Bessel modes).
    AirLoadedKettleMembrane,
    /// C. V. Raman concentric iron-paste syahi harmonic drumhead (`1 : 2 : 3 : 4 : 5`).
    SyahiHarmonicMembrane,
    /// Hammered concave steelpan or handpan oval shell facet (`1 : 2 : 3`).
    HammeredShellFacet,
    /// Cast-bronze carillon bell, tower bell, gong, or nonlinear cymbal shell (`0.5:1:1.2:1.5:2`).
    CarillonBellShell,
    /// Quarter-wave cylindrical closed reed or stopped pipe emphasizing odd modes (`1:3:5:7`).
    CylindricalClosedOdd,
    /// Conical bore, open flue pipe, bowed Helmholtz sawtooth, or synchronous tonewheel (`k * f0`).
    ConicalOrOpenHarmonic,
    /// Gunnar Fant LF glottal source (`nominal_rd`) paired with Miller-Titze vocal-tract register law.
    GlottalSourceFilterLf(f64, VocalRegisterStyle),
}

/// Scientific provenance tier distinguishing lab-measured icons from maker specs and family laws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProvenanceTier {
    MeasuredSpecimen,
    PublishedModelEngineering,
    FamilyAcousticEquation,
}

/// Canonical zero-allocation physical prior for one selectable instrument, model, or vocal archetype.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct InstrumentBookPrior {
    pub id: &'static str,
    pub display_name: &'static str,
    pub family: InstrumentFamily,
    pub dispersion: PhysicalDispersionLaw,
    pub provenance: ProvenanceTier,
    pub primary_citation: &'static str,
    pub f0_range_hz: (f64, f64),
    pub modal_or_formant_hz: &'static [f64],
    pub overtone_ratios: &'static [f64],
    pub characteristic_cutoff_or_peak_hz: f64,
    pub loaded_q_or_brassiness: f64,
    pub dynamic_bloom_db_per_oct: f64,
    pub decay_fast_slow_db_per_s: (f64, f64),
    pub pitch_or_tuning_tolerance_cents: f64,
    pub physical_law_summary: &'static str,
}

/// Law-23 Constructive Vector Re-Bodying and Law-24.2 Capture-Tail targets computed for a note frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RebodyVectorTargets {
    pub expected_partials_hz: [f64; 8],
    pub active_partial_count: usize,
    pub warmth_foundation_hz: f64,
    pub presence_bridge_hill_hz: f64,
    pub dynamic_upper_tilt_boost_db: f64,
    pub capture_tail_decay_db_per_s: f64,
}

/// Returns the complete compile-time slice of all 204 selectable physical instrument priors.
#[inline]
pub fn all_book_priors() -> &'static [InstrumentBookPrior] {
    &CATALOG_204
}

/// Looks up one canonical physical prior by stable snake_case identifier.
pub fn lookup_book_prior(id: &str) -> Option<&'static InstrumentBookPrior> {
    CATALOG_204.iter().find(|entry| entry.id == id)
}

/// Collects all selectable physical priors belonging to `family`.
pub fn book_priors_by_family(family: InstrumentFamily) -> Vec<&'static InstrumentBookPrior> {
    CATALOG_204
        .iter()
        .filter(|entry| entry.family == family)
        .collect()
}

/// Case-insensitive search across identifier, display title, and physical mechanism summary.
pub fn search_book_priors(query: &str) -> Vec<&'static InstrumentBookPrior> {
    let needle = query.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return CATALOG_204.iter().collect();
    }
    CATALOG_204
        .iter()
        .filter(|entry| {
            entry.id.contains(&needle)
                || entry.display_name.to_ascii_lowercase().contains(&needle)
                || entry
                    .physical_law_summary
                    .to_ascii_lowercase()
                    .contains(&needle)
        })
        .collect()
}

/// Deterministic bridge mapping legacy `studio_catalog` (`source-profiles-138.json`) or
/// `reference_profiles` identifiers onto the flagship physical benchmark in `CATALOG_204`
/// so older callers upgrade seamlessly without ambiguity.
pub fn bridge_legacy_studio_source(legacy_hint: &str) -> Option<&'static InstrumentBookPrior> {
    let h = legacy_hint.trim().to_ascii_lowercase();
    if h.is_empty() || h.contains("unknown") || h.contains("unspecified") {
        return None;
    }
    if let Some(exact) = lookup_book_prior(&h) {
        return Some(exact);
    }
    let mapped_id = if h.contains("rhodes") || h.contains("tine") {
        "fender_rhodes_mark_i_stage_73"
    } else if h.contains("wurlitzer") {
        "wurlitzer_200a_reed_ep"
    } else if h.contains("clavinet") {
        "hohner_clavinet_d6_ab"
    } else if h.contains("electric_grand") || h.contains("cp80") || h.contains("cp-80") {
        "yamaha_cp80_electric_grand"
    } else if h.contains("harpsichord") {
        "taskin_1769_double_harpsichord"
    } else if h.contains("hammond") || h.contains("tonewheel") {
        "hammond_b3_tonewheel_full"
    } else if h.contains("organ") {
        "schnitger_1693_st_jacobi_organ"
    } else if h.contains("piano") && h.contains("upright") {
        "yamaha_u3_studio_upright"
    } else if h.contains("pedal_harp") || h.contains("harp") && !h.contains("harpsichord") {
        "lyon_healy_style23_concert_pedal_harp"
    } else if h.contains("piano") || h.contains("grand") {
        "steinway_model_b_211_uiowa"
    } else if h.contains("violin_bass") || h.contains("hofner") {
        "hofner_500_1_hollow_violin_bass"
    } else if h.contains("electric_bass") || h.contains("bass_guitar") {
        "fender_precision_bass_62_split_coil"
    } else if h.contains("les_paul") || h.contains("humbucker") {
        "gibson_les_paul_1959_paf_bridge"
    } else if h.contains("telecaster") {
        "fender_telecaster_52_bridge_baseplate"
    } else if h.contains("electric_guitar") || h.contains("strat") {
        "fender_strat_vintage_neck_alnico5"
    } else if h.contains("classical_guitar") || h.contains("nylon") {
        "hauser_1937_segovia_classical"
    } else if h.contains("guitar") || h.contains("plucked") {
        "martin_d28_rosewood_dreadnought"
    } else if h.contains("cello") {
        "montagnana_cremonese_concert_cello"
    } else if h.contains("viola") {
        "stradivari_1690_medici_tenor_viola"
    } else if h.contains("double_bass") || h.contains("contrabass") || h.contains("upright_bass") {
        "orchestral_3_4_flatback_double_bass"
    } else if h.contains("violin") || h.contains("bowed") {
        "guarneri_1735_plowden_violin"
    } else if h.contains("bass_clarinet") {
        "buffet_prestige_low_c_bass_clarinet"
    } else if h.contains("clarinet") {
        "buffet_crampon_r13_bb_clarinet"
    } else if h.contains("alto_sax") {
        "selmer_mark_vi_alto_saxophone"
    } else if h.contains("sax") {
        "selmer_mark_vi_tenor_saxophone"
    } else if h.contains("english_horn") || h.contains("cor_anglais") {
        "loree_pear_bulb_english_horn"
    } else if h.contains("oboe") {
        "loree_royal_ak_conservatory_oboe"
    } else if h.contains("bassoon") {
        "heckel_german_system_bassoon"
    } else if h.contains("flute") || h.contains("woodwind") {
        "boehm_1847_unsw_pearl_concert_flute"
    } else if h.contains("trombone") {
        "conn_88h_rose_brass_tenor_trombone"
    } else if h.contains("horn") {
        "alexander_103_gold_brass_double_horn"
    } else if h.contains("euphonium") {
        "besson_sovereign_be967_euphonium"
    } else if h.contains("tuba") {
        "york_style_6_4_cc_contrabass_tuba"
    } else if h.contains("trumpet") || h.contains("brass") {
        "bach_stradivarius_180s37_bb_trumpet"
    } else if h.contains("marimba") || h.contains("vibraphone") {
        "concert_5octave_rosewood_marimba"
    } else if h.contains("timpani") {
        "dresden_copper_air_loaded_pedal_timpani"
    } else if h.contains("tabla") {
        "delhi_syahi_harmonic_dayan_tabla"
    } else if h.contains("bell") || h.contains("chime") {
        "hemony_1650_25sector_carillon_bell"
    } else if h.contains("soprano") {
        "lyric_mozart_soprano_voice"
    } else if h.contains("belt") {
        "broadway_contemporary_chest_belt"
    } else if h.contains("tenor") || h.contains("baritone") {
        "pavarotti_lyric_tenor_voice"
    } else if h.contains("voice") || h.contains("vocal") || h.contains("human") {
        "modern_studio_modal_lead_vocal"
    } else {
        return None;
    };
    lookup_book_prior(mapped_id)
}
