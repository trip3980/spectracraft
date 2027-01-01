// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
// Authoritative Stage 1 source capability mapping for QA qualification & coverage matrices.

use vx_instruments::studio_catalog::{
    SourceEntry, SourceRegenKind, SourceSymbol, DEFAULT_UNSPECIFIED_SOURCE_ID,
};
use vx_reperform::reperform::{
    is_tuned_chromatic_percussion_id, CatalogRangeSemantics, SourceAnalysisCapability,
    SourceCapabilityDescriptor,
};

/// Map a studio source catalog entry to its authoritative Stage 1 analysis capability.
/// Zero non-guitar families route through `GuitarPitched`.
pub fn source_analysis_capability(source: &SourceEntry) -> SourceAnalysisCapability {
    if matches!(
        source.id.as_str(),
        "other___ensemble_child___treble_voice" | "other___ensemble_non_binary___androgynous_voice"
    ) {
        return SourceAnalysisCapability::SoloVoice;
    }
    if source.symbol == SourceSymbol::Ensemble {
        return SourceAnalysisCapability::Unsupported;
    }

    // Saxophones (including baritone saxophone grouped under brass-section role) are single-reed woodwinds.
    if source.id.contains("saxophone") {
        return SourceAnalysisCapability::WoodwindReedPitched;
    }

    match source.regen_model.family_kind {
        SourceRegenKind::Neutral => SourceAnalysisCapability::NeutralSingleSourcePitched,
        SourceRegenKind::PluckedBass => SourceAnalysisCapability::LowRegisterBassPitched,
        SourceRegenKind::PluckedElectric | SourceRegenKind::PluckedAcoustic => {
            if matches!(
                source.id.as_str(),
                "strings___plucked_&_fretted_electric_guitar__7_string_"
                    | "strings___plucked_&_fretted_electric_guitar__baritone_"
            ) || !source.id.contains("guitar")
            {
                SourceAnalysisCapability::PluckedExtendedPitched
            } else {
                SourceAnalysisCapability::GuitarPitched
            }
        }
        SourceRegenKind::AmpCabinet => {
            if source.id.contains("bass") {
                SourceAnalysisCapability::LowRegisterBassPitched
            } else if source.id.contains("guitar") {
                SourceAnalysisCapability::GuitarPitched
            } else {
                SourceAnalysisCapability::PluckedExtendedPitched
            }
        }
        SourceRegenKind::BowedLow => {
            if source.id == "strings___bowed_double_bass__pizzicato_" {
                SourceAnalysisCapability::LowRegisterBassPitched
            } else {
                SourceAnalysisCapability::BowedLowWidePitched
            }
        }
        SourceRegenKind::BowedHigh => SourceAnalysisCapability::BowedHighPitched,
        SourceRegenKind::WoodwindFlute => SourceAnalysisCapability::WoodwindFlutePitched,
        SourceRegenKind::WoodwindReed => SourceAnalysisCapability::WoodwindReedPitched,
        SourceRegenKind::BrassBright | SourceRegenKind::BrassWarm => {
            SourceAnalysisCapability::BrassPitched
        }
        SourceRegenKind::KeyboardStruck => {
            if matches!(
                source.id.as_str(),
                "keyboards_&_free_reed_harpsichord"
                    | "keyboards_&_free_reed_clavinet__through_amp_"
            ) {
                SourceAnalysisCapability::PluckedExtendedPitched
            } else {
                SourceAnalysisCapability::KeyboardStruckPitched
            }
        }
        SourceRegenKind::KeyboardOrgan => SourceAnalysisCapability::KeyboardSustainedPitched,
        SourceRegenKind::Percussion => {
            if is_tuned_chromatic_percussion_id(&source.id) {
                SourceAnalysisCapability::PitchedPercussionModal
            } else {
                SourceAnalysisCapability::UnpitchedPercussionTransient
            }
        }
        SourceRegenKind::VoiceMale | SourceRegenKind::VoiceFemale => {
            SourceAnalysisCapability::SoloVoice
        }
        SourceRegenKind::VoiceEnsemble => SourceAnalysisCapability::Unsupported,
    }
}

