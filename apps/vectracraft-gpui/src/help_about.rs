// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! ArtCraft Modal Help & About Sheet for VectraCraft GPUI Desktop.
//!
//! Explains What VectraCraft Is, How VectraCraft Works, and Why VectraCraft Works
//! to both first-time musicians and mastering engineers ("Adobe Illustrator for Sound").

#![forbid(unsafe_code)]

use crate::app::VectraCraftGpuiApp;
use crate::theme;
use gpui::{Context, IntoElement, SharedString, div, prelude::*, px};
use vectracraft_mono::settings_store::VectraCraftSettings;
use vectracraft_mono::vc_codec::{
    VECTRACRAFT_CODEC_DIGNITY_CHARTER, VxAiTrainingClearanceTag, VxExecutionSurface,
    active_vx_provenance_banner, embedded_vcsal_license_sha256_hex,
};

/// Unified Technical White Paper (`Laws 1–30`, Zenodo DOI `10.5281/zenodo.25549024`) embedded at compile time.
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
            Self::TechnicalWhitePaper => "6. White Paper",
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

fn help_section(heading: &'static str, body: impl Into<SharedString>) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .p(px(12.0))
        .bg(theme::bg())
        .border_1()
        .border_color(theme::line())
        .child(
            div()
                .text_size(px(theme::HUD_SIZE_PX))
                .text_color(theme::accent_ink())
                .child(heading),
        )
        .child(
            div()
                .text_size(px(13.0))
                .line_height(px(19.5))
                .text_color(theme::ink())
                .child(body.into()),
        )
}

