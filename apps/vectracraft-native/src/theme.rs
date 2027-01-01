// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Dual-Theme Design System for `vectracraft-native` (`egui 0.36`):
//! 1. `StudioThemeMode::ArtCraftClassic` (default): canonical Storytold ArtCraft brutalist dark
//!    tokens (`storytold/artcraft` `artcraft-native/src/theme.rs` & `shell.rs`: near-black `#121316`
//!    background, `#101014` panel, `#0a0a0c` chrome, `#1e1f22` controls, `#2d81ff` electric blue,
//!    `3 px` pressable corners, `1 px` `white/15` hairlines).
//! 2. `StudioThemeMode::VxLuxuryHeritage`: sleek architectural warm espresso, smooth deep walnut,
//!    and solid `1 px` champagne-gold hairlines derived from `vx_stage_player::WarmClusterSolidTheme::canonical()`
//!    (`#140F0D` canvas, `#1A1412` shell, `#211916` walnut panel, `#453630` cluster core,
//!    `#C8A464` champagne gold, `#DFC088` luminous gold, `#FAF6F0` vellum ink).
//! 3. Embedded `192 x 192` transparent `VX` monogram emblem texture loader via
//!    `vx_stage_player::decode_embedded_emblem_rgba`.

#![forbid(unsafe_code)]

use egui::{
    Color32, ColorImage, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle,
    TextureHandle, TextureOptions, Visuals,
};
use vx_stage_player::{
    EMBEDDED_EMBLEM_HEIGHT, EMBEDDED_EMBLEM_WIDTH, RgbaColor, WarmClusterSolidTheme,
    decode_embedded_emblem_rgba,
};

// ── Canonical ArtCraft Geometry & Brutalist Constants ─────────────────────────

pub const CHROME_HEX: u32 = 0x0a0a0c;
pub const SUNKEN_HEX: u32 = 0x060607;
pub const PANEL_HEX: u32 = 0x101014;
pub const BG_HEX: u32 = 0x121316;
pub const TELEMETRY_BADGE_HEX: u32 = 0x171a1f;
pub const CONTROLS_HEX: u32 = 0x1e1f22;
pub const INK_HEX: u32 = 0xf2f1ee;
pub const INK_STRONG_HEX: u32 = 0xffffff;
pub const ACCENT_HEX: u32 = 0x2d81ff;
pub const ACCENT_400_HEX: u32 = 0x59a7ff;
pub const ACCENT_INK_HEX: u32 = 0x74aaff;
pub const GOOD_HEX: u32 = 0x34d399;
pub const BAD_HEX: u32 = 0xf87171;
pub const DANGER_HEX: u32 = 0xd33242;
pub const BADGE_BETA_HEX: u32 = 0xffc14d;

pub const RADIUS_PX: f32 = 3.0;
pub const RADIUS: CornerRadius = CornerRadius::same(3);
pub const CONTROL_H_PX: f32 = 34.0;
pub const HUD_SIZE_PX: f32 = 11.0;
pub const SIDEBAR_WIDTH_PX: f32 = 232.0;
pub const RIGHT_DRAWER_COMPACT_WIDTH_PX: f32 = 308.0;
pub const RIGHT_ICON_RAIL_WIDTH_PX: f32 = 34.0;
pub const CONSOLE_FOOTER_HEIGHT_PX: f32 = 48.0;
pub const TITLEBAR_HEIGHT_PX: f32 = 34.0;
pub const HEADER_HEIGHT_PX: f32 = 44.0;
pub const ROW_HEIGHT_PX: f32 = 32.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StudioThemeMode {
    #[default]
    ArtCraftClassic,
    VxLuxuryHeritage,
}

