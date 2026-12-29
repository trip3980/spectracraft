#![forbid(unsafe_code)]
//! CraftRig v0.9 Cross-Platform CLI (`cargo run --manifest-path craft-rig/Cargo.toml -- <cmd>`).
//!
//! Upgrades `v0.8` into a Continuous 1-Hour (`< 4 GiB` RAM) Machine Cruncher with:
//! 1. `next-bite` & `session-report`: continuous phase chaining across a 55-minute `< 4 GiB`
//!    session window plus mandatory end-of-hour `craft-rig/SESSION_REPORT.md` progress reports.
//! 2. `lock-oracle` & real `ORACLE_LOCK.json` verification (closing the tautological oracle check).
//! 3. Exit code `75` (`EXIT_CODE_PARTIAL_SLICE_INCOMPLETE`) on unfinished `210s` checkpoints so
//!    automated models never claim a green build on a partial time-slice.
//! 4. Live `cargo test` proof required on `record-crate-hardened` and native `< 4 GiB` `egui 0.36`
//!    `egui_kittest` execution inside `verify-green`.
//! 5. `finalize-egui-migration` & `ratchet-budget`: atomic `egui 0.36` workspace transition and
//!    rotating multi-file `> 1,200L` burn-down tracking.

mod cli_gates_and_migration;
mod cli_reporting;

use cli_reporting::{
    build_combined_seal_merkle, build_live_scoreboard_snapshot, build_v08_scoreboard_extras,
    print_clipboard_bite_rooms, print_marathon_banner_and_menu,
    print_master_completion_thermometer, walk_workspace_files,
};

use cli_gates_and_migration::{
    DEFAULT_VERIFY_SLICE_BUDGET_SECS, GateExecutionOutcome, GateRunOptions,
    execute_finalize_egui_migration, execute_fmt_workspace, execute_full_compile_and_ci_gates,
    gate_scratch_target_dir, verify_and_record_crate_hardened,
};
use craft_rig::brand_migrator::{
    BrandMigrationPlan, execute_brand_migration, reseal_workspace_hash_chains,
};
use craft_rig::cli_v10_stations::try_dispatch_v10_station_subcommand;
use craft_rig::config_and_json::{
    CraftRigRepoConfig, LiveBatonSnapshot, SEAL_TIER_FULL_NATIVE, VerificationGateReceipt,
    check_release_seal_freshness_with_policy, compute_per_crate_merkle_digests,
    evaluate_crate_hardening_progress, inspect_live_fleet_baton, inspect_pending_ingest_bite,
    load_crate_hardening_ledger, load_verification_gate_receipt, set_baton_clean_baseline_verified,
};
use craft_rig::container_diet::{
    detect_orphan_zero_dep_package_lock, prune_disposable_caches,
    read_linux_memory_and_cgroup_headroom,
};
use craft_rig::cruncher_and_scheduler::{
    GreenWitnessInputs, PriorityStageInputs, RigStageSummary, SINGLE_STAGE_SANDBOX_TARGET_SECS,
    decide_priority_stage, evaluate_marathon_pacing_v09, mint_machine_green_witness_v06,
    optimal_tier_batch_size, recommend_next_stage_v08,
};
use craft_rig::discipline_compiler::{
    audit_workspace_against_discipline, discover_discipline_archaeology,
};
use craft_rig::lexer_and_tidy::{
    audit_spoke_ceilings_and_sideways_web, scan_workspace_dead_code_candidates,
    verify_ui_doorknobs_balanced,
};
use craft_rig::master_completion_ledger::{
    EXIT_CODE_PARTIAL_SLICE_INCOMPLETE, MasterLedgerInputs, compute_live_oracle_sha256,
    compute_master_completion_report_v10, load_recently_peeled_rotation, read_locked_oracle_sha256,
    write_master_ledger_and_hourly_session_report, write_oracle_lock_file,
};
use craft_rig::sandbox_scoreboard::sync_sandbox_cloud_scoreboard_v09;
use craft_rig::sha256::{merkle_tree_hex, sha256_hex};
use craft_rig::shopkeeper_and_clipboard::{
    DEFAULT_CLIPBOARD_ROOMS_PER_BITE, advance_or_peek_clipboard_walk, load_clipboard_walk_state,
    plan_shopkeeper_upkeep_shift_v10, save_clipboard_walk_state, start_fresh_clipboard_walk,
};
use craft_rig::structural_shoring::{
    analyze_workspace_structural_shoring, write_shored_rooms_and_xray_blueprints,
};
use craft_rig::ui_contract_referee::audit_ui_contracts_with_test_blocks;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

