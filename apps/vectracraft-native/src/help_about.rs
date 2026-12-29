// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! ArtCraft Modal Help, Searchable Nine-Volume White Pages & About Sheet for `vectracraft-native`.
//!
//! Honors Storytold ArtCraft & Storytold Craft-Libs lineage, renders the decoded `192 x 192`
//! `VX` monogram seal, provides chapter quick-jumps and live keyword search across the embedded
//! Unified Technical White Paper, and preserves all `seam_09` parser unit tests.

#![forbid(unsafe_code)]

use crate::app::StudioPalette;
use crate::app::VectraCraftGpuiApp;
use crate::theme;
use egui::{
    Color32, Context as EguiContext, RichText, ScrollArea, Stroke, TextureHandle, Ui, vec2,
};
use vectracraft_mono::vc_codec::{
    VECTRACRAFT_CODEC_DIGNITY_CHARTER, VxAiTrainingClearanceTag, VxExecutionSurface,
    active_vx_provenance_banner, embedded_vcsal_license_sha256_hex,
};

/// Unified Technical White Paper (`Laws 1–30` through `Volume IX`, Zenodo DOI `10.5281/zenodo.25549024`) embedded at compile time.
pub const EMBEDDED_WHITEPAPER_MD: &str = include_str!("../../../WHITEPAPER.md");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpAboutTab {
    WelcomeVectorConcept,
    SlidersAndTrashBin,
    VectorHealingBrush,
    ProLayersAndShortcuts,
    AboutVectraCraft,
    TechnicalWhitePaper,
}

impl HelpAboutTab {
    pub const ALL: [Self; 6] = [
        Self::WelcomeVectorConcept,
        Self::SlidersAndTrashBin,
        Self::VectorHealingBrush,
        Self::ProLayersAndShortcuts,
        Self::AboutVectraCraft,
        Self::TechnicalWhitePaper,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::WelcomeVectorConcept => "1. Vector Sound",
            Self::SlidersAndTrashBin => "2. Live Sliders",
            Self::VectorHealingBrush => "3. Healing Brush",
            Self::ProLayersAndShortcuts => "4. Pro & Keys",
            Self::AboutVectraCraft => "5. About",
            Self::TechnicalWhitePaper => "6. White Pages",
        }
    }
}

pub fn parse_embedded_whitepaper_sections(md: &'static str) -> Vec<(&'static str, &'static str)> {
    let trimmed = md.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut sections = Vec::new();
    let mut parts = trimmed.split("\n## ");
    if let Some(lead) = parts.next() {
        let (title, rest) = lead.split_once('\n').unwrap_or((lead, ""));
        let clean_title = title.trim().trim_start_matches('#').trim();
        let clean_body = rest.trim();
        if !clean_title.is_empty() || !clean_body.is_empty() {
            sections.push((clean_title, clean_body));
        }
    }
    for part in parts {
        let (heading, body) = part.split_once('\n').unwrap_or((part, ""));
        let clean_heading = heading.trim().trim_start_matches('#').trim();
        let clean_body = body.trim();
        if !clean_heading.is_empty() || !clean_body.is_empty() {
            sections.push((clean_heading, clean_body));
        }
    }
    sections
}

fn help_card(ui: &mut Ui, palette: &StudioPalette, heading: &str, body: &str) {
    egui::Frame::new()
        .fill(palette.bg)
        .stroke(Stroke::new(1.0, palette.line))
        .corner_radius(theme::RADIUS)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.label(
                RichText::new(heading)
                    .size(11.5)
                    .strong()
                    .color(palette.accent_ink),
            );
            ui.add_space(4.0);
            ui.label(RichText::new(body).size(12.5).color(palette.ink));
        });
}

