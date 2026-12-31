// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.5.0` Honest Five-Gate Bayesian Readiness Thermometer & Multi-Pass Rescan
//! Convergence Estimator (`<= 24 KiB`, 100% project-agnostic, zero external dependencies).
//!
//! Replaces single-ratio `done / (done + visible_open)` denominator inflation with:
//! 1. **G0 (`15%`) — Structural & Viewer Byte-Cliff Hygiene**: Counts `> 46,080 B` viewer-cliff
//!    files, `> 24 KiB` oversized cartridges, `> 1,200L` stateful monoliths, and discipline errors.
//! 2. **G1 (`25%`) — Hash-Locked 3-Tier Room Coverage**: Weights 400-line rooms across
//!    `UNINSPECTED` (`0.0`), `DIRTY_EDITED_NEEDS_RESCAN` (`0.5`), and `CLEAN_LIVE_SHA` (`1.0`).
//! 3. **G2 (`25%`) — Bayesian Gamma-Poisson + Galton-Watson Multi-Pass Ticket Convergence**:
//!    Projects unseen Pass-1 tickets inside unwalked/dirty rooms (`alpha_0 = 1.5, beta_0 = 20.0`)
//!    and secondary rework across dirty-hash rescans (`alpha_reintro = 0.15`) so filing expected
//!    tickets during scans never pushes completion backward.
//! 4. **G3 (`20%`) — Hard Real-Signal / Corpus / Stress Verification Gates**: Reads live pass vs.
//!    `NOT_RUN` status from `STATE.json` `orthogonal_verification`.
//! 5. **G4 (`15%`) — Law-12 Protected Human Sensory / Ear Sign-Off**: Caps automated readiness at
//!    `85.0%` until every configured human sensory gate is explicitly human-signed at release SHA.

