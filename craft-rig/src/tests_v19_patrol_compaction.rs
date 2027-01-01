// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Unit and adversarial tests for `CraftRig` Law 17 (`patrol_receipt_compactor.rs`) and
//! Read-Only Clipboard-Walk Stall Immunity (`friction_observer_and_drag.rs`):
//!   1. Compaction of hundreds of loose `ticket_*.json` + `fix_*.json` receipts into a single
//!      idempotent `COMPACTED_PATROL_LEDGER.json` ledger with monotonic historical receipt totals,
//!      while preserving unrelated open `FLEET_BATON.json` cards untouched.
//!   2. Compiler-verified edit and `rustfmt` hash continuity across `FLEET_BATON.json`,
//!      `CLIPBOARD_WALK.json`, and `honest_readiness_thermometer` without resetting patrolled
//!      rooms into an endless Rung-5A re-patrol loop.
//!   3. Stateless Cassette `CompactPatrol:` Phase-3 ordering and live-disk convergence check.
//!   4. Read-only Clipboard Walk progress in `CLIPBOARD_WALK.json` suppresses false
//!      `WRAPPER_ANCHOR_OR_READ_STALL` echoes while advancing `last_epoch_secs`.

use crate::autopilot_runner::collect_repo_rs_sources_lines_and_digests;
use crate::baton_reconciler::{
    BatonReconcileOptions, DEFAULT_BATON_REL_PATH, reconcile_live_fleet_baton_with_verified_policy,
};
use crate::config_and_json::{CraftRigRepoConfig, inspect_live_fleet_baton};
use crate::cruncher_and_scheduler::{RigStageSummary, build_prompt_menu_v09};
use crate::cruncher_stage_recommender::recommend_next_stage_v08;
use crate::discipline_compiler::{MAX_IGNITION_BOOT_CARD_BYTES, audit_ignition_boot_cards};
use crate::friction_telemetry::{
    TELEMETRY_DIR_REL, TICKET_OBSERVER_FILE, check_passive_wrapper_stall_between_calls,
    load_all_friction_receipts, now_epoch_secs, resolve_active_ticket_and_unlock_tuple,
};
use crate::honest_readiness_thermometer::probe_live_workspace_honest_thermometer;
use crate::master_completion_ledger::{count_archived_patrol_receipts, count_closed_baton_tickets};
use crate::patrol_receipt_compactor::{
    COMPACTED_PATROL_LEDGER_REL, PATROL_CHECKPOINTS_DIR_REL,
    compact_patrol_checkpoints_and_refresh_verified, read_compacted_closed_card_ids,
};
use crate::prompt_cassette_interceptor::{CassettePhase, slice_and_reconcile_prompt_cassette};
use crate::sha256::sha256_hex;
use crate::shopkeeper_and_clipboard::{ClipboardWalkState, plan_shopkeeper_upkeep_shift};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_law17_repo(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("craftrig_law17_{tag}_{nanos}"));
    let _ = fs::create_dir_all(dir.join("crates/alpha/src"));
    let _ = fs::create_dir_all(dir.join("crates/alpha/tests"));
    let _ = fs::create_dir_all(dir.join("craft-rig"));
    let _ = fs::create_dir_all(dir.join(PATROL_CHECKPOINTS_DIR_REL));
    dir
}

