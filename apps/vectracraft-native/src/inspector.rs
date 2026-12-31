// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Right-pane ArtCraft Inspector (`egui 0.36`) for `vectracraft-native`:
//! Stage 1 Dry Regeneration, Transactional Candidate Preview, Note & Chord Pitch Refinement,
//! 6-stage `format_note_pitch_lineage`, `SC-GOV-04` Human-Ear Review Checklist, and Pro Spokes.

#![forbid(unsafe_code)]

use crate::app::StudioPalette;
use crate::app::VectraCraftGpuiApp;
use crate::theme;
use egui::{RichText, Slider, Stroke, Ui};
use vectracraft_mono::app_session::ExportTarget;
use vectracraft_mono::metrics::{ArtifactMeasurement, RenderedPitchObservation};
use vectracraft_mono::reperform::{CharacterTarget, PitchPlacementMode};
use vectracraft_mono::studio_catalog::SourceCategory;

#[path = "inspector_pro_spokes.rs"]
mod inspector_pro_spokes;
pub(crate) use inspector_pro_spokes::{
    render_pro_tone_body_card, render_stage2_surgical_pins_card, render_stages3_to_5_room_rig_card,
};

/// Format the 6-stage pitch lineage line (`Priority 11`) distinguishing measured evidence,
/// neutral (`A0`) interpretation, contextual (`A1`/consistency) selection, manual patch target,
/// requested synthesis frequency (`Req`), and revision-bound rendered waveform pitch (`Rendered pitch`).
pub fn format_note_pitch_lineage(
    note: &vectracraft_mono::reperform::NoteSummaryReport,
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
        && note.start.is_finite()
        && note.end.is_finite()
        && rendered_take_offset_s.is_finite()
    {
        let a = (note.start - rendered_take_offset_s).max(0.0);
        let b = (note.end - rendered_take_offset_s).max(0.0);
        let (start_s, end_s) = (a.min(b), a.max(b));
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

/// Shared ArtCraft percentage slider row (`0%..100%`) with click-badge default reset.
pub fn artcraft_slider_row(
    ui: &mut Ui,
    palette: &StudioPalette,
    label: &str,
    value_0_to_1: &mut f64,
    default_0_to_1: f64,
) -> (bool, bool) {
    let mut changed = false;
    let mut drag_stopped = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.5).color(palette.ink));
        let mut pct = (*value_0_to_1 * 100.0).clamp(0.0, 100.0);
        let resp = ui.add(
            Slider::new(&mut pct, 0.0..=100.0)
                .suffix("%")
                .show_value(true),
        );
        if resp.changed() {
            *value_0_to_1 = (pct / 100.0).clamp(0.0, 1.0);
            changed = true;
            if !resp.dragged() {
                drag_stopped = true;
            }
        }
        if resp.drag_stopped() {
            drag_stopped = true;
        }
        if ui
            .small_button("Reset")
            .on_hover_text("Reset slider to studio default")
            .clicked()
        {
            *value_0_to_1 = default_0_to_1.clamp(0.0, 1.0);
            changed = true;
            drag_stopped = true;
        }
    });
    (changed, drag_stopped)
}

pub(crate) fn section_card(
    ui: &mut Ui,
    palette: &StudioPalette,
    heading: &str,
    add_contents: impl FnOnce(&mut Ui),
) {
    egui::Frame::new()
        .fill(palette.panel)
        .stroke(Stroke::new(1.0, palette.line))
        .corner_radius(theme::RADIUS)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.label(
                RichText::new(heading)
                    .size(theme::HUD_SIZE_PX)
                    .strong()
                    .color(palette.accent_ink),
            );
            ui.add_space(4.0);
            add_contents(ui);
        });
    ui.add_space(6.0);
}

