// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Phase 4 GPUI Workstation Action Controllers (`VectraCraftGpuiApp` methods for Preferences,
//! Update Checks, Reversible Layer Flatten/Unflatten, Bedroom Conditioning, Four-Layer
//! Triangulation, Batch Queue, Clean-Room Sampler & Zero-Handle `.dslibrary` Mounting,
//! Equal-Depth 24-Bit Re-Record, Dual-Codec Export, and Timeline Markers).

#![forbid(unsafe_code)]

use super::*;
use vectracraft_mono::book_priors::synthesize_swatch_for_book_prior;
use vectracraft_mono::four_layer_triangulation::{
    FourLayerTriangulationConfig, solve_four_layer_triangulation,
};
use vectracraft_mono::rosetta_swatches::{
    HarvestedRosettaSwatch, audit_working_take_over_edit, match_top3_rosetta_swatches,
};
use vectracraft_mono::session_ledger::DryRevisionMeta;
use vectracraft_mono::settings_store::{load_settings, reset_settings, save_settings};
use vectracraft_mono::translation_layer::{
    analyze_from_bedroom_recording, condition_bedroom_for_analysis,
};
use vectracraft_mono::update_manager::{apply_download_later, apply_not_now, run_update_check};
use vectracraft_mono::visualization::{FrequencyScale, SpectrogramColorMap};
use vectracraft_mono::vx_codec::{
    DsEngineVocabulary, DsPreflightError, dispatch_clean_room_sampler_import,
    flatten_layers_to_compound_vector, unflatten_compound_layer,
};

impl VectraCraftGpuiApp {
    /// Records a session mutation into the in-memory/disk `RevisionLedger` lineage counter and
    /// sets `is_dirty = true` so closing prompts before discarding unsaved edits.
    pub fn mark_workstation_dirty(&mut self, revision_label: &str) {
        self.hub.is_dirty = true;
        self.hub.recorded_revision_count = self.hub.recorded_revision_count.saturating_add(1);
        let meta = DryRevisionMeta {
            parent_run_id: self
                .hub
                .revision_ledger
                .active_dry_run_id()
                .map(str::to_owned),
            stage1_base_run_id: None,
            is_stage2_edit: self.hub.recorded_revision_count > 1,
            source_index: Some(self.session.selected_source_idx),
            label: Some(revision_label.to_owned()),
        };
        if let Some(lbl) = meta.label.as_deref()
            && !lbl.is_empty()
        {
            self.hub.revision_ledger.label = lbl.to_owned();
        }
    }

    pub fn clear_workstation_dirty(&mut self) {
        self.hub.is_dirty = false;
        self.hub.pending_dirty_close = None;
    }

    /// Requests closing the current session; opens the Dirty-Close Confirmation Modal if `is_dirty`.
    pub fn request_close_session_guarded(&mut self) {
        self.open_menu = None;
        if self.hub.is_dirty && self.session.source.is_some() {
            self.hub.pending_dirty_close = Some(PendingDirtyCloseTarget::CloseSession);
            self.hub.active_modal = Some(ActiveWorkstationModal::DirtyCloseConfirm);
            self.request_repaint();
        } else {
            self.close_current_session();
        }
    }

    /// Requests quitting the workstation; opens the Dirty-Close Confirmation Modal if `is_dirty`.
    pub fn request_quit_app_guarded(&mut self) {
        self.open_menu = None;
        if self.hub.is_dirty && self.session.source.is_some() {
            self.hub.pending_dirty_close = Some(PendingDirtyCloseTarget::QuitApplication);
            self.hub.active_modal = Some(ActiveWorkstationModal::DirtyCloseConfirm);
            self.request_repaint();
        } else {
            self.schedule_shutdown();
            self.request_viewport_close();
        }
    }

