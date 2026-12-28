// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

use crate::{
    AudioExportFormat, ByteSource, CapillaryMeterBank, CascadingMenuEntry, EMBEDDED_EMBLEM_HEIGHT,
    EMBEDDED_EMBLEM_WIDTH, FLICKS_PER_SECOND, LoopRepeatMode, PLAYER_APP_NAME,
    PLAYER_LABEL_UNIVERSAL_HERMITE_DECLIP, PlaybackSpeedPreset, PlayerControlId, PlayerError,
    PlayerFormFactor, PlayerModalDialog, PlaylistEntry, RustUiBackend, SimpleImportedAsset,
    SimpleImportedAudioSummary, SimpleImportedPcmClip, SpeakerLayout, StageVisualizationMode,
    SyncDisplayMode, TopMenuCategory, TopSubmenuId, UiRect, VxPlayerRealtimeDeclipBank,
    VxStagePlayer, WarmClusterSolidTheme, import_simple_audio_bytes, speaker_channel_labels,
    speaker_layout_badge,
};

// ============================================================================
// SECTION 8C: NativeVxPlayerApp Controller & Zero-Blur Solid Quad Renderer
// ============================================================================

/// Native Rust **VectraCraft VX Player** controller following VLC's clean idle startup,
/// 6-category top cascading menu bar (`Media`, `Playback`, `Audio`, `Tools`, `View`, `Help`),
/// docked Playlist, 5-band Equalizer, multi-format `WAV`/`MP3`/`FLAC`/`OGG`/`AIFF`/`BWF`/`.vxs`
/// export options, and mirrored `VectraCraft VX Studio` Help / Legal (`VCSAL-1.0`) / About dialogs.
pub struct NativeVxPlayerApp<S: ByteSource> {
    pub player: VxStagePlayer<S>,
    pub theme: WarmClusterSolidTheme,
    pub form_factor: PlayerFormFactor,
    pub sync_mode: SyncDisplayMode,
    pub speed_preset: PlaybackSpeedPreset,
    pub loop_mode: LoopRepeatMode,
    pub shuffle_enabled: bool,
    pub vis_mode: StageVisualizationMode,
    pub earc_fine_trim_ms: u32,
    pub meters: CapillaryMeterBank,
    pub media_loaded: bool,
    pub playing: bool,
    pub muted: bool,
    pub volume_gain: f32, // 0.0 ..= 1.25 (VLC 0%..125%)
    pub eq_enabled: bool,
    pub eq_bands_db: [f32; 5],
    pub realtime_declip: VxPlayerRealtimeDeclipBank,
    pub playlist: Vec<PlaylistEntry>,
    pub current_playlist_index: Option<usize>,
    pub recent_media: Vec<String>,
    pub docked_playlist_open: bool,
    pub advanced_controls_open: bool,
    pub status_bar_visible: bool,
    pub spatial_field_open: bool,
    pub open_top_menu: Option<TopMenuCategory>,
    pub open_submenu: Option<TopSubmenuId>,
    pub active_modal: Option<PlayerModalDialog>,
    pub clickwrap_eula_accepted: bool,
    pub imported_pcm_clip: Option<SimpleImportedPcmClip>,
    pub active_media_title: Option<String>,
}

impl<S: ByteSource> NativeVxPlayerApp<S> {
    /// Starts in clean VLC-style Idle state (`media_loaded = false`, `active_media_title = None`,
    /// zero pre-loaded demo clutter). Pass `Some("Master.vxs")` only when opening a file directly
    /// via OS file-association double-click (`vectracraft-vx-player Master.vxs`).
    pub fn new_idle(player: VxStagePlayer<S>) -> Self {
        let sr = player.sample_rate_hz;
        Self {
            player,
            theme: WarmClusterSolidTheme::canonical(),
            form_factor: PlayerFormFactor::Desktop,
            sync_mode: SyncDisplayMode::Auto24Fps,
            speed_preset: PlaybackSpeedPreset::Normal1_00x,
            loop_mode: LoopRepeatMode::Off,
            shuffle_enabled: false,
            vis_mode: StageVisualizationMode::AutoEmblemIdleWaveformActive,
            earc_fine_trim_ms: 0,
            meters: CapillaryMeterBank::new(sr),
            media_loaded: false,
            playing: false,
            muted: false,
            volume_gain: 1.0,
            eq_enabled: false,
            eq_bands_db: [0.0; 5],
            realtime_declip: VxPlayerRealtimeDeclipBank::new(),
            playlist: Vec::new(),
            current_playlist_index: None,
            recent_media: Vec::new(),
            docked_playlist_open: false,
            advanced_controls_open: false,
            status_bar_visible: true,
            spatial_field_open: false,
            open_top_menu: None,
            open_submenu: None,
            active_modal: None,
            clickwrap_eula_accepted: true,
            imported_pcm_clip: None,
            active_media_title: None,
        }
    }

    /// Convenience constructor when launching directly from an OS `.vxs` file association.
    pub fn new_with_opened_file(player: VxStagePlayer<S>, opened_file_title: &str) -> Self {
        let mut app = Self::new_idle(player);
        app.open_vxs_stream_title(opened_file_title);
        app
    }

