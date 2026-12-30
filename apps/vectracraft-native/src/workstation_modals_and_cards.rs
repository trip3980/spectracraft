// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Phase-4 & Volume-V..IX `egui 0.36` Toolbar Pills, Left-Pane Zero-Handle Library Card,
//! Center Two-Take A/B Strip, Right-Pane Inspector Cards (`Laws 31–72`), and All 10 Workstation
//! Modal Sheets (`Preferences`, `UpdateManager`, `BatchQueue`, `SamplerImport`, `DualCodecExport`,
//! `MicPicker`, `ShortcutOverlay`, `DirtyCloseConfirm`, `VxVoiceFoundationLab`,
//! `VxUnifiedHardwareAndKitsHub`).

#![forbid(unsafe_code)]

use super::{
    ActiveWorkstationModal, ExportContainerChoice, PendingDirtyCloseTarget, TriangulationLayerFocus,
};
use crate::app::StudioPalette;
use crate::app::{
    ALL_SPEAKER_BUCKETS, CMD_CLEANSE_XLR_HIZ_HUM_AND_WHINE, CMD_OPEN_VX_UNIFIED_HARDWARE_HUB,
    CMD_TOGGLE_UNIVERSAL_HERMITE_DECLIP, CMD_TOGGLE_VOCAL_STROKE_RESCUE, StudioAction,
    VectraCraftGpuiApp, artcraft_slider_row, speaker_bucket_label,
};
use crate::theme;
use egui::{Context as EguiContext, RichText, ScrollArea, Slider, Stroke, Ui, vec2};
use vectracraft_mono::rosetta_swatches::ExportTier;
use vectracraft_mono::vc_codec::TransducerBand;
use vx_system_spine::VxFoundationKitId;
use vx_voice_oem::{
    ALL_VX_OEM_ENDPOINT_PROFILES, VX_VOICE_LISTENING_REELS, VxFoundationDownloadTrack,
    VxFoundationLabTab, VxPipelineStage, VxTrackContentKind, evaluate_foundation_download_gate,
    verify_vocal_stroke_rescue_stage, vx_endpoint_profile_label,
};

fn card_box(ui: &mut Ui, palette: &StudioPalette, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(palette.panel)
        .stroke(Stroke::new(1.0, palette.line))
        .corner_radius(theme::RADIUS)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.label(
                RichText::new(title)
                    .size(theme::HUD_SIZE_PX)
                    .strong()
                    .color(palette.accent_ink),
            );
            ui.add_space(4.0);
            body(ui);
        });
    ui.add_space(6.0);
}

/// Toolbar pill reporting `Laws 45–47` Zero-Handle virtual mount & open file-descriptor delta.
pub fn render_zero_copy_toolbar_pill(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
    let zones = app.hub.virtual_mount.zones.len();
    let fd_delta = app
        .hub
        .retained_mount_open_fds
        .saturating_sub(app.hub.baseline_open_fds);
    let txt = format!("0-FD Mount: {zones} zones (+{fd_delta} FDs)");
    if ui
        .add(
            egui::Button::new(RichText::new(txt).size(11.0).monospace().color(palette.ink))
                .fill(palette.controls),
        )
        .on_hover_text("Open Clean-Room Sampler & Zero-Handle .dslibrary Mount")
        .clicked()
    {
        app.open_workstation_modal(ActiveWorkstationModal::SamplerImport);
    }
}