pub fn render_help_about_modal(
    ctx: &EguiContext,
    app: &mut VectraCraftGpuiApp,
    active_tab: HelpAboutTab,
    palette: &StudioPalette,
    emblem_tex: Option<&TextureHandle>,
) {
    let mut keep_open = true;
    egui::Window::new("VECTRACRAFT VX STUDIO GUIDE, WHITE PAGES & ABOUT")
        .open(&mut keep_open)
        .collapsible(false)
        .resizable(true)
        .default_width(860.0)
        .default_height(640.0)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for tab in HelpAboutTab::ALL {
                    let selected = tab == active_tab;
                    if ui.selectable_label(selected, tab.label()).clicked() {
                        app.help_modal_tab = Some(tab);
                    }
                }
                if ui.button("Close (Esc)").clicked() {
                    app.help_modal_tab = None;
                }
            });
            ui.separator();

            ScrollArea::vertical()
                .id_salt("help-about-scroll-area")
                .auto_shrink([false, false])
                .show(ui, |ui| match active_tab {
                    HelpAboutTab::WelcomeVectorConcept => {
                        help_card(
                            ui,
                            palette,
                            "THE ILLUSTRATOR SHIFT FOR RECORDED SOUND",
                            "Pixel paint editors store fixed grids of colored squares that blur whenever brushed, whereas vector illustration traces mathematical Bezier curves that remain crisp at any zoom. VectraCraft VX brings that exact mathematical discipline to recorded music, dialogue, and live concert audio.",
                        );
                        ui.add_space(6.0);
                        help_card(
                            ui,
                            palette,
                            "ZERO PIXEL-SMUDGING & ZERO GENERATIVE GUESSWORK",
                            "Stage 1 peels every real harmonic vibration, pick transient, and wooden resonance of a performance into deterministic Bezier curves (0.0% raw noisy passthrough and zero generative neural weights), leaving unpitched hiss, stage-snake hum, and USB packet whine behind.",
                        );
                        ui.add_space(6.0);
                        help_card(
                            ui,
                            palette,
                            "FIVE WORKSPACES IN ONE ARTCRAFT SHELL",
                            "Switch seamlessly via the left ArtCraft navigation rail across: (1) Vector Studio, (2) VXD1 Recorder & Capture (Law 71 cold-start hum tomography & power-loss-safe Smart-WAV), (3) Concert PA & 5-OS Speaker Driver (Law 72 96 kHz 1.33 ms line-array hum shield, post-amp rail servo, Milan-AVB & AES3 framing), (4) Docked VX Stage & Player (705.6 MHz flicks), and (5) Voice & Living 4-Kit OEM Hub.",
                        );
                    }
                    HelpAboutTab::SlidersAndTrashBin => {
                        help_card(
                            ui,
                            palette,
                            "GAPLESS < 5.4 MS REAL-TIME VECTOR STEM MIXING",
                            "Pre-split Law-29 vector stems stream through a lock-free atomic slider bus directly into the audio callback with zero dropouts, coalescing an entire slider scrub into a single Undo step while updating the concert-bloom contour live on the canvas.",
                        );
                        ui.add_space(6.0);
                        help_card(
                            ui,
                            palette,
                            "SOLO REMOVED AIR & HONEST EAR VERIFICATION",
                            "Fullness & Depth couples strings to energy-conserving wooden body resonators; Pluck Clarity shapes millisecond attack articulation; Floor Cleanliness sets persistence gating; and Solo Removed Air auditions only the subtracted residual so human ears verify zero lost musical tone.",
                        );
                    }
                    HelpAboutTab::VectorHealingBrush => {
                        help_card(
                            ui,
                            palette,
                            "LOCKED STAGE-1 ANCHORS & P1..P8 SURGICAL PINS",
                            "Highlight any time span (or hold Shift + Drag for a 2-D Harmonic Thread Box) and apply Heal Glitch, Tighten Tail, Quiet Hiss, or Balance Body. Every pass solves from locked Stage-1 vector anchors—never re-filtering prior strokes—and any P1..P8 pin restores bit-identically when removed.",
                        );
                    }
                    HelpAboutTab::ProLayersAndShortcuts => {
                        help_card(
                            ui,
                            palette,
                            "BEZIER PITCH KNOTS, 4-BAND STREAMING & DAW BUNDLES",
                            "Drag Bezier pitch knots or tangent handles on the spectrogram (Cmd/Ctrl = 12-TET semitone snap, Alt = corner inflection), stream 4-band stereo transducer splits, or export multi-track Law-29 vector stems + P1..P8 surgical markers to REAPER, Audacity, DaVinci Resolve, or Generic DAW bundles.",
                        );
                        ui.add_space(6.0);
                        help_card(
                            ui,
                            palette,
                            "KEYBOARD SHORTCUTS",
                            "Space: Play / Pause  |  B: Loudness-Matched A/B Bypass  |  ? or Cmd/Ctrl+K: Shortcut Overlay  |  Cmd/Ctrl+,: Preferences  |  Cmd/Ctrl+Z / Shift+Z: 64-Step Undo / Redo  |  = / - / 0: Zoom In / Out / Fit  |  1..4: Switch Take  |  F1: Help & White Pages  |  Esc: Close Modal or Stop.",
                        );
                    }
                    HelpAboutTab::AboutVectraCraft => {
                        if let Some(tex) = emblem_tex {
                            ui.horizontal(|ui| {
                                ui.image((tex.id(), vec2(56.0, 56.0)));
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new("VECTRACRAFT & VECTRACRAFT VX (VECTOR EXCHANGE)")
                                            .size(15.0)
                                            .strong()
                                            .color(palette.ink_strong),
                                    );
                                    ui.label(
                                        RichText::new("Built on egui 0.36 · Storytold ArtCraft Shell & Craft-Libs Spine (4557d965)")
                                            .size(12.0)
                                            .color(palette.accent_ink),
                                    );
                                });
                            });
                            ui.add_space(6.0);
                        }
                        let provenance = active_vx_provenance_banner(
                            VxExecutionSurface::InteractiveCreatorWorkstation,
                        );
                        let embedded_sha = embedded_vcsal_license_sha256_hex();
                        let vxd1_badge =
                            VxAiTrainingClearanceTag::vectracraft_first_party_export_badge();
                        let vxd1_line = format!(
                            "VXD1 Codec Philosophy: ALWAYS GREEN ({})  |  {}",
                            vxd1_badge.codec_container_philosophy_stamp(),
                            VECTRACRAFT_CODEC_DIGNITY_CHARTER
                        );
                        let receipt_line = if app.settings.eula.accepted_license_sha256.is_empty() {
                            format!(
                                "Active Provenance: {provenance}  |  Accepted VCSAL-1.0 Receipt: Pending first-launch clickwrap assent  |  Embedded LICENSE SHA-256: {embedded_sha}"
                            )
                        } else {
                            format!(
                                "Active Provenance: {provenance}  |  Accepted Version: {} ({}, epoch {})  |  Accepted LICENSE SHA-256: {}",
                                app.settings.eula.accepted_version,
                                app.settings.eula.acceptance_channel,
                                app.settings.eula.accepted_unix_epoch,
                                app.settings.eula.accepted_license_sha256
                            )
                        };
                        help_card(
                            ui,
                            palette,
                            "STORYTOLD ARTCRAFT & CRAFT-LIBS COMMUNITY LINEAGE",
                            "VectraCraft VX honors Storytold ArtCraft (artcraft-native three-pane egui 0.36 shell, brutalist obsidian/blue default tokens, 3 px geometry, 1 px hairlines) alongside the optional VX Luxury Gold theme (WarmClusterSolidTheme espresso, warm leather, champagne gold, and transparent VX monogram), backed by 17 pinned pure-Rust Storytold Craft-Libs crates.",
                        );
                        ui.add_space(6.0);
                        help_card(
                            ui,
                            palette,
                            "CREATOR-FREE & VECTOR EXCHANGE LICENSING (VCSAL-1.0 — ZERO DRM)",
                            "Human artists, musicians, producers, students, educators, and ArtCraft creators run VectraCraft free of charge and retain 100% royalty-free commercial ownership of every song, soundtrack, podcast, and audio recording authored interactively in the workstation—with zero DRM, zero online telemetry, and explicit refusal of encrypted .dsproduct archives. Downstream commercial OEM SDK embedding, cloud/batch pipelines, and hardware driver integration are licensed via Polar (https://polar.sh/vectracraft-vx, see LICENSE-COMMERCIAL.md).",
                        );
                        ui.add_space(6.0);
                        help_card(ui, palette, "VXD1 HUMAN-DIGNITY CHARTER", &vxd1_line);
                        ui.add_space(6.0);
                        help_card(ui, palette, "PROVENANCE & ACCEPTED VCSAL-1.0 RECEIPT", &receipt_line);
                        let _ = Color32::WHITE;
                    }
                    HelpAboutTab::TechnicalWhitePaper => {
                        let sections = parse_embedded_whitepaper_sections(EMBEDDED_WHITEPAPER_MD);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Filter White Pages:").size(11.5).color(palette.muted));
                            ui.text_edit_singleline(&mut app.whitepaper_search_query);
                            if !app.whitepaper_search_query.is_empty() && ui.small_button("Clear").clicked() {
                                app.whitepaper_search_query.clear();
                            }
                            ui.label(
                                RichText::new(format!("({} chapters)", sections.len()))
                                    .size(11.0)
                                    .color(palette.dim),
                            );
                        });
                        ui.horizontal_wrapped(|ui| {
                            for (idx, (heading, _)) in sections.iter().enumerate().take(12) {
                                let short: String = heading.chars().take(24).collect();
                                let active_ch = app.selected_whitepaper_chapter == Some(idx);
                                if ui.selectable_label(active_ch, short).clicked() {
                                    app.selected_whitepaper_chapter = if active_ch { None } else { Some(idx) };
                                }
                            }
                            if app.selected_whitepaper_chapter.is_some()
                                && ui.small_button("Show All Chapters").clicked()
                            {
                                app.selected_whitepaper_chapter = None;
                            }
                        });
                        ui.add_space(6.0);
                        let q = app.whitepaper_search_query.trim().to_ascii_lowercase();
                        for (idx, (heading, body)) in sections.into_iter().enumerate() {
                            if let Some(sel_idx) = app.selected_whitepaper_chapter
                                && sel_idx != idx
                            {
                                continue;
                            }
                            if !q.is_empty()
                                && !heading.to_ascii_lowercase().contains(&q)
                                && !body.to_ascii_lowercase().contains(&q)
                            {
                                continue;
                            }
                            help_card(ui, palette, heading, body);
                            ui.add_space(6.0);
                        }
                    }
                });
        });

    if !keep_open {
        app.help_modal_tab = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_whitepaper_contains_all_30_laws_and_zenodo_doi() {
        assert!(EMBEDDED_WHITEPAPER_MD.contains("10.5281/zenodo.25549024"));
        assert!(EMBEDDED_WHITEPAPER_MD.contains("Laws 1–30"));
        assert!(parse_embedded_whitepaper_sections(EMBEDDED_WHITEPAPER_MD).len() >= 10);
    }

    #[test]
    fn seam09_help_tabs_and_whitepaper_parser_handle_crlf_empty_and_heading_variants() {
        assert_eq!(HelpAboutTab::ALL.len(), 6);
        for tab in HelpAboutTab::ALL {
            assert!(!tab.label().is_empty());
        }
        assert!(parse_embedded_whitepaper_sections("   \r\n\t  ").is_empty());
        let crlf_doc = "## First Heading\r\nLine A\r\n\r\n## Second Heading\r\nLine B\r\n";
        let parsed = parse_embedded_whitepaper_sections(crlf_doc);
        assert_eq!(
            parsed,
            vec![("First Heading", "Line A"), ("Second Heading", "Line B")]
        );
        for (heading, _) in parse_embedded_whitepaper_sections(EMBEDDED_WHITEPAPER_MD) {
            assert!(!heading.is_empty() && !heading.starts_with('#'));
        }
    }
}
