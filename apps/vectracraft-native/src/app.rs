// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Top-level native `egui 0.36` + `eframe 0.36` desktop workstation hub for VectraCraft VX.
//!
//! Coordinates:
//! - `AppSession` (authoritative framework-neutral state, provenance, 64-step Undo/Redo, export guards)
//! - `GpuiJobBridge` (bounded background worker pool + LRU spectrogram tile cache)
//! - `TransportController` (`rodio` authoritative playback clock)
//! - `VxUnifiedStudioSignalBus` (`Capture -> Recorder -> Drift Cushion -> Speaker Driver`)
//! - `audio_canvas` (`egui::Painter` multi-lane spectrogram + waveform + Bezier pitch spines + `P1..P8` pins)
//! - `theme` (Dual `ArtCraftClassic` obsidian/blue default + `VxLuxuryHeritage` espresso/gold + `VX` monogram)

#![forbid(unsafe_code)]

pub use crate::artcraft_studio_icons::{
    StudioVectorIcon, paint_polar_lobe_rotated, paint_vector_icon,
};
pub use crate::artcraft_studio_widgets::{
    CascadeMenuRowSpec, artcraft_popover_frame, cascade_menu_row, cascade_pill_button,
    hud_caps_label, segmented_two_pill, studio_card_frame,
};
pub use crate::audio_canvas::{
    AudioCanvasData, TileTextureCache, artifact_visible_subrect, canvas_point_to_time_and_spec_y,
    compute_canvas_lane_rects, hit_test_bezier_pitch_handle, hit_test_bezier_pitch_knot,
    hit_test_vector_pin_badge, lane_y_frac_top_to_thread_hz, paint_audio_canvas,
    pointer_x_to_spectrogram_time_secs, pointer_y_to_spectrogram_hz, sanitize_spectrogram_ceilings,
    time_secs_to_frac, x_to_time_secs,
};
pub use crate::audio_canvas_layer_geometry::{
    LEFT_PILL_GUTTER_W, LayerComparisonViewMode, RIGHT_AXIS_GUTTER_W, SmartVectorHoverZone,
    SpectralCanvasTool, StereoLayerCanvasOverlay, classify_smart_pointer_hover,
    compute_left_channel_pill_rects, compute_right_db_colorbar_rect,
    compute_serial_grade_node_pill_rects, compute_stereo_channel_sublanes, split_wipe_x_px,
};
pub(crate) use crate::audio_canvas_layer_geometry::{
    paint_bottom_hms_timeline_ruler, paint_heritage_dashed_seam, paint_per_channel_hz_ruler,
    paint_vertical_db_thermal_colorbar, sample_peak_span,
};
pub use crate::audio_canvas_stereo_layers::paint_stereo_spectral_layers;
pub use crate::bridge::{BridgeShutdownHandle, GpuiJobBridge, TileViewportRequest, UtilityOutcome};
pub use crate::guided_orientation_cube::paint_isolated_3d_orientation_cube;
#[cfg(test)]
pub use crate::guided_orientation_cube::project_isometric_cube_point;
pub(crate) use crate::guided_orientation_cube::paint_vertical_y_axis_slider;
pub(crate) use crate::guided_studio_cascades::render_guided_cascade_popover_overlay;
pub use crate::guided_studio_deck::{
    GuidedCascadePopup, StudioDoorwayMode, render_guided_studio_three_card_deck,
};
pub use crate::guided_studio_stage_canvas::render_room_and_polar_stage_card;
pub use crate::help_about::{HelpAboutTab, render_help_about_modal};
pub use crate::inspector::artcraft_slider_row;
pub(crate) use crate::inspector::{
    render_note_chord_lineage_card, render_pro_tone_body_card, render_sc_gov04_export_card,
    render_stage1_instrument_card, render_stage2_surgical_pins_card,
    render_stages3_to_5_room_rig_card,
};
pub use crate::live_grade_inspector::{
    render_grade_and_bezier_tab_body, render_right_icon_rail, render_stage_and_space_export_strip,
};
pub use crate::shell_help_cards_catalog::{
    HAMBURGER_QUICK_SETTINGS_SPECS, help_cards_for_tab_index,
};
pub use crate::shell_menu_and_help_catalog::{
    SHELL_MENU_CATALOG, ShellCommandId, macos_leading_traffic_light_inset_px,
    menu_entries_for_index,
};
pub use crate::shell_toasts::{
    ArtCraftShellPrefsMirror, PaletteCommandRow, ShellToastStack, ToastSeverity,
    collect_filtered_command_palette_rows, format_platform_chord_badge,
    mirror_shell_prefs_to_craft_settings_dir, render_shell_toast_stack,
};
pub use crate::spectral_console_bars::{
    render_floating_ab_transducer_popover, render_floating_processor_window,
    render_spectral_console_footer,
};
use crate::theme;
pub use crate::theme::{
    RADIUS, StudioPalette, StudioThemeMode, apply_studio_theme, shadow as studio_popover_shadow,
};
pub use crate::transport::{LiveStemStreamBundle, TransportController};
pub use crate::vx_voice_foundation::*;
pub use crate::workstation_panels::{
    ActiveWorkstationModal, BatchStemJobRow, ExportContainerChoice, TriangulationAuditSummary,
    WorkstationHubState, render_active_workstation_modal, render_center_two_take_ab_strip,
    render_left_zero_handle_library_card, render_right_volume_v_inspector_card,
    render_triangulation_layers_card, render_vx_system_spine_card, render_vx_voice_declip_card,
    render_zero_copy_toolbar_pill,
};
pub use crate::zero_scroll_drawer::{
    FloatingStudioModule, InspectorDrawerTab, ProductionWorkspace, RightDrawerMode,
    render_single_focus_right_drawer,
};

