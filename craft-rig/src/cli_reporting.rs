#![forbid(unsafe_code)]
//! Terminal Banner, Master Completion Thermometer, Clipboard Room Printer, and Scoreboard
//! Snapshot Builders for CraftRig `v0.9` CLI.

use craft_rig::causal_bundle_and_repair_guards::{
    MAX_CAUSAL_BUNDLE_FILES, build_causal_thread_bundle,
};
use craft_rig::cli_v13_telemetry_and_cassette::build_menu_slot_7_friction_entry;
use craft_rig::config_and_json::{CraftRigRepoConfig, LiveBatonSnapshot, VerificationGateReceipt};
use craft_rig::container_diet::read_linux_memory_and_cgroup_headroom;
use craft_rig::cruncher_and_scheduler::{
    MarathonDirective, RecommendedNextStage, RigStageSummary, build_prompt_menu_v09,
    recommend_next_stage_v08,
};
use craft_rig::lexer_and_tidy::{ScannedRustSource, scan_rust_source_balanced};
use craft_rig::master_completion_ledger::MasterCompletionReport;
use craft_rig::recommendation_deck::{
    RecommendationDeck, RecommendationDeckInputs, build_live_recommendation_deck,
    render_recommendation_deck_html_section, render_session_report_recommendations_appendix,
    sync_recommendation_deck_artifacts,
};
use craft_rig::sandbox_scoreboard::{
    SandboxScoreboardExtrasV08, SandboxScoreboardSnapshot, ScoreboardCrateRow,
};
use craft_rig::sha256::{merkle_tree_hex, sha256_hex};
use craft_rig::shopkeeper_and_clipboard::{
    ClipboardRoomSlice, ClipboardWalkState, ShopkeeperShiftPlan,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) fn walk_workspace_files(
    root: &Path,
    dir: &Path,
    rs_out: &mut BTreeMap<String, (String, ScannedRustSource)>,
    all_paths_out: &mut Vec<String>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut sorted: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    sorted.sort();
    for path in sorted {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if matches!(
            name,
            ".git" | "target" | ".craftrig-target" | "node_modules" | ".aistudio" | "craft-rig"
        ) {
            continue;
        }
        if path.is_dir() {
            walk_workspace_files(root, &path, rs_out, all_paths_out);
        } else if let Ok(rel) = path.strip_prefix(root) {
            let rel_norm = rel.to_string_lossy().replace('\\', "/");
            all_paths_out.push(rel_norm.clone());
            if path.extension().and_then(|e| e.to_str()) == Some("rs")
                && let Ok(raw) = fs::read_to_string(&path)
            {
                let scanned = scan_rust_source_balanced(&raw);
                rs_out.insert(rel_norm, (raw, scanned));
            }
        }
    }
}

pub(crate) fn build_combined_seal_merkle(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    rs_digests: &BTreeMap<String, String>,
) -> String {
    let mut combined = rs_digests.clone();
    let mut extra_ancillary: Vec<String> = vec![
        "Cargo.lock".to_string(),
        "deny.toml".to_string(),
        ".cargo/config.toml".to_string(),
        "package.json".to_string(),
        "package-lock.json".to_string(),
    ];
    for manifest_rel in &cfg.required_compile_manifests {
        extra_ancillary.push(manifest_rel.clone());
        if let Some(prefix) = manifest_rel.strip_suffix("Cargo.toml") {
            extra_ancillary.push(format!("{prefix}Cargo.lock"));
        }
    }
    for (manifest_rel, deny_rel) in &cfg.secondary_deny_configs {
        extra_ancillary.push(manifest_rel.clone());
        extra_ancillary.push(deny_rel.clone());
    }
    extra_ancillary.extend(cfg.required_node_verifiers.iter().cloned());

    for rel in extra_ancillary {
        let p = repo_root.join(&rel);
        if let Ok(bytes) = fs::read(&p) {
            combined.insert(rel, sha256_hex(&bytes));
        }
    }
    merkle_tree_hex(&combined)
}

fn format_causal_bundle_files(
    top_file: &str,
    raw_files: &BTreeMap<String, String>,
    cfg: &CraftRigRepoConfig,
) -> (String, String) {
    let bundle = build_causal_thread_bundle(
        top_file,
        raw_files,
        &cfg.twin_mirror_pairs,
        MAX_CAUSAL_BUNDLE_FILES,
    );
    let peer_list: Vec<String> = bundle
        .peers
        .iter()
        .map(|p| format!("`{}` ({})", p.rel_path, p.role_label))
        .collect();
    if peer_list.is_empty() {
        (
            format!("`{top_file}` (no attached twin or caller peers)"),
            "no attached twin or caller peers".to_string(),
        )
    } else {
        let joined = peer_list.join(", ");
        (format!("`{top_file}` + {joined}"), joined)
    }
}

fn resolve_top_deep_audit_file(repo_root: &Path, cfg: &CraftRigRepoConfig) -> Option<String> {
    craft_rig::deep_logic_audit_ledger::evaluate_deep_audit_coverage_for_repo(repo_root, cfg)
        .next_leg_targets
        .first()
        .map(|t| t.rel_path.clone())
}

