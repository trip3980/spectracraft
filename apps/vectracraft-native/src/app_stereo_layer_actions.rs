// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Native `egui 0.36` controller actions for the Live Stereo (`L/R` & `Mid/Side`) Two-Layer
//! Spectral Workstation, Direct-Manipulation Tool Palette (`SpectralCanvasTool`), Clickable Serial
//! Signal Chain Nodes, Dual `Hz` & `dB` Rulers, and Atomic Master WAV + Receipt Export.

#![forbid(unsafe_code)]

use super::*;
use std::path::Path;
use vectracraft_mono::app_session::{
    ChannelDomain, ChannelEditTarget, ExpressiveVectorDials, GradeNodeChain, LiveGradeMonitorMode,
    StereoMonitorRoute, TransducerPreviewTarget, VerticalIntentProfile,
};

impl VectraCraftNativeApp {
    pub fn set_active_canvas_tool(&mut self, tool: SpectralCanvasTool) {
        self.active_canvas_tool = tool;
        if tool == SpectralCanvasTool::BezierVector {
            self.session.display.show_bezier_pitch_overlay = true;
            self.session.grade_nodes.node2_bezier = true;
        }
        self.status_line = format!("Active spectral tool: {}.", tool.tooltip());
        self.request_repaint();
    }

    pub fn select_vertical_intent_profile(&mut self, profile: VerticalIntentProfile) {
        self.session.expressive_dials = ExpressiveVectorDials::for_intent(profile);
        self.on_live_vector_grade_changed();
        self.status_line = format!(
            "Applied {} intent profile (target {:.1} LUFS, {:.1} dBTP ceiling, {}-bit delivery).",
            profile.short_label(),
            profile.target_lufs(),
            profile.true_peak_ceiling_dbtp(),
            profile.target_bit_depth()
        );
        self.request_repaint();
    }

    pub fn set_layer_comparison_view_mode(&mut self, mode: LayerComparisonViewMode) {
        self.layer_view_mode = mode;
        self.status_line = format!(
            "Switched Two-Layer spectral comparison view to {}.",
            mode.short_label()
        );
        self.request_repaint();
    }

    pub fn cycle_layer_comparison_view_mode(&mut self) {
        let next = self.layer_view_mode.cycle();
        self.set_layer_comparison_view_mode(next);
    }

    pub fn toggle_serial_grade_node(&mut self, node_one_based: u8) {
        let enabled = self.session.grade_nodes.toggle_node(node_one_based);
        if node_one_based == 2 {
            self.session.display.show_bezier_pitch_overlay = enabled;
        }
        self.on_live_vector_grade_changed();
        self.status_line = format!(
            "Signal Chain Node [{}] {}.",
            GradeNodeChain::pill_label(node_one_based),
            if enabled {
                "enabled live on canvas"
            } else {
                "bypassed for live Layer 1 comparison"
            }
        );
        self.request_repaint();
    }

    /// Rebuild the live-graded Layer 2 stereo artifact and dispatch fresh off-thread overview peaks
    /// and thermal spectrogram tile requests so the central canvas updates live as edits happen.
    pub fn on_live_vector_grade_changed(&mut self) {
        if let Some(live_art) = self.session.rebuild_live_graded_artifact() {
            self.peaks_cache = None;
            let max_hz = self.session.display.display_max_hz;
            let _ = self.bridge.submit_overview_visual(live_art.clone(), max_hz);
            if self.transport.is_playing() {
                let sel = self.session.selection;
                let _ = self.transport.play_routed_stereo_artifact(
                    &live_art,
                    sel,
                    self.session.channel_domain,
                    self.session.channel_edit_target,
                    self.session.stereo_monitor_route,
                );
            }
        }
        self.request_repaint();
    }

    pub fn set_channel_domain(&mut self, domain: ChannelDomain) {
        self.session.channel_domain = domain;
        self.status_line = format!(
            "Switched stereo spectral canvas domain to {} ({}).",
            domain.label(),
            self.session.channel_edit_target.short_label(domain)
        );
        self.request_repaint();
    }

