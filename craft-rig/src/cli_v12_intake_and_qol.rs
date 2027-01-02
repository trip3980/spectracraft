// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! CLI Subcommand Handlers for `CraftRig v1.2.0` Staged Anti-Panic R&D Intake Cartridges, Phased
//! `D4` Bloat-Reduction Sweeps, and Proactive Read-Only Upstream Reference Scouting
//! (`stage-intake`, `next-intake-bite`, `mark-bite-absorbed`, `sweep-exhausted-cartridges`, `scout-upstream`).

use crate::autopilot_runner::collect_repo_rs_sources_lines_and_digests;
use crate::config_and_json::CraftRigRepoConfig;
use crate::rnd_intake_cartridge::{
    INTAKE_CARTRIDGES_DIR_REL, RETIRED_CARTRIDGES_LEDGER_REL, build_next_pending_bite_prompt,
    mark_bite_absorbed_and_seal_when_exhausted, stage_rnd_source_into_intake_cartridge,
    sweep_exhausted_cartridges_on_tidy_pass,
};
use crate::upstream_qol_scout::{
    UPSTREAM_REFERENCE_DIGEST_REL, scout_whitelisted_upstream_and_local_shell,
};
use std::fs;
use std::path::Path;
use std::process::ExitCode;

pub fn try_dispatch_v12_intake_and_qol_subcommand(
    cmd: &str,
    args: &[String],
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> Option<ExitCode> {
    match cmd {
        "scout-upstream" => {
            let offline = args.iter().any(|a| a == "--offline");
            match scout_whitelisted_upstream_and_local_shell(repo_root, cfg, !offline) {
                Ok(digest) => {
                    println!(
                        "CRAFT-RIG v1.2 UPSTREAM & SHELL REFERENCE DIGEST WRITTEN -> `{UPSTREAM_REFERENCE_DIGEST_REL}` (ui_modules={} | qol_leaves={})",
                        digest.existing_ui_module_count,
                        digest.qol_leaves.len()
                    );
                    for r in &digest.upstream_repos {
                        let pin_short = if r.local_pinned_rev.len() >= 8 {
                            &r.local_pinned_rev[..8]
                        } else {
                            r.local_pinned_rev.as_str()
                        };
                        let rem_short = if r.remote_head_rev.len() >= 8 {
                            &r.remote_head_rev[..8]
                        } else {
                            r.remote_head_rev.as_str()
                        };
                        println!(
                            "  [UPSTREAM `{}` ({})] pinned=`{}` | remote_head=`{}` | update_available={} | status={}",
                            r.alias,
                            r.branch,
                            pin_short,
                            rem_short,
                            r.update_available,
                            r.probe_status
                        );
                    }
                    for leaf in &digest.qol_leaves {
                        println!(
                            "  [LOCKED QOL LEAF] `{}` ({} B, enum_variants={}, spine_sha256={})",
                            leaf.rel_path,
                            leaf.prod_bytes,
                            leaf.declared_enum_variant_count,
                            &leaf.command_spine_sha256[..16]
                        );
                    }
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("scout-upstream failed: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "stage-intake" => {
            let Some(src_file) = args
                .windows(2)
                .find(|w| w[0] == "--from")
                .map(|w| w[1].as_str())
            else {
                eprintln!(
                    "usage: craft-rig stage-intake --from <rnd_file.rs> --into <dest_file.rs> [--id <cartridge_id>]"
                );
                return Some(ExitCode::from(1));
            };
            let Some(dest_file) = args
                .windows(2)
                .find(|w| w[0] == "--into")
                .map(|w| w[1].as_str())
            else {
                eprintln!(
                    "usage: craft-rig stage-intake --from <rnd_file.rs> --into <dest_file.rs> [--id <cartridge_id>]"
                );
                return Some(ExitCode::from(1));
            };
            let cid = args
                .windows(2)
                .find(|w| w[0] == "--id")
                .map(|w| w[1].as_str())
                .unwrap_or(src_file);
            let rnd_raw = match fs::read_to_string(repo_root.join(src_file)) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("stage-intake failed reading `{src_file}`: {e}");
                    return Some(ExitCode::from(1));
                }
            };
            match stage_rnd_source_into_intake_cartridge(
                repo_root,
                cid,
                &rnd_raw,
                dest_file,
                cfg.max_cartridge_bytes,
            ) {
                Ok(manifest) => {
                    let rewrites = manifest
                        .bites
                        .iter()
                        .filter(|b| b.disposition.as_str() == "SUPERSEDES_SYMBOL")
                        .count();
                    println!(
                        "CRAFT-RIG v1.2 R&D INTAKE CARTRIDGE STAGED -> `{INTAKE_CARTRIDGES_DIR_REL}/{}/MANIFEST.json` (bites={} | supersedes_existing={rewrites} | state={})",
                        manifest.cartridge_id,
                        manifest.bites.len(),
                        manifest.lifecycle_state.as_str()
                    );
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("stage-intake failed: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "next-intake-bite" => {
            let Some(cid) = args
                .windows(2)
                .find(|w| w[0] == "--id")
                .map(|w| w[1].as_str())
            else {
                eprintln!("usage: craft-rig next-intake-bite --id <cartridge_id>");
                return Some(ExitCode::from(1));
            };
            match build_next_pending_bite_prompt(repo_root, cid) {
                Ok(Some((bite, prompt))) => {
                    println!("NEXT PENDING BITE `{}`:\n{prompt}", bite.bite_id);
                    Some(ExitCode::SUCCESS)
                }
                Ok(None) => {
                    println!(
                        "CRAFT-RIG v1.2 INTAKE CARTRIDGE `{cid}` EXHAUSTED (0 pending bites; queued for phased D4 dead-code sweep)."
                    );
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("next-intake-bite failed: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "mark-bite-absorbed" => {
            let Some(cid) = args
                .windows(2)
                .find(|w| w[0] == "--id")
                .map(|w| w[1].as_str())
            else {
                eprintln!(
                    "usage: craft-rig mark-bite-absorbed --id <cartridge_id> --bite <bite_id>"
                );
                return Some(ExitCode::from(1));
            };
            let Some(bid) = args
                .windows(2)
                .find(|w| w[0] == "--bite")
                .map(|w| w[1].as_str())
            else {
                eprintln!(
                    "usage: craft-rig mark-bite-absorbed --id <cartridge_id> --bite <bite_id>"
                );
                return Some(ExitCode::from(1));
            };
            match mark_bite_absorbed_and_seal_when_exhausted(repo_root, cid, bid) {
                Ok(m) => {
                    let done = m
                        .bites
                        .iter()
                        .filter(|b| {
                            !matches!(
                                b.state,
                                crate::rnd_intake_cartridge::IntakeBiteState::Pending
                            )
                        })
                        .count();
                    println!(
                        "CRAFT-RIG v1.2 BITE `{bid}` VERIFIED ABSORBED ({done}/{} complete | lifecycle={})",
                        m.bites.len(),
                        m.lifecycle_state.as_str()
                    );
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("mark-bite-absorbed rejected: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "sweep-exhausted-cartridges" => {
            let (raw_map, _, _) =
                collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
            match sweep_exhausted_cartridges_on_tidy_pass(repo_root, &raw_map) {
                Ok(retired) => {
                    println!(
                        "CRAFT-RIG v1.2 PHASED D4 BLOAT-REDUCTION SWEEP COMPLETE: retired_cartridges={} -> `{RETIRED_CARTRIDGES_LEDGER_REL}`",
                        retired.len()
                    );
                    for rec in &retired {
                        println!(
                            "  [SWEPT EXHAUSTED CARTRIDGE] `{}` (absorbed_bites={} | live_destinations={:?})",
                            rec.cartridge_id, rec.absorbed_bites_count, rec.destination_files
                        );
                    }
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("sweep-exhausted-cartridges failed: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "reconcile-baton" => {
            let baton_rel = args
                .windows(2)
                .find(|w| w[0] == "--baton")
                .map(|w| w[1].clone())
                .unwrap_or_else(|| crate::baton_reconciler::DEFAULT_BATON_REL_PATH.to_string());
            let requested_bulk_harden = args.iter().any(|a| a == "--refresh-hardening-ledger");
            if requested_bulk_harden {
                let (raw_chk, _, _) =
                    collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
                let cov = crate::deep_logic_audit_ledger::evaluate_deep_audit_coverage(
                    repo_root, &raw_chk, 1,
                );
                if cov.pending_production_files > 0 {
                    eprintln!(
                        "LAW23_BULK_HARDENING_RUBBER_STAMP_REJECTED: {} of {} production modules still await single-file Carbon deep logic falsification (`craft-rig next-deep-audit` -> `record-deep-audit`).",
                        cov.pending_production_files, cov.total_production_files
                    );
                    return Some(ExitCode::from(1));
                }
            }
            let refresh_hardening_ledger = requested_bulk_harden;
            let compiler_verified = args.iter().any(|a| a == "--compiler-verified");
            let mut close_ticket_ids: Vec<String> = Vec::new();
            for w in args.windows(2) {
                if w[0] == "--close-tickets" || w[0] == "--close-ticket" {
                    for part in w[1].split(',') {
                        let clean = part.trim();
                        if !clean.is_empty() && !close_ticket_ids.iter().any(|x| x == clean) {
                            close_ticket_ids.push(clean.to_string());
                        }
                    }
                }
            }
            let opts = crate::baton_reconciler::BatonReconcileOptions {
                baton_rel_path: baton_rel.clone(),
                close_ticket_ids,
                refresh_hardening_ledger,
            };
            match crate::baton_reconciler::reconcile_live_fleet_baton_with_verified_policy(
                repo_root,
                cfg,
                &opts,
                compiler_verified,
            ) {
                Ok(out) => {
                    crate::phase_continuity_and_leg_governor::record_closed_ticket_batch_in_continuity(
                        repo_root,
                        &out.closed_ticket_ids,
                        out.remaining_open_tickets,
                    );
                    println!(
                        "CRAFT-RIG v1.3 BATON RECONCILED -> `{baton_rel}` (files={} | rooms_400l={} | newly_patrolled={} | pruned_stale={} | closed_tickets={} | remaining_open={} | hardened_crates_refreshed={})",
                        out.live_files_indexed,
                        out.total_400l_rooms,
                        out.newly_patrolled_rooms,
                        out.pruned_stale_files,
                        out.closed_ticket_ids.len(),
                        out.remaining_open_tickets,
                        out.hardened_crates_refreshed
                    );
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("reconcile-baton failed: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "compact-patrol" => {
            let refresh_baton = !args.iter().any(|a| a == "--no-baton-refresh");
            match crate::patrol_receipt_compactor::compact_patrol_checkpoints_and_refresh_verified(
                repo_root,
                cfg,
                refresh_baton,
            ) {
                Ok(rep) => {
                    println!(
                        "CRAFT-RIG v1.6 PATROL LEDGER & WORKSPACE BLOAT COMPACTED -> `{}` (tickets_folded={} | fixes_folded={} | total_archived={} | stale_reports_pruned={} | closed_baton_cards_pruned={} | bloat_paths_swept={} | unread_rooms={})",
                        rep.ledger_rel_path,
                        rep.newly_compacted_ticket_files,
                        rep.newly_compacted_fix_files,
                        rep.total_archived_receipts,
                        rep.stale_or_deleted_block_reports_pruned,
                        rep.pruned_closed_baton_cards,
                        rep.swept_orphan_bloat_paths,
                        rep.unread_400_line_rooms
                    );
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("compact-patrol failed: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "audit-ignition" => {
            let enforce = args.iter().any(|a| a == "--enforce");
            let rep = crate::discipline_compiler::audit_ignition_boot_cards(
                repo_root,
                crate::discipline_compiler::MAX_IGNITION_BOOT_CARD_BYTES,
            );
            println!(
                "CRAFT-RIG v1.6 LAW-18 IGNITION BOOT-CARD & LIGHTER-MODEL QUARANTINE AUDIT: {}",
                rep.short_status_line()
            );
            if enforce && !rep.is_clean() {
                Some(ExitCode::from(1))
            } else {
                Some(ExitCode::SUCCESS)
            }
        }
        "verify-cassette" => {
            let require_triad = args.iter().any(|a| a == "--require-math-triad");
            let prompt_arg = args
                .windows(2)
                .find(|w| w[0] == "--prompt")
                .map(|w| std::path::PathBuf::from(&w[1]))
                .or_else(|| {
                    crate::prompt_cassette_interceptor::discover_oversized_inbox_prompt(
                        repo_root, 1,
                    )
                });
            let Some(prompt_path) = prompt_arg else {
                eprintln!(
                    "verify-cassette requires `--prompt <path>` or a staged `.aistudio/*.md` file"
                );
                return Some(ExitCode::from(1));
            };
            match crate::cassette_preflight_linter::verify_cassette_preflight(
                repo_root,
                cfg,
                &prompt_path,
                require_triad,
            ) {
                Ok(rep) => {
                    let verdict = if rep.is_clean() { "CLEAN" } else { "FAILED" };
                    println!(
                        "CRAFT-RIG v1.6 LAW-19 PRE-FLIGHT CASSETTE AUDIT (`{}`): {verdict} (ops={} | bites={} | domain_rs={} | math_spec={} | test_proof={} | errors={})",
                        rep.prompt_name,
                        rep.total_operations,
                        rep.total_bites,
                        rep.touches_domain_rs,
                        rep.updates_math_spec,
                        rep.includes_test_proof,
                        rep.errors.len()
                    );
                    for adv in &rep.advisories {
                        println!("  [TRIAD ADVISORY] {adv}");
                    }
                    for err in &rep.errors {
                        eprintln!("  [CASSETTE ERROR] {err}");
                    }
                    if rep.is_clean() {
                        Some(ExitCode::SUCCESS)
                    } else {
                        Some(ExitCode::from(1))
                    }
                }
                Err(err) => {
                    eprintln!("verify-cassette failed: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "onboard" => {
            let apply_now = args.iter().any(|a| a == "--apply");
            if !apply_now {
                let plan =
                    crate::onboarding_and_workspace_diet::plan_agnostic_onboarding_optimizations(
                        repo_root, cfg,
                    );
                print!(
                    "{}",
                    crate::onboarding_and_workspace_diet::render_pre_optimization_advisory_prompt(
                        &plan
                    )
                );
                Some(ExitCode::SUCCESS)
            } else {
                match crate::onboarding_and_workspace_diet::apply_agnostic_onboarding_optimizations(
                    repo_root, cfg, "",
                ) {
                    Ok(out) => {
                        print!("{}", out.welcome_prompt);
                        Some(ExitCode::SUCCESS)
                    }
                    Err(err) => {
                        eprintln!("craft-rig onboard --apply failed: {err}");
                        Some(ExitCode::from(1))
                    }
                }
            }
        }
        "emit-rnd-snapshot" => {
            match crate::greenfield_bootstrap::emit_rnd_repo_snapshot(repo_root, cfg) {
                Ok(snap) => {
                    println!(
                        "CRAFT-RIG v1.6 LAW-19 GITHUB R&D SNAPSHOT WRITTEN -> `{}` (files={} | lines={} | near_24kib={} | bytes={} | rs_tree={})",
                        snap.snapshot_rel,
                        snap.total_rs_files,
                        snap.total_rs_lines,
                        snap.near_ceiling_count,
                        snap.snapshot_bytes,
                        &snap.rs_tree_merkle_sha256[..16]
                    );
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("emit-rnd-snapshot failed: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "continuity" | "leg-checkpoint" => {
            let note = if cmd == "leg-checkpoint" {
                args.windows(2)
                    .find(|w| w[0] == "--summary" || w[0] == "--note")
                    .map(|w| w[1].as_str())
            } else {
                None
            };
            match crate::phase_continuity_and_leg_governor::seed_or_refresh_continuity_baton_for_repo(
                repo_root, cfg, note,
            ) {
                Ok((ledger, scan)) => {
                    println!(
                        "========================================================================\nCRAFT-RIG v1.6 LAW-22 ZERO-AMNESIA CONTINUITY & BREATHING-ROOM LEG BATON\n========================================================================"
                    );
                    print!(
                        "{}",
                        crate::phase_continuity_and_leg_governor::render_zero_amnesia_continuity_box(
                            &ledger, &scan
                        )
                    );
                    println!(
                        "BATON LEDGER     : `{}`\n========================================================================",
                        crate::phase_continuity_and_leg_governor::CONTINUITY_BATON_REL
                    );
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("{cmd} failed: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "next-deep-audit" | "record-deep-audit" | "deep-audit-status" => {
            match crate::deep_logic_audit_ledger::execute_deep_audit_cli_subcommand(
                cmd, args, repo_root, cfg,
            ) {
                Ok(msg) => {
                    print!("{msg}");
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("{cmd} rejected: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "odometer" | "blind-spots" | "salt-mine" | "three-ring" => {
            match crate::adversarial_smoke_and_odometer::execute_law25_cli_subcommand(
                cmd, args, repo_root, cfg,
            ) {
                Ok(msg) => {
                    print!("{msg}");
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("{cmd} failed: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        _ => None,
    }
}