fn select_model_directive_for_slot(slot: u8, stage: &RigStageSummary) -> &'static str {
    match slot {
        0 => "Human Release Owner (G4 Listening & Sign-Off)",
        4 => "SELECT MODEL IN GOOGLE AI STUDIO: Gemini Carbon",
        1 => match stage {
            RigStageSummary::PatrolUnreadRooms { .. } => {
                "SELECT MODEL IN GOOGLE AI STUDIO: Gemini Hydrogen"
            }
            RigStageSummary::CrunchSingleHardCard { .. }
            | RigStageSummary::FinalWorkspaceVerificationAndSeal { .. } => {
                "SELECT MODEL IN GOOGLE AI STUDIO: Gemini Carbon"
            }
            _ => "SELECT MODEL IN GOOGLE AI STUDIO: Gemini Neon",
        },
        2 | 3 => "SELECT MODEL IN GOOGLE AI STUDIO: Gemini Neon",
        5 | 6 => "SELECT MODEL IN GOOGLE AI STUDIO: Gemini Hydrogen",
        _ => "SELECT MODEL IN GOOGLE AI STUDIO: Gemini Carbon",
    }
}

pub(crate) fn elevate_slot0_when_deep_logic_pending(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    raw_files: &BTreeMap<String, String>,
    stage: &RigStageSummary,
    base_rec: RecommendedNextStage,
) -> RecommendedNextStage {
    let should_elevate = base_rec.slot == 0
        || matches!(
            stage,
            RigStageSummary::FinalWorkspaceVerificationAndSeal { .. }
        );
    if !should_elevate {
        return base_rec;
    }
    let cov =
        craft_rig::deep_logic_audit_ledger::evaluate_deep_audit_coverage_for_repo(repo_root, cfg);
    if cov.pending_production_files == 0 {
        return base_rec;
    }
    let top_file = cov
        .next_leg_targets
        .first()
        .map_or("next-production-module", |t| t.rel_path.as_str());
    let (bundle_display, peers_display) = format_causal_bundle_files(top_file, raw_files, cfg);
    RecommendedNextStage {
        slot: 4,
        badge: "STAGE 4B: CARBON CAUSAL-THREAD BUNDLE DEEP LOGIC FALSIFICATION (LAW 23/24)",
        headline: format!(
            "SELECT MODEL IN GOOGLE AI STUDIO: Gemini Carbon — Falsify Causal-Thread Bundle {bundle_display} ({}/{} Prod Modules Verified; {} Pending)",
            cov.verified_production_files, cov.total_production_files, cov.pending_production_files
        ),
        rationale: format!(
            "SELECT MODEL IN GOOGLE AI STUDIO: Gemini Carbon. Primary target `{top_file}` with attached peers [{peers_display}] ({} of {} production modules still await Law-23/24 Four-Vector Falsification via `craft-rig next-deep-audit` -> `record-deep-audit`; routine source edits advance straight to the next Causal-Thread Bundle instead of looping on a 20-minute full-workspace compile seal).",
            cov.pending_production_files, cov.total_production_files
        ),
    }
}

