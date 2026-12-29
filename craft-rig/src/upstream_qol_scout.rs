// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.2.0` Proactive Read-Only Upstream Reference & Doorway-Locked UI Shell QoL Gate.
//!
//! Enables smaller models (`Station 1` Scout and `Station 2` Caged Clerk) to keep step with
//! upstream ecosystem advances and battle-tested workstation UI shell quality-of-life refinements
//! without risking UI breakage or ad-hoc invented widgets:
//! 1. **Proactive Read-Only Upstream Reference Scout (`scout_whitelisted_upstream_and_local_shell`)**:
//!    Queries `whitelisted_upstream_repos` (`git ls-remote` HEAD vs. local `Cargo.toml` pinned
//!    `rev = "..."`) and audits existing working UI shell modules in `ui_src_dir` + `qol_leaf_files`,
//!    writing `craft-rig/UPSTREAM_REFERENCE_DIGEST.json`.
//! 2. **Command-Spine SHA-256 Lock (`verify_station2_qol_leaf_edit`)**:
//!    Allows smaller Station 2 (`Helium`) to refine menu groupings, progressive-disclosure labels,
//!    hamburger quick-settings captions, keyboard shortcut hints, and architectural help cards
//!    strictly inside `cfg.qol_leaf_files` ONLY when:
//!    - `UPSTREAM_REFERENCE_DIGEST.json` is present on disk (compare-and-contrast completed first),
//!    - `extract_qol_leaf_command_spine_sha256(before) == extract_qol_leaf_command_spine_sha256(after)`
//!      (not a single command enum variant, struct field signature, function signature, or `use`
//!      import was added, deleted, or rewired—only static string/bool/order data inside the catalog
//!      table changed), and
//!    - production byte weight stays `<= cfg.max_cartridge_bytes` with `0` banned patterns.

use crate::code_token_lock::find_neuter_pronoun_comment_lines;
use crate::config_and_json::CraftRigRepoConfig;
use crate::pre_ingest_cartridge::{
    CartridgeRole, classify_and_measure_cartridge, json_escape_clean,
};
use crate::sha256::sha256_hex;
use std::fs;
use std::path::Path;
use std::process::Command;

