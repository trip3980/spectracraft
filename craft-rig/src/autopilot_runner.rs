#![forbid(unsafe_code)]
//! Unattended Slice Dispatcher, Atomic Rollback Guard & Compiler/Verifier Gate Loop (`v0.9`).

use crate::autopilot_gearbox::{
    ApiCallOutcome, AutopilotBudgetLedger, DEFAULT_DAILY_BUDGET_USD_MICROS,
    DEFAULT_MAX_SHIFT_MINUTES, DEFAULT_MAX_SLICES_PER_SHIFT, MAX_ATTEMPTS_PER_SLICE,
    call_gemini_generate_content, choose_model_for_attempt, discover_or_resolve_model_ladder,
    extract_fenced_rust_files, is_permitted_autopilot_write_path, now_unix_secs,
    utc_ymd_from_unix_secs,
};
use crate::brand_migrator::reseal_workspace_hash_chains;
use crate::config_and_json::{CraftRigRepoConfig, extract_json_string, inspect_live_fleet_baton};
use crate::container_diet::{host_has_native_alsa_dev, manifest_has_optional_os_audio_clutch};
use crate::master_completion_ledger::load_recently_peeled_rotation;
use crate::sha256::sha256_hex;
use crate::shopkeeper_and_clipboard::{
    SingleChunkPeelAssignment, plan_shopkeeper_upkeep_shift_v09,
};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AutopilotWorkUnit {
    BatonTicket {
        card_id: String,
        target_file: String,
        summary: String,
    },
    ShopkeeperSpokePeel {
        peel: SingleChunkPeelAssignment,
        tracked_in_budgets: bool,
    },
}

#[derive(Clone, Debug)]
pub struct AutopilotShiftOptions {
    pub max_shift_minutes: u64,
    pub daily_cap_usd_micros: u64,
    pub max_slices: usize,
    pub model_ladder_override: String,
    pub dry_run: bool,
}

impl Default for AutopilotShiftOptions {
    fn default() -> Self {
        Self {
            max_shift_minutes: DEFAULT_MAX_SHIFT_MINUTES,
            daily_cap_usd_micros: DEFAULT_DAILY_BUDGET_USD_MICROS,
            max_slices: DEFAULT_MAX_SLICES_PER_SHIFT,
            model_ladder_override: "auto".to_string(),
            dry_run: false,
        }
    }
}

/// Snapshot & rollback guard ensuring failed candidate edits leave zero trace on disk.
pub struct AtomicSliceRollbackGuard {
    repo_root: PathBuf,
    original_files: BTreeMap<String, Vec<u8>>,
    created_files: Vec<String>,
    committed: bool,
}

impl AtomicSliceRollbackGuard {
    pub fn new(repo_root: &Path) -> Self {
        Self {
            repo_root: repo_root.to_path_buf(),
            original_files: BTreeMap::new(),
            created_files: Vec::new(),
            committed: false,
        }
    }

    pub fn stage_file_write(&mut self, rel_path: &str, content: &[u8]) -> Result<(), String> {
        let full = self.repo_root.join(rel_path);
        if full.exists() {
            if !self.original_files.contains_key(rel_path) {
                let prev = fs::read(&full).map_err(|e| e.to_string())?;
                self.original_files.insert(rel_path.to_string(), prev);
            }
        } else if !self.created_files.contains(&rel_path.to_string()) {
            self.created_files.push(rel_path.to_string());
        }
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&full, content).map_err(|e| e.to_string())
    }

    pub fn rollback_now(&mut self) {
        for (rel, bytes) in &self.original_files {
            let _ = fs::write(self.repo_root.join(rel), bytes);
        }
        for rel in self.created_files.drain(..) {
            let _ = fs::remove_file(self.repo_root.join(rel));
        }
    }

    pub fn commit(mut self) {
        self.committed = true;
    }
}

impl Drop for AtomicSliceRollbackGuard {
    fn drop(&mut self) {
        if !self.committed {
            self.rollback_now();
        }
    }
}

