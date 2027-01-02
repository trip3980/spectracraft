// SPDX-License-Identifier: MIT OR Apache-2.0
#![allow(clippy::unwrap_used, clippy::expect_used)]
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Law 19 Unit Tests: Greenfield `craft-rig/state/` bootstrap,
//! `< 24 KiB` `RND_REPO_SNAPSHOT.json`, pre-flight `verify-cassette` Triad validation,
//! cold-chatbot heading aliases, and Five-Workflow Team Quickstart.

use crate::cassette_preflight_linter::{
    render_five_workflow_quickstart, verify_cassette_preflight,
};
use crate::causal_bundle_and_repair_guards::{
    PURE_NATIVE_NO_BROWSER_TOKEN, audit_comment_shaving_on_in_place_edit,
    build_causal_thread_bundle, count_workspace_lockfile_git_packages,
    measure_code_and_comment_lines, should_shield_cargo_git_db,
};
use crate::command_hygiene_and_toolchain_diet::{
    classify_non_oom_gate_failure_kind, evacuate_tmp_rustup_onto_var_tmp,
    heal_torn_cargo_registry_src_dirs, resolve_safe_disk_backed_toolchain_homes,
    should_auto_format_before_check, should_suppress_passive_wrapper_stall,
};
use crate::config_and_json::CraftRigRepoConfig;
use crate::deep_logic_audit_ledger::{
    DEEP_LOGIC_AUDIT_LEDGER_REL, evaluate_deep_audit_coverage, is_production_audit_module,
    validate_and_record_deep_logic_audit,
};
use crate::discipline_compiler::{MAX_IGNITION_BOOT_CARD_BYTES, audit_ignition_boot_cards};
use crate::greenfield_bootstrap::{
    CASSETTE_RND_PROTOCOL_REL, MAX_RND_SNAPSHOT_BYTES, RND_REPO_SNAPSHOT_REL,
    bootstrap_greenfield_workspace, emit_rnd_repo_snapshot, resolve_state_file_path,
};
use crate::onboarding_and_workspace_diet::{
    AIEXCLUDE_REL, ONBOARDING_RECEIPT_REL, apply_agnostic_onboarding_optimizations,
    plan_agnostic_onboarding_optimizations, render_pre_optimization_advisory_prompt,
};
use crate::phase_continuity_and_leg_governor::{
    CONTINUITY_BATON_REL, DEFAULT_MAX_SCAN_LEG_BYTES, DEFAULT_MAX_SCAN_LEG_ROOMS,
    LOW_HEADROOM_MAX_SCAN_LEG_BYTES, LOW_HEADROOM_MAX_SCAN_LEG_ROOMS, compute_scan_leg_budget,
    evaluate_scan_continuity, load_or_seed_continuity_baton, partition_rooms_into_scan_legs,
    reconcile_clipboard_walk_for_file_splits, record_clipboard_walk_step,
    record_closed_ticket_batch_in_continuity, record_start_of_new_clipboard_walk,
};
use crate::pre_ingest_cartridge::{
    CartridgeRole, DEFAULT_MAX_CARTRIDGE_BYTES, DEFAULT_MAX_SPINE_BYTES,
    classify_and_measure_cartridge,
};
use crate::prompt_cassette_interceptor::parse_prompt_into_operations;
use crate::shopkeeper_and_clipboard::{
    advance_or_peek_clipboard_walk, save_clipboard_walk_state, start_fresh_clipboard_walk,
};
use std::env;
use std::fs;
use std::path::Path;

