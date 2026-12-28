// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Canonical ArtCraft brutalist design tokens ported as native Zed GPUI constants.
//!
//! Source lineage (tokens only — zero `egui`, `eframe`, `ecolor`, or `craft-theme` Cargo deps):
//! - `storytold/artcraft` @ `9dc39b5917408c6dbc63c34dd369bae479b560f8`
//!   (`artcraft-native/src/theme.rs`, `shell.rs`, `ui/waveform.rs`; `MIT OR Apache-2.0`).
//!
//! All colors use GPUI's native `Rgba` / `u32` helpers so `apps/vectracraft-gpui` stays
//! 100% on Zed's GPUI stack (`SC-PLATFORM-01`).

use gpui::{Rgba, rgb, rgba};

// ── Surfaces (raw RGB hex) ────────────────────────────────────────────────────

pub const CHROME_HEX: u32 = 0x0a0a0c;
pub const SUNKEN_HEX: u32 = 0x060607;
pub const PANEL_HEX: u32 = 0x101014;
pub const BG_HEX: u32 = 0x121316;
pub const TELEMETRY_BADGE_HEX: u32 = 0x171a1f;
pub const CONTROLS_HEX: u32 = 0x1e1f22;

// ── Ink ramp (raw RGB hex + alpha bytes) ──────────────────────────────────────

pub const INK_HEX: u32 = 0xf2f1ee;
pub const INK_STRONG_HEX: u32 = 0xffffff;
pub const MUTED_ALPHA: u8 = 153;
pub const DIM_ALPHA: u8 = 128;
pub const FAINT_ALPHA: u8 = 102;
pub const SIDEBAR_INK_ALPHA: u8 = 184;

// ── Hairlines & washes (alpha bytes over white / ink) ─────────────────────────

pub const LINE_ALPHA: u8 = 38;
pub const LINE_DASHED_ALPHA: u8 = 64;
pub const LINE_STRONG_ALPHA: u8 = 102;
pub const WASH_ALPHA: u8 = 13;
pub const WASH_SELECTED_ALPHA: u8 = 20;
pub const WASH_HOVER_ALPHA: u8 = 26;

// ── Accents & semantic status ─────────────────────────────────────────────────

pub const ACCENT_HEX: u32 = 0x2d81ff;
pub const ACCENT_400_HEX: u32 = 0x59a7ff;
pub const ACCENT_INK_HEX: u32 = 0x74aaff;
pub const INVERT_BG_HEX: u32 = 0xffffff;
pub const INVERT_FG_HEX: u32 = 0x0b0b0c;
pub const BAD_HEX: u32 = 0xf87171;
pub const DANGER_HEX: u32 = 0xd33242;
pub const BADGE_BETA_HEX: u32 = 0xffc14d;

// ── Geometry, shell & waveform metrics (logical pixels / em) ──────────────────

pub const RADIUS_PX: f32 = 3.0;
pub const CONTROL_H_PX: f32 = 34.0;
pub const HUD_SIZE_PX: f32 = 11.0;
pub const HUD_TRACKING_EM: f32 = 0.15;
pub const SIDEBAR_WIDTH_PX: f32 = 232.0;
pub const TITLEBAR_HEIGHT_PX: f32 = 40.0;
pub const HEADER_HEIGHT_PX: f32 = 48.0;
pub const PANEL_GAP_PX: f32 = 8.0;
pub const ROW_HEIGHT_PX: f32 = 32.0;
pub const WAVE_BAR_WIDTH_PX: f32 = 2.0;
pub const WAVE_BAR_STEP_PX: f32 = 3.5;

// ── Packed RGBA helper ────────────────────────────────────────────────────────

#[inline]
fn white_with_alpha(alpha: u8) -> u32 {
    0xffffff00 | u32::from(alpha)
}

#[inline]
fn hex_with_alpha(hex: u32, alpha: u8) -> u32 {
    (hex << 8) | u32::from(alpha)
}

// ── GPUI color accessors ──────────────────────────────────────────────────────

#[inline]
pub fn chrome() -> Rgba {
    rgb(CHROME_HEX)
}

#[inline]
pub fn sunken() -> Rgba {
    rgb(SUNKEN_HEX)
}

#[inline]
pub fn panel() -> Rgba {
    rgb(PANEL_HEX)
}

#[inline]
pub fn bg() -> Rgba {
    rgb(BG_HEX)
}

#[inline]
pub fn telemetry_badge_bg() -> Rgba {
    rgb(TELEMETRY_BADGE_HEX)
}

#[inline]
pub fn controls() -> Rgba {
    rgb(CONTROLS_HEX)
}

#[inline]
pub fn ink() -> Rgba {
    rgb(INK_HEX)
}

#[inline]
pub fn ink_strong() -> Rgba {
    rgb(INK_STRONG_HEX)
}