fn find_first_open_baton_ticket(
    baton_raw: &str,
    existing_rs_files: &BTreeMap<String, usize>,
) -> Option<AutopilotWorkUnit> {
    for queue_key in [
        "tier1_peon_queue",
        "tier2_structural_queue",
        "tier3_kingpin_queue",
    ] {
        let Some(q_pos) = baton_raw.find(queue_key) else {
            continue;
        };
        let tail = &baton_raw[q_pos..];
        let Some(arr_open) = tail.find('[') else {
            continue;
        };
        let arr_slice = &tail[arr_open..];
        let mut depth = 0_i32;
        let mut obj_start: Option<usize> = None;
        for (i, b) in arr_slice.bytes().enumerate() {
            match b {
                b'[' if obj_start.is_none() => depth += 1,
                b']' if obj_start.is_none() => {
                    depth -= 1;
                    if depth <= 0 {
                        break;
                    }
                }
                b'{' => {
                    if obj_start.is_none() {
                        obj_start = Some(i);
                    }
                    depth += 1;
                }
                b'}' => {
                    depth -= 1;
                    if depth == 1
                        && let Some(st) = obj_start.take()
                    {
                        let card_obj = &arr_slice[st..=i];
                        let status = extract_json_string(card_obj, "status").unwrap_or_default();
                        let upper = status.to_ascii_uppercase();
                        let is_open = upper.starts_with("OPEN")
                            || upper.starts_with("PENDING")
                            || upper.starts_with("IN_PROGRESS")
                            || upper.starts_with("ASSIGNED");
                        if !is_open {
                            continue;
                        }
                        let card_id = extract_json_string(card_obj, "id")
                            .or_else(|| extract_json_string(card_obj, "card_id"))
                            .unwrap_or_else(|| "CARD".to_string());
                        let target_file = extract_json_string(card_obj, "file")
                            .or_else(|| extract_json_string(card_obj, "target_file"))
                            .unwrap_or_default();
                        let summary = extract_json_string(card_obj, "summary")
                            .or_else(|| extract_json_string(card_obj, "title"))
                            .unwrap_or_else(|| "Resolve open ticket cleanly".to_string());
                        if target_file.ends_with(".rs")
                            && existing_rs_files.contains_key(&target_file)
                            && !target_file.starts_with("craft-rig/")
                        {
                            return Some(AutopilotWorkUnit::BatonTicket {
                                card_id,
                                target_file,
                                summary,
                            });
                        }
                    }
                }
                _ => {}
            }
        }
    }
    None
}

fn collect_repo_rs_lines_and_digests(
    repo_root: &Path,
    scan_roots: &[String],
) -> (BTreeMap<String, usize>, BTreeMap<String, (String, usize)>) {
    let mut lines_map = BTreeMap::new();
    let mut digest_map = BTreeMap::new();
    for sr in scan_roots {
        let base = repo_root.join(sr);
        if base.exists() {
            walk_rs_dir(repo_root, &base, &mut lines_map, &mut digest_map);
        }
    }
    (lines_map, digest_map)
}

fn walk_rs_dir(
    repo_root: &Path,
    dir: &Path,
    lines_map: &mut BTreeMap<String, usize>,
    digest_map: &mut BTreeMap<String, (String, usize)>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if p.is_dir() {
            if matches!(name, "target" | ".git" | "node_modules") {
                continue;
            }
            walk_rs_dir(repo_root, &p, lines_map, digest_map);
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs")
            && let Ok(raw) = fs::read_to_string(&p)
            && let Ok(rel_p) = p.strip_prefix(repo_root)
        {
            let rel = rel_p.to_string_lossy().replace('\\', "/");
            let lc = raw.lines().count();
            let sha = sha256_hex(raw.as_bytes());
            lines_map.insert(rel.clone(), lc);
            digest_map.insert(rel, (sha, lc));
        }
    }
}

