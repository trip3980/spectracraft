// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Native GPUI View Renderers for the 4-Tab `VX-Voice Foundation Lab` Modal Sheet (`v3.2`),
//! Right-Inspector `Vocal Stroke Rescue` Card, and `Cmd/Ctrl+K` Command Palette Launch Strip.

#![forbid(unsafe_code)]

use super::ChartZoomInspection;
use crate::app::VectraCraftGpuiApp;
use crate::theme;
use gpui::{Context, Div, SharedString, Stateful, div, img, prelude::*, px};
use std::path::PathBuf;
use vx_voice_oem::{
    ALL_VX_OEM_ENDPOINT_PROFILES, CHART_FEMALE_REL_PATH, CHART_MALE_REL_PATH,
    CMD_EXPORT_VX_VOICE_OEM_KIT, CMD_OPEN_VX_VOICE_LAB, CMD_TOGGLE_UNIVERSAL_HERMITE_DECLIP,
    CMD_TOGGLE_VOCAL_STROKE_RESCUE, EMBEDDED_PRIOR_ART_LEDGER, EMBEDDED_WHITEPAPER_V3_2,
    VX_TOTAL_LATENCY_SAMPLES, VX_VOICE_LISTENING_REELS, VxFoundationDownloadTrack,
    VxFoundationLabTab, VxLegalDocPreview, VxPipelineStage, VxTrackContentKind, VxVoiceOemState,
    evaluate_foundation_download_gate, verify_vocal_stroke_rescue_stage, vx_endpoint_profile_label,
};

fn solid_btn(
    id: &'static str,
    label: impl Into<SharedString>,
    active: bool,
    disabled: bool,
    cx: &mut Context<VectraCraftGpuiApp>,
    on_click: impl Fn(&mut VectraCraftGpuiApp, &mut Context<VectraCraftGpuiApp>) + 'static,
) -> Stateful<Div> {
    let bg = if disabled {
        theme::bg()
    } else if active {
        theme::accent_wash()
    } else {
        theme::controls()
    };
    let border = if active && !disabled {
        theme::accent()
    } else {
        theme::line()
    };
    let fg = if disabled {
        theme::faint()
    } else if active {
        theme::ink_strong()
    } else {
        theme::ink()
    };
    let mut el = div()
        .id(id)
        .h(px(26.0))
        .px(px(8.0))
        .flex()
        .items_center()
        .rounded(px(theme::RADIUS_PX))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(11.0))
        .text_color(fg)
        .child(label.into());
    if !disabled {
        el = el
            .cursor_pointer()
            .on_click(cx.listener(move |this, _ev, _win, cx| {
                on_click(this, cx);
            }));
    }
    el
}

fn primary_accent_cta_btn(
    id: &'static str,
    label: impl Into<SharedString>,
    disabled: bool,
    cx: &mut Context<VectraCraftGpuiApp>,
    on_click: impl Fn(&mut VectraCraftGpuiApp, &mut Context<VectraCraftGpuiApp>) + 'static,
) -> Stateful<Div> {
    let bg = if disabled {
        theme::controls()
    } else {
        theme::accent()
    };
    let fg = if disabled {
        theme::faint()
    } else {
        theme::ink_strong()
    };
    let border = if disabled {
        theme::line()
    } else {
        theme::accent()
    };
    let mut el = div()
        .id(id)
        .h(px(34.0))
        .px(px(14.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(theme::RADIUS_PX))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(12.0))
        .text_color(fg)
        .child(label.into());
    if !disabled {
        el = el
            .cursor_pointer()
            .on_click(cx.listener(move |this, _ev, _win, cx| {
                on_click(this, cx);
            }));
    }
    el
}

