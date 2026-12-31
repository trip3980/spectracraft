// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Custom GPUI audio canvas rendering cached spectrogram tiles, downsampled waveform peaks,
//! bounded selection overlays, and lightweight playhead cursors.
//!
//! Performance invariant:
//! - Playhead movement only repaints the lightweight cursor overlay and NEVER triggers FFT
//!   recomputation or tile regeneration.
//! - Spectrogram GPU `RenderImage` handles are cached by `SpectrogramTileKey` in a small
//!   bounded LRU map matching the worker cache.

#![forbid(unsafe_code)]

use egui::{ColorImage, Context as EguiContext, TextureHandle, TextureOptions};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use vectracraft_mono::VectorRegionPin;
use vectracraft_mono::book_priors::{RealtimeSliderParams, VisualBloomEnvelopePyramid};
use vectracraft_mono::visualization::{
    FrequencyScale, Peaks, SpectrogramTile, SpectrogramTileKey, freq_hz_to_y_frac,
    y_frac_to_freq_hz,
};

pub const THREAD_BOX_MIN_HZ: f64 = 40.0;
pub const THREAD_BOX_MAX_HZ: f64 = 16_000.0;
pub const MAX_SUPPORTED_NYQUIST_HZ: f32 = 192_000.0;

/// Normalize `(display_max_hz, nyquist_hz)` into finite `(safe_display_max_hz, max_visible_hz)`
/// across `8 kHz..=384 kHz` sample rates (`150 Hz..=192 kHz` Nyquist ceiling).
#[inline]
pub fn sanitize_spectrogram_ceilings(display_max_hz: f32, nyquist_hz: f32) -> (f32, f32) {
    let safe_display = if display_max_hz.is_finite() {
        display_max_hz.clamp(150.0, MAX_SUPPORTED_NYQUIST_HZ)
    } else {
        12_000.0
    };
    let max_vis = if nyquist_hz.is_finite() && nyquist_hz > 0.0 {
        safe_display.min(nyquist_hz.clamp(150.0, MAX_SUPPORTED_NYQUIST_HZ))
    } else {
        safe_display
    };
    (safe_display, max_vis)
}

/// Map normalized vertical position inside the main lane (`0.0` = top, `1.0` = bottom)
/// logarithmically onto `[40.0, 16_000.0]` Hz for `Shift + Drag` 2-D Harmonic Thread Boxes.
pub fn lane_y_frac_top_to_thread_hz(y_frac_top: f32) -> f64 {
    let clamped_from_bottom = if y_frac_top.is_finite() {
        f64::from((1.0 - y_frac_top).clamp(0.0, 1.0))
    } else {
        0.5
    };
    THREAD_BOX_MIN_HZ * (THREAD_BOX_MAX_HZ / THREAD_BOX_MIN_HZ).powf(clamped_from_bottom)
}

/// Map a thread frequency in `[40.0, 16_000.0]` Hz back to normalized top-down lane fraction `[0.0, 1.0]`.
pub fn thread_hz_to_lane_y_frac_top(hz: f64) -> f32 {
    let safe_hz = if hz.is_finite() {
        hz.clamp(THREAD_BOX_MIN_HZ, THREAD_BOX_MAX_HZ)
    } else {
        THREAD_BOX_MIN_HZ
    };
    let ratio = (safe_hz / THREAD_BOX_MIN_HZ).ln() / (THREAD_BOX_MAX_HZ / THREAD_BOX_MIN_HZ).ln();
    (1.0 - ratio.clamp(0.0, 1.0)) as f32
}

/// Lightweight snapshot of audio visualization data passed into the GPUI `canvas` paint closure.
#[derive(Clone)]
pub struct AudioCanvasData {
    pub peaks: Option<Arc<Peaks>>,
    pub tile_image: Option<TextureHandle>,
    pub show_waveform: bool,
    pub show_spectrogram: bool,
    pub wave_spec_blend: f32,
    pub show_overview_bar: bool,
    pub show_piano_roll_overlay: bool,
    pub bezier_pitch_strokes: Vec<vectracraft_mono::app_session::BezierPitchStroke>,
    pub bezier_pitch_handles: Vec<vectracraft_mono::app_session::EditableBezierPitchHandle>,
    pub visual_pyramid: Option<Arc<VisualBloomEnvelopePyramid>>,
    pub realtime_sliders: RealtimeSliderParams,
    pub marquee_hz: Option<[f64; 2]>,
    pub vector_pins: Vec<VectorRegionPin>,
    pub active_pin_id: Option<String>,
    pub scale: FrequencyScale,
    pub display_max_hz: f32,
    pub nyquist_hz: f32,
    pub compare_peaks: Option<Arc<Peaks>>,
    pub compare_tile_image: Option<TextureHandle>,
    pub compare_duration_secs: f64,
    pub compare_nyquist_hz: f32,
    pub compare_accent_hex: u32,
    pub duration_secs: f64,
    pub view_range: [f64; 2],
    pub playhead_secs: f64,
    pub selection: Option<[f64; 2]>,
    pub accent_hex: u32,
    pub stereo_layers: crate::app::StereoLayerCanvasOverlay,
}

/// Deterministic vertical lane geometry inside the padded audio canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasLaneLayout {
    pub overview_rect: Option<(f32, f32)>,
    pub compare_lane: Option<(f32, f32)>,
    pub primary_lane: (f32, f32),
    pub main_top_y: f32,
    pub main_total_h: f32,
}

