// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Card `2 · Room & Live Polar Pattern Stage`: Waveform `Move` Switch, `X / Y / Z` Room-Edge
//! Sliders, Compact `14 px` Source Node & `25 px` Rotated Mathematical Polar Pickup Lobe.

#![forbid(unsafe_code)]

use crate::app::{
    GuidedCascadePopup, StudioPalette, StudioVectorIcon, VectraCraftGpuiApp, cascade_pill_button,
    hud_caps_label, paint_polar_lobe_rotated, paint_vector_icon, paint_vertical_y_axis_slider,
    segmented_two_pill, studio_card_frame,
};
use crate::theme;
use egui::{Color32, Pos2, Rect, Sense, Slider, Stroke, StrokeKind, Ui, pos2, vec2};
use vectracraft_mono::app_session::StageMoveTarget;

/// Render Card `2 · Room & Live Polar Pattern Stage` inside the 3-column Guided Studio deck.
pub fn render_room_and_polar_stage_card(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
    card_height_px: f32,
) {
    studio_card_frame(app.theme_mode, palette).show(ui, |ui| {
        ui.set_min_height((card_height_px - 18.0).max(180.0));
        ui.horizontal(|ui| {
            hud_caps_label(ui, palette, "2 · ROOM & LIVE POLAR STAGE");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let target = app.session.guided_studio.stage_move_target;
                if let Some(pick_source) = segmented_two_pill(
                    ui,
                    palette,
                    Some(StudioVectorIcon::MicCapsule),
                    "Mic",
                    Some(StudioVectorIcon::WaveformSource),
                    "Sound Source",
                    target == StageMoveTarget::SoundSource,
                    22.0,
                    "Move active Microphone across X, Y, and Z room sliders",
                    "Move Sound Source (waveform marker) across X, Y, and Z room sliders",
                ) {
                    app.session.guided_studio.stage_move_target = if pick_source {
                        StageMoveTarget::SoundSource
                    } else {
                        StageMoveTarget::Microphone
                    };
                    app.request_repaint();
                }
                ui.label(
                    egui::RichText::new("Move:")
                        .size(10.2)
                        .strong()
                        .color(palette.muted),
                );
            });
        });

        ui.add_space(3.0);

        // Cascading Room Size & Wall Material selectors with inline 1 px monoline vector icons
        let preset = app.session.rig.room_preset;
        let wall_idx = app.session.rig.surface_faces[0];
        let (wall_name, wall_cat) = app
            .session
            .surfaces
            .get(wall_idx)
            .map(|s| (s.name.clone(), s.category.clone()))
            .unwrap_or_else(|| ("Acoustic Wedge Foam".to_owned(), "Foam".to_owned()));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let half_w = ((ui.available_width() - 5.0) * 0.5).max(90.0);
            let room_open = app.open_guided_cascade == Some(GuidedCascadePopup::RoomSize);
            let r_resp = cascade_pill_button(
                ui,
                palette,
                StudioVectorIcon::for_room_preset(preset),
                "ROOM",
                preset.label(),
                room_open,
                half_w,
                "Choose studio room size preset (Direct, Small, Medium, Large, Open Field)",
            );
            if r_resp.clicked() {
                app.toggle_guided_cascade(GuidedCascadePopup::RoomSize, r_resp.rect.left_bottom());
            }

            let surf_open = app.open_guided_cascade == Some(GuidedCascadePopup::WallMaterial);
            let s_resp = cascade_pill_button(
                ui,
                palette,
                StudioVectorIcon::for_surface_category(&wall_cat),
                "WALLS",
                &wall_name,
                surf_open,
                half_w,
                "Choose acoustic surface material family and wall treatment",
            );
            if s_resp.clicked() {
                app.toggle_guided_cascade(
                    GuidedCascadePopup::WallMaterial,
                    s_resp.rect.left_bottom(),
                );
            }
        });

        ui.add_space(4.0);

        let [room_w, room_d, room_h] = app.session.rig.dimensions_m;
        let move_target = app.session.guided_studio.stage_move_target;
        let src_world = app.session.rig.source_pos_m();
        let mic_world = app
            .session
            .rig
            .mic_world_pos_m(app.session.rig.selected_mic);

        let (mut cur_x, mut cur_y) = match move_target {
            StageMoveTarget::Microphone => (mic_world[0], mic_world[1]),
            StageMoveTarget::SoundSource => (src_world[0], src_world[1]),
        };
        let min_x = 0.15_f32;
        let max_x = (room_w - 0.15).max(0.30);
        let min_y = 0.15_f32;
        let max_y = (room_d - 0.15).max(0.30);

        let mut any_changed = false;
        let mut any_dragging = false;
        let mut any_released = false;

        // TOP EDGE BAR: Explicit X-Axis | Left · Center · Right slider
        egui::Frame::new()
            .fill(palette.sunken)
            .stroke(Stroke::new(1.0, palette.line))
            .corner_radius(theme::RADIUS)
            .inner_margin(egui::Margin::symmetric(6, 2))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("X-Axis")
                            .size(9.5)
                            .monospace()
                            .strong()
                            .color(palette.accent_ink),
                    );
                    ui.label(egui::RichText::new("Left").size(9.2).color(palette.muted));
                    let x_resp = ui.add(
                        Slider::new(&mut cur_x, min_x..=max_x)
                            .show_value(false)
                            .trailing_fill(false),
                    );
                    ui.label(
                        egui::RichText::new("Center · Right")
                            .size(9.2)
                            .color(palette.muted),
                    );
                    if x_resp.changed() {
                        any_changed = true;
                        if !x_resp.dragged() {
                            any_released = true;
                        }
                    }
                    if x_resp.dragged() {
                        any_dragging = true;
                    }
                    if x_resp.drag_stopped() {
                        any_released = true;
                    }
                });
            });

        ui.add_space(3.0);

        // MIDDLE ROW: Wide-Open Room Floorplan + Right-Edge Vertical Y-Axis Bar
        let stage_h = (ui.available_height() - 34.0).clamp(108.0, 220.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let floor_w = (ui.available_width() - 48.0).max(120.0);
            let (floor_rect, floor_resp) =
                ui.allocate_exact_size(vec2(floor_w, stage_h), Sense::click_and_drag());
            let p = ui.painter();
            p.rect(
                floor_rect,
                theme::RADIUS,
                palette.sunken,
                Stroke::new(1.0, palette.line_strong),
                StrokeKind::Inside,
            );

            // Subtle architectural 4x4 floorplan grid lines (open negative space, zero clutter)
            let grid_c = Color32::from_rgba_unmultiplied(
                palette.line.r(),
                palette.line.g(),
                palette.line.b(),
                26,
            );
            for div in 1..4 {
                let fx = floor_rect.left() + floor_rect.width() * (div as f32 * 0.25);
                let fy = floor_rect.top() + floor_rect.height() * (div as f32 * 0.25);
                p.line_segment(
                    [
                        pos2(fx, floor_rect.top() + 1.0),
                        pos2(fx, floor_rect.bottom() - 1.0),
                    ],
                    Stroke::new(1.0, grid_c),
                );
                p.line_segment(
                    [
                        pos2(floor_rect.left() + 1.0, fy),
                        pos2(floor_rect.right() - 1.0, fy),
                    ],
                    Stroke::new(1.0, grid_c),
                );
            }

            // Optional direct drag inside the room floorplan moves the active Move target smoothly
            if (floor_resp.dragged() || floor_resp.clicked())
                && let Some(ptr) = floor_resp.interact_pointer_pos()
            {
                let ux =
                    ((ptr.x - floor_rect.left()) / floor_rect.width().max(1.0)).clamp(0.02, 0.98);
                let uy =
                    ((ptr.y - floor_rect.top()) / floor_rect.height().max(1.0)).clamp(0.02, 0.98);
                cur_x = (ux * room_w).clamp(min_x, max_x);
                cur_y = (uy * room_d).clamp(min_y, max_y);
                any_changed = true;
                if floor_resp.dragged() {
                    any_dragging = true;
                } else {
                    any_released = true;
                }
            }
            if floor_resp.drag_stopped() {
                any_released = true;
            }

            let map_world = |wx: f32, wy: f32| -> Pos2 {
                let nx = (wx / room_w.max(0.5)).clamp(0.04, 0.96);
                let ny = (wy / room_d.max(0.5)).clamp(0.06, 0.94);
                pos2(
                    floor_rect.left() + nx * floor_rect.width(),
                    floor_rect.top() + ny * floor_rect.height(),
                )
            };

            let src_pt = map_world(src_world[0], src_world[1]);
            let mic_pt = map_world(mic_world[0], mic_world[1]);

            // Subtle acoustic sightline connecting Sound Source and Microphone
            p.line_segment(
                [src_pt, mic_pt],
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(
                        palette.accent.r(),
                        palette.accent.g(),
                        palette.accent.b(),
                        52,
                    ),
                ),
            );

            // 1. Compact Sound Source Marker (~14 px diameter = 7 px radius circular waveform node)
            let src_active = move_target == StageMoveTarget::SoundSource;
            let src_stroke = if src_active {
                Stroke::new(1.5, palette.accent_400)
            } else {
                Stroke::new(1.0, palette.muted)
            };
            p.circle(src_pt, 7.5, palette.panel, src_stroke);
            let wave_rect = Rect::from_center_size(src_pt, vec2(10.0, 10.0));
            paint_vector_icon(
                p,
                wave_rect,
                StudioVectorIcon::WaveformSource,
                if src_active {
                    palette.accent_400
                } else {
                    palette.ink
                },
            );

            // 2. Compact Microphone Marker (~25 px translucent mathematical polar pickup lobe, zero text)
            let slot = app.session.rig.active_mic();
            let active_pat = slot.effective_pattern(&app.session.mics);
            let heading_rad = slot.aim.heading_z_deg.to_radians();
            let mic_active = move_target == StageMoveTarget::Microphone;
            let lobe_c = if mic_active {
                palette.accent_400
            } else {
                palette.accent
            };
            paint_polar_lobe_rotated(
                p,
                mic_pt,
                13.0,
                active_pat,
                heading_rad,
                Color32::from_rgba_unmultiplied(lobe_c.r(), lobe_c.g(), lobe_c.b(), 46),
                Stroke::new(if mic_active { 1.5 } else { 1.15 }, lobe_c),
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(lobe_c.r(), lobe_c.g(), lobe_c.b(), 120),
                ),
            );
            p.circle_filled(mic_pt, 2.6, palette.ink_strong);

            // RIGHT EDGE BAR: Explicit Y-Axis | Top · Center · Bottom vertical slider
            let (yc, yd, yr) =
                paint_vertical_y_axis_slider(ui, palette, &mut cur_y, min_y, max_y, stage_h);
            any_changed |= yc;
            any_dragging |= yd;
            any_released |= yr;
        });

        ui.add_space(3.0);

        // BOTTOM EDGE BAR: Explicit Z-Axis | Close · Medium · Far distance / depth slider
        let off = app.session.rig.active_mic().offset_m;
        let cur_dist_m = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2])
            .sqrt()
            .max(0.22);
        let max_z_dist = (room_d * 0.75).clamp(1.2, 12.0);
        let mut z_val = match move_target {
            StageMoveTarget::Microphone => cur_dist_m.clamp(0.22, max_z_dist),
            StageMoveTarget::SoundSource => src_world[2].clamp(0.20, (room_h - 0.20).max(0.40)),
        };
        let z_range = match move_target {
            StageMoveTarget::Microphone => 0.22..=max_z_dist,
            StageMoveTarget::SoundSource => 0.20..=(room_h - 0.20).max(0.40),
        };
        let mut z_changed = false;
        egui::Frame::new()
            .fill(palette.sunken)
            .stroke(Stroke::new(1.0, palette.line))
            .corner_radius(theme::RADIUS)
            .inner_margin(egui::Margin::symmetric(6, 2))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Z-Axis")
                            .size(9.5)
                            .monospace()
                            .strong()
                            .color(palette.accent_ink),
                    );
                    ui.label(egui::RichText::new("Close").size(9.2).color(palette.muted));
                    let z_resp = ui.add(
                        Slider::new(&mut z_val, z_range)
                            .show_value(false)
                            .trailing_fill(true),
                    );
                    ui.label(
                        egui::RichText::new(format!("Med · Far ({cur_dist_m:.2}m)"))
                            .size(9.0)
                            .monospace()
                            .color(palette.muted),
                    );
                    if z_resp.changed() {
                        z_changed = true;
                        any_changed = true;
                        if !z_resp.dragged() {
                            any_released = true;
                        }
                    }
                    if z_resp.dragged() {
                        any_dragging = true;
                    }
                    if z_resp.drag_stopped() {
                        any_released = true;
                    }
                });
            });

        if any_changed {
            match move_target {
                StageMoveTarget::Microphone => {
                    if z_changed {
                        // Scale radial vector from Sound Source along active bearing to exact Z-Axis distance
                        let dx = cur_x - src_world[0];
                        let dy = cur_y - src_world[1];
                        let dz = mic_world[2] - src_world[2];
                        let norm = (dx * dx + dy * dy + dz * dz).sqrt();
                        let (ux, uy, uz) = if norm > 1.0e-3 {
                            (dx / norm, dy / norm, dz / norm)
                        } else {
                            (0.0, 1.0, 0.0)
                        };
                        app.session.rig.set_active_mic_world_pos_m([
                            src_world[0] + ux * z_val,
                            src_world[1] + uy * z_val,
                            src_world[2] + uz * z_val,
                        ]);
                    } else {
                        app.session
                            .rig
                            .set_active_mic_world_pos_m([cur_x, cur_y, mic_world[2]]);
                    }
                }
                StageMoveTarget::SoundSource => {
                    app.session.rig.source_lock_center_xy = false;
                    app.session.rig.source_lock_height_5ft = false;
                    let next_z = if z_changed { z_val } else { src_world[2] };
                    app.session.rig.set_source_pos_m([cur_x, cur_y, next_z]);
                }
            }
            app.on_guided_stage_pose_edited(any_dragging && !any_released);
        } else if any_released && app.guided_stage_dragging {
            app.on_guided_stage_pose_edited(false);
        }
        app.guided_stage_dragging = any_dragging && !any_released;
    });
}
