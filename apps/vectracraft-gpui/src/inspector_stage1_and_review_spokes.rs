// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Right-Hand GPUI Inspector Spoke Cards (`Stage 1 - Dry Regeneration` and
//! `Dry Listening Review (SC-GOV-04)`).
//!
//! Routes strictly through the central `crate::app` hub shell (`Law 10` Anti-Web Hub-and-Spoke
//! Topology: zero sideways spoke-to-spoke imports and bounded leaf-spoke length).

#![forbid(unsafe_code)]

use crate::app::{
    VectraCraftGpuiApp, inspector_action_btn as action_btn, inspector_section_card as section_card,
};
use crate::theme;
use gpui::{Context, div, prelude::*, px, rgb};
use vectracraft_mono::capture::DryReviewStatus;
use vectracraft_mono::reperform::{CharacterTarget, SourceAnalysisCapability, StraightenMode};
use vectracraft_mono::studio_catalog::SourceCategory;

pub(crate) fn render_stage1_card(
    app: &VectraCraftGpuiApp,
    source_cap: SourceAnalysisCapability,
    dry_sha_short: &str,
    evidence_sha_short: &str,
    cx: &mut Context<VectraCraftGpuiApp>,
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

pub(crate) fn render_review_card(
    app: &VectraCraftGpuiApp,
    dry_sha_short: &str,
    cx: &mut Context<VectraCraftGpuiApp>,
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
