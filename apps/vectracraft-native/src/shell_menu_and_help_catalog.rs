// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Declarative Storytold ArtCraft & Mac/Adobe Workstation Menu, Hamburger Quick-Settings & Help Catalog.
//!
//! Pure data leaf (`PureDataBank`, `<= 24 KiB`, `0` `&mut` state, `0` `egui` or audio-engine imports):
//! - Follows live upstream `storytold/artcraft` (`artcraft-native/src/shell.rs`, `ui/window.rs`,
//!   `pages/toolbar.rs`) and `storytold/craft-libs` (`craft-keymap` dotted command identifiers):
//!   macOS `76.0`-pixel leading traffic-light inset awareness, `232.0`-pixel left workspace rail,
//!   `40.0`-pixel titlebar height, progressive disclosure (`requires_loaded_clip` dims or hides
//!   irrelevant controls when no clip is open), and grouped Mac/Adobe menu columns replacing flat
//!   15-button horizontal dumps.
//! - Protected by `CraftRig v1.2.0` Command-Spine SHA-256 Lock (`qol_leaf_files`): smaller stations
//!   may refine static labels, section groupings, shortcut captions, tooltips, and architectural help
//!   cards after running `scout-upstream`, while `ShellCommandId` variants remain locked.

#![forbid(unsafe_code)]

pub const ARTCRAFT_MACOS_TRAFFIC_LIGHT_INSET_PX: f32 = 76.0;

/// Space reserved at the left edge of custom top chrome for native macOS traffic-light buttons
/// (matching upstream `storytold/artcraft` `artcraft-native/src/ui/window.rs::leading_inset`).
pub const fn macos_leading_traffic_light_inset_px() -> f32 {
    if cfg!(target_os = "macos") {
        ARTCRAFT_MACOS_TRAFFIC_LIGHT_INSET_PX
    } else {
        0.0
    }
}

/// Frozen command spine covering every top-bar menu action and hamburger quick-setting item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShellCommandId {
    FileOpenWav,
    FileLoadDemoRef,
    FileOpenNativeProject,
    FileSaveNativeProject,
    FileLoadPreset,
    FileSavePreset,
    FileCloseSession,
    EditUndo,
    EditRedo,
    EditOpenPreferences,
    ViewToggleWaveform,
    ViewToggleSpectrogram,
    ViewToggleSplitCompare,
    ViewToggleOverviewBar,
    ViewToggleBezierSpines,
    ViewToggle12TetGuides,
    ViewCycleFreqScale,
    ViewSetScaleLog,
    ViewCycleColorMap,
    ViewBlend5050,
    ViewBlendPlus10,
    ViewFloorPlus6Db,
    ViewCycleMaxHz,
    ViewCycleFftResolution,
    ViewFitFullClip,
    AudioSelectOriginal,
    AudioSelectVectorDry,
    AudioSelectStudioCapture,
    AudioSelectCandidatePreview,
    AudioCleanseXlrHumWhine,
    ReconstructSynthesizeStage1,
    ReconstructPreviewDraft,
    ReconstructSavePreset,
    NoteAuditionOnDry,
    NoteSnap12Tet,
    NoteResetAllRefinements,
    RegionAuditionSpan,
    RegionApplyVectorPin,
    RegionRunStage2Surgical,
    CaptureRenderStages3To5,
    CaptureOpen972MicLocker,
    ExportDryWav,
    Export7ContainerDualCodec,
    ExportBlindReport,
    ExportDawStemBundle,
    ToolsOpenBatchShadowMirror,
    ToolsOpenVxVoiceLab,
    ToolsOpenHardware4KitHub,
    ToolsOpenOfflineUpdateAudit,
    HelpOpenStudioGuide,
    HelpOpenWhitePages,
    HelpOpenKeyboardShortcuts,
    HelpOpenAboutSheet,
    QuickToggleLeftRail,
    QuickSwitchStudioTheme,
    QuickToggleLoudnessBypass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellMenuEntrySpec {
    pub menu_index: u8,
    pub section_group: &'static str,
    pub label: &'static str,
    pub shortcut_hint: &'static str,
    pub dotted_keymap_id: &'static str,
    pub tooltip: &'static str,
    pub requires_loaded_clip: bool,
    pub command: ShellCommandId,
}