use egui::{Context as EguiContext, Key, Rect, TextureHandle, ViewportCommand};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vectracraft_mono::app_jobs::JobOutcome;
use vectracraft_mono::app_session::{
    AppSession, AudioArtifact, AudioOrigin, DisplayTake, ExportTarget, LoadedNativeProject,
    SessionPresetFile, compute_import_inspection,
};
use vectracraft_mono::daw_bridge::{EditorTarget, ExportBitDepth};
use vectracraft_mono::pipeline;
use vectracraft_mono::platform;
use vectracraft_mono::qa;
use vectracraft_mono::reperform::PitchPlacementMode;
use vectracraft_mono::settings_store::{self, VectraCraftSettings};
use vectracraft_mono::visualization::{
    CursorMeasurementReadout, FrequencyScale, Peaks, SpectrogramColorMap, SpectrogramResolution,
};

pub(crate) mod host_dialogs {
    use std::path::PathBuf;

    #[cfg(feature = "os-audio-dialogs")]
    pub fn pick_wav_file() -> Option<PathBuf> {
        vectracraft_mono::platform::dialogs::pick_wav_file()
    }
    #[cfg(not(feature = "os-audio-dialogs"))]
    pub fn pick_wav_file() -> Option<PathBuf> {
        None
    }

    #[cfg(feature = "os-audio-dialogs")]
    pub fn pick_sampler_or_library_file() -> Option<PathBuf> {
        vectracraft_mono::platform::dialogs::pick_sampler_or_library_file()
    }
    #[cfg(not(feature = "os-audio-dialogs"))]
    pub fn pick_sampler_or_library_file() -> Option<PathBuf> {
        None
    }

    #[cfg(feature = "os-audio-dialogs")]
    pub fn save_wav_file(default_name: &str) -> Option<PathBuf> {
        vectracraft_mono::platform::dialogs::save_wav_file(default_name)
    }
    #[cfg(not(feature = "os-audio-dialogs"))]
    pub fn save_wav_file(_default_name: &str) -> Option<PathBuf> {
        None
    }

    #[cfg(feature = "os-audio-dialogs")]
    pub fn pick_session_file() -> Option<PathBuf> {
        vectracraft_mono::platform::dialogs::pick_session_file()
    }
    #[cfg(not(feature = "os-audio-dialogs"))]
    pub fn pick_session_file() -> Option<PathBuf> {
        None
    }