#[test]
fn law17_compacts_hundreds_of_stale_ticket_receipts_idempotently_and_preserves_open_cards() {
    let root = temp_law17_repo("compact_365");
    let src_bytes =
        b"#![forbid(unsafe_code)]\npub fn gain_db(x: f32) -> f32 {\n    x.clamp(-60.0, 12.0)\n}\n";
    fs::write(root.join("crates/alpha/src/lib.rs"), src_bytes).unwrap();
    let live_sha = sha256_hex(src_bytes);

    let baton = format!(
        "{{\n  \"schema_version\": 4,\n  \"campaign_epoch\": \"LAW17_EPOCH\",\n  \"last_ticket_seq\": 700,\n  \"post_v4_initial_patrol_complete\": true,\n  \"clean_baseline_green_gate_verified\": true,\n  \"active_ticket\": null,\n  \"tier1_peon_queue\": [\n    {{\n      \"id\": \"V4-T1-LIB-L2\",\n      \"status\": \"open\",\n      \"files\": [\"crates/alpha/src/lib.rs\"],\n      \"line\": 2,\n      \"summary\": \"clamp gain\"\n    }},\n    {{\n      \"id\": \"V4-T1-NEW-SCOUT-CARD\",\n      \"status\": \"open\",\n      \"files\": [\"crates/alpha/src/lib.rs\"],\n      \"line\": 3,\n      \"summary\": \"new clipboard scout finding\"\n    }}\n  ],\n  \"tier2_structural_queue\": [],\n  \"tier3_kingpin_queue\": [],\n  \"territory_map\": {{\n    \"crates/alpha/src/lib.rs\": {{\n      \"role\": \"production_module\",\n      \"lines\": 4,\n      \"sha256\": \"{live_sha}\",\n      \"blocks\": [\n        {{\n          \"block_index\": 0,\n          \"start_line\": 1,\n          \"end_line\": 4,\n          \"patrolled\": true,\n          \"anchors\": [\"pub fn gain_db\"],\n          \"note\": \"Verified gain_db clamp range.\"\n        }}\n      ]\n    }}\n  }}\n}}\n"
    );
    fs::write(root.join(DEFAULT_BATON_REL_PATH), baton.as_bytes()).unwrap();

    for seq in 336..=700_usize {
        let sha_for_ticket = if seq == 700 {
            live_sha.as_str()
        } else {
            "0000000000000000000000000000000000000000000000000000000000000000"
        };
        let t_body = format!(
            "{{\n  \"campaign_epoch\": \"LAW17_EPOCH\",\n  \"nonce\": \"n{seq:04}\",\n  \"block_reports\": [\n    {{\n      \"file\": \"crates/alpha/src/lib.rs\",\n      \"file_sha256\": \"{sha_for_ticket}\",\n      \"block_index\": 0,\n      \"verified_anchors\": [\"pub fn gain_db\"],\n      \"audit_note\": \"Audited gain_db clamp bounds and finite return path.\",\n      \"findings\": []\n    }}\n  ]\n}}\n"
        );
        fs::write(
            root.join(format!("{PATROL_CHECKPOINTS_DIR_REL}/ticket_{seq:04}.json")),
            t_body.as_bytes(),
        )
        .unwrap();
    }
    fs::write(
        root.join(format!("{PATROL_CHECKPOINTS_DIR_REL}/fix_V4-T1-LIB-L2.json")),
        b"{\n  \"campaign_epoch\": \"LAW17_EPOCH\",\n  \"card_id\": \"V4-T1-LIB-L2\",\n  \"status\": \"fixed\"\n}\n",
    )
    .unwrap();

    assert_eq!(count_archived_patrol_receipts(&root), 366);
    let cfg = CraftRigRepoConfig {
        scan_roots: vec!["crates".to_string()],
        ..CraftRigRepoConfig::default()
    };

    let rep1 = compact_patrol_checkpoints_and_refresh_verified(&root, &cfg, true).unwrap();
    assert_eq!(rep1.newly_compacted_ticket_files, 365);
    assert_eq!(rep1.newly_compacted_fix_files, 1);
    assert_eq!(rep1.total_archived_receipts, 366);
    assert_eq!(rep1.last_ticket_seq, 700);
    assert_eq!(rep1.stale_or_deleted_block_reports_pruned, 364);
    assert_eq!(rep1.unread_400_line_rooms, 0);

    let remaining_files: Vec<String> = fs::read_dir(root.join(PATROL_CHECKPOINTS_DIR_REL))
        .unwrap()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    assert_eq!(
        remaining_files,
        vec!["COMPACTED_PATROL_LEDGER.json".to_string()]
    );
    assert_eq!(count_archived_patrol_receipts(&root), 366);
    assert!(read_compacted_closed_card_ids(&root).contains("V4-T1-LIB-L2"));
    assert_eq!(count_closed_baton_tickets(&root), 1);

    // Closed card V4-T1-LIB-L2 MUST be pruned out of live FLEET_BATON.json queues while open card stays!
    let (_, _, digests) = collect_repo_rs_sources_lines_and_digests(&root, &cfg.scan_roots);
    let baton_after = fs::read_to_string(root.join(DEFAULT_BATON_REL_PATH)).unwrap();
    assert!(!baton_after.contains("V4-T1-LIB-L2"));
    assert!(!baton_after.contains("\"status\": \"fixed\""));
    let snap = inspect_live_fleet_baton(&baton_after, &digests);
    assert_eq!(snap.open_easy, 1);

    let bytes_first = fs::read(root.join(COMPACTED_PATROL_LEDGER_REL)).unwrap();
    let rep2 = compact_patrol_checkpoints_and_refresh_verified(&root, &cfg, true).unwrap();
    let bytes_second = fs::read(root.join(COMPACTED_PATROL_LEDGER_REL)).unwrap();
    assert_eq!(rep2.total_archived_receipts, 366);
    assert_eq!(bytes_first, bytes_second);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn law17_compiler_verified_edit_refreshes_patrolled_rooms_without_repatrol_loop_or_unwalked_rubber_stamp()
 {
    let root = temp_law17_repo("verified_no_boomerang");
    let v1 =
        b"#![forbid(unsafe_code)]\npub fn stage_pan(x: f32) -> f32 {\n    x.clamp(-1.0, 1.0)\n}\n";
    let unwalked = b"#![forbid(unsafe_code)]\npub fn brand_new_unwalked() -> u32 {\n    7\n}\n";
    fs::write(root.join("crates/alpha/src/patrolled_mod.rs"), v1).unwrap();
    fs::write(root.join("crates/alpha/src/unwalked_mod.rs"), unwalked).unwrap();
    let sha_v1 = sha256_hex(v1);
    let sha_unwalked = sha256_hex(unwalked);

    let baton = format!(
        "{{\n  \"schema_version\": 4,\n  \"campaign_epoch\": \"LAW17_CONTINUITY\",\n  \"last_ticket_seq\": 700,\n  \"post_v4_initial_patrol_complete\": false,\n  \"clean_baseline_green_gate_verified\": false,\n  \"active_ticket\": null,\n  \"tier1_peon_queue\": [],\n  \"tier2_structural_queue\": [],\n  \"tier3_kingpin_queue\": [],\n  \"territory_map\": {{\n    \"crates/alpha/src/patrolled_mod.rs\": {{\n      \"role\": \"production_module\",\n      \"lines\": 4,\n      \"sha256\": \"{sha_v1}\",\n      \"blocks\": [\n        {{\n          \"block_index\": 0,\n          \"start_line\": 1,\n          \"end_line\": 4,\n          \"patrolled\": true,\n          \"anchors\": [\"pub fn stage_pan\"],\n          \"note\": \"Verified stage_pan bounds.\"\n        }}\n      ]\n    }},\n    \"crates/alpha/src/unwalked_mod.rs\": {{\n      \"role\": \"production_module\",\n      \"lines\": 4,\n      \"sha256\": \"{sha_unwalked}\",\n      \"blocks\": [\n        {{\n          \"block_index\": 0,\n          \"start_line\": 1,\n          \"end_line\": 4,\n          \"patrolled\": false,\n          \"anchors\": [],\n          \"note\": \"\"\n        }}\n      ]\n    }}\n  }}\n}}\n"
    );
    fs::write(root.join(DEFAULT_BATON_REL_PATH), baton.as_bytes()).unwrap();
    fs::write(
        root.join("craft-rig/CLIPBOARD_WALK.json"),
        b"{\n  \"active\": true,\n  \"cursor_index\": 1,\n  \"total_rooms_snapshot\": 2,\n  \"tickets_logged_this_walk\": 0,\n  \"completed_room_keys\": [\n    \"crates/alpha/src/patrolled_mod.rs#R1(L1..L4)\"\n  ]\n}\n",
    )
    .unwrap();

    let v2 = b"#![forbid(unsafe_code)]\npub fn stage_pan(x: f32) -> f32 {\n    if !x.is_finite() {\n        return 0.0;\n    }\n    x.clamp(-1.0, 1.0)\n}\n";
    fs::write(root.join("crates/alpha/src/patrolled_mod.rs"), v2).unwrap();
    fs::write(
        root.join("crates/alpha/tests/craftrig_stress_alpha.rs"),
        b"#[test]\nfn stress_pan_nan_safe() {\n    assert_eq!(0.0_f32.clamp(-1.0, 1.0), 0.0);\n}\n",
    )
    .unwrap();

    let cfg = CraftRigRepoConfig {
        scan_roots: vec!["crates".to_string()],
        ..CraftRigRepoConfig::default()
    };
    let rep = compact_patrol_checkpoints_and_refresh_verified(&root, &cfg, true).unwrap();
    assert_eq!(rep.unread_400_line_rooms, 1);

    let (_, lines, digests) = collect_repo_rs_sources_lines_and_digests(&root, &cfg.scan_roots);
    let after_baton = fs::read_to_string(root.join(DEFAULT_BATON_REL_PATH)).unwrap();
    assert!(!after_baton.contains("\"stale_after_edit\": true"));
    let snap = inspect_live_fleet_baton(&after_baton, &digests);
    assert_eq!(snap.unread_400_line_rooms, 1);

    let mut line_map = BTreeMap::new();
    for (k, v) in lines {
        line_map.insert(k, v);
    }
    let therm = probe_live_workspace_honest_thermometer(&root, &line_map, 0, 0, 1, 0).unwrap();
    assert_eq!(therm.dirty_edited_needs_rescan_rooms, 0);
    assert_eq!(therm.clean_live_sha_rooms, 1);

    let rec_out = reconcile_live_fleet_baton_with_verified_policy(
        &root,
        &cfg,
        &BatonReconcileOptions::default(),
        true,
    )
    .unwrap();
    assert_eq!(rec_out.total_400l_rooms, 3);
    let after_rec = fs::read_to_string(root.join(DEFAULT_BATON_REL_PATH)).unwrap();
    assert!(!after_rec.contains("\"stale_after_edit\": true"));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn law17_cassette_compact_patrol_directive_orders_in_phase3_and_converges_once_loose_receipts_cleared()
 {
    let root = temp_law17_repo("cassette_compact_patrol");
    fs::write(
        root.join(format!("{PATROL_CHECKPOINTS_DIR_REL}/ticket_0700.json")),
        b"{\"block_reports\":[]}\n",
    )
    .unwrap();

    let prompt = "\
\x23\x23\x23 CompactPatrol: `docs/patrol_checkpoints/COMPACTED_PATROL_LEDGER.json`\n";
    let plan_before = slice_and_reconcile_prompt_cassette(&root, "compact.md", prompt, 24_576);
    assert_eq!(plan_before.bites.len(), 1);
    assert_eq!(
        plan_before.bites[0].phase,
        CassettePhase::Phase3DeletionsAndFinalGate
    );
    assert_eq!(plan_before.completed_bites, 0);

    let cfg = CraftRigRepoConfig {
        scan_roots: vec!["crates".to_string()],
        ..CraftRigRepoConfig::default()
    };
    let _ = compact_patrol_checkpoints_and_refresh_verified(&root, &cfg, false).unwrap();

    let plan_after = slice_and_reconcile_prompt_cassette(&root, "compact.md", prompt, 24_576);
    assert_eq!(plan_after.completed_bites, 1);
    assert!(plan_after.first_pending_bite_index.is_none());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn law17_readonly_clipboard_walk_progress_suppresses_false_wrapper_stall_echoes() {
    let root = temp_law17_repo("readonly_walk_no_false_stall");
    fs::write(
        root.join("crates/alpha/src/lib.rs"),
        b"#![forbid(unsafe_code)]\npub fn probe() -> u32 { 42 }\n",
    )
    .unwrap();
    let cfg = CraftRigRepoConfig {
        scan_roots: vec!["crates".to_string()],
        ..CraftRigRepoConfig::default()
    };
    let (ticket_id, unlock, _) = resolve_active_ticket_and_unlock_tuple(&root, &cfg);
    let tok = unlock
        .strip_prefix("tok=")
        .and_then(|s| s.split("::").next())
        .unwrap_or("0000");

    let tel_dir = root.join(TELEMETRY_DIR_REL);
    fs::create_dir_all(&tel_dir).unwrap();
    let stale_epoch = now_epoch_secs().saturating_sub(300);
    let obs_json = format!(
        "{{\n  \"ticket_id\": \"{ticket_id}\",\n  \"last_epoch_secs\": {stale_epoch},\n  \"token_ring_csv\": \"{tok}\"\n}}\n"
    );
    fs::write(tel_dir.join(TICKET_OBSERVER_FILE), obs_json.as_bytes()).unwrap();

    // Touch CLIPBOARD_WALK.json (simulating active Read-Only Stage-2 Clipboard Walk advance!)
    fs::write(
        root.join("craft-rig/CLIPBOARD_WALK.json"),
        b"{\n  \"active\": true,\n  \"cursor_index\": 686,\n  \"total_rooms_snapshot\": 782\n}\n",
    )
    .unwrap();

    check_passive_wrapper_stall_between_calls(&root, &cfg);
    let receipts = load_all_friction_receipts(&root);
    assert!(
        receipts.is_empty(),
        "Expected 0 false stall receipts during active Clipboard Walk, got {}",
        receipts.len()
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn law17_active_pass1_clipboard_walk_finishes_before_pass2_queue_drain_while_honoring_redline_blockers()
 {
    let active_pass1 = ClipboardWalkState {
        active: true,
        scope_prefix: "ALL".to_string(),
        rooms_per_bite: 8,
        cursor_index: 720,
        total_rooms_snapshot: 782,
        tickets_logged_this_walk: 56,
        completed_room_keys: vec!["crates/alpha/src/lib.rs#R1(L1..L4)".to_string()],
    };
    assert!(!active_pass1.has_completed_full_pass());
    assert_eq!(active_pass1.remaining_active_rooms(), 62);

    // While Pass 1 read-only walk is active (720/782), logged Easy/Medium/Hard tickets MUST wait for Pass 2!
    let rec_during_pass1 = recommend_next_stage_v08(
        &RigStageSummary::DrainEasyBatch {
            count: 11,
            batch_size: 4,
        },
        None,
        (16, 16),
        &active_pass1,
        None,
    );
    assert_eq!(rec_during_pass1.slot, 2);
    assert!(rec_during_pass1.badge.contains("PASS 1 READ-ONLY"));
    assert!(rec_during_pass1.headline.contains("720/782"));

    // Genuine red-line discipline violations still preempt at Slot 1
    let rec_redline = recommend_next_stage_v08(
        &RigStageSummary::DisciplineViolationRepair { violations: 1 },
        None,
        (16, 16),
        &active_pass1,
        None,
    );
    assert_eq!(rec_redline.slot, 1);

    // The instant Pass 1 finishes room 782/782 (`active = false`), CraftRig switches to Pass 2 (`Slot 1`)!
    let finished_pass1 = ClipboardWalkState {
        active: false,
        cursor_index: 782,
        ..active_pass1
    };
    assert!(finished_pass1.has_completed_full_pass());
    let rec_pass2 = recommend_next_stage_v08(
        &RigStageSummary::DrainEasyBatch {
            count: 11,
            batch_size: 4,
        },
        None,
        (16, 16),
        &finished_pass1,
        None,
    );
    assert_eq!(rec_pass2.slot, 1);
    assert!(rec_pass2.badge.contains("DRAIN EASY QUEUE"));
}

#[test]
fn law17_completed_full_scan_with_zero_tickets_and_green_seal_emits_slot0_auto_stop() {
    let completed_walk = ClipboardWalkState {
        active: false,
        scope_prefix: "ALL".to_string(),
        rooms_per_bite: 8,
        cursor_index: 782,
        total_rooms_snapshot: 782,
        tickets_logged_this_walk: 0,
        completed_room_keys: (0..782).map(|i| format!("room_{i}")).collect(),
    };
    assert!(completed_walk.has_completed_full_pass());

    let empty_plan = plan_shopkeeper_upkeep_shift(&[], &BTreeMap::new(), 1200, 0, 0, 0, 0);
    let rec_stop = recommend_next_stage_v08(
        &RigStageSummary::ConvergedGreen,
        None,
        (16, 16),
        &completed_walk,
        Some(&empty_plan),
    );
    assert_eq!(rec_stop.slot, 0);
    assert!(rec_stop.badge.contains("STOP AUTOMATED PATROL"));
    assert!(rec_stop.headline.contains("782/782"));

    let menu = build_prompt_menu_v09(
        &RigStageSummary::ConvergedGreen,
        0,
        0,
        None,
        None,
        (16, 16),
        &completed_walk,
        Some(&empty_plan),
        Some("[MASTER PROGRESS: 67.0%]"),
        None,
        1200,
    );
    assert!(
        menu[0]
            .copy_paste_prompt
            .contains("FULL_SYSTEM_SCAN_CONVERGED_GREEN_HALT_AUTOMATED_PATROL")
    );
    assert!(menu[1].headline.contains("Do NOT Auto-Loop When Green"));
}

#[test]
fn law18_ignition_boot_card_audit_rejects_bloated_prose_and_lighter_model_prod_edit_leaks() {
    let root = temp_law17_repo("law18_ignition_budget");
    fs::create_dir_all(root.join(".agents")).unwrap();

    // 1. Bloated > 4 KiB `.agents/AGENTS.md` lacking craft-rig delegation and leaking production `.rs`
    //    edits to Helium/Neon MUST fail Law 18!
    let bloated_prose = format!(
        "# Legacy Prose Novel\nRung 2 — Gemini Helium persists every `.rs` fix. Rung 3 — Gemini Neon edits TIER_2_STRUCTURAL `.rs` seams.\n{}",
        "Prose filler line repeating static rules across every turn.\n".repeat(90)
    );
    assert!(bloated_prose.len() > MAX_IGNITION_BOOT_CARD_BYTES);
    fs::write(root.join(".agents/AGENTS.md"), bloated_prose.as_bytes()).unwrap();

    let bad_rep = audit_ignition_boot_cards(&root, MAX_IGNITION_BOOT_CARD_BYTES);
    assert!(!bad_rep.is_clean());
    assert_eq!(bad_rep.bloated_cards.len(), 1);
    assert_eq!(
        bad_rep.missing_craftrig_delegation,
        vec![".agents/AGENTS.md".to_string()]
    );
    assert_eq!(
        bad_rep.lighter_model_prod_edit_leaks,
        vec![".agents/AGENTS.md".to_string()]
    );

    // 2. Lean <= 4 KiB CraftRig ignition cards quarantining lighter models to zero-edit scouting pass!
    let lean_card = "# CraftRig Ignition Card\nRun `cargo run --manifest-path craft-rig/Cargo.toml -- session-start`. Lighter models (Hydrogen, Helium, Neon) stay quarantined to zero-edit read-only Clipboard Walks; Carbon is the sole production `.rs` operator.\n";
    fs::write(root.join(".agents/AGENTS.md"), lean_card.as_bytes()).unwrap();
    fs::write(root.join("AGENTS.md"), lean_card.as_bytes()).unwrap();

    let clean_rep = audit_ignition_boot_cards(&root, MAX_IGNITION_BOOT_CARD_BYTES);
    assert!(
        clean_rep.is_clean(),
        "Expected clean Law 18 report: {:?}",
        clean_rep
    );
    assert_eq!(clean_rep.checked_cards.len(), 2);
    assert!(clean_rep.total_bytes() <= MAX_IGNITION_BOOT_CARD_BYTES);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn law17_compact_patrol_sweeps_superseded_orphan_bloat_trees_while_preserving_protected_siblings() {
    let root = temp_law17_repo("sweep_orphan_bloat");
    fs::create_dir_all(root.join(".agents/skills/dummy/examples/golden-api")).unwrap();
    fs::write(
        root.join(".agents/skills/dummy/examples/golden-api/Cargo.toml"),
        b"[package]\nname = \"golden-api\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(root.join("skills-lock.json"), b"{}\n").unwrap();
    fs::create_dir_all(root.join("docs/checkpoints/checkpoint6/logs")).unwrap();
    fs::write(
        root.join("docs/checkpoints/checkpoint6/logs/crash.txt"),
        b"old\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("docs/checkpoints/checkpoint9")).unwrap();
    fs::write(
        root.join("docs/checkpoints/checkpoint9/clean-strings.json"),
        b"{\"protected\":true}\n",
    )
    .unwrap();

    let cfg = CraftRigRepoConfig {
        scan_roots: vec!["crates".to_string()],
        superseded_orphan_assets: vec![
            ".agents/skills".to_string(),
            "skills-lock.json".to_string(),
            "docs/checkpoints/checkpoint6".to_string(),
        ],
        ..CraftRigRepoConfig::default()
    };

    let rep = compact_patrol_checkpoints_and_refresh_verified(&root, &cfg, false).unwrap();
    assert_eq!(rep.swept_orphan_bloat_paths, 3);
    assert!(!root.join(".agents/skills").exists());
    assert!(!root.join("skills-lock.json").exists());
    assert!(!root.join("docs/checkpoints/checkpoint6").exists());
    assert!(
        root.join("docs/checkpoints/checkpoint9/clean-strings.json")
            .is_file()
    );

    let _ = fs::remove_dir_all(&root);
}
