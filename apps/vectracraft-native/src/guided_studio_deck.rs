// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Top-Center `[ ★ Guided Studio | Pro Surgical ]` Doorway & Zero-Scroll 3-Column Guided Studio Deck.
//!
//! Shares one unified `AppSession` and `StudioRig` across both doorway modes with zero state reset:
//! - Card `1 · Source & De-Bake / Re-Bloom` (`Full Mix / Stereo Track` + `11` solo families,
//!   exact-residual `Original Reverb Remnant`, sibilance-guarded `8–18 kHz` `Re-Bloom`).
//! - Card `2 · Room & Live Polar Pattern Stage` (delegates to `guided_studio_stage_canvas`).
//! - Card `3 · Microphone, Constrained Visual Polar Selector & Isolated 3-D Orientation Cube`
//!   (exposing ONLY pickup patterns in `MicEntry::supported_patterns()` with inline polar-lobe
//!   diagrams, `Aim` cascade, Fair A/B monitor, and isolated negative-space 3-D cube).

#![forbid(unsafe_code)]

use crate::app::{
    StudioPalette, StudioVectorIcon, VectraCraftGpuiApp, artcraft_slider_row, cascade_pill_button,
    hud_caps_label, paint_isolated_3d_orientation_cube, paint_vector_icon,
    render_guided_cascade_popover_overlay, render_room_and_polar_stage_card, segmented_two_pill,
    studio_card_frame,
};
use crate::theme;
use egui::{
    FontFamily, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, WidgetInfo,
    WidgetType, pos2, vec2,
};
use vectracraft_mono::app_session::GuidedSourceRouting;
use vectracraft_mono::studio_catalog::{MicAimPreset, Pattern, Transducer};

/// Primary top-bar doorway mode sharing one authoritative `AppSession` and `StudioRig`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StudioDoorwayMode {
    /// Zero-headache 3-card studio workflow + upper live thermal spectrogram & stereo waveform.
    #[default]
    GuidedStudio,
    /// Full-bleed surgical spectral canvas + 6-tool vertical palette + categorized module drawer.
    ProSurgical,
}

/// Foreground non-displacing cascading family menus in Guided Studio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuidedCascadePopup {
    SourceFamily,
    RoomSize,
    WallMaterial,
    MicFamily,
    MicAim,
}

impl VectraCraftGpuiApp {
    pub fn set_studio_doorway_mode(&mut self, mode: StudioDoorwayMode) {
        self.doorway_mode = mode;
        self.open_guided_cascade = None;
        self.status_line = match mode {
            StudioDoorwayMode::GuidedStudio => {
                "Guided Studio active — De-Bake, 3-D Room & Constrained Microphone Stage linked live."
                    .to_owned()
            }
            StudioDoorwayMode::ProSurgical => {
                "Pro Surgical active — 6-Tool Spectral Canvas, Bezier Handles & Module Rack ready."
                    .to_owned()
            }
        };
        self.request_repaint();
    }

    pub fn toggle_guided_cascade(&mut self, popup: GuidedCascadePopup, anchor: Pos2) {
        if self.open_guided_cascade == Some(popup) {
            self.open_guided_cascade = None;
        } else {
            self.open_guided_cascade = Some(popup);
            self.guided_cascade_anchor = anchor;
            self.open_menu = None;
            self.workspace_dropdown_open = false;
        }
        self.request_repaint();
    }

    /// Re-synthesize live Guided Studio audio (`60 fps` fast preview during active drag, or full
    /// 6-band 3-D room + `LateRoomFdn` with `60 ms` equal-power cosine crossfade on release).
    pub fn refresh_guided_studio_live_audio(&mut self, fast_drag_preview: bool, crossfade: bool) {
        if let Some(live_art) = self
            .session
            .rebuild_guided_studio_artifact(fast_drag_preview, crossfade)
        {
            self.peaks_cache = None;
            if !fast_drag_preview {
                let max_hz = self.session.display.display_max_hz;
                let _ = self.bridge.submit_overview_visual(live_art.clone(), max_hz);
            }
            if self.transport.is_playing() && !fast_drag_preview {
                let sel = self.session.selection;
                let _ = self.transport.play_routed_stereo_artifact(
                    &live_art,
                    sel,
                    self.session.channel_domain,
                    self.session.channel_edit_target,
                    self.session.stereo_monitor_route,
                );
            }
        }
        self.request_repaint();
    }

