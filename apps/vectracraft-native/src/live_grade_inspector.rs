// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Zero-Scroll Live Vector Dials & Front-and-Center Bezier Inspector (`GradeAndBezier` Tab)
//! plus 5-Speaker Stage Check & Clean Master WAV Export Strip (`StageAndSpace` Tab).

#![forbid(unsafe_code)]

use crate::app::{StudioPalette, StudioThemeMode, VectraCraftGpuiApp, artcraft_slider_row};
use crate::theme;
use egui::{RichText, Stroke, Ui};
use vectracraft_mono::app_session::{
    ChannelDomain, ChannelEditTarget, LiveGradeMonitorMode, StereoMonitorRoute,
    TransducerPreviewTarget, VerticalIntentProfile,
};

fn compact_tab_card(
    ui: &mut Ui,
    app_theme: StudioThemeMode,
    palette: &StudioPalette,
    heading: &str,
    add_contents: impl FnOnce(&mut Ui),
) {
    let border = if app_theme == StudioThemeMode::VxLuxuryHeritage {
        Stroke::new(1.0, palette.line_strong)
    } else {
        Stroke::new(1.0, palette.line)
    };
    egui::Frame::new()
        .fill(palette.panel)
        .stroke(border)
        .corner_radius(theme::RADIUS)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.label(
                RichText::new(heading)
                    .size(theme::HUD_SIZE_PX)
                    .strong()
                    .color(palette.accent_ink),
            );
            ui.add_space(3.0);
            add_contents(ui);
        });
}

/// Render Tab 1 (`GradeAndBezier`): 7-Vertical Intent, Stereo `L/R` & `Mid/Side` Target,
/// Four Live-Updating Vector Dials, Front-and-Center Bezier Toggle, and Live `L1 -> L2` Delta HUD.
pub fn render_grade_and_bezier_tab_body(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
    let mode = app.theme_mode;
    compact_tab_card(
        ui,
        mode,
        palette,
        "4 LIVE VECTOR DIALS, STEREO & BEZIER",
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(3.0, 2.0);
                for profile in VerticalIntentProfile::ALL {
                    let active = app.session.expressive_dials.intent == profile;
                    if ui
                        .selectable_label(active, RichText::new(profile.short_label()).size(10.5))
                        .clicked()
                    {
                        app.select_vertical_intent_profile(profile);
                    }
                }
            });

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(3.0, 2.0);
                for dom in [
                    ChannelDomain::LeftRight,
                    ChannelDomain::MidSideOrthonormal,
                    ChannelDomain::MonoSum,
                ] {
                    let active = app.session.channel_domain == dom;
                    if ui
                        .selectable_label(active, RichText::new(dom.label()).size(10.5))
                        .clicked()
                    {
                        app.set_channel_domain(dom);
                    }
                }
                ui.separator();
                for tgt in [
                    ChannelEditTarget::StereoLinked,
                    ChannelEditTarget::LeftOrMidOnly,
                    ChannelEditTarget::RightOrSideOnly,
                ] {
                    let active = app.session.channel_edit_target == tgt;
                    let lbl = tgt.short_label(app.session.channel_domain);
                    if ui
                        .selectable_label(active, RichText::new(lbl).size(10.5))
                        .clicked()
                    {
                        app.set_channel_edit_target(tgt);
                    }
                }
            });

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(3.0, 2.0);
                for route in [
                    StereoMonitorRoute::TrueStereo,
                    StereoMonitorRoute::SoloTargetToCenter,
                    StereoMonitorRoute::MonoSumCheck,
                ] {
                    let active = app.session.stereo_monitor_route == route;
                    if ui
                        .selectable_label(active, RichText::new(route.label()).size(10.5))
                        .clicked()
                    {
                        app.set_stereo_monitor_route(route);
                    }
                }
            });

            ui.add_space(2.0);
            let mut cleanse_norm = f64::from(app.session.expressive_dials.fault_cleanse);
            if artcraft_slider_row(ui, palette, "1 · Cleanse", &mut cleanse_norm, 0.72).0 {
                app.session.expressive_dials.fault_cleanse = (cleanse_norm as f32).clamp(0.0, 1.0);
                app.on_live_vector_grade_changed();
            }

            let mut body_norm = f64::from(app.session.expressive_dials.body_and_pluck * 0.5 + 0.5);
            if artcraft_slider_row(ui, palette, "2 · Body/Air", &mut body_norm, 0.575).0 {
                app.session.expressive_dials.body_and_pluck =
                    ((body_norm as f32 - 0.5) * 2.0).clamp(-1.0, 1.0);
                app.on_live_vector_grade_changed();
            }

            let mut grit_norm = f64::from(app.session.expressive_dials.grit_and_breath);
            if artcraft_slider_row(ui, palette, "3 · Breath", &mut grit_norm, 0.85).0 {
                app.session.expressive_dials.grit_and_breath = (grit_norm as f32).clamp(0.0, 1.0);
                app.on_live_vector_grade_changed();
            }

            let mut stage_norm = f64::from(app.session.expressive_dials.stereo_stage_width * 0.5);
            if artcraft_slider_row(ui, palette, "4 · Width", &mut stage_norm, 0.54).0 {
                app.session.expressive_dials.stereo_stage_width =
                    ((stage_norm as f32) * 2.0).clamp(0.0, 2.0);
                app.on_live_vector_grade_changed();
            }

            let mut bezier_on = app.session.display.show_bezier_pitch_overlay;
            if ui
                .checkbox(&mut bezier_on, "Bezier Pitch Curves & Handles on Canvas")
                .changed()
            {
                app.session.display.show_bezier_pitch_overlay = bezier_on;
                app.session.grade_nodes.node2_bezier = bezier_on;
                app.request_repaint();
            }

            if let Some(cmp) = &app.session.last_layer_comparison {
                ui.label(
                    RichText::new(format!(
                        "L1→L2: {:+.1}→{:+.1} LUFS | {:+.1} dBTP | Clips {}→{} | r {:+.2}",
                        cmp.before.integrated_lufs,
                        cmp.after.integrated_lufs,
                        cmp.after.true_peak_dbtp,
                        cmp.before.clipped_peaks,
                        cmp.after.clipped_peaks,
                        cmp.after.stereo_correlation_r
                    ))
                    .size(9.8)
                    .monospace()
                    .color(palette.muted),
                );
            }
        },
    );
}

