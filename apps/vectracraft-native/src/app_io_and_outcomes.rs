// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Off-thread worker outcome draining and WAV / Preset / Native Project I/O commands
//! for `VectraCraftNativeApp`.

#![forbid(unsafe_code)]

use super::{
    AudioArtifact, AudioOrigin, DisplayTake, ExportTarget, JobOutcome, LoadedNativeProject,
    SessionPresetFile, UtilityOutcome, VectraCraftNativeApp, compute_import_inspection, pipeline,
    platform, qa, short_sha_prefix,
};
use std::path::PathBuf;

impl VectraCraftNativeApp {
    pub fn apply_preset_loaded_outcome(
        &mut self,
        path: PathBuf,
        session_epoch: u64,
        request_seq: u64,
        result: Result<SessionPresetFile, String>,
    ) -> bool {
        if session_epoch != self.session.epoch() || request_seq != self.preset_request_seq {
            self.status_line = format!(
                "Ignored stale preset load from {} (session or preset request superseded).",
                path.display()
            );
            return false;
        }
        match result {
            Ok(doc) => match self.session.apply_preset_file(doc) {
                Ok(kind) => {
                    self.error_banner = None;
                    self.status_line = format!(
                        "Loaded {kind:?} from {} (dry audio & unverified approvals not faked).",
                        path.display()
                    );
                    true
                }
                Err(err) => {
                    self.error_banner = Some(err);
                    false
                }
            },
            Err(err) => {
                self.error_banner = Some(err);
                false
            }
        }
    }

    pub fn apply_project_loaded_outcome(
        &mut self,
        dir: PathBuf,
        session_epoch: u64,
        request_seq: u64,
        result: Result<LoadedNativeProject, String>,
    ) -> bool {
        if session_epoch != self.session.epoch() || request_seq != self.preset_request_seq {
            self.status_line = format!(
                "Ignored stale project load from {} (session or request superseded).",
                dir.display()
            );
            return false;
        }
        match result {
            Ok(loaded) => match self.session.apply_loaded_project(loaded) {
                Ok(()) => {
                    self.bridge.cancel_pending();
                    let _ = self.transport.stop();
                    self.bridge.clear_visuals();
                    self.texture_cache.clear();
                    self.peaks_cache = None;
                    self.compare_peaks_cache = None;
                    self.cursor_readout = None;
                    self.last_dry_evidence_reused = None;
                    self.hub.clear_source_derived_audio_caches();
                    let max_hz = self.session.display.display_max_hz;
                    if let Some(active) = self.session.active_display_artifact() {
                        let _ = self.bridge.submit_overview_visual(active, max_hz);
                    }
                    self.request_vector_stems_prewarm();
                    self.on_clip_loaded_focus_canvas();
                    self.error_banner = None;
                    self.status_line = format!(
                        "Reopened native project from {} (SHA-256 verified, active take: {}).",
                        dir.display(),
                        self.session.display.take.label()
                    );
                    true
                }
                Err(err) => {
                    self.error_banner = Some(err);
                    false
                }
            },
            Err(err) => {
                self.error_banner = Some(err);
                false
            }
        }
    }

