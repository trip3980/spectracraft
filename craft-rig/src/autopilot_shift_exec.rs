// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.1.0` Autopilot Shift Execution, Pre-Ingest Cartridge Gate & Prompt Builder (`<= 24 KiB`).

use crate::autopilot_gearbox::{
    ApiCallOutcome, AutopilotBudgetLedger, call_gemini_generate_content,
    discover_or_resolve_model_ladder, extract_fenced_rust_files, now_unix_secs,
    utc_ymd_from_unix_secs,
};
use crate::autopilot_runner::{
    AtomicSliceRollbackGuard, AutopilotWorkUnit, append_exposed_bug_ticket_for_carbon,
    collect_repo_rs_sources_lines_and_digests, invoke_self_subcommand, mark_baton_card_closed,
    select_work_unit_for_station,
};
use crate::cli_v10_stations::{ordered_station_models, parse_autopilot_cli_options};
use crate::code_token_lock::{StationRole, station_for_model_id, verify_station_write_cage};
use crate::config_and_json::CraftRigRepoConfig;
use crate::phone_booth_gate::{
    StressTestGateOutcome, reseal_if_configured, run_single_crate_phone_booth_gate,
    verify_station3_stress_test_file,
};
use crate::structural_shoring::{
    analyze_workspace_structural_shoring, write_shored_rooms_and_xray_blueprints,
};
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::Path;

