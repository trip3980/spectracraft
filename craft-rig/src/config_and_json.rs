// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Zero-dependency declarative `craft-rig.json`, `craft-rig/INGEST_QUEUE.json`,
//! `docs/FLEET_BATON.json`, two-tier incremental `craft-rig/VERIFICATION_GATE_RECEIPT.json` (`v3`),
//! `craft-rig/CRATE_HARDENING_LEDGER.json`, and dynamic ancestor `Cargo.toml` package resolution
//! in pure `std` Rust (`v1.0.0`).

use crate::discipline_compiler::DisciplineCartridge;
use crate::sha256::merkle_tree_hex;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const SEAL_TIER_FULL_NATIVE: &str = "FULL_NATIVE_HOST_SEAL";
pub const SEAL_TIER_SANDBOX_HEADLESS: &str = "SANDBOX_HEADLESS_AND_CONTRACT_SEAL";

pub fn default_retired_ui_member_tokens() -> Vec<String> {
    vec![
        ".reconstructed_left".to_string(),
        ".reconstructed_right".to_string(),
    ]
}

fn parse_arrow_pairs(raw: &str, key: &str) -> Vec<(String, String)> {
    extract_json_string_array(raw, key)
        .into_iter()
        .filter_map(|item| {
            let (lhs, rhs) = item.split_once("->")?;
            let l = lhs.trim().to_string();
            let r = rhs.trim().to_string();
            if l.is_empty() || r.is_empty() {
                None
            } else {
                Some((l, r))
            }
        })
        .collect()
}

#[derive(Clone, Debug)]
pub struct CraftRigRepoConfig {
    pub project_name: String,
    pub scan_roots: Vec<String>,
    pub ui_src_dir: String,
    pub sdk_public_prefixes: Vec<String>,
    pub tidy_verified_keep: Vec<String>,
    pub soft_warn_lines: usize,
    pub hard_ceiling_lines: usize,
    pub max_cartridge_bytes: usize,
    pub max_spine_bytes: usize,
    pub asset_bank_shards: Vec<String>,
    pub whitelisted_upstream_repos: Vec<String>,
    pub qol_leaf_files: Vec<String>,
    pub grandfathered_line_budgets: BTreeMap<String, usize>,
    pub enforced_doorknobs: Vec<String>,
    pub staged_doorknobs: Vec<String>,
    pub retired_ui_member_tokens: Vec<String>,
    pub oracle_anchor_files: Vec<String>,
    pub required_compile_manifests: Vec<String>,
    pub required_node_verifiers: Vec<String>,
    pub hardening_target_crates: Vec<String>,
    pub require_cargo_deny: bool,
    pub forbid_neuter_pronouns_in_comments: bool,
    pub source_manifest_crate_dir: String,
    pub repeatability_baseline_rel: String,
    pub state_ratchet_rel: String,
    pub plugin_ffi_manifests: Vec<String>,
    pub secondary_deny_configs: Vec<(String, String)>,
    pub legacy_ui_migration_pair: Option<(String, String)>,
    pub superseded_orphan_assets: Vec<String>,
    pub twin_mirror_pairs: Vec<(String, String)>,
    pub forbidden_dependency_crates: Vec<String>,
    pub max_lockfile_packages: usize,
    pub discipline_cartridge: DisciplineCartridge,
}

impl Default for CraftRigRepoConfig {
    fn default() -> Self {
        Self {
            project_name: "workspace".to_string(),
            scan_roots: vec!["crates".to_string(), "apps".to_string()],
            ui_src_dir: "apps".to_string(),
            sdk_public_prefixes: Vec::new(),
            tidy_verified_keep: Vec::new(),
            soft_warn_lines: 1200,
            hard_ceiling_lines: 1800,
            max_cartridge_bytes: 24_576,
            max_spine_bytes: 16_384,
            asset_bank_shards: Vec::new(),
            whitelisted_upstream_repos: Vec::new(),
            qol_leaf_files: Vec::new(),
            grandfathered_line_budgets: BTreeMap::new(),
            enforced_doorknobs: Vec::new(),
            staged_doorknobs: Vec::new(),
            retired_ui_member_tokens: default_retired_ui_member_tokens(),
            oracle_anchor_files: Vec::new(),
            required_compile_manifests: vec!["Cargo.toml".to_string()],
            required_node_verifiers: Vec::new(),
            hardening_target_crates: Vec::new(),
            require_cargo_deny: false,
            forbid_neuter_pronouns_in_comments: false,
            source_manifest_crate_dir: String::new(),
            repeatability_baseline_rel: String::new(),
            state_ratchet_rel: "STATE.json".to_string(),
            plugin_ffi_manifests: Vec::new(),
            secondary_deny_configs: Vec::new(),
            legacy_ui_migration_pair: None,
            superseded_orphan_assets: Vec::new(),
            twin_mirror_pairs: Vec::new(),
            forbidden_dependency_crates: Vec::new(),
            max_lockfile_packages: 850,
            discipline_cartridge: DisciplineCartridge::default(),
        }
    }
}

