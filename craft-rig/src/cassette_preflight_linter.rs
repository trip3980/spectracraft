// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Law 19 Pre-Flight Stateless Cassette Linter & Prompt+Math+Code+Proof
//! Triad Validator (`craft-rig verify-cassette`).

use crate::config_and_json::CraftRigRepoConfig;
use crate::prompt_cassette_interceptor::{
    CassetteOperation, CassettePhase, parse_prompt_into_operations,
    slice_and_reconcile_prompt_cassette,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CassettePreflightReport {
    pub prompt_name: String,
    pub total_operations: usize,
    pub total_bites: usize,
    pub touches_domain_rs: bool,
    pub updates_math_spec: bool,
    pub includes_test_proof: bool,
    pub errors: Vec<String>,
    pub advisories: Vec<String>,
}

impl CassettePreflightReport {
    pub fn is_clean(&self) -> bool {
        self.errors.is_empty()
    }
}

fn is_test_rel_path(rel: &str) -> bool {
    let fname = rel.rsplit('/').next().unwrap_or(rel);
    fname.starts_with("tests")
        || fname.ends_with("_tests.rs")
        || rel.contains("/tests/")
        || rel.contains("/examples/")
}

fn is_recognized_action_prefix(after_hashes: &str) -> Option<bool> {
    let known_valid = [
        "File:",
        "Write:",
        "Create:",
        "CreateFile:",
        "NewFile:",
        "Edit:",
        "Patch:",
        "Update:",
        "Modify:",
        "EditFile:",
        "Delete:",
        "Remove:",
        "DeleteFile:",
        "MigrateBrand:",
        "CompactPatrol:",
    ];
    if known_valid.iter().any(|p| after_hashes.starts_with(p)) {
        return Some(true);
    }
    let suspicious = [
        "Move:",
        "MoveFile:",
        "Rename:",
        "RenameFile:",
        "Copy:",
        "Append:",
        "Replace:",
        "Run:",
        "Exec:",
    ];
    if suspicious.iter().any(|p| after_hashes.starts_with(p)) {
        return Some(false);
    }
    None
}

fn scan_raw_prompt_surface_errors(prompt_raw: &str) -> Vec<String> {
    let mut errs = Vec::new();
    let lines: Vec<&str> = prompt_raw.lines().collect();
    let mut i = 0_usize;
    let mut active_fence_ticks = 0_usize;
    let mut in_search_replace = false;

    while i < lines.len() {
        let trimmed = lines[i].trim_start();
        let ticks = trimmed.chars().take_while(|&c| c == '`').count();
        if active_fence_ticks > 0 {
            if ticks >= active_fence_ticks && trimmed[ticks..].trim().is_empty() {
                active_fence_ticks = 0;
            }
            i += 1;
            continue;
        }
        if in_search_replace {
            if trimmed.starts_with(">>>") && trimmed.contains("REPLACE") {
                in_search_replace = false;
            }
            i += 1;
            continue;
        }
        if ticks >= 3 {
            active_fence_ticks = ticks;
            i += 1;
            continue;
        }
        if trimmed.starts_with("<<<") && trimmed.contains("SEARCH") {
            in_search_replace = true;
            i += 1;
            continue;
        }
        if trimmed.starts_with("diff --git ") {
            errs.push(format!(
                "L{}: raw `diff --git` patch detected outside fenced blocks; use `<<<<SEARCH` / `====` / `>>>>REPLACE`",
                i + 1
            ));
        } else if trimmed.starts_with('#') {
            let after_h = trimmed.trim_start_matches('#').trim();
            if let Some(false) = is_recognized_action_prefix(after_h) {
                errs.push(format!(
                    "L{}: unsupported Cassette action directive `{after_h}`; use File:, Edit:, Delete:, MigrateBrand:, or CompactPatrol:",
                    i + 1
                ));
            }
        }
        i += 1;
    }
    errs
}

/// Pre-flight validates a Stateless Cassette prompt in memory without modifying disk files.
pub fn verify_cassette_preflight(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    prompt_path: &Path,
    require_math_triad: bool,
) -> Result<CassettePreflightReport, String> {
    let prompt_raw = fs::read_to_string(prompt_path)
        .map_err(|e| format!("failed reading {}: {e}", prompt_path.display()))?;
    let prompt_name = prompt_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("cassette.md")
        .to_string();

    let mut errors = scan_raw_prompt_surface_errors(&prompt_raw);
    let mut advisories = Vec::new();
    let ops = parse_prompt_into_operations(&prompt_raw);
    if ops.is_empty() {
        errors.push("parsed 0 Cassette operations (missing File:, Edit:, Delete:, or CompactPatrol: directives)".to_string());
    }
    let plan = slice_and_reconcile_prompt_cassette(
        repo_root,
        &prompt_name,
        &prompt_raw,
        cfg.max_cartridge_bytes,
    );

    let mut baseline_disk: BTreeMap<String, String> = BTreeMap::new();
    let mut projected_disk: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut touches_domain_rs = false;
    let mut creates_new_rs_file = false;
    let mut updates_math_spec = false;
    let mut includes_test_proof = false;

    for op in &ops {
        let rel = op.target_rel_path();
        if cfg
            .discipline_cartridge
            .forbidden_file_suffixes
            .iter()
            .any(|suf| !suf.is_empty() && rel.ends_with(suf))
        {
            errors.push(format!("forbidden target suffix in `{rel}`"));
        }
        if rel.ends_with("MATH_SPEC.md") || rel.ends_with("MATHEMATICAL_SPEC.md") {
            updates_math_spec = true;
        }
        if rel.ends_with(".rs") {
            if is_test_rel_path(rel) {
                includes_test_proof = true;
            } else if rel.starts_with("crates/") || rel.starts_with("research/") {
                touches_domain_rs = true;
            }
        }

        match op {
            CassetteOperation::FullFileWrite {
                rel_path, content, ..
            } => {
                if rel_path.ends_with(".rs") {
                    creates_new_rs_file = true;
                }
                if rel_path.ends_with(".rs") && content.len() > cfg.max_cartridge_bytes {
                    errors.push(format!(
                        "Phase-1 new Rust cartridge `{rel_path}` is {} B (> {} B max_cartridge_bytes)",
                        content.len(),
                        cfg.max_cartridge_bytes
                    ));
                }
                if content.contains("#[test]") {
                    includes_test_proof = true;
                }
                projected_disk.insert(rel_path.clone(), Some(content.clone()));
            }
            CassetteOperation::SurgicalSearchReplace {
                rel_path,
                search_block,
                replace_block,
            } => {
                if replace_block.contains("#[test]") {
                    includes_test_proof = true;
                }
                if !projected_disk.contains_key(rel_path) {
                    let full = repo_root.join(rel_path);
                    match fs::read_to_string(&full) {
                        Ok(raw) => {
                            baseline_disk.insert(rel_path.clone(), raw.clone());
                            projected_disk.insert(rel_path.clone(), Some(raw));
                        }
                        Err(_) => {
                            projected_disk.insert(rel_path.clone(), None);
                        }
                    }
                }
                match projected_disk.get_mut(rel_path) {
                    Some(Some(cur_buf)) => {
                        let matches = cur_buf.matches(search_block.as_str()).count();
                        if matches == 1 {
                            *cur_buf = cur_buf.replacen(search_block.as_str(), replace_block, 1);
                        } else if matches == 0 && op.is_applied_on_live_disk(repo_root) {
                            // Already idempotently applied on disk.
                        } else if matches == 0 {
                            errors.push(format!(
                                "missing live-disk SEARCH anchor in `{rel_path}` (0 matches)"
                            ));
                        } else {
                            errors.push(format!(
                                "ambiguous SEARCH anchor in `{rel_path}` ({matches} matches; include surrounding lines)"
                            ));
                        }
                    }
                    _ => errors.push(format!("surgical Edit targets missing file `{rel_path}`")),
                }
            }
            CassetteOperation::DeleteFile { rel_path } => {
                projected_disk.insert(rel_path.clone(), None);
            }
            _ => {}
        }
    }

    for (rel, proj_opt) in &projected_disk {
        let Some(proj_txt) = proj_opt else {
            continue;
        };
        if !rel.ends_with(".rs") {
            continue;
        }
        if proj_txt.len() >= 46_080 {
            errors.push(format!(
                "projected `.rs` file `{rel}` reaches {} B (>= 46,080 B Law-14 G0 viewer cliff)",
                proj_txt.len()
            ));
        }
        if !is_test_rel_path(rel) {
            let base_txt = baseline_disk.get(rel).map(String::as_str).unwrap_or("");
            let prod_slice =
                crate::lexer_and_tidy::scan_rust_source_balanced(proj_txt).sanitized_prod_code;
            let base_slice =
                crate::lexer_and_tidy::scan_rust_source_balanced(base_txt).sanitized_prod_code;
            for pat in &cfg.discipline_cartridge.banned_prod_patterns {
                if !pat.is_empty()
                    && prod_slice.matches(pat.as_str()).count()
                        > base_slice.matches(pat.as_str()).count()
                {
                    errors.push(format!(
                        "projected production file `{rel}` introduces banned pattern `{pat}`"
                    ));
                }
            }
            if prod_slice.matches("unsafe ").count() > base_slice.matches("unsafe ").count() {
                errors.push(format!(
                    "projected production file `{rel}` introduces `unsafe` code"
                ));
            }
            if let Err(shave_err) =
                crate::causal_bundle_and_repair_guards::audit_comment_shaving_on_in_place_edit(
                    rel,
                    base_txt,
                    proj_txt,
                    creates_new_rs_file,
                )
            {
                errors.push(shave_err);
            }
        }
    }

    for bite in &plan.bites {
        if bite.phase == CassettePhase::Phase2CrateSurgicalEdits && bite.target_files().len() > 3 {
            errors.push(format!(
                "bite `{}` touches {} files (> 3 Phase-2 limit)",
                bite.bite_id,
                bite.target_files().len()
            ));
        }
    }

    if touches_domain_rs && (!updates_math_spec || !includes_test_proof) {
        let msg = format!(
            "Triad check on domain `.rs` change: updates_math_spec={updates_math_spec}, includes_test_proof={includes_test_proof}"
        );
        if require_math_triad {
            errors.push(msg);
        } else {
            advisories.push(msg);
        }
    }

    Ok(CassettePreflightReport {
        prompt_name,
        total_operations: ops.len(),
        total_bites: plan.bites.len(),
        touches_domain_rs,
        updates_math_spec,
        includes_test_proof,
        errors,
        advisories,
    })
}

/// Renders the calm Five-Workflow Team Front Door for `--help`, `help`, and `quickstart`.
pub fn render_five_workflow_quickstart(project_name: &str) -> String {
    format!(
        "========================================================================\nCRAFT-RIG v1.6 QUICKSTART — FIVE CORE TEAM WORKFLOWS (`{project_name}`)\n========================================================================\n1. BOOTSTRAP NEW REPO     : `craft-rig init --project <name>`\n   Scaffolds `craft-rig.json`, isolated `craft-rig/state/` ledgers, `<= 4 KiB` boot cards, and `CASSETTE_RND_PROTOCOL.md`.\n2. STEER DAILY SHIFTS     : `craft-rig status`  |  `craft-rig next-bite`\n   Shows live Five-Gate Bayesian readiness, container RAM headroom, and the single safest next stage.\n3. LAND CHAT R&D CASSETTE : `craft-rig verify-cassette --prompt .aistudio/<file>.md`  ->  `craft-rig cassette-next`\n   Pre-flight dry-runs anchors, `<= 24 KiB` limits, and Math+Code+Proof Triad before stepping `<= 3`-file bites.\n4. TWO-PASS SCAN & PRUNE  : `craft-rig clipboard-next` (Pass 1 read-only)  ->  `craft-rig compact-patrol`\n   Finishes `100%` of Pass-1 room logs before Pass-2 `Carbon` repairs and halts automatically on `[Slot 0]` green.\n5. SEAL & GITHUB X-RAY    : `craft-rig emit-rnd-snapshot`  ->  `craft-rig verify-green`\n   Refreshes `< 24 KiB` `craft-rig/state/RND_REPO_SNAPSHOT.json` for external GitHub Chat R&D and mints release witness.\n\nEXTERNAL GITHUB CHAT R&D  : Point Google Carbon Chat or any web LLM at `craft-rig/CASSETTE_RND_PROTOCOL.md`\n                            and `craft-rig/state/RND_REPO_SNAPSHOT.json` to author compile-safe Cassettes.\n========================================================================\n"
    )
}
