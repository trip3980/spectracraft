// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Phase 4 GPUI Workstation Toolbar Pill, Left-Pane Zero-Handle Library Card, Center-Pane
//! Two-Take A/B Strip, and Right-Pane Inspector Cards (`Laws 35–49`).

#![forbid(unsafe_code)]

use super::*;
use crate::app::artcraft_slider_row;
use crate::theme;
use gpui::{Context, div, prelude::*, px};
use vectracraft_mono::ingest_router::IngestMode;
use vectracraft_mono::vc_codec::VirtualZoneDescriptor;

pub(super) fn small_btn(
    id: &'static str,
    label: impl Into<gpui::SharedString>,
    active: bool,
    disabled: bool,
    cx: &mut Context<VectraCraftGpuiApp>,
    on_click: impl Fn(&mut VectraCraftGpuiApp, &mut Context<VectraCraftGpuiApp>) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let bg = if disabled {
        theme::bg()
    } else if active {
        theme::accent()
    } else {
        theme::controls()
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
        .border_color(theme::line())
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

pub(super) fn modal_shell(
    id: &'static str,
    title: &'static str,
    body: gpui::Div,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::rgba(0x0000_0099))
        .child(
            div()
                .w(px(760.0))
                .max_h(px(620.0))
                .p(px(16.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .bg(theme::panel())
                .border_1()
                .border_color(theme::line())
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
                                .child(title),
                        )
                        .child(small_btn(
                            "close-workstation-modal",
                            "CLOSE (ESC)",
                            false,
                            false,
                            cx,
                            |this, cx| this.close_workstation_modal(cx),
                        )),
                )
                .child(
                    div()
                        .id("workstation-modal-scroll")
                        .overflow_y_scroll()
                        .flex_1()
                        .child(body),
                ),
        )
}

/// Renders the Top-Toolbar live status pill showing `Mounted Zones`, `LRU RAM (MB / Budget MB)`,
/// and `Open FDs: 0` (`Laws 45–47`).
pub fn render_zero_copy_toolbar_pill(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Stateful<gpui::Div> {
    let zones = app.hub.virtual_mount.zones.len();
    let lru_mb = (app.hub.wave_image_lru.current_ram_bytes as f64) / (1024.0 * 1024.0);
    let cap_mb = (app.hub.wave_image_lru.max_ram_bytes as f64) / (1024.0 * 1024.0);
    let open_fds = app.hub.retained_mount_open_fds;
    small_btn(
        "toolbar-zero-copy-mount-pill",
        format!("Zones: {zones} · LRU: {lru_mb:.1}/{cap_mb:.0} MB · Open FDs: {open_fds}"),
        app.hub.active_modal == Some(ActiveWorkstationModal::SamplerImport),
        false,
        cx,
        |this, cx| this.open_workstation_modal(ActiveWorkstationModal::SamplerImport, cx),
    )
}

/// Renders the Left-Pane `Navigator & Zero-Handle Library Browser` card (`Laws 45–47` +
/// `Subsystem 10` 24-family codec inventory & `PendingUserOptIn` sample-library controls).
pub fn render_left_zero_handle_library_card(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Div {
    let zone_count = app.hub.virtual_mount.zones.len();
    let idx_kb = (app.hub.virtual_mount.descriptor_index_ram_bytes() as f64) / 1024.0;
    let lru_mb = (app.hub.wave_image_lru.current_ram_bytes as f64) / (1024.0 * 1024.0);
    let cap_mb = (app.hub.wave_image_lru.max_ram_bytes as f64) / (1024.0 * 1024.0);
    let native_codecs = app.hub.codec_inventory.native_codecs.len();
    let active_zone_label = app
        .hub
        .virtual_mount
        .zones
        .get(app.hub.active_mounted_zone_idx)
        .map(|z: &VirtualZoneDescriptor| {
            format!(
                "#{} {} ({}b · {} Hz)",
                z.zone_id, z.label, z.bits_per_sample, z.sample_rate
            )
        })
        .unwrap_or_else(|| "No external zones mounted yet.".to_owned());

    div()
        .p(px(8.0))
        .rounded(px(theme::RADIUS_PX))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme::ink())
                .child(format!("Zero-Copy Library & {native_codecs}-Codec Browser")),
        )
        .child(app.render_left_autodiscovery_library_browser_section(cx))
        .child(small_btn(
            "nav-mount-folder-zc",
            "Mount External Library (Folder)",
            false,
            false,
            cx,
            |this, cx| this.trigger_mount_loose_folder_zero_copy(cx),
        ))
        .child(small_btn(
            "nav-mount-dslibrary-zc",
            "Mount .dslibrary (Zero-Copy)",
            false,
            false,
            cx,
            |this, cx| this.trigger_mount_dslibrary_zero_copy(cx),
        ))
        .child(small_btn(
            "nav-audition-microburst",
            "Stream 1024-Frame Micro-Burst",
            app.hub.last_microburst_receipt.is_some(),
            zone_count == 0,
            cx,
            |this, cx| {
                let next_idx = if this.hub.virtual_mount.zones.is_empty() {
                    0
                } else {
                    (this.hub.active_mounted_zone_idx + 1) % this.hub.virtual_mount.zones.len()
                };
                this.audition_mounted_zone_cold_microburst(next_idx, cx);
            },
        ))
        .child(
            div()
                .font_family("Geist Mono")
                .text_size(px(10.5))
                .text_color(theme::accent_ink())
                .child(format!(
                    "Mounted Zones: {zone_count} ({idx_kb:.1} KB) · Open FDs: {} (base {})",
                    app.hub.retained_mount_open_fds, app.hub.baseline_open_fds
                )),
        )
        .child(
            div()
                .font_family("Geist Mono")
                .text_size(px(10.5))
                .text_color(theme::muted())
                .child(format!(
                    "LRU RAM: {lru_mb:.2} / {cap_mb:.0} MB (evict {}) · Ingested Catalogs: {}",
                    app.hub.wave_image_lru.eviction_count,
                    app.hub.opted_in_catalog.entries.len()
                )),
        )
        .child(
            div()
                .text_size(px(10.5))
                .text_color(theme::dim())
                .child(active_zone_label),
        )
}

/// Renders the Center-Pane `Wave-Image Canvas, Engineer Import Intent & 4-Band Transducer Audition`
/// strip (`Laws 48–49` + `Subsystems 11 & 14`).
pub fn render_center_two_take_ab_strip(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Div {
    let has_src = app.session.source.is_some();
    let has_eq = app.hub.equal_depth_result.is_some();
    let take1_active = has_src
        && (!app.hub.equal_depth_take_two_active
            || app.session.display.take == DisplayTake::Original);
    let take2_active = has_eq
        && app.hub.equal_depth_take_two_active
        && app.session.display.take == DisplayTake::CandidatePreview;

    let status_readout = if let Some(lufs) = app.hub.last_engineer_import_lufs {
        format!(
            "{} · Lift {:.0}% -> {:.1} LUFS",
            app.hub.import_intent.badge_label(),
            app.hub.import_body_lift_amount * 100.0,
            lufs
        )
    } else if let Some(res) = &app.hub.equal_depth_result {
        let r = &res.receipt;
        format!(
            "Aligned @ n0={} ({:.1} ms trim) · {}b -> {:.2} true bits · {:.1} -> {:.1} LUFS · Floor Adv {:+.1} dB",
            r.playable_onset_frame,
            r.onset_trim_ms,
            r.container_bits,
            r.detected_true_bits,
            r.raw_lufs_active,
            r.out_lufs_active,
            r.floor_advantage_over_fader_db
        )
    } else if let Some(note) = &app.hub.last_two_take_export_note {
        note.clone()
    } else {
        "Locked A/B Contract: Take 1 = Untouched Raw · Take 2 = Equal-Depth 24-Bit Re-Record (-16.0 LUFS)."
            .to_owned()
    };

    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .px(px(8.0))
        .py(px(5.0))
        .rounded(px(theme::RADIUS_PX))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(4.0))
                        .child(small_btn(
                            "ab-take1-raw",
                            "Take 1 (Untouched Raw)",
                            take1_active,
                            !has_src,
                            cx,
                            |this, cx| this.select_locked_equal_depth_ab_take(false, cx),
                        ))
                        .child(small_btn(
                            "ab-take2-equal-depth",
                            "Take 2 (Equal-Depth 24-Bit Re-Record)",
                            take2_active,
                            !has_src,
                            cx,
                            |this, cx| this.select_locked_equal_depth_ab_take(true, cx),
                        ))
                        .child(small_btn(
                            "ab-run-equal-depth",
                            "Re-Record 24-Bit Canvas",
                            has_eq,
                            !has_src,
                            cx,
                            |this, cx| this.run_equal_depth_studio_rerecord(cx),
                        ))
                        .child(small_btn(
                            "ab-export-two-take-wav",
                            "Export 2-Take A/B .wav",
                            false,
                            !has_src,
                            cx,
                            |this, cx| this.trigger_locked_two_take_ab_export_dialog(cx),
                        )),
                )
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_size(px(10.5))
                        .text_color(theme::muted())
                        .child(status_readout),
                ),
        )
        .child(app.render_center_intent_and_transducer_row(cx))
}