pub fn select_next_autopilot_work_unit(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> Option<AutopilotWorkUnit> {
    let (lines_map, digest_map) = collect_repo_rs_lines_and_digests(repo_root, &cfg.scan_roots);
    let baton_raw = fs::read_to_string(repo_root.join("docs/FLEET_BATON.json")).unwrap_or_default();
    if let Some(ticket) = find_first_open_baton_ticket(&baton_raw, &lines_map) {
        return Some(ticket);
    }
    let baton_snap = inspect_live_fleet_baton(&baton_raw, &digest_map);
    let mut gf_backlog: Vec<(String, usize, usize)> = Vec::new();
    for (rel_p, budget) in &cfg.grandfathered_line_budgets {
        if let Some(&lc) = lines_map.get(rel_p)
            && lc > cfg.soft_warn_lines
        {
            gf_backlog.push((rel_p.clone(), lc, *budget));
        }
    }
    gf_backlog.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let recently_peeled = load_recently_peeled_rotation(repo_root);
    let open_hard = baton_snap.next_hard_card.as_ref().map_or(0, |(_, c)| *c);
    let plan = plan_shopkeeper_upkeep_shift_v09(
        &gf_backlog,
        &lines_map,
        cfg.soft_warn_lines,
        baton_snap.open_easy,
        baton_snap.open_medium,
        open_hard,
        0,
        &recently_peeled,
    );
    plan.single_chunk_peel.map(|peel| {
        let tracked_in_budgets = cfg
            .grandfathered_line_budgets
            .contains_key(&peel.target_file);
        AutopilotWorkUnit::ShopkeeperSpokePeel {
            peel,
            tracked_in_budgets,
        }
    })
}

fn build_slice_prompt(
    unit: &AutopilotWorkUnit,
    target_source: &str,
    prior_compiler_error: Option<&str>,
    soft_warn_lines: usize,
) -> String {
    let mut p = String::with_capacity(target_source.len() + 4096);
    p.push_str("You are an automated pure-Rust refactoring worker operating under strict compiler and test gates.\n");
    p.push_str("MANDATORY RULES:\n");
    p.push_str("1. Keep `#![forbid(unsafe_code)]` (or zero `unsafe` blocks), zero production `.unwrap()` or `.expect()`, and zero `#[allow(dead_code)]`.\n");
    p.push_str("2. Preserve every public struct, enum, trait, function signature, and existing test assertion.\n");
    p.push_str("3. Emit COMPLETE, UNABRIDGED file contents only (never `...` or omitted lines) using this exact header format for each modified or newly extracted sibling `.rs` file:\n");
    p.push_str("=== FILE: relative/path/to/file.rs ===\n```rust\n<full file source>\n```\n\n");

    match unit {
        AutopilotWorkUnit::BatonTicket {
            card_id,
            target_file,
            summary,
        } => {
            p.push_str(&format!(
                "TASK (FLEET_BATON Ticket `{card_id}` on `{target_file}`):\n{summary}\nKeep `{target_file}` clean and below `{soft_warn_lines}` lines if already below ceiling.\n\n"
            ));
            p.push_str(&format!(
                "CURRENT `{target_file}` ({} lines):\n```rust\n{target_source}\n```\n",
                target_source.lines().count()
            ));
        }
        AutopilotWorkUnit::ShopkeeperSpokePeel { peel, .. } => {
            p.push_str(&format!(
                "TASK (1-Spoke Shopkeeper Peel on `{}` — currently {} lines):\nExtract one cohesive `{}..={}`-line helper submodule into a new sibling `.rs` file in the exact same directory so `{}` drops to `<= {}` lines while keeping 100% identical behavior and passing all tests.\n\n",
                peel.target_file,
                peel.current_lines,
                peel.peel_lines_min,
                peel.peel_lines_max,
                peel.target_file,
                peel.recommended_new_budget_ceiling
            ));
            p.push_str(&format!(
                "CURRENT `{}` ({} lines):\n```rust\n{target_source}\n```\n",
                peel.target_file,
                target_source.lines().count()
            ));
        }
    }
    if let Some(err_diag) = prior_compiler_error {
        p.push_str("\nPREVIOUS ATTEMPT FAILED VERIFICATION — FIX THIS EXACT COMPILER / VERIFIER ERROR:\n```\n");
        let tail_start = err_diag.len().saturating_sub(3500);
        p.push_str(&err_diag[tail_start..]);
        p.push_str("\n```\n");
    }
    p
}

fn owning_manifest_for_target(target_file: &str) -> &'static str {
    if target_file.starts_with("apps/vectracraft-native/") {
        "apps/vectracraft-native/Cargo.toml"
    } else if target_file.starts_with("research/vectracraft-causal-lab/") {
        "research/vectracraft-causal-lab/Cargo.toml"
    } else {
        "Cargo.toml"
    }
}

