// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Pure geometry, Two-Layer comparison state (`LayerComparisonViewMode`), Direct-Manipulation
//! Tool Palette (`SpectralCanvasTool`), Per-Channel `Hz` & `dB` Thermal Rulers, and Smart Vector
//! Pointer hit-testing for the live stereo spectral workstation canvas (`<= 24 KiB`).

#![forbid(unsafe_code)]

use egui::{Pos2, Rect, TextureHandle, pos2, vec2};
use std::sync::Arc;
use vectracraft_mono::app_session::{
    BezierPitchStroke, ChannelDomain, ChannelEditTarget, FaultGhostSpan, GradeNodeChain,
};
use vectracraft_mono::visualization::{
    FrequencyScale, Peaks, SpectrogramColorMap, freq_hz_to_y_frac,
};
use vectracraft_mono::visualization_stereo::StereoBandCorrelationSummary;

pub const LEFT_PILL_GUTTER_W: f32 = 22.0;
pub const RIGHT_HZ_RULER_W: f32 = 34.0;
pub const RIGHT_DB_BAR_W: f32 = 24.0;
pub const RIGHT_AXIS_GUTTER_W: f32 = RIGHT_HZ_RULER_W + RIGHT_DB_BAR_W;

/// Two-Layer Before/After visual comparison mode baked directly into the live stereo canvas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayerComparisonViewMode {
    /// Default: muted amber Layer 1 (Raw Before) silhouette rendered directly behind luminous Layer 2 (Live Grade).
    #[default]
    TwoLayerStack,
    /// Draggable vertical `◄ L1 RAW | L2 LIVE ►` split-screen wipe divider across both stereo lanes.
    SplitWipe,
    /// Distraction-free Layer 2 Live Graded view over the real-time thermal spectrogram.
    CleanAfter,
}

impl LayerComparisonViewMode {
    pub const ALL: [Self; 3] = [Self::TwoLayerStack, Self::SplitWipe, Self::CleanAfter];

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::TwoLayerStack => "2-Layer",
            Self::SplitWipe => "Wipe ◄|►",
            Self::CleanAfter => "Clean L2",
        }
    }

    pub const fn cycle(self) -> Self {
        match self {
            Self::TwoLayerStack => Self::SplitWipe,
            Self::SplitWipe => Self::CleanAfter,
            Self::CleanAfter => Self::TwoLayerStack,
        }
    }
}

/// Six direct-manipulation spectral & physical-vector tools shared between the docked right-hand
/// vertical tool palette rail and the under-canvas console tool strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpectralCanvasTool {
    #[default]
    TimeFreqBox,
    TimeRange,
    FreqBand,
    HarmonicWand,
    BezierVector,
    HandPan,
}

impl SpectralCanvasTool {
    pub const ALL: [Self; 6] = [
        Self::TimeFreqBox,
        Self::TimeRange,
        Self::FreqBand,
        Self::HarmonicWand,
        Self::BezierVector,
        Self::HandPan,
    ];

    pub const fn glyph(self) -> &'static str {
        match self {
            Self::TimeFreqBox => "⬚",
            Self::TimeRange => "↔",
            Self::FreqBand => "↕",
            Self::HarmonicWand => "∿",
            Self::BezierVector => "✒",
            Self::HandPan => "✋",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::TimeFreqBox => "⬚ Box",
            Self::TimeRange => "↔ Time",
            Self::FreqBand => "↕ Band",
            Self::HarmonicWand => "∿ Wand",
            Self::BezierVector => "✒ Bezier",
            Self::HandPan => "✋ Pan",
        }
    }

    pub const fn tooltip(self) -> &'static str {
        match self {
            Self::TimeFreqBox => "2-D Time × Frequency Marquee Box Tool (R)",
            Self::TimeRange => "Full-Bandwidth Horizontal Time Range Tool (T)",
            Self::FreqBand => "Full-Duration Frequency Band Isolation Tool (F)",
            Self::HarmonicWand => "Harmonic Tone & Overtone Selection Wand (W)",
            Self::BezierVector => "Cubic Bezier Pitch Spine & Tangent Handle Pen (P)",
            Self::HandPan => "Grab & Pan Zoomed Spectrogram Timeline (G)",
        }
    }
}