/// Partition `[inner_y, inner_y + inner_h]` into an optional top overview strip and either
/// a single primary lane or two equal time-aligned comparison lanes (`Original` top, `Dry` bottom).
pub fn compute_canvas_lane_rects(
    inner_y: f32,
    inner_h: f32,
    show_overview: bool,
    split_compare: bool,
) -> CanvasLaneLayout {
    let safe_y = if inner_y.is_finite() { inner_y } else { 0.0 };
    let safe_h = if inner_h.is_finite() {
        inner_h.clamp(1.0, 32_768.0)
    } else {
        1.0
    };
    let (overview_rect, main_y, main_h) = if show_overview && safe_h >= 120.0 {
        let ov_h = 24.0_f32;
        let gap = 6.0_f32;
        (
            Some((safe_y, ov_h)),
            safe_y + ov_h + gap,
            (safe_h - ov_h - gap).max(40.0),
        )
    } else {
        (None, safe_y, safe_h.max(1.0))
    };

    if split_compare && main_h >= 96.0 {
        let split_gap = 8.0_f32;
        let half = ((main_h - split_gap) * 0.5).max(36.0);
        let bot_y = main_y + half + split_gap;
        let bot_h = (main_y + main_h - bot_y).max(36.0);
        CanvasLaneLayout {
            overview_rect,
            compare_lane: Some((main_y, half)),
            primary_lane: (bot_y, bot_h),
            main_top_y: main_y,
            main_total_h: main_h,
        }
    } else {
        CanvasLaneLayout {
            overview_rect,
            compare_lane: None,
            primary_lane: (main_y, main_h),
            main_top_y: main_y,
            main_total_h: main_h,
        }
    }
}

/// Bounded GPU `egui::TextureHandle` cache keyed by `SpectrogramTileKey` so spectrogram RGBA8
/// upload happens once per cached tile rather than every UI frame.
pub struct TileTextureCache {
    max_entries: usize,
    entries: HashMap<SpectrogramTileKey, TextureHandle>,
    order: VecDeque<SpectrogramTileKey>,
}

impl TileTextureCache {
    pub fn new(max_entries: usize) -> Self {
        Self {
            max_entries: max_entries.max(4),
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }

    pub fn get_or_build(
        &mut self,
        ctx: &EguiContext,
        tile: &SpectrogramTile,
    ) -> Option<TextureHandle> {
        if let Some(existing) = self.entries.get(&tile.key).cloned() {
            self.order.retain(|k| k != &tile.key);
            self.order.push_back(tile.key);
            return Some(existing);
        }
        let w = tile.key.width as usize;
        let h = tile.key.height as usize;
        if w == 0 || h == 0 || tile.rgba.len() != w.checked_mul(h)?.checked_mul(4)? {
            return None;
        }
        let img = ColorImage::from_rgba_unmultiplied([w, h], &tile.rgba);
        let tex_name = format!(
            "spec-tile-{}-{}-{}",
            tile.key.artifact_id, tile.key.frame_start, tile.key.frame_end
        );
        let handle = ctx.load_texture(tex_name, img, TextureOptions::LINEAR);
        self.entries.insert(tile.key, handle.clone());
        self.order.retain(|k| k != &tile.key);
        self.order.push_back(tile.key);
        while self.entries.len() > self.max_entries {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            } else {
                break;
            }
        }
        Some(handle)
    }
}

/// Convert a horizontal coordinate inside `[origin_x, origin_x + width]` into seconds within `view_range`.
pub fn x_to_time_secs(x: f32, origin_x: f32, width: f32, view_range: [f64; 2]) -> f64 {
    let start = if view_range[0].is_finite() {
        view_range[0]
    } else {
        0.0
    };
    let end = if view_range[1].is_finite() {
        view_range[1]
    } else {
        start
    };
    if !width.is_finite() || width <= 1.0 || !x.is_finite() || !origin_x.is_finite() {
        return start;
    }
    let raw_span = end - start;
    if !raw_span.is_finite() || raw_span <= 0.0 {
        return start;
    }
    let frac = f64::from(((x - origin_x) / width).clamp(0.0, 1.0));
    let mapped = start + frac * raw_span;
    if mapped.is_finite() { mapped } else { start }
}

/// Convert a timestamp in seconds into a normalized `[0.0, 1.0]` fraction inside `view_range`.
pub fn time_secs_to_frac(secs: f64, view_range: [f64; 2]) -> Option<f32> {
    if !secs.is_finite() || !view_range[0].is_finite() || !view_range[1].is_finite() {
        return None;
    }
    let span = view_range[1] - view_range[0];
    if !span.is_finite() || span <= 1e-9 || !(view_range[0]..=view_range[1]).contains(&secs) {
        return None;
    }
    Some(((secs - view_range[0]) / span).clamp(0.0, 1.0) as f32)
}

