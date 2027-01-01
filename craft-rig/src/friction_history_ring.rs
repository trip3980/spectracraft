// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Durable Git-Tracked Friction Receipt Ring (`craft-rig/FRICTION_HISTORY_RING.jsonl`, `<= 64`
//! entries) and Project-Agnostic Local-vs-CI Gate Parity Builders (`<= 24 KiB`).
//!
//! Keeps transient crash/lock files (`in_flight_gate.json`, `ticket_observer.json`) inside
//! gitignored `craft-rig/.runtime-telemetry/` while mirroring recorded `FrictionReceipt` snapshots
//! into a bounded, git-tracked single-line JSONL notebook so `craft-rig friction-report` retains
//! real failure telemetry across ephemeral container resets.

use crate::autopilot_gearbox::escape_json;
use crate::config_and_json::{
    extract_cargo_toml_package_name, extract_json_bool, extract_json_string, extract_json_usize,
};
use crate::container_diet::{is_gui_shell_manifest, manifest_has_any_test_targets};
use crate::friction_telemetry::{FrictionReceipt, write_atomic_file};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const DURABLE_FRICTION_RING_REL: &str = "craft-rig/FRICTION_HISTORY_RING.jsonl";
pub const MAX_DURABLE_FRICTION_RING_ENTRIES: usize = 64;

