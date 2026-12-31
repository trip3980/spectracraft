// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Source loading, undo/redo snapshots, studio rig controls, and realtime vector pin spoke.
use super::*;
use crate::digest;

impl AppSession {
    /// Allocate a completion guard for an asynchronous source WAV load so older imports
    /// cannot overwrite a newer import or built-in reference selection (Audit R06).
    pub fn begin_load_wav_guard(&mut self, path: &Path) -> CompletionGuard {
        let seq = self.allocate_request_seq();
        self.latest_load_seq = seq;
        CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: None,
            config_digest: digest::sha256(path.to_string_lossy().as_bytes()),
        }
    }

    /// Validate guard and publish an asynchronously loaded WAV source artifact (Audit R06, H03).
    pub fn publish_loaded_wav(
        &mut self,
        guard: &CompletionGuard,
        path: PathBuf,
        name: String,
        artifact: AudioArtifact,
    ) -> Result<(), StaleCompletionError> {
        self.publish_loaded_wav_with_inspection(guard, path, name, artifact, None)
    }

    /// Validate guard and publish an asynchronously loaded WAV source artifact with header inspection.
    pub fn publish_loaded_wav_with_inspection(
        &mut self,
        guard: &CompletionGuard,
        path: PathBuf,
        name: String,
        artifact: AudioArtifact,
        inspection: Option<ImportInspectionSummary>,
    ) -> Result<(), StaleCompletionError> {
        if guard.session_id != self.session_id {
            return Err(StaleCompletionError::SessionMismatch {
                expected: self.session_id,
                got: guard.session_id,
            });
        }
        if guard.epoch != self.epoch {
            return Err(StaleCompletionError::EpochMismatch {
                expected: self.epoch,
                got: guard.epoch,
            });
        }
        if guard.request_seq < self.latest_load_seq {
            return Err(StaleCompletionError::SupersededRequest {
                latest: self.latest_load_seq,
                got: guard.request_seq,
            });
        }
        let expected_digest = digest::sha256(path.to_string_lossy().as_bytes());
        if guard.config_digest != expected_digest {
            return Err(StaleCompletionError::ConfigChanged {
                expected: expected_digest,
                got: guard.config_digest.clone(),
            });
        }
        self.load_source_artifact_with_inspection(path, name, artifact, inspection);
        Ok(())
    }

    /// Load a validated source WAV artifact, bumping `SessionEpoch` and `latest_load_seq` so
    /// all prior in-flight imports and DSP jobs are rejected at the publication boundary.
    pub fn load_source_artifact(&mut self, path: PathBuf, name: String, artifact: AudioArtifact) {
        self.load_source_artifact_with_inspection(path, name, artifact, None);
    }

    /// Load a validated source WAV artifact with optional pre-computed WAV header inspection.
    pub fn load_source_artifact_with_inspection(
        &mut self,
        path: PathBuf,
        name: String,
        artifact: AudioArtifact,
        inspection: Option<ImportInspectionSummary>,
    ) {
        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.latest_load_seq = self.allocate_request_seq();
        let dur = artifact.duration_s().max(0.01);
        let computed_inspection = inspection.unwrap_or_else(|| {
            compute_import_inspection(&name, &artifact, artifact.channels, 32, "32-bit IEEE Float")
        });
        self.original_source_path = Some(path.clone());
        self.source_path = Some(path);
        self.project_bundle_dir = None;
        self.source_name = Some(name);
        self.fallback_visual_pyramid = Some(build_quick_visual_pyramid(&artifact.samples));
        self.source = Some(Arc::new(artifact));
        self.import_inspection = Some(computed_inspection);
        self.performance = None;
        self.render_instructions = None;
        self.note_summaries = Arc::from([]);
        self.evidence_sha256 = None;
        self.evidence_capability = None;
        self.dry = None;
        self.dry_producing_config = None;
        self.dry_excerpt_span = None;
        self.candidate_preview = None;
        self.capture = None;
        self.capture_producing_config = None;
        self.capture_summary = None;
        self.capture_stale = false;
        self.last_hdr_solid_telemetry = None;
        self.locked_vector_anchor_dry = None;
        self.unmixed_vector_basis_dry = None;
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
        self.realtime_sliders = crate::book_priors::RealtimeSliderParams::default();
        self.realtime_slider_bus.store(self.realtime_sliders);
        self.slider_gesture_origin = None;
        self.knot_gesture_origin = None;
        self.vector_region_pins.clear();
        self.region_edit_draft.pass_step = 1;
        self.selected_note_idx = 0;
        self.selection = None;
        self.marquee_hz = None;
        self.last_region_edit = None;
        self.dry_review.clear();
        self.history.clear();
        self.display.take = DisplayTake::Original;
        self.display.view_range = [0.0, dur];
        self.recompute_vector_diagnostics();
    }

    /// Close the active session cleanly, advancing `SessionEpoch` and clearing loaded audio,
    /// dry/capture revisions, undo history, and human review state without touching disk.
    pub fn close_session(&mut self) {
        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.latest_load_seq = self.allocate_request_seq();
        self.source_path = None;
        self.original_source_path = None;
        self.project_bundle_dir = None;
        self.source_name = None;
        self.source = None;
        self.import_inspection = None;
        self.performance = None;
        self.render_instructions = None;
        self.note_summaries = Arc::from([]);
        self.evidence_sha256 = None;
        self.evidence_capability = None;
        self.dry = None;
        self.dry_producing_config = None;
        self.dry_excerpt_span = None;
        self.candidate_preview = None;
        self.capture = None;
        self.capture_producing_config = None;
        self.capture_summary = None;
        self.capture_stale = false;
        self.last_hdr_solid_telemetry = None;
        self.locked_vector_anchor_dry = None;
        self.unmixed_vector_basis_dry = None;
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
        self.realtime_sliders = crate::book_priors::RealtimeSliderParams::default();
        self.realtime_slider_bus.store(self.realtime_sliders);
        self.slider_gesture_origin = None;
        self.knot_gesture_origin = None;
        self.vector_region_pins.clear();
        self.fallback_visual_pyramid = None;
        self.region_edit_draft.pass_step = 1;
        self.selected_note_idx = 0;
        self.selection = None;
        self.marquee_hz = None;
        self.last_region_edit = None;
        self.dry_review.clear();
        self.history.clear();
        self.display.take = DisplayTake::Original;
        self.display.view_range = [0.0, 1.0];
        self.vector_diagnostics = None;
    }

    /// Record that the active session has been committed into an owned native project bundle
    /// directory (`dir`), updating the active bundle path while preserving `original_source_path` (`A02`).
    pub fn note_project_saved(&mut self, dir: &Path) {
        self.project_bundle_dir = Some(dir.to_path_buf());
        self.source_path = Some(dir.join("source.wav"));
    }

    /// Return all source paths protected against overwrite by ordinary WAV/preset/report/DAW exports (`A02`).
    pub fn protected_source_paths(&self) -> Vec<PathBuf> {
        let mut out = Vec::with_capacity(2);
        if let Some(orig) = &self.original_source_path {
            out.push(orig.clone());
        }
        if let Some(cur) = &self.source_path {
            if !out
                .iter()
                .any(|existing| paths_refer_to_same_file(existing, cur))
            {
                out.push(cur.clone());
            }
        }
        out
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        SessionSnapshot {
            selected_source_idx: self.selected_source_idx,
            book_prior_override_idx: self.book_prior_override_idx,
            voicing: self.voicing.clone(),
            mic_enabled: self.mic_enabled,
            preamp_drive: self.preamp_drive,
            room_enabled: self.room_enabled,
            rig: self.rig.clone(),
            plugin_slot: self.plugin_slot.clone(),
            hdr_solid_enabled: self.hdr_solid_enabled,
            hdr_solid_controls: self.hdr_solid_controls,
            last_hdr_solid_telemetry: self.last_hdr_solid_telemetry,
            locked_vector_anchor_dry: self.locked_vector_anchor_dry.clone(),
            unmixed_vector_basis_dry: self.unmixed_vector_basis_dry.clone(),
            cached_hdr_stems: self.cached_hdr_stems.clone(),
            cached_hdr_stems_basis_id: self.cached_hdr_stems_basis_id,
            cached_hdr_stems_basis_sha256: self.cached_hdr_stems_basis_sha256.clone(),
            realtime_sliders: self.realtime_sliders,
            vector_region_pins: self.vector_region_pins.clone(),
            selection: self.selection,
            marquee_hz: self.marquee_hz,
            region_edit_draft: self.region_edit_draft.clone(),
            dry: self.dry.clone(),
            dry_producing_config: self.dry_producing_config.clone(),
            dry_excerpt_span: self.dry_excerpt_span,
            performance: self.performance.clone(),
            render_instructions: self.render_instructions.clone(),
            note_summaries: self.note_summaries.clone(),
            evidence_sha256: self.evidence_sha256.clone(),
            evidence_capability: self.evidence_capability,
            capture: self.capture.clone(),
            capture_producing_config: self.capture_producing_config.clone(),
            capture_summary: self.capture_summary.clone(),
            capture_stale: self.capture_stale,
            dry_review: self.dry_review.clone(),
        }
    }

    pub(super) fn restore_snapshot(&mut self, snap: SessionSnapshot) {
        // Advance session epoch and latest_load_seq on Undo/Redo restore so any in-flight
        // load or DSP job from before restoration loses publication authority (Audit R06, H03).
        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.latest_load_seq = self.allocate_request_seq();
        self.slider_gesture_origin = None;
        self.knot_gesture_origin = None;
        self.selected_source_idx = snap
            .selected_source_idx
            .min(self.sources.len().saturating_sub(1));
        self.book_prior_override_idx = snap
            .book_prior_override_idx
            .map(|i| i.min(crate::book_priors::CATALOG_204.len().saturating_sub(1)));
        self.voicing = snap.voicing.clone();
        self.reconstruct_draft_seed = self.committed_seed();
        self.reconstruct_draft_voicing = snap.voicing;
        self.mic_enabled = snap.mic_enabled;
        self.preamp_drive = snap.preamp_drive;
        self.room_enabled = snap.room_enabled;
        self.rig = snap.rig;
        self.plugin_slot = snap.plugin_slot;
        self.hdr_solid_enabled = snap.hdr_solid_enabled;
        self.hdr_solid_controls = snap.hdr_solid_controls;
        self.last_hdr_solid_telemetry = snap.last_hdr_solid_telemetry;
        self.locked_vector_anchor_dry = snap.locked_vector_anchor_dry;
        self.unmixed_vector_basis_dry = snap.unmixed_vector_basis_dry;
        self.cached_hdr_stems = snap.cached_hdr_stems;
        self.cached_hdr_stems_basis_id = snap.cached_hdr_stems_basis_id;
        self.cached_hdr_stems_basis_sha256 = snap.cached_hdr_stems_basis_sha256;
        self.realtime_sliders = snap.realtime_sliders;
        self.realtime_slider_bus.store(self.realtime_sliders);
        self.vector_region_pins = snap.vector_region_pins;
        self.selection = snap.selection;
        self.marquee_hz = snap.marquee_hz;
        self.region_edit_draft = snap.region_edit_draft;
        self.dry = snap.dry;
        self.fallback_visual_pyramid = self
            .dry
            .as_ref()
            .or(self.source.as_ref())
            .map(|a| build_quick_visual_pyramid(&a.samples));
        self.dry_producing_config = snap.dry_producing_config;
        self.dry_excerpt_span = snap.dry_excerpt_span;
        self.candidate_preview = None;
        self.performance = snap.performance;
        self.render_instructions = snap.render_instructions;
        self.note_summaries = snap.note_summaries;
        self.evidence_sha256 = snap.evidence_sha256;
        self.evidence_capability = snap.evidence_capability;
        self.capture = snap.capture;
        self.capture_producing_config = snap.capture_producing_config;
        self.capture_summary = snap.capture_summary;
        self.capture_stale = snap.capture_stale;
        self.dry_review = snap.dry_review;
        if self.display.take == DisplayTake::CandidatePreview {
            self.display.take = if self.dry.is_some() {
                DisplayTake::Dry
            } else {
                DisplayTake::Original
            };
        }
        self.recompute_capture_staleness();
    }

    pub(super) fn recompute_capture_staleness(&mut self) {
        let Some(cap) = &self.capture else {
            self.capture_stale = false;
            return;
        };
        let dry_matches = self
            .dry
            .as_ref()
            .map(|d| cap.parent_id == Some(d.id))
            .unwrap_or(false);
        let cfg_matches = cap.config_digest == self.post_dry_config_digest();
        self.capture_stale = !(dry_matches && cfg_matches);
    }

    /// Undo to the previous state, restoring actual `Arc<AudioArtifact>` dry audio.
    /// Does not modify the original source or display/transport clocks.
    pub fn undo(&mut self) -> bool {
        let current = self.snapshot();
        let Some(prev) = self.history.undo(current) else {
            return false;
        };
        self.restore_snapshot(prev);
        self.recompute_vector_diagnostics();
        true
    }

    /// Redo to the next state, restoring actual `Arc<AudioArtifact>` dry audio.
    pub fn redo(&mut self) -> bool {
        let current = self.snapshot();
        let Some(next) = self.history.redo(current) else {
            return false;
        };
        self.restore_snapshot(next);
        self.recompute_vector_diagnostics();
        true
    }

    // ---------- Stage configuration mutators (push undo snapshot & mark stale capture) ----------

    pub fn set_source_index(&mut self, idx: usize) {
        let clamped = idx.min(self.sources.len().saturating_sub(1));
        if clamped == self.selected_source_idx {
            return;
        }
        self.history.push(self.snapshot());
        self.selected_source_idx = clamped;
        self.rig.source_index = clamped;
        if self.book_prior_override_idx.is_none() {
            self.invalidate_cached_hdr_stems();
        }
        self.recompute_capture_staleness();
    }

    /// Cascading navigation Step 1: switch to the first catalog entry in `category` if not already in `category`.
    pub fn select_source_category(&mut self, category: crate::studio_catalog::SourceCategory) {
        if self.current_source_entry().category == category {
            return;
        }
        if let Some((idx, _)) = self
            .sources
            .iter()
            .enumerate()
            .find(|(_, s)| s.category == category)
        {
            self.set_source_index(idx);
        }
    }

    /// Cascading navigation Step 2: cycle distinct `family` groups within the current `SourceCategory`.
    pub fn step_source_family_in_category(&mut self, delta: isize) {
        let cur = self.current_source_entry();
        let category = cur.category;
        let families =
            crate::studio_catalog::catalog_families_for_category(&self.sources, category);
        if families.len() <= 1 {
            return;
        }
        let pos = families.iter().position(|f| f == &cur.family).unwrap_or(0);
        let span = families.len() as isize;
        let next_pos = ((pos as isize) + delta.rem_euclid(span)).rem_euclid(span) as usize;
        let target_family = &families[next_pos];
        if let Some((idx, _)) = crate::studio_catalog::catalog_sources_for_category_and_family(
            &self.sources,
            category,
            target_family,
        )
        .first()
        {
            self.set_source_index(*idx);
        }
    }

    /// Cascading navigation Step 3: cycle sources within the current `(SourceCategory, family)` group.
    pub fn step_source_within_family(&mut self, delta: isize) {
        let cur = self.current_source_entry();
        let members = crate::studio_catalog::catalog_sources_for_category_and_family(
            &self.sources,
            cur.category,
            &cur.family,
        );
        if members.len() <= 1 {
            return;
        }
        let pos = members
            .iter()
            .position(|(idx, _)| *idx == self.selected_source_idx)
            .unwrap_or(0);
        let span = members.len() as isize;
        let next_pos = ((pos as isize) + delta.rem_euclid(span)).rem_euclid(span) as usize;
        self.set_source_index(members[next_pos].0);
    }

    pub fn set_voicing(&mut self, mut voicing: VoicingControls) {
        voicing.profile_guidance_strength = if voicing.profile_guidance_strength.is_finite() {
            voicing.profile_guidance_strength.clamp(0.0, 1.0)
        } else {
            0.0
        };
        voicing.noise_reduction_override = voicing
            .noise_reduction_override
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0.0, 1.0));
        voicing.smooth_hf_override = voicing
            .smooth_hf_override
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0.0, 1.0));
        voicing.pitch_interpretation = voicing.pitch_interpretation.validated();
        voicing.render_seed_override = voicing.render_seed_override.map(|s| s.max(1));
        if self.voicing == voicing {
            self.reconstruct_draft_voicing = voicing;
            return;
        }
        self.history.push(self.snapshot());
        self.voicing = voicing.clone();
        self.reconstruct_draft_seed = self.committed_seed();
        self.reconstruct_draft_voicing = voicing;
        if let Some(perf) = &self.performance {
            self.note_summaries =
                Arc::from(perf.summarize_notes_with_context(
                    &self.voicing,
                    self.render_instructions.as_deref(),
                ));
        }
    }

    /// Return the active committed Stage 1 synthesis seed (`1` = canonical engine default).
    pub fn committed_seed(&self) -> u64 {
        self.voicing.render_seed_override.unwrap_or(1).max(1)
    }

    /// Update the uncommitted Render/Reconstruct draft seed (`1` = canonical engine default, `> 1` = explicit override)
    /// without mutating committed `session.voicing`, `session.dry`, or `SessionHistory`.
    pub fn set_reconstruct_draft_seed(&mut self, seed: u64) {
        let clamped = seed.max(1);
        self.reconstruct_draft_seed = clamped;
        self.reconstruct_draft_voicing.render_seed_override = (clamped != 1).then_some(clamped);
    }

    /// Update the uncommitted Render/Reconstruct draft voicing without mutating `session.voicing`,
    /// `session.dry`, or `SessionHistory` (used prior to transactional `Preview` / `Apply`).
    pub fn set_reconstruct_draft_voicing(&mut self, mut draft: VoicingControls) {
        if !draft.profile_guidance_strength.is_finite() {
            draft.profile_guidance_strength = 0.0;
        }
        draft.profile_guidance_strength = draft.profile_guidance_strength.clamp(0.0, 1.0);
        draft.pitch_interpretation = draft.pitch_interpretation.validated();
        let eff_seed = draft
            .render_seed_override
            .unwrap_or(self.reconstruct_draft_seed)
            .max(1);
        self.reconstruct_draft_seed = eff_seed;
        draft.render_seed_override = (eff_seed != 1).then_some(eff_seed);
        self.reconstruct_draft_voicing = draft;
    }

    /// Returns true if uncommitted Render/Reconstruct draft voicing differs from committed `session.voicing`
    /// or an uncommitted `candidate_preview` is pending `Apply` / `Cancel`.
    pub fn has_pending_reconstruct_changes(&self) -> bool {
        self.candidate_preview.is_some()
            || self.reconstruct_draft_voicing != self.voicing
            || self.reconstruct_draft_seed != self.committed_seed()
    }

    pub fn set_mic_enabled(&mut self, enabled: bool) {
        if self.mic_enabled == enabled {
            return;
        }
        self.history.push(self.snapshot());
        self.mic_enabled = enabled;
        self.recompute_capture_staleness();
    }

    pub fn set_preamp_drive(&mut self, drive: f64) {
        if !drive.is_finite() {
            return;
        }
        let clamped = drive.clamp(0.0, 1.0);
        if (self.preamp_drive - clamped).abs() < 1e-6 {
            return;
        }
        self.history.push(self.snapshot());
        self.preamp_drive = clamped;
        self.recompute_capture_staleness();
    }

    pub fn set_room_enabled(&mut self, enabled: bool) {
        if self.room_enabled == enabled {
            return;
        }
        self.history.push(self.snapshot());
        self.room_enabled = enabled;
        self.recompute_capture_staleness();
    }

    pub fn set_room_preset(&mut self, preset: RoomPreset) {
        if self.rig.room_preset == preset {
            return;
        }
        self.history.push(self.snapshot());
        self.rig.apply_preset(preset);
        self.recompute_capture_staleness();
    }

    pub fn set_mic_catalog_index(&mut self, mic_idx: usize) {
        let clamped = mic_idx.min(self.mics.len().saturating_sub(1));
        let slot_idx = self
            .rig
            .selected_mic
            .min(self.rig.mics.len().saturating_sub(1));
        if self.rig.mics.get(slot_idx).map(|m| m.catalog_index) == Some(clamped) {
            return;
        }
        self.history.push(self.snapshot());
        if let Some(slot) = self.rig.mics.get_mut(slot_idx) {
            slot.catalog_index = clamped;
        }
        self.recompute_capture_staleness();
    }

    /// Replace the Stage 3/4 studio rig geometry, multi-mic slots, or surface materials after
    /// strict `StudioRig::validate` bounds checking, recording an Undo snapshot (Audit H13).
    pub fn set_rig(&mut self, mut rig: StudioRig) -> Result<(), String> {
        rig.source_index = self.selected_source_idx;
        rig.validate(self.sources.len(), self.mics.len(), self.surfaces.len())
            .map_err(|e| e.to_string())?;
        if self.rig == rig {
            return Ok(());
        }
        self.history.push(self.snapshot());
        self.rig = rig;
        self.recompute_capture_staleness();
        Ok(())
    }

    pub fn set_plugin_slot(&mut self, mut plugin_slot: PluginSlotConfig) {
        plugin_slot.eq_low_db = if plugin_slot.eq_low_db.is_finite() {
            plugin_slot.eq_low_db.clamp(-6.0, 6.0)
        } else {
            0.0
        };
        plugin_slot.eq_high_db = if plugin_slot.eq_high_db.is_finite() {
            plugin_slot.eq_high_db.clamp(-6.0, 6.0)
        } else {
            0.0
        };
        plugin_slot.amount = if plugin_slot.amount.is_finite() {
            plugin_slot.amount.clamp(0.0, 1.0)
        } else {
            0.45
        };
        plugin_slot.ceiling_dbfs = if plugin_slot.ceiling_dbfs.is_finite() {
            plugin_slot.ceiling_dbfs.clamp(-6.0, -0.1)
        } else {
            -1.0
        };
        if self.plugin_slot == plugin_slot {
            return;
        }
        self.history.push(self.snapshot());
        self.plugin_slot = plugin_slot;
        self.recompute_capture_staleness();
    }

    pub fn set_selection(&mut self, selection: Option<[f64; 2]>) {
        if let Some([a, b]) = selection {
            if !a.is_finite() || !b.is_finite() {
                return;
            }
        }
        self.selection = selection.map(|[a, b]| {
            let lo = a.min(b).max(0.0);
            let hi = a.max(b).max(lo);
            [lo, hi]
        });
        if let Some([s0, s1]) = self.selection {
            self.region_edit_draft.start_s = s0;
            self.region_edit_draft.end_s = s1;
        }
    }

    pub fn set_marquee_hz(&mut self, marquee_hz: Option<[f64; 2]>) {
        if let Some([a, b]) = marquee_hz {
            if !a.is_finite() || !b.is_finite() {
                return;
            }
        }
        self.marquee_hz = marquee_hz.map(|[a, b]| {
            let lo = a.min(b).max(0.0);
            let hi = a.max(b).max(lo + 1.0);
            [lo, hi]
        });
        match self.marquee_hz {
            Some([lo, hi]) => {
                self.region_edit_draft.kind = "marquee".into();
                self.region_edit_draft.min_hz = Some(lo);
                self.region_edit_draft.max_hz = Some(hi);
            }
            None => {
                self.region_edit_draft.kind = "range".into();
                self.region_edit_draft.min_hz = None;
                self.region_edit_draft.max_hz = None;
            }
        }
    }

    pub fn set_region_edit_draft(&mut self, mut draft: DryRegionEdit) {
        draft.id = draft
            .id
            .chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .trim()
            .chars()
            .take(64)
            .collect();
        draft.kind = draft
            .kind
            .chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .trim()
            .chars()
            .take(32)
            .collect();
        if draft.kind.is_empty() {
            draft.kind = "range".to_owned();
        }
        draft.note = draft
            .note
            .chars()
            .filter(|c| !c.is_control())
            .take(512)
            .collect();
        let raw_s0 = if draft.start_s.is_finite() {
            draft.start_s.max(0.0)
        } else {
            0.0
        };
        let raw_s1 = if draft.end_s.is_finite() {
            draft.end_s.max(0.0)
        } else {
            raw_s0
        };
        draft.start_s = raw_s0.min(raw_s1);
        draft.end_s = raw_s0.max(raw_s1);
        match (draft.min_hz, draft.max_hz) {
            (Some(lo), Some(hi)) if lo.is_finite() && hi.is_finite() => {
                let flo = lo.min(hi).max(0.0);
                let fhi = lo.max(hi).max(flo + 1.0);
                draft.min_hz = Some(flo);
                draft.max_hz = Some(fhi);
            }
            (Some(lo), None) if lo.is_finite() => {
                draft.min_hz = Some(lo.max(0.0));
                draft.max_hz = None;
            }
            (None, Some(hi)) if hi.is_finite() && hi > 0.0 => {
                draft.min_hz = None;
                draft.max_hz = Some(hi);
            }
            _ => {
                draft.min_hz = None;
                draft.max_hz = None;
            }
        }
        draft.strength = if draft.strength.is_finite() {
            draft.strength.clamp(0.0, 1.0)
        } else {
            0.5
        };
        draft.crossfade_ms = if draft.crossfade_ms.is_finite() {
            draft.crossfade_ms.clamp(4.0, 60.0)
        } else {
            12.0
        };
        draft.pass_step = draft.pass_step.clamp(1, 8);
        self.region_edit_draft = draft;
    }

    pub fn realtime_sliders(&self) -> crate::book_priors::RealtimeSliderParams {
        self.realtime_sliders
    }

    pub fn realtime_slider_bus(&self) -> Arc<crate::platform::AtomicRealtimeSliderBus> {
        self.realtime_slider_bus.clone()
    }

    pub fn cached_hdr_stems_with_basis(
        &self,
    ) -> Option<(
        ArtifactId,
        Arc<crate::book_priors::hdr_solid_pipeline::CachedHdrVectorStems>,
    )> {
        Some((
            self.cached_hdr_stems_basis_id?,
            self.cached_hdr_stems.as_ref()?.clone(),
        ))
    }

    /// Return verified `CachedHdrVectorStems` matching the active dry artifact's basis, sample rate,
    /// and frame count so DAW interchange bundle exports include all Law-29 physical vector stems.
    pub fn active_cached_hdr_stems_for_daw_export(
        &self,
    ) -> Option<Arc<crate::book_priors::hdr_solid_pipeline::CachedHdrVectorStems>> {
        let dry = self.dry.as_ref()?;
        let stems = self.cached_hdr_stems.as_ref()?.clone();
        if stems.sample_rate != dry.sample_rate || stems.len() != dry.frames {
            return None;
        }
        let expected_basis = self
            .unmixed_vector_basis_dry
            .as_ref()
            .unwrap_or(dry)
            .sha256
            .as_str();
        if self.cached_hdr_stems_basis_sha256.as_deref() != Some(expected_basis) {
            return None;
        }
        Some(stems)
    }

    /// Whether DAW interchange exports should also write the optional `vector_removed_air` stem
    /// alongside the 4 musical Law-29 vector layers.
    pub fn daw_export_include_removed_air(&self) -> bool {
        self.realtime_sliders.solo_removed_air
            || self.realtime_sliders.pro_solo_stem == crate::book_priors::SoloVectorStem::RemovedAir
    }

    /// Return the off-thread background worker input specification `(basis_artifact, book_prior_id, controls)`
    /// needed to pre-warm `CachedHdrVectorStems` when the current dry basis does not have warm stems yet.
    pub fn prewarm_vector_stems_spec(
        &self,
    ) -> Option<(
        Arc<AudioArtifact>,
        String,
        crate::book_priors::HdrSolidGradingControls,
    )> {
        let basis = self
            .unmixed_vector_basis_dry
            .clone()
            .or_else(|| self.dry.clone())
            .or_else(|| self.locked_vector_anchor_dry.clone())?;
        if self.cached_hdr_stems.is_some()
            && self.cached_hdr_stems_basis_sha256.as_deref() == Some(basis.sha256.as_str())
        {
            return None;
        }
        let mut controls = self.hdr_solid_controls;
        controls.max_waves_per_slice = controls.max_waves_per_slice.clamp(16, 400);
        Some((basis, self.resolved_book_prior().id.to_owned(), controls))
    }

    /// Publish off-thread pre-warmed `CachedHdrVectorStems` onto the session if `basis_sha256`
    /// still matches the active dry basis. If the engineer scrubbed sliders while stems were
    /// warming in the background, immediately materializes the mixed dry buffer in `< 0.5 ms`.
    pub fn publish_prewarmed_vector_stems(
        &mut self,
        basis_artifact_id: ArtifactId,
        basis_sha256: &str,
        stems: Arc<crate::book_priors::hdr_solid_pipeline::CachedHdrVectorStems>,
    ) -> bool {
        let expected_basis = self
            .unmixed_vector_basis_dry
            .as_ref()
            .or(self.dry.as_ref())
            .or(self.locked_vector_anchor_dry.as_ref());
        let Some(basis) = expected_basis else {
            return false;
        };
        if basis.sha256 != basis_sha256 {
            return false;
        }
        let needs_deferred_mix = self.dry.as_ref().is_some_and(|d| d.sha256 == basis_sha256)
            && self.realtime_sliders != crate::book_priors::RealtimeSliderParams::default();
        self.last_hdr_solid_telemetry = Some(stems.telemetry);
        self.cached_hdr_stems_basis_id = Some(basis_artifact_id);
        self.cached_hdr_stems_basis_sha256 = Some(basis_sha256.to_owned());
        self.cached_hdr_stems = Some(stems.clone());
        if needs_deferred_mix {
            let _ = self.mix_dry_from_warm_stems(&stems, self.realtime_sliders);
        }
        true
    }

    pub fn visual_bloom_pyramid(&self) -> Option<&crate::book_priors::VisualBloomEnvelopePyramid> {
        if let Some(stems) = &self.cached_hdr_stems {
            Some(&stems.visual_pyramid_1200)
        } else {
            self.fallback_visual_pyramid.as_ref()
        }
    }

    pub fn vector_region_pins(&self) -> &[VectorRegionPin] {
        &self.vector_region_pins
    }

    /// Return the latest `VectorRegionPin` overlapping the active selection / marquee, if any.
    pub fn active_overlapping_vector_pin(&self) -> Option<&VectorRegionPin> {
        let [s0, s1] = self.selection?;
        let (flo, fhi) = match self.marquee_hz {
            Some([a, b]) => (Some(a), Some(b)),
            None => (None, None),
        };
        self.vector_region_pins.iter().rev().find(|pin| {
            ((pin.start_s - s0).abs() < 1.0e-6
                && (pin.end_s - s1).abs() < 1.0e-6
                && pin.min_hz == flo
                && pin.max_hz == fhi)
                || region_pin_overlaps_60pct(pin, s0, s1, flo, fhi)
        })
    }

    /// Focus an existing `VectorRegionPin` on the canvas/inspector by restoring its exact
    /// `[start_s, end_s]`, `marquee_hz`, `action`, `strength`, and `pass_step` into the draft state.
    pub fn focus_vector_region_pin(&mut self, pin_id: &str) -> bool {
        let Some(pin) = self
            .vector_region_pins
            .iter()
            .find(|p| p.pin_id == pin_id)
            .cloned()
        else {
            return false;
        };
        self.set_selection(Some([pin.start_s, pin.end_s]));
        match (pin.min_hz, pin.max_hz) {
            (Some(lo), Some(hi)) => self.set_marquee_hz(Some([lo, hi])),
            _ => self.set_marquee_hz(None),
        }
        self.region_edit_draft.id = pin.pin_id;
        self.region_edit_draft.action = pin.action;
        self.region_edit_draft.strength = pin.strength;
        self.region_edit_draft.pass_step = pin.pass_step;
        true
    }

    /// Remove `pin_id` from `vector_region_pins` and non-destructively restore its region from
    /// `locked_vector_anchor_dry` with a 12 ms raised-cosine boundary taper (and zero-phase
    /// RBJ bandpass isolation when another pin overlaps in time), keeping outside samples
    /// 100% bit-identical and recording a reversible `SessionHistory` entry.
    pub fn delete_vector_region_pin(&mut self, pin_id: &str) -> Result<Arc<AudioArtifact>, String> {
        let pin_idx = self
            .vector_region_pins
            .iter()
            .position(|p| p.pin_id == pin_id)
            .ok_or_else(|| format!("Touch-up pin '{pin_id}' not found"))?;
        let pin = self.vector_region_pins[pin_idx].clone();
        let cur_basis = self
            .unmixed_vector_basis_dry
            .as_ref()
            .or(self.dry.as_ref())
            .ok_or_else(|| "No dry take available to restore pin from".to_owned())?
            .clone();
        let parent_id = self.dry.as_ref().map(|d| d.id).or(Some(cur_basis.id));
        let anchor = self
            .locked_vector_anchor_dry
            .as_ref()
            .ok_or_else(|| "Locked Stage-1 vector anchor missing".to_owned())?
            .clone();
        if anchor.sample_rate != cur_basis.sample_rate || anchor.frames != cur_basis.frames {
            return Err("Locked vector anchor dimensions do not match active dry take".to_owned());
        }

        let rate = cur_basis.sample_rate;
        let fs_clamped = f64::from(rate.clamp(8_000, 192_000));
        let n = cur_basis.frames;
        if n < 4 {
            return Err("Pin span maps to zero audio frames".to_owned());
        }
        let pin_0 = pin.start_s.min(pin.end_s).max(0.0);
        let pin_1 = pin.end_s.max(pin.start_s).max(pin_0 + 0.002);
        let i0 = ((pin_0 * fs_clamped).round() as usize).min(n - 2);
        let i1 = ((pin_1 * fs_clamped).round() as usize).clamp(i0 + 2, n);

        let other_pin_overlaps_time =
            self.vector_region_pins
                .iter()
                .enumerate()
                .any(|(idx, other)| {
                    if idx == pin_idx {
                        return false;
                    }
                    let o0 = other.start_s.min(other.end_s).max(0.0);
                    let o1 = other.end_s.max(other.start_s).max(o0 + 0.002);
                    o1.min(pin_1) > o0.max(pin_0)
                });

        let mut restored = cur_basis.samples.to_vec();
        if !other_pin_overlaps_time {
            restored[i0..i1].copy_from_slice(&anchor.samples[i0..i1]);
        } else {
            let seg_len = i1 - i0;
            let xfade = ((0.012 * f64::from(rate)).round() as usize).min(seg_len / 3);
            let raw_delta: Vec<f32> = (i0..i1)
                .map(|k| (f64::from(anchor.samples[k]) - f64::from(cur_basis.samples[k])) as f32)
                .collect();
            let eff_delta = match (pin.min_hz, pin.max_hz) {
                (Some(flo), Some(fhi)) if flo.is_finite() && fhi.is_finite() && fhi > flo => {
                    apply_zero_phase_rbj_bandpass(&raw_delta, rate, flo, fhi)
                }
                _ => raw_delta,
            };

            for (local_idx, &d) in eff_delta.iter().enumerate() {
                let mut w = 1.0_f64;
                if xfade > 0 && i0 > 0 && local_idx < xfade {
                    let phase = std::f64::consts::PI * (local_idx as f64) / (xfade as f64);
                    w *= 0.5 * (1.0 - phase.cos());
                }
                if xfade > 0 && i1 < n && local_idx >= seg_len - xfade {
                    let rem = (seg_len - 1).saturating_sub(local_idx);
                    let phase = std::f64::consts::PI * (rem as f64) / (xfade as f64);
                    w *= 0.5 * (1.0 - phase.cos());
                }
                restored[i0 + local_idx] =
                    (f64::from(cur_basis.samples[i0 + local_idx]) + w * f64::from(d)) as f32;
            }
        }

        let cfg_digest =
            digest::sha256(format!("delete-pin:{pin_id}:{}", cur_basis.sha256).as_bytes());
        let id = self.allocate_artifact_id();
        let artifact = AudioArtifact::new_mono(
            id,
            if self.vector_region_pins.len() <= 1 {
                AudioOrigin::Stage1Dry
            } else {
                AudioOrigin::Stage2SurgicalDry
            },
            rate,
            restored,
            parent_id,
            cfg_digest,
        )?;
        let arc = Arc::new(artifact);

        self.history.push(self.snapshot());
        self.vector_region_pins.remove(pin_idx);
        self.region_edit_draft.pass_step = self.next_touchup_pass_step();
        self.candidate_preview = None;
        self.dry = Some(arc.clone());
        self.unmixed_vector_basis_dry = Some(arc.clone());
        self.fallback_visual_pyramid = Some(build_quick_visual_pyramid(&arc.samples));
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
        self.dry_review.clear();
        self.recompute_capture_staleness();
        self.display.take = DisplayTake::Dry;
        self.recompute_vector_diagnostics();
        Ok(arc)
    }

    pub(super) fn commit_stage1_locked_anchor_and_stems(
        &mut self,
        committed_dry: &Arc<AudioArtifact>,
    ) {
        self.locked_vector_anchor_dry = Some(committed_dry.clone());
        self.unmixed_vector_basis_dry = Some(committed_dry.clone());
        self.vector_region_pins.clear();
        self.region_edit_draft.pass_step = 1;
        self.fallback_visual_pyramid = Some(build_quick_visual_pyramid(&committed_dry.samples));
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
    }

    pub(super) fn mix_dry_from_warm_stems(
        &mut self,
        stems: &crate::book_priors::hdr_solid_pipeline::CachedHdrVectorStems,
        clean: crate::book_priors::RealtimeSliderParams,
    ) -> Option<Arc<AudioArtifact>> {
        self.hdr_solid_controls.solo_discarded_trash_bin = clean.solo_removed_air
            || clean.pro_solo_stem == crate::book_priors::SoloVectorStem::RemovedAir;
        let mixed =
            crate::book_priors::AcousticHdrSolidPipeline::mix_realtime_from_stems(stems, &clean);
        let parent_id = self
            .cached_hdr_stems_basis_id
            .or_else(|| self.locked_vector_anchor_dry.as_ref().map(|a| a.id))
            .or_else(|| self.source.as_ref().map(|s| s.id));
        let cfg_digest = config_digest(&clean);
        let id = self.allocate_artifact_id();
        let artifact = AudioArtifact::new_mono(
            id,
            AudioOrigin::Stage1Dry,
            stems.sample_rate,
            mixed,
            parent_id,
            cfg_digest,
        )
        .ok()?;
        let arc = Arc::new(artifact);
        self.dry = Some(arc.clone());
        self.dry_review.clear();
        self.recompute_capture_staleness();
        if self.display.take != DisplayTake::Capture {
            self.display.take = DisplayTake::Dry;
        }
        Some(arc)
    }

    /// Capture the pre-drag snapshot before a continuous real-time slider drag gesture so
    /// multiple drag ticks coalesce into a single Undo/Redo entry on mouse release.
    pub fn begin_realtime_slider_gesture(&mut self) {
        if self.slider_gesture_origin.is_none() {
            self.slider_gesture_origin = Some(self.snapshot());
        }
    }

    /// Live-scrub `RealtimeSliderParams` during an interactive drag gesture: updates
    /// `AtomicRealtimeSliderBus` immediately for `< 5.4 ms` gapless audio playback and mixes
    /// `dry` in `< 0.5 ms` whenever `cached_hdr_stems` is warm, never stalling the UI thread
    /// or spamming per-tick `SessionHistory` snapshots.
    pub fn scrub_realtime_sliders_live(
        &mut self,
        sliders: crate::book_priors::RealtimeSliderParams,
    ) -> Option<Arc<AudioArtifact>> {
        self.begin_realtime_slider_gesture();
        let clean = sanitize_realtime_sliders(sliders);
        self.realtime_sliders = clean;
        self.realtime_slider_bus.store(clean);
        self.hdr_solid_controls.solo_discarded_trash_bin = clean.solo_removed_air
            || clean.pro_solo_stem == crate::book_priors::SoloVectorStem::RemovedAir;
        let stems = self.cached_hdr_stems.clone()?;
        self.mix_dry_from_warm_stems(&stems, clean)
    }

    /// Commit an active real-time slider drag gesture as a single coalesced Undo/Redo entry.
    pub fn commit_realtime_slider_gesture(&mut self) -> bool {
        let Some(origin) = self.slider_gesture_origin.take() else {
            return false;
        };
        if self.snapshot() != origin {
            self.history.push(origin);
            self.recompute_vector_diagnostics();
            true
        } else {
            false
        }
    }

    /// Synchronously evaluates `RealtimeSliderParams` against `cached_hdr_stems` in `< 1 ms`
    /// without spawning a background worker job and without overwriting `locked_vector_anchor_dry`.
    pub fn set_realtime_sliders(
        &mut self,
        sliders: crate::book_priors::RealtimeSliderParams,
    ) -> Option<Arc<AudioArtifact>> {
        let clean = sanitize_realtime_sliders(sliders);
        self.slider_gesture_origin = None;

        if self.cached_hdr_stems.is_none() {
            let basis_opt = self
                .unmixed_vector_basis_dry
                .clone()
                .or_else(|| self.dry.clone())
                .or_else(|| self.locked_vector_anchor_dry.clone());
            if let Some(basis) = basis_opt {
                if self.realtime_sliders != clean {
                    self.history.push(self.snapshot());
                    self.realtime_sliders = clean;
                }
                if self.locked_vector_anchor_dry.is_none() {
                    self.locked_vector_anchor_dry = Some(basis.clone());
                }
                if self.unmixed_vector_basis_dry.is_none() {
                    self.unmixed_vector_basis_dry = Some(basis.clone());
                }
                let mut base_controls = self.hdr_solid_controls;
                base_controls.max_waves_per_slice =
                    base_controls.max_waves_per_slice.clamp(16, 400);
                let stems =
                    crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
                        &basis.samples,
                        basis.sample_rate,
                        self.resolved_book_prior(),
                        &[],
                        &base_controls,
                    );
                let stems_arc = Arc::new(stems);
                self.last_hdr_solid_telemetry = Some(stems_arc.telemetry);
                self.cached_hdr_stems_basis_id = Some(basis.id);
                self.cached_hdr_stems_basis_sha256 = Some(basis.sha256.clone());
                self.cached_hdr_stems = Some(stems_arc.clone());
                self.realtime_slider_bus.store(clean);
                let res = self.mix_dry_from_warm_stems(&stems_arc, clean);
                self.recompute_vector_diagnostics();
                return res;
            }
            self.realtime_sliders = clean;
            self.realtime_slider_bus.store(clean);
            return None;
        }

        let Some(stems) = self.cached_hdr_stems.clone() else {
            self.realtime_sliders = clean;
            self.realtime_slider_bus.store(clean);
            return None;
        };

        if self.realtime_sliders != clean {
            self.history.push(self.snapshot());
            self.realtime_sliders = clean;
        }
        self.realtime_slider_bus.store(clean);
        let res = self.mix_dry_from_warm_stems(&stems, clean);
        self.recompute_vector_diagnostics();
        res
    }

    pub fn set_dry_checklist(&mut self, checklist: DryReviewChecklist) {
        let dry_hash = self.dry.as_ref().map(|d| d.sha256.clone());
        self.dry_review
            .update_checklist(checklist, dry_hash.as_deref());
    }
}
