// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Phase 4 GPUI Workstation Modal Sheets (Preferences, Controlled Update Check, Laws 31–34
//! Batch Queue & Shadow-Mirror, Clean-Room Sampler & Zero-Handle `.dslibrary` Mount,
//! 6-Container Dual-Codec & 3-Tier DRM-Free Export, 972-Microphone Picker, RFC-0029 Shortcuts,
//! and Dirty-Close Confirmation).

#![forbid(unsafe_code)]

use super::*;
use crate::theme;
use gpui::{Context, IntoElement, div, prelude::*, px};

/// Renders whichever Phase-4 workstation modal is currently open.
pub fn render_active_workstation_modal(
    app: &VectraCraftGpuiApp,
    modal: ActiveWorkstationModal,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> impl IntoElement {
    match modal {
        ActiveWorkstationModal::Preferences => render_preferences_modal(app, cx),
        ActiveWorkstationModal::UpdateManager => render_update_modal(app, cx),
        ActiveWorkstationModal::BatchQueue => render_batch_queue_modal(app, cx),
        ActiveWorkstationModal::SamplerImport => render_sampler_import_modal(app, cx),
        ActiveWorkstationModal::DualCodecExport => render_dual_codec_export_modal(app, cx),
        ActiveWorkstationModal::MicPicker => render_mic_picker_modal(app, cx),
        ActiveWorkstationModal::ShortcutOverlay => render_shortcut_overlay_modal(cx),
        ActiveWorkstationModal::DirtyCloseConfirm => render_dirty_close_modal(app, cx),
        ActiveWorkstationModal::VxVoiceFoundationLab => {
            crate::app::render_vx_voice_foundation_lab_modal(app, cx)
        }
        ActiveWorkstationModal::VxUnifiedHardwareAndKitsHub => {
            crate::app::render_vx_system_spine_hub_modal(app, cx)
        }
    }
}

fn render_preferences_modal(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let draft = &app.hub.prefs_draft;
    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .p(px(10.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::accent_ink())
                        .child("1. AUDIO ENGINE & SAMPLE RATE / RECONSTRUCT SEED"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(small_btn(
                            "pref-sr-44k",
                            "44.1 kHz",
                            app.hub.preferred_sample_rate_hz == 44_100,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.preferred_sample_rate_hz = 44_100;
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-sr-48k",
                            "48.0 kHz",
                            app.hub.preferred_sample_rate_hz == 48_000,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.preferred_sample_rate_hz = 48_000;
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-sr-96k",
                            "96.0 kHz",
                            app.hub.preferred_sample_rate_hz == 96_000,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.preferred_sample_rate_hz = 96_000;
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-seed-step",
                            format!("Default Seed: {}", draft.reconstruct.default_seed.max(1)),
                            false,
                            false,
                            cx,
                            |this, cx| {
                                let next =
                                    (this.hub.prefs_draft.reconstruct.default_seed.max(1) % 8) + 1;
                                this.hub.prefs_draft.reconstruct.default_seed = next;
                                cx.notify();
                            },
                        )),
                ),
        )
        .child(
            div()
                .p(px(10.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::accent_ink())
                        .child("2. DEFAULT DRM-FREE EXPORT TIER & REPORT FORMAT"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(small_btn(
                            "pref-tier-1",
                            "Tier 1: Rosetta RMS1",
                            app.hub.default_export_tier == ExportTier::RosettaMasterCatalog,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.default_export_tier = ExportTier::RosettaMasterCatalog;
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-tier-2",
                            "Tier 2: Consumer 16-bit",
                            app.hub.default_export_tier == ExportTier::ConsumerPlayOnly,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.default_export_tier = ExportTier::ConsumerPlayOnly;
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-tier-3",
                            "Tier 3: DAW Dual-Codec",
                            app.hub.default_export_tier == ExportTier::DawDualCodec,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.default_export_tier = ExportTier::DawDualCodec;
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-report-fmt",
                            format!(
                                "Report: {}",
                                draft.report.default_export_format.to_uppercase()
                            ),
                            false,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.prefs_draft.report.default_export_format = match this
                                    .hub
                                    .prefs_draft
                                    .report
                                    .default_export_format
                                    .as_str()
                                {
                                    "pdf" => "markdown".to_owned(),
                                    "markdown" => "docx".to_owned(),
                                    _ => "pdf".to_owned(),
                                };
                                cx.notify();
                            },
                        )),
                ),
        )
        .child(
            div()
                .p(px(10.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::accent_ink())
                        .child("3. ROSETTA RSB1 SWATCH PATH, UI THEME & LAUNCH UPDATE CHECK"),
                )
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_xs()
                        .text_color(theme::ink())
                        .child(format!(
                            "Rosetta RSB1 Path: {}",
                            app.hub.rosetta_rsb1_path.display()
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(small_btn(
                            "pref-theme-toggle",
                            format!("Theme: {}", draft.artcraft.theme),
                            draft.artcraft.theme == "dark",
                            false,
                            cx,
                            |this, cx| {
                                this.hub.prefs_draft.artcraft.theme =
                                    if this.hub.prefs_draft.artcraft.theme == "dark" {
                                        "light".to_owned()
                                    } else {
                                        "dark".to_owned()
                                    };
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-freq-scale",
                            format!("Scale: {}", draft.workspace.frequency_scale),
                            false,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.prefs_draft.workspace.frequency_scale =
                                    match this.hub.prefs_draft.workspace.frequency_scale.as_str() {
                                        "linear" => "log".to_owned(),
                                        "log" => "mel".to_owned(),
                                        _ => "linear".to_owned(),
                                    };
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "pref-upd-launch",
                            format!(
                                "Check Updates on Launch: {}",
                                if draft.updates.check_on_launch {
                                    "ON"
                                } else {
                                    "OFF"
                                }
                            ),
                            draft.updates.check_on_launch,
                            false,
                            cx,
                            |this, cx| {
                                this.hub.prefs_draft.updates.check_on_launch =
                                    !this.hub.prefs_draft.updates.check_on_launch;
                                cx.notify();
                            },
                        )),
                )
                .child(
                    div()
                        .pt(px(4.0))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(theme::PANEL_GAP_PX))
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .bg(theme::invert_bg())
                                .text_color(theme::invert_fg())
                                .text_size(px(10.0))
                                .child("ARTCRAFT INVERT"),
                        )
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .bg(theme::wash_selected())
                                .hover(|s| s.bg(theme::wash_hover()))
                                .border_1()
                                .border_color(theme::line_strong())
                                .text_color(theme::sidebar_ink())
                                .text_size(px(10.0))
                                .child(format!(
                                    "HUD {:.2}em · Bar {:.0}/{:.0}/{:.0}px · Wave {:.1}/{:.1}px",
                                    theme::HUD_TRACKING_EM,
                                    theme::TITLEBAR_HEIGHT_PX,
                                    theme::HEADER_HEIGHT_PX,
                                    theme::SIDEBAR_WIDTH_PX,
                                    theme::WAVE_BAR_WIDTH_PX,
                                    theme::WAVE_BAR_STEP_PX,
                                )),
                        )
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .bg(theme::danger_wash())
                                .border_1()
                                .border_color(theme::badge_beta())
                                .text_color(theme::badge_beta())
                                .text_size(px(10.0))
                                .child("NO-DRM VERIFIED"),
                        ),
                ),
        )
        .child(app.render_autodiscovery_preferences_card(cx))
        .child(
            div()
                .flex()
                .justify_between()
                .child(small_btn(
                    "pref-reset-defaults",
                    "Reset Factory Defaults",
                    false,
                    false,
                    cx,
                    |this, cx| this.reset_preferences_to_defaults(cx),
                ))
                .child(small_btn(
                    "pref-save-apply",
                    "Save & Apply Atomically",
                    true,
                    false,
                    cx,
                    |this, cx| this.apply_and_save_preferences(cx),
                )),
        );

    modal_shell(
        "preferences-modal",
        "VECTRACRAFT PREFERENCES (CRAFT-SETTINGS TOML)",
        body,
        cx,
    )
}