pub const UPSTREAM_REFERENCE_DIGEST_REL: &str = "craft-rig/UPSTREAM_REFERENCE_DIGEST.json";
const GOOGLE_AGENT_UA: &str = "Mozilla/5.0 (compatible; Google-Agent; +https://developers.google.com/crawling/docs/crawlers-fetchers/google-agent)";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpstreamRepoSpec {
    pub alias: String,
    pub git_url: String,
    pub branch: String,
    pub reference_paths: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpstreamRepoStatus {
    pub alias: String,
    pub git_url: String,
    pub branch: String,
    pub local_pinned_rev: String,
    pub remote_head_rev: String,
    pub update_available: bool,
    pub probe_status: String,
    pub reference_paths: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QolLeafDigest {
    pub rel_path: String,
    pub prod_bytes: usize,
    pub command_spine_sha256: String,
    pub declared_enum_variant_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpstreamReferenceDigest {
    pub upstream_repos: Vec<UpstreamRepoStatus>,
    pub existing_ui_module_count: usize,
    pub qol_leaves: Vec<QolLeafDigest>,
}

pub fn parse_whitelisted_upstream_specs(raw_specs: &[String]) -> Vec<UpstreamRepoSpec> {
    let mut out = Vec::new();
    for item in raw_specs {
        let parts: Vec<&str> = item.split('|').map(str::trim).collect();
        if parts.len() >= 3 && !parts[0].is_empty() && !parts[1].is_empty() {
            let ref_paths = if parts.len() >= 4 {
                parts[3]
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .collect()
            } else {
                Vec::new()
            };
            out.push(UpstreamRepoSpec {
                alias: parts[0].to_string(),
                git_url: parts[1].to_string(),
                branch: parts[2].to_string(),
                reference_paths: ref_paths,
            });
        }
    }
    out
}

fn find_pinned_git_rev_in_cargo_toml(cargo_toml_raw: &str, git_url: &str) -> String {
    let clean_url = git_url.trim_end_matches(".git");
    for line in cargo_toml_raw.lines() {
        let t = line.trim();
        if t.starts_with('#') || !t.contains(clean_url) {
            continue;
        }
        if let Some(rev_pos) = t.find("rev") {
            let after_rev = &t[rev_pos + 3..];
            if let Some(q1) = after_rev.find('"') {
                let rest = &after_rev[q1 + 1..];
                if let Some(q2) = rest.find('"') {
                    return rest[..q2].to_string();
                }
            }
        }
    }
    String::new()
}

fn probe_remote_git_head(git_url: &str, branch: &str, allow_network: bool) -> (String, String) {
    if !allow_network {
        return (String::new(), "offline_skipped".to_string());
    }
    let ref_name = format!("refs/heads/{branch}");
    let output = Command::new("git")
        .arg("-c")
        .arg(format!("http.userAgent={GOOGLE_AGENT_UA}"))
        .arg("-c")
        .arg("http.lowSpeedLimit=1000")
        .arg("-c")
        .arg("http.lowSpeedTime=5")
        .arg("ls-remote")
        .arg(git_url)
        .arg(&ref_name)
        .output();

    match output {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            if let Some(first_tok) = stdout.split_whitespace().next()
                && first_tok.len() >= 12
                && first_tok.chars().all(|c| c.is_ascii_hexdigit())
            {
                return (first_tok.to_string(), "live_verified".to_string());
            }
            (String::new(), "branch_not_found".to_string())
        }
        _ => (String::new(), "offline_or_unreachable".to_string()),
    }
}

/// Computes a SHA-256 lock over all structural contracts inside a declarative UI QoL leaf file:
/// every `use` import, `enum` declaration & variant list, `struct` declaration & field types, and
/// `fn` signature (while stripping `const`/`static` array literal bodies so string labels, section
/// titles, tooltips, shortcut hints, and help prose remain freely editable!).
pub fn extract_qol_leaf_command_spine_sha256(raw_src: &str) -> (String, usize) {
    let mut spine_buf = String::with_capacity(2048);
    let mut in_const_array_body = false;
    let mut bracket_depth = 0_i32;
    let mut in_enum_block = false;
    let mut enum_brace_depth = 0_i32;
    let mut enum_variant_count = 0_usize;

    for line in raw_src.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        if trimmed.starts_with("#[cfg(test)]") {
            break;
        }

        if !in_const_array_body
            && (trimmed.starts_with("pub const ")
                || trimmed.starts_with("const ")
                || trimmed.starts_with("pub static ")
                || trimmed.starts_with("static "))
            && let Some(eq_pos) = trimmed.find('=')
        {
            // Lock the constant's name and type signature (`pub const MENU_CATALOG: &[Spec]`),
            // while allowing elements inside `[ ... ];` to be reorganized or reworded!
            let decl_head = trimmed[..eq_pos].trim();
            spine_buf.push_str(decl_head);
            spine_buf.push('\n');
            let rhs = &trimmed[eq_pos + 1..];
            if rhs.contains('[') {
                in_const_array_body = true;
                for b in rhs.bytes() {
                    if b == b'[' {
                        bracket_depth += 1;
                    } else if b == b']' {
                        bracket_depth -= 1;
                    }
                }
                if bracket_depth <= 0 && trimmed.ends_with(';') {
                    in_const_array_body = false;
                    bracket_depth = 0;
                }
            }
            continue;
        }

        if in_const_array_body {
            for b in trimmed.bytes() {
                if b == b'[' {
                    bracket_depth += 1;
                } else if b == b']' {
                    bracket_depth -= 1;
                }
            }
            if bracket_depth <= 0 && trimmed.ends_with(';') {
                in_const_array_body = false;
                bracket_depth = 0;
            }
            continue;
        }

        if !in_enum_block && (trimmed.starts_with("pub enum ") || trimmed.starts_with("enum ")) {
            in_enum_block = true;
            enum_brace_depth = 0;
        }
        if in_enum_block {
            let before_comment = trimmed.split("//").next().unwrap_or("").trim();
            if enum_brace_depth == 1
                && !before_comment.is_empty()
                && !before_comment.starts_with('#')
                && !before_comment.starts_with('}')
            {
                enum_variant_count += 1;
            }
            for b in before_comment.bytes() {
                if b == b'{' {
                    enum_brace_depth += 1;
                } else if b == b'}' {
                    enum_brace_depth -= 1;
                }
            }
            if enum_brace_depth <= 0 && before_comment.contains('}') {
                in_enum_block = false;
            }
        }

        let clean_code = trimmed.split("//").next().unwrap_or("").trim();
        if !clean_code.is_empty() {
            spine_buf.push_str(clean_code);
            spine_buf.push('\n');
        }
    }

    (sha256_hex(spine_buf.as_bytes()), enum_variant_count)
}

pub fn scout_whitelisted_upstream_and_local_shell(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    allow_network: bool,
) -> Result<UpstreamReferenceDigest, String> {
    let root_toml = fs::read_to_string(repo_root.join("Cargo.toml")).unwrap_or_default();
    let specs = parse_whitelisted_upstream_specs(&cfg.whitelisted_upstream_repos);
    let mut upstream_repos = Vec::with_capacity(specs.len());

    for spec in specs {
        let local_pinned_rev = find_pinned_git_rev_in_cargo_toml(&root_toml, &spec.git_url);
        let (remote_head_rev, probe_status) =
            probe_remote_git_head(&spec.git_url, &spec.branch, allow_network);
        let update_available = !local_pinned_rev.is_empty()
            && !remote_head_rev.is_empty()
            && local_pinned_rev != remote_head_rev;
        upstream_repos.push(UpstreamRepoStatus {
            alias: spec.alias,
            git_url: spec.git_url,
            branch: spec.branch,
            local_pinned_rev,
            remote_head_rev,
            update_available,
            probe_status,
            reference_paths: spec.reference_paths,
        });
    }

    let ui_dir = repo_root.join(&cfg.ui_src_dir);
    let existing_ui_module_count = fs::read_dir(&ui_dir)
        .ok()
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("rs"))
                .count()
        })
        .unwrap_or(0);

    let mut qol_leaves = Vec::new();
    for rel in &cfg.qol_leaf_files {
        if let Ok(raw) = fs::read_to_string(repo_root.join(rel)) {
            let metrics = classify_and_measure_cartridge(
                rel,
                &raw,
                cfg.max_cartridge_bytes,
                cfg.max_spine_bytes,
                cfg.soft_warn_lines,
            );
            let (spine_sha, variants) = extract_qol_leaf_command_spine_sha256(&raw);
            qol_leaves.push(QolLeafDigest {
                rel_path: rel.clone(),
                prod_bytes: metrics.prod_bytes,
                command_spine_sha256: spine_sha,
                declared_enum_variant_count: variants,
            });
        }
    }

    let digest = UpstreamReferenceDigest {
        upstream_repos,
        existing_ui_module_count,
        qol_leaves,
    };
    save_upstream_reference_digest(repo_root, &digest)?;
    Ok(digest)
}

