//! Stage 1 & Stage 2 immutable performance cue data model and reversible refinement patch instructions.

use crate::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "pitchOffsetCents"
    )]
    pub pitch_offset_cents: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "targetMidi")]
    pub target_midi: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "targetHz")]
    pub target_hz: Option<f64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "pitchCenterBlend"
    )]
    pub pitch_center_blend: Option<f64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "dampingScale"
    )]
    pub damping_scale: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muted: Option<bool>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "vectorCurves"
    )]
    pub vector_curves: Option<crate::vector_bezier::NoteVectorBezierPatch>,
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
    let exact = 69.0 + 12.0 * (hz.log2() - 440.0_f64.log2());
    let rounded = exact.round().clamp(12.0, 127.0);
    let midi = rounded as u8;
    let target = midi_note_to_hz(midi);
    let cents = 1200.0 * (hz.log2() - target.log2());
    if !cents.is_finite() {
        return None;
    }
    Some((midi, cents))
}

impl NoteEditPatch {
    pub fn resolved_explicit_target_hz(&self) -> Option<f64> {
        self.target_hz
            .filter(|h| h.is_finite() && *h > 0.0)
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
            || self.vector_curves.is_some()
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
        let vector_neutral = self.vector_curves.as_ref().is_none_or(|vc| vc.is_empty());
        lvl_neutral
            && rp_neutral
            && pitch_neutral
            && blend_neutral
            && damp_neutral
            && mute_neutral
            && vector_neutral
    }
}

/// Current serialization schema version for [`DryRenderInstructions`].
pub const DRY_RENDER_INSTRUCTIONS_VERSION: u32 = 1;

/// Versioned, serializable Stage 1/2 rendering instructions layered over immutable evidence.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DryRenderInstructions {
    pub version: u32,
    pub parent_evidence_sha256: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub note_patches: Vec<NoteEditPatch>,
}

/// Trait allowing `DryRenderInstructions` to validate and upsert patches over any performance packet.
pub trait InstructionTarget {
    fn notes(&self) -> &[Note];
    fn rate(&self) -> u32;
    fn has_voice_track(&self) -> bool;
}

impl<T: InstructionTarget + ?Sized> InstructionTarget for std::sync::Arc<T> {
    fn notes(&self) -> &[Note] {
        (**self).notes()
    }
    fn rate(&self) -> u32 {
        (**self).rate()
    }
    fn has_voice_track(&self) -> bool {
        (**self).has_voice_track()
    }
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

    pub fn patch_for_note(&self, note_index: usize) -> Option<&NoteEditPatch> {
        self.note_patches.iter().find(|p| p.index == note_index)
    }

    pub fn remove_patch(&mut self, note_index: usize) -> bool {
        let before = self.note_patches.len();
        self.note_patches.retain(|p| p.index != note_index);
        self.note_patches.len() != before
    }

    pub fn instructions_sha256(&self) -> Result<String> {
        let bytes = serde_json::to_vec(self)?;
        Ok(crate::digest::sha256(&bytes))
    }

    pub fn validate_for<T: InstructionTarget>(
        &self,
        perf: &T,
        expected_evidence_sha: Option<&str>,
    ) -> Result<()> {
        self.validate_against_notes(
            perf.notes(),
            perf.rate(),
            perf.has_voice_track(),
            expected_evidence_sha,
        )
    }

    pub fn upsert_patch<T: InstructionTarget>(
        &mut self,
        perf: &T,
        patch: NoteEditPatch,
    ) -> Result<()> {
        self.upsert_patch_against_notes(perf.notes(), perf.rate(), perf.has_voice_track(), patch)
    }