    pub fn confirm_dirty_discard(&mut self) {
        let target = self.hub.pending_dirty_close.take();
        self.hub.is_dirty = false;
        self.hub.active_modal = None;
        match target {
            Some(PendingDirtyCloseTarget::QuitApplication) => {
                self.schedule_shutdown();
                self.request_viewport_close();
            }
            Some(PendingDirtyCloseTarget::CloseSession) | None => {
                self.close_current_session();
            }
        }
    }

    pub fn open_workstation_modal(&mut self, modal: ActiveWorkstationModal) {
        self.open_menu = None;
        if matches!(modal, ActiveWorkstationModal::Preferences) {
            let snap = load_settings(self.settings_dir.as_deref());
            self.hub.prefs_draft = snap.settings;
        } else if matches!(modal, ActiveWorkstationModal::ShortcutOverlay) {
            self.hub.command_palette_selected_idx = 0;
        }
        self.hub.active_modal = Some(modal);
        self.request_repaint();
    }

    pub fn close_workstation_modal(&mut self) {
        self.hub.active_modal = None;
        self.hub.pending_dirty_close = None;
        self.request_repaint();
    }

    /// Step active microphone axial capsule roll (`MicAim::roll_y_deg`, `-180..=180` deg).
    pub fn step_active_mic_roll(&mut self, roll_delta_deg: f32) {
        if !roll_delta_deg.is_finite() {
            return;
        }
        let mut rig = self.session.rig.clone();
        let idx = rig.selected_mic.min(rig.mics.len().saturating_sub(1));
        if let Some(slot) = rig.mics.get_mut(idx) {
            let next = f64::from(slot.aim.roll_y_deg) + f64::from(roll_delta_deg);
            let wrapped = if next.is_finite() {
                ((next + 180.0).rem_euclid(360.0) - 180.0).clamp(-180.0, 180.0)
            } else {
                0.0
            };
            slot.aim.roll_y_deg = wrapped as f32;
        }
        if let Err(err) = self.session.set_rig(rig) {
            self.error_banner = Some(err);
        } else {
            self.error_banner = None;
            self.mark_workstation_dirty("Adjust Mic Roll");
        }
        self.request_repaint();
    }

    /// Loudness-matched A/B Instant `Bypass` (`RFC-0029`, `B` keybinding): toggles between the
    /// processed take (`Dry` / `Capture` / `CandidatePreview`) and `Original` while computing the
    /// exact integrated RMS delta in dB so loudness bias never skews listening comparisons.
    pub fn toggle_loudness_matched_bypass(&mut self) {
        let orig_rms = self
            .session
            .source
            .as_ref()
            .map(|s| rms_dbfs_f32(&s.samples))
            .unwrap_or(-120.0);
        let proc_rms = self
            .session
            .capture
            .as_ref()
            .filter(|_| !self.session.capture_stale)
            .or(self.session.dry.as_ref())
            .map(|a| rms_dbfs_f32(&a.samples))
            .unwrap_or(orig_rms);
        let delta_db = (orig_rms - proc_rms).clamp(-24.0, 24.0);

        if self.hub.bypass.active {
            self.hub.bypass.active = false;
            self.hub.bypass.matched_delta_db = delta_db;
            let restore = self.hub.bypass.prior_take;
            self.select_take(restore);
            self.status_line = format!(
                "Bypass OFF — Restored {:?} take (loudness match {:+.2} dB).",
                restore, delta_db
            );
        } else {
            if self.session.source.is_none() {
                self.status_line = "Load a WAV or Demo Ref before toggling A/B Bypass.".to_owned();
                self.request_repaint();
                return;
            }
            let current = self.session.display.take;
            self.hub.bypass.prior_take = if current == DisplayTake::Original {
                DisplayTake::Dry
            } else {
                current
            };
            self.hub.bypass.active = true;
            self.hub.bypass.matched_delta_db = delta_db;
            self.select_take(DisplayTake::Original);
            self.status_line = format!(
                "Loudness-Matched A/B Bypass ON — Monitoring Original ({:+.2} dB RMS match).",
                delta_db
            );
        }
        self.request_repaint();
    }

