// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! ArtCraft Top Title/Header Chrome (`28 x 28` `VX` Monogram Mark, macOS `76 px` Leading Inset,
//! Sidebar Toggle, `☰ Settings` Hamburger Quick-Settings Drawer, Transport Controls), Sectioned
//! Progressive-Disclosure Workstation Menu Bar, and Frozen `ShellCommandId` Doorway Dispatcher.

#![forbid(unsafe_code)]

use super::{
    ActiveWorkstationModal, HAMBURGER_QUICK_SETTINGS_SPECS, HelpAboutTab, ShellCommandId,
    StudioAction, StudioDoorwayMode, StudioVectorIcon, StudioWorkspacePage, VectraCraftGpuiApp,
    WorkspaceMenu, format_platform_chord_badge, macos_leading_traffic_light_inset_px,
    menu_entries_for_index, render_zero_copy_toolbar_pill, segmented_two_pill,
};
use crate::app::{RightDrawerMode, StudioPalette};
use crate::theme;
use craft_keymap::Platform;
use egui::{Id, Key, Order, Rect, RichText, Sense, Stroke, TextureHandle, Ui, pos2, vec2};
use vectracraft_mono::app_session::{DisplayTake, ExportTarget};

const fn menu_to_catalog_index(menu: WorkspaceMenu) -> u8 {
    match menu {
        WorkspaceMenu::File => 0,
        WorkspaceMenu::Edit => 1,
        WorkspaceMenu::View => 2,
        WorkspaceMenu::Audio => 3,
        WorkspaceMenu::Reconstruct => 4,
        WorkspaceMenu::NoteChord => 5,
        WorkspaceMenu::Region => 6,
        WorkspaceMenu::Capture => 7,
        WorkspaceMenu::Export => 8,
        WorkspaceMenu::Tools => 9,
        WorkspaceMenu::Help => 10,
    }
}

fn is_shell_command_toggle_active(app: &VectraCraftGpuiApp, cmd: ShellCommandId) -> bool {
    match cmd {
        ShellCommandId::ViewToggleWaveform => app.session.display.show_waveform,
        ShellCommandId::ViewToggleSpectrogram => app.session.display.show_spectrogram,
        ShellCommandId::ViewToggleSplitCompare => app.session.display.compare_original_and_dry,
        ShellCommandId::ViewToggleOverviewBar => app.session.display.show_overview_bar,
        ShellCommandId::ViewToggleBezierSpines => app.session.display.show_bezier_pitch_overlay,
        ShellCommandId::ViewToggle12TetGuides => app.session.display.show_piano_roll_overlay,
        ShellCommandId::ViewSetScaleLog => {
            app.session.display.scale == vectracraft_mono::visualization::FrequencyScale::Log
        }
        ShellCommandId::AudioSelectOriginal => {
            app.session.source.is_some() && app.session.display.take == DisplayTake::Original
        }
        ShellCommandId::AudioSelectVectorDry => {
            app.session.dry.is_some() && app.session.display.take == DisplayTake::Dry
        }
        ShellCommandId::AudioSelectStudioCapture => {
            app.session.capture.is_some() && app.session.display.take == DisplayTake::Capture
        }
        ShellCommandId::AudioSelectCandidatePreview => {
            app.session.candidate_preview.is_some()
                && app.session.display.take == DisplayTake::CandidatePreview
        }
        ShellCommandId::QuickToggleLeftRail => app.left_sidebar_open,
        ShellCommandId::QuickSwitchStudioTheme => {
            app.theme_mode == theme::StudioThemeMode::VxLuxuryHeritage
        }
        ShellCommandId::QuickToggleLoudnessBypass => app.hub.bypass.active,
        _ => false,
    }
}