/// Build the authoritative capability, bandwidth-semantics, renderer, and limitation descriptor
/// for a catalog entry (`source_qualification` and coverage matrix generation consume this directly).
pub fn describe_source_capability(source: &SourceEntry) -> SourceCapabilityDescriptor {
    let cap = source_analysis_capability(source);
    let raw_range = source
        .published_range_hz
        .map(|(lo, hi)| [f64::from(lo), f64::from(hi)]);
    let name_lower = source.name.to_ascii_lowercase();

    let range_semantics = if cap == SourceAnalysisCapability::Unsupported {
        CatalogRangeSemantics::EnsembleCompositeCompass
    } else if raw_range.is_none() {
        CatalogRangeSemantics::Unspecified
    } else if source.symbol == SourceSymbol::Amp {
        CatalogRangeSemantics::CabinetChainPassband
    } else if cap == SourceAnalysisCapability::UnpitchedPercussionTransient {
        CatalogRangeSemantics::BroadbandPercussionBandwidth
    } else if source.id.contains("whisper") {
        CatalogRangeSemantics::WhisperTurbulenceBandwidth
    } else {
        CatalogRangeSemantics::MusicalFundamentalCompass
    };

    let published_fundamental_range_hz = match range_semantics {
        CatalogRangeSemantics::MusicalFundamentalCompass => raw_range,
        CatalogRangeSemantics::CabinetChainPassband
        | CatalogRangeSemantics::BroadbandPercussionBandwidth
        | CatalogRangeSemantics::WhisperTurbulenceBandwidth
        | CatalogRangeSemantics::EnsembleCompositeCompass
        | CatalogRangeSemantics::Unspecified => None,
    };

    let published_acoustic_bandwidth_hz = match range_semantics {
        CatalogRangeSemantics::CabinetChainPassband
        | CatalogRangeSemantics::BroadbandPercussionBandwidth
        | CatalogRangeSemantics::WhisperTurbulenceBandwidth
        | CatalogRangeSemantics::EnsembleCompositeCompass => raw_range,
        CatalogRangeSemantics::MusicalFundamentalCompass | CatalogRangeSemantics::Unspecified => {
            source
                .published_practical_range_hz
                .map(|(lo, hi)| [f64::from(lo), f64::from(hi)])
        }
    };

    let analyzer_f0_range_hz = cap.f0_bounds_hz().map(|(lo, hi)| [lo, hi]);
    let harmonic_synthesis_ceiling_hz = if cap == SourceAnalysisCapability::Unsupported {
        None
    } else {
        source
            .regen_model
            .family_kind
            .physics_constraint()
            .harmonic_ceiling_hz
    };

    let mut limitations = Vec::new();
    let (mut scope_status, claimed_behavior): (&'static str, Vec<String>) = match cap {
        SourceAnalysisCapability::Unsupported => {
            limitations.push(
                "Multi-voice and multi-instrument ensembles are outside Stage 1 single-source scope; source regeneration explicitly declines ensemble entries.".to_string(),
            );
            (
                "explicit_scope_limited_no_full_mix_separation",
                vec![
                    "explicit_scope_disclosure".to_string(),
                    "single_source_boundary_rejection".to_string(),
                ],
            )
        }
        SourceAnalysisCapability::NeutralSingleSourcePitched => {
            limitations.push(
                "Neutral unspecified single-source profile applies generic harmonic+noise cue tracking (32-2200 Hz) without assuming guitar or another specific instrument family; select an instrument/voice profile when known.".to_string(),
            );
            (
                "unspecified_or_auxiliary_scope",
                vec![
                    "explicit_scope_disclosure".to_string(),
                    "honest_uncertainty".to_string(),
                    "pitched_note_events".to_string(),
                ],
            )
        }
        SourceAnalysisCapability::GuitarPitched => (
            "single_source_supported_target",
            if source.symbol == SourceSymbol::Amp {
                vec![
                    "documented_source_and_chain_conditions".to_string(),
                    "preserved_performed_gestures".to_string(),
                    "disclosed_cabinet_approximation".to_string(),
                ]
            } else {
                vec![
                    "repeated_plucks".to_string(),
                    "slides".to_string(),
                    "bends".to_string(),
                    "quiet_attacks".to_string(),
                    "overlapping_decay".to_string(),
                ]
            },
        ),
        SourceAnalysisCapability::PluckedExtendedPitched => {
            limitations.push(
                "Monophonic/dominant-F0 plucked cue extractor (30-3200 Hz); simultaneous multi-string chords and harp/harpsichord polyphony are not yet decomposed into independent polyphonic voices.".to_string(),
            );
            (
                "single_source_supported_target",
                if source.symbol == SourceSymbol::Amp {
                    vec![
                        "documented_source_and_chain_conditions".to_string(),
                        "preserved_performed_gestures".to_string(),
                        "disclosed_cabinet_approximation".to_string(),
                    ]
                } else {
                    vec![
                        "repeated_plucks".to_string(),
                        "slides".to_string(),
                        "bends".to_string(),
                        "quiet_attacks".to_string(),
                        "overlapping_decay".to_string(),
                    ]
                },
            )
        }
        SourceAnalysisCapability::LowRegisterBassPitched => (
            "single_source_supported_target",
            if source.symbol == SourceSymbol::Amp {
                vec![
                    "documented_source_and_chain_conditions".to_string(),
                    "preserved_performed_gestures".to_string(),
                    "disclosed_cabinet_approximation".to_string(),
                ]
            } else {
                vec![
                    "low_fundamentals".to_string(),
                    "repeated_plucks".to_string(),
                    "slides".to_string(),
                    "bends".to_string(),
                    "quiet_attacks".to_string(),
                    "overlapping_decay".to_string(),
                ]
            },
        ),
        SourceAnalysisCapability::BowedLowWidePitched
        | SourceAnalysisCapability::BowedHighPitched => {
            limitations.push(
                "Single-F0 bowed-string cue extractor; simultaneous double-stops require future multi-pitch bowed decomposition.".to_string(),
            );
            (
                "single_source_supported_target",
                vec![
                    "sustained_bowing".to_string(),
                    "bow_changes".to_string(),
                    "legato".to_string(),
                    "vibrato".to_string(),
                    "glissandi".to_string(),
                    "dynamics".to_string(),
                ],
            )
        }
        SourceAnalysisCapability::WoodwindFlutePitched => (
            "single_source_supported_target",
            vec![
                "breath_rich_attacks".to_string(),
                "tonguing".to_string(),
                "slurs".to_string(),
                "quiet_sustain".to_string(),
                "low_and_high_registers".to_string(),
            ],
        ),
        SourceAnalysisCapability::WoodwindReedPitched => (
            "single_source_supported_target",
            vec![
                "register_changes".to_string(),
                "tonguing".to_string(),
                "sustained_tones".to_string(),
                "low_fundamentals".to_string(),
            ],
        ),
        SourceAnalysisCapability::BrassPitched => (
            "single_source_supported_target",
            vec![
                "soft_and_strong_attacks".to_string(),
                "lip_slurs".to_string(),
                "dynamic_brightness".to_string(),
                "glissandi".to_string(),
                "low_fundamentals".to_string(),
            ],
        ),
        SourceAnalysisCapability::KeyboardStruckPitched => {
            limitations.push(
                "Monophonic/dominant-F0 struck-keyboard cue extractor (27.5-4200 Hz); multi-note piano chords and pedaled polyphony are not yet decomposed into multi-voice note streams.".to_string(),
            );
            (
                "single_source_supported_target",
                vec![
                    "low_and_high_notes".to_string(),
                    "repeated_notes".to_string(),
                    "arpeggios".to_string(),
                    "independent_releases".to_string(),
                ],
            )
        }
        SourceAnalysisCapability::KeyboardSustainedPitched => {
            limitations.push(
                "Monophonic/dominant-F0 sustained organ/free-reed cue extractor (32-4200 Hz); simultaneous multi-note organ/accordion chords are not yet multi-pitch decomposed.".to_string(),
            );
            (
                "single_source_supported_target",
                vec![
                    "legato".to_string(),
                    "staccato".to_string(),
                    "release_behavior".to_string(),
                    "level_swells".to_string(),
                ],
            )
        }
        SourceAnalysisCapability::PitchedPercussionModal => {
            limitations.push(
                "Tuned percussion modal/pitched cue extractor (55-4200 Hz) tracks monophonic mallet/timpani fundamentals; simultaneous multi-mallet dyads/rolls require future polyphonic modal decomposition.".to_string(),
            );
            (
                "single_source_supported_target",
                vec![
                    "pitched_percussion_modal_strikes".to_string(),
                    "repeated_strikes".to_string(),
                    "overlapping_decays".to_string(),
                    "rolls".to_string(),
                ],
            )
        }
        SourceAnalysisCapability::SoloVoice => {
            limitations.push(
                "Gender-agnostic solo-voice harmonic+stochastic reconstruction (60-1100 Hz YIN + 24-band spectral envelope + 4-band aperiodicity) requires real-recording singing/speech/whisper qualification and human listening review before recording-qualified claims.".to_string(),
            );
            let behaviors = if name_lower.contains("spoken")
                || name_lower.contains("narrat")
                || name_lower.contains("rap")
                || name_lower.contains("whisper")
                || name_lower.contains("podcast")
            {
                vec![
                    "complete_words".to_string(),
                    "sibilants".to_string(),
                    "plosives".to_string(),
                    "pauses".to_string(),
                    "fast_syllables".to_string(),
                    "voiced_unvoiced_transitions".to_string(),
                    "whisper_passages".to_string(),
                ]
            } else {
                vec![
                    "low_and_high_registers".to_string(),
                    "register_transitions".to_string(),
                    "sustained_and_changing_vowels".to_string(),
                    "lyrics_consonants".to_string(),
                    "breath".to_string(),
                    "vibrato".to_string(),
                    "slides".to_string(),
                    "soft_entrances_dynamics".to_string(),
                ]
            };
            ("single_source_supported_target", behaviors)
        }
        SourceAnalysisCapability::UnpitchedPercussionTransient => {
            let mut scope = "single_source_supported_target";
            if name_lower.contains("kit") {
                scope = "explicit_scope_limited_no_full_mix_separation";
                limitations.push(
                    "Single-source invariant: multi-piece kit label cannot authorize stem separation; transient extractor models combined envelope hits only.".to_string(),
                );
            }
            (
                scope,
                vec![
                    "rhythm".to_string(),
                    "ghost_notes".to_string(),
                    "rolls".to_string(),
                    "attack_shape".to_string(),
                    "spectral_evolution".to_string(),
                    "decay".to_string(),
                ],
            )
        }
    };

    if range_semantics == CatalogRangeSemantics::CabinetChainPassband {
        limitations.push(
            "Cabinet/amplifier entries represent modeled speaker/chain acoustic passbands, not independent musical fundamental pitch compasses.".to_string(),
        );
    } else if range_semantics == CatalogRangeSemantics::BroadbandPercussionBandwidth {
        limitations.push(
            "Catalog range represents broadband unpitched percussion acoustic energy bandwidth, not a musical fundamental pitch compass.".to_string(),
        );
    } else if range_semantics == CatalogRangeSemantics::WhisperTurbulenceBandwidth {
        limitations.push(
            "Whisper catalog range represents broadband unvoiced breath/fricative spectral energy (up to 6-7 kHz), distinct from voiced vocal-fold fundamental bounds (60-1100 Hz).".to_string(),
        );
    }

    if let (Some([f0_floor, f0_ceil]), Some([pub_min, pub_max])) =
        (analyzer_f0_range_hz, published_fundamental_range_hz)
    {
        if pub_min + 0.5 < f0_floor {
            limitations.push(format!(
                "Published fundamental ({pub_min:.0} Hz) extends below active analyzer {f0_floor:.1} Hz floor."
            ));
        }
        if pub_max - 0.5 > f0_ceil {
            limitations.push(format!(
                "Published fundamental ({pub_max:.0} Hz) extends above active analyzer {f0_ceil:.1} Hz ceiling."
            ));
        }
    }
    if scope_status == "single_source_supported_target"
        && source.id == DEFAULT_UNSPECIFIED_SOURCE_ID
    {
        scope_status = "unspecified_or_auxiliary_scope";
    }

    SourceCapabilityDescriptor {
        capability: cap,
        capability_id: cap.id_str().to_string(),
        ui_badge_label: cap.ui_badge_label().to_string(),
        analyzer_label: cap.analyzer_label().to_string(),
        analyzer_f0_range_hz,
        analyzer_hpf_hz: cap.analyzer_hpf_hz(),
        range_semantics,
        published_fundamental_range_hz,
        published_acoustic_bandwidth_hz,
        harmonic_synthesis_ceiling_hz,
        renderer_model_id: source.regen_model.model_id.clone(),
        renderer_family_kind: source.regen_model.family_kind.id_str().to_string(),
        scope_status: scope_status.to_string(),
        supports_note_repick: cap.supports_note_repick(),
        claimed_behavior,
        limitations,
    }
}
