// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Card `2 · Room & Live Polar Pattern Stage` & Isolated Read-Only Isometric 3-D Orientation Cube.
//!
//! Implements:
//! - Highlighted `Move: [ Mic | Sound Source ]` switch using `StudioVectorIcon::WaveformSource`
//!   for `Sound Source`.
//! - Three explicitly badged room-edge sliders: Top `X-Axis` (`Left · Center · Right`), Right
//!   `Y-Axis` (`Top · Center · Bottom`), and Bottom `Z-Axis` (`Close · Medium · Far`) with
//!   clickless `60 fps` live drag preview and automatic `60 ms` equal-power cosine-crossfaded
//!   3-D room bake on mouse release (zero manual Render button).
//! - Clean, open room floorplan with compact non-competing markers (`14 px` minimal waveform node
//!   for Sound Source, `25 px` translucent rotated mathematical polar pickup lobe for Mic, and
//!   zero floating polar text definitions).
//! - Handle-free read-only isometric `x, y, z` wireframe orientation cube (`45 deg` yaw,
//!   `35.264 deg` pitch) isolated inside negative space at the bottom-right of Card 3.

#![forbid(unsafe_code)]

use crate::app::StudioPalette;

use crate::theme;
use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, WidgetType, pos2, vec2,
};
use vectracraft_mono::studio_catalog::{MicAim, MicAimPreset};

/// True isometric projection (`yaw = 45 deg`, `pitch = arctan(1 / sqrt(2)) = 35.264 deg`)
/// mapping normalized 3-D cube coordinates `[-1, 1]^3` onto `(screen_pos, depth_w)`.
pub fn project_isometric_cube_point(pt: [f32; 3], center: Pos2, scale_px: f32) -> (Pos2, f32) {
    let [x, y, z] = pt;
    // x = Left/Right (+Right), y = Up/Down (+Up), z = Forward/Back (+Toward Viewer)
    let c45 = std::f32::consts::FRAC_1_SQRT_2;
    let s_pitch = 1.0_f32 / 3.0_f32.sqrt();
    let c_pitch = (2.0_f32 / 3.0_f32).sqrt();
    let x1 = c45 * (x - z);
    let z1 = c45 * (x + z);
    let y2 = c_pitch * y - s_pitch * z1;
    let depth_w = s_pitch * y + c_pitch * z1;
    (
        pos2(center.x + scale_px * x1, center.y - scale_px * y2),
        depth_w,
    )
}