/// Renders the 4-tab `VX-Voice Foundation Lab` modal sheet inside the brutalist zero-blur GPUI shell.
pub fn render_vx_voice_foundation_lab_modal(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> Stateful<Div> {
    let lab = &app.hub.vx_voice_lab;
    let mut tab_strip = div().flex().flex_wrap().gap(px(6.0));
    for (idx, tab) in VxFoundationLabTab::ALL.iter().copied().enumerate() {
        let btn_id = match idx {
            0 => "vx-lab-tab-whitepaper",
            1 => "vx-lab-tab-waveforms",
            2 => "vx-lab-tab-prior-art",
            _ => "vx-lab-tab-oem-zip",
        };
        tab_strip = tab_strip.child(solid_btn(
            btn_id,
            tab.label(),
            lab.active_tab == tab,
            false,
            cx,
            move |this, cx| {
                this.hub.vx_voice_lab.active_tab = tab;
                cx.notify();
            },
        ));
    }

    let tab_body = match lab.active_tab {
        VxFoundationLabTab::WhitePaperAndDiscovery => render_whitepaper_tab(),
        VxFoundationLabTab::DollarBillWaveformAndAudioLab => render_waveform_and_audio_tab(app, cx),
        VxFoundationLabTab::PriorArtAndLineage => render_prior_art_tab(),
        VxFoundationLabTab::LicensingAndOemKitZip => render_licensing_and_oem_zip_tab(app, cx),
    };

    div()
        .id("vx-voice-foundation-lab-modal")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::sunken_shade())
        .child(
            div()
                .w(px(960.0))
                .max_h(px(680.0))
                .p(px(16.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .bg(theme::panel())
                .border_1()
                .border_color(theme::line_strong())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pb(px(8.0))
                        .border_b_1()
                        .border_color(theme::line())
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(theme::ink_strong())
                                .child(format!(
                                    "VX-VOICE v3.2 FOUNDATION LAB, WHITE PAPER & OEM STARTER KIT ({} B SRAM · {} SAMPLES / 12.67 MS)",
                                    VxVoiceOemState::state_size_bytes(),
                                    VX_TOTAL_LATENCY_SAMPLES
                                )),
                        )
                        .child(solid_btn(
                            "vx-lab-close-btn",
                            "CLOSE (ESC)",
                            false,
                            false,
                            cx,
                            |this, cx| this.close_workstation_modal(cx),
                        )),
                )
                .child(tab_strip)
                .child(tab_body),
        )
}

fn render_whitepaper_tab() -> Div {
    let badges = [
        ("CLEAN UNITY", "r = 0.9995 (M) / 0.9996 (F)"),
        ("STATIC SRAM", "17,440 B (< 24 KiB MCU TCM)"),
        ("WIRE LATENCY", "608 samples (12.67 ms @ 48 kHz)"),
        ("SQUELCH DROP", "-55.6 dB M / -56.9 dB F"),
        ("SELCAL CHIME", "< 0.25 dB err · 0 clicks"),
    ];
    let mut badge_row = div().flex().flex_wrap().gap(px(6.0));
    for (k, v) in badges {
        badge_row = badge_row.child(
            div()
                .px(px(8.0))
                .py(px(5.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme::accent_ink())
                        .child(k),
                )
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_size(px(11.0))
                        .text_color(theme::ink_strong())
                        .child(v),
                ),
        );
    }

    div().flex().flex_col().gap(px(8.0)).child(badge_row).child(
        div()
            .id("vx-whitepaper-scroll")
            .max_h(px(470.0))
            .overflow_y_scroll()
            .p(px(12.0))
            .bg(theme::bg())
            .border_1()
            .border_color(theme::line())
            .font_family("Geist Mono")
            .text_size(px(11.0))
            .text_color(theme::ink())
            .child(EMBEDDED_WHITEPAPER_V3_2),
    )
}

