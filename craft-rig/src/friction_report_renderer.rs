// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.4.0` Merkle-Locked Read-Only Diagnostic Report Renderer (`<= 24 KiB`).
//!
//! Generates `craft-rig/RIG_REFINEMENT_REPORT.md` ONLY when explicitly requested via Menu Slot `[7]`
//! (`craft-rig friction-report`), verifying that the workspace `.rs` Merkle digest before and after
//! execution stays byte-identical (`0` source-code mutations) and organizing logged struggles into
//! a plain-English executive narrative plus a structured Stage-2 R&D chat handoff packet.

use crate::autopilot_runner::collect_repo_rs_sources_lines_and_digests;
use crate::config_and_json::CraftRigRepoConfig;
use crate::cruncher_and_scheduler::PromptMenuEntry;
use crate::friction_telemetry::{
    ByteCliffZone, FrictionClusterSummary, FrictionReceipt, RIG_REFINEMENT_REPORT_REL,
    SAFE_GREEN_FILE_CEILING_BYTES, VIEWER_TRUNCATION_CLIFF_BYTES,
    cluster_receipts_by_engineering_drag, inspect_rs_file_geometry, load_all_friction_receipts,
    now_epoch_secs,
};
use crate::sha256::merkle_tree_hex;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadonlyRefinementReportOutcome {
    pub report_path: PathBuf,
    pub verified_rs_merkle: String,
    pub total_receipts: usize,
    pub cluster_count: usize,
    pub total_drag_seconds: u64,
    pub red_cliff_file_count: usize,
    pub yellow_cliff_file_count: usize,
}

fn plain_english_why_for_kind(cluster: &FrictionClusterSummary) -> String {
    match cluster.dominant_kind.as_str() {
        "CONTAINER_OOM_OR_RESET" => format!(
            "A build or test subprocess vanished mid-run and the container boot identifier changed ({} reset event(s)), which happens when Cargo artifacts spill onto RAM-backed `/tmp` or parallel rustc jobs exceed the 4 GiB container ceiling.",
            cluster.container_resets
        ),
        "VIEWER_BYTE_CLIFF_SUSPECT" | "FAILED_TO_READ" => format!(
            "Target module size reached {} bytes (`{}`), straddling or exceeding the 46,080-byte file-viewer ceiling where unpaged file reads chop off bottom-of-file helpers, `#[path]` attributes, and unit tests.",
            cluster.max_target_bytes, cluster.highest_cliff_zone
        ),
        "WRAPPER_ANCHOR_OR_READ_STALL" | "FAILED_TO_EDIT" =>
            "The outer editor spent turns attempting search-and-replace or file reads without advancing compiled Rust tokens on disk, typically caused by stale anchor lines or partial window reads on a dense file.".to_string(),
        "SEMANTIC_STASIS" =>
            "Raw file bytes changed (comments or whitespace tweaks) while compiled Rust code tokens stayed identical across consecutive failed checks, signaling a stalled edit loop.".to_string(),
        s if s.starts_with("TOKEN_HASH_OSCILLATION") =>
            "Compiled Rust tokens cycled back to an earlier hash (`A -> B -> A` or `A -> B -> C -> A`), showing the model tried an edit, hit a compiler error, and reverted into an earlier broken state.".to_string(),
        "TMPFS_TARGET_REDIRECTED" =>
            "An external command pointed `CARGO_TARGET_DIR` at RAM-backed `/tmp`; CraftRig intercepted and redirected build outputs onto disk-backed `/var/tmp` before RAM exhaustion could occur.".to_string(),
        _ =>
            "A compile, Clippy, test, or outer-tool command exited non-zero outside the benign-exit allowlist and required retry work before the verification gate turned green.".to_string(),
    }
}

