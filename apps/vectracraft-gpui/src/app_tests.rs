// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Headless GPUI workstation integration tests for `VectraCraftGpuiApp`.

#![forbid(unsafe_code)]

#[cfg(test)]
mod tests {
    use super::super::*;
    use gpui::{AppContext, TestAppContext};
    use std::f64::consts::TAU;
    use std::path::PathBuf;
    use std::time::Duration;
    use vectracraft_mono::app_jobs::{CancellationToken, JobOutcome, JobRequest, execute_job};
    use vectracraft_mono::app_session::{
        DisplayTake, ExportTarget, LoadedNativeProject, load_validated_wav_artifact,
    };
    use vectracraft_mono::pipeline::PluginId;
    use vectracraft_mono::region_edit::RegionFixAction;
    use vectracraft_mono::reperform::{
        NoteConsistencyTargetMode, NoteEditPatch, PitchInterpretationConfig, PitchPlacementMode,
    };
    use vectracraft_mono::studio_catalog::SourceCategory;
    use vectracraft_mono::visualization::FrequencyScale;
    use vectracraft_mono::{platform, qa, settings_store};

    fn temp_wav(tag: &str, freq_hz: f64) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vectracraft-gpui-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("test_take.wav");
        let rate = 48_000_u32;
        let samples: Vec<f32> = (0..(rate / 2))
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                let env = (t / 0.01).min(1.0) * (-2.0 * t).exp();
                (env * 0.5 * (TAU * freq_hz * t).sin()) as f32
            })
            .collect();
        vectracraft_mono::write_wav(rate, &samples, &path).unwrap();
        path
    }

    #[gpui::test]
    fn gpui_view_handles_stage_toggles_undo_redo_and_display_isolation(cx: &mut TestAppContext) {
        let wav = temp_wav("gpui_view", 220.0);
        let view = cx.new(VectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            let id = app.session.allocate_artifact_id();
            let (art, name) = load_validated_wav_artifact(&wav, id).unwrap();
            app.session.load_source_artifact(wav.clone(), name, art);

            // Deterministic synchronous Stage 1 dry execution via shared JobRequest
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
            let dry = app
                .session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();

            // Stage toggles mark capture stale & undo restores previous state cleanly
            app.toggle_mic_stage(cx);
            assert!(app.session.mic_enabled);
            app.step_preamp_drive(0.2, cx);
            assert!((app.session.preamp_drive - 0.2).abs() < 1e-6);

            // Display zoom/scale changes never alter dry SHA or session epoch
            let epoch = app.session.epoch();
            let dry_sha = dry.sha256.clone();
            app.zoom_timeline(0.5, cx);
            app.toggle_scale(cx);
            assert_eq!(app.session.epoch(), epoch);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_sha);

            // Undo & Redo work cleanly via GPUI handlers
            app.perform_undo(cx);
            assert!(app.session.preamp_drive.abs() < 1e-6);
            app.perform_redo(cx);
            assert!((app.session.preamp_drive - 0.2).abs() < 1e-6);
        });

        let _ = std::fs::remove_dir_all(wav.parent().unwrap());
    }

    #[gpui::test]
    fn gpui_end_to_end_reference_blind_report_and_daw_export(cx: &mut TestAppContext) {
        let out_dir = std::env::temp_dir().join(format!(
            "vectracraft-gpui-e2e-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&out_dir);
        let view = cx.new(VectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            app.load_builtin_reference(cx);
            assert!(app.session.source.is_some());

            // Stage 1 dry regeneration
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
            app.session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();

            // Export Blind Technical Report (PDF via craft-pdf) and Universal DAW bundle
            let report_pdf = out_dir.join("gpui_report.pdf");
            app.export_technical_report_to_path(&report_pdf, cx);
            assert!(
                app.error_banner.is_none(),
                "unexpected error: {:?}",
                app.error_banner
            );
            let pdf_bytes = std::fs::read(&report_pdf).expect("read exported GPUI PDF report");
            assert!(pdf_bytes.starts_with(b"%PDF-1.7\n"));

            let daw_dir = out_dir.join("daw_bundle");
            app.toggle_plugin_stage(cx);
            app.set_plugin_id(PluginId::PhaseLimiter, cx);
            app.step_plugin_amount(0.15, cx);
            app.step_plugin_ceiling_dbfs(-0.5, cx);
            app.export_daw_bundle_to_dir(&daw_dir, cx);
            assert!(
                app.error_banner.is_none(),
                "unexpected error: {:?}",
                app.error_banner
            );
            assert!(daw_dir.exists());

            // Verify live EngineStateSnapshot exported in the DAW bundle round-trips into DawPluginHost
            let state_bytes = std::fs::read(daw_dir.join("vectracraft-state.json"))
                .expect("read exported DAW engine state chunk");
            let mut plugin_host = vectracraft_mono::plugin_host::DawPluginHost::new(48_000, 512)
                .expect("init DAW plugin host");
            plugin_host
                .import_state_json(&state_bytes)
                .expect("import GPUI DAW bundle state into DawPluginHost");

            // Platform capability descriptor covers desktop GPUI + mobile Tauri matrix
            let caps = platform::current_capabilities();
            assert!(!caps.os.is_empty());
            assert_eq!(platform::supported_platform_matrix().len(), 5);
        });

        let _ = std::fs::remove_dir_all(&out_dir);
    }

    #[gpui::test]
    fn f09_f18_f20_stale_preset_rejected_scene_controls_and_producing_source_signature(
        cx: &mut TestAppContext,
    ) {
        let out_dir = std::env::temp_dir().join(format!(
            "vectracraft-gpui-f09-f18-f20-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&out_dir);
        let view = cx.new(VectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            app.load_builtin_reference(cx);

            // F18 + R21: Bypassed Stages 3/4 keep post_dry_config_digest invariant; once Stage 3
            // is active, Source Y/Z and Mic Yaw/Pitch mutate StudioRig + post_dry_config_digest with Undo/Redo.
            let bypassed_digest = app.session.post_dry_config_digest();
            app.toggle_mic_stage(cx);
            assert!(app.session.mic_enabled);
            let before_pos = app.session.rig.source_pos_m();
            let before_digest = app.session.post_dry_config_digest();
            assert_ne!(before_digest, bypassed_digest);
            app.step_source_offset(1, 0.25, cx);
            app.step_source_offset(2, 0.20, cx);
            let after_pos = app.session.rig.source_pos_m();
            assert!((after_pos[1] - before_pos[1]).abs() > 0.05);
            assert!((after_pos[2] - before_pos[2]).abs() > 0.05);

            let pre_aim_tilt = app.session.rig.mics[app.session.rig.selected_mic].aim.tilt_x_deg;
            assert!(
                (pre_aim_tilt - 29.081657).abs() < 1e-2,
                "expected follow_source auto-aim pitch ~29.081657 deg after +0.20 m Z raise, got {pre_aim_tilt}"
            );
            let pre_aim_digest = app.session.post_dry_config_digest();
            assert_ne!(pre_aim_digest, before_digest);
            app.step_active_mic_aim(20.0, -10.0, cx);
            let mic0 = &app.session.rig.mics[app.session.rig.selected_mic];
            assert!(!mic0.aim.follow_source);
            assert!((mic0.aim.heading_z_deg - 20.0).abs() < 1e-3);
            assert!(
                (mic0.aim.tilt_x_deg - (pre_aim_tilt - 10.0)).abs() < 1e-3,
                "expected relative -10 deg pitch step from {pre_aim_tilt} -> {}, got {}",
                pre_aim_tilt - 10.0,
                mic0.aim.tilt_x_deg
            );
            assert_ne!(app.session.post_dry_config_digest(), pre_aim_digest);
            app.perform_undo(cx);
            assert!(app.session.rig.mics[app.session.rig.selected_mic].aim.follow_source);
            assert_eq!(app.session.post_dry_config_digest(), pre_aim_digest);
            app.toggle_mic_stage(cx);
            assert!(!app.session.mic_enabled);
            assert_eq!(app.session.post_dry_config_digest(), bypassed_digest);

            // F09: Stale preset completion after epoch or request_seq advance must be rejected.
            let mut preset_doc = app.session.build_preset_file();
            preset_doc.preamp_drive = 0.75;
            let stale_epoch = app.session.epoch();
            app.preset_request_seq = 2;
            assert!(
                !app.apply_preset_loaded_outcome(
                    PathBuf::from("stale_seq.json"),
                    stale_epoch,
                    1,
                    Ok(preset_doc.clone()),
                ),
                "older request_seq must be rejected"
            );
            assert!(app.session.preamp_drive.abs() < 1e-6);

            // Advance epoch via new source load; earlier epoch must also be rejected.
            app.load_builtin_reference(cx);
            assert!(
                !app.apply_preset_loaded_outcome(
                    PathBuf::from("stale_epoch.json"),
                    stale_epoch,
                    app.preset_request_seq,
                    Ok(preset_doc),
                ),
                "stale session_epoch after source replacement must be rejected"
            );
            assert!(app.session.preamp_drive.abs() < 1e-6);

            // F20: Render Stage 1 with source A, switch pending selector to B, export DAW bundle ->
            // receipt/manifest source_signature_note must record producing source A, not pending B.
            let producing_id = app.session.current_source_entry().id.clone();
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
            app.session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();

            app.step_source_index(1, cx);
            let pending_id = app.session.current_source_entry().id.clone();
            assert_ne!(producing_id, pending_id);

            let daw_dir = out_dir.join("daw_f20");
            app.export_daw_bundle_to_dir(&daw_dir, cx);
            assert!(app.error_banner.is_none(), "err: {:?}", app.error_banner);
            let receipt_json = std::fs::read_to_string(daw_dir.join("interchange-receipt.json"))
                .expect("read interchange receipt");
            assert!(receipt_json.contains("\"original_audio_opened\": false"));
            let manifest_json = std::fs::read_to_string(daw_dir.join("daw-interchange.json"))
                .expect("read daw-interchange.json");
            assert!(
                manifest_json.contains(&format!("source_id={producing_id}")),
                "DAW signature note must record producing source {producing_id}, got: {manifest_json}"
            );
            assert!(
                !manifest_json.contains(&format!("source_id={pending_id}")),
                "DAW signature note must NOT record unrendered pending source {pending_id}"
            );
        });

        let _ = std::fs::remove_dir_all(&out_dir);
    }

    #[gpui::test]
    fn gpui_full_standalone_journey_import_generate_edit_undo_export_save_close_reopen_play(
        cx: &mut TestAppContext,
    ) {
        let work_dir = std::env::temp_dir().join(format!(
            "vectracraft-gpui-journey-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&work_dir);
        let src_dir = work_dir.join("external_input");
        let _ = std::fs::create_dir_all(&src_dir);
        let src_wav = src_dir.join("six_note_input.wav");
        let (raw_six, _) = qa::six_note();
        let six_samples: Vec<f32> = raw_six
            .into_iter()
            .take(48_000 * 3)
            .map(|s| f32::from(s) / 32768.0_f32)
            .collect();
        vectracraft_mono::write_wav(48_000, &six_samples, &src_wav).unwrap();
        let view = cx.new(VectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            // 1. IMPORT: Load validated mono WAV into authoritative AppSession
            let src_id = app.session.allocate_artifact_id();
            let (src_art, src_name) = load_validated_wav_artifact(&src_wav, src_id).unwrap();
            let imported_src_sha = src_art.sha256.clone();
            app.session
                .load_source_artifact(src_wav.clone(), src_name, src_art);
            assert!(app.session.source.is_some());

            // 2. GENERATE: Run Stage 1 Dry Regeneration via shared execute_job
            let dry_spec = app.session.begin_dry_request().unwrap();
            let JobOutcome::DryReady {
                guard,
                performance,
                render_instructions,
                samples,
            } = execute_job(JobRequest::DryRegen {
                spec: dry_spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady");
            };
            let dry1 = app
                .session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();
            let dry1_sha = dry1.sha256.clone();
            let orig_ev_sha = app
                .session
                .evidence_sha256
                .clone()
                .expect("evidence_sha256 populated");

            // 3. EDIT (a): Unconditional Stage 1 note patch via DryRenderInstructions (A03, A09)
            let note = app
                .session
                .selected_note_summary()
                .expect("six-note reference must expose selectable notes");
            let patch_spec = app
                .session
                .begin_note_patch_dry_request(NoteEditPatch {
                    index: note.index,
                    level_scale: Some(0.80),
                    ..Default::default()
                })
                .unwrap();
            assert!(
                patch_spec.existing_evidence.is_some(),
                "note patch must synthesize strictly from source-free Performance packet"
            );
            let JobOutcome::DryReady {
                guard: pg,
                performance: pp,
                render_instructions: pri,
                samples: ps,
            } = execute_job(JobRequest::DryRegen {
                spec: patch_spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady from note patch");
            };
            let patched_dry = app
                .session
                .publish_dry_result_with_instructions(&pg, pp, pri, ps)
                .unwrap();
            assert_ne!(
                patched_dry.sha256, dry1_sha,
                "note level patch must audibly alter rendered dry WAV"
            );
            assert_eq!(
                app.session.evidence_sha256.as_deref(),
                Some(orig_ev_sha.as_str()),
                "immutable cue evidence SHA must never change on note patch (A03)"
            );
            // Undo note patch back to dry1 so we also verify Stage 2 surgical edit + undo
            app.perform_undo(cx);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry1_sha);

            // 3. EDIT (b): Stage 2 surgical region edit on Dry timeline (must measurably modify dry)
            app.session.selection = Some([0.25, 1.45]);
            app.set_region_action(RegionFixAction::ReduceNoise, cx);
            app.session.region_edit_draft.strength = 1.0;
            let reg_spec = app.session.begin_region_edit_request().unwrap();
            let JobOutcome::RegionEditReady {
                guard: rg,
                output: ro,
            } = execute_job(JobRequest::RegionEdit {
                spec: reg_spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected RegionEditReady");
            };
            let dry2 = app.session.publish_region_edit_result(&rg, ro).unwrap();
            let dry2_sha = dry2.sha256.clone();
            assert_ne!(
                dry2_sha, dry1_sha,
                "Stage 2 edit must produce distinct dry SHA"
            );

            // 4. UNDO & REDO: Restore dry1, then redo back to dry2 and complete SC-GOV-04 review
            app.perform_undo(cx);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry1_sha);
            app.perform_redo(cx);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry2_sha);
            for i in 0..5 {
                app.toggle_checklist_item(i, cx);
            }
            assert_eq!(
                app.session.dry_review_status(),
                vectracraft_mono::capture::DryReviewStatus::ApprovedByHuman
            );

            // 5. EXPORT: Atomic Dry WAV export via craft-atomic
            let exported_wav = work_dir.join("exported_dry.wav");
            let receipt = app
                .session
                .export_artifact_atomic(ExportTarget::Dry, &exported_wav)
                .unwrap();
            assert_eq!(receipt.artifact_sha256, dry2_sha);
            assert!(exported_wav.exists());

            // 6. SAVE: Full native project bundle (`SaveKind::FullSession`)
            let proj_dir = work_dir.join("saved_project.scproj");
            let save_spec = app.session.build_project_save_spec(&proj_dir).unwrap();
            let manifest_path = save_spec.write_atomic().unwrap();
            app.session.note_project_saved(&proj_dir);
            assert!(manifest_path.exists());

            // 7. CLOSE: Tear down active session cleanly
            app.close_current_session(cx);
            assert!(app.session.source.is_none());
            assert!(app.session.dry.is_none());
            assert!(app.session.performance.is_none());

            // 8. REOPEN: Decode & SHA-256 verify project bundle, then restore atomically
            let loaded = LoadedNativeProject::read_from_dir(&proj_dir).unwrap();
            let cur_epoch = app.session.epoch();
            app.preset_request_seq = 77;
            assert!(app.apply_project_loaded_outcome(proj_dir.clone(), cur_epoch, 77, Ok(loaded)));
            assert_eq!(
                app.session.source.as_ref().unwrap().sha256,
                imported_src_sha
            );
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry2_sha);
            assert_eq!(app.session.display.take, DisplayTake::Dry);
            assert_eq!(
                app.session.dry_review_status(),
                vectracraft_mono::capture::DryReviewStatus::ApprovedByHuman,
                "human review bound to exact dry SHA-256 must survive project save/close/reopen"
            );

            // 9. PLAY / TRANSPORT: Seek & verify active take artifact is wired to TransportController
            let active = app
                .session
                .active_display_artifact()
                .expect("reopened dry take ready for playback");
            app.transport.seek(0.125, active.duration_s());
            assert!((app.transport.position_secs(active.duration_s()) - 0.125).abs() < 1e-6);
            let _ = app.transport.toggle(Some(&active), app.session.selection);
            let _ = app.transport.stop();
        });

        let _ = std::fs::remove_dir_all(&work_dir);
    }

    #[gpui::test]
    fn a09_gpui_real_async_worker_and_utility_journey_with_same_folder_resave(
        cx: &mut TestAppContext,
    ) {
        let work_dir = std::env::temp_dir().join(format!(
            "vectracraft-gpui-a09-async-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let src_dir = work_dir.join("external_src");
        let _ = std::fs::create_dir_all(&src_dir);
        let src_wav = src_dir.join("editable_guitar.wav");
        let (raw_six, _) = qa::six_note();
        let six_samples: Vec<f32> = raw_six
            .into_iter()
            .take(48_000 * 3)
            .map(|s| f32::from(s) / 32768.0_f32)
            .collect();
        vectracraft_mono::write_wav(48_000, &six_samples, &src_wav).unwrap();
        let external_orig_bytes = std::fs::read(&src_wav).unwrap();

        let view = cx.new(VectraCraftGpuiApp::new);

        let wait_until = |view: &gpui::Entity<VectraCraftGpuiApp>,
                          cx: &mut TestAppContext,
                          pred: &dyn Fn(&VectraCraftGpuiApp) -> bool,
                          label: &str| {
            let deadline = std::time::Instant::now() + Duration::from_secs(45);
            while std::time::Instant::now() < deadline {
                let done = view.update(cx, |app, cx| {
                    app.poll_worker_outcomes(cx);
                    if let Some(err) = &app.error_banner {
                        panic!("{label}: unexpected error_banner: {err}");
                    }
                    pred(app)
                });
                if done {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("timed out waiting for async GPUI step: {label}");
        };

        // 1. Real async WAV import via GpuiJobBridge worker thread
        view.update(cx, |app, cx| app.open_wav_path(src_wav.clone(), cx));
        wait_until(
            &view,
            cx,
            &|app| app.session.source.is_some(),
            "async open_wav_path",
        );

        // 2. Real async Stage 1 dry regeneration on worker thread
        view.update(cx, |app, cx| app.trigger_dry_regeneration(cx));
        wait_until(
            &view,
            cx,
            &|app| app.session.dry.is_some(),
            "async Stage 1 dry",
        );

        let (dry1_sha, ev1_sha) = view.update(cx, |app, _| {
            assert!(
                app.session.note_count() >= 2,
                "expected multiple detected notes"
            );
            (
                app.session.dry.as_ref().unwrap().sha256.clone(),
                app.session.evidence_sha256.clone().unwrap(),
            )
        });

        // 3. Real async note edit via UI handler (`scale_selected_note_level`)
        view.update(cx, |app, cx| app.scale_selected_note_level(0.75, cx));
        wait_until(
            &view,
            cx,
            &|app| {
                app.session
                    .dry
                    .as_ref()
                    .is_some_and(|d| d.sha256 != dry1_sha)
            },
            "async note patch dry",
        );
        let dry_note_sha = view.update(cx, |app, _| {
            assert_eq!(
                app.session.evidence_sha256.as_deref(),
                Some(ev1_sha.as_str()),
                "evidence SHA must remain immutable across async note edit"
            );
            app.session.dry.as_ref().unwrap().sha256.clone()
        });

        // 4. Real async Stage 2 region edit via UI handler (`trigger_region_edit`)
        view.update(cx, |app, cx| {
            app.session.selection = Some([0.30, 1.40]);
            app.set_region_action(RegionFixAction::ReduceNoise, cx);
            app.session.region_edit_draft.strength = 1.0;
            app.trigger_region_edit(cx);
        });
        wait_until(
            &view,
            cx,
            &|app| {
                app.session
                    .dry
                    .as_ref()
                    .is_some_and(|d| d.sha256 != dry_note_sha)
            },
            "async Stage 2 region edit",
        );
        let dry_reg_sha = view.update(cx, |app, cx| {
            let s = app.session.dry.as_ref().unwrap().sha256.clone();
            // Undo back to note-patched dry, then redo back to region-edited dry
            app.perform_undo(cx);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_note_sha);
            app.perform_redo(cx);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, s);
            s
        });

        // 5. Real async project save via utility thread (`save_project_to_dir`)
        let proj_dir = work_dir.join("async_project.scproj");
        view.update(cx, |app, cx| app.save_project_to_dir(proj_dir.clone(), cx));
        wait_until(
            &view,
            cx,
            &|app| {
                app.bridge.in_flight_count() == 0
                    && app.session.project_bundle_dir.as_deref() == Some(proj_dir.as_path())
            },
            "async initial project save",
        );

        // 6. Close session & real async project reopen via utility thread (`open_project_from_dir`)
        view.update(cx, |app, cx| {
            app.close_current_session(cx);
            assert!(app.session.source.is_none());
            app.open_project_from_dir(proj_dir.clone(), cx);
        });
        wait_until(
            &view,
            cx,
            &|app| app.session.dry.is_some() && app.bridge.in_flight_count() == 0,
            "async project reopen",
        );

        // 7. Edit reopened project & perform SAME-FOLDER resave (`A02` regression guard!)
        view.update(cx, |app, cx| {
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_reg_sha);
            app.scale_selected_note_level(1.20, cx);
        });
        wait_until(
            &view,
            cx,
            &|app| {
                app.session
                    .dry
                    .as_ref()
                    .is_some_and(|d| d.sha256 != dry_reg_sha)
            },
            "post-reopen note edit",
        );
        let post_reopen_dry_sha = view.update(cx, |app, _| {
            app.session.dry.as_ref().unwrap().sha256.clone()
        });

        view.update(cx, |app, cx| {
            app.status_line.clear();
            app.save_project_to_dir(proj_dir.clone(), cx);
        });
        wait_until(
            &view,
            cx,
            &|app| {
                app.bridge.in_flight_count() == 0
                    && app.status_line.starts_with("Saved native project bundle")
            },
            "async same-folder project resave",
        );

        // Reopen resaved bundle synchronously to confirm updated dry SHA persisted cleanly,
        // and confirm overwriting external original WAV is STILL strictly rejected!
        let reloaded = LoadedNativeProject::read_from_dir(&proj_dir).unwrap();
        assert_eq!(
            reloaded.manifest.preset.dry_sha256.as_deref(),
            Some(post_reopen_dry_sha.as_str())
        );

        view.update(cx, |app, _| {
            assert!(
                app.session
                    .export_artifact_atomic(ExportTarget::Dry, &src_wav)
                    .is_err(),
                "overwriting external original source WAV must remain blocked after project reopen & resave"
            );
            let active = app.session.active_display_artifact().unwrap();
            app.transport.seek(0.25, active.duration_s());
            assert!((app.transport.position_secs(active.duration_s()) - 0.25).abs() < 1e-6);
            let _ = app.transport.toggle(Some(&active), app.session.selection);
            let _ = app.transport.stop();
        });
        assert_eq!(
            std::fs::read(&src_wav).unwrap(),
            external_orig_bytes,
            "external original source WAV must remain byte-for-byte untouched"
        );

        let _ = std::fs::remove_dir_all(&work_dir);
    }

    #[gpui::test]
    fn gpui_cascading_navigation_compare_view_and_reversible_note_refinement(
        cx: &mut TestAppContext,
    ) {
        let view = cx.new(VectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            // 1. Cascading Category -> Family -> Source navigation
            assert_eq!(
                app.session.current_source_entry().category,
                SourceCategory::Unknown
            );
            app.select_source_category(SourceCategory::Instrument, cx);
            assert_eq!(
                app.session.current_source_entry().category,
                SourceCategory::Instrument
            );
            let first_family = app.session.current_source_entry().family.clone();
            app.step_source_family(1, cx);
            let second_family = app.session.current_source_entry().family.clone();
            assert_ne!(first_family, second_family);
            let first_in_family = app.session.selected_source_idx;
            app.step_source_within_family(1, cx);
            assert_eq!(app.session.current_source_entry().family, second_family);
            let _ = first_in_family;

            app.select_source_category(SourceCategory::Human, cx);
            assert_eq!(
                app.session.current_source_entry().category,
                SourceCategory::Human
            );

            // Load built-in guitar reference and run Stage 1 dry regeneration
            let guitar_idx = app
                .session
                .sources
                .iter()
                .position(|s| {
                    s.id == "strings___plucked_&_fretted_electric_guitar__clean_1x12_open_back_combo_"
                })
                .unwrap();
            app.session.set_source_index(guitar_idx);
            app.load_builtin_reference(cx);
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
            let dry_base = app
                .session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();
            let ev_sha = app.session.evidence_sha256.clone().unwrap();

            // 2. Simultaneous Original+Dry comparison & Overview toggles are strictly display-only
            let epoch_before = app.session.epoch();
            app.toggle_compare_original_and_dry(cx);
            assert!(app.session.display.compare_original_and_dry);
            app.toggle_overview_bar(cx);
            assert!(!app.session.display.show_overview_bar);
            assert_eq!(app.session.epoch(), epoch_before);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_base.sha256);

            // 3. Select note region + compose reversible pitch/damping/mute refinements
            app.select_note_region(cx);
            assert!(app.session.selection.is_some());
            let (_, mut patch) = app.current_selected_note_patch_base().unwrap();
            patch.pitch_offset_cents = Some(50.0);
            patch.damping_scale = Some(1.25);
            let pspec = app.session.begin_note_patch_dry_request(patch).unwrap();
            let JobOutcome::DryReady {
                guard: g2,
                performance: p2,
                render_instructions: i2,
                samples: s2,
            } = execute_job(JobRequest::DryRegen {
                spec: pspec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady");
            };
            let dry_refined = app
                .session
                .publish_dry_result_with_instructions(&g2, p2, i2, s2)
                .unwrap();
            assert_ne!(dry_refined.sha256, dry_base.sha256);
            assert_eq!(
                app.session.evidence_sha256.as_deref(),
                Some(ev_sha.as_str())
            );
            assert_eq!(app.session.active_refinement_count(), 1);

            // Reset all refinements restores exact unrefined Stage 1 dry SHA while preserving Undo
            let rspec = app
                .session
                .begin_reset_all_refinements_dry_request()
                .unwrap();
            let JobOutcome::DryReady {
                guard: g3,
                performance: p3,
                render_instructions: i3,
                samples: s3,
            } = execute_job(JobRequest::DryRegen {
                spec: rspec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected DryReady");
            };
            let dry_reset = app
                .session
                .publish_dry_result_with_instructions(&g3, p3, i3, s3)
                .unwrap();
            assert_eq!(dry_reset.sha256, dry_base.sha256);
            assert_eq!(app.session.active_refinement_count(), 0);
            assert_eq!(
                app.session.evidence_sha256.as_deref(),
                Some(ev_sha.as_str())
            );
        });
    }

    #[gpui::test]
    fn gpui_priority6_import_inspection_spectral_modes_and_cursor_readout_display_isolation(
        cx: &mut TestAppContext,
    ) {
        let wav = temp_wav("gpui_p6_inspect", 440.0);
        let view = cx.new(VectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            let id = app.session.allocate_artifact_id();
            let (art, name, inspection) =
                vectracraft_mono::app_session::load_validated_wav_artifact_with_inspection(
                    &wav, id,
                )
                .unwrap();
            assert_eq!(inspection.original_channels, 1);
            assert_eq!(inspection.sample_rate, 48_000);
            assert!(inspection.peak_dbfs.is_finite() && inspection.rms_dbfs.is_finite());
            assert!(!inspection.character_hint.is_empty());
            assert!(!inspection.uncertainty_note.is_empty());

            app.session.load_source_artifact_with_inspection(
                wav.clone(),
                name,
                art,
                Some(inspection),
            );
            assert!(app.session.import_inspection.is_some());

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
            let dry = app
                .session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();
            let dry_sha = dry.sha256.clone();
            let epoch = app.session.epoch();

            // Spectral blend, Mel/Lin/Log scale, floor dB, and ceiling Hz (> Nyquist) are strictly display-only
            app.set_wave_spec_blend(0.25, cx);
            assert!((app.session.display.wave_spec_blend - 0.25).abs() < 1e-5);
            app.set_frequency_scale(FrequencyScale::Mel, cx);
            assert_eq!(app.session.display.scale, FrequencyScale::Mel);
            app.step_spectrum_floor_db(-10.0, cx);
            assert!((app.session.display.spectrum_floor_db - (-100.0)).abs() < 1e-5);
            while app.session.display.display_max_hz < 40_000.0 {
                app.cycle_display_max_hz(cx);
            }
            assert!((app.session.display.display_max_hz - 48_000.0).abs() < 1e-3);

            // Cursor inspection below Nyquist vs above 24 kHz Nyquist
            app.inspect_cursor_at_time_and_y_frac(0.10, Some(0.75));
            let below = app
                .cursor_readout
                .clone()
                .expect("cursor readout below Nyquist");
            assert!(!below.above_nyquist);
            assert!(below.note_name.is_some());

            app.inspect_cursor_at_time_and_y_frac(0.10, Some(0.02));
            let above = app
                .cursor_readout
                .clone()
                .expect("cursor readout above Nyquist");
            assert!(above.above_nyquist);

            // Display isolation invariant (V08) & persisted settings round-trip
            assert_eq!(app.session.epoch(), epoch);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_sha);
            let reloaded = settings_store::load_settings(app.settings_dir.as_deref());
            assert_eq!(reloaded.settings.workspace.frequency_scale, "mel");
            assert!((reloaded.settings.workspace.wave_spec_blend - 0.25).abs() < 1e-5);
            assert!((reloaded.settings.workspace.spectrum_floor_db - (-100.0)).abs() < 1e-5);
        });

        let _ = std::fs::remove_dir_all(wav.parent().unwrap());
    }

    #[gpui::test]
    fn gpui_priority6_transactional_preview_apply_cancel_and_preset_folder(
        cx: &mut TestAppContext,
    ) {
        let view = cx.new(VectraCraftGpuiApp::new);

        view.update(cx, |app, cx| {
            app.load_builtin_reference(cx);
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
            let dry_a0 = app
                .session
                .publish_dry_result_with_instructions(
                    &guard,
                    performance,
                    render_instructions,
                    samples,
                )
                .unwrap();
            let dry_a0_sha = dry_a0.sha256.clone();
            let ev_sha = app.session.evidence_sha256.clone().unwrap();
            let undo_before = app.session.history.past_len();

            // Configure A1 + bounded interpretation + Gentle Note Consistency + Seed in draft & save PresetFolder preset
            app.set_draft_pitch_placement(PitchPlacementMode::On, cx);
            app.step_draft_placement_confidence(-0.10, cx);
            app.step_draft_placement_max_cents(10.0, cx);
            app.step_draft_placement_preserve_bend_cents(15.0, cx);
            app.set_draft_note_consistency(true, cx);
            app.step_reconstruct_seed(3, cx);
            app.save_named_reconstruct_preset("vocal-a1-gentle", cx);
            assert!(
                app.saved_reconstruct_presets
                    .iter()
                    .any(|n| n.eq_ignore_ascii_case("vocal-a1-gentle"))
            );

            // Cancel draft reverts uncommitted edits cleanly; loading PresetFolder preset restores them
            app.cancel_candidate_preview_action(cx);
            assert_eq!(
                app.session.reconstruct_draft_voicing.pitch_placement_mode,
                PitchPlacementMode::Off
            );
            app.load_selected_reconstruct_preset(cx);
            assert_eq!(
                app.session.reconstruct_draft_voicing.pitch_placement_mode,
                PitchPlacementMode::On
            );
            assert!(
                app.session
                    .reconstruct_draft_voicing
                    .pitch_interpretation
                    .note_consistency_enabled
            );
            assert_eq!(app.session.reconstruct_draft_seed, 4);

            // Render uncommitted Candidate Preview: committed Dry & Undo history MUST remain untouched
            let prev_spec = app.session.begin_candidate_preview_request().unwrap();
            let JobOutcome::CandidatePreviewReady {
                guard: pg,
                performance: pp,
                render_instructions: pri,
                samples: ps,
            } = execute_job(JobRequest::CandidateDryPreview {
                spec: prev_spec,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected CandidatePreviewReady");
            };
            let prev_art = app
                .session
                .publish_candidate_preview_result(&pg, pp, pri, ps)
                .unwrap();
            let prev_sha = prev_art.sha256.clone();
            assert_ne!(prev_sha, dry_a0_sha);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_a0_sha);
            assert_eq!(app.session.history.past_len(), undo_before);
            assert_eq!(
                app.session.evidence_sha256.as_deref(),
                Some(ev_sha.as_str())
            );

            // Cancel discards preview without touching committed Dry
            app.cancel_candidate_preview_action(cx);
            assert!(app.session.candidate_preview.is_none());
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_a0_sha);

            // Re-load preset, preview again, and Apply atomically to Stage 1 Dry
            app.load_selected_reconstruct_preset(cx);
            let prev_spec2 = app.session.begin_candidate_preview_request().unwrap();
            let JobOutcome::CandidatePreviewReady {
                guard: pg2,
                performance: pp2,
                render_instructions: pri2,
                samples: ps2,
            } = execute_job(JobRequest::CandidateDryPreview {
                spec: prev_spec2,
                cancel: CancellationToken::new(),
            })
            .unwrap()
            else {
                panic!("expected CandidatePreviewReady");
            };
            let _ = app
                .session
                .publish_candidate_preview_result(&pg2, pp2, pri2, ps2)
                .unwrap();
            app.apply_candidate_preview_action(cx);
            assert!(app.session.candidate_preview.is_none());
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, prev_sha);
            assert_eq!(
                app.session.voicing.pitch_placement_mode,
                PitchPlacementMode::On
            );
            assert_eq!(app.session.history.past_len(), undo_before + 1);

            // Undo restores committed A0 Dry
            app.perform_undo(cx);
            assert_eq!(app.session.dry.as_ref().unwrap().sha256, dry_a0_sha);
            assert_eq!(
                app.session.voicing.pitch_placement_mode,
                PitchPlacementMode::Off
            );
        });
    }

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

    #[gpui::test]
    fn gpui_checkpoint9_rendered_pitch_lineage_binds_to_measured_audio_sha() {
        use crate::inspector::format_note_pitch_lineage;
        use vectracraft_mono::metrics::compute_artifact_measurement;
        use vectracraft_mono::reperform::NoteSummaryReport;

        let mut note = NoteSummaryReport {
            index: 0,
            string_id: Some(0),
            start: 0.10,
            end: 0.90,
            duration_s: 0.80,
            median_hz: 436.0,
            min_hz: 435.0,
            max_hz: 437.0,
            peak_level: 0.35,
            re_picks: Vec::new(),
            frames: 80,
            uncertain_overlap_count: 0,
            level_scale: 1.0,
            pitch_offset_cents: 0.0,
            target_midi: Some(69),
            target_hz: None,
            pitch_center_blend: 1.0,
            damping_scale: 1.0,
            muted: false,
            auto_placement_cents: 15.8,
            consistency_shift_cents: 0.0,
            interpretation_skip_reason: None,
            chord_member_indices: vec![0],
        };

        // 1. Before rendered measurement is available (or SHA mismatches), never claim Req as Rend
        let unmeasured = format_note_pitch_lineage(&note, 440.0, Some("sha-a"), 0.0, None);
        assert!(unmeasured.contains("Meas 436.0Hz"));
        assert!(unmeasured.contains("Neutral 436.0Hz"));
        assert!(unmeasured.contains("Req 440.0Hz"));
        assert!(unmeasured.contains("Rendered pitch: NOT MEASURED"));

        // 2. With a real rendered waveform matching SHA-256, report actual measured Hz
        let rate = 44_100_u32;
        let samples: Vec<f32> = (0..rate as usize)
            .map(|i| {
                (0.35 * (std::f64::consts::TAU * 440.0 * i as f64 / f64::from(rate)).sin()) as f32
            })
            .collect();
        let meas = compute_artifact_measurement(7, "sha-a".to_owned(), &samples, 1, rate).unwrap();
        let measured_wrong_sha =
            format_note_pitch_lineage(&note, 440.0, Some("sha-stale"), 0.0, Some(&meas));
        assert!(measured_wrong_sha.contains("Rendered pitch: NOT MEASURED"));

        let measured_ok = format_note_pitch_lineage(&note, 440.0, Some("sha-a"), 0.0, Some(&meas));
        assert!(
            measured_ok.contains("Rendered pitch: 440."),
            "expected measured ~440 Hz in lineage, got: {measured_ok}"
        );

        // 3. Simultaneous polyphonic chord group reports AMBIGUOUS (poly) rather than false single-note Rend
        note.chord_member_indices = vec![0, 1, 2];
        let poly_line = format_note_pitch_lineage(&note, 440.0, Some("sha-a"), 0.0, Some(&meas));
        assert!(poly_line.contains("Rendered pitch: AMBIGUOUS (poly) · Chord (3)"));

        // 4. Non-finite offset or inverted start/end bounds degrade cleanly without NaN propagation
        note.chord_member_indices = vec![0];
        let nan_offset_line =
            format_note_pitch_lineage(&note, 440.0, Some("sha-a"), f64::NAN, Some(&meas));
        assert!(nan_offset_line.contains("Rendered pitch: NOT MEASURED"));
        note.start = 0.90;
        note.end = 0.10;
        let inverted_line =
            format_note_pitch_lineage(&note, 440.0, Some("sha-a"), 0.0, Some(&meas));
        assert!(inverted_line.contains("Rendered pitch: 440."));
    }

    #[test]
    fn stage4_gpui_edge_case_helpers_resist_nan_utf8_overflow_and_384k_bounds() {
        use super::{
            safe_wrap_index, sanitize_clamped_f32, sanitize_clamped_f64, short_sha_prefix,
            view_range_to_frame_bounds,
        };

        // 1. UTF-8 multi-byte & short SHA prefixes never panic on byte boundaries
        assert_eq!(short_sha_prefix("", 16), "");
        assert_eq!(short_sha_prefix("abc", 16), "abc");
        let utf8_sha = "🎵🎶🎸🎻🎺🎷🎹🥁🎤🎧🎼🎙";
        assert_eq!(short_sha_prefix(utf8_sha, 12).chars().count(), 12);
        assert_eq!(short_sha_prefix(utf8_sha, 16).chars().count(), 12);

        // 2. NaN / ±Inf / subnormal float sanitization with inverted bounds
        assert_eq!(sanitize_clamped_f32(f32::NAN, 0.0, 1.0, 0.5), 0.5);
        assert_eq!(
            sanitize_clamped_f32(f32::INFINITY, -120.0, -40.0, -90.0),
            -90.0
        );
        assert_eq!(
            sanitize_clamped_f32(f32::MIN_POSITIVE, 0.0, 1.0, 0.5),
            f32::MIN_POSITIVE
        );
        assert_eq!(sanitize_clamped_f32(0.75, 1.0, 0.0, 0.5), 0.75);
        assert_eq!(sanitize_clamped_f64(f64::NAN, -2400.0, 2400.0, 0.0), 0.0);
        assert_eq!(sanitize_clamped_f64(f64::NEG_INFINITY, 0.25, 4.0, 1.0), 1.0);

        // 3. Modular index wrapping resists isize::MAX / isize::MIN signed overflow & zero len
        assert_eq!(safe_wrap_index(0, isize::MAX, 0), 0);
        assert!(safe_wrap_index(5, isize::MAX, 972) < 972);
        assert!(safe_wrap_index(0, isize::MIN, 972) < 972);
        assert_eq!(safe_wrap_index(0, -1, 4), 3);
        assert_eq!(safe_wrap_index(3, 1, 4), 0);

        // 4. Frame-bound conversion handles zero frames, NaN, ±Inf, inverted spans, 8 kHz, and 384 kHz
        assert_eq!(view_range_to_frame_bounds([0.0, 1.0], 48_000, 0), (0, 0));
        assert_eq!(
            view_range_to_frame_bounds([f64::NAN, 1.0], 48_000, 1024),
            (0, 1024)
        );
        assert_eq!(
            view_range_to_frame_bounds([-1.0, f64::INFINITY], 48_000, 1024),
            (0, 1024)
        );
        assert_eq!(
            view_range_to_frame_bounds([2.0, 0.5], 8_000, 32_000),
            (4_000, 16_000)
        );
        assert_eq!(
            view_range_to_frame_bounds([0.0, 2.0], 384_000, 500_000),
            (0, 500_000)
        );
        // Out-of-envelope sample rates clamp cleanly to [8 kHz, 384 kHz]
        assert_eq!(
            view_range_to_frame_bounds([0.0, 1.0], 0, 100_000),
            (0, 8_000)
        );
        assert_eq!(
            view_range_to_frame_bounds([0.0, 1.0], u32::MAX, 1_000_000),
            (0, 384_000)
        );
    }
}
