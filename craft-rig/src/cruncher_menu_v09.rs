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

    let continuous_hour_tail = "CONTINUOUS 1-HOUR (< 4 GiB RAM) MACHINE PROTOCOL: Run Cargo with `CARGO_BUILD_JOBS=1` to stay strictly under 4 GiB RAM. Do NOT quit early at 25-30 minutes after finishing a single task! After completing the primary objective below, run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- next-bite` to check elapsed clock time and remaining debt; while `elapsed < 47m` (reserving ~8m before the 55m-60m target for final verification), `EffectiveAvail >= 1800 MiB`, and `remaining_debt > 0`, keep chaining consecutive RAM-safe backlog bites (`twin-drift sync`, `>1200L leaf-spoke peel + ratchet-budget`, `open FLEET_BATON ticket`, or `record-crate-hardened`). Only when `elapsed >= 47m`, `EffectiveAvail < 1800 MiB`, or `remaining_debt == 0`, run `craft-rig fmt-workspace`, `craft-rig reseal-hashes`, `craft-rig verify-green` (NOTE: exit code `75` means `PARTIAL_SLICE_CHECKPOINTED`—re-run `verify-green` immediately until exit code `0` prints `CRAFT_RIG_CONVERGED_GREEN`; NEVER claim green on exit `75` or `PARTIAL_SANDBOX_SEAL`!), and `craft-rig session-report`, then present the end-of-hour progress report!";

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
        "{pfx}SHIFT OBJECTIVE (FULL NATIVE RUST + EGUI 0.36 VERIFICATION & HOURLY REPORT SEAL): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md` and `craft-rig/DOCTRINE.md` ({}), run `craft-rig fmt-workspace --check` and `craft-rig verify-green` (re-running `verify-green` immediately whenever exit code `75` checkpoints at `210s` until exit code `0` prints `CRAFT_RIG_CONVERGED_GREEN`). Fix any compiler, Clippy, `egui_kittest`, UI contract, or oracle failure, run `craft-rig session-report`, and if time remains under 47m chain `craft-rig next-bite`!",
        CapabilityRung::Rung4Sealer.cli_flag()
    );

    let (hard_done, hard_total) = hardened_progress;
    let crate_label = next_unhardened_crate.unwrap_or("next-unhardened-crate");
    let hardening_headline = match next_unhardened_crate {
        Some(cr) => format!(
            "Deep Crate Edge-Case Hardening on `{cr}` ({hard_done}/{hard_total} crates hardened at HEAD, {dead_count} dead, {split_backlog_count} >1200L files)"
        ),
        None => format!(
            "Deep Single-Crate Audit & Edge-Case Hardening ({hard_done}/{hard_total} crates hardened, {dead_count} dead)"
        ),
    };
    let hardening_prompt = format!(
        "{pfx}SHIFT OBJECTIVE (VERIFIED CRATE EDGE-CASE HARDENING ON `{crate_label}`): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md` and `craft-rig/DOCTRINE.md` ({}), inspect `{crate_label}` for NaN/Inf/subnormal/8k-384k/zero-len/overflow defects, write concrete `>=12-char` regression tests, apply minimal panic-free fixes, and run `cargo run --manifest-path craft-rig/Cargo.toml -- record-crate-hardened --crate {crate_label}` (which executes real `cargo test` verification before stamping the ledger!). {continuous_hour_tail}",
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
            "[READ-ONLY SCOUT RECALL MODE — COMPLETION SCORE HIDDEN TO PREVENT BUG SUPPRESSION: inspect every line thoroughly and file all genuine >=12-char breaking_input defects!] SHIFT OBJECTIVE (MODEL-AGNOSTIC ON-DEMAND CLIPBOARD WALK): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` and `{clipboard_cmd_step}` ({}), inspect the printed `<= 8` 400-line rooms (`<= 3,200` lines) line-by-line via `view_file` regardless of prior room hashes, and file concrete >=12-char `breaking_input` tickets into `docs/FLEET_BATON.json` classified cleanly as `TIER_1` (Easy), `TIER_2` (Medium), or `TIER_3` (Hard) WITHOUT editing `.rs` source files or jumping into Pass 2 ticket repairs mid-walk! Finish 100% of Pass 1 rooms first via `craft-rig clipboard-next --advance 8 --tickets-added <COUNT>` while `elapsed < 50m` so Pass 2 drains the complete logged list cleanly, and run `craft-rig session-report` at shift end!",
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
                "{pfx}SHIFT OBJECTIVE (NEW R&D FEATURE + REMAINING-HOUR BACKLOG CRUNCH): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, implement, wire UI doorknobs, and test the requested R&D feature end-to-end: [DESCRIBE IDEA OR DISCIPLINE RULE]. If the feature finishes before minute 47, DO NOT STOP—chain `craft-rig next-bite` for the remainder of the 1-hour (< 4 GiB RAM) shift before sealing `verify-green` and `session-report`! {continuous_hour_tail}"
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