/// Context-sensitive Smart Vector Pointer mode derived automatically from cursor hover geometry.
#[derive(Clone, Debug, PartialEq)]
pub enum SmartVectorHoverZone {
    SerialGradeNodePill(u8),
    SplitWipeDivider,
    LeftChannelPill(ChannelEditTarget),
    RightFrequencyRuler,
    RightDbColorBar,
    FaultGhostBadge {
        ghost_id: String,
        badge: &'static str,
    },
    BezierHarmonicRibbon {
        note_idx: usize,
    },
    EmptyStereoMarquee,
}

impl SmartVectorHoverZone {
    pub fn hud_hint(&self) -> String {
        match self {
            Self::SerialGradeNodePill(n) => format!(
                "Signal Chain · Click Serial Node [{}] to Bypass / Enable Live",
                GradeNodeChain::pill_label(*n)
            ),
            Self::SplitWipeDivider => {
                "Smart Pointer · Drag Layer 1 | Layer 2 Split-Screen Wipe".to_owned()
            }
            Self::LeftChannelPill(t) => {
                format!("Channel Bar · Click to Target Surgical Channel ({t:?})")
            }
            Self::RightFrequencyRuler => {
                "Frequency Ruler · Drag Vertically to Scale Visible Hz Ceiling".to_owned()
            }
            Self::RightDbColorBar => {
                "Thermal dB Scale · Drag Vertically to Shift Spectrogram Noise-Floor Threshold"
                    .to_owned()
            }
            Self::FaultGhostBadge { badge, .. } => {
                format!("Smart Pointer · Click Fault Ghost [{badge}] to Heal Region")
            }
            Self::BezierHarmonicRibbon { note_idx } => format!(
                "Vector Pen · Shape Note #{} Cubic Bezier Pitch Curve (Cmd/Ctrl snaps 12-TET)",
                note_idx + 1
            ),
            Self::EmptyStereoMarquee => {
                "Canvas · Drag Selection (Cmd/Ctrl+Click moves playhead while keeping selection)"
                    .to_owned()
            }
        }
    }
}

/// Stereo, Two-Layer, Serial Signal-Chain, Thermal Color-Bar, and Fault-Ghost payload for `AudioCanvasData`.
#[derive(Clone, Default)]
pub struct StereoLayerCanvasOverlay {
    pub is_true_stereo: bool,
    pub superimposed_waveform_over_spec: bool,
    pub is_heritage_luxury: bool,
    pub active_tool: SpectralCanvasTool,
    pub color_map: SpectrogramColorMap,
    pub spectrum_floor_db: f32,
    pub domain: ChannelDomain,
    pub edit_target: ChannelEditTarget,
    pub right_peaks: Option<Arc<Peaks>>,
    pub right_tile_image: Option<TextureHandle>,
    pub before_left_peaks: Option<Arc<Peaks>>,
    pub before_right_peaks: Option<Arc<Peaks>>,
    pub correlation: StereoBandCorrelationSummary,
    pub fault_ghosts: Vec<FaultGhostSpan>,
    pub layer_view_mode: LayerComparisonViewMode,
    pub split_wipe_frac: f32,
    pub grade_nodes: GradeNodeChain,
    pub capture_meters_lr_norm: Option<[f32; 2]>,
    pub smart_hover_label: String,
}

/// Partition `primary_lane` `(pri_y, pri_h)` into either a single mono lane or stacked `(Top L/Mid, Bottom R/Side)`.
pub fn compute_stereo_channel_sublanes(
    pri_y: f32,
    pri_h: f32,
    is_true_stereo: bool,
    domain: ChannelDomain,
) -> ((f32, f32), Option<(f32, f32)>) {
    let safe_y = if pri_y.is_finite() { pri_y } else { 0.0 };
    let safe_h = if pri_h.is_finite() {
        pri_h.max(24.0)
    } else {
        80.0
    };
    let usable_h = (safe_h - 15.0).max(24.0);
    if !is_true_stereo || domain == ChannelDomain::MonoSum || usable_h < 90.0 {
        return ((safe_y, usable_h), None);
    }
    let gap = 4.0_f32;
    let top_h = ((usable_h - gap) * 0.5).max(36.0);
    let bot_y = safe_y + top_h + gap;
    let bot_h = (safe_y + usable_h - bot_y).max(36.0);
    ((safe_y, top_h), Some((bot_y, bot_h)))
}

