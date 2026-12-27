// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Right-Hand GPUI Inspector Spoke Cards (`Tone & Body Studio`, `Vector Touch-Up`,
//! `Book Prior & HDR Solidifier`, `Stages 3-5 Post-Dry Capture & 3-D Scene Subpanel`,
//! `Vector Re-Bodying & 7-Gate Sonority`, `Signal Measurements`, and `Atomic Export & Preset`).
//!
//! Routes strictly through the central `crate::app` hub shell (`Law 10` Anti-Web Hub-and-Spoke
//! Topology: zero sideways spoke-to-spoke imports and `< 1,800` lines).

#![forbid(unsafe_code)]

use crate::app::{
    SpectraCraftGpuiApp, artcraft_slider_row, inspector_action_btn as action_btn,
    inspector_section_card as section_card,
};
use crate::theme;
use gpui::{Context, div, prelude::*, px, rgb};
use spectracraft_mono::app_session::{DisplayTake, ExportTarget};
use spectracraft_mono::metrics::{ArtifactMeasurement, MeasurementValidity};
use spectracraft_mono::pipeline::PluginId;
use spectracraft_mono::region_edit::RegionFixAction;
use spectracraft_mono::studio_catalog::RoomPreset;

pub(crate) fn render_hdr_solid_and_book_prior_card(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let prior = app.session.resolved_book_prior();
    let prior_idx = app.session.resolved_book_prior_index();
    let total_priors = spectracraft_mono::book_priors::CATALOG_204.len();
    let family_label =
        spectracraft_mono::app_session::AppSession::book_prior_family_label(prior.family);
    let prov_label =
        spectracraft_mono::app_session::AppSession::provenance_tier_badge(prior.provenance);
    let auto_bridged = app.session.is_book_prior_auto_bridged();
    let hdr_on = app.session.hdr_solid_enabled;
    let hdr = &app.session.hdr_solid_controls;
    let has_dry = app.session.dry.is_some();

    let badge = if hdr.solo_discarded_trash_bin && hdr_on {
        ("Trash Solo", 0xf59e0b)
    } else if hdr_on {
        ("Active Mono HDR", 0x34d399)
    } else {
        ("Bypass (0% Raw)", 0x9ca3af)
    };

    let mut card = section_card("Laws 25-28 - Book Prior & HDR Solidifier", Some(badge))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_xs()
                        .text_color(theme::ink_strong())
                        .child(format!(
                            "[{:03}/{}] {}",
                            prior_idx + 1,
                            total_priors,
                            prior.display_name
                        )),
                )
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_xs()
                        .text_color(if auto_bridged {
                            theme::muted()
                        } else {
                            theme::accent()
                        })
                        .child(if auto_bridged {
                            "Auto Bridge"
                        } else {
                            "Manual 204"
                        }),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme::muted())
                .child(format!("{family_label} · {prov_label}")),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(action_btn(
                    "prior-fam-prev",
                    "< Fam",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_book_prior_family(-1, cx);
                    },
                ))
                .child(action_btn(
                    "prior-fam-next",
                    "Fam >",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_book_prior_family(1, cx);
                    },
                ))
                .child(action_btn(
                    "prior-prev",
                    "< Prior",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_book_prior(-1, cx);
                    },
                ))
                .child(action_btn(
                    "prior-next",
                    "Prior >",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_book_prior(1, cx);
                    },
                ))
                .child(action_btn(
                    "prior-auto",
                    "Auto",
                    auto_bridged,
                    auto_bridged,
                    cx,
                    |t, cx| t.reset_book_prior_auto(cx),
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(action_btn(
                    "tog-hdr-solid",
                    if hdr_on {
                        "HDR Solidifier: ON"
                    } else {
                        "HDR Solidifier: OFF"
                    },
                    hdr_on,
                    false,
                    cx,
                    |t, cx| t.toggle_hdr_solid(cx),
                ))
                .child(action_btn(
                    "tog-hdr-trash-solo",
                    if hdr.solo_discarded_trash_bin && hdr_on {
                        "Solo Trash Bin: ON"
                    } else {
                        "Solo Trash Bin"
                    },
                    hdr.solo_discarded_trash_bin && hdr_on,
                    false,
                    cx,
                    |t, cx| t.toggle_hdr_trash_solo(cx),
                ))
                .child(action_btn(
                    "tog-bezier-overlay-insp",
                    if app.session.display.show_bezier_pitch_overlay {
                        "Bezier Spine: ON"
                    } else {
                        "Bezier Spine"
                    },
                    app.session.display.show_bezier_pitch_overlay,
                    false,
                    cx,
                    |t, cx| t.toggle_bezier_pitch_overlay(cx),
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .p(px(6.0))
                .rounded(px(theme::RADIUS_PX))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family("Geist Mono")
                                .text_xs()
                                .text_color(theme::ink())
                                .child(format!("Pluck Snap {:.2}x", hdr.pluck_snap)),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(3.0))
                                .child(action_btn("hdr-snap-dn", "-", false, false, cx, |t, cx| {
                                    t.step_hdr_pluck_snap(-0.05, cx);
                                }))
                                .child(action_btn(
                                    "hdr-snap-up",
                                    "+",
                                    false,
                                    false,
                                    cx,
                                    |t, cx| {
                                        t.step_hdr_pluck_snap(0.05, cx);
                                    },
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family("Geist Mono")
                                .text_xs()
                                .text_color(theme::ink())
                                .child(format!("Overtone Shimmer {:.2}x", hdr.overtone_shimmer)),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(3.0))
                                .child(action_btn("hdr-shim-dn", "-", false, false, cx, |t, cx| {
                                    t.step_hdr_overtone_shimmer(-0.10, cx);
                                }))
                                .child(action_btn(
                                    "hdr-shim-up",
                                    "+",
                                    false,
                                    false,
                                    cx,
                                    |t, cx| {
                                        t.step_hdr_overtone_shimmer(0.10, cx);
                                    },
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family("Geist Mono")
                                .text_xs()
                                .text_color(theme::ink())
                                .child(format!("Wooden Body {:.2}", hdr.wooden_body_depth)),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(3.0))
                                .child(action_btn("hdr-body-dn", "-", false, false, cx, |t, cx| {
                                    t.step_hdr_wooden_body(-0.05, cx);
                                }))
                                .child(action_btn(
                                    "hdr-body-up",
                                    "+",
                                    false,
                                    false,
                                    cx,
                                    |t, cx| {
                                        t.step_hdr_wooden_body(0.05, cx);
                                    },
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family("Geist Mono")
                                .text_xs()
                                .text_color(theme::ink())
                                .child(format!("Floor Depth {:.2}x", hdr.floor_depth)),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(3.0))
                                .child(action_btn("hdr-flr-dn", "-", false, false, cx, |t, cx| {
                                    t.step_hdr_floor_depth(-0.10, cx);
                                }))
                                .child(action_btn("hdr-flr-up", "+", false, false, cx, |t, cx| {
                                    t.step_hdr_floor_depth(0.10, cx);
                                })),
                        ),
                ),
        );

    if let Some(telem) = app.session.last_hdr_solid_telemetry {
        card = card.child(
            div()
                .font_family("Geist Mono")
                .text_xs()
                .text_color(theme::muted())
                .child(format!(
                    "Atoms {}/{} · Healed {} · Trash {:.1} dBFS · dE {:.1e}",
                    telem.peeled_shadow_atoms,
                    telem.peeled_highlight_atoms,
                    telem.healed_upper_partials,
                    telem.trash_bin_rms_dbfs,
                    telem.max_passive_energy_delta
                )),
        );
    }

    if hdr_on {
        card = card.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(action_btn(
                    "run-hdr-post-dry",
                    "Render Solidified Capture",
                    false,
                    !has_dry,
                    cx,
                    |t, cx| t.trigger_post_dry_render(cx),
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::muted())
                        .child("Pure 1-ch Mono"),
                ),
        );
    }

    card
}

pub(crate) fn render_stage345_card(
    app: &SpectraCraftGpuiApp,
    cap_sha_short: &str,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let has_dry = app.session.dry.is_some();
    let has_capture = app.session.capture.is_some();
    let capture_stale = app.session.capture_stale;
    let mic_idx = app
        .session
        .rig
        .mics
        .get(app.session.rig.selected_mic)
        .map(|m| m.catalog_index)
        .unwrap_or(0);
    let mic_name = app
        .session
        .mics
        .get(mic_idx)
        .map(|m| format!("{} {}", m.brand, m.model))
        .unwrap_or_else(|| "Default Mic".to_owned());
    let capture_badge = if capture_stale {
        ("Stale Capture", 0xf59e0b)
    } else if has_capture {
        ("Current", 0x34d399)
    } else {
        ("Bypass / Idle", 0x9ca3af)
    };
    let plugin_id = app.session.plugin_slot.plugin_id;
    section_card("Stages 3-5 - Post-Dry Capture", Some(capture_badge))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(action_btn(
                    "tog-mic",
                    if app.session.mic_enabled {
                        "Stage 3 Mic: ON"
                    } else {
                        "Stage 3 Mic: OFF"
                    },
                    app.session.mic_enabled,
                    false,
                    cx,
                    |this, cx| this.toggle_mic_stage(cx),
                ))
                .child(action_btn(
                    "tog-room",
                    if app.session.room_enabled {
                        "Stage 4 Room: ON"
                    } else {
                        "Stage 4 Room: OFF"
                    },
                    app.session.room_enabled,
                    false,
                    cx,
                    |this, cx| this.toggle_room_stage(cx),
                ))
                .child(action_btn(
                    "tog-plugin",
                    if app.session.plugin_slot.enabled {
                        "Stage 5 Plugin: ON"
                    } else {
                        "Stage 5 Plugin: OFF"
                    },
                    app.session.plugin_slot.enabled,
                    false,
                    cx,
                    |this, cx| this.toggle_plugin_stage(cx),
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0xa1a1ac))
                        .child(format!("Mic: {mic_name}")),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(4.0))
                        .child(action_btn("mic-prev", "<", false, false, cx, |this, cx| {
                            this.step_mic_index(-1, cx);
                        }))
                        .child(action_btn("mic-next", ">", false, false, cx, |this, cx| {
                            this.step_mic_index(1, cx);
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_xs().text_color(rgb(0xa1a1ac)).child(format!(
                    "Preamp Drive: {:.0}%",
                    app.session.preamp_drive * 100.0
                )))
                .child(
                    div()
                        .flex()
                        .gap(px(4.0))
                        .child(action_btn(
                            "preamp-down",
                            "-",
                            false,
                            false,
                            cx,
                            |this, cx| {
                                this.step_preamp_drive(-0.1, cx);
                            },
                        ))
                        .child(action_btn(
                            "preamp-up",
                            "+",
                            false,
                            false,
                            cx,
                            |this, cx| {
                                this.step_preamp_drive(0.1, cx);
                            },
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0xa1a1ac))
                        .child(format!("Room: {}", app.session.rig.room_preset.label())),
                )
                .child(action_btn(
                    "room-cycle",
                    "Cycle Room",
                    false,
                    false,
                    cx,
                    |this, cx| {
                        let next = match this.session.rig.room_preset {
                            RoomPreset::Direct => RoomPreset::Small,
                            RoomPreset::Small => RoomPreset::Medium,
                            RoomPreset::Medium => RoomPreset::Large,
                            RoomPreset::Large => RoomPreset::Open,
                            RoomPreset::Open => RoomPreset::Direct,
                        };
                        this.set_room_preset(next, cx);
                    },
                )),
        )
        .child(render_scene_subpanel(app, cx))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0xa1a1ac))
                        .child(format!("Plugin: {plugin_id:?}")),
                )
                .child(action_btn(
                    "plugin-cycle",
                    "Cycle Plugin",
                    false,
                    false,
                    cx,
                    |this, cx| {
                        let next = match this.session.plugin_slot.plugin_id {
                            PluginId::None => PluginId::GentleEq,
                            PluginId::GentleEq => PluginId::SoftDynamics,
                            PluginId::SoftDynamics => PluginId::NoiseControl,
                            PluginId::NoiseControl => PluginId::PhaseLimiter,
                            PluginId::PhaseLimiter => PluginId::None,
                        };
                        this.set_plugin_id(next, cx);
                    },
                )),
        )
        .when(plugin_id == PluginId::GentleEq, |el| {
            el.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(rgb(0xa1a1ac)).child(format!(
                        "EQ Low {:+.1} dB / High {:+.1} dB",
                        app.session.plugin_slot.eq_low_db, app.session.plugin_slot.eq_high_db
                    )))
                    .child(
                        div()
                            .flex()
                            .gap(px(4.0))
                            .child(action_btn("eq-lo-dn", "L-", false, false, cx, |t, cx| {
                                t.step_plugin_eq_low(-1.0, cx);
                            }))
                            .child(action_btn("eq-lo-up", "L+", false, false, cx, |t, cx| {
                                t.step_plugin_eq_low(1.0, cx);
                            }))
                            .child(action_btn("eq-hi-dn", "H-", false, false, cx, |t, cx| {
                                t.step_plugin_eq_high(-1.0, cx);
                            }))
                            .child(action_btn("eq-hi-up", "H+", false, false, cx, |t, cx| {
                                t.step_plugin_eq_high(1.0, cx);
                            })),
                    ),
            )
        })
        .when(
            matches!(
                plugin_id,
                PluginId::SoftDynamics | PluginId::NoiseControl | PluginId::PhaseLimiter
            ),
            |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_xs().text_color(rgb(0xa1a1ac)).child(format!(
                            "Amount: {:.0}%",
                            app.session.plugin_slot.amount * 100.0
                        )))
                        .child(
                            div()
                                .flex()
                                .gap(px(4.0))
                                .child(action_btn("plug-amt-dn", "-", false, false, cx, |t, cx| {
                                    t.step_plugin_amount(-0.1, cx);
                                }))
                                .child(action_btn(
                                    "plug-amt-up",
                                    "+",
                                    false,
                                    false,
                                    cx,
                                    |t, cx| {
                                        t.step_plugin_amount(0.1, cx);
                                    },
                                )),
                        ),
                )
            },
        )
        .when(plugin_id == PluginId::PhaseLimiter, |el| {
            el.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(rgb(0xa1a1ac)).child(format!(
                        "Ceiling: {:.1} dBFS",
                        app.session.plugin_slot.ceiling_dbfs
                    )))
                    .child(
                        div()
                            .flex()
                            .gap(px(4.0))
                            .child(action_btn(
                                "plug-ceil-dn",
                                "-",
                                false,
                                false,
                                cx,
                                |t, cx| {
                                    t.step_plugin_ceiling_dbfs(-0.5, cx);
                                },
                            ))
                            .child(action_btn(
                                "plug-ceil-up",
                                "+",
                                false,
                                false,
                                cx,
                                |t, cx| {
                                    t.step_plugin_ceiling_dbfs(0.5, cx);
                                },
                            )),
                    ),
            )
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(action_btn(
                    "run-post-dry",
                    "Render Stages 3-5",
                    false,
                    !has_dry,
                    cx,
                    |this, cx| this.trigger_post_dry_render(cx),
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0xa1a1ac))
                        .child(format!("SHA: {cap_sha_short}")),
                ),
        )
}

