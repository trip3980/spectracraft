// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Unit tests for `CraftRig v1.4.0`: Stage-1 Passive Friction Telemetry, Pre-Gate OOM Markers,
//! Rust-Aware Two-Tier 64-Bit `FNV-1a` Normalization, Monotonic Progress vs. Cycle Detection,
//! `/tmp` -> `/var/tmp` Scratch Disk Guard, Merkle-Locked Read-Only Slot `[7]` Report Generation,
//! and Stateless 4-Phase Oversized-Prompt Cassette Interception.

use crate::cli_v13_telemetry_and_cassette::build_menu_slot_7_friction_entry;
use crate::config_and_json::CraftRigRepoConfig;
use crate::friction_report_renderer::generate_readonly_rig_refinement_report;
use crate::friction_telemetry::{
    ByteCliffZone, FrictionReceipt, RIG_REFINEMENT_REPORT_REL, begin_in_flight_gate_marker,
    cluster_receipts_by_engineering_drag, compute_total_engineering_drag_secs,
    evaluate_and_persist_ticket_progress, fnv1a_64, inspect_rs_file_geometry,
    is_benign_command_outcome, load_all_friction_receipts, lookup_dormant_known_pattern,
    normalize_diagnostic_two_tier, reap_orphaned_in_flight_marker,
    resolve_safe_disk_backed_target_dir, write_atomic_friction_receipt,
};
use crate::prompt_cassette_interceptor::{
    CassettePhase, discover_oversized_inbox_prompt, slice_and_reconcile_prompt_cassette,
};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn unique_scratch_repo(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("craftrig_v14_test_{tag}_{nanos}"));
    let _ = fs::create_dir_all(dir.join("crates/demo/src"));
    dir
}

#[test]
fn benign_signal_allowlist_filters_yields_ripgrep_and_git_diff_only() {
    let rg_args = vec!["forbidden_token".to_string(), "crates/".to_string()];
    assert!(is_benign_command_outcome(
        "rg",
        &rg_args,
        Some(1),
        "ripgrep-scan"
    ));
    assert!(is_benign_command_outcome(
        "/usr/bin/grep",
        &rg_args,
        Some(1),
        "grep-scan"
    ));

    let git_args = vec!["diff".to_string(), "--quiet".to_string()];
    assert!(is_benign_command_outcome(
        "git",
        &git_args,
        Some(1),
        "dirty-check"
    ));

    let cargo_args = vec!["test".to_string()];
    assert!(is_benign_command_outcome(
        "cargo",
        &cargo_args,
        Some(75),
        "slice-yield"
    ));
    assert!(is_benign_command_outcome(
        "cargo",
        &cargo_args,
        Some(101),
        "law-9-negative-mutation-self-check"
    ));

    assert!(!is_benign_command_outcome(
        "cargo",
        &cargo_args,
        Some(101),
        "clippy-shipping-lib-bins"
    ));
    assert!(!is_benign_command_outcome(
        "cargo",
        &cargo_args,
        Some(137),
        "egui-kittest"
    ));
}