/// Compact 5-Speaker Stage Check, Layer 1 / Layer 2 Monitor Bus & Clean Master WAV Export Strip.
pub fn render_stage_and_space_export_strip(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(3.0, 2.0);
        for mode in LiveGradeMonitorMode::ALL {
            let active = app.session.live_monitor_mode == mode;
            if ui
                .selectable_label(active, RichText::new(mode.label()).size(10.2))
                .clicked()
            {
                app.audition_live_layer_mode(mode);
            }
        }
    });

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(3.0, 2.0);
        for spk in TransducerPreviewTarget::ALL {
            let active = app.session.speaker_target == spk;
            if ui
                .selectable_label(active, RichText::new(spk.label()).size(10.2))
                .clicked()
            {
                app.set_speaker_translation_target(spk);
            }
        }
    });

    let can_export = app.session.source.is_some();
    if ui
        .add_enabled(
            can_export,
            egui::Button::new(
                RichText::new("Export Master WAV")
                    .size(11.0)
                    .strong()
                    .color(palette.on_accent),
            )
            .fill(if can_export {
                palette.accent
            } else {
                palette.controls
            }),
        )
        .on_hover_text(
            "Atomically export graded Master WAV and companion Two-Layer SHA-256 receipt",
        )
        .clicked()
    {
        app.trigger_export_master_with_receipt();
    }
}