impl CraftRigRepoConfig {
    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        Ok(Self::parse_json_str(&raw))
    }

    pub fn parse_json_str(raw: &str) -> Self {
        let layer_pairs = parse_arrow_pairs(raw, "forbidden_layer_imports");
        let twin_mirror_pairs = parse_arrow_pairs(raw, "twin_mirror_pairs");
        let secondary_deny_configs = parse_arrow_pairs(raw, "secondary_deny_configs");
        let legacy_ui_migration_pair = extract_json_string(raw, "legacy_ui_migration_pair")
            .and_then(|s| {
                let (old_d, new_d) = s.split_once("->")?;
                Some((old_d.trim().to_string(), new_d.trim().to_string()))
            });

        let cartridge = DisciplineCartridge {
            profile_id: extract_json_string(raw, "discipline_profile_id")
                .unwrap_or_else(|| "universal-minimal".to_string()),
            philosophy_summary: extract_json_string(raw, "discipline_philosophy")
                .unwrap_or_else(|| "Agnostic baseline cartridge.".to_string()),
            forbidden_file_suffixes: extract_json_string_array(raw, "forbidden_file_suffixes"),
            banned_prod_patterns: extract_json_string_array(raw, "banned_prod_patterns"),
            forbidden_layer_imports: layer_pairs,
            human_sensory_gates: extract_json_string_array(raw, "human_sensory_gates"),
        };

        let mut compile_manifests = extract_json_string_array(raw, "required_compile_manifests");
        if compile_manifests.is_empty() {
            compile_manifests.push("Cargo.toml".to_string());
        }

        let scan_roots = extract_json_string_array(raw, "scan_roots");
        let mut hardening_crates = extract_json_string_array(raw, "hardening_target_crates");
        if hardening_crates.is_empty() {
            hardening_crates = scan_roots.clone();
        }

        let mut retired_tokens = default_retired_ui_member_tokens();
        for extra in extract_json_string_array(raw, "retired_ui_member_tokens") {
            if !retired_tokens.contains(&extra) {
                retired_tokens.push(extra);
            }
        }

        Self {
            project_name: extract_json_string(raw, "project_name")
                .unwrap_or_else(|| "workspace".to_string()),
            scan_roots,
            ui_src_dir: extract_json_string(raw, "ui_src_dir")
                .unwrap_or_else(|| "apps".to_string()),
            sdk_public_prefixes: extract_json_string_array(raw, "sdk_public_prefixes"),
            tidy_verified_keep: extract_json_string_array(raw, "tidy_verified_keep"),
            soft_warn_lines: extract_json_usize(raw, "soft_warn_lines").unwrap_or(1200),
            hard_ceiling_lines: extract_json_usize(raw, "hard_ceiling_lines").unwrap_or(1800),
            max_cartridge_bytes: extract_json_usize(raw, "max_cartridge_bytes").unwrap_or(24_576),
            max_spine_bytes: extract_json_usize(raw, "max_spine_bytes").unwrap_or(16_384),
            asset_bank_shards: extract_json_string_array(raw, "asset_bank_shards"),
            whitelisted_upstream_repos: extract_json_string_array(
                raw,
                "whitelisted_upstream_repos",
            ),
            qol_leaf_files: extract_json_string_array(raw, "qol_leaf_files"),
            grandfathered_line_budgets: extract_json_usize_map(raw, "grandfathered_line_budgets"),
            enforced_doorknobs: extract_json_string_array(raw, "enforced_doorknobs"),
            staged_doorknobs: extract_json_string_array(raw, "staged_doorknobs"),
            retired_ui_member_tokens: retired_tokens,
            oracle_anchor_files: extract_json_string_array(raw, "oracle_anchor_files"),
            required_compile_manifests: compile_manifests,
            required_node_verifiers: extract_json_string_array(raw, "required_node_verifiers"),
            hardening_target_crates: hardening_crates,
            require_cargo_deny: extract_json_bool(raw, "require_cargo_deny").unwrap_or(false),
            forbid_neuter_pronouns_in_comments: extract_json_bool(
                raw,
                "forbid_neuter_pronouns_in_comments",
            )
            .unwrap_or(false),
            source_manifest_crate_dir: extract_json_string(raw, "source_manifest_crate_dir")
                .unwrap_or_default(),
            repeatability_baseline_rel: extract_json_string(raw, "repeatability_baseline_rel")
                .unwrap_or_default(),
            state_ratchet_rel: extract_json_string(raw, "state_ratchet_rel")
                .unwrap_or_else(|| "STATE.json".to_string()),
            plugin_ffi_manifests: extract_json_string_array(raw, "plugin_ffi_manifests"),
            secondary_deny_configs,
            legacy_ui_migration_pair,
            superseded_orphan_assets: extract_json_string_array(raw, "superseded_orphan_assets"),
            twin_mirror_pairs,
            forbidden_dependency_crates: extract_json_string_array(
                raw,
                "forbidden_dependency_crates",
            ),
            max_lockfile_packages: extract_json_usize(raw, "max_lockfile_packages").unwrap_or(850),
            discipline_cartridge: cartridge,
        }
    }
}