impl StudioThemeMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ArtCraftClassic => "ArtCraft Classic",
            Self::VxLuxuryHeritage => "VX Luxury Gold",
        }
    }

    pub const fn toggle(self) -> Self {
        match self {
            Self::ArtCraftClassic => Self::VxLuxuryHeritage,
            Self::VxLuxuryHeritage => Self::ArtCraftClassic,
        }
    }

    pub const fn pref_str(self) -> &'static str {
        match self {
            Self::ArtCraftClassic => "dark",
            Self::VxLuxuryHeritage => "vx-luxury-gold",
        }
    }

    pub fn from_pref_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "vx-luxury-gold" | "vx luxury gold" | "vx_luxury_heritage" | "vxluxuryheritage" => {
                Self::VxLuxuryHeritage
            }
            _ => Self::ArtCraftClassic,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StudioPalette {
    pub chrome: Color32,
    pub sunken: Color32,
    pub panel: Color32,
    pub bg: Color32,
    pub controls: Color32,
    pub ink: Color32,
    pub ink_strong: Color32,
    pub muted: Color32,
    pub dim: Color32,
    pub faint: Color32,
    pub sidebar_ink: Color32,
    pub line: Color32,
    pub line_strong: Color32,
    pub wash: Color32,
    pub wash_selected: Color32,
    pub wash_hover: Color32,
    pub accent: Color32,
    pub accent_400: Color32,
    pub accent_ink: Color32,
    pub accent_wash: Color32,
    pub on_accent: Color32,
    pub good: Color32,
    pub bad: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub primary_wave_hex: u32,
    pub compare_wave_hex: u32,
}

#[inline]
pub const fn hex_color(rgb: u32) -> Color32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

#[inline]
pub const fn hex_alpha(rgb: u32, alpha: u8) -> Color32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color32::from_rgba_unmultiplied_const(r, g, b, alpha)
}

#[inline]
const fn from_vx_rgba(c: RgbaColor) -> Color32 {
    Color32::from_rgba_unmultiplied_const(c.0[0], c.0[1], c.0[2], c.0[3])
}

pub const fn palette_for(mode: StudioThemeMode) -> StudioPalette {
    match mode {
        StudioThemeMode::ArtCraftClassic => StudioPalette {
            chrome: hex_color(CHROME_HEX),
            sunken: hex_color(SUNKEN_HEX),
            panel: hex_color(PANEL_HEX),
            bg: hex_color(BG_HEX),
            controls: hex_color(CONTROLS_HEX),
            ink: hex_color(INK_HEX),
            ink_strong: hex_color(INK_STRONG_HEX),
            muted: hex_alpha(INK_HEX, 153),
            dim: hex_alpha(INK_HEX, 128),
            faint: hex_alpha(INK_HEX, 102),
            sidebar_ink: hex_alpha(0xffffff, 184),
            line: hex_alpha(0xffffff, 38),
            line_strong: hex_alpha(INK_HEX, 102),
            wash: hex_alpha(0xffffff, 13),
            wash_selected: hex_alpha(0xffffff, 24),
            wash_hover: hex_alpha(0xffffff, 32),
            accent: hex_color(ACCENT_HEX),
            accent_400: hex_color(ACCENT_400_HEX),
            accent_ink: hex_color(ACCENT_INK_HEX),
            accent_wash: hex_alpha(ACCENT_HEX, 46),
            on_accent: Color32::WHITE,
            good: hex_color(GOOD_HEX),
            bad: hex_color(BAD_HEX),
            danger: hex_color(DANGER_HEX),
            warning: hex_color(BADGE_BETA_HEX),
            primary_wave_hex: ACCENT_400_HEX,
            compare_wave_hex: 0x9ca3af,
        },
        StudioThemeMode::VxLuxuryHeritage => {
            let trunk = WarmClusterSolidTheme::canonical();
            StudioPalette {
                chrome: from_vx_rgba(trunk.surface_menubar),
                sunken: from_vx_rgba(trunk.surface_well),
                panel: from_vx_rgba(trunk.surface_shell),
                bg: from_vx_rgba(trunk.bg_canvas),
                controls: from_vx_rgba(trunk.cluster_core),
                ink: from_vx_rgba(trunk.ink_vellum),
                ink_strong: hex_color(INK_STRONG_HEX),
                muted: from_vx_rgba(trunk.ink_sand),
                dim: from_vx_rgba(trunk.ink_muted),
                faint: hex_alpha(0xd8cbb8, 112),
                sidebar_ink: from_vx_rgba(trunk.ink_sand),
                line: from_vx_rgba(trunk.border_subtle),
                line_strong: from_vx_rgba(trunk.border_cluster),
                wash: hex_alpha(0xc8a464, 18),
                wash_selected: hex_alpha(0xc8a464, 38),
                wash_hover: from_vx_rgba(trunk.cluster_hover),
                accent: from_vx_rgba(trunk.gold_champagne),
                accent_400: from_vx_rgba(trunk.gold_luminous),
                accent_ink: from_vx_rgba(trunk.gold_luminous),
                accent_wash: hex_alpha(0xc8a464, 48),
                on_accent: from_vx_rgba(trunk.ink_on_gold),
                good: hex_color(GOOD_HEX),
                bad: hex_color(BAD_HEX),
                danger: hex_color(DANGER_HEX),
                warning: from_vx_rgba(trunk.gold_luminous),
                primary_wave_hex: 0xc8a464,
                compare_wave_hex: 0x9b7e4b,
            }
        }
    }
}

