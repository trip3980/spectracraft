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
        _ => None,
    }
}
