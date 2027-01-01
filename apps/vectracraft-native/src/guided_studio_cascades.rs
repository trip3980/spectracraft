// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Foreground `Order::Foreground` Cascading Family Popovers for `Guided Studio` (`Source`, `Room`,
//! `Wall Material`, `972-Microphone Transducer Family`, and `3-D Capsule Aim`).

#![forbid(unsafe_code)]

use crate::app::{
    CascadeMenuRowSpec, GuidedCascadePopup, StudioPalette, StudioVectorIcon, VectraCraftGpuiApp,
    artcraft_popover_frame, cascade_menu_row, hud_caps_label,
};
use egui::{Area, Id, Order, ScrollArea, pos2};
use vectracraft_mono::app_session::GuidedSourceRouting;
use vectracraft_mono::studio_catalog::{MicAimPreset, Pattern, RoomPreset, Transducer};

const SOURCE_FAMILY_ORDER: &[&str] = &[
    "Male",
    "Female",
    "Other / Ensemble",
    "Strings — Plucked & Fretted",
    "Strings — Bowed",
    "Winds — Woodwinds",
    "Winds — Brass",
    "Keyboards & Free-Reed",
    "Percussion",
    "Amplifiers & Cabinets",
];

pub(crate) fn render_guided_cascade_popover_overlay(
    ctx: &egui::Context,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
    let Some(popup) = app.open_guided_cascade else {
        return;
    };
    let screen = ctx.content_rect();
    let x = app
        .guided_cascade_anchor
        .x
        .clamp(8.0, (screen.max.x - 420.0).max(8.0));
    let y = app
        .guided_cascade_anchor
        .y
        .clamp(38.0, (screen.max.y - 290.0).max(38.0));

    let mut close_now = false;
    Area::new(Id::new("guided-studio-cascade-popover"))
        .order(Order::Foreground)
        .fixed_pos(pos2(x, y + 2.0))
        .show(ctx, |ui| {
            artcraft_popover_frame(palette).show(ui, |ui| {
                ui.horizontal(|ui| {
                    hud_caps_label(
                        ui,
                        palette,
                        match popup {
                            GuidedCascadePopup::SourceFamily => "SOURCE FAMILY ▸ SPECIFIC SOURCE",
                            GuidedCascadePopup::RoomSize => "ROOM SIZE & GEOMETRY",
                            GuidedCascadePopup::WallMaterial => "SURFACE FAMILY ▸ WALL MATERIAL",
                            GuidedCascadePopup::MicFamily => "TRANSDUCER FAMILY ▸ 972-MIC ARCHIVE",
                            GuidedCascadePopup::MicAim => "3-D CAPSULE ORIENTATION (AIM)",
                        },
                    );
                    if ui.small_button("×").clicked() {
                        close_now = true;
                    }
                });
                ui.separator();

                match popup {
                    GuidedCascadePopup::SourceFamily => {
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(188.0);
                                let full_sel = app.session.guided_studio.source_routing
                                    == GuidedSourceRouting::FullMixStereoTrack;
                                if cascade_menu_row(
                                    ui,
                                    palette,
                                    CascadeMenuRowSpec {
                                        icon: StudioVectorIcon::WaveformSource,
                                        title: "Full Mix / Stereo Track",
                                        subtitle: Some("Preserves L/R stereo width"),
                                        selected: full_sel,
                                        has_submenu: false,
                                        highlighted: full_sel,
                                    },
                                )
                                .clicked()
                                {
                                    app.session.guided_studio.source_routing =
                                        GuidedSourceRouting::FullMixStereoTrack;
                                    app.refresh_guided_studio_live_audio(false, true);
                                    close_now = true;
                                }
                                for &fam in SOURCE_FAMILY_ORDER {
                                    let active_fam =
                                        app.guided_selected_source_family == fam && !full_sel;
                                    let r = cascade_menu_row(
                                        ui,
                                        palette,
                                        CascadeMenuRowSpec {
                                            icon: StudioVectorIcon::for_source_family(fam),
                                            title: fam,
                                            subtitle: None,
                                            selected: false,
                                            has_submenu: true,
                                            highlighted: active_fam,
                                        },
                                    );
                                    if r.hovered() || r.clicked() {
                                        fam.clone_into(&mut app.guided_selected_source_family);
                                    }
                                }
                            });
                            ui.separator();
                            ui.vertical(|ui| {
                                ui.set_width(210.0);
                                ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                                    let cur_idx = app.session.selected_source_idx;
                                    let fam = app.guided_selected_source_family.clone();
                                    let matches: Vec<(usize, String, StudioVectorIcon)> = app
                                        .session
                                        .sources
                                        .iter()
                                        .enumerate()
                                        .filter(|(_, s)| s.family == fam)
                                        .map(|(i, s)| {
                                            (
                                                i,
                                                s.name.clone(),
                                                StudioVectorIcon::for_source_symbol(s.symbol),
                                            )
                                        })
                                        .collect();
                                    for (idx, name, ic) in matches {
                                        let sel = cur_idx == idx
                                            && app.session.guided_studio.source_routing
                                                == GuidedSourceRouting::SoloCatalogSource;
                                        if cascade_menu_row(
                                            ui,
                                            palette,
                                            CascadeMenuRowSpec {
                                                icon: ic,
                                                title: &name,
                                                subtitle: None,
                                                selected: sel,
                                                has_submenu: false,
                                                highlighted: false,
                                            },
                                        )
                                        .clicked()
                                        {
                                            app.session.guided_studio.source_routing =
                                                GuidedSourceRouting::SoloCatalogSource;
                                            app.session.set_source_index(idx);
                                            app.refresh_guided_studio_live_audio(false, true);
                                            close_now = true;
                                        }
                                    }
                                });
                            });
                        });
                    }
                    GuidedCascadePopup::RoomSize => {
                        ui.set_width(240.0);
                        for preset in RoomPreset::ALL {
                            let sel = app.session.rig.room_preset == preset;
                            if cascade_menu_row(
                                ui,
                                palette,
                                CascadeMenuRowSpec {
                                    icon: StudioVectorIcon::for_room_preset(preset),
                                    title: preset.label(),
                                    subtitle: None,
                                    selected: sel,
                                    has_submenu: false,
                                    highlighted: sel,
                                },
                            )
                            .clicked()
                            {
                                app.set_room_preset(preset);
                                app.refresh_guided_studio_live_audio(false, true);
                                close_now = true;
                            }
                        }
                    }
                    GuidedCascadePopup::WallMaterial => {
                        let mut cats: Vec<String> = Vec::new();
                        for s in app.session.surfaces.iter() {
                            if !cats.contains(&s.category) {
                                cats.push(s.category.clone());
                            }
                        }
                        if app.guided_selected_surface_cat.is_empty()
                            && let Some(first) = cats.first()
                        {
                            first.clone_into(&mut app.guided_selected_surface_cat);
                        }
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(175.0);
                                for cat in &cats {
                                    let hi = app.guided_selected_surface_cat == *cat;
                                    let r = cascade_menu_row(
                                        ui,
                                        palette,
                                        CascadeMenuRowSpec {
                                            icon: StudioVectorIcon::for_surface_category(cat),
                                            title: cat,
                                            subtitle: None,
                                            selected: false,
                                            has_submenu: true,
                                            highlighted: hi,
                                        },
                                    );
                                    if r.hovered() || r.clicked() {
                                        cat.clone_into(&mut app.guided_selected_surface_cat);
                                    }
                                }
                            });
                            ui.separator();
                            ui.vertical(|ui| {
                                ui.set_width(215.0);
                                ScrollArea::vertical().max_height(210.0).show(ui, |ui| {
                                    let cur_s = app.session.rig.surface_faces[0];
                                    let active_cat = app.guided_selected_surface_cat.clone();
                                    let rows: Vec<(usize, String)> = app
                                        .session
                                        .surfaces
                                        .iter()
                                        .enumerate()
                                        .filter(|(_, s)| s.category == active_cat)
                                        .map(|(i, s)| (i, s.name.clone()))
                                        .collect();
                                    let ic = StudioVectorIcon::for_surface_category(&active_cat);
                                    for (s_idx, s_name) in rows {
                                        if cascade_menu_row(
                                            ui,
                                            palette,
                                            CascadeMenuRowSpec {
                                                icon: ic,
                                                title: &s_name,
                                                subtitle: None,
                                                selected: cur_s == s_idx,
                                                has_submenu: false,
                                                highlighted: false,
                                            },
                                        )
                                        .clicked()
                                        {
                                            let mut rig = app.session.rig.clone();
                                            for face in rig.surface_faces.iter_mut().take(4) {
                                                *face = s_idx;
                                            }
                                            let _ = app.session.set_rig(rig);
                                            app.refresh_guided_studio_live_audio(false, true);
                                            close_now = true;
                                        }
                                    }
                                });
                            });
                        });
                    }
                    GuidedCascadePopup::MicFamily => {
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(178.0);
                                for tr in Transducer::ALL {
                                    let hi = app.guided_selected_transducer == tr;
                                    let r = cascade_menu_row(
                                        ui,
                                        palette,
                                        CascadeMenuRowSpec {
                                            icon: StudioVectorIcon::for_transducer(tr),
                                            title: tr.short_label(),
                                            subtitle: None,
                                            selected: false,
                                            has_submenu: true,
                                            highlighted: hi,
                                        },
                                    );
                                    if r.hovered() || r.clicked() {
                                        app.guided_selected_transducer = tr;
                                    }
                                }
                            });
                            ui.separator();
                            ui.vertical(|ui| {
                                ui.set_width(236.0);
                                ui.text_edit_singleline(&mut app.guided_mic_filter_query);
                                ScrollArea::vertical().max_height(205.0).show(ui, |ui| {
                                    let cur_m = app.session.rig.active_mic().catalog_index;
                                    let tr = app.guided_selected_transducer;
                                    let q = app.guided_mic_filter_query.trim().to_ascii_lowercase();
                                    let rows: Vec<(usize, String, Pattern)> = app
                                        .session
                                        .mics
                                        .iter()
                                        .enumerate()
                                        .filter(|(_, m)| {
                                            m.transducer == tr
                                                && (q.is_empty()
                                                    || m.brand.to_ascii_lowercase().contains(&q)
                                                    || m.model.to_ascii_lowercase().contains(&q))
                                        })
                                        .take(80)
                                        .map(|(i, m)| {
                                            (i, format!("{} {}", m.brand, m.model), m.pattern)
                                        })
                                        .collect();
                                    for (m_idx, m_title, pat) in rows {
                                        if cascade_menu_row(
                                            ui,
                                            palette,
                                            CascadeMenuRowSpec {
                                                icon: StudioVectorIcon::PolarLobe(pat),
                                                title: &m_title,
                                                subtitle: None,
                                                selected: cur_m == m_idx,
                                                has_submenu: false,
                                                highlighted: false,
                                            },
                                        )
                                        .clicked()
                                        {
                                            app.select_guided_microphone(m_idx);
                                            close_now = true;
                                        }
                                    }
                                });
                            });
                        });
                    }
                    GuidedCascadePopup::MicAim => {
                        ui.set_width(238.0);
                        let cur = MicAimPreset::from_aim(&app.session.rig.active_mic().aim);
                        for preset in MicAimPreset::ALL {
                            let sel = cur == preset;
                            if cascade_menu_row(
                                ui,
                                palette,
                                CascadeMenuRowSpec {
                                    icon: StudioVectorIcon::Cube3d,
                                    title: preset.label(),
                                    subtitle: None,
                                    selected: sel,
                                    has_submenu: false,
                                    highlighted: sel,
                                },
                            )
                            .clicked()
                            {
                                let mut rig = app.session.rig.clone();
                                preset.apply_to_slot(rig.active_mic_mut());
                                let _ = app.session.set_rig(rig);
                                app.refresh_guided_studio_live_audio(false, true);
                                close_now = true;
                            }
                        }
                    }
                }
            });
        });

    if close_now {
        app.open_guided_cascade = None;
        app.request_repaint();
    }
}