/// Compute the horizontal pixel sub-rectangle `(art_x, art_w, frac_start, frac_end)` occupied by
/// an artifact of `duration_secs` within the active timeline `view_range` (Audit H08).
/// Prevents shorter Stage 1/2 excerpts from being horizontally stretched across a longer source range.
pub fn artifact_visible_subrect(
    view_range: [f64; 2],
    duration_secs: f64,
    inner_x: f32,
    inner_w: f32,
) -> Option<(f32, f32, f64, f64)> {
    if !duration_secs.is_finite()
        || duration_secs <= 0.0
        || !inner_x.is_finite()
        || !inner_w.is_finite()
        || inner_w <= 0.0
        || !view_range[0].is_finite()
        || !view_range[1].is_finite()
    {
        return None;
    }
    let raw_span = view_range[1] - view_range[0];
    if !raw_span.is_finite() || raw_span <= 0.0 {
        return None;
    }
    let span = raw_span.max(1e-9);
    let vis_t0 = view_range[0].max(0.0);
    let vis_t1 = view_range[1].min(duration_secs);
    if vis_t1 <= vis_t0 {
        return None;
    }
    let screen_f0_f64 = ((vis_t0 - view_range[0]) / span).clamp(0.0, 1.0);
    let screen_f1_f64 = ((vis_t1 - view_range[0]) / span).clamp(screen_f0_f64, 1.0);
    let screen_f0 = screen_f0_f64 as f32;
    let screen_f1 = screen_f1_f64 as f32;
    let art_x = inner_x + screen_f0 * inner_w;
    let art_w = ((screen_f1 - screen_f0) * inner_w).max(1.0);
    let frac_start = (vis_t0 / duration_secs).clamp(0.0, 1.0);
    let frac_end = (vis_t1 / duration_secs).clamp(frac_start, 1.0);
    Some((art_x, art_w, frac_start, frac_end))
}

/// Partition a single take lane `[lane_y, lane_y + lane_h]` into `(wave_y, wave_h, spec_y, spec_h)`
/// using continuous `wave_spec_blend` (`0.0` = pure spectrogram, `1.0` = pure waveform).
pub fn compute_wave_spec_sublanes(
    lane_y: f32,
    lane_h: f32,
    show_waveform: bool,
    show_spectrogram: bool,
    wave_spec_blend: f32,
) -> (f32, f32, f32, f32) {
    let safe_y = if lane_y.is_finite() { lane_y } else { 0.0 };
    let safe_h = if lane_h.is_finite() {
        lane_h.clamp(0.0, 32_768.0)
    } else {
        0.0
    };
    let blend = if wave_spec_blend.is_finite() {
        wave_spec_blend.clamp(0.0, 1.0)
    } else {
        0.36
    };
    if show_waveform && show_spectrogram {
        if blend <= 0.02 {
            (safe_y, 0.0, safe_y, safe_h)
        } else if blend >= 0.98 {
            (safe_y, safe_h, safe_y, 0.0)
        } else {
            let gap = 5.0_f32;
            let usable = (safe_h - gap).max(36.0);
            let wh = (usable * blend).clamp(18.0, (usable - 18.0).max(18.0));
            let sh = (safe_h - wh - gap).max(18.0);
            (safe_y, wh, safe_y + wh + gap, sh)
        }
    } else if show_waveform {
        (safe_y, safe_h, safe_y, 0.0)
    } else {
        (safe_y, 0.0, safe_y, safe_h)
    }
}

/// Map a window-space pointer `(px_x, px_y)` inside `bounds` to `(time_s, Option<spec_y_frac_top_0_bottom_1>, in_compare_lane)`.
#[allow(clippy::too_many_arguments)]
pub fn canvas_point_to_time_and_spec_y(
    origin_x: f32,
    origin_y: f32,
    width: f32,
    height: f32,
    px_x: f32,
    px_y: f32,
    view_range: [f64; 2],
    show_overview_bar: bool,
    split_compare: bool,
    show_waveform: bool,
    show_spectrogram: bool,
    wave_spec_blend: f32,
) -> (f64, Option<f32>, bool) {
    let pad = 6.0_f32;
    let inner_x = origin_x + pad;
    let inner_y = origin_y + pad;
    let inner_w = (width - pad * 2.0).max(1.0);
    let inner_h = (height - pad * 2.0).max(1.0);
    let time_s = x_to_time_secs(px_x, inner_x, inner_w, view_range);
    let layout = compute_canvas_lane_rects(inner_y, inner_h, show_overview_bar, split_compare);

    if let Some((cmp_y, cmp_h)) = layout.compare_lane
        && (cmp_y..=cmp_y + cmp_h).contains(&px_y)
    {
        let (_, _, spec_y, spec_h) = compute_wave_spec_sublanes(
            cmp_y,
            cmp_h,
            show_waveform,
            show_spectrogram,
            wave_spec_blend,
        );
        let spec_frac =
            if show_spectrogram && spec_h > 4.0 && (spec_y..=spec_y + spec_h).contains(&px_y) {
                Some(((px_y - spec_y) / spec_h).clamp(0.0, 1.0))
            } else {
                None
            };
        return (time_s, spec_frac, true);
    }

    let (pri_y, pri_h) = layout.primary_lane;
    let (_, _, spec_y, spec_h) = compute_wave_spec_sublanes(
        pri_y,
        pri_h,
        show_waveform,
        show_spectrogram,
        wave_spec_blend,
    );
    let spec_frac =
        if show_spectrogram && spec_h > 4.0 && (spec_y..=spec_y + spec_h).contains(&px_y) {
            Some(((px_y - spec_y) / spec_h).clamp(0.0, 1.0))
        } else {
            None
        };
    (time_s, spec_frac, false)
}

