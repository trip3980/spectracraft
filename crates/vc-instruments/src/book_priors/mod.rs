// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Single authoritative physical-instrument and vocal book-knowledge architecture for VectraCraft.
//!
//! Architectural boundary going forward: `vc_instruments::book_priors` serves as the sole canonical
//! source of physical partial dispersion, scale inharmonicity, modal and formant frequencies,
//! electric pickup RLC transfer constants, and Law-23 Constructive Vector Re-Bodying targets across
//! 204 selectable instruments, specific maker models, pickup wirings, and vocal archetypes.
//! Meanwhile `studio_catalog` remains scoped to virtual room geometry, 972 microphones, and 32
//! surface materials, and `reference_profiles` remains legacy gentle tone-shaping slider hints.

pub mod catalog_204;
pub mod hdr_solid_pipeline;
pub mod rosetta_v2_contract;
pub mod solvers;
pub mod studio_pipeline;

use serde::{Deserialize, Serialize};

pub use catalog_204::{
    decode_banked_wire_u16, encode_banked_wire_u16, family_bank_slice, lookup_banked_address_by_id,
    resolve_banked_prior, BankedPriorAddress, CATALOG_204, EXPANSION_CARTRIDGE_BANKS,
    FAMILY_CARTRIDGE_SLICES,
};
pub use hdr_solid_pipeline::{
    davinci_intermediate_decode, davinci_intermediate_encode, hable_filmic_s_curve,
    peel_gabor_exposure_mono, sanitize_open_string_tuning_hz, solve_screened_biharmonic_1d,
    AcousticHdrSolidPipeline, CachedHdrVectorStems, HdrSolidGradingControls, HdrSolidTelemetry,
    PassiveMonoSympatheticBody, PeeledWaveAtom, RealtimeSliderParams, SoloVectorStem,
    VisualBloomColumn, VisualBloomEnvelopePyramid, VISUAL_BLOOM_COLUMNS,
};
pub use rosetta_v2_contract::{
    ExcitationRegime, NoiseCouplingLaw, PhysicalDispersionKind, RosettaAcousticContract,
    RosettaFamily, RosettaPriorView, RosettaSpecimenPrior, ROSETTA_SPECIMEN_CATALOG,
};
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
    catalog_204::lookup_banked_address_by_id(id).and_then(catalog_204::resolve_banked_prior)
}