fn render_scene_subpanel(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let rig = &app.session.rig;
    let [rw, rd, rh] = rig.dimensions_m;
    let [sx, sy, sz] = rig.source_pos_m();
    let slot_idx = rig.selected_mic.min(rig.mics.len().saturating_sub(1));
    let active_slot = rig.mics.get(slot_idx);
    let [mx, my, mz] = active_slot.map(|m| m.offset_m).unwrap_or([0.0, 0.35, 0.0]);
    let (mic_yaw, mic_pitch, mic_roll, mic_follow) = active_slot
        .map(|m| {
            (
                m.aim.heading_z_deg,
                m.aim.tilt_x_deg,
                m.aim.roll_y_deg,
                m.aim.follow_source,
            )
        })
        .unwrap_or((0.0, 0.0, 0.0, true));
    let pat_label = active_slot
        .and_then(|m| m.pattern_override)
        .map(|p| p.label())
        .unwrap_or("Catalog Default");
    let face_names = ["-X", "+X", "-Y", "+Y", "Flr", "Ceil"];
    let mut face_row = div().flex().flex_wrap().gap(px(3.0));
    for (fi, fname) in face_names.iter().enumerate() {
        let s_idx = rig.surface_faces[fi];
        let s_short = app
            .session
            .surfaces
            .get(s_idx)
            .map(|s| s.name.chars().take(8).collect::<String>())
            .unwrap_or_else(|| format!("#{s_idx}"));
        face_row = face_row.child(action_btn(
            match fi {
                0 => "surf-0",
                1 => "surf-1",
                2 => "surf-2",
                3 => "surf-3",
                4 => "surf-4",
                _ => "surf-5",
            },
            format!("{fname}: {s_short}"),
            false,
            false,
            cx,
            move |this, cx| this.cycle_surface_face(fi, cx),
        ));
    }
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .p(px(6.0))
        .rounded(px(theme::RADIUS_PX))
        .bg(theme::bg())
        .border_1()
        .border_color(theme::line())
        .child(div().text_xs().text_color(theme::muted()).child(format!(
            "Room (m): W {rw:.1} × D {rd:.1} × H {rh:.1} | Src ({sx:.2}, {sy:.2}, {sz:.2})"
        )))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(3.0))
                .child(action_btn("room-w-dn", "W-", false, false, cx, |t, cx| {
                    t.step_room_dim(0, -0.5, cx);
                }))
                .child(action_btn("room-w-up", "W+", false, false, cx, |t, cx| {
                    t.step_room_dim(0, 0.5, cx);
                }))
                .child(action_btn("room-d-dn", "D-", false, false, cx, |t, cx| {
                    t.step_room_dim(1, -0.5, cx);
                }))
                .child(action_btn("room-d-up", "D+", false, false, cx, |t, cx| {
                    t.step_room_dim(1, 0.5, cx);
                }))
                .child(action_btn("room-h-dn", "H-", false, false, cx, |t, cx| {
                    t.step_room_dim(2, -0.3, cx);
                }))
                .child(action_btn("room-h-up", "H+", false, false, cx, |t, cx| {
                    t.step_room_dim(2, 0.3, cx);
                }))
                .child(action_btn(
                    "src-x-dn",
                    "SrcX-",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_source_offset(0, -0.2, cx);
                    },
                ))
                .child(action_btn(
                    "src-x-up",
                    "SrcX+",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_source_offset(0, 0.2, cx);
                    },
                ))
                .child(action_btn(
                    "src-y-dn",
                    "SrcY-",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_source_offset(1, -0.2, cx);
                    },
                ))
                .child(action_btn(
                    "src-y-up",
                    "SrcY+",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_source_offset(1, 0.2, cx);
                    },
                ))
                .child(action_btn(
                    "src-z-dn",
                    "SrcZ-",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_source_offset(2, -0.15, cx);
                    },
                ))
                .child(action_btn(
                    "src-z-up",
                    "SrcZ+",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_source_offset(2, 0.15, cx);
                    },
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_xs().text_color(rgb(0x9ca3af)).child(format!(
                    "Mic {}/{} ({:.2},{:.2},{:.2}m) · Aim {:+.0}°/{:+.0}°/R{:+.0}°{} · {}",
                    slot_idx + 1,
                    rig.mics.len(),
                    mx,
                    my,
                    mz,
                    mic_yaw,
                    mic_pitch,
                    mic_roll,
                    if mic_follow { " auto" } else { "" },
                    pat_label
                )))
                .child(
                    div()
                        .flex()
                        .gap(px(3.0))
                        .child(action_btn(
                            "slot-prev",
                            "<",
                            false,
                            rig.mics.len() <= 1,
                            cx,
                            |t, cx| {
                                t.step_selected_mic_slot(-1, cx);
                            },
                        ))
                        .child(action_btn(
                            "slot-next",
                            ">",
                            false,
                            rig.mics.len() <= 1,
                            cx,
                            |t, cx| {
                                t.step_selected_mic_slot(1, cx);
                            },
                        ))
                        .child(action_btn(
                            "slot-add",
                            "+Mic",
                            false,
                            rig.mics.len() >= 4,
                            cx,
                            |t, cx| {
                                t.add_mic_slot(cx);
                            },
                        ))
                        .child(action_btn(
                            "slot-del",
                            "-Mic",
                            false,
                            rig.mics.len() <= 1,
                            cx,
                            |t, cx| {
                                t.remove_active_mic_slot(cx);
                            },
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(3.0))
                .child(action_btn("mic-x-dn", "X-", false, false, cx, |t, cx| {
                    t.step_active_mic_offset(0, -0.1, cx);
                }))
                .child(action_btn("mic-x-up", "X+", false, false, cx, |t, cx| {
                    t.step_active_mic_offset(0, 0.1, cx);
                }))
                .child(action_btn(
                    "mic-y-dn",
                    "Dist-",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_active_mic_offset(1, -0.1, cx);
                    },
                ))
                .child(action_btn(
                    "mic-y-up",
                    "Dist+",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_active_mic_offset(1, 0.1, cx);
                    },
                ))
                .child(action_btn("mic-z-dn", "Z-", false, false, cx, |t, cx| {
                    t.step_active_mic_offset(2, -0.1, cx);
                }))
                .child(action_btn("mic-z-up", "Z+", false, false, cx, |t, cx| {
                    t.step_active_mic_offset(2, 0.1, cx);
                }))
                .child(action_btn(
                    "mic-yaw-dn",
                    "Yaw-",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_active_mic_aim(-10.0, 0.0, cx);
                    },
                ))
                .child(action_btn(
                    "mic-yaw-up",
                    "Yaw+",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_active_mic_aim(10.0, 0.0, cx);
                    },
                ))
                .child(action_btn(
                    "mic-pitch-dn",
                    "Pitch-",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_active_mic_aim(0.0, -5.0, cx);
                    },
                ))
                .child(action_btn(
                    "mic-pitch-up",
                    "Pitch+",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_active_mic_aim(0.0, 5.0, cx);
                    },
                ))
                .child(action_btn(
                    "mic-roll-dn",
                    "Roll-",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_active_mic_roll(-10.0, cx);
                    },
                ))
                .child(action_btn(
                    "mic-roll-up",
                    "Roll+",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.step_active_mic_roll(10.0, cx);
                    },
                ))
                .child(action_btn(
                    "mic-pat",
                    "Pattern",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.cycle_active_mic_pattern(cx);
                    },
                ))
                .child(action_btn(
                    "mic-picker-972",
                    "972-Mic Picker...",
                    false,
                    false,
                    cx,
                    |t, cx| {
                        t.open_workstation_modal(crate::app::ActiveWorkstationModal::MicPicker, cx);
                    },
                )),
        )
        .child(face_row)
        .child(
            div()
                .text_xs()
                .text_color(rgb(0x6b7280))
                .child("Native numeric scene, room face & multi-mic controls."),
        )
}

