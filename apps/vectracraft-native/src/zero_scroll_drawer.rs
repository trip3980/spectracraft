// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Zero-Scroll ArtCraft & VX Heritage Gold Progressive-Disclosure Chrome (`<= 24 KiB`):
//! - `ProductionWorkspace`: 3-mode top-bar `Workspace ▾` switcher (`Cmd/Ctrl+1..3`),
//! - `render_right_icon_rail`: `34 px` docked vertical Tool Palette (`⬚ ↔ ↕ ∿ ✒ ✋`) + Drawer Rack,
//! - `render_single_focus_right_drawer`: `308 px` zero-scroll Signal Chain, Categorized Processor
//!   Accordions (`Repair`, `Vector & Utility`, `Measurements`), Live Vector Grade, and Space Locker.

#![forbid(unsafe_code)]

use crate::app::{
    ActiveWorkstationModal, CMD_CLEANSE_XLR_HIZ_HUM_AND_WHINE, CMD_OPEN_VX_UNIFIED_HARDWARE_HUB,
    StudioPalette, StudioThemeMode, StudioWorkspacePage, VectraCraftGpuiApp,
    render_grade_and_bezier_tab_body, render_stage_and_space_export_strip,
};
use crate::theme;
use egui::{RichText, Stroke, Ui, vec2};
use vectracraft_mono::app_session::GradeNodeChain;
use vectracraft_mono::region_edit::RegionFixAction;
use vectracraft_mono::studio_catalog::RoomPreset;

/// Compact 3-mode production workspace switcher (`Cmd/Ctrl+1..3`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProductionWorkspace {
    /// `Cmd/Ctrl+1` (Default): live thermal spectrogram + 2-Layer waveform + Bezier curves + tool rail.
    #[default]
    VectorEdit,
    /// `Cmd/Ctrl+2`: full-height stereo canvas with left-margin L/R headroom meters + VXD1 Record drawer.
    CaptureVxd1,
    /// `Cmd/Ctrl+3`: full-height stereo canvas + 972-Mic Locker, Room, 5-Speaker & Master Export drawer.
    StageAndSpace,
}

impl ProductionWorkspace {
    pub const ALL: [Self; 3] = [Self::VectorEdit, Self::CaptureVxd1, Self::StageAndSpace];

    pub const fn menu_row_label(self) -> &'static str {
        match self {
            Self::VectorEdit => "1 · Vector Edit (Live Canvas & Bezier)",
            Self::CaptureVxd1 => "2 · Capture (VXD1 Record & XLR Shield)",
            Self::StageAndSpace => "3 · Stage & Space (Mic, Room & PA)",
        }
    }

    pub const fn short_button_label(self) -> &'static str {
        match self {
            Self::VectorEdit => "Workspace: Vector Edit ▾",
            Self::CaptureVxd1 => "Workspace: Capture ▾",
            Self::StageAndSpace => "Workspace: Stage & Space ▾",
        }
    }
}

/// Three-state progressive-disclosure mode for the right-hand tool palette & processor dock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RightDrawerMode {
    /// Narrow `34 px` vertical docked Tool Palette & Rack column (`>= 85%` canvas share).
    #[default]
    IconRail,
    /// Single-active-tab `308 px` zero-scroll processor & inspector drawer (`>= 66%` canvas share).
    Expanded,
    /// Pure full-bleed `0 px` canvas focus (`>= 88%` canvas share).
    Hidden,
}

/// Three mutually exclusive single-screen views inside the `308 px` right drawer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InspectorDrawerTab {
    #[default]
    GradeAndBezier,
    NodesAndFaults,
    StageAndSpace,
}

impl InspectorDrawerTab {
    pub const ALL: [Self; 3] = [
        Self::GradeAndBezier,
        Self::NodesAndFaults,
        Self::StageAndSpace,
    ];