/// Collects all selectable physical priors belonging to `family` via `O(1)` family bank selection.
pub fn book_priors_by_family(family: InstrumentFamily) -> Vec<&'static InstrumentBookPrior> {
    catalog_204::family_bank_slice(family).iter().collect()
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
/// `reference_profiles` identifiers onto the matching physical benchmark in `CATALOG_204`
/// so older callers upgrade seamlessly without cross-family substring collisions.
pub fn bridge_legacy_studio_source(legacy_hint: &str) -> Option<&'static InstrumentBookPrior> {
    let raw = legacy_hint.trim().to_ascii_lowercase();
    if raw.is_empty() {
        return None;
    }
    if let Some(exact) = lookup_book_prior(&raw) {
        return Some(exact);
    }
    // Collapse punctuation/whitespace runs into single `_` separators so both underscored IDs
    // and human-readable display names match identically.
    let mut h = String::with_capacity(raw.len());
    let mut prev_sep = true;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            h.push(ch);
            prev_sep = false;
        } else if !prev_sep {
            h.push('_');
            prev_sep = true;
        }
    }
    while h.ends_with('_') {
        h.pop();
    }
    if h.is_empty()
        || h.contains("unknown")
        || h.contains("unspecified")
        || h.contains("vocal_duo")
        || h.contains("a_cappella")
        || h.contains("quartet")
        || h.contains("choir")
        || h.contains("small_acoustic_combo")
        || h.contains("overhead_drum_kit")
    {
        return None;
    }
    if let Some(exact) = lookup_book_prior(&h) {
        return Some(exact);
    }

    let mapped_id = if h.contains("accordion") {
        "concert_free_reed_accordion"
    } else if h.contains("bandoneon") || h.contains("concertina") || h.contains("harmonica") {
        "argentine_rheinische_bandoneon"
    } else if h.contains("celesta") {
        "mustel_concert_celesta"
    } else if h.contains("rhodes") || h.contains("tine") {
        "fender_rhodes_mark_i_stage_73"
    } else if h.contains("wurlitzer") {
        "wurlitzer_200a_reed_ep"
    } else if h.contains("clavinet") {
        "hohner_clavinet_d6_ab"
    } else if h.contains("pianet") {
        "hohner_pianet_t"
    } else if h.contains("electric_grand") || h.contains("cp80") || h.contains("cp_80") {
        "yamaha_cp80_electric_grand"
    } else if h.contains("harpsichord") {
        "taskin_1769_double_harpsichord"
    } else if h.contains("clavichord") {
        "silbermann_1746_clavichord"
    } else if h.contains("virginal") {
        "italian_cypress_virginal"
    } else if h.contains("hammond") || h.contains("tonewheel") {
        "hammond_b3_tonewheel_full"
    } else if h.contains("organ") {
        "schnitger_1693_st_jacobi_organ"
    } else if h.contains("pedal_harp")
        || (h.contains("harp")
            && !h.contains("harpsichord")
            && !h.contains("nyckelharpa")
            && !h.contains("autoharp"))
    {
        "lyon_healy_style23_concert_pedal_harp"
    } else if h.contains("piano") && h.contains("upright") {
        "yamaha_u3_studio_upright"
    } else if h.contains("concert_grand") {
        "steinway_model_d_274"
    } else if h.contains("baby_grand") {
        "steinway_model_m_170"
    } else if h.contains("piano") || h.contains("fortepiano") || h.contains("grand") {
        "steinway_model_b_211_uiowa"
    } else if h.contains("piccolo_trumpet") {
        "schilke_p5_4_four_valve_piccolo_trumpet"
    } else if h.contains("english_horn") || h.contains("cor_anglais") {
        "loree_pear_bulb_english_horn"
    } else if h.contains("oboe") {
        "loree_royal_ak_conservatory_oboe"
    } else if h.contains("contrabassoon") {
        "heckel_sub_bb0_contrabassoon"
    } else if h.contains("bassoon") {
        "heckel_german_system_bassoon"
    } else if h.contains("bass_clarinet") {
        "buffet_prestige_low_c_bass_clarinet"
    } else if h.contains("a_clarinet") {
        "buffet_crampon_r13_a_clarinet"
    } else if h.contains("clarinet") {
        "buffet_crampon_r13_bb_clarinet"
    } else if h.contains("soprano_sax") {
        "selmer_sa80_soprano_saxophone"
    } else if h.contains("alto_sax") {
        "selmer_mark_vi_alto_saxophone"
    } else if h.contains("baritone_sax") {
        "selmer_low_a_baritone_saxophone"
    } else if h.contains("sax") {
        "selmer_mark_vi_tenor_saxophone"
    } else if h.contains("pan_flute") || h.contains("panpipe") || h.contains("siku") {
        "andean_closed_bamboo_siku_panpipe"
    } else if h.contains("shakuhachi") {
        "japanese_jiari_bamboo_shakuhachi"
    } else if h.contains("bansuri") || h.contains("bamboo_flute") || h.contains("traverso") {
        "baroque_one_key_boxwood_traverso"
    } else if h.contains("alto_flute") {
        "boehm_alto_flute_in_g"
    } else if h.contains("bass_flute") {
        "boehm_bass_flute_in_c"
    } else if h.contains("tin_whistle") {
        "irish_brass_d_tin_whistle"
    } else if h.contains("recorder") {
        "rottenburgh_alto_boxwood_recorder"
    } else if h.contains("piccolo") && !h.contains("cello") {
        "orchestral_grenadilla_conical_piccolo"
    } else if h.contains("duduk") {
        "armenian_apricot_wood_duduk"
    } else if h.contains("flute") || h.contains("woodwind") {
        "boehm_1847_unsw_pearl_concert_flute"
    } else if h.contains("flugelhorn") {
        "couesnon_monopole_conical_flugelhorn"
    } else if h.contains("euphonium") || h.contains("baritone_horn") {
        "besson_sovereign_be967_euphonium"
    } else if h.contains("cornet") {
        "besson_sovereign_928_shepherds_cornet"
    } else if h.contains("bass_trombone") {
        "bach_50b3_independent_bass_trombone"
    } else if h.contains("alto_trombone") {
        "king_2b_small_bore_lead_jazz_trombone"
    } else if h.contains("trombone") || h.contains("sackbut") {
        "conn_88h_rose_brass_tenor_trombone"
    } else if h.contains("tuba") || h.contains("sousaphone") {
        "york_style_6_4_cc_contrabass_tuba"
    } else if h.contains("cimbasso") {
        "italian_verdi_f_contrabass_cimbasso"
    } else if h.contains("french_horn") || h.contains("double_horn") || h.contains("vienna_horn") {
        "alexander_103_gold_brass_double_horn"
    } else if h.contains("c_trumpet") {
        "bach_stradivarius_229_25h_c_trumpet"
    } else if h.contains("trumpet") {
        "bach_stradivarius_180s37_bb_trumpet"
    } else if h.contains("horn") {
        "alexander_103_gold_brass_double_horn"
    } else if h.contains("violin_bass") || h.contains("hofner") {
        "hofner_500_1_hollow_violin_bass"
    } else if h.contains("acoustic_bass_guitar") {
        "jazz_pizzicato_gut_upright_bass"
    } else if h.contains("5_string") && h.contains("bass_guitar") {
        "music_man_stingray_parallel_alnico"
    } else if h.contains("electric_bass")
        || h.contains("bass_guitar")
        || h.contains("bass_combo")
        || h.contains("bass_cabinet")
    {
        "fender_precision_bass_62_split_coil"
    } else if h.contains("double_bass") && h.contains("pizz") {
        "jazz_pizzicato_gut_upright_bass"
    } else if h.contains("double_bass") || h.contains("contrabass") || h.contains("upright_bass") {
        "orchestral_3_4_flatback_double_bass"
    } else if h.contains("viola_da_gamba") || h.contains("gamba") {
        "seven_string_bass_viola_da_gamba"
    } else if h.contains("hardanger") || h.contains("nyckelharpa") || h.contains("hurdy_gurdy") {
        "hardanger_sympathetic_fiddle"
    } else if h.contains("baroque_violin") {
        "baroque_gut_strung_violin"
    } else if h.contains("erhu") {
        "chinese_python_skin_erhu"
    } else if h.contains("sarangi") {
        "indian_35_sympathetic_sarangi"
    } else if h.contains("cello") {
        "montagnana_cremonese_concert_cello"
    } else if h.contains("viola") {
        "stradivari_1690_medici_tenor_viola"
    } else if h.contains("violin") || h.contains("fiddle") {
        "guarneri_1735_plowden_violin"
    } else if h.contains("mandola") {
        "neapolitan_bowlback_mandolin"
    } else if h.contains("mandolin") {
        "gibson_f5_loar_1923_mandolin"
    } else if h.contains("banjo") && h.contains("open_back") {
        "openback_clawhammer_frailing_banjo"
    } else if h.contains("banjo") {
        "gibson_mastertone_5string_banjo"
    } else if h.contains("ukulele") {
        "kamaka_koaloha_soprano_ukulele"
    } else if h.contains("sitar") {
        "ravi_shankar_jawari_concert_sitar"
    } else if h.contains("oud") {
        "arabic_11string_fretless_oud"
    } else if h.contains("koto") {
        "japanese_13string_paulownia_koto"
    } else if h.contains("guzheng") {
        "chinese_21string_concert_guzheng"
    } else if h.contains("lute") {
        "renaissance_8course_pearwood_lute"
    } else if h.contains("les_paul")
        || h.contains("humbucker")
        || (h.contains("closed_back") && (h.contains("guitar") || h.contains("4x12")))
        || h.contains("slanted_guitar_cab")
    {
        "gibson_les_paul_1959_paf_bridge"
    } else if h.contains("7_string") && h.contains("electric_guitar") {
        "modern_high_gain_ceramic_humbucker"
    } else if h.contains("baritone") && h.contains("electric_guitar") {
        "active_emg81_low_z_blade_pickup"
    } else if h.contains("telecaster") {
        "fender_telecaster_52_bridge_baseplate"
    } else if h.contains("electric_guitar") || h.contains("strat") || h.contains("guitar_combo") {
        "fender_strat_vintage_neck_alnico5"
    } else if h.contains("flamenco") {
        "spanish_cypress_flamenco_blanca"
    } else if h.contains("classical_nylon") || h.contains("classical_guitar") || h.contains("nylon")
    {
        "hauser_1937_segovia_classical"
    } else if h.contains("archtop") {
        "gibson_l5_17inch_carved_archtop"
    } else if h.contains("resonator") {
        "national_style_o_brass_resonator"
    } else if h.contains("12_string") {
        "guild_f512_rosewood_twelve_string"
    } else if h.contains("auditorium") || h.contains("parlor") || h.contains("fingerstyle") {
        "martin_00028_auditorium_fingerstyle"
    } else if h.contains("acoustic_instrument_combo") {
        "taylor_814ce_v_class_auditorium"
    } else if h.contains("guitar") {
        "martin_d28_rosewood_dreadnought"
    } else if h.contains("marimba") {
        "concert_5octave_rosewood_marimba"
    } else if h.contains("vibraphone") {
        "motorized_aluminum_jazz_vibraphone"
    } else if h.contains("xylophone") {
        "orchestral_rosewood_quint_xylophone"
    } else if h.contains("glockenspiel") {
        "orchestral_high_carbon_glockenspiel"
    } else if h.contains("tubular_bells") || h.contains("chime") {
        "deagan_orchestral_brass_tubular_chimes"
    } else if h.contains("carillon") || h.contains("bell") {
        "hemony_1650_25sector_carillon_bell"
    } else if h.contains("timpani") {
        "dresden_copper_air_loaded_pedal_timpani"
    } else if h.contains("concert_bass_drum") || h.contains("gran_cassa") {
        "orchestral_36inch_calfskin_gran_cassa"
    } else if h.contains("kick_drum") || h.contains("kick_bass") {
        "birch_22x18_studio_kick_bass_drum"
    } else if h.contains("snare") || h.contains("cajon") || h.contains("rack_tom") {
        "maple_shell_14x65_studio_snare_drum"
    } else if h.contains("floor_tom") || h.contains("djembe") {
        "copper_eccentric_syahi_bayan_drum"
    } else if h.contains("conga") || h.contains("mridangam") {
        "carnatic_jackwood_double_head_mridangam"
    } else if h.contains("tabla") || h.contains("bongo") {
        "delhi_syahi_harmonic_dayan_tabla"
    } else if h.contains("frame_drum") || h.contains("bodhran") {
        "baroque_calfskin_shallow_kettle_timpani"
    } else if h.contains("cymbal")
        || h.contains("hi_hat")
        || h.contains("tambourine")
        || h.contains("shaker")
    {
        "turkish_b20_hand_hammered_jazz_ride"
    } else if h.contains("tamtam") || h.contains("gong") {
        "wuhan_chau_nonlinear_36inch_tamtam"
    } else if h.contains("steelpan") {
        "trinidad_low_c_tenor_lead_steelpan"
    } else if h.contains("handpan") {
        "swiss_nitrided_helmholtz_handpan"
    } else if h.contains("mbira") {
        "shona_gourd_resonated_iron_mbira"
    } else if h.contains("coloratura") {
        "coloratura_queen_of_night_soprano"
    } else if h.contains("mezzo_soprano") || h.contains("mezzo") {
        "operatic_warm_mezzo_soprano"
    } else if h.contains("soprano") || h.contains("child") || h.contains("treble_voice") {
        "lyric_mozart_soprano_voice"
    } else if h.contains("contralto") {
        "deep_classical_contralto_voice"
    } else if h.contains("countertenor") {
        "baroque_falsetto_countertenor"
    } else if h.contains("bass_voice") || h.contains("basso") || h.contains("octavist") {
        "russian_octavist_basso_profundo"
    } else if h.contains("baritone") {
        "verdi_lyric_dramatic_baritone"
    } else if h.contains("tenor") {
        "pavarotti_lyric_tenor_voice"
    } else if h.contains("belt") {
        "broadway_contemporary_chest_belt"
    } else if h.contains("whisper") || h.contains("intimate_vocal") || h.contains("breathy") {
        "intimate_close_mic_breathy_pop_voice"
    } else if (h.contains("male")
        && (h.contains("spoken") || h.contains("narrator") || h.contains("audiobook")))
        || h.contains("crooner")
    {
        "vintage_ribbon_mic_jazz_crooner"
    } else if h.contains("voice")
        || h.contains("vocal")
        || h.contains("narrator")
        || h.contains("audiobook")
        || h.contains("human")
    {
        "modern_studio_modal_lead_vocal"
    } else if h.contains("bowed") {
        "guarneri_1735_plowden_violin"
    } else if h.contains("plucked") {
        "martin_d28_rosewood_dreadnought"
    } else if h.contains("brass") {
        "bach_stradivarius_180s37_bb_trumpet"
    } else {
        return None;
    };
    lookup_book_prior(mapped_id)
}

