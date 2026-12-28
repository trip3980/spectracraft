// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Out-of-line unit tests for `src-tauri/src/lib.rs` (peeled via CraftRig Stage 3 Shopkeeper shift).

use super::*;
use vectracraft_mono::{
    pipeline::write_wav_f32_atomic_with_hash, reperform::NoteEditPatch, report_export,
};

fn test_session_record(id: &str) -> TauriSessionRecord {
    new_tauri_session_record(
        id.into(),
        "Test".into(),
        false,
        PathBuf::from("/tmp/src.wav"),
        PathBuf::from("/tmp/v"),
        PathBuf::from("/tmp/w"),
        PathBuf::from("/tmp/dry.wav"),
        PathBuf::from("/tmp/cues.json"),
    )
}

#[test]
fn m15_scoped_handle_registry_rejects_raw_paths_and_out_of_scope_files() {
    let root = std::env::temp_dir().join(format!("sc_tauri_scope_{}", std::process::id()));
    let outside = std::env::temp_dir().join(format!("sc_tauri_outside_{}.wav", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let inside = root.join("take.wav");
    std::fs::write(&inside, b"RIFF").unwrap();
    std::fs::write(&outside, b"SECRET").unwrap();

    let mut reg = ScopedHandleRegistry::new(root.clone());
    let handle = reg.register(&inside).unwrap();
    assert!(handle.starts_with("tauri-media://"));
    assert!(reg.resolve(&handle).is_ok());

    // Direct host paths must be rejected
    assert!(reg.resolve(&inside.display().to_string()).is_err());
    assert!(reg.resolve("/etc/passwd").is_err());
    // Registering file outside workspace root must be rejected
    assert!(reg.register(&outside).is_err());

    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_file(&outside);
}

#[test]
fn h13_parse_studio_rig_config_rejects_empty_mics_and_oob_selected_mic() {
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let mics = studio_catalog::mic_catalog();
    let surfaces = studio_catalog::surface_catalog();

    let empty_mics = serde_json::json!({ "mics": [] });
    assert!(parse_studio_rig_config(&empty_mics, &sources, &mics, &surfaces).is_err());

    let oob_sel = serde_json::json!({
        "mics": [{ "label": "Mic 1", "catalog_index": 0, "enabled": true }],
        "selected_mic": 99
    });
    assert!(parse_studio_rig_config(&oob_sel, &sources, &mics, &surfaces).is_err());
}

#[test]
fn h5_strict_run_resolution_rejects_unknown_and_evicted_run_ids() {
    let mut rec = test_session_record("s1");
    rec.mark_evicted_cues_for_test("cues-old");
    rec.mark_evicted_pipeline_for_test("pipe-old");

    assert_eq!(
        rec.resolve_cues_run(Some("unknown")).unwrap_err().code,
        "ARTIFACT_NOT_FOUND"
    );
    assert_eq!(
        rec.resolve_cues_run(Some("cues-old")).unwrap_err().code,
        "ARTIFACT_EXPIRED"
    );
    assert_eq!(
        rec.resolve_pipeline_run(Some("pipe-old")).unwrap_err().code,
        "ARTIFACT_EXPIRED"
    );
}

#[test]
fn h06_pipeline_parent_lineage_rejects_mismatched_dry_revision() {
    let mut rec = test_session_record("s-lineage");
    rec.record_cues_run(
        "dry-a".into(),
        PathBuf::from("/tmp/dry-a.wav"),
        PathBuf::from("/tmp/cues-a.json"),
    );
    rec.record_cues_run(
        "dry-b".into(),
        PathBuf::from("/tmp/dry-b.wav"),
        PathBuf::from("/tmp/cues-b.json"),
    );
    rec.record_pipeline_run(
        "pipe-from-a".into(),
        Some("dry-a"),
        PathBuf::from("/tmp/pipe-a.wav"),
    );
    rec.record_pipeline_run(
        "pipe-from-base".into(),
        None,
        PathBuf::from("/tmp/pipe-base.wav"),
    );

    assert!(rec
        .resolve_pipeline_run_for_dry(Some("pipe-from-a"), Some("dry-a"))
        .is_ok());
    assert_eq!(
        rec.resolve_pipeline_run_for_dry(Some("pipe-from-a"), Some("dry-b"))
            .unwrap_err()
            .code,
        "ARTIFACT_LINEAGE_MISMATCH"
    );
    // Empty cues_run_id normalizes to "baseline" and rejects pipeline built from "dry-a"
    assert_eq!(
        rec.resolve_pipeline_run_for_dry(Some("pipe-from-a"), Some(""))
            .unwrap_err()
            .code,
        "ARTIFACT_LINEAGE_MISMATCH"
    );
    assert!(rec
        .resolve_pipeline_run_for_dry(Some("pipe-from-base"), Some(""))
        .is_ok());
}

#[test]
fn h06_pinned_dry_revision_survives_lru_eviction() {
    let mut rec = test_session_record("s-pin");
    rec.record_cues_run(
        "dry-pinned".into(),
        PathBuf::from("/tmp/dp.wav"),
        PathBuf::from("/tmp/cp.json"),
    );
    rec.pin_dry_run("dry-pinned");
    for i in 0..(MAX_RUNS_PER_SESSION + 5) {
        let rid = format!("dry-{i}");
        rec.record_cues_run(
            rid,
            PathBuf::from("/tmp/d.wav"),
            PathBuf::from("/tmp/c.json"),
        );
    }
    assert!(rec.resolve_cues_run(Some("dry-pinned")).is_ok());
}

#[test]
fn bounded_report_runs_evict_oldest_entries_and_exports() {
    let mut rec = test_session_record("s-rep");
    for i in 0..(MAX_RUNS_PER_SESSION + 3) {
        let rid = format!("rep-{i}");
        rec.record_report_run(
            rid,
            PathBuf::from(format!("/tmp/nonexistent-{i}/report.json")),
        );
    }
    assert_eq!(rec.report_runs_len(), MAX_RUNS_PER_SESSION);
    assert!(!rec.has_report_run("rep-0"));
    assert!(rec.has_report_run(&format!("rep-{}", MAX_RUNS_PER_SESSION + 2)));
}

#[test]
fn r02_note_edit_patch_accepts_frontend_level_scale_and_re_picks() {
    let patch: NoteEditPatch = serde_json::from_value(serde_json::json!({
        "index": 2,
        "level_scale": 1.35,
        "re_picks": [{ "offset_s": 0.12, "strength": 0.65 }]
    }))
    .expect("deserialize frontend NoteEditPatch");
    assert_eq!(patch.index, 2);
    assert_eq!(patch.level_scale, Some(1.35));
    let strikes = patch.re_picks.expect("re_picks");
    assert_eq!(strikes.len(), 1);
    assert!((strikes[0].offset_s - 0.12).abs() < 1e-9);
}

#[test]
fn f04_tauri_session_manifest_rehydrates_after_restart_and_resolves_exact_revision() {
    let root = std::env::temp_dir().join(format!("sc_tauri_f04_{}", next_uid("t")));
    let _ = std::fs::remove_dir_all(&root);
    let work_dir = root.join("upload-rehydrate");
    let verify_dir = work_dir.join("verify");
    let reg_dir = work_dir.join("region-runs").join("reg-edited");
    std::fs::create_dir_all(&verify_dir).unwrap();
    std::fs::create_dir_all(&reg_dir).unwrap();

    let source_wav = work_dir.join("source.wav");
    let base_dry = verify_dir.join("dry-candidate.wav");
    let base_cues = verify_dir.join("cues.json");
    let edited_dry = reg_dir.join("edited-dry.wav");
    std::fs::write(&source_wav, b"RIFF-SRC").unwrap();
    std::fs::write(&base_dry, b"RIFF-BASE-DRY").unwrap();
    std::fs::write(&base_cues, br#"{"notes":[]}"#).unwrap();
    std::fs::write(&edited_dry, b"RIFF-EDITED-DRY").unwrap();
    std::fs::write(
        verify_dir.join("verification.json"),
        br#"{"dry_candidate_sha256":"stale","cues_sha256":"stale"}"#,
    )
    .unwrap();

    {
        let mut state = TauriAppState::with_dirs(root.clone(), None);
        let mut rec = new_tauri_session_record(
            "upload-rehydrate".into(),
            "Restart Test".into(),
            false,
            source_wav,
            verify_dir,
            work_dir.clone(),
            base_dry,
            base_cues.clone(),
        );
        rec.record_cues_run("reg-edited".into(), edited_dry.clone(), base_cues);
        rec.sync_retained_pins(Some(vec!["reg-edited".into()]));
        state
            .insert_session(rec)
            .expect("persist and insert session");
    }

    // Simulate full restart with fresh TauriAppState pointing at the same stable workspace root
    let mut restarted = TauriAppState::with_dirs(root.clone(), None);
    let rec = restarted
        .sessions
        .get("upload-rehydrate")
        .expect("session rehydrated across restart");
    assert_eq!(rec.active_dry_run_id(), Some("reg-edited"));
    assert_eq!(rec.head_generation(), 2);
    let (resolved_dry, resolved_cues) = rec.resolve_cues_run(Some("reg-edited")).unwrap();
    assert_eq!(resolved_dry, std::fs::canonicalize(&edited_dry).unwrap());
    assert!(rec.resolve_cues_run(Some("missing-rev")).is_err());

    let verification: serde_json::Value = serde_json::json!({"dry_candidate_sha256": "old"});
    let cues: serde_json::Value = serde_json::json!({"notes": []});
    let rec_clone_id = rec.id.clone();
    let state_ref = &mut restarted;
    let rec_ref = state_ref.sessions.get(&rec_clone_id).unwrap();
    let payload = build_session_payload_for_revision(
        rec_ref,
        RevisionPayloadSpec {
            verification,
            cues,
            dry_wav_path: &resolved_dry,
            cues_json_path: &resolved_cues,
            active_dry_run_id: Some("reg-edited".into()),
            stage1_base: None,
        },
        &mut state_ref.registry,
    )
    .unwrap();
    assert_eq!(
        payload["verification"]["dry_candidate_sha256"].as_str(),
        Some(digest::sha256(b"RIFF-EDITED-DRY").as_str())
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn f05_f10_head_generation_guard_and_live_cancellation_token() {
    let mut rec = test_session_record("s-gen");
    assert!(rec.check_expected_head_generation(Some(1)).is_ok());
    rec.record_cues_run(
        "rev-1".into(),
        PathBuf::from("/tmp/r1.wav"),
        PathBuf::from("/tmp/c1.json"),
    );
    assert_eq!(rec.head_generation(), 2);
    assert_eq!(
        rec.check_expected_head_generation(Some(1))
            .unwrap_err()
            .code,
        "REVISION_SUPERSEDED"
    );

    let mut app = TauriAppState::new();
    struct TempRootGuard(PathBuf);
    impl Drop for TempRootGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _temp_guard = TempRootGuard(app.registry.workspace_root().to_path_buf());
    let (_, tok) = app
        .register_job_token(Some("job-cancel-test"))
        .unwrap()
        .unwrap();
    assert!(!tok.load(Ordering::SeqCst));
    app.record_cancelled_job("job-cancel-test".into());
    assert!(tok.load(Ordering::SeqCst));
    assert_eq!(
        app.register_job_token(Some("job-cancel-test"))
            .unwrap_err()
            .code,
        "JOB_CANCELLED"
    );
}

#[test]
fn a05_a07_two_phase_restore_rejects_corrupted_disk_revision_before_mutating_state() {
    let root = std::env::temp_dir().join(format!("sc_tauri_a07_{}", next_uid("t")));
    let _ = std::fs::remove_dir_all(&root);
    let work_dir = root.join("sess-a07");
    let verify_dir = work_dir.join("verify");
    let bad_dir = work_dir.join("cues-runs").join("corrupt-run");
    std::fs::create_dir_all(&verify_dir).unwrap();
    std::fs::create_dir_all(&bad_dir).unwrap();

    let src_wav = work_dir.join("source.wav");
    let base_dry = verify_dir.join("dry-candidate.wav");
    let base_cues = verify_dir.join("cues.json");
    let phrase: Vec<f32> = qa::six_note()
        .0
        .into_iter()
        .take(4800)
        .map(|s| f32::from(s) / 32768.0)
        .collect();
    write_wav_f32_atomic_with_hash(&src_wav, 48_000, &phrase).unwrap();
    write_wav_f32_atomic_with_hash(&base_dry, 48_000, &phrase).unwrap();
    let perf = reperform::analyze_guitar(&phrase, 48_000).unwrap();
    report_export::atomic_write_bytes(&base_cues, &serde_json::to_vec(&perf).unwrap()).unwrap();
    report_export::atomic_write_bytes(
        &verify_dir.join("verification.json"),
        br#"{"dry_candidate_sha256":"ok","cues_sha256":"ok"}"#,
    )
    .unwrap();

    let bad_wav = bad_dir.join("dry.wav");
    std::fs::write(&bad_wav, b"CORRUPT_WAV_BYTES").unwrap();

    let mut rec = new_tauri_session_record(
        "sess-a07".into(),
        "Two-Phase Restore".into(),
        false,
        src_wav,
        verify_dir,
        work_dir,
        base_dry,
        base_cues.clone(),
    );
    rec.record_cues_run("corrupt-run".into(), bad_wav, base_cues);
    rec.activate_dry_revision(None, Some(2), None)
        .expect("activate baseline");
    let gen_before = rec.head_generation();
    assert_eq!(rec.active_dry_run_id(), None);

    let prepared = rec
        .prepare_restore(Some("corrupt-run"), None, true, Some(gen_before))
        .expect("phase 1 prepare succeeds without touching disk");
    assert_eq!(rec.head_generation(), gen_before);
    let err = prepared
        .validate_on_disk(true)
        .expect_err("phase 2 off-lock disk validation must reject corrupt WAV");
    assert_eq!(err.code, "ARTIFACT_CORRUPT");
    assert_eq!(rec.active_dry_run_id(), None);
    assert_eq!(rec.head_generation(), gen_before);

    let _ = std::fs::remove_dir_all(&root);
}
