// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig` Law 22: Dual-Meter Breathing-Room Leg Governor & `CONTINUITY_BATON.json`.

use crate::autopilot_gearbox::escape_json;
use crate::autopilot_runner::collect_repo_rs_sources_lines_and_digests;
use crate::config_and_json::{
    CraftRigRepoConfig, VerificationGateReceipt, extract_json_string, extract_json_string_array,
    extract_json_usize, inspect_live_fleet_baton, load_verification_gate_receipt,
};
use crate::container_diet::read_linux_memory_and_cgroup_headroom;
use crate::deep_logic_audit_ledger::evaluate_deep_audit_coverage;
use crate::shopkeeper_and_clipboard::{
    CLIPBOARD_ROOM_LINES, ClipboardWalkState, ShopkeeperShiftPlan, build_workspace_clipboard_rooms,
    load_clipboard_walk_state,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub const CONTINUITY_BATON_REL: &str = "craft-rig/state/CONTINUITY_BATON.json";
pub const DEFAULT_MAX_SCAN_LEG_BYTES: usize = 560 * 1024;
pub const DEFAULT_MAX_SCAN_LEG_ROOMS: usize = 56;
pub const LOW_HEADROOM_MAX_SCAN_LEG_BYTES: usize = 360 * 1024;
pub const LOW_HEADROOM_MAX_SCAN_LEG_ROOMS: usize = 36;
pub const LOW_HEADROOM_THRESHOLD_MIB: f64 = 2200.0;
pub const MAX_COMPLETED_SCAN_HISTORY: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanLegWindow {
    pub leg_index_1based: usize,
    pub start_room_0based: usize,
    pub end_room_0based_excl: usize,
    pub room_count: usize,
    pub byte_count: usize,
    pub first_file_1based: usize,
    pub last_file_1based: usize,
    pub first_file_rel: String,
    pub last_file_rel: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ScanContinuityStatus {
    pub total_files: usize,
    pub completed_files_count: usize,
    pub ongoing_file_1based: usize,
    pub ongoing_file_rel: String,
    pub total_rooms: usize,
    pub completed_rooms_count: usize,
    pub total_legs: usize,
    pub active_leg_1based: usize,
    pub leg_rooms_completed: usize,
    pub leg_rooms_total: usize,
    pub leg_bytes_total: usize,
    pub leg_boundary_reached: bool,
    pub current_leg_file_span: String,
    pub next_leg_file_span: String,
    pub human_file_progress: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContinuityBatonLedger {
    pub completed_full_system_scans: usize,
    pub active_scan_pass_number: usize,
    pub active_phase: String,
    pub files_progress_label: String,
    pub current_leg_label: String,
    pub last_leg_summary: String,
    pub next_leg_assignment: String,
    pub last_closed_tickets_summary: String,
    pub completed_scans_history: Vec<String>,
}

pub fn compute_scan_leg_budget(avail_mib: f64) -> (usize, usize) {
    if avail_mib > 0.0 && avail_mib < LOW_HEADROOM_THRESHOLD_MIB {
        (
            LOW_HEADROOM_MAX_SCAN_LEG_BYTES,
            LOW_HEADROOM_MAX_SCAN_LEG_ROOMS,
        )
    } else {
        (DEFAULT_MAX_SCAN_LEG_BYTES, DEFAULT_MAX_SCAN_LEG_ROOMS)
    }
}

fn room_byte_len(raw: &str, s1: usize, e1: usize) -> usize {
    if raw.is_empty() || e1 < s1 {
        return 0;
    }
    raw.lines()
        .enumerate()
        .filter(|(i, _)| *i + 1 >= s1 && *i < e1)
        .map(|(_, l)| l.len() + 1)
        .sum()
}

pub fn partition_rooms_into_scan_legs(
    raw_files: &BTreeMap<String, String>,
    scope_prefix: &str,
    avail_mib: f64,
) -> Vec<ScanLegWindow> {
    let (max_b, max_r) = compute_scan_leg_budget(avail_mib);
    let rooms = build_workspace_clipboard_rooms(raw_files, scope_prefix);
    if rooms.is_empty() {
        return Vec::new();
    }
    let mut f_idx: BTreeMap<String, usize> = BTreeMap::new();
    for r in &rooms {
        let n = f_idx.len() + 1;
        f_idx.entry(r.rel_path.clone()).or_insert(n);
    }
    let rb: Vec<usize> = rooms
        .iter()
        .map(|r| {
            raw_files
                .get(&r.rel_path)
                .map_or(CLIPBOARD_ROOM_LINES * 32, |s| {
                    room_byte_len(s, r.start_line_1based, r.end_line_1based)
                })
        })
        .collect();

    let (mut legs, mut s) = (Vec::new(), 0_usize);
    while s < rooms.len() {
        let (mut e, mut acc) = (s, 0_usize);
        while e < rooms.len() && (e == s || (acc + rb[e] <= max_b && e - s < max_r)) {
            acc += rb[e];
            e += 1;
        }
        let (fr, lr) = (&rooms[s], &rooms[e - 1]);
        let f1 = f_idx.get(&fr.rel_path).copied().unwrap_or(1);
        let f2 = f_idx.get(&lr.rel_path).copied().unwrap_or(f1);
        legs.push(ScanLegWindow {
            leg_index_1based: legs.len() + 1,
            start_room_0based: s,
            end_room_0based_excl: e,
            room_count: e - s,
            byte_count: acc,
            first_file_1based: f1,
            last_file_1based: f2,
            first_file_rel: fr.rel_path.clone(),
            last_file_rel: lr.rel_path.clone(),
        });
        s = e;
    }
    legs
}

pub fn reconcile_clipboard_walk_for_file_splits(
    state: &mut ClipboardWalkState,
    raw_files: &BTreeMap<String, String>,
) {
    let all = build_workspace_clipboard_rooms(raw_files, &state.scope_prefix);
    state.total_rooms_snapshot = all.len();
    if !state.active || state.completed_room_keys.is_empty() {
        return;
    }
    let done: BTreeSet<&str> = state
        .completed_room_keys
        .iter()
        .map(String::as_str)
        .collect();
    state.cursor_index = all
        .iter()
        .position(|r| !done.contains(r.room_key.as_str()))
        .unwrap_or(all.len());
    if state.cursor_index >= all.len() {
        state.active = false;
    }
}

pub fn evaluate_scan_continuity(
    raw_files: &BTreeMap<String, String>,
    state: &ClipboardWalkState,
    avail_mib: f64,
) -> ScanContinuityStatus {
    let rooms = build_workspace_clipboard_rooms(raw_files, &state.scope_prefix);
    let legs = partition_rooms_into_scan_legs(raw_files, &state.scope_prefix, avail_mib);
    if rooms.is_empty() {
        return ScanContinuityStatus::default();
    }
    let (mut f_order, mut f_tot, mut f_done) = (Vec::new(), BTreeMap::new(), BTreeMap::new());
    let done_set: BTreeSet<&str> = state
        .completed_room_keys
        .iter()
        .map(String::as_str)
        .collect();
    let (mut done_rooms, mut first_open) = (0_usize, None);
    for (idx, r) in rooms.iter().enumerate() {
        if !f_tot.contains_key(&r.rel_path) {
            f_order.push(r.rel_path.clone());
        }
        *f_tot.entry(r.rel_path.clone()).or_insert(0_usize) += 1;
        let ok = if !done_set.is_empty() {
            done_set.contains(r.room_key.as_str())
        } else {
            state.has_completed_full_pass() || (state.active && idx < state.cursor_index)
        };
        if ok {
            done_rooms += 1;
            *f_done.entry(r.rel_path.clone()).or_insert(0_usize) += 1;
        } else if first_open.is_none() {
            first_open = Some(idx);
        }
    }
    let total_files = f_order.len();
    let completed_files = f_order
        .iter()
        .filter(|f| f_done.get(*f).copied().unwrap_or(0) >= f_tot.get(*f).copied().unwrap_or(1))
        .count();
    let total_legs = legs.len().max(1);
    let fmt_leg = |l: &ScanLegWindow| {
        format!(
            "Leg {}/{total_legs}: Files {}..{} of {total_files} ({} rooms, {:.1} KiB)",
            l.leg_index_1based,
            l.first_file_1based,
            l.last_file_1based,
            l.room_count,
            l.byte_count as f64 / 1024.0
        )
    };

    let Some(r_idx) = first_open else {
        let ll = &legs[legs.len() - 1];
        return ScanContinuityStatus {
            total_files,
            completed_files_count: total_files,
            ongoing_file_rel: "ALL_FILES_COMPLETE".to_string(),
            total_rooms: rooms.len(),
            completed_rooms_count: rooms.len(),
            total_legs,
            active_leg_1based: total_legs,
            leg_rooms_completed: ll.room_count,
            leg_rooms_total: ll.room_count,
            leg_bytes_total: ll.byte_count,
            leg_boundary_reached: true,
            current_leg_file_span: fmt_leg(ll),
            next_leg_file_span: "Tier-A complete -> Pass-2 Repair or Tier-B Deep Audit".into(),
            human_file_progress: format!(
                "Files 1..{total_files} of {total_files} surface-walked (100.0%, {}/{} rooms)",
                rooms.len(),
                rooms.len()
            ),
            ..ScanContinuityStatus::default()
        };
    };

    let ongoing_rel = rooms[r_idx].rel_path.clone();
    let ongoing_1 = f_order
        .iter()
        .position(|f| f == &ongoing_rel)
        .map_or(1, |p| p + 1);
    let lp = legs
        .iter()
        .position(|l| r_idx >= l.start_room_0based && r_idx < l.end_room_0based_excl)
        .unwrap_or(0);
    let cl = &legs[lp];
    let leg_done = r_idx.saturating_sub(cl.start_room_0based);
    let next_span = legs.get(lp + 1).map_or_else(
        || "Final Scan Leg -> Pass-2 Repair or Tier-B Deep Audit".into(),
        fmt_leg,
    );
    let pfx = if completed_files == 0 {
        String::new()
    } else {
        format!("Files 1..{completed_files} complete, ")
    };
    ScanContinuityStatus {
        total_files,
        completed_files_count: completed_files,
        ongoing_file_1based: ongoing_1,
        ongoing_file_rel: ongoing_rel.clone(),
        total_rooms: rooms.len(),
        completed_rooms_count: done_rooms,
        total_legs,
        active_leg_1based: cl.leg_index_1based,
        leg_rooms_completed: leg_done,
        leg_rooms_total: cl.room_count,
        leg_bytes_total: cl.byte_count,
        leg_boundary_reached: done_rooms > 0 && leg_done == 0 && lp > 0,
        current_leg_file_span: fmt_leg(cl),
        next_leg_file_span: next_span,
        human_file_progress: format!(
            "{pfx}File {ongoing_1} of {total_files} ongoing (`{ongoing_rel}`) — {done_rooms}/{} rooms",
            rooms.len()
        ),
    }
}

pub fn load_or_seed_continuity_baton(
    repo_root: &Path,
    clip: &ClipboardWalkState,
) -> ContinuityBatonLedger {
    if let Ok(raw) = fs::read_to_string(repo_root.join(CONTINUITY_BATON_REL)) {
        let done = extract_json_usize(&raw, "completed_full_system_scans")
            .unwrap_or_else(|| usize::from(clip.has_completed_full_pass()));
        let pass = extract_json_usize(&raw, "active_scan_pass_number")
            .unwrap_or_else(|| if clip.active { done + 1 } else { done.max(1) });
        let gs = |k: &str| extract_json_string(&raw, k).unwrap_or_default();
        return ContinuityBatonLedger {
            completed_full_system_scans: done,
            active_scan_pass_number: pass,
            active_phase: extract_json_string(&raw, "active_phase")
                .unwrap_or_else(|| "CARBON_DEEP_LOGIC_AUDIT".into()),
            files_progress_label: gs("files_progress_label"),
            current_leg_label: gs("current_leg_label"),
            last_leg_summary: gs("last_leg_summary"),
            next_leg_assignment: gs("next_leg_assignment"),
            last_closed_tickets_summary: gs("last_closed_tickets_summary"),
            completed_scans_history: extract_json_string_array(&raw, "completed_scans_history"),
        };
    }
    let done = usize::from(clip.has_completed_full_pass());
    let hist = if done > 0 {
        vec![format!(
            "pass#1:{}r:{}t",
            clip.total_rooms_snapshot, clip.tickets_logged_this_walk
        )]
    } else {
        Vec::new()
    };
    let summary = if done > 0 {
        format!(
            "Surface Scan #1 ({} rooms, {} tickets).",
            clip.total_rooms_snapshot, clip.tickets_logged_this_walk
        )
    } else {
        "0 surface scans done.".into()
    };
    ContinuityBatonLedger {
        completed_full_system_scans: done,
        active_scan_pass_number: if clip.active { done + 1 } else { done.max(1) },
        active_phase: if clip.active {
            "PASS_1_READ_ONLY_SCAN"
        } else {
            "CARBON_DEEP_LOGIC_AUDIT"
        }
        .into(),
        files_progress_label: String::new(),
        current_leg_label: String::new(),
        last_leg_summary: summary,
        next_leg_assignment: String::new(),
        last_closed_tickets_summary: "0 unrecorded ticket closures.".to_string(),
        completed_scans_history: hist,
    }
}

pub fn save_continuity_baton(repo_root: &Path, l: &ContinuityBatonLedger) -> Result<(), String> {
    let path = repo_root.join(CONTINUITY_BATON_REL);
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let sh = l
        .completed_scans_history
        .len()
        .saturating_sub(MAX_COMPLETED_SCAN_HISTORY);
    let hj: Vec<String> = l.completed_scans_history[sh..]
        .iter()
        .map(|s| format!("    \"{}\"", escape_json(s)))
        .collect();
    let hist_block = if hj.is_empty() {
        String::new()
    } else {
        format!("{}\n", hj.join(",\n"))
    };
    let body = format!(
        "{{\n  \"schema_version\": \"craftrig.continuity_baton.v1\",\n  \"completed_full_system_scans\": {},\n  \"active_scan_pass_number\": {},\n  \"active_phase\": \"{}\",\n  \"files_progress_label\": \"{}\",\n  \"current_leg_label\": \"{}\",\n  \"last_leg_summary\": \"{}\",\n  \"next_leg_assignment\": \"{}\",\n  \"last_closed_tickets_summary\": \"{}\",\n  \"completed_scans_history\": [\n{hist_block}  ]\n}}\n",
        l.completed_full_system_scans,
        l.active_scan_pass_number,
        escape_json(&l.active_phase),
        escape_json(&l.files_progress_label),
        escape_json(&l.current_leg_label),
        escape_json(&l.last_leg_summary),
        escape_json(&l.next_leg_assignment),
        escape_json(&l.last_closed_tickets_summary),
    );
    fs::write(&path, body.as_bytes()).map_err(|e| e.to_string())
}

pub fn record_start_of_new_clipboard_walk(
    repo_root: &Path,
    outgoing: &ClipboardWalkState,
    new_state: &ClipboardWalkState,
    raw_files: &BTreeMap<String, String>,
    avail_mib: f64,
) -> ContinuityBatonLedger {
    let mut l = load_or_seed_continuity_baton(repo_root, outgoing);
    if outgoing.has_completed_full_pass() && l.completed_full_system_scans == 0 {
        l.completed_full_system_scans = 1;
    }
    let s = new_state.scope_prefix.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("ALL") {
        l.active_scan_pass_number = l.completed_full_system_scans + 1;
    }
    let sc = evaluate_scan_continuity(raw_files, new_state, avail_mib);
    l.active_phase = "PASS_1_READ_ONLY_SCAN".into();
    l.files_progress_label = sc.human_file_progress;
    l.current_leg_label = sc.current_leg_file_span.clone();
    l.last_leg_summary = format!(
        "Acknowledged {} prior completed scan(s); Pass #{} (`{}`) Leg 1/{}.",
        l.completed_full_system_scans,
        l.active_scan_pass_number,
        new_state.scope_prefix,
        sc.total_legs.max(1)
    );
    l.next_leg_assignment = format!(
        "Complete {} (~6..7 bites) -> {}.",
        sc.current_leg_file_span, sc.next_leg_file_span
    );
    let _ = save_continuity_baton(repo_root, &l);
    l
}

pub fn record_clipboard_walk_step(
    repo_root: &Path,
    was_active: bool,
    after: &ClipboardWalkState,
    raw_files: &BTreeMap<String, String>,
    adv: usize,
    t_added: usize,
    avail_mib: f64,
) -> (ContinuityBatonLedger, ScanContinuityStatus) {
    let existed = repo_root.join(CONTINUITY_BATON_REL).is_file();
    let mut l = load_or_seed_continuity_baton(repo_root, after);
    if !existed && was_active {
        l.completed_full_system_scans = 0;
        l.active_scan_pass_number = 1;
        l.completed_scans_history.clear();
    }
    let sc = evaluate_scan_continuity(raw_files, after, avail_mib);
    let s = after.scope_prefix.trim();
    let full = s.is_empty() || s.eq_ignore_ascii_case("ALL");
    l.files_progress_label = sc.human_file_progress.clone();
    l.current_leg_label = sc.current_leg_file_span.clone();

    if was_active && !after.active && after.has_completed_full_pass() {
        if full {
            l.completed_full_system_scans = l
                .completed_full_system_scans
                .saturating_add(1)
                .max(l.active_scan_pass_number);
            l.active_scan_pass_number = l.completed_full_system_scans;
            l.completed_scans_history.push(format!(
                "pass#{}:{}r:{}t",
                l.completed_full_system_scans,
                after.total_rooms_snapshot,
                after.tickets_logged_this_walk
            ));
        }
        let logged = after.tickets_logged_this_walk;
        l.active_phase = if logged > 0 {
            "PASS_2_TICKET_REPAIR"
        } else {
            "CARBON_DEEP_LOGIC_AUDIT"
        }
        .into();
        l.last_leg_summary = format!(
            "Completed Full Surface Scan #{} ({} rooms, {logged} tickets).",
            l.completed_full_system_scans, sc.total_rooms
        );
        l.next_leg_assignment = if logged > 0 {
            format!("Pass-2 Repair Leg 1: drain 1 batch from {logged} logged ticket(s).")
        } else {
            "Tier-A done -> run `craft-rig next-deep-audit`.".into()
        };
    } else if adv > 0 {
        l.active_phase = "PASS_1_READ_ONLY_SCAN".into();
        l.last_leg_summary = format!(
            "Scan Pass #{}: +{adv} room(s) (+{t_added} ticket(s)); {}.",
            l.active_scan_pass_number, sc.human_file_progress
        );
        l.next_leg_assignment = if sc.leg_boundary_reached {
            format!(
                "LEG BOUNDARY -> `craft-rig leg-checkpoint`; next: {}.",
                sc.next_leg_file_span
            )
        } else {
            format!(
                "Continue {} ({}/{} rooms); next: {}.",
                sc.current_leg_file_span,
                sc.leg_rooms_completed,
                sc.leg_rooms_total,
                sc.next_leg_file_span
            )
        };
    }
    let _ = save_continuity_baton(repo_root, &l);
    (l, sc)
}

pub fn record_closed_ticket_batch_in_continuity(repo_root: &Path, closed: &[String], rem: usize) {
    if closed.is_empty() {
        return;
    }
    let mut l = load_or_seed_continuity_baton(
        repo_root,
        &load_clipboard_walk_state(&repo_root.join("craft-rig/CLIPBOARD_WALK.json")),
    );
    let prev: Vec<&str> = closed.iter().take(6).map(String::as_str).collect();
    let s = format!("Closed {} [{}]; {rem} open.", closed.len(), prev.join(", "));
    l.last_closed_tickets_summary = s.clone();
    l.last_leg_summary = format!("Repair: {s}");
    l.next_leg_assignment = if rem > 0 {
        format!("Drain next batch ({rem} open).")
    } else {
        "Run `verify-green` or `next-deep-audit`.".into()
    };
    let _ = save_continuity_baton(repo_root, &l);
}

#[allow(clippy::too_many_arguments)]
pub fn sync_multi_phase_continuity_baton(
    repo_root: &Path,
    raw_files: &BTreeMap<String, String>,
    clip: &ClipboardWalkState,
    easy: usize,
    med: usize,
    hard: usize,
    hardened: (usize, usize),
    next_crate: Option<&str>,
    shop: Option<&ShopkeeperShiftPlan>,
    unsealed: Option<&str>,
    receipt: Option<&VerificationGateReceipt>,
    avail_mib: f64,
    note: Option<&str>,
) -> (ContinuityBatonLedger, ScanContinuityStatus) {
    let mut l = load_or_seed_continuity_baton(repo_root, clip);
    if clip.has_completed_full_pass() && l.completed_full_system_scans == 0 {
        l.completed_full_system_scans = 1;
    }
    let sc = evaluate_scan_continuity(raw_files, clip, avail_mib);
    let deep = evaluate_deep_audit_coverage(repo_root, raw_files, 4);
    l.files_progress_label = sc.human_file_progress.clone();
    l.current_leg_label = sc.current_leg_file_span.clone();
    let def_gui = receipt
        .map(|r| r.deferred_native_gui_manifests.clone())
        .unwrap_or_default();

    if clip.active {
        l.active_phase = "PASS_1_READ_ONLY_SCAN".into();
        l.next_leg_assignment = format!(
            "Active {} -> {}.",
            sc.current_leg_file_span, sc.next_leg_file_span
        );
    } else if easy + med + hard > 0 {
        l.active_phase = "PASS_2_TICKET_REPAIR".into();
        let d = if easy > 0 {
            format!("Easy ({easy})")
        } else if med > 0 {
            format!("Med ({med})")
        } else {
            format!("Hard ({hard})")
        };
        l.current_leg_label = format!("Pass-2 Repair: {d}");
        l.next_leg_assignment =
            format!("Drain 1 batch of {d} via `reconcile-baton --compiler-verified`.");
    } else if unsealed.is_some() || !def_gui.is_empty() {
        l.active_phase = "FINAL_COMPILE_AND_CLIPPY_SEAL".into();
        l.current_leg_label = format!("Seal Leg (deferred_gui={:?})", def_gui);
        l.next_leg_assignment = "Run `fmt-workspace --check` + `verify-green` until exit 0.".into();
    } else if let Some(cr) = next_crate {
        l.active_phase = "CRATE_HARDENING".into();
        l.current_leg_label = format!("Hardening ({}/{}): `{cr}`", hardened.0, hardened.1);
        l.next_leg_assignment = format!("Run `record-crate-hardened --crate {cr}`.");
    } else if let Some(peel) = shop.and_then(|p| p.single_chunk_peel.as_ref()) {
        l.active_phase = "SHOPKEEPER_MONOLITH_PEEL".into();
        l.current_leg_label = format!("Peel `{}` ({}L)", peel.target_file, peel.current_lines);
        l.next_leg_assignment = format!("Peel 1 `200..400L` spoke from `{}`.", peel.target_file);
    } else if deep.pending_production_files > 0 {
        l.active_phase = "CARBON_DEEP_LOGIC_AUDIT".into();
        let top = deep
            .next_leg_targets
            .first()
            .map_or("NONE", |t| t.rel_path.as_str());
        l.current_leg_label = format!(
            "Tier-B Deep Logic ({}/{} prod; next `{top}`)",
            deep.verified_production_files, deep.total_production_files
        );
        l.next_leg_assignment = format!(
            "Run `craft-rig next-deep-audit` on `{top}` (1 Causal Bundle <= 4 files, ~16..22m pre-compaction)."
        );
    } else {
        l.active_phase = "CONVERGED_GREEN_HALT".into();
        l.current_leg_label = format!(
            "Tier-A ({} scans) & Tier-B ({}/{} prod modules) Green",
            l.completed_full_system_scans,
            deep.verified_production_files,
            deep.total_production_files
        );
        l.next_leg_assignment = "Halt automated patrol at [Slot 0] for human G4 sign-off.".into();
    }
    if let Some(n) = note.map(str::trim).filter(|s| !s.is_empty()) {
        l.last_leg_summary = n.into();
    }
    let _ = save_continuity_baton(repo_root, &l);
    (l, sc)
}

pub fn seed_or_refresh_continuity_baton_for_repo(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    note: Option<&str>,
) -> Result<(ContinuityBatonLedger, ScanContinuityStatus), String> {
    let (raw_only, _, digests) =
        collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
    let _ = crate::deep_logic_audit_ledger::ensure_seeded_deep_logic_audit_ledger(
        repo_root, &raw_only,
    )?;
    let clip = load_clipboard_walk_state(&repo_root.join("craft-rig/CLIPBOARD_WALK.json"));
    let baton = fs::read_to_string(repo_root.join("docs/FLEET_BATON.json")).unwrap_or_default();
    let snap = inspect_live_fleet_baton(&baton, &digests);
    let hard = snap.next_hard_card.as_ref().map_or(0, |(_, n)| *n);
    let rec =
        load_verification_gate_receipt(&repo_root.join("craft-rig/VERIFICATION_GATE_RECEIPT.json"));
    let avail = read_linux_memory_and_cgroup_headroom().effective_avail_mib;
    let n = cfg.hardening_target_crates.len();
    let out = sync_multi_phase_continuity_baton(
        repo_root,
        &raw_only,
        &clip,
        snap.open_easy,
        snap.open_medium,
        hard,
        (n, n),
        None,
        None,
        None,
        rec.as_ref(),
        avail,
        note,
    );
    save_continuity_baton(repo_root, &out.0)?;
    Ok(out)
}

pub fn render_zero_amnesia_continuity_box(
    l: &ContinuityBatonLedger,
    s: &ScanContinuityStatus,
) -> String {
    format!(
        "FULL SCANS DONE  : {} completed surface scan(s) | pass_index=#{}\nSCAN FILE STATUS : {}\nACTIVE PHASE LEG : [{}] {}\nLAST LEG SUMMARY : {}\nNEXT LEG HANDOFF : {}\n",
        l.completed_full_system_scans,
        l.active_scan_pass_number,
        s.human_file_progress,
        l.active_phase,
        l.current_leg_label,
        l.last_leg_summary,
        l.next_leg_assignment
    )
}