fn build_slice_prompt(
    unit: &AutopilotWorkUnit,
    target_source: &str,
    secondary_source: Option<&str>,
    prior_compiler_error: Option<&str>,
    cfg: &CraftRigRepoConfig,
) -> String {
    let mut p = String::with_capacity(target_source.len() + 4096);
    p.push_str("You are an automated pure-Rust worker operating inside a physical station cage under strict compiler gates.\n");
    p.push_str("MANDATORY RULES:\n");
    p.push_str("1. Keep `#![forbid(unsafe_code)]`, zero production `.unwrap()` or `.expect()`, and zero `#[allow(dead_code)]`.\n");
    if cfg.forbid_neuter_pronouns_in_comments {
        p.push_str("2. Name explicit nouns in every comment and docstring (never write neuter pronouns).\n");
    }
    p.push_str(&format!(
        "3. PRE-INGEST CARTRIDGE & SINGLE-ROLE LAW: Every newly created `.rs` cartridge MUST stay `<= {}` bytes (~{} tokens) of production code and obey Single-Role File Purity (never mix bulk `const` tables or `include_str!` data banks with executable/mutable solver functions in one module).\n",
        cfg.max_cartridge_bytes,
        cfg.max_cartridge_bytes.div_ceil(4)
    ));
    p.push_str("4. Emit COMPLETE, UNABRIDGED file contents only (never `...` or omitted lines) using this exact header:\n");
    p.push_str("=== FILE: relative/path/to/file.rs ===\n```rust\n<full file source>\n```\n\n");

    match unit {
        AutopilotWorkUnit::Station1XRayShoringRefresh { .. } => {}
        AutopilotWorkUnit::Station2ShellQolPolish { target_leaf_file } => {
            p.push_str(&format!(
                "STATION 2 DOORWAY-LOCKED UI SHELL QOL TASK (`{target_leaf_file}`):\nCompare against `craft-rig/UPSTREAM_REFERENCE_DIGEST.json` and existing working shell conventions (Mac/Adobe progressive disclosure, clear menu groupings, crisp shortcut hints, zero invented widgets). You MUST keep every `enum` variant, `struct` field, `use` import, and `fn` signature 100% unchanged (`command_spine_sha256` lock!).\n\nCURRENT FILE `{target_leaf_file}`:\n```rust\n{target_source}\n```\n"
            ));
        }
        AutopilotWorkUnit::StagedRndIntakeBite {
            target_dest_file,
            bite_prompt,
            ..
        } => {
            p.push_str(&format!(
                "{bite_prompt}\nCURRENT DESTINATION FILE `{target_dest_file}`:\n```rust\n{target_source}\n```\n"
            ));
        }
        AutopilotWorkUnit::Station2CagedDocAndClarity {
            target_file,
            pronoun_lines,
            undocumented_count,
        } => {
            p.push_str(&format!(
                "STATION 2 (`CagedDocClerk` — ZERO EXECUTABLE CODE MUTATION ALLOWED) on `{target_file}`:\nAdd concise `///` documentation for undocumented public items ({undocumented_count} found) and replace any ambiguous comment pronouns on lines {pronoun_lines:?} with explicit nouns.\nCRITICAL: An automated lexer hash lock rejects the output if even a single compiled Rust code token, signature, number, or string literal changes!\n\nCURRENT `{target_file}`:\n```rust\n{target_source}\n```\n"
            ));
        }
        AutopilotWorkUnit::Station3OutsideWallStressTest {
            crate_dir,
            sample_source_file,
            stress_test_path,
            sample_signatures,
        } => {
            p.push_str(&format!(
                "STATION 3 (`OutsideWallStressTester` — `tests/` ONLY, ZERO `src/` EDITS) for `{crate_dir}`:\nEmit strictly ONE standalone integration test file at `{stress_test_path}` (`<= 180` lines, `#![forbid(unsafe_code)]`) exercising public functions (`{sample_signatures:?}`) with finite, zero-length, boundary, `NaN`, and `Infinity` inputs to verify panic-free behavior.\n\nREFERENCE SOURCE `{sample_source_file}`:\n```rust\n{target_source}\n```\n"
            ));
        }
        AutopilotWorkUnit::BatonTicket {
            card_id,
            target_file,
            summary,
        } => {
            p.push_str(&format!(
                "STATION 4 (`MasterArchitectSurgeon`) Ticket `{card_id}` on `{target_file}`:\n{summary}\nKeep `{target_file}` clean and below `{}` lines if already below ceiling.\n\nCURRENT `{target_file}`:\n```rust\n{target_source}\n```\n",
                cfg.soft_warn_lines
            ));
        }
        AutopilotWorkUnit::TwinMirrorSync {
            left_file,
            right_file,
            first_diff_line,
        } => {
            p.push_str(&format!(
                "STATION 4 (`MasterArchitectSurgeon`) Twin-Mirror Parity Sync (`{left_file}` <-> `{right_file}`, first diff at line {first_diff_line}):\nReconcile both files so all hardened numeric/safety guards and public symbols match cleanly across both twins. Emit both `{left_file}` and `{right_file}`.\n\nLEFT `{left_file}`:\n```rust\n{target_source}\n```\n\nRIGHT `{right_file}`:\n```rust\n{}\n```\n",
                secondary_source.unwrap_or("")
            ));
        }
        AutopilotWorkUnit::ShopkeeperSpokePeel {
            peel,
            outside_in_blueprint,
            ..
        } => {
            p.push_str(&format!(
                "STATION 4 (`MasterArchitectSurgeon` — OUTSIDE-IN EXCAVATION, ONE-STRIKE BAILOUT) on `{}` ({} lines):\nX-RAY BLUEPRINT: {}\nExtract one cohesive `{}..={}`-line outer-rim submodule into a sibling `.rs` file in the exact same directory so `{}` drops to `<= {}` lines with 100% identical behavior.\n\nCURRENT `{}`:\n```rust\n{target_source}\n```\n",
                peel.target_file,
                peel.current_lines,
                outside_in_blueprint,
                peel.peel_lines_min,
                peel.peel_lines_max,
                peel.target_file,
                peel.recommended_new_budget_ceiling,
                peel.target_file
            ));
        }
    }

    if let Some(err_diag) = prior_compiler_error {
        p.push_str("\nPREVIOUS ATTEMPT FAILED VERIFICATION — FIX THIS EXACT COMPILER / VERIFIER ERROR:\n```\n");
        let tail_start = err_diag.len().saturating_sub(3500);
        p.push_str(&err_diag[tail_start..]);
        p.push_str("\n```\n");
    }
    p
}

fn verify_candidate_slice(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    unit: &AutopilotWorkUnit,
) -> Result<(), String> {
    if let AutopilotWorkUnit::ShopkeeperSpokePeel { peel, .. } = unit {
        let new_raw =
            fs::read_to_string(repo_root.join(&peel.target_file)).map_err(|e| e.to_string())?;
        let new_lc = new_raw.lines().count();
        if new_lc > peel.recommended_new_budget_ceiling {
            return Err(format!(
                "`{}` still has {new_lc} lines (must drop to <= {} lines)",
                peel.target_file, peel.recommended_new_budget_ceiling
            ));
        }
    }
    let primary = unit.primary_target_path();
    run_single_crate_phone_booth_gate(repo_root, cfg, &primary)?;
    if let AutopilotWorkUnit::TwinMirrorSync { right_file, .. } = unit {
        run_single_crate_phone_booth_gate(repo_root, cfg, right_file)?;
    }
    Ok(())
}

