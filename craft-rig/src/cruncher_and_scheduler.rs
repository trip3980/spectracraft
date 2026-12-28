#![forbid(unsafe_code)]
//! Optimal Tier Batch-Size Optimizer (`Easy -> Medium -> Single-Hard`), 4-Substep Hard-Card Cruncher
//! with `compile_in_flight.lock` OOM Auto-Down-Shifting (`G0..G3`), Persistent `tried_and_falsified`
//! Hypothesis Exclusion, `FinalWorkspaceVerificationAndSeal` Gatekeeper, and Permanent 6-Slot
//! Model-Agnostic Prompt Menu (`v0.8`).

use crate::sha256::sha256_hex;
use crate::shopkeeper_and_clipboard::{ClipboardWalkState, ShopkeeperShiftPlan};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CapabilityRung {
    Rung1Scout,
    Rung2Mason,
    Rung3Integrator,
    Rung4Sealer,
}

impl CapabilityRung {
    pub const fn cli_flag(self) -> &'static str {
        match self {
            Self::Rung1Scout => "--rung scout",
            Self::Rung2Mason => "--rung mason",
            Self::Rung3Integrator => "--rung integrator",
            Self::Rung4Sealer => "--rung sealer",
        }
    }
}

pub fn expected_cost_per_cleared_card(
    b: usize,
    s_pass: f64,
    c_fixed: f64,
    c_edit: f64,
    gamma_coupling: f64,
) -> f64 {
    let bf = b as f64;
    let p_all_pass = s_pass.powi(b as i32);
    let pair_penalty = gamma_coupling * bf * (bf - 1.0) * 0.5;
    let bisect_penalty = if b <= 1 {
        (1.0 - p_all_pass) * c_fixed
    } else {
        (1.0 - p_all_pass) * c_fixed * (1.0 + bf.log2())
    };
    (c_fixed + bf * c_edit + pair_penalty + bisect_penalty) / (bf * p_all_pass).max(1.0e-12)
}

