// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Unit tests for `CraftRig v1.5.0`: Five-Gate Bayesian Readiness Thermometer, Anti-Rubber-Stamp
//! Hash-Locked Baton Reconciliation, Monotonic Anti-Rubber-Band Discovery Scoring, Anti-Goodhart
//! Slot `[2]` Scout Blindness, and Law-12 `85.0%` Pre-Human-Sensory Cap.

use crate::autopilot_runner::collect_repo_rs_sources_lines_and_digests;
use crate::baton_reconciler::{
    BatonReconcileOptions, DEFAULT_BATON_REL_PATH, reconcile_live_fleet_baton_and_ledger,
};
use crate::config_and_json::{CraftRigRepoConfig, inspect_live_fleet_baton};
use crate::cruncher_and_scheduler::{RigStageSummary, build_prompt_menu_v09};
use crate::honest_readiness_thermometer::{
    HonestThermometerInputs, PRE_HUMAN_SENSORY_AUTOMATED_CAP_TENTHS,
    evaluate_honest_five_gate_thermometer, probe_live_workspace_honest_thermometer,
};
use crate::shopkeeper_and_clipboard::ClipboardWalkState;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn unique_v15_repo(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("craftrig_v15_test_{tag}_{nanos}"));
    let _ = fs::create_dir_all(dir.join("crates/alpha/src"));
    let _ = fs::create_dir_all(dir.join("craft-rig"));
    let _ = fs::create_dir_all(dir.join("docs"));
    dir
}

#[test]
fn live_halfway_calibration_replaces_95pct_illusion_and_stays_monotonic_on_new_tickets() {
    let s1_halfway = HonestThermometerInputs {
        total_scanned_files: 354,
        red_line_stateful_monoliths_gt_1200l: 0,
        red_viewer_cliff_files_gt_46080b: 30,
        yellow_over_24kib_cartridges: 108,
        discipline_or_ui_violations: 0,
        total_400l_rooms: 727,
        clean_live_sha_rooms: 328,
        dirty_edited_needs_rescan_rooms: 0,
        closed_tickets_cumulative: 128,
        open_tickets_live: 25,
        tickets_discovered_in_current_walk: 25,
        rooms_walked_in_current_walk: 328,
        hard_real_signal_gates_passed: 1,
        hard_real_signal_gates_total: 3,
        awaiting_human_audit_candidates: 2,
        human_sensory_signed_at_head: false,
    };
    let r1 = evaluate_honest_five_gate_thermometer(&s1_halfway);
    // Must sit honestly near ~47% (440..=510 tenths), NEVER 95%+!
    assert!(
        (440..=510).contains(&r1.honest_completion_tenths),
        "unexpected tenths={}",
        r1.honest_completion_tenths
    );
    assert!(r1.projected_unseen_pass1_tenths >= 280);
    assert!(r1.expected_remaining_tickets_tenths >= 600);
    assert!(r1.estimated_shifts_to_pre_sensory_cap >= 15);
    assert!(r1.rule_of_three_95pct_bound_hundredths.is_none());

    // Walking 40 more rooms and logging 3 brand-new defects MUST move completion strictly UP!
    let s2_discovered_more = HonestThermometerInputs {
        clean_live_sha_rooms: 368,
        open_tickets_live: 28,
        tickets_discovered_in_current_walk: 28,
        rooms_walked_in_current_walk: 368,
        ..s1_halfway
    };
    let r2 = evaluate_honest_five_gate_thermometer(&s2_discovered_more);
    assert!(
        r2.honest_completion_tenths > r1.honest_completion_tenths,
        "filing expected bugs punished readiness: {} -> {}",
        r1.honest_completion_tenths,
        r2.honest_completion_tenths
    );

    // Fixing 20 tickets while dirtying 18 walked rooms keeps advancing smoothly while queueing rescans
    let s3_dirty_after_fix = HonestThermometerInputs {
        clean_live_sha_rooms: 350,
        dirty_edited_needs_rescan_rooms: 18,
        closed_tickets_cumulative: 148,
        open_tickets_live: 8,
        ..s2_discovered_more
    };
    let r3 = evaluate_honest_five_gate_thermometer(&s3_dirty_after_fix);
    assert!(r3.honest_completion_tenths > r2.honest_completion_tenths);
}

#[test]
fn milestone_caps_enforce_clean_sweep_hard_stress_and_85pct_law12_human_ceiling() {
    let clean_code_awaiting_hard = HonestThermometerInputs {
        total_scanned_files: 354,
        red_line_stateful_monoliths_gt_1200l: 0,
        red_viewer_cliff_files_gt_46080b: 0,
        yellow_over_24kib_cartridges: 0,
        discipline_or_ui_violations: 0,
        total_400l_rooms: 727,
        clean_live_sha_rooms: 727,
        dirty_edited_needs_rescan_rooms: 0,
        closed_tickets_cumulative: 193,
        open_tickets_live: 0,
        tickets_discovered_in_current_walk: 0,
        rooms_walked_in_current_walk: 727,
        hard_real_signal_gates_passed: 1,
        hard_real_signal_gates_total: 3,
        awaiting_human_audit_candidates: 2,
        human_sensory_signed_at_head: false,
    };
    let r_sweep = evaluate_honest_five_gate_thermometer(&clean_code_awaiting_hard);
    assert_eq!(r_sweep.rule_of_three_95pct_bound_hundredths, Some(41));
    assert!((700..=770).contains(&r_sweep.honest_completion_tenths));

    // All 3/3 hard stress campaigns green, awaiting ONLY human listening -> capped strictly at 85.0%!
    let r_pre_ear = evaluate_honest_five_gate_thermometer(&HonestThermometerInputs {
        hard_real_signal_gates_passed: 3,
        ..clean_code_awaiting_hard
    });
    assert_eq!(
        r_pre_ear.honest_completion_tenths,
        PRE_HUMAN_SENSORY_AUTOMATED_CAP_TENTHS
    );

    // Human sensory gate signed with 0 pending candidates -> 100.0%!
    let r_done = evaluate_honest_five_gate_thermometer(&HonestThermometerInputs {
        hard_real_signal_gates_passed: 3,
        awaiting_human_audit_candidates: 0,
        human_sensory_signed_at_head: true,
        ..clean_code_awaiting_hard
    });
    assert_eq!(r_done.honest_completion_tenths, 1000);
}

