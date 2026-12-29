// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! CLI Subcommand Handlers for `CraftRig v1.0.0` Structural Shoring, X-Ray Blueprints, Four-Station
//! Assignment Preview, and Single-Crate `--lib` Phone-Booth Verification.

use crate::autopilot_runner::{
    collect_repo_rs_sources_lines_and_digests, run_single_crate_phone_booth_gate,
    select_work_unit_for_station,
};
use crate::code_token_lock::{StationRole, station_for_model_id};
use crate::config_and_json::CraftRigRepoConfig;
use crate::structural_shoring::{
    SHORED_ROOMS_REL, XRAY_BLUEPRINTS_REL, analyze_workspace_structural_shoring,
    write_shored_rooms_and_xray_blueprints,
};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::ExitCode;

pub fn try_dispatch_v10_station_subcommand(
    cmd: &str,
    args: &[String],
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> Option<ExitCode> {
    match cmd {
        "sync-shoring" | "xray-blueprints" => {
            let (raw_map, _, _) =
                collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
            let rep = analyze_workspace_structural_shoring(
                &raw_map,
                &cfg.twin_mirror_pairs,
                cfg.soft_warn_lines,
                cfg.forbid_neuter_pronouns_in_comments,
            );
            match write_shored_rooms_and_xray_blueprints(repo_root, &rep) {
                Ok((certified_cnt, red_cnt)) => {
                    println!(
                        "CRAFT-RIG v1.0 STRUCTURAL SHORING & X-RAY BLUEPRINTS SYNCED: scanned={} | clean_<={}L={} | certified_sound_>{}L={certified_cnt} | red_stateful_monoliths={red_cnt} | green_shored_rooms={} | twin_diffs={} -> `{SHORED_ROOMS_REL}` + `{XRAY_BLUEPRINTS_REL}`",
                        rep.total_scanned_files,
                        cfg.soft_warn_lines,
                        rep.clean_under_ceiling_count,
                        cfg.soft_warn_lines,
                        rep.green_shored_rooms.len(),
                        rep.twin_diff_blueprints.len()
                    );
                    for m in &rep.red_tagged_stateful_monoliths {
                        println!(
                            "  [RED STATEFUL MONOLITH -> STATION 4 CARBON ONLY] `{}` (prod={}L, test={}L, mut_self={}, callers={}) :: {}",
                            m.rel_path,
                            m.prod_lines,
                            m.inline_test_lines,
                            m.mut_self_count,
                            m.downstream_caller_files,
                            m.outside_in_blueprint_hint
                        );
                    }
                    Some(ExitCode::SUCCESS)
                }
                Err(e) => {
                    eprintln!("sync-shoring failed: {e}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "station-plan" => {
            let model_filter = args
                .windows(2)
                .find(|w| w[0] == "--model")
                .map(|w| w[1].as_str());
            let stations = if let Some(m) = model_filter {
                let role = StationRole::parse_flag(m).unwrap_or_else(|| station_for_model_id(m));
                vec![(m.to_string(), role)]
            } else {
                vec![
                    (
                        "gemini-4-hydrogen".to_string(),
                        StationRole::Station1XRayScout,
                    ),
                    (
                        "gemini-helium".to_string(),
                        StationRole::Station2CagedDocClerk,
                    ),
                    (
                        "gemini-4-neon".to_string(),
                        StationRole::Station3OutsideWallStressTester,
                    ),
                    (
                        "gemini-4-carbon".to_string(),
                        StationRole::Station4MasterArchitectSurgeon,
                    ),
                ]
            };
            println!("========================================================================");
            println!(
                "CRAFT-RIG v1.0 FOUR-STATION FACTORY PLAN (project=`{}`)",
                cfg.project_name
            );
            for (label, role) in stations {
                let next_u = select_work_unit_for_station(repo_root, cfg, role, &BTreeSet::new())
                    .map(|(u, _)| u);
                println!(
                    "  [Station {} — {} (`{label}`)] -> {:?}",
                    role.station_number(),
                    role.canonical_label(),
                    next_u
                );
            }
            println!("========================================================================");
            Some(ExitCode::SUCCESS)
        }
        "phone-booth-check" => {
            let Some(target_file) = args
                .windows(2)
                .find(|w| w[0] == "--file")
                .map(|w| w[1].as_str())
            else {
                eprintln!("usage: craft-rig phone-booth-check --file <rel_path_to_rs>");
                return Some(ExitCode::from(1));
            };
            match run_single_crate_phone_booth_gate(repo_root, cfg, target_file) {
                Ok(msg) => {
                    println!("CRAFT-RIG v1.0 {msg}");
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("PHONE_BOOTH_REJECTED: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        _ => None,
    }
}
