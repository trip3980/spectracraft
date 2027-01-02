// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Unit tests for the Always-On CraftRig Recommendation Deck & All-Choices Ledger (`v1.6`).

use crate::config_and_json::CraftRigRepoConfig;
use crate::cruncher_and_scheduler::{PromptMenuEntry, RecommendedNextStage};
use crate::master_completion_ledger::{MasterLedgerInputs, compute_master_completion_report_v10};
use crate::recommendation_deck::{
    RECOMMENDATIONS_JSON_REL, RECOMMENDATIONS_MD_REL, RecommendationDeckInputs,
    build_live_recommendation_deck, render_recommendation_deck_html_section,
    render_recommendations_json, render_recommendations_markdown,
    render_session_report_recommendations_appendix, sync_recommendation_deck_artifacts,
};
use crate::sandbox_scoreboard::{
    SandboxScoreboardExtrasV08, SandboxScoreboardSnapshot, render_cloud_build_scoreboard_html_v16,
};
use crate::shopkeeper_and_clipboard::{ClipboardWalkState, ShopkeeperShiftPlan};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;

#[test]
fn recommendation_deck_cartridge_obeys_24kib_attention_budget_and_project_agnostic_policy() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    for rel in [
        "src/recommendation_deck.rs",
        "src/recommendation_deck_render.rs",
    ] {
        let raw = fs::read_to_string(manifest_dir.join(rel)).expect("read recommendation module");
        assert!(
            raw.len() <= 24_576,
            "{rel} exceeded 24 KiB attention budget ({} B)",
            raw.len()
        );
        let lower = raw.to_ascii_lowercase();
        let forbidden = [
            ["vectra", "craft"].concat(),
            ["spectra", "craft"].concat(),
            ["vx-", "recorder"].concat(),
            ["vx-", "codec"].concat(),
        ];
        for tok in &forbidden {
            assert!(
                !lower.contains(tok.as_str()),
                "project-specific token `{tok}` leaked into {rel}"
            );
        }
    }
}