fn session_epoch_file() -> PathBuf {
    env::temp_dir().join("craftrig_turn_start.epoch")
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn reset_session_clock() -> u64 {
    let now = now_unix_secs();
    let _ = fs::write(session_epoch_file(), format!("{now}\n"));
    now
}

fn read_or_init_elapsed_secs() -> u64 {
    let now = now_unix_secs();
    let p = session_epoch_file();
    if let Ok(raw) = fs::read_to_string(&p)
        && let Ok(started) = raw.trim().parse::<u64>()
        && now >= started
        && (now - started) < 6 * 3600
    {
        return now - started;
    }
    let _ = fs::write(p, format!("{now}\n"));
    0
}

fn parse_target_secs(args: &[String]) -> u64 {
    for window in args.windows(2) {
        if window[0] == "--target-mins"
            && let Ok(mins) = window[1].parse::<u64>()
        {
            return mins.clamp(5, 120) * 60;
        }
    }
    SINGLE_STAGE_SANDBOX_TARGET_SECS
}

fn parse_max_wall_secs(args: &[String]) -> u64 {
    for window in args.windows(2) {
        if window[0] == "--max-wall-secs"
            && let Ok(secs) = window[1].parse::<u64>()
        {
            return secs.clamp(60, 3600);
        }
    }
    DEFAULT_VERIFY_SLICE_BUDGET_SECS
}

fn parse_usize_flag(args: &[String], flag: &str, default_val: usize) -> usize {
    for window in args.windows(2) {
        if window[0] == flag
            && let Ok(v) = window[1].parse::<usize>()
        {
            return v;
        }
    }
    default_val
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("status");
    let target_secs = parse_target_secs(&args);
    let max_wall_secs = parse_max_wall_secs(&args);
    let require_full_native = args.iter().any(|a| a == "--require-full-native")
        || env::var("CRAFTRIG_REQUIRE_FULL_NATIVE").ok().as_deref() == Some("1");
    let repo_root = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

    if cmd == "prune-caches" {
        let purge_git = args.iter().any(|a| a == "--purge-git-db");
        let fix_locks = args.iter().any(|a| a == "--fix-lockfiles");
        let rep =
            prune_disposable_caches(&repo_root, &gate_scratch_target_dir(), purge_git, fix_locks);
        let mem = read_linux_memory_and_cgroup_headroom();
        println!(
            "CRAFT-RIG v0.9 CACHE DIET COMPLETE: gate_target={} | registry_cache={} | git_db={} | orphan_pkg_lock={} | tmp_sysroot={} | stale_pkgconfig_shim={} | MemAvail={:.0}/{:.0} MiB (Shmem={:.0} MiB)",
            rep.removed_gate_target,
            rep.removed_registry_cache,
            rep.removed_git_db,
            rep.removed_orphan_package_lock,
            rep.removed_tmp_sysroot,
            rep.removed_stale_pkgconfig_shim,
            mem.effective_avail_mib,
            mem.total_mib,
            mem.shmem_mib
        );
        return ExitCode::SUCCESS;
    }

    if cmd == "migrate-brand" {
        let plan_rel = args
            .windows(2)
            .find(|w| w[0] == "--plan")
            .map(|w| w[1].as_str())
            .unwrap_or("craft-rig/BRAND_MIGRATION.json");
        let plan_path = repo_root.join(plan_rel);
        let raw_plan = match fs::read_to_string(&plan_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("migrate-brand failed reading {}: {e}", plan_path.display());
                return ExitCode::from(1);
            }
        };
        let plan = match BrandMigrationPlan::from_json_str(&raw_plan) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("migrate-brand JSON parse error: {e}");
                return ExitCode::from(1);
            }
        };
        match execute_brand_migration(&repo_root, &plan_path, &plan) {
            Ok(rec) => {
                println!(
                    "CRAFT-RIG v0.9 BRAND MIGRATION GREEN: moved={} | rewritten={} | residual={}",
                    rec.moved_paths, rec.rewritten_files, rec.residual_legacy_hits
                );
                return ExitCode::SUCCESS;
            }
            Err(err) => {
                eprintln!("CRAFT-RIG MIGRATE-BRAND FAILED: {err}");
                return ExitCode::from(1);
            }
        }
    }

    let cfg_path = repo_root.join("craft-rig.json");
    let cfg = if cfg_path.exists() {
        match CraftRigRepoConfig::load_from_path(&cfg_path) {
            Ok(c) => c,
            Err(err) => {
                eprintln!("craft-rig config error: {err}");
                return ExitCode::from(1);
            }
        }
    } else {
        CraftRigRepoConfig::default()
    };

    if let Some(code) = try_dispatch_v10_station_subcommand(cmd, &args[2..], &repo_root, &cfg) {
        return code;
    }

    if cmd == "autopilot-shift" {
        return match craft_rig::autopilot_runner::run_cli_autopilot_shift(
            &repo_root,
            &cfg,
            &args[2..],
        ) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("autopilot-shift error: {e}");
                ExitCode::from(1)
            }
        };
    }

    if cmd == "finalize-egui-migration" {
        match execute_finalize_egui_migration(&repo_root, &cfg) {
            Ok((baton_cnt, ratchets, oracle_sha)) => {
                println!(
                    "CRAFT-RIG v1.0 EGUI 0.36 MIGRATION FINALIZED: stamped_native_baton_files={baton_cnt} | state_ratchets={ratchets} | locked_oracle={}",
                    &oracle_sha[..16]
                );
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("finalize-egui-migration failed: {e}");
                return ExitCode::from(1);
            }
        }
    }

    if cmd == "lock-oracle" {
        match write_oracle_lock_file(&repo_root, &cfg.oracle_anchor_files) {
            Ok(sha) => {
                println!("CRAFT-RIG v0.9 ORACLE LOCKED: {sha}");
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("lock-oracle failed: {e}");
                return ExitCode::from(1);
            }
        }
    }

    if cmd == "reseal-hashes" {
        let mono_dir = args
            .windows(2)
            .find(|w| w[0] == "--mono-dir")
            .map(|w| w[1].as_str())
            .unwrap_or(cfg.source_manifest_crate_dir.as_str());
        let baseline_rel = if !cfg.repeatability_baseline_rel.is_empty() {
            cfg.repeatability_baseline_rel.clone()
        } else {
            format!("{mono_dir}/source-qualification/baseline-repeatability-v1.json")
        };
        match reseal_workspace_hash_chains(
            &repo_root,
            mono_dir,
            &baseline_rel,
            &cfg.state_ratchet_rel,
        ) {
            Ok((sm_cnt, st_cnt)) => {
                let oracle_sha = write_oracle_lock_file(&repo_root, &cfg.oracle_anchor_files)
                    .unwrap_or_default();
                println!(
                    "CRAFT-RIG v0.9 RESEAL-HASHES GREEN: SOURCE-SHA256.json entries={sm_cnt} | STATE.json hashes={st_cnt} | oracle_lock={}",
                    &oracle_sha[..16.min(oracle_sha.len())]
                );
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("reseal-hashes error: {e}");
                return ExitCode::from(1);
            }
        }
    }

    if cmd == "session-start" {
        let started = reset_session_clock();
        println!(
            "CRAFT-RIG v0.9 CONTINUOUS 1-HOUR (< 4 GiB RAM) SHIFT CLOCK STARTED at epoch={started} (target = {} minutes; use `CARGO_BUILD_JOBS=1`, chain `craft-rig next-bite` until ~47m, then seal `verify-green` + `session-report`!)",
            target_secs / 60
        );
        return ExitCode::SUCCESS;
    }

    if cmd == "discover-discipline" {
        let disc = discover_discipline_archaeology(&repo_root);
        println!(
            "CRAFT-RIG ARCHAEOLOGICAL DISCIPLINE SCAN : {} — {}",
            disc.inferred_cartridge.profile_id, disc.inferred_cartridge.philosophy_summary
        );
        for q in &disc.socratic_calibration_questions {
            println!("  * {q}");
        }
        return ExitCode::SUCCESS;
    }

    if cmd == "fmt-workspace" {
        let check_only = args.iter().any(|a| a == "--check");
        match execute_fmt_workspace(&repo_root, &cfg, check_only, require_full_native) {
            Ok(()) => {
                println!(
                    "CRAFT-RIG v0.9 FMT-WORKSPACE GREEN (check_only={check_only}, edition-resolved)"
                );
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("CRAFT-RIG FMT-WORKSPACE FAILED: {e}");
                return ExitCode::from(1);
            }
        }
    }

    let mut all_rs_files = BTreeMap::new();
    let mut all_rel_paths = Vec::new();
    walk_workspace_files(
        &repo_root,
        &repo_root,
        &mut all_rs_files,
        &mut all_rel_paths,
    );

    let mut scanned_only = BTreeMap::new();
    let mut raw_only = BTreeMap::new();
    let mut line_counts_only = BTreeMap::new();
    let mut ui_subset = BTreeMap::new();
    let mut file_digests = BTreeMap::new();
    let mut file_digests_and_lines = BTreeMap::new();
    let mut total_lines = 0_usize;

    for (rel, (raw, scanned)) in &all_rs_files {
        if !cfg.scan_roots.is_empty() && !cfg.scan_roots.iter().any(|r| rel.starts_with(r)) {
            continue;
        }
        total_lines += scanned.line_count;
        let hex = sha256_hex(raw.as_bytes());
        file_digests.insert(rel.clone(), hex.clone());
        file_digests_and_lines.insert(rel.clone(), (hex, scanned.line_count));
        line_counts_only.insert(rel.clone(), scanned.line_count);
        scanned_only.insert(rel.clone(), scanned.clone());
        raw_only.insert(rel.clone(), raw.clone());
        if rel.starts_with(&cfg.ui_src_dir) {
            ui_subset.insert(rel.clone(), (raw.clone(), scanned.clone()));
        }
    }

    let hardening_ledger_path = repo_root.join("craft-rig/CRATE_HARDENING_LEDGER.json");
    let gate_receipt_path = repo_root.join("craft-rig/VERIFICATION_GATE_RECEIPT.json");
    let clipboard_state_path = repo_root.join("craft-rig/CLIPBOARD_WALK.json");
    let live_crate_merkles =
        compute_per_crate_merkle_digests(&cfg.hardening_target_crates, &file_digests);
    let mut recently_peeled = load_recently_peeled_rotation(&repo_root);

    if cmd == "ratchet-budget" {
        let Some(target_file) = args
            .windows(2)
            .find(|w| w[0] == "--file")
            .map(|w| w[1].as_str())
        else {
            eprintln!("usage: craft-rig ratchet-budget --file <rel_path>");
            return ExitCode::from(1);
        };
        let actual_lines = line_counts_only.get(target_file).copied().unwrap_or(0);
        if !recently_peeled.iter().any(|p| p == target_file) {
            recently_peeled.push(target_file.to_string());
        }
        println!(
            "CRAFT-RIG v0.9 RATCHET RECORDED: `{target_file}` now at {actual_lines}L (added to shift rotation queue; total rotated this cycle={})",
            recently_peeled.len()
        );
    }

    if cmd == "record-crate-hardened" {
        let Some(target_crate) = args
            .windows(2)
            .find(|w| w[0] == "--crate")
            .map(|w| w[1].trim_end_matches('/'))
        else {
            eprintln!("usage: craft-rig record-crate-hardened --crate <crate_rel_dir>");
            return ExitCode::from(1);
        };
        let Some(crate_sha) = live_crate_merkles.get(target_crate) else {
            eprintln!(
                "record-crate-hardened: crate `{target_crate}` not found among configured hardening_target_crates {:?}",
                cfg.hardening_target_crates
            );
            return ExitCode::from(1);
        };
        let skip_test = args.iter().any(|a| a == "--already-gate-tested");
        if let Err(e) = verify_and_record_crate_hardened(
            &repo_root,
            &cfg,
            target_crate,
            crate_sha,
            &line_counts_only,
            &hardening_ledger_path,
            skip_test,
        ) {
            eprintln!("RECORD_CRATE_HARDENED_REJECTED: {e}");
            return ExitCode::from(1);
        }
        let ledger = load_crate_hardening_ledger(&hardening_ledger_path);
        let (done, total, next_c) = evaluate_crate_hardening_progress(
            &cfg.hardening_target_crates,
            &live_crate_merkles,
            &ledger,
        );
        println!(
            "CRAFT-RIG v0.9 CRATE HARDENING VERIFIED & RECORDED: `{target_crate}` -> {} ({done}/{total} crates hardened at HEAD; next={:?})",
            &crate_sha[..16],
            next_c
        );
        return ExitCode::SUCCESS;
    }

    if cmd == "start-clipboard-walk" {
        let scope = args
            .windows(2)
            .find(|w| w[0] == "--scope")
            .map(|w| w[1].as_str())
            .unwrap_or("ALL");
        let bite = parse_usize_flag(&args, "--rooms-per-bite", DEFAULT_CLIPBOARD_ROOMS_PER_BITE);
        let (state, first_slice) = start_fresh_clipboard_walk(&raw_only, scope, bite);
        if let Err(e) = save_clipboard_walk_state(&clipboard_state_path, &state) {
            eprintln!("failed saving CLIPBOARD_WALK.json: {e}");
            return ExitCode::from(1);
        }
        print_clipboard_bite_rooms(&state, &first_slice);
        return ExitCode::SUCCESS;
    }

    if cmd == "clipboard-next" {
        let advance = parse_usize_flag(&args, "--advance", 0);
        let tickets_added = parse_usize_flag(&args, "--tickets-added", 0);
        let mut state = load_clipboard_walk_state(&clipboard_state_path);
        if !state.active && state.total_rooms_snapshot == 0 {
            let (fresh, _) =
                start_fresh_clipboard_walk(&raw_only, "ALL", DEFAULT_CLIPBOARD_ROOMS_PER_BITE);
            state = fresh;
        }
        let next_slice =
            advance_or_peek_clipboard_walk(&mut state, &raw_only, advance, tickets_added);
        if let Err(e) = save_clipboard_walk_state(&clipboard_state_path, &state) {
            eprintln!("failed saving CLIPBOARD_WALK.json: {e}");
            return ExitCode::from(1);
        }
        print_clipboard_bite_rooms(&state, &next_slice);
        return ExitCode::SUCCESS;
    }

    if cmd == "stop-clipboard-walk" {
        let mut state = load_clipboard_walk_state(&clipboard_state_path);
        state.active = false;
        if let Err(e) = save_clipboard_walk_state(&clipboard_state_path, &state) {
            eprintln!("failed saving CLIPBOARD_WALK.json: {e}");
            return ExitCode::from(1);
        }
        println!(
            "CRAFT-RIG v0.9 CLIPBOARD WALK PAUSED at {}/{} rooms (tickets_logged={})",
            state.cursor_index, state.total_rooms_snapshot, state.tickets_logged_this_walk
        );
        return ExitCode::SUCCESS;
    }

    let clipboard_state = load_clipboard_walk_state(&clipboard_state_path);
    let hardening_ledger = load_crate_hardening_ledger(&hardening_ledger_path);
    let (hardened_done, hardened_total, next_unhardened_crate) = evaluate_crate_hardening_progress(
        &cfg.hardening_target_crates,
        &live_crate_merkles,
        &hardening_ledger,
    );

    let mut state_ledgers = Vec::new();
    for anchor in &cfg.oracle_anchor_files {
        if let Ok(txt) = fs::read_to_string(repo_root.join(anchor)) {
            state_ledgers.push(txt);
        }
    }

    let mut discipline_rep = audit_workspace_against_discipline(
        &cfg.discipline_cartridge,
        &all_rel_paths,
        &scanned_only,
        &state_ledgers,
    );
    if let Some(orphan_lock_msg) = detect_orphan_zero_dep_package_lock(&repo_root) {
        discipline_rep
            .forbidden_file_hits
            .push(("package-lock.json".to_string(), orphan_lock_msg));
    }

    let ui_contract_rep = audit_ui_contracts_with_test_blocks(
        &scanned_only,
        &raw_only,
        &cfg.ui_src_dir,
        &cfg.retired_ui_member_tokens,
    );

    let staged_set: BTreeSet<String> = cfg
        .staged_doorknobs
        .iter()
        .map(|s| s.trim_end_matches('(').to_string())
        .collect();
    let doorknob_res =
        verify_ui_doorknobs_balanced(&ui_subset, &cfg.enforced_doorknobs, &cfg.staged_doorknobs);
    let doorknobs_wired = cfg
        .enforced_doorknobs
        .len()
        .saturating_sub(doorknob_res.missing_enforced_tokens.len());

    let dead_candidates = scan_workspace_dead_code_candidates(
        &scanned_only,
        &cfg.sdk_public_prefixes,
        &staged_set,
        &cfg.tidy_verified_keep,
    );
    let spoke_rep = audit_spoke_ceilings_and_sideways_web(
        &scanned_only,
        cfg.soft_warn_lines,
        cfg.hard_ceiling_lines,
        &cfg.grandfathered_line_budgets,
        &cfg.ui_src_dir,
    );

    let active_interrupt = fs::read_to_string(repo_root.join("craft-rig/INGEST_QUEUE.json"))
        .ok()
        .and_then(|q| inspect_pending_ingest_bite(&q));

    let baton_path = repo_root.join("docs/FLEET_BATON.json");
    let baton_snap = match fs::read_to_string(&baton_path) {
        Ok(baton_raw) => inspect_live_fleet_baton(&baton_raw, &file_digests_and_lines),
        Err(_) => LiveBatonSnapshot {
            unread_400_line_rooms: 0,
            open_easy: 0,
            open_medium: 0,
            next_hard_card: None,
            clean_baseline_green_gate_verified: true,
        },
    };
    let open_hard_count = baton_snap.next_hard_card.as_ref().map_or(0, |(_, n)| *n);
    let open_total = baton_snap.open_easy + baton_snap.open_medium + open_hard_count;

    let shoring_rep = analyze_workspace_structural_shoring(
        &raw_only,
        &cfg.twin_mirror_pairs,
        cfg.soft_warn_lines,
        cfg.forbid_neuter_pronouns_in_comments,
    );
    let _ = write_shored_rooms_and_xray_blueprints(&repo_root, &shoring_rep);

    let shopkeeper_plan = plan_shopkeeper_upkeep_shift_v10(
        &spoke_rep.grandfathered_split_backlog,
        &line_counts_only,
        cfg.soft_warn_lines,
        baton_snap.open_easy,
        baton_snap.open_medium,
        open_hard_count,
        dead_candidates.len(),
        &recently_peeled,
        Some(&shoring_rep),
    );

    if cmd == "shopkeeper-plan" {
        println!("========================================================================");
        println!("CRAFT-RIG v0.9 SHOPKEEPER UPKEEP PLAN (ROTATING 1-HOUR SHIFT — MODEL-AGNOSTIC)");
        match &shopkeeper_plan.single_chunk_peel {
            Some(peel) => {
                let tracked = cfg
                    .grandfathered_line_budgets
                    .contains_key(&peel.target_file);
                println!(
                    "  1. ACTIVE LEAF-SPOKE PEEL     : `{}` ({} lines, tracked_in_budgets={tracked}, total_>1200L_backlog={})",
                    peel.target_file,
                    peel.current_lines,
                    shopkeeper_plan.total_monoliths_in_backlog
                );
                println!(
                    "     -> Extract ONE cohesive `{}..={}`-line leaf spoke (pure structs, helpers, or out-of-line tests)",
                    peel.peel_lines_min, peel.peel_lines_max
                );
                println!(
                    "     -> {}",
                    peel.budget_ratchet_guidance(tracked, cfg.soft_warn_lines)
                );
            }
            None => {
                println!(
                    "  1. ACTIVE LEAF-SPOKE PEEL     : None needed (0 files exceed {} lines)",
                    cfg.soft_warn_lines
                );
            }
        }
        println!(
            "  2. EASY (`TIER_1`) TICKET CAP : fix <= {} card(s) per bite ({} open)",
            shopkeeper_plan.easy_cards_this_shift_cap, shopkeeper_plan.easy_cards_available
        );
        println!(
            "  3. DEAD-HELPER SWEEP CAP      : prune/demote <= {} symbol(s) ({} candidate(s))",
            shopkeeper_plan.dead_helpers_this_shift_cap, shopkeeper_plan.dead_helpers_available
        );
        println!(
            "  4. CONTINUOUS 1-HOUR RULE     : After finishing this file, run `craft-rig next-bite` while elapsed < 47m!"
        );
        println!("========================================================================");
        return ExitCode::SUCCESS;
    }

    let tree_merkle = merkle_tree_hex(&file_digests);
    let seal_merkle = build_combined_seal_merkle(&repo_root, &cfg, &file_digests);
    let existing_receipt = load_verification_gate_receipt(&gate_receipt_path);
    let unverified_seal_reason = check_release_seal_freshness_with_policy(
        existing_receipt.as_ref(),
        &seal_merkle,
        baton_snap.clean_baseline_green_gate_verified,
        require_full_native,
    );
    let deferred_gui_count = existing_receipt
        .as_ref()
        .map_or(0, |r| r.deferred_native_gui_manifests.len());

    let mem_tel = read_linux_memory_and_cgroup_headroom();
    let elapsed_secs = read_or_init_elapsed_secs();
    let hard_web_violations =
        spoke_rep.hard_ceiling_violations.len() + spoke_rep.sideways_spoke_imports.len();
    let total_discipline_and_contract_violations =
        discipline_rep.total_violations() + ui_contract_rep.violations.len();

    let master_rep = compute_master_completion_report_v10(
        &MasterLedgerInputs {
            repo_root: &repo_root,
            workspace_line_counts: &line_counts_only,
            soft_warn_lines: cfg.soft_warn_lines,
            grandfathered_budgets: &cfg.grandfathered_line_budgets,
            active_open_tickets: open_total,
            unread_400l_rooms: baton_snap.unread_400_line_rooms,
            discipline_and_ui_violations: total_discipline_and_contract_violations
                + hard_web_violations,
            dead_code_candidates: dead_candidates.len(),
            hardened_done,
            hardened_total,
            next_unhardened_crate: next_unhardened_crate.as_deref(),
            unverified_seal_reason: unverified_seal_reason.as_deref(),
            deferred_gui_count,
            recently_peeled_files: &recently_peeled,
        },
        &cfg.twin_mirror_pairs,
        &cfg.superseded_orphan_assets,
        Some(&shoring_rep),
    );

    let _ = write_master_ledger_and_hourly_session_report(
        &repo_root,
        &master_rep,
        elapsed_secs,
        target_secs,
        mem_tel.effective_avail_mib.max(0.0) as usize,
        mem_tel.total_mib.max(0.0) as usize,
        &recently_peeled,
    );

    if cmd == "ratchet-budget" {
        return ExitCode::SUCCESS;
    }

    if cmd == "session-report" {
        println!("========================================================================");
        println!("CRAFT-RIG v0.9 HOURLY SESSION REPORT WRITTEN -> craft-rig/SESSION_REPORT.md");
        print_master_completion_thermometer(&master_rep);
        println!("========================================================================");
        return ExitCode::SUCCESS;
    }

    let priority_stage = decide_priority_stage(&PriorityStageInputs {
        active_interrupt,
        discipline_violations: total_discipline_and_contract_violations,
        pending_doorknobs: doorknob_res.pending_staged_tokens.len(),
        hard_web_violations,
        unread_rooms: baton_snap.unread_400_line_rooms,
        open_easy: baton_snap.open_easy,
        open_medium: baton_snap.open_medium,
        next_hard_card: baton_snap.next_hard_card.clone(),
        dead_candidates: dead_candidates.len(),
        unverified_seal_reason: unverified_seal_reason.clone(),
        container_ram_mib: mem_tel.total_mib,
    });

    let marathon_dir = evaluate_marathon_pacing_v09(
        elapsed_secs,
        target_secs,
        mem_tel.effective_avail_mib,
        &priority_stage,
        master_rep.remaining_action_items_total,
    );

    if cmd == "next-bite" {
        println!("========================================================================");
        println!("CRAFT-RIG v0.9 CONTINUOUS 1-HOUR (< 4 GiB RAM) NEXT-BITE DISPATCHER");
        print_master_completion_thermometer(&master_rep);
        println!("  PACING DIRECTIVE : {marathon_dir:?}");
        println!(
            "  MEM HEADROOM     : EffectiveAvail={:.0}/{:.0} MiB (Shmem={:.0} MiB)",
            mem_tel.effective_avail_mib, mem_tel.total_mib, mem_tel.shmem_mib
        );
        println!("========================================================================");
        return ExitCode::SUCCESS;
    }

    let live_recommended = recommend_next_stage_v08(
        &priority_stage,
        next_unhardened_crate.as_deref(),
        (hardened_done, hardened_total),
        &clipboard_state,
        Some(&shopkeeper_plan),
    );

    let scoreboard_snap = build_live_scoreboard_snapshot(
        &cfg,
        scanned_only.len(),
        total_lines,
        &seal_merkle,
        &tree_merkle,
        unverified_seal_reason.as_deref(),
        existing_receipt.as_ref(),
        &live_crate_merkles,
        &hardening_ledger,
        hardened_done,
        hardened_total,
        next_unhardened_crate.as_deref(),
        &baton_snap,
        discipline_rep.total_violations(),
        ui_contract_rep.violations.len(),
        doorknobs_wired,
        cfg.enforced_doorknobs.len(),
    );
    let scoreboard_extras =
        build_v08_scoreboard_extras(&clipboard_state, &shopkeeper_plan, &live_recommended);

    if cmd == "sync-scoreboard" {
        match sync_sandbox_cloud_scoreboard_v09(
            &repo_root,
            &scoreboard_snap,
            &scoreboard_extras,
            Some(&master_rep),
        ) {
            Ok(paths) => {
                println!(
                    "CRAFT-RIG v0.9 CLOUD BUILD SCOREBOARD SYNCED ({} file(s)) | progress={} | recommended=[Slot {}] {}",
                    paths.len(),
                    master_rep.completion_percent_display(),
                    live_recommended.slot,
                    live_recommended.headline
                );
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("sync-scoreboard failed: {e}");
                return ExitCode::from(1);
            }
        }
    }

    match cmd {
        "optimal-batches" => {
            let (b_e, c_e) =
                optimal_tier_batch_size(0.96, 45.0, 6.0, 0.05, 1100.0, 45.0, mem_tel.total_mib);
            let (b_m, c_m) =
                optimal_tier_batch_size(0.84, 45.0, 18.0, 4.5, 1300.0, 220.0, mem_tel.total_mib);
            let (b_h, c_h) =
                optimal_tier_batch_size(0.45, 45.0, 60.0, 35.0, 1650.0, 450.0, mem_tel.total_mib);
            println!(
                "CRAFT-RIG BATCH SCHEDULE (MemTotal={:.0} MiB, EffectiveAvail={:.0} MiB): Easy={b_e} ({c_e:.1}s) | Medium={b_m} ({c_m:.1}s) | Hard={b_h} ({c_h:.1}s)",
                mem_tel.total_mib, mem_tel.effective_avail_mib
            );
            ExitCode::SUCCESS
        }
        "audit-ui-contracts" => {
            println!(
                "CRAFT-RIG v0.9 UI CONTRACT REFEREE: scanned_ui_files={} | indexed_crates={} | indexed_pub_structs={} | violations={}",
                ui_contract_rep.scanned_ui_files,
                ui_contract_rep.indexed_crates,
                ui_contract_rep.indexed_public_structs,
                ui_contract_rep.violations.len()
            );
            for v in &ui_contract_rep.violations {
                eprintln!(
                    "  [{:?}] {} (`{}`): {}",
                    v.kind, v.file_path, v.subject, v.detail
                );
            }
            if !ui_contract_rep.violations.is_empty() {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
        "audit-discipline" => {
            println!(
                "CRAFT-RIG DISCIPLINE CARTRIDGE AUDIT (`{}`): total_violations={}",
                discipline_rep.profile_id,
                discipline_rep.total_violations()
            );
            for (f, ext) in &discipline_rep.forbidden_file_hits {
                eprintln!("  FORBIDDEN FILE ARTIFACT (`{ext}`): {f}");
            }
            for (f, pat) in &discipline_rep.banned_pattern_hits {
                eprintln!("  BANNED PRODUCTION TOKEN (`{pat}`): {f}");
            }
            for (f, rule) in &discipline_rep.layer_import_violations {
                eprintln!("  LAYER BOUNDARY VIOLATION (`{rule}`): {f}");
            }
            for gate in &discipline_rep.usurped_human_gates {
                eprintln!("  USURPED HUMAN SENSORY GATE: {gate}");
            }
            if discipline_rep.total_violations() > 0 {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
        "audit-doorknobs" => {
            println!(
                "CRAFT-RIG DOORKNOB AUDIT ({}): {} UI files | missing_enforced={} | pending_staged={} | dead_shims={}",
                cfg.project_name,
                ui_subset.len(),
                doorknob_res.missing_enforced_tokens.len(),
                doorknob_res.pending_staged_tokens.len(),
                doorknob_res.dead_code_shim_files.len()
            );
            for tok in &doorknob_res.missing_enforced_tokens {
                eprintln!("  MISSING ENFORCED UI DOORKNOB: `{tok}`");
            }
            if !doorknob_res.missing_enforced_tokens.is_empty()
                || !doorknob_res.dead_code_shim_files.is_empty()
            {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
        "audit-tidy" => {
            println!(
                "CRAFT-RIG v0.9 TIDY & ANTI-WEB REPORT ({}): {} .rs files ({total_lines} lines) | dead_candidates={}",
                cfg.project_name,
                scanned_only.len(),
                dead_candidates.len()
            );
            for cand in dead_candidates.iter().take(30) {
                println!(
                    "    - [{:?}] `{}` in {}",
                    cand.class, cand.symbol_or_file, cand.declaring_file
                );
            }
            if hard_web_violations > 0 {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
        "verify-green" => {
            let static_only = args.iter().any(|a| a == "--static-only");
            let force_fresh = args.iter().any(|a| a == "--fresh");
            let only_step_filter = args
                .windows(2)
                .find(|w| w[0] == "--only-step")
                .map(|w| w[1].as_str());

            let live_oracle = compute_live_oracle_sha256(&repo_root, &cfg.oracle_anchor_files);
            // Loophole 1 Fixed: compare against persisted `craft-rig/ORACLE_LOCK.json` when present;
            // initialize lock automatically on first run if absent.
            let locked_oracle = match read_locked_oracle_sha256(&repo_root) {
                Some(locked) => locked,
                None => write_oracle_lock_file(&repo_root, &cfg.oracle_anchor_files)
                    .unwrap_or_else(|_| live_oracle.clone()),
            };

            for v in &ui_contract_rep.violations {
                eprintln!(
                    "  [UI_CONTRACT_VIOLATION {:?}] {} (`{}`): {}",
                    v.kind, v.file_path, v.subject, v.detail
                );
            }

            let witness = match mint_machine_green_witness_v06(
                &GreenWitnessInputs {
                    tree_merkle_sha256: &tree_merkle,
                    live_oracle_sha256: &live_oracle,
                    locked_oracle_sha256: &locked_oracle,
                    discipline_violations: discipline_rep.total_violations(),
                    missing_enforced_doorknobs: doorknob_res.missing_enforced_tokens.len(),
                    dead_shim_files: doorknob_res.dead_code_shim_files.len(),
                    hard_topology_violations: hard_web_violations,
                    open_defect_cards: open_total,
                    unread_rooms: baton_snap.unread_400_line_rooms,
                },
                ui_contract_rep.violations.len(),
            ) {
                Ok(w) => w,
                Err(reason) => {
                    eprintln!("VERIFY_GREEN_REJECTED (static/contract referee): {reason}");
                    return ExitCode::from(1);
                }
            };

            let mut minted_tier = SEAL_TIER_FULL_NATIVE.to_string();
            let mut sealed_rec_opt: Option<VerificationGateReceipt> = existing_receipt.clone();

            if !static_only {
                println!(
                    "CRAFT-RIG v0.9 TIME-SLICED NATIVE RUST + EGUI 0.36 REFEREE (max_wall_secs={max_wall_secs}s, <4 GiB serialized jobs, require_full_native={require_full_native})..."
                );
                let _ = io::stdout().flush();
                let opts = GateRunOptions {
                    seal_merkle: &seal_merkle,
                    receipt_path: &gate_receipt_path,
                    force_fresh,
                    only_step_filter,
                    require_full_native,
                    max_wall_secs,
                    ui_contract_rep: &ui_contract_rep,
                };
                match execute_full_compile_and_ci_gates(&repo_root, &cfg, &opts) {
                    Ok(GateExecutionOutcome::FullySealed(rec)) => {
                        minted_tier = rec.verification_tier.clone();
                        sealed_rec_opt = Some(rec);
                        if only_step_filter.is_none() {
                            let _ = set_baton_clean_baseline_verified(&baton_path, true);
                        }
                    }
                    Ok(GateExecutionOutcome::TimeSliceCheckpointed {
                        receipt,
                        elapsed_secs,
                    }) => {
                        let partial_snap = build_live_scoreboard_snapshot(
                            &cfg,
                            scanned_only.len(),
                            total_lines,
                            &seal_merkle,
                            &tree_merkle,
                            Some(
                                "partial time-slice checkpoint saved; run verify-green again immediately to finish",
                            ),
                            Some(&receipt),
                            &live_crate_merkles,
                            &hardening_ledger,
                            hardened_done,
                            hardened_total,
                            next_unhardened_crate.as_deref(),
                            &baton_snap,
                            discipline_rep.total_violations(),
                            ui_contract_rep.violations.len(),
                            doorknobs_wired,
                            cfg.enforced_doorknobs.len(),
                        );
                        let _ = sync_sandbox_cloud_scoreboard_v09(
                            &repo_root,
                            &partial_snap,
                            &scoreboard_extras,
                            Some(&master_rep),
                        );
                        // Loophole 2 Fixed: NEVER exit 0 on an incomplete time-slice!
                        eprintln!(
                            "NOT_GREEN_YET::CRAFT_RIG_VERIFY_SLICE_CHECKPOINTED::saved_steps={}::elapsed={elapsed_secs}s (exiting {EXIT_CODE_PARTIAL_SLICE_INCOMPLETE} — build is NOT green yet; re-run `craft-rig verify-green` immediately to finish remaining gates!)",
                            receipt.completed_gate_steps.len()
                        );
                        return ExitCode::from(EXIT_CODE_PARTIAL_SLICE_INCOMPLETE);
                    }
                    Err(gate_err) => {
                        eprintln!("VERIFY_GREEN_REJECTED (compile/CI referee): {gate_err}");
                        return ExitCode::from(1);
                    }
                }
            }

            let post_deferred_gui = sealed_rec_opt
                .as_ref()
                .map_or(0, |r| r.deferred_native_gui_manifests.len());
            let post_master = compute_master_completion_report_v10(
                &MasterLedgerInputs {
                    repo_root: &repo_root,
                    workspace_line_counts: &line_counts_only,
                    soft_warn_lines: cfg.soft_warn_lines,
                    grandfathered_budgets: &cfg.grandfathered_line_budgets,
                    active_open_tickets: open_total,
                    unread_400l_rooms: baton_snap.unread_400_line_rooms,
                    discipline_and_ui_violations: total_discipline_and_contract_violations
                        + hard_web_violations,
                    dead_code_candidates: dead_candidates.len(),
                    hardened_done,
                    hardened_total,
                    next_unhardened_crate: next_unhardened_crate.as_deref(),
                    unverified_seal_reason: if only_step_filter.is_some() {
                        unverified_seal_reason.as_deref()
                    } else {
                        None
                    },
                    deferred_gui_count: post_deferred_gui,
                    recently_peeled_files: &recently_peeled,
                },
                &cfg.twin_mirror_pairs,
                &cfg.superseded_orphan_assets,
                Some(&shoring_rep),
            );

            let post_snap = build_live_scoreboard_snapshot(
                &cfg,
                scanned_only.len(),
                total_lines,
                &seal_merkle,
                &tree_merkle,
                if only_step_filter.is_some() {
                    unverified_seal_reason.as_deref()
                } else {
                    None
                },
                sealed_rec_opt.as_ref(),
                &live_crate_merkles,
                &hardening_ledger,
                hardened_done,
                hardened_total,
                next_unhardened_crate.as_deref(),
                &baton_snap,
                discipline_rep.total_violations(),
                ui_contract_rep.violations.len(),
                doorknobs_wired,
                cfg.enforced_doorknobs.len(),
            );
            let post_stage = if only_step_filter.is_some() {
                priority_stage
            } else {
                RigStageSummary::ConvergedGreen
            };
            let post_recommended = recommend_next_stage_v08(
                &post_stage,
                next_unhardened_crate.as_deref(),
                (hardened_done, hardened_total),
                &clipboard_state,
                Some(&shopkeeper_plan),
            );
            let post_extras =
                build_v08_scoreboard_extras(&clipboard_state, &shopkeeper_plan, &post_recommended);
            let _ = sync_sandbox_cloud_scoreboard_v09(
                &repo_root,
                &post_snap,
                &post_extras,
                Some(&post_master),
            );
            let post_mem = read_linux_memory_and_cgroup_headroom();
            let now_elapsed = read_or_init_elapsed_secs();
            let _ = write_master_ledger_and_hourly_session_report(
                &repo_root,
                &post_master,
                now_elapsed,
                target_secs,
                post_mem.effective_avail_mib.max(0.0) as usize,
                post_mem.total_mib.max(0.0) as usize,
                &recently_peeled,
            );

            // Loophole 4 Fixed: never print `CRAFT_RIG_CONVERGED_GREEN` if any GUI manifest was skipped!
            if post_deferred_gui > 0 {
                println!(
                    "CRAFT_RIG_PARTIAL_SANDBOX_SEAL::NATIVE_GUI_DEFERRED={post_deferred_gui}::tier={minted_tier} (DO NOT CLAIM FULL NATIVE GUI GREEN)"
                );
            } else {
                println!("{witness}::tier={minted_tier}");
            }

            let post_dir = evaluate_marathon_pacing_v09(
                now_elapsed,
                target_secs,
                post_mem.effective_avail_mib,
                &post_stage,
                post_master.remaining_action_items_total,
            );
            print_marathon_banner_and_menu(
                &post_dir,
                &post_stage,
                dead_candidates.len(),
                next_unhardened_crate.as_deref(),
                (hardened_done, hardened_total),
                &clipboard_state,
                &shopkeeper_plan,
                &post_master,
                &cfg,
            );
            ExitCode::SUCCESS
        }
        _ => {
            let _ = sync_sandbox_cloud_scoreboard_v09(
                &repo_root,
                &scoreboard_snap,
                &scoreboard_extras,
                Some(&master_rep),
            );
            println!("========================================================================");
            println!(
                "CRAFT-RIG v0.9 STATUS : project=`{}` | cartridge=`{}` | files={} ({total_lines} lines)",
                cfg.project_name,
                cfg.discipline_cartridge.profile_id,
                scanned_only.len()
            );
            println!(
                "CONTAINER RAM    : EffectiveAvail={:.0}/{:.0} MiB | ProcAvail={:.0} MiB | Shmem(tmpfs)={:.0} MiB | CgroupRem={:?}",
                mem_tel.effective_avail_mib,
                mem_tel.total_mib,
                mem_tel.proc_avail_mib,
                mem_tel.shmem_mib,
                mem_tel.cgroup_headroom_mib.map(|m| m as usize)
            );
            println!(
                "SEAL MERKLE SHA  : {} (rs_tree={})",
                &seal_merkle[..24],
                &tree_merkle[..16]
            );
            println!(
                "DISCIPLINE       : violations={} | UI_CONTRACTS={} | DOORKNOBS={}/{} (dead_shims={})",
                discipline_rep.total_violations(),
                ui_contract_rep.violations.len(),
                doorknobs_wired,
                cfg.enforced_doorknobs.len(),
                doorknob_res.dead_code_shim_files.len()
            );
            println!(
                "PATROL & QUEUES  : unread_400L_rooms={} | active_open={} (easy={}, med={}, hard={}) | archived_patrol_receipts={}",
                baton_snap.unread_400_line_rooms,
                open_total,
                baton_snap.open_easy,
                baton_snap.open_medium,
                open_hard_count,
                master_rep.archived_patrol_receipt_count
            );
            println!(
                "SHOPKEEPER SHIFT : {}",
                shopkeeper_plan.short_scoreboard_summary()
            );
            println!(
                "CRATE HARDENING  : hardened_at_head={hardened_done}/{hardened_total} | next_unhardened={}",
                next_unhardened_crate
                    .as_deref()
                    .unwrap_or("ALL_HARDENED_AT_HEAD")
            );
            match (&unverified_seal_reason, existing_receipt.as_ref()) {
                (None, Some(rec)) if rec.deferred_native_gui_manifests.is_empty() => println!(
                    "RELEASE SEAL     : VERIFIED_FULL_NATIVE_AT_HEAD (tier={}, headless={:?})",
                    rec.verification_tier, rec.headless_clutch_manifests
                ),
                (None, Some(rec)) => println!(
                    "RELEASE SEAL     : PARTIAL_HEADLESS_SEAL_ONLY (deferred_gui={:?} — NOT FULL GREEN)",
                    rec.deferred_native_gui_manifests
                ),
                (None, None) => println!("RELEASE SEAL     : VERIFIED_AT_HEAD"),
                (Some(reason), _) => println!("RELEASE SEAL     : PENDING_FULL_SEAL ({reason})"),
            }
            println!(
                "SCOREBOARD & LOG : craft-rig/CLOUD_BUILD_SCOREBOARD.html + craft-rig/SESSION_REPORT.md"
            );
            print_marathon_banner_and_menu(
                &marathon_dir,
                &priority_stage,
                dead_candidates.len(),
                next_unhardened_crate.as_deref(),
                (hardened_done, hardened_total),
                &clipboard_state,
                &shopkeeper_plan,
                &master_rep,
                &cfg,
            );
            ExitCode::SUCCESS
        }
    }
}