/// ArtCraft hamburger quick-settings renderer returning `Option<ShellCommandId>` with active `✓ `
/// toggle checkmarks and platform-formatted chord badges.
fn render_hamburger_quick_settings_button(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) -> Option<ShellCommandId> {
    let mut chosen = None;
    let platform = Platform::current();
    ui.menu_button("☰", |ui| {
        ui.set_min_width(264.0);
        render_zero_copy_toolbar_pill(ui, app, palette);
        ui.separator();
        let mut last_group = "";
        for spec in HAMBURGER_QUICK_SETTINGS_SPECS {
            if spec.section_group != last_group {
                if !last_group.is_empty() {
                    ui.separator();
                }
                ui.label(
                    RichText::new(spec.section_group)
                        .size(10.5)
                        .strong()
                        .color(palette.muted),
                );
                last_group = spec.section_group;
            }
            let prefix = if is_shell_command_toggle_active(app, spec.command) {
                "✓ "
            } else {
                ""
            };
            let chord = format_platform_chord_badge(spec.shortcut_hint, platform);
            let caption = if chord.is_empty() {
                format!("{prefix}{}", spec.label)
            } else {
                format!("{prefix}{}   ({chord})", spec.label)
            };
            if ui.button(caption).on_hover_text(spec.tooltip).clicked() {
                chosen = Some(spec.command);
                ui.close();
            }
        }
    });
    chosen
}

/// Sectioned menu-panel renderer returning `Option<ShellCommandId>` with Storytold ArtCraft progressive
/// disclosure, active `✓ ` toggle checkmarks, and disabled clip guidance tooltips.
fn render_grouped_menu_panel(
    ui: &mut Ui,
    app: &VectraCraftGpuiApp,
    palette: &StudioPalette,
    open_menu: WorkspaceMenu,
    clip_loaded: bool,
) -> Option<ShellCommandId> {
    let mut chosen = None;
    let platform = Platform::current();
    let idx = menu_to_catalog_index(open_menu);
    let mut sections: Vec<&'static str> = Vec::new();
    for entry in menu_entries_for_index(idx) {
        if !sections.contains(&entry.section_group) {
            sections.push(entry.section_group);
        }
    }

    ui.horizontal_top(|ui| {
        for (sec_i, &section_title) in sections.iter().enumerate() {
            if sec_i > 0 {
                ui.separator();
            }
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(section_title)
                        .size(10.5)
                        .strong()
                        .color(palette.muted),
                );
                ui.add_space(2.0);
                for entry in
                    menu_entries_for_index(idx).filter(|e| e.section_group == section_title)
                {
                    let enabled = !entry.requires_loaded_clip || clip_loaded;
                    let prefix = if is_shell_command_toggle_active(app, entry.command) {
                        "✓ "
                    } else {
                        ""
                    };
                    let chord = format_platform_chord_badge(entry.shortcut_hint, platform);
                    let caption = if chord.is_empty() {
                        format!("{prefix}{}", entry.label)
                    } else {
                        format!("{prefix}{}  ·  {chord}", entry.label)
                    };
                    let resp = ui
                        .add_enabled(enabled, egui::Button::new(caption))
                        .on_hover_text(format!("{} [{}]", entry.tooltip, entry.dotted_keymap_id))
                        .on_disabled_hover_text("Load or record an audio clip first");
                    if resp.clicked() {
                        chosen = Some(entry.command);
                    }
                }
            });
        }
    });
    chosen
}