    pub fn set_channel_edit_target(&mut self, target: ChannelEditTarget) {
        self.session.channel_edit_target = target;
        let lbl = target.short_label(self.session.channel_domain);
        self.status_line = if target.is_single_channel_guarded() {
            format!(
                "Single-channel surgical guard active [{lbl}]: untouched companion channel stays 0-ULP bit-identical."
            )
        } else {
            format!("Linked stereo editing active [{lbl}].")
        };
        self.request_repaint();
    }

    pub fn set_stereo_monitor_route(&mut self, route: StereoMonitorRoute) {
        self.session.stereo_monitor_route = route;
        self.status_line = format!(
            "Headphone / studio monitor routing set to {}.",
            route.label()
        );
        self.request_repaint();
    }

    pub fn heal_all_detected_fault_ghosts(&mut self) {
        let healed = self.session.heal_all_fault_ghosts_into_dry();
        match healed {
            Ok(count) => {
                self.peaks_cache = None;
                if let Some(live_art) = self.session.live_canvas_display_artifact() {
                    let _ = self
                        .bridge
                        .submit_overview_visual(live_art, self.session.display.display_max_hz);
                }
                self.reconcile_transport_for_active_take();
                self.error_banner = None;
                self.status_line = format!(
                    "Healed {count} detected Fault Ghosts into live Layer 2 & Vector Dry (Undo snapshot recorded)."
                );
            }
            Err(err) => self.error_banner = Some(err),
        }
        self.request_repaint();
    }

    pub fn heal_fault_ghost_by_id(&mut self, ghost_id: &str) {
        match self.session.heal_single_fault_ghost_by_id(ghost_id) {
            Ok(badge) => {
                self.peaks_cache = None;
                if let Some(live_art) = self.session.live_canvas_display_artifact() {
                    let _ = self
                        .bridge
                        .submit_overview_visual(live_art, self.session.display.display_max_hz);
                }
                self.reconcile_transport_for_active_take();
                self.error_banner = None;
                self.status_line = format!(
                    "Healed Fault Ghost [{badge}] ({ghost_id}) with 10 ms Hann boundary feathering."
                );
            }
            Err(err) => self.error_banner = Some(err),
        }
        self.request_repaint();
    }

    pub fn audition_selected_2d_box_only(&mut self) {
        let Some(art) = self.session.live_canvas_display_artifact() else {
            return;
        };
        let Some(span) = self.session.selection else {
            self.error_banner = Some("Drag a time/frequency box on the canvas first.".to_owned());
            self.request_repaint();
            return;
        };
        let band_hz = self.session.marquee_hz;
        match self.transport.audition_routed_stereo_span(
            &art,
            span,
            self.session.channel_domain,
            self.session.channel_edit_target,
            self.session.stereo_monitor_route,
            band_hz,
        ) {
            Ok(()) => {
                self.error_banner = None;
                self.status_line = match band_hz {
                    Some([f0, f1]) => format!(
                        "Auditioning 2-D Box [{:.2}s..{:.2}s × {:.0}..{:.0} Hz] ({}).",
                        span[0].min(span[1]),
                        span[0].max(span[1]),
                        f0.min(f1),
                        f0.max(f1),
                        self.session.stereo_monitor_route.label()
                    ),
                    None => format!(
                        "Auditioning time box [{:.2}s..{:.2}s] ({}).",
                        span[0].min(span[1]),
                        span[0].max(span[1]),
                        self.session.stereo_monitor_route.label()
                    ),
                };
            }
            Err(msg) => {
                self.status_line = format!("Box audition prepared ({msg}).");
            }
        }
        self.request_repaint();
    }

    pub fn restore_selected_2d_box_from_history(&mut self) {
        match self.session.restore_selected_box_from_reference() {
            Ok(art) => {
                self.peaks_cache = None;
                self.reconcile_transport_for_active_take();
                let max_hz = self.session.display.display_max_hz;
                let live_art = self.session.live_canvas_display_artifact().unwrap_or(art);
                let _ = self.bridge.submit_overview_visual(live_art, max_hz);
                self.error_banner = None;
                self.status_line =
                    "Restored selected 2-D box from reference history while keeping surrounding edits intact."
                        .to_owned();
            }
            Err(err) => self.error_banner = Some(err),
        }
        self.request_repaint();
    }

