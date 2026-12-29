// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Project-Agnostic Four-Station Slice Dispatcher, Single-Crate `--lib` Phone-Booth Gate,
//! One-Strike Shopkeeper Bailout, and Atomic Rollback Guard (`v1.0.0`).

use crate::autopilot_gearbox::{
    DEFAULT_DAILY_BUDGET_USD_MICROS, DEFAULT_MAX_SHIFT_MINUTES, DEFAULT_MAX_SLICES_PER_SHIFT,
    MAX_ATTEMPTS_PER_SLICE, now_unix_secs,
};
use crate::code_token_lock::StationRole;
use crate::config_and_json::{CraftRigRepoConfig, extract_json_string, inspect_live_fleet_baton};
use crate::master_completion_ledger::{
    load_recently_peeled_rotation, scan_twin_divergences_for_pairs,
};
pub use crate::phone_booth_gate::run_single_crate_phone_booth_gate;
use crate::sha256::sha256_hex;
use crate::shopkeeper_and_clipboard::{
    SingleChunkPeelAssignment, plan_shopkeeper_upkeep_shift_v10,
};
use crate::structural_shoring::{StructuralShoringReport, analyze_workspace_structural_shoring};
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
    Station2ShellQolPolish {
        target_leaf_file: String,
    },
    StagedRndIntakeBite {
        cartridge_id: String,
        bite_id: String,
        target_dest_file: String,
        bite_prompt: String,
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
            Self::Station2CagedDocAndClarity { .. } | Self::Station2ShellQolPolish { .. } => 1,
            Self::Station3OutsideWallStressTest { .. } => 1,
            Self::ShopkeeperSpokePeel { .. } => 1,
            Self::StagedRndIntakeBite { .. }
            | Self::BatonTicket { .. }
            | Self::TwinMirrorSync { .. } => MAX_ATTEMPTS_PER_SLICE.min(2),
        }
    }

    pub fn required_station(&self) -> StationRole {
        match self {
            Self::Station1XRayShoringRefresh { .. } => StationRole::Station1XRayScout,
            Self::Station2CagedDocAndClarity { .. } | Self::Station2ShellQolPolish { .. } => {
                StationRole::Station2CagedDocClerk
            }
            Self::Station3OutsideWallStressTest { .. } => {
                StationRole::Station3OutsideWallStressTester
            }
            Self::StagedRndIntakeBite { .. }
            | Self::BatonTicket { .. }
            | Self::TwinMirrorSync { .. }
            | Self::ShopkeeperSpokePeel { .. } => StationRole::Station4MasterArchitectSurgeon,
        }
    }

    pub fn primary_target_path(&self) -> String {
        match self {
            Self::Station1XRayShoringRefresh { .. } => "craft-rig/SHORED_ROOMS.json".to_string(),
            Self::Station2CagedDocAndClarity { target_file, .. } => target_file.clone(),
            Self::Station2ShellQolPolish { target_leaf_file } => target_leaf_file.clone(),
            Self::StagedRndIntakeBite {
                target_dest_file, ..
            } => target_dest_file.clone(),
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
            if repo_root
                .join(crate::upstream_qol_scout::UPSTREAM_REFERENCE_DIGEST_REL)
                .exists()
            {
                for leaf in &cfg.qol_leaf_files {
                    if !completed_station_paths.contains(leaf) && repo_root.join(leaf).exists() {
                        return Some((
                            AutopilotWorkUnit::Station2ShellQolPolish {
                                target_leaf_file: leaf.clone(),
                            },
                            shoring,
                        ));
                    }
                }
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
            let intake_root =
                repo_root.join(crate::rnd_intake_cartridge::INTAKE_CARTRIDGES_DIR_REL);
            if let Ok(rd) = fs::read_dir(&intake_root) {
                for entry in rd.flatten() {
                    if let Some(cid) = entry.file_name().to_str()
                        && let Ok(Some((bite, prompt))) =
                            crate::rnd_intake_cartridge::build_next_pending_bite_prompt(
                                repo_root, cid,
                            )
                        && !completed_station_paths.contains(&format!("{cid}::{}", bite.bite_id))
                    {
                        return Some((
                            AutopilotWorkUnit::StagedRndIntakeBite {
                                cartridge_id: cid.to_string(),
                                bite_id: bite.bite_id,
                                target_dest_file: bite.target_dest_file,
                                bite_prompt: prompt,
                            },
                            shoring,
                        ));
                    }
                }
            }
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

pub(crate) fn append_exposed_bug_ticket_for_carbon(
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

pub(crate) fn mark_baton_card_closed(repo_root: &Path, card_id: &str) {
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

pub(crate) fn invoke_self_subcommand(repo_root: &Path, sub_args: &[&str]) {
    if let Ok(exe) = env::current_exe() {
        let _ = Command::new(exe)
            .current_dir(repo_root)
            .args(sub_args)
            .status();
    }
}

pub use crate::autopilot_shift_exec::*;
