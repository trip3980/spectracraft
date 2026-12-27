#![forbid(unsafe_code)]
//! CraftRig (`craft-rig`): Universal Epistemic Convergence Engine & Pluggable Discipline Compiler.
//!
//! Separates **Epistemic Logic** (immutable laws of falsifiable convergence, preemptible scheduling,
//! 4-gear OOM recovery, reachability closure, anti-flattery witnesses, and `[1]..[4]` Prompt Menus)
//! from **User Discipline Cartridges** (composable language, architecture, red-line, and human
//! sensory sign-off predicates discovered or configured per creator and domain).

pub mod brand_migrator;
pub mod config_and_json;
pub mod cruncher_and_scheduler;
pub mod discipline_compiler;
pub mod lexer_and_tidy;
pub mod sha256;

#[cfg(test)]
mod tests {
    use crate::config_and_json::CraftRigRepoConfig;
    use crate::cruncher_and_scheduler::{
        CompileGear, GreenWitnessInputs, HardCardCruncher, HardSubstep, PriorityStageInputs,
        RecoveryDiagnosis, RigStageSummary, build_prompt_menu, decide_priority_stage,
        expected_cost_per_cleared_card, mint_machine_green_witness, optimal_tier_batch_size,
        validate_breaking_input_card,
    };
    use crate::discipline_compiler::{
        CompiledCorrectionPredicate, DisciplineCartridge, audit_workspace_against_discipline,
        discover_discipline_archaeology,
    };
    use crate::lexer_and_tidy::{
        DeadCodeClass, SymbolNode, audit_spoke_ceilings_and_sideways_web,
        classify_graph_dead_and_zombie_code, scan_rust_source_balanced,
        verify_ui_doorknobs_balanced,
    };
    use crate::sha256::{merkle_tree_hex, sha256_hex};
    use std::collections::{BTreeMap, BTreeSet};
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn nist_fips_180_4_sha256_and_merkle_vectors_match() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let mut tree = BTreeMap::new();
        tree.insert("src/a.rs".to_string(), sha256_hex(b"fn a() {}"));
        tree.insert("src/b.rs".to_string(), sha256_hex(b"fn b() {}"));
        assert_eq!(merkle_tree_hex(&tree).len(), 64);
    }

    #[test]
    fn balanced_lexer_rejects_comment_and_string_decoys_and_preserves_post_test_prod_code() {
        let sample = r##"
            // Decoy in line comment: fake_comment_doorknob()
            /* Nested /* fake_block_doorknob() */ end */
            pub fn active_panel() {
                let msg = "fake_string_doorknob()";
                let raw = r#"fake_raw_doorknob()"#;
                let _ = (msg, raw);
                wired_real_doorknob();
            }
            #[cfg(test)]
            mod inline_tests {
                #[test]
                fn check_old() {
                    superseded_v0_test_zombie();
                }
            }
            pub fn tail_production_fn() {
                second_wired_doorknob();
            }
        "##;
        let scanned = scan_rust_source_balanced(sample);
        for decoy in [
            "fake_comment_doorknob",
            "fake_block_doorknob",
            "fake_string_doorknob",
            "fake_raw_doorknob",
        ] {
            assert!(!scanned.prod_identifiers.contains(decoy));
        }
        assert!(
            !scanned
                .prod_identifiers
                .contains("superseded_v0_test_zombie")
        );
        assert!(
            scanned
                .test_identifiers
                .contains("superseded_v0_test_zombie")
        );
        assert!(scanned.prod_identifiers.contains("wired_real_doorknob"));
        assert!(scanned.prod_identifiers.contains("second_wired_doorknob"));

        let mut ui_map = BTreeMap::new();
        ui_map.insert(
            "apps/ui/src/panel.rs".to_string(),
            (sample.to_string(), scanned),
        );
        let audit = verify_ui_doorknobs_balanced(
            &ui_map,
            &[
                "wired_real_doorknob(".to_string(),
                "second_wired_doorknob(".to_string(),
            ],
            &["fake_string_doorknob(".to_string()],
        );
        assert!(audit.missing_enforced_tokens.is_empty());
        assert_eq!(
            audit.pending_staged_tokens,
            vec!["fake_string_doorknob(".to_string()]
        );
    }

    #[test]
    fn root_pinned_reachability_protects_staged_bite1_and_catches_d1_d2_d3() {
        let mut graph = BTreeMap::new();
        let mut insert_node =
            |id: &str, is_test: bool, allow_dead: bool, prod: &[&str], tst: &[&str]| {
                graph.insert(
                    id.to_string(),
                    SymbolNode {
                        id: id.to_string(),
                        declaring_file: "crates/core/src/lib.rs".to_string(),
                        is_test_item: is_test,
                        has_allow_dead_code: allow_dead,
                        prod_callees: prod.iter().map(|s| (*s).to_string()).collect(),
                        test_callees: tst.iter().map(|s| (*s).to_string()).collect(),
                    },
                );
            };
        insert_node("app_main", false, false, &["live_dsp"], &[]);
        insert_node("live_dsp", false, false, &[], &[]);
        insert_node("staged_new_engine", false, false, &["live_dsp"], &[]);
        insert_node("d1_pub_orphan", false, false, &[], &[]);
        insert_node("d2_old_v0_zombie", false, false, &[], &[]);
        insert_node("test_old_v0", true, false, &[], &["d2_old_v0_zombie"]);
        insert_node("d3_dead_shim", false, true, &[], &[]);

        let roots: BTreeSet<String> = ["app_main"].into_iter().map(String::from).collect();
        let staged: BTreeSet<String> = ["staged_new_engine"]
            .into_iter()
            .map(String::from)
            .collect();
        let dead = classify_graph_dead_and_zombie_code(&graph, &roots, &staged);

        assert!(!dead.iter().any(|c| c.symbol_or_file == "staged_new_engine"));
        assert!(dead.iter().any(|c| c.symbol_or_file == "d1_pub_orphan"
            && c.class == DeadCodeClass::D1PhantomPublicOrphan));
        assert!(dead.iter().any(|c| c.symbol_or_file == "d2_old_v0_zombie"
            && c.class == DeadCodeClass::D2TestOnlyZombie));
        assert!(dead.iter().any(
            |c| c.symbol_or_file == "d3_dead_shim" && c.class == DeadCodeClass::D3DeadShimMask
        ));
    }

    #[test]
    fn anti_web_spoke_auditor_flags_sideways_spoke_imports_and_ceiling_breaches() {
        let mut files = BTreeMap::new();
        files.insert(
            "apps/ui/src/panels/import_spoke.rs".to_string(),
            scan_rust_source_balanced("pub fn run() { super::export_spoke::helper(); }"),
        );
        files.insert(
            "apps/ui/src/panels/export_spoke.rs".to_string(),
            scan_rust_source_balanced(&"pub fn helper() {}\n".repeat(1850)),
        );
        let rep = audit_spoke_ceilings_and_sideways_web(
            &files,
            1200,
            1800,
            &BTreeMap::new(),
            "apps/ui/src/panels/",
        );
        assert_eq!(rep.sideways_spoke_imports.len(), 1);
        assert_eq!(rep.hard_ceiling_violations.len(), 1);
    }

    #[test]
    fn batch_size_optimization_proves_easy_batch_medium_slice_and_singleton_hard() {
        let (b_easy, _) = optimal_tier_batch_size(0.96, 45.0, 6.0, 0.05, 1100.0, 45.0, 4096.0);
        let (b_med, _) = optimal_tier_batch_size(0.84, 45.0, 18.0, 4.5, 1300.0, 220.0, 4096.0);
        let (b_hard, c_h1) = optimal_tier_batch_size(0.45, 45.0, 60.0, 35.0, 1650.0, 450.0, 4096.0);
        let c_h10 = expected_cost_per_cleared_card(10, 0.45, 45.0, 60.0, 35.0);

        assert!((7..=9).contains(&b_easy));
        assert!((2..=3).contains(&b_med));
        assert_eq!(b_hard, 1);
        assert!(c_h10 / c_h1 > 2000.0);
    }

    #[test]
    fn hard_cruncher_recovers_from_oom_via_gear_downshift_and_blocks_falsified_repeats() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("craftrig_unit_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        let target: PathBuf = dir.join("kernel.rs");
        fs::write(&target, b"pub fn solve() -> u32 { 0 }\n").expect("seed");

        let mut cruncher =
            HardCardCruncher::new("KINGPIN-07", dir.join("state"), target.clone()).expect("new");
        cruncher
            .begin_compile_probe(HardSubstep::SubstepAFailingReproTest)
            .expect("probe A");
        fs::write(
            &target,
            b"pub fn solve() -> u32 { 0 }\n#[test] fn t() { assert_eq!(solve(), 7); }\n",
        )
        .expect("edit A");
        cruncher
            .commit_verified_substep(HardSubstep::SubstepAFailingReproTest)
            .expect("commit A");

        cruncher
            .begin_compile_probe(HardSubstep::SubstepBIsolatedCoreFix)
            .expect("probe B");
        fs::write(&target, b"TRUNCATED_OOM").expect("corrupt");
        let diag = cruncher.recover_on_resume().expect("recover OOM");
        assert_eq!(
            diag,
            RecoveryDiagnosis::RecoveredFromOomCrashDownshiftedGear {
                restored_substep: HardSubstep::SubstepBIsolatedCoreFix,
                old_gear: CompileGear::G0StandardSingleCrate,
                new_gear: CompileGear::G1LowRamSingleThreadNoDebug,
            }
        );
        assert_eq!(cruncher.falsified_ledger.len(), 0);

        let wrong = b"pub fn solve() -> u32 { 3 }\n";
        assert!(cruncher.check_not_already_falsified(wrong).is_ok());
        cruncher
            .record_falsified_and_rollback(wrong, "wrong_const_3", "expected 7, got 3")
            .expect("falsify");
        assert!(cruncher.check_not_already_falsified(wrong).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn anti_flattery_witness_and_prompt_menu_enforce_oracle_and_no_crime_no_edit() {
        assert!(validate_breaking_input_card("make cleaner style").is_err());
        assert!(validate_breaking_input_card("Fsst2::new(usize::MAX, 48_000)").is_ok());

        let tree = sha256_hex(b"clean_tree");
        let oracle = sha256_hex(b"assert!(db < 0.25);");
        let weakened = sha256_hex(b"assert!(db < 3.00);");
        assert!(
            mint_machine_green_witness(&GreenWitnessInputs {
                tree_merkle_sha256: &tree,
                live_oracle_sha256: &weakened,
                locked_oracle_sha256: &oracle,
                discipline_violations: 0,
                missing_enforced_doorknobs: 0,
                dead_shim_files: 0,
                hard_topology_violations: 0,
                open_defect_cards: 0,
                unread_rooms: 0,
            })
            .is_err()
        );
        assert!(
            mint_machine_green_witness(&GreenWitnessInputs {
                tree_merkle_sha256: &tree,
                live_oracle_sha256: &oracle,
                locked_oracle_sha256: &oracle,
                discipline_violations: 0,
                missing_enforced_doorknobs: 0,
                dead_shim_files: 0,
                hard_topology_violations: 0,
                open_defect_cards: 0,
                unread_rooms: 0,
            })
            .is_ok()
        );

        let stage = decide_priority_stage(&PriorityStageInputs {
            active_interrupt: None,
            discipline_violations: 0,
            pending_doorknobs: 6,
            hard_web_violations: 0,
            unread_rooms: 0,
            open_easy: 0,
            open_medium: 0,
            next_hard_card: None,
            dead_candidates: 2,
            unverified_seal_reason: None,
            container_ram_mib: 4096.0,
        });
        assert_eq!(
            stage,
            RigStageSummary::MidtermDoorknobAlignment {
                pending_doorknobs: 6
            }
        );
        let menu = build_prompt_menu(&stage, 2, 4);
        assert_eq!(menu[0].slot, 1);
        assert_eq!(menu[3].slot, 4);

        let cfg = CraftRigRepoConfig::parse_json_str(
            r#"{"project_name":"vectracraft-vx","soft_warn_lines":1200,"hard_ceiling_lines":1800,"scan_roots":["crates","apps"],"grandfathered_line_budgets":{"apps/a.rs":7000}}"#,
        );
        assert_eq!(cfg.project_name, "vectracraft-vx");
        assert_eq!(cfg.grandfathered_line_budgets.get("apps/a.rs"), Some(&7000));
    }

    #[test]
    fn storytold_pure_rust_cartridge_enforces_python_ban_panic_ban_sdk_layer_and_ear_gate() {
        let mut cartridge = DisciplineCartridge {
            profile_id: "storytold-pure-rust-artcraft".to_string(),
            philosophy_summary:
                "100% safe Rust, zero Python, 3-pane spine isolation, ear sign-off.".to_string(),
            forbidden_file_suffixes: vec![".py".to_string(), "CLAUDE.md".to_string()],
            banned_prod_patterns: vec![".unwrap(".to_string()],
            forbidden_layer_imports: vec![(
                "crates/vc-codec/".to_string(),
                "vectracraft_mono".to_string(),
            )],
            human_sensory_gates: vec!["v18_human_listening".to_string()],
        };
        cartridge.apply_compiled_correction(CompiledCorrectionPredicate::BannedProdPattern(
            ".expect(".to_string(),
        ));

        let files = vec![
            "crates/vc-codec/src/lib.rs".to_string(),
            "scripts/helper.py".to_string(),
        ];
        let mut scanned = BTreeMap::new();
        scanned.insert(
            "crates/vc-codec/src/lib.rs".to_string(),
            scan_rust_source_balanced(
                "use vectracraft_mono::foo; pub fn bad() { let x = Some(1).unwrap(); let _ = x; }",
            ),
        );
        let ledgers = vec![r#"{"v18_human_listening": "PASS"}"#.to_string()];

        let rep = audit_workspace_against_discipline(&cartridge, &files, &scanned, &ledgers);
        assert_eq!(rep.forbidden_file_hits.len(), 1);
        assert_eq!(rep.banned_pattern_hits.len(), 1);
        assert_eq!(rep.layer_import_violations.len(), 1);
        assert_eq!(
            rep.usurped_human_gates,
            vec!["v18_human_listening".to_string()]
        );
    }

    #[test]
    fn embedded_nostd_firmware_cartridge_proves_agnostic_adaptation_to_different_user_discipline() {
        // Completely different user & domain: bare-metal C + no_std Rust firmware where `.py` build
        // tooling and bounded `unsafe` register blocks ARE permitted, while `std::`, `malloc(`, and
        // `hal/ -> ui_hud` are forbidden, and `oscilloscope_jitter_bench` is the human hardware gate!
        let firmware_cartridge = DisciplineCartridge {
            profile_id: "embedded-nostd-rtos".to_string(),
            philosophy_summary: "Bare-metal deterministic RTOS: allow unsafe MMIO, ban std/heap."
                .to_string(),
            forbidden_file_suffixes: Vec::new(),
            banned_prod_patterns: vec!["std::".to_string(), "malloc(".to_string()],
            forbidden_layer_imports: vec![("firmware/hal/".to_string(), "ui_hud".to_string())],
            human_sensory_gates: vec!["oscilloscope_jitter_bench".to_string()],
        };

        let files = vec![
            "firmware/hal/spi_dma.rs".to_string(),
            "tools/flash_board.py".to_string(), // Legal under this user's cartridge!
        ];
        let mut scanned = BTreeMap::new();
        scanned.insert(
            "firmware/hal/spi_dma.rs".to_string(),
            scan_rust_source_balanced(
                "// SAFETY: MMIO register write\npub fn write_reg() { unsafe { core::ptr::read_volatile(0 as *const u32); } }",
            ),
        );
        let ledgers = vec![r#"{"oscilloscope_jitter_bench": "PENDING_HUMAN"}"#.to_string()];

        let clean_rep =
            audit_workspace_against_discipline(&firmware_cartridge, &files, &scanned, &ledgers);
        assert_eq!(
            clean_rep.total_violations(),
            0,
            "CraftRig must honor the embedded user's unsafe/Python allowance with 0 false violations!"
        );

        // Now plant a heap `std::vec` leak inside `firmware/hal/spi_dma.rs` -> Caught immediately!
        scanned.insert(
            "firmware/hal/spi_dma.rs".to_string(),
            scan_rust_source_balanced("pub fn leak() { let _v = std::vec::Vec::<u8>::new(); }"),
        );
        let dirty_rep =
            audit_workspace_against_discipline(&firmware_cartridge, &files, &scanned, &ledgers);
        assert_eq!(dirty_rep.banned_pattern_hits.len(), 1);
    }

    #[test]
    fn archaeological_discovery_infers_cartridge_and_three_socratic_calibration_questions() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("craftrig_arch_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).expect("mkdir");
        fs::write(
            dir.join("src/lib.rs"),
            b"#![forbid(unsafe_code)]\npub fn pure_add(a: i32, b: i32) -> i32 { a + b }\n",
        )
        .expect("write rs");

        let disc = discover_discipline_archaeology(&dir);
        assert_eq!(disc.rust_files_count, 1);
        assert_eq!(disc.forbid_unsafe_files, 1);
        assert_eq!(disc.panic_free_prod_rust_files, 1);
        assert!(
            disc.inferred_cartridge
                .forbidden_file_suffixes
                .iter()
                .any(|ext| ext == ".py")
        );
        assert!(
            disc.inferred_cartridge
                .banned_prod_patterns
                .iter()
                .any(|pat| pat == ".unwrap(")
        );
        assert_eq!(disc.socratic_calibration_questions.len(), 3);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn v02_extern_c_integration_tests_and_tidy_verified_keep_clear_false_dead_candidates() {
        use crate::lexer_and_tidy::scan_workspace_dead_code_candidates;
        let mut files = BTreeMap::new();
        files.insert(
            "vectracraft-vx-mono/src/ffi.rs".to_string(),
            scan_rust_source_balanced(
                r#"
                #[unsafe(no_mangle)]
                pub extern "C" fn sc_mono_ffi_process() {}
                pub fn integration_tested_helper() {}
                pub fn verified_public_catalog_api() {}
                pub fn genuine_unreferenced_orphan() {}
                "#,
            ),
        );
        files.insert(
            "vectracraft-vx-mono/tests/plugin_integration.rs".to_string(),
            scan_rust_source_balanced("fn check() { integration_tested_helper(); }"),
        );

        let cands = scan_workspace_dead_code_candidates(
            &files,
            &[],
            &BTreeSet::new(),
            &["verified_public_catalog_api".to_string()],
        );
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0].symbol_or_file, "genuine_unreferenced_orphan");
    }

    #[test]
    fn v02_live_fleet_baton_detects_new_and_hash_modified_files_and_active_queues() {
        use crate::config_and_json::inspect_live_fleet_baton;
        let clean_sha = sha256_hex(b"unchanged");
        let dirty_sha = sha256_hex(b"modified_in_bite_5b");
        let baton_json = format!(
            r#"{{
              "tier1_peon_queue": [{{"id": "T1-A", "status": "open"}}, {{"id": "T1-B", "status": "fixed"}}],
              "tier2_structural_queue": [],
              "tier3_kingpin_queue": [{{"id": "K3-SOLO", "status": "open"}}],
              "territory_map": {{
                "crates/a.rs": {{"lines": 300, "sha256": "{clean_sha}", "blocks": [{{"block_index": 0, "patrolled": true}}]}},
                "apps/panels.rs": {{"lines": 850, "sha256": "{clean_sha}", "blocks": [{{"block_index": 0, "patrolled": true}}, {{"block_index": 1, "patrolled": true}}, {{"block_index": 2, "patrolled": true}}]}}
              }}
            }}"#
        );

        let mut live = BTreeMap::new();
        live.insert("crates/a.rs".to_string(), (clean_sha, 300));
        // Modified file (850 lines -> 3 rooms dirty) + brand-new spoke file (500 lines -> 2 rooms dirty) = 5 unread rooms!
        live.insert("apps/panels.rs".to_string(), (dirty_sha, 850));
        live.insert(
            "apps/volume_v_spokes.rs".to_string(),
            (sha256_hex(b"new_spoke"), 500),
        );

        let snap = inspect_live_fleet_baton(&baton_json, &live);
        assert_eq!(snap.unread_400_line_rooms, 5);
        assert_eq!(snap.open_easy, 1);
        assert_eq!(snap.open_medium, 0);
        assert_eq!(snap.next_hard_card, Some(("K3-SOLO".to_string(), 1)));
    }

    #[test]
    fn v02_pressing_slot_1_coasts_all_the_way_through_every_stage_to_converged_green() {
        use crate::config_and_json::inspect_pending_ingest_bite;
        let q_json = r#"{"bites":[{"bite_id":"BITE_1","status":"completed"},{"bite_id":"BITE_5B","status":"pending"}]}"#;
        let intr = inspect_pending_ingest_bite(q_json);
        assert_eq!(intr, Some(("BITE_5B".to_string(), 2)));

        // Step 1: Pending Bite -> ActiveInterruptBite
        let s1 = decide_priority_stage(&PriorityStageInputs {
            active_interrupt: intr,
            discipline_violations: 0,
            pending_doorknobs: 4,
            hard_web_violations: 0,
            unread_rooms: 3,
            open_easy: 1,
            open_medium: 0,
            next_hard_card: None,
            dead_candidates: 5,
            unverified_seal_reason: None,
            container_ram_mib: 4096.0,
        });
        assert!(matches!(s1, RigStageSummary::ActiveInterruptBite { .. }));

        // Step 2: Bite done, doorknobs wired, 3 modified rooms dirty -> PatrolUnreadRooms(3)
        let s2 = decide_priority_stage(&PriorityStageInputs {
            active_interrupt: None,
            discipline_violations: 0,
            pending_doorknobs: 0,
            hard_web_violations: 0,
            unread_rooms: 3,
            open_easy: 1,
            open_medium: 0,
            next_hard_card: None,
            dead_candidates: 5,
            unverified_seal_reason: None,
            container_ram_mib: 4096.0,
        });
        assert_eq!(s2, RigStageSummary::PatrolUnreadRooms { unread_rooms: 3 });

        // Step 3: Patrol done -> DrainEasyBatch -> SafeDeadCodeTidy -> ConvergedGreen!
        let s_done = decide_priority_stage(&PriorityStageInputs {
            active_interrupt: None,
            discipline_violations: 0,
            pending_doorknobs: 0,
            hard_web_violations: 0,
            unread_rooms: 0,
            open_easy: 0,
            open_medium: 0,
            next_hard_card: None,
            dead_candidates: 0,
            unverified_seal_reason: None,
            container_ram_mib: 4096.0,
        });
        assert_eq!(s_done, RigStageSummary::ConvergedGreen);
    }

    #[test]
    fn v02_marathon_governor_blocks_13_minute_early_exit_and_yields_at_45m_or_converged_green() {
        use crate::cruncher_and_scheduler::{
            DEFAULT_MARATHON_TARGET_SECS, MarathonDirective, evaluate_marathon_pacing,
        };
        let active_stage = RigStageSummary::PatrolUnreadRooms { unread_rooms: 12 };

        // At 13 minutes (780s < 2700s) with 3,200 MiB RAM free -> MUST auto-chain next Slot [1] in same turn!
        let at_13m =
            evaluate_marathon_pacing(13 * 60, DEFAULT_MARATHON_TARGET_SECS, 3200.0, &active_stage);
        assert_eq!(
            at_13m,
            MarathonDirective::AutoChainNextSlot1InSameTurn {
                elapsed_secs: 780,
                target_secs: 2700,
                remaining_secs: 1920,
            }
        );

        // At 46 minutes (2760s >= 2700s) -> Clean checkpoint yield!
        let at_46m =
            evaluate_marathon_pacing(46 * 60, DEFAULT_MARATHON_TARGET_SECS, 3200.0, &active_stage);
        assert_eq!(
            at_46m,
            MarathonDirective::YieldCleanCheckpointTargetReached {
                elapsed_secs: 2760,
                target_secs: 2700,
            }
        );

        // At 18 minutes when 100% ConvergedGreen -> Stops cleanly at finish line without fake busywork!
        let at_finish = evaluate_marathon_pacing(
            18 * 60,
            DEFAULT_MARATHON_TARGET_SECS,
            3200.0,
            &RigStageSummary::ConvergedGreen,
        );
        assert_eq!(
            at_finish,
            MarathonDirective::YieldConvergedGreen { elapsed_secs: 1080 }
        );
    }

    #[test]
    fn v03_cargo_lock_v4_semver_resorter_preserves_exact_cargo_ordering() {
        use crate::brand_migrator::resort_cargo_lock_v4;
        let raw = "# Lock\nversion = 4\n\n[[package]]\nname = \"vectracraft-mono\"\nversion = \"0.1.0\"\ndependencies = [\n \"vc-reperform\",\n \"vc-core\",\n]\n\n[[package]]\nname = \"adler2\"\nversion = \"0.10.0\"\n\n[[package]]\nname = \"adler2\"\nversion = \"0.2.0\"\n";
        let sorted = resort_cargo_lock_v4(raw);
        let p_02 = sorted.find("version = \"0.2.0\"").unwrap();
        let p_010 = sorted.find("version = \"0.10.0\"").unwrap();
        let p_vc = sorted.find("name = \"vectracraft-mono\"").unwrap();
        assert!(p_02 < p_010 && p_010 < p_vc);
        let d_core = sorted.find(" \"vc-core\"").unwrap();
        let d_rep = sorted.find(" \"vc-reperform\"").unwrap();
        assert!(d_core < d_rep);
    }

    #[test]
    fn v03_brand_migrator_erases_legacy_tokens_updates_hashes_and_purges_plan() {
        use crate::brand_migrator::{BrandMigrationPlan, execute_brand_migration};
        use crate::sha256::sha256_hex;
        let tmp = std::env::temp_dir().join(format!("craftrig_v03_mig_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("oldbrand-mono/src")).unwrap();
        std::fs::write(
            tmp.join("oldbrand-mono/src/lib.rs"),
            "pub const BANNER: &str = \"OldBrand Engine\";\n",
        )
        .unwrap();
        for f in [
            "Cargo.toml",
            "README.md",
            "NATIVE-GUITAR.md",
            "REPRODUCE.md",
            "THIRD-PARTY.md",
            "MIGRATION.tsv",
            "RETIRED-DELETIONS.tsv",
        ] {
            std::fs::write(tmp.join("oldbrand-mono").join(f), "OldBrand\n").unwrap();
        }
        std::fs::write(tmp.join("LICENSE"), "OldBrand License\n").unwrap();
        let old_lic_sha = sha256_hex(b"OldBrand License\n");
        std::fs::write(
            tmp.join("STATE.json"),
            format!(
                "{{\n  \"license_sha256\": \"{old_lic_sha}\",\n  \"verified_sha256_map\": {{\n    \"oldbrand-mono/src/lib.rs\": \"{old_lic_sha}\"\n  }}\n}}\n"
            ),
        )
        .unwrap();

        let plan_json = r#"{
          "legacy_probe_prefix": "old",
          "legacy_probe_suffix": "brand",
          "target_lower_fallback": "vectracraft",
          "path_moves": [["oldbrand-mono", "vectracraft-mono"]],
          "exact_replacements": [
            {"from_prefix": "Old", "from_suffix": "Brand", "to": "VectraCraft"},
            {"from_prefix": "old", "from_suffix": "brand", "to": "vectracraft"}
          ],
          "file_writes": [["LICENSE", "VectraCraft VCSAL-1.0\n"]],
          "source_manifest_crate_dir": "vectracraft-mono",
          "state_json_path": "STATE.json",
          "self_purge_plan_file": true
        }"#;
        let plan_file = tmp.join("plan.json");
        std::fs::write(&plan_file, plan_json).unwrap();
        let plan = BrandMigrationPlan::from_json_str(plan_json).unwrap();
        let receipt = execute_brand_migration(&tmp, &plan_file, &plan).unwrap();
        assert_eq!(receipt.moved_paths, 1);
        assert_eq!(receipt.residual_legacy_hits, 0);
        assert!(!plan_file.exists());
        assert!(tmp.join("vectracraft-mono/SOURCE-SHA256.json").exists());
        let new_state = std::fs::read_to_string(tmp.join("STATE.json")).unwrap();
        let expected_lic_sha = sha256_hex(b"VectraCraft VCSAL-1.0\n");
        assert!(new_state.contains(&expected_lic_sha));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn v03_single_stage_prompt_menu_targets_full_stages_and_monoliths() {
        use crate::cruncher_and_scheduler::build_prompt_menu_with_backlog;

        // When active queues are converged but 20 monoliths remain, Slot [1] targets the monolith split stage directly.
        let green_with_backlog = build_prompt_menu_with_backlog(
            &RigStageSummary::ConvergedGreen,
            0,
            20,
            Some("vectracraft-mono/src/reperform.rs (10362L)"),
        );
        assert!(green_with_backlog[0].headline.contains("reperform.rs"));
        assert!(
            green_with_backlog[0]
                .copy_paste_prompt
                .contains("STAGE FOCUS (1 STAGE — MONOLITH SPOKE-SPLIT)")
        );
        assert!(
            green_with_backlog[0]
                .copy_paste_prompt
                .contains("Do NOT stop after 35-60 seconds")
        );
        // Slot [2] is a full hardening stage (never a 10-second read-only audit stub).
        assert!(
            !green_with_backlog[1]
                .copy_paste_prompt
                .contains("(read-only)")
        );
        assert!(
            green_with_backlog[1]
                .copy_paste_prompt
                .contains("STAGE FOCUS (1 STAGE")
        );
        // Slot [3] runs the full sequential crate verification & seal stage.
        assert!(
            green_with_backlog[2]
                .copy_paste_prompt
                .contains("FULL MULTI-MANIFEST COMPILE")
        );

        // On active non-green stages, Slot [1] enforces draining the ENTIRE stage to 0.
        let patrol_menu = build_prompt_menu_with_backlog(
            &RigStageSummary::PatrolUnreadRooms { unread_rooms: 14 },
            0,
            20,
            Some("vectracraft-mono/src/reperform.rs (10362L)"),
        );
        for entry in &patrol_menu {
            assert!(
                entry.copy_paste_prompt.contains("STAGE FOCUS (1 STAGE"),
                "slot {} missing single-stage framing: {}",
                entry.slot,
                entry.copy_paste_prompt
            );
        }
        assert!(
            patrol_menu[0]
                .copy_paste_prompt
                .contains("until 100% of this stage reaches 0")
        );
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
        use crate::config_and_json::{VerificationGateReceipt, check_release_seal_freshness};
        use crate::cruncher_and_scheduler::{
            DEFAULT_MARATHON_TARGET_SECS, MarathonDirective, evaluate_marathon_pacing,
        };

        let live_merkle = sha256_hex(b"commit_b6964ce_with_gpui_edit");
        let stale_merkle = sha256_hex(b"older_commit");
        let stale_rec = VerificationGateReceipt {
            verified_tree_merkle_sha256: stale_merkle,
            checked_manifests_count: 5,
            cargo_deny_verified: true,
            node_verifiers_count: 4,
        };

        // Case A: FLEET_BATON clean_baseline_green_gate_verified is false -> blocked!
        let reason_a = check_release_seal_freshness(Some(&stale_rec), &live_merkle, false);
        assert!(reason_a.is_some());

        // Case B: baton flag true, yet Merkle changed since last compile receipt -> blocked!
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
        let pacing =
            evaluate_marathon_pacing(12 * 60, DEFAULT_MARATHON_TARGET_SECS, 3200.0, &stage);
        assert!(matches!(
            pacing,
            MarathonDirective::AutoChainNextSlot1InSameTurn { .. }
        ));

        // Case C: Receipt matches live Merkle AND baton flag is true -> genuine ConvergedGreen!
        let fresh_rec = VerificationGateReceipt {
            verified_tree_merkle_sha256: live_merkle.clone(),
            ..stale_rec
        };
        assert_eq!(
            check_release_seal_freshness(Some(&fresh_rec), &live_merkle, true),
            None
        );
    }

    #[test]
    fn v04_per_crate_merkle_hardening_ledger_tracks_progress_and_invalidates_on_edit() {
        use crate::config_and_json::{
            compute_per_crate_merkle_digests, evaluate_crate_hardening_progress,
        };
        use crate::cruncher_and_scheduler::build_prompt_menu_v04;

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

        // Modifying `crates/vc-qa/src/lib.rs` automatically invalidates `crates/vc-qa` in the ledger!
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
}
