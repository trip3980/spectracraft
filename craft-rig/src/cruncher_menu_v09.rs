// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig` 6-Slot Continuous 1-Hour (`< 4 GiB` RAM) Machine Menu & Scout Prompt Cartridge (`<= 24 KiB`).

use crate::cruncher_and_scheduler::{CapabilityRung, PromptMenuEntry, RigStageSummary};
use crate::shopkeeper_and_clipboard::{ClipboardWalkState, ShopkeeperShiftPlan};
use std::collections::BTreeMap;

/// `v0.9` 6-Slot Continuous 1-Hour (`< 4 GiB` RAM) Machine Menu prepending live Master Completion
/// Progress onto every prompt and instructing workers to keep chaining backlog bites until the
/// 55-minute clock target or 100.0% zero-debt convergence is reached.
#[allow(clippy::too_many_arguments)]
pub fn build_prompt_menu_v09(
    stage: &RigStageSummary,
    dead_count: usize,
    split_backlog_count: usize,
    next_monolith_hint: Option<&str>,
    next_unhardened_crate: Option<&str>,
    hardened_progress: (usize, usize),
    clipboard_state: &ClipboardWalkState,
    shopkeeper_plan: Option<&ShopkeeperShiftPlan>,
    progress_header: Option<&str>,
    tracked_budgets: Option<&BTreeMap<String, usize>>,
    soft_warn_lines: usize,
) -> [PromptMenuEntry; 6] {
    let pfx = progress_header.map(|h| format!("{h} ")).unwrap_or_default();

    let continuous_hour_tail = "LAWS 22-24 PRE-COMPACTION SINGLE-BUNDLE & HYGIENE PROTOCOL (`< 4 GiB` RAM): Run Cargo with `CARGO_BUILD_JOBS=1`, check `craft-rig continuity` first, keep disk-backed `/var/tmp` `cargo/git/db` intact (shielded for multi-lockfile `git+` builds), NEVER shave comments (executable-code ceiling is `1,200L` + `+120L` repair cushion = `1,320L`), and obey `PURE_NATIVE_RUST_EGUI_NO_BROWSER_VERIFICATION` (NEVER launch headless Chromium or Playwright on static `CLOUD_BUILD_SCOREBOARD.html`). Finish ONE self-contained Causal-Thread Bundle (`<= 4` files) or Scan Leg in `~16..22` minutes BEFORE `~25m` context compaction, record `craft-rig leg-checkpoint --summary '<completed_and_next>'` (consult `craft-rig next-bite` strictly for lightweight outer-rim chores while `EffectiveAvail >= 2200 MiB`), and seal via `craft-rig fmt-workspace`, `craft-rig reseal-hashes`, `craft-rig verify-green` (re-run on exit `75` until exit `0`), and `craft-rig session-report`!";

    let monolith_target = match next_monolith_hint {
        Some(m) => format!(" (starting with `{m}`)"),
        None => String::new(),
    };
    let budget_guidance = match (shopkeeper_plan.and_then(|p| p.single_chunk_peel.as_ref()), tracked_budgets) {
        (Some(peel), Some(bmap)) => {
            let tracked = bmap.contains_key(&peel.target_file);
            peel.budget_ratchet_guidance(tracked, soft_warn_lines)
        }
        (Some(peel), None) => peel.budget_ratchet_guidance(false, soft_warn_lines),
        (None, _) => "Run `craft-rig ratchet-budget --file <PATH>` after each cohesive leaf-spoke extraction.".to_string(),
    };

    let one_aisle_peel_prompt = format!(
        "{pfx}SHIFT OBJECTIVE (CONTINUOUS MONOLITH LEAF-SPOKE BURN-DOWN): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` and `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- shopkeeper-plan` ({}), read `AGENTS.md` and `craft-rig/DOCTRINE.md`, and peel cohesive `200..400`-line leaf spokes one file at a time{monolith_target} with zero sideways spoke imports and zero behavior change. {budget_guidance} {continuous_hour_tail}",
        CapabilityRung::Rung2Mason.cli_flag()
    );

    let full_seal_prompt = format!(
        "{pfx}SHIFT OBJECTIVE (MANIFEST-SLICED NATIVE RUST + EGUI 0.36 VERIFICATION SEAL LEG): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` and `craft-rig continuity`, read `AGENTS.md` and `craft-rig/DOCTRINE.md` ({}), and run `craft-rig fmt-workspace --check` + `craft-rig verify-green` (re-running `verify-green` on exit code `75` `210s` slices until exit code `0` prints `CRAFT_RIG_CONVERGED_GREEN`). Fix any compiler, Clippy, `egui_kittest`, UI contract, or oracle failure, record handoff state via `craft-rig leg-checkpoint`, run `craft-rig session-report`, and chain `craft-rig next-bite` only if memory and context remain fresh!",
        CapabilityRung::Rung4Sealer.cli_flag()
    );

    let (hard_done, hard_total) = hardened_progress;
    let crate_label = next_unhardened_crate.unwrap_or("next-unhardened-crate");
    let crate_root_rel = crate_label
        .split_once("/src/")
        .map_or(crate_label, |(p, _)| p);
    let crate_slug =
        crate::adversarial_smoke_and_odometer::resolve_crate_name_for_path(crate_label);
    let hardening_headline = match next_unhardened_crate {
        Some(cr) => format!(
            "Single-File Deep Logic Falsification & Hardening on `{cr}` ({hard_done}/{hard_total} crates, Law-23 Four-Vector Proof)"
        ),
        None => format!(
            "Single-File Deep Logic Falsification Leg (`craft-rig next-deep-audit`, 3..5 Risk-Ranked Prod Modules/Leg, {hard_done}/{hard_total} crates)"
        ),
    };
    let hardening_prompt = format!(
        "{pfx}SHIFT OBJECTIVE (LAWS 23-24 SINGLE CAUSAL-THREAD BUNDLE DEEP LOGIC FALSIFICATION ON `{crate_label}`): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` and `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- next-deep-audit` ({}). Audit and repair **ONLY the 1 printed Causal-Thread Bundle** (`1` primary file + auto-detected signature twins + top callers, `<= 4` files total, syncing any attached twin in lockstep and finishing in `~16..22m` BEFORE context compaction!): (1) enumerate ALL sibling entry points / enum variants for clickwrap, auth, and `session_epoch` symmetry; (2) trace lookahead delay startup, multi-segment rollover carry, and `finalize`/`Drop` tail draining; (3) verify encode/decode scaling symmetry, peak headroom preservation, and hardware/panel refresh ceilings; (4) fix uncovered defects with real `#[test]` proofs WITHOUT shaving doc comments, stamp `craft-rig record-deep-audit --file <PATH> --symmetry '...' --tail-drain '...' --bounds '...' --proof <TEST_FN_OR_TICKET>`, run `craft-rig salt-mine --crate {crate_slug}` (or `craft-rig three-ring` for Peel-on-Repair of stranded pure kernels; skip thin `<=10L` UI repaint wires and NEVER chop files to 400L!), and when `{crate_root_rel}` completes run `cargo run --manifest-path craft-rig/Cargo.toml -- record-crate-hardened --crate {crate_root_rel}` (report dry odometer counts only — NEVER claim the project is finished while pending modules or blind spots remain!). {continuous_hour_tail}",
        CapabilityRung::Rung4Sealer.cli_flag()
    );

    let slot_1 = match stage {
        RigStageSummary::ActiveInterruptBite {
            update_id,
            bite_index,
        } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: ACTIVE INTERRUPT BITE",
            headline: format!(
                "Complete Active Update `{update_id}` Starting at Bite #{bite_index}"
            ),
            copy_paste_prompt: format!(
                "{pfx}SHIFT OBJECTIVE (ACTIVE UPDATE `{update_id}`): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}) and complete remaining bites of `{update_id}` starting at Bite #{bite_index}. {continuous_hour_tail}",
                CapabilityRung::Rung3Integrator.cli_flag()
            ),
        },
        RigStageSummary::DisciplineViolationRepair { violations } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: DISCIPLINE & UI CONTRACT REPAIR",
            headline: format!("Resolve All {violations} Discipline / UI Contract Violation(s)"),
            copy_paste_prompt: format!(
                "{pfx}SHIFT OBJECTIVE (DISCIPLINE & UI CONTRACT REPAIR): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}), run `craft-rig audit-discipline` and `craft-rig audit-ui-contracts`, and eliminate all {violations} violation(s). {continuous_hour_tail}",
                CapabilityRung::Rung2Mason.cli_flag()
            ),
        },
        RigStageSummary::MidtermDoorknobAlignment { pending_doorknobs } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: UI DOORKNOB WIRING",
            headline: format!(
                "Wire All {pending_doorknobs} Pending UI Doorknob(s) & Verify UI Contracts"
            ),
            copy_paste_prompt: format!(
                "{pfx}SHIFT OBJECTIVE (UI DOORKNOB WIRING): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}), wire all {pending_doorknobs} staged UI doorknob(s) in `craft-rig.json`, verify `craft-rig audit-ui-contracts`, and move those tokens into `enforced_doorknobs`. {continuous_hour_tail}",
                CapabilityRung::Rung3Integrator.cli_flag()
            ),
        },
        RigStageSummary::AntiWebSpokeSplit { violations } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: ANTI-WEB SPOKE SPLIT",
            headline: format!(
                "Split All {violations} Over-Ceiling Hub / Sideways-Spoke Violation(s)"
            ),
            copy_paste_prompt: format!(
                "{pfx}SHIFT OBJECTIVE (ANTI-WEB SPOKE SPLIT): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}) and split all {violations} over-ceiling or sideways-coupled spoke module(s) with zero behavior change. {continuous_hour_tail}",
                CapabilityRung::Rung3Integrator.cli_flag()
            ),
        },
        RigStageSummary::PatrolUnreadRooms { unread_rooms } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: 400-LINE ROOM PATROL",
            headline: format!("Patrol All {unread_rooms} Unread / Modified 400-Line Room(s)"),
            copy_paste_prompt: format!(
                "{pfx}SHIFT OBJECTIVE (400-LINE ROOM PATROL): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}) and complete 400-line proof-of-reading patrol across all {unread_rooms} unread room(s), logging only concrete >=12-char `breaking_input` cards. {continuous_hour_tail}",
                CapabilityRung::Rung1Scout.cli_flag()
            ),
        },
        RigStageSummary::DrainEasyBatch { count, batch_size } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: DRAIN EASY QUEUE",
            headline: format!("Drain Easy Queue ({count} open, optimal batch_size={batch_size})"),
            copy_paste_prompt: format!(
                "{pfx}SHIFT OBJECTIVE (DRAIN EASY QUEUE): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}) and fix Easy (`TIER_1`) cards in RAM-safe batches of {batch_size} ({count} open) without weakening locked oracle assertions. {continuous_hour_tail}",
                CapabilityRung::Rung2Mason.cli_flag()
            ),
        },
        RigStageSummary::DrainMediumSlice { count, batch_size } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: DRAIN MEDIUM QUEUE",
            headline: format!("Drain Medium Queue ({count} open, optimal slice={batch_size})"),
            copy_paste_prompt: format!(
                "{pfx}SHIFT OBJECTIVE (DRAIN MEDIUM QUEUE): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}) and resolve Medium (`TIER_2`) structural cards in slices of {batch_size} ({count} open). {continuous_hour_tail}",
                CapabilityRung::Rung3Integrator.cli_flag()
            ),
        },
        RigStageSummary::CrunchSingleHardCard {
            card_id,
            remaining_hard,
        } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: SINGLE-HARD CRUNCH",
            headline: format!(
                "Crunch Single Hard Card `{card_id}` (`batch_size=1`, {remaining_hard} Hard left)"
            ),
            copy_paste_prompt: format!(
                "{pfx}SHIFT OBJECTIVE (SINGLE-HARD CRUNCH): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}) and solve Hard card `{card_id}` (`batch_size=1`) via Sub-steps A..D bookmarks. {continuous_hour_tail}",
                CapabilityRung::Rung4Sealer.cli_flag()
            ),
        },
        RigStageSummary::SafeDeadCodeTidy { candidate_count } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: SAFE DEAD-CODE TIDY",
            headline: format!(
                "Close All {candidate_count} Reachability-Proven Dead or Zombie Symbol(s)"
            ),
            copy_paste_prompt: format!(
                "{pfx}SHIFT OBJECTIVE (SAFE DEAD-CODE TIDY): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}), run `craft-rig audit-tidy`, and demote/prune all {candidate_count} unreviewed `D1/D2/D3` symbol(s) while preserving SDK/FFI/UI roots. {continuous_hour_tail}",
                CapabilityRung::Rung2Mason.cli_flag()
            ),
        },
        RigStageSummary::FinalWorkspaceVerificationAndSeal { dirty_reason } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: FULL COMPILE & CI SEAL REQUIRED",
            headline: format!(
                "Resume Time-Sliced Compile & Scoreboard Seal Receipt ({dirty_reason})"
            ),
            copy_paste_prompt: full_seal_prompt.clone(),
        },
        RigStageSummary::ConvergedGreen => {
            if split_backlog_count > 0 {
                PromptMenuEntry {
                    slot: 1,
                    badge: "STAGE 1: CONTINUOUS MONOLITH & BACKLOG CRUNCH",
                    headline: format!(
                        "Continuous 1-Hour Burn-Down Across {split_backlog_count} Oversized >1200L File(s){monolith_target}"
                    ),
                    copy_paste_prompt: one_aisle_peel_prompt,
                }
            } else if next_unhardened_crate.is_none() && clipboard_state.has_completed_full_pass() {
                let walked = clipboard_state
                    .completed_room_keys
                    .len()
                    .max(clipboard_state.cursor_index);
                PromptMenuEntry {
                    slot: 1,
                    badge: "STAGE 0: FULL SYSTEM SCAN GREEN — STOP AUTOMATED PATROL",
                    headline: format!(
                        "Full System Scan Sealed Green ({walked}/{} Rooms Walked, 0 Open Tickets) — STOP Automated Patrol (Ready for Human G4 Sign-Off)",
                        clipboard_state.total_rooms_snapshot
                    ),
                    copy_paste_prompt: format!(
                        "{pfx}FULL_SYSTEM_SCAN_CONVERGED_GREEN_HALT_AUTOMATED_PATROL: Pass 1 inspected all {walked}/{} 400-line rooms, Pass 2 resolved every logged ticket down to 0, and the native compile/test seal is green at HEAD. STOP automated AI patrol now — do NOT launch another Clipboard Walk or invent cosmetic rewrites; present `craft-rig/SESSION_REPORT.md` for human G4 studio and audio verification.",
                        clipboard_state.total_rooms_snapshot
                    ),
                }
            } else {
                PromptMenuEntry {
                    slot: 1,
                    badge: "STAGE 1: FULL VERIFICATION & RELEASE SEAL",
                    headline:
                        "Re-Verify Workspace (Full Native Rust + egui 0.36 Gates) & Mint `CONVERGED_GREEN`"
                            .to_string(),
                    copy_paste_prompt: full_seal_prompt.clone(),
                }
            }
        }
    };

    let (clipboard_cmd_step, clipboard_headline) = if clipboard_state.active {
        (
            "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- clipboard-next",
            format!(
                "Resume Pass 1 Read-Only Clipboard Walk (`{}`: {}/{} 400L rooms walked, {} tickets filed — finish scan before Pass 2 fixes)",
                clipboard_state.scope_prefix,
                clipboard_state.cursor_index,
                clipboard_state.total_rooms_snapshot,
                clipboard_state.tickets_logged_this_walk
            ),
        )
    } else if clipboard_state.has_completed_full_pass() {
        let walked = clipboard_state
            .completed_room_keys
            .len()
            .max(clipboard_state.cursor_index);
        (
            "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- start-clipboard-walk --rooms-per-bite 8",
            format!(
                "Full Pass Already Completed ({walked}/{} 400L rooms walked) — Manual Re-Audit Only (Do NOT Auto-Loop When Green)",
                clipboard_state.total_rooms_snapshot
            ),
        )
    } else {
        (
            "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- start-clipboard-walk --rooms-per-bite 8",
            format!(
                "Start Fresh On-Demand Clipboard Walk Across Workspace (8 x 400L rooms/bite, starting with `{crate_label}` or ALL)"
            ),
        )
    };

    let slot_2_clipboard = PromptMenuEntry {
        slot: 2,
        badge: "STAGE 2: ON-DEMAND CLIPBOARD WALK (MODEL-AGNOSTIC TICKET SCOUT)",
        headline: clipboard_headline,
        copy_paste_prompt: format!(
            "[READ-ONLY SCOUT RECALL MODE — COMPLETION SCORE HIDDEN TO PREVENT BUG SUPPRESSION; LAW-22 BREATHING-ROOM SCAN LEG (`<= 560 KiB` / `6..7` BITES PER LEG)] SHIFT OBJECTIVE (ZERO-AMNESIA BREATHING-ROOM SURFACE SCAN LEG): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, `craft-rig continuity`, and `{clipboard_cmd_step}` ({}). Acknowledge the printed `FULL SCANS DONE` count and `Files 1..K of Total` status, inspect each printed bite of `<= 8` 400-line rooms via `view_file`, and file concrete >=12-char `breaking_input` tickets into `docs/FLEET_BATON.json` (`TIER_1` / `TIER_2` / `TIER_3`) WITHOUT editing `.rs` source files or jumping into Pass-2 repairs mid-scan! Advance via `craft-rig clipboard-next --advance 8 --tickets-added <COUNT>` through ONE comfortable `<= 560 KiB` Scan Leg (`~45..56` rooms, `~18..22` min), then checkpoint `craft-rig/state/CONTINUITY_BATON.json` via `craft-rig leg-checkpoint` and `craft-rig session-report`!",
            CapabilityRung::Rung1Scout.cli_flag()
        ),
    };

    let shopkeeper_summary = shopkeeper_plan
        .map(ShopkeeperShiftPlan::short_scoreboard_summary)
        .unwrap_or_else(|| {
            format!(
                "1..3 spoke peels/hour (200..400L each) | {split_backlog_count} >1200L file(s) | {dead_count} dead"
            )
        });

    let slot_3_shopkeeper = PromptMenuEntry {
        slot: 3,
        badge: "STAGE 3: SHOPKEEPER UPKEEP (ROTATING MULTI-SPOKE 1-HOUR SHIFT)",
        headline: format!("Continuous 1-Hour Shopkeeper Shift ({shopkeeper_summary})"),
        copy_paste_prompt: format!(
            "{pfx}SHIFT OBJECTIVE (CONTINUOUS 1-HOUR SHOPKEEPER UPKEEP): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` and `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- shopkeeper-plan` ({}): (1) peel cohesive `200..400`-line leaf spokes one file at a time (never shattering a file into many pieces at once, zero behavior change!) starting with the target printed by `shopkeeper-plan` — {budget_guidance}; (2) fix up to `3` localized `TIER_1` (Easy) tickets per bite while leaving `TIER_2`/`TIER_3` parked; (3) sweep up to `5` `audit-tidy` dead helpers. {continuous_hour_tail}",
            CapabilityRung::Rung2Mason.cli_flag()
        ),
    };

    [
        slot_1,
        slot_2_clipboard,
        slot_3_shopkeeper,
        PromptMenuEntry {
            slot: 4,
            badge: "STAGE 4: DEEP SINGLE-CRATE HARDENING",
            headline: hardening_headline,
            copy_paste_prompt: hardening_prompt,
        },
        PromptMenuEntry {
            slot: 5,
            badge: "STAGE 5: FULL WORKSPACE VERIFICATION & SCOREBOARD SEAL",
            headline: "Run Full Native Rust + egui 0.36 Compile, Test & Scoreboard Seal"
                .to_string(),
            copy_paste_prompt: full_seal_prompt,
        },
        PromptMenuEntry {
            slot: 6,
            badge: "STAGE 6: NEW R&D FEATURE OR DISCIPLINE RULE",
            headline:
                "Bookmark Schedule & Complete One New R&D Feature End-to-End + Chain Next Bite"
                    .to_string(),
            copy_paste_prompt: format!(
                "{pfx}SHIFT OBJECTIVE (NEW R&D FEATURE BREATHING-ROOM LEG): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` and `craft-rig continuity`, implement, wire UI doorknobs, and test the requested R&D feature end-to-end: [DESCRIBE IDEA OR DISCIPLINE RULE]. Once verified, checkpoint `CONTINUITY_BATON.json` via `craft-rig leg-checkpoint` and chain `craft-rig next-bite` only while memory and context remain fresh! {continuous_hour_tail}"
            ),
        },
    ]
}

pub fn build_cross_vendor_scout_prompt(crate_label: &str) -> PromptMenuEntry {
    PromptMenuEntry {
        slot: 2,
        badge: "CROSS-VENDOR FULL-CRATE AUDIT",
        headline: format!("Read-Only Room-by-Room Clipboard Audit on `{crate_label}`"),
        copy_paste_prompt: format!(
            "SHIFT OBJECTIVE (READ-ONLY CLIPBOARD AUDIT ON `{crate_label}`): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- start-clipboard-walk --scope {crate_label} --rooms-per-bite 8` ({}) and log concrete >=12-char `breaking_input` defect cards into `docs/FLEET_BATON.json` without editing `.rs` source files.",
            CapabilityRung::Rung1Scout.cli_flag()
        ),
    }
}
