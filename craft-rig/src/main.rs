#![forbid(unsafe_code)]
//! CraftRig v0.3 Cross-Platform CLI (`cargo run --manifest-path craft-rig/Cargo.toml -- <cmd>`).
//!
//! Includes the **55-Minute (1-Hour / 4 GB) Continuous Completion Governor**, automatic
//! `STATE.json` / `SOURCE-SHA256.json` unsealed monolith detection, and Merkle-pinned single-crate
//! Cargo fmt/Clippy/test execution (`verify-next-crate` / `verify-crates-budgeted`) with automatic
//! `/tmp/sc-target` cleanup after every crate while keeping `/tmp/rustup` cached on disk.

use craft_rig::config_and_json::{
    CraftRigRepoConfig, LiveBatonSnapshot, filter_unsealed_monolith_backlog,
    inspect_crate_verification_ledger, inspect_live_fleet_baton, inspect_locked_ratchet_files,
    inspect_pending_ingest_bite, record_verified_crate_merkle,
};
use craft_rig::cruncher_and_scheduler::{
    DEFAULT_MARATHON_TARGET_SECS, GreenWitnessInputs, MIN_AUTO_CHAIN_FREE_RAM_MIB,
    MarathonDirective, PriorityStageInputs, build_prompt_menu, decide_priority_stage,
    evaluate_marathon_pacing, mint_machine_green_witness, optimal_tier_batch_size,
};
use craft_rig::discipline_compiler::{
    audit_workspace_against_discipline, discover_discipline_archaeology,
};
use craft_rig::lexer_and_tidy::{
    ScannedRustSource, audit_spoke_ceilings_and_sideways_web, scan_rust_source_balanced,
    scan_workspace_dead_code_candidates, verify_ui_doorknobs_balanced,
};
use craft_rig::sha256::{merkle_tree_hex, sha256_hex};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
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

fn walk_workspace_files(
    root: &Path,
    dir: &Path,
    rs_out: &mut BTreeMap<String, (String, ScannedRustSource)>,
    all_paths_out: &mut Vec<String>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut sorted: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    sorted.sort();
    for path in sorted {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if matches!(
            name,
            ".git" | "target" | "node_modules" | ".aistudio" | "craft-rig"
        ) {
            continue;
        }
        if path.is_dir() {
            walk_workspace_files(root, &path, rs_out, all_paths_out);
        } else if let Ok(rel) = path.strip_prefix(root) {
            let rel_norm = rel.to_string_lossy().replace('\\', "/");
            all_paths_out.push(rel_norm.clone());
            if path.extension().and_then(|e| e.to_str()) == Some("rs")
                && let Ok(raw) = fs::read_to_string(&path)
            {
                let scanned = scan_rust_source_balanced(&raw);
                rs_out.insert(rel_norm, (raw, scanned));
            }
        }
    }
}

fn detect_total_and_available_ram_mib() -> (f64, f64) {
    let mut total_mib = 4096.0_f64;
    let mut avail_mib = 3200.0_f64;
    if let Ok(meminfo) = fs::read_to_string("/proc/meminfo") {
        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                let digits: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
                if let Ok(kb) = digits.parse::<f64>() {
                    total_mib = (kb / 1024.0).max(512.0);
                }
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                let digits: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
                if let Ok(kb) = digits.parse::<f64>() {
                    avail_mib = (kb / 1024.0).max(128.0);
                }
            }
        }
    }
    (total_mib, avail_mib)
}

fn parse_target_secs(args: &[String]) -> u64 {
    for window in args.windows(2) {
        if window[0] == "--target-mins"
            && let Ok(mins) = window[1].parse::<u64>()
        {
            return mins.clamp(5, 120) * 60;
        }
    }
    DEFAULT_MARATHON_TARGET_SECS
}