fn render_update_modal(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let mut dep_list = div().flex().flex_col().gap(px(4.0));
    if let Some(rep) = &app.hub.update_report {
        for pin in &rep.craft_libs {
            dep_list = dep_list.child(
                div()
                    .font_family("Geist Mono")
                    .text_xs()
                    .text_color(theme::ink())
                    .child(format!(
                        "{} · {}={} ({})",
                        pin.crate_name,
                        pin.current_pin_kind,
                        pin.current_pin.chars().take(10).collect::<String>(),
                        if pin.update_available {
                            "update available"
                        } else {
                            "pinned"
                        }
                    )),
            );
        }
    }

    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .p(px(10.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .text_xs()
                .text_color(theme::ink())
                .child(app.hub.update_status_note.clone()),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(small_btn(
                    "upd-check-offline",
                    "Audit Pins Offline (Zero Telemetry)",
                    !app.hub.update_online_opt_in,
                    app.hub.update_busy,
                    cx,
                    |this, cx| this.trigger_update_check(false, cx),
                ))
                .child(small_btn(
                    "upd-check-online",
                    "Query Releases Online (Opt-In)",
                    app.hub.update_online_opt_in,
                    app.hub.update_busy,
                    cx,
                    |this, cx| this.trigger_update_check(true, cx),
                ))
                .child(small_btn(
                    "upd-not-now",
                    "Not Now",
                    false,
                    app.hub.update_busy,
                    cx,
                    |this, cx| this.dismiss_update_not_now(cx),
                ))
                .child(small_btn(
                    "upd-stage-later",
                    "Stage Download in Isolated Workspace",
                    false,
                    app.hub.update_busy,
                    cx,
                    |this, cx| this.stage_update_download_later(cx),
                )),
        )
        .child(dep_list);

    modal_shell(
        "update-manager-modal",
        "CONTROLLED RELEASE & DEPENDENCY UPDATE CHECK",
        body,
        cx,
    )
}

fn render_batch_queue_modal(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let mut rows = div().flex().flex_col().gap(px(6.0));
    if app.hub.batch_queue.is_empty() {
        rows = rows.child(
            div()
                .text_xs()
                .text_color(theme::muted())
                .child("No batch items processed yet. Click Run Active Stem in Batch Queue to execute Laws 31–34 off-thread."),
        );
    } else {
        for (i, item) in app.hub.batch_queue.iter().enumerate() {
            rows = rows.child(
                div()
                    .p(px(8.0))
                    .bg(theme::bg())
                    .border_1()
                    .border_color(if item.passed_perceptual_gate {
                        theme::accent_400()
                    } else {
                        theme::bad()
                    })
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .font_family("Geist Mono")
                            .text_xs()
                            .text_color(theme::ink_strong())
                            .child(format!(
                                "#{}: {} ({} Hz) · micro-dropouts {}/{} healed",
                                i + 1,
                                item.path.display(),
                                item.sample_rate,
                                item.micro_dropouts_healed,
                                item.micro_dropouts_detected
                            )),
                    )
                    .child(
                        div()
                            .font_family("Geist Mono")
                            .text_xs()
                            .text_color(theme::ink())
                            .child(match &item.receipt {
                                Some(r) => format!(
                                    "{} · {:.1} dBFS",
                                    item.verdict_badge, r.integrated_rms_dbfs
                                ),
                                None => item.verdict_badge.clone(),
                            }),
                    ),
            );
        }
    }

    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(app.render_shadow_mirror_batch_card(cx))
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .child(small_btn(
                    "batch-enqueue-active",
                    if app.hub.batch_running {
                        "Running Off-Thread..."
                    } else {
                        "Run Active Stem in Batch Queue"
                    },
                    true,
                    app.hub.batch_running
                        || (app.session.source.is_none() && app.session.dry.is_none()),
                    cx,
                    |this, cx| this.enqueue_current_take_and_run_batch(cx),
                ))
                .child(small_btn(
                    "batch-clear-rows",
                    "Clear Completed",
                    false,
                    app.hub.batch_queue.is_empty(),
                    cx,
                    |this, cx| {
                        this.hub.batch_queue.clear();
                        cx.notify();
                    },
                )),
        )
        .child(rows);

    modal_shell(
        "batch-queue-modal",
        "LAWS 31–34 BATCH QUEUE & NON-DESTRUCTIVE SHADOW-MIRROR / VAULT",
        body,
        cx,
    )
}