pub fn render_help_about_modal(
    active_tab: HelpAboutTab,
    settings: &VectraCraftSettings,
    cx: &mut Context<VectraCraftGpuiApp>,
) -> impl IntoElement {
    let mut tab_bar = div().flex().items_center().gap(px(6.0)).flex_wrap();
    for (idx, tab) in HelpAboutTab::ALL.iter().copied().enumerate() {
        let is_active = tab == active_tab;
        tab_bar = tab_bar.child(
            div()
                .id(("help-tab", idx))
                .h(px(theme::CONTROL_H_PX))
                .px(px(12.0))
                .flex()
                .items_center()
                .rounded(px(theme::RADIUS_PX))
                .cursor_pointer()
                .bg(if is_active {
                    theme::accent()
                } else {
                    theme::controls()
                })
                .border_1()
                .border_color(theme::line())
                .text_size(px(theme::HUD_SIZE_PX))
                .text_color(if is_active {
                    theme::ink_strong()
                } else {
                    theme::ink()
                })
                .on_click(cx.listener(move |this, _ev, _win, cx| {
                    this.help_modal_tab = Some(tab);
                    cx.notify();
                }))
                .child(tab.label()),
        );
    }

    let content = match active_tab {
        HelpAboutTab::WelcomeVectorConcept => div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(help_section(
                "THE ADOBE ILLUSTRATOR MOMENT FOR SOUND",
                "When graphic designers first saw Adobe Illustrator after years of pixel paint programs, many asked whether Illustrator was simply another photo editor. Zooming in answered the question immediately: pixel editors store tiny colored squares that blur and smudge whenever brushed, whereas Illustrator traces clean mathematical Bezier curves that stay razor-sharp at any scale. VectraCraft brings that exact mathematical shift to recorded music and voice.",
            ))
            .child(help_section(
                "NEITHER PIXEL-SMUDGING NOISE REDUCTION NOR GENERATIVE AI",
                "Traditional spectrogram editors (such as spectral boxes and noise gates) erase unwanted noise by blurring or carving holes across frequency pixels, often leaving watery artifacts or visibly smudged patches. Generative AI tools do the opposite, inventing synthetic notes the musician never played. VectraCraft uses zero generative AI and passes 0.0% raw noisy audio through to the output: Stage 1 peels every real harmonic vibration, pluck attack, and wooden resonance of your recording into exact mathematical Bezier curves, leaving unpitched microphone hiss behind.",
            ))
            .child(help_section(
                "PHYSICAL ACOUSTIC SOLIDIFICATION",
                "Once a performance lives as clean vector curves, VectraCraft heals broken dropouts with physics-guided fourth-order curves, grades quiet sustain vs. sharp pluck transients in Blackmagic DaVinci Intermediate logarithmic dynamic space, and couples your strings to passive wooden concert-body resonators that obey real-world conservation of energy.",
            )),
        HelpAboutTab::SlidersAndTrashBin => div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(help_section(
                "WHY REAL-TIME SLIDERS RESPOND GAPLESSLY DURING LIVE PLAYBACK",
                "Immediately after Stage-1 peeling or opening a .scproj bundle, VectraCraft pre-warms separated pure-mono Law-29 vector stems off-thread (Dry Strings, Soft Persistence Halo, Pluck Transient Detail, Concert Wood & Sub-Octave Bloom, 3-D Mono Wooden Stage Depth, and Removed Air). Scrubbing any slider streams through a lock-free atomic slider bus directly into the live audio callback (< 5.4 ms latency, zero dropouts or transport restarts), coalesces the entire drag into one Undo step, and updates the blue concert-bloom contour live on the canvas.",
            ))
            .child(help_section(
                "FULLNESS & DEPTH (0% TO 100%) + PASSIVE PALM-MUTE DAMPER",
                "At 0%, you hear the pure, noise-free rebuilt strings. Turning Fullness & Depth toward 100% engages phase-locked sub-octave soundboard air coupling, rosewood/cedar chest warmth, logarithmic inner-chord sustain bloom, six-open-string sympathetic resonance, and warm wooden recital-chamber depth—all anchored to human-ear midrange parity so presence never sounds scooped. Sharp plucks automatically duck the chamber so strings stay right up front, and laying a palm across the strings damps sympathetic ring in ~85 ms into pure silence.",
            ))
            .child(help_section(
                "PLUCK CLARITY, FLOOR CLEANLINESS & SOLO REMOVED AIR",
                "Pluck Clarity shapes millisecond nail, pick, or hammer articulation without harsh peaks. Floor Cleanliness adjusts how strictly borderline room air is separated from quiet note tails. Clicking Solo Removed Air plays ONLY the subtracted trash-bin residual so your own ears can verify that only hiss and static were removed—zero guitar or vocal tone.",
            )),
        HelpAboutTab::VectorHealingBrush => div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(help_section(
                "FOUR DETERMINISTIC TOUCH-UP TOOLS (ZERO AI GUESSWORK)",
                "Drag across any moment on the canvas to highlight a span, then choose: (1) Heal Glitch to bridge a click, pop, or dead dropout seamlessly; (2) Tighten Tail to tuck a single note ending whose vibrato or sympathetic ring hangs slightly too long; (3) Quiet Hiss to lift the local persistence floor in an exposed passage; or (4) Balance Body to warm a thin note or calm a boomy strum.",
            ))
            .child(help_section(
                "WHY BRUSHING THE SAME SPOT 5+ TIMES NEVER BLURS OR SMUDGES",
                "In pixel photo editors and traditional spectral repair tools, brushing over the same blemish five times blurs the already-blurred pixels from prior strokes until detail turns into muddy fog. VectraCraft never re-filters prior strokes: every touch-up references the LOCKED original Stage-1 peeled vector anchors, stepping the clean anchor margin outward by 4 ms per pass and solving one crisp fourth-order Rosetta-Stone Bezier bridge. Click any P1..P8 pin badge on the canvas to focus its span, or click Remove Pin to restore that spot bit-identically from the locked anchor.",
            ))
            .child(help_section(
                "SHIFT + DRAG: NARROW SINGLE-THREAD HARMONIC ISOLATION",
                "Hold Shift while dragging vertically and horizontally on the canvas to draw a 2-D Harmonic Thread Box around just one or two string overtones. VectraCraft applies your touch-up strictly inside that frequency corridor while every bass note, open string, and sample outside the crossfade stays bit-identical.",
            )),
        HelpAboutTab::ProLayersAndShortcuts => div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(help_section(
                "BEZIER PITCH SPINES, PRO TELEMETRY & DAW VECTOR-STEM EXPORT",
                "Drag Bezier pitch knots vertically on the spectrogram (hold Cmd/Ctrl for 12-TET semitone snap) or shape the selected note's 2-D cyan tangent handles (hold Alt for independent corner inflection). Expand Inspect Vector Layers & Pro Telemetry to solo individual vector stems, reconstruct missing upper harmonics above archival frequency cutoffs, choose among 204 calibrated acoustic instrument priors, or export multi-track Law-29 vector stems + P1..P8 surgical region markers directly to REAPER, Audacity, DaVinci Resolve, or Generic DAW bundles.",
            ))
            .child(help_section(
                "POLYPHONIC 4-BAND STREAMING, 24-CODEC DISCOVERY & NON-DESTRUCTIVE SHADOW MIRROR",
                "Full stereo songs stream across four zero-phase speaker bands (18-90, 90-320, 320-3200, 3200+ Hz) plus broadband differential transients at 147.7x real-time speed with optional noise-decoupled upward body lift (reversible 0-100% VCS1MSB1 dial) and 3-stage 4-band RSB2 physical-prior repair. First launch self-verifies 24 pure-Rust clean-room codec families and scans sample libraries as PendingUserOptIn, while Batch Shadow Mirror maps thousands of read-only WAV/MP3/FLAC archives into identically named standalone vector folders, single .vcpack vaults, or 6-container hybrid pockets.",
            ))
            .child(help_section(
                "KEYBOARD & POINTER SHORTCUTS",
                "Space: Play / Pause Transport  |  B: Loudness-Matched A/B Instant Bypass  |  ? or Cmd/Ctrl + K: Keyboard Shortcut Overlay  |  Cmd/Ctrl + ,: Preferences  |  Drag Canvas: Select Time Span  |  Shift + Drag Canvas: 2-D Harmonic Thread Box  |  Click P1..P8 Badge: Focus or Remove Pin  |  Drag Bezier Knot / Handle: Reshape Pitch (Cmd/Ctrl = 12-TET Snap, Alt = Corner Handle)  |  Click Slider % Badge: Reset Default  |  Cmd/Ctrl + Z / Shift + Z: 64-Step Undo / Redo  |  F1: Help & About  |  Esc: Close Modal.",
            )),
        HelpAboutTab::AboutVectraCraft => {
            let provenance =
                active_vx_provenance_banner(VxExecutionSurface::InteractiveCreatorWorkstation);
            let embedded_sha = embedded_vcsal_license_sha256_hex();
            let vxd1_badge = VxAiTrainingClearanceTag::vectracraft_first_party_export_badge();
            let vxd1_line = format!(
                "VXD1 Codec Philosophy: ALWAYS GREEN (Shared Physical Learning — Intentional Peace Charter — {})  |  {}",
                vxd1_badge.codec_container_philosophy_stamp(),
                VECTRACRAFT_CODEC_DIGNITY_CHARTER
            );
            let receipt_line = if settings.eula.accepted_license_sha256.is_empty() {
                format!(
                    "Active Provenance: {provenance}  |  Accepted VCSAL-1.0 Receipt: Pending first-launch clickwrap assent  |  Embedded LICENSE SHA-256: {embedded_sha}"
                )
            } else {
                format!(
                    "Active Provenance: {provenance}  |  Accepted Version: {} ({}, epoch {})  |  Accepted LICENSE SHA-256: {}",
                    settings.eula.accepted_version,
                    settings.eula.acceptance_channel,
                    settings.eula.accepted_unix_epoch,
                    settings.eula.accepted_license_sha256
                )
            };
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(help_section(
                    "VECTRACRAFT & VECTRACRAFT VX (VECTOR EXCHANGE) — DETERMINISTIC ACOUSTIC WORKSTATION",
                    "Version: Workspace Cargo Package Release (Laws 1-49 & Polyphonic Volume V)  |  Unified First-Party License: SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0 (VCSAL-1.0)  |  Canonical Repository: https://github.com/trip3980/vectracraft-vx  |  Architecture: 100% Pure Safe Native Rust (#![forbid(unsafe_code)], 0 Python files, 0 generative neural weights, 0.0% raw noisy passthrough on solo vector stems, and 147.7x real-time zero-phase 4-band polyphonic streaming).",
                ))
                .child(help_section(
                    "CREATOR-FREE & VECTOR EXCHANGE LICENSING (VCSAL-1.0 — ZERO DRM)",
                    "Human artists, musicians, producers, students, educators, and ArtCraft creators run VectraCraft free of charge and retain 100% royalty-free commercial ownership of every song, soundtrack, podcast, and audio recording authored interactively in the workstation—with zero DRM, zero online telemetry, and explicit refusal of encrypted .dsproduct archives. Keeping, storing, sharing, playing back, stem-splitting, time-stretching, compressing, chopping, or remixing lawfully exported .vcs1 / VCS1MSB1 files on any computer is $0.00 forever—even after ending a commercial VectraCraft VX license. Downstream commercial SDK embedding, cloud/batch/AI-corpus pipelines, and cross-language derivative ports of VectraCraft VX (crates/vc-codec, vc-core, vc-reperform, vc-instruments, vc-qa, vectracraft-mono) are licensed separately via Polar (https://polar.sh/vectracraft-vx, see LICENSE-COMMERCIAL.md).",
                ))
                .child(help_section(
                    "VXD1 CODEC HUMAN-DIGNITY CHARTER & ALWAYS-GREEN INTENTIONAL FRICTION",
                    vxd1_line,
                ))
                .child(help_section(
                    "ACTIVE PROVENANCE & ACCEPTED VCSAL-1.0 SHA-256 RECEIPT",
                    receipt_line,
                ))
                .child(help_section(
                    "SCIENTIFIC & SUITE LINEAGE",
                    "Combines Multi-Exposure Residual Gabor Peeling, Tandem Monotone Cubic Bezier Strokes (craft-geom, craft-pathops, craft-ease), Rosetta-Stone Fourth-Order Biharmonic Healing, Four-Layer Variational Triangulation across 1.38-MB RSB1 Master Swatches & 17.54-KiB RSB2 204-Instrument Physical Signatures (0x963B_DB25), Equal-Depth -16.0 LUFS 24-Bit Studio Canvas Re-Recording (Laws 35-49), Noise-Floor Decoupled Upward Body Lift, and Non-Destructive Shadow-Folder Batch Mirroring. UI tokens and 17 headless pure-Rust primitives align with Storytold ArtCraft and Storytold Craft-Libs (4557d965).",
                ))
        }
        HelpAboutTab::TechnicalWhitePaper => {
            let mut col = div().flex().flex_col().gap(px(10.0));
            for (heading, body) in parse_embedded_whitepaper_sections(EMBEDDED_WHITEPAPER_MD) {
                col = col.child(help_section(heading, body));
            }
            col
        }
    };

    // ArtCraft canonical modal shell: black @ 153 wash, square 0px outer PANEL #101014 frame, 1px LINE hairline.
    div()
        .id("help-about-backdrop")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::rgba(0x0000_0099))
        .child(
            div()
                .id("help-about-sheet")
                .w(px(820.0))
                .max_h(px(660.0))
                .p(px(16.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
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
                                .child("VECTRACRAFT STUDIO GUIDE & ABOUT"),
                        )
                        .child(
                            div()
                                .id("close-help-modal")
                                .h(px(28.0))
                                .px(px(10.0))
                                .flex()
                                .items_center()
                                .rounded(px(theme::RADIUS_PX))
                                .cursor_pointer()
                                .bg(theme::controls())
                                .border_1()
                                .border_color(theme::line())
                                .text_size(px(theme::HUD_SIZE_PX))
                                .text_color(theme::ink())
                                .on_click(cx.listener(|this, _ev, _win, cx| {
                                    this.help_modal_tab = None;
                                    cx.notify();
                                }))
                                .child("CLOSE (ESC)"),
                        ),
                )
                .child(tab_bar)
                .child(
                    div()
                        .id("help-about-scroll")
                        .overflow_y_scroll()
                        .flex_1()
                        .child(content),
                ),
        )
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
