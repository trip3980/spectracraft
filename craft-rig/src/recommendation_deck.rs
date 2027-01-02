// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Always-On Recommendation Deck & All-Choices Ledger (`<= 24 KiB`).
//!
//! Computes a unified, project-agnostic deck containing the active Recommended Next Stage,
//! ALL 7 Stage Choices (`[Slot 1]`..`[Slot 7]`), and multi-item recommendations for every
//! core CraftRig run (`next-bite`/`help`, `continuity`, `next-deep-audit`, `onboard`,
//! `friction-report`, and `shopkeeper-plan`/`audit-tidy`/`compact-patrol`/`audit-ignition`).
//! Persists `craft-rig/RECOMMENDATIONS.md`, `craft-rig/state/RECOMMENDATIONS.json`,
//! `SESSION_REPORT.md` appendices, and zero-JS `CLOUD_BUILD_SCOREBOARD.html` choice cards.

use crate::causal_bundle_and_repair_guards::{MAX_CAUSAL_BUNDLE_FILES, build_causal_thread_bundle};
use crate::config_and_json::CraftRigRepoConfig;
use crate::cruncher_and_scheduler::{PromptMenuEntry, RecommendedNextStage};
use crate::deep_logic_audit_ledger::evaluate_deep_audit_coverage_for_repo;
use crate::discipline_compiler::{MAX_IGNITION_BOOT_CARD_BYTES, audit_ignition_boot_cards};
use crate::friction_telemetry::{
    VIEWER_TRUNCATION_CLIFF_BYTES, cluster_receipts_by_engineering_drag, load_all_friction_receipts,
};
use crate::master_completion_ledger::MasterCompletionReport;
use crate::onboarding_and_workspace_diet::plan_agnostic_onboarding_optimizations;
use crate::phase_continuity_and_leg_governor::load_or_seed_continuity_baton;
use crate::shopkeeper_and_clipboard::{ClipboardWalkState, ShopkeeperShiftPlan};
use std::collections::BTreeMap;
use std::path::Path;

pub use crate::recommendation_deck_render::{
    print_full_recommendation_deck, render_recommendation_deck_html_section,
    render_recommendations_json, render_recommendations_markdown,
    render_session_report_recommendations_appendix, sync_recommendation_deck_artifacts,
};