/// Default workspace-relative path for the `~1.38 MB` 204-instrument Rosetta Master Swatch Bank (`RSB1`).
pub const DEFAULT_RSB1_RELATIVE_PATH: &str = "assets/rosetta/rosetta_204.rsb1";

/// Hydrated Rosetta instrument prior pairing analytical `InstrumentBookPrior` equations with an optional
/// `~6.94 KB` `RSB1` `HarvestedRosettaSwatch` (`Laws 41–42`). Compiles and operates cleanly even when
/// external `.rsb1` swatch bytes are unloaded (`attached_swatch == None`).
#[derive(Debug, Clone, PartialEq)]
pub struct RosettaInstrumentPrior {
    pub book: &'static InstrumentBookPrior,
    pub attached_swatch: Option<vc_reperform::rosetta_swatches::HarvestedRosettaSwatch>,
}

impl RosettaInstrumentPrior {
    #[inline]
    pub const fn without_swatch(book: &'static InstrumentBookPrior) -> Self {
        Self {
            book,
            attached_swatch: None,
        }
    }

    #[inline]
    pub const fn standalone_physics_ready(&self) -> bool {
        !self.book.id.is_empty()
    }

    pub fn attach_swatch(
        &mut self,
        swatch: vc_reperform::rosetta_swatches::HarvestedRosettaSwatch,
    ) {
        self.attached_swatch = Some(swatch);
    }

