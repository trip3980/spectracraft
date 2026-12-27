#![forbid(unsafe_code)]
//! Zero-dependency declarative `craft-rig.json`, `craft-rig/INGEST_QUEUE.json`,
//! `docs/FLEET_BATON.json`, `STATE.json` / `SOURCE-SHA256.json` lock inspector, and
//! `craft-rig/CRATE_VERIFICATION_LEDGER.json` Merkle-pinned crate verification tracker (v0.3).

use crate::discipline_compiler::DisciplineCartridge;
use crate::sha256::{merkle_tree_hex, sha256_hex};
use std::collections::{BTreeMap, BTreeSet};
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

        Self {
            project_name: extract_json_string(raw, "project_name")
                .unwrap_or_else(|| "workspace".to_string()),
            scan_roots: extract_json_string_array(raw, "scan_roots"),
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
            discipline_cartridge: cartridge,
        }
    }
}

/// Discovers SHA-256-locked `.rs` files across `STATE.json` (`verified_sha256_map` blocks) and
/// `spectracraft-mono/SOURCE-SHA256.json` so CraftRig distinguishes frozen ratchet files from
/// unsealed monoliths that can and must be decomposed below `hard_ceiling_lines`.
pub fn inspect_locked_ratchet_files(repo_root: &Path) -> BTreeSet<String> {
    let mut locked = BTreeSet::new();

    if let Ok(state_raw) = fs::read_to_string(repo_root.join("STATE.json")) {
        let mut cursor = 0_usize;
        let needle = "\"verified_sha256_map\"";
        while let Some(rel_pos) = state_raw[cursor..].find(needle) {
            let after = &state_raw[cursor + rel_pos + needle.len()..];
            if let Some(end_brace) = find_matching_brace_window(after) {
                let map_block = &after[..end_brace];
                for (k, _) in extract_flat_string_pairs_from_object(map_block) {
                    if k.ends_with(".rs") {
                        locked.insert(k);
                    }
                }
                cursor += rel_pos + needle.len() + end_brace;
            } else {
                break;
            }
        }
    }

    if let Ok(manifest_raw) =
        fs::read_to_string(repo_root.join("spectracraft-mono/SOURCE-SHA256.json"))
    {
        for (k, _) in extract_flat_string_pairs_from_object(&manifest_raw) {
            if k.ends_with(".rs") {
                locked.insert(format!("spectracraft-mono/{k}"));
            }
        }
    }

    locked
}

