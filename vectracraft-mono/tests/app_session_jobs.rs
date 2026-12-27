// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Headless integration tests for the shared framework-neutral session (`app_session`)
//! and bounded cancellable job engine (`app_jobs`).
//!
//! Proves:
//! - Stale async result rejection across source swap (epoch bump) and superseded requests.
//! - Bounded worker pool & preview coalescing under rapid parameter updates.
//! - Clean cancellation & shutdown without leaked threads.
//! - Actual-audio Undo/Redo restoring exact dry SHA-256 without touching original audio.
//! - Stage 3-5 bypass identity (bit-identical to dry when Mic/Room/Plugin are OFF).
//! - Unchanged DSP sample parity between direct core API calls and `AppSession` + `JobRunner`.
//! - Stale-capture export blocking and original-file overwrite refusal.

use std::f64::consts::TAU;
use std::path::PathBuf;
use std::time::Duration;
use vectracraft_mono::app_jobs::{
    execute_job, CancellationToken, JobOutcome, JobRequest, JobRunner,
};
use vectracraft_mono::app_session::{
    load_validated_wav_artifact, AppSession, DisplayTake, DryReviewChecklist, ExportTarget,
    SaveKind, StaleCompletionError,
};
use vectracraft_mono::capture::DryReviewStatus;
use vectracraft_mono::pipeline::{self, PluginId, PluginSlotConfig};
use vectracraft_mono::region_edit::{DryRegionEdit, RegionFixAction};
use vectracraft_mono::reperform;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "vectracraft-app-session-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_plucked_test_wav(path: &std::path::Path, rate: u32, freq_hz: f64, secs: f64) -> Vec<f32> {
    let n = (f64::from(rate) * secs).round() as usize;
    let samples: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            let env = (t / 0.015).min(1.0) * (-2.2 * t).exp();
            let s = 0.55 * (TAU * freq_hz * t).sin()
                + 0.22 * (TAU * 2.0 * freq_hz * t).sin()
                + 0.09 * (TAU * 3.0 * freq_hz * t).sin();
            (env * s) as f32
        })
        .collect();
    vectracraft_mono::write_wav(rate, &samples, path).unwrap();
    samples
}

