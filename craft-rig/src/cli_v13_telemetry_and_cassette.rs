// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.4.0` CLI Subcommands, Monitored Streaming Subprocess Tee, Passive Shift-Entry
//! Sweep, and End-of-Shift Read-Only Menu Slot `[7]` Builder (`<= 24 KiB`).

use crate::brand_migrator::reseal_workspace_hash_chains;
use crate::config_and_json::CraftRigRepoConfig;
use crate::container_diet::{augmented_path_with_cargo_bin, read_linux_memory_and_cgroup_headroom};
use crate::discipline_compiler::discover_discipline_archaeology;
pub use crate::friction_report_renderer::build_menu_slot_7_friction_entry;
use crate::friction_report_renderer::generate_readonly_rig_refinement_report;
use crate::friction_telemetry::{
    ByteCliffZone, FrictionReceipt, RIG_REFINEMENT_REPORT_REL, begin_in_flight_gate_marker,
    check_passive_wrapper_stall_between_calls, clear_in_flight_gate_marker,
    cluster_receipts_by_engineering_drag, evaluate_and_persist_ticket_progress,
    extract_rustc_diagnostic_summary, inspect_rs_file_geometry, is_benign_command_outcome,
    load_all_friction_receipts, lookup_dormant_known_pattern, now_epoch_secs, read_host_boot_id,
    reap_orphaned_in_flight_marker, resolve_active_ticket_and_unlock_tuple,
    write_atomic_friction_receipt,
};
use crate::master_completion_ledger::write_oracle_lock_file;
use crate::prompt_cassette_interceptor::{
    discover_oversized_inbox_prompt, slice_and_reconcile_prompt_cassette,
};
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::thread;
use std::time::Instant;

const MAX_CAPTURED_DIAGNOSTIC_BYTES: usize = 16_384;

pub fn run_passive_shift_entry_sweep(repo_root: &Path, cfg: &CraftRigRepoConfig, cmd: &str) {
    let boot_id = read_host_boot_id();
    if let Some(reaped) = reap_orphaned_in_flight_marker(repo_root, &boot_id) {
        println!(
            "  [CRAFT-RIG TELEMETRY] Reaped orphaned pre-gate marker -> logged `{}` receipt (seq #{}, ticket=`{}`)",
            reaped.kind, reaped.seq, reaped.ticket_id
        );
    }
    if matches!(cmd, "status" | "session-start" | "next-bite") {
        check_passive_wrapper_stall_between_calls(repo_root, cfg);
        if let Some(inbox_prompt) =
            discover_oversized_inbox_prompt(repo_root, cfg.max_cartridge_bytes)
            && let Ok(raw) = fs::read_to_string(&inbox_prompt)
        {
            let name = inbox_prompt
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("inbox_prompt.md");
            let plan =
                slice_and_reconcile_prompt_cassette(repo_root, name, &raw, cfg.max_cartridge_bytes);
            if let Some(next_idx) = plan.first_pending_bite_index
                && let Some(bite) = plan.bites.get(next_idx)
            {
                println!(
                    "  [CASSETTE INTERCEPTOR] Oversized prompt `{name}` ({} B) reconciled against live disk: {}/{} bite(s) complete -> NEXT `{}` (`craft-rig cassette-next`)",
                    plan.prompt_bytes,
                    plan.completed_bites,
                    plan.bites.len(),
                    bite.bite_id
                );
            }
        }
    }
}

