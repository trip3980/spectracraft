// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Dry rendering from performance cues, delegating extracted domain models to `vx-reperform`.
use crate::{dsp, Result};
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, collections::BTreeMap, f64::consts::PI, path::Path};
pub use vx_reperform::reperform::*;

mod dry_synthesis;
mod guitar_analyzer;
mod guitar_polyphony;
mod legacy_and_boundaries;
mod patches_and_interpretation;
mod patches_note_edits;
mod pitched_analyzer;
mod pitched_frame_classification;
mod pitched_secondary_voices;
mod source_analyzers;
mod source_level_calibration;
#[cfg(test)]
mod source_regen_tests;
#[cfg(test)]
mod source_regen_tests_ext;
#[cfg(test)]
mod source_regen_tests_ext2;

use self::guitar_analyzer::analyze_guitar_for_source_cancellable;
pub use self::guitar_analyzer::{analyze_guitar, analyze_guitar_cancellable};
use self::guitar_polyphony::{extend_guitar_ringing_and_secondary_strings, GuitarPolyphonyCtx};
pub use self::legacy_and_boundaries::analyze_guitar_legacy;
use self::pitched_analyzer::{analyze_pitched_with_config, PitchedAnalyzerConfig};
use self::pitched_frame_classification::{
    classify_and_refine_pitched_frames, PitchedClassificationCtx, PitchedClassificationOutput,
};
use self::pitched_secondary_voices::{
    extend_pitched_tails_and_extract_poly_voices, PitchedTailAndPolyCtx,
};
pub use self::source_analyzers::{
    analyze_bowed_low, analyze_for_source, analyze_for_source_cancellable, analyze_guitar_wav,
    analyze_low_register_bass, analyze_unpitched_percussion,
};
use self::source_level_calibration::{
    calibrate_level_steps, calibrate_source_struck_level_steps, calibrate_sustained_level_steps,
    is_continuously_driven_kind,
};

#[inline]
fn valid_stage1_rate(rate: u32) -> bool {
    (8_000..=384_000).contains(&rate)
}

#[inline]
fn flush_subnormal_f32(x: f32) -> f32 {
    if x.is_finite() && x.abs() >= f32::MIN_POSITIVE {
        x
    } else {
        0.0
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Performance {
    pub(crate) rate: u32,
    pub(crate) samples: usize,
    pub(crate) hop_s: f64,
    pub(crate) notes: Vec<Note>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) frame_evidence: Vec<FrameEvidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) voice_track: Option<crate::voice_model::VoiceTrack>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) analysis_capability: Option<SourceAnalysisCapability>,
}

impl InstructionTarget for Performance {
    fn notes(&self) -> &[Note] {
        &self.notes
    }

    fn rate(&self) -> u32 {
        self.rate
    }

    fn has_voice_track(&self) -> bool {
        self.voice_track.is_some()
    }
}

impl vx_instruments::PerformanceCuesView for Performance {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn samples(&self) -> usize {
        self.samples
    }

    fn hop_s(&self) -> f64 {
        self.hop_s
    }

    fn notes(&self) -> &[Note] {
        &self.notes
    }

    fn frame_evidence(&self) -> &[FrameEvidence] {
        &self.frame_evidence
    }

    fn summary(&self) -> PerformanceSummary {
        Performance::summary(self)
    }
}

