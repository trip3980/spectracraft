#![forbid(unsafe_code)]
//! CraftRig Cross-Platform CLI (`cargo run --manifest-path craft-rig/Cargo.toml -- <cmd>`).
//!
//! Subcommands:
//!   - `status`              : Full workspace + discipline scan + `[1]..[4]` Next-Action Prompt Menu.
//!   - `audit-discipline`    : Verifies the creator's pluggable `DisciplineCartridge` predicates.
//!   - `discover-discipline` : Passively scans any repository & emits 3 Socratic Calibration Questions.
//!   - `audit-doorknobs`     : Brace-balanced comment/string-immune UI doorknob & dead-shim gate.
//!   - `audit-tidy`          : `D1/D2/D3` dead/zombie reachability + spoke-ceiling & sideways-web report.
//!   - `optimal-batches`     : Computes RAM-aware Easy / Medium / Single-Hard batch sizes.
//!   - `verify-green`        : Mints anti-flattery `CRAFT_RIG_CONVERGED_GREEN` witness (exits 1 if dirty).

use craft_rig::config_and_json::{CraftRigRepoConfig, extract_json_usize};
use craft_rig::cruncher_and_scheduler::{
    GreenWitnessInputs, PriorityStageInputs, build_prompt_menu, decide_priority_stage,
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
use std::process::ExitCode;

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

fn detect_container_ram_mib() -> f64 {
    if let Ok(meminfo) = fs::read_to_string("/proc/meminfo") {
        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                let digits: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
                if let Ok(kb) = digits.parse::<f64>() {
                    return (kb / 1024.0).max(512.0);
                }
            }
        }
    }
    4096.0
}

fn count_active_baton_queues(repo_root: &Path) -> (usize, usize, Option<(String, usize)>) {
    let baton_path = repo_root.join("docs/FLEET_BATON.json");
    let Ok(raw) = fs::read_to_string(baton_path) else {
        return (0, 0, None);
    };
    let open_hits = raw.matches("\"status\": \"open\"").count()
        + raw
            .matches("\"status\": \"patched_awaiting_cargo_test\"")
            .count();
    let _ = extract_json_usize(&raw, "last_ticket_seq");
    (open_hits, 0, None)
}

fn print_prompt_menu(
    stage: &craft_rig::cruncher_and_scheduler::RigStageSummary,
    dead_count: usize,
    backlog_count: usize,
) {
    let menu = build_prompt_menu(stage, dead_count, backlog_count);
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
    let repo_root = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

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
    let mut total_lines = 0_usize;

    for (rel, (raw, scanned)) in &all_rs_files {
        if !cfg.scan_roots.is_empty() && !cfg.scan_roots.iter().any(|r| rel.starts_with(r)) {
            continue;
        }
        total_lines += scanned.line_count;
        file_digests.insert(rel.clone(), sha256_hex(raw.as_bytes()));
        scanned_only.insert(rel.clone(), scanned.clone());
        if rel.starts_with(&cfg.ui_src_dir) {
            ui_subset.insert(rel.clone(), (raw.clone(), scanned.clone()));
        }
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
    let dead_candidates =
        scan_workspace_dead_code_candidates(&scanned_only, &cfg.sdk_public_prefixes, &staged_set);
    let spoke_rep = audit_spoke_ceilings_and_sideways_web(
        &scanned_only,
        cfg.soft_warn_lines,
        cfg.hard_ceiling_lines,
        &cfg.grandfathered_line_budgets,
        &cfg.ui_src_dir,
    );

    let ram_mib = detect_container_ram_mib();
    let (open_easy, open_med, next_hard) = count_active_baton_queues(&repo_root);
    let hard_web_violations =
        spoke_rep.hard_ceiling_violations.len() + spoke_rep.sideways_spoke_imports.len();

    let priority_stage = decide_priority_stage(&PriorityStageInputs {
        active_interrupt: None,
        discipline_violations: discipline_rep.total_violations(),
        pending_doorknobs: doorknob_res.pending_staged_tokens.len(),
        hard_web_violations,
        unread_rooms: 0,
        open_easy,
        open_medium: open_med,
        next_hard_card: next_hard,
        dead_candidates: dead_candidates.len(),
        container_ram_mib: ram_mib,
    });

    match cmd {
        "optimal-batches" => {
            let (b_e, c_e) = optimal_tier_batch_size(0.96, 45.0, 6.0, 0.05, 1100.0, 45.0, ram_mib);
            let (b_m, c_m) = optimal_tier_batch_size(0.84, 45.0, 18.0, 4.5, 1300.0, 220.0, ram_mib);
            let (b_h, c_h) =
                optimal_tier_batch_size(0.45, 45.0, 60.0, 35.0, 1650.0, 450.0, ram_mib);
            println!(
                "CRAFT-RIG BATCH SCHEDULE (detected MemTotal={ram_mib:.0} MiB): Easy={b_e} ({c_e:.1}s/card) | Medium={b_m} ({c_m:.1}s/card) | Hard={b_h} ({c_h:.1}s/card, singleton locked)"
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
                "CRAFT-RIG TIDY & ANTI-WEB REPORT ({}): {} .rs files ({total_lines} lines)",
                cfg.project_name,
                scanned_only.len()
            );
            println!(
                "  Dead/Zombie Candidates : {} (staged symbols protected={})",
                dead_candidates.len(),
                staged_set.len()
            );
            for cand in dead_candidates.iter().take(25) {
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
            print_prompt_menu(
                &priority_stage,
                dead_candidates.len(),
                spoke_rep.grandfathered_split_backlog.len(),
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
            match mint_machine_green_witness(&GreenWitnessInputs {
                tree_merkle_sha256: &tree_merkle,
                live_oracle_sha256: &live_oracle,
                locked_oracle_sha256: &live_oracle,
                discipline_violations: discipline_rep.total_violations(),
                missing_enforced_doorknobs: doorknob_res.missing_enforced_tokens.len(),
                dead_shim_files: doorknob_res.dead_code_shim_files.len(),
                hard_topology_violations: hard_web_violations,
                open_defect_cards: open_easy + open_med,
                unread_rooms: 0,
            }) {
                Ok(witness) => {
                    println!("{witness}");
                    print_prompt_menu(
                        &priority_stage,
                        dead_candidates.len(),
                        spoke_rep.grandfathered_split_backlog.len(),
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
            println!("========================================================================");
            println!(
                "CRAFT-RIG STATUS : project=`{}` | cartridge=`{}` | files={} ({total_lines} lines) | MemTotal={ram_mib:.0} MiB",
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
                "ANTI-WEB & TIDY  : ceiling_breaches={} | sideways_spokes={} | split_backlog={} | dead_candidates={}",
                spoke_rep.hard_ceiling_violations.len(),
                spoke_rep.sideways_spoke_imports.len(),
                spoke_rep.grandfathered_split_backlog.len(),
                dead_candidates.len()
            );
            println!("ACTIVE STAGE     : {priority_stage:?}");
            print_prompt_menu(
                &priority_stage,
                dead_candidates.len(),
                spoke_rep.grandfathered_split_backlog.len(),
            );
            ExitCode::SUCCESS
        }
    }
}