/// Extracts `[package] name = "..."` from a `Cargo.toml` body without external TOML crates.
pub fn extract_cargo_toml_package_name(cargo_toml_raw: &str) -> Option<String> {
    let mut in_package = false;
    for line in cargo_toml_raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_package = trimmed == "[package]";
            continue;
        }
        if in_package && let Some(rest) = trimmed.strip_prefix("name") {
            let rest = rest.trim_start();
            if let Some(after_eq) = rest.strip_prefix('=') {
                let val = after_eq.trim();
                if let Some(stripped) = val.strip_prefix('"')
                    && let Some(end_q) = stripped.find('"')
                {
                    let pkg = stripped[..end_q].trim();
                    if !pkg.is_empty() {
                        return Some(pkg.to_string());
                    }
                }
            }
        }
    }
    None
}

/// Dynamically resolves `(owning_compile_manifest_rel, Some(package_name))` for any `.rs` file in
/// any Cargo project by walking ancestor directories up to `repo_root`.
/// Used by Single-Crate `--lib` Phone-Booth verification so checks compile only the single edited
/// crate instead of grinding across unrelated workspace members.
pub fn resolve_owning_manifest_and_package_for_file(
    repo_root: &Path,
    target_rel_file: &str,
    cfg: &CraftRigRepoConfig,
) -> (String, Option<String>) {
    let norm = target_rel_file.trim().replace('\\', "/");
    let mut cursor_opt = Path::new(&norm).parent();
    let mut nearest_pkg_manifest: Option<(String, Option<String>, bool)> = None;

    while let Some(dir_rel) = cursor_opt {
        let candidate_rel = if dir_rel.as_os_str().is_empty() {
            "Cargo.toml".to_string()
        } else {
            format!(
                "{}/Cargo.toml",
                dir_rel.to_string_lossy().replace('\\', "/")
            )
        };
        let full = repo_root.join(&candidate_rel);
        if let Ok(raw) = fs::read_to_string(&full) {
            let pkg_name = extract_cargo_toml_package_name(&raw);
            let has_workspace = raw.lines().any(|l| l.trim() == "[workspace]");
            if nearest_pkg_manifest.is_none() && pkg_name.is_some() {
                nearest_pkg_manifest = Some((candidate_rel.clone(), pkg_name, has_workspace));
            }
            if cfg.required_compile_manifests.contains(&candidate_rel) || has_workspace {
                let resolved_pkg = nearest_pkg_manifest
                    .as_ref()
                    .and_then(|(_, p, _)| p.clone())
                    .or_else(|| extract_cargo_toml_package_name(&raw));
                return (candidate_rel, resolved_pkg);
            }
        }
        if dir_rel.as_os_str().is_empty() {
            break;
        }
        cursor_opt = dir_rel.parent();
    }

    if let Some((manifest_rel, pkg, _)) = nearest_pkg_manifest {
        return (manifest_rel, pkg);
    }

    // Fallback prefix match against `cfg.required_compile_manifests` when running on virtual trees.
    for m in &cfg.required_compile_manifests {
        if m != "Cargo.toml"
            && let Some(dir) = m.strip_suffix("/Cargo.toml")
            && norm.starts_with(&format!("{dir}/"))
        {
            return (m.clone(), None);
        }
    }
    ("Cargo.toml".to_string(), None)
}