pub fn run_monitored_streaming_gate(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    gate_label: &str,
    program: &str,
    cmd_args: &[String],
    target_dir: Option<&Path>,
) -> Result<(), String> {
    let mem_before = read_linux_memory_and_cgroup_headroom();
    let cmd_display = format!("{program} {}", cmd_args.join(" "));
    println!(
        "  [GATE START] {gate_label} | MemAvail={:.0} MiB | Shmem={:.0} MiB -> `{cmd_display}`",
        mem_before.effective_avail_mib, mem_before.shmem_mib
    );
    let _ = io::stdout().flush();

    let (ticket_id, unlock_tuple, hazard_file) =
        resolve_active_ticket_and_unlock_tuple(repo_root, cfg);
    let _ = begin_in_flight_gate_marker(
        repo_root,
        &read_host_boot_id(),
        &ticket_id,
        "",
        gate_label,
        &cmd_display,
        mem_before.effective_avail_mib.max(0.0) as usize,
        mem_before.shmem_mib.max(0.0) as usize,
        &unlock_tuple,
    );

    let started = Instant::now();
    let mut cmd = Command::new(program);
    cmd.current_dir(repo_root)
        .args(cmd_args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(aug_path) = augmented_path_with_cargo_bin() {
        cmd.env("PATH", aug_path);
    }
    if let Some(tdir) = target_dir {
        let jobs = if mem_before.effective_avail_mib >= 2400.0 {
            "2"
        } else {
            "1"
        };
        cmd.env("CARGO_INCREMENTAL", "0")
            .env("CARGO_BUILD_JOBS", jobs)
            .env("CARGO_NET_GIT_FETCH_WITH_CLI", "true")
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .env("CARGO_PROFILE_TEST_DEBUG", "0")
            .env("CARGO_TARGET_DIR", tdir);
    }
    let _ = crate::command_hygiene_and_toolchain_diet::evacuate_tmp_rustup_onto_var_tmp(
        mem_before.total_mib,
        Path::new(crate::command_hygiene_and_toolchain_diet::TMP_RAM_RUSTUP_ROOT),
        Path::new(crate::command_hygiene_and_toolchain_diet::DEFAULT_DISK_RUSTUP_ROOT),
    );
    let (cargo_home_ov, rustup_home_ov, _) =
        crate::command_hygiene_and_toolchain_diet::resolve_safe_disk_backed_toolchain_homes(
            std::env::var("CARGO_HOME").ok().as_deref(),
            std::env::var("RUSTUP_HOME").ok().as_deref(),
            mem_before.total_mib,
            Path::new("/var/tmp"),
        );
    if let Some(ch) = &cargo_home_ov {
        let _ = crate::command_hygiene_and_toolchain_diet::heal_torn_cargo_registry_src_dirs(ch);
        cmd.env("CARGO_HOME", ch);
    }
    if let Some(rh) = &rustup_home_ov {
        cmd.env("RUSTUP_HOME", rh);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            clear_in_flight_gate_marker(repo_root);
            return Err(format!("{gate_label}: failed spawning `{program}`: {e}"));
        }
    };

    let child_out = child.stdout.take();
    let child_err = child.stderr.take();
    let (captured_out, captured_err) = thread::scope(|s| {
        let out_h = s.spawn(move || {
            let mut cap = String::new();
            if let Some(pipe) = child_out {
                for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                    println!("{line}");
                    if cap.len() < MAX_CAPTURED_DIAGNOSTIC_BYTES {
                        cap.push_str(&line);
                        cap.push('\n');
                    }
                }
            }
            cap
        });
        let err_h = s.spawn(move || {
            let mut cap = String::new();
            if let Some(pipe) = child_err {
                for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                    eprintln!("{line}");
                    if cap.len() < MAX_CAPTURED_DIAGNOSTIC_BYTES {
                        cap.push_str(&line);
                        cap.push('\n');
                    }
                }
            }
            cap
        });
        (
            out_h.join().unwrap_or_default(),
            err_h.join().unwrap_or_default(),
        )
    });

    let status = match child.wait() {
        Ok(st) => st,
        Err(e) => {
            clear_in_flight_gate_marker(repo_root);
            return Err(format!("{gate_label}: failed waiting on `{program}`: {e}"));
        }
    };
    clear_in_flight_gate_marker(repo_root);

    let elapsed = started.elapsed().as_secs();
    let mem_after = read_linux_memory_and_cgroup_headroom();
    let tok_key = unlock_tuple
        .strip_prefix("tok=")
        .and_then(|s| s.split("::").next())
        .unwrap_or(&unlock_tuple);

    if status.success() {
        let _ = evaluate_and_persist_ticket_progress(repo_root, &ticket_id, tok_key, true, 0, "");
        println!(
            "  [GATE PASS]  {gate_label} ({elapsed}s | MemAvail={:.0} MiB | Shmem={:.0} MiB)",
            mem_after.effective_avail_mib, mem_after.shmem_mib
        );
        let _ = io::stdout().flush();
        return Ok(());
    }

    let exit_opt = status.code();
    if !is_benign_command_outcome(program, cmd_args, exit_opt, gate_label) {
        let combined = format!("{captured_err}\n{captured_out}");
        let fallback = format!("{gate_label} exited status={status}");
        let summary = extract_rustc_diagnostic_summary(&combined, &fallback);
        let verdict = evaluate_and_persist_ticket_progress(
            repo_root,
            &ticket_id,
            tok_key,
            false,
            summary.error_count,
            &summary.fp_strict_hex,
        );
        let explicit_rs = extract_first_rs_path(&combined);
        let explicit_rs_matched = explicit_rs.is_some();
        let referenced_file = explicit_rs
            .and_then(|rel| {
                fs::read_to_string(repo_root.join(&rel))
                    .ok()
                    .map(|src| inspect_rs_file_geometry(&rel, &src))
            })
            .unwrap_or(hazard_file);

        let classified_non_oom =
            crate::command_hygiene_and_toolchain_diet::classify_non_oom_gate_failure_kind(
                &combined,
                explicit_rs_matched,
                referenced_file.cliff_zone != ByteCliffZone::GreenSafe,
            );
        if classified_non_oom == "TORN_CARGO_REGISTRY_SRC"
            && let Some(ch) = cargo_home_ov.clone().or_else(|| {
                std::env::var("CARGO_HOME")
                    .ok()
                    .map(std::path::PathBuf::from)
            })
        {
            let _ =
                crate::command_hygiene_and_toolchain_diet::heal_torn_cargo_registry_src_dirs(&ch);
        }
        let base_kind = if exit_opt == Some(137) || exit_opt.is_none() {
            "SUBPROCESS_SIGNAL_OR_OOM".to_string()
        } else {
            classified_non_oom.to_string()
        };
        let final_kind = verdict.kind_override.unwrap_or(base_kind);
        let probe_text = format!("{final_kind} {}", summary.primary_line);
        let (matched_id, is_reg, defense, opt_hint) = match lookup_dormant_known_pattern(
            repo_root,
            &summary.fp_strict_hex,
            &summary.fp_coarse_hex,
            &probe_text,
        ) {
            Some((kp, reg)) => (
                kp.pattern_id,
                reg,
                kp.stage2_defense_class,
                Some(kp.jit_remedy_hint),
            ),
            None => (
                "UNCATALOGED".to_string(),
                false,
                if referenced_file.cliff_zone != ByteCliffZone::GreenSafe {
                    "TIER1_ATOMIC_LEAF_PEEL".to_string()
                } else {
                    "PER_TICKET_CIRCUIT_BREAKER_WATCH".to_string()
                },
                None,
            ),
        };
        if let Some(hint) = opt_hint {
            println!("  [DORMANT REGISTRY HINT `{matched_id}`] {hint}");
        }
        let _ = write_atomic_friction_receipt(
            repo_root,
            FrictionReceipt {
                seq: 0,
                epoch_secs: now_epoch_secs(),
                kind: final_kind,
                ticket_id,
                cassette_bite_id: String::new(),
                target_file: referenced_file.rel_path,
                target_bytes: referenced_file.total_bytes,
                target_lines: referenced_file.total_lines,
                byte_cliff_zone: referenced_file.cliff_zone.as_str().to_string(),
                import_fan_out: referenced_file.import_fan_out,
                command_summary: cmd_display,
                exit_code: exit_opt.unwrap_or(137),
                wasted_wall_secs: elapsed,
                mem_avail_mib: mem_after.effective_avail_mib.max(0.0) as usize,
                shmem_tmp_mib: mem_after.shmem_mib.max(0.0) as usize,
                container_reset: false,
                non_progress_strikes: verdict.non_progress_strikes,
                stage2_breaker_advisory: verdict.breaker_advisory,
                unlock_tuple,
                fp_strict_hex: summary.fp_strict_hex,
                fp_coarse_hex: summary.fp_coarse_hex,
                strict_template: summary.strict_template,
                coarse_template: summary.coarse_template,
                primary_diagnostic: summary.primary_line,
                matched_pattern_id: matched_id,
                known_pattern_regression: is_reg,
                recommended_defense: defense,
            },
        );
    }

    let _ = io::stdout().flush();
    let _ = io::stderr().flush();
    Err(format!(
        "{gate_label} FAILED after {elapsed}s (status={status}, MemAvail={:.0} MiB, Shmem={:.0} MiB)",
        mem_after.effective_avail_mib, mem_after.shmem_mib
    ))
}

