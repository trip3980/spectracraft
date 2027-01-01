//! Explicit source-family analysis capability classifications and requirement predicates.

use serde::{Deserialize, Serialize};

/// Explicit source-family analysis capability classification (14 active single-source classes + `Unsupported`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceAnalysisCapability {
    NeutralSingleSourcePitched,
    GuitarPitched,
    PluckedExtendedPitched,
    LowRegisterBassPitched,
    BowedLowWidePitched,
    BowedHighPitched,
    WoodwindFlutePitched,
    WoodwindReedPitched,
    BrassPitched,
    KeyboardStruckPitched,
    KeyboardSustainedPitched,
    PitchedPercussionModal,
    SoloVoice,
    UnpitchedPercussionTransient,
    Unsupported,
}

impl SourceAnalysisCapability {
    pub const ALL: [Self; 15] = [
        Self::NeutralSingleSourcePitched,
        Self::GuitarPitched,
        Self::PluckedExtendedPitched,
        Self::LowRegisterBassPitched,
        Self::BowedLowWidePitched,
        Self::BowedHighPitched,
        Self::WoodwindFlutePitched,
        Self::WoodwindReedPitched,
        Self::BrassPitched,
        Self::KeyboardStruckPitched,
        Self::KeyboardSustainedPitched,
        Self::PitchedPercussionModal,
        Self::SoloVoice,
        Self::UnpitchedPercussionTransient,
        Self::Unsupported,
    ];

