// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.4.0` Pre-Gate OOM In-Flight Marker, Passive Outer-Wrapper & Per-Ticket Cycle
//! Observer, and Total Engineering Drag Clusterer (`<= 24 KiB`).

use crate::autopilot_gearbox::escape_json;
use crate::config_and_json::{
    CraftRigRepoConfig, extract_json_string, extract_json_usize, inspect_live_fleet_baton,
    inspect_pending_ingest_bite,
};
use crate::friction_telemetry::{
    ByteCliffZone, CRAFT_RIG_VERSION_TAG, FileGeometryProfile, FrictionReceipt,
    IN_FLIGHT_MARKER_FILE, TELEMETRY_DIR_REL, TICKET_OBSERVER_FILE,
    WRAPPER_STALL_GAP_THRESHOLD_SECS, extract_rustc_diagnostic_summary, inspect_rs_file_geometry,
    lookup_dormant_known_pattern, now_epoch_secs, write_atomic_file, write_atomic_friction_receipt,
};
use crate::sha256::{merkle_tree_hex, sha256_hex};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub fn resolve_active_ticket_and_unlock_tuple(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> (String, String, FileGeometryProfile) {
    let mut token_digests = BTreeMap::new();
    let mut raw_digests_and_lines = BTreeMap::new();
    let mut largest_hazard = FileGeometryProfile {
        rel_path: "NONE".to_string(),
        total_bytes: 0,
        total_lines: 0,
        cliff_zone: ByteCliffZone::GreenSafe,
        import_fan_out: 0,
        compiled_token_sha256: "0".repeat(64),
    };
    let roots = if cfg.scan_roots.is_empty() {
        vec!["craft-rig/src".to_string()]
    } else {
        cfg.scan_roots.clone()
    };
    for root_rel in &roots {
        collect_token_digests_under(
            repo_root,
            &repo_root.join(root_rel),
            &mut token_digests,
            &mut raw_digests_and_lines,
            &mut largest_hazard,
        );
    }

    let ingest_ticket = fs::read_to_string(repo_root.join("craft-rig/INGEST_QUEUE.json"))
        .ok()
        .and_then(|raw| inspect_pending_ingest_bite(&raw))
        .map(|(pkg, idx)| format!("{pkg}#bite_{idx}"));
    let baton_raw = fs::read_to_string(repo_root.join("docs/FLEET_BATON.json")).unwrap_or_default();
    let baton_snap = inspect_live_fleet_baton(&baton_raw, &raw_digests_and_lines);
    let baton_ticket = baton_snap
        .next_hard_card
        .as_ref()
        .map(|(id, _)| id.clone())
        .or_else(|| {
            if baton_snap.open_easy + baton_snap.open_medium > 0 {
                Some(format!(
                    "BATON_OPEN_E{}_M{}",
                    baton_snap.open_easy, baton_snap.open_medium
                ))
            } else {
                None
            }
        });
    let ticket_id = ingest_ticket
        .or(baton_ticket)
        .unwrap_or_else(|| "UNASSIGNED_SHIFT_WORK".to_string());
    let token_merkle = merkle_tree_hex(&token_digests);
    let lock_sha = fs::read(repo_root.join("Cargo.lock"))
        .map(|b| sha256_hex(&b))
        .unwrap_or_else(|_| "no-cargo-lock".to_string());
    let unlock = format!(
        "tok={}::lock={}::rig=v{CRAFT_RIG_VERSION_TAG}",
        &token_merkle[..16.min(token_merkle.len())],
        &lock_sha[..12.min(lock_sha.len())]
    );
    (ticket_id, unlock, largest_hazard)
}

fn collect_token_digests_under(
    repo_root: &Path,
    dir: &Path,
    digests: &mut BTreeMap<String, String>,
    raw_digests_and_lines: &mut BTreeMap<String, (String, usize)>,
    largest: &mut FileGeometryProfile,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if !matches!(name, "target" | ".git" | "node_modules") {
                collect_token_digests_under(repo_root, &p, digests, raw_digests_and_lines, largest);
            }
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs")
            && let Ok(raw) = fs::read_to_string(&p)
        {
            let rel = p
                .strip_prefix(repo_root)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            let prof = inspect_rs_file_geometry(&rel, &raw);
            if prof.total_bytes > largest.total_bytes {
                *largest = prof.clone();
            }
            raw_digests_and_lines
                .insert(rel.clone(), (sha256_hex(raw.as_bytes()), prof.total_lines));
            digests.insert(rel, prof.compiled_token_sha256);
        }
    }
}