pub(crate) fn pin_arc_geometry_in_primary_lane(
    inner_x: f32,
    inner_w: f32,
    pri_y: f32,
    pri_h: f32,
    view_range: [f64; 2],
    pin: &VectorRegionPin,
) -> Option<(f32, f32, f32, f32)> {
    if !inner_x.is_finite()
        || !inner_w.is_finite()
        || !pri_y.is_finite()
        || !pri_h.is_finite()
        || pri_h < 24.0
        || inner_w <= 1.0
        || !view_range[0].is_finite()
        || !view_range[1].is_finite()
        || !pin.start_s.is_finite()
        || !pin.end_s.is_finite()
    {
        return None;
    }
    let raw_span = view_range[1] - view_range[0];
    if !raw_span.is_finite() || raw_span <= 0.0 {
        return None;
    }
    let p_start = pin.start_s.min(pin.end_s);
    let p_end = pin.start_s.max(pin.end_s);
    if p_end < view_range[0] || p_start > view_range[1] {
        return None;
    }
    let span = raw_span.max(1e-9);
    let f0 = ((p_start - view_range[0]) / span).clamp(0.0, 1.0) as f32;
    let f1 = ((p_end - view_range[0]) / span).clamp(0.0, 1.0) as f32;
    let x0 = inner_x + f0 * inner_w;
    let x3 = (inner_x + f1 * inner_w).max(x0 + 4.0);
    let base_y = match (pin.min_hz, pin.max_hz) {
        (Some(lo), Some(hi)) if lo.is_finite() && hi.is_finite() => {
            let safe_lo = lo.min(hi).clamp(THREAD_BOX_MIN_HZ, THREAD_BOX_MAX_HZ);
            let safe_hi = lo.max(hi).clamp(safe_lo, THREAD_BOX_MAX_HZ);
            let mid_hz = (safe_lo * safe_hi).sqrt();
            pri_y + thread_hz_to_lane_y_frac_top(mid_hz) * pri_h
        }
        _ => (pri_y + 22.0).min(pri_y + pri_h * 0.45),
    };
    let arch_lift =
        (10.0 + f32::from(pin.pass_step.min(8)) * 1.75).min((base_y - pri_y - 4.0).max(4.0));
    Some((x0, x3, base_y, arch_lift))
}

/// Compute the non-inverted `egui::Rect` enclosing a `VectorRegionPin` arc inside the primary lane.
pub(crate) fn pin_arc_rect_in_primary_lane(
    inner_x: f32,
    inner_w: f32,
    pri_y: f32,
    pri_h: f32,
    view_range: [f64; 2],
    pin: &VectorRegionPin,
) -> Option<egui::Rect> {
    let (px0, px1, base_y, arch_lift) =
        pin_arc_geometry_in_primary_lane(inner_x, inner_w, pri_y, pri_h, view_range, pin)?;
    let py_top = (base_y - arch_lift.max(0.0)).max(pri_y);
    let py_bot = base_y.max(py_top + 1.0);
    Some(egui::Rect::from_min_max(
        egui::pos2(px0, py_top),
        egui::pos2(px1.max(px0 + 2.0), py_bot),
    ))
}

/// Compute the exact `(badge_x, badge_y, badge_w, badge_h)` rectangle of a `VectorRegionPin`'s
/// `P{pass_step}` badge inside the primary lane `[inner_x..inner_x + inner_w, pri_y..pri_y + pri_h]`.
pub fn pin_badge_rect_in_primary_lane(
    inner_x: f32,
    inner_w: f32,
    pri_y: f32,
    pri_h: f32,
    view_range: [f64; 2],
    pin: &VectorRegionPin,
) -> Option<(f32, f32, f32, f32)> {
    let (x0, x3, base_y, arch_lift) =
        pin_arc_geometry_in_primary_lane(inner_x, inner_w, pri_y, pri_h, view_range, pin)?;
    let apex_x = 0.5 * (x0 + x3);
    let apex_y = (base_y - 0.75 * arch_lift - 13.0).max(pri_y + 2.0);
    Some((apex_x - 9.5, apex_y, 19.0, 11.0))
}

/// Hit-test a window-space pointer `(px_x, px_y)` against visible `VectorRegionPin` `P{pass_step}`
/// badges in reverse paint order (topmost badge wins), using a `3.0 px` comfort margin.
#[allow(clippy::too_many_arguments)]
pub fn hit_test_vector_pin_badge(
    bounds_x: f32,
    bounds_y: f32,
    bounds_w: f32,
    bounds_h: f32,
    show_overview_bar: bool,
    split_compare: bool,
    view_range: [f64; 2],
    pins: &[VectorRegionPin],
    px_x: f32,
    px_y: f32,
) -> Option<String> {
    if pins.is_empty()
        || !px_x.is_finite()
        || !px_y.is_finite()
        || !bounds_x.is_finite()
        || !bounds_y.is_finite()
        || !bounds_w.is_finite()
        || !bounds_h.is_finite()
        || bounds_w <= 0.0
        || bounds_h <= 0.0
    {
        return None;
    }
    let pad = 6.0_f32;
    let inner_x = bounds_x + pad;
    let inner_y = bounds_y + pad;
    let inner_w = (bounds_w - pad * 2.0).max(1.0);
    let inner_h = (bounds_h - pad * 2.0).max(1.0);
    let layout = compute_canvas_lane_rects(inner_y, inner_h, show_overview_bar, split_compare);
    let (pri_y, pri_h) = layout.primary_lane;
    let hit_pad = 3.0_f32;
    for pin in pins.iter().rev() {
        if let Some((bx, by, bw, bh)) =
            pin_badge_rect_in_primary_lane(inner_x, inner_w, pri_y, pri_h, view_range, pin)
            && (bx - hit_pad..=bx + bw + hit_pad).contains(&px_x)
            && (by - hit_pad..=by + bh + hit_pad).contains(&px_y)
        {
            return Some(pin.pin_id.clone());
        }
    }
    None
}