    pub fn on_guided_stage_pose_edited(&mut self, dragging_now: bool) {
        let was_dragging = self.guided_stage_dragging;
        self.refresh_guided_studio_live_audio(dragging_now, was_dragging && !dragging_now);
    }

    /// Select a catalog microphone in Guided Studio, automatically clamping any unsupported
    /// polar pattern override so only valid physical patterns for that capsule remain active.
    pub fn select_guided_microphone(&mut self, catalog_idx: usize) {
        let slot_idx = self.session.rig.selected_mic;
        self.session.rig.swap_mic_model(slot_idx, catalog_idx);
        self.guided_selected_transducer = self
            .session
            .mics
            .get(self.session.rig.active_mic().catalog_index)
            .map_or(Transducer::Dynamic, |m| m.transducer);
        self.hub.is_dirty = true;
        self.refresh_guided_studio_live_audio(false, true);
    }

    /// Select a pickup pattern strictly from the active microphone's `supported_patterns()`.
    pub fn select_constrained_polar_pattern(&mut self, pat: Pattern) -> bool {
        let slot_idx = self.session.rig.selected_mic;
        let ok = self
            .session
            .rig
            .set_constrained_mic_pattern(slot_idx, pat, &self.session.mics);
        if ok {
            self.hub.is_dirty = true;
            self.refresh_guided_studio_live_audio(false, true);
        }
        ok
    }
}

/// Renders one visual polar-pattern pill pairing a miniature mathematical pickup-lobe diagram
/// with the pattern name (zero verbose text definitions).
fn polar_pattern_visual_chip(
    ui: &mut Ui,
    palette: &StudioPalette,
    pat: Pattern,
    selected: bool,
) -> bool {
    let font = FontId::new(10.4, FontFamily::Proportional);
    let fg = if selected {
        palette.on_accent
    } else {
        palette.ink
    };
    let gal = ui
        .painter()
        .layout_no_wrap(pat.label().to_owned(), font, fg);
    let w = 6.0 + 15.0 + 4.0 + gal.size().x + 7.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 23.0), Sense::click());
    let p = ui.painter();
    let fill = if selected {
        palette.accent
    } else if resp.hovered() {
        palette.wash_hover
    } else {
        palette.controls
    };
    let stroke_c = if selected {
        palette.accent_400
    } else {
        palette.line
    };
    p.rect(
        rect,
        theme::RADIUS,
        fill,
        Stroke::new(1.0, stroke_c),
        StrokeKind::Inside,
    );
    let lobe_rect =
        Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(14.0, 14.0));
    paint_vector_icon(p, lobe_rect, StudioVectorIcon::PolarLobe(pat), fg);
    p.galley_with_override_text_color(
        pos2(
            lobe_rect.right() + 4.0,
            rect.center().y - gal.size().y * 0.5,
        ),
        gal,
        fg,
    );
    let chip_label = format!("Polar: {}", pat.label());
    resp.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, selected, &chip_label));
    resp.on_hover_text(format!("{} pickup pattern", pat.label()))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// Render the 3-column Guided Studio Deck (`1 · Source & De-Bake`, `2 · Room & Live Polar Stage`,
