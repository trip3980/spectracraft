// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Law 24: Agnostic Causal-Thread Twin & Caller Bundler (`<= 4` Files,
//! `16..22m` Pre-Compaction Turn Budget), Executable Code-Only Line Accounting (`+120L` Bug-Fix
//! Grace Cushion), Anti-Comment-Shaving Guard, Multi-Lockfile `cargo/git/db` Shield, and
//! `PURE_NATIVE_RUST_EGUI_NO_BROWSER_VERIFICATION` Scoreboard Guard.

use crate::code_token_lock::strip_rust_comments_preserving_code_tokens;
use crate::deep_logic_audit_ledger::is_production_audit_module;
use crate::structural_shoring::split_production_and_test_lines;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

pub const MAX_CAUSAL_BUNDLE_FILES: usize = 4;
pub const MIN_SHARED_PUB_FNS_FOR_TWIN: usize = 2;
pub const BUGFIX_EXECUTABLE_CODE_GRACE_LINES: usize = 120;
pub const PURE_NATIVE_NO_BROWSER_TOKEN: &str = "PURE_NATIVE_RUST_EGUI_NO_BROWSER_VERIFICATION";
pub const PURE_NATIVE_NO_BROWSER_HTML_COMMENT: &str = "<!-- STATIC_OFFLINE_SCOREBOARD_ARTIFACT (LAW 24 PURE_NATIVE_RUST_EGUI_NO_BROWSER_VERIFICATION): Static offline build ledger with zero JS app runtime. Shipping UI is native Rust egui 0.36 verified via cargo test egui_kittest. NEVER launch Chromium, Playwright, computer-use, or headless browsers on this file! -->";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignatureTwinPair {
    pub left_rel: String,
    pub right_rel: String,
    pub shared_pub_fns: Vec<String>,
    pub declared_in_config: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CausalBundlePeer {
    pub rel_path: String,
    pub role_label: &'static str,
    pub shared_or_called_symbols: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CausalThreadBundle {
    pub primary_rel: String,
    pub peers: Vec<CausalBundlePeer>,
    pub total_workspace_signature_twin_pairs: usize,
    pub undeclared_workspace_signature_twin_pairs: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CodeCommentLineBreakdown {
    pub total_lines: usize,
    pub prod_total_lines: usize,
    pub prod_executable_code_lines: usize,
    pub prod_comment_lines: usize,
    pub prod_doc_comment_lines: usize,
}

fn is_trivial_pub_fn_name(ident: &str) -> bool {
    ident.len() < 6
        || matches!(
            ident,
            "default" | "from_str" | "as_str" | "is_empty" | "to_string"
        )
}

/// Extracts non-trivial `pub fn` / `pub const fn` names and exported `pub` symbols above `#[cfg(test)]`.
pub fn extract_prod_pub_fns_and_symbols(
    rel_path: &str,
    raw_src: &str,
) -> (BTreeSet<String>, BTreeSet<String>, String) {
    let split = split_production_and_test_lines(rel_path, raw_src);
    let lines: Vec<&str> = raw_src.lines().collect();
    let prod_end = split.prod_lines.min(lines.len());
    let prod_slice = lines[..prod_end].join("\n");
    let stripped = strip_rust_comments_preserving_code_tokens(&prod_slice);

    let mut pub_fns = BTreeSet::new();
    let mut exported = BTreeSet::new();
    let mut in_blk_comment = false;
    for raw_line in &lines[..prod_end] {
        let t = raw_line.trim();
        if in_blk_comment {
            if t.contains("*/") {
                in_blk_comment = false;
            }
            continue;
        }
        if t.starts_with("//") {
            continue;
        }
        if t.starts_with("/*") {
            if !t.contains("*/") {
                in_blk_comment = true;
            }
            continue;
        }
        let fn_rest = t
            .strip_prefix("pub fn ")
            .or_else(|| t.strip_prefix("pub const fn "))
            .or_else(|| t.strip_prefix("pub async fn "));
        if let Some(rest) = fn_rest {
            let ident: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !is_trivial_pub_fn_name(&ident) {
                pub_fns.insert(ident.clone());
                exported.insert(ident);
            }
            continue;
        }
        for kw in ["pub struct ", "pub enum ", "pub trait "] {
            if let Some(rest) = t.strip_prefix(kw) {
                let ident: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if ident.len() >= 6 {
                    exported.insert(ident);
                }
            }
        }
    }
    (pub_fns, exported, stripped)
}

fn crate_bucket_prefix(rel_path: &str) -> &str {
    rel_path.split("/src/").next().unwrap_or(rel_path)
}

/// Discovers all cross-crate production `.rs` file pairs sharing `>= 2` identical non-trivial
/// `pub fn` names, flagging pairs omitted from `craft-rig.json` `twin_mirror_pairs`.
pub fn scan_workspace_signature_twin_pairs(
    raw_files: &BTreeMap<String, String>,
    configured_twin_pairs: &[(String, String)],
) -> Vec<SignatureTwinPair> {
    let mut declared_norm = BTreeSet::new();
    for (a, b) in configured_twin_pairs {
        let (x, y) = if a <= b {
            (a.clone(), b.clone())
        } else {
            (b.clone(), a.clone())
        };
        declared_norm.insert((x, y));
    }

    let mut prod_fns: Vec<(&str, BTreeSet<String>)> = Vec::new();
    for (rel, src) in raw_files {
        if !rel.ends_with(".rs")
            || rel.starts_with("craft-rig/")
            || !is_production_audit_module(rel)
        {
            continue;
        }
        let (fns, _, _) = extract_prod_pub_fns_and_symbols(rel, src);
        if fns.len() >= MIN_SHARED_PUB_FNS_FOR_TWIN {
            prod_fns.push((rel.as_str(), fns));
        }
    }

    let mut pairs = Vec::new();
    for i in 0..prod_fns.len() {
        for j in (i + 1)..prod_fns.len() {
            let (left, f_left) = &prod_fns[i];
            let (right, f_right) = &prod_fns[j];
            if crate_bucket_prefix(left) == crate_bucket_prefix(right) {
                continue;
            }
            let shared: Vec<String> = f_left.intersection(f_right).cloned().collect();
            if shared.len() >= MIN_SHARED_PUB_FNS_FOR_TWIN {
                let (a, b) = if left <= right {
                    ((*left).to_string(), (*right).to_string())
                } else {
                    ((*right).to_string(), (*left).to_string())
                };
                let is_decl = declared_norm.contains(&(a.clone(), b.clone()));
                pairs.push(SignatureTwinPair {
                    left_rel: a,
                    right_rel: b,
                    shared_pub_fns: shared,
                    declared_in_config: is_decl,
                });
            }
        }
    }
    pairs.sort_by(|a, b| {
        b.shared_pub_fns
            .len()
            .cmp(&a.shared_pub_fns.len())
            .then_with(|| a.left_rel.cmp(&b.left_rel))
            .then_with(|| a.right_rel.cmp(&b.right_rel))
    });
    pairs
}

fn contains_whole_ident(haystack: &str, needle: &str) -> bool {
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    let mut pos = 0_usize;
    while let Some(rel) = haystack[pos..].find(needle) {
        let idx = pos + rel;
        let left_ok = idx == 0 || !(hb[idx - 1].is_ascii_alphanumeric() || hb[idx - 1] == b'_');
        let end = idx + nb.len();
        let right_ok = end >= hb.len() || !(hb[end].is_ascii_alphanumeric() || hb[end] == b'_');
        if left_ok && right_ok {
            return true;
        }
        pos = idx + nb.len();
    }
    false
}

/// Assembles one self-contained Causal-Thread Bundle (`1` primary file + declared/undeclared
/// signature twins + top direct callers, capped at `max_bundle_files <= 4`) so a frontier session
/// traces and repairs the full causal family in `~16..22` minutes before context compaction.
pub fn build_causal_thread_bundle(
    primary_rel: &str,
    raw_files: &BTreeMap<String, String>,
    configured_twin_pairs: &[(String, String)],
    max_bundle_files: usize,
) -> CausalThreadBundle {
    let cap_peers = max_bundle_files.clamp(1, 6).saturating_sub(1);
    let all_twins = scan_workspace_signature_twin_pairs(raw_files, configured_twin_pairs);
    let total_twins = all_twins.len();
    let undeclared_twins = all_twins.iter().filter(|p| !p.declared_in_config).count();

    let mut peers: Vec<CausalBundlePeer> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    seen.insert(primary_rel.to_string());

    for (a, b) in configured_twin_pairs {
        let partner = if a == primary_rel {
            Some(b.as_str())
        } else if b == primary_rel {
            Some(a.as_str())
        } else {
            None
        };
        if let Some(p) = partner
            && p.ends_with(".rs")
            && raw_files.contains_key(p)
            && peers.len() < cap_peers
            && seen.insert(p.to_string())
        {
            let syms = all_twins
                .iter()
                .find(|t| {
                    (t.left_rel == primary_rel && t.right_rel == p)
                        || (t.right_rel == primary_rel && t.left_rel == p)
                })
                .map_or_else(
                    || vec!["configured_twin_mirror".to_string()],
                    |t| t.shared_pub_fns.clone(),
                );
            peers.push(CausalBundlePeer {
                rel_path: p.to_string(),
                role_label: "DECLARED_TWIN",
                shared_or_called_symbols: syms,
            });
        }
    }

    for pair in &all_twins {
        if peers.len() >= cap_peers {
            break;
        }
        let partner = if pair.left_rel == primary_rel {
            Some(pair.right_rel.as_str())
        } else if pair.right_rel == primary_rel {
            Some(pair.left_rel.as_str())
        } else {
            None
        };
        if let Some(p) = partner
            && seen.insert(p.to_string())
        {
            peers.push(CausalBundlePeer {
                rel_path: p.to_string(),
                role_label: if pair.declared_in_config {
                    "DECLARED_TWIN"
                } else {
                    "UNDECLARED_SIGNATURE_TWIN"
                },
                shared_or_called_symbols: pair.shared_pub_fns.clone(),
            });
        }
    }

    if peers.len() < cap_peers
        && let Some(primary_src) = raw_files.get(primary_rel)
    {
        let (_, exported, _) = extract_prod_pub_fns_and_symbols(primary_rel, primary_src);
        if !exported.is_empty() {
            let mut caller_hits: Vec<(usize, String, Vec<String>)> = Vec::new();
            for (cand_rel, cand_src) in raw_files {
                if seen.contains(cand_rel)
                    || cand_rel.starts_with("craft-rig/")
                    || !is_production_audit_module(cand_rel)
                {
                    continue;
                }
                let (_, _, cand_stripped) = extract_prod_pub_fns_and_symbols(cand_rel, cand_src);
                let matched: Vec<String> = exported
                    .iter()
                    .filter(|sym| contains_whole_ident(&cand_stripped, sym))
                    .cloned()
                    .collect();
                if !matched.is_empty() {
                    let cross_crate_bonus = usize::from(
                        crate_bucket_prefix(cand_rel) != crate_bucket_prefix(primary_rel),
                    ) * 2;
                    caller_hits.push((
                        matched.len() + cross_crate_bonus,
                        cand_rel.clone(),
                        matched,
                    ));
                }
            }
            caller_hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            for (_, caller_rel, matched) in caller_hits {
                if peers.len() >= cap_peers {
                    break;
                }
                if seen.insert(caller_rel.clone()) {
                    peers.push(CausalBundlePeer {
                        rel_path: caller_rel,
                        role_label: "DIRECT_CALLER",
                        shared_or_called_symbols: matched,
                    });
                }
            }
        }
    }

    CausalThreadBundle {
        primary_rel: primary_rel.to_string(),
        peers,
        total_workspace_signature_twin_pairs: total_twins,
        undeclared_workspace_signature_twin_pairs: undeclared_twins,
    }
}

/// Counts executable production code lines separately from `//`, `///`, `//!`, `/* ... */`
/// comments and blank lines so thorough documentation never triggers monolith split penalties.
pub fn measure_code_and_comment_lines(rel_path: &str, raw_src: &str) -> CodeCommentLineBreakdown {
    let split = split_production_and_test_lines(rel_path, raw_src);
    if split.is_standalone_test_or_bench {
        return CodeCommentLineBreakdown {
            total_lines: split.total_lines,
            ..CodeCommentLineBreakdown::default()
        };
    }
    let lines: Vec<&str> = raw_src.lines().collect();
    let prod_end = split.prod_lines.min(lines.len());
    let mut exec_lines = 0_usize;
    let mut comment_lines = 0_usize;
    let mut doc_lines = 0_usize;
    let mut in_block_comment = false;

    for raw_line in &lines[..prod_end] {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if in_block_comment {
            comment_lines += 1;
            if let Some(end_idx) = trimmed.find("*/") {
                in_block_comment = false;
                let after = trimmed[end_idx + 2..].trim();
                if !after.is_empty() && !after.starts_with("//") {
                    exec_lines += 1;
                }
            }
            continue;
        }
        if trimmed.starts_with("///") || trimmed.starts_with("//!") {
            comment_lines += 1;
            doc_lines += 1;
            continue;
        }
        if trimmed.starts_with("//") {
            comment_lines += 1;
            continue;
        }
        if trimmed.starts_with("/*") {
            comment_lines += 1;
            if trimmed.starts_with("/**") || trimmed.starts_with("/*!") {
                doc_lines += 1;
            }
            if !trimmed.contains("*/") {
                in_block_comment = true;
            }
            continue;
        }
        exec_lines += 1;
    }

    CodeCommentLineBreakdown {
        total_lines: split.total_lines,
        prod_total_lines: prod_end,
        prod_executable_code_lines: exec_lines,
        prod_comment_lines: comment_lines,
        prod_doc_comment_lines: doc_lines,
    }
}

/// Blocks doc-comment and safety-rationale shaving on unsplit in-place bug-fix edits while
/// permitting legitimate leaf-spoke extractions that move code + comments into a new `.rs` module.
pub fn audit_comment_shaving_on_in_place_edit(
    rel_path: &str,
    before_src: &str,
    after_src: &str,
    extracted_new_rs_file: bool,
) -> Result<(), String> {
    if before_src.is_empty() || extracted_new_rs_file || !is_production_audit_module(rel_path) {
        return Ok(());
    }
    let before = measure_code_and_comment_lines(rel_path, before_src);
    let after = measure_code_and_comment_lines(rel_path, after_src);

    // If executable production code shrank by >= 80 lines, treat as genuine dead-code / spoke extraction.
    if after.prod_executable_code_lines.saturating_add(80) < before.prod_executable_code_lines {
        return Ok(());
    }

    let comment_drop = before
        .prod_comment_lines
        .saturating_sub(after.prod_comment_lines);
    let doc_drop = before
        .prod_doc_comment_lines
        .saturating_sub(after.prod_doc_comment_lines);

    let shaved_general = before.prod_comment_lines >= 12
        && comment_drop >= 8
        && comment_drop * 100 > before.prod_comment_lines * 15;
    let shaved_docs = before.prod_doc_comment_lines >= 6
        && doc_drop >= 5
        && doc_drop * 100 > before.prod_doc_comment_lines * 20;

    if shaved_general || shaved_docs {
        return Err(format!(
            "LAW24_COMMENT_SHAVING_REJECTED on `{rel_path}`: comments dropped from {} -> {} (doc comments {} -> {}) while executable code went {} -> {}L. Comments do NOT count toward the 1,200-code-line threshold (+120L repair cushion = 1,320 code lines); restore comments instead of shaving documentation!",
            before.prod_comment_lines,
            after.prod_comment_lines,
            before.prod_doc_comment_lines,
            after.prod_doc_comment_lines,
            before.prod_executable_code_lines,
            after.prod_executable_code_lines
        ));
    }
    Ok(())
}

/// Compares live `after_src` against `git show HEAD:<rel_path>` when inside a Git working tree,
/// passing `extracted_new_rs_file = true` if `git status --porcelain` shows a newly created `.rs` file.
pub fn audit_git_head_comment_shaving_for_file(
    repo_root: &Path,
    rel_path: &str,
    live_after_src: &str,
) -> Result<(), String> {
    if !repo_root.join(".git").exists() {
        return Ok(());
    }
    let head_spec = format!("HEAD:{rel_path}");
    let Ok(show_out) = Command::new("git")
        .args(["show", &head_spec])
        .current_dir(repo_root)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return Ok(());
    };
    if !show_out.status.success() {
        return Ok(());
    }
    let before_src = String::from_utf8_lossy(&show_out.stdout);
    let extracted_new_rs = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(repo_root)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .is_some_and(|o| {
            String::from_utf8_lossy(&o.stdout).lines().any(|l| {
                (l.starts_with("?? ") || l.starts_with("A  ") || l.starts_with("AM "))
                    && l.trim_end().ends_with(".rs")
            })
        });
    audit_comment_shaving_on_in_place_edit(rel_path, &before_src, live_after_src, extracted_new_rs)
}

fn collect_lockfiles_shallow(dir: &Path, depth: usize, out: &mut Vec<std::path::PathBuf>) {
    let lock = dir.join("Cargo.lock");
    if lock.is_file() {
        out.push(lock);
    }
    if depth >= 2 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name();
        let Some(s) = name.to_str() else {
            continue;
        };
        if s.starts_with('.') || s == "target" || s == "node_modules" {
            continue;
        }
        if p.is_dir() {
            collect_lockfiles_shallow(&p, depth + 1, out);
        }
    }
}

/// Counts total `"git+"` package source entries across root and nested sub-workspace `Cargo.lock`
/// manifests (for example, standalone native UI shells pinning Git repositories).
pub fn count_workspace_lockfile_git_packages(repo_root: &Path) -> usize {
    let mut lockfiles = Vec::new();
    collect_lockfiles_shallow(repo_root, 0, &mut lockfiles);
    let mut git_pkgs = 0_usize;
    for lf in lockfiles {
        if let Ok(raw) = fs::read_to_string(lf) {
            git_pkgs += raw.matches("source = \"git+").count();
        }
    }
    git_pkgs
}

/// Returns `true` strictly when `cargo_home` physically resides on `/tmp/` RAM `tmpfs` (resolving
/// symlinks such as `/tmp/rustup -> /var/tmp/rustup` so disk-backed symlinks return `false`).
pub fn is_ram_backed_tmp_cargo_home(cargo_home: &Path) -> bool {
    let resolved = fs::canonicalize(cargo_home).unwrap_or_else(|_| cargo_home.to_path_buf());
    resolved.to_string_lossy().starts_with("/tmp/")
}

/// Shields `$CARGO_HOME/git/db` whenever any workspace or sub-app `Cargo.lock` requires `git+`
/// checkouts and `cargo_home` lives on disk-backed storage (such as `/var/tmp`, `0 MiB` `Shmem`),
/// preventing mid-turn native build breakage.
pub fn should_shield_cargo_git_db(
    repo_root: &Path,
    cargo_home: &Path,
    force_tmpfs_purge: bool,
) -> bool {
    let git_lock_pkgs = count_workspace_lockfile_git_packages(repo_root);
    if git_lock_pkgs == 0 {
        return false;
    }
    if !is_ram_backed_tmp_cargo_home(cargo_home) {
        return true;
    }
    !force_tmpfs_purge
}