use crate::app::{
    InspectorDrawerTab, LayerComparisonViewMode, ProductionWorkspace, RightDrawerMode,
    SpectralCanvasTool, StereoLayerCanvasOverlay, TileViewportRequest, VectraCraftNativeApp,
    view_range_to_frame_bounds,
};
use egui::{Context as EguiContext, vec2};
use std::sync::Arc;
use vectracraft_mono::app_session::AudioArtifact;

/// Render the `34 px` docked vertical Tool Palette (`⬚ ↔ ↕ ∿ ✒ ✋`) and Processor Rack Rail.
pub fn render_right_icon_rail(ui: &mut Ui, app: &mut VectraCraftGpuiApp, palette: &StudioPalette) {
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 2.5;
        for tool in SpectralCanvasTool::ALL {
            let active = app.active_canvas_tool == tool;
            let btn = egui::Button::new(RichText::new(tool.glyph()).size(12.5).strong().color(
                if active {
                    palette.on_accent
                } else {
                    palette.sidebar_ink
                },
            ))
            .fill(if active {
                palette.accent
            } else {
                palette.controls
            })
            .min_size(vec2(24.0, 22.0));
            if ui.add(btn).on_hover_text(tool.tooltip()).clicked() {
                app.set_active_canvas_tool(tool);
            }
        }

        ui.separator();

        if ui
            .add(
                egui::Button::new(RichText::new("«").size(11.5).strong().color(palette.ink))
                    .fill(palette.controls)
                    .min_size(vec2(24.0, 20.0)),
            )
            .on_hover_text("Expand Signal Chain & Categorized Module Drawer (Tab / Cmd+I)")
            .clicked()
        {
            app.right_drawer_mode = RightDrawerMode::Expanded;
            app.request_repaint();
        }
        for tab in InspectorDrawerTab::ALL {
            let highlighted = app.inspector_tab == tab;
            let btn = egui::Button::new(RichText::new(tab.icon_glyph()).size(12.5).color(
                if highlighted {
                    palette.accent_ink
                } else {
                    palette.sidebar_ink
                },
            ))
            .fill(if highlighted {
                palette.wash_selected
            } else {
                palette.controls
            })
            .min_size(vec2(24.0, 23.0));
            if ui.add(btn).on_hover_text(tab.rail_tooltip()).clicked() {
                app.select_inspector_drawer_tab(tab);
            }
        }
        if ui
            .add(
                egui::Button::new(RichText::new("×").size(11.0).color(palette.muted))
                    .fill(palette.chrome)
                    .min_size(vec2(24.0, 18.0)),
            )
            .on_hover_text("Hide Right Tool Palette for Full-Bleed Canvas (Tab)")
            .clicked()
        {
            app.right_drawer_mode = RightDrawerMode::Hidden;
            app.active_floating_module = None;
            app.request_repaint();
        }
    });
}