fn extract_signed_json_i32(raw: &str, key: &str) -> Option<i32> {
    let needle = format!("\"{key}\"");
    let pos = raw.find(&needle)?;
    let after_key = &raw[pos + needle.len()..];
    let colon = after_key.find(':')?;
    let tail = after_key[colon + 1..].trim_start();
    let mut end = 0_usize;
    for (idx, ch) in tail.char_indices() {
        if (idx == 0 && ch == '-') || ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    if end == 0 {
        return None;
    }
    tail[..end].parse::<i32>().ok()
}

/// Serializes a `FrictionReceipt` as one compact single-line JSON object for `FRICTION_HISTORY_RING.jsonl`.
pub fn format_friction_receipt_jsonl_line(rec: &FrictionReceipt) -> String {
    format!(
        "{{\"seq\":{},\"epoch_secs\":{},\"kind\":\"{}\",\"ticket_id\":\"{}\",\"cassette_bite_id\":\"{}\",\"target_file\":\"{}\",\"target_bytes\":{},\"target_lines\":{},\"byte_cliff_zone\":\"{}\",\"import_fan_out\":{},\"command_summary\":\"{}\",\"exit_code\":{},\"wasted_wall_secs\":{},\"mem_avail_mib\":{},\"shmem_tmp_mib\":{},\"container_reset\":{},\"non_progress_strikes\":{},\"stage2_breaker_advisory\":\"{}\",\"unlock_tuple\":\"{}\",\"fp_strict_hex\":\"{}\",\"fp_coarse_hex\":\"{}\",\"strict_template\":\"{}\",\"coarse_template\":\"{}\",\"primary_diagnostic\":\"{}\",\"matched_pattern_id\":\"{}\",\"known_pattern_regression\":{},\"recommended_defense\":\"{}\"}}",
        rec.seq,
        rec.epoch_secs,
        escape_json(&rec.kind),
        escape_json(&rec.ticket_id),
        escape_json(&rec.cassette_bite_id),
        escape_json(&rec.target_file),
        rec.target_bytes,
        rec.target_lines,
        escape_json(&rec.byte_cliff_zone),
        rec.import_fan_out,
        escape_json(&rec.command_summary),
        rec.exit_code,
        rec.wasted_wall_secs,
        rec.mem_avail_mib,
        rec.shmem_tmp_mib,
        rec.container_reset,
        rec.non_progress_strikes,
        escape_json(&rec.stage2_breaker_advisory),
        escape_json(&rec.unlock_tuple),
        escape_json(&rec.fp_strict_hex),
        escape_json(&rec.fp_coarse_hex),
        escape_json(&rec.strict_template),
        escape_json(&rec.coarse_template),
        escape_json(&rec.primary_diagnostic),
        escape_json(&rec.matched_pattern_id),
        rec.known_pattern_regression,
        escape_json(&rec.recommended_defense),
    )
}

/// Parses a single-line or pretty-printed JSON `FrictionReceipt` object.
pub fn parse_friction_receipt_json_object(raw: &str) -> Option<FrictionReceipt> {
    let trimmed = raw.trim();
    if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
        return None;
    }
    let kind = extract_json_string(trimmed, "kind")?;
    let fp_strict_hex = extract_json_string(trimmed, "fp_strict_hex").unwrap_or_default();
    Some(FrictionReceipt {
        seq: extract_json_usize(trimmed, "seq").unwrap_or(0),
        epoch_secs: extract_json_usize(trimmed, "epoch_secs").unwrap_or(0) as u64,
        kind,
        ticket_id: extract_json_string(trimmed, "ticket_id").unwrap_or_default(),
        cassette_bite_id: extract_json_string(trimmed, "cassette_bite_id").unwrap_or_default(),
        target_file: extract_json_string(trimmed, "target_file").unwrap_or_default(),
        target_bytes: extract_json_usize(trimmed, "target_bytes").unwrap_or(0),
        target_lines: extract_json_usize(trimmed, "target_lines").unwrap_or(0),
        byte_cliff_zone: extract_json_string(trimmed, "byte_cliff_zone").unwrap_or_default(),
        import_fan_out: extract_json_usize(trimmed, "import_fan_out").unwrap_or(0),
        command_summary: extract_json_string(trimmed, "command_summary").unwrap_or_default(),
        exit_code: extract_signed_json_i32(trimmed, "exit_code").unwrap_or(1),
        wasted_wall_secs: extract_json_usize(trimmed, "wasted_wall_secs").unwrap_or(0) as u64,
        mem_avail_mib: extract_json_usize(trimmed, "mem_avail_mib").unwrap_or(0),
        shmem_tmp_mib: extract_json_usize(trimmed, "shmem_tmp_mib").unwrap_or(0),
        container_reset: extract_json_bool(trimmed, "container_reset").unwrap_or(false),
        non_progress_strikes: extract_json_usize(trimmed, "non_progress_strikes").unwrap_or(0),
        stage2_breaker_advisory: extract_json_string(trimmed, "stage2_breaker_advisory")
            .unwrap_or_default(),
        unlock_tuple: extract_json_string(trimmed, "unlock_tuple").unwrap_or_default(),
        fp_strict_hex,
        fp_coarse_hex: extract_json_string(trimmed, "fp_coarse_hex").unwrap_or_default(),
        strict_template: extract_json_string(trimmed, "strict_template").unwrap_or_default(),
        coarse_template: extract_json_string(trimmed, "coarse_template").unwrap_or_default(),
        primary_diagnostic: extract_json_string(trimmed, "primary_diagnostic").unwrap_or_default(),
        matched_pattern_id: extract_json_string(trimmed, "matched_pattern_id").unwrap_or_default(),
        known_pattern_regression: extract_json_bool(trimmed, "known_pattern_regression")
            .unwrap_or(false),
        recommended_defense: extract_json_string(trimmed, "recommended_defense")
            .unwrap_or_default(),
    })
}

fn receipt_dedup_key(rec: &FrictionReceipt) -> (usize, u64, String, String) {
    (
        rec.seq,
        rec.epoch_secs,
        rec.fp_strict_hex.clone(),
        rec.kind.clone(),
    )
}