/// Hit-test a window-space pointer `(px_x, px_y)` against visible cubic Bezier pitch spine anchor
/// knots `(note_idx, knot_idx, time_s, hz, is_selected)` inside the primary spectrogram sub-lane.
#[allow(clippy::too_many_arguments)]
pub fn hit_test_bezier_pitch_knot(
    bounds_x: f32,
    bounds_y: f32,
    bounds_w: f32,
    bounds_h: f32,
    show_overview_bar: bool,
    split_compare: bool,
    show_waveform: bool,
    show_spectrogram: bool,
    wave_spec_blend: f32,
    display_max_hz: f32,
    nyquist_hz: f32,
    scale: FrequencyScale,
    view_range: [f64; 2],
    knots: &[vectracraft_mono::app_session::EditableBezierPitchKnot],
    px_x: f32,
    px_y: f32,
) -> Option<(usize, usize)> {
    if !show_spectrogram
        || knots.is_empty()
        || !px_x.is_finite()
        || !px_y.is_finite()
        || !bounds_x.is_finite()
        || !bounds_y.is_finite()
        || !bounds_w.is_finite()
        || !bounds_h.is_finite()
        || bounds_w <= 0.0
        || bounds_h <= 0.0
    {
        return None;
    }
    let pad = 6.0_f32;
    let inner_x = bounds_x + pad;
    let inner_y = bounds_y + pad;
    let inner_w = (bounds_w - pad * 2.0).max(1.0);
    let inner_h = (bounds_h - pad * 2.0).max(1.0);
    let layout = compute_canvas_lane_rects(inner_y, inner_h, show_overview_bar, split_compare);
    let (pri_y, pri_h) = layout.primary_lane;
    let (_, _, spec_y, spec_h) = compute_wave_spec_sublanes(
        pri_y,
        pri_h,
        show_waveform,
        show_spectrogram,
        wave_spec_blend,
    );
    if spec_h < 28.0 || px_y < spec_y || px_y > spec_y + spec_h {
        return None;
    }
    let (safe_display_max_hz, max_vis) = sanitize_spectrogram_ceilings(display_max_hz, nyquist_hz);
    let max_dist_sq = 7.5_f32 * 7.5_f32;
    let mut best: Option<((usize, usize), f32)> = None;
    for &(note_idx, knot_idx, t_s, hz, is_selected) in knots {
        if !hz.is_finite() || !(20.0..=max_vis).contains(&hz) {
            continue;
        }
        let Some(x_frac) = time_secs_to_frac(t_s, view_range) else {
            continue;
        };
        let y_frac = freq_hz_to_y_frac(hz, safe_display_max_hz, scale);
        let kx = inner_x + x_frac * inner_w;
        let ky = spec_y + (1.0 - y_frac) * spec_h;
        if ky <= spec_y + 1.5 || ky >= spec_y + spec_h - 1.5 {
            continue;
        }
        let dx = px_x - kx;
        let dy = px_y - ky;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= max_dist_sq {
            let eff_dist_sq = if is_selected { dist_sq * 0.85 } else { dist_sq };
            if best.is_none_or(|(_, b_sq)| eff_dist_sq < b_sq) {
                best = Some(((note_idx, knot_idx), eff_dist_sq));
            }
        }
    }
    best.map(|(pair, _)| pair)
}

/// Hit-test a 2-D cubic Bezier pitch tangent handle `(note_idx, knot_idx, is_out_handle)` on the
/// selected note's pitch spine inside the primary spectrogram sub-lane.
#[allow(clippy::too_many_arguments)]
pub fn hit_test_bezier_pitch_handle(
    bounds_x: f32,
    bounds_y: f32,
    bounds_w: f32,
    bounds_h: f32,
    show_overview_bar: bool,
    split_compare: bool,
    show_waveform: bool,
    show_spectrogram: bool,
    wave_spec_blend: f32,
    display_max_hz: f32,
    nyquist_hz: f32,
    scale: FrequencyScale,
    view_range: [f64; 2],
    handles: &[vectracraft_mono::app_session::EditableBezierPitchHandle],
    px_x: f32,
    px_y: f32,
) -> Option<(usize, usize, bool)> {
    if !show_spectrogram
        || handles.is_empty()
        || !px_x.is_finite()
        || !px_y.is_finite()
        || !bounds_x.is_finite()
        || !bounds_y.is_finite()
        || !bounds_w.is_finite()
        || !bounds_h.is_finite()
        || bounds_w <= 0.0
        || bounds_h <= 0.0
    {
        return None;
    }
    let pad = 6.0_f32;
    let inner_x = bounds_x + pad;
    let inner_y = bounds_y + pad;
    let inner_w = (bounds_w - pad * 2.0).max(1.0);
    let inner_h = (bounds_h - pad * 2.0).max(1.0);
    let layout = compute_canvas_lane_rects(inner_y, inner_h, show_overview_bar, split_compare);
    let (pri_y, pri_h) = layout.primary_lane;
    let (_, _, spec_y, spec_h) = compute_wave_spec_sublanes(
        pri_y,
        pri_h,
        show_waveform,
        show_spectrogram,
        wave_spec_blend,
    );
    if spec_h < 28.0 || px_y < spec_y || px_y > spec_y + spec_h {
        return None;
    }
    let (safe_display_max_hz, max_vis) = sanitize_spectrogram_ceilings(display_max_hz, nyquist_hz);
    let max_dist_sq = 7.5_f32 * 7.5_f32;
    let mut best: Option<((usize, usize, bool), f32)> = None;
    for &(note_idx, knot_idx, is_out, _anchor_t, _anchor_hz, handle_t, handle_hz) in handles {
        if !handle_hz.is_finite() || !(20.0..=max_vis).contains(&handle_hz) {
            continue;
        }
        let Some(x_frac) = time_secs_to_frac(handle_t, view_range) else {
            continue;
        };
        let y_frac = freq_hz_to_y_frac(handle_hz, safe_display_max_hz, scale);
        let hx = inner_x + x_frac * inner_w;
        let hy = spec_y + (1.0 - y_frac) * spec_h;
        if hy <= spec_y + 1.5 || hy >= spec_y + spec_h - 1.5 {
            continue;
        }
        let dx = px_x - hx;
        let dy = px_y - hy;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= max_dist_sq && best.is_none_or(|(_, b_sq)| dist_sq < b_sq) {
            best = Some(((note_idx, knot_idx, is_out), dist_sq));
        }
    }
    best.map(|(triple, _)| triple)
}

