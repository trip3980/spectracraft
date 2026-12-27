#![forbid(unsafe_code)]
//! Optimal Tier Batch-Size Optimizer (`Easy -> Medium -> Single-Hard`), 4-Substep Hard-Card Cruncher
//! with `compile_in_flight.lock` OOM Auto-Down-Shifting (`G0..G3`), Persistent `tried_and_falsified`
//! Hypothesis Exclusion, Anti-Flattery Machine Witness, and 4-Slot End-of-Action Prompt Menu.

use crate::sha256::sha256_hex;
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

/// Expected seconds per cleared card `J_tau(b)` accounting for joint pass rate `s^b`,
/// pairwise diff-coupling `gamma * b(b-1)/2`, and fault-bisection `c_fixed * (1 + log2(b))`.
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

/// Validates the No-Crime, No-Edit Rule (`>= 12`-char concrete breaking_input, zero cosmetic churn).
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
    RigStageSummary::ConvergedGreen
}

/// Builds the 4-option vendor-agnostic End-of-Action Prompt Menu (`Reply 1..4` or copy-paste anywhere),
/// using single-stage focus without a specific monolith filename hint.
pub fn build_prompt_menu(
    stage: &RigStageSummary,
    dead_count: usize,
    split_backlog_count: usize,
) -> [PromptMenuEntry; 4] {
    build_prompt_menu_with_backlog(stage, dead_count, split_backlog_count, None)
}

