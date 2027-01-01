// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig` Stage Recommender, Machine Green Witness Minter, & 55-Minute Shift Pacer Cartridge (`<= 24 KiB`).

use crate::cruncher_and_scheduler::RigStageSummary;
use crate::shopkeeper_and_clipboard::{ClipboardWalkState, ShopkeeperShiftPlan};

pub const TIGHT_CEILING_PRE_PEEL_LINES: usize = 1650;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecommendedNextStage {
    pub slot: u8,
    pub badge: &'static str,
    pub headline: String,
    pub rationale: String,
}

fn file_belongs_to_crate_scope(file_rel: &str, crate_scope: &str) -> bool {
    let trimmed = crate_scope.trim().trim_end_matches('/');
    file_rel == trimmed
        || file_rel
            .strip_prefix(trimmed)
            .is_some_and(|rest| rest.starts_with('/'))
}

pub fn recommend_next_stage_v08(
    stage: &RigStageSummary,
    next_unhardened_crate: Option<&str>,
    hardened_progress: (usize, usize),
    clipboard_state: &ClipboardWalkState,
    shopkeeper_plan: Option<&ShopkeeperShiftPlan>,
) -> RecommendedNextStage {
    let (hard_done, hard_total) = hardened_progress;

    if clipboard_state.active
        && !matches!(
            stage,
            RigStageSummary::ActiveInterruptBite { .. }
                | RigStageSummary::DisciplineViolationRepair { .. }
                | RigStageSummary::MidtermDoorknobAlignment { .. }
                | RigStageSummary::AntiWebSpokeSplit { .. }
        )
    {
        let remaining_rooms = clipboard_state.remaining_active_rooms();
        return RecommendedNextStage {
            slot: 2,
            badge: "STAGE 2: PASS 1 READ-ONLY CLIPBOARD WALK (FINISH SCAN BEFORE PASS 2 FIXES)",
            headline: format!(
                "Advance Active Clipboard Walk (`{}`: {}/{} rooms, {} tickets filed — log only, defer fixes to Pass 2)",
                clipboard_state.scope_prefix,
                clipboard_state.cursor_index,
                clipboard_state.total_rooms_snapshot,
                clipboard_state.tickets_logged_this_walk
            ),
            rationale: format!(
                "Pass 1 read-only scan is active at room {}/{} ({remaining_rooms} room(s) remaining); inspect the next `<= {}`-room slice without `.rs` edits so Pass 1 logs every finding before Pass 2 drains the queue.",
                clipboard_state.cursor_index,
                clipboard_state.total_rooms_snapshot,
                clipboard_state.rooms_per_bite
            ),
        };
    }

    match stage {
        RigStageSummary::ActiveInterruptBite {
            update_id,
            bite_index,
        } => {
            return RecommendedNextStage {
                slot: 1,
                badge: "STAGE 1: ACTIVE INTERRUPT BITE",
                headline: format!(
                    "Complete Active Update `{update_id}` Starting at Bite #{bite_index}"
                ),
                rationale: format!(
                    "Preempted update `{update_id}` is parked on `interrupt_stack` at Bite #{bite_index}; finish remaining vertical bites before steady-state stages."
                ),
            };
        }
        RigStageSummary::DisciplineViolationRepair { violations } => {
            return RecommendedNextStage {
                slot: 1,
                badge: "STAGE 1: DISCIPLINE & UI CONTRACT REPAIR",
                headline: format!("Resolve All {violations} Discipline / UI Contract Violation(s)"),
                rationale: format!(
                    "{violations} discipline or static UI-contract violation(s) are active; repair red-line breaches before starting new crate work."
                ),
            };
        }
        RigStageSummary::MidtermDoorknobAlignment { pending_doorknobs } => {
            return RecommendedNextStage {
                slot: 1,
                badge: "STAGE 1: UI DOORKNOB WIRING",
                headline: format!("Wire All {pending_doorknobs} Pending UI Doorknob(s)"),
                rationale: format!(
                    "{pending_doorknobs} staged UI doorknob token(s) await production UI call sites; complete Midterm Scope-Radius wiring before steady-state audits."
                ),
            };
        }
        RigStageSummary::AntiWebSpokeSplit { violations } => {
            return RecommendedNextStage {
                slot: 1,
                badge: "STAGE 1: ANTI-WEB SPOKE SPLIT",
                headline: format!(
                    "Split All {violations} Over-Ceiling Hub / Sideways-Spoke Violation(s)"
                ),
                rationale: format!(
                    "{violations} module(s) breached hard line ceilings or sideways spoke-import rules; restore hub-and-spoke topology first."
                ),
            };
        }
        RigStageSummary::PatrolUnreadRooms { unread_rooms } => {
            return RecommendedNextStage {
                slot: 1,
                badge: "STAGE 1: 400-LINE ROOM PATROL",
                headline: format!("Patrol All {unread_rooms} Unread / Modified 400-Line Room(s)"),
                rationale: format!(
                    "{unread_rooms} modified or unpatrolled 400-line room(s) lack proof-of-reading anchors at HEAD; complete room patrol before sealing."
                ),
            };
        }
        RigStageSummary::DrainEasyBatch { count, batch_size } => {
            return RecommendedNextStage {
                slot: 1,
                badge: "STAGE 1: DRAIN EASY QUEUE",
                headline: format!("Drain Easy Queue ({count} open, batch_size={batch_size})"),
                rationale: format!(
                    "{count} `TIER_1` Easy ticket(s) are open on `docs/FLEET_BATON.json`; drain low-coupling guards first per Law 6 batch gradient."
                ),
            };
        }
        RigStageSummary::DrainMediumSlice { count, batch_size } => {
            return RecommendedNextStage {
                slot: 1,
                badge: "STAGE 1: DRAIN MEDIUM QUEUE",
                headline: format!("Drain Medium Queue ({count} open, slice={batch_size})"),
                rationale: format!(
                    "Easy queue is empty and {count} `TIER_2` Medium structural card(s) remain; resolve Medium slices before singleton Hard crunching."
                ),
            };
        }
        RigStageSummary::CrunchSingleHardCard {
            card_id,
            remaining_hard,
        } => {
            return RecommendedNextStage {
                slot: 1,
                badge: "STAGE 1: SINGLE-HARD CRUNCH",
                headline: format!(
                    "Crunch Single Hard Card `{card_id}` (`batch_size=1`, {remaining_hard} left)"
                ),
                rationale: format!(
                    "Easy and Medium queues are clear; isolate Hard card `{card_id}` at `batch_size=1` across Sub-steps A..D."
                ),
            };
        }
        RigStageSummary::SafeDeadCodeTidy { candidate_count } => {
            return RecommendedNextStage {
                slot: 1,
                badge: "STAGE 1: SAFE DEAD-CODE TIDY",
                headline: format!(
                    "Close All {candidate_count} Reachability-Proven Dead / Zombie Symbol(s)"
                ),
                rationale: format!(
                    "{candidate_count} unreviewed `D1/D2/D3` dead-code candidate(s) remain in `audit-tidy`; prune or classify before minting a clean seal."
                ),
            };
        }
        RigStageSummary::FinalWorkspaceVerificationAndSeal { dirty_reason } => {
            return RecommendedNextStage {
                slot: 1,
                badge: "STAGE 1: FULL COMPILE & CI SEAL REQUIRED",
                headline: "Complete Full Native Compile, Test & Scoreboard Seal".to_string(),
                rationale: format!(
                    "Workspace Merkle changed ({dirty_reason}); run `craft-rig verify-green` so the release receipt matches HEAD."
                ),
            };
        }
        RigStageSummary::ConvergedGreen => {}
    }

    if let Some(plan) = shopkeeper_plan
        && let Some(peel) = &plan.single_chunk_peel
    {
        let blocks_next_crate = next_unhardened_crate
            .is_none_or(|cr| file_belongs_to_crate_scope(&peel.target_file, cr));
        if peel.current_lines >= TIGHT_CEILING_PRE_PEEL_LINES && blocks_next_crate {
            let ceiling_display = peel.current_budget_ceiling.max(1800);
            return RecommendedNextStage {
                slot: 3,
                badge: "STAGE 3: ROTATING SHOPKEEPER SPOKE PEEL",
                headline: format!(
                    "Peel `{}..={}L` Leaf Spoke From `{}` ({}L -> <= {}L; {} >1200L left)",
                    peel.peel_lines_min,
                    peel.peel_lines_max,
                    peel.target_file,
                    peel.current_lines,
                    peel.recommended_new_budget_ceiling,
                    plan.total_monoliths_in_backlog
                ),
                rationale: format!(
                    "`{}` is at {}L (tight against the {}L ceiling); peel one cohesive leaf spoke first and chain `next-bite` across the 1-hour shift.",
                    peel.target_file, peel.current_lines, ceiling_display
                ),
            };
        }
    }

    if let Some(cr) = next_unhardened_crate {
        let next_done = (hard_done + 1).min(hard_total.max(hard_done + 1));
        return RecommendedNextStage {
            slot: 4,
            badge: "STAGE 4: DEEP SINGLE-CRATE HARDENING",
            headline: format!(
                "Run Deep Room-by-Room Edge-Case Hardening on `{cr}` ({hard_done}/{hard_total} -> {next_done}/{hard_total})"
            ),
            rationale: format!(
                "Workspace is sealed green at HEAD with comfortable file-ceiling headroom; harden `{cr}` next to advance the crate ledger from {hard_done}/{hard_total} to {next_done}/{hard_total}."
            ),
        };
    }

    if let Some(plan) = shopkeeper_plan
        && let Some(peel) = &plan.single_chunk_peel
    {
        return RecommendedNextStage {
            slot: 3,
            badge: "STAGE 3: CONTINUOUS 1-HOUR MONOLITH BURN-DOWN",
            headline: format!(
                "Continuous 1-Hour Peel Starting on `{}` ({}L -> <= {}L; {} >1200L remaining)",
                peel.target_file,
                peel.current_lines,
                peel.recommended_new_budget_ceiling,
                plan.total_monoliths_in_backlog
            ),
            rationale: format!(
                "All {hard_done}/{hard_total} crates are hardened at HEAD; burn down the remaining {} `>1,200L` file(s) continuously across 1-hour shifts starting with `{}` (`{}L`).",
                plan.total_monoliths_in_backlog, peel.target_file, peel.current_lines
            ),
        };
    }

    if clipboard_state.has_completed_full_pass() {
        let walked = clipboard_state
            .completed_room_keys
            .len()
            .max(clipboard_state.cursor_index);
        return RecommendedNextStage {
            slot: 0,
            badge: "STAGE 0: FULL SYSTEM SCAN GREEN — STOP AUTOMATED PATROL",
            headline: format!(
                "Full System Scan Sealed Green ({walked}/{} Rooms Walked, {hard_done}/{hard_total} Crates Hardened, 0 Open Tickets) — STOP Automated Patrol",
                clipboard_state.total_rooms_snapshot
            ),
            rationale: format!(
                "Pass 1 walked all {walked}/{} 400-line rooms, Pass 2 cleared every logged ticket to 0, and the native compile/test seal is green at HEAD; halt automated scanning to prevent AI drift and hand off for human G4 sign-off.",
                clipboard_state.total_rooms_snapshot
            ),
        };
    }

    RecommendedNextStage {
        slot: 2,
        badge: "STAGE 2: ON-DEMAND CLIPBOARD WALK",
        headline: format!(
            "All {hard_done}/{hard_total} Crates Hardened & 0 Oversized Files — Run Fresh 8-Room Clipboard Walk (or `[6]` New R&D)"
        ),
        rationale: format!(
            "All {hard_done}/{hard_total} target crates are hardened and sealed green at HEAD with zero open tickets and zero >1,200L files; run a fresh 8-room clipboard audit or `[6]` new R&D feature."
        ),
    }
}

