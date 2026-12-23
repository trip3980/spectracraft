// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! ArtCraft Modal Help & About Sheet for SpectraCraft GPUI Desktop.
//!
//! Explains What SpectraCraft Is, How SpectraCraft Works, and Why SpectraCraft Works
//! to both first-time musicians and mastering engineers ("Adobe Illustrator for Sound").

#![forbid(unsafe_code)]

use crate::app::SpectraCraftGpuiApp;
use crate::theme;
use gpui::{Context, IntoElement, div, prelude::*, px};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpAboutTab {
    WelcomeVectorConcept,
    SlidersAndTrashBin,
    VectorHealingBrush,
    ProLayersAndShortcuts,
    AboutSpectraCraft,
}

impl HelpAboutTab {
    pub const ALL: [Self; 5] = [
        Self::WelcomeVectorConcept,
        Self::SlidersAndTrashBin,
        Self::VectorHealingBrush,
        Self::ProLayersAndShortcuts,
        Self::AboutSpectraCraft,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::WelcomeVectorConcept => "1. Vector Sound",
            Self::SlidersAndTrashBin => "2. Live Sliders",
            Self::VectorHealingBrush => "3. Healing Brush",
            Self::ProLayersAndShortcuts => "4. Pro & Keys",
            Self::AboutSpectraCraft => "5. About",
        }
    }
}

fn help_section(heading: &'static str, body: &'static str) -> gpui::Div {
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
                .child(body),
        )
}

pub fn render_help_about_modal(
    active_tab: HelpAboutTab,
    cx: &mut Context<SpectraCraftGpuiApp>,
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
                "When graphic designers first saw Adobe Illustrator after years of pixel paint programs, many asked whether Illustrator was simply another photo editor. Zooming in answered the question immediately: pixel editors store tiny colored squares that blur and smudge whenever brushed, whereas Illustrator traces clean mathematical Bezier curves that stay razor-sharp at any scale. SpectraCraft brings that exact mathematical shift to recorded music and voice.",
            ))
            .child(help_section(
                "NEITHER PIXEL-SMUDGING NOISE REDUCTION NOR GENERATIVE AI",
                "Traditional spectrogram editors (such as spectral boxes and noise gates) erase unwanted noise by blurring or carving holes across frequency pixels, often leaving watery artifacts or visibly smudged patches. Generative AI tools do the opposite, inventing synthetic notes the musician never played. SpectraCraft uses zero generative AI and passes 0.0% raw noisy audio through to the output: Stage 1 peels every real harmonic vibration, pluck attack, and wooden resonance of your recording into exact mathematical Bezier curves, leaving unpitched microphone hiss behind.",
            ))
            .child(help_section(
                "PHYSICAL ACOUSTIC SOLIDIFICATION",
                "Once a performance lives as clean vector curves, SpectraCraft heals broken dropouts with physics-guided fourth-order curves, grades quiet sustain vs. sharp pluck transients in Blackmagic DaVinci Intermediate logarithmic dynamic space, and couples your strings to passive wooden concert-body resonators that obey real-world conservation of energy.",
            )),
        HelpAboutTab::SlidersAndTrashBin => div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(help_section(
                "WHY REAL-TIME SLIDERS RESPOND INSTANTLY WITH ZERO RE-RENDERING",
                "During import, SpectraCraft performs the heavy multi-exposure harmonic peeling once and caches separated pure-mono vector stems in memory (Dry Strings, Soft Persistence Halo, Pluck Transient Detail, Concert Wood & Sub-Octave Bloom, 3-D Mono Wooden Stage Depth, and Removed Air). Moving any slider mixes those pre-split physical layers in under a millisecond while updating the blue concert-bloom contour live on the waveform canvas.",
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
                "In pixel photo editors and traditional spectral repair tools, brushing over the same blemish five times blurs the already-blurred pixels from prior strokes until detail turns into muddy fog. SpectraCraft never re-filters prior strokes: every touch-up references the LOCKED original Stage-1 peeled vector anchors, stepping the clean anchor margin outward by 4 ms per pass and solving one crisp fourth-order Rosetta-Stone Bezier bridge. Every pass appears as a clean vector pin on the canvas and steps backward cleanly with Undo.",
            ))
            .child(help_section(
                "SHIFT + DRAG: NARROW SINGLE-THREAD HARMONIC ISOLATION",
                "Hold Shift while dragging vertically and horizontally on the canvas to draw a 2-D Harmonic Thread Box around just one or two string overtones. SpectraCraft applies your touch-up strictly inside that frequency corridor while every bass note, open string, and sample outside the crossfade stays bit-identical.",
            )),
        HelpAboutTab::ProLayersAndShortcuts => div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(help_section(
                "INSPECT VECTOR LAYERS & PRO ENGINEER DRAWER",
                "SpectraCraft keeps the default inspector uncluttered for fast creative decisions while tucking deep engineering controls inside Inspect Vector Layers & Pro Telemetry. Expand that drawer anytime to solo individual vector stems (Pluck, Strings, Wooden Body, Stage Depth, Removed Air), engage Rosetta-Stone upper-harmonic completion above damaged archival or phone frequency cutoffs, select among 204 peer-reviewed acoustic instrument priors, or inspect BS.1770-4 loudness and Hamiltonian passivity metrics.",
            ))
            .child(help_section(
                "KEYBOARD & POINTER SHORTCUTS",
                "Space: Play / Pause Transport  |  Drag Canvas: Select Time Span  |  Shift + Drag Canvas: 2-D Harmonic Thread Box  |  Click Percentage Badge on Slider: Reset Slider to Studio Default  |  Cmd/Ctrl + Z: 64-Step Non-Destructive Undo  |  Cmd/Ctrl + Shift + Z: Redo  |  F1: Open Help & About  |  Escape: Close Help Modal or Clear Selection.",
            )),
        HelpAboutTab::AboutSpectraCraft => div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(help_section(
                "SPECTRACRAFT — DETERMINISTIC ACOUSTIC VECTOR WORKSTATION",
                "Version: Workspace Cargo Package Release  |  License: SPDX-License-Identifier: LicenseRef-MITNC-1.0  |  Architecture: 100% Pure Safe Native Rust (#![forbid(unsafe_code)], 0 Python runtime files, 0 generative neural weights, 100% Pure 1-Channel Mono Core Vector Reconstruction with 0.0% raw noisy passthrough).",
            ))
            .child(help_section(
                "SCIENTIFIC & SUITE LINEAGE",
                "Combines Multi-Exposure Residual Gabor Peeling & Breiman Non-Negative Garrote Shrinkage, Tandem Monotone Cubic Bezier Note Strokes (craft-geom, craft-pathops, craft-ease), Rosetta-Stone Fourth-Order Screened Biharmonic Healing across 204 calibrated acoustic instrument priors, Blackmagic DaVinci Intermediate Logarithmic Dynamic Zone Grading, and Unconditionally Passive O(N + B) Sherman-Morrison Shared-Bridge Body Coupling. UI tokens and headless document/DSP primitives align with Storytold ArtCraft (9dc39b59) and Storytold Craft-Libs (96cf105d).",
            )),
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
                .w(px(760.0))
                .max_h(px(620.0))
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
                                .child("SPECTRACRAFT STUDIO GUIDE & ABOUT"),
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
