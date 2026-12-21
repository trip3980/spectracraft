//! Dry rendering from performance cues, separate from legacy FFT-partial resynthesis.
use crate::{dsp, valid_rate, Result};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    collections::BTreeMap,
    f64::consts::{PI, TAU},
    path::Path,
    sync::OnceLock,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceStatus {
    Supported,
    Uncertain,
    OutOfTarget,
    Silence,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PitchHypothesis {
    pub hz: f64,
    pub score: f64,
    pub explained_fraction: f64,
    pub harmonic_count: usize,
    pub odd_harmonic_ratio: f64,
    pub autocorr: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yin_confidence: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameEvidence {
    pub time_s: f64,
    pub level_rms: f64,
    pub status: EvidenceStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_hz: Option<f64>,
    pub tonal_fraction: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hypotheses: Vec<PitchHypothesis>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PerformanceSummary {
    pub rate: u32,
    pub samples: usize,
    pub duration_s: f64,
    pub hop_s: f64,
    pub note_count: usize,
    pub total_repicks: usize,
    pub overlapping_ring_notes: usize,
    pub supported_frames: usize,
    pub uncertain_frames: usize,
    pub out_of_target_frames: usize,
    pub silence_frames: usize,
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
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub string_id: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub re_picks: Option<Vec<Strike>>,
    pub start: f64,
    pub end: f64,
    pub hz: Vec<f64>,
    pub level_steps: Vec<f64>,
    #[serde(default, rename = "accent")]
    pub _accent: Option<f64>,
    #[serde(default)]
    pub shape: Shape,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Strike {
    pub offset_s: f64,
    pub strength: f64,
}

/// Canonical surgical cue-patch strike entry shared across GPUI desktop, Tauri mobile, and CLI.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
pub struct RepickPatch {
    pub offset_s: f64,
    pub strength: f64,
}

/// Canonical surgical note-level cue patch shared across GPUI desktop, Tauri mobile, and CLI.
///
/// Layered non-destructively via [`DryRenderInstructions`] over immutable [`Performance`] evidence:
/// - Reconstruction produces the cleanest faithful dry performance (`DryRenderInstructions::is_empty()`).
/// - Refinement allows deliberate, reversible musical shaping without mutating measured evidence
///   or manufacturing qualification passes.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct NoteEditPatch {
    pub index: usize,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "gainScale",
        alias = "gain_scale",
        alias = "levelScale"
    )]
    pub level_scale: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "rePicks")]
    pub re_picks: Option<Vec<RepickPatch>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repick: Option<RepickPatch>,
    /// Deliberate pitch offset in cents (`[-2400.0, 2400.0]`) shifting the note's trajectory
    /// while preserving measured bends, slides, micro-timing, and vibrato.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "pitchOffsetCents"
    )]
    pub pitch_offset_cents: Option<f64>,
    /// Explicit concert-pitch MIDI note target (`12..=127`, `A4 = 69 = 440.0 Hz`).
    /// Shifts the note's median center to the target MIDI frequency while preserving internal vibrato/bend contour.
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "targetMidi")]
    pub target_midi: Option<u8>,
    /// Explicit fundamental frequency target in Hz (`[20.0, 20000.0]`, below Nyquist).
    /// Takes precedence over `target_midi` when both are specified; preserves internal vibrato/bend contour.
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "targetHz")]
    pub target_hz: Option<f64>,
    /// Optional user-controlled pull (`[0.0, 1.0]`) toward the note's median pitch center
    /// while preserving macroscopic bends/slides (`> 110` cents). `None` by default.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "pitchCenterBlend"
    )]
    pub pitch_center_blend: Option<f64>,
    /// Modal damping / sustain rate multiplier (`[0.25, 4.0]`; `< 1.0` longer ring, `> 1.0` tighter damping).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "dampingScale"
    )]
    pub damping_scale: Option<f64>,
    /// Reversibly mute this derived note cue without deleting it from immutable `Performance` evidence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muted: Option<bool>,
}

/// Convert concert MIDI note (`12..=127`, `69 = A4 = 440 Hz`) to Hz.
#[inline]
pub fn midi_note_to_hz(midi: u8) -> f64 {
    440.0 * 2.0_f64.powf((f64::from(midi) - 69.0) / 12.0)
}

/// Convert a positive frequency in Hz to `(nearest_midi, cents_deviation)` when within `12..=127`.
#[inline]
pub fn hz_to_nearest_midi_cents(hz: f64) -> Option<(u8, f64)> {
    if !hz.is_finite() || hz <= 0.0 {
        return None;
    }
    let exact = 69.0 + 12.0 * (hz / 440.0).log2();
    let rounded = exact.round().clamp(12.0, 127.0);
    let midi = rounded as u8;
    let target = midi_note_to_hz(midi);
    let cents = 1200.0 * (hz / target).log2();
    Some((midi, cents))
}

impl NoteEditPatch {
    pub fn resolved_explicit_target_hz(&self) -> Option<f64> {
        self.target_hz
            .or_else(|| self.target_midi.map(midi_note_to_hz))
    }

    pub fn has_authoritative_pitch_override(&self) -> bool {
        self.target_hz.is_some()
            || self.target_midi.is_some()
            || self.pitch_offset_cents.is_some_and(|c| c.abs() >= 1e-6)
    }

    pub fn has_any_directive(&self) -> bool {
        self.level_scale.is_some()
            || self.re_picks.is_some()
            || self.repick.is_some()
            || self.pitch_offset_cents.is_some()
            || self.target_midi.is_some()
            || self.target_hz.is_some()
            || self.pitch_center_blend.is_some()
            || self.damping_scale.is_some()
            || self.muted.is_some()
    }

    pub fn is_effectively_neutral(&self, base_repicks_empty: bool) -> bool {
        let lvl_neutral = self.level_scale.is_none_or(|s| (s - 1.0).abs() < 1e-6);
        let rp_neutral = match (&self.re_picks, self.repick) {
            (None, None) => true,
            (Some(list), None) => list.is_empty() && base_repicks_empty,
            _ => false,
        };
        let pitch_neutral = self.pitch_offset_cents.is_none_or(|c| c.abs() < 1e-6)
            && self.target_midi.is_none()
            && self.target_hz.is_none();
        let blend_neutral = self.pitch_center_blend.is_none_or(|b| b.abs() < 1e-6);
        let damp_neutral = self.damping_scale.is_none_or(|d| (d - 1.0).abs() < 1e-6);
        let mute_neutral = !self.muted.unwrap_or(false);
        lvl_neutral && rp_neutral && pitch_neutral && blend_neutral && damp_neutral && mute_neutral
    }
}

/// Current serialization schema version for [`DryRenderInstructions`].
pub const DRY_RENDER_INSTRUCTIONS_VERSION: u32 = 1;

/// Versioned, serializable Stage 1/2 rendering instructions layered over an immutable
/// measured [`Performance`] evidence packet (`SC-LIB-005`, Audit `A03`).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DryRenderInstructions {
    pub version: u32,
    pub parent_evidence_sha256: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub note_patches: Vec<NoteEditPatch>,
}

impl DryRenderInstructions {
    pub fn new(parent_evidence_sha256: String) -> Self {
        Self {
            version: DRY_RENDER_INSTRUCTIONS_VERSION,
            parent_evidence_sha256,
            note_patches: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.note_patches.is_empty()
    }

    /// Look up any active refinement patch for `note_index` without duplicating storage.
    pub fn patch_for_note(&self, note_index: usize) -> Option<&NoteEditPatch> {
        self.note_patches.iter().find(|p| p.index == note_index)
    }

    /// Remove any refinement patch for `note_index`, returning `true` if a patch was removed.
    pub fn remove_patch(&mut self, note_index: usize) -> bool {
        let before = self.note_patches.len();
        self.note_patches.retain(|p| p.index != note_index);
        self.note_patches.len() != before
    }

    pub fn instructions_sha256(&self) -> Result<String> {
        let bytes = serde_json::to_vec(self)?;
        Ok(crate::digest::sha256(&bytes))
    }

    pub fn validate_for(
        &self,
        perf: &Performance,
        expected_evidence_sha: Option<&str>,
    ) -> Result<()> {
        if self.version != DRY_RENDER_INSTRUCTIONS_VERSION {
            return Err(format!(
                "Unsupported DryRenderInstructions schema version {} (expected {})",
                self.version, DRY_RENDER_INSTRUCTIONS_VERSION
            )
            .into());
        }
        if self.parent_evidence_sha256.len() != 64
            || !self
                .parent_evidence_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
        {
            return Err("DryRenderInstructions parent_evidence_sha256 must be 64 hex chars".into());
        }
        if let Some(exp) = expected_evidence_sha {
            if self.parent_evidence_sha256 != exp {
                return Err(
                    "DryRenderInstructions parent_evidence_sha256 does not match active evidence"
                        .into(),
                );
            }
        }
        if self.note_patches.len() > perf.notes.len().max(1) {
            return Err("DryRenderInstructions note_patches exceed note count".into());
        }
        for patch in &self.note_patches {
            validate_note_patch_for_performance(perf, patch)?;
        }
        Ok(())
    }

    /// Validate and merge a [`NoteEditPatch`] into this instruction set without mutating `perf`.
    pub fn upsert_patch(&mut self, perf: &Performance, patch: NoteEditPatch) -> Result<()> {
        validate_note_patch_for_performance(perf, &patch)?;
        let note = &perf.notes[patch.index];
        let dur = (note.end - note.start).max(0.0);
        let base_repicks_empty = note.re_picks.as_ref().is_none_or(Vec::is_empty);

        let incoming_repicks: Option<Vec<RepickPatch>> = if let Some(ref list) = patch.re_picks {
            Some(list.clone())
        } else {
            patch.repick.map(|rp| vec![rp])
        };
        let normalized_repicks = incoming_repicks.map(|list| {
            let mut clean: Vec<RepickPatch> = list
                .into_iter()
                .take(64)
                .filter(|s| {
                    s.offset_s.is_finite()
                        && s.strength.is_finite()
                        && s.offset_s >= 0.0
                        && s.offset_s < dur
                        && s.strength >= 0.0
                        && s.strength <= 1.5
                })
                .collect();
            clean.sort_by(|a, b| a.offset_s.total_cmp(&b.offset_s));
            clean
        });

        let norm_pitch = patch.pitch_offset_cents.and_then(|c| {
            let cl = c.clamp(-2400.0, 2400.0);
            (cl.abs() >= 1e-6).then_some(cl)
        });
        let max_nyquist_hz = (f64::from(perf.rate) * 0.48).max(400.0);
        let norm_target_midi = patch.target_midi.map(|m| m.clamp(12, 127));
        let norm_target_hz = patch
            .target_hz
            .map(|h| h.clamp(20.0, max_nyquist_hz.min(20_000.0)));
        let norm_blend = patch.pitch_center_blend.and_then(|b| {
            let cl = b.clamp(0.0, 1.0);
            (cl >= 1e-6).then_some(cl)
        });
        let norm_damp = patch.damping_scale.and_then(|d| {
            let cl = d.clamp(0.25, 4.0);
            ((cl - 1.0).abs() >= 1e-6).then_some(cl)
        });

        if let Some(pos) = self
            .note_patches
            .iter()
            .position(|p| p.index == patch.index)
        {
            let existing = &mut self.note_patches[pos];
            if let Some(delta_scale) = patch.level_scale {
                let prev = existing.level_scale.unwrap_or(1.0);
                existing.level_scale = Some((prev * delta_scale.clamp(0.0, 2.0)).clamp(0.0, 2.0));
            }
            if let Some(rp) = normalized_repicks {
                existing.re_picks = Some(rp);
                existing.repick = None;
            }
            if patch.pitch_offset_cents.is_some() {
                existing.pitch_offset_cents = norm_pitch;
            }
            if patch.target_midi.is_some() {
                existing.target_midi = norm_target_midi;
                if patch.target_hz.is_none() {
                    existing.target_hz = None;
                }
            }
            if patch.target_hz.is_some() {
                existing.target_hz = norm_target_hz;
                if patch.target_midi.is_none() {
                    existing.target_midi = None;
                }
            }
            if patch.pitch_center_blend.is_some() {
                existing.pitch_center_blend = norm_blend;
            }
            if patch.damping_scale.is_some() {
                existing.damping_scale = norm_damp;
            }
            if let Some(m) = patch.muted {
                existing.muted = m.then_some(true);
            }
            if existing.is_effectively_neutral(base_repicks_empty) {
                self.note_patches.remove(pos);
            }
        } else {
            let candidate = NoteEditPatch {
                index: patch.index,
                level_scale: patch.level_scale.map(|s| s.clamp(0.0, 2.0)),
                re_picks: normalized_repicks,
                repick: None,
                pitch_offset_cents: norm_pitch,
                target_midi: norm_target_midi,
                target_hz: norm_target_hz,
                pitch_center_blend: norm_blend,
                damping_scale: norm_damp,
                muted: patch.muted.and_then(|m| m.then_some(true)),
            };
            if !candidate.is_effectively_neutral(base_repicks_empty) {
                self.note_patches.push(candidate);
                self.note_patches.sort_by_key(|p| p.index);
            }
        }
        Ok(())
    }
}

fn validate_note_patch_for_performance(perf: &Performance, patch: &NoteEditPatch) -> Result<()> {
    if patch.index >= perf.notes.len() {
        return Err(format!(
            "Note patch index {} out of bounds (note count {})",
            patch.index,
            perf.notes.len()
        )
        .into());
    }
    if !patch.has_any_directive() {
        return Err(
            "Note patch must specify at least one refinement field (level_scale, re_picks, pitch_offset_cents, target_midi, target_hz, pitch_center_blend, damping_scale, or muted)"
                .into(),
        );
    }
    if let Some(scale) = patch.level_scale {
        if !scale.is_finite() || scale < 0.0 {
            return Err("Note patch level_scale must be finite and non-negative".into());
        }
    }
    if let Some(cents) = patch.pitch_offset_cents {
        if !cents.is_finite() || !(-2400.0..=2400.0).contains(&cents) {
            return Err(
                "Note patch pitch_offset_cents must be finite within [-2400, 2400] cents".into(),
            );
        }
        if perf.notes[patch.index].shape.unpitched_transient && cents.abs() > 1e-6 {
            return Err(
                "Pitch offset is only supported on pitched notes, not unpitched percussion transients"
                    .into(),
            );
        }
    }
    let max_nyquist_hz = (f64::from(perf.rate) * 0.48).max(400.0);
    if let Some(midi) = patch.target_midi {
        if !(12..=127).contains(&midi) {
            return Err("Note patch target_midi must be within [12, 127]".into());
        }
        if perf.notes[patch.index].shape.unpitched_transient {
            return Err(
                "Explicit target_midi is only supported on pitched notes, not unpitched percussion transients"
                    .into(),
            );
        }
        if midi_note_to_hz(midi) > max_nyquist_hz {
            return Err("Note patch target_midi exceeds sample-rate Nyquist limit".into());
        }
    }
    if let Some(thz) = patch.target_hz {
        if !thz.is_finite() || !(20.0..=max_nyquist_hz.min(20_000.0)).contains(&thz) {
            return Err(
                "Note patch target_hz must be finite within [20.0 Hz, Nyquist*0.96]".into(),
            );
        }
        if perf.notes[patch.index].shape.unpitched_transient {
            return Err(
                "Explicit target_hz is only supported on pitched notes, not unpitched percussion transients"
                    .into(),
            );
        }
    }
    if let Some(blend) = patch.pitch_center_blend {
        if !blend.is_finite() || !(0.0..=1.0).contains(&blend) {
            return Err("Note patch pitch_center_blend must be finite within [0.0, 1.0]".into());
        }
        if perf.notes[patch.index].shape.unpitched_transient && blend > 1e-6 {
            return Err(
                "Pitch center blend is only supported on pitched notes, not unpitched percussion transients"
                    .into(),
            );
        }
    }
    if let Some(damp) = patch.damping_scale {
        if !damp.is_finite() || !(0.25..=4.0).contains(&damp) {
            return Err("Note patch damping_scale must be finite within [0.25, 4.0]".into());
        }
    }
    let has_repick =
        patch.repick.is_some() || patch.re_picks.as_ref().is_some_and(|list| !list.is_empty());
    if (perf.voice_track.is_some() || perf.notes[patch.index].shape.unpitched_transient)
        && has_repick
    {
        return Err(
            "Additive re-pick is only supported on discrete pitched instrument models, not solo voice or unpitched percussion"
                .into(),
        );
    }
    if let Some(rp) = patch.repick {
        if !rp.offset_s.is_finite() || !rp.strength.is_finite() {
            return Err("Note patch repick parameters must be finite".into());
        }
    }
    if let Some(ref list) = patch.re_picks {
        if list
            .iter()
            .any(|rp| !rp.offset_s.is_finite() || !rp.strength.is_finite())
        {
            return Err("Note patch re_picks parameters must be finite".into());
        }
    }
    Ok(())
}

fn default_unit_scale() -> f64 {
    1.0
}

/// Canonical per-note summary serialized identically across GPUI desktop, Tauri mobile, and CLI.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct NoteSummaryReport {
    pub index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub string_id: Option<usize>,
    pub start: f64,
    pub end: f64,
    pub duration_s: f64,
    pub median_hz: f64,
    pub min_hz: f64,
    pub max_hz: f64,
    pub peak_level: f64,
    pub re_picks: Vec<Strike>,
    pub frames: usize,
    pub uncertain_overlap_count: usize,
    #[serde(default = "default_unit_scale")]
    pub level_scale: f64,
    #[serde(default)]
    pub pitch_offset_cents: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_midi: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_hz: Option<f64>,
    #[serde(default)]
    pub pitch_center_blend: f64,
    #[serde(default = "default_unit_scale")]
    pub damping_scale: f64,
    #[serde(default)]
    pub muted: bool,
    /// Total contextual pitch shift in cents applied by `A1` (`Automatic Pitch Placement = On`) and/or `Note Consistency` (`0.0` in `A0`).
    #[serde(default)]
    pub auto_placement_cents: f64,
    /// Portion of contextual pitch shift in cents contributed specifically by `Note Consistency` (`Profile B`, `0.0` when `Off`).
    #[serde(default)]
    pub consistency_shift_cents: f64,
    /// Explicit abstention / skip reason when `A1` or `Note Consistency` leaves a note untouched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interpretation_skip_reason: Option<String>,
    /// Indices of simultaneous pitched notes overlapping this note by >= 25 ms (polyphonic chord/dyad group).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chord_member_indices: Vec<usize>,
}

impl NoteSummaryReport {
    /// Neutral (`A0`) interpreted contour median pitch in Hz prior to contextual `A1`/`Note Consistency` shifts.
    pub fn neutral_interpreted_hz(&self) -> f64 {
        self.median_hz
    }

    /// Contextually selected pitch in Hz after `A1` Automatic Pitch Placement and/or `Note Consistency` shifts.
    pub fn contextual_selected_hz(&self) -> f64 {
        self.median_hz * 2.0_f64.powf(self.auto_placement_cents / 1200.0)
    }

    /// Human-readable label for the manual note patch stage (`MIDI`, `Hz`, `Offset`, or untouched `Contour`).
    pub fn manual_target_label(&self) -> String {
        if let Some(midi) = self.target_midi {
            format!("MIDI {midi} ({:+.0}c)", self.pitch_offset_cents)
        } else if let Some(hz) = self.target_hz {
            format!("{hz:.1} Hz ({:+.0}c)", self.pitch_offset_cents)
        } else if self.pitch_offset_cents.abs() > 0.05 {
            format!("Offset {:+.1}c", self.pitch_offset_cents)
        } else {
            "Contour".to_owned()
        }
    }

    /// Effective requested synthesis frequency in Hz sent to the Stage 1 generator (`Req`, distinct from measured rendered audio).
    pub fn effective_requested_hz(&self, reference_a4_hz: f64) -> f64 {
        let a4 = if reference_a4_hz.is_finite() {
            reference_a4_hz.clamp(415.0, 466.0)
        } else {
            440.0
        };
        let base_hz = if let Some(midi) = self.target_midi {
            a4 * 2.0_f64.powf((f64::from(midi) - 69.0) / 12.0)
        } else if let Some(hz) = self.target_hz {
            hz
        } else {
            self.contextual_selected_hz()
        };
        base_hz * 2.0_f64.powf(self.pitch_offset_cents / 1200.0)
    }
}

fn is_false(v: &bool) -> bool {
    !*v
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Shape {
    pub mode_weights: BTreeMap<usize, f64>,
    pub decay_per_second: BTreeMap<usize, f64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub unpitched_transient: bool,
}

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

    /// Fundamental pitch detection bounds `(min_f0_hz, max_f0_hz)` when the capability tracks F0.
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

    /// High-pass DC/rumble filter cutoff (Hz) applied prior to F0 estimation when applicable.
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

    /// Whether additive Stage 1 note `re_picks` patches are supported by this capability.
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

/// Acoustic meaning of `SourceEntry::published_range_hz` in `source-profiles-138.json`.
/// Keeps fundamental pitch compasses strictly separate from cabinet passbands, broadband
/// percussion energy bands, and unvoiced whisper turbulence bands.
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

/// Authoritative Rust capability, acoustic-range, renderer, and scope descriptor for a catalog entry.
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

fn is_tuned_chromatic_percussion_id(id: &str) -> bool {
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

/// Return whether the given capability class actually implements a manifest capability requirement.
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
            )
        }
        "unpitched_transient_hits" => {
            matches!(cap, SourceAnalysisCapability::UnpitchedPercussionTransient)
        }
        _ => false,
    }
}

fn interp(x: &[f64], t: f64) -> f64 {
    let i = t as usize;
    if i >= x.len() - 1 {
        return x[x.len() - 1];
    }
    let a = t - i as f64;
    x[i] + a * (x[i + 1] - x[i])
}

fn smooth_kernel() -> &'static [f64; 17] {
    static KERNEL: OnceLock<[f64; 17]> = OnceLock::new();
    KERNEL.get_or_init(|| {
        let mut weights = [0.0_f64; 17];
        let mut sum = 0.0_f64;
        for (j, slot) in weights.iter_mut().enumerate() {
            let k = j as i32 - 8;
            let w = (-f64::from(k * k) / 8.0).exp();
            *slot = w;
            sum += w;
        }
        let inv_sum = 1.0 / sum;
        for w in &mut weights {
            *w *= inv_sum;
        }
        weights
    })
}

fn smooth(x: &[f64]) -> Vec<f64> {
    let kernel = smooth_kernel();
    let len = x.len() as isize;
    let period = 2 * len;
    (0..x.len())
        .map(|i| {
            let base = i as isize - 8;
            let mut acc = 0.0_f64;
            for (j, &w) in kernel.iter().enumerate() {
                let k = (base + j as isize).rem_euclid(period);
                let idx = if k < len { k } else { period - 1 - k } as usize;
                acc += w * x[idx];
            }
            acc
        })
        .collect()
}

fn median_of_slice(values: &[f64]) -> f64 {
    let n = values.len();
    debug_assert!(n > 0);
    let mut scratch = values.to_vec();
    let hi_idx = n / 2;
    let (_, &mut hi, _) = scratch.select_nth_unstable_by(hi_idx, f64::total_cmp);
    if n.is_multiple_of(2) {
        let lo = scratch[..hi_idx]
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        (lo + hi) * 0.5
    } else {
        hi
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
        || note.level_steps.iter().any(|v| !(0. ..=4.).contains(v))
        || note
            .shape
            .mode_weights
            .iter()
            .any(|(k, v)| !(1..20).contains(k) || !(0. ..=4.).contains(v))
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
    /// Apply bounded note-level `level_scale` and `re_picks` surgical patches directly to a typed
    /// `Performance` packet and re-validate the source-free contract.
    /// Note: interactive `AppSession` workflows keep `Performance` immutable via
    /// [`DryRenderInstructions`]; this mutating helper serves direct CLI/IPC `render-cues` callers
    /// and internal temporary synthesis clones.
    pub fn apply_note_patches(&mut self, patches: &[NoteEditPatch]) -> Result<()> {
        for patch in patches {
            validate_note_patch_for_performance(self, patch)?;
        }
        let is_voice = self.voice_track.is_some();
        let max_nyquist_hz = (f64::from(self.rate) * 0.48).max(400.0);
        for patch in patches {
            let note = &mut self.notes[patch.index];
            let note_start = note.start;
            let note_end = note.end;
            let is_muted = patch.muted.unwrap_or(false);
            let raw_scale = if is_muted {
                Some(0.0)
            } else {
                patch.level_scale
            };
            let mut applied_scale: Option<f64> = None;
            if let Some(rs) = raw_scale {
                let scale = rs.clamp(0.0, 2.0);
                applied_scale = Some(scale);
                if (scale - 1.0).abs() > 1e-6 {
                    for lv in &mut note.level_steps {
                        if lv.is_finite() {
                            *lv = (*lv * scale).clamp(0.0, 3.85);
                        }
                    }
                }
            }

            if !note.shape.unpitched_transient && !note.hz.is_empty() {
                if let Some(target_hz_raw) = patch.resolved_explicit_target_hz() {
                    let target_hz = target_hz_raw.clamp(20.0, max_nyquist_hz);
                    let mut sorted: Vec<f64> = note
                        .hz
                        .iter()
                        .copied()
                        .filter(|v| v.is_finite() && *v > 0.0)
                        .collect();
                    sorted.sort_by(f64::total_cmp);
                    if !sorted.is_empty() {
                        let base_med = sorted[sorted.len() / 2];
                        if base_med > 0.0 {
                            let target_ratio = target_hz / base_med;
                            for hz in &mut note.hz {
                                if hz.is_finite() && *hz > 0.0 {
                                    *hz = (*hz * target_ratio).clamp(20.0, max_nyquist_hz);
                                }
                            }
                        }
                    }
                }
                if let Some(blend_raw) = patch.pitch_center_blend {
                    let blend = blend_raw.clamp(0.0, 1.0);
                    if blend > 1e-6 {
                        let mut sorted: Vec<f64> = note
                            .hz
                            .iter()
                            .copied()
                            .filter(|v| v.is_finite() && *v > 0.0)
                            .collect();
                        sorted.sort_by(f64::total_cmp);
                        if !sorted.is_empty() {
                            let med = sorted[sorted.len() / 2];
                            let p15 = sorted[sorted.len() / 7];
                            let p85 = sorted[(sorted.len() * 6) / 7];
                            let macro_span_cents = (1200.0 * (p85 / p15.max(1e-6)).log2()).abs();
                            // Preserve macroscopic bends/slides (> 115 cents) by blending locally
                            // around a 5-frame moving center when a note is an intentional slide/bend.
                            if macro_span_cents > 115.0 && note.hz.len() >= 5 {
                                let orig = note.hz.clone();
                                for (k, hz) in note.hz.iter_mut().enumerate() {
                                    if hz.is_finite() && *hz > 0.0 {
                                        let lo = k.saturating_sub(2);
                                        let hi = (k + 2).min(orig.len() - 1);
                                        let local_c = orig[lo..=hi].iter().sum::<f64>()
                                            / (hi - lo + 1) as f64;
                                        *hz = (local_c
                                            * (*hz / local_c.max(1e-6)).powf(1.0 - blend * 0.65))
                                        .clamp(20.0, max_nyquist_hz);
                                    }
                                }
                            } else {
                                for hz in &mut note.hz {
                                    if hz.is_finite() && *hz > 0.0 {
                                        *hz = (med * (*hz / med).powf(1.0 - blend))
                                            .clamp(20.0, max_nyquist_hz);
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(cents_raw) = patch.pitch_offset_cents {
                    let cents = cents_raw.clamp(-2400.0, 2400.0);
                    if cents.abs() > 1e-6 {
                        let ratio = 2.0_f64.powf(cents / 1200.0);
                        for hz in &mut note.hz {
                            if hz.is_finite() && *hz > 0.0 {
                                *hz = (*hz * ratio).clamp(20.0, max_nyquist_hz);
                            }
                        }
                    }
                }
            }

            if let Some(damp_raw) = patch.damping_scale {
                let damp = damp_raw.clamp(0.25, 4.0);
                if (damp - 1.0).abs() > 1e-6 {
                    for k in 1..20usize {
                        let h = k as f64;
                        let base_d = note
                            .shape
                            .decay_per_second
                            .get(&k)
                            .copied()
                            .unwrap_or_else(|| 0.65 + 0.35 * h.powf(0.82));
                        note.shape
                            .decay_per_second
                            .insert(k, (base_d * damp).clamp(0.02, 24.0));
                    }
                    let n_steps = note.level_steps.len();
                    if n_steps >= 3 && !is_muted {
                        for (idx_s, lv) in note.level_steps.iter_mut().enumerate() {
                            if lv.is_finite() {
                                let frac = idx_s as f64 / (n_steps - 1) as f64;
                                let env_tilt = (1.0 - (damp - 1.0) * 0.28 * frac).clamp(0.18, 1.55);
                                *lv = (*lv * env_tilt).clamp(0.0, 3.85);
                            }
                        }
                    }
                }
            }

            let dur = (note_end - note_start).max(0.0);
            let incoming: Option<Vec<RepickPatch>> = if let Some(ref list) = patch.re_picks {
                Some(list.clone())
            } else {
                patch.repick.map(|rp| vec![rp])
            };
            if let Some(list) = incoming {
                let mut clean: Vec<Strike> = list
                    .into_iter()
                    .take(64)
                    .filter(|s| {
                        s.offset_s.is_finite()
                            && s.strength.is_finite()
                            && s.offset_s >= 0.0
                            && s.offset_s < dur
                            && s.strength >= 0.0
                            && s.strength <= 1.5
                    })
                    .map(|s| Strike {
                        offset_s: s.offset_s,
                        strength: s.strength,
                    })
                    .collect();
                clean.sort_by(|a, b| a.offset_s.total_cmp(&b.offset_s));
                note.re_picks = if clean.is_empty() { None } else { Some(clean) };
            }
            if is_voice {
                if let Some(track) = self.voice_track.as_mut() {
                    let lo = note_start - 1e-6;
                    let hi = note_end + 1e-6;
                    let explicit_target = patch
                        .resolved_explicit_target_hz()
                        .map(|h| h.clamp(20.0, max_nyquist_hz));
                    let pitch_ratio = patch
                        .pitch_offset_cents
                        .map(|c| 2.0_f64.powf(c.clamp(-2400.0, 2400.0) / 1200.0))
                        .unwrap_or(1.0);
                    let blend = patch.pitch_center_blend.unwrap_or(0.0).clamp(0.0, 1.0);
                    let damp = patch.damping_scale.unwrap_or(1.0).clamp(0.25, 4.0);
                    let mut note_f0s: Vec<f64> = if blend > 1e-6 || explicit_target.is_some() {
                        track
                            .frames
                            .iter()
                            .filter_map(|fr| {
                                let t = f64::from(fr.time_s);
                                (t >= lo && t <= hi)
                                    .then_some(fr.f0_hz.map(f64::from))
                                    .flatten()
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                    note_f0s.sort_by(f64::total_cmp);
                    let med_f0 = if note_f0s.is_empty() {
                        0.0
                    } else {
                        note_f0s[note_f0s.len() / 2]
                    };
                    let target_ratio = match explicit_target {
                        Some(thz) if med_f0 > 0.0 => thz / med_f0,
                        _ => 1.0,
                    };

                    for fr in &mut track.frames {
                        let t = f64::from(fr.time_s);
                        if t >= lo && t <= hi {
                            if let Some(scale) = applied_scale {
                                if (scale - 1.0).abs() > 1e-6 {
                                    let scaled =
                                        (f64::from(fr.rms) * scale).clamp(0.0, 3.85) as f32;
                                    if scaled <= 1e-7 {
                                        fr.rms = 0.0;
                                        fr.state = crate::voice_model::VoiceFrameState::Silence;
                                        fr.f0_hz = None;
                                        fr.voicing_confidence = 0.0;
                                        continue;
                                    } else {
                                        fr.rms = scaled;
                                    }
                                }
                            }
                            if (damp - 1.0).abs() > 1e-6 && dur > 1e-4 && fr.rms > 1e-7 {
                                let frac = ((t - note_start) / dur).clamp(0.0, 1.0);
                                let env_tilt = (1.0 - (damp - 1.0) * 0.28 * frac).clamp(0.18, 1.55);
                                fr.rms = (f64::from(fr.rms) * env_tilt).clamp(1e-6, 3.85) as f32;
                            }
                            if let Some(f0) = fr.f0_hz {
                                let mut f_val = f64::from(f0) * target_ratio;
                                let eff_med = med_f0 * target_ratio;
                                if blend > 1e-6 && eff_med > 0.0 {
                                    f_val = eff_med * (f_val / eff_med).powf(1.0 - blend);
                                }
                                if (pitch_ratio - 1.0).abs() > 1e-6 {
                                    f_val *= pitch_ratio;
                                }
                                fr.f0_hz = Some(f_val.clamp(
                                    crate::voice_model::SOLO_VOICE_MIN_F0_HZ * 0.82,
                                    max_nyquist_hz * 0.88,
                                ) as f32);
                            }
                        }
                    }
                }
            }
        }
        self.validate_source_free_packet()
    }

    /// Return sorted note indices (including `note_index`) that overlap `notes[note_index]` by
    /// `>= 25 ms` on pitched material, exposing simultaneous chord/dyad members on single-source
    /// polyphonic passages (guitar chords, double-stops, keyboard voicings).
    pub fn overlapping_chord_notes(&self, note_index: usize) -> Vec<usize> {
        let Some(anchor) = self.notes.get(note_index) else {
            return Vec::new();
        };
        if anchor.shape.unpitched_transient {
            return vec![note_index];
        }
        let min_overlap = (self.hop_s * 3.0).max(0.025);
        self.notes
            .iter()
            .enumerate()
            .filter_map(|(idx, cand)| {
                if cand.shape.unpitched_transient {
                    return None;
                }
                if idx == note_index {
                    return Some(idx);
                }
                let ov_start = anchor.start.max(cand.start);
                let ov_end = anchor.end.min(cand.end);
                (ov_end - ov_start >= min_overlap).then_some(idx)
            })
            .collect()
    }

    /// Compute derived per-note pitch shifts in cents for Automatic Pitch Placement (`A1`) and/or
    /// optional `Note Consistency` (`SPECTRACRAFT_SPEC.md` §04) without mutating `self`.
    ///
    /// Invariants enforced:
    /// Detailed non-destructive diagnostics for `A1` Automatic Pitch Placement and `Profile B`
    /// Note Consistency (`Priority 5`), including inferred tuning, evidence-supported scale root
    /// suggestion, per-note shifts, and skipped-note feedback.
    pub fn evaluate_pitch_interpretation(
        &self,
        voicing: &VoicingControls,
        instructions: Option<&DryRenderInstructions>,
    ) -> PitchInterpretationDiagnostics {
        let n = self.notes.len();
        let cfg = voicing.pitch_interpretation.validated();
        let run_a1 = voicing.pitch_placement_mode == PitchPlacementMode::On;
        let run_consistency = cfg.note_consistency_enabled && cfg.note_consistency_strength > 1e-6;
        let mut diag = PitchInterpretationDiagnostics {
            total_shifts_cents: vec![0.0_f64; n],
            a1_shifts_cents: vec![0.0_f64; n],
            consistency_shifts_cents: vec![0.0_f64; n],
            skip_reasons: vec![None; n],
            inferred_tuning_cents: 0.0,
            suggested_scale_root_pc: None,
            placed_note_count: 0,
            consistency_adjusted_count: 0,
            skipped_uncertain_count: 0,
            skipped_bend_count: 0,
            skipped_manual_override_count: 0,
            skipped_deadband_count: 0,
        };
        if n == 0 {
            return diag;
        }

        struct NoteCtx {
            pitched: bool,
            muted: bool,
            manual_override: bool,
            med_hz: f64,
            macro_span_cents: f64,
            dur_s: f64,
            confidence: f64,
            uncertain_frac: f64,
        }

        let mut ctx = Vec::with_capacity(n);
        for (idx, note) in self.notes.iter().enumerate() {
            let patch_opt =
                instructions.and_then(|ins| ins.note_patches.iter().find(|p| p.index == idx));
            let muted = patch_opt.and_then(|p| p.muted).unwrap_or(false);
            let manual_override =
                muted || patch_opt.is_some_and(NoteEditPatch::has_authoritative_pitch_override);
            if note.shape.unpitched_transient || note.hz.is_empty() {
                ctx.push(NoteCtx {
                    pitched: false,
                    muted,
                    manual_override,
                    med_hz: 0.0,
                    macro_span_cents: 0.0,
                    dur_s: 0.0,
                    confidence: 0.0,
                    uncertain_frac: 1.0,
                });
                continue;
            }
            let mut sorted: Vec<f64> = note
                .hz
                .iter()
                .copied()
                .filter(|v| v.is_finite() && *v > 0.0)
                .collect();
            sorted.sort_by(f64::total_cmp);
            if sorted.is_empty() {
                ctx.push(NoteCtx {
                    pitched: false,
                    muted,
                    manual_override,
                    med_hz: 0.0,
                    macro_span_cents: 0.0,
                    dur_s: 0.0,
                    confidence: 0.0,
                    uncertain_frac: 1.0,
                });
                continue;
            }
            let med_hz = sorted[sorted.len() / 2];
            let p15 = sorted[sorted.len() / 7];
            let p85 = sorted[(sorted.len() * 6) / 7];
            let macro_span_cents = (1200.0 * (p85 / p15.max(1e-6)).log2()).abs();
            let dur_s = (note.end - note.start).max(self.hop_s);

            let (confidence, uncertain_frac) = if !self.frame_evidence.is_empty() {
                let mut total_fe = 0usize;
                let mut supp_fe = 0usize;
                let mut unc_fe = 0usize;
                let mut tonal_sum = 0.0_f64;
                for fe in &self.frame_evidence {
                    if fe.time_s >= note.start - 1e-6 && fe.time_s <= note.end + 1e-6 {
                        total_fe += 1;
                        match fe.status {
                            EvidenceStatus::Supported => {
                                supp_fe += 1;
                                tonal_sum += fe.tonal_fraction.clamp(0.0, 1.0);
                            }
                            EvidenceStatus::Uncertain => unc_fe += 1,
                            EvidenceStatus::OutOfTarget | EvidenceStatus::Silence => {}
                        }
                    }
                }
                if total_fe > 0 {
                    let supp_ratio = supp_fe as f64 / total_fe as f64;
                    let mean_tonal = if supp_fe > 0 {
                        tonal_sum / supp_fe as f64
                    } else {
                        0.0
                    };
                    (
                        (0.55 * supp_ratio + 0.45 * mean_tonal).clamp(0.0, 1.0),
                        unc_fe as f64 / total_fe as f64,
                    )
                } else {
                    (0.75, 0.0)
                }
            } else {
                (0.75, 0.0)
            };

            ctx.push(NoteCtx {
                pitched: true,
                muted,
                manual_override,
                med_hz,
                macro_span_cents,
                dur_s,
                confidence,
                uncertain_frac,
            });
        }

        // Compute whole-track pitch-class histogram for evidence-supported root/scale suggestion.
        let base_a4 = cfg.reference_a4_hz;
        let mut raw_pc_weights = [0.0_f64; 12];
        let mut total_pc_weight = 0.0_f64;
        for c in &ctx {
            if c.pitched
                && c.uncertain_frac <= 0.45
                && c.macro_span_cents <= cfg.preserve_bend_slide_threshold_cents
            {
                let exact_m = 69.0 + 12.0 * (c.med_hz / base_a4).log2();
                let nearest = exact_m.round().clamp(12.0, 127.0) as usize;
                let w = c.dur_s * c.confidence.max(0.25);
                raw_pc_weights[nearest % 12] += w;
                total_pc_weight += w;
            }
        }
        if total_pc_weight >= 0.25 {
            const MAJOR_DEGREES: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
            let mut best_root = 0_u8;
            let mut best_in_scale = 0.0_f64;
            for root in 0..12_usize {
                let in_w: f64 = MAJOR_DEGREES
                    .iter()
                    .map(|&deg| raw_pc_weights[(root + deg) % 12])
                    .sum();
                if in_w > best_in_scale {
                    best_in_scale = in_w;
                    best_root = root as u8;
                }
            }
            if best_in_scale / total_pc_weight >= 0.70 {
                diag.suggested_scale_root_pc = Some(best_root);
            }
        }

        if !run_a1 && !run_consistency {
            return diag;
        }

        for i in 0..n {
            let c = &ctx[i];
            if !c.pitched {
                diag.skip_reasons[i] = Some("unpitched_transient".to_owned());
            } else if c.muted {
                diag.skipped_manual_override_count += 1;
                diag.skip_reasons[i] = Some("muted".to_owned());
            } else if c.manual_override {
                diag.skipped_manual_override_count += 1;
                diag.skip_reasons[i] = Some("manual_pitch_override".to_owned());
            } else if c.uncertain_frac > 0.45 {
                diag.skipped_uncertain_count += 1;
                diag.skip_reasons[i] = Some("high_frame_uncertainty".to_owned());
            } else if c.macro_span_cents > cfg.preserve_bend_slide_threshold_cents {
                diag.skipped_bend_count += 1;
                diag.skip_reasons[i] = Some("preserved_bend_or_slide".to_owned());
            }
        }

        if run_a1 {
            // Estimate whole-track concert tuning offset `[-35, +35]` cents relative to `cfg.reference_a4_hz`
            // and 12-pitch-class weights strictly from high-confidence, non-bend pitched notes.
            let mut tuning_samples: Vec<(f64, f64)> = Vec::new();
            for c in &ctx {
                if c.pitched
                    && c.confidence >= cfg.min_placement_confidence
                    && c.uncertain_frac <= 0.45
                    && c.macro_span_cents <= cfg.preserve_bend_slide_threshold_cents
                {
                    let exact_midi = 69.0 + 12.0 * (c.med_hz / base_a4).log2();
                    let nearest_midi = exact_midi.round();
                    if (12.0..=127.0).contains(&nearest_midi) {
                        let cents_dev = (exact_midi - nearest_midi) * 100.0;
                        if cents_dev.abs() <= 42.0 {
                            tuning_samples.push((cents_dev, c.dur_s * c.confidence));
                        }
                    }
                }
            }
            let track_tuning_cents = if !tuning_samples.is_empty() {
                tuning_samples.sort_by(|a, b| a.0.total_cmp(&b.0));
                let total_w: f64 = tuning_samples.iter().map(|s| s.1).sum();
                let mut acc = 0.0_f64;
                let mut med_c = 0.0_f64;
                for &(cent, w) in &tuning_samples {
                    acc += w;
                    if acc >= total_w * 0.5 {
                        med_c = cent;
                        break;
                    }
                }
                med_c.clamp(-35.0, 35.0)
            } else {
                0.0
            };
            diag.inferred_tuning_cents = track_tuning_cents;

            let ref_a4 = base_a4 * 2.0_f64.powf(track_tuning_cents / 1200.0);
            let mut pc_weights = [0.0_f64; 12];
            for c in &ctx {
                if c.pitched
                    && c.confidence >= cfg.min_placement_confidence
                    && c.uncertain_frac <= 0.45
                    && c.macro_span_cents <= cfg.preserve_bend_slide_threshold_cents
                {
                    let exact_midi = 69.0 + 12.0 * (c.med_hz / ref_a4).log2();
                    let nearest = exact_midi.round().clamp(12.0, 127.0) as usize;
                    pc_weights[nearest % 12] += c.dur_s * c.confidence;
                }
            }
            let max_pc_w = pc_weights.iter().copied().fold(0.0_f64, f64::max).max(1e-6);

            for i in 0..n {
                let c = &ctx[i];
                if !c.pitched
                    || c.manual_override
                    || c.uncertain_frac > 0.45
                    || c.macro_span_cents > cfg.preserve_bend_slide_threshold_cents
                {
                    continue;
                }
                if c.confidence < cfg.min_placement_confidence {
                    if !run_consistency {
                        diag.skip_reasons[i] = Some("below_confidence_threshold".to_owned());
                    }
                    continue;
                }
                let exact_midi = 69.0 + 12.0 * (c.med_hz / ref_a4).log2();
                let base_m = exact_midi.round().clamp(12.0, 127.0) as i32;
                let chord_peers = self.overlapping_chord_notes(i);

                let mut best_target_m = base_m;
                let mut best_score = f64::NEG_INFINITY;
                for cand_m in (base_m - 1)..=(base_m + 1) {
                    if !(12..=127).contains(&cand_m) {
                        continue;
                    }
                    let cand_hz = ref_a4 * 2.0_f64.powf(f64::from(cand_m - 69) / 12.0);
                    let delta_c = 1200.0 * (cand_hz / c.med_hz).log2();
                    if delta_c.abs() > cfg.max_placement_pull_cents {
                        continue;
                    }
                    // Primary evidence term: Gaussian proximity to measured pitch (sigma = 38 cents).
                    let prox = (-(delta_c / 38.0).powi(2)).exp();
                    let pc = (cand_m as usize) % 12;
                    let direct_pc = pc_weights[pc] / max_pc_w;
                    // Harmonic fifth/fourth/major-minor third support in whole-track pitch-class profile.
                    let tonal_rel = (0.40 * pc_weights[(pc + 5) % 12]
                        + 0.40 * pc_weights[(pc + 7) % 12]
                        + 0.25 * pc_weights[(pc + 3) % 12]
                        + 0.25 * pc_weights[(pc + 4) % 12]
                        + 0.25 * pc_weights[(pc + 8) % 12]
                        + 0.25 * pc_weights[(pc + 9) % 12])
                        / max_pc_w;

                    // Nearest-neighbor melodic step coherence with adjacent supported notes.
                    let mut neighbor_bonus = 0.0_f64;
                    for nb_idx in [i.checked_sub(1), (i + 1 < n).then_some(i + 1)]
                        .into_iter()
                        .flatten()
                    {
                        if ctx[nb_idx].pitched
                            && ctx[nb_idx].confidence >= cfg.min_placement_confidence
                        {
                            let nb_m =
                                (69.0 + 12.0 * (ctx[nb_idx].med_hz / ref_a4).log2()).round() as i32;
                            let step = (cand_m - nb_m).abs();
                            if matches!(step, 0 | 1 | 2 | 3 | 4 | 5 | 7 | 12) {
                                neighbor_bonus += 0.08;
                            }
                        }
                    }

                    // Simultaneous polyphonic chord interval coherence (`3, 4, 5, 7, 8, 9, 12` semitones).
                    let mut chord_bonus = 0.0_f64;
                    for &peer_idx in &chord_peers {
                        if peer_idx == i || !ctx[peer_idx].pitched {
                            continue;
                        }
                        let peer_m =
                            (69.0 + 12.0 * (ctx[peer_idx].med_hz / ref_a4).log2()).round() as i32;
                        let iv = (cand_m - peer_m).abs() % 12;
                        if matches!(iv, 3 | 4 | 5 | 7 | 8 | 9 | 0) && cand_m != peer_m {
                            chord_bonus += 0.16 * ctx[peer_idx].confidence;
                        } else if iv == 1 {
                            chord_bonus -= 0.10;
                        }
                    }

                    let score = 0.64 * prox
                        + 0.16 * direct_pc
                        + 0.08 * tonal_rel.min(1.0)
                        + neighbor_bonus
                        + chord_bonus;
                    if score > best_score {
                        best_score = score;
                        best_target_m = cand_m;
                    }
                }

                let target_hz = ref_a4 * 2.0_f64.powf(f64::from(best_target_m - 69) / 12.0);
                let raw_delta = 1200.0 * (target_hz / c.med_hz).log2();
                if raw_delta.abs() <= cfg.max_placement_pull_cents {
                    let conf_gain = ((c.confidence - cfg.min_placement_confidence)
                        / (1.0 - cfg.min_placement_confidence).max(0.05))
                    .clamp(0.45, 0.94);
                    let shift = (raw_delta * conf_gain)
                        .clamp(-cfg.max_placement_pull_cents, cfg.max_placement_pull_cents);
                    diag.a1_shifts_cents[i] = shift;
                    diag.total_shifts_cents[i] = shift;
                    if shift.abs() >= 1e-4 {
                        diag.placed_note_count += 1;
                    }
                } else if !run_consistency {
                    diag.skip_reasons[i] = Some("exceeds_max_placement_pull".to_owned());
                }
            }
        }

        if run_consistency {
            // Separate optional Note Consistency (`Profile B`, `SPECTRACRAFT_SPEC.md` §04 & Priority 5):
            // - Adjustable `0..=100%` correction amount (`cfg.note_consistency_strength`).
            // - `Auto` (repeated-note phrase median), `Chromatic` (12-TET around `reference_a4_hz`),
            //   and `ManualScale` (allowed scale mask around `manual_scale_root_pc` & `reference_a4_hz`).
            // - Configurable deadband (`note_consistency_deadband_cents`, default `3.0c`) and
            //   conservative displacement limit (`note_consistency_max_cents`, default `35.0c`).
            let strength = cfg.note_consistency_strength.clamp(0.0, 1.0);
            let deadband = cfg.note_consistency_deadband_cents;
            let max_disp = cfg.note_consistency_max_cents;

            let apply_bounded_consistency =
                |raw_diff_c: f64, diag_ref: &mut PitchInterpretationDiagnostics, idx: usize| {
                    let abs_c = raw_diff_c.abs();
                    if abs_c <= deadband {
                        diag_ref.skipped_deadband_count += 1;
                        if diag_ref.a1_shifts_cents[idx].abs() < 1e-4 {
                            diag_ref.skip_reasons[idx] = Some("within_deadband".to_owned());
                        }
                        return;
                    }
                    let excess = abs_c - deadband;
                    let step = (excess * strength).min(max_disp).copysign(raw_diff_c);
                    diag_ref.consistency_shifts_cents[idx] = step;
                    diag_ref.total_shifts_cents[idx] =
                        (diag_ref.total_shifts_cents[idx] + step).clamp(-100.0, 100.0);
                    if step.abs() >= 1e-4 {
                        diag_ref.consistency_adjusted_count += 1;
                        diag_ref.skip_reasons[idx] = None;
                    }
                };

            match cfg.note_consistency_mode {
                NoteConsistencyTargetMode::Auto => {
                    let mut by_midi: BTreeMap<i32, Vec<(usize, f64, f64)>> = BTreeMap::new();
                    for i in 0..n {
                        let c = &ctx[i];
                        if !c.pitched
                            || c.manual_override
                            || c.uncertain_frac > 0.45
                            || c.macro_span_cents > cfg.preserve_bend_slide_threshold_cents
                        {
                            continue;
                        }
                        let eff_hz = c.med_hz * 2.0_f64.powf(diag.total_shifts_cents[i] / 1200.0);
                        let bucket = (69.0 + 12.0 * (eff_hz / base_a4).log2()).round() as i32;
                        by_midi.entry(bucket).or_default().push((
                            i,
                            eff_hz,
                            c.dur_s * c.confidence.max(0.25),
                        ));
                    }
                    for (_, mut group) in by_midi {
                        if group.len() < 2 {
                            let idx = group[0].0;
                            if diag.a1_shifts_cents[idx].abs() < 1e-4
                                && diag.skip_reasons[idx].is_none()
                            {
                                diag.skip_reasons[idx] = Some("singleton_phrase_pitch".to_owned());
                            }
                            continue;
                        }
                        group.sort_by(|a, b| a.1.total_cmp(&b.1));
                        let tot_w: f64 = group.iter().map(|g| g.2).sum();
                        let mut acc = 0.0_f64;
                        let mut group_med = group[group.len() / 2].1;
                        for (k, &(_, hz, w)) in group.iter().enumerate() {
                            acc += w;
                            if (acc - tot_w * 0.5).abs() <= 1e-9 && k + 1 < group.len() {
                                group_med = (hz * group[k + 1].1).sqrt();
                                break;
                            }
                            if acc >= tot_w * 0.5 {
                                group_med = hz;
                                break;
                            }
                        }
                        for &(idx, eff_hz, _) in &group {
                            let diff_c = 1200.0 * (group_med / eff_hz).log2();
                            if diff_c.abs() <= max_disp + 12.0 {
                                apply_bounded_consistency(diff_c, &mut diag, idx);
                            } else if diag.a1_shifts_cents[idx].abs() < 1e-4 {
                                diag.skip_reasons[idx] =
                                    Some("exceeds_consistency_limit".to_owned());
                            }
                        }
                    }
                }
                NoteConsistencyTargetMode::Chromatic => {
                    for i in 0..n {
                        let c = &ctx[i];
                        if !c.pitched
                            || c.manual_override
                            || c.uncertain_frac > 0.45
                            || c.macro_span_cents > cfg.preserve_bend_slide_threshold_cents
                        {
                            continue;
                        }
                        let eff_hz = c.med_hz * 2.0_f64.powf(diag.total_shifts_cents[i] / 1200.0);
                        let exact_m = 69.0 + 12.0 * (eff_hz / base_a4).log2();
                        let target_m = exact_m.round().clamp(12.0, 127.0);
                        let target_hz = base_a4 * 2.0_f64.powf((target_m - 69.0) / 12.0);
                        let diff_c = 1200.0 * (target_hz / eff_hz).log2();
                        if diff_c.abs() <= max_disp + 10.0 {
                            apply_bounded_consistency(diff_c, &mut diag, i);
                        } else if diag.a1_shifts_cents[i].abs() < 1e-4 {
                            diag.skip_reasons[i] = Some("exceeds_consistency_limit".to_owned());
                        }
                    }
                }
                NoteConsistencyTargetMode::ManualScale => {
                    let root = (cfg.manual_scale_root_pc % 12) as i32;
                    let mask = cfg.manual_scale_mask & 0x0fff;
                    for i in 0..n {
                        let c = &ctx[i];
                        if !c.pitched
                            || c.manual_override
                            || c.uncertain_frac > 0.45
                            || c.macro_span_cents > cfg.preserve_bend_slide_threshold_cents
                        {
                            continue;
                        }
                        let eff_hz = c.med_hz * 2.0_f64.powf(diag.total_shifts_cents[i] / 1200.0);
                        let exact_m = 69.0 + 12.0 * (eff_hz / base_a4).log2();
                        let center_m = exact_m.round().clamp(12.0, 127.0) as i32;
                        let mut best_diff_c: Option<f64> = None;
                        for cand_m in (center_m - 2)..=(center_m + 2) {
                            if !(12..=127).contains(&cand_m) {
                                continue;
                            }
                            let rel_pc = (cand_m - root).rem_euclid(12) as u16;
                            if (mask & (1_u16 << rel_pc)) == 0 {
                                continue;
                            }
                            let cand_hz = base_a4 * 2.0_f64.powf(f64::from(cand_m - 69) / 12.0);
                            let dc = 1200.0 * (cand_hz / eff_hz).log2();
                            if best_diff_c.is_none_or(|prev| dc.abs() < prev.abs()) {
                                best_diff_c = Some(dc);
                            }
                        }
                        match best_diff_c {
                            Some(dc) if dc.abs() <= max_disp => {
                                apply_bounded_consistency(dc, &mut diag, i);
                            }
                            _ if diag.a1_shifts_cents[i].abs() < 1e-4 => {
                                diag.skip_reasons[i] =
                                    Some("outside_manual_scale_limit".to_owned());
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        diag
    }

    /// Compute non-destructive contextual pitch shifts in cents (`A0`/`A1` + `Note Consistency`).
    ///
    /// - `A0` (`PitchPlacementMode::Off` and `!note_consistency_enabled`) returns all `0.0` shifts.
    /// - Measured `Performance` and `EvidenceStatus::Uncertain` frames are never mutated or promoted.
    /// - Notes with authoritative manual pitch overrides (`target_hz`, `target_midi`, `pitch_offset_cents`,
    ///   or `muted`) receive `0.0` contextual shift so manual overrides remain authoritative in both `A0` and `A1`.
    /// - Expressive bends, slides, and portamento (`macro_span_cents > preserve_bend_slide_threshold_cents`)
    ///   receive `0.0` shift, and placed notes are shifted multiplicatively so internal vibrato is preserved.
    pub fn compute_contextual_pitch_shifts_cents(
        &self,
        voicing: &VoicingControls,
        instructions: Option<&DryRenderInstructions>,
    ) -> Vec<f64> {
        self.evaluate_pitch_interpretation(voicing, instructions)
            .total_shifts_cents
    }

    fn apply_contextual_pitch_shifts_in_place(&mut self, shifts_cents: &[f64]) {
        if shifts_cents.iter().all(|c| c.abs() < 1e-6) {
            return;
        }
        let max_nyquist_hz = (f64::from(self.rate) * 0.48).max(400.0);
        for (idx, note) in self.notes.iter_mut().enumerate() {
            let shift = shifts_cents.get(idx).copied().unwrap_or(0.0);
            if shift.abs() < 1e-6 || note.shape.unpitched_transient || note.hz.is_empty() {
                continue;
            }
            let ratio = 2.0_f64.powf(shift / 1200.0);
            for hz in &mut note.hz {
                if hz.is_finite() && *hz > 0.0 {
                    *hz = (*hz * ratio).clamp(20.0, max_nyquist_hz);
                }
            }
        }
    }

    /// Summarize all notes in this `Performance` packet with median/min/max Hz, peak level,
    /// additive re-picks, and overlapping uncertain-frame counts (`O(frames + notes log frames)`).
    pub fn summarize_notes(&self) -> Vec<NoteSummaryReport> {
        self.summarize_notes_with_instructions(None)
    }

    /// Summarize all notes with optional non-destructive [`DryRenderInstructions`] overlaid (`A03`, `A13`).
    pub fn summarize_notes_with_instructions(
        &self,
        instructions: Option<&DryRenderInstructions>,
    ) -> Vec<NoteSummaryReport> {
        self.summarize_notes_with_context(&VoicingControls::default(), instructions)
    }

    /// Summarize all notes with both [`VoicingControls`] (`A0`/`A1` + `Note Consistency`) and
    /// [`DryRenderInstructions`] (`NoteEditPatch` manual overrides) overlaid non-destructively.
    pub fn summarize_notes_with_context(
        &self,
        voicing: &VoicingControls,
        instructions: Option<&DryRenderInstructions>,
    ) -> Vec<NoteSummaryReport> {
        let mut uncertain_times: Vec<f64> = self
            .frame_evidence
            .iter()
            .filter_map(|f| {
                (f.status == EvidenceStatus::Uncertain && f.time_s.is_finite()).then_some(f.time_s)
            })
            .collect();
        uncertain_times.sort_by(f64::total_cmp);
        let max_nyquist_hz = (f64::from(self.rate) * 0.48).max(400.0);
        let interp_diag = self.evaluate_pitch_interpretation(voicing, instructions);
        let ctx_shifts = &interp_diag.total_shifts_cents;

        self.notes
            .iter()
            .enumerate()
            .map(|(index, note)| {
                let patch_opt = instructions
                    .and_then(|instr| instr.note_patches.iter().find(|p| p.index == index));
                let muted = patch_opt.and_then(|p| p.muted).unwrap_or(false);
                let level_scale = if muted {
                    0.0
                } else {
                    patch_opt
                        .and_then(|p| p.level_scale)
                        .map(|s| s.clamp(0.0, 2.0))
                        .unwrap_or(1.0)
                };
                let pitch_offset_cents = patch_opt
                    .and_then(|p| p.pitch_offset_cents)
                    .map(|c| c.clamp(-2400.0, 2400.0))
                    .unwrap_or(0.0);
                let target_midi = patch_opt.and_then(|p| p.target_midi);
                let target_hz = patch_opt.and_then(|p| p.target_hz);
                let explicit_target_hz =
                    patch_opt.and_then(NoteEditPatch::resolved_explicit_target_hz);
                let pitch_center_blend = patch_opt
                    .and_then(|p| p.pitch_center_blend)
                    .map(|b| b.clamp(0.0, 1.0))
                    .unwrap_or(0.0);
                let damping_scale = patch_opt
                    .and_then(|p| p.damping_scale)
                    .map(|d| d.clamp(0.25, 4.0))
                    .unwrap_or(1.0);

                let mut hzs: Vec<f64> = note
                    .hz
                    .iter()
                    .copied()
                    .filter(|x| x.is_finite() && *x > 0.0)
                    .collect();
                hzs.sort_by(f64::total_cmp);
                let base_med = if hzs.is_empty() {
                    0.0
                } else {
                    hzs[hzs.len() / 2]
                };
                if !note.shape.unpitched_transient && base_med > 0.0 {
                    let ctx_c = ctx_shifts.get(index).copied().unwrap_or(0.0);
                    if ctx_c.abs() > 1e-6 {
                        let ratio = 2.0_f64.powf(ctx_c / 1200.0);
                        for h in &mut hzs {
                            *h = (*h * ratio).clamp(20.0, max_nyquist_hz);
                        }
                    }
                    if let Some(thz) = explicit_target_hz {
                        let cur_med = hzs[hzs.len() / 2];
                        if cur_med > 0.0 {
                            let tr = thz.clamp(20.0, max_nyquist_hz) / cur_med;
                            for h in &mut hzs {
                                *h = (*h * tr).clamp(20.0, max_nyquist_hz);
                            }
                        }
                    }
                    if pitch_center_blend > 1e-6 {
                        let cur_med = hzs[hzs.len() / 2];
                        for h in &mut hzs {
                            *h = (cur_med
                                * (*h / cur_med.max(1e-6)).powf(1.0 - pitch_center_blend))
                            .clamp(20.0, max_nyquist_hz);
                        }
                    }
                    if pitch_offset_cents.abs() > 1e-6 {
                        let ratio = 2.0_f64.powf(pitch_offset_cents / 1200.0);
                        for h in &mut hzs {
                            *h = (*h * ratio).clamp(20.0, max_nyquist_hz);
                        }
                    }
                    hzs.sort_by(f64::total_cmp);
                }
                let median_hz = if hzs.is_empty() {
                    0.0
                } else {
                    hzs[hzs.len() / 2]
                };
                let min_hz = hzs.first().copied().unwrap_or(0.0);
                let max_hz = hzs.last().copied().unwrap_or(0.0);
                let raw_peak = note
                    .level_steps
                    .iter()
                    .copied()
                    .filter(|x| x.is_finite())
                    .fold(0.0_f64, f64::max);
                let peak_level = (raw_peak * level_scale).clamp(0.0, 3.85);

                let dur = (note.end - note.start).max(0.0);
                let re_picks = if let Some(patch) = patch_opt {
                    if let Some(ref list) = patch.re_picks {
                        let mut strikes: Vec<Strike> = list
                            .iter()
                            .take(64)
                            .filter(|s| {
                                s.offset_s.is_finite()
                                    && s.strength.is_finite()
                                    && s.offset_s >= 0.0
                                    && s.offset_s < dur
                                    && s.strength >= 0.0
                                    && s.strength <= 1.5
                            })
                            .map(|s| Strike {
                                offset_s: s.offset_s,
                                strength: s.strength,
                            })
                            .collect();
                        strikes.sort_by(|a, b| a.offset_s.total_cmp(&b.offset_s));
                        strikes
                    } else if let Some(rp) = patch.repick {
                        if rp.offset_s.is_finite()
                            && rp.strength.is_finite()
                            && rp.offset_s >= 0.0
                            && rp.offset_s < dur
                            && rp.strength >= 0.0
                            && rp.strength <= 1.5
                        {
                            vec![Strike {
                                offset_s: rp.offset_s,
                                strength: rp.strength,
                            }]
                        } else {
                            Vec::new()
                        }
                    } else {
                        note.re_picks.clone().unwrap_or_default()
                    }
                } else {
                    note.re_picks.clone().unwrap_or_default()
                };

                let lo_idx = uncertain_times.partition_point(|&t| t < note.start);
                let hi_idx = uncertain_times.partition_point(|&t| t <= note.end);
                let uncertain_overlap_count = hi_idx.saturating_sub(lo_idx);
                let auto_placement_cents = if note.shape.unpitched_transient || base_med <= 0.0 {
                    0.0
                } else {
                    ctx_shifts.get(index).copied().unwrap_or(0.0)
                };
                let consistency_shift_cents = if note.shape.unpitched_transient || base_med <= 0.0 {
                    0.0
                } else {
                    interp_diag
                        .consistency_shifts_cents
                        .get(index)
                        .copied()
                        .unwrap_or(0.0)
                };
                let interpretation_skip_reason =
                    interp_diag.skip_reasons.get(index).and_then(Option::clone);
                let chord_member_indices = self.overlapping_chord_notes(index);

                NoteSummaryReport {
                    index,
                    string_id: note.string_id,
                    start: note.start,
                    end: note.end,
                    duration_s: dur,
                    median_hz,
                    min_hz,
                    max_hz,
                    peak_level,
                    re_picks,
                    frames: hzs.len(),
                    uncertain_overlap_count,
                    level_scale,
                    pitch_offset_cents,
                    target_midi,
                    target_hz,
                    pitch_center_blend,
                    damping_scale,
                    muted,
                    auto_placement_cents,
                    consistency_shift_cents,
                    interpretation_skip_reason,
                    chord_member_indices,
                }
            })
            .collect()
    }
    /// Extract bounded transition/diagnostic frame evidence (25.0–26.0 s reference window when
    /// present, otherwise up to 120 uncertain/out-of-target or representative frames).
    pub fn transition_evidence(&self) -> Vec<FrameEvidence> {
        let in_window: Vec<FrameEvidence> = self
            .frame_evidence
            .iter()
            .filter(|f| (25.0..=26.0).contains(&f.time_s))
            .cloned()
            .collect();
        if !in_window.is_empty() {
            return in_window;
        }
        let interesting: Vec<FrameEvidence> = self
            .frame_evidence
            .iter()
            .filter(|f| {
                matches!(
                    f.status,
                    EvidenceStatus::Uncertain | EvidenceStatus::OutOfTarget
                )
            })
            .take(120)
            .cloned()
            .collect();
        if !interesting.is_empty() {
            interesting
        } else {
            self.frame_evidence.iter().take(120).cloned().collect()
        }
    }
    /// Deterministic SHA-256 digest of this immutable source-free evidence packet (`SC-LIB-005`).
    pub fn evidence_sha256(&self) -> Result<String> {
        let bytes = serde_json::to_vec(self)?;
        Ok(crate::digest::sha256(&bytes))
    }
    /// Validate that this `Performance` packet is bounded, finite, and strictly adheres to the
    /// source-free parameter contract before synthesis or serialization reuse (`SC-LIB-004`, `A06`).
    pub fn validate_source_free_packet(&self) -> Result<()> {
        if !valid_rate(self.rate)
            || self.samples == 0
            || self.samples > self.rate as usize * 90
            || !self.hop_s.is_finite()
            || !(0.001..=0.100).contains(&self.hop_s)
        {
            return Err("Invalid Performance rate, duration, or hop_s".into());
        }
        if self.notes.len() > 18_000 || self.frame_evidence.len() > 120_000 {
            return Err("Performance packet exceeds supported note/frame bounds".into());
        }
        let nyquist = f64::from(self.rate) * 0.5;
        let max_dur = self.samples as f64 / f64::from(self.rate) + 0.25;
        for (idx, note) in self.notes.iter().enumerate() {
            if !note.start.is_finite()
                || !note.end.is_finite()
                || note.start < 0.0
                || note.end <= note.start
                || note.end > max_dur
            {
                return Err(format!("Note {idx} has invalid timing bounds").into());
            }
            if note.hz.is_empty() || note.hz.len() > 90_000 {
                return Err(format!("Note {idx} has empty or excessive hz trajectory").into());
            }
            if note.level_steps.len() != note.hz.len() {
                return Err(format!(
                    "Note {idx} level_steps length ({}) does not match hz length ({})",
                    note.level_steps.len(),
                    note.hz.len()
                )
                .into());
            }
            if note
                .hz
                .iter()
                .any(|&h| !h.is_finite() || h <= 0.0 || h >= nyquist)
            {
                return Err(format!("Note {idx} has non-finite or out-of-range frequency").into());
            }
            if note
                .level_steps
                .iter()
                .any(|&l| !l.is_finite() || !(0.0..=10.0).contains(&l))
            {
                return Err(
                    format!("Note {idx} has non-finite or out-of-range level_steps").into(),
                );
            }
        }
        let mut prev_fe_time: Option<f64> = None;
        for (idx, fe) in self.frame_evidence.iter().enumerate() {
            if !fe.time_s.is_finite()
                || fe.time_s < 0.0
                || fe.time_s > max_dur + 0.25
                || !fe.level_rms.is_finite()
                || !(0.0..=10.0).contains(&fe.level_rms)
                || !fe.tonal_fraction.is_finite()
                || !(0.0..=1.0).contains(&fe.tonal_fraction)
            {
                return Err(format!("FrameEvidence {idx} has out-of-bounds fields").into());
            }
            if let Some(prev) = prev_fe_time {
                if fe.time_s < prev {
                    return Err(format!("FrameEvidence {idx} has non-monotonic time_s").into());
                }
            }
            prev_fe_time = Some(fe.time_s);
        }
        if let Some(track) = &self.voice_track {
            track.validate_source_free()?;
            if track.sample_rate != self.rate {
                return Err(format!(
                    "VoiceTrack sample_rate ({}) does not match Performance rate ({})",
                    track.sample_rate, self.rate
                )
                .into());
            }
            if track.original_frames != self.samples {
                return Err(format!(
                    "VoiceTrack original_frames ({}) does not match Performance samples ({})",
                    track.original_frames, self.samples
                )
                .into());
            }
            let track_hop_s = track.hop_samples as f64 / f64::from(track.sample_rate);
            if (track_hop_s - self.hop_s).abs() > 1e-6 {
                return Err(format!(
                    "VoiceTrack hop_s ({:.6}) does not match Performance hop_s ({:.6})",
                    track_hop_s, self.hop_s
                )
                .into());
            }
        }
        Ok(())
    }
    pub fn summary(&self) -> PerformanceSummary {
        let mut supported = 0;
        let mut uncertain = 0;
        let mut out_of_target = 0;
        let mut silence = 0;
        for f in &self.frame_evidence {
            match f.status {
                EvidenceStatus::Supported => supported += 1,
                EvidenceStatus::Uncertain => uncertain += 1,
                EvidenceStatus::OutOfTarget => out_of_target += 1,
                EvidenceStatus::Silence => silence += 1,
            }
        }
        let total_repicks = self
            .notes
            .iter()
            .filter_map(|n| n.re_picks.as_ref())
            .map(Vec::len)
            .sum();
        let overlapping_ring_notes = self
            .notes
            .windows(2)
            .filter(|pair| pair[0].end > pair[1].start + self.hop_s * 1.5)
            .count();
        PerformanceSummary {
            rate: self.rate,
            samples: self.samples,
            duration_s: self.samples as f64 / f64::from(self.rate.max(1)),
            hop_s: self.hop_s,
            note_count: self.notes.len(),
            total_repicks,
            overlapping_ring_notes,
            supported_frames: supported,
            uncertain_frames: uncertain,
            out_of_target_frames: out_of_target,
            silence_frames: silence,
        }
    }

    fn synthesize_dry_f64(&self) -> Result<Vec<f64>> {
        self.synthesize_dry_f64_cancellable(None)
    }

    fn synthesize_dry_f64_cancellable(
        &self,
        cancel: Option<&crate::app_jobs::CancellationToken>,
    ) -> Result<Vec<f64>> {
        let rate = f64::from(self.rate);
        if !valid_rate(self.rate)
            || self.samples == 0
            || self.samples > self.rate as usize * 90
            || !(0.001..=0.100).contains(&self.hop_s)
            || self.notes.len() > 18_000
        {
            return Err("Invalid performance duration, rate, or cue spacing".into());
        }
        let mut y = vec![0.0_f64; self.samples];
        let mut total = 0usize;
        let mut by_string: BTreeMap<StringKey, Vec<PreparedDryNote<'_>>> = BTreeMap::new();
        let mut unpitched_rng: u64 = 0x517c_c1b7_2722_0a95;

        for (note_idx, note) in self.notes.iter().enumerate() {
            if note_idx.is_multiple_of(16)
                && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
            {
                return Err("Stage 1 synthesis cancelled".into());
            }
            validate_dry_note(
                note,
                self.samples,
                rate,
                self.hop_s,
                "Invalid dry guitar event",
            )?;
            let start = (note.start * rate).round_ties_even() as usize;
            let end = ((note.end * rate).round_ties_even() as usize).min(self.samples);
            let count = end.saturating_sub(start);
            total += count;
            if total > 4 * self.samples {
                return Err("Too much overlapping synthesis".into());
            }
            if count < 10 {
                continue;
            }
            if note.shape.unpitched_transient {
                let inv_rate = 1.0 / rate;
                let inv_rate_hop = inv_rate / self.hop_s;
                let inv_atk = inv_rate / 0.0015;
                let inv_rel = inv_rate / 0.006;
                for (i, sample) in y[start..end].iter_mut().enumerate() {
                    let step_pos = i as f64 * inv_rate_hop;
                    let lvl = interp(&note.level_steps, step_pos);
                    let env =
                        (i as f64 * inv_atk).min(1.0) * ((count - 1 - i) as f64 * inv_rel).min(1.0);
                    let white = next_centered_white_noise(&mut unpitched_rng);
                    *sample += 1.45 * lvl * env * white;
                }
                continue;
            }
            let median = median_of_slice(&note.hz);
            let levels = smooth(&note.level_steps);
            let params = build_string_mode_params(note, median, rate);
            let (initial_strength, mid_repicks) =
                collect_note_repicks(note, count, rate, start, true)?;

            let key = note
                .string_id
                .map(StringKey::Physical)
                .unwrap_or(StringKey::NoteDefault(note_idx));
            by_string.entry(key).or_default().push(PreparedDryNote {
                start,
                end,
                hz: &note.hz,
                levels,
                params,
                initial_strength,
                mid_repicks,
            });
        }

        let inv_rate = 1.0 / rate;
        let inv_rate_hop = inv_rate / self.hop_s;
        let inv_attack = inv_rate / 0.008;
        let inv_release = inv_rate / 0.018;

        // One persistent StringState owned per physical string; independent strings sum cleanly.
        for (_, mut notes_on_string) in by_string {
            notes_on_string.sort_by_key(|n| n.start);
            let mut state = crate::string_state::StringState::new();
            let span_end = notes_on_string.iter().map(|n| n.end).max().unwrap_or(0);
            let mut sample_idx = notes_on_string[0].start;
            let mut next_note_start = 0usize;
            let mut active_idx: Option<usize> = None;
            let mut rp_cursors = vec![0usize; notes_on_string.len()];
            let mut last_f = notes_on_string[0].hz[0];
            let mut last_decays = notes_on_string[0].params.decays;

            while sample_idx < span_end {
                if sample_idx.is_multiple_of(8192)
                    && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
                {
                    return Err("Stage 1 synthesis cancelled".into());
                }
                // Re-pick path: any note starting at sample_idx excites the string additively.
                while next_note_start < notes_on_string.len()
                    && notes_on_string[next_note_start].start == sample_idx
                {
                    let n = &notes_on_string[next_note_start];
                    state.repick(n.initial_strength, &n.params.weights);
                    active_idx = Some(next_note_start);
                    next_note_start += 1;
                }
                if let Some(a) = active_idx {
                    if sample_idx >= notes_on_string[a].end {
                        active_idx = notes_on_string[..next_note_start]
                            .iter()
                            .rposition(|n| sample_idx >= n.start && sample_idx < n.end);
                    }
                }

                if let Some(a_idx) = active_idx {
                    let note = &notes_on_string[a_idx];
                    let i = sample_idx - note.start;
                    let rem = note.end - 1 - sample_idx;
                    let step_pos = i as f64 * inv_rate_hop;
                    let f = interp(note.hz, step_pos);
                    last_f = f;
                    last_decays = note.params.decays;
                    let envelope =
                        (i as f64 * inv_attack).min(1.0) * (rem as f64 * inv_release).min(1.0);
                    let modal_sum = state.tick_cached(
                        f,
                        rate,
                        &note.params.sample_losses,
                        &note.params.pickups,
                    );
                    y[sample_idx] += 1.53 * interp(&note.levels, step_pos) * envelope * modal_sum;
                    let cursor = &mut rp_cursors[a_idx];
                    while *cursor < note.mid_repicks.len()
                        && note.mid_repicks[*cursor].0 == sample_idx
                    {
                        state.repick(note.mid_repicks[*cursor].1, &note.params.weights);
                        *cursor += 1;
                    }
                    sample_idx += 1;
                } else if next_note_start < notes_on_string.len() {
                    let next_start = notes_on_string[next_note_start].start;
                    state.decay_only(next_start - sample_idx, last_f, rate, &last_decays);
                    sample_idx = next_start;
                } else {
                    break;
                }
            }
        }
        Ok(y)
    }

    pub fn synthesize_dry(&self) -> Result<Vec<f32>> {
        let y = self.synthesize_dry_f64()?;
        Ok(y.into_iter().map(|x| x as f32).collect())
    }

    /// Optional Stage 1 dry render with parallel two-biquad body resonance
    /// (default: 70% dry + 20% ~100 Hz air cavity + 10% ~200 Hz top plate).
    pub fn synthesize_dry_with_body_resonance(
        &self,
        body: &crate::string_state::BodyResonanceConfig,
    ) -> Result<Vec<f32>> {
        let mut buf = self.synthesize_dry_f64()?;
        let mut resonator = crate::string_state::BodyResonator::new(f64::from(self.rate), *body);
        resonator.process_buffer(&mut buf);
        Ok(buf.into_iter().map(|x| x as f32).collect())
    }

    pub fn write_dry_wav(&self, path: &Path) -> Result<()> {
        let y = self.synthesize_dry()?;
        write_dry_samples(self.rate, &y, path)
    }

    /// Synthesize a fresh, source-informed dry take purely from extracted performance cues
    /// (zero original audio blending) using default voicing controls.
    pub fn synthesize_dry_for_source(
        &self,
        source: &crate::studio_catalog::SourceEntry,
    ) -> Result<Vec<f32>> {
        self.synthesize_dry_for_source_with_voicing(source, &VoicingControls::default())
    }

    /// Stage 1 DDSP-Style Harmonic-Plus-Noise Dry Synthesizer with practical character,
    /// signal-path, source-variant, loose-profile guidance, and mild bend-preserving
    /// straightening controls. Driven 100% by extracted cues (zero original audio blended).
    pub fn reusable_analysis_capability(&self) -> Option<SourceAnalysisCapability> {
        if self.voice_track.is_some() {
            return Some(SourceAnalysisCapability::SoloVoice);
        }
        if (self.hop_s - 0.002).abs() < 1e-9
            || (!self.notes.is_empty() && self.notes.iter().all(|n| n.shape.unpitched_transient))
        {
            return Some(SourceAnalysisCapability::UnpitchedPercussionTransient);
        }
        if (self.hop_s - 0.004).abs() < 1e-9 {
            return Some(SourceAnalysisCapability::GuitarPitched);
        }
        None
    }

    pub fn synthesize_dry_for_source_with_voicing(
        &self,
        source: &crate::studio_catalog::SourceEntry,
        voicing: &VoicingControls,
    ) -> Result<Vec<f32>> {
        self.synthesize_dry_with_instructions(source, voicing, None, None)
    }

    /// Synthesize Stage 1 dry audio from immutable measured [`Performance`] evidence layered
    /// with optional [`DryRenderInstructions`] and cooperative cancellation (`A03`, `A04`, `A15`).
    pub fn synthesize_dry_with_instructions(
        &self,
        source: &crate::studio_catalog::SourceEntry,
        voicing: &VoicingControls,
        instructions: Option<&DryRenderInstructions>,
        cancel: Option<&crate::app_jobs::CancellationToken>,
    ) -> Result<Vec<f32>> {
        self.validate_source_free_packet()?;
        if let Some(instr) = instructions {
            instr.validate_for(self, None)?;
        }
        let cap = source_analysis_capability(source);
        if cap == SourceAnalysisCapability::Unsupported {
            return Err(format!(
                "Multi-source ensemble '{}' ({}) is outside SpectraCraft's single-source Stage 1 scope; select a solo source profile.",
                source.name, source.id
            )
            .into());
        }
        if cap == SourceAnalysisCapability::SoloVoice {
            if let Some(track) = &self.voice_track {
                let ctx_shifts = self.compute_contextual_pitch_shifts_cents(voicing, instructions);
                return crate::voice_model::synthesize_solo_voice_with_context(
                    track,
                    &self.notes,
                    &ctx_shifts,
                    voicing,
                    instructions,
                    cancel,
                );
            }
        }
        let ctx_shifts = self.compute_contextual_pitch_shifts_cents(voicing, instructions);
        let has_ctx_shifts = ctx_shifts.iter().any(|c| c.abs() >= 1e-6);
        let has_patches = instructions.is_some_and(|instr| !instr.is_empty());
        let effective_perf: Cow<'_, Performance> = if has_ctx_shifts || has_patches {
            let mut cloned = self.clone();
            if has_ctx_shifts {
                cloned.apply_contextual_pitch_shifts_in_place(&ctx_shifts);
            }
            if let Some(instr) = instructions.filter(|i| !i.is_empty()) {
                cloned.apply_note_patches(&instr.note_patches)?;
            }
            Cow::Owned(cloned)
        } else {
            Cow::Borrowed(self)
        };
        effective_perf.synthesize_non_voice_dry_cancellable(source, voicing, cancel)
    }

    fn synthesize_non_voice_dry_cancellable(
        &self,
        source: &crate::studio_catalog::SourceEntry,
        voicing: &VoicingControls,
        cancel: Option<&crate::app_jobs::CancellationToken>,
    ) -> Result<Vec<f32>> {
        use crate::studio_catalog::SourceRegenKind;
        let kind = source.regen_model.family_kind;
        let default_voicing = voicing.is_neutral_default();
        if default_voicing
            && matches!(
                kind,
                SourceRegenKind::Neutral | SourceRegenKind::PluckedElectric
            )
        {
            let y = self.synthesize_dry_f64_cancellable(cancel)?;
            return Ok(y.into_iter().map(|x| x as f32).collect());
        }
        let rate = f64::from(self.rate);
        if !valid_rate(self.rate)
            || self.samples == 0
            || self.samples > self.rate as usize * 90
            || !(0.001..=0.100).contains(&self.hop_s)
            || self.notes.len() > 18_000
        {
            return Err("Invalid performance duration, rate, or cue spacing".into());
        }

        let phys = kind.physics_constraint();
        let attack_s = (phys.attack_ms / 1000.0).max(0.002);
        let release_s = (phys.release_ms / 1000.0).max(0.008);
        let char_noise_scale = match voicing.character_target {
            CharacterTarget::Digital => 0.45,
            CharacterTarget::Analog => 0.90,
            CharacterTarget::Natural => 1.08,
            CharacterTarget::Keep => 1.0,
        };
        let nr_scale = voicing
            .noise_reduction_override
            .map(|r| (1.0 - r.clamp(0.0, 0.9)).clamp(0.1, 1.0))
            .unwrap_or(1.0);
        let breath_amt = phys.breath_texture_amount * char_noise_scale * nr_scale;
        let dyn_bright = phys.dynamic_brightness_amount;
        let variant_tilt = match voicing.source_variant {
            SourceCharacterVariant::Rich => 1.18,
            SourceCharacterVariant::Basic => 0.78,
            SourceCharacterVariant::Bright => 1.28,
            SourceCharacterVariant::Warm => 0.74,
            SourceCharacterVariant::Standard => 1.0,
        };
        let smooth_hf_scale = voicing
            .smooth_hf_override
            .map(|s| (1.0 - 0.45 * s.clamp(0.0, 1.0)).clamp(0.4, 1.0))
            .unwrap_or(1.0);
        let guide_amt = voicing.profile_guidance_strength.clamp(0.0, 1.0);

        let mut y = vec![0.0_f64; self.samples];
        let mut total = 0;
        let mut noise_state: u64 = voicing
            .render_seed_override
            .unwrap_or(0x517c_c1b7_2722_0a95);
        let mut lp_noise = 0.0_f64;

        let inv_rate = 1.0 / rate;
        let inv_rate_hop = inv_rate / self.hop_s;
        let inv_attack = inv_rate / attack_s;
        let inv_release = inv_rate / release_s;
        let nyquist_margin = rate * 0.48;
        let inharm_b = crate::acoustics_physics::inharmonicity_b_for_source(kind);

        for (note_idx, note) in self.notes.iter().enumerate() {
            if note_idx.is_multiple_of(8)
                && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
            {
                return Err("Stage 1 synthesis cancelled".into());
            }
            validate_dry_note(
                note,
                self.samples,
                rate,
                self.hop_s,
                "Invalid dry performance event",
            )?;
            let start = (note.start * rate).round_ties_even() as usize;
            let end = ((note.end * rate).round_ties_even() as usize).min(self.samples);
            let count = end - start;
            total += count;
            if total > 4 * self.samples {
                return Err("Too much overlapping synthesis".into());
            }
            if count < 10 {
                continue;
            }
            if note.shape.unpitched_transient {
                let inv_atk = inv_rate / 0.0015;
                let inv_rel = inv_rate / 0.006;
                for (i, sample) in y[start..end].iter_mut().enumerate() {
                    let step_pos = i as f64 * inv_rate_hop;
                    let lvl = interp(&note.level_steps, step_pos);
                    let env =
                        (i as f64 * inv_atk).min(1.0) * ((count - 1 - i) as f64 * inv_rel).min(1.0);
                    let white = next_centered_white_noise(&mut noise_state);
                    *sample += 1.45 * lvl * env * char_noise_scale * nr_scale * white;
                }
                continue;
            }
            // Optional mild bend-preserving stabilization (never quantizes or transposes pitch).
            let effective_hz: Cow<'_, [f64]> = if voicing.straighten_mode != StraightenMode::Off {
                Cow::Owned(stabilize_note_pitch_mild(
                    &note.hz,
                    voicing.straighten_mode,
                    voicing.straighten_preserve_bends,
                ))
            } else {
                Cow::Borrowed(&note.hz)
            };
            let median = median_of_slice(&effective_hz);
            let levels = smooth(&note.level_steps);
            let modes = build_source_note_modes(note, median, kind);
            let use_repick_modes = note.re_picks.is_some();
            let (initial_strength, mid_repicks) = if use_repick_modes {
                collect_note_repicks(note, count, rate, 0, true)?
            } else {
                (1.0, Vec::new())
            };
            let precomputed_modes: Vec<(f64, f64, f64, f64)> = if !use_repick_modes {
                modes
                    .iter()
                    .map(|&(h, w, d)| {
                        (
                            h,
                            w,
                            d,
                            crate::acoustics_physics::stiff_string_ratio(h, inharm_b),
                        )
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let mut modes_state: Vec<_> = if use_repick_modes {
                modes
                    .iter()
                    .map(|&(h, w, d)| {
                        crate::string_state::Mode::new_with_inharmonicity(h, w, d, inharm_b, rate)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let mut rp_cursor = 0usize;
            // Measure attack reference level across the initial 120 ms (up to 12 frames) so a quiet
            // pre-hammer/pre-pluck edge frame never understates `onset_lvl` or triggers false `sustain_relief`.
            let onset_lvl = levels
                .iter()
                .take(12)
                .copied()
                .fold(0.0_f64, f64::max)
                .max(1e-4);
            let mut cycles = 0.0_f64;
            for (i, sample) in y[start..end].iter_mut().enumerate() {
                let t = i as f64 * inv_rate;
                let step_pos = i as f64 * inv_rate_hop;
                let f = interp(&effective_hz, step_pos);
                cycles += f;
                let phase = TAU * cycles * inv_rate;
                let lvl = interp(&levels, step_pos);
                let envelope = (i as f64 * inv_attack).min(1.0)
                    * ((count - 1 - i) as f64 * inv_release).min(1.0);
                let bright_mod = 1.0 + dyn_bright * (lvl - 0.15).clamp(-0.2, 0.8);
                let cue_growth = (lvl / onset_lvl).clamp(0.0, 4.0);
                let sustain_relief = ((cue_growth - 0.90) / 0.80).clamp(0.0, 1.0);
                let is_sustained = is_continuously_driven_kind(kind);
                let modal_sum = if !use_repick_modes {
                    let hf_tilt = bright_mod * variant_tilt * smooth_hf_scale;
                    let mut sum = 0.0_f64;
                    for &(h, w, d, ratio) in &precomputed_modes {
                        if ratio * f >= nyquist_margin {
                            continue;
                        }
                        let tilt = if h > 2.5 { hf_tilt } else { 1.0 };
                        let eff_d = if is_sustained {
                            // Continuously driven bow/breath/air/organ families follow `lvl` directly
                            // without plucked-string exponential decay or mid-note sustain_relief swell.
                            0.0
                        } else if sustain_relief > 0.0 {
                            if h <= 1.5 {
                                d * (1.0 - 0.92 * sustain_relief)
                            } else {
                                d * (1.0 - 0.65 * sustain_relief)
                            }
                        } else {
                            d
                        };
                        sum += w * tilt * (ratio * phase).sin() * (-eff_d * t).exp();
                    }
                    sum
                } else {
                    let mut kick = if i == 0 { initial_strength } else { 0.0 };
                    while rp_cursor < mid_repicks.len() && mid_repicks[rp_cursor].0 == i {
                        kick += mid_repicks[rp_cursor].1;
                        rp_cursor += 1;
                    }
                    modes_state
                        .iter_mut()
                        .map(|m| m.advance(f, rate, kick))
                        .sum::<f64>()
                };
                let ref_texture_scale = if !self.frame_evidence.is_empty() {
                    let global_t = note.start + t;
                    let ev_idx = ((global_t / self.hop_s).round() as usize)
                        .min(self.frame_evidence.len().saturating_sub(1));
                    let ev = &self.frame_evidence[ev_idx];
                    if ev.status == EvidenceStatus::Supported {
                        let ref_noise = (1.0 - ev.tonal_fraction.clamp(0.0, 1.0)).clamp(0.0, 0.45);
                        (0.55 + 1.8 * ref_noise).clamp(0.55, 1.35)
                    } else {
                        0.55
                    }
                } else {
                    1.0
                };
                let air = if breath_amt > 0.0 || t <= 0.012 {
                    let white = next_centered_white_noise(&mut noise_state);
                    lp_noise = lp_noise * 0.65 + white * 0.35;
                    let onset_boost = 1.0 + 1.5 * (-t / 0.045).exp();
                    let breath = if breath_amt > 0.0 {
                        breath_amt * ref_texture_scale * onset_boost * (white - lp_noise * 0.5)
                    } else {
                        0.0
                    };
                    let transient = crate::acoustics_physics::synthesize_onset_transient(
                        kind, t, white, onset_lvl,
                    );
                    breath + transient
                } else {
                    0.0
                };
                *sample += 1.53 * lvl * envelope * (modal_sum + air);
            }
        }

        let pre_contour_rms =
            (y.iter().map(|&v| v * v).sum::<f64>() / y.len().max(1) as f64).sqrt();

        // Apply broad, smooth source-family body / formant / cabinet contour filters
        let all_unpitched =
            !self.notes.is_empty() && self.notes.iter().all(|n| n.shape.unpitched_transient);
        if guide_amt > 0.05 && !all_unpitched {
            apply_source_body_contour(&mut y, rate, kind);
        }

        // Apply optional character target & signal-path style conditioning (Stage 1 only)
        apply_character_and_path_conditioning(&mut y, rate, voicing);

        // Level-match RMS: continuously driven sustained families and source-modal struck keyboards
        // preserve their calibrated pre-contour dynamics (compensating body-filter insertion loss),
        // while plucked/percussive guitar-calibrated families match baseline modal synthesis.
        let target_rms = if is_continuously_driven_kind(kind)
            || matches!(kind, SourceRegenKind::KeyboardStruck)
        {
            pre_contour_rms
        } else {
            let baseline = self.synthesize_dry_f64_cancellable(cancel)?;
            (baseline.iter().map(|&v| v * v).sum::<f64>() / baseline.len().max(1) as f64).sqrt()
        };
        let cur_rms = (y.iter().map(|&v| v * v).sum::<f64>() / y.len().max(1) as f64).sqrt();
        let cur_peak = y.iter().fold(0.0_f64, |m, &v| m.max(v.abs()));
        let mut gain = if cur_rms > 1e-9 && target_rms > 1e-9 {
            (target_rms / cur_rms).clamp(0.25, 3.0)
        } else {
            1.0
        };
        if cur_peak * gain > 0.94 {
            gain = 0.94 / cur_peak.max(1e-9);
        }
        Ok(y.into_iter().map(|x| (x * gain) as f32).collect())
    }

    pub fn write_dry_wav_for_source(
        &self,
        source: &crate::studio_catalog::SourceEntry,
        path: &Path,
    ) -> Result<()> {
        let y = self.synthesize_dry_for_source(source)?;
        write_dry_samples(self.rate, &y, path)
    }

    /// Pre-capture expressive performance transform: alters selected cues
    /// (dynamic phrasing contrast, subtle delayed sustain vibrato, and pick/re-pick
    /// articulation) BEFORE dry string synthesis and capture.
    pub fn apply_expressive_gestures(&self) -> Result<Self> {
        let mut out = self.clone();
        if out.notes.is_empty() {
            return Ok(out);
        }
        let peaks: Vec<f64> = out
            .notes
            .iter()
            .map(|n| n.level_steps.iter().copied().fold(0., f64::max))
            .collect();
        let median_peak = dsp::median(&peaks).max(1e-4);
        for note in &mut out.notes {
            let len = note.hz.len();
            if len < 4 {
                continue;
            }
            let note_peak = note.level_steps.iter().copied().fold(0., f64::max);
            let rel = (note_peak / median_peak).clamp(0.4, 2.2);
            // Expand dynamic phrasing contrast slightly while keeping strict headroom.
            let dyn_scale = (0.86 + 0.24 * rel).clamp(0.72, 1.18);
            for (k, lvl) in note.level_steps.iter_mut().enumerate() {
                let t = k as f64 * out.hop_s;
                // Slightly crisp pick accent on first 35 ms of accented notes.
                let accent_lift = if rel > 1.05 && t < 0.035 {
                    1.0 + 0.14 * (1.0 - t / 0.035)
                } else {
                    1.0
                };
                *lvl = (*lvl * dyn_scale * accent_lift).clamp(0.0, 2.4);
            }
            if let Some(strikes) = &mut note.re_picks {
                for strike in strikes.iter_mut() {
                    strike.strength = (strike.strength * 1.18).clamp(0.05, 1.35);
                }
            }
            // Add bright pick-articulation harmonic emphasis on accented events.
            if rel > 1.0 {
                for h in 2..=6 {
                    let cur = note.shape.mode_weights.get(&h).copied().unwrap_or(1.0);
                    let boost = 1.0 + 0.06 * (h as f64 - 1.0).min(4.0);
                    note.shape
                        .mode_weights
                        .insert(h, (cur * boost).clamp(0.2, 3.0));
                }
            }
            // Subtle delayed left-hand vibrato on steady sustained notes (> 280 ms).
            let dur = note.end - note.start;
            if dur >= 0.28 {
                let mut sorted_hz = note.hz.clone();
                sorted_hz.sort_by(f64::total_cmp);
                let lo = sorted_hz[len / 5];
                let hi = sorted_hz[(len * 4) / 5];
                let span_cents = (1200. * (hi / lo.max(1e-6)).log2()).abs();
                // Do not add synthetic vibrato onto active slides or bends.
                if span_cents < 55.0 {
                    for (k, hz) in note.hz.iter_mut().enumerate() {
                        let t = k as f64 * out.hop_s;
                        let fade_in = ((t - 0.11) / 0.12).clamp(0.0, 1.0);
                        let fade_out = ((dur - t) / 0.06).clamp(0.0, 1.0);
                        let depth_cents = 15.0 * fade_in * fade_out;
                        let shift = 2_f64.powf((depth_cents * (TAU * 5.2 * t).sin()) / 1200.0);
                        *hz = (*hz * shift).clamp(25.0, f64::from(out.rate) * 0.48);
                    }
                }
            }
        }
        // Keep synthesized expressive dry output within safe headroom (< 0.85).
        let probe = out.synthesize_dry()?;
        let peak = probe.iter().map(|v| v.abs()).fold(0_f32, f32::max);
        if peak > 0.82 {
            let scale = 0.82 / f64::from(peak);
            for note in &mut out.notes {
                for lvl in &mut note.level_steps {
                    *lvl *= scale;
                }
            }
        }
        Ok(out)
    }
}

/// Source-audio analysis for a predominantly monophonic guitar performance.
/// Cue packets contain only time, pitch, evidence metadata, and relative intensity —
/// never source PCM or phase.
pub fn analyze_guitar_wav(path: &Path) -> Result<Performance> {
    let mut wav = hound::WavReader::open(path)?;
    let spec = wav.spec();
    if spec.channels != 1
        || !valid_rate(spec.sample_rate)
        || wav.duration() == 0
        || wav.duration() > spec.sample_rate * 90
    {
        return Err("Expected a mono guitar WAV at 8–96 kHz, up to 90 seconds".into());
    }
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => wav
            .samples::<f32>()
            .collect::<std::result::Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let scale = 2_f32.powi(i32::from(spec.bits_per_sample) - 1);
            wav.samples::<i32>()
                .map(|v| v.map(|n| n as f32 / scale))
                .collect::<std::result::Result<_, _>>()?
        }
    };
    analyze_guitar(&samples, spec.sample_rate)
}

fn cents_diff(a: f64, b: f64) -> f64 {
    if a <= 0. || b <= 0. {
        return f64::INFINITY;
    }
    1200. * (a / b).log2()
}

fn local_floor_at_scratch(
    spec: &[f64],
    k: usize,
    max_bin: usize,
    pad_bins: usize,
    buf: &mut Vec<f64>,
) -> f64 {
    let guard = (2 * pad_bins).max(4);
    let span = (5 * pad_bins).max(16);
    buf.clear();
    let left_lo = k.saturating_sub(span).max(1);
    let left_hi = k.saturating_sub(guard);
    if left_lo < left_hi {
        buf.extend_from_slice(&spec[left_lo..left_hi]);
    }
    let right_lo = (k + guard + 1).min(max_bin + 1);
    let right_hi = (k + span).min(max_bin);
    if right_lo <= right_hi {
        buf.extend_from_slice(&spec[right_lo..=right_hi]);
    }
    if buf.is_empty() {
        return 1e-12;
    }
    let mid = buf.len() / 2;
    let (_, &mut median, _) = buf.select_nth_unstable_by(mid, f64::total_cmp);
    median.max(1e-12)
}

fn is_continuously_driven_kind(kind: crate::studio_catalog::SourceRegenKind) -> bool {
    use crate::studio_catalog::SourceRegenKind;
    matches!(
        kind,
        SourceRegenKind::BowedLow
            | SourceRegenKind::BowedHigh
            | SourceRegenKind::WoodwindFlute
            | SourceRegenKind::WoodwindReed
            | SourceRegenKind::BrassBright
            | SourceRegenKind::BrassWarm
            | SourceRegenKind::KeyboardOrgan
            | SourceRegenKind::VoiceFemale
            | SourceRegenKind::VoiceMale
            | SourceRegenKind::VoiceEnsemble
    )
}

/// Calibrate per-hop `level_steps` for continuously driven families (bowed strings, woodwinds,
/// brass, sustained organs) against their steady non-decaying harmonic carrier RMS so performer
/// crescendos, decrescendos, and steady sustains reproduce without plucked-string ramp distortion.
fn calibrate_sustained_level_steps(
    note: &Note,
    target_rms: &[f64],
    rate: u32,
    kind: crate::studio_catalog::SourceRegenKind,
) -> Vec<f64> {
    let n_frames = note.hz.len();
    if n_frames == 0 {
        return Vec::new();
    }
    let nyquist_margin = f64::from(rate) * 0.48;
    let median = median_of_slice(&note.hz);
    let modes = build_source_note_modes(note, median, kind);
    let inharm_b = crate::acoustics_physics::inharmonicity_b_for_source(kind);
    let mut sum_w_sq = 0.0_f64;
    for &(h, w, _) in &modes {
        let ratio = crate::acoustics_physics::stiff_string_ratio(h, inharm_b);
        if ratio * median < nyquist_margin {
            sum_w_sq += w * w;
        }
    }
    let carrier_rms = (1.53 * (0.5 * sum_w_sq).sqrt()).max(0.20);
    let mut steps: Vec<f64> = (0..n_frames)
        .map(|k| {
            let tgt = target_rms.get(k).copied().unwrap_or(0.0);
            (tgt / carrier_rms).clamp(0.0, 3.8)
        })
        .collect();
    for _ in 0..2 {
        let sm = smooth(&steps);
        for k in 0..n_frames {
            let tgt = target_rms.get(k).copied().unwrap_or(0.0);
            let pred = sm[k] * carrier_rms;
            if pred > 1e-5 {
                let corr = (tgt / pred).clamp(0.55, 1.75);
                steps[k] = (steps[k] * corr).clamp(0.0, 3.85);
            }
        }
    }
    steps
}

fn calibrate_level_steps(note: &Note, target_rms: &[f64], rate: u32, hop_s: f64) -> Vec<f64> {
    let n_frames = note.hz.len();
    if n_frames == 0 {
        return Vec::new();
    }
    let fs = f64::from(rate);
    let inv_fs_hop = 1.0 / (fs * hop_s);
    let count = ((note.end - note.start) * fs).round_ties_even().max(1.) as usize;
    let median = median_of_slice(&note.hz);
    let params = build_string_mode_params(note, median, fs);
    let (initial_strength, mid_repicks) =
        collect_note_repicks(note, count, fs, 0, false).expect("non-strict repick collect");

    let mut state = crate::string_state::StringState::new();
    state.repick(initial_strength, &params.weights);
    let mut rp_cursor = 0usize;
    let mut prefix_sq = Vec::with_capacity(count + 1);
    prefix_sq.push(0.0_f64);
    let mut acc_sq = 0.0_f64;
    for i in 0..count {
        let f = interp(&note.hz, i as f64 * inv_fs_hop);
        let modal_sum = state.tick_cached(f, fs, &params.sample_losses, &params.pickups);
        // Calibrate against the un-enveloped modal carrier so boundary ramps are not inverted.
        let out = 1.53 * modal_sum;
        acc_sq += out * out;
        prefix_sq.push(acc_sq);
        while rp_cursor < mid_repicks.len() && mid_repicks[rp_cursor].0 == i {
            state.repick(mid_repicks[rp_cursor].1, &params.weights);
            rp_cursor += 1;
        }
    }
    let hop_samples = (hop_s * fs).round().max(1.) as usize;
    let half_w = ((0.010 * fs).round() as usize).max(hop_samples);
    let mut unit_rms = vec![0.0_f64; n_frames];
    for (k, slot) in unit_rms.iter_mut().enumerate() {
        let center = (k * hop_samples).min(count - 1);
        let mut lo = center.saturating_sub(half_w);
        let mut hi = (center + half_w).min(count);
        if hi - lo < 2 * half_w && count >= 2 * half_w {
            if lo == 0 {
                hi = 2 * half_w;
            } else if hi == count {
                lo = count - 2 * half_w;
            }
        }
        let len = (hi - lo).max(1) as f64;
        *slot = ((prefix_sq[hi] - prefix_sq[lo]).max(0.0) / len).sqrt();
    }
    let mut steps = vec![0.0_f64; n_frames];
    let mut fallback = 0.0_f64;
    for k in 0..n_frames {
        let tgt = target_rms.get(k).copied().unwrap_or(0.0);
        if unit_rms[k] > 1e-3 {
            let g = (tgt / unit_rms[k]).clamp(0.0, 3.8);
            steps[k] = g;
            fallback = g;
        } else {
            steps[k] = (fallback * 0.9).clamp(0.0, 3.8);
            fallback = steps[k];
        }
    }
    // Two multiplicative deconvolution passes compensate for synthesize_dry()'s smooth() kernel.
    for _ in 0..2 {
        let sm = smooth(&steps);
        for k in 0..n_frames {
            let tgt = target_rms.get(k).copied().unwrap_or(0.0);
            let pred = sm[k] * unit_rms[k];
            if pred > 1e-5 && unit_rms[k] > 2e-3 {
                let corr = (tgt / pred).clamp(0.5, 1.85);
                steps[k] = (steps[k] * corr).clamp(0.0, 3.85);
            }
        }
    }
    steps
}

/// Calibrate per-hop `level_steps` for non-guitar struck/plucked source families (`KeyboardStruck`,
/// `PluckedBass`, extended harp/mallets) against the exact `build_source_note_modes` modal carrier
/// rendered by `synthesize_non_voice_dry_cancellable`, avoiding double decay compensation in tails.
fn calibrate_source_struck_level_steps(
    note: &Note,
    target_rms: &[f64],
    rate: u32,
    hop_s: f64,
    kind: crate::studio_catalog::SourceRegenKind,
) -> Vec<f64> {
    let n_frames = note.hz.len();
    if n_frames == 0 {
        return Vec::new();
    }
    let fs = f64::from(rate);
    let inv_fs = 1.0 / fs;
    let inv_fs_hop = 1.0 / (fs * hop_s);
    let nyquist_margin = fs * 0.48;
    let count = ((note.end - note.start) * fs).round_ties_even().max(1.) as usize;
    let median = median_of_slice(&note.hz);
    let modes = build_source_note_modes(note, median, kind);
    let inharm_b = crate::acoustics_physics::inharmonicity_b_for_source(kind);
    let use_repick_modes = note.re_picks.is_some();
    let (initial_strength, mid_repicks) = if use_repick_modes {
        collect_note_repicks(note, count, fs, 0, false).expect("non-strict repick collect")
    } else {
        (1.0, Vec::new())
    };
    let precomputed_modes: Vec<(f64, f64, f64, f64)> = if !use_repick_modes {
        modes
            .iter()
            .map(|&(h, w, d)| {
                (
                    h,
                    w,
                    d,
                    crate::acoustics_physics::stiff_string_ratio(h, inharm_b),
                )
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut modes_state: Vec<_> = if use_repick_modes {
        modes
            .iter()
            .map(|&(h, w, d)| {
                crate::string_state::Mode::new_with_inharmonicity(h, w, d, inharm_b, fs)
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut rp_cursor = 0usize;
    let mut cycles = 0.0_f64;
    let mut prefix_sq = Vec::with_capacity(count + 1);
    prefix_sq.push(0.0_f64);
    let mut acc_sq = 0.0_f64;
    for i in 0..count {
        let t = i as f64 * inv_fs;
        let f = interp(&note.hz, i as f64 * inv_fs_hop);
        cycles += f;
        let phase = TAU * cycles * inv_fs;
        let modal_sum = if !use_repick_modes {
            let mut sum = 0.0_f64;
            for &(_, w, d, ratio) in &precomputed_modes {
                if ratio * f >= nyquist_margin {
                    continue;
                }
                sum += w * (ratio * phase).sin() * (-d * t).exp();
            }
            sum
        } else {
            let mut kick = if i == 0 { initial_strength } else { 0.0 };
            while rp_cursor < mid_repicks.len() && mid_repicks[rp_cursor].0 == i {
                kick += mid_repicks[rp_cursor].1;
                rp_cursor += 1;
            }
            modes_state
                .iter_mut()
                .map(|m| m.advance(f, fs, kick))
                .sum::<f64>()
        };
        let out = 1.53 * modal_sum;
        acc_sq += out * out;
        prefix_sq.push(acc_sq);
    }
    let hop_samples = (hop_s * fs).round().max(1.) as usize;
    let half_w = ((0.010 * fs).round() as usize).max(hop_samples);
    let mut unit_rms = vec![0.0_f64; n_frames];
    for (k, slot) in unit_rms.iter_mut().enumerate() {
        let center = (k * hop_samples).min(count - 1);
        let mut lo = center.saturating_sub(half_w);
        let mut hi = (center + half_w).min(count);
        if hi - lo < 2 * half_w && count >= 2 * half_w {
            if lo == 0 {
                hi = 2 * half_w;
            } else if hi == count {
                lo = count - 2 * half_w;
            }
        }
        let len = (hi - lo).max(1) as f64;
        *slot = ((prefix_sq[hi] - prefix_sq[lo]).max(0.0) / len).sqrt();
    }
    let eff_unit_at = |k: usize, g: f64, onset_ref: f64| -> f64 {
        if use_repick_modes {
            return unit_rms[k];
        }
        let cue_growth = (g / onset_ref.max(1e-4)).clamp(0.0, 4.0);
        let sr = ((cue_growth - 0.90) / 0.80).clamp(0.0, 1.0);
        if sr <= 0.0 {
            return unit_rms[k];
        }
        let tk = k as f64 * hop_s;
        let fk = note.hz[k];
        let mut raw_pw = 0.0_f64;
        let mut rel_pw = 0.0_f64;
        for &(h, w, d, ratio) in &precomputed_modes {
            if ratio * fk >= nyquist_margin {
                continue;
            }
            let a_raw = 1.53 * w * (-d * tk).exp();
            let eff_d = if h <= 1.5 {
                d * (1.0 - 0.92 * sr)
            } else {
                d * (1.0 - 0.65 * sr)
            };
            let a_rel = 1.53 * w * (-eff_d * tk).exp();
            raw_pw += 0.5 * a_raw * a_raw;
            rel_pw += 0.5 * a_rel * a_rel;
        }
        if unit_rms[k] > 1e-4 && raw_pw > 1e-12 {
            unit_rms[k] * (rel_pw / raw_pw).sqrt()
        } else {
            rel_pw.sqrt()
        }
    };

    let mut onset_seed = 0.0_f64;
    for (k, &ur) in unit_rms.iter().enumerate().take(n_frames.min(12)) {
        let tgt = target_rms.get(k).copied().unwrap_or(0.0);
        if ur > 1e-3 {
            onset_seed = onset_seed.max((tgt / ur).clamp(0.0, 3.8));
        }
    }
    let mut onset_ref = onset_seed.max(1e-4);
    let mut steps = vec![0.0_f64; n_frames];
    for pass in 0..2 {
        for (k, step_slot) in steps.iter_mut().enumerate().take(n_frames) {
            let tgt = target_rms.get(k).copied().unwrap_or(0.0);
            if tgt <= 1e-7 {
                *step_slot = 0.0;
                continue;
            }
            let mut lo = 0.0_f64;
            let mut hi = 3.85_f64;
            for _ in 0..18 {
                let mid = 0.5 * (lo + hi);
                let pred = mid * eff_unit_at(k, mid, onset_ref);
                if pred < tgt {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            *step_slot = 0.5 * (lo + hi);
        }
        if pass == 0 {
            let sm0 = smooth(&steps);
            onset_ref = sm0
                .iter()
                .take(12)
                .copied()
                .fold(0.0_f64, f64::max)
                .max(1e-4);
        }
    }
    for _ in 0..2 {
        let sm = smooth(&steps);
        let onset_sm = sm
            .iter()
            .take(12)
            .copied()
            .fold(0.0_f64, f64::max)
            .max(1e-4);
        for k in 0..n_frames {
            let tgt = target_rms.get(k).copied().unwrap_or(0.0);
            let pred = sm[k] * eff_unit_at(k, sm[k], onset_sm);
            if pred > 1e-6 {
                let corr = (tgt / pred).sqrt().clamp(0.70, 1.42);
                steps[k] = (steps[k] * corr).clamp(0.0, 3.85);
            }
        }
    }
    steps
}

/// Source-aware Stage 1 cue analyzer dispatcher (Audit H09).
/// Preserves `analyze_guitar` untouched for guitar/mid-range pitched sources while routing
/// low-register bass sources to the sub-75 Hz extractor and percussion to the unpitched
/// transient extractor.
pub fn analyze_for_source(
    input: &[f32],
    rate: u32,
    source: &crate::studio_catalog::SourceEntry,
) -> Result<(Performance, &'static str)> {
    analyze_for_source_cancellable(input, rate, source, None)
}

/// Cooperative-cancellable Stage 1 cue analyzer dispatcher (`A15`).
pub fn analyze_for_source_cancellable(
    input: &[f32],
    rate: u32,
    source: &crate::studio_catalog::SourceEntry,
    cancel: Option<&crate::app_jobs::CancellationToken>,
) -> Result<(Performance, &'static str)> {
    if cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled) {
        return Err("Stage 1 cue analysis cancelled".into());
    }
    let cap = source_analysis_capability(source);
    let perf = match cap {
        SourceAnalysisCapability::GuitarPitched => {
            analyze_guitar_for_source_cancellable(input, rate, Some(source), cancel)?
        }
        SourceAnalysisCapability::NeutralSingleSourcePitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 32.0,
                max_f0: 2200.0,
                hp_hz: 24.0,
                max_eval_hz_cap: 6000.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::PluckedExtendedPitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 30.0,
                max_f0: 3200.0,
                hp_hz: 24.0,
                max_eval_hz_cap: 7000.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::LowRegisterBassPitched => analyze_yin_pitched_band(
            input, rate, 6000.0, 30, 480, 28.0, 420.0, 22.0, 0.24, None, cancel,
        )?,
        SourceAnalysisCapability::BowedLowWidePitched => analyze_yin_pitched_band(
            input,
            rate,
            12000.0,
            60,
            720,
            36.0,
            1600.0,
            28.0,
            0.22,
            Some(source.regen_model.family_kind),
            cancel,
        )?,
        SourceAnalysisCapability::BowedHighPitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 125.0,
                max_f0: 3200.0,
                hp_hz: 95.0,
                max_eval_hz_cap: 7500.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::WoodwindFlutePitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 120.0,
                max_f0: 4200.0,
                hp_hz: 95.0,
                max_eval_hz_cap: 7800.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::WoodwindReedPitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 28.0,
                max_f0: 1800.0,
                hp_hz: 22.0,
                max_eval_hz_cap: 6000.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::BrassPitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 28.0,
                max_f0: 1600.0,
                hp_hz: 22.0,
                max_eval_hz_cap: 6000.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::KeyboardStruckPitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 27.5,
                max_f0: 4200.0,
                hp_hz: 22.0,
                max_eval_hz_cap: 7800.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::KeyboardSustainedPitched => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 32.0,
                max_f0: 4200.0,
                hp_hz: 25.0,
                max_eval_hz_cap: 7800.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::PitchedPercussionModal => analyze_pitched_with_config(
            input,
            rate,
            PitchedAnalyzerConfig {
                min_f0: 55.0,
                max_f0: 4200.0,
                hp_hz: 42.0,
                max_eval_hz_cap: 7800.0,
            },
            Some(source),
            cancel,
        )?,
        SourceAnalysisCapability::SoloVoice => {
            crate::voice_model::analyze_solo_voice_performance_cancellable(input, rate, cancel)?
        }
        SourceAnalysisCapability::UnpitchedPercussionTransient => {
            analyze_unpitched_percussion_cancellable(input, rate, cancel)?
        }
        SourceAnalysisCapability::Unsupported => {
            return Err(format!(
                "Multi-source ensemble '{}' ({}) is outside SpectraCraft's single-source Stage 1 scope; select a solo source profile.",
                source.name, source.id
            )
            .into());
        }
    };
    Ok((perf, cap.analyzer_label()))
}

/// Low-register pitched bass cue extractor (28-420 Hz, 22 Hz HPF, source-free).
/// Designed for 4/5-string electric bass and upright bass without modifying the
/// authoritative guitar analyzer (`analyze_guitar`).
pub fn analyze_low_register_bass(input: &[f32], rate: u32) -> Result<Performance> {
    analyze_yin_pitched_band(
        input, rate, 6000.0, 30, 480, 28.0, 420.0, 22.0, 0.24, None, None,
    )
}

/// Wide-register bowed-low cue extractor (36-1600 Hz, 28 Hz HPF, source-free) for double bass
/// arco (down to E1 ~41.2 Hz), cello (C2 ~65.4 Hz), and viola (up through 880+ Hz) without
/// ceiling clipping or octave folding (Audit F12).
pub fn analyze_bowed_low(input: &[f32], rate: u32) -> Result<Performance> {
    analyze_yin_pitched_band(
        input,
        rate,
        12000.0,
        60,
        720,
        36.0,
        1600.0,
        28.0,
        0.22,
        Some(crate::studio_catalog::SourceRegenKind::BowedLow),
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn analyze_yin_pitched_band(
    input: &[f32],
    rate: u32,
    fs: f64,
    hop_ds: usize,
    win_ds: usize,
    min_f0: f64,
    max_f0: f64,
    hp_hz: f64,
    cmndf_threshold: f64,
    sustained_kind: Option<crate::studio_catalog::SourceRegenKind>,
    cancel: Option<&crate::app_jobs::CancellationToken>,
) -> Result<Performance> {
    if !valid_rate(rate)
        || input.is_empty()
        || input.len() > rate as usize * 90
        || input.iter().any(|v| !v.is_finite() || v.abs() > 4.)
    {
        return Err("Invalid pitched-band input".into());
    }
    let hop_s = hop_ds as f64 / fs;
    let ratio = f64::from(rate) / fs;
    let cutoff = 0.42 / ratio.max(1.0);
    let mut smooth_dc = 0.0_f64;
    let hp = 1.0 - (-TAU * hp_hz / fs).exp();
    let ds_len = (input.len() as f64 / ratio).ceil() as usize;
    let mut s = Vec::with_capacity(ds_len + 1);
    for i in 0..ds_len {
        let t = i as f64 * ratio;
        let c = t.floor() as isize;
        let mut v = 0.0;
        let mut wsum = 0.0;
        for j in -16..=16 {
            let d = (c + j) as f64 - t;
            let w = 0.5 + 0.5 * (PI * d / 17.0).cos();
            let h = if d.abs() < 1e-12 {
                2.0 * cutoff
            } else {
                (TAU * cutoff * d).sin() / (PI * d)
            };
            if let Some(&a) = input.get((c + j) as usize) {
                v += f64::from(a) * h * w;
                wsum += h * w;
            }
        }
        let v = if wsum.abs() > 1e-6 { v / wsum } else { 0.0 };
        smooth_dc += hp * (v - smooth_dc);
        s.push(v - smooth_dc);
    }

    let frame_count = s.len().div_ceil(hop_ds);
    let half = win_ds / 2;
    let min_lag = ((fs / max_f0).floor() as usize).max(4);
    let max_lag = ((fs / min_f0).ceil() as usize).min(half.saturating_sub(1));
    let mut diff = vec![0.0_f64; max_lag + 1];
    let mut cmndf = vec![1.0_f64; max_lag + 1];
    let rms_half_win = ((fs * 0.006).round() as usize).max(16);
    let raw_half_win = ((f64::from(rate) * 0.006).round() as usize).max(16);

    let mut frame_rms = Vec::with_capacity(frame_count);
    let mut raw_frame_rms = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        let center = i * hop_ds;
        let r_lo = center.saturating_sub(rms_half_win);
        let r_hi = (center + rms_half_win).min(s.len());
        let rms = if r_hi > r_lo {
            (s[r_lo..r_hi].iter().map(|v| v * v).sum::<f64>() / (r_hi - r_lo) as f64).sqrt()
        } else {
            0.0
        };
        frame_rms.push(rms);

        let raw_c = ((i as f64 * hop_s * f64::from(rate)).round() as usize).min(input.len());
        let a_lo = raw_c.saturating_sub(raw_half_win);
        let a_hi = (raw_c + raw_half_win).min(input.len());
        let a_rms = if a_hi > a_lo {
            (input[a_lo..a_hi]
                .iter()
                .map(|&v| f64::from(v) * f64::from(v))
                .sum::<f64>()
                / (a_hi - a_lo) as f64)
                .sqrt()
        } else {
            0.0
        };
        raw_frame_rms.push(a_rms);
    }

    let max_rms = frame_rms.iter().copied().fold(0.0_f64, f64::max);
    let mut sorted_rms = frame_rms.clone();
    sorted_rms.sort_by(|a, b| a.total_cmp(b));
    let p05_rms = if sorted_rms.is_empty() {
        0.0
    } else {
        sorted_rms[(sorted_rms.len() * 5 / 100).min(sorted_rms.len() - 1)]
    };
    let gate_rms = (max_rms * 0.015).max(p05_rms * 2.8).clamp(0.00045, 0.0095);
    let silence_rms = (gate_rms * 0.65).max(0.00028);

    let mut frame_f0: Vec<Option<f64>> = Vec::with_capacity(frame_count);
    let mut frame_half_ok = vec![false; frame_count];

    for i in 0..frame_count {
        if i.is_multiple_of(32)
            && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
        {
            return Err("Pitched-band analysis cancelled".into());
        }
        let rms = frame_rms[i];
        if rms < gate_rms {
            frame_f0.push(None);
            continue;
        }
        let center = i * hop_ds;
        let win_start = center.saturating_sub(half);
        if win_start + win_ds > s.len() {
            frame_f0.push(None);
            continue;
        }
        let win = &s[win_start..win_start + win_ds];
        // Pre-onset silence guard: YIN integrates over `win[..half]`. Require active signal in
        // `win[..half]` so pre-attack silence never hallucinates pitch before physical onset.
        let half_rms = (win[..half].iter().map(|v| v * v).sum::<f64>() / half as f64).sqrt();
        if half_rms < gate_rms * 0.55 {
            frame_f0.push(None);
            continue;
        }
        frame_half_ok[i] = true;

        for tau in 1..=max_lag {
            let mut sum = 0.0;
            for k in 0..half {
                let d = win[k] - win[k + tau];
                sum += d * d;
            }
            diff[tau] = sum;
        }
        let mut running = 0.0;
        for tau in 1..=max_lag {
            running += diff[tau];
            cmndf[tau] = if running > 1e-18 {
                diff[tau] * (tau as f64) / running
            } else {
                1.0
            };
        }
        let mut best_tau: Option<usize> = None;
        let mut tau = min_lag;
        while tau <= max_lag {
            if cmndf[tau] < cmndf_threshold {
                while tau < max_lag && cmndf[tau + 1] < cmndf[tau] {
                    tau += 1;
                }
                let mut chosen_tau = tau;
                // YIN half-period disambiguation (de Cheveigne & Kawahara 2002): when H1 decays
                // below H2 (e.g. contrabass/bass release tails), T0/2 can dip below threshold with
                // elevated residual CMNDF (>= 0.075 from phase-inverted odd harmonics) while true
                // period T0 = 2 * tau has a substantially deeper period minimum AND real spectral
                // amplitude at 0.5*f_cur or 1.5*f_cur (preventing sub-octave drops on bow jitter).
                if cmndf[chosen_tau] >= 0.075 && chosen_tau * 2 <= max_lag {
                    let sub_lo = (chosen_tau * 2).saturating_sub(3).max(min_lag);
                    let sub_hi = (chosen_tau * 2 + 3).min(max_lag);
                    if let Some(t2) =
                        (sub_lo..=sub_hi).min_by(|&a, &b| cmndf[a].total_cmp(&cmndf[b]))
                    {
                        if cmndf[t2] < cmndf_threshold
                            && cmndf[t2] + 0.040 < cmndf[chosen_tau] * 0.60
                        {
                            let dft_amp = |freq_hz: f64| -> f64 {
                                let w_ang = TAU * freq_hz / fs;
                                let (mut re, mut im) = (0.0_f64, 0.0_f64);
                                for (idx_s, &sample_v) in win.iter().enumerate() {
                                    let ph = w_ang * idx_s as f64;
                                    re += sample_v * ph.cos();
                                    im -= sample_v * ph.sin();
                                }
                                (re * re + im * im).sqrt()
                            };
                            let f_cur = fs / chosen_tau as f64;
                            let a_cur = dft_amp(f_cur);
                            let a_sub1 = dft_amp(0.5 * f_cur);
                            let a_sub3 = dft_amp(1.5 * f_cur);
                            if a_cur > 1e-9
                                && (a_sub1 >= a_cur * 0.08
                                    || (a_sub1 >= a_cur * 0.03 && a_sub3 >= a_cur * 0.12))
                            {
                                chosen_tau = t2;
                            }
                        }
                    }
                }
                best_tau = Some(chosen_tau);
                break;
            }
            tau += 1;
        }
        let f0 = best_tau.and_then(|t0| {
            let refined = if t0 > min_lag && t0 < max_lag {
                let y0 = cmndf[t0 - 1];
                let y1 = cmndf[t0];
                let y2 = cmndf[t0 + 1];
                let denom = y0 - 2.0 * y1 + y2;
                if denom.abs() > 1e-12 {
                    (t0 as f64) + (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
                } else {
                    t0 as f64
                }
            } else {
                t0 as f64
            };
            let hz = fs / refined;
            if (min_f0..=max_f0).contains(&hz) {
                Some(hz)
            } else {
                None
            }
        });
        frame_f0.push(f0);
    }

    // Bounded <= 2-frame (10 ms) edge backfill ONLY where reference-half energy is already active
    // (replaces the earlier 8-frame blind smear into unvoiced bow/finger noise).
    for _ in 0..2 {
        let prev = frame_f0.clone();
        for i in 0..frame_count {
            if prev[i].is_none() && frame_rms[i] >= gate_rms * 1.6 && frame_half_ok[i] {
                if i + 1 < frame_count && prev[i + 1].is_some() {
                    frame_f0[i] = prev[i + 1];
                } else if i > 0 && prev[i - 1].is_some() {
                    frame_f0[i] = prev[i - 1];
                }
            }
        }
    }

    // 3-point single-frame pitch glitch suppressor (preserves continuous bends, slides, and vibrato).
    let raw_f0 = frame_f0.clone();
    for i in 1..frame_count.saturating_sub(1) {
        if let (Some(lp), Some(cp), Some(rp)) = (raw_f0[i - 1], raw_f0[i], raw_f0[i + 1]) {
            if cents_diff(cp, lp).abs() > 72.0
                && cents_diff(cp, rp).abs() > 72.0
                && cents_diff(lp, rp).abs() < 35.0
            {
                frame_f0[i] = Some(0.5 * (lp + rp));
            }
        }
    }

    // Bridge <= 3-frame (15 ms) bow-change or vibrato micro-dropouts inside active energy when
    // flanking pitches agree within < 85 cents.
    let mut k = 0usize;
    while k < frame_count {
        if frame_f0[k].is_some() {
            k += 1;
            continue;
        }
        let gap_a = k;
        while k < frame_count && frame_f0[k].is_none() {
            k += 1;
        }
        let gap_len = k - gap_a;
        if gap_a > 0
            && k < frame_count
            && gap_len <= 3
            && (gap_a..k).all(|m| frame_rms[m] >= gate_rms)
        {
            if let (Some(l_hz), Some(r_hz)) = (frame_f0[gap_a - 1], frame_f0[k]) {
                if cents_diff(l_hz, r_hz).abs() < 85.0 {
                    for off in 0..gap_len {
                        let frac = (off + 1) as f64 / (gap_len + 1) as f64;
                        frame_f0[gap_a + off] = Some(l_hz + (r_hz - l_hz) * frac);
                    }
                }
            }
        }
    }

    // Causal harmonic-comb onset backtrack for thick bowed/low strings: during the first 4-8
    // fundamental periods of bow-hair engagement (e.g. cello C2/C3, contrabass E1/E2), torsional
    // slip-stick motion and body modes above the Helmholtz resonance excite upper harmonics (H3..H18)
    // of `f0` before time-domain YIN CMNDF settles on the fundamental period. Prune orphan <7-frame
    // (<35 ms) bow-catch fragments that note assembly would discard anyway, stabilize initial <=40 ms
    // bow-pressure YIN lag skew when settled-pitch harmonic comb clearly dominates, and backtrack up
    // to 18 frames (90 ms) ONLY where local RMS proves active excitation AND Hann-windowed DFT
    // harmonic-comb share at `h * onset_ref_hz` (h = 1..=18) >= 0.45.
    let base_comb_win_ds = ((fs * 0.040).round() as usize).clamp(128, win_ds);
    let local_comb_share_ds = |center_sample: usize, f0_hz: f64| -> f64 {
        if f0_hz <= 0.0 || s.len() < 64 {
            return 0.0;
        }
        let period_win_ds = ((3.0 * fs / f0_hz).round() as usize).clamp(base_comb_win_ds, win_ds);
        let comb_half_ds = period_win_ds / 2;
        let lo = center_sample.saturating_sub(comb_half_ds);
        let hi = (lo + period_win_ds).min(s.len());
        let seg = &s[lo..hi];
        let n = seg.len();
        if n < 64 {
            return 0.0;
        }
        let mut wseg = Vec::with_capacity(n);
        let mut tot_pw = 0.0_f64;
        let denom = (n - 1) as f64;
        for (idx_s, &sv) in seg.iter().enumerate() {
            let hw = 0.5 - 0.5 * (TAU * idx_s as f64 / denom).cos();
            let wv = sv * hw;
            wseg.push(wv);
            tot_pw += wv * wv;
        }
        tot_pw *= n as f64 * 0.5;
        if tot_pw <= 1e-16 {
            return 0.0;
        }
        let nyq_eval = 0.44 * fs;
        let mut harm_pw = 0.0_f64;
        let mut low_harm_pw = 0.0_f64;
        for h in 1..=18usize {
            let fh = h as f64 * f0_hz;
            if fh >= nyq_eval {
                break;
            }
            let df_step = (fh * 0.018).clamp(1.5, 12.0);
            let mut best_lobe = 0.0_f64;
            for df_off in [-df_step, 0.0, df_step] {
                let f_probe = fh + df_off;
                if f_probe <= 15.0 || f_probe >= nyq_eval {
                    continue;
                }
                let w = TAU * f_probe / fs;
                let (mut re, mut im) = (0.0_f64, 0.0_f64);
                for (idx_s, &wv) in wseg.iter().enumerate() {
                    let ph = w * idx_s as f64;
                    re += wv * ph.cos();
                    im -= wv * ph.sin();
                }
                best_lobe = best_lobe.max(re * re + im * im);
            }
            let h_energy = 2.0 * best_lobe;
            harm_pw += h_energy;
            if h <= 4 {
                low_harm_pw += h_energy;
            }
        }
        if low_harm_pw < tot_pw * 0.025 {
            return 0.0;
        }
        (harm_pw / tot_pw).clamp(0.0, 1.0)
    };

    // Clear orphan <7-frame runs before onset backtracking so discarded sub-octave bow-catch blips
    // cannot block true fundamental onset backtracking.
    let mut prune_idx = 0usize;
    while prune_idx < frame_count {
        let Some(first_p) = frame_f0[prune_idx] else {
            prune_idx += 1;
            continue;
        };
        let r_start = prune_idx;
        let mut prev_p = first_p;
        prune_idx += 1;
        while prune_idx < frame_count {
            if let Some(p) = frame_f0[prune_idx] {
                if cents_diff(p, prev_p).abs() <= 90.0 {
                    prev_p = p;
                    prune_idx += 1;
                    continue;
                }
            }
            break;
        }
        if prune_idx - r_start < 7 {
            for slot in &mut frame_f0[r_start..prune_idx] {
                *slot = None;
            }
        }
    }

    let seed_f0 = frame_f0.clone();
    let mut scan = 0usize;
    while scan < frame_count {
        let Some(first_p) = seed_f0[scan] else {
            scan += 1;
            continue;
        };
        let run_start = scan;
        let mut prev_p = first_p;
        scan += 1;
        while scan < frame_count {
            if let Some(p) = seed_f0[scan] {
                if cents_diff(p, prev_p).abs() <= 90.0 {
                    prev_p = p;
                    scan += 1;
                    continue;
                }
            }
            break;
        }
        let run_end = scan;
        let run_len = run_end - run_start;
        if run_len >= 10 {
            let (ref_lo, ref_hi) = if run_len >= 16 {
                (run_start + 8, (run_start + 40).min(run_end))
            } else {
                (run_start, (run_start + 7).min(run_end))
            };
            let settled_vals: Vec<f64> =
                seed_f0[ref_lo..ref_hi].iter().filter_map(|&x| x).collect();
            let onset_ref_hz = dsp::median(&settled_vals);
            if run_len >= 16 && onset_ref_hz > 0.0 {
                let check_end = (run_start + 8).min(run_end);
                for (idx, slot) in frame_f0
                    .iter_mut()
                    .enumerate()
                    .take(check_end)
                    .skip(run_start)
                {
                    if let Some(raw_p) = *slot {
                        let dev_c = cents_diff(raw_p, onset_ref_hz).abs();
                        if (50.0..=165.0).contains(&dev_c) {
                            let ref_share = local_comb_share_ds(idx * hop_ds, onset_ref_hz);
                            let raw_share = local_comb_share_ds(idx * hop_ds, raw_p);
                            if ref_share >= 0.55 && ref_share >= raw_share + 0.06 {
                                *slot = Some(onset_ref_hz);
                            }
                        }
                    }
                }
            }
            let run_peak_rms = frame_rms[run_start..run_end]
                .iter()
                .copied()
                .fold(0.0_f64, f64::max);
            let min_onset_rms = (gate_rms * 2.0).max(run_peak_rms * 0.075);
            for step in 1..=18usize {
                let Some(idx) = run_start.checked_sub(step) else {
                    break;
                };
                if frame_f0[idx].is_some() || frame_rms[idx] < min_onset_rms {
                    break;
                }
                if local_comb_share_ds(idx * hop_ds, onset_ref_hz) >= 0.45 {
                    frame_f0[idx] = Some(onset_ref_hz);
                } else {
                    break;
                }
            }
        }
    }

    let mut frame_evidence = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        let status = if frame_rms[i] < silence_rms {
            EvidenceStatus::Silence
        } else if frame_f0[i].is_some() {
            EvidenceStatus::Supported
        } else {
            EvidenceStatus::Uncertain
        };
        frame_evidence.push(FrameEvidence {
            time_s: i as f64 * hop_s,
            level_rms: frame_rms[i],
            status,
            selected_hz: frame_f0[i],
            tonal_fraction: if frame_f0[i].is_some() { 0.92 } else { 0.0 },
            hypotheses: Vec::new(),
        });
    }

    let mut notes = Vec::new();
    let duration_s = input.len() as f64 / f64::from(rate);
    let min_note_peak_rms = gate_rms * 2.1;
    let mut i = 0usize;
    while i < frame_count {
        let Some(first_hz) = frame_f0[i] else {
            i += 1;
            continue;
        };
        let start_idx = i;
        let mut hz_vec = vec![first_hz];
        let mut last_hz = first_hz;
        let mut j = i + 1;
        while j < frame_count {
            if let Some(hz) = frame_f0[j] {
                let cents = 1200.0 * (hz / last_hz).log2().abs();
                if cents > 90.0 {
                    break;
                }
                hz_vec.push(hz);
                last_hz = hz;
                j += 1;
            } else {
                break;
            }
        }
        let seg_peak_rms = frame_rms[start_idx..j]
            .iter()
            .copied()
            .fold(0.0_f64, f64::max);
        if hz_vec.len() >= 7 && seg_peak_rms >= min_note_peak_rms {
            let start_s = (start_idx as f64 * hop_s).clamp(0.0, duration_s);
            let end_s = (j as f64 * hop_s).min(duration_s);
            if end_s > start_s + 0.030 {
                let mut note = Note {
                    string_id: None,
                    re_picks: None,
                    start: start_s,
                    end: end_s,
                    hz: hz_vec,
                    level_steps: vec![0.1; j - start_idx],
                    _accent: None,
                    shape: Shape::default(),
                };
                note.level_steps = if let Some(kind) = sustained_kind {
                    calibrate_sustained_level_steps(&note, &raw_frame_rms[start_idx..j], rate, kind)
                } else {
                    raw_frame_rms[start_idx..j]
                        .iter()
                        .map(|&r| (r * 1.15).clamp(0.01, 3.5))
                        .collect()
                };
                notes.push(note);
            }
        }
        i = j;
    }

    Ok(Performance {
        rate,
        samples: input.len(),
        hop_s,
        notes,
        frame_evidence,
        voice_track: None,
    })
}

/// Unpitched percussion transient cue extractor (source-free broadband hit envelope).
/// Extracts transient onset times and RMS decay envelopes with `unpitched_transient = true`
/// so Stage 1 synthesizes deterministic broadband percussion transients with 0% false voicing.
pub fn analyze_unpitched_percussion(input: &[f32], rate: u32) -> Result<Performance> {
    analyze_unpitched_percussion_cancellable(input, rate, None)
}

fn analyze_unpitched_percussion_cancellable(
    input: &[f32],
    rate: u32,
    cancel: Option<&crate::app_jobs::CancellationToken>,
) -> Result<Performance> {
    if !valid_rate(rate)
        || input.is_empty()
        || input.len() > rate as usize * 90
        || input.iter().any(|v| !v.is_finite() || v.abs() > 4.)
    {
        return Err("Invalid percussion input".into());
    }
    const HOP_S: f64 = 0.005;
    let hop = ((f64::from(rate) * HOP_S).round() as usize).max(1);
    let win = hop * 2; // 10 ms RMS window
    let frame_count = input.len().div_ceil(hop);
    let mut energies = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        if i.is_multiple_of(64)
            && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
        {
            return Err("Percussion analysis cancelled".into());
        }
        let pos = i * hop;
        let end = (pos + win).min(input.len());
        let rms = if end > pos {
            (input[pos..end]
                .iter()
                .map(|&v| f64::from(v) * f64::from(v))
                .sum::<f64>()
                / (end - pos) as f64)
                .sqrt()
        } else {
            0.0
        };
        energies.push(rms);
    }

    let mut frame_evidence = Vec::with_capacity(frame_count);
    for (i, &rms) in energies.iter().enumerate() {
        frame_evidence.push(FrameEvidence {
            time_s: i as f64 * HOP_S,
            level_rms: rms,
            status: if rms < 0.005 {
                EvidenceStatus::Silence
            } else {
                EvidenceStatus::OutOfTarget
            },
            selected_hz: None,
            tonal_fraction: 0.0,
            hypotheses: Vec::new(),
        });
    }

    let duration_s = input.len() as f64 / f64::from(rate);
    let mut notes = Vec::new();
    let min_gap_frames = 8usize; // 40 ms refractory
    let mut last_onset: Option<usize> = None;
    for i in 0..energies.len() {
        let prev = if i == 0 { 0.0 } else { energies[i - 1] };
        let curr = energies[i];
        if curr > 0.025 && curr > prev * 2.5 && last_onset.is_none_or(|l| i >= l + min_gap_frames) {
            last_onset = Some(i);
            let start_frame = if i > 0 && prev > 0.010 { i - 1 } else { i };
            let peak_rms = curr
                .max(energies.get(i + 1).copied().unwrap_or(0.0))
                .max(0.03);
            let floor = (peak_rms * 0.08).max(0.005);
            let mut end_frame = (start_frame + 5).min(energies.len());
            while end_frame < energies.len()
                && end_frame < start_frame + 50
                && energies[end_frame] > floor
            {
                end_frame += 1;
            }
            let steps: Vec<f64> = energies[start_frame..end_frame]
                .iter()
                .map(|&e| (e * 1.15).clamp(0.005, 3.5))
                .collect();
            if !steps.is_empty() {
                let start_s = (start_frame as f64 * HOP_S).clamp(0.0, duration_s);
                let end_s = ((end_frame as f64 * HOP_S).max(start_s + 0.025)).min(duration_s);
                if end_s > start_s + 0.010 {
                    notes.push(Note {
                        string_id: None,
                        re_picks: None,
                        start: start_s,
                        end: end_s,
                        hz: vec![180.0; steps.len()],
                        level_steps: steps,
                        _accent: None,
                        shape: Shape {
                            mode_weights: BTreeMap::new(),
                            decay_per_second: BTreeMap::new(),
                            unpitched_transient: true,
                        },
                    });
                }
            }
        }
    }

    Ok(Performance {
        rate,
        samples: input.len(),
        hop_s: HOP_S,
        notes,
        frame_evidence,
        voice_track: None,
    })
}

pub fn analyze_guitar(input: &[f32], rate: u32) -> Result<Performance> {
    analyze_guitar_for_source_cancellable(input, rate, None, None)
}

pub fn analyze_guitar_cancellable(
    input: &[f32],
    rate: u32,
    cancel: Option<&crate::app_jobs::CancellationToken>,
) -> Result<Performance> {
    analyze_guitar_for_source_cancellable(input, rate, None, cancel)
}

fn analyze_guitar_for_source_cancellable(
    input: &[f32],
    rate: u32,
    source_for_headroom: Option<&crate::studio_catalog::SourceEntry>,
    cancel: Option<&crate::app_jobs::CancellationToken>,
) -> Result<Performance> {
    let is_plucked_acoustic = source_for_headroom.is_some_and(|src| {
        src.regen_model.family_kind == crate::studio_catalog::SourceRegenKind::PluckedAcoustic
    });
    if !valid_rate(rate)
        || input.is_empty()
        || input.len() > rate as usize * 90
        || input.iter().any(|v| !v.is_finite() || v.abs() > 4.)
    {
        return Err("Invalid guitar input".into());
    }
    const FS: f64 = 12000.;
    const H: usize = 60;
    const WIN: usize = 480;
    const NFFT: usize = 4096;
    const LAG: usize = 156;
    const HOP_S: f64 = 0.005;
    const MIN_F0: f64 = 75.0;
    const MAX_F0: f64 = 1400.0;

    let mut s = Vec::with_capacity((input.len() * 12000 / rate as usize) + 1);
    let ratio = f64::from(rate) / FS;
    let cutoff = 0.42 / ratio.max(1.);
    let mut smooth_dc = 0.;
    // 65 Hz DC/rumble filter preserves low E2 (82.41 Hz) fundamental energy.
    let hp = 1. - (-TAU * 65. / FS).exp();
    // Windowed sinc prevents high partials from aliasing during downsampling.
    for i in 0..(input.len() as f64 / ratio).ceil() as usize {
        let t = i as f64 * ratio;
        let c = t.floor() as isize;
        let mut v = 0.;
        let mut wsum = 0.;
        for j in -24..=24 {
            let d = (c + j) as f64 - t;
            let w = 0.5 + 0.5 * (PI * d / 25.).cos();
            let h = if d.abs() < 1e-12 {
                2. * cutoff
            } else {
                (TAU * cutoff * d).sin() / (PI * d)
            };
            if let Some(&a) = input.get((c + j) as usize) {
                v += a as f64 * h * w;
                wsum += h * w;
            }
        }
        let v = if wsum.abs() > 1e-6 { v / wsum } else { 0. };
        smooth_dc += hp * (v - smooth_dc);
        s.push(v - smooth_dc);
    }

    let frame_count = s.len().div_ceil(H);
    let max_eval_hz = 5500.0_f64.min(f64::from(rate) * 0.45);
    let df = FS / NFFT as f64;
    let max_bin = ((max_eval_hz / df).floor() as usize).min(NFFT / 2 - 1);
    let hann_win = dsp::hann(WIN);
    let spec_scale = 2.0 / hann_win.iter().sum::<f64>();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(NFFT);
    let mut fft_buf = vec![Complex::new(0., 0.); NFFT];
    let mut fft_scratch = vec![Complex::new(0., 0.); fft.get_inplace_scratch_len()];
    let mut raw_peaks: Vec<(f64, f64, f64, usize)> = Vec::new();
    let mut covered = vec![false; max_bin + 2];
    let mut floor_scratch: Vec<f64> = Vec::with_capacity(128);

    let mut levels = Vec::with_capacity(frame_count);
    let mut raw_levels = Vec::with_capacity(frame_count);
    let mut frame_specs: Vec<Vec<f64>> = Vec::with_capacity(frame_count);
    let mut frame_hyps: Vec<Vec<PitchHypothesis>> = Vec::with_capacity(frame_count);
    let mut frame_tonal: Vec<f64> = Vec::with_capacity(frame_count);
    let mut frame_peak_hz: Vec<f64> = Vec::with_capacity(frame_count);
    let raw_half = ((0.005 * f64::from(rate)).round() as usize).max(1);

    for i in 0..frame_count {
        if i.is_multiple_of(32)
            && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
        {
            return Err("Guitar analysis cancelled".into());
        }
        let c = i * H;
        let get = |j: isize| s.get((c as isize + j) as usize).copied().unwrap_or(0.);
        let rms_10ms = ((-60..60).map(|j| get(j).powi(2)).sum::<f64>() / 120.).sqrt();
        levels.push(rms_10ms);
        let raw_c = ((i as f64 * HOP_S * f64::from(rate)).round() as usize).min(input.len());
        let r_lo = raw_c.saturating_sub(raw_half);
        let r_hi = (raw_c + raw_half).min(input.len());
        let r_rms = if r_hi > r_lo {
            (input[r_lo..r_hi]
                .iter()
                .map(|&v| f64::from(v) * f64::from(v))
                .sum::<f64>()
                / (r_hi - r_lo) as f64)
                .sqrt()
        } else {
            0.0
        };
        raw_levels.push(r_rms);

        let mut frame = [0.; WIN];
        for (j, x) in frame.iter_mut().enumerate() {
            *x = get(j as isize - WIN as isize / 2);
        }
        let mean = frame.iter().sum::<f64>() / WIN as f64;
        for j in 0..WIN {
            frame[j] -= mean;
            fft_buf[j] = Complex::new(frame[j] * hann_win[j], 0.0);
        }
        fft_buf[WIN..].fill(Complex::new(0., 0.));
        fft.process_with_scratch(&mut fft_buf, &mut fft_scratch);
        let spec: Vec<f64> = fft_buf[..=max_bin + 1]
            .iter()
            .map(|v| v.norm() * spec_scale)
            .collect();
        let total_power: f64 = spec[1..=max_bin].iter().map(|v| v * v).sum();
        let max_spec = spec[1..=max_bin].iter().copied().fold(0., f64::max);

        // Extract prominent spectral peaks with local median floor.
        let mut prom_peaks: Vec<(f64, f64, f64)> = Vec::new();
        let mut tonal_power = 0.0_f64;
        let mut strongest_peak_hz = 0.0_f64;
        let mut strongest_peak_amp = 0.0_f64;
        let pad_bins = NFFT / WIN;
        if max_spec > 1e-8 && total_power > 1e-16 {
            raw_peaks.clear();
            let min_peak = max_spec * 0.014;
            for k in 2..max_bin {
                let v = spec[k];
                if v > spec[k - 1] && v >= spec[k + 1] && v >= min_peak {
                    let floor =
                        local_floor_at_scratch(&spec, k, max_bin, pad_bins, &mut floor_scratch);
                    let prom = v / floor;
                    if prom >= 2.2 {
                        let hz = dsp::refined_bin(&spec, k) * df;
                        if (65.0..=max_eval_hz).contains(&hz) {
                            raw_peaks.push((hz, v, prom, k));
                        }
                    }
                }
            }
            raw_peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
            raw_peaks.truncate(24);
            let lobe_half = (pad_bins + 3).min(12);
            covered.fill(false);
            for &(hz, amp, prom, k) in &raw_peaks {
                if amp > strongest_peak_amp {
                    strongest_peak_amp = amp;
                    strongest_peak_hz = hz;
                }
                prom_peaks.push((hz, amp, prom));
                for b in k.saturating_sub(lobe_half)..=(k + lobe_half).min(max_bin) {
                    if !covered[b] {
                        covered[b] = true;
                        tonal_power += spec[b] * spec[b];
                    }
                }
            }
        }
        let tonal_fraction = (tonal_power / total_power.max(1e-18)).clamp(0., 1.);
        frame_tonal.push(tonal_fraction);
        frame_peak_hz.push(strongest_peak_hz);

        // Normalized autocorrelation (NSDF) without upper-harmonic lag penalty.
        let mut prefix = [0.; WIN + 1];
        for (j, x) in frame.iter().enumerate() {
            prefix[j + 1] = prefix[j] + x * x;
        }
        let mut nsdf = [0.; LAG + 1];
        if prefix[WIN] > 1e-11 {
            for lag in 8..=LAG {
                let cross = frame[..WIN - lag]
                    .iter()
                    .zip(&frame[lag..])
                    .map(|(a, b)| a * b)
                    .sum::<f64>();
                nsdf[lag] = 2. * cross / (prefix[WIN - lag] + prefix[WIN] - prefix[lag]).max(1e-12);
            }
        }
        let nsdf_at = |hz: f64| -> f64 {
            let lag = FS / hz;
            let lo = lag.floor() as usize;
            if lo < 8 || lo + 1 > LAG {
                return 0.0;
            }
            let frac = lag - lo as f64;
            (nsdf[lo] + frac * (nsdf[lo + 1] - nsdf[lo])).clamp(0.0, 1.0)
        };

        // Gather candidate fundamentals from spectral subharmonics and NSDF peaks.
        let mut raw_cands: Vec<f64> = Vec::new();
        for &(p_hz, _, _) in prom_peaks.iter().take(10) {
            for d in 1..=6 {
                let cand = p_hz / d as f64;
                if (MIN_F0..=MAX_F0).contains(&cand) {
                    raw_cands.push(cand);
                }
            }
        }
        for p in 10..LAG {
            if nsdf[p] > 0.30 && nsdf[p] > nsdf[p - 1] && nsdf[p] >= nsdf[p + 1] {
                let (a, b, c) = (nsdf[p - 1], nsdf[p], nsdf[p + 1]);
                let denom = (a - 2. * b + c).min(-1e-9);
                let lag = p as f64 + (0.5 * (a - c) / denom).clamp(-0.5, 0.5);
                let cand = FS / lag;
                if (MIN_F0..=MAX_F0).contains(&cand) {
                    raw_cands.push(cand);
                }
            }
        }
        raw_cands.sort_by(f64::total_cmp);
        let mut cands: Vec<f64> = Vec::new();
        for c in raw_cands {
            if cands
                .last()
                .is_none_or(|&prev| cents_diff(c, prev).abs() > 25.0)
            {
                cands.push(c);
            }
        }

        let total_peak_power: f64 = prom_peaks.iter().map(|p| p.1 * p.1).sum();
        let mut scored: Vec<PitchHypothesis> = Vec::new();
        if total_peak_power > 1e-16 {
            for &f0 in &cands {
                let mut odd_power = 0.0;
                let mut even_power = 0.0;
                let mut harmonic_count = 0usize;
                let mut h1_present = false;
                let mut h5_or_h7_present = false;
                let mut refined_num = 0.0;
                let mut refined_den = 0.0;
                let max_h = ((max_eval_hz / f0).floor() as usize).clamp(1, 10);
                for h in 1..=max_h {
                    let target = h as f64 * f0;
                    let tol = (df * 1.9).max(target * 0.019);
                    let mut best_match: Option<(f64, f64)> = None;
                    for &(p_hz, amp, _) in &prom_peaks {
                        if (p_hz - target).abs() <= tol && best_match.is_none_or(|(_, ba)| amp > ba)
                        {
                            best_match = Some((p_hz, amp));
                        }
                    }
                    if let Some((p_hz, amp)) = best_match {
                        let pw = amp * amp;
                        if h == 1 {
                            h1_present = true;
                        }
                        if h == 5 || h == 7 {
                            h5_or_h7_present = true;
                        }
                        if h % 2 == 1 {
                            odd_power += pw;
                        } else {
                            even_power += pw;
                        }
                        harmonic_count += 1;
                        let w = pw / h as f64;
                        refined_num += (p_hz / h as f64) * w;
                        refined_den += w;
                    }
                }
                // Reject phantom fundamentals inferred from a single high-frequency peak:
                // require either the fundamental itself (h=1) or >= 2 supported harmonics.
                if harmonic_count == 0 || (harmonic_count < 2 && !h1_present) {
                    continue;
                }
                let f0_ref = if refined_den > 0. {
                    (refined_num / refined_den).clamp(MIN_F0, MAX_F0)
                } else {
                    f0
                };
                let matched_pw = odd_power + even_power;
                let explained = (matched_pw / total_peak_power).clamp(0., 1.);
                let odd_ratio = (odd_power / matched_pw.max(1e-18)).clamp(0., 1.);
                let ac = nsdf_at(f0_ref);

                // Penalize subharmonic aliases (e.g. f0/2 when true signal is f0) that lack
                // odd-harmonic support while leaving pure sines (h=1 => odd_ratio=1) intact.
                let mut odd_factor = if odd_ratio < 0.03 {
                    0.30
                } else if odd_ratio < 0.09 {
                    0.70
                } else {
                    1.0
                };
                // Guard against 2:3 dyad phantom subharmonics (e.g. G3+D4 mimicking G2):
                // all detected harmonics are multiples of 2 or 3 with h1, h5, and h7 absent.
                if !h1_present && !h5_or_h7_present && max_h >= 5 {
                    odd_factor *= 0.45;
                }

                // Guard against octave-up locking when true fundamental is weak: check if
                // odd half-harmonics (0.5, 1.5, 2.5, 3.5 * f0_ref) carry real tonal power.
                let mut sub_odd_power = 0.0;
                let mut sub_odd_count = 0usize;
                if f0_ref * 0.5 >= MIN_F0 {
                    for half_h in [0.5, 1.5, 2.5, 3.5, 4.5] {
                        let target = half_h * f0_ref;
                        if target >= max_eval_hz {
                            break;
                        }
                        let tol = (df * 1.9).max(target * 0.019);
                        if let Some(&(_, amp, _)) = prom_peaks
                            .iter()
                            .filter(|&&(p_hz, _, _)| (p_hz - target).abs() <= tol)
                            .max_by(|a, b| a.1.total_cmp(&b.1))
                        {
                            sub_odd_power += amp * amp;
                            sub_odd_count += 1;
                        }
                    }
                }
                let sub_odd_share = sub_odd_power / total_peak_power;
                let sub_guard =
                    if sub_odd_share > 0.14 || (sub_odd_count >= 2 && sub_odd_share > 0.05) {
                        0.50
                    } else if sub_odd_share > 0.06 {
                        0.75
                    } else {
                        1.0
                    };

                let density = (harmonic_count.min(5) as f64) / (max_h.clamp(1, 5) as f64);
                let h1_bonus = if h1_present { 0.04 } else { 0.0 };
                let score = (0.54 * explained
                    + 0.22 * ac
                    + 0.12 * density
                    + 0.08 * tonal_fraction
                    + h1_bonus)
                    * odd_factor
                    * sub_guard;
                scored.push(PitchHypothesis {
                    hz: f0_ref,
                    score,
                    explained_fraction: explained,
                    harmonic_count,
                    odd_harmonic_ratio: odd_ratio,
                    autocorr: ac,
                    yin_confidence: None,
                });
            }
        }

        // Deduplicate hypotheses within 35 cents, keeping highest score.
        scored.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut hyps: Vec<PitchHypothesis> = Vec::new();
        for h in scored {
            if hyps
                .iter()
                .all(|prev| cents_diff(h.hz, prev.hz).abs() > 35.0)
            {
                hyps.push(h);
                if hyps.len() == 4 {
                    break;
                }
            }
        }
        frame_hyps.push(hyps);
        frame_specs.push(spec);
    }

    let max_level = levels.iter().copied().fold(0., f64::max);
    if max_level < 1e-5 {
        let frame_evidence = (0..frame_count)
            .map(|i| FrameEvidence {
                time_s: i as f64 * HOP_S,
                level_rms: levels[i],
                status: EvidenceStatus::Silence,
                selected_hz: None,
                tonal_fraction: frame_tonal[i],
                hypotheses: Vec::new(),
            })
            .collect();
        return Ok(Performance {
            rate,
            samples: input.len(),
            hop_s: HOP_S,
            notes: Vec::new(),
            frame_evidence,
            voice_track: None,
        });
    }
    // Low enough to retain quiet attacks (~-30 dB vs peak) while staying above silence floor.
    let silence_floor = (max_level * 0.015).max(0.0008);

    // Frame-level classification separating Silence, OutOfTarget, Uncertain, and Supported.
    let mut status = vec![EvidenceStatus::Silence; frame_count];
    let mut selected = vec![None::<f64>; frame_count];
    let mut prev_hz: Option<f64> = None;

    for i in 0..frame_count {
        if levels[i] < silence_floor {
            status[i] = EvidenceStatus::Silence;
            prev_hz = None;
            continue;
        }
        let hyps = &frame_hyps[i];
        if hyps.is_empty() || frame_tonal[i] < 0.24 {
            status[i] = EvidenceStatus::OutOfTarget;
            prev_hz = None;
            continue;
        }
        let best = &hyps[0];
        // If strongest spectral peak is above guitar fundamental band and no multi-harmonic
        // guitar series explains it, classify as out-of-target.
        if frame_peak_hz[i] > MAX_F0 * 1.1 && best.harmonic_count < 2 {
            status[i] = EvidenceStatus::OutOfTarget;
            prev_hz = None;
            continue;
        }
        if best.score < 0.34 {
            status[i] = EvidenceStatus::OutOfTarget;
            prev_hz = None;
            continue;
        }
        if best.score < 0.44 {
            status[i] = EvidenceStatus::Uncertain;
            prev_hz = None;
            continue;
        }

        // Check competing hypotheses (> 100 cents apart).
        let competing = hyps
            .iter()
            .skip(1)
            .find(|h| cents_diff(h.hz, best.hz).abs() > 100.0);
        if let Some(alt) = competing {
            let ratio = alt.score / best.score.max(1e-9);
            // If two distant pitch hypotheses have nearly equal evidence and neither explains
            // the tonal spectrum alone, check whether temporal context clearly favors one;
            // if not (or if both carry comparable independent harmonic energy), abstain.
            if ratio >= 0.86 && best.explained_fraction < 0.72 {
                let min_cont_expl = if is_plucked_acoustic { 0.18 } else { 0.56 };
                let cont_tol = if is_plucked_acoustic { 55.0 } else { 45.0 };
                let chosen = prev_hz
                    .and_then(|p| {
                        let d0 = cents_diff(best.hz, p).abs();
                        let d1 = cents_diff(alt.hz, p).abs();
                        if d0 < cont_tol && d1 > 120.0 && best.explained_fraction >= min_cont_expl {
                            Some(best.hz)
                        } else if d1 < cont_tol
                            && d0 > 120.0
                            && alt.explained_fraction >= min_cont_expl
                            && (ratio >= 0.93 || is_plucked_acoustic)
                        {
                            Some(alt.hz)
                        } else if is_plucked_acoustic {
                            hyps.iter()
                                .find(|h| {
                                    h.score >= best.score * 0.55
                                        && h.score >= 0.38
                                        && h.harmonic_count >= 2
                                        && h.explained_fraction >= 0.18
                                        && cents_diff(h.hz, p).abs() < 55.0
                                })
                                .map(|h| h.hz)
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        if is_plucked_acoustic
                            && best.score >= 0.42
                            && best.harmonic_count >= 3
                            && alt.harmonic_count >= 3
                            && best.explained_fraction >= 0.20
                        {
                            // Anchor Voice 0 deterministically on the lower non-subharmonic plucked string.
                            hyps.iter()
                                .filter(|h| {
                                    h.score >= best.score * 0.78
                                        && h.harmonic_count >= 3
                                        && h.explained_fraction >= 0.18
                                        && h.autocorr >= 0.35
                                })
                                .min_by(|a, b| a.hz.total_cmp(&b.hz))
                                .map(|h| h.hz)
                        } else {
                            None
                        }
                    });
                if let Some(hz) = chosen {
                    status[i] = EvidenceStatus::Supported;
                    selected[i] = Some(hz);
                    prev_hz = Some(hz);
                } else {
                    status[i] = EvidenceStatus::Uncertain;
                    selected[i] = None;
                    prev_hz = None;
                }
                continue;
            }
        }

        // Gentle continuity tie-breaker only among top-scoring hypotheses within 6% of best.
        let chosen_hz = if let Some(p) = prev_hz {
            hyps.iter()
                .filter(|h| h.score >= best.score * 0.94)
                .min_by(|a, b| {
                    let ca = (1.0 - a.score) + 0.06 * (cents_diff(a.hz, p).abs() / 1200.).min(1.);
                    let cb = (1.0 - b.score) + 0.06 * (cents_diff(b.hz, p).abs() / 1200.).min(1.);
                    ca.total_cmp(&cb)
                })
                .map(|h| h.hz)
                .unwrap_or(best.hz)
        } else {
            best.hz
        };

        status[i] = EvidenceStatus::Supported;
        selected[i] = Some(chosen_hz);
        prev_hz = Some(chosen_hz);
    }

    // Reclassify isolated ultra-short islands (< 6 frames = 30 ms) or ultra-steep
    // single-partial sweeps (> 10,000 cents/s) as OutOfTarget rather than guitar notes.
    let mut idx = 0;
    while idx < frame_count {
        if status[idx] != EvidenceStatus::Supported {
            idx += 1;
            continue;
        }
        let a = idx;
        while idx < frame_count && status[idx] == EvidenceStatus::Supported {
            idx += 1;
        }
        let b = idx;
        let len = b - a;
        let mean_harm = (a..b)
            .map(|k| frame_hyps[k].first().map_or(0, |h| h.harmonic_count))
            .sum::<usize>() as f64
            / len as f64;
        let max_rate_cents_per_s = if len >= 3 {
            (a..b - 1)
                .map(|k| cents_diff(selected[k + 1].unwrap(), selected[k].unwrap()).abs() / HOP_S)
                .fold(0., f64::max)
        } else {
            0.0
        };
        if len < 6 || (mean_harm < 1.5 && max_rate_cents_per_s > 9000.0) {
            for k in a..b {
                status[k] = EvidenceStatus::OutOfTarget;
                selected[k] = None;
            }
        }
    }

    // Build FrameEvidence before micro-gap bridging so raw abstentions remain visible!
    let frame_evidence: Vec<FrameEvidence> = (0..frame_count)
        .map(|i| FrameEvidence {
            time_s: i as f64 * HOP_S,
            level_rms: levels[i],
            status: status[i],
            selected_hz: selected[i],
            tonal_fraction: frame_tonal[i],
            hypotheses: frame_hyps[i].clone(),
        })
        .collect();

    // Assemble continuous supported pitch array, bridging ONLY <= 3-frame (15 ms)
    // micro-glitches inside a continuing note where both sides agree within 100 cents
    // and energy remains active (NEVER bridge silence, OutOfTarget clicks/chirps, or
    // longer Uncertain regions).
    let mut f = vec![0.0_f64; frame_count];
    for i in 0..frame_count {
        if status[i] == EvidenceStatus::Supported {
            f[i] = selected[i].unwrap_or(0.0);
        }
    }
    let mut j = 0;
    while j < frame_count {
        if f[j] > 0. {
            j += 1;
            continue;
        }
        let a = j;
        while j < frame_count && f[j] == 0. {
            j += 1;
        }
        let gap_len = j - a;
        let non_silent =
            (a..j).all(|k| status[k] == EvidenceStatus::Uncertain && levels[k] >= silence_floor);
        let acoustic_decay_micro_dropout = is_plucked_acoustic
            && a > 0
            && j < frame_count
            && gap_len <= 2
            && cents_diff(f[a - 1], f[j]).abs() < 35.0
            && (a..j)
                .all(|k| status[k] != EvidenceStatus::Silence && levels[k] >= silence_floor * 1.35);
        if a > 0
            && j < frame_count
            && ((gap_len <= 3 && non_silent && cents_diff(f[a - 1], f[j]).abs() < 100.0)
                || acoustic_decay_micro_dropout)
        {
            let (l, r) = (f[a - 1], f[j]);
            for (offset, slot) in f[a..j].iter_mut().enumerate() {
                *slot = l + (r - l) * (offset + 1) as f64 / (gap_len + 1) as f64;
            }
        }
    }

    // Light 3-point median filter strictly inside supported runs (never across boundaries)
    // to reject single-frame glitches while preserving slides and bends.
    let f_raw = f.clone();
    for i in 1..frame_count.saturating_sub(1) {
        if f_raw[i - 1] > 0. && f_raw[i] > 0. && f_raw[i + 1] > 0. {
            let d_prev = cents_diff(f_raw[i], f_raw[i - 1]).abs();
            let d_next = cents_diff(f_raw[i], f_raw[i + 1]).abs();
            let d_span = cents_diff(f_raw[i - 1], f_raw[i + 1]).abs();
            if d_prev > 120. && d_next > 120. && d_span < 90. {
                f[i] = 0.5 * (f_raw[i - 1] + f_raw[i + 1]);
            }
        }
    }

    // Smoothed dB envelope for onset, repeated-strike, and pitch-transition segmentation.
    let db_env: Vec<f64> = levels.iter().map(|v| 20. * v.max(1e-5).log10()).collect();
    let mut smooth_db = vec![0.0_f64; frame_count];
    for (i, slot) in smooth_db.iter_mut().enumerate() {
        let lo = i.saturating_sub(2);
        let hi = (i + 2).min(frame_count - 1);
        *slot = db_env[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64;
    }

    let mut notes: Vec<Note> = Vec::new();
    let mut i = 0;
    while i < frame_count {
        if f[i] == 0. {
            i += 1;
            continue;
        }
        let start = i;
        while i < frame_count && f[i] > 0. {
            i += 1;
        }
        if i - start < 7 {
            continue;
        }

        // Segment into distinct notes on pitch steps (>= ~1 semitone plateau change) while
        // keeping same-pitch repeated strikes inside the same persistent-string note
        // as explicit `re_picks` events! Leave a 2-frame (10 ms) mechanical fret-release
        // guard [k-1..k+1] between plateaus while rejecting continuous slides/glissandi.
        let mut cuts = vec![start];
        for k in start + 8..i.saturating_sub(8) {
            if k - cuts.last().unwrap() < 12 {
                continue;
            }
            let p_before = dsp::median(&f[k - 7..k - 1]);
            let p_after = dsp::median(&f[k + 1..k + 7]);
            let step_cents = cents_diff(p_after, p_before).abs();
            let before_stab = cents_diff(f[k - 6], f[k - 2]).abs();
            let after_stab = cents_diff(f[k + 2], f[k + 6]).abs();
            let outer_drift = before_stab + after_stab;
            let db_jump = smooth_db[(k + 4).min(i - 1)] - smooth_db[k.saturating_sub(4)];
            // Distinguish a fretted note change (including 1-semitone ~100c hammer-ons/pull-offs)
            // from a continuous slide: outer plateaus stay flat relative to the center step.
            let plateau_jump = step_cents > 82.0
                && before_stab < 45.0
                && after_stab < 45.0
                && outer_drift < step_cents * 0.55;
            let attacked_step = step_cents > 80.0 && db_jump > 3.0;
            if plateau_jump || attacked_step {
                let best_k = ((k - 1)..=(k + 1))
                    .max_by(|&u, &v| {
                        let du = cents_diff(f[u + 1], f[u - 1]).abs();
                        let dv = cents_diff(f[v + 1], f[v - 1]).abs();
                        du.total_cmp(&dv)
                    })
                    .unwrap_or(k);
                if best_k - cuts.last().unwrap() >= 10 {
                    cuts.push(best_k);
                }
            }
        }
        cuts.push(i);

        for bounds in cuts.windows(2) {
            let (a, b) = (bounds[0], bounds[1]);
            if b - a < 6 {
                continue;
            }
            // Detect repeated strikes (same pitch, sharp energy re-attack without rest).
            let mut repicks: Vec<Strike> = Vec::new();
            let mut last_strike = a;
            for k in a + 10..b.saturating_sub(6) {
                if k - last_strike < 16 {
                    continue;
                }
                let db_before = smooth_db[k.saturating_sub(6)..k.saturating_sub(1)]
                    .iter()
                    .copied()
                    .fold(f64::INFINITY, f64::min);
                let db_after = smooth_db[k..(k + 5).min(b)]
                    .iter()
                    .copied()
                    .fold(f64::NEG_INFINITY, f64::max);
                let rise_db = db_after - db_before;
                let pitch_jump = cents_diff(f[k + 2], f[k - 2]).abs();
                let is_local_rise = (smooth_db[(k + 2).min(b - 1)]
                    - smooth_db[k.saturating_sub(2)])
                    >= (smooth_db[(k + 1).min(b - 1)] - smooth_db[k.saturating_sub(3)]);
                if rise_db >= 5.5
                    && pitch_jump < 65.0
                    && is_local_rise
                    && levels[k + 1] > silence_floor * 2.5
                {
                    let strength = ((rise_db - 2.5) / 11.0).clamp(0.25, 1.15);
                    repicks.push(Strike {
                        offset_s: (k - a) as f64 * HOP_S,
                        strength,
                    });
                    last_strike = k;
                }
            }

            let mut l_sorted = raw_levels[a..b].to_vec();
            l_sorted.sort_by(f64::total_cmp);
            let accent = l_sorted[((l_sorted.len() - 1) * 73) / 100];
            let mut note = Note {
                string_id: None,
                re_picks: (!repicks.is_empty()).then_some(repicks),
                start: a as f64 * HOP_S,
                end: b as f64 * HOP_S,
                hz: f[a..b].to_vec(),
                level_steps: vec![accent; b - a],
                _accent: Some(accent),
                shape: Shape::default(),
            };
            note.level_steps = if is_plucked_acoustic {
                calibrate_source_struck_level_steps(
                    &note,
                    &raw_levels[a..b],
                    rate,
                    HOP_S,
                    crate::studio_catalog::SourceRegenKind::PluckedAcoustic,
                )
            } else {
                calibrate_level_steps(&note, &raw_levels[a..b], rate, HOP_S)
            };
            notes.push(note);
        }
    }

    // Spectrogram-evidenced overlapping ringing: when note[n+1] starts at a different
    // pitch shortly after note[n], probe non-colliding harmonics of note[n]'s ending pitch
    // during note[n+1] and extend note[n] ONLY where residual harmonic ridges are observed.
    let note_len = notes.len();
    for idx in 0..note_len.saturating_sub(1) {
        let prev_end_f = (notes[idx].end / HOP_S).round() as usize;
        let next_start_f = (notes[idx + 1].start / HOP_S).round() as usize;
        if next_start_f > prev_end_f + 12 {
            continue;
        }
        let p_len = notes[idx].hz.len();
        let n_len = notes[idx + 1].hz.len();
        if p_len < 4 || n_len < 4 {
            continue;
        }
        let prev_hz = dsp::median(&notes[idx].hz[p_len.saturating_sub(8)..p_len - 2]);
        let next_hz = dsp::median(&notes[idx + 1].hz[2..n_len.min(8)]);
        if cents_diff(prev_hz, next_hz).abs() < 110.0 {
            continue;
        }
        // Pick harmonics of prev_hz (h=1..=5) that are well separated (> 32 Hz) from
        // every harmonic of next_hz.
        let probe_harmonics: Vec<usize> = (1..=5)
            .filter(|&h| {
                let fh = h as f64 * prev_hz;
                fh < max_eval_hz && (1..=10).all(|k| (fh - k as f64 * next_hz).abs() > 32.0)
            })
            .collect();
        if probe_harmonics.is_empty() {
            continue;
        }
        // Reference amplitude of those non-colliding harmonics safely inside note[idx].
        let ref_frame = prev_end_f.saturating_sub(6).min(frame_count - 1);
        let pad_bins = NFFT / WIN;
        let harm_amp = |frame_i: usize, h: usize| -> (f64, f64) {
            let sp = &frame_specs[frame_i];
            let bin = ((h as f64 * prev_hz / df).round() as usize).clamp(2, max_bin - 1);
            let peak = sp[bin - 1..=bin + 1].iter().copied().fold(0., f64::max);
            let guard = (2 * pad_bins).max(4);
            let span = (4 * pad_bins).max(16);
            let side_med = |lo: usize, hi: usize| -> Option<f64> {
                if lo >= hi {
                    return None;
                }
                let mut v = sp[lo..hi].to_vec();
                v.sort_by(f64::total_cmp);
                Some(v[v.len() / 2])
            };
            let left = side_med(bin.saturating_sub(span).max(1), bin.saturating_sub(guard));
            let right = side_med(
                (bin + guard + 1).min(max_bin),
                (bin + span + 1).min(max_bin + 1),
            );
            let fl = match (left, right) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => 1e-12,
            }
            .max(1e-12);
            (peak, peak / fl)
        };
        let ref_amp: f64 = probe_harmonics
            .iter()
            .map(|&h| harm_amp(ref_frame, h).0)
            .sum();
        if ref_amp < 1e-4 {
            continue;
        }
        let req_harmonics = if probe_harmonics.len() >= 2 { 2 } else { 1 };
        let max_ext = 100.min(frame_count.saturating_sub(prev_end_f));
        let mut ext_ratios = Vec::new();
        let mut miss_run = 0usize;
        for step in 0..max_ext {
            let fi = prev_end_f + step;
            let mut amp_sum = 0.0;
            let mut supported_h = 0usize;
            for &h in &probe_harmonics {
                let (a, prom) = harm_amp(fi, h);
                let min_prom = if req_harmonics == 1 { 7.5 } else { 4.8 };
                if prom >= min_prom && a >= ref_amp * 0.07 {
                    amp_sum += a;
                    supported_h += 1;
                }
            }
            if supported_h >= req_harmonics && amp_sum > ref_amp * 0.14 {
                ext_ratios.push((amp_sum / ref_amp).clamp(0.0, 0.85));
                miss_run = 0;
            } else {
                miss_run += 1;
                if miss_run >= 2 {
                    break;
                }
                ext_ratios.push(ext_ratios.last().copied().unwrap_or(0.) * 0.55);
            }
        }
        // Trim trailing misses.
        while ext_ratios.last().is_some_and(|&r| r < 0.12) {
            ext_ratios.pop();
        }
        if ext_ratios.len() >= 6 {
            let tail_lo = notes[idx].level_steps.len().saturating_sub(4);
            let last_lvl = dsp::median(&notes[idx].level_steps[tail_lo..]);
            let ext_len = ext_ratios.len();
            notes[idx].end += ext_len as f64 * HOP_S;
            for (step, ratio) in ext_ratios.into_iter().enumerate() {
                let taper = ((ext_len - step) as f64 / 4.0).clamp(0.0, 1.0);
                notes[idx].hz.push(prev_hz);
                notes[idx]
                    .level_steps
                    .push((0.55 * last_lvl * ratio * taper).clamp(0.0, 2.5));
            }
        }
    }

    // Extract supported simultaneous second plucked string (`string_id = Some(1)`) on clean
    // `PluckedAcoustic` dyads/chords when an unshared non-harmonic fundamental carries >= 2
    // prominent unshared harmonics, strictly rejecting all overtones/subharmonics (`k = 1..=16`).
    if is_plucked_acoustic {
        let pad_bins = (NFFT / WIN).max(2);
        let local_harm_amp_prom = |frame_i: usize, target_hz: f64| -> (f64, f64) {
            let sp = &frame_specs[frame_i];
            let bin = ((target_hz / df).round() as usize).clamp(2, max_bin - 1);
            let peak = sp[bin - 1..=bin + 1].iter().copied().fold(0.0, f64::max);
            let guard = (2 * pad_bins).max(4);
            let span = (4 * pad_bins).max(16);
            let side_med = |lo: usize, hi: usize| -> Option<f64> {
                if lo >= hi {
                    return None;
                }
                let mut v = sp[lo..hi].to_vec();
                v.sort_by(f64::total_cmp);
                Some(v[v.len() / 2])
            };
            let left = side_med(bin.saturating_sub(span).max(1), bin.saturating_sub(guard));
            let right = side_med(
                (bin + guard + 1).min(max_bin),
                (bin + span + 1).min(max_bin + 1),
            );
            let fl = match (left, right) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => 1e-12,
            }
            .max(1e-12);
            (peak, peak / fl)
        };
        let mut fv = vec![0.0_f64; frame_count];
        let mut fv_ratio = vec![0.0_f64; frame_count];
        let mut prev_fv: Option<f64> = None;
        for fi in 0..frame_count {
            let f_prim = f[fi];
            if f_prim <= 0.0 || levels[fi] < silence_floor * 2.0 {
                prev_fv = None;
                continue;
            }
            let mut prim_pw = 0.0_f64;
            for k in 1..=6usize {
                let fk = k as f64 * f_prim;
                if fk >= max_eval_hz {
                    break;
                }
                let (a, _) = local_harm_amp_prom(fi, fk);
                prim_pw += a * a;
            }
            if prim_pw <= 1e-12 {
                prev_fv = None;
                continue;
            }
            let mut cand_hzs: Vec<f64> = frame_hyps[fi]
                .iter()
                .filter(|h| {
                    h.score >= 0.30
                        || (h.score >= 0.20
                            && h.harmonic_count >= 3
                            && h.explained_fraction >= 0.18
                            && h.odd_harmonic_ratio >= 0.55)
                })
                .map(|h| h.hz)
                .collect();
            if let Some(pfv) = prev_fv {
                if cand_hzs.iter().all(|&c| cents_diff(c, pfv).abs() > 35.0) {
                    cand_hzs.push(pfv);
                }
            }
            let mut best_sec: Option<(f64, f64, f64)> = None;
            for cand in cand_hzs {
                if !(MIN_F0..=MAX_F0).contains(&cand) {
                    continue;
                }
                let harmonically_related = (1..=16usize).any(|k| {
                    let kf = k as f64;
                    let over_hi = 105.0 + 3.5 * kf;
                    let over_cents = cents_diff(cand, f_prim * kf);
                    let sub_cents = cents_diff(cand * kf, f_prim);
                    (-95.0..=over_hi).contains(&over_cents)
                        || (-over_hi..=95.0).contains(&sub_cents)
                });
                if harmonically_related {
                    continue;
                }
                let (h1_amp, h1_prom) = local_harm_amp_prom(fi, cand);
                let h1_unshared = (1..=16usize).all(|k| {
                    let fk = k as f64 * f_prim;
                    (cand - fk).abs() > (35.0_f64).max(fk * 0.032)
                });
                if !h1_unshared || h1_prom < 3.2 {
                    continue;
                }
                let mut unshared_count = 0usize;
                let mut unshared_pw = 0.0_f64;
                for m in 1..=6usize {
                    let fm = m as f64 * cand;
                    if fm >= max_eval_hz {
                        break;
                    }
                    let fm_unshared = (1..=16usize).all(|k| {
                        let fk = k as f64 * f_prim;
                        (fm - fk).abs() > (35.0_f64).max(fk * 0.032)
                    });
                    if fm_unshared {
                        let (a, prom) = local_harm_amp_prom(fi, fm);
                        if prom >= 3.8 && (m == 1 || a >= h1_amp * 0.20) {
                            unshared_count += 1;
                            unshared_pw += a * a;
                        }
                    }
                }
                let pw_ratio = unshared_pw / prim_pw;
                if (unshared_count >= 2 && pw_ratio >= 0.08)
                    || (unshared_count >= 1 && h1_prom >= 8.0 && pw_ratio >= 0.12)
                {
                    let cont_bonus = prev_fv
                        .map(|pfv| {
                            if cents_diff(cand, pfv).abs() <= 45.0 {
                                1.25
                            } else {
                                1.0
                            }
                        })
                        .unwrap_or(1.0);
                    let rank = pw_ratio * cont_bonus;
                    if best_sec.is_none_or(|(_, _, br)| rank > br) {
                        best_sec = Some((cand, pw_ratio.sqrt().clamp(0.15, 0.85), rank));
                    }
                }
            }
            if let Some((sec_hz, amp_ratio, _)) = best_sec {
                fv[fi] = sec_hz;
                fv_ratio[fi] = amp_ratio;
                prev_fv = Some(sec_hz);
            } else {
                prev_fv = None;
            }
        }
        let mut j2 = 0usize;
        while j2 < frame_count {
            if fv[j2] > 0.0 {
                j2 += 1;
                continue;
            }
            let a = j2;
            while j2 < frame_count && fv[j2] == 0.0 {
                j2 += 1;
            }
            let gap = j2 - a;
            if a > 0
                && j2 < frame_count
                && gap <= 6
                && (a..j2).all(|k| f[k] > 0.0)
                && cents_diff(fv[a - 1], fv[j2]).abs() < 55.0
            {
                for offset in 0..gap {
                    let frac = (offset + 1) as f64 / (gap + 1) as f64;
                    fv[a + offset] = fv[a - 1] + (fv[j2] - fv[a - 1]) * frac;
                    fv_ratio[a + offset] =
                        fv_ratio[a - 1] + (fv_ratio[j2] - fv_ratio[a - 1]) * frac;
                }
            }
        }
        let mut added_secondary = false;
        let mut s_idx = 0usize;
        while s_idx < frame_count {
            if fv[s_idx] <= 0.0 {
                s_idx += 1;
                continue;
            }
            let sa = s_idx;
            while s_idx < frame_count && fv[s_idx] > 0.0 {
                s_idx += 1;
            }
            let sb = s_idx;
            if sb - sa < 16 {
                continue;
            }
            let sec_raw: Vec<f64> = (sa..sb)
                .map(|k| raw_levels[k] * fv_ratio[k] / (1.0 + fv_ratio[k] * fv_ratio[k]).sqrt())
                .collect();
            let mut l_sorted = sec_raw.clone();
            l_sorted.sort_by(f64::total_cmp);
            let accent = l_sorted[((l_sorted.len() - 1) * 73) / 100];
            let mut sec_note = Note {
                string_id: Some(1),
                re_picks: None,
                start: sa as f64 * HOP_S,
                end: sb as f64 * HOP_S,
                hz: fv[sa..sb].to_vec(),
                level_steps: vec![accent; sb - sa],
                _accent: Some(accent),
                shape: Shape::default(),
            };
            sec_note.level_steps = calibrate_source_struck_level_steps(
                &sec_note,
                &sec_raw,
                rate,
                HOP_S,
                crate::studio_catalog::SourceRegenKind::PluckedAcoustic,
            );
            notes.push(sec_note);
            added_secondary = true;
        }
        if added_secondary {
            for n in &mut notes {
                if n.string_id.is_none() {
                    n.string_id = Some(0);
                }
            }
            notes.sort_by(|a, b| {
                a.start
                    .total_cmp(&b.start)
                    .then_with(|| a.string_id.cmp(&b.string_id))
            });
        }
    }

    // Ensure dry output stays safely within unmastered editing headroom (< 0.85 peak).
    let mut perf = Performance {
        rate,
        samples: input.len(),
        hop_s: HOP_S,
        notes,
        frame_evidence,
        voice_track: None,
    };
    let check = match source_for_headroom {
        Some(src) if is_plucked_acoustic => perf.synthesize_dry_for_source(src)?,
        _ => perf.synthesize_dry()?,
    };
    let peak = check.iter().map(|v| v.abs()).fold(0_f32, f32::max);
    if peak > 0.84 {
        let scale = 0.84 / f64::from(peak);
        for note in &mut perf.notes {
            for lvl in &mut note.level_steps {
                *lvl *= scale;
            }
        }
    }
    Ok(perf)
}

#[derive(Clone, Copy, Debug)]
struct PitchedAnalyzerConfig {
    min_f0: f64,
    max_f0: f64,
    hp_hz: f64,
    max_eval_hz_cap: f64,
}

/// Source-neutral parameterized spectral-comb + NSDF cue extractor for non-guitar pitched
/// single-source capability classes (`NeutralSingleSourcePitched`, `PluckedExtendedPitched`,
/// `BowedHighPitched`, `WoodwindFlutePitched`, `WoodwindReedPitched`, `BrassPitched`,
/// `KeyboardStruckPitched`, `KeyboardSustainedPitched`, `PitchedPercussionModal`).
/// Preserves zero original PCM/phase leakage while honoring each family's fundamental compass.
fn analyze_pitched_with_config(
    input: &[f32],
    rate: u32,
    cfg: PitchedAnalyzerConfig,
    source_for_headroom: Option<&crate::studio_catalog::SourceEntry>,
    cancel: Option<&crate::app_jobs::CancellationToken>,
) -> Result<Performance> {
    if !valid_rate(rate)
        || input.is_empty()
        || input.len() > rate as usize * 90
        || input.iter().any(|v| !v.is_finite() || v.abs() > 4.)
    {
        return Err("Invalid pitched source input".into());
    }
    const HOP_S: f64 = 0.005;
    let fs: f64 = if cfg.max_f0 > 2200.0 && rate >= 16_000 {
        16_000.0
    } else {
        12_000.0
    };
    let hop_ds: usize = ((fs * HOP_S).round() as usize).max(1);
    let win: usize = ((3.1 * fs / cfg.min_f0.max(25.0)).ceil() as usize)
        .next_multiple_of(2)
        .clamp(480, 1024);
    let nfft: usize = (win * 8).next_power_of_two().max(4096);
    let min_lag: usize = ((fs / cfg.max_f0).floor() as usize).max(3);
    let max_lag: usize = ((fs / cfg.min_f0).ceil() as usize).min(win.saturating_sub(8));

    let ratio = f64::from(rate) / fs;
    let cutoff = 0.42 / ratio.max(1.0);
    let ds_len = (input.len() as f64 / ratio).ceil() as usize;
    let mut s = Vec::with_capacity(ds_len + 1);
    let mut smooth_dc = 0.0_f64;
    let hp = 1.0 - (-TAU * cfg.hp_hz / fs).exp();
    for i in 0..ds_len {
        let t = i as f64 * ratio;
        let c = t.floor() as isize;
        let mut v = 0.0;
        let mut wsum = 0.0;
        for j in -24..=24 {
            let d = (c + j) as f64 - t;
            let w = 0.5 + 0.5 * (PI * d / 25.0).cos();
            let h = if d.abs() < 1e-12 {
                2.0 * cutoff
            } else {
                (TAU * cutoff * d).sin() / (PI * d)
            };
            if let Some(&a) = input.get((c + j) as usize) {
                v += f64::from(a) * h * w;
                wsum += h * w;
            }
        }
        let v = if wsum.abs() > 1e-6 { v / wsum } else { 0.0 };
        smooth_dc += hp * (v - smooth_dc);
        s.push(v - smooth_dc);
    }

    let frame_count = s.len().div_ceil(hop_ds);
    let max_eval_hz = cfg
        .max_eval_hz_cap
        .min(fs * 0.46)
        .min(f64::from(rate) * 0.45);
    let df = fs / nfft as f64;
    let max_bin = ((max_eval_hz / df).floor() as usize).min(nfft / 2 - 1);
    let min_peak_hz = (cfg.min_f0 * 0.85).max(20.0);
    let hann_win = dsp::hann(win);
    let spec_scale = 2.0 / hann_win.iter().sum::<f64>();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(nfft);
    let mut fft_buf = vec![Complex::new(0.0, 0.0); nfft];
    let mut fft_scratch = vec![Complex::new(0.0, 0.0); fft.get_inplace_scratch_len()];
    let mut raw_peaks: Vec<(f64, f64, f64, usize)> = Vec::new();
    let mut covered = vec![false; max_bin + 2];
    let mut floor_scratch: Vec<f64> = Vec::with_capacity(128);
    let mut frame_buf = vec![0.0_f64; win];
    let mut prefix = vec![0.0_f64; win + 1];
    let mut nsdf = vec![0.0_f64; max_lag + 2];
    let yin_w = (win / 2).max(64);
    let max_yin_lag = max_lag.min(win.saturating_sub(yin_w + 2));
    let mut yin_cmndf = vec![1.0_f64; max_yin_lag + 2];

    let mut levels = Vec::with_capacity(frame_count);
    let mut edge_levels_10ms = Vec::with_capacity(frame_count);
    let mut raw_levels = Vec::with_capacity(frame_count);
    let mut frame_specs: Vec<Vec<f64>> = Vec::with_capacity(frame_count);
    let mut frame_hyps: Vec<Vec<PitchHypothesis>> = Vec::with_capacity(frame_count);
    let mut frame_tonal: Vec<f64> = Vec::with_capacity(frame_count);
    let mut frame_peak_hz: Vec<f64> = Vec::with_capacity(frame_count);
    // Use a 24 ms centered RMS window when `cfg.min_f0 < 75.0 Hz` so sub-75 Hz fundamentals
    // (e.g. 46.25 Hz F#1 tuba, T0 = 21.6 ms; 65.4 Hz C2 bassoon/piano, T0 = 15.3 ms) span >= 1.1
    // full wavecycles per hop without zero-crossing intra-cycle RMS dropouts or f0 AM sidebands.
    let rms_half_s = if cfg.min_f0 < 75.0 { 0.012 } else { 0.005 };
    let rms_half_ds = ((rms_half_s * fs).round() as isize).max(1);
    let rms_span_ds = (2 * rms_half_ds) as f64;
    let edge_half_ds = ((0.005 * fs).round() as isize).max(1);
    let edge_span_ds = (2 * edge_half_ds) as f64;
    let raw_half = ((rms_half_s * f64::from(rate)).round() as usize).max(1);

    for i in 0..frame_count {
        if i.is_multiple_of(32)
            && cancel.is_some_and(crate::app_jobs::CancellationToken::is_cancelled)
        {
            return Err("Pitched cue analysis cancelled".into());
        }
        let c = i * hop_ds;
        let get = |j: isize| s.get((c as isize + j) as usize).copied().unwrap_or(0.0);
        let rms_10ms = ((-rms_half_ds..rms_half_ds)
            .map(|j| get(j).powi(2))
            .sum::<f64>()
            / rms_span_ds)
            .sqrt();
        levels.push(rms_10ms);
        let edge_rms = if rms_half_ds == edge_half_ds {
            rms_10ms
        } else {
            ((-edge_half_ds..edge_half_ds)
                .map(|j| get(j).powi(2))
                .sum::<f64>()
                / edge_span_ds)
                .sqrt()
        };
        edge_levels_10ms.push(edge_rms);

        let raw_c = ((i as f64 * HOP_S * f64::from(rate)).round() as usize).min(input.len());
        let r_lo = raw_c.saturating_sub(raw_half);
        let r_hi = (raw_c + raw_half).min(input.len());
        let r_rms = if r_hi > r_lo {
            (input[r_lo..r_hi]
                .iter()
                .map(|&v| f64::from(v) * f64::from(v))
                .sum::<f64>()
                / (r_hi - r_lo) as f64)
                .sqrt()
        } else {
            0.0
        };
        raw_levels.push(r_rms);

        let half_win = (win / 2) as isize;
        for (j, x) in frame_buf.iter_mut().enumerate() {
            *x = get(j as isize - half_win);
        }
        let mean = frame_buf.iter().sum::<f64>() / win as f64;
        for j in 0..win {
            frame_buf[j] -= mean;
            fft_buf[j] = Complex::new(frame_buf[j] * hann_win[j], 0.0);
        }
        fft_buf[win..].fill(Complex::new(0.0, 0.0));
        fft.process_with_scratch(&mut fft_buf, &mut fft_scratch);
        let spec: Vec<f64> = fft_buf[..=max_bin + 1]
            .iter()
            .map(|v| v.norm() * spec_scale)
            .collect();
        let total_power: f64 = spec[1..=max_bin].iter().map(|v| v * v).sum();
        let max_spec = spec[1..=max_bin].iter().copied().fold(0.0, f64::max);

        let mut prom_peaks: Vec<(f64, f64, f64)> = Vec::new();
        let mut tonal_power = 0.0_f64;
        let mut strongest_peak_hz = 0.0_f64;
        let mut strongest_peak_amp = 0.0_f64;
        let pad_bins = (nfft / win).max(2);
        if max_spec > 1e-8 && total_power > 1e-16 {
            raw_peaks.clear();
            let min_peak = max_spec * 0.014;
            for k in 2..max_bin {
                let v = spec[k];
                if v > spec[k - 1] && v >= spec[k + 1] && v >= min_peak {
                    let floor =
                        local_floor_at_scratch(&spec, k, max_bin, pad_bins, &mut floor_scratch);
                    let prom = v / floor;
                    if prom >= 2.2 {
                        let hz = dsp::refined_bin(&spec, k) * df;
                        if (min_peak_hz..=max_eval_hz).contains(&hz) {
                            raw_peaks.push((hz, v, prom, k));
                        }
                    }
                }
            }
            raw_peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
            raw_peaks.truncate(24);
            let lobe_half = (pad_bins + 3).min(12);
            covered.fill(false);
            for &(hz, amp, prom, k) in &raw_peaks {
                if amp > strongest_peak_amp {
                    strongest_peak_amp = amp;
                    strongest_peak_hz = hz;
                }
                prom_peaks.push((hz, amp, prom));
                for b in k.saturating_sub(lobe_half)..=(k + lobe_half).min(max_bin) {
                    if !covered[b] {
                        covered[b] = true;
                        tonal_power += spec[b] * spec[b];
                    }
                }
            }
        }
        let tonal_fraction = (tonal_power / total_power.max(1e-18)).clamp(0.0, 1.0);
        frame_tonal.push(tonal_fraction);
        frame_peak_hz.push(strongest_peak_hz);

        prefix[0] = 0.0;
        for (j, &x) in frame_buf.iter().enumerate() {
            prefix[j + 1] = prefix[j] + x * x;
        }
        nsdf.fill(0.0);
        yin_cmndf.fill(1.0);
        if prefix[win] > 1e-11 {
            for lag in min_lag..=max_lag {
                let cross = frame_buf[..win - lag]
                    .iter()
                    .zip(&frame_buf[lag..])
                    .map(|(a, b)| a * b)
                    .sum::<f64>();
                nsdf[lag] =
                    2.0 * cross / (prefix[win - lag] + prefix[win] - prefix[lag]).max(1e-12);
            }
            let e0_yin = prefix[yin_w];
            if e0_yin > 1e-12 && max_yin_lag >= min_lag {
                let mut running_diff = 0.0_f64;
                for lag in 1..=max_yin_lag {
                    let cross_y = frame_buf[..yin_w]
                        .iter()
                        .zip(&frame_buf[lag..lag + yin_w])
                        .map(|(a, b)| a * b)
                        .sum::<f64>();
                    let et_yin = prefix[lag + yin_w] - prefix[lag];
                    let diff_lag = (e0_yin + et_yin - 2.0 * cross_y).max(0.0);
                    running_diff += diff_lag;
                    yin_cmndf[lag] = if running_diff > 1e-15 {
                        (diff_lag * lag as f64 / running_diff).clamp(0.0, 2.0)
                    } else {
                        1.0
                    };
                }
            }
        }
        let nsdf_at = |hz: f64| -> f64 {
            let lag = fs / hz;
            let lo = lag.floor() as usize;
            if lo < min_lag || lo + 1 > max_lag {
                return 0.0;
            }
            let frac = lag - lo as f64;
            (nsdf[lo] + frac * (nsdf[lo + 1] - nsdf[lo])).clamp(0.0, 1.0)
        };
        let yin_d_at = |hz: f64| -> Option<f64> {
            let lag = fs / hz;
            let lo = lag.floor() as usize;
            if lo < min_lag || lo + 1 > max_yin_lag {
                return None;
            }
            let frac = lag - lo as f64;
            Some((yin_cmndf[lo] + frac * (yin_cmndf[lo + 1] - yin_cmndf[lo])).clamp(0.0, 1.5))
        };

        let mut raw_cands: Vec<f64> = Vec::new();
        for &(p_hz, _, _) in prom_peaks.iter().take(12) {
            for d in 1..=6 {
                let cand = p_hz / d as f64;
                if (cfg.min_f0..=cfg.max_f0).contains(&cand) {
                    raw_cands.push(cand);
                }
            }
        }
        for p in (min_lag + 1)..max_lag {
            if nsdf[p] > 0.30 && nsdf[p] > nsdf[p - 1] && nsdf[p] >= nsdf[p + 1] {
                let (a, b, c_val) = (nsdf[p - 1], nsdf[p], nsdf[p + 1]);
                let denom = (a - 2.0 * b + c_val).min(-1e-9);
                let lag = p as f64 + (0.5 * (a - c_val) / denom).clamp(-0.5, 0.5);
                let cand = fs / lag;
                if (cfg.min_f0..=cfg.max_f0).contains(&cand) {
                    raw_cands.push(cand);
                }
            }
        }
        for p in (min_lag + 1)..max_yin_lag {
            if yin_cmndf[p] < 0.28
                && yin_cmndf[p] <= yin_cmndf[p - 1]
                && yin_cmndf[p] < yin_cmndf[p + 1]
            {
                let (y0, y1, y2) = (yin_cmndf[p - 1], yin_cmndf[p], yin_cmndf[p + 1]);
                let denom = (y0 - 2.0 * y1 + y2).max(1e-9);
                let lag = p as f64 + (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5);
                let cand = fs / lag;
                if (cfg.min_f0..=cfg.max_f0).contains(&cand) {
                    raw_cands.push(cand);
                }
            }
        }
        raw_cands.sort_by(f64::total_cmp);
        let mut cands: Vec<f64> = Vec::new();
        for c in raw_cands {
            if cands
                .last()
                .is_none_or(|&prev| cents_diff(c, prev).abs() > 25.0)
            {
                cands.push(c);
            }
        }

        let total_peak_power: f64 = prom_peaks.iter().map(|p| p.1 * p.1).sum();
        let total_peak_sal: f64 = prom_peaks.iter().map(|p| p.1.powf(0.60)).sum();
        let mut scored: Vec<PitchHypothesis> = Vec::new();
        if total_peak_power > 1e-16 {
            for &f0 in &cands {
                let mut odd_power = 0.0;
                let mut even_power = 0.0;
                let mut odd_sal = 0.0_f64;
                let mut even_sal = 0.0_f64;
                let mut harm_pw = [0.0_f64; 11];
                let mut harmonic_count = 0usize;
                let mut h1_present = false;
                let mut h5_or_h7_present = false;
                let mut refined_num = 0.0;
                let mut refined_den = 0.0;
                let max_h = ((max_eval_hz / f0).floor() as usize).clamp(1, 10);
                for (h, harm_slot) in harm_pw.iter_mut().enumerate().take(max_h + 1).skip(1) {
                    let target = h as f64 * f0;
                    let tol_lo = (df * 1.9).max(target * 0.019);
                    // Physical stiff-string upward inharmonicity allowance (f_h = h*f0*sqrt(1 + B*h^2)).
                    let stiff_rel = (0.019 + 0.00038 * (h * h) as f64).min(0.034);
                    let tol_hi = (df * 2.0).max(target * stiff_rel);
                    let mut best_match: Option<(f64, f64)> = None;
                    for &(p_hz, amp, _) in &prom_peaks {
                        let diff_hz = p_hz - target;
                        if diff_hz >= -tol_lo
                            && diff_hz <= tol_hi
                            && best_match.is_none_or(|(_, ba)| amp > ba)
                        {
                            best_match = Some((p_hz, amp));
                        }
                    }
                    if let Some((p_hz, amp)) = best_match {
                        let pw = amp * amp;
                        let sal = amp.powf(0.60);
                        *harm_slot = pw;
                        if h == 1 {
                            h1_present = true;
                        }
                        if h == 5 || h == 7 {
                            h5_or_h7_present = true;
                        }
                        if h % 2 == 1 {
                            odd_power += pw;
                            odd_sal += sal;
                        } else {
                            even_power += pw;
                            even_sal += sal;
                        }
                        harmonic_count += 1;
                        // Refine f0 primarily from low harmonics (h <= 4) so stiff-string upper
                        // partial stretch does not pull f0 sharp on low piano/harp notes.
                        let stiff_w = if h <= 4 {
                            sal / h as f64
                        } else {
                            0.18 * sal / (h * h) as f64
                        };
                        refined_num += (p_hz / h as f64) * stiff_w;
                        refined_den += stiff_w;
                    }
                }
                // Reject virtual-subharmonic chord/dyad ghosts (e.g. 4:5:6 triad @ 82.4 Hz,
                // E4/6 @ 54.6 Hz, or 3:4 dyad @ 212.9 Hz) where H1..H3 carry negligible power,
                // UNLESS H1 is physically present on a >=4-harmonic comb and YIN confirms the
                // fundamental period over its octave (preserving formant-dominated reed/brass/voice tones).
                let matched_pw = odd_power + even_power;
                let low2_pw = harm_pw[1] + harm_pw[2];
                let low3_pw = low2_pw + harm_pw[3];
                if harmonic_count == 0 || (harmonic_count < 2 && !h1_present) {
                    continue;
                }
                if low2_pw < matched_pw * 0.025 || low3_pw < matched_pw * 0.06 {
                    let formant_dominated_fundamental = h1_present
                        && harmonic_count >= 4
                        && low3_pw >= matched_pw * 0.004
                        && match (
                            yin_d_at(f0),
                            (f0 * 2.0 <= cfg.max_f0)
                                .then(|| yin_d_at(f0 * 2.0))
                                .flatten(),
                        ) {
                            (Some(d1), Some(d2)) => d1 <= 0.14 && d2 >= 0.35,
                            (Some(d1), None) => d1 <= 0.12,
                            _ => false,
                        };
                    if !formant_dominated_fundamental {
                        continue;
                    }
                }
                // Reject 2:3 / 3:4 polyphonic virtual subharmonics (e.g. f0 = 2u under simultaneous
                // real voices at 3u = 1.5*f0 and 4u = 2.0*f0, where H2=4u and H3=6u=2*f_low align on
                // 2u's comb so low2_pw/low3_pw pass, yet harmonics coprime to 6 carry negligible
                // energy and 1.5*f0 or 4.5*f0 — odd harmonics H1/H3 of 3u, never monophonic harmonics
                // of f0 — are prominent spectral peaks).
                let coprime6_pw = harm_pw[1] + harm_pw[5] + harm_pw[7];
                if !h1_present && harm_pw[2] > 0.0 && harm_pw[3] > 0.0 {
                    let has_dyad_odd_partner = coprime6_pw < matched_pw * 0.035
                        && [1.5_f64, 4.5_f64].into_iter().any(|mult| {
                            let target_p = mult * f0;
                            let tol_p = (df * 2.0).max(target_p * 0.022);
                            target_p < max_eval_hz
                                && prom_peaks.iter().any(|&(p_hz, amp, _)| {
                                    (p_hz - target_p).abs() <= tol_p && amp >= max_spec * 0.035
                                })
                        });
                    if has_dyad_odd_partner {
                        continue;
                    }
                }
                // Major triad (4:5:6, i.e. 2u : 2.5u : 3u) half-root virtual subharmonic `u`:
                // H2=2u (root), H3=3u (fifth), and 2*(2.5u)=5u (+14c equal-tempered major third
                // second harmonic) fall on `u`'s comb while H1=u and H7=7u carry negligible power
                // (< 0.4% of comb power) and the major-third fundamental sits at `2.5 * u`
                // (a half-integer multiple impossible for any monophonic harmonic series).
                if f0 > 95.0
                    && harm_pw[2] > 0.0
                    && harm_pw[3] > 0.0
                    && harm_pw[1] < matched_pw * 0.004
                    && harm_pw[7] < matched_pw * 0.004
                {
                    let target_p = 2.5 * f0;
                    let tol_p = (df * 2.0).max(target_p * 0.025);
                    let has_major_third_peak = target_p < max_eval_hz
                        && prom_peaks.iter().any(|&(p_hz, amp, _)| {
                            (p_hz - target_p).abs() <= tol_p && amp >= max_spec * 0.015
                        });
                    let late_chord_fifth_only = f0 > 110.0
                        && coprime6_pw < matched_pw * 0.030
                        && harm_pw[4] < (harm_pw[2] + harm_pw[3]) * 0.05;
                    if has_major_third_peak || late_chord_fifth_only {
                        continue;
                    }
                }
                let f0_ref = if refined_den > 0.0 {
                    (refined_num / refined_den).clamp(cfg.min_f0, cfg.max_f0)
                } else {
                    f0
                };
                let matched_sal = odd_sal + even_sal;
                let explained_pw = (matched_pw / total_peak_power).clamp(0.0, 1.0);
                let explained_sal = (matched_sal / total_peak_sal.max(1e-18)).clamp(0.0, 1.0);
                let explained = (0.55 * explained_pw + 0.45 * explained_sal).clamp(0.0, 1.0);
                let odd_ratio = (odd_power / matched_pw.max(1e-18)).clamp(0.0, 1.0);
                let comp_odd_ratio = (odd_sal / matched_sal.max(1e-18)).clamp(0.0, 1.0);
                let ac = nsdf_at(f0_ref);
                let yin_d = yin_d_at(f0_ref);
                let yin_conf = yin_d.map(|d| (1.0 - d).clamp(0.0, 1.0));
                let double_yin_d = if f0_ref * 2.0 <= cfg.max_f0 {
                    yin_d_at(f0_ref * 2.0)
                } else {
                    None
                };
                // Time-domain YIN confirmation of odd-period energy in the low register (`<= 115 Hz`),
                // where narrow harmonic bin spacing (`f0 / df < 80` bins) can mask H1 from
                // local-floor prominence (e.g. quiet low tuba F#1=46 Hz). Above 115 Hz, FFT bins
                // cleanly resolve H1 without annulus overlap.
                let yin_proves_odd_period = f0_ref <= 115.0
                    && match (yin_d, double_yin_d) {
                        (Some(d1), Some(d2)) => d1 <= 0.14 && d2 >= 0.38 && explained >= 0.75,
                        _ => false,
                    };

                let mut odd_factor = if yin_proves_odd_period {
                    0.92
                } else if comp_odd_ratio < 0.04 {
                    0.26
                } else if comp_odd_ratio < 0.12 {
                    0.70
                } else {
                    1.0
                };
                let prime_spec_support = h1_present
                    || h5_or_h7_present
                    || [1usize, 5, 7].into_iter().any(|hp| {
                        if hp > max_h {
                            return false;
                        }
                        let target = hp as f64 * f0_ref;
                        let tol_bins = (((df * 1.9).max(target * 0.019)) / df).ceil() as usize;
                        let center = (target / df).round() as usize;
                        let lo = center.saturating_sub(tol_bins).max(2);
                        let hi = (center + tol_bins).min(max_bin.saturating_sub(1));
                        if lo > hi {
                            return false;
                        }
                        let mut best_k = 0usize;
                        let mut best_v = 0.0_f64;
                        for k in lo..=hi {
                            let v = spec[k];
                            if v > spec[k - 1] && v >= spec[k + 1] && v > best_v {
                                best_v = v;
                                best_k = k;
                            }
                        }
                        if best_k == 0 || best_v < max_spec * 0.015 {
                            return false;
                        }
                        let fl = local_floor_at_scratch(
                            &spec,
                            best_k,
                            max_bin,
                            pad_bins,
                            &mut floor_scratch,
                        );
                        best_v >= fl * 3.0
                    });
                // When H1 is genuinely absent (`!h1_present`), distinguish a true missing-fundamental
                // single note (consecutive H2+H3+H5 prime harmonic support or YIN odd-period proof)
                // from polyphonic 2:3 / 3:4 / 4:5:6 chord virtual subharmonics.
                if !h1_present && !yin_proves_odd_period {
                    if harm_pw[3] <= 0.0 || (!prime_spec_support && f0_ref > 80.0) {
                        odd_factor *= 0.22;
                    } else if explained < 0.82 && f0_ref > 80.0 {
                        odd_factor *= 0.28;
                    } else if !prime_spec_support && max_h >= 5 {
                        odd_factor *= 0.45;
                    }
                }

                let mut sub_odd_sal = 0.0_f64;
                let mut sub_odd_count = 0usize;
                let mut sub_coprime3_count = 0usize;
                let mut sub_h1_amp = 0.0_f64;
                if f0_ref * 0.5 >= cfg.min_f0 {
                    for half_h in [0.5, 1.5, 2.5, 3.5, 4.5] {
                        let target = half_h * f0_ref;
                        if target >= max_eval_hz {
                            break;
                        }
                        let tol = (df * 2.0).max(target * 0.022);
                        if let Some(&(_, amp, _)) = prom_peaks
                            .iter()
                            .filter(|&&(p_hz, _, _)| (p_hz - target).abs() <= tol)
                            .max_by(|a, b| a.1.total_cmp(&b.1))
                        {
                            sub_odd_sal += amp.powf(0.60);
                            sub_odd_count += 1;
                            if (half_h - 0.5).abs() < 1e-6
                                || (half_h - 2.5).abs() < 1e-6
                                || (half_h - 3.5).abs() < 1e-6
                            {
                                sub_coprime3_count += 1;
                            }
                            if (half_h - 0.5).abs() < 1e-6 {
                                sub_h1_amp = amp;
                            }
                        }
                    }
                    // On a 3:4 fourth dyad (f_low = 0.75 * f0_ref, f_high = f0_ref), H2 and H6 of
                    // f_low land at 1.5 * f0_ref and 4.5 * f0_ref while 0.5, 2.5, and 3.5 * f0_ref
                    // are absent. Do not mistake a prominent 0.75 * f0_ref partner's even harmonics
                    // for odd harmonics of a non-existent 0.5 * f0_ref sub-octave.
                    if sub_coprime3_count == 0 && sub_h1_amp < max_spec * 0.022 {
                        let partner_hz = 0.75 * f0_ref;
                        let tol_p = (df * 2.0).max(partner_hz * 0.022);
                        let has_fourth_partner = partner_hz >= cfg.min_f0
                            && prom_peaks.iter().any(|&(p_hz, amp, _)| {
                                (p_hz - partner_hz).abs() <= tol_p && amp >= max_spec * 0.06
                            });
                        if has_fourth_partner {
                            sub_odd_sal = 0.0;
                            sub_odd_count = 0;
                        }
                    }
                }
                let sub_odd_sal_share = sub_odd_sal / total_peak_sal.max(1e-18);
                let sub_yin_d = if f0_ref * 0.5 >= cfg.min_f0 {
                    yin_d_at(f0_ref * 0.5)
                } else {
                    None
                };
                let yin_prefers_sub = match (yin_d, sub_yin_d) {
                    (Some(d_cur), Some(d_sub)) => {
                        d_sub < 0.24
                            && (d_sub + 0.035 < d_cur * 0.68
                                || (d_cur >= 0.10 && d_sub < d_cur * 0.50))
                    }
                    _ => false,
                };
                let yin_strongly_rejects_cur_for_sub = match (yin_d, sub_yin_d) {
                    (Some(d_cur), Some(d_sub)) => d_cur >= 0.38 && d_sub <= 0.14,
                    _ => false,
                };
                let sub_ac = if f0_ref * 0.5 >= cfg.min_f0 {
                    nsdf_at(f0_ref * 0.5)
                } else {
                    0.0
                };
                // Suppress false sub-octave penalties when YIN positively proves `f0_ref` itself
                // is a clean fundamental period (`d_cur <= 0.15` with weaker half-frequency support),
                // preventing aperiodic breath/bow/hammer noise near `0.5*f0` from flipping monophonic
                // notes down an octave while keeping full `2*f0`/`4*f0` overtone suppression in polyphony.
                let cur_is_clean_fundamental = match (yin_d, sub_yin_d) {
                    (Some(d_cur), Some(d_sub)) => {
                        d_cur <= 0.14 && d_sub >= d_cur && !yin_prefers_sub && sub_ac <= ac
                    }
                    (Some(d_cur), None) => d_cur <= 0.12 && sub_ac <= ac,
                    _ => false,
                };
                let sub_octave_plausible = !cur_is_clean_fundamental
                    && ((sub_h1_amp >= max_spec * 0.022
                        && (sub_odd_count >= 2 || yin_prefers_sub || sub_odd_sal_share >= 0.14))
                        || yin_strongly_rejects_cur_for_sub
                        || (sub_odd_count >= 2
                            && (yin_prefers_sub || (sub_ac >= 0.62 && sub_ac >= ac * 0.90))));
                let sub_guard = if sub_octave_plausible
                    && (sub_odd_sal_share >= 0.16
                        || (sub_odd_count >= 2 && sub_odd_sal_share >= 0.08)
                        || yin_prefers_sub
                        || yin_strongly_rejects_cur_for_sub)
                {
                    0.42
                } else if sub_octave_plausible && sub_odd_sal_share >= 0.08 {
                    0.70
                } else {
                    1.0
                };

                let density = (harmonic_count.min(5) as f64) / (max_h.clamp(1, 5) as f64);
                let h1_bonus = if h1_present { 0.04 } else { 0.0 };
                let period_quality = match yin_conf {
                    Some(yc) => 0.55 * ac + 0.45 * yc,
                    None => ac,
                };
                let score = (0.54 * explained
                    + 0.22 * period_quality
                    + 0.12 * density
                    + 0.08 * tonal_fraction
                    + h1_bonus)
                    * odd_factor
                    * sub_guard;
                scored.push(PitchHypothesis {
                    hz: f0_ref,
                    score,
                    explained_fraction: explained,
                    harmonic_count,
                    odd_harmonic_ratio: odd_ratio,
                    autocorr: ac,
                    yin_confidence: yin_conf,
                });
            }
        }

        scored.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut hyps: Vec<PitchHypothesis> = Vec::new();
        for h in scored {
            if hyps
                .iter()
                .all(|prev| cents_diff(h.hz, prev.hz).abs() > 35.0)
            {
                hyps.push(h);
                if hyps.len() == 6 {
                    break;
                }
            }
        }
        frame_hyps.push(hyps);
        frame_specs.push(spec);
    }

    let max_level = levels.iter().copied().fold(0.0, f64::max);
    if max_level < 1e-5 {
        let frame_evidence = (0..frame_count)
            .map(|i| FrameEvidence {
                time_s: i as f64 * HOP_S,
                level_rms: levels[i],
                status: EvidenceStatus::Silence,
                selected_hz: None,
                tonal_fraction: frame_tonal[i],
                hypotheses: Vec::new(),
            })
            .collect();
        return Ok(Performance {
            rate,
            samples: input.len(),
            hop_s: HOP_S,
            notes: Vec::new(),
            frame_evidence,
            voice_track: None,
        });
    }
    // Exclude zero-padded first/last window edge hops so high-noise-floor recordings (-54 dBFS)
    // measure true room floor rather than zero-padded boundary decay, while still using the 1st-2nd
    // percentile so pre-trimmed studio notes sustaining across >90% of frames do not self-mask.
    let interior_levels = if levels.len() > 16 {
        &levels[3..levels.len() - 3]
    } else {
        &levels[..]
    };
    let mut sorted_levels = interior_levels.to_vec();
    sorted_levels.sort_by(f64::total_cmp);
    let is_sustained_family = source_for_headroom
        .is_some_and(|src| is_continuously_driven_kind(src.regen_model.family_kind));
    let floor_rel_cap = if is_sustained_family { 0.17 } else { 0.06 };
    let edge_floor_est = sorted_levels[(sorted_levels.len() * 2) / 100];
    let silence_floor = (max_level * 0.015)
        .max((edge_floor_est * 2.35).min(max_level * floor_rel_cap))
        .clamp(0.00035, 0.0025);
    let max_poly_voices: usize = match source_for_headroom.map(source_analysis_capability) {
        Some(
            SourceAnalysisCapability::KeyboardStruckPitched
            | SourceAnalysisCapability::KeyboardSustainedPitched
            | SourceAnalysisCapability::PluckedExtendedPitched,
        ) => 3,
        Some(SourceAnalysisCapability::BowedHighPitched) => 2,
        _ => 1,
    };
    let supports_dyad_voice = max_poly_voices >= 2;
    let supports_triad_hold = max_poly_voices >= 3;
    let poly_hold_frames = (win / hop_ds.max(1)).clamp(5, 11);

    let mut status = vec![EvidenceStatus::Silence; frame_count];
    let mut selected = vec![None::<f64>; frame_count];
    let mut prev_hz: Option<f64> = None;
    let mut poly_miss_run = 0usize;
    let mut supported_streak = 0usize;

    for i in 0..frame_count {
        if levels[i] < silence_floor {
            status[i] = EvidenceStatus::Silence;
            prev_hz = None;
            poly_miss_run = 0;
            supported_streak = 0;
            continue;
        }
        let hyps = &frame_hyps[i];
        let coherent_quiet_period = hyps.first().is_some_and(|h| {
            h.autocorr >= 0.55 && h.yin_confidence.unwrap_or(0.0) >= 0.72 && h.harmonic_count >= 2
        });
        let min_tonal = if coherent_quiet_period { 0.14 } else { 0.24 };
        if hyps.is_empty() || frame_tonal[i] < min_tonal {
            status[i] = EvidenceStatus::OutOfTarget;
            prev_hz = None;
            poly_miss_run = 0;
            supported_streak = 0;
            continue;
        }
        let best = &hyps[0];
        if frame_peak_hz[i] > cfg.max_f0 * 1.1 && best.harmonic_count < 2 {
            status[i] = EvidenceStatus::OutOfTarget;
            prev_hz = None;
            poly_miss_run = 0;
            supported_streak = 0;
            continue;
        }
        if best.score < 0.34 {
            status[i] = EvidenceStatus::OutOfTarget;
            prev_hz = None;
            poly_miss_run = 0;
            supported_streak = 0;
            continue;
        }
        let has_poly_continuation = supports_dyad_voice
            && prev_hz.is_some_and(|p| {
                hyps.iter().any(|h| {
                    h.score >= 0.36
                        && h.harmonic_count >= 2
                        && h.explained_fraction >= 0.16
                        && cents_diff(h.hz, p).abs() < 65.0
                })
            });
        let min_sup_score = if has_poly_continuation { 0.36 } else { 0.44 };
        if best.score < min_sup_score {
            status[i] = EvidenceStatus::Uncertain;
            let hold_lim = if supported_streak < 3 {
                0
            } else if supports_triad_hold {
                poly_hold_frames
            } else if supports_dyad_voice && best.explained_fraction < 0.72 {
                poly_hold_frames.min(6)
            } else {
                0
            };
            if hold_lim == 0 || poly_miss_run >= hold_lim {
                prev_hz = None;
                poly_miss_run = 0;
                supported_streak = 0;
            } else {
                poly_miss_run += 1;
            }
            continue;
        }

        let is_reattack =
            i >= 2 && levels[i] > levels[i - 1] * 1.45 && levels[i] > levels[i - 2] * 1.60;
        let is_pure_dyad = supports_dyad_voice && !supports_triad_hold;
        let lower_non_subharm_chord_tone = if is_pure_dyad {
            hyps.iter()
                .filter(|h| {
                    h.hz < best.hz
                        && cents_diff(best.hz, h.hz) > 180.0
                        && (2..=10usize).all(|k| cents_diff(h.hz * k as f64, best.hz).abs() > 110.0)
                        && h.score >= 0.40
                        && h.score >= best.score * 0.50
                        && h.harmonic_count >= 4
                        && h.explained_fraction >= 0.25
                        && h.odd_harmonic_ratio >= 0.12
                        && (h.autocorr >= 0.35
                            || h.yin_confidence.unwrap_or(0.0) >= 0.62
                            || h.explained_fraction >= 0.32)
                })
                .min_by(|a, b| a.hz.total_cmp(&b.hz))
                .map(|h| h.hz)
        } else {
            None
        };
        let sub_octave_lock = prev_hz.is_some_and(|p| {
            (2..=4usize).any(|k| cents_diff(best.hz * k as f64, p).abs() < 90.0)
                && best.score >= 0.58
                && best.harmonic_count >= 5
                && best.odd_harmonic_ratio >= 0.16
        });
        let dyad_split_hold_lim = if supported_streak < 3 || sub_octave_lock {
            0
        } else if supports_triad_hold {
            poly_hold_frames
        } else if is_pure_dyad
            && (best.explained_fraction < 0.72 || lower_non_subharm_chord_tone.is_some())
        {
            poly_hold_frames.min(6)
        } else {
            0
        };

        let competing = hyps
            .iter()
            .skip(1)
            .find(|h| cents_diff(h.hz, best.hz).abs() > 100.0);
        if let Some(alt) = competing {
            let ratio = alt.score / best.score.max(1e-9);
            if ratio >= 0.86 && best.explained_fraction < 0.72 {
                let min_cont_expl = if supports_dyad_voice { 0.16 } else { 0.44 };
                let cont_match = prev_hz.and_then(|p| {
                    let d0 = cents_diff(best.hz, p).abs();
                    let d1 = cents_diff(alt.hz, p).abs();
                    if d0 < 65.0 && d1 > 110.0 && best.explained_fraction >= min_cont_expl {
                        Some(best.hz)
                    } else if d1 < 65.0
                        && d0 > 110.0
                        && alt.explained_fraction >= min_cont_expl
                        && (ratio >= 0.90 || supports_dyad_voice)
                    {
                        Some(alt.hz)
                    } else if supports_dyad_voice {
                        let min_ratio = if supports_triad_hold { 0.74 } else { 0.50 };
                        hyps.iter()
                            .find(|h| {
                                h.score >= best.score * min_ratio
                                    && (supports_triad_hold || h.score >= 0.38)
                                    && h.harmonic_count >= 2
                                    && h.explained_fraction >= min_cont_expl
                                    && cents_diff(h.hz, p).abs() < 65.0
                            })
                            .map(|h| h.hz)
                    } else {
                        None
                    }
                });
                if let Some(hz) = cont_match {
                    status[i] = EvidenceStatus::Supported;
                    selected[i] = Some(hz);
                    supported_streak = if prev_hz.is_some_and(|p| cents_diff(hz, p).abs() < 80.0) {
                        supported_streak + 1
                    } else {
                        1
                    };
                    prev_hz = Some(hz);
                    poly_miss_run = 0;
                    continue;
                }
                if dyad_split_hold_lim > 0
                    && prev_hz.is_some()
                    && !is_reattack
                    && poly_miss_run < dyad_split_hold_lim
                {
                    poly_miss_run += 1;
                    status[i] = EvidenceStatus::Uncertain;
                    selected[i] = None;
                    continue;
                }
                let anchor = if (best.score >= 0.58
                    && best.harmonic_count >= 4
                    && best.explained_fraction >= 0.46
                    && best.autocorr >= 0.42
                    && ratio < 0.96)
                    || (supports_dyad_voice
                        && best.score >= 0.42
                        && best.harmonic_count >= 2
                        && best.explained_fraction >= 0.20
                        && alt.harmonic_count >= 2)
                {
                    if supports_triad_hold {
                        // Anchor Voice 0 deterministically on the lowest strong chord tone.
                        hyps.iter()
                            .filter(|h| {
                                h.score >= best.score * 0.82
                                    && h.harmonic_count >= 2
                                    && h.explained_fraction >= 0.22
                                    && (h.autocorr >= 0.35
                                        || h.yin_confidence.unwrap_or(0.0) >= 0.62
                                        || h.explained_fraction >= 0.28)
                            })
                            .min_by(|a, b| a.hz.total_cmp(&b.hz))
                            .map(|h| h.hz)
                            .or(Some(best.hz))
                    } else if supports_dyad_voice {
                        lower_non_subharm_chord_tone
                            .or_else(|| {
                                hyps.iter()
                                    .filter(|h| {
                                        h.score >= best.score * 0.78
                                            && h.harmonic_count >= 2
                                            && h.explained_fraction >= 0.16
                                            && (h.autocorr >= 0.35
                                                || h.yin_confidence.unwrap_or(0.0) >= 0.62
                                                || h.explained_fraction >= 0.24)
                                    })
                                    .min_by(|a, b| a.hz.total_cmp(&b.hz))
                                    .map(|h| h.hz)
                            })
                            .or(Some(best.hz))
                    } else {
                        Some(best.hz)
                    }
                } else {
                    None
                };
                if let Some(hz) = anchor {
                    status[i] = EvidenceStatus::Supported;
                    selected[i] = Some(hz);
                    supported_streak = if prev_hz.is_some_and(|p| cents_diff(hz, p).abs() < 80.0) {
                        supported_streak + 1
                    } else {
                        1
                    };
                    prev_hz = Some(hz);
                    poly_miss_run = 0;
                } else {
                    status[i] = EvidenceStatus::Uncertain;
                    selected[i] = None;
                    prev_hz = None;
                    poly_miss_run = 0;
                    supported_streak = 0;
                }
                continue;
            }
        }

        let chosen_hz = if let Some(p) = prev_hz {
            if supports_dyad_voice {
                let cont_ok = |h: &&PitchHypothesis| {
                    let score_ok = if supports_triad_hold {
                        h.score >= best.score * 0.74
                    } else {
                        h.score >= (best.score * 0.74).min(0.40) && h.score >= best.score * 0.50
                    };
                    score_ok
                        && h.harmonic_count >= 2
                        && h.explained_fraction >= 0.16
                        && cents_diff(h.hz, p).abs() < 65.0
                };
                if let Some(h) = hyps.iter().find(cont_ok) {
                    h.hz
                } else if let Some(low_chord_hz) = lower_non_subharm_chord_tone {
                    low_chord_hz
                } else if dyad_split_hold_lim > 0
                    && !is_reattack
                    && poly_miss_run < dyad_split_hold_lim
                {
                    // Hold stream continuity across brief single-window phase-beating nulls when
                    // spectral energy is split across multiple voices instead of swapping Voice 0
                    // onto an upper chord tone.
                    poly_miss_run += 1;
                    status[i] = EvidenceStatus::Uncertain;
                    selected[i] = None;
                    continue;
                } else {
                    best.hz
                }
            } else {
                hyps.iter()
                    .filter(|h| h.score >= best.score * 0.94)
                    .min_by(|a, b| {
                        let ca =
                            (1.0 - a.score) + 0.06 * (cents_diff(a.hz, p).abs() / 1200.0).min(1.0);
                        let cb =
                            (1.0 - b.score) + 0.06 * (cents_diff(b.hz, p).abs() / 1200.0).min(1.0);
                        ca.total_cmp(&cb)
                    })
                    .map(|h| h.hz)
                    .unwrap_or(best.hz)
            }
        } else if let Some(low_chord_hz) = lower_non_subharm_chord_tone {
            low_chord_hz
        } else if supports_triad_hold && best.explained_fraction < 0.72 {
            hyps.iter()
                .filter(|h| {
                    h.score >= best.score * 0.82
                        && h.harmonic_count >= 2
                        && h.explained_fraction >= 0.22
                        && (h.autocorr >= 0.35
                            || h.yin_confidence.unwrap_or(0.0) >= 0.62
                            || h.explained_fraction >= 0.28)
                })
                .min_by(|a, b| a.hz.total_cmp(&b.hz))
                .map(|h| h.hz)
                .unwrap_or(best.hz)
        } else if is_pure_dyad
            && competing.is_some_and(|c| c.score >= best.score * 0.78)
            && best.explained_fraction < 0.72
        {
            hyps.iter()
                .filter(|h| {
                    h.score >= best.score * 0.78
                        && h.harmonic_count >= 2
                        && h.explained_fraction >= 0.16
                        && (h.autocorr >= 0.35
                            || h.yin_confidence.unwrap_or(0.0) >= 0.62
                            || h.explained_fraction >= 0.24)
                })
                .min_by(|a, b| a.hz.total_cmp(&b.hz))
                .map(|h| h.hz)
                .unwrap_or(best.hz)
        } else {
            best.hz
        };

        status[i] = EvidenceStatus::Supported;
        selected[i] = Some(chosen_hz);
        supported_streak = if prev_hz.is_some_and(|p| cents_diff(chosen_hz, p).abs() < 80.0) {
            supported_streak + 1
        } else {
            1
        };
        prev_hz = Some(chosen_hz);
        poly_miss_run = 0;
    }

    // Bridge isolated 1..=2-frame (<= 10 ms) non-silent micro-dropouts between pitch-consistent
    // Supported neighbors before island pruning so a single-hop dip near attack does not sever
    // the leading 15-20 ms of a valid note into a < 6-frame orphan.
    {
        let mut g = 1usize;
        while g + 1 < frame_count {
            if status[g] != EvidenceStatus::Supported && status[g - 1] == EvidenceStatus::Supported
            {
                let gap_end = if g + 2 < frame_count
                    && status[g + 1] != EvidenceStatus::Supported
                    && status[g + 2] == EvidenceStatus::Supported
                {
                    Some(g + 2)
                } else if status[g + 1] == EvidenceStatus::Supported {
                    Some(g + 1)
                } else {
                    None
                };
                if let Some(ge) = gap_end {
                    if let (Some(l_hz), Some(r_hz)) = (selected[g - 1], selected[ge]) {
                        let non_silent = (g..ge).all(|k| {
                            status[k] != EvidenceStatus::Silence && levels[k] >= silence_floor * 1.5
                        });
                        if non_silent && cents_diff(l_hz, r_hz).abs() < 45.0 {
                            let span = ge - g;
                            for off in 0..span {
                                let hz =
                                    l_hz + (r_hz - l_hz) * (off + 1) as f64 / (span + 1) as f64;
                                status[g + off] = EvidenceStatus::Supported;
                                selected[g + off] = Some(hz);
                            }
                        }
                    }
                    g = ge;
                    continue;
                }
            }
            g += 1;
        }
    }

    let mut idx = 0;
    while idx < frame_count {
        if status[idx] != EvidenceStatus::Supported {
            idx += 1;
            continue;
        }
        let a = idx;
        while idx < frame_count && status[idx] == EvidenceStatus::Supported {
            idx += 1;
        }
        let b = idx;
        let len = b - a;
        let mean_harm = (a..b)
            .map(|k| frame_hyps[k].first().map_or(0, |h| h.harmonic_count))
            .sum::<usize>() as f64
            / len as f64;
        let mean_rate_cents_per_s = if len >= 3 {
            (a..b - 1)
                .map(|k| cents_diff(selected[k + 1].unwrap(), selected[k].unwrap()).abs() / HOP_S)
                .sum::<f64>()
                / (len - 1) as f64
        } else {
            0.0
        };
        let seg_max_rms = levels[a..b].iter().copied().fold(0.0, f64::max);
        let unstable_preattack_burst =
            len <= 10 && seg_max_rms < max_level * 0.30 && mean_rate_cents_per_s > 6000.0;
        if len < 6
            || (mean_harm < 1.5 && mean_rate_cents_per_s > 9000.0)
            || unstable_preattack_burst
        {
            for k in a..b {
                status[k] = EvidenceStatus::OutOfTarget;
                selected[k] = None;
            }
        }
    }

    let mut f = vec![0.0_f64; frame_count];
    for i in 0..frame_count {
        if status[i] == EvidenceStatus::Supported {
            f[i] = selected[i].unwrap_or(0.0);
        }
    }
    let mut j = 0;
    while j < frame_count {
        if f[j] > 0.0 {
            j += 1;
            continue;
        }
        let a = j;
        while j < frame_count && f[j] == 0.0 {
            j += 1;
        }
        let gap_len = j - a;
        let neighbor_min_lvl = if a > 0 && j < frame_count {
            levels[a - 1].min(levels[j])
        } else {
            0.0
        };
        let bridgeable = (gap_len <= 3
            && (a..j)
                .all(|k| status[k] == EvidenceStatus::Uncertain && levels[k] >= silence_floor))
            || (supports_dyad_voice
                && a > 0
                && j < frame_count
                && gap_len
                    <= if supports_triad_hold {
                        poly_hold_frames
                    } else {
                        poly_hold_frames.min(6)
                    }
                && cents_diff(f[a - 1], f[j]).abs() < 55.0
                && (a..j).all(|k| {
                    status[k] == EvidenceStatus::Uncertain && levels[k] >= silence_floor * 1.5
                }))
            || (gap_len <= 6
                && (a..j).all(|k| {
                    status[k] != EvidenceStatus::Silence
                        && levels[k] >= silence_floor * 1.8
                        && frame_tonal[k] >= 0.50
                }))
            || (is_sustained_family
                && !supports_dyad_voice
                && a > 0
                && j < frame_count
                && gap_len <= 6
                && cents_diff(f[a - 1], f[j]).abs() < 45.0
                && (a..j).all(|k| {
                    status[k] != EvidenceStatus::Silence
                        && levels[k] >= silence_floor * 1.8
                        && levels[k] >= neighbor_min_lvl * 0.50
                        && frame_tonal[k] >= 0.24
                }));
        if a > 0 && j < frame_count && bridgeable && cents_diff(f[a - 1], f[j]).abs() < 100.0 {
            let (l, r) = (f[a - 1], f[j]);
            for (offset, slot) in f[a..j].iter_mut().enumerate() {
                let interp_hz = l + (r - l) * (offset + 1) as f64 / (gap_len + 1) as f64;
                *slot = interp_hz;
                status[a + offset] = EvidenceStatus::Supported;
                selected[a + offset] = Some(interp_hz);
            }
        }
    }

    // Wide-window boundary recovery (`win > 600` for sub-60 Hz brass/reed/keyboard capabilities):
    // centered 65-85 ms windows depress NSDF across the half-window smear radius at note edges,
    // and for sub-65 Hz notes (`f0 / df <= 44` bins) truncated attack/release skirts overlap
    // `local_floor_at_scratch`'s 16..40-bin median annulus. Recover contiguous frames within
    // `half_win_frames` only when 10 ms local RMS proves physical signal presence AND either a
    // spectral hypothesis matches within <= 40 cents or direct FFT harmonic-comb power share at
    // `h * ref_hz` (`h = 1..=8`) is >= 0.50.
    if win > 600 {
        let max_boundary_frames = (win / (2 * hop_ds)).clamp(1, 8);
        let comb_half_bins = ((nfft / win) / 2 + 3).min(10);
        let comb_share_at = |spec: &[f64], ref_hz: f64| -> f64 {
            if ref_hz <= 0.0 || spec.len() <= max_bin {
                return 0.0;
            }
            let total_pw: f64 = spec[1..=max_bin].iter().map(|v| v * v).sum();
            if total_pw <= 1e-16 {
                return 0.0;
            }
            let mut used = vec![false; max_bin + 1];
            let mut harm_pw = 0.0_f64;
            let mut low_harm_pw = 0.0_f64;
            let max_comb_h = if ref_hz < 95.0 { 10usize } else { 8usize };
            let max_low_h = if ref_hz < 95.0 { 4usize } else { 2usize };
            for h in 1..=max_comb_h {
                let center_hz = h as f64 * ref_hz;
                if center_hz > max_eval_hz {
                    break;
                }
                let center_bin = (center_hz / df).round() as usize;
                let lo = center_bin.saturating_sub(comb_half_bins).max(1);
                let hi = (center_bin + comb_half_bins).min(max_bin);
                for b in lo..=hi {
                    if !used[b] {
                        used[b] = true;
                        let pw = spec[b] * spec[b];
                        harm_pw += pw;
                        if h <= max_low_h {
                            low_harm_pw += pw;
                        }
                    }
                }
            }
            if low_harm_pw < total_pw * 0.08 {
                return 0.0;
            }
            (harm_pw / total_pw).clamp(0.0, 1.0)
        };
        let f_seed = f.clone();
        let mut cur = 0usize;
        while cur < frame_count {
            if f_seed[cur] == 0.0 {
                cur += 1;
                continue;
            }
            let run_start = cur;
            while cur < frame_count && f_seed[cur] > 0.0 {
                cur += 1;
            }
            let run_end = cur;
            if run_end - run_start < 6 {
                continue;
            }
            let run_peak_rms = levels[run_start..run_end]
                .iter()
                .copied()
                .fold(0.0, f64::max);
            let min_edge_rms = (silence_floor * 2.5).max(run_peak_rms * 0.055);
            let onset_ref_hz = dsp::median(&f_seed[run_start..(run_start + 5).min(run_end)]);
            for step in 1..=max_boundary_frames {
                let Some(idx) = run_start.checked_sub(step) else {
                    break;
                };
                if f[idx] > 0.0
                    || levels[idx] < min_edge_rms
                    || edge_levels_10ms[idx] < silence_floor
                {
                    break;
                }
                let recovered = if frame_tonal[idx] >= 0.22 {
                    frame_hyps[idx]
                        .iter()
                        .find(|h| h.score >= 0.28 && cents_diff(h.hz, onset_ref_hz).abs() <= 40.0)
                        .map(|h| (h.hz, frame_tonal[idx]))
                } else {
                    None
                }
                .or_else(|| {
                    let share = comb_share_at(&frame_specs[idx], onset_ref_hz);
                    (share >= 0.50).then_some((onset_ref_hz, share))
                });
                if let Some((hz, tonal)) = recovered {
                    f[idx] = hz;
                    status[idx] = EvidenceStatus::Supported;
                    selected[idx] = Some(hz);
                    frame_tonal[idx] = frame_tonal[idx].max(tonal);
                } else {
                    break;
                }
            }
            let tail_lo = run_end.saturating_sub(5).max(run_start);
            let offset_ref_hz = dsp::median(&f_seed[tail_lo..run_end]);
            for step in 0..max_boundary_frames {
                let idx = run_end + step;
                if idx >= frame_count
                    || f[idx] > 0.0
                    || levels[idx] < min_edge_rms
                    || edge_levels_10ms[idx] < silence_floor
                {
                    break;
                }
                let recovered = if frame_tonal[idx] >= 0.22 {
                    frame_hyps[idx]
                        .iter()
                        .find(|h| h.score >= 0.28 && cents_diff(h.hz, offset_ref_hz).abs() <= 40.0)
                        .map(|h| (h.hz, frame_tonal[idx]))
                } else {
                    None
                }
                .or_else(|| {
                    let share = comb_share_at(&frame_specs[idx], offset_ref_hz);
                    (share >= 0.50).then_some((offset_ref_hz, share))
                });
                if let Some((hz, tonal)) = recovered {
                    f[idx] = hz;
                    status[idx] = EvidenceStatus::Supported;
                    selected[idx] = Some(hz);
                    frame_tonal[idx] = frame_tonal[idx].max(tonal);
                } else {
                    break;
                }
            }
        }
    }

    let f_raw = f.clone();
    for i in 1..frame_count.saturating_sub(1) {
        if f_raw[i - 1] > 0.0 && f_raw[i] > 0.0 && f_raw[i + 1] > 0.0 {
            let d_prev = cents_diff(f_raw[i], f_raw[i - 1]).abs();
            let d_next = cents_diff(f_raw[i], f_raw[i + 1]).abs();
            let d_span = cents_diff(f_raw[i - 1], f_raw[i + 1]).abs();
            if d_prev > 120.0 && d_next > 120.0 && d_span < 90.0 {
                let smoothed = 0.5 * (f_raw[i - 1] + f_raw[i + 1]);
                f[i] = smoothed;
                selected[i] = Some(smoothed);
            }
        }
    }
    // Because an STFT window spans multiple 5 ms hops, a single localized bow-hair subharmonic
    // grain (e.g. high violin E6 at 1320 Hz momentarily triggering 660 Hz for 2 frames = 10 ms)
    // can span 2-3 adjacent hops. Bridge 2..=3-frame (>450-cent) octave/subharmonic blips ONLY
    // when both 2-frame flanking contexts are active and mutually steady within <60 cents.
    for span in 2..=3usize {
        let f_snap = f.clone();
        if frame_count <= span + 3 {
            break;
        }
        let mut i = 2usize;
        while i + span + 1 < frame_count {
            let l0 = f_snap[i - 2];
            let l1 = f_snap[i - 1];
            let r0 = f_snap[i + span];
            let r1 = f_snap[i + span + 1];
            if l0 > 0.0
                && l1 > 0.0
                && r0 > 0.0
                && r1 > 0.0
                && cents_diff(l0, l1).abs() < 55.0
                && cents_diff(r0, r1).abs() < 55.0
                && cents_diff(l1, r0).abs() < 60.0
                && (0..span).all(|off| {
                    f_snap[i + off] > 0.0 && cents_diff(f_snap[i + off], l1).abs() > 450.0
                })
            {
                for off in 0..span {
                    let frac = (off + 1) as f64 / (span + 1) as f64;
                    let interp = l1 + (r0 - l1) * frac;
                    f[i + off] = interp;
                    selected[i + off] = Some(interp);
                }
                i += span;
            } else {
                i += 1;
            }
        }
    }
    // Clean single-frame boundary glitches at run start/end where window truncation caused a >150-cent jump.
    for i in 0..frame_count {
        if f[i] <= 0.0 {
            continue;
        }
        let at_start = i == 0 || f[i - 1] <= 0.0;
        let at_end = i + 1 >= frame_count || f[i + 1] <= 0.0;
        if at_start
            && i + 2 < frame_count
            && f[i + 1] > 0.0
            && f[i + 2] > 0.0
            && cents_diff(f[i + 1], f[i + 2]).abs() < 60.0
            && cents_diff(f[i], f[i + 1]).abs() > 150.0
        {
            f[i] = f[i + 1];
            selected[i] = Some(f[i + 1]);
        } else if at_end
            && i >= 2
            && f[i - 1] > 0.0
            && f[i - 2] > 0.0
            && cents_diff(f[i - 1], f[i - 2]).abs() < 60.0
            && cents_diff(f[i], f[i - 1]).abs() > 150.0
        {
            f[i] = f[i - 1];
            selected[i] = Some(f[i - 1]);
        }
    }

    let frame_evidence: Vec<FrameEvidence> = (0..frame_count)
        .map(|i| FrameEvidence {
            time_s: i as f64 * HOP_S,
            level_rms: levels[i],
            status: status[i],
            selected_hz: selected[i],
            tonal_fraction: frame_tonal[i],
            hypotheses: frame_hyps[i].clone(),
        })
        .collect();

    let db_env: Vec<f64> = levels.iter().map(|v| 20.0 * v.max(1e-5).log10()).collect();
    let mut smooth_db = vec![0.0_f64; frame_count];
    for (i, slot) in smooth_db.iter_mut().enumerate() {
        let lo = i.saturating_sub(2);
        let hi = (i + 2).min(frame_count - 1);
        *slot = db_env[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64;
    }

    let source_sustained_kind = source_for_headroom
        .map(|src| src.regen_model.family_kind)
        .filter(|&k| is_continuously_driven_kind(k));
    let source_struck_kind = source_for_headroom
        .map(|src| src.regen_model.family_kind)
        .filter(|&k| {
            !is_continuously_driven_kind(k)
                && !matches!(
                    k,
                    crate::studio_catalog::SourceRegenKind::Neutral
                        | crate::studio_catalog::SourceRegenKind::PluckedElectric
                        | crate::studio_catalog::SourceRegenKind::AmpCabinet
                )
        });

    let mut notes: Vec<Note> = Vec::new();
    let mut i = 0;
    while i < frame_count {
        if f[i] == 0.0 {
            i += 1;
            continue;
        }
        let start = i;
        while i < frame_count && f[i] > 0.0 {
            i += 1;
        }
        let mut run_hi = i;
        // Trim trailing centered-window smear hops when the final frame's own 10 ms window is
        // below silence (e.g. a 24 ms low-register sustain window looking back into a note tail),
        // or when the final frame sits just above `silence_floor` while `levels[run_hi]` drops sharply.
        while run_hi > start + 8 && edge_levels_10ms[run_hi - 1] < silence_floor * 0.5 {
            run_hi -= 1;
        }
        if run_hi > start + 8
            && run_hi < frame_count
            && levels[run_hi - 1] < silence_floor * 1.45
            && levels[run_hi] < silence_floor
            && levels[run_hi] < levels[run_hi - 1] * 0.72
        {
            run_hi -= 1;
        }
        if run_hi - start < 7 {
            continue;
        }

        let mut cuts = vec![start];
        for k in start + 8..run_hi.saturating_sub(8) {
            if k - cuts.last().unwrap() < 12 {
                continue;
            }
            let p_before = dsp::median(&f[k - 7..k - 1]);
            let p_after = dsp::median(&f[k + 1..k + 7]);
            let step_cents = cents_diff(p_after, p_before).abs();
            let before_stab = cents_diff(f[k - 6], f[k - 2]).abs();
            let after_stab = cents_diff(f[k + 2], f[k + 6]).abs();
            let outer_drift = before_stab + after_stab;
            let db_jump = smooth_db[(k + 4).min(run_hi - 1)] - smooth_db[k.saturating_sub(4)];
            let plateau_jump = step_cents > 82.0
                && before_stab < 45.0
                && after_stab < 45.0
                && outer_drift < step_cents * 0.55;
            let attacked_step = step_cents > 80.0 && db_jump > 3.0;
            if plateau_jump || attacked_step {
                let best_k = ((k - 1)..=(k + 1))
                    .max_by(|&u, &v| {
                        let du = cents_diff(f[u + 1], f[u - 1]).abs();
                        let dv = cents_diff(f[v + 1], f[v - 1]).abs();
                        du.total_cmp(&dv)
                    })
                    .unwrap_or(k);
                if best_k - cuts.last().unwrap() >= 10 {
                    cuts.push(best_k);
                }
            }
        }
        cuts.push(run_hi);

        for bounds in cuts.windows(2) {
            let (a, b) = (bounds[0], bounds[1]);
            if b - a < 6 {
                continue;
            }
            let mut repicks: Vec<Strike> = Vec::new();
            if source_sustained_kind.is_none() {
                let mut last_strike = a;
                for k in a + 10..b.saturating_sub(6) {
                    if k - last_strike < 16 {
                        continue;
                    }
                    let db_before = smooth_db[k.saturating_sub(6)..k.saturating_sub(1)]
                        .iter()
                        .copied()
                        .fold(f64::INFINITY, f64::min);
                    let db_after = smooth_db[k..(k + 5).min(b)]
                        .iter()
                        .copied()
                        .fold(f64::NEG_INFINITY, f64::max);
                    let rise_db = db_after - db_before;
                    let pitch_jump = cents_diff(f[k + 2], f[k - 2]).abs();
                    let is_local_rise = (smooth_db[(k + 2).min(b - 1)]
                        - smooth_db[k.saturating_sub(2)])
                        >= (smooth_db[(k + 1).min(b - 1)] - smooth_db[k.saturating_sub(3)]);
                    if rise_db >= 5.5
                        && pitch_jump < 65.0
                        && is_local_rise
                        && levels[k + 1] > silence_floor * 2.5
                    {
                        let strength = ((rise_db - 2.5) / 11.0).clamp(0.25, 1.15);
                        repicks.push(Strike {
                            offset_s: (k - a) as f64 * HOP_S,
                            strength,
                        });
                        last_strike = k;
                    }
                }
            }

            let mut l_sorted = raw_levels[a..b].to_vec();
            l_sorted.sort_by(f64::total_cmp);
            let accent = l_sorted[((l_sorted.len() - 1) * 73) / 100];
            let mut note = Note {
                string_id: None,
                re_picks: (!repicks.is_empty()).then_some(repicks),
                start: a as f64 * HOP_S,
                end: b as f64 * HOP_S,
                hz: f[a..b].to_vec(),
                level_steps: vec![accent; b - a],
                _accent: Some(accent),
                shape: Shape::default(),
            };
            note.level_steps = if let Some(kind) = source_sustained_kind {
                calibrate_sustained_level_steps(&note, &raw_levels[a..b], rate, kind)
            } else if let Some(kind) = source_struck_kind {
                calibrate_source_struck_level_steps(&note, &raw_levels[a..b], rate, HOP_S, kind)
            } else {
                calibrate_level_steps(&note, &raw_levels[a..b], rate, HOP_S)
            };
            notes.push(note);
        }
    }

    let note_len = notes.len();
    let pad_bins = (nfft / win).max(2);
    let local_harm_amp_prom = |frame_i: usize, target_hz: f64| -> (f64, f64) {
        let sp = &frame_specs[frame_i];
        let bin = ((target_hz / df).round() as usize).clamp(2, max_bin - 1);
        let peak = sp[bin - 1..=bin + 1].iter().copied().fold(0.0, f64::max);
        let guard = (2 * pad_bins).max(4);
        let span = (4 * pad_bins).max(16);
        let side_med = |lo: usize, hi: usize| -> Option<f64> {
            if lo >= hi {
                return None;
            }
            let mut v = sp[lo..hi].to_vec();
            v.sort_by(f64::total_cmp);
            Some(v[v.len() / 2])
        };
        let left = side_med(bin.saturating_sub(span).max(1), bin.saturating_sub(guard));
        let right = side_med(
            (bin + guard + 1).min(max_bin),
            (bin + span + 1).min(max_bin + 1),
        );
        let fl = match (left, right) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => 1e-12,
        }
        .max(1e-12);
        (peak, peak / fl)
    };

    for idx in 0..note_len.saturating_sub(1) {
        let prev_end_f = (notes[idx].end / HOP_S).round() as usize;
        let next_start_f = (notes[idx + 1].start / HOP_S).round() as usize;
        if next_start_f > prev_end_f + 12 {
            continue;
        }
        let p_len = notes[idx].hz.len();
        let n_len = notes[idx + 1].hz.len();
        if p_len < 4 || n_len < 4 {
            continue;
        }
        let prev_hz = dsp::median(&notes[idx].hz[p_len.saturating_sub(8)..p_len - 2]);
        let next_hz = dsp::median(&notes[idx + 1].hz[2..n_len.min(8)]);
        let overall_next_hz = dsp::median(&notes[idx + 1].hz);
        if cents_diff(prev_hz, next_hz).abs() < 110.0
            || cents_diff(prev_hz, overall_next_hz).abs() < 110.0
        {
            continue;
        }
        let probe_harmonics: Vec<usize> = (1..=5)
            .filter(|&h| {
                let fh = h as f64 * prev_hz;
                fh < max_eval_hz && (1..=10).all(|k| (fh - k as f64 * next_hz).abs() > 32.0)
            })
            .collect();
        if probe_harmonics.is_empty() {
            continue;
        }
        let ref_frame = prev_end_f.saturating_sub(6).min(frame_count - 1);
        let ref_amp: f64 = probe_harmonics
            .iter()
            .map(|&h| local_harm_amp_prom(ref_frame, h as f64 * prev_hz).0)
            .sum();
        if ref_amp < 1e-4 {
            continue;
        }
        let req_harmonics = if probe_harmonics.len() >= 2 { 2 } else { 1 };
        let max_ext = 100.min(frame_count.saturating_sub(prev_end_f));
        let mut ext_ratios = Vec::new();
        let mut miss_run = 0usize;
        for step in 0..max_ext {
            let fi = prev_end_f + step;
            // Never extend in unison over a frame where the primary track returned to `prev_hz`.
            if f[fi] > 0.0 && cents_diff(f[fi], prev_hz).abs() < 90.0 {
                break;
            }
            let mut amp_sum = 0.0;
            let mut supported_h = 0usize;
            for &h in &probe_harmonics {
                let (a, prom) = local_harm_amp_prom(fi, h as f64 * prev_hz);
                let min_prom = if req_harmonics == 1 { 7.5 } else { 4.8 };
                if prom >= min_prom && a >= ref_amp * 0.07 {
                    amp_sum += a;
                    supported_h += 1;
                }
            }
            if supported_h >= req_harmonics && amp_sum > ref_amp * 0.14 {
                ext_ratios.push((amp_sum / ref_amp).clamp(0.0, 0.85));
                miss_run = 0;
            } else {
                miss_run += 1;
                if miss_run >= 2 {
                    break;
                }
                ext_ratios.push(ext_ratios.last().copied().unwrap_or(0.0) * 0.55);
            }
        }
        while ext_ratios.last().is_some_and(|&r| r < 0.12) {
            ext_ratios.pop();
        }
        if ext_ratios.len() >= 6 {
            let tail_lo = notes[idx].level_steps.len().saturating_sub(4);
            let last_lvl = dsp::median(&notes[idx].level_steps[tail_lo..]);
            let ext_len = ext_ratios.len();
            notes[idx].end += ext_len as f64 * HOP_S;
            for (step, ratio) in ext_ratios.into_iter().enumerate() {
                let taper = ((ext_len - step) as f64 / 4.0).clamp(0.0, 1.0);
                notes[idx].hz.push(prev_hz);
                notes[idx]
                    .level_steps
                    .push((0.55 * last_lvl * ratio * taper).clamp(0.0, 2.5));
            }
        }
    }

    // Extract supported simultaneous double-stop / chord secondary voices (`string_id = Some(1..)`)
    // on polyphonic-capable single-source capabilities, strictly rejecting harmonic/inharmonic
    // overtones and subharmonics of all already-claimed active fundamentals.
    if supports_dyad_voice {
        let mut claimed_voices: Vec<Vec<f64>> = vec![f.clone()];
        let mut added_secondary = false;
        for voice_idx in 1..max_poly_voices {
            let mut fv = vec![0.0_f64; frame_count];
            let mut fv_ratio = vec![0.0_f64; frame_count];
            let mut prev_fv: Option<f64> = None;
            for fi in 0..frame_count {
                let f_prim = claimed_voices[0][fi];
                if f_prim <= 0.0 || levels[fi] < silence_floor * 2.0 {
                    prev_fv = None;
                    continue;
                }
                let active_claimed: Vec<f64> = claimed_voices
                    .iter()
                    .filter_map(|tr| (tr[fi] > 0.0).then_some(tr[fi]))
                    .collect();
                let mut prim_pw = 0.0_f64;
                for k in 1..=6usize {
                    let fk = k as f64 * f_prim;
                    if fk >= max_eval_hz {
                        break;
                    }
                    let (a, _) = local_harm_amp_prom(fi, fk);
                    prim_pw += a * a;
                }
                if prim_pw <= 1e-12 {
                    prev_fv = None;
                    continue;
                }
                // In a 2:3 perfect-fifth double-stop (e.g. A4=440 + E5=659.26 Hz) where the upper
                // voice wins primary selection, the upper voice's fundamental destructively cancels
                // monophonic autocorrelation at lag T_low = 1.5 * T_high, depressing the lower
                // voice's monophonic `h.score` into 0.22..0.29 despite strong independent spectral
                // comb and odd harmonics. Admit spectrally backed hypotheses (`score >= 0.20` with
                // >= 3 harmonics, >= 18% explained power, and >= 55% odd-harmonic ratio) into the
                // strict unshared-harmonic and overtone/subharmonic rejection pipeline below.
                let mut cand_hzs: Vec<f64> = frame_hyps[fi]
                    .iter()
                    .filter(|h| {
                        h.score >= 0.30
                            || (h.score >= 0.20
                                && h.harmonic_count >= 3
                                && h.explained_fraction >= 0.18
                                && h.odd_harmonic_ratio >= 0.55)
                    })
                    .map(|h| h.hz)
                    .collect();
                if let Some(pfv) = prev_fv {
                    if cand_hzs.iter().all(|&c| cents_diff(c, pfv).abs() > 35.0) {
                        cand_hzs.push(pfv);
                    }
                }
                let mut best_sec: Option<(f64, f64, f64)> = None;
                for cand in cand_hzs {
                    if !(cfg.min_f0..=cfg.max_f0).contains(&cand) {
                        continue;
                    }
                    // Reject unison, harmonics (including stiff-string stretched harmonics up to k=16),
                    // and subharmonics of every already-claimed voice in this frame.
                    let harmonically_related = active_claimed.iter().any(|&fc| {
                        (1..=16usize).any(|k| {
                            let kf = k as f64;
                            let over_hi = 105.0 + 3.5 * kf;
                            let over_cents = cents_diff(cand, fc * kf);
                            let sub_cents = cents_diff(cand * kf, fc);
                            (-95.0..=over_hi).contains(&over_cents)
                                || (-over_hi..=95.0).contains(&sub_cents)
                        })
                    });
                    if harmonically_related {
                        continue;
                    }
                    let (h1_amp, h1_prom) = local_harm_amp_prom(fi, cand);
                    let h1_unshared = active_claimed.iter().all(|&fc| {
                        (1..=16usize).all(|k| {
                            let fk = k as f64 * fc;
                            (cand - fk).abs() > (35.0_f64).max(fk * 0.032)
                        })
                    });
                    if !h1_unshared || h1_prom < 2.8 {
                        continue;
                    }
                    let mut unshared_count = 0usize;
                    let mut unshared_pw = 0.0_f64;
                    for m in 1..=6usize {
                        let fm = m as f64 * cand;
                        if fm >= max_eval_hz {
                            break;
                        }
                        let fm_unshared = active_claimed.iter().all(|&fc| {
                            (1..=16usize).all(|k| {
                                let fk = k as f64 * fc;
                                (fm - fk).abs() > (35.0_f64).max(fk * 0.032)
                            })
                        });
                        if fm_unshared {
                            let (a, prom) = local_harm_amp_prom(fi, fm);
                            if prom >= 3.6 && (m == 1 || a >= h1_amp * 0.22) {
                                unshared_count += 1;
                                unshared_pw += a * a;
                            }
                        }
                    }
                    let pw_ratio = unshared_pw / prim_pw;
                    let strong_independent_tone = (unshared_count >= 2 && pw_ratio >= 0.06)
                        || (unshared_count >= 1 && h1_prom >= 7.5 && pw_ratio >= 0.10);
                    if strong_independent_tone {
                        let cont_bonus = prev_fv
                            .map(|pfv| {
                                if cents_diff(cand, pfv).abs() <= 45.0 {
                                    1.25
                                } else {
                                    1.0
                                }
                            })
                            .unwrap_or(1.0);
                        let rank = pw_ratio * cont_bonus;
                        if best_sec.is_none_or(|(_, _, br)| rank > br) {
                            best_sec = Some((cand, pw_ratio.sqrt().clamp(0.15, 0.85), rank));
                        }
                    }
                }
                if let Some((sec_hz, amp_ratio, _)) = best_sec {
                    fv[fi] = sec_hz;
                    fv_ratio[fi] = amp_ratio;
                    prev_fv = Some(sec_hz);
                } else {
                    prev_fv = None;
                }
            }
            let mut j2 = 0usize;
            while j2 < frame_count {
                if fv[j2] > 0.0 {
                    j2 += 1;
                    continue;
                }
                let a = j2;
                while j2 < frame_count && fv[j2] == 0.0 {
                    j2 += 1;
                }
                let gap = j2 - a;
                if a > 0
                    && j2 < frame_count
                    && (a..j2).all(|k| claimed_voices[0][k] > 0.0)
                    && ((gap <= 4 && cents_diff(fv[a - 1], fv[j2]).abs() < 65.0)
                        || (gap <= poly_hold_frames.min(6)
                            && cents_diff(fv[a - 1], fv[j2]).abs() < 55.0))
                {
                    for offset in 0..gap {
                        let frac = (offset + 1) as f64 / (gap + 1) as f64;
                        fv[a + offset] = fv[a - 1] + (fv[j2] - fv[a - 1]) * frac;
                        fv_ratio[a + offset] =
                            fv_ratio[a - 1] + (fv_ratio[j2] - fv_ratio[a - 1]) * frac;
                    }
                }
            }
            let mut s_idx = 0usize;
            let mut voice_emitted = false;
            while s_idx < frame_count {
                if fv[s_idx] <= 0.0 {
                    s_idx += 1;
                    continue;
                }
                let a = s_idx;
                while s_idx < frame_count && fv[s_idx] > 0.0 {
                    s_idx += 1;
                }
                let b = s_idx;
                let run_a = a;
                let run_b = b;
                if run_b - run_a < 14 {
                    continue;
                }
                let mut sec_cuts = vec![run_a];
                for k in run_a + 2..run_b.saturating_sub(2) {
                    let prev_cut = *sec_cuts.last().unwrap();
                    let is_edge_trim =
                        (prev_cut == run_a && k < run_a + 6) || k > run_b.saturating_sub(6);
                    if !is_edge_trim && k - prev_cut < 10 {
                        continue;
                    }
                    let lo_w = k.saturating_sub(5).max(prev_cut);
                    let hi_w = (k + 5).min(run_b);
                    if lo_w >= k || k >= hi_w {
                        continue;
                    }
                    let p_before = dsp::median(&fv[lo_w..k]);
                    let p_after = dsp::median(&fv[k..hi_w]);
                    if cents_diff(p_after, p_before).abs() > 85.0 {
                        sec_cuts.push(k);
                    }
                }
                sec_cuts.push(run_b);
                for sec_bounds in sec_cuts.windows(2) {
                    let (sa, sb) = (sec_bounds[0], sec_bounds[1]);
                    if sb - sa < 12 {
                        continue;
                    }
                    let smoothed_sec: Vec<f64> = (sa..sb)
                        .map(|k| {
                            let w0 = k.saturating_sub(1).max(sa);
                            let w1 = (k + 2).min(sb);
                            dsp::median(&fv[w0..w1])
                        })
                        .collect();
                    let mean_rate = (0..smoothed_sec.len() - 1)
                        .map(|idx| {
                            cents_diff(smoothed_sec[idx + 1], smoothed_sec[idx]).abs() / HOP_S
                        })
                        .sum::<f64>()
                        / (sb - sa - 1) as f64;
                    if mean_rate > 3500.0 {
                        continue;
                    }
                    let sec_raw: Vec<f64> = (sa..sb)
                        .map(|k| {
                            raw_levels[k] * fv_ratio[k] / (1.0 + fv_ratio[k] * fv_ratio[k]).sqrt()
                        })
                        .collect();
                    let mut l_sorted = sec_raw.clone();
                    l_sorted.sort_by(f64::total_cmp);
                    let accent = l_sorted[((l_sorted.len() - 1) * 73) / 100];
                    let mut sec_note = Note {
                        string_id: Some(voice_idx),
                        re_picks: None,
                        start: sa as f64 * HOP_S,
                        end: sb as f64 * HOP_S,
                        hz: fv[sa..sb].to_vec(),
                        level_steps: vec![accent; sb - sa],
                        _accent: Some(accent),
                        shape: Shape::default(),
                    };
                    sec_note.level_steps = if let Some(kind) = source_sustained_kind {
                        calibrate_sustained_level_steps(&sec_note, &sec_raw, rate, kind)
                    } else if let Some(kind) = source_struck_kind {
                        calibrate_source_struck_level_steps(&sec_note, &sec_raw, rate, HOP_S, kind)
                    } else {
                        calibrate_level_steps(&sec_note, &sec_raw, rate, HOP_S)
                    };
                    notes.push(sec_note);
                    added_secondary = true;
                    voice_emitted = true;
                }
            }
            if !voice_emitted {
                break;
            }
            claimed_voices.push(fv);
        }
        if added_secondary {
            for n in &mut notes {
                if n.string_id.is_none() {
                    n.string_id = Some(0);
                }
            }
            notes.sort_by(|a, b| {
                a.start
                    .total_cmp(&b.start)
                    .then_with(|| a.string_id.cmp(&b.string_id))
            });
        }
    }

    let mut perf = Performance {
        rate,
        samples: input.len(),
        hop_s: HOP_S,
        notes,
        frame_evidence,
        voice_track: None,
    };
    let check = match source_for_headroom {
        Some(src) => perf.synthesize_dry_for_source(src)?,
        None => perf.synthesize_dry()?,
    };
    let peak = check.iter().map(|v| v.abs()).fold(0_f32, f32::max);
    if peak > 0.84 {
        let scale = 0.84 / f64::from(peak);
        for note in &mut perf.notes {
            for lvl in &mut note.level_steps {
                *lvl *= scale;
            }
        }
    }
    Ok(perf)
}

/// Independent pitch estimator for verification (separate from `analyze_guitar`).
/// Uses spectral harmonic-product / cepstral-independent comb on a 10 ms grid,
/// abstaining when uncertain and NEVER folding octave errors away.
#[derive(Clone, Debug, Serialize)]
pub struct IndependentPitchReport {
    pub hop_s: f64,
    pub start_s: f64,
    pub end_s: f64,
    pub total_frames: usize,
    pub both_resolved_frames: usize,
    pub agreed_within_100_cents: usize,
    pub octave_errors: usize,
    pub disagreed_non_octave: usize,
    pub unresolved_frames: usize,
    pub unresolved_reference: usize,
    pub unresolved_dry: usize,
    pub unresolved_both: usize,
    pub median_abs_cents_when_resolved: Option<f64>,
    pub envelope_correlation: Option<f64>,
}

// Private hot-loop helper receiving reusable FFT plan and scratch buffers to avoid per-frame allocations.
#[allow(clippy::too_many_arguments)]
fn independent_f0_frame(
    x: &[f32],
    rate: u32,
    center: usize,
    window: &[f64],
    win_sum: f64,
    fft: &dyn rustfft::Fft<f64>,
    buf: &mut [Complex<f64>],
    scratch: &mut [Complex<f64>],
    floor_rms: f64,
) -> Option<f64> {
    let win = window.len();
    let nfft = buf.len();
    let mut energy = 0.0_f64;
    buf.fill(Complex::new(0., 0.));
    for i in 0..win {
        let v = (center + i)
            .checked_sub(win / 2)
            .and_then(|j| x.get(j))
            .copied()
            .unwrap_or(0.) as f64;
        energy += v * v;
        buf[i].re = v * window[i];
    }
    let rms = (energy / win as f64).sqrt();
    if rms < floor_rms {
        return None;
    }
    fft.process_with_scratch(buf, scratch);
    let df = f64::from(rate) / nfft as f64;
    let max_hz = 5000.0_f64.min(f64::from(rate) * 0.45);
    let max_bin = ((max_hz / df).floor() as usize).min(nfft / 2 - 1);
    let spec: Vec<f64> = buf[..=max_bin + 1]
        .iter()
        .map(|z| z.norm() * 2. / win_sum)
        .collect();
    let max_amp = spec[1..=max_bin].iter().copied().fold(0., f64::max);
    if max_amp < 1e-6 {
        return None;
    }
    // Log-spaced grid at 1/48 octave (~25 cents) from 75 Hz to 1400 Hz, evaluated via
    // harmonic log-magnitude comb with explicit odd-harmonic presence check.
    let mut best_f = 0.0;
    let mut best_s = 0.0;
    let mut second_f = 0.0;
    let mut second_s = 0.0;
    let steps = 204usize; // 75 * 2^(204/48) ≈ 1428 Hz
    let mut grid_scores = vec![(0.0_f64, 0.0_f64); steps];
    let pad_bins = (nfft / win).max(2);
    let min_pk = max_amp * 0.03;
    let mut floor_scratch: Vec<f64> = Vec::with_capacity(128);
    for (idx, slot) in grid_scores.iter_mut().enumerate() {
        let f0 = 75.0 * 2_f64.powf(idx as f64 / 48.0);
        if f0 > 1400.0 {
            break;
        }
        let mut odd_s = 0.0;
        let mut even_s = 0.0;
        let mut hits = 0usize;
        let mut h1_ok = false;
        let max_h = ((max_hz / f0).floor() as usize).clamp(1, 8);
        for h in 1..=max_h {
            let k = ((h as f64 * f0 / df).round() as usize).clamp(1, max_bin);
            let lo = k.saturating_sub(1).max(1);
            let hi = (k + 1).min(max_bin);
            let pk = spec[lo..=hi].iter().copied().fold(0., f64::max);
            if pk > min_pk {
                let fl = local_floor_at_scratch(&spec, k, max_bin, pad_bins, &mut floor_scratch);
                if pk > fl * 2.4 {
                    let contrib = (pk / max_amp).sqrt() / (h as f64).powf(0.35);
                    if h == 1 {
                        h1_ok = true;
                    }
                    if h % 2 == 1 {
                        odd_s += contrib;
                    } else {
                        even_s += contrib;
                    }
                    hits += 1;
                }
            }
        }
        if hits == 0 || (hits < 2 && !h1_ok) {
            continue;
        }
        let odd_share = odd_s / (odd_s + even_s).max(1e-12);
        let penalty = if odd_share < 0.08 { 0.35 } else { 1.0 };
        let total = (odd_s + even_s) * penalty;
        *slot = (f0, total);
    }
    // Extract local peaks on the pitch grid.
    for idx in 1..steps - 1 {
        let (f0, sc) = grid_scores[idx];
        if sc > 0. && sc >= grid_scores[idx - 1].1 && sc >= grid_scores[idx + 1].1 {
            if sc > best_s {
                if cents_diff(f0, best_f).abs() > 100.0 {
                    second_f = best_f;
                    second_s = best_s;
                }
                best_f = f0;
                best_s = sc;
            } else if sc > second_s && cents_diff(f0, best_f).abs() > 100.0 {
                second_f = f0;
                second_s = sc;
            }
        }
    }
    // Abstain if weak or genuinely ambiguous between two distant hypotheses.
    if best_s < 0.85 || (second_f > 0. && second_s / best_s > 0.88) {
        return None;
    }
    Some(best_f)
}

pub fn independent_pitch_check(
    reference: &[f32],
    dry: &[f32],
    rate: u32,
    start_s: f64,
    end_s: f64,
) -> Result<IndependentPitchReport> {
    if reference.len() != dry.len()
        || !valid_rate(rate)
        || reference.is_empty()
        || !start_s.is_finite()
        || !end_s.is_finite()
        || end_s <= start_s
    {
        return Err("Invalid independent pitch check arguments".into());
    }
    let hop_s = 0.010;
    let total_dur = reference.len() as f64 / f64::from(rate);
    let lo_s = start_s.max(0.0);
    let hi_s = end_s.min(total_dur);
    let total_frames = ((hi_s - lo_s) / hop_s).round() as usize;
    if total_frames == 0 {
        return Err("Empty evaluation window".into());
    }
    let win = ((0.046 * f64::from(rate)).round() as usize).clamp(256, 4096);
    let nfft = (win * 4).next_power_of_two().max(4096);
    let window = dsp::hann(win);
    let win_sum: f64 = window.iter().sum();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(nfft);
    let mut buf = vec![Complex::new(0., 0.); nfft];
    let mut scratch = vec![Complex::new(0., 0.); fft.get_inplace_scratch_len()];

    let hop_samples = (hop_s * f64::from(rate)).round().max(1.) as usize;
    let ref_peak_rms = reference
        .chunks_exact(hop_samples)
        .map(|w| (w.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / hop_samples as f64).sqrt())
        .fold(0., f64::max);
    let dry_peak_rms = dry
        .chunks_exact(hop_samples)
        .map(|w| (w.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / hop_samples as f64).sqrt())
        .fold(0., f64::max);
    let ref_floor = (ref_peak_rms * 0.03).max(0.001);
    let dry_floor = (dry_peak_rms * 0.03).max(0.001);

    let mut both_resolved = 0usize;
    let mut agreed = 0usize;
    let mut octave_errors = 0usize;
    let mut disagreed_non_octave = 0usize;
    let mut unres_ref = 0usize;
    let mut unres_dry = 0usize;
    let mut unres_both = 0usize;
    let mut abs_cents = Vec::new();
    let mut env_ref = Vec::with_capacity(total_frames);
    let mut env_dry = Vec::with_capacity(total_frames);

    for k in 0..total_frames {
        let t = lo_s + (k as f64 + 0.5) * hop_s;
        let center = (t * f64::from(rate)).round() as usize;
        let half = hop_samples / 2;
        let a = center.saturating_sub(half);
        let b = (center + half).min(reference.len());
        let rms_slice = |sl: &[f32]| {
            if sl.is_empty() {
                0.0
            } else {
                (sl.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / sl.len() as f64).sqrt()
            }
        };
        env_ref.push(rms_slice(&reference[a..b]));
        env_dry.push(rms_slice(&dry[a..b]));

        let fr = independent_f0_frame(
            reference,
            rate,
            center,
            &window,
            win_sum,
            fft.as_ref(),
            &mut buf,
            &mut scratch,
            ref_floor,
        );
        let fd = independent_f0_frame(
            dry,
            rate,
            center,
            &window,
            win_sum,
            fft.as_ref(),
            &mut buf,
            &mut scratch,
            dry_floor,
        );
        match (fr, fd) {
            (Some(r), Some(d)) => {
                both_resolved += 1;
                let c = cents_diff(d, r).abs();
                abs_cents.push(c);
                if c <= 100.0 {
                    agreed += 1;
                } else if (c - 1200.0).abs() <= 150.0 || (c - 2400.0).abs() <= 150.0 {
                    octave_errors += 1;
                } else {
                    disagreed_non_octave += 1;
                }
            }
            (None, None) => unres_both += 1,
            (None, Some(_)) => unres_ref += 1,
            (Some(_), None) => unres_dry += 1,
        }
    }

    let envelope_correlation = if env_ref.len() > 1 {
        let ma = env_ref.iter().sum::<f64>() / env_ref.len() as f64;
        let mb = env_dry.iter().sum::<f64>() / env_dry.len() as f64;
        let num: f64 = env_ref
            .iter()
            .zip(&env_dry)
            .map(|(a, b)| (a - ma) * (b - mb))
            .sum();
        let den = (env_ref.iter().map(|v| (v - ma).powi(2)).sum::<f64>()
            * env_dry.iter().map(|v| (v - mb).powi(2)).sum::<f64>())
        .sqrt();
        (den > 1e-18).then(|| num / den)
    } else {
        None
    };

    Ok(IndependentPitchReport {
        hop_s,
        start_s: lo_s,
        end_s: hi_s,
        total_frames,
        both_resolved_frames: both_resolved,
        agreed_within_100_cents: agreed,
        octave_errors,
        disagreed_non_octave,
        unresolved_frames: unres_ref + unres_dry + unres_both,
        unresolved_reference: unres_ref,
        unresolved_dry: unres_dry,
        unresolved_both: unres_both,
        median_abs_cents_when_resolved: (!abs_cents.is_empty()).then(|| dsp::median(&abs_cents)),
        envelope_correlation,
    })
}

/// Explicit source-supported boundary correction. It never changes event times,
/// level trajectories, re-picks or timbre controls, and is atomic on rejection.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundaryPatch {
    pub start_s: f64,
    pub end_s: f64,
    pub approximate_hz: f64,
}
#[derive(Debug, Serialize)]
pub struct BoundaryEvidence {
    pub time_s: f64,
    pub from_hz: f64,
    pub to_hz: f64,
    pub before_audio_hz: Option<f64>,
    pub after_audio_hz: Option<f64>,
}
fn local_peaks(source: &[f32], rate: u32, time: f64, half_seconds: f64) -> Result<Vec<(f64, f64)>> {
    if !time.is_finite() || time < 0. {
        return Err("Invalid boundary time".into());
    }
    let center = (time * rate as f64).round_ties_even() as usize;
    let half = (half_seconds * rate as f64).round_ties_even() as usize;
    if half == 0
        || center < half
        || center
            .checked_add(half)
            .is_none_or(|end| end > source.len())
    {
        return Err("Insufficient source context for boundary evidence".into());
    }
    let x: Vec<_> = source[center - half..center + half]
        .iter()
        .map(|v| *v as f64)
        .collect();
    let spec = crate::dsp::spectrum(&x, &crate::dsp::hann(x.len()), 16384);
    let mut peaks: Vec<_> = crate::dsp::peaks(&spec)
        .into_iter()
        .map(|k| (k as f64 * rate as f64 / 16384., spec[k]))
        .filter(|(hz, _)| *hz > 175. && *hz < 5500.)
        .collect();
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
    Ok(peaks)
}
fn contour(source: &[f32], rate: u32, time: f64) -> Option<f64> {
    let peaks = local_peaks(source, rate, time, 0.02).ok()?;
    let (mut best, mut selected) = (0., None);
    for &(hz, _) in peaks.iter().take(10) {
        for divisor in 1..6 {
            let f = hz / divisor as f64;
            if !(180. ..1200.).contains(&f) {
                continue;
            }
            let score = peaks
                .iter()
                .take(12)
                .map(|&(p, a)| {
                    let h = (p / f).round();
                    if (1. ..=12.).contains(&h) && (p - h * f).abs() < 10_f64.max(p * 0.012) {
                        a * a
                    } else {
                        0.
                    }
                })
                .sum::<f64>()
                / (1. + 0.014 * (divisor - 1) as f64);
            if score > best {
                best = score;
                selected = Some(f);
            }
        }
    }
    selected
}
impl Performance {
    pub fn boundary_evidence(&self, source: &[f32], rate: u32) -> Result<Vec<BoundaryEvidence>> {
        self.validate_source(source, rate)?;
        let mut rows = Vec::new();
        for note in &self.notes {
            for (i, pair) in note.hz.windows(2).enumerate() {
                if (1200. * (pair[1] / pair[0]).log2()).abs() > 300. {
                    let t = note.start + (i + 1) as f64 * self.hop_s;
                    rows.push(BoundaryEvidence {
                        time_s: t,
                        from_hz: pair[0],
                        to_hz: pair[1],
                        before_audio_hz: contour(source, rate, t - 0.023),
                        after_audio_hz: contour(source, rate, t + 0.022),
                    });
                }
            }
        }
        Ok(rows)
    }
    fn validate_source(&self, source: &[f32], rate: u32) -> Result<()> {
        if rate != self.rate
            || source.len() != self.samples
            || source.iter().any(|v| !v.is_finite() || v.abs() > 4.)
        {
            return Err("Boundary evidence must match the cue source rate and length".into());
        }
        self.synthesize_dry()?;
        Ok(())
    }
    pub fn patch_boundaries(
        &self,
        source: &[f32],
        rate: u32,
        patches: &[BoundaryPatch],
    ) -> Result<Self> {
        self.validate_source(source, rate)?;
        let mut candidate = self.clone();
        for patch in patches {
            if !patch.start_s.is_finite()
                || !patch.end_s.is_finite()
                || patch.start_s < 0.
                || patch.end_s <= patch.start_s
                || !(180. ..1200.).contains(&patch.approximate_hz)
            {
                return Err("Invalid explicit boundary patch".into());
            }
            let start = (patch.start_s / self.hop_s).round_ties_even() as usize;
            let end = (patch.end_s / self.hop_s).round_ties_even() as usize;
            if start >= end {
                return Err("Boundary patch is shorter than one cue frame".into());
            }
            let note = candidate
                .notes
                .iter_mut()
                .find(|n| {
                    let offset = (n.start / self.hop_s).round_ties_even() as usize;
                    offset <= start && offset + n.hz.len() > end
                })
                .ok_or("Patch must fit one event and retain a following pitch anchor")?;
            let offset = (note.start / self.hop_s).round_ties_even() as usize;
            let peaks = local_peaks(source, rate, patch.end_s + 0.020, 0.015)?;
            let max = peaks.iter().map(|p| p.1).fold(0., f64::max);
            let mut support = Vec::new();
            for h in 1..=3 {
                let target = h as f64 * patch.approximate_hz;
                if let Some(&(hz, amp)) = peaks
                    .iter()
                    .find(|&&(hz, _)| (hz - target).abs() < target * 0.025)
                {
                    if amp > max * 0.014 {
                        support.push(hz / h as f64);
                    }
                }
            }
            if support.len() < 2 {
                return Err(
                    "Boundary correction needs two independently supported harmonics".into(),
                );
            }
            let target = crate::dsp::median(&support);
            if (1200. * (target / note.hz[end - offset]).log2()).abs() >= 65. {
                return Err(
                    "Boundary correction disagrees with the following stable anchor".into(),
                );
            }
            note.hz[start - offset..end - offset].fill(target);
        }
        Ok(candidate)
    }
}

impl Performance {
    /// Re-evaluate only explicitly selected subharmonic-drop ranges. A range is
    /// untouched unless every selected cue is below 65% of its preceding anchor.
    pub fn restore_subharmonic_ranges(
        &self,
        source: &[f32],
        rate: u32,
        ranges: &[[f64; 2]],
    ) -> Result<Self> {
        self.validate_source(source, rate)?;
        let mut out = self.clone();
        for range in ranges {
            if range.iter().any(|v| !v.is_finite() || *v < 0.) || range[1] <= range[0] {
                return Err("Invalid restoration range".into());
            }
            let start = (range[0] / self.hop_s).round_ties_even() as usize;
            let end = (range[1] / self.hop_s).round_ties_even() as usize;
            for note in &mut out.notes {
                let offset = (note.start / self.hop_s).round_ties_even() as usize;
                if start <= offset || end >= offset + note.hz.len() {
                    continue;
                }
                let a = start - offset;
                let b = end - offset;
                if note.hz[a..b].iter().all(|v| *v < 0.65 * note.hz[a - 1]) {
                    let hz = (start..end)
                        .map(|i| {
                            contour(source, rate, i as f64 * self.hop_s)
                                .ok_or("No supported source contour in selected restoration range")
                        })
                        .collect::<std::result::Result<Vec<_>, _>>()?;
                    note.hz[a..b].copy_from_slice(&hz);
                }
            }
        }
        Ok(out)
    }
}

/// Compatibility analysis for the retired 48 kHz guitar experiment. The native
/// general guitar analyzer remains available separately; this preserves its
/// original threshold/segmentation recipe for audit and editable cue handoff.
pub fn analyze_guitar_legacy(input: &[f32], rate: u32) -> Result<Performance> {
    if rate != 48000
        || input.is_empty()
        || input.len() > 48000 * 90
        || input.iter().any(|v| !v.is_finite())
    {
        return Err("Legacy guitar profile expects finite 48 kHz mono".into());
    }
    fn i0(x: f64) -> f64 {
        let mut sum = 1.;
        let mut term = 1.;
        for k in 1..40 {
            term *= x * x / (4. * (k * k) as f64);
            sum += term;
            if term < sum * 1e-16 {
                break;
            }
        }
        sum
    }
    let mut fir: Vec<_> = (-40..=40)
        .map(|i: i32| {
            let t = i as f64;
            let sinc = if i == 0 {
                0.25
            } else {
                (PI * t * 0.25).sin() / (PI * t)
            };
            sinc * i0(5. * (1. - (t / 40.).powi(2)).max(0.).sqrt()) / i0(5.)
        })
        .collect();
    let sum: f64 = fir.iter().sum();
    for v in &mut fir {
        *v /= sum;
    }
    let mut s: Vec<_> = (0..input.len().div_ceil(4))
        .map(|i| {
            (-40..=40)
                .filter_map(|k| {
                    let at = i as isize * 4 + k;
                    (at >= 0)
                        .then(|| {
                            input
                                .get(at as usize)
                                .map(|v| *v as f64 * fir[(k + 40) as usize])
                        })
                        .flatten()
                })
                .sum::<f64>()
        })
        .collect();
    // Bilinear second-order Butterworth highpass, cutoff 215 Hz at 12 kHz.
    let k = (PI * 215. / 12000.).tan();
    let a0 = 1. + 2_f64.sqrt() * k + k * k;
    let b = [1. / a0, -2. / a0, 1. / a0];
    let a = [
        1.,
        2. * (k * k - 1.) / a0,
        (1. - 2_f64.sqrt() * k + k * k) / a0,
    ];
    let (mut z1, mut z2) = (0., 0.);
    for v in &mut s {
        let x = *v;
        let y = b[0] * x + z1;
        z1 = b[1] * x - a[1] * y + z2;
        z2 = b[2] * x - a[2] * y;
        *v = y;
    }
    let n = s.len().div_ceil(60);
    let mut levels = Vec::new();
    let mut pitch = vec![0.; n];
    let mut confidence = vec![0.; n];
    for frame in 0..n {
        let mut q: Vec<_> = (0..480)
            .map(|i| {
                (frame * 60 + i)
                    .checked_sub(240)
                    .and_then(|j| s.get(j))
                    .copied()
                    .unwrap_or(0.)
            })
            .collect();
        let mean = q.iter().sum::<f64>() / 480.;
        for v in &mut q {
            *v -= mean;
        }
        levels.push(dsp::rms(&q[180..300]));
        let score: Vec<_> = (0..111)
            .map(|lag| {
                let left = &q[..480 - lag];
                let right = &q[lag..];
                2. * left.iter().zip(right).map(|(a, b)| a * b).sum::<f64>()
                    / (left.iter().chain(right).map(|v| v * v).sum::<f64>()).max(1e-12)
            })
            .collect();
        let good: Vec<_> = dsp::peaks(&score)
            .into_iter()
            .filter(|&k| (10..=105).contains(&k) && score[k] > 0.56)
            .collect();
        let best = good.iter().map(|&k| score[k]).fold(0., f64::max);
        if let Some(&k) = good.iter().find(|&&k| score[k] > 0.56_f64.max(0.87 * best)) {
            let (a, b, c) = (score[k - 1], score[k], score[k + 1]);
            let lag = k as f64
                + if (a - 2. * b + c).abs() > 1e-8 {
                    0.5 * (a - c) / (a - 2. * b + c)
                } else {
                    0.
                };
            pitch[frame] = 12000. / lag;
            confidence[frame] = b;
        }
    }
    let floor = (levels.iter().copied().fold(0., f64::max) * 0.064).max(0.015);
    let mut mask: Vec<_> = (0..n)
        .map(|i| levels[i] > floor && confidence[i] > 0.57)
        .collect();
    let good: Vec<_> = (0..n).filter(|&i| mask[i]).collect();
    if good.is_empty() {
        return Ok(Performance {
            rate,
            samples: input.len(),
            hop_s: 0.005,
            notes: vec![],
            frame_evidence: vec![],
            voice_track: None,
        });
    }
    let mut base = vec![0.; n];
    let mut at = 0;
    for (i, slot) in base.iter_mut().enumerate() {
        while at + 1 < good.len() && good[at + 1] < i {
            at += 1;
        }
        let a = good[at];
        let b = good[(at + 1).min(good.len() - 1)];
        let val = if i <= good[0] {
            pitch[good[0]]
        } else if i >= *good.last().unwrap() {
            pitch[*good.last().unwrap()]
        } else {
            pitch[a] + (pitch[b] - pitch[a]) * (i - a) as f64 / (b - a) as f64
        };
        *slot = val.clamp(120., 1240.);
    }
    let reflect = |i: isize| {
        let k = i.rem_euclid(2 * n as isize);
        if k < n as isize {
            k as usize
        } else {
            2 * n - 1 - k as usize
        }
    };
    let previous = base.clone();
    for i in 0..n {
        base[i] = dsp::median(
            &(-2..=2)
                .map(|d| previous[reflect(i as isize + d)])
                .collect::<Vec<_>>(),
        );
    }
    let old = mask.clone();
    for i in 0..n {
        mask[i] = (-4..=4).filter(|&d| old[reflect(i as isize + d)]).count() >= 5;
    }
    let db: Vec<_> = levels.iter().map(|v| 20. * v.max(1e-5).log10()).collect();
    let kernel: Vec<_> = (-9..=9)
        .map(|k| (-(k * k) as f64 / (2. * 2.2 * 2.2)).exp())
        .collect();
    let sum: f64 = kernel.iter().sum();
    let smooth: Vec<_> = (0..n)
        .map(|i| {
            (-9..=9)
                .zip(&kernel)
                .map(|(d, w)| db[reflect(i as isize + d)] * w)
                .sum::<f64>()
                / sum
        })
        .collect();
    let delta: Vec<_> = (0..n)
        .map(|i| smooth[i] - smooth[i.saturating_sub(7)])
        .collect();
    let mut attacks: Vec<_> = dsp::peaks(&delta)
        .into_iter()
        .filter(|&i| delta[i] >= 5.1)
        .collect();
    attacks.sort_by(|&a, &b| delta[b].total_cmp(&delta[a]));
    let mut selected = Vec::new();
    for a in attacks {
        if selected.iter().all(|&b: &usize| a.abs_diff(b) >= 17) {
            selected.push(a);
        }
    }
    let mut bounds = Vec::new();
    let mut begin = None;
    for (i, &active) in mask.iter().enumerate() {
        if active {
            begin.get_or_insert(i);
        } else if let Some(a) = begin.take() {
            bounds.push((a, i));
        }
    }
    if let Some(a) = begin.take() {
        bounds.push((a, n));
    }
    let mut candidates: std::collections::BTreeSet<_> = bounds
        .iter()
        .filter(|(a, b)| b - a >= 10)
        .map(|(a, _)| *a)
        .collect();
    for a in selected {
        if mask[a] && delta[a] > 5.1 {
            candidates.insert(a);
        }
    }
    let cents: Vec<_> = base.iter().map(|v| 1200. * v.log2()).collect();
    for i in 8..n.saturating_sub(8) {
        if mask[i]
            && (dsp::median(&cents[i + 2..i + 7]) - dsp::median(&cents[i - 7..i - 2])).abs() > 105.
            && (dsp::median(&cents[i + 2..i + 5]) - dsp::median(&cents[i + 5..i + 8])).abs() < 42.
            && (cents[i + 2] - cents[i - 2]).abs() > 93.
            && !candidates.iter().any(|&j| i.abs_diff(j) < 13)
        {
            candidates.insert(i);
        }
    }
    let mut notes: Vec<Note> = Vec::new();
    for (lo, hi) in bounds {
        if hi - lo < 10 {
            continue;
        }
        let mut cuts = vec![lo];
        for &j in &candidates {
            if j >= lo + 14 && j < hi - 10 && j - cuts.last().unwrap() >= 14 {
                cuts.push(j);
            }
        }
        cuts.push(hi);
        for pair in cuts.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let mut levels_sorted = levels[a..b].to_vec();
            levels_sorted.sort_by(f64::total_cmp);
            let accent = (dsp::interp(&levels_sorted, (levels_sorted.len() - 1) as f64 * 0.73)
                * 1e5)
                .round_ties_even()
                / 1e5;
            let mut c = cents[a..b].to_vec();
            let med: Vec<_> = (0..c.len())
                .map(|i| {
                    dsp::median(
                        &(-6..=6)
                            .map(|d| c[(i as isize + d).clamp(0, c.len() as isize - 1) as usize])
                            .collect::<Vec<_>>(),
                    )
                })
                .collect();
            let valid: Vec<_> = (0..c.len())
                .filter(|&i| (c[i] - med[i]).abs() <= 115.)
                .collect();
            if valid.len() >= 2 {
                let old = c.clone();
                let mut j = 0;
                for (i, slot) in c.iter_mut().enumerate() {
                    while j + 1 < valid.len() && valid[j + 1] < i {
                        j += 1;
                    }
                    let left = valid[j];
                    let right = valid[(j + 1).min(valid.len() - 1)];
                    *slot = if i <= valid[0] {
                        old[valid[0]]
                    } else if i >= *valid.last().unwrap() {
                        old[*valid.last().unwrap()]
                    } else {
                        old[left]
                            + (old[right] - old[left]) * (i - left) as f64 / (right - left) as f64
                    };
                }
            }
            let hz: Vec<_> = c
                .into_iter()
                .map(|v| (2_f64.powf(v / 1200.) * 1000.).round_ties_even() / 1000.)
                .collect();
            if let Some(prev) = notes.last_mut() {
                if prev.end == a as f64 / 200. {
                    let d = (1200. * (hz[0] / prev.hz.last().unwrap()).log2()).abs();
                    let slope = (1200. * (hz[0] / hz[12.min(hz.len() - 1)]).log2())
                        .abs()
                        .max(
                            (1200.
                                * (prev.hz.last().unwrap()
                                    / prev.hz[prev.hz.len() - 12.min(prev.hz.len())])
                                .log2())
                            .abs(),
                        );
                    if d < 48. && (delta[a] < 8. || (slope > 45. && delta[a] < 11.)) {
                        prev.end = b as f64 / 200.;
                        prev.hz.extend(hz);
                        prev.level_steps.extend(vec![accent; b - a]);
                        continue;
                    }
                }
            }
            notes.push(Note {
                string_id: None,
                re_picks: None,
                start: a as f64 / 200.,
                end: b as f64 / 200.,
                hz,
                level_steps: vec![accent; b - a],
                _accent: Some(accent),
                shape: Default::default(),
            });
        }
    }
    Ok(Performance {
        rate,
        samples: input.len(),
        hop_s: 0.005,
        notes,
        frame_evidence: vec![],
        voice_track: None,
    })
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

fn apply_biquad_peaking(buf: &mut [f64], rate: f64, f0: f64, q: f64, gain_db: f64) {
    if f0 <= 10.0 || f0 >= rate * 0.46 || gain_db.abs() < 1e-4 {
        return;
    }
    let a = 10_f64.powf(gain_db / 40.0);
    let w0 = TAU * f0 / rate;
    let cos_w = w0.cos();
    let alpha = w0.sin() / (2.0 * q.max(0.25));
    let b0 = 1.0 + alpha * a;
    let b1 = -2.0 * cos_w;
    let b2 = 1.0 - alpha * a;
    let a0 = 1.0 + alpha / a;
    let a1 = -2.0 * cos_w;
    let a2 = 1.0 - alpha / a;
    let (b0, b1, b2, a1, a2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    for s in buf.iter_mut() {
        let x0 = *s;
        let y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        x2 = x1;
        x1 = x0;
        y2 = y1;
        y1 = y0;
        *s = y0;
    }
}

fn apply_biquad_lowpass(buf: &mut [f64], rate: f64, f0: f64, q: f64) {
    if f0 <= 20.0 || f0 >= rate * 0.46 {
        return;
    }
    let w0 = TAU * f0 / rate;
    let cos_w = w0.cos();
    let alpha = w0.sin() / (2.0 * q.max(0.4));
    let b0 = (1.0 - cos_w) * 0.5;
    let b1 = 1.0 - cos_w;
    let b2 = (1.0 - cos_w) * 0.5;
    let a0 = 1.0 + alpha;
    let a1 = -2.0 * cos_w;
    let a2 = 1.0 - alpha;
    let (b0, b1, b2, a1, a2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    for s in buf.iter_mut() {
        let x0 = *s;
        let y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        x2 = x1;
        x1 = x0;
        y2 = y1;
        y1 = y0;
        *s = y0;
    }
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CharacterTarget {
    #[default]
    Keep,
    Natural,
    Analog,
    Digital,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalPathStyle {
    #[default]
    Default,
    Miced,
    PickupDirect,
    AnalogPreamp,
    CleanDigital,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceCharacterVariant {
    #[default]
    Standard,
    Rich,
    Basic,
    Warm,
    Bright,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StraightenMode {
    #[default]
    Off,
    Light,
    Moderate,
}

/// Engineer-controlled Automatic Pitch Placement mode (`Priority 5`).
/// - `Off` (`A0`, default): context-neutral acoustic interpretation.
/// - `On` (`A1`): evidence-constrained nearest-neighbor and chord placement using whole-track musical context.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PitchPlacementMode {
    #[default]
    Off,
    On,
}

impl PitchPlacementMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
        }
    }
}

/// Target-grid mode for optional `Note Consistency` (`Profile B`, separate from `A1` Pitch Placement).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteConsistencyTargetMode {
    /// Phrase-grouped weighted median across repeated occurrences of the same nominal pitch (`group >= 2`).
    #[default]
    Auto,
    /// Conservative pull toward an explicit scale mask (`manual_scale_root_pc` + `manual_scale_mask`).
    ManualScale,
    /// Conservative pull toward 12-TET degrees anchored to `reference_a4_hz`.
    Chromatic,
}

impl NoteConsistencyTargetMode {
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::ManualScale => "Scale",
            Self::Chromatic => "Chrom",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Auto => Self::ManualScale,
            Self::ManualScale => Self::Chromatic,
            Self::Chromatic => Self::Auto,
        }
    }
}

/// Non-destructive diagnostics returned by [`Performance::evaluate_pitch_interpretation`].
#[derive(Clone, Debug, PartialEq)]
pub struct PitchInterpretationDiagnostics {
    pub total_shifts_cents: Vec<f64>,
    pub a1_shifts_cents: Vec<f64>,
    pub consistency_shifts_cents: Vec<f64>,
    pub skip_reasons: Vec<Option<String>>,
    pub inferred_tuning_cents: f64,
    pub suggested_scale_root_pc: Option<u8>,
    pub placed_note_count: usize,
    pub consistency_adjusted_count: usize,
    pub skipped_uncertain_count: usize,
    pub skipped_bend_count: usize,
    pub skipped_manual_override_count: usize,
    pub skipped_deadband_count: usize,
}

fn default_min_placement_confidence() -> f64 {
    0.55
}
fn default_max_placement_pull_cents() -> f64 {
    48.0
}
fn default_preserve_bend_slide_threshold_cents() -> f64 {
    85.0
}
/// Serialized backward-compatible default (`0.35` = `35%`) preserved from published Checkpoint8;
/// reconciled with the engineering specification's `50%` (`0.50`) initial UI toggle helper
/// (`PitchInterpretationConfig::INITIAL_SPEC_CONSISTENCY_STRENGTH`).
fn default_note_consistency_strength() -> f64 {
    0.35
}
fn default_manual_scale_mask() -> u16 {
    0x0ab5 // Diatonic major scale `[0, 2, 4, 5, 7, 9, 11]`
}
fn default_reference_a4_hz() -> f64 {
    440.0
}
fn default_note_consistency_max_cents() -> f64 {
    35.0
}
fn default_note_consistency_deadband_cents() -> f64 {
    3.0
}

/// Bounded, validated interpretation parameters for `A1` Automatic Pitch Placement and optional
/// `Note Consistency` (`SPECTRACRAFT_SPEC.md` §04 & Priority 5).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PitchInterpretationConfig {
    #[serde(default = "default_min_placement_confidence")]
    pub min_placement_confidence: f64,
    #[serde(default = "default_max_placement_pull_cents")]
    pub max_placement_pull_cents: f64,
    #[serde(default = "default_preserve_bend_slide_threshold_cents")]
    pub preserve_bend_slide_threshold_cents: f64,
    #[serde(default)]
    pub note_consistency_enabled: bool,
    #[serde(default = "default_note_consistency_strength")]
    pub note_consistency_strength: f64,
    /// True once the user has explicitly adjusted `note_consistency_strength` (or after first
    /// interactive enablement), ensuring an explicit `35%` (`0.35`) setting is never overwritten
    /// by `INITIAL_SPEC_CONSISTENCY_STRENGTH` (`0.50`) when toggling consistency `OFF -> ON`.
    #[serde(default)]
    pub note_consistency_strength_configured: bool,
    #[serde(default)]
    pub note_consistency_mode: NoteConsistencyTargetMode,
    #[serde(default)]
    pub manual_scale_root_pc: u8,
    #[serde(default = "default_manual_scale_mask")]
    pub manual_scale_mask: u16,
    #[serde(default = "default_reference_a4_hz")]
    pub reference_a4_hz: f64,
    #[serde(default = "default_note_consistency_max_cents")]
    pub note_consistency_max_cents: f64,
    #[serde(default = "default_note_consistency_deadband_cents")]
    pub note_consistency_deadband_cents: f64,
}

impl Default for PitchInterpretationConfig {
    fn default() -> Self {
        Self {
            min_placement_confidence: default_min_placement_confidence(),
            max_placement_pull_cents: default_max_placement_pull_cents(),
            preserve_bend_slide_threshold_cents: default_preserve_bend_slide_threshold_cents(),
            note_consistency_enabled: false,
            note_consistency_strength: default_note_consistency_strength(),
            note_consistency_strength_configured: false,
            note_consistency_mode: NoteConsistencyTargetMode::Auto,
            manual_scale_root_pc: 0,
            manual_scale_mask: default_manual_scale_mask(),
            reference_a4_hz: default_reference_a4_hz(),
            note_consistency_max_cents: default_note_consistency_max_cents(),
            note_consistency_deadband_cents: default_note_consistency_deadband_cents(),
        }
    }
}

impl PitchInterpretationConfig {
    /// Original specification initial Note Consistency amount (`50%`) available when enabling consistency interactively.
    pub const INITIAL_SPEC_CONSISTENCY_STRENGTH: f64 = 0.50;

    pub fn validated(self) -> Self {
        let mask = self.manual_scale_mask & 0x0fff;
        Self {
            min_placement_confidence: if self.min_placement_confidence.is_finite() {
                self.min_placement_confidence.clamp(0.25, 0.95)
            } else {
                default_min_placement_confidence()
            },
            max_placement_pull_cents: if self.max_placement_pull_cents.is_finite() {
                self.max_placement_pull_cents.clamp(5.0, 100.0)
            } else {
                default_max_placement_pull_cents()
            },
            preserve_bend_slide_threshold_cents: if self
                .preserve_bend_slide_threshold_cents
                .is_finite()
            {
                self.preserve_bend_slide_threshold_cents.clamp(35.0, 250.0)
            } else {
                default_preserve_bend_slide_threshold_cents()
            },
            note_consistency_enabled: self.note_consistency_enabled,
            note_consistency_strength: if self.note_consistency_strength.is_finite() {
                self.note_consistency_strength.clamp(0.0, 1.0)
            } else {
                default_note_consistency_strength()
            },
            note_consistency_strength_configured: self.note_consistency_strength_configured,
            note_consistency_mode: self.note_consistency_mode,
            manual_scale_root_pc: self.manual_scale_root_pc % 12,
            manual_scale_mask: if mask == 0 {
                default_manual_scale_mask()
            } else {
                mask
            },
            reference_a4_hz: if self.reference_a4_hz.is_finite() {
                self.reference_a4_hz.clamp(415.0, 466.0)
            } else {
                default_reference_a4_hz()
            },
            note_consistency_max_cents: if self.note_consistency_max_cents.is_finite() {
                self.note_consistency_max_cents.clamp(5.0, 60.0)
            } else {
                default_note_consistency_max_cents()
            },
            note_consistency_deadband_cents: if self.note_consistency_deadband_cents.is_finite() {
                self.note_consistency_deadband_cents.clamp(0.0, 15.0)
            } else {
                default_note_consistency_deadband_cents()
            },
        }
    }
}

/// Practical Stage-1 DDSP voicing, character, path, loose-profile guidance, light straightening,
/// and optional `A0`/`A1` Automatic Pitch Placement + `Note Consistency` controls.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VoicingControls {
    #[serde(default)]
    pub character_target: CharacterTarget,
    #[serde(default)]
    pub signal_path: SignalPathStyle,
    #[serde(default)]
    pub source_variant: SourceCharacterVariant,
    #[serde(default)]
    pub straighten_mode: StraightenMode,
    #[serde(default = "default_true")]
    pub straighten_preserve_bends: bool,
    /// Strength of loose source/character profile guidance (0.0 = shape-only fallback, 1.0 = full guidance).
    #[serde(default = "default_profile_guidance")]
    pub profile_guidance_strength: f64,
    #[serde(default)]
    pub noise_reduction_override: Option<f64>,
    #[serde(default)]
    pub smooth_hf_override: Option<f64>,
    /// Automatic Pitch Placement (`Off` = `A0` default; `On` = `A1` whole-track contextual placement).
    #[serde(default)]
    pub pitch_placement_mode: PitchPlacementMode,
    /// Validated interpretation thresholds and optional `Note Consistency` (`Off` by default).
    #[serde(default)]
    pub pitch_interpretation: PitchInterpretationConfig,
    /// Optional deterministic Stage 1 synthesis seed override (`None` uses canonical engine seed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render_seed_override: Option<u64>,
}

fn default_true() -> bool {
    true
}
fn default_profile_guidance() -> f64 {
    0.75
}

impl Default for VoicingControls {
    fn default() -> Self {
        Self {
            character_target: CharacterTarget::Keep,
            signal_path: SignalPathStyle::Default,
            source_variant: SourceCharacterVariant::Standard,
            straighten_mode: StraightenMode::Off,
            straighten_preserve_bends: true,
            profile_guidance_strength: 0.75,
            noise_reduction_override: None,
            smooth_hf_override: None,
            pitch_placement_mode: PitchPlacementMode::Off,
            pitch_interpretation: PitchInterpretationConfig::default(),
            render_seed_override: None,
        }
    }
}

impl VoicingControls {
    pub fn is_neutral_default(&self) -> bool {
        self.character_target == CharacterTarget::Keep
            && self.signal_path == SignalPathStyle::Default
            && self.source_variant == SourceCharacterVariant::Standard
            && self.straighten_mode == StraightenMode::Off
            && self.noise_reduction_override.is_none()
            && self.smooth_hf_override.is_none()
            && self.pitch_placement_mode == PitchPlacementMode::Off
            && !self.pitch_interpretation.note_consistency_enabled
            && self.render_seed_override.is_none()
    }
}

/// Mild, bend-preserving pitch stabilization for approximate or wonky material (e.g. AI stems).
/// Reduces alternating frame-to-frame pitch wobble without forcing MIDI quantization or erasing
/// intentional smooth bends/slides/vibrato when `preserve_bends` is enabled.
fn stabilize_note_pitch_mild(hz: &[f64], mode: StraightenMode, preserve_bends: bool) -> Vec<f64> {
    let n = hz.len();
    if n < 4 || mode == StraightenMode::Off {
        return hz.to_vec();
    }
    let mut sorted = hz.to_vec();
    sorted.sort_by(f64::total_cmp);
    let p15 = sorted[n / 7];
    let p85 = sorted[(n * 6) / 7];
    let macro_span_st = (12.0 * (p85 / p15.max(1e-6)).log2()).abs();
    let median_hz = sorted[n / 2];

    // If preserve_bends is true and the note contains an intentional bend/slide (> 1.1 semitones),
    // use local moving-window smoothing ONLY to remove micro-jitter while preserving the full bend curve!
    let bend_note = preserve_bends && macro_span_st > 1.1;
    let pull = match mode {
        StraightenMode::Off => 0.0,
        StraightenMode::Light => 0.35,
        StraightenMode::Moderate => 0.65,
    };

    let mut out = hz.to_vec();
    for i in 1..(n - 1) {
        let local_avg = (hz[i - 1] + hz[i] + hz[i + 1]) / 3.0;
        if bend_note {
            // Preserve the macroscopic bend while damping alternating frame jitter
            let d1 = hz[i] - hz[i - 1];
            let d2 = hz[i + 1] - hz[i];
            if d1 * d2 < 0.0 {
                out[i] = hz[i] + (local_avg - hz[i]) * (pull * 0.75);
            }
        } else {
            // Steady/wobbly note: gently pull toward local smoothing + median pitch center
            let blended_target = 0.55 * local_avg + 0.45 * median_hz;
            out[i] = hz[i] + (blended_target - hz[i]) * pull;
        }
    }
    out
}

fn apply_character_and_path_conditioning(buf: &mut [f64], rate: f64, voicing: &VoicingControls) {
    let guide = voicing.profile_guidance_strength.clamp(0.0, 1.0);
    if guide <= 0.02 {
        return;
    }
    match voicing.character_target {
        CharacterTarget::Keep => {}
        CharacterTarget::Natural => {
            apply_biquad_peaking(buf, rate, 220.0, 0.9, 1.1 * guide);
            apply_biquad_peaking(buf, rate, 5200.0, 0.8, 1.2 * guide);
        }
        CharacterTarget::Analog => {
            apply_biquad_peaking(buf, rate, 150.0, 0.9, 2.4 * guide);
            apply_biquad_peaking(buf, rate, 3200.0, 1.0, -1.2 * guide);
            apply_biquad_lowpass(buf, rate, 11_500.0, 0.707);
            // Subtle warm soft saturation (calibrated so peak headroom stays clean)
            let drive = 1.0 + 0.9 * guide;
            let inv_tanh = 1.0 / drive.tanh();
            for s in buf.iter_mut() {
                let x = *s;
                // Gentle asymmetric 2nd + 3rd harmonic analog warmth
                let sat = (drive * (x + 0.06 * x * x)).tanh() * inv_tanh;
                *s = x * (1.0 - 0.55 * guide) + sat * (0.55 * guide);
            }
        }
        CharacterTarget::Digital => {
            apply_biquad_peaking(buf, rate, 260.0, 1.0, -0.8 * guide);
            apply_biquad_peaking(buf, rate, 6500.0, 0.9, 1.5 * guide);
        }
    }
    match voicing.signal_path {
        SignalPathStyle::Default => {}
        SignalPathStyle::Miced => {
            apply_biquad_peaking(buf, rate, 190.0, 1.0, 1.6 * guide);
            apply_biquad_peaking(buf, rate, 4200.0, 1.1, 1.4 * guide);
        }
        SignalPathStyle::PickupDirect => {
            apply_biquad_peaking(buf, rate, 1100.0, 1.2, 2.2 * guide);
            apply_biquad_lowpass(buf, rate, 5800.0, 0.75);
        }
        SignalPathStyle::AnalogPreamp => {
            apply_biquad_peaking(buf, rate, 130.0, 0.9, 2.6 * guide);
            let drive = 1.0 + 0.75 * guide;
            let inv_tanh = 1.0 / drive.tanh();
            for s in buf.iter_mut() {
                *s = (*s * drive).tanh() * inv_tanh;
            }
        }
        SignalPathStyle::CleanDigital => {
            apply_biquad_peaking(buf, rate, 400.0, 0.9, -0.6 * guide);
            apply_biquad_peaking(buf, rate, 8000.0, 0.8, 1.0 * guide);
        }
    }
    match voicing.source_variant {
        SourceCharacterVariant::Standard => {}
        SourceCharacterVariant::Rich => {
            apply_biquad_peaking(buf, rate, 210.0, 0.9, 2.2 * guide);
            apply_biquad_peaking(buf, rate, 2600.0, 1.1, 1.6 * guide);
        }
        SourceCharacterVariant::Basic => {
            apply_biquad_peaking(buf, rate, 180.0, 1.0, -1.2 * guide);
            apply_biquad_lowpass(buf, rate, 7000.0, 0.707);
        }
        SourceCharacterVariant::Warm => {
            apply_biquad_peaking(buf, rate, 180.0, 0.9, 2.8 * guide);
            apply_biquad_lowpass(buf, rate, 6200.0, 0.707);
        }
        SourceCharacterVariant::Bright => {
            apply_biquad_peaking(buf, rate, 3500.0, 1.0, 3.0 * guide);
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct SpectralSummary {
    pub peak_dbfs: Option<f64>,
    pub rms_dbfs: Option<f64>,
    pub spectral_centroid_hz: f64,
    pub low_band_pct: f64,
    pub mid_band_pct: f64,
    pub high_band_pct: f64,
}

/// Measure overall spectral centroid and 3-band energy balance (`<350 Hz`, `350–2000 Hz`, `>2000 Hz`).
pub fn measure_spectral_summary(samples: &[f32], rate: u32) -> SpectralSummary {
    let mut peak = 0.0_f64;
    let mut sq_sum = 0.0_f64;
    for &s in samples {
        let v = f64::from(s);
        peak = peak.max(v.abs());
        sq_sum += v * v;
    }
    let rms = (sq_sum / samples.len().max(1) as f64).sqrt();
    let n = 4096_usize;
    let hop = 2048_usize;
    let fft = FftPlanner::<f64>::new().plan_fft_forward(n);
    let win: Vec<f64> = (0..n)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / n as f64).cos())
        .collect();
    let mut buf = vec![Complex::new(0.0, 0.0); n];
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    let mut low = 0.0_f64;
    let mut mid = 0.0_f64;
    let mut high = 0.0_f64;
    let bin_hz = f64::from(rate) / n as f64;
    let mut pos = 0;
    while pos + n <= samples.len() || pos == 0 {
        for i in 0..n {
            let x = samples.get(pos + i).copied().unwrap_or(0.0) as f64;
            buf[i] = Complex::new(x * win[i], 0.0);
        }
        fft.process(&mut buf);
        for (k, c) in buf.iter().enumerate().take(n / 2).skip(1) {
            let hz = k as f64 * bin_hz;
            let p = c.norm_sqr();
            num += hz * p;
            den += p;
            if hz < 350.0 {
                low += p;
            } else if hz < 2000.0 {
                mid += p;
            } else {
                high += p;
            }
        }
        if pos + n >= samples.len() {
            break;
        }
        pos += hop;
    }
    let total = (low + mid + high).max(1e-30);
    SpectralSummary {
        peak_dbfs: (peak > 1e-12).then(|| 20.0 * peak.log10()),
        rms_dbfs: (rms > 1e-12).then(|| 20.0 * rms.log10()),
        spectral_centroid_hz: if den > 1e-30 { num / den } else { 0.0 },
        low_band_pct: 100.0 * low / total,
        mid_band_pct: 100.0 * mid / total,
        high_band_pct: 100.0 * high / total,
    }
}

/// Deterministic zero-centered white noise sample in `[-1.0, +1.0]` using the upper 32 bits
/// of a 64-bit LCG (fixes 31-bit shift negative-only bias).
#[inline]
pub(crate) fn next_centered_white_noise(noise_state: &mut u64) -> f64 {
    *noise_state = noise_state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    let u = (*noise_state >> 32) as u32;
    (f64::from(u) / f64::from(u32::MAX)) * 2.0 - 1.0
}

#[cfg(test)]
mod source_regen_tests {
    use super::*;
    use crate::studio_catalog::source_catalog;

    /// Estimate fundamental frequency in a mono audio slice via normalized autocorrelation.
    fn estimate_f0_autocorr(slice: &[f32], rate: u32, min_hz: f64, max_hz: f64) -> f64 {
        let min_lag = (f64::from(rate) / max_hz).floor().max(2.0) as usize;
        let max_lag = (f64::from(rate) / min_hz)
            .ceil()
            .min((slice.len() / 2) as f64) as usize;
        let mut best_lag = min_lag;
        let mut best_corr = f64::NEG_INFINITY;
        for lag in min_lag..=max_lag {
            let mut num = 0.0_f64;
            let mut d1 = 0.0_f64;
            let mut d2 = 0.0_f64;
            for i in 0..(slice.len() - lag) {
                let a = f64::from(slice[i]);
                let b = f64::from(slice[i + lag]);
                num += a * b;
                d1 += a * a;
                d2 += b * b;
            }
            let corr = num / (d1 * d2).sqrt().max(1e-12);
            if corr > best_corr {
                best_corr = corr;
                best_lag = lag;
            }
        }
        f64::from(rate) / best_lag as f64
    }

    #[test]
    fn source_selection_changes_timbre_while_preserving_notes_timing_and_out_of_range_cues() {
        let sources = source_catalog();
        assert_eq!(sources.len(), 138);
        let cello = sources
            .iter()
            .find(|s| s.name == "Cello")
            .expect("Cello present in 138-source catalog");
        let soprano = sources
            .iter()
            .find(|s| s.name == "Female Soprano Voice")
            .expect("Female Soprano Voice present in 138-source catalog");

        // Verify Cello has real published range & spectral regions
        assert_eq!(cello.published_range_hz, Some((65.0, 880.0)));
        assert!(cello.spectral_regions.body_warmth_hz.is_some());
        assert!(!cello.source_references.is_empty());
        assert!(!cello.uncertainties.is_empty());

        // Construct a 3-note performance containing:
        // Note 0: 220 Hz (A3 — inside Cello range, BELOW Female Soprano published 262–1047 Hz!)
        // Note 1: 440 Hz (A4 — inside both)
        // Note 2: 1400 Hz (F6 — ABOVE Cello published 65–880 Hz AND above Soprano 1047 Hz!)
        let rate = 48_000_u32;
        let hop_s = 0.005_f64;
        let make_note = |start: f64, dur: f64, hz: f64| Note {
            string_id: None,
            re_picks: None,
            start,
            end: start + dur,
            hz: vec![hz; (dur / hop_s).round() as usize + 1],
            level_steps: vec![0.28; (dur / hop_s).round() as usize + 1],
            _accent: None,
            shape: Shape::default(),
        };
        let perf = Performance {
            rate,
            samples: (rate as usize) * 2,
            hop_s,
            notes: vec![
                make_note(0.05, 0.50, 220.0),
                make_note(0.65, 0.50, 440.0),
                make_note(1.25, 0.50, 1400.0),
            ],
            frame_evidence: vec![],
            voice_track: None,
        };

        let y_cello = perf
            .synthesize_dry_for_source(cello)
            .expect("cello dry render");
        let y_soprano = perf
            .synthesize_dry_for_source(soprano)
            .expect("soprano dry render");

        assert_eq!(y_cello.len(), perf.samples);
        assert_eq!(y_soprano.len(), perf.samples);
        assert_ne!(
            y_cello, y_soprano,
            "different source selections must produce different timbre waveforms"
        );

        // 1. Confirm timbre / spectral character shifted clearly (Soprano brighter / higher centroid than Cello)
        let s_cello = measure_spectral_summary(&y_cello, rate);
        let s_soprano = measure_spectral_summary(&y_soprano, rate);
        assert!(
            s_soprano.spectral_centroid_hz > s_cello.spectral_centroid_hz + 150.0,
            "expected Soprano centroid ({:.1} Hz) > Cello centroid ({:.1} Hz)",
            s_soprano.spectral_centroid_hz,
            s_cello.spectral_centroid_hz
        );
        assert!(
            s_cello.low_band_pct > s_soprano.low_band_pct + 5.0,
            "expected Cello low-band warmth ({:.1}%) > Soprano ({:.1}%)",
            s_cello.low_band_pct,
            s_soprano.low_band_pct
        );

        // 2. Confirm EVERY note (including out-of-range 220 Hz on Soprano & 1400 Hz on Cello!)
        //    preserves exact timing and exact fundamental pitch (never clamped or transposed).
        let windows = [
            (0.18, 0.35, 220.0, 180.0, 270.0),
            (0.78, 0.95, 440.0, 380.0, 520.0),
            (1.38, 1.55, 1400.0, 1200.0, 1650.0),
        ];
        for (t0, t1, expected_hz, lo_hz, hi_hz) in windows {
            let a = (t0 * rate as f64) as usize;
            let b = (t1 * rate as f64) as usize;
            let rms_c = (y_cello[a..b].iter().map(|v| v * v).sum::<f32>() / (b - a) as f32).sqrt();
            let rms_s =
                (y_soprano[a..b].iter().map(|v| v * v).sum::<f32>() / (b - a) as f32).sqrt();
            assert!(
                rms_c > 0.01 && rms_s > 0.01,
                "note at {expected_hz} Hz must have audible energy in both Cello ({rms_c}) and Soprano ({rms_s})"
            );
            let f0_c = estimate_f0_autocorr(&y_cello[a..b], rate, lo_hz, hi_hz);
            let f0_s = estimate_f0_autocorr(&y_soprano[a..b], rate, lo_hz, hi_hz);
            let cents_c = (1200.0 * (f0_c / expected_hz).log2()).abs();
            let cents_s = (1200.0 * (f0_s / expected_hz).log2()).abs();
            assert!(
                cents_c < 25.0 && cents_s < 25.0,
                "pitch at {expected_hz} Hz drifted! cello={f0_c:.1} Hz ({cents_c:.1}c), soprano={f0_s:.1} Hz ({cents_s:.1}c)"
            );
        }
    }

    #[test]
    fn shape_prompt_end_to_end_synthesizes_from_cues_plus_capture_without_original_samples() {
        use crate::{capture, studio_catalog};
        let rate = 48_000_u32;
        let sources = studio_catalog::source_catalog();
        let mics = studio_catalog::mic_catalog();
        let surfaces = studio_catalog::surface_catalog();

        let cello_idx = sources
            .iter()
            .position(|s| s.name == "Cello")
            .expect("Cello present in source catalog");
        let soprano_idx = sources
            .iter()
            .position(|s| s.name == "Female Soprano Voice")
            .expect("Female Soprano Voice present in source catalog");
        let mkh_idx = mics
            .iter()
            .position(|m| m.model.contains("MKH 50"))
            .unwrap_or(1);

        // Fixed Performance shape (no original WAV passed to synthesis or capture)
        let perf = Performance {
            rate,
            samples: rate as usize,
            hop_s: 0.005,
            notes: vec![Note {
                string_id: None,
                re_picks: None,
                start: 0.08,
                end: 0.72,
                hz: vec![220.0; 129],
                level_steps: vec![0.40; 129],
                _accent: None,
                shape: Shape::default(),
            }],
            frame_evidence: vec![],
            voice_track: None,
        };

        let render_prompt = |rig: &studio_catalog::StudioRig| -> Vec<f32> {
            let dry = perf
                .synthesize_dry_for_source(&sources[rig.source_index])
                .expect("shape-guided dry synthesis");
            capture::render_studio_rig(&dry, rate, rig, &sources, &mics, &surfaces)
        };

        let base_rig = studio_catalog::StudioRig {
            source_index: cello_idx,
            ..Default::default()
        };
        let out_base = render_prompt(&base_rig);

        // 1. Changing Source updates prompt output
        let mut src_rig = base_rig.clone();
        src_rig.source_index = soprano_idx;
        assert_ne!(
            out_base,
            render_prompt(&src_rig),
            "Source change must update signal"
        );

        // 2. Changing Mic updates prompt output
        let mut mic_rig = base_rig.clone();
        mic_rig.mics[0].catalog_index = mkh_idx;
        assert_ne!(
            out_base,
            render_prompt(&mic_rig),
            "Mic change must update signal"
        );

        // 3. Changing Materials updates prompt output
        let mut mat_rig = base_rig.clone();
        mat_rig.surface_faces[0] = 28; // Sheet steel
        assert_ne!(
            out_base,
            render_prompt(&mat_rig),
            "Material change must update signal"
        );

        // 4. Changing Room dimensions updates prompt output
        let mut room_rig = base_rig.clone();
        room_rig.dimensions_m = [8.0, 7.0, 4.0];
        assert_ne!(
            out_base,
            render_prompt(&room_rig),
            "Room change must update signal"
        );

        // 5. Display-only unit & overlay changes leave prompt output bit-identical
        let mut unit_rig = base_rig.clone();
        unit_rig.unit = studio_catalog::Unit::Centimetres;
        unit_rig.show_patterns = !base_rig.show_patterns;
        assert_eq!(
            out_base,
            render_prompt(&unit_rig),
            "Display-only changes must keep audio bit-identical"
        );
    }

    #[test]
    fn source_physics_constrains_voicing_without_overriding_bends_atypical_decay_or_uncertainty() {
        let sources = source_catalog();
        let piano = sources
            .iter()
            .find(|s| s.name == "Concert Grand Piano (Lid Open)")
            .expect("Concert Grand Piano (Lid Open) present");
        let bass = sources
            .iter()
            .find(|s| s.name == "Bass Guitar (4-String)")
            .expect("Bass Guitar (4-String) present");
        let soprano = sources
            .iter()
            .find(|s| s.name == "Female Soprano Voice")
            .expect("Female Soprano Voice present");
        let percussion = sources
            .iter()
            .find(|s| {
                s.regen_model.family_kind == crate::studio_catalog::SourceRegenKind::Percussion
            })
            .expect("Percussion source present");

        // Confirm physics constraint metadata is consistent & non-empty across families
        assert_eq!(
            bass.regen_model
                .family_kind
                .physics_constraint()
                .harmonic_ceiling_hz,
            Some(3800.0)
        );
        assert!(
            soprano
                .regen_model
                .family_kind
                .physics_constraint()
                .breath_texture_amount
                > 0.0
        );

        let rate = 48_000_u32;
        let hop_s = 0.005_f64;
        let dur = 1.0_f64;
        let frames = (dur / hop_s).round() as usize + 1;

        // Note 0 (0.05..1.05 s): atypical continuous +3 semitone bend (220 Hz -> 261.63 Hz)
        // AND atypical crescendo / swelling sustain envelope (0.12 -> 0.48),
        // followed by 0.65 s of uncertain/silent span (1.15..1.80 s) with NO supported note.
        let hz: Vec<f64> = (0..frames)
            .map(|i| {
                let u = i as f64 / (frames - 1) as f64;
                220.0 * 2.0_f64.powf(3.0 * u / 12.0)
            })
            .collect();
        let level_steps: Vec<f64> = (0..frames)
            .map(|i| {
                let u = i as f64 / (frames - 1) as f64;
                0.12 + 0.36 * u
            })
            .collect();

        let total_samples = (rate as usize) * 2;
        let total_ev_frames = (2.0 / hop_s).round() as usize;
        let frame_evidence: Vec<FrameEvidence> = (0..total_ev_frames)
            .map(|i| {
                let t = i as f64 * hop_s;
                let status = if (0.05..=1.05).contains(&t) {
                    EvidenceStatus::Supported
                } else if (1.20..=1.65).contains(&t) {
                    EvidenceStatus::Uncertain
                } else {
                    EvidenceStatus::Silence
                };
                FrameEvidence {
                    time_s: t,
                    level_rms: if status == EvidenceStatus::Supported {
                        0.25
                    } else {
                        0.01
                    },
                    status,
                    selected_hz: if status == EvidenceStatus::Supported {
                        Some(220.0)
                    } else {
                        None
                    },
                    tonal_fraction: if status == EvidenceStatus::Supported {
                        0.88
                    } else {
                        0.15
                    },
                    hypotheses: vec![],
                }
            })
            .collect();

        let perf = Performance {
            rate,
            samples: total_samples,
            hop_s,
            notes: vec![Note {
                string_id: None,
                re_picks: None,
                start: 0.05,
                end: 1.05,
                hz,
                level_steps,
                _accent: None,
                shape: Shape::default(),
            }],
            frame_evidence,
            voice_track: None,
        };

        let y_piano = perf.synthesize_dry_for_source(piano).expect("piano render");
        let y_bass = perf.synthesize_dry_for_source(bass).expect("bass render");
        let y_soprano = perf
            .synthesize_dry_for_source(soprano)
            .expect("soprano render");
        let y_perc = perf
            .synthesize_dry_for_source(percussion)
            .expect("percussion render");

        // 1. Implausible-band constraint: Bass (3.8 kHz lowpass) suppresses high-band energy vs Soprano
        let s_bass = measure_spectral_summary(&y_bass, rate);
        let s_soprano = measure_spectral_summary(&y_soprano, rate);
        assert!(
            s_bass.high_band_pct < s_soprano.high_band_pct,
            "Bass should suppress high-band energy ({:.2}%) vs Soprano ({:.2}%)",
            s_bass.high_band_pct,
            s_soprano.high_band_pct
        );

        // 2. Cue precedence over textbook physics: Acoustic Piano STILL follows the +3 st cue bend!
        let f0_start = estimate_f0_autocorr(
            &y_piano[(0.12 * rate as f64) as usize..(0.24 * rate as f64) as usize],
            rate,
            180.0,
            320.0,
        );
        let f0_end = estimate_f0_autocorr(
            &y_piano[(0.84 * rate as f64) as usize..(0.96 * rate as f64) as usize],
            rate,
            180.0,
            320.0,
        );
        let bend_cents = 1200.0 * (f0_end / f0_start).log2();
        assert!(
            bend_cents > 160.0 && bend_cents < 320.0,
            "Piano must still follow cue bend instead of snapping to equal temperament (got {bend_cents:.1}c: {f0_start:.1} -> {f0_end:.1} Hz)"
        );

        // 3. Atypical swelling sustain on Percussion still follows cue envelope growth rather than dying immediately
        let rms_window = |buf: &[f32], t0: f64, t1: f64| -> f32 {
            let a = (t0 * rate as f64) as usize;
            let b = (t1 * rate as f64) as usize;
            (buf[a..b].iter().map(|v| v * v).sum::<f32>() / (b - a) as f32).sqrt()
        };
        let perc_early = rms_window(&y_perc, 0.12, 0.25);
        let perc_late = rms_window(&y_perc, 0.78, 0.92);
        assert!(
            perc_late > perc_early * 0.85 && perc_late > 0.02,
            "Percussion must respect atypical swelling cue sustain (early={perc_early:.4}, late={perc_late:.4})"
        );

        // 4. Uncertain & silent spans NEVER invent synthetic notes across any source model
        let u0 = (1.25 * rate as f64) as usize;
        let u1 = (1.60 * rate as f64) as usize;
        for (label, buf) in [
            ("piano", &y_piano),
            ("bass", &y_bass),
            ("soprano", &y_soprano),
            ("percussion", &y_perc),
        ] {
            let peak = buf[u0..u1].iter().fold(0.0_f32, |m, &v| m.max(v.abs()));
            assert!(
                peak < 1e-4,
                "{label} must not invent tones during uncertain/unsupported frames (peak={peak})"
            );
        }
    }

    #[test]
    fn ddsp_voicing_character_path_and_bend_preserving_straightening() {
        let sources = source_catalog();
        let violin = sources
            .iter()
            .find(|s| s.name.contains("Violin"))
            .unwrap_or(&sources[1]);
        let rate = 48_000_u32;
        let hop_s = 0.005_f64;
        let frames = 121_usize;
        // Note 0: wobbly steady pitch around 440 Hz (+/- 20 cents jitter)
        let wobbly_hz: Vec<f64> = (0..frames)
            .map(|i| 440.0 * if i.is_multiple_of(2) { 1.012 } else { 0.988 })
            .collect();
        // Note 1: intentional +3 semitone bend (330 -> 392.4 Hz)
        let bend_hz: Vec<f64> = (0..frames)
            .map(|i| 330.0 * 2.0_f64.powf(3.0 * (i as f64 / (frames - 1) as f64) / 12.0))
            .collect();
        let perf = Performance {
            rate,
            samples: (rate as usize) * 2,
            hop_s,
            notes: vec![
                Note {
                    string_id: None,
                    re_picks: None,
                    start: 0.05,
                    end: 0.65,
                    hz: wobbly_hz.clone(),
                    level_steps: vec![0.35; frames],
                    _accent: None,
                    shape: Shape::default(),
                },
                Note {
                    string_id: None,
                    re_picks: None,
                    start: 0.95,
                    end: 1.55,
                    hz: bend_hz.clone(),
                    level_steps: vec![0.35; frames],
                    _accent: None,
                    shape: Shape::default(),
                },
            ],
            frame_evidence: vec![],
            voice_track: None,
        };

        // 1. Character targets produce distinct waveforms (Natural vs Analog vs Digital)
        let y_nat = perf
            .synthesize_dry_for_source_with_voicing(
                violin,
                &VoicingControls {
                    character_target: CharacterTarget::Natural,
                    ..VoicingControls::default()
                },
            )
            .unwrap();
        let y_ana = perf
            .synthesize_dry_for_source_with_voicing(
                violin,
                &VoicingControls {
                    character_target: CharacterTarget::Analog,
                    ..VoicingControls::default()
                },
            )
            .unwrap();
        let y_dig = perf
            .synthesize_dry_for_source_with_voicing(
                violin,
                &VoicingControls {
                    character_target: CharacterTarget::Digital,
                    ..VoicingControls::default()
                },
            )
            .unwrap();
        assert_ne!(y_nat, y_ana);
        assert_ne!(y_ana, y_dig);
        assert_ne!(y_nat, y_dig);

        // 2. Mild stabilization reduces steady-note wobble while preserving intentional +3 st bend!
        let stab_wobble = stabilize_note_pitch_mild(&wobbly_hz, StraightenMode::Moderate, true);
        let raw_std =
            (wobbly_hz.iter().map(|&f| (f - 440.0).powi(2)).sum::<f64>() / frames as f64).sqrt();
        let stab_std = (stab_wobble
            .iter()
            .map(|&f| (f - 440.0).powi(2))
            .sum::<f64>()
            / frames as f64)
            .sqrt();
        assert!(
            stab_std < raw_std * 0.5,
            "stabilization must reduce steady-note wobble ({stab_std:.2} vs {raw_std:.2})"
        );

        let stab_bend = stabilize_note_pitch_mild(&bend_hz, StraightenMode::Moderate, true);
        let bend_span_st = 12.0 * (stab_bend[frames - 1] / stab_bend[0]).log2();
        assert!(
            (bend_span_st - 3.0).abs() < 0.15,
            "intentional bend must be preserved under bend-preserving straightening (got {bend_span_st:.2} st)"
        );
    }

    #[test]
    fn controlled_single_string_pure_bend_vs_additive_repick_and_polyphony() {
        let rate = 48_000_u32;
        let hop_s = 0.005_f64;
        let frames = 161; // 0.80 s
        let bend_hz: Vec<f64> = (0..frames)
            .map(|i| 220.0 * 2.0_f64.powf(2.0 * (i as f64 / (frames - 1) as f64) / 12.0))
            .collect();

        let pure_bend = Performance {
            rate,
            samples: rate as usize,
            hop_s,
            notes: vec![Note {
                string_id: Some(0),
                re_picks: None,
                start: 0.10,
                end: 0.90,
                hz: bend_hz.clone(),
                level_steps: vec![0.18; frames],
                _accent: None,
                shape: Shape::default(),
            }],
            frame_evidence: vec![],
            voice_track: None,
        };
        let repicked_bend = Performance {
            rate,
            samples: rate as usize,
            hop_s,
            notes: vec![Note {
                string_id: Some(0),
                re_picks: Some(vec![Strike {
                    offset_s: 0.30,
                    strength: 0.55,
                }]),
                start: 0.10,
                end: 0.90,
                hz: bend_hz,
                level_steps: vec![0.18; frames],
                _accent: None,
                shape: Shape::default(),
            }],
            frame_evidence: vec![],
            voice_track: None,
        };

        let y_bend = pure_bend.synthesize_dry().unwrap();
        let y_repick = repicked_bend.synthesize_dry().unwrap();
        let strike_sample = ((0.10 + 0.30) * f64::from(rate)).round() as usize; // 19200
        assert_eq!(y_bend[..=strike_sample], y_repick[..=strike_sample]);
        assert!(y_bend[..4800].iter().all(|&v| v == 0.0));
        assert!(y_bend[43200..].iter().all(|&v| v == 0.0));
        let e_bend: f64 = y_bend[strike_sample + 1..strike_sample + 4800]
            .iter()
            .map(|&v| f64::from(v) * f64::from(v))
            .sum();
        let e_repick: f64 = y_repick[strike_sample + 1..strike_sample + 4800]
            .iter()
            .map(|&v| f64::from(v) * f64::from(v))
            .sum();
        assert!(e_repick > e_bend * 1.15);

        // Basic polyphony: different string_ids render independently and sum linearly.
        let note_s0 = Note {
            string_id: Some(0),
            re_picks: None,
            start: 0.10,
            end: 0.60,
            hz: vec![220.0; 101],
            level_steps: vec![0.14; 101],
            _accent: None,
            shape: Shape::default(),
        };
        let note_s1 = Note {
            string_id: Some(1),
            re_picks: None,
            start: 0.25,
            end: 0.75,
            hz: vec![329.63; 101],
            level_steps: vec![0.14; 101],
            _accent: None,
            shape: Shape::default(),
        };
        let p0 = Performance {
            rate,
            samples: rate as usize,
            hop_s,
            notes: vec![note_s0.clone()],
            frame_evidence: vec![],
            voice_track: None,
        }
        .synthesize_dry()
        .unwrap();
        let p1 = Performance {
            rate,
            samples: rate as usize,
            hop_s,
            notes: vec![note_s1.clone()],
            frame_evidence: vec![],
            voice_track: None,
        }
        .synthesize_dry()
        .unwrap();
        let poly = Performance {
            rate,
            samples: rate as usize,
            hop_s,
            notes: vec![note_s0.clone(), note_s1],
            frame_evidence: vec![],
            voice_track: None,
        }
        .synthesize_dry()
        .unwrap();
        for i in 0..poly.len() {
            assert!((poly[i] - (p0[i] + p1[i])).abs() < 1e-6);
        }

        // Shared string_id carries persistent vibration state across sequential notes without reset.
        let shared_second = Note {
            string_id: Some(0),
            re_picks: None,
            start: 0.60,
            end: 0.90,
            hz: vec![246.94; 61],
            level_steps: vec![0.14; 61],
            _accent: None,
            shape: Shape::default(),
        };
        let shared_out = Performance {
            rate,
            samples: rate as usize,
            hop_s,
            notes: vec![note_s0, shared_second.clone()],
            frame_evidence: vec![],
            voice_track: None,
        }
        .synthesize_dry()
        .unwrap();
        let fresh_second_out = Performance {
            rate,
            samples: rate as usize,
            hop_s,
            notes: vec![shared_second],
            frame_evidence: vec![],
            voice_track: None,
        }
        .synthesize_dry()
        .unwrap();
        assert_ne!(shared_out[28_800..33_600], fresh_second_out[28_800..33_600]);

        // Optional simple body resonance produces finite colored dry output.
        let body_out =
            pure_bend
                .synthesize_dry_with_body_resonance(
                    &crate::string_state::BodyResonanceConfig::default(),
                )
                .unwrap();
        assert_eq!(body_out.len(), y_bend.len());
        assert!(body_out.iter().all(|v| v.is_finite()));
        assert_ne!(body_out, y_bend);
    }

    #[test]
    fn procedural_noise_is_centered_deterministic_and_finite() {
        let mut s1 = 0x51a7_9911_u64;
        let mut s2 = 0x51a7_9911_u64;
        let n = 100_000_usize;
        let mut pos = 0usize;
        let mut neg = 0usize;
        let mut sum = 0.0_f64;
        for _ in 0..n {
            let a = next_centered_white_noise(&mut s1);
            let b = next_centered_white_noise(&mut s2);
            assert_eq!(a, b, "noise generator must be deterministic for same seed");
            assert!(
                a.is_finite() && (-1.0..=1.0).contains(&a),
                "out of bounds: {a}"
            );
            if a > 0.0 {
                pos += 1;
            } else if a < 0.0 {
                neg += 1;
            }
            sum += a;
        }
        let mean = sum / n as f64;
        assert!(
            pos > 45_000 && neg > 45_000,
            "expected both polarities, pos={pos} neg={neg}"
        );
        assert!(
            mean.abs() < 0.015,
            "expected zero-centered mean, got {mean}"
        );
    }

    #[test]
    fn f12_bowed_low_viola_and_cello_preserve_raw_pitch_without_octave_folding() {
        let rate = 48_000_u32;
        let sources = crate::studio_catalog::load_source_catalog_from_disk_or_embedded();
        let viola = sources
            .iter()
            .find(|s| s.name == "Viola")
            .expect("Viola in source catalog");
        let cello = sources
            .iter()
            .find(|s| s.name == "Cello")
            .expect("Cello in source catalog");
        assert_eq!(
            source_analysis_capability(viola),
            SourceAnalysisCapability::BowedLowWidePitched
        );
        assert_eq!(
            source_analysis_capability(cello),
            SourceAnalysisCapability::BowedLowWidePitched
        );

        // 4 viola notes across 220 / 440 / 660 / 880 Hz (plus cello 65.41 Hz below)
        let expected_hz = [220.0_f64, 440.0, 660.0, 880.0];
        let mut sig = vec![0.0_f32; rate as usize * 3];
        for (idx, &hz) in expected_hz.iter().enumerate() {
            let start = ((0.15 + idx as f64 * 0.65) * f64::from(rate)) as usize;
            let end = start + (0.45 * f64::from(rate)) as usize;
            for (k, sample) in sig[start..end].iter_mut().enumerate() {
                let lt = k as f64 / f64::from(rate);
                let env = (lt / 0.02).min(1.0);
                *sample += (0.30
                    * env
                    * ((TAU * hz * lt).sin()
                        + 0.45 * (TAU * 2.0 * hz * lt).sin()
                        + 0.20 * (TAU * 3.0 * hz * lt).sin())) as f32;
            }
        }
        let (perf, _label) = analyze_for_source(&sig, rate, viola).expect("viola analysis");
        assert_eq!(
            perf.notes.len(),
            4,
            "expected all 4 viola notes (220/440/660/880 Hz), got {}",
            perf.notes.len()
        );
        for (note, &exp_hz) in perf.notes.iter().zip(expected_hz.iter()) {
            let mut hzs = note.hz.clone();
            hzs.sort_by(|a, b| a.total_cmp(b));
            let med = hzs[hzs.len() / 2];
            let cents = 1200.0 * (med / exp_hz).log2().abs();
            assert!(
                cents < 25.0,
                "viola note expected {exp_hz} Hz, got {med:.2} Hz ({cents:.1} cents)"
            );
        }

        // Verify cello C2 (65.41 Hz) also resolves accurately through BowedLowWidePitched
        let mut cello_sig = vec![0.0_f32; rate as usize];
        let start = (0.10 * f64::from(rate)) as usize;
        let end = (0.80 * f64::from(rate)) as usize;
        for (k, sample) in cello_sig[start..end].iter_mut().enumerate() {
            let lt = k as f64 / f64::from(rate);
            *sample = (0.35 * ((TAU * 65.41 * lt).sin() + 0.4 * (TAU * 130.82 * lt).sin())) as f32;
        }
        let (cello_perf, _) = analyze_for_source(&cello_sig, rate, cello).expect("cello C2");
        assert_eq!(cello_perf.notes.len(), 1);
        let mut c_hzs = cello_perf.notes[0].hz.clone();
        c_hzs.sort_by(|a, b| a.total_cmp(b));
        let c_med = c_hzs[c_hzs.len() / 2];
        assert!(
            1200.0 * (c_med / 65.41).log2().abs() < 25.0,
            "cello C2 expected 65.41 Hz, got {c_med:.2} Hz"
        );
    }

    #[test]
    fn f13_percussion_hit_at_frame_zero_matches_shifted_hit() {
        let rate = 48_000_u32;
        let len = rate as usize;
        let mut hit_at_zero = vec![0.0_f32; len];
        let mut hit_shifted = vec![0.0_f32; len];
        let shift = (0.10 * f64::from(rate)) as usize;
        let hit_len = (0.08 * f64::from(rate)) as usize;
        let mut rng = 0x517c_c1b7_2722_0a95_u64;
        for k in 0..hit_len {
            let lt = k as f64 / f64::from(rate);
            let u = next_centered_white_noise(&mut rng);
            let v = (0.45 * (-lt / 0.015).exp() * u) as f32;
            hit_at_zero[k] = v;
            hit_shifted[shift + k] = v;
        }

        let p0 = analyze_unpitched_percussion(&hit_at_zero, rate).expect("frame-0 hit");
        let p1 = analyze_unpitched_percussion(&hit_shifted, rate).expect("100ms shifted hit");
        assert_eq!(p0.samples, len);
        assert_eq!(p1.samples, len);
        assert_eq!(p0.notes.len(), 1, "frame-0 percussion hit must be detected");
        assert_eq!(p1.notes.len(), 1, "shifted percussion hit must be detected");
        assert!(p0.notes[0].start <= 0.005, "start={}", p0.notes[0].start);
        assert!(
            (p1.notes[0].start - 0.10).abs() <= 0.010,
            "shifted start={}",
            p1.notes[0].start
        );
        let dur0 = p0.notes[0].end - p0.notes[0].start;
        let dur1 = p1.notes[0].end - p1.notes[0].start;
        assert!(
            (dur0 - dur1).abs() <= 0.015,
            "frame-0 duration {dur0:.3}s should match shifted duration {dur1:.3}s"
        );
    }

    #[test]
    fn unified_cue_patching_and_note_summarization_roundtrip() {
        let mut perf = Performance {
            rate: 48_000,
            samples: 48_000,
            hop_s: 0.004,
            notes: vec![Note {
                string_id: Some(0),
                re_picks: None,
                start: 0.10,
                end: 0.60,
                hz: vec![220.0, 222.0, 224.0],
                level_steps: vec![0.20, 0.30, 0.25],
                _accent: None,
                shape: Shape::default(),
            }],
            frame_evidence: vec![FrameEvidence {
                time_s: 0.25,
                level_rms: 0.1,
                status: EvidenceStatus::Uncertain,
                selected_hz: Some(222.0),
                tonal_fraction: 0.7,
                hypotheses: vec![],
            }],
            voice_track: None,
        };
        let patch: NoteEditPatch = serde_json::from_value(serde_json::json!({
            "index": 0,
            "gainScale": 1.5,
            "rePicks": [
                { "offset_s": 0.30, "strength": 0.7 },
                { "offset_s": 0.12, "strength": 0.5 },
                { "offset_s": 9.99, "strength": 0.5 }
            ]
        }))
        .unwrap();
        perf.apply_note_patches(&[patch]).unwrap();
        let summaries = perf.summarize_notes();
        assert_eq!(summaries.len(), 1);
        assert!((summaries[0].peak_level - 0.45).abs() < 1e-9);
        assert_eq!(summaries[0].re_picks.len(), 2);
        assert!((summaries[0].re_picks[0].offset_s - 0.12).abs() < 1e-9);
        assert_eq!(summaries[0].uncertain_overlap_count, 1);
        assert_eq!(perf.transition_evidence().len(), 1);
    }

    #[test]
    fn a03_a04_a06_dry_render_instructions_preserve_evidence_and_reject_solo_voice_repick() {
        let sources = crate::studio_catalog::source_catalog();
        let voice_src = sources
            .iter()
            .find(|s| source_analysis_capability(s) == SourceAnalysisCapability::SoloVoice)
            .expect("solo voice source in catalog");
        let rate = 48_000_u32;
        let sig: Vec<f32> = (0..(rate as usize / 2))
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                let ph = TAU * 220.0 * t;
                (0.25 * (ph.sin() + 0.4 * (2.0 * ph).sin() + 0.2 * (3.0 * ph).sin())) as f32
            })
            .collect();
        let (perf, _) = analyze_for_source(&sig, rate, voice_src).expect("analyze voice");
        let ev_hash = perf.evidence_sha256().unwrap();

        let mut instr = DryRenderInstructions::new(ev_hash.clone());
        // Reject unsupported re-pick on SoloVoice with explicit capability error.
        let bad_repick = NoteEditPatch {
            index: 0,
            repick: Some(RepickPatch {
                offset_s: 0.05,
                strength: 0.7,
            }),
            ..Default::default()
        };
        assert!(instr.upsert_patch(&perf, bad_repick).is_err());

        // Supported level_scale updates render output without mutating measured Performance.
        instr
            .upsert_patch(
                &perf,
                NoteEditPatch {
                    index: 0,
                    level_scale: Some(0.25),
                    ..Default::default()
                },
            )
            .expect("valid voice level_scale patch");
        let base_out = perf
            .synthesize_dry_with_instructions(voice_src, &VoicingControls::default(), None, None)
            .unwrap();
        let edited_out = perf
            .synthesize_dry_with_instructions(
                voice_src,
                &VoicingControls::default(),
                Some(&instr),
                None,
            )
            .unwrap();
        assert_ne!(base_out, edited_out);
        assert_eq!(perf.evidence_sha256().unwrap(), ev_hash);

        // Cross-check outer Performance vs inner VoiceTrack rate/duration/hop (A06).
        let mut mismatched = perf.clone();
        mismatched.samples += 100;
        assert!(mismatched.validate_source_free_packet().is_err());
    }

    #[test]
    fn semitone_legato_pulloff_splits_without_breaking_continuous_slide() {
        let rate = 48_000_u32;
        let total = rate as usize;
        // 1. Two legato 1-semitone fretted notes (G4 392.0 Hz -> F#4 369.99 Hz, pull-off with lower amplitude)
        let mut pulloff = vec![0.0_f32; total];
        let mut phase = 0.0_f64;
        for (idx, slot) in pulloff.iter_mut().enumerate() {
            let t = idx as f64 / f64::from(rate);
            if (0.10..0.55).contains(&t) {
                let (hz, amp) = if t < 0.315 {
                    (392.00, 0.26)
                } else if t < 0.325 {
                    let frac = (t - 0.315) / 0.010;
                    (392.00 + frac * (369.99 - 392.00), 0.22)
                } else {
                    (369.99, 0.19)
                };
                phase += TAU * hz / f64::from(rate);
                *slot = (amp
                    * (phase.sin() + 0.45 * (2.0 * phase).sin() + 0.22 * (3.0 * phase).sin()))
                    as f32;
            }
        }
        let perf_legato = analyze_guitar(&pulloff, rate).expect("analyze semitone pulloff");
        assert_eq!(
            perf_legato.notes.len(),
            2,
            "1-semitone legato pull-off should segment into 2 notes, got {:?}",
            perf_legato
                .notes
                .iter()
                .map(|n| (n.start, n.end, dsp::median(&n.hz)))
                .collect::<Vec<_>>()
        );

        // 2. Smooth continuous 2-semitone slide over 0.45 s must stay 1 continuous note
        let mut slide = vec![0.0_f32; total];
        phase = 0.0;
        for (idx, slot) in slide.iter_mut().enumerate() {
            let t = idx as f64 / f64::from(rate);
            if (0.10..0.55).contains(&t) {
                let frac = (t - 0.10) / 0.45;
                let hz = 329.63 * 2.0_f64.powf(2.0 * frac / 12.0);
                phase += TAU * hz / f64::from(rate);
                *slot = (0.24
                    * (phase.sin() + 0.45 * (2.0 * phase).sin() + 0.22 * (3.0 * phase).sin()))
                    as f32;
            }
        }
        let perf_slide = analyze_guitar(&slide, rate).expect("analyze continuous slide");
        assert_eq!(
            perf_slide.notes.len(),
            1,
            "Continuous 2-semitone slide must remain 1 note, got {}",
            perf_slide.notes.len()
        );
    }

    #[test]
    fn all_138_sources_map_without_guitar_defaulting_and_separate_acoustic_passbands() {
        let sources = crate::studio_catalog::source_catalog();
        assert_eq!(sources.len(), 138);
        assert_eq!(
            crate::studio_catalog::default_unspecified_source_index(&sources),
            0
        );
        assert_eq!(
            sources[0].id,
            crate::studio_catalog::DEFAULT_UNSPECIFIED_SOURCE_ID
        );

        let mut counts = std::collections::BTreeMap::<String, usize>::new();
        for src in &sources {
            let desc = describe_source_capability(src);
            *counts.entry(desc.capability_id.clone()).or_insert(0) += 1;

            // Every entry routed to GuitarPitched must genuinely be a guitar or guitar amp/cabinet.
            if desc.capability == SourceAnalysisCapability::GuitarPitched {
                assert!(
                    src.id.contains("guitar"),
                    "Non-guitar entry '{}' ({}) must not route through GuitarPitched",
                    src.name,
                    src.id
                );
            }

            // Acoustic passbands (cabinets, unpitched percussion, whisper air bands) must NEVER
            // be mislabeled as musical fundamental pitch compasses.
            match desc.range_semantics {
                CatalogRangeSemantics::CabinetChainPassband
                | CatalogRangeSemantics::BroadbandPercussionBandwidth
                | CatalogRangeSemantics::WhisperTurbulenceBandwidth
                | CatalogRangeSemantics::EnsembleCompositeCompass
                | CatalogRangeSemantics::Unspecified => {
                    assert!(
                        desc.published_fundamental_range_hz.is_none(),
                        "Entry '{}' ({:?}) must not expose non-fundamental range as published_fundamental_range_hz",
                        src.id,
                        desc.range_semantics
                    );
                }
                CatalogRangeSemantics::MusicalFundamentalCompass => {
                    assert!(
                        desc.published_fundamental_range_hz.is_some(),
                        "Pitched musical entry '{}' must retain its published_fundamental_range_hz",
                        src.id
                    );
                }
            }
        }

        // Exact 138-entry distribution across all 15 capability classes.
        assert_eq!(
            counts.get("neutral_single_source_pitched_32_2200hz_hp24hz"),
            Some(&1)
        );
        assert_eq!(
            counts.get("pitched_guitar_analyzer_75_1400hz_hp65hz"),
            Some(&17)
        );
        assert_eq!(
            counts.get("plucked_extended_pitched_30_3200hz_hp24hz"),
            Some(&11)
        );
        assert_eq!(counts.get("low_register_bass_28_420hz_hp22hz"), Some(&7));
        assert_eq!(counts.get("bowed_low_wide_36_1600hz_hp28hz"), Some(&5));
        assert_eq!(counts.get("bowed_high_pitched_125_3200hz_hp95hz"), Some(&5));
        assert_eq!(
            counts.get("woodwind_flute_pitched_120_4200hz_hp95hz"),
            Some(&10)
        );
        assert_eq!(
            counts.get("woodwind_reed_pitched_28_1800hz_hp22hz"),
            Some(&11)
        );
        assert_eq!(counts.get("brass_pitched_28_1600hz_hp22hz"), Some(&13));
        assert_eq!(
            counts.get("keyboard_struck_pitched_27_5_4200hz_hp22hz"),
            Some(&6)
        );
        assert_eq!(
            counts.get("keyboard_sustained_pitched_32_4200hz_hp25hz"),
            Some(&5)
        );
        assert_eq!(
            counts.get("pitched_percussion_modal_55_4200hz_hp42hz"),
            Some(&6)
        );
        assert_eq!(
            counts.get("solo_voice_60_1100hz_harmonic_stochastic"),
            Some(&18)
        );
        assert_eq!(counts.get("unpitched_percussion_transient_hits"), Some(&18));
        assert_eq!(counts.get("unsupported_source_capability"), Some(&5));
    }

    #[test]
    fn non_guitar_extreme_registers_tuba_piccolo_and_vibraphone_track_without_clipping() {
        let rate = 48_000_u32;
        let sources = crate::studio_catalog::source_catalog();
        let cases = [
            ("winds___brass_bbb_tuba", 36.71_f64),
            ("winds___woodwinds_piccolo", 2637.02_f64),
            ("percussion_vibraphone", 587.33_f64),
            ("strings___bowed_violin__solo_", 1975.53_f64),
            ("winds___woodwinds_contrabassoon", 32.70_f64),
        ];
        for (id, exp_hz) in cases {
            let src = sources
                .iter()
                .find(|s| s.id == id)
                .unwrap_or_else(|| panic!("missing {id}"));
            let mut sig = vec![0.0_f32; rate as usize];
            let s = (0.12 * f64::from(rate)) as usize;
            let e = (0.72 * f64::from(rate)) as usize;
            for (k, slot) in sig[s..e].iter_mut().enumerate() {
                let lt = k as f64 / f64::from(rate);
                let env = (lt / 0.015).min(1.0) * ((0.60 - lt) / 0.03).clamp(0.0, 1.0);
                *slot = (0.28
                    * env
                    * ((TAU * exp_hz * lt).sin()
                        + 0.45 * (TAU * 2.0 * exp_hz * lt).sin()
                        + 0.20 * (TAU * 3.0 * exp_hz * lt).sin())) as f32;
            }
            let (perf, _) = analyze_for_source(&sig, rate, src)
                .unwrap_or_else(|err| panic!("analyze {id} at {exp_hz} Hz: {err}"));
            perf.validate_source_free_packet().unwrap();
            assert_eq!(perf.notes.len(), 1, "{id} should extract 1 note");
            let med = dsp::median(&perf.notes[0].hz);
            let cents = cents_diff(med, exp_hz).abs();
            assert!(
                cents < 25.0,
                "{id} expected {exp_hz} Hz, got {med:.2} Hz ({cents:.1} cents)"
            );
            let dry = perf.synthesize_dry_for_source(src).unwrap();
            assert_eq!(dry.len(), sig.len());
            assert!(dry.iter().any(|&v| v.abs() > 0.01));
        }
    }

    #[test]
    fn section3_wide_window_boundary_recovery_preserves_discontinuity_and_edge_cases() {
        let rate = 48_000_u32;
        let sources = crate::studio_catalog::source_catalog();
        let tuba = crate::studio_catalog::find_source_by_id(&sources, "winds___brass_bbb_tuba")
            .expect("tuba source entry")
            .1;

        let render_brass_tone =
            |buf: &mut [f32],
             s_sec: f64,
             e_sec: f64,
             amp: f64,
             att_s: f64,
             rel_s: f64,
             mut f0_at: Box<dyn FnMut(f64) -> f64>| {
                let s_idx = (s_sec * f64::from(rate)).round() as usize;
                let end_idx = ((e_sec * f64::from(rate)).round() as usize).min(buf.len());
                let dur = (e_sec - s_sec).max(1e-6);
                let mut phase = 0.0_f64;
                for (k, slot) in buf[s_idx..end_idx].iter_mut().enumerate() {
                    let lt = k as f64 / f64::from(rate);
                    let hz = f0_at(lt);
                    phase += TAU * hz / f64::from(rate);
                    let att = if att_s > 0.0 {
                        (lt / att_s).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let rel = if rel_s > 0.0 {
                        ((dur - lt) / rel_s).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let sample = amp
                        * att
                        * rel
                        * (phase.sin()
                            + 0.55 * (2.0 * phase).sin()
                            + 0.30 * (3.0 * phase).sin()
                            + 0.15 * (4.0 * phase).sin());
                    *slot += sample as f32;
                }
            };

        // 1. Low-frequency sustained note (36.71 Hz D1): crisp onset/offset recovery.
        {
            let mut sig = vec![0.0_f32; rate as usize];
            render_brass_tone(
                &mut sig,
                0.150,
                0.800,
                0.28,
                0.015,
                0.020,
                Box::new(|_| 36.71),
            );
            let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
            assert_eq!(perf.notes.len(), 1);
            assert!(
                (perf.notes[0].start - 0.150).abs() <= 0.015,
                "low-register onset error too large: start={}",
                perf.notes[0].start
            );
            assert!(
                (perf.notes[0].end - 0.800).abs() <= 0.015,
                "low-register offset error too large: end={}",
                perf.notes[0].end
            );
            assert!(cents_diff(dsp::median(&perf.notes[0].hz), 36.71).abs() < 20.0);
        }

        // 2. Short silent pause (50 ms) between identical low notes: must NOT bridge across silence.
        {
            let mut sig = vec![0.0_f32; rate as usize];
            render_brass_tone(
                &mut sig,
                0.100,
                0.440,
                0.26,
                0.012,
                0.012,
                Box::new(|_| 36.71),
            );
            render_brass_tone(
                &mut sig,
                0.490,
                0.850,
                0.26,
                0.012,
                0.015,
                Box::new(|_| 36.71),
            );
            let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
            assert_eq!(
                perf.notes.len(),
                2,
                "50 ms silent pause between identical low notes must remain split, got {:?}",
                perf.notes
                    .iter()
                    .map(|n| (n.start, n.end))
                    .collect::<Vec<_>>()
            );
            assert!(
                perf.notes[1].start - perf.notes[0].end >= 0.030,
                "silent gap must not be filled by boundary recovery: n0_end={}, n1_start={}",
                perf.notes[0].end,
                perf.notes[1].start
            );
        }

        // 3. Closely spaced unrelated notes (25 ms gap AND 0 ms legato step): must NOT invent continuity.
        {
            let mut sig = vec![0.0_f32; rate as usize * 2];
            render_brass_tone(
                &mut sig,
                0.100,
                0.450,
                0.26,
                0.012,
                0.012,
                Box::new(|_| 36.71),
            );
            render_brass_tone(
                &mut sig,
                0.475,
                0.825,
                0.26,
                0.012,
                0.012,
                Box::new(|_| 51.91),
            );
            render_brass_tone(
                &mut sig,
                0.980,
                1.330,
                0.26,
                0.012,
                0.005,
                Box::new(|_| 36.71),
            );
            render_brass_tone(
                &mut sig,
                1.330,
                1.700,
                0.28,
                0.008,
                0.015,
                Box::new(|_| 55.00),
            );
            let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
            assert_eq!(
                perf.notes.len(),
                4,
                "closely spaced and legato unrelated notes must remain 4 distinct notes, got {:?}",
                perf.notes
                    .iter()
                    .map(|n| (n.start, n.end, dsp::median(&n.hz)))
                    .collect::<Vec<_>>()
            );
            let expected = [36.71, 51.91, 36.71, 55.00];
            for (note, &exp_hz) in perf.notes.iter().zip(&expected) {
                let med = dsp::median(&note.hz);
                assert!(
                    cents_diff(med, exp_hz).abs() < 30.0,
                    "expected {exp_hz} Hz, got {med} Hz"
                );
            }
        }

        // 4. Quiet coherent fundamental (-38 dBFS peak at 41.20 Hz E1).
        {
            let mut sig = vec![0.0_f32; rate as usize];
            render_brass_tone(
                &mut sig,
                0.150,
                0.780,
                0.012,
                0.015,
                0.020,
                Box::new(|_| 41.20),
            );
            let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
            assert_eq!(perf.notes.len(), 1);
            assert!(cents_diff(dsp::median(&perf.notes[0].hz), 41.20).abs() < 25.0);
        }

        // 5. Overlapping release tail (36.71 Hz release overlapping 55.00 Hz attack at 0.500 s).
        {
            let mut sig = vec![0.0_f32; rate as usize];
            render_brass_tone(
                &mut sig,
                0.100,
                0.560,
                0.24,
                0.015,
                0.110,
                Box::new(|_| 36.71),
            );
            render_brass_tone(
                &mut sig,
                0.500,
                0.880,
                0.30,
                0.012,
                0.020,
                Box::new(|_| 55.00),
            );
            let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
            assert_eq!(
                perf.notes.len(),
                2,
                "overlapping release into unrelated attack must segment into 2 notes"
            );
            assert!(cents_diff(dsp::median(&perf.notes[0].hz), 36.71).abs() < 30.0);
            assert!(cents_diff(dsp::median(&perf.notes[1].hz), 55.00).abs() < 30.0);
        }

        // 6. Continuous pitch bend (43.65 Hz F1 -> 48.99 Hz G1 smooth +200 cent glide).
        {
            let mut sig = vec![0.0_f32; rate as usize];
            render_brass_tone(
                &mut sig,
                0.120,
                0.780,
                0.26,
                0.015,
                0.020,
                Box::new(|lt| {
                    let u = ((lt - 0.10) / 0.45).clamp(0.0, 1.0);
                    43.65 * 2.0_f64.powf(u * 200.0 / 1200.0)
                }),
            );
            let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
            assert_eq!(
                perf.notes.len(),
                1,
                "smooth continuous bend must remain 1 note"
            );
            let n = &perf.notes[0];
            let head = dsp::median(&n.hz[..8.min(n.hz.len())]);
            let tail = dsp::median(&n.hz[n.hz.len().saturating_sub(8)..]);
            assert!(
                tail - head > 3.5,
                "continuous bend trajectory must be preserved: head={head}, tail={tail}"
            );
        }

        // 7. Vibrato (58.27 Hz Bb1 with 5.5 Hz +-35 cents modulation).
        {
            let mut sig = vec![0.0_f32; rate as usize];
            render_brass_tone(
                &mut sig,
                0.120,
                0.820,
                0.26,
                0.015,
                0.020,
                Box::new(|lt| 58.27 * 2.0_f64.powf((35.0 * (TAU * 5.5 * lt).sin()) / 1200.0)),
            );
            let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
            assert_eq!(perf.notes.len(), 1);
            let hz = &perf.notes[0].hz;
            assert!(cents_diff(dsp::median(hz), 58.27).abs() < 20.0);
            let min_hz = hz.iter().copied().fold(f64::INFINITY, f64::min);
            let max_hz = hz.iter().copied().fold(0.0_f64, f64::max);
            assert!(
                max_hz - min_hz > 1.2,
                "vibrato excursion must survive: min={min_hz}, max={max_hz}"
            );
        }

        // 8. Unpitched broadband excitation: zero pitched notes invented.
        {
            let mut sig = vec![0.0_f32; rate as usize];
            let mut lcg = 0x9E37_79B9_7F4A_7C15_u64;
            let s_idx = (0.15 * f64::from(rate)) as usize;
            let e_idx = (0.55 * f64::from(rate)) as usize;
            for slot in &mut sig[s_idx..e_idx] {
                lcg = lcg.wrapping_mul(6364136223846793005).wrapping_add(1);
                let white = ((lcg >> 33) as f64 / (u32::MAX >> 1) as f64) - 1.0;
                *slot = (0.18 * white) as f32;
            }
            let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
            assert!(
                perf.notes.is_empty(),
                "unpitched broadband excitation must not invent pitched notes, got {}",
                perf.notes.len()
            );
        }

        // 9. True digital silence: zero notes and all Silence status.
        {
            let sig = vec![0.0_f32; rate as usize];
            let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
            assert!(perf.notes.is_empty());
            assert!(perf
                .frame_evidence
                .iter()
                .all(|fe| fe.status == EvidenceStatus::Silence));
        }
    }

    #[test]
    fn priority3_sustained_bowed_high_subharmonic_and_envelope_regression() {
        let rate = 48_000_u32;
        let fs = f64::from(rate);
        let sources = crate::studio_catalog::source_catalog();
        let violin = sources
            .iter()
            .find(|s| source_analysis_capability(s) == SourceAnalysisCapability::BowedHighPitched)
            .expect("bowed high source");
        let cello = sources
            .iter()
            .find(|s| {
                source_analysis_capability(s) == SourceAnalysisCapability::BowedLowWidePitched
            })
            .expect("bowed low source");

        // 1. High-register bowed violin at 850 Hz with prominent 3rd harmonic (2550 Hz bridge-hill),
        //    5.5 Hz +-24c vibrato, and smooth crescendo -> decrescendo hairpin (0.20..1.40 s).
        //    Must NOT lock onto 170 Hz (F/5), 283 Hz (F/3), 425 Hz (F/2), or 637.5 Hz (3F/4),
        //    must stay a single un-chopped note, and must track the hairpin envelope (> 0.90 corr).
        let mut vln_sig = vec![0.0_f32; rate as usize * 2];
        let s_idx = (0.20 * fs) as usize;
        let e_idx = (1.40 * fs) as usize;
        let mut phase = 0.0_f64;
        for i in 0..(e_idx - s_idx) {
            let lt = i as f64 / fs;
            let u = i as f64 / (e_idx - s_idx) as f64;
            let hairpin = if u < 0.5 {
                0.05 + 0.25 * (u / 0.5)
            } else {
                0.30 - 0.24 * ((u - 0.5) / 0.5)
            };
            let edge =
                (lt / 0.018).min(1.0) * (((e_idx - s_idx - i) as f64) / (0.022 * fs)).min(1.0);
            let hz = 850.0 * 2.0_f64.powf((24.0 * (TAU * 5.5 * lt).sin()) / 1200.0);
            phase += TAU * hz / fs;
            let wave = 0.72 * phase.sin() + 0.45 * (2.0 * phase).sin() + 1.15 * (3.0 * phase).sin();
            vln_sig[s_idx + i] = (hairpin * edge * wave * 0.65) as f32;
        }
        let (vln_perf, _) = analyze_for_source(&vln_sig, rate, violin).unwrap();
        assert_eq!(
            vln_perf.notes.len(),
            1,
            "850 Hz bowed vibrato hairpin must reconstruct as 1 continuous note without subharmonic chopping, got {:?}",
            vln_perf
                .notes
                .iter()
                .map(|n| (n.start, n.end, dsp::median(&n.hz)))
                .collect::<Vec<_>>()
        );
        let med_hz = dsp::median(&vln_perf.notes[0].hz);
        assert!(
            cents_diff(med_hz, 850.0).abs() < 25.0,
            "Expected ~850 Hz fundamental without 1/3, 1/5, or 3/4 subharmonic lock, got {med_hz} Hz"
        );
        let min_vln = vln_perf.notes[0]
            .hz
            .iter()
            .copied()
            .fold(f64::INFINITY, f64::min);
        let max_vln = vln_perf.notes[0].hz.iter().copied().fold(0.0_f64, f64::max);
        assert!(
            max_vln - min_vln > 12.0,
            "Expressive 5.5 Hz vibrato excursion must remain intact: {min_vln:.2}..{max_vln:.2} Hz"
        );
        let vln_dry = vln_perf.synthesize_dry_for_source(violin).unwrap();
        let contour = crate::source_qualification::evaluate_reference_vs_dry_contour(
            &vln_sig,
            &vln_dry,
            rate,
            SourceAnalysisCapability::BowedHighPitched,
        );
        assert!(
            contour.envelope_correlation.unwrap_or(0.0) > 0.92,
            "Sustained bowed hairpin envelope correlation must exceed 0.92 without plucked swell, got {:?}",
            contour.envelope_correlation
        );
        assert!(
            contour.contour_within_50c_rate.unwrap_or(0.0) > 0.95,
            "Sustained bowed 850 Hz dry contour accuracy must exceed 0.95, got {:?}",
            contour.contour_within_50c_rate
        );

        // 2. Quiet -40 dBFS bowed-low D2 (73.42 Hz) cello entrance after 0.35 s of silence:
        //    must be captured cleanly without pre-onset false voicing!
        let mut vc_sig = vec![0.0_f32; rate as usize * 2];
        let cs = (0.35 * fs) as usize;
        let ce = (1.25 * fs) as usize;
        for i in 0..(ce - cs) {
            let lt = i as f64 / fs;
            let edge = (lt / 0.020).min(1.0) * (((ce - cs - i) as f64) / (0.025 * fs)).min(1.0);
            let s = 0.0095
                * edge
                * ((TAU * 73.42 * lt).sin()
                    + 0.65 * (TAU * 146.84 * lt).sin()
                    + 0.40 * (TAU * 220.26 * lt).sin());
            vc_sig[cs + i] = s as f32;
        }
        let (vc_perf, _) = analyze_for_source(&vc_sig, rate, cello).unwrap();
        assert_eq!(vc_perf.notes.len(), 1);
        assert!(
            vc_perf.notes[0].start >= 0.335,
            "Pre-onset guard must prevent pre-attack smear before 0.35s, got start={}",
            vc_perf.notes[0].start
        );
        assert!(cents_diff(dsp::median(&vc_perf.notes[0].hz), 73.42).abs() < 25.0);
    }

    #[test]
    fn priority5_automatic_pitch_placement_invariants_uncertainty_bends_and_manual_authority() {
        let rate = 48_000_u32;
        let sources = crate::studio_catalog::source_catalog();
        let flute = sources
            .iter()
            .find(|s| {
                source_analysis_capability(s) == SourceAnalysisCapability::WoodwindReedPitched
            })
            .expect("woodwind source");

        // Build a synthetic Performance with:
        //   Note 0: C5 (523.25 Hz, Supported frame evidence, clean)
        //   Note 1: E5 slightly flat by -28 cents (~648.68 Hz vs 659.26 Hz, Supported, with +-22c vibrato)
        //   Note 2: G5 (783.99 Hz, Supported, clean)
        //   Note 3: Uncertain low-confidence note (466.16 Hz - 24c, EvidenceStatus::Uncertain frames)
        //   Note 4: Expressive 220-cent upward slide (523.25 Hz -> 594.26 Hz, Supported)
        //   Note 5: Simultaneous chord companion with Note 0 (G4 392.00 Hz, string_id = Some(1))
        let make_hz = |base_hz: f64, frames: usize, vib_cents: f64, slide_cents: f64| -> Vec<f64> {
            (0..frames)
                .map(|i| {
                    let u = i as f64 / (frames.saturating_sub(1).max(1)) as f64;
                    let c = slide_cents * u + vib_cents * (TAU * 5.5 * (i as f64 * 0.01)).sin();
                    base_hz * 2.0_f64.powf(c / 1200.0)
                })
                .collect()
        };
        let make_lvl = |frames: usize| vec![0.18_f64; frames];
        let mut frame_evidence = Vec::new();
        for f_idx in 0..300usize {
            let t = f_idx as f64 * 0.010;
            let (status, tonal_fraction, selected_hz) = if (1.58..=1.92).contains(&t) {
                (EvidenceStatus::Uncertain, 0.28, Some(459.74))
            } else if (0.08..=0.52).contains(&t)
                || (0.58..=1.02).contains(&t)
                || (1.08..=1.52).contains(&t)
                || (1.98..=2.52).contains(&t)
            {
                (EvidenceStatus::Supported, 0.92, Some(523.25))
            } else {
                (EvidenceStatus::Silence, 0.0, None)
            };
            frame_evidence.push(FrameEvidence {
                time_s: t,
                level_rms: if status == EvidenceStatus::Silence {
                    0.0
                } else {
                    0.18
                },
                status,
                selected_hz,
                tonal_fraction,
                hypotheses: Vec::new(),
            });
        }

        let perf = Performance {
            rate,
            samples: rate as usize * 3,
            hop_s: 0.010,
            notes: vec![
                Note {
                    string_id: Some(0),
                    re_picks: None,
                    start: 0.10,
                    end: 0.50,
                    hz: make_hz(523.251, 41, 0.0, 0.0),
                    level_steps: make_lvl(41),
                    _accent: None,
                    shape: Shape::default(),
                },
                Note {
                    string_id: Some(0),
                    re_picks: None,
                    start: 0.60,
                    end: 1.00,
                    hz: make_hz(659.255 * 2.0_f64.powf(-28.0 / 1200.0), 41, 22.0, 0.0),
                    level_steps: make_lvl(41),
                    _accent: None,
                    shape: Shape::default(),
                },
                Note {
                    string_id: Some(0),
                    re_picks: None,
                    start: 1.10,
                    end: 1.50,
                    hz: make_hz(783.991, 41, 0.0, 0.0),
                    level_steps: make_lvl(41),
                    _accent: None,
                    shape: Shape::default(),
                },
                Note {
                    string_id: Some(0),
                    re_picks: None,
                    start: 1.60,
                    end: 1.90,
                    hz: make_hz(466.164 * 2.0_f64.powf(-24.0 / 1200.0), 31, 0.0, 0.0),
                    level_steps: make_lvl(31),
                    _accent: None,
                    shape: Shape::default(),
                },
                Note {
                    string_id: Some(0),
                    re_picks: None,
                    start: 2.00,
                    end: 2.50,
                    hz: make_hz(523.251 * 2.0_f64.powf(-25.0 / 1200.0), 51, 0.0, 220.0),
                    level_steps: make_lvl(51),
                    _accent: None,
                    shape: Shape::default(),
                },
                Note {
                    string_id: Some(1),
                    re_picks: None,
                    start: 0.12,
                    end: 0.48,
                    hz: make_hz(391.995, 37, 0.0, 0.0),
                    level_steps: make_lvl(37),
                    _accent: None,
                    shape: Shape::default(),
                },
            ],
            frame_evidence,
            voice_track: None,
        };

        let ev_sha_before = perf.evidence_sha256().unwrap();
        // Simultaneous chord detection returns the sorted chord group ([0, 5]) and [1] for solo note 1.
        assert_eq!(perf.overlapping_chord_notes(0), vec![0, 5]);
        assert_eq!(perf.overlapping_chord_notes(5), vec![0, 5]);
        assert_eq!(perf.overlapping_chord_notes(1), vec![1]);

        // 1. A0 (`Off`) produces zero contextual shifts and bit-identical dry audio to default VoicingControls.
        let v_a0 = VoicingControls::default();
        assert_eq!(v_a0.pitch_placement_mode, PitchPlacementMode::Off);
        assert_eq!(
            perf.compute_contextual_pitch_shifts_cents(&v_a0, None),
            vec![0.0; 6]
        );
        let dry_default = perf.synthesize_dry_for_source(flute).unwrap();
        let dry_a0 = perf
            .synthesize_dry_with_instructions(flute, &v_a0, None, None)
            .unwrap();
        assert_eq!(dry_default, dry_a0);

        // 2. A1 (`On`) gently pulls Note 1 (-28c flat E5) upward toward E5 (> +10c, <= max_pull),
        //    leaves Uncertain Note 3 at EXACTLY 0.0c, and leaves wide 220c slide Note 4 at EXACTLY 0.0c!
        let v_a1 = VoicingControls {
            pitch_placement_mode: PitchPlacementMode::On,
            ..VoicingControls::default()
        };
        let shifts_a1 = perf.compute_contextual_pitch_shifts_cents(&v_a1, None);
        assert!(
            shifts_a1[1] > 10.0 && shifts_a1[1] <= 35.0,
            "Expected gentle upward contextual pull on -28c E5 in C-major triad context, got {:.2}c",
            shifts_a1[1]
        );
        assert_eq!(
            shifts_a1[3], 0.0,
            "Uncertain low-confidence note must NEVER be shifted by Automatic Pitch Placement"
        );
        assert_eq!(
            shifts_a1[4], 0.0,
            "Expressive >115c slide must NEVER be shifted or flattened by Automatic Pitch Placement"
        );

        // Verify vibrato excursion and Uncertain frame counts remain intact in contextual summary & dry render!
        let sum_a1 = perf.summarize_notes_with_context(&v_a1, None);
        let vib_span_cents = 1200.0 * (sum_a1[1].max_hz / sum_a1[1].min_hz).log2();
        assert!(
            vib_span_cents > 38.0,
            "Expressive +-22c vibrato (~44c peak-to-peak) must remain intact under A1, got {vib_span_cents:.2}c"
        );
        assert!(
            sum_a1[3].uncertain_overlap_count >= 25,
            "Uncertain frame count must remain explicitly preserved, got {}",
            sum_a1[3].uncertain_overlap_count
        );
        let dry_a1 = perf
            .synthesize_dry_with_instructions(flute, &v_a1, None, None)
            .unwrap();
        assert_ne!(dry_a0, dry_a1);
        assert_eq!(perf.evidence_sha256().unwrap(), ev_sha_before);

        // 3. Authoritative manual override (`target_midi = Some(76)` = E5 = 659.255 Hz) wins in BOTH A0 and A1!
        let mut instr = DryRenderInstructions::new(ev_sha_before.clone());
        instr
            .upsert_patch(
                &perf,
                NoteEditPatch {
                    index: 1,
                    target_midi: Some(76),
                    ..Default::default()
                },
            )
            .unwrap();
        let shifts_a1_manual = perf.compute_contextual_pitch_shifts_cents(&v_a1, Some(&instr));
        assert_eq!(
            shifts_a1_manual[1], 0.0,
            "Manual target_midi override must suppress automatic contextual shift completely"
        );
        let sum_a0_manual = perf.summarize_notes_with_context(&v_a0, Some(&instr));
        let sum_a1_manual = perf.summarize_notes_with_context(&v_a1, Some(&instr));
        let med_a0 = sum_a0_manual[1].median_hz;
        let med_a1 = sum_a1_manual[1].median_hz;
        assert!(
            cents_diff(med_a0, 659.255).abs() < 2.5 && (med_a0 - med_a1).abs() < 1e-6,
            "Authoritative target_midi=76 must produce identical E5 center in both A0 ({med_a0:.3} Hz) and A1 ({med_a1:.3} Hz)"
        );

        // 4. Optional Note Consistency aligns repeated pitch-class notes gently without touching Uncertain or bends.
        let mut perf_repeat = perf.clone();
        perf_repeat.notes[2].hz = make_hz(523.251 * 2.0_f64.powf(18.0 / 1200.0), 41, 0.0, 0.0); // repeated C5 +18c sharp
        let v_cons = VoicingControls {
            pitch_placement_mode: PitchPlacementMode::Off,
            pitch_interpretation: PitchInterpretationConfig {
                note_consistency_enabled: true,
                note_consistency_strength: 0.75,
                ..PitchInterpretationConfig::default()
            },
            ..VoicingControls::default()
        };
        let cons_shifts = perf_repeat.compute_contextual_pitch_shifts_cents(&v_cons, None);
        assert!(cons_shifts[0] > 2.0 && cons_shifts[2] < -2.0);
        assert_eq!(cons_shifts[3], 0.0);
        assert_eq!(cons_shifts[4], 0.0);
        assert_eq!(perf.evidence_sha256().unwrap(), ev_sha_before);

        // 5. Complete Note Consistency contract: Chromatic & ManualScale modes, A4=442 Hz reference,
        //    3c deadband, 35c conservative limit, skipped-note diagnostics, and noncumulative evaluation.
        let v_chrom_442 = VoicingControls {
            pitch_placement_mode: PitchPlacementMode::Off,
            pitch_interpretation: PitchInterpretationConfig {
                note_consistency_enabled: true,
                note_consistency_strength: 1.0,
                note_consistency_mode: NoteConsistencyTargetMode::Chromatic,
                reference_a4_hz: 442.0,
                note_consistency_max_cents: 35.0,
                note_consistency_deadband_cents: 3.0,
                ..PitchInterpretationConfig::default()
            },
            ..VoicingControls::default()
        };
        let d_first = perf.evaluate_pitch_interpretation(&v_chrom_442, Some(&instr));
        let d_second = perf.evaluate_pitch_interpretation(&v_chrom_442, Some(&instr));
        assert_eq!(
            d_first, d_second,
            "Repeated interpretation evaluations must be strictly noncumulative"
        );
        assert_eq!(
            d_first.skip_reasons[1].as_deref(),
            Some("manual_pitch_override")
        );
        assert_eq!(
            d_first.skip_reasons[3].as_deref(),
            Some("high_frame_uncertainty")
        );
        assert_eq!(
            d_first.skip_reasons[4].as_deref(),
            Some("preserved_bend_or_slide")
        );
        // Note 0 is 523.251 Hz (0c at A4=440 Hz, -7.8518c at A4=442 Hz); subtracting 3.0c deadband gives +4.8518c!
        assert!(
            (d_first.consistency_shifts_cents[0] - 4.8518).abs() < 0.02,
            "Chromatic A4=442 Hz shift with 3.0c deadband must equal +4.8518c, got {}",
            d_first.consistency_shifts_cents[0]
        );
        // Sub-deadband check (A4=440.5 Hz -> +1.97c < 3.0c deadband -> 0.0c shift with deadband skip reason):
        let mut v_deadband = v_chrom_442.clone();
        v_deadband.pitch_interpretation.reference_a4_hz = 440.5;
        let d_db = perf.evaluate_pitch_interpretation(&v_deadband, Some(&instr));
        assert_eq!(d_db.consistency_shifts_cents[0], 0.0);
        assert_eq!(d_db.skip_reasons[0].as_deref(), Some("within_deadband"));

        // ManualScale mode (C major): F#4 (~369.99 Hz) is 100c away from F4/G4 (> 35c limit), so it abstains!
        let mut perf_fsharp = perf.clone();
        perf_fsharp.notes[0].hz = make_hz(369.994, 41, 0.0, 0.0);
        let v_manual_c_maj = VoicingControls {
            pitch_placement_mode: PitchPlacementMode::Off,
            pitch_interpretation: PitchInterpretationConfig {
                note_consistency_enabled: true,
                note_consistency_strength: 1.0,
                note_consistency_mode: NoteConsistencyTargetMode::ManualScale,
                manual_scale_root_pc: 0,
                manual_scale_mask: 0x0ab5,
                note_consistency_max_cents: 35.0,
                note_consistency_deadband_cents: 3.0,
                ..PitchInterpretationConfig::default()
            },
            ..VoicingControls::default()
        };
        let d_scale = perf_fsharp.evaluate_pitch_interpretation(&v_manual_c_maj, None);
        assert_eq!(
            d_scale.consistency_shifts_cents[0], 0.0,
            "ManualScale must not force deliberate chromatic F#4 across semitones beyond 35c limit"
        );
        assert_eq!(
            d_scale.skip_reasons[0].as_deref(),
            Some("outside_manual_scale_limit")
        );

        // 6. Verify explicit target_midi and target_hz against ACTUAL rendered PCM output frequencies (not just offsets).
        let mut instr_pcm = DryRenderInstructions::new(ev_sha_before.clone());
        instr_pcm
            .upsert_patch(
                &perf,
                NoteEditPatch {
                    index: 1,
                    target_midi: Some(74), // D5 = 587.330 Hz
                    ..Default::default()
                },
            )
            .unwrap();
        instr_pcm
            .upsert_patch(
                &perf,
                NoteEditPatch {
                    index: 2,
                    target_hz: Some(466.164), // A#4 / Bb4 = 466.164 Hz (deliberate out-of-scale target)
                    ..Default::default()
                },
            )
            .unwrap();
        let rendered_pcm = perf
            .synthesize_dry_with_instructions(flute, &v_a1, Some(&instr_pcm), None)
            .unwrap();
        let nfft = 4096_usize;
        let hann = dsp::hann(nfft);
        let mut planner = FftPlanner::<f64>::new();
        let fft = planner.plan_fft_forward(nfft);
        let dominant_fft_hz = |t_start_s: f64| -> f64 {
            let i0 = (t_start_s * 48_000.0) as usize;
            let mut buf: Vec<Complex<f64>> = rendered_pcm[i0..(i0 + nfft)]
                .iter()
                .zip(hann.iter())
                .map(|(&s, &w)| Complex::new(f64::from(s) * w, 0.0))
                .collect();
            fft.process(&mut buf);
            let best_bin = (10..(nfft / 2))
                .max_by(|&a, &b| buf[a].norm().total_cmp(&buf[b].norm()))
                .unwrap();
            best_bin as f64 * 48_000.0 / nfft as f64
        };
        let peak_midi_hz = dominant_fft_hz(0.72);
        let peak_target_hz = dominant_fft_hz(1.22);
        assert!(
            cents_diff(peak_midi_hz, 587.330).abs() < 35.0,
            "Rendered PCM fundamental ({peak_midi_hz:.2} Hz) must honor explicit target_midi=74 (587.33 Hz) under A1"
        );
        assert!(
            cents_diff(peak_target_hz, 466.164).abs() < 35.0,
            "Rendered PCM fundamental ({peak_target_hz:.2} Hz) must honor explicit out-of-scale target_hz=466.164 Hz under A1"
        );
    }
}