/// Generates `craft-rig/RIG_REFINEMENT_REPORT.md` under a strict `.rs` Merkle read-only lock.
pub fn generate_readonly_rig_refinement_report(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> Result<ReadonlyRefinementReportOutcome, String> {
    let scan_roots = if cfg.scan_roots.is_empty() {
        vec!["craft-rig/src".to_string()]
    } else {
        cfg.scan_roots.clone()
    };
    let (raw_before, _, digests_before) =
        collect_repo_rs_sources_lines_and_digests(repo_root, &scan_roots);
    let sha_only_before: BTreeMap<String, String> = digests_before
        .into_iter()
        .map(|(k, (sha, _))| (k, sha))
        .collect();
    let merkle_before = merkle_tree_hex(&sha_only_before);

    let mut red_files = Vec::new();
    let mut yellow_files = Vec::new();
    for (rel, src) in &raw_before {
        let geom = inspect_rs_file_geometry(rel, src);
        match geom.cliff_zone {
            ByteCliffZone::RedTruncationCliff => red_files.push(geom),
            ByteCliffZone::YellowNearCliff => yellow_files.push(geom),
            ByteCliffZone::GreenSafe => {}
        }
    }
    red_files.sort_by_key(|a| std::cmp::Reverse(a.total_bytes));
    yellow_files.sort_by_key(|a| std::cmp::Reverse(a.total_bytes));

    let receipts: Vec<FrictionReceipt> = load_all_friction_receipts(repo_root);
    let clusters = cluster_receipts_by_engineering_drag(&receipts);
    let total_drag: u64 = clusters.iter().map(|c| c.total_drag_seconds).sum();

    let mut per_ticket_counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for r in &receipts {
        if !r.ticket_id.is_empty() {
            let entry = per_ticket_counts
                .entry(r.ticket_id.clone())
                .or_insert((0, 0));
            entry.0 += 1;
            if r.non_progress_strikes > entry.1 {
                entry.1 = r.non_progress_strikes;
            }
        }
    }
    let mut repeat_tickets: Vec<(String, usize, usize)> = per_ticket_counts
        .into_iter()
        .filter(|(_, (cnt, strikes))| *cnt >= 2 || *strikes >= 2)
        .map(|(tid, (cnt, strikes))| (tid, cnt, strikes))
        .collect();
    repeat_tickets.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.1.cmp(&a.1)));

    let mut md = String::with_capacity(8192);
    md.push_str("# CraftRig Stage-1 Read-Only Friction & Self-Refinement Report\n\n");
    md.push_str(&format!(
        "- **Project**: `{}` | **Generated Epoch**: `{}` | **Read-Only `.rs` Merkle Lock**: `{}`\n",
        cfg.project_name,
        now_epoch_secs(),
        &merkle_before[..24.min(merkle_before.len())]
    ));
    md.push_str(&format!(
        "- **Logged Shift Friction Receipts**: `{}` across `{}` distinct bug/interaction cluster(s) | **Total Engineering Drag**: `{}s` (`~{}m {:02}s`)\n",
        receipts.len(),
        clusters.len(),
        total_drag,
        total_drag / 60,
        total_drag % 60
    ));
    md.push_str(&format!(
        "- **Workspace Viewer Byte-Cliff Geometry**: `{}` file(s) `> {} B` (`RED` viewer truncation cliff) | `{}` file(s) `{}..={} B` (`YELLOW` near-cliff hazard)\n\n",
        red_files.len(),
        VIEWER_TRUNCATION_CLIFF_BYTES,
        yellow_files.len(),
        SAFE_GREEN_FILE_CEILING_BYTES + 1,
        VIEWER_TRUNCATION_CLIFF_BYTES
    ));

    md.push_str("## Layer 1 — Plain-English Executive Laundry List (What Happened & Why)\n\n");
    if clusters.is_empty() {
        md.push_str("No non-benign compile errors, outer-wrapper read/edit failures, token-hash oscillations, or container memory resets were recorded in the active receipt ring buffer. Benign exit signals (`exit 75` time-slice yields, negative ripgrep checks, and clean git probes) were filtered automatically. Even on a clean shift, check the Byte-Cliff Geometry hotspot list below before assigning multi-hunk feature edits onto files above 32,000 bytes.\n\n");
    } else {
        for (idx, c) in clusters.iter().enumerate() {
            let reg_badge = if c.has_regression {
                " [KNOWN-PATTERN REGRESSION]"
            } else {
                ""
            };
            md.push_str(&format!(
                "### {}. `{}`{} — Drag `{}s` ({} occurrence(s), {} container reset(s), max strike depth {})\n\n",
                idx + 1,
                c.dominant_kind,
                reg_badge,
                c.total_drag_seconds,
                c.occurrences,
                c.container_resets,
                c.max_strikes
            ));
            md.push_str(&format!(
                "{} Affected ticket(s): `{}`. Target file(s): `{}`. Candidate Stage-2 mechanical defense: `{}`.\n\n",
                plain_english_why_for_kind(c),
                if c.affected_tickets.is_empty() {
                    "NONE".to_string()
                } else {
                    c.affected_tickets.join(", ")
                },
                if c.affected_files.is_empty() {
                    "NONE".to_string()
                } else {
                    c.affected_files.join(", ")
                },
                c.recommended_defense
            ));
        }
    }

    if !repeat_tickets.is_empty() {
        md.push_str(
            "### Repeat-Offender Single-Ticket Hotspots (Rock-Pile Coupling Candidates)\n\n",
        );
        for (tid, cnt, max_st) in &repeat_tickets {
            md.push_str(&format!(
                "- **Ticket `{tid}`**: `{cnt}` friction receipt(s), peak non-progress strike depth `{max_st}` (candidate for Stage-2 per-ticket retry circuit breaker or pre-flight Tier-1 leaf peel).\n"
            ));
        }
        md.push('\n');
    }

    if !red_files.is_empty() || !yellow_files.is_empty() {
        md.push_str("### Proactive File-Geometry Byte-Cliff Watchlist (Top Candidates for Tier-1 Leaf Peels)\n\n");
        for g in red_files.iter().take(8) {
            md.push_str(&format!(
                "- **`{}`** (`RED_TRUNCATION_GT_46080B`): `{} B` across `{} lines` (`use` fan-out `{}`) — unpaged `view_file` reads chop off the bottom `{} B`.\n",
                g.rel_path,
                g.total_bytes,
                g.total_lines,
                g.import_fan_out,
                g.total_bytes.saturating_sub(VIEWER_TRUNCATION_CLIFF_BYTES)
            ));
        }
        for g in yellow_files.iter().take(5) {
            md.push_str(&format!(
                "- **`{}`** (`YELLOW_HAZARD_32KB_TO_46080B`): `{} B` across `{} lines` (`use` fan-out `{}`).\n",
                g.rel_path, g.total_bytes, g.total_lines, g.import_fan_out
            ));
        }
        md.push('\n');
    }

    md.push_str("## Layer 2 — Structured Technical Evidence & Stage-2 Chat R&D Handoff\n\n");
    md.push_str("| Rank | Coarse FNV-1a | Strict Sample FNV-1a | Kind | Drag (s) | Count | Resets | Max Strikes | Defense Class |\n");
    md.push_str("| ---: | :--- | :--- | :--- | ---: | ---: | ---: | ---: | :--- |\n");
    for (idx, c) in clusters.iter().enumerate() {
        md.push_str(&format!(
            "| {} | `{}` | `{}` | `{}` | {} | {} | {} | {} | `{}` |\n",
            idx + 1,
            c.fp_coarse_hex,
            c.fp_strict_sample_hex,
            c.dominant_kind,
            c.total_drag_seconds,
            c.occurrences,
            c.container_resets,
            c.max_strikes,
            c.recommended_defense
        ));
    }
    md.push('\n');

    for (idx, c) in clusters.iter().enumerate() {
        md.push_str(&format!(
            "- **Cluster {} Normalized Signature**: `{}` | **Sample Command**: `{}` | **Sample Diagnostic**: `{}` | **Known Pattern**: `{}` | **Unlock Tuple**: `{}`\n",
            idx + 1,
            c.coarse_template,
            c.sample_command,
            c.sample_diagnostic,
            c.known_pattern_id,
            c.latest_unlock_tuple
        ));
    }
    md.push_str("\n### Copy-Paste Stage-2 Chat R&D Prompt\n\n");
    md.push_str("```text\n");
    md.push_str(&format!(
        "Stage-1 CraftRig Friction Report Summary (rs_merkle={}, receipts={}, clusters={}, total_drag={}s, red_cliff_files={}, yellow_cliff_files={}):\n",
        &merkle_before[..16.min(merkle_before.len())],
        receipts.len(),
        clusters.len(),
        total_drag,
        red_files.len(),
        yellow_files.len()
    ));
    for (idx, c) in clusters.iter().take(6).enumerate() {
        md.push_str(&format!(
            "  {}. kind={} drag={}s count={} resets={} strikes={} fp_coarse={} files={:?} tickets={:?} defense={}\n",
            idx + 1,
            c.dominant_kind,
            c.total_drag_seconds,
            c.occurrences,
            c.container_resets,
            c.max_strikes,
            c.fp_coarse_hex,
            c.affected_files,
            c.affected_tickets,
            c.recommended_defense
        ));
    }
    md.push_str("Let us do Stage-2 R&D on the top friction clusters above before writing mechanical CraftRig guards.\n```\n");

    let out_path = repo_root.join(RIG_REFINEMENT_REPORT_REL);
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&out_path, md.as_bytes()).map_err(|e| e.to_string())?;

    let (_, _, digests_after) = collect_repo_rs_sources_lines_and_digests(repo_root, &scan_roots);
    let sha_only_after: BTreeMap<String, String> = digests_after
        .into_iter()
        .map(|(k, (sha, _))| (k, sha))
        .collect();
    let merkle_after = merkle_tree_hex(&sha_only_after);
    if merkle_before != merkle_after {
        return Err(format!(
            "READ_ONLY_STAGE1_VIOLATION: workspace .rs Merkle changed during friction-report ({merkle_before} != {merkle_after})"
        ));
    }

    Ok(ReadonlyRefinementReportOutcome {
        report_path: out_path,
        verified_rs_merkle: merkle_after,
        total_receipts: receipts.len(),
        cluster_count: clusters.len(),
        total_drag_seconds: total_drag,
        red_cliff_file_count: red_files.len(),
        yellow_cliff_file_count: yellow_files.len(),
    })
}