fn render_sampler_import_modal(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let summary_box = if let Some(sum) = &app.hub.last_sampler_import {
        div()
            .p(px(10.0))
            .bg(theme::bg())
            .border_1()
            .border_color(if sum.drm_refused {
                theme::danger()
            } else {
                theme::accent_400()
            })
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .text_xs()
                    .text_color(theme::ink_strong())
                    .child(format!(
                        "{} — {} ({} zones, {} healed)",
                        sum.source_name, sum.format_label, sum.zone_count, sum.healed_binding_count
                    )),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme::ink())
                    .child(sum.detail.clone()),
            )
    } else {
        div()
            .p(px(10.0))
            .bg(theme::wash())
            .border_1()
            .border_color(theme::line())
            .text_xs()
            .text_color(theme::muted())
            .child("Clean-room open sampler importer supports .dslibrary, .dspreset, .sfz, .sf2 (RIFF sfbk), and Apple Logic .exs. DRM-locked .dsproduct archives are refused by policy.")
    };

    let five_layer_note = match (
        &app.hub.last_4band_layer_set,
        &app.hub.last_5layer_export_preview,
    ) {
        (Some(split), Some((ds_xml, sfz_txt))) => format!(
            "5-Layer Split Ready ({} frames @ {} Hz, Null {:.1} dBFS) · .dspreset {} B + .sfz {} B (CC70..CC74)",
            split.frames,
            split.sample_rate,
            split.archival_null_residual_dbfs,
            ds_xml.len(),
            sfz_txt.len()
        ),
        _ => "5-Layer Transducer + Transient Export ready (.dspreset <groups> XML + .sfz CC70..CC74 regions)."
            .to_owned(),
    };

    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(small_btn(
                    "sampler-pick-file",
                    "Browse Sampler File...",
                    true,
                    false,
                    cx,
                    |this, cx| this.trigger_sampler_file_picker(cx),
                ))
                .child(small_btn(
                    "sampler-demo-sfz",
                    "Verify Clean-Room SFZ Self-Test",
                    false,
                    false,
                    cx,
                    |this, cx| {
                        let sfz = b"<control>\ndefault_path=Samples/\n<region> sample=guitar_e2.wav pitch_keycenter=e2\n";
                        this.import_sampler_bytes("clean_room_guitar.sfz", sfz, cx);
                    },
                ))
                .child(small_btn(
                    "sampler-test-drm-guard",
                    "Verify .dsproduct DRM Refusal Guard",
                    false,
                    false,
                    cx,
                    |this, cx| {
                        this.import_sampler_bytes("EncryptedCommercial.dsproduct", b"locked", cx);
                    },
                ))
                .child(small_btn(
                    "sampler-mount-folder-zc",
                    "Mount Loose WAV/SFZ Folder (Zero-Copy)...",
                    false,
                    false,
                    cx,
                    |this, cx| this.trigger_mount_loose_folder_zero_copy(cx),
                ))
                .child(small_btn(
                    "sampler-selftest-zero-handle",
                    "Verify Zero-Handle .dslibrary + 1024-Burst Self-Test",
                    false,
                    false,
                    cx,
                    |this, cx| this.run_zero_handle_dslibrary_selftest(cx),
                ))
                .child(small_btn(
                    "sampler-preview-5layer",
                    "Preview 5-Layer .dspreset + .sfz",
                    app.hub.last_5layer_export_preview.is_some(),
                    false,
                    cx,
                    |this, cx| this.generate_5layer_dspreset_and_sfz_preview(cx),
                ))
                .child(small_btn(
                    "sampler-export-5layer-folder",
                    "Export 5-Layer .dspreset + .sfz...",
                    false,
                    false,
                    cx,
                    |this, cx| this.trigger_export_5layer_dspreset_and_sfz_to_folder(cx),
                )),
        )
        .child(summary_box)
        .child(
            div()
                .font_family("Geist Mono")
                .text_xs()
                .text_color(theme::muted())
                .child(five_layer_note),
        );

    modal_shell(
        "sampler-import-modal",
        "4-FORMAT CLEAN-ROOM SAMPLER, 5-LAYER EXPORT & ZERO-HANDLE WAVE-IMAGE MOUNT",
        body,
        cx,
    )
}