    /// Saves edited Preferences atomically through `settings_store::save_settings` and applies
    /// live display/seed defaults immediately.
    pub fn apply_and_save_preferences(&mut self) {
        let mut clean = self.hub.prefs_draft.clone();
        clean.artcraft.theme = self.theme_mode.pref_str().to_owned();
        if !clean.workspace.show_waveform && !clean.workspace.show_spectrogram {
            clean.workspace.show_waveform = true;
        }
        clean.sanitize();
        match save_settings(self.settings_dir.as_deref(), clean) {
            Ok(snap) => {
                self.settings = snap.settings.clone();
                self.hub.prefs_draft = snap.settings.clone();
                self.theme_mode =
                    crate::app::StudioThemeMode::from_pref_str(&snap.settings.artcraft.theme);
                self.session.display.show_waveform = snap.settings.workspace.show_waveform;
                self.session.display.show_spectrogram = snap.settings.workspace.show_spectrogram;
                self.session.display.show_piano_roll_overlay =
                    snap.settings.workspace.show_piano_roll_overlay;
                self.session.display.scale = match snap.settings.workspace.frequency_scale.as_str()
                {
                    "linear" => FrequencyScale::Linear,
                    "mel" => FrequencyScale::Mel,
                    _ => FrequencyScale::Log,
                };
                self.session.display.color_map =
                    SpectrogramColorMap::from_pref_str(&snap.settings.workspace.color_map);
                let seed = snap.settings.reconstruct.default_seed.max(1);
                self.session.reconstruct_draft_seed = seed;
                if let Some(ctx) = &self.egui_ctx {
                    crate::app::apply_studio_theme(ctx, self.theme_mode);
                }
                if let Some(dir) = self.settings_dir.as_deref() {
                    let mirror = crate::app::ArtCraftShellPrefsMirror {
                        theme: self.theme_mode.label().to_owned(),
                        left_sidebar_open: self.left_sidebar_open,
                        preferred_sample_rate_hz: self.hub.preferred_sample_rate_hz,
                        show_waveform: self.settings.workspace.show_waveform,
                        show_spectrogram: self.settings.workspace.show_spectrogram,
                        show_12tet_guides: self.settings.workspace.show_piano_roll_overlay,
                    };
                    let _ = crate::app::mirror_shell_prefs_to_craft_settings_dir(dir, &mirror);
                }
                self.error_banner = None;
                self.status_line = format!(
                    "Preferences saved atomically ({} Hz, {}, report {}, theme {}).",
                    self.hub.preferred_sample_rate_hz,
                    self.hub.default_export_tier.label(),
                    self.settings.report.default_export_format.to_uppercase(),
                    self.settings.artcraft.theme
                );
                self.hub.active_modal = None;
            }
            Err(err) => {
                self.error_banner = Some(format!("Failed to save preferences: {err}"));
            }
        }
        self.request_repaint();
    }

    /// Resets all preferences to factory defaults via `settings_store::reset_settings`.
    pub fn reset_preferences_to_defaults(&mut self) {
        match reset_settings(self.settings_dir.as_deref()) {
            Ok(snap) => {
                self.settings = snap.settings.clone();
                self.hub.prefs_draft = snap.settings;
                self.theme_mode =
                    crate::app::StudioThemeMode::from_pref_str(&self.settings.artcraft.theme);
                self.session.display.show_waveform = self.settings.workspace.show_waveform;
                self.session.display.show_spectrogram = self.settings.workspace.show_spectrogram;
                self.session.display.show_piano_roll_overlay =
                    self.settings.workspace.show_piano_roll_overlay;
                if let Some(ctx) = &self.egui_ctx {
                    crate::app::apply_studio_theme(ctx, self.theme_mode);
                }
                self.hub.preferred_sample_rate_hz = 48_000;
                self.hub.default_export_tier = ExportTier::DawDualCodec;
                self.hub.rosetta_rsb1_path = PathBuf::from(DEFAULT_RSB1_RELATIVE_PATH);
                self.error_banner = None;
                self.status_line = "Preferences reset to factory defaults.".to_owned();
            }
            Err(err) => {
                self.error_banner = Some(format!("Failed to reset preferences: {err}"));
            }
        }
        self.request_repaint();
    }