/// Compute clickable top-left Serial Signal Chain node pill rectangles `(Node 1, Node 2, Node 3)` plus `L1 Raw` anchor.
pub fn compute_serial_grade_node_pill_rects(inner_x: f32, pri_y: f32) -> (Rect, [(u8, Rect); 3]) {
    let y = pri_y + 4.0;
    let h = 16.0_f32;
    let raw_r = Rect::from_min_size(pos2(inner_x + LEFT_PILL_GUTTER_W + 6.0, y), vec2(44.0, h));
    let n1 = Rect::from_min_size(pos2(raw_r.max.x + 10.0, y), vec2(72.0, h));
    let n2 = Rect::from_min_size(pos2(n1.max.x + 10.0, y), vec2(68.0, h));
    let n3 = Rect::from_min_size(pos2(n2.max.x + 10.0, y), vec2(86.0, h));
    (raw_r, [(1, n1), (2, n2), (3, n3)])
}

/// Compute full-height left-edge `L` / `R` (`M` / `S`) vertical channel selector bars + center `L+R` link tab.
pub fn compute_left_channel_pill_rects(
    inner_x: f32,
    pri_y: f32,
    pri_h: f32,
    is_true_stereo: bool,
    domain: ChannelDomain,
) -> Option<(Rect, Rect, Rect)> {
    let ((top_y, top_h), Some((bot_y, bot_h))) =
        compute_stereo_channel_sublanes(pri_y, pri_h, is_true_stereo, domain)
    else {
        return None;
    };
    let bar_w = LEFT_PILL_GUTTER_W - 2.0;
    let px = inner_x + 1.0;
    let seam_y = top_y + top_h + 2.0;
    let top_bar = Rect::from_min_max(
        pos2(px, top_y + 1.0),
        pos2(px + bar_w, (seam_y - 10.0).max(top_y + 16.0)),
    );
    let link_pill = Rect::from_center_size(pos2(px + bar_w * 0.5, seam_y), vec2(bar_w, 16.0));
    let bot_bar = Rect::from_min_max(
        pos2(px, (seam_y + 10.0).min(bot_y + bot_h - 16.0)),
        pos2(px + bar_w, bot_y + bot_h - 1.0),
    );
    Some((top_bar, bot_bar, link_pill))
}

/// Combined right-edge `Hz` + `dB` interactive gutter rectangle.
/// Right-edge per-channel `Hz` frequency ruler sub-rectangle (`34 px` wide).
pub fn compute_right_hz_ruler_rect(inner_x: f32, inner_w: f32, pri_y: f32, pri_h: f32) -> Rect {
    let gx = (inner_x + inner_w - RIGHT_AXIS_GUTTER_W).max(inner_x);
    Rect::from_min_size(pos2(gx, pri_y), vec2(RIGHT_HZ_RULER_W, pri_h.max(24.0)))
}

/// Far-right continuous vertical `dB` thermal magnitude color-scale bar sub-rectangle (`24 px` wide).
pub fn compute_right_db_colorbar_rect(inner_x: f32, inner_w: f32, pri_y: f32, pri_h: f32) -> Rect {
    let gx = (inner_x + inner_w - RIGHT_DB_BAR_W).max(inner_x);
    Rect::from_min_size(pos2(gx, pri_y), vec2(RIGHT_DB_BAR_W, pri_h.max(24.0)))
}

/// Screen `x` coordinate of the draggable `◄ L1 RAW | L2 LIVE ►` Split-Screen Wipe divider.
pub fn split_wipe_x_px(inner_x: f32, inner_w: f32, frac: f32) -> f32 {
    let usable_x = inner_x + LEFT_PILL_GUTTER_W;
    let usable_w = (inner_w - LEFT_PILL_GUTTER_W - RIGHT_AXIS_GUTTER_W).max(32.0);
    let f = if frac.is_finite() {
        frac.clamp(0.03, 0.97)
    } else {
        0.5
    };
    usable_x + usable_w * f
}

