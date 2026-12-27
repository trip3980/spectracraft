// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Right-hand Five-Stage Pipeline Inspector & Review Gate for the native GPUI desktop workstation.
//!
//! Renders the canonical SpectraCraft sequence without hiding stage semantics:
//!   Stage 1: Dry Regeneration (source profile + voicing)
//!   Render / Reconstruct Settings: Transactional `Preview` / `Apply` / `Cancel`, `Automatic Pitch Placement` (`A0`/`A1`),
//!       optional bounded interpretation controls, `Note Consistency` (`Off` default), deterministic seed, and `PresetFolder` presets
//!   Manual Note & Chord Refinement: Derived `DryRenderInstructions` with explicit MIDI/Hz targets, simultaneous chord editing, and note audition
//!   Review Gate: Five-criterion revision-bound dry listening checklist (`SC-GOV-04`)
//!   Stage 2: Surgical Region Editing (dry only, bit-identical outside region, region audition, actual-audio Undo/Redo)
//!   Stage 3: Optional Microphone (independent bypass + model + preamp drive)
//!   Stage 4: Optional Space / Room (independent bypass + room preset)
//!   Stage 5: Optional Plugin Slot (independent bypass + processor selection)
//!   Export & Preset: Explicit Dry vs Current Capture atomic WAV export + honest Settings Preset JSON

use crate::app::{
    SpectraCraftGpuiApp, render_export_card, render_hdr_solid_and_book_prior_card,
    render_measurement_card, render_stage345_card, render_tone_and_body_studio_card,
    render_vector_sonority_audit_card, render_vector_touchup_card,
};
use crate::theme;
use gpui::{
    Context, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, SharedString, div,
    prelude::*, px, rgb,
};
use spectracraft_mono::app_session::DisplayTake;
use spectracraft_mono::book_priors::SoloVectorStem;
use spectracraft_mono::capture::DryReviewStatus;
use spectracraft_mono::metrics::{ArtifactMeasurement, RenderedPitchObservation};
use spectracraft_mono::region_edit::RegionFixAction;
use spectracraft_mono::reperform::{
    CharacterTarget, NoteConsistencyTargetMode, PitchPlacementMode, SourceAnalysisCapability,
    StraightenMode, source_analysis_capability,
};
use spectracraft_mono::studio_catalog::SourceCategory;

pub(crate) fn section_card(title: &str, badge: Option<(&str, u32)>) -> gpui::Div {
    let mut header = div()
        .flex()
        .items_center()
        .justify_between()
        .mb(px(6.0))
        .child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme::ink())
                .child(title.to_owned()),
        );
    if let Some((label, color_hex)) = badge {
        header = header.child(
            div()
                .px(px(6.0))
                .py(px(1.0))
                .rounded(px(theme::RADIUS_PX))
                .bg(theme::bg())
                .border_1()
                .border_color(rgb(color_hex))
                .font_family("Geist Mono")
                .text_xs()
                .text_color(rgb(color_hex))
                .child(label.to_owned()),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .p(px(8.0))
        .rounded(px(theme::RADIUS_PX))
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .child(header)
}

pub(crate) fn action_btn(
    id: &'static str,
    label: impl Into<SharedString>,
    active: bool,
    disabled: bool,
    cx: &mut Context<SpectraCraftGpuiApp>,
    on_click: impl Fn(&mut SpectraCraftGpuiApp, &mut Context<SpectraCraftGpuiApp>) + 'static,
) -> impl IntoElement {
    let bg = if disabled {
        theme::bg()
    } else if active {
        theme::accent_wash()
    } else {
        theme::controls()
    };
    let fg = if disabled {
        theme::faint()
    } else if active {
        theme::accent_ink()
    } else {
        theme::ink()
    };
    let border = if active {
        theme::accent()
    } else {
        theme::line()
    };

    let mut el = div()
        .id(id)
        .px(px(8.0))
        .py(px(4.0))
        .rounded(px(theme::RADIUS_PX))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_xs()
        .text_color(fg)
        .child(label.into());
    if !disabled {
        el = el
            .cursor_pointer()
            .hover(|s| s.bg(theme::controls()).border_color(theme::accent()))
            .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)));
    }
    el
}

pub fn artcraft_slider_row(
    id_prefix: &'static str,
    label: &'static str,
    value_0_to_1: f64,
    default_0_to_1: f64,
    cx: &mut gpui::Context<SpectraCraftGpuiApp>,
    on_scrub: impl Fn(&mut SpectraCraftGpuiApp, f64, &mut gpui::Context<SpectraCraftGpuiApp>)
    + 'static
    + Clone,
) -> impl gpui::IntoElement {
    let clamped = if value_0_to_1.is_finite() {
        value_0_to_1.clamp(0.0, 1.0)
    } else {
        default_0_to_1
    };
    let pct_num = (clamped * 100.0).round() as usize;
    let on_reset = on_scrub.clone();

    div()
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
                        .text_size(px(theme::HUD_SIZE_PX))
                        .text_color(theme::ink())
                        .child(label),
                )
                .child(
                    div()
                        .id((id_prefix, 999_usize))
                        .cursor_pointer()
                        .px(px(5.0))
                        .py(px(1.0))
                        .rounded(px(theme::RADIUS_PX))
                        .bg(theme::controls())
                        .text_size(px(theme::HUD_SIZE_PX))
                        .text_color(theme::accent_ink())
                        .on_click(cx.listener(move |this, _ev, _win, cx| {
                            this.begin_realtime_slider_scrub(id_prefix);
                            on_reset(this, default_0_to_1, cx);
                            this.commit_realtime_slider_scrub(cx);
                        }))
                        .child(format!("{pct_num}%")),
                ),
        )
        .child({
            // 21 precision tactile segments (0%, 5%, 10%, ..., 100%) supporting both click-to-jump
            // and continuous drag-coalesced scrubbing across segments without raw pixel casts.
            let mut track = div()
                .h(px(22.0))
                .w_full()
                .flex()
                .items_center()
                .rounded(px(theme::RADIUS_PX))
                .bg(theme::controls())
                .border_1()
                .border_color(theme::line())
                .overflow_hidden();
            for step_idx in 0..=20_usize {
                let target_v = (step_idx as f64) * 0.05;
                let filled = target_v <= clamped + 0.001;
                let cb_down = on_scrub.clone();
                let cb_move = on_scrub.clone();
                track = track.child(
                    div()
                        .id((id_prefix, step_idx))
                        .flex_1()
                        .h_full()
                        .cursor_pointer()
                        .bg(if filled {
                            theme::accent()
                        } else {
                            theme::sunken()
                        })
                        .hover(|s| s.bg(theme::accent_400()))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _win, cx| {
                                this.begin_realtime_slider_scrub(id_prefix);
                                cb_down(this, target_v, cx);
                            }),
                        )
                        .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _win, cx| {
                            if this.active_slider_scrub == Some(id_prefix) {
                                cb_move(this, target_v, cx);
                            }
                        })),
                );
            }
            track
        })
}

