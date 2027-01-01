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

#[test]
fn wave4_rehydrate_enforces_max_sessions_rejects_mismatched_ids_and_validates_job_tokens() {
    let root = std::env::temp_dir().join(format!("sc_tauri_w4_rehyd_{}", next_uid("t")));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();

    // Persist 12 valid sessions plus 1 session whose manifest id mismatches the directory name.
    for idx in 0..12 {
        let sid = format!("sess-{idx:02}");
        let work_dir = root.join(&sid);
        let verify_dir = work_dir.join("verify");
        std::fs::create_dir_all(&verify_dir).unwrap();
        let src = work_dir.join("source.wav");
        let dry = verify_dir.join("dry-candidate.wav");
        let cues = verify_dir.join("cues.json");
        std::fs::write(&src, b"RIFF").unwrap();
        std::fs::write(&dry, b"RIFF").unwrap();
        std::fs::write(&cues, br#"{"notes":[]}"#).unwrap();
        let rec = new_tauri_session_record(
            sid,
            format!("Session {idx}"),
            false,
            src,
            verify_dir,
            work_dir,
            dry,
            cues,
        );
        rec.persist_manifest().unwrap();
    }
    let spoof_dir = root.join("spoof-folder");
    let spoof_verify = spoof_dir.join("verify");
    std::fs::create_dir_all(&spoof_verify).unwrap();
    let spoof_rec = new_tauri_session_record(
        "real-other-id".into(),
        "Spoof".into(),
        false,
        spoof_dir.join("source.wav"),
        spoof_verify.clone(),
        spoof_dir.clone(),
        spoof_verify.join("dry-candidate.wav"),
        spoof_verify.join("cues.json"),
    );
    std::fs::write(spoof_dir.join("source.wav"), b"RIFF").unwrap();
    std::fs::write(spoof_verify.join("dry-candidate.wav"), b"RIFF").unwrap();
    std::fs::write(spoof_verify.join("cues.json"), br#"{"notes":[]}"#).unwrap();
    spoof_rec.persist_manifest().unwrap();

    let mut state = TauriAppState::with_dirs(root.clone(), None);
    assert!(state.sessions.len() <= MAX_SESSIONS);
    assert!(!state.sessions.contains_key("real-other-id"));
    assert!(!state.sessions.contains_key("spoof-folder"));

    let long_job = "j".repeat(MAX_JOB_ID_LEN + 1);
    assert_eq!(
        state.register_job_token(Some(&long_job)).unwrap_err().code,
        "INVALID_ARGUMENT"
    );
    assert_eq!(
        state
            .register_job_token(Some("job\nctrl"))
            .unwrap_err()
            .code,
        "INVALID_ARGUMENT"
    );
    let _tok = state.register_job_token(Some("dup-job")).unwrap().unwrap();
    assert_eq!(
        state.register_job_token(Some("dup-job")).unwrap_err().code,
        "INVALID_ARGUMENT"
    );
    state.finish_job_token(Some("dup-job"));
    assert!(state.register_job_token(Some("dup-job")).unwrap().is_some());

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn wave4_rig_parser_rejects_unknown_room_preset_and_oversized_or_non_string_mic_labels() {
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let mics = studio_catalog::mic_catalog();
    let surfaces = studio_catalog::surface_catalog();

    let bad_preset = serde_json::json!({ "room_preset": "invalid_preset" });
    assert_eq!(
        parse_studio_rig_config(&bad_preset, &sources, &mics, &surfaces)
            .unwrap_err()
            .code,
        "INVALID_ARGUMENT"
    );

    let bomb_label = serde_json::json!({
        "mics": [{ "label": "\u{0000}".repeat(100_000), "catalog_index": 0 }]
    });
    assert_eq!(
        parse_studio_rig_config(&bomb_label, &sources, &mics, &surfaces)
            .unwrap_err()
            .code,
        "INVALID_ARGUMENT"
    );

    let non_string_label = serde_json::json!({
        "mics": [{ "label": 12345, "catalog_index": 0 }]
    });
    assert_eq!(
        parse_studio_rig_config(&non_string_label, &sources, &mics, &surfaces)
            .unwrap_err()
            .code,
        "INVALID_ARGUMENT"
    );

    let ctrl_label = serde_json::json!({
        "room_preset": "direct",
        "mics": [{ "label": "  Mic\u{0007}One\n ", "catalog_index": 0 }]
    });
    let parsed = parse_studio_rig_config(&ctrl_label, &sources, &mics, &surfaces).unwrap();
    assert_eq!(parsed.mics[0].label, "MicOne");
}

#[test]
fn wave4_bounded_text_read_and_mounted_libs_lru_eviction_enforce_caps() {
    let root = std::env::temp_dir().join(format!("sc_tauri_w4_lru_{}", next_uid("t")));
    let _ = std::fs::remove_dir_all(&root);
    let mounted_root = root.join("mounted-libs");
    std::fs::create_dir_all(&mounted_root).unwrap();

    for idx in 0..16 {
        let dir = mounted_root.join(format!("lib-{idx:02}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("bank.sclib"), vec![b'A'; 1024]).unwrap();
    }
    evict_mounted_libs_lru(&mounted_root, "lib-15", MAX_MOUNTED_LIBS, 4096);
    let remaining: Vec<String> = std::fs::read_dir(&mounted_root)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(remaining.len() <= 4);
    assert!(remaining.iter().any(|name| name == "lib-15"));

    let big_file = root.join("oversized.md");
    std::fs::write(&big_file, vec![b'x'; 2048]).unwrap();
    assert!(read_bounded_regular_file_to_string(&big_file, 1024).is_err());
    assert_eq!(
        read_bounded_regular_file_to_string(&big_file, 4096)
            .unwrap()
            .len(),
        2048
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn evicted_reference_session_rehydrates_before_command_lookup() {
    let root = std::env::temp_dir().join(format!("sc_tauri_evict_ref_{}", next_uid("r")));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();

    let mut state = TauriAppState::with_dirs(root.clone(), None);
    let ref_id = "ref-evicted-00".to_string();
    let ref_dir = root.join(&ref_id);
    let ref_verify = ref_dir.join("verify");
    std::fs::create_dir_all(&ref_verify).unwrap();
    let ref_src = ref_dir.join("source.wav");
    let ref_dry = ref_verify.join("dry-candidate.wav");
    let ref_cues = ref_verify.join("cues.json");
    vectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(&ref_src, 48_000, &[0.1, -0.1])
        .unwrap();
    vectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(&ref_dry, 48_000, &[0.1, -0.1])
        .unwrap();
    std::fs::write(&ref_cues, br#"{"notes":[]}"#).unwrap();
    let mut ref_rec = new_tauri_session_record(
        ref_id.clone(),
        "Reference Evicted".into(),
        true,
        ref_src,
        ref_verify,
        ref_dir,
        ref_dry.clone(),
        ref_cues.clone(),
    );
    ref_rec.record_cues_run_with_meta(
        "cues-init".into(),
        ref_dry,
        ref_cues,
        vectracraft_mono::session_ledger::DryRevisionMeta {
            parent_run_id: None,
            stage1_base_run_id: Some("cues-init".into()),
            is_stage2_edit: false,
            source_index: Some(0),
            label: Some("Initial Reference Dry".into()),
        },
    );
    state.insert_session(ref_rec).unwrap();

    for idx in 0..(MAX_SESSIONS + 2) {
        let sid = format!("user-{idx:02}");
        let wdir = root.join(&sid);
        let vdir = wdir.join("verify");
        std::fs::create_dir_all(&vdir).unwrap();
        let src = wdir.join("source.wav");
        let dry = vdir.join("dry-candidate.wav");
        let cues = vdir.join("cues.json");
        std::fs::write(&src, b"RIFF").unwrap();
        std::fs::write(&dry, b"RIFF").unwrap();
        std::fs::write(&cues, br#"{"notes":[]}"#).unwrap();
        let rec = new_tauri_session_record(
            sid,
            format!("User {idx}"),
            false,
            src,
            vdir,
            wdir,
            dry,
            cues,
        );
        state.insert_session(rec).unwrap();
    }
    assert!(
        !state.sessions.contains_key(&ref_id),
        "Reference session should be evicted from RAM after inserting MAX_SESSIONS+2 user sessions"
    );

    let managed = ManagedAppState(Mutex::new(state));
    let state_handle = State { inner: &managed };
    let activated = tauri_vector_and_session_commands::activate_dry_revision(
        ref_id.clone(),
        Some("cues-init".into()),
        None,
        None,
        None,
        state_handle,
    )
    .expect("activate_dry_revision must rehydrate evicted reference session from disk manifest");
    assert_eq!(activated["ok"], serde_json::json!(true));
    assert_eq!(activated["activeDryRunId"], serde_json::json!("cues-init"));
    assert!(managed.0.lock().unwrap().sessions.contains_key(&ref_id));

    let _ = std::fs::remove_dir_all(&root);
}