fn render_waveform_and_audio_tab(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> Div {
    let lab = &app.hub.vx_voice_lab;
    let zoom_row = div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_xs()
                .text_color(theme::accent_ink())
                .child("300-DPI DOLLAR-BILL WAVEFORM & 10-BAND FORENSIC SHEETS (CLICK ZOOM BUTTONS TO INSPECT)"),
        )
        .child(
            div()
                .flex()
                .gap(px(4.0))
                .child(solid_btn(
                    "vx-zoom-dual",
                    "Dual Overview (1x)",
                    lab.chart_zoom == ChartZoomInspection::DualSideBySide,
                    false,
                    cx,
                    |this, cx| {
                        this.hub.vx_voice_lab.chart_zoom = ChartZoomInspection::DualSideBySide;
                        cx.notify();
                    },
                ))
                .child(solid_btn(
                    "vx-zoom-female",
                    "Inspect Female ATC Sheet (2x)",
                    lab.chart_zoom == ChartZoomInspection::ZoomFemale2x,
                    false,
                    cx,
                    |this, cx| {
                        this.hub.vx_voice_lab.chart_zoom = ChartZoomInspection::ZoomFemale2x;
                        cx.notify();
                    },
                ))
                .child(solid_btn(
                    "vx-zoom-male",
                    "Inspect Male Shipboard Sheet (2x)",
                    lab.chart_zoom == ChartZoomInspection::ZoomMale2x,
                    false,
                    cx,
                    |this, cx| {
                        this.hub.vx_voice_lab.chart_zoom = ChartZoomInspection::ZoomMale2x;
                        cx.notify();
                    },
                )),
        );

    let charts_box = match lab.chart_zoom {
        ChartZoomInspection::DualSideBySide => div()
            .flex()
            .gap(px(8.0))
            .child(
                div()
                    .flex_1()
                    .p(px(6.0))
                    .bg(theme::bg())
                    .border_1()
                    .border_color(theme::line())
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme::ink_strong())
                            .child("Female ATC Dollar-Bill Sheet (clb — r = 0.9996 clean / 0.7824 restored)"),
                    )
                    .child(img(PathBuf::from(CHART_FEMALE_REL_PATH)).w_full().h(px(176.0))),
            )
            .child(
                div()
                    .flex_1()
                    .p(px(6.0))
                    .bg(theme::bg())
                    .border_1()
                    .border_color(theme::line())
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme::ink_strong())
                            .child("Male Shipboard Dollar-Bill Sheet (rms — r = 0.9995 clean / 0.9487 restored)"),
                    )
                    .child(img(PathBuf::from(CHART_MALE_REL_PATH)).w_full().h(px(176.0))),
            ),
        ChartZoomInspection::ZoomFemale2x => div()
            .p(px(8.0))
            .bg(theme::bg())
            .border_1()
            .border_color(theme::accent())
            .child(img(PathBuf::from(CHART_FEMALE_REL_PATH)).w_full().h(px(236.0))),
        ChartZoomInspection::ZoomMale2x => div()
            .p(px(8.0))
            .bg(theme::bg())
            .border_1()
            .border_color(theme::accent())
            .child(img(PathBuf::from(CHART_MALE_REL_PATH)).w_full().h(px(236.0))),
    };

    let mut reels_col = div().flex().flex_col().gap(px(6.0));
    for (r_idx, reel) in VX_VOICE_LISTENING_REELS.iter().enumerate() {
        let mut cue_row = div().flex().flex_wrap().gap(px(6.0));
        for (c_idx, cue) in reel.cues.iter().enumerate() {
            let cue_id: &'static str = match (r_idx, c_idx) {
                (0, 0) => "vx-cue-r1-0",
                (0, 1) => "vx-cue-r1-1",
                (0, _) => "vx-cue-r1-2",
                (1, 0) => "vx-cue-r2-0",
                (1, 1) => "vx-cue-r2-1",
                (1, _) => "vx-cue-r2-2",
                (_, 0) => "vx-cue-r3-0",
                _ => "vx-cue-r3-1",
            };
            let secs = cue.cue_seconds;
            let is_active =
                lab.active_reel_idx == r_idx && (lab.active_cue_seconds - secs).abs() < 0.05;
            cue_row = cue_row.child(solid_btn(
                cue_id,
                cue.button_label,
                is_active,
                false,
                cx,
                move |this, cx| this.audition_vx_voice_reel_at_cue(r_idx, secs, cx),
            ));
        }
        reels_col = reels_col.child(
            div()
                .p(px(8.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::ink_strong())
                                .child(reel.title),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(theme::muted())
                                .child(reel.subtitle),
                        ),
                )
                .child(cue_row),
        );
    }

    div().child(
        div()
            .id("vx-waveform-lab-scroll")
            .max_h(px(520.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(zoom_row)
            .child(charts_box)
            .child(
                div()
                    .px(px(8.0))
                    .py(px(6.0))
                    .bg(theme::chrome())
                    .border_1()
                    .border_color(theme::line())
                    .font_family("Geist Mono")
                    .text_size(px(11.0))
                    .text_color(theme::accent_ink())
                    .child(lab.active_cue_note.clone()),
            )
            .child(reels_col),
    )
}

fn render_prior_art_tab() -> Div {
    let pillars = [
        (
            "1. COPIED CODE / WEIGHTS",
            "0 lines · 0 neural weights · 0 patents",
        ),
        (
            "2. BORROWED TEXTBOOK DSP",
            "Cooley-Tukey 1965 · Ephr.-Malah 1984 · Martin 1994 · Bristow-Johnson 1994",
        ),
        (
            "3. NEW VECTRACRAFT PHYSICS",
            "5 Vocal-Stroke Inventions (C1 Crest Arch, Hop-1 Female Pinch, Single-Wire SELCAL, Asymmetric LR-4 Glottal, Continuous u^2/u^3 Air)",
        ),
    ];
    let mut row = div().flex().gap(px(8.0));
    for (title, desc) in pillars {
        row = row.child(
            div()
                .flex_1()
                .p(px(8.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme::accent_ink())
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme::ink_strong())
                        .child(desc),
                ),
        );
    }

    div().flex().flex_col().gap(px(8.0)).child(row).child(
        div()
            .id("vx-prior-art-scroll")
            .max_h(px(450.0))
            .overflow_y_scroll()
            .p(px(12.0))
            .bg(theme::bg())
            .border_1()
            .border_color(theme::line())
            .font_family("Geist Mono")
            .text_size(px(11.0))
            .text_color(theme::ink())
            .child(EMBEDDED_PRIOR_ART_LEDGER),
    )
}

