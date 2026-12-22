//! Custom GPUI audio canvas rendering cached spectrogram tiles, downsampled waveform peaks,
//! bounded selection overlays, and lightweight playhead cursors.
//!
//! Performance invariant:
//! - Playhead movement only repaints the lightweight cursor overlay and NEVER triggers FFT
//!   recomputation or tile regeneration.
//! - Spectrogram GPU `RenderImage` handles are cached by `SpectrogramTileKey` in a small
//!   bounded LRU map matching the worker cache.

use crate::theme;
use gpui::{
    Bounds, Corners, IntoElement, Pixels, RenderImage, Rgba, Window, canvas, point, px, quad, rgb,
    rgba, size,
};
use image::{Frame, RgbaImage};
use smallvec::smallvec;
use spectracraft_mono::visualization::{
    FrequencyScale, Peaks, SpectrogramTile, SpectrogramTileKey, freq_hz_to_y_frac,
};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

/// Lightweight snapshot of audio visualization data passed into the GPUI `canvas` paint closure.
#[derive(Clone)]
pub struct AudioCanvasData {
    pub peaks: Option<Arc<Peaks>>,
    pub tile_image: Option<Arc<RenderImage>>,
    pub show_waveform: bool,
    pub show_spectrogram: bool,
    pub wave_spec_blend: f32,
    pub show_overview_bar: bool,
    pub show_piano_roll_overlay: bool,
    pub scale: FrequencyScale,
    pub display_max_hz: f32,
    pub nyquist_hz: f32,
    pub compare_peaks: Option<Arc<Peaks>>,
    pub compare_tile_image: Option<Arc<RenderImage>>,
    pub compare_duration_secs: f64,
    pub compare_nyquist_hz: f32,
    pub compare_accent_hex: u32,
    pub duration_secs: f64,
    pub view_range: [f64; 2],
    pub playhead_secs: f64,
    pub selection: Option<[f64; 2]>,
    pub accent_hex: u32,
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
    let (overview_rect, main_y, main_h) = if show_overview && inner_h >= 120.0 {
        let ov_h = 24.0_f32;
        let gap = 6.0_f32;
        (
            Some((inner_y, ov_h)),
            inner_y + ov_h + gap,
            (inner_h - ov_h - gap).max(40.0),
        )
    } else {
        (None, inner_y, inner_h.max(1.0))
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

/// Bounded GPU `RenderImage` cache keyed by `SpectrogramTileKey` so tile RGBA->BGRA conversion
/// and `RenderImage` creation happen once per cached tile rather than every frame.
pub struct TileTextureCache {
    max_entries: usize,
    entries: HashMap<SpectrogramTileKey, Arc<RenderImage>>,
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

    pub fn get_or_build(&mut self, tile: &SpectrogramTile) -> Option<Arc<RenderImage>> {
        if let Some(existing) = self.entries.get(&tile.key) {
            return Some(existing.clone());
        }
        let img = build_render_image_from_tile(tile)?;
        self.entries.insert(tile.key, img.clone());
        self.order.push_back(tile.key);
        while self.entries.len() > self.max_entries {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            } else {
                break;
            }
        }
        Some(img)
    }
}

/// Convert a `SpectrogramTile`'s RGBA8 pixels into a GPUI `RenderImage`.
/// GPUI's `RenderImage` expects BGRA byte order inside `image::RgbaImage`.
pub fn build_render_image_from_tile(tile: &SpectrogramTile) -> Option<Arc<RenderImage>> {
    let w = tile.key.width;
    let h = tile.key.height;
    let expected = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    if tile.rgba.len() != expected {
        return None;
    }
    let mut bgra = tile.rgba.to_vec();
    for px_bytes in bgra.as_chunks_mut::<4>().0 {
        px_bytes.swap(0, 2); // RGBA -> BGRA for GPUI RenderImage
    }
    let rgba_img = RgbaImage::from_raw(w, h, bgra)?;
    let frame = Frame::new(rgba_img);
    Some(Arc::new(RenderImage::new(smallvec![frame])))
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
    let frac = f64::from(((x - origin_x) / width).clamp(0.0, 1.0));
    start + frac * (end - start).max(0.0)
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
    if !duration_secs.is_finite() || duration_secs <= 1e-6 || inner_w <= 0.0 {
        return None;
    }
    let span = (view_range[1] - view_range[0]).max(1e-6);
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
    let blend = if wave_spec_blend.is_finite() {
        wave_spec_blend.clamp(0.0, 1.0)
    } else {
        0.36
    };
    if show_waveform && show_spectrogram {
        if blend <= 0.02 {
            (lane_y, 0.0, lane_y, lane_h)
        } else if blend >= 0.98 {
            (lane_y, lane_h, lane_y, 0.0)
        } else {
            let gap = 5.0_f32;
            let usable = (lane_h - gap).max(36.0);
            let wh = (usable * blend).clamp(18.0, (usable - 18.0).max(18.0));
            let sh = (lane_h - wh - gap).max(18.0);
            (lane_y, wh, lane_y + wh + gap, sh)
        }
    } else if show_waveform {
        (lane_y, lane_h, lane_y, 0.0)
    } else {
        (lane_y, 0.0, lane_y, lane_h)
    }
}

/// Map a window-space pointer `(px_x, px_y)` inside `bounds` to `(time_s, Option<spec_y_frac_top_0_bottom_1>, in_compare_lane)`.
#[allow(clippy::too_many_arguments)]
pub fn canvas_point_to_time_and_spec_y(
    bounds: Bounds<Pixels>,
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
    let inner_x = f32::from(bounds.origin.x) + pad;
    let inner_y = f32::from(bounds.origin.y) + pad;
    let inner_w = (f32::from(bounds.size.width) - pad * 2.0).max(1.0);
    let inner_h = (f32::from(bounds.size.height) - pad * 2.0).max(1.0);
    let time_s = x_to_time_secs(px_x, inner_x, inner_w, view_range);
    let layout = compute_canvas_lane_rects(inner_y, inner_h, show_overview_bar, split_compare);

    if let Some((cmp_y, cmp_h)) = layout.compare_lane
        && px_y >= cmp_y
        && px_y <= cmp_y + cmp_h
    {
        let (_, _, spec_y, spec_h) = compute_wave_spec_sublanes(
            cmp_y,
            cmp_h,
            show_waveform,
            show_spectrogram,
            wave_spec_blend,
        );
        let spec_frac =
            if show_spectrogram && spec_h > 4.0 && px_y >= spec_y && px_y <= spec_y + spec_h {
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
    let spec_frac = if show_spectrogram && spec_h > 4.0 && px_y >= spec_y && px_y <= spec_y + spec_h
    {
        Some(((px_y - spec_y) / spec_h).clamp(0.0, 1.0))
    } else {
        None
    };
    (time_s, spec_frac, false)
}

#[allow(clippy::too_many_arguments)]
fn paint_take_lane(
    window: &mut Window,
    inner_x: f32,
    inner_w: f32,
    lane_y: f32,
    lane_h: f32,
    show_waveform: bool,
    show_spectrogram: bool,
    wave_spec_blend: f32,
    show_piano_roll_overlay: bool,
    scale: FrequencyScale,
    display_max_hz: f32,
    nyquist_hz: f32,
    view_range: [f64; 2],
    duration_secs: f64,
    peaks_opt: Option<&Arc<Peaks>>,
    tile_opt: Option<Arc<RenderImage>>,
    accent_hex: u32,
    lane_border: Rgba,
) {
    let (wave_y, wave_h, spec_y, spec_h) = compute_wave_spec_sublanes(
        lane_y,
        lane_h,
        show_waveform,
        show_spectrogram,
        wave_spec_blend,
    );

    if show_waveform && wave_h > 4.0 {
        let wf_bounds = Bounds {
            origin: point(px(inner_x), px(wave_y)),
            size: size(px(inner_w), px(wave_h)),
        };
        window.paint_quad(quad(
            wf_bounds,
            px(theme::RADIUS_PX),
            theme::panel(),
            px(1.0),
            lane_border,
            Default::default(),
        ));

        let mid_y = wave_y + wave_h * 0.5;
        window.paint_quad(quad(
            Bounds {
                origin: point(px(inner_x), px(mid_y)),
                size: size(px(inner_w), px(1.0)),
            },
            px(0.0),
            theme::line(),
            px(0.0),
            gpui::transparent_black(),
            Default::default(),
        ));

        if let Some(peaks) = peaks_opt
            && !peaks.is_empty()
            && let Some((art_x, art_w, v0, v1)) =
                artifact_visible_subrect(view_range, duration_secs, inner_x, inner_w)
        {
            let total = peaks.len();
            let i0 = ((v0 * total as f64).floor() as usize).min(total.saturating_sub(1));
            let i1 = ((v1 * total as f64).ceil() as usize).clamp(i0 + 1, total);
            let visible = &peaks[i0..i1];
            let bars = (art_w as usize / 2).clamp(1, visible.len().min(600));
            let bar_w = (art_w / bars as f32).max(1.0);
            let half_h = wave_h * 0.44;
            let wave_color = rgb(accent_hex);

            for b in 0..bars {
                let a = b * visible.len() / bars;
                let e = ((b + 1) * visible.len() / bars).clamp(a + 1, visible.len());
                let (lo, hi) = visible[a..e]
                    .iter()
                    .fold((0.0_f32, 0.0_f32), |(acc_lo, acc_hi), &(l, h)| {
                        (acc_lo.min(l), acc_hi.max(h))
                    });
                let y_top = mid_y - hi.clamp(-1.0, 1.0) * half_h;
                let y_bot = mid_y - lo.clamp(-1.0, 1.0) * half_h;
                let h_px = (y_bot - y_top).max(1.5);
                let x_px = art_x + b as f32 * bar_w;
                window.paint_quad(quad(
                    Bounds {
                        origin: point(px(x_px), px(y_top)),
                        size: size(px((bar_w - 0.5).max(1.0)), px(h_px)),
                    },
                    px(0.0),
                    wave_color,
                    px(0.0),
                    gpui::transparent_black(),
                    Default::default(),
                ));
            }

            let art_end_x = art_x + art_w;
            if art_end_x + 1.0 < inner_x + inner_w {
                window.paint_quad(quad(
                    Bounds {
                        origin: point(px(art_end_x), px(wave_y)),
                        size: size(px((inner_x + inner_w) - art_end_x), px(wave_h)),
                    },
                    px(0.0),
                    theme::sunken_shade(),
                    px(0.0),
                    gpui::transparent_black(),
                    Default::default(),
                ));
            }
        }
    }

    if show_spectrogram && spec_h > 4.0 {
        let sp_bounds = Bounds {
            origin: point(px(inner_x), px(spec_y)),
            size: size(px(inner_w), px(spec_h)),
        };
        window.paint_quad(quad(
            sp_bounds,
            px(theme::RADIUS_PX),
            theme::sunken(),
            px(1.0),
            lane_border,
            Default::default(),
        ));
        if let Some(render_img) = tile_opt
            && let Some((art_x, art_w, _, _)) =
                artifact_visible_subrect(view_range, duration_secs, inner_x, inner_w)
        {
            let img_bounds = Bounds {
                origin: point(px(art_x), px(spec_y)),
                size: size(px(art_w), px(spec_h)),
            };
            let _ = window.paint_image(
                img_bounds,
                img_bounds,
                Corners::default(),
                render_img,
                0,
                false,
            );
        }
        // Optional MIDI octave (`C`) and fifth (`G`) frequency overlay lines (display-only, `Priority 6.2`).
        if show_piano_roll_overlay && spec_h >= 28.0 {
            let max_vis = if nyquist_hz > 0.0 {
                display_max_hz.min(nyquist_hz)
            } else {
                display_max_hz
            };
            for midi in 24..=116_i32 {
                let pc = midi.rem_euclid(12);
                if pc != 0 && pc != 7 {
                    continue;
                }
                let hz = 440.0_f32 * 2.0_f32.powf((midi - 69) as f32 / 12.0);
                if !(20.0..=max_vis).contains(&hz) {
                    continue;
                }
                let frac_from_bottom = freq_hz_to_y_frac(hz, display_max_hz, scale);
                let guide_y = spec_y + (1.0 - frac_from_bottom) * spec_h;
                if guide_y > spec_y + 1.5 && guide_y < spec_y + spec_h - 1.5 {
                    let line_rgba = if pc == 0 {
                        rgba(0x7cc4fa44)
                    } else {
                        rgba(0x94a3b826)
                    };
                    window.paint_quad(quad(
                        Bounds {
                            origin: point(px(inner_x + 1.0), px(guide_y)),
                            size: size(px((inner_w - 2.0).max(1.0)), px(1.0)),
                        },
                        px(0.0),
                        line_rgba,
                        px(0.0),
                        gpui::transparent_black(),
                        Default::default(),
                    ));
                }
            }
        }
        // Explicit > Nyquist boundary line when display ceiling exceeds Nyquist.
        if nyquist_hz > 0.0 && display_max_hz > nyquist_hz + 1.0 {
            let nyq_y_frac = freq_hz_to_y_frac(nyquist_hz, display_max_hz, scale);
            let nyq_y = spec_y + (1.0 - nyq_y_frac) * spec_h;
            if nyq_y > spec_y + 1.0 && nyq_y < spec_y + spec_h - 1.0 {
                window.paint_quad(quad(
                    Bounds {
                        origin: point(px(inner_x + 1.0), px(nyq_y)),
                        size: size(px((inner_w - 2.0).max(1.0)), px(1.0)),
                    },
                    px(0.0),
                    rgba(0xf59e0b88),
                    px(0.0),
                    gpui::transparent_black(),
                    Default::default(),
                ));
            }
        }
    }
}

/// Paint the custom GPUI audio canvas (optional overview strip + single or split Original/Dry lanes + selection + playhead).
pub fn audio_canvas_element(
    data: AudioCanvasData,
    on_bounds: impl Fn(Bounds<Pixels>) + 'static,
) -> impl IntoElement {
    canvas(
        move |bounds, _window, _cx| {
            on_bounds(bounds);
            bounds
        },
        move |bounds, _prepaint, window: &mut Window, _cx| {
            let bg = theme::bg();
            let border = theme::line();
            window.paint_quad(quad(
                bounds,
                px(theme::RADIUS_PX),
                bg,
                px(1.0),
                border,
                Default::default(),
            ));

            let pad = 6.0_f32;
            let inner_w = (f32::from(bounds.size.width) - pad * 2.0).max(1.0);
            let inner_h = (f32::from(bounds.size.height) - pad * 2.0).max(1.0);
            let inner_x = f32::from(bounds.origin.x) + pad;
            let inner_y = f32::from(bounds.origin.y) + pad;

            let split_compare = data.compare_peaks.is_some() || data.compare_tile_image.is_some();
            let layout =
                compute_canvas_lane_rects(inner_y, inner_h, data.show_overview_bar, split_compare);

            // 0. Full-recording Overview Bar (`[0.0, full_dur]`) with zoom viewport bracket & playhead.
            if let Some((ov_y, ov_h)) = layout.overview_rect {
                window.paint_quad(quad(
                    Bounds {
                        origin: point(px(inner_x), px(ov_y)),
                        size: size(px(inner_w), px(ov_h)),
                    },
                    px(theme::RADIUS_PX),
                    theme::panel(),
                    px(1.0),
                    theme::line(),
                    Default::default(),
                ));
                let full_dur = data
                    .duration_secs
                    .max(data.compare_duration_secs)
                    .max(data.view_range[1])
                    .max(1e-3);
                let ov_peaks = data.peaks.as_ref().or(data.compare_peaks.as_ref());
                if let Some(peaks) = ov_peaks
                    && !peaks.is_empty()
                {
                    let mid_y = ov_y + ov_h * 0.5;
                    let half_h = ov_h * 0.42;
                    let bars = (inner_w as usize / 3).clamp(1, peaks.len().min(320));
                    let bar_w = (inner_w / bars as f32).max(1.0);
                    for b in 0..bars {
                        let a = b * peaks.len() / bars;
                        let e = ((b + 1) * peaks.len() / bars).clamp(a + 1, peaks.len());
                        let (lo, hi) = peaks[a..e]
                            .iter()
                            .fold((0.0_f32, 0.0_f32), |(al, ah), &(l, h)| {
                                (al.min(l), ah.max(h))
                            });
                        let y_top = mid_y - hi.clamp(-1.0, 1.0) * half_h;
                        let y_bot = mid_y - lo.clamp(-1.0, 1.0) * half_h;
                        window.paint_quad(quad(
                            Bounds {
                                origin: point(px(inner_x + b as f32 * bar_w), px(y_top)),
                                size: size(
                                    px((bar_w - 0.5).max(1.0)),
                                    px((y_bot - y_top).max(1.0)),
                                ),
                            },
                            px(0.0),
                            rgb(0x64748b),
                            px(0.0),
                            gpui::transparent_black(),
                            Default::default(),
                        ));
                    }
                }
                // Active zoom viewport bracket in overview strip
                let vf0 = (data.view_range[0] / full_dur).clamp(0.0, 1.0) as f32;
                let vf1 = (data.view_range[1] / full_dur).clamp(f64::from(vf0), 1.0) as f32;
                let vx = inner_x + vf0 * inner_w;
                let vw = ((vf1 - vf0) * inner_w).max(4.0);
                window.paint_quad(quad(
                    Bounds {
                        origin: point(px(vx), px(ov_y)),
                        size: size(px(vw), px(ov_h)),
                    },
                    px(2.0),
                    rgba(0x7cc4fa24),
                    px(1.0),
                    rgb(0x7cc4fa),
                    Default::default(),
                ));
                if let Some(pfrac) = time_secs_to_frac(data.playhead_secs, [0.0, full_dur]) {
                    window.paint_quad(quad(
                        Bounds {
                            origin: point(px(inner_x + pfrac * inner_w), px(ov_y)),
                            size: size(px(1.5), px(ov_h)),
                        },
                        px(0.0),
                        rgb(0xf59e0b),
                        px(0.0),
                        gpui::transparent_black(),
                        Default::default(),
                    ));
                }
            }

            // 1. Optional Top Comparison Lane (`Original Reference`, time-aligned to `view_range`).
            if let Some((cmp_y, cmp_h)) = layout.compare_lane {
                paint_take_lane(
                    window,
                    inner_x,
                    inner_w,
                    cmp_y,
                    cmp_h,
                    data.show_waveform,
                    data.show_spectrogram,
                    data.wave_spec_blend,
                    data.show_piano_roll_overlay,
                    data.scale,
                    data.display_max_hz,
                    data.compare_nyquist_hz,
                    data.view_range,
                    data.compare_duration_secs,
                    data.compare_peaks.as_ref(),
                    data.compare_tile_image.clone(),
                    data.compare_accent_hex,
                    theme::line_dashed(),
                );
            }

            // 2. Primary Take Lane (`Dry` in comparison mode, or currently selected take).
            let (pri_y, pri_h) = layout.primary_lane;
            paint_take_lane(
                window,
                inner_x,
                inner_w,
                pri_y,
                pri_h,
                data.show_waveform,
                data.show_spectrogram,
                data.wave_spec_blend,
                data.show_piano_roll_overlay,
                data.scale,
                data.display_max_hz,
                data.nyquist_hz,
                data.view_range,
                data.duration_secs,
                data.peaks.as_ref(),
                data.tile_image.clone(),
                data.accent_hex,
                theme::line(),
            );

            // 3. Stage 2 Selection Overlay spanning aligned comparison + primary lanes.
            if let Some([s0, s1]) = data.selection {
                let span = (data.view_range[1] - data.view_range[0]).max(1e-6);
                let f0 = ((s0 - data.view_range[0]) / span).clamp(0.0, 1.0) as f32;
                let f1 = ((s1 - data.view_range[0]) / span).clamp(0.0, 1.0) as f32;
                if f1 > f0 {
                    let sel_x = inner_x + f0 * inner_w;
                    let sel_w = ((f1 - f0) * inner_w).max(2.0);
                    window.paint_quad(quad(
                        Bounds {
                            origin: point(px(sel_x), px(layout.main_top_y)),
                            size: size(px(sel_w), px(layout.main_total_h)),
                        },
                        px(2.0),
                        theme::accent_wash(),
                        px(1.0),
                        theme::accent(),
                        Default::default(),
                    ));
                }
            }

            // 4. Lightweight Playhead Line spanning aligned comparison + primary lanes.
            if let Some(frac) = time_secs_to_frac(data.playhead_secs, data.view_range) {
                let px_x = inner_x + frac * inner_w;
                window.paint_quad(quad(
                    Bounds {
                        origin: point(px(px_x), px(layout.main_top_y)),
                        size: size(px(2.0), px(layout.main_total_h)),
                    },
                    px(0.0),
                    rgb(0xf59e0b),
                    px(0.0),
                    gpui::transparent_black(),
                    Default::default(),
                ));
            }
        },
    )
}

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
}