#[test]
fn baton_reconciler_stops_rubber_stamping_unwalked_and_edited_rooms_when_walk_active() {
    let root = unique_v15_repo("anti_rubber_stamp");
    fs::write(
        root.join("crates/alpha/src/walked.rs"),
        b"pub fn v1() -> u32 { 1 }\n",
    )
    .expect("write walked.rs");
    fs::write(
        root.join("crates/alpha/src/unwalked.rs"),
        b"pub fn unseen() -> u32 { 2 }\n",
    )
    .expect("write unwalked.rs");

    // CLIPBOARD_WALK.json marks ONLY walked.rs#R1(L1..L1) as walked; unwalked.rs was NEVER walked!
    fs::write(
        root.join("craft-rig/CLIPBOARD_WALK.json"),
        b"{\n  \"active\": true,\n  \"cursor_index\": 1,\n  \"total_rooms_snapshot\": 2,\n  \"tickets_logged_this_walk\": 1,\n  \"completed_room_keys\": [\n    \"crates/alpha/src/walked.rs#R1(L1..L1)\"\n  ]\n}\n",
    )
    .expect("write CLIPBOARD_WALK.json");

    let cfg = CraftRigRepoConfig {
        scan_roots: vec!["crates".to_string()],
        ..CraftRigRepoConfig::default()
    };

    let out1 =
        reconcile_live_fleet_baton_and_ledger(&root, &cfg, &BatonReconcileOptions::default())
            .expect("reconcile pass 1");
    assert_eq!(out1.total_400l_rooms, 2);

    let baton1 = fs::read_to_string(root.join(DEFAULT_BATON_REL_PATH)).expect("read baton1");
    let (_, _, digests1) = collect_repo_rs_sources_lines_and_digests(&root, &cfg.scan_roots);
    let snap1 = inspect_live_fleet_baton(&baton1, &digests1);
    // unwalked.rs MUST remain unread (1 unread room), NOT rubber-stamped to 0!
    assert_eq!(snap1.unread_400_line_rooms, 1);

    // Now edit walked.rs (simulating ticket cleanup mutating file SHA-256) and reconcile again!
    fs::write(
        root.join("crates/alpha/src/walked.rs"),
        b"pub fn v1() -> u32 { 99 }\n",
    )
    .expect("edit walked.rs");
    let _ = reconcile_live_fleet_baton_and_ledger(&root, &cfg, &BatonReconcileOptions::default())
        .expect("reconcile pass 2");

    let baton2 = fs::read_to_string(root.join(DEFAULT_BATON_REL_PATH)).expect("read baton2");
    assert!(baton2.contains("\"stale_after_edit\": true"));
    let (_, lines2, digests2) = collect_repo_rs_sources_lines_and_digests(&root, &cfg.scan_roots);
    let snap2 = inspect_live_fleet_baton(&baton2, &digests2);
    // Both unwalked.rs AND the newly edited walked.rs now require live-SHA inspection (2 unread rooms)!
    assert_eq!(snap2.unread_400_line_rooms, 2);

    let mut line_map = BTreeMap::new();
    for (k, v) in lines2 {
        line_map.insert(k, v);
    }
    let probed = probe_live_workspace_honest_thermometer(&root, &line_map, 0, 0, 5, 1)
        .expect("probed honest thermometer");
    assert_eq!(probed.clean_live_sha_rooms, 0);
    assert_eq!(probed.dirty_edited_needs_rescan_rooms, 1);
    assert_eq!(probed.uninspected_rooms, 1);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn slot2_clipboard_scout_prompt_hides_completion_score_to_prevent_goodhart_bug_suppression() {
    let hdr = "[MASTER PROGRESS: [#########-----------] 47.1% (328/727 rooms) | REMAINING DEBT: 65 items]";
    let menu = build_prompt_menu_v09(
        &RigStageSummary::DrainEasyBatch {
            count: 25,
            batch_size: 7,
        },
        0,
        0,
        None,
        None,
        (17, 17),
        &ClipboardWalkState::default(),
        None,
        Some(hdr),
        None,
        1200,
    );
    // Slot [1] fixer keeps master progress context
    assert!(menu[0].copy_paste_prompt.contains("[MASTER PROGRESS:"));
    // Slot [2] read-only scout MUST hide MASTER PROGRESS & REMAINING DEBT so scout never suppresses bugs!
    assert!(!menu[1].copy_paste_prompt.contains("[MASTER PROGRESS:"));
    assert!(!menu[1].copy_paste_prompt.contains("REMAINING DEBT:"));
    assert!(
        menu[1]
            .copy_paste_prompt
            .contains("READ-ONLY SCOUT RECALL MODE")
    );
}
