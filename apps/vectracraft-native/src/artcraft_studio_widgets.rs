// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Storytold ArtCraft UI Widgets (`artcraft-native/src/ui/widgets.rs` `caps`, `hud`, `pill`,
//! `popover_frame`, `menu_row`, `blend`, and two-segment pills) parameterized over `StudioPalette`.

#![forbid(unsafe_code)]

use crate::app::{
    RADIUS, StudioPalette, StudioThemeMode, StudioVectorIcon, paint_vector_icon,
    studio_popover_shadow,
};
use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Galley, Margin, Rect, Response,
    Sense, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2,
};
use std::sync::Arc;

/// Storytold ArtCraft `.hud-label` uppercase mono layout (`artcraft-native/src/ui/widgets.rs`).
pub fn caps_galley(ui: &Ui, text: &str, size: f32, spacing: f32, color: Color32) -> Arc<Galley> {
    let format = egui::TextFormat {
        font_id: FontId::new(size, FontFamily::Monospace),
        color,
        extra_letter_spacing: spacing,
        ..Default::default()
    };
    ui.painter()
        .layout_job(egui::text::LayoutJob::single_section(
            text.to_uppercase(),
            format,
        ))
}

pub fn hud_caps_label(ui: &mut Ui, palette: &StudioPalette, text: &str) -> Response {
    let galley = caps_galley(ui, text, 10.2, 0.8, palette.accent_ink);
    let (rect, resp) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, palette.accent_ink);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    resp
}

/// Paints `fg` over `bg` for opaque hover surfaces (`artcraft-native/src/ui/widgets.rs`).
pub fn blend_colors(bg: Color32, fg: Color32) -> Color32 {
    let a = f32::from(fg.a()) / 255.0;
    let mix = |b: u8, f: u8| (f32::from(b) * (1.0 - a) + f32::from(f) * a).round() as u8;
    let fg_u = fg.to_srgba_unmultiplied();
    Color32::from_rgb(
        mix(bg.r(), fg_u[0]),
        mix(bg.g(), fg_u[1]),
        mix(bg.b(), fg_u[2]),
    )
}

/// Sleek architectural studio card frame (`1 px` solid hairline in both `ArtCraft Classic` and
/// `VX Luxury Gold` — explicitly zero dashed stitching and zero decorative corner brackets).
pub fn studio_card_frame(mode: StudioThemeMode, palette: &StudioPalette) -> Frame {
    let border_color = if mode == StudioThemeMode::VxLuxuryHeritage {
        palette.line_strong
    } else {
        palette.line
    };
    Frame::new()
        .fill(palette.panel)
        .stroke(Stroke::new(1.0, border_color))
        .corner_radius(RADIUS)
        .inner_margin(Margin::symmetric(10, 8))
}

/// Storytold ArtCraft popover frame (`artcraft-native/src/ui/widgets.rs`).
pub fn artcraft_popover_frame(palette: &StudioPalette) -> Frame {
    Frame::new()
        .fill(palette.chrome)
        .stroke(Stroke::new(1.0, palette.accent))
        .corner_radius(RADIUS)
        .shadow(studio_popover_shadow())
        .inner_margin(Margin::same(6))
}

