// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Stage 1-5 inspector mutators, live vector-stem transport reconciliation, and workspace
//! preference persistence for `VectraCraftGpuiApp`.

#![forbid(unsafe_code)]

use super::{
    HelpAboutTab, LiveStemStreamBundle, VectraCraftGpuiApp, safe_wrap_index, sanitize_clamped_f32,
    sanitize_clamped_f64, short_sha_prefix,
};
use gpui::Context;
use std::sync::Arc;
use vectracraft_mono::app_session::{ArtifactId, AudioArtifact, DisplayTake};
use vectracraft_mono::book_priors::{RealtimeSliderParams, SoloVectorStem};
use vectracraft_mono::daw_bridge::{EditorTarget, ExportBitDepth};
use vectracraft_mono::pipeline::PluginId;
use vectracraft_mono::region_edit::RegionFixAction;
use vectracraft_mono::reperform::{
    CharacterTarget, NoteEditPatch, NoteSummaryReport, RepickPatch, StraightenMode,
};
use vectracraft_mono::settings_store;
use vectracraft_mono::studio_catalog::{MicAim, MicSlot, Pattern, RoomPreset, SourceCategory};
use vectracraft_mono::visualization::FrequencyScale;

impl VectraCraftGpuiApp {
    // ---------- Inspector Mutators ----------

    pub fn step_source_index(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self.session.sources.len().max(1);
        let next = safe_wrap_index(self.session.selected_source_idx, delta, len);
        self.session.set_source_index(next);
        cx.notify();
    }

    pub fn select_source_category(&mut self, category: SourceCategory, cx: &mut Context<Self>) {
        self.session.select_source_category(category);
        cx.notify();
    }

    pub fn step_source_family(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.session.step_source_family_in_category(delta);
        cx.notify();
    }

    pub fn step_source_within_family(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.session.step_source_within_family(delta);
        cx.notify();
    }

    pub fn set_character_target(&mut self, target: CharacterTarget, cx: &mut Context<Self>) {
        let mut voicing = self.session.voicing.clone();
        voicing.character_target = target;
        self.session.set_voicing(voicing);
        cx.notify();
    }

    pub fn step_profile_guidance(&mut self, delta: f64, cx: &mut Context<Self>) {
        if !delta.is_finite() {
            return;
        }
        let mut voicing = self.session.voicing.clone();
        let base = sanitize_clamped_f64(voicing.profile_guidance_strength, 0.0, 1.0, 0.5);
        voicing.profile_guidance_strength = sanitize_clamped_f64(base + delta, 0.0, 1.0, base);
        self.session.set_voicing(voicing);
        cx.notify();
    }

    pub fn cycle_straighten_mode(&mut self, cx: &mut Context<Self>) {
        let mut voicing = self.session.voicing.clone();
        voicing.straighten_mode = match voicing.straighten_mode {
            StraightenMode::Off => StraightenMode::Light,
            StraightenMode::Light => StraightenMode::Moderate,
            StraightenMode::Moderate => StraightenMode::Off,
        };
        self.session.set_voicing(voicing);
        cx.notify();
    }

    pub fn step_selected_note(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.session.step_selected_note(delta);
        if let Some(n) = self.session.selected_note_summary() {
            let dur = self
                .session
                .active_display_artifact()
                .map(|a| a.duration_s())
                .unwrap_or(0.0);
            if dur > 0.0 {
                self.transport.seek(n.start, dur);
            }
        }
        cx.notify();
    }

    pub fn select_note_region(&mut self, cx: &mut Context<Self>) {
        let Some(note) = self.session.selected_note_summary() else {
            return;
        };
        self.session.set_selection(Some([note.start, note.end]));
        let dur = self
            .session
            .active_display_artifact()
            .map(|a| a.duration_s())
            .unwrap_or(0.0);
        if dur > 0.0 {
            self.transport.seek(note.start, dur);
        }
        cx.notify();
    }

    pub(super) fn current_selected_note_patch_base(
        &self,
    ) -> Option<(NoteSummaryReport, NoteEditPatch)> {
        let note = self.session.selected_note_summary()?;
        let existing = self
            .session
            .render_instructions
            .as_ref()
            .and_then(|instr| instr.note_patches.iter().find(|p| p.index == note.index))
            .cloned()
            .unwrap_or_else(|| NoteEditPatch {
                index: note.index,
                ..Default::default()
            });
        Some((note, existing))
    }

    pub(super) fn submit_note_patch(
        &mut self,
        patch: NoteEditPatch,
        desc: &str,
        cx: &mut Context<Self>,
    ) {
        let note_num = patch.index + 1;
        match self.session.begin_note_patch_dry_request(patch) {
            Ok(spec) => {
                self.last_dry_evidence_reused = Some(true);
                self.error_banner = None;
                self.status_line = format!(
                    "Re-synthesizing Stage 1 dry off-thread after Note {note_num} {desc}..."
                );
                if let Err(err) = self.bridge.submit_dry_regen(spec) {
                    self.error_banner = Some(err.to_string());
                }
            }
            Err(err) => self.error_banner = Some(err),
        }
        cx.notify();
    }

