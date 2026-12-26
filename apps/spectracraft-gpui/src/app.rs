// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Top-level native GPUI desktop workstation view for SpectraCraft.
//!
//! Coordinates:
//! - `AppSession` (authoritative framework-neutral state, provenance, Undo/Redo, export guards)
//! - `GpuiJobBridge` (bounded background worker pool + LRU spectrogram tile cache)
//! - `TransportController` (`rodio` authoritative playback clock)
//! - `audio_canvas` (cached GPU `RenderImage` spectrogram + peaks + playhead/selection)
//! - `inspector` (five-stage pipeline controls, `SC-GOV-04` review gate, atomic export)
//! - `settings_store` (`craft-settings` workspace preference persistence)

use crate::audio_canvas::{
    AudioCanvasData, TileTextureCache, audio_canvas_element, canvas_point_to_time_and_spec_y,
    compute_canvas_lane_rects, hit_test_bezier_pitch_handle, hit_test_bezier_pitch_knot,
    hit_test_vector_pin_badge, lane_y_frac_top_to_thread_hz, pointer_x_to_spectrogram_time_secs,
    pointer_y_to_spectrogram_hz, x_to_time_secs,
};
use crate::bridge::{BridgeShutdownHandle, GpuiJobBridge, TileViewportRequest, UtilityOutcome};
use crate::help_about::{HelpAboutTab, render_help_about_modal};
use crate::inspector::render_inspector;
use crate::theme;
use crate::transport::TransportController;
pub use crate::workstation_panels::WorkstationHubState;
use gpui::{
    App, Bounds, Context, FocusHandle, Focusable, IntoElement, KeyBinding, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Render, SharedString, Window, actions,
    div, prelude::*, px,
};
use spectracraft_mono::app_jobs::JobOutcome;
use spectracraft_mono::app_session::{
    AppSession, AudioArtifact, AudioOrigin, DisplayTake, ExportTarget, LoadedNativeProject,
    SessionPresetFile, compute_import_inspection, midi_note_label,
    snap_hz_to_nearest_equal_temperament,
};
use spectracraft_mono::book_priors::{RealtimeSliderParams, SoloVectorStem};
use spectracraft_mono::daw_bridge::{
    self, EditorTarget, ExportBitDepth, InterchangeExportRequest, StemTrack,
};
use spectracraft_mono::pipeline::{self, PluginId};
use spectracraft_mono::platform;
use spectracraft_mono::qa;
use spectracraft_mono::region_edit::RegionFixAction;
use spectracraft_mono::reperform::{
    CharacterTarget, NoteConsistencyTargetMode, NoteEditPatch, NoteSummaryReport,
    PitchInterpretationConfig, PitchPlacementMode, RepickPatch, StraightenMode,
};
use spectracraft_mono::report_export;
use spectracraft_mono::settings_store::{self, ReconstructPreset, SpectraCraftSettings};
use spectracraft_mono::studio_catalog::{MicAim, MicSlot, Pattern, RoomPreset, SourceCategory};
use spectracraft_mono::technical_report;
use spectracraft_mono::visualization::{
    CursorMeasurementReadout, FrequencyScale, Peaks, SpectrogramColorMap, SpectrogramResolution,
    measure_cursor_at, y_frac_to_freq_hz,
};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

actions!(
    spectracraft_gpui,
    [
        PlayPause,
        StopTransport,
        OpenHelpModal,
        OpenShortcutOverlay,
        ToggleLoudnessBypass,
        OpenPreferencesModal,
        UndoEdit,
        RedoEdit,
        ZoomIn,
        ZoomOut,
        FitView,
        SelectOriginalTake,
        SelectDryTake,
        SelectCaptureTake,
        SelectPreviewTake,
        QuitApp,
    ]
);

pub fn register_keybindings(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("space", PlayPause, Some("SpectraCraftWorkspace")),
        KeyBinding::new("escape", StopTransport, Some("SpectraCraftWorkspace")),
        KeyBinding::new("f1", OpenHelpModal, Some("SpectraCraftWorkspace")),
        KeyBinding::new("?", OpenShortcutOverlay, Some("SpectraCraftWorkspace")),
        KeyBinding::new("cmd-k", OpenShortcutOverlay, Some("SpectraCraftWorkspace")),
        KeyBinding::new("ctrl-k", OpenShortcutOverlay, Some("SpectraCraftWorkspace")),
        KeyBinding::new("b", ToggleLoudnessBypass, Some("SpectraCraftWorkspace")),
        KeyBinding::new("cmd-,", OpenPreferencesModal, Some("SpectraCraftWorkspace")),
        KeyBinding::new(
            "ctrl-,",
            OpenPreferencesModal,
            Some("SpectraCraftWorkspace"),
        ),
        KeyBinding::new("ctrl-z", UndoEdit, Some("SpectraCraftWorkspace")),
        KeyBinding::new("cmd-z", UndoEdit, Some("SpectraCraftWorkspace")),
        KeyBinding::new("ctrl-shift-z", RedoEdit, Some("SpectraCraftWorkspace")),
        KeyBinding::new("cmd-shift-z", RedoEdit, Some("SpectraCraftWorkspace")),
        KeyBinding::new("ctrl-q", QuitApp, Some("SpectraCraftWorkspace")),
        KeyBinding::new("cmd-q", QuitApp, Some("SpectraCraftWorkspace")),
        KeyBinding::new("=", ZoomIn, Some("SpectraCraftWorkspace")),
        KeyBinding::new("-", ZoomOut, Some("SpectraCraftWorkspace")),
        KeyBinding::new("0", FitView, Some("SpectraCraftWorkspace")),
        KeyBinding::new("1", SelectOriginalTake, Some("SpectraCraftWorkspace")),
        KeyBinding::new("2", SelectDryTake, Some("SpectraCraftWorkspace")),
        KeyBinding::new("3", SelectCaptureTake, Some("SpectraCraftWorkspace")),
        KeyBinding::new("4", SelectPreviewTake, Some("SpectraCraftWorkspace")),
    ]);
}

/// Top-level cascading menu bar categories for the native GPUI workstation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspaceMenu {
    File,
    Edit,
    View,
    Reconstruct,
    NoteChord,
    Region,
    Capture,
    Export,
    Help,
}

impl WorkspaceMenu {
    pub const fn label(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Edit => "Edit",
            Self::View => "View",
            Self::Reconstruct => "Reconstruct",
            Self::NoteChord => "Note & Chord",
            Self::Region => "Region",
            Self::Capture => "Capture",
            Self::Export => "Export",
            Self::Help => "Help",
        }
    }
}

/// Primary native GPUI desktop workstation entity.
pub struct SpectraCraftGpuiApp {
    pub session: AppSession,
    pub bridge: GpuiJobBridge,
    pub transport: TransportController,
    pub texture_cache: TileTextureCache,
    pub settings: SpectraCraftSettings,
    pub settings_dir: Option<PathBuf>,
    pub hub: crate::workstation_panels::WorkstationHubState,
    pub open_menu: Option<WorkspaceMenu>,
    pub pro_vector_drawer_open: bool,
    pub help_modal_tab: Option<HelpAboutTab>,
    pub cursor_readout: Option<CursorMeasurementReadout>,
    pub saved_reconstruct_presets: Vec<String>,
    pub selected_reconstruct_preset_idx: usize,
    pub daw_target: EditorTarget,
    pub daw_bit_depth: ExportBitDepth,
    pub status_line: String,
    pub error_banner: Option<String>,
    pub last_dry_evidence_reused: Option<bool>,
    focus_handle: FocusHandle,
    last_canvas_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    drag_anchor_secs: Option<f64>,
    drag_anchor_hz: Option<f64>,
    is_dragging_selection: bool,
    pub active_slider_scrub: Option<&'static str>,
    dragging_bezier_knot: Option<(usize, usize)>,
    dragging_bezier_handle: Option<(usize, usize, bool)>,
    peaks_cache: Option<(u64, Arc<Peaks>)>,
    compare_peaks_cache: Option<(u64, Arc<Peaks>)>,
    preset_request_seq: u64,
    shutdown_sink: Option<Arc<Mutex<Vec<BridgeShutdownHandle>>>>,
}