    pub const fn id_str(self) -> &'static str {
        match self {
            Self::NeutralSingleSourcePitched => "neutral_single_source_pitched_32_2200hz_hp24hz",
            Self::GuitarPitched => "pitched_guitar_analyzer_75_1400hz_hp65hz",
            Self::PluckedExtendedPitched => "plucked_extended_pitched_30_3200hz_hp24hz",
            Self::LowRegisterBassPitched => "low_register_bass_28_420hz_hp22hz",
            Self::BowedLowWidePitched => "bowed_low_wide_36_1600hz_hp28hz",
            Self::BowedHighPitched => "bowed_high_pitched_125_3200hz_hp95hz",
            Self::WoodwindFlutePitched => "woodwind_flute_pitched_120_4200hz_hp95hz",
            Self::WoodwindReedPitched => "woodwind_reed_pitched_28_1800hz_hp22hz",
            Self::BrassPitched => "brass_pitched_28_1600hz_hp22hz",
            Self::KeyboardStruckPitched => "keyboard_struck_pitched_27_5_4200hz_hp22hz",
            Self::KeyboardSustainedPitched => "keyboard_sustained_pitched_32_4200hz_hp25hz",
            Self::PitchedPercussionModal => "pitched_percussion_modal_55_4200hz_hp42hz",
            Self::SoloVoice => "solo_voice_60_1100hz_harmonic_stochastic",
            Self::UnpitchedPercussionTransient => "unpitched_percussion_transient_hits",
            Self::Unsupported => "unsupported_source_capability",
        }
    }

    pub const fn analyzer_label(self) -> &'static str {
        match self {
            Self::NeutralSingleSourcePitched => {
                "reperform::analyze_pitched_with_config (neutral single-source, 32-2200 Hz, 24 Hz HPF)"
            }
            Self::GuitarPitched => "reperform::analyze_guitar (75-1400 Hz, 65 Hz HPF)",
            Self::PluckedExtendedPitched => {
                "reperform::analyze_pitched_with_config (plucked extended/harp/harpsichord, 30-3200 Hz, 24 Hz HPF)"
            }
            Self::LowRegisterBassPitched => {
                "reperform::analyze_low_register_bass (28-420 Hz, 22 Hz HPF)"
            }
            Self::BowedLowWidePitched => "reperform::analyze_bowed_low (36-1600 Hz, 28 Hz HPF)",
            Self::BowedHighPitched => {
                "reperform::analyze_pitched_with_config (bowed high strings, 125-3200 Hz, 95 Hz HPF)"
            }
            Self::WoodwindFlutePitched => {
                "reperform::analyze_pitched_with_config (flutes/recorders/whistles, 120-4200 Hz, 95 Hz HPF)"
            }
            Self::WoodwindReedPitched => {
                "reperform::analyze_pitched_with_config (single/double reeds & saxophones, 28-1800 Hz, 22 Hz HPF)"
            }
            Self::BrassPitched => {
                "reperform::analyze_pitched_with_config (brass low-to-high, 28-1600 Hz, 22 Hz HPF)"
            }
            Self::KeyboardStruckPitched => {
                "reperform::analyze_pitched_with_config (struck keyboard, 27.5-4200 Hz, 22 Hz HPF)"
            }
            Self::KeyboardSustainedPitched => {
                "reperform::analyze_pitched_with_config (organ/free-reed keyboard, 32-4200 Hz, 25 Hz HPF)"
            }
            Self::PitchedPercussionModal => {
                "reperform::analyze_pitched_with_config (tuned mallet/timpani/chimes, 55-4200 Hz, 42 Hz HPF)"
            }
            Self::SoloVoice => {
                "voice_model::analyze_solo_voice_performance (60-1100 Hz gender-agnostic YIN + 24-band spectral envelope + 4-band aperiodicity)"
            }
            Self::UnpitchedPercussionTransient => {
                "reperform::analyze_unpitched_percussion (envelope transient hits, unpitched)"
            }
            Self::Unsupported => "unsupported_source_capability",
        }
    }

    pub const fn ui_badge_label(self) -> &'static str {
        match self {
            Self::NeutralSingleSourcePitched => {
                "Capability: Neutral Single-Source Pitched (32-2200 Hz)"
            }
            Self::GuitarPitched => "Capability: Guitar Plucked/Fretted (75-1400 Hz)",
            Self::PluckedExtendedPitched => {
                "Capability: Extended Plucked / Harp / Clavinet (30-3200 Hz)"
            }
            Self::LowRegisterBassPitched => "Capability: Low-Register Bass (28-420 Hz)",
            Self::BowedLowWidePitched => "Capability: Bowed Low/Mid Strings (36-1600 Hz)",
            Self::BowedHighPitched => "Capability: Bowed High Strings (125-3200 Hz)",
            Self::WoodwindFlutePitched => "Capability: Woodwind Flute/Air-Jet (120-4200 Hz)",
            Self::WoodwindReedPitched => "Capability: Woodwind Single/Double Reed (28-1800 Hz)",
            Self::BrassPitched => "Capability: Brass Lip-Reed (28-1600 Hz)",
            Self::KeyboardStruckPitched => "Capability: Struck Keyboard (27.5-4200 Hz)",
            Self::KeyboardSustainedPitched => {
                "Capability: Sustained Organ / Free-Reed (32-4200 Hz)"
            }
            Self::PitchedPercussionModal => {
                "Capability: Tuned Mallet / Timpani Percussion (55-4200 Hz)"
            }
            Self::SoloVoice => "Capability: Solo Voice Harmonic+Stochastic (60-1100 Hz)",
            Self::UnpitchedPercussionTransient => {
                "Capability: Unpitched Percussion Transients (Envelope Hits)"
            }
            Self::Unsupported => {
                "Capability: Unsupported Multi-Source Ensemble (Single-Source Scope Only)"
            }
        }
    }

    pub const fn f0_bounds_hz(self) -> Option<(f64, f64)> {
        match self {
            Self::NeutralSingleSourcePitched => Some((32.0, 2200.0)),
            Self::GuitarPitched => Some((75.0, 1400.0)),
            Self::PluckedExtendedPitched => Some((30.0, 3200.0)),
            Self::LowRegisterBassPitched => Some((28.0, 420.0)),
            Self::BowedLowWidePitched => Some((36.0, 1600.0)),
            Self::BowedHighPitched => Some((125.0, 3200.0)),
            Self::WoodwindFlutePitched => Some((120.0, 4200.0)),
            Self::WoodwindReedPitched => Some((28.0, 1800.0)),
            Self::BrassPitched => Some((28.0, 1600.0)),
            Self::KeyboardStruckPitched => Some((27.5, 4200.0)),
            Self::KeyboardSustainedPitched => Some((32.0, 4200.0)),
            Self::PitchedPercussionModal => Some((55.0, 4200.0)),
            Self::SoloVoice => Some((60.0, 1100.0)),
            Self::UnpitchedPercussionTransient | Self::Unsupported => None,
        }
    }

    pub const fn analyzer_hpf_hz(self) -> Option<f64> {
        match self {
            Self::NeutralSingleSourcePitched => Some(24.0),
            Self::GuitarPitched => Some(65.0),
            Self::PluckedExtendedPitched => Some(24.0),
            Self::LowRegisterBassPitched => Some(22.0),
            Self::BowedLowWidePitched => Some(28.0),
            Self::BowedHighPitched => Some(95.0),
            Self::WoodwindFlutePitched => Some(95.0),
            Self::WoodwindReedPitched => Some(22.0),
            Self::BrassPitched => Some(22.0),
            Self::KeyboardStruckPitched => Some(22.0),
            Self::KeyboardSustainedPitched => Some(25.0),
            Self::PitchedPercussionModal => Some(42.0),
            Self::SoloVoice => Some(45.0),
            Self::UnpitchedPercussionTransient | Self::Unsupported => None,
        }
    }

    pub const fn supports_note_repick(self) -> bool {
        match self {
            Self::NeutralSingleSourcePitched
            | Self::GuitarPitched
            | Self::PluckedExtendedPitched
            | Self::LowRegisterBassPitched
            | Self::BowedLowWidePitched
            | Self::BowedHighPitched
            | Self::WoodwindFlutePitched
            | Self::WoodwindReedPitched
            | Self::BrassPitched
            | Self::KeyboardStruckPitched
            | Self::KeyboardSustainedPitched
            | Self::PitchedPercussionModal => true,
            Self::SoloVoice | Self::UnpitchedPercussionTransient | Self::Unsupported => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalogRangeSemantics {
    MusicalFundamentalCompass,
    CabinetChainPassband,
    BroadbandPercussionBandwidth,
    WhisperTurbulenceBandwidth,
    EnsembleCompositeCompass,
    Unspecified,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceCapabilityDescriptor {
    pub capability: SourceAnalysisCapability,
    pub capability_id: String,
    pub ui_badge_label: String,
    pub analyzer_label: String,
    pub analyzer_f0_range_hz: Option<[f64; 2]>,
    pub analyzer_hpf_hz: Option<f64>,
    pub range_semantics: CatalogRangeSemantics,
    pub published_fundamental_range_hz: Option<[f64; 2]>,
    pub published_acoustic_bandwidth_hz: Option<[f64; 2]>,
    pub harmonic_synthesis_ceiling_hz: Option<f64>,
    pub renderer_model_id: String,
    pub renderer_family_kind: String,
    pub scope_status: String,
    pub supports_note_repick: bool,
    pub claimed_behavior: Vec<String>,
    pub limitations: Vec<String>,
}

pub fn is_tuned_chromatic_percussion_id(id: &str) -> bool {
    matches!(
        id,
        "percussion_timpani"
            | "percussion_marimba__5_octave_"
            | "percussion_vibraphone"
            | "percussion_xylophone"
            | "percussion_glockenspiel"
            | "percussion_tubular_bells__chimes_"
    )
}

pub fn capability_supports_requirement(cap: SourceAnalysisCapability, requirement: &str) -> bool {
    match requirement {
        "deterministic_dry_render"
        | "stage2_to_5_bypass"
        | "full_timeline_preservation"
        | "false_voicing_silence_guard" => cap != SourceAnalysisCapability::Unsupported,
        "pitched_note_events"
        | "weak_fundamentals"
        | "repeated_plucks"
        | "overlapping_ringing"
        | "slides"
        | "bends"
        | "quiet_attacks"
        | "pitched_vocal_contour_control" => {
            matches!(
                cap,
                SourceAnalysisCapability::NeutralSingleSourcePitched
                    | SourceAnalysisCapability::GuitarPitched
                    | SourceAnalysisCapability::PluckedExtendedPitched
                    | SourceAnalysisCapability::LowRegisterBassPitched
                    | SourceAnalysisCapability::BowedLowWidePitched
                    | SourceAnalysisCapability::BowedHighPitched
                    | SourceAnalysisCapability::WoodwindFlutePitched
                    | SourceAnalysisCapability::WoodwindReedPitched
                    | SourceAnalysisCapability::BrassPitched
                    | SourceAnalysisCapability::KeyboardStruckPitched
                    | SourceAnalysisCapability::KeyboardSustainedPitched
                    | SourceAnalysisCapability::PitchedPercussionModal
                    | SourceAnalysisCapability::SoloVoice
            )
        }
        "high_register_above_1400hz_probe" => {
            matches!(
                cap,
                SourceAnalysisCapability::NeutralSingleSourcePitched
                    | SourceAnalysisCapability::PluckedExtendedPitched
                    | SourceAnalysisCapability::BowedLowWidePitched
                    | SourceAnalysisCapability::BowedHighPitched
                    | SourceAnalysisCapability::WoodwindFlutePitched
                    | SourceAnalysisCapability::WoodwindReedPitched
                    | SourceAnalysisCapability::BrassPitched
                    | SourceAnalysisCapability::KeyboardStruckPitched
                    | SourceAnalysisCapability::KeyboardSustainedPitched
                    | SourceAnalysisCapability::PitchedPercussionModal
            )
        }
        "pitched_percussion_modal" | "pitched_percussion_modal_strikes" => {
            matches!(cap, SourceAnalysisCapability::PitchedPercussionModal)
        }
        "solo_voice_harmonic_stochastic" => matches!(cap, SourceAnalysisCapability::SoloVoice),
        "low_register_sub_75hz_probe" => {
            matches!(
                cap,
                SourceAnalysisCapability::NeutralSingleSourcePitched
                    | SourceAnalysisCapability::PluckedExtendedPitched
                    | SourceAnalysisCapability::LowRegisterBassPitched
                    | SourceAnalysisCapability::BowedLowWidePitched
                    | SourceAnalysisCapability::WoodwindReedPitched
                    | SourceAnalysisCapability::BrassPitched
                    | SourceAnalysisCapability::KeyboardStruckPitched
                    | SourceAnalysisCapability::KeyboardSustainedPitched
                    | SourceAnalysisCapability::PitchedPercussionModal
                    | SourceAnalysisCapability::SoloVoice
            )
        }
        "unpitched_transient_hits" => {
            matches!(cap, SourceAnalysisCapability::UnpitchedPercussionTransient)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_registry_covers_all_15_classes_and_enforces_single_source_guards() {
        assert_eq!(SourceAnalysisCapability::ALL.len(), 15);
        assert!(!capability_supports_requirement(
            SourceAnalysisCapability::Unsupported,
            "deterministic_dry_render"
        ));
        assert!(capability_supports_requirement(
            SourceAnalysisCapability::SoloVoice,
            "solo_voice_harmonic_stochastic"
        ));
        assert!(!SourceAnalysisCapability::SoloVoice.supports_note_repick());
        assert!(SourceAnalysisCapability::GuitarPitched.supports_note_repick());
    }
}
