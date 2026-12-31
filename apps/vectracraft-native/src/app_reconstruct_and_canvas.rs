// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Reconstruct draft controls, transactional candidate preview, explicit note and chord pitch
//! targets, span audition, and interactive canvas pointer handlers for `VectraCraftGpuiApp`.

#![forbid(unsafe_code)]

use super::{
    VectraCraftGpuiApp, WorkspaceMenu, canvas_point_to_time_and_spec_y, compute_canvas_lane_rects,
    hit_test_bezier_pitch_handle, hit_test_bezier_pitch_knot, hit_test_vector_pin_badge,
    lane_y_frac_top_to_thread_hz, pointer_x_to_spectrogram_time_secs, pointer_y_to_spectrogram_hz,
    safe_wrap_index, sanitize_clamped_f64, sanitize_spectrogram_ceilings, short_sha_prefix,
    x_to_time_secs,
};
use egui::{Modifiers, Pos2, Rect};
use vectracraft_mono::app_session::{
    DisplayTake, midi_note_label, snap_hz_to_nearest_equal_temperament,
};
use vectracraft_mono::reperform::{
    CharacterTarget, NoteConsistencyTargetMode, NoteEditPatch, NoteSummaryReport,
    PitchInterpretationConfig, PitchPlacementMode,
};
use vectracraft_mono::settings_store::{self, ReconstructPreset};
use vectracraft_mono::visualization::{measure_cursor_at, y_frac_to_freq_hz};

impl VectraCraftGpuiApp {
    // ---------- Render / Reconstruct Draft, Transactional Preview & PresetFolder ----------

    pub fn set_draft_pitch_placement(&mut self, mode: PitchPlacementMode) {
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        draft.pitch_placement_mode = mode;
        self.session.set_reconstruct_draft_voicing(draft);
        self.request_repaint();
    }

    pub fn toggle_draft_pitch_placement(&mut self) {
        let next = match self.session.reconstruct_draft_voicing.pitch_placement_mode {
            PitchPlacementMode::Off => PitchPlacementMode::On,
            PitchPlacementMode::On => PitchPlacementMode::Off,
        };
        self.set_draft_pitch_placement(next);
    }

    pub fn step_draft_placement_confidence(&mut self, delta: f64) {
        if !delta.is_finite() {
            return;
        }
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        draft.pitch_interpretation.min_placement_confidence += delta;
        self.session.set_reconstruct_draft_voicing(draft);
        self.request_repaint();
    }

    pub fn step_draft_placement_max_cents(&mut self, delta: f64) {
        if !delta.is_finite() {
            return;
        }
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        draft.pitch_interpretation.max_placement_pull_cents += delta;
        self.session.set_reconstruct_draft_voicing(draft);
        self.request_repaint();
    }

    pub fn step_draft_placement_preserve_bend_cents(&mut self, delta: f64) {
        if !delta.is_finite() {
            return;
        }
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        draft
            .pitch_interpretation
            .preserve_bend_slide_threshold_cents += delta;
        self.session.set_reconstruct_draft_voicing(draft);
        self.request_repaint();
    }

    pub fn set_draft_note_consistency(&mut self, enabled: bool) {
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        let was_enabled = draft.pitch_interpretation.note_consistency_enabled;
        draft.pitch_interpretation.note_consistency_enabled = enabled;
        if enabled
            && !was_enabled
            && !draft
                .pitch_interpretation
                .note_consistency_strength_configured
            && (draft.pitch_interpretation.note_consistency_strength
                - PitchInterpretationConfig::default().note_consistency_strength)
                .abs()
                < 1e-6
        {
            draft.pitch_interpretation.note_consistency_strength =
                PitchInterpretationConfig::INITIAL_SPEC_CONSISTENCY_STRENGTH;
            draft
                .pitch_interpretation
                .note_consistency_strength_configured = true;
        }
        self.session.set_reconstruct_draft_voicing(draft);
        self.request_repaint();
    }

    pub fn toggle_draft_note_consistency(&mut self) {
        let next = !self
            .session
            .reconstruct_draft_voicing
            .pitch_interpretation
            .note_consistency_enabled;
        self.set_draft_note_consistency(next);
    }

    pub(crate) fn set_draft_consistency_mode(&mut self, mode: NoteConsistencyTargetMode) {
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        draft.pitch_interpretation.note_consistency_mode = mode;
        self.session.set_reconstruct_draft_voicing(draft);
        self.request_repaint();
    }

    pub fn cycle_draft_consistency_mode(&mut self) {
        let next = self
            .session
            .reconstruct_draft_voicing
            .pitch_interpretation
            .note_consistency_mode
            .next();
        self.set_draft_consistency_mode(next);
    }

