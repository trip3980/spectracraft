#![forbid(unsafe_code)]
//! Model-Agnostic On-Demand Clipboard Walk & Calm One-Aisle Shopkeeper Upkeep Planner (`v0.8`).
//!
//! Provides two task-bounded, model-agnostic mechanisms:
//! 1. **On-Demand Clipboard Walk (`ClipboardWalkState`)**: slices workspace `.rs` files into
//!    deterministic `400-line` rooms and maintains a persistent rolling cursor in
//!    `craft-rig/CLIPBOARD_WALK.json` (`default = 8 rooms` / `<= 3,200 lines` per shift) so a
//!    creator can re-open a fresh full-codebase ticket inspection at any time—even when all
//!    `FLEET_BATON.json` room hashes match—without overwhelming smaller context windows.
//! 2. **Calm Shopkeeper Upkeep (`ShopkeeperShiftPlan`)**: caps off-peak maintenance to **at most
//!    one** oversized file and **strictly one** `200..=400`-line leaf-spoke extraction per shift
//!    (plus `<= 3` `TIER_1` Easy cards and `<= 5` reachability-proven dead helpers), preventing
//!    multi-chunk shattering panics on multi-thousand-line files and leaving `TIER_2`/`TIER_3`
//!    core algorithmic cards untouched on `docs/FLEET_BATON.json`.