fn render_licensing_and_oem_zip_tab(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> Div {
    let lab = &app.hub.vx_voice_lab;
    let gate = evaluate_foundation_download_gate(
        lab.download_track,
        lab.acknowledged_terms_and_peripheral_notice,
    );

    let science_active =
        lab.download_track == VxFoundationDownloadTrack::ScienceAndPersonalTinkeringVcsal;
    let comm_active =
        lab.download_track == VxFoundationDownloadTrack::CommercialOemEvaluationAndLicensing;

    let radio_cards = div()
        .flex()
        .gap(px(8.0))
        .child(
            div()
                .id("vx-track-science-card")
                .flex_1()
                .p(px(10.0))
                .bg(if science_active {
                    theme::accent_wash()
                } else {
                    theme::bg()
                })
                .border_1()
                .border_color(if science_active {
                    theme::accent()
                } else {
                    theme::line()
                })
                .cursor_pointer()
                .on_click(cx.listener(|this, _ev, _win, cx| {
                    this.hub.vx_voice_lab.download_track =
                        VxFoundationDownloadTrack::ScienceAndPersonalTinkeringVcsal;
                    cx.notify();
                }))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::ink_strong())
                        .child(format!(
                            "{} {}",
                            if science_active { "(●)" } else { "( )" },
                            VxFoundationDownloadTrack::ScienceAndPersonalTinkeringVcsal
                                .card_title()
                        )),
                )
                .child(div().text_size(px(11.0)).text_color(theme::muted()).child(
                    VxFoundationDownloadTrack::ScienceAndPersonalTinkeringVcsal.card_summary(),
                )),
        )
        .child(
            div()
                .id("vx-track-commercial-card")
                .flex_1()
                .p(px(10.0))
                .bg(if comm_active {
                    theme::accent_wash()
                } else {
                    theme::bg()
                })
                .border_1()
                .border_color(if comm_active {
                    theme::accent()
                } else {
                    theme::line()
                })
                .cursor_pointer()
                .on_click(cx.listener(|this, _ev, _win, cx| {
                    this.hub.vx_voice_lab.download_track =
                        VxFoundationDownloadTrack::CommercialOemEvaluationAndLicensing;
                    cx.notify();
                }))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::ink_strong())
                        .child(format!(
                            "{} {}",
                            if comm_active { "(●)" } else { "( )" },
                            VxFoundationDownloadTrack::CommercialOemEvaluationAndLicensing
                                .card_title()
                        )),
                )
                .child(div().text_size(px(11.0)).text_color(theme::muted()).child(
                    VxFoundationDownloadTrack::CommercialOemEvaluationAndLicensing.card_summary(),
                )),
        );

    let mut preview_btns = div().flex().flex_wrap().gap(px(6.0));
    for (idx, doc) in VxLegalDocPreview::ALL.iter().copied().enumerate() {
        let id = match idx {
            0 => "vx-legal-preview-vcsal",
            1 => "vx-legal-preview-comm",
            _ => "vx-legal-preview-notice",
        };
        let is_open = lab.inline_legal_preview == Some(doc);
        preview_btns = preview_btns.child(solid_btn(
            id,
            format!("Preview {}", doc.label()),
            is_open,
            false,
            cx,
            move |this, cx| {
                this.hub.vx_voice_lab.inline_legal_preview =
                    if this.hub.vx_voice_lab.inline_legal_preview == Some(doc) {
                        None
                    } else {
                        Some(doc)
                    };
                cx.notify();
            },
        ));
    }

    let mut body = div()
        .id("vx-oem-zip-tab-scroll")
        .max_h(px(520.0))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(radio_cards)
        .child(preview_btns);

    if let Some(doc) = lab.inline_legal_preview {
        body = body.child(
            div()
                .id("vx-inline-legal-doc-scroll")
                .max_h(px(180.0))
                .overflow_y_scroll()
                .p(px(10.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .font_family("Geist Mono")
                .text_size(px(10.5))
                .text_color(theme::ink())
                .child(doc.body_text()),
        );
    }

    let ack_label = if lab.acknowledged_terms_and_peripheral_notice {
        "[✓] I acknowledge the selected license terms (VCSAL-1.0 or Commercial OEM Evaluation) and the Non-Safety-of-Life Peripheral Notice."
    } else {
        "[ ] I acknowledge the selected license terms (VCSAL-1.0 or Commercial OEM Evaluation) and the Non-Safety-of-Life Peripheral Notice."
    };

    body = body
        .child(solid_btn(
            "vx-ack-terms-checkbox",
            ack_label,
            lab.acknowledged_terms_and_peripheral_notice,
            false,
            cx,
            |this, cx| {
                this.hub
                    .vx_voice_lab
                    .acknowledged_terms_and_peripheral_notice = !this
                    .hub
                    .vx_voice_lab
                    .acknowledged_terms_and_peripheral_notice;
                cx.notify();
            },
        ))
        .child(
            div()
                .p(px(8.0))
                .bg(theme::chrome())
                .border_1()
                .border_color(if gate.allow_kit_zip_download {
                    theme::accent()
                } else {
                    theme::line()
                })
                .text_size(px(11.0))
                .text_color(if gate.allow_kit_zip_download {
                    theme::accent_ink()
                } else {
                    theme::muted()
                })
                .child(format!(
                    "SPDX {} — {}",
                    gate.active_license_spdx, gate.status_banner
                )),
        )
        .child(primary_accent_cta_btn(
            "vx-download-oem-kit-cta",
            "Download VX-Voice OEM Starter Kit (.zip)",
            !gate.allow_kit_zip_download,
            cx,
            |this, cx| this.trigger_export_vx_voice_oem_kit_zip(cx),
        ));

    if let Some(receipt) = &lab.last_kit_export_receipt {
        body = body.child(
            div()
                .p(px(8.0))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::accent())
                .font_family("Geist Mono")
                .text_size(px(10.5))
                .text_color(theme::ink_strong())
                .child(receipt.clone()),
        );
    }

    div().child(body)
}