#[test]
fn recommendation_deck_emits_all_7_choices_and_6_multi_item_run_groups_into_project_ledgers() {
    let tmp = env::temp_dir().join("craftrig_v21_recommendation_deck_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("crates/demo/src")).unwrap();
    let sample_rs = "pub fn handle_session(x: &mut i32) { *x = (*x).clamp(0, 10); }\n".repeat(40);
    fs::write(tmp.join("crates/demo/src/session_io.rs"), &sample_rs).unwrap();

    let mut cfg = CraftRigRepoConfig::parse_json_str("{}");
    cfg.project_name = "demo-audio-rig".to_string();
    cfg.scan_roots = vec!["crates".to_string()];

    let mut raw_files = BTreeMap::new();
    raw_files.insert("crates/demo/src/session_io.rs".to_string(), sample_rs);
    let mut line_counts = BTreeMap::new();
    line_counts.insert("crates/demo/src/session_io.rs".to_string(), 40_usize);

    let master_rep = compute_master_completion_report_v10(
        &MasterLedgerInputs {
            repo_root: &tmp,
            workspace_line_counts: &line_counts,
            soft_warn_lines: 1200,
            grandfathered_budgets: &BTreeMap::new(),
            active_open_tickets: 0,
            unread_400l_rooms: 0,
            discipline_and_ui_violations: 0,
            dead_code_candidates: 0,
            hardened_done: 1,
            hardened_total: 1,
            next_unhardened_crate: None,
            unverified_seal_reason: Some("merkle changed"),
            deferred_gui_count: 0,
            recently_peeled_files: &[],
        },
        &[],
        &[],
        None,
    );

    let recommended = RecommendedNextStage {
        slot: 1,
        badge: "STAGE 1: FULL COMPILE & CI SEAL REQUIRED",
        headline: "Complete Full Native Compile & Seal".to_string(),
        rationale: "Workspace Merkle changed; re-seal via verify-green.".to_string(),
    };
    let menu_entries: Vec<PromptMenuEntry> = (1..=7_u8)
        .map(|slot| PromptMenuEntry {
            slot,
            badge: "STAGE",
            headline: format!("Choice Slot {slot}"),
            copy_paste_prompt: format!("Run slot {slot} prompt"),
        })
        .collect();
    let clip = ClipboardWalkState::default();
    let shop = ShopkeeperShiftPlan {
        max_files_to_split_this_shift: 1,
        total_monoliths_in_backlog: 0,
        single_chunk_peel: None,
        easy_cards_available: 0,
        easy_cards_this_shift_cap: 0,
        dead_helpers_available: 0,
        dead_helpers_this_shift_cap: 0,
        parked_medium_cards_untouched: 0,
        parked_hard_cards_untouched: 0,
    };

    let deck = build_live_recommendation_deck(&RecommendationDeckInputs {
        repo_root: &tmp,
        cfg: &cfg,
        raw_files: &raw_files,
        master_rep: &master_rep,
        recommended: &recommended,
        menu_entries: &menu_entries,
        clipboard_state: &clip,
        shopkeeper_plan: &shop,
        dead_candidates_count: 0,
        unverified_seal_reason: Some("merkle changed"),
    });

    assert_eq!(deck.choices.len(), 7);
    assert_eq!(deck.run_groups.len(), 6);
    for grp in &deck.run_groups {
        assert!(
            grp.items.len() >= 3,
            "run group `{}` must carry at least 3 concrete recommendations",
            grp.run_name
        );
    }

    sync_recommendation_deck_artifacts(&tmp, &deck).unwrap();
    let md = fs::read_to_string(tmp.join(RECOMMENDATIONS_MD_REL)).unwrap();
    let js = fs::read_to_string(tmp.join(RECOMMENDATIONS_JSON_REL)).unwrap();
    let appendix = render_session_report_recommendations_appendix(&deck);
    let html_sec = render_recommendation_deck_html_section(&deck);

    for slot in 1..=7 {
        assert!(md.contains(&format!("[Slot {slot}]")));
        assert!(appendix.contains(&format!("[Slot {slot}]")));
        assert!(html_sec.contains(&format!("[Slot {slot}]")));
    }
    assert!(js.contains("\"craftrig.recommendations_deck.v1\""));
    assert!(md.contains("next-deep-audit"));
    assert!(render_recommendations_markdown(&deck).contains("friction-report"));
    assert!(render_recommendations_json(&deck).contains("\"run_groups\""));

    let snap = SandboxScoreboardSnapshot {
        project_name: "demo-audio-rig".to_string(),
        discipline_profile_id: "pure-rust".to_string(),
        rust_files_count: 1,
        total_rust_lines: 40,
        seal_verified_at_head: false,
        verification_tier: "UNSEALED".to_string(),
        seal_status_detail: "pending".to_string(),
        seal_merkle_short: "abc".to_string(),
        tree_merkle_short: "def".to_string(),
        completed_gate_steps: 0,
        headless_clutch_manifests: Vec::new(),
        deferred_gui_manifests: Vec::new(),
        hardened_done: 1,
        hardened_total: 1,
        next_unhardened_crate: "ALL_HARDENED_AT_HEAD".to_string(),
        crate_rows: Vec::new(),
        unread_400l_rooms: 0,
        open_easy: 0,
        open_medium: 0,
        open_hard: 0,
        discipline_violations: 0,
        ui_contract_violations: 0,
        doorknobs_wired: 1,
        doorknobs_total: 1,
        mem_avail_mib: 2800,
        mem_total_mib: 4096,
        shmem_mib: 120,
    };
    let full_html = render_cloud_build_scoreboard_html_v16(
        &snap,
        &SandboxScoreboardExtrasV08::default(),
        Some(&master_rep),
        Some(&html_sec),
    );
    assert!(full_html.contains("All Stage Choices"));
    assert!(full_html.contains("Live Recommendations Across Every CraftRig Run"));
    assert!(full_html.contains("Show copy-paste prompt for Slot 7"));

    let _ = fs::remove_dir_all(&tmp);
}