/// Left-pane Zero-Handle Sample-Library & 24-Codec Auto-Discovery card (`Laws 45–47 & Volume V`).
pub fn render_left_zero_handle_library_card(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
    card_box(
        ui,
        palette,
        "ZERO-HANDLE LIBRARY & 24-CODEC INVENTORY",
        |ui| {
            ui.label(
                RichText::new(format!(
                    "Mounted Zones: {}  |  Codecs Ready: {}",
                    app.hub.virtual_mount.zones.len(),
                    app.hub.codec_inventory.native_codecs.len()
                ))
                .size(11.0)
                .monospace()
                .color(palette.muted),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Mount Folder").clicked() {
                    app.trigger_mount_loose_folder_zero_copy();
                }
                if ui.small_button("Mount .dslibrary").clicked() {
                    app.trigger_mount_dslibrary_zero_copy();
                }
                if ui.small_button("0-FD Self-Test").clicked() {
                    app.run_zero_handle_dslibrary_selftest();
                }
            });
            if !app.hub.virtual_mount.zones.is_empty() {
                let max_z = app.hub.virtual_mount.zones.len().min(6);
                ui.horizontal_wrapped(|ui| {
                    for z_idx in 0..max_z {
                        let active = app.hub.active_mounted_zone_idx == z_idx;
                        if ui
                            .selectable_label(active, format!("Zone #{}", z_idx + 1))
                            .clicked()
                        {
                            app.audition_mounted_zone_cold_microburst(z_idx);
                        }
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Scan Sample Libs").clicked() {
                    app.scan_sample_libraries_header_only();
                }
                if ui.small_button("Approve All Opt-In").clicked() {
                    app.approve_all_pending_sample_libraries();
                }
                if ui.small_button("+ Scan Root").clicked() {
                    app.pick_custom_sample_library_scan_root();
                }
                if ui.small_button("Ingest Approved").clicked() {
                    app.ingest_approved_sample_libraries();
                }
            });
            let lib_ids: Vec<String> = app
                .hub
                .discovery_ledger
                .libraries
                .keys()
                .take(3)
                .cloned()
                .collect();
            for lid in lib_ids {
                ui.horizontal_wrapped(|ui| {
                if ui.small_button(format!("Opt-In {lid}")).clicked() {
                    app.decide_discovered_library_opt_in(
                        &lid,
                        vectracraft_mono::codec_and_library_autodiscovery::LibraryOptInDecision::ApproveAndIngest,
                    );
                }
            });
            }
        },
    );
}

/// Center-pane Locked Two-Take Equal-Depth `-16.0 LUFS` A/B Strip & 4-Band Transducer Audition (`Laws 48–49`).
pub fn render_center_two_take_ab_strip(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
    egui::Frame::new()
        .fill(palette.panel)
        .stroke(Stroke::new(1.0, palette.line))
        .corner_radius(theme::RADIUS)
        .inner_margin(egui::Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("EQUAL-DEPTH -16 LUFS A/B & 4-BAND:")
                        .size(10.5)
                        .strong()
                        .color(palette.accent_ink),
                );
                if ui.small_button("Re-Record 24-Bit Studio").clicked() {
                    app.run_equal_depth_studio_rerecord();
                }
                if ui
                    .selectable_label(!app.hub.equal_depth_take_two_active, "Take A")
                    .clicked()
                {
                    app.select_locked_equal_depth_ab_take(false);
                }
                if ui
                    .selectable_label(app.hub.equal_depth_take_two_active, "Take B")
                    .clicked()
                {
                    app.select_locked_equal_depth_ab_take(true);
                }
                let mut v_blend = app.hub.velocity_offset_blend;
                if ui
                    .add(Slider::new(&mut v_blend, 0.0..=1.0).text("Vel"))
                    .changed()
                {
                    app.set_equal_depth_velocity_blend(v_blend);
                }
                if ui
                    .selectable_label(app.hub.bypass.active, "Loudness Bypass (B)")
                    .clicked()
                {
                    app.dispatch_studio_action(StudioAction::ToggleLoudnessBypass);
                }
                for (band_opt, tag) in [
                    (None, "Full"),
                    (Some(TransducerBand::SubBassDriver), "Sub 18-90"),
                    (Some(TransducerBand::LowMidWoofer), "Chest 90-320"),
                    (Some(TransducerBand::VocalPresenceMid), "Mid 320-3.2k"),
                    (Some(TransducerBand::TrebleRibbonAir), "Air 3.2k+"),
                ] {
                    let sel = !app.hub.transient_solo_active
                        && app.hub.active_transducer_band_filter == band_opt;
                    if ui.selectable_label(sel, tag).clicked() {
                        app.select_transducer_band_audition(band_opt, false);
                    }
                }
                if ui
                    .selectable_label(app.hub.transient_solo_active, "Transients")
                    .clicked()
                {
                    app.select_transducer_band_audition(None, true);
                }
            });
        });
}

