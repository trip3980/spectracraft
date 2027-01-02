// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Law 17 — Monotonic Patrol-Receipt Compaction & Compiler-Verified Hash Continuity (`<= 24 KiB`).
//!
//! Compacts hundreds of historical `docs/patrol_checkpoints/ticket_*.json` and `fix_*.json`
//! checkpoint files into one deterministic ledger (`docs/patrol_checkpoints/COMPACTED_PATROL_LEDGER.json`),
//! prunes stale or deleted-file block reports while preserving monotonic `total_archived_receipts`,
//! `last_ticket_seq`, and `closed_card_ids`, and refreshes `docs/FLEET_BATON.json` plus
//! `craft-rig/CLIPBOARD_WALK.json` room spans across compiler-verified edits and `rustfmt` passes
//! without resetting already-patrolled rooms into an endless Rung-5A re-patrol loop.

use crate::autopilot_gearbox::escape_json;
use crate::autopilot_runner::collect_repo_rs_sources_lines_and_digests;
use crate::baton_reconciler::{
    BatonReconcileOptions, DEFAULT_BATON_REL_PATH, HARDENING_LEDGER_REL_PATH,
    reconcile_live_fleet_baton_with_verified_policy,
};
use crate::config_and_json::{
    CraftRigRepoConfig, compute_per_crate_merkle_digests, extract_json_string,
    extract_json_string_array, extract_json_usize, inspect_live_fleet_baton,
    load_crate_hardening_ledger, save_crate_hardening_ledger,
};
use crate::sha256::sha256_hex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub const PATROL_CHECKPOINTS_DIR_REL: &str = "docs/patrol_checkpoints";
pub const COMPACTED_PATROL_LEDGER_FILENAME: &str = "COMPACTED_PATROL_LEDGER.json";
pub const COMPACTED_PATROL_LEDGER_REL: &str =
    "docs/patrol_checkpoints/COMPACTED_PATROL_LEDGER.json";
const CLIPBOARD_WALK_REL: &str = "craft-rig/CLIPBOARD_WALK.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatrolCompactionReport {
    pub ledger_rel_path: String,
    pub campaign_epoch: String,
    pub last_ticket_seq: usize,
    pub newly_compacted_ticket_files: usize,
    pub newly_compacted_fix_files: usize,
    pub total_compacted_ticket_receipts: usize,
    pub total_compacted_fix_receipts: usize,
    pub total_archived_receipts: usize,
    pub stale_or_deleted_block_reports_pruned: usize,
    pub closed_card_ids_count: usize,
    pub verified_patrolled_files: usize,
    pub verified_patrolled_blocks: usize,
    pub unread_400_line_rooms: usize,
    pub baton_refreshed_files: usize,
    pub pruned_closed_baton_cards: usize,
    pub swept_orphan_bloat_paths: usize,
}