fn render_dual_codec_export_modal(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let mut container_row = div().flex().flex_wrap().gap(px(6.0));
    for (idx, c) in ExportContainerChoice::ALL.iter().copied().enumerate() {
        let cid = match idx {
            0 => "exp-cont-wav",
            1 => "exp-cont-bw64",
            2 => "exp-cont-flac",
            3 => "exp-cont-aiff",
            4 => "exp-cont-m4a",
            5 => "exp-cont-mp3",
            _ => "exp-cont-vcpack",
        };
        container_row = container_row.child(small_btn(
            cid,
            c.label(),
            app.hub.export_container == c,
            false,
            cx,
            move |this, cx| {
                this.hub.export_container = c;
                cx.notify();
            },
        ));
    }

    let tier_row = div()
        .flex()
        .flex_wrap()
        .gap(px(6.0))
        .child(small_btn(
            "exp-tier-rms1",
            ExportTier::RosettaMasterCatalog.label(),
            app.hub.default_export_tier == ExportTier::RosettaMasterCatalog,
            false,
            cx,
            |this, cx| {
                this.hub.default_export_tier = ExportTier::RosettaMasterCatalog;
                cx.notify();
            },
        ))
        .child(small_btn(
            "exp-tier-consumer",
            ExportTier::ConsumerPlayOnly.label(),
            app.hub.default_export_tier == ExportTier::ConsumerPlayOnly,
            false,
            cx,
            |this, cx| {
                this.hub.default_export_tier = ExportTier::ConsumerPlayOnly;
                cx.notify();
            },
        ))
        .child(small_btn(
            "exp-tier-dual",
            ExportTier::DawDualCodec.label(),
            app.hub.default_export_tier == ExportTier::DawDualCodec,
            false,
            cx,
            |this, cx| {
                this.hub.default_export_tier = ExportTier::DawDualCodec;
                cx.notify();
            },
        ));

    let has_take = app.session.source.is_some() || app.session.dry.is_some();
    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_xs()
                .text_color(theme::accent_ink())
                .child("1. SELECT 6-CONTAINER CARRIER OR PURE .VCPACK (LAW 38 — IEEE CRC-32 VERIFIED)"),
        )
        .child(container_row)
        .child(
            div()
                .text_xs()
                .text_color(theme::accent_ink())
                .child("2. SELECT 3-TIER DRM-FREE EXPORT CONTRACT (LAW 42)"),
        )
        .child(tier_row)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(small_btn(
                    "exp-dual-choose-folder",
                    "Export Atomically to Folder...",
                    true,
                    !has_take,
                    cx,
                    |this, cx| this.trigger_dual_codec_export_dialog(cx),
                ))
                .child(small_btn(
                    "exp-probe-vcs1msb1",
                    "Package & Probe Multi-Signal VCS1MSB1",
                    app.hub.active_multi_signal_bundle.is_some(),
                    !has_take,
                    cx,
                    |this, cx| this.build_and_probe_active_multi_signal_bundle(cx),
                )),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme::muted())
                .child(
                    app.hub
                        .last_export_summary
                        .clone()
                        .unwrap_or_else(|| "Every Dual-Codec file self-verifies the embedded VCS1 pocket via probe_any_dual_codec_container before commit.".to_owned()),
                ),
        );

    modal_shell(
        "dual-codec-export-modal",
        "6-CONTAINER DUAL-CODEC & 3-TIER DRM-FREE EXPORT",
        body,
        cx,
    )
}

