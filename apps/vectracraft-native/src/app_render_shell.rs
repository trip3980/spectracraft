// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Official Storytold ArtCraft Three-Pane `egui 0.36` Shell (`artcraft-native/src/shell.rs`
//! `232 px` collapsible left navigation rail + center stage + `356 px` right inspector) hosting
//! all 5 VectraCraft VX Workspaces:
//! 1. `VectorStudio` (Multi-lane spectrogram + waveform + Bezier pitch spines + surgical pins)
//! 2. `Vxd1RecorderAndCapture` (`VxUnifiedStudioSignalBus`, `Record-Ready`/`Record`/`Punch-Out`, `Law 71` Hum Cleanse)
//! 3. `ConcertPaAndDriver` (`Law 72` `96 kHz` `1.33 ms` Concert PA Hum Shield, Post-Amp Rail Servo, `Milan-AVB` & `AES3`)
//! 4. `VxStageAndPlayer` (Docked `VX Stage & Player`, `705.6 MHz` flicks, 16-language selector, 5-band EQ)
//! 5. `VoiceAndLivingOemKits` (`VX-Voice v3.2` Listening Reels, `C1` De-Clip, `Vocal Stroke Rescue`, 4-Kit `.zip` Hub)

#![forbid(unsafe_code)]

use super::{
    ALL_SPEAKER_BUCKETS, ActiveWorkstationModal, AudioCanvasData, HelpAboutTab, RightDrawerMode,
    StudioDoorwayMode, StudioWorkspacePage, TileViewportRequest, VectraCraftGpuiApp,
    paint_audio_canvas, render_active_workstation_modal, render_floating_ab_transducer_popover,
    render_floating_processor_window, render_guided_studio_three_card_deck,
    render_help_about_modal, render_left_zero_handle_library_card, render_right_icon_rail,
    render_single_focus_right_drawer, render_spectral_console_footer, speaker_bucket_label,
    view_range_to_frame_bounds,
};
use crate::app::StudioPalette;
use crate::theme;
use egui::{RichText, ScrollArea, Slider, Stroke, Ui};
use std::sync::Arc;
use vectracraft_mono::app_session::DisplayTake;
use vx_stage_player::{LoopRepeatMode, PlaybackSpeedPreset, SyncDisplayMode};
use vx_system_spine::VxFoundationKitId;
use vx_voice_oem::VX_VOICE_LISTENING_REELS;

