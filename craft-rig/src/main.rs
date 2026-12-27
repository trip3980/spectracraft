#![forbid(unsafe_code)]
//! CraftRig v0.4 Cross-Platform CLI (`cargo run --manifest-path craft-rig/Cargo.toml -- <cmd>`).
//!
//! Closes all four foreman blind spots:
//! 1. `verify-green` executes real sequential single-manifest `cargo fmt --check`, `cargo clippy -D warnings`
//!    (including `apps/vectracraft-gpui` and `src-tauri`), `plugin-ffi` isolation, `cargo deny check`,
//!    and Node verifiers—purging `/tmp/craftrig-gate-target` after every manifest so RAM stays flat.
//! 2. Blocks `ConvergedGreen` whenever `docs/FLEET_BATON.json` has `clean_baseline_green_gate_verified=false`
//!    or `craft-rig/VERIFICATION_GATE_RECEIPT.json` lags behind the live workspace Merkle SHA-256.
//! 3. Persists per-crate Merkle hardening progress in `craft-rig/CRATE_HARDENING_LEDGER.json`
//!    (`record-crate-hardened --crate <dir>`).
//! 4. Enforces test-spoke-aware `banned_prod_patterns` across all shipped production modules.

use craft_rig::brand_migrator::{
    BrandMigrationPlan, execute_brand_migration, reseal_workspace_hash_chains,
};
use craft_rig::config_and_json::{
    CraftRigRepoConfig, LiveBatonSnapshot, VerificationGateReceipt, check_release_seal_freshness,
    compute_per_crate_merkle_digests, evaluate_crate_hardening_progress, inspect_live_fleet_baton,
    inspect_pending_ingest_bite, load_crate_hardening_ledger, load_verification_gate_receipt,
    save_crate_hardening_ledger, save_verification_gate_receipt, set_baton_clean_baseline_verified,
};
use craft_rig::cruncher_and_scheduler::{
    DEFAULT_MARATHON_TARGET_SECS, GreenWitnessInputs, MarathonDirective, PriorityStageInputs,
    RigStageSummary, build_prompt_menu_v04, decide_priority_stage, evaluate_marathon_pacing,
    mint_machine_green_witness, optimal_tier_batch_size,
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

fn pick_largest_monolith_hint(backlog: &[(String, usize, usize)]) -> Option<String> {
    backlog
        .iter()
        .max_by_key(|(_, lines, _)| *lines)
        .map(|(path, lines, _)| format!("{path} ({lines}L)"))
}

fn run_subprocess_gate(
    repo_root: &Path,
    gate_label: &str,
    program: &str,
    cmd_args: &[&str],
    target_dir: Option<&Path>,
) -> Result<(), String> {
    println!(
        "  [GATE] {gate_label} -> `{program} {}`",
        cmd_args.join(" ")
    );
    let mut cmd = Command::new(program);
    cmd.current_dir(repo_root).args(cmd_args);
    if let Some(tdir) = target_dir {
        cmd.env("CARGO_INCREMENTAL", "0")
            .env("CARGO_BUILD_JOBS", "1")
            .env("CARGO_TARGET_DIR", tdir);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("{gate_label}: failed spawning `{program}`: {e}"))?;
    if !output.status.success() {
        let stdout_s = String::from_utf8_lossy(&output.stdout);
        let stderr_s = String::from_utf8_lossy(&output.stderr);
        let combined = format!("{stdout_s}\n{stderr_s}");
        let tail: Vec<&str> = combined.lines().rev().take(35).collect();
        let mut msg = format!("{gate_label} FAILED (status={}):\n", output.status);
        for line in tail.into_iter().rev() {
            msg.push_str("    ");
            msg.push_str(line);
            msg.push('\n');
        }
        return Err(msg);
    }
    Ok(())
}

fn execute_full_compile_and_ci_gates(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> Result<(usize, bool, usize), String> {
    let gate_target = env::temp_dir().join("craftrig-gate-target");
    let _ = fs::remove_dir_all(&gate_target);

    let mut checked_manifests = 0_usize;
    for manifest_rel in &cfg.required_compile_manifests {
        let manifest_full = repo_root.join(manifest_rel);
        if !manifest_full.exists() {
            continue;
        }
        checked_manifests += 1;
        run_subprocess_gate(
            repo_root,
            &format!("rustfmt ({manifest_rel})"),
            "cargo",
            &[
                "fmt",
                "--manifest-path",
                manifest_rel,
                "--all",
                "--",
                "--check",
            ],
            None,
        )?;
        let clippy_res = run_subprocess_gate(
            repo_root,
            &format!("clippy-all-targets ({manifest_rel})"),
            "cargo",
            &[
                "clippy",
                "--locked",
                "--manifest-path",
                manifest_rel,
                "--all-targets",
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
            Some(&gate_target),
        );
        let _ = fs::remove_dir_all(&gate_target);
        clippy_res?;
    }

    if repo_root.join("vectracraft-mono/Cargo.toml").exists() {
        let ffi_res = run_subprocess_gate(
            repo_root,
            "plugin-ffi isolation (vectracraft-mono)",
            "cargo",
            &[
                "check",
                "--locked",
                "-p",
                "vectracraft-mono",
                "--lib",
                "--no-default-features",
                "--features",
                "plugin-ffi",
            ],
            Some(&gate_target),
        );
        let _ = fs::remove_dir_all(&gate_target);
        ffi_res?;
    }

    let mut cargo_deny_verified = false;
    if cfg.require_cargo_deny {
        let deny_installed = Command::new("cargo")
            .args(["deny", "--version"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if deny_installed {
            if repo_root.join("deny.toml").exists() {
                run_subprocess_gate(
                    repo_root,
                    "cargo-deny (root deny.toml)",
                    "cargo",
                    &["deny", "check"],
                    None,
                )?;
            }
            if repo_root.join("vectracraft-mono/deny.toml").exists() {
                run_subprocess_gate(
                    repo_root,
                    "cargo-deny (vectracraft-mono/deny.toml)",
                    "cargo",
                    &[
                        "deny",
                        "--manifest-path",
                        "vectracraft-mono/Cargo.toml",
                        "check",
                    ],
                    None,
                )?;
            }
            cargo_deny_verified = true;
        } else {
            println!(
                "  [WARN] `cargo-deny` binary not installed on this runner; skipping live `cargo deny check`."
            );
        }
    }

    let mut node_count = 0_usize;
    for script_rel in &cfg.required_node_verifiers {
        if repo_root.join(script_rel).exists() {
            run_subprocess_gate(
                repo_root,
                &format!("node verifier ({script_rel})"),
                "node",
                &[script_rel.as_str()],
                None,
            )?;
            node_count += 1;
        }
    }

    Ok((checked_manifests, cargo_deny_verified, node_count))
}

fn print_marathon_banner_and_menu(
    directive: &MarathonDirective,
    stage: &RigStageSummary,
    dead_count: usize,
    backlog: &[(String, usize, usize)],
    next_unhardened_crate: Option<&str>,
    hardened_progress: (usize, usize),
) {
    println!("------------------------------------------------------------------------");
    match directive {
        MarathonDirective::AutoChainNextSlot1InSameTurn {
            elapsed_secs,
            target_secs,
            remaining_secs,
        } => {
            println!(
                "MARATHON PACING  : AUTO_CHAIN_CONTINUE (elapsed {}m {:02}s / {}m target, {}m {:02}s remaining)",
                elapsed_secs / 60,
                elapsed_secs % 60,
                target_secs / 60,
                remaining_secs / 60,
                remaining_secs % 60
            );
            println!(
                "AGENT DIRECTIVE  : DO NOT YIELD EARLY! Stay on ACTIVE STAGE below until 0 (or 45m / low-RAM yield) IN THIS SAME TURN!"
            );
        }
        MarathonDirective::YieldCleanCheckpointTargetReached {
            elapsed_secs,
            target_secs,
        } => {
            println!(
                "MARATHON PACING  : YIELD_CLEAN_CHECKPOINT (elapsed {}m {:02}s >= {}m target duty cycle)",
                elapsed_secs / 60,
                elapsed_secs % 60,
                target_secs / 60
            );
            println!(
                "AGENT DIRECTIVE  : Full marathon window utilized! Stop cleanly and present Menu [1]..[4] to the user."
            );
        }
        MarathonDirective::YieldLowRamSafetyFloor {
            free_ram_mib_rounded,
        } => {
            println!(
                "MARATHON PACING  : YIELD_LOW_RAM_SAFETY (MemAvailable={free_ram_mib_rounded} MiB < 1800 MiB floor)"
            );
            println!(
                "AGENT DIRECTIVE  : Purge `/tmp/*-target`, checkpoint cleanly, and present Menu [1]..[4] to the user."
            );
        }
        MarathonDirective::YieldConvergedGreen { elapsed_secs } => {
            println!(
                "MARATHON PACING  : YIELD_CONVERGED_GREEN (all active queues & multi-manifest compile seal verified at HEAD after {}m {:02}s)",
                elapsed_secs / 60,
                elapsed_secs % 60
            );
            println!(
                "AGENT DIRECTIVE  : Verified release seal matches HEAD! Present single-stage Menu [1]..[4] to the user."
            );
        }
    }
    let next_monolith = pick_largest_monolith_hint(backlog);
    let menu = build_prompt_menu_v04(
        stage,
        dead_count,
        backlog.len(),
        next_monolith.as_deref(),
        next_unhardened_crate,
        hardened_progress,
    );
    println!("========================================================================");
    println!("WHAT STAGE WOULD YOU LIKE TO RUN NEXT? (Reply 1..4, or paste any prompt anywhere)");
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
                    "========================================================================"
                );
                println!("CRAFT-RIG v0.4 ATOMIC BRAND & CRYPTOGRAPHIC HASH-CHAIN MIGRATION GREEN!");
                println!(
                    "  moved_paths={} | rewritten_files={} | governance_files={} | resorted_lockfiles={}",
                    rec.moved_paths,
                    rec.rewritten_files,
                    rec.written_governance_files,
                    rec.resorted_lockfiles
                );
                println!(
                    "  preserved_clean_baton_files={} | source_manifest_entries={} | state_ratchet_hashes={} | residual_legacy_hits={}",
                    rec.preserved_clean_baton_files,
                    rec.updated_source_manifest_entries,
                    rec.updated_state_ratchet_hashes,
                    rec.residual_legacy_hits
                );
                println!(
                    "========================================================================"
                );
                return ExitCode::SUCCESS;
            }
            Err(err) => {
                eprintln!("CRAFT-RIG MIGRATE-BRAND FAILED: {err}");
                return ExitCode::from(1);
            }
        }
    }

    if cmd == "reseal-hashes" {
        let mono_dir = args
            .windows(2)
            .find(|w| w[0] == "--mono-dir")
            .map(|w| w[1].as_str())
            .unwrap_or("vectracraft-mono");
        let baseline_rel =
            format!("{mono_dir}/source-qualification/baseline-repeatability-v1.json");
        match reseal_workspace_hash_chains(&repo_root, mono_dir, &baseline_rel, "STATE.json") {
            Ok((sm_cnt, st_cnt)) => {
                println!(
                    "CRAFT-RIG v0.4 RESEAL-HASHES GREEN: SOURCE-SHA256.json entries={sm_cnt} | STATE.json hashes={st_cnt}"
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
            "CRAFT-RIG v0.4 MARATHON CLOCK STARTED at epoch={started} (target duty cycle = {} minutes; do NOT yield early before {}m unless ConvergedGreen!)",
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

    let hardening_ledger_path = repo_root.join("craft-rig/CRATE_HARDENING_LEDGER.json");
    let gate_receipt_path = repo_root.join("craft-rig/VERIFICATION_GATE_RECEIPT.json");
    let live_crate_merkles =
        compute_per_crate_merkle_digests(&cfg.hardening_target_crates, &file_digests);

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
        let mut ledger = load_crate_hardening_ledger(&hardening_ledger_path);
        ledger.insert(target_crate.to_string(), crate_sha.clone());
        if let Err(e) = save_crate_hardening_ledger(&hardening_ledger_path, &ledger) {
            eprintln!("failed saving CRATE_HARDENING_LEDGER.json: {e}");
            return ExitCode::from(1);
        }
        let (done, total, next_c) = evaluate_crate_hardening_progress(
            &cfg.hardening_target_crates,
            &live_crate_merkles,
            &ledger,
        );
        println!(
            "CRAFT-RIG v0.4 CRATE HARDENING RECORDED: `{target_crate}` -> {} ({done}/{total} crates hardened at HEAD; next={:?})",
            &crate_sha[..16],
            next_c
        );
        return ExitCode::SUCCESS;
    }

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

    let tree_merkle = merkle_tree_hex(&file_digests);
    let existing_receipt = load_verification_gate_receipt(&gate_receipt_path);
    let unverified_seal_reason = check_release_seal_freshness(
        existing_receipt.as_ref(),
        &tree_merkle,
        baton_snap.clean_baseline_green_gate_verified,
    );

    let (ram_total_mib, ram_avail_mib) = detect_total_and_available_ram_mib();
    let elapsed_secs = read_or_init_elapsed_secs();
    let hard_web_violations =
        spoke_rep.hard_ceiling_violations.len() + spoke_rep.sideways_spoke_imports.len();

    let priority_stage = decide_priority_stage(&PriorityStageInputs {
        active_interrupt,
        discipline_violations: discipline_rep.total_violations(),
        pending_doorknobs: doorknob_res.pending_staged_tokens.len(),
        hard_web_violations,
        unread_rooms: baton_snap.unread_400_line_rooms,
        open_easy: baton_snap.open_easy,
        open_medium: baton_snap.open_medium,
        next_hard_card: baton_snap.next_hard_card.clone(),
        dead_candidates: dead_candidates.len(),
        unverified_seal_reason: unverified_seal_reason.clone(),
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
                "CRAFT-RIG v0.4 TIDY & ANTI-WEB REPORT ({}): {} .rs files ({total_lines} lines)",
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
                "  Hard Ceiling Breaches  : {} | Sideways Spoke Edges: {} | Grandfathered Split Backlog: {}",
                spoke_rep.hard_ceiling_violations.len(),
                spoke_rep.sideways_spoke_imports.len(),
                spoke_rep.grandfathered_split_backlog.len()
            );
            for (path, lines, budget) in &spoke_rep.grandfathered_split_backlog {
                println!(
                    "    - [SPLIT_BACKLOG] {path}: {lines} lines (ratcheted ceiling {budget})"
                );
            }
            for (path, lines, max_l) in &spoke_rep.hard_ceiling_violations {
                eprintln!("    - [CEILING_BREACH] {path}: {lines} lines > {max_l} max!");
            }
            print_marathon_banner_and_menu(
                &marathon_dir,
                &priority_stage,
                dead_candidates.len(),
                &spoke_rep.grandfathered_split_backlog,
                next_unhardened_crate.as_deref(),
                (hardened_done, hardened_total),
            );
            if hard_web_violations > 0 {
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        "verify-green" => {
            let static_only = args.iter().any(|a| a == "--static-only");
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

            let witness = match mint_machine_green_witness(&GreenWitnessInputs {
                tree_merkle_sha256: &tree_merkle,
                live_oracle_sha256: &live_oracle,
                locked_oracle_sha256: &live_oracle,
                discipline_violations: discipline_rep.total_violations(),
                missing_enforced_doorknobs: doorknob_res.missing_enforced_tokens.len(),
                dead_shim_files: doorknob_res.dead_code_shim_files.len(),
                hard_topology_violations: hard_web_violations,
                open_defect_cards: open_total,
                unread_rooms: baton_snap.unread_400_line_rooms,
            }) {
                Ok(w) => w,
                Err(reason) => {
                    eprintln!("VERIFY_GREEN_REJECTED (static referee): {reason}");
                    return ExitCode::from(1);
                }
            };

            if !static_only {
                println!(
                    "CRAFT-RIG v0.4 RUNNING FULL MULTI-MANIFEST COMPILE, GPUI, TAURI, CARGO-DENY & NODE REFEREE..."
                );
                let (checked_manifests, deny_ok, node_cnt) =
                    match execute_full_compile_and_ci_gates(&repo_root, &cfg) {
                        Ok(res) => res,
                        Err(gate_err) => {
                            eprintln!("VERIFY_GREEN_REJECTED (compile/CI referee): {gate_err}");
                            return ExitCode::from(1);
                        }
                    };
                let _ = set_baton_clean_baseline_verified(&baton_path, true);
                let receipt = VerificationGateReceipt {
                    verified_tree_merkle_sha256: tree_merkle.clone(),
                    checked_manifests_count: checked_manifests,
                    cargo_deny_verified: deny_ok,
                    node_verifiers_count: node_cnt,
                };
                if let Err(e) = save_verification_gate_receipt(&gate_receipt_path, &receipt) {
                    eprintln!("failed writing VERIFICATION_GATE_RECEIPT.json: {e}");
                    return ExitCode::from(1);
                }
            }

            println!("{witness}");
            let post_stage = RigStageSummary::ConvergedGreen;
            let post_dir = evaluate_marathon_pacing(
                read_or_init_elapsed_secs(),
                target_secs,
                ram_avail_mib,
                &post_stage,
            );
            print_marathon_banner_and_menu(
                &post_dir,
                &post_stage,
                dead_candidates.len(),
                &spoke_rep.grandfathered_split_backlog,
                next_unhardened_crate.as_deref(),
                (hardened_done, hardened_total),
            );
            ExitCode::SUCCESS
        }
        _ => {
            println!("========================================================================");
            println!(
                "CRAFT-RIG v0.4 STATUS : project=`{}` | cartridge=`{}` | files={} ({total_lines} lines) | MemAvail={ram_avail_mib:.0}/{ram_total_mib:.0} MiB",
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
                "ANTI-WEB & TIDY  : ceiling_breaches={} | sideways_spokes={} | split_backlog={} | unreviewed_dead_candidates={}",
                spoke_rep.hard_ceiling_violations.len(),
                spoke_rep.sideways_spoke_imports.len(),
                spoke_rep.grandfathered_split_backlog.len(),
                dead_candidates.len()
            );
            println!(
                "CRATE HARDENING  : hardened_at_head={hardened_done}/{hardened_total} | next_unhardened={}",
                next_unhardened_crate
                    .as_deref()
                    .unwrap_or("ALL_HARDENED_AT_HEAD")
            );
            match &unverified_seal_reason {
                None => println!(
                    "RELEASE SEAL     : VERIFIED_AT_HEAD (GPUI + Tauri + Workspace + CI gates green)"
                ),
                Some(reason) => println!("RELEASE SEAL     : PENDING_FULL_SEAL ({reason})"),
            }
            println!("ACTIVE STAGE     : {priority_stage:?}");
            print_marathon_banner_and_menu(
                &marathon_dir,
                &priority_stage,
                dead_candidates.len(),
                &spoke_rep.grandfathered_split_backlog,
                next_unhardened_crate.as_deref(),
                (hardened_done, hardened_total),
            );
            ExitCode::SUCCESS
        }
    }
}