fn render_mic_picker_modal(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let matches = app.hub.filtered_mics();
    let total = matches.len();
    let page_size = 12_usize;
    let start = app.hub.mic_page_offset.min(total.saturating_sub(1));
    let end = start.saturating_add(page_size).min(total);

    let quick_filters = [
        ("mic-q-all", "All (972)", ""),
        ("mic-q-neumann", "Neumann", "neumann"),
        ("mic-q-shure", "Shure", "shure"),
        ("mic-q-senn", "Sennheiser", "sennheiser"),
        ("mic-q-akg", "AKG", "akg"),
        ("mic-q-royer", "Ribbon / Royer", "royer"),
        ("mic-q-omni", "Omni", "omni"),
        ("mic-q-fig8", "Figure-8", "figure"),
    ];
    let mut filter_row = div().flex().flex_wrap().gap(px(4.0));
    for (fid, flabel, fval) in quick_filters {
        filter_row = filter_row.child(small_btn(
            fid,
            flabel,
            app.hub.mic_filter_query == fval,
            false,
            cx,
            move |this, cx| {
                this.hub.mic_filter_query = fval.to_owned();
                this.hub.mic_page_offset = 0;
                cx.notify();
            },
        ));
    }

    let active_cat_idx = app
        .session
        .rig
        .mics
        .get(app.session.rig.selected_mic)
        .map(|m| m.catalog_index)
        .unwrap_or(0);

    let mut list = div().flex().flex_col().gap(px(4.0));
    for (row_i, &(cat_idx, mic)) in matches[start..end].iter().enumerate() {
        let row_id = match row_i {
            0 => "mic-pick-0",
            1 => "mic-pick-1",
            2 => "mic-pick-2",
            3 => "mic-pick-3",
            4 => "mic-pick-4",
            5 => "mic-pick-5",
            6 => "mic-pick-6",
            7 => "mic-pick-7",
            8 => "mic-pick-8",
            9 => "mic-pick-9",
            10 => "mic-pick-10",
            _ => "mic-pick-11",
        };
        list = list.child(small_btn(
            row_id,
            format!(
                "#{:03} · {} — {}",
                cat_idx + 1,
                mic.display_name(),
                mic.renderer_profile.id()
            ),
            cat_idx == active_cat_idx,
            false,
            cx,
            move |this, cx| {
                this.session.set_mic_catalog_index(cat_idx);
                this.mark_workstation_dirty("Select Microphone");
                this.status_line = format!("Selected catalog microphone #{}.", cat_idx + 1);
                cx.notify();
            },
        ));
    }

    let body = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(filter_row)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_xs()
                        .text_color(theme::muted())
                        .child(format!(
                            "Showing {}..{} of {} catalog microphones",
                            if total == 0 { 0 } else { start + 1 },
                            end,
                            total
                        )),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(4.0))
                        .child(small_btn(
                            "mic-page-prev",
                            "Prev Page",
                            false,
                            start == 0,
                            cx,
                            move |this, cx| {
                                this.hub.mic_page_offset =
                                    this.hub.mic_page_offset.saturating_sub(page_size);
                                cx.notify();
                            },
                        ))
                        .child(small_btn(
                            "mic-page-next",
                            "Next Page",
                            false,
                            end >= total,
                            cx,
                            move |this, cx| {
                                if end < total {
                                    this.hub.mic_page_offset =
                                        this.hub.mic_page_offset.saturating_add(page_size);
                                }
                                cx.notify();
                            },
                        )),
                ),
        )
        .child(list);

    modal_shell(
        "mic-picker-modal",
        "SEARCHABLE 972-MICROPHONE STUDIO CATALOG PICKER",
        body,
        cx,
    )
}

