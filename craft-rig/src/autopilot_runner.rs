// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Project-Agnostic Four-Station Slice Dispatcher, Single-Crate `--lib` Phone-Booth Gate,
//! One-Strike Shopkeeper Bailout, and Atomic Rollback Guard (`v1.0.0`).

use crate::autopilot_gearbox::{
    ApiCallOutcome, AutopilotBudgetLedger, AutopilotModelLadder, DEFAULT_DAILY_BUDGET_USD_MICROS,
    DEFAULT_MAX_SHIFT_MINUTES, DEFAULT_MAX_SLICES_PER_SHIFT, MAX_ATTEMPTS_PER_SLICE,
    call_gemini_generate_content, discover_or_resolve_model_ladder, extract_fenced_rust_files,
    now_unix_secs, utc_ymd_from_unix_secs,
};
use crate::code_token_lock::{StationRole, station_for_model_id, verify_station_write_cage};
use crate::config_and_json::{CraftRigRepoConfig, extract_json_string, inspect_live_fleet_baton};
use crate::master_completion_ledger::{
    load_recently_peeled_rotation, scan_twin_divergences_for_pairs,
};
pub use crate::phone_booth_gate::run_single_crate_phone_booth_gate;
use crate::phone_booth_gate::{
    StressTestGateOutcome, reseal_if_configured, verify_station3_stress_test_file,
};
use crate::sha256::sha256_hex;
use crate::shopkeeper_and_clipboard::{
    SingleChunkPeelAssignment, plan_shopkeeper_upkeep_shift_v10,
};
use crate::structural_shoring::{
    StructuralShoringReport, analyze_workspace_structural_shoring,
    write_shored_rooms_and_xray_blueprints,
};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AutopilotWorkUnit {
    Station1XRayShoringRefresh {
        certified_sound_count: usize,
        red_monoliths_count: usize,
    },
    Station2CagedDocAndClarity {
        target_file: String,
        pronoun_lines: Vec<usize>,
        undocumented_count: usize,
    },
    Station3OutsideWallStressTest {
        crate_dir: String,
        sample_source_file: String,
        stress_test_path: String,
        sample_signatures: Vec<String>,
    },
    BatonTicket {
        card_id: String,
        target_file: String,
        summary: String,
    },
    TwinMirrorSync {
        left_file: String,
        right_file: String,
        first_diff_line: usize,
    },
    ShopkeeperSpokePeel {
        peel: SingleChunkPeelAssignment,
        tracked_in_budgets: bool,
        outside_in_blueprint: String,
    },
}

impl AutopilotWorkUnit {
    /// Enforces the One-Strike Bailout law:
    /// - Monolith peels (`ShopkeeperSpokePeel`), Station 2 doc passes, and Station 3 stress tests
    ///   have `max_attempts == 1` (`1` failure = immediate byte-exact rollback and queue rotation).
    /// - Scoped `FLEET_BATON` defect tickets and twin-mirror syncs under Station 4 (`Carbon`)
    ///   allow up to `2` attempts.
    pub fn max_attempts_allowed(&self) -> usize {
        match self {
            Self::Station1XRayShoringRefresh { .. } => 1,
            Self::Station2CagedDocAndClarity { .. } => 1,
            Self::Station3OutsideWallStressTest { .. } => 1,
            Self::ShopkeeperSpokePeel { .. } => 1,
            Self::BatonTicket { .. } | Self::TwinMirrorSync { .. } => MAX_ATTEMPTS_PER_SLICE.min(2),
        }
    }

    pub fn required_station(&self) -> StationRole {
        match self {
            Self::Station1XRayShoringRefresh { .. } => StationRole::Station1XRayScout,
            Self::Station2CagedDocAndClarity { .. } => StationRole::Station2CagedDocClerk,
            Self::Station3OutsideWallStressTest { .. } => {
                StationRole::Station3OutsideWallStressTester
            }
            Self::BatonTicket { .. }
            | Self::TwinMirrorSync { .. }
            | Self::ShopkeeperSpokePeel { .. } => StationRole::Station4MasterArchitectSurgeon,
        }
    }