    pub const fn icon_glyph(self) -> &'static str {
        match self {
            Self::GradeAndBezier => "◎",
            Self::NodesAndFaults => "⛓",
            Self::StageAndSpace => "🎙",
        }
    }

    pub const fn short_tab_label(self) -> &'static str {
        match self {
            Self::GradeAndBezier => "◎ Grade",
            Self::NodesAndFaults => "⛓ Chain",
            Self::StageAndSpace => "🎙 Space",
        }
    }

    pub const fn rail_tooltip(self) -> &'static str {
        match self {
            Self::GradeAndBezier => {
                "Live Vector Grade & Bezier: 7 Industry Profiles, Stereo Target & 4 Vector Dials"
            }
            Self::NodesAndFaults => {
                "Signal Chain & Modules: Serial Node Rack, Repair / Utility / Measurement Modules & Fault Ghosts"
            }
            Self::StageAndSpace => {
                "Stage & Space: 972-Microphone Locker, Room, 5-Speaker Check & Clean Master WAV Export"
            }
        }
    }
}

/// Mutually exclusive on-demand floating processor module window (at most one open at a time).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatingStudioModule {
    Stage1InstrumentPrior,
    ToneStemsAndVolumeV,
    Stage2SurgicalPins,
    NoteAndChordLineage,
    VxVoiceDeclipRescue,
    Stages3To5RoomRig,
    VxSystemSpineDriver,
    EarReviewAndDawExport,
    TriangulationAndLayers,
}

impl FloatingStudioModule {
    pub const fn window_title(self) -> &'static str {
        match self {
            Self::Stage1InstrumentPrior => "Stage 1 · Physical Instrument & Synthesis",
            Self::ToneStemsAndVolumeV => "Tone Stems & Volume V Body-Lift Studio",
            Self::Stage2SurgicalPins => "Stage 2 · De-Click, Healing Brush & P1..P8 Pins",
            Self::NoteAndChordLineage => "Note & Chord Bezier Pitch Refinement",
            Self::VxVoiceDeclipRescue => "VX-Voice v3.2 · C1 De-Clip & Vocal Rescue",
            Self::Stages3To5RoomRig => "Stages 3–5 · 3-Axis Mic Aim, Room & Master",
            Self::VxSystemSpineDriver => "VX-System-Spine · XLR De-Hum, VXD1 & 5-OS Driver",
            Self::EarReviewAndDawExport => "Waveform Stats, Spectrum & Stem Export",
            Self::TriangulationAndLayers => "Laws 35–44 · De-Noise, Triangulation & Flatten",
        }
    }
}

fn processor_module_trigger_row(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
    module: FloatingStudioModule,
    glyph: &str,
    row_label: &str,
) {
    let active = app.active_floating_module == Some(module);
    let btn = egui::Button::new(
        RichText::new(format!("{glyph}  {row_label}"))
            .size(10.8)
            .color(if active {
                palette.on_accent
            } else {
                palette.ink
            }),
    )
    .fill(if active {
        palette.accent
    } else {
        palette.controls
    })
    .min_size(vec2(ui.available_width(), 20.0));
    if ui
        .add(btn)
        .on_hover_text("Open single-instance floating processor inspector (Esc closes)")
        .clicked()
    {
        app.toggle_floating_studio_module(module);
    }
}

fn category_section_header(
    ui: &mut Ui,
    palette: &StudioPalette,
    open: &mut bool,
    category_title: &str,
) {
    let arrow = if *open { "▾" } else { "▸" };
    let btn = egui::Button::new(
        RichText::new(format!("{arrow} {category_title}"))
            .size(10.2)
            .strong()
            .color(palette.accent_ink),
    )
    .fill(palette.chrome)
    .min_size(vec2(ui.available_width(), 19.0));
    if ui.add(btn).clicked() {
        *open = !*open;
    }
}

impl VectraCraftGpuiApp {
    pub fn set_production_workspace(&mut self, ws: ProductionWorkspace) {
        self.production_workspace = ws;
        self.workspace_dropdown_open = false;
        self.active_workspace = StudioWorkspacePage::VectorStudio;
        match ws {
            ProductionWorkspace::VectorEdit => {
                self.inspector_tab = InspectorDrawerTab::GradeAndBezier;
                self.right_drawer_mode = RightDrawerMode::IconRail;
            }
            ProductionWorkspace::CaptureVxd1 => {
                self.inspector_tab = InspectorDrawerTab::NodesAndFaults;
                self.right_drawer_mode = RightDrawerMode::Expanded;
            }
            ProductionWorkspace::StageAndSpace => {
                self.inspector_tab = InspectorDrawerTab::StageAndSpace;
                self.right_drawer_mode = RightDrawerMode::Expanded;
            }
        }
        self.status_line = format!("Switched active workspace to {}.", ws.menu_row_label());
        self.request_repaint();
    }