#[test]
fn law19_modules_obey_24kib_attention_page_and_zero_brand_leakage() {
    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let brand_a = format!("{}{}", "vectra", "craft");
    let brand_b = format!("{}{}", "spectra", "craft");
    for fname in [
        "patrol_receipt_compactor.rs",
        "greenfield_bootstrap.rs",
        "cassette_preflight_linter.rs",
        "onboarding_and_workspace_diet.rs",
        "command_hygiene_and_toolchain_diet.rs",
        "phase_continuity_and_leg_governor.rs",
        "deep_logic_audit_ledger.rs",
        "causal_bundle_and_repair_guards.rs",
    ] {
        let body = fs::read_to_string(src_dir.join(fname)).unwrap();
        let lower = body.to_ascii_lowercase();
        assert!(!lower.contains(&brand_a), "`{fname}` leaked brand string");
        assert!(!lower.contains(&brand_b), "`{fname}` leaked brand string");
        let m = classify_and_measure_cartridge(
            fname,
            &body,
            DEFAULT_MAX_CARTRIDGE_BYTES,
            DEFAULT_MAX_SPINE_BYTES,
            1200,
        );
        assert!(
            m.prod_bytes <= DEFAULT_MAX_CARTRIDGE_BYTES,
            "`{fname}` exceeded 24,576 B ({} B)",
            m.prod_bytes
        );
        assert_ne!(m.role, CartridgeRole::MixedRoleViolation);
    }
}