/// Convert a window-space horizontal pointer `px_x` inside the padded canvas back to continuous
/// audio time in seconds within `view_range`.
pub fn pointer_x_to_spectrogram_time_secs(
    bounds_x: f32,
    bounds_w: f32,
    view_range: [f64; 2],
    px_x: f32,
) -> Option<f64> {
    if !px_x.is_finite()
        || !bounds_x.is_finite()
        || !bounds_w.is_finite()
        || bounds_w <= 0.0
        || !view_range[0].is_finite()
        || !view_range[1].is_finite()
    {
        return None;
    }
    let pad = 6.0_f32;
    let inner_x = bounds_x + pad;
    let inner_w = (bounds_w - pad * 2.0).max(1.0);
    let t_lo = view_range[0].min(view_range[1]);
    let t_hi = view_range[0].max(view_range[1]);
    let span = t_hi - t_lo;
    if !span.is_finite() {
        return None;
    }
    let frac = f64::from(((px_x - inner_x) / inner_w).clamp(0.0, 1.0));
    let t = t_lo + frac * span;
    t.is_finite().then_some(t)
}

/// Convert a window-space vertical pointer `px_y` inside the primary spectrogram sub-lane back to
/// an exact frequency in Hz using the inverse of `freq_hz_to_y_frac`.
#[allow(clippy::too_many_arguments)]
pub fn pointer_y_to_spectrogram_hz(
    bounds_y: f32,
    bounds_h: f32,
    show_overview_bar: bool,
    split_compare: bool,
    show_waveform: bool,
    show_spectrogram: bool,
    wave_spec_blend: f32,
    display_max_hz: f32,
    nyquist_hz: f32,
    scale: FrequencyScale,
    px_y: f32,
) -> Option<f64> {
    if !show_spectrogram
        || !px_y.is_finite()
        || !bounds_y.is_finite()
        || !bounds_h.is_finite()
        || bounds_h <= 0.0
    {
        return None;
    }
    let pad = 6.0_f32;
    let inner_y = bounds_y + pad;
    let inner_h = (bounds_h - pad * 2.0).max(1.0);
    let layout = compute_canvas_lane_rects(inner_y, inner_h, show_overview_bar, split_compare);
    let (pri_y, pri_h) = layout.primary_lane;
    let (_, _, spec_y, spec_h) = compute_wave_spec_sublanes(
        pri_y,
        pri_h,
        show_waveform,
        show_spectrogram,
        wave_spec_blend,
    );
    if spec_h < 28.0 {
        return None;
    }
    let (safe_display_max_hz, max_vis) = sanitize_spectrogram_ceilings(display_max_hz, nyquist_hz);
    let frac_from_bottom = (1.0 - ((px_y - spec_y) / spec_h)).clamp(0.0, 1.0);
    let hz = f64::from(y_frac_to_freq_hz(
        frac_from_bottom,
        safe_display_max_hz,
        scale,
    ));
    Some(hz.clamp(20.0, f64::from(max_vis).max(40.0)))
}