pub(crate) fn render_stage1_instrument_card(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
    // 1. Stage 1 Physical Instrument & Dry Regeneration Card
    section_card(
        ui,
        palette,
        "STAGE 1 · VECTOR PEELING & INSTRUMENT SOURCE",
        |ui| {
            let has_src = app.session.source.is_some();
            let src_name = app
                .session
                .sources
                .get(app.session.selected_source_idx)
                .map(|s| s.name.as_str())
                .unwrap_or("Acoustic Guitar");
            ui.label(
                RichText::new(format!(
                    "Instrument Prior: {} (#{}/{})",
                    src_name,
                    app.session.selected_source_idx + 1,
                    app.session.sources.len()
                ))
                .size(11.5)
                .color(palette.ink),
            );
            ui.horizontal_wrapped(|ui| {
                for (cat, tag) in [
                    (SourceCategory::Instrument, "Instrument"),
                    (SourceCategory::Human, "Human Voice"),
                    (SourceCategory::Unknown, "All / Auto"),
                ] {
                    if ui.small_button(tag).clicked() {
                        app.select_source_category(cat);
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("◀ Prior").clicked() {
                    app.step_source_index(-1);
                }
                if ui.small_button("Prior ▶").clicked() {
                    app.step_source_index(1);
                }
                if ui.small_button("Family ▶").clicked() {
                    app.step_source_family(1);
                }
                if ui.small_button("Model ▶").clicked() {
                    app.step_source_within_family(1);
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (target, lbl) in [
                    (CharacterTarget::Keep, "Keep"),
                    (CharacterTarget::Natural, "Natural"),
                    (CharacterTarget::Analog, "Analog"),
                    (CharacterTarget::Digital, "Digital"),
                ] {
                    let sel = app.session.voicing.character_target == target;
                    if ui.selectable_label(sel, lbl).clicked() {
                        app.set_character_target(target);
                    }
                }
                if ui
                    .small_button(format!(
                        "Straighten: {:?}",
                        app.session.voicing.straighten_mode
                    ))
                    .clicked()
                {
                    app.cycle_straighten_mode();
                }
                if ui.small_button("Guidance -5%").clicked() {
                    app.step_profile_guidance(-0.05);
                }
                if ui.small_button("Guidance +5%").clicked() {
                    app.step_profile_guidance(0.05);
                }
            });
            ui.horizontal_wrapped(|ui| {
                let synth_btn = egui::Button::new(
                    RichText::new("Synthesize Stage 1 Vector Dry")
                        .strong()
                        .color(palette.on_accent),
                )
                .fill(if has_src {
                    palette.accent
                } else {
                    palette.controls
                });
                if ui.add_enabled(has_src, synth_btn).clicked() {
                    app.trigger_dry_regeneration();
                }
                if ui
                    .add_enabled(has_src, egui::Button::new("Force Re-Analyze"))
                    .clicked()
                {
                    app.trigger_dry_regeneration_force_reanalyze();
                }
            });

            // Transactional Candidate Preview & Reconstruct Draft
            ui.add_space(4.0);
            let draft_on = app.session.reconstruct_draft_voicing.pitch_placement_mode
                == PitchPlacementMode::On;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(draft_on, "Pitch Placement Draft")
                    .clicked()
                {
                    app.toggle_draft_pitch_placement();
                }
                let cons_on = app
                    .session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_enabled;
                if ui
                    .selectable_label(cons_on, "Chromatic Consistency")
                    .clicked()
                {
                    app.toggle_draft_note_consistency();
                }
                if ui.small_button("Consist Mode").clicked() {
                    app.cycle_draft_consistency_mode();
                }
                if ui.small_button("Strength +5%").clicked() {
                    app.step_draft_consistency_strength(0.05);
                }
                if ui.small_button("Conf +5%").clicked() {
                    app.step_draft_placement_confidence(0.05);
                }
                if ui.small_button("Pull +10c").clicked() {
                    app.step_draft_placement_max_cents(10.0);
                }
                if ui.small_button("Bend +10c").clicked() {
                    app.step_draft_placement_preserve_bend_cents(10.0);
                }
                if ui.small_button("A4 +1Hz").clicked() {
                    app.step_draft_reference_a4_hz(1.0);
                }
                if ui.small_button("Root +1").clicked() {
                    app.step_draft_manual_scale_root(1);
                }
                if ui.small_button("Seed +1").clicked() {
                    app.step_reconstruct_seed(1);
                }
                if ui.small_button("Preview Draft").clicked() {
                    app.trigger_candidate_preview();
                }
                let preset_lbl = app
                    .current_reconstruct_preset_name()
                    .unwrap_or("Default")
                    .to_owned();
                if ui.small_button(format!("Preset: {preset_lbl} ▶")).clicked() {
                    app.cycle_reconstruct_preset(1);
                }
                if ui.small_button("Load Preset").clicked() {
                    app.load_selected_reconstruct_preset();
                }
                if ui.small_button("Del Preset").clicked() {
                    app.delete_selected_reconstruct_preset();
                }
                if app.session.candidate_preview.is_some() {
                    if ui.small_button("Apply Preview").clicked() {
                        app.apply_candidate_preview_action();
                    }
                    if ui.small_button("Cancel Preview").clicked() {
                        app.cancel_candidate_preview_action();
                    }
                }
            });
        },
    );
}

pub(crate) fn render_note_chord_lineage_card(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
    rendered_pitch_measurement: Option<&ArtifactMeasurement>,
) {
    // 2. Selected Note & Chord Pitch Lineage Card
    section_card(ui, palette, "NOTE & CHORD VECTOR REFINEMENT", |ui| {
        let notes = app.session.active_note_summaries();
        if let Some(note) = notes
            .iter()
            .find(|n| n.index == app.session.selected_note_idx)
            .or_else(|| notes.first())
            .cloned()
        {
            let rendered_sha = app.session.dry.as_ref().map(|d| d.sha256.as_str());
            let lineage = format_note_pitch_lineage(
                &note,
                app.session.voicing.pitch_interpretation.reference_a4_hz,
                rendered_sha,
                0.0,
                rendered_pitch_measurement,
            );
            ui.label(
                RichText::new(format!(
                    "Note #{}/{} · {:.2}s..{:.2}s",
                    note.index + 1,
                    notes.len(),
                    note.start,
                    note.end
                ))
                .size(11.5)
                .strong()
                .color(palette.ink_strong),
            );
            ui.label(
                RichText::new(lineage)
                    .size(10.5)
                    .monospace()
                    .color(palette.muted),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("◀ Note").clicked() {
                    app.step_selected_note(-1);
                }
                if ui.small_button("Note ▶").clicked() {
                    app.step_selected_note(1);
                }
                if ui.small_button("Focus Span").clicked() {
                    app.select_note_region();
                }
                if ui.small_button("Snap 12-TET").clicked() {
                    app.snap_selected_note_to_nearest_midi();
                }
                if ui.small_button("-10c").clicked() {
                    app.adjust_selected_note_pitch_cents(-10.0);
                }
                if ui.small_button("+10c").clicked() {
                    app.adjust_selected_note_pitch_cents(10.0);
                }
                if ui
                    .small_button(if note.muted { "Unmute" } else { "Mute" })
                    .clicked()
                {
                    app.toggle_selected_note_mute();
                }
                if ui.small_button("MIDI +1").clicked() {
                    app.step_selected_note_target_midi(1);
                }
                if ui.small_button("Hz +2").clicked() {
                    app.step_selected_note_target_hz(2.0);
                }
                if ui.small_button("Clear Target").clicked() {
                    app.clear_selected_note_pitch_target();
                }
                if ui.small_button("Lvl +10%").clicked() {
                    app.scale_selected_note_level(1.10);
                }
                if ui.small_button("Blend +10%").clicked() {
                    app.step_selected_note_center_blend(0.10);
                }
                if ui.small_button("Damp x1.1").clicked() {
                    app.scale_selected_note_damping(1.10);
                }
                if ui.small_button("Repick").clicked() {
                    app.toggle_selected_note_repick();
                }
                if ui.small_button("Reset Note").clicked() {
                    app.reset_selected_note_refinement();
                }
            });
            if note.chord_member_indices.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("Snap Chord MIDI").clicked() {
                        app.snap_selected_chord_midi();
                    }
                    if ui.small_button("Chord -5c").clicked() {
                        app.adjust_selected_chord_cents(-5.0);
                    }
                    if ui.small_button("Chord +5c").clicked() {
                        app.adjust_selected_chord_cents(5.0);
                    }
                    if ui.small_button("Chord Lvl +5%").clicked() {
                        app.scale_selected_chord_level(1.05);
                    }
                });
            }
        } else {
            ui.label(
                RichText::new(
                    "Run Stage 1 Dry Regeneration to inspect per-note Bezier pitch lineage.",
                )
                .size(11.5)
                .color(palette.dim),
            );
        }
    });
}

