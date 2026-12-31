// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Native `egui 0.36` audio canvas painter rendering overview scrub bar, single or split-compare
//! (`Original` vs. `Dry`) lanes, waveform peak bars, cached spectrogram tile textures, visual
//! concert-bloom contours, MIDI guide lines, cubic Bezier pitch spines & handles, `P1..P8` surgical
//! touch-up pin badges, 2-D harmonic thread boxes, and authoritative playhead cursor.

#![forbid(unsafe_code)]

use super::{
    AudioCanvasData, artifact_visible_subrect, compute_canvas_lane_rects,
    compute_wave_spec_sublanes, pin_arc_rect_in_primary_lane, pin_badge_rect_in_primary_lane,
    sanitize_spectrogram_ceilings, thread_hz_to_lane_y_frac_top, time_secs_to_frac,
};
use crate::app::StudioPalette;
use crate::theme;
use egui::{
    Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, Ui, pos2, vec2,
};
use std::sync::Arc;
use vectracraft_mono::book_priors::{RealtimeSliderParams, VisualBloomEnvelopePyramid};
use vectracraft_mono::visualization::{FrequencyScale, Peaks, freq_hz_to_y_frac};

/// Allocates and paints the interactive multi-lane audio canvas inside `ui`, returning `(Rect, egui::Response)`.
pub fn paint_audio_canvas(
    ui: &mut Ui,
    data: &AudioCanvasData,
    palette: &StudioPalette,
    desired_height: f32,
) -> (Rect, egui::Response) {
    let avail_w = ui.available_width().max(240.0);
    let canvas_h = desired_height.max(180.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(avail_w, canvas_h), Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    painter.rect(
        rect,
        theme::RADIUS,
        palette.sunken,
        Stroke::new(1.0, palette.line),
        StrokeKind::Inside,
    );

    let inner_x = rect.min.x + 6.0;
    let inner_y = rect.min.y + 6.0;
    let inner_w = (rect.width() - 12.0).max(1.0);
    let inner_h = (rect.height() - 12.0).max(1.0);

    let split_compare = data.compare_peaks.is_some() || data.compare_tile_image.is_some();
    let layout = compute_canvas_lane_rects(inner_y, inner_h, data.show_overview_bar, split_compare);

    // 1. Optional Top Overview Scrub Strip
    if let Some((ov_y, ov_h)) = layout.overview_rect {
        let ov_rect = Rect::from_min_size(pos2(inner_x, ov_y), vec2(inner_w, ov_h));
        painter.rect(
            ov_rect,
            theme::RADIUS,
            palette.panel,
            Stroke::new(1.0, palette.line),
            StrokeKind::Inside,
        );
        if let Some(lp) = data.peaks.as_ref()
            && !lp.is_empty()
        {
            let rp = data.stereo_layers.right_peaks.as_ref().unwrap_or(lp);
            let cols = (inner_w as usize / 3).clamp(24, 320);
            let col_w = (inner_w / cols as f32).max(1.0);
            let top_mid = ov_y + ov_h * 0.27;
            let bot_mid = ov_y + ov_h * 0.73;
            let amp_h = (ov_h * 0.20).max(1.5);
            let mini_col = Color32::from_rgba_unmultiplied(
                palette.accent_400.r(),
                palette.accent_400.g(),
                palette.accent_400.b(),
                170,
            );
            for c in 0..cols {
                let li = (c * lp.len()) / cols;
                let ri = (c * rp.len()) / cols;
                let (lmn, lmx) = lp[li.min(lp.len() - 1)];
                let (rmn, rmx) = rp[ri.min(rp.len() - 1)];
                let x0 = inner_x + (c as f32) * col_w;
                let la = lmx.abs().max(lmn.abs()).clamp(0.04, 1.0) * amp_h;
                let ra = rmx.abs().max(rmn.abs()).clamp(0.04, 1.0) * amp_h;
                painter.line_segment(
                    [pos2(x0, top_mid - la), pos2(x0, top_mid + la)],
                    Stroke::new(1.0, mini_col),
                );
                painter.line_segment(
                    [pos2(x0, bot_mid - ra), pos2(x0, bot_mid + ra)],
                    Stroke::new(1.0, mini_col),
                );
            }
        }
        if data.duration_secs > 0.0 && data.duration_secs.is_finite() {
            let raw_v0 = if data.view_range[0].is_finite() {
                data.view_range[0]
            } else {
                0.0
            };
            let raw_v1 = if data.view_range[1].is_finite() {
                data.view_range[1]
            } else {
                data.duration_secs
            };
            let f0 = ((raw_v0 / data.duration_secs).clamp(0.0, 1.0)) as f32;
            let f1 = ((raw_v1 / data.duration_secs).clamp(f64::from(f0), 1.0)) as f32;
            let win_rect = Rect::from_min_max(
                pos2(inner_x + f0 * inner_w, ov_y + 1.0),
                pos2(
                    (inner_x + f1 * inner_w).max(inner_x + f0 * inner_w + 3.0),
                    ov_y + ov_h - 1.0,
                ),
            );
            painter.rect(
                win_rect,
                egui::CornerRadius::ZERO,
                palette.accent_wash,
                Stroke::new(1.0, palette.accent),
                StrokeKind::Inside,
            );
            let safe_ph = if data.playhead_secs.is_finite() {
                data.playhead_secs
            } else {
                0.0
            };
            let ph_f = ((safe_ph / data.duration_secs).clamp(0.0, 1.0)) as f32;
            let ph_x = inner_x + ph_f * inner_w;
            painter.line_segment(
                [pos2(ph_x, ov_y), pos2(ph_x, ov_y + ov_h)],
                Stroke::new(1.5, palette.warning),
            );
            painter.circle_filled(pos2(ph_x, ov_y + ov_h - 2.0), 3.2, palette.warning);
        }
    }

    // 2. Optional Split-Compare Reference Lane (Original top)
    if let Some((cmp_y, cmp_h)) = layout.compare_lane {
        paint_take_lane(
            &painter,
            palette,
            inner_x,
            inner_w,
            cmp_y,
            cmp_h,
            data.show_waveform,
            data.show_spectrogram,
            data.wave_spec_blend,
            false,
            &[],
            &[],
            None,
            &data.realtime_sliders,
            data.scale,
            data.display_max_hz,
            data.compare_nyquist_hz,
            data.view_range,
            data.compare_duration_secs,
            data.compare_peaks.as_ref(),
            data.compare_tile_image.as_ref(),
            data.compare_accent_hex,
            "TAKE 1 · ORIGINAL REFERENCE",
        );
    }

    // 3. Primary Active Take Lane (Live Thermal Stereo Spectrogram + Two-Layer Waveform + Front-and-Center Bezier)
    let (prim_y, prim_h) = layout.primary_lane;
    if data.stereo_layers.superimposed_waveform_over_spec || data.stereo_layers.is_true_stereo {
        let wave_col = Color32::from_rgb(
            ((data.accent_hex >> 16) & 0xFF) as u8,
            ((data.accent_hex >> 8) & 0xFF) as u8,
            (data.accent_hex & 0xFF) as u8,
        );
        crate::app::paint_stereo_spectral_layers(
            &painter,
            palette,
            inner_x,
            inner_w,
            prim_y,
            prim_h,
            data.view_range,
            data.duration_secs,
            data.show_waveform,
            data.show_spectrogram,
            data.wave_spec_blend,
            data.display_max_hz,
            data.scale,
            data.peaks.as_ref(),
            data.tile_image.as_ref(),
            &data.bezier_pitch_strokes,
            &data.bezier_pitch_handles,
            wave_col,
            &data.stereo_layers,
        );
    } else {
        paint_take_lane(
            &painter,
            palette,
            inner_x,
            inner_w,
            prim_y,
            prim_h,
            data.show_waveform,
            data.show_spectrogram,
            data.wave_spec_blend,
            data.show_piano_roll_overlay,
            &data.bezier_pitch_strokes,
            &data.bezier_pitch_handles,
            data.visual_pyramid.as_deref(),
            &data.realtime_sliders,
            data.scale,
            data.display_max_hz,
            data.nyquist_hz,
            data.view_range,
            data.duration_secs,
            data.peaks.as_ref(),
            data.tile_image.as_ref(),
            data.accent_hex,
            if split_compare {
                "TAKE 2 · REBUILT VECTOR DRY"
            } else {
                ""
            },
        );
    }

    // 4. Surgical Vector Pin Arcs & Badges (P1..P8)
    for pin in &data.vector_pins {
        let is_active = data.active_pin_id.as_deref() == Some(pin.pin_id.as_str());
        if let Some(pin_rect) =
            pin_arc_rect_in_primary_lane(inner_x, inner_w, prim_y, prim_h, data.view_range, pin)
        {
            let pin_col = if is_active {
                palette.warning
            } else {
                palette.accent_400
            };
            painter.rect(
                pin_rect,
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(pin_col.r(), pin_col.g(), pin_col.b(), 26),
                Stroke::new(1.0, pin_col),
                StrokeKind::Inside,
            );
        }
        if let Some((bx, by, bw, bh)) =
            pin_badge_rect_in_primary_lane(inner_x, inner_w, prim_y, prim_h, data.view_range, pin)
        {
            let b_rect = Rect::from_min_size(pos2(bx, by), vec2(bw, bh));
            let fill = if is_active {
                palette.warning
            } else {
                palette.controls
            };
            let fg = if is_active {
                Color32::BLACK
            } else {
                palette.ink_strong
            };
            painter.rect(
                b_rect,
                CornerRadius::same(2),
                fill,
                Stroke::new(1.0, palette.accent),
                StrokeKind::Inside,
            );
            painter.text(
                b_rect.center(),
                Align2::CENTER_CENTER,
                format!("{}·{}x", pin.pin_id, pin.pass_step),
                FontId::new(9.5, FontFamily::Monospace),
                fg,
            );
        }
    }

    // 5. Time Selection & Shift+Drag 2-D Harmonic Thread Box
    if let Some([s0, s1]) = data.selection
        && s0.is_finite()
        && s1.is_finite()
        && data.view_range[0].is_finite()
        && data.view_range[1].is_finite()
    {
        let v_lo = data.view_range[0].min(data.view_range[1]);
        let v_hi = data.view_range[0].max(data.view_range[1]);
        let sel_lo = s0.min(s1);
        let sel_hi = s0.max(s1);
        let vis_lo = sel_lo.max(v_lo);
        let vis_hi = sel_hi.min(v_hi);
        let overlaps_view =
            (vis_hi > vis_lo) || (sel_hi == sel_lo && (v_lo..=v_hi).contains(&sel_lo));
        if overlaps_view
            && let (Some(f0), Some(f1)) = (
                time_secs_to_frac(vis_lo, data.view_range),
                time_secs_to_frac(vis_hi, data.view_range),
            )
        {
            let sx0 = inner_x + f0.clamp(0.0, 1.0) * inner_w;
            let sx1 = (inner_x + f1.clamp(0.0, 1.0) * inner_w).max(sx0 + 2.0);
            let (sy0, sy1) = if let Some([hz_lo, hz_hi]) = data.marquee_hz {
                let yf_top = thread_hz_to_lane_y_frac_top(hz_lo.max(hz_hi));
                let yf_bot = thread_hz_to_lane_y_frac_top(hz_lo.min(hz_hi));
                (
                    prim_y + yf_top * prim_h,
                    (prim_y + yf_bot * prim_h).max(prim_y + yf_top * prim_h + 4.0),
                )
            } else {
                (layout.main_top_y, layout.main_top_y + layout.main_total_h)
            };
            let sel_rect = Rect::from_min_max(pos2(sx0, sy0), pos2(sx1, sy1));
            painter.rect(
                sel_rect,
                CornerRadius::ZERO,
                palette.accent_wash,
                Stroke::new(1.0, palette.accent_ink),
                StrokeKind::Inside,
            );
        }
    }

    // 6. Authoritative Playhead Cursor
    if let Some(ph_frac) = time_secs_to_frac(data.playhead_secs, data.view_range)
        && (0.0..=1.0).contains(&ph_frac)
    {
        let px_head = inner_x + ph_frac * inner_w;
        painter.line_segment(
            [
                pos2(px_head, layout.main_top_y),
                pos2(px_head, layout.main_top_y + layout.main_total_h),
            ],
            Stroke::new(1.5, palette.warning),
        );
    }

    if data.duration_secs <= 0.0 {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Open a WAV / FLAC / MP3 / .vxs file or click Demo Ref to render vector strokes & spectrogram",
            FontId::new(12.5, FontFamily::Proportional),
            palette.muted,
        );
    }

    (rect, resp)
}

