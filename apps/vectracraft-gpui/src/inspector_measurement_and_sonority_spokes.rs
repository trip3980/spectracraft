// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Observational Signal Measurements & Vector Re-Bodying 7-Gate Sonority Audit GPUI Spoke Cards.
//!
//! Extracted leaf spoke of `inspector_pro_spokes` (`Law 10` Anti-Web Hub-and-Spoke Topology:
//! zero sideways spoke-to-spoke imports and `< 400` lines).

#![forbid(unsafe_code)]

use super::*;
use vectracraft_mono::app_session::DisplayTake;
use vectracraft_mono::metrics::{ArtifactMeasurement, MeasurementValidity};

pub(crate) fn render_measurement_card(
    app: &VectraCraftGpuiApp,
    measurement: Option<&ArtifactMeasurement>,
) -> gpui::Div {
    let active_take_label = match app.session.display.take {
        DisplayTake::Original => "Original",
        DisplayTake::Dry => "Stage 1-2 Dry",
        DisplayTake::Capture => "Stages 3-5 Capture",
        DisplayTake::CandidatePreview => "Stage 1 Candidate Preview",
    };
    let has_active_artifact = app.session.active_display_artifact().is_some();
    let measurement_badge = match (has_active_artifact, measurement) {
        (false, _) => Some(("NO AUDIO", 0x6c6d78)),
        (true, None) => Some(("MEASURING...", 0x378ef0)),
        (true, Some(m)) => match m.validity {
            MeasurementValidity::Valid => Some(("VALID", 0x34d399)),
            MeasurementValidity::Silent => Some(("SILENT", 0x8e8f9c)),
            MeasurementValidity::InsufficientDuration => Some(("< 400 MS", 0xf59e0b)),
            MeasurementValidity::UnsupportedConfig => Some(("UNSUPPORTED", 0xef4444)),
        },
    };
    let (levels_line, loudness_line, spectral_line) = if let Some(m) = measurement {
        let fmt_opt = |v: Option<f64>, unit: &str| match v {
            Some(val) if val.is_finite() => format!("{val:+.1} {unit}"),
            _ => "—".to_owned(),
        };
        let fmt_pos = |v: Option<f64>, unit: &str| match v {
            Some(val) if val.is_finite() => format!("{val:.1} {unit}"),
            _ => "—".to_owned(),
        };
        let levels = format!(
            "Peak {} | RMS {} | Crest {}",
            fmt_opt(m.sample_peak_dbfs, "dBFS"),
            fmt_opt(m.rms_dbfs, "dBFS"),
            fmt_pos(m.crest_factor_db, "dB"),
        );
        let loudness = if m.loudness.available {
            format!(
                "EBU R128: {} | TP {} | LRA {}",
                fmt_opt(m.loudness.integrated_lufs, "LUFS"),
                fmt_opt(m.loudness.true_peak_dbfs, "dBTP"),
                fmt_pos(m.loudness.loudness_range_lu, "LU"),
            )
        } else {
            format!(
                "Loudness: {}",
                m.loudness
                    .note
                    .as_deref()
                    .unwrap_or("Unavailable in this build")
            )
        };
        let spectral = if let Some(spec) = &m.spectral {
            let centroid = spec
                .centroid_hz
                .filter(|v| v.is_finite())
                .map(|v| format!("{v:.0} Hz"))
                .unwrap_or_else(|| "—".to_owned());
            format!(
                "Bands L {:.0}% / M {:.0}% / H {:.0}% | Centroid {}",
                spec.low_pct, spec.mid_pct, spec.high_pct, centroid
            )
        } else {
            "Spectral bands: unavailable (silent or short)".to_owned()
        };
        (levels, loudness, spectral)
    } else if has_active_artifact {
        (
            "Computing sample peak, RMS, and crest factor off-thread...".to_owned(),
            "EBU R128 loudness pending...".to_owned(),
            "Spectral band distribution pending...".to_owned(),
        )
    } else {
        (
            "Load a WAV take to inspect observational metrics.".to_owned(),
            "EBU R128 loudness: idle".to_owned(),
            "Spectral bands: idle".to_owned(),
        )
    };
    section_card(
        &format!("Signal Measurements ({active_take_label})"),
        measurement_badge,
    )
    .child(
        div()
            .font_family("Geist Mono")
            .text_xs()
            .text_color(rgb(0xd4d4dc))
            .child(levels_line),
    )
    .child(
        div()
            .font_family("Geist Mono")
            .text_xs()
            .text_color(rgb(0xb8b9c6))
            .child(loudness_line),
    )
    .child(
        div()
            .font_family("Geist Mono")
            .text_xs()
            .text_color(rgb(0x9b9ca9))
            .child(spectral_line),
    )
    .child(
        div()
            .text_xs()
            .text_color(rgb(0x7c7d8a))
            .child("Observational only — never alters audio buffers or transport."),
    )
}

fn gate_badge_pill(code: &'static str, passed: bool) -> gpui::Div {
    let color = if passed { 0x34d399 } else { 0xef4444 };
    div()
        .px(px(5.0))
        .py(px(1.0))
        .rounded(px(theme::RADIUS_PX))
        .bg(theme::bg())
        .border_1()
        .border_color(rgb(color))
        .font_family("Geist Mono")
        .text_xs()
        .text_color(rgb(color))
        .child(format!("{code}:{}", if passed { "OK" } else { "FAIL" }))
}