pub fn optimal_tier_batch_size(
    s_pass: f64,
    c_fixed: f64,
    c_edit: f64,
    gamma_coupling: f64,
    base_ram_mib: f64,
    per_card_ram_mib: f64,
    container_ram_mib: f64,
) -> (usize, f64) {
    let safe_cap = 0.80 * container_ram_mib;
    let mut best_b = 1_usize;
    let mut best_cost = expected_cost_per_cleared_card(1, s_pass, c_fixed, c_edit, gamma_coupling);
    for b in 2..=16 {
        if base_ram_mib + (b as f64) * per_card_ram_mib > safe_cap {
            break;
        }
        let cost = expected_cost_per_cleared_card(b, s_pass, c_fixed, c_edit, gamma_coupling);
        if cost < best_cost {
            best_cost = cost;
            best_b = b;
        }
    }
    (best_b, best_cost)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum HardSubstep {
    NotStarted,
    SubstepAFailingReproTest,
    SubstepBIsolatedCoreFix,
    SubstepCCallerAndTwinSync,
    SubstepDFullGateAndSeal,
}

impl HardSubstep {
    pub const fn next_target(self) -> Option<Self> {
        match self {
            Self::NotStarted => Some(Self::SubstepAFailingReproTest),
            Self::SubstepAFailingReproTest => Some(Self::SubstepBIsolatedCoreFix),
            Self::SubstepBIsolatedCoreFix => Some(Self::SubstepCCallerAndTwinSync),
            Self::SubstepCCallerAndTwinSync => Some(Self::SubstepDFullGateAndSeal),
            Self::SubstepDFullGateAndSeal => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum CompileGear {
    G0StandardSingleCrate,
    G1LowRamSingleThreadNoDebug,
    G2SplitOversizedSpokeFirst,
    G3StandaloneRustcMicroHarness,
}

impl CompileGear {
    pub const fn downshift_on_oom(self) -> Self {
        match self {
            Self::G0StandardSingleCrate => Self::G1LowRamSingleThreadNoDebug,
            Self::G1LowRamSingleThreadNoDebug => Self::G2SplitOversizedSpokeFirst,
            Self::G2SplitOversizedSpokeFirst | Self::G3StandaloneRustcMicroHarness => {
                Self::G3StandaloneRustcMicroHarness
            }
        }
    }

    pub const fn estimated_peak_rss_mib(self) -> usize {
        match self {
            Self::G0StandardSingleCrate => 3400,
            Self::G1LowRamSingleThreadNoDebug => 1650,
            Self::G2SplitOversizedSpokeFirst => 890,
            Self::G3StandaloneRustcMicroHarness => 171,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FalsifiedAttempt {
    pub attempt_seq: usize,
    pub diff_sha256: String,
    pub approach_name: String,
    pub failure_diagnostic: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RecoveryDiagnosis {
    CleanReadyForSubstep(HardSubstep, CompileGear),
    RecoveredFromMidEditTimeoutRestoredSnapshot(HardSubstep, CompileGear),
    RecoveredFromOomCrashDownshiftedGear {
        restored_substep: HardSubstep,
        old_gear: CompileGear,
        new_gear: CompileGear,
    },
    HardCardCompleted,
}

pub struct HardCardCruncher {
    pub card_id: String,
    pub state_dir: PathBuf,
    pub target_file: PathBuf,
    pub last_compilable_substep: HardSubstep,
    pub active_gear: CompileGear,
    pub oom_downshifts: usize,
    pub falsified_ledger: Vec<FalsifiedAttempt>,
    pub clean_snapshots: BTreeMap<HardSubstep, Vec<u8>>,
}

impl HardCardCruncher {
    pub fn new(card_id: &str, state_dir: PathBuf, target_file: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&state_dir).map_err(|e| e.to_string())?;
        let initial = fs::read(&target_file).map_err(|e| e.to_string())?;
        let mut snaps = BTreeMap::new();
        snaps.insert(HardSubstep::NotStarted, initial);
        Ok(Self {
            card_id: card_id.to_string(),
            state_dir,
            target_file,
            last_compilable_substep: HardSubstep::NotStarted,
            active_gear: CompileGear::G0StandardSingleCrate,
            oom_downshifts: 0,
            falsified_ledger: Vec::new(),
            clean_snapshots: snaps,
        })
    }

    fn lock_path(&self) -> PathBuf {
        self.state_dir.join("compile_in_flight.lock")
    }

    pub fn begin_compile_probe(&self, substep: HardSubstep) -> Result<(), String> {
        let content = format!(
            "card={}\nsubstep={substep:?}\ngear={:?}\n",
            self.card_id, self.active_gear
        );
        fs::write(self.lock_path(), content.as_bytes()).map_err(|e| e.to_string())
    }

    pub fn end_compile_probe_normal_exit(&self) -> Result<(), String> {
        let p = self.lock_path();
        if p.exists() {
            fs::remove_file(p).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn check_not_already_falsified(&self, diff_bytes: &[u8]) -> Result<String, String> {
        let digest = sha256_hex(diff_bytes);
        for item in &self.falsified_ledger {
            if item.diff_sha256 == digest {
                return Err(format!(
                    "HYPOTHESIS_ALREADY_FALSIFIED (#{} `{}`): {}",
                    item.attempt_seq, item.approach_name, item.failure_diagnostic
                ));
            }
        }
        Ok(digest)
    }

    pub fn record_falsified_and_rollback(
        &mut self,
        diff_bytes: &[u8],
        approach_name: &str,
        failure_diagnostic: &str,
    ) -> Result<(), String> {
        self.end_compile_probe_normal_exit()?;
        let digest = sha256_hex(diff_bytes);
        self.falsified_ledger.push(FalsifiedAttempt {
            attempt_seq: self.falsified_ledger.len() + 1,
            diff_sha256: digest,
            approach_name: approach_name.to_string(),
            failure_diagnostic: failure_diagnostic.to_string(),
        });
        if let Some(clean) = self.clean_snapshots.get(&self.last_compilable_substep) {
            fs::write(&self.target_file, clean).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn commit_verified_substep(&mut self, completed: HardSubstep) -> Result<(), String> {
        self.end_compile_probe_normal_exit()?;
        let clean = fs::read(&self.target_file).map_err(|e| e.to_string())?;
        self.clean_snapshots.insert(completed, clean);
        self.last_compilable_substep = completed;
        Ok(())
    }

    pub fn recover_on_resume(&mut self) -> Result<RecoveryDiagnosis, String> {
        let Some(next_target) = self.last_compilable_substep.next_target() else {
            return Ok(RecoveryDiagnosis::HardCardCompleted);
        };
        if self.lock_path().exists() {
            fs::remove_file(self.lock_path()).map_err(|e| e.to_string())?;
            if let Some(clean) = self.clean_snapshots.get(&self.last_compilable_substep) {
                fs::write(&self.target_file, clean).map_err(|e| e.to_string())?;
            }
            let old_gear = self.active_gear;
            let new_gear = old_gear.downshift_on_oom();
            self.active_gear = new_gear;
            self.oom_downshifts += 1;
            return Ok(RecoveryDiagnosis::RecoveredFromOomCrashDownshiftedGear {
                restored_substep: next_target,
                old_gear,
                new_gear,
            });
        }
        let live = fs::read(&self.target_file).map_err(|e| e.to_string())?;
        let expected = self
            .clean_snapshots
            .get(&self.last_compilable_substep)
            .cloned()
            .unwrap_or_default();
        if live != expected {
            fs::write(&self.target_file, &expected).map_err(|e| e.to_string())?;
            return Ok(
                RecoveryDiagnosis::RecoveredFromMidEditTimeoutRestoredSnapshot(
                    next_target,
                    self.active_gear,
                ),
            );
        }
        Ok(RecoveryDiagnosis::CleanReadyForSubstep(
            next_target,
            self.active_gear,
        ))
    }
}

pub fn validate_breaking_input_card(breaking_input: &str) -> Result<(), &'static str> {
    let trimmed = breaking_input.trim();
    if trimmed.len() < 12 {
        return Err("NO_CRIME_NO_EDIT: breaking_input must be >= 12 concrete characters");
    }
    let lower = trimmed.to_ascii_lowercase();
    for banned in [
        "cleaner style",
        "more idiomatic",
        "cosmetic",
        "refactor for style",
    ] {
        if lower.contains(banned) {
            return Err("SUBJECTIVE_DRIFT_BLOCKED: cosmetic refactoring cards are forbidden");
        }
    }
    Ok(())
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RigStageSummary {
    ActiveInterruptBite {
        update_id: String,
        bite_index: usize,
    },
    DisciplineViolationRepair {
        violations: usize,
    },
    MidtermDoorknobAlignment {
        pending_doorknobs: usize,
    },
    AntiWebSpokeSplit {
        violations: usize,
    },
    PatrolUnreadRooms {
        unread_rooms: usize,
    },
    DrainEasyBatch {
        count: usize,
        batch_size: usize,
    },
    DrainMediumSlice {
        count: usize,
        batch_size: usize,
    },
    CrunchSingleHardCard {
        card_id: String,
        remaining_hard: usize,
    },
    SafeDeadCodeTidy {
        candidate_count: usize,
    },
    FinalWorkspaceVerificationAndSeal {
        dirty_reason: String,
    },
    ConvergedGreen,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptMenuEntry {
    pub slot: u8,
    pub badge: &'static str,
    pub headline: String,
    pub copy_paste_prompt: String,
}

#[derive(Clone, Debug)]
pub struct PriorityStageInputs {
    pub active_interrupt: Option<(String, usize)>,
    pub discipline_violations: usize,
    pub pending_doorknobs: usize,
    pub hard_web_violations: usize,
    pub unread_rooms: usize,
    pub open_easy: usize,
    pub open_medium: usize,
    pub next_hard_card: Option<(String, usize)>,
    pub dead_candidates: usize,
    pub unverified_seal_reason: Option<String>,
    pub container_ram_mib: f64,
}

pub fn decide_priority_stage(inp: &PriorityStageInputs) -> RigStageSummary {
    if let Some((update_id, bite_index)) = inp.active_interrupt.clone() {
        return RigStageSummary::ActiveInterruptBite {
            update_id,
            bite_index,
        };
    }
    if inp.discipline_violations > 0 {
        return RigStageSummary::DisciplineViolationRepair {
            violations: inp.discipline_violations,
        };
    }
    if inp.pending_doorknobs > 0 {
        return RigStageSummary::MidtermDoorknobAlignment {
            pending_doorknobs: inp.pending_doorknobs,
        };
    }
    if inp.hard_web_violations > 0 {
        return RigStageSummary::AntiWebSpokeSplit {
            violations: inp.hard_web_violations,
        };
    }
    if inp.unread_rooms > 0 {
        return RigStageSummary::PatrolUnreadRooms {
            unread_rooms: inp.unread_rooms,
        };
    }
    if inp.open_easy > 0 {
        let (b_easy, _) =
            optimal_tier_batch_size(0.96, 45.0, 6.0, 0.05, 1100.0, 45.0, inp.container_ram_mib);
        return RigStageSummary::DrainEasyBatch {
            count: inp.open_easy,
            batch_size: inp.open_easy.min(b_easy),
        };
    }
    if inp.open_medium > 0 {
        let (b_med, _) =
            optimal_tier_batch_size(0.84, 45.0, 18.0, 4.5, 1300.0, 220.0, inp.container_ram_mib);
        return RigStageSummary::DrainMediumSlice {
            count: inp.open_medium,
            batch_size: inp.open_medium.min(b_med),
        };
    }
    if let Some((card_id, remaining_hard)) = inp.next_hard_card.clone() {
        return RigStageSummary::CrunchSingleHardCard {
            card_id,
            remaining_hard,
        };
    }
    if inp.dead_candidates > 0 {
        return RigStageSummary::SafeDeadCodeTidy {
            candidate_count: inp.dead_candidates,
        };
    }
    if let Some(ref reason) = inp.unverified_seal_reason {
        return RigStageSummary::FinalWorkspaceVerificationAndSeal {
            dirty_reason: reason.clone(),
        };
    }
    RigStageSummary::ConvergedGreen
}

pub fn build_prompt_menu(
    stage: &RigStageSummary,
    dead_count: usize,
    split_backlog_count: usize,
) -> [PromptMenuEntry; 4] {
    build_prompt_menu_v04(stage, dead_count, split_backlog_count, None, None, (0, 0))
}

pub fn build_prompt_menu_with_backlog(
    stage: &RigStageSummary,
    dead_count: usize,
    split_backlog_count: usize,
    next_monolith_hint: Option<&str>,
) -> [PromptMenuEntry; 4] {
    build_prompt_menu_v04(
        stage,
        dead_count,
        split_backlog_count,
        next_monolith_hint,
        None,
        (0, 0),
    )
}

/// Preserves exact `v0.3..v0.7` 4-slot return contract so all existing `v0.1..v0.7` unit tests pass untouched.
pub fn build_prompt_menu_v04(
    stage: &RigStageSummary,
    dead_count: usize,
    split_backlog_count: usize,
    next_monolith_hint: Option<&str>,
    next_unhardened_crate: Option<&str>,
    hardened_progress: (usize, usize),
) -> [PromptMenuEntry; 4] {
    let menu6 = build_prompt_menu_v08(
        stage,
        dead_count,
        split_backlog_count,
        next_monolith_hint,
        next_unhardened_crate,
        hardened_progress,
        &ClipboardWalkState::default(),
        None,
    );
    let legacy_slot_3 =
        if matches!(stage, RigStageSummary::ConvergedGreen) && split_backlog_count > 0 {
            PromptMenuEntry {
                slot: 3,
                badge: "STAGE 3: FULL WORKSPACE VERIFICATION & RELEASE SEAL",
                ..menu6[4].clone()
            }
        } else {
            PromptMenuEntry {
                slot: 3,
                ..menu6[1].clone()
            }
        };
    [
        menu6[0].clone(),
        PromptMenuEntry {
            slot: 2,
            ..menu6[3].clone()
        },
        legacy_slot_3,
        PromptMenuEntry {
            slot: 4,
            ..menu6[5].clone()
        },
    ]
}

/// Builds the `v0.8` 6-Slot Permanent Model-Agnostic Menu:
/// - `[1]` Active Priority Stage (dynamic blocker or calm verification)
/// - `[2]` On-Demand Clipboard Walk (always visible; rolling `8`-room fresh inspection + ticket logging, zero code edits)
/// - `[3]` Calm Shopkeeper Upkeep (always visible; *one aisle per shift*: `<= 1` `200..400L` leaf spoke peel + `<= 3` Easy cards + `<= 5` dead helpers; leaves Medium/Hard untouched)
/// - `[4]` Deep Single-Crate Hardening (next unhardened crate)
/// - `[5]` Full Time-Sliced Workspace Verification & Scoreboard Seal
/// - `[6]` New R&D Feature or Discipline Rule
#[allow(clippy::too_many_arguments)]
pub fn build_prompt_menu_v08(
    stage: &RigStageSummary,
    dead_count: usize,
    split_backlog_count: usize,
    next_monolith_hint: Option<&str>,
    next_unhardened_crate: Option<&str>,
    hardened_progress: (usize, usize),
    clipboard_state: &ClipboardWalkState,
    shopkeeper_plan: Option<&ShopkeeperShiftPlan>,
) -> [PromptMenuEntry; 6] {
    let stage_token_safe_tail = "Stay strictly focused on THIS SINGLE STAGE ONLY—work in small <=3-4 file RAM-safe bites until this stage finishes OR `MARATHON PACING` reports `YIELD_CLEAN_CHECKPOINT` (>=22m) or `YIELD_LOW_RAM_SAFETY` (<1800 MiB). Format strictly via `craft-rig fmt-workspace` (never hardcode `rustfmt --edition 2024` on `2021` crates!), re-invoke `craft-rig verify-green` once if `CRAFT_RIG_VERIFY_SLICE_CHECKPOINTED` exits 0 at `210s`, refresh `craft-rig sync-scoreboard`, and STOP CLEANLY once this single stage seals—NEVER chain a second major stage into the same turn!";

    let monolith_target = match next_monolith_hint {
        Some(m) => format!(" (starting with `{m}`)"),
        None => String::new(),
    };
    let one_aisle_peel_prompt = format!(
        "STAGE FOCUS (1 STAGE — ONE-AISLE MONOLITH LEAF PEEL): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` and `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- shopkeeper-plan` ({}), read `AGENTS.md` and `craft-rig/DOCTRINE.md`, and peel STRICTLY ONE cohesive `200..400`-line leaf spoke off ONE oversized file{monolith_target} (never shatter multiple chunks in one turn!). Keep zero sideways spoke imports and zero behavior change, ratchet that single file's budget down in `craft-rig.json`, run `craft-rig fmt-workspace` + `craft-rig audit-ui-contracts`, patrol modified 400-line rooms, reseal hashes, and pass `craft-rig verify-green`. {stage_token_safe_tail}",
        CapabilityRung::Rung2Mason.cli_flag()
    );

    let full_seal_prompt = format!(
        "STAGE FOCUS (1 STAGE — TIME-SLICED HARDWARE-ADMISSION COMPILE & SCOREBOARD SEAL): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md` and `craft-rig/DOCTRINE.md`, and dedicate this turn ({}) to ONE complete verification stage: run `craft-rig fmt-workspace --check` and `craft-rig verify-green` (re-running `craft-rig verify-green` immediately if `CRAFT_RIG_VERIFY_SLICE_CHECKPOINTED` checkpoints at `210s` before the 6-minute sandbox cutoff). Fix any compiler, Clippy, `#[cfg(test)]` UI contract, or advisory failure, re-patrol modified rooms, reseal hashes, refresh `craft-rig sync-scoreboard`, and stop cleanly as soon as `CRAFT_RIG_CONVERGED_GREEN` is minted.",
        CapabilityRung::Rung4Sealer.cli_flag()
    );

    let (hard_done, hard_total) = hardened_progress;
    let crate_label = next_unhardened_crate.unwrap_or("next-unhardened-crate");
    let hardening_headline = match next_unhardened_crate {
        Some(cr) => format!(
            "Deep Crate Edge-Case Hardening on `{cr}` ({hard_done}/{hard_total} crates hardened at HEAD, {dead_count} dead, {split_backlog_count} monoliths)"
        ),
        None => format!(
            "Deep Single-Crate Audit & Edge-Case Hardening ({hard_done}/{hard_total} crates hardened, {dead_count} dead)"
        ),
    };
    let hardening_prompt = format!(
        "STAGE FOCUS (1 STAGE — DEEP SINGLE-CRATE EDGE-CASE HARDENING ON `{crate_label}`): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md`, `DISCIPLINE.md`, and `craft-rig/DOCTRINE.md`, and dedicate this turn ({}) strictly to `{crate_label}` ONLY: inspect every module room-by-room for NaN/Inf/subnormal/8k-384k/zero-len/OOM/overflow defects, write failing unit tests proving each concrete >=12-char `breaking_input`, apply minimal panic-free fixes, run `craft-rig fmt-workspace` + single-crate `cargo test` + `cargo clippy -- -D warnings`, re-patrol modified blocks, reseal hashes, run `cargo run --manifest-path craft-rig/Cargo.toml -- record-crate-hardened --crate {crate_label}`, seal `craft-rig verify-green` (re-invoking once if `VERIFY_SLICE_CHECKPOINTED`), and STOP CLEANLY without starting another crate! {stage_token_safe_tail}",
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
                "STAGE FOCUS (1 STAGE — ACTIVE UPDATE `{update_id}`): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}) and complete remaining bites of `{update_id}` starting at Bite #{bite_index}. {stage_token_safe_tail}",
                CapabilityRung::Rung3Integrator.cli_flag()
            ),
        },
        RigStageSummary::DisciplineViolationRepair { violations } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: DISCIPLINE & UI CONTRACT REPAIR",
            headline: format!("Resolve All {violations} Discipline / UI Contract Violation(s)"),
            copy_paste_prompt: format!(
                "STAGE FOCUS (1 STAGE — DISCIPLINE & UI CONTRACT REPAIR): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}), run `craft-rig audit-discipline` and `craft-rig audit-ui-contracts`, and eliminate all {violations} violation(s). {stage_token_safe_tail}",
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
                "STAGE FOCUS (1 STAGE — UI DOORKNOB WIRING): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}), wire all {pending_doorknobs} staged UI doorknob(s) in `craft-rig.json`, verify `craft-rig audit-ui-contracts`, and move those tokens into `enforced_doorknobs`. {stage_token_safe_tail}",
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
                "STAGE FOCUS (1 STAGE — ANTI-WEB SPOKE SPLIT): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}) and split all {violations} over-ceiling or sideways-coupled spoke module(s) with zero behavior change. {stage_token_safe_tail}",
                CapabilityRung::Rung3Integrator.cli_flag()
            ),
        },
        RigStageSummary::PatrolUnreadRooms { unread_rooms } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: 400-LINE ROOM PATROL",
            headline: format!("Patrol All {unread_rooms} Unread / Modified 400-Line Room(s)"),
            copy_paste_prompt: format!(
                "STAGE FOCUS (1 STAGE — 400-LINE ROOM PATROL): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}) and perform zero-edit 400-line proof-of-reading patrol across all {unread_rooms} unread room(s), logging only concrete >=12-char `breaking_input` cards. {stage_token_safe_tail}",
                CapabilityRung::Rung1Scout.cli_flag()
            ),
        },
        RigStageSummary::DrainEasyBatch { count, batch_size } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: DRAIN EASY QUEUE",
            headline: format!("Drain Easy Queue ({count} open, optimal batch_size={batch_size})"),
            copy_paste_prompt: format!(
                "STAGE FOCUS (1 STAGE — DRAIN EASY QUEUE): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}) and fix Easy (`TIER_1`) cards in RAM-safe batches of {batch_size} ({count} open) without weakening locked oracle assertions. {stage_token_safe_tail}",
                CapabilityRung::Rung2Mason.cli_flag()
            ),
        },
        RigStageSummary::DrainMediumSlice { count, batch_size } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: DRAIN MEDIUM QUEUE",
            headline: format!("Drain Medium Queue ({count} open, optimal slice={batch_size})"),
            copy_paste_prompt: format!(
                "STAGE FOCUS (1 STAGE — DRAIN MEDIUM QUEUE): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}) and resolve Medium (`TIER_2`) structural cards in slices of {batch_size} ({count} open). {stage_token_safe_tail}",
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
                "STAGE FOCUS (1 STAGE — SINGLE-HARD CRUNCH): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}) and solve Hard card `{card_id}` (`batch_size=1`) via Sub-steps A..D bookmarks. {stage_token_safe_tail}",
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
                "STAGE FOCUS (1 STAGE — SAFE DEAD-CODE TIDY): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` ({}), run `craft-rig audit-tidy`, and demote/prune all {candidate_count} unreviewed `D1/D2/D3` symbol(s) while preserving SDK/FFI/UI roots. {stage_token_safe_tail}",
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
                    badge: "STAGE 1: ONE-AISLE MONOLITH PEEL",
                    headline: format!(
                        "Peel One `200..400L` Leaf Spoke From {split_backlog_count} Monolith(s){monolith_target}"
                    ),
                    copy_paste_prompt: one_aisle_peel_prompt,
                }
            } else {
                PromptMenuEntry {
                    slot: 1,
                    badge: "STAGE 1: FULL VERIFICATION & SCOREBOARD SEAL",
                    headline:
                        "Re-Verify Workspace (`210s` Time-Sliced Gates & Cloud Build Scoreboard) & Mint `CONVERGED_GREEN`"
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
                "Resume On-Demand Clipboard Walk (`{}`: {}/{} 400L rooms walked, {} tickets filed)",
                clipboard_state.scope_prefix,
                clipboard_state.cursor_index,
                clipboard_state.total_rooms_snapshot,
                clipboard_state.tickets_logged_this_walk
            ),
        )
    } else {
        (
            "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- start-clipboard-walk --rooms-per-bite 8",
            format!(
                "Start Fresh On-Demand Clipboard Walk Across Workspace (8 x 400L rooms/shift, starting with `{crate_label}` or ALL)"
            ),
        )
    };

    let slot_2_clipboard = PromptMenuEntry {
        slot: 2,
        badge: "STAGE 2: ON-DEMAND CLIPBOARD WALK (MODEL-AGNOSTIC TICKET SCOUT)",
        headline: clipboard_headline,
        copy_paste_prompt: format!(
            "STAGE FOCUS (1 STAGE — MODEL-AGNOSTIC ON-DEMAND CLIPBOARD WALK): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` and `{clipboard_cmd_step}` ({}), inspect ONLY the printed `<= 8` 400-line rooms (`<= 3,200` lines) line-by-line via `view_file` regardless of prior room hashes, and file concrete >=12-char `breaking_input` tickets into `docs/FLEET_BATON.json` classified cleanly as `TIER_1` (Easy localized guard/test/lint), `TIER_2` (Medium structural), or `TIER_3` (Hard DSP/algorithmic) WITHOUT editing any `.rs` source files! Then run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- clipboard-next --advance 8 --tickets-added <COUNT>`, run `craft-rig reseal-hashes --mono-dir vectracraft-mono`, refresh `craft-rig sync-scoreboard`, and STOP CLEANLY!",
            CapabilityRung::Rung1Scout.cli_flag()
        ),
    };

    let shopkeeper_summary = shopkeeper_plan
        .map(ShopkeeperShiftPlan::short_scoreboard_summary)
        .unwrap_or_else(|| {
            format!(
                "1-spoke peel cap (200..400L) | {split_backlog_count} monolith(s) | {dead_count} dead"
            )
        });

    let slot_3_shopkeeper = PromptMenuEntry {
        slot: 3,
        badge: "STAGE 3: SHOPKEEPER UPKEEP (CALM ONE-AISLE SHIFT — MODEL-AGNOSTIC)",
        headline: format!("Calm Off-Hours Shopkeeper Shift ({shopkeeper_summary})"),
        copy_paste_prompt: format!(
            "STAGE FOCUS (1 STAGE — CALM MODEL-AGNOSTIC SHOPKEEPER UPKEEP): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` and `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- shopkeeper-plan` ({}), and complete ONE calm, bounded shopkeeper shift without overreaching: (1) peel AT MOST ONE cohesive `200..400`-line leaf spoke (pure structs, helpers, or tests—NEVER shatter a huge file into multiple pieces at once, and keep zero behavior change!) off the single file printed by `shopkeeper-plan` and lower that single file's line ceiling in `craft-rig.json`; (2) fix AT MOST `3` localized `TIER_1` (Easy) tickets from `docs/FLEET_BATON.json` while leaving ALL `TIER_2` (Medium) and `TIER_3` (Hard) audio-math tickets parked untouched on the board; (3) sweep AT MOST `5` reachability-proven `audit-tidy` dead helpers. Run `craft-rig fmt-workspace`, `craft-rig audit-ui-contracts`, patrol modified 400L rooms, `craft-rig reseal-hashes --mono-dir vectracraft-mono`, `craft-rig verify-green` (re-invoking once if `VERIFY_SLICE_CHECKPOINTED`), and `craft-rig sync-scoreboard`, then STOP CALMLY! {stage_token_safe_tail}",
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
            headline: "Run Time-Sliced Workspace Compile & Cloud Build Scoreboard Seal".to_string(),
            copy_paste_prompt: full_seal_prompt,
        },
        PromptMenuEntry {
            slot: 6,
            badge: "STAGE 6: NEW R&D FEATURE OR DISCIPLINE RULE",
            headline:
                "Bookmark Schedule & Complete One New R&D Feature or Discipline Rule End-to-End"
                    .to_string(),
            copy_paste_prompt:
                "STAGE FOCUS (1 STAGE — NEW R&D FEATURE OR DISCIPLINE RULE): Bookmark the active schedule cursor onto `interrupt_stack`, then design, implement, wire UI doorknobs, add unit tests, run `craft-rig fmt-workspace`, patrol modified 400-line rooms, reseal hashes, pass `craft-rig verify-green`, refresh `craft-rig sync-scoreboard`, and stop cleanly in one turn: [DESCRIBE IDEA OR DISCIPLINE RULE]"
                    .to_string(),
        },
    ]
}

pub fn build_cross_vendor_scout_prompt(crate_label: &str) -> PromptMenuEntry {
    PromptMenuEntry {
        slot: 2,
        badge: "CROSS-VENDOR FULL-CRATE AUDIT",
        headline: format!("Read-Only Room-by-Room Clipboard Audit on `{crate_label}`"),
        copy_paste_prompt: format!(
            "STAGE FOCUS (1 STAGE — READ-ONLY CLIPBOARD AUDIT ON `{crate_label}`): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- start-clipboard-walk --scope {crate_label} --rooms-per-bite 8` ({}) and log concrete >=12-char `breaking_input` defect cards into `docs/FLEET_BATON.json` without editing `.rs` source files.",
            CapabilityRung::Rung1Scout.cli_flag()
        ),
    }
}

/// Line-count threshold (`1,650L`, i.e. within `150L` of the `1,800L` hard ceiling) at which
/// CraftRig recommends a calm `[3]` One-Aisle Shopkeeper leaf-spoke peel on a file inside the
/// next queued crate before running `[4]` Deep Single-Crate Hardening.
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

/// Deterministically computes the single best next stage (`[Slot 1]..[Slot 6]`) and a 1-line
/// epistemic rationale after every CraftRig pass (`status`, `verify-green`, `sync-scoreboard`):
/// 1. Any unconverged blocker or unverified workspace seal -> `Slot [1]` (restore convergence first).
/// 2. An active in-progress On-Demand Clipboard Walk -> `Slot [2]` (advance active inspection cursor).
/// 3. Any grandfathered `> 1,800L` monolith OR a tight `>= 1,650L` file inside `next_unhardened_crate`
///    -> `Slot [3]` (peel one `200..400L` leaf spoke first so subsequent hardening has headroom).
/// 4. Next unhardened target crate queued (`done < total`) -> `Slot [4]` (deep single-crate hardening).
/// 5. All target crates hardened at `HEAD` -> `Slot [3]` if optional `> 1,400L` hub peel exists,
///    otherwise `Slot [2]` fresh On-Demand Clipboard Walk (with `Slot [6]` ready for new R&D).
pub fn recommend_next_stage_v08(
    stage: &RigStageSummary,
    next_unhardened_crate: Option<&str>,
    hardened_progress: (usize, usize),
    clipboard_state: &ClipboardWalkState,
    shopkeeper_plan: Option<&ShopkeeperShiftPlan>,
) -> RecommendedNextStage {
    let (hard_done, hard_total) = hardened_progress;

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
                    "Preempted update `{update_id}` is parked on `interrupt_stack` at Bite #{bite_index}; finish remaining vertical bites before resuming steady-state stages."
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
                    "{pending_doorknobs} staged UI doorknob token(s) await production UI call sites; complete Midterm Blast-Radius wiring before steady-state audits."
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
                headline: "Complete Time-Sliced Workspace Verification & Scoreboard Seal"
                    .to_string(),
                rationale: format!(
                    "Workspace Merkle changed ({dirty_reason}); run `craft-rig verify-green` so the release receipt matches HEAD."
                ),
            };
        }
        RigStageSummary::ConvergedGreen => {}
    }

    if clipboard_state.active {
        return RecommendedNextStage {
            slot: 2,
            badge: "STAGE 2: RESUME ON-DEMAND CLIPBOARD WALK",
            headline: format!(
                "Advance Active Clipboard Walk (`{}`: {}/{} rooms, {} tickets filed)",
                clipboard_state.scope_prefix,
                clipboard_state.cursor_index,
                clipboard_state.total_rooms_snapshot,
                clipboard_state.tickets_logged_this_walk
            ),
            rationale: format!(
                "An on-demand clipboard walk is currently active at room {}/{}; inspect the next `<= {}`-room slice so the walk finishes cleanly.",
                clipboard_state.cursor_index,
                clipboard_state.total_rooms_snapshot,
                clipboard_state.rooms_per_bite
            ),
        };
    }

    if let Some(plan) = shopkeeper_plan
        && let Some(peel) = &plan.single_chunk_peel
    {
        let blocks_next_crate = next_unhardened_crate
            .is_none_or(|cr| file_belongs_to_crate_scope(&peel.target_file, cr));
        if plan.total_monoliths_in_backlog > 0
            || (peel.current_lines >= TIGHT_CEILING_PRE_PEEL_LINES && blocks_next_crate)
        {
            let ceiling_display = if plan.total_monoliths_in_backlog == 0 {
                peel.current_budget_ceiling.max(1800)
            } else {
                peel.current_budget_ceiling
            };
            return RecommendedNextStage {
                slot: 3,
                badge: "STAGE 3: CALM ONE-AISLE SHOPKEEPER PEEL",
                headline: format!(
                    "Peel One `{}..={}L` Leaf Spoke From `{}` ({}L -> <= {}L)",
                    peel.peel_lines_min,
                    peel.peel_lines_max,
                    peel.target_file,
                    peel.current_lines,
                    peel.recommended_new_budget_ceiling
                ),
                rationale: format!(
                    "`{}` is at {}L (tight against the {}L ceiling); peel one cohesive leaf spoke first so subsequent crate hardening has safe line-budget headroom.",
                    peel.target_file, peel.current_lines, ceiling_display
                ),
            };
        }
    }

    if let Some(cr) = next_unhardened_crate {
        let next_done = (hard_done + 1).min(hard_total.max(hard_done + 1));
        let shopkeeper_note = shopkeeper_plan
            .and_then(|p| p.single_chunk_peel.as_ref())
            .map(|peel| {
                format!(
                    " (`[3]` also available for optional peel on `{}` at {}L)",
                    peel.target_file, peel.current_lines
                )
            })
            .unwrap_or_default();
        return RecommendedNextStage {
            slot: 4,
            badge: "STAGE 4: DEEP SINGLE-CRATE HARDENING",
            headline: format!(
                "Run Deep Room-by-Room Edge-Case Hardening on `{cr}` ({hard_done}/{hard_total} -> {next_done}/{hard_total})"
            ),
            rationale: format!(
                "Workspace is sealed green at HEAD with comfortable file-ceiling headroom; harden `{cr}` next to advance the crate ledger from {hard_done}/{hard_total} to {next_done}/{hard_total}.{shopkeeper_note}"
            ),
        };
    }

    if let Some(peel) = shopkeeper_plan.and_then(|p| p.single_chunk_peel.as_ref()) {
        return RecommendedNextStage {
            slot: 3,
            badge: "STAGE 3: CALM ONE-AISLE SHOPKEEPER PEEL",
            headline: format!(
                "Peel One `{}..={}L` Leaf Spoke From `{}` ({}L -> <= {}L)",
                peel.peel_lines_min,
                peel.peel_lines_max,
                peel.target_file,
                peel.current_lines,
                peel.recommended_new_budget_ceiling
            ),
            rationale: format!(
                "All {hard_done}/{hard_total} crates are hardened at HEAD; peel one leaf spoke off `{}` ({}L) to keep every hub comfortably below soft warnings.",
                peel.target_file, peel.current_lines
            ),
        };
    }

    RecommendedNextStage {
        slot: 2,
        badge: "STAGE 2: ON-DEMAND CLIPBOARD WALK",
        headline: format!(
            "All {hard_done}/{hard_total} Crates Hardened & Sealed — Run Fresh 8-Room Clipboard Walk (or `[6]` New R&D)"
        ),
        rationale: format!(
            "All {hard_done}/{hard_total} target crates are hardened and sealed green at HEAD with zero open tickets; run a fresh read-only 8-room clipboard cross-check or `[6]` new R&D feature."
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
            "UI_CONTRACT_VIOLATION: {ui_contract_violations} GPUI/Tauri cross-crate or test-harness contract violation(s) failed"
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

/// Preserved `45-minute` constant for `v0.2..v0.6` unit-test compatibility.
pub const DEFAULT_MARATHON_TARGET_SECS: u64 = 45 * 60;
/// `v0.7+` token-safe single-stage CLI duty cycle (`22 minutes`) preventing `1h+` context token exhaustion!
pub const SINGLE_STAGE_SANDBOX_TARGET_SECS: u64 = 22 * 60;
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

pub fn evaluate_marathon_pacing(
    elapsed_secs: u64,
    target_secs: u64,
    free_ram_mib: f64,
    stage: &RigStageSummary,
) -> MarathonDirective {
    if *stage == RigStageSummary::ConvergedGreen {
        return MarathonDirective::YieldConvergedGreen { elapsed_secs };
    }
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
    MarathonDirective::AutoChainNextSlot1InSameTurn {
        elapsed_secs,
        target_secs,
        remaining_secs: target_secs - elapsed_secs,
    }
}