macro_rules! menu_item {
    ($idx:literal, $grp:literal, $lbl:literal, $key:literal, $id:literal, $tip:literal, $clip:literal, $cmd:ident) => {
        ShellMenuEntrySpec {
            menu_index: $idx,
            section_group: $grp,
            label: $lbl,
            shortcut_hint: $key,
            dotted_keymap_id: $id,
            tooltip: $tip,
            requires_loaded_clip: $clip,
            command: ShellCommandId::$cmd,
        }
    };
}

/// Grouped Mac/Adobe progressive-disclosure workstation menu catalog (`0..=10` matching `WorkspaceMenu`).
pub const SHELL_MENU_CATALOG: &[ShellMenuEntrySpec] = &[
    // 0: File
    menu_item!(
        0,
        "Import & Reference",
        "Open Audio / WAV…",
        "Cmd/Ctrl+O",
        "file.open_wav",
        "Import mono or stereo WAV recording into Stage-1 analysis",
        false,
        FileOpenWav
    ),
    menu_item!(
        0,
        "Import & Reference",
        "Load Six-Note Demo Reference",
        "",
        "file.load_demo_reference",
        "Load built-in deterministic six-note acoustic calibration take",
        false,
        FileLoadDemoRef
    ),
    menu_item!(
        0,
        "Project & Presets",
        "Open Native Project…",
        "",
        "file.open_project",
        "Open saved `.scproj` non-destructive vector studio session",
        false,
        FileOpenNativeProject
    ),
    menu_item!(
        0,
        "Project & Presets",
        "Save Native Project…",
        "Cmd/Ctrl+S",
        "file.save_project",
        "Save current vector anchors, pins, and room rig to `.scproj`",
        true,
        FileSaveNativeProject
    ),
    menu_item!(
        0,
        "Project & Presets",
        "Load Voicing Preset…",
        "",
        "file.load_preset",
        "Apply saved grading and studio room preset",
        false,
        FileLoadPreset
    ),
    menu_item!(
        0,
        "Project & Presets",
        "Save Voicing Preset…",
        "",
        "file.save_preset",
        "Store active sliders and room configuration as reusable preset",
        false,
        FileSavePreset
    ),
    menu_item!(
        0,
        "Session",
        "Close Session",
        "Cmd/Ctrl+W",
        "file.close_session",
        "Close active session with unsaved-revision guard",
        true,
        FileCloseSession
    ),
    // 1: Edit
    menu_item!(
        1,
        "History",
        "Undo",
        "Cmd/Ctrl+Z",
        "edit.undo",
        "Step backward in 64-entry deterministic revision ledger",
        false,
        EditUndo
    ),
    menu_item!(
        1,
        "History",
        "Redo",
        "Cmd/Ctrl+Shift+Z",
        "edit.redo",
        "Step forward in 64-entry deterministic revision ledger",
        false,
        EditRedo
    ),
    menu_item!(
        1,
        "Workstation",
        "Preferences…",
        "Cmd/Ctrl+,",
        "edit.preferences",
        "Configure audio device, sample-library vaults, and display defaults",
        false,
        EditOpenPreferences
    ),
    // 2: View (Grouped into 3 calm Mac/Adobe columns instead of 15 flat buttons)
    menu_item!(
        2,
        "Canvas Lanes",
        "Toggle Waveform Lane",
        "",
        "view.toggle_waveform",
        "Show or hide amplitude waveform lane",
        false,
        ViewToggleWaveform
    ),
    menu_item!(
        2,
        "Canvas Lanes",
        "Toggle Spectrogram Lane",
        "",
        "view.toggle_spectrogram",
        "Show or hide multi-resolution harmonic spectrogram",
        false,
        ViewToggleSpectrogram
    ),
    menu_item!(
        2,
        "Canvas Lanes",
        "Toggle Split Original vs Dry",
        "",
        "view.toggle_split_compare",
        "Compare Original Reference against Stage-1 Vector Dry side-by-side",
        true,
        ViewToggleSplitCompare
    ),
    menu_item!(
        2,
        "Canvas Lanes",
        "Toggle Overview Scrub Bar",
        "",
        "view.toggle_overview_bar",
        "Show or hide full-clip navigation overview strip",
        false,
        ViewToggleOverviewBar
    ),
    menu_item!(
        2,
        "Canvas Lanes",
        "Fit Full Clip",
        "0",
        "view.fit_full_clip",
        "Zoom timeline to fit entire loaded recording",
        true,
        ViewFitFullClip
    ),
    menu_item!(
        2,
        "Pitch & Harmonic Guides",
        "Toggle Bezier Pitch Spines",
        "",
        "view.toggle_bezier_spines",
        "Overlay editable continuous Bezier fundamental curves and knots",
        false,
        ViewToggleBezierSpines
    ),
    menu_item!(
        2,
        "Pitch & Harmonic Guides",
        "Toggle 12-TET Pitch Guides",
        "",
        "view.toggle_12tet_guides",
        "Overlay concert equal-temperament semitone reference lines",
        false,
        ViewToggle12TetGuides
    ),
    menu_item!(
        2,
        "Pitch & Harmonic Guides",
        "Blend Waveform / Spectrum 50/50",
        "",
        "view.blend_50_50",
        "Balance waveform and spectrogram opacity equally",
        false,
        ViewBlend5050
    ),
    menu_item!(
        2,
        "Pitch & Harmonic Guides",
        "Step Spectrum Blend +10%",
        "",
        "view.blend_plus_10",
        "Increase spectrogram overlay opacity by 10 percent",
        false,
        ViewBlendPlus10
    ),
    menu_item!(
        2,
        "Spectrum Calibration",
        "Cycle Frequency Scale",
        "",
        "view.cycle_freq_scale",
        "Cycle Linear, Logarithmic, and Perceptual Bark frequency axes",
        false,
        ViewCycleFreqScale
    ),
    menu_item!(
        2,
        "Spectrum Calibration",
        "Set Logarithmic Octave Scale",
        "",
        "view.scale_log",
        "Lock vertical axis to logarithmic musical octave spacing",
        false,
        ViewSetScaleLog
    ),
    menu_item!(
        2,
        "Spectrum Calibration",
        "Cycle Color Map",
        "",
        "view.cycle_colormap",
        "Switch perceptual spectrogram palette",
        false,
        ViewCycleColorMap
    ),
    menu_item!(
        2,
        "Spectrum Calibration",
        "Step Noise Floor +6 dB",
        "",
        "view.floor_plus_6db",
        "Raise visual spectrogram floor threshold by 6 dB",
        false,
        ViewFloorPlus6Db
    ),
    menu_item!(
        2,
        "Spectrum Calibration",
        "Cycle Max Display Hz",
        "",
        "view.cycle_max_hz",
        "Cycle upper frequency ceiling up to Nyquist",
        false,
        ViewCycleMaxHz
    ),
    menu_item!(
        2,
        "Spectrum Calibration",
        "Cycle FFT Resolution",
        "",
        "view.cycle_fft_resolution",
        "Trade transient time sharpness against narrowband pitch resolution",
        false,
        ViewCycleFftResolution
    ),
    // 3: Audio
    menu_item!(
        3,
        "Monitor Take",
        "Original Reference",
        "1",
        "audio.take_original",
        "Audition untouched original input recording",
        true,
        AudioSelectOriginal
    ),
    menu_item!(
        3,
        "Monitor Take",
        "Stage-1 Vector Dry",
        "2",
        "audio.take_dry",
        "Audition pure reconstructed Stage-1 vector performance",
        true,
        AudioSelectVectorDry
    ),
    menu_item!(
        3,
        "Monitor Take",
        "Stages 3–5 Studio Capture",
        "3",
        "audio.take_capture",
        "Audition re-recorded virtual room and microphone capture",
        true,
        AudioSelectStudioCapture
    ),
    menu_item!(
        3,
        "Monitor Take",
        "Candidate Draft Preview",
        "4",
        "audio.take_preview",
        "Audition uncommitted candidate edit preview",
        true,
        AudioSelectCandidatePreview
    ),
    menu_item!(
        3,
        "Conditioning",
        "Cleanse XLR / Hi-Z Hum & Whine",
        "",
        "audio.cleanse_hum_whine",
        "Peel 50/60 Hz mains hum harmonics, dimmer buzz, and USB packet whine",
        true,
        AudioCleanseXlrHumWhine
    ),
    // 4: Reconstruct
    menu_item!(
        4,
        "Vector Synthesis",
        "Synthesize Stage-1 Vector Dry",
        "",
        "reconstruct.stage1_dry",
        "Re-synthesize Stage-1 vector performance from extracted physical cues",
        true,
        ReconstructSynthesizeStage1
    ),
    menu_item!(
        4,
        "Vector Synthesis",
        "Preview Reconstruct Draft",
        "",
        "reconstruct.preview_draft",
        "Render non-destructive candidate preview take",
        true,
        ReconstructPreviewDraft
    ),
    menu_item!(
        4,
        "Presets",
        "Save Reconstruct Preset",
        "",
        "reconstruct.save_preset",
        "Save active Rosetta bank prior and body-voicing controls",
        false,
        ReconstructSavePreset
    ),
    // 5: Note & Chord
    menu_item!(
        5,
        "Note Inspection",
        "Audition Selected Note on Dry",
        "",
        "note.audition_dry",
        "Solo and audition currently highlighted note event",
        true,
        NoteAuditionOnDry
    ),
    menu_item!(
        5,
        "Pitch Refinement",
        "Snap Selected Note to 12-TET",
        "",
        "note.snap_12tet",
        "Center note anchor onto nearest 12-TET semitone while preserving vibrato",
        true,
        NoteSnap12Tet
    ),
    menu_item!(
        5,
        "Pitch Refinement",
        "Reset All Note Refinements",
        "",
        "note.reset_all",
        "Restore all per-note pitch and timing edits back to Stage-1 anchors",
        true,
        NoteResetAllRefinements
    ),
    // 6: Region
    menu_item!(
        6,
        "Span Selection",
        "Audition Selected Time Span",
        "",
        "region.audition_span",
        "Play highlighted time region in isolation",
        true,
        RegionAuditionSpan
    ),
    menu_item!(
        6,
        "Surgical Vector Pins",
        "Drop P1..P8 Vector Touch-Up Pin",
        "",
        "region.apply_pin",
        "Solve localized surgical repair directly from locked Stage-1 anchors",
        true,
        RegionApplyVectorPin
    ),
    menu_item!(
        6,
        "Surgical Vector Pins",
        "Run Stage-2 Surgical Region Edit",
        "",
        "region.stage2_surgical",
        "Execute bounded Stage-2 repair across selected region",
        true,
        RegionRunStage2Surgical
    ),
    // 7: Capture
    menu_item!(
        7,
        "Virtual Studio Rig",
        "Render Stages 3–5 Studio Capture",
        "",
        "capture.render_studio",
        "Couple dry vector performance through 6-band Biot-JCA room and capsule rig",
        true,
        CaptureRenderStages3To5
    ),
    menu_item!(
        7,
        "Virtual Studio Rig",
        "972-Microphone Locker…",
        "",
        "capture.mic_locker",
        "Browse 972 sharded reference microphones across 88 makers and 5 transducer classes",
        false,
        CaptureOpen972MicLocker
    ),
    // 8: Export
    menu_item!(
        8,
        "Audio Deliverables",
        "Export Dry WAV…",
        "",
        "export.dry_wav",
        "Write DRM-free uncompressed PCM WAV of Stage-1 Vector Dry",
        true,
        ExportDryWav
    ),
    menu_item!(
        8,
        "Audio Deliverables",
        "Export 7-Container Dual-Codec…",
        "Cmd/Ctrl+E",
        "export.dual_codec",
        "Embed VCS1MSB1 vector pocket inside WAV, BW64, FLAC, AIFF, M4A, or MP3",
        true,
        Export7ContainerDualCodec
    ),
    menu_item!(
        8,
        "Engineering & DAW",
        "Export Blind PDF / Markdown Report…",
        "",
        "export.blind_report",
        "Generate peer-verifiable acoustic qualification report",
        true,
        ExportBlindReport
    ),
    menu_item!(
        8,
        "Engineering & DAW",
        "Export DAW Vector-Stem Bundle…",
        "",
        "export.daw_bundle",
        "Export Law-29 multi-track stems and surgical markers for REAPER, Resolve, or Audacity",
        true,
        ExportDawStemBundle
    ),
    // 9: Tools
    menu_item!(
        9,
        "Batch & Vaults",
        "Laws 31–34 Batch & Shadow-Mirror…",
        "",
        "tools.batch_mirror",
        "Run non-destructive sample-library shadow-mirroring and MirrorReceiptV2 audits",
        false,
        ToolsOpenBatchShadowMirror
    ),
    menu_item!(
        9,
        "Foundation & Hardware",
        "VX-Voice v3.2 Foundation Lab…",
        "",
        "tools.vx_voice_lab",
        "Open vocal source-filter rescue and foundation evaluation workbench",
        false,
        ToolsOpenVxVoiceLab
    ),
    menu_item!(
        9,
        "Foundation & Hardware",
        "VX Hardware & Living 4-Kit Hub…",
        "",
        "tools.hardware_hub",
        "Inspect unified capture, recorder, 96 kHz concert PA driver, and OEM kits",
        false,
        ToolsOpenHardware4KitHub
    ),
    menu_item!(
        9,
        "Governance",
        "Offline Pin & Update Audit…",
        "",
        "tools.update_audit",
        "Check non-blocking offline release pins without telemetry",
        false,
        ToolsOpenOfflineUpdateAudit
    ),
    // 10: Help
    menu_item!(
        10,
        "Documentation",
        "Studio Guide",
        "F1",
        "help.studio_guide",
        "Walk through three-pane ArtCraft workflow and bank-switched Rosetta architecture",
        false,
        HelpOpenStudioGuide
    ),
    menu_item!(
        10,
        "Documentation",
        "Nine-Volume White Pages",
        "",
        "help.white_pages",
        "Search embedded Unified Technical White Paper (Laws 1–72)",
        false,
        HelpOpenWhitePages
    ),
    menu_item!(
        10,
        "Reference",
        "Keyboard Shortcuts",
        "? / Cmd/Ctrl+K",
        "help.shortcuts",
        "Display RFC-0029 workstation keyboard shortcut overlay",
        false,
        HelpOpenKeyboardShortcuts
    ),
    menu_item!(
        10,
        "Reference",
        "About VectraCraft VX & ArtCraft",
        "",
        "help.about",
        "Inspect VCSAL-1.0 creator-free charter and Storytold ArtCraft lineage",
        false,
        HelpOpenAboutSheet
    ),
];

pub fn menu_entries_for_index(menu_index: u8) -> impl Iterator<Item = &'static ShellMenuEntrySpec> {
    SHELL_MENU_CATALOG
        .iter()
        .filter(move |entry| entry.menu_index == menu_index)
}
