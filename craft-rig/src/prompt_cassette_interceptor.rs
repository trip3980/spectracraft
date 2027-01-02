// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.4.0` Stateless Automatic Oversized-Prompt Cassette Interceptor (`<= 24 KiB`).
//!
//! Prevents attention-window degradation and mid-run container-reset progress loss when executing
//! large multi-file Markdown or plain-text upgrade prompts (`> 24,576 B`):
//! 1. **Drop-Zone & Explicit Detection**: Scans `/var/tmp/craftrig-prompt-inbox` and `.aistudio`
//!    (plus explicit `--prompt <file>`) for oversized `.md` or `.txt` prompt payloads.
//! 2. **4-Phase Topological Slicing**: Deterministic partitioning into:
//!    - `Phase0ManifestsAndConfig` (`Cargo.toml`, `craft-rig.json`, `.gitignore`, `.json`, `.md`)
//!    - `Phase1NewLeafModules` (brand-new leaf/test `.rs` files)
//!    - `Phase2CrateSurgicalEdits` (crate-grouped surgical edits, `<= 3` files & `<= 24,576 B`/bite)
//!    - `Phase3DeletionsAndFinalGate` (file removals and final verification seal)
//! 3. **Stateless Live-Disk Reconciliation**: Evaluates each operation directly against live target
//!    files on disk (`AppliedOnDisk` vs. `PendingOnDisk`) rather than trusting mutable progress
//!    counters, fast-forwarding automatically across container resets to the first unapplied bite.

use crate::autopilot_gearbox::escape_json;
use crate::brand_migrator::BrandMigrationPlan;
use crate::friction_telemetry::TELEMETRY_DIR_REL;
use crate::pre_ingest_cartridge::DEFAULT_MAX_CARTRIDGE_BYTES;
use crate::sha256::sha256_hex;
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_PROMPT_INBOX_VAR_TMP: &str = "/var/tmp/craftrig-prompt-inbox";
pub const CASSETTES_SUBDIR: &str = "cassettes";
pub const MAX_FILES_PER_SURGICAL_BITE: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CassettePhase {
    Phase0ManifestsAndConfig,
    Phase1NewLeafModules,
    Phase2CrateSurgicalEdits,
    Phase3DeletionsAndFinalGate,
}

impl CassettePhase {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Phase0ManifestsAndConfig => "PHASE_0_MANIFESTS_AND_CONFIG",
            Self::Phase1NewLeafModules => "PHASE_1_NEW_LEAF_MODULES",
            Self::Phase2CrateSurgicalEdits => "PHASE_2_CRATE_SURGICAL_EDITS",
            Self::Phase3DeletionsAndFinalGate => "PHASE_3_DELETIONS_AND_FINAL_GATE",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CassetteOperation {
    FullFileWrite {
        rel_path: String,
        content: String,
        expected_sha256: String,
    },
    SurgicalSearchReplace {
        rel_path: String,
        search_block: String,
        replace_block: String,
    },
    DeleteFile {
        rel_path: String,
    },
    BrandMigration {
        plan_rel_path: String,
    },
    CompactPatrol {
        ledger_rel_path: String,
    },
}

impl CassetteOperation {
    pub fn target_rel_path(&self) -> &str {
        match self {
            Self::FullFileWrite { rel_path, .. }
            | Self::SurgicalSearchReplace { rel_path, .. }
            | Self::DeleteFile { rel_path } => rel_path,
            Self::BrandMigration { plan_rel_path } => plan_rel_path,
            Self::CompactPatrol { ledger_rel_path } => ledger_rel_path,
        }
    }

    pub fn payload_bytes(&self) -> usize {
        match self {
            Self::FullFileWrite { content, .. } => content.len(),
            Self::SurgicalSearchReplace {
                search_block,
                replace_block,
                ..
            } => search_block.len() + replace_block.len(),
            Self::DeleteFile { rel_path } => rel_path.len(),
            Self::BrandMigration { plan_rel_path } => plan_rel_path.len(),
            Self::CompactPatrol { ledger_rel_path } => ledger_rel_path.len(),
        }
    }

    pub fn is_applied_on_live_disk(&self, repo_root: &Path) -> bool {
        self.is_applied_with_migration_context(repo_root, None)
    }