/// `3 · Microphone & Orientation`) in the lower half of `VectorStudio`.
pub fn render_guided_studio_three_card_deck(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
    deck_height_px: f32,
) {
    let total_w = ui.available_width();
    let gap = 6.0_f32;
    let col1_w = ((total_w - 2.0 * gap) * 0.28).max(200.0);
    let col3_w = ((total_w - 2.0 * gap) * 0.31).max(220.0);
    let col2_w = (total_w - col1_w - col3_w - 2.0 * gap).max(240.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // ── COLUMN 1: 1 · SOURCE & DE-BAKE / RE-BLOOM ──
        ui.allocate_ui_with_layout(
            vec2(col1_w, deck_height_px),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                studio_card_frame(app.theme_mode, palette).show(ui, |ui| {
                    ui.set_min_height((deck_height_px - 18.0).max(180.0));
                    hud_caps_label(ui, palette, "1 · SOURCE & DE-BAKE / RE-BLOOM");
                    ui.add_space(4.0);

                    let is_full_mix = app.session.guided_studio.source_routing
                        == GuidedSourceRouting::FullMixStereoTrack;
                    let (src_icon, src_title) = if is_full_mix {
                        (
                            StudioVectorIcon::WaveformSource,
                            "Full Mix / Stereo Track".to_owned(),
                        )
                    } else {
                        let entry = app.session.current_source_entry();
                        (
                            StudioVectorIcon::for_source_symbol(entry.symbol),
                            entry.name.clone(),
                        )
                    };
                    let src_open =
                        app.open_guided_cascade == Some(GuidedCascadePopup::SourceFamily);
                    let s_resp = cascade_pill_button(
                        ui,
                        palette,
                        src_icon,
                        "SOURCE",
                        &src_title,
                        src_open,
                        ui.available_width(),
                        "Select Full Mix / Stereo Track or cascade into Voice & Instrument families",
                    );
                    if s_resp.clicked() {
                        app.toggle_guided_cascade(
                            GuidedCascadePopup::SourceFamily,
                            s_resp.rect.left_bottom(),
                        );
                    }

                    ui.add_space(6.0);

                    let mut debake_on = app.session.guided_studio.debake_enabled;
                    if ui
                        .checkbox(&mut debake_on, "De-Bake Baked Room & Mud")
                        .on_hover_text(
                            "Automatically strip baked-in room reverb while protecting transients and stereo panning",
                        )
                        .changed()
                    {
                        app.session.guided_studio.debake_enabled = debake_on;
                        app.refresh_guided_studio_live_audio(false, true);
                    }

                    let mut rem_f64 = f64::from(app.session.guided_studio.original_reverb_remnant);
                    let (rem_ch, rem_rel) =
                        artcraft_slider_row(ui, palette, "Orig Reverb", &mut rem_f64, 0.0);
                    if rem_ch {
                        app.session.guided_studio.original_reverb_remnant =
                            (rem_f64 as f32).clamp(0.0, 1.0);
                        app.refresh_guided_studio_live_audio(!rem_rel, rem_rel);
                    }

                    let mut air_f64 = f64::from(app.session.guided_studio.rebloom_air_amount);
                    let (air_ch, air_rel) =
                        artcraft_slider_row(ui, palette, "Re-Bloom Air", &mut air_f64, 0.45);
                    if air_ch {
                        app.session.guided_studio.rebloom_air_amount =
                            (air_f64 as f32).clamp(0.0, 1.0);
                        app.refresh_guided_studio_live_audio(!air_rel, air_rel);
                    }

                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(if is_full_mix {
                            "Stereo Guard: Virtual L/R pair active (no mono collapse or vocal formants)."
                        } else {
                            "Harmonic Guard: 8–18 kHz coherent overtone regrowth + De-Esser active."
                        })
                        .size(9.6)
                        .color(palette.muted),
                    );
                });
            },
        );

        // ── COLUMN 2: 2 · ROOM & LIVE POLAR PATTERN STAGE ──
        ui.allocate_ui_with_layout(
            vec2(col2_w, deck_height_px),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                render_room_and_polar_stage_card(ui, app, palette, deck_height_px);
            },
        );

        // ── COLUMN 3: 3 · MICROPHONE, CONSTRAINED POLAR & ORIENTATION CUBE ──
        ui.allocate_ui_with_layout(
            vec2(col3_w, deck_height_px),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                studio_card_frame(app.theme_mode, palette).show(ui, |ui| {
                    ui.set_min_height((deck_height_px - 18.0).max(180.0));
                    hud_caps_label(ui, palette, "3 · MICROPHONE & POLAR PATTERN");
                    ui.add_space(4.0);

                    let slot = app.session.rig.active_mic().clone();
                    let active_entry = app.session.mics.get(slot.catalog_index).cloned();
                    let (mic_tr, mic_title, supported_pats) = match &active_entry {
                        Some(m) => (
                            m.transducer,
                            format!("{} {}", m.brand, m.model),
                            m.supported_patterns(),
                        ),
                        None => (
                            Transducer::Dynamic,
                            "Studio Dynamic".to_owned(),
                            vec![Pattern::Cardioid],
                        ),
                    };

                    let mic_open = app.open_guided_cascade == Some(GuidedCascadePopup::MicFamily);
                    let m_resp = cascade_pill_button(
                        ui,
                        palette,
                        StudioVectorIcon::for_transducer(mic_tr),
                        mic_tr.short_label(),
                        &mic_title,
                        mic_open,
                        ui.available_width(),
                        "Cascade across 5 Transducer families and 972 archival studio microphones",
                    );
                    if m_resp.clicked() {
                        app.guided_selected_transducer = mic_tr;
                        app.toggle_guided_cascade(
                            GuidedCascadePopup::MicFamily,
                            m_resp.rect.left_bottom(),
                        );
                    }

                    ui.add_space(4.0);

                    // Constrained Visual Polar Pattern Selector (ONLY supported_patterns for this mic!)
                    let effective_pat = slot.effective_pattern(&app.session.mics);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
                        for &pat in &supported_pats {
                            let is_sel = effective_pat == pat;
                            if polar_pattern_visual_chip(ui, palette, pat, is_sel) && !is_sel {
                                let _ = app.select_constrained_polar_pattern(pat);
                            }
                        }
                    });

                    ui.add_space(4.0);

                    // Cascading Aim Orientation Menu
                    let cur_aim_preset = MicAimPreset::from_aim(&slot.aim);
                    let aim_open = app.open_guided_cascade == Some(GuidedCascadePopup::MicAim);
                    let a_resp = cascade_pill_button(
                        ui,
                        palette,
                        StudioVectorIcon::Cube3d,
                        "AIM",
                        cur_aim_preset.label(),
                        aim_open,
                        ui.available_width(),
                        "Orient 3-D microphone capsule (Face Performer, Back Wall 180°, Sideways ±90°, Tilt ±45°)",
                    );
                    if a_resp.clicked() {
                        app.toggle_guided_cascade(
                            GuidedCascadePopup::MicAim,
                            a_resp.rect.left_bottom(),
                        );
                    }

                    ui.add_space(4.0);

                    // Bottom Row: Fair A/B Loudness-Matched Switch + Export on Left;
                    // Isolated Negative-Space Read-Only 3-D Isometric Orientation Cube on Bottom-Right!
                    let rem_h = ui.available_height().max(72.0);
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::BOTTOM), |ui| {
                        let left_w = (ui.available_width() - 82.0).max(115.0);
                        ui.allocate_ui_with_layout(
                            vec2(left_w, rem_h),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let mut comp_f64 =
                                    f64::from(app.session.guided_studio.distance_loudness_comp);
                                let (cc, cr) = artcraft_slider_row(
                                    ui,
                                    palette,
                                    "Dist Level",
                                    &mut comp_f64,
                                    0.85,
                                );
                                if cc {
                                    app.session.guided_studio.distance_loudness_comp =
                                        (comp_f64 as f32).clamp(0.0, 1.0);
                                    app.refresh_guided_studio_live_audio(!cr, cr);
                                }
                                ui.add_space(3.0);
                                let hear_res = app.session.guided_studio.hear_studio_result;
                                if let Some(pick_studio) = segmented_two_pill(
                                    ui,
                                    palette,
                                    None,
                                    "Raw Original",
                                    Some(StudioVectorIcon::Sparkles),
                                    "Studio Result",
                                    hear_res,
                                    23.0,
                                    "Audition untouched raw input at matched loudness",
                                    "Audition loudness-matched Guided Studio output (-1.0 dBTP true-peak guarded)",
                                ) {
                                    app.session.guided_studio.hear_studio_result = pick_studio;
                                    app.refresh_guided_studio_live_audio(false, true);
                                }
                            },
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::BOTTOM), |ui| {
                            let aim_snap = app.session.rig.active_mic().aim;
                            let _ = paint_isolated_3d_orientation_cube(ui, palette, &aim_snap, 74.0);
                        });
                    });
                });
            },
        );
    });

    render_guided_cascade_popover_overlay(ui.ctx(), app, palette);
}