fn verify_candidate_slice(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    unit: &AutopilotWorkUnit,
) -> Result<(), String> {
    if let AutopilotWorkUnit::ShopkeeperSpokePeel { peel, .. } = unit {
        let new_raw =
            fs::read_to_string(repo_root.join(&peel.target_file)).map_err(|e| e.to_string())?;
        let new_lc = new_raw.lines().count();
        if new_lc > peel.recommended_new_budget_ceiling {
            return Err(format!(
                "`{}` still has {new_lc} lines (must drop to <= {} lines)",
                peel.target_file, peel.recommended_new_budget_ceiling
            ));
        }
    }
    let target_file = match unit {
        AutopilotWorkUnit::BatonTicket { target_file, .. } => target_file.as_str(),
        AutopilotWorkUnit::ShopkeeperSpokePeel { peel, .. } => peel.target_file.as_str(),
    };
    let manifest_rel = owning_manifest_for_target(target_file);
    let needs_alsa_clutch = !host_has_native_alsa_dev()
        && manifest_has_optional_os_audio_clutch(repo_root, manifest_rel);

    let fmt_out = Command::new("cargo")
        .current_dir(repo_root)
        .args(["fmt", "--manifest-path", manifest_rel, "--all"])
        .output()
        .map_err(|e| e.to_string())?;
    if !fmt_out.status.success() {
        return Err(format!(
            "cargo fmt failed:\n{}",
            String::from_utf8_lossy(&fmt_out.stderr)
        ));
    }

    let mut clippy_args: Vec<&str> = vec!["clippy", "--manifest-path", manifest_rel];
    if needs_alsa_clutch {
        clippy_args.push("--no-default-features");
    }
    clippy_args.extend(["--all-targets", "--", "-D", "warnings"]);
    let clippy_out = Command::new("cargo")
        .current_dir(repo_root)
        .env("CARGO_BUILD_JOBS", "1")
        .env("CARGO_PROFILE_DEV_DEBUG", "0")
        .env("CARGO_PROFILE_TEST_DEBUG", "0")
        .args(&clippy_args)
        .output()
        .map_err(|e| e.to_string())?;
    if !clippy_out.status.success() {
        return Err(format!(
            "cargo clippy failed:\n{}",
            String::from_utf8_lossy(&clippy_out.stderr)
        ));
    }

    let mut test_args: Vec<&str> = vec!["test", "--manifest-path", manifest_rel];
    if needs_alsa_clutch {
        test_args.push("--no-default-features");
    }
    test_args.extend(["--", "--test-threads=1"]);
    let test_out = Command::new("cargo")
        .current_dir(repo_root)
        .env("CARGO_BUILD_JOBS", "1")
        .env("CARGO_PROFILE_DEV_DEBUG", "0")
        .env("CARGO_PROFILE_TEST_DEBUG", "0")
        .args(&test_args)
        .output()
        .map_err(|e| e.to_string())?;
    if !test_out.status.success() {
        return Err(format!(
            "cargo test failed:\n{}\n{}",
            String::from_utf8_lossy(&test_out.stdout),
            String::from_utf8_lossy(&test_out.stderr)
        ));
    }

    let _ = reseal_workspace_hash_chains(
        repo_root,
        "vectracraft-mono",
        "vectracraft-mono/source-qualification/baseline-repeatability-v1.json",
        "STATE.json",
    );

    for verifier in &cfg.required_node_verifiers {
        if repo_root.join(verifier).is_file() {
            let v_out = Command::new("node")
                .current_dir(repo_root)
                .arg(verifier)
                .output()
                .map_err(|e| e.to_string())?;
            if !v_out.status.success() {
                return Err(format!(
                    "Node verifier `{verifier}` failed:\n{}\n{}",
                    String::from_utf8_lossy(&v_out.stdout),
                    String::from_utf8_lossy(&v_out.stderr)
                ));
            }
        }
    }
    Ok(())
}

fn mark_baton_card_closed(repo_root: &Path, card_id: &str) {
    let baton_path = repo_root.join("docs/FLEET_BATON.json");
    let Ok(raw) = fs::read_to_string(&baton_path) else {
        return;
    };
    let needle = format!("\"{card_id}\"");
    let Some(pos) = raw.find(&needle) else {
        return;
    };
    let window_end = (pos + 600).min(raw.len());
    let slice = &raw[pos..window_end];
    for open_tok in ["\"OPEN\"", "\"PENDING\"", "\"IN_PROGRESS\"", "\"ASSIGNED\""] {
        if let Some(s_rel) = slice.find(open_tok) {
            let mut updated = raw.clone();
            let abs = pos + s_rel;
            updated.replace_range(abs..abs + open_tok.len(), "\"CLOSED_VERIFIED\"");
            let _ = fs::write(&baton_path, updated.as_bytes());
            return;
        }
    }
}