    pub fn open_vxs_stream_title(&mut self, title: &str) {
        let dur_sec = (self.player.manifest().duration_flicks / FLICKS_PER_SECOND) as u32;
        self.realtime_declip.reset();
        self.media_loaded = true;
        self.imported_pcm_clip = None;
        self.active_media_title = Some(title.to_string());
        if !self.recent_media.iter().any(|x| x == title) {
            self.recent_media.insert(0, title.to_string());
            self.recent_media.truncate(8);
        }
        self.playlist.push(PlaylistEntry {
            title: title.to_string(),
            duration_seconds: dur_sec,
            format_label: String::from("VX-Stage (.vxs)"),
        });
        self.current_playlist_index = Some(self.playlist.len() - 1);
    }

    pub fn load_imported_audio_bytes(
        &mut self,
        file_title: &str,
        raw_bytes: &[u8],
    ) -> Result<SimpleImportedAudioSummary, PlayerError> {
        match import_simple_audio_bytes(raw_bytes)? {
            SimpleImportedAsset::LinearWav(mut clip) => {
                clip.cursor_frame = 0;
                self.realtime_declip.reset();
                let summary = clip.summary;
                let dur_sec =
                    (summary.total_frames / (summary.sample_rate_hz.max(1) as u64)) as u32;
                self.imported_pcm_clip = Some(clip);
                self.media_loaded = true;
                self.active_media_title = Some(file_title.to_string());
                if !self.recent_media.iter().any(|x| x == file_title) {
                    self.recent_media.insert(0, file_title.to_string());
                    self.recent_media.truncate(8);
                }
                self.playlist.push(PlaylistEntry {
                    title: file_title.to_string(),
                    duration_seconds: dur_sec,
                    format_label: String::from("WAV PCM"),
                });
                self.current_playlist_index = Some(self.playlist.len() - 1);
                Ok(summary)
            }
            SimpleImportedAsset::VxStageContainer(summary) => {
                self.open_vxs_stream_title(file_title);
                self.player.seek_to_flicks(0)?;
                Ok(summary)
            }
        }
    }

    fn refresh_transport_sync(&mut self) {
        let delay = self
            .sync_mode
            .earc_lip_sync_offset_ms()
            .saturating_add(self.earc_fine_trim_ms);
        self.player
            .set_transport_sync(self.speed_preset.multiplier(), delay);
    }