pub(crate) fn render_sc_gov04_export_card(
    ui: &mut Ui,
    app: &mut VectraCraftGpuiApp,
    palette: &StudioPalette,
) {
    // 4. SC-GOV-04 Human-Ear Review Gate & Atomic WAV / Report / DAW Export
    section_card(ui, palette, "SC-GOV-04 EAR REVIEW & ATOMIC EXPORT", |ui| {
        let cl = app.session.dry_review.checklist;
        for (idx, checked, item_lbl) in [
            (
                0_usize,
                cl.rhythm,
                "1. Verified rhythm & onset transients by ear",
            ),
            (
                1_usize,
                cl.phrasing,
                "2. Verified phrasing & pitch contour fidelity",
            ),
            (
                2_usize,
                cl.dynamics,
                "3. Verified dynamic expression & balance",
            ),
            (
                3_usize,
                cl.sustain,
                "4. Verified natural sustain tail decay",
            ),
            (
                4_usize,
                cl.artifact_free,
                "5. Audited Solo Removed Air (artifact-free)",
            ),
        ] {
            let mut flag = checked;
            if ui.checkbox(&mut flag, item_lbl).clicked() {
                app.toggle_checklist_item(idx);
            }
        }
        let has_dry = app.session.dry.is_some();
        let has_cap = app.session.capture.is_some() && !app.session.capture_stale;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(has_dry, egui::Button::new("Export Dry WAV"))
                .clicked()
            {
                app.trigger_export_dialog(ExportTarget::Dry);
            }
            if ui
                .add_enabled(has_cap, egui::Button::new("Export Capture WAV"))
                .clicked()
            {
                app.trigger_export_dialog(ExportTarget::CurrentCapture);
            }
            if ui
                .add_enabled(has_dry, egui::Button::new("Blind PDF/MD Report"))
                .clicked()
            {
                app.trigger_export_report_dialog();
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button(format!("DAW: {}", app.daw_target.display_name()))
                .clicked()
            {
                app.cycle_daw_target();
            }
            if ui
                .small_button(format!("Depth: {:?}", app.daw_bit_depth))
                .clicked()
            {
                app.toggle_daw_bit_depth();
            }
            if ui
                .add_enabled(has_dry, egui::Button::new("Export DAW Stem Bundle"))
                .clicked()
            {
                app.trigger_export_daw_dialog();
            }
        });
    });
}