    pub fn step_draft_consistency_strength(&mut self, delta: f64) {
        if !delta.is_finite() {
            return;
        }
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        draft.pitch_interpretation.note_consistency_strength =
            (draft.pitch_interpretation.note_consistency_strength + delta).clamp(0.0, 1.0);
        draft
            .pitch_interpretation
            .note_consistency_strength_configured = true;
        self.session.set_reconstruct_draft_voicing(draft);
        self.request_repaint();
    }

    pub fn step_draft_reference_a4_hz(&mut self, delta_hz: f64) {
        if !delta_hz.is_finite() {
            return;
        }
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        draft.pitch_interpretation.reference_a4_hz += delta_hz;
        self.session.set_reconstruct_draft_voicing(draft);
        self.request_repaint();
    }

    pub fn step_draft_manual_scale_root(&mut self, delta_semi: i8) {
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        let cur = i16::from(draft.pitch_interpretation.manual_scale_root_pc);
        draft.pitch_interpretation.manual_scale_root_pc =
            (cur + i16::from(delta_semi)).rem_euclid(12) as u8;
        self.session.set_reconstruct_draft_voicing(draft);
        self.request_repaint();
    }

    pub fn step_reconstruct_seed(&mut self, delta: i64) {
        let cur = self.session.reconstruct_draft_seed as i128;
        let next = (cur + i128::from(delta)).clamp(1, u64::MAX as i128) as u64;
        self.session.set_reconstruct_draft_seed(next);
        if self
            .session
            .candidate_preview
            .as_ref()
            .is_some_and(|p| p.voicing.render_seed_override.unwrap_or(1) != next)
        {
            self.session.candidate_preview = None;
            if self.session.display.take == DisplayTake::CandidatePreview {
                self.session.display.take = if self.session.dry.is_some() {
                    DisplayTake::Dry
                } else {
                    DisplayTake::Original
                };
            }
        }
        self.request_repaint();
    }

    pub fn current_reconstruct_preset_name(&self) -> Option<&str> {
        self.saved_reconstruct_presets
            .get(self.selected_reconstruct_preset_idx)
            .map(String::as_str)
    }

    pub fn save_named_reconstruct_preset(&mut self, name: &str) {
        let draft = &self.session.reconstruct_draft_voicing;
        let preset = ReconstructPreset {
            label: name.to_owned(),
            voicing: draft.clone(),
            seed: self.session.reconstruct_draft_seed,
        };
        match settings_store::save_reconstruct_preset(self.settings_dir.as_deref(), name, &preset) {
            Ok(()) => {
                self.saved_reconstruct_presets =
                    settings_store::list_reconstruct_presets(self.settings_dir.as_deref());
                let lower = name.to_ascii_lowercase();
                if let Some(pos) = self
                    .saved_reconstruct_presets
                    .iter()
                    .position(|n| n.to_ascii_lowercase() == lower)
                {
                    self.selected_reconstruct_preset_idx = pos;
                }
                self.error_banner = None;
                self.status_line = format!("Saved Reconstruct Preset '{name}' via PresetFolder.");
            }
            Err(err) => self.error_banner = Some(err.to_string()),
        }
        self.request_repaint();
    }

    pub fn save_current_reconstruct_preset(&mut self) {
        let draft = &self.session.reconstruct_draft_voicing;
        let mode_slug = match draft.pitch_placement_mode {
            PitchPlacementMode::Off => "a0",
            PitchPlacementMode::On => "a1",
        };
        let char_slug = match draft.character_target {
            CharacterTarget::Keep => "keep",
            CharacterTarget::Natural => "natural",
            CharacterTarget::Analog => "analog",
            CharacterTarget::Digital => "digital",
        };
        let name = format!(
            "reconstruct-{mode_slug}-{char_slug}-s{}",
            self.session.reconstruct_draft_seed
        );
        self.save_named_reconstruct_preset(&name);
    }

    pub fn cycle_reconstruct_preset(&mut self, delta: isize) {
        if self.saved_reconstruct_presets.is_empty() {
            return;
        }
        self.selected_reconstruct_preset_idx = safe_wrap_index(
            self.selected_reconstruct_preset_idx,
            delta,
            self.saved_reconstruct_presets.len(),
        );
        self.request_repaint();
    }

    pub fn load_selected_reconstruct_preset(&mut self) {
        let Some(name) = self.current_reconstruct_preset_name().map(str::to_owned) else {
            return;
        };
        match settings_store::load_reconstruct_preset(self.settings_dir.as_deref(), &name) {
            Ok(p) => {
                let mut draft = p.voicing;
                let seed = p.seed.max(1);
                draft.render_seed_override = (seed != 1).then_some(seed);
                self.session.set_reconstruct_draft_seed(seed);
                self.session.set_reconstruct_draft_voicing(draft);
                self.error_banner = None;
                self.status_line = format!(
                    "Loaded Reconstruct Preset '{name}' into draft (click Preview or Apply)."
                );
            }
            Err(err) => self.error_banner = Some(err.to_string()),
        }
        self.request_repaint();
    }