impl vx_reperform::region_edit::DryRegionContext<crate::studio_catalog::SourceEntry>
    for Performance
{
    fn validate_source_free_packet(&self) -> Result<()> {
        Performance::validate_source_free_packet(self)
    }

    fn rate(&self) -> u32 {
        self.rate
    }

    fn samples(&self) -> usize {
        self.samples
    }

    fn hop_s(&self) -> f64 {
        self.hop_s
    }

    fn notes_mut(&mut self) -> &mut [Note] {
        &mut self.notes
    }

    fn synthesize_dry_for_source_with_voicing(
        &self,
        source: &crate::studio_catalog::SourceEntry,
        voicing: &VoicingControls,
    ) -> Result<Vec<f32>> {
        Performance::synthesize_dry_for_source_with_voicing(self, source, voicing)
    }

    fn try_solo_voice_region_edit(
        &self,
        source: &crate::studio_catalog::SourceEntry,
        base_voicing: &VoicingControls,
        start_s: f64,
        end_s: f64,
        band_bounds: Option<(f64, f64)>,
        action: vx_reperform::region_edit::RegionFixAction,
        strength: f64,
    ) -> Result<Option<(usize, Vec<f32>, Vec<f32>)>> {
        if source_analysis_capability(source) != SourceAnalysisCapability::SoloVoice {
            return Ok(None);
        }
        let Some(voice_track) = self.voice_track() else {
            return Ok(None);
        };
        let directive = crate::voice_model::VoiceRegionDirective {
            start_s,
            end_s,
            band_bounds,
            action,
            strength,
        };
        let (patched_track, affected_stretches) =
            crate::voice_model::apply_voice_region_directive(voice_track, base_voicing, &directive);
        if affected_stretches == 0 {
            return Ok(Some((0, Vec::new(), Vec::new())));
        }
        let baseline_track =
            crate::voice_model::derive_voice_track_for_render(voice_track, &[], base_voicing, None);
        let baseline_full =
            crate::voice_model::synthesize_solo_voice(&baseline_track, base_voicing)?;
        let regen_full = crate::voice_model::synthesize_solo_voice(&patched_track, base_voicing)?;
        Ok(Some((affected_stretches, baseline_full, regen_full)))
    }
}