impl VectraCraftGpuiApp {
    /// Frozen doorway dispatcher preserving all 16 Phase-4 `scripts/verify-ui-wiring.mjs` contracts.
    pub(crate) fn execute_shell_command(&mut self, cmd: ShellCommandId, ctx: &egui::Context) {
        match cmd {
            ShellCommandId::FileOpenWav => self.trigger_open_wav_dialog(),
            ShellCommandId::FileLoadDemoRef => self.load_builtin_reference(),
            ShellCommandId::FileOpenNativeProject => self.trigger_open_project_dialog(),
            ShellCommandId::FileSaveNativeProject => self.trigger_save_project_dialog(),
            ShellCommandId::FileLoadPreset => self.trigger_load_preset_dialog(),
            ShellCommandId::FileSavePreset => self.trigger_save_preset_dialog(),
            ShellCommandId::FileCloseSession => self.request_close_session_guarded(),
            ShellCommandId::EditUndo => self.perform_undo(),
            ShellCommandId::EditRedo => self.perform_redo(),
            ShellCommandId::EditOpenPreferences => {
                self.open_workstation_modal(ActiveWorkstationModal::Preferences);
            }
            ShellCommandId::ViewToggleWaveform => self.toggle_waveform(),
            ShellCommandId::ViewToggleSpectrogram => self.toggle_spectrogram(),
            ShellCommandId::ViewToggleSplitCompare => self.toggle_compare_original_and_dry(),
            ShellCommandId::ViewToggleOverviewBar => self.toggle_overview_bar(),
            ShellCommandId::ViewToggleBezierSpines => self.toggle_bezier_pitch_overlay(),
            ShellCommandId::ViewToggle12TetGuides => self.toggle_piano_roll_overlay(),
            ShellCommandId::ViewCycleFreqScale => self.toggle_scale(),
            ShellCommandId::ViewSetScaleLog => {
                self.set_frequency_scale(vectracraft_mono::visualization::FrequencyScale::Log);
            }
            ShellCommandId::ViewCycleColorMap => self.cycle_color_map(),
            ShellCommandId::ViewBlend5050 => self.set_wave_spec_blend(0.5),
            ShellCommandId::ViewBlendPlus10 => self.step_wave_spec_blend(0.1),
            ShellCommandId::ViewFloorPlus6Db => self.step_spectrum_floor_db(6.0),
            ShellCommandId::ViewCycleMaxHz => self.cycle_display_max_hz(),
            ShellCommandId::ViewCycleFftResolution => self.cycle_spectrogram_resolution(),
            ShellCommandId::ViewFitFullClip => self.fit_timeline(),
            ShellCommandId::AudioSelectOriginal => self.select_take(DisplayTake::Original),
            ShellCommandId::AudioSelectVectorDry => self.select_take(DisplayTake::Dry),
            ShellCommandId::AudioSelectStudioCapture => self.select_take(DisplayTake::Capture),
            ShellCommandId::AudioSelectCandidatePreview => {
                self.select_take(DisplayTake::CandidatePreview);
            }
            ShellCommandId::AudioCleanseXlrHumWhine => self.apply_xlr_hiz_hum_and_whine_cleanse(),
            ShellCommandId::ReconstructSynthesizeStage1 => self.trigger_dry_regeneration(),
            ShellCommandId::ReconstructPreviewDraft => self.trigger_candidate_preview(),
            ShellCommandId::ReconstructSavePreset => self.save_current_reconstruct_preset(),
            ShellCommandId::NoteAuditionOnDry => self.audition_selected_note_on(DisplayTake::Dry),
            ShellCommandId::NoteSnap12Tet => self.snap_selected_note_to_nearest_midi(),
            ShellCommandId::NoteResetAllRefinements => self.reset_all_note_refinements(),
            ShellCommandId::RegionAuditionSpan => self.audition_selected_region(),
            ShellCommandId::RegionApplyVectorPin => self.apply_vector_touchup(),
            ShellCommandId::RegionRunStage2Surgical => self.trigger_region_edit(),
            ShellCommandId::CaptureRenderStages3To5 => self.trigger_post_dry_render(),
            ShellCommandId::CaptureOpen972MicLocker => {
                self.open_workstation_modal(ActiveWorkstationModal::MicPicker);
            }
            ShellCommandId::ExportDryWav => self.trigger_export_dialog(ExportTarget::Dry),
            ShellCommandId::Export7ContainerDualCodec => {
                self.open_workstation_modal(ActiveWorkstationModal::DualCodecExport);
            }
            ShellCommandId::ExportBlindReport => self.trigger_export_report_dialog(),
            ShellCommandId::ExportDawStemBundle => self.trigger_export_daw_dialog(),
            ShellCommandId::ToolsOpenBatchShadowMirror => {
                self.open_workstation_modal(ActiveWorkstationModal::BatchQueue);
            }
            ShellCommandId::ToolsOpenVxVoiceLab => {
                self.open_vx_voice_foundation_lab(
                    vx_voice_oem::VxFoundationLabTab::WhitePaperAndDiscovery,
                );
            }
            ShellCommandId::ToolsOpenHardware4KitHub => {
                self.open_vx_unified_hardware_and_kits_hub();
            }
            ShellCommandId::ToolsOpenOfflineUpdateAudit => {
                self.open_workstation_modal(ActiveWorkstationModal::UpdateManager);
            }
            ShellCommandId::HelpOpenStudioGuide => {
                self.open_help_modal(HelpAboutTab::WelcomeVectorConcept);
            }
            ShellCommandId::HelpOpenWhitePages => {
                self.open_help_modal(HelpAboutTab::TechnicalWhitePaper);
            }
            ShellCommandId::HelpOpenKeyboardShortcuts => {
                self.dispatch_studio_action(StudioAction::OpenShortcutOverlay);
            }
            ShellCommandId::HelpOpenAboutSheet => {
                self.open_help_modal(HelpAboutTab::AboutVectraCraft);
            }
            ShellCommandId::QuickToggleLeftRail => {
                self.left_sidebar_open = !self.left_sidebar_open;
            }
            ShellCommandId::QuickSwitchStudioTheme => {
                self.theme_mode = self.theme_mode.toggle();
                theme::apply_studio_theme(ctx, self.theme_mode);
            }
            ShellCommandId::QuickToggleLoudnessBypass => {
                self.dispatch_studio_action(StudioAction::ToggleLoudnessBypass);
            }
        }
    }

