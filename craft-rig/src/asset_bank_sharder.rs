// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.1.0` Declarative Zero-Dependency JSON & Asset Bank Sharder (`<= 24 KiB`).
//!
//! Splits multi-hundred-KiB or multi-MiB JSON object arrays into deterministic `<= 24 KiB`
//! grouped bank cartridges (`bank_000_<group>.json`, ...) with a SHA-256-verified `INDEX.json`
//! manifest preserving canonical `0..N` entry indices losslessly.

use crate::config_and_json::{extract_json_string, extract_json_usize};
use crate::pre_ingest_cartridge::{
    ARCHITECTURE_SLOTS_REL, AssetBankShardSpec, CARTRIDGE_AUDIT_REL, PreIngestSlotBlueprint,
    ShardedAssetBankReceipt, WorkspaceCartridgeAudit, json_escape_clean, slugify_token,
};
use crate::sha256::sha256_hex;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub fn parse_asset_bank_shard_specs(raw_specs: &[String]) -> Vec<AssetBankShardSpec> {
    let mut out = Vec::new();
    for entry in raw_specs {
        let parts: Vec<&str> = entry.split('|').map(str::trim).collect();
        if parts.len() == 4 && parts.iter().all(|p| !p.is_empty()) {
            out.push(AssetBankShardSpec {
                source_json_rel: parts[0].to_string(),
                array_key: parts[1].to_string(),
                group_by_field: parts[2].to_string(),
                output_dir_rel: parts[3].to_string(),
            });
        }
    }
    out
}

/// Extracts top-level `{ ... }` JSON object substrings inside `"<array_key>": [ ... ]` without external crates.
pub fn extract_json_object_array_elements<'a>(
    raw_json: &'a str,
    array_key: &str,
) -> Result<Vec<&'a str>, String> {
    let needle = format!("\"{array_key}\"");
    let key_pos = raw_json
        .find(&needle)
        .ok_or_else(|| format!("array key `{array_key}` not found in JSON"))?;
    let after_key = &raw_json[key_pos + needle.len()..];
    let colon_rel = after_key
        .find(':')
        .ok_or_else(|| format!("missing `:` after `{array_key}`"))?;
    let after_colon = &after_key[colon_rel + 1..];
    let bracket_rel = after_colon
        .find('[')
        .ok_or_else(|| format!("missing `[` for array `{array_key}`"))?;
    let arr_slice = &after_colon[bracket_rel + 1..];

    let bytes = arr_slice.as_bytes();
    let mut elements = Vec::new();
    let mut i = 0_usize;
    let mut in_str = false;
    let mut escaped = false;
    let mut brace_depth = 0_i32;
    let mut bracket_depth = 1_i32;
    let mut obj_start: Option<usize> = None;

    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => {
                if brace_depth == 0 && bracket_depth == 1 {
                    obj_start = Some(i);
                }
                brace_depth += 1;
            }
            b'}' => {
                brace_depth -= 1;
                if brace_depth == 0
                    && bracket_depth == 1
                    && let Some(st) = obj_start.take()
                {
                    elements.push(&arr_slice[st..=i]);
                }
            }
            b'[' if brace_depth == 0 => {
                bracket_depth += 1;
            }
            b']' if brace_depth == 0 => {
                bracket_depth -= 1;
                if bracket_depth == 0 {
                    break;
                }
            }
            _ => {}
        }
        i += 1;
    }
    Ok(elements)
}