/// Inspects `craft-rig/INGEST_QUEUE.json` for any `"pending"` or `"in_progress"` bite.
pub fn inspect_pending_ingest_bite(raw_queue_json: &str) -> Option<(String, usize)> {
    let bites_pos = raw_queue_json.find("\"bites\"")?;
    let slice = &raw_queue_json[bites_pos..];
    let mut cursor = 0_usize;
    let mut bite_number = 0_usize;
    while let Some(id_rel) = slice[cursor..].find("\"bite_id\"") {
        let obj_slice = &slice[cursor + id_rel..];
        let next_bite_rel = obj_slice[9..]
            .find("\"bite_id\"")
            .map(|p| p + 9)
            .unwrap_or(obj_slice.len());
        let window = &obj_slice[..next_bite_rel];
        bite_number += 1;
        if let Some(bite_id) = extract_json_string(window, "bite_id")
            && let Some(status) = extract_json_string(window, "status")
            && matches!(status.as_str(), "pending" | "in_progress")
        {
            return Some((bite_id, bite_number));
        }
        cursor += id_rel + 9;
    }
    None
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveBatonSnapshot {
    pub unread_400_line_rooms: usize,
    pub open_easy: usize,
    pub open_medium: usize,
    pub next_hard_card: Option<(String, usize)>,
    pub clean_baseline_green_gate_verified: bool,
}

/// Compares live `.rs` file SHA-256 digests and line counts against `docs/FLEET_BATON.json`,
/// including `clean_baseline_green_gate_verified` so unverified edits never masquerade as green.
pub fn inspect_live_fleet_baton(
    baton_raw: &str,
    live_file_digests_and_lines: &BTreeMap<String, (String, usize)>,
) -> LiveBatonSnapshot {
    let open_easy = count_active_cards_in_queue_section(baton_raw, "tier1_peon_queue");
    let open_medium = count_active_cards_in_queue_section(baton_raw, "tier2_structural_queue");
    let hard_ids = list_active_card_ids_in_queue_section(baton_raw, "tier3_kingpin_queue");
    let next_hard_card = hard_ids
        .first()
        .map(|first_id| (first_id.clone(), hard_ids.len()));
    let clean_baseline_green_gate_verified =
        extract_json_bool(baton_raw, "clean_baseline_green_gate_verified").unwrap_or(true);

    let tmap_slice = match baton_raw.find("\"territory_map\"") {
        Some(idx) => &baton_raw[idx..],
        None => "",
    };

    let mut unread_rooms = 0_usize;
    for (rel_path, (live_sha, line_count)) in live_file_digests_and_lines {
        let total_blocks = (*line_count).max(1).div_ceil(400);
        let key_needle = format!("\"{rel_path}\"");
        let Some(kpos) = tmap_slice.find(&key_needle) else {
            unread_rooms += total_blocks;
            continue;
        };
        let entry_tail = &tmap_slice[kpos + key_needle.len()..];
        let entry_end =
            find_matching_brace_window(entry_tail).unwrap_or(entry_tail.len().min(4096));
        let entry_window = &entry_tail[..entry_end];

        let recorded_sha = extract_json_string(entry_window, "sha256").unwrap_or_default();
        if recorded_sha != *live_sha {
            unread_rooms += total_blocks;
        } else {
            let unpatrolled_in_entry = entry_window.matches("\"patrolled\": false").count()
                + entry_window.matches("\"patrolled\":false").count();
            unread_rooms += unpatrolled_in_entry;
        }
    }

    LiveBatonSnapshot {
        unread_400_line_rooms: unread_rooms,
        open_easy,
        open_medium,
        next_hard_card,
        clean_baseline_green_gate_verified,
    }
}

/// Updates `"clean_baseline_green_gate_verified": true/false` in `docs/FLEET_BATON.json`.
pub fn set_baton_clean_baseline_verified(
    baton_path: &Path,
    verified: bool,
) -> Result<bool, String> {
    if !baton_path.exists() {
        return Ok(false);
    }
    let raw = fs::read_to_string(baton_path).map_err(|e| e.to_string())?;
    let val_str = if verified { "true" } else { "false" };
    let updated = raw
        .replacen(
            "\"clean_baseline_green_gate_verified\": false",
            &format!("\"clean_baseline_green_gate_verified\": {val_str}"),
            1,
        )
        .replacen(
            "\"clean_baseline_green_gate_verified\": true",
            &format!("\"clean_baseline_green_gate_verified\": {val_str}"),
            1,
        );
    if updated != raw {
        fs::write(baton_path, updated.as_bytes()).map_err(|e| e.to_string())?;
        return Ok(true);
    }
    Ok(false)
}

/// Persistent machine receipt (`schema_version: 3`, backward-compatible with `v1` and `v2`)
/// recording per-step checkpoints AND hardware admission tier (`FULL_NATIVE_HOST_SEAL` vs
/// `SANDBOX_HEADLESS_AND_CONTRACT_SEAL`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerificationGateReceipt {
    pub verified_tree_merkle_sha256: String,
    pub in_progress_tree_merkle_sha256: String,
    pub verification_tier: String,
    pub completed_gate_steps: Vec<String>,
    pub headless_clutch_manifests: Vec<String>,
    pub deferred_native_gui_manifests: Vec<String>,
    pub checked_manifests_count: usize,
    pub cargo_deny_verified: bool,
    pub node_verifiers_count: usize,
}