/// Map a studio source catalog entry to its authoritative Stage 1 analysis capability.
/// Zero non-guitar families route through `GuitarPitched`.
pub fn source_analysis_capability(
    source: &crate::studio_catalog::SourceEntry,
) -> SourceAnalysisCapability {
    use crate::studio_catalog::{SourceRegenKind, SourceSymbol};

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
/// for a catalog entry (`source_qualification` and UI/IPC consume this directly without JS copies).
pub fn describe_source_capability(
    source: &crate::studio_catalog::SourceEntry,
) -> SourceCapabilityDescriptor {
    use crate::studio_catalog::SourceSymbol;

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
        && source.id == crate::studio_catalog::DEFAULT_UNSPECIFIED_SOURCE_ID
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

fn build_string_mode_params(
    note: &Note,
    median: f64,
    rate: f64,
) -> crate::string_state::StringModeParams {
    let (mut weights, mut decays, pickups) =
        crate::string_state::default_string_mode_params(median);
    for k in 1..=crate::string_state::MODE_COUNT {
        let idx = k - 1;
        if let Some(&w_mult) = note.shape.mode_weights.get(&k) {
            weights[idx] *= w_mult;
        }
        if let Some(&d_override) = note.shape.decay_per_second.get(&k) {
            decays[idx] = d_override;
        }
    }
    crate::string_state::StringModeParams::new(weights, decays, pickups, rate)
}

fn validate_dry_note(
    note: &Note,
    samples: usize,
    rate: f64,
    hop_s: f64,
    err_msg: &'static str,
) -> Result<()> {
    let duration_s = samples as f64 / rate;
    if !(0. ..=duration_s).contains(&note.start)
        || !note.end.is_finite()
        || note.end <= note.start
        || note.end > duration_s + hop_s
        || note.hz.is_empty()
        || note.hz.len() > 90_000
        || note.level_steps.len() != note.hz.len()
        || note.hz.iter().any(|v| !(20. ..=rate * 0.49).contains(v))
        || note.level_steps.iter().any(|v| !(0. ..=10.).contains(v))
        || note
            .shape
            .mode_weights
            .iter()
            .any(|(k, v)| !(1..20).contains(k) || !(0. ..=16.).contains(v))
        || note
            .shape
            .decay_per_second
            .iter()
            .any(|(k, v)| !(1..20).contains(k) || !(0. ..=80.).contains(v))
    {
        return Err(err_msg.into());
    }
    Ok(())
}

/// Collect initial strike strength (`offset == 0`) and sorted mid-note re-picks
/// indexed relative to `base_idx`.
fn collect_note_repicks(
    note: &Note,
    count: usize,
    rate: f64,
    base_idx: usize,
    strict_validate: bool,
) -> Result<(f64, Vec<(usize, f64)>)> {
    let mut initial_strength = 1.0_f64;
    let mut mid_repicks: Vec<(usize, f64)> = Vec::new();
    if count == 0 || !rate.is_finite() || rate <= 0.0 {
        return Ok((initial_strength, mid_repicks));
    }
    if let Some(strikes) = &note.re_picks {
        if strict_validate && strikes.len() > 1024 {
            return Err("Too many re-picks in one event".into());
        }
        mid_repicks.reserve(strikes.len());
        let max_offset_s = (count - 1) as f64 / rate;
        for strike in strikes {
            if strict_validate
                && (!(0. ..=max_offset_s).contains(&strike.offset_s)
                    || !(0. ..=1.5).contains(&strike.strength))
            {
                return Err("Invalid re-pick".into());
            }
            let offset = ((strike.offset_s * rate).round() as usize).min(count - 1);
            if offset == 0 {
                initial_strength += strike.strength;
            } else {
                mid_repicks.push((base_idx + offset, strike.strength));
            }
        }
        mid_repicks.sort_by_key(|&(idx, _)| idx);
    }
    Ok((initial_strength, mid_repicks))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum StringKey {
    Physical(usize),
    NoteDefault(usize),
}

struct PreparedDryNote<'a> {
    start: usize,
    end: usize,
    hz: &'a [f64],
    levels: Vec<f64>,
    params: crate::string_state::StringModeParams,
    initial_strength: f64,
    mid_repicks: Vec<(usize, f64)>,
}

impl Performance {
    pub fn rate(&self) -> u32 {
        self.rate
    }
    pub fn samples(&self) -> usize {
        self.samples
    }
    pub fn hop_s(&self) -> f64 {
        self.hop_s
    }
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }
    pub fn frame_evidence(&self) -> &[FrameEvidence] {
        &self.frame_evidence
    }
    pub fn voice_track(&self) -> Option<&crate::voice_model::VoiceTrack> {
        self.voice_track.as_ref()
    }
}

fn write_dry_samples(rate: u32, y: &[f32], path: &Path) -> Result<()> {
    if y.iter().any(|x| !x.is_finite() || x.abs() >= 1.) {
        return Err("Dry signal exceeds available headroom; reduce cue levels".into());
    }
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let mut out = hound::WavWriter::new(
        std::io::BufWriter::new(file),
        hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )?;
    for &sample in y {
        out.write_sample(sample)?;
    }
    out.finalize()?;
    Ok(())
}

fn build_source_note_modes(
    note: &Note,
    median: f64,
    kind: crate::studio_catalog::SourceRegenKind,
) -> Vec<(f64, f64, f64)> {
    use crate::studio_catalog::SourceRegenKind;
    let fret = (median / 330.).clamp(1., 2.7);
    let pick = (0.175 * fret).clamp(0.16, 0.36);
    let pickup = (0.145 * fret).clamp(0.11, 0.275);
    (1..20)
        .map(|k| {
            let h = k as f64;
            let user_w = note.shape.mode_weights.get(&k).copied().unwrap_or(1.);
            let (base_w, base_d) = match kind {
                SourceRegenKind::Neutral | SourceRegenKind::PluckedElectric => {
                    let sinc = PI * 0.029 * h;
                    let w = (PI * h * pick).sin() * (PI * h * pickup).sin() * sinc.sin()
                        / sinc
                        / h.powf(0.91);
                    (w, 0.71 + 0.39 * h.powf(0.84))
                }
                SourceRegenKind::PluckedAcoustic => {
                    let sinc = PI * 0.022 * h;
                    let comb = (PI * h * 0.14).sin().abs().max(0.28);
                    let w = comb * (sinc.sin() / sinc) / h.powf(0.76);
                    (w, 0.62 + 0.36 * h.powf(0.82))
                }
                SourceRegenKind::PluckedBass => {
                    let w = if k == 1 {
                        1.75
                    } else if k == 2 {
                        1.05
                    } else {
                        0.72 / h.powf(1.52)
                    };
                    (w, 0.55 + 0.42 * h.powf(0.92))
                }
                SourceRegenKind::BowedLow => {
                    let w = (1.0 / h.powf(0.96))
                        * if k == 1 {
                            1.35
                        } else if k <= 4 {
                            1.12
                        } else {
                            0.85
                        };
                    (w, 0.24 + 0.14 * h.powf(0.55))
                }
                SourceRegenKind::BowedHigh => {
                    let w = (1.0 / h.powf(0.82)) * if (3..=9).contains(&k) { 1.18 } else { 0.92 };
                    (w, 0.22 + 0.15 * h.powf(0.58))
                }
                SourceRegenKind::WoodwindFlute => {
                    let w = match k {
                        1 => 2.15,
                        2 => 0.46,
                        3 => 0.18,
                        _ => 0.22 / h.powf(2.35),
                    };
                    (w, 0.20 + 0.12 * h.powf(0.65))
                }
                SourceRegenKind::WoodwindReed => {
                    let odd_even = if k % 2 == 1 { 1.38 } else { 0.54 };
                    let w = odd_even / h.powf(1.04);
                    (w, 0.24 + 0.15 * h.powf(0.60))
                }
                SourceRegenKind::BrassBright => {
                    let bell = if (2..=9).contains(&k) { 1.42 } else { 0.95 };
                    let w = bell / h.powf(0.78);
                    (w, 0.22 + 0.14 * h.powf(0.60))
                }
                SourceRegenKind::BrassWarm => {
                    let w = (if k <= 3 { 1.32 } else { 0.90 }) / h.powf(1.24);
                    (w, 0.24 + 0.16 * h.powf(0.62))
                }
                SourceRegenKind::VoiceMale => {
                    let w = (if k == 1 { 1.25 } else { 1.0 }) / h.powf(1.16);
                    (w, 0.20 + 0.12 * h.powf(0.55))
                }
                SourceRegenKind::VoiceFemale => {
                    let w = (if k == 1 {
                        1.15
                    } else if k <= 5 {
                        1.05
                    } else {
                        0.88
                    }) / h.powf(1.05);
                    (w, 0.20 + 0.12 * h.powf(0.52))
                }
                SourceRegenKind::VoiceEnsemble => {
                    let w = 1.0 / h.powf(1.18);
                    (w, 0.18 + 0.11 * h.powf(0.55))
                }
                SourceRegenKind::KeyboardStruck => {
                    let w = (if k == 1 { 1.3 } else { 1.0 }) / h.powf(0.95);
                    (w, 0.52 + 0.30 * h.powf(0.84))
                }
                SourceRegenKind::KeyboardOrgan => {
                    let drawbar = match k {
                        1 | 2 | 3 | 4 | 6 | 8 => 1.25,
                        _ => 0.45,
                    };
                    let w = drawbar / h.powf(0.88);
                    (w, 0.10 + 0.06 * h.powf(0.45))
                }
                SourceRegenKind::Percussion => {
                    let w = 1.0 / h.powf(0.86);
                    (w, 1.85 + 0.95 * h.powf(0.88))
                }
                SourceRegenKind::AmpCabinet => {
                    let sinc = PI * 0.029 * h;
                    let w = (PI * h * pick).sin() * (PI * h * pickup).sin() * sinc.sin()
                        / sinc
                        / h.powf(0.85);
                    (w, 0.68 + 0.36 * h.powf(0.82))
                }
            };
            let d = note
                .shape
                .decay_per_second
                .get(&k)
                .copied()
                .unwrap_or(base_d);
            (h, base_w * user_w, d)
        })
        .collect()
}

fn apply_source_body_contour(
    buf: &mut [f64],
    rate: f64,
    kind: crate::studio_catalog::SourceRegenKind,
) {
    use crate::studio_catalog::SourceRegenKind;
    if let Some(mut modal_body) =
        crate::acoustics_physics::ModalBodyResonator::for_source(rate, kind)
    {
        modal_body.process_inplace(buf);
    }
    match kind {
        SourceRegenKind::Neutral | SourceRegenKind::PluckedElectric => {}
        SourceRegenKind::PluckedAcoustic => {
            apply_biquad_peaking(buf, rate, 185.0, 1.1, 3.2);
            apply_biquad_peaking(buf, rate, 460.0, 1.2, -2.4);
            apply_biquad_peaking(buf, rate, 3600.0, 0.9, 3.5);
        }
        SourceRegenKind::PluckedBass => {
            apply_biquad_peaking(buf, rate, 115.0, 1.0, 4.5);
            apply_biquad_peaking(buf, rate, 1400.0, 1.2, -3.5);
            apply_biquad_lowpass(buf, rate, 3800.0, 0.707);
        }
        SourceRegenKind::BowedLow => {
            // Broad cello/viola Helmholtz & wood-body warmth + mellow box dip + bow-bridge presence
            apply_biquad_peaking(buf, rate, 175.0, 1.1, 5.2);
            apply_biquad_peaking(buf, rate, 650.0, 1.2, -2.8);
            apply_biquad_peaking(buf, rate, 2100.0, 1.3, 2.4);
            apply_biquad_lowpass(buf, rate, 6200.0, 0.707);
        }
        SourceRegenKind::BowedHigh => {
            apply_biquad_peaking(buf, rate, 320.0, 1.2, 2.6);
            apply_biquad_peaking(buf, rate, 2800.0, 1.4, 4.8);
            apply_biquad_peaking(buf, rate, 6000.0, 0.9, 2.2);
        }
        SourceRegenKind::WoodwindFlute => {
            apply_biquad_peaking(buf, rate, 480.0, 0.9, 2.0);
            apply_biquad_peaking(buf, rate, 4800.0, 1.0, 2.8);
            apply_biquad_lowpass(buf, rate, 7500.0, 0.707);
        }
        SourceRegenKind::WoodwindReed => {
            apply_biquad_peaking(buf, rate, 260.0, 1.1, 2.2);
            apply_biquad_peaking(buf, rate, 1650.0, 1.8, 4.6);
            apply_biquad_lowpass(buf, rate, 6500.0, 0.707);
        }
        SourceRegenKind::BrassBright => {
            apply_biquad_peaking(buf, rate, 240.0, 1.0, -1.8);
            apply_biquad_peaking(buf, rate, 2200.0, 1.4, 5.2);
            apply_biquad_peaking(buf, rate, 4200.0, 1.1, 3.0);
        }
        SourceRegenKind::BrassWarm => {
            apply_biquad_peaking(buf, rate, 280.0, 1.0, 4.0);
            apply_biquad_peaking(buf, rate, 1300.0, 1.3, 2.0);
            apply_biquad_lowpass(buf, rate, 4200.0, 0.707);
        }
        SourceRegenKind::VoiceMale => {
            apply_biquad_peaking(buf, rate, 160.0, 1.1, 3.2);
            apply_biquad_peaking(buf, rate, 500.0, 2.2, 4.5);
            apply_biquad_peaking(buf, rate, 1350.0, 2.4, 3.8);
            apply_biquad_peaking(buf, rate, 2700.0, 2.6, 4.4);
            apply_biquad_lowpass(buf, rate, 8000.0, 0.707);
        }
        SourceRegenKind::VoiceFemale => {
            apply_biquad_peaking(buf, rate, 160.0, 1.0, -5.5);
            apply_biquad_peaking(buf, rate, 680.0, 2.2, 4.8);
            apply_biquad_peaking(buf, rate, 1650.0, 2.4, 4.6);
            apply_biquad_peaking(buf, rate, 3150.0, 2.5, 5.5);
            apply_biquad_peaking(buf, rate, 6000.0, 1.0, 2.8);
        }
        SourceRegenKind::VoiceEnsemble => {
            apply_biquad_peaking(buf, rate, 580.0, 1.8, 3.8);
            apply_biquad_peaking(buf, rate, 1500.0, 2.0, 3.4);
            apply_biquad_peaking(buf, rate, 3000.0, 2.0, 3.2);
            apply_biquad_lowpass(buf, rate, 8500.0, 0.707);
        }
        SourceRegenKind::KeyboardStruck => {
            apply_biquad_peaking(buf, rate, 220.0, 1.0, 2.6);
            apply_biquad_peaking(buf, rate, 2500.0, 1.2, 2.8);
        }
        SourceRegenKind::KeyboardOrgan => {
            apply_biquad_peaking(buf, rate, 900.0, 1.1, 3.4);
            apply_biquad_lowpass(buf, rate, 6000.0, 0.707);
        }
        SourceRegenKind::Percussion => {
            apply_biquad_peaking(buf, rate, 190.0, 1.2, 3.2);
            apply_biquad_peaking(buf, rate, 3600.0, 1.1, 4.2);
        }
        SourceRegenKind::AmpCabinet => {
            apply_biquad_peaking(buf, rate, 130.0, 1.1, 3.2);
            apply_biquad_peaking(buf, rate, 1750.0, 1.1, 4.4);
            apply_biquad_lowpass(buf, rate, 4700.0, 0.85);
        }
    }
}