    pub(crate) fn render_artcraft_top_chrome(
        &mut self,
        ui: &mut Ui,
        palette: &StudioPalette,
        emblem_tex: Option<&TextureHandle>,
        is_playing: bool,
        playhead_secs: f64,
        duration_secs: f64,
    ) {
        let clip_loaded = duration_secs > 0.0;
        let egui_ctx = ui.ctx().clone();
        if self.open_menu.is_some() && egui_ctx.input(|inp| inp.key_pressed(Key::Escape)) {
            self.close_menu();
        }

        let mut pending_cmd: Option<ShellCommandId> = None;

        let mac_inset = macos_leading_traffic_light_inset_px();
        let wide_menus = ui.available_width() >= 1180.0;

        // Single-Row 40 px ArtCraft Application, Menu & Transport Bar (Zero Vertical Wrap)
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.5;
            ui.spacing_mut().button_padding = vec2(5.0, 2.5);
            if mac_inset > 0.0 {
                ui.add_space(mac_inset);
            }

            let (mark_rect, mark_resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
            if mark_resp.hovered() {
                ui.painter()
                    .rect_filled(mark_rect, theme::RADIUS, palette.wash_hover);
            }
            if let Some(tex) = emblem_tex {
                ui.painter().image(
                    tex.id(),
                    mark_rect.shrink(1.0),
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
                .on_hover_text({
                    let (sec, lf) = self.active_workspace.crumbs();
                    format!("VectraCraft VX Home ({sec} › {lf})")
                })
                .clicked()
            {
                self.active_workspace = StudioWorkspacePage::VectorStudio;
            }

            if ui
                .selectable_label(self.left_sidebar_open, RichText::new("◧").size(12.0))
                .on_hover_text("Toggle 232 px ArtCraft Left Workspace & Library Rail (Cmd/Ctrl+\\)")
                .clicked()
            {
                self.left_sidebar_open = !self.left_sidebar_open;
            }

            let all_menus = [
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
            ];
            if wide_menus {
                for m in all_menus {
                    let is_open = self.open_menu == Some(m);
                    if ui
                        .selectable_label(
                            is_open,
                            RichText::new(m.compact_bar_label()).size(11.0),
                        )
                        .on_hover_text(m.label())
                        .clicked()
                    {
                        self.toggle_menu(m);
                    }
                }
            } else {
                ui.menu_button(RichText::new("▾ Menus").size(11.0), |ui| {
                    for m in all_menus {
                        let is_open = self.open_menu == Some(m);
                        if ui.selectable_label(is_open, m.label()).clicked() {
                            self.toggle_menu(m);
                            ui.close();
                        }
                    }
                });
            }

            ui.separator();

            if ui
                .button(RichText::new("Demo").size(11.0))
                .on_hover_text("Load Built-In Six-Note Acoustic Calibration Reference")
                .clicked()
            {
                self.load_builtin_reference();
            }
            if ui
                .button(RichText::new("Open…").size(11.0))
                .on_hover_text("Open Mono or Stereo WAV Audio File (Cmd/Ctrl+O)")
                .clicked()
            {
                self.trigger_open_wav_dialog();
            }

            if let Some(src) = &self.session.source {
                let raw_name = self
                    .session
                    .source_path
                    .as_deref()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or_else(|| src.origin.label());
                let short_name: String = raw_name.chars().take(24).collect();
                let state_dot = if is_playing { "▶ " } else { "" };
                let dirty_mark = if self.hub.is_dirty { " •" } else { "" };
                let tab_btn = egui::Button::new(
                    RichText::new(format!("×  {state_dot}{short_name}{dirty_mark}"))
                        .size(10.8)
                        .strong()
                        .color(palette.ink_strong),
                )
                .fill(palette.panel);
                if ui
                    .add(tab_btn)
                    .on_hover_text(format!(
                        "Active audio document tab ({raw_name} · {playhead_secs:05.2}/{duration_secs:05.2}s) — click to close session cleanly"
                    ))
                    .clicked()
                {
                    self.request_close_session_guarded();
                }
            }

            ui.separator();

            // Top-Center Two-Mode Doorway: [ ★ Guided Studio | Pro Surgical ] (Zero state reset!)
            if let Some(pick_surgical) = segmented_two_pill(
                ui,
                palette,
                Some(StudioVectorIcon::Sparkles),
                "Guided Studio",
                None,
                "Pro Surgical",
                self.doorway_mode == StudioDoorwayMode::ProSurgical,
                24.0,
                "Guided Studio: De-Bake, 3-D Room & Live Polar Stage, and Constrained 972-Mic Locker",
                "Pro Surgical: Full-Bleed Spectral Canvas, 6-Tool Palette, Bezier Handles & Module Rack",
            ) {
                let next_mode = if pick_surgical {
                    StudioDoorwayMode::ProSurgical
                } else {
                    StudioDoorwayMode::GuidedStudio
                };
                self.set_studio_doorway_mode(next_mode);
            }

            ui.separator();

            // Compact 3-Mode Production Workspace Switcher (Cmd/Ctrl+1..3)
            if ui
                .selectable_label(
                    self.workspace_dropdown_open,
                    RichText::new(self.production_workspace.short_button_label())
                        .size(11.0)
                        .strong(),
                )
                .on_hover_text(
                    "Switch Production Workspace: 1 · Vector Edit (Cmd+1) | 2 · Capture VXD1 (Cmd+2) | 3 · Stage & Space (Cmd+3)",
                )
                .clicked()
            {
                self.workspace_dropdown_open = !self.workspace_dropdown_open;
                if self.workspace_dropdown_open {
                    self.open_menu = None;
                }
                self.request_repaint();
            }

            ui.separator();

            if ui
                .button(RichText::new("Commands").size(11.0))
                .on_hover_text("Open Searchable 56-Command Palette (Cmd/Ctrl+K)")
                .clicked()
            {
                self.open_workstation_modal(ActiveWorkstationModal::ShortcutOverlay);
            }

            if let Some(cmd) = render_hamburger_quick_settings_button(ui, self, palette) {
                pending_cmd = Some(cmd);
            }

            if ui
                .button(RichText::new(format!("Theme: {}", self.theme_mode.label())).size(11.0))
                .on_hover_text("Toggle between ArtCraft Classic (Obsidian/Blue) and VX Luxury Gold (Espresso/Champagne)")
                .clicked()
            {
                self.theme_mode = self.theme_mode.toggle();
                theme::apply_studio_theme(&egui_ctx, self.theme_mode);
            }

            if ui
                .button(RichText::new("White Pages & Help").size(11.0))
                .on_hover_text("Open Searchable Nine-Volume Technical White Paper & Studio Guide")
                .clicked()
            {
                self.open_help_modal(HelpAboutTab::TechnicalWhitePaper);
            }

            let drawer_active = self.right_drawer_mode == RightDrawerMode::Expanded;
            if ui
                .selectable_label(drawer_active, RichText::new("◨").size(12.0))
                .on_hover_text("Cycle Right Inspector Dock: 38 px Icon Rail · 308 px Single-Tab Drawer · 0 px Full Canvas (Tab / Cmd+I)")
                .clicked()
            {
                self.cycle_right_drawer_mode();
            }
        });

        // Floating Foreground 3-Mode Workspace Dropdown (Never pushes or shrinks the audio canvas)
        if self.workspace_dropdown_open {
            let screen = egui_ctx.content_rect();
            let drop_x = (screen.max.x - 420.0).max(mac_inset + 64.0);
            egui::Area::new(Id::new("artcraft-top-workspace-dropdown-overlay"))
                .order(Order::Foreground)
                .fixed_pos(pos2(drop_x, theme::TITLEBAR_HEIGHT_PX + 2.0))
                .show(&egui_ctx, |ui| {
                    egui::Frame::new()
                        .fill(palette.chrome)
                        .stroke(Stroke::new(1.0, palette.accent))
                        .corner_radius(theme::RADIUS)
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_min_width(276.0);
                            ui.label(
                                RichText::new("PRODUCTION WORKSPACES (CMD/CTRL+1..3)")
                                    .size(10.0)
                                    .strong()
                                    .color(palette.accent_ink),
                            );
                            ui.add_space(3.0);
                            for ws in crate::app::ProductionWorkspace::ALL {
                                let active = self.production_workspace == ws;
                                if ui
                                    .selectable_label(
                                        active,
                                        RichText::new(ws.menu_row_label()).size(11.0),
                                    )
                                    .clicked()
                                {
                                    self.set_production_workspace(ws);
                                }
                            }
                            ui.separator();
                            if ui
                                .small_button("Tools > Voice & Living OEM Kits…")
                                .clicked()
                            {
                                self.workspace_dropdown_open = false;
                                pending_cmd = Some(ShellCommandId::ToolsOpenVxVoiceLab);
                            }
                        });
                });
        }

        // Floating Foreground Cascading Menu Dropdown (Never pushes or shrinks the audio canvas)
        if let Some(open) = self.open_menu {
            egui::Area::new(Id::new("artcraft-top-cascading-menu-overlay"))
                .order(Order::Foreground)
                .fixed_pos(pos2(mac_inset + 34.0, theme::TITLEBAR_HEIGHT_PX + 2.0))
                .show(&egui_ctx, |ui| {
                    egui::Frame::new()
                        .fill(palette.chrome)
                        .stroke(Stroke::new(1.0, palette.accent))
                        .corner_radius(theme::RADIUS)
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{} Menu", open.label()))
                                        .size(11.0)
                                        .strong()
                                        .color(palette.accent_ink),
                                );
                                if ui.small_button("Close (Esc) ×").clicked() {
                                    self.close_menu();
                                }
                            });
                            ui.separator();
                            if let Some(cmd) =
                                render_grouped_menu_panel(ui, self, palette, open, clip_loaded)
                            {
                                pending_cmd = Some(cmd);
                            }
                        });
                });
        }

        if let Some(cmd) = pending_cmd {
            self.close_menu();
            self.execute_shell_command(cmd, &egui_ctx);
        }
    }
}