    pub fn primary_target_path(&self) -> String {
        match self {
            Self::Station1XRayShoringRefresh { .. } => "craft-rig/SHORED_ROOMS.json".to_string(),
            Self::Station2CagedDocAndClarity { target_file, .. } => target_file.clone(),
            Self::Station3OutsideWallStressTest {
                sample_source_file, ..
            } => sample_source_file.clone(),
            Self::BatonTicket { target_file, .. } => target_file.clone(),
            Self::TwinMirrorSync { left_file, .. } => left_file.clone(),
            Self::ShopkeeperSpokePeel { peel, .. } => peel.target_file.clone(),
        }
    }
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

pub(crate) type FileDigestAndLinesMap = BTreeMap<String, (String, usize)>;

pub(crate) fn collect_repo_rs_sources_lines_and_digests(
    repo_root: &Path,
    scan_roots: &[String],
) -> (
    BTreeMap<String, String>,
    BTreeMap<String, usize>,
    FileDigestAndLinesMap,
) {
    let mut raw_map = BTreeMap::new();
    let mut lines_map = BTreeMap::new();
    let mut digest_map = BTreeMap::new();
    for sr in scan_roots {
        let base = repo_root.join(sr);
        if base.exists() {
            walk_rs_dir(
                repo_root,
                &base,
                &mut raw_map,
                &mut lines_map,
                &mut digest_map,
            );
        }
    }
    (raw_map, lines_map, digest_map)
}

fn walk_rs_dir(
    repo_root: &Path,
    dir: &Path,
    raw_map: &mut BTreeMap<String, String>,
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
            walk_rs_dir(repo_root, &p, raw_map, lines_map, digest_map);
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs")
            && let Ok(raw) = fs::read_to_string(&p)
            && let Ok(rel_p) = p.strip_prefix(repo_root)
        {
            let rel = rel_p.to_string_lossy().replace('\\', "/");
            let lc = raw.lines().count();
            let sha = sha256_hex(raw.as_bytes());
            raw_map.insert(rel.clone(), raw);
            lines_map.insert(rel.clone(), lc);
            digest_map.insert(rel, (sha, lc));
        }
    }
}