    pub fn delete_selected_reconstruct_preset(&mut self) {
        let Some(name) = self.current_reconstruct_preset_name().map(str::to_owned) else {
            return;
        };
        match settings_store::delete_reconstruct_preset(self.settings_dir.as_deref(), &name) {
            Ok(()) => {
                self.saved_reconstruct_presets =
                    settings_store::list_reconstruct_presets(self.settings_dir.as_deref());
                if self.selected_reconstruct_preset_idx >= self.saved_reconstruct_presets.len() {
                    self.selected_reconstruct_preset_idx =
                        self.saved_reconstruct_presets.len().saturating_sub(1);
                }
                self.error_banner = None;
                self.status_line =
                    format!("Deleted Reconstruct Preset '{name}' from PresetFolder.");
            }
            Err(err) => self.error_banner = Some(err.to_string()),
        }
        self.request_repaint();
    }

    pub fn trigger_candidate_preview(&mut self) {
        match self.session.begin_candidate_preview_request() {
            Ok(spec) => {
                self.error_banner = None;
                self.status_line =
                    "Rendering uncommitted Candidate Preview off-thread (committed Dry untouched)..."
                        .to_owned();
                if let Err(err) = self.bridge.submit_candidate_preview(spec) {
                    self.error_banner = Some(err.to_string());
                }
            }
            Err(err) => self.error_banner = Some(err),
        }
        self.request_repaint();
    }

    pub fn apply_candidate_preview_action(&mut self) {
        if self.session.candidate_preview.is_some() {
            match self.session.apply_candidate_preview() {
                Ok(dry) => {
                    self.reconcile_transport_for_active_take();
                    let max_hz = self.session.display.display_max_hz;
                    let _ = self.bridge.submit_overview_visual(dry.clone(), max_hz);
                    self.request_vector_stems_prewarm();
                    self.mark_workstation_dirty("Stage 1 Dry Preview Commit");
                    self.error_banner = None;
                    self.status_line = format!(
                        "Committed Candidate Preview to Stage 1 Dry (SHA {}, Undo recorded).",
                        short_sha_prefix(&dry.sha256, 12)
                    );
                }
                Err(err) => self.error_banner = Some(err),
            }
            self.request_repaint();
            return;
        }
        if self.session.has_pending_reconstruct_changes() || self.session.dry.is_none() {
            let mut draft_voicing = self.session.reconstruct_draft_voicing.clone();
            let seed = self.session.reconstruct_draft_seed.max(1);
            draft_voicing.render_seed_override = (seed != 1).then_some(seed);
            self.session.set_voicing(draft_voicing);
            self.trigger_dry_regeneration();
        }
    }

    pub fn cancel_candidate_preview_action(&mut self) {
        self.session.cancel_candidate_preview();
        self.reconcile_transport_for_active_take();
        self.error_banner = None;
        self.status_line =
            "Cancelled uncommitted Reconstruct draft & preview; restored committed Stage 1 settings."
                .to_owned();
        self.request_repaint();
    }

    // ---------- Explicit Pitch Targets, Simultaneous Chord Editing & Span Audition ----------