impl Focusable for SpectraCraftGpuiApp {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl SpectraCraftGpuiApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        #[cfg(test)]
        {
            static TEST_SETTINGS_SEQ: std::sync::atomic::AtomicU64 =
                std::sync::atomic::AtomicU64::new(1);
            let seq = TEST_SETTINGS_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "spectracraft-gpui-settings-{}-{seq}",
                std::process::id()
            ));
            let _ = std::fs::create_dir_all(&dir);
            Self::new_with_settings_dir(Some(dir), cx)
        }
        #[cfg(not(test))]
        {
            Self::new_with_settings_dir(None, cx)
        }
    }

    pub fn new_with_settings_dir(settings_dir: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let settings_snap = settings_store::load_settings(settings_dir.as_deref());
        let saved_presets = settings_store::list_reconstruct_presets(settings_dir.as_deref());
        let default_seed = settings_snap.settings.reconstruct.default_seed.max(1);
        let mut session = AppSession::new(1);
        session.display.show_waveform = settings_snap.settings.workspace.show_waveform;
        session.display.show_spectrogram = settings_snap.settings.workspace.show_spectrogram;
        session.display.wave_spec_blend = settings_snap
            .settings
            .workspace
            .wave_spec_blend
            .clamp(0.0, 1.0);
        session.display.scale = match settings_snap
            .settings
            .workspace
            .frequency_scale
            .to_ascii_lowercase()
            .as_str()
        {
            "linear" => FrequencyScale::Linear,
            "mel" => FrequencyScale::Mel,
            _ => FrequencyScale::Log,
        };
        session.display.spectrum_floor_db = settings_snap
            .settings
            .workspace
            .spectrum_floor_db
            .clamp(-120.0, -40.0);
        session.display.display_max_hz = settings_snap
            .settings
            .workspace
            .display_max_hz
            .clamp(150.0, 48_000.0);
        session.display.color_map =
            SpectrogramColorMap::from_pref_str(&settings_snap.settings.workspace.color_map);
        session.display.spec_resolution = SpectrogramResolution::from_pref_str(
            &settings_snap.settings.workspace.spectrogram_resolution,
        );
        session.display.show_piano_roll_overlay =
            settings_snap.settings.workspace.show_piano_roll_overlay;
        session.voicing.pitch_placement_mode = if settings_snap
            .settings
            .reconstruct
            .default_pitch_placement_on
        {
            PitchPlacementMode::On
        } else {
            PitchPlacementMode::Off
        };
        session
            .voicing
            .pitch_interpretation
            .note_consistency_enabled = settings_snap.settings.reconstruct.default_note_consistency;
        session.voicing.render_seed_override = (default_seed != 1).then_some(default_seed);
        session.reconstruct_draft_voicing = session.voicing.clone();
        session.reconstruct_draft_seed = session.committed_seed();

        let bridge = GpuiJobBridge::new();
        let wakeup = bridge.wakeup();

        #[cfg(test)]
        cx.background_executor().allow_parking();

        cx.on_app_quit(|this, _cx| {
            let _ = this.transport.stop();
            this.bridge.shutdown();
            std::future::ready(())
        })
        .detach();

        // Spawn an event-driven async listener using a weak view handle so closing
        // the window cleanly exits the task and cancels worker jobs without blocking any thread.
        cx.spawn(async move |weak_view, cx| {
            let mut seq = 0_u64;
            while let Some(next_seq) = wakeup.wait_next_async(seq).await {
                seq = next_seq;
                let alive = weak_view.update(cx, |this, cx| {
                    this.poll_worker_outcomes(cx);
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();

        let hub = crate::workstation_panels::WorkstationHubState::new(&settings_snap.settings);
        #[cfg(not(test))]
        let check_updates_on_launch = settings_snap.settings.updates.check_on_launch;
        let app_instance = Self {
            session,
            bridge,
            transport: TransportController::default(),
            texture_cache: TileTextureCache::new(64),
            settings: settings_snap.settings,
            settings_dir,
            hub,
            open_menu: None,
            pro_vector_drawer_open: false,
            help_modal_tab: None,
            cursor_readout: None,
            saved_reconstruct_presets: saved_presets,
            selected_reconstruct_preset_idx: 0,
            daw_target: EditorTarget::GenericDaw,
            daw_bit_depth: ExportBitDepth::Float32,
            status_line:
                "Native GPUI Workstation Ready — Open a mono/stereo WAV (8–96 kHz) or click Demo Ref to begin."
                    .to_owned(),
            error_banner: None,
            last_dry_evidence_reused: None,
            focus_handle,
            last_canvas_bounds: Rc::new(RefCell::new(None)),
            drag_anchor_secs: None,
            drag_anchor_hz: None,
            is_dragging_selection: false,
            active_slider_scrub: None,
            dragging_bezier_knot: None,
            dragging_bezier_handle: None,
            peaks_cache: None,
            compare_peaks_cache: None,
            preset_request_seq: 0,
            shutdown_sink: None,
        };
        #[cfg(not(test))]
        let mut app_instance = app_instance;
        #[cfg(not(test))]
        if check_updates_on_launch {
            app_instance.trigger_update_check(false, cx);
        }
        app_instance
    }

    pub fn attach_shutdown_sink(&mut self, sink: Arc<Mutex<Vec<BridgeShutdownHandle>>>) {
        self.shutdown_sink = Some(sink);
    }

    /// Initiate non-blocking worker shutdown inside UI callbacks and transfer thread ownership
    /// to the outer process sink so workers are joined cleanly after the event loop exits (F10).
    pub fn schedule_shutdown(&mut self) {
        let _ = self.transport.stop();
        let handle = self.bridge.begin_shutdown();
        if let Some(sink) = &self.shutdown_sink
            && let Ok(mut guard) = sink.lock()
        {
            guard.push(handle);
        } else {
            // No outer process sink (e.g. headless test): drop joins cleanly.
            drop(handle);
        }
    }

    /// Apply a completed off-thread preset load only if both the session epoch and latest preset
    /// request sequence still match (F09). Returns `true` when applied, `false` when rejected/stale.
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

    /// Apply a completed off-thread full native project load only if both the session epoch and
    /// latest request sequence still match (`F09` stale-load protection).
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
                    self.transport.stop();
                    self.bridge.clear_visuals();
                    self.texture_cache.clear();
                    self.peaks_cache = None;
                    self.compare_peaks_cache = None;
                    self.cursor_readout = None;
                    self.last_dry_evidence_reused = None;
                    let max_hz = self.session.display.display_max_hz;
                    if let Some(active) = self.session.active_display_artifact() {
                        let _ = self.bridge.submit_overview_visual(active, max_hz);
                    }
                    self.request_vector_stems_prewarm();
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

    /// Spawn a lightweight playback-clock refresh loop strictly while audio is playing.
    /// Does NOT advance the playhead itself; reads authoritative `TransportController::position_secs`.
    fn start_playhead_observer(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |weak_view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;
                let keep_going = weak_view.update(cx, |this, cx| {
                    let dur = this
                        .session
                        .active_display_artifact()
                        .map(|a| a.duration_s())
                        .unwrap_or(0.0);
                    let _ = this.transport.position_secs(dur);
                    cx.notify();
                    this.transport.is_playing()
                });
                if !matches!(keep_going, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Drain completed background jobs and publish valid ones through `AppSession`.
    pub fn poll_worker_outcomes(&mut self, cx: &mut Context<Self>) {
        let outcomes = self.bridge.drain_outcomes();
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
                            self.transport.stop();
                            self.bridge.clear_visuals();
                            self.texture_cache.clear();
                            self.peaks_cache = None;
                            self.compare_peaks_cache = None;
                            self.cursor_readout = None;
                            self.last_dry_evidence_reused = None;
                            let max_hz = self.session.display.display_max_hz;
                            if let Some(src) = self.session.source.clone() {
                                let _ = self.bridge.submit_overview_visual(src, max_hz);
                            }
                            self.error_banner = None;
                            self.status_line =
                                format!("Loaded {name} (immutable original reference).");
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
                        let excerpt_note = if self.session.is_dry_excerpt_truncated() {
                            format!(
                                " [excerpt 0.0-{:.1}s of {:.1}s source]",
                                dry.duration_s(),
                                self.session
                                    .source
                                    .as_ref()
                                    .map_or_else(|| dry.duration_s(), |s| s.duration_s())
                            )
                        } else {
                            String::new()
                        };
                        self.status_line = format!(
                            "Stage 1 dry synthesized ({} frames, SHA {}){excerpt_note}.",
                            dry.frames,
                            &dry.sha256[..12.min(dry.sha256.len())]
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
                            "Uncommitted Candidate Preview ready ({} frames, SHA {} — click Apply to commit or Cancel to discard).",
                            preview_art.frames,
                            &preview_art.sha256[..12.min(preview_art.sha256.len())]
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
                                &dry.sha256[..12.min(dry.sha256.len())]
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
                                    &cap.sha256[..12.min(cap.sha256.len())]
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
        // Drain off-thread export/report/DAW/preset outcomes (Audit M05).
        for u_outcome in self.bridge.drain_utility_outcomes() {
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
                            &receipt.wav.sha256[..12.min(receipt.wav.sha256.len())]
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
                } => match result {
                    Ok(manifest_path) => {
                        if session_epoch == self.session.epoch() {
                            self.session.note_project_saved(&dir);
                            self.clear_workstation_dirty();
                        }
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
                },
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
            }
        }
        cx.notify();
    }

    // ---------- File & Workflow Commands ----------

    pub fn open_wav_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let guard = self.session.begin_load_wav_guard(&path);
        let id = self.session.allocate_artifact_id();
        self.error_banner = None;
        self.status_line = format!("Loading {}...", path.display());
        if let Err(err) = self.bridge.submit_load_wav(guard, path, id) {
            self.error_banner = Some(err.to_string());
        }
        cx.notify();
    }

    pub fn trigger_open_wav_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = platform::dialogs::pick_wav_file() {
            self.open_wav_path(path, cx);
        }
    }

    /// Load the deterministic built-in six-note 48 kHz mono reference for immediate auditioning
    /// across Windows, macOS, and Linux without needing an external file first.
    pub fn load_builtin_reference(&mut self, cx: &mut Context<Self>) {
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
                self.transport.stop();
                self.bridge.clear_visuals();
                self.texture_cache.clear();
                self.peaks_cache = None;
                self.compare_peaks_cache = None;
                self.cursor_readout = None;
                self.last_dry_evidence_reused = None;
                let max_hz = self.session.display.display_max_hz;
                let ref_path = platform::temp_dir().join("spectracraft-six-note-reference.wav");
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
                self.error_banner = None;
                self.status_line =
                    "Loaded built-in six-note reference (ready for Stage 1 Dry Regeneration)."
                        .to_owned();
            }
            Err(err) => {
                self.error_banner = Some(err);
            }
        }
        cx.notify();
    }

    pub fn trigger_dry_regeneration(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn trigger_dry_regeneration_force_reanalyze(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn trigger_region_edit(&mut self, cx: &mut Context<Self>) {
        // Audit H08: Stage 2 surgical edits operate strictly on the Dry revision timeline.
        if self.session.display.take != DisplayTake::Dry {
            self.error_banner = Some(
                "Switch to Take 2 (Dry) before applying Stage 2 surgical edits so the selection aligns with the dry revision."
                    .to_owned(),
            );
            cx.notify();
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
        cx.notify();
    }

    pub fn trigger_post_dry_render(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    /// Enqueue atomic WAV export strictly off the UI thread (Audit M05, H02).
    pub fn trigger_export_dialog(&mut self, target: ExportTarget, cx: &mut Context<Self>) {
        let default_name = match target {
            ExportTarget::Dry => "spectracraft_dry.wav",
            ExportTarget::CurrentCapture => "spectracraft_capture.wav",
        };
        if let Some(path) = platform::dialogs::save_wav_file(default_name) {
            if let Err(err) = self
                .session
                .preflight_export_paths(std::slice::from_ref(&path))
            {
                self.error_banner = Some(err);
                cx.notify();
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
                        cx.notify();
                        return;
                    }
                    self.session.capture.clone()
                }
            };
            let Some(art) = artifact else {
                self.error_banner = Some(format!("No {target:?} artifact available to export."));
                cx.notify();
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
                .map(|wav| spectracraft_mono::app_session::ExportReceiptInfo {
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
            cx.notify();
        }
    }

    /// Save settings preset off the UI thread (Audit M05, H02).
    pub fn trigger_save_preset_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = platform::dialogs::save_session_file("spectracraft_preset.json") {
            if let Err(err) = self
                .session
                .preflight_export_paths(std::slice::from_ref(&path))
            {
                self.error_banner = Some(err);
                cx.notify();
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
            cx.notify();
        }
    }

    /// Read & parse settings preset JSON off the UI thread, then validate & apply on completion (Audit M05, F09).
    pub fn trigger_load_preset_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = platform::dialogs::pick_session_file() {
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
            cx.notify();
        }
    }

    /// Close the active session cleanly, cancelling pending background jobs and stopping audio playback.
    pub fn close_current_session(&mut self, cx: &mut Context<Self>) {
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
        self.clear_workstation_dirty();
        self.hub.triangulation_summary = None;
        self.hub.last_bedroom_profile = None;
        self.hub.last_bedroom_note_count = None;
        self.hub.custom_markers.clear();
        self.hub.bypass.active = false;
        self.session.close_session();
        self.status_line =
            "Session closed — Open WAV, Open Project, or click Demo Ref to begin.".to_owned();
        cx.notify();
    }

    /// Save full native project bundle (`SaveKind::FullSession`) off-thread to a folder.
    pub fn save_project_to_dir(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        let spec = match self.session.build_project_save_spec(&dir) {
            Ok(s) => s,
            Err(err) => {
                self.error_banner = Some(err);
                cx.notify();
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
        cx.notify();
    }

    pub fn trigger_save_project_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = platform::dialogs::pick_export_folder() {
            self.save_project_to_dir(dir, cx);
        }
    }

    /// Reopen a full native project bundle (`SaveKind::FullSession`) off-thread from a folder.
    pub fn open_project_from_dir(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn trigger_open_project_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = platform::dialogs::pick_export_folder() {
            self.open_project_from_dir(dir, cx);
        }
    }

    /// Generate a strictly blind Before/After technical report and export it atomically to PDF or Markdown.
    #[cfg(test)]
    pub fn export_technical_report_to_path(
        &mut self,
        out_path: &std::path::Path,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = self
            .session
            .preflight_export_paths(&[out_path.to_path_buf()])
        {
            self.error_banner = Some(err);
            cx.notify();
            return;
        }
        let Some(source) = self.session.source.as_ref() else {
            self.error_banner = Some("Load a reference WAV before exporting a report.".to_owned());
            cx.notify();
            return;
        };
        let (after_art, stage_label) = match (&self.session.capture, self.session.capture_stale) {
            (Some(cap), false) => (cap.clone(), "Stages 1-5 Current Capture"),
            _ => match &self.session.dry {
                Some(dry) => (dry.clone(), "Stage 1/2 Dry Regeneration"),
                None => {
                    self.error_banner = Some(
                        "Run Stage 1 Dry Regeneration before exporting a blind Before/After report."
                            .to_owned(),
                    );
                    cx.notify();
                    return;
                }
            },
        };
        let input_title = self
            .session
            .source_name
            .as_deref()
            .unwrap_or("SpectraCraft Reference");
        match technical_report::build_technical_report(
            &source.samples,
            &after_art.samples,
            source.sample_rate,
            input_title,
            stage_label,
        ) {
            Ok(report) => {
                let fmt = match out_path.extension().and_then(|e| e.to_str()) {
                    Some(ext) if ext.eq_ignore_ascii_case("pdf") => "pdf",
                    Some(ext) if ext.eq_ignore_ascii_case("docx") => "docx",
                    _ => "markdown",
                };
                let res = report_export::export_report(&report, out_path, fmt);
                match res {
                    Ok(receipt) => {
                        self.error_banner = None;
                        self.status_line = format!(
                            "Exported blind {} report to {} ({}).",
                            receipt.actual_format.to_uppercase(),
                            out_path.display(),
                            receipt.engine
                        );
                    }
                    Err(err) => self.error_banner = Some(err.to_string()),
                }
            }
            Err(err) => self.error_banner = Some(err.to_string()),
        }
        cx.notify();
    }

    /// Generate blind Before/After technical report & PDF/Markdown off the UI thread (Audit M05, H02).
    pub fn trigger_export_report_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = platform::dialogs::save_report_file("spectracraft_report.pdf") {
            if let Err(err) = self
                .session
                .preflight_export_paths(std::slice::from_ref(&path))
            {
                self.error_banner = Some(err);
                cx.notify();
                return;
            }
            let Some(source) = self.session.source.clone() else {
                self.error_banner =
                    Some("Load a reference WAV before exporting a report.".to_owned());
                cx.notify();
                return;
            };
            let (after_art, stage_label) = match (&self.session.capture, self.session.capture_stale)
            {
                (Some(cap), false) => (cap.clone(), "Stages 1-5 Current Capture".to_owned()),
                _ => match &self.session.dry {
                    Some(dry) => (dry.clone(), "Stage 1/2 Dry Regeneration".to_owned()),
                    None => {
                        self.error_banner = Some(
                            "Run Stage 1 Dry Regeneration before exporting a blind Before/After report."
                                .to_owned(),
                        );
                        cx.notify();
                        return;
                    }
                },
            };
            let input_title = self
                .session
                .source_name
                .clone()
                .unwrap_or_else(|| "SpectraCraft Reference".to_owned());
            let path_for_job = path.clone();
            self.error_banner = None;
            self.status_line = format!(
                "Generating blind report off-thread to {}...",
                path.display()
            );
            if let Err(err) = self.bridge.submit_utility_job(move || {
                let res = technical_report::build_technical_report(
                    &source.samples,
                    &after_art.samples,
                    source.sample_rate,
                    &input_title,
                    &stage_label,
                )
                .map_err(|e| e.to_string())
                .and_then(|report| {
                    let fmt = match path_for_job.extension().and_then(|e| e.to_str()) {
                        Some(ext) if ext.eq_ignore_ascii_case("pdf") => "pdf",
                        Some(ext) if ext.eq_ignore_ascii_case("docx") => "docx",
                        _ => "markdown",
                    };
                    report_export::export_report(&report, &path_for_job, fmt)
                        .map_err(|e| e.to_string())
                });
                UtilityOutcome::ReportExported {
                    dir: path_for_job,
                    result: res,
                }
            }) {
                self.error_banner = Some(err);
            }
            cx.notify();
        }
    }

    /// Export verified generated stems (never opening original PCM) into a universal DAW interchange bundle.
    /// Uses producing metadata snapshot (Audit H04) and protected staged export (Audit H02).
    #[cfg(test)]
    pub fn export_daw_bundle_to_dir(&mut self, out_dir: &std::path::Path, cx: &mut Context<Self>) {
        let Some(dry) = self.session.dry.as_ref() else {
            self.error_banner =
                Some("Run Stage 1 Dry Regeneration before exporting a DAW bundle.".to_owned());
            cx.notify();
            return;
        };
        let include_capture = self.session.capture.is_some() && !self.session.capture_stale;
        let stem_slugs: Vec<&str> = if include_capture {
            vec!["dry", "capture"]
        } else {
            vec!["dry"]
        };
        let mut stem_slugs = stem_slugs;
        let cached_stems_opt = self.session.active_cached_hdr_stems_for_daw_export();
        let include_removed_air = self.session.daw_export_include_removed_air();
        if cached_stems_opt.is_some() {
            stem_slugs.extend_from_slice(&daw_bridge::VECTOR_STEM_SLUGS);
            if include_removed_air {
                stem_slugs.push(daw_bridge::VECTOR_REMOVED_AIR_SLUG);
            }
        }
        if let Err(err) =
            self.session
                .preflight_daw_bundle_export(out_dir, self.daw_target, &stem_slugs)
        {
            self.error_banner = Some(err);
            cx.notify();
            return;
        }
        let engine_snap = match self.session.exported_engine_state_snapshot(include_capture) {
            Ok(snap) => snap,
            Err(err) => {
                self.error_banner = Some(err);
                cx.notify();
                return;
            }
        };
        let mut stems = vec![StemTrack {
            name: "Stage 1-2 Dry Regeneration",
            slug: "dry",
            samples: &dry.samples,
        }];
        if let (Some(cap), false) = (&self.session.capture, self.session.capture_stale) {
            stems.push(StemTrack {
                name: "Stages 3-5 Capture",
                slug: "capture",
                samples: &cap.samples,
            });
        }
        if let Some(cached_stems) = cached_stems_opt.as_deref() {
            stems.extend(daw_bridge::vector_stem_tracks_from_cached(
                cached_stems,
                include_removed_air,
            ));
        }
        let mut markers = daw_bridge::markers_from_performance_and_pins(
            self.session.performance.as_deref(),
            self.session.vector_region_pins(),
        );
        markers.extend(self.hub.custom_markers.iter().cloned());
        let title = self
            .session
            .source_name
            .clone()
            .unwrap_or_else(|| "SpectraCraft Session".to_owned());
        let producing_source_id = self
            .session
            .dry_producing_config
            .as_ref()
            .map(|c| c.source_id.as_str())
            .unwrap_or_else(|| self.session.current_source_entry().id.as_str());
        let sig_note = format!(
            "source_id={} dry_sha256={} capture_included={}",
            producing_source_id, dry.sha256, include_capture
        );
        let req = InterchangeExportRequest {
            session_title: &title,
            sample_rate: dry.sample_rate,
            bit_depth: self.daw_bit_depth,
            target: self.daw_target,
            stems: &stems,
            markers: &markers,
            engine_state: Some(&engine_snap),
            source_signature_note: Some(&sig_note),
        };
        let protected_src = self
            .session
            .original_source_path
            .as_deref()
            .or(self.session.source_path.as_deref());
        match daw_bridge::export_for_editor_protected(out_dir, &req, protected_src) {
            Ok(receipt) => {
                self.error_banner = None;
                self.status_line = format!(
                    "Exported {} DAW bundle ({} stems, {} markers) to {}.",
                    receipt.target_name,
                    receipt.stem_count,
                    receipt.marker_count,
                    out_dir.display()
                );
            }
            Err(err) => self.error_banner = Some(err.to_string()),
        }
        cx.notify();
    }

    /// Export verified DAW interchange bundle off the UI thread (Audit M05, H02, H04).
    pub fn trigger_export_daw_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = platform::dialogs::pick_export_folder() {
            let Some(dry) = self.session.dry.clone() else {
                self.error_banner =
                    Some("Run Stage 1 Dry Regeneration before exporting a DAW bundle.".to_owned());
                cx.notify();
                return;
            };
            let cap_opt = if !self.session.capture_stale {
                self.session.capture.clone()
            } else {
                None
            };
            let include_capture = cap_opt.is_some();
            let mut stem_slugs: Vec<&str> = if include_capture {
                vec!["dry", "capture"]
            } else {
                vec!["dry"]
            };
            let cached_stems_opt = self.session.active_cached_hdr_stems_for_daw_export();
            let include_removed_air = self.session.daw_export_include_removed_air();
            if cached_stems_opt.is_some() {
                stem_slugs.extend_from_slice(&daw_bridge::VECTOR_STEM_SLUGS);
                if include_removed_air {
                    stem_slugs.push(daw_bridge::VECTOR_REMOVED_AIR_SLUG);
                }
            }
            if let Err(err) =
                self.session
                    .preflight_daw_bundle_export(&dir, self.daw_target, &stem_slugs)
            {
                self.error_banner = Some(err);
                cx.notify();
                return;
            }
            let engine_snap = match self.session.exported_engine_state_snapshot(include_capture) {
                Ok(snap) => snap,
                Err(err) => {
                    self.error_banner = Some(err);
                    cx.notify();
                    return;
                }
            };
            let perf = self.session.performance.clone();
            let vector_pins = self.session.vector_region_pins().to_vec();
            let custom_markers = self.hub.custom_markers.clone();
            let title = self
                .session
                .source_name
                .clone()
                .unwrap_or_else(|| "SpectraCraft Session".to_owned());
            let producing_source_id = self
                .session
                .dry_producing_config
                .as_ref()
                .map(|c| c.source_id.as_str())
                .unwrap_or_else(|| self.session.current_source_entry().id.as_str());
            let sig_note = format!(
                "source_id={} dry_sha256={} capture_included={}",
                producing_source_id, dry.sha256, include_capture
            );
            let target = self.daw_target;
            let bit_depth = self.daw_bit_depth;
            let protected_src = self
                .session
                .original_source_path
                .clone()
                .or_else(|| self.session.source_path.clone());
            let target_name = target.display_name().to_owned();
            let dir_for_job = dir.clone();
            self.error_banner = None;
            self.status_line = format!(
                "Exporting {target_name} DAW bundle off-thread to {}...",
                dir.display()
            );
            if let Err(err) = self.bridge.submit_utility_job(move || {
                let mut stems = vec![StemTrack {
                    name: "Stage 1-2 Dry Regeneration",
                    slug: "dry",
                    samples: &dry.samples,
                }];
                if let Some(cap) = &cap_opt {
                    stems.push(StemTrack {
                        name: "Stages 3-5 Capture",
                        slug: "capture",
                        samples: &cap.samples,
                    });
                }
                if let Some(cached_stems) = cached_stems_opt.as_deref() {
                    stems.extend(daw_bridge::vector_stem_tracks_from_cached(
                        cached_stems,
                        include_removed_air,
                    ));
                }
                let mut markers =
                    daw_bridge::markers_from_performance_and_pins(perf.as_deref(), &vector_pins);
                markers.extend(custom_markers);
                let req = InterchangeExportRequest {
                    session_title: &title,
                    sample_rate: dry.sample_rate,
                    bit_depth,
                    target,
                    stems: &stems,
                    markers: &markers,
                    engine_state: Some(&engine_snap),
                    source_signature_note: Some(&sig_note),
                };
                let res = daw_bridge::export_for_editor_protected(
                    &dir_for_job,
                    &req,
                    protected_src.as_deref(),
                )
                .map_err(|e| e.to_string());
                UtilityOutcome::DawBundleExported {
                    dir: dir_for_job,
                    target_name,
                    result: res,
                }
            }) {
                self.error_banner = Some(err);
            }
            cx.notify();
        }
    }

    // ---------- Inspector Mutators ----------

    pub fn step_source_index(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self.session.sources.len().max(1);
        let next =
            (self.session.selected_source_idx as isize + delta).rem_euclid(len as isize) as usize;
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
        voicing.profile_guidance_strength =
            (voicing.profile_guidance_strength + delta).clamp(0.0, 1.0);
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

    fn current_selected_note_patch_base(&self) -> Option<(NoteSummaryReport, NoteEditPatch)> {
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

    fn submit_note_patch(&mut self, patch: NoteEditPatch, desc: &str, cx: &mut Context<Self>) {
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
        patch.level_scale = Some((note.level_scale * scale).clamp(0.0, 2.0));
        self.submit_note_patch(patch, "level refinement", cx);
    }

    pub fn adjust_selected_note_pitch_cents(&mut self, delta_cents: f64, cx: &mut Context<Self>) {
        if !delta_cents.is_finite() {
            return;
        }
        let Some((note, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        patch.pitch_offset_cents =
            Some((note.pitch_offset_cents + delta_cents).clamp(-2400.0, 2400.0));
        self.submit_note_patch(patch, "pitch offset refinement", cx);
    }

    pub fn step_selected_note_center_blend(&mut self, delta: f64, cx: &mut Context<Self>) {
        if !delta.is_finite() {
            return;
        }
        let Some((note, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        patch.pitch_center_blend = Some((note.pitch_center_blend + delta).clamp(0.0, 1.0));
        self.submit_note_patch(patch, "pitch-center pull refinement", cx);
    }

    pub fn scale_selected_note_damping(&mut self, factor: f64, cx: &mut Context<Self>) {
        if !factor.is_finite() {
            return;
        }
        let Some((note, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        patch.damping_scale = Some((note.damping_scale * factor).clamp(0.25, 4.0));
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
        let next_repicks = if note.re_picks.is_empty() && note.duration_s > 0.04 {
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
        let next = (cur as isize + delta).rem_euclid(len as isize) as usize;
        self.session.set_mic_catalog_index(next);
        cx.notify();
    }

    pub fn step_preamp_drive(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.session
            .set_preamp_drive(self.session.preamp_drive + delta);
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
        let len = rig.mics.len() as isize;
        rig.selected_mic = (rig.selected_mic as isize + delta).rem_euclid(len) as usize;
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
        let mut slot = self.session.plugin_slot.clone();
        slot.eq_low_db = (slot.eq_low_db + delta_db).clamp(-4.0, 4.0);
        self.session.set_plugin_slot(slot);
        cx.notify();
    }

    pub fn step_plugin_eq_high(&mut self, delta_db: f64, cx: &mut Context<Self>) {
        let mut slot = self.session.plugin_slot.clone();
        slot.eq_high_db = (slot.eq_high_db + delta_db).clamp(-4.0, 4.0);
        self.session.set_plugin_slot(slot);
        cx.notify();
    }

    pub fn step_plugin_amount(&mut self, delta: f64, cx: &mut Context<Self>) {
        let mut slot = self.session.plugin_slot.clone();
        slot.amount = (slot.amount + delta).clamp(0.0, 1.0);
        self.session.set_plugin_slot(slot);
        cx.notify();
    }

    pub fn step_plugin_ceiling_dbfs(&mut self, delta_db: f64, cx: &mut Context<Self>) {
        let mut slot = self.session.plugin_slot.clone();
        slot.ceiling_dbfs = (slot.ceiling_dbfs + delta_db).clamp(-6.0, -0.1);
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
            let controls = spectracraft_mono::book_priors::HdrSolidGradingControls {
                max_waves_per_slice: 16,
                ..controls
            };
            let _ = self
                .bridge
                .submit_prewarm_vector_stems(basis, prior_id, controls);
        }
    }

    fn live_stem_basis_for_active_take(
        &self,
    ) -> Option<spectracraft_mono::app_session::ArtifactId> {
        if self.session.display.take == DisplayTake::Dry {
            self.session.cached_hdr_stems_with_basis().map(|(id, _)| id)
        } else {
            None
        }
    }

    fn live_stems_for_active_take(&self) -> Option<crate::transport::LiveStemStreamBundle> {
        if self.session.display.take != DisplayTake::Dry {
            return None;
        }
        let (basis_id, stems) = self.session.cached_hdr_stems_with_basis()?;
        Some((basis_id, stems, self.session.realtime_slider_bus()))
    }

    fn reconcile_transport_for_active_take(&mut self) {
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
        let dur = self
            .session
            .active_display_artifact()
            .map(|a| a.duration_s())
            .unwrap_or(1.0)
            .max(0.05);
        let [v0, v1] = self.session.display.view_range;
        let center = 0.5 * (v0 + v1);
        let next_span = ((v1 - v0) * factor).clamp(0.02_f64.min(dur), dur);
        let lo = (center - next_span * 0.5).clamp(0.0, (dur - next_span).max(0.0));
        self.session.display.view_range = [lo, (lo + next_span).min(dur)];
        cx.notify();
    }

    pub fn fit_timeline(&mut self, cx: &mut Context<Self>) {
        let dur = self
            .session
            .active_display_artifact()
            .map(|a| a.duration_s())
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
        let next = (self.session.display.wave_spec_blend + delta).clamp(0.0, 1.0);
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
        self.session.display.spectrum_floor_db =
            (self.session.display.spectrum_floor_db + delta_db).clamp(-120.0, -40.0);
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

    fn upgrade_or_keep_live_playback_after_slider_change(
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

    fn apply_realtime_slider_update(&mut self, next: RealtimeSliderParams, cx: &mut Context<Self>) {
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

    fn apply_realtime_slider_scrub(&mut self, next: RealtimeSliderParams, cx: &mut Context<Self>) {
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
        let mut next = self.session.realtime_sliders();
        next.fullness_and_depth_0_to_1 = v.clamp(0.0, 1.0);
        self.apply_realtime_slider_scrub(next, cx);
    }

    pub fn scrub_realtime_pluck_clarity(&mut self, v: f64, cx: &mut Context<Self>) {
        let mut next = self.session.realtime_sliders();
        next.pluck_clarity_0_to_1 = v.clamp(0.0, 1.0);
        self.apply_realtime_slider_scrub(next, cx);
    }

    pub fn scrub_realtime_floor_cleanliness(&mut self, v: f64, cx: &mut Context<Self>) {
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
                    &restored_dry.sha256[..12.min(restored_dry.sha256.len())]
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

    // ---------- Render / Reconstruct Draft, Transactional Preview & PresetFolder ----------

    pub fn set_draft_pitch_placement(&mut self, mode: PitchPlacementMode, cx: &mut Context<Self>) {
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        draft.pitch_placement_mode = mode;
        self.session.set_reconstruct_draft_voicing(draft);
        cx.notify();
    }

    pub fn toggle_draft_pitch_placement(&mut self, cx: &mut Context<Self>) {
        let next = match self.session.reconstruct_draft_voicing.pitch_placement_mode {
            PitchPlacementMode::Off => PitchPlacementMode::On,
            PitchPlacementMode::On => PitchPlacementMode::Off,
        };
        self.set_draft_pitch_placement(next, cx);
    }

    pub fn step_draft_placement_confidence(&mut self, delta: f64, cx: &mut Context<Self>) {
        if !delta.is_finite() {
            return;
        }
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        draft.pitch_interpretation.min_placement_confidence += delta;
        self.session.set_reconstruct_draft_voicing(draft);
        cx.notify();
    }

    pub fn step_draft_placement_max_cents(&mut self, delta: f64, cx: &mut Context<Self>) {
        if !delta.is_finite() {
            return;
        }
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        draft.pitch_interpretation.max_placement_pull_cents += delta;
        self.session.set_reconstruct_draft_voicing(draft);
        cx.notify();
    }

    pub fn step_draft_placement_preserve_bend_cents(&mut self, delta: f64, cx: &mut Context<Self>) {
        if !delta.is_finite() {
            return;
        }
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        draft
            .pitch_interpretation
            .preserve_bend_slide_threshold_cents += delta;
        self.session.set_reconstruct_draft_voicing(draft);
        cx.notify();
    }

    pub fn set_draft_note_consistency(&mut self, enabled: bool, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn toggle_draft_note_consistency(&mut self, cx: &mut Context<Self>) {
        let next = !self
            .session
            .reconstruct_draft_voicing
            .pitch_interpretation
            .note_consistency_enabled;
        self.set_draft_note_consistency(next, cx);
    }

    pub fn set_draft_consistency_mode(
        &mut self,
        mode: NoteConsistencyTargetMode,
        cx: &mut Context<Self>,
    ) {
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        draft.pitch_interpretation.note_consistency_mode = mode;
        self.session.set_reconstruct_draft_voicing(draft);
        cx.notify();
    }

    pub fn cycle_draft_consistency_mode(&mut self, cx: &mut Context<Self>) {
        let next = self
            .session
            .reconstruct_draft_voicing
            .pitch_interpretation
            .note_consistency_mode
            .next();
        self.set_draft_consistency_mode(next, cx);
    }

    pub fn step_draft_consistency_strength(&mut self, delta: f64, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn step_draft_reference_a4_hz(&mut self, delta_hz: f64, cx: &mut Context<Self>) {
        if !delta_hz.is_finite() {
            return;
        }
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        draft.pitch_interpretation.reference_a4_hz += delta_hz;
        self.session.set_reconstruct_draft_voicing(draft);
        cx.notify();
    }

    pub fn step_draft_manual_scale_root(&mut self, delta_semi: i8, cx: &mut Context<Self>) {
        let mut draft = self.session.reconstruct_draft_voicing.clone();
        let cur = i16::from(draft.pitch_interpretation.manual_scale_root_pc);
        draft.pitch_interpretation.manual_scale_root_pc =
            (cur + i16::from(delta_semi)).rem_euclid(12) as u8;
        self.session.set_reconstruct_draft_voicing(draft);
        cx.notify();
    }

    pub fn step_reconstruct_seed(&mut self, delta: i64, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn current_reconstruct_preset_name(&self) -> Option<&str> {
        self.saved_reconstruct_presets
            .get(self.selected_reconstruct_preset_idx)
            .map(String::as_str)
    }

    pub fn save_named_reconstruct_preset(&mut self, name: &str, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn save_current_reconstruct_preset(&mut self, cx: &mut Context<Self>) {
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
        self.save_named_reconstruct_preset(&name, cx);
    }

    pub fn cycle_reconstruct_preset(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.saved_reconstruct_presets.is_empty() {
            return;
        }
        let len = self.saved_reconstruct_presets.len() as isize;
        self.selected_reconstruct_preset_idx =
            (self.selected_reconstruct_preset_idx as isize + delta).rem_euclid(len) as usize;
        cx.notify();
    }

    pub fn load_selected_reconstruct_preset(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn delete_selected_reconstruct_preset(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn trigger_candidate_preview(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn apply_candidate_preview_action(&mut self, cx: &mut Context<Self>) {
        if self.session.candidate_preview.is_some() {
            match self.session.apply_candidate_preview() {
                Ok(dry) => {
                    self.reconcile_transport_for_active_take();
                    let max_hz = self.session.display.display_max_hz;
                    let _ = self.bridge.submit_overview_visual(dry.clone(), max_hz);
                    self.request_vector_stems_prewarm();
                    self.error_banner = None;
                    self.status_line = format!(
                        "Committed Candidate Preview to Stage 1 Dry (SHA {}, Undo recorded).",
                        &dry.sha256[..12.min(dry.sha256.len())]
                    );
                }
                Err(err) => self.error_banner = Some(err),
            }
            cx.notify();
            return;
        }
        if self.session.has_pending_reconstruct_changes() || self.session.dry.is_none() {
            let mut draft_voicing = self.session.reconstruct_draft_voicing.clone();
            let seed = self.session.reconstruct_draft_seed.max(1);
            draft_voicing.render_seed_override = (seed != 1).then_some(seed);
            self.session.set_voicing(draft_voicing);
            self.trigger_dry_regeneration(cx);
        }
    }

    pub fn cancel_candidate_preview_action(&mut self, cx: &mut Context<Self>) {
        self.session.cancel_candidate_preview();
        self.reconcile_transport_for_active_take();
        self.error_banner = None;
        self.status_line =
            "Cancelled uncommitted Reconstruct draft & preview; restored committed Stage 1 settings."
                .to_owned();
        cx.notify();
    }

    // ---------- Explicit Pitch Targets, Simultaneous Chord Editing & Span Audition ----------

    pub fn snap_selected_note_to_nearest_midi(&mut self, cx: &mut Context<Self>) {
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
        self.submit_note_patch(patch, &format!("snap to MIDI {nearest}"), cx);
    }

    pub fn step_selected_note_target_midi(&mut self, delta_semi: i16, cx: &mut Context<Self>) {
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
        let next = (i16::from(base_midi) + delta_semi).clamp(12, 115) as u8;
        patch.target_midi = Some(next);
        patch.target_hz = None;
        self.submit_note_patch(patch, &format!("explicit target MIDI {next}"), cx);
    }

    pub fn step_selected_note_target_hz(&mut self, delta_hz: f64, cx: &mut Context<Self>) {
        if !delta_hz.is_finite() {
            return;
        }
        let Some((note, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        let base_hz = note
            .target_hz
            .or_else(|| {
                note.target_midi
                    .map(|m| 440.0 * 2.0_f64.powf((f64::from(m) - 69.0) / 12.0))
            })
            .unwrap_or(note.median_hz.max(20.0));
        let next_hz = (base_hz + delta_hz).clamp(20.0, 16_000.0);
        patch.target_hz = Some(next_hz);
        patch.target_midi = None;
        self.submit_note_patch(patch, &format!("explicit target {next_hz:.1} Hz"), cx);
    }

    pub fn clear_selected_note_pitch_target(&mut self, cx: &mut Context<Self>) {
        let Some((_, mut patch)) = self.current_selected_note_patch_base() else {
            return;
        };
        patch.target_midi = None;
        patch.target_hz = None;
        self.submit_note_patch(patch, "clear explicit pitch target", cx);
    }

    fn build_selected_chord_patches(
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

    fn submit_chord_patches(
        &mut self,
        patches: Vec<NoteEditPatch>,
        desc: &str,
        cx: &mut Context<Self>,
    ) {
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
        cx.notify();
    }

    pub fn adjust_selected_chord_cents(&mut self, delta_cents: f64, cx: &mut Context<Self>) {
        if !delta_cents.is_finite() {
            return;
        }
        let Some(patches) = self.build_selected_chord_patches(|note, patch| {
            patch.pitch_offset_cents =
                Some((note.pitch_offset_cents + delta_cents).clamp(-2400.0, 2400.0));
        }) else {
            return;
        };
        self.submit_chord_patches(patches, "simultaneous pitch offset", cx);
    }

    pub fn snap_selected_chord_midi(&mut self, cx: &mut Context<Self>) {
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
        self.submit_chord_patches(patches, "simultaneous MIDI snap", cx);
    }

    pub fn scale_selected_chord_level(&mut self, scale: f64, cx: &mut Context<Self>) {
        if !scale.is_finite() {
            return;
        }
        let Some(patches) = self.build_selected_chord_patches(|note, patch| {
            patch.level_scale = Some((note.level_scale * scale).clamp(0.0, 2.0));
        }) else {
            return;
        };
        self.submit_chord_patches(patches, "simultaneous level balance", cx);
    }

    pub fn audition_selected_note_on(&mut self, take: DisplayTake, cx: &mut Context<Self>) {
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
                self.start_playhead_observer(cx);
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
        cx.notify();
    }

    pub fn audition_selected_region(&mut self, cx: &mut Context<Self>) {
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
                self.start_playhead_observer(cx);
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
        cx.notify();
    }

    // ---------- Cascading Menu & Live Cursor Helpers ----------

    pub fn toggle_menu(&mut self, menu: WorkspaceMenu, cx: &mut Context<Self>) {
        self.open_menu = if self.open_menu == Some(menu) {
            None
        } else {
            Some(menu)
        };
        cx.notify();
    }

    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.open_menu.is_some() {
            self.open_menu = None;
            cx.notify();
        }
    }

    /// Deterministically compute live cursor measurements at `time_s` and optional spectrogram `y_frac` (`0.0` = top / `max_hz`, `1.0` = bottom / DC).
    pub fn inspect_cursor_at_time_and_y_frac(&mut self, time_s: f64, spec_y_frac: Option<f32>) {
        let Some(art) = self.session.active_display_artifact() else {
            self.cursor_readout = None;
            return;
        };
        let hover_freq_hz = spec_y_frac.map(|top_frac| {
            let frac_from_bottom = (1.0 - top_frac.clamp(0.0, 1.0)).clamp(0.0, 1.0);
            y_frac_to_freq_hz(
                frac_from_bottom,
                self.session.display.display_max_hz,
                self.session.display.scale,
            )
        });
        self.cursor_readout =
            measure_cursor_at(&art.samples, art.sample_rate, time_s, hover_freq_hz);
    }

    fn update_cursor_readout_at_point(&mut self, px_x: f32, px_y: f32) -> bool {
        let Some(bounds) = *self.last_canvas_bounds.borrow() else {
            return false;
        };
        let split_active = self.session.display.compare_original_and_dry
            && self.session.source.is_some()
            && self.session.dry.is_some();
        let (time_s, spec_y_frac, in_compare_lane) = canvas_point_to_time_and_spec_y(
            bounds,
            px_x,
            px_y,
            self.session.display.view_range,
            self.session.display.show_overview_bar,
            split_active,
            self.session.display.show_waveform,
            self.session.display.show_spectrogram,
            self.session.display.wave_spec_blend,
        );
        if !in_compare_lane {
            self.inspect_cursor_at_time_and_y_frac(time_s, spec_y_frac);
            return self.cursor_readout.is_some();
        }
        let Some(art) = self.session.source.clone() else {
            return false;
        };
        let hover_freq_hz = spec_y_frac.map(|top_frac| {
            let frac_from_bottom = (1.0 - top_frac.clamp(0.0, 1.0)).clamp(0.0, 1.0);
            y_frac_to_freq_hz(
                frac_from_bottom,
                self.session.display.display_max_hz,
                self.session.display.scale,
            )
        });
        self.cursor_readout =
            measure_cursor_at(&art.samples, art.sample_rate, time_s, hover_freq_hz);
        true
    }

    // ---------- Pointer Helpers ----------

    fn pointer_y_to_main_lane_thread_hz(&self, bounds: Bounds<Pixels>, px_y: f32) -> f64 {
        let inner_y = f32::from(bounds.origin.y) + 6.0;
        let inner_h = (f32::from(bounds.size.height) - 12.0).max(1.0);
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

    fn handle_canvas_mouse_down(&mut self, ev: &MouseDownEvent, cx: &mut Context<Self>) {
        self.open_menu = None;
        let Some(bounds) = *self.last_canvas_bounds.borrow() else {
            return;
        };
        let dur = self
            .session
            .active_display_artifact()
            .map(|a| a.duration_s())
            .unwrap_or(0.0);
        if dur <= 0.0 {
            return;
        }
        let _ =
            self.update_cursor_readout_at_point(f32::from(ev.position.x), f32::from(ev.position.y));
        let inner_x = f32::from(bounds.origin.x) + 6.0;
        let inner_y = f32::from(bounds.origin.y) + 6.0;
        let inner_w = (f32::from(bounds.size.width) - 12.0).max(1.0);
        let inner_h = (f32::from(bounds.size.height) - 12.0).max(1.0);
        let split_active = self.session.display.compare_original_and_dry
            && self.session.source.is_some()
            && self.session.dry.is_some();
        let layout = compute_canvas_lane_rects(
            inner_y,
            inner_h,
            self.session.display.show_overview_bar,
            split_active,
        );
        let click_y = f32::from(ev.position.y);
        if let Some((ov_y, ov_h)) = layout.overview_rect
            && (ov_y..=ov_y + ov_h).contains(&click_y)
        {
            let full_dur = self
                .session
                .source
                .as_ref()
                .map(|s| s.duration_s())
                .unwrap_or(dur)
                .max(dur);
            let target_s =
                x_to_time_secs(f32::from(ev.position.x), inner_x, inner_w, [0.0, full_dur]);
            let span = (self.session.display.view_range[1] - self.session.display.view_range[0])
                .clamp(0.02_f64.min(full_dur), full_dur);
            let lo = (target_s - span * 0.5).clamp(0.0, (full_dur - span).max(0.0));
            self.session.display.view_range = [lo, (lo + span).min(full_dur)];
            self.transport.seek(target_s.min(dur), dur);
            cx.notify();
            return;
        }
        let px_x = f32::from(ev.position.x);
        let can_edit_dry_overlays = self.session.display.take == DisplayTake::Dry || split_active;
        if !ev.modifiers.shift
            && can_edit_dry_overlays
            && !self.session.vector_region_pins().is_empty()
            && let Some(pin_id) = hit_test_vector_pin_badge(
                f32::from(bounds.origin.x),
                f32::from(bounds.origin.y),
                f32::from(bounds.size.width),
                f32::from(bounds.size.height),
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
            cx.notify();
            return;
        }
        if !ev.modifiers.shift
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
                f32::from(bounds.origin.x),
                f32::from(bounds.origin.y),
                f32::from(bounds.size.width),
                f32::from(bounds.size.height),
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
                cx.notify();
                return;
            }
            let knots = self
                .session
                .bezier_pitch_editable_knots(self.session.display.view_range);
            if let Some((note_idx, knot_idx)) = hit_test_bezier_pitch_knot(
                f32::from(bounds.origin.x),
                f32::from(bounds.origin.y),
                f32::from(bounds.size.width),
                f32::from(bounds.size.height),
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
                cx.notify();
                return;
            }
        }
        let secs = x_to_time_secs(px_x, inner_x, inner_w, self.session.display.view_range);
        self.drag_anchor_secs = Some(secs);
        if ev.modifiers.shift {
            let hz = self.pointer_y_to_main_lane_thread_hz(bounds, click_y);
            self.drag_anchor_hz = Some(hz);
        } else {
            self.drag_anchor_hz = None;
            self.session.set_marquee_hz(None);
        }
        self.is_dragging_selection = true;
        self.transport.seek(secs, dur);
        cx.notify();
    }

    fn handle_canvas_mouse_move(&mut self, ev: &MouseMoveEvent, cx: &mut Context<Self>) {
        let cursor_updated =
            self.update_cursor_readout_at_point(f32::from(ev.position.x), f32::from(ev.position.y));
        if let Some((note_idx, knot_idx, is_out)) = self.dragging_bezier_handle {
            let Some(bounds) = *self.last_canvas_bounds.borrow() else {
                return;
            };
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
                    f32::from(bounds.origin.x),
                    f32::from(bounds.size.width),
                    self.session.display.view_range,
                    f32::from(ev.position.x),
                ),
                pointer_y_to_spectrogram_hz(
                    f32::from(bounds.origin.y),
                    f32::from(bounds.size.height),
                    self.session.display.show_overview_bar,
                    split_active,
                    self.session.display.show_waveform,
                    self.session.display.show_spectrogram,
                    self.session.display.wave_spec_blend,
                    self.session.display.display_max_hz,
                    nyquist_hz,
                    self.session.display.scale,
                    f32::from(ev.position.y),
                ),
            ) {
                let snap_semi = ev.modifiers.control || ev.modifiers.platform;
                let (target_hz, snap_tag) = if snap_semi {
                    let (snapped, midi) = snap_hz_to_nearest_equal_temperament(raw_hz);
                    (snapped, format!(" [12-TET {}]", midi_note_label(midi)))
                } else {
                    (raw_hz, String::new())
                };
                let symmetric_smooth = !ev.modifiers.alt;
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
                    cx.notify();
                }
            }
            return;
        }
        if let Some((note_idx, knot_idx)) = self.dragging_bezier_knot {
            let Some(bounds) = *self.last_canvas_bounds.borrow() else {
                return;
            };
            let split_active = self.session.display.compare_original_and_dry
                && self.session.source.is_some()
                && self.session.dry.is_some();
            let nyquist_hz = self
                .session
                .active_display_artifact()
                .map(|a| a.sample_rate as f32 * 0.5)
                .unwrap_or(24_000.0);
            if let Some(raw_hz) = pointer_y_to_spectrogram_hz(
                f32::from(bounds.origin.y),
                f32::from(bounds.size.height),
                self.session.display.show_overview_bar,
                split_active,
                self.session.display.show_waveform,
                self.session.display.show_spectrogram,
                self.session.display.wave_spec_blend,
                self.session.display.display_max_hz,
                nyquist_hz,
                self.session.display.scale,
                f32::from(ev.position.y),
            ) {
                let snap_semi = ev.modifiers.control || ev.modifiers.platform;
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
                    cx.notify();
                }
            }
            return;
        }
        if !self.is_dragging_selection {
            if cursor_updated {
                cx.notify();
            }
            return;
        }
        let Some(anchor) = self.drag_anchor_secs else {
            return;
        };
        let Some(bounds) = *self.last_canvas_bounds.borrow() else {
            return;
        };
        let secs = x_to_time_secs(
            f32::from(ev.position.x),
            f32::from(bounds.origin.x) + 6.0,
            (f32::from(bounds.size.width) - 12.0).max(1.0),
            self.session.display.view_range,
        );
        if ev.modifiers.shift {
            let cur_hz = self.pointer_y_to_main_lane_thread_hz(bounds, f32::from(ev.position.y));
            let anchor_hz = *self.drag_anchor_hz.get_or_insert(cur_hz);
            let lo_hz = anchor_hz.min(cur_hz).clamp(40.0, 16_000.0);
            let hi_hz = anchor_hz
                .max(cur_hz)
                .clamp((lo_hz + 15.0).min(16_000.0), 16_000.0);
            self.session.set_marquee_hz(Some([lo_hz, hi_hz]));
        } else {
            self.drag_anchor_hz = None;
            self.session.set_marquee_hz(None);
        }
        if (secs - anchor).abs() > 0.01 {
            self.session.set_selection(Some([anchor, secs]));
            cx.notify();
        } else if ev.modifiers.shift || cursor_updated {
            cx.notify();
        }
    }

    pub fn finish_active_pointer_gestures(&mut self, cx: &mut Context<Self>) {
        if self.active_slider_scrub.is_some() {
            self.commit_realtime_slider_scrub(cx);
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
            cx.notify();
        }
        if let Some((note_idx, knot_idx)) = self.dragging_bezier_knot.take() {
            if self.session.commit_bezier_knot_gesture() {
                self.status_line = format!(
                    "Committed Note {} Bezier knot #{} edit (Undo recorded; click Regenerate Updated Dry to render).",
                    note_idx + 1,
                    knot_idx + 1
                );
            }
            cx.notify();
        }
    }

    fn handle_canvas_mouse_up(&mut self, _ev: &MouseUpEvent, cx: &mut Context<Self>) {
        self.is_dragging_selection = false;
        self.drag_anchor_secs = None;
        self.drag_anchor_hz = None;
        self.finish_active_pointer_gestures(cx);
        cx.notify();
    }

    fn header_btn(
        id: &'static str,
        label: impl Into<SharedString>,
        active: bool,
        disabled: bool,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        let mut el = div()
            .id(id)
            .px(px(9.0))
            .py(px(4.0))
            .rounded(px(theme::RADIUS_PX))
            .bg(if disabled {
                theme::bg()
            } else if active {
                theme::accent_wash()
            } else {
                theme::panel()
            })
            .border_1()
            .border_color(if active {
                theme::accent()
            } else {
                theme::line()
            })
            .text_xs()
            .text_color(if disabled {
                theme::faint()
            } else if active {
                theme::accent_ink()
            } else {
                theme::ink()
            })
            .child(label.into());
        if !disabled {
            el = el
                .cursor_pointer()
                .hover(|s| s.bg(theme::controls()).border_color(theme::accent()))
                .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)));
        }
        el
    }

    fn primary_cta_btn(
        id: &'static str,
        label: impl Into<SharedString>,
        disabled: bool,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        let mut el = div()
            .id(id)
            .px(px(10.0))
            .py(px(5.0))
            .rounded(px(3.0))
            .bg(if disabled {
                theme::panel()
            } else {
                theme::accent()
            })
            .border_1()
            .border_color(if disabled {
                theme::line()
            } else {
                theme::accent()
            })
            .text_xs()
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(if disabled {
                theme::faint()
            } else {
                theme::ink_strong()
            })
            .child(label.into());
        if !disabled {
            el = el
                .cursor_pointer()
                .hover(|s| s.bg(theme::accent_400()).border_color(theme::accent_ink()))
                .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)));
        }
        el
    }

    fn menu_item_btn(
        id: &'static str,
        label: impl Into<SharedString>,
        disabled: bool,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        Self::header_btn(id, label, false, disabled, cx, move |this, cx| {
            this.open_menu = None;
            on_click(this, cx);
        })
    }

    fn render_cascading_menu_bar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let has_src = self.session.source.is_some();
        let has_dry = self.session.dry.is_some();
        let has_cap = self.session.capture.is_some() && !self.session.capture_stale;
        let has_prev = self.session.candidate_preview.is_some();
        let has_note = has_dry && self.session.selected_note_summary().is_some();
        let has_chord = self
            .session
            .selected_note_summary()
            .is_some_and(|n| has_dry && n.chord_member_indices.len() > 1);
        let menus = [
            ("menu-file", WorkspaceMenu::File),
            ("menu-edit", WorkspaceMenu::Edit),
            ("menu-view", WorkspaceMenu::View),
            ("menu-recon", WorkspaceMenu::Reconstruct),
            ("menu-note", WorkspaceMenu::NoteChord),
            ("menu-region", WorkspaceMenu::Region),
            ("menu-cap", WorkspaceMenu::Capture),
            ("menu-export", WorkspaceMenu::Export),
            ("menu-help", WorkspaceMenu::Help),
        ];
        let mut bar_row = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .px(px(12.0))
            .py(px(4.0))
            .bg(theme::chrome())
            .border_b_1()
            .border_color(theme::line());
        for (id, m) in menus {
            let open = self.open_menu == Some(m);
            bar_row = bar_row.child(Self::header_btn(
                id,
                m.label(),
                open,
                false,
                cx,
                move |this, cx| this.toggle_menu(m, cx),
            ));
        }

        if self.open_menu.is_some() {
            bar_row = bar_row.child(Self::header_btn(
                "menu-dismiss",
                "Close Menu ×",
                false,
                false,
                cx,
                |this, cx| this.close_menu(cx),
            ));
        }

        let mut wrapper = div().flex().flex_col().child(bar_row);
        if let Some(open) = self.open_menu {
            let mut drop_row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(4.0))
                .px(px(12.0))
                .py(px(6.0))
                .bg(theme::panel())
                .border_b_1()
                .border_color(theme::accent());
            drop_row = match open {
                WorkspaceMenu::File => drop_row
                    .child(Self::menu_item_btn(
                        "m-open-wav",
                        "Open WAV...",
                        false,
                        cx,
                        |t, cx| {
                            t.trigger_open_wav_dialog(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-demo-ref",
                        "Load Built-in Six-Note Ref",
                        false,
                        cx,
                        |t, cx| {
                            t.load_builtin_reference(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-open-proj",
                        "Open Project...",
                        false,
                        cx,
                        |t, cx| {
                            t.trigger_open_project_dialog(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-save-proj",
                        "Save Project...",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.trigger_save_project_dialog(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-import-sampler",
                        "Import Clean-Room Sampler (.sfz/.sf2/.exs/.dslibrary)...",
                        false,
                        cx,
                        |t, cx| {
                            t.open_workstation_modal(
                                crate::workstation_panels::ActiveWorkstationModal::SamplerImport,
                                cx,
                            );
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-mount-zc-folder",
                        "Mount External Library Folder (Zero-Copy)...",
                        false,
                        cx,
                        |t, cx| {
                            t.trigger_mount_loose_folder_zero_copy(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-mount-zc-dslibrary",
                        "Mount .dslibrary Archive (Zero-Copy)...",
                        false,
                        cx,
                        |t, cx| {
                            t.trigger_mount_dslibrary_zero_copy(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-batch-queue",
                        "Batch Queue & Shadow Mirror (Laws 31-49)...",
                        false,
                        cx,
                        |t, cx| {
                            t.open_workstation_modal(
                                crate::workstation_panels::ActiveWorkstationModal::BatchQueue,
                                cx,
                            );
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-prefs",
                        "Preferences (Cmd/Ctrl+,)...",
                        false,
                        cx,
                        |t, cx| {
                            t.open_workstation_modal(
                                crate::workstation_panels::ActiveWorkstationModal::Preferences,
                                cx,
                            );
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-close",
                        "Close Session",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.request_close_session_guarded(cx);
                        },
                    )),
                WorkspaceMenu::Edit => drop_row
                    .child(Self::menu_item_btn(
                        "m-undo",
                        format!("Undo ({})", self.session.history.past_len()),
                        !self.session.history.can_undo(),
                        cx,
                        |t, cx| t.perform_undo(cx),
                    ))
                    .child(Self::menu_item_btn(
                        "m-redo",
                        format!("Redo ({})", self.session.history.future_len()),
                        !self.session.history.can_redo(),
                        cx,
                        |t, cx| t.perform_redo(cx),
                    ))
                    .child(Self::menu_item_btn(
                        "m-flatten-vec",
                        "Flatten Vector Layers (Law 36)",
                        false,
                        cx,
                        |t, cx| t.flatten_active_vector_layers(cx),
                    ))
                    .child(Self::menu_item_btn(
                        "m-unflatten-vec",
                        "Unflatten Compound Receipt",
                        self.hub.flatten_receipt.is_none(),
                        cx,
                        |t, cx| t.unflatten_active_vector_layers(cx),
                    ))
                    .child(Self::menu_item_btn(
                        "m-reset-notes",
                        "Reset All Note Refinements",
                        !has_dry || self.session.active_refinement_count() == 0,
                        cx,
                        |t, cx| {
                            t.reset_all_note_refinements(cx);
                        },
                    )),
                WorkspaceMenu::View => drop_row
                    .child(Self::menu_item_btn(
                        "m-scale-lin",
                        "Scale: Linear",
                        false,
                        cx,
                        |t, cx| {
                            t.set_frequency_scale(FrequencyScale::Linear, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-scale-log",
                        "Scale: Log",
                        false,
                        cx,
                        |t, cx| {
                            t.set_frequency_scale(FrequencyScale::Log, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-scale-mel",
                        "Scale: Mel",
                        false,
                        cx,
                        |t, cx| {
                            t.set_frequency_scale(FrequencyScale::Mel, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-blend-spec",
                        "Blend: 100% Spec",
                        false,
                        cx,
                        |t, cx| {
                            t.set_wave_spec_blend(0.0, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-blend-50",
                        "Blend: 50/50 Wave+Spec",
                        false,
                        cx,
                        |t, cx| {
                            t.set_wave_spec_blend(0.5, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-blend-wave",
                        "Blend: 100% Wave",
                        false,
                        cx,
                        |t, cx| {
                            t.set_wave_spec_blend(1.0, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-cycle-cmap",
                        "Cycle Color Map",
                        false,
                        cx,
                        |t, cx| {
                            t.cycle_color_map(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-cycle-res",
                        "Cycle Multi-Res / Sparse",
                        false,
                        cx,
                        |t, cx| {
                            t.cycle_spectrogram_resolution(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-piano-ov",
                        "Toggle Piano-Roll Guides",
                        false,
                        cx,
                        |t, cx| {
                            t.toggle_piano_roll_overlay(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-cycle-maxhz",
                        "Cycle Display Max Hz (250Hz–48kHz)",
                        false,
                        cx,
                        |t, cx| {
                            t.cycle_display_max_hz(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-compare",
                        "Toggle Split Orig+Dry",
                        !has_src || !has_dry,
                        cx,
                        |t, cx| {
                            t.toggle_compare_original_and_dry(cx);
                        },
                    )),
                WorkspaceMenu::Reconstruct => drop_row
                    .child(Self::menu_item_btn(
                        "m-regen-dry",
                        "Regenerate Committed Dry",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.trigger_dry_regeneration(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-reanalyze",
                        "Force Re-Analyze Cues",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.trigger_dry_regeneration_force_reanalyze(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-a0-a1",
                        "Toggle Auto Pitch Placement (A0/A1)",
                        false,
                        cx,
                        |t, cx| {
                            t.toggle_draft_pitch_placement(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-consist",
                        "Toggle Gentle Note Consistency",
                        false,
                        cx,
                        |t, cx| {
                            t.toggle_draft_note_consistency(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-consist-mode",
                        "Cycle Consistency Target (Auto/Scale/Chrom)",
                        !self
                            .session
                            .reconstruct_draft_voicing
                            .pitch_interpretation
                            .note_consistency_enabled,
                        cx,
                        |t, cx| {
                            t.cycle_draft_consistency_mode(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-preview",
                        "Preview Candidate Dry",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.trigger_candidate_preview(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-apply",
                        "Apply Candidate / Draft",
                        !has_src
                            || (!self.session.has_pending_reconstruct_changes()
                                && !has_prev
                                && has_dry),
                        cx,
                        |t, cx| {
                            t.apply_candidate_preview_action(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-cancel",
                        "Cancel Draft / Preview",
                        !self.session.has_pending_reconstruct_changes() && !has_prev,
                        cx,
                        |t, cx| {
                            t.cancel_candidate_preview_action(cx);
                        },
                    )),
                WorkspaceMenu::NoteChord => drop_row
                    .child(Self::menu_item_btn(
                        "m-snap-midi",
                        "Snap Note to Nearest MIDI",
                        !has_note,
                        cx,
                        |t, cx| {
                            t.snap_selected_note_to_nearest_midi(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-clr-target",
                        "Clear Explicit Pitch Target",
                        !has_note,
                        cx,
                        |t, cx| {
                            t.clear_selected_note_pitch_target(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-chord-snap",
                        "Snap Entire Chord to MIDI",
                        !has_chord,
                        cx,
                        |t, cx| {
                            t.snap_selected_chord_midi(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-aud-orig",
                        "Audition Note on Original",
                        !has_src || !has_note,
                        cx,
                        |t, cx| {
                            t.audition_selected_note_on(DisplayTake::Original, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-aud-dry",
                        "Audition Note on Dry",
                        !has_note,
                        cx,
                        |t, cx| {
                            t.audition_selected_note_on(DisplayTake::Dry, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-aud-prev",
                        "Audition Note on Preview",
                        !has_prev || !has_note,
                        cx,
                        |t, cx| {
                            t.audition_selected_note_on(DisplayTake::CandidatePreview, cx);
                        },
                    )),
                WorkspaceMenu::Region => drop_row
                    .child(Self::menu_item_btn(
                        "m-sel-mid",
                        "Select Middle 25%",
                        !has_dry,
                        cx,
                        |t, cx| {
                            t.select_middle_quarter(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-sel-note",
                        "Select Active Note Span",
                        !has_note,
                        cx,
                        |t, cx| {
                            t.select_note_region(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-aud-reg",
                        "Audition Selected Region",
                        self.session.selection.is_none(),
                        cx,
                        |t, cx| {
                            t.audition_selected_region(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-apply-reg",
                        "Apply Stage 2 Dry Edit",
                        !has_dry
                            || self.session.selection.is_none()
                            || self.session.display.take != DisplayTake::Dry,
                        cx,
                        |t, cx| {
                            t.trigger_region_edit(cx);
                        },
                    )),
                WorkspaceMenu::Capture => drop_row
                    .child(Self::menu_item_btn(
                        "m-tog-mic",
                        "Toggle Stage 3 Mic",
                        false,
                        cx,
                        |t, cx| {
                            t.toggle_mic_stage(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-tog-room",
                        "Toggle Stage 4 Room",
                        false,
                        cx,
                        |t, cx| {
                            t.toggle_room_stage(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-tog-plug",
                        "Toggle Stage 5 Plugin",
                        false,
                        cx,
                        |t, cx| {
                            t.toggle_plugin_stage(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-run-cap",
                        "Render Stages 3-5 Capture",
                        !has_dry,
                        cx,
                        |t, cx| {
                            t.trigger_post_dry_render(cx);
                        },
                    )),
                WorkspaceMenu::Export => drop_row
                    .child(Self::menu_item_btn(
                        "m-exp-dry",
                        "Export Dry WAV...",
                        !has_dry,
                        cx,
                        |t, cx| {
                            t.trigger_export_dialog(ExportTarget::Dry, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-exp-cap",
                        "Export Current Capture WAV...",
                        !has_cap,
                        cx,
                        |t, cx| {
                            t.trigger_export_dialog(ExportTarget::CurrentCapture, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-exp-rep",
                        "Export Blind Report (PDF/DOCX/MD)...",
                        !has_dry,
                        cx,
                        |t, cx| {
                            t.trigger_export_report_dialog(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-exp-daw",
                        "Export DAW Bundle...",
                        !has_dry,
                        cx,
                        |t, cx| {
                            t.trigger_export_daw_dialog(cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-exp-dual-codec",
                        "Export 5-Container Dual-Codec & 3-Tier DRM-Free...",
                        !has_src && !has_dry,
                        cx,
                        |t, cx| {
                            t.open_workstation_modal(
                                crate::workstation_panels::ActiveWorkstationModal::DualCodecExport,
                                cx,
                            );
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-exp-locked-two-take",
                        "Export Locked 2-Take A/B WAV (Raw vs Equal-Depth 24-Bit)...",
                        !has_src,
                        cx,
                        |t, cx| {
                            t.trigger_locked_two_take_ab_export_dialog(cx);
                        },
                    )),
                WorkspaceMenu::Help => drop_row
                    .child(Self::menu_item_btn(
                        "m-help-shortcuts",
                        "Keyboard Shortcut Overlay (? / Cmd+K)",
                        false,
                        cx,
                        |t, cx| {
                            t.open_workstation_modal(
                                crate::workstation_panels::ActiveWorkstationModal::ShortcutOverlay,
                                cx,
                            );
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-updates",
                        "Release & Dependency Pin Audit...",
                        false,
                        cx,
                        |t, cx| {
                            t.open_workstation_modal(
                                crate::workstation_panels::ActiveWorkstationModal::UpdateManager,
                                cx,
                            );
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-vec",
                        "1. Vector Sound (Adobe Illustrator for Sound)",
                        false,
                        cx,
                        |t, cx| {
                            t.open_help_modal(HelpAboutTab::WelcomeVectorConcept, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-sliders",
                        "2. Live Sliders & Removed Air",
                        false,
                        cx,
                        |t, cx| {
                            t.open_help_modal(HelpAboutTab::SlidersAndTrashBin, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-brush",
                        "3. Non-Destructive Healing Brush",
                        false,
                        cx,
                        |t, cx| {
                            t.open_help_modal(HelpAboutTab::VectorHealingBrush, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-pro",
                        "4. Pro Layers & Shortcuts",
                        false,
                        cx,
                        |t, cx| {
                            t.open_help_modal(HelpAboutTab::ProLayersAndShortcuts, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-about",
                        "5. About & Open-Foundation Codec Manifesto",
                        false,
                        cx,
                        |t, cx| {
                            t.open_help_modal(HelpAboutTab::AboutSpectraCraft, cx);
                        },
                    ))
                    .child(Self::menu_item_btn(
                        "m-help-whitepaper",
                        "6. Technical White Paper (Laws 1-44)",
                        false,
                        cx,
                        |t, cx| {
                            t.open_help_modal(HelpAboutTab::TechnicalWhitePaper, cx);
                        },
                    )),
            };
            wrapper = wrapper.child(drop_row);
        }
        wrapper
    }

    fn render_import_and_cursor_strip(
        &self,
        playhead_secs: f64,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let import_line = if let Some(info) = &self.session.import_inspection {
            format!(
                "Import: {} ({}, {}, {:.1} kHz, {:.2}s, {} frames) · Peak {:+.1} dBFS · RMS {:+.1} dBFS · DC {:+.4} · {} ({})",
                info.file_name,
                info.measurement_channel_basis,
                info.sample_format_label,
                f64::from(info.sample_rate) / 1000.0,
                info.duration_s,
                info.frames,
                info.peak_dbfs,
                info.rms_dbfs,
                info.dc_offset,
                info.character_hint,
                info.uncertainty_note
            )
        } else {
            "Import Inspection: Load a WAV or Demo Ref to inspect sample format, channels, headroom, DC offset & acoustic hint."
                .to_owned()
        };

        let readout = self.cursor_readout.clone().or_else(|| {
            let art = self.session.active_display_artifact()?;
            measure_cursor_at(&art.samples, art.sample_rate, playhead_secs, None)
        });

        let audition_tag = self
            .transport
            .last_audition_request()
            .map(|(aid, [a, b])| format!(" | last audition #{aid} [{a:.2}-{b:.2}s]"))
            .unwrap_or_default();

        let cursor_line = if let Some(r) = readout {
            let freq_part = if r.above_nyquist {
                format!(
                    "> Nyquist ({:.1} kHz > {:.1} kHz — unmeasured)",
                    r.freq_hz.unwrap_or(0.0) / 1000.0,
                    r.nyquist_hz / 1000.0
                )
            } else if let Some(hz) = r.freq_hz {
                let note_txt = r.note_name.as_deref().unwrap_or("—");
                let cents_txt = r
                    .cents_offset
                    .map(|c| format!(" {c:+.0}c"))
                    .unwrap_or_default();
                format!("{hz:.1} Hz ({note_txt}{cents_txt})")
            } else {
                format!("Nyquist {:.1} kHz", r.nyquist_hz / 1000.0)
            };
            format!(
                "Cursor: t = {:.3}s | frame {} | {} | local {:+.1} dBFS{audition_tag}",
                r.time_s, r.frame_idx, freq_part, r.window_rms_dbfs
            )
        } else {
            format!(
                "Cursor: hover canvas for live time, frame, frequency / MIDI note & local dBFS.{audition_tag}"
            )
        };

        let ceil_label = if self.session.display.display_max_hz < 1000.0 {
            format!("Ceil {:.0}Hz", self.session.display.display_max_hz)
        } else {
            format!("Ceil {:.1}k", self.session.display.display_max_hz / 1000.0)
        };
        let blend_pct = (self.session.display.wave_spec_blend * 100.0).round() as i32;

        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .px(px(8.0))
            .py(px(5.0))
            .rounded(px(theme::RADIUS_PX))
            .bg(theme::panel())
            .border_1()
            .border_color(theme::line())
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_xs()
                    .text_color(theme::sidebar_ink())
                    .child(import_line),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .font_family("Geist Mono")
                            .text_xs()
                            .text_color(theme::accent_ink())
                            .child(cursor_line),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(2.0))
                            .child(Self::header_btn(
                                "blend-dn",
                                format!("Blend {blend_pct}%-"),
                                false,
                                false,
                                cx,
                                |t, cx| t.step_wave_spec_blend(-0.05, cx),
                            ))
                            .child(Self::header_btn(
                                "blend-s0",
                                "0",
                                blend_pct <= 5,
                                false,
                                cx,
                                |t, cx| t.set_wave_spec_blend(0.0, cx),
                            ))
                            .child(Self::header_btn(
                                "blend-s36",
                                "36",
                                (30..=42).contains(&blend_pct),
                                false,
                                cx,
                                |t, cx| t.set_wave_spec_blend(0.36, cx),
                            ))
                            .child(Self::header_btn(
                                "blend-s65",
                                "65",
                                (58..=72).contains(&blend_pct),
                                false,
                                cx,
                                |t, cx| t.set_wave_spec_blend(0.65, cx),
                            ))
                            .child(Self::header_btn(
                                "blend-s100",
                                "100",
                                blend_pct >= 95,
                                false,
                                cx,
                                |t, cx| t.set_wave_spec_blend(1.0, cx),
                            ))
                            .child(Self::header_btn(
                                "blend-up",
                                "+",
                                false,
                                false,
                                cx,
                                |t, cx| t.step_wave_spec_blend(0.05, cx),
                            ))
                            .child(Self::header_btn(
                                "cmap-cycle",
                                format!("Map:{}", self.session.display.color_map.short_label()),
                                false,
                                false,
                                cx,
                                |t, cx| t.cycle_color_map(cx),
                            ))
                            .child(Self::header_btn(
                                "res-cycle",
                                format!(
                                    "Res:{}",
                                    self.session.display.spec_resolution.short_label()
                                ),
                                false,
                                false,
                                cx,
                                |t, cx| t.cycle_spectrogram_resolution(cx),
                            ))
                            .child(Self::header_btn(
                                "piano-guides",
                                "Guides",
                                self.session.display.show_piano_roll_overlay,
                                false,
                                cx,
                                |t, cx| t.toggle_piano_roll_overlay(cx),
                            ))
                            .child(Self::header_btn(
                                "bezier-pitch-overlay",
                                "Bezier",
                                self.session.display.show_bezier_pitch_overlay,
                                false,
                                cx,
                                |t, cx| t.toggle_bezier_pitch_overlay(cx),
                            ))
                            .child(Self::header_btn(
                                "floor-dn",
                                format!("Floor {:.0}dB-", self.session.display.spectrum_floor_db),
                                false,
                                false,
                                cx,
                                |t, cx| t.step_spectrum_floor_db(-10.0, cx),
                            ))
                            .child(Self::header_btn(
                                "floor-up",
                                "Floor+",
                                false,
                                false,
                                cx,
                                |t, cx| t.step_spectrum_floor_db(10.0, cx),
                            ))
                            .child(Self::header_btn(
                                "maxhz-cycle",
                                ceil_label,
                                false,
                                false,
                                cx,
                                |t, cx| t.cycle_display_max_hz(cx),
                            )),
                    ),
            )
    }
}

impl Drop for SpectraCraftGpuiApp {
    fn drop(&mut self) {
        let _ = self.transport.stop();
        self.bridge.shutdown();
    }
}

impl Render for SpectraCraftGpuiApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active_artifact = self.session.active_display_artifact();
        let duration_secs = active_artifact
            .as_ref()
            .map(|a| a.duration_s())
            .unwrap_or(0.0);
        let playhead_secs = self.transport.position_secs(duration_secs);
        let is_playing = self.transport.is_playing();

        // Retrieve cached peaks & spectrogram tile (never runs FFT on UI thread).
        // Audit M06: automatically re-request overview visual on LRU cache miss (e.g. after undo/redo).
        let (peaks_arc, tile_image, peak_text, nyquist_text, active_nyquist_hz) = if let Some(art) =
            &active_artifact
        {
            let max_hz = self.session.display.display_max_hz;
            let peaks = if let Some(vis) = self.bridge.get_or_request_overview_visual(art, max_hz) {
                let p = match &self.peaks_cache {
                    Some((cached_id, existing)) if *cached_id == art.id => existing.clone(),
                    _ => {
                        let arc = Arc::new(vis.peaks.clone());
                        self.peaks_cache = Some((art.id, arc.clone()));
                        arc
                    }
                };
                (Some(p), vis.peak_dbfs())
            } else {
                (None, "measuring...".to_owned())
            };

            let [v0, v1] = self.session.display.view_range;
            let f0 = ((v0 * f64::from(art.sample_rate)).floor() as usize).min(art.frames);
            let f1 = ((v1 * f64::from(art.sample_rate)).ceil() as usize).clamp(f0, art.frames);
            let tile_img = self
                .bridge
                .get_or_request_tile(
                    art,
                    TileViewportRequest {
                        frame_start: f0,
                        frame_end: f1,
                        width: 384,
                        height: 144,
                        max_hz: self.session.display.display_max_hz,
                        scale: self.session.display.scale,
                        floor_db: self.session.display.spectrum_floor_db,
                        color_map: self.session.display.color_map,
                        resolution: self.session.display.spec_resolution,
                    },
                )
                .and_then(|tile| self.texture_cache.get_or_build(&tile));

            (
                peaks.0,
                tile_img,
                peaks.1,
                format!(
                    "{:.1} kHz | Nyquist {:.1} kHz | {} frames",
                    f64::from(art.sample_rate) / 1000.0,
                    f64::from(art.sample_rate) / 2000.0,
                    art.frames
                ),
                art.sample_rate as f32 * 0.5,
            )
        } else {
            (
                None,
                None,
                "no audio".to_owned(),
                "No WAV loaded".to_owned(),
                0.0_f32,
            )
        };

        // Strictly observational measurement cache lookup/submission (never alters audio/settings).
        let active_measurement = active_artifact
            .as_ref()
            .and_then(|art| self.bridge.get_or_request_measurement(art));
        let rendered_pitch_measurement = if self.session.display.take
            == DisplayTake::CandidatePreview
            && let Some(cand) = &self.session.candidate_preview
        {
            self.bridge.get_or_request_measurement(&cand.artifact)
        } else if let Some(dry) = &self.session.dry {
            if active_artifact.as_ref().is_some_and(|a| a.id == dry.id) {
                active_measurement.clone()
            } else {
                self.bridge.get_or_request_measurement(dry)
            }
        } else {
            None
        };

        let split_compare_active = self.session.display.compare_original_and_dry
            && self.session.source.is_some()
            && self.session.dry.is_some();

        // In split comparison mode, top lane shows Original Reference (`0x378ef0`) and bottom lane
        // shows Dry / Active Take aligned to the exact same `view_range`.
        let (compare_peaks, compare_tile_image, compare_duration_secs, compare_nyquist_hz) =
            if split_compare_active && let Some(orig_art) = self.session.source.clone() {
                let max_hz = self.session.display.display_max_hz;
                let cmp_peaks = if let Some(vis) = self
                    .bridge
                    .get_or_request_overview_visual(&orig_art, max_hz)
                {
                    let p = match &self.compare_peaks_cache {
                        Some((cached_id, existing)) if *cached_id == orig_art.id => {
                            existing.clone()
                        }
                        _ => {
                            let arc = Arc::new(vis.peaks.clone());
                            self.compare_peaks_cache = Some((orig_art.id, arc.clone()));
                            arc
                        }
                    };
                    Some(p)
                } else {
                    None
                };
                let [v0, v1] = self.session.display.view_range;
                let f0 =
                    ((v0 * f64::from(orig_art.sample_rate)).floor() as usize).min(orig_art.frames);
                let f1 = ((v1 * f64::from(orig_art.sample_rate)).ceil() as usize)
                    .clamp(f0, orig_art.frames);
                let cmp_tile = self
                    .bridge
                    .get_or_request_tile(
                        &orig_art,
                        TileViewportRequest {
                            frame_start: f0,
                            frame_end: f1,
                            width: 384,
                            height: 112,
                            max_hz,
                            scale: self.session.display.scale,
                            floor_db: self.session.display.spectrum_floor_db,
                            color_map: self.session.display.color_map,
                            resolution: self.session.display.spec_resolution,
                        },
                    )
                    .and_then(|tile| self.texture_cache.get_or_build(&tile));
                (
                    cmp_peaks,
                    cmp_tile,
                    orig_art.duration_s(),
                    orig_art.sample_rate as f32 * 0.5,
                )
            } else {
                (None, None, 0.0, 0.0_f32)
            };

        // If split comparison is active while `DisplayTake::Original` was selected, render `Dry` in
        // the bottom lane so the two lanes genuinely compare `Original` (top) vs `Dry` (bottom).
        let (primary_peaks, primary_tile, primary_dur, primary_nyquist_hz, accent_hex) =
            if split_compare_active
                && self.session.display.take == DisplayTake::Original
                && let Some(dry_art) = self.session.dry.clone()
            {
                let max_hz = self.session.display.display_max_hz;
                let dp = self
                    .bridge
                    .get_or_request_overview_visual(&dry_art, max_hz)
                    .map(|vis| Arc::new(vis.peaks.clone()));
                let [v0, v1] = self.session.display.view_range;
                let f0 =
                    ((v0 * f64::from(dry_art.sample_rate)).floor() as usize).min(dry_art.frames);
                let f1 = ((v1 * f64::from(dry_art.sample_rate)).ceil() as usize)
                    .clamp(f0, dry_art.frames);
                let dt = self
                    .bridge
                    .get_or_request_tile(
                        &dry_art,
                        TileViewportRequest {
                            frame_start: f0,
                            frame_end: f1,
                            width: 384,
                            height: 112,
                            max_hz,
                            scale: self.session.display.scale,
                            floor_db: self.session.display.spectrum_floor_db,
                            color_map: self.session.display.color_map,
                            resolution: self.session.display.spec_resolution,
                        },
                    )
                    .and_then(|tile| self.texture_cache.get_or_build(&tile));
                (
                    dp,
                    dt,
                    dry_art.duration_s(),
                    dry_art.sample_rate as f32 * 0.5,
                    0x34d399,
                )
            } else {
                let acc = match self.session.display.take {
                    DisplayTake::Original => 0x378ef0,
                    DisplayTake::Dry => 0x34d399,
                    DisplayTake::Capture => 0xf59e0b,
                    DisplayTake::CandidatePreview => 0xa78bfa,
                };
                (peaks_arc, tile_image, duration_secs, active_nyquist_hz, acc)
            };

        let (bezier_pitch_strokes, bezier_pitch_handles) =
            if self.session.display.show_bezier_pitch_overlay
                && self.session.display.show_spectrogram
            {
                (
                    self.session
                        .bezier_pitch_overlay_strokes(self.session.display.view_range),
                    self.session
                        .bezier_pitch_selected_handles(self.session.display.view_range),
                )
            } else {
                (Vec::new(), Vec::new())
            };

        let visual_pyramid = if self.session.display.take == DisplayTake::Dry
            || (split_compare_active && self.session.display.take == DisplayTake::Original)
        {
            self.session
                .visual_bloom_pyramid()
                .map(|pyr| Arc::new(pyr.clone()))
        } else {
            None
        };

        let canvas_data = AudioCanvasData {
            peaks: primary_peaks,
            tile_image: primary_tile,
            show_waveform: self.session.display.show_waveform,
            show_spectrogram: self.session.display.show_spectrogram,
            wave_spec_blend: self.session.display.wave_spec_blend,
            scale: self.session.display.scale,
            display_max_hz: self.session.display.display_max_hz,
            nyquist_hz: primary_nyquist_hz,
            show_overview_bar: self.session.display.show_overview_bar,
            show_piano_roll_overlay: self.session.display.show_piano_roll_overlay,
            bezier_pitch_strokes,
            bezier_pitch_handles,
            visual_pyramid,
            realtime_sliders: self.session.realtime_sliders(),
            marquee_hz: self.session.marquee_hz,
            vector_pins: self.session.vector_region_pins().to_vec(),
            active_pin_id: self
                .session
                .active_overlapping_vector_pin()
                .map(|p| p.pin_id.clone()),
            compare_peaks,
            compare_tile_image,
            compare_duration_secs,
            compare_nyquist_hz,
            compare_accent_hex: 0x378ef0,
            duration_secs: primary_dur,
            view_range: self.session.display.view_range,
            playhead_secs,
            selection: self.session.selection,
            accent_hex,
        };
        let bounds_sink = self.last_canvas_bounds.clone();

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .px(px(12.0))
            .py(px(8.0))
            .bg(theme::chrome())
            .border_b_1()
            .border_color(theme::line())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme::ink_strong())
                            .child("SpectraCraft"),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(theme::RADIUS_PX))
                            .bg(theme::panel())
                            .border_1()
                            .border_color(theme::line())
                            .font_family("Geist Mono")
                            .text_xs()
                            .text_color(theme::accent_ink())
                            .child(format!("GPUI ({})", platform::current_platform().label())),
                    )
                    .child(Self::header_btn(
                        "open-wav",
                        "Open WAV...",
                        false,
                        false,
                        cx,
                        |this, cx| this.trigger_open_wav_dialog(cx),
                    ))
                    .child(Self::header_btn(
                        "load-demo-ref",
                        "Demo Ref",
                        false,
                        false,
                        cx,
                        |this, cx| this.load_builtin_reference(cx),
                    ))
                    .child(Self::header_btn(
                        "close-session",
                        "Close",
                        false,
                        self.session.source.is_none(),
                        cx,
                        |this, cx| this.close_current_session(cx),
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(Self::header_btn(
                        "take-orig",
                        "1 Original",
                        self.session.display.take == DisplayTake::Original,
                        self.session.source.is_none(),
                        cx,
                        |this, cx| this.select_take(DisplayTake::Original, cx),
                    ))
                    .child(Self::header_btn(
                        "take-dry",
                        "2 Dry",
                        self.session.display.take == DisplayTake::Dry,
                        self.session.dry.is_none(),
                        cx,
                        |this, cx| this.select_take(DisplayTake::Dry, cx),
                    ))
                    .child(Self::header_btn(
                        "take-cap",
                        if self.session.capture_stale {
                            "3 Capture (Stale)"
                        } else {
                            "3 Capture"
                        },
                        self.session.display.take == DisplayTake::Capture,
                        self.session.capture.is_none(),
                        cx,
                        |this, cx| this.select_take(DisplayTake::Capture, cx),
                    ))
                    .child(Self::header_btn(
                        "take-preview",
                        "4 Preview",
                        self.session.display.take == DisplayTake::CandidatePreview,
                        self.session.candidate_preview.is_none(),
                        cx,
                        |this, cx| this.select_take(DisplayTake::CandidatePreview, cx),
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(Self::header_btn(
                        "play-toggle",
                        if is_playing { "Pause" } else { "Play" },
                        is_playing,
                        active_artifact.is_none(),
                        cx,
                        |this, cx| this.toggle_playback(cx),
                    ))
                    .child(Self::header_btn(
                        "stop-transport",
                        "Stop",
                        false,
                        active_artifact.is_none(),
                        cx,
                        |this, cx| this.stop_playback(cx),
                    ))
                    .child(Self::header_btn(
                        "zoom-in",
                        "Zoom +",
                        false,
                        active_artifact.is_none(),
                        cx,
                        |this, cx| this.zoom_timeline(0.5, cx),
                    ))
                    .child(Self::header_btn(
                        "zoom-out",
                        "Zoom -",
                        false,
                        active_artifact.is_none(),
                        cx,
                        |this, cx| this.zoom_timeline(2.0, cx),
                    ))
                    .child(Self::header_btn(
                        "zoom-fit",
                        "Fit",
                        false,
                        active_artifact.is_none(),
                        cx,
                        |this, cx| this.fit_timeline(cx),
                    ))
                    .child(Self::header_btn(
                        "toggle-scale",
                        match self.session.display.scale {
                            FrequencyScale::Linear => "Scale: Lin",
                            FrequencyScale::Log => "Scale: Log",
                            FrequencyScale::Mel => "Scale: Mel",
                        },
                        false,
                        false,
                        cx,
                        |this, cx| this.toggle_scale(cx),
                    ))
                    .child(Self::header_btn(
                        "toggle-wave",
                        "Wave",
                        self.session.display.show_waveform,
                        false,
                        cx,
                        |this, cx| this.toggle_waveform(cx),
                    ))
                    .child(Self::header_btn(
                        "toggle-spec",
                        "Spec",
                        self.session.display.show_spectrogram,
                        false,
                        cx,
                        |this, cx| this.toggle_spectrogram(cx),
                    ))
                    .child(Self::header_btn(
                        "toggle-compare",
                        "Compare: Orig+Dry",
                        split_compare_active,
                        self.session.source.is_none() || self.session.dry.is_none(),
                        cx,
                        |this, cx| this.toggle_compare_original_and_dry(cx),
                    ))
                    .child(Self::header_btn(
                        "toggle-overview",
                        "Overview",
                        self.session.display.show_overview_bar,
                        false,
                        cx,
                        |this, cx| this.toggle_overview_bar(cx),
                    ))
                    .child(Self::header_btn(
                        "toggle-ab-bypass",
                        if self.hub.bypass.active {
                            "Bypass: ON (B)"
                        } else {
                            "Bypass (B)"
                        },
                        self.hub.bypass.active,
                        self.session.source.is_none(),
                        cx,
                        |this, cx| this.toggle_loudness_matched_bypass(cx),
                    ))
                    .child(crate::workstation_panels::render_zero_copy_toolbar_pill(
                        self, cx,
                    ))
                    .child(Self::header_btn(
                        "open-batch-queue",
                        format!("Batch ({})", self.hub.batch_queue.len()),
                        self.hub.active_modal
                            == Some(crate::workstation_panels::ActiveWorkstationModal::BatchQueue),
                        false,
                        cx,
                        |this, cx| {
                            this.open_workstation_modal(
                                crate::workstation_panels::ActiveWorkstationModal::BatchQueue,
                                cx,
                            );
                        },
                    ))
                    .child(Self::header_btn(
                        "open-preferences",
                        "Prefs",
                        self.hub.active_modal
                            == Some(crate::workstation_panels::ActiveWorkstationModal::Preferences),
                        false,
                        cx,
                        |this, cx| {
                            this.open_workstation_modal(
                                crate::workstation_panels::ActiveWorkstationModal::Preferences,
                                cx,
                            );
                        },
                    ))
                    .child(Self::header_btn(
                        "open-updates-badge",
                        if self
                            .hub
                            .update_report
                            .as_ref()
                            .is_some_and(|r| r.has_updates)
                        {
                            "Update!"
                        } else {
                            "Pins"
                        },
                        self.hub.active_modal
                            == Some(
                                crate::workstation_panels::ActiveWorkstationModal::UpdateManager,
                            ),
                        false,
                        cx,
                        |this, cx| {
                            this.open_workstation_modal(
                                crate::workstation_panels::ActiveWorkstationModal::UpdateManager,
                                cx,
                            );
                        },
                    ))
                    .child(Self::header_btn(
                        "open-shortcuts-btn",
                        "?",
                        self.hub.active_modal
                            == Some(
                                crate::workstation_panels::ActiveWorkstationModal::ShortcutOverlay,
                            ),
                        false,
                        cx,
                        |this, cx| {
                            this.open_workstation_modal(
                                crate::workstation_panels::ActiveWorkstationModal::ShortcutOverlay,
                                cx,
                            );
                        },
                    )),
            );

        let menu_bar = self.render_cascading_menu_bar(cx);
        let import_and_cursor_strip = self.render_import_and_cursor_strip(playhead_secs, cx);

        let error_strip = self.error_banner.as_ref().map(|err| {
            div()
                .px(px(12.0))
                .py(px(5.0))
                .bg(theme::danger_wash())
                .border_b_1()
                .border_color(theme::bad())
                .text_xs()
                .text_color(theme::ink_strong())
                .child(err.clone())
        });

        let has_src = self.session.source.is_some();
        let has_dry = self.session.dry.is_some();
        let dry_up_to_date = has_dry && self.session.dry_matches_current_config();
        let ev_sha_short = self
            .session
            .evidence_sha256
            .as_deref()
            .map(|s| s.chars().take(10).collect::<String>())
            .unwrap_or_else(|| "pending".to_owned());
        let src_profile_name = self.session.current_source_entry().name.clone();
        let primary_stage_cta = if !has_dry || !dry_up_to_date {
            Self::primary_cta_btn(
                "nav-primary-cta",
                if has_dry {
                    "Regenerate Updated Dry"
                } else {
                    "Regenerate Stage 1 Dry"
                },
                !has_src,
                cx,
                |this, cx| this.trigger_dry_regeneration(cx),
            )
            .into_any_element()
        } else {
            Self::primary_cta_btn(
                "nav-primary-cta",
                if self.session.capture_stale || self.session.capture.is_none() {
                    "Render Stages 3-5 Capture"
                } else {
                    "Re-Render Capture"
                },
                !has_dry,
                cx,
                |this, cx| this.trigger_post_dry_render(cx),
            )
            .into_any_element()
        };

        let left_navigator = div()
            .id("artcraft-left-navigator")
            .w(px(216.0))
            .h_full()
            .flex()
            .flex_col()
            .justify_between()
            .p(px(8.0))
            .bg(theme::chrome())
            .border_r_1()
            .border_color(theme::line())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .p(px(8.0))
                            .rounded(px(theme::RADIUS_PX))
                            .bg(theme::panel())
                            .border_1()
                            .border_color(theme::line())
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::ink())
                                    .child("Session Takes"),
                            )
                            .child(Self::header_btn(
                                "nav-take-orig",
                                "1 · Original Source",
                                self.session.display.take == DisplayTake::Original,
                                !has_src,
                                cx,
                                |this, cx| this.select_take(DisplayTake::Original, cx),
                            ))
                            .child(Self::header_btn(
                                "nav-take-dry",
                                "2 · Stage 1/2 Dry",
                                self.session.display.take == DisplayTake::Dry,
                                !has_dry,
                                cx,
                                |this, cx| this.select_take(DisplayTake::Dry, cx),
                            ))
                            .child(Self::header_btn(
                                "nav-take-cap",
                                if self.session.capture_stale {
                                    "3 · Capture (Stale)"
                                } else {
                                    "3 · Post-Dry Capture"
                                },
                                self.session.display.take == DisplayTake::Capture,
                                self.session.capture.is_none(),
                                cx,
                                |this, cx| this.select_take(DisplayTake::Capture, cx),
                            ))
                            .child(Self::header_btn(
                                "nav-take-prev",
                                "4 · Candidate Preview",
                                self.session.display.take == DisplayTake::CandidatePreview,
                                self.session.candidate_preview.is_none(),
                                cx,
                                |this, cx| this.select_take(DisplayTake::CandidatePreview, cx),
                            )),
                    )
                    .child(
                        div()
                            .p(px(8.0))
                            .rounded(px(theme::RADIUS_PX))
                            .bg(theme::panel())
                            .border_1()
                            .border_color(theme::line())
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::ink())
                                    .child("Pipeline Lineage"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme::muted())
                                    .child(format!("Profile: {src_profile_name}")),
                            )
                            .child(
                                div()
                                    .font_family("Geist Mono")
                                    .text_xs()
                                    .text_color(theme::dim())
                                    .child(format!("Evidence: {ev_sha_short}")),
                            )
                            .child(
                                div()
                                    .font_family("Geist Mono")
                                    .text_xs()
                                    .text_color(theme::muted())
                                    .child(format!(
                                        "S1 Dry: {} | S2 Edit: {}",
                                        if dry_up_to_date {
                                            "READY"
                                        } else if has_dry {
                                            "OUTDATED"
                                        } else {
                                            "IDLE"
                                        },
                                        if self.session.last_region_edit.is_some() {
                                            "APPLIED"
                                        } else {
                                            "CLEAN"
                                        }
                                    )),
                            )
                            .child(
                                div()
                                    .font_family("Geist Mono")
                                    .text_xs()
                                    .text_color(theme::muted())
                                    .child(format!(
                                        "S3 Mic: {} | S4 Room: {} | S5 Plug: {}",
                                        if self.session.mic_enabled {
                                            "ON"
                                        } else {
                                            "BYP"
                                        },
                                        if self.session.room_enabled {
                                            "ON"
                                        } else {
                                            "BYP"
                                        },
                                        if self.session.plugin_slot.enabled {
                                            "ON"
                                        } else {
                                            "BYP"
                                        }
                                    )),
                            ),
                    )
                    .child(
                        crate::workstation_panels::render_left_zero_handle_library_card(self, cx),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(primary_stage_cta)
                    .child(Self::header_btn(
                        "nav-help-about",
                        "Help & About (F1)",
                        self.help_modal_tab.is_some(),
                        false,
                        cx,
                        |this, cx| {
                            this.open_help_modal(HelpAboutTab::WelcomeVectorConcept, cx);
                        },
                    )),
            );

        let workspace = div()
            .flex_1()
            .flex()
            .flex_col()
            .p(px(10.0))
            .gap(px(6.0))
            .bg(theme::sunken())
            .child(import_and_cursor_strip)
            .child(crate::workstation_panels::render_center_two_take_ab_strip(
                self, cx,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .font_family("Geist Mono")
                    .text_xs()
                    .text_color(theme::muted())
                    .child(format!(
                        "Take: {}{} | Playhead: {:.3}s / {:.3}s | View: {:.2}s - {:.2}s",
                        self.session.display.take.label(),
                        if split_compare_active {
                            " [Split: Original top / Dry bottom]"
                        } else {
                            ""
                        },
                        playhead_secs,
                        duration_secs,
                        self.session.display.view_range[0],
                        self.session.display.view_range[1],
                    ))
                    .child(format!("{peak_text} | {nyquist_text}")),
            )
            .child(
                div()
                    .flex_1()
                    .size_full()
                    .rounded(px(theme::RADIUS_PX))
                    .border_1()
                    .border_color(theme::line())
                    .bg(theme::sunken())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                            this.handle_canvas_mouse_down(ev, cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                        this.handle_canvas_mouse_move(ev, cx);
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseUpEvent, _, cx| {
                            this.handle_canvas_mouse_up(ev, cx);
                        }),
                    )
                    .child(audio_canvas_element(canvas_data, move |b| {
                        *bounds_sink.borrow_mut() = Some(b);
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(3.0))
                    .bg(theme::bg())
                    .border_1()
                    .border_color(theme::line())
                    .font_family("Geist Mono")
                    .text_xs()
                    .text_color(theme::ink())
                    .child(self.status_line.clone())
                    .child(format!(
                        "Jobs: {} active / {} queued | Tiles: {} ({} KB) | FFTs: {}",
                        self.bridge.in_flight_count(),
                        self.bridge.queued_count(),
                        self.bridge.tile_cache().len(),
                        self.bridge.tile_cache().current_bytes() / 1024,
                        self.bridge.tile_cache().fft_compute_count(),
                    )),
            );

        let mut root = div()
            .id("spectracraft-gpui-root")
            .relative()
            .key_context("SpectraCraftWorkspace")
            .track_focus(&self.focus_handle)
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.finish_active_pointer_gestures(cx);
                }),
            )
            .on_action(cx.listener(|this, _: &PlayPause, _, cx| this.toggle_playback(cx)))
            .on_action(cx.listener(|this, _: &StopTransport, _, cx| this.handle_escape_key(cx)))
            .on_action(cx.listener(|this, _: &OpenHelpModal, _, cx| {
                this.open_help_modal(HelpAboutTab::WelcomeVectorConcept, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenShortcutOverlay, _, cx| {
                if this.hub.active_modal
                    == Some(crate::workstation_panels::ActiveWorkstationModal::ShortcutOverlay)
                {
                    this.close_workstation_modal(cx);
                } else {
                    this.open_workstation_modal(
                        crate::workstation_panels::ActiveWorkstationModal::ShortcutOverlay,
                        cx,
                    );
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleLoudnessBypass, _, cx| {
                this.toggle_loudness_matched_bypass(cx);
            }))
            .on_action(cx.listener(|this, _: &OpenPreferencesModal, _, cx| {
                this.open_workstation_modal(
                    crate::workstation_panels::ActiveWorkstationModal::Preferences,
                    cx,
                );
            }))
            .on_action(cx.listener(|this, _: &UndoEdit, _, cx| this.perform_undo(cx)))
            .on_action(cx.listener(|this, _: &RedoEdit, _, cx| this.perform_redo(cx)))
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.zoom_timeline(0.5, cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.zoom_timeline(2.0, cx)))
            .on_action(cx.listener(|this, _: &FitView, _, cx| this.fit_timeline(cx)))
            .on_action(cx.listener(|this, _: &SelectOriginalTake, _, cx| {
                this.select_take(DisplayTake::Original, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectDryTake, _, cx| {
                this.select_take(DisplayTake::Dry, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectCaptureTake, _, cx| {
                this.select_take(DisplayTake::Capture, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectPreviewTake, _, cx| {
                this.select_take(DisplayTake::CandidatePreview, cx);
            }))
            .on_action(cx.listener(|this, _: &QuitApp, _, cx| {
                this.request_quit_app_guarded(cx);
            }))
            .flex()
            .flex_col()
            .size_full()
            .bg(theme::sunken())
            .text_color(theme::ink())
            .child(header)
            .child(menu_bar);

        if let Some(err_el) = error_strip {
            root = root.child(err_el);
        }

        root = root.child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .size_full()
                .child(left_navigator)
                .child(workspace)
                .child(render_inspector(
                    self,
                    active_measurement.as_deref(),
                    rendered_pitch_measurement.as_deref(),
                    cx,
                )),
        );

        if let Some(help_tab) = self.help_modal_tab {
            root = root.child(render_help_about_modal(help_tab, cx));
        }

        if let Some(workstation_modal) = self.hub.active_modal {
            root = root.child(crate::workstation_panels::render_active_workstation_modal(
                self,
                workstation_modal,
                cx,
            ));
        }

        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use spectracraft_mono::app_jobs::{CancellationToken, JobRequest, execute_job};
    use spectracraft_mono::app_session::load_validated_wav_artifact;
    use std::f64::consts::TAU;

    fn temp_wav(tag: &str, freq_hz: f64) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "spectracraft-gpui-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("test_take.wav");
        let rate = 48_000_u32;
        let samples: Vec<f32> = (0..(rate / 2))
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                let env = (t / 0.01).min(1.0) * (-2.0 * t).exp();
                (env * 0.5 * (TAU * freq_hz * t).sin()) as f32
            })
            .collect();
        spectracraft_mono::write_wav(rate, &samples, &path).unwrap();
        path
    }

    #[gpui::test]
    fn gpui_view_handles_stage_toggles_undo_redo_and_display_isolation(cx: &mut TestAppContext) {
        let wav = temp_wav("gpui_view", 220.0);
        let view = cx.new(SpectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            let id = app.session.allocate_artifact_id();
            let (art, name) = load_validated_wav_artifact(&wav, id).unwrap();
            app.session.load_source_artifact(wav.clone(), name, art);

            // Deterministic synchronous Stage 1 dry execution via shared JobRequest
            let spec = app.session.begin_dry_request().unwrap();
            let JobOutcome::DryReady {
                guard,
                performance,
                render_instructions,
                samples,
            } = execute_job(JobRequest::DryRegen {
                spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady");
            };
            let dry = app
                .session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();

            // Stage toggles mark capture stale & undo restores previous state cleanly
            app.toggle_mic_stage(cx);
            assert!(app.session.mic_enabled);
            app.step_preamp_drive(0.2, cx);
            assert!((app.session.preamp_drive - 0.2).abs() < 1e-6);

            // Display zoom/scale changes never alter dry SHA or session epoch
            let epoch = app.session.epoch();
            let dry_sha = dry.sha256.clone();
            app.zoom_timeline(0.5, cx);
            app.toggle_scale(cx);
            assert_eq!(app.session.epoch(), epoch);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_sha);

            // Undo & Redo work cleanly via GPUI handlers
            app.perform_undo(cx);
            assert!(app.session.preamp_drive.abs() < 1e-6);
            app.perform_redo(cx);
            assert!((app.session.preamp_drive - 0.2).abs() < 1e-6);
        });

        let _ = std::fs::remove_dir_all(wav.parent().unwrap());
    }

    #[gpui::test]
    fn gpui_end_to_end_reference_blind_report_and_daw_export(cx: &mut TestAppContext) {
        let out_dir = std::env::temp_dir().join(format!(
            "spectracraft-gpui-e2e-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&out_dir);
        let view = cx.new(SpectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            app.load_builtin_reference(cx);
            assert!(app.session.source.is_some());

            // Stage 1 dry regeneration
            let spec = app.session.begin_dry_request().unwrap();
            let JobOutcome::DryReady {
                guard,
                performance,
                render_instructions,
                samples,
            } = execute_job(JobRequest::DryRegen {
                spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady");
            };
            app.session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();

            // Export Blind Technical Report (PDF via craft-pdf) and Universal DAW bundle
            let report_pdf = out_dir.join("gpui_report.pdf");
            app.export_technical_report_to_path(&report_pdf, cx);
            assert!(
                app.error_banner.is_none(),
                "unexpected error: {:?}",
                app.error_banner
            );
            let pdf_bytes = std::fs::read(&report_pdf).expect("read exported GPUI PDF report");
            assert!(pdf_bytes.starts_with(b"%PDF-1.7\n"));

            let daw_dir = out_dir.join("daw_bundle");
            app.toggle_plugin_stage(cx);
            app.set_plugin_id(PluginId::PhaseLimiter, cx);
            app.step_plugin_amount(0.15, cx);
            app.step_plugin_ceiling_dbfs(-0.5, cx);
            app.export_daw_bundle_to_dir(&daw_dir, cx);
            assert!(
                app.error_banner.is_none(),
                "unexpected error: {:?}",
                app.error_banner
            );
            assert!(daw_dir.exists());

            // Verify live EngineStateSnapshot exported in the DAW bundle round-trips into DawPluginHost
            let state_bytes = std::fs::read(daw_dir.join("spectracraft-state.json"))
                .expect("read exported DAW engine state chunk");
            let mut plugin_host = spectracraft_mono::plugin_host::DawPluginHost::new(48_000, 512)
                .expect("init DAW plugin host");
            plugin_host
                .import_state_json(&state_bytes)
                .expect("import GPUI DAW bundle state into DawPluginHost");

            // Platform capability descriptor covers desktop GPUI + mobile Tauri matrix
            let caps = platform::current_capabilities();
            assert!(!caps.os.is_empty());
            assert_eq!(platform::supported_platform_matrix().len(), 5);
        });

        let _ = std::fs::remove_dir_all(&out_dir);
    }

    #[gpui::test]
    fn f09_f18_f20_stale_preset_rejected_scene_controls_and_producing_source_signature(
        cx: &mut TestAppContext,
    ) {
        let out_dir = std::env::temp_dir().join(format!(
            "spectracraft-gpui-f09-f18-f20-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&out_dir);
        let view = cx.new(SpectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            app.load_builtin_reference(cx);

            // F18 + R21: Bypassed Stages 3/4 keep post_dry_config_digest invariant; once Stage 3
            // is active, Source Y/Z and Mic Yaw/Pitch mutate StudioRig + post_dry_config_digest with Undo/Redo.
            let bypassed_digest = app.session.post_dry_config_digest();
            app.toggle_mic_stage(cx);
            assert!(app.session.mic_enabled);
            let before_pos = app.session.rig.source_pos_m();
            let before_digest = app.session.post_dry_config_digest();
            assert_ne!(before_digest, bypassed_digest);
            app.step_source_offset(1, 0.25, cx);
            app.step_source_offset(2, 0.20, cx);
            let after_pos = app.session.rig.source_pos_m();
            assert!((after_pos[1] - before_pos[1]).abs() > 0.05);
            assert!((after_pos[2] - before_pos[2]).abs() > 0.05);

            let pre_aim_tilt = app.session.rig.mics[app.session.rig.selected_mic].aim.tilt_x_deg;
            assert!(
                (pre_aim_tilt - 29.081657).abs() < 1e-2,
                "expected follow_source auto-aim pitch ~29.081657 deg after +0.20 m Z raise, got {pre_aim_tilt}"
            );
            let pre_aim_digest = app.session.post_dry_config_digest();
            assert_ne!(pre_aim_digest, before_digest);
            app.step_active_mic_aim(20.0, -10.0, cx);
            let mic0 = &app.session.rig.mics[app.session.rig.selected_mic];
            assert!(!mic0.aim.follow_source);
            assert!((mic0.aim.heading_z_deg - 20.0).abs() < 1e-3);
            assert!(
                (mic0.aim.tilt_x_deg - (pre_aim_tilt - 10.0)).abs() < 1e-3,
                "expected relative -10 deg pitch step from {pre_aim_tilt} -> {}, got {}",
                pre_aim_tilt - 10.0,
                mic0.aim.tilt_x_deg
            );
            assert_ne!(app.session.post_dry_config_digest(), pre_aim_digest);
            app.perform_undo(cx);
            assert!(app.session.rig.mics[app.session.rig.selected_mic].aim.follow_source);
            assert_eq!(app.session.post_dry_config_digest(), pre_aim_digest);
            app.toggle_mic_stage(cx);
            assert!(!app.session.mic_enabled);
            assert_eq!(app.session.post_dry_config_digest(), bypassed_digest);

            // F09: Stale preset completion after epoch or request_seq advance must be rejected.
            let mut preset_doc = app.session.build_preset_file();
            preset_doc.preamp_drive = 0.75;
            let stale_epoch = app.session.epoch();
            app.preset_request_seq = 2;
            assert!(
                !app.apply_preset_loaded_outcome(
                    PathBuf::from("stale_seq.json"),
                    stale_epoch,
                    1,
                    Ok(preset_doc.clone()),
                ),
                "older request_seq must be rejected"
            );
            assert!(app.session.preamp_drive.abs() < 1e-6);

            // Advance epoch via new source load; earlier epoch must also be rejected.
            app.load_builtin_reference(cx);
            assert!(
                !app.apply_preset_loaded_outcome(
                    PathBuf::from("stale_epoch.json"),
                    stale_epoch,
                    app.preset_request_seq,
                    Ok(preset_doc),
                ),
                "stale session_epoch after source replacement must be rejected"
            );
            assert!(app.session.preamp_drive.abs() < 1e-6);

            // F20: Render Stage 1 with source A, switch pending selector to B, export DAW bundle ->
            // receipt/manifest source_signature_note must record producing source A, not pending B.
            let producing_id = app.session.current_source_entry().id.clone();
            let spec = app.session.begin_dry_request().unwrap();
            let JobOutcome::DryReady {
                guard,
                performance,
                render_instructions,
                samples,
            } = execute_job(JobRequest::DryRegen {
                spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady");
            };
            app.session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();

            app.step_source_index(1, cx);
            let pending_id = app.session.current_source_entry().id.clone();
            assert_ne!(producing_id, pending_id);

            let daw_dir = out_dir.join("daw_f20");
            app.export_daw_bundle_to_dir(&daw_dir, cx);
            assert!(app.error_banner.is_none(), "err: {:?}", app.error_banner);
            let receipt_json = std::fs::read_to_string(daw_dir.join("interchange-receipt.json"))
                .expect("read interchange receipt");
            assert!(receipt_json.contains("\"original_audio_opened\": false"));
            let manifest_json = std::fs::read_to_string(daw_dir.join("daw-interchange.json"))
                .expect("read daw-interchange.json");
            assert!(
                manifest_json.contains(&format!("source_id={producing_id}")),
                "DAW signature note must record producing source {producing_id}, got: {manifest_json}"
            );
            assert!(
                !manifest_json.contains(&format!("source_id={pending_id}")),
                "DAW signature note must NOT record unrendered pending source {pending_id}"
            );
        });

        let _ = std::fs::remove_dir_all(&out_dir);
    }

    #[gpui::test]
    fn gpui_full_standalone_journey_import_generate_edit_undo_export_save_close_reopen_play(
        cx: &mut TestAppContext,
    ) {
        let work_dir = std::env::temp_dir().join(format!(
            "spectracraft-gpui-journey-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&work_dir);
        let src_dir = work_dir.join("external_input");
        let _ = std::fs::create_dir_all(&src_dir);
        let src_wav = src_dir.join("six_note_input.wav");
        let (raw_six, _) = qa::six_note();
        let six_samples: Vec<f32> = raw_six
            .into_iter()
            .take(48_000 * 3)
            .map(|s| f32::from(s) / 32768.0_f32)
            .collect();
        spectracraft_mono::write_wav(48_000, &six_samples, &src_wav).unwrap();
        let view = cx.new(SpectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            // 1. IMPORT: Load validated mono WAV into authoritative AppSession
            let src_id = app.session.allocate_artifact_id();
            let (src_art, src_name) = load_validated_wav_artifact(&src_wav, src_id).unwrap();
            let imported_src_sha = src_art.sha256.clone();
            app.session
                .load_source_artifact(src_wav.clone(), src_name, src_art);
            assert!(app.session.source.is_some());

            // 2. GENERATE: Run Stage 1 Dry Regeneration via shared execute_job
            let dry_spec = app.session.begin_dry_request().unwrap();
            let JobOutcome::DryReady {
                guard,
                performance,
                render_instructions,
                samples,
            } = execute_job(JobRequest::DryRegen {
                spec: dry_spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady");
            };
            let dry1 = app
                .session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();
            let dry1_sha = dry1.sha256.clone();
            let orig_ev_sha = app
                .session
                .evidence_sha256
                .clone()
                .expect("evidence_sha256 populated");

            // 3. EDIT (a): Unconditional Stage 1 note patch via DryRenderInstructions (A03, A09)
            let note = app
                .session
                .selected_note_summary()
                .expect("six-note reference must expose selectable notes");
            let patch_spec = app
                .session
                .begin_note_patch_dry_request(NoteEditPatch {
                    index: note.index,
                    level_scale: Some(0.80),
                    ..Default::default()
                })
                .unwrap();
            assert!(
                patch_spec.existing_evidence.is_some(),
                "note patch must synthesize strictly from source-free Performance packet"
            );
            let JobOutcome::DryReady {
                guard: pg,
                performance: pp,
                render_instructions: pri,
                samples: ps,
            } = execute_job(JobRequest::DryRegen {
                spec: patch_spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady from note patch");
            };
            let patched_dry = app
                .session
                .publish_dry_result_with_instructions(&pg, pp, pri, ps)
                .unwrap();
            assert_ne!(
                patched_dry.sha256, dry1_sha,
                "note level patch must audibly alter rendered dry WAV"
            );
            assert_eq!(
                app.session.evidence_sha256.as_deref(),
                Some(orig_ev_sha.as_str()),
                "immutable cue evidence SHA must never change on note patch (A03)"
            );
            // Undo note patch back to dry1 so we also verify Stage 2 surgical edit + undo
            app.perform_undo(cx);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry1_sha);

            // 3. EDIT (b): Stage 2 surgical region edit on Dry timeline (must measurably modify dry)
            app.session.selection = Some([0.25, 1.45]);
            app.set_region_action(RegionFixAction::ReduceNoise, cx);
            app.session.region_edit_draft.strength = 1.0;
            let reg_spec = app.session.begin_region_edit_request().unwrap();
            let JobOutcome::RegionEditReady {
                guard: rg,
                output: ro,
            } = execute_job(JobRequest::RegionEdit {
                spec: reg_spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected RegionEditReady");
            };
            let dry2 = app.session.publish_region_edit_result(&rg, ro).unwrap();
            let dry2_sha = dry2.sha256.clone();
            assert_ne!(
                dry2_sha, dry1_sha,
                "Stage 2 edit must produce distinct dry SHA"
            );

            // 4. UNDO & REDO: Restore dry1, then redo back to dry2 and complete SC-GOV-04 review
            app.perform_undo(cx);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry1_sha);
            app.perform_redo(cx);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry2_sha);
            for i in 0..5 {
                app.toggle_checklist_item(i, cx);
            }
            assert_eq!(
                app.session.dry_review_status(),
                spectracraft_mono::capture::DryReviewStatus::ApprovedByHuman
            );

            // 5. EXPORT: Atomic Dry WAV export via craft-atomic
            let exported_wav = work_dir.join("exported_dry.wav");
            let receipt = app
                .session
                .export_artifact_atomic(ExportTarget::Dry, &exported_wav)
                .unwrap();
            assert_eq!(receipt.artifact_sha256, dry2_sha);
            assert!(exported_wav.exists());

            // 6. SAVE: Full native project bundle (`SaveKind::FullSession`)
            let proj_dir = work_dir.join("saved_project.scproj");
            let save_spec = app.session.build_project_save_spec(&proj_dir).unwrap();
            let manifest_path = save_spec.write_atomic().unwrap();
            app.session.note_project_saved(&proj_dir);
            assert!(manifest_path.exists());

            // 7. CLOSE: Tear down active session cleanly
            app.close_current_session(cx);
            assert!(app.session.source.is_none());
            assert!(app.session.dry.is_none());
            assert!(app.session.performance.is_none());

            // 8. REOPEN: Decode & SHA-256 verify project bundle, then restore atomically
            let loaded = LoadedNativeProject::read_from_dir(&proj_dir).unwrap();
            let cur_epoch = app.session.epoch();
            app.preset_request_seq = 77;
            assert!(app.apply_project_loaded_outcome(proj_dir.clone(), cur_epoch, 77, Ok(loaded),));
            assert_eq!(
                app.session.source.as_ref().unwrap().sha256,
                imported_src_sha
            );
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry2_sha);
            assert_eq!(app.session.display.take, DisplayTake::Dry);
            assert_eq!(
                app.session.dry_review_status(),
                spectracraft_mono::capture::DryReviewStatus::ApprovedByHuman,
                "human review bound to exact dry SHA-256 must survive project save/close/reopen"
            );

            // 9. PLAY / TRANSPORT: Seek & verify active take artifact is wired to TransportController
            let active = app
                .session
                .active_display_artifact()
                .expect("reopened dry take ready for playback");
            app.transport.seek(0.125, active.duration_s());
            assert!((app.transport.position_secs(active.duration_s()) - 0.125).abs() < 1e-6);
            let _ = app.transport.toggle(Some(&active), app.session.selection);
            let _ = app.transport.stop();
        });

        let _ = std::fs::remove_dir_all(&work_dir);
    }

    #[gpui::test]
    fn a09_gpui_real_async_worker_and_utility_journey_with_same_folder_resave(
        cx: &mut TestAppContext,
    ) {
        let work_dir = std::env::temp_dir().join(format!(
            "spectracraft-gpui-a09-async-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let src_dir = work_dir.join("external_src");
        let _ = std::fs::create_dir_all(&src_dir);
        let src_wav = src_dir.join("editable_guitar.wav");
        let (raw_six, _) = qa::six_note();
        let six_samples: Vec<f32> = raw_six
            .into_iter()
            .take(48_000 * 3)
            .map(|s| f32::from(s) / 32768.0_f32)
            .collect();
        spectracraft_mono::write_wav(48_000, &six_samples, &src_wav).unwrap();
        let external_orig_bytes = std::fs::read(&src_wav).unwrap();

        let view = cx.new(SpectraCraftGpuiApp::new);

        let wait_until = |view: &gpui::Entity<SpectraCraftGpuiApp>,
                          cx: &mut TestAppContext,
                          pred: &dyn Fn(&SpectraCraftGpuiApp) -> bool,
                          label: &str| {
            let deadline = std::time::Instant::now() + Duration::from_secs(45);
            while std::time::Instant::now() < deadline {
                let done = view.update(cx, |app, cx| {
                    app.poll_worker_outcomes(cx);
                    if let Some(err) = &app.error_banner {
                        panic!("{label}: unexpected error_banner: {err}");
                    }
                    pred(app)
                });
                if done {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("timed out waiting for async GPUI step: {label}");
        };

        // 1. Real async WAV import via GpuiJobBridge worker thread
        view.update(cx, |app, cx| app.open_wav_path(src_wav.clone(), cx));
        wait_until(
            &view,
            cx,
            &|app| app.session.source.is_some(),
            "async open_wav_path",
        );

        // 2. Real async Stage 1 dry regeneration on worker thread
        view.update(cx, |app, cx| app.trigger_dry_regeneration(cx));
        wait_until(
            &view,
            cx,
            &|app| app.session.dry.is_some(),
            "async Stage 1 dry",
        );

        let (dry1_sha, ev1_sha) = view.update(cx, |app, _| {
            assert!(
                app.session.note_count() >= 2,
                "expected multiple detected notes"
            );
            (
                app.session.dry.as_ref().unwrap().sha256.clone(),
                app.session.evidence_sha256.clone().unwrap(),
            )
        });

        // 3. Real async note edit via UI handler (`scale_selected_note_level`)
        view.update(cx, |app, cx| app.scale_selected_note_level(0.75, cx));
        wait_until(
            &view,
            cx,
            &|app| {
                app.session
                    .dry
                    .as_ref()
                    .is_some_and(|d| d.sha256 != dry1_sha)
            },
            "async note patch dry",
        );
        let dry_note_sha = view.update(cx, |app, _| {
            assert_eq!(
                app.session.evidence_sha256.as_deref(),
                Some(ev1_sha.as_str()),
                "evidence SHA must remain immutable across async note edit"
            );
            app.session.dry.as_ref().unwrap().sha256.clone()
        });

        // 4. Real async Stage 2 region edit via UI handler (`trigger_region_edit`)
        view.update(cx, |app, cx| {
            app.session.selection = Some([0.30, 1.40]);
            app.set_region_action(RegionFixAction::ReduceNoise, cx);
            app.session.region_edit_draft.strength = 1.0;
            app.trigger_region_edit(cx);
        });
        wait_until(
            &view,
            cx,
            &|app| {
                app.session
                    .dry
                    .as_ref()
                    .is_some_and(|d| d.sha256 != dry_note_sha)
            },
            "async Stage 2 region edit",
        );
        let dry_reg_sha = view.update(cx, |app, cx| {
            let s = app.session.dry.as_ref().unwrap().sha256.clone();
            // Undo back to note-patched dry, then redo back to region-edited dry
            app.perform_undo(cx);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_note_sha);
            app.perform_redo(cx);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, s);
            s
        });

        // 5. Real async project save via utility thread (`save_project_to_dir`)
        let proj_dir = work_dir.join("async_project.scproj");
        view.update(cx, |app, cx| app.save_project_to_dir(proj_dir.clone(), cx));
        wait_until(
            &view,
            cx,
            &|app| {
                app.bridge.in_flight_count() == 0
                    && app.session.project_bundle_dir.as_deref() == Some(proj_dir.as_path())
            },
            "async initial project save",
        );

        // 6. Close session & real async project reopen via utility thread (`open_project_from_dir`)
        view.update(cx, |app, cx| {
            app.close_current_session(cx);
            assert!(app.session.source.is_none());
            app.open_project_from_dir(proj_dir.clone(), cx);
        });
        wait_until(
            &view,
            cx,
            &|app| app.session.dry.is_some() && app.bridge.in_flight_count() == 0,
            "async project reopen",
        );

        // 7. Edit reopened project & perform SAME-FOLDER resave (`A02` regression guard!)
        view.update(cx, |app, cx| {
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_reg_sha);
            app.scale_selected_note_level(1.20, cx);
        });
        wait_until(
            &view,
            cx,
            &|app| {
                app.session
                    .dry
                    .as_ref()
                    .is_some_and(|d| d.sha256 != dry_reg_sha)
            },
            "post-reopen note edit",
        );
        let post_reopen_dry_sha = view.update(cx, |app, _| {
            app.session.dry.as_ref().unwrap().sha256.clone()
        });

        view.update(cx, |app, cx| {
            app.status_line.clear();
            app.save_project_to_dir(proj_dir.clone(), cx);
        });
        wait_until(
            &view,
            cx,
            &|app| {
                app.bridge.in_flight_count() == 0
                    && app.status_line.starts_with("Saved native project bundle")
            },
            "async same-folder project resave",
        );

        // Reopen resaved bundle synchronously to confirm updated dry SHA persisted cleanly,
        // and confirm overwriting external original WAV is STILL strictly rejected!
        let reloaded = LoadedNativeProject::read_from_dir(&proj_dir).unwrap();
        assert_eq!(
            reloaded.manifest.preset.dry_sha256.as_deref(),
            Some(post_reopen_dry_sha.as_str())
        );

        view.update(cx, |app, _| {
            assert!(
                app.session
                    .export_artifact_atomic(ExportTarget::Dry, &src_wav)
                    .is_err(),
                "overwriting external original source WAV must remain blocked after project reopen & resave"
            );
            let active = app.session.active_display_artifact().unwrap();
            app.transport.seek(0.25, active.duration_s());
            assert!((app.transport.position_secs(active.duration_s()) - 0.25).abs() < 1e-6);
            let _ = app.transport.toggle(Some(&active), app.session.selection);
            let _ = app.transport.stop();
        });
        assert_eq!(
            std::fs::read(&src_wav).unwrap(),
            external_orig_bytes,
            "external original source WAV must remain byte-for-byte untouched"
        );

        let _ = std::fs::remove_dir_all(&work_dir);
    }

    #[gpui::test]
    fn gpui_cascading_navigation_compare_view_and_reversible_note_refinement(
        cx: &mut TestAppContext,
    ) {
        let view = cx.new(SpectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            // 1. Cascading Category -> Family -> Source navigation
            assert_eq!(
                app.session.current_source_entry().category,
                SourceCategory::Unknown
            );
            app.select_source_category(SourceCategory::Instrument, cx);
            assert_eq!(
                app.session.current_source_entry().category,
                SourceCategory::Instrument
            );
            let first_family = app.session.current_source_entry().family.clone();
            app.step_source_family(1, cx);
            let second_family = app.session.current_source_entry().family.clone();
            assert_ne!(first_family, second_family);
            let first_in_family = app.session.selected_source_idx;
            app.step_source_within_family(1, cx);
            assert_eq!(app.session.current_source_entry().family, second_family);
            let _ = first_in_family;

            app.select_source_category(SourceCategory::Human, cx);
            assert_eq!(
                app.session.current_source_entry().category,
                SourceCategory::Human
            );

            // Load built-in guitar reference and run Stage 1 dry regeneration
            let guitar_idx = app
                .session
                .sources
                .iter()
                .position(|s| {
                    s.id == "strings___plucked_&_fretted_electric_guitar__clean_1x12_open_back_combo_"
                })
                .unwrap();
            app.session.set_source_index(guitar_idx);
            app.load_builtin_reference(cx);
            let spec = app.session.begin_dry_request().unwrap();
            let JobOutcome::DryReady {
                guard,
                performance,
                render_instructions,
                samples,
            } = execute_job(JobRequest::DryRegen {
                spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady");
            };
            let dry_base = app
                .session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();
            let ev_sha = app.session.evidence_sha256.clone().unwrap();

            // 2. Simultaneous Original+Dry comparison & Overview toggles are strictly display-only
            let epoch_before = app.session.epoch();
            app.toggle_compare_original_and_dry(cx);
            assert!(app.session.display.compare_original_and_dry);
            app.toggle_overview_bar(cx);
            assert!(!app.session.display.show_overview_bar);
            assert_eq!(app.session.epoch(), epoch_before);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_base.sha256);

            // 3. Select note region + compose reversible pitch/damping/mute refinements
            app.select_note_region(cx);
            assert!(app.session.selection.is_some());
            let (_, mut patch) = app.current_selected_note_patch_base().unwrap();
            patch.pitch_offset_cents = Some(50.0);
            patch.damping_scale = Some(1.25);
            let pspec = app.session.begin_note_patch_dry_request(patch).unwrap();
            let JobOutcome::DryReady {
                guard: g2,
                performance: p2,
                render_instructions: i2,
                samples: s2,
            } = execute_job(JobRequest::DryRegen {
                spec: pspec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady");
            };
            let dry_refined = app
                .session
                .publish_dry_result_with_instructions(&g2, p2, i2, s2)
                .unwrap();
            assert_ne!(dry_refined.sha256, dry_base.sha256);
            assert_eq!(
                app.session.evidence_sha256.as_deref(),
                Some(ev_sha.as_str())
            );
            assert_eq!(app.session.active_refinement_count(), 1);

            // Reset all refinements restores exact unrefined Stage 1 dry SHA while preserving Undo
            let rspec = app
                .session
                .begin_reset_all_refinements_dry_request()
                .unwrap();
            let JobOutcome::DryReady {
                guard: g3,
                performance: p3,
                render_instructions: i3,
                samples: s3,
            } = execute_job(JobRequest::DryRegen {
                spec: rspec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady");
            };
            let dry_reset = app
                .session
                .publish_dry_result_with_instructions(&g3, p3, i3, s3)
                .unwrap();
            assert_eq!(dry_reset.sha256, dry_base.sha256);
            assert_eq!(app.session.active_refinement_count(), 0);
            assert_eq!(
                app.session.evidence_sha256.as_deref(),
                Some(ev_sha.as_str())
            );
        });
    }

    #[gpui::test]
    fn gpui_priority6_import_inspection_spectral_modes_and_cursor_readout_display_isolation(
        cx: &mut TestAppContext,
    ) {
        let wav = temp_wav("gpui_p6_inspect", 440.0);
        let view = cx.new(SpectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            let id = app.session.allocate_artifact_id();
            let (art, name, inspection) =
                spectracraft_mono::app_session::load_validated_wav_artifact_with_inspection(
                    &wav, id,
                )
                .unwrap();
            assert_eq!(inspection.original_channels, 1);
            assert_eq!(inspection.sample_rate, 48_000);
            assert!(inspection.peak_dbfs.is_finite() && inspection.rms_dbfs.is_finite());
            assert!(!inspection.character_hint.is_empty());
            assert!(!inspection.uncertainty_note.is_empty());

            app.session.load_source_artifact_with_inspection(
                wav.clone(),
                name,
                art,
                Some(inspection),
            );
            assert!(app.session.import_inspection.is_some());

            let spec = app.session.begin_dry_request().unwrap();
            let JobOutcome::DryReady {
                guard,
                performance,
                render_instructions,
                samples,
            } = execute_job(JobRequest::DryRegen {
                spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady");
            };
            let dry = app
                .session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();
            let dry_sha = dry.sha256.clone();
            let epoch = app.session.epoch();

            // Spectral blend, Mel/Lin/Log scale, floor dB, and ceiling Hz (> Nyquist) are strictly display-only
            app.set_wave_spec_blend(0.25, cx);
            assert!((app.session.display.wave_spec_blend - 0.25).abs() < 1e-5);
            app.set_frequency_scale(FrequencyScale::Mel, cx);
            assert_eq!(app.session.display.scale, FrequencyScale::Mel);
            app.step_spectrum_floor_db(-10.0, cx);
            assert!((app.session.display.spectrum_floor_db - (-100.0)).abs() < 1e-5);
            while app.session.display.display_max_hz < 40_000.0 {
                app.cycle_display_max_hz(cx);
            }
            assert!((app.session.display.display_max_hz - 48_000.0).abs() < 1e-3);

            // Cursor inspection below Nyquist vs above 24 kHz Nyquist
            app.inspect_cursor_at_time_and_y_frac(0.10, Some(0.75));
            let below = app
                .cursor_readout
                .clone()
                .expect("cursor readout below Nyquist");
            assert!(!below.above_nyquist);
            assert!(below.note_name.is_some());

            app.inspect_cursor_at_time_and_y_frac(0.10, Some(0.02));
            let above = app
                .cursor_readout
                .clone()
                .expect("cursor readout above Nyquist");
            assert!(above.above_nyquist);

            // Display isolation invariant (V08) & persisted settings round-trip
            assert_eq!(app.session.epoch(), epoch);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_sha);
            let reloaded = settings_store::load_settings(app.settings_dir.as_deref());
            assert_eq!(reloaded.settings.workspace.frequency_scale, "mel");
            assert!((reloaded.settings.workspace.wave_spec_blend - 0.25).abs() < 1e-5);
            assert!((reloaded.settings.workspace.spectrum_floor_db - (-100.0)).abs() < 1e-5);
        });

        let _ = std::fs::remove_dir_all(wav.parent().unwrap());
    }

    #[gpui::test]
    fn gpui_priority6_transactional_preview_apply_cancel_and_preset_folder(
        cx: &mut TestAppContext,
    ) {
        let view = cx.new(SpectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            app.load_builtin_reference(cx);
            let spec = app.session.begin_dry_request().unwrap();
            let JobOutcome::DryReady {
                guard,
                performance,
                render_instructions,
                samples,
            } = execute_job(JobRequest::DryRegen {
                spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady");
            };
            let dry_a0 = app
                .session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();
            let dry_a0_sha = dry_a0.sha256.clone();
            let ev_sha = app.session.evidence_sha256.clone().unwrap();
            let undo_before = app.session.history.past_len();

            // Configure A1 + bounded interpretation + Gentle Note Consistency + Seed in draft & save PresetFolder preset
            app.set_draft_pitch_placement(PitchPlacementMode::On, cx);
            app.step_draft_placement_confidence(-0.10, cx);
            app.step_draft_placement_max_cents(10.0, cx);
            app.step_draft_placement_preserve_bend_cents(15.0, cx);
            app.set_draft_note_consistency(true, cx);
            app.step_reconstruct_seed(3, cx);
            app.save_named_reconstruct_preset("vocal-a1-gentle", cx);
            assert!(
                app.saved_reconstruct_presets
                    .iter()
                    .any(|n| n.eq_ignore_ascii_case("vocal-a1-gentle"))
            );

            // Cancel draft reverts uncommitted edits cleanly; loading PresetFolder preset restores them
            app.cancel_candidate_preview_action(cx);
            assert_eq!(
                app.session.reconstruct_draft_voicing.pitch_placement_mode,
                PitchPlacementMode::Off
            );
            app.load_selected_reconstruct_preset(cx);
            assert_eq!(
                app.session.reconstruct_draft_voicing.pitch_placement_mode,
                PitchPlacementMode::On
            );
            assert!(
                app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_enabled
            );
            assert_eq!(app.session.reconstruct_draft_seed, 4);

            // Render uncommitted Candidate Preview: committed Dry & Undo history MUST remain untouched
            let prev_spec = app.session.begin_candidate_preview_request().unwrap();
            let JobOutcome::CandidatePreviewReady {
                guard: pg,
                performance: pp,
                render_instructions: pri,
                samples: ps,
            } = execute_job(JobRequest::CandidateDryPreview {
                spec: prev_spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected CandidatePreviewReady");
            };
            let prev_art = app
                .session
                .publish_candidate_preview_result(&pg, pp, pri, ps)
                .unwrap();
            let prev_sha = prev_art.sha256.clone();
            assert_ne!(prev_sha, dry_a0_sha);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_a0_sha);
            assert_eq!(app.session.history.past_len(), undo_before);
            assert_eq!(
                app.session.evidence_sha256.as_deref(),
                Some(ev_sha.as_str())
            );

            // Cancel discards preview without touching committed Dry
            app.cancel_candidate_preview_action(cx);
            assert!(app.session.candidate_preview.is_none());
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_a0_sha);

            // Re-load preset, preview again, and Apply atomically to Stage 1 Dry
            app.load_selected_reconstruct_preset(cx);
            let prev_spec2 = app.session.begin_candidate_preview_request().unwrap();
            let JobOutcome::CandidatePreviewReady {
                guard: pg2,
                performance: pp2,
                render_instructions: pri2,
                samples: ps2,
            } = execute_job(JobRequest::CandidateDryPreview {
                spec: prev_spec2,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected CandidatePreviewReady");
            };
            let _ = app
                .session
                .publish_candidate_preview_result(&pg2, pp2, pri2, ps2)
                .unwrap();
            app.apply_candidate_preview_action(cx);
            assert!(app.session.candidate_preview.is_none());
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, prev_sha);
            assert_eq!(
                app.session.voicing.pitch_placement_mode,
                PitchPlacementMode::On
            );
            assert_eq!(app.session.history.past_len(), undo_before + 1);

            // Undo restores committed A0 Dry
            app.perform_undo(cx);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_a0_sha);
            assert_eq!(
                app.session.voicing.pitch_placement_mode,
                PitchPlacementMode::Off
            );
        });
    }

    #[gpui::test]
    fn gpui_priority6_explicit_targets_chord_editing_audition_and_cascading_menus(
        cx: &mut TestAppContext,
    ) {
        let dir = std::env::temp_dir().join(format!(
            "spectracraft-gpui-p6-chord-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let chord_wav = dir.join("dyad_chord.wav");
        let rate = 48_000_u32;
        // Synthesize a clean plucked dyad (220 Hz A3 + 330 Hz E4) followed by a solo note (293.66 Hz D4)
        let samples: Vec<f32> = (0..(rate as usize * 2))
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                if t < 1.0 {
                    let env = (t / 0.008).min(1.0) * (-2.2 * t).exp();
                    let a3 = (TAU * 220.0 * t).sin() + 0.35 * (TAU * 440.0 * t).sin();
                    let e4 = (TAU * 329.63 * t).sin() + 0.30 * (TAU * 659.26 * t).sin();
                    (0.32 * env * (a3 + e4)) as f32
                } else {
                    let u = t - 1.0;
                    let env = (u / 0.008).min(1.0) * (-2.5 * u).exp();
                    (0.45 * env * (TAU * 293.66 * u).sin()) as f32
                }
            })
            .collect();
        spectracraft_mono::write_wav(rate, &samples, &chord_wav).unwrap();

        let view = cx.new(SpectraCraftGpuiApp::new);
        view.update(cx, |app, cx| {
            // Select plucked guitar profile so polyphonic chord note extraction is active
            let guitar_idx = app
                .session
                .sources
                .iter()
                .position(|s| {
                    s.id == "strings___plucked_&_fretted_electric_guitar__clean_1x12_open_back_combo_"
                })
                .unwrap();
            app.session.set_source_index(guitar_idx);

            let id = app.session.allocate_artifact_id();
            let (art, name) = load_validated_wav_artifact(&chord_wav, id).unwrap();
            app.session.load_source_artifact(chord_wav.clone(), name, art);

            let spec = app.session.begin_dry_request().unwrap();
            let JobOutcome::DryReady {
                guard,
                performance,
                render_instructions,
                samples,
            } = execute_job(JobRequest::DryRegen {
                spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady");
            };
            let dry0 = app
                .session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();
            let dry0_sha = dry0.sha256.clone();
            let ev_sha = app.session.evidence_sha256.clone().unwrap();

            // Select a chord note if multi-note dyad was detected, and test simultaneous chord patch
            let summaries = app.session.active_note_summaries();
            assert!(!summaries.is_empty());
            if let Some(chord_note) = summaries.iter().find(|n| n.chord_member_indices.len() > 1) {
                app.session.selected_note_idx = chord_note.index;
                let patches = app
                    .build_selected_chord_patches(|note, patch| {
                        let midi = (69.0 + 12.0 * (note.median_hz / 440.0).log2()).round() as u8;
                        patch.target_midi = Some(midi);
                    })
                    .expect("chord patches built");
                assert!(patches.len() >= 2);
                let cspec = app.session.begin_chord_patch_dry_request(patches).unwrap();
                let JobOutcome::DryReady {
                    guard: cg,
                    performance: cp,
                    render_instructions: cri,
                    samples: cs,
                } = execute_job(JobRequest::DryRegen {
                    spec: cspec,
                    cancel: CancellationToken::new(),
                })
                .unwrap()
                else {
                    panic!("expected DryReady after chord patch");
                };
                let dry_chord = app
                    .session
                    .publish_dry_result_with_instructions(&cg, cp, cri, cs)
                    .unwrap();
                assert_ne!(dry_chord.sha256, dry0_sha);
                assert_eq!(
                    app.session.evidence_sha256.as_deref(),
                    Some(ev_sha.as_str())
                );
            }

            // Explicit Hz target & Clear Target on selected note
            let (_, mut hz_patch) = app.current_selected_note_patch_base().unwrap();
            hz_patch.target_hz = Some(445.0);
            hz_patch.target_midi = None;
            let hspec = app.session.begin_note_patch_dry_request(hz_patch).unwrap();
            let JobOutcome::DryReady {
                guard: hg,
                performance: hp,
                render_instructions: hri,
                samples: hs,
            } = execute_job(JobRequest::DryRegen {
                spec: hspec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady after explicit target_hz");
            };
            let dry_hz = app
                .session
                .publish_dry_result_with_instructions(&hg, hp, hri, hs)
                .unwrap();
            assert_eq!(
                app.session
                    .selected_note_summary()
                    .and_then(|n| n.target_hz),
                Some(445.0)
            );
            assert_ne!(dry_hz.sha256, dry0_sha);

            // Note & Region audition preserve full-take transport cursor
            let dur = app.session.active_display_artifact().unwrap().duration_s();
            app.transport.seek(0.42, dur);
            app.audition_selected_note_on(DisplayTake::Original, cx);
            if app.transport.is_playing() {
                let _ = app.transport.stop();
            }
            assert!((app.transport.cursor_secs() - 0.42).abs() < 1e-6);
            assert!(app.transport.last_audition_request().is_some());

            app.session.selection = Some([0.20, 0.70]);
            app.audition_selected_region(cx);
            if app.transport.is_playing() {
                let _ = app.transport.stop();
            }
            assert!((app.transport.cursor_secs() - 0.42).abs() < 1e-6);
            let (_, req_span) = app.transport.last_audition_request().unwrap();
            assert!((req_span[0] - 0.20).abs() < 1e-6 && (req_span[1] - 0.70).abs() < 1e-6);

            // Cascading menus toggle and close cleanly
            app.toggle_menu(WorkspaceMenu::Reconstruct, cx);
            assert_eq!(app.open_menu, Some(WorkspaceMenu::Reconstruct));
            app.toggle_menu(WorkspaceMenu::NoteChord, cx);
            assert_eq!(app.open_menu, Some(WorkspaceMenu::NoteChord));
            app.close_menu(cx);
            assert!(app.open_menu.is_none());

            // Display-only color map, resolution, piano-roll overlay & 250 Hz low-freq zoom never touch evidence/audio hashes
            let dry_sha_now = app.session.dry.as_ref().unwrap().sha256.clone();
            let ev_sha_now = app.session.evidence_sha256.clone();
            let instr_sha_now = app.session.render_instructions_sha256_short();
            app.cycle_color_map(cx);
            app.cycle_spectrogram_resolution(cx);
            app.toggle_piano_roll_overlay(cx);
            for _ in 0..9 {
                app.cycle_display_max_hz(cx);
            }
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_sha_now);
            assert_eq!(app.session.evidence_sha256, ev_sha_now);
            assert_eq!(
                app.session.render_instructions_sha256_short(),
                instr_sha_now
            );

            // PresetFolder delete removes saved preset without mutating accepted audio
            app.delete_selected_reconstruct_preset(cx);
            assert!(app.saved_reconstruct_presets.is_empty());
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_sha_now);
        });

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui::test]
    fn gpui_checkpoint9_chromatic_consistency_and_initial_50pct_strength_reconciliation(
        cx: &mut gpui::TestAppContext,
    ) {
        let dir = std::env::temp_dir().join(format!(
            "spectracraft-gpui-c9-chrom-50pct-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let view = cx.new(|cx| SpectraCraftGpuiApp::new_with_settings_dir(Some(dir.clone()), cx));
        view.update(cx, |app, cx| {
            // Serialized backward-compatible default starts OFF at 0.35 (35%), A0 default
            assert_eq!(
                app.session.reconstruct_draft_voicing.pitch_placement_mode,
                PitchPlacementMode::Off
            );
            assert!(
                !app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_enabled
            );
            assert!(
                (app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_strength
                    - 0.35)
                    .abs()
                    < 1e-6
            );

            // Interactive enablement initializes untouched 0.35 strength to spec 0.50 (50%)
            app.set_draft_note_consistency(true, cx);
            assert!(
                app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_enabled
            );
            assert!(
                (app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_strength
                    - PitchInterpretationConfig::INITIAL_SPEC_CONSISTENCY_STRENGTH)
                    .abs()
                    < 1e-6
            );

            // Cycling reaches Auto -> ManualScale -> Chromatic -> Auto cleanly
            assert_eq!(
                app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_mode,
                NoteConsistencyTargetMode::Auto
            );
            app.cycle_draft_consistency_mode(cx);
            assert_eq!(
                app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_mode,
                NoteConsistencyTargetMode::ManualScale
            );
            app.cycle_draft_consistency_mode(cx);
            assert_eq!(
                app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_mode,
                NoteConsistencyTargetMode::Chromatic
            );
            app.cycle_draft_consistency_mode(cx);
            assert_eq!(
                app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_mode,
                NoteConsistencyTargetMode::Auto
            );
            app.set_draft_consistency_mode(NoteConsistencyTargetMode::Chromatic, cx);
            assert_eq!(
                app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_mode
                    .short_label(),
                "Chrom"
            );

            // Priority 13: Stepping explicitly to 35% (0.35) and toggling OFF -> ON must preserve 35%!
            app.step_draft_consistency_strength(-0.15, cx);
            assert!(
                (app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_strength
                    - 0.35)
                    .abs()
                    < 1e-6
            );
            app.set_draft_note_consistency(false, cx);
            app.set_draft_note_consistency(true, cx);
            assert!(
                (app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_strength
                    - 0.35)
                    .abs()
                    < 1e-6,
                "explicit 35% consistency strength was overwritten on OFF->ON re-toggle"
            );
        });

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui::test]
    fn gpui_checkpoint9_rendered_pitch_lineage_binds_to_measured_audio_sha() {
        use crate::inspector::format_note_pitch_lineage;
        use spectracraft_mono::metrics::compute_artifact_measurement;
        use spectracraft_mono::reperform::NoteSummaryReport;

        let mut note = NoteSummaryReport {
            index: 0,
            string_id: Some(0),
            start: 0.10,
            end: 0.90,
            duration_s: 0.80,
            median_hz: 436.0,
            min_hz: 435.0,
            max_hz: 437.0,
            peak_level: 0.35,
            re_picks: Vec::new(),
            frames: 80,
            uncertain_overlap_count: 0,
            level_scale: 1.0,
            pitch_offset_cents: 0.0,
            target_midi: Some(69),
            target_hz: None,
            pitch_center_blend: 1.0,
            damping_scale: 1.0,
            muted: false,
            auto_placement_cents: 15.8,
            consistency_shift_cents: 0.0,
            interpretation_skip_reason: None,
            chord_member_indices: vec![0],
        };

        // 1. Before rendered measurement is available (or SHA mismatches), never claim Req as Rend
        let unmeasured = format_note_pitch_lineage(&note, 440.0, Some("sha-a"), 0.0, None);
        assert!(unmeasured.contains("Meas 436.0Hz"));
        assert!(unmeasured.contains("Neutral 436.0Hz"));
        assert!(unmeasured.contains("Req 440.0Hz"));
        assert!(unmeasured.contains("Rendered pitch: NOT MEASURED"));

        // 2. With a real rendered waveform matching SHA-256, report actual measured Hz
        let rate = 44_100_u32;
        let samples: Vec<f32> = (0..rate as usize)
            .map(|i| {
                (0.35 * (std::f64::consts::TAU * 440.0 * i as f64 / f64::from(rate)).sin()) as f32
            })
            .collect();
        let meas = compute_artifact_measurement(7, "sha-a".to_owned(), &samples, 1, rate).unwrap();
        let measured_wrong_sha =
            format_note_pitch_lineage(&note, 440.0, Some("sha-stale"), 0.0, Some(&meas));
        assert!(measured_wrong_sha.contains("Rendered pitch: NOT MEASURED"));

        let measured_ok = format_note_pitch_lineage(&note, 440.0, Some("sha-a"), 0.0, Some(&meas));
        assert!(
            measured_ok.contains("Rendered pitch: 440."),
            "expected measured ~440 Hz in lineage, got: {measured_ok}"
        );

        // 3. Simultaneous polyphonic chord group reports AMBIGUOUS (poly) rather than false single-note Rend
        note.chord_member_indices = vec![0, 1, 2];
        let poly_line = format_note_pitch_lineage(&note, 440.0, Some("sha-a"), 0.0, Some(&meas));
        assert!(poly_line.contains("Rendered pitch: AMBIGUOUS (poly) · Chord (3)"));
    }
}