/// Builds the 4-option vendor-agnostic End-of-Action Prompt Menu where every slot targets
/// **one complete stage at a time** (never a 35-second micro-bite or premature status-only stop),
/// looping small RAM-safe bites strictly inside that single stage until the stage hits `0`
/// or the `45-minute` / `< 1800 MiB` yield boundary is reached.
pub fn build_prompt_menu_with_backlog(
    stage: &RigStageSummary,
    dead_count: usize,
    split_backlog_count: usize,
    next_monolith_hint: Option<&str>,
) -> [PromptMenuEntry; 4] {
    let stage_marathon_tail = "Stay strictly focused on THIS SINGLE STAGE—work back-to-back in small <=3-4 file RAM-safe bites (deleting `/tmp/*-target` after every Cargo invocation) until 100% of this stage reaches 0, OR `MARATHON PACING` reports `YIELD_CLEAN_CHECKPOINT` (>=45m) or `YIELD_LOW_RAM_SAFETY` (<1800 MiB). Do NOT stop after 35-60 seconds, 1 bite, or a quick status check; print the updated [1]..[4] CraftRig Prompt Menu ONLY after this entire stage completes or hits a `YIELD` boundary.";

    let monolith_target = next_monolith_hint
        .map(|m| format!(" starting with `{m}`"))
        .unwrap_or_default();

    let monolith_stage_prompt = format!(
        "STAGE FOCUS (1 STAGE — MONOLITH SPOKE-SPLIT): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md` and `craft-rig/DOCTRINE.md`, and dedicate this entire turn ({}) to ONE stage: shrinking the {split_backlog_count} grandfathered monolith(s) in `craft-rig.json`{monolith_target}. For each monolith, extract clean vertical spoke module(s) with zero sideways spoke imports and zero behavior change, lower that file's `grandfathered_line_budgets` ceiling (removing files <=1800 lines), run single-crate `cargo test` + `cargo clippy -- -D warnings`, re-patrol all modified 400-line blocks, reseal `STATE.json` + `SOURCE-SHA256.json`, and immediately move to the next monolith inside this same stage. {stage_marathon_tail}",
        CapabilityRung::Rung3Integrator.cli_flag()
    );

    let full_workspace_verify_prompt = format!(
        "STAGE FOCUS (1 STAGE — FULL WORKSPACE VERIFICATION & RELEASE SEAL): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md` and `craft-rig/DOCTRINE.md`, and dedicate this entire turn ({}) to ONE complete verification stage: run `cargo fmt --all -- --check`, then sequentially execute single-crate `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` (deleting `/tmp/*-target` between crates) across every headless workspace crate (`vc-codec`, `vc-core`, `vc-reperform`, `vc-instruments`, `vc-qa`, `vectracraft-mono`), `craft-rig`, and `research/vectracraft-causal-lab`, plus `vectracraft-mono --no-default-features --features plugin-ffi`, all 5 Node governance gates, and `craft-rig verify-green` to mint the fresh `CONVERGED_GREEN` witness. Fix any reproducible failure before finishing, and print the updated [1]..[4] CraftRig Prompt Menu only when the entire verification stage is green.",
        CapabilityRung::Rung4Sealer.cli_flag()
    );

    let deep_crate_audit_prompt = format!(
        "STAGE FOCUS (1 STAGE — DEEP SINGLE-CRATE ADVERSARIAL HARDENING): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md`, `DISCIPLINE.md`, and `craft-rig/DOCTRINE.md`, and dedicate this entire turn ({}) to ONE complete adversarial audit stage over one full crate (pick the highest-risk unhardened crate, inspect every module room-by-room for NaN/Inf/subnormal/8k-384k/zero-len/OOM/overflow defects, write failing unit tests proving each concrete >=12-char `breaking_input`, implement minimal verified fixes, run single-crate `cargo test` + `cargo clippy -- -D warnings`, re-patrol modified blocks, and reseal hashes). {stage_marathon_tail}",
        CapabilityRung::Rung4Sealer.cli_flag()
    );

    let cross_vendor_full_crate_scout_prompt = format!(
        "STAGE FOCUS (1 STAGE — CROSS-VENDOR FULL-CRATE ZERO-EGO AUDIT): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md`, `DISCIPLINE.md`, and `craft-rig/DOCTRINE.md`, and dedicate this entire turn ({}) to ONE complete read-only adversarial audit stage across an entire crate (inspect every 400-line room sequentially, verify edge-case invariants and prior fixes, and log ONLY reproducible >=12-char `breaking_input` defect cards into `docs/FLEET_BATON.json` without editing source code). {stage_marathon_tail}",
        CapabilityRung::Rung1Scout.cli_flag()
    );

    let slot_1 = match stage {
        RigStageSummary::ActiveInterruptBite {
            update_id,
            bite_index,
        } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: ACTIVE INTERRUPT QUEUE",
            headline: format!(
                "Complete Entire `{update_id}` Stage (Starting at Bite #{bite_index})"
            ),
            copy_paste_prompt: format!(
                "STAGE FOCUS (1 STAGE — ACTIVE UPDATE `{update_id}`): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md` and `craft-rig/DOCTRINE.md`, and dedicate this entire turn ({}) to ONE stage: completing all remaining bites of `{update_id}` starting at Bite #{bite_index}, including single-crate tests/Clippy and manifest sync. {stage_marathon_tail}",
                CapabilityRung::Rung3Integrator.cli_flag()
            ),
        },
        RigStageSummary::DisciplineViolationRepair { violations } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: DISCIPLINE REPAIR",
            headline: format!("Clear All {violations} User Discipline Cartridge Violation(s)"),
            copy_paste_prompt: format!(
                "STAGE FOCUS (1 STAGE — DISCIPLINE VIOLATION REPAIR): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md`, `DISCIPLINE.md`, and `craft-rig/DOCTRINE.md`, and dedicate this entire turn ({}) to ONE stage: run `audit-discipline` and repair all {violations} user discipline violation(s) to 0 with passing single-crate tests. {stage_marathon_tail}",
                CapabilityRung::Rung2Mason.cli_flag()
            ),
        },
        RigStageSummary::MidtermDoorknobAlignment { pending_doorknobs } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: UI DOORKNOB WIRING",
            headline: format!(
                "Wire All {pending_doorknobs} Pending UI Doorknob(s) & Behavioral Tests"
            ),
            copy_paste_prompt: format!(
                "STAGE FOCUS (1 STAGE — UI DOORKNOB ALIGNMENT): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md` and `craft-rig/DOCTRINE.md`, and dedicate this entire turn ({}) to ONE stage: wire all {pending_doorknobs} staged UI doorknob token(s) in `craft-rig.json` into non-test UI controls, add behavioral handler tests, move every token into `enforced_doorknobs`, and pass `verify-ui-wiring.mjs`. {stage_marathon_tail}",
                CapabilityRung::Rung3Integrator.cli_flag()
            ),
        },
        RigStageSummary::AntiWebSpokeSplit { violations } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: ANTI-WEB SPOKE SPLIT",
            headline: format!("Resolve All {violations} Ceiling / Sideways-Spoke Violation(s)"),
            copy_paste_prompt: format!(
                "STAGE FOCUS (1 STAGE — ANTI-WEB TOPOLOGY REPAIR): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md` and `craft-rig/DOCTRINE.md`, and dedicate this entire turn ({}) to ONE stage: extract dedicated vertical spoke modules for all {violations} ceiling or sideways-spoke violation(s) with zero sideways imports and passing single-crate tests. {stage_marathon_tail}",
                CapabilityRung::Rung3Integrator.cli_flag()
            ),
        },
        RigStageSummary::PatrolUnreadRooms { unread_rooms } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: 400-LINE ROOM PATROL",
            headline: format!("Patrol All {unread_rooms} Unread / Modified 400-Line Room(s) to 0"),
            copy_paste_prompt: format!(
                "STAGE FOCUS (1 STAGE — 400-LINE PROOF-OF-READING PATROL): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md` and `craft-rig/DOCTRINE.md`, and dedicate this entire turn ({}) to ONE stage: patrol all {unread_rooms} unread 400-line room(s) via `fleet-relay.mjs issue-ticket` -> `view_file` -> durable `docs/patrol_checkpoints/ticket_NNNN.json` -> `checkin` until unread rooms reach 0, logging only concrete >=12-char `breaking_input` cards. {stage_marathon_tail}",
                CapabilityRung::Rung1Scout.cli_flag()
            ),
        },
        RigStageSummary::DrainEasyBatch { count, batch_size } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: DRAIN EASY QUEUE",
            headline: format!(
                "Drain All {count} Easy Card(s) in {batch_size}-Card RAM-Safe Batches"
            ),
            copy_paste_prompt: format!(
                "STAGE FOCUS (1 STAGE — EASY TIER_1 QUEUE DRAIN): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md` and `craft-rig/DOCTRINE.md`, and dedicate this entire turn ({}) to ONE stage: clear all {count} open Easy (`TIER_1`) breaking-input card(s) in consecutive {batch_size}-card RAM-safe batches without touching locked oracle assertions, verifying single-crate tests after each batch until Easy cards reach 0. {stage_marathon_tail}",
                CapabilityRung::Rung2Mason.cli_flag()
            ),
        },
        RigStageSummary::DrainMediumSlice { count, batch_size } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: DRAIN MEDIUM QUEUE",
            headline: format!("Drain All {count} Medium Card(s) in {batch_size}-Card Crate Slices"),
            copy_paste_prompt: format!(
                "STAGE FOCUS (1 STAGE — MEDIUM TIER_2 QUEUE DRAIN): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md` and `craft-rig/DOCTRINE.md`, and dedicate this entire turn ({}) to ONE stage: clear all {count} open Medium (`TIER_2`) structural card(s) in consecutive {batch_size}-card crate slices, verifying lockfile/FFI quarantine and single-crate Clippy until Medium cards reach 0. {stage_marathon_tail}",
                CapabilityRung::Rung3Integrator.cli_flag()
            ),
        },
        RigStageSummary::CrunchSingleHardCard {
            card_id,
            remaining_hard,
        } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: HARD KINGPIN CRUNCH",
            headline: format!(
                "Crunch Hard Stage Starting at `{card_id}` (`batch_size=1`, {remaining_hard} Hard Left)"
            ),
            copy_paste_prompt: format!(
                "STAGE FOCUS (1 STAGE — HARD TIER_3 KINGPIN CRUNCH): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md` and `craft-rig/DOCTRINE.md`, and dedicate this entire turn ({}) to ONE stage: crunch Hard card `{card_id}` strictly at `batch_size=1` through all four compilable Sub-steps A..D (`FailingReproTest -> IsolatedCoreFix -> CallerAndTwinSync -> FullGateAndSeal`) with `compile_in_flight.lock` OOM down-shifting and `tried_and_falsified` exclusion, then advance to the next Hard card until the Hard stage hits 0. {stage_marathon_tail}",
                CapabilityRung::Rung4Sealer.cli_flag()
            ),
        },
        RigStageSummary::SafeDeadCodeTidy { candidate_count } => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: SAFE DEAD-CODE TIDY",
            headline: format!(
                "Resolve All {candidate_count} Reachability-Proven Dead / Zombie Symbol(s)"
            ),
            copy_paste_prompt: format!(
                "STAGE FOCUS (1 STAGE — SAFE DEAD-CODE TIDY): Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`, read `AGENTS.md` and `craft-rig/DOCTRINE.md`, and dedicate this entire turn ({}) to ONE stage: run `audit-tidy`, demote crate-internal `D1` `pub` orphans to `pub(crate)` or prune verified dead shims across all {candidate_count} candidate(s) while preserving SDK/FFI/UI roots, and verify single-crate tests + Clippy until dead candidates reach 0. {stage_marathon_tail}",
                CapabilityRung::Rung2Mason.cli_flag()
            ),
        },
        RigStageSummary::ConvergedGreen if split_backlog_count > 0 => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: MONOLITH SPOKE-SPLIT",
            headline: format!(
                "Split Grandfathered Monoliths ({split_backlog_count} Left{})",
                next_monolith_hint
                    .map(|m| format!(" — Next: {m}"))
                    .unwrap_or_default()
            ),
            copy_paste_prompt: monolith_stage_prompt.clone(),
        },
        RigStageSummary::ConvergedGreen => PromptMenuEntry {
            slot: 1,
            badge: "STAGE 1: FULL VERIFICATION & SEAL",
            headline: "Run Full Single-Crate Workspace Test/Clippy Stage & Mint `CONVERGED_GREEN`"
                .to_string(),
            copy_paste_prompt: full_workspace_verify_prompt.clone(),
        },
    };

    let slot_2 = if *stage != RigStageSummary::ConvergedGreen && split_backlog_count > 0 {
        PromptMenuEntry {
            slot: 2,
            badge: "STAGE 2: MONOLITH SPOKE-SPLIT",
            headline: format!(
                "Split Grandfathered Monoliths ({split_backlog_count} Monoliths, {dead_count} Dead Item(s))"
            ),
            copy_paste_prompt: monolith_stage_prompt,
        }
    } else {
        PromptMenuEntry {
            slot: 2,
            badge: "STAGE 2: DEEP CRATE HARDENING",
            headline: format!(
                "Deep Single-Crate Adversarial Audit & Edge-Case Hardening ({dead_count} Dead, {split_backlog_count} Monoliths)"
            ),
            copy_paste_prompt: deep_crate_audit_prompt,
        }
    };

    let slot_3 = if *stage == RigStageSummary::ConvergedGreen && split_backlog_count > 0 {
        PromptMenuEntry {
            slot: 3,
            badge: "STAGE 3: FULL WORKSPACE VERIFY & SEAL",
            headline: "Run Complete Sequential Crate Test/Clippy Stage & Mint `CONVERGED_GREEN`"
                .to_string(),
            copy_paste_prompt: full_workspace_verify_prompt,
        }
    } else {
        PromptMenuEntry {
            slot: 3,
            badge: "STAGE 3: CROSS-VENDOR FULL-CRATE AUDIT",
            headline:
                "Copy-Paste Single-Crate Adversarial Second Opinion (ChatGPT / Google AI / Grok)"
                    .to_string(),
            copy_paste_prompt: cross_vendor_full_crate_scout_prompt,
        }
    };

    let slot_4 = PromptMenuEntry {
        slot: 4,
        badge: "STAGE 4: NEW R&D FEATURE OR RULE",
        headline: "Bookmark Schedule & Complete One New R&D Feature or Discipline Rule End-to-End"
            .to_string(),
        copy_paste_prompt: "STAGE FOCUS (1 STAGE — NEW R&D FEATURE OR DISCIPLINE RULE): Bookmark the active schedule cursor onto `interrupt_stack`, then design, implement, wire UI doorknobs, add unit tests, patrol modified 400-line rooms, reseal hashes, and pass `craft-rig verify-green` for this entire new capability (or compiled discipline rule in `craft-rig.json` & `DISCIPLINE.md`) in one complete turn before outputting the updated [1]..[4] CraftRig Prompt Menu: [DESCRIBE IDEA OR DISCIPLINE RULE]".to_string(),
    };

    [slot_1, slot_2, slot_3, slot_4]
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