#[test]
fn tmpfs_cargo_target_override_redirects_to_var_tmp_under_4gib_ram() {
    let root = unique_scratch_repo("tmp_guard");
    let fake_var_tmp = root.join("var_tmp_disk");
    fs::create_dir_all(&fake_var_tmp).expect("mkdir var_tmp_disk");

    let (redirected, did_redirect) =
        resolve_safe_disk_backed_target_dir(Some("/tmp/custom-build"), 4096.0, &fake_var_tmp);
    assert!(did_redirect);
    assert_eq!(redirected, fake_var_tmp.join("custom-build"));

    let (kept_high_ram, did_redirect_hi) =
        resolve_safe_disk_backed_target_dir(Some("/tmp/custom-build"), 16384.0, &fake_var_tmp);
    assert!(!did_redirect_hi);
    assert_eq!(kept_high_ram, PathBuf::from("/tmp/custom-build"));

    let (default_disk, did_redirect_def) =
        resolve_safe_disk_backed_target_dir(None, 4096.0, &fake_var_tmp);
    assert!(!did_redirect_def);
    assert_eq!(default_disk, fake_var_tmp.join("craftrig-gate-target"));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn two_tier_fnv1a_preserves_rust_primitives_and_generics_without_collision() {
    let d1 = "error[E0308]: mismatched types --> crates/vc-qa/src/campaign.rs:1165:9 expected `AudioBuffer`, found `Vec<f32>` for `buf_a`";
    let d2 = "error[E0308]: mismatched types --> crates/vc-qa/src/campaign.rs:1189:4 expected `AudioBuffer`, found `Vec<f32>` for `temp_samples`";
    let d3 = "error[E0308]: mismatched types --> crates/vc-codec/src/frame.rs:42:12 expected `&[f32]`, found `u8` for `sample_byte`";

    let (s1, c1) = normalize_diagnostic_two_tier(d1);
    let (s2, c2) = normalize_diagnostic_two_tier(d2);
    let (s3, c3) = normalize_diagnostic_two_tier(d3);

    assert_eq!(fnv1a_64(s1.as_bytes()), fnv1a_64(s2.as_bytes()));
    assert_ne!(fnv1a_64(s1.as_bytes()), fnv1a_64(s3.as_bytes()));
    assert_eq!(fnv1a_64(c1.as_bytes()), fnv1a_64(c2.as_bytes()));
    assert_eq!(fnv1a_64(c1.as_bytes()), fnv1a_64(c3.as_bytes()));
}

#[test]
fn pre_gate_in_flight_marker_reaps_container_boot_id_reset_into_high_drag_receipt() {
    let root = unique_scratch_repo("oom_reap");
    begin_in_flight_gate_marker(
        &root,
        "boot-before-oom-111",
        "TICKET_0492",
        "CASSETTE_BITE_02",
        "clippy-unit-tests",
        "cargo clippy --tests",
        512,
        2900,
        "tok=abcd::lock=1234::rig=v1.4.0",
    )
    .expect("write in_flight_gate.json");

    // Same boot_id immediately after start must not false-reap
    assert!(reap_orphaned_in_flight_marker(&root, "boot-before-oom-111").is_none());

    // Simulated container recycle with new Linux boot_id reaps and writes receipt
    let reaped =
        reap_orphaned_in_flight_marker(&root, "boot-after-recycle-222").expect("reaped OOM");
    assert_eq!(reaped.kind, "CONTAINER_OOM_OR_RESET");
    assert!(reaped.container_reset);
    assert!(reaped.known_pattern_regression);

    let all = load_all_friction_receipts(&root);
    assert_eq!(all.len(), 1);
    let clusters = cluster_receipts_by_engineering_drag(&all);
    assert_eq!(clusters.len(), 1);
    assert!(clusters[0].total_drag_seconds >= 1800);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn monotonic_compiler_progress_resets_strikes_while_period3_cycle_flags_oscillation() {
    let root = unique_scratch_repo("cycle_guard");

    // 4 shrinking compiler error counts (12 -> 7 -> 3 -> 1) = strictly 0 strikes
    for (idx, errs) in [12_usize, 7, 3, 1].into_iter().enumerate() {
        let v = evaluate_and_persist_ticket_progress(
            &root,
            "TICKET_ITERATIVE_FIX",
            &format!("tok_hash_{idx}"),
            false,
            errs,
            &format!("fp_{idx}"),
        );
        assert_eq!(v.non_progress_strikes, 0);
        assert!(v.kind_override.is_none());
    }

    // Comment-only edit where compiled token hash stays tok_hash_3 = SEMANTIC_STASIS
    let stasis = evaluate_and_persist_ticket_progress(
        &root,
        "TICKET_ITERATIVE_FIX",
        "tok_hash_3",
        false,
        1,
        "fp_3",
    );
    assert_eq!(stasis.non_progress_strikes, 1);
    assert_eq!(stasis.kind_override.as_deref(), Some("SEMANTIC_STASIS"));

    // Period-3 cycle A -> B -> C -> A on a separate ticket
    let _ = evaluate_and_persist_ticket_progress(&root, "TICKET_OSC", "tok_A", false, 4, "fp_A");
    let _ = evaluate_and_persist_ticket_progress(&root, "TICKET_OSC", "tok_B", false, 5, "fp_B");
    let _ = evaluate_and_persist_ticket_progress(&root, "TICKET_OSC", "tok_C", false, 5, "fp_C");
    let osc = evaluate_and_persist_ticket_progress(&root, "TICKET_OSC", "tok_A", false, 4, "fp_A");
    assert_eq!(osc.cycle_period, Some(3));
    assert_eq!(
        osc.kind_override.as_deref(),
        Some("TOKEN_HASH_OSCILLATION_P3")
    );
    assert_eq!(osc.non_progress_strikes, 3);
    assert_eq!(osc.breaker_advisory, "STRIKE_3_CYCLE_QUARANTINE_CANDIDATE");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn engineering_drag_outranks_frequent_minor_lints_with_single_container_reset() {
    let minor_lint_drag = compute_total_engineering_drag_secs(5, 0, 1, 20);
    let single_oom_drag = compute_total_engineering_drag_secs(120, 1, 1, 1);
    assert!(single_oom_drag > minor_lint_drag * 10);
}

#[test]
fn readonly_slot7_friction_report_locks_rs_merkle_and_detects_byte_cliffs() {
    let root = unique_scratch_repo("readonly_report");
    let big_rs = format!(
        "#![forbid(unsafe_code)]\nuse std::collections::BTreeMap;\n{}\n",
        "pub fn sample_fn() -> usize { 42 }\n".repeat(1400)
    );
    assert!(big_rs.len() > 46_080);
    fs::write(root.join("crates/demo/src/big_cliff.rs"), big_rs.as_bytes())
        .expect("write big_cliff");

    let geom = inspect_rs_file_geometry("crates/demo/src/big_cliff.rs", &big_rs);
    assert_eq!(geom.cliff_zone, ByteCliffZone::RedTruncationCliff);
    assert_eq!(geom.import_fan_out, 1);

    let (kp, is_reg) = lookup_dormant_known_pattern(
        &root,
        "deadbeef",
        "cafebabe",
        "error[E0583]: file not found for module `campaign_historical`",
    )
    .expect("matched submodule drift pattern");
    assert_eq!(kp.pattern_id, "KP_04_SUBMODULE_PATH_ATTR_DRIFT");
    assert!(is_reg);

    let rec = FrictionReceipt {
        seq: 0,
        epoch_secs: 1_798_000_000,
        kind: "VIEWER_BYTE_CLIFF_SUSPECT".to_string(),
        ticket_id: "TICKET_0501".to_string(),
        cassette_bite_id: String::new(),
        target_file: "crates/demo/src/big_cliff.rs".to_string(),
        target_bytes: geom.total_bytes,
        target_lines: geom.total_lines,
        byte_cliff_zone: geom.cliff_zone.as_str().to_string(),
        import_fan_out: geom.import_fan_out,
        command_summary: "cargo check".to_string(),
        exit_code: 101,
        wasted_wall_secs: 45,
        mem_avail_mib: 2200,
        shmem_tmp_mib: 64,
        container_reset: false,
        non_progress_strikes: 2,
        stage2_breaker_advisory: "STRIKE_2_WARNING_ADVISORY".to_string(),
        unlock_tuple: "tok=1111::lock=2222::rig=v1.4.0".to_string(),
        fp_strict_hex: "0011223344556677".to_string(),
        fp_coarse_hex: "8899aabbccddeeff".to_string(),
        strict_template: "error[E0583] crates/demo/src/big_cliff.rs:<L>:<C>".to_string(),
        coarse_template: "error[E0583] <RS_FILE>:<L>:<C>".to_string(),
        primary_diagnostic: "error[E0583]: file not found for module".to_string(),
        matched_pattern_id: kp.pattern_id,
        known_pattern_regression: true,
        recommended_defense: "TIER1_ATOMIC_LEAF_PEEL".to_string(),
    };
    write_atomic_friction_receipt(&root, rec).expect("write receipt");

    let cfg = CraftRigRepoConfig {
        project_name: "demo-workspace".to_string(),
        scan_roots: vec!["crates".to_string()],
        ..Default::default()
    };

    let slot7 = build_menu_slot_7_friction_entry(&root, Some("[95.6%]"));
    assert_eq!(slot7.slot, 7);
    assert!(slot7.headline.contains("1 Logged Friction Receipt"));
    assert!(slot7.copy_paste_prompt.contains("friction-report"));

    let out = generate_readonly_rig_refinement_report(&root, &cfg).expect("generate report");
    assert_eq!(out.total_receipts, 1);
    assert_eq!(out.cluster_count, 1);
    assert_eq!(out.red_cliff_file_count, 1);

    let report_md =
        fs::read_to_string(root.join(RIG_REFINEMENT_REPORT_REL)).expect("read generated report");
    assert!(report_md.contains("Layer 1 — Plain-English Executive Laundry List"));
    assert!(report_md.contains("Layer 2 — Structured Technical Evidence"));
    assert!(report_md.contains("[KNOWN-PATTERN REGRESSION]"));
    assert!(report_md.contains("crates/demo/src/big_cliff.rs"));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn stateless_cassette_interceptor_orders_4_phases_and_fast_forwards_across_resets() {
    let root = unique_scratch_repo("cassette_reconcile");
    fs::create_dir_all(root.join(".aistudio")).expect("mkdir .aistudio");
    fs::write(
        root.join("crates/demo/src/existing.rs"),
        b"pub fn old_value() -> u32 {\n    1\n}\n",
    )
    .expect("seed existing.rs");
    fs::write(root.join("crates/demo/src/obsolete.rs"), b"// remove\n").expect("seed obsolete.rs");

    let padding = "// padding comment for oversized prompt threshold\n".repeat(600);
    let prompt = format!(
        "# Upgrade Prompt\n{padding}\n\
         ### Delete: `crates/demo/src/obsolete.rs`\n\n\
         ### Edit: `crates/demo/src/existing.rs`\n\
         <<<<SEARCH\n\
         pub fn old_value() -> u32 {{\n    1\n}}\n\
         ====\n\
         pub fn old_value() -> u32 {{\n    2\n}}\n\
         >>>>REPLACE\n\n\
         ### File: `crates/demo/src/brand_new_leaf.rs`\n\
         ```rust\n\
         pub fn leaf_helper() -> u32 {{ 99 }}\n\
         ```\n\n\
         ### File: `Cargo.toml`\n\
         ```toml\n\
         [workspace]\n\
         resolver = \"2\"\n\
         ```\n"
    );
    let prompt_file = root.join(".aistudio/big_upgrade.md");
    fs::write(&prompt_file, prompt.as_bytes()).expect("write big_upgrade.md");

    let discovered =
        discover_oversized_inbox_prompt(&root, 24_576).expect("discover >24KiB prompt");
    assert_eq!(discovered, prompt_file);

    let plan1 = slice_and_reconcile_prompt_cassette(&root, "big_upgrade.md", &prompt, 24_576);
    assert_eq!(plan1.bites.len(), 4);
    assert_eq!(
        plan1.bites[0].phase,
        CassettePhase::Phase0ManifestsAndConfig
    );
    assert_eq!(plan1.bites[1].phase, CassettePhase::Phase1NewLeafModules);
    assert_eq!(
        plan1.bites[2].phase,
        CassettePhase::Phase2CrateSurgicalEdits
    );
    assert_eq!(
        plan1.bites[3].phase,
        CassettePhase::Phase3DeletionsAndFinalGate
    );
    assert_eq!(plan1.completed_bites, 0);
    assert_eq!(plan1.first_pending_bite_index, Some(0));

    // Apply Bite 0 (Cargo.toml) and Bite 1 (brand_new_leaf.rs) to disk, then simulate container reset
    fs::write(root.join("Cargo.toml"), b"[workspace]\nresolver = \"2\"\n").expect("apply phase 0");
    fs::write(
        root.join("crates/demo/src/brand_new_leaf.rs"),
        b"pub fn leaf_helper() -> u32 { 99 }\n",
    )
    .expect("apply phase 1");
    let _ = fs::remove_dir_all(root.join("craft-rig/.runtime-telemetry"));

    // Fresh stateless reconciliation fast-forwards directly to Bite index 2 (Phase 2 surgical edit)
    let plan2 = slice_and_reconcile_prompt_cassette(&root, "big_upgrade.md", &prompt, 24_576);
    assert_eq!(plan2.completed_bites, 2);
    assert_eq!(plan2.first_pending_bite_index, Some(2));
    assert_eq!(
        plan2.bites[2].phase,
        CassettePhase::Phase2CrateSurgicalEdits
    );

    let _ = fs::remove_dir_all(&root);
}
