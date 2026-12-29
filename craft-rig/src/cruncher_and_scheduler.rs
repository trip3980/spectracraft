// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Optimal Tier Batch-Size Optimizer (`Easy -> Medium -> Single-Hard`), 4-Substep Hard-Card Cruncher
//! with `compile_in_flight.lock` OOM Auto-Down-Shifting (`G0..G3`), Persistent `tried_and_falsified`
//! Hypothesis Exclusion, Continuous 55-Minute (`< 4 GiB` RAM) Shift Pacer, and Permanent 6-Slot
//! Model-Agnostic Prompt Menu with Master Completion Progress Headers (`v0.9`).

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

/// Preserves exact `v0.3..v0.7` 4-slot return contract so existing unit tests pass untouched.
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

/// Backward-compatible `v0.8` 6-Slot Menu delegating to `build_prompt_menu_v09`.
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
    build_prompt_menu_v09(
        stage,
        dead_count,
        split_backlog_count,
        next_monolith_hint,
        next_unhardened_crate,
        hardened_progress,
        clipboard_state,
        shopkeeper_plan,
        None,
        None,
        1200,
    )
}

pub use crate::cruncher_menu_v09::*;
pub use crate::cruncher_stage_recommender::*;