    pub fn audition_live_layer_mode(&mut self, mode: LiveGradeMonitorMode) {
        self.session.live_monitor_mode = mode;
        self.on_live_vector_grade_changed();
        let Some(live_art) = self.session.live_canvas_display_artifact() else {
            return;
        };
        let sel = self.session.selection;
        match self.transport.play_routed_stereo_artifact(
            &live_art,
            sel,
            self.session.channel_domain,
            self.session.channel_edit_target,
            self.session.stereo_monitor_route,
        ) {
            Ok(()) => {
                self.error_banner = None;
                self.status_line = format!(
                    "Live canvas monitor: {} via {} speaker contour.",
                    mode.label(),
                    self.session.speaker_target.label()
                );
            }
            Err(msg) => {
                self.status_line = format!(
                    "Live canvas switched to {} ({}) — {msg}.",
                    mode.label(),
                    self.session.speaker_target.label()
                );
            }
        }
        self.request_repaint();
    }

    pub fn set_speaker_translation_target(&mut self, speaker: TransducerPreviewTarget) {
        self.session.speaker_target = speaker;
        self.on_live_vector_grade_changed();
        self.status_line = format!(
            "Live speaker translation contour set to {}.",
            speaker.label()
        );
        self.request_repaint();
    }

    pub fn export_master_and_receipt_to_path(
        &mut self,
        out_wav_path: &Path,
    ) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
        let res = self
            .session
            .export_live_graded_master_and_receipt_atomic(out_wav_path);
        match &res {
            Ok((html_p, _json_p)) => {
                self.error_banner = None;
                self.status_line = format!(
                    "Exported Master WAV + Two-Layer Receipt ({}).",
                    html_p.display()
                );
            }
            Err(err) => self.error_banner = Some(err.clone()),
        }
        self.request_repaint();
        res
    }

    pub fn trigger_export_master_with_receipt(&mut self) {
        if let Some(chosen) = host_dialogs::save_wav_file("vectracraft_master_verified.wav") {
            let _ = self.export_master_and_receipt_to_path(&chosen);
        } else {
            self.status_line =
                "Export dialog cancelled or headless build active (call export_master_and_receipt_to_path in automated runs)."
                    .to_owned();
            self.request_repaint();
        }
    }

    /// Smart Vector Pointer intercept for Serial Signal Chain pills, Split-Wipe drag, Left `L/R` bars,
    /// Right `Hz` & `dB` rulers, Fault Ghosts, Tool-Palette gestures, and `Cmd/Ctrl+Click` playhead seek.
    pub(crate) fn try_handle_spectral_smart_pointer_down(
        &mut self,
        bounds: Rect,
        pos: egui::Pos2,
        modifiers: egui::Modifiers,
    ) -> bool {
        let inner_x = bounds.min.x + 6.0;
        let inner_y = bounds.min.y + 6.0;
        let inner_w = (bounds.width() - 12.0).max(1.0);
        let inner_h = (bounds.height() - 12.0).max(1.0);
        let split_active = self.session.display.compare_original_and_dry
            && self.session.source.is_some()
            && self.session.dry.is_some();
        let layout = compute_canvas_lane_rects(
            inner_y,
            inner_h,
            self.session.display.show_overview_bar,
            split_active,
        );
        let (pri_y, pri_h) = layout.primary_lane;

        if self.layer_view_mode == LayerComparisonViewMode::SplitWipe {
            let cx = split_wipe_x_px(inner_x, inner_w, self.split_wipe_frac);
            if (pri_y..=pri_y + pri_h).contains(&pos.y) && (pos.x - cx).abs() <= 8.0 {
                self.dragging_split_wipe = true;
                self.status_line = "Dragging Layer 1 | Layer 2 Split-Screen Wipe.".to_owned();
                self.request_repaint();
                return true;
            }
        }

        let is_stereo = self
            .session
            .live_canvas_display_artifact()
            .is_some_and(|a| a.is_true_stereo());
        let overlay_probe = StereoLayerCanvasOverlay {
            is_true_stereo: is_stereo,
            superimposed_waveform_over_spec: self.superimposed_spectral_canvas,
            domain: self.session.channel_domain,
            edit_target: self.session.channel_edit_target,
            fault_ghosts: self.session.fault_scan.ghosts.clone(),
            layer_view_mode: self.layer_view_mode,
            split_wipe_frac: self.split_wipe_frac,
            grade_nodes: self.session.grade_nodes,
            ..Default::default()
        };
        let zone = classify_smart_pointer_hover(
            inner_x,
            inner_w,
            pri_y,
            pri_h,
            self.session.display.view_range,
            self.session.display.display_max_hz,
            self.session.display.scale,
            &overlay_probe,
            &[],
            pos,
        );
        match zone {
            SmartVectorHoverZone::SerialGradeNodePill(nid) => {
                self.toggle_serial_grade_node(nid);
                return true;
            }
            SmartVectorHoverZone::LeftChannelPill(tgt) => {
                self.set_channel_edit_target(tgt);
                return true;
            }
            SmartVectorHoverZone::RightFrequencyRuler => {
                self.dragging_right_axis_anchor = Some((
                    pos.y,
                    self.session.display.display_max_hz,
                    self.session.display.spectrum_floor_db,
                    false,
                ));
                return true;
            }
            SmartVectorHoverZone::RightDbColorBar => {
                self.dragging_right_axis_anchor = Some((
                    pos.y,
                    self.session.display.display_max_hz,
                    self.session.display.spectrum_floor_db,
                    true,
                ));
                return true;
            }
            SmartVectorHoverZone::FaultGhostBadge { ghost_id, .. } if !modifiers.shift => {
                self.heal_fault_ghost_by_id(&ghost_id);
                return true;
            }
            _ => {}
        }

        if self.active_canvas_tool == SpectralCanvasTool::HandPan
            && (pri_y..=pri_y + pri_h).contains(&pos.y)
        {
            self.pan_drag_anchor = Some((pos.x, self.session.display.view_range));
            return true;
        }

        if self.active_canvas_tool == SpectralCanvasTool::HarmonicWand
            && (pri_y..=pri_y + pri_h).contains(&pos.y)
        {
            let dur = self
                .session
                .live_canvas_display_artifact()
                .map_or(1.0, |a| a.duration_s().max(0.05));
            let plot_x = inner_x + LEFT_PILL_GUTTER_W;
            let plot_w = (inner_w - LEFT_PILL_GUTTER_W - RIGHT_AXIS_GUTTER_W).max(16.0);
            let t_mid = x_to_time_secs(pos.x, plot_x, plot_w, self.session.display.view_range);
            let frac_y = (1.0 - (pos.y - pri_y) / pri_h.max(1.0)).clamp(0.05, 0.95);
            let f_mid = f64::from(vectracraft_mono::visualization::y_frac_to_freq_hz(
                frac_y,
                self.session.display.display_max_hz.max(400.0),
                self.session.display.scale,
            ));
            let t_lo = (t_mid - 0.12).clamp(0.0, dur);
            let t_hi = (t_mid + 0.12).clamp(t_lo + 0.02, dur);
            self.session.set_selection(Some([t_lo, t_hi]));
            self.session.set_marquee_hz(Some([
                (f_mid * 0.85).max(30.0),
                (f_mid * 3.05).min(20_000.0),
            ]));
            self.status_line = format!(
                "Harmonic Wand isolated fundamental + 3x overtone band around {f_mid:.0} Hz."
            );
            self.request_repaint();
            return true;
        }

        if (modifiers.command || modifiers.ctrl)
            && self.session.selection.is_some()
            && (pri_y..=pri_y + pri_h).contains(&pos.y)
        {
            let dur = self
                .session
                .live_canvas_display_artifact()
                .map(|a| a.duration_s())
                .unwrap_or(0.0);
            if dur > 0.0 {
                let target_s =
                    x_to_time_secs(pos.x, inner_x, inner_w, self.session.display.view_range);
                self.transport.seek(target_s, dur);
                self.status_line = format!(
                    "Playhead sought to {target_s:.3}s while preserving active 2-D selection box."
                );
                self.request_repaint();
                return true;
            }
        }
        false
    }

    pub(crate) fn try_handle_spectral_smart_pointer_move(
        &mut self,
        bounds: Rect,
        pos: egui::Pos2,
        modifiers: egui::Modifiers,
    ) -> bool {
        let inner_x = bounds.min.x + 6.0;
        let inner_y = bounds.min.y + 6.0;
        let inner_w = (bounds.width() - 12.0).max(1.0);
        let inner_h = (bounds.height() - 12.0).max(1.0);

        if let Some((start_x, [v0, v1])) = self.pan_drag_anchor {
            let dur = self
                .session
                .live_canvas_display_artifact()
                .map_or(v1.max(1.0), |a| a.duration_s().max(0.05));
            let span = (v1 - v0).max(0.01);
            let dt = -f64::from((pos.x - start_x) / inner_w.max(32.0)) * span;
            let next_v0 = (v0 + dt).clamp(0.0, (dur - span).max(0.0));
            self.session.display.view_range = [next_v0, (next_v0 + span).min(dur)];
            self.request_repaint();
            return true;
        }

        if self.dragging_split_wipe {
            let usable_x = inner_x + LEFT_PILL_GUTTER_W;
            let usable_w = (inner_w - LEFT_PILL_GUTTER_W - RIGHT_AXIS_GUTTER_W).max(32.0);
            self.split_wipe_frac = ((pos.x - usable_x) / usable_w).clamp(0.03, 0.97);
            self.request_repaint();
            return true;
        }

        if let Some((anchor_y, start_hz, start_floor, is_db_bar)) = self.dragging_right_axis_anchor
        {
            let dy = pos.y - anchor_y;
            if is_db_bar || modifiers.shift {
                self.session.display.spectrum_floor_db =
                    (start_floor - dy * 0.25).clamp(-120.0, -40.0);
            } else {
                let nyq = self
                    .session
                    .live_canvas_display_artifact()
                    .map(|a| a.sample_rate as f32 * 0.5)
                    .unwrap_or(24_000.0)
                    .max(500.0);
                let factor = (1.0 + dy * 0.004).clamp(0.25, 4.0);
                self.session.display.display_max_hz = (start_hz * factor).clamp(400.0, nyq);
            }
            self.request_repaint();
            return true;
        }

        let split_active = self.session.display.compare_original_and_dry
            && self.session.source.is_some()
            && self.session.dry.is_some();
        let layout = compute_canvas_lane_rects(
            inner_y,
            inner_h,
            self.session.display.show_overview_bar,
            split_active,
        );
        let (pri_y, pri_h) = layout.primary_lane;
        let is_stereo = self
            .session
            .live_canvas_display_artifact()
            .is_some_and(|a| a.is_true_stereo());
        let overlay_probe = StereoLayerCanvasOverlay {
            is_true_stereo: is_stereo,
            superimposed_waveform_over_spec: self.superimposed_spectral_canvas,
            domain: self.session.channel_domain,
            edit_target: self.session.channel_edit_target,
            fault_ghosts: self.session.fault_scan.ghosts.clone(),
            layer_view_mode: self.layer_view_mode,
            split_wipe_frac: self.split_wipe_frac,
            grade_nodes: self.session.grade_nodes,
            ..Default::default()
        };
        let strokes = if self.session.display.show_bezier_pitch_overlay {
            self.session
                .bezier_pitch_overlay_strokes(self.session.display.view_range)
        } else {
            Vec::new()
        };
        let zone = classify_smart_pointer_hover(
            inner_x,
            inner_w,
            pri_y,
            pri_h,
            self.session.display.view_range,
            self.session.display.display_max_hz,
            self.session.display.scale,
            &overlay_probe,
            &strokes,
            pos,
        );
        self.smart_pointer_hover_hint = zone.hud_hint();
        false
    }
}