use crate::autopilot_gearbox::escape_json;
use crate::config_and_json::{extract_json_string, extract_json_string_array, extract_json_usize};
use crate::friction_telemetry::VIEWER_TRUNCATION_CLIFF_BYTES;
use crate::pre_ingest_cartridge::DEFAULT_MAX_CARTRIDGE_BYTES;
use crate::sha256::sha256_hex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub const BAYESIAN_PRIOR_ALPHA_TICKETS: f64 = 1.5;
pub const BAYESIAN_PRIOR_BETA_ROOMS: f64 = 20.0;
pub const MULTI_PASS_BAD_FIX_RATE_ALPHA: f64 = 0.15;
pub const PRE_HUMAN_SENSORY_AUTOMATED_CAP_TENTHS: u32 = 850;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HonestThermometerInputs {
    pub total_scanned_files: usize,
    pub red_line_stateful_monoliths_gt_1200l: usize,
    pub red_viewer_cliff_files_gt_46080b: usize,
    pub yellow_over_24kib_cartridges: usize,
    pub discipline_or_ui_violations: usize,
    pub total_400l_rooms: usize,
    pub clean_live_sha_rooms: usize,
    pub dirty_edited_needs_rescan_rooms: usize,
    pub closed_tickets_cumulative: usize,
    pub open_tickets_live: usize,
    pub tickets_discovered_in_current_walk: usize,
    pub rooms_walked_in_current_walk: usize,
    pub hard_real_signal_gates_passed: usize,
    pub hard_real_signal_gates_total: usize,
    pub awaiting_human_audit_candidates: usize,
    pub human_sensory_signed_at_head: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HonestThermometerSummary {
    pub honest_completion_tenths: u32,
    pub stage_envelope_cap_tenths: u32,
    pub g0_structural_tenths: u32,
    pub g1_room_coverage_tenths: u32,
    pub g2_ticket_convergence_tenths: u32,
    pub g3_hard_stress_tenths: u32,
    pub g4_human_sensory_tenths: u32,
    pub total_400l_rooms: usize,
    pub clean_live_sha_rooms: usize,
    pub dirty_edited_needs_rescan_rooms: usize,
    pub uninspected_rooms: usize,
    pub red_viewer_cliff_files_gt_46080b: usize,
    pub yellow_over_24kib_cartridges: usize,
    pub projected_unseen_pass1_tenths: u32,
    pub projected_secondary_rework_tenths: u32,
    pub expected_remaining_tickets_tenths: u32,
    pub expected_remaining_room_scans: usize,
    pub hard_real_signal_gates_passed: usize,
    pub hard_real_signal_gates_total: usize,
    pub awaiting_human_audit_candidates: usize,
    pub human_sensory_signed_at_head: bool,
    pub estimated_shifts_to_pre_sensory_cap: usize,
    pub rule_of_three_95pct_bound_hundredths: Option<u32>,
}

impl HonestThermometerSummary {
    pub fn format_tenths_pct(tenths: u32) -> String {
        format!("{}.{}%", tenths / 10, tenths % 10)
    }

    pub fn format_five_gate_status_line(&self) -> String {
        format!(
            "G0_Struct={} ({} >46KB cliffs) | G1_Rooms={} ({} clean, {} dirty, {} unwalked / {}) | G2_Tickets={} | G3_HardStress={} ({}/{}) | G4_HumanSignOff={} (cap {})",
            Self::format_tenths_pct(self.g0_structural_tenths),
            self.red_viewer_cliff_files_gt_46080b,
            Self::format_tenths_pct(self.g1_room_coverage_tenths),
            self.clean_live_sha_rooms,
            self.dirty_edited_needs_rescan_rooms,
            self.uninspected_rooms,
            self.total_400l_rooms,
            Self::format_tenths_pct(self.g2_ticket_convergence_tenths),
            Self::format_tenths_pct(self.g3_hard_stress_tenths),
            self.hard_real_signal_gates_passed,
            self.hard_real_signal_gates_total,
            Self::format_tenths_pct(self.g4_human_sensory_tenths),
            Self::format_tenths_pct(self.stage_envelope_cap_tenths),
        )
    }

    pub fn format_bayesian_projection_line(&self, open_tickets: usize) -> String {
        format!(
            "{open_tickets} visible open + ~{}.{} unseen Pass-1 + ~{}.{} multi-pass rework = ~{}.{} expected tickets & ~{} room scans to zero-ticket clean sweep",
            self.projected_unseen_pass1_tenths / 10,
            self.projected_unseen_pass1_tenths % 10,
            self.projected_secondary_rework_tenths / 10,
            self.projected_secondary_rework_tenths % 10,
            self.expected_remaining_tickets_tenths / 10,
            self.expected_remaining_tickets_tenths % 10,
            self.expected_remaining_room_scans,
        )
    }

    pub fn render_json_fragment(&self) -> String {
        let ro3 = match self.rule_of_three_95pct_bound_hundredths {
            Some(v) => format!("{}.{:02}", v / 100, v % 100),
            None => "null".to_string(),
        };
        format!(
            "  \"honest_five_gate_thermometer\": {{\n    \"g0_structural_pct\": \"{}\",\n    \"g1_room_coverage_pct\": \"{}\",\n    \"g2_ticket_convergence_pct\": \"{}\",\n    \"g3_hard_stress_pct\": \"{}\",\n    \"g4_human_sensory_pct\": \"{}\",\n    \"stage_envelope_cap_pct\": \"{}\",\n    \"total_400l_rooms\": {},\n    \"clean_live_sha_rooms\": {},\n    \"dirty_edited_needs_rescan_rooms\": {},\n    \"uninspected_rooms\": {},\n    \"red_viewer_cliff_files_gt_46080b\": {},\n    \"yellow_over_24kib_cartridges\": {},\n    \"expected_remaining_tickets\": \"{}.{}\",\n    \"expected_remaining_room_scans\": {},\n    \"hard_real_signal_gates_passed\": {},\n    \"hard_real_signal_gates_total\": {},\n    \"awaiting_human_audit_candidates\": {},\n    \"human_sensory_signed_at_head\": {},\n    \"rule_of_three_95pct_defect_bound_pct\": {}\n  }}",
            escape_json(&Self::format_tenths_pct(self.g0_structural_tenths)),
            escape_json(&Self::format_tenths_pct(self.g1_room_coverage_tenths)),
            escape_json(&Self::format_tenths_pct(self.g2_ticket_convergence_tenths)),
            escape_json(&Self::format_tenths_pct(self.g3_hard_stress_tenths)),
            escape_json(&Self::format_tenths_pct(self.g4_human_sensory_tenths)),
            escape_json(&Self::format_tenths_pct(self.stage_envelope_cap_tenths)),
            self.total_400l_rooms,
            self.clean_live_sha_rooms,
            self.dirty_edited_needs_rescan_rooms,
            self.uninspected_rooms,
            self.red_viewer_cliff_files_gt_46080b,
            self.yellow_over_24kib_cartridges,
            self.expected_remaining_tickets_tenths / 10,
            self.expected_remaining_tickets_tenths % 10,
            self.expected_remaining_room_scans,
            self.hard_real_signal_gates_passed,
            self.hard_real_signal_gates_total,
            self.awaiting_human_audit_candidates,
            self.human_sensory_signed_at_head,
            ro3,
        )
    }
}

fn to_tenths(pct_0_to_100: f64) -> u32 {
    (pct_0_to_100.clamp(0.0, 100.0) * 10.0).round() as u32
}

/// Pure mathematical evaluator for the Five-Gate Bayesian Readiness Thermometer.
pub fn evaluate_honest_five_gate_thermometer(
    inp: &HonestThermometerInputs,
) -> HonestThermometerSummary {
    let total_rooms_usize = inp.total_400l_rooms.max(1);
    let total_rooms = total_rooms_usize as f64;
    let clean_capped = inp.clean_live_sha_rooms.min(total_rooms_usize);
    let dirty_capped = inp
        .dirty_edited_needs_rescan_rooms
        .min(total_rooms_usize.saturating_sub(clean_capped));
    let uninspected_rooms = total_rooms_usize.saturating_sub(clean_capped + dirty_capped);

    let posterior_lambda = (BAYESIAN_PRIOR_ALPHA_TICKETS
        + inp.tickets_discovered_in_current_walk as f64)
        / (BAYESIAN_PRIOR_BETA_ROOMS + inp.rooms_walked_in_current_walk as f64);

    let effective_unverified_rooms = (uninspected_rooms as f64) + 0.5 * (dirty_capped as f64);
    let projected_unseen_pass1 = effective_unverified_rooms * posterior_lambda;

    let unresolved_base = (inp.open_tickets_live as f64) + projected_unseen_pass1;
    let expected_remaining_to_zero = unresolved_base / (1.0 - MULTI_PASS_BAD_FIX_RATE_ALPHA);
    let projected_secondary_rework = (expected_remaining_to_zero - unresolved_base).max(0.0);

    let needs_clean_sweep_pass =
        inp.open_tickets_live > 0 || uninspected_rooms > 0 || dirty_capped > 0;
    let expected_remaining_inspections = ((uninspected_rooms as f64)
        + (dirty_capped as f64)
        + 1.5 * expected_remaining_to_zero
        + if needs_clean_sweep_pass {
            total_rooms
        } else {
            0.0
        })
    .round() as usize;

    let total_files = inp.total_scanned_files.max(1) as f64;
    let non_cliff_yellow = inp
        .yellow_over_24kib_cartridges
        .saturating_sub(inp.red_viewer_cliff_files_gt_46080b);
    let byte_debt_equiv = (inp.red_viewer_cliff_files_gt_46080b as f64)
        + (non_cliff_yellow as f64) * 0.35
        + (inp.red_line_stateful_monoliths_gt_1200l as f64) * 2.0
        + (inp.discipline_or_ui_violations as f64) * 3.0;
    let g0 = ((total_files - byte_debt_equiv).max(0.0) / total_files).clamp(0.0, 1.0);

    let weighted_rooms = (clean_capped as f64) + 0.5 * (dirty_capped as f64);
    let g1 = (weighted_rooms / total_rooms).clamp(0.0, 1.0);

    let total_ticket_envelope = (inp.closed_tickets_cumulative as f64) + expected_remaining_to_zero;
    let g2 = if total_ticket_envelope <= 1.0e-9 {
        1.0
    } else {
        ((inp.closed_tickets_cumulative as f64) / total_ticket_envelope).clamp(0.0, 1.0)
    };

    let g3 = if inp.hard_real_signal_gates_total == 0 {
        1.0
    } else {
        ((inp.hard_real_signal_gates_passed as f64) / (inp.hard_real_signal_gates_total as f64))
            .clamp(0.0, 1.0)
    };

    let g4 = if inp.human_sensory_signed_at_head && inp.awaiting_human_audit_candidates == 0 {
        1.0
    } else {
        0.0
    };

    let raw_weighted_pct = 100.0 * (0.15 * g0 + 0.25 * g1 + 0.25 * g2 + 0.20 * g3 + 0.15 * g4);

    let mut cap_pct = 100.0_f64;
    if inp.discipline_or_ui_violations > 0 || inp.red_line_stateful_monoliths_gt_1200l > 0 {
        cap_pct = cap_pct.min(35.0);
    }
    if needs_clean_sweep_pass {
        let scan_and_fix_envelope = 25.0 + 47.0 * (0.60 * g1 + 0.40 * g2);
        cap_pct = cap_pct.min(scan_and_fix_envelope);
    }
    if inp.hard_real_signal_gates_total > 0
        && inp.hard_real_signal_gates_passed < inp.hard_real_signal_gates_total
    {
        cap_pct = cap_pct.min(72.0 + 13.0 * g3);
    }
    if !inp.human_sensory_signed_at_head || inp.awaiting_human_audit_candidates > 0 {
        cap_pct = cap_pct.min((PRE_HUMAN_SENSORY_AUTOMATED_CAP_TENTHS as f64) / 10.0);
    }

    let honest_pct = raw_weighted_pct.min(cap_pct);
    let est_minutes = (expected_remaining_inspections as f64) * 0.35
        + expected_remaining_to_zero * 5.0
        + (inp.red_viewer_cliff_files_gt_46080b as f64) * 7.0;
    let est_shifts = if !needs_clean_sweep_pass && inp.red_viewer_cliff_files_gt_46080b == 0 {
        0
    } else {
        (est_minutes.ceil().max(1.0) as usize).div_ceil(48)
    };

    let rule_of_three = if !needs_clean_sweep_pass {
        Some(((300.0 / total_rooms) * 100.0).round() as u32)
    } else {
        None
    };

    HonestThermometerSummary {
        honest_completion_tenths: to_tenths(honest_pct),
        stage_envelope_cap_tenths: to_tenths(cap_pct),
        g0_structural_tenths: to_tenths(g0 * 100.0),
        g1_room_coverage_tenths: to_tenths(g1 * 100.0),
        g2_ticket_convergence_tenths: to_tenths(g2 * 100.0),
        g3_hard_stress_tenths: to_tenths(g3 * 100.0),
        g4_human_sensory_tenths: to_tenths(g4 * 100.0),
        total_400l_rooms: total_rooms_usize,
        clean_live_sha_rooms: clean_capped,
        dirty_edited_needs_rescan_rooms: dirty_capped,
        uninspected_rooms,
        red_viewer_cliff_files_gt_46080b: inp.red_viewer_cliff_files_gt_46080b,
        yellow_over_24kib_cartridges: inp.yellow_over_24kib_cartridges,
        projected_unseen_pass1_tenths: (projected_unseen_pass1 * 10.0).round() as u32,
        projected_secondary_rework_tenths: (projected_secondary_rework * 10.0).round() as u32,
        expected_remaining_tickets_tenths: (expected_remaining_to_zero * 10.0).round() as u32,
        expected_remaining_room_scans: expected_remaining_inspections,
        hard_real_signal_gates_passed: inp.hard_real_signal_gates_passed,
        hard_real_signal_gates_total: inp.hard_real_signal_gates_total,
        awaiting_human_audit_candidates: inp.awaiting_human_audit_candidates,
        human_sensory_signed_at_head: inp.human_sensory_signed_at_head,
        estimated_shifts_to_pre_sensory_cap: est_shifts,
        rule_of_three_95pct_bound_hundredths: rule_of_three,
    }
}

/// Discovers live workspace byte-cliff counts, hash-locked 400-line room scan coverage, and
/// `STATE.json` hard-stress / human-sensory gates when multi-pass ledgers exist on disk.
pub fn probe_live_workspace_honest_thermometer(
    repo_root: &Path,
    workspace_line_counts: &BTreeMap<String, usize>,
    red_line_stateful_monoliths: usize,
    discipline_or_ui_violations: usize,
    closed_baton_tickets: usize,
    active_open_tickets: usize,
) -> Option<HonestThermometerSummary> {
    let cw_path = repo_root.join("craft-rig/CLIPBOARD_WALK.json");
    let state_path = repo_root.join("STATE.json");
    if !cw_path.is_file() && !state_path.is_file() {
        return None;
    }

    let mut red_cliff = 0_usize;
    let mut yellow_over_24k = 0_usize;
    let mut live_shas = BTreeMap::new();
    for rel in workspace_line_counts.keys() {
        if let Ok(bytes) = fs::read(repo_root.join(rel)) {
            if bytes.len() > VIEWER_TRUNCATION_CLIFF_BYTES {
                red_cliff += 1;
            }
            if bytes.len() > DEFAULT_MAX_CARTRIDGE_BYTES {
                yellow_over_24k += 1;
            }
            live_shas.insert(rel.clone(), sha256_hex(&bytes));
        }
    }

    let cw_raw = fs::read_to_string(&cw_path).unwrap_or_default();
    let walked_keys: BTreeSet<String> = extract_json_string_array(&cw_raw, "completed_room_keys")
        .into_iter()
        .collect();
    let walk_tickets =
        extract_json_usize(&cw_raw, "tickets_logged_this_walk").unwrap_or(active_open_tickets);
    let walk_cursor = extract_json_usize(&cw_raw, "cursor_index").unwrap_or(walked_keys.len());

    let baton_raw = fs::read_to_string(repo_root.join("docs/FLEET_BATON.json")).unwrap_or_default();
    let baton_file_shas = extract_baton_territory_shas_and_stale(&baton_raw);

    let total_snapshot = extract_json_usize(&cw_raw, "total_rooms_snapshot").unwrap_or(0);
    let mut computed_rooms = 0_usize;
    let mut clean_live_rooms = 0_usize;
    let mut dirty_rooms = 0_usize;

    for (rel, &lines) in workspace_line_counts {
        let total_l = lines.max(1);
        let blocks = total_l.div_ceil(400);
        computed_rooms += blocks;
        let live_sha = live_shas.get(rel).map(String::as_str).unwrap_or("");
        let (recorded_sha, flagged_stale) = baton_file_shas
            .get(rel)
            .map(|(s, st)| (s.as_str(), *st))
            .unwrap_or(("", false));
        let sha_drifted =
            !recorded_sha.is_empty() && !live_sha.is_empty() && recorded_sha != live_sha;

        for b_idx in 0..blocks {
            let start_l = b_idx * 400 + 1;
            let end_l = (start_l + 399).min(total_l);
            let room_key = format!("{rel}#R{}(L{start_l}..L{end_l})", b_idx + 1);
            let was_walked = walked_keys.contains(&room_key)
                || walked_keys
                    .iter()
                    .any(|k| k.starts_with(&format!("{rel}#R{}(", b_idx + 1)));
            if was_walked {
                if flagged_stale || sha_drifted {
                    dirty_rooms += 1;
                } else {
                    clean_live_rooms += 1;
                }
            }
        }
    }
    if walked_keys.is_empty() && walk_cursor > 0 {
        clean_live_rooms = walk_cursor.min(computed_rooms.max(total_snapshot));
    }
    let total_400l_rooms = computed_rooms.max(total_snapshot).max(1);

    let state_raw = fs::read_to_string(&state_path).unwrap_or_default();
    let (hard_passed, hard_total, awaiting_human, human_signed) =
        parse_state_hard_and_human_gates(&state_raw);

    Some(evaluate_honest_five_gate_thermometer(
        &HonestThermometerInputs {
            total_scanned_files: workspace_line_counts.len().max(1),
            red_line_stateful_monoliths_gt_1200l: red_line_stateful_monoliths,
            red_viewer_cliff_files_gt_46080b: red_cliff,
            yellow_over_24kib_cartridges: yellow_over_24k,
            discipline_or_ui_violations,
            total_400l_rooms,
            clean_live_sha_rooms: clean_live_rooms,
            dirty_edited_needs_rescan_rooms: dirty_rooms,
            closed_tickets_cumulative: closed_baton_tickets,
            open_tickets_live: active_open_tickets,
            tickets_discovered_in_current_walk: walk_tickets,
            rooms_walked_in_current_walk: walk_cursor.max(clean_live_rooms + dirty_rooms),
            hard_real_signal_gates_passed: hard_passed,
            hard_real_signal_gates_total: hard_total,
            awaiting_human_audit_candidates: awaiting_human,
            human_sensory_signed_at_head: human_signed,
        },
    ))
}

fn extract_baton_territory_shas_and_stale(baton_raw: &str) -> BTreeMap<String, (String, bool)> {
    let mut map = BTreeMap::new();
    let Some(tpos) = baton_raw.find("\"territory_map\"") else {
        return map;
    };
    let tail = &baton_raw[tpos..];
    for line in tail.lines() {
        let t = line.trim();
        if t.ends_with(".rs\": {")
            && let Some(stripped) = t.strip_prefix('"')
            && let Some(end_q) = stripped.find("\": {")
        {
            let rel = stripped[..end_q].to_string();
            if let Some(kpos) = tail.find(&format!("\"{rel}\"")) {
                let win_end = (kpos + 4096).min(tail.len());
                let win = &tail[kpos..win_end];
                let sha = extract_json_string(win, "sha256").unwrap_or_default();
                let stale = win.contains("\"stale_after_edit\": true")
                    || win.contains("\"stale_after_edit\":true");
                map.insert(rel, (sha, stale));
            }
        }
    }
    map
}

fn parse_state_hard_and_human_gates(state_raw: &str) -> (usize, usize, usize, bool) {
    if state_raw.trim().is_empty() {
        return (1, 1, 0, false);
    }
    let awaiting =
        extract_json_string_array(state_raw, "breakthrough_candidates_awaiting_ear_audit").len();
    let mut human_gate_seen = false;
    let mut human_all_signed = true;
    let mut hard_passed = 0_usize;
    let mut hard_total = 0_usize;

    for line in state_raw.lines() {
        let t = line.trim().trim_end_matches(',');
        let Some(colon) = t.find("\":") else {
            continue;
        };
        let key = t[..colon].trim_start_matches('"');
        let val = t[colon + 2..].trim().trim_matches('"');
        let key_l = key.to_ascii_lowercase();
        let val_u = val.to_ascii_uppercase();

        if key_l.contains("human_listening") || key_l.contains("sensory_gate") {
            human_gate_seen = true;
            if !(val_u.starts_with("SIGNED") || val_u.starts_with("HUMAN_PASS")) {
                human_all_signed = false;
            }
            continue;
        }
        let is_hard_campaign = key_l.contains("corpus")
            || key_l.contains("room_miked")
            || key_l.contains("7gate_certificate")
            || key_l.contains("stress")
            || key_l.contains("field_trial");
        if is_hard_campaign {
            if val_u.starts_with("PASS") {
                hard_total += 1;
                hard_passed += 1;
            } else if val_u.contains("NOT_RUN")
                || val_u.contains("PENDING")
                || val_u.contains("FAIL")
            {
                hard_total += 1;
            }
        }
    }
    let signed = human_gate_seen && human_all_signed && awaiting == 0;
    if hard_total == 0 {
        (1, 1, awaiting, signed)
    } else {
        (hard_passed, hard_total, awaiting, signed)
    }
}