/// Loads committed or persisted receipts from `craft-rig/FRICTION_HISTORY_RING.jsonl`.
pub fn load_durable_friction_history_ring(repo_root: &Path) -> Vec<FrictionReceipt> {
    let ring_path = repo_root.join(DURABLE_FRICTION_RING_REL);
    let Ok(raw) = fs::read_to_string(&ring_path) else {
        return Vec::new();
    };
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(rec) = parse_friction_receipt_json_object(trimmed)
            && seen.insert(receipt_dedup_key(&rec))
        {
            out.push(rec);
        }
    }
    out.sort_by(|a, b| {
        a.seq
            .cmp(&b.seq)
            .then_with(|| a.epoch_secs.cmp(&b.epoch_secs))
    });
    out
}

/// Returns the highest `seq` currently stored in `craft-rig/FRICTION_HISTORY_RING.jsonl`.
pub fn max_durable_ring_seq(repo_root: &Path) -> usize {
    load_durable_friction_history_ring(repo_root)
        .into_iter()
        .map(|r| r.seq)
        .max()
        .unwrap_or(0)
}

/// Appends `rec` into `craft-rig/FRICTION_HISTORY_RING.jsonl`, capping total entries at `64`.
pub fn append_friction_receipt_to_durable_ring(
    repo_root: &Path,
    rec: &FrictionReceipt,
) -> Result<PathBuf, String> {
    let mut entries = load_durable_friction_history_ring(repo_root);
    let target_key = receipt_dedup_key(rec);
    if !entries
        .iter()
        .any(|existing| receipt_dedup_key(existing) == target_key)
    {
        entries.push(rec.clone());
    }
    entries.sort_by(|a, b| {
        a.seq
            .cmp(&b.seq)
            .then_with(|| a.epoch_secs.cmp(&b.epoch_secs))
    });
    if entries.len() > MAX_DURABLE_FRICTION_RING_ENTRIES {
        let drain_count = entries.len() - MAX_DURABLE_FRICTION_RING_ENTRIES;
        entries.drain(0..drain_count);
    }
    let mut payload = String::new();
    for item in &entries {
        payload.push_str(&format_friction_receipt_jsonl_line(item));
        payload.push('\n');
    }
    let dest = repo_root.join(DURABLE_FRICTION_RING_REL);
    write_atomic_file(&dest, payload.as_bytes())?;
    Ok(dest)
}

/// Merges ephemeral `.runtime-telemetry/receipts/*.json` shards with `FRICTION_HISTORY_RING.jsonl`.
pub fn merge_ephemeral_and_durable_receipts(
    ephemeral: Vec<FrictionReceipt>,
    durable: Vec<FrictionReceipt>,
) -> Vec<FrictionReceipt> {
    let mut seen = BTreeSet::new();
    let mut merged = Vec::with_capacity(ephemeral.len() + durable.len());
    for rec in ephemeral.into_iter().chain(durable) {
        if seen.insert(receipt_dedup_key(&rec)) {
            merged.push(rec);
        }
    }
    merged.sort_by(|a, b| {
        a.seq
            .cmp(&b.seq)
            .then_with(|| a.epoch_secs.cmp(&b.epoch_secs))
    });
    merged
}

fn parse_toml_bracketed_string_list(section_body: &str, key: &str) -> Vec<String> {
    let mut found_rhs: Option<&str> = None;
    for line in section_body.lines() {
        let clean = line.split('#').next().unwrap_or("").trim();
        if let Some(rest) = clean.strip_prefix(key) {
            let after_key = rest.trim_start();
            if let Some(eq_rest) = after_key.strip_prefix('=') {
                let offset = section_body.find(eq_rest).unwrap_or(0);
                found_rhs = Some(&section_body[offset..]);
                break;
            }
        }
    }
    let Some(rhs) = found_rhs else {
        return Vec::new();
    };
    let Some(open_idx) = rhs.find('[') else {
        return Vec::new();
    };
    let after_open = &rhs[open_idx + 1..];
    let Some(close_idx) = after_open.find(']') else {
        return Vec::new();
    };
    let inside = &after_open[..close_idx];
    let mut items = Vec::new();
    for part in inside.split('"').skip(1).step_by(2) {
        let trimmed = part.trim();
        if !trimmed.is_empty() {
            items.push(trimmed.to_string());
        }
    }
    items
}

