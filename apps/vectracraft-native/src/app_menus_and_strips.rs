// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! ArtCraft Top Title/Header Chrome (`28 x 28` `VX` Monogram Mark, Sidebar Toggle, Theme Toggle,
//! Transport Controls), 11-Category Cascading Workstation Menu Bar, and Cursor Readout Strip.

#![forbid(unsafe_code)]

use super::{
    ActiveWorkstationModal, HelpAboutTab, StudioAction, StudioWorkspacePage, VectraCraftGpuiApp,
    WorkspaceMenu, render_zero_copy_toolbar_pill,
};
use crate::app::StudioPalette;
use crate::theme;
use egui::{Rect, RichText, Sense, Stroke, TextureHandle, Ui, pos2, vec2};
use vectracraft_mono::app_session::{DisplayTake, ExportTarget};

impl VectraCraftGpuiApp {
    pub(crate) fn render_artcraft_top_chrome(
        &mut self,
        ui: &mut Ui,
        palette: &StudioPalette,
        emblem_tex: Option<&TextureHandle>,
        is_playing: bool,
        playhead_secs: f64,
        duration_secs: f64,
    ) {
        // Row 1: ArtCraft Shell Bar (28x28 VX Monogram mark + Sidebar Toggle + Breadcrumb + Transport + Theme Switch)
        ui.horizontal_wrapped(|ui| {
            let (mark_rect, mark_resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
            if mark_resp.hovered() {
                ui.painter()
                    .rect_filled(mark_rect, theme::RADIUS, palette.wash_hover);
            }
            if let Some(tex) = emblem_tex {
                ui.painter().image(
                    tex.id(),
                    mark_rect.shrink(1.5),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                ui.painter().rect_stroke(
                    mark_rect.shrink(2.0),
                    theme::RADIUS,
                    Stroke::new(1.0, palette.accent),
                    egui::StrokeKind::Inside,
                );
            }
            if mark_resp
                .on_hover_text("VectraCraft VX Home (Vector Studio)")
                .clicked()
            {
                self.active_workspace = StudioWorkspacePage::VectorStudio;
            }

            if ui
                .selectable_label(self.left_sidebar_open, "☰ Rail")
                .on_hover_text("Toggle ArtCraft Left Workspace Rail")
                .clicked()
            {
                self.left_sidebar_open = !self.left_sidebar_open;
            }

            let (section, leaf) = self.active_workspace.crumbs();
            ui.label(RichText::new(section).size(11.0).monospace().color(palette.muted));
            ui.label(RichText::new("›").size(11.0).color(palette.dim));
            ui.label(
                RichText::new(leaf)
                    .size(11.5)
                    .strong()
                    .monospace()
                    .color(palette.accent_ink),
            );

            ui.separator();

            if ui.button("Demo Ref").clicked() {
                self.load_builtin_reference();
            }
            if ui.button("Open WAV…").clicked() {
                self.trigger_open_wav_dialog();
            }

            let play_lbl = if is_playing { "⏸ Pause" } else { "▶ Play" };
            let play_btn = egui::Button::new(
                RichText::new(play_lbl).strong().color(palette.on_accent),
            )
            .fill(palette.accent);
            if ui.add(play_btn).clicked() {
                self.toggle_playback();
            }
            if ui.button("⏹ Stop").clicked() {
                self.stop_playback();
                self.stop_unified_recorder_bus();
            }
            if ui
                .button(format!(
                    "● Rec ({:?})",
                    self.hub.vx_system_spine_hub.record_transport_phase
                ))
                .on_hover_text("Arm / Start VXD1 Power-Loss-Safe Recording")
                .clicked()
            {
                self.arm_unified_recorder_ready();
                self.start_unified_recorder_capture();
            }

            ui.label(
                RichText::new(format!("{playhead_secs:05.2}s / {duration_secs:05.2}s"))
                    .size(11.5)
                    .monospace()
                    .color(palette.ink),
            );

            render_zero_copy_toolbar_pill(ui, self, palette);

            if ui
                .button(format!("Theme: {}", self.theme_mode.label()))
                .on_hover_text("Toggle between ArtCraft Classic (Obsidian/Blue) and VX Luxury Gold (Espresso/Champagne)")
                .clicked()
            {
                self.theme_mode = self.theme_mode.toggle();
                theme::apply_studio_theme(ui.ctx(), self.theme_mode);
            }

            if ui.button("White Pages & Help").clicked() {
                self.open_help_modal(HelpAboutTab::TechnicalWhitePaper);
            }
        });

        ui.separator();

        // Row 2: 11-Category Cascading Workstation Menu Bar
        ui.horizontal_wrapped(|ui| {
            for m in [
                WorkspaceMenu::File,
                WorkspaceMenu::Edit,
                WorkspaceMenu::View,
                WorkspaceMenu::Audio,
                WorkspaceMenu::Reconstruct,
                WorkspaceMenu::NoteChord,
                WorkspaceMenu::Region,
                WorkspaceMenu::Capture,
                WorkspaceMenu::Export,
                WorkspaceMenu::Tools,
                WorkspaceMenu::Help,
            ] {
                let is_open = self.open_menu == Some(m);
                if ui.selectable_label(is_open, m.label()).clicked() {
                    self.toggle_menu(m);
                }
            }
            if self.open_menu.is_some() && ui.small_button("Close Menu ×").clicked() {
                self.close_menu();
            }
        });

        if let Some(open) = self.open_menu {
            egui::Frame::new()
                .fill(palette.panel)
                .stroke(Stroke::new(1.0, palette.accent))
                .corner_radius(theme::RADIUS)
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| match open {
                        WorkspaceMenu::File => {
                            if ui.button("Open WAV…").clicked() {
                                self.close_menu();
                                self.trigger_open_wav_dialog();
                            }
                            if ui.button("Load Six-Note Demo Ref").clicked() {
                                self.close_menu();
                                self.load_builtin_reference();
                            }
                            if ui.button("Open Native Project…").clicked() {
                                self.close_menu();
                                self.trigger_open_project_dialog();
                            }
                            if ui.button("Save Native Project…").clicked() {
                                self.close_menu();
                                self.trigger_save_project_dialog();
                            }
                            if ui.button("Load Preset…").clicked() {
                                self.close_menu();
                                self.trigger_load_preset_dialog();
                            }
                            if ui.button("Save Preset…").clicked() {
                                self.close_menu();
                                self.trigger_save_preset_dialog();
                            }
                            if ui.button("Close Session").clicked() {
                                self.close_menu();
                                self.request_close_session_guarded();
                            }
                        }
                        WorkspaceMenu::Edit => {
                            if ui.button("Undo (Cmd/Ctrl+Z)").clicked() {
                                self.close_menu();
                                self.perform_undo();
                            }
                            if ui.button("Redo (Cmd/Ctrl+Shift+Z)").clicked() {
                                self.close_menu();
                                self.perform_redo();
                            }
                            if ui.button("Preferences (Cmd/Ctrl+,)").clicked() {
                                self.close_menu();
                                self.open_workstation_modal(ActiveWorkstationModal::Preferences);
                            }
                        }
                        WorkspaceMenu::View => {
                            if ui.button("Toggle Waveform").clicked() {
                                self.close_menu();
                                self.toggle_waveform();
                            }
                            if ui.button("Toggle Spectrogram").clicked() {
                                self.close_menu();
                                self.toggle_spectrogram();
                            }
                            if ui.button("Toggle Split Original vs Dry").clicked() {
                                self.close_menu();
                                self.toggle_compare_original_and_dry();
                            }
                            if ui.button("Cycle Frequency Scale").clicked() {
                                self.close_menu();
                                self.toggle_scale();
                            }
                            if ui.button("Cycle Color Map").clicked() {
                                self.close_menu();
                                self.cycle_color_map();
                            }
                            if ui.button("Toggle Overview Scrub Bar").clicked() {
                                self.close_menu();
                                self.toggle_overview_bar();
                            }
                            if ui.button("Toggle Bezier Pitch Spines").clicked() {
                                self.close_menu();
                                self.toggle_bezier_pitch_overlay();
                            }
                            if ui.button("Toggle 12-TET Guides").clicked() {
                                self.close_menu();
                                self.toggle_piano_roll_overlay();
                            }
                            if ui.button("Scale: Log").clicked() {
                                self.close_menu();
                                self.set_frequency_scale(
                                    vectracraft_mono::visualization::FrequencyScale::Log,
                                );
                            }
                            if ui.button("Blend 50/50").clicked() {
                                self.close_menu();
                                self.set_wave_spec_blend(0.5);
                            }
                            if ui.button("Blend +10%").clicked() {
                                self.close_menu();
                                self.step_wave_spec_blend(0.1);
                            }
                            if ui.button("Floor +6 dB").clicked() {
                                self.close_menu();
                                self.step_spectrum_floor_db(6.0);
                            }
                            if ui.button("Cycle Max Hz").clicked() {
                                self.close_menu();
                                self.cycle_display_max_hz();
                            }
                            if ui.button("Cycle FFT Resolution").clicked() {
                                self.close_menu();
                                self.cycle_spectrogram_resolution();
                            }
                            if ui.button("Fit Full Clip (0)").clicked() {
                                self.close_menu();
                                self.fit_timeline();
                            }
                        }
                        WorkspaceMenu::Audio => {
                            for (tk, lbl) in [
                                (DisplayTake::Original, "1 · Original Reference"),
                                (DisplayTake::Dry, "2 · Stage-1 Vector Dry"),
                                (DisplayTake::Capture, "3 · Stages 3-5 Capture"),
                                (DisplayTake::CandidatePreview, "4 · Candidate Preview"),
                            ] {
                                if ui.button(lbl).clicked() {
                                    self.close_menu();
                                    self.select_take(tk);
                                }
                            }
                            if ui.button("Cleanse XLR/Hi-Z Hum & Whine").clicked() {
                                self.close_menu();
                                self.apply_xlr_hiz_hum_and_whine_cleanse();
                            }
                        }
                        WorkspaceMenu::Reconstruct => {
                            if ui.button("Synthesize Stage 1 Vector Dry").clicked() {
                                self.close_menu();
                                self.trigger_dry_regeneration();
                            }
                            if ui.button("Preview Reconstruct Draft").clicked() {
                                self.close_menu();
                                self.trigger_candidate_preview();
                            }
                            if ui.button("Save Reconstruct Preset").clicked() {
                                self.close_menu();
                                self.save_current_reconstruct_preset();
                            }
                        }
                        WorkspaceMenu::NoteChord => {
                            if ui.button("Audition Note on Dry").clicked() {
                                self.close_menu();
                                self.audition_selected_note_on(DisplayTake::Dry);
                            }
                            if ui.button("Snap Note 12-TET").clicked() {
                                self.close_menu();
                                self.snap_selected_note_to_nearest_midi();
                            }
                            if ui.button("Reset All Note Refinements").clicked() {
                                self.close_menu();
                                self.reset_all_note_refinements();
                            }
                        }
                        WorkspaceMenu::Region => {
                            if ui.button("Audition Selected Span").clicked() {
                                self.close_menu();
                                self.audition_selected_region();
                            }
                            if ui.button("Apply Vector Touch-Up Pin").clicked() {
                                self.close_menu();
                                self.apply_vector_touchup();
                            }
                            if ui.button("Run Stage 2 Surgical Edit").clicked() {
                                self.close_menu();
                                self.trigger_region_edit();
                            }
                        }
                        WorkspaceMenu::Capture => {
                            if ui.button("Render Stages 3–5 Capture").clicked() {
                                self.close_menu();
                                self.trigger_post_dry_render();
                            }
                            if ui.button("972-Microphone Locker…").clicked() {
                                self.close_menu();
                                self.open_workstation_modal(ActiveWorkstationModal::MicPicker);
                            }
                        }
                        WorkspaceMenu::Export => {
                            if ui.button("Export Dry WAV…").clicked() {
                                self.close_menu();
                                self.trigger_export_dialog(ExportTarget::Dry);
                            }
                            if ui.button("Export 7-Container Dual-Codec…").clicked() {
                                self.close_menu();
                                self.open_workstation_modal(
                                    ActiveWorkstationModal::DualCodecExport,
                                );
                            }
                            if ui.button("Export Blind PDF/MD Report…").clicked() {
                                self.close_menu();
                                self.trigger_export_report_dialog();
                            }
                            if ui.button("Export DAW Vector-Stem Bundle…").clicked() {
                                self.close_menu();
                                self.trigger_export_daw_dialog();
                            }
                        }
                        WorkspaceMenu::Tools => {
                            if ui.button("Laws 31–34 Batch & Shadow-Mirror…").clicked() {
                                self.close_menu();
                                self.open_workstation_modal(ActiveWorkstationModal::BatchQueue);
                            }
                            if ui.button("VX-Voice v3.2 Foundation Lab…").clicked() {
                                self.close_menu();
                                self.open_vx_voice_foundation_lab(
                                    vx_voice_oem::VxFoundationLabTab::WhitePaperAndDiscovery,
                                );
                            }
                            if ui.button("VX Hardware & Living 4-Kit Hub…").clicked() {
                                self.close_menu();
                                self.open_vx_unified_hardware_and_kits_hub();
                            }
                            if ui.button("Offline Pin & Update Audit…").clicked() {
                                self.close_menu();
                                self.open_workstation_modal(ActiveWorkstationModal::UpdateManager);
                            }
                        }
                        WorkspaceMenu::Help => {
                            if ui.button("Studio Guide").clicked() {
                                self.close_menu();
                                self.open_help_modal(HelpAboutTab::WelcomeVectorConcept);
                            }
                            if ui.button("Nine-Volume White Pages").clicked() {
                                self.close_menu();
                                self.open_help_modal(HelpAboutTab::TechnicalWhitePaper);
                            }
                            if ui.button("Keyboard Shortcuts (?)").clicked() {
                                self.close_menu();
                                self.dispatch_studio_action(StudioAction::OpenShortcutOverlay);
                            }
                            if ui.button("About VectraCraft VX & ArtCraft").clicked() {
                                self.close_menu();
                                self.open_help_modal(HelpAboutTab::AboutVectraCraft);
                            }
                        }
                    });
                });
        }
    }

    pub(crate) fn render_cursor_and_take_strip(
        &mut self,
        ui: &mut Ui,
        palette: &StudioPalette,
        nyquist_text: &str,
        peak_text: &str,
    ) {
        ui.horizontal_wrapped(|ui| {
            for (tk, lbl) in [
                (DisplayTake::Original, "1 · Original"),
                (DisplayTake::Dry, "2 · Vector Dry"),
                (DisplayTake::Capture, "3 · Studio Capture"),
                (DisplayTake::CandidatePreview, "4 · Draft Preview"),
            ] {
                let active = self.session.display.take == tk;
                if ui.selectable_label(active, lbl).clicked() {
                    self.select_take(tk);
                }
            }
            if ui
                .selectable_label(
                    self.session.display.compare_original_and_dry,
                    "Split Compare",
                )
                .clicked()
            {
                self.toggle_compare_original_and_dry();
            }
            if ui.small_button("Zoom +").clicked() {
                self.zoom_timeline(0.65);
            }
            if ui.small_button("Zoom -").clicked() {
                self.zoom_timeline(1.5);
            }
            if ui.small_button("Fit").clicked() {
                self.fit_timeline();
            }

            ui.separator();
            ui.label(
                RichText::new(format!("{nyquist_text}  |  Peak {peak_text}"))
                    .size(11.0)
                    .monospace()
                    .color(palette.muted),
            );
            if let Some((aid, [a0, a1])) = self.transport.last_audition_request() {
                ui.label(
                    RichText::new(format!("Audition #{aid} [{a0:.2}s..{a1:.2}s]"))
                        .size(10.5)
                        .monospace()
                        .color(palette.dim),
                );
            }
            if let Some(ro) = &self.cursor_readout {
                let hz_str = ro
                    .freq_hz
                    .map_or_else(|| "-- Hz".to_owned(), |f| format!("{f:.1} Hz"));
                ui.label(
                    RichText::new(format!(
                        "Cursor {:.3}s · {} · Local RMS {:.1} dBFS",
                        ro.time_s, hz_str, ro.window_rms_dbfs
                    ))
                    .size(11.0)
                    .monospace()
                    .color(palette.accent_ink),
                );
            }
        });
    }
}
