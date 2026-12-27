// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Primary three-pane ArtCraft GPUI `Render` implementation for `VectraCraftGpuiApp`.

#![forbid(unsafe_code)]

use super::{
    ActiveWorkstationModal, AudioCanvasData, FitView, HelpAboutTab, OpenHelpModal,
    OpenPreferencesModal, OpenShortcutOverlay, PlayPause, QuitApp, RedoEdit, SelectCaptureTake,
    SelectDryTake, SelectOriginalTake, SelectPreviewTake, StopTransport, TileViewportRequest,
    ToggleLoudnessBypass, UndoEdit, VectraCraftGpuiApp, ZoomIn, ZoomOut, audio_canvas_element,
    render_active_workstation_modal, render_center_two_take_ab_strip, render_help_about_modal,
    render_inspector, render_left_zero_handle_library_card, render_zero_copy_toolbar_pill,
};
use crate::theme;
use gpui::{
    Context, FontWeight, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Render, Window, div, prelude::*, px,
};
use std::sync::Arc;
use vectracraft_mono::app_session::DisplayTake;
use vectracraft_mono::platform;
use vectracraft_mono::visualization::FrequencyScale;

impl Render for VectraCraftGpuiApp {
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
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::ink_strong())
                            .child("VectraCraft"),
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
                        !self.is_clickwrap_eula_accepted(),
                        cx,
                        |this, cx| this.trigger_open_wav_dialog(cx),
                    ))
                    .child(Self::header_btn(
                        "load-demo-ref",
                        "Demo Ref",
                        false,
                        !self.is_clickwrap_eula_accepted(),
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
                    .child(render_zero_copy_toolbar_pill(self, cx))
                    .child(Self::header_btn(
                        "open-batch-queue",
                        format!("Batch ({})", self.hub.batch_queue.len()),
                        self.hub.active_modal == Some(ActiveWorkstationModal::BatchQueue),
                        false,
                        cx,
                        |this, cx| {
                            this.open_workstation_modal(ActiveWorkstationModal::BatchQueue, cx);
                        },
                    ))
                    .child(Self::header_btn(
                        "open-preferences",
                        "Prefs",
                        self.hub.active_modal == Some(ActiveWorkstationModal::Preferences),
                        false,
                        cx,
                        |this, cx| {
                            this.open_workstation_modal(ActiveWorkstationModal::Preferences, cx);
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
                        self.hub.active_modal == Some(ActiveWorkstationModal::UpdateManager),
                        false,
                        cx,
                        |this, cx| {
                            this.open_workstation_modal(ActiveWorkstationModal::UpdateManager, cx);
                        },
                    ))
                    .child(Self::header_btn(
                        "open-shortcuts-btn",
                        "?",
                        self.hub.active_modal == Some(ActiveWorkstationModal::ShortcutOverlay),
                        false,
                        cx,
                        |this, cx| {
                            this.open_workstation_modal(
                                ActiveWorkstationModal::ShortcutOverlay,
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
                                    .font_weight(FontWeight::SEMIBOLD)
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
                                    .font_weight(FontWeight::SEMIBOLD)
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
                    .child(render_left_zero_handle_library_card(self, cx)),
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

        let workspace = if !self.is_clickwrap_eula_accepted() {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .p(px(10.0))
                .gap(px(6.0))
                .bg(theme::sunken())
                .child(self.render_first_launch_clickwrap_eula_card(cx))
        } else {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .p(px(10.0))
                .gap(px(6.0))
                .bg(theme::sunken())
                .child(import_and_cursor_strip)
                .child(render_center_two_take_ab_strip(self, cx))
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
                )
        };

        let mut root = div()
            .id("vectracraft-gpui-root")
            .relative()
            .key_context("VectraCraftWorkspace")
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
                if this.hub.active_modal == Some(ActiveWorkstationModal::ShortcutOverlay) {
                    this.close_workstation_modal(cx);
                } else {
                    this.open_workstation_modal(ActiveWorkstationModal::ShortcutOverlay, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleLoudnessBypass, _, cx| {
                this.toggle_loudness_matched_bypass(cx);
            }))
            .on_action(cx.listener(|this, _: &OpenPreferencesModal, _, cx| {
                this.open_workstation_modal(ActiveWorkstationModal::Preferences, cx);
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
            root = root.child(render_help_about_modal(help_tab, &self.settings, cx));
        }

        if let Some(workstation_modal) = self.hub.active_modal {
            root = root.child(render_active_workstation_modal(self, workstation_modal, cx));
        }

        root
    }
}
