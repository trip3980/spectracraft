// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Core Workstation Modal Dispatcher, Storytold `craft-quit` Dirty-Close Guard, and
//! `Preferences` / `UpdateManager` / `BatchQueue` / `SamplerImport` / `DualCodecExport` /
//! `MicPicker` Sheets (`<= 24 KiB` single-role cartridge).

#![forbid(unsafe_code)]

use super::{
    ActiveWorkstationModal, ExportContainerChoice, PendingDirtyCloseTarget,
    render_vx_unified_hardware_and_kits_hub_modal_body, render_vx_voice_foundation_lab_modal_body,
};
use crate::app::{
    PaletteCommandRow, ShellCommandId, StudioPalette, ToastSeverity, VectraCraftGpuiApp,
    collect_filtered_command_palette_rows,
};
use crate::theme;
use craft_keymap::Platform;
use craft_quit::{CloseAnswer, CloseGuard, CloseScope, GuardStep};
use egui::{Context as EguiContext, Key, Modifiers, RichText, ScrollArea, Ui, vec2};
use vectracraft_mono::rosetta_swatches::ExportTier;

fn render_inline_command_palette_and_shortcuts(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
    let egui_ctx = ui.ctx().clone();
    if egui_ctx.input_mut(|inp| inp.consume_key(Modifiers::NONE, Key::Escape)) {
        app.close_workstation_modal();
        return;
    }

    ui.label(
        RichText::new(
            "CREATOR-FREE & VECTOR EXCHANGE LICENSING (VCSAL-1.0) · STORYTOLD 56-COMMAND PALETTE & RFC-0029 SHORTCUTS",
        )
        .strong()
        .color(palette.accent_ink),
    );
    ui.horizontal(|ui| {
        ui.label("Search 56 Commands:");
        if ui
            .text_edit_singleline(&mut app.hub.command_palette_query)
            .changed()
        {
            app.hub.command_palette_selected_idx = 0;
        }
        if !app.hub.command_palette_query.is_empty() && ui.small_button("Clear").clicked() {
            app.hub.command_palette_query.clear();
            app.hub.command_palette_selected_idx = 0;
        }
    });

    let rows: Vec<PaletteCommandRow> =
        collect_filtered_command_palette_rows(&app.hub.command_palette_query, Platform::current());
    if rows.is_empty() {
        app.hub.command_palette_selected_idx = 0;
    } else if app.hub.command_palette_selected_idx >= rows.len() {
        app.hub.command_palette_selected_idx = rows.len() - 1;
    }

    let step_down = egui_ctx.input_mut(|inp| inp.consume_key(Modifiers::NONE, Key::ArrowDown));
    let step_up = egui_ctx.input_mut(|inp| inp.consume_key(Modifiers::NONE, Key::ArrowUp));
    let enter_pressed = egui_ctx.input_mut(|inp| inp.consume_key(Modifiers::NONE, Key::Enter));
    if !rows.is_empty() {
        if step_down {
            app.hub.command_palette_selected_idx =
                (app.hub.command_palette_selected_idx + 1) % rows.len();
        } else if step_up {
            app.hub.command_palette_selected_idx = if app.hub.command_palette_selected_idx == 0 {
                rows.len() - 1
            } else {
                app.hub.command_palette_selected_idx - 1
            };
        }
    }

    let clip_loaded = app.session.source.is_some();
    let mut chosen: Option<(ShellCommandId, String)> = None;
    if enter_pressed
        && let Some(sel_row) = rows.get(app.hub.command_palette_selected_idx)
        && (!sel_row.requires_loaded_clip || clip_loaded)
    {
        chosen = Some((sel_row.command, sel_row.label.clone()));
    }

    ui.label(
        RichText::new(format!(
            "{} matching command(s) — ArrowUp/ArrowDown to select, Enter or click to execute",
            rows.len()
        ))
        .size(11.0)
        .color(palette.muted),
    );
    for (idx, row) in rows.iter().enumerate() {
        let enabled = !row.requires_loaded_clip || clip_loaded;
        let is_selected = idx == app.hub.command_palette_selected_idx;
        let caption = if row.chord_badge.is_empty() {
            format!("{}  ·  {}", row.section_group, row.label)
        } else {
            format!(
                "{}  ·  {}   [{}]",
                row.section_group, row.label, row.chord_badge
            )
        };
        let resp = ui
            .add_enabled(enabled, egui::Button::selectable(is_selected, caption))
            .on_hover_text(&row.dotted_id)
            .on_disabled_hover_text("Load or record an audio clip first");
        if resp.clicked() {
            chosen = Some((row.command, row.label.clone()));
        }
    }

    if let Some((cmd, label)) = chosen {
        app.close_workstation_modal();
        app.execute_shell_command(cmd, &egui_ctx);
        app.hub
            .toasts
            .push_toast(ToastSeverity::Info, format!("Command Palette: {label}"));
        return;
    }

    ui.separator();
    for line in [
        "Space — Toggle Authoritative Transport Play / Pause",
        "B — Toggle Loudness-Matched Instant A/B Bypass",
        "? or Cmd/Ctrl + K — Open Searchable 56-Command Palette & Shortcut Overlay",
        "Cmd/Ctrl + , — Open Workstation Preferences & Theme Switcher",
        "Cmd/Ctrl + Z / Shift + Z — 64-Step Deterministic Undo / Redo",
        "1 / 2 / 3 / 4 — Switch Original / Vector Dry / Capture / Preview Take",
        "= / - / 0 — Zoom Timeline In / Out / Fit Full Clip",
        "F1 — Open Studio Guide, Searchable White Pages & About",
    ] {
        ui.label(RichText::new(line).size(11.5).monospace());
    }
}