#[derive(Clone, Debug)]
pub struct GreenWitnessInputs<'a> {
    pub tree_merkle_sha256: &'a str,
    pub live_oracle_sha256: &'a str,
    pub locked_oracle_sha256: &'a str,
    pub discipline_violations: usize,
    pub missing_enforced_doorknobs: usize,
    pub dead_shim_files: usize,
    pub hard_topology_violations: usize,
    pub open_defect_cards: usize,
    pub unread_rooms: usize,
}

pub fn mint_machine_green_witness(inp: &GreenWitnessInputs<'_>) -> Result<String, String> {
    mint_machine_green_witness_v06(inp, 0)
}

pub fn mint_machine_green_witness_v06(
    inp: &GreenWitnessInputs<'_>,
    ui_contract_violations: usize,
) -> Result<String, String> {
    if inp.live_oracle_sha256 != inp.locked_oracle_sha256 {
        return Err(format!(
            "ORACLE_TAMPER_REJECTED: live oracle {} != locked {}",
            inp.live_oracle_sha256, inp.locked_oracle_sha256
        ));
    }
    if inp.discipline_violations > 0 {
        return Err(format!(
            "USER_DISCIPLINE_VIOLATION: {} user discipline predicate(s) failed",
            inp.discipline_violations
        ));
    }
    if ui_contract_violations > 0 {
        return Err(format!(
            "UI_CONTRACT_VIOLATION: {ui_contract_violations} desktop/Tauri cross-crate or test-harness contract violation(s) failed"
        ));
    }
    if inp.missing_enforced_doorknobs > 0 {
        return Err(format!(
            "UNWIRED_DOORKNOBS_REJECTED: {} enforced UI token(s) missing",
            inp.missing_enforced_doorknobs
        ));
    }
    if inp.dead_shim_files > 0 {
        return Err(format!(
            "DEAD_CODE_SHIM_REJECTED: {} UI file(s) carry #[allow(dead_code)]",
            inp.dead_shim_files
        ));
    }
    if inp.hard_topology_violations > 0 {
        return Err(format!(
            "CHARLOTTES_WEB_VIOLATION: {} file(s) exceeded spoke ceiling or sideways import law",
            inp.hard_topology_violations
        ));
    }
    if inp.open_defect_cards > 0 || inp.unread_rooms > 0 {
        return Err(format!(
            "UNCONVERGED_QUEUE: open_cards={}, unread_rooms={}",
            inp.open_defect_cards, inp.unread_rooms
        ));
    }
    Ok(format!(
        "CRAFT_RIG_CONVERGED_GREEN::tree={}::oracle={}",
        &inp.tree_merkle_sha256[..24.min(inp.tree_merkle_sha256.len())],
        &inp.live_oracle_sha256[..16.min(inp.live_oracle_sha256.len())]
    ))
}

