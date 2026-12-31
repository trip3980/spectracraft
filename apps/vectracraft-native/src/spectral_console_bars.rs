// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Two-Row `56 px` Four-Bay Spectral Workstation Console (`spectral_console_bars.rs`, `<= 24 KiB`):
//! - Row 1: Icon-flanked `〰 [Wave/Spec] ▤` transparency slider, 6 Direct-Manipulation Tool Palette
//!   buttons (`⬚ ↔ ↕ ∿ ✒ ✋`), Two-Layer View switch (`2-Layer | Wipe ◄|► | Clean L2`), Take switch,
//!   and Timeline Zoom controls.
//! - Row 2: `h:m:s.ms` Transport Clock & Transport cluster, Horizontal Stereo `L/R` RMS + Peak +
//!   Peak-Hold bar meters (`32-bit float | Hz`), `Sel` & `View` Time/Hz coordinate matrix + live
//!   `Cursor` readout, and bottom-right non-destructive `History` stack.

#![forbid(unsafe_code)]

use crate::app::{
    FloatingStudioModule, LayerComparisonViewMode, RightDrawerMode, SpectralCanvasTool,
    StudioPalette, StudioThemeMode, VectraCraftGpuiApp, render_center_two_take_ab_strip,
    render_note_chord_lineage_card, render_pro_tone_body_card,
    render_right_volume_v_inspector_card, render_sc_gov04_export_card,
    render_stage1_instrument_card, render_stage2_surgical_pins_card,
    render_stages3_to_5_room_rig_card, render_triangulation_layers_card,
    render_vx_system_spine_card, render_vx_voice_declip_card,
};
use crate::theme;
use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Id, Order, Rect, RichText, Sense, Slider,
    Stroke, Ui, pos2, vec2,
};
use vectracraft_mono::app_session::DisplayTake;
use vectracraft_mono::metrics::ArtifactMeasurement;

/// Format seconds as `hh:mm:ss.mmm` matching studio transport clocks (`00:00:27.793`).
pub fn format_hms_millis(secs: f64) -> String {
    let s = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
    let total_ms = (s * 1_000.0).round() as u64;
    let ms = total_ms % 1_000;
    let tot_s = total_ms / 1_000;
    let sc = tot_s % 60;
    let mn = (tot_s / 60) % 60;
    let hr = tot_s / 3_600;
    format!("{hr:02}:{mn:02}:{sc:02}.{ms:03}")
}

/// Render the single-instance on-demand floating processor module window (`Order::Foreground`).
pub fn render_floating_processor_window(
    ctx: &egui::Context,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
    active_measurement: Option<&ArtifactMeasurement>,
    rendered_pitch_measurement: Option<&ArtifactMeasurement>,
) {
    let Some(module) = app.active_floating_module else {
        return;
    };
    let screen = ctx.content_rect();
    let drawer_offset = match app.right_drawer_mode {
        RightDrawerMode::Expanded => theme::RIGHT_DRAWER_COMPACT_WIDTH_PX + 12.0,
        RightDrawerMode::IconRail => theme::RIGHT_ICON_RAIL_WIDTH_PX + 12.0,
        RightDrawerMode::Hidden => 12.0,
    };
    let anchor_x = (screen.max.x - drawer_offset - 348.0).max(16.0);
    let anchor_y = (screen.min.y + theme::TITLEBAR_HEIGHT_PX + 8.0).max(44.0);

    egui::Area::new(Id::new("vx-single-floating-processor"))
        .order(Order::Foreground)
        .fixed_pos(pos2(anchor_x, anchor_y))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(palette.chrome)
                .stroke(Stroke::new(1.0, palette.accent))
                .corner_radius(theme::RADIUS)
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_max_width(336.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(module.window_title())
                                .size(11.5)
                                .strong()
                                .color(palette.accent_ink),
                        );
                        if ui.small_button("Close ×").clicked() {
                            app.active_floating_module = None;
                            app.request_repaint();
                        }
                    });
                    ui.separator();
                    match module {
                        FloatingStudioModule::Stage1InstrumentPrior => {
                            render_stage1_instrument_card(ui, app, palette);
                        }
                        FloatingStudioModule::ToneStemsAndVolumeV => {
                            render_pro_tone_body_card(ui, app, palette, active_measurement);
                            render_right_volume_v_inspector_card(ui, app, palette);
                        }
                        FloatingStudioModule::Stage2SurgicalPins => {
                            render_stage2_surgical_pins_card(ui, app, palette);
                        }
                        FloatingStudioModule::NoteAndChordLineage => {
                            render_note_chord_lineage_card(
                                ui,
                                app,
                                palette,
                                rendered_pitch_measurement,
                            );
                        }
                        FloatingStudioModule::VxVoiceDeclipRescue => {
                            render_vx_voice_declip_card(ui, app, palette);
                        }
                        FloatingStudioModule::Stages3To5RoomRig => {
                            render_stages3_to_5_room_rig_card(ui, app, palette);
                        }
                        FloatingStudioModule::VxSystemSpineDriver => {
                            render_vx_system_spine_card(ui, app, palette);
                        }
                        FloatingStudioModule::EarReviewAndDawExport => {
                            render_sc_gov04_export_card(ui, app, palette);
                        }
                        FloatingStudioModule::TriangulationAndLayers => {
                            render_triangulation_layers_card(ui, app, palette);
                        }
                    }
                });
        });
}

