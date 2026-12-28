// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Top-level native GPUI desktop workstation hub for VectraCraft.
//!
//! Coordinates:
//! - `AppSession` (authoritative framework-neutral state, provenance, Undo/Redo, export guards)
//! - `GpuiJobBridge` (bounded background worker pool + LRU spectrogram tile cache)
//! - `TransportController` (`rodio` authoritative playback clock)
//! - `audio_canvas` (cached GPU `RenderImage` spectrogram + peaks + playhead/selection)
//! - `inspector` (five-stage pipeline controls, `SC-GOV-04` review gate, atomic export)
//! - `settings_store` (`craft-settings` workspace preference persistence)

#![forbid(unsafe_code)]

use crate::audio_canvas::{
    AudioCanvasData, TileTextureCache, audio_canvas_element, canvas_point_to_time_and_spec_y,
    compute_canvas_lane_rects, hit_test_bezier_pitch_handle, hit_test_bezier_pitch_knot,
    hit_test_vector_pin_badge, lane_y_frac_top_to_thread_hz, pointer_x_to_spectrogram_time_secs,
    pointer_y_to_spectrogram_hz, x_to_time_secs,
};
use crate::bridge::{BridgeShutdownHandle, GpuiJobBridge, TileViewportRequest, UtilityOutcome};
use crate::help_about::{HelpAboutTab, render_help_about_modal};
pub use crate::inspector::artcraft_slider_row;
use crate::inspector::render_inspector;
pub(crate) use crate::inspector::{
    action_btn as inspector_action_btn, section_card as inspector_section_card,
};
pub(crate) use crate::inspector_pro_spokes::{
    render_export_card, render_hdr_solid_and_book_prior_card, render_measurement_card,
    render_stage345_card, render_tone_and_body_studio_card, render_vector_sonority_audit_card,
    render_vector_touchup_card,
};
pub(crate) use crate::inspector_stage1_and_review_spokes::{
    render_review_card, render_stage1_card,
};
use crate::theme;
use crate::transport::{LiveStemStreamBundle, TransportController};
pub use crate::volume_v_intent_spokes::render_right_volume_v_inspector_card;
pub use crate::workstation_panels::{
    ActiveWorkstationModal, ExportContainerChoice, WorkstationHubState,
    render_phase4_inspector_cards,
};
use crate::workstation_panels::{
    render_active_workstation_modal, render_center_two_take_ab_strip,
    render_left_zero_handle_library_card, render_zero_copy_toolbar_pill,
};
use gpui::{
    App, Bounds, Context, FocusHandle, Focusable, FontWeight, IntoElement, KeyBinding, Pixels,
    SharedString, actions, div, prelude::*, px,
};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vectracraft_mono::app_jobs::JobOutcome;
use vectracraft_mono::app_session::{
    AppSession, AudioArtifact, AudioOrigin, DisplayTake, ExportTarget, LoadedNativeProject,
    SessionPresetFile, compute_import_inspection,
};
use vectracraft_mono::daw_bridge::{
    self, EditorTarget, ExportBitDepth, InterchangeExportRequest, StemTrack,
};
use vectracraft_mono::pipeline;
use vectracraft_mono::platform;
use vectracraft_mono::qa;
use vectracraft_mono::reperform::PitchPlacementMode;
use vectracraft_mono::report_export;
use vectracraft_mono::settings_store::{self, VectraCraftSettings};
use vectracraft_mono::technical_report;
use vectracraft_mono::visualization::{
    CursorMeasurementReadout, FrequencyScale, Peaks, SpectrogramColorMap, SpectrogramResolution,
};

/// Returns up to `max_chars` Unicode scalar values from `sha` without ever panicking on
/// short strings or multi-byte UTF-8 boundaries.
pub(crate) fn short_sha_prefix(sha: &str, max_chars: usize) -> String {
    sha.chars().take(max_chars).collect()
}

/// Clamps `v` into `[lo, hi]`, substituting `fallback` whenever `v` is non-finite (`NaN`/`±Inf`).
pub(crate) fn sanitize_clamped_f32(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    let (lo_s, hi_s) = if lo <= hi { (lo, hi) } else { (hi, lo) };
    if v.is_finite() {
        v.clamp(lo_s, hi_s)
    } else {
        fallback.clamp(lo_s, hi_s)
    }
}