    pub fn snap_selected_note_to_nearest_midi(&mut self) {
        let Some((note, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        if !(note.median_hz.is_finite() && note.median_hz > 0.0) {
            return;
        }
        let nearest = (69.0 + 12.0 * (note.median_hz / 440.0).log2())
            .round()
            .clamp(12.0, 115.0) as u8;
        patch.target_midi = Some(nearest);
        patch.target_hz = None;
        patch.pitch_offset_cents = Some(0.0);
        self.submit_note_patch(patch, &format!("snap to MIDI {nearest}"));
    }

    pub fn step_selected_note_target_midi(&mut self, delta_semi: i16) {
        let Some((note, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        let base_midi = note.target_midi.unwrap_or_else(|| {
            if note.median_hz.is_finite() && note.median_hz > 0.0 {
                (69.0 + 12.0 * (note.median_hz / 440.0).log2())
                    .round()
                    .clamp(12.0, 115.0) as u8
            } else {
                69
            }
        });
        let next = i16::from(base_midi)
            .saturating_add(delta_semi)
            .clamp(12, 115) as u8;
        patch.target_midi = Some(next);
        patch.target_hz = None;
        self.submit_note_patch(patch, &format!("explicit target MIDI {next}"));
    }

    pub fn step_selected_note_target_hz(&mut self, delta_hz: f64) {
        if !delta_hz.is_finite() {
            return;
        }
        let Some((note, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        let raw_base = note
            .target_hz
            .filter(|hz| hz.is_finite() && *hz > 0.0)
            .or_else(|| {
                note.target_midi
                    .map(|m| 440.0 * 2.0_f64.powf((f64::from(m) - 69.0) / 12.0))
            })
            .unwrap_or_else(|| sanitize_clamped_f64(note.median_hz, 20.0, 16_000.0, 440.0));
        let base_hz = sanitize_clamped_f64(raw_base, 20.0, 16_000.0, 440.0);
        let next_hz = sanitize_clamped_f64(base_hz + delta_hz, 20.0, 16_000.0, base_hz);
        patch.target_hz = Some(next_hz);
        patch.target_midi = None;
        self.submit_note_patch(patch, &format!("explicit target {next_hz:.1} Hz"));
    }

    pub fn clear_selected_note_pitch_target(&mut self) {
        let Some((_, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        patch.target_midi = None;
        patch.target_hz = None;
        self.submit_note_patch(patch, "clear explicit pitch target");
    }

    pub(super) fn build_selected_chord_patches(
        &self,
        mut f: impl FnMut(&NoteSummaryReport, &mut NoteEditPatch),
    ) -> Option<Vec<NoteEditPatch>> {
        let active_notes = self.session.active_note_summaries();
        let selected = active_notes
            .iter()
            .find(|n| n.index == self.session.selected_note_idx)
            .or_else(|| active_notes.first())?;
        if selected.chord_member_indices.len() <= 1 {
            return None;
        }
        let mut patches = Vec::with_capacity(selected.chord_member_indices.len());
        for &member_idx in &selected.chord_member_indices {
            let Some(member_note) = active_notes.iter().find(|n| n.index == member_idx) else {
                continue;
            };
            let mut patch = self
                .session
                .render_instructions
                .as_ref()
                .and_then(|instr| instr.patch_for_note(member_idx))
                .cloned()
                .unwrap_or_else(|| NoteEditPatch {
                    index: member_idx,
                    ..Default::default()
                });
            f(member_note, &mut patch);
            patches.push(patch);
        }
        if patches.is_empty() {
            None
        } else {
            Some(patches)
        }
    }

    pub(super) fn submit_chord_patches(&mut self, patches: Vec<NoteEditPatch>, desc: &str) {
        let count = patches.len();
        match self.session.begin_chord_patch_dry_request(patches) {
            Ok(spec) => {
                self.last_dry_evidence_reused = Some(true);
                self.error_banner = None;
                self.status_line = format!(
                    "Re-synthesizing Stage 1 dry off-thread after {count}-note chord {desc}..."
                );
                if let Err(err) = self.bridge.submit_dry_regen(spec) {
                    self.error_banner = Some(err.to_string());
                }
            }
            Err(err) => self.error_banner = Some(err),
        }
        self.request_repaint();
    }

    pub fn adjust_selected_chord_cents(&mut self, delta_cents: f64) {
        if !delta_cents.is_finite() {
            return;
        }
        let Some(patches) = self.build_selected_chord_patches(|note, patch| {
            let base = sanitize_clamped_f64(note.pitch_offset_cents, -2400.0, 2400.0, 0.0);
            patch.pitch_offset_cents = Some(sanitize_clamped_f64(
                base + delta_cents,
                -2400.0,
                2400.0,
                base,
            ));
        }) else {
            return;
        };
        self.submit_chord_patches(patches, "simultaneous pitch offset");
    }

    pub fn snap_selected_chord_midi(&mut self) {
        let Some(patches) = self.build_selected_chord_patches(|note, patch| {
            if note.median_hz.is_finite() && note.median_hz > 0.0 {
                let midi = (69.0 + 12.0 * (note.median_hz / 440.0).log2())
                    .round()
                    .clamp(12.0, 115.0) as u8;
                patch.target_midi = Some(midi);
                patch.target_hz = None;
                patch.pitch_offset_cents = Some(0.0);
            }
        }) else {
            return;
        };
        self.submit_chord_patches(patches, "simultaneous MIDI snap");
    }

    pub fn scale_selected_chord_level(&mut self, scale: f64) {
        if !scale.is_finite() {
            return;
        }
        let Some(patches) = self.build_selected_chord_patches(|note, patch| {
            let base = sanitize_clamped_f64(note.level_scale, 0.0, 2.0, 1.0);
            patch.level_scale = Some(sanitize_clamped_f64(base * scale, 0.0, 2.0, base));
        }) else {
            return;
        };
        self.submit_chord_patches(patches, "simultaneous level balance");
    }

    pub fn audition_selected_note_on(&mut self, take: DisplayTake) {
        let Some(art) = self.session.artifact_for_take(take) else {
            return;
        };
        let active_notes = self.session.active_note_summaries();
        let Some(note) = active_notes
            .iter()
            .find(|n| n.index == self.session.selected_note_idx)
            .or_else(|| active_notes.first())
        else {
            return;
        };
        let span = [note.start, note.end.max(note.start + 0.02)];
        match self.transport.audition_span(&art, span) {
            Ok(()) => {
                self.error_banner = None;
                self.status_line = format!(
                    "Auditioning Note {} ({:.2}-{:.2}s) on {} (full-take cursor {:.3}s preserved).",
                    note.index + 1,
                    span[0],
                    span[1],
                    take.label(),
                    self.transport.cursor_secs()
                );
                self.start_playhead_observer();
            }
            Err(headless_msg) => {
                self.status_line = format!(
                    "Note {} span [{:.2}-{:.2}s] queued on {} ({headless_msg}; cursor {:.3}s preserved).",
                    note.index + 1,
                    span[0],
                    span[1],
                    take.label(),
                    self.transport.cursor_secs()
                );
            }
        }
        self.request_repaint();
    }

    pub fn audition_selected_region(&mut self) {
        let Some(sel) = self.session.selection else {
            return;
        };
        let Some(art) = self.session.active_display_artifact() else {
            return;
        };
        let take_label = self.session.display.take.label();
        match self.transport.audition_span(&art, sel) {
            Ok(()) => {
                self.error_banner = None;
                self.status_line = format!(
                    "Auditioning selected region ({:.3}-{:.3}s) on {} (full-take cursor {:.3}s preserved).",
                    sel[0],
                    sel[1],
                    take_label,
                    self.transport.cursor_secs()
                );
                self.start_playhead_observer();
            }
            Err(headless_msg) => {
                self.status_line = format!(
                    "Region [{:.3}-{:.3}s] audition queued on {} ({headless_msg}; cursor {:.3}s preserved).",
                    sel[0],
                    sel[1],
                    take_label,
                    self.transport.cursor_secs()
                );
            }
        }
        self.request_repaint();
    }

    // ---------- Cascading Menu & Live Cursor Helpers ----------

    pub fn toggle_menu(&mut self, menu: WorkspaceMenu) {
        self.open_menu = if self.open_menu == Some(menu) {
            None
        } else {
            Some(menu)
        };
        self.request_repaint();
    }

    pub fn close_menu(&mut self) {
        if self.open_menu.is_some() {
            self.open_menu = None;
            self.request_repaint();
        }
    }

    /// Deterministically compute live cursor measurements at `time_s` and optional spectrogram `y_frac` (`0.0` = top / `max_hz`, `1.0` = bottom / DC).
    #[cfg(test)]
    pub fn inspect_cursor_at_time_and_y_frac(&mut self, time_s: f64, spec_y_frac: Option<f32>) {
        if !time_s.is_finite() {
            self.cursor_readout = None;
            return;
        }
        let Some(art) = self.session.active_display_artifact() else {
            self.cursor_readout = None;
            return;
        };
        let (safe_display_max_hz, _) = sanitize_spectrogram_ceilings(
            self.session.display.display_max_hz,
            art.sample_rate as f32 * 0.5,
        );
        let hover_freq_hz = spec_y_frac
            .filter(|top_frac| top_frac.is_finite())
            .map(|top_frac| {
                let frac_from_bottom = (1.0 - top_frac.clamp(0.0, 1.0)).clamp(0.0, 1.0);
                y_frac_to_freq_hz(
                    frac_from_bottom,
                    safe_display_max_hz,
                    self.session.display.scale,
                )
            });
        self.cursor_readout =
            measure_cursor_at(&art.samples, art.sample_rate, time_s, hover_freq_hz);
    }

    // ---------- Pointer Helpers (egui 0.36 Rect / Pos2 / Modifiers) ----------

    pub(super) fn pointer_y_to_main_lane_thread_hz(&self, bounds: Rect, px_y: f32) -> f64 {
        let inner_y = bounds.min.y + 6.0;
        let inner_h = (bounds.height() - 12.0).max(1.0);
        let split_active = self.session.display.compare_original_and_dry
            && self.session.source.is_some()
            && self.session.dry.is_some();
        let layout = compute_canvas_lane_rects(
            inner_y,
            inner_h,
            self.session.display.show_overview_bar,
            split_active,
        );
        let (lane_y, lane_h) = if let Some((cmp_y, cmp_h)) = layout.compare_lane
            && (cmp_y..=cmp_y + cmp_h).contains(&px_y)
        {
            (cmp_y, cmp_h)
        } else {
            layout.primary_lane
        };
        let y_frac_top = ((px_y - lane_y) / lane_h.max(1.0)).clamp(0.0, 1.0);
        lane_y_frac_top_to_thread_hz(y_frac_top)
    }

    pub(crate) fn update_cursor_readout_in_rect(&mut self, bounds: Rect, pos: Pos2) -> bool {
        self.last_canvas_rect = Some(bounds);
        let Some(art) = self.session.active_display_artifact() else {
            return false;
        };
        let dur = art.duration_s();
        if dur <= 0.0 {
            return false;
        }
        let split_active = self.session.display.compare_original_and_dry
            && self.session.source.is_some()
            && self.session.dry.is_some();
        let (time_s, spec_y_frac, _) = canvas_point_to_time_and_spec_y(
            bounds.min.x,
            bounds.min.y,
            bounds.width(),
            bounds.height(),
            pos.x,
            pos.y,
            self.session.display.view_range,
            self.session.display.show_overview_bar,
            split_active,
            self.session.display.show_waveform,
            self.session.display.show_spectrogram,
            self.session.display.wave_spec_blend,
        );
        let (safe_display_max_hz, _) = sanitize_spectrogram_ceilings(
            self.session.display.display_max_hz,
            art.sample_rate as f32 * 0.5,
        );
        let hover_freq_hz = spec_y_frac
            .map(|yf| y_frac_to_freq_hz(yf, safe_display_max_hz, self.session.display.scale));
        self.cursor_readout =
            measure_cursor_at(&art.samples, art.sample_rate, time_s, hover_freq_hz);
        true
    }

    pub(crate) fn handle_canvas_pointer_down(
        &mut self,
        bounds: Rect,
        pos: Pos2,
        modifiers: Modifiers,
    ) {
        self.open_menu = None;
        self.last_canvas_rect = Some(bounds);
        let dur = self
            .session
            .active_display_artifact()
            .map(|a| a.duration_s())
            .unwrap_or(0.0);
        if dur <= 0.0 {
            return;
        }
        let _ = self.update_cursor_readout_in_rect(bounds, pos);
        let inner_x = bounds.min.x + 6.0;
        let inner_y = bounds.min.y + 6.0;
        let inner_w = (bounds.width() - 12.0).max(1.0);
        let inner_h = (bounds.height() - 12.0).max(1.0);
        let split_active = self.session.display.compare_original_and_dry
            && self.session.source.is_some()
            && self.session.dry.is_some();
        let layout = compute_canvas_lane_rects(
            inner_y,
            inner_h,
            self.session.display.show_overview_bar,
            split_active,
        );
        let click_y = pos.y;
        if let Some((ov_y, ov_h)) = layout.overview_rect
            && (ov_y..=ov_y + ov_h).contains(&click_y)
        {
            let full_dur = self
                .session
                .source
                .as_ref()
                .map(|s| s.duration_s())
                .filter(|d| d.is_finite() && *d > 0.0)
                .unwrap_or(dur)
                .max(dur);
            if !(full_dur.is_finite() && full_dur > 0.0) {
                return;
            }
            let target_s = x_to_time_secs(pos.x, inner_x, inner_w, [0.0, full_dur]);
            let [rv0, rv1] = self.session.display.view_range;
            let raw_span = if rv0.is_finite() && rv1.is_finite() {
                (rv1 - rv0).abs()
            } else {
                full_dur
            };
            let span = sanitize_clamped_f64(raw_span, 0.02_f64.min(full_dur), full_dur, full_dur);
            let lo =
                sanitize_clamped_f64(target_s - span * 0.5, 0.0, (full_dur - span).max(0.0), 0.0);
            self.session.display.view_range = [lo, (lo + span).min(full_dur)];
            self.transport.seek(target_s.min(dur), dur);
            self.request_repaint();
            return;
        }
        if self.try_handle_spectral_smart_pointer_down(bounds, pos, modifiers) {
            return;
        }
        let px_x = pos.x;
        let can_edit_dry_overlays = self.session.display.take == DisplayTake::Dry || split_active;
        if !modifiers.shift
            && can_edit_dry_overlays
            && !self.session.vector_region_pins().is_empty()
            && let Some(pin_id) = hit_test_vector_pin_badge(
                bounds.min.x,
                bounds.min.y,
                bounds.width(),
                bounds.height(),
                self.session.display.show_overview_bar,
                split_active,
                self.session.display.view_range,
                self.session.vector_region_pins(),
                px_x,
                click_y,
            )
            && self.session.focus_vector_region_pin(&pin_id)
        {
            if let Some([s0, _]) = self.session.selection {
                self.transport.seek(s0.min(dur), dur);
            }
            self.status_line = format!(
                "Focused touch-up pin {pin_id} (adjust action or click Remove Pin to restore from locked Stage-1 anchor)."
            );
            self.request_repaint();
            return;
        }
        if !modifiers.shift
            && self.session.display.show_bezier_pitch_overlay
            && self.session.display.show_spectrogram
        {
            let nyquist_hz = self
                .session
                .active_display_artifact()
                .map(|a| a.sample_rate as f32 * 0.5)
                .unwrap_or(24_000.0);
            let handles = self
                .session
                .bezier_pitch_selected_handles(self.session.display.view_range);
            if let Some((note_idx, knot_idx, is_out)) = hit_test_bezier_pitch_handle(
                bounds.min.x,
                bounds.min.y,
                bounds.width(),
                bounds.height(),
                self.session.display.show_overview_bar,
                split_active,
                self.session.display.show_waveform,
                self.session.display.show_spectrogram,
                self.session.display.wave_spec_blend,
                self.session.display.display_max_hz,
                nyquist_hz,
                self.session.display.scale,
                self.session.display.view_range,
                &handles,
                px_x,
                click_y,
            ) {
                self.session.begin_bezier_knot_gesture();
                self.session.select_note_index(note_idx);
                self.dragging_bezier_handle = Some((note_idx, knot_idx, is_out));
                self.dragging_bezier_knot = None;
                self.is_dragging_selection = false;
                let dir_label = if is_out { "out" } else { "in" };
                self.status_line = format!(
                    "Shaping Note {} Bezier knot #{} {dir_label}-handle (hold Alt for corner inflection, Cmd/Ctrl for semitone snap).",
                    note_idx + 1,
                    knot_idx + 1
                );
                self.request_repaint();
                return;
            }
            let knots = self
                .session
                .bezier_pitch_editable_knots(self.session.display.view_range);
            if let Some((note_idx, knot_idx)) = hit_test_bezier_pitch_knot(
                bounds.min.x,
                bounds.min.y,
                bounds.width(),
                bounds.height(),
                self.session.display.show_overview_bar,
                split_active,
                self.session.display.show_waveform,
                self.session.display.show_spectrogram,
                self.session.display.wave_spec_blend,
                self.session.display.display_max_hz,
                nyquist_hz,
                self.session.display.scale,
                self.session.display.view_range,
                &knots,
                px_x,
                click_y,
            ) {
                self.session.begin_bezier_knot_gesture();
                self.session.select_note_index(note_idx);
                self.dragging_bezier_knot = Some((note_idx, knot_idx));
                self.dragging_bezier_handle = None;
                self.is_dragging_selection = false;
                self.status_line = format!(
                    "Dragging Note {} Bezier pitch knot #{} (hold Cmd/Ctrl to snap to 12-TET semitones).",
                    note_idx + 1,
                    knot_idx + 1
                );
                self.request_repaint();
                return;
            }
        }
        let secs = x_to_time_secs(px_x, inner_x, inner_w, self.session.display.view_range);
        self.drag_anchor_secs = Some(secs);
        let wants_freq_box = modifiers.shift
            || matches!(
                self.active_canvas_tool,
                crate::app::SpectralCanvasTool::TimeFreqBox
                    | crate::app::SpectralCanvasTool::FreqBand
            );
        if wants_freq_box {
            let hz = self.pointer_y_to_main_lane_thread_hz(bounds, click_y);
            self.drag_anchor_hz = Some(hz);
        } else {
            self.drag_anchor_hz = None;
            self.session.set_marquee_hz(None);
        }
        self.is_dragging_selection = true;
        self.transport.seek(secs, dur);
        self.request_repaint();
    }

    pub(crate) fn handle_canvas_pointer_move(
        &mut self,
        bounds: Rect,
        pos: Pos2,
        modifiers: Modifiers,
    ) {
        if self.try_handle_spectral_smart_pointer_move(bounds, pos, modifiers) {
            return;
        }
        let cursor_updated = self.update_cursor_readout_in_rect(bounds, pos);
        if let Some((note_idx, knot_idx, is_out)) = self.dragging_bezier_handle {
            let split_active = self.session.display.compare_original_and_dry
                && self.session.source.is_some()
                && self.session.dry.is_some();
            let nyquist_hz = self
                .session
                .active_display_artifact()
                .map(|a| a.sample_rate as f32 * 0.5)
                .unwrap_or(24_000.0);
            if let (Some(target_t), Some(raw_hz)) = (
                pointer_x_to_spectrogram_time_secs(
                    bounds.min.x,
                    bounds.width(),
                    self.session.display.view_range,
                    pos.x,
                ),
                pointer_y_to_spectrogram_hz(
                    bounds.min.y,
                    bounds.height(),
                    self.session.display.show_overview_bar,
                    split_active,
                    self.session.display.show_waveform,
                    self.session.display.show_spectrogram,
                    self.session.display.wave_spec_blend,
                    self.session.display.display_max_hz,
                    nyquist_hz,
                    self.session.display.scale,
                    pos.y,
                ),
            ) {
                let snap_semi = modifiers.ctrl || modifiers.command;
                let (target_hz, snap_tag) = if snap_semi {
                    let (snapped, midi) = snap_hz_to_nearest_equal_temperament(raw_hz);
                    (snapped, format!(" [12-TET {}]", midi_note_label(midi)))
                } else {
                    (raw_hz, String::new())
                };
                let symmetric_smooth = !modifiers.alt;
                if self
                    .session
                    .update_note_bezier_pitch_handle(
                        note_idx,
                        knot_idx,
                        is_out,
                        target_t,
                        target_hz,
                        symmetric_smooth,
                        false,
                    )
                    .is_ok()
                {
                    let dir_label = if is_out { "out" } else { "in" };
                    let mode_label = if symmetric_smooth { "smooth" } else { "corner" };
                    self.status_line = format!(
                        "Note {} Bezier knot #{} {dir_label}-handle ({mode_label}) -> t={target_t:.3}s, {target_hz:.1} Hz{snap_tag}.",
                        note_idx + 1,
                        knot_idx + 1
                    );
                    self.request_repaint();
                }
            }
            return;
        }
        if let Some((note_idx, knot_idx)) = self.dragging_bezier_knot {
            let split_active = self.session.display.compare_original_and_dry
                && self.session.source.is_some()
                && self.session.dry.is_some();
            let nyquist_hz = self
                .session
                .active_display_artifact()
                .map(|a| a.sample_rate as f32 * 0.5)
                .unwrap_or(24_000.0);
            if let Some(raw_hz) = pointer_y_to_spectrogram_hz(
                bounds.min.y,
                bounds.height(),
                self.session.display.show_overview_bar,
                split_active,
                self.session.display.show_waveform,
                self.session.display.show_spectrogram,
                self.session.display.wave_spec_blend,
                self.session.display.display_max_hz,
                nyquist_hz,
                self.session.display.scale,
                pos.y,
            ) {
                let snap_semi = modifiers.ctrl || modifiers.command;
                let (target_hz, snap_tag) = if snap_semi {
                    let (snapped, midi) = snap_hz_to_nearest_equal_temperament(raw_hz);
                    (snapped, format!(" [12-TET {}]", midi_note_label(midi)))
                } else {
                    (raw_hz, String::new())
                };
                if self
                    .session
                    .update_note_bezier_pitch_knot_hz(note_idx, knot_idx, target_hz, false)
                    .is_ok()
                {
                    self.status_line = format!(
                        "Note {} Bezier knot #{} -> {target_hz:.1} Hz{snap_tag} (click Regenerate Updated Dry to synthesize).",
                        note_idx + 1,
                        knot_idx + 1
                    );
                    self.request_repaint();
                }
            }
            return;
        }
        if !self.is_dragging_selection {
            if cursor_updated {
                self.request_repaint();
            }
            return;
        }
        let Some(anchor) = self.drag_anchor_secs else {
            return;
        };
        let secs = x_to_time_secs(
            pos.x,
            bounds.min.x + 6.0,
            (bounds.width() - 12.0).max(1.0),
            self.session.display.view_range,
        );
        let is_freq_band_only =
            !modifiers.shift && self.active_canvas_tool == crate::app::SpectralCanvasTool::FreqBand;
        let wants_freq_box = modifiers.shift
            || is_freq_band_only
            || self.active_canvas_tool == crate::app::SpectralCanvasTool::TimeFreqBox;
        if wants_freq_box {
            let cur_hz = self.pointer_y_to_main_lane_thread_hz(bounds, pos.y);
            let anchor_hz = *self.drag_anchor_hz.get_or_insert(cur_hz);
            if modifiers.shift || is_freq_band_only || (cur_hz - anchor_hz).abs() > 18.0 {
                let lo_hz = anchor_hz.min(cur_hz).clamp(40.0, 16_000.0);
                let hi_hz = anchor_hz
                    .max(cur_hz)
                    .clamp((lo_hz + 15.0).min(16_000.0), 16_000.0);
                self.session.set_marquee_hz(Some([lo_hz, hi_hz]));
            }
        } else {
            self.drag_anchor_hz = None;
            self.session.set_marquee_hz(None);
        }
        if is_freq_band_only {
            let dur = self
                .session
                .active_display_artifact()
                .map_or(1.0, |a| a.duration_s().max(0.02));
            self.session.set_selection(Some([0.0, dur]));
            self.request_repaint();
        } else if (secs - anchor).abs() > 0.01 {
            self.session.set_selection(Some([anchor, secs]));
            self.request_repaint();
        } else if wants_freq_box || cursor_updated {
            self.request_repaint();
        }
    }

    pub fn finish_active_pointer_gestures(&mut self) {
        if self.active_slider_scrub.is_some() {
            self.commit_realtime_slider_scrub();
        }
        if let Some((note_idx, knot_idx, is_out)) = self.dragging_bezier_handle.take() {
            if self.session.commit_bezier_knot_gesture() {
                let dir_label = if is_out { "out" } else { "in" };
                self.status_line = format!(
                    "Committed Note {} Bezier knot #{} {dir_label}-handle edit (Undo recorded; click Regenerate Updated Dry to render).",
                    note_idx + 1,
                    knot_idx + 1
                );
            }
            self.request_repaint();
        }
        if let Some((note_idx, knot_idx)) = self.dragging_bezier_knot.take() {
            if self.session.commit_bezier_knot_gesture() {
                self.status_line = format!(
                    "Committed Note {} Bezier knot #{} edit (Undo recorded; click Regenerate Updated Dry to render).",
                    note_idx + 1,
                    knot_idx + 1
                );
            }
            self.request_repaint();
        }
    }

    pub(crate) fn handle_canvas_pointer_up(&mut self) {
        self.is_dragging_selection = false;
        self.dragging_split_wipe = false;
        self.dragging_right_axis_anchor = None;
        self.pan_drag_anchor = None;
        self.drag_anchor_secs = None;
        self.drag_anchor_hz = None;
        self.finish_active_pointer_gestures();
        self.request_repaint();
    }
}