/// Selects the next physically caged work unit specifically tailored to `station`:
/// - Station 4 (`Carbon`): Open `FLEET_BATON` tickets -> `.rs` Twin-Mirror sync -> Red-Tagged
///   `TrueStatefulMonolith` outside-in peel.
/// - Station 3 (`Neon`): Outside-the-wall `<crate_dir>/tests/craftrig_stress_<slug>.rs` suites only.
/// - Station 2 (`Helium`): Zero-ROM-mutation `///` docstrings & comment noun clarity only.
/// - Station 1 (`Hydrogen`): Read-only `SHORED_ROOMS.json` & `XRAY_BLUEPRINTS.json` refresh only.
pub fn select_work_unit_for_station(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    station: StationRole,
    completed_station_paths: &BTreeSet<String>,
) -> Option<(AutopilotWorkUnit, StructuralShoringReport)> {
    let (raw_map, lines_map, digest_map) =
        collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
    let shoring = analyze_workspace_structural_shoring(
        &raw_map,
        &cfg.twin_mirror_pairs,
        cfg.soft_warn_lines,
        cfg.forbid_neuter_pronouns_in_comments,
    );

    match station {
        StationRole::Station1XRayScout => {
            if completed_station_paths.contains("craft-rig/SHORED_ROOMS.json") {
                return None;
            }
            Some((
                AutopilotWorkUnit::Station1XRayShoringRefresh {
                    certified_sound_count: shoring.certified_over_ceiling_files.len(),
                    red_monoliths_count: shoring.red_tagged_stateful_monoliths.len(),
                },
                shoring,
            ))
        }
        StationRole::Station2CagedDocClerk => {
            for doc_t in &shoring.station2_doc_targets {
                if completed_station_paths.contains(&doc_t.rel_path) {
                    continue;
                }
                return Some((
                    AutopilotWorkUnit::Station2CagedDocAndClarity {
                        target_file: doc_t.rel_path.clone(),
                        pronoun_lines: doc_t.pronoun_comment_lines.clone(),
                        undocumented_count: doc_t.undocumented_pub_items,
                    },
                    shoring,
                ));
            }
            None
        }
        StationRole::Station3OutsideWallStressTester => {
            for st_t in &shoring.station3_stress_targets {
                let slug = st_t
                    .crate_dir
                    .rsplit('/')
                    .next()
                    .unwrap_or("crate")
                    .replace('-', "_");
                let stress_rel = format!("{}/tests/craftrig_stress_{slug}.rs", st_t.crate_dir);
                if completed_station_paths.contains(&stress_rel)
                    || repo_root.join(&stress_rel).exists()
                {
                    continue;
                }
                return Some((
                    AutopilotWorkUnit::Station3OutsideWallStressTest {
                        crate_dir: st_t.crate_dir.clone(),
                        sample_source_file: st_t.sample_source_file.clone(),
                        stress_test_path: stress_rel,
                        sample_signatures: st_t.sample_signatures.clone(),
                    },
                    shoring,
                ));
            }
            None
        }
        StationRole::Station4MasterArchitectSurgeon => {
            let baton_raw =
                fs::read_to_string(repo_root.join("docs/FLEET_BATON.json")).unwrap_or_default();
            if let Some(ticket) = find_first_open_baton_ticket(&baton_raw, &lines_map)
                && !completed_station_paths.contains(&ticket.primary_target_path())
            {
                return Some((ticket, shoring));
            }

            let (_, twin_drifts) =
                scan_twin_divergences_for_pairs(repo_root, &cfg.twin_mirror_pairs);
            for drift in &twin_drifts {
                if drift.left_path.ends_with(".rs")
                    && drift.right_path.ends_with(".rs")
                    && !completed_station_paths.contains(&drift.left_path)
                {
                    let first_diff = shoring
                        .twin_diff_blueprints
                        .iter()
                        .find(|b| b.left_path == drift.left_path)
                        .map_or(1, |b| b.first_diff_line_1based);
                    return Some((
                        AutopilotWorkUnit::TwinMirrorSync {
                            left_file: drift.left_path.clone(),
                            right_file: drift.right_path.clone(),
                            first_diff_line: first_diff,
                        },
                        shoring,
                    ));
                }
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
            let mut recently_peeled = load_recently_peeled_rotation(repo_root);
            for done_p in completed_station_paths {
                if !recently_peeled.contains(done_p) {
                    recently_peeled.push(done_p.clone());
                }
            }
            let open_hard = baton_snap.next_hard_card.as_ref().map_or(0, |(_, c)| *c);
            let plan = plan_shopkeeper_upkeep_shift_v10(
                &gf_backlog,
                &lines_map,
                cfg.soft_warn_lines,
                baton_snap.open_easy,
                baton_snap.open_medium,
                open_hard,
                0,
                &recently_peeled,
                Some(&shoring),
            );
            plan.single_chunk_peel.map(|peel| {
                let tracked_in_budgets = cfg
                    .grandfathered_line_budgets
                    .contains_key(&peel.target_file);
                let blueprint = shoring
                    .red_tagged_stateful_monoliths
                    .iter()
                    .find(|m| m.rel_path == peel.target_file)
                    .map(|m| m.outside_in_blueprint_hint.clone())
                    .unwrap_or_else(|| {
                        "Peel bottom #[cfg(test)] block or pure stateless leaf helpers first."
                            .to_string()
                    });
                (
                    AutopilotWorkUnit::ShopkeeperSpokePeel {
                        peel,
                        tracked_in_budgets,
                        outside_in_blueprint: blueprint,
                    },
                    shoring,
                )
            })
        }
    }
}

/// Default work-unit previewer (defaults to Station 4 `MasterArchitectSurgeon` priority order).
pub fn select_next_autopilot_work_unit(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> Option<AutopilotWorkUnit> {
    select_work_unit_for_station(
        repo_root,
        cfg,
        StationRole::Station4MasterArchitectSurgeon,
        &BTreeSet::new(),
    )
    .map(|(u, _)| u)
}

fn append_exposed_bug_ticket_for_carbon(
    repo_root: &Path,
    target_source_file: &str,
    diagnostic: &str,
) {
    let baton_path = repo_root.join("docs/FLEET_BATON.json");
    let Ok(raw) = fs::read_to_string(&baton_path) else {
        return;
    };
    let Some(q_pos) = raw.find("\"tier1_peon_queue\"") else {
        return;
    };
    let Some(open_rel) = raw[q_pos..].find('[') else {
        return;
    };
    let insert_at = q_pos + open_rel + 1;
    let rest_trimmed = raw[insert_at..].trim_start();
    let comma = if rest_trimmed.starts_with(']') {
        ""
    } else {
        ","
    };
    let snippet: String = diagnostic
        .lines()
        .filter(|l| !l.trim().is_empty())
        .take(4)
        .collect::<Vec<_>>()
        .join(" | ")
        .replace('\\', "\\\\")
        .replace('"', "'");
    let card_id = format!("STRESS-{}", now_unix_secs() % 100_000);
    let card_json = format!(
        "\n    {{\"id\": \"{card_id}\", \"status\": \"open\", \"file\": \"{target_source_file}\", \"summary\": \"Station 3 stress test exposed runtime edge-case failure: {snippet}\"}}{comma}"
    );
    let mut updated = raw;
    updated.insert_str(insert_at, &card_json);
    let _ = fs::write(baton_path, updated.as_bytes());
}

fn build_slice_prompt(
    unit: &AutopilotWorkUnit,
    target_source: &str,
    secondary_source: Option<&str>,
    prior_compiler_error: Option<&str>,
    cfg: &CraftRigRepoConfig,
) -> String {
    let mut p = String::with_capacity(target_source.len() + 4096);
    p.push_str("You are an automated pure-Rust worker operating inside a physical station cage under strict compiler gates.\n");
    p.push_str("MANDATORY RULES:\n");
    p.push_str("1. Keep `#![forbid(unsafe_code)]`, zero production `.unwrap()` or `.expect()`, and zero `#[allow(dead_code)]`.\n");
    if cfg.forbid_neuter_pronouns_in_comments {
        p.push_str("2. Name explicit nouns in every comment and docstring (never write neuter pronouns).\n");
    }
    p.push_str("3. Emit COMPLETE, UNABRIDGED file contents only (never `...` or omitted lines) using this exact header:\n");
    p.push_str("=== FILE: relative/path/to/file.rs ===\n```rust\n<full file source>\n```\n\n");

    match unit {
        AutopilotWorkUnit::Station1XRayShoringRefresh { .. } => {}
        AutopilotWorkUnit::Station2CagedDocAndClarity {
            target_file,
            pronoun_lines,
            undocumented_count,
        } => {
            p.push_str(&format!(
                "STATION 2 (`CagedDocClerk` — ZERO EXECUTABLE CODE MUTATION ALLOWED) on `{target_file}`:\nAdd concise `///` documentation for undocumented public items ({undocumented_count} found) and replace any ambiguous comment pronouns on lines {pronoun_lines:?} with explicit nouns.\nCRITICAL: An automated lexer hash lock rejects the output if even a single compiled Rust code token, signature, number, or string literal changes!\n\nCURRENT `{target_file}`:\n```rust\n{target_source}\n```\n"
            ));
        }
        AutopilotWorkUnit::Station3OutsideWallStressTest {
            crate_dir,
            sample_source_file,
            stress_test_path,
            sample_signatures,
        } => {
            p.push_str(&format!(
                "STATION 3 (`OutsideWallStressTester` — `tests/` ONLY, ZERO `src/` EDITS) for `{crate_dir}`:\nEmit strictly ONE standalone integration test file at `{stress_test_path}` (`<= 180` lines, `#![forbid(unsafe_code)]`) exercising public functions (`{sample_signatures:?}`) with finite, zero-length, boundary, `NaN`, and `Infinity` inputs to verify panic-free behavior.\n\nREFERENCE SOURCE `{sample_source_file}`:\n```rust\n{target_source}\n```\n"
            ));
        }
        AutopilotWorkUnit::BatonTicket {
            card_id,
            target_file,
            summary,
        } => {
            p.push_str(&format!(
                "STATION 4 (`MasterArchitectSurgeon`) Ticket `{card_id}` on `{target_file}`:\n{summary}\nKeep `{target_file}` clean and below `{}` lines if already below ceiling.\n\nCURRENT `{target_file}`:\n```rust\n{target_source}\n```\n",
                cfg.soft_warn_lines
            ));
        }
        AutopilotWorkUnit::TwinMirrorSync {
            left_file,
            right_file,
            first_diff_line,
        } => {
            p.push_str(&format!(
                "STATION 4 (`MasterArchitectSurgeon`) Twin-Mirror Parity Sync (`{left_file}` <-> `{right_file}`, first diff at line {first_diff_line}):\nReconcile both files so all hardened numeric/safety guards and public symbols match cleanly across both twins. Emit both `{left_file}` and `{right_file}`.\n\nLEFT `{left_file}`:\n```rust\n{target_source}\n```\n\nRIGHT `{right_file}`:\n```rust\n{}\n```\n",
                secondary_source.unwrap_or("")
            ));
        }
        AutopilotWorkUnit::ShopkeeperSpokePeel {
            peel,
            outside_in_blueprint,
            ..
        } => {
            p.push_str(&format!(
                "STATION 4 (`MasterArchitectSurgeon` — OUTSIDE-IN EXCAVATION, ONE-STRIKE BAILOUT) on `{}` ({} lines):\nX-RAY BLUEPRINT: {}\nExtract one cohesive `{}..={}`-line outer-rim submodule into a sibling `.rs` file in the exact same directory so `{}` drops to `<= {}` lines with 100% identical behavior.\n\nCURRENT `{}`:\n```rust\n{target_source}\n```\n",
                peel.target_file,
                peel.current_lines,
                outside_in_blueprint,
                peel.peel_lines_min,
                peel.peel_lines_max,
                peel.target_file,
                peel.recommended_new_budget_ceiling,
                peel.target_file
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
    let primary = unit.primary_target_path();
    run_single_crate_phone_booth_gate(repo_root, cfg, &primary)?;
    if let AutopilotWorkUnit::TwinMirrorSync { right_file, .. } = unit {
        run_single_crate_phone_booth_gate(repo_root, cfg, right_file)?;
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
    for open_tok in [
        "\"OPEN\"",
        "\"open\"",
        "\"PENDING\"",
        "\"IN_PROGRESS\"",
        "\"ASSIGNED\"",
    ] {
        if let Some(s_rel) = slice.find(open_tok) {
            let mut updated = raw.clone();
            let abs = pos + s_rel;
            updated.replace_range(abs..abs + open_tok.len(), "\"fixed\"");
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

fn ordered_station_models(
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

    // Always refresh deterministic Station-1 Shoring & X-Ray Blueprints up front (< 150 ms).
    let (raw_init, _, _) = collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
    let init_shoring = analyze_workspace_structural_shoring(
        &raw_init,
        &cfg.twin_mirror_pairs,
        cfg.soft_warn_lines,
        cfg.forbid_neuter_pronouns_in_comments,
    );
    let _ = write_shored_rooms_and_xray_blueprints(repo_root, &init_shoring);

    if opts.dry_run {
        let s4 = select_work_unit_for_station(
            repo_root,
            cfg,
            StationRole::Station4MasterArchitectSurgeon,
            &BTreeSet::new(),
        )
        .map(|(u, _)| u);
        let s3 = select_work_unit_for_station(
            repo_root,
            cfg,
            StationRole::Station3OutsideWallStressTester,
            &BTreeSet::new(),
        )
        .map(|(u, _)| u);
        let s2 = select_work_unit_for_station(
            repo_root,
            cfg,
            StationRole::Station2CagedDocClerk,
            &BTreeSet::new(),
        )
        .map(|(u, _)| u);
        println!(
            "CRAFT-RIG v1.0 FOUR-STATION AUTOPILOT DRY-RUN READY: utc_date={} | spent_today=${:.4}/${:.2} | certified_sound_over_1200L={} | red_stateful_monoliths={} | station4_carbon={:?} | station3_neon={:?} | station2_helium={:?}",
            budget.utc_date_ymd,
            budget.spent_usd_micros_today as f64 / 1_000_000.0,
            budget.daily_cap_usd_micros as f64 / 1_000_000.0,
            init_shoring.certified_over_ceiling_files.len(),
            init_shoring.red_tagged_stateful_monoliths.len(),
            s4,
            s3,
            s2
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
            "CRAFT-RIG v1.0 AUTOPILOT PARKED: daily budget cap reached (${:.2}/${:.2} on {}); resuming on next UTC day.",
            budget.spent_usd_micros_today as f64 / 1_000_000.0,
            budget.daily_cap_usd_micros as f64 / 1_000_000.0,
            budget.utc_date_ymd
        );
        return Ok(());
    }

    let ladder = discover_or_resolve_model_ladder(&api_key, &opts.model_ladder_override);
    println!(
        "CRAFT-RIG v1.0 FOUR-STATION FACTORY ONLINE: station1=`{}` | station3=`{}` | station4=`{}` | daily_cap=${:.2}",
        ladder.overdrive_economy,
        ladder.standard_cruise,
        ladder.frontier_heavy,
        budget.daily_cap_usd_micros as f64 / 1_000_000.0
    );

    let mut cooled_down_models: BTreeSet<String> = BTreeSet::new();
    let mut attempted_targets_this_shift: BTreeSet<String> = BTreeSet::new();
    let mut sealed_this_shift = 0_usize;

    for slice_idx in 0..opts.max_slices {
        if now_unix_secs().saturating_sub(started_epoch) + 300 >= max_wall_secs {
            println!(
                "CRAFT-RIG v1.0 AUTOPILOT SHIFT WINDOW COMPLETE (saving final 5m for session report)."
            );
            break;
        }
        if !budget.has_budget_remaining() {
            println!(
                "CRAFT-RIG v1.0 AUTOPILOT DAILY BUDGET CEILING REACHED — parking shift cleanly."
            );
            break;
        }

        let available_models = ordered_station_models(&ladder, &cooled_down_models);
        let mut picked: Option<(String, StationRole, AutopilotWorkUnit)> = None;
        for m in available_models {
            let st = station_for_model_id(&m);
            if let Some((unit, _)) =
                select_work_unit_for_station(repo_root, cfg, st, &attempted_targets_this_shift)
            {
                picked = Some((m, st, unit));
                break;
            }
        }

        let Some((active_model, station, unit)) = picked else {
            println!(
                "CRAFT-RIG v1.0 AUTOPILOT SHIFT COMPLETE: zero remaining eligible station tasks for active models."
            );
            break;
        };

        // Station 1 (`XRayScout`) executes deterministically with 0 `.rs` writes & 0 Cargo builds.
        if let AutopilotWorkUnit::Station1XRayShoringRefresh {
            certified_sound_count,
            red_monoliths_count,
        } = &unit
        {
            attempted_targets_this_shift.insert("craft-rig/SHORED_ROOMS.json".to_string());
            sealed_this_shift += 1;
            println!(
                "  [STATION 1 X-RAY SCOUT] Refreshed `SHORED_ROOMS.json` & `XRAY_BLUEPRINTS.json` (certified_sound={certified_sound_count}, red_monoliths={red_monoliths_count}, 0 `.rs` edits)."
            );
            continue;
        }

        let target_file = unit.primary_target_path();
        let track_key = match &unit {
            AutopilotWorkUnit::Station3OutsideWallStressTest {
                stress_test_path, ..
            } => stress_test_path.clone(),
            _ => target_file.clone(),
        };
        attempted_targets_this_shift.insert(track_key);

        let Ok(target_source) = fs::read_to_string(repo_root.join(&target_file)) else {
            continue;
        };
        let secondary_source = match &unit {
            AutopilotWorkUnit::TwinMirrorSync { right_file, .. } => {
                fs::read_to_string(repo_root.join(right_file)).ok()
            }
            _ => None,
        };
        let allowed_twin = match &unit {
            AutopilotWorkUnit::TwinMirrorSync { right_file, .. } => Some(right_file.as_str()),
            _ => None,
        };

        let max_attempts = unit.max_attempts_allowed();
        println!(
            "  [SLICE {}/{}] {} (`{active_model}`, max_attempts={max_attempts}) -> `{target_file}`",
            slice_idx + 1,
            opts.max_slices,
            station.canonical_label()
        );

        let mut guard = AtomicSliceRollbackGuard::new(repo_root);
        let mut last_error: Option<String> = None;
        let mut slice_green = false;
        let mut attempt = 1_usize;

        while attempt <= max_attempts {
            if !budget.has_budget_remaining() {
                break;
            }
            guard.rollback_now();
            let prompt = build_slice_prompt(
                &unit,
                &target_source,
                secondary_source.as_deref(),
                last_error.as_deref(),
                cfg,
            );
            match call_gemini_generate_content(&api_key, &active_model, &prompt) {
                ApiCallOutcome::QuotaOrRateLimited {
                    model_used, detail, ..
                } => {
                    println!(
                        "    -> [STATION QUOTA] `{model_used}` hit rate/quota cap ({detail}); cooling down station."
                    );
                    cooled_down_models.insert(model_used);
                    break;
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

                    if let Err(cage_err) = verify_station_write_cage(
                        station,
                        &target_file,
                        Some(target_source.as_str()),
                        &extracted,
                        cfg.forbid_neuter_pronouns_in_comments,
                        allowed_twin,
                    ) {
                        println!("    -> [CAGE REJECTED] {cage_err}");
                        last_error = Some(cage_err);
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

                    if let AutopilotWorkUnit::Station3OutsideWallStressTest {
                        sample_source_file,
                        stress_test_path,
                        ..
                    } = &unit
                    {
                        match verify_station3_stress_test_file(
                            repo_root,
                            cfg,
                            sample_source_file,
                            stress_test_path,
                        ) {
                            StressTestGateOutcome::CompiledAndPassed => {
                                slice_green = true;
                                break;
                            }
                            StressTestGateOutcome::CompileRejected(_diag) => {
                                println!(
                                    "    -> [STATION 3 ONE-STRIKE DELETE] Stress test failed to compile; deleting cleanly."
                                );
                                break;
                            }
                            StressTestGateOutcome::CompiledButExposedBug(diag) => {
                                guard.rollback_now();
                                append_exposed_bug_ticket_for_carbon(
                                    repo_root,
                                    sample_source_file,
                                    &diag,
                                );
                                println!(
                                    "    -> [STATION 3 DEFECT LOGGED] Compiling test exposed runtime bug on `{sample_source_file}`; filed ticket for Carbon!"
                                );
                                break;
                            }
                        }
                    } else {
                        match verify_candidate_slice(repo_root, cfg, &unit) {
                            Ok(()) => {
                                slice_green = true;
                                break;
                            }
                            Err(diag) => {
                                println!(
                                    "    -> [PHONE-BOOTH GATE REJECTED] Attempt {attempt}/{max_attempts} failed."
                                );
                                last_error = Some(diag);
                                attempt += 1;
                            }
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
                _ => {}
            }
            budget.slices_sealed_today = budget.slices_sealed_today.saturating_add(1);
            let _ = budget.save(repo_root);
            sealed_this_shift += 1;
            println!("  [SLICE GREEN] `{target_file}` verified & sealed!");
        } else {
            guard.rollback_now();
            reseal_if_configured(repo_root, cfg);
            if matches!(unit, AutopilotWorkUnit::ShopkeeperSpokePeel { .. }) {
                invoke_self_subcommand(repo_root, &["ratchet-budget", "--file", &target_file]);
                println!(
                    "  [ONE-STRIKE BAILOUT] `{target_file}` restored byte-for-byte on first failure; deferred in rotation queue."
                );
            } else {
                println!("  [SLICE ROLLED BACK] `{target_file}` restored byte-for-byte.");
            }
        }
    }

    invoke_self_subcommand(repo_root, &["sync-shoring"]);
    invoke_self_subcommand(repo_root, &["session-report"]);
    invoke_self_subcommand(repo_root, &["sync-scoreboard"]);
    println!(
        "CRAFT-RIG v1.0 FOUR-STATION SHIFT FINISHED: sealed_slices={sealed_this_shift} | spent_today=${:.4}/${:.2}",
        budget.spent_usd_micros_today as f64 / 1_000_000.0,
        budget.daily_cap_usd_micros as f64 / 1_000_000.0
    );
    Ok(())
}