fn render_equal_depth_studio_inspector_card(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Div {
    let has_src = app.session.source.is_some();
    let mode_badge = if let Some(route) = &app.hub.ingest_route_receipt {
        let border = match route.mode {
            IngestMode::ForensicHeal => theme::bad(),
            IngestMode::EqualDepthStudioReRecord => theme::accent_400(),
            IngestMode::ZeroJudgmentWaveImageStream => theme::line(),
        };
        div()
            .px(px(6.0))
            .py(px(3.0))
            .bg(theme::bg())
            .border_1()
            .border_color(border)
            .text_size(px(10.5))
            .text_color(theme::ink_strong())
            .child(format!("{} — {}", route.mode.badge_label(), route.reason))
    } else {
        div()
            .text_xs()
            .text_color(theme::muted())
            .child("Router Ready: Auto-classifies Forensic Heal vs Equal-Depth 24-Bit Re-Record vs Zero-Copy Wave-Image Stream.")
    };

    let receipt_block = if let Some(res) = &app.hub.equal_depth_result {
        let r = &res.receipt;
        let imposter_flagged = r.is_prenormalized_imposter || r.detected_quantum_lsb > 2.0;
        let bits_border = if imposter_flagged {
            theme::bad()
        } else {
            theme::accent_400()
        };
        let imposter_tag = if imposter_flagged {
            " [PRE-NORMALIZED IMPOSTER]"
        } else {
            " [GENUINE BIT DEPTH]"
        };
        let soft_line = if let Some(soft) = &app.hub.soft_track_result {
            let d = &soft.diagnostics;
            format!(
                "Law 48 Soft-Track: Hiss Adv {:+.1} dB · Birdies {} · Tilt Δ {:.2} dB",
                d.hiss_advantage_over_fader_db,
                d.midband_birdie_count,
                d.harmonic_tilt_deviation_db
            )
        } else {
            "Law 48 Soft-Track standby.".to_owned()
        };
        let arena_line = if let Some(arena) = &app.hub.last_flat_arena {
            format!(
                "Law 47 Stereo Arena: {} slabs ({:.1} KB) · Corr r={:.3} · B={:.5}",
                arena.slab_buffer_count(),
                (arena.arena_ram_bytes() as f64) / 1024.0,
                arena.forensics.interchannel_corr,
                arena.forensics.stiff_inharmonicity_b
            )
        } else {
            "Law 47 4-Buffer Stereo Arena standby.".to_owned()
        };

        div()
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(
                div()
                    .px(px(6.0))
                    .py(px(2.0))
                    .bg(theme::bg())
                    .border_1()
                    .border_color(bits_border)
                    .font_family("Geist Mono")
                    .text_size(px(10.5))
                    .text_color(theme::ink_strong())
                    .child(format!(
                        "Container {}b vs True {:.2}b (Quantum Step {:.1} LSBs){imposter_tag}",
                        r.container_bits, r.detected_true_bits, r.detected_quantum_lsb
                    )),
            )
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_size(px(10.5))
                    .text_color(theme::ink())
                    .child(format!(
                        "Raw {:.1} LUFS -> Studio {:.1} LUFS (-16.0 target) | Lift {:+.2} dB | Auto Peel {:.1}%",
                        r.raw_lufs_active, r.out_lufs_active, r.applied_lift_db, r.peel_strength_pct
                    )),
            )
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_size(px(10.5))
                    .text_color(theme::muted())
                    .child(format!(
                        "Onset Trim {:.2} ms (n0={}) | DC Offset Removed {:.2} LSBs | Offset {:+.2} dB",
                        r.onset_trim_ms,
                        r.playable_onset_frame,
                        r.dc_offset_removed_lsbs,
                        r.original_capture_gain_offset_db
                    )),
            )
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_size(px(10.0))
                    .text_color(theme::dim())
                    .child(soft_line),
            )
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_size(px(10.0))
                    .text_color(theme::dim())
                    .child(arena_line),
            )
    } else {
        div()
            .text_xs()
            .text_color(theme::muted())
            .child("Click Re-Record 24-Bit Studio Canvas to inspect quantum step depth, un-gated analog floor, active K-weighted LUFS lift, and onset/DC forensics.")
    };

    div()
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
                        .child("EQUAL-DEPTH STUDIO INSPECTOR (LAWS 45–49)"),
                )
                .child(small_btn(
                    "insp-run-equal-depth",
                    "Re-Record 24-Bit",
                    app.hub.equal_depth_result.is_some(),
                    !has_src,
                    cx,
                    |this, cx| this.run_equal_depth_studio_rerecord(cx),
                )),
        )
        .child(mode_badge)
        .child(receipt_block)
        .child(artcraft_slider_row(
            "eq-depth-velocity-blend",
            "Dynamic Velocity Blend (0% Studio <-> 100% Spread)",
            app.hub.velocity_offset_blend,
            0.0,
            cx,
            |this, val, cx| this.set_equal_depth_velocity_blend(val, cx),
        ))
}