    pub fn scale_selected_note_level(&mut self, scale: f64, cx: &mut Context<Self>) {
        if !scale.is_finite() {
            return;
        }
        let Some((note, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        let base = sanitize_clamped_f64(note.level_scale, 0.0, 2.0, 1.0);
        patch.level_scale = Some(sanitize_clamped_f64(base * scale, 0.0, 2.0, base));
        self.submit_note_patch(patch, "level refinement", cx);
    }

    pub fn adjust_selected_note_pitch_cents(&mut self, delta_cents: f64, cx: &mut Context<Self>) {
        if !delta_cents.is_finite() {
            return;
        }
        let Some((note, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        let base = sanitize_clamped_f64(note.pitch_offset_cents, -2400.0, 2400.0, 0.0);
        patch.pitch_offset_cents = Some(sanitize_clamped_f64(
            base + delta_cents,
            -2400.0,
            2400.0,
            base,
        ));
        self.submit_note_patch(patch, "pitch offset refinement", cx);
    }

    pub fn step_selected_note_center_blend(&mut self, delta: f64, cx: &mut Context<Self>) {
        if !delta.is_finite() {
            return;
        }
        let Some((note, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        let base = sanitize_clamped_f64(note.pitch_center_blend, 0.0, 1.0, 0.0);
        patch.pitch_center_blend = Some(sanitize_clamped_f64(base + delta, 0.0, 1.0, base));
        self.submit_note_patch(patch, "pitch-center pull refinement", cx);
    }

    pub fn scale_selected_note_damping(&mut self, factor: f64, cx: &mut Context<Self>) {
        if !factor.is_finite() {
            return;
        }
        let Some((note, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        let base = sanitize_clamped_f64(note.damping_scale, 0.25, 4.0, 1.0);
        patch.damping_scale = Some(sanitize_clamped_f64(base * factor, 0.25, 4.0, base));
        self.submit_note_patch(patch, "sustain/damping refinement", cx);
    }

    pub fn toggle_selected_note_mute(&mut self, cx: &mut Context<Self>) {
        let Some((note, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        patch.muted = Some(!note.muted);
        self.submit_note_patch(patch, "mute toggle", cx);
    }

    pub fn toggle_selected_note_repick(&mut self, cx: &mut Context<Self>) {
        let Some((note, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        let next_repicks =
            if note.re_picks.is_empty() && note.duration_s.is_finite() && note.duration_s > 0.04 {
                vec![RepickPatch {
                    offset_s: (note.duration_s * 0.5).clamp(0.02, note.duration_s - 0.01),
                    strength: 0.65,
                }]
            } else {
                Vec::new()
            };
        patch.re_picks = Some(next_repicks);
        self.submit_note_patch(patch, "additive re-pick toggle", cx);
    }

    pub fn reset_selected_note_refinement(&mut self, cx: &mut Context<Self>) {
        let Some(note) = self.session.selected_note_summary() else {
            return;
        };
        match self.session.begin_reset_note_patch_dry_request(note.index) {
            Ok(spec) => {
                self.last_dry_evidence_reused = Some(true);
                self.error_banner = None;
                self.status_line = format!(
                    "Resetting Note {} to unrefined Stage 1 reconstruction...",
                    note.index + 1
                );
                if let Err(err) = self.bridge.submit_dry_regen(spec) {
                    self.error_banner = Some(err.to_string());
                }
            }
            Err(err) => self.error_banner = Some(err),
        }
        cx.notify();
    }

    pub fn reset_all_note_refinements(&mut self, cx: &mut Context<Self>) {
        match self.session.begin_reset_all_refinements_dry_request() {
            Ok(spec) => {
                self.last_dry_evidence_reused = Some(true);
                self.error_banner = None;
                self.status_line =
                    "Resetting all manual note refinements to pure Stage 1 reconstruction..."
                        .to_owned();
                if let Err(err) = self.bridge.submit_dry_regen(spec) {
                    self.error_banner = Some(err.to_string());
                }
            }
            Err(err) => self.error_banner = Some(err),
        }
        cx.notify();
    }

    pub fn toggle_checklist_item(&mut self, idx: usize, cx: &mut Context<Self>) {
        let mut c = self.session.dry_review.checklist;
        match idx {
            0 => c.rhythm = !c.rhythm,
            1 => c.phrasing = !c.phrasing,
            2 => c.dynamics = !c.dynamics,
            3 => c.sustain = !c.sustain,
            4 => c.artifact_free = !c.artifact_free,
            _ => {}
        }
        self.session.set_dry_checklist(c);
        cx.notify();
    }

    pub fn set_region_action(&mut self, action: RegionFixAction, cx: &mut Context<Self>) {
        let mut draft = self.session.region_edit_draft.clone();
        draft.action = action;
        self.session.set_region_edit_draft(draft);
        cx.notify();
    }

    pub fn select_middle_quarter(&mut self, cx: &mut Context<Self>) {
        if let Some(dry) = &self.session.dry {
            let d = dry.duration_s();
            self.session.set_selection(Some([d * 0.35, d * 0.60]));
            cx.notify();
        }
    }

    pub fn toggle_mic_stage(&mut self, cx: &mut Context<Self>) {
        self.session.set_mic_enabled(!self.session.mic_enabled);
        cx.notify();
    }

    pub fn step_mic_index(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self.session.mics.len().max(1);
        let cur = self
            .session
            .rig
            .mics
            .get(self.session.rig.selected_mic)
            .map(|m| m.catalog_index)
            .unwrap_or(0);
        let next = safe_wrap_index(cur, delta, len);
        self.session.set_mic_catalog_index(next);
        cx.notify();
    }

    pub fn step_preamp_drive(&mut self, delta: f64, cx: &mut Context<Self>) {
        if !delta.is_finite() {
            return;
        }
        let base = sanitize_clamped_f64(self.session.preamp_drive, 0.0, 1.0, 0.0);
        self.session
            .set_preamp_drive(sanitize_clamped_f64(base + delta, 0.0, 1.0, base));
        cx.notify();
    }

    pub fn toggle_room_stage(&mut self, cx: &mut Context<Self>) {
        self.session.set_room_enabled(!self.session.room_enabled);
        cx.notify();
    }

    pub fn set_room_preset(&mut self, preset: RoomPreset, cx: &mut Context<Self>) {
        self.session.set_room_preset(preset);
        cx.notify();
    }

    // ---------- Validated Native Numeric Stage 3/4 Scene & Multi-Mic Controls (Audit H13) ----------

    pub fn step_room_dim(&mut self, axis: usize, delta_m: f32, cx: &mut Context<Self>) {
        if axis >= 3 || !delta_m.is_finite() {
            return;
        }
        let mut rig = self.session.rig.clone();
        rig.dimensions_m[axis] = (rig.dimensions_m[axis] + delta_m).clamp(1.2, 40.0);
        if let Err(err) = self.session.set_rig(rig) {
            self.error_banner = Some(err);
        } else {
            self.error_banner = None;
        }
        cx.notify();
    }

    pub fn step_source_offset(&mut self, axis: usize, delta_m: f32, cx: &mut Context<Self>) {
        if axis >= 3 || !delta_m.is_finite() {
            return;
        }
        let mut rig = self.session.rig.clone();
        if axis < 2 {
            rig.source_lock_center_xy = false;
        } else {
            rig.source_lock_height_5ft = false;
        }
        let mut pos = rig.source_pos_m();
        pos[axis] += delta_m;
        rig.set_source_pos_m(pos);
        if let Err(err) = self.session.set_rig(rig) {
            self.error_banner = Some(err);
        } else {
            self.error_banner = None;
        }
        cx.notify();
    }

    pub fn step_active_mic_offset(&mut self, axis: usize, delta_m: f32, cx: &mut Context<Self>) {
        if axis >= 3 || !delta_m.is_finite() {
            return;
        }
        let mut rig = self.session.rig.clone();
        let idx = rig.selected_mic.min(rig.mics.len().saturating_sub(1));
        if let Some(slot) = rig.mics.get_mut(idx) {
            slot.offset_m[axis] = (slot.offset_m[axis] + delta_m).clamp(-10.0, 10.0);
        }
        if let Err(err) = self.session.set_rig(rig) {
            self.error_banner = Some(err);
        } else {
            self.error_banner = None;
        }
        cx.notify();
    }

    /// Adjust the selected microphone's yaw (`heading_z_deg`) and pitch (`tilt_x_deg`)
    /// directly via validated `StudioRig` state, disabling auto-follow so manual aim persists (F18).
    pub fn step_active_mic_aim(
        &mut self,
        heading_delta_deg: f32,
        tilt_delta_deg: f32,
        cx: &mut Context<Self>,
    ) {
        if !heading_delta_deg.is_finite() || !tilt_delta_deg.is_finite() {
            return;
        }
        let mut rig = self.session.rig.clone();
        let idx = rig.selected_mic.min(rig.mics.len().saturating_sub(1));
        if let Some(slot) = rig.mics.get_mut(idx) {
            slot.aim.follow_source = false;
            let raw_yaw = f64::from(slot.aim.heading_z_deg) + f64::from(heading_delta_deg);
            let wrapped_yaw = if raw_yaw.is_finite() {
                let w = (raw_yaw + 180.0).rem_euclid(360.0) - 180.0;
                if w == -180.0 && raw_yaw > 0.0 {
                    180.0
                } else {
                    w
                }
            } else {
                0.0
            };
            slot.aim.heading_z_deg = (wrapped_yaw as f32).clamp(-180.0, 180.0);
            let raw_tilt = f64::from(slot.aim.tilt_x_deg) + f64::from(tilt_delta_deg);
            slot.aim.tilt_x_deg = if raw_tilt.is_finite() {
                (raw_tilt as f32).clamp(-89.0, 89.0)
            } else {
                0.0
            };
        }
        if let Err(err) = self.session.set_rig(rig) {
            self.error_banner = Some(err);
        } else {
            self.error_banner = None;
        }
        cx.notify();
    }

    pub fn cycle_active_mic_pattern(&mut self, cx: &mut Context<Self>) {
        let mut rig = self.session.rig.clone();
        let idx = rig.selected_mic.min(rig.mics.len().saturating_sub(1));
        if let Some(slot) = rig.mics.get_mut(idx) {
            slot.pattern_override = match slot.pattern_override {
                None => Some(Pattern::Cardioid),
                Some(Pattern::Cardioid) => Some(Pattern::Omni),
                Some(Pattern::Omni) => Some(Pattern::WideCardioid),
                Some(Pattern::WideCardioid) => Some(Pattern::Supercardioid),
                Some(Pattern::Supercardioid) => Some(Pattern::Hypercardioid),
                Some(Pattern::Hypercardioid) => Some(Pattern::Figure8),
                Some(Pattern::Figure8) => None,
            };
        }
        if let Err(err) = self.session.set_rig(rig) {
            self.error_banner = Some(err);
        } else {
            self.error_banner = None;
        }
        cx.notify();
    }

    pub fn step_selected_mic_slot(&mut self, delta: isize, cx: &mut Context<Self>) {
        let mut rig = self.session.rig.clone();
        if rig.mics.is_empty() {
            return;
        }
        rig.selected_mic = safe_wrap_index(rig.selected_mic, delta, rig.mics.len());
        if let Err(err) = self.session.set_rig(rig) {
            self.error_banner = Some(err);
        } else {
            self.error_banner = None;
        }
        cx.notify();
    }

    pub fn add_mic_slot(&mut self, cx: &mut Context<Self>) {
        let mut rig = self.session.rig.clone();
        if rig.mics.len() >= 4 {
            self.error_banner =
                Some("Maximum 4 microphone slots supported by StudioRig.".to_owned());
            cx.notify();
            return;
        }
        let next_num = rig.mics.len() + 1;
        let offset_x = if next_num.is_multiple_of(2) {
            0.35
        } else {
            -0.35
        };
        rig.mics.push(MicSlot {
            label: format!("Mic {next_num}"),
            catalog_index: 0,
            pattern_override: None,
            offset_m: [offset_x, 0.45, 0.0],
            aim: MicAim::default(),
            enabled: true,
        });
        rig.selected_mic = rig.mics.len() - 1;
        if let Err(err) = self.session.set_rig(rig) {
            self.error_banner = Some(err);
        } else {
            self.error_banner = None;
        }
        cx.notify();
    }

    pub fn remove_active_mic_slot(&mut self, cx: &mut Context<Self>) {
        let mut rig = self.session.rig.clone();
        if rig.mics.len() <= 1 {
            return;
        }
        let idx = rig.selected_mic.min(rig.mics.len() - 1);
        rig.mics.remove(idx);
        rig.selected_mic = idx.min(rig.mics.len() - 1);
        if let Err(err) = self.session.set_rig(rig) {
            self.error_banner = Some(err);
        } else {
            self.error_banner = None;
        }
        cx.notify();
    }

    pub fn cycle_surface_face(&mut self, face_idx: usize, cx: &mut Context<Self>) {
        if face_idx >= 6 || self.session.surfaces.is_empty() {
            return;
        }
        let mut rig = self.session.rig.clone();
        rig.surface_faces[face_idx] =
            (rig.surface_faces[face_idx] + 1) % self.session.surfaces.len();
        if let Err(err) = self.session.set_rig(rig) {
            self.error_banner = Some(err);
        } else {
            self.error_banner = None;
        }
        cx.notify();
    }

    pub fn toggle_plugin_stage(&mut self, cx: &mut Context<Self>) {
        let mut slot = self.session.plugin_slot.clone();
        slot.enabled = !slot.enabled;
        if slot.enabled && slot.plugin_id == PluginId::None {
            slot.plugin_id = PluginId::GentleEq;
        }
        self.session.set_plugin_slot(slot);
        cx.notify();
    }

    pub fn set_plugin_id(&mut self, id: PluginId, cx: &mut Context<Self>) {
        let mut slot = self.session.plugin_slot.clone();
        slot.plugin_id = id;
        self.session.set_plugin_slot(slot);
        cx.notify();
    }

    pub fn step_plugin_eq_low(&mut self, delta_db: f64, cx: &mut Context<Self>) {
        if !delta_db.is_finite() {
            return;
        }
        let mut slot = self.session.plugin_slot.clone();
        let base = sanitize_clamped_f64(slot.eq_low_db, -4.0, 4.0, 0.0);
        slot.eq_low_db = sanitize_clamped_f64(base + delta_db, -4.0, 4.0, base);
        self.session.set_plugin_slot(slot);
        cx.notify();
    }

    pub fn step_plugin_eq_high(&mut self, delta_db: f64, cx: &mut Context<Self>) {
        if !delta_db.is_finite() {
            return;
        }
        let mut slot = self.session.plugin_slot.clone();
        let base = sanitize_clamped_f64(slot.eq_high_db, -4.0, 4.0, 0.0);
        slot.eq_high_db = sanitize_clamped_f64(base + delta_db, -4.0, 4.0, base);
        self.session.set_plugin_slot(slot);
        cx.notify();
    }

    pub fn step_plugin_amount(&mut self, delta: f64, cx: &mut Context<Self>) {
        if !delta.is_finite() {
            return;
        }
        let mut slot = self.session.plugin_slot.clone();
        let base = sanitize_clamped_f64(slot.amount, 0.0, 1.0, 0.5);
        slot.amount = sanitize_clamped_f64(base + delta, 0.0, 1.0, base);
        self.session.set_plugin_slot(slot);
        cx.notify();
    }

    pub fn step_plugin_ceiling_dbfs(&mut self, delta_db: f64, cx: &mut Context<Self>) {
        if !delta_db.is_finite() {
            return;
        }
        let mut slot = self.session.plugin_slot.clone();
        let base = sanitize_clamped_f64(slot.ceiling_dbfs, -6.0, -0.1, -1.0);
        slot.ceiling_dbfs = sanitize_clamped_f64(base + delta_db, -6.0, -0.1, base);
        self.session.set_plugin_slot(slot);
        cx.notify();
    }

    pub fn cycle_daw_target(&mut self, cx: &mut Context<Self>) {
        self.daw_target = match self.daw_target {
            EditorTarget::GenericDaw => EditorTarget::LogicPro,
            EditorTarget::LogicPro => EditorTarget::AdobeAudition,
            EditorTarget::AdobeAudition => EditorTarget::SoundCraft,
            EditorTarget::SoundCraft => EditorTarget::GenericDaw,
        };
        cx.notify();
    }

    pub fn toggle_daw_bit_depth(&mut self, cx: &mut Context<Self>) {
        self.daw_bit_depth = match self.daw_bit_depth {
            ExportBitDepth::Float32 => ExportBitDepth::Int24Tpdf,
            ExportBitDepth::Int24Tpdf => ExportBitDepth::Float32,
        };
        cx.notify();
    }

    pub fn request_vector_stems_prewarm(&mut self) {
        if let Some((basis, prior_id, controls)) = self.session.prewarm_vector_stems_spec() {
            #[cfg(test)]
            let controls = vectracraft_mono::book_priors::HdrSolidGradingControls {
                max_waves_per_slice: 16,
                ..controls
            };
            let _ = self
                .bridge
                .submit_prewarm_vector_stems(basis, prior_id, controls);
        }
    }

    pub(super) fn live_stem_basis_for_active_take(&self) -> Option<ArtifactId> {
        if self.session.display.take == DisplayTake::Dry {
            self.session.cached_hdr_stems_with_basis().map(|(id, _)| id)
        } else {
            None
        }
    }

    pub(super) fn live_stems_for_active_take(&self) -> Option<LiveStemStreamBundle> {
        if self.session.display.take != DisplayTake::Dry {
            return None;
        }
        let (basis_id, stems) = self.session.cached_hdr_stems_with_basis()?;
        Some((basis_id, stems, self.session.realtime_slider_bus()))
    }

    pub(super) fn reconcile_transport_for_active_take(&mut self) {
        let displayed_id = self.session.active_display_artifact().map(|a| a.id);
        let live_basis = self.live_stem_basis_for_active_take();
        self.transport
            .reconcile_displayed_or_live_basis(displayed_id, live_basis);
    }

    pub fn perform_undo(&mut self, cx: &mut Context<Self>) {
        self.active_slider_scrub = None;
        self.dragging_bezier_knot = None;
        self.dragging_bezier_handle = None;
        if self.session.undo() {
            self.bridge.cancel_pending();
            self.reconcile_transport_for_active_take();
            if let Some(dry) = self.session.dry.clone() {
                let max_hz = self.session.display.display_max_hz;
                let _ = self.bridge.submit_overview_visual(dry, max_hz);
                self.request_vector_stems_prewarm();
            }
            self.status_line = "Undo restored prior session & dry audio revision.".to_owned();
            cx.notify();
        } else {
            let _ = self.undo_vocal_stroke_rescue(cx);
        }
    }

    pub fn perform_redo(&mut self, cx: &mut Context<Self>) {
        self.active_slider_scrub = None;
        self.dragging_bezier_knot = None;
        self.dragging_bezier_handle = None;
        if self.session.redo() {
            self.bridge.cancel_pending();
            self.reconcile_transport_for_active_take();
            if let Some(dry) = self.session.dry.clone() {
                let max_hz = self.session.display.display_max_hz;
                let _ = self.bridge.submit_overview_visual(dry, max_hz);
                self.request_vector_stems_prewarm();
            }
            self.status_line = "Redo restored next session & dry audio revision.".to_owned();
            cx.notify();
        } else {
            let _ = self.redo_vocal_stroke_rescue(cx);
        }
    }

    // ---------- Transport & Display-Only Controls (NEVER mutate audio) ----------

    pub fn toggle_playback(&mut self, cx: &mut Context<Self>) {
        let art = self.session.active_display_artifact();
        let live_stems = self.live_stems_for_active_take();
        match self.transport.toggle_with_live_stems(
            art.as_ref(),
            live_stems,
            self.session.selection,
        ) {
            Ok(true) => {
                self.error_banner = None;
                self.status_line = format!("Playing {}...", self.session.display.take.label());
                self.start_playhead_observer(cx);
            }
            Ok(false) => {
                self.status_line = "Playback stopped.".to_owned();
            }
            Err(err) => {
                self.error_banner = Some(err);
            }
        }
        cx.notify();
    }

    pub fn stop_playback(&mut self, cx: &mut Context<Self>) {
        let _ = self.transport.stop();
        self.status_line = "Playback stopped.".to_owned();
        cx.notify();
    }

    pub fn select_take(&mut self, take: DisplayTake, cx: &mut Context<Self>) {
        if self.session.artifact_for_take(take).is_none() {
            return;
        }
        let was_playing = self.transport.is_playing();
        if was_playing {
            let _ = self.transport.stop();
        }
        self.session.display.take = take;
        if was_playing && let Some(a) = self.session.active_display_artifact() {
            let started = if let Some((basis_id, stems, bus)) = self.live_stems_for_active_take() {
                self.transport
                    .play_live_vector_stems(&a, basis_id, stems, bus, self.session.selection)
                    .is_ok()
            } else {
                self.transport
                    .play_artifact(&a, self.session.selection)
                    .is_ok()
            };
            if started {
                self.start_playhead_observer(cx);
            }
        }
        cx.notify();
    }

    pub fn zoom_timeline(&mut self, factor: f64, cx: &mut Context<Self>) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let raw_dur = self
            .session
            .active_display_artifact()
            .map(|a| a.duration_s())
            .filter(|d| d.is_finite() && *d > 0.0)
            .unwrap_or(1.0);
        let dur = raw_dur.max(0.05);
        let [rv0, rv1] = self.session.display.view_range;
        let (v0, v1) = if rv0.is_finite() && rv1.is_finite() {
            let a = rv0.min(rv1).clamp(0.0, dur);
            let b = rv0.max(rv1).clamp(a, dur);
            if b > a { (a, b) } else { (0.0, dur) }
        } else {
            (0.0, dur)
        };
        let center = 0.5 * (v0 + v1);
        let scaled = (v1 - v0) * factor;
        let min_span = 0.02_f64.min(dur);
        let next_span = sanitize_clamped_f64(scaled, min_span, dur, dur);
        let lo = sanitize_clamped_f64(
            center - next_span * 0.5,
            0.0,
            (dur - next_span).max(0.0),
            0.0,
        );
        self.session.display.view_range = [lo, (lo + next_span).min(dur)];
        cx.notify();
    }

    pub fn fit_timeline(&mut self, cx: &mut Context<Self>) {
        let dur = self
            .session
            .active_display_artifact()
            .map(|a| a.duration_s())
            .filter(|d| d.is_finite() && *d > 0.0)
            .unwrap_or(1.0)
            .max(0.05);
        self.session.display.view_range = [0.0, dur];
        cx.notify();
    }

    pub fn toggle_scale(&mut self, cx: &mut Context<Self>) {
        self.session.display.scale = match self.session.display.scale {
            FrequencyScale::Linear => FrequencyScale::Log,
            FrequencyScale::Log => FrequencyScale::Mel,
            FrequencyScale::Mel => FrequencyScale::Linear,
        };
        self.persist_workspace_prefs(cx);
    }

    pub fn set_frequency_scale(&mut self, scale: FrequencyScale, cx: &mut Context<Self>) {
        self.session.display.scale = scale;
        self.persist_workspace_prefs(cx);
    }

    pub fn step_wave_spec_blend(&mut self, delta: f32, cx: &mut Context<Self>) {
        if !delta.is_finite() {
            return;
        }
        let base = sanitize_clamped_f32(self.session.display.wave_spec_blend, 0.0, 1.0, 0.5);
        let next = sanitize_clamped_f32(base + delta, 0.0, 1.0, base);
        self.set_wave_spec_blend(next, cx);
    }

    pub fn set_wave_spec_blend(&mut self, blend: f32, cx: &mut Context<Self>) {
        if !blend.is_finite() {
            return;
        }
        self.session.display.wave_spec_blend = blend.clamp(0.0, 1.0);
        self.session.display.show_waveform = self.session.display.wave_spec_blend < 0.999;
        self.session.display.show_spectrogram = self.session.display.wave_spec_blend > 0.001;
        self.persist_workspace_prefs(cx);
    }

    pub fn step_spectrum_floor_db(&mut self, delta_db: f32, cx: &mut Context<Self>) {
        if !delta_db.is_finite() {
            return;
        }
        let base =
            sanitize_clamped_f32(self.session.display.spectrum_floor_db, -120.0, -40.0, -90.0);
        self.session.display.spectrum_floor_db =
            sanitize_clamped_f32(base + delta_db, -120.0, -40.0, base);
        self.persist_workspace_prefs(cx);
    }

    pub fn cycle_display_max_hz(&mut self, cx: &mut Context<Self>) {
        let cur = self.session.display.display_max_hz;
        self.session.display.display_max_hz = if cur < 400.0 {
            500.0
        } else if cur < 1_000.0 {
            1_500.0
        } else if cur < 3_000.0 {
            4_000.0
        } else if cur < 6_000.0 {
            8_000.0
        } else if cur < 10_000.0 {
            12_000.0
        } else if cur < 16_000.0 {
            20_000.0
        } else if cur < 22_000.0 {
            24_000.0
        } else if cur < 36_000.0 {
            48_000.0
        } else {
            250.0
        };
        self.persist_workspace_prefs(cx);
    }

    pub fn cycle_color_map(&mut self, cx: &mut Context<Self>) {
        self.session.display.color_map = self.session.display.color_map.next();
        self.persist_workspace_prefs(cx);
    }

    pub fn cycle_spectrogram_resolution(&mut self, cx: &mut Context<Self>) {
        self.session.display.spec_resolution = self.session.display.spec_resolution.next();
        self.persist_workspace_prefs(cx);
    }

    pub fn toggle_piano_roll_overlay(&mut self, cx: &mut Context<Self>) {
        self.session.display.show_piano_roll_overlay =
            !self.session.display.show_piano_roll_overlay;
        self.persist_workspace_prefs(cx);
    }

    pub fn toggle_bezier_pitch_overlay(&mut self, cx: &mut Context<Self>) {
        self.session.display.show_bezier_pitch_overlay =
            !self.session.display.show_bezier_pitch_overlay;
        cx.notify();
    }

    pub fn step_book_prior(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.session.step_book_prior(delta);
        self.request_vector_stems_prewarm();
        cx.notify();
    }

    pub fn step_book_prior_family(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.session.step_book_prior_family(delta);
        self.request_vector_stems_prewarm();
        cx.notify();
    }

    pub fn reset_book_prior_auto(&mut self, cx: &mut Context<Self>) {
        self.session.reset_book_prior_to_auto_bridge();
        self.request_vector_stems_prewarm();
        cx.notify();
    }

    pub fn toggle_hdr_solid(&mut self, cx: &mut Context<Self>) {
        self.session
            .set_hdr_solid_enabled(!self.session.hdr_solid_enabled);
        cx.notify();
    }

    pub fn toggle_hdr_trash_solo(&mut self, cx: &mut Context<Self>) {
        self.session.toggle_hdr_trash_bin_solo();
        cx.notify();
    }

    pub fn step_hdr_pluck_snap(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.session.step_hdr_pluck_snap(delta);
        cx.notify();
    }

    pub fn step_hdr_overtone_shimmer(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.session.step_hdr_overtone_shimmer(delta);
        cx.notify();
    }

    pub fn step_hdr_wooden_body(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.session.step_hdr_wooden_body_depth(delta);
        cx.notify();
    }

    pub fn step_hdr_floor_depth(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.session.step_hdr_floor_depth(delta);
        cx.notify();
    }

    pub(super) fn upgrade_or_keep_live_playback_after_slider_change(
        &mut self,
        was_playing: bool,
        mixed_dry: &Arc<AudioArtifact>,
        cx: &mut Context<Self>,
    ) {
        self.reconcile_transport_for_active_take();
        if was_playing && !self.transport.is_playing() {
            let started = if let Some((basis_id, stems, bus)) = self.live_stems_for_active_take() {
                self.transport
                    .play_live_vector_stems(mixed_dry, basis_id, stems, bus, self.session.selection)
                    .is_ok()
            } else {
                self.transport
                    .play_artifact(mixed_dry, self.session.selection)
                    .is_ok()
            };
            if started {
                self.start_playhead_observer(cx);
            }
        }
    }

    pub(super) fn apply_realtime_slider_update(
        &mut self,
        next: RealtimeSliderParams,
        cx: &mut Context<Self>,
    ) {
        let was_playing =
            self.transport.is_playing() && self.session.display.take == DisplayTake::Dry;
        if let Some(mixed_dry) = self.session.set_realtime_sliders(next) {
            let max_hz = self.session.display.display_max_hz;
            let _ = self
                .bridge
                .submit_overview_visual(Arc::clone(&mixed_dry), max_hz);
            self.upgrade_or_keep_live_playback_after_slider_change(was_playing, &mixed_dry, cx);
        }
        cx.notify();
    }

    pub fn begin_realtime_slider_scrub(&mut self, slider_id: &'static str) {
        self.active_slider_scrub = Some(slider_id);
        self.session.begin_realtime_slider_gesture();
    }

    pub(super) fn apply_realtime_slider_scrub(
        &mut self,
        next: RealtimeSliderParams,
        cx: &mut Context<Self>,
    ) {
        let was_playing =
            self.transport.is_playing() && self.session.display.take == DisplayTake::Dry;
        if let Some(mixed_dry) = self.session.scrub_realtime_sliders_live(next) {
            self.upgrade_or_keep_live_playback_after_slider_change(was_playing, &mixed_dry, cx);
        } else {
            self.request_vector_stems_prewarm();
        }
        cx.notify();
    }

    pub fn commit_realtime_slider_scrub(&mut self, cx: &mut Context<Self>) {
        self.active_slider_scrub = None;
        if self.session.commit_realtime_slider_gesture()
            && let Some(dry) = self.session.dry.clone()
        {
            let max_hz = self.session.display.display_max_hz;
            let _ = self.bridge.submit_overview_visual(dry, max_hz);
        }
        cx.notify();
    }

    pub fn scrub_realtime_fullness(&mut self, v: f64, cx: &mut Context<Self>) {
        if !v.is_finite() {
            return;
        }
        let mut next = self.session.realtime_sliders();
        next.fullness_and_depth_0_to_1 = v.clamp(0.0, 1.0);
        self.apply_realtime_slider_scrub(next, cx);
    }

    pub fn scrub_realtime_pluck_clarity(&mut self, v: f64, cx: &mut Context<Self>) {
        if !v.is_finite() {
            return;
        }
        let mut next = self.session.realtime_sliders();
        next.pluck_clarity_0_to_1 = v.clamp(0.0, 1.0);
        self.apply_realtime_slider_scrub(next, cx);
    }

    pub fn scrub_realtime_floor_cleanliness(&mut self, v: f64, cx: &mut Context<Self>) {
        if !v.is_finite() {
            return;
        }
        let mut next = self.session.realtime_sliders();
        next.floor_cleanliness_0_to_1 = v.clamp(0.0, 1.0);
        self.apply_realtime_slider_scrub(next, cx);
    }

    pub fn toggle_solo_removed_air(&mut self, cx: &mut Context<Self>) {
        let mut next = self.session.realtime_sliders();
        next.solo_removed_air = !next.solo_removed_air;
        self.apply_realtime_slider_update(next, cx);
    }

    pub fn set_pro_solo_stem(&mut self, stem: SoloVectorStem, cx: &mut Context<Self>) {
        let mut next = self.session.realtime_sliders();
        next.pro_solo_stem = stem;
        next.solo_removed_air = stem == SoloVectorStem::RemovedAir;
        self.apply_realtime_slider_update(next, cx);
    }

    pub fn clear_thread_box(&mut self, cx: &mut Context<Self>) {
        self.session.set_marquee_hz(None);
        cx.notify();
    }

    pub fn remove_vector_region_pin(&mut self, pin_id: &str, cx: &mut Context<Self>) {
        match self.session.delete_vector_region_pin(pin_id) {
            Ok(restored_dry) => {
                self.reconcile_transport_for_active_take();
                let max_hz = self.session.display.display_max_hz;
                let _ = self
                    .bridge
                    .submit_overview_visual(restored_dry.clone(), max_hz);
                self.request_vector_stems_prewarm();
                self.error_banner = None;
                self.status_line = format!(
                    "Removed touch-up pin {pin_id} and restored region from locked Stage-1 anchor (SHA {}).",
                    short_sha_prefix(&restored_dry.sha256, 12)
                );
            }
            Err(err) => {
                self.error_banner = Some(err);
            }
        }
        cx.notify();
    }

    pub fn apply_vector_touchup(&mut self, cx: &mut Context<Self>) {
        if self.session.dry.is_some() && self.session.display.take != DisplayTake::Dry {
            self.select_take(DisplayTake::Dry, cx);
        }
        self.trigger_region_edit(cx);
    }

    pub fn open_help_modal(&mut self, tab: HelpAboutTab, cx: &mut Context<Self>) {
        self.open_menu = None;
        self.help_modal_tab = Some(tab);
        cx.notify();
    }

    pub fn handle_escape_key(&mut self, cx: &mut Context<Self>) {
        if self.hub.active_modal.is_some() {
            self.close_workstation_modal(cx);
        } else if self.help_modal_tab.is_some() {
            self.help_modal_tab = None;
            cx.notify();
        } else if self.open_menu.is_some() {
            self.open_menu = None;
            cx.notify();
        } else if self.transport.is_playing() {
            self.stop_playback(cx);
        } else if self.session.selection.is_some() || self.session.marquee_hz.is_some() {
            self.session.set_selection(None);
            self.session.set_marquee_hz(None);
            cx.notify();
        }
    }

    pub fn toggle_waveform(&mut self, cx: &mut Context<Self>) {
        if self.session.display.show_waveform && !self.session.display.show_spectrogram {
            return;
        }
        self.session.display.show_waveform = !self.session.display.show_waveform;
        self.persist_workspace_prefs(cx);
    }

    pub fn toggle_spectrogram(&mut self, cx: &mut Context<Self>) {
        if self.session.display.show_spectrogram && !self.session.display.show_waveform {
            return;
        }
        self.session.display.show_spectrogram = !self.session.display.show_spectrogram;
        self.persist_workspace_prefs(cx);
    }

    pub fn toggle_compare_original_and_dry(&mut self, cx: &mut Context<Self>) {
        if self.session.source.is_none() || self.session.dry.is_none() {
            return;
        }
        self.session.display.compare_original_and_dry =
            !self.session.display.compare_original_and_dry;
        cx.notify();
    }

    pub fn toggle_overview_bar(&mut self, cx: &mut Context<Self>) {
        self.session.display.show_overview_bar = !self.session.display.show_overview_bar;
        cx.notify();
    }

    pub fn persist_workspace_prefs(&mut self, cx: &mut Context<Self>) {
        self.settings.workspace.show_waveform = self.session.display.show_waveform;
        self.settings.workspace.show_spectrogram = self.session.display.show_spectrogram;
        self.settings.workspace.wave_spec_blend = self.session.display.wave_spec_blend;
        self.settings.workspace.frequency_scale = match self.session.display.scale {
            FrequencyScale::Linear => "linear".to_owned(),
            FrequencyScale::Log => "log".to_owned(),
            FrequencyScale::Mel => "mel".to_owned(),
        };
        self.settings.workspace.spectrum_floor_db = self.session.display.spectrum_floor_db;
        self.settings.workspace.display_max_hz = self.session.display.display_max_hz;
        self.settings.workspace.color_map = self.session.display.color_map.as_pref_str().to_owned();
        self.settings.workspace.spectrogram_resolution = self
            .session
            .display
            .spec_resolution
            .as_pref_str()
            .to_owned();
        self.settings.workspace.show_piano_roll_overlay =
            self.session.display.show_piano_roll_overlay;
        let _ = settings_store::save_settings(self.settings_dir.as_deref(), self.settings.clone());
        cx.notify();
    }
}