/// Shards each configured oversized JSON catalog into `<= max_cartridge_bytes` grouped bank files
/// (`bank_000_<group>.json`, ...) plus an `INDEX.json` manifest recording canonical `0..N` indices
/// and SHA-256 verification so runtime loaders reconstruct exact `0..N` ordering losslessly.
pub fn shard_configured_asset_banks(
    repo_root: &Path,
    specs: &[AssetBankShardSpec],
    max_cartridge_bytes: usize,
) -> Result<Vec<ShardedAssetBankReceipt>, String> {
    let page_cap = max_cartridge_bytes.max(4_096);
    let mut receipts = Vec::with_capacity(specs.len());

    for spec in specs {
        let src_path = repo_root.join(&spec.source_json_rel);
        let raw = fs::read_to_string(&src_path)
            .map_err(|e| format!("failed reading `{}`: {e}", spec.source_json_rel))?;
        let objects = extract_json_object_array_elements(&raw, &spec.array_key)?;
        let total_entries = objects.len();

        let mut canonical_hasher_buf = String::with_capacity(raw.len());
        let mut grouped: BTreeMap<String, Vec<(usize, &str)>> = BTreeMap::new();
        for (canonical_idx, &obj_raw) in objects.iter().enumerate() {
            let trimmed_obj = obj_raw.trim();
            canonical_hasher_buf.push_str(trimmed_obj);
            canonical_hasher_buf.push('\n');
            let group_raw = extract_json_string(trimmed_obj, &spec.group_by_field)
                .unwrap_or_else(|| "general".to_string());
            let group_slug = {
                let s = slugify_token(&group_raw);
                if s.is_empty() {
                    "general".to_string()
                } else {
                    s
                }
            };
            grouped
                .entry(group_slug)
                .or_default()
                .push((canonical_idx, trimmed_obj));
        }
        let canonical_sha = sha256_hex(canonical_hasher_buf.as_bytes());

        let out_dir = repo_root.join(&spec.output_dir_rel);
        if out_dir.exists() {
            for entry in fs::read_dir(&out_dir).map_err(|e| e.to_string())?.flatten() {
                let fname = entry.file_name().to_string_lossy().to_string();
                if fname.ends_with(".json") {
                    let _ = fs::remove_file(entry.path());
                }
            }
        } else {
            fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
        }

        let mut shard_records: Vec<(String, String, usize, usize, String)> = Vec::new();
        let mut shard_counter = 0_usize;
        let mut max_observed = 0_usize;

        for (group_slug, items) in &grouped {
            let mut cursor = 0_usize;
            while cursor < items.len() {
                let shard_fname = format!("bank_{shard_counter:03}_{group_slug}.json");
                let mut body = String::with_capacity(page_cap);
                body.push_str("{\n");
                body.push_str(&format!(
                    "  \"group\": \"{}\",\n  \"{}\": [\n",
                    json_escape_clean(group_slug),
                    json_escape_clean(&spec.array_key)
                ));
                let mut indices_csv = String::new();
                let mut count_in_shard = 0_usize;

                while cursor < items.len() {
                    let (c_idx, obj_str) = items[cursor];
                    let entry_overhead = obj_str.len() + 16;
                    if count_in_shard > 0 && body.len() + entry_overhead + 160 > page_cap {
                        break;
                    }
                    if count_in_shard > 0 {
                        body.push_str(",\n");
                        indices_csv.push(',');
                    }
                    body.push_str("    ");
                    body.push_str(obj_str);
                    indices_csv.push_str(&c_idx.to_string());
                    count_in_shard += 1;
                    cursor += 1;
                }

                body.push_str("\n  ],\n  \"canonical_indices\": [");
                body.push_str(&indices_csv);
                body.push_str("]\n}\n");

                let shard_bytes = body.len();
                if shard_bytes > max_observed {
                    max_observed = shard_bytes;
                }
                let shard_sha = sha256_hex(body.as_bytes());
                fs::write(out_dir.join(&shard_fname), body.as_bytes())
                    .map_err(|e| e.to_string())?;
                shard_records.push((
                    shard_fname,
                    group_slug.clone(),
                    count_in_shard,
                    shard_bytes,
                    shard_sha,
                ));
                shard_counter += 1;
            }
        }

        let mut index_json = String::with_capacity(4096);
        index_json.push_str("{\n");
        index_json.push_str("  \"schema\": \"craft-rig.asset-bank-index.v1.1\",\n");
        index_json.push_str(&format!(
            "  \"source_json_rel\": \"{}\",\n  \"array_key\": \"{}\",\n  \"group_by_field\": \"{}\",\n  \"total_entries\": {},\n  \"max_cartridge_bytes\": {},\n  \"canonical_entries_sha256\": \"{}\",\n  \"shards\": [\n",
            json_escape_clean(&spec.source_json_rel),
            json_escape_clean(&spec.array_key),
            json_escape_clean(&spec.group_by_field),
            total_entries,
            page_cap,
            canonical_sha
        ));
        for (idx, (fname, grp, cnt, bsz, sha)) in shard_records.iter().enumerate() {
            let comma = if idx + 1 < shard_records.len() {
                ","
            } else {
                ""
            };
            index_json.push_str(&format!(
                "    {{\"file\": \"{}\", \"group\": \"{}\", \"entries\": {}, \"bytes\": {}, \"sha256\": \"{}\"}}{comma}\n",
                json_escape_clean(fname),
                json_escape_clean(grp),
                cnt,
                bsz,
                sha
            ));
        }
        index_json.push_str("  ]\n}\n");
        fs::write(out_dir.join("INDEX.json"), index_json.as_bytes()).map_err(|e| e.to_string())?;

        // Round-trip verify exact `0..total_entries` reconstruction & SHA-256 parity
        let reassembled = reassemble_sharded_asset_array_json(&out_dir, &spec.array_key)?;
        let re_objs = extract_json_object_array_elements(&reassembled, &spec.array_key)?;
        if re_objs.len() != total_entries {
            return Err(format!(
                "shard round-trip count mismatch for `{}`: expected {}, got {}",
                spec.source_json_rel,
                total_entries,
                re_objs.len()
            ));
        }
        let mut re_hash_buf = String::with_capacity(canonical_hasher_buf.len());
        for obj in re_objs {
            re_hash_buf.push_str(obj.trim());
            re_hash_buf.push('\n');
        }
        let re_sha = sha256_hex(re_hash_buf.as_bytes());
        if re_sha != canonical_sha {
            return Err(format!(
                "shard round-trip SHA-256 mismatch for `{}`",
                spec.source_json_rel
            ));
        }

        receipts.push(ShardedAssetBankReceipt {
            source_json_rel: spec.source_json_rel.clone(),
            output_dir_rel: spec.output_dir_rel.clone(),
            total_entries,
            shard_files_written: shard_records.len(),
            max_shard_bytes_observed: max_observed,
            canonical_entries_sha256: canonical_sha,
        });
    }

    Ok(receipts)
}