fn stage0_telemetry_badge(label: &'static str, value: impl Into<SharedString>) -> Div {
    div()
        .px(px(7.0))
        .py(px(3.5))
        .rounded(px(theme::RADIUS_PX))
        .bg(theme::telemetry_badge_bg())
        .border_1()
        .border_color(theme::line())
        .flex()
        .items_center()
        .gap(px(5.0))
        .child(
            div()
                .font_family("Geist Mono")
                .text_size(px(10.0))
                .text_color(theme::muted())
                .child(label),
        )
        .child(
            div()
                .font_family("Geist Mono")
                .text_size(px(10.5))
                .text_color(theme::ink_strong())
                .child(value.into()),
        )
}

/// Renders the right-inspector Stage-0 Pre-Ingest Conditioning card combining:
/// 1. `< 1%` CPU Acoustic Routing Telemetry badges (`VOICE` / `POLYPHONIC MUSIC` / `SIGNALING TONE` / `SILENCE` + `CLIPPED PLATEAUS`),
/// 2. `Universal C1 Crest De-Clip (Music & Voice)` (`vx.audio.toggle_universal_hermite_declip`),
/// 3. `VX-Voice v3.2 Vocal Stroke Rescue` (`vx.audio.toggle_vocal_stroke_rescue`) with Firewall B automatic polyphonic lockout and 48-step Undo/Redo.
pub fn render_vocal_stroke_rescue_inspector_card(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> Div {
    let lab = &app.hub.vx_voice_lab;
    let stage_gate = verify_vocal_stroke_rescue_stage(lab.track_content_kind, lab.pipeline_stage);
    let has_audio = app.session.active_display_artifact().is_some();

    let detected_class_txt = lab
        .content_analysis
        .map_or("SILENCE", |rep| rep.detected_class.badge_label());
    let mut telemetry_strip = div()
        .flex()
        .flex_wrap()
        .gap(px(4.0))
        .child(stage0_telemetry_badge("CLASS", detected_class_txt))
        .child(stage0_telemetry_badge(
            "CLIPPED PLATEAUS",
            format!("{}", lab.detected_clipped_plateaus),
        ));
    if let Some(rep) = lab.last_declip_report {
        let gain_db = 20.0 * rep.stereo_linked_headroom_gain.max(1.0e-6).log10();
        telemetry_strip = telemetry_strip.child(stage0_telemetry_badge(
            "LAST DE-CLIP",
            format!("{} REPAIRED · {gain_db:+.2} dB", rep.repaired_plateaus),
        ));
    }

    let mut content_btns = div().flex().flex_wrap().gap(px(4.0));
    for (idx, kind) in VxTrackContentKind::ALL.iter().copied().enumerate() {
        let id = match idx {
            0 => "vx-kind-speech",
            1 => "vx-kind-vocal-stem",
            2 => "vx-kind-poly-inst",
            _ => "vx-kind-full-mix",
        };
        content_btns = content_btns.child(solid_btn(
            id,
            kind.label(),
            lab.track_content_kind == kind,
            false,
            cx,
            move |this, cx| {
                this.hub.vx_voice_lab.track_content_kind = kind;
                cx.notify();
            },
        ));
    }

    let mut stage_btns = div().flex().flex_wrap().gap(px(4.0));
    for (idx, st) in VxPipelineStage::ALL.iter().copied().enumerate() {
        let id = match idx {
            0 => "vx-stage-preingest",
            1 => "vx-stage-poststem",
            _ => "vx-stage-masterbus",
        };
        stage_btns = stage_btns.child(solid_btn(
            id,
            st.label(),
            lab.pipeline_stage == st,
            false,
            cx,
            move |this, cx| {
                this.hub.vx_voice_lab.pipeline_stage = st;
                cx.notify();
            },
        ));
    }

    let cur_prof_idx = ALL_VX_OEM_ENDPOINT_PROFILES
        .iter()
        .position(|&p| p == lab.endpoint_profile)
        .unwrap_or(0);
    let next_prof =
        ALL_VX_OEM_ENDPOINT_PROFILES[(cur_prof_idx + 1) % ALL_VX_OEM_ENDPOINT_PROFILES.len()];

    let mut universal_row = div()
        .flex()
        .flex_wrap()
        .gap(px(4.0))
        .child(solid_btn(
            "vx-apply-universal-hermite-declip-btn",
            "Universal C1 Crest De-Clip (Music & Voice)",
            lab.detected_clipped_plateaus > 0,
            !has_audio,
            cx,
            |this, cx| this.apply_universal_hermite_declip(cx),
        ))
        .child(solid_btn(
            "vx-undo-vocal-rescue-btn",
            format!("Undo ({})", lab.rescue_undo_past.len()),
            false,
            lab.rescue_undo_past.is_empty(),
            cx,
            |this, cx| {
                let _ = this.undo_vocal_stroke_rescue(cx);
            },
        ))
        .child(solid_btn(
            "vx-redo-vocal-rescue-btn",
            format!("Redo ({})", lab.rescue_undo_future.len()),
            false,
            lab.rescue_undo_future.is_empty(),
            cx,
            |this, cx| {
                let _ = this.redo_vocal_stroke_rescue(cx);
            },
        ));
    if stage_gate.is_ok() {
        universal_row = universal_row.child(solid_btn(
            "vx-apply-vocal-rescue-btn",
            "Run Vocal Stroke Rescue",
            true,
            !has_audio,
            cx,
            |this, cx| this.apply_or_toggle_vocal_stroke_rescue(cx),
        ));
    }

    let mut card = div()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::ink_strong())
                        .child("STAGE-0 CREST DE-CLIP & VX-VOICE v3.2 VOCAL STROKE RESCUE"),
                )
                .child(solid_btn(
                    "vx-open-lab-from-inspector",
                    "Foundation Lab & OEM Kit...",
                    false,
                    false,
                    cx,
                    |this, cx| {
                        this.open_vx_voice_foundation_lab(
                            VxFoundationLabTab::WhitePaperAndDiscovery,
                            cx,
                        );
                    },
                )),
        )
        .child(telemetry_strip)
        .child(universal_row)
        .child(content_btns)
        .child(stage_btns)
        .child(solid_btn(
            "vx-cycle-oem-endpoint-profile",
            format!(
                "Endpoint: {}",
                vx_endpoint_profile_label(lab.endpoint_profile)
            ),
            false,
            false,
            cx,
            move |this, cx| {
                this.hub.vx_voice_lab.endpoint_profile = next_prof;
                cx.notify();
            },
        ));

    if let Some(lockout_note) = &lab.auto_routing_lockout_note {
        card = card.child(
            div()
                .p(px(6.0))
                .rounded(px(theme::RADIUS_PX))
                .bg(theme::telemetry_badge_bg())
                .border_1()
                .border_color(theme::line())
                .text_size(px(10.5))
                .text_color(theme::ink())
                .child(lockout_note.clone()),
        );
    } else if let Err(rejection) = stage_gate {
        card = card.child(
            div()
                .p(px(6.0))
                .rounded(px(theme::RADIUS_PX))
                .bg(theme::telemetry_badge_bg())
                .border_1()
                .border_color(theme::line())
                .text_size(px(10.5))
                .text_color(theme::ink())
                .child(rejection.user_message()),
        );
    }

    if let Some(status) = &lab.last_rescue_status {
        card = card.child(
            div()
                .font_family("Geist Mono")
                .text_size(px(10.5))
                .text_color(theme::muted())
                .child(status.clone()),
        );
    }

    card
}