    pub fn select_inspector_drawer_tab(&mut self, tab: InspectorDrawerTab) {
        if self.right_drawer_mode == RightDrawerMode::Expanded && self.inspector_tab == tab {
            self.right_drawer_mode = RightDrawerMode::IconRail;
        } else {
            self.inspector_tab = tab;
            self.right_drawer_mode = RightDrawerMode::Expanded;
        }
        self.request_repaint();
    }

    pub fn cycle_right_drawer_mode(&mut self) {
        self.right_drawer_mode = match self.right_drawer_mode {
            RightDrawerMode::IconRail => RightDrawerMode::Expanded,
            RightDrawerMode::Expanded => RightDrawerMode::Hidden,
            RightDrawerMode::Hidden => RightDrawerMode::IconRail,
        };
        if self.right_drawer_mode == RightDrawerMode::Hidden {
            self.active_floating_module = None;
        }
        self.request_repaint();
    }

    pub fn toggle_floating_studio_module(&mut self, module: FloatingStudioModule) {
        if self.active_floating_module == Some(module) {
            self.active_floating_module = None;
        } else {
            self.active_floating_module = Some(module);
        }
        self.request_repaint();
    }

    pub(crate) fn on_clip_loaded_focus_canvas(&mut self) {
        if self.auto_collapse_left_rail_on_load {
            self.left_sidebar_open = false;
        }
        self.on_live_vector_grade_changed();
    }
}
/// Render the `308 px` zero-scroll single-active-tab processor & vector grade drawer (`0 px` scroll).
pub fn render_single_focus_right_drawer(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
    let top_y = ui.cursor().min.y;
    let border_stroke = if app.theme_mode == StudioThemeMode::VxLuxuryHeritage {
        Stroke::new(1.0, palette.line_strong)
    } else {
        Stroke::new(1.0, palette.line)
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.5;
        for tab in InspectorDrawerTab::ALL {
            let active = app.inspector_tab == tab;
            if ui
                .selectable_label(
                    active,
                    RichText::new(tab.short_tab_label()).size(10.8).strong(),
                )
                .on_hover_text(tab.rail_tooltip())
                .clicked()
            {
                app.inspector_tab = tab;
                app.request_repaint();
            }
        }
        if ui
            .small_button("›")
            .on_hover_text("Collapse to 34 px Vertical Tool Palette Rail (Tab / Cmd+I)")
            .clicked()
        {
            app.right_drawer_mode = RightDrawerMode::IconRail;
            app.request_repaint();
        }
    });
    ui.separator();

    match app.inspector_tab {
        InspectorDrawerTab::GradeAndBezier => {
            render_grade_and_bezier_tab_body(ui, app, palette);
            ui.add_space(3.0);
            processor_module_trigger_row(
                ui,
                app,
                palette,
                FloatingStudioModule::Stage1InstrumentPrior,
                "🎻",
                "Stage 1 Instrument Synthesis",
            );
            ui.add_space(2.0);
            processor_module_trigger_row(
                ui,
                app,
                palette,
                FloatingStudioModule::ToneStemsAndVolumeV,
                "🎚",
                "Tone Stems & Volume V Body-Lift",
            );
            ui.add_space(2.0);
            processor_module_trigger_row(
                ui,
                app,
                palette,
                FloatingStudioModule::NoteAndChordLineage,
                "✒",
                "Bezier Pitch & Harmonic Refinement",
            );
        }
        InspectorDrawerTab::NodesAndFaults => {
            egui::Frame::new()
                .fill(palette.panel)
                .stroke(border_stroke)
                .corner_radius(theme::RADIUS)
                .inner_margin(egui::Margin::same(7))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("☰  SIGNAL CHAIN (SERIAL)")
                                .size(10.2)
                                .strong()
                                .color(palette.accent_ink),
                        );
                        ui.label(
                            RichText::new("All ▾")
                                .size(9.8)
                                .monospace()
                                .color(palette.muted),
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(3.0, 2.0);
                        for nid in GradeNodeChain::NODE_IDS {
                            let on = app.session.grade_nodes.node_enabled(nid);
                            if ui
                                .selectable_label(
                                    on,
                                    RichText::new(GradeNodeChain::pill_label(nid)).size(10.2),
                                )
                                .on_hover_text("Enable or bypass serial signal-chain node live")
                                .clicked()
                            {
                                app.toggle_serial_grade_node(nid);
                            }
                        }
                    });

                    if app.production_workspace == ProductionWorkspace::CaptureVxd1 {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(3.0, 2.0);
                            if ui.small_button("Record-Ready").clicked() {
                                app.arm_unified_recorder_ready();
                            }
                            if ui.small_button("● Record").clicked() {
                                app.start_unified_recorder_capture();
                            }
                            if ui.small_button("Punch-Out").clicked() {
                                app.punch_out_unified_recorder_to_play();
                            }
                            if ui.small_button("Seal VXD1").clicked() {
                                app.snapshot_active_clip_to_vxd1_smart_wav();
                            }
                        });
                    }

                    let active_ghosts = app
                        .session
                        .fault_scan
                        .ghosts
                        .iter()
                        .filter(|g| !g.healed)
                        .count();
                    ui.label(
                        RichText::new(format!(
                            "Faults: {} | Clips {} | Hum {:.0} dB | τ {:+} smp",
                            active_ghosts,
                            app.session.fault_scan.clipped_sample_count,
                            app.session.fault_scan.mains_hum_db,
                            app.session.fault_scan.interchannel_delay_samples
                        ))
                        .size(9.8)
                        .monospace()
                        .color(if active_ghosts > 0 {
                            palette.warning
                        } else {
                            palette.ink
                        }),
                    );
                    if active_ghosts > 0
                        && ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Heal All Detected Fault Ghosts")
                                        .size(10.5)
                                        .strong()
                                        .color(palette.on_accent),
                                )
                                .fill(palette.accent),
                            )
                            .clicked()
                    {
                        app.heal_all_detected_fault_ghosts();
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(3.0, 2.0);
                        for (act, lbl) in [
                            (RegionFixAction::HealGlitch, "Glitch"),
                            (RegionFixAction::TightenTail, "Tail"),
                            (RegionFixAction::QuietHiss, "Hiss"),
                            (RegionFixAction::NoteOnly, "Note"),
                        ] {
                            if ui
                                .selectable_label(app.session.region_edit_draft.action == act, lbl)
                                .clicked()
                            {
                                app.set_region_action(act);
                            }
                        }
                        if ui.small_button("Pin").clicked() {
                            app.apply_vector_touchup();
                        }
                    });
                });

            ui.add_space(3.0);
            let mut r_open = app.module_sections_open[0];
            category_section_header(ui, palette, &mut r_open, "Repair");
            app.module_sections_open[0] = r_open;
            if r_open {
                processor_module_trigger_row(
                    ui,
                    app,
                    palette,
                    FloatingStudioModule::Stage2SurgicalPins,
                    "⚡",
                    "De-click & Regional Healing",
                );
                processor_module_trigger_row(
                    ui,
                    app,
                    palette,
                    FloatingStudioModule::VxVoiceDeclipRescue,
                    "⨅",
                    "De-clip & Vocal Rescue",
                );
                processor_module_trigger_row(
                    ui,
                    app,
                    palette,
                    FloatingStudioModule::VxSystemSpineDriver,
                    "⌁",
                    "De-hum (50/60 Hz & USB Shield)",
                );
                processor_module_trigger_row(
                    ui,
                    app,
                    palette,
                    FloatingStudioModule::TriangulationAndLayers,
                    "≋",
                    "Voice & Room De-noise",
                );
            }

            let mut u_open = app.module_sections_open[1];
            category_section_header(ui, palette, &mut u_open, "Utility & Vector");
            app.module_sections_open[1] = u_open;
            if u_open {
                processor_module_trigger_row(
                    ui,
                    app,
                    palette,
                    FloatingStudioModule::ToneStemsAndVolumeV,
                    "⇕",
                    "Gain, Body-Lift & Stems",
                );
                processor_module_trigger_row(
                    ui,
                    app,
                    palette,
                    FloatingStudioModule::NoteAndChordLineage,
                    "✒",
                    "Bezier Pitch & Phase Alignment",
                );
            }

            let mut m_open = app.module_sections_open[2];
            category_section_header(ui, palette, &mut m_open, "Measurements");
            app.module_sections_open[2] = m_open;
            if m_open {
                processor_module_trigger_row(
                    ui,
                    app,
                    palette,
                    FloatingStudioModule::EarReviewAndDawExport,
                    "📊",
                    "Waveform Stats, Spectrum & Markers",
                );
            }
        }
        InspectorDrawerTab::StageAndSpace => {
            egui::Frame::new()
                .fill(palette.panel)
                .stroke(border_stroke)
                .corner_radius(theme::RADIUS)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("MICROPHONE LOCKER, ROOM & 96 KHZ PA")
                            .size(theme::HUD_SIZE_PX)
                            .strong()
                            .color(palette.accent_ink),
                    );
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .selectable_label(app.session.mic_enabled, "Stage 3 Mic")
                            .clicked()
                        {
                            app.toggle_mic_stage();
                        }
                        if ui
                            .selectable_label(app.session.room_enabled, "Stage 4 Room")
                            .clicked()
                        {
                            app.toggle_room_stage();
                        }
                        if ui
                            .selectable_label(app.session.plugin_slot.enabled, "Stage 5 Bus")
                            .clicked()
                        {
                            app.toggle_plugin_stage();
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        for (preset, tag) in [
                            (RoomPreset::Direct, "Direct"),
                            (RoomPreset::Small, "Small"),
                            (RoomPreset::Medium, "Medium"),
                            (RoomPreset::Large, "Large"),
                        ] {
                            if ui.small_button(tag).clicked() {
                                app.set_room_preset(preset);
                            }
                        }
                        if ui.small_button("972-Mic Picker…").clicked() {
                            app.open_workstation_modal(ActiveWorkstationModal::MicPicker);
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .small_button("Cleanse XLR/Hi-Z Hum")
                            .on_hover_text(CMD_CLEANSE_XLR_HIZ_HUM_AND_WHINE)
                            .clicked()
                        {
                            app.apply_xlr_hiz_hum_and_whine_cleanse();
                        }
                        if ui
                            .small_button("Hardware Hub…")
                            .on_hover_text(CMD_OPEN_VX_UNIFIED_HARDWARE_HUB)
                            .clicked()
                        {
                            app.open_vx_unified_hardware_and_kits_hub();
                        }
                    });
                    if ui
                        .add_enabled(
                            app.session.dry.is_some(),
                            egui::Button::new("Render Stages 3–5 Studio Capture"),
                        )
                        .clicked()
                    {
                        app.trigger_post_dry_render();
                    }
                    ui.separator();
                    render_stage_and_space_export_strip(ui, app, palette);
                });
            ui.add_space(3.0);
            processor_module_trigger_row(
                ui,
                app,
                palette,
                FloatingStudioModule::Stages3To5RoomRig,
                "🎙",
                "3-Axis Mic Aim, Acoustic Room & Bus",
            );
            ui.add_space(2.0);
            processor_module_trigger_row(
                ui,
                app,
                palette,
                FloatingStudioModule::VxSystemSpineDriver,
                "🔊",
                "System Spine, VXD1 & 5-OS Driver",
            );
            ui.add_space(2.0);
            processor_module_trigger_row(
                ui,
                app,
                palette,
                FloatingStudioModule::EarReviewAndDawExport,
                "📦",
                "Ear Review & Multitrack Stem Export",
            );
        }
    }

    let bottom_y = ui.cursor().min.y;
    app.last_right_drawer_content_height_px = (bottom_y - top_y).max(0.0);
}