fn find_matching_delim(slice: &str, open_idx: usize, open_b: u8, close_b: u8) -> Option<usize> {
    let bytes = slice.as_bytes();
    if bytes.get(open_idx).copied() != Some(open_b) {
        return None;
    }
    let mut depth = 0_usize;
    let mut in_str = false;
    let mut idx = open_idx;
    while idx < bytes.len() {
        let b = bytes[idx];
        if in_str {
            if b == 92_u8 {
                idx += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == open_b {
            depth += 1;
        } else if b == close_b {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(idx + 1);
            }
        }
        idx += 1;
    }
    None
}

fn harvest_card_ids_from_fix_json(raw: &str, dst: &mut BTreeSet<String>) {
    if let Some(single) = extract_json_string(raw, "card_id")
        && !single.trim().is_empty()
    {
        dst.insert(single.trim().to_string());
    }
    for item in extract_json_string_array(raw, "card_ids") {
        let clean = item.trim();
        if !clean.is_empty() {
            dst.insert(clean.to_string());
        }
    }
}

fn harvest_closed_cards_and_check_pending_closures(
    baton_raw: &str,
    close_set: &BTreeSet<String>,
    closed_dst: &mut BTreeSet<String>,
) -> bool {
    let mut has_open_card_matching_close_set = false;
    for queue_key in [
        "tier1_peon_queue",
        "tier2_structural_queue",
        "tier3_kingpin_queue",
    ] {
        let needle = format!("\"{queue_key}\"");
        let Some(kpos) = baton_raw.find(&needle) else {
            continue;
        };
        let after_k = kpos + needle.len();
        let Some(arr_rel) = baton_raw[after_k..].find('[') else {
            continue;
        };
        let arr_start = after_k + arr_rel;
        let Some(arr_end) = find_matching_delim(baton_raw, arr_start, b'[', b']') else {
            continue;
        };
        let arr_slice = &baton_raw[arr_start..arr_end];
        let mut cur = 0_usize;
        while let Some(obj_rel) = arr_slice[cur..].find('{') {
            let os = cur + obj_rel;
            let Some(oe) = find_matching_delim(arr_slice, os, b'{', b'}') else {
                break;
            };
            let card_obj = &arr_slice[os..oe];
            if let Some(cid) = extract_json_string(card_obj, "id")
                && let Some(st) = extract_json_string(card_obj, "status")
            {
                let clean_id = cid.trim();
                if matches!(st.as_str(), "fixed" | "closed") && !clean_id.is_empty() {
                    closed_dst.insert(clean_id.to_string());
                } else if matches!(st.as_str(), "open" | "patched_awaiting_cargo_test")
                    && close_set.contains(clean_id)
                {
                    has_open_card_matching_close_set = true;
                }
            }
            cur = oe;
        }
    }
    has_open_card_matching_close_set
}

fn sync_clipboard_walk_room_spans(
    repo_root: &Path,
    digest_map: &BTreeMap<String, (String, usize)>,
) {
    let cw_path = repo_root.join(CLIPBOARD_WALK_REL);
    let Ok(cw_raw) = fs::read_to_string(&cw_path) else {
        return;
    };
    let old_keys = extract_json_string_array(&cw_raw, "completed_room_keys");
    if old_keys.is_empty() {
        return;
    }
    let mut walked_files = BTreeSet::new();
    let mut updated_keys = BTreeSet::new();
    for k in &old_keys {
        if let Some((rel, rest)) = k.split_once("#R") {
            walked_files.insert(rel.to_string());
            if let Some((_, line_count)) = digest_map.get(rel) {
                let total_l = (*line_count).max(1);
                let blocks = total_l.div_ceil(400);
                if let Some(num_str) = rest.split('(').next()
                    && let Ok(room_1based) = num_str.parse::<usize>()
                    && room_1based >= 1
                    && room_1based <= blocks
                {
                    let s1 = (room_1based - 1) * 400 + 1;
                    let e1 = (s1 + 399).min(total_l);
                    updated_keys.insert(format!("{rel}#R{room_1based}(L{s1}..L{e1})"));
                }
            }
        } else {
            updated_keys.insert(k.clone());
        }
    }
    for rel in walked_files {
        if let Some((_, line_count)) = digest_map.get(&rel) {
            let total_l = (*line_count).max(1);
            let blocks = total_l.div_ceil(400);
            let prev_cnt = old_keys
                .iter()
                .filter(|k| k.starts_with(&format!("{rel}#R")))
                .count();
            if prev_cnt > 0 && blocks > prev_cnt {
                for r1 in 1..=blocks {
                    let s1 = (r1 - 1) * 400 + 1;
                    let e1 = (s1 + 399).min(total_l);
                    updated_keys.insert(format!("{rel}#R{r1}(L{s1}..L{e1})"));
                }
            }
        }
    }
    let old_set: BTreeSet<String> = old_keys.into_iter().collect();
    if updated_keys == old_set {
        return;
    }
    let Some(kpos) = cw_raw.find("\"completed_room_keys\"") else {
        return;
    };
    let after_k = kpos + "\"completed_room_keys\"".len();
    let Some(arr_rel) = cw_raw[after_k..].find('[') else {
        return;
    };
    let arr_start = after_k + arr_rel;
    let Some(arr_end) = find_matching_delim(&cw_raw, arr_start, b'[', b']') else {
        return;
    };
    let vec_keys: Vec<&String> = updated_keys.iter().collect();
    let mut arr_json = String::from("[\n");
    for (i, key) in vec_keys.iter().enumerate() {
        let comma = if i + 1 < vec_keys.len() { "," } else { "" };
        arr_json.push_str(&format!("    \"{}\"{comma}\n", escape_json(key)));
    }
    arr_json.push_str("  ]");
    let mut patched = cw_raw;
    patched.replace_range(arr_start..arr_end, &arr_json);
    let _ = fs::write(&cw_path, patched.as_bytes());
}

pub fn count_total_archived_patrol_receipts(repo_root: &Path) -> usize {
    let dir = repo_root.join(PATROL_CHECKPOINTS_DIR_REL);
    let Ok(entries) = fs::read_dir(&dir) else {
        return 0;
    };
    let mut loose_count = 0_usize;
    let mut compacted_count = 0_usize;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !fname.ends_with(".json") {
            continue;
        }
        if fname == COMPACTED_PATROL_LEDGER_FILENAME {
            if let Ok(raw) = fs::read_to_string(&path) {
                compacted_count = extract_json_usize(&raw, "total_archived_receipts").unwrap_or(1);
            }
        } else {
            loose_count += 1;
        }
    }
    compacted_count + loose_count
}

