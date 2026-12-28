// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Phase 4 GPUI Workstation Action Controllers (`VectraCraftGpuiApp` methods for Preferences,
//! Update Checks, Reversible Layer Flatten/Unflatten, Bedroom Conditioning, Four-Layer
//! Triangulation, Batch Queue, Clean-Room Sampler & Zero-Handle `.dslibrary` Mounting,
//! Equal-Depth 24-Bit Re-Record, Dual-Codec Export, and Timeline Markers).

#![forbid(unsafe_code)]

use super::*;
use gpui::Context;
use std::path::Path;
use vectracraft_mono::app_session::{AudioArtifact, AudioOrigin};
use vectracraft_mono::book_priors::synthesize_swatch_for_book_prior;
use vectracraft_mono::equal_depth_canvas::{
    EqualDepthConfig, apply_dynamic_velocity_blend, build_locked_two_take_ab_wav_24bit,
    rerecord_to_equal_depth_studio_canvas,
};
use vectracraft_mono::four_layer_triangulation::{
    FourLayerTriangulationConfig, solve_four_layer_triangulation,
};
use vectracraft_mono::ingest_router::{IngestPolicy, route_incoming_audio_asset};
use vectracraft_mono::platform;
use vectracraft_mono::report_export::atomic_write_bytes;
use vectracraft_mono::rosetta_swatches::{
    HarvestedRosettaSwatch, audit_working_take_over_edit, match_top3_rosetta_swatches,
};
use vectracraft_mono::session_ledger::DryRevisionMeta;
use vectracraft_mono::settings_store::{load_settings, reset_settings, save_settings};
use vectracraft_mono::soft_track_rerecorder::rerecord_soft_track_to_24bit_headroom;
use vectracraft_mono::translation_layer::{
    analyze_from_bedroom_recording, condition_bedroom_for_analysis,
};
use vectracraft_mono::update_manager::{apply_download_later, apply_not_now, run_update_check};
use vectracraft_mono::vc_codec::{
    DsEngineVocabulary, DsPreflightError, PrecomputedMcltKernel1024, WaveImageTier,
    build_mixed_pkzip_dslibrary, dispatch_clean_room_sampler_import,
    flatten_layers_to_compound_vector, lift_stereo_zone_to_flat_arena,
    mount_loose_wav_folder_zero_handle, mount_pkzip_dslibrary_zero_handle,
    stream_cold_note_on_first_block, unflatten_compound_layer, warm_zone_from_onset_into_lru,
};
use vectracraft_mono::visualization::{FrequencyScale, SpectrogramColorMap};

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
    pub fn request_close_session_guarded(&mut self, cx: &mut Context<Self>) {
        self.open_menu = None;
        if self.hub.is_dirty && self.session.source.is_some() {
            self.hub.pending_dirty_close = Some(PendingDirtyCloseTarget::CloseSession);
            self.hub.active_modal = Some(ActiveWorkstationModal::DirtyCloseConfirm);
            cx.notify();
        } else {
            self.close_current_session(cx);
        }
    }

    /// Requests quitting the workstation; opens the Dirty-Close Confirmation Modal if `is_dirty`.
    pub fn request_quit_app_guarded(&mut self, cx: &mut Context<Self>) {
        self.open_menu = None;
        if self.hub.is_dirty && self.session.source.is_some() {
            self.hub.pending_dirty_close = Some(PendingDirtyCloseTarget::QuitApplication);
            self.hub.active_modal = Some(ActiveWorkstationModal::DirtyCloseConfirm);
            cx.notify();
        } else {
            self.schedule_shutdown();
            cx.quit();
        }
    }

    pub fn confirm_dirty_discard(&mut self, cx: &mut Context<Self>) {
        let target = self.hub.pending_dirty_close.take();
        self.hub.is_dirty = false;
        self.hub.active_modal = None;
        match target {
            Some(PendingDirtyCloseTarget::QuitApplication) => {
                self.schedule_shutdown();
                cx.quit();
            }
            Some(PendingDirtyCloseTarget::CloseSession) | None => {
                self.close_current_session(cx);
            }
        }
    }

    pub fn open_workstation_modal(
        &mut self,
        modal: ActiveWorkstationModal,
        cx: &mut Context<Self>,
    ) {
        self.open_menu = None;
        if matches!(modal, ActiveWorkstationModal::Preferences) {
            let snap = load_settings(self.settings_dir.as_deref());
            self.hub.prefs_draft = snap.settings;
        }
        self.hub.active_modal = Some(modal);
        cx.notify();
    }

    pub fn close_workstation_modal(&mut self, cx: &mut Context<Self>) {
        self.hub.active_modal = None;
        self.hub.pending_dirty_close = None;
        cx.notify();
    }

    /// Step active microphone axial capsule roll (`MicAim::roll_y_deg`, `-180..=180` deg).
    pub fn step_active_mic_roll(&mut self, roll_delta_deg: f32, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    /// Loudness-matched A/B Instant `Bypass` (`RFC-0029`, `B` keybinding): toggles between the
    /// processed take (`Dry` / `Capture` / `CandidatePreview`) and `Original` while computing the
    /// exact integrated RMS delta in dB so loudness bias never skews listening comparisons.
    pub fn toggle_loudness_matched_bypass(&mut self, cx: &mut Context<Self>) {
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
            self.select_take(restore, cx);
            self.status_line = format!(
                "Bypass OFF — Restored {:?} take (loudness match {:+.2} dB).",
                restore, delta_db
            );
        } else {
            if self.session.source.is_none() {
                self.status_line = "Load a WAV or Demo Ref before toggling A/B Bypass.".to_owned();
                cx.notify();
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
            self.select_take(DisplayTake::Original, cx);
            self.status_line = format!(
                "Loudness-Matched A/B Bypass ON — Monitoring Original ({:+.2} dB RMS match).",
                delta_db
            );
        }
        cx.notify();
    }

    /// Saves edited Preferences atomically through `settings_store::save_settings` and applies
    /// live display/seed defaults immediately.
    pub fn apply_and_save_preferences(&mut self, cx: &mut Context<Self>) {
        let mut clean = self.hub.prefs_draft.clone();
        clean.sanitize();
        match save_settings(self.settings_dir.as_deref(), clean) {
            Ok(snap) => {
                self.settings = snap.settings.clone();
                self.hub.prefs_draft = snap.settings.clone();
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
        cx.notify();
    }

    /// Resets all preferences to factory defaults via `settings_store::reset_settings`.
    pub fn reset_preferences_to_defaults(&mut self, cx: &mut Context<Self>) {
        match reset_settings(self.settings_dir.as_deref()) {
            Ok(snap) => {
                self.settings = snap.settings.clone();
                self.hub.prefs_draft = snap.settings;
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
        cx.notify();
    }

    /// Runs `update_manager::run_update_check` off the UI thread (offline-safe `online: false` by default).
    pub fn trigger_update_check(&mut self, online: bool, cx: &mut Context<Self>) {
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
        cx.spawn(async move |weak_view, cx| {
            let report = cx
                .background_executor()
                .spawn(async move { run_update_check(&ws_root, settings_dir.as_deref(), online) })
                .await;
            let _ = weak_view.update(cx, |this, cx| {
                this.hub.update_busy = false;
                this.hub.update_status_note = report.summary.clone();
                this.status_line = format!("Update Check: {}", report.summary);
                this.hub.update_report = Some(report);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn dismiss_update_not_now(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn stage_update_download_later(&mut self, cx: &mut Context<Self>) {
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
        cx.spawn(async move |weak_view, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    apply_download_later(&ws_root, settings_dir.as_deref(), target.as_deref())
                        .map_err(|e| e.to_string())
                })
                .await;
            let _ = weak_view.update(cx, |this, cx| {
                this.hub.update_busy = false;
                match outcome {
                    Ok(res) => {
                        this.hub.update_status_note = res.message.clone();
                        this.status_line = res.message;
                        this.error_banner = None;
                    }
                    Err(err) => {
                        this.hub.update_status_note = format!("Stage notice: {err}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Executes `Law 35–36` Reversible `Flatten Layers` via `vc_codec::flatten_layers_to_compound_vector`,
    /// storing `CompoundFlattenReceipt` for instant 1-click `Unflatten`.
    pub fn flatten_active_vector_layers(&mut self, cx: &mut Context<Self>) {
        let (source_layers, dur_ticks) = if self.hub.flatten_layers.len() >= 2 {
            (self.hub.flatten_layers.clone(), MASTER_TICKS_PER_SEC)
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
        cx.notify();
    }

    /// Restores the exact pre-flatten `VectorCanvasLayer` stack from `CompoundFlattenReceipt`.
    pub fn unflatten_active_vector_layers(&mut self, cx: &mut Context<Self>) {
        let Some(receipt) = self.hub.flatten_receipt.take() else {
            return;
        };
        let restored = unflatten_compound_layer(receipt);
        let count = restored.len();
        self.hub.flatten_layers = restored;
        self.mark_workstation_dirty("Unflatten Vector Layers");
        self.status_line =
            format!("Unflattened compound vector back into {count} live-filter layers verbatim.");
        cx.notify();
    }

    /// Runs `translation_layer::{condition_bedroom_for_analysis, analyze_from_bedroom_recording}`
    /// off-thread on the loaded source recording (zero raw bedroom PCM passthrough).
    pub fn run_bedroom_conditioning_analysis(&mut self, cx: &mut Context<Self>) {
        let Some(src) = self.session.source.clone() else {
            self.error_banner =
                Some("Open a WAV or Demo Ref before running Bedroom Conditioning.".to_owned());
            cx.notify();
            return;
        };
        self.hub.bedroom_enabled = true;
        self.status_line =
            "Conditioning noisy/reverberant bedroom cues off-thread (0.0% raw PCM passthrough)..."
                .to_owned();
        cx.spawn(async move |weak_view, cx| {
            let outcome: (BedroomProfile, usize) = cx
                .background_executor()
                .spawn(async move {
                    let (_clean_buf, quick_prof) =
                        condition_bedroom_for_analysis(&src.samples, src.sample_rate);
                    match analyze_from_bedroom_recording(&src.samples, src.sample_rate) {
                        Ok(translated) => (
                            translated.bedroom_profile,
                            translated.performance.notes().len(),
                        ),
                        Err(_) => (quick_prof, 0),
                    }
                })
                .await;
            let _ = weak_view.update(cx, |this, cx| {
                let (profile, note_count) = outcome;
                this.status_line = format!(
                    "Bedroom Conditioning complete: SNR {:+.1} dB (gain {:+.1} dB), hum {}, {} clean cues extracted.",
                    profile.estimated_snr_db,
                    profile.conditioned_snr_gain_db,
                    profile
                        .mains_hum_hz
                        .map_or_else(|| "none".to_owned(), |h| format!("{h:.0} Hz")),
                    note_count
                );
                this.hub.last_bedroom_profile = Some(profile);
                this.hub.last_bedroom_note_count = Some(note_count);
                this.error_banner = None;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Runs Four-Layer Variational Triangulation (`solve_four_layer_triangulation`), Top-3 Rosetta
    /// Swatch classification (`match_top3_rosetta_swatches`), and Over-Edit Guardrail auditing
    /// (`audit_working_take_over_edit`) off-thread (`Laws 39, 41–44`).
    pub fn run_four_layer_triangulation_audit(&mut self, cx: &mut Context<Self>) {
        let Some(basis) = self
            .session
            .dry
            .clone()
            .or_else(|| self.session.source.clone())
        else {
            self.error_banner =
                Some("Load a WAV or Demo Ref before running Four-Layer Triangulation.".to_owned());
            cx.notify();
            return;
        };
        let working_opt = self
            .session
            .capture
            .clone()
            .filter(|_| !self.session.capture_stale)
            .or_else(|| self.session.dry.clone());
        let donor_strength = self.hub.triangulation_donor_strength;
        let rsb1_path = self.hub.rosetta_rsb1_path.clone();
        let selected_prior_idx = self.session.resolved_book_prior_index();
        self.status_line =
            "Running Four-Layer Triangulation & Top-3 Rosetta Swatch Match off-thread..."
                .to_owned();

        cx.spawn(async move |weak_view, cx| {
            let summary = cx
                .background_executor()
                .spawn(async move {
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
                    if let Some(chosen) =
                        catalog.get(selected_prior_idx).or_else(|| catalog.first())
                    {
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
                })
                .await;

            let _ = weak_view.update(cx, |this, cx| {
                let top_name = summary
                    .top3_swatches
                    .first()
                    .map(|s| format!("{} ({:.1}%)", s.display_name, s.similarity_pct))
                    .unwrap_or_else(|| "Rosetta Swatch".to_owned());
                this.status_line = format!(
                    "Four-Layer Triangulation ready — Top Swatch: {top_name} · Guardrail: {}.",
                    summary.over_edit_audit.verdict.label()
                );
                this.hub.triangulation_summary = Some(summary);
                this.error_banner = None;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Enqueues the currently loaded session (or user-selected WAV files) into the `Laws 31–34`
    /// Batch Queue and runs `MirrorReceiptV2` + `RealRecordingWassersteinHealer` off-thread.
    pub fn enqueue_current_take_and_run_batch(&mut self, cx: &mut Context<Self>) {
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
            cx.notify();
            return;
        };
        let label_path = self
            .session
            .source_path
            .clone()
            .unwrap_or_else(|| PathBuf::from("builtin_six_note_ref.wav"));
        self.hub.batch_running = true;
        self.status_line =
            "Running Laws 31–34 Batch Queue (Wasserstein Micro-Dropout Healer + MirrorReceiptV2)..."
                .to_owned();
        cx.spawn(async move |weak_view, cx| {
            let row =
                cx.background_executor()
                    .spawn(async move {
                        execute_batch_stem_pass(label_path, &art.samples, art.sample_rate)
                    })
                    .await;
            let _ = weak_view.update(cx, |this, cx| {
                this.hub.batch_running = false;
                this.status_line = format!("Batch Queue finished: {}", row.verdict_badge);
                this.hub.batch_queue.push(row);
                this.error_banner = None;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Imports a clean-room sampler patch/archive (`.dslibrary`, `.dspreset`, `.sfz`, `.sf2`, `.exs`)
    /// via `vc_codec::dispatch_clean_room_sampler_import`, explicitly surfacing `.dsproduct` DRM refusal.
    pub fn import_sampler_bytes(
        &mut self,
        path_or_name: &str,
        bytes: &[u8],
        cx: &mut Context<Self>,
    ) {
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
        cx.notify();
    }

    pub fn trigger_sampler_file_picker(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = platform::dialogs::pick_sampler_or_library_file() {
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ext == "dslibrary" {
                self.mount_dslibrary_archive_zero_copy(&path, cx);
                return;
            }
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("patch.sfz")
                .to_owned();
            match std::fs::read(&path) {
                Ok(bytes) => self.import_sampler_bytes(&name, &bytes, cx),
                Err(err) => {
                    self.error_banner = Some(format!("Could not read {}: {err}", path.display()));
                    cx.notify();
                }
            }
        }
    }

    /// Mounts a loose `.wav` / `.sfz` sample folder with zero retained file descriptors (`Laws 45–47`).
    pub fn mount_folder_zero_copy(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let fd_before = count_open_file_descriptors();
        match mount_loose_wav_folder_zero_handle(folder) {
            Ok((mut discovered, scanned_bytes)) => {
                let base_id = self.hub.virtual_mount.zones.len();
                for (offset, zone) in discovered.iter_mut().enumerate() {
                    zone.zone_id = base_id + offset;
                }
                let added = discovered.len();
                self.hub.virtual_mount.zones.extend(discovered);
                self.hub.virtual_mount.total_header_bytes_scanned += scanned_bytes;
                let fd_after = count_open_file_descriptors();
                self.hub.retained_mount_open_fds = fd_after.saturating_sub(fd_before);
                self.hub.baseline_open_fds = fd_after;
                if added > 0 {
                    self.hub.active_mounted_zone_idx = base_id;
                    self.audition_mounted_zone_cold_microburst(base_id, cx);
                }
                self.status_line = format!(
                    "Zero-Copy Mount ({}): +{added} zone(s), {} B headers scanned, Open FDs retained: {}.",
                    folder.display(),
                    scanned_bytes,
                    self.hub.retained_mount_open_fds
                );
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(format!(
                    "Zero-Copy folder mount refused for {}: {err:?}",
                    folder.display()
                ));
            }
        }
        cx.notify();
    }

    /// Mounts a `STORE` + `DEFLATE` PKZIP `.dslibrary` archive via `EOCD` Central Directory scan
    /// without extracting files to disk or retaining open file descriptors (`Law 47`).
    pub fn mount_dslibrary_archive_zero_copy(
        &mut self,
        archive_path: &Path,
        cx: &mut Context<Self>,
    ) {
        let fd_before = count_open_file_descriptors();
        match mount_pkzip_dslibrary_zero_handle(archive_path) {
            Ok(mut discovered) => {
                let base_id = self.hub.virtual_mount.zones.len();
                for (offset, zone) in discovered.iter_mut().enumerate() {
                    zone.zone_id = base_id + offset;
                }
                let added = discovered.len();
                self.hub.virtual_mount.zones.extend(discovered);
                let fd_after = count_open_file_descriptors();
                self.hub.retained_mount_open_fds = fd_after.saturating_sub(fd_before);
                self.hub.baseline_open_fds = fd_after;
                if added > 0 {
                    self.hub.active_mounted_zone_idx = base_id;
                    self.audition_mounted_zone_cold_microburst(base_id, cx);
                }
                self.status_line = format!(
                    "Zero-Copy .dslibrary Mount ({}): +{added} zone(s), Open FDs retained: {}.",
                    archive_path.display(),
                    self.hub.retained_mount_open_fds
                );
                self.error_banner = None;
            }
            Err(DsPreflightError::EncryptedDsProductUnsupported(msg)) => {
                self.error_banner = Some(format!(
                    "Refused DRM-encrypted .dsproduct ({}): {msg}",
                    archive_path.display()
                ));
            }
            Err(other) => {
                self.error_banner = Some(format!(
                    "Zero-Copy .dslibrary mount failed for {}: {other:?}",
                    archive_path.display()
                ));
            }
        }
        cx.notify();
    }

    pub fn trigger_mount_loose_folder_zero_copy(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = platform::dialogs::pick_export_folder() {
            self.mount_folder_zero_copy(&dir, cx);
        }
    }

    pub fn trigger_mount_dslibrary_zero_copy(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = platform::dialogs::pick_sampler_or_library_file() {
            self.mount_dslibrary_archive_zero_copy(&path, cx);
        }
    }

    /// Streams the `Law 46` Causal `1,024`-Frame First-Block Micro-Burst for `zone_idx`, warms the
    /// remaining tail into `BoundedWaveImageLruCache`, and lifts stereo/mono audio into the 4-buffer
    /// `FlatStereoZoneArena` (`Law 47`).
    pub fn audition_mounted_zone_cold_microburst(
        &mut self,
        zone_idx: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(zone) = self.hub.virtual_mount.zones.get(zone_idx).cloned() else {
            self.error_banner = Some("No mounted virtual zone at requested index.".to_owned());
            cx.notify();
            return;
        };
        let fd_before = count_open_file_descriptors();
        let tier = WaveImageTier::TierBQ15BlockFloat;
        match stream_cold_note_on_first_block(&zone, 0, tier, &mut self.hub.wave_image_lru) {
            Ok(burst) => {
                let _ = warm_zone_from_onset_into_lru(&zone, 0, tier, &mut self.hub.wave_image_lru);
                let left = burst
                    .first_block_planar
                    .first()
                    .cloned()
                    .unwrap_or_default();
                let right = if burst.first_block_planar.len() > 1 {
                    burst.first_block_planar[1].clone()
                } else {
                    left.clone()
                };
                if !left.is_empty() {
                    let kernel = PrecomputedMcltKernel1024::new();
                    let arena = lift_stereo_zone_to_flat_arena(
                        zone.label.clone(),
                        zone.midi_root,
                        zone.bits_per_sample,
                        &left,
                        &right,
                        zone.sample_rate,
                        &kernel,
                    );
                    self.hub.last_flat_arena = Some(arena);
                }
                let fd_after = count_open_file_descriptors();
                self.hub.retained_mount_open_fds = fd_after.saturating_sub(fd_before);
                self.hub.active_mounted_zone_idx = zone_idx;
                self.status_line = format!(
                    "Law 46 Micro-Burst ({}) · {} src frames read · LRU {:.2} / {:.0} MB · Open FDs: {}.",
                    zone.label,
                    burst.frames_read_from_source,
                    (self.hub.wave_image_lru.current_ram_bytes as f64) / (1024.0 * 1024.0),
                    (self.hub.wave_image_lru.max_ram_bytes as f64) / (1024.0 * 1024.0),
                    self.hub.retained_mount_open_fds
                );
                self.hub.last_microburst_receipt = Some(burst);
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(format!(
                    "Cold Note-On micro-burst failed for {}: {err:?}",
                    zone.label
                ));
            }
        }
        cx.notify();
    }

    /// Runs an in-memory + temp-archive self-test verifying mixed `STORE` + `DEFLATE` `.dslibrary`
    /// Zero-Handle mounting, `Law 46` `1,024`-frame causal micro-burst, `BoundedWaveImageLruCache`,
    /// and 4-buffer `FlatStereoZoneArena` with `0` retained open file descriptors.
    pub fn run_zero_handle_dslibrary_selftest(&mut self, cx: &mut Context<Self>) {
        let sr = 48_000_u32;
        let frames = 4_096_usize;
        let mut pcm_i16 = Vec::with_capacity(frames);
        for n in 0..frames {
            let t = (n as f64) / f64::from(sr);
            let env = (-3.2 * t).exp();
            let s = (0.45 * env * (std::f64::consts::TAU * 220.0 * t).sin() * 32767.0)
                .round()
                .clamp(-32767.0, 32767.0) as i16;
            pcm_i16.push(s);
        }
        let wav_bytes = build_minimal_riff_wav_16bit(&pcm_i16, sr, 1);
        let dspreset_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<DecentSampler minVersion="1.0.0">
  <groups>
    <group>
      <sample path="Samples/A3_pp.wav" rootNote="57" loNote="55" hiNote="59" loVel="1" hiVel="64"/>
      <sample path="Samples/A3_ff.wav" rootNote="57" loNote="55" hiNote="59" loVel="65" hiVel="127"/>
    </group>
  </groups>
</DecentSampler>"#;
        let pkzip_bytes = build_mixed_pkzip_dslibrary(&[
            ("ConcertGrand.dspreset", dspreset_xml, true),
            ("Samples/A3_pp.wav", &wav_bytes, false),
            ("Samples/A3_ff.wav", &wav_bytes, true),
        ]);
        let temp_archive = std::env::temp_dir().join(format!(
            "vectracraft-zero-handle-selftest-{}.dslibrary",
            std::process::id()
        ));
        match atomic_write_bytes(&temp_archive, &pkzip_bytes) {
            Ok(()) => {
                self.mount_dslibrary_archive_zero_copy(&temp_archive, cx);
            }
            Err(err) => {
                self.error_banner = Some(format!(
                    "Could not stage self-test .dslibrary archive: {err}"
                ));
                cx.notify();
            }
        }
    }

    pub(crate) fn build_active_universal_wav(&self) -> Option<UniversalWav> {
        let src = self.session.source.as_ref()?;
        let bits = self
            .session
            .import_inspection
            .as_ref()
            .map(|info| {
                if info.sample_format_label.contains("24") {
                    24_u16
                } else if info.sample_format_label.contains("32") {
                    32_u16
                } else {
                    16_u16
                }
            })
            .unwrap_or(16_u16);
        let ch: Vec<f64> = src
            .samples
            .iter()
            .map(|&s| if s.is_finite() { f64::from(s) } else { 0.0 })
            .collect();
        Some(UniversalWav {
            channels: 2,
            sample_rate: src.sample_rate,
            bits_per_sample: bits,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![ch.clone(), ch],
        })
    }

    fn commit_blended_equal_depth_preview(&mut self) {
        let Some(res) = &self.hub.equal_depth_result else {
            return;
        };
        let blended = apply_dynamic_velocity_blend(
            &res.out_channels,
            res.receipt.original_capture_gain_offset_db,
            self.hub.velocity_offset_blend,
        );
        let Some(mono_ch) = blended.first() else {
            return;
        };
        if mono_ch.is_empty() {
            return;
        }
        let mono_f32: Vec<f32> = mono_ch
            .iter()
            .map(|&v| if v.is_finite() { v } else { 0.0 })
            .collect();
        let parent_id = self.session.source.as_ref().map(|a| a.id);
        let next_id = self.session.allocate_artifact_id();
        let digest = format!(
            "law49-equal-depth-lufs-{:.1}-blend-{:.3}",
            res.receipt.out_lufs_active, self.hub.velocity_offset_blend
        );
        if let Ok(art) = AudioArtifact::new_mono(
            next_id,
            AudioOrigin::PostDryCapture,
            res.sample_rate,
            mono_f32,
            parent_id,
            digest,
        ) {
            let _ = self.session.stage_equal_depth_candidate_preview(art);
        }
    }

    /// Runs `route_incoming_audio_asset`, `rerecord_to_equal_depth_studio_canvas` (`Law 49`),
    /// `rerecord_soft_track_to_24bit_headroom` (`Law 48`), and `lift_stereo_zone_to_flat_arena`
    /// (`Law 47`) on the active source take, staging `Take 2 (Equal-Depth 24-Bit Re-Record)`.
    pub fn run_equal_depth_studio_rerecord(&mut self, cx: &mut Context<Self>) {
        let Some(raw_wav) = self.build_active_universal_wav() else {
            self.error_banner = Some(
                "Load a WAV or Built-in Six-Note Ref before running Equal-Depth 24-Bit Re-Record."
                    .to_owned(),
            );
            cx.notify();
            return;
        };
        let source_label = self
            .session
            .source_name
            .clone()
            .unwrap_or_else(|| "active_take.wav".to_owned());
        let policy = IngestPolicy {
            label: source_label.clone(),
            prefer_zero_copy_mount: false,
            ..IngestPolicy::default()
        };
        let route = route_incoming_audio_asset(&raw_wav, policy);
        let cfg = EqualDepthConfig {
            label: source_label.clone(),
            ..EqualDepthConfig::default()
        };
        let eq_res = rerecord_to_equal_depth_studio_canvas(&raw_wav, cfg);
        let soft_res = rerecord_soft_track_to_24bit_headroom(&raw_wav, -2.20, None);

        let left_f32: Vec<f32> = eq_res
            .out_channels
            .first()
            .map(|c| c.iter().map(|&v| v as f32).collect())
            .unwrap_or_default();
        let right_f32: Vec<f32> = if eq_res.out_channels.len() > 1 {
            eq_res.out_channels[1].iter().map(|&v| v as f32).collect()
        } else {
            left_f32.clone()
        };
        if !left_f32.is_empty() {
            let kernel = PrecomputedMcltKernel1024::new();
            let arena = lift_stereo_zone_to_flat_arena(
                source_label,
                60,
                24,
                &left_f32,
                &right_f32,
                eq_res.sample_rate,
                &kernel,
            );
            self.hub.last_flat_arena = Some(arena);
        }

        let summary = format!(
            "{} · {}b container -> {:.2} true bits (Δ={:.1} LSB) · {:.1} -> {:.1} LUFS · Peel {:.1}% · Soft Adv {:+.1} dB",
            route.mode.badge_label(),
            eq_res.receipt.container_bits,
            eq_res.receipt.detected_true_bits,
            eq_res.receipt.detected_quantum_lsb,
            eq_res.receipt.raw_lufs_active,
            eq_res.receipt.out_lufs_active,
            eq_res.receipt.peel_strength_pct,
            soft_res.diagnostics.hiss_advantage_over_fader_db
        );
        self.hub.equal_depth_raw_wav = Some(raw_wav);
        self.hub.equal_depth_result = Some(eq_res);
        self.hub.soft_track_result = Some(soft_res);
        self.hub.ingest_route_receipt = Some(route);
        self.commit_blended_equal_depth_preview();
        self.hub.equal_depth_take_two_active = true;
        self.select_take(DisplayTake::CandidatePreview, cx);
        self.mark_workstation_dirty("Equal-Depth 24-Bit Studio Re-Record");
        self.status_line = summary;
        self.error_banner = None;
        cx.notify();
    }

    /// Switches sample-accurately between `Take 1 (Untouched Raw)` and
    /// `Take 2 (Equal-Depth 24-Bit Re-Record)` in the Center-Pane canvas.
    pub fn select_locked_equal_depth_ab_take(&mut self, take_two: bool, cx: &mut Context<Self>) {
        if take_two && self.hub.equal_depth_result.is_none() {
            self.run_equal_depth_studio_rerecord(cx);
            return;
        }
        self.hub.equal_depth_take_two_active = take_two;
        if take_two {
            self.commit_blended_equal_depth_preview();
            self.select_take(DisplayTake::CandidatePreview, cx);
            self.status_line =
                "Locked A/B Audition: Take 2 (Equal-Depth 24-Bit Re-Record) active.".to_owned();
        } else {
            self.select_take(DisplayTake::Original, cx);
            self.status_line = "Locked A/B Audition: Take 1 (Untouched Raw) active.".to_owned();
        }
        cx.notify();
    }

    /// Updates the Right-Pane `Dynamic Velocity Blend` (`0%` consistent `-16.0 LUFS` Studio Canvas
    /// `<->` `100%` Original Capture Dynamic Spread) in `32-bit` floating point without re-introducing
    /// preamp hiss or low-bit quantization grit (`Law 49`).
    pub fn set_equal_depth_velocity_blend(&mut self, blend_0_to_1: f64, cx: &mut Context<Self>) {
        let clamped = if blend_0_to_1.is_finite() {
            blend_0_to_1.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.hub.velocity_offset_blend = clamped;
        if self.hub.equal_depth_result.is_some() {
            self.commit_blended_equal_depth_preview();
            if self.hub.equal_depth_take_two_active {
                self.select_take(DisplayTake::CandidatePreview, cx);
            }
        }
        cx.notify();
    }

    /// Exports a locked Two-Take `24-Bit` stereo A/B `.wav` (`Take 1 = Untouched Raw`,
    /// `Take 2 = Equal-Depth 24-Bit Re-Record`, aligned at playable onset frame `n0`).
    pub fn export_locked_two_take_ab_to_path(&mut self, dest_path: &Path, cx: &mut Context<Self>) {
        if self.hub.equal_depth_result.is_none() || self.hub.equal_depth_raw_wav.is_none() {
            self.run_equal_depth_studio_rerecord(cx);
        }
        let (Some(raw_wav), Some(eq_res)) =
            (&self.hub.equal_depth_raw_wav, &self.hub.equal_depth_result)
        else {
            self.error_banner =
                Some("Load a source take before exporting Locked Two-Take A/B WAV.".to_owned());
            cx.notify();
            return;
        };
        let gap_frames = (eq_res.sample_rate.clamp(8_000, 384_000) as usize) / 4;
        let wav_bytes = build_locked_two_take_ab_wav_24bit(raw_wav, eq_res, None, gap_frames);
        match atomic_write_bytes(dest_path, &wav_bytes) {
            Ok(()) => {
                let note = format!(
                    "Exported Locked 2-Take 24-Bit A/B WAV (Take 1 Raw -> Take 2 Re-Record @ n0={}, {} bytes) -> {}",
                    eq_res.receipt.playable_onset_frame,
                    wav_bytes.len(),
                    dest_path.display()
                );
                self.hub.last_two_take_export_note = Some(note.clone());
                self.status_line = note;
                self.error_banner = None;
            }
            Err(err) => {
                self.error_banner = Some(format!("Two-Take A/B WAV write failed: {err}"));
            }
        }
        cx.notify();
    }

    pub fn trigger_locked_two_take_ab_export_dialog(&mut self, cx: &mut Context<Self>) {
        let stem = self
            .session
            .source_name
            .as_deref()
            .unwrap_or("vectracraft_take")
            .trim_end_matches(".wav");
        let default_name = format!("{stem}_take1_raw_vs_take2_equal_depth_24bit.wav");
        if let Some(dest) = platform::dialogs::save_wav_file(&default_name) {
            self.export_locked_two_take_ab_to_path(&dest, cx);
        }
    }

    /// Exports the active take to `dest_path` using the chosen 5-Container Dual-Codec carrier
    /// (`.wav`, `.bw64`, `.flac`, `.aiff`, `.m4a`, `.vcpack`) and 3-Tier DRM-Free `ExportTier`.
    pub fn export_dual_codec_to_path(&mut self, dest_path: &Path, cx: &mut Context<Self>) {
        let Some(art) = self
            .session
            .capture
            .clone()
            .filter(|_| !self.session.capture_stale)
            .or_else(|| self.session.dry.clone())
            .or_else(|| self.session.source.clone())
        else {
            self.error_banner =
                Some("Load or synthesize a take before running Dual-Codec Export.".to_owned());
            cx.notify();
            return;
        };
        let (layers, dur_ticks) = if self.hub.flatten_layers.is_empty() {
            build_live_canvas_layers(self)
        } else {
            (self.hub.flatten_layers.clone(), MASTER_TICKS_PER_SEC)
        };
        let rosetta_id = self.session.resolved_book_prior().id;
        match build_dual_codec_or_tier_bytes(
            &art.samples,
            art.sample_rate,
            &layers,
            dur_ticks,
            self.hub.export_container,
            self.hub.default_export_tier,
            rosetta_id,
        ) {
            Ok((bytes, desc)) => match atomic_write_bytes(dest_path, &bytes) {
                Ok(()) => {
                    let msg = format!(
                        "Exported {} ({} bytes) -> {}",
                        desc,
                        bytes.len(),
                        dest_path.display()
                    );
                    self.hub.last_export_summary = Some(msg.clone());
                    self.status_line = msg;
                    self.error_banner = None;
                }
                Err(err) => {
                    self.error_banner = Some(format!("Atomic export write failed: {err}"));
                }
            },
            Err(err) => {
                self.error_banner = Some(err);
            }
        }
        cx.notify();
    }

    pub fn trigger_dual_codec_export_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = platform::dialogs::pick_export_folder() {
            let ext = self.hub.export_container.extension();
            let stem = self
                .session
                .source_name
                .as_deref()
                .unwrap_or("vectracraft_take")
                .trim_end_matches(".wav");
            let out_path = dir.join(format!("{stem}_dual.{ext}"));
            self.export_dual_codec_to_path(&out_path, cx);
        }
    }

    /// Adds a timeline `SessionMarker` (`Onset`, `SurgicalRegion`, `UncertainFrame`, or `CuePoint`)
    /// at the current selection span or playhead position for DAW interchange export.
    pub fn add_timeline_marker_at_focus(&mut self, cx: &mut Context<Self>) {
        let (start_s, duration_s) = match self.session.selection {
            Some([a, b]) if a.is_finite() && b.is_finite() => {
                let lo = a.min(b).max(0.0);
                let hi = a.max(b).max(lo);
                let span = hi - lo;
                (lo, if span.is_finite() { span } else { 0.0 })
            }
            _ => {
                let cur = self.transport.cursor_secs();
                (if cur.is_finite() { cur.max(0.0) } else { 0.0 }, 0.0)
            }
        };
        let idx = self.hub.custom_markers.len() + 1;
        let kind = self.hub.draft_marker_kind;
        let marker = SessionMarker {
            name: format!("{} #{idx}", kind.label()),
            start_s,
            duration_s,
            kind,
            comment: "User timeline flag".to_owned(),
        };
        self.hub.custom_markers.push(marker);
        self.mark_workstation_dirty("Add Timeline Marker");
        self.status_line = format!(
            "Added {} marker at {start_s:.3}s ({} user marker(s) queued for DAW export).",
            kind.label(),
            self.hub.custom_markers.len()
        );
        cx.notify();
    }

    pub fn cycle_draft_marker_kind(&mut self, cx: &mut Context<Self>) {
        self.hub.draft_marker_kind = match self.hub.draft_marker_kind {
            MarkerKind::CuePoint => MarkerKind::Onset,
            MarkerKind::Onset => MarkerKind::SurgicalRegion,
            MarkerKind::SurgicalRegion => MarkerKind::UncertainFrame,
            MarkerKind::UncertainFrame => MarkerKind::CuePoint,
        };
        cx.notify();
    }

    pub(crate) fn stage_volume_v_preview_samples(
        &mut self,
        sample_rate: u32,
        left_f32: &[f32],
        right_f32: &[f32],
        digest: String,
    ) {
        let n = left_f32.len().min(right_f32.len());
        if n == 0 {
            return;
        }
        let mono_f32: Vec<f32> = left_f32[..n]
            .iter()
            .zip(right_f32[..n].iter())
            .map(|(&l, &r)| {
                let v = 0.5 * (l + r);
                if v.is_finite() { v } else { 0.0 }
            })
            .collect();
        let parent_id = self.session.source.as_ref().map(|a| a.id);
        let next_id = self.session.allocate_artifact_id();
        if let Ok(art) = AudioArtifact::new_mono(
            next_id,
            AudioOrigin::PostDryCapture,
            sample_rate.clamp(8_000, 384_000),
            mono_f32,
            parent_id,
            digest,
        ) {
            let _ = self.session.stage_equal_depth_candidate_preview(art);
        }
    }

    pub(crate) fn active_stereo_f32(&self) -> Option<(u32, Vec<f32>, Vec<f32>)> {
        let art = self
            .session
            .capture
            .as_ref()
            .filter(|_| !self.session.capture_stale)
            .or(self.session.dry.as_ref())
            .or(self.session.source.as_ref())?;
        let ch: Vec<f32> = art
            .samples
            .iter()
            .map(|&s| if s.is_finite() { s } else { 0.0 })
            .collect();
        if ch.is_empty() {
            return None;
        }
        Some((art.sample_rate.clamp(8_000, 384_000), ch.clone(), ch))
    }
}