    pub fn is_applied_with_migration_context(
        &self,
        repo_root: &Path,
        completed_migration: Option<&BrandMigrationPlan>,
    ) -> bool {
        let resolved_rel = match completed_migration {
            Some(plan) => plan.apply_to_str(self.target_rel_path()),
            None => self.target_rel_path().to_string(),
        };
        let full = repo_root.join(&resolved_rel);
        match self {
            Self::FullFileWrite {
                content,
                expected_sha256,
                ..
            } => {
                let Ok(disk_bytes) = fs::read(&full) else {
                    return false;
                };
                if sha256_hex(&disk_bytes) == *expected_sha256 {
                    return true;
                }
                if let Some(plan) = completed_migration {
                    let migrated = plan.apply_to_str(content);
                    if sha256_hex(&disk_bytes) == sha256_hex(migrated.as_bytes()) {
                        return true;
                    }
                    if let Ok(disk_str) = std::str::from_utf8(&disk_bytes) {
                        return Self::sorted_non_ws_atoms(disk_str)
                            == Self::sorted_non_ws_atoms(&migrated);
                    }
                }
                false
            }
            Self::SurgicalSearchReplace {
                search_block,
                replace_block,
                ..
            } => {
                let Ok(live) = fs::read_to_string(&full) else {
                    return false;
                };
                let check_pair = |s_trim: &str, r_trim: &str| -> bool {
                    if r_trim.is_empty() {
                        !s_trim.is_empty() && !live.contains(s_trim)
                    } else if r_trim.contains(s_trim) {
                        live.contains(r_trim)
                    } else {
                        live.contains(r_trim) && !live.contains(s_trim)
                    }
                };
                let s_raw = search_block.trim();
                let r_raw = replace_block.trim();
                if check_pair(s_raw, r_raw) {
                    return true;
                }
                if let Some(plan) = completed_migration {
                    let r_mig = plan.apply_to_str(r_raw);
                    let s_mig = plan.apply_to_str(s_raw);
                    let pure_insertion = !s_mig.trim().is_empty() && r_mig.contains(s_mig.trim());
                    if s_raw.is_empty()
                        || pure_insertion
                        || (!live.contains(s_raw) && !live.contains(s_mig.trim()))
                    {
                        if live.contains(r_mig.trim()) {
                            return true;
                        }
                        let masked_live = Self::mask_hex64_runs(&live);
                        let masked_r = Self::mask_hex64_runs(r_mig.trim());
                        if masked_live.contains(masked_r.as_str()) {
                            return true;
                        }
                        return masked_r
                            .lines()
                            .map(str::trim)
                            .filter(|l| {
                                !l.is_empty()
                                    && !l.starts_with("use ")
                                    && !l.starts_with("pub use ")
                            })
                            .all(|l| masked_live.contains(l));
                    }
                }
                false
            }
            Self::DeleteFile { rel_path } => !repo_root.join(rel_path).exists(),
            Self::BrandMigration { plan_rel_path } => {
                fs::read_to_string(repo_root.join(plan_rel_path))
                    .ok()
                    .and_then(|raw| BrandMigrationPlan::from_json_str(&raw).ok())
                    .is_some_and(|plan| plan.is_applied_on_live_disk(repo_root))
            }
            Self::CompactPatrol { .. } => {
                if !full.is_file() {
                    return false;
                }
                let Some(parent) = full.parent() else {
                    return true;
                };
                let Ok(entries) = fs::read_dir(parent) else {
                    return false;
                };
                let loose_cleared = !entries.flatten().any(|e| {
                    e.file_name().to_str().is_some_and(|n| {
                        n.ends_with(".json") && (n.starts_with("ticket_") || n.starts_with("fix_"))
                    })
                });
                if !loose_cleared {
                    return false;
                }
                if let Ok(baton_raw) = fs::read_to_string(repo_root.join("docs/FLEET_BATON.json"))
                    && (baton_raw.contains("\"status\": \"fixed\"")
                        || baton_raw.contains("\"status\":\"fixed\"")
                        || baton_raw.contains("Verified 400-line source room"))
                {
                    return false;
                }
                if let Ok(cfg) = crate::config_and_json::CraftRigRepoConfig::load_from_path(
                    &repo_root.join("craft-rig.json"),
                ) && cfg
                    .superseded_orphan_assets
                    .iter()
                    .any(|rel| repo_root.join(rel.trim().trim_start_matches("./")).exists())
                {
                    return false;
                }
                if !repo_root
                    .join(crate::greenfield_bootstrap::RND_REPO_SNAPSHOT_REL)
                    .is_file()
                    || !repo_root
                        .join(crate::onboarding_and_workspace_diet::ONBOARDING_RECEIPT_REL)
                        .is_file()
                    || !repo_root
                        .join(crate::phase_continuity_and_leg_governor::CONTINUITY_BATON_REL)
                        .is_file()
                    || !repo_root
                        .join(crate::deep_logic_audit_ledger::DEEP_LOGIC_AUDIT_LEDGER_REL)
                        .is_file()
                    || !repo_root
                        .join(crate::adversarial_smoke_and_odometer::ODOMETER_CYCLE_LEDGER_REL)
                        .is_file()
                    || !repo_root
                        .join(crate::onboarding_and_workspace_diet::AIEXCLUDE_REL)
                        .is_file()
                {
                    return false;
                }
                if let Ok(sb_raw) =
                    fs::read_to_string(repo_root.join("craft-rig/CLOUD_BUILD_SCOREBOARD.html"))
                    && !sb_raw.contains(
                        crate::causal_bundle_and_repair_guards::PURE_NATIVE_NO_BROWSER_TOKEN,
                    )
                {
                    return false;
                }
                true
            }
        }
    }