/// Classify the Smart Vector Pointer hover zone at `pos`.
#[allow(clippy::too_many_arguments)]
pub fn classify_smart_pointer_hover(
    inner_x: f32,
    inner_w: f32,
    pri_y: f32,
    pri_h: f32,
    view_range: [f64; 2],
    display_max_hz: f32,
    scale: FrequencyScale,
    overlay: &StereoLayerCanvasOverlay,
    bezier_strokes: &[BezierPitchStroke],
    pos: Pos2,
) -> SmartVectorHoverZone {
    if !(pri_y..=pri_y + pri_h).contains(&pos.y) || !(inner_x..=inner_x + inner_w).contains(&pos.x)
    {
        return SmartVectorHoverZone::EmptyStereoMarquee;
    }
    let (_, node_rects) = compute_serial_grade_node_pill_rects(inner_x, pri_y);
    for (nid, nrect) in node_rects {
        if nrect.contains(pos) {
            return SmartVectorHoverZone::SerialGradeNodePill(nid);
        }
    }
    if overlay.layer_view_mode == LayerComparisonViewMode::SplitWipe {
        let cx = split_wipe_x_px(inner_x, inner_w, overlay.split_wipe_frac);
        if (pos.x - cx).abs() <= 7.0 {
            return SmartVectorHoverZone::SplitWipeDivider;
        }
    }
    if let Some((top_p, bot_p, link_p)) = compute_left_channel_pill_rects(
        inner_x,
        pri_y,
        pri_h,
        overlay.is_true_stereo,
        overlay.domain,
    ) {
        if link_p.contains(pos) {
            return SmartVectorHoverZone::LeftChannelPill(ChannelEditTarget::StereoLinked);
        }
        if top_p.contains(pos) {
            return SmartVectorHoverZone::LeftChannelPill(ChannelEditTarget::LeftOrMidOnly);
        }
        if bot_p.contains(pos) {
            return SmartVectorHoverZone::LeftChannelPill(ChannelEditTarget::RightOrSideOnly);
        }
    }
    if compute_right_db_colorbar_rect(inner_x, inner_w, pri_y, pri_h).contains(pos) {
        return SmartVectorHoverZone::RightDbColorBar;
    }
    if compute_right_hz_ruler_rect(inner_x, inner_w, pri_y, pri_h).contains(pos) {
        return SmartVectorHoverZone::RightFrequencyRuler;
    }

    let plot_x = inner_x + LEFT_PILL_GUTTER_W;
    let plot_w = (inner_w - LEFT_PILL_GUTTER_W - RIGHT_AXIS_GUTTER_W).max(16.0);
    let span = (view_range[1] - view_range[0]).max(1.0e-6);
    let hover_t = view_range[0] + f64::from(((pos.x - plot_x) / plot_w).clamp(0.0, 1.0)) * span;
    let ((top_y, top_h), bot_opt) =
        compute_stereo_channel_sublanes(pri_y, pri_h, overlay.is_true_stereo, overlay.domain);
    let (act_y, act_h) = if let Some((by, bh)) = bot_opt
        && pos.y >= by
    {
        (by, bh)
    } else {
        (top_y, top_h)
    };

    for ghost in overlay.fault_ghosts.iter().filter(|g| !g.healed) {
        if hover_t >= ghost.start_s && hover_t <= ghost.end_s {
            let y_hi = act_y
                + (1.0 - freq_hz_to_y_frac(ghost.max_hz as f32, display_max_hz.max(200.0), scale))
                    * act_h;
            let y_lo = act_y
                + (1.0 - freq_hz_to_y_frac(ghost.min_hz as f32, display_max_hz.max(200.0), scale))
                    * act_h;
            let band_rect = Rect::from_min_max(
                pos2(plot_x, y_hi.min(y_lo) - 5.0),
                pos2(plot_x + plot_w, y_hi.max(y_lo) + 5.0),
            );
            if band_rect.contains(pos) {
                return SmartVectorHoverZone::FaultGhostBadge {
                    ghost_id: ghost.id.clone(),
                    badge: ghost.kind.badge_label(),
                };
            }
        }
    }

    if overlay.grade_nodes.node2_bezier {
        for (note_idx, (poly, _, _)) in bezier_strokes.iter().enumerate() {
            for &(pt_t, pt_hz) in poly {
                if (pt_t - hover_t).abs() <= span * 0.012 {
                    let py = act_y
                        + (1.0 - freq_hz_to_y_frac(pt_hz, display_max_hz.max(200.0), scale))
                            * act_h;
                    if (pos.y - py).abs() <= 9.0 {
                        return SmartVectorHoverZone::BezierHarmonicRibbon { note_idx };
                    }
                }
            }
        }
    }

    SmartVectorHoverZone::EmptyStereoMarquee
}

use crate::app::StudioPalette;
use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Painter, Stroke};
use vectracraft_mono::visualization::spectrum_color_rgb_mapped;