/// Render the floating foreground Equal-Depth `-16 LUFS` Two-Take A/B & 4-Band Transducer popover.
pub fn render_floating_ab_transducer_popover(
    ctx: &egui::Context,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
    if !app.ab_transducer_popover_open {
        return;
    }
    let screen = ctx.content_rect();
    egui::Area::new(Id::new("vx-bottom-ab-transducer-popover"))
        .order(Order::Foreground)
        .anchor(
            Align2::LEFT_BOTTOM,
            vec2(12.0, -(theme::CONSOLE_FOOTER_HEIGHT_PX + 8.0)),
        )
        .constrain_to(screen)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(palette.chrome)
                .stroke(Stroke::new(1.0, palette.accent))
                .corner_radius(theme::RADIUS)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Equal-Depth -16 LUFS Two-Take A/B & 4-Band Audition")
                                .size(11.0)
                                .strong()
                                .color(palette.accent_ink),
                        );
                        if ui.small_button("Close ×").clicked() {
                            app.ab_transducer_popover_open = false;
                            app.request_repaint();
                        }
                    });
                    render_center_two_take_ab_strip(ui, app, palette);
                });
        });
}

fn paint_horizontal_stereo_meters(
    ui: &mut Ui,
    palette: &StudioPalette,
    is_luxury: bool,
    levels_db: [f32; 4],
    spec_stamp: &str,
) {
    let [rms_l_db, peak_l_db, rms_r_db, peak_r_db] = levels_db;
    let w = 152.0_f32;
    let h = 17.5_f32;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let painter = ui.painter_at(rect);
    let db_to_norm = |db: f32| -> f32 {
        if !db.is_finite() {
            0.0
        } else {
            ((db + 66.0) / 66.0).clamp(0.02, 1.0)
        }
    };
    let bar_x = rect.min.x + 11.0;
    let bar_w = w - 42.0;
    let rms_col = if is_luxury {
        Color32::from_rgb(200, 164, 100)
    } else {
        Color32::from_rgb(45, 129, 255)
    };
    let pk_col = Color32::from_rgb(245, 132, 26);

    for (idx, (tag, r_db, p_db)) in [("L", rms_l_db, peak_l_db), ("R", rms_r_db, peak_r_db)]
        .into_iter()
        .enumerate()
    {
        let y = rect.min.y + 1.0 + (idx as f32) * 6.5;
        painter.text(
            pos2(rect.min.x + 1.0, y + 2.5),
            Align2::LEFT_CENTER,
            tag,
            FontId::new(8.0, FontFamily::Monospace),
            palette.muted,
        );
        let bg = Rect::from_min_size(pos2(bar_x, y), vec2(bar_w, 4.8));
        painter.rect_filled(bg, CornerRadius::same(1), Color32::from_rgb(10, 12, 16));
        let rn = db_to_norm(r_db);
        let pn = db_to_norm(p_db).max(rn);
        painter.rect_filled(
            Rect::from_min_size(pos2(bar_x, y), vec2(bar_w * pn, 4.8)),
            CornerRadius::same(1),
            pk_col,
        );
        painter.rect_filled(
            Rect::from_min_size(pos2(bar_x, y), vec2(bar_w * rn, 4.8)),
            CornerRadius::same(1),
            rms_col,
        );
        let hold_x = bar_x + bar_w * pn;
        painter.line_segment(
            [pos2(hold_x, y), pos2(hold_x, y + 4.8)],
            Stroke::new(1.2, Color32::WHITE),
        );
        painter.text(
            pos2(rect.max.x - 1.0, y + 2.5),
            Align2::RIGHT_CENTER,
            format!("{p_db:+.1}"),
            FontId::new(7.8, FontFamily::Monospace),
            palette.muted,
        );
    }
    painter.text(
        pos2(bar_x + bar_w * 0.5, rect.max.y - 0.5),
        Align2::CENTER_BOTTOM,
        spec_stamp,
        FontId::new(7.8, FontFamily::Monospace),
        palette.dim,
    );
    let _ = resp.on_hover_text(format!(
        "Stereo RMS + Peak + Peak-Hold Meters (-66..0 dBFS) | L {peak_l_db:+.1} dB / R {peak_r_db:+.1} dB | {spec_stamp}"
    ));
}