impl Default for VerificationGateReceipt {
    fn default() -> Self {
        Self {
            verified_tree_merkle_sha256: String::new(),
            in_progress_tree_merkle_sha256: String::new(),
            verification_tier: SEAL_TIER_FULL_NATIVE.to_string(),
            completed_gate_steps: Vec::new(),
            headless_clutch_manifests: Vec::new(),
            deferred_native_gui_manifests: Vec::new(),
            checked_manifests_count: 0,
            cargo_deny_verified: false,
            node_verifiers_count: 0,
        }
    }
}

impl VerificationGateReceipt {
    /// Returns already-passed gate step IDs strictly if `in_progress_tree_merkle_sha256`
    /// or `verified_tree_merkle_sha256` matches `live_seal_merkle`.
    /// When `require_full_native == true`, excludes any previously deferred or headless GUI steps
    /// so `16 GiB` CI runs full native `rustc` on those GUI shells.
    pub fn reusable_steps_for_merkle(&self, live_seal_merkle: &str) -> Vec<String> {
        self.reusable_steps_for_merkle_with_policy(live_seal_merkle, false)
    }

    pub fn reusable_steps_for_merkle_with_policy(
        &self,
        live_seal_merkle: &str,
        require_full_native: bool,
    ) -> Vec<String> {
        if self.in_progress_tree_merkle_sha256 != live_seal_merkle
            && self.verified_tree_merkle_sha256 != live_seal_merkle
        {
            return Vec::new();
        }
        if !require_full_native {
            return self.completed_gate_steps.clone();
        }
        self.completed_gate_steps
            .iter()
            .filter(|step| {
                let Some(m) = step.strip_prefix("manifest:") else {
                    return true;
                };
                !self.deferred_native_gui_manifests.iter().any(|d| d == m)
                    && !self.headless_clutch_manifests.iter().any(|h| h == m)
            })
            .cloned()
            .collect()
    }
}

pub fn load_verification_gate_receipt(path: &Path) -> Option<VerificationGateReceipt> {
    let raw = fs::read_to_string(path).ok()?;
    let verified_sha = extract_json_string(&raw, "verified_tree_merkle_sha256").unwrap_or_default();
    let in_prog_sha = extract_json_string(&raw, "in_progress_tree_merkle_sha256")
        .unwrap_or_else(|| verified_sha.clone());
    if verified_sha.len() != 64 && in_prog_sha.len() != 64 {
        return None;
    }
    let deferred = extract_json_string_array(&raw, "deferred_native_gui_manifests");
    let headless = extract_json_string_array(&raw, "headless_clutch_manifests");
    let default_tier = if deferred.is_empty() && headless.is_empty() {
        SEAL_TIER_FULL_NATIVE
    } else {
        SEAL_TIER_SANDBOX_HEADLESS
    };
    Some(VerificationGateReceipt {
        verified_tree_merkle_sha256: if verified_sha.len() == 64 {
            verified_sha
        } else {
            String::new()
        },
        in_progress_tree_merkle_sha256: if in_prog_sha.len() == 64 {
            in_prog_sha
        } else {
            String::new()
        },
        verification_tier: extract_json_string(&raw, "verification_tier")
            .unwrap_or_else(|| default_tier.to_string()),
        completed_gate_steps: extract_json_string_array(&raw, "completed_gate_steps"),
        headless_clutch_manifests: headless,
        deferred_native_gui_manifests: deferred,
        checked_manifests_count: extract_json_usize(&raw, "checked_manifests_count").unwrap_or(0),
        cargo_deny_verified: extract_json_bool(&raw, "cargo_deny_verified").unwrap_or(false),
        node_verifiers_count: extract_json_usize(&raw, "node_verifiers_count").unwrap_or(0),
    })
}