    /// Runs `update_manager::run_update_check` off the UI thread (offline-safe `online: false` by default).
    pub fn trigger_update_check(&mut self, online: bool) {
        if self.hub.update_busy {
            return;
        }
        self.hub.update_busy = true;
        self.hub.update_online_opt_in = online;
        self.hub.update_status_note = if online {
            "Checking pinned craft-libs & crates.io releases off-thread...".to_owned()
        } else {
            "Auditing local Cargo.toml & craft-libs pins offline...".to_owned()
        };
        let ws_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let settings_dir = self.settings_dir.clone();
        if let Err(err) = self.bridge.submit_utility_job(move || {
            let report = run_update_check(&ws_root, settings_dir.as_deref(), online);
            crate::app::UtilityOutcome::UpdateChecked {
                report: Box::new(report),
            }
        }) {
            self.hub.update_busy = false;
            self.hub.update_status_note = format!("Update check deferred: {err}");
            self.error_banner = Some(err);
        }
        self.request_repaint();
    }

    pub fn dismiss_update_not_now(&mut self) {
        let notice_id = self
            .hub
            .update_report
            .as_ref()
            .map(|r| r.latest_notice_id.clone())
            .unwrap_or_else(|| "manual-dismiss".to_owned());
        match apply_not_now(self.settings_dir.as_deref(), &notice_id) {
            Ok(res) => {
                self.hub.update_status_note = res.message.clone();
                self.status_line = res.message;
                self.error_banner = None;
            }
            Err(err) => self.error_banner = Some(err.to_string()),
        }
        self.request_repaint();
    }

    pub fn stage_update_download_later(&mut self) {
        if self.hub.update_busy {
            return;
        }
        self.hub.update_busy = true;
        self.hub.update_status_note =
            "Staging update lockfile in isolated temp workspace...".to_owned();
        let ws_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let settings_dir = self.settings_dir.clone();
        let target = self
            .hub
            .update_report
            .as_ref()
            .and_then(|r| r.staged_target.clone());
        if let Err(err) = self.bridge.submit_utility_job(move || {
            let res = apply_download_later(&ws_root, settings_dir.as_deref(), target.as_deref())
                .map(|r| r.message)
                .map_err(|e| e.to_string());
            crate::app::UtilityOutcome::UpdateStaged { result: res }
        }) {
            self.hub.update_busy = false;
            self.hub.update_status_note = format!("Update staging deferred: {err}");
            self.error_banner = Some(err);
        }
        self.request_repaint();
    }

    /// Executes `Law 35–36` Reversible `Flatten Layers` via `vx_codec::flatten_layers_to_compound_vector`,
    /// storing `CompoundFlattenReceipt` for instant 1-click `Unflatten`.
    pub fn flatten_active_vector_layers(&mut self) {
        let (source_layers, dur_ticks) = if self.hub.flatten_layers.len() >= 2 {
            let dry_dur = self.session.dry.as_ref().map(|d| d.duration_s());
            let resolved_ticks =
                resolve_vector_layers_duration_ticks(&self.hub.flatten_layers, dry_dur);
            (self.hub.flatten_layers.clone(), resolved_ticks)
        } else {
            build_live_canvas_layers(self)
        };
        let before_count = source_layers.len();
        let (compound, receipt) =
            flatten_layers_to_compound_vector(source_layers, 900, 1, dur_ticks, 18.0);
        let tube_count = compound.tonal_tubes.len();
        self.hub.flatten_layers = vec![compound];
        self.hub.flatten_receipt = Some(receipt);
        self.mark_workstation_dirty("Flatten Vector Layers");
        self.status_line = format!(
            "Flattened {before_count} layers -> 1 WKB-baked compound layer ({tube_count} co-spine tube; 1-click Unflatten ready)."
        );
        self.request_repaint();
    }