pub fn run_cli_autopilot_shift(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    cli_args: &[String],
) -> Result<(), String> {
    let opts = parse_autopilot_cli_options(cli_args);
    let started_epoch = now_unix_secs();
    let max_wall_secs = opts.max_shift_minutes * 60;
    let today_ymd = utc_ymd_from_unix_secs(started_epoch);
    let mut budget =
        AutopilotBudgetLedger::load_or_rollover(repo_root, &today_ymd, opts.daily_cap_usd_micros);

    // Always refresh deterministic Station-1 Shoring & X-Ray Blueprints up front (< 150 ms).
    let (raw_init, _, _) = collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
    let init_shoring = analyze_workspace_structural_shoring(
        &raw_init,
        &cfg.twin_mirror_pairs,
        cfg.soft_warn_lines,
        cfg.forbid_neuter_pronouns_in_comments,
    );
    let _ = write_shored_rooms_and_xray_blueprints(repo_root, &init_shoring);

    if opts.dry_run {
        let s4 = select_work_unit_for_station(
            repo_root,
            cfg,
            StationRole::Station4MasterArchitectSurgeon,
            &BTreeSet::new(),
        )
        .map(|(u, _)| u);
        let s3 = select_work_unit_for_station(
            repo_root,
            cfg,
            StationRole::Station3OutsideWallStressTester,
            &BTreeSet::new(),
        )
        .map(|(u, _)| u);
        let s2 = select_work_unit_for_station(
            repo_root,
            cfg,
            StationRole::Station2CagedDocClerk,
            &BTreeSet::new(),
        )
        .map(|(u, _)| u);
        println!(
            "CRAFT-RIG v1.0 FOUR-STATION AUTOPILOT DRY-RUN READY: utc_date={} | spent_today=${:.4}/${:.2} | certified_sound_over_1200L={} | red_stateful_monoliths={} | station4_carbon={:?} | station3_neon={:?} | station2_helium={:?}",
            budget.utc_date_ymd,
            budget.spent_usd_micros_today as f64 / 1_000_000.0,
            budget.daily_cap_usd_micros as f64 / 1_000_000.0,
            init_shoring.certified_over_ceiling_files.len(),
            init_shoring.red_tagged_stateful_monoliths.len(),
            s4,
            s3,
            s2
        );
        return Ok(());
    }

    let api_key = env::var("GEMINI_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            "GEMINI_API_KEY environment variable is empty; add GEMINI_API_KEY under GitHub Settings -> Secrets and variables -> Actions".to_string()
        })?;

    if !budget.has_budget_remaining() {
        println!(
            "CRAFT-RIG v1.0 AUTOPILOT PARKED: daily budget cap reached (${:.2}/${:.2} on {}); resuming on next UTC day.",
            budget.spent_usd_micros_today as f64 / 1_000_000.0,
            budget.daily_cap_usd_micros as f64 / 1_000_000.0,
            budget.utc_date_ymd
        );
        return Ok(());
    }

    let ladder = discover_or_resolve_model_ladder(&api_key, &opts.model_ladder_override);
    println!(
        "CRAFT-RIG v1.0 FOUR-STATION FACTORY ONLINE: station1=`{}` | station3=`{}` | station4=`{}` | daily_cap=${:.2}",
        ladder.overdrive_economy,
        ladder.standard_cruise,
        ladder.frontier_heavy,
        budget.daily_cap_usd_micros as f64 / 1_000_000.0
    );

    let mut cooled_down_models: BTreeSet<String> = BTreeSet::new();
    let mut attempted_targets_this_shift: BTreeSet<String> = BTreeSet::new();
    let mut sealed_this_shift = 0_usize;

    for slice_idx in 0..opts.max_slices {
        if now_unix_secs().saturating_sub(started_epoch) + 300 >= max_wall_secs {
            println!(
                "CRAFT-RIG v1.0 AUTOPILOT SHIFT WINDOW COMPLETE (saving final 5m for session report)."
            );
            break;
        }
        if !budget.has_budget_remaining() {
            println!(
                "CRAFT-RIG v1.0 AUTOPILOT DAILY BUDGET CEILING REACHED — parking shift cleanly."
            );
            break;
        }

        let available_models = ordered_station_models(&ladder, &cooled_down_models);
        let mut picked: Option<(String, StationRole, AutopilotWorkUnit)> = None;
        for m in available_models {
            let st = station_for_model_id(&m);
            if let Some((unit, _)) =
                select_work_unit_for_station(repo_root, cfg, st, &attempted_targets_this_shift)
            {
                picked = Some((m, st, unit));
                break;
            }
        }

        let Some((active_model, station, unit)) = picked else {
            println!(
                "CRAFT-RIG v1.0 AUTOPILOT SHIFT COMPLETE: zero remaining eligible station tasks for active models."
            );
            break;
        };

        // Station 1 (`XRayScout`) executes deterministically with 0 `.rs` writes & 0 Cargo builds.
        if let AutopilotWorkUnit::Station1XRayShoringRefresh {
            certified_sound_count,
            red_monoliths_count,
        } = &unit
        {
            let (scan_raw, _, _) =
                crate::autopilot_runner::collect_repo_rs_sources_lines_and_digests(
                    repo_root,
                    &cfg.scan_roots,
                );
            let cart_audit =
                crate::pre_ingest_cartridge::audit_workspace_cartridges(&scan_raw, cfg);
            let _ =
                crate::pre_ingest_cartridge::write_cartridge_audit_report(repo_root, &cart_audit);
            attempted_targets_this_shift.insert("craft-rig/SHORED_ROOMS.json".to_string());
            sealed_this_shift += 1;
            println!(
                "  [STATION 1 X-RAY SCOUT] Refreshed `SHORED_ROOMS.json` & `XRAY_BLUEPRINTS.json` (certified_sound={certified_sound_count}, red_monoliths={red_monoliths_count}, 0 `.rs` edits)."
            );
            continue;
        }

        let target_file = unit.primary_target_path();
        let track_key = match &unit {
            AutopilotWorkUnit::Station3OutsideWallStressTest {
                stress_test_path, ..
            } => stress_test_path.clone(),
            _ => target_file.clone(),
        };
        attempted_targets_this_shift.insert(track_key);

        let Ok(target_source) = fs::read_to_string(repo_root.join(&target_file)) else {
            continue;
        };
        let secondary_source = match &unit {
            AutopilotWorkUnit::TwinMirrorSync { right_file, .. } => {
                fs::read_to_string(repo_root.join(right_file)).ok()
            }
            _ => None,
        };
        let allowed_twin = match &unit {
            AutopilotWorkUnit::TwinMirrorSync { right_file, .. } => Some(right_file.as_str()),
            _ => None,
        };

        let max_attempts = unit.max_attempts_allowed();
        println!(
            "  [SLICE {}/{}] {} (`{active_model}`, max_attempts={max_attempts}) -> `{target_file}`",
            slice_idx + 1,
            opts.max_slices,
            station.canonical_label()
        );

        let mut guard = AtomicSliceRollbackGuard::new(repo_root);
        let mut last_error: Option<String> = None;
        let mut slice_green = false;
        let mut attempt = 1_usize;

        while attempt <= max_attempts {
            if !budget.has_budget_remaining() {
                break;
            }
            guard.rollback_now();
            let prompt = build_slice_prompt(
                &unit,
                &target_source,
                secondary_source.as_deref(),
                last_error.as_deref(),
                cfg,
            );
            match call_gemini_generate_content(&api_key, &active_model, &prompt) {
                ApiCallOutcome::QuotaOrRateLimited {
                    model_used, detail, ..
                } => {
                    println!(
                        "    -> [STATION QUOTA] `{model_used}` hit rate/quota cap ({detail}); cooling down station."
                    );
                    cooled_down_models.insert(model_used);
                    break;
                }
                ApiCallOutcome::HardError {
                    model_used, detail, ..
                } => {
                    last_error = Some(format!("API error from {model_used}: {detail}"));
                    attempt += 1;
                }
                ApiCallOutcome::Success {
                    model_used,
                    text,
                    usage,
                } => {
                    budget.record_call_spend(&model_used, usage, &ladder);
                    let _ = budget.save(repo_root);
                    let extracted = extract_fenced_rust_files(&text);

                    let cage_check =
                        if matches!(&unit, AutopilotWorkUnit::Station2ShellQolPolish { .. }) {
                            if extracted.len() != 1 || extracted[0].0 != target_file {
                                Err(format!(
                                    "QOL_CAGE_DENIED: must emit strictly `{target_file}`"
                                ))
                            } else {
                                crate::upstream_qol_scout::verify_station2_qol_leaf_edit(
                                    repo_root,
                                    cfg,
                                    &target_file,
                                    target_source.as_str(),
                                    &extracted[0].1,
                                )
                            }
                        } else {
                            verify_station_write_cage(
                                station,
                                &target_file,
                                Some(target_source.as_str()),
                                &extracted,
                                cfg.forbid_neuter_pronouns_in_comments,
                                allowed_twin,
                            )
                        };
                    if let Err(cage_err) = cage_check {
                        println!("    -> [CAGE REJECTED] {cage_err}");
                        last_error = Some(cage_err);
                        attempt += 1;
                        continue;
                    }

                    if station == StationRole::Station4MasterArchitectSurgeon
                        && let Err(pre_err) =
                            crate::pre_ingest_cartridge::verify_pre_ingest_cartridge_discipline(
                                repo_root, cfg, &extracted,
                            )
                    {
                        println!("    -> [PRE-INGEST CARTRIDGE GOVERNOR REJECTED] {pre_err}");
                        last_error = Some(pre_err);
                        attempt += 1;
                        continue;
                    }

                    let mut write_ok = true;
                    for (rel_p, code) in &extracted {
                        if let Err(e) = guard.stage_file_write(rel_p, code.as_bytes()) {
                            last_error = Some(e);
                            write_ok = false;
                            break;
                        }
                    }
                    if !write_ok {
                        attempt += 1;
                        continue;
                    }

                    if let AutopilotWorkUnit::Station3OutsideWallStressTest {
                        sample_source_file,
                        stress_test_path,
                        ..
                    } = &unit
                    {
                        match verify_station3_stress_test_file(
                            repo_root,
                            cfg,
                            sample_source_file,
                            stress_test_path,
                        ) {
                            StressTestGateOutcome::CompiledAndPassed => {
                                slice_green = true;
                                break;
                            }
                            StressTestGateOutcome::CompileRejected(_diag) => {
                                println!(
                                    "    -> [STATION 3 ONE-STRIKE DELETE] Stress test failed to compile; deleting cleanly."
                                );
                                break;
                            }
                            StressTestGateOutcome::CompiledButExposedBug(diag) => {
                                guard.rollback_now();
                                append_exposed_bug_ticket_for_carbon(
                                    repo_root,
                                    sample_source_file,
                                    &diag,
                                );
                                println!(
                                    "    -> [STATION 3 DEFECT LOGGED] Compiling test exposed runtime bug on `{sample_source_file}`; filed ticket for Carbon!"
                                );
                                break;
                            }
                        }
                    } else {
                        match verify_candidate_slice(repo_root, cfg, &unit) {
                            Ok(()) => {
                                if let AutopilotWorkUnit::StagedRndIntakeBite {
                                    cartridge_id,
                                    bite_id,
                                    ..
                                } = &unit
                                {
                                    let _ = crate::rnd_intake_cartridge::mark_bite_absorbed_and_seal_when_exhausted(
                                        repo_root,
                                        cartridge_id,
                                        bite_id,
                                    );
                                }
                                slice_green = true;
                                break;
                            }
                            Err(diag) => {
                                println!(
                                    "    -> [PHONE-BOOTH GATE REJECTED] Attempt {attempt}/{max_attempts} failed."
                                );
                                last_error = Some(diag);
                                attempt += 1;
                            }
                        }
                    }
                }
            }
        }

        if slice_green {
            guard.commit();
            match &unit {
                AutopilotWorkUnit::BatonTicket { card_id, .. } => {
                    mark_baton_card_closed(repo_root, card_id);
                }
                AutopilotWorkUnit::ShopkeeperSpokePeel { peel, .. } => {
                    invoke_self_subcommand(
                        repo_root,
                        &["ratchet-budget", "--file", &peel.target_file],
                    );
                }
                _ => {}
            }
            budget.slices_sealed_today = budget.slices_sealed_today.saturating_add(1);
            let _ = budget.save(repo_root);
            sealed_this_shift += 1;
            println!("  [SLICE GREEN] `{target_file}` verified & sealed!");
        } else {
            guard.rollback_now();
            reseal_if_configured(repo_root, cfg);
            if matches!(unit, AutopilotWorkUnit::ShopkeeperSpokePeel { .. }) {
                invoke_self_subcommand(repo_root, &["ratchet-budget", "--file", &target_file]);
                println!(
                    "  [ONE-STRIKE BAILOUT] `{target_file}` restored byte-for-byte on first failure; deferred in rotation queue."
                );
            } else {
                println!("  [SLICE ROLLED BACK] `{target_file}` restored byte-for-byte.");
            }
        }
    }

    invoke_self_subcommand(repo_root, &["sync-shoring"]);
    invoke_self_subcommand(repo_root, &["session-report"]);
    invoke_self_subcommand(repo_root, &["sync-scoreboard"]);
    println!(
        "CRAFT-RIG v1.0 FOUR-STATION SHIFT FINISHED: sealed_slices={sealed_this_shift} | spent_today=${:.4}/${:.2}",
        budget.spent_usd_micros_today as f64 / 1_000_000.0,
        budget.daily_cap_usd_micros as f64 / 1_000_000.0
    );
    Ok(())
}
