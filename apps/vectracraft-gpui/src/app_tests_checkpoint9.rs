// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Headless GPUI workstation integration tests for explicit pitch targets, chord editing,
//! cascading menus, and Checkpoint 9 chromatic consistency (`VectraCraftGpuiApp`),
//! peeled from `app_tests.rs`.

#![forbid(unsafe_code)]

#[cfg(test)]
mod tests {
    use super::super::super::*;
    use gpui::{AppContext, TestAppContext};
    use std::f64::consts::TAU;
    use vectracraft_mono::app_jobs::{CancellationToken, JobOutcome, JobRequest, execute_job};
    use vectracraft_mono::app_session::{DisplayTake, load_validated_wav_artifact};
    use vectracraft_mono::reperform::{
        NoteConsistencyTargetMode, PitchInterpretationConfig, PitchPlacementMode,
    };

    #[gpui::test]
    fn gpui_priority6_explicit_targets_chord_editing_audition_and_cascading_menus(
        cx: &mut TestAppContext,
    ) {
        let dir = std::env::temp_dir().join(format!(
            "vectracraft-gpui-p6-chord-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let chord_wav = dir.join("dyad_chord.wav");
        let rate = 48_000_u32;
        // Synthesize a clean plucked dyad (220 Hz A3 + 330 Hz E4) followed by a solo note (293.66 Hz D4)
        let samples: Vec<f32> = (0..(rate as usize * 2))
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                if t < 1.0 {
                    let env = (t / 0.008).min(1.0) * (-2.2 * t).exp();
                    let a3 = (TAU * 220.0 * t).sin() + 0.35 * (TAU * 440.0 * t).sin();
                    let e4 = (TAU * 329.63 * t).sin() + 0.30 * (TAU * 659.26 * t).sin();
                    (0.32 * env * (a3 + e4)) as f32
                } else {
                    let u = t - 1.0;
                    let env = (u / 0.008).min(1.0) * (-2.5 * u).exp();
                    (0.45 * env * (TAU * 293.66 * u).sin()) as f32
                }
            })
            .collect();
        vectracraft_mono::write_wav(rate, &samples, &chord_wav).unwrap();

        let view = cx.new(VectraCraftGpuiApp::new);
        view.update(cx, |app, cx| {
            // Select plucked guitar profile so polyphonic chord note extraction is active
            let guitar_idx = app
                .session
                .sources
                .iter()
                .position(|s| {
                    s.id == "strings___plucked_&_fretted_electric_guitar__clean_1x12_open_back_combo_"
                })
                .unwrap();
            app.session.set_source_index(guitar_idx);

            let id = app.session.allocate_artifact_id();
            let (art, name) = load_validated_wav_artifact(&chord_wav, id).unwrap();
            app.session.load_source_artifact(chord_wav.clone(), name, art);

            let spec = app.session.begin_dry_request().unwrap();
            let JobOutcome::DryReady {
                guard,
                performance,
                render_instructions,
                samples,
            } = execute_job(JobRequest::DryRegen {
                spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady");
            };
            let dry0 = app
                .session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();
            let dry0_sha = dry0.sha256.clone();
            let ev_sha = app.session.evidence_sha256.clone().unwrap();

            // Select a chord note if multi-note dyad was detected, and test simultaneous chord patch
            let summaries = app.session.active_note_summaries();
            assert!(!summaries.is_empty());
            if let Some(chord_note) = summaries.iter().find(|n| n.chord_member_indices.len() > 1) {
                app.session.selected_note_idx = chord_note.index;
                let patches = app
                    .build_selected_chord_patches(|note, patch| {
                        let midi = (69.0 + 12.0 * (note.median_hz / 440.0).log2()).round() as u8;
                        patch.target_midi = Some(midi);
                    })
                    .expect("chord patches built");
                assert!(patches.len() >= 2);
                let cspec = app.session.begin_chord_patch_dry_request(patches).unwrap();
                let JobOutcome::DryReady {
                    guard: cg,
                    performance: cp,
                    render_instructions: cri,
                    samples: cs,
                } = execute_job(JobRequest::DryRegen {
                    spec: cspec,
                    cancel: CancellationToken::new(),
                })
                .unwrap()
                else {
                    panic!("expected DryReady after chord patch");
                };
                let dry_chord = app
                    .session
                    .publish_dry_result_with_instructions(&cg, cp, cri, cs)
                    .unwrap();
                assert_ne!(dry_chord.sha256, dry0_sha);
                assert_eq!(
                    app.session.evidence_sha256.as_deref(),
                    Some(ev_sha.as_str())
                );
            }

            // Explicit Hz target & Clear Target on selected note
            let (_, mut hz_patch) = app.current_selected_note_patch_base().unwrap();
            hz_patch.target_hz = Some(445.0);
            hz_patch.target_midi = None;
            let hspec = app.session.begin_note_patch_dry_request(hz_patch).unwrap();
            let JobOutcome::DryReady {
                guard: hg,
                performance: hp,
                render_instructions: hri,
                samples: hs,
            } = execute_job(JobRequest::DryRegen {
                spec: hspec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady after explicit target_hz");
            };
            let dry_hz = app
                .session
                .publish_dry_result_with_instructions(&hg, hp, hri, hs)
                .unwrap();
            assert_eq!(
                app.session
                    .selected_note_summary()
                    .and_then(|n| n.target_hz),
                Some(445.0)
            );
            assert_ne!(dry_hz.sha256, dry0_sha);

            // Note & Region audition preserve full-take transport cursor
            let dur = app.session.active_display_artifact().unwrap().duration_s();
            app.transport.seek(0.42, dur);
            app.audition_selected_note_on(DisplayTake::Original, cx);
            if app.transport.is_playing() {
                let _ = app.transport.stop();
            }
            assert!((app.transport.cursor_secs() - 0.42).abs() < 1e-6);
            assert!(app.transport.last_audition_request().is_some());

            app.session.selection = Some([0.20, 0.70]);
            app.audition_selected_region(cx);
            if app.transport.is_playing() {
                let _ = app.transport.stop();
            }
            assert!((app.transport.cursor_secs() - 0.42).abs() < 1e-6);
            let (_, req_span) = app.transport.last_audition_request().unwrap();
            assert!((req_span[0] - 0.20).abs() < 1e-6 && (req_span[1] - 0.70).abs() < 1e-6);

            // Cascading menus toggle and close cleanly
            app.toggle_menu(WorkspaceMenu::Reconstruct, cx);
            assert_eq!(app.open_menu, Some(WorkspaceMenu::Reconstruct));
            app.toggle_menu(WorkspaceMenu::NoteChord, cx);
            assert_eq!(app.open_menu, Some(WorkspaceMenu::NoteChord));
            app.close_menu(cx);
            assert!(app.open_menu.is_none());

            // Display-only color map, resolution, piano-roll overlay & 250 Hz low-freq zoom never touch evidence/audio hashes
            let dry_sha_now = app.session.dry.as_ref().unwrap().sha256.clone();
            let ev_sha_now = app.session.evidence_sha256.clone();
            let instr_sha_now = app.session.render_instructions_sha256_short();
            app.cycle_color_map(cx);
            app.cycle_spectrogram_resolution(cx);
            app.toggle_piano_roll_overlay(cx);
            for _ in 0..9 {
                app.cycle_display_max_hz(cx);
            }
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_sha_now);
            assert_eq!(app.session.evidence_sha256, ev_sha_now);
            assert_eq!(
                app.session.render_instructions_sha256_short(),
                instr_sha_now
            );

            // PresetFolder delete removes saved preset without mutating accepted audio
            app.delete_selected_reconstruct_preset(cx);
            assert!(app.saved_reconstruct_presets.is_empty());
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_sha_now);
        });

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gpui::test]
    fn gpui_checkpoint9_chromatic_consistency_and_initial_50pct_strength_reconciliation(
        cx: &mut gpui::TestAppContext,
    ) {
        let dir = std::env::temp_dir().join(format!(
            "vectracraft-gpui-c9-chrom-50pct-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let view = cx.new(|cx| VectraCraftGpuiApp::new_with_settings_dir(Some(dir.clone()), cx));
        view.update(cx, |app, cx| {
            // Serialized backward-compatible default starts OFF at 0.35 (35%), A0 default
            assert_eq!(
                app.session.reconstruct_draft_voicing.pitch_placement_mode,
                PitchPlacementMode::Off
            );
            assert!(
                !app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_enabled
            );
            assert!(
                (app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_strength
                    - 0.35)
                    .abs()
                    < 1e-6
            );

            // Interactive enablement initializes untouched 0.35 strength to spec 0.50 (50%)
            app.set_draft_note_consistency(true, cx);
            assert!(
                app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_enabled
            );
            assert!(
                (app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_strength
                    - PitchInterpretationConfig::INITIAL_SPEC_CONSISTENCY_STRENGTH)
                    .abs()
                    < 1e-6
            );

            // Cycling reaches Auto -> ManualScale -> Chromatic -> Auto cleanly
            assert_eq!(
                app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_mode,
                NoteConsistencyTargetMode::Auto
            );
            app.cycle_draft_consistency_mode(cx);
            assert_eq!(
                app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_mode,
                NoteConsistencyTargetMode::ManualScale
            );
            app.cycle_draft_consistency_mode(cx);
            assert_eq!(
                app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_mode,
                NoteConsistencyTargetMode::Chromatic
            );
            app.cycle_draft_consistency_mode(cx);
            assert_eq!(
                app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_mode,
                NoteConsistencyTargetMode::Auto
            );
            app.set_draft_consistency_mode(NoteConsistencyTargetMode::Chromatic, cx);
            assert_eq!(
                app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_mode
                    .short_label(),
                "Chrom"
            );

            // Priority 13: Stepping explicitly to 35% (0.35) and toggling OFF -> ON must preserve 35%!
            app.step_draft_consistency_strength(-0.15, cx);
            assert!(
                (app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_strength
                    - 0.35)
                    .abs()
                    < 1e-6
            );
            app.set_draft_note_consistency(false, cx);
            app.set_draft_note_consistency(true, cx);
            assert!(
                (app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_strength
                    - 0.35)
                    .abs()
                    < 1e-6,
                "explicit 35% consistency strength was overwritten on OFF->ON re-toggle"
            );
        });

        let _ = std::fs::remove_dir_all(&dir);
    }
}
