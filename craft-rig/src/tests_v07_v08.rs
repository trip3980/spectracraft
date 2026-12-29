#![allow(clippy::unwrap_used, clippy::expect_used)]
#![forbid(unsafe_code)]

#[cfg(test)]
mod v07_tests {
    use crate::container_diet::{detect_manifest_rust_edition, is_stale_sysroot_pkgconfig_shim};
    use crate::cruncher_and_scheduler::SINGLE_STAGE_SANDBOX_TARGET_SECS;
    use crate::lexer_and_tidy::scan_rust_source_balanced;
    use crate::sandbox_scoreboard::{
        SandboxScoreboardSnapshot, ScoreboardCrateRow, render_cloud_build_scoreboard_html,
        sync_sandbox_cloud_scoreboard,
    };
    use crate::ui_contract_referee::{
        UiContractViolationKind, audit_ui_contracts_with_test_blocks,
    };
    use std::collections::BTreeMap;
    use std::fs;

    #[test]
    fn v07_scoreboard_renders_honest_cloud_build_banner_and_live_crate_numbers() {
        let tmp = std::env::temp_dir().join(format!("craftrig_v07_sb_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        fs::write(tmp.join("index.html"), "<html>old dummy stub</html>").unwrap();

        let snap = SandboxScoreboardSnapshot {
            project_name: "vectracraft-vx".to_string(),
            discipline_profile_id: "storytold-pure-rust-artcraft".to_string(),
            rust_files_count: 234,
            total_rust_lines: 191200,
            seal_verified_at_head: true,
            verification_tier: "SANDBOX_HEADLESS_AND_CONTRACT_SEAL".to_string(),
            seal_status_detail: "All 8 workspace verification steps sealed cleanly.".to_string(),
            seal_merkle_short: "b8d447b0278e6c6f".to_string(),
            tree_merkle_short: "91c2a0f4411e8820".to_string(),
            completed_gate_steps: 8,
            headless_clutch_manifests: vec!["src-tauri/Cargo.toml".to_string()],
            deferred_gui_manifests: vec!["apps/vectracraft-gpui/Cargo.toml".to_string()],
            hardened_done: 3,
            hardened_total: 9,
            next_unhardened_crate: "crates/vc-core".to_string(),
            crate_rows: vec![
                ScoreboardCrateRow {
                    crate_dir: "crates/vc-codec".to_string(),
                    hardened_at_head: true,
                    merkle_short: "03128c4773852fb6".to_string(),
                    is_next_target: false,
                },
                ScoreboardCrateRow {
                    crate_dir: "crates/vc-core".to_string(),
                    hardened_at_head: false,
                    merkle_short: "77a1b2c3d4e5f601".to_string(),
                    is_next_target: true,
                },
            ],
            unread_400l_rooms: 0,
            open_easy: 0,
            open_medium: 0,
            open_hard: 0,
            discipline_violations: 0,
            ui_contract_violations: 0,
            doorknobs_wired: 18,
            doorknobs_total: 18,
            mem_avail_mib: 2350,
            mem_total_mib: 4096,
            shmem_mib: 820,
        };

        let html = render_cloud_build_scoreboard_html(&snap);
        assert!(html.contains("CLOUD BUILD SCOREBOARD"));
        assert!(html.contains("does <strong>not</strong> emulate or replace"));
        assert!(html.contains("3 / 9"));
        assert!(html.contains("crates/vc-core"));
        assert!(!html.contains("<script"));

        let written = sync_sandbox_cloud_scoreboard(&tmp, &snap).unwrap();
        assert_eq!(written.len(), 2);
        let root_index = fs::read_to_string(tmp.join("index.html")).unwrap();
        assert!(root_index.contains("CLOUD BUILD SCOREBOARD"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn v07_ui_referee_catches_missing_gpui_app_context_trait_and_unused_test_imports() {
        let mono_src = "pub mod reperform { pub struct NoteSummaryReport; pub struct Performance; pub trait ReperformTrait { fn run(&self); } }";
        let bad_panel_src = r#"
            pub fn render_ok() -> usize { 1 }
            #[cfg(test)]
            mod tests {
                use gpui::TestAppContext;
                use vectracraft_mono::reperform::{NoteSummaryReport, Performance, ReperformTrait};

                #[gpui::test]
                fn check_panel(cx: &mut TestAppContext) {
                    let _p = Performance;
                    let _v = cx.new(|_| 42);
                }
            }
        "#;
        let good_panel_src = r#"
            #[cfg(test)]
            mod tests {
                use gpui::{AppContext, TestAppContext};
                #[gpui::test]
                fn check_panel(cx: &mut TestAppContext) {
                    let _v = cx.new(|_| 42);
                }
            }
        "#;

        let mut scanned = BTreeMap::new();
        let mut raw = BTreeMap::new();
        scanned.insert(
            "vectracraft-mono/src/lib.rs".to_string(),
            scan_rust_source_balanced(mono_src),
        );
        raw.insert(
            "vectracraft-mono/src/lib.rs".to_string(),
            mono_src.to_string(),
        );
        scanned.insert(
            "apps/vectracraft-gpui/src/workstation_panels.rs".to_string(),
            scan_rust_source_balanced(bad_panel_src),
        );
        raw.insert(
            "apps/vectracraft-gpui/src/workstation_panels.rs".to_string(),
            bad_panel_src.to_string(),
        );
        scanned.insert(
            "apps/vectracraft-gpui/src/clean_panels.rs".to_string(),
            scan_rust_source_balanced(good_panel_src),
        );
        raw.insert(
            "apps/vectracraft-gpui/src/clean_panels.rs".to_string(),
            good_panel_src.to_string(),
        );

        let rep =
            audit_ui_contracts_with_test_blocks(&scanned, &raw, "apps/vectracraft-gpui/src", &[]);
        // Catches missing `gpui::AppContext` AND unused `NoteSummaryReport` while ignoring trait `ReperformTrait` and `clean_panels.rs`!
        assert_eq!(rep.violations.len(), 2);
        assert!(rep.violations.iter().any(|v| {
            v.kind == UiContractViolationKind::GpuiTestHarnessContractViolation
                && v.subject == "gpui::AppContext"
        }));
        assert!(rep.violations.iter().any(|v| {
            v.kind == UiContractViolationKind::GpuiTestHarnessContractViolation
                && v.subject == "unused import `NoteSummaryReport`"
        }));
    }

    #[test]
    fn v07_ui_referee_handles_nested_brace_use_trees_without_false_positives() {
        let mono_src =
            "pub mod reperform { pub struct Performance; } pub struct HdrSolidGradingControls;";
        let tauri_src = "use vectracraft_mono::{reperform::{self, Performance}, HdrSolidGradingControls};\npub fn use_both(_a: Performance, _b: HdrSolidGradingControls) {}";

        let mut scanned = BTreeMap::new();
        let mut raw = BTreeMap::new();
        scanned.insert(
            "vectracraft-mono/src/lib.rs".to_string(),
            scan_rust_source_balanced(mono_src),
        );
        raw.insert(
            "vectracraft-mono/src/lib.rs".to_string(),
            mono_src.to_string(),
        );
        scanned.insert(
            "src-tauri/src/lib.rs".to_string(),
            scan_rust_source_balanced(tauri_src),
        );
        raw.insert("src-tauri/src/lib.rs".to_string(), tauri_src.to_string());

        let rep =
            audit_ui_contracts_with_test_blocks(&scanned, &raw, "apps/vectracraft-gpui/src", &[]);
        assert_eq!(rep.violations.len(), 0);
    }

    #[test]
    fn v07_workspace_inherited_edition_resolver_reads_root_cargo_toml() {
        let tmp = std::env::temp_dir().join(format!("craftrig_v07_ed_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("apps/vectracraft-gpui")).unwrap();
        fs::write(
            tmp.join("Cargo.toml"),
            "[workspace.package]\nedition = \"2021\"\n",
        )
        .unwrap();
        fs::write(
            tmp.join("apps/vectracraft-gpui/Cargo.toml"),
            "[package]\nname = \"vectracraft-gpui\"\nedition.workspace = true\n",
        )
        .unwrap();

        assert_eq!(
            detect_manifest_rust_edition(&tmp, "apps/vectracraft-gpui/Cargo.toml"),
            "2021"
        );
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn v07_stale_pkgconfig_shim_detector_and_single_stage_clock_budget_are_enforced() {
        assert_eq!(SINGLE_STAGE_SANDBOX_TARGET_SECS, 55 * 60);

        let tmp = std::env::temp_dir().join(format!("craftrig_v07_shim_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let fake_shim = tmp.join("pkg-config");
        fs::write(
            &fake_shim,
            "#!/bin/sh\nPKG_CONFIG_LIBDIR=/tmp/sysroot/usr/lib/pkgconfig exec pkgconf \"$@\"\n",
        )
        .unwrap();
        assert!(is_stale_sysroot_pkgconfig_shim(&fake_shim));

        let real_script = tmp.join("normal-wrapper");
        fs::write(&real_script, "#!/bin/sh\nexec /usr/bin/pkg-config \"$@\"\n").unwrap();
        assert!(!is_stale_sysroot_pkgconfig_shim(&real_script));

        let _ = fs::remove_dir_all(&tmp);
    }
}

#[cfg(test)]
mod v08_tests {
    use crate::cruncher_and_scheduler::{
        RigStageSummary, build_prompt_menu_v04, build_prompt_menu_v08,
        build_prompt_menu_with_backlog, recommend_next_stage_v08,
    };
    use crate::sandbox_scoreboard::{
        SandboxScoreboardExtrasV08, SandboxScoreboardSnapshot, ScoreboardCrateRow,
        render_cloud_build_scoreboard_html_v08,
    };
    use crate::shopkeeper_and_clipboard::{
        ClipboardWalkState, SHOPKEEPER_MAX_EASY_CARDS_PER_SHIFT, SHOPKEEPER_MAX_FILES_PER_SHIFT,
        SHOPKEEPER_PEEL_MAX_LINES, advance_or_peek_clipboard_walk, build_workspace_clipboard_rooms,
        load_clipboard_walk_state, plan_shopkeeper_upkeep_shift, save_clipboard_walk_state,
        start_fresh_clipboard_walk,
    };
    use std::collections::BTreeMap;
    use std::fs;

    #[test]
    fn v08_clipboard_room_slicer_partitions_1050_line_file_into_three_400_line_rooms() {
        let mut files = BTreeMap::new();
        let src_1050: String = (1..=1050)
            .map(|i| format!("pub fn f_{i}() {{}}\n"))
            .collect();
        files.insert("crates/vc-core/src/big.rs".to_string(), src_1050);
        files.insert(
            "crates/vc-core-extra/src/sibling.rs".to_string(),
            "pub fn sibling_excluded() {}\n".to_string(),
        );
        files.insert(
            "crates/vc-qa/src/small.rs".to_string(),
            "pub fn ok() {}\n".to_string(),
        );

        let core_rooms = build_workspace_clipboard_rooms(&files, "crates/vc-core");
        assert_eq!(core_rooms.len(), 3);
        assert_eq!(core_rooms[0].start_line_1based, 1);
        assert_eq!(core_rooms[0].end_line_1based, 400);
        assert_eq!(core_rooms[1].start_line_1based, 401);
        assert_eq!(core_rooms[1].end_line_1based, 800);
        assert_eq!(core_rooms[2].start_line_1based, 801);
        assert_eq!(core_rooms[2].end_line_1based, 1050);

        let all_rooms = build_workspace_clipboard_rooms(&files, "ALL");
        assert_eq!(all_rooms.len(), 5);
    }

    #[test]
    fn v08_clipboard_walk_cursor_persists_advances_in_bites_and_completes_cleanly() {
        let tmp = std::env::temp_dir().join(format!("craftrig_v08_clip_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let state_file = tmp.join("CLIPBOARD_WALK.json");

        let mut files = BTreeMap::new();
        files.insert(
            "crates/vc-core/src/a.rs".to_string(),
            "pub fn a() {}\n".repeat(900),
        );
        files.insert(
            "crates/vc-core/src/b.rs".to_string(),
            "pub fn b() {}\n".repeat(450),
        );

        let (state0, bite0) = start_fresh_clipboard_walk(&files, "crates/vc-core", 2);
        assert!(state0.active);
        assert_eq!(state0.total_rooms_snapshot, 5);
        assert_eq!(bite0.len(), 2);
        save_clipboard_walk_state(&state_file, &state0).unwrap();

        let mut loaded = load_clipboard_walk_state(&state_file);
        let bite1 = advance_or_peek_clipboard_walk(&mut loaded, &files, 2, 3);
        assert_eq!(loaded.cursor_index, 2);
        assert_eq!(loaded.tickets_logged_this_walk, 3);
        assert_eq!(bite1.len(), 2);

        let bite2 = advance_or_peek_clipboard_walk(&mut loaded, &files, 3, 1);
        assert!(bite2.is_empty());
        assert!(!loaded.active);
        assert_eq!(loaded.cursor_index, 5);
        assert_eq!(loaded.tickets_logged_this_walk, 4);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn v08_shopkeeper_planner_caps_10000_line_monolith_to_single_400_line_peel_and_parks_hard_cards()
     {
        let backlog = vec![
            (
                "apps/vectracraft-gpui/src/giant_panels.rs".to_string(),
                10_200,
                10_300,
            ),
            ("crates/vc-dsp/src/smaller_hub.rs".to_string(), 1_500, 1_600),
        ];
        let mut counts = BTreeMap::new();
        counts.insert(
            "apps/vectracraft-gpui/src/giant_panels.rs".to_string(),
            10_200,
        );
        counts.insert("crates/vc-dsp/src/smaller_hub.rs".to_string(), 1_500);

        let plan = plan_shopkeeper_upkeep_shift(&backlog, &counts, 1200, 9, 4, 2, 11);
        assert_eq!(
            plan.max_files_to_split_this_shift,
            SHOPKEEPER_MAX_FILES_PER_SHIFT
        );
        assert_eq!(
            plan.easy_cards_this_shift_cap,
            SHOPKEEPER_MAX_EASY_CARDS_PER_SHIFT
        );
        assert_eq!(plan.dead_helpers_this_shift_cap, 5);
        assert_eq!(plan.parked_medium_cards_untouched, 4);
        assert_eq!(plan.parked_hard_cards_untouched, 2);

        let peel = plan.single_chunk_peel.unwrap();
        assert_eq!(
            peel.target_file,
            "apps/vectracraft-gpui/src/giant_panels.rs"
        );
        assert_eq!(peel.peel_lines_max, SHOPKEEPER_PEEL_MAX_LINES);
        assert!(peel.recommended_new_budget_ceiling < peel.current_budget_ceiling);
        assert!(peel.recommended_new_budget_ceiling >= 9_800);
    }

    #[test]
    fn v08_six_slot_menu_keeps_clipboard_walk_and_shopkeeper_permanently_visible_and_model_agnostic()
     {
        let clip = ClipboardWalkState::default();
        let menu = build_prompt_menu_v08(
            &RigStageSummary::ConvergedGreen,
            3,
            2,
            Some("apps/vectracraft-gpui/src/panels.rs (2150L)"),
            Some("crates/vc-core"),
            (3, 9),
            &clip,
            None,
        );
        assert_eq!(menu.len(), 6);
        assert!(menu[1].badge.contains("ON-DEMAND CLIPBOARD WALK"));
        assert!(menu[2].badge.contains("SHOPKEEPER UPKEEP"));
        assert!(menu[3].headline.contains("crates/vc-core"));
        assert!(menu[4].badge.contains("VERIFICATION"));

        for entry in &menu {
            let lower = entry.copy_paste_prompt.to_ascii_lowercase();
            for (lhs, rhs) in [
                ("car", "bon"),
                ("ne", "on"),
                ("hel", "ium"),
                ("hydro", "gen"),
            ] {
                let model_label = format!("{lhs}{rhs}");
                assert!(
                    !lower.contains(&model_label),
                    "Prompt slot {} hardcoded model name `{model_label}`",
                    entry.slot
                );
            }
        }
    }

    #[test]
    fn v08_legacy_four_slot_menu_preserves_v03_and_v04_backward_compatibility() {
        let m_backlog = build_prompt_menu_with_backlog(
            &RigStageSummary::ConvergedGreen,
            0,
            2,
            Some("apps/vectracraft-gpui/src/panels.rs (2150L)"),
        );
        assert!(m_backlog[0].headline.contains("panels.rs (2150L)"));
        assert!(m_backlog[2].badge.contains("RELEASE SEAL"));

        let m_crate = build_prompt_menu_v04(
            &RigStageSummary::ConvergedGreen,
            0,
            0,
            None,
            Some("crates/vc-core"),
            (3, 9),
        );
        assert!(m_crate[1].headline.contains("crates/vc-core"));
    }

    #[test]
    fn v08_scoreboard_renders_live_clipboard_walk_and_shopkeeper_strip_with_zero_javascript() {
        let snap = SandboxScoreboardSnapshot {
            project_name: "vectracraft-vx".to_string(),
            discipline_profile_id: "storytold-pure-rust-artcraft".to_string(),
            rust_files_count: 235,
            total_rust_lines: 192000,
            seal_verified_at_head: true,
            verification_tier: "SANDBOX_HEADLESS_AND_CONTRACT_SEAL".to_string(),
            seal_status_detail: "All 8 workspace verification steps sealed cleanly.".to_string(),
            seal_merkle_short: "b8d447b0278e6c6f".to_string(),
            tree_merkle_short: "91c2a0f4411e8820".to_string(),
            completed_gate_steps: 8,
            headless_clutch_manifests: vec!["src-tauri/Cargo.toml".to_string()],
            deferred_gui_manifests: vec!["apps/vectracraft-gpui/Cargo.toml".to_string()],
            hardened_done: 3,
            hardened_total: 9,
            next_unhardened_crate: "crates/vc-core".to_string(),
            crate_rows: vec![ScoreboardCrateRow {
                crate_dir: "crates/vc-core".to_string(),
                hardened_at_head: false,
                merkle_short: "77a1b2c3d4e5f601".to_string(),
                is_next_target: true,
            }],
            unread_400l_rooms: 0,
            open_easy: 0,
            open_medium: 0,
            open_hard: 0,
            discipline_violations: 0,
            ui_contract_violations: 0,
            doorknobs_wired: 18,
            doorknobs_total: 18,
            mem_avail_mib: 2400,
            mem_total_mib: 4096,
            shmem_mib: 810,
        };
        let extras = SandboxScoreboardExtrasV08 {
            clipboard_walk_active: true,
            clipboard_scope: "crates/vc-core".to_string(),
            clipboard_cursor: 8,
            clipboard_total_rooms: 32,
            clipboard_tickets_logged: 2,
            shopkeeper_next_aisle_summary: "1-spoke peel on panels.rs (2150L -> <= 1865L)"
                .to_string(),
            recommended_slot: 2,
            recommended_headline: "Advance Active Clipboard Walk (`crates/vc-core`: 8/32 rooms)"
                .to_string(),
            recommended_rationale:
                "An on-demand clipboard walk is active at room 8/32; inspect the next 8-room slice."
                    .to_string(),
        };

        let html = render_cloud_build_scoreboard_html_v08(&snap, &extras);
        assert!(html.contains("WALK ACTIVE (8 / 32 rooms)"));
        assert!(html.contains("Shopkeeper One-Aisle Shift [Slot 3]"));
        assert!(html.contains("Recommended Next Stage: <code>[Slot 2]</code>"));
        assert!(!html.contains("<script"));
    }

    #[test]
    fn v08_recommendation_engine_prioritizes_blockers_clipboard_tight_peels_and_crate_hardening() {
        let idle_clip = ClipboardWalkState::default();

        // 1. Unconverged blocker / unverified seal -> Slot [1]
        let rec_blocker = recommend_next_stage_v08(
            &RigStageSummary::PatrolUnreadRooms { unread_rooms: 4 },
            Some("vectracraft-mono"),
            (5, 9),
            &idle_clip,
            None,
        );
        assert_eq!(rec_blocker.slot, 1);
        assert!(rec_blocker.rationale.contains("4 modified or unpatrolled"));

        // 2. Active clipboard walk while ConvergedGreen -> Slot [2]
        let active_clip = ClipboardWalkState {
            active: true,
            scope_prefix: "vectracraft-mono".to_string(),
            cursor_index: 8,
            total_rooms_snapshot: 40,
            ..Default::default()
        };
        let rec_clip = recommend_next_stage_v08(
            &RigStageSummary::ConvergedGreen,
            Some("vectracraft-mono"),
            (5, 9),
            &active_clip,
            None,
        );
        assert_eq!(rec_clip.slot, 2);
        assert!(rec_clip.headline.contains("8/40"));

        // 3. Tight >= 1,650L file inside next_unhardened_crate -> Slot [3] Shopkeeper peel first!
        let mut tight_counts = BTreeMap::new();
        tight_counts.insert("vectracraft-mono/src/capture.rs".to_string(), 1785);
        let tight_plan = plan_shopkeeper_upkeep_shift(&[], &tight_counts, 1200, 0, 0, 0, 0);
        let rec_peel = recommend_next_stage_v08(
            &RigStageSummary::ConvergedGreen,
            Some("vectracraft-mono"),
            (5, 9),
            &idle_clip,
            Some(&tight_plan),
        );
        assert_eq!(rec_peel.slot, 3);
        assert!(rec_peel.headline.contains("capture.rs"));

        // 4. After peeling capture.rs down to <= 1,400L, next_unhardened_crate has headroom -> Slot [4]!
        let mut comfortable_counts = BTreeMap::new();
        comfortable_counts.insert("vectracraft-mono/src/capture.rs".to_string(), 1395);
        comfortable_counts.insert("apps/vectracraft-gpui/src/other_panel.rs".to_string(), 1520);
        let comfortable_plan =
            plan_shopkeeper_upkeep_shift(&[], &comfortable_counts, 1200, 0, 0, 0, 0);
        let rec_harden = recommend_next_stage_v08(
            &RigStageSummary::ConvergedGreen,
            Some("vectracraft-mono"),
            (5, 9),
            &idle_clip,
            Some(&comfortable_plan),
        );
        assert_eq!(rec_harden.slot, 4);
        assert!(rec_harden.headline.contains("vectracraft-mono"));
        assert!(rec_harden.headline.contains("5/9 -> 6/9"));

        // 5. All 9/9 crates hardened at HEAD with 0 peels pending -> Slot [2] fresh Clipboard Walk!
        let empty_plan = plan_shopkeeper_upkeep_shift(&[], &BTreeMap::new(), 1200, 0, 0, 0, 0);
        let rec_all_done = recommend_next_stage_v08(
            &RigStageSummary::ConvergedGreen,
            None,
            (9, 9),
            &idle_clip,
            Some(&empty_plan),
        );
        assert_eq!(rec_all_done.slot, 2);
        assert!(rec_all_done.headline.contains("9/9"));
    }
}
