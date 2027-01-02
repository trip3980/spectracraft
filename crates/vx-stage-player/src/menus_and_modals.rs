// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

use crate::{
    ByteSource, MIRRORED_LICENSE_ID, MIRRORED_STUDIO_COMMIT_ANCHOR, MIRRORED_STUDIO_NAME,
    NativeVxPlayerApp, PLAYER_APP_NAME, PLAYER_VERSION, RgbaColor, SpeakerLayout,
    speaker_layout_channel_mask,
};

// ============================================================================
// SECTION 8B: VLC-Faithful 6-Category Top Cascading Menu Bar, Playlist,
//             Equalizer, Modals, Capillary Meters & RustUiBackend Trait
// ============================================================================

/// Classic 6 top-level menus following VLC's desktop player structure:
/// `Media`, `Playback`, `Audio`, `Tools`, `View`, `Help`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopMenuCategory {
    Media,
    Playback,
    Audio,
    Tools,
    View,
    Help,
}

impl TopMenuCategory {
    pub const ALL: [Self; 6] = [
        Self::Media,
        Self::Playback,
        Self::Audio,
        Self::Tools,
        Self::View,
        Self::Help,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Media => "Media",
            Self::Playback => "Playback",
            Self::Audio => "Audio",
            Self::Tools => "Tools",
            Self::View => "View",
            Self::Help => "Help",
        }
    }
}

/// Nested cascading flyout submenus (`▸`) inside the top menu bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopSubmenuId {
    OpenRecentMedia,
    ExportAudioAs,
    VectraCraftVxStudioBridge,
    TitleAndQueue,
    PlaybackSpeed,
    AudioTrack,
    AudioChannels,
    AudioVisualizations,
}

impl TopSubmenuId {
    pub const fn label(self) -> &'static str {
        match self {
            Self::OpenRecentMedia => "Open Recent Media",
            Self::ExportAudioAs => "Export Audio As",
            Self::VectraCraftVxStudioBridge => "VectraCraft VX Studio",
            Self::TitleAndQueue => "Title / Queue",
            Self::PlaybackSpeed => "Speed",
            Self::AudioTrack => "Audio Track",
            Self::AudioChannels => "Audio Channels",
            Self::AudioVisualizations => "Visualizations",
        }
    }
}

/// Multi-format audio export choices under `Media -> Export Audio As ▸` and `Media -> Convert / Save...`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioExportFormat {
    Wav24Bit,
    Mp3Layer3_320k,
    FlacLossless,
    OggLossless,
    Aiff24Bit,
    BroadcastWavRf64,
    VxStageVxs,
}

impl AudioExportFormat {
    pub const ALL: [Self; 7] = [
        Self::Wav24Bit,
        Self::Mp3Layer3_320k,
        Self::FlacLossless,
        Self::OggLossless,
        Self::Aiff24Bit,
        Self::BroadcastWavRf64,
        Self::VxStageVxs,
    ];

    pub const fn menu_label(self) -> &'static str {
        match self {
            Self::Wav24Bit => "Export WAV (.wav)",
            Self::Mp3Layer3_320k => "Export MP3 (.mp3)",
            Self::FlacLossless => "Export FLAC (.flac)",
            Self::OggLossless => "Export OGG (.ogg)",
            Self::Aiff24Bit => "Export AIFF (.aiff)",
            Self::BroadcastWavRf64 => "Export Broadcast WAV (.wav)",
            Self::VxStageVxs => "Export VX-Stage (.vxs)",
        }
    }

    pub const fn file_extension(self) -> &'static str {
        match self {
            Self::Wav24Bit | Self::BroadcastWavRf64 => "wav",
            Self::Mp3Layer3_320k => "mp3",
            Self::FlacLossless => "flac",
            Self::OggLossless => "ogg",
            Self::Aiff24Bit => "aiff",
            Self::VxStageVxs => "vxs",
        }
    }
}

/// VLC-style 5-preset playback speed selector under `Playback -> Speed ▸`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackSpeedPreset {
    Faster1_50x,
    FasterFine1_25x,
    Normal1_00x,
    SlowerFine0_75x,
    Slower0_50x,
}

impl PlaybackSpeedPreset {
    pub const ALL: [Self; 5] = [
        Self::Faster1_50x,
        Self::FasterFine1_25x,
        Self::Normal1_00x,
        Self::SlowerFine0_75x,
        Self::Slower0_50x,
    ];