#[inline]
pub fn muted() -> Rgba {
    rgba(hex_with_alpha(INK_HEX, MUTED_ALPHA))
}

#[inline]
pub fn dim() -> Rgba {
    rgba(hex_with_alpha(INK_HEX, DIM_ALPHA))
}

#[inline]
pub fn faint() -> Rgba {
    rgba(hex_with_alpha(INK_HEX, FAINT_ALPHA))
}

#[inline]
pub fn sidebar_ink() -> Rgba {
    rgba(white_with_alpha(SIDEBAR_INK_ALPHA))
}

#[inline]
pub fn line() -> Rgba {
    rgba(white_with_alpha(LINE_ALPHA))
}

#[inline]
pub fn line_dashed() -> Rgba {
    rgba(white_with_alpha(LINE_DASHED_ALPHA))
}

#[inline]
pub fn line_strong() -> Rgba {
    rgba(hex_with_alpha(INK_HEX, LINE_STRONG_ALPHA))
}

#[inline]
pub fn wash() -> Rgba {
    rgba(white_with_alpha(WASH_ALPHA))
}

#[inline]
pub fn wash_selected() -> Rgba {
    rgba(white_with_alpha(WASH_SELECTED_ALPHA))
}

#[inline]
pub fn wash_hover() -> Rgba {
    rgba(white_with_alpha(WASH_HOVER_ALPHA))
}

#[inline]
pub fn accent() -> Rgba {
    rgb(ACCENT_HEX)
}

#[inline]
pub fn accent_400() -> Rgba {
    rgb(ACCENT_400_HEX)
}

#[inline]
pub fn accent_ink() -> Rgba {
    rgb(ACCENT_INK_HEX)
}

#[inline]
pub fn invert_bg() -> Rgba {
    rgb(INVERT_BG_HEX)
}

#[inline]
pub fn invert_fg() -> Rgba {
    rgb(INVERT_FG_HEX)
}

#[inline]
pub fn bad() -> Rgba {
    rgb(BAD_HEX)
}

#[inline]
pub fn danger() -> Rgba {
    rgb(DANGER_HEX)
}

#[inline]
pub fn badge_beta() -> Rgba {
    rgb(BADGE_BETA_HEX)
}

#[inline]
pub fn accent_wash() -> Rgba {
    rgba(hex_with_alpha(ACCENT_HEX, 0x2e))
}

#[inline]
pub fn danger_wash() -> Rgba {
    rgba(hex_with_alpha(DANGER_HEX, 0x33))
}

#[inline]
pub fn sunken_shade() -> Rgba {
    rgba(hex_with_alpha(SUNKEN_HEX, 0x88))
}

#[cfg(test)]
#[allow(clippy::assertions_on_constants)]
mod tests {
    use super::*;

    #[test]
    fn artcraft_tokens_match_canonical_values() {
        assert_eq!(CHROME_HEX, 0x0a0a0c);
        assert_eq!(SUNKEN_HEX, 0x060607);
        assert_eq!(PANEL_HEX, 0x101014);
        assert_eq!(BG_HEX, 0x121316);
        assert_eq!(CONTROLS_HEX, 0x1e1f22);
        assert_eq!(ACCENT_HEX, 0x2d81ff);
        assert_eq!(white_with_alpha(SIDEBAR_INK_ALPHA), 0xffffffb8);
        assert_eq!(white_with_alpha(LINE_ALPHA), 0xffffff26);
        assert_eq!(hex_with_alpha(INK_HEX, LINE_STRONG_ALPHA), 0xf2f1ee66);
        assert_eq!(hex_with_alpha(SUNKEN_HEX, 0x88), 0x06060788);
        assert_eq!(sidebar_ink(), rgba(0xffffffb8));
        assert_eq!(line_strong(), rgba(0xf2f1ee66));
        assert!((RADIUS_PX - 3.0).abs() < f32::EPSILON && WAVE_BAR_STEP_PX > WAVE_BAR_WIDTH_PX);
        assert!(SIDEBAR_WIDTH_PX > HEADER_HEIGHT_PX);
        assert!(LINE_ALPHA < LINE_DASHED_ALPHA && LINE_DASHED_ALPHA < LINE_STRONG_ALPHA);
        assert!(WASH_ALPHA < WASH_SELECTED_ALPHA && WASH_SELECTED_ALPHA < WASH_HOVER_ALPHA);
        let _ = (
            chrome(),
            sunken(),
            panel(),
            bg(),
            controls(),
            ink(),
            ink_strong(),
            muted(),
            dim(),
            faint(),
            sidebar_ink(),
            line(),
            line_dashed(),
            line_strong(),
            wash(),
            wash_selected(),
            wash_hover(),
            accent(),
            accent_400(),
            accent_ink(),
            invert_bg(),
            invert_fg(),
            bad(),
            danger(),
            badge_beta(),
            accent_wash(),
            danger_wash(),
            sunken_shade(),
        );
    }
}