    /// Builds the complete 6-menu VLC-faithful top menu bar (`Media`, `Playback`, `Audio`,
    /// `Tools`, `View`, `Help`) with multi-format `Export Audio As ▸` (`WAV`, `MP3`, `FLAC`,
    /// `OGG`, `AIFF`, `Broadcast WAV`, `VX-Stage .vxs`) and zero demo entries.
    pub fn build_top_cascading_menubar(&self) -> Vec<(TopMenuCategory, Vec<CascadingMenuEntry>)> {
        let layout = self.player.speaker_layout();
        let lang = self.player.active_language_slot;

        let recent_children: Vec<CascadingMenuEntry> = if self.recent_media.is_empty() {
            vec![CascadingMenuEntry::DisabledInfo("No recent media")]
        } else {
            let mut list: Vec<CascadingMenuEntry> = self
                .recent_media
                .iter()
                .enumerate()
                .map(|(idx, name)| CascadingMenuEntry::Action {
                    label: name.clone(),
                    shortcut: None,
                    control_id: PlayerControlId::SelectPlaylistIndex(idx),
                    checked: false,
                })
                .collect();
            list.push(CascadingMenuEntry::Separator);
            list.push(CascadingMenuEntry::Action {
                label: String::from("Clear Recent Media"),
                shortcut: None,
                control_id: PlayerControlId::ClearRecentMedia,
                checked: false,
            });
            list
        };

        let export_children: Vec<CascadingMenuEntry> = AudioExportFormat::ALL
            .iter()
            .map(|&fmt| CascadingMenuEntry::Action {
                label: String::from(fmt.menu_label()),
                shortcut: None,
                control_id: PlayerControlId::ExportAudioFormat(fmt),
                checked: false,
            })
            .collect();

        let media_menu = vec![
            CascadingMenuEntry::Action {
                label: String::from("Open File..."),
                shortcut: Some("Ctrl+O"),
                control_id: PlayerControlId::OpenFileDialog,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Open Multiple Files..."),
                shortcut: Some("Ctrl+Shift+O"),
                control_id: PlayerControlId::OpenMultipleFilesDialog,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Open Network Stream..."),
                shortcut: Some("Ctrl+N"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::OpenNetworkStream),
                checked: false,
            },
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::OpenRecentMedia,
                label: TopSubmenuId::OpenRecentMedia.label(),
                children: recent_children,
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("Convert / Save..."),
                shortcut: Some("Ctrl+R"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::ConvertAndSave),
                checked: false,
            },
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::ExportAudioAs,
                label: TopSubmenuId::ExportAudioAs.label(),
                children: export_children,
            },
            CascadingMenuEntry::Action {
                label: String::from("Save Playlist to File..."),
                shortcut: Some("Ctrl+Y"),
                control_id: PlayerControlId::SavePlaylistFile,
                checked: false,
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::VectraCraftVxStudioBridge,
                label: TopSubmenuId::VectraCraftVxStudioBridge.label(),
                children: vec![
                    CascadingMenuEntry::Action {
                        label: String::from("Open Media in VectraCraft VX Studio..."),
                        shortcut: None,
                        control_id: PlayerControlId::OpenModal(
                            PlayerModalDialog::VectraCraftVxStudioIntegration,
                        ),
                        checked: false,
                    },
                    CascadingMenuEntry::Action {
                        label: String::from("Send Job to encoderCraft Queue..."),
                        shortcut: None,
                        control_id: PlayerControlId::SendToEncoderCraft,
                        checked: false,
                    },
                    CascadingMenuEntry::Action {
                        label: String::from("OS File Associations & Bundles..."),
                        shortcut: None,
                        control_id: PlayerControlId::OpenModal(PlayerModalDialog::Preferences),
                        checked: false,
                    },
                ],
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("Close Media"),
                shortcut: Some("Ctrl+W"),
                control_id: PlayerControlId::CloseLoadedMedia,
                checked: false,
            },
        ];

        let queue_children: Vec<CascadingMenuEntry> = if self.playlist.is_empty() {
            vec![CascadingMenuEntry::DisabledInfo("Playlist is empty")]
        } else {
            self.playlist
                .iter()
                .enumerate()
                .map(|(idx, item)| CascadingMenuEntry::Action {
                    label: item.title.clone(),
                    shortcut: None,
                    control_id: PlayerControlId::SelectPlaylistIndex(idx),
                    checked: self.current_playlist_index == Some(idx),
                })
                .collect()
        };

        let playback_menu = vec![
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::TitleAndQueue,
                label: TopSubmenuId::TitleAndQueue.label(),
                children: queue_children,
            },
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::PlaybackSpeed,
                label: TopSubmenuId::PlaybackSpeed.label(),
                children: PlaybackSpeedPreset::ALL
                    .iter()
                    .map(|&sp| CascadingMenuEntry::Action {
                        label: String::from(sp.label()),
                        shortcut: None,
                        control_id: PlayerControlId::SetPlaybackSpeed(sp),
                        checked: sp == self.speed_preset,
                    })
                    .collect(),
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("Jump Forward (+10s)"),
                shortcut: Some("Right"),
                control_id: PlayerControlId::JumpForward10s,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Jump Backward (-10s)"),
                shortcut: Some("Left"),
                control_id: PlayerControlId::JumpBackward10s,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Set / Clear A-B Loop"),
                shortcut: Some("Shift+L"),
                control_id: PlayerControlId::CycleAbLoop,
                checked: false,
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("Play / Pause"),
                shortcut: Some("Space"),
                control_id: PlayerControlId::PlayPauseToggle,
                checked: self.playing,
            },
            CascadingMenuEntry::Action {
                label: String::from("Stop"),
                shortcut: Some("S"),
                control_id: PlayerControlId::StopTransport,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Previous"),
                shortcut: Some("P"),
                control_id: PlayerControlId::PreviousTrack,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Next"),
                shortcut: Some("N"),
                control_id: PlayerControlId::NextTrack,
                checked: false,
            },
        ];

        let audio_menu = vec![
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::AudioTrack,
                label: TopSubmenuId::AudioTrack.label(),
                children: vec![
                    CascadingMenuEntry::Action {
                        label: String::from("Track 1 — Primary / English"),
                        shortcut: None,
                        control_id: PlayerControlId::SelectLanguageDub(0),
                        checked: lang == 0,
                    },
                    CascadingMenuEntry::Action {
                        label: String::from("Track 2 — Spanish Stream"),
                        shortcut: None,
                        control_id: PlayerControlId::SelectLanguageDub(1),
                        checked: lang == 1,
                    },
                    CascadingMenuEntry::Action {
                        label: String::from("Track 3 — Japanese Stream"),
                        shortcut: None,
                        control_id: PlayerControlId::SelectLanguageDub(2),
                        checked: lang == 2,
                    },
                ],
            },
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::AudioChannels,
                label: TopSubmenuId::AudioChannels.label(),
                children: [
                    SpeakerLayout::Stereo2_0,
                    SpeakerLayout::Vx2_1,
                    SpeakerLayout::Vx5_1,
                    SpeakerLayout::Vx7_1_4,
                    SpeakerLayout::Vx12_0LargeFormat,
                ]
                .iter()
                .map(|&rm| CascadingMenuEntry::Action {
                    label: String::from(speaker_layout_badge(rm)),
                    shortcut: None,
                    control_id: PlayerControlId::SelectRoomLayout(rm),
                    checked: rm == layout,
                })
                .collect(),
            },
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::AudioVisualizations,
                label: TopSubmenuId::AudioVisualizations.label(),
                children: vec![
                    CascadingMenuEntry::Action {
                        label: String::from("Automatic (Emblem Idle / Waveform Active)"),
                        shortcut: None,
                        control_id: PlayerControlId::SetVisualizationMode(
                            StageVisualizationMode::AutoEmblemIdleWaveformActive,
                        ),
                        checked: self.vis_mode
                            == StageVisualizationMode::AutoEmblemIdleWaveformActive,
                    },
                    CascadingMenuEntry::Action {
                        label: String::from("Always Show Waveform Scope"),
                        shortcut: None,
                        control_id: PlayerControlId::SetVisualizationMode(
                            StageVisualizationMode::AlwaysWaveformScope,
                        ),
                        checked: self.vis_mode == StageVisualizationMode::AlwaysWaveformScope,
                    },
                    CascadingMenuEntry::Action {
                        label: String::from("Minimal Emblem Stage"),
                        shortcut: None,
                        control_id: PlayerControlId::SetVisualizationMode(
                            StageVisualizationMode::MinimalEmblemStage,
                        ),
                        checked: self.vis_mode == StageVisualizationMode::MinimalEmblemStage,
                    },
                ],
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("Increase Volume"),
                shortcut: Some("Up"),
                control_id: PlayerControlId::VolumeUp,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Decrease Volume"),
                shortcut: Some("Down"),
                control_id: PlayerControlId::VolumeDown,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Mute"),
                shortcut: Some("M"),
                control_id: PlayerControlId::ToggleMute,
                checked: self.muted,
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from(PLAYER_LABEL_UNIVERSAL_HERMITE_DECLIP),
                shortcut: Some("Ctrl+Shift+D"),
                control_id: PlayerControlId::ToggleUniversalHermiteDeclip,
                checked: self.realtime_declip.is_enabled(),
            },
        ];

        let tools_menu = vec![
            CascadingMenuEntry::Action {
                label: String::from("Effects and Filters..."),
                shortcut: Some("Ctrl+E"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::EffectsAndEqualizer),
                checked: self.eq_enabled,
            },
            CascadingMenuEntry::Action {
                label: String::from(PLAYER_LABEL_UNIVERSAL_HERMITE_DECLIP),
                shortcut: Some("Ctrl+Shift+D"),
                control_id: PlayerControlId::ToggleUniversalHermiteDeclip,
                checked: self.realtime_declip.is_enabled(),
            },
            CascadingMenuEntry::Action {
                label: String::from("Track Synchronization..."),
                shortcut: None,
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::TrackSynchronization),
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Media Information..."),
                shortcut: Some("Ctrl+I"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::MediaInformation),
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Codec Information..."),
                shortcut: Some("Ctrl+J"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::CodecInformation),
                checked: false,
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("Preferences..."),
                shortcut: Some("Ctrl+P"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::Preferences),
                checked: false,
            },
        ];

        let view_menu = vec![
            CascadingMenuEntry::Action {
                label: String::from("Docked Playlist"),
                shortcut: Some("Ctrl+L"),
                control_id: PlayerControlId::ToggleDockedPlaylist,
                checked: self.docked_playlist_open,
            },
            CascadingMenuEntry::Action {
                label: String::from("Advanced Controls"),
                shortcut: None,
                control_id: PlayerControlId::ToggleAdvancedControls,
                checked: self.advanced_controls_open,
            },
            CascadingMenuEntry::Action {
                label: String::from("Status Bar"),
                shortcut: None,
                control_id: PlayerControlId::ToggleStatusBar,
                checked: self.status_bar_visible,
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("Spatial Speaker Field"),
                shortcut: None,
                control_id: PlayerControlId::ToggleSpatialSpeakerField,
                checked: self.spatial_field_open,
            },
        ];

        let help_menu = vec![
            CascadingMenuEntry::Action {
                label: String::from("Help & Keyboard Shortcuts..."),
                shortcut: Some("F1"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::PlayerHelpAndShortcuts),
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("VectraCraft VX Studio Integration..."),
                shortcut: None,
                control_id: PlayerControlId::OpenModal(
                    PlayerModalDialog::VectraCraftVxStudioIntegration,
                ),
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Legal, VCSAL-1.0 License & EULA..."),
                shortcut: None,
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::LegalVcsalAndEulaNotices),
                checked: false,
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("About VectraCraft VX Player..."),
                shortcut: Some("Shift+F1"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::AboutVectraCraftVxPlayer),
                checked: false,
            },
        ];

        vec![
            (TopMenuCategory::Media, media_menu),
            (TopMenuCategory::Playback, playback_menu),
            (TopMenuCategory::Audio, audio_menu),
            (TopMenuCategory::Tools, tools_menu),
            (TopMenuCategory::View, view_menu),
            (TopMenuCategory::Help, help_menu),
        ]
    }

    pub fn handle_control_action(&mut self, action: PlayerControlId) -> Result<(), PlayerError> {
        match action {
            PlayerControlId::ToggleTopMenu(cat) => {
                if self.open_top_menu == Some(cat) {
                    self.open_top_menu = None;
                    self.open_submenu = None;
                } else {
                    self.open_top_menu = Some(cat);
                    self.open_submenu = None;
                }
            }
            PlayerControlId::ToggleCascadingSubmenu(sub) => {
                if self.open_submenu == Some(sub) {
                    self.open_submenu = None;
                } else {
                    self.open_submenu = Some(sub);
                }
            }
            PlayerControlId::CloseMenusAndModals => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.active_modal = None;
            }
            PlayerControlId::OpenModal(dlg) => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.active_modal = Some(dlg);
            }
            PlayerControlId::OpenFileDialog
            | PlayerControlId::OpenMultipleFilesDialog
            | PlayerControlId::SavePlaylistFile
            | PlayerControlId::SendToEncoderCraft
            | PlayerControlId::ExportAudioFormat(_)
            | PlayerControlId::CycleAbLoop
            | PlayerControlId::ScrubSeekBar => {
                self.open_top_menu = None;
                self.open_submenu = None;
            }
            PlayerControlId::CloseLoadedMedia => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.playing = false;
                self.media_loaded = false;
                self.imported_pcm_clip = None;
                self.active_media_title = None;
                self.current_playlist_index = None;
                self.realtime_declip.reset();
                self.player.seek_to_flicks(0)?;
            }
            PlayerControlId::SelectPlaylistIndex(idx) => {
                self.open_top_menu = None;
                self.open_submenu = None;
                if let Some(entry) = self.playlist.get(idx) {
                    self.current_playlist_index = Some(idx);
                    self.active_media_title = Some(entry.title.clone());
                    self.media_loaded = true;
                    self.realtime_declip.reset();
                }
            }
            PlayerControlId::ClearRecentMedia => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.recent_media.clear();
            }
            PlayerControlId::SetPlaybackSpeed(sp) => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.speed_preset = sp;
                self.refresh_transport_sync();
            }
            PlayerControlId::JumpForward10s => {
                self.open_top_menu = None;
                self.open_submenu = None;
                let cur = self.player.playhead_flicks();
                self.realtime_declip.reset();
                self.player
                    .seek_to_flicks(cur.saturating_add(10 * FLICKS_PER_SECOND))?;
            }
            PlayerControlId::JumpBackward10s => {
                self.open_top_menu = None;
                self.open_submenu = None;
                let cur = self.player.playhead_flicks();
                self.realtime_declip.reset();
                self.player
                    .seek_to_flicks(cur.saturating_sub(10 * FLICKS_PER_SECOND))?;
            }
            PlayerControlId::PlayPauseToggle => {
                self.open_top_menu = None;
                self.open_submenu = None;
                if self.media_loaded {
                    self.playing = !self.playing;
                }
            }
            PlayerControlId::StopTransport => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.playing = false;
                if let Some(clip) = &mut self.imported_pcm_clip {
                    clip.cursor_frame = 0;
                }
                self.realtime_declip.reset();
                self.player.seek_to_flicks(0)?;
            }
            PlayerControlId::PreviousTrack => {
                self.open_top_menu = None;
                self.open_submenu = None;
                if let Some(cur) = self.current_playlist_index
                    && cur > 0
                {
                    let prev = cur - 1;
                    if let Some(entry) = self.playlist.get(prev) {
                        self.current_playlist_index = Some(prev);
                        self.active_media_title = Some(entry.title.clone());
                        self.realtime_declip.reset();
                    }
                }
            }
            PlayerControlId::NextTrack => {
                self.open_top_menu = None;
                self.open_submenu = None;
                if let Some(cur) = self.current_playlist_index
                    && cur + 1 < self.playlist.len()
                {
                    let nxt = cur + 1;
                    if let Some(entry) = self.playlist.get(nxt) {
                        self.current_playlist_index = Some(nxt);
                        self.active_media_title = Some(entry.title.clone());
                        self.realtime_declip.reset();
                    }
                }
            }
            PlayerControlId::SelectLanguageDub(slot) => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.realtime_declip.reset();
                self.player.set_language_slot(slot as usize)?;
            }
            PlayerControlId::SelectRoomLayout(layout) => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.realtime_declip.reset();
                self.player.set_speaker_layout(layout);
            }
            PlayerControlId::SetVisualizationMode(vm) => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.vis_mode = vm;
            }
            PlayerControlId::VolumeUp => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.volume_gain = (self.volume_gain + 0.05).min(1.25);
                self.muted = false;
            }
            PlayerControlId::VolumeDown => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.volume_gain = (self.volume_gain - 0.05).max(0.0);
            }
            PlayerControlId::ToggleMute => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.muted = !self.muted;
            }
            PlayerControlId::ToggleUniversalHermiteDeclip => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.realtime_declip.toggle();
            }
            PlayerControlId::ToggleDockedPlaylist => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.docked_playlist_open = !self.docked_playlist_open;
            }
            PlayerControlId::ToggleAdvancedControls => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.advanced_controls_open = !self.advanced_controls_open;
            }
            PlayerControlId::ToggleStatusBar => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.status_bar_visible = !self.status_bar_visible;
            }
            PlayerControlId::ToggleSpatialSpeakerField => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.spatial_field_open = !self.spatial_field_open;
            }
            PlayerControlId::CycleLoopMode => {
                self.loop_mode = self.loop_mode.next();
            }
            PlayerControlId::ToggleShuffle => {
                self.shuffle_enabled = !self.shuffle_enabled;
            }
            PlayerControlId::FormFactor(ff) => {
                self.form_factor = ff;
            }
        }
        Ok(())
    }

    pub fn step_audio_block(&mut self, interleaved_out: &mut [f32]) -> Result<(), PlayerError> {
        let out_ch = self.player.speaker_layout().channel_count().max(1);
        if !self.playing || self.muted || !self.media_loaded {
            interleaved_out.fill(0.0);
            self.meters.observe_interleaved(interleaved_out, out_ch);
            return Ok(());
        }

        if let Some(clip) = &mut self.imported_pcm_clip {
            let src_ch = (clip.summary.channels as usize).max(1);
            let total_frames = clip.summary.total_frames as usize;
            for out_frame in interleaved_out.chunks_exact_mut(out_ch) {
                if total_frames == 0 {
                    out_frame.fill(0.0);
                    continue;
                }
                let f_idx = clip.cursor_frame % total_frames;
                let base = f_idx * src_ch;
                for (c, sample_slot) in out_frame.iter_mut().enumerate() {
                    let src_val = clip
                        .interleaved_samples
                        .get(base + (c % src_ch))
                        .copied()
                        .unwrap_or(0.0);
                    *sample_slot = src_val;
                }
                clip.cursor_frame = (clip.cursor_frame + 1) % total_frames;
            }
            self.realtime_declip
                .process_interleaved_in_place(interleaved_out, out_ch);
            for s in interleaved_out.iter_mut() {
                *s *= self.volume_gain;
            }
        } else {
            self.player.render_interleaved_block(interleaved_out)?;
            self.realtime_declip
                .process_interleaved_in_place(interleaved_out, out_ch);
            for s in interleaved_out.iter_mut() {
                *s *= self.volume_gain;
            }
        }

        self.meters.observe_interleaved(interleaved_out, out_ch);
        Ok(())
    }

    /// Renders the clean VLC-faithful **VectraCraft VX Player** scene tree into any `RustUiBackend`.
    pub fn render_native_ui<B: RustUiBackend>(&self, backend: &mut B) {
        let t = &self.theme;
        let win_w = self.form_factor.recommended_width_dip();
        let stacked = self.form_factor.stacks_deck_vertically();
        let stage_h = if stacked { 340.0 } else { 236.0 };
        let status_h = if self.status_bar_visible { 28.0 } else { 0.0 };
        let win_h = 188.0 + stage_h + status_h;

        // 1. Main Window Frame (Solid Walnut 0x211916, zero blur, zero external demo bar)
        let win_rect = UiRect::new(0.0, 0.0, win_w, win_h);
        backend.fill_rounded_rect(win_rect, t.window_radius_dip, t.surface_shell);
        backend.stroke_rounded_rect(win_rect, t.window_radius_dip, t.border_cluster, 1.0);

        // 2. Classic Top Horizontal Menu Bar: Media · Playback · Audio · Tools · View · Help
        let menubar_rect = UiRect::new(1.0, 1.0, win_w - 2.0, 32.0);
        backend.fill_rounded_rect(menubar_rect, t.window_radius_dip, t.surface_menubar);

        let mut menu_x = if stacked { 12.0 } else { 58.0 };
        let mut active_menu_anchor_x = menu_x;
        for cat in TopMenuCategory::ALL {
            let lbl = cat.label();
            let bw = (lbl.len() as f32) * 7.2 + 18.0;
            let brect = UiRect::new(menu_x, 4.0, bw, 24.0);
            let is_open = self.open_top_menu == Some(cat);
            if is_open {
                active_menu_anchor_x = menu_x;
                backend.fill_rounded_rect(brect, 5.0, t.cluster_core);
                backend.stroke_rounded_rect(brect, 5.0, t.gold_champagne, 1.0);
            }
            backend.draw_text(
                (menu_x + 9.0, 11.0),
                lbl,
                12.0,
                if is_open { t.ink_vellum } else { t.ink_sand },
                is_open,
            );
            backend.register_hit_box(PlayerControlId::ToggleTopMenu(cat), brect);
            menu_x += bw + 3.0;
        }

        // 3. Clean Identity Header (Floating Transparent Golden Emblem — zero header export buttons!)
        let crest_rect = UiRect::new(
            18.0,
            42.0,
            t.header_emblem.width_dip as f32,
            t.header_emblem.height_dip as f32,
        );
        backend.draw_rgba_image(
            crest_rect,
            EMBEDDED_EMBLEM_WIDTH,
            EMBEDDED_EMBLEM_HEIGHT,
            t.header_emblem.opacity,
        );
        backend.draw_text((74.0, 50.0), PLAYER_APP_NAME, 14.5, t.ink_vellum, true);
        let subtitle = self
            .active_media_title
            .as_deref()
            .unwrap_or("No media loaded");
        backend.draw_text((74.0, 69.0), subtitle, 12.0, t.ink_sand, false);

        // 4. Central Solid Cluster (#453630) Stage + Optional Docked Playlist
        let workspace_w = win_w - 32.0;
        let stage_w = if self.docked_playlist_open && !stacked {
            workspace_w * 0.63
        } else {
            workspace_w
        };
        let stage_rect = UiRect::new(16.0, 100.0, stage_w, stage_h);
        backend.fill_rounded_rect(stage_rect, t.deck_radius_dip, t.cluster_core);
        backend.stroke_rounded_rect(stage_rect, t.deck_radius_dip, t.border_cluster, 1.0);

        let left_w = if stacked {
            stage_rect.w - 28.0
        } else {
            (stage_rect.w - 42.0) * 0.65
        };
        let display_well = UiRect::new(
            stage_rect.x + 14.0,
            stage_rect.y + 14.0,
            left_w,
            if stacked { 150.0 } else { stage_h - 28.0 },
        );
        backend.fill_rounded_rect(display_well, t.well_radius_dip, t.surface_well);
        backend.stroke_rounded_rect(display_well, t.well_radius_dip, t.border_subtle, 1.0);

        let show_waveform = match self.vis_mode {
            StageVisualizationMode::AlwaysWaveformScope => true,
            StageVisualizationMode::MinimalEmblemStage => false,
            StageVisualizationMode::AutoEmblemIdleWaveformActive => self.media_loaded,
        };

        let seal_w = t.ribbon_center_seal.width_dip as f32;
        let seal_h = t.ribbon_center_seal.height_dip as f32;
        let seal_rect = UiRect::new(
            display_well.x + (display_well.w - seal_w) * 0.5,
            display_well.y + (display_well.h - seal_h) * 0.5,
            seal_w,
            seal_h,
        );

        if !show_waveform {
            // VLC-style clean idle center emblem welcome screen
            backend.draw_rgba_image(
                seal_rect,
                EMBEDDED_EMBLEM_WIDTH,
                EMBEDDED_EMBLEM_HEIGHT,
                218,
            );
            backend.draw_text(
                (display_well.x + 20.0, seal_rect.y + seal_h + 10.0),
                "Drop audio file here or choose Media -> Open File...",
                11.5,
                t.ink_sand,
                false,
            );
            backend.register_hit_box(PlayerControlId::OpenFileDialog, display_well);
        } else {
            backend.draw_rgba_image(
                seal_rect,
                EMBEDDED_EMBLEM_WIDTH,
                EMBEDDED_EMBLEM_HEIGHT,
                t.ribbon_center_seal.opacity,
            );
            let segs = 28usize;
            let mut prev_pt = (display_well.x + 10.0, display_well.y + display_well.h * 0.5);
            for i in 1..=segs {
                let u = (i as f32) / (segs as f32);
                let x = display_well.x + 10.0 + u * (display_well.w - 20.0);
                let wave = ((u * 9.0) as f64).sin() as f32;
                let y = display_well.y + display_well.h * 0.5 - wave * 16.0;
                backend.draw_ribbon_segment(prev_pt, (x, y), t.gold_luminous, 2.0);
                prev_pt = (x, y);
            }
        }

        // Output Channel Meters
        let meter_well = if stacked {
            UiRect::new(
                stage_rect.x + 14.0,
                display_well.y + display_well.h + 12.0,
                left_w,
                148.0,
            )
        } else {
            let mx = display_well.x + display_well.w + 14.0;
            UiRect::new(
                mx,
                stage_rect.y + 14.0,
                stage_rect.x + stage_rect.w - 14.0 - mx,
                stage_h - 28.0,
            )
        };
        backend.fill_rounded_rect(meter_well, t.well_radius_dip, t.surface_well);
        backend.stroke_rounded_rect(meter_well, t.well_radius_dip, t.border_subtle, 1.0);

        let layout = self.player.speaker_layout();
        let labels = speaker_channel_labels(layout);
        let lvls = self.meters.active_levels(layout);
        let col_step = (meter_well.w - 20.0) / (labels.len().max(1) as f32);
        for (idx, &ch_lbl) in labels.iter().enumerate() {
            let cx = meter_well.x + 10.0 + (idx as f32 + 0.5) * col_step;
            let track = UiRect::new(cx - 4.5, meter_well.y + 32.0, 9.0, meter_well.h - 56.0);
            backend.fill_rounded_rect(track, 999.0, t.surface_elevated);
            let lvl = lvls.get(idx).copied().unwrap_or(0.03).clamp(0.03, 1.0);
            let fill_h = track.h * lvl;
            let bar = UiRect::new(track.x, track.y + track.h - fill_h, track.w, fill_h);
            backend.fill_rounded_rect(bar, 999.0, t.gold_luminous);
            backend.draw_text(
                (cx - 4.0, track.y + track.h + 8.0),
                ch_lbl,
                10.0,
                t.ink_sand,
                false,
            );
        }

        if self.docked_playlist_open && !stacked {
            let pl_x = stage_rect.x + stage_rect.w + 12.0;
            let pl_rect = UiRect::new(pl_x, 100.0, win_w - 16.0 - pl_x, stage_h);
            backend.fill_rounded_rect(pl_rect, t.deck_radius_dip, t.surface_well);
            backend.stroke_rounded_rect(pl_rect, t.deck_radius_dip, t.border_subtle, 1.0);
            backend.draw_text((pl_x + 12.0, 112.0), "Playlist", 12.0, t.ink_vellum, true);
        }

        // 5. Classic VLC Seek Progress Slider + Bottom Transport Bar + Status Bar
        let seek_y = stage_rect.y + stage_rect.h + 10.0;
        let seek_bar = UiRect::new(72.0, seek_y + 4.0, win_w - 144.0, 6.0);
        backend.fill_rounded_rect(seek_bar, 999.0, t.surface_well);
        backend.register_hit_box(PlayerControlId::ScrubSeekBar, seek_bar);

        let trans_y = seek_y + 18.0;
        let trans_rect = UiRect::new(16.0, trans_y, win_w - 32.0, 50.0);
        backend.fill_rounded_rect(trans_rect, 10.0, t.surface_well);
        backend.stroke_rounded_rect(trans_rect, 10.0, t.border_subtle, 1.0);

        let play_btn = UiRect::new(28.0, trans_y + 9.0, 78.0, 32.0);
        backend.fill_rounded_rect(play_btn, 6.0, t.drab_core);
        backend.stroke_rounded_rect(play_btn, 6.0, t.gold_luminous, 1.0);
        backend.draw_text(
            (48.0, trans_y + 18.0),
            if self.playing { "Pause" } else { "Play" },
            12.0,
            t.ink_on_gold,
            true,
        );
        backend.register_hit_box(PlayerControlId::PlayPauseToggle, play_btn);

        let stop_btn = UiRect::new(152.0, trans_y + 9.0, 44.0, 32.0);
        backend.fill_rounded_rect(stop_btn, 6.0, t.surface_elevated);
        backend.draw_text((161.0, trans_y + 18.0), "Stop", 11.5, t.ink_vellum, false);
        backend.register_hit_box(PlayerControlId::StopTransport, stop_btn);

        if self.status_bar_visible {
            let sb_rect = UiRect::new(1.0, win_h - 28.0, win_w - 2.0, 27.0);
            backend.fill_rounded_rect(sb_rect, t.window_radius_dip, t.surface_menubar);
            let status_txt = if self.media_loaded {
                subtitle
            } else {
                "Idle — Ready"
            };
            backend.draw_text((16.0, win_h - 19.0), status_txt, 11.0, t.ink_muted, false);
        }

        // 6. Active Top Dropdown & Cascading Submenu Flyouts
        if let Some(open_cat) = self.open_top_menu {
            let tree = self.build_top_cascading_menubar();
            if let Some((_, entries)) = tree.into_iter().find(|(c, _)| *c == open_cat) {
                let drop_w = 240.0f32;
                let drop_x = active_menu_anchor_x.min((win_w - drop_w - 12.0).max(8.0));
                let drop_h = (entries.len() as f32) * 25.0 + 10.0;
                let drop_rect = UiRect::new(drop_x, 34.0, drop_w, drop_h);
                backend.fill_rounded_rect(drop_rect, 9.0, t.surface_elevated);
                backend.stroke_rounded_rect(drop_rect, 9.0, t.gold_champagne, 1.0);

                let mut row_y = 39.0f32;
                for entry in entries {
                    match entry {
                        CascadingMenuEntry::Separator => {
                            let sep = UiRect::new(drop_x + 8.0, row_y + 5.0, drop_w - 16.0, 1.0);
                            backend.fill_rounded_rect(sep, 0.0, t.border_subtle);
                            row_y += 12.0;
                        }
                        CascadingMenuEntry::DisabledInfo(txt) => {
                            backend.draw_text(
                                (drop_x + 14.0, row_y + 6.0),
                                txt,
                                11.5,
                                t.ink_muted,
                                false,
                            );
                            row_y += 24.0;
                        }
                        CascadingMenuEntry::Action {
                            label,
                            control_id,
                            checked,
                            ..
                        } => {
                            let item_rect = UiRect::new(drop_x + 5.0, row_y, drop_w - 10.0, 23.0);
                            backend.draw_text(
                                (drop_x + 14.0, row_y + 5.0),
                                &label,
                                11.5,
                                if checked {
                                    t.gold_luminous
                                } else {
                                    t.ink_vellum
                                },
                                checked,
                            );
                            backend.register_hit_box(control_id, item_rect);
                            row_y += 25.0;
                        }
                        CascadingMenuEntry::Submenu {
                            submenu_id,
                            label,
                            children,
                        } => {
                            let item_rect = UiRect::new(drop_x + 5.0, row_y, drop_w - 10.0, 23.0);
                            let sub_open = self.open_submenu == Some(submenu_id);
                            backend.draw_text(
                                (drop_x + 14.0, row_y + 5.0),
                                label,
                                11.5,
                                t.gold_luminous,
                                sub_open,
                            );
                            backend.register_hit_box(
                                PlayerControlId::ToggleCascadingSubmenu(submenu_id),
                                item_rect,
                            );

                            if sub_open {
                                let sub_w = 236.0f32;
                                let sub_x = if drop_x + drop_w + sub_w + 8.0 <= win_w {
                                    drop_x + drop_w + 4.0
                                } else {
                                    (drop_x - sub_w - 4.0).max(8.0)
                                };
                                let sub_h = (children.len() as f32) * 25.0 + 10.0;
                                let sub_rect = UiRect::new(sub_x, row_y, sub_w, sub_h);
                                backend.fill_rounded_rect(sub_rect, 9.0, t.surface_elevated);
                                backend.stroke_rounded_rect(sub_rect, 9.0, t.gold_champagne, 1.0);

                                let mut sub_y = row_y + 5.0;
                                for child in children {
                                    if let CascadingMenuEntry::Action {
                                        label: c_lbl,
                                        control_id: c_id,
                                        checked: c_chk,
                                        ..
                                    } = child
                                    {
                                        let c_rect =
                                            UiRect::new(sub_x + 5.0, sub_y, sub_w - 10.0, 23.0);
                                        backend.draw_text(
                                            (sub_x + 14.0, sub_y + 5.0),
                                            &c_lbl,
                                            11.5,
                                            if c_chk { t.gold_luminous } else { t.ink_vellum },
                                            c_chk,
                                        );
                                        backend.register_hit_box(c_id, c_rect);
                                        sub_y += 25.0;
                                    }
                                }
                            }
                            row_y += 25.0;
                        }
                    }
                }
            }
        }

        // 7. Active Dialog Modal Overlay
        if let Some(dialog) = self.active_modal {
            let doc = self.build_modal_document(dialog);
            let modal_w = (win_w - 48.0).min(640.0);
            let modal_h = 250.0f32;
            let mx = (win_w - modal_w) * 0.5;
            let my = 52.0f32;
            let modal_rect = UiRect::new(mx, my, modal_w, modal_h);
            backend.fill_rounded_rect(modal_rect, 13.0, t.surface_shell);
            backend.stroke_rounded_rect(modal_rect, 13.0, t.gold_champagne, 1.0);

            let close_rect = UiRect::new(mx + modal_w - 76.0, my + 8.0, 62.0, 24.0);
            backend.fill_rounded_rect(close_rect, 6.0, t.surface_elevated);
            backend.draw_text(
                (mx + modal_w - 62.0, my + 14.0),
                "Close",
                11.0,
                t.ink_vellum,
                true,
            );
            backend.register_hit_box(PlayerControlId::CloseMenusAndModals, close_rect);
            backend.draw_text((mx + 16.0, my + 14.0), doc.title, 13.5, t.ink_vellum, true);
            backend.draw_text(
                (mx + 16.0, my + 52.0),
                &doc.primary_summary,
                11.5,
                t.ink_sand,
                false,
            );
        }
    }
}