    #[cfg(feature = "os-audio-dialogs")]
    pub fn save_session_file(default_name: &str) -> Option<PathBuf> {
        vectracraft_mono::platform::dialogs::save_session_file(default_name)
    }
    #[cfg(not(feature = "os-audio-dialogs"))]
    pub fn save_session_file(_default_name: &str) -> Option<PathBuf> {
        None
    }

    #[cfg(feature = "os-audio-dialogs")]
    pub fn pick_export_folder() -> Option<PathBuf> {
        vectracraft_mono::platform::dialogs::pick_export_folder()
    }
    #[cfg(not(feature = "os-audio-dialogs"))]
    pub fn pick_export_folder() -> Option<PathBuf> {
        None
    }

    #[cfg(feature = "os-audio-dialogs")]
    pub fn save_report_file(default_name: &str) -> Option<PathBuf> {
        vectracraft_mono::platform::dialogs::save_report_file(default_name)
    }
    #[cfg(not(feature = "os-audio-dialogs"))]
    pub fn save_report_file(_default_name: &str) -> Option<PathBuf> {
        None
    }
}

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
    let sum = (cur as i128) + (delta as i128);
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

/// Five dedicated workspaces in the left ArtCraft navigation rail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StudioWorkspacePage {
    #[default]
    VectorStudio,
    Vxd1RecorderAndCapture,
    ConcertPaAndDriver,
    VxStageAndPlayer,
    VoiceAndLivingOemKits,
}

impl StudioWorkspacePage {
    pub const ALL: [Self; 5] = [
        Self::VectorStudio,
        Self::Vxd1RecorderAndCapture,
        Self::ConcertPaAndDriver,
        Self::VxStageAndPlayer,
        Self::VoiceAndLivingOemKits,
    ];

    pub const fn nav_label(self) -> &'static str {
        match self {
            Self::VectorStudio => "1 · Vector Studio",
            Self::Vxd1RecorderAndCapture => "2 · VXD1 Recorder",
            Self::ConcertPaAndDriver => "3 · Concert PA & Driver",
            Self::VxStageAndPlayer => "4 · VX Stage & Player",
            Self::VoiceAndLivingOemKits => "5 · Voice & OEM Kits",
        }
    }

    pub const fn crumbs(self) -> (&'static str, &'static str) {
        match self {
            Self::VectorStudio => ("ArtCraft Studio", "Vector Canvas"),
            Self::Vxd1RecorderAndCapture => ("Capture & Record", "VXD1 Smart-WAV"),
            Self::ConcertPaAndDriver => ("Hardware & PA", "96 kHz Touring & 5-OS"),
            Self::VxStageAndPlayer => ("Stage Sync", "VX Player 705.6 MHz"),
            Self::VoiceAndLivingOemKits => ("Foundation Lab", "Voice & Living 4-Kits"),
        }
    }
}

/// Keyboard & command-palette action tokens (`RFC-0029`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudioAction {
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
    ToggleRightDrawer,
    ToggleLeftRail,
    CycleLayerViewMode,
    SelectWorkspaceEdit,
    SelectWorkspaceCapture,
    SelectWorkspaceStage,
    SelectToolBox,
    SelectToolTime,
    SelectToolFreq,
    SelectToolHarmonic,
    SelectToolBezier,
    SelectToolPan,
    QuitApp,
}

/// Top-level cascading menu bar categories for the native `egui 0.36` workstation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspaceMenu {
    File,
    Edit,
    View,
    Audio,
    Reconstruct,
    NoteChord,
    Region,
    Capture,
    Export,
    Tools,
    Help,
}

impl WorkspaceMenu {
    pub const fn label(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Edit => "Edit",
            Self::View => "View",
            Self::Audio => "Audio",
            Self::Reconstruct => "Reconstruct",
            Self::NoteChord => "Note & Chord",
            Self::Region => "Region",
            Self::Capture => "Capture",
            Self::Export => "Export",
            Self::Tools => "Tools",
            Self::Help => "Help",
        }
    }

    pub const fn compact_bar_label(self) -> &'static str {
        match self {
            Self::NoteChord => "Notes",
            Self::Reconstruct => "Recon",
            other => other.label(),
        }
    }
}