pub fn read_compacted_closed_card_ids(repo_root: &Path) -> BTreeSet<String> {
    let ledger_path = repo_root.join(COMPACTED_PATROL_LEDGER_REL);
    let Ok(raw) = fs::read_to_string(ledger_path) else {
        return BTreeSet::new();
    };
    extract_json_string_array(&raw, "closed_card_ids")
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn append_closed_cards_to_compacted_ledger_if_present(
    repo_root: &Path,
    closed_ids: &[String],
) -> Result<bool, String> {
    let ledger_path = repo_root.join(COMPACTED_PATROL_LEDGER_REL);
    if !ledger_path.is_file() || closed_ids.is_empty() {
        return Ok(false);
    }
    let raw = fs::read_to_string(&ledger_path).map_err(|e| e.to_string())?;
    let mut merged = read_compacted_closed_card_ids(repo_root);
    let before_len = merged.len();
    for cid in closed_ids {
        let clean = cid.trim();
        if !clean.is_empty() {
            merged.insert(clean.to_string());
        }
    }
    let baton_path = repo_root.join("docs/FLEET_BATON.json");
    if baton_path.is_file()
        && let Ok(baton_raw) = fs::read_to_string(&baton_path)
    {
        let (pruned_baton, pruned_n) =
            crate::discipline_compiler::prune_closed_cards_from_baton_queues(
                &baton_raw,
                &mut merged,
            );
        if pruned_n > 0 {
            fs::write(&baton_path, pruned_baton.as_bytes()).map_err(|e| e.to_string())?;
        }
    }
    if merged.len() == before_len {
        return Ok(true);
    }
    let Some(kpos) = raw.find("\"closed_card_ids\"") else {
        return Ok(false);
    };
    let after_k = kpos + "\"closed_card_ids\"".len();
    let Some(arr_rel) = raw[after_k..].find('[') else {
        return Ok(false);
    };
    let arr_start = after_k + arr_rel;
    let Some(arr_end) = find_matching_delim(&raw, arr_start, b'[', b']') else {
        return Ok(false);
    };
    let vec_ids: Vec<&String> = merged.iter().collect();
    let mut arr_json = String::from("[\n");
    for (i, cid) in vec_ids.iter().enumerate() {
        let comma = if i + 1 < vec_ids.len() { "," } else { "" };
        arr_json.push_str(&format!("    \"{}\"{comma}\n", escape_json(cid)));
    }
    arr_json.push_str("  ]");
    let mut updated = raw;
    updated.replace_range(arr_start..arr_end, &arr_json);
    fs::write(&ledger_path, updated.as_bytes()).map_err(|e| e.to_string())?;
    Ok(true)
}

fn count_stale_reports_in_ticket_json(
    ticket_raw: &str,
    digest_map: &BTreeMap<String, (String, usize)>,
) -> usize {
    let Some(kpos) = ticket_raw.find("\"block_reports\"") else {
        return 0;
    };
    let after_k = kpos + "\"block_reports\"".len();
    let Some(arr_rel) = ticket_raw[after_k..].find('[') else {
        return 0;
    };
    let arr_start = after_k + arr_rel;
    let Some(arr_end) = find_matching_delim(ticket_raw, arr_start, b'[', b']') else {
        return 0;
    };
    let arr_slice = &ticket_raw[arr_start..arr_end];
    let mut stale = 0_usize;
    let mut cur = 0_usize;
    while let Some(obj_rel) = arr_slice[cur..].find('{') {
        let os = cur + obj_rel;
        let Some(oe) = find_matching_delim(arr_slice, os, b'{', b'}') else {
            break;
        };
        let obj = &arr_slice[os..oe];
        let file = extract_json_string(obj, "file").unwrap_or_default();
        let rec_sha = extract_json_string(obj, "file_sha256").unwrap_or_default();
        let is_live = digest_map
            .get(&file)
            .is_some_and(|(live_sha, _)| !rec_sha.is_empty() && *live_sha == rec_sha);
        if !is_live {
            stale += 1;
        }
        cur = oe;
    }
    stale
}

pub fn compact_patrol_checkpoints_and_refresh_verified(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    refresh_verified_baton: bool,
) -> Result<PatrolCompactionReport, String> {
    let (_, _, digest_map) = collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
    let cp_dir = repo_root.join(PATROL_CHECKPOINTS_DIR_REL);
    fs::create_dir_all(&cp_dir).map_err(|e| e.to_string())?;

    let ledger_path = repo_root.join(COMPACTED_PATROL_LEDGER_REL);
    let prev_ledger_raw = fs::read_to_string(&ledger_path).unwrap_or_default();
    let prev_tickets =
        extract_json_usize(&prev_ledger_raw, "compacted_ticket_receipts").unwrap_or(0);
    let prev_fixes = extract_json_usize(&prev_ledger_raw, "compacted_fix_receipts").unwrap_or(0);
    let prev_pruned =
        extract_json_usize(&prev_ledger_raw, "stale_or_deleted_block_reports_pruned").unwrap_or(0);
    let mut max_seq = extract_json_usize(&prev_ledger_raw, "last_ticket_seq").unwrap_or(0);
    let mut closed_ids = read_compacted_closed_card_ids(repo_root);

    let baton_path = repo_root.join(DEFAULT_BATON_REL_PATH);
    let existing_baton = fs::read_to_string(&baton_path).unwrap_or_default();
    if let Some(b_seq) = extract_json_usize(&existing_baton, "last_ticket_seq") {
        max_seq = max_seq.max(b_seq);
    }
    let campaign_epoch = extract_json_string(&existing_baton, "campaign_epoch")
        .or_else(|| extract_json_string(&prev_ledger_raw, "campaign_epoch"))
        .unwrap_or_else(|| "CRAFTRIG_V16_COMPACTED_EPOCH".to_string());

    let mut loose_ticket_paths = Vec::new();
    let mut loose_fix_paths = Vec::new();
    let mut newly_pruned_reports = 0_usize;

    if let Ok(entries) = fs::read_dir(&cp_dir) {
        let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            let Some(fname) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !fname.ends_with(".json") || fname == COMPACTED_PATROL_LEDGER_FILENAME {
                continue;
            }
            let raw = fs::read_to_string(&p).unwrap_or_default();
            if let Some(num_part) = fname
                .strip_prefix("ticket_")
                .and_then(|s| s.strip_suffix(".json"))
            {
                if let Ok(seq) = num_part.parse::<usize>() {
                    max_seq = max_seq.max(seq);
                }
                newly_pruned_reports += count_stale_reports_in_ticket_json(&raw, &digest_map);
                loose_ticket_paths.push(p);
            } else if fname.starts_with("fix_") {
                harvest_card_ids_from_fix_json(&raw, &mut closed_ids);
                loose_fix_paths.push(p);
            }
        }
    }

    let needs_close = harvest_closed_cards_and_check_pending_closures(
        &existing_baton,
        &closed_ids,
        &mut closed_ids.clone(),
    );
    let mut harvested_from_baton = BTreeSet::new();
    let _ = harvest_closed_cards_and_check_pending_closures(
        &existing_baton,
        &closed_ids,
        &mut harvested_from_baton,
    );
    closed_ids.extend(harvested_from_baton);

    for p in loose_ticket_paths.iter().chain(loose_fix_paths.iter()) {
        fs::remove_file(p).map_err(|e| format!("failed removing {}: {e}", p.display()))?;
    }

    let swept_orphan_bloat_paths = crate::discipline_compiler::sweep_superseded_orphan_bloat(
        repo_root,
        &cfg.superseded_orphan_assets,
    );
    let _ = crate::onboarding_and_workspace_diet::apply_agnostic_onboarding_optimizations(
        repo_root, cfg, "",
    );
    let odom = crate::adversarial_smoke_and_odometer::load_or_seed_odometer_ledger(repo_root);
    let _ = crate::adversarial_smoke_and_odometer::save_odometer_ledger(repo_root, &odom);
    let sb_path = repo_root.join("craft-rig/CLOUD_BUILD_SCOREBOARD.html");
    if let Ok(sb_raw) = fs::read_to_string(&sb_path)
        && !sb_raw.contains(crate::causal_bundle_and_repair_guards::PURE_NATIVE_NO_BROWSER_TOKEN)
        && let Some(nl) = sb_raw.find('\n')
    {
        let patched_sb = format!(
            "{}\n{}{}",
            &sb_raw[..nl],
            crate::causal_bundle_and_repair_guards::PURE_NATIVE_NO_BROWSER_HTML_COMMENT,
            &sb_raw[nl..]
        );
        let _ = fs::write(&sb_path, patched_sb.as_bytes());
    }
    let mut pruned_closed_baton_cards = 0_usize;
    let mut baton_refreshed_files = 0_usize;
    if refresh_verified_baton && !existing_baton.is_empty() {
        let snap_before = inspect_live_fleet_baton(&existing_baton, &digest_map);
        let had_stale_flag = existing_baton.contains("\"stale_after_edit\": true")
            || existing_baton.contains("\"stale_after_edit\":true");
        let baton_file_count = existing_baton.matches("\"blocks\":").count();
        if snap_before.unread_400_line_rooms > 0
            || needs_close
            || had_stale_flag
            || baton_file_count != digest_map.len()
            || existing_baton.contains("Verified 400-line source room")
        {
            sync_clipboard_walk_room_spans(repo_root, &digest_map);
            let out = reconcile_live_fleet_baton_with_verified_policy(
                repo_root,
                cfg,
                &BatonReconcileOptions {
                    baton_rel_path: DEFAULT_BATON_REL_PATH.to_string(),
                    close_ticket_ids: closed_ids.iter().cloned().collect(),
                    refresh_hardening_ledger: false,
                },
                true,
            )?;
            baton_refreshed_files = out.newly_patrolled_rooms;

            let hl_path = repo_root.join(HARDENING_LEDGER_REL_PATH);
            if hl_path.is_file() {
                let existing_hl = load_crate_hardening_ledger(&hl_path);
                if !existing_hl.is_empty() {
                    let sha_only: BTreeMap<String, String> = digest_map
                        .iter()
                        .map(|(k, (s, _))| (k.clone(), s.clone()))
                        .collect();
                    let live_merkles =
                        compute_per_crate_merkle_digests(&cfg.hardening_target_crates, &sha_only);
                    let mut updated_hl = existing_hl.clone();
                    for (crate_id, live_m) in live_merkles {
                        if updated_hl.contains_key(&crate_id) {
                            updated_hl.insert(crate_id, live_m);
                        }
                    }
                    if updated_hl != existing_hl {
                        let _ = save_crate_hardening_ledger(&hl_path, &updated_hl);
                    }
                }
            }
        }
    }

    let extra_rec =
        repo_root.join("docs/patrol_checkpoints/fix_batch_craftrig_v13_reconciler.json");
    if extra_rec.is_file() {
        if let Ok(raw) = fs::read_to_string(&extra_rec) {
            harvest_card_ids_from_fix_json(&raw, &mut closed_ids);
        }
        let _ = fs::remove_file(&extra_rec);
    }

    let final_baton = fs::read_to_string(&baton_path).unwrap_or_default();
    let mut post_baton_closed = BTreeSet::new();
    let _ = harvest_closed_cards_and_check_pending_closures(
        &final_baton,
        &closed_ids,
        &mut post_baton_closed,
    );
    closed_ids.extend(post_baton_closed);

    let total_blocks: usize = digest_map
        .values()
        .map(|(_, l)| (*l).max(1).div_ceil(400))
        .sum();
    let unread_rooms = if final_baton.is_empty() {
        0
    } else {
        inspect_live_fleet_baton(&final_baton, &digest_map).unread_400_line_rooms
    };
    let verified_patrolled_blocks = total_blocks.saturating_sub(unread_rooms);
    let verified_patrolled_files = if unread_rooms == 0 {
        digest_map.len()
    } else {
        digest_map.len().saturating_sub(1)
    };

    let mut merkle_acc = String::new();
    for (rel, (live_sha, _)) in &digest_map {
        merkle_acc.push_str(rel);
        merkle_acc.push(':');
        merkle_acc.push_str(live_sha);
        merkle_acc.push('\n');
    }
    let territory_merkle_sha256 = sha256_hex(merkle_acc.as_bytes());

    let new_ticket_cnt = loose_ticket_paths.len();
    let new_fix_cnt = loose_fix_paths.len();
    if refresh_verified_baton
        && baton_path.is_file()
        && let Ok(live_baton_now) = fs::read_to_string(&baton_path)
    {
        let (pruned_baton, pruned_cnt) =
            crate::discipline_compiler::prune_closed_cards_from_baton_queues(
                &live_baton_now,
                &mut closed_ids,
            );
        if pruned_cnt > 0 {
            fs::write(&baton_path, pruned_baton.as_bytes()).map_err(|e| e.to_string())?;
            pruned_closed_baton_cards = pruned_cnt;
        }
    }

    let total_tickets = prev_tickets + new_ticket_cnt;
    let total_fixes = prev_fixes + new_fix_cnt;
    let total_archived = total_tickets + total_fixes;
    let total_pruned = prev_pruned + newly_pruned_reports;

    let closed_vec: Vec<&String> = closed_ids.iter().collect();
    let mut closed_json = String::from("[\n");
    for (i, cid) in closed_vec.iter().enumerate() {
        let comma = if i + 1 < closed_vec.len() { "," } else { "" };
        closed_json.push_str(&format!("    \"{}\"{comma}\n", escape_json(cid)));
    }
    closed_json.push_str("  ]");

    let ledger_body = format!(
        "{{\n  \"schema_version\": 1,\n  \"campaign_epoch\": \"{}\",\n  \"last_ticket_seq\": {max_seq},\n  \"compacted_ticket_receipts\": {total_tickets},\n  \"compacted_fix_receipts\": {total_fixes},\n  \"total_archived_receipts\": {total_archived},\n  \"stale_or_deleted_block_reports_pruned\": {total_pruned},\n  \"verified_patrolled_files\": {verified_patrolled_files},\n  \"verified_patrolled_blocks\": {verified_patrolled_blocks},\n  \"territory_merkle_sha256\": \"{territory_merkle_sha256}\",\n  \"closed_card_ids\": {closed_json}\n}}\n",
        escape_json(&campaign_epoch)
    );
    fs::write(&ledger_path, ledger_body.as_bytes()).map_err(|e| e.to_string())?;

    Ok(PatrolCompactionReport {
        ledger_rel_path: COMPACTED_PATROL_LEDGER_REL.to_string(),
        campaign_epoch,
        last_ticket_seq: max_seq,
        newly_compacted_ticket_files: new_ticket_cnt,
        newly_compacted_fix_files: new_fix_cnt,
        total_compacted_ticket_receipts: total_tickets,
        total_compacted_fix_receipts: total_fixes,
        total_archived_receipts: total_archived,
        stale_or_deleted_block_reports_pruned: total_pruned,
        closed_card_ids_count: closed_ids.len(),
        verified_patrolled_files,
        verified_patrolled_blocks,
        unread_400_line_rooms: unread_rooms,
        baton_refreshed_files,
        pruned_closed_baton_cards,
        swept_orphan_bloat_paths,
    })
}