impl VectraCraftNativeApp {
    /// Build the live `StereoLayerCanvasOverlay` for the center `egui 0.36` spectral canvas.
    pub(crate) fn build_stereo_layer_canvas_overlay(
        &mut self,
        ctx: &EguiContext,
        active_artifact: Option<&Arc<AudioArtifact>>,
    ) -> StereoLayerCanvasOverlay {
        let is_luxury = self.theme_mode == StudioThemeMode::VxLuxuryHeritage;
        let Some(art) = active_artifact else {
            return StereoLayerCanvasOverlay {
                is_heritage_luxury: is_luxury,
                active_tool: self.active_canvas_tool,
                color_map: self.session.display.color_map,
                spectrum_floor_db: self.session.display.spectrum_floor_db,
                layer_view_mode: self.layer_view_mode,
                split_wipe_frac: self.split_wipe_frac,
                grade_nodes: self.session.grade_nodes,
                ..Default::default()
            };
        };
        let is_stereo = art.is_true_stereo();
        let (right_peaks, corr) = if is_stereo {
            let (lp, rp, summary) =
                vectracraft_mono::visualization_stereo::measure_stereo_peaks_and_correlation(
                    &art.samples,
                    art.right_samples.as_deref(),
                    art.sample_rate,
                );
            let _ = lp;
            (rp.map(Arc::new), summary)
        } else {
            (None, Default::default())
        };

        let right_plane = match self.session.channel_domain {
            ChannelDomain::MidSideOrthonormal => {
                vectracraft_mono::visualization_stereo::ChannelPlane::SideOrthonormal
            }
            _ => vectracraft_mono::visualization_stereo::ChannelPlane::Right,
        };

        let right_tile_image = if is_stereo && self.session.display.show_spectrogram {
            let (f0, f1) = view_range_to_frame_bounds(
                self.session.display.view_range,
                art.sample_rate,
                art.frames.min(art.samples.len()),
            );
            self.bridge
                .get_or_request_tile_for_channel(
                    art,
                    right_plane.to_tile_channel(),
                    TileViewportRequest {
                        frame_start: f0,
                        frame_end: f1,
                        width: 384,
                        height: 120,
                        max_hz: self.session.display.display_max_hz,
                        scale: self.session.display.scale,
                        floor_db: self.session.display.spectrum_floor_db,
                        color_map: self.session.display.color_map,
                        resolution: self.session.display.spec_resolution,
                    },
                )
                .and_then(|tile| self.texture_cache.get_or_build(ctx, &tile))
        } else {
            None
        };

        let need_layer1 = self.layer_view_mode != LayerComparisonViewMode::CleanAfter;
        let (before_left_peaks, before_right_peaks) =
            if need_layer1 && let Some(src) = &self.session.source {
                let (bl, br, _) =
                    vectracraft_mono::visualization_stereo::measure_stereo_peaks_and_correlation(
                        &src.samples,
                        src.right_samples.as_deref(),
                        src.sample_rate,
                    );
                (Some(Arc::new(bl)), br.map(Arc::new))
            } else {
                (None, None)
            };

        let capture_meters_lr_norm =
            (self.production_workspace == ProductionWorkspace::CaptureVxd1).then(|| {
                let l_pk = art
                    .samples
                    .iter()
                    .take(2_048)
                    .map(|v| v.abs())
                    .fold(0.18_f32, f32::max)
                    .clamp(0.08, 0.98);
                let r_pk = art
                    .right_samples
                    .as_deref()
                    .unwrap_or(&art.samples)
                    .iter()
                    .take(2_048)
                    .map(|v| v.abs())
                    .fold(0.16_f32, f32::max)
                    .clamp(0.08, 0.98);
                [l_pk, r_pk]
            });

        StereoLayerCanvasOverlay {
            is_true_stereo: is_stereo,
            superimposed_waveform_over_spec: self.superimposed_spectral_canvas,
            is_heritage_luxury: is_luxury,
            active_tool: self.active_canvas_tool,
            color_map: self.session.display.color_map,
            spectrum_floor_db: self.session.display.spectrum_floor_db,
            domain: self.session.channel_domain,
            edit_target: self.session.channel_edit_target,
            right_peaks,
            right_tile_image,
            before_left_peaks,
            before_right_peaks,
            correlation: corr,
            fault_ghosts: self.session.fault_scan.ghosts.clone(),
            layer_view_mode: self.layer_view_mode,
            split_wipe_frac: self.split_wipe_frac,
            grade_nodes: self.session.grade_nodes,
            capture_meters_lr_norm,
            smart_hover_label: self.smart_pointer_hover_hint.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{
        LayerComparisonViewMode, SpectralCanvasTool, compute_serial_grade_node_pill_rects,
        compute_stereo_channel_sublanes, split_wipe_x_px,
    };
    use vectracraft_mono::app_session::{AudioOrigin, load_validated_wav_artifact};
    use vectracraft_mono::visualization::SpectrogramColorMap;

    #[test]
    fn live_two_layer_workstation_updates_live_grade_toggles_serial_nodes_and_exports_master() {
        let ((_, top_h), bot) =
            compute_stereo_channel_sublanes(20.0, 220.0, true, ChannelDomain::LeftRight);
        assert!(top_h >= 80.0 && bot.is_some());
        let cx = split_wipe_x_px(10.0, 600.0, 0.5);
        assert!(cx > 230.0 && cx < 360.0);
        let (_, node_pills) = compute_serial_grade_node_pill_rects(10.0, 20.0);
        assert_eq!(node_pills.len(), 3);

        let mut app = VectraCraftGpuiApp::new();
        assert!(app.session.display.show_bezier_pitch_overlay);
        assert_eq!(
            app.session.display.color_map,
            SpectrogramColorMap::ThermalAmber
        );
        assert_eq!(app.layer_view_mode, LayerComparisonViewMode::TwoLayerStack);
        assert_eq!(app.active_canvas_tool, SpectralCanvasTool::TimeFreqBox);
        assert_eq!(app.session.grade_nodes.active_count(), 3);

        let sr = 48_000_u32;
        let n = 12_000_usize;
        let mut left: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f64 / sr as f64;
                (0.55 * (std::f64::consts::TAU * 440.0 * t).sin()
                    + 0.06 * (std::f64::consts::TAU * 60.0 * t).sin()) as f32
            })
            .collect();
        let right: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f64 / sr as f64;
                (0.42 * (std::f64::consts::TAU * 660.0 * t).cos()) as f32
            })
            .collect();
        for v in &mut left[2_000..2_010] {
            *v = 1.0;
        }
        let tmp = std::env::temp_dir().join(format!("vc_native_layers_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let src_path = tmp.join("raw_stereo_input.wav");
        vectracraft_mono::pipeline::write_wav_planar_f32_atomic_with_hash(
            &src_path,
            sr,
            &left,
            Some(&right),
        )
        .expect("write stereo source");

        let (art, name) =
            load_validated_wav_artifact(&src_path, 1).expect("decode 2-ch stereo WAV");
        assert!(art.is_true_stereo());
        assert_eq!(art.channels, 2);
        assert_eq!(art.origin, AudioOrigin::OriginalSource);
        app.session
            .load_source_artifact(src_path.clone(), name, art);
        app.on_live_vector_grade_changed();
        let initial_live_id = app
            .session
            .live_graded_overlay
            .as_ref()
            .expect("live graded overlay built")
            .id;

        // Toggling Serial Signal Chain Node 01 immediately rebuilds the live graded stereo artifact.
        app.toggle_serial_grade_node(1);
        assert!(!app.session.grade_nodes.node1_cleanse);
        let toggled_live_id = app
            .session
            .live_graded_overlay
            .as_ref()
            .expect("rebuilt live overlay")
            .id;
        assert_ne!(initial_live_id, toggled_live_id);
        app.toggle_serial_grade_node(1);
        assert!(app.session.grade_nodes.node1_cleanse);

        app.hub.active_carrier_stereo = Some((sr, vec![0.1_f32; 100], vec![0.1_f32; 100]));
        app.apply_xlr_hiz_hum_and_whine_cleanse();
        let post_cleanse = app.session.source.as_ref().expect("source present");
        assert!(post_cleanse.is_true_stereo());
        assert_eq!(post_cleanse.frames, n);

        app.set_channel_domain(ChannelDomain::MidSideOrthonormal);
        app.set_channel_edit_target(ChannelEditTarget::RightOrSideOnly);
        app.heal_all_detected_fault_ghosts();
        assert!(app.session.dry.as_ref().is_some_and(|d| d.is_true_stereo()));

        app.session.set_selection(Some([0.04, 0.12]));
        app.session.set_marquee_hz(Some([250.0, 2_400.0]));
        app.restore_selected_2d_box_from_history();
        assert!(app.session.dry.as_ref().is_some_and(|d| d.is_true_stereo()));

        let out_master = tmp.join("delivered_master.wav");
        let (html_p, json_p) = app
            .export_master_and_receipt_to_path(&out_master)
            .expect("export master + receipt bundle");
        assert!(out_master.is_file() && html_p.is_file() && json_p.is_file());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