/// Clamps `v` into `[lo, hi]`, substituting `fallback` whenever `v` is non-finite (`NaN`/`±Inf`).
pub(crate) fn sanitize_clamped_f64(v: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    let (lo_s, hi_s) = if lo <= hi { (lo, hi) } else { (hi, lo) };
    if v.is_finite() {
        v.clamp(lo_s, hi_s)
    } else {
        fallback.clamp(lo_s, hi_s)
    }
}

/// Wraps `cur + delta` modulo `len` using `i128` arithmetic so extreme deltas (`isize::MAX`/`MIN`)
/// never trigger signed overflow panics.
pub(crate) fn safe_wrap_index(cur: usize, delta: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let sum = (cur as i128) + i128::from(delta);
    sum.rem_euclid(len as i128) as usize
}

/// Converts a timeline `[v0, v1]` second span into bounded `[frame_start, frame_end]` indices
/// within `0..=available_frames`, guarding non-finite/inverted spans and clamping `sample_rate`
/// into the `8 kHz..=384 kHz` studio envelope.
pub(crate) fn view_range_to_frame_bounds(
    view_range: [f64; 2],
    sample_rate: u32,
    available_frames: usize,
) -> (usize, usize) {
    if available_frames == 0 {
        return (0, 0);
    }
    let sr = f64::from(sample_rate.clamp(8_000, 384_000));
    let [a, b] = view_range;
    if !a.is_finite() || !b.is_finite() {
        return (0, available_frames);
    }
    let (lo_s, hi_s) = if a <= b { (a, b) } else { (b, a) };
    let f0_f = (lo_s.max(0.0) * sr).floor();
    let f1_f = (hi_s.max(0.0) * sr).ceil();
    let f0 = if f0_f.is_finite() && f0_f > 0.0 {
        ((f0_f.min(available_frames as f64)) as usize).min(available_frames)
    } else {
        0
    };
    let f1 = if f1_f.is_finite() && f1_f > 0.0 {
        ((f1_f.min(available_frames as f64)) as usize).min(available_frames)
    } else {
        0
    }
    .clamp(f0, available_frames);
    (f0, f1)
}