    fn sorted_non_ws_atoms(src: &str) -> Vec<String> {
        let masked = Self::mask_hex64_runs(src);
        let mut atoms: Vec<String> = masked
            .split(|c: char| {
                c.is_ascii_whitespace() || matches!(c, ',' | ';' | '{' | '}' | '(' | ')')
            })
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .collect();
        atoms.sort();
        atoms
    }

    fn mask_hex64_runs(src: &str) -> String {
        let bytes = src.as_bytes();
        let mut out = String::with_capacity(src.len());
        let mut i = 0_usize;
        while i < bytes.len() {
            if i + 64 <= bytes.len()
                && bytes[i..i + 64].iter().all(u8::is_ascii_hexdigit)
                && (i == 0 || !bytes[i - 1].is_ascii_hexdigit())
                && (i + 64 == bytes.len() || !bytes[i + 64].is_ascii_hexdigit())
            {
                out.push_str("<SHA256>");
                i += 64;
            } else {
                let ch = src[i..].chars().next().unwrap_or(' ');
                out.push(ch);
                i += ch.len_utf8();
            }
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CassetteBite {
    pub bite_index_1based: usize,
    pub bite_id: String,
    pub phase: CassettePhase,
    pub crate_group: String,
    pub operations: Vec<CassetteOperation>,
    pub applied_on_disk: bool,
}

impl CassetteBite {
    pub fn target_files(&self) -> Vec<String> {
        let mut out = Vec::new();
        for op in &self.operations {
            let p = op.target_rel_path().to_string();
            if !out.contains(&p) {
                out.push(p);
            }
        }
        out
    }

    pub fn total_payload_bytes(&self) -> usize {
        self.operations
            .iter()
            .map(CassetteOperation::payload_bytes)
            .sum()
    }

    pub fn render_focused_bite_prompt(
        &self,
        total_bites: usize,
        source_prompt_name: &str,
    ) -> String {
        let mut out = String::with_capacity(self.total_payload_bytes() + 512);
        out.push_str(&format!(
            "# CraftRig Stateless Cassette Bite {}/{} (`{}` — `{}`)\n",
            self.bite_index_1based,
            total_bites,
            self.bite_id,
            self.phase.as_str()
        ));
        out.push_str(&format!(
            "Source prompt: `{source_prompt_name}` | Group: `{}` | Target files: `{}`\n",
            self.crate_group,
            self.target_files().join(", ")
        ));
        out.push_str("Persist ONLY the file operation(s) in this single bite onto disk, verify syntax, then run `craft-rig cassette-next`.\n\n");
        for op in &self.operations {
            match op {
                CassetteOperation::FullFileWrite {
                    rel_path, content, ..
                } => {
                    out.push_str(&format!("### File: `{rel_path}`\n````text\n{content}"));
                    if !content.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str("````\n\n");
                }
                CassetteOperation::SurgicalSearchReplace {
                    rel_path,
                    search_block,
                    replace_block,
                } => {
                    out.push_str(&format!(
                        "### Edit: `{rel_path}`\n<<<<SEARCH\n{search_block}\n====\n{replace_block}\n>>>>REPLACE\n\n"
                    ));
                }
                CassetteOperation::DeleteFile { rel_path } => {
                    out.push_str(&format!("### Delete: `{rel_path}`\n\n"));
                }
                CassetteOperation::BrandMigration { plan_rel_path } => {
                    out.push_str(&format!(
                        "### MigrateBrand: `{plan_rel_path}`\nRun `cargo run --manifest-path craft-rig/Cargo.toml -- migrate-brand --plan {plan_rel_path}` to execute the atomic prefix, lockfile, and SHA-256 hash-chain migration.\n\n"
                    ));
                }
                CassetteOperation::CompactPatrol { ledger_rel_path } => {
                    out.push_str(&format!(
                        "### CompactPatrol: `{ledger_rel_path}`\nRun `cargo run --manifest-path craft-rig/Cargo.toml -- compact-patrol` to compact stale `ticket_*.json` and `fix_*.json` receipts into `{ledger_rel_path}` and refresh compiler-verified `FLEET_BATON.json` room hashes in place.\n\n"
                    ));
                }
            }
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReconciledCassettePlan {
    pub prompt_name: String,
    pub prompt_bytes: usize,
    pub prompt_sha256: String,
    pub bites: Vec<CassetteBite>,
    pub completed_bites: usize,
    pub first_pending_bite_index: Option<usize>,
}

fn clean_heading_path(raw_after_colon: &str) -> Option<String> {
    let trimmed = raw_after_colon.trim();
    let unquoted = if let Some(start_tick) = trimmed.find('`') {
        let rest = &trimmed[start_tick + 1..];
        let end_tick = rest.find('`')?;
        &rest[..end_tick]
    } else {
        trimmed.split_whitespace().next()?
    };
    let norm = unquoted.trim().trim_start_matches("./").replace('\\', "/");
    if norm.is_empty() || norm.contains("..") {
        None
    } else {
        Some(norm)
    }
}

fn parse_heading_directive(line: &str) -> Option<(&'static str, String)> {
    let t = line.trim_start_matches('#').trim();
    for (prefix, kind) in [
        ("File:", "FILE"),
        ("Write:", "FILE"),
        ("Create:", "FILE"),
        ("CreateFile:", "FILE"),
        ("NewFile:", "FILE"),
        ("Edit:", "EDIT"),
        ("Patch:", "EDIT"),
        ("Update:", "EDIT"),
        ("Modify:", "EDIT"),
        ("EditFile:", "EDIT"),
        ("Delete:", "DELETE"),
        ("Remove:", "DELETE"),
        ("DeleteFile:", "DELETE"),
        ("MigrateBrand:", "MIGRATE_BRAND"),
        ("CompactPatrol:", "COMPACT_PATROL"),
    ] {
        if let Some(rest) = t.strip_prefix(prefix)
            && let Some(path) = clean_heading_path(rest)
        {
            return Some((kind, path));
        }
    }
    None
}

fn infer_crate_group(rel_path: &str) -> String {
    let parts: Vec<&str> = rel_path.split('/').collect();
    if parts.len() >= 2 && matches!(parts[0], "crates" | "apps" | "research") {
        format!("{}/{}", parts[0], parts[1])
    } else if parts.len() >= 2 {
        parts[0].to_string()
    } else {
        "workspace-root".to_string()
    }
}

fn classify_operation_phase(op: &CassetteOperation) -> CassettePhase {
    match op {
        CassetteOperation::DeleteFile { .. }
        | CassetteOperation::BrandMigration { .. }
        | CassetteOperation::CompactPatrol { .. } => CassettePhase::Phase3DeletionsAndFinalGate,
        CassetteOperation::SurgicalSearchReplace { rel_path, .. } => {
            if !rel_path.ends_with(".rs") {
                CassettePhase::Phase0ManifestsAndConfig
            } else {
                CassettePhase::Phase2CrateSurgicalEdits
            }
        }
        CassetteOperation::FullFileWrite { rel_path, .. } => {
            if !rel_path.ends_with(".rs") {
                CassettePhase::Phase0ManifestsAndConfig
            } else {
                CassettePhase::Phase1NewLeafModules
            }
        }
    }
}

/// Parses structured `### File:`, `### Edit:` (`<<<<SEARCH` / `====` / `>>>>REPLACE`), and
/// `### Delete:` sections from a Markdown or plain-text prompt into atomic operations.
pub fn parse_prompt_into_operations(prompt_raw: &str) -> Vec<CassetteOperation> {
    let lines: Vec<&str> = prompt_raw.lines().collect();
    let mut ops = Vec::new();
    let mut idx = 0_usize;

    while idx < lines.len() {
        let line = lines[idx];
        let trimmed = line.trim();
        if trimmed.starts_with('#')
            && let Some((kind, rel_path)) = parse_heading_directive(trimmed)
        {
            idx += 1;
            if kind == "DELETE" {
                ops.push(CassetteOperation::DeleteFile { rel_path });
                continue;
            }
            if kind == "MIGRATE_BRAND" {
                ops.push(CassetteOperation::BrandMigration {
                    plan_rel_path: rel_path,
                });
                continue;
            }
            if kind == "COMPACT_PATROL" {
                ops.push(CassetteOperation::CompactPatrol {
                    ledger_rel_path: rel_path,
                });
                continue;
            }
            if kind == "FILE" {
                while idx < lines.len() && !lines[idx].trim_start().starts_with("```") {
                    if lines[idx].trim_start().starts_with('#')
                        && parse_heading_directive(lines[idx].trim()).is_some()
                    {
                        break;
                    }
                    idx += 1;
                }
                if idx < lines.len() && lines[idx].trim_start().starts_with("```") {
                    let fence_ticks = lines[idx]
                        .trim_start()
                        .chars()
                        .take_while(|&c| c == '`')
                        .count();
                    idx += 1;
                    let mut body_lines = Vec::new();
                    while idx < lines.len() {
                        let cand = lines[idx].trim_start();
                        let closing_ticks = cand.chars().take_while(|&c| c == '`').count();
                        if closing_ticks >= fence_ticks && cand[closing_ticks..].trim().is_empty() {
                            idx += 1;
                            break;
                        }
                        body_lines.push(lines[idx]);
                        idx += 1;
                    }
                    let mut content = body_lines.join("\n");
                    content.push('\n');
                    let expected_sha256 = sha256_hex(content.as_bytes());
                    ops.push(CassetteOperation::FullFileWrite {
                        rel_path,
                        content,
                        expected_sha256,
                    });
                }
                continue;
            }
            if kind == "EDIT" {
                while idx < lines.len() {
                    let cur = lines[idx].trim();
                    if cur.starts_with('#') && parse_heading_directive(cur).is_some() {
                        break;
                    }
                    if cur.starts_with("<<<") && cur.contains("SEARCH") {
                        idx += 1;
                        let mut search_lines = Vec::new();
                        while idx < lines.len() && !lines[idx].trim().starts_with("===") {
                            search_lines.push(lines[idx]);
                            idx += 1;
                        }
                        if idx < lines.len() && lines[idx].trim().starts_with("===") {
                            idx += 1;
                        }
                        let mut replace_lines = Vec::new();
                        while idx < lines.len()
                            && !(lines[idx].trim().starts_with(">>>")
                                && lines[idx].trim().contains("REPLACE"))
                        {
                            replace_lines.push(lines[idx]);
                            idx += 1;
                        }
                        if idx < lines.len() {
                            idx += 1;
                        }
                        ops.push(CassetteOperation::SurgicalSearchReplace {
                            rel_path: rel_path.clone(),
                            search_block: search_lines.join("\n"),
                            replace_block: replace_lines.join("\n"),
                        });
                    } else {
                        idx += 1;
                    }
                }
                continue;
            }
        }
        idx += 1;
    }
    ops
}

/// Slices a prompt into 4 topological dependency phases and reconciles every bite statelessly
/// against live target files on disk.
pub fn slice_and_reconcile_prompt_cassette(
    repo_root: &Path,
    prompt_name: &str,
    prompt_raw: &str,
    max_bite_bytes: usize,
) -> ReconciledCassettePlan {
    let cap = max_bite_bytes.max(4096);
    let ops = parse_prompt_into_operations(prompt_raw);
    let mut active_completed_migration: Option<BrandMigrationPlan> = None;
    for op in &ops {
        if let CassetteOperation::BrandMigration { plan_rel_path } = op
            && let Ok(raw) = fs::read_to_string(repo_root.join(plan_rel_path))
            && let Ok(plan) = BrandMigrationPlan::from_json_str(&raw)
            && plan.is_applied_on_live_disk(repo_root)
        {
            active_completed_migration = Some(plan);
        }
    }

    let mut staged: Vec<(CassettePhase, u8, String, CassetteOperation)> = ops
        .into_iter()
        .map(|op| {
            let phase = classify_operation_phase(&op);
            let (sub_rank, group) = match &op {
                CassetteOperation::BrandMigration { .. } => {
                    (1_u8, "zz-atomic-brand-migration".to_string())
                }
                CassetteOperation::CompactPatrol { .. } => {
                    (2_u8, "zz-compact-patrol-ledger".to_string())
                }
                _ => (0_u8, infer_crate_group(op.target_rel_path())),
            };
            (phase, sub_rank, group, op)
        })
        .collect();
    staged.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
    });

    let mut bites: Vec<CassetteBite> = Vec::new();
    for (phase, sub_rank, group, op) in staged {
        let op_bytes = op.payload_bytes();
        let can_merge = sub_rank == 0
            && bites.last().is_some_and(|last| {
                last.phase == phase
                    && last.crate_group == group
                    && (last
                        .target_files()
                        .iter()
                        .any(|f| f == op.target_rel_path())
                        || last.target_files().len() < MAX_FILES_PER_SURGICAL_BITE)
                    && last.total_payload_bytes().saturating_add(op_bytes) <= cap
            });
        if can_merge && let Some(last) = bites.last_mut() {
            last.operations.push(op);
        } else {
            let next_idx = bites.len() + 1;
            let clean_group = group.replace(['/', '-'], "_").to_ascii_uppercase();
            bites.push(CassetteBite {
                bite_index_1based: next_idx,
                bite_id: format!("CASSETTE_BITE_{next_idx:02}_{clean_group}"),
                phase,
                crate_group: group,
                operations: vec![op],
                applied_on_disk: false,
            });
        }
    }

    let mut completed_bites = 0_usize;
    let mut first_pending = None;
    for (i, bite) in bites.iter_mut().enumerate() {
        let all_done = !bite.operations.is_empty()
            && bite.operations.iter().all(|op| {
                op.is_applied_with_migration_context(repo_root, active_completed_migration.as_ref())
            });
        bite.applied_on_disk = all_done;
        if all_done {
            completed_bites += 1;
        } else if first_pending.is_none() {
            first_pending = Some(i);
        }
    }

    let plan = ReconciledCassettePlan {
        prompt_name: prompt_name.to_string(),
        prompt_bytes: prompt_raw.len(),
        prompt_sha256: sha256_hex(prompt_raw.as_bytes()),
        bites,
        completed_bites,
        first_pending_bite_index: first_pending,
    };
    let _ = persist_cassette_manifest_summary(repo_root, &plan);
    plan
}

fn persist_cassette_manifest_summary(
    repo_root: &Path,
    plan: &ReconciledCassettePlan,
) -> Result<PathBuf, String> {
    let dir = repo_root.join(TELEMETRY_DIR_REL).join(CASSETTES_SUBDIR);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stem: String = plan
        .prompt_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let out = dir.join(format!("{stem}.json"));
    let next_id = plan
        .first_pending_bite_index
        .and_then(|i| plan.bites.get(i))
        .map_or("ALL_BITES_APPLIED", |b| b.bite_id.as_str());
    let json = format!(
        "{{\n  \"prompt_name\": \"{}\",\n  \"prompt_bytes\": {},\n  \"prompt_sha256\": \"{}\",\n  \"total_bites\": {},\n  \"completed_bites\": {},\n  \"next_pending_bite_id\": \"{}\"\n}}\n",
        escape_json(&plan.prompt_name),
        plan.prompt_bytes,
        escape_json(&plan.prompt_sha256),
        plan.bites.len(),
        plan.completed_bites,
        escape_json(next_id),
    );
    fs::write(&out, json.as_bytes()).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Scans drop-zone inbox folders (`/var/tmp/craftrig-prompt-inbox` and `.aistudio`) for the newest
/// oversized (`> max_cartridge_bytes`) `.md` or `.txt` prompt file containing structured operations.
pub fn discover_oversized_inbox_prompt(
    repo_root: &Path,
    max_cartridge_bytes: usize,
) -> Option<PathBuf> {
    let threshold = if max_cartridge_bytes == 0 {
        DEFAULT_MAX_CARTRIDGE_BYTES
    } else {
        max_cartridge_bytes
    };
    let candidates_dirs = [
        PathBuf::from(DEFAULT_PROMPT_INBOX_VAR_TMP),
        repo_root.join(".aistudio"),
    ];
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for dir in &candidates_dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("");
            if !matches!(ext, "md" | "txt") {
                continue;
            }
            let Ok(meta) = p.metadata() else {
                continue;
            };
            if (meta.len() as usize) <= threshold {
                continue;
            }
            let mtime = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            if best.as_ref().is_none_or(|(prev_t, _)| mtime > *prev_t) {
                best = Some((mtime, p));
            }
        }
    }
    best.map(|(_, p)| p)
}