/// Renders the `VX-Voice v3.2` Command Palette quick-launch strip inside the `Cmd/Ctrl+K` overlay.
pub fn render_vx_voice_command_palette_rows(cx: &mut Context<VectraCraftGpuiApp>) -> Div {
    div()
        .p(px(8.0))
        .bg(theme::bg())
        .border_1()
        .border_color(theme::accent())
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_xs()
                .text_color(theme::accent_ink())
                .child("VX-VOICE v3.2 & STAGE-0 ENGINE PRIMITIVES (CLICK TO DISPATCH)"),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(solid_btn(
                    "cmd-toggle-universal-hermite-declip",
                    format!(
                        "{CMD_TOGGLE_UNIVERSAL_HERMITE_DECLIP} — Universal C1 Crest De-Clip (Music & Voice)"
                    ),
                    false,
                    false,
                    cx,
                    |this, cx| {
                        this.close_workstation_modal(cx);
                        this.apply_universal_hermite_declip(cx);
                    },
                ))
                .child(solid_btn(
                    "cmd-open-vx-voice-lab",
                    format!("{CMD_OPEN_VX_VOICE_LAB} — Open Foundation Lab"),
                    false,
                    false,
                    cx,
                    |this, cx| {
                        this.open_vx_voice_foundation_lab(
                            VxFoundationLabTab::WhitePaperAndDiscovery,
                            cx,
                        );
                    },
                ))
                .child(solid_btn(
                    "cmd-export-vx-voice-oem-kit",
                    format!("{CMD_EXPORT_VX_VOICE_OEM_KIT} — Export OEM Kit (.zip)"),
                    false,
                    false,
                    cx,
                    |this, cx| this.trigger_export_vx_voice_oem_kit_zip(cx),
                ))
                .child(solid_btn(
                    "cmd-toggle-vocal-stroke-rescue",
                    format!("{CMD_TOGGLE_VOCAL_STROKE_RESCUE} — Run Vocal Stroke Rescue"),
                    false,
                    false,
                    cx,
                    |this, cx| {
                        this.close_workstation_modal(cx);
                        this.apply_or_toggle_vocal_stroke_rescue(cx);
                    },
                )),
        )
}