fn invoke_self_subcommand(repo_root: &Path, sub_args: &[&str]) {
    if let Ok(exe) = env::current_exe() {
        let _ = Command::new(exe)
            .current_dir(repo_root)
            .args(sub_args)
            .status();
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

pub fn run_cli_autopilot_shift(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    cli_args: &[String],
) -> Result<(), String> {
    let opts = parse_autopilot_cli_options(cli_args);
    let started_epoch = now_unix_secs();
    let max_wall_secs = opts.max_shift_minutes * 60;
    let today_ymd = utc_ymd_from_unix_secs(started_epoch);
    let mut budget =
        AutopilotBudgetLedger::load_or_rollover(repo_root, &today_ymd, opts.daily_cap_usd_micros);

    if opts.dry_run {
        let next_unit = select_next_autopilot_work_unit(repo_root, cfg);
        println!(
            "CRAFT-RIG v0.9 AUTOPILOT DRY-RUN READY: utc_date={} | spent_today=${:.4}/${:.2} | next_unit={:?}",
            budget.utc_date_ymd,
            budget.spent_usd_micros_today as f64 / 1_000_000.0,
            budget.daily_cap_usd_micros as f64 / 1_000_000.0,
            next_unit
        );
        return Ok(());
    }

    let api_key = env::var("GEMINI_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            "GEMINI_API_KEY environment variable is empty; add GEMINI_API_KEY under GitHub Settings -> Secrets and variables -> Actions".to_string()
        })?;

    if !budget.has_budget_remaining() {
        println!(
            "CRAFT-RIG v0.9 AUTOPILOT PARKED: daily budget cap reached (${:.2}/${:.2} on {}); resuming on next UTC day.",
            budget.spent_usd_micros_today as f64 / 1_000_000.0,
            budget.daily_cap_usd_micros as f64 / 1_000_000.0,
            budget.utc_date_ymd
        );
        return Ok(());
    }

    let ladder = discover_or_resolve_model_ladder(&api_key, &opts.model_ladder_override);
    println!(
        "CRAFT-RIG v0.9 AUTOPILOT GEARBOX ONLINE: overdrive=`{}` | cruise=`{}` | heavy=`{}` | daily_cap=${:.2}",
        ladder.overdrive_economy,
        ladder.standard_cruise,
        ladder.frontier_heavy,
        budget.daily_cap_usd_micros as f64 / 1_000_000.0
    );

    let mut cooled_down_models: BTreeSet<String> = BTreeSet::new();
    let mut sealed_this_shift = 0_usize;

    for slice_idx in 0..opts.max_slices {
        if now_unix_secs().saturating_sub(started_epoch) + 300 >= max_wall_secs {
            println!(
                "CRAFT-RIG v0.9 AUTOPILOT SHIFT WINDOW COMPLETE (saving final 5m for session report)."
            );
            break;
        }
        if !budget.has_budget_remaining() {
            println!(
                "CRAFT-RIG v0.9 AUTOPILOT DAILY BUDGET CEILING REACHED — parking shift cleanly."
            );
            break;
        }
        let Some(unit) = select_next_autopilot_work_unit(repo_root, cfg) else {
            println!(
                "CRAFT-RIG v0.9 AUTOPILOT CONVERGED: 0 open tickets and 0 >1,200L peels remaining!"
            );
            break;
        };
        let target_file = match &unit {
            AutopilotWorkUnit::BatonTicket { target_file, .. } => target_file.clone(),
            AutopilotWorkUnit::ShopkeeperSpokePeel { peel, .. } => peel.target_file.clone(),
        };
        let Ok(target_source) = fs::read_to_string(repo_root.join(&target_file)) else {
            break;
        };

        println!(
            "  [SLICE {}/{}] Starting automated crunch on `{target_file}` ...",
            slice_idx + 1,
            opts.max_slices
        );
        let mut guard = AtomicSliceRollbackGuard::new(repo_root);
        let mut last_error: Option<String> = None;
        let mut slice_green = false;
        let mut attempt = 1_usize;

        while attempt <= MAX_ATTEMPTS_PER_SLICE {
            if !budget.has_budget_remaining() {
                break;
            }
            let Some(active_model) =
                choose_model_for_attempt(attempt, &ladder, &cooled_down_models)
            else {
                println!(
                    "  [GEARBOX] Every model tier is currently cooling down; parking shift cleanly."
                );
                break;
            };
            guard.rollback_now();
            let prompt = build_slice_prompt(
                &unit,
                &target_source,
                last_error.as_deref(),
                cfg.soft_warn_lines,
            );
            println!(
                "    -> Attempt {attempt}/{MAX_ATTEMPTS_PER_SLICE} using gear `{active_model}`"
            );
            match call_gemini_generate_content(&api_key, &active_model, &prompt) {
                ApiCallOutcome::QuotaOrRateLimited {
                    model_used, detail, ..
                } => {
                    println!(
                        "    -> [GEARSHIFT] `{model_used}` hit quota/rate cap ({detail}); shifting sideways."
                    );
                    cooled_down_models.insert(model_used);
                    continue;
                }
                ApiCallOutcome::HardError {
                    model_used, detail, ..
                } => {
                    last_error = Some(format!("API error from {model_used}: {detail}"));
                    attempt += 1;
                }
                ApiCallOutcome::Success {
                    model_used,
                    text,
                    usage,
                } => {
                    budget.record_call_spend(&model_used, usage, &ladder);
                    let _ = budget.save(repo_root);
                    let extracted = extract_fenced_rust_files(&text);
                    if extracted.is_empty()
                        || extracted.len() > 2
                        || !extracted.iter().any(|(p, _)| p == &target_file)
                    {
                        last_error = Some(
                            "Response must emit 1..=2 complete `=== FILE: ... ===` Rust blocks including the target file.".to_string(),
                        );
                        attempt += 1;
                        continue;
                    }
                    if let Some((bad_path, _)) = extracted
                        .iter()
                        .find(|(p, _)| !is_permitted_autopilot_write_path(&target_file, p))
                    {
                        last_error = Some(format!(
                            "Disallowed write path `{bad_path}` outside target directory."
                        ));
                        attempt += 1;
                        continue;
                    }
                    let mut write_ok = true;
                    for (rel_p, code) in &extracted {
                        if let Err(e) = guard.stage_file_write(rel_p, code.as_bytes()) {
                            last_error = Some(e);
                            write_ok = false;
                            break;
                        }
                    }
                    if !write_ok {
                        attempt += 1;
                        continue;
                    }
                    match verify_candidate_slice(repo_root, cfg, &unit) {
                        Ok(()) => {
                            slice_green = true;
                            break;
                        }
                        Err(diag) => {
                            println!("    -> [GATE REJECTED] Escalating diagnostic to next gear.");
                            last_error = Some(diag);
                            attempt += 1;
                        }
                    }
                }
            }
        }

        if slice_green {
            guard.commit();
            match &unit {
                AutopilotWorkUnit::BatonTicket { card_id, .. } => {
                    mark_baton_card_closed(repo_root, card_id);
                }
                AutopilotWorkUnit::ShopkeeperSpokePeel { peel, .. } => {
                    invoke_self_subcommand(
                        repo_root,
                        &["ratchet-budget", "--file", &peel.target_file],
                    );
                }
            }
            budget.slices_sealed_today = budget.slices_sealed_today.saturating_add(1);
            let _ = budget.save(repo_root);
            sealed_this_shift += 1;
            println!("  [SLICE GREEN] `{target_file}` verified & sealed!");
        } else {
            guard.rollback_now();
            let _ = reseal_workspace_hash_chains(
                repo_root,
                "vectracraft-mono",
                "vectracraft-mono/source-qualification/baseline-repeatability-v1.json",
                "STATE.json",
            );
            invoke_self_subcommand(repo_root, &["ratchet-budget", "--file", &target_file]);
            println!(
                "  [SLICE ROLLED BACK] `{target_file}` restored byte-for-byte after failed attempts; rotated queue."
            );
        }
    }

    invoke_self_subcommand(repo_root, &["session-report"]);
    invoke_self_subcommand(repo_root, &["sync-scoreboard"]);
    println!(
        "CRAFT-RIG v0.9 AUTOPILOT SHIFT FINISHED: sealed_slices={sealed_this_shift} | spent_today=${:.4}/${:.2}",
        budget.spent_usd_micros_today as f64 / 1_000_000.0,
        budget.daily_cap_usd_micros as f64 / 1_000_000.0
    );
    Ok(())
}