    pub fn validate_against_notes(
        &self,
        notes: &[Note],
        rate: u32,
        has_voice_track: bool,
        expected_evidence_sha: Option<&str>,
    ) -> Result<()> {
        if !matches!(self.version, 1 | 2) {
            return Err(format!(
                "Unsupported DryRenderInstructions schema version {} (expected 1 or 2)",
                self.version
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
        if self.note_patches.len() > notes.len().max(1) {
            return Err("DryRenderInstructions note_patches exceed note count".into());
        }
        let mut seen_indices = std::collections::HashSet::with_capacity(self.note_patches.len());
        for patch in &self.note_patches {
            if !seen_indices.insert(patch.index) {
                return Err(format!(
                    "DryRenderInstructions contains duplicate note_patches entry for note index {}",
                    patch.index
                )
                .into());
            }
            validate_note_patch_against_notes(notes, rate, has_voice_track, patch)?;
        }
        Ok(())
    }

    pub fn upsert_patch_against_notes(
        &mut self,
        notes: &[Note],
        rate: u32,
        has_voice_track: bool,
        patch: NoteEditPatch,
    ) -> Result<()> {
        validate_note_patch_against_notes(notes, rate, has_voice_track, &patch)?;
        let note = &notes[patch.index];
        let raw_dur = note.end - note.start;
        let dur = if raw_dur.is_finite() {
            raw_dur.max(0.0)
        } else {
            0.0
        };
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
        let max_nyquist_hz = (f64::from(rate) * 0.48).max(400.0);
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
                let prev = existing
                    .level_scale
                    .filter(|v| v.is_finite())
                    .unwrap_or(1.0);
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
            if let Some(ref vc) = patch.vector_curves {
                existing.vector_curves = (!vc.is_empty()).then(|| vc.clone());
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
                vector_curves: patch.vector_curves.filter(|vc| !vc.is_empty()),
            };
            if !candidate.is_effectively_neutral(base_repicks_empty) {
                self.note_patches.push(candidate);
                self.note_patches.sort_by_key(|p| p.index);
            }
        }
        Ok(())
    }
}

pub fn validate_note_patch_against_notes(
    notes: &[Note],
    rate: u32,
    has_voice_track: bool,
    patch: &NoteEditPatch,
) -> Result<()> {
    if patch.index >= notes.len() {
        return Err(format!(
            "Note patch index {} out of bounds (note count {})",
            patch.index,
            notes.len()
        )
        .into());
    }
    if !patch.has_any_directive() {
        return Err(
            "Note patch must specify at least one refinement field (level_scale, re_picks, pitch_offset_cents, target_midi, target_hz, pitch_center_blend, damping_scale, muted, or vector_curves)"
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
        if notes[patch.index].shape.unpitched_transient && cents.abs() > 1e-6 {
            return Err(
                "Pitch offset is only supported on pitched notes, not unpitched percussion transients"
                    .into(),
            );
        }
    }
    let max_nyquist_hz = (f64::from(rate) * 0.48).max(400.0);
    if let Some(midi) = patch.target_midi {
        if !(12..=127).contains(&midi) {
            return Err("Note patch target_midi must be within [12, 127]".into());
        }
        if notes[patch.index].shape.unpitched_transient {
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
        if notes[patch.index].shape.unpitched_transient {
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
        if notes[patch.index].shape.unpitched_transient && blend > 1e-6 {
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
    if (has_voice_track || notes[patch.index].shape.unpitched_transient) && has_repick {
        return Err(
            "Additive re-pick is only supported on discrete pitched instrument models, not solo voice or unpitched percussion"
                .into(),
        );
    }
    let raw_dur = notes[patch.index].end - notes[patch.index].start;
    let dur = if raw_dur.is_finite() {
        raw_dur.max(0.0)
    } else {
        0.0
    };
    if let Some(rp) = patch.repick {
        if !rp.offset_s.is_finite()
            || !rp.strength.is_finite()
            || rp.offset_s < 0.0
            || rp.offset_s >= dur
            || !(0.0..=1.5).contains(&rp.strength)
        {
            return Err(
                "Note patch repick parameters must be finite with offset_s in [0, note_duration) and strength in [0.0, 1.5]"
                    .into(),
            );
        }
    }
    if let Some(ref list) = patch.re_picks {
        if list.len() > 64 {
            return Err("Note patch re_picks cannot exceed 64 entries".into());
        }
        if list.iter().any(|rp| {
            !rp.offset_s.is_finite()
                || !rp.strength.is_finite()
                || rp.offset_s < 0.0
                || rp.offset_s >= dur
                || !(0.0..=1.5).contains(&rp.strength)
        }) {
            return Err(
                "Note patch re_picks parameters must be finite with offset_s in [0, note_duration) and strength in [0.0, 1.5]"
                    .into(),
            );
        }
    }
    if let Some(ref vc) = patch.vector_curves {
        vc.validate(notes[patch.index].shape.unpitched_transient, max_nyquist_hz)?;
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
    #[serde(default)]
    pub auto_placement_cents: f64,
    #[serde(default)]
    pub consistency_shift_cents: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interpretation_skip_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chord_member_indices: Vec<usize>,
}

impl NoteSummaryReport {
    pub fn neutral_interpreted_hz(&self) -> f64 {
        if self.median_hz.is_finite() && self.median_hz > 0.0 {
            self.median_hz
        } else {
            0.0
        }
    }

    pub fn contextual_selected_hz(&self) -> f64 {
        let base = self.neutral_interpreted_hz();
        let cents = if self.auto_placement_cents.is_finite() {
            self.auto_placement_cents.clamp(-4800.0, 4800.0)
        } else {
            0.0
        };
        let out = base * 2.0_f64.powf(cents / 1200.0);
        if out.is_finite() {
            out
        } else {
            base
        }
    }

    pub fn manual_target_label(&self) -> String {
        let safe_cents = if self.pitch_offset_cents.is_finite() {
            self.pitch_offset_cents.clamp(-4800.0, 4800.0)
        } else {
            0.0
        };
        if let Some(midi) = self.target_midi {
            format!("MIDI {midi} ({safe_cents:+.0}c)")
        } else if let Some(hz) = self.target_hz.filter(|h| h.is_finite() && *h > 0.0) {
            format!("{hz:.1} Hz ({safe_cents:+.0}c)")
        } else if safe_cents.abs() > 0.05 {
            format!("Offset {safe_cents:+.1}c")
        } else {
            "Contour".to_owned()
        }
    }

    pub fn effective_requested_hz(&self, reference_a4_hz: f64) -> f64 {
        let a4 = if reference_a4_hz.is_finite() {
            reference_a4_hz.clamp(415.0, 466.0)
        } else {
            440.0
        };
        let base_hz = if let Some(midi) = self.target_midi {
            a4 * 2.0_f64.powf((f64::from(midi) - 69.0) / 12.0)
        } else if let Some(hz) = self.target_hz.filter(|h| h.is_finite() && *h > 0.0) {
            hz
        } else {
            self.contextual_selected_hz()
        };
        let offset_cents = if self.pitch_offset_cents.is_finite() {
            self.pitch_offset_cents.clamp(-4800.0, 4800.0)
        } else {
            0.0
        };
        let out = base_hz * 2.0_f64.powf(offset_cents / 1200.0);
        if out.is_finite() {
            out
        } else {
            base_hz
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_and_cents_roundtrip_and_neutral_patch_collapse() {
        assert!((midi_note_to_hz(69) - 440.0).abs() < 1e-12);
        let (midi, cents) = hz_to_nearest_midi_cents(440.0).unwrap();
        assert_eq!(midi, 69);
        assert!(cents.abs() < 1e-12);

        let notes = vec![Note {
            string_id: Some(0),
            re_picks: None,
            start: 0.1,
            end: 0.5,
            hz: vec![220.0; 81],
            level_steps: vec![0.3; 81],
            _accent: None,
            shape: Shape::default(),
        }];
        let mut instr = DryRenderInstructions::new("a".repeat(64));
        instr
            .upsert_patch_against_notes(
                &notes,
                48_000,
                false,
                NoteEditPatch {
                    index: 0,
                    pitch_offset_cents: Some(25.0),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(instr.note_patches.len(), 1);
        instr
            .upsert_patch_against_notes(
                &notes,
                48_000,
                false,
                NoteEditPatch {
                    index: 0,
                    pitch_offset_cents: Some(0.0),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(instr.is_empty());
    }

    #[test]
    fn adversarial_cues_guards_non_finite_reports_and_infinite_note_duration() {
        // C1: NoteSummaryReport::contextual_selected_hz and effective_requested_hz must stay finite
        let report = NoteSummaryReport {
            index: 0,
            string_id: Some(0),
            start: 0.0,
            end: 1.0,
            duration_s: 1.0,
            median_hz: 440.0,
            min_hz: 430.0,
            max_hz: 450.0,
            peak_level: 0.5,
            re_picks: Vec::new(),
            frames: 10,
            uncertain_overlap_count: 0,
            level_scale: 1.0,
            pitch_offset_cents: f64::INFINITY,
            target_midi: None,
            target_hz: Some(f64::NAN),
            pitch_center_blend: 0.0,
            damping_scale: 1.0,
            muted: false,
            auto_placement_cents: 1.0e9,
            consistency_shift_cents: 0.0,
            interpretation_skip_reason: None,
            chord_member_indices: Vec::new(),
        };
        assert!(report.contextual_selected_hz().is_finite());
        assert!(report.effective_requested_hz(440.0).is_finite());

        // C1: NoteEditPatch::resolved_explicit_target_hz ignores non-finite target_hz
        let bad_patch = NoteEditPatch {
            index: 0,
            target_hz: Some(f64::NAN),
            target_midi: Some(69),
            ..Default::default()
        };
        let resolved = bad_patch.resolved_explicit_target_hz().unwrap();
        assert!((resolved - 440.0).abs() < 1e-9);

        // C1: Infinite note end must not permit arbitrary 1e300 repick offset_s
        let inf_notes = vec![Note {
            string_id: Some(0),
            re_picks: None,
            start: 0.0,
            end: f64::INFINITY,
            hz: vec![220.0; 10],
            level_steps: vec![0.3; 10],
            _accent: None,
            shape: Shape::default(),
        }];
        let err = validate_note_patch_against_notes(
            &inf_notes,
            48_000,
            false,
            &NoteEditPatch {
                index: 0,
                repick: Some(RepickPatch {
                    offset_s: 1.0e300,
                    strength: 0.5,
                }),
                ..Default::default()
            },
        );
        assert!(err.is_err());

        // Stage 4 edge cases: extreme positive f64 frequencies stay finite and manual_target_label strips NaN/Inf
        let (sub_midi, sub_cents) = hz_to_nearest_midi_cents(1.0e-320).unwrap();
        assert_eq!(sub_midi, 12);
        assert!(sub_cents.is_finite());
        let (max_midi, max_cents) = hz_to_nearest_midi_cents(f64::MAX).unwrap();
        assert_eq!(max_midi, 127);
        assert!(max_cents.is_finite());
        assert_eq!(report.manual_target_label(), "Contour");
    }
}