    /// Restores the exact pre-flatten `VectorCanvasLayer` stack from `CompoundFlattenReceipt`.
    pub fn unflatten_active_vector_layers(&mut self) {
        let Some(receipt) = self.hub.flatten_receipt.take() else {
            return;
        };
        let restored = unflatten_compound_layer(receipt);
        let count = restored.len();
        self.hub.flatten_layers = restored;
        self.mark_workstation_dirty("Unflatten Vector Layers");
        self.status_line =
            format!("Unflattened compound vector back into {count} live-filter layers verbatim.");
        self.request_repaint();
    }

    /// Runs `translation_layer::{condition_bedroom_for_analysis, analyze_from_bedroom_recording}`
    /// off-thread on the loaded source recording (zero raw bedroom PCM passthrough).
    pub fn run_bedroom_conditioning_analysis(&mut self) {
        let Some(src) = self.session.source.clone() else {
            self.error_banner =
                Some("Open a WAV or Demo Ref before running Bedroom Conditioning.".to_owned());
            self.request_repaint();
            return;
        };
        let session_epoch = self.session.epoch();
        self.hub.bedroom_enabled = true;
        self.status_line =
            "Conditioning noisy/reverberant bedroom cues off-thread (0.0% raw PCM passthrough)..."
                .to_owned();
        let _ = self.bridge.submit_utility_job(move || {
            let (_clean_buf, quick_prof) =
                condition_bedroom_for_analysis(&src.samples, src.sample_rate);
            let (prof, n_cnt) = match analyze_from_bedroom_recording(&src.samples, src.sample_rate)
            {
                Ok(translated) => (
                    translated.bedroom_profile,
                    translated.performance.notes().len(),
                ),
                Err(_) => (quick_prof, 0),
            };
            crate::app::UtilityOutcome::BedroomCompleted {
                session_epoch,
                profile: Box::new(prof),
                note_count: n_cnt,
            }
        });
        self.request_repaint();
    }

