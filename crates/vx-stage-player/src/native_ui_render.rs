// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Scene-tree UI renderer for `NativeVxPlayerApp` peeled from `native_ui.rs`.

use super::*;

impl<S: ByteSource> NativeVxPlayerApp<S> {
    /// Renders the clean VLC-faithful **VectraCraft VX Player** scene tree into any `RustUiBackend`.
    pub fn render_native_ui<B: RustUiBackend>(&self, backend: &mut B) {
        let t = &self.theme;
        let win_w = self.form_factor.recommended_width_dip();
        let stacked = self.form_factor.stacks_deck_vertically();
        let stage_h = if stacked { 340.0 } else { 236.0 };
        let status_h = if self.status_bar_visible { 28.0 } else { 0.0 };
        let win_h = 188.0 + stage_h + status_h;

        // 1. Main Window Frame (Solid Walnut 0x211916, zero blur, zero external demo bar)
        let win_rect = UiRect::new(0.0, 0.0, win_w, win_h);
        backend.fill_rounded_rect(win_rect, t.window_radius_dip, t.surface_shell);
        backend.stroke_rounded_rect(win_rect, t.window_radius_dip, t.border_cluster, 1.0);

        // 2. Classic Top Horizontal Menu Bar: Media · Playback · Audio · Tools · View · Help
        let menubar_rect = UiRect::new(1.0, 1.0, win_w - 2.0, 32.0);
        backend.fill_rounded_rect(menubar_rect, t.window_radius_dip, t.surface_menubar);

        let mut menu_x = if stacked { 12.0 } else { 58.0 };
        let mut active_menu_anchor_x = menu_x;
        for cat in TopMenuCategory::ALL {
            let lbl = cat.label();
            let bw = (lbl.len() as f32) * 7.2 + 18.0;
            let brect = UiRect::new(menu_x, 4.0, bw, 24.0);
            let is_open = self.open_top_menu == Some(cat);
            if is_open {
                active_menu_anchor_x = menu_x;
                backend.fill_rounded_rect(brect, 5.0, t.cluster_core);
                backend.stroke_rounded_rect(brect, 5.0, t.gold_champagne, 1.0);
            }
            backend.draw_text(
                (menu_x + 9.0, 11.0),
                lbl,
                12.0,
                if is_open { t.ink_vellum } else { t.ink_sand },
                is_open,
            );
            backend.register_hit_box(PlayerControlId::ToggleTopMenu(cat), brect);
            menu_x += bw + 3.0;
        }

        // 3. Clean Identity Header (Floating Transparent Golden Emblem — zero header export buttons!)
        let crest_rect = UiRect::new(
            18.0,
            42.0,
            t.header_emblem.width_dip as f32,
            t.header_emblem.height_dip as f32,
        );
        backend.draw_rgba_image(
            crest_rect,
            EMBEDDED_EMBLEM_WIDTH,
            EMBEDDED_EMBLEM_HEIGHT,
            t.header_emblem.opacity,
        );
        backend.draw_text((74.0, 50.0), PLAYER_APP_NAME, 14.5, t.ink_vellum, true);
        let subtitle = self
            .active_media_title
            .as_deref()
            .unwrap_or("No media loaded");
        backend.draw_text((74.0, 69.0), subtitle, 12.0, t.ink_sand, false);

        // 4. Central Solid Cluster (#453630) Stage + Optional Docked Playlist
        let workspace_w = win_w - 32.0;
        let stage_w = if self.docked_playlist_open && !stacked {
            workspace_w * 0.63
        } else {
            workspace_w
        };
        let stage_rect = UiRect::new(16.0, 100.0, stage_w, stage_h);
        backend.fill_rounded_rect(stage_rect, t.deck_radius_dip, t.cluster_core);
        backend.stroke_rounded_rect(stage_rect, t.deck_radius_dip, t.border_cluster, 1.0);

        let left_w = if stacked {
            stage_rect.w - 28.0
        } else {
            (stage_rect.w - 42.0) * 0.65
        };
        let display_well = UiRect::new(
            stage_rect.x + 14.0,
            stage_rect.y + 14.0,
            left_w,
            if stacked { 150.0 } else { stage_h - 28.0 },
        );
        backend.fill_rounded_rect(display_well, t.well_radius_dip, t.surface_well);
        backend.stroke_rounded_rect(display_well, t.well_radius_dip, t.border_subtle, 1.0);

        let show_waveform = match self.vis_mode {
            StageVisualizationMode::AlwaysWaveformScope => true,
            StageVisualizationMode::MinimalEmblemStage => false,
            StageVisualizationMode::AutoEmblemIdleWaveformActive => self.media_loaded,
        };

        let seal_w = t.ribbon_center_seal.width_dip as f32;
        let seal_h = t.ribbon_center_seal.height_dip as f32;
        let seal_rect = UiRect::new(
            display_well.x + (display_well.w - seal_w) * 0.5,
            display_well.y + (display_well.h - seal_h) * 0.5,
            seal_w,
            seal_h,
        );

        if !show_waveform {
            // VLC-style clean idle center emblem welcome screen
            backend.draw_rgba_image(
                seal_rect,
                EMBEDDED_EMBLEM_WIDTH,
                EMBEDDED_EMBLEM_HEIGHT,
                218,
            );
            backend.draw_text(
                (display_well.x + 20.0, seal_rect.y + seal_h + 10.0),
                "Drop audio file here or choose Media -> Open File...",
                11.5,
                t.ink_sand,
                false,
            );
            backend.register_hit_box(PlayerControlId::OpenFileDialog, display_well);
        } else {
            backend.draw_rgba_image(
                seal_rect,
                EMBEDDED_EMBLEM_WIDTH,
                EMBEDDED_EMBLEM_HEIGHT,
                t.ribbon_center_seal.opacity,
            );
            let segs = 28usize;
            let mut prev_pt = (display_well.x + 10.0, display_well.y + display_well.h * 0.5);
            for i in 1..=segs {
                let u = (i as f32) / (segs as f32);
                let x = display_well.x + 10.0 + u * (display_well.w - 20.0);
                let wave = ((u * 9.0) as f64).sin() as f32;
                let y = display_well.y + display_well.h * 0.5 - wave * 16.0;
                backend.draw_ribbon_segment(prev_pt, (x, y), t.gold_luminous, 2.0);
                prev_pt = (x, y);
            }
        }

        // Output Channel Meters
        let meter_well = if stacked {
            UiRect::new(
                stage_rect.x + 14.0,
                display_well.y + display_well.h + 12.0,
                left_w,
                148.0,
            )
        } else {
            let mx = display_well.x + display_well.w + 14.0;
            UiRect::new(
                mx,
                stage_rect.y + 14.0,
                stage_rect.x + stage_rect.w - 14.0 - mx,
                stage_h - 28.0,
            )
        };
        backend.fill_rounded_rect(meter_well, t.well_radius_dip, t.surface_well);
        backend.stroke_rounded_rect(meter_well, t.well_radius_dip, t.border_subtle, 1.0);

        let layout = self.player.speaker_layout();
        let labels = speaker_channel_labels(layout);
        let lvls = self.meters.active_levels(layout);
        let col_step = (meter_well.w - 20.0) / (labels.len().max(1) as f32);
        for (idx, &ch_lbl) in labels.iter().enumerate() {
            let cx = meter_well.x + 10.0 + (idx as f32 + 0.5) * col_step;
            let track = UiRect::new(cx - 4.5, meter_well.y + 32.0, 9.0, meter_well.h - 56.0);
            backend.fill_rounded_rect(track, 999.0, t.surface_elevated);
            let lvl = lvls.get(idx).copied().unwrap_or(0.03).clamp(0.03, 1.0);
            let fill_h = track.h * lvl;
            let bar = UiRect::new(track.x, track.y + track.h - fill_h, track.w, fill_h);
            backend.fill_rounded_rect(bar, 999.0, t.gold_luminous);
            backend.draw_text(
                (cx - 4.0, track.y + track.h + 8.0),
                ch_lbl,
                10.0,
                t.ink_sand,
                false,
            );
        }

        if self.docked_playlist_open && !stacked {
            let pl_x = stage_rect.x + stage_rect.w + 12.0;
            let pl_rect = UiRect::new(pl_x, 100.0, win_w - 16.0 - pl_x, stage_h);
            backend.fill_rounded_rect(pl_rect, t.deck_radius_dip, t.surface_well);
            backend.stroke_rounded_rect(pl_rect, t.deck_radius_dip, t.border_subtle, 1.0);
            backend.draw_text((pl_x + 12.0, 112.0), "Playlist", 12.0, t.ink_vellum, true);
        }

        // 5. Classic VLC Seek Progress Slider + Bottom Transport Bar + Status Bar
        let seek_y = stage_rect.y + stage_rect.h + 10.0;
        let seek_bar = UiRect::new(72.0, seek_y + 4.0, win_w - 144.0, 6.0);
        backend.fill_rounded_rect(seek_bar, 999.0, t.surface_well);
        backend.register_hit_box(PlayerControlId::ScrubSeekBar, seek_bar);

        let trans_y = seek_y + 18.0;
        let trans_rect = UiRect::new(16.0, trans_y, win_w - 32.0, 50.0);
        backend.fill_rounded_rect(trans_rect, 10.0, t.surface_well);
        backend.stroke_rounded_rect(trans_rect, 10.0, t.border_subtle, 1.0);

        let play_btn = UiRect::new(28.0, trans_y + 9.0, 78.0, 32.0);
        backend.fill_rounded_rect(play_btn, 6.0, t.drab_core);
        backend.stroke_rounded_rect(play_btn, 6.0, t.gold_luminous, 1.0);
        backend.draw_text(
            (48.0, trans_y + 18.0),
            if self.playing { "Pause" } else { "Play" },
            12.0,
            t.ink_on_gold,
            true,
        );
        backend.register_hit_box(PlayerControlId::PlayPauseToggle, play_btn);

        let stop_btn = UiRect::new(152.0, trans_y + 9.0, 44.0, 32.0);
        backend.fill_rounded_rect(stop_btn, 6.0, t.surface_elevated);
        backend.draw_text((161.0, trans_y + 18.0), "Stop", 11.5, t.ink_vellum, false);
        backend.register_hit_box(PlayerControlId::StopTransport, stop_btn);

        if self.status_bar_visible {
            let sb_rect = UiRect::new(1.0, win_h - 28.0, win_w - 2.0, 27.0);
            backend.fill_rounded_rect(sb_rect, t.window_radius_dip, t.surface_menubar);
            let status_txt = if self.media_loaded {
                subtitle
            } else {
                "Idle — Ready"
            };
            backend.draw_text((16.0, win_h - 19.0), status_txt, 11.0, t.ink_muted, false);
        }

        // 6. Active Top Dropdown & Cascading Submenu Flyouts
        if let Some(open_cat) = self.open_top_menu {
            let tree = self.build_top_cascading_menubar();
            if let Some((_, entries)) = tree.into_iter().find(|(c, _)| *c == open_cat) {
                let drop_w = 240.0f32;
                let drop_x = active_menu_anchor_x.min((win_w - drop_w - 12.0).max(8.0));
                let drop_h = (entries.len() as f32) * 25.0 + 10.0;
                let drop_rect = UiRect::new(drop_x, 34.0, drop_w, drop_h);
                backend.fill_rounded_rect(drop_rect, 9.0, t.surface_elevated);
                backend.stroke_rounded_rect(drop_rect, 9.0, t.gold_champagne, 1.0);

                let mut row_y = 39.0f32;
                for entry in entries {
                    match entry {
                        CascadingMenuEntry::Separator => {
                            let sep = UiRect::new(drop_x + 8.0, row_y + 5.0, drop_w - 16.0, 1.0);
                            backend.fill_rounded_rect(sep, 0.0, t.border_subtle);
                            row_y += 12.0;
                        }
                        CascadingMenuEntry::DisabledInfo(txt) => {
                            backend.draw_text(
                                (drop_x + 14.0, row_y + 6.0),
                                txt,
                                11.5,
                                t.ink_muted,
                                false,
                            );
                            row_y += 24.0;
                        }
                        CascadingMenuEntry::Action {
                            label,
                            control_id,
                            checked,
                            ..
                        } => {
                            let item_rect = UiRect::new(drop_x + 5.0, row_y, drop_w - 10.0, 23.0);
                            backend.draw_text(
                                (drop_x + 14.0, row_y + 5.0),
                                &label,
                                11.5,
                                if checked {
                                    t.gold_luminous
                                } else {
                                    t.ink_vellum
                                },
                                checked,
                            );
                            backend.register_hit_box(control_id, item_rect);
                            row_y += 25.0;
                        }
                        CascadingMenuEntry::Submenu {
                            submenu_id,
                            label,
                            children,
                        } => {
                            let item_rect = UiRect::new(drop_x + 5.0, row_y, drop_w - 10.0, 23.0);
                            let sub_open = self.open_submenu == Some(submenu_id);
                            backend.draw_text(
                                (drop_x + 14.0, row_y + 5.0),
                                label,
                                11.5,
                                t.gold_luminous,
                                sub_open,
                            );
                            backend.register_hit_box(
                                PlayerControlId::ToggleCascadingSubmenu(submenu_id),
                                item_rect,
                            );

                            if sub_open {
                                let sub_w = 236.0f32;
                                let sub_x = if drop_x + drop_w + sub_w + 8.0 <= win_w {
                                    drop_x + drop_w + 4.0
                                } else {
                                    (drop_x - sub_w - 4.0).max(8.0)
                                };
                                let sub_h = (children.len() as f32) * 25.0 + 10.0;
                                let sub_rect = UiRect::new(sub_x, row_y, sub_w, sub_h);
                                backend.fill_rounded_rect(sub_rect, 9.0, t.surface_elevated);
                                backend.stroke_rounded_rect(sub_rect, 9.0, t.gold_champagne, 1.0);

                                let mut sub_y = row_y + 5.0;
                                for child in children {
                                    match child {
                                        CascadingMenuEntry::Separator => {
                                            let sep = UiRect::new(
                                                sub_x + 8.0,
                                                sub_y + 5.0,
                                                sub_w - 16.0,
                                                1.0,
                                            );
                                            backend.fill_rounded_rect(sep, 0.0, t.border_subtle);
                                            sub_y += 12.0;
                                        }
                                        CascadingMenuEntry::DisabledInfo(txt) => {
                                            backend.draw_text(
                                                (sub_x + 14.0, sub_y + 6.0),
                                                txt,
                                                11.5,
                                                t.ink_muted,
                                                false,
                                            );
                                            sub_y += 24.0;
                                        }
                                        CascadingMenuEntry::Action {
                                            label: c_lbl,
                                            control_id: c_id,
                                            checked: c_chk,
                                            ..
                                        } => {
                                            let c_rect =
                                                UiRect::new(sub_x + 5.0, sub_y, sub_w - 10.0, 23.0);
                                            backend.draw_text(
                                                (sub_x + 14.0, sub_y + 5.0),
                                                &c_lbl,
                                                11.5,
                                                if c_chk { t.gold_luminous } else { t.ink_vellum },
                                                c_chk,
                                            );
                                            backend.register_hit_box(c_id, c_rect);
                                            sub_y += 25.0;
                                        }
                                        CascadingMenuEntry::Submenu { .. } => {}
                                    }
                                }
                            }
                            row_y += 25.0;
                        }
                    }
                }
            }
        }

        // 7. Active Dialog Modal Overlay
        if let Some(dialog) = self.active_modal {
            let doc = self.build_modal_document(dialog);
            let modal_w = (win_w - 48.0).min(640.0);
            let modal_h = 250.0f32;
            let mx = (win_w - modal_w) * 0.5;
            let my = 52.0f32;
            let modal_rect = UiRect::new(mx, my, modal_w, modal_h);
            backend.fill_rounded_rect(modal_rect, 13.0, t.surface_shell);
            backend.stroke_rounded_rect(modal_rect, 13.0, t.gold_champagne, 1.0);

            let close_rect = UiRect::new(mx + modal_w - 76.0, my + 8.0, 62.0, 24.0);
            backend.fill_rounded_rect(close_rect, 6.0, t.surface_elevated);
            backend.draw_text(
                (mx + modal_w - 62.0, my + 14.0),
                "Close",
                11.0,
                t.ink_vellum,
                true,
            );
            backend.register_hit_box(PlayerControlId::CloseMenusAndModals, close_rect);
            backend.draw_text((mx + 16.0, my + 14.0), doc.title, 13.5, t.ink_vellum, true);
            backend.draw_text(
                (mx + 16.0, my + 52.0),
                &doc.primary_summary,
                11.5,
                t.ink_sand,
                false,
            );
        }
    }
}