pub fn save_upstream_reference_digest(
    repo_root: &Path,
    digest: &UpstreamReferenceDigest,
) -> Result<(), String> {
    let out_path = repo_root.join(UPSTREAM_REFERENCE_DIGEST_REL);
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut json = String::with_capacity(2048);
    json.push_str("{\n");
    json.push_str("  \"schema\": \"craft-rig.upstream-reference-digest.v1.2\",\n");
    json.push_str(&format!(
        "  \"existing_ui_module_count\": {},\n  \"workstation_ui_discipline\": \"Compare-and-contrast against existing working UI shell and whitelisted reference repositories first: 3-pane progressive disclosure, grouped menu sections instead of flat button dumps, macOS 76px traffic-light leading inset awareness, Escape dismissal, and zero invented widget chrome.\",\n  \"upstream_repos\": [\n",
        digest.existing_ui_module_count
    ));
    for (idx, repo) in digest.upstream_repos.iter().enumerate() {
        let comma = if idx + 1 < digest.upstream_repos.len() {
            ","
        } else {
            ""
        };
        let refs_joined = repo
            .reference_paths
            .iter()
            .map(|p| format!("\"{}\"", json_escape_clean(p)))
            .collect::<Vec<_>>()
            .join(", ");
        json.push_str(&format!(
            "    {{\"alias\": \"{}\", \"git_url\": \"{}\", \"branch\": \"{}\", \"local_pinned_rev\": \"{}\", \"remote_head_rev\": \"{}\", \"update_available\": {}, \"probe_status\": \"{}\", \"reference_paths\": [{}]}}{comma}\n",
            json_escape_clean(&repo.alias),
            json_escape_clean(&repo.git_url),
            json_escape_clean(&repo.branch),
            json_escape_clean(&repo.local_pinned_rev),
            json_escape_clean(&repo.remote_head_rev),
            repo.update_available,
            json_escape_clean(&repo.probe_status),
            refs_joined
        ));
    }
    json.push_str("  ],\n  \"qol_leaves\": [\n");
    for (idx, leaf) in digest.qol_leaves.iter().enumerate() {
        let comma = if idx + 1 < digest.qol_leaves.len() {
            ","
        } else {
            ""
        };
        json.push_str(&format!(
            "    {{\"path\": \"{}\", \"prod_bytes\": {}, \"command_spine_sha256\": \"{}\", \"enum_variants\": {}}}{comma}\n",
            json_escape_clean(&leaf.rel_path),
            leaf.prod_bytes,
            json_escape_clean(&leaf.command_spine_sha256),
            leaf.declared_enum_variant_count
        ));
    }
    json.push_str("  ]\n}\n");
    fs::write(&out_path, json.as_bytes()).map_err(|e| e.to_string())
}

