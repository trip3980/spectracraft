// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Out-of-line unit tests for `session_ledger`: 1-based head generation, all-or-nothing
//! off-lock artifact validation, symlink-escape containment (`A05`), and shared-cues LRU
//! eviction with bounded tombstones (`A17`).

use super::*;

fn write_minimal_valid_wav(path: &Path, sample_rate: u32, samples: &[f32]) {
    crate::pipeline::write_wav_f32_atomic_with_hash(path, sample_rate, samples)
        .expect("write minimal wav");
}

fn write_minimal_valid_cues(path: &Path, sample_rate: u32, frames: usize) {
    let (raw, _) = crate::qa::six_note();
    let snippet: Vec<f32> = raw
        .into_iter()
        .take(frames.max(4800))
        .map(|s| f32::from(s) / 32768.0)
        .collect();
    let perf =
        crate::reperform::analyze_guitar(&snippet, sample_rate).expect("analyze minimal test cues");
    let bytes = serde_json::to_vec(&perf).expect("serialize test cues");
    report_export::atomic_write_bytes(path, &bytes).expect("write test cues");
}

fn setup_disk_ledger(tag: &str) -> (PathBuf, RevisionLedger) {
    let root = std::env::temp_dir().join(format!(
        "sc_ledger_{tag}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let work_dir = root.join("session");
    let verify_dir = work_dir.join("verify");
    std::fs::create_dir_all(&verify_dir).unwrap();

    let src_wav = work_dir.join("source.wav");
    let base_dry = verify_dir.join("dry-base.wav");
    let base_cues = verify_dir.join("cues-base.json");
    let samples = vec![0.05_f32; 4800];
    write_minimal_valid_wav(&src_wav, 48_000, &samples);
    write_minimal_valid_wav(&base_dry, 48_000, &samples);
    write_minimal_valid_cues(&base_cues, 48_000, samples.len());

    let ledger = RevisionLedger::new(
        tag.into(),
        "Test".into(),
        false,
        src_wav,
        verify_dir,
        work_dir,
        base_dry,
        base_cues,
    );
    (root, ledger)
}

#[test]
fn unified_ledger_uses_1_based_head_generation_and_all_or_nothing_restore() {
    let (root, mut ledger) = setup_disk_ledger("u1");
    assert_eq!(ledger.head_generation(), 1);

    let s1_dir = ledger.work_dir.join("runs").join("s1");
    let s2_dir = ledger.work_dir.join("runs").join("s2");
    std::fs::create_dir_all(&s1_dir).unwrap();
    std::fs::create_dir_all(&s2_dir).unwrap();
    let s1_wav = s1_dir.join("s1.wav");
    let s1_json = s1_dir.join("s1.json");
    let s2_wav = s2_dir.join("s2.wav");
    let samples = vec![0.08_f32; 4800];
    write_minimal_valid_wav(&s1_wav, 48_000, &samples);
    write_minimal_valid_cues(&s1_json, 48_000, samples.len());
    write_minimal_valid_wav(&s2_wav, 48_000, &samples);

    ledger.record_cues_run_with_meta(
        "stage1-v2".into(),
        s1_wav.clone(),
        s1_json.clone(),
        DryRevisionMeta {
            stage1_base_run_id: Some("stage1-v2".into()),
            is_stage2_edit: false,
            source_index: Some(3),
            ..Default::default()
        },
    );
    assert_eq!(ledger.head_generation(), 2);
    ledger.record_cues_run_with_meta(
        "stage2-edit".into(),
        s2_wav,
        s1_json,
        DryRevisionMeta {
            parent_run_id: Some("stage1-v2".into()),
            stage1_base_run_id: Some("stage1-v2".into()),
            is_stage2_edit: true,
            source_index: Some(3),
            ..Default::default()
        },
    );
    assert_eq!(ledger.head_generation(), 3);

    // Missing explicit stage1_base_run_id fails all-or-nothing without mutating active head or generation
    let bad_base =
        ledger.plan_and_apply_restore(Some("stage1-v2"), Some("missing-base"), true, Some(3));
    assert_eq!(bad_base.unwrap_err().code, "ARTIFACT_NOT_FOUND");
    assert_eq!(ledger.active_dry_run_id(), Some("stage2-edit"));
    assert_eq!(ledger.head_generation(), 3);

    // Stale expected_head_generation fails before mutating active head
    let stale = ledger.plan_and_apply_restore(Some("stage1-v2"), None, true, Some(1));
    assert_eq!(stale.unwrap_err().code, "REVISION_SUPERSEDED");
    assert_eq!(ledger.active_dry_run_id(), Some("stage2-edit"));
    assert_eq!(ledger.head_generation(), 3);

    // Corrupted target WAV on disk fails during off-lock validation BEFORE mutating head or manifest (A07)
    let corrupt_dir = ledger.work_dir.join("runs").join("corrupt");
    std::fs::create_dir_all(&corrupt_dir).unwrap();
    let corrupt_wav = corrupt_dir.join("bad.wav");
    std::fs::write(&corrupt_wav, b"NOT_A_WAV").unwrap();
    ledger.record_cues_run("corrupt-rev".into(), corrupt_wav, ledger.cues_json.clone());
    let gen_before_corrupt = ledger.head_generation();
    ledger
        .activate_dry_revision(Some("stage2-edit"), Some(gen_before_corrupt), None)
        .expect("activate stage2-edit");
    let gen_after_activate = ledger.head_generation();
    let bad_restore =
        ledger.plan_and_apply_restore(Some("corrupt-rev"), None, true, Some(gen_after_activate));
    assert_eq!(bad_restore.unwrap_err().code, "ARTIFACT_CORRUPT");
    assert_eq!(ledger.active_dry_run_id(), Some("stage2-edit"));
    assert_eq!(ledger.head_generation(), gen_after_activate);

    // Valid restore infers stage1_base_run_id and activates atomically
    let restored = ledger
        .plan_and_apply_restore(Some("stage2-edit"), None, true, Some(gen_after_activate))
        .expect("valid restore");
    assert_eq!(restored.active_dry_run_id.as_deref(), Some("stage2-edit"));
    assert_eq!(restored.head_generation, gen_after_activate + 1);
    let (base_id, base_wav, _) = restored.stage1_base.expect("inferred stage1 base");
    assert_eq!(base_id.as_deref(), Some("stage1-v2"));
    assert_eq!(base_wav, s1_wav);

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn a05_symlinked_temp_root_succeeds_while_symlink_escape_outside_workdir_is_rejected() {
    use std::os::unix::fs::symlink;

    let (root, base_ledger) = setup_disk_ledger("a05-sym");
    let real_work = base_ledger.work_dir.clone();
    let alias_root = root.join("alias-link");
    symlink(&real_work, &alias_root).expect("create symlinked work_dir alias");

    // Construct ledger through the symlinked alias path (simulates macOS /var/folders -> /private/var/folders)
    let mut aliased = RevisionLedger::new(
        "alias-session".into(),
        "Alias Session".into(),
        false,
        alias_root.join("source.wav"),
        alias_root.join("verify"),
        alias_root.clone(),
        alias_root.join("verify").join("dry-base.wav"),
        alias_root.join("verify").join("cues-base.json"),
    );
    aliased
        .persist_manifest()
        .expect("manifest persistence through symlinked root alias must succeed");
    let reloaded = RevisionLedger::load_from_manifest(&alias_root)
        .expect("manifest reload through symlinked root alias must succeed");
    assert_eq!(reloaded.id, "alias-session");

    // Symlink inside work_dir pointing outside work_dir must be rejected on persist_manifest
    let outside_secret = root.join("outside-secret.wav");
    write_minimal_valid_wav(&outside_secret, 48_000, &[0.1; 512]);
    let escape_link = real_work.join("escape.wav");
    symlink(&outside_secret, &escape_link).expect("create escaping symlink");
    aliased.record_pipeline_run("bad-pipe".into(), None, escape_link);
    let err = aliased
        .persist_manifest()
        .expect_err("symlink escaping work_dir must fail persist_manifest");
    assert_eq!(err.code, "PERSISTENCE_FAILED");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a17_eviction_deletes_only_unreferenced_files_preserves_shared_cues_and_bounds_tombstones() {
    let (root, mut ledger) = setup_disk_ledger("a17");
    ledger.max_runs = 2;
    let samples = vec![0.04_f32; 1200];

    // Create run-0 with a dedicated dry_wav and a shared cues.json that run-1 (Stage 2 edit) also uses.
    let r0_dir = ledger.work_dir.join("runs").join("r0");
    std::fs::create_dir_all(&r0_dir).unwrap();
    let r0_wav = r0_dir.join("dry.wav");
    let shared_cues = r0_dir.join("cues.json");
    write_minimal_valid_wav(&r0_wav, 48_000, &samples);
    write_minimal_valid_cues(&shared_cues, 48_000, 4800);
    ledger.record_cues_run("r0".into(), r0_wav.clone(), shared_cues.clone());

    let r1_dir = ledger.work_dir.join("runs").join("r1");
    std::fs::create_dir_all(&r1_dir).unwrap();
    let r1_wav = r1_dir.join("edited.wav");
    write_minimal_valid_wav(&r1_wav, 48_000, &samples);
    ledger.record_cues_run("r1".into(), r1_wav.clone(), shared_cues.clone());

    let r2_dir = ledger.work_dir.join("runs").join("r2");
    std::fs::create_dir_all(&r2_dir).unwrap();
    let r2_wav = r2_dir.join("dry2.wav");
    write_minimal_valid_wav(&r2_wav, 48_000, &samples);
    ledger.record_cues_run("r2".into(), r2_wav.clone(), ledger.cues_json.clone());

    // r0 was evicted: the private r0_wav must be deleted, while shared_cues (still referenced by r1) survives!
    assert!(
        !r0_wav.exists(),
        "evicted unreferenced dry.wav must be deleted from disk"
    );
    assert!(
        shared_cues.exists(),
        "cues.json shared by retained Stage 2 revision r1 must NOT be deleted"
    );
    assert!(r1_wav.exists());
    assert!(r2_wav.exists());

    // Push > MAX_EVICTED_TOMBSTONES revisions and confirm tombstones remain bounded.
    for i in 3..(MAX_EVICTED_TOMBSTONES + 20) {
        let dir = ledger.work_dir.join("runs").join(format!("r{i}"));
        std::fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("dry.wav");
        write_minimal_valid_wav(&wav, 48_000, &samples);
        ledger.record_cues_run(format!("r{i}"), wav, ledger.cues_json.clone());
    }
    assert!(ledger.evicted_cues_len() <= MAX_EVICTED_TOMBSTONES);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn ledger_normalizes_baseline_and_whitespace_ids_and_deduplicates_manifest_lru_orders() {
    let (root, mut ledger) = setup_disk_ledger("norm-dedup");
    ledger.max_runs = 2;
    let samples = vec![0.05_f32; 1200];

    let r1_dir = ledger.work_dir.join("runs").join("r1");
    let r2_dir = ledger.work_dir.join("runs").join("r2");
    std::fs::create_dir_all(&r1_dir).unwrap();
    std::fs::create_dir_all(&r2_dir).unwrap();
    let r1_wav = r1_dir.join("r1.wav");
    let r2_wav = r2_dir.join("r2.wav");
    write_minimal_valid_wav(&r1_wav, 48_000, &samples);
    write_minimal_valid_wav(&r2_wav, 48_000, &samples);

    // Padded run_id trims to canonical "r1" so check_expected_active_dry and restore find "r1".
    ledger.record_cues_run("  r1  ".into(), r1_wav.clone(), ledger.cues_json.clone());
    assert_eq!(ledger.active_dry_run_id(), Some("r1"));
    ledger
        .check_expected_active_dry(Some("r1"))
        .expect("trimmed active_dry_run_id matches r1");

    // Recording "baseline" or whitespace updates baseline paths instead of poisoning cues_runs.
    ledger.record_cues_run(
        "  baseline  ".into(),
        r2_wav.clone(),
        ledger.cues_json.clone(),
    );
    assert_eq!(ledger.active_dry_run_id(), None);
    assert_eq!(ledger.dry_wav, r2_wav);

    // Re-add "r2" so both "r1" and "r2" live in cues_runs, persist manifest, then inject duplicates into cues_order.
    ledger.record_cues_run("r2".into(), r2_wav.clone(), ledger.cues_json.clone());
    ledger.persist_manifest().expect("persist manifest");

    let manifest_path = ledger.work_dir.join(SESSION_MANIFEST_FILENAME);
    let mut json_val: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&manifest_path).unwrap()).unwrap();
    json_val["cues_order"] = serde_json::json!(["r1", "r1", "r1", "r2", "r2"]);
    std::fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&json_val).unwrap(),
    )
    .unwrap();

    let mut reloaded =
        RevisionLedger::load_from_manifest(&ledger.work_dir).expect("reload deduplicated manifest");
    reloaded.max_runs = 2;
    assert_eq!(reloaded.cues_order.len(), 2);
    assert!(r1_wav.exists() && r2_wav.exists());

    let _ = std::fs::remove_dir_all(&root);
}