fn parse_usize_csv_array(raw: &str, key: &str) -> Vec<usize> {
    let needle = format!("\"{key}\"");
    let Some(pos) = raw.find(&needle) else {
        return Vec::new();
    };
    let tail = &raw[pos + needle.len()..];
    let Some(open_b) = tail.find('[') else {
        return Vec::new();
    };
    let after_open = &tail[open_b + 1..];
    let Some(close_b) = after_open.find(']') else {
        return Vec::new();
    };
    after_open[..close_b]
        .split(',')
        .filter_map(|tok| tok.trim().parse::<usize>().ok())
        .collect()
}

/// Reassembles a sharded asset bank directory (`INDEX.json` + `bank_*.json`) back into a single
/// canonical `{"<array_key>": [...]}` JSON string preserving exact `0..N` original index order.
pub fn reassemble_sharded_asset_array_json(
    bank_dir: &Path,
    array_key: &str,
) -> Result<String, String> {
    let index_raw = fs::read_to_string(bank_dir.join("INDEX.json"))
        .map_err(|e| format!("missing INDEX.json in {}: {e}", bank_dir.display()))?;
    let total_entries = extract_json_usize(&index_raw, "total_entries")
        .ok_or_else(|| "INDEX.json missing total_entries".to_string())?;

    let mut shard_files = Vec::new();
    for line in index_raw.lines() {
        if let Some(fname) = extract_json_string(line, "file")
            && fname.ends_with(".json")
            && fname != "INDEX.json"
        {
            shard_files.push(fname);
        }
    }

    let mut positioned: Vec<Option<String>> = vec![None; total_entries];
    for fname in shard_files {
        let shard_raw = fs::read_to_string(bank_dir.join(&fname))
            .map_err(|e| format!("failed reading shard `{fname}`: {e}"))?;
        let objs = extract_json_object_array_elements(&shard_raw, array_key)?;
        let indices = parse_usize_csv_array(&shard_raw, "canonical_indices");
        if objs.len() != indices.len() {
            return Err(format!(
                "shard `{fname}` object count ({}) != canonical_indices count ({})",
                objs.len(),
                indices.len()
            ));
        }
        for (obj, idx) in objs.into_iter().zip(indices) {
            let slot = positioned
                .get_mut(idx)
                .ok_or_else(|| format!("canonical index {idx} out of bounds"))?;
            *slot = Some(obj.trim().to_string());
        }
    }

    let mut out = String::with_capacity(total_entries * 256 + 64);
    out.push_str("{\"");
    out.push_str(&json_escape_clean(array_key));
    out.push_str("\":[\n");
    for (idx, opt_obj) in positioned.into_iter().enumerate() {
        let obj = opt_obj.ok_or_else(|| format!("missing canonical entry at index {idx}"))?;
        if idx > 0 {
            out.push_str(",\n");
        }
        out.push_str(&obj);
    }
    out.push_str("\n]}\n");
    Ok(out)
}

