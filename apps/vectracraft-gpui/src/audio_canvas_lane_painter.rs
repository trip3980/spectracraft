// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Single take-lane waveform, bloom pyramid, spectrogram tile, MIDI guide, and Bezier pitch
//! overlay painter for `audio_canvas`.

#![forbid(unsafe_code)]

use super::{
    artifact_visible_subrect, compute_wave_spec_sublanes, sanitize_spectrogram_ceilings,
    time_secs_to_frac,
};
use crate::theme;
use gpui::{Bounds, Corners, RenderImage, Rgba, Window, point, px, quad, rgb, rgba, size};
use std::sync::Arc;
use vectracraft_mono::book_priors::{RealtimeSliderParams, VisualBloomEnvelopePyramid};
use vectracraft_mono::visualization::{FrequencyScale, Peaks, freq_hz_to_y_frac};

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_take_lane(
    window: &mut Window,
    inner_x: f32,
    inner_w: f32,
    lane_y: f32,
    lane_h: f32,
    show_waveform: bool,
    show_spectrogram: bool,
    wave_spec_blend: f32,
    show_piano_roll_overlay: bool,
    bezier_pitch_strokes: &[vectracraft_mono::app_session::BezierPitchStroke],
    bezier_pitch_handles: &[vectracraft_mono::app_session::EditableBezierPitchHandle],
    visual_pyramid: Option<&VisualBloomEnvelopePyramid>,
    realtime_sliders: &RealtimeSliderParams,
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

            // Translucent theme::accent_400() (#59a7ff @ alpha 68 = 0x44) concert-body bloom contour
            // painted strictly behind the dry string waveform bars at 60–120 fps.
            if let Some(pyr) = visual_pyramid
                && !pyr.columns.is_empty()
            {
                let n_cols = pyr.columns.len();
                let c0 = ((v0 * n_cols as f64).floor() as usize).min(n_cols.saturating_sub(1));
                let c1 = ((v1 * n_cols as f64).ceil() as usize).clamp(c0 + 1, n_cols);
                let vis_cols = c1 - c0;
                let bloom_rgba = rgba((theme::ACCENT_400_HEX << 8) | 68);
                for b in 0..bars {
                    let ca = c0 + (b * vis_cols / bars);
                    let ce = (c0 + ((b + 1) * vis_cols / bars)).clamp(ca + 1, c1);
                    let mut bloom_env = 0.0_f32;
                    for col_idx in ca..ce {
                        let (_, tot_env) = pyr.evaluate_column_envelope(col_idx, realtime_sliders);
                        bloom_env = bloom_env.max(tot_env);
                    }
                    if bloom_env > 1.0e-4 {
                        let bh = (bloom_env.clamp(0.0, 1.0) * half_h * 2.0).max(2.0);
                        let by = mid_y - bh * 0.5;
                        let bx = art_x + b as f32 * bar_w;
                        window.paint_quad(quad(
                            Bounds {
                                origin: point(px(bx), px(by)),
                                size: size(px(bar_w.max(1.0)), px(bh)),
                            },
                            px(0.0),
                            bloom_rgba,
                            px(0.0),
                            gpui::transparent_black(),
                            Default::default(),
                        ));
                    }
                }
            }

            for b in 0..bars {
                let a = b * visible.len() / bars;
                let e = ((b + 1) * visible.len() / bars).clamp(a + 1, visible.len());
                let (lo, hi) =
                    visible[a..e]
                        .iter()
                        .fold((0.0_f32, 0.0_f32), |(acc_lo, acc_hi), &(l, h)| {
                            let sl = if l.is_finite() { l } else { 0.0 };
                            let sh = if h.is_finite() { h } else { 0.0 };
                            (acc_lo.min(sl), acc_hi.max(sh))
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
        let (safe_display_max_hz, max_vis) =
            sanitize_spectrogram_ceilings(display_max_hz, nyquist_hz);
        // Optional MIDI octave (`C`) and fifth (`G`) frequency overlay lines (display-only, `Priority 6.2`).
        if show_piano_roll_overlay && spec_h >= 28.0 {
            for midi in 24..=116_i32 {
                let pc = midi.rem_euclid(12);
                if pc != 0 && pc != 7 {
                    continue;
                }
                let hz = 440.0_f32 * 2.0_f32.powf((midi - 69) as f32 / 12.0);
                if !(20.0..=max_vis).contains(&hz) {
                    continue;
                }
                let frac_from_bottom = freq_hz_to_y_frac(hz, safe_display_max_hz, scale);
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
        // Time-monotonic cubic Bezier pitch spine & anchor knot overlay (`gpui_cubic_segments()`).
        if !bezier_pitch_strokes.is_empty() && spec_h >= 28.0 {
            let map_pt = |(t_s, hz): (f64, f32)| -> Option<(f32, f32)> {
                if !hz.is_finite() || !(20.0..=max_vis).contains(&hz) {
                    return None;
                }
                let x_frac = time_secs_to_frac(t_s, view_range)?;
                let y_frac = freq_hz_to_y_frac(hz, safe_display_max_hz, scale);
                let px_x = inner_x + x_frac * inner_w;
                let px_y = spec_y + (1.0 - y_frac) * spec_h;
                if px_y <= spec_y + 1.5 || px_y >= spec_y + spec_h - 1.5 {
                    None
                } else {
                    Some((px_x, px_y))
                }
            };
            for (poly, knots, is_selected) in bezier_pitch_strokes {
                let stroke_color = if *is_selected {
                    rgb(0x38bdf8)
                } else {
                    rgba(0x38bdf899)
                };
                let stroke_thick = if *is_selected { 2.0_f32 } else { 1.5_f32 };
                for pair in poly.windows(2) {
                    if let (Some((x0, y0)), Some((x1, y1))) = (map_pt(pair[0]), map_pt(pair[1])) {
                        let dx = x1 - x0;
                        let dy = y1 - y0;
                        let steps = ((dx.abs().max(dy.abs()) / 3.0).ceil() as usize).clamp(1, 24);
                        let step_w = (dx.abs() / steps as f32).max(stroke_thick);
                        for s in 0..steps {
                            let f = (s as f32 + 0.5) / steps as f32;
                            let sx = x0 + dx * f - step_w * 0.5;
                            let sy = y0 + dy * f - stroke_thick * 0.5;
                            window.paint_quad(quad(
                                Bounds {
                                    origin: point(px(sx), px(sy)),
                                    size: size(px(step_w), px(stroke_thick)),
                                },
                                px(0.5),
                                stroke_color,
                                px(0.0),
                                gpui::transparent_black(),
                                Default::default(),
                            ));
                        }
                    }
                }
                let knot_fill = if *is_selected {
                    rgb(0xfbbf24)
                } else {
                    rgb(0xe2e8f0)
                };
                for &knot in knots {
                    if let Some((kx, ky)) = map_pt(knot) {
                        window.paint_quad(quad(
                            Bounds {
                                origin: point(px(kx - 2.25), px(ky - 2.25)),
                                size: size(px(4.5), px(4.5)),
                            },
                            px(1.0),
                            knot_fill,
                            px(1.0),
                            rgb(0x0b0c0e),
                            Default::default(),
                        ));
                    }
                }
            }
            for &(_note_idx, _knot_idx, _is_out, anchor_t, anchor_hz, handle_t, handle_hz) in
                bezier_pitch_handles
            {
                if let (Some((ax, ay)), Some((hx, hy))) =
                    (map_pt((anchor_t, anchor_hz)), map_pt((handle_t, handle_hz)))
                {
                    let dx = hx - ax;
                    let dy = hy - ay;
                    let steps = ((dx.abs().max(dy.abs()) / 3.0).ceil() as usize).clamp(1, 20);
                    let step_w = (dx.abs() / steps as f32).max(1.0);
                    for s in 0..steps {
                        let f = (s as f32 + 0.5) / steps as f32;
                        window.paint_quad(quad(
                            Bounds {
                                origin: point(
                                    px(ax + dx * f - step_w * 0.5),
                                    px(ay + dy * f - 0.5),
                                ),
                                size: size(px(step_w), px(1.0)),
                            },
                            px(0.0),
                            rgba(0x38bdf8bf),
                            px(0.0),
                            gpui::transparent_black(),
                            Default::default(),
                        ));
                    }
                    window.paint_quad(quad(
                        Bounds {
                            origin: point(px(hx - 1.75), px(hy - 1.75)),
                            size: size(px(3.5), px(3.5)),
                        },
                        px(1.0),
                        rgb(0x101014),
                        px(1.0),
                        rgb(0x38bdf8),
                        Default::default(),
                    ));
                }
            }
        }
        // Explicit > Nyquist boundary line when display ceiling exceeds Nyquist.
        if nyquist_hz.is_finite() && nyquist_hz > 0.0 && safe_display_max_hz > nyquist_hz + 1.0 {
            let nyq_y_frac = freq_hz_to_y_frac(nyquist_hz, safe_display_max_hz, scale);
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