impl VectraCraftGpuiApp {
    pub(crate) fn render_studio_shell(&mut self, root_ui: &mut Ui) {
        let ctx = root_ui.ctx().clone();
        let dropped_paths: Vec<std::path::PathBuf> = ctx.input(|inp| {
            inp.raw
                .dropped_files
                .iter()
                .map(|df| df.path().to_path_buf())
                .collect()
        });
        for dropped in dropped_paths {
            self.ingest_dropped_host_path(dropped);
        }

        let palette = theme::palette_for(self.theme_mode);
        if self.vx_emblem_texture.is_none() {
            self.vx_emblem_texture = theme::load_vx_emblem_texture(&ctx);
        }
        let emblem_clone = self.vx_emblem_texture.clone();

        let active_artifact = if self.hub.bypass.active {
            self.session
                .source
                .clone()
                .or_else(|| self.session.active_display_artifact())
        } else {
            self.session.live_canvas_display_artifact()
        };
        let duration_secs = active_artifact
            .as_ref()
            .map(|a| a.duration_s())
            .unwrap_or(0.0);
        let playhead_secs = self.transport.position_secs(duration_secs);
        let is_playing = self.transport.is_playing();

        // Off-thread cached overview peaks & spectrogram tile texture lookup
        let (peaks_arc, tile_tex, peak_text, nyquist_text, active_nyquist_hz) = if let Some(art) =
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
                (None, "measuring…".to_owned())
            };
            let (f0, f1) = view_range_to_frame_bounds(
                self.session.display.view_range,
                art.sample_rate,
                art.frames.min(art.samples.len()),
            );
            let primary_ch = match self.session.channel_domain {
                vectracraft_mono::app_session::ChannelDomain::MidSideOrthonormal => {
                    vectracraft_mono::visualization_stereo::ChannelPlane::MidOrthonormal
                        .to_tile_channel()
                }
                _ => 0,
            };
            let tex = self
                .bridge
                .get_or_request_tile_for_channel(
                    art,
                    primary_ch,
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
                .and_then(|tile| self.texture_cache.get_or_build(&ctx, &tile));
            (
                peaks.0,
                tex,
                peaks.1,
                format!(
                    "{:.1} kHz · Nyquist {:.1} kHz · {} frames",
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

        let split_compare = self.session.display.compare_original_and_dry
            && self.session.source.is_some()
            && self.session.dry.is_some();
        let (cmp_peaks, cmp_tex, cmp_dur, cmp_nyq) = if split_compare
            && let Some(src) = &self.session.source
        {
            let max_hz = self.session.display.display_max_hz;
            let p_opt = if let Some(vis) = self.bridge.get_or_request_overview_visual(src, max_hz) {
                let p = match &self.compare_peaks_cache {
                    Some((cid, ex)) if *cid == src.id => ex.clone(),
                    _ => {
                        let arc = Arc::new(vis.peaks.clone());
                        self.compare_peaks_cache = Some((src.id, arc.clone()));
                        arc
                    }
                };
                Some(p)
            } else {
                None
            };
            let (cf0, cf1) = view_range_to_frame_bounds(
                self.session.display.view_range,
                src.sample_rate,
                src.frames.min(src.samples.len()),
            );
            let t_opt = self
                .bridge
                .get_or_request_tile(
                    src,
                    TileViewportRequest {
                        frame_start: cf0,
                        frame_end: cf1,
                        width: 384,
                        height: 120,
                        max_hz,
                        scale: self.session.display.scale,
                        floor_db: self.session.display.spectrum_floor_db,
                        color_map: self.session.display.color_map,
                        resolution: self.session.display.spec_resolution,
                    },
                )
                .and_then(|t| self.texture_cache.get_or_build(&ctx, &t));
            (p_opt, t_opt, src.duration_s(), src.sample_rate as f32 * 0.5)
        } else {
            (None, None, 0.0, 0.0)
        };

        // Top Bar: Single-Row 40 px ArtCraft Application & Menu Bar
        egui::Panel::top("artcraft-top-header")
            .exact_size(theme::TITLEBAR_HEIGHT_PX)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(palette.chrome)
                    .stroke(Stroke::new(1.0, palette.line))
                    .inner_margin(egui::Margin::symmetric(8, 2)),
            )
            .show(root_ui, |ui| {
                self.render_artcraft_top_chrome(
                    ui,
                    &palette,
                    emblem_clone.as_ref(),
                    is_playing,
                    playhead_secs,
                    duration_secs,
                );
            });

        // Bottom Console: Two-Row 56 px Four-Bay Spectral Console (Clock/Transport, Stereo Meters, Sel/View/Cursor, History)
        egui::Panel::bottom("artcraft-status-footer")
            .exact_size(theme::CONSOLE_FOOTER_HEIGHT_PX)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(palette.chrome)
                    .stroke(Stroke::new(1.0, palette.line))
                    .inner_margin(egui::Margin::symmetric(8, 2)),
            )
            .show(root_ui, |ui| {
                render_spectral_console_footer(
                    ui,
                    self,
                    &palette,
                    is_playing,
                    playhead_secs,
                    duration_secs,
                    &nyquist_text,
                    &peak_text,
                );
            });

        // Left Pane: Official ArtCraft 232 px Collapsible Workspace & Zero-Handle Library Rail
        if self.left_sidebar_open {
            egui::Panel::left("artcraft-left-sidebar")
                .default_size(theme::SIDEBAR_WIDTH_PX)
                .min_size(210.0)
                .max_size(270.0)
                .frame(
                    egui::Frame::new()
                        .fill(palette.chrome)
                        .stroke(Stroke::new(1.0, palette.line))
                        .inner_margin(egui::Margin::same(10)),
                )
                .show(root_ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("left-rail-scroll")
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("ARTCRAFT WORKSPACES")
                                    .size(theme::HUD_SIZE_PX)
                                    .strong()
                                    .color(palette.muted),
                            );
                            ui.add_space(4.0);
                            for page in StudioWorkspacePage::ALL {
                                let selected = self.active_workspace == page;
                                let btn = egui::Button::new(
                                    RichText::new(page.nav_label())
                                        .size(12.5)
                                        .color(if selected {
                                            palette.on_accent
                                        } else {
                                            palette.sidebar_ink
                                        }),
                                )
                                .fill(if selected {
                                    palette.accent
                                } else {
                                    palette.controls
                                })
                                .min_size(egui::vec2(ui.available_width(), theme::ROW_HEIGHT_PX));
                                if ui.add(btn).clicked() {
                                    self.active_workspace = page;
                                }
                            }

                            ui.add_space(10.0);
                            render_left_zero_handle_library_card(ui, self, &palette);

                            ui.label(
                                RichText::new("COMMUNITY & DOCS")
                                    .size(theme::HUD_SIZE_PX)
                                    .strong()
                                    .color(palette.muted),
                            );
                            ui.horizontal_wrapped(|ui| {
                                if ui.small_button("Studio Guide").clicked() {
                                    self.open_help_modal(HelpAboutTab::WelcomeVectorConcept);
                                }
                                if ui.small_button("White Pages").clicked() {
                                    self.open_help_modal(HelpAboutTab::TechnicalWhitePaper);
                                }
                                if ui.small_button("About ArtCraft & VX").clicked() {
                                    self.open_help_modal(HelpAboutTab::AboutVectraCraft);
                                }
                            });
                        });
                });
        }

        let guided_deck_visible = self.active_workspace == StudioWorkspacePage::VectorStudio
            && self.doorway_mode == StudioDoorwayMode::GuidedStudio;

        // Right Dock: Active in Pro Surgical (hidden in Guided Studio so the 3-card studio deck stays calm)
        if !guided_deck_visible {
            match self.right_drawer_mode {
                RightDrawerMode::IconRail => {
                    egui::Panel::right("artcraft-right-icon-rail")
                        .exact_size(theme::RIGHT_ICON_RAIL_WIDTH_PX)
                        .resizable(false)
                        .frame(
                            egui::Frame::new()
                                .fill(palette.chrome)
                                .stroke(Stroke::new(1.0, palette.line))
                                .inner_margin(egui::Margin::symmetric(4, 6)),
                        )
                        .show(root_ui, |ui| {
                            render_right_icon_rail(ui, self, &palette);
                        });
                }
                RightDrawerMode::Expanded => {
                    egui::Panel::right("artcraft-right-inspector")
                        .exact_size(theme::RIGHT_DRAWER_COMPACT_WIDTH_PX)
                        .resizable(false)
                        .frame(
                            egui::Frame::new()
                                .fill(palette.bg)
                                .stroke(Stroke::new(1.0, palette.line))
                                .inner_margin(egui::Margin::symmetric(8, 6)),
                        )
                        .show(root_ui, |ui| {
                            render_single_focus_right_drawer(ui, self, &palette);
                        });
                }
                RightDrawerMode::Hidden => {}
            }
        }

        // Center Stage: Zero-Subheader Full-Bleed Stereo Audio Canvas
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette.bg)
                    .inner_margin(egui::Margin::symmetric(3, 2)),
            )
            .show(root_ui, |ui| {
                // Workspace-specific focused deck above the shared vector canvas
                if self.active_workspace != StudioWorkspacePage::VectorStudio {
                    self.render_focused_workspace_deck(ui, &palette);
                    ui.add_space(6.0);
                }

                let bezier_strokes = if self.session.display.show_bezier_pitch_overlay {
                    self.session
                        .bezier_pitch_overlay_strokes(self.session.display.view_range)
                } else {
                    Vec::new()
                };
                let bezier_handles = if self.session.display.show_bezier_pitch_overlay {
                    self.session
                        .bezier_pitch_selected_handles(self.session.display.view_range)
                } else {
                    Vec::new()
                };

                let stereo_layers =
                    self.build_stereo_layer_canvas_overlay(&ctx, active_artifact.as_ref());
                let canvas_data = AudioCanvasData {
                    peaks: peaks_arc,
                    tile_image: tile_tex,
                    show_waveform: self.session.display.show_waveform,
                    show_spectrogram: self.session.display.show_spectrogram,
                    wave_spec_blend: self.session.display.wave_spec_blend,
                    show_overview_bar: self.session.display.show_overview_bar,
                    show_piano_roll_overlay: self.session.display.show_piano_roll_overlay,
                    bezier_pitch_strokes: bezier_strokes,
                    bezier_pitch_handles: bezier_handles,
                    visual_pyramid: self.session.visual_bloom_pyramid().cloned().map(Arc::new),
                    realtime_sliders: self.session.realtime_sliders(),
                    marquee_hz: self.session.marquee_hz,
                    vector_pins: self.session.vector_region_pins().to_vec(),
                    active_pin_id: self
                        .session
                        .active_overlapping_vector_pin()
                        .map(|p| p.pin_id.clone()),
                    scale: self.session.display.scale,
                    display_max_hz: self.session.display.display_max_hz,
                    nyquist_hz: active_nyquist_hz,
                    compare_peaks: cmp_peaks,
                    compare_tile_image: cmp_tex,
                    compare_duration_secs: cmp_dur,
                    compare_nyquist_hz: cmp_nyq,
                    compare_accent_hex: palette.compare_wave_hex,
                    duration_secs,
                    view_range: self.session.display.view_range,
                    playhead_secs,
                    selection: self.session.selection,
                    accent_hex: palette.primary_wave_hex,
                    stereo_layers,
                };

                let avail_h = ui.available_height();
                let desired_h = if guided_deck_visible {
                    (avail_h * 0.40).clamp(155.0, 320.0)
                } else {
                    avail_h.max(200.0)
                };
                let (canvas_rect, resp) = paint_audio_canvas(ui, &canvas_data, &palette, desired_h);
                self.last_canvas_rect = Some(canvas_rect);

                let mods = ui.input(|i| i.modifiers);
                if (resp.drag_started() || resp.clicked())
                    && let Some(pos) = resp.interact_pointer_pos()
                {
                    self.handle_canvas_pointer_down(canvas_rect, pos, mods);
                }
                if resp.dragged() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        self.handle_canvas_pointer_move(canvas_rect, pos, mods);
                    }
                } else if let Some(hover_pos) = resp.hover_pos() {
                    let _ = self.update_cursor_readout_in_rect(canvas_rect, hover_pos);
                }
                if resp.drag_stopped() {
                    self.handle_canvas_pointer_up();
                }

                if guided_deck_visible {
                    ui.add_space(5.0);
                    let deck_h = ui.available_height().max(210.0);
                    render_guided_studio_three_card_deck(ui, self, &palette, deck_h);
                }
            });

        // Overlay Modal Windows & Non-Blocking Toast Stack
        if let Some(modal) = self.hub.active_modal {
            render_active_workstation_modal(&ctx, self, modal, &palette);
        }
        if let Some(help_tab) = self.help_modal_tab {
            render_help_about_modal(&ctx, self, help_tab, &palette, emblem_clone.as_ref());
        }
        render_floating_processor_window(
            &ctx,
            self,
            &palette,
            active_measurement.as_deref(),
            rendered_pitch_measurement.as_deref(),
        );
        render_floating_ab_transducer_popover(&ctx, self, &palette);
        crate::app::render_shell_toast_stack(&ctx, &mut self.hub.toasts, &palette);
    }

    fn render_focused_workspace_deck(&mut self, ui: &mut Ui, palette: &StudioPalette) {
        egui::Frame::new()
            .fill(palette.panel)
            .stroke(Stroke::new(1.0, palette.accent))
            .corner_radius(theme::RADIUS)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| match self.active_workspace {
                StudioWorkspacePage::VectorStudio => {}
                StudioWorkspacePage::Vxd1RecorderAndCapture => {
                    ui.label(
                        RichText::new(
                            "WORKSPACE 2 · VXD1 POWER-LOSS-SAFE RECORDER & LAW 71 XLR/HI-Z HUM CAPTURE",
                        )
                        .strong()
                        .color(palette.accent_ink),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(
                            &mut self.hub.vx_system_spine_hub.record_track_armed,
                            "Arm Track 1",
                        );
                        if ui.button("Record-Ready").clicked() {
                            self.arm_unified_recorder_ready();
                        }
                        if ui.button("● Start Record").clicked() {
                            self.start_unified_recorder_capture();
                        }
                        if ui.button("▶ Play Bus").clicked() {
                            self.play_unified_recorder_bus();
                        }
                        if ui.button("Punch-Out to Play").clicked() {
                            self.punch_out_unified_recorder_to_play();
                        }
                        if ui.button("⏹ Stop Bus").clicked() {
                            self.stop_unified_recorder_bus();
                        }
                        if ui.button("Cleanse 50/60 Hz Hum & USB Whine").clicked() {
                            self.apply_xlr_hiz_hum_and_whine_cleanse();
                        }
                        if ui.button("Seal VXD1 Smart-WAV Take").clicked() {
                            self.snapshot_active_clip_to_vxd1_smart_wav();
                        }
                    });
                    ui.label(
                        RichText::new(format!(
                            "Signal Bus Phase: {:?}  |  Loopback Feedback Guard: {}  |  Detected Grid: {} Hz  |  VXD1 Hops: {}",
                            self.hub.vx_system_spine_hub.record_transport_phase,
                            if self.hub.vx_system_spine_hub.loopback_hazard_blocked {
                                "LOOPBACK MUTED"
                            } else {
                                "CLEAR"
                            },
                            self.hub.vx_system_spine_hub.last_detected_hum_hz,
                            self.hub.vx_system_spine_hub.last_vxd1_hop_count
                        ))
                        .size(11.0)
                        .monospace()
                        .color(palette.muted),
                    );
                }
                StudioWorkspacePage::ConcertPaAndDriver => {
                    ui.label(
                        RichText::new(
                            "WORKSPACE 3 · CONCERT TOURING PA (LAW 72 96 KHZ / 1.33 MS HUM SHIELD & MILAN-AVB / AES3) & 5-OS DRIVER",
                        )
                        .strong()
                        .color(palette.accent_ink),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for bucket in ALL_SPEAKER_BUCKETS {
                            let sel =
                                self.hub.vx_system_spine_hub.selected_speaker_bucket == bucket;
                            if ui
                                .selectable_label(sel, speaker_bucket_label(bucket))
                                .clicked()
                            {
                                self.hub.vx_system_spine_hub.selected_speaker_bucket = bucket;
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(
                            &mut self.hub.vx_system_spine_hub.touring_96khz_low_latency,
                            "96 kHz / 1.33 ms Touring Mode",
                        );
                        ui.checkbox(
                            &mut self.hub.vx_system_spine_hub.pa_line_hum_shield_enabled,
                            "15-Harmonic Stage-Snake & DMX Dimmer Shield",
                        );
                        ui.checkbox(
                            &mut self.hub.vx_system_spine_hub.post_amp_servo_enabled,
                            "Post-Amp Terminal Voltage-Sense Active Servo",
                        );
                        for (hz_m, hz_lbl) in [(60_u8, "60 Hz Grid"), (50_u8, "50 Hz Grid")] {
                            let sel = self.hub.vx_system_spine_hub.pa_mains_hz_mode == hz_m;
                            if ui.selectable_label(sel, hz_lbl).clicked() {
                                self.hub.vx_system_spine_hub.pa_mains_hz_mode = hz_m;
                            }
                        }
                        if ui
                            .button("Verify Post-Amp Servo & Milan-AVB / AES3 Rack Framing")
                            .clicked()
                        {
                            self.run_concert_pa_servo_and_touring_wire_verification();
                        }
                        if ui.button("Audition Speaker Translation").clicked() {
                            self.apply_speaker_driver_translation_preview();
                        }
                    });
                    if let Some(audit) = &self.hub.vx_system_spine_hub.last_touring_wire_audit {
                        ui.label(RichText::new(audit).size(11.0).monospace().color(palette.ink));
                    }
                }
                StudioWorkspacePage::VxStageAndPlayer => {
                    ui.label(
                        RichText::new(
                            "WORKSPACE 4 · DOCKED VECTRACRAFT VX STAGE & PLAYER (705.6 MHZ FLICKS · 16 LANGUAGES · 5-BAND EQ)",
                        )
                        .strong()
                        .color(palette.accent_ink),
                    );
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Sync Active Studio Take -> VX Player").clicked() {
                            self.load_active_take_into_docked_vx_player();
                        }
                        for (sm, lbl) in [
                            (SyncDisplayMode::Auto24Fps, "Cinema 24 fps"),
                            (SyncDisplayMode::Pal25Fps, "PAL 25 fps"),
                            (SyncDisplayMode::Hfr60Fps, "HFR 60 fps"),
                            (SyncDisplayMode::Tv120Hz, "120 Hz TV"),
                        ] {
                            let sel = self.hub.vx_system_spine_hub.docked_player.sync_mode == sm;
                            if ui.selectable_label(sel, lbl).clicked() {
                                self.hub.vx_system_spine_hub.docked_player.sync_mode = sm;
                            }
                        }
                        for (sp, lbl) in [
                            (PlaybackSpeedPreset::Slower0_50x, "0.5x"),
                            (PlaybackSpeedPreset::Normal1_00x, "1.0x"),
                            (PlaybackSpeedPreset::Faster1_50x, "1.5x"),
                        ] {
                            let sel =
                                self.hub.vx_system_spine_hub.docked_player.speed_preset == sp;
                            if ui.selectable_label(sel, lbl).clicked() {
                                self.hub.vx_system_spine_hub.docked_player.speed_preset = sp;
                            }
                        }
                        let loop_on =
                            self.hub.vx_system_spine_hub.docked_player.loop_mode != LoopRepeatMode::Off;
                        if ui.selectable_label(loop_on, "Loop All").clicked() {
                            self.hub.vx_system_spine_hub.docked_player.loop_mode = if loop_on {
                                LoopRepeatMode::Off
                            } else {
                                LoopRepeatMode::RepeatAll
                            };
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "Now Loaded: {} · {} flicks",
                                self.hub.vx_system_spine_hub.docked_player.media_title,
                                self.hub.vx_system_spine_hub.docked_player.current_flicks
                            ))
                            .size(11.5)
                            .monospace(),
                        );
                        let mut lang = self.hub.vx_system_spine_hub.docked_player.active_language_slot + 1;
                        if ui
                            .add(Slider::new(&mut lang, 1..=16).text("Language Track"))
                            .changed()
                        {
                            self.hub.vx_system_spine_hub.docked_player.active_language_slot =
                                lang.saturating_sub(1);
                        }
                        let mut vol_pct = self.hub.vx_system_spine_hub.docked_player.volume_gain * 100.0;
                        if ui.add(Slider::new(&mut vol_pct, 0.0..=125.0).suffix("%").text("Gain")).changed() {
                            self.hub.vx_system_spine_hub.docked_player.volume_gain = vol_pct / 100.0;
                        }
                        let mut earc = self.hub.vx_system_spine_hub.docked_player.earc_trim_ms;
                        if ui.add(Slider::new(&mut earc, 0..=120).suffix("ms").text("eARC")).changed() {
                            self.hub.vx_system_spine_hub.docked_player.earc_trim_ms = earc;
                        }
                        if ui
                            .small_button(format!(
                                "Stage: {:?}",
                                self.hub.vx_system_spine_hub.docked_player.vis_mode
                            ))
                            .clicked()
                        {
                            self.hub.vx_system_spine_hub.docked_player.vis_mode =
                                match self.hub.vx_system_spine_hub.docked_player.vis_mode {
                                    vx_stage_player::StageVisualizationMode::AutoEmblemIdleWaveformActive => {
                                        vx_stage_player::StageVisualizationMode::AlwaysWaveformScope
                                    }
                                    vx_stage_player::StageVisualizationMode::AlwaysWaveformScope => {
                                        vx_stage_player::StageVisualizationMode::MinimalEmblemStage
                                    }
                                    vx_stage_player::StageVisualizationMode::MinimalEmblemStage => {
                                        vx_stage_player::StageVisualizationMode::AutoEmblemIdleWaveformActive
                                    }
                                };
                        }
                        ui.checkbox(
                            &mut self.hub.vx_system_spine_hub.docked_player.eq_enabled,
                            "5-Band EQ",
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        let pl_len = self.hub.vx_system_spine_hub.docked_player.playlist_titles.len();
                        for idx in 0..pl_len {
                            let active = self.hub.vx_system_spine_hub.docked_player.selected_playlist_idx == idx;
                            let title = self.hub.vx_system_spine_hub.docked_player.playlist_titles[idx].clone();
                            if ui.selectable_label(active, &title).clicked() {
                                self.hub.vx_system_spine_hub.docked_player.selected_playlist_idx = idx;
                                self.hub.vx_system_spine_hub.docked_player.media_title = title;
                            }
                        }
                    });
                    if self.hub.vx_system_spine_hub.docked_player.eq_enabled {
                        ui.horizontal_wrapped(|ui| {
                            for (b_idx, hz_lbl) in
                                ["60 Hz", "230 Hz", "910 Hz", "3.6 kHz", "14 kHz"]
                                    .iter()
                                    .enumerate()
                            {
                                ui.add(
                                    Slider::new(
                                        &mut self.hub.vx_system_spine_hub.docked_player.eq_bands_db
                                            [b_idx],
                                        -12.0..=12.0,
                                    )
                                    .text(*hz_lbl),
                                );
                            }
                        });
                    }
                }
                StudioWorkspacePage::VoiceAndLivingOemKits => {
                    ui.label(
                        RichText::new(
                            "WORKSPACE 5 · VX-VOICE v3.2 LISTENING REELS & SELF-UPDATING 4-KIT LIVING OEM EXPORTER",
                        )
                        .strong()
                        .color(palette.accent_ink),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for (r_idx, reel) in VX_VOICE_LISTENING_REELS.iter().enumerate() {
                            if let Some(cue) = reel.cues.first()
                                && ui.small_button(format!("Load {}", reel.title)).clicked()
                            {
                                self.audition_vx_voice_reel_at_cue(r_idx, cue.cue_seconds);
                            }
                        }
                        if ui.button("Universal C1 Hermite De-Clip").clicked() {
                            self.apply_universal_hermite_declip();
                        }
                        if ui.button("Vocal Stroke Rescue").clicked() {
                            self.apply_or_toggle_vocal_stroke_rescue();
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        for kit in [
                            VxFoundationKitId::Kit1VxVoiceCommsOem,
                            VxFoundationKitId::Kit2VxUniversalSpeakerDriver,
                            VxFoundationKitId::Kit3VxUniversalInputCapture,
                            VxFoundationKitId::Kit4VxUnifiedRecorderAndSpine,
                        ] {
                            let sel = self.hub.vx_system_spine_hub.selected_kit == kit;
                            if ui.selectable_label(sel, kit.short_label()).clicked() {
                                self.hub.vx_system_spine_hub.selected_kit = kit;
                            }
                        }
                        if ui.button("Open Dual-Track Kit Gate & Export .zip…").clicked() {
                            self.open_workstation_modal(
                                ActiveWorkstationModal::VxUnifiedHardwareAndKitsHub,
                            );
                        }
                    });
                }
            });
    }
}