    /// Runs Four-Layer Variational Triangulation (`solve_four_layer_triangulation`), Top-3 Rosetta
    /// Swatch classification (`match_top3_rosetta_swatches`), and Over-Edit Guardrail auditing
    /// (`audit_working_take_over_edit`) off-thread (`Laws 39, 41–44`).
    pub fn run_four_layer_triangulation_audit(&mut self) {
        let Some(basis) = self
            .session
            .dry
            .clone()
            .or_else(|| self.session.source.clone())
        else {
            self.error_banner =
                Some("Load a WAV or Demo Ref before running Four-Layer Triangulation.".to_owned());
            self.request_repaint();
            return;
        };
        let working_opt = self
            .session
            .capture
            .clone()
            .filter(|_| !self.session.capture_stale)
            .or_else(|| self.session.dry.clone());
        let session_epoch = self.session.epoch();
        let donor_strength = self.hub.triangulation_donor_strength;
        let rsb1_path = self.hub.rosetta_rsb1_path.clone();
        let selected_prior_idx = self.session.resolved_book_prior_index();
        self.status_line =
            "Running Four-Layer Triangulation & Top-3 Rosetta Swatch Match off-thread..."
                .to_owned();

        let _ = self.bridge.submit_utility_job(move || {
            let summary = {
                let sr = basis.sample_rate.max(8_000);
                let max_frames = basis.samples.len().min((sr as usize).saturating_mul(3));
                let orig_pcm: Vec<f64> = basis.samples[..max_frames]
                    .iter()
                    .map(|&s| if s.is_finite() { f64::from(s) } else { 0.0 })
                    .collect();
                let work_pcm_opt: Option<Vec<f64>> = working_opt.map(|w| {
                    let wn = w.samples.len().min(max_frames);
                    w.samples[..wn]
                        .iter()
                        .map(|&s| if s.is_finite() { f64::from(s) } else { 0.0 })
                        .collect()
                });

                let catalog =
                    load_rosetta_204_catalog_with_optional_rsb1(Some(rsb1_path.as_path()));
                let mut swatch_bank: Vec<HarvestedRosettaSwatch> = Vec::with_capacity(8);
                if let Some(chosen) = catalog.get(selected_prior_idx).or_else(|| catalog.first()) {
                    swatch_bank.push(chosen.effective_swatch(sr));
                }
                for step_idx in [0_usize, 29, 61, 97, 131, 167, 199] {
                    if let Some(entry) = catalog.get(step_idx)
                        && !swatch_bank.iter().any(|s| s.rosetta_id == entry.book.id)
                    {
                        swatch_bank.push(synthesize_swatch_for_book_prior(entry.book, sr));
                    }
                }
                let top3 = match_top3_rosetta_swatches(&orig_pcm, sr, &swatch_bank);
                let active_swatch = swatch_bank.first().cloned().unwrap_or_else(|| {
                    synthesize_swatch_for_book_prior(
                        &vectracraft_mono::book_priors::CATALOG_204[0],
                        sr,
                    )
                });

                let cfg = FourLayerTriangulationConfig {
                    sample_rate: sr,
                    donor_strength,
                    working_take_blend: 0.35,
                    pothole_probe_window_s: (0.10, 0.30),
                };
                let res = solve_four_layer_triangulation(
                    &orig_pcm,
                    None,
                    &active_swatch,
                    work_pcm_opt.as_deref(),
                    &cfg,
                );
                let base_clip =
                    encode_vcs1_with_optional_room_floor(&orig_pcm, sr, 24, None, 0x7701);
                let base_sig = extract_sonic_signature(&base_clip, &orig_pcm);
                let work_clip = encode_vcs1_with_optional_room_floor(
                    &res.layer4_working_pcm,
                    sr,
                    24,
                    None,
                    0x7702,
                );
                let work_sig = extract_sonic_signature(&work_clip, &res.layer4_working_pcm);
                let over_edit = audit_working_take_over_edit(
                    &orig_pcm,
                    &base_sig,
                    &res.layer4_working_pcm,
                    &work_sig,
                    &active_swatch.signature,
                );

                TriangulationAuditSummary {
                    top3_swatches: top3,
                    selected_swatch_idx: 0,
                    layer1_to_layer2_corr: res.layer1_to_layer2_corr,
                    tonal_spine_fidelity: res.layer2_tonal_spine_fidelity,
                    match_before_pct: res.match_before_pct,
                    match_after_pct: res.match_after_pct,
                    low_body_restored_db: res.low_body_restored_db,
                    hf_frost_reduction_db: res.hf_frost_reduction_db,
                    pothole_recovery_db: res.pothole_recovery_db,
                    guardrail_status: res.guardrail_status,
                    over_edit_audit: over_edit,
                }
            };
            crate::app::UtilityOutcome::TriangulationCompleted {
                session_epoch,
                summary: Box::new(summary),
            }
        });
        self.request_repaint();
    }