fn render_shortcut_overlay_modal(
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let rows: [(&'static str, &'static str); 12] = [
        ("Space", "Play / Pause gapless native audio transport"),
        (
            "B",
            "Loudness-Matched A/B Instant Bypass (Original vs Active Take)",
        ),
        ("? or Cmd/Ctrl + K", "Toggle Keyboard Shortcut Overlay"),
        (
            "Cmd/Ctrl + ,",
            "Open Persistent Preferences Modal (craft-settings)",
        ),
        (
            "1 / 2 / 3 / 4",
            "Switch Display Take (Original / Dry / Capture / Preview)",
        ),
        ("Cmd/Ctrl + Z", "64-Step Non-Destructive Undo"),
        ("Cmd/Ctrl + Shift + Z", "64-Step Non-Destructive Redo"),
        ("= / - / 0", "Zoom In / Zoom Out / Fit Full Timeline"),
        ("Drag Canvas", "Select Stage-2 Time Region"),
        (
            "Shift + Drag Canvas",
            "Draw 2-D Harmonic Thread Isolation Box",
        ),
        ("F1", "Open Studio Guide, Codec Manifesto & White Paper"),
        ("Escape", "Dismiss Modal / Close Menu / Stop Transport"),
    ];
    let mut table = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(crate::app::render_vx_voice_command_palette_rows(cx));
    for (key, desc) in rows {
        table = table.child(
            div()
                .p(px(6.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_xs()
                        .text_color(theme::accent_ink())
                        .child(key),
                )
                .child(div().text_xs().text_color(theme::ink()).child(desc)),
        );
    }
    modal_shell(
        "shortcut-overlay-modal",
        "RFC-0029 KEYBOARD & CANVAS SHORTCUT OVERLAY",
        table,
        cx,
    )
}

fn render_dirty_close_modal(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let action_desc = match app.hub.pending_dirty_close {
        Some(PendingDirtyCloseTarget::QuitApplication) => "quitting VectraCraft",
        _ => "closing the active session",
    };
    let body = div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .p(px(12.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::bad())
                .text_xs()
                .text_color(theme::ink_strong())
                .child(format!(
                    "Unsaved workstation edits detected ({} recorded ledger revision(s) in '{}'). Save your .scproj bundle before {action_desc}, or discard changes?",
                    app.hub.recorded_revision_count.max(1),
                    app.hub.revision_ledger.label
                )),
        )
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .child(small_btn(
                    "dirty-cancel-btn",
                    "Keep Editing (Cancel)",
                    true,
                    false,
                    cx,
                    |this, cx| this.close_workstation_modal(cx),
                ))
                .child(small_btn(
                    "dirty-save-project-btn",
                    "Save Project Folder...",
                    false,
                    false,
                    cx,
                    |this, cx| {
                        this.close_workstation_modal(cx);
                        this.trigger_save_project_dialog(cx);
                    },
                ))
                .child(small_btn(
                    "dirty-discard-btn",
                    "Discard Unsaved Changes",
                    false,
                    false,
                    cx,
                    |this, cx| this.confirm_dirty_discard(cx),
                )),
        );

    modal_shell(
        "dirty-close-confirm-modal",
        "UNSAVED SESSION CHANGES — CONFIRM CLOSE",
        body,
        cx,
    )
}