    pub fn effective_swatch(
        &self,
        sr: u32,
    ) -> vc_reperform::rosetta_swatches::HarvestedRosettaSwatch {
        if let Some(sw) = &self.attached_swatch {
            sw.clone()
        } else {
            synthesize_swatch_for_book_prior(self.book, sr)
        }
    }
}

/// Synthesizes a deterministic `~6.9 KB` `HarvestedRosettaSwatch` from analytical `InstrumentBookPrior`
/// constants whenever an external recorded `.wav` specimen is not present on disk.
pub fn synthesize_swatch_for_book_prior(
    book: &InstrumentBookPrior,
    sr: u32,
) -> vc_reperform::rosetta_swatches::HarvestedRosettaSwatch {
    let safe_sr = sr.clamp(8_000, 384_000);
    let f0_lo = if book.f0_range_hz.0.is_finite() && book.f0_range_hz.0 > 0.0 {
        book.f0_range_hz.0.max(27.5)
    } else {
        110.0
    };
    let f0_hi = if book.f0_range_hz.1.is_finite() && book.f0_range_hz.1 > 0.0 {
        book.f0_range_hz.1.max(f0_lo.max(55.0))
    } else {
        (f0_lo * 4.0).max(220.0)
    };
    let f0 = (f0_lo * f0_hi).sqrt().clamp(45.0, 1760.0);
    let stiffness_b = match book.dispersion {
        PhysicalDispersionLaw::StiffStringFletcher(b) if b.is_finite() => b.clamp(0.0, 0.05),
        PhysicalDispersionLaw::StiffStringFletcher(_) => 0.0,
        PhysicalDispersionLaw::ScaleMappedPiano(_) => 0.000_25,
        _ => 0.000_02,
    };
    let even_gain = match book.dispersion {
        PhysicalDispersionLaw::CylindricalClosedOdd => 0.18,
        _ => 1.12,
    };
    let attack_ms = match book.family {
        InstrumentFamily::BowedStrings
        | InstrumentFamily::WoodwindsAndFreeReeds
        | InstrumentFamily::BrassInstruments
        | InstrumentFamily::HumanVocalArchetypes => 38.0,
        _ => 4.5,
    };
    let bloom = if book.dynamic_bloom_db_per_oct.is_finite() {
        book.dynamic_bloom_db_per_oct
    } else {
        0.0
    };
    let tilt = (-8.5 + 0.45 * bloom).clamp(-14.0, -3.5);
    let raw_decay = if book.decay_fast_slow_db_per_s.1.is_finite() {
        -book.decay_fast_slow_db_per_s.1.abs()
    } else {
        -8.0
    };
    let decay = raw_decay.clamp(-45.0, -2.0);
    let pcm = vc_reperform::rosetta_swatches::synthesize_physical_swatch_specimen(
        f0,
        stiffness_b,
        book.modal_or_formant_hz,
        tilt,
        even_gain,
        attack_ms,
        decay,
        safe_sr,
    );
    let midi = (69.0 + 12.0 * (f0 / 440.0).log2())
        .round()
        .clamp(0.0, 127.0) as u8;
    let fallback_formant = if book.characteristic_cutoff_or_peak_hz.is_finite() {
        book.characteristic_cutoff_or_peak_hz
    } else {
        f0 * 2.0
    };
    let formant_hz = book
        .modal_or_formant_hz
        .first()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(fallback_formant)
        .clamp(80.0, 4500.0);
    vc_reperform::rosetta_swatches::harvest_single_instrument_swatch_from_pcm(
        book.id,
        book.display_name,
        midi,
        formant_hz,
        safe_sr,
        &pcm,
    )
}