/// Primary native `egui 0.36` desktop workstation application state.
pub struct VectraCraftNativeApp {
    pub session: AppSession,
    pub bridge: GpuiJobBridge,
    pub transport: TransportController,
    pub texture_cache: TileTextureCache,
    pub settings: VectraCraftSettings,
    pub settings_dir: Option<PathBuf>,
    pub hub: WorkstationHubState,
    pub theme_mode: StudioThemeMode,
    pub active_workspace: StudioWorkspacePage,
    pub left_sidebar_open: bool,
    pub vx_emblem_texture: Option<TextureHandle>,
    pub whitepaper_search_query: String,
    pub selected_whitepaper_chapter: Option<usize>,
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
    pub egui_ctx: Option<EguiContext>,
    pub theme_initialized: bool,
    pub last_canvas_rect: Option<Rect>,
    drag_anchor_secs: Option<f64>,
    drag_anchor_hz: Option<f64>,
    is_dragging_selection: bool,
    pub active_slider_scrub: Option<&'static str>,
    dragging_bezier_knot: Option<(usize, usize)>,
    dragging_bezier_handle: Option<(usize, usize, bool)>,
    pub(crate) peaks_cache: Option<(u64, Arc<Peaks>)>,
    compare_peaks_cache: Option<(u64, Arc<Peaks>)>,
    pub superimposed_spectral_canvas: bool,
    pub layer_view_mode: LayerComparisonViewMode,
    pub active_canvas_tool: SpectralCanvasTool,
    pub module_sections_open: [bool; 3],
    pub split_wipe_frac: f32,
    pub(crate) dragging_split_wipe: bool,
    pub(crate) dragging_right_axis_anchor: Option<(f32, f32, f32, bool)>,
    pub(crate) pan_drag_anchor: Option<(f32, [f64; 2])>,
    pub smart_pointer_hover_hint: String,
    pub production_workspace: ProductionWorkspace,
    pub workspace_dropdown_open: bool,
    pub right_drawer_mode: RightDrawerMode,
    pub inspector_tab: InspectorDrawerTab,
    pub active_floating_module: Option<FloatingStudioModule>,
    pub ab_transducer_popover_open: bool,
    pub auto_collapse_left_rail_on_load: bool,
    pub last_right_drawer_content_height_px: f32,
    pub doorway_mode: StudioDoorwayMode,
    pub open_guided_cascade: Option<GuidedCascadePopup>,
    pub guided_cascade_anchor: egui::Pos2,
    pub guided_selected_source_family: String,
    pub guided_selected_surface_cat: String,
    pub guided_selected_transducer: vectracraft_mono::studio_catalog::Transducer,
    pub guided_mic_filter_query: String,
    pub guided_stage_dragging: bool,
    preset_request_seq: u64,
    shutdown_sink: Option<Arc<Mutex<Vec<BridgeShutdownHandle>>>>,
}

/// Type alias preserving seamless controller & test compatibility across spoke modules.
pub type VectraCraftGpuiApp = VectraCraftNativeApp;

impl Default for VectraCraftNativeApp {
    fn default() -> Self {
        Self::new()
    }
}

impl VectraCraftNativeApp {
    pub fn new() -> Self {
        Self::new_with_settings_dir(None)
    }

