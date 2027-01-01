// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Live Stereo (`L/R` & `Mid/Side`) Thermal Spectrogram & Two-Layer Vector Painter (`<= 24 KiB`):
//! Paints dual-channel thermal spectrograms, Layer 1 Raw / Layer 2 Live Graded waveforms,
//! per-channel right-side `Hz` rulers (`100..20k Hz`), continuous vertical `dB` thermal magnitude
//! color-scale bar (`10..115 dB`), bottom `h:m:s` timeline ruler, full-height left `L/R` channel
//! selector bars, solid champagne-gold hairlines, and Front-and-Center Cubic Bezier Pitch Curves.

#![forbid(unsafe_code)]

use crate::app::{
    LEFT_PILL_GUTTER_W, LayerComparisonViewMode, RIGHT_AXIS_GUTTER_W, StereoLayerCanvasOverlay,
    StudioPalette, artifact_visible_subrect, compute_left_channel_pill_rects,
    compute_right_db_colorbar_rect, compute_serial_grade_node_pill_rects,
    compute_stereo_channel_sublanes, paint_bottom_hms_timeline_ruler, paint_heritage_dashed_seam,
    paint_per_channel_hz_ruler, paint_vertical_db_thermal_colorbar, sample_peak_span,
    split_wipe_x_px, time_secs_to_frac,
};
use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Stroke, StrokeKind,
    TextureHandle, pos2, vec2,
};
use std::sync::Arc;
use vectracraft_mono::app_session::{
    BezierPitchStroke, ChannelDomain, ChannelEditTarget, EditableBezierPitchHandle, FaultGhostKind,
    GradeNodeChain,
};
use vectracraft_mono::visualization::{FrequencyScale, Peaks, freq_hz_to_y_frac};

