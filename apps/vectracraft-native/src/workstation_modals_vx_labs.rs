// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! `VX-Voice v3.2` Foundation Lab and `VX Unified System Spine & Living 4-Kit OEM Hub`
//! modal sheet renderers (`<= 24 KiB` single-role UI cartridge).

#![forbid(unsafe_code)]

use crate::app::{
    ALL_SPEAKER_BUCKETS, ChartZoomInspection, StudioPalette, VectraCraftGpuiApp,
    speaker_bucket_label,
};
use egui::{RichText, Slider, Ui};
use vx_system_spine::VxFoundationKitId;
use vx_voice_oem::{
    ALL_VX_OEM_ENDPOINT_PROFILES, VX_VOICE_LISTENING_REELS, VxFoundationDownloadTrack,
    VxFoundationLabTab, VxPipelineStage, VxTrackContentKind, evaluate_foundation_download_gate,
    vx_endpoint_profile_label,
};

/// Renders the `ActiveWorkstationModal::VxVoiceFoundationLab` body inside the modal scroll area.
pub(crate) fn render_vx_voice_foundation_lab_modal_body(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
    ui.horizontal_wrapped(|ui| {
        for (tab, lbl) in [
            (VxFoundationLabTab::WhitePaperAndDiscovery, "1. Discovery"),
            (
                VxFoundationLabTab::DollarBillWaveformAndAudioLab,
                "2. 24-Bit Reels",
            ),
            (
                VxFoundationLabTab::PriorArtAndLineage,
                "3. Rescue & De-Clip",
            ),
            (
                VxFoundationLabTab::LicensingAndOemKitZip,
                "4. Dual-Track Kit",
            ),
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
            ui.label(
                "VX-Voice v3.2 executes deterministic harmonic vocal stroke rescue and scale-free C1 Hermite crest restoration in 640 frames (13.33 ms @ 48 kHz) with zero neural weights.",
            );
            ui.horizontal_wrapped(|ui| {
                for (zm, z_lbl) in [
                    (ChartZoomInspection::DualSideBySide, "Side-by-Side Charts"),
                    (ChartZoomInspection::ZoomFemale2x, "Zoom Female 2x"),
                    (ChartZoomInspection::ZoomMale2x, "Zoom Male 2x"),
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
                    (
                        VxTrackContentKind::FullMixedMusicMaster,
                        "Full Mix (Locked Out)",
                    ),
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

/// Renders the `ActiveWorkstationModal::VxUnifiedHardwareAndKitsHub` body inside the modal scroll area.
pub(crate) fn render_vx_unified_hardware_and_kits_hub_modal_body(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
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
        if ui
            .button("Verify Law 72 Concert PA Servo & Milan-AVB / AES3")
            .clicked()
        {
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