pub fn write_cartridge_audit_report(
    repo_root: &Path,
    audit: &WorkspaceCartridgeAudit,
) -> Result<(), String> {
    let out_path = repo_root.join(CARTRIDGE_AUDIT_REL);
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut json = String::with_capacity(4096);
    json.push_str("{\n");
    json.push_str("  \"schema\": \"craft-rig.cartridge-audit.v1.1\",\n");
    json.push_str(&format!(
        "  \"total_scanned_files\": {},\n  \"max_cartridge_bytes\": {},\n  \"max_spine_bytes\": {},\n  \"compliant_cartridges\": {},\n  \"stealth_byte_monolith_count\": {},\n  \"oversized_cartridge_count\": {},\n  \"mixed_role_violation_count\": {},\n",
        audit.total_scanned_files,
        audit.max_cartridge_bytes,
        audit.max_spine_bytes,
        audit.compliant_cartridges,
        audit.stealth_byte_monoliths.len(),
        audit.oversized_cartridges.len(),
        audit.mixed_role_violations.len(),
    ));
    json.push_str("  \"stealth_byte_monoliths\": [\n");
    for (idx, m) in audit.stealth_byte_monoliths.iter().take(25).enumerate() {
        let comma = if idx + 1 < audit.stealth_byte_monoliths.len().min(25) {
            ","
        } else {
            ""
        };
        json.push_str(&format!(
            "    {{\"path\": \"{}\", \"prod_bytes\": {}, \"est_tokens\": {}, \"total_lines\": {}, \"role\": \"{}\"}}{comma}\n",
            json_escape_clean(&m.rel_path),
            m.prod_bytes,
            m.estimated_prod_tokens,
            m.total_lines,
            m.role.as_str()
        ));
    }
    json.push_str("  ],\n  \"top_mixed_role_violations\": [\n");
    for (idx, m) in audit.mixed_role_violations.iter().take(25).enumerate() {
        let comma = if idx + 1 < audit.mixed_role_violations.len().min(25) {
            ","
        } else {
            ""
        };
        json.push_str(&format!(
            "    {{\"path\": \"{}\", \"prod_bytes\": {}, \"const_table_bytes\": {}, \"embedded_asset\": {}, \"pub_fns\": {}, \"mut_refs\": {}}}{comma}\n",
            json_escape_clean(&m.rel_path),
            m.prod_bytes,
            m.const_table_bytes,
            m.has_embedded_asset_macro,
            m.pub_fn_count,
            m.mut_ref_count
        ));
    }
    json.push_str("  ]\n}\n");
    fs::write(&out_path, json.as_bytes()).map_err(|e| e.to_string())
}

pub fn save_pre_ingest_blueprint(
    repo_root: &Path,
    bp: &PreIngestSlotBlueprint,
) -> Result<(), String> {
    let out_path = repo_root.join(ARCHITECTURE_SLOTS_REL);
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut json = String::with_capacity(2048);
    json.push_str("{\n");
    json.push_str("  \"schema\": \"craft-rig.pre-ingest-slots.v1.1\",\n");
    json.push_str(&format!(
        "  \"domain_dir\": \"{}\",\n  \"prompt_sha256\": \"{}\",\n  \"sibling_mutation_forbidden\": true,\n  \"phase_a_spine_path\": \"{}\",\n  \"phase_a_max_lines\": {},\n  \"phase_a_max_bytes\": {},\n  \"phase_b_leaf_slots\": [\n",
        json_escape_clean(&bp.domain_dir),
        json_escape_clean(&bp.prompt_sha256),
        json_escape_clean(&bp.phase_a_spine_path),
        bp.phase_a_max_lines,
        bp.phase_a_max_bytes,
    ));
    for (idx, slot) in bp.phase_b_leaf_slots.iter().enumerate() {
        let comma = if idx + 1 < bp.phase_b_leaf_slots.len() {
            ","
        } else {
            ""
        };
        json.push_str(&format!(
            "    {{\"slot_id\": \"{}\", \"target_rel_path\": \"{}\", \"assigned_role\": \"{}\", \"max_bytes\": {}, \"sibling_mutation_forbidden\": {}, \"responsibility\": \"{}\"}}{comma}\n",
            json_escape_clean(&slot.slot_id),
            json_escape_clean(&slot.target_rel_path),
            slot.assigned_role.as_str(),
            slot.max_bytes,
            slot.sibling_mutation_forbidden,
            json_escape_clean(&slot.responsibility_summary),
        ));
    }
    json.push_str("  ]\n}\n");
    fs::write(&out_path, json.as_bytes()).map_err(|e| e.to_string())
}