pub(crate) fn handle_clipboard_walk_subcommand(
    cmd: &str,
    args: &[String],
    repo_root: &Path,
    clipboard_state_path: &Path,
    raw_only: &BTreeMap<String, String>,
) -> Option<std::process::ExitCode> {
    use craft_rig::phase_continuity_and_leg_governor::{
        reconcile_clipboard_walk_for_file_splits, record_clipboard_walk_step,
        record_start_of_new_clipboard_walk, render_zero_amnesia_continuity_box,
    };
    use craft_rig::shopkeeper_and_clipboard::{
        DEFAULT_CLIPBOARD_ROOMS_PER_BITE, advance_or_peek_clipboard_walk,
        load_clipboard_walk_state, save_clipboard_walk_state, start_fresh_clipboard_walk,
    };
    let parse_flag = |flag: &str, def: usize| -> usize {
        args.windows(2)
            .find(|w| w[0] == flag)
            .and_then(|w| w[1].parse::<usize>().ok())
            .unwrap_or(def)
    };
    let mem = read_linux_memory_and_cgroup_headroom();
    match cmd {
        "start-clipboard-walk" => {
            let outgoing = load_clipboard_walk_state(clipboard_state_path);
            let scope = args
                .windows(2)
                .find(|w| w[0] == "--scope")
                .map(|w| w[1].as_str())
                .unwrap_or("ALL");
            let bite = parse_flag("--rooms-per-bite", DEFAULT_CLIPBOARD_ROOMS_PER_BITE);
            let (state, first_slice) = start_fresh_clipboard_walk(raw_only, scope, bite);
            if let Err(e) = save_clipboard_walk_state(clipboard_state_path, &state) {
                eprintln!("failed saving CLIPBOARD_WALK.json: {e}");
                return Some(std::process::ExitCode::from(1));
            }
            let ledger = record_start_of_new_clipboard_walk(
                repo_root,
                &outgoing,
                &state,
                raw_only,
                mem.effective_avail_mib,
            );
            let scan = craft_rig::phase_continuity_and_leg_governor::evaluate_scan_continuity(
                raw_only,
                &state,
                mem.effective_avail_mib,
            );
            print!("{}", render_zero_amnesia_continuity_box(&ledger, &scan));
            print_clipboard_bite_rooms(&state, &first_slice);
            Some(std::process::ExitCode::SUCCESS)
        }
        "clipboard-next" => {
            let advance = parse_flag("--advance", 0);
            let tickets_added = parse_flag("--tickets-added", 0);
            let mut state = load_clipboard_walk_state(clipboard_state_path);
            let was_active = state.active;
            if !state.active && state.total_rooms_snapshot == 0 {
                let (fresh, _) =
                    start_fresh_clipboard_walk(raw_only, "ALL", DEFAULT_CLIPBOARD_ROOMS_PER_BITE);
                state = fresh;
            }
            reconcile_clipboard_walk_for_file_splits(&mut state, raw_only);
            let next_slice =
                advance_or_peek_clipboard_walk(&mut state, raw_only, advance, tickets_added);
            if let Err(e) = save_clipboard_walk_state(clipboard_state_path, &state) {
                eprintln!("failed saving CLIPBOARD_WALK.json: {e}");
                return Some(std::process::ExitCode::from(1));
            }
            let (ledger, scan) = record_clipboard_walk_step(
                repo_root,
                was_active || state.active,
                &state,
                raw_only,
                advance,
                tickets_added,
                mem.effective_avail_mib,
            );
            print!("{}", render_zero_amnesia_continuity_box(&ledger, &scan));
            if scan.leg_boundary_reached && state.active {
                println!(
                    "  [LAW-22 BREATHING-ROOM LEG BOUNDARY] Completed current `<= 560 KiB` Scan Leg cleanly! Run `craft-rig leg-checkpoint` + `craft-rig session-report` to give context room to breathe before the next leg."
                );
            }
            print_clipboard_bite_rooms(&state, &next_slice);
            Some(std::process::ExitCode::SUCCESS)
        }
        "stop-clipboard-walk" => {
            let mut state = load_clipboard_walk_state(clipboard_state_path);
            state.active = false;
            if let Err(e) = save_clipboard_walk_state(clipboard_state_path, &state) {
                eprintln!("failed saving CLIPBOARD_WALK.json: {e}");
                return Some(std::process::ExitCode::from(1));
            }
            println!(
                "CRAFT-RIG v0.9 CLIPBOARD WALK PAUSED at {}/{} rooms (tickets_logged={})",
                state.cursor_index, state.total_rooms_snapshot, state.tickets_logged_this_walk
            );
            Some(std::process::ExitCode::SUCCESS)
        }
        _ => None,
    }
}