pub fn check_passive_wrapper_stall_between_calls(repo_root: &Path, cfg: &CraftRigRepoConfig) {
    let obs_path = repo_root.join(TELEMETRY_DIR_REL).join(TICKET_OBSERVER_FILE);
    let Ok(prev_raw) = fs::read_to_string(&obs_path) else {
        return;
    };
    let prev_ticket = extract_json_string(&prev_raw, "ticket_id").unwrap_or_default();
    let prev_epoch = extract_json_usize(&prev_raw, "last_epoch_secs").unwrap_or(0) as u64;
    let ring_csv = extract_json_string(&prev_raw, "token_ring_csv").unwrap_or_default();
    let last_tok = ring_csv.split(',').next_back().unwrap_or("");
    if prev_ticket.is_empty() || prev_epoch == 0 || last_tok.is_empty() {
        return;
    }
    let now = now_epoch_secs();
    let gap = now.saturating_sub(prev_epoch);
    if !(WRAPPER_STALL_GAP_THRESHOLD_SECS..=3600).contains(&gap) {
        return;
    }
    let readonly_scout_advanced = ["craft-rig/CLIPBOARD_WALK.json", "docs/FLEET_BATON.json"]
        .iter()
        .any(|rel| {
            fs::metadata(repo_root.join(rel))
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .is_some_and(|d| d.as_secs() >= prev_epoch)
        });
    if readonly_scout_advanced {
        let refreshed = prev_raw.replacen(
            &format!("\"last_epoch_secs\": {prev_epoch}"),
            &format!("\"last_epoch_secs\": {now}"),
            1,
        );
        let _ = write_atomic_file(&obs_path, refreshed.as_bytes());
        return;
    }
    let (live_ticket, unlock_tuple, hazard) =
        resolve_active_ticket_and_unlock_tuple(repo_root, cfg);
    let live_tok_prefix = unlock_tuple
        .strip_prefix("tok=")
        .and_then(|s| s.split("::").next())
        .unwrap_or("");
    if live_ticket == prev_ticket
        && !live_tok_prefix.is_empty()
        && last_tok.starts_with(live_tok_prefix)
    {
        let diag = format!(
            "WRAPPER_ANCHOR_OR_READ_STALL: {gap}s elapsed on `{live_ticket}` with zero compiled-token delta"
        );
        let summary = extract_rustc_diagnostic_summary(&diag, &diag);
        let rec = FrictionReceipt {
            seq: 0,
            epoch_secs: now,
            kind: "WRAPPER_ANCHOR_OR_READ_STALL".to_string(),
            ticket_id: live_ticket,
            cassette_bite_id: String::new(),
            target_file: hazard.rel_path,
            target_bytes: hazard.total_bytes,
            target_lines: hazard.total_lines,
            byte_cliff_zone: hazard.cliff_zone.as_str().to_string(),
            import_fan_out: hazard.import_fan_out,
            command_summary: "passive-inter-call-disk-observer".to_string(),
            exit_code: 1,
            wasted_wall_secs: gap,
            mem_avail_mib: 0,
            shmem_tmp_mib: 0,
            container_reset: false,
            non_progress_strikes: 1,
            stage2_breaker_advisory: "OUTER_WRAPPER_ZERO_DELTA_STUTTER".to_string(),
            unlock_tuple,
            fp_strict_hex: summary.fp_strict_hex,
            fp_coarse_hex: summary.fp_coarse_hex,
            strict_template: summary.strict_template,
            coarse_template: summary.coarse_template,
            primary_diagnostic: diag,
            matched_pattern_id: "KP_03_WRAPPER_SEARCH_ANCHOR_STALL".to_string(),
            known_pattern_regression: false,
            recommended_defense: "BOUNDED_LINE_WINDOW_READ".to_string(),
        };
        let _ = write_atomic_friction_receipt(repo_root, rec);
        let refreshed = prev_raw.replacen(
            &format!("\"last_epoch_secs\": {prev_epoch}"),
            &format!("\"last_epoch_secs\": {now}"),
            1,
        );
        let _ = write_atomic_file(&obs_path, refreshed.as_bytes());
    }
}

