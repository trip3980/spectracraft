#![allow(clippy::unwrap_used, clippy::expect_used)]
#![forbid(unsafe_code)]
//! CraftRig `v0.9` Unit Tests: Continuous 1-Hour (`< 4 GiB` RAM) Pacing, Master Completion
//! Thermometer, 227-Receipt Reconciliation, Locked-Oracle Tamper Rejection, Non-Zero Partial-Slice
//! Exit Code (`75`), Rotating Untracked Monolith Guidance, and Native `egui 0.36` `< 4 GiB` Admission.

use crate::container_diet::{
    ContainerMemoryTelemetry, ManifestAdmissionPlan, build_native_gui_test_invocation_for_manifest,
    is_egui_native_ui_manifest, plan_manifest_admission,
};
use crate::cruncher_and_scheduler::{
    DEFAULT_MARATHON_TARGET_SECS, GreenWitnessInputs, MarathonDirective, RigStageSummary,
    SINGLE_STAGE_SANDBOX_TARGET_SECS, build_prompt_menu_v09, evaluate_marathon_pacing_v09,
    mint_machine_green_witness_v06,
};
use crate::master_completion_ledger::{
    ContinuousPhaseAssignment, EXIT_CODE_PARTIAL_SLICE_INCOMPLETE, MasterLedgerInputs,
    compute_live_oracle_sha256, compute_master_completion_report, read_locked_oracle_sha256,
    write_master_ledger_and_hourly_session_report, write_oracle_lock_file,
};
use crate::sandbox_scoreboard::{
    SandboxScoreboardExtrasV08, SandboxScoreboardSnapshot, render_cloud_build_scoreboard_html_v09,
};
use crate::shopkeeper_and_clipboard::{ClipboardWalkState, plan_shopkeeper_upkeep_shift_v09};
use std::collections::BTreeMap;
use std::env;
use std::fs;

