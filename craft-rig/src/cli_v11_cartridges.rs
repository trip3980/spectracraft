// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! CLI Subcommand Handlers for `CraftRig v1.1.0` Pre-Ingest Cartridge & Attention-Page Governance
//! (`audit-cartridges`, `plan-ingest`, `shard-assets`).

use crate::autopilot_runner::collect_repo_rs_sources_lines_and_digests;
use crate::challenge_comparator::{
    CHALLENGE_COMPARATOR_LOCK_REL, build_sealed_challenge_snapshot, load_sealed_challenge_lock,
    save_sealed_challenge_lock, verify_workspace_against_sealed_challenge,
};
use crate::config_and_json::CraftRigRepoConfig;
use crate::pre_ingest_cartridge::{
    ARCHITECTURE_SLOTS_REL, CARTRIDGE_AUDIT_REL, audit_workspace_cartridges,
    parse_asset_bank_shard_specs, plan_pre_ingest_architecture, save_pre_ingest_blueprint,
    shard_configured_asset_banks, write_cartridge_audit_report,
};
use crate::rock_pile_strata::{
    ROCK_PILE_STRATA_REL, classify_workspace_rock_pile_strata, write_rock_pile_strata_report,
};
use std::path::Path;
use std::process::ExitCode;

pub fn try_dispatch_v11_cartridge_subcommand(
    cmd: &str,
    args: &[String],
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> Option<ExitCode> {
    match cmd {
        "audit-cartridges" => {
            let (raw_map, _, _) =
                collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
            let audit = audit_workspace_cartridges(&raw_map, cfg);
            if let Err(err) = write_cartridge_audit_report(repo_root, &audit) {
                eprintln!("audit-cartridges failed writing report: {err}");
                return Some(ExitCode::from(1));
            }
            println!(
                "CRAFT-RIG v1.1 CARTRIDGE & ATTENTION-PAGE AUDIT: scanned={} | max_page={} B (~{} tok) | compliant={} | stealth_byte_monoliths={} | oversized={} | mixed_role_violations={} -> `{CARTRIDGE_AUDIT_REL}`",
                audit.total_scanned_files,
                audit.max_cartridge_bytes,
                audit.max_cartridge_bytes.div_ceil(4),
                audit.compliant_cartridges,
                audit.stealth_byte_monoliths.len(),
                audit.oversized_cartridges.len(),
                audit.mixed_role_violations.len(),
            );
            for m in audit.stealth_byte_monoliths.iter().take(10) {
                println!(
                    "  [STEALTH BYTE MONOLITH] `{}` ({} B / ~{} tok in {} lines; role={})",
                    m.rel_path,
                    m.prod_bytes,
                    m.estimated_prod_tokens,
                    m.total_lines,
                    m.role.as_str()
                );
            }
            for m in audit.mixed_role_violations.iter().take(10) {
                println!(
                    "  [MIXED-ROLE VIOLATION] `{}` ({} B, const_table={} B, embedded_asset={}, pub_fn={}, &mut={})",
                    m.rel_path,
                    m.prod_bytes,
                    m.const_table_bytes,
                    m.has_embedded_asset_macro,
                    m.pub_fn_count,
                    m.mut_ref_count
                );
            }
            Some(ExitCode::SUCCESS)
        }
        "plan-ingest" => {
            let domain_dir = args
                .windows(2)
                .find(|w| w[0] == "--domain")
                .map(|w| w[1].as_str())
                .unwrap_or("crates/domain/src/cartridges");
            let prompt_text = args
                .windows(2)
                .find(|w| w[0] == "--prompt")
                .map(|w| w[1].as_str())
                .unwrap_or("data catalog bank and stateless solver kernel");
            let bp = plan_pre_ingest_architecture(domain_dir, prompt_text, cfg.max_cartridge_bytes);
            if let Err(err) = save_pre_ingest_blueprint(repo_root, &bp) {
                eprintln!("plan-ingest failed saving `{ARCHITECTURE_SLOTS_REL}`: {err}");
                return Some(ExitCode::from(1));
            }
            println!(
                "CRAFT-RIG v1.1 PRE-INGEST ARCHITECTURE LOCKED -> `{ARCHITECTURE_SLOTS_REL}` (domain=`{}`)",
                bp.domain_dir
            );
            println!(
                "  [Phase A — Frozen Socket Spine] `{}` (<= {} lines, <= {} B)",
                bp.phase_a_spine_path, bp.phase_a_max_lines, bp.phase_a_max_bytes
            );
            for slot in &bp.phase_b_leaf_slots {
                println!(
                    "  [Phase B — {}] `{}` (<= {} B, sibling_writes_forbidden={})",
                    slot.assigned_role.as_str(),
                    slot.target_rel_path,
                    slot.max_bytes,
                    slot.sibling_mutation_forbidden
                );
            }
            Some(ExitCode::SUCCESS)
        }
        "shard-assets" => {
            let specs = parse_asset_bank_shard_specs(&cfg.asset_bank_shards);
            if specs.is_empty() {
                println!(
                    "CRAFT-RIG v1.1 SHARD-ASSETS: 0 `asset_bank_shards` configured in `craft-rig.json`."
                );
                return Some(ExitCode::SUCCESS);
            }
            match shard_configured_asset_banks(repo_root, &specs, cfg.max_cartridge_bytes) {
                Ok(receipts) => {
                    for rec in &receipts {
                        println!(
                            "CRAFT-RIG v1.1 ASSET BANK SHARDED: `{}` -> `{}/INDEX.json` ({} entries across {} cartridges, max_shard={} B, sha256={})",
                            rec.source_json_rel,
                            rec.output_dir_rel,
                            rec.total_entries,
                            rec.shard_files_written,
                            rec.max_shard_bytes_observed,
                            &rec.canonical_entries_sha256[..16]
                        );
                    }
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("CRAFT-RIG v1.1 SHARD-ASSETS FAILED: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "lock-challenge" => {
            let (raw_map, _, _) =
                collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
            let snap = build_sealed_challenge_snapshot(&raw_map);
            if let Err(err) = save_sealed_challenge_lock(repo_root, &snap) {
                eprintln!("lock-challenge failed: {err}");
                return Some(ExitCode::from(1));
            }
            println!(
                "CRAFT-RIG v1.6 SEALED CHALLENGE LOCKED -> `{CHALLENGE_COMPARATOR_LOCK_REL}` (modules={} | pub_contracts={} | inline_assertions={} | escape_ratchet={} | seal={})",
                snap.total_modules,
                snap.total_pub_signatures,
                snap.total_inline_assertions,
                snap.total_escape_hatches,
                &snap.challenge_seal_sha256[..16]
            );
            Some(ExitCode::SUCCESS)
        }
        "verify-challenge" => {
            let allow_evolution = args.iter().any(|a| a == "--allow-contract-evolution");
            let locked = match load_sealed_challenge_lock(repo_root) {
                Ok(l) => l,
                Err(err) => {
                    eprintln!("verify-challenge failed loading seal: {err}");
                    return Some(ExitCode::from(1));
                }
            };
            let (raw_map, _, _) =
                collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
            let verdict =
                verify_workspace_against_sealed_challenge(&locked, &raw_map, allow_evolution);
            if verdict.is_clean() {
                println!(
                    "CRAFT-RIG v1.6 SEALED CHALLENGE VERIFIED GREEN: modules={} | pub_contracts={} (+{} additive) | escape_hatches_eliminated={}",
                    verdict.checked_modules,
                    verdict.checked_pub_signatures,
                    verdict.added_pub_signatures,
                    verdict.ratcheted_down_escapes
                );
                Some(ExitCode::SUCCESS)
            } else {
                eprintln!(
                    "CRAFT-RIG v1.6 SEALED CHALLENGE REJECTED ({} violation(s)):",
                    verdict.violations.len()
                );
                for v in verdict.violations.iter().take(20) {
                    eprintln!("  [{}] `{}` — {}", v.kind, v.rel_path, v.detail);
                }
                Some(ExitCode::from(1))
            }
        }
        "audit-strata" => {
            let (raw_map, _, _) =
                collect_repo_rs_sources_lines_and_digests(repo_root, &cfg.scan_roots);
            let report = classify_workspace_rock_pile_strata(&raw_map);
            if let Err(err) = write_rock_pile_strata_report(repo_root, &report) {
                eprintln!("audit-strata failed writing report: {err}");
                return Some(ExitCode::from(1));
            }
            println!(
                "CRAFT-RIG v1.6 ROCK-PILE DEPENDENCY STRATA -> `{ROCK_PILE_STRATA_REL}` (modules={} | L0_Core={} | L1_Spine={} | L2_Bridge={} | Top_OuterRim={})",
                report.total_modules,
                report.l0_core_count,
                report.l1_spine_count,
                report.l2_bridge_count,
                report.top_outer_rim_count
            );
            Some(ExitCode::SUCCESS)
        }
        _ => None,
    }
}
