// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

use crate::{
    AudioExportFormat, ByteSource, CapillaryMeterBank, CascadingMenuEntry,
    ClickwrapEulaGateDecision, EMBEDDED_EMBLEM_HEIGHT, EMBEDDED_EMBLEM_WIDTH, FLICKS_PER_SECOND,
    LoopRepeatMode, PLAYER_APP_NAME, PLAYER_LABEL_UNIVERSAL_HERMITE_DECLIP, PlaybackSpeedPreset,
    PlayerControlId, PlayerError, PlayerFormFactor, PlayerModalDialog, PlaylistEntry,
    RustUiBackend, SimpleImportedAsset, SimpleImportedAudioSummary, SimpleImportedPcmClip,
    SpeakerLayout, StageVisualizationMode, SyncDisplayMode, TopMenuCategory, TopSubmenuId, UiRect,
    VxPlayerRealtimeDeclipBank, VxStagePlayer, WarmClusterSolidTheme,
    evaluate_player_clickwrap_eula_gate, import_simple_audio_bytes, speaker_channel_labels,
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
    playlist_clips: Vec<Option<SimpleImportedPcmClip>>,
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
            playlist_clips: Vec::new(),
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
        self.recent_media.retain(|x| x != title);
        self.recent_media.insert(0, title.to_string());
        self.recent_media.truncate(8);
        self.playlist_clips.resize(self.playlist.len(), None);
        self.playlist.push(PlaylistEntry {
            title: title.to_string(),
            duration_seconds: dur_sec,
            format_label: String::from("VX-Stage (.vxs)"),
        });
        self.playlist_clips.push(None);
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
                self.recent_media.retain(|x| x != file_title);
                self.recent_media.insert(0, file_title.to_string());
                self.recent_media.truncate(8);
                self.playlist_clips.resize(self.playlist.len(), None);
                self.playlist_clips.push(Some(clip.clone()));
                self.imported_pcm_clip = Some(clip);
                self.media_loaded = true;
                self.active_media_title = Some(file_title.to_string());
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

    fn activate_playlist_index(&mut self, idx: usize) -> Result<(), PlayerError> {
        if let Some(entry) = self.playlist.get(idx) {
            self.current_playlist_index = Some(idx);
            self.active_media_title = Some(entry.title.clone());
            self.media_loaded = true;
            self.realtime_declip.reset();
            if let Some(mut clip) = self.playlist_clips.get(idx).cloned().flatten() {
                clip.cursor_frame = 0;
                self.imported_pcm_clip = Some(clip);
            } else {
                self.imported_pcm_clip = None;
                self.player.seek_to_flicks(0)?;
            }
        }
        Ok(())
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
                    control_id: PlayerControlId::SelectRecentMediaIndex(idx),
                    checked: self.active_media_title.as_deref() == Some(name.as_str()),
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
        if !matches!(
            action,
            PlayerControlId::ToggleTopMenu(_)
                | PlayerControlId::ToggleCascadingSubmenu(_)
                | PlayerControlId::CycleLoopMode
                | PlayerControlId::ToggleShuffle
                | PlayerControlId::FormFactor(_)
        ) {
            self.open_top_menu = None;
            self.open_submenu = None;
        }
        match action {
            PlayerControlId::ToggleTopMenu(cat) => {
                self.open_top_menu = if self.open_top_menu == Some(cat) {
                    None
                } else {
                    Some(cat)
                };
                self.open_submenu = None;
            }
            PlayerControlId::ToggleCascadingSubmenu(sub) => {
                self.open_submenu = if self.open_submenu == Some(sub) {
                    None
                } else {
                    Some(sub)
                };
            }
            PlayerControlId::CloseMenusAndModals => {
                self.active_modal = None;
            }
            PlayerControlId::OpenModal(dlg) => {
                self.active_modal = Some(dlg);
            }
            PlayerControlId::OpenFileDialog
            | PlayerControlId::OpenMultipleFilesDialog
            | PlayerControlId::SavePlaylistFile
            | PlayerControlId::SendToEncoderCraft
            | PlayerControlId::ExportAudioFormat(_)
            | PlayerControlId::CycleAbLoop
            | PlayerControlId::ScrubSeekBar => {}
            PlayerControlId::CloseLoadedMedia => {
                self.playing = false;
                self.media_loaded = false;
                self.imported_pcm_clip = None;
                self.active_media_title = None;
                self.current_playlist_index = None;
                self.realtime_declip.reset();
                self.meters = CapillaryMeterBank::new(self.player.sample_rate_hz);
                self.player.seek_to_flicks(0)?;
            }
            PlayerControlId::SelectPlaylistIndex(idx) => {
                self.activate_playlist_index(idx)?;
            }
            PlayerControlId::SelectRecentMediaIndex(recent_idx) => {
                if let Some(target_title) = self.recent_media.get(recent_idx).cloned()
                    && let Some(pl_idx) =
                        self.playlist.iter().rposition(|e| e.title == target_title)
                {
                    self.activate_playlist_index(pl_idx)?;
                }
            }
            PlayerControlId::ClearRecentMedia => {
                self.recent_media.clear();
            }
            PlayerControlId::SetPlaybackSpeed(sp) => {
                self.speed_preset = sp;
                self.refresh_transport_sync();
            }
            PlayerControlId::JumpForward10s => {
                let cur = self.player.playhead_flicks();
                self.realtime_declip.reset();
                self.player
                    .seek_to_flicks(cur.saturating_add(10 * FLICKS_PER_SECOND))?;
            }
            PlayerControlId::JumpBackward10s => {
                let cur = self.player.playhead_flicks();
                self.realtime_declip.reset();
                self.player
                    .seek_to_flicks(cur.saturating_sub(10 * FLICKS_PER_SECOND))?;
            }
            PlayerControlId::PlayPauseToggle => {
                if evaluate_player_clickwrap_eula_gate(self.clickwrap_eula_accepted, true)
                    != ClickwrapEulaGateDecision::AllowSession
                {
                    self.playing = false;
                    self.active_modal = Some(PlayerModalDialog::LegalVcsalAndEulaNotices);
                } else if self.media_loaded {
                    self.playing = !self.playing;
                }
            }
            PlayerControlId::StopTransport => {
                self.playing = false;
                if let Some(clip) = &mut self.imported_pcm_clip {
                    clip.cursor_frame = 0;
                }
                self.realtime_declip.reset();
                self.meters = CapillaryMeterBank::new(self.player.sample_rate_hz);
                self.player.seek_to_flicks(0)?;
            }
            PlayerControlId::PreviousTrack => {
                if let Some(cur) = self.current_playlist_index
                    && cur > 0
                {
                    self.activate_playlist_index(cur - 1)?;
                }
            }
            PlayerControlId::NextTrack => {
                if let Some(cur) = self.current_playlist_index
                    && cur + 1 < self.playlist.len()
                {
                    self.activate_playlist_index(cur + 1)?;
                }
            }
            PlayerControlId::SelectLanguageDub(slot) => {
                self.realtime_declip.reset();
                self.player.set_language_slot(slot as usize)?;
            }
            PlayerControlId::SelectRoomLayout(layout) => {
                self.realtime_declip.reset();
                self.player.set_speaker_layout(layout);
            }
            PlayerControlId::SetVisualizationMode(vm) => {
                self.vis_mode = vm;
            }
            PlayerControlId::VolumeUp => {
                let base = if self.volume_gain.is_finite() {
                    self.volume_gain
                } else {
                    1.0
                };
                self.volume_gain = (base + 0.05).clamp(0.0, 1.25);
                self.muted = false;
            }
            PlayerControlId::VolumeDown => {
                let base = if self.volume_gain.is_finite() {
                    self.volume_gain
                } else {
                    1.0
                };
                self.volume_gain = (base - 0.05).clamp(0.0, 1.25);
            }
            PlayerControlId::ToggleMute => {
                self.muted = !self.muted;
            }
            PlayerControlId::ToggleUniversalHermiteDeclip => {
                self.realtime_declip.toggle();
            }
            PlayerControlId::ToggleDockedPlaylist => {
                self.docked_playlist_open = !self.docked_playlist_open;
            }
            PlayerControlId::ToggleAdvancedControls => {
                self.advanced_controls_open = !self.advanced_controls_open;
            }
            PlayerControlId::ToggleStatusBar => {
                self.status_bar_visible = !self.status_bar_visible;
            }
            PlayerControlId::ToggleSpatialSpeakerField => {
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
        let eula_allowed = evaluate_player_clickwrap_eula_gate(self.clickwrap_eula_accepted, true)
            == ClickwrapEulaGateDecision::AllowSession;
        if !self.playing || self.muted || !self.media_loaded || !eula_allowed {
            interleaved_out.fill(0.0);
            self.meters.observe_interleaved(interleaved_out, out_ch);
            return Ok(());
        }
        let effective_gain = if self.volume_gain.is_finite() {
            self.volume_gain.clamp(0.0, 1.25)
        } else {
            0.0
        };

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
                    *sample_slot = if src_val.is_finite() { src_val } else { 0.0 };
                }
                clip.cursor_frame = (clip.cursor_frame + 1) % total_frames;
            }
            self.realtime_declip
                .process_interleaved_in_place(interleaved_out, out_ch);
            for s in interleaved_out.iter_mut() {
                *s = if s.is_finite() {
                    *s * effective_gain
                } else {
                    0.0
                };
            }
        } else {
            self.player.render_interleaved_block(interleaved_out)?;
            self.realtime_declip
                .process_interleaved_in_place(interleaved_out, out_ch);
            for s in interleaved_out.iter_mut() {
                *s = if s.is_finite() {
                    *s * effective_gain
                } else {
                    0.0
                };
            }
        }

        self.meters.observe_interleaved(interleaved_out, out_ch);
        Ok(())
    }
}

#[path = "native_ui_render.rs"]
mod render;