fn format_json_string_array(items: &[String]) -> String {
    let mut out = String::from("[");
    for (idx, item) in items.iter().enumerate() {
        if idx > 0 {
            out.push_str(", ");
        }
        out.push('"');
        out.push_str(&item.replace('\\', "\\\\").replace('"', "\\\""));
        out.push('"');
    }
    out.push(']');
    out
}

pub fn save_verification_gate_receipt(
    path: &Path,
    rec: &VerificationGateReceipt,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let steps_json = format_json_string_array(&rec.completed_gate_steps);
    let headless_json = format_json_string_array(&rec.headless_clutch_manifests);
    let deferred_json = format_json_string_array(&rec.deferred_native_gui_manifests);
    let tier = if rec.verification_tier.is_empty() {
        SEAL_TIER_FULL_NATIVE
    } else {
        rec.verification_tier.as_str()
    };

    let body = format!(
        "{{\n  \"schema_version\": 3,\n  \"verified_tree_merkle_sha256\": \"{}\",\n  \"in_progress_tree_merkle_sha256\": \"{}\",\n  \"verification_tier\": \"{}\",\n  \"completed_gate_steps\": {},\n  \"headless_clutch_manifests\": {},\n  \"deferred_native_gui_manifests\": {},\n  \"checked_manifests_count\": {},\n  \"cargo_deny_verified\": {},\n  \"node_verifiers_count\": {}\n}}\n",
        rec.verified_tree_merkle_sha256,
        rec.in_progress_tree_merkle_sha256,
        tier,
        steps_json,
        headless_json,
        deferred_json,
        rec.checked_manifests_count,
        if rec.cargo_deny_verified {
            "true"
        } else {
            "false"
        },
        rec.node_verifiers_count
    );
    fs::write(path, body.as_bytes()).map_err(|e| e.to_string())
}

/// Default sandbox-aware seal check (`require_full_native == false`).
pub fn check_release_seal_freshness(
    receipt: Option<&VerificationGateReceipt>,
    live_seal_merkle: &str,
    baton_clean_flag: bool,
) -> Option<String> {
    check_release_seal_freshness_with_policy(receipt, live_seal_merkle, baton_clean_flag, false)
}

/// Policy-parameterized seal check: when `require_full_native == true` (`16 GiB` GitHub Actions CI),
/// rejects receipts that deferred native GUI compilation inside a `4 GiB` sandbox.
pub fn check_release_seal_freshness_with_policy(
    receipt: Option<&VerificationGateReceipt>,
    live_seal_merkle: &str,
    baton_clean_flag: bool,
    require_full_native: bool,
) -> Option<String> {
    if let Some(rec) = receipt
        && rec.verified_tree_merkle_sha256 != live_seal_merkle
        && rec.in_progress_tree_merkle_sha256 == live_seal_merkle
        && !rec.completed_gate_steps.is_empty()
    {
        return Some(format!(
            "partial verify-green checkpoint ({} step(s) saved at HEAD; re-run verify-green to resume)",
            rec.completed_gate_steps.len()
        ));
    }
    if !baton_clean_flag {
        return Some(
            "docs/FLEET_BATON.json has clean_baseline_green_gate_verified=false".to_string(),
        );
    }
    let Some(rec) = receipt else {
        return Some(
            "missing craft-rig/VERIFICATION_GATE_RECEIPT.json compile witness".to_string(),
        );
    };
    if rec.verified_tree_merkle_sha256 != live_seal_merkle {
        let prev_preview = if rec.verified_tree_merkle_sha256.is_empty() {
            "unsealed"
        } else {
            &rec.verified_tree_merkle_sha256[..12.min(rec.verified_tree_merkle_sha256.len())]
        };
        return Some(format!(
            "workspace seal Merkle {} differs from last verified compile seal {}",
            &live_seal_merkle[..12.min(live_seal_merkle.len())],
            prev_preview
        ));
    }
    if require_full_native
        && (!rec.deferred_native_gui_manifests.is_empty()
            || !rec.headless_clutch_manifests.is_empty()
            || rec.verification_tier != SEAL_TIER_FULL_NATIVE)
    {
        return Some(format!(
            "receipt tier is `{}` (deferred={:?}, headless={:?}); `--require-full-native` requires 100% native GUI compilation",
            rec.verification_tier, rec.deferred_native_gui_manifests, rec.headless_clutch_manifests
        ));
    }
    None
}

