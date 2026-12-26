#![forbid(unsafe_code)]
//! CraftRig (`craft-rig`): Universal Epistemic Convergence Engine & Pluggable Discipline Compiler.
//!
//! Separates **Epistemic Logic** (immutable laws of falsifiable convergence, preemptible scheduling,
//! 4-gear OOM recovery, reachability closure, anti-flattery witnesses, and `[1]..[4]` Prompt Menus)
//! from **User Discipline Cartridges** (composable language, architecture, red-line, and human
//! sensory sign-off predicates discovered or configured per creator and domain).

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
            r#"{"project_name":"spectracraft","soft_warn_lines":1200,"hard_ceiling_lines":1800,"scan_roots":["crates","apps"],"grandfathered_line_budgets":{"apps/a.rs":7000}}"#,
        );
        assert_eq!(cfg.project_name, "spectracraft");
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
                "spectracraft_mono".to_string(),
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
                "use spectracraft_mono::foo; pub fn bad() { let x = Some(1).unwrap(); let _ = x; }",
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
}
