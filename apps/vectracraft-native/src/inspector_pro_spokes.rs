// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Right-pane Pro Inspector Spokes (`egui 0.36`):
//! Real-Time Tone & Body Studio (`< 5.4 ms` atomic slider bus), Stage 2 Surgical Touch-Up (`P1..P8`
//! + `RegionFixAction::NoteOnly`), Stages 3–5 Mic/Room/Plugin Rig (`roll_y_deg`, 972-Mic Picker),
//!   HDR Solid & 204 Book Priors, and Observational Audio Measurement Telemetry.

#![forbid(unsafe_code)]

use super::{artcraft_slider_row, section_card};
use crate::app::StudioPalette;
use crate::app::{ActiveWorkstationModal, VectraCraftGpuiApp};
use egui::{RichText, Ui};
use vectracraft_mono::book_priors::SoloVectorStem;
use vectracraft_mono::metrics::ArtifactMeasurement;
use vectracraft_mono::region_edit::RegionFixAction;
use vectracraft_mono::studio_catalog::RoomPreset;

pub(crate) fn render_pro_inspector_spokes(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
    active_measurement: Option<&ArtifactMeasurement>,
) {
    // 1. Real-Time Tone & Body Studio (< 5.4 ms lock-free vector stem sliders)
    section_card(
        ui,
        palette,
        "REAL-TIME TONE & BODY STUDIO (< 5.4 MS)",
        |ui| {
            let cur_sliders = app.session.realtime_sliders();
            let mut fullness = cur_sliders.fullness_and_depth_0_to_1;
            let (c1, s1) =
                artcraft_slider_row(ui, palette, "Fullness & Depth", &mut fullness, 0.35);
            if c1 {
                app.begin_realtime_slider_scrub("fullness");
                app.scrub_realtime_fullness(fullness);
            }
            if s1 {
                app.commit_realtime_slider_scrub();
            }

            let mut pluck = cur_sliders.pluck_clarity_0_to_1;
            let (c2, s2) = artcraft_slider_row(ui, palette, "Pluck Clarity", &mut pluck, 0.50);
            if c2 {
                app.begin_realtime_slider_scrub("pluck");
                app.scrub_realtime_pluck_clarity(pluck);
            }
            if s2 {
                app.commit_realtime_slider_scrub();
            }

            let mut floor_clean = cur_sliders.floor_cleanliness_0_to_1;
            let (c3, s3) =
                artcraft_slider_row(ui, palette, "Floor Cleanliness", &mut floor_clean, 0.50);
            if c3 {
                app.begin_realtime_slider_scrub("floor");
                app.scrub_realtime_floor_cleanliness(floor_clean);
            }
            if s3 {
                app.commit_realtime_slider_scrub();
            }

            ui.horizontal_wrapped(|ui| {
                let trash_solo = cur_sliders.solo_removed_air;
                if ui
                    .selectable_label(trash_solo, "Solo Removed Air (Trash Audit)")
                    .clicked()
                {
                    app.toggle_solo_removed_air();
                }
                if ui
                    .selectable_label(app.pro_vector_drawer_open, "Pro Vector Stems ▾")
                    .clicked()
                {
                    app.pro_vector_drawer_open = !app.pro_vector_drawer_open;
                }
            });

            if app.pro_vector_drawer_open {
                ui.horizontal_wrapped(|ui| {
                    for (stem, lbl) in [
                        (SoloVectorStem::FullMix, "Full Mix"),
                        (SoloVectorStem::DryStrings, "Dry Strings"),
                        (SoloVectorStem::PluckDetail, "Pluck Detail"),
                        (SoloVectorStem::WoodenBody, "Wood Bloom"),
                        (SoloVectorStem::StageDepth, "3-D Stage"),
                    ] {
                        let active = cur_sliders.pro_solo_stem == stem;
                        if ui.selectable_label(active, lbl).clicked() {
                            app.set_pro_solo_stem(stem);
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("◀ 204 Book Prior").clicked() {
                        app.step_book_prior(-1);
                    }
                    if ui.small_button("204 Book Prior ▶").clicked() {
                        app.step_book_prior(1);
                    }
                    if ui.small_button("Prior Family ▶").clicked() {
                        app.step_book_prior_family(1);
                    }
                    if ui.small_button("Auto Prior").clicked() {
                        app.reset_book_prior_auto();
                    }
                    if ui
                        .selectable_label(app.session.hdr_solid_enabled, "HDR Solid")
                        .clicked()
                    {
                        app.toggle_hdr_solid();
                    }
                    if ui.small_button("HDR Trash").clicked() {
                        app.toggle_hdr_trash_solo();
                    }
                    if ui.small_button("Snap +5%").clicked() {
                        app.step_hdr_pluck_snap(0.05);
                    }
                    if ui.small_button("Shimmer +5%").clicked() {
                        app.step_hdr_overtone_shimmer(0.05);
                    }
                    if ui.small_button("Wood +5%").clicked() {
                        app.step_hdr_wooden_body(0.05);
                    }
                    if ui.small_button("Floor +5%").clicked() {
                        app.step_hdr_floor_depth(0.05);
                    }
                });
            }
        },
    );

    // 2. Stage 2 Surgical Vector Touch-Up (P1..P8 Locked Stage-1 Anchor Pins)
    section_card(
        ui,
        palette,
        "STAGE 2 · VECTOR HEALING BRUSH & P1..P8 PINS",
        |ui| {
            ui.horizontal_wrapped(|ui| {
                for (act, lbl) in [
                    (RegionFixAction::HealGlitch, "Heal Glitch"),
                    (RegionFixAction::TightenTail, "Tighten Tail"),
                    (RegionFixAction::QuietHiss, "Quiet Hiss"),
                    (RegionFixAction::BalanceBody, "Balance Body"),
                    (RegionFixAction::NoteOnly, "Note Only"),
                ] {
                    let active = app.session.region_edit_draft.action == act;
                    if ui.selectable_label(active, lbl).clicked() {
                        app.set_region_action(act);
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Select Mid 25%").clicked() {
                    app.select_middle_quarter();
                }
                if ui.small_button("Apply Touch-Up Pin").clicked() {
                    app.apply_vector_touchup();
                }
                if ui.small_button("Stage 2 Surgical Edit").clicked() {
                    app.trigger_region_edit();
                }
                if app.session.marquee_hz.is_some() && ui.small_button("Clear Thread Box").clicked()
                {
                    app.clear_thread_box();
                }
            });
            let pins: Vec<String> = app
                .session
                .vector_region_pins()
                .iter()
                .map(|p| p.pin_id.clone())
                .collect();
            if !pins.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for pid in pins {
                        if ui.small_button(format!("Remove {pid} ×")).clicked() {
                            app.remove_vector_region_pin(&pid);
                        }
                    }
                });
            }
        },
    );

    // 3. Stages 3–5 972-Mic Locker, 3-Axis Roll Aim & Acoustic Room Rig
    section_card(
        ui,
        palette,
        "STAGES 3–5 · 972-MIC LOCKER & ACOUSTIC ROOM",
        |ui| {
            let active_slot = app
                .session
                .rig
                .selected_mic
                .min(app.session.rig.mics.len().saturating_sub(1));
            let roll_deg = app
                .session
                .rig
                .mics
                .get(active_slot)
                .map(|m| m.aim.roll_y_deg)
                .unwrap_or(0.0);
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
                    .selectable_label(app.session.plugin_slot.enabled, "Stage 5 Master")
                    .clicked()
                {
                    app.toggle_plugin_stage();
                }
                if ui.small_button("972-Mic Picker…").clicked() {
                    app.open_workstation_modal(ActiveWorkstationModal::MicPicker);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("Mic Roll Y: {roll_deg:+.0}°"))
                        .size(11.0)
                        .monospace()
                        .color(palette.muted),
                );
                if ui.small_button("Roll -15°").clicked() {
                    app.step_active_mic_roll(-15.0);
                }
                if ui.small_button("Roll +15°").clicked() {
                    app.step_active_mic_roll(15.0);
                }
                if ui.small_button("Mic ▶").clicked() {
                    app.step_mic_index(1);
                }
                if ui.small_button("Pattern").clicked() {
                    app.cycle_active_mic_pattern();
                }
                if ui.small_button("Drive +1dB").clicked() {
                    app.step_preamp_drive(1.0);
                }
                if ui.small_button("Slot ▶").clicked() {
                    app.step_selected_mic_slot(1);
                }
                if ui.small_button("+ Mic Slot").clicked() {
                    app.add_mic_slot();
                }
                if ui.small_button("- Mic Slot").clicked() {
                    app.remove_active_mic_slot();
                }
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
            });
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Room W +0.5m").clicked() {
                    app.step_room_dim(0, 0.5);
                }
                if ui.small_button("Src X +0.1m").clicked() {
                    app.step_source_offset(0, 0.1);
                }
                if ui.small_button("Mic Z +0.1m").clicked() {
                    app.step_active_mic_offset(2, 0.1);
                }
                if ui.small_button("Aim +5°").clicked() {
                    app.step_active_mic_aim(5.0, 0.0);
                }
                if ui.small_button("Wall Mat").clicked() {
                    app.cycle_surface_face(0);
                }
                for (pid, p_lbl) in [
                    (vectracraft_mono::pipeline::PluginId::GentleEq, "Clean"),
                    (vectracraft_mono::pipeline::PluginId::PhaseLimiter, "Tape"),
                ] {
                    if ui.small_button(p_lbl).clicked() {
                        app.set_plugin_id(pid);
                    }
                }
                if ui.small_button("Low +0.5dB").clicked() {
                    app.step_plugin_eq_low(0.5);
                }
                if ui.small_button("High +0.5dB").clicked() {
                    app.step_plugin_eq_high(0.5);
                }
                if ui.small_button("Mix +5%").clicked() {
                    app.step_plugin_amount(0.05);
                }
                if ui.small_button("Ceil -0.2dB").clicked() {
                    app.step_plugin_ceiling_dbfs(-0.2);
                }
            });
            if ui
                .add_enabled(
                    app.session.dry.is_some(),
                    egui::Button::new("Render Stages 3–5 Post-Dry Capture"),
                )
                .clicked()
            {
                app.trigger_post_dry_render();
            }
        },
    );

    // 4. Observational Audio Telemetry Card
    if let Some(m) = active_measurement {
        section_card(
            ui,
            palette,
            "OBSERVATIONAL TELEMETRY (NON-MUTATING)",
            |ui| {
                let pk_str = match m.sample_peak_dbfs {
                    Some(pk) if pk.is_finite() => format!("{pk:.2} dBFS"),
                    _ => "-inf dBFS".to_owned(),
                };
                let rms_str = match m.rms_dbfs {
                    Some(rms) if rms.is_finite() => format!("{rms:.2} dBFS"),
                    _ => "-inf dBFS".to_owned(),
                };
                let crest_str = match m.crest_factor_db {
                    Some(crest) if crest.is_finite() => format!("{crest:.2} dB"),
                    _ => "N/A".to_owned(),
                };
                ui.label(
                    RichText::new(format!(
                        "Peak {pk_str}  |  RMS {rms_str}  |  Crest {crest_str}"
                    ))
                    .size(10.5)
                    .monospace()
                    .color(palette.muted),
                );
            },
        );
    }
}
