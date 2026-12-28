#![forbid(unsafe_code)]
//! Zero-dependency declarative `craft-rig.json`, `craft-rig/INGEST_QUEUE.json`,
//! `docs/FLEET_BATON.json`, incremental `craft-rig/VERIFICATION_GATE_RECEIPT.json` (`v2`), and
//! `craft-rig/CRATE_HARDENING_LEDGER.json` reader/writer in pure `std` Rust (`v0.5`).

use crate::discipline_compiler::DisciplineCartridge;
use crate::sha256::merkle_tree_hex;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct CraftRigRepoConfig {
    pub project_name: String,
    pub scan_roots: Vec<String>,
    pub ui_src_dir: String,
    pub sdk_public_prefixes: Vec<String>,
    pub tidy_verified_keep: Vec<String>,
    pub soft_warn_lines: usize,
    pub hard_ceiling_lines: usize,
    pub grandfathered_line_budgets: BTreeMap<String, usize>,
    pub enforced_doorknobs: Vec<String>,
    pub staged_doorknobs: Vec<String>,
    pub oracle_anchor_files: Vec<String>,
    pub required_compile_manifests: Vec<String>,
    pub required_node_verifiers: Vec<String>,
    pub hardening_target_crates: Vec<String>,
    pub require_cargo_deny: bool,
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
            grandfathered_line_budgets: BTreeMap::new(),
            enforced_doorknobs: Vec::new(),
            staged_doorknobs: Vec::new(),
            oracle_anchor_files: Vec::new(),
            required_compile_manifests: vec!["Cargo.toml".to_string()],
            required_node_verifiers: Vec::new(),
            hardening_target_crates: Vec::new(),
            require_cargo_deny: false,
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
        let layer_pairs: Vec<(String, String)> =
            extract_json_string_array(raw, "forbidden_layer_imports")
                .into_iter()
                .filter_map(|item| {
                    let (lhs, rhs) = item.split_once("->")?;
                    Some((lhs.trim().to_string(), rhs.trim().to_string()))
                })
                .collect();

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
            grandfathered_line_budgets: extract_json_usize_map(raw, "grandfathered_line_budgets"),
            enforced_doorknobs: extract_json_string_array(raw, "enforced_doorknobs"),
            staged_doorknobs: extract_json_string_array(raw, "staged_doorknobs"),
            oracle_anchor_files: extract_json_string_array(raw, "oracle_anchor_files"),
            required_compile_manifests: compile_manifests,
            required_node_verifiers: extract_json_string_array(raw, "required_node_verifiers"),
            hardening_target_crates: hardening_crates,
            require_cargo_deny: extract_json_bool(raw, "require_cargo_deny").unwrap_or(false),
            discipline_cartridge: cartridge,
        }
    }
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

/// Persistent machine receipt (`schema_version: 2`, backward-compatible with `v1`) supporting
/// per-step checkpointing (`in_progress_tree_merkle_sha256` + `completed_gate_steps`) so an
/// interrupted container session resumes straight at the next unverified manifest without
/// recompiling already-verified manifests—while still blocking `ConvergedGreen` until
/// `verified_tree_merkle_sha256` matches the live workspace Merkle hash.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VerificationGateReceipt {
    pub verified_tree_merkle_sha256: String,
    pub in_progress_tree_merkle_sha256: String,
    pub completed_gate_steps: Vec<String>,
    pub checked_manifests_count: usize,
    pub cargo_deny_verified: bool,
    pub node_verifiers_count: usize,
}

impl VerificationGateReceipt {
    /// Returns the list of already-passed gate step IDs strictly if `in_progress_tree_merkle_sha256`
    /// or `verified_tree_merkle_sha256` matches `live_seal_merkle`.
    pub fn reusable_steps_for_merkle(&self, live_seal_merkle: &str) -> Vec<String> {
        if self.in_progress_tree_merkle_sha256 == live_seal_merkle
            || self.verified_tree_merkle_sha256 == live_seal_merkle
        {
            self.completed_gate_steps.clone()
        } else {
            Vec::new()
        }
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
        completed_gate_steps: extract_json_string_array(&raw, "completed_gate_steps"),
        checked_manifests_count: extract_json_usize(&raw, "checked_manifests_count").unwrap_or(0),
        cargo_deny_verified: extract_json_bool(&raw, "cargo_deny_verified").unwrap_or(false),
        node_verifiers_count: extract_json_usize(&raw, "node_verifiers_count").unwrap_or(0),
    })
}

pub fn save_verification_gate_receipt(
    path: &Path,
    rec: &VerificationGateReceipt,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut steps_json = String::from("[");
    for (idx, step) in rec.completed_gate_steps.iter().enumerate() {
        if idx > 0 {
            steps_json.push_str(", ");
        }
        steps_json.push('"');
        steps_json.push_str(&step.replace('\\', "\\\\").replace('"', "\\\""));
        steps_json.push('"');
    }
    steps_json.push(']');

    let body = format!(
        "{{\n  \"schema_version\": 2,\n  \"verified_tree_merkle_sha256\": \"{}\",\n  \"in_progress_tree_merkle_sha256\": \"{}\",\n  \"completed_gate_steps\": {},\n  \"checked_manifests_count\": {},\n  \"cargo_deny_verified\": {},\n  \"node_verifiers_count\": {}\n}}\n",
        rec.verified_tree_merkle_sha256,
        rec.in_progress_tree_merkle_sha256,
        steps_json,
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

/// Returns `None` strictly when `baton_clean_flag == true` AND `receipt.verified_tree_merkle_sha256`
/// matches `live_seal_merkle`; otherwise returns `Some(reason)` blocking premature `ConvergedGreen`
/// (and reporting how many checkpointed steps are already saved at `live_seal_merkle`).
pub fn check_release_seal_freshness(
    receipt: Option<&VerificationGateReceipt>,
    live_seal_merkle: &str,
    baton_clean_flag: bool,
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
