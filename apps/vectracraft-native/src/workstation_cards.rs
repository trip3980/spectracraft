// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Phase-4 & Volume-V..IX `egui 0.36` Toolbar Pills, Left-Pane Zero-Handle Library Card,
//! Center Two-Take A/B Strip, and Right-Pane Inspector Cards (`Laws 31–72`).

#![forbid(unsafe_code)]

use super::{ActiveWorkstationModal, TriangulationLayerFocus};
use crate::app::{
    CMD_CLEANSE_XLR_HIZ_HUM_AND_WHINE, CMD_OPEN_VX_UNIFIED_HARDWARE_HUB,
    CMD_TOGGLE_UNIVERSAL_HERMITE_DECLIP, CMD_TOGGLE_VOCAL_STROKE_RESCUE, StudioAction,
    StudioPalette, VectraCraftGpuiApp, artcraft_slider_row,
};
use crate::theme;
use egui::{RichText, Slider, Stroke, Ui};
use vectracraft_mono::vx_codec::TransducerBand;
use vx_voice_oem::{VxFoundationLabTab, verify_vocal_stroke_rescue_stage};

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

/// Floating processor module card for `VX-System-Spine` (`Laws 71–72`).
pub fn render_vx_system_spine_card(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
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
}

/// Floating processor module card for `VX-Voice v3.2` C1 Hermite De-Clip & Vocal Rescue.
pub fn render_vx_voice_declip_card(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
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
}

/// Floating processor module card for `Laws 35–44` Triangulation, Bedroom Conditioning & Layer Flatten.
pub fn render_triangulation_layers_card(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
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