#[test]
fn greenfield_init_bootstraps_zero_ghost_state_and_passes_law18_ignition() {
    let tmp = env::temp_dir().join("craftrig_law19_greenfield_init_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let rep =
        bootstrap_greenfield_workspace(&tmp, "Studio Prism", "pure-rust-craft", true).unwrap();
    assert_eq!(rep.project_slug, "studio-prism");
    assert!(tmp.join("craft-rig.json").is_file());
    assert!(tmp.join("Cargo.toml").is_file());
    assert!(tmp.join("crates/studio-prism-core/src/lib.rs").is_file());
    assert!(
        tmp.join("crates/studio-prism-core/src/tests_core.rs")
            .is_file()
    );
    assert!(tmp.join(CASSETTE_RND_PROTOCOL_REL).is_file());
    assert!(tmp.join(RND_REPO_SNAPSHOT_REL).is_file());
    assert_eq!(
        resolve_state_file_path(&tmp, "MASTER_COMPLETION_LEDGER.json"),
        tmp.join("craft-rig/state/MASTER_COMPLETION_LEDGER.json")
    );

    let ig = audit_ignition_boot_cards(&tmp, MAX_IGNITION_BOOT_CARD_BYTES);
    assert!(ig.is_clean(), "ignition status: {}", ig.short_status_line());
    assert_eq!(ig.checked_cards.len(), 3);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn rnd_repo_snapshot_stays_under_24kib_and_flags_near_ceiling_modules() {
    let tmp = env::temp_dir().join("craftrig_law19_snapshot_test");
    let _ = fs::remove_dir_all(&tmp);
    bootstrap_greenfield_workspace(&tmp, "Wave Loom", "pure-rust-craft", true).unwrap();

    let big_leaf = tmp.join("crates/wave-loom-core/src/near_ceiling.rs");
    let body = "// deterministic filler line\n".repeat(700);
    fs::write(&big_leaf, body.as_bytes()).unwrap();

    let cfg = CraftRigRepoConfig::load_from_path(&tmp.join("craft-rig.json")).unwrap();
    let snap = emit_rnd_repo_snapshot(&tmp, &cfg).unwrap();
    assert!(snap.snapshot_bytes <= MAX_RND_SNAPSHOT_BYTES);
    assert_eq!(snap.near_ceiling_count, 1);
    let raw_snap = fs::read_to_string(tmp.join(RND_REPO_SNAPSHOT_REL)).unwrap();
    assert!(raw_snap.contains("near_ceiling.rs"));
    assert!(raw_snap.contains("headroom_to_24kib"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn verify_cassette_preflight_catches_bad_headings_missing_anchors_panics_and_triad() {
    let tmp = env::temp_dir().join("craftrig_law19_verify_cassette_test");
    let _ = fs::remove_dir_all(&tmp);
    bootstrap_greenfield_workspace(&tmp, "craft-demo", "pure-rust-craft", true).unwrap();
    let cfg = CraftRigRepoConfig::load_from_path(&tmp.join("craft-rig.json")).unwrap();

    let h_move = concat!("##", "# MoveFile: `crates/craft-demo-core/src/old.rs`");
    let h_edit = concat!("##", "# Edit: `crates/craft-demo-core/src/lib.rs`");
    let fence4 = concat!("``", "``");

    let bad_prompt = format!(
        "{h_move}\n\n{h_edit}\n<<<<SEARCH\npub fn nonexistent_anchor() {{}}\n====\npub fn bad() {{ let _ = Some(1).unwrap(); }}\n>>>>REPLACE\n"
    );
    let bad_path = tmp.join(".aistudio/bad_cassette.md");
    fs::write(&bad_path, bad_prompt.as_bytes()).unwrap();

    let bad_rep = verify_cassette_preflight(&tmp, &cfg, &bad_path, true).unwrap();
    assert!(!bad_rep.is_clean());
    assert!(
        bad_rep
            .errors
            .iter()
            .any(|e| e.contains("unsupported Cassette action directive"))
    );
    assert!(
        bad_rep
            .errors
            .iter()
            .any(|e| e.contains("missing live-disk SEARCH anchor"))
    );

    let h_math = concat!("##", "# Edit: `docs/MATH_SPEC.md`");
    let h_create_alias = concat!(
        "##",
        "# CreateFile: `crates/craft-demo-core/src/filter_leaf.rs`"
    );
    let h_test_alias = concat!(
        "##",
        "# CreateFile: `crates/craft-demo-core/src/tests_filter.rs`"
    );
    let h_update_alias = concat!("##", "# Update: `crates/craft-demo-core/src/lib.rs`");

    let good_prompt = format!(
        "{h_math}\n<<<<SEARCH\nRecord derived equations, units, domain bounds, and falsification invariants here during `Phase 0` of every Chat R&D Cassette.\n====\nRecord derived equations, units, domain bounds, and falsification invariants here during `Phase 0` of every Chat R&D Cassette.\n\nLaw A1: Passive unity gain bound `|y[n]| <= ceiling`.\n>>>>REPLACE\n\n{h_create_alias}\n{fence4}rust\n#![forbid(unsafe_code)]\npub fn smooth_step_bounded(x: f64) -> f64 {{\n    x.clamp(0.0, 1.0)\n}}\n{fence4}\n\n{h_test_alias}\n{fence4}rust\nuse crate::filter_leaf::smooth_step_bounded;\n\n#[test]\nfn verifies_unit_interval_bound() {{\n    assert_eq!(smooth_step_bounded(1.7), 1.0);\n    assert_eq!(smooth_step_bounded(-0.4), 0.0);\n}}\n{fence4}\n\n{h_update_alias}\n<<<<SEARCH\n#[cfg(test)]\nmod tests_core;\n====\npub mod filter_leaf;\n#[cfg(test)]\nmod tests_core;\n#[cfg(test)]\nmod tests_filter;\n>>>>REPLACE\n"
    );
    let good_path = tmp.join(".aistudio/good_cassette.md");
    fs::write(&good_path, good_prompt.as_bytes()).unwrap();

    let ops = parse_prompt_into_operations(&good_prompt);
    assert_eq!(ops.len(), 4);
    let good_rep = verify_cassette_preflight(&tmp, &cfg, &good_path, true).unwrap();
    assert!(
        good_rep.is_clean(),
        "unexpected errors: {:?}",
        good_rep.errors
    );
    assert!(good_rep.touches_domain_rs);
    assert!(good_rep.updates_math_spec);
    assert!(good_rep.includes_test_proof);

    let qs = render_five_workflow_quickstart("craft-demo");
    assert!(qs.contains("craft-rig init"));
    assert!(qs.contains("verify-cassette"));
    assert!(qs.contains(CASSETTE_RND_PROTOCOL_REL));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn law20_auto_onboarding_advises_outer_files_shields_aiexclude_and_emits_welcome() {
    let tmp = env::temp_dir().join("craftrig_law20_onboarding_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("crates/core/src")).unwrap();
    fs::create_dir_all(tmp.join("assets")).unwrap();
    fs::create_dir_all(tmp.join(".agents/skills/dummy")).unwrap();

    let core_rs = "#![forbid(unsafe_code)]\npub fn pure_add(a: i32, b: i32) -> i32 { a + b }\n";
    fs::write(tmp.join("crates/core/src/lib.rs"), core_rs.as_bytes()).unwrap();
    fs::write(
        tmp.join("Cargo.toml"),
        "[workspace]\nresolver = \"2\"\nmembers = [\"crates/core\"]\nexclude = [\"craft-rig\"]\n",
    )
    .unwrap();
    fs::write(tmp.join("CLAUDE.md"), "competing legacy prose").unwrap();
    fs::write(tmp.join(".agents/skills/dummy/SKILL.md"), "toy skill").unwrap();
    let heavy_blob = vec![b'x'; 70_000];
    fs::write(tmp.join("assets/heavy_table.bin"), &heavy_blob).unwrap();

    let cfg = CraftRigRepoConfig::default();
    let plan = plan_agnostic_onboarding_optimizations(&tmp, &cfg);
    assert!(!plan.already_onboarded);
    assert_eq!(plan.core_source_files_to_modify, 0);
    assert!(!plan.cargo_manifests_missing_zero_dwarf.is_empty());
    assert_eq!(plan.large_non_code_blobs.len(), 1);

    let advisory = render_pre_optimization_advisory_prompt(&plan);
    assert!(advisory.contains("Core project source files modified = 0"));
    assert!(advisory.contains("CLAUDE.md"));
    assert!(advisory.contains("Cargo.toml"));

    let outcome =
        apply_agnostic_onboarding_optimizations(&tmp, &cfg, "[Slot 2] Run Pass-1 Clipboard Walk")
            .unwrap();
    assert_eq!(outcome.core_source_files_modified, 0);
    assert_eq!(
        fs::read_to_string(tmp.join("crates/core/src/lib.rs")).unwrap(),
        core_rs
    );
    assert!(!tmp.join("CLAUDE.md").exists());
    assert!(!tmp.join(".agents/skills").exists());
    assert!(tmp.join(ONBOARDING_RECEIPT_REL).is_file());
    let patched_toml = fs::read_to_string(tmp.join("Cargo.toml")).unwrap();
    assert!(patched_toml.contains("[profile.dev]") && patched_toml.contains("debug = 0"));
    let aiex = fs::read_to_string(tmp.join(AIEXCLUDE_REL)).unwrap();
    assert!(aiex.contains("assets/heavy_table.bin"));
    assert!(aiex.contains("!craft-rig/state/RND_REPO_SNAPSHOT.json"));
    assert!(outcome.welcome_prompt.contains("WELCOME TO CRAFTRIG"));
    assert!(outcome.welcome_prompt.contains("GitHub"));
    assert!(
        outcome
            .welcome_prompt
            .contains("Type `help` as a future prompt")
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn law21_heals_tmp_rustup_shmem_missing_fmt_cliff_torn_registry_and_unassigned_stalls() {
    let tmp = env::temp_dir().join("craftrig_law21_hygiene_test");
    let _ = fs::remove_dir_all(&tmp);
    let fake_tmp_rustup = tmp.join("tmp_rustup");
    let fake_var_rustup = tmp.join("var_tmp/rustup");
    fs::create_dir_all(fake_tmp_rustup.join("cargo/bin")).unwrap();
    fs::write(fake_tmp_rustup.join("cargo/bin/rustc-shim"), b"bin").unwrap();

    let evacuated =
        evacuate_tmp_rustup_onto_var_tmp(4096.0, &fake_tmp_rustup, &fake_var_rustup).unwrap();
    assert!(evacuated);
    assert!(fake_var_rustup.join("cargo/bin/rustc-shim").is_file());
    let (ch, rh, redir) = resolve_safe_disk_backed_toolchain_homes(
        Some("/tmp/rustup/cargo"),
        Some("/tmp/rustup"),
        4096.0,
        &tmp.join("var_tmp"),
    );
    assert!(redir);
    assert_eq!(ch.unwrap(), tmp.join("var_tmp/rustup/cargo"));
    assert_eq!(rh.unwrap(), tmp.join("var_tmp/rustup"));

    let idx = fake_var_rustup.join("cargo/registry/src/index.crates.io-demo");
    fs::create_dir_all(idx.join("winnow-1.0.5/src")).unwrap();
    fs::create_dir_all(idx.join("healthy-0.2.0/src")).unwrap();
    fs::write(idx.join("healthy-0.2.0/.cargo-ok"), b"ok").unwrap();
    assert_eq!(
        heal_torn_cargo_registry_src_dirs(&fake_var_rustup.join("cargo")),
        1
    );
    assert!(!idx.join("winnow-1.0.5").exists());

    assert_eq!(
        classify_non_oom_gate_failure_kind("'cargo-fmt' is not installed", false, true),
        "TOOLCHAIN_COMPONENT_MISSING"
    );
    assert_eq!(
        classify_non_oom_gate_failure_kind(
            "/registry/src/index/w/p.rs: No such file or directory (os error 2)",
            true,
            true
        ),
        "TORN_CARGO_REGISTRY_SRC"
    );
    assert_eq!(
        classify_non_oom_gate_failure_kind("error: generic check failed", false, true),
        "GATE_COMPILE_OR_TEST_FAILURE"
    );
    assert!(should_auto_format_before_check(true, false));
    assert!(!should_auto_format_before_check(true, true));
    assert!(should_suppress_passive_wrapper_stall(
        &tmp,
        "",
        "UNASSIGNED_SHIFT_WORK",
        "UNASSIGNED_SHIFT_WORK",
        100,
        false
    ));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn law22_dual_meter_scan_legs_preserve_full_scan_count_and_survive_mid_scan_file_splits() {
    let tmp = env::temp_dir().join("craftrig_law22_continuity_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("craft-rig/state")).unwrap();

    assert_eq!(
        compute_scan_leg_budget(2800.0),
        (DEFAULT_MAX_SCAN_LEG_BYTES, DEFAULT_MAX_SCAN_LEG_ROOMS)
    );
    assert_eq!(
        compute_scan_leg_budget(1950.0),
        (
            LOW_HEADROOM_MAX_SCAN_LEG_BYTES,
            LOW_HEADROOM_MAX_SCAN_LEG_ROOMS
        )
    );

    let mut raw_files = std::collections::BTreeMap::new();
    let file_body =
        "pub const SAMPLE_GAIN_FACTOR_STEP: f64 = 0.98765432101234567890;\n".repeat(760);
    for idx in 1..=28_usize {
        raw_files.insert(
            format!("crates/audio/src/mod_{idx:02}.rs"),
            file_body.clone(),
        );
    }

    let legs = partition_rooms_into_scan_legs(&raw_files, "ALL", 3000.0);
    assert!(legs.len() >= 3);
    for leg in &legs {
        assert!(leg.byte_count <= DEFAULT_MAX_SCAN_LEG_BYTES);
        assert!(leg.room_count <= DEFAULT_MAX_SCAN_LEG_ROOMS);
    }

    let (mut walk1, _) = start_fresh_clipboard_walk(&raw_files, "ALL", 8);
    let total_rooms = walk1.total_rooms_snapshot;
    let _ = advance_or_peek_clipboard_walk(&mut walk1, &raw_files, total_rooms, 4);
    save_clipboard_walk_state(&tmp.join("craft-rig/CLIPBOARD_WALK.json"), &walk1).unwrap();

    let (ledger_1, _) =
        record_clipboard_walk_step(&tmp, true, &walk1, &raw_files, total_rooms, 4, 3000.0);
    assert_eq!(ledger_1.completed_full_system_scans, 1);
    assert!(tmp.join(CONTINUITY_BATON_REL).is_file());

    let (mut walk2, _) = start_fresh_clipboard_walk(&raw_files, "ALL", 8);
    let ledger_p2 = record_start_of_new_clipboard_walk(&tmp, &walk1, &walk2, &raw_files, 3000.0);
    assert_eq!(ledger_p2.completed_full_system_scans, 1);
    assert_eq!(ledger_p2.active_scan_pass_number, 2);

    let _ = advance_or_peek_clipboard_walk(&mut walk2, &raw_files, 8, 1);
    raw_files.remove("crates/audio/src/mod_01.rs");
    raw_files.insert("crates/audio/src/mod_01a.rs".to_string(), file_body.clone());
    raw_files.insert("crates/audio/src/mod_01b.rs".to_string(), file_body.clone());
    reconcile_clipboard_walk_for_file_splits(&mut walk2, &raw_files);
    assert_eq!(
        evaluate_scan_continuity(&raw_files, &walk2, 3000.0).ongoing_file_rel,
        "crates/audio/src/mod_01a.rs"
    );

    while walk2.active {
        let _ = advance_or_peek_clipboard_walk(&mut walk2, &raw_files, 16, 0);
    }
    let (ledger_2, _) = record_clipboard_walk_step(&tmp, true, &walk2, &raw_files, 16, 0, 3000.0);
    assert_eq!(ledger_2.completed_full_system_scans, 2);

    record_closed_ticket_batch_in_continuity(&tmp, &["V4-T1-A".to_string()], 0);
    assert!(
        load_or_seed_continuity_baton(&tmp, &walk2)
            .last_closed_tickets_summary
            .contains("V4-T1-A")
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn law23_ranks_stateful_io_above_static_banks_and_rejects_boilerplate_or_unproven_deep_audits() {
    let tmp = env::temp_dir().join("craftrig_law23_deep_audit_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("craft-rig/state")).unwrap();

    assert!(is_production_audit_module(
        "crates/rec/src/session_and_wav.rs"
    ));
    assert!(!is_production_audit_module("crates/rec/src/tests.rs"));
    assert!(!is_production_audit_module("crates/rec/tests/soak.rs"));

    let mut raw = std::collections::BTreeMap::new();
    raw.insert(
        "crates/cat/src/catalog_banks/brass.rs".to_string(),
        "pub const BRASS_NAMES: &[&str] = &[\"horn\"];\n".to_string(),
    );
    raw.insert(
        "crates/rec/src/session_and_wav.rs".to_string(),
        "pub struct Rec;\nimpl Rec {\n  pub fn tick(&mut self, x: f32) -> f32 { match x > 0.0 { true => x.clamp(-1.0, 1.0), false => 0.0 } }\n  pub fn finalize_hermite_declip(&mut self) {}\n}\n".to_string(),
    );
    raw.insert(
        "crates/rec/src/tests.rs".to_string(),
        "#[test]\nfn hermite_tail_drain_and_headroom_roundtrip() {}\n".to_string(),
    );

    let cov0 = evaluate_deep_audit_coverage(&tmp, &raw, 4);
    assert_eq!(cov0.total_production_files, 2);
    assert_eq!(cov0.verified_production_files, 0);
    // Stateful recorder ranks #1 ahead of static brass catalog bank!
    assert_eq!(
        cov0.next_leg_targets[0].rel_path,
        "crates/rec/src/session_and_wav.rs"
    );

    // 1. Boilerplate phrase MUST be rejected
    assert!(
        validate_and_record_deep_logic_audit(
            &tmp,
            &raw,
            "crates/rec/src/session_and_wav.rs",
            "Verified 400-line source room block 0 cleanly without defects",
            "Drained 128-frame Hermite lookahead delay across rollover and finalize",
            "Preserved >1.0 reconstructed peaks via recommended_headroom_gain before Pcm24Le clamp",
            "hermite_tail_drain_and_headroom_roundtrip",
        )
        .is_err()
    );

    // 2. Non-existent test anchor MUST be rejected
    assert!(
        validate_and_record_deep_logic_audit(
            &tmp,
            &raw,
            "crates/rec/src/session_and_wav.rs",
            "Checked tick and finalize_hermite_declip entry points for NaN and channel parity",
            "Drained 128-frame Hermite lookahead delay across rollover and finalize",
            "Preserved >1.0 reconstructed peaks via recommended_headroom_gain before Pcm24Le clamp",
            "nonexistent_imaginary_test_fn",
        )
        .is_err()
    );

    // 3. Concrete Four-Vector receipt + real on-disk #[test] fn succeeds & locks to SHA-256!
    let cov1 = validate_and_record_deep_logic_audit(
        &tmp,
        &raw,
        "crates/rec/src/session_and_wav.rs",
        "Checked tick and finalize_hermite_declip entry points for NaN and channel parity",
        "Drained 128-frame Hermite lookahead delay across rollover and finalize",
        "Preserved >1.0 reconstructed peaks via recommended_headroom_gain before Pcm24Le clamp",
        "hermite_tail_drain_and_headroom_roundtrip",
    )
    .unwrap();
    assert_eq!(cov1.verified_production_files, 1);
    assert_eq!(cov1.pending_production_files, 1);
    assert!(tmp.join(DEEP_LOGIC_AUDIT_LEDGER_REL).is_file());

    // 4. Editing the production file invalidates the old SHA automatically -> re-queued!
    raw.insert(
        "crates/rec/src/session_and_wav.rs".to_string(),
        "pub struct Rec;\nimpl Rec { pub fn mutated(&mut self) {} }\n".to_string(),
    );
    let cov_stale = evaluate_deep_audit_coverage(&tmp, &raw, 4);
    assert_eq!(cov_stale.verified_production_files, 0);
    assert_eq!(cov_stale.stale_sha_production_files, 1);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn law24_causal_bundle_discovers_undeclared_twins_blocks_comment_shaving_and_shields_git_db() {
    let mut raw = std::collections::BTreeMap::new();
    raw.insert(
        "crates/stage_player/src/sync_and_ltc.rs".to_string(),
        "pub fn negotiate_display_sync(fps: u32) -> u32 { fps }\npub fn frame_duration_flicks(fps: u32) -> u64 { fps as u64 }\n".to_string(),
    );
    raw.insert(
        "crates/stage_sync/src/lib.rs".to_string(),
        "pub fn negotiate_display_sync(fps: u32) -> u32 { fps }\npub fn frame_duration_flicks(fps: u32) -> u64 { fps as u64 }\n".to_string(),
    );
    raw.insert(
        "apps/workstation/src/stage_mount.rs".to_string(),
        "pub fn mount_panel() -> u32 { negotiate_display_sync(24) }\n".to_string(),
    );

    let bundle =
        build_causal_thread_bundle("crates/stage_player/src/sync_and_ltc.rs", &raw, &[], 4);
    assert_eq!(bundle.total_workspace_signature_twin_pairs, 1);
    assert_eq!(bundle.undeclared_workspace_signature_twin_pairs, 1);
    assert_eq!(bundle.peers.len(), 2);
    assert_eq!(bundle.peers[0].role_label, "UNDECLARED_SIGNATURE_TWIN");
    assert_eq!(bundle.peers[0].rel_path, "crates/stage_sync/src/lib.rs");
    assert_eq!(bundle.peers[1].role_label, "DIRECT_CALLER");
    assert_eq!(
        bundle.peers[1].rel_path,
        "apps/workstation/src/stage_mount.rs"
    );

    let doc_rich_before = format!(
        "{}{}",
        "/// Detailed frame-cadence safety invariant comment.\n".repeat(30),
        "pub fn step_clock(v: u32) -> u32 { v + 1 }\n".repeat(120)
    );
    let m_before =
        measure_code_and_comment_lines("crates/stage_player/src/sync_and_ltc.rs", &doc_rich_before);
    assert_eq!(m_before.prod_comment_lines, 30);
    assert_eq!(m_before.prod_executable_code_lines, 120);

    let shaved_after = format!(
        "{}{}",
        "/// Detailed frame-cadence safety invariant comment.\n".repeat(10),
        "pub fn step_clock(v: u32) -> u32 { v + 2 }\n".repeat(124)
    );
    assert!(
        audit_comment_shaving_on_in_place_edit(
            "crates/stage_player/src/sync_and_ltc.rs",
            &doc_rich_before,
            &shaved_after,
            false,
        )
        .is_err()
    );
    // Legitimate leaf-spoke extraction into a new `.rs` module passes cleanly!
    assert!(
        audit_comment_shaving_on_in_place_edit(
            "crates/stage_player/src/sync_and_ltc.rs",
            &doc_rich_before,
            &shaved_after,
            true,
        )
        .is_ok()
    );

    let tmp = env::temp_dir().join("craftrig_law24_git_db_shield_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("apps/native")).unwrap();
    fs::write(
        tmp.join("apps/native/Cargo.lock"),
        "[[package]]\nname = \"ui-kit\"\nsource = \"git+https://example.invalid/org/ui-kit#1234\"\n",
    )
    .unwrap();
    assert_eq!(count_workspace_lockfile_git_packages(&tmp), 1);
    assert!(should_shield_cargo_git_db(
        &tmp,
        Path::new("/var/tmp/rustup/cargo"),
        false
    ));
    assert!(PURE_NATIVE_NO_BROWSER_TOKEN.contains("NO_BROWSER"));
    let _ = fs::remove_dir_all(&tmp);
}