/// Loads all 204 `RosettaInstrumentPrior` entries and hydrates any matching `HarvestedRosettaSwatch`
/// records from `rsb1_path` (defaulting to `assets/rosetta/rosetta_204.rsb1` if `None` is passed and
/// that file exists on disk). Never fails when the `.rsb1` bank is absent.
pub fn load_rosetta_204_catalog_with_optional_rsb1(
    rsb1_path: Option<&std::path::Path>,
) -> Vec<RosettaInstrumentPrior> {
    let default_p = std::path::Path::new(DEFAULT_RSB1_RELATIVE_PATH);
    let target_p = rsb1_path.unwrap_or(default_p);
    let mut loaded_map = std::collections::BTreeMap::new();
    if let Ok(raw) = std::fs::read(target_p) {
        if let Ok(swatches) = vc_reperform::rosetta_swatches::unpack_rosetta_swatch_bank(&raw) {
            for sw in swatches {
                loaded_map.insert(sw.rosetta_id.clone(), sw);
            }
        }
    }
    CATALOG_204
        .iter()
        .map(|book| RosettaInstrumentPrior {
            book,
            attached_swatch: loaded_map.remove(book.id),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesize_swatch_for_book_prior_clamps_extreme_rates_and_heals_nan_fields() {
        let mut bad_book = CATALOG_204[0];
        bad_book.f0_range_hz = (f64::NAN, f64::INFINITY);
        bad_book.dispersion = PhysicalDispersionLaw::StiffStringFletcher(f64::NAN);
        bad_book.dynamic_bloom_db_per_oct = f64::NAN;
        bad_book.decay_fast_slow_db_per_s = (f64::NAN, f64::NAN);
        bad_book.characteristic_cutoff_or_peak_hz = f64::NAN;
        const BAD_MODES: [f64; 2] = [f64::NAN, f64::INFINITY];
        bad_book.modal_or_formant_hz = &BAD_MODES;

        for &sr in &[0_u32, 8_000, 384_000, u32::MAX] {
            let sw = synthesize_swatch_for_book_prior(&bad_book, sr);
            assert_eq!(sw.rosetta_id, bad_book.id);
            assert!(sw.textbook_formant_hz.is_finite() && sw.textbook_formant_hz >= 80.0);
            assert!(sw.tonal_spine_fidelity.is_finite());
            assert!(!sw.vcs1_bytes.is_empty());
            assert!(sw.signature.observed_f0_hz.is_finite() && sw.signature.observed_f0_hz > 0.0);
            assert!(sw
                .signature
                .harmonic_amp_ratios
                .iter()
                .all(|v| v.is_finite()));
            assert!(sw
                .signature
                .body_formant_shape
                .iter()
                .all(|v| v.is_finite()));
        }
    }

    #[test]
    fn synthesize_swatch_for_book_prior_honors_positive_slow_decay_magnitudes() {
        let mut slow_prior = CATALOG_204[0];
        slow_prior.decay_fast_slow_db_per_s = (6.0, 2.5);
        let mut fast_prior = slow_prior;
        fast_prior.decay_fast_slow_db_per_s = (40.0, 32.0);

        let sw_slow = synthesize_swatch_for_book_prior(&slow_prior, 48_000);
        let sw_fast = synthesize_swatch_for_book_prior(&fast_prior, 48_000);
        assert_ne!(
            sw_slow.vcs1_bytes, sw_fast.vcs1_bytes,
            "Distinct positive decay_fast_slow_db_per_s.1 magnitudes must not collapse to -2.0 dB/s"
        );
    }
}
