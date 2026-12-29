#![allow(clippy::unwrap_used, clippy::expect_used)]
#![forbid(unsafe_code)]
#![allow(unused_imports)]
use crate::config_and_json::{
    CraftRigRepoConfig, SEAL_TIER_FULL_NATIVE, SEAL_TIER_SANDBOX_HEADLESS, VerificationGateReceipt,
    check_release_seal_freshness, check_release_seal_freshness_with_policy,
    compute_per_crate_merkle_digests, default_retired_ui_member_tokens,
    evaluate_crate_hardening_progress, inspect_live_fleet_baton, inspect_pending_ingest_bite,
    load_verification_gate_receipt, save_verification_gate_receipt,
};
use crate::container_diet::{
    ContainerMemoryTelemetry, ManifestAdmissionPlan, build_clippy_invocations_for_manifest,
    build_headless_clippy_invocations_for_manifest, collect_manifest_rust_source_files,
    detect_manifest_rust_edition, detect_orphan_zero_dep_package_lock,
    order_manifests_heavy_git_last, package_json_has_zero_npm_deps, parse_cgroup_headroom_mib,
    plan_manifest_admission,
};
use crate::cruncher_and_scheduler::{
    CompileGear, DEFAULT_MARATHON_TARGET_SECS, GreenWitnessInputs, HardCardCruncher, HardSubstep,
    MarathonDirective, PriorityStageInputs, RecoveryDiagnosis, RigStageSummary, build_prompt_menu,
    build_prompt_menu_v04, build_prompt_menu_with_backlog, decide_priority_stage,
    evaluate_marathon_pacing, expected_cost_per_cleared_card, mint_machine_green_witness,
    mint_machine_green_witness_v06, optimal_tier_batch_size, validate_breaking_input_card,
};
use crate::discipline_compiler::{
    CompiledCorrectionPredicate, DisciplineCartridge, audit_workspace_against_discipline,
    discover_discipline_archaeology,
};
use crate::lexer_and_tidy::{
    DeadCodeClass, SymbolNode, audit_spoke_ceilings_and_sideways_web,
    classify_graph_dead_and_zombie_code, scan_rust_source_balanced,
    scan_workspace_dead_code_candidates, verify_ui_doorknobs_balanced,
};
use crate::sha256::{merkle_tree_hex, sha256_hex};
use crate::ui_contract_referee::{
    UiContractViolationKind, audit_ui_contracts_and_cross_crate_wiring,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

#[test]
fn v03_single_stage_prompt_menu_targets_full_stages_and_monoliths() {
    let menu = build_prompt_menu_with_backlog(
        &RigStageSummary::ConvergedGreen,
        0,
        2,
        Some("apps/vectracraft-gpui/src/panels.rs (2150L)"),
    );
    assert!(menu[0].headline.contains("panels.rs (2150L)"));
    assert!(menu[2].badge.contains("RELEASE SEAL"));
}

#[test]
fn v04_dedicated_test_spokes_skip_banned_unwrap_while_prod_files_get_caught() {
    let cartridge = DisciplineCartridge {
        profile_id: "storytold-pure-rust-artcraft".to_string(),
        philosophy_summary: "Zero non-test unwrap/expect.".to_string(),
        forbidden_file_suffixes: vec![".py".to_string()],
        banned_prod_patterns: vec![".unwrap(".to_string(), ".expect(".to_string()],
        forbidden_layer_imports: Vec::new(),
        human_sensory_gates: Vec::new(),
    };
    let paths = vec![
        "crates/vc-reperform/src/scvec_v2_engine/tests.rs".to_string(),
        "vectracraft-mono/src/reperform/source_regen_tests_ext.rs".to_string(),
        "crates/vc-reperform/src/clean_prod.rs".to_string(),
        "crates/vc-reperform/src/leaky_prod.rs".to_string(),
    ];
    let mut scanned = BTreeMap::new();
    scanned.insert(
        paths[0].clone(),
        scan_rust_source_balanced("fn test_helper() { let _ = Some(1).unwrap(); }"),
    );
    scanned.insert(
        paths[1].clone(),
        scan_rust_source_balanced("fn ext_helper() { let _ = Some(2).expect(\"ok\"); }"),
    );
    scanned.insert(
        paths[2].clone(),
        scan_rust_source_balanced("pub fn safe_add(a: i32) -> i32 { a.saturating_add(1) }"),
    );
    scanned.insert(
        paths[3].clone(),
        scan_rust_source_balanced("pub fn crashy() -> i32 { Some(4).unwrap() }"),
    );
    let rep = audit_workspace_against_discipline(&cartridge, &paths, &scanned, &[]);
    assert_eq!(rep.banned_pattern_hits.len(), 1);
    assert_eq!(
        rep.banned_pattern_hits[0].0,
        "crates/vc-reperform/src/leaky_prod.rs"
    );
}

#[test]
fn v04_unverified_seal_blocks_premature_converged_green_until_receipt_matches_merkle() {
    let live_merkle = sha256_hex(b"commit_b6964ce_with_gpui_edit");
    let stale_merkle = sha256_hex(b"older_commit");
    let stale_rec = VerificationGateReceipt {
        verified_tree_merkle_sha256: stale_merkle.clone(),
        in_progress_tree_merkle_sha256: stale_merkle,
        verification_tier: SEAL_TIER_FULL_NATIVE.to_string(),
        completed_gate_steps: vec!["manifest:Cargo.toml".to_string()],
        headless_clutch_manifests: Vec::new(),
        deferred_native_gui_manifests: Vec::new(),
        checked_manifests_count: 5,
        cargo_deny_verified: true,
        node_verifiers_count: 4,
    };

    assert!(check_release_seal_freshness(Some(&stale_rec), &live_merkle, false).is_some());
    let reason_b = check_release_seal_freshness(Some(&stale_rec), &live_merkle, true);
    assert!(reason_b.is_some());

    let stage = decide_priority_stage(&PriorityStageInputs {
        active_interrupt: None,
        discipline_violations: 0,
        pending_doorknobs: 0,
        hard_web_violations: 0,
        unread_rooms: 0,
        open_easy: 0,
        open_medium: 0,
        next_hard_card: None,
        dead_candidates: 0,
        unverified_seal_reason: reason_b,
        container_ram_mib: 4096.0,
    });
    assert!(matches!(
        stage,
        RigStageSummary::FinalWorkspaceVerificationAndSeal { .. }
    ));
    let pacing = evaluate_marathon_pacing(12 * 60, DEFAULT_MARATHON_TARGET_SECS, 3200.0, &stage);
    assert!(matches!(
        pacing,
        MarathonDirective::AutoChainNextSlot1InSameTurn { .. }
    ));

    let fresh_rec = VerificationGateReceipt {
        verified_tree_merkle_sha256: live_merkle.clone(),
        in_progress_tree_merkle_sha256: live_merkle.clone(),
        ..stale_rec
    };
    assert_eq!(
        check_release_seal_freshness(Some(&fresh_rec), &live_merkle, true),
        None
    );
}

#[test]
fn v04_per_crate_merkle_hardening_ledger_tracks_progress_and_invalidates_on_edit() {
    let roots = vec![
        "crates/vc-qa".to_string(),
        "crates/vc-reperform".to_string(),
        "crates/vc-codec".to_string(),
    ];
    let mut files = BTreeMap::new();
    files.insert("crates/vc-qa/src/lib.rs".to_string(), sha256_hex(b"qa_v1"));
    files.insert(
        "crates/vc-reperform/src/lib.rs".to_string(),
        sha256_hex(b"rep_v1"),
    );
    files.insert(
        "crates/vc-codec/src/lib.rs".to_string(),
        sha256_hex(b"codec_v1"),
    );

    let merkles = compute_per_crate_merkle_digests(&roots, &files);
    let mut ledger = BTreeMap::new();
    ledger.insert("crates/vc-qa".to_string(), merkles["crates/vc-qa"].clone());
    ledger.insert(
        "crates/vc-reperform".to_string(),
        merkles["crates/vc-reperform"].clone(),
    );

    let (done, total, next_c) = evaluate_crate_hardening_progress(&roots, &merkles, &ledger);
    assert_eq!((done, total), (2, 3));
    assert_eq!(next_c.as_deref(), Some("crates/vc-codec"));

    let menu = build_prompt_menu_v04(
        &RigStageSummary::ConvergedGreen,
        0,
        0,
        None,
        next_c.as_deref(),
        (done, total),
    );
    assert!(menu[1].headline.contains("crates/vc-codec"));
    assert!(
        menu[1]
            .copy_paste_prompt
            .contains("record-crate-hardened --crate crates/vc-codec")
    );

    files.insert(
        "crates/vc-qa/src/lib.rs".to_string(),
        sha256_hex(b"qa_v2_edited"),
    );
    let merkles_after = compute_per_crate_merkle_digests(&roots, &files);
    let (done2, total2, next_c2) =
        evaluate_crate_hardening_progress(&roots, &merkles_after, &ledger);
    assert_eq!((done2, total2), (1, 3));
    assert_eq!(next_c2.as_deref(), Some("crates/vc-qa"));
}

#[test]
fn v05_heavy_git_last_scheduler_places_craft_rig_first_and_gpui_last() {
    let tmp = std::env::temp_dir().join(format!("craftrig_v05_ord_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let unordered = vec![
        "Cargo.toml".to_string(),
        "apps/vectracraft-gpui/Cargo.toml".to_string(),
        "src-tauri/Cargo.toml".to_string(),
        "research/vectracraft-causal-lab/Cargo.toml".to_string(),
        "craft-rig/Cargo.toml".to_string(),
    ];
    let ordered = order_manifests_heavy_git_last(&tmp, &unordered);
    assert_eq!(ordered[0], "craft-rig/Cargo.toml");
    assert_eq!(ordered[1], "Cargo.toml");
    assert_eq!(ordered[2], "research/vectracraft-causal-lab/Cargo.toml");
    assert_eq!(ordered[3], "src-tauri/Cargo.toml");
    assert_eq!(ordered[4], "apps/vectracraft-gpui/Cargo.toml");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn v05_gui_clippy_selector_skips_double_test_compile_when_gui_has_no_tests() {
    let tmp = std::env::temp_dir().join(format!("craftrig_v05_gui_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("src-tauri/src")).unwrap();
    fs::write(tmp.join("src-tauri/src/lib.rs"), "pub fn boot() {}\n").unwrap();

    fs::create_dir_all(tmp.join("apps/vectracraft-gpui/src")).unwrap();
    fs::write(
        tmp.join("apps/vectracraft-gpui/src/lib.rs"),
        "pub fn ui() {}\n#[cfg(test)] mod t { #[test] fn ok() {} }\n",
    )
    .unwrap();

    let tauri_inv = build_clippy_invocations_for_manifest(&tmp, "src-tauri/Cargo.toml");
    assert_eq!(tauri_inv.len(), 1);
    assert!(tauri_inv[0].1.contains(&"--no-deps".to_string()));
    assert!(!tauri_inv[0].1.contains(&"--all-targets".to_string()));

    let tauri_headless =
        build_headless_clippy_invocations_for_manifest(&tmp, "src-tauri/Cargo.toml");
    assert_eq!(tauri_headless.len(), 1);
    assert!(
        tauri_headless[0]
            .1
            .contains(&"--no-default-features".to_string())
    );

    let gpui_inv = build_clippy_invocations_for_manifest(&tmp, "apps/vectracraft-gpui/Cargo.toml");
    assert_eq!(gpui_inv.len(), 2);
    assert!(!gpui_inv[0].1.contains(&"--tests".to_string()));
    assert!(gpui_inv[1].1.contains(&"--tests".to_string()));

    let core_inv = build_clippy_invocations_for_manifest(&tmp, "Cargo.toml");
    assert_eq!(core_inv.len(), 1);
    assert!(core_inv[0].1.contains(&"--all-targets".to_string()));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn v05_incremental_receipt_resumes_completed_manifests_and_invalidates_on_edit() {
    let tmp = std::env::temp_dir().join(format!("craftrig_v05_rec_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let rec_path = tmp.join("VERIFICATION_GATE_RECEIPT.json");

    let merkle_a = sha256_hex(b"workspace_state_a");
    let merkle_b = sha256_hex(b"workspace_state_b_edited");

    let partial = VerificationGateReceipt {
        verified_tree_merkle_sha256: String::new(),
        in_progress_tree_merkle_sha256: merkle_a.clone(),
        verification_tier: SEAL_TIER_SANDBOX_HEADLESS.to_string(),
        completed_gate_steps: vec![
            "manifest:craft-rig/Cargo.toml".to_string(),
            "manifest:Cargo.toml".to_string(),
            "manifest:src-tauri/Cargo.toml".to_string(),
        ],
        headless_clutch_manifests: vec!["src-tauri/Cargo.toml".to_string()],
        deferred_native_gui_manifests: Vec::new(),
        checked_manifests_count: 3,
        cargo_deny_verified: false,
        node_verifiers_count: 0,
    };
    save_verification_gate_receipt(&rec_path, &partial).unwrap();

    let loaded = load_verification_gate_receipt(&rec_path).unwrap();
    let status_reason = check_release_seal_freshness(Some(&loaded), &merkle_a, true);
    assert!(status_reason.unwrap().contains("3 step(s) saved at HEAD"));
    assert_eq!(loaded.reusable_steps_for_merkle(&merkle_a).len(), 3);
    assert!(loaded.reusable_steps_for_merkle(&merkle_b).is_empty());

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn v05_cgroup_v2_headroom_parser_handles_capped_and_unbounded_limits() {
    let four_gib = (4_u128 * 1024 * 1024 * 1024).to_string();
    let three_gib = (3_u128 * 1024 * 1024 * 1024).to_string();
    let rem = parse_cgroup_headroom_mib(Some(&four_gib), Some(&three_gib)).unwrap();
    assert!((rem - 1024.0).abs() < 0.01);
    assert_eq!(
        parse_cgroup_headroom_mib(Some("max\n"), Some("1048576")),
        None
    );
}

#[test]
fn v05_orphan_zero_dep_package_lock_detector_catches_bun_frozen_lockfile_collision() {
    assert!(package_json_has_zero_npm_deps(
        r#"{"name":"vectracraft","private":true,"scripts":{"verify":"node scripts/a.mjs"}}"#
    ));
    assert!(!package_json_has_zero_npm_deps(
        r#"{"name":"app","dependencies":{"zod":"^3.0.0"}}"#
    ));

    let tmp = std::env::temp_dir().join(format!("craftrig_v05_pkg_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fs::write(
        tmp.join("package.json"),
        r#"{"name":"vectracraft","scripts":{"test":"node a.mjs"}}"#,
    )
    .unwrap();
    fs::write(tmp.join("package-lock.json"), r#"{"lockfileVersion":3}"#).unwrap();

    assert!(detect_orphan_zero_dep_package_lock(&tmp).is_some());
    fs::remove_file(tmp.join("package-lock.json")).unwrap();
    assert!(detect_orphan_zero_dep_package_lock(&tmp).is_none());

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn v06_ui_contract_referee_catches_gpui_stateful_div_id_return_and_allows_wrapped_child() {
    let mut files = BTreeMap::new();
    files.insert(
        "apps/vectracraft-gpui/src/volume_v_spokes.rs".to_string(),
        scan_rust_source_balanced(
            r#"
                pub fn broken_card() -> gpui::Div {
                    div().id("first-launch-vcsal-clickwrap-card").flex()
                }
                pub fn broken_via_local() -> Div {
                    let card = div().id("local-id");
                    card
                }
                pub fn clean_wrapped_card() -> gpui::Div {
                    div().size_full().child(div().id("first-launch-vcsal-clickwrap-card"))
                }
                "#,
        ),
    );

    let rep = audit_ui_contracts_and_cross_crate_wiring(&files, "apps/vectracraft-gpui/src", &[]);
    assert_eq!(rep.violations.len(), 2);
    assert!(rep.violations.iter().any(|v| {
        v.kind == UiContractViolationKind::GpuiStatefulDivReturnMismatch
            && v.subject == "broken_card"
    }));
    assert!(rep.violations.iter().any(|v| {
        v.kind == UiContractViolationKind::GpuiStatefulDivReturnMismatch
            && v.subject == "broken_via_local"
    }));
}

#[test]
fn v06_ui_contract_referee_catches_retired_tokens_missing_struct_fields_and_broken_imports() {
    let mut files = BTreeMap::new();
    files.insert(
        "crates/vc-codec/src/lib.rs".to_string(),
        scan_rust_source_balanced(
            r#"
                pub struct SplicedStereoChunk<'a> {
                    pub frame_offset: usize,
                    pub frames: usize,
                    pub band_left: &'a [Vec<f32>],
                    pub band_right: &'a [Vec<f32>],
                }
                pub mod nested_mod {
                    pub struct NestedItem;
                }
                pub fn active_decoder() {}
                "#,
        ),
    );
    files.insert(
            "apps/vectracraft-gpui/src/volume_v_intent_spokes.rs".to_string(),
            scan_rust_source_balanced(
                r#"
                use vc_codec::{nested_mod::{self, NestedItem}, SplicedStereoChunk, ghost_deleted_fn};
                pub fn audition(chunk: &vc_codec::SplicedStereoChunk<'_>) -> usize {
                    let _bad = chunk.non_existent_band_field;
                    let _old = chunk.reconstructed_left;
                    chunk.frames
                }
                "#,
            ),
        );

    let rep = audit_ui_contracts_and_cross_crate_wiring(
        &files,
        "apps/vectracraft-gpui/src",
        &default_retired_ui_member_tokens(),
    );
    assert_eq!(rep.violations.len(), 3);
    assert!(
        !rep.violations
            .iter()
            .any(|v| v.subject.contains("nested_mod"))
    );
    assert!(rep.violations.iter().any(|v| {
        v.kind == UiContractViolationKind::BrokenCrossCrateSymbolImport
            && v.subject == "vc_codec::ghost_deleted_fn"
    }));
    assert!(rep.violations.iter().any(|v| {
        v.kind == UiContractViolationKind::RetiredOrUnknownStructFieldAccess
            && v.subject == "chunk.non_existent_band_field"
    }));
    assert!(rep.violations.iter().any(|v| {
        v.kind == UiContractViolationKind::RetiredOrUnknownStructFieldAccess
            && v.subject == ".reconstructed_left"
    }));
}

#[test]
fn v06_non_overlapping_retired_token_deduplicates_typed_struct_projection() {
    let mut files = BTreeMap::new();
    files.insert(
        "crates/vc-codec/src/lib.rs".to_string(),
        scan_rust_source_balanced("pub struct SplicedStereoChunk { pub frames: usize }"),
    );
    files.insert(
        "apps/vectracraft-gpui/src/panel.rs".to_string(),
        scan_rust_source_balanced(
            "pub fn check(c: &vc_codec::SplicedStereoChunk) { let _x = c.reconstructed_right; }",
        ),
    );
    let rep = audit_ui_contracts_and_cross_crate_wiring(
        &files,
        "apps/vectracraft-gpui/src",
        &default_retired_ui_member_tokens(),
    );
    assert_eq!(rep.violations.len(), 1);
    assert_eq!(rep.violations[0].subject, ".reconstructed_right");
}

#[test]
fn v06_hardware_admission_controller_routes_4gib_sandbox_vs_16gib_host_and_ci() {
    let tmp = std::env::temp_dir().join(format!("craftrig_v06_adm_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("src-tauri")).unwrap();
    fs::create_dir_all(tmp.join("apps/vectracraft-gpui")).unwrap();

    fs::write(
            tmp.join("src-tauri/Cargo.toml"),
            "[package]\nname = \"vc-tauri\"\nedition = \"2024\"\n[features]\ndefault = [\"tauri-native\"]\ntauri-native = [\"dep:tauri\", \"dep:tauri-build\"]\n[dependencies]\ntauri = { version = \"2\", optional = true }\n[build-dependencies]\ntauri-build = { version = \"2\", optional = true }\n",
        )
        .unwrap();
    fs::write(
            tmp.join("apps/vectracraft-gpui/Cargo.toml"),
            "[package]\nname = \"vectracraft-gpui\"\nedition = \"2024\"\n[dependencies]\ngpui = { git = \"https://github.com/zed-industries/zed\", package = \"gpui\" }\n",
        )
        .unwrap();

    let sandbox_4g = ContainerMemoryTelemetry {
        total_mib: 4096.0,
        proc_avail_mib: 2200.0,
        shmem_mib: 850.0,
        cgroup_headroom_mib: Some(2200.0),
        effective_avail_mib: 2200.0,
    };
    let host_16g = ContainerMemoryTelemetry {
        total_mib: 16384.0,
        proc_avail_mib: 11000.0,
        shmem_mib: 120.0,
        cgroup_headroom_mib: None,
        effective_avail_mib: 11000.0,
    };

    assert_eq!(
        plan_manifest_admission(&tmp, "Cargo.toml", sandbox_4g, false, false),
        ManifestAdmissionPlan::FullNativeAllTargets
    );
    assert!(matches!(
        plan_manifest_admission(&tmp, "src-tauri/Cargo.toml", sandbox_4g, false, false),
        ManifestAdmissionPlan::HeadlessCargoNoDefaultFeatures { .. }
    ));
    assert!(matches!(
        plan_manifest_admission(
            &tmp,
            "apps/vectracraft-gpui/Cargo.toml",
            sandbox_4g,
            false,
            false
        ),
        ManifestAdmissionPlan::SandboxDeferredDirectRustfmtAndContractOnly { .. }
    ));
    assert_eq!(
        plan_manifest_admission(
            &tmp,
            "apps/vectracraft-gpui/Cargo.toml",
            host_16g,
            true,
            false
        ),
        ManifestAdmissionPlan::FullNativeGuiShell
    );
    assert_eq!(
        plan_manifest_admission(
            &tmp,
            "apps/vectracraft-gpui/Cargo.toml",
            sandbox_4g,
            false,
            true
        ),
        ManifestAdmissionPlan::FullNativeGuiShell
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn v06_direct_rustfmt_collector_finds_sources_without_invoking_cargo_metadata() {
    let tmp = std::env::temp_dir().join(format!("craftrig_v06_fmt_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("apps/vectracraft-gpui/src")).unwrap();
    fs::write(
        tmp.join("apps/vectracraft-gpui/Cargo.toml"),
        "[package]\nname = \"gpui-app\"\nedition = \"2024\"\n",
    )
    .unwrap();
    fs::write(tmp.join("apps/vectracraft-gpui/build.rs"), "fn main() {}\n").unwrap();
    fs::write(
        tmp.join("apps/vectracraft-gpui/src/main.rs"),
        "fn main() {}\n",
    )
    .unwrap();

    assert_eq!(
        detect_manifest_rust_edition(&tmp, "apps/vectracraft-gpui/Cargo.toml"),
        "2024"
    );
    let collected = collect_manifest_rust_source_files(&tmp, "apps/vectracraft-gpui/Cargo.toml");
    assert_eq!(collected.len(), 2);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn v06_two_tier_receipt_seals_sandbox_tier_and_enforces_full_native_when_required() {
    let tmp = std::env::temp_dir().join(format!("craftrig_v06_tier_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let rec_path = tmp.join("VERIFICATION_GATE_RECEIPT.json");
    let merkle = sha256_hex(b"head_commit_v06");

    let sandbox_rec = VerificationGateReceipt {
        verified_tree_merkle_sha256: merkle.clone(),
        in_progress_tree_merkle_sha256: merkle.clone(),
        verification_tier: SEAL_TIER_SANDBOX_HEADLESS.to_string(),
        completed_gate_steps: vec![
            "manifest:Cargo.toml".to_string(),
            "manifest:src-tauri/Cargo.toml".to_string(),
            "manifest:apps/vectracraft-gpui/Cargo.toml".to_string(),
        ],
        headless_clutch_manifests: vec!["src-tauri/Cargo.toml".to_string()],
        deferred_native_gui_manifests: vec!["apps/vectracraft-gpui/Cargo.toml".to_string()],
        checked_manifests_count: 3,
        cargo_deny_verified: true,
        node_verifiers_count: 4,
    };
    save_verification_gate_receipt(&rec_path, &sandbox_rec).unwrap();
    let loaded = load_verification_gate_receipt(&rec_path).unwrap();

    // Inside 4 GiB sandbox (`require_full_native = false`), sandbox seal is valid at HEAD!
    assert_eq!(
        check_release_seal_freshness_with_policy(Some(&loaded), &merkle, true, false),
        None
    );
    // Under `--require-full-native` (`16 GiB` CI), deferred/headless GUI steps must run natively!
    assert!(check_release_seal_freshness_with_policy(Some(&loaded), &merkle, true, true).is_some());
    let reusable_for_ci = loaded.reusable_steps_for_merkle_with_policy(&merkle, true);
    assert_eq!(reusable_for_ci, vec!["manifest:Cargo.toml".to_string()]);

    let _ = fs::remove_dir_all(&tmp);
}