/// Paint the custom GPUI audio canvas (optional overview strip + single or split Original/Dry lanes + selection + playhead).
#[path = "audio_canvas_lane_painter.rs"]
mod audio_canvas_lane_painter;
pub use audio_canvas_lane_painter::paint_audio_canvas;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinate_mapping_roundtrips_cleanly() {
        let range = [1.0, 5.0];
        let t = x_to_time_secs(150.0, 50.0, 200.0, range);
        assert!((t - 3.0).abs() < 1e-6);
        let frac = time_secs_to_frac(3.0, range).unwrap();
        assert!((frac - 0.5).abs() < 1e-6);
        assert!(time_secs_to_frac(0.5, range).is_none());
        assert!(time_secs_to_frac(5.5, range).is_none());
    }

    #[test]
    fn shorter_artifact_maps_to_proportional_subrect_without_stretching() {
        // 30s dry excerpt viewed inside a 60s source timeline must occupy [0..50%] width.
        let (art_x, art_w, v0, v1) =
            artifact_visible_subrect([0.0, 60.0], 30.0, 10.0, 400.0).unwrap();
        assert!((art_x - 10.0).abs() < 1e-4);
        assert!((art_w - 200.0).abs() < 1e-4);
        assert!((v0 - 0.0).abs() < 1e-6);
        assert!((v1 - 1.0).abs() < 1e-6);

        // Viewing strictly past the artifact end returns None instead of stretching the last frame.
        assert!(artifact_visible_subrect([35.0, 60.0], 30.0, 10.0, 400.0).is_none());
    }

    #[test]
    fn overview_and_split_compare_lane_layout_partitions_cleanly() {
        let single = compute_canvas_lane_rects(10.0, 300.0, true, false);
        assert_eq!(single.overview_rect, Some((10.0, 24.0)));
        assert!(single.compare_lane.is_none());
        assert!((single.primary_lane.0 - 40.0).abs() < 1e-4);
        assert!((single.primary_lane.1 - 270.0).abs() < 1e-4);

        let split = compute_canvas_lane_rects(10.0, 300.0, true, true);
        assert_eq!(split.overview_rect, Some((10.0, 24.0)));
        let (cy, ch) = split.compare_lane.expect("compare lane present");
        let (py, ph) = split.primary_lane;
        assert!((cy - 40.0).abs() < 1e-4);
        assert!((ch - ph).abs() < 1e-4);
        assert!(py > cy + ch);
    }

    #[test]
    fn logarithmic_thread_box_frequency_roundtrips_40_to_16000_hz() {
        assert!((lane_y_frac_top_to_thread_hz(1.0) - 40.0).abs() < 1e-6);
        assert!((lane_y_frac_top_to_thread_hz(0.0) - 16_000.0).abs() < 1e-6);
        for hz in [40.0, 110.0, 440.0, 1_760.0, 6_400.0, 16_000.0] {
            let y_frac = thread_hz_to_lane_y_frac_top(hz);
            let roundtrip = lane_y_frac_top_to_thread_hz(y_frac);
            assert!((roundtrip - hz).abs() / hz < 1e-5);
        }
    }

    #[test]
    fn hit_test_vector_pin_badge_matches_painted_apex_rect() {
        let pin = VectorRegionPin {
            pin_id: "pin-1".to_owned(),
            start_s: 1.0,
            end_s: 2.0,
            min_hz: Some(400.0),
            max_hz: Some(1_600.0),
            action: vectracraft_mono::region_edit::RegionFixAction::HealGlitch,
            strength: 0.75,
            pass_step: 2,
        };
        let layout = compute_canvas_lane_rects(6.0, 388.0, true, false);
        let (pri_y, pri_h) = layout.primary_lane;
        let (bx, by, bw, bh) =
            pin_badge_rect_in_primary_lane(6.0, 788.0, pri_y, pri_h, [0.0, 4.0], &pin).unwrap();
        let hit = hit_test_vector_pin_badge(
            0.0,
            0.0,
            800.0,
            400.0,
            true,
            false,
            [0.0, 4.0],
            std::slice::from_ref(&pin),
            bx + bw * 0.5,
            by + bh * 0.5,
        );
        assert_eq!(hit.as_deref(), Some("pin-1"));
        let miss = hit_test_vector_pin_badge(
            0.0,
            0.0,
            800.0,
            400.0,
            true,
            false,
            [0.0, 4.0],
            std::slice::from_ref(&pin),
            bx - 20.0,
            by - 20.0,
        );
        assert!(miss.is_none());
    }

    #[test]
    fn hit_test_bezier_pitch_knot_and_spectrogram_hz_inverse_roundtrip() {
        let knots = [(0_usize, 1_usize, 1.5_f64, 440.0_f32, true)];
        let layout = compute_canvas_lane_rects(6.0, 388.0, true, false);
        let (pri_y, pri_h) = layout.primary_lane;
        let (_, _, spec_y, spec_h) = compute_wave_spec_sublanes(pri_y, pri_h, true, true, 0.36);
        let kx = 6.0 + 0.5 * 788.0;
        let ky = spec_y + (1.0 - freq_hz_to_y_frac(440.0, 12_000.0, FrequencyScale::Log)) * spec_h;

        let hit = hit_test_bezier_pitch_knot(
            0.0,
            0.0,
            800.0,
            400.0,
            true,
            false,
            true,
            true,
            0.36,
            12_000.0,
            24_000.0,
            FrequencyScale::Log,
            [0.0, 3.0],
            &knots,
            kx + 2.0,
            ky - 1.5,
        );
        assert_eq!(hit, Some((0, 1)));

        let inv_hz = pointer_y_to_spectrogram_hz(
            0.0,
            400.0,
            true,
            false,
            true,
            true,
            0.36,
            12_000.0,
            24_000.0,
            FrequencyScale::Log,
            ky,
        )
        .unwrap();
        assert!((inv_hz - 440.0).abs() < 0.5);
    }

    #[test]
    fn hit_test_bezier_pitch_handle_and_time_mapping_roundtrip() {
        let handles = [(
            0_usize, 1_usize, true, 1.0_f64, 440.0_f32, 1.5_f64, 523.25_f32,
        )];
        let layout = compute_canvas_lane_rects(6.0, 388.0, true, false);
        let (pri_y, pri_h) = layout.primary_lane;
        let (_, _, spec_y, spec_h) = compute_wave_spec_sublanes(pri_y, pri_h, true, true, 0.36);
        let hx = 6.0 + 0.5 * 788.0;
        let hy = spec_y + (1.0 - freq_hz_to_y_frac(523.25, 12_000.0, FrequencyScale::Log)) * spec_h;

        let hit = hit_test_bezier_pitch_handle(
            0.0,
            0.0,
            800.0,
            400.0,
            true,
            false,
            true,
            true,
            0.36,
            12_000.0,
            24_000.0,
            FrequencyScale::Log,
            [0.0, 3.0],
            &handles,
            hx - 1.0,
            hy + 1.0,
        );
        assert_eq!(hit, Some((0, 1, true)));

        let inv_t = pointer_x_to_spectrogram_time_secs(0.0, 800.0, [0.0, 3.0], hx).unwrap();
        assert!((inv_t - 1.5).abs() < 1.0e-5);
    }

    #[test]
    fn seam09_canvas_handles_nan_inf_geometry_micro_buffers_and_384khz_ceilings() {
        // 1-sample micro-buffer at 384 kHz (2.6041667e-6 s) renders a valid visible sub-rectangle.
        let one_sample_384k_dur = 1.0 / 384_000.0;
        let (ax, aw, f0, f1) =
            artifact_visible_subrect([0.0, one_sample_384k_dur], one_sample_384k_dur, 6.0, 788.0)
                .expect("1-sample 384 kHz micro-buffer must produce visible subrect");
        assert!(ax.is_finite() && aw.is_finite() && aw >= 1.0);
        assert_eq!((f0, f1), (0.0, 1.0));

        // Non-finite view ranges, durations, and bounds never emit NaN/Inf coordinates.
        assert!(artifact_visible_subrect([0.0, f64::INFINITY], 1.0, 6.0, 788.0).is_none());
        assert!(artifact_visible_subrect([0.0, 1.0], 1.0, 6.0, f32::NAN).is_none());
        assert!(artifact_visible_subrect([0.0, 1.0], 0.0, 6.0, 788.0).is_none());
        assert!(pointer_x_to_spectrogram_time_secs(f32::NAN, 800.0, [0.0, 3.0], 100.0).is_none());
        assert!(
            pointer_x_to_spectrogram_time_secs(0.0, f32::INFINITY, [0.0, 3.0], 100.0).is_none()
        );

        let nan_layout = compute_canvas_lane_rects(f32::NAN, f32::INFINITY, true, true);
        assert!(
            nan_layout.primary_lane.0.is_finite()
                && nan_layout.primary_lane.1.is_finite()
                && nan_layout.primary_lane.1 >= 1.0
        );
        let (wy, wh, sy, sh) =
            compute_wave_spec_sublanes(f32::NAN, f32::NEG_INFINITY, true, true, f32::NAN);
        assert!(wy.is_finite() && wh.is_finite() && sy.is_finite() && sh.is_finite());

        // Poisoned pin timestamps or frequency bounds never emit NaN badge rects.
        let nan_pin = VectorRegionPin {
            pin_id: "nan-pin".to_owned(),
            start_s: f64::NAN,
            end_s: 2.0,
            min_hz: Some(f64::INFINITY),
            max_hz: Some(f64::NAN),
            action: vectracraft_mono::region_edit::RegionFixAction::HealGlitch,
            strength: 0.5,
            pass_step: 1,
        };
        assert!(
            pin_badge_rect_in_primary_lane(6.0, 788.0, 40.0, 300.0, [0.0, 4.0], &nan_pin).is_none()
        );
        assert!(
            hit_test_vector_pin_badge(
                0.0,
                0.0,
                800.0,
                400.0,
                true,
                false,
                [0.0, 4.0],
                std::slice::from_ref(&nan_pin),
                f32::NAN,
                100.0,
            )
            .is_none()
        );

        // 384 kHz (192 kHz Nyquist) and 8 kHz (4 kHz Nyquist) spectrogram ceiling roundtrips.
        assert_eq!(
            sanitize_spectrogram_ceilings(192_000.0, 192_000.0),
            (192_000.0, 192_000.0)
        );
        assert_eq!(
            sanitize_spectrogram_ceilings(f32::NAN, 4_000.0),
            (12_000.0, 4_000.0)
        );
        let top_hz_384k = pointer_y_to_spectrogram_hz(
            0.0,
            400.0,
            false,
            false,
            false,
            true,
            0.0,
            192_000.0,
            192_000.0,
            FrequencyScale::Linear,
            6.0,
        )
        .unwrap();
        assert!((top_hz_384k - 192_000.0).abs() < 1.0);

        // Huge finite span [-1e308, 1e308] overflows (t_hi - t_lo) to +Inf and must return None
        assert!(
            pointer_x_to_spectrogram_time_secs(0.0, 800.0, [-1.0e308, 1.0e308], 400.0).is_none()
        );

        // Reversed pin frequency bounds (min_hz > max_hz) must produce identical geometry to ordered bounds
        let mut ordered_pin = nan_pin.clone();
        ordered_pin.start_s = 0.5;
        ordered_pin.end_s = 1.5;
        ordered_pin.min_hz = Some(200.0);
        ordered_pin.max_hz = Some(2_000.0);
        let mut reversed_pin = ordered_pin.clone();
        reversed_pin.min_hz = Some(2_000.0);
        reversed_pin.max_hz = Some(200.0);
        assert_eq!(
            pin_arc_geometry_in_primary_lane(6.0, 788.0, 40.0, 300.0, [0.0, 4.0], &ordered_pin),
            pin_arc_geometry_in_primary_lane(6.0, 788.0, 40.0, 300.0, [0.0, 4.0], &reversed_pin)
        );
    }

    #[test]
    fn pin_arc_rect_in_primary_lane_never_inverts_vertical_bounds() {
        let pin = VectorRegionPin {
            pin_id: "pin-arc-rect".to_owned(),
            start_s: 1.0,
            end_s: 2.0,
            min_hz: Some(250.0),
            max_hz: Some(1_000.0),
            action: vectracraft_mono::region_edit::RegionFixAction::HealGlitch,
            strength: 0.75,
            pass_step: 2,
        };
        let rect = pin_arc_rect_in_primary_lane(6.0, 788.0, 40.0, 300.0, [0.0, 4.0], &pin)
            .expect("pin inside view range must yield finite arc Rect");
        assert!(rect.min.y >= 40.0);
        assert!(rect.max.y > rect.min.y);
        assert!(rect.width() >= 2.0);
        assert!(rect.height() >= 1.0);
    }
}