#[test]
fn stale_result_rejected_on_source_swap_and_config_change() {
    let dir = temp_dir("stale");
    let wav_a = dir.join("take_a.wav");
    let wav_b = dir.join("take_b.wav");
    make_plucked_test_wav(&wav_a, 48_000, 220.0, 0.6);
    make_plucked_test_wav(&wav_b, 48_000, 330.0, 0.6);

    let mut session = AppSession::new(1);
    let id_a = session.allocate_artifact_id();
    let (art_a, name_a) = load_validated_wav_artifact(&wav_a, id_a).unwrap();
    session.load_source_artifact(wav_a.clone(), name_a, art_a);

    // Start dry job for source A
    let dry_spec_a = session.begin_dry_request().unwrap();
    let outcome_a = execute_job(JobRequest::DryRegen {
        spec: dry_spec_a,
        cancel: CancellationToken::new(),
    })
    .unwrap();

    // Swap source to B BEFORE publishing A's completion!
    let id_b = session.allocate_artifact_id();
    let (art_b, name_b) = load_validated_wav_artifact(&wav_b, id_b).unwrap();
    session.load_source_artifact(wav_b.clone(), name_b, art_b);

    match outcome_a {
        JobOutcome::DryReady {
            guard,
            performance,
            samples,
            ..
        } => {
            let err = session
                .publish_dry_result(&guard, performance, samples)
                .unwrap_err();
            assert!(
                matches!(err, StaleCompletionError::EpochMismatch { .. }),
                "expected EpochMismatch on source swap, got {err:?}"
            );
            assert!(
                session.dry.is_none(),
                "stale dry completion must never publish into new source epoch"
            );
        }
        other => panic!("unexpected outcome: {:?}", std::mem::discriminant(&other)),
    }

    // Now run valid dry job for B, then mutate Mic toggle before publishing a stale PostDry job.
    let dry_spec_b = session.begin_dry_request().unwrap();
    let JobOutcome::DryReady {
        guard,
        performance,
        samples,
        ..
    } = execute_job(JobRequest::DryRegen {
        spec: dry_spec_b,
        cancel: CancellationToken::new(),
    })
    .unwrap()
    else {
        panic!("expected DryReady");
    };
    session
        .publish_dry_result(&guard, performance, samples)
        .unwrap();

    let post_spec = session.begin_post_dry_request().unwrap();
    let JobOutcome::PostDryReady {
        guard: post_guard,
        output,
    } = execute_job(JobRequest::PostDry {
        spec: post_spec,
        cancel: CancellationToken::new(),
    })
    .unwrap()
    else {
        panic!("expected PostDryReady");
    };

    // Change Mic stage BEFORE publishing -> must reject as ConfigChanged.
    session.set_mic_enabled(true);
    let err = session
        .publish_post_dry_result(&post_guard, output)
        .unwrap_err();
    assert!(
        matches!(err, StaleCompletionError::ConfigChanged { .. }),
        "expected ConfigChanged, got {err:?}"
    );
    assert!(session.capture.is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn end_to_end_parity_bypass_identity_undo_redo_and_export_guards() {
    let dir = temp_dir("e2e");
    let wav_path = dir.join("guitar_phrase.wav");
    let orig_samples = make_plucked_test_wav(&wav_path, 48_000, 196.0, 0.8);
    let orig_disk_bytes = std::fs::read(&wav_path).unwrap();

    let mut session = AppSession::new(42);
    assert_eq!(
        session.current_source_entry().id,
        vectracraft_mono::studio_catalog::DEFAULT_UNSPECIFIED_SOURCE_ID
    );
    let id = session.allocate_artifact_id();
    let (art, name) = load_validated_wav_artifact(&wav_path, id).unwrap();
    let orig_sha = art.sha256.clone();
    session.load_source_artifact(wav_path.clone(), name, art);

    // Run Stage 1 via shared session + runner and compare directly against core `reperform`.
    let dry_spec = session.begin_dry_request().unwrap();
    let (direct_perf, _) =
        reperform::analyze_for_source(&orig_samples, 48_000, session.current_source_entry())
            .unwrap();
    let direct_dry = direct_perf
        .synthesize_dry_for_source_with_voicing(session.current_source_entry(), &session.voicing)
        .unwrap();

    let mut runner = JobRunner::new(2, 16, None);
    runner
        .submit(JobRequest::DryRegen {
            spec: dry_spec,
            cancel: CancellationToken::new(),
        })
        .unwrap();
    let outcome = runner.recv_timeout(Duration::from_secs(30)).unwrap();
    let JobOutcome::DryReady {
        guard,
        performance,
        samples,
        ..
    } = outcome
    else {
        panic!("expected DryReady");
    };
    let dry_v1 = session
        .publish_dry_result(&guard, performance, samples)
        .unwrap();

    assert_eq!(
        dry_v1.samples.as_ref(),
        direct_dry.as_slice(),
        "AppSession + JobRunner Stage 1 dry output must be bit-identical to core DSP"
    );
    assert_eq!(session.dry_review_status(), DryReviewStatus::NotReviewed);

    // Stage 3-5 all bypassed -> capture MUST be bit-identical to dry!
    let post_bypass = session.begin_post_dry_request().unwrap();
    runner
        .submit(JobRequest::PostDry {
            spec: post_bypass,
            cancel: CancellationToken::new(),
        })
        .unwrap();
    let JobOutcome::PostDryReady {
        guard: g_cap,
        output: out_cap,
    } = runner.recv_timeout(Duration::from_secs(15)).unwrap()
    else {
        panic!("expected PostDryReady");
    };
    assert!(out_cap.summary.bit_identical_to_dry);
    assert!(!out_cap.summary.original_audio_opened);
    let cap_bypass = session.publish_post_dry_result(&g_cap, out_cap).unwrap();
    assert_eq!(cap_bypass.samples.as_ref(), dry_v1.samples.as_ref());

    // Approve dry revision v1 explicitly
    session.set_dry_checklist(DryReviewChecklist {
        rhythm: true,
        phrasing: true,
        dynamics: true,
        sustain: true,
        artifact_free: true,
    });
    assert_eq!(
        session.dry_review_status(),
        DryReviewStatus::ApprovedByHuman
    );

    // Stage 2 bounded surgical edit on dry -> outside region bit-identical, approval invalidated, capture stale!
    session.set_selection(Some([0.15, 0.45]));
    session.set_region_edit_draft(DryRegionEdit {
        id: "r-test".into(),
        kind: "range".into(),
        start_s: 0.15,
        end_s: 0.45,
        min_hz: None,
        max_hz: None,
        note: String::new(),
        action: RegionFixAction::Smooth,
        strength: 0.65,
        crossfade_ms: 12.0,
        pass_step: 1,
        target_partial_index: None,
    });
    let edit_spec = session.begin_region_edit_request().unwrap();
    runner
        .submit(JobRequest::RegionEdit {
            spec: edit_spec,
            cancel: CancellationToken::new(),
        })
        .unwrap();
    let JobOutcome::RegionEditReady {
        guard: g_edit,
        output: out_edit,
    } = runner.recv_timeout(Duration::from_secs(15)).unwrap()
    else {
        panic!("expected RegionEditReady");
    };
    assert!(out_edit.outside_bit_identical);
    let dry_v2 = session
        .publish_region_edit_result(&g_edit, out_edit)
        .unwrap();

    // New dry revision must clear revision-bound approval and mark capture stale
    assert_eq!(session.dry_review_status(), DryReviewStatus::NotReviewed);
    assert!(session.capture_stale);
    // Exporting stale capture MUST be refused!
    let stale_export = dir.join("stale_capture.wav");
    assert!(
        session
            .export_artifact_atomic(ExportTarget::CurrentCapture, &stale_export)
            .is_err(),
        "stale capture export must be blocked"
    );

    // Undo restores exact dry v1 SHA-256; Redo restores exact dry v2 SHA-256!
    assert!(session.undo());
    assert_eq!(session.dry.as_ref().unwrap().sha256, dry_v1.sha256);
    assert!(session.redo());
    assert_eq!(session.dry.as_ref().unwrap().sha256, dry_v2.sha256);

    // Enable Mic (with preamp_drive) + Room + Plugin and re-render Stages 3-5
    session.set_mic_enabled(true);
    session.set_preamp_drive(0.35);
    session.set_room_enabled(true);
    session.set_plugin_slot(PluginSlotConfig {
        enabled: true,
        plugin_id: PluginId::GentleEq,
        eq_low_db: 1.0,
        eq_high_db: -0.5,
        amount: 0.45,
        ceiling_dbfs: -1.0,
    });
    let cfg = session.post_dry_config();
    let direct_cap = pipeline::run_post_dry_pipeline(
        &dry_v2.samples,
        dry_v2.sample_rate,
        &cfg,
        &session.sources,
        &session.mics,
        &session.surfaces,
    );

    let post_spec = session.begin_post_dry_request().unwrap();
    runner
        .submit(JobRequest::PostDry {
            spec: post_spec,
            cancel: CancellationToken::new(),
        })
        .unwrap();
    let JobOutcome::PostDryReady {
        guard: g_final,
        output: out_final,
    } = runner.recv_timeout(Duration::from_secs(20)).unwrap()
    else {
        panic!("expected PostDryReady");
    };
    let cap_final = session
        .publish_post_dry_result(&g_final, out_final)
        .unwrap();
    assert!(!session.capture_stale);
    assert_eq!(
        cap_final.samples.as_ref(),
        direct_cap.samples.as_slice(),
        "GPUI/shared post-dry capture must be bit-identical to core pipeline"
    );

    // Overwriting original WAV must be refused!
    assert!(
        session
            .export_artifact_atomic(ExportTarget::CurrentCapture, &wav_path)
            .is_err(),
        "must refuse overwriting original WAV"
    );

    // Atomic export of fresh capture succeeds and matches samples
    let out_wav = dir.join("final_capture.wav");
    let receipt = session
        .export_artifact_atomic(ExportTarget::CurrentCapture, &out_wav)
        .unwrap();
    assert_eq!(receipt.artifact_id, cap_final.id);
    assert!(out_wav.exists());

    // Settings-only preset save is explicitly labeled SettingsPreset and never carries over approval to a different session
    let preset_path = dir.join("rig_preset.vectracraft.json");
    session.save_preset_atomic(&preset_path).unwrap();
    let mut fresh_session = AppSession::new(99);
    let kind = fresh_session.load_preset_file(&preset_path).unwrap();
    assert_eq!(kind, SaveKind::SettingsPreset);
    assert!(fresh_session.mic_enabled);
    assert!((fresh_session.preamp_drive - 0.35).abs() < 1e-6);
    assert_eq!(
        fresh_session.dry_review_status(),
        DryReviewStatus::NotReviewed
    );

    // Display-only state isolation: switching take or zoom never alters source/dry hashes or epoch.
    let epoch_before = session.epoch();
    session.display.take = DisplayTake::Original;
    session.display.view_range = [0.1, 0.5];
    assert_eq!(session.epoch(), epoch_before);
    assert_eq!(session.source.as_ref().unwrap().sha256, orig_sha);

    // Original source file on disk remained completely untouched.
    assert_eq!(std::fs::read(&wav_path).unwrap(), orig_disk_bytes);

    runner.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn runner_bounds_concurrency_coalesces_previews_and_shuts_down_cleanly() {
    let dir = temp_dir("coalesce");
    let wav_path = dir.join("tone.wav");
    make_plucked_test_wav(&wav_path, 48_000, 261.63, 0.5);

    let mut session = AppSession::new(7);
    let id = session.allocate_artifact_id();
    let (art, name) = load_validated_wav_artifact(&wav_path, id).unwrap();
    session.load_source_artifact(wav_path, name, art);

    let dry_spec = session.begin_dry_request().unwrap();
    let JobOutcome::DryReady {
        guard,
        performance,
        samples,
        ..
    } = execute_job(JobRequest::DryRegen {
        spec: dry_spec,
        cancel: CancellationToken::new(),
    })
    .unwrap()
    else {
        panic!("expected DryReady");
    };
    session
        .publish_dry_result(&guard, performance, samples)
        .unwrap();

    // 1 worker, max_pending = 4 -> submit 25 rapid PostDry slider updates; coalescing keeps queue bounded!
    let mut runner = JobRunner::new(1, 4, None);
    session.set_mic_enabled(true);
    for step in 0..25 {
        session.set_preamp_drive(step as f64 / 24.0);
        let spec = session.begin_post_dry_request().unwrap();
        runner
            .submit(JobRequest::PostDry {
                spec,
                cancel: CancellationToken::new(),
            })
            .expect("coalesced preview submission must never overflow bounded queue");
        assert!(runner.queued_count() <= runner.max_pending());
    }
    assert!(
        runner.total_coalesced() > 0,
        "rapid PostDry updates should coalesce queued previews"
    );

    // Drain until idle, then verify clean shutdown
    runner.cancel_all_pending();
    runner.shutdown();
    assert_eq!(runner.in_flight_count(), 0);
    assert_eq!(runner.queued_count(), 0);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wav_loader_rejects_directories_control_chars_and_undersized_files() {
    let dir = temp_dir("wav_guards");
    // 1. Directory path must be rejected before opening
    assert!(load_validated_wav_artifact(&dir, 1).is_err());

    // 2. Control characters in path must be rejected
    let bad_path = dir.join("evil\nname.wav");
    assert!(load_validated_wav_artifact(&bad_path, 2).is_err());

    // 3. Undersized file (< 44-byte RIFF header) must be rejected before decoding
    let tiny = dir.join("tiny.wav");
    std::fs::write(&tiny, b"RIFF1234").unwrap();
    assert!(load_validated_wav_artifact(&tiny, 3).is_err());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a01_a02_a03_transactional_project_save_reopen_resave_and_immutable_evidence() {
    use vectracraft_mono::app_session::LoadedNativeProject;
    use vectracraft_mono::reperform::{NoteEditPatch, RepickPatch};

    let dir = temp_dir("a01_a02_a03");
    let ext_dir = dir.join("external_recordings");
    std::fs::create_dir_all(&ext_dir).unwrap();
    let orig_wav = ext_dir.join("source.wav");
    make_plucked_test_wav(&orig_wav, 48_000, 220.0, 0.75);
    let orig_bytes = std::fs::read(&orig_wav).unwrap();

    let mut session = AppSession::new(77);
    let id = session.allocate_artifact_id();
    let (art, name) = load_validated_wav_artifact(&orig_wav, id).unwrap();
    session.load_source_artifact(orig_wav.clone(), name, art);

    // A02: Saving a project directly into `ext_dir` (which would overwrite `ext_dir/source.wav`) MUST fail!
    assert!(
        session.build_project_save_spec(&ext_dir).is_err(),
        "must refuse project save into folder containing original recording source.wav"
    );

    // Stage 1 dry regen
    let spec = session.begin_dry_request().unwrap();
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
    let dry_v1 = session
        .publish_dry_result_with_instructions(&guard, performance, render_instructions, samples)
        .unwrap();
    let ev_sha_initial = session.evidence_sha256.clone().unwrap();
    assert!(session.render_instructions.is_none());
    assert!(session.note_count() >= 1);
    let initial_peak_level = session.selected_note_summary().unwrap().peak_level;

    // A03: Stage 1 NoteEditPatch (`level_scale` + `re_picks`) must NOT alter `evidence_sha256`!
    let patch_spec = session
        .begin_note_patch_dry_request(NoteEditPatch {
            index: 0,
            level_scale: Some(0.80),
            pitch_offset_cents: Some(25.0),
            damping_scale: Some(1.15),
            re_picks: Some(vec![RepickPatch {
                offset_s: 0.12,
                strength: 0.65,
            }]),
            ..Default::default()
        })
        .unwrap();
    let JobOutcome::DryReady {
        guard: pg,
        performance: pp,
        render_instructions: pinstr,
        samples: ps,
    } = execute_job(JobRequest::DryRegen {
        spec: patch_spec,
        cancel: CancellationToken::new(),
    })
    .unwrap()
    else {
        panic!("expected DryReady from note patch");
    };
    let dry_v2 = session
        .publish_dry_result_with_instructions(&pg, pp, pinstr, ps)
        .unwrap();
    assert_eq!(
        session.evidence_sha256.as_deref(),
        Some(ev_sha_initial.as_str()),
        "A03: note patch must preserve immutable Stage 1 evidence_sha256"
    );
    assert!(session.render_instructions.is_some());
    assert_ne!(dry_v1.sha256, dry_v2.sha256);

    // Undo / Redo restores both dry SHA and render_instructions cleanly
    assert!(session.undo());
    assert_eq!(session.dry.as_ref().unwrap().sha256, dry_v1.sha256);
    assert!(session.render_instructions.is_none());
    assert!(session.redo());
    assert_eq!(session.dry.as_ref().unwrap().sha256, dry_v2.sha256);
    assert!(session.render_instructions.is_some());

    // Save Generation 1 into dedicated project folder `proj_dir`
    let proj_dir = dir.join("guitar_project");
    let save_v1 = session.build_project_save_spec(&proj_dir).unwrap();
    save_v1.write_atomic().unwrap();
    session.note_project_saved(&proj_dir);
    assert!(proj_dir.join("instructions.json").exists());

    // Close and reopen `proj_dir` into a fresh session
    session.close_session();
    let loaded_v1 = LoadedNativeProject::read_from_dir(&proj_dir).unwrap();
    session.apply_loaded_project(loaded_v1).unwrap();
    assert_eq!(
        session.evidence_sha256.as_deref(),
        Some(ev_sha_initial.as_str())
    );
    assert_eq!(session.dry.as_ref().unwrap().sha256, dry_v2.sha256);
    assert!(session.dry_matches_current_config());
    let reopened_summary = session.selected_note_summary().unwrap().clone();
    assert!(
        (reopened_summary.peak_level - initial_peak_level * 0.80).abs() < 1e-6,
        "reopened project must preserve note summary scaled peak_level"
    );
    assert_eq!(reopened_summary.re_picks.len(), 1);

    // A02: Ordinary WAV export to EITHER bundle `source.wav` OR external `orig_wav` MUST be rejected!
    assert!(session
        .export_artifact_atomic(ExportTarget::Dry, &proj_dir.join("source.wav"))
        .is_err());
    assert!(session
        .export_artifact_atomic(ExportTarget::Dry, &orig_wav)
        .is_err());

    // Apply another edit after reopen and resave to the SAME project folder (`A02` + `A01`)
    let patch_spec2 = session
        .begin_note_patch_dry_request(NoteEditPatch {
            index: 0,
            level_scale: Some(0.50),
            pitch_offset_cents: Some(-50.0),
            pitch_center_blend: Some(0.35),
            ..Default::default()
        })
        .unwrap();
    let JobOutcome::DryReady {
        guard: pg2,
        performance: pp2,
        render_instructions: pinstr2,
        samples: ps2,
    } = execute_job(JobRequest::DryRegen {
        spec: patch_spec2,
        cancel: CancellationToken::new(),
    })
    .unwrap()
    else {
        panic!("expected DryReady");
    };
    let dry_v3 = session
        .publish_dry_result_with_instructions(&pg2, pp2, pinstr2, ps2)
        .unwrap();
    assert_ne!(dry_v2.sha256, dry_v3.sha256);
    assert_eq!(session.active_refinement_count(), 1);
    assert!(session.render_instructions_sha256_short().is_some());

    // Reversible reset of Note 0 restores pure Stage 1 (`dry_v1`) while Undo returns `dry_v3`!
    let reset_spec = session.begin_reset_note_patch_dry_request(0).unwrap();
    let JobOutcome::DryReady {
        guard: rg,
        performance: rp,
        render_instructions: rinstr,
        samples: rs,
    } = execute_job(JobRequest::DryRegen {
        spec: reset_spec,
        cancel: CancellationToken::new(),
    })
    .unwrap()
    else {
        panic!("expected DryReady from note reset");
    };
    let dry_reset = session
        .publish_dry_result_with_instructions(&rg, rp, rinstr, rs)
        .unwrap();
    assert_eq!(dry_reset.sha256, dry_v1.sha256);
    assert_eq!(session.active_refinement_count(), 0);
    assert!(session.undo());
    assert_eq!(session.dry.as_ref().unwrap().sha256, dry_v3.sha256);
    assert_eq!(session.active_refinement_count(), 1);

    // Same-folder project resave spec succeeds!
    let save_v2 = session
        .build_project_save_spec(&proj_dir)
        .expect("A02: same-folder resave of owned project bundle must be permitted");

    // Verify transactional rollback (`A01`): tampering `save_v2.manifest` to become invalid or
    // writing onto a blocked slot leaves Generation 1 (`dry_v2`) 100% readable!
    std::fs::create_dir_all(proj_dir.join("capture.wav")).unwrap();
    assert!(
        save_v2.write_atomic().is_err(),
        "save must fail cleanly when directory collides with bundle filename"
    );
    std::fs::remove_dir_all(proj_dir.join("capture.wav")).unwrap();
    let still_gen1 = LoadedNativeProject::read_from_dir(&proj_dir).unwrap();
    assert_eq!(
        still_gen1.dry_artifact.as_ref().unwrap().sha256,
        dry_v2.sha256,
        "A01: failed resave must preserve previous valid generation untouched"
    );

    // Clean resave commits Generation 2 (`dry_v3`), and `cues.json` remains identical to Generation 1!
    let cues_before = std::fs::read(proj_dir.join("cues.json")).unwrap();
    save_v2.write_atomic().unwrap();
    let cues_after = std::fs::read(proj_dir.join("cues.json")).unwrap();
    assert_eq!(
        cues_before, cues_after,
        "A03: cues.json on disk must remain byte-for-byte immutable across note edits"
    );
    let loaded_v2 = LoadedNativeProject::read_from_dir(&proj_dir).unwrap();
    assert_eq!(
        loaded_v2.dry_artifact.as_ref().unwrap().sha256,
        dry_v3.sha256
    );

    // External original WAV remained untouched throughout.
    assert_eq!(std::fs::read(&orig_wav).unwrap(), orig_bytes);

    #[cfg(unix)]
    {
        // Symlink alias to external original recording must also be rejected!
        let alias_proj = dir.join("alias_proj");
        std::fs::create_dir_all(&alias_proj).unwrap();
        std::os::unix::fs::symlink(&orig_wav, alias_proj.join("source.wav")).unwrap();
        assert!(
            session.build_project_save_spec(&alias_proj).is_err(),
            "A02: symlinked source.wav pointing at external original WAV must be rejected"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a15_cancelled_dry_regen_aborts_promptly_and_reports_cancelled() {
    let dir = temp_dir("a15_cancel");
    let wav_path = dir.join("long_take.wav");
    make_plucked_test_wav(&wav_path, 48_000, 196.0, 4.0);

    let mut session = AppSession::new(88);
    let id = session.allocate_artifact_id();
    let (art, name) = load_validated_wav_artifact(&wav_path, id).unwrap();
    session.load_source_artifact(wav_path, name, art);

    let spec = session.begin_dry_request().unwrap();
    let cancel = CancellationToken::new();
    let cancel_trigger = cancel.clone();
    let canceller = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1));
        cancel_trigger.cancel();
    });

    let outcome = execute_job(JobRequest::DryRegen { spec, cancel }).unwrap();
    canceller.join().expect("join cancellation trigger thread");
    match outcome {
        JobOutcome::Failed { error, .. } => {
            assert!(error.cancelled, "expected cancelled=true, got {error:?}");
        }
        other => panic!(
            "expected cancelled Failed outcome, got {:?}",
            std::mem::discriminant(&other)
        ),
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn default_session_is_neutral_unspecified_and_rejects_unsupported_ensemble_before_job_submit() {
    let dir = temp_dir("neutral_and_ensemble_guard");
    let wav_path = dir.join("phrase.wav");
    let orig_samples = make_plucked_test_wav(&wav_path, 48_000, 196.0, 0.5);

    let mut session = AppSession::new(99);
    assert_eq!(session.selected_source_idx, 0);
    assert_eq!(
        session.current_source_entry().id,
        vectracraft_mono::studio_catalog::DEFAULT_UNSPECIFIED_SOURCE_ID
    );
    assert_eq!(
        reperform::source_analysis_capability(session.current_source_entry()),
        reperform::SourceAnalysisCapability::NeutralSingleSourcePitched
    );

    let id = session.allocate_artifact_id();
    let (art, name) = load_validated_wav_artifact(&wav_path, id).unwrap();
    session.load_source_artifact(wav_path, name, art);

    // Selecting an ensemble source must reject Stage 1 dry regen before job submission.
    let choir_idx = session
        .sources
        .iter()
        .position(|s| {
            reperform::source_analysis_capability(s)
                == reperform::SourceAnalysisCapability::Unsupported
        })
        .expect("catalog contains multi-source ensemble");
    session.set_source_index(choir_idx);
    let Err(err) = session.begin_dry_request() else {
        panic!("ensemble source must be rejected");
    };
    assert!(err.contains("single-source Stage 1 scope"), "got: {err}");

    // Explicitly selecting a guitar profile routes through GuitarPitched with bit-identical parity.
    let guitar_idx = session
        .sources
        .iter()
        .position(|s| {
            reperform::source_analysis_capability(s)
                == reperform::SourceAnalysisCapability::GuitarPitched
        })
        .expect("catalog contains guitar");
    session.set_source_index(guitar_idx);
    let spec = session.begin_dry_request().unwrap();
    let outcome = execute_job(JobRequest::DryRegen {
        spec,
        cancel: CancellationToken::new(),
    })
    .unwrap();
    let JobOutcome::DryReady { samples, .. } = outcome else {
        panic!("expected DryReady");
    };
    let expected_guitar_perf = reperform::analyze_guitar(&orig_samples, 48_000).unwrap();
    let expected_guitar_dry = expected_guitar_perf
        .synthesize_dry_for_source_with_voicing(session.current_source_entry(), &session.voicing)
        .unwrap();
    assert_eq!(samples, expected_guitar_dry);

    let _ = std::fs::remove_dir_all(&dir);
}