pub const DEFAULT_MARATHON_TARGET_SECS: u64 = 45 * 60;
pub const SINGLE_STAGE_SANDBOX_TARGET_SECS: u64 = 55 * 60;
pub const FINAL_SEAL_RESERVE_SECS: u64 = 8 * 60;
pub const MIN_AUTO_CHAIN_FREE_RAM_MIB: f64 = 1800.0;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MarathonDirective {
    AutoChainNextSlot1InSameTurn {
        elapsed_secs: u64,
        target_secs: u64,
        remaining_secs: u64,
    },
    YieldCleanCheckpointTargetReached {
        elapsed_secs: u64,
        target_secs: u64,
    },
    YieldLowRamSafetyFloor {
        free_ram_mib_rounded: usize,
    },
    YieldConvergedGreen {
        elapsed_secs: u64,
    },
}

/// Preserved `v0.2..v0.8` 4-argument pacing evaluator for backward unit-test compatibility.
pub fn evaluate_marathon_pacing(
    elapsed_secs: u64,
    target_secs: u64,
    free_ram_mib: f64,
    stage: &RigStageSummary,
) -> MarathonDirective {
    evaluate_marathon_pacing_v09(elapsed_secs, target_secs, free_ram_mib, stage, 0)
}

/// `v0.9` Continuous 1-Hour Pacer: keeps chaining backlog phases (`> 1,200L` peels, twin syncs,
/// unhardened crate tests) even after a primary stage seals `ConvergedGreen`, stopping ONLY when
/// `remaining_backlog_debt == 0`, `free_ram_mib < 1800 MiB`, or `elapsed + 8m >= target_secs`.
pub fn evaluate_marathon_pacing_v09(
    elapsed_secs: u64,
    target_secs: u64,
    free_ram_mib: f64,
    stage: &RigStageSummary,
    remaining_backlog_debt: usize,
) -> MarathonDirective {
    if free_ram_mib < MIN_AUTO_CHAIN_FREE_RAM_MIB {
        return MarathonDirective::YieldLowRamSafetyFloor {
            free_ram_mib_rounded: free_ram_mib.max(0.0) as usize,
        };
    }
    if elapsed_secs >= target_secs {
        return MarathonDirective::YieldCleanCheckpointTargetReached {
            elapsed_secs,
            target_secs,
        };
    }
    if *stage == RigStageSummary::ConvergedGreen {
        let crunch_cutoff = target_secs.saturating_sub(FINAL_SEAL_RESERVE_SECS);
        if remaining_backlog_debt > 0 && elapsed_secs < crunch_cutoff {
            return MarathonDirective::AutoChainNextSlot1InSameTurn {
                elapsed_secs,
                target_secs,
                remaining_secs: target_secs - elapsed_secs,
            };
        }
        return MarathonDirective::YieldConvergedGreen { elapsed_secs };
    }
    MarathonDirective::AutoChainNextSlot1InSameTurn {
        elapsed_secs,
        target_secs,
        remaining_secs: target_secs - elapsed_secs,
    }
}