fn extract_first_rs_path(output: &str) -> Option<String> {
    for line in output.lines() {
        if let Some(arrow) = line.find("--> ") {
            let after = line[arrow + 4..].trim();
            if let Some(rs_idx) = after.find(".rs:") {
                return Some(
                    after[..rs_idx + 3]
                        .trim_start_matches("./")
                        .replace('\\', "/"),
                );
            }
        }
    }
    None
}

pub fn try_dispatch_v13_telemetry_and_cassette_subcommand(
    cmd: &str,
    args: &[String],
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> Option<ExitCode> {
    match cmd {
        "autopilot-shift" => Some(
            match crate::autopilot_runner::run_cli_autopilot_shift(repo_root, cfg, args) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("autopilot-shift error: {e}");
                    ExitCode::from(1)
                }
            },
        ),
        "lock-oracle" => Some(
            match write_oracle_lock_file(repo_root, &cfg.oracle_anchor_files) {
                Ok(sha) => {
                    println!("CRAFT-RIG v1.4 ORACLE LOCKED: {sha}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("lock-oracle failed: {e}");
                    ExitCode::from(1)
                }
            },
        ),
        "reseal-hashes" => {
            let mono_dir = args
                .windows(2)
                .find(|w| w[0] == "--mono-dir")
                .map(|w| w[1].as_str())
                .unwrap_or(cfg.source_manifest_crate_dir.as_str());
            let baseline_rel = if !cfg.repeatability_baseline_rel.is_empty() {
                cfg.repeatability_baseline_rel.clone()
            } else {
                format!("{mono_dir}/source-qualification/baseline-repeatability-v1.json")
            };
            Some(
                match reseal_workspace_hash_chains(
                    repo_root,
                    mono_dir,
                    &baseline_rel,
                    &cfg.state_ratchet_rel,
                ) {
                    Ok((sm_cnt, st_cnt)) => {
                        let patrol_note = crate::patrol_receipt_compactor::compact_patrol_checkpoints_and_refresh_verified(
                            repo_root, cfg, true,
                        )
                        .map(|r| format!(" | patrol_archived={} (unread={})", r.total_archived_receipts, r.unread_400_line_rooms))
                        .unwrap_or_default();
                        let oracle_sha =
                            write_oracle_lock_file(repo_root, &cfg.oracle_anchor_files)
                                .unwrap_or_default();
                        println!(
                            "CRAFT-RIG v1.6 RESEAL-HASHES GREEN: SOURCE-SHA256.json entries={sm_cnt} | STATE.json hashes={st_cnt}{patrol_note} | oracle_lock={}",
                            &oracle_sha[..16.min(oracle_sha.len())]
                        );
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("reseal-hashes error: {e}");
                        ExitCode::from(1)
                    }
                },
            )
        }
        "discover-discipline" => {
            let disc = discover_discipline_archaeology(repo_root);
            println!(
                "CRAFT-RIG ARCHAEOLOGICAL DISCIPLINE SCAN : {} — {}",
                disc.inferred_cartridge.profile_id, disc.inferred_cartridge.philosophy_summary
            );
            for q in &disc.socratic_calibration_questions {
                println!("  * {q}");
            }
            Some(ExitCode::SUCCESS)
        }
        "log-friction" => {
            let kind_raw = args
                .windows(2)
                .find(|w| w[0] == "--kind")
                .map(|w| w[1].as_str())
                .unwrap_or("OUTER_UI_TOOL_FAILURE");
            let file_rel = args
                .windows(2)
                .find(|w| w[0] == "--file")
                .map(|w| w[1].as_str())
                .unwrap_or("NONE");
            let detail = args
                .windows(2)
                .find(|w| w[0] == "--detail")
                .map(|w| w[1].as_str())
                .unwrap_or(kind_raw);
            let (auto_ticket, unlock_tuple, fallback_geom) =
                resolve_active_ticket_and_unlock_tuple(repo_root, cfg);
            let ticket_id = args
                .windows(2)
                .find(|w| w[0] == "--ticket")
                .map(|w| w[1].clone())
                .unwrap_or(auto_ticket);
            let geom = if file_rel != "NONE"
                && let Ok(src) = fs::read_to_string(repo_root.join(file_rel))
            {
                inspect_rs_file_geometry(file_rel, &src)
            } else {
                fallback_geom
            };
            let kind_norm = kind_raw.trim().replace('-', "_").to_ascii_uppercase();
            let diag_line = format!("{kind_norm} on `{}`: {detail}", geom.rel_path);
            let summary = extract_rustc_diagnostic_summary(&diag_line, &diag_line);
            let mem = read_linux_memory_and_cgroup_headroom();
            let (matched_id, is_reg, defense) = match lookup_dormant_known_pattern(
                repo_root,
                &summary.fp_strict_hex,
                &summary.fp_coarse_hex,
                &diag_line,
            ) {
                Some((kp, reg)) => (kp.pattern_id, reg, kp.stage2_defense_class),
                None => (
                    "UNCATALOGED".to_string(),
                    false,
                    if geom.cliff_zone != ByteCliffZone::GreenSafe {
                        "TIER1_ATOMIC_LEAF_PEEL".to_string()
                    } else {
                        "OUTER_TOOL_RETRY_GUARD".to_string()
                    },
                ),
            };
            match write_atomic_friction_receipt(
                repo_root,
                FrictionReceipt {
                    seq: 0,
                    epoch_secs: now_epoch_secs(),
                    kind: kind_norm.clone(),
                    ticket_id: ticket_id.clone(),
                    cassette_bite_id: String::new(),
                    target_file: geom.rel_path.clone(),
                    target_bytes: geom.total_bytes,
                    target_lines: geom.total_lines,
                    byte_cliff_zone: geom.cliff_zone.as_str().to_string(),
                    import_fan_out: geom.import_fan_out,
                    command_summary: format!("craft-rig log-friction --kind {kind_raw}"),
                    exit_code: 1,
                    wasted_wall_secs: 15,
                    mem_avail_mib: mem.effective_avail_mib.max(0.0) as usize,
                    shmem_tmp_mib: mem.shmem_mib.max(0.0) as usize,
                    container_reset: false,
                    non_progress_strikes: 1,
                    stage2_breaker_advisory: "OUTER_UI_EXPLICIT_RECEIPT".to_string(),
                    unlock_tuple,
                    fp_strict_hex: summary.fp_strict_hex,
                    fp_coarse_hex: summary.fp_coarse_hex,
                    strict_template: summary.strict_template,
                    coarse_template: summary.coarse_template,
                    primary_diagnostic: diag_line,
                    matched_pattern_id: matched_id,
                    known_pattern_regression: is_reg,
                    recommended_defense: defense,
                },
            ) {
                Ok(path) => {
                    println!(
                        "CRAFT-RIG v1.4 FRICTION RECEIPT LOGGED -> `{}` (kind=`{kind_norm}`, ticket=`{ticket_id}`, file=`{}` [{} B, {}])",
                        path.display(),
                        geom.rel_path,
                        geom.total_bytes,
                        geom.cliff_zone.as_str()
                    );
                    Some(ExitCode::SUCCESS)
                }
                Err(e) => {
                    eprintln!("log-friction failed: {e}");
                    Some(ExitCode::from(1))
                }
            }
        }
        "friction-status" => {
            let receipts = load_all_friction_receipts(repo_root);
            let clusters = cluster_receipts_by_engineering_drag(&receipts);
            let drag: u64 = clusters.iter().map(|c| c.total_drag_seconds).sum();
            println!(
                "CRAFT-RIG v1.4 FRICTION STATUS : receipts={} | clusters={} | total_drag={}s",
                receipts.len(),
                clusters.len(),
                drag
            );
            for (idx, c) in clusters.iter().take(5).enumerate() {
                println!(
                    "  [#{}] `{}` drag={}s count={} resets={} max_strikes={} fp_coarse={} defense=`{}`",
                    idx + 1,
                    c.dominant_kind,
                    c.total_drag_seconds,
                    c.occurrences,
                    c.container_resets,
                    c.max_strikes,
                    c.fp_coarse_hex,
                    c.recommended_defense
                );
            }
            Some(ExitCode::SUCCESS)
        }
        "friction-report" => match generate_readonly_rig_refinement_report(repo_root, cfg) {
            Ok(out) => {
                println!(
                    "CRAFT-RIG v1.4 READ-ONLY STAGE-1 FRICTION REPORT WRITTEN -> `{RIG_REFINEMENT_REPORT_REL}` (receipts={} | clusters={} | total_drag={}s | red_cliff_files={} | yellow_cliff_files={} | locked_rs_merkle={})",
                    out.total_receipts,
                    out.cluster_count,
                    out.total_drag_seconds,
                    out.red_cliff_file_count,
                    out.yellow_cliff_file_count,
                    &out.verified_rs_merkle[..16.min(out.verified_rs_merkle.len())]
                );
                Some(ExitCode::SUCCESS)
            }
            Err(e) => {
                eprintln!("friction-report failed: {e}");
                Some(ExitCode::from(1))
            }
        },
        "slice-prompt" | "cassette-status" | "cassette-next" => {
            let prompt_path = args
                .windows(2)
                .find(|w| w[0] == "--prompt")
                .map(|w| PathBuf::from(&w[1]))
                .or_else(|| discover_oversized_inbox_prompt(repo_root, cfg.max_cartridge_bytes));
            let Some(p_path) = prompt_path else {
                println!(
                    "CRAFT-RIG v1.4 CASSETTE INTERCEPTOR : 0 oversized prompts waiting in inbox (pass `--prompt <path>` to slice explicitly)."
                );
                return Some(ExitCode::SUCCESS);
            };
            let full_p = if p_path.is_absolute() {
                p_path
            } else {
                repo_root.join(&p_path)
            };
            let raw = match fs::read_to_string(&full_p) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("cassette read failed on `{}`: {e}", full_p.display());
                    return Some(ExitCode::from(1));
                }
            };
            let name = full_p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("prompt.md");
            let plan =
                slice_and_reconcile_prompt_cassette(repo_root, name, &raw, cfg.max_cartridge_bytes);
            if cmd == "cassette-next" {
                if let Some(next_i) = plan.first_pending_bite_index
                    && let Some(bite) = plan.bites.get(next_i)
                {
                    print!(
                        "{}",
                        bite.render_focused_bite_prompt(plan.bites.len(), name)
                    );
                } else {
                    println!(
                        "CRAFT-RIG v1.4 CASSETTE `{name}` CONVERGED ON LIVE DISK ({}/{} bites verified present).",
                        plan.completed_bites,
                        plan.bites.len()
                    );
                }
            } else {
                println!(
                    "CRAFT-RIG v1.4 CASSETTE PLAN `{name}` ({} B) : {}/{} bite(s) applied on live disk",
                    plan.prompt_bytes,
                    plan.completed_bites,
                    plan.bites.len()
                );
                for b in &plan.bites {
                    println!(
                        "  [{}] `{}` ({}, {} B, applied={}) -> {:?}",
                        b.bite_index_1based,
                        b.bite_id,
                        b.phase.as_str(),
                        b.total_payload_bytes(),
                        b.applied_on_disk,
                        b.target_files()
                    );
                }
            }
            Some(ExitCode::SUCCESS)
        }
        _ => None,
    }
}