/// Right-pane Volume V Multi-Signal `VCS1MSB1` Body-Lift Dial, Rosetta 204 Healer & 5-Layer Sampler Export card.
pub fn render_right_volume_v_inspector_card(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
    card_box(
        ui,
        palette,
        "VOLUME V · BODY-LIFT DIAL & ROSETTA 204 HEALER",
        |ui| {
            if !app.is_clickwrap_eula_accepted() {
                ui.label(
                RichText::new("CREATOR-FREE & VECTOR EXCHANGE LICENSING — Click Agree below to unlock audio import & export.")
                    .size(11.0)
                    .color(palette.warning),
            );
                if ui.button("I Agree to VCSAL-1.0 Terms").clicked() {
                    app.accept_first_launch_vcsal_eula();
                }
                ui.separator();
            }

            ui.horizontal_wrapped(|ui| {
                if ui
                    .small_button(format!("Intent: {:?}", app.hub.import_intent))
                    .clicked()
                {
                    app.cycle_engineer_import_intent();
                }
                if ui.small_button("Body-Lift Import").clicked() {
                    app.run_engineer_intent_body_lift_import();
                }
                if ui.small_button("Build VCS1MSB1").clicked() {
                    app.build_and_probe_active_multi_signal_bundle();
                }
                if ui.small_button("Recover Pre-Heal").clicked() {
                    app.recover_pre_heal_original_from_bundle();
                }
            });

            let mut lift_amt = app.hub.import_body_lift_amount;
            let (lift_chg, _) =
                artcraft_slider_row(ui, palette, "Import Lift", &mut lift_amt, 0.50);
            if lift_chg {
                app.set_import_body_lift_amount(lift_amt);
            }
            let mut dial_f64 = f64::from(app.hub.carrier_body_dial_0_to_1);
            let (changed, _) =
                artcraft_slider_row(ui, palette, "Body-Lift Dial", &mut dial_f64, 1.0);
            if changed {
                app.set_multi_signal_carrier_body_dial(dial_f64 as f32);
            }

            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Match Rosetta 204").clicked() {
                    app.run_rosetta_204_signature_match();
                }
                if ui.small_button("4-Band Stereo Heal").clicked() {
                    app.run_rosetta_204_four_band_stereo_heal();
                }
                if ui.small_button("5-Layer .dspreset/.sfz").clicked() {
                    app.generate_5layer_dspreset_and_sfz_preview();
                }
            });
            if !app.hub.volume_v_status_note.is_empty() {
                ui.label(
                    RichText::new(&app.hub.volume_v_status_note)
                        .size(10.5)
                        .color(palette.muted),
                );
            }
        },
    );
}