#[allow(clippy::too_many_arguments)]
pub fn begin_in_flight_gate_marker(
    repo_root: &Path,
    boot_id: &str,
    ticket_id: &str,
    cassette_bite_id: &str,
    gate_label: &str,
    command_summary: &str,
    mem_avail_mib: usize,
    shmem_tmp_mib: usize,
    unlock_tuple: &str,
) -> Result<(), String> {
    let path = repo_root
        .join(TELEMETRY_DIR_REL)
        .join(IN_FLIGHT_MARKER_FILE);
    let json = format!(
        "{{\n  \"boot_id\": \"{}\",\n  \"started_epoch_secs\": {},\n  \"ticket_id\": \"{}\",\n  \"cassette_bite_id\": \"{}\",\n  \"gate_label\": \"{}\",\n  \"command_summary\": \"{}\",\n  \"mem_avail_mib\": {},\n  \"shmem_tmp_mib\": {},\n  \"unlock_tuple\": \"{}\"\n}}\n",
        escape_json(boot_id),
        now_epoch_secs(),
        escape_json(ticket_id),
        escape_json(cassette_bite_id),
        escape_json(gate_label),
        escape_json(command_summary),
        mem_avail_mib,
        shmem_tmp_mib,
        escape_json(unlock_tuple),
    );
    write_atomic_file(&path, json.as_bytes())
}

pub fn clear_in_flight_gate_marker(repo_root: &Path) {
    let path = repo_root
        .join(TELEMETRY_DIR_REL)
        .join(IN_FLIGHT_MARKER_FILE);
    if path.exists() {
        let _ = fs::remove_file(path);
    }
}

