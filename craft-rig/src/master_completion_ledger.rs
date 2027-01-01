// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Project-Agnostic Master Completion Ledger, 227-Receipt Reconciler, Locked-Oracle Verifier,
//! Structural-Shoring Debt Filter, Continuous 1-Hour (`< 4 GiB` RAM) Next-Bite Selector, and
//! Mandatory Hourly `SESSION_REPORT.md` Writer (`v1.0.0`).

use crate::config_and_json::{extract_json_string, extract_json_string_array};
use crate::honest_readiness_thermometer::{
    HonestThermometerSummary, probe_live_workspace_honest_thermometer,
};
use crate::sha256::sha256_hex;
use crate::structural_shoring::StructuralShoringReport;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Non-zero exit status returned whenever `verify-green` saves an incomplete `210s` slice checkpoint.
/// Prevents automated workers from mistaking a mid-build checkpoint for a full green verification seal.
pub const EXIT_CODE_PARTIAL_SLICE_INCOMPLETE: u8 = 75;

/// Soft warning ceiling (`3,584 MiB` used out of `4,096 MiB` session budget) where caches are swept.
pub const STRICT_FOUR_GIB_BUDGET_MIB: usize = 4096;

/// Default project-agnostic LLM documentation mirror pairs used when `twin_mirror_pairs` is empty.
pub const DEFAULT_AGNOSTIC_DOC_TWIN_PAIRS: [(&str, &str); 2] = [
    ("llms.txt", "docs/llms.txt"),
    ("llms-full.txt", "docs/llms-full.txt"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OversizedFileDebtItem {
    pub rel_path: String,
    pub line_count: usize,
    pub target_ceiling: usize,
    pub is_tracked_in_grandfathered_budgets: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TwinDivergenceItem {
    pub left_path: String,
    pub left_lines: usize,
    pub right_path: String,
    pub right_lines: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContinuousPhaseAssignment {
    Phase1ImmediateRedLineFix {
        violations: usize,
        summary: String,
    },
    Phase2ActiveTicketOrPatrolDrain {
        open_tickets: usize,
        unread_rooms: usize,
        summary: String,
    },
    Phase3TwinCrateParitySync {
        pairs: Vec<TwinDivergenceItem>,
        summary: String,
    },
    Phase4VerifiedCrateHardening {
        crate_dir: String,
        hardened_done: usize,
        hardened_total: usize,
        summary: String,
    },
    Phase5MultiSpokeMonolithBurnDown {
        batch_targets: Vec<OversizedFileDebtItem>,
        total_oversized_remaining: usize,
        summary: String,
    },
    Phase6SupersededOrphanAssetCleanup {
        orphan_paths: Vec<String>,
        summary: String,
    },
    Phase7FullNativeVerificationSeal {
        dirty_reason: String,
    },
    ZeroDebtComplete,
}

impl ContinuousPhaseAssignment {
    pub fn short_label(&self) -> String {
        match self {
            Self::Phase1ImmediateRedLineFix { summary, .. } => summary.clone(),
            Self::Phase2ActiveTicketOrPatrolDrain { summary, .. } => summary.clone(),
            Self::Phase3TwinCrateParitySync { summary, .. } => summary.clone(),
            Self::Phase4VerifiedCrateHardening { summary, .. } => summary.clone(),
            Self::Phase5MultiSpokeMonolithBurnDown { summary, .. } => summary.clone(),
            Self::Phase6SupersededOrphanAssetCleanup { summary, .. } => summary.clone(),
            Self::Phase7FullNativeVerificationSeal { dirty_reason } => {
                format!("Run full native compile & test seal ({dirty_reason})")
            }
            Self::ZeroDebtComplete => {
                "100.0% ZERO-DEBT CONVERGED (0 stateful monoliths, 0 drift, 0 tickets, full native seal)"
                    .to_string()
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MasterCompletionReport {
    pub archived_patrol_receipt_count: usize,
    pub closed_baton_ticket_count: usize,
    pub active_open_tickets: usize,
    pub unread_400l_rooms: usize,
    pub discipline_and_ui_violations: usize,
    pub dead_code_candidates: usize,
    pub hardened_done: usize,
    pub hardened_total: usize,
    pub clean_files_at_or_below_soft_warn: usize,
    pub certified_shored_over_ceiling_count: usize,
    pub oversized_files: Vec<OversizedFileDebtItem>,
    pub synced_twin_pairs_count: usize,
    pub twin_divergences: Vec<TwinDivergenceItem>,
    pub orphan_duplicate_assets: Vec<String>,
    pub seal_verified_full_native: bool,
    pub deferred_gui_count: usize,
    pub completed_work_units: usize,
    pub total_work_units: usize,
    pub completion_percent_tenths: u32,
    pub remaining_action_items_total: usize,
    pub estimated_one_hour_shifts_remaining: usize,
    pub next_continuous_phase: ContinuousPhaseAssignment,
    pub honest_gates: Option<HonestThermometerSummary>,
}

impl MasterCompletionReport {
    pub fn completion_percent_display(&self) -> String {
        format!(
            "{}.{}%",
            self.completion_percent_tenths / 10,
            self.completion_percent_tenths % 10
        )
    }

    pub fn ascii_progress_bar(&self, width: usize) -> String {
        let safe_w = width.clamp(10, 40);
        let filled = ((self.completion_percent_tenths as usize) * safe_w / 1000).min(safe_w);
        let mut bar = String::with_capacity(safe_w + 2);
        bar.push('[');
        for idx in 0..safe_w {
            if idx < filled {
                bar.push('#');
            } else {
                bar.push('-');
            }
        }
        bar.push(']');
        bar
    }

    pub fn prompt_progress_header(&self) -> String {
        format!(
            "[MASTER PROGRESS: {} {} ({}/{} units) | REMAINING DEBT: {} items (stateful_monoliths={}, certified_shored={}, twin_drift={}, open_tickets={}, unhardened_crates={}) | EST. 1-HOUR (<4 GiB) SHIFTS TO 100% CLEAN: {} | ARCHIVED PATROL RECEIPTS: {} sealed]",
            self.ascii_progress_bar(20),
            self.completion_percent_display(),
            self.completed_work_units,
            self.total_work_units,
            self.remaining_action_items_total,
            self.oversized_files.len(),
            self.certified_shored_over_ceiling_count,
            self.twin_divergences.len(),
            self.active_open_tickets,
            self.hardened_total.saturating_sub(self.hardened_done),
            self.estimated_one_hour_shifts_remaining,
            self.archived_patrol_receipt_count
        )
    }
}

fn json_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out
}

fn normalize_llms_prefix(rel: &str, text: &str) -> String {
    if !rel.ends_with(".txt") {
        return text.to_string();
    }
    text.replace("](../", "](")
        .replace("](docs/", "](")
        .replace("`../LICENSE`", "`LICENSE`")
}

/// Counts historical `docs/patrol_checkpoints/*.json` patrol-proof receipt files so legacy
/// inspection receipts are clearly separated from live open `FLEET_BATON.json` tickets.
pub fn count_archived_patrol_receipts(repo_root: &Path) -> usize {
    crate::patrol_receipt_compactor::count_total_archived_patrol_receipts(repo_root)
}

/// Counts `"status": "fixed"` / `"closed"` historical cards across `COMPACTED_PATROL_LEDGER.json`
/// and any newly closed cards in `docs/FLEET_BATON.json` so pruning closed cards from
/// `FLEET_BATON.json` never reduces historical ticket-closure credit.
pub fn count_closed_baton_tickets(repo_root: &Path) -> usize {
    let mut compacted_ids =
        crate::patrol_receipt_compactor::read_compacted_closed_card_ids(repo_root);
    let Ok(raw) = fs::read_to_string(repo_root.join("docs/FLEET_BATON.json")) else {
        return compacted_ids.len();
    };
    if compacted_ids.is_empty() {
        return raw.matches("\"status\": \"fixed\"").count()
            + raw.matches("\"status\":\"fixed\"").count()
            + raw.matches("\"status\": \"closed\"").count()
            + raw.matches("\"status\":\"closed\"").count();
    }
    let unkeyed =
        crate::discipline_compiler::harvest_closed_ids_from_baton_queues(&raw, &mut compacted_ids);
    compacted_ids.len() + unkeyed
}

/// Scans `craft-rig/src` line counts so the build rig holds every `craft-rig` source file to the
/// exact same `<= 1,200`-line standard enforced across the rest of the workspace.
pub fn collect_craft_rig_self_line_counts(repo_root: &Path) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    let dir = repo_root.join("craft-rig/src");
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.extension().and_then(|e| e.to_str()) == Some("rs")
            && let Ok(raw) = fs::read_to_string(&p)
            && let Ok(rel) = p.strip_prefix(repo_root)
        {
            out.insert(
                rel.to_string_lossy().replace('\\', "/"),
                raw.lines().count(),
            );
        }
    }
    out
}

/// Project-agnostic twin-file mirror divergence scanner reading configured `twin_pairs` from
/// `craft-rig.json` (or `DEFAULT_AGNOSTIC_DOC_TWIN_PAIRS` when `twin_pairs` is empty).
pub fn scan_twin_divergences_for_pairs(
    repo_root: &Path,
    twin_pairs: &[(String, String)],
) -> (usize, Vec<TwinDivergenceItem>) {
    let fallback: Vec<(String, String)> = DEFAULT_AGNOSTIC_DOC_TWIN_PAIRS
        .iter()
        .map(|(l, r)| ((*l).to_string(), (*r).to_string()))
        .collect();
    let active_pairs = if twin_pairs.is_empty() {
        fallback.as_slice()
    } else {
        twin_pairs
    };

    let mut synced = 0_usize;
    let mut drifted = Vec::new();
    for (left_rel, right_rel) in active_pairs {
        let left_full = repo_root.join(left_rel);
        let right_full = repo_root.join(right_rel);
        if let (Ok(left_raw), Ok(right_raw)) = (
            fs::read_to_string(&left_full),
            fs::read_to_string(&right_full),
        ) {
            let left_norm = if left_rel.starts_with("llms") {
                normalize_llms_prefix(left_rel, &left_raw)
            } else {
                left_raw.clone()
            };
            let right_norm = if right_rel.starts_with("docs/llms") {
                normalize_llms_prefix(right_rel, &right_raw)
            } else {
                right_raw.clone()
            };
            if sha256_hex(left_norm.as_bytes()) == sha256_hex(right_norm.as_bytes()) {
                synced += 1;
            } else {
                drifted.push(TwinDivergenceItem {
                    left_path: left_rel.clone(),
                    left_lines: left_raw.lines().count(),
                    right_path: right_rel.clone(),
                    right_lines: right_raw.lines().count(),
                });
            }
        }
    }
    (synced, drifted)
}

/// Backward-compatible entry point delegating to `scan_twin_divergences_for_pairs`.
pub fn scan_twin_divergences(repo_root: &Path) -> (usize, Vec<TwinDivergenceItem>) {
    scan_twin_divergences_for_pairs(repo_root, &[])
}

pub struct MasterLedgerInputs<'a> {
    pub repo_root: &'a Path,
    pub workspace_line_counts: &'a BTreeMap<String, usize>,
    pub soft_warn_lines: usize,
    pub grandfathered_budgets: &'a BTreeMap<String, usize>,
    pub active_open_tickets: usize,
    pub unread_400l_rooms: usize,
    pub discipline_and_ui_violations: usize,
    pub dead_code_candidates: usize,
    pub hardened_done: usize,
    pub hardened_total: usize,
    pub next_unhardened_crate: Option<&'a str>,
    pub unverified_seal_reason: Option<&'a str>,
    pub deferred_gui_count: usize,
    pub recently_peeled_files: &'a [String],
}

/// Backward-compatible `v0.9` entry point (without structural shoring filter).
pub fn compute_master_completion_report(inp: &MasterLedgerInputs<'_>) -> MasterCompletionReport {
    compute_master_completion_report_v10(inp, &[], &[], None)
}

/// `v1.0.0` Structural-Shoring-aware Master Completion Calculator:
/// - Retires `ZeroLoadTestSuite`, `ProductionCleanWithBottomTests`, and
///   `CertifiedStatelessOrBorderlineSound` files from monolith excavation debt so lighter models
///   never touch structurally harmless test suites or pure-math catalogs.
/// - Isolates strictly `TrueStatefulMonolith` files (`prod_lines > soft_warn + 120` and
///   `&mut self > 0`) for Station 4 (`gemini-4-carbon`) outside-in excavation.
pub fn compute_master_completion_report_v10(
    inp: &MasterLedgerInputs<'_>,
    twin_pairs: &[(String, String)],
    configured_orphan_assets: &[String],
    shoring: Option<&StructuralShoringReport>,
) -> MasterCompletionReport {
    let archived_patrol_receipt_count = count_archived_patrol_receipts(inp.repo_root);
    let closed_baton_ticket_count = count_closed_baton_tickets(inp.repo_root);

    let mut combined_counts = inp.workspace_line_counts.clone();
    for (rig_rel, rig_lines) in collect_craft_rig_self_line_counts(inp.repo_root) {
        combined_counts.insert(rig_rel, rig_lines);
    }

    let mut clean_files = 0_usize;
    let mut certified_shored_over_ceiling_count = 0_usize;
    let mut oversized_files = Vec::new();
    for (rel_path, &line_count) in &combined_counts {
        if line_count <= inp.soft_warn_lines {
            clean_files += 1;
        } else if shoring.is_some_and(|s| s.is_file_certified_sound(rel_path)) {
            clean_files += 1;
            certified_shored_over_ceiling_count += 1;
        } else {
            let tracked = inp.grandfathered_budgets.contains_key(rel_path);
            oversized_files.push(OversizedFileDebtItem {
                rel_path: rel_path.clone(),
                line_count,
                target_ceiling: inp.soft_warn_lines,
                is_tracked_in_grandfathered_budgets: tracked,
            });
        }
    }
    oversized_files.sort_by(|a, b| {
        b.line_count
            .cmp(&a.line_count)
            .then_with(|| a.rel_path.cmp(&b.rel_path))
    });

    let (synced_twin_pairs_count, twin_divergences) =
        scan_twin_divergences_for_pairs(inp.repo_root, twin_pairs);

    let mut orphan_duplicate_assets = Vec::new();
    for rel in configured_orphan_assets {
        if inp
            .repo_root
            .join(rel.trim().trim_start_matches("./"))
            .exists()
        {
            orphan_duplicate_assets.push(rel.clone());
        }
    }

    let unhardened_remaining = inp.hardened_total.saturating_sub(inp.hardened_done);
    let seal_verified_full_native =
        inp.unverified_seal_reason.is_none() && inp.deferred_gui_count == 0;
    let seal_debt = usize::from(!seal_verified_full_native);

    let remaining_action_items_total = inp.discipline_and_ui_violations
        + inp.active_open_tickets
        + inp.unread_400l_rooms
        + inp.dead_code_candidates
        + unhardened_remaining
        + twin_divergences.len()
        + oversized_files.len()
        + orphan_duplicate_assets.len()
        + seal_debt;

    let completed_work_units = clean_files
        + inp.hardened_done
        + synced_twin_pairs_count
        + closed_baton_ticket_count
        + usize::from(seal_verified_full_native);

    let total_work_units = (completed_work_units + remaining_action_items_total).max(1);
    let honest_gates = probe_live_workspace_honest_thermometer(
        inp.repo_root,
        inp.workspace_line_counts,
        oversized_files.len(),
        inp.discipline_and_ui_violations,
        closed_baton_ticket_count,
        inp.active_open_tickets,
    );

    let (completion_percent_tenths, estimated_one_hour_shifts_remaining) = if let Some(hg) =
        &honest_gates
    {
        (
            hg.honest_completion_tenths,
            hg.estimated_shifts_to_pre_sensory_cap
                .max(usize::from(remaining_action_items_total > 0)),
        )
    } else {
        let raw_tenths = ((completed_work_units as u64) * 1000 / (total_work_units as u64)) as u32;
        let legacy_tenths = if remaining_action_items_total == 0 {
            1000
        } else {
            raw_tenths.min(999)
        };
        let estimated_work_minutes = inp.discipline_and_ui_violations * 5
            + inp.active_open_tickets * 5
            + inp.unread_400l_rooms * 2
            + inp.dead_code_candidates * 2
            + unhardened_remaining * 8
            + twin_divergences.len() * 5
            + oversized_files.len() * 7
            + orphan_duplicate_assets.len() * 2
            + seal_debt * 6;
        let legacy_shifts = if remaining_action_items_total == 0 {
            0
        } else {
            estimated_work_minutes.max(1).div_ceil(48)
        };
        (legacy_tenths, legacy_shifts)
    };

    let next_continuous_phase = select_next_continuous_phase(
        inp,
        &oversized_files,
        &twin_divergences,
        &orphan_duplicate_assets,
        seal_verified_full_native,
    );

    MasterCompletionReport {
        archived_patrol_receipt_count,
        closed_baton_ticket_count,
        active_open_tickets: inp.active_open_tickets,
        unread_400l_rooms: inp.unread_400l_rooms,
        discipline_and_ui_violations: inp.discipline_and_ui_violations,
        dead_code_candidates: inp.dead_code_candidates,
        hardened_done: inp.hardened_done,
        hardened_total: inp.hardened_total,
        clean_files_at_or_below_soft_warn: clean_files,
        certified_shored_over_ceiling_count,
        oversized_files,
        synced_twin_pairs_count,
        twin_divergences,
        orphan_duplicate_assets,
        seal_verified_full_native,
        deferred_gui_count: inp.deferred_gui_count,
        completed_work_units,
        total_work_units,
        completion_percent_tenths,
        remaining_action_items_total,
        estimated_one_hour_shifts_remaining,
        next_continuous_phase,
        honest_gates,
    }
}

fn select_next_continuous_phase(
    inp: &MasterLedgerInputs<'_>,
    oversized_files: &[OversizedFileDebtItem],
    twin_divergences: &[TwinDivergenceItem],
    orphan_assets: &[String],
    seal_verified_full_native: bool,
) -> ContinuousPhaseAssignment {
    if inp.discipline_and_ui_violations > 0 {
        return ContinuousPhaseAssignment::Phase1ImmediateRedLineFix {
            violations: inp.discipline_and_ui_violations,
            summary: format!(
                "Phase 1: Repair {} discipline / UI contract violation(s)",
                inp.discipline_and_ui_violations
            ),
        };
    }
    if inp.active_open_tickets > 0 || inp.unread_400l_rooms > 0 {
        return ContinuousPhaseAssignment::Phase2ActiveTicketOrPatrolDrain {
            open_tickets: inp.active_open_tickets,
            unread_rooms: inp.unread_400l_rooms,
            summary: format!(
                "Phase 2: Clear {} open FLEET_BATON ticket(s) & {} unread 400L room(s)",
                inp.active_open_tickets, inp.unread_400l_rooms
            ),
        };
    }
    if let Some(cr) = inp.next_unhardened_crate {
        return ContinuousPhaseAssignment::Phase4VerifiedCrateHardening {
            crate_dir: cr.to_string(),
            hardened_done: inp.hardened_done,
            hardened_total: inp.hardened_total,
            summary: format!(
                "Phase 4: Compile, test & harden `{cr}` ({}/{})",
                inp.hardened_done, inp.hardened_total
            ),
        };
    }
    if !twin_divergences.is_empty() {
        let slice: Vec<TwinDivergenceItem> = twin_divergences.iter().take(3).cloned().collect();
        return ContinuousPhaseAssignment::Phase3TwinCrateParitySync {
            summary: format!(
                "Phase 3 (Station 4 Carbon-Only): Synchronize {} out-of-sync twin pair(s) (starting with `{}`)",
                twin_divergences.len(),
                slice[0].left_path
            ),
            pairs: slice,
        };
    }
    if !oversized_files.is_empty() {
        let mut batch: Vec<OversizedFileDebtItem> = oversized_files
            .iter()
            .filter(|item| !inp.recently_peeled_files.contains(&item.rel_path))
            .take(3)
            .cloned()
            .collect();
        if batch.is_empty() {
            batch = oversized_files.iter().take(3).cloned().collect();
        }
        return ContinuousPhaseAssignment::Phase5MultiSpokeMonolithBurnDown {
            summary: format!(
                "Phase 5 (Station 4 Carbon-Only Outside-In): Excavate {} stateful monolith(s) (`{}` at {}L; {} Red-Tagged remaining, One-Strike Bailout active)",
                batch.len(),
                batch[0].rel_path,
                batch[0].line_count,
                oversized_files.len()
            ),
            batch_targets: batch,
            total_oversized_remaining: oversized_files.len(),
        };
    }
    if !orphan_assets.is_empty() {
        return ContinuousPhaseAssignment::Phase6SupersededOrphanAssetCleanup {
            summary: format!(
                "Phase 6: Remove {} superseded duplicate asset copy/copies",
                orphan_assets.len()
            ),
            orphan_paths: orphan_assets.to_vec(),
        };
    }
    if !seal_verified_full_native {
        let why = inp
            .unverified_seal_reason
            .unwrap_or("native GUI deferred or unsealed")
            .to_string();
        return ContinuousPhaseAssignment::Phase7FullNativeVerificationSeal { dirty_reason: why };
    }
    ContinuousPhaseAssignment::ZeroDebtComplete
}

/// Computes the combined SHA-256 digest of `oracle_anchor_files`.
pub fn compute_live_oracle_sha256(repo_root: &Path, oracle_anchor_files: &[String]) -> String {
    let mut buf = Vec::new();
    for rel in oracle_anchor_files {
        let p = repo_root.join(rel);
        if let Ok(bytes) = fs::read(&p) {
            buf.extend_from_slice(rel.as_bytes());
            buf.extend_from_slice(&bytes);
        }
    }
    sha256_hex(&buf)
}

/// Writes `craft-rig/ORACLE_LOCK.json` after an authorized `reseal-hashes` or `lock-oracle` command.
pub fn write_oracle_lock_file(
    repo_root: &Path,
    oracle_anchor_files: &[String],
) -> Result<String, String> {
    let digest = compute_live_oracle_sha256(repo_root, oracle_anchor_files);
    let lock_path = repo_root.join("craft-rig/ORACLE_LOCK.json");
    if let Some(parent) = lock_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let anchors_json: Vec<String> = oracle_anchor_files
        .iter()
        .map(|a| format!("\"{}\"", json_escape(a)))
        .collect();
    let body = format!(
        "{{\n  \"schema_version\": 1,\n  \"locked_oracle_sha256\": \"{digest}\",\n  \"anchor_files\": [{}]\n}}\n",
        anchors_json.join(", ")
    );
    fs::write(&lock_path, body.as_bytes()).map_err(|e| e.to_string())?;
    Ok(digest)
}

/// Reads `locked_oracle_sha256` from `craft-rig/ORACLE_LOCK.json` so `verify-green` never performs
/// a tautological self-comparison (`&live_oracle == &live_oracle`).
pub fn read_locked_oracle_sha256(repo_root: &Path) -> Option<String> {
    let raw = fs::read_to_string(repo_root.join("craft-rig/ORACLE_LOCK.json")).ok()?;
    let sha = extract_json_string(&raw, "locked_oracle_sha256")?;
    if sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(sha)
    } else {
        None
    }
}

/// Loads `recently_peeled_files` rotation queue from `craft-rig/MASTER_COMPLETION_LEDGER.json`.
pub fn load_recently_peeled_rotation(repo_root: &Path) -> Vec<String> {
    let Ok(raw) = fs::read_to_string(repo_root.join("craft-rig/MASTER_COMPLETION_LEDGER.json"))
    else {
        return Vec::new();
    };
    extract_json_string_array(&raw, "recently_peeled_files")
}

/// Persists `craft-rig/MASTER_COMPLETION_LEDGER.json` and `craft-rig/SESSION_REPORT.md` so every
/// ~1-hour (`< 4 GiB` RAM) session leaves an auditable, human-readable progress report on disk.
pub fn write_master_ledger_and_hourly_session_report(
    repo_root: &Path,
    rep: &MasterCompletionReport,
    elapsed_secs: u64,
    target_secs: u64,
    mem_avail_mib: usize,
    mem_total_mib: usize,
    recently_peeled: &[String],
) -> Result<(), String> {
    let rig_dir = repo_root.join("craft-rig");
    fs::create_dir_all(&rig_dir).map_err(|e| e.to_string())?;

    let peeled_json: Vec<String> = recently_peeled
        .iter()
        .take(24)
        .map(|p| format!("\"{}\"", json_escape(p)))
        .collect();
    let top_oversized_json: Vec<String> = rep
        .oversized_files
        .iter()
        .take(15)
        .map(|o| {
            format!(
                "    {{\"path\": \"{}\", \"lines\": {}, \"target\": {}, \"budget_tracked\": {}}}",
                json_escape(&o.rel_path),
                o.line_count,
                o.target_ceiling,
                o.is_tracked_in_grandfathered_budgets
            )
        })
        .collect();
    let drift_json: Vec<String> = rep
        .twin_divergences
        .iter()
        .map(|d| {
            format!(
                "    {{\"left\": \"{}\", \"left_lines\": {}, \"right\": \"{}\", \"right_lines\": {}}}",
                json_escape(&d.left_path),
                d.left_lines,
                json_escape(&d.right_path),
                d.right_lines
            )
        })
        .collect();

    let total_twin_pairs = rep.synced_twin_pairs_count + rep.twin_divergences.len();

    let ledger_json = format!(
        "{{\n  \"schema_version\": 2,\n  \"completion_percent_tenths\": {},\n  \"completion_display\": \"{}\",\n  \"completed_work_units\": {},\n  \"total_work_units\": {},\n  \"remaining_action_items_total\": {},\n  \"estimated_one_hour_shifts_remaining\": {},\n  \"archived_historical_patrol_receipts\": {},\n  \"closed_baton_tickets\": {},\n  \"active_open_tickets\": {},\n  \"certified_shored_over_ceiling_count\": {},\n  \"oversized_files_over_1200_count\": {},\n  \"twin_divergence_pairs_count\": {},\n  \"orphan_duplicate_assets_count\": {},\n  \"hardened_crates_done\": {},\n  \"hardened_crates_total\": {},\n  \"seal_verified_full_native\": {},\n  \"next_continuous_phase\": \"{}\",\n  \"recently_peeled_files\": [{}],\n  \"top_oversized_files\": [\n{}\n  ],\n  \"twin_divergences\": [\n{}\n  ]{}\n}}\n",
        rep.completion_percent_tenths,
        rep.completion_percent_display(),
        rep.completed_work_units,
        rep.total_work_units,
        rep.remaining_action_items_total,
        rep.estimated_one_hour_shifts_remaining,
        rep.archived_patrol_receipt_count,
        rep.closed_baton_ticket_count,
        rep.active_open_tickets,
        rep.certified_shored_over_ceiling_count,
        rep.oversized_files.len(),
        rep.twin_divergences.len(),
        rep.orphan_duplicate_assets.len(),
        rep.hardened_done,
        rep.hardened_total,
        rep.seal_verified_full_native,
        json_escape(&rep.next_continuous_phase.short_label()),
        peeled_json.join(", "),
        top_oversized_json.join(",\n"),
        drift_json.join(",\n"),
        rep.honest_gates
            .as_ref()
            .map(|hg| format!(",\n{}", hg.render_json_fragment()))
            .unwrap_or_default()
    );
    fs::write(
        rig_dir.join("MASTER_COMPLETION_LEDGER.json"),
        ledger_json.as_bytes(),
    )
    .map_err(|e| e.to_string())?;

    let mem_used_mib = mem_total_mib.saturating_sub(mem_avail_mib);
    let ram_budget_ok = mem_used_mib <= STRICT_FOUR_GIB_BUDGET_MIB;
    let seal_truth = if rep.seal_verified_full_native {
        "100% FULL NATIVE RUST + EGUI 0.36 COMPILED & TESTED GREEN"
    } else if rep.deferred_gui_count > 0 {
        "PARTIAL HEADLESS SEAL ONLY (NATIVE GUI SKIPPED — DO NOT REPORT FULL GREEN)"
    } else {
        "PENDING FULL COMPILE & TEST SEAL (DO NOT REPORT GREEN YET)"
    };

    let mut md = String::with_capacity(4096);
    md.push_str("# CraftRig v1.0 Four-Station Factory & Master Completion Report\n\n");
    md.push_str("- **Primary Objective**: Reach 100.0% Zero-Debt Convergence across all Rust crates and native `egui 0.36` desktop targets under `< 4 GiB` RAM.\n");
    md.push_str(&format!(
        "- **Master Progress**: `{}` **{}** (`{}` / `{}` verified work units complete)\n",
        rep.ascii_progress_bar(24),
        rep.completion_percent_display(),
        rep.completed_work_units,
        rep.total_work_units
    ));
    if let Some(hg) = &rep.honest_gates {
        md.push_str(&format!(
            "- **Five-Gate Bayesian Readiness**: `{}`\n",
            hg.format_five_gate_status_line()
        ));
        md.push_str(&format!(
            "- **Bayesian Multi-Pass Ticket & Rescan Scope**: `{}`\n",
            hg.format_bayesian_projection_line(rep.active_open_tickets)
        ));
    }
    md.push_str(&format!(
        "- **Estimated Time to 100% Clean**: **`{}` one-hour shift(s)** remaining (`~55-60 min` each under `< 4 GiB` RAM)\n",
        rep.estimated_one_hour_shifts_remaining
    ));
    md.push_str(&format!(
        "- **Session Clock & Memory Budget**: `{}m {:02}s` elapsed / `{}m` target | RAM Used `~{} MiB` (Available `{} / {} MiB`, `< 4,096 MiB` discipline: `{}`)\n",
        elapsed_secs / 60,
        elapsed_secs % 60,
        target_secs / 60,
        mem_used_mib,
        mem_avail_mib,
        mem_total_mib,
        if ram_budget_ok { "WITHIN_4GIB_CAP" } else { "RUN_PRUNE_CACHES" }
    ));
    md.push_str(&format!("- **True Build Seal Status**: `{seal_truth}`\n\n"));

    md.push_str("## What Is Completed So Far\n\n");
    md.push_str(&format!(
        "- **Crates Hardened & Test-Verified at HEAD**: `{}` / `{}`\n",
        rep.hardened_done, rep.hardened_total
    ));
    md.push_str(&format!(
        "- **Structurally Sound Rust Files**: `{}` verified files (including `{}` certified test/stateless/shored modules in `craft-rig/SHORED_ROOMS.json`)\n",
        rep.clean_files_at_or_below_soft_warn, rep.certified_shored_over_ceiling_count
    ));
    md.push_str(&format!(
        "- **Synchronized Twin-File Mirrors**: `{}` / `{}` pairs byte-aligned\n",
        rep.synced_twin_pairs_count, total_twin_pairs
    ));
    md.push_str(&format!(
        "- **Ticket & Patrol Accounting**: `{}` closed `FLEET_BATON.json` tickets + `{}` archived historical patrol receipts in `docs/patrol_checkpoints/` (reconciled & sealed; `{}` active open tickets)\n\n",
        rep.closed_baton_ticket_count, rep.archived_patrol_receipt_count, rep.active_open_tickets
    ));

    md.push_str("## Exact Remaining Backlog To Reach 100.0% Clean\n\n");
    md.push_str(&format!(
        "- **Next Continuous Machine Assignment**: `{}`\n",
        rep.next_continuous_phase.short_label()
    ));
    md.push_str(&format!(
        "- **Discipline / UI Violations**: `{}` | **Unread 400L Rooms**: `{}` | **Dead-Code Candidates**: `{}`\n",
        rep.discipline_and_ui_violations, rep.unread_400l_rooms, rep.dead_code_candidates
    ));
    md.push_str(&format!(
        "- **Out-of-Sync Twin Mirrors (Station 4 Carbon-Only)**: `{}` pair(s)\n",
        rep.twin_divergences.len()
    ));
    for d in &rep.twin_divergences {
        md.push_str(&format!(
            "  - `{}` (`{}L`) != `{}` (`{}L`)\n",
            d.left_path, d.left_lines, d.right_path, d.right_lines
        ));
    }
    md.push_str(&format!(
        "- **Red-Tagged True Stateful Monoliths (Station 4 Carbon-Only)**: `{}` file(s) remaining\n",
        rep.oversized_files.len()
    ));
    for o in rep.oversized_files.iter().take(10) {
        let tag = if o.is_tracked_in_grandfathered_budgets {
            "tracked budget"
        } else {
            "untracked -> peel outside-in"
        };
        md.push_str(&format!(
            "  - `{}`: `{}L` (`{tag}`)\n",
            o.rel_path, o.line_count
        ));
    }
    if !rep.orphan_duplicate_assets.is_empty() {
        md.push_str(&format!(
            "- **Superseded Duplicate Assets**: `{:?}`\n",
            rep.orphan_duplicate_assets
        ));
    }

    fs::write(rig_dir.join("SESSION_REPORT.md"), md.as_bytes()).map_err(|e| e.to_string())
}