#[test]
fn v09_egui_036_manifest_admitted_for_full_native_compile_and_kittest_under_4gib_ram() {
    let tmp = env::temp_dir().join(format!("craftrig_v09_egui_adm_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("apps/vectracraft-native/src")).unwrap();
    fs::write(
        tmp.join("apps/vectracraft-native/Cargo.toml"),
        "[package]\nname = \"vectracraft-native\"\nedition = \"2024\"\n[dependencies]\negui = \"0.36\"\neframe = \"0.36\"\n[dev-dependencies]\negui_kittest = \"0.36\"\n",
    )
    .unwrap();
    fs::write(
        tmp.join("apps/vectracraft-native/src/main.rs"),
        "fn main() {}\n#[cfg(test)]\nmod t { #[test] fn click_ui() {} }\n",
    )
    .unwrap();

    assert!(is_egui_native_ui_manifest(
        &tmp,
        "apps/vectracraft-native/Cargo.toml"
    ));

    let sandbox_4gib = ContainerMemoryTelemetry {
        total_mib: 3960.0,
        proc_avail_mib: 2450.0,
        shmem_mib: 120.0,
        cgroup_headroom_mib: Some(2400.0),
        effective_avail_mib: 2400.0,
    };
    let adm = plan_manifest_admission(
        &tmp,
        "apps/vectracraft-native/Cargo.toml",
        sandbox_4gib,
        false,
        false,
    );
    assert_eq!(adm, ManifestAdmissionPlan::FullNativeGuiShell);

    let gui_test =
        build_native_gui_test_invocation_for_manifest(&tmp, "apps/vectracraft-native/Cargo.toml")
            .expect("egui manifest with #[test] emits native test invocation");
    assert!(gui_test.1.contains(&"test".to_string()));
    assert!(gui_test.1.contains(&"--test-threads=1".to_string()));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn v09_continuous_1h_pacer_keeps_crunching_past_30m_when_backlog_debt_remains() {
    assert_eq!(EXIT_CODE_PARTIAL_SLICE_INCOMPLETE, 75);

    // At minute 28 (1,680s / 3,300s), primary stage sealed green, 42 backlog items left -> KEEP CRUNCHING!
    let dir_28m = evaluate_marathon_pacing_v09(
        28 * 60,
        SINGLE_STAGE_SANDBOX_TARGET_SECS,
        2500.0,
        &RigStageSummary::ConvergedGreen,
        42,
    );
    assert!(matches!(
        dir_28m,
        MarathonDirective::AutoChainNextSlot1InSameTurn {
            elapsed_secs: 1680,
            remaining_secs: 1620,
            ..
        }
    ));

    // At minute 49 (within 8m final seal reserve of 55m target) -> YIELD CLEANLY FOR FINAL SEAL!
    let dir_49m = evaluate_marathon_pacing_v09(
        49 * 60,
        SINGLE_STAGE_SANDBOX_TARGET_SECS,
        2500.0,
        &RigStageSummary::ConvergedGreen,
        42,
    );
    assert_eq!(
        dir_49m,
        MarathonDirective::YieldConvergedGreen {
            elapsed_secs: 49 * 60
        }
    );

    // When remaining backlog debt reaches 0 at minute 25 -> YIELD 100% ZERO-DEBT GREEN!
    let dir_zero_debt = evaluate_marathon_pacing_v09(
        25 * 60,
        DEFAULT_MARATHON_TARGET_SECS,
        2500.0,
        &RigStageSummary::ConvergedGreen,
        0,
    );
    assert_eq!(
        dir_zero_debt,
        MarathonDirective::YieldConvergedGreen {
            elapsed_secs: 25 * 60
        }
    );
}

#[test]
fn v09_oracle_lock_catches_tampering_and_shopkeeper_rotates_untracked_files_truthfully() {
    let tmp = env::temp_dir().join(format!("craftrig_v09_oracle_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("docs/patrol_checkpoints")).unwrap();
    fs::write(
        tmp.join("STATE.json"),
        "{\"v18_human_listening\": \"PENDING\"}\n",
    )
    .unwrap();
    fs::write(tmp.join("docs/MATH_SPEC.md"), "## Law 1\n").unwrap();
    for idx in 1..=5 {
        fs::write(
            tmp.join(format!("docs/patrol_checkpoints/ticket_000{idx}.json")),
            "{\"sealed\": true}\n",
        )
        .unwrap();
    }

    let anchors = vec!["STATE.json".to_string(), "docs/MATH_SPEC.md".to_string()];
    let locked_sha = write_oracle_lock_file(&tmp, &anchors).unwrap();
    assert_eq!(read_locked_oracle_sha256(&tmp), Some(locked_sha.clone()));

    // Mutate STATE.json without re-locking -> mint_machine_green_witness_v06 MUST reject!
    fs::write(
        tmp.join("STATE.json"),
        "{\"v18_human_listening\": \"TAMPERED\"}\n",
    )
    .unwrap();
    let tampered_live = compute_live_oracle_sha256(&tmp, &anchors);
    assert_ne!(tampered_live, locked_sha);
    let err = mint_machine_green_witness_v06(
        &GreenWitnessInputs {
            tree_merkle_sha256: "a".repeat(64).as_str(),
            live_oracle_sha256: &tampered_live,
            locked_oracle_sha256: &locked_sha,
            discipline_violations: 0,
            missing_enforced_doorknobs: 0,
            dead_shim_files: 0,
            hard_topology_violations: 0,
            open_defect_cards: 0,
            unread_rooms: 0,
        },
        0,
    )
    .unwrap_err();
    assert!(err.contains("ORACLE_TAMPER_REJECTED"));

    // Untracked >1200L test file rotation + truthful budget guidance
    let mut counts = BTreeMap::new();
    counts.insert(
        "vectracraft-mono/tests/acoustic_fundamental_regressions.rs".to_string(),
        1649,
    );
    counts.insert("vectracraft-mono/src/session_ledger.rs".to_string(), 1475);
    counts.insert("crates/vc-core/src/clean.rs".to_string(), 420);

    let mut budgets = BTreeMap::new();
    budgets.insert("vectracraft-mono/src/session_ledger.rs".to_string(), 1475);

    let plan1 = plan_shopkeeper_upkeep_shift_v09(&[], &counts, 1200, 0, 0, 0, 0, &[]);
    let peel1 = plan1.single_chunk_peel.as_ref().unwrap();
    assert_eq!(
        peel1.target_file,
        "vectracraft-mono/tests/acoustic_fundamental_regressions.rs"
    );
    let untracked_guidance = peel1.budget_ratchet_guidance(false, 1200);
    assert!(untracked_guidance.contains("not listed in `grandfathered_line_budgets`"));

    // Rotate past acoustic_fundamental_regressions.rs -> picks session_ledger.rs next!
    let rotated = vec!["vectracraft-mono/tests/acoustic_fundamental_regressions.rs".to_string()];
    let plan2 = plan_shopkeeper_upkeep_shift_v09(&[], &counts, 1200, 0, 0, 0, 0, &rotated);
    let peel2 = plan2.single_chunk_peel.as_ref().unwrap();
    assert_eq!(peel2.target_file, "vectracraft-mono/src/session_ledger.rs");
    let tracked_guidance = peel2.budget_ratchet_guidance(true, 1200);
    assert!(tracked_guidance.contains(
        "Remove `vectracraft-mono/src/session_ledger.rs` from `grandfathered_line_budgets`"
    ));

    // MasterCompletionReport + SESSION_REPORT.md + Scoreboard v0.9 thermometer
    let rep = compute_master_completion_report(&MasterLedgerInputs {
        repo_root: &tmp,
        workspace_line_counts: &counts,
        soft_warn_lines: 1200,
        grandfathered_budgets: &budgets,
        active_open_tickets: 0,
        unread_400l_rooms: 0,
        discipline_and_ui_violations: 0,
        dead_code_candidates: 0,
        hardened_done: 17,
        hardened_total: 17,
        next_unhardened_crate: None,
        unverified_seal_reason: None,
        deferred_gui_count: 0,
        recently_peeled_files: &[],
    });
    assert_eq!(rep.archived_patrol_receipt_count, 5);
    assert_eq!(rep.oversized_files.len(), 2);
    assert!(rep.estimated_one_hour_shifts_remaining >= 1);
    assert!(matches!(
        rep.next_continuous_phase,
        ContinuousPhaseAssignment::Phase5MultiSpokeMonolithBurnDown { .. }
    ));

    write_master_ledger_and_hourly_session_report(&tmp, &rep, 1800, 3300, 2500, 4096, &rotated)
        .unwrap();
    let session_md = fs::read_to_string(tmp.join("craft-rig/SESSION_REPORT.md")).unwrap();
    assert!(session_md.contains("Estimated Time to 100% Clean"));
    assert!(session_md.contains("archived historical patrol receipts"));

    let hdr = rep.prompt_progress_header();
    let menu9 = build_prompt_menu_v09(
        &RigStageSummary::ConvergedGreen,
        0,
        rep.oversized_files.len(),
        Some("vectracraft-mono/tests/acoustic_fundamental_regressions.rs (1649L)"),
        None,
        (17, 17),
        &ClipboardWalkState::default(),
        Some(&plan1),
        Some(&hdr),
        Some(&budgets),
        1200,
    );
    assert!(menu9[0].copy_paste_prompt.contains("[MASTER PROGRESS:"));
    assert!(menu9[0].copy_paste_prompt.contains("next-bite"));
    assert!(
        !menu9[0]
            .copy_paste_prompt
            .contains("NEVER chain a second major stage")
    );

    let snap = SandboxScoreboardSnapshot {
        project_name: "vectracraft-vx".to_string(),
        discipline_profile_id: "storytold-pure-rust-artcraft".to_string(),
        rust_files_count: 300,
        total_rust_lines: 210_000,
        seal_verified_at_head: true,
        verification_tier: "FULL_NATIVE_HOST_SEAL".to_string(),
        seal_status_detail: "All steps green".to_string(),
        seal_merkle_short: "1234567890abcdef".to_string(),
        tree_merkle_short: "abcdef1234567890".to_string(),
        completed_gate_steps: 7,
        headless_clutch_manifests: Vec::new(),
        deferred_gui_manifests: Vec::new(),
        hardened_done: 17,
        hardened_total: 17,
        next_unhardened_crate: "ALL_HARDENED_AT_HEAD".to_string(),
        crate_rows: Vec::new(),
        unread_400l_rooms: 0,
        open_easy: 0,
        open_medium: 0,
        open_hard: 0,
        discipline_violations: 0,
        ui_contract_violations: 0,
        doorknobs_wired: 51,
        doorknobs_total: 51,
        mem_avail_mib: 2500,
        mem_total_mib: 4096,
        shmem_mib: 120,
    };
    let html = render_cloud_build_scoreboard_html_v09(
        &snap,
        &SandboxScoreboardExtrasV08::default(),
        Some(&rep),
    );
    assert!(html.contains("Master Progress to 100% Zero-Debt Clean:"));
    assert!(html.contains("SEAL VERIFIED AT HEAD (100% NATIVE COMPILED)"));

    let _ = fs::remove_dir_all(&tmp);
}