use crate::config_and_json::{
    extract_json_bool, extract_json_string, extract_json_string_array, extract_json_usize,
};
use crate::sha256::sha256_hex;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const CLIPBOARD_ROOM_LINES: usize = 400;
pub const DEFAULT_CLIPBOARD_ROOMS_PER_BITE: usize = 8;
pub const SHOPKEEPER_PEEL_MIN_LINES: usize = 200;
pub const SHOPKEEPER_PEEL_MAX_LINES: usize = 400;
pub const SHOPKEEPER_MAX_FILES_PER_SHIFT: usize = 1;
pub const SHOPKEEPER_MAX_EASY_CARDS_PER_SHIFT: usize = 3;
pub const SHOPKEEPER_MAX_TIDY_ITEMS_PER_SHIFT: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardRoomSlice {
    pub room_key: String,
    pub rel_path: String,
    pub room_index_1based: usize,
    pub total_rooms_in_file: usize,
    pub start_line_1based: usize,
    pub end_line_1based: usize,
    pub room_sha256_short: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardWalkState {
    pub active: bool,
    pub scope_prefix: String,
    pub rooms_per_bite: usize,
    pub cursor_index: usize,
    pub total_rooms_snapshot: usize,
    pub tickets_logged_this_walk: usize,
    pub completed_room_keys: Vec<String>,
}

impl Default for ClipboardWalkState {
    fn default() -> Self {
        Self {
            active: false,
            scope_prefix: "ALL".to_string(),
            rooms_per_bite: DEFAULT_CLIPBOARD_ROOMS_PER_BITE,
            cursor_index: 0,
            total_rooms_snapshot: 0,
            tickets_logged_this_walk: 0,
            completed_room_keys: Vec::new(),
        }
    }
}

fn json_escape_str(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out
}

fn path_matches_scope_prefix(rel_path: &str, normalized_scope: &str) -> bool {
    rel_path == normalized_scope
        || rel_path
            .strip_prefix(normalized_scope)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Deterministically slices all matching workspace `.rs` files into sequential `400-line` rooms.
pub fn build_workspace_clipboard_rooms(
    raw_files: &BTreeMap<String, String>,
    scope_prefix: &str,
) -> Vec<ClipboardRoomSlice> {
    let normalized_scope = scope_prefix.trim().trim_end_matches('/');
    let filter_all = normalized_scope.is_empty() || normalized_scope.eq_ignore_ascii_case("ALL");
    let mut rooms = Vec::new();

    for (rel_path, raw) in raw_files {
        if !filter_all && !path_matches_scope_prefix(rel_path, normalized_scope) {
            continue;
        }
        let lines: Vec<&str> = raw.lines().collect();
        let total_lines = lines.len().max(1);
        let total_rooms = total_lines.div_ceil(CLIPBOARD_ROOM_LINES);

        for room_idx in 0..total_rooms {
            let start_0 = room_idx * CLIPBOARD_ROOM_LINES;
            let end_0 = ((room_idx + 1) * CLIPBOARD_ROOM_LINES).min(lines.len());
            let chunk_text = if start_0 < end_0 {
                lines[start_0..end_0].join("\n")
            } else {
                String::new()
            };
            let digest = sha256_hex(chunk_text.as_bytes());
            let start_1 = start_0 + 1;
            let end_1 = if lines.is_empty() { 1 } else { end_0 };
            let room_num = room_idx + 1;
            let room_key = format!("{rel_path}#R{room_num}(L{start_1}..L{end_1})");
            rooms.push(ClipboardRoomSlice {
                room_key,
                rel_path: rel_path.clone(),
                room_index_1based: room_num,
                total_rooms_in_file: total_rooms,
                start_line_1based: start_1,
                end_line_1based: end_1,
                room_sha256_short: digest[..16].to_string(),
            });
        }
    }
    rooms
}

pub fn load_clipboard_walk_state(path: &Path) -> ClipboardWalkState {
    let Ok(raw) = fs::read_to_string(path) else {
        return ClipboardWalkState::default();
    };
    let active = extract_json_bool(&raw, "active").unwrap_or(false);
    let scope_prefix =
        extract_json_string(&raw, "scope_prefix").unwrap_or_else(|| "ALL".to_string());
    let rooms_per_bite = extract_json_usize(&raw, "rooms_per_bite")
        .unwrap_or(DEFAULT_CLIPBOARD_ROOMS_PER_BITE)
        .clamp(1, 24);
    let cursor_index = extract_json_usize(&raw, "cursor_index").unwrap_or(0);
    let total_rooms_snapshot = extract_json_usize(&raw, "total_rooms_snapshot").unwrap_or(0);
    let tickets_logged_this_walk =
        extract_json_usize(&raw, "tickets_logged_this_walk").unwrap_or(0);
    let completed_room_keys = extract_json_string_array(&raw, "completed_room_keys");

    ClipboardWalkState {
        active,
        scope_prefix,
        rooms_per_bite,
        cursor_index,
        total_rooms_snapshot,
        tickets_logged_this_walk,
        completed_room_keys,
    }
}

pub fn save_clipboard_walk_state(path: &Path, state: &ClipboardWalkState) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut completed_json = String::new();
    for (idx, key) in state.completed_room_keys.iter().enumerate() {
        let comma = if idx + 1 < state.completed_room_keys.len() {
            ","
        } else {
            ""
        };
        completed_json.push_str(&format!("    \"{}\"{comma}\n", json_escape_str(key)));
    }
    let body = format!(
        "{{\n  \"schema_version\": 1,\n  \"active\": {},\n  \"scope_prefix\": \"{}\",\n  \"rooms_per_bite\": {},\n  \"cursor_index\": {},\n  \"total_rooms_snapshot\": {},\n  \"tickets_logged_this_walk\": {},\n  \"completed_room_keys\": [\n{}  ]\n}}\n",
        state.active,
        json_escape_str(&state.scope_prefix),
        state.rooms_per_bite.clamp(1, 24),
        state.cursor_index,
        state.total_rooms_snapshot,
        state.tickets_logged_this_walk,
        completed_json
    );
    fs::write(path, body.as_bytes()).map_err(|e| e.to_string())
}

/// Starts (or restarts from room `0`) an on-demand clipboard patrol across `scope_prefix`.
pub fn start_fresh_clipboard_walk(
    raw_files: &BTreeMap<String, String>,
    scope_prefix: &str,
    rooms_per_bite: usize,
) -> (ClipboardWalkState, Vec<ClipboardRoomSlice>) {
    let clean_scope = if scope_prefix.trim().is_empty() {
        "ALL".to_string()
    } else {
        scope_prefix.trim().trim_end_matches('/').to_string()
    };
    let clamped_bite = rooms_per_bite.clamp(1, 24);
    let all_rooms = build_workspace_clipboard_rooms(raw_files, &clean_scope);
    let first_bite: Vec<ClipboardRoomSlice> =
        all_rooms.iter().take(clamped_bite).cloned().collect();
    let state = ClipboardWalkState {
        active: !all_rooms.is_empty(),
        scope_prefix: clean_scope,
        rooms_per_bite: clamped_bite,
        cursor_index: 0,
        total_rooms_snapshot: all_rooms.len(),
        tickets_logged_this_walk: 0,
        completed_room_keys: Vec::new(),
    };
    (state, first_bite)
}

/// Returns the active slice of rooms at `state.cursor_index`, advancing first if `advance_rooms > 0`.
pub fn advance_or_peek_clipboard_walk(
    state: &mut ClipboardWalkState,
    raw_files: &BTreeMap<String, String>,
    advance_rooms: usize,
    tickets_added: usize,
) -> Vec<ClipboardRoomSlice> {
    let all_rooms = build_workspace_clipboard_rooms(raw_files, &state.scope_prefix);
    state.total_rooms_snapshot = all_rooms.len();
    state.tickets_logged_this_walk = state.tickets_logged_this_walk.saturating_add(tickets_added);

    if advance_rooms > 0 && state.active {
        let end_idx = (state.cursor_index + advance_rooms).min(all_rooms.len());
        for slice in &all_rooms[state.cursor_index.min(all_rooms.len())..end_idx] {
            if !state.completed_room_keys.contains(&slice.room_key) {
                state.completed_room_keys.push(slice.room_key.clone());
            }
        }
        state.cursor_index = end_idx;
    }

    if state.cursor_index >= all_rooms.len() {
        state.cursor_index = all_rooms.len();
        state.active = false;
        return Vec::new();
    }

    let bite_end = (state.cursor_index + state.rooms_per_bite.clamp(1, 24)).min(all_rooms.len());
    all_rooms[state.cursor_index..bite_end].to_vec()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SingleChunkPeelAssignment {
    pub target_file: String,
    pub current_lines: usize,
    pub current_budget_ceiling: usize,
    pub peel_lines_min: usize,
    pub peel_lines_max: usize,
    pub recommended_new_budget_ceiling: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShopkeeperShiftPlan {
    pub max_files_to_split_this_shift: usize,
    pub single_chunk_peel: Option<SingleChunkPeelAssignment>,
    pub total_monoliths_in_backlog: usize,
    pub easy_cards_available: usize,
    pub easy_cards_this_shift_cap: usize,
    pub dead_helpers_available: usize,
    pub dead_helpers_this_shift_cap: usize,
    pub parked_medium_cards_untouched: usize,
    pub parked_hard_cards_untouched: usize,
}

impl ShopkeeperShiftPlan {
    pub fn short_scoreboard_summary(&self) -> String {
        match &self.single_chunk_peel {
            Some(peel) => format!(
                "1-spoke peel on {} ({}L -> <= {}L) | Easy<={} | Tidy<={}",
                peel.target_file,
                peel.current_lines,
                peel.recommended_new_budget_ceiling,
                self.easy_cards_this_shift_cap,
                self.dead_helpers_this_shift_cap
            ),
            None => format!(
                "0 monolith peels pending | Easy<={} | Tidy<={}",
                self.easy_cards_this_shift_cap, self.dead_helpers_this_shift_cap
            ),
        }
    }
}

/// Computes a calm, strictly bounded *One Aisle Per Shift* Shopkeeper Upkeep assignment:
/// - Picks **at most 1** oversized file (preferring the largest file in `grandfathered_split_backlog`,
///   or any file exceeding `soft_warn_lines`) and caps extraction to **one `200..=400`-line leaf spoke**
///   with a monotonic budget ratchet so no model ever tries to shatter a 10,000-line file in one turn!
/// - Caps `TIER_1` Easy fixes to `<= 3` and dead-helper sweeps to `<= 5`, parking all `TIER_2` Medium
///   and `TIER_3` Hard cards untouched.
pub fn plan_shopkeeper_upkeep_shift(
    grandfathered_backlog: &[(String, usize, usize)],
    all_line_counts: &BTreeMap<String, usize>,
    soft_warn_lines: usize,
    open_easy: usize,
    open_medium: usize,
    open_hard: usize,
    dead_candidates_count: usize,
) -> ShopkeeperShiftPlan {
    let chosen_monolith: Option<(String, usize, usize)> = if !grandfathered_backlog.is_empty() {
        grandfathered_backlog
            .iter()
            .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
            .cloned()
    } else {
        let floor = soft_warn_lines.max(CLIPBOARD_ROOM_LINES);
        all_line_counts
            .iter()
            .filter(|(_, lines)| **lines > floor + SHOPKEEPER_PEEL_MIN_LINES)
            .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
            .map(|(path, lines)| (path.clone(), *lines, *lines))
    };

    let single_chunk_peel = chosen_monolith.map(|(target_file, current_lines, current_budget)| {
        let excess_over_400 = current_lines.saturating_sub(CLIPBOARD_ROOM_LINES);
        let peel_max = excess_over_400.clamp(SHOPKEEPER_PEEL_MIN_LINES, SHOPKEEPER_PEEL_MAX_LINES);
        let peel_min = SHOPKEEPER_PEEL_MIN_LINES.min(peel_max);
        let target_peel_mid = ((peel_min + peel_max) / 2).max(1);
        let projected_after = current_lines
            .saturating_sub(target_peel_mid)
            .max(CLIPBOARD_ROOM_LINES);
        let recommended_new_budget_ceiling = projected_after
            .saturating_add(15)
            .min(current_budget.saturating_sub(1).max(CLIPBOARD_ROOM_LINES));

        SingleChunkPeelAssignment {
            target_file,
            current_lines,
            current_budget_ceiling: current_budget,
            peel_lines_min: peel_min,
            peel_lines_max: peel_max,
            recommended_new_budget_ceiling,
        }
    });

    ShopkeeperShiftPlan {
        max_files_to_split_this_shift: SHOPKEEPER_MAX_FILES_PER_SHIFT,
        single_chunk_peel,
        total_monoliths_in_backlog: grandfathered_backlog.len(),
        easy_cards_available: open_easy,
        easy_cards_this_shift_cap: open_easy.min(SHOPKEEPER_MAX_EASY_CARDS_PER_SHIFT),
        dead_helpers_available: dead_candidates_count,
        dead_helpers_this_shift_cap: dead_candidates_count.min(SHOPKEEPER_MAX_TIDY_ITEMS_PER_SHIFT),
        parked_medium_cards_untouched: open_medium,
        parked_hard_cards_untouched: open_hard,
    }
}
