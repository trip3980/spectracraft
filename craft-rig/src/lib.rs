#![forbid(unsafe_code)]
//! CraftRig (`craft-rig` `v0.6.0`): Universal Epistemic Convergence Engine, Pluggable Discipline
//! Compiler, Hardware-Probed GUI Admission Controller, Static GPUI/Tauri Contract Referee,
//! & Two-Tier Incremental Multi-Manifest Referee.

pub mod brand_migrator;
pub mod config_and_json;
pub mod container_diet;
pub mod cruncher_and_scheduler;
pub mod discipline_compiler;
pub mod lexer_and_tidy;
pub mod sha256;
pub mod ui_contract_referee;

#[cfg(test)]
mod tests {
    use crate::config_and_json::{
        CraftRigRepoConfig, SEAL_TIER_FULL_NATIVE, SEAL_TIER_SANDBOX_HEADLESS,
        VerificationGateReceipt, check_release_seal_freshness,
        check_release_seal_freshness_with_policy, compute_per_crate_merkle_digests,
        default_retired_ui_member_tokens, evaluate_crate_hardening_progress,
        inspect_live_fleet_baton, inspect_pending_ingest_bite, load_verification_gate_receipt,
        save_verification_gate_receipt,
    };
    use crate::container_diet::{
        ContainerMemoryTelemetry, ManifestAdmissionPlan, build_clippy_invocations_for_manifest,
        build_headless_clippy_invocations_for_manifest, collect_manifest_rust_source_files,
        detect_manifest_rust_edition, detect_orphan_zero_dep_package_lock,
        order_manifests_heavy_git_last, package_json_has_zero_npm_deps, parse_cgroup_headroom_mib,
        plan_manifest_admission,
    };
    use crate::cruncher_and_scheduler::{
        CompileGear, DEFAULT_MARATHON_TARGET_SECS, GreenWitnessInputs, HardCardCruncher,
        HardSubstep, MarathonDirective, PriorityStageInputs, RecoveryDiagnosis, RigStageSummary,
        build_prompt_menu, build_prompt_menu_v04, build_prompt_menu_with_backlog,
        decide_priority_stage, evaluate_marathon_pacing, expected_cost_per_cleared_card,
        mint_machine_green_witness, mint_machine_green_witness_v06, optimal_tier_batch_size,
        validate_breaking_input_card,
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
            HardCardCruncher::new("HARD-CARD-07", dir.join("state"), target.clone()).expect("new");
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
            mint_machine_green_witness_v06(
                &GreenWitnessInputs {
                    tree_merkle_sha256: &tree,
                    live_oracle_sha256: &oracle,
                    locked_oracle_sha256: &oracle,
                    discipline_violations: 0,
                    missing_enforced_doorknobs: 0,
                    dead_shim_files: 0,
                    hard_topology_violations: 0,
                    open_defect_cards: 0,
                    unread_rooms: 0,
                },
                1,
            )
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
            "tools/flash_board.py".to_string(),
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
        assert_eq!(clean_rep.total_violations(), 0);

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
                .contains(&".py".to_string())
        );
        assert!(
            disc.inferred_cartridge
                .banned_prod_patterns
                .contains(&".unwrap(".to_string())
        );
        assert_eq!(disc.socratic_calibration_questions.len(), 3);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn v02_extern_c_integration_tests_and_tidy_verified_keep_clear_false_dead_candidates() {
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
        let q_json = r#"{"bites":[{"bite_id":"BITE_1","status":"completed"},{"bite_id":"BITE_5B","status":"pending"}]}"#;
        let intr = inspect_pending_ingest_bite(q_json);
        assert_eq!(intr, Some(("BITE_5B".to_string(), 2)));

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
        let active_stage = RigStageSummary::PatrolUnreadRooms { unread_rooms: 12 };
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

        let at_46m =
            evaluate_marathon_pacing(46 * 60, DEFAULT_MARATHON_TARGET_SECS, 3200.0, &active_stage);
        assert_eq!(
            at_46m,
            MarathonDirective::YieldCleanCheckpointTargetReached {
                elapsed_secs: 2760,
                target_secs: 2700,
            }
        );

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
        let pacing =
            evaluate_marathon_pacing(12 * 60, DEFAULT_MARATHON_TARGET_SECS, 3200.0, &stage);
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

        let gpui_inv =
            build_clippy_invocations_for_manifest(&tmp, "apps/vectracraft-gpui/Cargo.toml");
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

        let rep =
            audit_ui_contracts_and_cross_crate_wiring(&files, "apps/vectracraft-gpui/src", &[]);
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
        assert_eq!(rep.violations.len(), 4);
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
        let collected =
            collect_manifest_rust_source_files(&tmp, "apps/vectracraft-gpui/Cargo.toml");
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
        assert!(
            check_release_seal_freshness_with_policy(Some(&loaded), &merkle, true, true).is_some()
        );
        let reusable_for_ci = loaded.reusable_steps_for_merkle_with_policy(&merkle, true);
        assert_eq!(reusable_for_ci, vec!["manifest:Cargo.toml".to_string()]);

        let _ = fs::remove_dir_all(&tmp);
    }
}