/// Filters `grandfathered_split_backlog` (`> hard_ceiling_lines`) down to unsealed monoliths
/// that are not frozen by `STATE.json` or `SOURCE-SHA256.json`, sorted largest-first so each
/// 1-hour / 4 GB marathon slices the biggest unsealed monoliths down below ceiling.
pub fn filter_unsealed_monolith_backlog(
    grandfathered_backlog: &[(String, usize, usize)],
    hard_ceiling_lines: usize,
    locked_files: &BTreeSet<String>,
) -> Vec<(String, usize, usize)> {
    let mut out: Vec<(String, usize, usize)> = grandfathered_backlog
        .iter()
        .filter(|(path, lines, _)| *lines > hard_ceiling_lines && !locked_files.contains(path))
        .cloned()
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

/// Discovers Cargo crate directories under `scan_roots`, computes each crate's live Merkle
/// SHA-256 over `Cargo.toml` + scanned `.rs` files, and compares against
/// `craft-rig/CRATE_VERIFICATION_LEDGER.json`.
pub fn inspect_crate_verification_ledger(
    repo_root: &Path,
    scan_roots: &[String],
    file_digests: &BTreeMap<String, String>,
) -> (BTreeMap<String, String>, Vec<(String, String)>) {
    let mut crate_dirs = Vec::new();
    for root_rel in scan_roots {
        let root_path = repo_root.join(root_rel);
        if root_path.join("Cargo.toml").is_file() {
            crate_dirs.push(root_rel.clone());
        } else if let Ok(entries) = fs::read_dir(&root_path) {
            let mut subdirs: Vec<String> = entries
                .flatten()
                .filter_map(|e| {
                    let p = e.path();
                    if p.is_dir() && p.join("Cargo.toml").is_file() {
                        let name = p.file_name()?.to_str()?;
                        Some(format!("{root_rel}/{name}"))
                    } else {
                        None
                    }
                })
                .collect();
            subdirs.sort();
            crate_dirs.extend(subdirs);
        }
    }
    crate_dirs.sort();
    crate_dirs.dedup();

    let mut live_crate_merkles = BTreeMap::new();
    for cdir in &crate_dirs {
        let prefix = format!("{cdir}/");
        let mut subset = BTreeMap::new();
        let manifest_rel = format!("{cdir}/Cargo.toml");
        if let Ok(mbytes) = fs::read(repo_root.join(&manifest_rel)) {
            subset.insert(manifest_rel, sha256_hex(&mbytes));
        }
        for (rel, sha) in file_digests {
            if rel.starts_with(&prefix) {
                subset.insert(rel.clone(), sha.clone());
            }
        }
        if !subset.is_empty() {
            live_crate_merkles.insert(cdir.clone(), merkle_tree_hex(&subset));
        }
    }

    let ledger_path = repo_root.join("craft-rig/CRATE_VERIFICATION_LEDGER.json");
    let recorded_map = fs::read_to_string(&ledger_path)
        .ok()
        .map(|raw| extract_json_string_map(&raw, "verified_crate_merkle_sha256"))
        .unwrap_or_default();

    let mut stale = Vec::new();
    for (cdir, live_merkle) in &live_crate_merkles {
        if recorded_map.get(cdir) != Some(live_merkle) {
            stale.push((cdir.clone(), live_merkle.clone()));
        }
    }
    (live_crate_merkles, stale)
}

/// Atomically persists an updated `craft-rig/CRATE_VERIFICATION_LEDGER.json` entry after a
/// single-crate 4 GB verification pass succeeds and `/tmp/sc-target` has been purged.
pub fn record_verified_crate_merkle(
    repo_root: &Path,
    crate_dir: &str,
    verified_merkle: &str,
) -> Result<(), String> {
    let ledger_path = repo_root.join("craft-rig/CRATE_VERIFICATION_LEDGER.json");
    let mut map = fs::read_to_string(&ledger_path)
        .ok()
        .map(|raw| extract_json_string_map(&raw, "verified_crate_merkle_sha256"))
        .unwrap_or_default();
    map.insert(crate_dir.to_string(), verified_merkle.to_string());

    let mut out =
        String::from("{\n  \"schema_version\": 1,\n  \"verified_crate_merkle_sha256\": {\n");
    let total = map.len();
    for (idx, (k, v)) in map.iter().enumerate() {
        let comma = if idx + 1 < total { "," } else { "" };
        out.push_str(&format!("    \"{k}\": \"{v}\"{comma}\n"));
    }
    out.push_str("  }\n}\n");
    fs::write(&ledger_path, out.as_bytes()).map_err(|e| e.to_string())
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
}

/// Compares live `.rs` file SHA-256 digests and line counts against `docs/FLEET_BATON.json`.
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
    }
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
    let needle = format!("\"{key}\"");
    let Some(kpos) = raw.find(&needle) else {
        return BTreeMap::new();
    };
    let rest = &raw[kpos + needle.len()..];
    let Some(end_brace) = find_matching_brace_window(rest) else {
        return BTreeMap::new();
    };
    extract_flat_string_pairs_from_object(&rest[..end_brace])
        .into_iter()
        .collect()
}

fn extract_flat_string_pairs_from_object(obj_raw: &str) -> Vec<(String, String)> {
    let Some(o_open) = obj_raw.find('{') else {
        return Vec::new();
    };
    let slice = &obj_raw[o_open + 1..];
    let bytes = slice.as_bytes();
    let mut out = Vec::new();
    let mut idx = 0_usize;
    while idx < bytes.len() {
        if bytes[idx] == b'}' {
            break;
        }
        if bytes[idx] == b'"'
            && let Some((entry_key, consumed_k)) = parse_escaped_json_string(&slice[idx + 1..])
        {
            idx += 1 + consumed_k;
            while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
                idx += 1;
            }
            if idx < bytes.len() && bytes[idx] == b':' {
                idx += 1;
                while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
                    idx += 1;
                }
                if idx < bytes.len()
                    && bytes[idx] == b'"'
                    && let Some((entry_val, consumed_v)) =
                        parse_escaped_json_string(&slice[idx + 1..])
                {
                    idx += 1 + consumed_v;
                    out.push((entry_key, entry_val));
                    continue;
                }
            }
        }
        idx += 1;
    }
    out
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