pub(crate) fn sample_peak_span(
    peaks: &Peaks,
    f0: f64,
    f1: f64,
    col: usize,
    cols: usize,
) -> (f32, f32) {
    if peaks.is_empty() || cols == 0 || !f0.is_finite() || !f1.is_finite() {
        return (0.0, 0.0);
    }
    let stotal = peaks.len();
    let u0 = (f0 + (f1 - f0) * (col as f64 / cols as f64)).clamp(0.0, 1.0);
    let u1 = (f0 + (f1 - f0) * ((col + 1) as f64 / cols as f64)).clamp(0.0, 1.0);
    let (lo_u, hi_u) = if u0 <= u1 { (u0, u1) } else { (u1, u0) };
    let i0 = ((lo_u * stotal as f64).floor() as usize).min(stotal - 1);
    let i1 = ((hi_u * stotal as f64).ceil() as usize).clamp(i0 + 1, stotal);
    let (mut lo, mut hi) = (0.0_f32, 0.0_f32);
    for &(mn, mx) in &peaks[i0..i1] {
        if mn.is_finite() {
            lo = lo.min(mn);
        }
        if mx.is_finite() {
            hi = hi.max(mx);
        }
    }
    (lo.clamp(-1.0, 1.0), hi.clamp(-1.0, 1.0))
}

pub(crate) fn paint_heritage_dashed_seam(
    painter: &Painter,
    y: f32,
    x0: f32,
    x1: f32,
    gold: Color32,
) {
    if x1 > x0 {
        painter.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(1.0, gold));
    }
}

pub(crate) fn paint_per_channel_hz_ruler(
    painter: &Painter,
    palette: &StudioPalette,
    hz_x: f32,
    lane_y: f32,
    lane_h: f32,
    display_max_hz: f32,
    scale: FrequencyScale,
) {
    let r_rect = Rect::from_min_size(pos2(hz_x, lane_y), vec2(RIGHT_HZ_RULER_W, lane_h));
    painter.rect_filled(r_rect, CornerRadius::ZERO, Color32::from_rgb(10, 12, 17));
    painter.line_segment(
        [pos2(hz_x, lane_y), pos2(hz_x, lane_y + lane_h)],
        Stroke::new(1.0, palette.line),
    );
    let ceil = display_max_hz.max(200.0);
    const TICKS_HZ: [f32; 10] = [
        100.0, 500.0, 1_000.0, 2_000.0, 3_000.0, 5_000.0, 7_000.0, 10_000.0, 15_000.0, 20_000.0,
    ];
    let mut last_y = -999.0_f32;
    for &hz in &TICKS_HZ {
        if hz > ceil * 0.98 {
            continue;
        }
        let yf = freq_hz_to_y_frac(hz, ceil, scale).clamp(0.02, 0.98);
        let py = lane_y + (1.0 - yf) * lane_h;
        if (py - last_y).abs() < 11.5 {
            continue;
        }
        last_y = py;
        painter.line_segment(
            [pos2(hz_x, py), pos2(hz_x + 3.5, py)],
            Stroke::new(1.0, palette.muted),
        );
        let lbl = if hz >= 1_000.0 {
            format!("{:.0}k", hz / 1_000.0)
        } else {
            format!("{hz:.0}")
        };
        painter.text(
            pos2(hz_x + RIGHT_HZ_RULER_W - 3.0, py),
            Align2::RIGHT_CENTER,
            lbl,
            FontId::new(8.6, FontFamily::Monospace),
            palette.muted,
        );
    }
    painter.text(
        pos2(hz_x + RIGHT_HZ_RULER_W - 3.0, lane_y + lane_h - 3.0),
        Align2::RIGHT_BOTTOM,
        "Hz",
        FontId::new(8.0, FontFamily::Monospace),
        palette.accent_ink,
    );
}