pub(crate) fn render_vector_sonority_audit_card(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Div {
    let mix = app.session.vector_mix;
    let diag = app.session.vector_diagnostics.as_ref();
    let has_audio = app.session.source.is_some();
    let badge = match diag {
        None => Some(("IDLE", 0x6c6d78)),
        Some(d) if d.gates.all_gates_passed => Some(("7/7 GATES PASS", 0x34d399)),
        Some(_) => Some(("GATE ALERT", 0xef4444)),
    };

    let blend_pct = (mix.vector_blend_gain * 100.0).round() as i32;
    let controls_row = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x9ca3af))
                        .child("BaseCleanHealMask:"),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(3.0))
                        .child(action_btn(
                            "vec-base-solo",
                            "Solo",
                            mix.base_clean_solo,
                            !has_audio,
                            cx,
                            |this, cx| {
                                this.session.toggle_base_clean_solo();
                                cx.notify();
                            },
                        ))
                        .child(action_btn(
                            "vec-base-mute",
                            "Mute",
                            mix.base_clean_mute,
                            !has_audio,
                            cx,
                            |this, cx| {
                                this.session.toggle_base_clean_mute();
                                cx.notify();
                            },
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_xs()
                        .text_color(rgb(0x9ca3af))
                        .child(format!("VectorSonority ({blend_pct}%):")),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(3.0))
                        .child(action_btn(
                            "vec-layer-solo",
                            "Solo",
                            mix.vector_layer_solo,
                            !has_audio,
                            cx,
                            |this, cx| {
                                this.session.toggle_vector_layer_solo();
                                cx.notify();
                            },
                        ))
                        .child(action_btn(
                            "vec-layer-mute",
                            "Mute",
                            mix.vector_layer_mute,
                            !has_audio,
                            cx,
                            |this, cx| {
                                this.session.toggle_vector_layer_mute();
                                cx.notify();
                            },
                        ))
                        .child(action_btn(
                            "vec-blend-dn",
                            "-",
                            false,
                            !has_audio,
                            cx,
                            |this, cx| {
                                this.session.step_vector_blend_gain(-0.05);
                                cx.notify();
                            },
                        ))
                        .child(action_btn(
                            "vec-blend-up",
                            "+",
                            false,
                            !has_audio,
                            cx,
                            |this, cx| {
                                this.session.step_vector_blend_gain(0.05);
                                cx.notify();
                            },
                        )),
                ),
        );

    let mut card = section_card("Vector Re-Bodying & 7-Gate Sonority", badge).child(controls_row);
    if let Some(d) = diag {
        let g = &d.gates;
        let c = &d.bark_corridor;
        let corridor_line = format!(
            "24-Bark Corridor: occ [9..17]={}/9 | floor {:+.1} dB | ceil {:+.1} dB | γ {:.2}",
            c.occupied_bands_9_17.len(),
            c.low_mid_floor_margin_db,
            c.low_mid_ceiling_headroom_db,
            c.corridor_gain_gamma
        );
        let balance_line = format!(
            "Fund/Presence: G1 margin {:+.1} dB | G2 shelf prom {:.2} dB | G5 Δbody {:+.2} dB",
            g.gate1_margin_db, g.gate2_max_prominence_db, g.gate5_body_delta_db
        );
        let mains_tail_line = format!(
            "Sub-f0 {:.0} Hz Comb: {:+.1} dBFS | Tail {:+.1} dBFS | Overtone {:+.1} dB ({:.1}c)",
            d.detected_grid_hz,
            g.gate6_max_hum_dbfs,
            g.gate4_final_tail_rms_dbfs,
            g.gate7_overtone_ratio_db,
            g.gate7_pitch_relaxation_cents
        );
        card = card
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_xs()
                    .text_color(rgb(0xd4d7e0))
                    .child(corridor_line),
            )
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_xs()
                    .text_color(rgb(0xb8beca))
                    .child(balance_line),
            )
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_xs()
                    .text_color(rgb(0x9ca3af))
                    .child(mains_tail_line),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(3.0))
                    .child(gate_badge_pill("G1", g.gate1_tin_can_pass))
                    .child(gate_badge_pill("G2", g.gate2_smooth_shelf_pass))
                    .child(gate_badge_pill("G3", g.gate3_mono_compatibility_pass))
                    .child(gate_badge_pill("G4", g.gate4_click_continuity_pass))
                    .child(gate_badge_pill("G5", g.gate5_loudness_match_pass))
                    .child(gate_badge_pill("G6", g.gate6_mains_hum_pass))
                    .child(gate_badge_pill("G7", g.gate7_anti_sine_stream_fusion_pass)),
            );
    } else {
        card = card.child(
            div()
                .text_xs()
                .text_color(rgb(0x7c8290))
                .child("Import a WAV take to inspect 24-Bark sonority corridor, sub-f0 comb & 7-Gate perceptual margins."),
        );
    }
    card
}