pub fn artcraft_disclosure_section(
    id: &'static str,
    title: &'static str,
    is_open: bool,
    cx: &mut gpui::Context<SpectraCraftGpuiApp>,
    on_toggle: impl Fn(&mut SpectraCraftGpuiApp, &mut gpui::Context<SpectraCraftGpuiApp>) + 'static,
) -> gpui::Div {
    let glyph = if is_open { "▾" } else { "▸" };
    div()
        .w_full()
        .border_t_1()
        .border_color(theme::line())
        .child(
            div()
                .id(id)
                .h(px(theme::ROW_HEIGHT_PX))
                .px(px(10.0))
                .flex()
                .items_center()
                .justify_between()
                .cursor_pointer()
                .bg(theme::panel())
                .hover(|s| s.bg(theme::controls()))
                .on_click(cx.listener(move |this, _ev, _win, cx| {
                    on_toggle(this, cx);
                }))
                .child(
                    div()
                        .text_size(px(theme::HUD_SIZE_PX))
                        .text_color(theme::ink())
                        .child(format!("{glyph}  {title}")),
                ),
        )
}

fn render_stage1_card(
    app: &SpectraCraftGpuiApp,
    source_cap: SourceAnalysisCapability,
    dry_sha_short: &str,
    evidence_sha_short: &str,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let has_source = app.session.source.is_some();
    let has_dry = app.session.dry.is_some();
    let source_entry = app.session.current_source_entry();
    let source_name = source_entry.name.clone();
    let source_unsupported = source_cap == SourceAnalysisCapability::Unsupported;
    let source_cap_label = source_cap.ui_badge_label();
    let dry_badge = if source_unsupported {
        ("Unsupported", 0xef4444)
    } else if !has_dry {
        ("Pending", 0x9ca3af)
    } else if !app.session.dry_matches_current_config() {
        ("Dry Outdated", 0xf59e0b)
    } else if app.session.is_dry_excerpt_truncated() {
        ("Dry Excerpt", 0x378ef0)
    } else {
        ("Dry Ready", 0x34d399)
    };
    let source_category = source_entry.category;
    let source_family = source_entry.family.clone();

    section_card("Stage 1 - Dry Regeneration", Some(dry_badge))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .child(div().text_xs().text_color(rgb(0xa1a1ac)).child("Category:"))
                .child(
                    div()
                        .flex()
                        .gap(px(3.0))
                        .child(action_btn(
                            "cat-unknown",
                            "Unknown",
                            source_category == SourceCategory::Unknown,
                            false,
                            cx,
                            |this, cx| this.select_source_category(SourceCategory::Unknown, cx),
                        ))
                        .child(action_btn(
                            "cat-instr",
                            "Instrument",
                            source_category == SourceCategory::Instrument,
                            false,
                            cx,
                            |this, cx| this.select_source_category(SourceCategory::Instrument, cx),
                        ))
                        .child(action_btn(
                            "cat-human",
                            "Human",
                            source_category == SourceCategory::Human,
                            false,
                            cx,
                            |this, cx| this.select_source_category(SourceCategory::Human, cx),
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
                        .text_xs()
                        .text_color(rgb(0xa1a1ac))
                        .child(format!("Family: {source_family}")),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(3.0))
                        .child(action_btn("fam-prev", "<", false, false, cx, |this, cx| {
                            this.step_source_family(-1, cx);
                        }))
                        .child(action_btn("fam-next", ">", false, false, cx, |this, cx| {
                            this.step_source_family(1, cx);
                        })),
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
                        .text_xs()
                        .text_color(rgb(0xa1a1ac))
                        .child(format!("Source: {source_name}")),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(3.0))
                        .child(action_btn(
                            "src-fam-prev",
                            "<",
                            false,
                            false,
                            cx,
                            |this, cx| {
                                this.step_source_within_family(-1, cx);
                            },
                        ))
                        .child(action_btn(
                            "src-fam-next",
                            ">",
                            false,
                            false,
                            cx,
                            |this, cx| {
                                this.step_source_within_family(1, cx);
                            },
                        ))
                        .child(action_btn("src-prev", "All-", false, false, cx, |this, cx| {
                            this.step_source_index(-1, cx);
                        }))
                        .child(action_btn("src-next", "All+", false, false, cx, |this, cx| {
                            this.step_source_index(1, cx);
                        })),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(if source_unsupported {
                    theme::bad()
                } else {
                    theme::accent_ink()
                })
                .child(source_cap_label),
        )
        .when(source_unsupported, |el| {
            el.child(
                div()
                    .text_xs()
                    .text_color(theme::bad())
                    .child("Multi-source ensembles are outside single-source Stage 1 scope; select a solo source profile."),
            )
        })
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(action_btn(
                    "char-keep",
                    "Keep",
                    app.session.voicing.character_target == CharacterTarget::Keep,
                    false,
                    cx,
                    |this, cx| this.set_character_target(CharacterTarget::Keep, cx),
                ))
                .child(action_btn(
                    "char-natural",
                    "Natural",
                    app.session.voicing.character_target == CharacterTarget::Natural,
                    false,
                    cx,
                    |this, cx| this.set_character_target(CharacterTarget::Natural, cx),
                ))
                .child(action_btn(
                    "char-analog",
                    "Analog",
                    app.session.voicing.character_target == CharacterTarget::Analog,
                    false,
                    cx,
                    |this, cx| this.set_character_target(CharacterTarget::Analog, cx),
                ))
                .child(action_btn(
                    "char-digital",
                    "Digital",
                    app.session.voicing.character_target == CharacterTarget::Digital,
                    false,
                    cx,
                    |this, cx| this.set_character_target(CharacterTarget::Digital, cx),
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .child(div().text_xs().text_color(rgb(0xa1a1ac)).child(format!(
                    "Guidance: {:.0}% | Pitch: {}",
                    app.session.voicing.profile_guidance_strength * 100.0,
                    match app.session.voicing.straighten_mode {
                        StraightenMode::Off => "Off",
                        StraightenMode::Light => "Light",
                        StraightenMode::Moderate => "Moderate",
                    }
                )))
                .child(
                    div()
                        .flex()
                        .gap(px(3.0))
                        .child(action_btn("guide-dn", "G-", false, false, cx, |t, cx| {
                            t.step_profile_guidance(-0.1, cx);
                        }))
                        .child(action_btn("guide-up", "G+", false, false, cx, |t, cx| {
                            t.step_profile_guidance(0.1, cx);
                        }))
                        .child(action_btn(
                            "stab-cycle",
                            "Stabilize",
                            app.session.voicing.straighten_mode != StraightenMode::Off,
                            false,
                            cx,
                            |t, cx| t.cycle_straighten_mode(cx),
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
                        .flex()
                        .gap(px(4.0))
                        .child(action_btn(
                            "run-stage1",
                            if source_unsupported {
                                "Ensemble Unsupported"
                            } else {
                                "Regenerate Dry"
                            },
                            false,
                            !has_source || source_unsupported,
                            cx,
                            |this, cx| this.trigger_dry_regeneration(cx),
                        ))
                        .child(action_btn(
                            "run-stage1-fresh",
                            "Re-Analyze",
                            false,
                            !has_source || source_unsupported,
                            cx,
                            |this, cx| this.trigger_dry_regeneration_force_reanalyze(cx),
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0xa1a1ac))
                        .child(format!(
                            "Dry {dry_sha_short} · Ev {evidence_sha_short}{}",
                            match app.last_dry_evidence_reused {
                                Some(true) => " (reused)",
                                Some(false) => " (fresh)",
                                None => "",
                            }
                        )),
                ),
        )
}

fn render_reconstruct_settings_card(
    app: &SpectraCraftGpuiApp,
    source_cap: SourceAnalysisCapability,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let has_source = app.session.source.is_some();
    let source_unsupported = source_cap == SourceAnalysisCapability::Unsupported;
    let draft = &app.session.reconstruct_draft_voicing;
    let draft_seed = app.session.reconstruct_draft_seed;
    let has_preview = app.session.candidate_preview.is_some();
    let pending_changes = app.session.has_pending_reconstruct_changes();
    let is_a1 = draft.pitch_placement_mode == PitchPlacementMode::On;
    let is_consistency = draft.pitch_interpretation.note_consistency_enabled;

    let badge = if has_preview {
        ("Preview Ready", 0xa78bfa)
    } else if pending_changes {
        ("Draft Modified", 0xf59e0b)
    } else if app.session.voicing.pitch_placement_mode == PitchPlacementMode::On {
        ("Committed A1", 0x34d399)
    } else {
        ("Committed A0", 0x9ca3af)
    };

    let preset_name = app
        .current_reconstruct_preset_name()
        .unwrap_or("Built-in Default");
    let preview_sha_note = app
        .session
        .candidate_preview
        .as_ref()
        .map(|p| {
            format!(
                "Preview SHA {} (uncommitted — Dry untouched)",
                p.artifact.sha256.chars().take(10).collect::<String>()
            )
        })
        .unwrap_or_else(|| {
            format!(
                "Committed: {} | Seed {}",
                match app.session.voicing.pitch_placement_mode {
                    PitchPlacementMode::Off => "A0 Acoustic",
                    PitchPlacementMode::On => "A1 Context",
                },
                app.session.committed_seed()
            )
        });

    section_card("Render / Reconstruct Settings", Some(badge))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0xa1a1ac))
                        .child("Auto Pitch Placement:"),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(3.0))
                        .child(action_btn(
                            "recon-a0",
                            "OFF (A0)",
                            !is_a1,
                            false,
                            cx,
                            |t, cx| {
                                t.set_draft_pitch_placement(PitchPlacementMode::Off, cx);
                            },
                        ))
                        .child(action_btn(
                            "recon-a1",
                            "ON (A1)",
                            is_a1,
                            false,
                            cx,
                            |t, cx| {
                                t.set_draft_pitch_placement(PitchPlacementMode::On, cx);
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
                .child(div().text_xs().text_color(rgb(0xa1a1ac)).child(format!(
                    "A1 Bounds: Conf {:.2} | Max {:.0}c | Bend {:.0}c",
                    draft.pitch_interpretation.min_placement_confidence,
                    draft.pitch_interpretation.max_placement_pull_cents,
                    draft.pitch_interpretation.preserve_bend_slide_threshold_cents,
                )))
                .child(
                    div()
                        .flex()
                        .gap(px(2.0))
                        .child(action_btn(
                            "recon-conf-dn",
                            "Cf-",
                            false,
                            !is_a1,
                            cx,
                            |t, cx| t.step_draft_placement_confidence(-0.05, cx),
                        ))
                        .child(action_btn(
                            "recon-conf-up",
                            "Cf+",
                            false,
                            !is_a1,
                            cx,
                            |t, cx| t.step_draft_placement_confidence(0.05, cx),
                        ))
                        .child(action_btn(
                            "recon-pullmax-dn",
                            "Mx-",
                            false,
                            !is_a1,
                            cx,
                            |t, cx| t.step_draft_placement_max_cents(-5.0, cx),
                        ))
                        .child(action_btn(
                            "recon-pullmax-up",
                            "Mx+",
                            false,
                            !is_a1,
                            cx,
                            |t, cx| t.step_draft_placement_max_cents(5.0, cx),
                        ))
                        .child(action_btn(
                            "recon-bendkeep-dn",
                            "Bd-",
                            false,
                            !is_a1,
                            cx,
                            |t, cx| t.step_draft_placement_preserve_bend_cents(-15.0, cx),
                        ))
                        .child(action_btn(
                            "recon-bendkeep-up",
                            "Bd+",
                            false,
                            !is_a1,
                            cx,
                            |t, cx| t.step_draft_placement_preserve_bend_cents(15.0, cx),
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
                        .text_xs()
                        .text_color(rgb(0xa1a1ac))
                        .child(format!(
                            "Consistency ({:.0}% {}, A4={:.0}Hz, ≤{:.0}c, db {:.0}c):",
                            draft.pitch_interpretation.note_consistency_strength * 100.0,
                            draft.pitch_interpretation.note_consistency_mode.short_label(),
                            draft.pitch_interpretation.reference_a4_hz,
                            draft.pitch_interpretation.note_consistency_max_cents,
                            draft.pitch_interpretation.note_consistency_deadband_cents,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(2.0))
                        .child(action_btn(
                            "recon-consist-off",
                            "OFF",
                            !is_consistency,
                            false,
                            cx,
                            |t, cx| t.set_draft_note_consistency(false, cx),
                        ))
                        .child(action_btn(
                            "recon-consist-on",
                            "ON",
                            is_consistency,
                            false,
                            cx,
                            |t, cx| t.set_draft_note_consistency(true, cx),
                        ))
                        .child(action_btn(
                            "recon-consist-mode",
                            draft.pitch_interpretation.note_consistency_mode.short_label(),
                            is_consistency,
                            !is_consistency,
                            cx,
                            |t, cx| t.cycle_draft_consistency_mode(cx),
                        ))
                        .child(action_btn(
                            "recon-consist-dn",
                            "Amt-",
                            false,
                            !is_consistency,
                            cx,
                            |t, cx| t.step_draft_consistency_strength(-0.10, cx),
                        ))
                        .child(action_btn(
                            "recon-consist-up",
                            "Amt+",
                            false,
                            !is_consistency,
                            cx,
                            |t, cx| t.step_draft_consistency_strength(0.10, cx),
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .child(div().text_xs().text_color(rgb(0xa1a1ac)).child({
                    const PC_NAMES: [&str; 12] = [
                        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
                    ];
                    let root_name =
                        PC_NAMES[(draft.pitch_interpretation.manual_scale_root_pc % 12) as usize];
                    app.session
                        .performance
                        .as_ref()
                        .map(|perf| {
                            let d = perf.evaluate_pitch_interpretation(
                                draft,
                                app.session.render_instructions.as_deref(),
                            );
                            let sug = d
                                .suggested_scale_root_pc
                                .map(|r| format!(" · Sug {} Maj", PC_NAMES[(r % 12) as usize]))
                                .unwrap_or_default();
                            let skipped = d.skipped_uncertain_count
                                + d.skipped_bend_count
                                + d.skipped_manual_override_count
                                + d.skipped_deadband_count;
                            format!(
                                "Seed {draft_seed} · Scale {root_name}{sug} · A1:{} Cons:{} Skip:{skipped}",
                                d.placed_note_count, d.consistency_adjusted_count
                            )
                        })
                        .unwrap_or_else(|| {
                            format!("Seed {draft_seed} · Scale Root {root_name} (Maj)")
                        })
                }))
                .child(
                    div()
                        .flex()
                        .gap(px(2.0))
                        .child(action_btn(
                            "recon-a4-dn",
                            "A4-",
                            false,
                            false,
                            cx,
                            |t, cx| t.step_draft_reference_a4_hz(-1.0, cx),
                        ))
                        .child(action_btn(
                            "recon-a4-up",
                            "A4+",
                            false,
                            false,
                            cx,
                            |t, cx| t.step_draft_reference_a4_hz(1.0, cx),
                        ))
                        .child(action_btn(
                            "recon-root-step",
                            "Root+",
                            draft.pitch_interpretation.note_consistency_mode
                                == NoteConsistencyTargetMode::ManualScale,
                            !is_consistency,
                            cx,
                            |t, cx| t.step_draft_manual_scale_root(1, cx),
                        ))
                        .child(action_btn(
                            "recon-seed-dn",
                            "Sd-",
                            false,
                            false,
                            cx,
                            |t, cx| t.step_reconstruct_seed(-1, cx),
                        ))
                        .child(action_btn(
                            "recon-seed-up",
                            "Sd+",
                            false,
                            false,
                            cx,
                            |t, cx| t.step_reconstruct_seed(1, cx),
                        )),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(0x888a98))
                .child(if is_a1 || is_consistency {
                    "Effect: derives non-destructive pitch interpretation from immutable cues; preserves vibrato, bends/slides, uncertain frames & manual targets (~same CPU cost)."
                } else {
                    "Effect: A0 context-neutral faithful physical synthesis from immutable cues; zero pitch-neighbor or scale pull; zero original-PCM blend."
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0xa1a1ac))
                        .child(format!("PresetFolder: {preset_name}")),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(3.0))
                        .child(action_btn(
                            "recon-preset-prev",
                            "<",
                            false,
                            app.saved_reconstruct_presets.len() <= 1,
                            cx,
                            |t, cx| t.cycle_reconstruct_preset(-1, cx),
                        ))
                        .child(action_btn(
                            "recon-preset-next",
                            ">",
                            false,
                            app.saved_reconstruct_presets.len() <= 1,
                            cx,
                            |t, cx| t.cycle_reconstruct_preset(1, cx),
                        ))
                        .child(action_btn(
                            "recon-preset-save",
                            "Save",
                            false,
                            false,
                            cx,
                            |t, cx| t.save_current_reconstruct_preset(cx),
                        ))
                        .child(action_btn(
                            "recon-preset-load",
                            "Load",
                            false,
                            app.saved_reconstruct_presets.is_empty(),
                            cx,
                            |t, cx| t.load_selected_reconstruct_preset(cx),
                        ))
                        .child(action_btn(
                            "recon-preset-del",
                            "Del",
                            false,
                            app.saved_reconstruct_presets.is_empty(),
                            cx,
                            |t, cx| t.delete_selected_reconstruct_preset(cx),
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
                        .flex()
                        .gap(px(4.0))
                        .child(action_btn(
                            "recon-preview",
                            "Preview",
                            app.session.display.take == DisplayTake::CandidatePreview,
                            !has_source || source_unsupported,
                            cx,
                            |t, cx| t.trigger_candidate_preview(cx),
                        ))
                        .child(action_btn(
                            "recon-apply",
                            "Apply",
                            false,
                            !has_source
                                || source_unsupported
                                || (!pending_changes && !has_preview && app.session.dry.is_some()),
                            cx,
                            |t, cx| t.apply_candidate_preview_action(cx),
                        ))
                        .child(action_btn(
                            "recon-cancel",
                            "Cancel",
                            false,
                            !pending_changes && !has_preview,
                            cx,
                            |t, cx| t.cancel_candidate_preview_action(cx),
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x9b9ca9))
                        .child(preview_sha_note),
                ),
        )
}

/// Format the 6-stage pitch lineage line (`Priority 11`) distinguishing measured evidence,
/// neutral (`A0`) interpretation, contextual (`A1`/consistency) selection, manual patch target,
/// requested synthesis frequency (`Req`), and revision-bound rendered waveform pitch (`Rendered pitch`).
pub fn format_note_pitch_lineage(
    note: &spectracraft_mono::reperform::NoteSummaryReport,
    reference_a4_hz: f64,
    rendered_take_sha256: Option<&str>,
    rendered_take_offset_s: f64,
    rendered_measurement: Option<&ArtifactMeasurement>,
) -> String {
    let meas_hz = note.median_hz;
    let neutral_hz = note.neutral_interpreted_hz();
    let ctx_hz = note.contextual_selected_hz();
    let target_label = note.manual_target_label();
    let req_hz = note.effective_requested_hz(reference_a4_hz);
    let chord_size = note.chord_member_indices.len();
    let chord_label = if chord_size > 1 {
        format!("Chord ({chord_size})")
    } else {
        "Solo".to_owned()
    };
    let rendered_obs = if note.muted {
        RenderedPitchObservation::Muted
    } else if let (Some(expected_sha), Some(m)) = (rendered_take_sha256, rendered_measurement)
        && m.artifact_sha256 == expected_sha
    {
        let start_s = (note.start - rendered_take_offset_s).max(0.0);
        let end_s = (note.end - rendered_take_offset_s).max(0.0);
        m.resolve_rendered_note_pitch(start_s, end_s, chord_size > 1, note.muted)
    } else {
        RenderedPitchObservation::NotMeasured
    };
    format!(
        "Lineage: Meas {meas_hz:.1}Hz → Neutral {neutral_hz:.1}Hz → Ctx {ctx_hz:.1}Hz ({:+.1}c) → Man {target_label} → Req {req_hz:.1}Hz → Rendered pitch: {} · {chord_label}",
        note.auto_placement_cents,
        rendered_obs.display_text()
    )
}

fn render_note_refinement_card(
    app: &SpectraCraftGpuiApp,
    source_cap: SourceAnalysisCapability,
    evidence_sha_short: &str,
    rendered_measurement: Option<&ArtifactMeasurement>,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let has_dry = app.session.dry.is_some();
    let has_source = app.session.source.is_some();
    let has_preview = app.session.candidate_preview.is_some();
    let refined_notes = app.session.active_refinement_count();
    let instr_sha_text = app
        .session
        .render_instructions_sha256_short()
        .unwrap_or_else(|| "none (pure Stage 1)".to_owned());
    let refine_badge_label = if refined_notes > 0 {
        format!("Refined ({refined_notes})")
    } else {
        "Pure Stage 1".to_owned()
    };
    let refine_badge_color = if refined_notes > 0 {
        0x7cc4fa
    } else {
        0x9ca3af
    };
    let active_notes = app.session.active_note_summaries();
    let note_count = active_notes.len();
    let selected_note = active_notes
        .iter()
        .find(|n| n.index == app.session.selected_note_idx)
        .cloned()
        .or_else(|| active_notes.first().cloned());
    let can_refine_note = has_dry && selected_note.is_some();
    let selected_note_muted = selected_note.as_ref().is_some_and(|n| n.muted);
    let chord_size = selected_note
        .as_ref()
        .map(|n| n.chord_member_indices.len())
        .unwrap_or(0);
    let can_edit_chord = can_refine_note && chord_size > 1;
    let has_explicit_target = selected_note
        .as_ref()
        .is_some_and(|n| n.target_midi.is_some() || n.target_hz.is_some());

    let note_header_text = if let Some(n) = &selected_note {
        format!(
            "Note {}/{} ({:.1} Hz, {:.2}-{:.2}s | {:+.0}c | C:{:.0}% | D:{:.2}x{})",
            n.index + 1,
            note_count,
            n.median_hz,
            n.start,
            n.end,
            n.pitch_offset_cents,
            n.pitch_center_blend * 100.0,
            n.damping_scale,
            if n.muted {
                " | MUTED"
            } else if !n.re_picks.is_empty() {
                " | +repick"
            } else {
                ""
            }
        )
    } else if has_dry {
        "No discrete pitched note cues in active dry take.".to_owned()
    } else {
        "Regenerate Stage 1 dry audio to inspect & refine notes.".to_owned()
    };

    let (rendered_sha, rendered_offset_s): (Option<&str>, f64) = if app.session.display.take
        == DisplayTake::CandidatePreview
        && let Some(cand) = &app.session.candidate_preview
    {
        (
            Some(cand.artifact.sha256.as_str()),
            cand.excerpt_span[0] as f64 / f64::from(cand.artifact.sample_rate.max(1)),
        )
    } else if let Some(dry) = &app.session.dry {
        (Some(dry.sha256.as_str()), 0.0)
    } else {
        (None, 0.0)
    };

    let target_and_chord_line = if let Some(n) = &selected_note {
        format_note_pitch_lineage(
            n,
            app.session.voicing.pitch_interpretation.reference_a4_hz,
            rendered_sha,
            rendered_offset_s,
            rendered_measurement,
        )
    } else {
        "Explicit MIDI/Hz targets, pitch lineage & simultaneous chord tools idle.".to_owned()
    };

    section_card(
        "Manual Note & Chord Refinement (Derived)",
        Some((&refine_badge_label, refine_badge_color)),
    )
    .child(div().text_xs().text_color(rgb(0xa1a1ac)).child(format!(
        "Ev {evidence_sha_short} (immutable) · Instr {instr_sha_text}"
    )))
    .child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(3.0))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(0xd4d4dc))
                    .child(note_header_text),
            )
            .child(
                div()
                    .flex()
                    .gap(px(3.0))
                    .child(action_btn(
                        "note-prev",
                        "<",
                        false,
                        note_count <= 1,
                        cx,
                        |t, cx| t.step_selected_note(-1, cx),
                    ))
                    .child(action_btn(
                        "note-next",
                        ">",
                        false,
                        note_count <= 1,
                        cx,
                        |t, cx| t.step_selected_note(1, cx),
                    ))
                    .child(action_btn(
                        "note-sel-region",
                        "Region",
                        false,
                        !can_refine_note,
                        cx,
                        |t, cx| t.select_note_region(cx),
                    )),
            ),
    )
    .child(
        div()
            .text_xs()
            .text_color(rgb(0x8dbef7))
            .child(target_and_chord_line),
    )
    .child(
        div()
            .flex()
            .flex_wrap()
            .gap(px(3.0))
            .child(action_btn(
                "note-cents-m100",
                "-100c",
                false,
                !can_refine_note,
                cx,
                |t, cx| t.adjust_selected_note_pitch_cents(-100.0, cx),
            ))
            .child(action_btn(
                "note-cents-m10",
                "-10c",
                false,
                !can_refine_note,
                cx,
                |t, cx| t.adjust_selected_note_pitch_cents(-10.0, cx),
            ))
            .child(action_btn(
                "note-cents-p10",
                "+10c",
                false,
                !can_refine_note,
                cx,
                |t, cx| t.adjust_selected_note_pitch_cents(10.0, cx),
            ))
            .child(action_btn(
                "note-cents-p100",
                "+100c",
                false,
                !can_refine_note,
                cx,
                |t, cx| t.adjust_selected_note_pitch_cents(100.0, cx),
            ))
            .child(action_btn(
                "note-pull-dn",
                "Pull-",
                false,
                !can_refine_note,
                cx,
                |t, cx| t.step_selected_note_center_blend(-0.20, cx),
            ))
            .child(action_btn(
                "note-pull-up",
                "Pull+",
                false,
                !can_refine_note,
                cx,
                |t, cx| t.step_selected_note_center_blend(0.20, cx),
            )),
    )
    .child(
        div()
            .flex()
            .flex_wrap()
            .gap(px(3.0))
            .child(action_btn(
                "note-snap-midi",
                "Snap MIDI",
                selected_note
                    .as_ref()
                    .is_some_and(|n| n.target_midi.is_some()),
                !can_refine_note,
                cx,
                |t, cx| t.snap_selected_note_to_nearest_midi(cx),
            ))
            .child(action_btn(
                "note-midi-m1",
                "MIDI-1",
                false,
                !can_refine_note,
                cx,
                |t, cx| t.step_selected_note_target_midi(-1, cx),
            ))
            .child(action_btn(
                "note-midi-p1",
                "MIDI+1",
                false,
                !can_refine_note,
                cx,
                |t, cx| t.step_selected_note_target_midi(1, cx),
            ))
            .child(action_btn(
                "note-hz-m5",
                "Hz-5",
                false,
                !can_refine_note,
                cx,
                |t, cx| t.step_selected_note_target_hz(-5.0, cx),
            ))
            .child(action_btn(
                "note-hz-p5",
                "Hz+5",
                false,
                !can_refine_note,
                cx,
                |t, cx| t.step_selected_note_target_hz(5.0, cx),
            ))
            .child(action_btn(
                "note-target-clear",
                "Clr Tgt",
                false,
                !can_refine_note || !has_explicit_target,
                cx,
                |t, cx| t.clear_selected_note_pitch_target(cx),
            )),
    )
    .child(
        div()
            .flex()
            .flex_wrap()
            .gap(px(3.0))
            .child(action_btn(
                "chord-cents-m10",
                "Chord-10c",
                false,
                !can_edit_chord,
                cx,
                |t, cx| t.adjust_selected_chord_cents(-10.0, cx),
            ))
            .child(action_btn(
                "chord-cents-p10",
                "Chord+10c",
                false,
                !can_edit_chord,
                cx,
                |t, cx| t.adjust_selected_chord_cents(10.0, cx),
            ))
            .child(action_btn(
                "chord-snap-midi",
                "Chord Snap",
                false,
                !can_edit_chord,
                cx,
                |t, cx| t.snap_selected_chord_midi(cx),
            ))
            .child(action_btn(
                "chord-lvl-dn",
                "Chord Lvl-",
                false,
                !can_edit_chord,
                cx,
                |t, cx| t.scale_selected_chord_level(0.85, cx),
            ))
            .child(action_btn(
                "chord-lvl-up",
                "Chord Lvl+",
                false,
                !can_edit_chord,
                cx,
                |t, cx| t.scale_selected_chord_level(1.15, cx),
            )),
    )
    .child(
        div()
            .flex()
            .flex_wrap()
            .gap(px(3.0))
            .child(action_btn(
                "note-lvl-dn",
                "Lvl-",
                false,
                !can_refine_note,
                cx,
                |t, cx| t.scale_selected_note_level(0.85, cx),
            ))
            .child(action_btn(
                "note-lvl-up",
                "Lvl+",
                false,
                !can_refine_note,
                cx,
                |t, cx| t.scale_selected_note_level(1.15, cx),
            ))
            .child(action_btn(
                "note-ring-up",
                "Ring+",
                false,
                !can_refine_note,
                cx,
                |t, cx| t.scale_selected_note_damping(0.80, cx),
            ))
            .child(action_btn(
                "note-damp-up",
                "Damp+",
                false,
                !can_refine_note,
                cx,
                |t, cx| t.scale_selected_note_damping(1.25, cx),
            ))
            .child(action_btn(
                "note-repick",
                "Re-Pick",
                false,
                !can_refine_note || !source_cap.supports_note_repick(),
                cx,
                |t, cx| t.toggle_selected_note_repick(cx),
            ))
            .child(action_btn(
                "note-mute",
                if selected_note_muted {
                    "Unmute"
                } else {
                    "Mute"
                },
                selected_note_muted,
                !can_refine_note,
                cx,
                |t, cx| t.toggle_selected_note_mute(cx),
            )),
    )
    .child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .gap(px(3.0))
                    .child(action_btn(
                        "note-aud-orig",
                        "Aud Orig",
                        false,
                        !has_source || selected_note.is_none(),
                        cx,
                        |t, cx| t.audition_selected_note_on(DisplayTake::Original, cx),
                    ))
                    .child(action_btn(
                        "note-aud-dry",
                        "Aud Dry",
                        false,
                        !has_dry || selected_note.is_none(),
                        cx,
                        |t, cx| t.audition_selected_note_on(DisplayTake::Dry, cx),
                    ))
                    .child(action_btn(
                        "note-aud-prev",
                        "Aud Prev",
                        false,
                        !has_preview || selected_note.is_none(),
                        cx,
                        |t, cx| t.audition_selected_note_on(DisplayTake::CandidatePreview, cx),
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(px(3.0))
                    .child(action_btn(
                        "note-reset-one",
                        "Reset Note",
                        false,
                        !can_refine_note || refined_notes == 0,
                        cx,
                        |t, cx| t.reset_selected_note_refinement(cx),
                    ))
                    .child(action_btn(
                        "note-reset-all",
                        "Reset All",
                        false,
                        !has_dry || refined_notes == 0,
                        cx,
                        |t, cx| t.reset_all_note_refinements(cx),
                    )),
            ),
    )
}

fn render_review_card(
    app: &SpectraCraftGpuiApp,
    dry_sha_short: &str,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let has_dry = app.session.dry.is_some();
    let review_status = app.session.dry_review_status();
    let checklist = app.session.dry_review.checklist;
    let review_badge = if review_status == DryReviewStatus::ApprovedByHuman {
        ("Candidate Reviewed", 0x34d399)
    } else {
        ("Not Reviewed", 0xf59e0b)
    };
    section_card("Dry Listening Review (SC-GOV-04)", Some(review_badge))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(action_btn(
                    "chk-rhythm",
                    if checklist.rhythm {
                        "[x] Rhythm"
                    } else {
                        "[ ] Rhythm"
                    },
                    checklist.rhythm,
                    !has_dry,
                    cx,
                    |this, cx| this.toggle_checklist_item(0, cx),
                ))
                .child(action_btn(
                    "chk-phrasing",
                    if checklist.phrasing {
                        "[x] Phrasing"
                    } else {
                        "[ ] Phrasing"
                    },
                    checklist.phrasing,
                    !has_dry,
                    cx,
                    |this, cx| this.toggle_checklist_item(1, cx),
                ))
                .child(action_btn(
                    "chk-dynamics",
                    if checklist.dynamics {
                        "[x] Dynamics"
                    } else {
                        "[ ] Dynamics"
                    },
                    checklist.dynamics,
                    !has_dry,
                    cx,
                    |this, cx| this.toggle_checklist_item(2, cx),
                ))
                .child(action_btn(
                    "chk-sustain",
                    if checklist.sustain {
                        "[x] Sustain"
                    } else {
                        "[ ] Sustain"
                    },
                    checklist.sustain,
                    !has_dry,
                    cx,
                    |this, cx| this.toggle_checklist_item(3, cx),
                ))
                .child(action_btn(
                    "chk-artifact",
                    if checklist.artifact_free {
                        "[x] Artifact-Free"
                    } else {
                        "[ ] Artifact-Free"
                    },
                    checklist.artifact_free,
                    !has_dry,
                    cx,
                    |this, cx| this.toggle_checklist_item(4, cx),
                )),
        )
        .child(div().text_xs().text_color(rgb(0xa1a1ac)).child(format!(
            "{}/5 criteria bound to dry SHA {dry_sha_short}",
            checklist.passed_count()
        )))
}

fn render_stage2_card(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let has_dry = app.session.dry.is_some();
    let has_active = app.session.active_display_artifact().is_some();
    let sel_text = match app.session.selection {
        Some([a, b]) => format!("Region: {a:.3}s - {b:.3}s"),
        None => "Region: drag canvas or click Auto-Select".to_owned(),
    };
    let draft_action = app.session.region_edit_draft.action;
    section_card("Stage 2 - Surgical Edit (Dry Only)", None)
        .child(div().text_xs().text_color(rgb(0xa1a1ac)).child(sel_text))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(action_btn(
                    "act-stabilize",
                    "Stabilize",
                    draft_action == RegionFixAction::Stabilize,
                    !has_dry,
                    cx,
                    |this, cx| this.set_region_action(RegionFixAction::Stabilize, cx),
                ))
                .child(action_btn(
                    "act-smooth",
                    "Smooth",
                    draft_action == RegionFixAction::Smooth,
                    !has_dry,
                    cx,
                    |this, cx| this.set_region_action(RegionFixAction::Smooth, cx),
                ))
                .child(action_btn(
                    "act-straighten",
                    "Straighten",
                    draft_action == RegionFixAction::Straighten,
                    !has_dry,
                    cx,
                    |this, cx| this.set_region_action(RegionFixAction::Straighten, cx),
                ))
                .child(action_btn(
                    "act-noise",
                    "Reduce Noise",
                    draft_action == RegionFixAction::ReduceNoise,
                    !has_dry,
                    cx,
                    |this, cx| this.set_region_action(RegionFixAction::ReduceNoise, cx),
                ))
                .child(action_btn(
                    "act-note-only",
                    "Note Only",
                    draft_action == RegionFixAction::NoteOnly,
                    !has_dry,
                    cx,
                    |this, cx| this.set_region_action(RegionFixAction::NoteOnly, cx),
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(4.0))
                .child(action_btn(
                    "sel-middle",
                    "Select Mid 25%",
                    false,
                    !has_dry,
                    cx,
                    |this, cx| this.select_middle_quarter(cx),
                ))
                .child(action_btn(
                    "aud-region",
                    "Audition Region",
                    false,
                    !has_active || app.session.selection.is_none(),
                    cx,
                    |this, cx| this.audition_selected_region(cx),
                ))
                .child(action_btn(
                    "apply-stage2",
                    if app.session.display.take == DisplayTake::Dry {
                        "Apply Dry Edit"
                    } else {
                        "Switch to Dry to Edit"
                    },
                    false,
                    !has_dry
                        || app.session.selection.is_none()
                        || app.session.display.take != DisplayTake::Dry,
                    cx,
                    |this, cx| this.trigger_region_edit(cx),
                )),
        )
        .child(
            div()
                .flex()
                .gap(px(4.0))
                .child(action_btn(
                    "btn-undo",
                    format!("Undo ({})", app.session.history.past_len()),
                    false,
                    !app.session.history.can_undo(),
                    cx,
                    |this, cx| this.perform_undo(cx),
                ))
                .child(action_btn(
                    "btn-redo",
                    format!("Redo ({})", app.session.history.future_len()),
                    false,
                    !app.session.history.can_redo(),
                    cx,
                    |this, cx| this.perform_redo(cx),
                )),
        )
}

fn render_pro_vector_layers_card(
    app: &SpectraCraftGpuiApp,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> gpui::Div {
    let sliders = app.session.realtime_sliders();
    let active_stem = if sliders.solo_removed_air {
        SoloVectorStem::RemovedAir
    } else {
        sliders.pro_solo_stem
    };
    let stems = [
        ("stem-full", "Full Mix", SoloVectorStem::FullMix),
        ("stem-pluck", "Pluck", SoloVectorStem::PluckDetail),
        ("stem-strings", "Strings", SoloVectorStem::DryStrings),
        ("stem-wood", "Wooden Body", SoloVectorStem::WoodenBody),
        ("stem-stage", "Stage Depth", SoloVectorStem::StageDepth),
        ("stem-air", "Removed Air", SoloVectorStem::RemovedAir),
    ];

    let mut pills = div().flex().flex_wrap().gap(px(4.0));
    for (id, label, stem) in stems {
        pills = pills.child(action_btn(
            id,
            label,
            active_stem == stem,
            false,
            cx,
            move |this, cx| this.set_pro_solo_stem(stem, cx),
        ));
    }

    let mut card = section_card("Vector Stem Solo & HDR Solid Telemetry", None).child(pills);
    if let Some(telem) = app.session.last_hdr_solid_telemetry {
        card = card.child(
            div()
                .font_family("Geist Mono")
                .text_xs()
                .text_color(theme::ink())
                .child(format!(
                    "Shadow {} | Highlight {} | Healed {} | Trash {:+.1} dBFS | max dE {:.3e}",
                    telem.peeled_shadow_atoms,
                    telem.peeled_highlight_atoms,
                    telem.healed_upper_partials,
                    telem.trash_bin_rms_dbfs,
                    telem.max_passive_energy_delta
                )),
        );
    } else {
        card =
            card.child(div().text_xs().text_color(theme::muted()).child(
                "Stage-1 vector stems populate automatically when Dry reconstruction commits.",
            ));
    }
    card
}

pub fn render_inspector(
    app: &SpectraCraftGpuiApp,
    measurement: Option<&ArtifactMeasurement>,
    rendered_pitch_measurement: Option<&ArtifactMeasurement>,
    cx: &mut Context<SpectraCraftGpuiApp>,
) -> impl IntoElement {
    let tone_studio_card = render_tone_and_body_studio_card(app, cx);
    let touchup_card = render_vector_touchup_card(app, cx);
    let disclosure = artcraft_disclosure_section(
        "toggle-pro-layers",
        "INSPECT VECTOR LAYERS & PRO TELEMETRY",
        app.pro_vector_drawer_open,
        cx,
        |this, cx| {
            this.pro_vector_drawer_open = !this.pro_vector_drawer_open;
            cx.notify();
        },
    );

    let mut col = div()
        .id("inspector-scroll")
        .w(px(368.0))
        .h_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .p(px(8.0))
        .bg(theme::chrome())
        .border_l_1()
        .border_color(theme::line())
        .child(tone_studio_card)
        .child(touchup_card)
        .child(crate::app::render_phase4_inspector_cards(app, cx))
        .child(crate::app::render_right_volume_v_inspector_card(app, cx))
        .child(disclosure);

    if app.pro_vector_drawer_open {
        let source_entry = app.session.current_source_entry();
        let source_cap = source_analysis_capability(source_entry);
        let dry_sha_short = app
            .session
            .dry
            .as_ref()
            .map(|d| d.sha256.chars().take(12).collect::<String>())
            .unwrap_or_else(|| "none".to_owned());
        let evidence_sha_short = app
            .session
            .evidence_sha256
            .as_deref()
            .map(|s| s.chars().take(10).collect::<String>())
            .unwrap_or_else(|| "none".to_owned());
        let cap_sha_short = app
            .session
            .capture
            .as_ref()
            .map(|c| c.sha256.chars().take(12).collect::<String>())
            .unwrap_or_else(|| "none".to_owned());

        let pro_layers_card = render_pro_vector_layers_card(app, cx);
        let stage1 = render_stage1_card(app, source_cap, &dry_sha_short, &evidence_sha_short, cx);
        let reconstruct_card = render_reconstruct_settings_card(app, source_cap, cx);
        let refinement_card = render_note_refinement_card(
            app,
            source_cap,
            &evidence_sha_short,
            rendered_pitch_measurement,
            cx,
        );
        let review_card = render_review_card(app, &dry_sha_short, cx);
        let stage2 = render_stage2_card(app, cx);
        let hdr_solid_card = render_hdr_solid_and_book_prior_card(app, cx);
        let stage345 = render_stage345_card(app, &cap_sha_short, cx);
        let vector_card = render_vector_sonority_audit_card(app, cx);
        let measurement_card = render_measurement_card(app, measurement);
        let export_card = render_export_card(app, cx);

        col = col
            .child(pro_layers_card)
            .child(stage1)
            .child(reconstruct_card)
            .child(refinement_card)
            .child(review_card)
            .child(stage2)
            .child(hdr_solid_card)
            .child(stage345)
            .child(vector_card)
            .child(measurement_card)
            .child(export_card);
    }

    col
}