/// Mints a deterministic Anti-Flattery `CONVERGED_GREEN` witness strictly when all machine gates equal 0.
pub fn mint_machine_green_witness(inp: &GreenWitnessInputs<'_>) -> Result<String, String> {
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

/// Default target wall-clock duty cycle per session (`45 minutes = 2,700 seconds`),
/// preventing lazy 10-to-13-minute early exits while leaving a safe buffer below 60-minute caps.
pub const DEFAULT_MARATHON_TARGET_SECS: u64 = 45 * 60;

/// Minimum available RAM (`MiB`) required after `/tmp/*-target` cleanup to auto-chain another bite.
pub const MIN_AUTO_CHAIN_FREE_RAM_MIB: f64 = 1800.0;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MarathonDirective {
    /// `< 45m` elapsed, healthy RAM, work remaining -> DO NOT yield to user; auto-run Slot [1] now!
    AutoChainNextSlot1InSameTurn {
        elapsed_secs: u64,
        target_secs: u64,
        remaining_secs: u64,
    },
    /// `>= 45m` elapsed -> Checkpoint cleanly and present `[1]..[4]` Prompt Menu to user.
    YieldCleanCheckpointTargetReached { elapsed_secs: u64, target_secs: u64 },
    /// Free RAM below safety floor -> Checkpoint cleanly so a fresh container resets RAM.
    YieldLowRamSafetyFloor { free_ram_mib_rounded: usize },
    /// `100%` of stages at zero -> Stop cleanly at finish line without inventing make-work!
    YieldConvergedGreen { elapsed_secs: u64 },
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