use egui::CornerRadius;

#[allow(clippy::too_many_arguments)]
fn paint_take_lane(
    painter: &Painter,
    palette: &StudioPalette,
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
    tile_opt: Option<&TextureHandle>,
    accent_hex: u32,
    lane_badge: &str,
) {
    let (wave_y, wave_h, spec_y, spec_h) = compute_wave_spec_sublanes(
        lane_y,
        lane_h,
        show_waveform,
        show_spectrogram,
        wave_spec_blend,
    );

    if show_waveform && wave_h > 4.0 {
        let wf_rect = Rect::from_min_size(pos2(inner_x, wave_y), vec2(inner_w, wave_h));
        painter.rect(
            wf_rect,
            theme::RADIUS,
            palette.panel,
            Stroke::new(1.0, palette.line),
            StrokeKind::Inside,
        );
        let mid_y = wave_y + wave_h * 0.5;
        painter.line_segment(
            [pos2(inner_x, mid_y), pos2(inner_x + inner_w, mid_y)],
            Stroke::new(1.0, palette.line),
        );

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
            let wave_color = theme::hex_color(accent_hex);

            for b in 0..bars {
                let s0 = (b * visible.len()) / bars;
                let s1 = (((b + 1) * visible.len()) / bars)
                    .max(s0 + 1)
                    .min(visible.len());
                let mut lo = 0.0_f32;
                let mut hi = 0.0_f32;
                for &(mn, mx) in &visible[s0..s1] {
                    if mn.is_finite() && mn < lo {
                        lo = mn;
                    }
                    if mx.is_finite() && mx > hi {
                        hi = mx;
                    }
                }
                let bx = art_x + (b as f32) * bar_w;
                let top = (mid_y - hi.clamp(-1.0, 1.0) * half_h)
                    .clamp(wave_y + 1.0, wave_y + wave_h - 1.0);
                let bot =
                    (mid_y - lo.clamp(-1.0, 1.0) * half_h).clamp(top + 1.0, wave_y + wave_h - 1.0);
                painter.rect_filled(
                    Rect::from_min_max(pos2(bx, top), pos2(bx + (bar_w - 0.5).max(1.0), bot)),
                    CornerRadius::ZERO,
                    wave_color,
                );
            }

            if let Some(pyr) = visual_pyramid
                && !pyr.columns.is_empty()
                && realtime_sliders.fullness_and_depth_0_to_1 > 0.01
            {
                let n_cols = pyr.columns.len();
                let c0 = ((v0 * n_cols as f64).floor() as usize).min(n_cols.saturating_sub(1));
                let c1 = ((v1 * n_cols as f64).ceil() as usize).clamp(c0 + 1, n_cols);
                let vis_cols = (c1 - c0).max(1);
                let pts_count = bars.clamp(2, 180);
                let mut top_pts: Vec<Pos2> = Vec::with_capacity(pts_count);
                for k in 0..pts_count {
                    let frac = (k as f32) / ((pts_count - 1) as f32);
                    let col_idx = (c0 + ((frac * vis_cols as f32) as usize)).min(n_cols - 1);
                    let (_, tot_env) = pyr.evaluate_column_envelope(col_idx, realtime_sliders);
                    let px_x = art_x + frac * art_w;
                    let py_y =
                        (mid_y - tot_env.clamp(0.0, 0.95) * half_h).clamp(wave_y + 1.0, mid_y);
                    top_pts.push(pos2(px_x, py_y));
                }
                painter.add(egui::Shape::line(
                    top_pts,
                    Stroke::new(1.2, palette.accent_ink),
                ));
            }
        }
    }

    if show_spectrogram && spec_h > 4.0 {
        let sp_rect = Rect::from_min_size(pos2(inner_x, spec_y), vec2(inner_w, spec_h));
        painter.rect(
            sp_rect,
            theme::RADIUS,
            palette.sunken,
            Stroke::new(1.0, palette.line),
            StrokeKind::Inside,
        );

        if let Some(tex) = tile_opt
            && let Some((art_x, art_w, _, _)) =
                artifact_visible_subrect(view_range, duration_secs, inner_x, inner_w)
        {
            let img_rect = Rect::from_min_size(
                pos2(art_x, spec_y + 1.0),
                vec2(art_w, (spec_h - 2.0).max(1.0)),
            );
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(tex.id(), img_rect, uv, Color32::WHITE);
        }

        let (safe_display_max_hz, max_vis_hz) =
            sanitize_spectrogram_ceilings(display_max_hz, nyquist_hz);
        if show_piano_roll_overlay {
            for midi in (36..=96).step_by(12) {
                let hz = 440.0_f32 * 2.0_f32.powf((midi as f32 - 69.0) / 12.0);
                if hz <= max_vis_hz {
                    let yf = freq_hz_to_y_frac(hz, safe_display_max_hz, scale).clamp(0.0, 1.0);
                    let gy = spec_y + (1.0 - yf) * spec_h;
                    painter.line_segment(
                        [pos2(inner_x, gy), pos2(inner_x + inner_w, gy)],
                        Stroke::new(0.75, palette.line),
                    );
                }
            }
        }

        // Paint editable Bezier pitch spines & tangent handles
        let map_pt = |(t_s, hz): (f64, f32)| -> Option<Pos2> {
            if !hz.is_finite() || !(20.0..=max_vis_hz).contains(&hz) {
                return None;
            }
            let xf = time_secs_to_frac(t_s, view_range)?;
            if !(0.0..=1.0).contains(&xf) {
                return None;
            }
            let yf = freq_hz_to_y_frac(hz, safe_display_max_hz, scale).clamp(0.0, 1.0);
            Some(pos2(inner_x + xf * inner_w, spec_y + (1.0 - yf) * spec_h))
        };
        for (poly, knots, is_selected) in bezier_pitch_strokes {
            let stroke_col = if *is_selected {
                palette.warning
            } else {
                palette.accent_ink
            };
            let pts: Vec<Pos2> = poly.iter().copied().filter_map(map_pt).collect();
            if pts.len() >= 2 {
                painter.add(egui::Shape::line(
                    pts,
                    Stroke::new(if *is_selected { 2.0 } else { 1.4 }, stroke_col),
                ));
            }
            for &knot in knots {
                if let Some(kp) = map_pt(knot) {
                    painter.circle_filled(kp, if *is_selected { 3.8 } else { 2.8 }, stroke_col);
                }
            }
        }
        for &(_note_idx, _knot_idx, _is_out, anchor_t, anchor_hz, handle_t, handle_hz) in
            bezier_pitch_handles
        {
            if let (Some(ap), Some(hp)) =
                (map_pt((anchor_t, anchor_hz)), map_pt((handle_t, handle_hz)))
            {
                painter.line_segment([ap, hp], Stroke::new(1.0, palette.accent_400));
                painter.rect_filled(
                    Rect::from_center_size(hp, vec2(5.5, 5.5)),
                    CornerRadius::same(1),
                    palette.accent_ink,
                );
            }
        }
    }

    if !lane_badge.is_empty() {
        painter.text(
            pos2(inner_x + 8.0, lane_y + 10.0),
            Align2::LEFT_CENTER,
            lane_badge,
            FontId::new(10.0, FontFamily::Monospace),
            palette.muted,
        );
    }
}