/// Storytold ArtCraft cascading toolbar pill (`artcraft-native/src/ui/widgets.rs` `pill`) with
/// leading monoline vector icon, small uppercase family caption, value title, and down chevron.
#[allow(clippy::too_many_arguments)]
pub fn cascade_pill_button(
    ui: &mut Ui,
    palette: &StudioPalette,
    icon: StudioVectorIcon,
    caption: &str,
    label: &str,
    open: bool,
    desired_width: f32,
    tip: &str,
) -> Response {
    let enabled = ui.is_enabled();
    let cap_gal = caps_galley(ui, caption, 8.8, 0.5, palette.muted);
    let val_gal = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::new(11.5, FontFamily::Proportional),
        palette.ink_strong,
    );
    let auto_w = 8.0 + 14.0 + 6.0 + cap_gal.size().x + 6.0 + val_gal.size().x + 18.0;
    let w = desired_width.max(auto_w.min(ui.available_width().max(96.0)));
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
    let hovered = resp.hovered() && enabled;
    let fill = if open || hovered {
        blend_colors(palette.controls, palette.wash_hover)
    } else {
        palette.controls
    };
    let stroke_c = if open { palette.accent } else { palette.line };
    let p = ui.painter();
    p.rect(
        rect,
        RADIUS,
        fill,
        Stroke::new(1.0, stroke_c),
        StrokeKind::Inside,
    );
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(13.0, 13.0));
    paint_vector_icon(p, icon_rect, icon, palette.accent_ink);
    let cap_x = icon_rect.right() + 5.0;
    p.galley(
        pos2(cap_x, rect.center().y - cap_gal.size().y * 0.5),
        cap_gal.clone(),
        palette.muted,
    );
    let val_x = cap_x + cap_gal.size().x + 6.0;
    let max_val_w = (rect.right() - 18.0 - val_x).max(24.0);
    let clipped = Rect::from_min_max(
        pos2(val_x, rect.top()),
        pos2(val_x + max_val_w, rect.bottom()),
    );
    p.with_clip_rect(clipped).galley(
        pos2(val_x, rect.center().y - val_gal.size().y * 0.5),
        val_gal,
        palette.ink_strong,
    );
    let chev_rect =
        Rect::from_center_size(pos2(rect.right() - 10.0, rect.center().y), vec2(11.0, 11.0));
    paint_vector_icon(p, chev_rect, StudioVectorIcon::ChevronDown, palette.muted);
    let acc_label = format!("{caption}: {label}");
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, &acc_label));
    resp.on_hover_text(tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Highlighted two-segment ArtCraft switch (`[ ★ Guided Studio | Pro Surgical ]`,
/// `Move: [ Mic | Sound Source ]`, and `[ Hear Raw Original | ★ Hear Studio Result ]`).
#[allow(clippy::too_many_arguments)]
pub fn segmented_two_pill(
    ui: &mut Ui,
    palette: &StudioPalette,
    left_icon: Option<StudioVectorIcon>,
    left_label: &str,
    right_icon: Option<StudioVectorIcon>,
    right_label: &str,
    right_selected: bool,
    height_px: f32,
    left_tip: &str,
    right_tip: &str,
) -> Option<bool> {
    let mut picked: Option<bool> = None;
    Frame::new()
        .fill(palette.sunken)
        .stroke(Stroke::new(1.0, palette.line))
        .corner_radius(RADIUS)
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (is_right, ic_opt, lbl, tip) in [
                    (false, left_icon, left_label, left_tip),
                    (true, right_icon, right_label, right_tip),
                ] {
                    let active = right_selected == is_right;
                    let font = FontId::new(11.0, FontFamily::Proportional);
                    let fg = if active {
                        palette.on_accent
                    } else {
                        palette.ink
                    };
                    let gal = ui.painter().layout_no_wrap(lbl.to_owned(), font, fg);
                    let ic_w = if ic_opt.is_some() { 16.0 } else { 0.0 };
                    let seg_w = 10.0 + ic_w + gal.size().x + 10.0;
                    let (rect, resp) =
                        ui.allocate_exact_size(vec2(seg_w, height_px - 4.0), Sense::click());
                    let p = ui.painter();
                    if active {
                        p.rect(
                            rect,
                            CornerRadius::same(2),
                            palette.accent,
                            Stroke::NONE,
                            StrokeKind::Inside,
                        );
                    } else if resp.hovered() {
                        p.rect_filled(rect, CornerRadius::same(2), palette.wash_hover);
                    }
                    let mut x = rect.left() + 8.0;
                    if let Some(ic) = ic_opt {
                        let ir = Rect::from_center_size(
                            pos2(x + 6.0, rect.center().y),
                            vec2(12.5, 12.5),
                        );
                        paint_vector_icon(p, ir, ic, fg);
                        x += 16.0;
                    }
                    p.galley_with_override_text_color(
                        pos2(x, rect.center().y - gal.size().y * 0.5),
                        gal,
                        fg,
                    );
                    resp.widget_info(|| {
                        WidgetInfo::selected(WidgetType::Button, true, active, lbl)
                    });
                    if resp
                        .on_hover_text(tip)
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        picked = Some(is_right);
                    }
                }
            });
        });
    picked
}

/// Specification for a Storytold ArtCraft cascading menu row (`artcraft-native/src/ui/widgets.rs` `menu_row`).
#[derive(Clone, Copy)]
pub struct CascadeMenuRowSpec<'a> {
    pub icon: StudioVectorIcon,
    pub title: &'a str,
    pub subtitle: Option<&'a str>,
    pub selected: bool,
    pub has_submenu: bool,
    pub highlighted: bool,
}

/// Storytold ArtCraft cascading menu row (`artcraft-native/src/ui/widgets.rs` `menu_row`).
pub fn cascade_menu_row(
    ui: &mut Ui,
    palette: &StudioPalette,
    spec: CascadeMenuRowSpec<'_>,
) -> Response {
    let CascadeMenuRowSpec {
        icon,
        title,
        subtitle,
        selected,
        has_submenu,
        highlighted,
    } = spec;
    let h = if subtitle.is_some() { 36.0 } else { 25.0 };
    let (rect, resp) =
        ui.allocate_exact_size(vec2(ui.available_width().max(180.0), h), Sense::click());
    let p = ui.painter();
    if resp.hovered() || highlighted {
        p.rect_filled(rect, RADIUS, palette.wash_hover);
    } else if selected {
        p.rect_filled(rect, RADIUS, palette.wash_selected);
    }
    let ic_rect =
        Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(13.5, 13.5));
    paint_vector_icon(p, ic_rect, icon, palette.accent_ink);
    let x = rect.left() + 26.0;
    match subtitle {
        Some(sub) => {
            p.text(
                pos2(x, rect.center().y - 6.0),
                Align2::LEFT_CENTER,
                title,
                FontId::new(11.5, FontFamily::Proportional),
                palette.ink_strong,
            );
            p.text(
                pos2(x, rect.center().y + 6.5),
                Align2::LEFT_CENTER,
                sub,
                FontId::new(9.8, FontFamily::Proportional),
                palette.muted,
            );
        }
        None => {
            p.text(
                pos2(x, rect.center().y),
                Align2::LEFT_CENTER,
                title,
                FontId::new(11.5, FontFamily::Proportional),
                palette.ink_strong,
            );
        }
    }
    let trail =
        Rect::from_center_size(pos2(rect.right() - 11.0, rect.center().y), vec2(11.5, 11.5));
    if selected {
        paint_vector_icon(p, trail, StudioVectorIcon::Check, palette.accent_ink);
    } else if has_submenu {
        paint_vector_icon(p, trail, StudioVectorIcon::ChevronRight, palette.muted);
    }
    resp.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, selected, title));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