pub const RECOMMENDATIONS_MD_REL: &str = "craft-rig/RECOMMENDATIONS.md";
pub const RECOMMENDATIONS_JSON_REL: &str = "craft-rig/state/RECOMMENDATIONS.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuChoiceCard {
    pub slot: u8,
    pub badge: String,
    pub headline: String,
    pub is_recommended: bool,
    pub copy_paste_prompt: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunRecommendationItem {
    pub title: String,
    pub detail: String,
    pub command: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunRecommendationGroup {
    pub run_name: String,
    pub scope_label: String,
    pub items: Vec<RunRecommendationItem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecommendationDeck {
    pub project_name: String,
    pub progress_display: String,
    pub completed_units: usize,
    pub total_units: usize,
    pub remaining_debt: usize,
    pub shifts_remaining: usize,
    pub recommended_slot: u8,
    pub recommended_badge: String,
    pub recommended_headline: String,
    pub recommended_rationale: String,
    pub choices: Vec<MenuChoiceCard>,
    pub run_groups: Vec<RunRecommendationGroup>,
}

pub struct RecommendationDeckInputs<'a> {
    pub repo_root: &'a Path,
    pub cfg: &'a CraftRigRepoConfig,
    pub raw_files: &'a BTreeMap<String, String>,
    pub master_rep: &'a MasterCompletionReport,
    pub recommended: &'a RecommendedNextStage,
    pub menu_entries: &'a [PromptMenuEntry],
    pub clipboard_state: &'a ClipboardWalkState,
    pub shopkeeper_plan: &'a ShopkeeperShiftPlan,
    pub dead_candidates_count: usize,
    pub unverified_seal_reason: Option<&'a str>,
}

fn build_dispatcher_group(inputs: &RecommendationDeckInputs<'_>) -> RunRecommendationGroup {
    let rep = inputs.master_rep;
    let seal_item = if let Some(reason) = inputs.unverified_seal_reason {
        RunRecommendationItem {
            title: "Seal Updated Workspace Merkle First ([Slot 1])".to_string(),
            detail: format!(
                "Compile seal is pending ({reason}); run time-sliced verification until exit code 0 prints `CRAFT_RIG_CONVERGED_GREEN` and refresh `SESSION_REPORT.md`."
            ),
            command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- verify-green"
                .to_string(),
        }
    } else {
        RunRecommendationItem {
            title: "Maintain Fresh Native Compile Seal at HEAD ([Slot 5])".to_string(),
            detail: "Current workspace Merkle matches the verified release receipt; re-seal after any production source or manifest update."
                .to_string(),
            command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- verify-green"
                .to_string(),
        }
    };

    let gate_item = if let Some(hg) = &rep.honest_gates {
        RunRecommendationItem {
            title: format!(
                "Advance Five-Gate Readiness (G3 Hard-Stress {}/{})",
                hg.hard_real_signal_gates_passed, hg.hard_real_signal_gates_total
            ),
            detail: format!(
                "Live gates: {}. Run remaining hard-stress test targets under `CARGO_BUILD_JOBS=1` with Zero-DWARF profiles to raise `G3_HardStress`.",
                hg.format_five_gate_status_line()
            ),
            command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- next-bite"
                .to_string(),
        }
    } else {
        RunRecommendationItem {
            title: "Burn Down Remaining Structural Backlog".to_string(),
            detail: format!(
                "{} remaining item(s) across {} oversized file(s), {} twin-drift pair(s), and {} open ticket(s).",
                rep.remaining_action_items_total,
                rep.oversized_files.len(),
                rep.twin_divergences.len(),
                rep.active_open_tickets
            ),
            command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- next-bite"
                .to_string(),
        }
    };

    let patrol_item = if inputs.clipboard_state.active {
        RunRecommendationItem {
            title: "Finish Active Pass-1 Read-Only Scan Before Fixes ([Slot 2])".to_string(),
            detail: format!(
                "Clipboard walk active at {}/{} rooms ({} remaining); finish read-only ticket logging before Pass-2 edits.",
                inputs.clipboard_state.cursor_index,
                inputs.clipboard_state.total_rooms_snapshot,
                inputs.clipboard_state.remaining_active_rooms()
            ),
            command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- clipboard-next"
                .to_string(),
        }
    } else {
        RunRecommendationItem {
            title: "Keep Automated Pass-1 Scan Idle & Reserve G4 For Human Sign-Off".to_string(),
            detail: format!(
                "Active open tickets={} | unread rooms={} | archived receipts={} sealed. Avoid cosmetic re-walks and reserve sensory/human sign-off gates for human review.",
                rep.active_open_tickets, rep.unread_400l_rooms, rep.archived_patrol_receipt_count
            ),
            command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- help".to_string(),
        }
    };

    RunRecommendationGroup {
        run_name: "next-bite & help".to_string(),
        scope_label: "7-Slot Dispatcher & Five-Gate Readiness".to_string(),
        items: vec![seal_item, gate_item, patrol_item],
    }
}

fn build_continuity_group(inputs: &RecommendationDeckInputs<'_>) -> RunRecommendationGroup {
    let cont = load_or_seed_continuity_baton(inputs.repo_root, inputs.clipboard_state);
    RunRecommendationGroup {
        run_name: "continuity".to_string(),
        scope_label: "Law-22 Zero-Amnesia Continuity Baton".to_string(),
        items: vec![
            RunRecommendationItem {
                title: format!(
                    "Follow Active Phase `{}` ({} Full Scan(s) Recorded)",
                    cont.active_phase, cont.completed_full_system_scans
                ),
                detail: format!(
                    "Current leg: {} | Next assignment: {}",
                    cont.current_leg_label, cont.next_leg_assignment
                ),
                command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- continuity"
                    .to_string(),
            },
            RunRecommendationItem {
                title: "Cap Each Frontier Leg at ~16..22 Minutes Pre-Compaction".to_string(),
                detail: "Finish one bounded Causal-Thread Bundle (<= 4 files) or one <= 560 KiB scan leg and write `CONTINUITY_BATON.json` before ~25m context compaction."
                    .to_string(),
                command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- leg-checkpoint --summary '<completed_and_next>'"
                    .to_string(),
            },
            RunRecommendationItem {
                title: "Shield Disk-Backed `/var/tmp` Toolchain & Skip Browser Automation".to_string(),
                detail: "Keep `RUSTUP_HOME=/var/tmp/rustup` and `cargo/git/db` intact for multi-lockfile `git+` builds, and obey `PURE_NATIVE_RUST_EGUI_NO_BROWSER_VERIFICATION` on static scoreboard HTML."
                    .to_string(),
                command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start"
                    .to_string(),
            },
        ],
    }
}

fn build_deep_audit_group(inputs: &RecommendationDeckInputs<'_>) -> RunRecommendationGroup {
    let cov = evaluate_deep_audit_coverage_for_repo(inputs.repo_root, inputs.cfg);
    let mut items = Vec::new();
    if let Some(primary) = cov.next_leg_targets.first() {
        let bundle = build_causal_thread_bundle(
            &primary.rel_path,
            inputs.raw_files,
            &inputs.cfg.twin_mirror_pairs,
            MAX_CAUSAL_BUNDLE_FILES,
        );
        let peer_names: Vec<String> = bundle
            .peers
            .iter()
            .map(|p| format!("`{}` ({})", p.rel_path, p.role_label))
            .collect();
        let peer_summary = if peer_names.is_empty() {
            "standalone module (0 attached peers)".to_string()
        } else {
            peer_names.join(", ")
        };
        items.push(RunRecommendationItem {
            title: format!(
                "Audit Primary Causal Bundle `{}` (risk_score={})",
                primary.rel_path, primary.risk_score
            ),
            detail: format!(
                "{} lines ({} B; `&mut self`={}, `.clamp/cast/sat`={}, `match =>`={}) with peers: {}. Verify symmetry, tail draining, numeric bounds, and add a boundary `#[test]`.",
                primary.line_count,
                primary.byte_count,
                primary.mut_self_count,
                primary.clamp_or_cast_count,
                primary.match_arm_count,
                peer_summary
            ),
            command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- next-deep-audit"
                .to_string(),
        });

        let upcoming: Vec<String> = cov
            .next_leg_targets
            .iter()
            .skip(1)
            .take(3)
            .map(|t| {
                format!(
                    "`{}` ({}L, risk={})",
                    t.rel_path, t.line_count, t.risk_score
                )
            })
            .collect();
        items.push(RunRecommendationItem {
            title: format!(
                "Queue Next Leg Targets ({}/{} Prod Modules Verified, {} Pending)",
                cov.verified_production_files,
                cov.total_production_files,
                cov.pending_production_files
            ),
            detail: if upcoming.is_empty() {
                "No additional targets queued beyond the primary module.".to_string()
            } else {
                format!(
                    "Next in risk order: {}. Preserve doc comments under the 1,200L + 120L executable-code repair cushion.",
                    upcoming.join(" -> ")
                )
            },
            command: format!(
                "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- record-deep-audit --file {} --symmetry '<checked>' --tail-drain '<checked>' --bounds '<checked>' --proof <test_fn>",
                primary.rel_path
            ),
        });

        items.push(RunRecommendationItem {
            title: format!(
                "Track Cross-Crate Signature Twins ({} Total, {} Undeclared)",
                bundle.total_workspace_signature_twin_pairs,
                bundle.undeclared_workspace_signature_twin_pairs
            ),
            detail: "Sync attached signature twins in lockstep during every bug fix, and declare intentional mirrors in `craft-rig.json` or deduplicate shared helpers to prevent silent drift."
                .to_string(),
            command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- next-deep-audit"
                .to_string(),
        });
    } else {
        items.push(RunRecommendationItem {
            title: format!(
                "Tier-B Deep Logic Audit Complete ({}/{} Prod Modules Verified)",
                cov.verified_production_files, cov.total_production_files
            ),
            detail: "Every production module matches live SHA-256 in `DEEP_LOGIC_AUDIT_LEDGER.json`; re-verify any module whose SHA changes after future edits."
                .to_string(),
            command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- next-deep-audit"
                .to_string(),
        });
    }

    RunRecommendationGroup {
        run_name: "next-deep-audit".to_string(),
        scope_label: "Law-23 Risk Queue & Law-24 Causal-Thread Bundles".to_string(),
        items,
    }
}

fn build_onboard_cliff_group(inputs: &RecommendationDeckInputs<'_>) -> RunRecommendationGroup {
    let plan = plan_agnostic_onboarding_optimizations(inputs.repo_root, inputs.cfg);
    let mut near_sorted = plan.near_cliff_rs_advisory_only.clone();
    near_sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let top_cliffs: Vec<String> = near_sorted
        .iter()
        .take(4)
        .map(|(p, sz)| {
            let head = VIEWER_TRUNCATION_CLIFF_BYTES.saturating_sub(*sz);
            format!("`{p}` ({sz} B, {head} B headroom)")
        })
        .collect();
    let cliff_detail = if top_cliffs.is_empty() {
        "Zero production `.rs` modules sit in the 42..46 KiB cliff band.".to_string()
    } else {
        format!(
            "{} module(s) sit in the 42..46 KiB band; peel 200..400-line leaf spokes before adding features to: {}.",
            near_sorted.len(),
            top_cliffs.join(", ")
        )
    };

    let twin_count = inputs.cfg.twin_mirror_pairs.len();
    let aiexclude_detail = format!(
        ".aiexclude shields {} non-code blob(s) ({:.2} MiB) from prompt bloat while keeping `rustc` disk access untouched; Zero-DWARF missing on {} manifest(s).",
        plan.large_non_code_blobs.len(),
        (plan.total_shielded_blob_bytes as f64) / (1024.0 * 1024.0),
        plan.cargo_manifests_missing_zero_dwarf.len()
    );

    RunRecommendationGroup {
        run_name: "onboard & RND_REPO_SNAPSHOT".to_string(),
        scope_label: "Law-20 Workspace Diet & 46 KiB Cliff Watch".to_string(),
        items: vec![
            RunRecommendationItem {
                title: format!(
                    "Peel Near-Cliff Modules ({} Files in 42..46 KiB Band)",
                    near_sorted.len()
                ),
                detail: cliff_detail,
                command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- onboard"
                    .to_string(),
            },
            RunRecommendationItem {
                title: format!(
                    "Route New Logic Into <= 24 KiB Leaf Modules ({twin_count} Twin Pair(s) Watched)"
                ),
                detail: "Keep paired modules and high-byte hubs below 46,080 B by landing new algorithms or test suites in dedicated <= 24 KiB submodules."
                    .to_string(),
                command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- pre-ingest"
                    .to_string(),
            },
            RunRecommendationItem {
                title: "Refresh `.aiexclude` & `RND_REPO_SNAPSHOT.json` After Asset Changes"
                    .to_string(),
                detail: aiexclude_detail,
                command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- onboard --apply"
                    .to_string(),
            },
        ],
    }
}

fn build_friction_group(inputs: &RecommendationDeckInputs<'_>) -> RunRecommendationGroup {
    let receipts = load_all_friction_receipts(inputs.repo_root);
    let clusters = cluster_receipts_by_engineering_drag(&receipts);
    let total_drag: u64 = clusters.iter().map(|c| c.total_drag_seconds).sum();

    let top_item = if let Some(top) = clusters.first() {
        let target = top
            .affected_files
            .first()
            .map_or("workspace target", String::as_str);
        RunRecommendationItem {
            title: format!(
                "Eliminate #1 Drag Cluster `{}` ({}s across {} receipt(s))",
                top.dominant_kind, top.total_drag_seconds, top.occurrences
            ),
            detail: format!(
                "Primary hotspot: `{target}` (total logged drag={}s across {} cluster(s)). Apply `{}` or extract a leaf spoke to drop high-byte anchor misses.",
                total_drag,
                clusters.len(),
                top.recommended_defense
            ),
            command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- friction-report"
                .to_string(),
        }
    } else {
        RunRecommendationItem {
            title: "Friction History Ring Clean (0 Logged Receipts)".to_string(),
            detail: "Zero build or editor friction receipts recorded; run `friction-report` after any stalled shift to cluster recurring blockers."
                .to_string(),
            command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- friction-report"
                .to_string(),
        }
    };

    RunRecommendationGroup {
        run_name: "friction-report".to_string(),
        scope_label: format!(
            "RIG_REFINEMENT_REPORT ({} Receipts, {}s Drag)",
            receipts.len(),
            total_drag
        ),
        items: vec![
            top_item,
            RunRecommendationItem {
                title: "Route Formatting Through `craft-rig fmt-workspace`".to_string(),
                detail: "Avoid edition mismatch and missing `cargo-fmt` friction by using `fmt-workspace`, which resolves workspace Rust edition and formatter binaries automatically."
                    .to_string(),
                command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- fmt-workspace"
                    .to_string(),
            },
            RunRecommendationItem {
                title: "Use Law-21 Auto-Healing For Torn Registry & Linker Spikes".to_string(),
                detail: "Invoke `session-start` before builds so torn `.cargo-ok` registry extracts are healed and single-job Zero-DWARF caps prevent low-RAM linker aborts."
                    .to_string(),
                command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start"
                    .to_string(),
            },
        ],
    }
}

fn build_upkeep_group(inputs: &RecommendationDeckInputs<'_>) -> RunRecommendationGroup {
    let ignition = audit_ignition_boot_cards(inputs.repo_root, MAX_IGNITION_BOOT_CARD_BYTES);
    let peel_title = match &inputs.shopkeeper_plan.single_chunk_peel {
        Some(peel) => format!(
            "Peel Top Shopkeeper Target `{}` ({}L -> <= 1200L)",
            peel.target_file, peel.current_lines
        ),
        None => format!(
            "Hold Line-Count Churn (0 Files > 1,200L | {} Dead Candidate(s))",
            inputs.dead_candidates_count
        ),
    };
    RunRecommendationGroup {
        run_name: "shopkeeper-plan, audit-tidy, compact-patrol & audit-ignition".to_string(),
        scope_label: "Structural Upkeep & Boot-Card Governance".to_string(),
        items: vec![
            RunRecommendationItem {
                title: peel_title,
                detail: format!(
                    "Shopkeeper shift: {}. Run `ratchet-budget --file <PATH>` and `reseal-hashes` immediately after any cohesive leaf-spoke extraction.",
                    inputs.shopkeeper_plan.short_scoreboard_summary()
                ),
                command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- shopkeeper-plan"
                    .to_string(),
            },
            RunRecommendationItem {
                title: format!(
                    "Keep Patrol Receipts Folded ({} Sealed Receipts)",
                    inputs.master_rep.archived_patrol_receipt_count
                ),
                detail: "Run `compact-patrol` after closing batches of deep-audit or baton tickets to fold loose checkpoints into `COMPACTED_PATROL_LEDGER.json`."
                    .to_string(),
                command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- compact-patrol"
                    .to_string(),
            },
            RunRecommendationItem {
                title: format!("Enforce Law-18 Ignition Cards ({})", ignition.short_status_line()),
                detail: "Keep root boot cards `<= 4,096 B` (`GEMINI.md <= 12` lines) so model context remains reserved for production Rust code."
                    .to_string(),
                command: "cargo run --quiet --manifest-path craft-rig/Cargo.toml -- audit-ignition --enforce"
                    .to_string(),
            },
        ],
    }
}

/// Builds the complete live recommendation deck (Recommended Next Stage, ALL 7 Stage Choices,
/// and 6 multi-item per-run recommendation groups) from live repository telemetry.
pub fn build_live_recommendation_deck(inputs: &RecommendationDeckInputs<'_>) -> RecommendationDeck {
    let choices: Vec<MenuChoiceCard> = inputs
        .menu_entries
        .iter()
        .map(|entry| MenuChoiceCard {
            slot: entry.slot,
            badge: entry.badge.to_string(),
            headline: entry.headline.clone(),
            is_recommended: entry.slot == inputs.recommended.slot,
            copy_paste_prompt: entry.copy_paste_prompt.clone(),
        })
        .collect();

    let run_groups = vec![
        build_dispatcher_group(inputs),
        build_continuity_group(inputs),
        build_deep_audit_group(inputs),
        build_onboard_cliff_group(inputs),
        build_friction_group(inputs),
        build_upkeep_group(inputs),
    ];

    RecommendationDeck {
        project_name: inputs.cfg.project_name.clone(),
        progress_display: inputs.master_rep.completion_percent_display(),
        completed_units: inputs.master_rep.completed_work_units,
        total_units: inputs.master_rep.total_work_units,
        remaining_debt: inputs.master_rep.remaining_action_items_total,
        shifts_remaining: inputs.master_rep.estimated_one_hour_shifts_remaining,
        recommended_slot: inputs.recommended.slot,
        recommended_badge: inputs.recommended.badge.to_string(),
        recommended_headline: inputs.recommended.headline.clone(),
        recommended_rationale: inputs.recommended.rationale.clone(),
        choices,
        run_groups,
    }
}
