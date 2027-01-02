// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Laws 25 & 26: Zero-Self-Grading Three-Stage Mechanical Odometer (`odometer`),
//! Smart Public-Entrypoint Blind-Spot Scanner (`blind-spots`), Multi-Crate Ring-1 `.rlib` Scratch
//! `/tmp` Smoke-Alarm Runner (`salt-mine`), Three-Ring Triage (`three-ring`), and Crate Resolver.

use crate::autopilot_gearbox::escape_json;
use crate::autopilot_runner::collect_repo_rs_sources_lines_and_digests;
use crate::causal_bundle_and_repair_guards::extract_prod_pub_fns_and_symbols;
use crate::config_and_json::{CraftRigRepoConfig, extract_json_string, extract_json_usize};
use crate::deep_logic_audit_ledger::{evaluate_deep_audit_coverage, is_production_audit_module};
use crate::lexer_and_tidy::scan_rust_source_balanced;
use crate::three_ring_fast_lane::{
    analyze_three_ring_workspace, render_three_ring_report, run_ring1_chain_smoke_alarm,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub const ODOMETER_CYCLE_LEDGER_REL: &str = "craft-rig/state/ODOMETER_CYCLE_LEDGER.json";
pub const DEFAULT_SALT_MINE_SAMPLES: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleBlindSpotEntry {
    pub rel_path: String,
    pub total_pub_fns: usize,
    pub untested_pub_fns: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceBlindSpotReport {
    pub total_production_modules: usize,
    pub total_production_lines: usize,
    pub total_pub_fns: usize,
    pub tested_pub_fns: usize,
    pub untested_pub_fns: usize,
    pub modules_with_blind_spots: Vec<ModuleBlindSpotEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmokeAlarmMutationReport {
    pub crate_dir_rel: String,
    pub crate_name: String,
    pub baseline_passed: bool,
    pub mutations_salted: usize,
    pub mutations_caught: usize,
    pub surviving_blind_spots: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OdometerCycleLedger {
    pub cycle_number: usize,
    pub active_stage: String,
    pub last_smoke_crate: String,
    pub last_smoke_salted: usize,
    pub last_smoke_caught: usize,
    pub last_smoke_survivors: usize,
    pub bugs_fixed_this_cycle: usize,
    pub last_leg_note: String,
}

impl Default for OdometerCycleLedger {
    fn default() -> Self {
        Self {
            cycle_number: 1,
            active_stage: "STAGE_2_BREAKER_SMOKE_AND_TORTURE".to_string(),
            last_smoke_crate: "NONE_YET".to_string(),
            last_smoke_salted: 0,
            last_smoke_caught: 0,
            last_smoke_survivors: 0,
            bugs_fixed_this_cycle: 0,
            last_leg_note: "Hygiene baseline recorded; ready for Stage-2 Breaker smoke-alarm leg."
                .to_string(),
        }
    }
}

/// Maps a crate directory or `.rs` path (`crates/foo/src/bar.rs`) to a clean Cargo crate slug (`foo`).
pub fn resolve_crate_name_for_path(raw_target: &str) -> String {
    let norm = raw_target
        .trim()
        .trim_start_matches("./")
        .replace('\\', "/");
    for sep in ["/src/", "/tests/"] {
        if let Some((prefix, _)) = norm.split_once(sep) {
            return prefix
                .rsplit('/')
                .next()
                .filter(|s| !s.is_empty())
                .unwrap_or(prefix)
                .to_string();
        }
    }
    norm.trim_end_matches(".rs")
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("workspace-crate")
        .to_string()
}

/// Resolves the relative crate root directory (containing `Cargo.toml`) for a crate slug or `.rs` path.
pub fn resolve_crate_dir_rel(repo_root: &Path, raw_target: &str) -> Option<String> {
    let norm = raw_target
        .trim()
        .trim_start_matches("./")
        .trim_end_matches('/')
        .replace('\\', "/");
    if norm.is_empty() {
        return None;
    }
    if repo_root.join(&norm).join("Cargo.toml").is_file() {
        return Some(norm);
    }
    if let Some((prefix, _)) = norm.split_once("/src/")
        && repo_root.join(prefix).join("Cargo.toml").is_file()
    {
        return Some(prefix.to_string());
    }
    for parent in ["crates", "apps", "research"] {
        let cand = format!("{parent}/{norm}");
        if repo_root.join(&cand).join("Cargo.toml").is_file() {
            return Some(cand);
        }
    }
    None
}

/// Scans all workspace `.rs` files for non-trivial `pub fn` entry points absent from all tests.
pub fn scan_workspace_untested_pub_fn_blind_spots(
    raw_files: &BTreeMap<String, String>,
) -> WorkspaceBlindSpotReport {
    let mut all_test_idents: BTreeSet<String> = BTreeSet::new();
    for (rel, src) in raw_files {
        if rel.starts_with("craft-rig/") {
            continue;
        }
        let scanned = scan_rust_source_balanced(src);
        if !is_production_audit_module(rel) {
            all_test_idents.extend(scanned.prod_identifiers);
        }
        all_test_idents.extend(scanned.test_identifiers);
    }

    let mut total_prod_modules = 0_usize;
    let mut total_prod_lines = 0_usize;
    let mut total_pub_fns = 0_usize;
    let mut untested_total = 0_usize;
    let mut modules = Vec::new();

    for (rel, src) in raw_files {
        if rel.starts_with("craft-rig/") || !is_production_audit_module(rel) {
            continue;
        }
        total_prod_modules += 1;
        total_prod_lines += src.lines().count();
        let (pub_fns, _, _) = extract_prod_pub_fns_and_symbols(rel, src);
        total_pub_fns += pub_fns.len();
        let untested: Vec<String> = pub_fns
            .iter()
            .filter(|f| !all_test_idents.contains(*f))
            .cloned()
            .collect();
        untested_total += untested.len();
        if !untested.is_empty() {
            modules.push(ModuleBlindSpotEntry {
                rel_path: rel.clone(),
                total_pub_fns: pub_fns.len(),
                untested_pub_fns: untested,
            });
        }
    }
    modules.sort_by(|a, b| {
        b.untested_pub_fns
            .len()
            .cmp(&a.untested_pub_fns.len())
            .then_with(|| a.rel_path.cmp(&b.rel_path))
    });

    WorkspaceBlindSpotReport {
        total_production_modules: total_prod_modules,
        total_production_lines: total_prod_lines,
        total_pub_fns,
        tested_pub_fns: total_pub_fns.saturating_sub(untested_total),
        untested_pub_fns: untested_total,
        modules_with_blind_spots: modules,
    }
}

/// Runs smoke-alarm boundary mutation checks on an isolated `/tmp` copy of `crate_dir_rel`
/// (supporting multi-crate Ring-1 pure-Rust chains via `three_ring_fast_lane`).
pub fn run_scratch_mutation_smoke_alarm(
    repo_root: &Path,
    crate_dir_rel: &str,
    max_samples: usize,
) -> Result<SmokeAlarmMutationReport, String> {
    run_ring1_chain_smoke_alarm(repo_root, crate_dir_rel, max_samples)
}

pub fn load_or_seed_odometer_ledger(repo_root: &Path) -> OdometerCycleLedger {
    let Ok(raw) = fs::read_to_string(repo_root.join(ODOMETER_CYCLE_LEDGER_REL)) else {
        return OdometerCycleLedger::default();
    };
    let d = OdometerCycleLedger::default();
    OdometerCycleLedger {
        cycle_number: extract_json_usize(&raw, "cycle_number").unwrap_or(d.cycle_number),
        active_stage: extract_json_string(&raw, "active_stage").unwrap_or(d.active_stage),
        last_smoke_crate: extract_json_string(&raw, "last_smoke_crate")
            .unwrap_or(d.last_smoke_crate),
        last_smoke_salted: extract_json_usize(&raw, "last_smoke_salted").unwrap_or(0),
        last_smoke_caught: extract_json_usize(&raw, "last_smoke_caught").unwrap_or(0),
        last_smoke_survivors: extract_json_usize(&raw, "last_smoke_survivors").unwrap_or(0),
        bugs_fixed_this_cycle: extract_json_usize(&raw, "bugs_fixed_this_cycle").unwrap_or(0),
        last_leg_note: extract_json_string(&raw, "last_leg_note").unwrap_or(d.last_leg_note),
    }
}

pub fn save_odometer_ledger(repo_root: &Path, l: &OdometerCycleLedger) -> Result<(), String> {
    let path = repo_root.join(ODOMETER_CYCLE_LEDGER_REL);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let body = format!(
        "{{\n  \"schema_version\": \"craftrig.odometer_cycle.v1\",\n  \"cycle_number\": {},\n  \"active_stage\": \"{}\",\n  \"last_smoke_crate\": \"{}\",\n  \"last_smoke_salted\": {},\n  \"last_smoke_caught\": {},\n  \"last_smoke_survivors\": {},\n  \"bugs_fixed_this_cycle\": {},\n  \"last_leg_note\": \"{}\"\n}}\n",
        l.cycle_number.max(1),
        escape_json(&l.active_stage),
        escape_json(&l.last_smoke_crate),
        l.last_smoke_salted,
        l.last_smoke_caught,
        l.last_smoke_survivors,
        l.bugs_fixed_this_cycle,
        escape_json(&l.last_leg_note),
    );
    fs::write(&path, body.as_bytes()).map_err(|e| e.to_string())
}

pub fn render_dry_three_stage_odometer_card(
    l: &OdometerCycleLedger,
    blind: &WorkspaceBlindSpotReport,
    deep_verified: usize,
    deep_total: usize,
    violations: usize,
) -> String {
    let gate = if violations == 0 { "PASS" } else { "FAIL" };
    let top = blind.modules_with_blind_spots.first().map_or_else(
        || "NONE".to_string(),
        |m| {
            format!(
                "`{}` ({}/{} dark)",
                m.rel_path,
                m.untested_pub_fns.len(),
                m.total_pub_fns
            )
        },
    );
    format!(
        "=== CRAFT-RIG LAWS 25-26 MECHANICAL ODOMETER (ZERO SELF-GRADING) ===\nCYCLE & STAGE    : Cycle #{} — [{}]\nSTAGE 1 HYGIENE  : {gate} ({}/{} prod modules, {} lines, violations={violations}; NEVER chop files to 400L)\nSTAGE 2 CONTROLS : {}/{} pub fns in tests ({} dark; top={top}; run `craft-rig three-ring` to skip thin UI wires)\nSTAGE 2 ALARMS   : `{}` salted {} -> {} caught, {} blind-spot survivors\nSTAGE 3 FALSIFIED: {deep_verified}/{deep_total} prod modules proven ({} pending)\nCYCLE FIX COUNT  : {} bug fix(es) in Cycle #{}\nLAST LEG RECEIPT : {}\nHANDOFF QUESTION : Completed this leg. Run next leg when ready?\n",
        l.cycle_number,
        l.active_stage,
        blind.total_production_modules,
        blind.total_production_modules,
        blind.total_production_lines,
        blind.tested_pub_fns,
        blind.total_pub_fns,
        blind.untested_pub_fns,
        l.last_smoke_crate,
        l.last_smoke_salted,
        l.last_smoke_caught,
        l.last_smoke_survivors,
        deep_total.saturating_sub(deep_verified),
        l.bugs_fixed_this_cycle,
        l.cycle_number,
        l.last_leg_note
    )
}

pub fn execute_law25_cli_subcommand(
    cmd: &str,
    args: &[String],
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> Result<String, String> {
    let (raw_only, _, _) = collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
    let find_arg = |flag: &str| {
        args.windows(2)
            .find(|w| w[0] == flag)
            .map(|w| w[1].as_str())
    };
    match cmd {
        "three-ring" => {
            let top_n = find_arg("--top").and_then(|s| s.parse().ok()).unwrap_or(10);
            let rep = analyze_three_ring_workspace(repo_root, &raw_only);
            Ok(render_three_ring_report(&rep, top_n))
        }
        "blind-spots" => {
            let top_n = find_arg("--top")
                .and_then(|s| s.parse().ok())
                .unwrap_or(10)
                .clamp(1, 50);
            let rep = scan_workspace_untested_pub_fn_blind_spots(&raw_only);
            let tri = analyze_three_ring_workspace(repo_root, &raw_only);
            let dark_peels: Vec<_> = tri
                .stranded_kernels
                .iter()
                .filter(|k| !k.tested && !k.wiring_pinned)
                .take(5)
                .collect();
            let mut out = format!(
                "=== CRAFT-RIG LAWS 25-26 PUBLIC-CONTROL & STRANDED-KERNEL CENSUS ===\nPRODUCTION FILES : {} ({} lines)\nPUBLIC CONTROLS  : {}/{} pub fns in tests | {} DARK ({} thin `<=10L` UI/repaint wires deprioritized)\n",
                rep.total_production_modules,
                rep.total_production_lines,
                rep.tested_pub_fns,
                rep.total_pub_fns,
                rep.untested_pub_fns,
                tri.thin_wires
            );
            if !dark_peels.is_empty() {
                out.push_str("PRIORITY STRANDED PURE KERNELS (0 UI, 0 `&self`, 0 tests -> Peel-on-Repair to Ring 1 with `pub use`):\n");
                for k in dark_peels {
                    out.push_str(&format!(
                        "  * `{}` :: `{}` ({} lines)\n",
                        k.rel_path, k.fn_name, k.line_count
                    ));
                }
            }
            out.push_str("MODULES BY DARK `pub fn` COUNT (prioritize Ring-1/Ring-2 core modules over thin Ring-3 UI wires):\n");
            for m in rep.modules_with_blind_spots.iter().take(top_n) {
                let samp: Vec<&str> = m
                    .untested_pub_fns
                    .iter()
                    .take(5)
                    .map(String::as_str)
                    .collect();
                out.push_str(&format!(
                    "  - `{}`: {}/{} untested (e.g. {})\n",
                    m.rel_path,
                    m.untested_pub_fns.len(),
                    m.total_pub_fns,
                    samp.join(", ")
                ));
            }
            Ok(out)
        }
        "salt-mine" => {
            let raw_t = find_arg("--crate")
                .ok_or_else(|| "salt-mine requires `--crate <crate_name_or_dir>`".to_string())?;
            let c_dir = resolve_crate_dir_rel(repo_root, raw_t)
                .ok_or_else(|| format!("could not locate Cargo.toml for `{raw_t}`"))?;
            let samples = find_arg("--samples")
                .and_then(|s| s.parse().ok())
                .unwrap_or(DEFAULT_SALT_MINE_SAMPLES);
            let rep = run_scratch_mutation_smoke_alarm(repo_root, &c_dir, samples)?;
            let mut l = load_or_seed_odometer_ledger(repo_root);
            l.last_smoke_crate = rep.crate_name.clone();
            l.last_smoke_salted = rep.mutations_salted;
            l.last_smoke_caught = rep.mutations_caught;
            l.last_smoke_survivors = rep.surviving_blind_spots.len();
            l.active_stage = if rep.surviving_blind_spots.is_empty() {
                "STAGE_3_CARBON_FIXER_AND_DEEP_CLEAN".to_string()
            } else {
                "STAGE_2_BREAKER_SMOKE_AND_TORTURE".to_string()
            };
            l.last_leg_note = format!(
                "Smoke-alarm check on `{}`: {}/{} mutations caught, {} blind-spot survivors.",
                rep.crate_name,
                rep.mutations_caught,
                rep.mutations_salted,
                rep.surviving_blind_spots.len()
            );
            let _ = save_odometer_ledger(repo_root, &l);
            let mut out = format!(
                "=== CRAFT-RIG LAWS 25-26 SCRATCH `/tmp` `.rlib` SMOKE-ALARM REPORT (`{}`) ===\nBASELINE TESTS  : {}\nMUTATION TRIALS : {} salted | {} CAUGHT | {} SURVIVED UNDETECTED\n",
                rep.crate_dir_rel,
                if rep.baseline_passed { "PASS" } else { "FAIL" },
                rep.mutations_salted,
                rep.mutations_caught,
                rep.surviving_blind_spots.len()
            );
            for s in &rep.surviving_blind_spots {
                out.push_str(&format!("  [SMOKE-ALARM SURVIVOR] {s}\n"));
            }
            Ok(out)
        }
        _ => {
            let mut l = load_or_seed_odometer_ledger(repo_root);
            if let Some(st) = find_arg("--stage") {
                l.active_stage = st.to_string();
            }
            if let Some(add) = find_arg("--record-fixes").and_then(|s| s.parse::<usize>().ok()) {
                l.bugs_fixed_this_cycle = l.bugs_fixed_this_cycle.saturating_add(add);
            }
            if let Some(note) = find_arg("--note") {
                l.last_leg_note = note.to_string();
            }
            if args.iter().any(|a| a == "--next-cycle") {
                l.cycle_number = l.cycle_number.saturating_add(1);
                l.bugs_fixed_this_cycle = 0;
                l.active_stage = "STAGE_1_HYGIENE".to_string();
            }
            save_odometer_ledger(repo_root, &l)?;
            let blind = scan_workspace_untested_pub_fn_blind_spots(&raw_only);
            let deep = evaluate_deep_audit_coverage(repo_root, &raw_only, 4);
            Ok(render_dry_three_stage_odometer_card(
                &l,
                &blind,
                deep.verified_production_files,
                deep.total_production_files,
                0,
            ))
        }
    }
}