/// Right-pane Phase-4, `VX-Voice v3.2`, and `VX-System-Spine` (`Laws 35–72`) cards.
pub fn render_phase4_inspector_cards(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
    render_right_volume_v_inspector_card(ui, app, palette);

    // VX-System-Spine Unified Hardware, XLR/Hi-Z Hum Cleanse & Concert PA Speaker Driver Card
    card_box(
        ui,
        palette,
        "VX-SYSTEM-SPINE · XLR HUM CLEANSE & SPEAKER DRIVER",
        |ui| {
            ui.checkbox(
                &mut app.hub.vx_system_spine_hub.high_impedance_hiz_guitar_mode,
                "Hi-Z Guitar Pickup Mode (80.71 dB 50/60 Hz + SCR Dimmer Comb)",
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .small_button("Cleanse XLR/Hi-Z Hum & USB Whine")
                    .on_hover_text(CMD_CLEANSE_XLR_HIZ_HUM_AND_WHINE)
                    .clicked()
                {
                    app.apply_xlr_hiz_hum_and_whine_cleanse();
                }
                if ui.small_button("Snapshot VXD1 Smart-WAV").clicked() {
                    app.snapshot_active_clip_to_vxd1_smart_wav();
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Cycle Speaker Profile").clicked() {
                    app.cycle_vx_speaker_driver_bucket();
                }
                if ui.small_button("Audition 5-OS Driver").clicked() {
                    app.apply_speaker_driver_translation_preview();
                }
                if ui
                    .small_button("Hardware & 4-Kit Hub…")
                    .on_hover_text(CMD_OPEN_VX_UNIFIED_HARDWARE_HUB)
                    .clicked()
                {
                    app.open_vx_unified_hardware_and_kits_hub();
                }
            });
            if let Some(note) = &app.hub.vx_system_spine_hub.last_spine_status {
                ui.label(RichText::new(note).size(10.5).color(palette.muted));
            }
        },
    );

    // VX-Voice v3.2 Stage-0 Firewall, Universal C1 Hermite De-Clip & Vocal Stroke Rescue Card
    card_box(
        ui,
        palette,
        "VX-VOICE v3.2 · C1 HERMITE DE-CLIP & VOCAL RESCUE",
        |ui| {
            let firewall_gate = verify_vocal_stroke_rescue_stage(
                app.hub.vx_voice_lab.track_content_kind,
                app.hub.vx_voice_lab.pipeline_stage,
            );
            ui.label(
                RichText::new(format!(
                    "Clipped Plateaus: {}  |  Firewall-B: {}",
                    app.hub.vx_voice_lab.detected_clipped_plateaus,
                    if firewall_gate.is_ok() {
                        "Voice Rescue Ready"
                    } else {
                        "Music-Safe Lockout Active"
                    }
                ))
                .size(10.5)
                .monospace()
                .color(palette.muted),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .small_button("Universal C1 De-Clip")
                    .on_hover_text(CMD_TOGGLE_UNIVERSAL_HERMITE_DECLIP)
                    .clicked()
                {
                    app.apply_universal_hermite_declip();
                }
                if ui
                    .small_button("Vocal Stroke Rescue")
                    .on_hover_text(CMD_TOGGLE_VOCAL_STROKE_RESCUE)
                    .clicked()
                {
                    app.apply_or_toggle_vocal_stroke_rescue();
                }
                if ui.small_button("VX-Voice Lab…").clicked() {
                    app.open_vx_voice_foundation_lab(VxFoundationLabTab::WhitePaperAndDiscovery);
                }
            });
        },
    );

    // Four-Layer Triangulation, Bedroom Conditioning & Reversible Layer Flatten Card
    card_box(
        ui,
        palette,
        "LAWS 35–44 · TRIANGULATION, BEDROOM & LAYER FLATTEN",
        |ui| {
            ui.horizontal_wrapped(|ui| {
                for focus in TriangulationLayerFocus::ALL {
                    let sel = app.hub.triangulation_focus == focus;
                    if ui.selectable_label(sel, focus.short_label()).clicked() {
                        app.hub.triangulation_focus = focus;
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Run 4-Layer Triangulation").clicked() {
                    app.run_four_layer_triangulation_audit();
                }
                if ui.small_button("Bedroom Condition").clicked() {
                    app.run_bedroom_conditioning_analysis();
                }
                if ui.small_button("Flatten Vector Layers").clicked() {
                    app.flatten_active_vector_layers();
                }
                if ui.small_button("Unflatten").clicked() {
                    app.unflatten_active_vector_layers();
                }
            });
            if let Some(tri) = &app.hub.triangulation_summary {
                ui.label(
                    RichText::new(format!(
                        "Swatch #{} · L1-L2 r={:.3} · Spine {:.3} · Match {:.1}%→{:.1}% · Body {:+.1}dB · HF {:+.1}dB · Pothole {:+.1}dB · {:?}",
                        tri.selected_swatch_idx + 1,
                        tri.layer1_to_layer2_corr,
                        tri.tonal_spine_fidelity,
                        tri.match_before_pct,
                        tri.match_after_pct,
                        tri.low_body_restored_db,
                        tri.hf_frost_reduction_db,
                        tri.pothole_recovery_db,
                        tri.guardrail_status
                    ))
                    .size(10.0)
                    .monospace()
                    .color(palette.muted),
                );
            }
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("+ Marker Flag").clicked() {
                    app.add_timeline_marker_at_focus();
                }
                if ui
                    .small_button(format!("Kind: {:?}", app.hub.draft_marker_kind))
                    .clicked()
                {
                    app.cycle_draft_marker_kind();
                }
                if ui.small_button("Dual-Codec Export…").clicked() {
                    app.open_workstation_modal(ActiveWorkstationModal::DualCodecExport);
                }
            });
        },
    );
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
                                    .selectable_label(active, format!("{:.1} kHz", sr as f64 / 1000.0))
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
                                .color(if sum.drm_refused { palette.bad } else { palette.ink }),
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
                            .map(|(i, m)| (i, format!("#{i:03} · {} {} ({:?})", m.brand, m.model, m.pattern)))
                            .collect();
                        for (idx, line) in matches {
                            if ui.selectable_label(false, line).clicked() {
                                app.session.set_mic_catalog_index(idx);
                                app.close_workstation_modal();
                            }
                        }
                    }
                    ActiveWorkstationModal::ShortcutOverlay => {
                        ui.label(
                            RichText::new(
                                "CREATOR-FREE & VECTOR EXCHANGE LICENSING (VCSAL-1.0) · RFC-0029 SHORTCUTS",
                            )
                            .strong()
                            .color(palette.accent_ink),
                        );
                        for row in [
                            "Space — Toggle Authoritative Transport Play / Pause",
                            "B — Toggle Loudness-Matched Instant A/B Bypass",
                            "? or Cmd/Ctrl + K — Open Shortcut & Command Overlay",
                            "Cmd/Ctrl + , — Open Workstation Preferences & Theme Switcher",
                            "Cmd/Ctrl + Z / Shift + Z — 64-Step Deterministic Undo / Redo",
                            "1 / 2 / 3 / 4 — Switch Original / Vector Dry / Capture / Preview Take",
                            "= / - / 0 — Zoom Timeline In / Out / Fit Full Clip",
                            "F1 — Open Studio Guide, Searchable White Pages & About",
                        ] {
                            ui.label(RichText::new(row).size(12.0).monospace());
                        }
                    }
                    ActiveWorkstationModal::DirtyCloseConfirm => {
                        let action_word = match app.hub.pending_dirty_close {
                            Some(PendingDirtyCloseTarget::QuitApplication) => "Quit Workstation",
                            _ => "Close Active Session",
                        };
                        ui.label(
                            RichText::new(
                                "Active session has unsaved vector revisions in RevisionLedger. Discard unsaved changes?",
                            )
                            .color(palette.warning),
                        );
                        ui.horizontal(|ui| {
                            if ui.button(format!("Discard & {action_word}")).clicked() {
                                app.confirm_dirty_discard();
                            }
                            if ui.button("Keep Editing").clicked() {
                                app.hub.pending_dirty_close = None;
                                app.close_workstation_modal();
                            }
                        });
                    }
                    ActiveWorkstationModal::VxVoiceFoundationLab => {
                        ui.horizontal_wrapped(|ui| {
                            for (tab, lbl) in [
                                (VxFoundationLabTab::WhitePaperAndDiscovery, "1. Discovery"),
                                (VxFoundationLabTab::DollarBillWaveformAndAudioLab, "2. 24-Bit Reels"),
                                (VxFoundationLabTab::PriorArtAndLineage, "3. Rescue & De-Clip"),
                                (VxFoundationLabTab::LicensingAndOemKitZip, "4. Dual-Track Kit"),
                            ] {
                                let sel = app.hub.vx_voice_lab.active_tab == tab;
                                if ui.selectable_label(sel, lbl).clicked() {
                                    app.hub.vx_voice_lab.active_tab = tab;
                                }
                            }
                        });
                        ui.separator();
                        match app.hub.vx_voice_lab.active_tab {
                            VxFoundationLabTab::WhitePaperAndDiscovery => {
                                ui.label("VX-Voice v3.2 executes deterministic harmonic vocal stroke rescue and scale-free C1 Hermite crest restoration in 640 frames (13.33 ms @ 48 kHz) with zero neural weights.");
                                ui.horizontal_wrapped(|ui| {
                                    for (zm, z_lbl) in [
                                        (crate::app::ChartZoomInspection::DualSideBySide, "Side-by-Side Charts"),
                                        (crate::app::ChartZoomInspection::ZoomFemale2x, "Zoom Female 2x"),
                                        (crate::app::ChartZoomInspection::ZoomMale2x, "Zoom Male 2x"),
                                    ] {
                                        let sel = app.hub.vx_voice_lab.chart_zoom == zm;
                                        if ui.selectable_label(sel, z_lbl).clicked() {
                                            app.hub.vx_voice_lab.chart_zoom = zm;
                                        }
                                    }
                                    if let Some(prev) = app.hub.vx_voice_lab.inline_legal_preview {
                                        ui.label(format!("Preview: {prev:?}"));
                                    }
                                });
                            }
                            VxFoundationLabTab::DollarBillWaveformAndAudioLab => {
                                for (r_idx, reel) in VX_VOICE_LISTENING_REELS.iter().enumerate() {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(RichText::new(reel.title).strong());
                                        for cue in reel.cues {
                                            if ui.small_button(cue.button_label).clicked() {
                                                app.audition_vx_voice_reel_at_cue(r_idx, cue.cue_seconds);
                                            }
                                        }
                                    });
                                }
                                ui.label(RichText::new(&app.hub.vx_voice_lab.active_cue_note).color(palette.muted));
                            }
                            VxFoundationLabTab::PriorArtAndLineage => {
                                ui.horizontal_wrapped(|ui| {
                                    for (kind, lbl) in [
                                        (VxTrackContentKind::IsolatedSpeechOrDialogue, "Solo Speech"),
                                        (VxTrackContentKind::IsolatedVocalStem, "Vocal Stem"),
                                        (VxTrackContentKind::FullMixedMusicMaster, "Full Mix (Locked Out)"),
                                    ] {
                                        let sel = app.hub.vx_voice_lab.track_content_kind == kind;
                                        if ui.selectable_label(sel, lbl).clicked() {
                                            app.hub.vx_voice_lab.track_content_kind = kind;
                                        }
                                    }
                                    for (st, lbl) in [
                                        (VxPipelineStage::Stage0PreIngest, "Stage-0 Pre-Ingest"),
                                        (VxPipelineStage::PostStemSeparation, "Post-Stem"),
                                    ] {
                                        let sel = app.hub.vx_voice_lab.pipeline_stage == st;
                                        if ui.selectable_label(sel, lbl).clicked() {
                                            app.hub.vx_voice_lab.pipeline_stage = st;
                                        }
                                    }
                                });
                                ui.horizontal_wrapped(|ui| {
                                    for &ep in &ALL_VX_OEM_ENDPOINT_PROFILES {
                                        let sel = app.hub.vx_voice_lab.endpoint_profile == ep;
                                        if ui
                                            .selectable_label(sel, vx_endpoint_profile_label(ep))
                                            .clicked()
                                        {
                                            app.hub.vx_voice_lab.endpoint_profile = ep;
                                        }
                                    }
                                });
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button("Run Universal C1 De-Clip").clicked() {
                                        app.apply_universal_hermite_declip();
                                    }
                                    if ui.button("Run Vocal Stroke Rescue").clicked() {
                                        app.apply_or_toggle_vocal_stroke_rescue();
                                    }
                                });
                            }
                            VxFoundationLabTab::LicensingAndOemKitZip => {
                                render_dual_track_kit_gate_controls(ui, app, palette, false);
                            }
                        }
                    }
                    ActiveWorkstationModal::VxUnifiedHardwareAndKitsHub => {
                        ui.label(
                            RichText::new(format!(
                                "Living C99 Header & 4-Kit ABI Sync: {}",
                                if app.hub.vx_system_spine_hub.abi_sync_verified {
                                    "VERIFIED GREEN"
                                } else {
                                    "DRIFT DETECTED"
                                }
                            ))
                            .strong()
                            .color(palette.accent_ink),
                        );
                        ui.horizontal_wrapped(|ui| {
                            for bucket in ALL_SPEAKER_BUCKETS {
                                let sel = app.hub.vx_system_spine_hub.selected_speaker_bucket == bucket;
                                if ui
                                    .selectable_label(sel, speaker_bucket_label(bucket))
                                    .clicked()
                                {
                                    app.hub.vx_system_spine_hub.selected_speaker_bucket = bucket;
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Verify Law 72 Concert PA Servo & Milan-AVB / AES3").clicked() {
                                app.run_concert_pa_servo_and_touring_wire_verification();
                            }
                            if ui.button("Audition Selected Speaker Profile").clicked() {
                                app.apply_speaker_driver_translation_preview();
                            }
                        });
                        let mut gain = app.hub.vx_system_spine_hub.amp_linear_gain;
                        if ui
                            .add(Slider::new(&mut gain, 1.0..=100.0).text("Amplifier Rail Gain (V/V)"))
                            .changed()
                        {
                            app.hub.vx_system_spine_hub.amp_linear_gain = gain;
                        }
                        ui.separator();
                        render_dual_track_kit_gate_controls(ui, app, palette, true);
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

fn render_dual_track_kit_gate_controls(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
    living_four_kits: bool,
) {
    ui.horizontal_wrapped(|ui| {
        for (trk, lbl) in [
            (
                VxFoundationDownloadTrack::ScienceAndPersonalTinkeringVcsal,
                "Track A · Science & Personal (VCSAL-1.0)",
            ),
            (
                VxFoundationDownloadTrack::CommercialOemEvaluationAndLicensing,
                "Track B · Commercial OEM (LICENSE-COMMERCIAL.md)",
            ),
        ] {
            let sel = app.hub.vx_voice_lab.download_track == trk;
            if ui.selectable_label(sel, lbl).clicked() {
                app.hub.vx_voice_lab.download_track = trk;
            }
        }
    });
    ui.checkbox(
        &mut app
            .hub
            .vx_voice_lab
            .acknowledged_terms_and_peripheral_notice,
        "I acknowledge VCSAL-1.0 / LICENSE-COMMERCIAL.md terms and C99 peripheral boundaries",
    );
    let gate = evaluate_foundation_download_gate(
        app.hub.vx_voice_lab.download_track,
        app.hub
            .vx_voice_lab
            .acknowledged_terms_and_peripheral_notice,
    );
    ui.label(
        RichText::new(gate.status_banner)
            .size(11.0)
            .color(palette.muted),
    );

    if living_four_kits {
        ui.horizontal_wrapped(|ui| {
            for kit in [
                VxFoundationKitId::Kit1VxVoiceCommsOem,
                VxFoundationKitId::Kit2VxUniversalSpeakerDriver,
                VxFoundationKitId::Kit3VxUniversalInputCapture,
                VxFoundationKitId::Kit4VxUnifiedRecorderAndSpine,
            ] {
                let sel = app.hub.vx_system_spine_hub.selected_kit == kit;
                if ui.selectable_label(sel, kit.short_label()).clicked() {
                    app.hub.vx_system_spine_hub.selected_kit = kit;
                }
            }
        });
        if ui
            .add_enabled(
                gate.allow_kit_zip_download,
                egui::Button::new("Export Self-Updating Living OEM .zip Kit"),
            )
            .clicked()
        {
            app.export_selected_living_foundation_kit_zip();
        }
        if let Some(rec) = &app.hub.vx_system_spine_hub.last_living_kit_receipt {
            ui.label(RichText::new(rec).size(11.0).monospace().color(palette.ink));
        }
    } else {
        if ui
            .add_enabled(
                gate.allow_kit_zip_download,
                egui::Button::new("Export VX-Voice v3.2 OEM Starter Kit (.zip)"),
            )
            .clicked()
        {
            app.trigger_export_vx_voice_oem_kit_zip();
        }
        if let Some(rec) = &app.hub.vx_voice_lab.last_kit_export_receipt {
            ui.label(RichText::new(rec).size(11.0).monospace().color(palette.ink));
        }
    }
}