/// Renders the Equal-Depth Studio Inspector (`Laws 45–49`), Four-Layer Triangulation, Top-3
/// Rosetta Swatch, Bedroom Conditioning, Timeline `MarkerKind`, and Reversible Layer Flatten
/// cards inside the right-hand GPUI Inspector.
pub fn render_phase4_inspector_cards(
    app: &VectraCraftGpuiApp,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> gpui::Div {
    let has_audio = app.session.source.is_some() || app.session.dry.is_some();
    let equal_depth_card = render_equal_depth_studio_inspector_card(app, cx);

    // 1. Four-Layer Triangulation & Top-3 Rosetta Swatch Inspector (`Laws 39, 41–44`)
    let mut layer_tabs = div().flex().flex_wrap().gap(px(4.0));
    for (idx, tab) in TriangulationLayerFocus::ALL.iter().copied().enumerate() {
        let btn_id = match idx {
            0 => "tri-tab-l1",
            1 => "tri-tab-l2",
            2 => "tri-tab-l3",
            _ => "tri-tab-l4",
        };
        layer_tabs = layer_tabs.child(small_btn(
            btn_id,
            tab.short_label(),
            app.hub.triangulation_focus == tab,
            false,
            cx,
            move |this, cx| {
                this.hub.triangulation_focus = tab;
                match tab {
                    TriangulationLayerFocus::OriginalTake => {
                        this.select_take(DisplayTake::Original, cx);
                    }
                    TriangulationLayerFocus::PureVectorTwin => {
                        this.select_take(DisplayTake::Dry, cx);
                    }
                    TriangulationLayerFocus::WorkingTriangulatedTake => {
                        let target =
                            if this.session.capture.is_some() && !this.session.capture_stale {
                                DisplayTake::Capture
                            } else {
                                DisplayTake::Dry
                            };
                        this.select_take(target, cx);
                    }
                    TriangulationLayerFocus::RosettaTop3Swatches => cx.notify(),
                }
            },
        ));
    }

    let tri_detail = if let Some(sum) = &app.hub.triangulation_summary {
        let verdict = sum.over_edit_audit.verdict;
        let pill_border = if verdict.is_healthy() {
            theme::accent_400()
        } else {
            theme::bad()
        };
        let guardrail_txt = match sum.guardrail_status {
            GuardrailStatus::LockedAndCompetitive => "Locked & Competitive",
            GuardrailStatus::AutoBackedOffToProtectVibe => "Auto-Backed Off (Protected Vibe)",
        };
        let mut swatch_rows = div().flex().flex_col().gap(px(2.0));
        for (rank, sw) in sum.top3_swatches.iter().enumerate() {
            swatch_rows = swatch_rows.child(
                div()
                    .font_family("Geist Mono")
                    .text_size(px(10.5))
                    .text_color(theme::ink())
                    .child(format!(
                        "#{} {} — {:.1}% (d={:.3})",
                        rank + 1,
                        sw.display_name,
                        sw.similarity_pct,
                        sw.distance
                    )),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .px(px(6.0))
                    .py(px(2.0))
                    .border_1()
                    .border_color(pill_border)
                    .bg(theme::bg())
                    .text_size(px(11.0))
                    .text_color(theme::ink_strong())
                    .child(format!(
                        "OverEditVerdict: {} · {guardrail_txt}",
                        verdict.label()
                    )),
            )
            .child(
                div()
                    .font_family("Geist Mono")
                    .text_size(px(10.5))
                    .text_color(theme::muted())
                    .child(format!(
                        "L1/L2 r={:.3} | Swatch #{} | Spine {:.1}% | Match {:.1}%->{:.1}% | Body {:+.1} dB | HF Frost -{:.1} dB | Pothole {:+.1} dB",
                        sum.layer1_to_layer2_corr,
                        sum.selected_swatch_idx + 1,
                        sum.tonal_spine_fidelity * 100.0,
                        sum.match_before_pct,
                        sum.match_after_pct,
                        sum.low_body_restored_db,
                        sum.hf_frost_reduction_db,
                        sum.pothole_recovery_db
                    )),
            )
            .child(swatch_rows)
    } else {
        div()
            .text_xs()
            .text_color(theme::muted())
            .child("Click Solve 4-Layer + Top-3 Rosetta to classify SonicSignatureV1 & audit OverEditVerdict.")
    };

    let tri_card = div()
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
                        .child("FOUR-LAYER TRIANGULATION & ROSETTA SWATCHES"),
                )
                .child(small_btn(
                    "run-triangulation-btn",
                    "Solve 4-Layer + Top-3",
                    false,
                    !has_audio,
                    cx,
                    |this, cx| this.run_four_layer_triangulation_audit(cx),
                )),
        )
        .child(layer_tabs)
        .child(tri_detail);

    // 2. Reversible Vector Layer Flatten (`Laws 35–36`) & Bedroom Conditioning (`translation_layer`)
    let can_unflatten = app.hub.flatten_receipt.is_some();
    let bedroom_txt = match (
        &app.hub.last_bedroom_profile,
        app.hub.last_bedroom_note_count,
    ) {
        (Some(p), Some(n)) => format!(
            "Bedroom SNR {:+.1} dB (gain {:+.1} dB) · {n} cues (0% raw PCM)",
            p.estimated_snr_db, p.conditioned_snr_gain_db
        ),
        _ => {
            "Pre-analysis Wiener + WPE dereverb cue extraction (0% raw PCM passthrough).".to_owned()
        }
    };
    let flatten_and_bedroom_card = div()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .child(
            div()
                .text_xs()
                .text_color(theme::ink_strong())
                .child("WKB LAYER FLATTEN & BEDROOM CONDITIONING"),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(small_btn(
                    "btn-flatten-layers",
                    "Flatten Layers (Law 36)",
                    can_unflatten,
                    false,
                    cx,
                    |this, cx| this.flatten_active_vector_layers(cx),
                ))
                .child(small_btn(
                    "btn-unflatten-layers",
                    "Unflatten Receipt",
                    false,
                    !can_unflatten,
                    cx,
                    |this, cx| this.unflatten_active_vector_layers(cx),
                ))
                .child(small_btn(
                    "btn-bedroom-cond",
                    "Bedroom Condition",
                    app.hub.bedroom_enabled,
                    app.session.source.is_none(),
                    cx,
                    |this, cx| this.run_bedroom_conditioning_analysis(cx),
                )),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme::muted())
                .child(bedroom_txt),
        );

    // 3. Timeline `MarkerKind` Flags (`daw_bridge::SessionMarker`)
    let marker_card = div()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .child(
            div()
                .text_xs()
                .text_color(theme::ink_strong())
                .child(format!(
                    "TIMELINE MARKERS ({} Custom + Auto Cues)",
                    app.hub.custom_markers.len()
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(small_btn(
                    "btn-cycle-marker-kind",
                    format!("Kind: {}", app.hub.draft_marker_kind.label()),
                    false,
                    false,
                    cx,
                    |this, cx| this.cycle_draft_marker_kind(cx),
                ))
                .child(small_btn(
                    "btn-add-marker",
                    "+ Flag Span / Playhead",
                    false,
                    false,
                    cx,
                    |this, cx| this.add_timeline_marker_at_focus(cx),
                ))
                .child(small_btn(
                    "btn-clear-markers",
                    "Clear Flags",
                    false,
                    app.hub.custom_markers.is_empty(),
                    cx,
                    |this, cx| {
                        this.hub.custom_markers.clear();
                        cx.notify();
                    },
                )),
        );

    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(equal_depth_card)
        .child(tri_card)
        .child(flatten_and_bedroom_card)
        .child(marker_card)
        .child(crate::app::render_vocal_stroke_rescue_inspector_card(
            app, cx,
        ))
        .child(crate::app::render_vx_system_spine_inspector_card(app, cx))
}