    pub const fn multiplier(self) -> f64 {
        match self {
            Self::Faster1_50x => 1.50,
            Self::FasterFine1_25x => 1.25,
            Self::Normal1_00x => 1.00,
            Self::SlowerFine0_75x => 0.75,
            Self::Slower0_50x => 0.50,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Faster1_50x => "Faster (1.50x)",
            Self::FasterFine1_25x => "Faster (fine) (1.25x)",
            Self::Normal1_00x => "Normal Speed (1.00x)",
            Self::SlowerFine0_75x => "Slower (fine) (0.75x)",
            Self::Slower0_50x => "Slower (0.50x)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopRepeatMode {
    Off,
    RepeatAll,
    RepeatOne,
}

impl LoopRepeatMode {
    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::RepeatAll,
            Self::RepeatAll => Self::RepeatOne,
            Self::RepeatOne => Self::Off,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Loop: Off",
            Self::RepeatAll => "Loop: All",
            Self::RepeatOne => "Loop: One",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageVisualizationMode {
    AutoEmblemIdleWaveformActive,
    AlwaysWaveformScope,
    MinimalEmblemStage,
}

/// Dialog windows opened from `Media`, `Tools`, and `Help`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerModalDialog {
    ConvertAndSave,
    OpenNetworkStream,
    EffectsAndEqualizer,
    TrackSynchronization,
    MediaInformation,
    CodecInformation,
    Preferences,
    PlayerHelpAndShortcuts,
    VectraCraftVxStudioIntegration,
    LegalVcsalAndEulaNotices,
    AboutVectraCraftVxPlayer,
}

impl PlayerModalDialog {
    pub const fn title(self) -> &'static str {
        match self {
            Self::ConvertAndSave => "Convert / Save Audio",
            Self::OpenNetworkStream => "Open Network Stream",
            Self::EffectsAndEqualizer => "Adjustments and Effects — Audio Equalizer",
            Self::TrackSynchronization => "Track Synchronization",
            Self::MediaInformation => "Current Media Information",
            Self::CodecInformation => "Codec & Stream Information",
            Self::Preferences => "Simple Preferences",
            Self::PlayerHelpAndShortcuts => "VectraCraft VX Player — Help & Shortcuts",
            Self::VectraCraftVxStudioIntegration => "VectraCraft VX Studio Integration",
            Self::LegalVcsalAndEulaNotices => "Legal, VCSAL-1.0 License & EULA Notices",
            Self::AboutVectraCraftVxPlayer => "About VectraCraft VX Player",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerModalDocument {
    pub dialog: PlayerModalDialog,
    pub title: &'static str,
    pub primary_summary: String,
    pub key_value_rows: Vec<(&'static str, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickwrapEulaGateDecision {
    AllowSession,
    RequireFirstLaunchClickwrapReview,
}

pub const fn evaluate_player_clickwrap_eula_gate(
    accepted_vcsal_and_eula: bool,
    creator_attests_content_rights: bool,
) -> ClickwrapEulaGateDecision {
    if accepted_vcsal_and_eula && creator_attests_content_rights {
        ClickwrapEulaGateDecision::AllowSession
    } else {
        ClickwrapEulaGateDecision::RequireFirstLaunchClickwrapReview
    }
}

pub fn build_encodercraft_queue_submit_json(
    active_file: &str,
    layout: SpeakerLayout,
    language_slot: usize,
    playhead_flicks: u64,
) -> String {
    let safe_file: String = active_file
        .chars()
        .filter(|c| *c != '"' && *c != '\\' && !c.is_control())
        .collect();
    format!(
        "{{\n  \"jsonrpc\": \"2.0\",\n  \"id\": \"vx-player-handoff-01\",\n  \"method\": \"queue.submit\",\n  \"params\": {{\n    \"source_app\": \"{} v{}\",\n    \"mirrored_studio\": \"{} (commit {})\",\n    \"active_file\": \"{}\",\n    \"speaker_layout\": \"{}\",\n    \"language_slot\": {},\n    \"playhead_flicks\": {}\n  }}\n}}",
        PLAYER_APP_NAME,
        PLAYER_VERSION,
        MIRRORED_STUDIO_NAME,
        MIRRORED_STUDIO_COMMIT_ANCHOR,
        safe_file,
        speaker_layout_badge(layout),
        language_slot,
        playhead_flicks
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistEntry {
    pub title: String,
    pub duration_seconds: u32,
    pub format_label: String,
}

/// Exported `.m3u8` UTF-8 playlist builder (`Media -> Save Playlist to File...`).
pub fn serialize_playlist_m3u8(entries: &[PlaylistEntry]) -> String {
    let mut out = String::from("#EXTM3U\n");
    for item in entries {
        let sanitized: String = item.title.chars().filter(|c| !c.is_control()).collect();
        let clean_title = if sanitized.trim().is_empty() {
            "Untitled"
        } else {
            sanitized.as_str()
        };
        out.push_str(&format!(
            "#EXTINF:{},{}\n{}\n",
            item.duration_seconds, clean_title, clean_title
        ));
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerFormFactor {
    Desktop,
    TabletIpad,
    MobilePhone,
}

impl PlayerFormFactor {
    pub const fn recommended_width_dip(self) -> f32 {
        match self {
            Self::Desktop => 980.0,
            Self::TabletIpad => 720.0,
            Self::MobilePhone => 390.0,
        }
    }

    pub const fn from_viewport_width(width_dip: f32) -> Self {
        if width_dip.is_nan() || width_dip < 520.0 {
            Self::MobilePhone
        } else if width_dip < 820.0 {
            Self::TabletIpad
        } else {
            Self::Desktop
        }
    }

    pub const fn stacks_deck_vertically(self) -> bool {
        matches!(self, Self::TabletIpad | Self::MobilePhone)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl UiRect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(self, px: f32, py: f32) -> bool {
        self.w >= 0.0
            && self.h >= 0.0
            && self.x.is_finite()
            && self.y.is_finite()
            && self.w.is_finite()
            && self.h.is_finite()
            && px.is_finite()
            && py.is_finite()
            && px >= self.x
            && px <= (self.x + self.w)
            && py >= self.y
            && py <= (self.y + self.h)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerControlId {
    ToggleTopMenu(TopMenuCategory),
    ToggleCascadingSubmenu(TopSubmenuId),
    CloseMenusAndModals,
    OpenModal(PlayerModalDialog),
    OpenFileDialog,
    OpenMultipleFilesDialog,
    ExportAudioFormat(AudioExportFormat),
    SavePlaylistFile,
    SendToEncoderCraft,
    CloseLoadedMedia,
    SelectPlaylistIndex(usize),
    SelectRecentMediaIndex(usize),
    ClearRecentMedia,
    SetPlaybackSpeed(PlaybackSpeedPreset),
    JumpForward10s,
    JumpBackward10s,
    CycleAbLoop,
    PlayPauseToggle,
    StopTransport,
    PreviousTrack,
    NextTrack,
    SelectLanguageDub(u8),
    SelectRoomLayout(SpeakerLayout),
    SetVisualizationMode(StageVisualizationMode),
    VolumeUp,
    VolumeDown,
    ToggleMute,
    ToggleUniversalHermiteDeclip,
    ToggleDockedPlaylist,
    ToggleAdvancedControls,
    ToggleStatusBar,
    ToggleSpatialSpeakerField,
    CycleLoopMode,
    ToggleShuffle,
    ScrubSeekBar,
    FormFactor(PlayerFormFactor),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CascadingMenuEntry {
    Action {
        label: String,
        shortcut: Option<&'static str>,
        control_id: PlayerControlId,
        checked: bool,
    },
    Submenu {
        submenu_id: TopSubmenuId,
        label: &'static str,
        children: Vec<CascadingMenuEntry>,
    },
    DisabledInfo(&'static str),
    Separator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncDisplayMode {
    Auto24Fps,
    Pal25Fps,
    Hfr60Fps,
    Tv120Hz,
    Tv240Hz,
}

impl SyncDisplayMode {
    pub const ALL: [Self; 5] = [
        Self::Auto24Fps,
        Self::Pal25Fps,
        Self::Hfr60Fps,
        Self::Tv120Hz,
        Self::Tv240Hz,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto24Fps => "24 fps Cinema",
            Self::Pal25Fps => "25 fps PAL",
            Self::Hfr60Fps => "60 fps HFR",
            Self::Tv120Hz => "120 Hz TV (QMS)",
            Self::Tv240Hz => "240 Hz TV (QMS)",
        }
    }

    pub const fn frames_per_second(self) -> u64 {
        match self {
            Self::Auto24Fps => 24,
            Self::Pal25Fps => 25,
            Self::Hfr60Fps => 60,
            Self::Tv120Hz => 120,
            Self::Tv240Hz => 240,
        }
    }

    pub const fn earc_lip_sync_offset_ms(self) -> u32 {
        match self {
            Self::Auto24Fps | Self::Pal25Fps | Self::Hfr60Fps => 0,
            Self::Tv120Hz => 42,
            Self::Tv240Hz => 83,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CapillaryMeterBank {
    levels: [f32; 12],
    peaks: [f32; 12],
    attack_coeff: f32,
    release_coeff: f32,
    resting_floor: f32,
}

impl CapillaryMeterBank {
    pub fn new(sample_rate_hz: u32) -> Self {
        let sr = (sample_rate_hz.max(8_000)) as f64;
        let attack_coeff = (-1.0 / (0.005 * sr)).exp() as f32;
        let release_coeff = (-1.0 / (0.280 * sr)).exp() as f32;
        Self {
            levels: [0.03; 12],
            peaks: [0.03; 12],
            attack_coeff,
            release_coeff,
            resting_floor: 0.03,
        }
    }

    pub fn observe_interleaved(&mut self, interleaved: &[f32], channels: usize) {
        let ch_count = channels.min(12);
        if ch_count == 0 {
            return;
        }
        let floor = if self.resting_floor.is_finite() {
            self.resting_floor.clamp(0.0, 1.0)
        } else {
            0.03
        };
        for frame in interleaved.chunks_exact(channels) {
            for (ch, &sample) in frame.iter().enumerate().take(ch_count) {
                let clean_sample = if sample.is_finite() { sample } else { 0.0 };
                let mag = clean_sample.abs().clamp(0.0, 1.0);
                let target = mag.sqrt().max(floor);
                let cur = if self.levels[ch].is_finite() {
                    self.levels[ch].clamp(0.0, 1.0)
                } else {
                    floor
                };
                let coeff = if target > cur {
                    self.attack_coeff
                } else {
                    self.release_coeff
                };
                let next_lvl = (coeff * cur + (1.0 - coeff) * target).clamp(floor, 1.0);
                self.levels[ch] = next_lvl;
                let prev_peak = if self.peaks[ch].is_finite() {
                    self.peaks[ch].clamp(floor, 1.0)
                } else {
                    floor
                };
                if next_lvl > prev_peak {
                    self.peaks[ch] = next_lvl;
                } else {
                    self.peaks[ch] = (prev_peak - 0.0002).max(next_lvl);
                }
            }
        }
        self.levels[ch_count..12].fill(floor);
        self.peaks[ch_count..12].fill(floor);
    }

    pub fn active_levels(&self, layout: SpeakerLayout) -> &[f32] {
        &self.levels[..layout.channel_count().min(12)]
    }

    pub fn active_peaks(&self, layout: SpeakerLayout) -> &[f32] {
        &self.peaks[..layout.channel_count().min(12)]
    }
}

pub trait RustUiBackend {
    fn fill_rounded_rect(&mut self, rect: UiRect, radius: f32, fill: RgbaColor);
    fn stroke_rounded_rect(&mut self, rect: UiRect, radius: f32, stroke: RgbaColor, width: f32);
    fn draw_text(
        &mut self,
        pos: (f32, f32),
        text: &str,
        size_dip: f32,
        color: RgbaColor,
        bold: bool,
    );
    fn draw_rgba_image(&mut self, rect: UiRect, width_px: u32, height_px: u32, opacity: u8);
    fn draw_ribbon_segment(&mut self, p0: (f32, f32), p1: (f32, f32), color: RgbaColor, width: f32);
    fn register_hit_box(&mut self, id: PlayerControlId, rect: UiRect);
}

#[derive(Debug, Clone, PartialEq)]
pub enum RecordedUiCommand {
    SolidQuad {
        rect: UiRect,
        radius: f32,
        fill: RgbaColor,
    },
    BorderQuad {
        rect: UiRect,
        radius: f32,
        stroke: RgbaColor,
    },
    TextRun {
        pos: (f32, f32),
        text: String,
        size_dip: f32,
        color: RgbaColor,
        bold: bool,
    },
    EmblemSprite {
        rect: UiRect,
        opacity: u8,
    },
    RibbonLine {
        p0: (f32, f32),
        p1: (f32, f32),
        color: RgbaColor,
    },
    HitRegion {
        id: PlayerControlId,
        rect: UiRect,
    },
}

#[derive(Debug, Default)]
pub struct HeadlessUiCommandRecorder {
    pub commands: Vec<RecordedUiCommand>,
}

impl HeadlessUiCommandRecorder {
    pub fn hit_test(&self, px: f32, py: f32) -> Option<PlayerControlId> {
        self.commands.iter().rev().find_map(|cmd| match cmd {
            RecordedUiCommand::HitRegion { id, rect } if rect.contains(px, py) => Some(*id),
            _ => None,
        })
    }
}

impl RustUiBackend for HeadlessUiCommandRecorder {
    fn fill_rounded_rect(&mut self, rect: UiRect, radius: f32, fill: RgbaColor) {
        self.commands
            .push(RecordedUiCommand::SolidQuad { rect, radius, fill });
    }

    fn stroke_rounded_rect(&mut self, rect: UiRect, radius: f32, stroke: RgbaColor, _width: f32) {
        self.commands.push(RecordedUiCommand::BorderQuad {
            rect,
            radius,
            stroke,
        });
    }

    fn draw_text(
        &mut self,
        pos: (f32, f32),
        text: &str,
        size_dip: f32,
        color: RgbaColor,
        bold: bool,
    ) {
        self.commands.push(RecordedUiCommand::TextRun {
            pos,
            text: text.to_string(),
            size_dip,
            color,
            bold,
        });
    }

    fn draw_rgba_image(&mut self, rect: UiRect, _width_px: u32, _height_px: u32, opacity: u8) {
        self.commands
            .push(RecordedUiCommand::EmblemSprite { rect, opacity });
    }

    fn draw_ribbon_segment(
        &mut self,
        p0: (f32, f32),
        p1: (f32, f32),
        color: RgbaColor,
        _width: f32,
    ) {
        self.commands
            .push(RecordedUiCommand::RibbonLine { p0, p1, color });
    }

    fn register_hit_box(&mut self, id: PlayerControlId, rect: UiRect) {
        self.commands
            .push(RecordedUiCommand::HitRegion { id, rect });
    }
}

pub fn speaker_channel_labels(layout: SpeakerLayout) -> &'static [&'static str] {
    match layout {
        SpeakerLayout::Stereo2_0 => &["L", "R"],
        SpeakerLayout::Vx2_1 => &["L", "R", ".1"],
        SpeakerLayout::Vx5_1 => &["L", "R", "C", ".1", "Ls", "Rs"],
        SpeakerLayout::Vx7_1_4 => &[
            "L", "R", "C", ".1", "Lss", "Rss", "Lrs", "Rrs", "Ltf", "Rtf", "Ltr", "Rtr",
        ],
        SpeakerLayout::Vx12_0LargeFormat => &[
            "L", "R", "C", "Lss", "Rss", "Lrs", "Rrs", "Cs", "Ltf", "Rtf", "Ltr", "Rtr",
        ],
    }
}

pub fn speaker_layout_badge(layout: SpeakerLayout) -> &'static str {
    match layout {
        SpeakerLayout::Stereo2_0 => "Stereo (2.0)",
        SpeakerLayout::Vx2_1 => "2.1 Surround",
        SpeakerLayout::Vx5_1 => "5.1 Surround",
        SpeakerLayout::Vx7_1_4 => "7.1.4 Spatial",
        SpeakerLayout::Vx12_0LargeFormat => "12.0 Auditorium",
    }
}

impl<S: ByteSource> NativeVxPlayerApp<S> {
    pub fn build_modal_document(&self, dialog: PlayerModalDialog) -> PlayerModalDocument {
        let layout = self.player.speaker_layout();
        let mask = speaker_layout_channel_mask(layout);
        let title_str = self
            .active_media_title
            .as_deref()
            .unwrap_or("No media loaded");
        let eula = evaluate_player_clickwrap_eula_gate(self.clickwrap_eula_accepted, true);

        match dialog {
            PlayerModalDialog::ConvertAndSave => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "Convert or export loaded audio into WAV, MP3, FLAC, OGG, AIFF, multi-channel Broadcast WAV / RF64, or VX-Stage (.vxs).",
                ),
                key_value_rows: vec![
                    ("Source Media", String::from(title_str)),
                    (
                        "Supported Profiles",
                        String::from("WAV · MP3 · FLAC · OGG · AIFF · BWF · .vxs"),
                    ),
                    (
                        "Sample Rates",
                        String::from("44,100 Hz · 48,000 Hz · 96,000 Hz"),
                    ),
                ],
            },
            PlayerModalDialog::OpenNetworkStream => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "Open a remote HTTPS audio stream or arm AES67 L24 24-bit RTP cinema network output.",
                ),
                key_value_rows: vec![(
                    "Supported Protocols",
                    String::from("HTTPS Audio · AES67 RFC 3550 L24 RTP"),
                )],
            },
            PlayerModalDialog::EffectsAndEqualizer => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "5-Band Graphic Equalizer (60 Hz, 230 Hz, 910 Hz, 3.6 kHz, 14 kHz) and optional 2.67 ms Universal C1 Hermite Crest De-Clipper.",
                ),
                key_value_rows: vec![
                    (
                        "Equalizer State",
                        String::from(if self.eq_enabled {
                            "Enabled"
                        } else {
                            "Bypassed"
                        }),
                    ),
                    (
                        "Universal C1 Crest De-Clip",
                        if self.realtime_declip.is_enabled() {
                            format!(
                                "Enabled (2.67 ms @ 48 kHz · {} repaired plateaus)",
                                self.realtime_declip.total_repaired_plateaus()
                            )
                        } else {
                            String::from("Bypassed (0 sample mutations)")
                        },
                    ),
                ],
            },
            PlayerModalDialog::TrackSynchronization => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "705,600,000 Hz Flicks clock lock across 21 cinema, PAL, HFR, 120 Hz, and 240 Hz display rates.",
                ),
                key_value_rows: vec![
                    ("Display Clock", String::from(self.sync_mode.label())),
                    (
                        "eARC Delay Trim",
                        format!(
                            "+{} ms",
                            self.sync_mode
                                .earc_lip_sync_offset_ms()
                                .saturating_add(self.earc_fine_trim_ms)
                        ),
                    ),
                ],
            },
            PlayerModalDialog::MediaInformation => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "General metadata and duration for the active media stream.",
                ),
                key_value_rows: vec![
                    ("Title", String::from(title_str)),
                    (
                        "Playlist Count",
                        format!("{} track(s)", self.playlist.len()),
                    ),
                ],
            },
            PlayerModalDialog::CodecInformation => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "Active audio decoder stream, WAVE_FORMAT_EXTENSIBLE channel mask, and bounded 2-tile rolling RAM telemetry.",
                ),
                key_value_rows: vec![
                    (
                        "Speaker Mode",
                        format!(
                            "{} ({} ch · Mask 0x{:08X})",
                            speaker_layout_badge(layout),
                            layout.channel_count(),
                            mask
                        ),
                    ),
                    ("Timebase", String::from("705,600,000 Hz Flicks")),
                    (
                        "Smart-WAV VXD1",
                        String::from("Partition-of-Unity (65,535 == 1.0) Compatible"),
                    ),
                    ("RAM Window", String::from("2 Rolling Tiles (< 4.0 MB Cap)")),
                ],
            },
            PlayerModalDialog::Preferences => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "Default speaker layout, file associations (.vxs, .wav, .mp3, .flac, .ogg, .aiff), and standalone desktop bundle export.",
                ),
                key_value_rows: vec![
                    ("Default Output", String::from(speaker_layout_badge(layout))),
                    (
                        "Desktop Bundle",
                        String::from("Linux · macOS · Windows (Phase 1 Direct)"),
                    ),
                    (
                        "Mobile Store Specs",
                        String::from("iPadOS · iOS · Android (Phase 2 Pre-Wired)"),
                    ),
                ],
            },
            PlayerModalDialog::PlayerHelpAndShortcuts => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "Drag and drop audio onto the window or use Media -> Open File (Ctrl+O). Convert or export audio via Media -> Convert / Save (Ctrl+R) or Media -> Export Audio As.",
                ),
                key_value_rows: vec![
                    ("Space / S", String::from("Play / Pause · Stop")),
                    ("P / N", String::from("Previous / Next Track")),
                    ("Left / Right", String::from("Jump -10s / +10s")),
                    ("[ / ] / =", String::from("Slower / Faster / 1.00x Speed")),
                    (
                        "Ctrl+L / Ctrl+E",
                        String::from("Docked Playlist · Equalizer"),
                    ),
                ],
            },
            PlayerModalDialog::VectraCraftVxStudioIntegration => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: format!(
                    "Mirrors {} (commit {}, CraftRig v0.8.0 verified): shared Smart-WAV (VXD1) and .vxs Dual-Codec files, 705.6 MHz Flicks clock, WarmClusterSolidTheme GPUI tokens, and encoderCraft JSON-RPC queue.",
                    MIRRORED_STUDIO_NAME, MIRRORED_STUDIO_COMMIT_ANCHOR
                ),
                key_value_rows: vec![
                    ("Active Media", String::from(title_str)),
                    (
                        "Cursor Flicks",
                        format!("{}", self.player.playhead_flicks()),
                    ),
                    (
                        "Companion Daemon",
                        String::from("encoderCraft (127.0.0.1:8998)"),
                    ),
                    (
                        "Plugin Ecosystem",
                        String::from("CLAP 0.2 · VST3 · AUv2 · ARA 2.3"),
                    ),
                ],
            },
            PlayerModalDialog::LegalVcsalAndEulaNotices => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: format!(
                    "Governed by {} (Sections 1-7) and LICENSE-COMMERCIAL.md under the Intentional-Friction Peace Philosophy, paired with First-Launch Clickwrap EULA creator rights attestation and zero GPL-2.0 / LGPL-2.1 code.",
                    MIRRORED_LICENSE_ID
                ),
                key_value_rows: vec![
                    (
                        "Source-Available License",
                        String::from("VCSAL-1.0 (Sections 1-7)"),
                    ),
                    (
                        "Commercial License",
                        String::from("LICENSE-COMMERCIAL.md & PRIOR_ART_AND_INNOVATION_LEDGER.md"),
                    ),
                    ("Clickwrap EULA Gate", format!("{:?}", eula)),
                    (
                        "Clean-Room Stack",
                        String::from("Permissive MIT/Apache-2.0 Rust; Zero GPL/LGPL Code"),
                    ),
                ],
            },
            PlayerModalDialog::AboutVectraCraftVxPlayer => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: format!(
                    "{} v{} — Unified 6-Platform Companion Player mirrored to {} (commit {}).",
                    PLAYER_APP_NAME,
                    PLAYER_VERSION,
                    MIRRORED_STUDIO_NAME,
                    MIRRORED_STUDIO_COMMIT_ANCHOR
                ),
                key_value_rows: vec![
                    (
                        "Formats",
                        String::from("WAV · MP3 · FLAC · OGG · AIFF · BWF · .vxs"),
                    ),
                    (
                        "Speaker Modes",
                        String::from("Stereo · 2.1 · 5.1 · 7.1.4 · 12.0"),
                    ),
                    (
                        "Safety",
                        String::from("100% Safe Rust (#![forbid(unsafe_code)])"),
                    ),
                    (
                        "Author",
                        String::from("Robert Malcolm Sawin III · VectraCraft"),
                    ),
                ],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        PlayerError, VxStagePlayer, build_synthetic_vxs_test_fixture, encode_stereo_wav_24bit,
        import_simple_audio_bytes, run_unified_player_self_verification,
    };

    #[test]
    fn menus_and_modals_all_19_pub_fns_and_boundary_invariants() -> Result<(), PlayerError> {
        let top_labels: Vec<&'static str> =
            TopMenuCategory::ALL.iter().map(|c| c.label()).collect();
        assert_eq!(
            top_labels,
            vec!["Media", "Playback", "Audio", "Tools", "View", "Help"]
        );

        for (sub, expected) in [
            (TopSubmenuId::OpenRecentMedia, "Open Recent Media"),
            (TopSubmenuId::ExportAudioAs, "Export Audio As"),
            (
                TopSubmenuId::VectraCraftVxStudioBridge,
                "VectraCraft VX Studio",
            ),
            (TopSubmenuId::TitleAndQueue, "Title / Queue"),
            (TopSubmenuId::PlaybackSpeed, "Speed"),
            (TopSubmenuId::AudioTrack, "Audio Track"),
            (TopSubmenuId::AudioChannels, "Audio Channels"),
            (TopSubmenuId::AudioVisualizations, "Visualizations"),
        ] {
            assert_eq!(sub.label(), expected);
        }

        let exts: Vec<&'static str> = AudioExportFormat::ALL
            .iter()
            .map(|fmt| {
                assert!(!fmt.menu_label().is_empty());
                fmt.file_extension()
            })
            .collect();
        assert_eq!(exts, ["wav", "mp3", "flac", "ogg", "aiff", "wav", "vxs"]);
        for sp in PlaybackSpeedPreset::ALL {
            assert!(sp.multiplier() >= 0.50 && sp.multiplier() <= 1.50 && !sp.label().is_empty());
        }
        assert_eq!(LoopRepeatMode::Off.next(), LoopRepeatMode::RepeatAll);
        assert_eq!(LoopRepeatMode::RepeatAll.next(), LoopRepeatMode::RepeatOne);
        assert_eq!(LoopRepeatMode::RepeatOne.next(), LoopRepeatMode::Off);
        assert_eq!(LoopRepeatMode::RepeatOne.label(), "Loop: One");
        assert_eq!(
            evaluate_player_clickwrap_eula_gate(true, true),
            ClickwrapEulaGateDecision::AllowSession
        );
        for (eula_ok, rights_ok) in [(true, false), (false, true), (false, false)] {
            assert_eq!(
                evaluate_player_clickwrap_eula_gate(eula_ok, rights_ok),
                ClickwrapEulaGateDecision::RequireFirstLaunchClickwrapReview
            );
        }
        let rpc = build_encodercraft_queue_submit_json(
            "Cue\"01\\Master\n\r\0.vxs",
            SpeakerLayout::Vx7_1_4,
            2,
            705_600_000,
        );
        assert!(rpc.contains("\"active_file\": \"Cue01Master.vxs\""));
        assert!(rpc.contains("\"speaker_layout\": \"7.1.4 Spatial\""));
        assert!(rpc.contains("\"language_slot\": 2") && rpc.contains("705600000"));
        let e1 = PlaylistEntry {
            title: String::from("Take01\r\n#EXTVLCOPT:rogue\n/etc/passwd"),
            duration_seconds: 95,
            format_label: String::from("WAV"),
        };
        let e2 = PlaylistEntry {
            title: String::from("\r\n\0"),
            duration_seconds: 12,
            format_label: String::from("WAV"),
        };
        let m3u8 = serialize_playlist_m3u8(&[e1, e2]);
        assert_eq!(
            m3u8.lines().collect::<Vec<_>>(),
            [
                "#EXTM3U",
                "#EXTINF:95,Take01#EXTVLCOPT:rogue/etc/passwd",
                "Take01#EXTVLCOPT:rogue/etc/passwd",
                "#EXTINF:12,Untitled",
                "Untitled",
            ]
        );

        for (w, expected_ff) in [
            (f32::NAN, PlayerFormFactor::MobilePhone),
            (-50.0, PlayerFormFactor::MobilePhone),
            (519.9, PlayerFormFactor::MobilePhone),
            (520.0, PlayerFormFactor::TabletIpad),
            (819.9, PlayerFormFactor::TabletIpad),
            (820.0, PlayerFormFactor::Desktop),
        ] {
            assert_eq!(PlayerFormFactor::from_viewport_width(w), expected_ff);
        }
        assert!(PlayerFormFactor::MobilePhone.stacks_deck_vertically());
        assert!(PlayerFormFactor::TabletIpad.stacks_deck_vertically());
        assert!(!PlayerFormFactor::Desktop.stacks_deck_vertically());
        assert_eq!(PlayerFormFactor::Desktop.recommended_width_dip(), 980.0);

        let rect = UiRect::new(10.0, 20.0, 100.0, 50.0);
        assert!(rect.contains(10.0, 20.0) && rect.contains(110.0, 70.0));
        assert!(UiRect::new(10.0, 20.0, 0.0, 0.0).contains(10.0, 20.0));
        assert!(!rect.contains(9.99, 20.0) && !rect.contains(110.01, 70.0));
        assert!(!rect.contains(f32::NAN, 25.0));
        assert!(!UiRect::new(10.0, 20.0, -5.0, 50.0).contains(8.0, 25.0));

        let mut recorder = HeadlessUiCommandRecorder::default();
        recorder.register_hit_box(PlayerControlId::StopTransport, rect);
        recorder.register_hit_box(
            PlayerControlId::PlayPauseToggle,
            UiRect::new(20.0, 30.0, 20.0, 20.0),
        );
        assert_eq!(
            recorder.hit_test(25.0, 35.0),
            Some(PlayerControlId::PlayPauseToggle)
        );
        assert_eq!(
            recorder.hit_test(105.0, 65.0),
            Some(PlayerControlId::StopTransport)
        );

        let offsets: Vec<(u64, u32, &'static str)> = SyncDisplayMode::ALL
            .iter()
            .map(|m| {
                (
                    m.frames_per_second(),
                    m.earc_lip_sync_offset_ms(),
                    m.label(),
                )
            })
            .collect();
        assert_eq!(
            [
                (offsets[0].0, offsets[0].1),
                (offsets[3].0, offsets[3].1),
                (offsets[4].0, offsets[4].1)
            ],
            [(24, 0), (120, 42), (240, 83)]
        );
        let mut meters = CapillaryMeterBank::new(48_000);
        meters.observe_interleaved(&[0.9, 0.9], 0);
        assert_eq!(
            meters.active_levels(SpeakerLayout::Stereo2_0),
            &[0.03, 0.03]
        );
        meters.observe_interleaved(&[f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.81], 2);
        for &v in meters.active_levels(SpeakerLayout::Stereo2_0) {
            assert!(v.is_finite() && (0.03..=1.0).contains(&v));
        }
        for &v in meters.active_peaks(SpeakerLayout::Stereo2_0) {
            assert!(v.is_finite() && (0.03..=1.0).contains(&v));
        }
        let ch1_burst = meters.active_levels(SpeakerLayout::Stereo2_0)[1];
        meters.observe_interleaved(&[0.0, 0.0], 2);
        let ch1_decay = meters.active_levels(SpeakerLayout::Stereo2_0)[1];
        assert!(ch1_burst > 0.03 && ch1_decay < ch1_burst && ch1_decay >= 0.03);
        use SpeakerLayout::{Stereo2_0, Vx2_1, Vx5_1, Vx7_1_4, Vx12_0LargeFormat};
        for layout in [Stereo2_0, Vx2_1, Vx5_1, Vx7_1_4, Vx12_0LargeFormat] {
            assert_eq!(speaker_channel_labels(layout).len(), layout.channel_count());
            assert!(!speaker_layout_badge(layout).is_empty());
        }
        let vxs = build_synthetic_vxs_test_fixture()?;
        let mut app = NativeVxPlayerApp::new_idle(VxStagePlayer::open(vxs, 48_000, Vx5_1)?);
        app.earc_fine_trim_ms = u32::MAX;
        app.sync_mode = SyncDisplayMode::Tv240Hz;
        use PlayerModalDialog::{
            AboutVectraCraftVxPlayer, CodecInformation, ConvertAndSave, EffectsAndEqualizer,
            LegalVcsalAndEulaNotices, MediaInformation, OpenNetworkStream, PlayerHelpAndShortcuts,
            Preferences, TrackSynchronization, VectraCraftVxStudioIntegration,
        };
        for dlg in [
            ConvertAndSave,
            OpenNetworkStream,
            EffectsAndEqualizer,
            TrackSynchronization,
            MediaInformation,
            CodecInformation,
            Preferences,
            PlayerHelpAndShortcuts,
            VectraCraftVxStudioIntegration,
            LegalVcsalAndEulaNotices,
            AboutVectraCraftVxPlayer,
        ] {
            let doc = app.build_modal_document(dlg);
            assert!(doc.title == dlg.title() && !doc.primary_summary.is_empty());
            assert!(!doc.key_value_rows.is_empty());
        }
        Ok(())
    }

    #[test]
    fn clickwrap_eula_gate_blocks_transport_and_empty_submenu_renders_disabled_hint()
    -> Result<(), PlayerError> {
        let player = VxStagePlayer::open(
            build_synthetic_vxs_test_fixture()?,
            48_000,
            SpeakerLayout::Stereo2_0,
        )?;
        let mut app = NativeVxPlayerApp::new_idle(player);
        app.handle_control_action(PlayerControlId::ToggleTopMenu(TopMenuCategory::Media))?;
        app.handle_control_action(PlayerControlId::ToggleCascadingSubmenu(
            TopSubmenuId::OpenRecentMedia,
        ))?;
        let mut rec = HeadlessUiCommandRecorder::default();
        app.render_native_ui(&mut rec);
        assert!(rec.commands.iter().any(|cmd| {
            matches!(cmd, RecordedUiCommand::TextRun { text, .. } if text == "No recent media")
        }));

        let wav = encode_stereo_wav_24bit(&vec![0.5f32; 128], 48_000, false);
        app.load_imported_audio_bytes("Clip.wav", &wav)?;
        app.clickwrap_eula_accepted = false;
        app.handle_control_action(PlayerControlId::PlayPauseToggle)?;
        assert!(!app.playing);
        assert_eq!(
            app.active_modal,
            Some(PlayerModalDialog::LegalVcsalAndEulaNotices)
        );

        app.playing = true;
        let mut blocked_buf = [1.0f32; 32];
        app.step_audio_block(&mut blocked_buf)?;
        assert!(blocked_buf.iter().all(|&s| s == 0.0));

        app.clickwrap_eula_accepted = true;
        app.volume_gain = f32::NAN;
        app.handle_control_action(PlayerControlId::VolumeUp)?;
        assert!((app.volume_gain - 1.05).abs() < 1e-6);
        let mut live_buf = [0.0f32; 64];
        app.step_audio_block(&mut live_buf)?;
        assert!(live_buf.iter().any(|&s| s.abs() > 0.1));
        app.handle_control_action(PlayerControlId::StopTransport)?;
        assert_eq!(
            app.meters.active_levels(SpeakerLayout::Stereo2_0),
            &[0.03, 0.03]
        );
        Ok(())
    }

    #[test]
    fn inline_smoke_alarm_unified_player_and_wav_chunk_boundary() -> Result<(), PlayerError> {
        run_unified_player_self_verification()?;
        let emblem_rgba = crate::decode_embedded_emblem_rgba(255)?;
        assert_eq!(emblem_rgba.len(), 192 * 192 * 4);
        assert!(emblem_rgba.iter().skip(3).step_by(4).any(|&a| a > 0));

        let min_vxs =
            crate::write_vxs_container(0, 24, 1, crate::DEFAULT_TILE_SPAN_FLICKS, &[], &[])?;
        assert_eq!(min_vxs.len(), 62);
        assert!(import_simple_audio_bytes(&min_vxs[..43]).is_err());
        assert!(matches!(
            import_simple_audio_bytes(&min_vxs)?,
            crate::SimpleImportedAsset::VxStageContainer(_)
        ));
        let mut rf64_cur = std::io::Cursor::new(Vec::new());
        let mut player = VxStagePlayer::open(
            build_synthetic_vxs_test_fixture()?,
            48_000,
            SpeakerLayout::Stereo2_0,
        )?;
        crate::export_theatrical_bwf_rf64_wav(&mut player, &mut rf64_cur, 32, &[0x11u8; 64], true)?;
        match import_simple_audio_bytes(rf64_cur.get_ref())? {
            crate::SimpleImportedAsset::LinearWav(c) => {
                assert!(c.summary.is_rf64_wav && c.summary.total_frames == 32);
            }
            crate::SimpleImportedAsset::VxStageContainer(_) => return Err(PlayerError::BadMagic),
        }
        let wav = encode_stereo_wav_24bit(&vec![0.25f32; 128], 48_000, true);
        match import_simple_audio_bytes(&wav)? {
            crate::SimpleImportedAsset::LinearWav(c) => {
                assert_eq!(c.summary.channels, 2);
                assert_eq!(
                    (c.summary.sample_rate_hz, c.summary.total_frames),
                    (48_000, 64)
                );
                assert!(c.summary.has_vxd1_smart_wav);
            }
            crate::SimpleImportedAsset::VxStageContainer(_) => return Err(PlayerError::BadMagic),
        }
        Ok(())
    }
}