    pub fn new_with_settings_dir(settings_dir: Option<PathBuf>) -> Self {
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
        let pref_cmap = settings_snap.settings.workspace.color_map.as_str();
        session.display.color_map =
            if pref_cmap.is_empty() || pref_cmap.eq_ignore_ascii_case("spectra_dark") {
                SpectrogramColorMap::ThermalAmber
            } else {
                SpectrogramColorMap::from_pref_str(pref_cmap)
            };
        session.display.spec_resolution = SpectrogramResolution::from_pref_str(
            &settings_snap.settings.workspace.spectrogram_resolution,
        );
        session.display.show_piano_roll_overlay =
            settings_snap.settings.workspace.show_piano_roll_overlay;
        session.display.show_bezier_pitch_overlay = true;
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

        let initial_theme_mode =
            StudioThemeMode::from_pref_str(&settings_snap.settings.artcraft.theme);
        let bridge = GpuiJobBridge::new();
        let hub = WorkstationHubState::new(&settings_snap.settings);
        let should_launch_update_audit =
            settings_dir.is_none() && settings_snap.settings.updates.check_on_launch;
        let mut app_instance = Self {
            session,
            bridge,
            transport: TransportController::default(),
            texture_cache: TileTextureCache::new(64),
            settings: settings_snap.settings,
            settings_dir,
            hub,
            theme_mode: initial_theme_mode,
            active_workspace: StudioWorkspacePage::VectorStudio,
            left_sidebar_open: true,
            vx_emblem_texture: None,
            whitepaper_search_query: String::new(),
            selected_whitepaper_chapter: None,
            open_menu: None,
            pro_vector_drawer_open: false,
            help_modal_tab: None,
            cursor_readout: None,
            saved_reconstruct_presets: saved_presets,
            selected_reconstruct_preset_idx: 0,
            daw_target: EditorTarget::GenericDaw,
            daw_bit_depth: ExportBitDepth::Float32,
            status_line:
                "VectraCraft VX Native Studio Ready (egui 0.36 · ArtCraft Shell) — Open WAV or click Demo Ref."
                    .to_owned(),
            error_banner: None,
            last_dry_evidence_reused: None,
            egui_ctx: None,
            theme_initialized: false,
            last_canvas_rect: None,
            drag_anchor_secs: None,
            drag_anchor_hz: None,
            is_dragging_selection: false,
            active_slider_scrub: None,
            dragging_bezier_knot: None,
            dragging_bezier_handle: None,
            peaks_cache: None,
            compare_peaks_cache: None,
            superimposed_spectral_canvas: true,
            layer_view_mode: LayerComparisonViewMode::TwoLayerStack,
            active_canvas_tool: SpectralCanvasTool::TimeFreqBox,
            module_sections_open: [true, true, true],
            split_wipe_frac: 0.50,
            dragging_split_wipe: false,
            dragging_right_axis_anchor: None,
            pan_drag_anchor: None,
            smart_pointer_hover_hint: String::new(),
            production_workspace: ProductionWorkspace::VectorEdit,
            workspace_dropdown_open: false,
            right_drawer_mode: RightDrawerMode::IconRail,
            inspector_tab: InspectorDrawerTab::GradeAndBezier,
            active_floating_module: None,
            ab_transducer_popover_open: false,
            auto_collapse_left_rail_on_load: true,
            last_right_drawer_content_height_px: 0.0,
            doorway_mode: StudioDoorwayMode::GuidedStudio,
            open_guided_cascade: None,
            guided_cascade_anchor: egui::pos2(80.0, 120.0),
            guided_selected_source_family: "Strings — Plucked & Fretted".to_owned(),
            guided_selected_surface_cat: String::new(),
            guided_selected_transducer: vectracraft_mono::studio_catalog::Transducer::Dynamic,
            guided_mic_filter_query: String::new(),
            guided_stage_dragging: false,
            preset_request_seq: 0,
            shutdown_sink: None,
        };
        if should_launch_update_audit {
            app_instance.trigger_update_check(false);
        }
        app_instance
    }

    #[inline]
    pub(crate) fn request_repaint(&self) {
        if let Some(ctx) = &self.egui_ctx {
            ctx.request_repaint();
        }
    }