/// Computes a deterministic per-crate SHA-256 Merkle digest for every directory in `crate_roots`.
pub fn compute_per_crate_merkle_digests(
    crate_roots: &[String],
    file_digests: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for root in crate_roots {
        let clean_root = root.trim_end_matches('/');
        let prefix = format!("{clean_root}/");
        let subset: BTreeMap<String, String> = file_digests
            .iter()
            .filter(|(rel, _)| rel.starts_with(&prefix) || rel.as_str() == clean_root)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if !subset.is_empty() {
            out.insert(clean_root.to_string(), merkle_tree_hex(&subset));
        }
    }
    out
}

pub fn load_crate_hardening_ledger(path: &Path) -> BTreeMap<String, String> {
    let Ok(raw) = fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    extract_json_string_map(&raw, "hardened_crate_merkles")
}

pub fn save_crate_hardening_ledger(
    path: &Path,
    ledger: &BTreeMap<String, String>,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut body = String::from("{\n  \"schema_version\": 1,\n  \"hardened_crate_merkles\": {\n");
    let total = ledger.len();
    for (idx, (crate_dir, sha)) in ledger.iter().enumerate() {
        let comma = if idx + 1 < total { "," } else { "" };
        body.push_str(&format!("    \"{crate_dir}\": \"{sha}\"{comma}\n"));
    }
    body.push_str("  }\n}\n");
    fs::write(path, body.as_bytes()).map_err(|e| e.to_string())
}

/// Evaluates `(hardened_at_current_sha_count, total_present_crates, next_unhardened_or_stale_crate)`.
pub fn evaluate_crate_hardening_progress(
    crate_roots: &[String],
    live_crate_merkles: &BTreeMap<String, String>,
    ledger: &BTreeMap<String, String>,
) -> (usize, usize, Option<String>) {
    let mut done = 0_usize;
    let mut total = 0_usize;
    let mut next_target: Option<String> = None;

    for raw_root in crate_roots {
        let key = raw_root.trim_end_matches('/');
        let Some(live_sha) = live_crate_merkles.get(key) else {
            continue;
        };
        total += 1;
        if ledger.get(key) == Some(live_sha) {
            done += 1;
        } else if next_target.is_none() {
            next_target = Some(key.to_string());
        }
    }
    (done, total, next_target)
}

fn find_matching_brace_window(s: &str) -> Option<usize> {
    let open_idx = s.find('{')?;
    let bytes = s.as_bytes();
    let mut depth = 0_usize;
    let mut in_str = false;
    let mut i = open_idx;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(i + 1);
            }
        }
        i += 1;
    }
    None
}

fn slice_array_for_key<'a>(raw: &'a str, key: &str) -> &'a str {
    let needle = format!("\"{key}\"");
    let Some(kpos) = raw.find(&needle) else {
        return "";
    };
    let tail = &raw[kpos + needle.len()..];
    let Some(open_b) = tail.find('[') else {
        return "";
    };
    let bytes = tail.as_bytes();
    let mut depth = 0_usize;
    let mut in_str = false;
    let mut i = open_b;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == b'[' {
            depth += 1;
        } else if b == b']' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return &tail[open_b..=i];
            }
        }
        i += 1;
    }
    ""
}

fn count_active_cards_in_queue_section(raw: &str, key: &str) -> usize {
    list_active_card_ids_in_queue_section(raw, key).len()
}

fn list_active_card_ids_in_queue_section(raw: &str, key: &str) -> Vec<String> {
    let arr = slice_array_for_key(raw, key);
    let mut out = Vec::new();
    let mut cursor = 0_usize;
    while let Some(rel_open) = arr[cursor..].find('{') {
        let sub = &arr[cursor + rel_open..];
        let Some(end_obj) = find_matching_brace_window(sub) else {
            break;
        };
        let card_obj = &sub[..end_obj];
        if let Some(st) = extract_json_string(card_obj, "status")
            && matches!(st.as_str(), "open" | "patched_awaiting_cargo_test")
            && let Some(cid) = extract_json_string(card_obj, "id")
        {
            out.push(cid);
        }
        cursor += rel_open + end_obj;
    }
    out
}