pub fn build_menu_slot_7_friction_entry(
    repo_root: &Path,
    progress_header: Option<&str>,
) -> PromptMenuEntry {
    let receipts = load_all_friction_receipts(repo_root);
    let clusters = cluster_receipts_by_engineering_drag(&receipts);
    let total_drag: u64 = clusters.iter().map(|c| c.total_drag_seconds).sum();
    let pfx = progress_header
        .filter(|s| !s.is_empty())
        .map(|s| format!("{s} "))
        .unwrap_or_default();
    PromptMenuEntry {
        slot: 7,
        badge: "STAGE 7: END-OF-SHIFT FRICTION & BUG-PATTERN REPORT (READ-ONLY STAGE-1 R&D)",
        headline: format!(
            "Cluster {} Logged Friction Receipt(s) ({} Pattern(s), {}s Drag) Into `{RIG_REFINEMENT_REPORT_REL}` (Zero Source Edits)",
            receipts.len(),
            clusters.len(),
            total_drag
        ),
        copy_paste_prompt: format!(
            "{pfx}SHIFT OBJECTIVE (HUMAN-CHOSEN READ-ONLY STAGE-1 FRICTION & BUG-PATTERN REPORT): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- friction-report` strictly in READ-ONLY mode (zero `.rs`, manifest, or config edits!), confirm the workspace `.rs` Merkle lock stays unchanged, and present a clear plain-English + technical summary of `{RIG_REFINEMENT_REPORT_REL}` so we can review recurring struggles in chat for Stage-2 R&D before writing code."
        ),
    }
}