fn extract_toml_section_body<'a>(raw: &'a str, header: &str) -> Option<&'a str> {
    let mut start_offset: Option<usize> = None;
    let mut cursor = 0_usize;
    for line in raw.lines() {
        let line_len = line.len();
        let trimmed = line.split('#').next().unwrap_or("").trim();
        if let Some(begin) = start_offset {
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                return Some(&raw[begin..cursor]);
            }
        } else if trimmed == header {
            start_offset = Some((cursor + line_len + 1).min(raw.len()));
        }
        cursor = (cursor + line_len + 1).min(raw.len());
    }
    start_offset.map(|begin| &raw[begin..])
}

fn manifest_has_non_std_default_features(toml_raw: &str) -> bool {
    let Some(features_body) = extract_toml_section_body(toml_raw, "[features]") else {
        return false;
    };
    let defaults = parse_toml_bracketed_string_list(features_body, "default");
    defaults
        .iter()
        .any(|feat| !matches!(feat.as_str(), "std" | "alloc"))
}

/// Project-agnostically discovers workspace member packages (or single-crate manifests) that enable
/// non-`std` optional features in `[features] default = [...]`, so `craft-rig verify-green` runs a
/// matching `--no-default-features --no-deps` Clippy pass locally before GitHub Actions CI.
pub fn discover_workspace_no_default_feature_packages(
    repo_root: &Path,
    manifest_rel: &str,
) -> Vec<String> {
    if is_gui_shell_manifest(manifest_rel) {
        return Vec::new();
    }
    let manifest_path = repo_root.join(manifest_rel);
    let Ok(raw) = fs::read_to_string(&manifest_path) else {
        return Vec::new();
    };
    let base_dir = manifest_path.parent().unwrap_or(repo_root);
    let mut packages = Vec::new();

    if let Some(ws_body) = extract_toml_section_body(&raw, "[workspace]") {
        for member_rel in parse_toml_bracketed_string_list(ws_body, "members") {
            let member_manifest_rel = format!("{}/Cargo.toml", member_rel.trim_end_matches('/'));
            if is_gui_shell_manifest(&member_manifest_rel) {
                continue;
            }
            let member_manifest_path = base_dir.join(&member_manifest_rel);
            if let Ok(member_raw) = fs::read_to_string(&member_manifest_path)
                && manifest_has_non_std_default_features(&member_raw)
                && let Some(pkg_name) = extract_cargo_toml_package_name(&member_raw)
                && !packages.contains(&pkg_name)
            {
                packages.push(pkg_name);
            }
        }
    } else if manifest_has_non_std_default_features(&raw)
        && let Some(pkg_name) = extract_cargo_toml_package_name(&raw)
    {
        packages.push(pkg_name);
    }

    packages
}

/// Builds the `--no-default-features` unit-test invocation for headless-clutch manifests (`0 MiB` WebKit).
pub fn build_headless_unit_test_invocation_for_manifest(
    repo_root: &Path,
    manifest_rel: &str,
) -> Option<(String, Vec<String>)> {
    if !manifest_has_any_test_targets(repo_root, manifest_rel) {
        return None;
    }
    let has_lockfile = repo_root
        .join(manifest_rel)
        .parent()
        .is_some_and(|d| d.join("Cargo.lock").is_file())
        || repo_root.join("Cargo.lock").is_file();
    let mut args = vec!["test".to_string()];
    if has_lockfile {
        args.push("--locked".to_string());
    }
    args.extend([
        "--manifest-path".to_string(),
        manifest_rel.to_string(),
        "--no-default-features".to_string(),
        "--".to_string(),
        "--test-threads=1".to_string(),
    ]);
    Some((format!("headless-clutch-unit-tests ({manifest_rel})"), args))
}

#[cfg(test)]
#[path = "tests_v17_friction_ci.rs"]
mod tests;