#[allow(clippy::too_many_arguments)]
fn paint_superimposed_channel_sublane(
    painter: &Painter,
    palette: &StudioPalette,
    plot_x: f32,
    plot_w: f32,
    lane_y: f32,
    lane_h: f32,
    view_range: [f64; 2],
    duration_secs: f64,
    show_waveform: bool,
    show_spectrogram: bool,
    wave_spec_blend: f32,
    after_peaks: Option<&Arc<Peaks>>,
    before_peaks: Option<&Arc<Peaks>>,
    tile_tex: Option<&TextureHandle>,
    wave_col: Color32,
    layer_view_mode: LayerComparisonViewMode,
    wipe_x_opt: Option<f32>,
    channel_tag: &str,
    tag_y_offset: f32,
    guarded_amber: bool,
    dimmed: bool,
) {
    let rect = Rect::from_min_size(pos2(plot_x, lane_y), vec2(plot_w, lane_h));
    painter.rect(
        rect,
        CornerRadius::ZERO,
        Color32::from_rgb(0x07, 0x09, 0x0F),
        Stroke::new(
            if guarded_amber { 2.0 } else { 1.0 },
            if guarded_amber {
                palette.warning
            } else {
                palette.line
            },
        ),
        StrokeKind::Inside,
    );

    let alpha_mul = if dimmed { 0.35_f32 } else { 1.0_f32 };
    let spec_alpha = ((1.0 - wave_spec_blend * 0.38).clamp(0.32, 0.98) * 255.0 * alpha_mul) as u8;
    if show_spectrogram
        && let Some(tex) = tile_tex
        && let Some((ax, aw, _, _)) =
            artifact_visible_subrect(view_range, duration_secs, plot_x, plot_w)
    {
        painter.image(
            tex.id(),
            Rect::from_min_size(pos2(ax, lane_y + 1.0), vec2(aw, (lane_h - 2.0).max(1.0))),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, spec_alpha),
        );
    }

    let mid_y = lane_y + lane_h * 0.5;
    painter.line_segment(
        [
            pos2(plot_x + 2.0, mid_y),
            pos2(plot_x + plot_w - 2.0, mid_y),
        ],
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(140, 160, 190, 34)),
    );

    if show_waveform
        && let Some(peaks) = after_peaks
        && !peaks.is_empty()
        && let Some((ax, aw, f0, f1)) =
            artifact_visible_subrect(view_range, duration_secs, plot_x, plot_w)
    {
        let cols = (aw.round() as usize).clamp(1, 900);
        let col_w = (aw / cols as f32).max(1.0);
        let bar_w = (col_w - 0.3).max(0.9);
        let half_h = (lane_h * 0.44).max(4.0);
        let wave_alpha =
            ((0.28 + 0.62 * wave_spec_blend).clamp(0.18, 0.94) * 255.0 * alpha_mul) as u8;
        let ghost_alpha = ((98.0 * alpha_mul).clamp(24.0, 132.0)) as u8;
        let after_c =
            Color32::from_rgba_unmultiplied(wave_col.r(), wave_col.g(), wave_col.b(), wave_alpha);
        let before_wipe_c = Color32::from_rgba_unmultiplied(245, 158, 11, wave_alpha);
        let before_stack_c = Color32::from_rgba_unmultiplied(245, 158, 11, ghost_alpha);

        for c in 0..cols {
            let x = ax + (c as f32) * col_w;
            match layer_view_mode {
                LayerComparisonViewMode::TwoLayerStack => {
                    if let Some(bef) = before_peaks
                        && !bef.is_empty()
                    {
                        let (blo, bhi) = sample_peak_span(bef, f0, f1, c, cols);
                        let btop = mid_y - bhi * half_h;
                        let bbot = (mid_y - blo * half_h).max(btop + 1.2);
                        painter.rect_filled(
                            Rect::from_min_max(pos2(x, btop), pos2(x + bar_w, bbot)),
                            CornerRadius::ZERO,
                            before_stack_c,
                        );
                    }
                    let (alo, ahi) = sample_peak_span(peaks, f0, f1, c, cols);
                    let atop = mid_y - ahi * half_h;
                    let abot = (mid_y - alo * half_h).max(atop + 1.2);
                    painter.rect_filled(
                        Rect::from_min_max(pos2(x, atop), pos2(x + bar_w, abot)),
                        CornerRadius::ZERO,
                        after_c,
                    );
                }
                LayerComparisonViewMode::SplitWipe => {
                    let use_before = wipe_x_opt.is_some_and(|cx| x < cx)
                        && before_peaks.is_some_and(|b| !b.is_empty());
                    let src = if use_before {
                        before_peaks.unwrap_or(peaks)
                    } else {
                        peaks
                    };
                    let (lo, hi) = sample_peak_span(src, f0, f1, c, cols);
                    let top = mid_y - hi * half_h;
                    let bot = (mid_y - lo * half_h).max(top + 1.2);
                    painter.rect_filled(
                        Rect::from_min_max(pos2(x, top), pos2(x + bar_w, bot)),
                        CornerRadius::ZERO,
                        if use_before { before_wipe_c } else { after_c },
                    );
                }
                LayerComparisonViewMode::CleanAfter => {
                    let (lo, hi) = sample_peak_span(peaks, f0, f1, c, cols);
                    let top = mid_y - hi * half_h;
                    let bot = (mid_y - lo * half_h).max(top + 1.2);
                    painter.rect_filled(
                        Rect::from_min_max(pos2(x, top), pos2(x + bar_w, bot)),
                        CornerRadius::ZERO,
                        after_c,
                    );
                }
            }
        }
    }

    painter.text(
        pos2(plot_x + 6.0, lane_y + tag_y_offset),
        Align2::LEFT_TOP,
        channel_tag,
        FontId::new(9.2, FontFamily::Monospace),
        if guarded_amber {
            palette.warning
        } else {
            palette.muted
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_front_and_center_bezier_curves(
    painter: &Painter,
    palette: &StudioPalette,
    plot_x: f32,
    plot_w: f32,
    lane_y: f32,
    lane_h: f32,
    view_range: [f64; 2],
    display_max_hz: f32,
    scale: FrequencyScale,
    strokes: &[BezierPitchStroke],
    handles: &[EditableBezierPitchHandle],
) {
    let max_hz = display_max_hz.max(200.0);
    let map_pt = |(t_s, hz): (f64, f32)| -> Option<Pos2> {
        if !hz.is_finite() || !(20.0..=max_hz).contains(&hz) {
            return None;
        }
        let xf = time_secs_to_frac(t_s, view_range)?;
        if !(0.0..=1.0).contains(&xf) {
            return None;
        }
        let yf = freq_hz_to_y_frac(hz, max_hz, scale).clamp(0.0, 1.0);
        Some(pos2(plot_x + xf * plot_w, lane_y + (1.0 - yf) * lane_h))
    };
    for (poly, knots, is_selected) in strokes {
        let col = if *is_selected {
            palette.warning
        } else {
            Color32::from_rgb(125, 211, 252)
        };
        let pts: Vec<Pos2> = poly.iter().copied().filter_map(map_pt).collect();
        if pts.len() >= 2 {
            painter.add(egui::Shape::line(
                pts,
                Stroke::new(if *is_selected { 2.2 } else { 1.6 }, col),
            ));
        }
        for &knot in knots {
            if let Some(kp) = map_pt(knot) {
                painter.circle_filled(kp, if *is_selected { 4.2 } else { 3.0 }, col);
            }
        }
    }
    for &(_ni, _ki, _out, at, ahz, ht, hhz) in handles {
        if let (Some(ap), Some(hp)) = (map_pt((at, ahz)), map_pt((ht, hhz))) {
            painter.line_segment([ap, hp], Stroke::new(1.1, palette.accent_400));
            painter.rect_filled(
                Rect::from_center_size(hp, vec2(5.8, 5.8)),
                CornerRadius::same(1),
                palette.accent_ink,
            );
        }
    }
}

/// Render dual-channel thermal spectrogram + Two-Layer waveform, clickable Serial Signal Chain pills,
/// Front-and-Center Bezier pitch curves, full-height `L/R` bars, dual `Hz` rulers, and vertical `dB` scale.
#[allow(clippy::too_many_arguments)]
pub fn paint_stereo_spectral_layers(
    painter: &Painter,
    palette: &StudioPalette,
    inner_x: f32,
    inner_w: f32,
    pri_y: f32,
    pri_h: f32,
    view_range: [f64; 2],
    duration_secs: f64,
    show_waveform: bool,
    show_spectrogram: bool,
    wave_spec_blend: f32,
    display_max_hz: f32,
    scale: FrequencyScale,
    left_peaks: Option<&Arc<Peaks>>,
    left_tile: Option<&TextureHandle>,
    bezier_strokes: &[BezierPitchStroke],
    bezier_handles: &[EditableBezierPitchHandle],
    wave_col: Color32,
    overlay: &StereoLayerCanvasOverlay,
) {
    let plot_x = inner_x + LEFT_PILL_GUTTER_W;
    let plot_w = (inner_w - LEFT_PILL_GUTTER_W - RIGHT_AXIS_GUTTER_W).max(24.0);
    let hz_x = plot_x + plot_w;
    let wipe_x = (overlay.layer_view_mode == LayerComparisonViewMode::SplitWipe)
        .then(|| split_wipe_x_px(inner_x, inner_w, overlay.split_wipe_frac));
    let ((top_y, top_h), bot_opt) =
        compute_stereo_channel_sublanes(pri_y, pri_h, overlay.is_true_stereo, overlay.domain);

    if let Some((bot_y, bot_h)) = bot_opt {
        let (top_tag, bot_tag) = match overlay.domain {
            ChannelDomain::MidSideOrthonormal => ("CH 1 · MID (1/√2)", "CH 2 · SIDE (1/√2)"),
            _ => ("CH L · LEFT SPECTRAL PLANE", "CH R · RIGHT SPECTRAL PLANE"),
        };
        let top_only = overlay.edit_target == ChannelEditTarget::LeftOrMidOnly;
        let bot_only = overlay.edit_target == ChannelEditTarget::RightOrSideOnly;

        paint_superimposed_channel_sublane(
            painter,
            palette,
            plot_x,
            plot_w,
            top_y,
            top_h,
            view_range,
            duration_secs,
            show_waveform,
            show_spectrogram,
            wave_spec_blend,
            left_peaks,
            overlay.before_left_peaks.as_ref(),
            left_tile,
            wave_col,
            overlay.layer_view_mode,
            wipe_x,
            top_tag,
            23.0,
            top_only,
            bot_only,
        );
        paint_per_channel_hz_ruler(painter, palette, hz_x, top_y, top_h, display_max_hz, scale);

        paint_superimposed_channel_sublane(
            painter,
            palette,
            plot_x,
            plot_w,
            bot_y,
            bot_h,
            view_range,
            duration_secs,
            show_waveform,
            show_spectrogram,
            wave_spec_blend,
            overlay.right_peaks.as_ref().or(left_peaks),
            overlay
                .before_right_peaks
                .as_ref()
                .or(overlay.before_left_peaks.as_ref()),
            overlay.right_tile_image.as_ref().or(left_tile),
            palette.accent_400,
            overlay.layer_view_mode,
            wipe_x,
            bot_tag,
            4.0,
            bot_only,
            top_only,
        );
        paint_per_channel_hz_ruler(painter, palette, hz_x, bot_y, bot_h, display_max_hz, scale);
        paint_bottom_hms_timeline_ruler(
            painter,
            palette,
            plot_x,
            plot_w,
            bot_y + bot_h,
            view_range,
        );
    } else {
        paint_superimposed_channel_sublane(
            painter,
            palette,
            plot_x,
            plot_w,
            top_y,
            top_h,
            view_range,
            duration_secs,
            show_waveform,
            show_spectrogram,
            wave_spec_blend,
            left_peaks,
            overlay.before_left_peaks.as_ref(),
            left_tile,
            wave_col,
            overlay.layer_view_mode,
            wipe_x,
            "LIVE SPECTRAL CANVAS · TWO-LAYER WAVE + THERMAL SPECTROGRAM + BEZIER",
            23.0,
            false,
            false,
        );
        paint_per_channel_hz_ruler(painter, palette, hz_x, top_y, top_h, display_max_hz, scale);
        paint_bottom_hms_timeline_ruler(
            painter,
            palette,
            plot_x,
            plot_w,
            top_y + top_h,
            view_range,
        );
    }

    let db_rect = compute_right_db_colorbar_rect(inner_x, inner_w, pri_y, pri_h);
    paint_vertical_db_thermal_colorbar(
        painter,
        palette,
        db_rect,
        overlay.color_map,
        overlay.spectrum_floor_db,
    );

    if overlay.is_heritage_luxury {
        paint_heritage_dashed_seam(
            painter,
            pri_y + 1.0,
            plot_x,
            plot_x + plot_w,
            Color32::from_rgba_unmultiplied(200, 164, 100, 110),
        );
    }

    if overlay.grade_nodes.node2_bezier && !bezier_strokes.is_empty() {
        paint_front_and_center_bezier_curves(
            painter,
            palette,
            plot_x,
            plot_w,
            top_y,
            top_h,
            view_range,
            display_max_hz,
            scale,
            bezier_strokes,
            bezier_handles,
        );
    }

    let span = (view_range[1] - view_range[0]).max(1.0e-6);
    for ghost in overlay.fault_ghosts.iter().filter(|g| !g.healed) {
        if ghost.end_s < view_range[0] || ghost.start_s > view_range[1] {
            continue;
        }
        let x0 =
            plot_x + (((ghost.start_s - view_range[0]) / span).clamp(0.0, 1.0) as f32) * plot_w;
        let mut x1 =
            plot_x + (((ghost.end_s - view_range[0]) / span).clamp(0.0, 1.0) as f32) * plot_w;
        if let Some(cx) = wipe_x {
            if x0 >= cx {
                continue;
            }
            x1 = x1.min(cx);
        }
        let col = match ghost.kind {
            FaultGhostKind::FlatTopClip => Color32::from_rgb(239, 68, 68),
            FaultGhostKind::MainsHumRail => Color32::from_rgb(245, 158, 11),
            FaultGhostKind::MicroClickImpulse => Color32::from_rgb(192, 132, 252),
            FaultGhostKind::PhaseCancelZone => Color32::from_rgb(56, 189, 248),
            FaultGhostKind::NoiseFloorHaze => Color32::from_rgb(148, 163, 184),
        };
        let y_top_f =
            1.0 - freq_hz_to_y_frac(ghost.max_hz as f32, display_max_hz.max(200.0), scale);
        let y_bot_f =
            1.0 - freq_hz_to_y_frac(ghost.min_hz as f32, display_max_hz.max(200.0), scale);
        let gy0 = top_y + y_top_f.min(y_bot_f) * top_h;
        let gy1 = (top_y + y_top_f.max(y_bot_f) * top_h).max(gy0 + 4.0);
        painter.rect(
            Rect::from_min_max(pos2(x0, gy0), pos2(x1.max(x0 + 4.0), gy1)),
            CornerRadius::same(2),
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 36),
            Stroke::new(1.0, col),
            StrokeKind::Inside,
        );
    }

    let (raw_r, node_rects) = compute_serial_grade_node_pill_rects(inner_x, pri_y);
    painter.rect(
        raw_r,
        CornerRadius::same(3),
        Color32::from_rgba_unmultiplied(24, 20, 12, 224),
        Stroke::new(1.0, Color32::from_rgb(245, 158, 11)),
        StrokeKind::Inside,
    );
    painter.text(
        raw_r.center(),
        Align2::CENTER_CENTER,
        "L1 Raw",
        FontId::new(8.8, FontFamily::Monospace),
        Color32::from_rgb(251, 191, 36),
    );
    let mut prev_max_x = raw_r.max.x;
    for (nid, nrect) in node_rects {
        painter.line_segment(
            [
                pos2(prev_max_x + 2.0, nrect.center().y),
                pos2(nrect.min.x - 2.0, nrect.center().y),
            ],
            Stroke::new(1.0, palette.muted),
        );
        let active = overlay.grade_nodes.node_enabled(nid);
        painter.rect(
            nrect,
            CornerRadius::same(3),
            if active {
                palette.wash_selected
            } else {
                Color32::from_rgba_unmultiplied(16, 18, 24, 200)
            },
            Stroke::new(1.0, if active { palette.accent } else { palette.line }),
            StrokeKind::Inside,
        );
        painter.text(
            nrect.center(),
            Align2::CENTER_CENTER,
            GradeNodeChain::pill_label(nid),
            FontId::new(8.8, FontFamily::Monospace),
            if active {
                palette.ink_strong
            } else {
                palette.muted
            },
        );
        prev_max_x = nrect.max.x;
    }

    if overlay.layer_view_mode == LayerComparisonViewMode::TwoLayerStack && plot_w > 540.0 {
        let leg = Rect::from_min_size(pos2(prev_max_x + 8.0, pri_y + 4.0), vec2(142.0, 16.0));
        painter.rect(
            leg,
            CornerRadius::same(3),
            Color32::from_rgba_unmultiplied(12, 16, 24, 210),
            Stroke::new(1.0, palette.line),
            StrokeKind::Inside,
        );
        painter.text(
            pos2(leg.min.x + 5.0, leg.center().y),
            Align2::LEFT_CENTER,
            "■ L1 Raw",
            FontId::new(8.5, FontFamily::Monospace),
            Color32::from_rgb(245, 158, 11),
        );
        painter.text(
            pos2(leg.min.x + 60.0, leg.center().y),
            Align2::LEFT_CENTER,
            "■ L2 Live Grade",
            FontId::new(8.5, FontFamily::Monospace),
            palette.accent_ink,
        );
    }

    // Full-Height Left-Edge L / R (M / S) Vertical Channel Selector Bars
    if let Some((top_p, bot_p, link_p)) = compute_left_channel_pill_rects(
        inner_x,
        pri_y,
        pri_h,
        overlay.is_true_stereo,
        overlay.domain,
    ) {
        let (tl, bl, ll) = match overlay.domain {
            ChannelDomain::MidSideOrthonormal => ("M", "S", "M+S"),
            _ => ("L", "R", "L+R"),
        };
        let top_active = overlay.edit_target != ChannelEditTarget::RightOrSideOnly;
        let bot_active = overlay.edit_target != ChannelEditTarget::LeftOrMidOnly;
        let link_active = overlay.edit_target == ChannelEditTarget::StereoLinked;
        for (pill, lbl, lit, solo_guard) in [
            (
                top_p,
                tl,
                top_active,
                overlay.edit_target == ChannelEditTarget::LeftOrMidOnly,
            ),
            (
                bot_p,
                bl,
                bot_active,
                overlay.edit_target == ChannelEditTarget::RightOrSideOnly,
            ),
        ] {
            let fill = if solo_guard {
                palette.warning
            } else if lit {
                palette.controls
            } else {
                palette.sunken
            };
            painter.rect(
                pill,
                CornerRadius::same(2),
                fill,
                Stroke::new(
                    1.0,
                    if lit {
                        palette.line_strong
                    } else {
                        palette.line
                    },
                ),
                StrokeKind::Inside,
            );
            painter.text(
                pill.center(),
                Align2::CENTER_CENTER,
                lbl,
                FontId::new(10.0, FontFamily::Monospace),
                if solo_guard {
                    Color32::BLACK
                } else if lit {
                    palette.ink_strong
                } else {
                    palette.dim
                },
            );
        }
        painter.rect(
            link_p,
            CornerRadius::same(2),
            if link_active {
                palette.accent
            } else {
                palette.chrome
            },
            Stroke::new(1.0, palette.line),
            StrokeKind::Inside,
        );
        painter.text(
            link_p.center(),
            Align2::CENTER_CENTER,
            ll,
            FontId::new(7.8, FontFamily::Monospace),
            if link_active {
                palette.on_accent
            } else {
                palette.muted
            },
        );
    } else {
        let mono_bar = Rect::from_min_size(
            pos2(inner_x + 1.0, top_y + 1.0),
            vec2(LEFT_PILL_GUTTER_W - 2.0, (top_h - 2.0).max(16.0)),
        );
        painter.rect(
            mono_bar,
            CornerRadius::same(2),
            palette.controls,
            Stroke::new(1.0, palette.line),
            StrokeKind::Inside,
        );
        painter.text(
            mono_bar.center(),
            Align2::CENTER_CENTER,
            "M",
            FontId::new(9.5, FontFamily::Monospace),
            palette.ink_strong,
        );
    }

    if let Some([ml, mr]) = overlay.capture_meters_lr_norm {
        let meter_top = pri_y + 44.0;
        let meter_h = (pri_h - 64.0).max(24.0);
        for (idx, level) in [ml, mr].into_iter().enumerate() {
            let mx = plot_x + 3.0 + (idx as f32) * 9.0;
            let bg_r = Rect::from_min_size(pos2(mx, meter_top), vec2(6.5, meter_h));
            painter.rect_filled(bg_r, CornerRadius::same(2), Color32::from_rgb(14, 18, 26));
            let fh = (level.clamp(0.04, 1.0) * meter_h).max(2.0);
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(mx, meter_top + meter_h - fh),
                    pos2(mx + 6.5, bg_r.max.y),
                ),
                CornerRadius::same(2),
                if level > 0.88 {
                    palette.warning
                } else {
                    Color32::from_rgb(52, 211, 153)
                },
            );
        }
    }

    if overlay.is_true_stereo {
        let r_val = overlay.correlation.overall_r;
        let r_col = if r_val < 0.0 {
            Color32::from_rgb(239, 68, 68)
        } else if r_val < 0.35 {
            palette.warning
        } else {
            Color32::from_rgb(52, 211, 153)
        };
        let badge = Rect::from_min_size(
            pos2((hz_x - 98.0).max(plot_x + 40.0), pri_y + 4.0),
            vec2(92.0, 16.0),
        );
        painter.rect(
            badge,
            CornerRadius::same(3),
            Color32::from_rgba_unmultiplied(12, 17, 26, 220),
            Stroke::new(1.0, r_col),
            StrokeKind::Inside,
        );
        painter.text(
            badge.center(),
            Align2::CENTER_CENTER,
            format!("PHASE r {:+.2}", r_val),
            FontId::new(8.8, FontFamily::Monospace),
            r_col,
        );
    }

    if let Some(cx) = wipe_x {
        painter.line_segment(
            [pos2(cx, pri_y), pos2(cx, pri_y + pri_h - 15.0)],
            Stroke::new(2.0, Color32::WHITE),
        );
        let handle = Rect::from_center_size(pos2(cx, pri_y + 34.0), vec2(132.0, 18.0));
        painter.rect(
            handle,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(15, 23, 42, 235),
            Stroke::new(1.0, palette.accent),
            StrokeKind::Inside,
        );
        painter.text(
            handle.center(),
            Align2::CENTER_CENTER,
            "◄ L1 RAW | L2 LIVE ►",
            FontId::new(9.2, FontFamily::Monospace),
            Color32::WHITE,
        );
    }

    let hud_line = if overlay.smart_hover_label.is_empty() {
        format!("Tool: {}", overlay.active_tool.short_label())
    } else {
        format!(
            "{} · {}",
            overlay.active_tool.short_label(),
            overlay.smart_hover_label
        )
    };
    painter.text(
        pos2(plot_x + 6.0, pri_y + pri_h - 18.0),
        Align2::LEFT_BOTTOM,
        hud_line,
        FontId::new(9.0, FontFamily::Monospace),
        palette.accent_ink,
    );
}