    /// Drain completed background jobs and publish valid ones through `AppSession`.
    pub fn poll_worker_outcomes(&mut self) {
        let outcomes = self.bridge.drain_outcomes();
        let mut changed = !outcomes.is_empty();
        for outcome in outcomes {
            match outcome {
                JobOutcome::WavLoaded {
                    guard,
                    path,
                    name,
                    artifact,
                    inspection,
                } => {
                    let inspection = *inspection;
                    let published = match guard {
                        Some(g) => self.session.publish_loaded_wav_with_inspection(
                            &g,
                            path,
                            name.clone(),
                            artifact,
                            Some(inspection),
                        ),
                        None => {
                            self.session.load_source_artifact_with_inspection(
                                path,
                                name.clone(),
                                artifact,
                                Some(inspection),
                            );
                            Ok(())
                        }
                    };
                    match published {
                        Ok(()) => {
                            let _ = self.transport.stop();
                            self.bridge.clear_visuals();
                            self.texture_cache.clear();
                            self.peaks_cache = None;
                            self.compare_peaks_cache = None;
                            self.cursor_readout = None;
                            self.last_dry_evidence_reused = None;
                            self.hub.clear_source_derived_audio_caches();
                            let max_hz = self.session.display.display_max_hz;
                            if let Some(src) = self.session.source.clone() {
                                let _ = self.bridge.submit_overview_visual(src, max_hz);
                            }
                            self.refresh_stage0_acoustic_routing_telemetry();
                            self.on_clip_loaded_focus_canvas();
                            self.error_banner = None;
                            self.status_line =
                                format!("Loaded {name} (immutable original reference).");
                            self.hub.toasts.push_toast(
                                crate::app::ToastSeverity::Success,
                                format!("Loaded {name}"),
                            );
                        }
                        Err(stale) => {
                            self.status_line = format!("Ignored stale WAV import: {stale}");
                        }
                    }
                }
                JobOutcome::DryReady {
                    guard,
                    performance,
                    render_instructions,
                    samples,
                } => match self.session.publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                ) {
                    Ok(dry) => {
                        self.reconcile_transport_for_active_take();
                        let max_hz = self.session.display.display_max_hz;
                        let _ = self.bridge.submit_overview_visual(dry.clone(), max_hz);
                        self.request_vector_stems_prewarm();
                        self.mark_workstation_dirty("Stage 1 Dry Regeneration");
                        self.error_banner = None;
                        self.status_line = format!(
                            "Stage 1 dry synthesized ({} frames, SHA {}).",
                            dry.frames,
                            short_sha_prefix(&dry.sha256, 12)
                        );
                    }
                    Err(stale) => {
                        self.status_line = format!("Ignored stale dry completion: {stale}");
                    }
                },
                JobOutcome::CandidatePreviewReady {
                    guard,
                    performance,
                    render_instructions,
                    samples,
                } => match self.session.publish_candidate_preview_result(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                ) {
                    Ok(preview_art) => {
                        self.session.display.take = DisplayTake::CandidatePreview;
                        self.transport
                            .reconcile_displayed_artifact(Some(preview_art.id));
                        let max_hz = self.session.display.display_max_hz;
                        let _ = self
                            .bridge
                            .submit_overview_visual(preview_art.clone(), max_hz);
                        self.error_banner = None;
                        self.status_line = format!(
                            "Uncommitted Candidate Preview ready ({} frames, SHA {} — click Apply or Cancel).",
                            preview_art.frames,
                            short_sha_prefix(&preview_art.sha256, 12)
                        );
                    }
                    Err(stale) => {
                        self.status_line = format!("Ignored stale candidate preview: {stale}");
                    }
                },
                JobOutcome::RegionEditReady { guard, output } => {
                    match self.session.publish_region_edit_result(&guard, output) {
                        Ok(dry) => {
                            self.reconcile_transport_for_active_take();
                            let max_hz = self.session.display.display_max_hz;
                            let _ = self.bridge.submit_overview_visual(dry.clone(), max_hz);
                            self.request_vector_stems_prewarm();
                            self.mark_workstation_dirty("Stage 2 Surgical Edit");
                            self.error_banner = None;
                            self.status_line = format!(
                                "Stage 2 dry edit applied (outside bit-identical, SHA {}).",
                                short_sha_prefix(&dry.sha256, 12)
                            );
                        }
                        Err(stale) => {
                            self.status_line = format!("Ignored stale region edit: {stale}");
                        }
                    }
                }
                JobOutcome::PostDryReady { guard, output } => {
                    let identical = output.summary.bit_identical_to_dry;
                    match self.session.publish_post_dry_result(&guard, output) {
                        Ok(cap) => {
                            let max_hz = self.session.display.display_max_hz;
                            let _ = self.bridge.submit_overview_visual(cap.clone(), max_hz);
                            self.session.display.take = DisplayTake::Capture;
                            self.transport.reconcile_displayed_artifact(Some(cap.id));
                            self.mark_workstation_dirty("Stages 3-5 Capture");
                            self.error_banner = None;
                            self.status_line = if identical {
                                "Stages 3-5 rendered (all bypassed, bit-identical to dry)."
                                    .to_owned()
                            } else {
                                format!(
                                    "Stages 3-5 capture ready ({} frames, SHA {}).",
                                    cap.frames,
                                    short_sha_prefix(&cap.sha256, 12)
                                )
                            };
                        }
                        Err(stale) => {
                            self.status_line = format!("Ignored stale capture: {stale}");
                        }
                    }
                }
                JobOutcome::Failed { error, .. } => {
                    if !error.cancelled {
                        self.error_banner = Some(error.to_string());
                        self.status_line = format!("Error: {}", error.message);
                    }
                }
                JobOutcome::VectorStemsReady {
                    basis_artifact_id,
                    basis_sha256,
                    stems,
                } => {
                    if self.session.publish_prewarmed_vector_stems(
                        basis_artifact_id,
                        &basis_sha256,
                        stems,
                    ) {
                        if let Some(dry) = self.session.dry.clone()
                            && dry.sha256 != basis_sha256
                        {
                            let max_hz = self.session.display.display_max_hz;
                            let _ = self.bridge.submit_overview_visual(dry, max_hz);
                        }
                        self.reconcile_transport_for_active_take();
                    }
                }
                JobOutcome::VectorStemsCancelled { .. }
                | JobOutcome::OverviewVisualReady { .. }
                | JobOutcome::OverviewVisualCancelled { .. }
                | JobOutcome::SpectrogramTileReady { .. }
                | JobOutcome::SpectrogramTileCancelled { .. }
                | JobOutcome::MeasurementReady { .. }
                | JobOutcome::MeasurementCancelled { .. } => {}
            }
        }