pub fn reap_orphaned_in_flight_marker(
    repo_root: &Path,
    current_boot_id: &str,
) -> Option<FrictionReceipt> {
    let path = repo_root
        .join(TELEMETRY_DIR_REL)
        .join(IN_FLIGHT_MARKER_FILE);
    let raw = fs::read_to_string(&path).ok()?;
    let prev_boot = extract_json_string(&raw, "boot_id").unwrap_or_default();
    let started = extract_json_usize(&raw, "started_epoch_secs").unwrap_or(0) as u64;
    let now = now_epoch_secs();
    let boot_changed = !prev_boot.is_empty() && prev_boot != current_boot_id;
    let stale_orphan = now.saturating_sub(started) >= 600;
    if !boot_changed && !stale_orphan {
        return None;
    }
    let _ = fs::remove_file(&path);
    let cmd_sum = extract_json_string(&raw, "command_summary").unwrap_or_default();
    let ticket_id = extract_json_string(&raw, "ticket_id").unwrap_or_default();
    let bite_id = extract_json_string(&raw, "cassette_bite_id").unwrap_or_default();
    let gate_label = extract_json_string(&raw, "gate_label").unwrap_or_default();
    let mem_mib = extract_json_usize(&raw, "mem_avail_mib").unwrap_or(0);
    let shmem_mib = extract_json_usize(&raw, "shmem_tmp_mib").unwrap_or(0);
    let unlock = extract_json_string(&raw, "unlock_tuple").unwrap_or_default();
    let diag = format!(
        "CONTAINER_OOM_OR_RESET during `{gate_label}` (boot_changed={boot_changed}, pre_mem={mem_mib}MiB, pre_shmem={shmem_mib}MiB)"
    );
    let summary = extract_rustc_diagnostic_summary(&diag, &diag);
    let (matched_id, is_reg, defense) = match lookup_dormant_known_pattern(
        repo_root,
        &summary.fp_strict_hex,
        &summary.fp_coarse_hex,
        &diag,
    ) {
        Some((kp, reg)) => (kp.pattern_id, reg, kp.stage2_defense_class),
        None => (
            "UNCATALOGED".to_string(),
            false,
            "SCRATCH_DISK_TMPFS_GUARD".to_string(),
        ),
    };
    let rec = FrictionReceipt {
        seq: 0,
        epoch_secs: now,
        kind: "CONTAINER_OOM_OR_RESET".to_string(),
        ticket_id,
        cassette_bite_id: bite_id,
        target_file: "CONTAINER_MEMORY_BOUNDARY".to_string(),
        target_bytes: 0,
        target_lines: 0,
        byte_cliff_zone: ByteCliffZone::GreenSafe.as_str().to_string(),
        import_fan_out: 0,
        command_summary: cmd_sum,
        exit_code: 137,
        wasted_wall_secs: now.saturating_sub(started).min(1800),
        mem_avail_mib: mem_mib,
        shmem_tmp_mib: shmem_mib,
        container_reset: true,
        non_progress_strikes: 1,
        stage2_breaker_advisory: "CONTAINER_RECYCLE_DETECTED".to_string(),
        unlock_tuple: unlock,
        fp_strict_hex: summary.fp_strict_hex,
        fp_coarse_hex: summary.fp_coarse_hex,
        strict_template: summary.strict_template,
        coarse_template: summary.coarse_template,
        primary_diagnostic: diag,
        matched_pattern_id: matched_id,
        known_pattern_regression: is_reg,
        recommended_defense: defense,
    };
    let saved_path = write_atomic_friction_receipt(repo_root, rec.clone()).ok();
    let mut final_rec = rec;
    if let Some(p) = saved_path
        && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
        && let Some(seq_num) = stem.split('-').next().and_then(|n| n.parse::<usize>().ok())
    {
        final_rec.seq = seq_num;
    }
    Some(final_rec)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TicketAttemptVerdict {
    pub kind_override: Option<String>,
    pub non_progress_strikes: usize,
    pub breaker_advisory: String,
    pub cycle_period: Option<usize>,
}

pub fn evaluate_and_persist_ticket_progress(
    repo_root: &Path,
    ticket_id: &str,
    compiled_token_merkle: &str,
    gate_passed: bool,
    error_count: usize,
    fp_strict_hex: &str,
) -> TicketAttemptVerdict {
    let obs_path = repo_root.join(TELEMETRY_DIR_REL).join(TICKET_OBSERVER_FILE);
    let prev_raw = fs::read_to_string(&obs_path).unwrap_or_default();
    let same_ticket = extract_json_string(&prev_raw, "ticket_id").unwrap_or_default() == ticket_id;
    let mut strikes = if same_ticket {
        extract_json_usize(&prev_raw, "non_progress_strikes").unwrap_or(0)
    } else {
        0
    };
    let mut best_errors = if same_ticket {
        extract_json_usize(&prev_raw, "best_error_count").unwrap_or(usize::MAX)
    } else {
        usize::MAX
    };
    let mut token_ring: Vec<String> = if same_ticket {
        extract_json_string(&prev_raw, "token_ring_csv")
            .unwrap_or_default()
            .split(',')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    } else {
        Vec::new()
    };
    let mut fp_ring: Vec<String> = if same_ticket {
        extract_json_string(&prev_raw, "fp_ring_csv")
            .unwrap_or_default()
            .split(',')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    } else {
        Vec::new()
    };

    let mut kind_override = None;
    let mut cycle_period = None;
    if gate_passed {
        strikes = 0;
        best_errors = 0;
    } else {
        for period in 1..=3 {
            if token_ring.len() >= period
                && token_ring[token_ring.len() - period] == compiled_token_merkle
            {
                cycle_period = Some(period);
                break;
            }
        }
        if let Some(p) = cycle_period {
            strikes += 1;
            kind_override = Some(if p == 1 {
                "SEMANTIC_STASIS".to_string()
            } else {
                format!("TOKEN_HASH_OSCILLATION_P{p}")
            });
        } else {
            let unseen_fp = !fp_ring.iter().any(|x| x == fp_strict_hex);
            let shrank = error_count < best_errors;
            if shrank || (unseen_fp && error_count <= best_errors) {
                if shrank {
                    best_errors = error_count;
                }
                strikes = 0;
            } else {
                strikes += 1;
            }
        }
    }

    token_ring.push(compiled_token_merkle.to_string());
    while token_ring.len() > 8 {
        token_ring.remove(0);
    }
    if !fp_strict_hex.is_empty() {
        fp_ring.push(fp_strict_hex.to_string());
        while fp_ring.len() > 8 {
            fp_ring.remove(0);
        }
    }
    let advisory = if cycle_period.is_some() && strikes >= 3 {
        "STRIKE_3_CYCLE_QUARANTINE_CANDIDATE"
    } else if strikes >= 4 {
        "STRIKE_4_STAGNATION_QUARANTINE_CANDIDATE"
    } else if strikes >= 2 {
        "STRIKE_2_WARNING_ADVISORY"
    } else {
        "OBSERVATIONAL_NORMAL"
    };

    let saved = format!(
        "{{\n  \"ticket_id\": \"{}\",\n  \"last_epoch_secs\": {},\n  \"non_progress_strikes\": {},\n  \"best_error_count\": {},\n  \"token_ring_csv\": \"{}\",\n  \"fp_ring_csv\": \"{}\"\n}}\n",
        escape_json(ticket_id),
        now_epoch_secs(),
        strikes,
        if best_errors == usize::MAX {
            999_999
        } else {
            best_errors
        },
        escape_json(&token_ring.join(",")),
        escape_json(&fp_ring.join(",")),
    );
    let _ = write_atomic_file(&obs_path, saved.as_bytes());
    TicketAttemptVerdict {
        kind_override,
        non_progress_strikes: strikes,
        breaker_advisory: advisory.to_string(),
        cycle_period,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrictionClusterSummary {
    pub fp_coarse_hex: String,
    pub fp_strict_sample_hex: String,
    pub coarse_template: String,
    pub dominant_kind: String,
    pub occurrences: usize,
    pub container_resets: usize,
    pub max_strikes: usize,
    pub wasted_wall_secs: u64,
    pub total_drag_seconds: u64,
    pub affected_tickets: Vec<String>,
    pub affected_files: Vec<String>,
    pub max_target_bytes: usize,
    pub highest_cliff_zone: String,
    pub known_pattern_id: String,
    pub has_regression: bool,
    pub recommended_defense: String,
    pub sample_diagnostic: String,
    pub sample_command: String,
    pub latest_unlock_tuple: String,
}

pub fn compute_total_engineering_drag_secs(
    wasted_wall_secs: u64,
    container_resets: usize,
    max_strikes: usize,
    occurrences: usize,
) -> u64 {
    wasted_wall_secs
        .saturating_add((container_resets as u64).saturating_mul(1800))
        .saturating_add((max_strikes as u64).saturating_mul(60))
        .saturating_add((occurrences as u64).saturating_mul(2))
}

pub fn cluster_receipts_by_engineering_drag(
    receipts: &[FrictionReceipt],
) -> Vec<FrictionClusterSummary> {
    let mut grouped: BTreeMap<String, Vec<&FrictionReceipt>> = BTreeMap::new();
    for r in receipts {
        let key = if r.fp_coarse_hex.is_empty() {
            r.kind.clone()
        } else {
            r.fp_coarse_hex.clone()
        };
        grouped.entry(key).or_default().push(r);
    }
    let mut clusters = Vec::new();
    for (fp_coarse, list) in grouped {
        let first = list[0];
        let occurrences = list.len();
        let container_resets = list.iter().filter(|r| r.container_reset).count();
        let max_strikes = list
            .iter()
            .map(|r| r.non_progress_strikes)
            .max()
            .unwrap_or(0);
        let wasted_wall_secs: u64 = list.iter().map(|r| r.wasted_wall_secs).sum();
        let total_drag_seconds = compute_total_engineering_drag_secs(
            wasted_wall_secs,
            container_resets,
            max_strikes,
            occurrences,
        );
        let mut tickets = BTreeSet::new();
        let mut files = BTreeSet::new();
        let mut max_bytes = 0_usize;
        let mut highest_zone = ByteCliffZone::GreenSafe.as_str().to_string();
        let mut has_reg = false;
        for r in &list {
            if !r.ticket_id.is_empty() {
                tickets.insert(r.ticket_id.clone());
            }
            if !r.target_file.is_empty() && r.target_file != "NONE" {
                files.insert(r.target_file.clone());
            }
            if r.target_bytes >= max_bytes {
                max_bytes = r.target_bytes;
                if !r.byte_cliff_zone.is_empty() {
                    highest_zone = r.byte_cliff_zone.clone();
                }
            }
            if r.known_pattern_regression {
                has_reg = true;
            }
        }
        let last = list[list.len() - 1];
        clusters.push(FrictionClusterSummary {
            fp_coarse_hex: fp_coarse,
            fp_strict_sample_hex: last.fp_strict_hex.clone(),
            coarse_template: first.coarse_template.clone(),
            dominant_kind: last.kind.clone(),
            occurrences,
            container_resets,
            max_strikes,
            wasted_wall_secs,
            total_drag_seconds,
            affected_tickets: tickets.into_iter().collect(),
            affected_files: files.into_iter().collect(),
            max_target_bytes: max_bytes,
            highest_cliff_zone: highest_zone,
            known_pattern_id: last.matched_pattern_id.clone(),
            has_regression: has_reg,
            recommended_defense: last.recommended_defense.clone(),
            sample_diagnostic: last.primary_diagnostic.clone(),
            sample_command: last.command_summary.clone(),
            latest_unlock_tuple: last.unlock_tuple.clone(),
        });
    }
    clusters.sort_by(|a, b| {
        b.total_drag_seconds
            .cmp(&a.total_drag_seconds)
            .then_with(|| a.fp_coarse_hex.cmp(&b.fp_coarse_hex))
    });
    clusters
}
