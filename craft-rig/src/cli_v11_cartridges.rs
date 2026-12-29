// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! CLI Subcommand Handlers for `CraftRig v1.1.0` Pre-Ingest Cartridge & Attention-Page Governance
//! (`audit-cartridges`, `plan-ingest`, `shard-assets`).

use crate::autopilot_runner::collect_repo_rs_sources_lines_and_digests;
use crate::config_and_json::CraftRigRepoConfig;
use crate::pre_ingest_cartridge::{
    ARCHITECTURE_SLOTS_REL, CARTRIDGE_AUDIT_REL, audit_workspace_cartridges,
    parse_asset_bank_shard_specs, plan_pre_ingest_architecture, save_pre_ingest_blueprint,
    shard_configured_asset_banks, write_cartridge_audit_report,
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
        _ => None,
    }
}