        let u_outcomes = self.bridge.drain_utility_outcomes();
        if !u_outcomes.is_empty() {
            changed = true;
        }
        for u_outcome in u_outcomes {
            match u_outcome {
                UtilityOutcome::WavExported {
                    path,
                    target_label,
                    result,
                } => match result {
                    Ok(receipt) => {
                        self.error_banner = None;
                        self.status_line = format!(
                            "Exported {} atomically to {} (WAV SHA {}).",
                            target_label,
                            path.display(),
                            short_sha_prefix(&receipt.wav.sha256, 12)
                        );
                        self.hub.toasts.push_toast(
                            crate::app::ToastSeverity::Success,
                            format!("Exported {target_label} WAV"),
                        );
                    }
                    Err(err) => self.error_banner = Some(err),
                },
                UtilityOutcome::ReportExported { dir, result } => match result {
                    Ok(receipt) => {
                        self.error_banner = None;
                        self.status_line = format!(
                            "Exported blind {} report to {} ({}).",
                            receipt.actual_format.to_uppercase(),
                            dir.display(),
                            receipt.engine
                        );
                    }
                    Err(err) => self.error_banner = Some(err),
                },
                UtilityOutcome::DawBundleExported {
                    dir,
                    target_name,
                    result,
                } => match result {
                    Ok(receipt) => {
                        self.error_banner = None;
                        self.status_line = format!(
                            "Exported {} DAW bundle ({} stems, {} markers) to {}.",
                            target_name,
                            receipt.stem_count,
                            receipt.marker_count,
                            dir.display()
                        );
                    }
                    Err(err) => self.error_banner = Some(err),
                },
                UtilityOutcome::PresetSaved { path, result } => match result {
                    Ok(()) => {
                        self.error_banner = None;
                        self.status_line = format!("Saved settings preset to {}.", path.display());
                    }
                    Err(err) => self.error_banner = Some(err),
                },
                UtilityOutcome::PresetLoaded {
                    path,
                    session_epoch,
                    request_seq,
                    result,
                } => {
                    let _ = self.apply_preset_loaded_outcome(
                        path,
                        session_epoch,
                        request_seq,
                        result.map(|doc| *doc),
                    );
                }
                UtilityOutcome::ProjectSaved {
                    dir,
                    session_epoch,
                    result,
                } => {
                    if session_epoch != self.session.epoch() {
                        continue;
                    }
                    match result {
                        Ok(manifest_path) => {
                            self.session.note_project_saved(&dir);
                            self.clear_workstation_dirty();
                            self.error_banner = None;
                            self.status_line = format!(
                                "Saved native project bundle to {} ({}).",
                                dir.display(),
                                manifest_path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("project.json")
                            );
                        }
                        Err(err) => self.error_banner = Some(err),
                    }
                }
                UtilityOutcome::ProjectLoaded {
                    dir,
                    session_epoch,
                    request_seq,
                    result,
                } => {
                    let _ = self.apply_project_loaded_outcome(
                        dir,
                        session_epoch,
                        request_seq,
                        result.map(|proj| *proj),
                    );
                }
                UtilityOutcome::UpdateChecked { report } => {
                    self.hub.update_busy = false;
                    self.hub.update_status_note = report.summary.clone();
                    self.status_line = format!("Update Check: {}", report.summary);
                    self.hub.update_report = Some(*report);
                }
                UtilityOutcome::UpdateStaged { result } => {
                    self.hub.update_busy = false;
                    match result {
                        Ok(msg) => {
                            self.hub.update_status_note = msg.clone();
                            self.status_line = msg;
                            self.error_banner = None;
                        }
                        Err(err) => {
                            self.hub.update_status_note = format!("Stage notice: {err}");
                        }
                    }
                }
                UtilityOutcome::BatchRowCompleted { session_epoch, row } => {
                    if session_epoch != self.session.epoch() {
                        continue;
                    }
                    self.hub.batch_running = false;
                    self.status_line = format!("Batch Queue finished: {}", row.verdict_badge);
                    self.hub.batch_queue.push(*row);
                    self.error_banner = None;
                }
                UtilityOutcome::BedroomCompleted {
                    session_epoch,
                    profile,
                    note_count,
                } => {
                    if session_epoch != self.session.epoch() {
                        continue;
                    }
                    self.status_line = format!(
                        "Bedroom Conditioning complete: SNR {:+.1} dB (gain {:+.1} dB), hum {}, {} clean cues extracted.",
                        profile.estimated_snr_db,
                        profile.conditioned_snr_gain_db,
                        profile
                            .mains_hum_hz
                            .map_or_else(|| "none".to_owned(), |h| format!("{h:.0} Hz")),
                        note_count
                    );
                    self.hub.last_bedroom_profile = Some(*profile);
                    self.hub.last_bedroom_note_count = Some(note_count);
                    self.error_banner = None;
                }
                UtilityOutcome::TriangulationCompleted {
                    session_epoch,
                    summary,
                } => {
                    if session_epoch != self.session.epoch() {
                        continue;
                    }
                    let top_name = summary
                        .top3_swatches
                        .first()
                        .map(|s| format!("{} ({:.1}%)", s.display_name, s.similarity_pct))
                        .unwrap_or_else(|| "Rosetta Swatch".to_owned());
                    self.status_line = format!(
                        "Four-Layer Triangulation ready — Top Swatch: {top_name} · Guardrail: {}.",
                        summary.over_edit_audit.verdict.label()
                    );
                    self.hub.triangulation_summary = Some(*summary);
                    self.error_banner = None;
                }
            }
        }
        if changed {
            self.request_repaint();
        }
    }

    // ---------- File & Core Workflow Commands ----------

    pub fn open_wav_path(&mut self, path: PathBuf) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before loading audio."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        let guard = self.session.begin_load_wav_guard(&path);
        let id = self.session.allocate_artifact_id();
        self.error_banner = None;
        self.status_line = format!("Loading {}...", path.display());
        if let Err(err) = self.bridge.submit_load_wav(guard, path, id) {
            self.error_banner = Some(err.to_string());
        }
        self.request_repaint();
    }

    pub fn trigger_open_wav_dialog(&mut self) {
        if let Some(path) = crate::app::host_dialogs::pick_wav_file() {
            self.open_wav_path(path);
        }
    }

    /// Routes OS drag-and-drop file/folder drops across native project bundles, zero-handle
    /// `.dslibrary` / loose WAV folders, clean-room sampler patches, and audio files.
    pub fn ingest_dropped_host_path(&mut self, path: PathBuf) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before opening dropped files or folders."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        if path.is_dir() {
            if path.join("project.json").is_file() {
                self.open_project_from_dir(path);
            } else {
                self.mount_folder_zero_copy(&path);
            }
            return;
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match ext.as_str() {
            "dslibrary" => self.mount_dslibrary_archive_zero_copy(&path),
            "dspreset" | "sfz" | "sf2" | "exs" | "dsproduct" => {
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("dropped_patch.sfz")
                    .to_owned();
                match std::fs::read(&path) {
                    Ok(bytes) => self.import_sampler_bytes(&name, &bytes),
                    Err(err) => {
                        self.error_banner = Some(format!(
                            "Could not read dropped file {}: {err}",
                            path.display()
                        ));
                        self.request_repaint();
                    }
                }
            }
            "json"
                if path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case("project.json")) =>
            {
                if let Some(parent) = path.parent() {
                    self.open_project_from_dir(parent.to_path_buf());
                }
            }
            _ => self.open_wav_path(path),
        }
    }

    pub fn load_builtin_reference(&mut self) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before loading audio."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        let (raw_i16, _) = qa::six_note();
        let samples: Vec<f32> = raw_i16
            .into_iter()
            .map(|s| f32::from(s) / 32768.0_f32)
            .collect();
        let id = self.session.allocate_artifact_id();
        match AudioArtifact::new_mono(
            id,
            AudioOrigin::OriginalSource,
            48_000,
            samples,
            None,
            "builtin-six-note-ref".to_owned(),
        ) {
            Ok(artifact) => {
                self.bridge.cancel_pending();
                let _ = self.transport.stop();
                self.bridge.clear_visuals();
                self.texture_cache.clear();
                self.peaks_cache = None;
                self.compare_peaks_cache = None;
                self.cursor_readout = None;
                self.last_dry_evidence_reused = None;
                self.hub.clear_source_derived_audio_caches();
                let max_hz = self.session.display.display_max_hz;
                let ref_path = platform::temp_dir().join("vectracraft-six-note-reference.wav");
                let label = "Built-in Six-Note Reference (48 kHz)".to_owned();
                let inspection =
                    compute_import_inspection(&label, &artifact, 1, 16, "Built-in 16-bit PCM Ref");
                self.session.load_source_artifact_with_inspection(
                    ref_path,
                    label,
                    artifact,
                    Some(inspection),
                );
                if let Some(src) = self.session.source.clone() {
                    let _ = self.bridge.submit_overview_visual(src, max_hz);
                }
                self.refresh_stage0_acoustic_routing_telemetry();
                self.on_clip_loaded_focus_canvas();
                self.error_banner = None;
                self.status_line =
                    "Loaded built-in six-note reference (ready for Stage 1 Dry Regeneration)."
                        .to_owned();
                self.hub.toasts.push_toast(
                    crate::app::ToastSeverity::Info,
                    "Loaded Built-in Six-Note Reference (48 kHz)",
                );
            }
            Err(err) => {
                self.error_banner = Some(err);
            }
        }
        self.request_repaint();
    }

    pub fn trigger_dry_regeneration(&mut self) {
        match self.session.begin_dry_request() {
            Ok(spec) => {
                let reused = spec.existing_evidence.is_some();
                self.last_dry_evidence_reused = Some(reused);
                self.error_banner = None;
                self.status_line = if reused {
                    "Running Stage 1 dry regeneration off-thread (reusing verified cue evidence)..."
                        .to_owned()
                } else {
                    "Running Stage 1 dry analysis + regeneration off-thread...".to_owned()
                };
                if let Err(err) = self.bridge.submit_dry_regen(spec) {
                    self.error_banner = Some(err.to_string());
                }
            }
            Err(err) => self.error_banner = Some(err),
        }
        self.request_repaint();
    }

    pub fn trigger_dry_regeneration_force_reanalyze(&mut self) {
        match self.session.begin_dry_request_force_reanalyze() {
            Ok(spec) => {
                self.last_dry_evidence_reused = Some(false);
                self.error_banner = None;
                self.status_line =
                    "Forcing fresh Stage 1 cue extraction + dry regeneration off-thread..."
                        .to_owned();
                if let Err(err) = self.bridge.submit_dry_regen(spec) {
                    self.error_banner = Some(err.to_string());
                }
            }
            Err(err) => self.error_banner = Some(err),
        }
        self.request_repaint();
    }

    pub fn trigger_region_edit(&mut self) {
        if self.session.display.take != DisplayTake::Dry {
            self.error_banner = Some(
                "Switch to Take 2 (Dry) before applying Stage 2 surgical edits so selection aligns with the dry revision."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        match self.session.begin_region_edit_request() {
            Ok(spec) => {
                self.error_banner = None;
                self.status_line = "Running Stage 2 surgical dry edit off-thread...".to_owned();
                if let Err(err) = self.bridge.submit_region_edit(spec) {
                    self.error_banner = Some(err.to_string());
                }
            }
            Err(err) => self.error_banner = Some(err),
        }
        self.request_repaint();
    }

    pub fn trigger_post_dry_render(&mut self) {
        match self.session.begin_post_dry_request() {
            Ok(spec) => {
                self.error_banner = None;
                self.status_line = "Rendering Stages 3-5 post-dry capture off-thread...".to_owned();
                if let Err(err) = self.bridge.submit_post_dry(spec) {
                    self.error_banner = Some(err.to_string());
                }
            }
            Err(err) => self.error_banner = Some(err),
        }
        self.request_repaint();
    }

    pub fn trigger_export_dialog(&mut self, target: ExportTarget) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required before exporting audio."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        let default_name = match target {
            ExportTarget::Dry => "vectracraft_dry.wav",
            ExportTarget::CurrentCapture => "vectracraft_capture.wav",
        };
        if let Some(path) = crate::app::host_dialogs::save_wav_file(default_name) {
            if let Err(err) = self
                .session
                .preflight_export_paths(std::slice::from_ref(&path))
            {
                self.error_banner = Some(err);
                self.request_repaint();
                return;
            }
            let artifact = match target {
                ExportTarget::Dry => self.session.dry.clone(),
                ExportTarget::CurrentCapture => {
                    if self.session.capture_stale {
                        self.error_banner = Some(
                            "Post-dry capture is stale after recent edits; re-render Stages 3-5 before exporting capture."
                                .to_owned(),
                        );
                        self.request_repaint();
                        return;
                    }
                    self.session.capture.clone()
                }
            };
            let Some(art) = artifact else {
                self.error_banner = Some(format!("No {target:?} artifact available to export."));
                self.request_repaint();
                return;
            };
            let target_label = format!("{target:?}");
            let path_for_job = path.clone();
            self.error_banner = None;
            self.status_line = format!(
                "Exporting {target_label} off-thread to {}...",
                path.display()
            );
            if let Err(err) = self.bridge.submit_utility_job(move || {
                let res = pipeline::write_wav_f32_atomic_with_hash(
                    &path_for_job,
                    art.sample_rate,
                    &art.samples,
                )
                .map(|wav| vectracraft_mono::app_session::ExportReceiptInfo {
                    target,
                    artifact_id: art.id,
                    artifact_sha256: art.sha256.clone(),
                    path: path_for_job.clone(),
                    wav,
                })
                .map_err(|e| format!("Atomic WAV export failed: {e}"));
                UtilityOutcome::WavExported {
                    path: path_for_job,
                    target_label,
                    result: res,
                }
            }) {
                self.error_banner = Some(err);
            }
            self.request_repaint();
        }
    }

    pub fn trigger_save_preset_dialog(&mut self) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before saving presets."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        if let Some(path) = crate::app::host_dialogs::save_session_file("vectracraft_preset.json") {
            if let Err(err) = self
                .session
                .preflight_export_paths(std::slice::from_ref(&path))
            {
                self.error_banner = Some(err);
                self.request_repaint();
                return;
            }
            let doc = self.session.build_preset_file();
            let path_for_job = path.clone();
            self.error_banner = None;
            self.status_line = format!("Saving preset off-thread to {}...", path.display());
            if let Err(err) = self.bridge.submit_utility_job(move || {
                let res = doc.write_atomic(&path_for_job);
                UtilityOutcome::PresetSaved {
                    path: path_for_job,
                    result: res,
                }
            }) {
                self.error_banner = Some(err);
            }
            self.request_repaint();
        }
    }

    pub fn trigger_load_preset_dialog(&mut self) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before loading presets."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        if let Some(path) = crate::app::host_dialogs::pick_session_file() {
            self.preset_request_seq = self.preset_request_seq.wrapping_add(1);
            let session_epoch = self.session.epoch();
            let request_seq = self.preset_request_seq;
            let path_for_job = path.clone();
            self.error_banner = None;
            self.status_line = format!("Loading preset off-thread from {}...", path.display());
            if let Err(err) = self.bridge.submit_utility_job(move || {
                let res = SessionPresetFile::read_from_path(&path_for_job).map(Box::new);
                UtilityOutcome::PresetLoaded {
                    path: path_for_job,
                    session_epoch,
                    request_seq,
                    result: res,
                }
            }) {
                self.error_banner = Some(err);
            }
            self.request_repaint();
        }
    }

    pub fn close_current_session(&mut self) {
        self.bridge.cancel_pending();
        let _ = self.transport.stop();
        self.bridge.clear_visuals();
        self.texture_cache.clear();
        self.peaks_cache = None;
        self.compare_peaks_cache = None;
        self.cursor_readout = None;
        self.open_menu = None;
        self.last_dry_evidence_reused = None;
        self.error_banner = None;
        self.hub.batch_running = false;
        self.clear_workstation_dirty();
        self.hub.clear_source_derived_audio_caches();
        self.session.close_session();
        self.status_line =
            "Session closed — Open WAV, Open Project, or click Demo Ref to begin.".to_owned();
        self.request_repaint();
    }

    pub fn save_project_to_dir(&mut self, dir: PathBuf) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before saving project bundles."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        let spec = match self.session.build_project_save_spec(&dir) {
            Ok(s) => s,
            Err(err) => {
                self.error_banner = Some(err);
                self.request_repaint();
                return;
            }
        };
        let dir_for_job = dir.clone();
        let session_epoch = self.session.epoch();
        self.error_banner = None;
        self.status_line = format!(
            "Saving native project bundle off-thread to {}...",
            dir.display()
        );
        if let Err(err) = self.bridge.submit_utility_job(move || {
            let res = spec.write_atomic();
            UtilityOutcome::ProjectSaved {
                dir: dir_for_job,
                session_epoch,
                result: res,
            }
        }) {
            self.error_banner = Some(err);
        }
        self.request_repaint();
    }

    pub fn trigger_save_project_dialog(&mut self) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before saving project bundles."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        if let Some(dir) = crate::app::host_dialogs::pick_export_folder() {
            self.save_project_to_dir(dir);
        }
    }

    pub fn open_project_from_dir(&mut self, dir: PathBuf) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before opening project bundles."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        self.preset_request_seq = self.preset_request_seq.wrapping_add(1);
        let session_epoch = self.session.epoch();
        let request_seq = self.preset_request_seq;
        let dir_for_job = dir.clone();
        self.error_banner = None;
        self.status_line = format!(
            "Opening native project bundle off-thread from {}...",
            dir.display()
        );
        if let Err(err) = self.bridge.submit_utility_job(move || {
            let res = LoadedNativeProject::read_from_dir(&dir_for_job).map(Box::new);
            UtilityOutcome::ProjectLoaded {
                dir: dir_for_job,
                session_epoch,
                request_seq,
                result: res,
            }
        }) {
            self.error_banner = Some(err);
        }
        self.request_repaint();
    }

    pub fn trigger_open_project_dialog(&mut self) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before opening project bundles."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        if let Some(dir) = crate::app::host_dialogs::pick_export_folder() {
            self.open_project_from_dir(dir);
        }
    }
}