pub(crate) fn print_clipboard_bite_rooms(state: &ClipboardWalkState, slice: &[ClipboardRoomSlice]) {
    println!("========================================================================");
    println!("CRAFT-RIG v1.6 LAW-22/23 TIER-A SURFACE WALK (BREATHING-ROOM SCOUT)");
    println!(
        "  scope=`{}` | progress={}/{} 400L rooms | bite_size={} | tickets_logged_this_walk={}",
        state.scope_prefix,
        state.cursor_index,
        state.total_rooms_snapshot,
        state.rooms_per_bite,
        state.tickets_logged_this_walk
    );
    println!("------------------------------------------------------------------------");
    if slice.is_empty() {
        println!(
            "  CLIPBOARD WALK COMPLETE! All {} rooms in `{}` have been inspected.",
            state.total_rooms_snapshot, state.scope_prefix
        );
    } else {
        for (idx, room) in slice.iter().enumerate() {
            println!(
                "  [BITE ROOM {}/{}] {} (lines {}..={}, room {}/{} in file, sha={})",
                idx + 1,
                slice.len(),
                room.rel_path,
                room.start_line_1based,
                room.end_line_1based,
                room.room_index_1based,
                room.total_rooms_in_file,
                room.room_sha256_short
            );
        }
        println!("------------------------------------------------------------------------");
        println!(
            "  CLIPBOARD RULES : Read ONLY the {} room(s) above via `view_file` (`StartLine..EndLine`).",
            slice.len()
        );
        println!(
            "  ZERO SOURCE EDIT: Log concrete >=12-char `breaking_input` cards into `docs/FLEET_BATON.json`,"
        );
        println!(
            "                    then run `craft-rig clipboard-next --advance {} --tickets-added <N>`",
            slice.len()
        );
    }
    println!("========================================================================");
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_live_scoreboard_snapshot(
    cfg: &CraftRigRepoConfig,
    rust_files_count: usize,
    total_rust_lines: usize,
    seal_merkle: &str,
    tree_merkle: &str,
    unverified_seal_reason: Option<&str>,
    receipt: Option<&VerificationGateReceipt>,
    live_crate_merkles: &BTreeMap<String, String>,
    hardening_ledger: &BTreeMap<String, String>,
    hardened_done: usize,
    hardened_total: usize,
    next_unhardened_crate: Option<&str>,
    baton_snap: &LiveBatonSnapshot,
    discipline_violations: usize,
    ui_contract_violations: usize,
    doorknobs_wired: usize,
    doorknobs_total: usize,
) -> SandboxScoreboardSnapshot {
    let mem = read_linux_memory_and_cgroup_headroom();
    let mut crate_rows = Vec::new();
    for raw_root in &cfg.hardening_target_crates {
        let key = raw_root.trim_end_matches('/');
        if let Some(live_sha) = live_crate_merkles.get(key) {
            let hardened = hardening_ledger.get(key) == Some(live_sha);
            let is_next = !hardened && next_unhardened_crate == Some(key);
            crate_rows.push(ScoreboardCrateRow {
                crate_dir: key.to_string(),
                hardened_at_head: hardened,
                merkle_short: live_sha[..16.min(live_sha.len())].to_string(),
                is_next_target: is_next,
            });
        }
    }

    let (verification_tier, completed_steps, headless_list, deferred_list) = match receipt {
        Some(r) => (
            r.verification_tier.clone(),
            r.completed_gate_steps.len(),
            r.headless_clutch_manifests.clone(),
            r.deferred_native_gui_manifests.clone(),
        ),
        None => ("UNSEALED".to_string(), 0, Vec::new(), Vec::new()),
    };

    let seal_status_detail = match unverified_seal_reason {
        None if deferred_list.is_empty() => format!(
            "All {completed_steps} workspace verification steps (including native egui 0.36 & egui_kittest) sealed cleanly at current workspace Merkle."
        ),
        None => format!(
            "Headless steps passed, while native GUI manifests remain deferred: {:?}",
            deferred_list
        ),
        Some(reason) => reason.to_string(),
    };

    SandboxScoreboardSnapshot {
        project_name: cfg.project_name.clone(),
        discipline_profile_id: cfg.discipline_cartridge.profile_id.clone(),
        rust_files_count,
        total_rust_lines,
        seal_verified_at_head: unverified_seal_reason.is_none(),
        verification_tier,
        seal_status_detail,
        seal_merkle_short: seal_merkle[..16.min(seal_merkle.len())].to_string(),
        tree_merkle_short: tree_merkle[..16.min(tree_merkle.len())].to_string(),
        completed_gate_steps: completed_steps,
        headless_clutch_manifests: headless_list,
        deferred_gui_manifests: deferred_list,
        hardened_done,
        hardened_total,
        next_unhardened_crate: next_unhardened_crate
            .unwrap_or("ALL_HARDENED_AT_HEAD")
            .to_string(),
        crate_rows,
        unread_400l_rooms: baton_snap.unread_400_line_rooms,
        open_easy: baton_snap.open_easy,
        open_medium: baton_snap.open_medium,
        open_hard: baton_snap.next_hard_card.as_ref().map_or(0, |(_, n)| *n),
        discipline_violations,
        ui_contract_violations,
        doorknobs_wired,
        doorknobs_total,
        mem_avail_mib: mem.effective_avail_mib.max(0.0) as usize,
        mem_total_mib: mem.total_mib.max(0.0) as usize,
        shmem_mib: mem.shmem_mib.max(0.0) as usize,
    }
}

pub(crate) fn build_v08_scoreboard_extras(
    clipboard_state: &ClipboardWalkState,
    shopkeeper_plan: &ShopkeeperShiftPlan,
    recommended: &RecommendedNextStage,
) -> SandboxScoreboardExtrasV08 {
    SandboxScoreboardExtrasV08 {
        clipboard_walk_active: clipboard_state.active,
        clipboard_scope: clipboard_state.scope_prefix.clone(),
        clipboard_cursor: clipboard_state.cursor_index,
        clipboard_total_rooms: clipboard_state.total_rooms_snapshot,
        clipboard_tickets_logged: clipboard_state.tickets_logged_this_walk,
        shopkeeper_next_aisle_summary: shopkeeper_plan.short_scoreboard_summary(),
        recommended_slot: recommended.slot,
        recommended_headline: recommended.headline.clone(),
        recommended_rationale: recommended.rationale.clone(),
    }
}

pub(crate) fn print_master_completion_thermometer(rep: &MasterCompletionReport) {
    println!("------------------------------------------------------------------------");
    println!(
        "MASTER PROGRESS  : {} {} ({}/{} legacy structural units; 5-gate Bayesian readiness active)",
        rep.ascii_progress_bar(24),
        rep.completion_percent_display(),
        rep.completed_work_units,
        rep.total_work_units
    );
    if let Some(hg) = &rep.honest_gates {
        println!("FIVE-GATE GATES  : {}", hg.format_five_gate_status_line());
        println!(
            "BAYESIAN SCOPE   : {}",
            hg.format_bayesian_projection_line(rep.active_open_tickets)
        );
    }
    println!(
        "REMAINING DEBT   : {} total item(s) | >1200L_files={} | twin_drift={} | open_tickets={} | unhardened_crates={}",
        rep.remaining_action_items_total,
        rep.oversized_files.len(),
        rep.twin_divergences.len(),
        rep.active_open_tickets,
        rep.hardened_total.saturating_sub(rep.hardened_done)
    );
    println!(
        "PATROL RECEIPTS  : {} historical `docs/patrol_checkpoints/` receipts reconciled & sealed ({} closed baton cards)",
        rep.archived_patrol_receipt_count, rep.closed_baton_ticket_count
    );
    println!(
        "EST. TIME LEFT   : ~{} one-hour (< 4 GiB RAM) continuous shift(s) to 100.0% zero-debt clean",
        rep.estimated_one_hour_shifts_remaining
    );
    println!(
        "NEXT CONTINUOUS  : {}",
        rep.next_continuous_phase.short_label()
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn print_marathon_banner_and_menu(
    repo_root: &Path,
    raw_files: &BTreeMap<String, String>,
    directive: &MarathonDirective,
    stage: &RigStageSummary,
    dead_count: usize,
    next_unhardened_crate: Option<&str>,
    hardened_progress: (usize, usize),
    clipboard_state: &ClipboardWalkState,
    shopkeeper_plan: &ShopkeeperShiftPlan,
    master_rep: &MasterCompletionReport,
    cfg: &CraftRigRepoConfig,
) {
    print_master_completion_thermometer(master_rep);
    println!("------------------------------------------------------------------------");
    match directive {
        MarathonDirective::AutoChainNextSlot1InSameTurn {
            elapsed_secs,
            target_secs,
            remaining_secs,
        } => {
            println!(
                "LEG PACING       : LAW22_BREATHING_ROOM_LEG_ACTIVE (elapsed {}m {:02}s / {}m ceiling, {}m {:02}s headroom)",
                elapsed_secs / 60,
                elapsed_secs % 60,
                target_secs / 60,
                remaining_secs / 60,
                remaining_secs % 60
            );
            println!(
                "AGENT DIRECTIVE  : Complete ONE bounded pre-compaction leg (`1` Causal-Thread Bundle `<= 4` files via `next-deep-audit` in Tier B, `<= 560 KiB` / `6..7` surface scan bites in Tier A, `1` ticket batch in Repair, or `1..2` manifest slices in Seal) under `CARGO_BUILD_JOBS=1` (`< 4 GiB` RAM). Keep disk-backed `cargo/git/db` intact, NEVER shave comments, obey `PURE_NATIVE_RUST_EGUI_NO_BROWSER_VERIFICATION` (no headless Chromium), and checkpoint `CONTINUITY_BATON.json` via `craft-rig leg-checkpoint` + `session-report` around `16..22m` BEFORE `~25m` context compaction!"
            );
        }
        MarathonDirective::YieldCleanCheckpointTargetReached {
            elapsed_secs,
            target_secs,
        } => {
            println!(
                "MARATHON PACING  : YIELD_CLEAN_1H_SHIFT_COMPLETE (elapsed {}m {:02}s >= {}m shift budget)",
                elapsed_secs / 60,
                elapsed_secs % 60,
                target_secs / 60
            );
            println!(
                "AGENT DIRECTIVE  : Full 1-hour shift target reached! Run `craft-rig session-report` and present the hourly progress report + Recommended Next Stage."
            );
        }
        MarathonDirective::YieldLowRamSafetyFloor {
            free_ram_mib_rounded,
        } => {
            println!(
                "MARATHON PACING  : YIELD_LOW_RAM_SAFETY (EffectiveAvail={free_ram_mib_rounded} MiB < 1800 MiB floor)"
            );
            println!(
                "AGENT DIRECTIVE  : Run `craft-rig prune-caches --purge-git-db`, write `craft-rig session-report`, and yield cleanly below 4 GiB RAM."
            );
        }
        MarathonDirective::YieldConvergedGreen { elapsed_secs } => {
            println!(
                "LEG PACING       : SURFACE_AND_COMPILE_GATES_CLEAN (elapsed {}m {:02}s; checking Tier-B single-file deep logic coverage)",
                elapsed_secs / 60,
                elapsed_secs % 60
            );
        }
    }

    let next_monolith = master_rep
        .oversized_files
        .first()
        .map(|o| format!("{} ({}L)", o.rel_path, o.line_count));
    let base_rec = recommend_next_stage_v08(
        stage,
        next_unhardened_crate,
        hardened_progress,
        clipboard_state,
        Some(shopkeeper_plan),
    );
    let recommended =
        elevate_slot0_when_deep_logic_pending(repo_root, cfg, raw_files, stage, base_rec);
    let top_deep_file = resolve_top_deep_audit_file(repo_root, cfg);
    if clipboard_state.active {
        println!(
            "TWO-PASS POLICY  : PASS_1_READ_ONLY_SCAN_ACTIVE ({}/{} rooms walked, {} remaining) — finish Pass 1 read-only logging before Pass 2 code fixes.",
            clipboard_state.cursor_index,
            clipboard_state.total_rooms_snapshot,
            clipboard_state.remaining_active_rooms()
        );
    } else if recommended.slot == 0 {
        println!(
            "STOP DIRECTIVE   : FULL_SYSTEM_SCAN_CONVERGED_GREEN_HALT_AUTOMATED_PATROL — halt automated AI scanning and hand off for human G4 sign-off."
        );
    }
    let progress_hdr = master_rep.prompt_progress_header();
    let menu = build_prompt_menu_v09(
        stage,
        dead_count,
        master_rep.oversized_files.len(),
        next_monolith.as_deref(),
        next_unhardened_crate.or(top_deep_file.as_deref()),
        hardened_progress,
        clipboard_state,
        Some(shopkeeper_plan),
        Some(&progress_hdr),
        Some(&cfg.grandfathered_line_budgets),
        cfg.soft_warn_lines,
    );
    let slot7 = build_menu_slot_7_friction_entry(repo_root, Some(&progress_hdr));
    println!("========================================================================");
    println!("WHAT STAGE WOULD YOU LIKE TO RUN NEXT? (Model-Agnostic Menu 1..7)");
    println!("------------------------------------------------------------------------");
    for entry in menu.iter().chain(std::iter::once(&slot7)) {
        let rec_tag = if entry.slot == recommended.slot {
            " ★ RECOMMENDED"
        } else {
            ""
        };
        println!(
            "[{}]{rec_tag} ({}) {}",
            entry.slot, entry.badge, entry.headline
        );
        println!("    Prompt: \"{}\"", entry.copy_paste_prompt);
    }
    println!("------------------------------------------------------------------------");
    println!(
        "★ RECOMMENDED NEXT : [Slot {}] ({}) {}",
        recommended.slot, recommended.badge, recommended.headline
    );
    println!("  WHY THIS NEXT    : {}", recommended.rationale);
    println!("  HOURLY REPORT    : craft-rig/SESSION_REPORT.md (auto-updated)");
    println!("========================================================================");
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn print_status_overview_header(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    scanned_files_count: usize,
    total_lines: usize,
    seal_merkle: &str,
    tree_merkle: &str,
    discipline_violations: usize,
    ui_contract_violations: usize,
    doorknobs_wired: usize,
    dead_shim_files: usize,
    baton_snap: &LiveBatonSnapshot,
    open_total: usize,
    open_hard_count: usize,
    archived_patrol_receipt_count: usize,
    shopkeeper_plan: &ShopkeeperShiftPlan,
    hardened_done: usize,
    hardened_total: usize,
    next_unhardened_crate: Option<&str>,
    unverified_seal_reason: Option<&str>,
    existing_receipt: Option<&VerificationGateReceipt>,
) {
    let mem_tel = read_linux_memory_and_cgroup_headroom();
    println!("========================================================================");
    println!(
        "CRAFT-RIG v0.9 STATUS : project=`{}` | cartridge=`{}` | files={scanned_files_count} ({total_lines} lines)",
        cfg.project_name, cfg.discipline_cartridge.profile_id
    );
    println!(
        "CONTAINER RAM    : EffectiveAvail={:.0}/{:.0} MiB | ProcAvail={:.0} MiB | Shmem(tmpfs)={:.0} MiB | CgroupRem={:?}",
        mem_tel.effective_avail_mib,
        mem_tel.total_mib,
        mem_tel.proc_avail_mib,
        mem_tel.shmem_mib,
        mem_tel.cgroup_headroom_mib.map(|m| m as usize)
    );
    println!(
        "SEAL MERKLE SHA  : {} (rs_tree={})",
        &seal_merkle[..24],
        &tree_merkle[..16]
    );
    let footprint_rep =
        craft_rig::dependency_footprint_advisor::audit_workspace_dependency_footprint(
            repo_root,
            &cfg.forbidden_dependency_crates,
            cfg.max_lockfile_packages,
        );
    println!(
        "DISCIPLINE       : violations={discipline_violations} | UI_CONTRACTS={ui_contract_violations} | DOORKNOBS={doorknobs_wired}/{} (dead_shims={dead_shim_files})",
        cfg.enforced_doorknobs.len()
    );
    println!("SANDBOX FOOTPRINT: {}", footprint_rep.short_status_line());
    let ignition_rep = craft_rig::discipline_compiler::audit_ignition_boot_cards(
        repo_root,
        craft_rig::discipline_compiler::MAX_IGNITION_BOOT_CARD_BYTES,
    );
    println!("IGNITION CARDS   : {}", ignition_rep.short_status_line());
    if repo_root
        .join(craft_rig::onboarding_and_workspace_diet::ONBOARDING_RECEIPT_REL)
        .is_file()
    {
        println!(
            "AUTO-ONBOARDING  : READY (`.aiexclude` active, `ONBOARDING_RECEIPT.json` sealed, type `help` for prompt menu)"
        );
    } else {
        println!(
            "AUTO-ONBOARDING  : FIRST_INGEST_PENDING — run `craft-rig onboard --plan` (0 core source edits), then `craft-rig onboard --apply`!"
        );
    }
    let clip_for_status = craft_rig::shopkeeper_and_clipboard::load_clipboard_walk_state(
        &repo_root.join("craft-rig/CLIPBOARD_WALK.json"),
    );
    let cont_ledger = craft_rig::phase_continuity_and_leg_governor::load_or_seed_continuity_baton(
        repo_root,
        &clip_for_status,
    );
    let deep_cov =
        craft_rig::deep_logic_audit_ledger::evaluate_deep_audit_coverage_for_repo(repo_root, cfg);
    println!(
        "CONTINUITY BATON : completed_surface_scans={} | pass=#{} | phase={} | next=`{}`",
        cont_ledger.completed_full_system_scans,
        cont_ledger.active_scan_pass_number,
        cont_ledger.active_phase,
        cont_ledger.next_leg_assignment
    );
    println!(
        "TWO-TIER TRUTH   : TierA_SurfaceRooms=783 | TierB_CarbonDeepLogic={}/{} prod modules falsified ({} pending; run `craft-rig next-deep-audit`)",
        deep_cov.verified_production_files,
        deep_cov.total_production_files,
        deep_cov.pending_production_files
    );
    println!(
        "PATROL & QUEUES  : unread_400L_rooms={} | active_open={open_total} (easy={}, med={}, hard={open_hard_count}) | archived_patrol_receipts={archived_patrol_receipt_count}",
        baton_snap.unread_400_line_rooms, baton_snap.open_easy, baton_snap.open_medium
    );
    println!(
        "SHOPKEEPER SHIFT : {}",
        shopkeeper_plan.short_scoreboard_summary()
    );
    println!(
        "CRATE HARDENING  : hardened_at_head={hardened_done}/{hardened_total} | next_unhardened={}",
        next_unhardened_crate.unwrap_or("ALL_HARDENED_AT_HEAD")
    );
    match (unverified_seal_reason, existing_receipt) {
        (None, Some(rec)) if rec.deferred_native_gui_manifests.is_empty() => println!(
            "RELEASE SEAL     : VERIFIED_FULL_NATIVE_AT_HEAD (tier={}, headless={:?})",
            rec.verification_tier, rec.headless_clutch_manifests
        ),
        (None, Some(rec)) => println!(
            "RELEASE SEAL     : PARTIAL_HEADLESS_SEAL_ONLY (deferred_gui={:?} — NOT FULL GREEN)",
            rec.deferred_native_gui_manifests
        ),
        (None, None) => println!("RELEASE SEAL     : VERIFIED_AT_HEAD"),
        (Some(reason), _) => println!("RELEASE SEAL     : PENDING_FULL_SEAL ({reason})"),
    }
    println!(
        "SCOREBOARD & LOG : craft-rig/CLOUD_BUILD_SCOREBOARD.html + craft-rig/SESSION_REPORT.md"
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn print_interactive_help_and_single_recommendation(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    raw_files: &BTreeMap<String, String>,
    stage: &RigStageSummary,
    dead_count: usize,
    next_unhardened_crate: Option<&str>,
    hardened_progress: (usize, usize),
    clipboard_state: &ClipboardWalkState,
    shopkeeper_plan: &ShopkeeperShiftPlan,
    master_rep: &MasterCompletionReport,
    show_all: bool,
) {
    let next_monolith = master_rep
        .oversized_files
        .first()
        .map(|o| format!("{} ({}L)", o.rel_path, o.line_count));
    let base_rec = recommend_next_stage_v08(
        stage,
        next_unhardened_crate,
        hardened_progress,
        clipboard_state,
        Some(shopkeeper_plan),
    );
    let recommended =
        elevate_slot0_when_deep_logic_pending(repo_root, cfg, raw_files, stage, base_rec);
    if !repo_root
        .join(craft_rig::onboarding_and_workspace_diet::ONBOARDING_RECEIPT_REL)
        .is_file()
    {
        let plan = craft_rig::onboarding_and_workspace_diet::plan_agnostic_onboarding_optimizations(
            repo_root, cfg,
        );
        print!(
            "{}",
            craft_rig::onboarding_and_workspace_diet::render_pre_optimization_advisory_prompt(
                &plan
            )
        );
    }
    let cont_ledger = craft_rig::phase_continuity_and_leg_governor::load_or_seed_continuity_baton(
        repo_root,
        clipboard_state,
    );
    let deep_cov =
        craft_rig::deep_logic_audit_ledger::evaluate_deep_audit_coverage_for_repo(repo_root, cfg);
    let top_deep_file = deep_cov
        .next_leg_targets
        .first()
        .map(|t| t.rel_path.as_str());
    let bundle_line = match top_deep_file {
        Some(top) => format_causal_bundle_files(top, raw_files, cfg).0,
        None => "all production modules falsified (0 pending)".to_string(),
    };
    let progress_hdr = master_rep.prompt_progress_header();
    let menu = build_prompt_menu_v09(
        stage,
        dead_count,
        master_rep.oversized_files.len(),
        next_monolith.as_deref(),
        next_unhardened_crate.or(top_deep_file),
        hardened_progress,
        clipboard_state,
        Some(shopkeeper_plan),
        Some(&progress_hdr),
        Some(&cfg.grandfathered_line_budgets),
        cfg.soft_warn_lines,
    );
    let slot7 = build_menu_slot_7_friction_entry(repo_root, Some(&progress_hdr));
    let mut all_entries = menu.to_vec();
    all_entries.push(slot7);
    let sniper_prompt = all_entries
        .iter()
        .find(|e| e.slot == recommended.slot)
        .map_or(
            "All automated verification gates and production deep-audit bundles converged green; hand off for human G4 listening and release sign-off.",
            |e| e.copy_paste_prompt.as_str(),
        );
    let model_directive = select_model_directive_for_slot(recommended.slot, stage);

    println!("========================================================================");
    println!(
        "CRAFT-RIG SNIPER RECOMMENDATION (`{}` | {})",
        cfg.project_name,
        master_rep.completion_percent_display()
    );
    println!("------------------------------------------------------------------------");
    println!("  SELECT MODEL        : {model_directive}");
    println!(
        "  RECOMMENDED STAGE   : [Slot {}] ({}) {}",
        recommended.slot, recommended.badge, recommended.headline
    );
    println!("  CAUSAL BUNDLE FILES : {bundle_line}");
    println!("  WHY                 : {}", recommended.rationale);
    println!("  PROMPT              : \"{sniper_prompt}\"");
    println!("------------------------------------------------------------------------");
    let blind_rep =
        craft_rig::adversarial_smoke_and_odometer::scan_workspace_untested_pub_fn_blind_spots(
            raw_files,
        );
    let odom_ledger =
        craft_rig::adversarial_smoke_and_odometer::load_or_seed_odometer_ledger(repo_root);
    println!(
        "  LAW-25/26 ODOMETER  : Cycle #{} [{}] | Tested Controls={}/{} ({} dark; `craft-rig three-ring` / `salt-mine`)",
        odom_ledger.cycle_number,
        odom_ledger.active_stage,
        blind_rep.tested_pub_fns,
        blind_rep.total_pub_fns,
        blind_rep.untested_pub_fns
    );
    println!(
        "  ZERO-AMNESIA & TIER : {} surface scan(s) | Tier-B Deep Logic {}/{} prod modules (`craft-rig next-deep-audit`)",
        cont_ledger.completed_full_system_scans,
        deep_cov.verified_production_files,
        deep_cov.total_production_files
    );
    println!(
        "  EXTERNAL GITHUB R&D : `craft-rig/CASSETTE_RND_PROTOCOL.md` & `craft-rig/state/RND_REPO_SNAPSHOT.json`"
    );
    println!("------------------------------------------------------------------------");
    if show_all {
        println!("ALL 7 STAGE PROMPTS (`help --all`):");
        for entry in &all_entries {
            let rec_tag = if entry.slot == recommended.slot {
                " * RECOMMENDED"
            } else {
                ""
            };
            println!(
                "  [{}]{rec_tag} ({}) {}",
                entry.slot, entry.badge, entry.headline
            );
            println!("      Prompt: `{}`", entry.copy_paste_prompt);
        }
    } else {
        println!(
            "OTHER 6 STAGES (titles only — run `craft-rig help --all` or `craft-rig menu` for full prompts):"
        );
        for entry in &all_entries {
            if entry.slot == recommended.slot {
                continue;
            }
            println!("  [{}] ({}) {}", entry.slot, entry.badge, entry.headline);
        }
    }
    println!("========================================================================");
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_and_sync_always_on_recommendation_deck(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    raw_files: &BTreeMap<String, String>,
    stage: &RigStageSummary,
    dead_count: usize,
    next_unhardened_crate: Option<&str>,
    hardened_progress: (usize, usize),
    clipboard_state: &ClipboardWalkState,
    shopkeeper_plan: &ShopkeeperShiftPlan,
    master_rep: &MasterCompletionReport,
    recommended: &RecommendedNextStage,
    unverified_seal_reason: Option<&str>,
    sync_to_disk: bool,
) -> (RecommendationDeck, String) {
    let next_monolith = master_rep
        .oversized_files
        .first()
        .map(|o| format!("{} ({}L)", o.rel_path, o.line_count));
    let top_deep_file = resolve_top_deep_audit_file(repo_root, cfg);
    let progress_hdr = master_rep.prompt_progress_header();
    let menu = build_prompt_menu_v09(
        stage,
        dead_count,
        master_rep.oversized_files.len(),
        next_monolith.as_deref(),
        next_unhardened_crate.or(top_deep_file.as_deref()),
        hardened_progress,
        clipboard_state,
        Some(shopkeeper_plan),
        Some(&progress_hdr),
        Some(&cfg.grandfathered_line_budgets),
        cfg.soft_warn_lines,
    );
    let slot7 = build_menu_slot_7_friction_entry(repo_root, Some(&progress_hdr));
    let mut all_entries = menu.to_vec();
    all_entries.push(slot7);
    let deck = build_live_recommendation_deck(&RecommendationDeckInputs {
        repo_root,
        cfg,
        raw_files,
        master_rep,
        recommended,
        menu_entries: &all_entries,
        clipboard_state,
        shopkeeper_plan,
        dead_candidates_count: dead_count,
        unverified_seal_reason,
    });
    if sync_to_disk {
        let _ = sync_recommendation_deck_artifacts(repo_root, &deck);
        let report_path = repo_root.join("craft-rig/SESSION_REPORT.md");
        if let Ok(mut existing) = fs::read_to_string(&report_path) {
            if let Some(pos) = existing.find("\n## Recommended Next Stage & All 7 Stage Choices") {
                existing.truncate(pos);
            }
            existing.push_str(&render_session_report_recommendations_appendix(&deck));
            let _ = fs::write(&report_path, existing.as_bytes());
        }
    }
    let deck_html = render_recommendation_deck_html_section(&deck);
    (deck, deck_html)
}