    #[inline]
    pub(crate) fn request_viewport_close(&self) {
        if (self.egui_ctx.is_none() || !craft_quit::quit())
            && let Some(ctx) = &self.egui_ctx
        {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    pub(crate) fn start_playhead_observer(&self) {
        self.request_repaint();
    }

    pub fn attach_shutdown_sink(&mut self, sink: Arc<Mutex<Vec<BridgeShutdownHandle>>>) {
        self.shutdown_sink = Some(sink);
    }

    pub fn schedule_shutdown(&mut self) {
        let _ = self.transport.stop();
        let handle = self.bridge.begin_shutdown();
        if let Some(sink) = &self.shutdown_sink
            && let Ok(mut guard) = sink.lock()
        {
            guard.push(handle);
        } else {
            drop(handle);
        }
    }

    pub fn dispatch_studio_action(&mut self, action: StudioAction) {
        match action {
            StudioAction::PlayPause => self.toggle_playback(),
            StudioAction::StopTransport => self.handle_escape_key(),
            StudioAction::OpenHelpModal => self.open_help_modal(HelpAboutTab::WelcomeVectorConcept),
            StudioAction::OpenShortcutOverlay => {
                self.open_workstation_modal(ActiveWorkstationModal::ShortcutOverlay)
            }
            StudioAction::ToggleLoudnessBypass => self.toggle_loudness_matched_bypass(),
            StudioAction::OpenPreferencesModal => {
                self.open_workstation_modal(ActiveWorkstationModal::Preferences)
            }
            StudioAction::UndoEdit => self.perform_undo(),
            StudioAction::RedoEdit => self.perform_redo(),
            StudioAction::ZoomIn => self.zoom_timeline(0.65),
            StudioAction::ZoomOut => self.zoom_timeline(1.5),
            StudioAction::FitView => self.fit_timeline(),
            StudioAction::SelectOriginalTake => self.select_take(DisplayTake::Original),
            StudioAction::SelectDryTake => self.select_take(DisplayTake::Dry),
            StudioAction::SelectCaptureTake => self.select_take(DisplayTake::Capture),
            StudioAction::SelectPreviewTake => self.select_take(DisplayTake::CandidatePreview),
            StudioAction::ToggleRightDrawer => self.cycle_right_drawer_mode(),
            StudioAction::ToggleLeftRail => {
                self.left_sidebar_open = !self.left_sidebar_open;
                self.request_repaint();
            }
            StudioAction::CycleLayerViewMode => self.cycle_layer_comparison_view_mode(),
            StudioAction::SelectWorkspaceEdit => {
                self.set_production_workspace(ProductionWorkspace::VectorEdit);
            }
            StudioAction::SelectWorkspaceCapture => {
                self.set_production_workspace(ProductionWorkspace::CaptureVxd1);
            }
            StudioAction::SelectWorkspaceStage => {
                self.set_production_workspace(ProductionWorkspace::StageAndSpace);
            }
            StudioAction::SelectToolBox => {
                self.set_active_canvas_tool(SpectralCanvasTool::TimeFreqBox);
            }
            StudioAction::SelectToolTime => {
                self.set_active_canvas_tool(SpectralCanvasTool::TimeRange);
            }
            StudioAction::SelectToolFreq => {
                self.set_active_canvas_tool(SpectralCanvasTool::FreqBand);
            }
            StudioAction::SelectToolHarmonic => {
                self.set_active_canvas_tool(SpectralCanvasTool::HarmonicWand);
            }
            StudioAction::SelectToolBezier => {
                self.set_active_canvas_tool(SpectralCanvasTool::BezierVector);
            }
            StudioAction::SelectToolPan => {
                self.set_active_canvas_tool(SpectralCanvasTool::HandPan);
            }
            StudioAction::QuitApp => self.request_quit_app_guarded(),
        }
    }

    fn poll_keyboard_shortcuts(&mut self, ctx: &EguiContext) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let mut actions_to_run = Vec::new();
        ctx.input(|i| {
            let cmd = i.modifiers.command || i.modifiers.ctrl;
            if i.key_pressed(Key::Space) {
                actions_to_run.push(StudioAction::PlayPause);
            }
            if i.key_pressed(Key::Escape) {
                actions_to_run.push(StudioAction::StopTransport);
            }
            if i.key_pressed(Key::F1) {
                actions_to_run.push(StudioAction::OpenHelpModal);
            }
            if (cmd && i.key_pressed(Key::K))
                || i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Text(t) if t == "?"))
            {
                actions_to_run.push(StudioAction::OpenShortcutOverlay);
            }
            if !cmd && i.key_pressed(Key::B) {
                actions_to_run.push(StudioAction::ToggleLoudnessBypass);
            }
            if cmd && i.key_pressed(Key::Comma) {
                actions_to_run.push(StudioAction::OpenPreferencesModal);
            }
            if cmd && !i.modifiers.shift && i.key_pressed(Key::Z) {
                actions_to_run.push(StudioAction::UndoEdit);
            }
            if cmd && i.modifiers.shift && i.key_pressed(Key::Z) {
                actions_to_run.push(StudioAction::RedoEdit);
            }
            if cmd && i.key_pressed(Key::Q) {
                actions_to_run.push(StudioAction::QuitApp);
            }
            if !cmd && i.key_pressed(Key::Equals) {
                actions_to_run.push(StudioAction::ZoomIn);
            }
            if !cmd && i.key_pressed(Key::Minus) {
                actions_to_run.push(StudioAction::ZoomOut);
            }
            if !cmd && i.key_pressed(Key::Num0) {
                actions_to_run.push(StudioAction::FitView);
            }
            if !cmd && i.key_pressed(Key::Num1) {
                actions_to_run.push(StudioAction::SelectOriginalTake);
            }
            if !cmd && i.key_pressed(Key::Num2) {
                actions_to_run.push(StudioAction::SelectDryTake);
            }
            if !cmd && i.key_pressed(Key::Num3) {
                actions_to_run.push(StudioAction::SelectCaptureTake);
            }
            if !cmd && i.key_pressed(Key::Num4) {
                actions_to_run.push(StudioAction::SelectPreviewTake);
            }
            if cmd && i.key_pressed(Key::Num1) {
                actions_to_run.push(StudioAction::SelectWorkspaceEdit);
            }
            if cmd && i.key_pressed(Key::Num2) {
                actions_to_run.push(StudioAction::SelectWorkspaceCapture);
            }
            if cmd && i.key_pressed(Key::Num3) {
                actions_to_run.push(StudioAction::SelectWorkspaceStage);
            }
            if (!cmd && i.key_pressed(Key::Tab)) || (cmd && i.key_pressed(Key::I)) {
                actions_to_run.push(StudioAction::ToggleRightDrawer);
            }
            if !cmd && i.key_pressed(Key::Backslash) {
                actions_to_run.push(StudioAction::CycleLayerViewMode);
            }
            if cmd && i.key_pressed(Key::Backslash) {
                actions_to_run.push(StudioAction::ToggleLeftRail);
            }
            if !cmd && !i.modifiers.alt && !i.modifiers.shift {
                if i.key_pressed(Key::R) {
                    actions_to_run.push(StudioAction::SelectToolBox);
                }
                if i.key_pressed(Key::T) {
                    actions_to_run.push(StudioAction::SelectToolTime);
                }
                if i.key_pressed(Key::F) {
                    actions_to_run.push(StudioAction::SelectToolFreq);
                }
                if i.key_pressed(Key::W) {
                    actions_to_run.push(StudioAction::SelectToolHarmonic);
                }
                if i.key_pressed(Key::P) {
                    actions_to_run.push(StudioAction::SelectToolBezier);
                }
                if i.key_pressed(Key::G) {
                    actions_to_run.push(StudioAction::SelectToolPan);
                }
            }
        });
        for act in actions_to_run {
            self.dispatch_studio_action(act);
        }
    }

    /// Runs a single frame step inside either `eframe::App::ui` or `egui_kittest::Harness`.
    pub fn render_ui_frame(&mut self, root_ui: &mut egui::Ui) {
        let ctx = root_ui.ctx().clone();
        self.egui_ctx = Some(ctx.clone());
        if !self.theme_initialized {
            theme::apply_studio_theme(&ctx, self.theme_mode);
            self.theme_initialized = true;
        }
        self.poll_worker_outcomes();
        self.poll_keyboard_shortcuts(&ctx);
        self.render_studio_shell(root_ui);

        if self.transport.is_playing() || self.bridge.has_pending_work() {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }
}

impl eframe::App for VectraCraftNativeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render_ui_frame(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.schedule_shutdown();
    }
}

impl Drop for VectraCraftNativeApp {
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

#[path = "app_io_and_outcomes.rs"]
mod app_io_and_outcomes;

#[path = "app_report_and_daw_export.rs"]
mod app_report_and_daw_export;

#[path = "app_stereo_layer_actions.rs"]
mod app_stereo_layer_actions;

#[cfg(test)]
#[path = "app_tests.rs"]
mod app_tests;

#[cfg(test)]
#[path = "guided_studio_tests.rs"]
mod guided_studio_tests;