actions!(
    vectracraft_gpui,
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
        KeyBinding::new("space", PlayPause, Some("VectraCraftWorkspace")),
        KeyBinding::new("escape", StopTransport, Some("VectraCraftWorkspace")),
        KeyBinding::new("f1", OpenHelpModal, Some("VectraCraftWorkspace")),
        KeyBinding::new("?", OpenShortcutOverlay, Some("VectraCraftWorkspace")),
        KeyBinding::new("cmd-k", OpenShortcutOverlay, Some("VectraCraftWorkspace")),
        KeyBinding::new("ctrl-k", OpenShortcutOverlay, Some("VectraCraftWorkspace")),
        KeyBinding::new("b", ToggleLoudnessBypass, Some("VectraCraftWorkspace")),
        KeyBinding::new("cmd-,", OpenPreferencesModal, Some("VectraCraftWorkspace")),
        KeyBinding::new("ctrl-,", OpenPreferencesModal, Some("VectraCraftWorkspace")),
        KeyBinding::new("ctrl-z", UndoEdit, Some("VectraCraftWorkspace")),
        KeyBinding::new("cmd-z", UndoEdit, Some("VectraCraftWorkspace")),
        KeyBinding::new("ctrl-shift-z", RedoEdit, Some("VectraCraftWorkspace")),
        KeyBinding::new("cmd-shift-z", RedoEdit, Some("VectraCraftWorkspace")),
        KeyBinding::new("ctrl-q", QuitApp, Some("VectraCraftWorkspace")),
        KeyBinding::new("cmd-q", QuitApp, Some("VectraCraftWorkspace")),
        KeyBinding::new("=", ZoomIn, Some("VectraCraftWorkspace")),
        KeyBinding::new("-", ZoomOut, Some("VectraCraftWorkspace")),
        KeyBinding::new("0", FitView, Some("VectraCraftWorkspace")),
        KeyBinding::new("1", SelectOriginalTake, Some("VectraCraftWorkspace")),
        KeyBinding::new("2", SelectDryTake, Some("VectraCraftWorkspace")),
        KeyBinding::new("3", SelectCaptureTake, Some("VectraCraftWorkspace")),
        KeyBinding::new("4", SelectPreviewTake, Some("VectraCraftWorkspace")),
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
pub struct VectraCraftGpuiApp {
    pub session: AppSession,
    pub bridge: GpuiJobBridge,
    pub transport: TransportController,
    pub texture_cache: TileTextureCache,
    pub settings: VectraCraftSettings,
    pub settings_dir: Option<PathBuf>,
    pub hub: WorkstationHubState,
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

impl Focusable for VectraCraftGpuiApp {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl VectraCraftGpuiApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        #[cfg(test)]
        {
            static TEST_SETTINGS_SEQ: std::sync::atomic::AtomicU64 =
                std::sync::atomic::AtomicU64::new(1);
            let seq = TEST_SETTINGS_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "vectracraft-gpui-settings-{}-{seq}",
                std::process::id()
            ));
            let _ = std::fs::create_dir_all(&dir);
            let mut seeded = VectraCraftSettings::default();
            seeded.record_affirmative_eula_assent("gpui_test_fixture");
            let _ = settings_store::save_settings(Some(&dir), seeded);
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
        session.display.wave_spec_blend = sanitize_clamped_f32(
            settings_snap.settings.workspace.wave_spec_blend,
            0.0,
            1.0,
            0.5,
        );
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
        session.display.spectrum_floor_db = sanitize_clamped_f32(
            settings_snap.settings.workspace.spectrum_floor_db,
            -120.0,
            -40.0,
            -90.0,
        );
        session.display.display_max_hz = sanitize_clamped_f32(
            settings_snap.settings.workspace.display_max_hz,
            150.0,
            48_000.0,
            12_000.0,
        );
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

        let hub = WorkstationHubState::new(&settings_snap.settings);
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
    /// Does NOT advance the playhead directly; reads authoritative `TransportController::position_secs`.
    pub(super) fn start_playhead_observer(&self, cx: &mut Context<Self>) {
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
                            "Uncommitted Candidate Preview ready ({} frames, SHA {} — click Apply to commit or Cancel to discard).",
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
                            short_sha_prefix(&receipt.wav.sha256, 12)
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
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' in the First-Launch License card before loading audio."
                    .to_owned(),
            );
            cx.notify();
            return;
        }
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
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' in the First-Launch License card before loading audio."
                    .to_owned(),
            );
            cx.notify();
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
                self.transport.stop();
                self.bridge.clear_visuals();
                self.texture_cache.clear();
                self.peaks_cache = None;
                self.compare_peaks_cache = None;
                self.cursor_readout = None;
                self.last_dry_evidence_reused = None;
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
        if !self.is_clickwrap_eula_accepted() {
            self.error_banner = Some(
                "Affirmative VCSAL-1.0 license acceptance required: click 'I Agree to VCSAL-1.0 Terms' in the First-Launch License card before exporting audio."
                    .to_owned(),
            );
            cx.notify();
            return;
        }
        let default_name = match target {
            ExportTarget::Dry => "vectracraft_dry.wav",
            ExportTarget::CurrentCapture => "vectracraft_capture.wav",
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
            cx.notify();
        }
    }

    /// Save settings preset off the UI thread (Audit M05, H02).
    pub fn trigger_save_preset_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = platform::dialogs::save_session_file("vectracraft_preset.json") {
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

    /// Generate a strictly blind Before/After technical report and write the report atomically to PDF or Markdown.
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
            .unwrap_or("VectraCraft Reference");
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
        if let Some(path) = platform::dialogs::save_report_file("vectracraft_report.pdf") {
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
                .unwrap_or_else(|| "VectraCraft Reference".to_owned());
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
            .unwrap_or_else(|| "VectraCraft Session".to_owned());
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
                .unwrap_or_else(|| "VectraCraft Session".to_owned());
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

    // ---------- Shared Chrome Button Primitives ----------

    pub(super) fn header_btn(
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

    pub(super) fn primary_cta_btn(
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
            .font_weight(FontWeight::SEMIBOLD)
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

    pub(super) fn menu_item_btn(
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
}

impl Drop for VectraCraftGpuiApp {
    fn drop(&mut self) {
        let _ = self.transport.stop();
        self.bridge.shutdown();
    }
}

#[path = "app_stage_and_display.rs"]
mod app_stage_and_display;

#[path = "app_reconstruct_and_canvas.rs"]
mod app_reconstruct_and_canvas;

#[path = "app_menus_and_strips.rs"]
mod app_menus_and_strips;

#[path = "app_render_shell.rs"]
mod app_render_shell;

#[cfg(test)]
#[path = "app_tests.rs"]
mod app_tests;