pub(crate) fn paint_vertical_db_thermal_colorbar(
    painter: &Painter,
    palette: &StudioPalette,
    db_rect: Rect,
    color_map: SpectrogramColorMap,
    floor_db: f32,
) {
    painter.rect_filled(db_rect, CornerRadius::ZERO, Color32::from_rgb(8, 10, 14));
    painter.line_segment(
        [db_rect.left_top(), db_rect.left_bottom()],
        Stroke::new(1.0, palette.line),
    );
    painter.text(
        pos2(db_rect.center().x + 2.0, db_rect.min.y + 3.0),
        Align2::CENTER_TOP,
        "dB",
        FontId::new(8.5, FontFamily::Monospace),
        palette.ink,
    );
    let bar_top = db_rect.min.y + 15.0;
    let bar_bot = (db_rect.max.y - 16.0).max(bar_top + 24.0);
    let bar_h = bar_bot - bar_top;
    let strip_x0 = db_rect.min.x + 2.0;
    let strip_x1 = db_rect.min.x + 7.5;
    let safe_floor = if floor_db.is_finite() {
        floor_db.clamp(-120.0, -40.0)
    } else {
        -90.0
    };
    let steps = 36_usize;
    let step_h = (bar_h / steps as f32).max(1.0);
    for i in 0..steps {
        let frac_top = (i as f32 + 0.5) / (steps as f32);
        let dbfs = safe_floor * frac_top;
        let [r, g, b] = spectrum_color_rgb_mapped(dbfs, safe_floor, color_map);
        let y0 = bar_top + (i as f32) * step_h;
        painter.rect_filled(
            Rect::from_min_max(
                pos2(strip_x0, y0),
                pos2(strip_x1, (y0 + step_h + 0.6).min(bar_bot)),
            ),
            CornerRadius::ZERO,
            Color32::from_rgb(r, g, b),
        );
    }
    for db_mag in [10_i32, 25, 40, 55, 70, 85, 100, 115] {
        let frac = (db_mag as f32) / 120.0;
        let py = bar_top + frac * bar_h;
        if py > bar_bot - 4.0 {
            continue;
        }
        painter.text(
            pos2(db_rect.max.x - 2.0, py),
            Align2::RIGHT_CENTER,
            format!("{db_mag}"),
            FontId::new(8.0, FontFamily::Monospace),
            palette.muted,
        );
    }
}

pub(crate) fn paint_bottom_hms_timeline_ruler(
    painter: &Painter,
    palette: &StudioPalette,
    plot_x: f32,
    plot_w: f32,
    ruler_y: f32,
    view_range: [f64; 2],
) {
    let r_rect = Rect::from_min_size(pos2(plot_x, ruler_y), vec2(plot_w, 15.0));
    painter.rect_filled(r_rect, CornerRadius::ZERO, Color32::from_rgb(10, 12, 17));
    painter.line_segment(
        [pos2(plot_x, ruler_y), pos2(plot_x + plot_w, ruler_y)],
        Stroke::new(1.0, palette.line),
    );
    let t0 = if view_range[0].is_finite() {
        view_range[0].max(0.0)
    } else {
        0.0
    };
    let t1 = if view_range[1].is_finite() {
        view_range[1].max(t0 + 0.01)
    } else {
        1.0
    };
    let ticks = ((plot_w / 92.0) as usize).clamp(3, 12);
    for k in 0..=ticks {
        let frac = (k as f64) / (ticks as f64);
        let ts = t0 + (t1 - t0) * frac;
        let px = plot_x + (frac as f32) * plot_w;
        painter.line_segment(
            [pos2(px, ruler_y), pos2(px, ruler_y + 3.5)],
            Stroke::new(1.0, palette.muted),
        );
        let mins = (ts / 60.0).floor() as u32;
        let secs = ts - f64::from(mins) * 60.0;
        let lbl = if t1 - t0 < 8.0 {
            format!("{mins}:{secs:05.2}")
        } else {
            format!("{mins}:{secs:04.1}")
        };
        if k < ticks {
            painter.text(
                pos2(px + 3.0, ruler_y + 7.5),
                Align2::LEFT_CENTER,
                lbl,
                FontId::new(8.5, FontFamily::Monospace),
                palette.muted,
            );
        }
    }
    painter.text(
        pos2(plot_x + plot_w - 4.0, ruler_y + 7.5),
        Align2::RIGHT_CENTER,
        "h:m:s",
        FontId::new(8.3, FontFamily::Monospace),
        palette.accent_ink,
    );
}

#[cfg(test)]
mod tests {
    use super::sample_peak_span;

    #[test]
    fn sample_peak_span_handles_empty_peaks_zero_cols_and_non_finite_ranges() {
        let empty = Vec::new();
        assert_eq!(sample_peak_span(&empty, 0.0, 1.0, 0, 64), (0.0, 0.0));
        let single = vec![(-0.25_f32, 0.5_f32)];
        assert_eq!(sample_peak_span(&single, 0.0, 1.0, 0, 0), (0.0, 0.0));
        assert_eq!(
            sample_peak_span(&single, f64::NAN, 1.0, 0, 64),
            (0.0, 0.0)
        );
        assert_eq!(sample_peak_span(&single, 0.0, 1.0, 0, 1), (-0.25, 0.5));
    }
}