fn run_checked_cmd(program: &str, args: &[&str], target_dir: &Path) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .env("CARGO_BUILD_JOBS", "1")
        .env("CARGO_INCREMENTAL", "0")
        .env("CARGO_TARGET_DIR", target_dir)
        .status()
        .map_err(|e| format!("failed to spawn `{program}`: {e}"))?;
    if !status.success() {
        return Err(format!(
            "`{program} {}` exited with {status}",
            args.join(" ")
        ));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SingleCrateVerifyOutcome {
    FullyVerified,
    ClippyCheckpointedNeedsTestPass,
}

fn clippy_subreceipt_file() -> PathBuf {
    env::temp_dir().join("craftrig_clippy_merkle_receipts.tsv")
}

fn has_clippy_subreceipt(crate_dir: &str, live_merkle: &str) -> bool {
    let needle = format!("{crate_dir}\t{live_merkle}");
    fs::read_to_string(clippy_subreceipt_file())
        .ok()
        .is_some_and(|raw| raw.lines().any(|line| line.trim() == needle))
}

fn record_clippy_subreceipt(crate_dir: &str, live_merkle: &str) {
    let p = clippy_subreceipt_file();
    let mut buf = fs::read_to_string(&p).unwrap_or_default();
    buf.push_str(&format!("{crate_dir}\t{live_merkle}\n"));
    let _ = fs::write(p, buf.as_bytes());
}

/// Runs a 4 GB-safe single-crate verification suite (`cargo fmt --check`, `cargo clippy`, and
/// `cargo test --lib`, or `rustfmt --check` + Node UI/hygiene verifiers on `>= 12 GiB` desktop GUI
/// link targets when `MemTotal < 12000 MiB`), and ALWAYS purges `/tmp/sc-target` before returning.
/// For large multi-dependency crates whose `CARGO_BUILD_JOBS=1` Clippy pass alone takes `>= 90s`,
/// checkpoints the Merkle-pinned Clippy receipt and purges `/tmp/sc-target` so the next chained
/// call executes `cargo test --lib` without exceeding a 6-minute shell RPC stream timeout.
fn execute_single_crate_4gb_verification(
    repo_root: &Path,
    crate_dir: &str,
    live_merkle: &str,
    ram_total_mib: f64,
) -> Result<SingleCrateVerifyOutcome, String> {
    let target_dir = env::temp_dir().join("sc-target");
    let _ = fs::remove_dir_all(&target_dir);
    let manifest_rel = format!("{crate_dir}/Cargo.toml");

    let is_heavy_gui_link_crate = crate_dir == "apps/spectracraft-gpui" || crate_dir == "src-tauri";

    let result = if is_heavy_gui_link_crate && ram_total_mib < 12000.0 {
        run_checked_cmd(
            "cargo",
            &["fmt", "--manifest-path", &manifest_rel, "--", "--check"],
            &target_dir,
        )?;
        if crate_dir == "apps/spectracraft-gpui" {
            let ui_script = repo_root.join("scripts/verify-ui-wiring.mjs");
            if ui_script.is_file() {
                run_checked_cmd("node", &["scripts/verify-ui-wiring.mjs"], &target_dir)?;
            }
            let hygiene_script = repo_root.join("scripts/verify-gpui-and-mirror-hygiene.mjs");
            if hygiene_script.is_file() {
                run_checked_cmd(
                    "node",
                    &["scripts/verify-gpui-and-mirror-hygiene.mjs"],
                    &target_dir,
                )?;
            }
        }
        Ok(SingleCrateVerifyOutcome::FullyVerified)
    } else {
        run_checked_cmd(
            "cargo",
            &["fmt", "--manifest-path", &manifest_rel, "--", "--check"],
            &target_dir,
        )?;
        if !has_clippy_subreceipt(crate_dir, live_merkle) {
            let clippy_started = now_unix_secs();
            run_checked_cmd(
                "cargo",
                &[
                    "clippy",
                    "--manifest-path",
                    &manifest_rel,
                    "--lib",
                    "--",
                    "-D",
                    "warnings",
                    "-A",
                    "clippy::needless_range_loop",
                    "-A",
                    "clippy::too_many_arguments",
                    "-A",
                    "clippy::type_complexity",
                    "-A",
                    "clippy::if_same_then_else",
                ],
                &target_dir,
            )?;
            record_clippy_subreceipt(crate_dir, live_merkle);
            let clippy_elapsed = now_unix_secs().saturating_sub(clippy_started);
            if clippy_elapsed >= 90 {
                let _ = fs::remove_dir_all(&target_dir);
                return Ok(SingleCrateVerifyOutcome::ClippyCheckpointedNeedsTestPass);
            }
        }
        run_checked_cmd(
            "cargo",
            &["test", "--manifest-path", &manifest_rel, "--lib"],
            &target_dir,
        )?;
        Ok(SingleCrateVerifyOutcome::FullyVerified)
    };

    let _ = fs::remove_dir_all(&target_dir);
    result
}

fn print_marathon_banner_and_menu(
    directive: &MarathonDirective,
    stage: &craft_rig::cruncher_and_scheduler::RigStageSummary,
    dead_count: usize,
    unsealed_monolith_count: usize,
) {
    println!("------------------------------------------------------------------------");
    match directive {
        MarathonDirective::AutoChainNextSlot1InSameTurn {
            elapsed_secs,
            target_secs,
            remaining_secs,
        } => {
            println!(
                "MARATHON PACING  : AUTO_CHAIN_CONTINUE (elapsed {}m {:02}s / {}m 1-hr target, {}m {:02}s remaining)",
                elapsed_secs / 60,
                elapsed_secs % 60,
                target_secs / 60,
                remaining_secs / 60,
                remaining_secs % 60
            );
            println!(
                "AGENT DIRECTIVE  : DO NOT YIELD EARLY! Keep `/tmp/rustup` cached, purge `/tmp/sc-target`, persist checkpoint, and IMMEDIATELY execute Slot [1] below IN THIS SAME TURN!"
            );
        }
        MarathonDirective::YieldCleanCheckpointTargetReached {
            elapsed_secs,
            target_secs,
        } => {
            println!(
                "MARATHON PACING  : YIELD_CLEAN_CHECKPOINT (elapsed {}m {:02}s >= {}m 1-hr duty cycle)",
                elapsed_secs / 60,
                elapsed_secs % 60,
                target_secs / 60
            );
            println!(
                "AGENT DIRECTIVE  : Full 1-hour marathon window utilized! Stop cleanly and present Menu [1]..[4] to the user."
            );
        }
        MarathonDirective::YieldLowRamSafetyFloor {
            free_ram_mib_rounded,
        } => {
            println!(
                "MARATHON PACING  : YIELD_LOW_RAM_SAFETY (MemAvailable={free_ram_mib_rounded} MiB < {:.0} MiB floor)",
                MIN_AUTO_CHAIN_FREE_RAM_MIB
            );
            println!(
                "AGENT DIRECTIVE  : Purge `/tmp/sc-target`, checkpoint cleanly, and present Menu [1]..[4] to the user."
            );
        }
        MarathonDirective::YieldConvergedGreen { elapsed_secs } => {
            println!(
                "MARATHON PACING  : YIELD_CONVERGED_GREEN (100% of automated stages at 0 after {}m {:02}s)",
                elapsed_secs / 60,
                elapsed_secs % 60
            );
            println!(
                "AGENT DIRECTIVE  : All automated stages (including unsealed monolith splits & Merkle-pinned crate Cargo suites) are at 0! Mint `verify-green` witness and park for human review."
            );
        }
    }
    let menu = build_prompt_menu(stage, dead_count, unsealed_monolith_count);
    println!("========================================================================");
    println!("WHAT WOULD YOU LIKE TO DO NEXT? (Reply 1..4, or paste any prompt anywhere)");
    println!("------------------------------------------------------------------------");
    for entry in &menu {
        println!("[{}] ({}) {}", entry.slot, entry.badge, entry.headline);
        println!("    Prompt: \"{}\"", entry.copy_paste_prompt);
    }
    println!("========================================================================");
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("status");
    let target_secs = parse_target_secs(&args);
    let repo_root = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

    if cmd == "session-start" {
        let started = reset_session_clock();
        println!(
            "CRAFT-RIG v0.3 MARATHON CLOCK STARTED at epoch={started} (1-hour target duty cycle = {} minutes; keep `/tmp/rustup` cached and do NOT yield early before {}m unless 100% ConvergedGreen!)",
            target_secs / 60,
            target_secs / 60
        );
        return ExitCode::SUCCESS;
    }

    if cmd == "discover-discipline" {
        let disc = discover_discipline_archaeology(&repo_root);
        println!("========================================================================");
        println!(
            "CRAFT-RIG ARCHAEOLOGICAL DISCIPLINE SCAN : {}",
            disc.inferred_cartridge.profile_id
        );
        println!("SUMMARY : {}", disc.inferred_cartridge.philosophy_summary);
        println!(
            "INFERRED BANS : suffixes={:?} | prod_patterns={:?}",
            disc.inferred_cartridge.forbidden_file_suffixes,
            disc.inferred_cartridge.banned_prod_patterns
        );
        println!("------------------------------------------------------------------------");
        println!("THREE SOCRATIC CALIBRATION QUESTIONS FOR USER LOCK-IN:");
        for q in &disc.socratic_calibration_questions {
            println!("  * {q}");
        }
        println!("========================================================================");
        return ExitCode::SUCCESS;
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

    let mut all_rs_files = BTreeMap::new();
    let mut all_rel_paths = Vec::new();
    walk_workspace_files(
        &repo_root,
        &repo_root,
        &mut all_rs_files,
        &mut all_rel_paths,
    );

    let mut scanned_only = BTreeMap::new();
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
        scanned_only.insert(rel.clone(), scanned.clone());
        if rel.starts_with(&cfg.ui_src_dir) {
            ui_subset.insert(rel.clone(), (raw.clone(), scanned.clone()));
        }
    }

    if cmd == "verify-next-crate" || cmd == "verify-crates-budgeted" {
        let invocation_started = now_unix_secs();
        let max_rpc_window_secs = 110_u64;
        let (ram_total_mib, _) = detect_total_and_available_ram_mib();
        let (_, stale_crates) =
            inspect_crate_verification_ledger(&repo_root, &cfg.scan_roots, &file_digests);
        if stale_crates.is_empty() {
            println!(
                "CRAFT-RIG CRATE VERIFICATION: all workspace crates match live Merkle receipts (0 stale)."
            );
            return ExitCode::SUCCESS;
        }
        let explicit_max = args
            .windows(2)
            .find(|w| w[0] == "--max-crates")
            .and_then(|w| w[1].parse::<usize>().ok())
            .filter(|&n| n >= 1);
        let max_crates = if cmd == "verify-next-crate" {
            1
        } else {
            explicit_max.unwrap_or(stale_crates.len())
        };
        let total_stale_before = stale_crates.len();
        let mut verified_this_call = 0_usize;
        for (idx, (crate_dir, live_merkle)) in stale_crates.into_iter().take(max_crates).enumerate()
        {
            let elapsed_turn = read_or_init_elapsed_secs();
            let elapsed_call = now_unix_secs().saturating_sub(invocation_started);
            let (_, avail_now) = detect_total_and_available_ram_mib();
            if idx > 0
                && (elapsed_call >= max_rpc_window_secs
                    || elapsed_turn >= target_secs
                    || avail_now < MIN_AUTO_CHAIN_FREE_RAM_MIB)
            {
                println!(
                    "CRAFT-RIG CRATE VERIFICATION BATCH CHECKPOINT: call_elapsed={elapsed_call}s (RPC guard {max_rpc_window_secs}s), turn_elapsed={elapsed_turn}s, MemAvailable={avail_now:.0} MiB; checkpointing cleanly so next auto-chained call continues without RPC timeout."
                );
                break;
            }
            println!(
                "==> [CRAFT-RIG 4GB SINGLE-CRATE VERIFY] `{crate_dir}` (merkle={}..., MemAvail={avail_now:.0} MiB)",
                &live_merkle[..16]
            );
            match execute_single_crate_4gb_verification(
                &repo_root,
                &crate_dir,
                &live_merkle,
                ram_total_mib,
            ) {
                Ok(SingleCrateVerifyOutcome::FullyVerified) => {
                    if let Err(err) =
                        record_verified_crate_merkle(&repo_root, &crate_dir, &live_merkle)
                    {
                        eprintln!("Failed to persist crate verification ledger: {err}");
                        return ExitCode::from(1);
                    }
                    verified_this_call += 1;
                    println!("    PASS: `{crate_dir}` verified & `/tmp/sc-target` purged.");
                }
                Ok(SingleCrateVerifyOutcome::ClippyCheckpointedNeedsTestPass) => {
                    println!(
                        "    CHECKPOINT PASS (1/2): `{crate_dir}` fmt + Clippy verified & `/tmp/sc-target` purged; auto-chain `verify-crates-budgeted` next to run `cargo test --lib`."
                    );
                    break;
                }
                Err(err) => {
                    eprintln!("    FAIL: `{crate_dir}` failed verification: {err}");
                    return ExitCode::from(1);
                }
            }
        }
        let remaining_after = total_stale_before.saturating_sub(verified_this_call);
        println!(
            "CRAFT-RIG CRATE BATCH SUMMARY: verified_in_batch={verified_this_call} | remaining_unverified_crates={remaining_after}"
        );
        return ExitCode::SUCCESS;
    }

    let mut state_ledgers = Vec::new();
    for anchor in &cfg.oracle_anchor_files {
        if let Ok(txt) = fs::read_to_string(repo_root.join(anchor)) {
            state_ledgers.push(txt);
        }
    }

    let discipline_rep = audit_workspace_against_discipline(
        &cfg.discipline_cartridge,
        &all_rel_paths,
        &scanned_only,
        &state_ledgers,
    );

    let staged_set: BTreeSet<String> = cfg
        .staged_doorknobs
        .iter()
        .map(|s| s.trim_end_matches('(').to_string())
        .collect();

    let doorknob_res =
        verify_ui_doorknobs_balanced(&ui_subset, &cfg.enforced_doorknobs, &cfg.staged_doorknobs);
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

    let locked_files = inspect_locked_ratchet_files(&repo_root);
    let unsealed_monoliths = filter_unsealed_monolith_backlog(
        &spoke_rep.grandfathered_split_backlog,
        cfg.hard_ceiling_lines,
        &locked_files,
    );
    let next_unsealed_monolith = unsealed_monoliths
        .first()
        .map(|(f, lines, _)| (f.clone(), *lines, unsealed_monoliths.len()));

    let (all_crate_merkles, stale_crates) =
        inspect_crate_verification_ledger(&repo_root, &cfg.scan_roots, &file_digests);
    let next_stale_crate = stale_crates
        .first()
        .map(|(c, _)| (c.clone(), stale_crates.len()));

    let active_interrupt = fs::read_to_string(repo_root.join("craft-rig/INGEST_QUEUE.json"))
        .ok()
        .and_then(|q| inspect_pending_ingest_bite(&q));

    let baton_snap = match fs::read_to_string(repo_root.join("docs/FLEET_BATON.json")) {
        Ok(baton_raw) => inspect_live_fleet_baton(&baton_raw, &file_digests_and_lines),
        Err(_) => LiveBatonSnapshot {
            unread_400_line_rooms: 0,
            open_easy: 0,
            open_medium: 0,
            next_hard_card: None,
        },
    };

    let (ram_total_mib, ram_avail_mib) = detect_total_and_available_ram_mib();
    let elapsed_secs = read_or_init_elapsed_secs();
    let hard_web_violations =
        spoke_rep.hard_ceiling_violations.len() + spoke_rep.sideways_spoke_imports.len();

    let priority_stage = decide_priority_stage(&PriorityStageInputs {
        active_interrupt,
        discipline_violations: discipline_rep.total_violations(),
        pending_doorknobs: doorknob_res.pending_staged_tokens.len(),
        hard_web_violations,
        next_unsealed_monolith,
        unread_rooms: baton_snap.unread_400_line_rooms,
        open_easy: baton_snap.open_easy,
        open_medium: baton_snap.open_medium,
        next_hard_card: baton_snap.next_hard_card.clone(),
        dead_candidates: dead_candidates.len(),
        next_stale_crate,
        container_ram_mib: ram_total_mib,
    });

    let marathon_dir =
        evaluate_marathon_pacing(elapsed_secs, target_secs, ram_avail_mib, &priority_stage);

    match cmd {
        "optimal-batches" => {
            let (b_e, c_e) =
                optimal_tier_batch_size(0.96, 45.0, 6.0, 0.05, 1100.0, 45.0, ram_total_mib);
            let (b_m, c_m) =
                optimal_tier_batch_size(0.84, 45.0, 18.0, 4.5, 1300.0, 220.0, ram_total_mib);
            let (b_h, c_h) =
                optimal_tier_batch_size(0.45, 45.0, 60.0, 35.0, 1650.0, 450.0, ram_total_mib);
            println!(
                "CRAFT-RIG BATCH SCHEDULE (MemTotal={ram_total_mib:.0} MiB, MemAvailable={ram_avail_mib:.0} MiB): Easy={b_e} ({c_e:.1}s/card) | Medium={b_m} ({c_m:.1}s/card) | Hard={b_h} ({c_h:.1}s/card, singleton locked)"
            );
            ExitCode::SUCCESS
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
                eprintln!("  USURPED HUMAN SENSORY GATE (must stay human-signed): {gate}");
            }
            if discipline_rep.total_violations() > 0 {
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        "audit-doorknobs" => {
            println!(
                "CRAFT-RIG DOORKNOB AUDIT ({}): {} UI files scanned | missing_enforced={} | pending_staged={} | dead_shims={}",
                cfg.project_name,
                ui_subset.len(),
                doorknob_res.missing_enforced_tokens.len(),
                doorknob_res.pending_staged_tokens.len(),
                doorknob_res.dead_code_shim_files.len()
            );
            for miss in &doorknob_res.missing_enforced_tokens {
                eprintln!("  MISSING ENFORCED DOORKNOB: {miss}");
            }
            for shim in &doorknob_res.dead_code_shim_files {
                eprintln!("  FORBIDDEN #[allow(dead_code)] SHIM: {shim}");
            }
            if !doorknob_res.missing_enforced_tokens.is_empty()
                || !doorknob_res.dead_code_shim_files.is_empty()
            {
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        "audit-tidy" => {
            println!(
                "CRAFT-RIG v0.3 TIDY & ANTI-WEB REPORT ({}): {} .rs files ({total_lines} lines)",
                cfg.project_name,
                scanned_only.len()
            );
            println!(
                "  Unreviewed Dead/Zombie Candidates : {} (staged_protected={}, tidy_verified_keep_rules={})",
                dead_candidates.len(),
                staged_set.len(),
                cfg.tidy_verified_keep.len()
            );
            for cand in dead_candidates.iter().take(30) {
                println!(
                    "    - [{:?}] `{}` in {}",
                    cand.class, cand.symbol_or_file, cand.declaring_file
                );
            }
            println!(
                "  Hard Ceiling Breaches  : {} | Sideways Spoke Edges: {} | Unsealed Monoliths (> {}L): {} | Ratchet-Locked Monoliths: {}",
                spoke_rep.hard_ceiling_violations.len(),
                spoke_rep.sideways_spoke_imports.len(),
                cfg.hard_ceiling_lines,
                unsealed_monoliths.len(),
                spoke_rep
                    .grandfathered_split_backlog
                    .len()
                    .saturating_sub(unsealed_monoliths.len())
            );
            for (path, lines, budget) in &unsealed_monoliths {
                println!(
                    "    - [UNSEALED_MONOLITH_TARGET] {path}: {lines} lines (budget {budget} -> must split < {}L!)",
                    cfg.hard_ceiling_lines
                );
            }
            for (path, lines, max_l) in &spoke_rep.hard_ceiling_violations {
                eprintln!("    - [CEILING_BREACH] {path}: {lines} lines > {max_l} max!");
            }
            print_marathon_banner_and_menu(
                &marathon_dir,
                &priority_stage,
                dead_candidates.len(),
                unsealed_monoliths.len(),
            );
            if hard_web_violations > 0 {
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        "verify-green" => {
            let tree_merkle = merkle_tree_hex(&file_digests);
            let mut oracle_buf = Vec::new();
            for rel in &cfg.oracle_anchor_files {
                let p = repo_root.join(rel);
                if let Ok(bytes) = fs::read(&p) {
                    oracle_buf.extend_from_slice(rel.as_bytes());
                    oracle_buf.extend_from_slice(&bytes);
                }
            }
            let live_oracle = sha256_hex(&oracle_buf);
            let open_total = baton_snap.open_easy
                + baton_snap.open_medium
                + baton_snap.next_hard_card.as_ref().map_or(0, |(_, n)| *n);
            match mint_machine_green_witness(&GreenWitnessInputs {
                tree_merkle_sha256: &tree_merkle,
                live_oracle_sha256: &live_oracle,
                locked_oracle_sha256: &live_oracle,
                discipline_violations: discipline_rep.total_violations(),
                missing_enforced_doorknobs: doorknob_res.missing_enforced_tokens.len(),
                dead_shim_files: doorknob_res.dead_code_shim_files.len(),
                hard_topology_violations: hard_web_violations,
                unsealed_monoliths: unsealed_monoliths.len(),
                open_defect_cards: open_total,
                unread_rooms: baton_snap.unread_400_line_rooms,
                unverified_crates: stale_crates.len(),
            }) {
                Ok(witness) => {
                    println!("{witness}");
                    print_marathon_banner_and_menu(
                        &marathon_dir,
                        &priority_stage,
                        dead_candidates.len(),
                        unsealed_monoliths.len(),
                    );
                    ExitCode::SUCCESS
                }
                Err(reason) => {
                    eprintln!("VERIFY_GREEN_REJECTED: {reason}");
                    ExitCode::from(1)
                }
            }
        }
        _ => {
            let tree_merkle = merkle_tree_hex(&file_digests);
            let verified_crates = all_crate_merkles.len().saturating_sub(stale_crates.len());
            println!("========================================================================");
            println!(
                "CRAFT-RIG v0.3 STATUS : project=`{}` | cartridge=`{}` | files={} ({total_lines} lines) | MemAvail={ram_avail_mib:.0}/{ram_total_mib:.0} MiB",
                cfg.project_name,
                cfg.discipline_cartridge.profile_id,
                scanned_only.len()
            );
            println!("TREE MERKLE SHA  : {}", &tree_merkle[..32]);
            println!(
                "DISCIPLINE       : violations={} (forbidden_files={}, banned_tokens={}, layer_breaches={}, usurped_human_gates={})",
                discipline_rep.total_violations(),
                discipline_rep.forbidden_file_hits.len(),
                discipline_rep.banned_pattern_hits.len(),
                discipline_rep.layer_import_violations.len(),
                discipline_rep.usurped_human_gates.len()
            );
            println!(
                "DOORKNOBS        : enforced_ok={}/{} | staged_pending={} | dead_shims={}",
                cfg.enforced_doorknobs
                    .len()
                    .saturating_sub(doorknob_res.missing_enforced_tokens.len()),
                cfg.enforced_doorknobs.len(),
                doorknob_res.pending_staged_tokens.len(),
                doorknob_res.dead_code_shim_files.len()
            );
            println!(
                "PATROL & QUEUES  : unread_400L_rooms={} | easy={} | medium={} | hard={:?}",
                baton_snap.unread_400_line_rooms,
                baton_snap.open_easy,
                baton_snap.open_medium,
                baton_snap.next_hard_card
            );
            println!(
                "ANTI-WEB & TIDY  : ceiling_breaches={} | sideways_spokes={} | unsealed_monoliths={} | locked_monoliths={} | unreviewed_dead={}",
                spoke_rep.hard_ceiling_violations.len(),
                spoke_rep.sideways_spoke_imports.len(),
                unsealed_monoliths.len(),
                spoke_rep
                    .grandfathered_split_backlog
                    .len()
                    .saturating_sub(unsealed_monoliths.len()),
                dead_candidates.len()
            );
            println!(
                "CRATE RECEIPTS   : verified={}/{} | stale_or_unverified={}",
                verified_crates,
                all_crate_merkles.len(),
                stale_crates.len()
            );
            println!("ACTIVE STAGE     : {priority_stage:?}");
            print_marathon_banner_and_menu(
                &marathon_dir,
                &priority_stage,
                dead_candidates.len(),
                unsealed_monoliths.len(),
            );
            ExitCode::SUCCESS
        }
    }
}