pub fn extract_json_string(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let start = raw.find(&needle)? + needle.len();
    let after_colon = raw[start..].find(':')? + start + 1;
    let first_quote = raw[after_colon..].find('"')? + after_colon + 1;
    parse_escaped_json_string(&raw[first_quote..]).map(|(s, _)| s)
}

pub fn extract_json_bool(raw: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{key}\"");
    let start = raw.find(&needle)? + needle.len();
    let after_colon = raw[start..].find(':')? + start + 1;
    let trimmed = raw[after_colon..].trim_start();
    if trimmed.starts_with("true") {
        Some(true)
    } else if trimmed.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

pub fn extract_json_usize(raw: &str, key: &str) -> Option<usize> {
    let needle = format!("\"{key}\"");
    let start = raw.find(&needle)? + needle.len();
    let after_colon = raw[start..].find(':')? + start + 1;
    let trimmed = raw[after_colon..].trim_start();
    let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<usize>().ok()
}

pub fn extract_json_string_array(raw: &str, key: &str) -> Vec<String> {
    let slice = slice_array_for_key(raw, key);
    if slice.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut idx = 1_usize;
    let bytes = slice.as_bytes();
    while idx < bytes.len() {
        if bytes[idx] == b']' {
            break;
        }
        if bytes[idx] == b'"'
            && let Some((val, consumed)) = parse_escaped_json_string(&slice[idx + 1..])
        {
            out.push(val);
            idx += 1 + consumed;
            continue;
        }
        idx += 1;
    }
    out
}

pub fn extract_json_string_map(raw: &str, key: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let needle = format!("\"{key}\"");
    let Some(kpos) = raw.find(&needle) else {
        return map;
    };
    let rest = &raw[kpos + needle.len()..];
    let Some(o_open) = rest.find('{') else {
        return map;
    };
    let Some(end_rel) = find_matching_brace_window(&rest[o_open..]) else {
        return map;
    };
    let slice = &rest[o_open + 1..o_open + end_rel - 1];
    let bytes = slice.as_bytes();
    let mut idx = 0_usize;
    while idx < bytes.len() {
        if bytes[idx] == b'"'
            && let Some((entry_key, consumed_k)) = parse_escaped_json_string(&slice[idx + 1..])
        {
            idx += 1 + consumed_k;
            if let Some(colon_rel) = slice[idx..].find(':') {
                idx += colon_rel + 1;
                if let Some(q_rel) = slice[idx..].find('"') {
                    idx += q_rel + 1;
                    if let Some((entry_val, consumed_v)) = parse_escaped_json_string(&slice[idx..])
                    {
                        idx += consumed_v;
                        map.insert(entry_key, entry_val);
                        continue;
                    }
                }
            }
        }
        idx += 1;
    }
    map
}

pub fn extract_json_usize_map(raw: &str, key: &str) -> BTreeMap<String, usize> {
    let mut map = BTreeMap::new();
    let needle = format!("\"{key}\"");
    let Some(kpos) = raw.find(&needle) else {
        return map;
    };
    let rest = &raw[kpos + needle.len()..];
    let Some(o_open) = rest.find('{') else {
        return map;
    };
    let slice = &rest[o_open + 1..];
    let bytes = slice.as_bytes();
    let mut idx = 0_usize;
    while idx < bytes.len() {
        if bytes[idx] == b'}' {
            break;
        }
        if bytes[idx] == b'"'
            && let Some((entry_key, consumed)) = parse_escaped_json_string(&slice[idx + 1..])
        {
            idx += 1 + consumed;
            if let Some(colon_rel) = slice[idx..].find(':') {
                idx += colon_rel + 1;
                while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
                    idx += 1;
                }
                let num_start = idx;
                while idx < bytes.len() && bytes[idx].is_ascii_digit() {
                    idx += 1;
                }
                if let Ok(num) = slice[num_start..idx].parse::<usize>() {
                    map.insert(entry_key, num);
                }
                continue;
            }
        }
        idx += 1;
    }
    map
}

fn parse_escaped_json_string(s: &str) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    let mut out = String::new();
    let mut i = 0_usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            let next = bytes[i + 1];
            match next {
                b'"' | b'\\' | b'/' => out.push(next as char),
                b'n' => out.push('\n'),
                b't' => out.push('\t'),
                b'r' => out.push('\r'),
                other => out.push(other as char),
            }
            i += 2;
        } else if bytes[i] == b'"' {
            return Some((out, i + 1));
        } else {
            let ch = s[i..].chars().next()?;
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    None
}