pub fn hairline(mode: StudioThemeMode) -> Stroke {
    Stroke::new(1.0, palette_for(mode).line)
}

pub fn shadow() -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(140),
    }
}

/// Applies the selected `StudioThemeMode` (`ArtCraftClassic` or `VxLuxuryHeritage`) to `egui::Context`
/// while preserving ArtCraft's `3 px` pressable geometry, `1 px` hairlines, and crisp typography.
pub fn apply_studio_theme(ctx: &egui::Context, mode: StudioThemeMode) {
    let p = palette_for(mode);
    let mut v = Visuals::dark();
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.sunken;
    v.faint_bg_color = p.controls;
    v.code_bg_color = p.sunken;
    v.window_stroke = hairline(mode);
    v.window_corner_radius = RADIUS;
    v.menu_corner_radius = RADIUS;
    v.window_shadow = shadow();
    v.popup_shadow = shadow();
    v.override_text_color = Some(p.ink);
    v.hyperlink_color = p.accent_ink;
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0, p.on_accent);
    v.text_cursor.stroke = Stroke::new(1.5, p.accent_ink);
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.bad;
    v.striped = false;

    for (w, fill, stroke, fg) in [
        (&mut v.widgets.noninteractive, p.controls, p.line, p.muted),
        (&mut v.widgets.inactive, p.controls, p.line, p.ink),
        (
            &mut v.widgets.hovered,
            p.wash_hover,
            p.line_strong,
            p.ink_strong,
        ),
        (&mut v.widgets.active, p.accent_wash, p.accent, p.ink_strong),
        (&mut v.widgets.open, p.wash_hover, p.accent, p.ink_strong),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0, stroke);
        w.corner_radius = RADIUS;
        w.fg_stroke = Stroke::new(1.0, fg);
        w.expansion = 0.0;
    }

    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(6.0, 5.0);
        style.spacing.button_padding = egui::vec2(9.0, 4.0);
        style.spacing.interact_size.y = (CONTROL_H_PX - RADIUS_PX)
            .min(HEADER_HEIGHT_PX)
            .min(TITLEBAR_HEIGHT_PX)
            * 0.84;
        let _ = TELEMETRY_BADGE_HEX;
        style.spacing.menu_margin = Margin::same(4);
        style.spacing.window_margin = Margin::same(14);
        style.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(18.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(12.5, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(12.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(11.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(11.5, FontFamily::Monospace),
            ),
        ]
        .into();
    });
}

/// Decodes the embedded `192 x 192` transparent `VX` open-halo waveform monogram into an
/// `egui::TextureHandle` for the top-left `28 x 28` ArtCraft header mark and `About` modal seal.
pub fn load_vx_emblem_texture(ctx: &egui::Context) -> Option<TextureHandle> {
    let rgba = decode_embedded_emblem_rgba(255).ok()?;
    let w = EMBEDDED_EMBLEM_WIDTH as usize;
    let h = EMBEDDED_EMBLEM_HEIGHT as usize;
    if rgba.len() != w.checked_mul(h)?.checked_mul(4)? {
        return None;
    }
    let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
    Some(ctx.load_texture("vectracraft-vx-emblem-192", img, TextureOptions::LINEAR))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dual_theme_palettes_and_embedded_vx_emblem_decode_cleanly() {
        let art = palette_for(StudioThemeMode::ArtCraftClassic);
        let lux = palette_for(StudioThemeMode::VxLuxuryHeritage);
        assert_eq!(art.bg, hex_color(0x121316));
        assert_eq!(art.panel, hex_color(0x101014));
        assert_eq!(art.chrome, hex_color(0x0a0a0c));
        assert_eq!(art.accent, hex_color(0x2d81ff));
        assert_ne!(art.accent, lux.accent);
        assert_eq!(
            StudioThemeMode::ArtCraftClassic.toggle(),
            StudioThemeMode::VxLuxuryHeritage
        );
        let rgba = decode_embedded_emblem_rgba(255).expect("192x192 VX monogram must decode");
        assert_eq!(rgba.len(), 192 * 192 * 4);
    }
}