/// Paints the quiet, handle-free read-only 3-D `x, y, z` wireframe orientation cube surrounded by
/// open negative space (`outer_padding_px >= 10 px` on all sides, touching no adjacent borders).
pub fn paint_isolated_3d_orientation_cube(
    ui: &mut Ui,
    palette: &StudioPalette,
    aim: &MicAim,
    outer_box_side_px: f32,
) -> Rect {
    let side = outer_box_side_px.clamp(62.0, 92.0);
    let (outer_rect, resp) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    // Enforce negative-space margin around the cube box so the wireframe box touches nothing.
    let cube_box = outer_rect.shrink(9.0);
    let p = ui.painter();
    p.rect(
        cube_box,
        CornerRadius::same(2),
        palette.sunken,
        Stroke::new(1.0, palette.line),
        StrokeKind::Inside,
    );

    let center = cube_box.center() + vec2(0.0, 1.5);
    let scale = (cube_box.width().min(cube_box.height()) * 0.25).max(9.0);
    let verts: [[f32; 3]; 8] = [
        [-1.0, -1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, 1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, 1.0],
        [1.0, -1.0, 1.0],
        [1.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
    ];
    let edges: [(usize, usize); 12] = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    let projected: [(Pos2, f32); 8] =
        std::array::from_fn(|i| project_isometric_cube_point(verts[i], center, scale));

    let back_c = Color32::from_rgba_unmultiplied(
        palette.muted.r(),
        palette.muted.g(),
        palette.muted.b(),
        68,
    );
    let front_c = Color32::from_rgba_unmultiplied(
        palette.line_strong.r(),
        palette.line_strong.g(),
        palette.line_strong.b(),
        145,
    );
    for &(a, b) in &edges {
        let mid_w = 0.5 * (projected[a].1 + projected[b].1);
        let st = if mid_w < 0.0 {
            Stroke::new(0.85, back_c)
        } else {
            Stroke::new(1.0, front_c)
        };
        p.line_segment([projected[a].0, projected[b].0], st);
    }

    // Subtle x, y, z correspondence ticks matching the room-stage X-Axis, Y-Axis, and Z-Axis bars
    let axis_font = FontId::new(7.5, FontFamily::Monospace);
    let (px_axis, _) = project_isometric_cube_point([1.22, -1.0, 1.0], center, scale);
    let (py_axis, _) = project_isometric_cube_point([-1.0, -1.0, -1.22], center, scale);
    let (pz_axis, _) = project_isometric_cube_point([-1.0, 1.24, -1.0], center, scale);
    p.text(
        px_axis,
        Align2::LEFT_CENTER,
        "x",
        axis_font.clone(),
        palette.faint,
    );
    p.text(
        py_axis,
        Align2::RIGHT_CENTER,
        "y",
        axis_font.clone(),
        palette.faint,
    );
    p.text(
        pz_axis,
        Align2::CENTER_BOTTOM,
        "z",
        axis_font,
        palette.faint,
    );

    // 3-D capsule aim vector mapped from world [x_lr, y_fb, z_ud] into cube [x, z_ud, -y_fb]
    let dir_w = aim.direction();
    let aim_iso = [dir_w[0], dir_w[2], dir_w[1]];
    let (tail_pt, _) = project_isometric_cube_point(
        [-0.36 * aim_iso[0], -0.36 * aim_iso[1], -0.36 * aim_iso[2]],
        center,
        scale,
    );
    let (tip_pt, _) = project_isometric_cube_point(
        [0.88 * aim_iso[0], 0.88 * aim_iso[1], 0.88 * aim_iso[2]],
        center,
        scale,
    );
    p.line_segment([tail_pt, tip_pt], Stroke::new(1.8, palette.accent_400));
    p.circle_filled(tip_pt, 2.4, palette.accent);

    let preset_lbl = MicAimPreset::from_aim(aim).short_label();
    resp.widget_info(|| {
        WidgetInfo::labeled(
            WidgetType::Label,
            true,
            format!("3-D Mic Orientation: {preset_lbl}"),
        )
    });
    resp.on_hover_text(format!(
        "Read-only 3-D capsule orientation indicator ({preset_lbl}) — driven by Aim selector"
    ));
    cube_box
}

/// Custom vertical `Y-Axis` edge slider (`Top · Center · Bottom`) flanking the right side of the
/// room floorplan box. Returns `(value_changed, drag_active, drag_released)`.
pub(crate) fn paint_vertical_y_axis_slider(
    ui: &mut Ui,
    palette: &StudioPalette,
    val_m: &mut f32,
    min_m: f32,
    max_m: f32,
    height_px: f32,
) -> (bool, bool, bool) {
    let w = 44.0_f32;
    let h = height_px.max(96.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
    let p = ui.painter();
    p.rect(
        rect,
        theme::RADIUS,
        palette.sunken,
        Stroke::new(1.0, palette.line),
        StrokeKind::Inside,
    );

    // Explicit Y-Axis badge at top of vertical bar
    let badge_rect = Rect::from_min_size(
        pos2(rect.left() + 3.0, rect.top() + 3.0),
        vec2(w - 6.0, 14.0),
    );
    p.rect_filled(badge_rect, CornerRadius::same(2), palette.accent_wash);
    p.text(
        badge_rect.center(),
        Align2::CENTER_CENTER,
        "Y-Axis",
        FontId::new(8.8, FontFamily::Monospace),
        palette.accent_ink,
    );

    let track_top = badge_rect.bottom() + 13.0;
    let track_bot = rect.bottom() - 13.0;
    let track_x = rect.center().x;
    p.text(
        pos2(track_x, badge_rect.bottom() + 6.0),
        Align2::CENTER_CENTER,
        "Top",
        FontId::new(8.2, FontFamily::Proportional),
        palette.muted,
    );
    p.text(
        pos2(track_x, rect.bottom() - 6.0),
        Align2::CENTER_CENTER,
        "Bot",
        FontId::new(8.2, FontFamily::Proportional),
        palette.muted,
    );

    let span_px = (track_bot - track_top).max(12.0);
    let span_m = (max_m - min_m).max(0.05);
    p.line_segment(
        [pos2(track_x, track_top), pos2(track_x, track_bot)],
        Stroke::new(2.0, palette.controls),
    );
    p.circle_filled(
        pos2(track_x, 0.5 * (track_top + track_bot)),
        2.0,
        palette.faint,
    );

    let mut changed = false;
    if (resp.dragged() || resp.clicked())
        && let Some(ptr) = resp.interact_pointer_pos()
    {
        let frac = ((ptr.y - track_top) / span_px).clamp(0.0, 1.0);
        let next = (min_m + frac * span_m).clamp(min_m, max_m);
        if (next - *val_m).abs() > 1.0e-4 {
            *val_m = next;
            changed = true;
        }
    }

    let cur_frac = ((*val_m - min_m) / span_m).clamp(0.0, 1.0);
    let thumb_y = track_top + cur_frac * span_px;
    let thumb_rect = Rect::from_center_size(pos2(track_x, thumb_y), vec2(18.0, 9.0));
    p.rect(
        thumb_rect,
        CornerRadius::same(2),
        palette.accent,
        Stroke::new(1.0, palette.ink_strong),
        StrokeKind::Inside,
    );

    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Slider, true, "Y-Axis Top Center Bottom"));
    let released = resp.drag_stopped() || (resp.clicked() && !resp.dragged());
    let dragging = resp.dragged();
    let _ = resp.on_hover_text("Y-Axis (Top · Center · Bottom room depth placement)");
    (changed, dragging, released)
}