/// Renders whichever `ActiveWorkstationModal` sheet is currently active.
pub fn render_active_workstation_modal(
    ctx: &EguiContext,
    app: &mut VectraCraftGpuiApp,
    modal: ActiveWorkstationModal,
    palette: &StudioPalette,
) {
    let title = match modal {
        ActiveWorkstationModal::Preferences => "WORKSTATION PREFERENCES & PERSISTENT SETTINGS",
        ActiveWorkstationModal::UpdateManager => "CONTROLLED OFFLINE-FIRST PIN & RELEASE CHECK",
        ActiveWorkstationModal::BatchQueue => "LAWS 31–34 BATCH QUEUE & SHADOW-MIRROR VAULT",
        ActiveWorkstationModal::SamplerImport => {
            "CLEAN-ROOM SAMPLER IMPORT & 0-FD .DSLIBRARY MOUNT"
        }
        ActiveWorkstationModal::DualCodecExport => {
            "7-CONTAINER DUAL-CODEC & 3-TIER DRM-FREE EXPORT"
        }
        ActiveWorkstationModal::MicPicker => "SEARCHABLE 972-MICROPHONE STUDIO LOCKER",
        ActiveWorkstationModal::ShortcutOverlay => "RFC-0029 KEYBOARD SHORTCUT & COMMAND PALETTE",
        ActiveWorkstationModal::DirtyCloseConfirm => "UNSAVED VECTOR EDITS — CONFIRM CLOSE",
        ActiveWorkstationModal::VxVoiceFoundationLab => {
            "VX-VOICE v3.2 FOUNDATION LAB & LISTENING REELS"
        }
        ActiveWorkstationModal::VxUnifiedHardwareAndKitsHub => {
            "VX UNIFIED SYSTEM SPINE & LIVING 4-KIT OEM HUB"
        }
    };

    let mut open_flag = true;
    egui::Window::new(title)
        .open(&mut open_flag)
        .collapsible(false)
        .resizable(true)
        .default_width(740.0)
        .default_height(520.0)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ScrollArea::vertical()
                .id_salt(("workstation-modal-scroll", title))
                .show(ui, |ui| match modal {
                    ActiveWorkstationModal::Preferences => {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Theme:");
                            for mode in [
                                theme::StudioThemeMode::ArtCraftClassic,
                                theme::StudioThemeMode::VxLuxuryHeritage,
                            ] {
                                if ui
                                    .selectable_label(app.theme_mode == mode, mode.label())
                                    .clicked()
                                {
                                    app.theme_mode = mode;
                                    theme::apply_studio_theme(ui.ctx(), mode);
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            for sr in [44_100_u32, 48_000, 96_000] {
                                let active = app.hub.preferred_sample_rate_hz == sr;
                                if ui
                                    .selectable_label(
                                        active,
                                        format!("{:.1} kHz", sr as f64 / 1000.0),
                                    )
                                    .clicked()
                                {
                                    app.hub.preferred_sample_rate_hz = sr;
                                }
                            }
                        });
                        ui.checkbox(
                            &mut app.hub.prefs_draft.workspace.show_waveform,
                            "Show Waveform Lane",
                        );
                        ui.checkbox(
                            &mut app.hub.prefs_draft.workspace.show_spectrogram,
                            "Show Spectrogram Lane",
                        );
                        ui.checkbox(
                            &mut app.hub.prefs_draft.workspace.show_piano_roll_overlay,
                            "Show 12-TET Octave Guide Lines",
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Save Preferences").clicked() {
                                app.apply_and_save_preferences();
                            }
                            if ui.button("Reset Defaults").clicked() {
                                app.reset_preferences_to_defaults();
                            }
                        });
                    }
                    ActiveWorkstationModal::UpdateManager => {
                        ui.label(RichText::new(&app.hub.update_status_note).color(palette.ink));
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Audit Offline Pins").clicked() {
                                app.trigger_update_check(false);
                            }
                            if ui.button("Check Releases Online").clicked() {
                                app.trigger_update_check(true);
                            }
                            if ui.button("Stage Lockfile Later").clicked() {
                                app.stage_update_download_later();
                            }
                            if ui.button("Dismiss Notice").clicked() {
                                app.dismiss_update_not_now();
                            }
                        });
                    }
                    ActiveWorkstationModal::BatchQueue => {
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Enqueue Active Take & Run Batch").clicked() {
                                app.enqueue_current_take_and_run_batch();
                            }
                            if ui.button("Mode: Mirrored Folder").clicked() {
                                app.set_batch_shadow_mirror_mode(0);
                            }
                            if ui.button("Mode: .vcpack Vault").clicked() {
                                app.set_batch_shadow_mirror_mode(1);
                            }
                            if ui.button("Mode: Hybrid Pocket").clicked() {
                                app.set_batch_shadow_mirror_mode(2);
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui.small_button("Pick Source Folder").clicked() {
                                app.pick_shadow_mirror_source_folder();
                            }
                            if ui.small_button("Pick Output Folder").clicked() {
                                app.pick_shadow_mirror_output_folder();
                            }
                            if ui.small_button("Run Shadow Mirror").clicked() {
                                app.run_batch_shadow_mirror_job();
                            }
                            if ui.small_button("Verify First Entry").clicked() {
                                app.verify_first_shadow_mirror_entry();
                            }
                            if ui.small_button("Toggle .vcs1/.vcvec").clicked() {
                                app.toggle_shadow_mirror_vector_extension();
                            }
                            if ui.small_button("Strip Hybrid Pockets").clicked() {
                                app.strip_hybrid_pockets_in_output_folder();
                            }
                        });
                        ui.label(
                            RichText::new(&app.hub.shadow_mirror_status)
                                .size(11.0)
                                .color(palette.muted),
                        );
                        for row in &app.hub.batch_queue {
                            ui.label(
                                RichText::new(format!(
                                    "{} · {} Hz · healed {}/{} · gate={} · receipt={} · {}",
                                    row.path.display(),
                                    row.sample_rate,
                                    row.micro_dropouts_healed,
                                    row.micro_dropouts_detected,
                                    row.passed_perceptual_gate,
                                    row.receipt.is_some(),
                                    row.verdict_badge
                                ))
                                .size(11.0)
                                .monospace(),
                            );
                        }
                    }
                    ActiveWorkstationModal::SamplerImport => {
                        ui.label(
                            "Clean-room open sampler importer (.dslibrary, .dspreset, .sfz, .sf2, .exs). DRM-encrypted .dsproduct monoliths are explicitly refused under VCSAL-1.0.",
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Open Sampler Patch / Archive…").clicked() {
                                app.trigger_sampler_file_picker();
                            }
                            if ui.button("Mount Loose WAV Folder (0-FD)").clicked() {
                                app.trigger_mount_loose_folder_zero_copy();
                            }
                            if ui.button("Run 0-FD .dslibrary Self-Test").clicked() {
                                app.run_zero_handle_dslibrary_selftest();
                            }
                        });
                        if let Some(sum) = &app.hub.last_sampler_import {
                            ui.label(
                                RichText::new(format!(
                                    "{} [{}] ({} zones, {} healed) — {}",
                                    sum.source_name,
                                    sum.format_label,
                                    sum.zone_count,
                                    sum.healed_binding_count,
                                    sum.detail
                                ))
                                .color(if sum.drm_refused {
                                    palette.bad
                                } else {
                                    palette.ink
                                }),
                            );
                        }
                    }
                    ActiveWorkstationModal::DualCodecExport => {
                        ui.label("Select DRM-Free Dual-Codec Container (Law 38):");
                        ui.horizontal_wrapped(|ui| {
                            for choice in ExportContainerChoice::ALL {
                                let sel = app.hub.export_container == choice;
                                if ui.selectable_label(sel, choice.label()).clicked() {
                                    app.hub.export_container = choice;
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            for (tier, lbl) in [
                                (ExportTier::ConsumerPlayOnly, "Tier 1 PCM"),
                                (ExportTier::DawDualCodec, "Tier 2 Dual-Codec"),
                                (ExportTier::RosettaMasterCatalog, "Tier 3 Archival + Room"),
                            ] {
                                let sel = app.hub.default_export_tier == tier;
                                if ui.selectable_label(sel, lbl).clicked() {
                                    app.hub.default_export_tier = tier;
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Export Dual-Codec File…").clicked() {
                                app.trigger_dual_codec_export_dialog();
                            }
                            if ui.button("Export Locked Two-Take A/B WAV…").clicked() {
                                app.trigger_locked_two_take_ab_export_dialog();
                            }
                            if ui.button("Export 5-Layer .dspreset + .sfz…").clicked() {
                                app.trigger_export_5layer_dspreset_and_sfz_to_folder();
                            }
                        });
                        if let Some(note) = &app.hub.last_export_summary {
                            ui.label(RichText::new(note).size(11.0).color(palette.muted));
                        }
                    }
                    ActiveWorkstationModal::MicPicker => {
                        ui.horizontal(|ui| {
                            ui.label("Filter 972 Microphones:");
                            if ui
                                .text_edit_singleline(&mut app.hub.mic_filter_query)
                                .changed()
                            {
                                app.hub.mic_page_offset = 0;
                            }
                        });
                        let total_matches = app.hub.sync_and_clamp_mic_pagination(24);
                        ui.horizontal(|ui| {
                            if ui.small_button("◀ Prev Page").clicked() {
                                app.hub.mic_page_offset = app.hub.mic_page_offset.saturating_sub(24);
                            }
                            if ui.small_button("Next Page ▶").clicked() {
                                app.hub.advance_mic_page(24);
                            }
                            ui.label(
                                RichText::new(format!("{total_matches} match(es)"))
                                    .size(11.0)
                                    .color(palette.muted),
                            );
                        });
                        let matches: Vec<(usize, String)> = app
                            .hub
                            .filtered_mics()
                            .into_iter()
                            .skip(app.hub.mic_page_offset)
                            .take(24)
                            .map(|(i, m)| {
                                (
                                    i,
                                    format!("#{i:03} · {} {} ({:?})", m.brand, m.model, m.pattern),
                                )
                            })
                            .collect();
                        for (idx, line) in matches {
                            if ui.selectable_label(false, line).clicked() {
                                app.session.set_mic_catalog_index(idx);
                                app.close_workstation_modal();
                            }
                        }
                    }
                    ActiveWorkstationModal::ShortcutOverlay => {
                        render_inline_command_palette_and_shortcuts(ui, app, palette);
                    }
                    ActiveWorkstationModal::DirtyCloseConfirm => {
                        let scope = match app.hub.pending_dirty_close {
                            Some(PendingDirtyCloseTarget::QuitApplication) => CloseScope::Quit,
                            _ => CloseScope::Close,
                        };
                        let mut close_guard = CloseGuard::new(scope, [1_u32]);
                        let action_word = match scope {
                            CloseScope::Quit => "Quit Workstation",
                            _ => "Close Active Session",
                        };
                        ui.label(
                            RichText::new(
                                "Active session has unsaved vector revisions in RevisionLedger. Discard unsaved changes?",
                            )
                            .color(palette.warning),
                        );
                        ui.horizontal(|ui| {
                            if ui.button(format!("Discard & {action_word}")).clicked()
                                && matches!(
                                    close_guard.answer(CloseAnswer::DontSave),
                                    GuardStep::Discard(_)
                                )
                            {
                                app.confirm_dirty_discard();
                            }
                            if ui.button("Keep Editing").clicked()
                                && matches!(
                                    close_guard.answer(CloseAnswer::Cancel),
                                    GuardStep::Cancelled
                                )
                            {
                                app.hub.pending_dirty_close = None;
                                app.close_workstation_modal();
                            }
                        });
                    }
                    ActiveWorkstationModal::VxVoiceFoundationLab => {
                        render_vx_voice_foundation_lab_modal_body(ui, app, palette);
                    }
                    ActiveWorkstationModal::VxUnifiedHardwareAndKitsHub => {
                        render_vx_unified_hardware_and_kits_hub_modal_body(ui, app, palette);
                    }
                });
            ui.separator();
            if ui.button("Close Sheet (Esc)").clicked() {
                app.close_workstation_modal();
            }
        });

    if !open_flag {
        app.close_workstation_modal();
    }
}