/// Validates a bounded quality-of-life edit by a smaller model (`Station 2`) on a designated
/// `qol_leaf_files` module: requires `UPSTREAM_REFERENCE_DIGEST.json` on disk first and enforces
/// exact `command_spine_sha256` equality so zero command enum variants or signatures can drift.
pub fn verify_station2_qol_leaf_edit(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    target_rel_path: &str,
    before_src: &str,
    after_src: &str,
) -> Result<(), String> {
    if !cfg.qol_leaf_files.iter().any(|p| p == target_rel_path) {
        return Err(format!(
            "QOL_CAGE_DENIED: `{target_rel_path}` is not declared in `qol_leaf_files`"
        ));
    }
    if !repo_root.join(UPSTREAM_REFERENCE_DIGEST_REL).exists() {
        return Err(format!(
            "QOL_REFERENCE_CHECK_MISSING: run `scout-upstream` to materialize `{UPSTREAM_REFERENCE_DIGEST_REL}` and compare existing working shell patterns before editing `{target_rel_path}`"
        ));
    }
    let (before_spine, before_vars) = extract_qol_leaf_command_spine_sha256(before_src);
    let (after_spine, after_vars) = extract_qol_leaf_command_spine_sha256(after_src);
    if before_spine != after_spine || before_vars != after_vars {
        return Err(format!(
            "QOL_COMMAND_SPINE_LOCK_VIOLATED: edit to `{target_rel_path}` altered command enum variants (`{before_vars}` -> `{after_vars}`), struct fields, imports, or function signatures (`{}` != `{}`). Smaller stations may only refine static catalog labels, groupings, tooltips, shortcut hints, and help prose.",
            &before_spine[..12],
            &after_spine[..12]
        ));
    }
    let metrics = classify_and_measure_cartridge(
        target_rel_path,
        after_src,
        cfg.max_cartridge_bytes,
        cfg.max_spine_bytes,
        cfg.soft_warn_lines,
    );
    if metrics.exceeds_page_budget {
        return Err(format!(
            "QOL_LEAF_PAGE_OVERFLOW: `{target_rel_path}` weighs {} B (ceiling is {} B)",
            metrics.prod_bytes, cfg.max_cartridge_bytes
        ));
    }
    if metrics.role == CartridgeRole::MixedRoleViolation {
        return Err(format!(
            "QOL_LEAF_ROLE_VIOLATION: `{target_rel_path}` must remain a pure declarative catalog leaf"
        ));
    }
    if cfg.forbid_neuter_pronouns_in_comments {
        let bad_lines = find_neuter_pronoun_comment_lines(after_src);
        if !bad_lines.is_empty() {
            return Err(format!(
                "QOL_LEAF_PRONOUN_VIOLATION: neuter pronouns on comment lines {bad_lines:?}"
            ));
        }
    }
    for pat in &cfg.discipline_cartridge.banned_prod_patterns {
        if after_src.contains(pat) {
            return Err(format!(
                "QOL_LEAF_BANNED_PATTERN: `{target_rel_path}` introduced forbidden `{pat}`"
            ));
        }
    }
    Ok(())
}