    /// Enqueues the currently loaded session (or user-selected WAV files) into the `Laws 31–34`
    /// Batch Queue and runs `MirrorReceiptV2` + `RealRecordingWassersteinHealer` off-thread.
    pub fn enqueue_current_take_and_run_batch(&mut self) {
        if self.hub.batch_running {
            return;
        }
        let Some(art) = self
            .session
            .dry
            .clone()
            .or_else(|| self.session.source.clone())
        else {
            self.error_banner =
                Some("Load a WAV or Demo Ref before running the Batch Queue.".to_owned());
            self.request_repaint();
            return;
        };
        let session_epoch = self.session.epoch();
        let label_path = self
            .session
            .source_path
            .clone()
            .unwrap_or_else(|| PathBuf::from("builtin_six_note_ref.wav"));
        self.hub.batch_running = true;
        self.status_line =
            "Running Laws 31–34 Batch Queue (Wasserstein Micro-Dropout Healer + MirrorReceiptV2)..."
                .to_owned();
        if let Err(err) = self.bridge.submit_utility_job(move || {
            let row = execute_batch_stem_pass(label_path, &art.samples, art.sample_rate);
            crate::app::UtilityOutcome::BatchRowCompleted {
                session_epoch,
                row: Box::new(row),
            }
        }) {
            self.hub.batch_running = false;
            self.error_banner = Some(err);
        }
        self.request_repaint();
    }

    /// Imports a clean-room sampler patch/archive (`.dslibrary`, `.dspreset`, `.sfz`, `.sf2`, `.exs`)
    /// via `vx_codec::dispatch_clean_room_sampler_import`, explicitly surfacing `.dsproduct` DRM refusal.
    pub fn import_sampler_bytes(&mut self, path_or_name: &str, bytes: &[u8]) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before importing sampler patches."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        let vocab = DsEngineVocabulary::default_embedded();
        match dispatch_clean_room_sampler_import(path_or_name, bytes, &vocab) {
            Ok(catalog) => {
                let summary = SamplerImportSummary {
                    source_name: path_or_name.to_owned(),
                    format_label: format!("{:?}", catalog.source_format),
                    zone_count: catalog.zones.len(),
                    healed_binding_count: catalog.healed_path_fixes.len(),
                    drm_refused: false,
                    detail: format!(
                        "Imported {} clean-room zone(s) ({} healed binding/path notes).",
                        catalog.zones.len(),
                        catalog.healed_path_fixes.len()
                    ),
                };
                self.status_line = format!("Sampler Import ({path_or_name}): {}", summary.detail);
                self.hub.last_sampler_import = Some(summary);
                self.error_banner = None;
                self.mark_workstation_dirty("Import Clean-Room Sampler");
            }
            Err(DsPreflightError::EncryptedDsProductUnsupported(msg)) => {
                let refusal = format!(
                    "Refused DRM-encrypted .dsproduct ({path_or_name}): {msg} — VectraCraft supports only open DRM-free .dslibrary/.dspreset/.sfz/.sf2/.exs."
                );
                self.hub.last_sampler_import = Some(SamplerImportSummary {
                    source_name: path_or_name.to_owned(),
                    format_label: "EncryptedDsProduct (Refused)".to_owned(),
                    zone_count: 0,
                    healed_binding_count: 0,
                    drm_refused: true,
                    detail: refusal.clone(),
                });
                self.error_banner = Some(refusal);
            }
            Err(other) => {
                let msg = format!("Sampler import failed for {path_or_name}: {other:?}");
                self.error_banner = Some(msg);
            }
        }
        self.request_repaint();
    }

    pub fn trigger_sampler_file_picker(&mut self) {
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' before importing sampler patches."
                    .to_owned(),
            );
            self.request_repaint();
            return;
        }
        if let Some(path) = crate::app::host_dialogs::pick_sampler_or_library_file() {
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ext == "dslibrary" {
                self.mount_dslibrary_archive_zero_copy(&path);
                return;
            }
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("patch.sfz")
                .to_owned();
            match std::fs::read(&path) {
                Ok(bytes) => self.import_sampler_bytes(&name, &bytes),
                Err(err) => {
                    self.error_banner = Some(format!("Could not read {}: {err}", path.display()));
                    self.request_repaint();
                }
            }
        }
    }
}