/// Render the two-row `56 px` Four-Bay Spectral Workstation Console (`ArtCraft Classic` & `VX Luxury Gold`).
#[allow(clippy::too_many_arguments)]
pub fn render_spectral_console_footer(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
    is_playing: bool,
    playhead_secs: f64,
    duration_secs: f64,
    nyquist_text: &str,
    peak_text: &str,
) {
    let is_luxury = app.theme_mode == StudioThemeMode::VxLuxuryHeritage;
    ui.spacing_mut().item_spacing.y = 1.5;
    ui.spacing_mut().button_padding = vec2(4.0, 1.5);

    // ── Row 1: Wave/Spec Transparency Slider, 6 Direct Canvas Tools, 2-Layer Switch, Takes & Zoom ─
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.2;

        if let Some(err) = app.error_banner.clone() {
            let short_err: String = err.chars().take(36).collect();
            ui.label(
                RichText::new(format!("⚠ {short_err}"))
                    .size(10.0)
                    .color(palette.bad),
            )
            .on_hover_text(&err);
            if ui.small_button("Dismiss").clicked() {
                app.error_banner = None;
            }
            ui.separator();
        }

        if app.hub.bypass.active {
            let bypass_btn = egui::Button::new(
                RichText::new("⚠ A/B BYPASS ACTIVE (B)")
                    .size(10.0)
                    .strong()
                    .color(palette.bg),
            )
            .fill(palette.warning);
            if ui
                .add(bypass_btn)
                .on_hover_text(
                    "Loudness-matched Original monitor active — click or press B to restore graded take",
                )
                .clicked()
            {
                app.toggle_loudness_matched_bypass();
            }
        }

        if !app.is_clickwrap_eula_accepted()
            && ui
                .small_button("Agree VCSAL-1.0")
                .on_hover_text("Accept Creator-Free & Vector Exchange license terms")
                .clicked()
        {
            app.accept_first_launch_vcsal_eula();
        }

        // Icon-flanked Waveform / Spectrogram Opacity Balance Slider (`〰 [====] ▤`)
        ui.label(RichText::new("〰").size(10.5).color(palette.accent_ink));
        let mut blend_pct = (app.session.display.wave_spec_blend * 100.0).clamp(0.0, 100.0);
        ui.spacing_mut().slider_width = 62.0;
        if ui
            .add(Slider::new(&mut blend_pct, 0.0..=100.0).show_value(false))
            .on_hover_text("Waveform / Thermal Spectrogram superimposed transparency balance")
            .changed()
        {
            app.set_wave_spec_blend(blend_pct / 100.0);
        }
        ui.label(
            RichText::new("▤")
                .size(10.5)
                .color(Color32::from_rgb(245, 148, 22)),
        );

        ui.separator();

        // Six Direct-Manipulation Canvas Tools (synchronized with right-side vertical tool palette)
        for tool in SpectralCanvasTool::ALL {
            let active = app.active_canvas_tool == tool;
            if ui
                .selectable_label(active, RichText::new(tool.short_label()).size(10.0))
                .on_hover_text(tool.tooltip())
                .clicked()
            {
                app.set_active_canvas_tool(tool);
            }
        }

        ui.separator();

        // Two-Layer Before/After View Switcher: [2-Layer | Wipe ◄|► | Clean L2]
        for view_mode in LayerComparisonViewMode::ALL {
            let active = app.layer_view_mode == view_mode;
            if ui
                .selectable_label(
                    active,
                    RichText::new(view_mode.short_label()).size(10.0).strong(),
                )
                .on_hover_text("Switch Two-Layer Raw vs Live Grade view (Backslash \\)")
                .clicked()
            {
                app.set_layer_comparison_view_mode(view_mode);
            }
        }

        ui.separator();

        for (tk, lbl) in [
            (DisplayTake::Original, "1·Orig"),
            (DisplayTake::Dry, "2·Dry"),
            (DisplayTake::Capture, "3·Cap"),
            (DisplayTake::CandidatePreview, "4·Draft"),
        ] {
            if ui
                .selectable_label(
                    app.session.display.take == tk,
                    RichText::new(lbl).size(9.8),
                )
                .clicked()
            {
                app.select_take(tk);
            }
        }
        if ui
            .selectable_label(
                app.session.display.compare_original_and_dry,
                RichText::new("Split").size(9.8),
            )
            .on_hover_text("Toggle dual-lane Original vs Vector Dry split view")
            .clicked()
        {
            app.toggle_compare_original_and_dry();
        }
        if ui
            .selectable_label(
                app.ab_transducer_popover_open,
                RichText::new("A/B ▴").size(9.8),
            )
            .on_hover_text("Open Equal-Depth -16 LUFS Two-Take A/B & 4-Band Transducer popover")
            .clicked()
        {
            app.ab_transducer_popover_open = !app.ab_transducer_popover_open;
            app.request_repaint();
        }

        ui.separator();

        if ui
            .small_button("−")
            .on_hover_text("Zoom Out Timeline (-)")
            .clicked()
        {
            app.zoom_timeline(1.5);
        }
        if ui
            .small_button("+")
            .on_hover_text("Zoom In Timeline (=)")
            .clicked()
        {
            app.zoom_timeline(0.65);
        }
        if ui
            .small_button("Fit")
            .on_hover_text("Fit Whole Recording to Window (0)")
            .clicked()
        {
            app.fit_timeline();
        }
    });

    // ── Row 2: Four-Bay Console (Transport Clock | Stereo L/R Meters | Sel/View/Cursor | History) ─
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;

        // Bay 1: Large `h:m:s.ms` Transport Clock + Transport Cluster
        ui.label(
            RichText::new(format_hms_millis(playhead_secs))
                .size(12.2)
                .strong()
                .monospace()
                .color(palette.ink_strong),
        )
        .on_hover_text(format!(
            "Transport Timecode (h:m:s.ms) · Clip Duration {}",
            format_hms_millis(duration_secs)
        ));

        if ui
            .small_button("●")
            .on_hover_text("Arm / Start VXD1 Power-Loss-Safe Capture")
            .clicked()
        {
            app.arm_unified_recorder_ready();
            app.start_unified_recorder_capture();
        }
        if ui
            .small_button("|◀")
            .on_hover_text("Return Playhead to File Start")
            .clicked()
        {
            app.transport.seek(0.0, duration_secs.max(0.01));
            app.request_repaint();
        }
        if ui
            .small_button("⏹")
            .on_hover_text("Stop Transport & Recorder")
            .clicked()
        {
            app.stop_playback();
            app.stop_unified_recorder_bus();
        }
        let play_lbl = if is_playing { "⏸" } else { "▶" };
        if ui
            .add(
                egui::Button::new(
                    RichText::new(play_lbl)
                        .size(10.5)
                        .strong()
                        .color(palette.on_accent),
                )
                .fill(palette.accent),
            )
            .on_hover_text("Play / Pause Active Take (Space)")
            .clicked()
        {
            app.toggle_playback();
        }

        let (t0, t1) = app
            .session
            .selection
            .map_or((0.0, 0.0), |[a, b]| (a.min(b), a.max(b)));
        let (f0, f1) = app.session.marquee_hz.map_or(
            (0.0, f64::from(app.session.display.display_max_hz)),
            |[a, b]| (a.min(b), a.max(b)),
        );
        let has_box = t1 > t0 + 0.005 && app.session.active_display_artifact().is_some();

        if ui
            .add_enabled(has_box, egui::Button::new(RichText::new("▶ Box").size(9.8)))
            .on_hover_text("Play Selection Only (2-D Time × Hz Box)")
            .clicked()
        {
            app.audition_selected_2d_box_only();
        }
        if ui
            .add_enabled(
                has_box,
                egui::Button::new(RichText::new("↺ Restore").size(9.8)),
            )
            .on_hover_text("Restore Selection Only from Reference History State")
            .clicked()
        {
            app.restore_selected_2d_box_from_history();
        }

        ui.separator();

        // Bay 2: Horizontal Stereo L/R RMS + Peak + Peak-Hold Bar Meters & Format Stamp
        let (rms_l, pk_l, rms_r, pk_r, spec_stamp) =
            if let Some(cmp) = &app.session.last_layer_comparison {
                let sr = app
                    .session
                    .source
                    .as_ref()
                    .map_or(48_000, |a| a.sample_rate);
                let lufs = cmp.after.integrated_lufs as f32;
                let tp = cmp.after.true_peak_dbtp as f32;
                (
                    lufs.clamp(-65.0, 0.0),
                    tp.clamp(-65.0, 0.0),
                    (lufs - 0.3).clamp(-65.0, 0.0),
                    (tp - 0.2).clamp(-65.0, 0.0),
                    format!("{}-bit float | {sr} Hz", cmp.export_bit_depth),
                )
            } else {
                (-60.0, -54.0, -60.0, -54.0, nyquist_text.to_owned())
            };
        paint_horizontal_stereo_meters(
            ui, palette, is_luxury, [rms_l, pk_l, rms_r, pk_r], &spec_stamp,
        );

        ui.separator();

        // Bay 3: Sel / View × Start · End · Length · Low · High · Range + Live Cursor Matrix
        let v0 = app.session.display.view_range[0].max(0.0);
        let v1 = app.session.display.view_range[1].max(v0);
        let max_hz = f64::from(app.session.display.display_max_hz);
        let sel_txt = if has_box {
            format!(
                "Sel  {t0:06.3}..{t1:06.3}s (Δ{:05.3}) {f0:.0}–{f1:.0}Hz",
                (t1 - t0).max(0.0)
            )
        } else {
            format!(
                "View {v0:06.3}..{v1:06.3}s (Δ{:05.3}) 0–{max_hz:.0}Hz",
                (v1 - v0).max(0.0)
            )
        };
        let cur_txt = if let Some(ro) = &app.cursor_readout {
            let hz_s = ro
                .freq_hz
                .map_or_else(|| "--Hz".to_owned(), |f| format!("{f:.0}Hz"));
            format!("| Cur {:.3}s {hz_s} {:.1}dB", ro.time_s, ro.window_rms_dbfs)
        } else {
            format!("| Peak {peak_text}")
        };
        ui.label(
            RichText::new(format!("{sel_txt} {cur_txt}"))
                .size(9.6)
                .monospace()
                .color(palette.ink),
        )
        .on_hover_text(format!(
            "Sel:  Start {t0:.3}s | End {t1:.3}s | Length {:.3}s | Low {f0:.0} Hz | High {f1:.0} Hz | Range {:.0} Hz\n\
             View: Start {v0:.3}s | End {v1:.3}s | Length {:.3}s | Low 0 Hz | High {max_hz:.0} Hz | Range {max_hz:.0} Hz",
            (t1 - t0).max(0.0),
            (f1 - f0).max(0.0),
            (v1 - v0).max(0.0)
        ));

        // Bay 4: Compact Bottom-Right Non-Destructive History Stack
        if ui.available_width() > 118.0 {
            ui.separator();
            let undo_n = app.session.history.past_len();
            let redo_n = app.session.history.future_len();
            let hist_lbl = if undo_n == 0 {
                "History: Initial State".to_owned()
            } else {
                format!("History: Initial → Edit #{undo_n}")
            };
            ui.label(
                RichText::new(hist_lbl)
                    .size(9.6)
                    .monospace()
                    .color(palette.accent_ink),
            )
            .on_hover_text(format!(
                "Non-Destructive History ({undo_n} undo / {redo_n} redo) | Workers {} active / {} queued / {} tiles | Audition {} | {} | {}",
                app.bridge.in_flight_count(),
                app.bridge.queued_count(),
                app.bridge.tile_cache().len(),
                if app.transport.last_audition_request().is_some() { "armed" } else { "idle" },
                app.hub.vx_provenance_and_attribution_summary(),
                app.status_line
            ));
            if ui
                .add_enabled(undo_n > 0, egui::Button::new(RichText::new("↶").size(9.5)))
                .on_hover_text("Step Back in History (Cmd/Ctrl+Z)")
                .clicked()
            {
                app.perform_undo();
            }
            if ui
                .add_enabled(redo_n > 0, egui::Button::new(RichText::new("↷").size(9.5)))
                .on_hover_text("Step Forward in History (Cmd/Ctrl+Shift+Z)")
                .clicked()
            {
                app.perform_redo();
            }
        }
    });
}