pub(crate) fn render_export_card(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let has_source = app.session.source.is_some();
    let has_dry = app.session.dry.is_some();
    let has_capture = app.session.capture.is_some();
    let capture_stale = app.session.capture_stale;

    section_card("Atomic Export, Project & Preset", None)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(action_btn(
                    "save-project",
                    "Save Project...",
                    false,
                    !has_source,
                    cx,
                    |this, cx| this.trigger_save_project_dialog(cx),
                ))
                .child(action_btn(
                    "open-project",
                    "Open Project...",
                    false,
                    false,
                    cx,
                    |this, cx| this.trigger_open_project_dialog(cx),
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(action_btn(
                    "export-dry",
                    "Export Dry WAV",
                    false,
                    !has_dry,
                    cx,
                    |this, cx| this.trigger_export_dialog(ExportTarget::Dry, cx),
                ))
                .child(action_btn(
                    "export-cap",
                    if capture_stale {
                        "Capture Stale (Re-Render)"
                    } else {
                        "Export Current Capture"
                    },
                    false,
                    !has_capture || capture_stale,
                    cx,
                    |this, cx| this.trigger_export_dialog(ExportTarget::CurrentCapture, cx),
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(action_btn(
                    "daw-target-cycle",
                    format!("DAW: {}", app.daw_target.display_name()),
                    false,
                    false,
                    cx,
                    |this, cx| this.cycle_daw_target(cx),
                ))
                .child(action_btn(
                    "daw-depth-toggle",
                    format!("{}-bit", app.daw_bit_depth.bits()),
                    false,
                    false,
                    cx,
                    |this, cx| this.toggle_daw_bit_depth(cx),
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(action_btn(
                    "export-report",
                    "Blind Report (PDF/DOCX/MD)",
                    false,
                    !has_dry,
                    cx,
                    |this, cx| this.trigger_export_report_dialog(cx),
                ))
                .child(action_btn(
                    "export-daw",
                    "DAW Bundle",
                    false,
                    !has_dry,
                    cx,
                    |this, cx| this.trigger_export_daw_dialog(cx),
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(action_btn(
                    "save-preset",
                    "Save Settings Preset",
                    false,
                    false,
                    cx,
                    |this, cx| this.trigger_save_preset_dialog(cx),
                ))
                .child(action_btn(
                    "load-preset",
                    "Load Settings Preset",
                    false,
                    false,
                    cx,
                    |this, cx| this.trigger_load_preset_dialog(cx),
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(action_btn(
                    "open-sampler-bridge",
                    "Import Sampler (.sfz/.sf2/.exs/.dslibrary)",
                    false,
                    false,
                    cx,
                    |this, cx| {
                        this.open_workstation_modal(
                            crate::app::ActiveWorkstationModal::SamplerImport,
                            cx,
                        );
                    },
                ))
                .child(action_btn(
                    "open-dual-codec-export",
                    "5-Container Dual-Codec / 3-Tier Export",
                    false,
                    !has_source && !has_dry,
                    cx,
                    |this, cx| {
                        this.open_workstation_modal(
                            crate::app::ActiveWorkstationModal::DualCodecExport,
                            cx,
                        );
                    },
                )),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(0x8e8f9c))
                .child("Projects save SHA-256 verified audio + cues; presets sync with Tauri mobile. All writes use craft-atomic."),
        )
}

pub(crate) fn render_measurement_card(
    app: &SpectraCraftGpuiApp,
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
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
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

pub(crate) fn render_tone_and_body_studio_card(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let sliders = app.session.realtime_sliders();
    let badge = if sliders.solo_removed_air {
        ("Removed Air Solo", 0xf59e0b)
    } else if app.session.cached_hdr_stems_with_basis().is_some() {
        ("Live <1 ms Stems", 0x34d399)
    } else if app.session.dry.is_some() {
        ("Warming Stems...", 0x59a7ff)
    } else {
        ("0% Raw Passthrough", 0x59a7ff)
    };

    section_card("TONE & BODY STUDIO", Some(badge))
        .child(artcraft_slider_row(
            "slider-fullness",
            "FULLNESS & DEPTH",
            sliders.fullness_and_depth_0_to_1,
            0.35,
            cx,
            |this, v, cx| this.scrub_realtime_fullness(v, cx),
        ))
        .child(artcraft_slider_row(
            "slider-pluck",
            "PLUCK CLARITY",
            sliders.pluck_clarity_0_to_1,
            0.53,
            cx,
            |this, v, cx| this.scrub_realtime_pluck_clarity(v, cx),
        ))
        .child(artcraft_slider_row(
            "slider-clean",
            "FLOOR CLEANLINESS",
            sliders.floor_cleanliness_0_to_1,
            0.50,
            cx,
            |this, v, cx| this.scrub_realtime_floor_cleanliness(v, cx),
        ))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .pt(px(2.0))
                .child(action_btn(
                    "btn-solo-removed-air",
                    if sliders.solo_removed_air {
                        "SOLO REMOVED AIR: ON"
                    } else {
                        "SOLO REMOVED AIR"
                    },
                    sliders.solo_removed_air,
                    false,
                    cx,
                    |this, cx| this.toggle_solo_removed_air(cx),
                ))
                .child(
                    div()
                        .text_size(px(theme::HUD_SIZE_PX))
                        .text_color(theme::muted())
                        .child("750..2.4k Ear Parity"),
                ),
        )
}

pub(crate) fn render_vector_touchup_card(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let has_dry = app.session.dry.is_some();
    let step = app.session.next_touchup_pass_step();
    let draft_action = app.session.region_edit_draft.action;
    let pass_badge = format!("Pass {step}/8 — Locked Original Anchors");
    let sel_text = match app.session.selection {
        Some([a, b]) => format!("Span: {a:.3}s - {b:.3}s"),
        None => "Drag canvas to select span (Shift+Drag for 2-D Thread Box)".to_owned(),
    };

    let mut card = section_card("VECTOR TOUCH-UP", None)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_xs().text_color(theme::muted()).child(sel_text))
                .child(
                    div()
                        .px(px(6.0))
                        .py(px(1.0))
                        .rounded(px(theme::RADIUS_PX))
                        .bg(theme::bg())
                        .border_1()
                        .border_color(theme::accent())
                        .font_family("Geist Mono")
                        .text_size(px(10.0))
                        .text_color(theme::accent_ink())
                        .child(pass_badge),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(4.0))
                .child(div().flex_1().child(action_btn(
                    "tu-heal-glitch",
                    "Heal Glitch",
                    draft_action == RegionFixAction::HealGlitch,
                    false,
                    cx,
                    |this, cx| this.set_region_action(RegionFixAction::HealGlitch, cx),
                )))
                .child(div().flex_1().child(action_btn(
                    "tu-tighten-tail",
                    "Tighten Tail",
                    draft_action == RegionFixAction::TightenTail,
                    false,
                    cx,
                    |this, cx| this.set_region_action(RegionFixAction::TightenTail, cx),
                ))),
        )
        .child(
            div()
                .flex()
                .gap(px(4.0))
                .child(div().flex_1().child(action_btn(
                    "tu-quiet-hiss",
                    "Quiet Hiss",
                    draft_action == RegionFixAction::QuietHiss,
                    false,
                    cx,
                    |this, cx| this.set_region_action(RegionFixAction::QuietHiss, cx),
                )))
                .child(div().flex_1().child(action_btn(
                    "tu-balance-body",
                    "Balance Body",
                    draft_action == RegionFixAction::BalanceBody,
                    false,
                    cx,
                    |this, cx| this.set_region_action(RegionFixAction::BalanceBody, cx),
                )))
                .child(div().flex_1().child(action_btn(
                    "tu-note-only",
                    "Note Only",
                    draft_action == RegionFixAction::NoteOnly,
                    false,
                    cx,
                    |this, cx| this.set_region_action(RegionFixAction::NoteOnly, cx),
                ))),
        );

    if let Some([lo_hz, hi_hz]) = app.session.marquee_hz {
        card = card.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(6.0))
                .py(px(4.0))
                .rounded(px(theme::RADIUS_PX))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::accent_400())
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_xs()
                        .text_color(theme::accent_ink())
                        .child(format!("2-D Thread Box [{lo_hz:.0}..{hi_hz:.0} Hz]")),
                )
                .child(action_btn(
                    "tu-clear-thread-box",
                    "Clear Thread Box",
                    false,
                    false,
                    cx,
                    |this, cx| this.clear_thread_box(cx),
                )),
        );
    }

    if let Some(active_pin) = app.session.active_overlapping_vector_pin() {
        let action_name = match active_pin.action {
            RegionFixAction::HealGlitch => "Heal Glitch",
            RegionFixAction::TightenTail => "Tighten Tail",
            RegionFixAction::QuietHiss => "Quiet Hiss",
            RegionFixAction::BalanceBody => "Balance Body",
            RegionFixAction::Stabilize => "Stabilize",
            RegionFixAction::Smooth => "Smooth",
            RegionFixAction::Straighten => "Straighten",
            RegionFixAction::ReduceNoise => "Reduce Noise",
            RegionFixAction::NoteOnly => "Note Only",
        };
        let pin_id = active_pin.pin_id.clone();
        card = card.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(6.0))
                .py(px(4.0))
                .rounded(px(theme::RADIUS_PX))
                .bg(theme::bg())
                .border_1()
                .border_color(theme::accent())
                .child(
                    div()
                        .font_family("Geist Mono")
                        .text_xs()
                        .text_color(theme::accent_ink())
                        .child(format!(
                            "Pin {} · P{}/8 ({action_name})",
                            active_pin.pin_id, active_pin.pass_step
                        )),
                )
                .child(action_btn(
                    "tu-remove-pin",
                    "Remove Pin",
                    false,
                    !has_dry,
                    cx,
                    move |this, cx| this.remove_vector_region_pin(&pin_id, cx),
                )),
        );
    }

    card.child(
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(4.0))
            .child(action_btn(
                "tu-apply-btn",
                "Apply Touch-Up",
                has_dry && app.session.selection.is_some(),
                !has_dry || app.session.selection.is_none(),
                cx,
                |this, cx| this.apply_vector_touchup(cx),
            ))
            .child(action_btn(
                "tu-undo-btn",
                format!("Undo ({})", app.session.history.past_len()),
                false,
                !app.session.history.can_undo(),
                cx,
                |this, cx| this.perform_undo(cx),
            ))
            .child(action_btn(
                "tu-redo-btn",
                format!("Redo ({})", app.session.history.future_len()),
                false,
                !app.session.history.can_redo(),
                cx,
                |this, cx| this.perform_redo(cx),
            )),
    )
}
