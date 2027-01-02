// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! CLI Subcommand Handlers for `CraftRig v1.0.0` Structural Shoring, X-Ray Blueprints, Four-Station
//! Assignment Preview, and Single-Crate `--lib` Phone-Booth Verification.

use crate::autopilot_gearbox::AutopilotModelLadder;
use crate::autopilot_runner::{
    AutopilotShiftOptions, collect_repo_rs_sources_lines_and_digests,
    run_single_crate_phone_booth_gate, select_work_unit_for_station,
};
use crate::code_token_lock::{StationRole, station_for_model_id};
use crate::config_and_json::CraftRigRepoConfig;
use crate::structural_shoring::{
    SHORED_ROOMS_REL, XRAY_BLUEPRINTS_REL, analyze_workspace_structural_shoring,
    write_shored_rooms_and_xray_blueprints,
};
use std::collections::BTreeSet;
use std::env;
use std::path::Path;
use std::process::ExitCode;

pub fn try_dispatch_v10_station_subcommand(
    cmd: &str,
    args: &[String],
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> Option<ExitCode> {
    match cmd {
        "sync-shoring" | "xray-blueprints" => {
            let (raw_map, _, _) =
                collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
            let rep = analyze_workspace_structural_shoring(
                &raw_map,
                &cfg.twin_mirror_pairs,
                cfg.soft_warn_lines,
                cfg.forbid_neuter_pronouns_in_comments,
            );
            match write_shored_rooms_and_xray_blueprints(repo_root, &rep) {
                Ok((certified_cnt, red_cnt)) => {
                    println!(
                        "CRAFT-RIG v1.0 STRUCTURAL SHORING & X-RAY BLUEPRINTS SYNCED: scanned={} | clean_<={}L={} | certified_sound_>{}L={certified_cnt} | red_stateful_monoliths={red_cnt} | green_shored_rooms={} | twin_diffs={} -> `{SHORED_ROOMS_REL}` + `{XRAY_BLUEPRINTS_REL}`",
                        rep.total_scanned_files,
                        cfg.soft_warn_lines,
                        rep.clean_under_ceiling_count,
                        cfg.soft_warn_lines,
                        rep.green_shored_rooms.len(),
                        rep.twin_diff_blueprints.len()
                    );
                    for m in &rep.red_tagged_stateful_monoliths {
                        println!(
                            "  [RED STATEFUL MONOLITH -> STATION 4 CARBON ONLY] `{}` (prod={}L, test={}L, mut_self={}, callers={}) :: {}",
                            m.rel_path,
                            m.prod_lines,
                            m.inline_test_lines,
                            m.mut_self_count,
                            m.downstream_caller_files,
                            m.outside_in_blueprint_hint
                        );
                    }
                    Some(ExitCode::SUCCESS)
                }
                Err(e) => {
                    eprintln!("sync-shoring failed: {e}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "station-plan" => {
            let model_filter = args
                .windows(2)
                .find(|w| w[0] == "--model")
                .map(|w| w[1].as_str());
            let stations = if let Some(m) = model_filter {
                let role = StationRole::parse_flag(m).unwrap_or_else(|| station_for_model_id(m));
                vec![(m.to_string(), role)]
            } else {
                vec![
                    (
                        "gemini-4-hydrogen".to_string(),
                        StationRole::Station1XRayScout,
                    ),
                    (
                        "gemini-helium".to_string(),
                        StationRole::Station2CagedDocClerk,
                    ),
                    (
                        "gemini-4-neon".to_string(),
                        StationRole::Station3OutsideWallStressTester,
                    ),
                    (
                        "gemini-4-carbon".to_string(),
                        StationRole::Station4MasterArchitectSurgeon,
                    ),
                ]
            };
            println!("========================================================================");
            println!(
                "CRAFT-RIG v1.0 FOUR-STATION FACTORY PLAN (project=`{}`)",
                cfg.project_name
            );
            for (label, role) in stations {
                let next_u = select_work_unit_for_station(repo_root, cfg, role, &BTreeSet::new())
                    .map(|(u, _)| u);
                println!(
                    "  [Station {} — {} (`{label}`)] -> {:?}",
                    role.station_number(),
                    role.canonical_label(),
                    next_u
                );
            }
            println!("========================================================================");
            Some(ExitCode::SUCCESS)
        }
        "phone-booth-check" => {
            let Some(target_file) = args
                .windows(2)
                .find(|w| w[0] == "--file")
                .map(|w| w[1].as_str())
            else {
                eprintln!("usage: craft-rig phone-booth-check --file <rel_path_to_rs>");
                return Some(ExitCode::from(1));
            };
            match run_single_crate_phone_booth_gate(repo_root, cfg, target_file) {
                Ok(msg) => {
                    println!("CRAFT-RIG v1.0 {msg}");
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("PHONE_BOOTH_REJECTED: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        _ => None,
    }
}

pub fn parse_autopilot_cli_options(args: &[String]) -> AutopilotShiftOptions {
    let mut opts = AutopilotShiftOptions::default();
    if let Ok(env_ladder) = env::var("CRAFT_RIG_MODEL_LADDER")
        && !env_ladder.trim().is_empty()
    {
        opts.model_ladder_override = env_ladder;
    }
    if let Ok(env_usd) = env::var("CRAFT_RIG_DAILY_BUDGET_USD")
        && let Ok(parsed) = env_usd.trim().parse::<f64>()
    {
        opts.daily_cap_usd_micros = ((parsed.clamp(0.25, 25.0)) * 1_000_000.0) as u64;
    }
    let mut i = 0_usize;
    while i < args.len() {
        match args[i].as_str() {
            "--dry-run" => opts.dry_run = true,
            "--max-mins" if i + 1 < args.len() => {
                if let Ok(m) = args[i + 1].parse::<u64>() {
                    opts.max_shift_minutes = m.clamp(5, 90);
                }
                i += 1;
            }
            "--daily-budget-usd" if i + 1 < args.len() => {
                if let Ok(usd) = args[i + 1].parse::<f64>() {
                    opts.daily_cap_usd_micros = ((usd.clamp(0.25, 25.0)) * 1_000_000.0) as u64;
                }
                i += 1;
            }
            "--max-slices" if i + 1 < args.len() => {
                if let Ok(s) = args[i + 1].parse::<usize>() {
                    opts.max_slices = s.clamp(1, 16);
                }
                i += 1;
            }
            "--models" if i + 1 < args.len() => {
                opts.model_ladder_override = args[i + 1].clone();
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    opts
}

pub(crate) fn ordered_station_models(
    ladder: &AutopilotModelLadder,
    cooled_down: &BTreeSet<String>,
) -> Vec<String> {
    let mut ordered = Vec::new();
    // Station 4 (`Carbon`) leads architectural & monolith slices; Station 3 (`Neon`) builds
    // outside-the-wall `tests/` suites; Station 2 (`Helium`) handles code-hash-locked docs;
    // Station 1 (`Hydrogen`) refreshes zero-compile X-ray blueprints.
    for candidate in [
        &ladder.frontier_heavy,
        &ladder.standard_cruise,
        &ladder.overdrive_economy,
    ] {
        if !candidate.is_empty() && !cooled_down.contains(candidate) && !ordered.contains(candidate)
        {
            ordered.push(candidate.clone());
        }
    }
    for extra in &ladder.discovered_catalog {
        if !extra.is_empty() && !cooled_down.contains(extra) && !ordered.contains(extra) {
            ordered.push(extra.clone());
        }
    }
    ordered
}

pub fn try_dispatch_early_maintenance_cmd(
    cmd: &str,
    args: &[String],
    repo_root: &Path,
    gate_scratch_target: &Path,
) -> Option<ExitCode> {
    if matches!(cmd, "--help" | "-h" | "quickstart")
        || (cmd == "help" && !repo_root.join("craft-rig.json").is_file())
    {
        let project_name = CraftRigRepoConfig::load_from_path(&repo_root.join("craft-rig.json"))
            .map(|c| c.project_name)
            .unwrap_or_else(|_| "greenfield-workspace".to_string());
        print!(
            "{}",
            crate::cassette_preflight_linter::render_five_workflow_quickstart(&project_name)
        );
        return Some(ExitCode::SUCCESS);
    }
    if cmd == "init" {
        let project_slug = args
            .windows(2)
            .find(|w| w[0] == "--project" || w[0] == "--name")
            .map(|w| w[1].as_str())
            .or_else(|| repo_root.file_name().and_then(|n| n.to_str()))
            .unwrap_or("craft-workspace");
        let profile_id = args
            .windows(2)
            .find(|w| w[0] == "--profile")
            .map(|w| w[1].as_str())
            .unwrap_or("pure-rust-craft");
        let scaffold = !args.iter().any(|a| a == "--no-scaffold");
        return match crate::greenfield_bootstrap::bootstrap_greenfield_workspace(
            repo_root,
            project_slug,
            profile_id,
            scaffold,
        ) {
            Ok(rep) => {
                println!(
                    "CRAFT-RIG v1.6 LAW-19 GREENFIELD WORKSPACE INITIALIZED: project=`{}` | profile=`{}` | created_files={} | state_dir=`{}` | rnd_snapshot=`{}`",
                    rep.project_slug,
                    rep.profile_id,
                    rep.created_files.len(),
                    rep.state_dir_rel,
                    rep.snapshot_rel
                );
                Some(ExitCode::SUCCESS)
            }
            Err(err) => {
                eprintln!("craft-rig init failed: {err}");
                Some(ExitCode::from(1))
            }
        };
    }
    if cmd == "prune-caches" {
        let purge_git = args.iter().any(|a| a == "--purge-git-db");
        let fix_locks = args.iter().any(|a| a == "--fix-lockfiles");
        let rep = crate::container_diet::prune_disposable_caches(
            repo_root,
            gate_scratch_target,
            purge_git,
            fix_locks,
        );
        let mem = crate::container_diet::read_linux_memory_and_cgroup_headroom();
        println!(
            "CRAFT-RIG v1.6 CACHE DIET COMPLETE: gate_target={} | registry_cache={} | git_db={} | git_db_shielded={} | orphan_pkg_lock={} | tmp_sysroot={} | stale_pkgconfig_shim={} | MemAvail={:.0}/{:.0} MiB (Shmem={:.0} MiB)",
            rep.removed_gate_target,
            rep.removed_registry_cache,
            rep.removed_git_db,
            rep.shielded_git_db,
            rep.removed_orphan_package_lock,
            rep.removed_tmp_sysroot,
            rep.removed_stale_pkgconfig_shim,
            mem.effective_avail_mib,
            mem.total_mib,
            mem.shmem_mib
        );
        return Some(ExitCode::SUCCESS);
    }
    if cmd == "migrate-brand" {
        let plan_rel = args
            .windows(2)
            .find(|w| w[0] == "--plan")
            .map(|w| w[1].as_str())
            .unwrap_or("craft-rig/BRAND_MIGRATION.json");
        let plan_path = repo_root.join(plan_rel);
        let raw_plan = match std::fs::read_to_string(&plan_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("migrate-brand failed reading {}: {e}", plan_path.display());
                return Some(ExitCode::from(1));
            }
        };
        let plan = match crate::brand_migrator::BrandMigrationPlan::from_json_str(&raw_plan) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("migrate-brand JSON parse error: {e}");
                return Some(ExitCode::from(1));
            }
        };
        return match crate::brand_migrator::execute_brand_migration(repo_root, &plan_path, &plan) {
            Ok(rec) => {
                if let Ok(fresh_cfg) =
                    CraftRigRepoConfig::load_from_path(&repo_root.join("craft-rig.json"))
                {
                    let (_, _, digests_and_lines) =
                        collect_repo_rs_sources_lines_and_digests(repo_root, &fresh_cfg.scan_roots);
                    let sha_only: std::collections::BTreeMap<String, String> = digests_and_lines
                        .into_iter()
                        .map(|(k, (sha, _))| (k, sha))
                        .collect();
                    let live_merkles = crate::config_and_json::compute_per_crate_merkle_digests(
                        &fresh_cfg.hardening_target_crates,
                        &sha_only,
                    );
                    let ledger_path = repo_root.join("craft-rig/CRATE_HARDENING_LEDGER.json");
                    let existing_ledger =
                        crate::config_and_json::load_crate_hardening_ledger(&ledger_path);
                    let mut refreshed_ledger = std::collections::BTreeMap::new();
                    for k in existing_ledger.keys() {
                        if let Some(new_sha) = live_merkles.get(k) {
                            refreshed_ledger.insert(k.clone(), new_sha.clone());
                        }
                    }
                    let _ = crate::config_and_json::save_crate_hardening_ledger(
                        &ledger_path,
                        &refreshed_ledger,
                    );
                    let _ = crate::master_completion_ledger::write_oracle_lock_file(
                        repo_root,
                        &fresh_cfg.oracle_anchor_files,
                    );
                }
                println!(
                    "CRAFT-RIG v1.6 BRAND MIGRATION GREEN: moved={} | rewritten={} | locks={} | manifest_entries={} | baton_files={} | ratchets={} | residual={}",
                    rec.moved_paths,
                    rec.rewritten_files,
                    rec.resorted_lockfiles,
                    rec.updated_source_manifest_entries,
                    rec.preserved_clean_baton_files,
                    rec.updated_state_ratchet_hashes,
                    rec.residual_legacy_hits
                );
                Some(ExitCode::SUCCESS)
            }
            Err(err) => {
                eprintln!("CRAFT-RIG MIGRATE-BRAND FAILED: {err}");
                Some(ExitCode::from(1))
            }
        };
    }
    None
}
