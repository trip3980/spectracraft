#![forbid(unsafe_code)]
//! CraftRig v0.8 Cross-Platform CLI (`cargo run --manifest-path craft-rig/Cargo.toml -- <cmd>`).
//!
//! Upgrades `v0.7` with two permanent, 100% model-agnostic workflows:
//! 1. `start-clipboard-walk [--scope <prefix>] [--rooms-per-bite 8]`, `clipboard-next [--advance <N>]
//!    [--tickets-added <K>]`, and `stop-clipboard-walk`: rolling `400-line` room-by-room ticket
//!    inspection (`craft-rig/CLIPBOARD_WALK.json`) available on demand even when room hashes match.
//! 2. `shopkeeper-plan`: calm *One Aisle Per Shift* maintenance planner capping each shift to
//!    **at most 1** oversized file (`200..=400`-line leaf spoke peel + monotonic budget ratchet),
//!    `<= 3` `TIER_1` Easy tickets, and `<= 5` reachability-proven dead helpers while parking
//!    `TIER_2` Medium and `TIER_3` Hard DSP cards untouched.
//! 3. Permanent 6-Slot Model-Agnostic Menu (`[1]..[6]`) + live `v0.8` Cloud Build Scoreboard strip,
//!    retaining `v0.7`'s `210s` time-sliced `verify-green`, warm `.rmeta` cache, `fmt-workspace`,
//!    and `#[cfg(test)]` GPUI UI Contract Referee.

use craft_rig::brand_migrator::{
    BrandMigrationPlan, execute_brand_migration, reseal_workspace_hash_chains,
};
use craft_rig::config_and_json::{
    CraftRigRepoConfig, LiveBatonSnapshot, SEAL_TIER_FULL_NATIVE, SEAL_TIER_SANDBOX_HEADLESS,
    VerificationGateReceipt, check_release_seal_freshness_with_policy,
    compute_per_crate_merkle_digests, evaluate_crate_hardening_progress, inspect_live_fleet_baton,
    inspect_pending_ingest_bite, load_crate_hardening_ledger, load_verification_gate_receipt,
    save_crate_hardening_ledger, save_verification_gate_receipt, set_baton_clean_baseline_verified,
};
use craft_rig::container_diet::{
    ManifestAdmissionPlan, augmented_path_with_cargo_bin, build_clippy_invocations_for_manifest,
    build_headless_clippy_invocations_for_manifest, collect_manifest_rust_source_files,
    detect_manifest_rust_edition, detect_orphan_zero_dep_package_lock,
    host_has_native_webkit2gtk_dev, is_heavy_git_ui_manifest, order_manifests_heavy_git_last,
    plan_manifest_admission, prune_disposable_caches, prune_registry_tarballs_only,
    read_linux_memory_and_cgroup_headroom,
};
use craft_rig::cruncher_and_scheduler::{
    GreenWitnessInputs, MarathonDirective, PriorityStageInputs, RecommendedNextStage,
    RigStageSummary, SINGLE_STAGE_SANDBOX_TARGET_SECS, build_prompt_menu_v08,
    decide_priority_stage, evaluate_marathon_pacing, mint_machine_green_witness_v06,
    optimal_tier_batch_size, recommend_next_stage_v08,
};
use craft_rig::discipline_compiler::{
    audit_workspace_against_discipline, discover_discipline_archaeology,
};
use craft_rig::lexer_and_tidy::{
    ScannedRustSource, audit_spoke_ceilings_and_sideways_web, scan_rust_source_balanced,
    scan_workspace_dead_code_candidates, verify_ui_doorknobs_balanced,
};
use craft_rig::sandbox_scoreboard::{
    SandboxScoreboardExtrasV08, SandboxScoreboardSnapshot, ScoreboardCrateRow,
    sync_sandbox_cloud_scoreboard_v08,
};
use craft_rig::sha256::{merkle_tree_hex, sha256_hex};
use craft_rig::shopkeeper_and_clipboard::{
    ClipboardRoomSlice, ClipboardWalkState, DEFAULT_CLIPBOARD_ROOMS_PER_BITE, ShopkeeperShiftPlan,
    advance_or_peek_clipboard_walk, load_clipboard_walk_state, plan_shopkeeper_upkeep_shift,
    save_clipboard_walk_state, start_fresh_clipboard_walk,
};
use craft_rig::ui_contract_referee::{UiContractAuditReport, audit_ui_contracts_with_test_blocks};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const DEFAULT_VERIFY_SLICE_BUDGET_SECS: u64 = 210;
pub const MID_GATE_CACHE_WIPE_RAM_FLOOR_MIB: f64 = 1700.0;

fn session_epoch_file() -> PathBuf {
    env::temp_dir().join("craftrig_turn_start.epoch")
}

fn gate_scratch_target_dir() -> PathBuf {
    env::temp_dir().join("craftrig-gate-target")
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn reset_session_clock() -> u64 {
    let now = now_unix_secs();
    let _ = fs::write(session_epoch_file(), format!("{now}\n"));
    now
}

fn read_or_init_elapsed_secs() -> u64 {
    let now = now_unix_secs();
    let p = session_epoch_file();
    if let Ok(raw) = fs::read_to_string(&p)
        && let Ok(started) = raw.trim().parse::<u64>()
        && now >= started
        && (now - started) < 6 * 3600
    {
        return now - started;
    }
    let _ = fs::write(p, format!("{now}\n"));
    0
}

fn walk_workspace_files(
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

fn build_combined_seal_merkle(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    rs_digests: &BTreeMap<String, String>,
) -> String {
    let mut combined = rs_digests.clone();
    let mut extra_ancillary: Vec<String> = vec![
        "Cargo.lock".to_string(),
        "apps/vectracraft-gpui/Cargo.lock".to_string(),
        "src-tauri/Cargo.lock".to_string(),
        "research/vectracraft-causal-lab/Cargo.lock".to_string(),
        "deny.toml".to_string(),
        "vectracraft-mono/deny.toml".to_string(),
        ".cargo/config.toml".to_string(),
        "package.json".to_string(),
        "package-lock.json".to_string(),
    ];
    extra_ancillary.extend(cfg.required_compile_manifests.iter().cloned());
    extra_ancillary.extend(cfg.required_node_verifiers.iter().cloned());

    for rel in extra_ancillary {
        let p = repo_root.join(&rel);
        if let Ok(bytes) = fs::read(&p) {
            combined.insert(rel, sha256_hex(&bytes));
        }
    }
    merkle_tree_hex(&combined)
}

fn parse_target_secs(args: &[String]) -> u64 {
    for window in args.windows(2) {
        if window[0] == "--target-mins"
            && let Ok(mins) = window[1].parse::<u64>()
        {
            return mins.clamp(5, 120) * 60;
        }
    }
    SINGLE_STAGE_SANDBOX_TARGET_SECS
}

fn parse_max_wall_secs(args: &[String]) -> u64 {
    for window in args.windows(2) {
        if window[0] == "--max-wall-secs"
            && let Ok(secs) = window[1].parse::<u64>()
        {
            return secs.clamp(60, 3600);
        }
    }
    DEFAULT_VERIFY_SLICE_BUDGET_SECS
}

fn parse_usize_flag(args: &[String], flag: &str, default_val: usize) -> usize {
    for window in args.windows(2) {
        if window[0] == flag
            && let Ok(v) = window[1].parse::<usize>()
        {
            return v;
        }
    }
    default_val
}

fn pick_largest_monolith_hint(backlog: &[(String, usize, usize)]) -> Option<String> {
    backlog
        .iter()
        .max_by_key(|(_, lines, _)| *lines)
        .map(|(path, lines, _)| format!("{path} ({lines}L)"))
}

fn print_clipboard_bite_rooms(state: &ClipboardWalkState, slice: &[ClipboardRoomSlice]) {
    println!("========================================================================");
    println!("CRAFT-RIG v0.8 ON-DEMAND CLIPBOARD WALK (MODEL-AGNOSTIC READ-ONLY TICKET SCOUT)");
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
            "  ZERO SOURCE EDIT: Log concrete >=12-char `breaking_input` cards into `docs/FLEET_BATON.json`"
        );
        println!(
            "                    (`TIER_1` Easy, `TIER_2` Medium, `TIER_3` Hard), then advance cursor via:"
        );
        println!(
            "                    `craft-rig clipboard-next --advance {} --tickets-added <N>`",
            slice.len()
        );
    }
    println!("========================================================================");
}

fn run_streaming_subprocess_gate(
    repo_root: &Path,
    gate_label: &str,
    program: &str,
    cmd_args: &[String],
    target_dir: Option<&Path>,
) -> Result<(), String> {
    let mem_before = read_linux_memory_and_cgroup_headroom();
    println!(
        "  [GATE START] {gate_label} | MemAvail={:.0} MiB | Shmem={:.0} MiB -> `{program} {}`",
        mem_before.effective_avail_mib,
        mem_before.shmem_mib,
        cmd_args.join(" ")
    );
    let _ = io::stdout().flush();

    let started = Instant::now();
    let mut cmd = Command::new(program);
    cmd.current_dir(repo_root)
        .args(cmd_args)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());

    if let Some(aug_path) = augmented_path_with_cargo_bin() {
        cmd.env("PATH", aug_path);
    }

    if let Some(tdir) = target_dir {
        cmd.env("CARGO_INCREMENTAL", "0")
            .env("CARGO_BUILD_JOBS", "1")
            .env("CARGO_NET_GIT_FETCH_WITH_CLI", "true")
            .env("CARGO_PROFILE_DEV_DEBUG", "line-tables-only")
            .env("CARGO_PROFILE_TEST_DEBUG", "line-tables-only")
            .env("CARGO_TARGET_DIR", tdir);
    }

    let status = cmd
        .status()
        .map_err(|e| format!("{gate_label}: failed spawning `{program}`: {e}"))?;

    let elapsed = started.elapsed().as_secs();
    let mem_after = read_linux_memory_and_cgroup_headroom();
    if !status.success() {
        let _ = io::stdout().flush();
        let _ = io::stderr().flush();
        return Err(format!(
            "{gate_label} FAILED after {elapsed}s (status={status}, MemAvail={:.0} MiB, Shmem={:.0} MiB)",
            mem_after.effective_avail_mib, mem_after.shmem_mib
        ));
    }

    println!(
        "  [GATE PASS]  {gate_label} ({elapsed}s | MemAvail={:.0} MiB | Shmem={:.0} MiB)",
        mem_after.effective_avail_mib, mem_after.shmem_mib
    );
    let _ = io::stdout().flush();
    Ok(())
}

fn run_direct_rustfmt_on_manifest_sources(
    repo_root: &Path,
    manifest_rel: &str,
    check_only: bool,
) -> Result<(), String> {
    let files = collect_manifest_rust_source_files(repo_root, manifest_rel);
    if files.is_empty() {
        return Ok(());
    }
    let edition = detect_manifest_rust_edition(repo_root, manifest_rel);
    for (chunk_idx, chunk) in files.chunks(48).enumerate() {
        let mut args = vec!["--edition".to_string(), edition.to_string()];
        if check_only {
            args.push("--check".to_string());
        }
        for full_p in chunk {
            let rel = full_p.strip_prefix(repo_root).unwrap_or(full_p);
            args.push(rel.to_string_lossy().replace('\\', "/"));
        }
        run_streaming_subprocess_gate(
            repo_root,
            &format!(
                "direct-rustfmt-edition-{edition} ({manifest_rel}, batch #{})",
                chunk_idx + 1
            ),
            "rustfmt",
            &args,
            None,
        )?;
    }
    Ok(())
}

fn execute_fmt_workspace(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    check_only: bool,
    require_full_native: bool,
) -> Result<(), String> {
    let mem = read_linux_memory_and_cgroup_headroom();
    let ordered = order_manifests_heavy_git_last(repo_root, &cfg.required_compile_manifests);
    for manifest_rel in &ordered {
        if !repo_root.join(manifest_rel).exists() {
            continue;
        }
        let use_direct = !require_full_native
            && mem.total_mib < 6144.0
            && is_heavy_git_ui_manifest(repo_root, manifest_rel);
        if use_direct {
            run_direct_rustfmt_on_manifest_sources(repo_root, manifest_rel, check_only)?;
        } else {
            let mut fmt_args = vec![
                "fmt".to_string(),
                "--manifest-path".to_string(),
                manifest_rel.clone(),
                "--all".to_string(),
            ];
            if check_only {
                fmt_args.push("--".to_string());
                fmt_args.push("--check".to_string());
            }
            run_streaming_subprocess_gate(
                repo_root,
                &format!("cargo-fmt ({manifest_rel}, check={check_only})"),
                "cargo",
                &fmt_args,
                None,
            )?;
        }
    }
    Ok(())
}

struct GateRunOptions<'a> {
    seal_merkle: &'a str,
    receipt_path: &'a Path,
    force_fresh: bool,
    only_step_filter: Option<&'a str>,
    require_full_native: bool,
    max_wall_secs: u64,
    ui_contract_rep: &'a UiContractAuditReport,
}

enum GateExecutionOutcome {
    FullySealed(VerificationGateReceipt),
    TimeSliceCheckpointed {
        receipt: VerificationGateReceipt,
        elapsed_secs: u64,
    },
}

fn record_step_checkpoint(
    receipt_path: &Path,
    rec: &mut VerificationGateReceipt,
    step_id: &str,
) -> Result<(), String> {
    if !rec.completed_gate_steps.iter().any(|s| s == step_id) {
        rec.completed_gate_steps.push(step_id.to_string());
    }
    rec.verification_tier = if rec.deferred_native_gui_manifests.is_empty()
        && rec.headless_clutch_manifests.is_empty()
    {
        SEAL_TIER_FULL_NATIVE.to_string()
    } else {
        SEAL_TIER_SANDBOX_HEADLESS.to_string()
    };
    save_verification_gate_receipt(receipt_path, rec)
}

fn maybe_prune_mid_suite_if_low_ram(repo_root: &Path, gate_target: &Path) {
    let _ = prune_registry_tarballs_only();
    let mem = read_linux_memory_and_cgroup_headroom();
    if mem.effective_avail_mib < MID_GATE_CACHE_WIPE_RAM_FLOOR_MIB {
        println!(
            "  [DIET] MemAvail={:.0} MiB < {:.0} MiB floor; reclaiming `/tmp/craftrig-gate-target` mid-suite",
            mem.effective_avail_mib, MID_GATE_CACHE_WIPE_RAM_FLOOR_MIB
        );
        let _ = prune_disposable_caches(repo_root, gate_target, false, false);
    }
}

fn should_yield_time_slice(
    opts: &GateRunOptions<'_>,
    suite_started: &Instant,
    steps_run_this_call: usize,
) -> bool {
    !opts.require_full_native
        && opts.only_step_filter.is_none()
        && steps_run_this_call > 0
        && suite_started.elapsed().as_secs() >= opts.max_wall_secs
}

fn execute_full_compile_and_ci_gates(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    opts: &GateRunOptions<'_>,
) -> Result<GateExecutionOutcome, String> {
    let gate_target = gate_scratch_target_dir();
    let suite_started = Instant::now();
    let mut steps_run_this_call = 0_usize;

    if opts.force_fresh {
        let _ = prune_disposable_caches(repo_root, &gate_target, false, false);
    } else {
        let _ = prune_registry_tarballs_only();
    }

    let prior = if opts.force_fresh {
        None
    } else {
        load_verification_gate_receipt(opts.receipt_path)
    };
    let reusable: BTreeSet<String> = prior
        .as_ref()
        .map(|r| {
            r.reusable_steps_for_merkle_with_policy(opts.seal_merkle, opts.require_full_native)
        })
        .unwrap_or_default()
        .into_iter()
        .collect();

    let mut rec = VerificationGateReceipt {
        verified_tree_merkle_sha256: String::new(),
        in_progress_tree_merkle_sha256: opts.seal_merkle.to_string(),
        verification_tier: SEAL_TIER_FULL_NATIVE.to_string(),
        completed_gate_steps: reusable.iter().cloned().collect(),
        headless_clutch_manifests: if opts.require_full_native {
            Vec::new()
        } else {
            prior
                .as_ref()
                .filter(|r| {
                    r.in_progress_tree_merkle_sha256 == opts.seal_merkle
                        || r.verified_tree_merkle_sha256 == opts.seal_merkle
                })
                .map(|r| r.headless_clutch_manifests.clone())
                .unwrap_or_default()
        },
        deferred_native_gui_manifests: if opts.require_full_native {
            Vec::new()
        } else {
            prior
                .as_ref()
                .filter(|r| {
                    r.in_progress_tree_merkle_sha256 == opts.seal_merkle
                        || r.verified_tree_merkle_sha256 == opts.seal_merkle
                })
                .map(|r| r.deferred_native_gui_manifests.clone())
                .unwrap_or_default()
        },
        checked_manifests_count: 0,
        cargo_deny_verified: false,
        node_verifiers_count: 0,
    };

    let ordered_manifests =
        order_manifests_heavy_git_last(repo_root, &cfg.required_compile_manifests);
    let webkit_ready = host_has_native_webkit2gtk_dev();
    let mut checked_manifests = 0_usize;
    let mut ran_heavy_git_manifest = false;

    for manifest_rel in &ordered_manifests {
        let manifest_full = repo_root.join(manifest_rel);
        if !manifest_full.exists() {
            continue;
        }
        checked_manifests += 1;
        let step_id = format!("manifest:{manifest_rel}");
        if let Some(filt) = opts.only_step_filter
            && !step_id.contains(filt)
        {
            continue;
        }
        if reusable.contains(&step_id) && opts.only_step_filter.is_none() {
            println!(
                "  [SKIP-CHECKPOINTED] {step_id} already verified at current workspace Merkle"
            );
            continue;
        }
        if should_yield_time_slice(opts, &suite_started, steps_run_this_call) {
            save_verification_gate_receipt(opts.receipt_path, &rec)?;
            return Ok(GateExecutionOutcome::TimeSliceCheckpointed {
                receipt: rec,
                elapsed_secs: suite_started.elapsed().as_secs(),
            });
        }

        let live_mem = read_linux_memory_and_cgroup_headroom();
        let admission = plan_manifest_admission(
            repo_root,
            manifest_rel,
            live_mem,
            webkit_ready,
            opts.require_full_native,
        );

        match admission {
            ManifestAdmissionPlan::FullNativeAllTargets
            | ManifestAdmissionPlan::FullNativeGuiShell => {
                println!("  [ADMISSION: FULL-NATIVE] {manifest_rel}");
                let fmt_args = vec![
                    "fmt".to_string(),
                    "--manifest-path".to_string(),
                    manifest_rel.clone(),
                    "--all".to_string(),
                    "--".to_string(),
                    "--check".to_string(),
                ];
                run_streaming_subprocess_gate(
                    repo_root,
                    &format!("rustfmt ({manifest_rel})"),
                    "cargo",
                    &fmt_args,
                    None,
                )?;

                let invocations = build_clippy_invocations_for_manifest(repo_root, manifest_rel);
                for (label, clippy_args) in &invocations {
                    if let Err(err) = run_streaming_subprocess_gate(
                        repo_root,
                        label,
                        "cargo",
                        clippy_args,
                        Some(&gate_target),
                    ) {
                        let _ = prune_disposable_caches(repo_root, &gate_target, false, false);
                        return Err(err);
                    }
                }
                if is_heavy_git_ui_manifest(repo_root, manifest_rel) {
                    ran_heavy_git_manifest = true;
                }
                maybe_prune_mid_suite_if_low_ram(repo_root, &gate_target);
                rec.headless_clutch_manifests.retain(|m| m != manifest_rel);
                rec.deferred_native_gui_manifests
                    .retain(|m| m != manifest_rel);
            }
            ManifestAdmissionPlan::HeadlessCargoNoDefaultFeatures { reason } => {
                println!(
                    "  [ADMISSION: HEADLESS-TAURI-CLUTCH] {manifest_rel} ({reason}) -> `--no-default-features --no-deps` (`0 MiB` WebKit)"
                );
                let fmt_args = vec![
                    "fmt".to_string(),
                    "--manifest-path".to_string(),
                    manifest_rel.clone(),
                    "--all".to_string(),
                    "--".to_string(),
                    "--check".to_string(),
                ];
                run_streaming_subprocess_gate(
                    repo_root,
                    &format!("rustfmt ({manifest_rel})"),
                    "cargo",
                    &fmt_args,
                    None,
                )?;

                let invocations =
                    build_headless_clippy_invocations_for_manifest(repo_root, manifest_rel);
                for (label, clippy_args) in &invocations {
                    if let Err(err) = run_streaming_subprocess_gate(
                        repo_root,
                        label,
                        "cargo",
                        clippy_args,
                        Some(&gate_target),
                    ) {
                        let _ = prune_disposable_caches(repo_root, &gate_target, false, false);
                        return Err(err);
                    }
                }
                maybe_prune_mid_suite_if_low_ram(repo_root, &gate_target);
                if !rec.headless_clutch_manifests.contains(manifest_rel) {
                    rec.headless_clutch_manifests.push(manifest_rel.clone());
                }
            }
            ManifestAdmissionPlan::SandboxDeferredDirectRustfmtAndContractOnly { reason } => {
                println!(
                    "  [ADMISSION: SANDBOX-DIRECT-RUSTFMT-AND-UI-REFEREE] {manifest_rel} ({reason})"
                );
                run_direct_rustfmt_on_manifest_sources(repo_root, manifest_rel, true)?;

                let pkg_prefix = Path::new(manifest_rel)
                    .parent()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default();
                let prefix_violations = opts.ui_contract_rep.violations_for_prefix(&pkg_prefix);
                if prefix_violations > 0 {
                    let _ = prune_disposable_caches(repo_root, &gate_target, false, false);
                    return Err(format!(
                        "{manifest_rel} failed static UI Contract Referee with {prefix_violations} violation(s)"
                    ));
                }
                println!(
                    "  [GATE PASS]  ui-contract-referee ({manifest_rel}) (0 prod+test violations, 0 MiB git clone; native GUI linking enforced on >=6 GiB host / 16 GiB CI)"
                );
                if !rec.deferred_native_gui_manifests.contains(manifest_rel) {
                    rec.deferred_native_gui_manifests.push(manifest_rel.clone());
                }
            }
        }

        steps_run_this_call += 1;
        rec.checked_manifests_count = checked_manifests;
        record_step_checkpoint(opts.receipt_path, &mut rec, &step_id)?;
    }

    if repo_root.join("vectracraft-mono/Cargo.toml").exists() {
        let ffi_step = "ffi:vectracraft-mono";
        let run_ffi = opts
            .only_step_filter
            .is_none_or(|filt| ffi_step.contains(filt));
        if run_ffi {
            if reusable.contains(ffi_step) && opts.only_step_filter.is_none() {
                println!(
                    "  [SKIP-CHECKPOINTED] {ffi_step} already verified at current workspace Merkle"
                );
            } else {
                if should_yield_time_slice(opts, &suite_started, steps_run_this_call) {
                    save_verification_gate_receipt(opts.receipt_path, &rec)?;
                    return Ok(GateExecutionOutcome::TimeSliceCheckpointed {
                        receipt: rec,
                        elapsed_secs: suite_started.elapsed().as_secs(),
                    });
                }
                let ffi_args = vec![
                    "check".to_string(),
                    "--locked".to_string(),
                    "-p".to_string(),
                    "vectracraft-mono".to_string(),
                    "--lib".to_string(),
                    "--no-default-features".to_string(),
                    "--features".to_string(),
                    "plugin-ffi".to_string(),
                ];
                if let Err(err) = run_streaming_subprocess_gate(
                    repo_root,
                    "plugin-ffi isolation (vectracraft-mono)",
                    "cargo",
                    &ffi_args,
                    Some(&gate_target),
                ) {
                    let _ = prune_disposable_caches(repo_root, &gate_target, false, false);
                    return Err(err);
                }
                steps_run_this_call += 1;
                record_step_checkpoint(opts.receipt_path, &mut rec, ffi_step)?;
            }
        }
    }

    let _ = prune_disposable_caches(repo_root, &gate_target, ran_heavy_git_manifest, false);

    let mut cargo_deny_verified = false;
    if cfg.require_cargo_deny {
        let deny_step = "cargo-deny";
        let run_deny = opts
            .only_step_filter
            .is_none_or(|filt| deny_step.contains(filt));
        if run_deny {
            let mut deny_probe = Command::new("cargo");
            if let Some(aug) = augmented_path_with_cargo_bin() {
                deny_probe.env("PATH", aug);
            }
            let deny_installed = deny_probe
                .args(["deny", "--version"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if deny_installed {
                if reusable.contains(deny_step) && opts.only_step_filter.is_none() {
                    println!(
                        "  [SKIP-CHECKPOINTED] {deny_step} already verified at current workspace Merkle"
                    );
                    cargo_deny_verified = true;
                } else {
                    if should_yield_time_slice(opts, &suite_started, steps_run_this_call) {
                        save_verification_gate_receipt(opts.receipt_path, &rec)?;
                        return Ok(GateExecutionOutcome::TimeSliceCheckpointed {
                            receipt: rec,
                            elapsed_secs: suite_started.elapsed().as_secs(),
                        });
                    }
                    if repo_root.join("deny.toml").exists() {
                        run_streaming_subprocess_gate(
                            repo_root,
                            "cargo-deny (root deny.toml)",
                            "cargo",
                            &["deny".to_string(), "check".to_string()],
                            None,
                        )?;
                    }
                    if repo_root.join("vectracraft-mono/deny.toml").exists() {
                        run_streaming_subprocess_gate(
                            repo_root,
                            "cargo-deny (vectracraft-mono/deny.toml)",
                            "cargo",
                            &[
                                "deny".to_string(),
                                "--manifest-path".to_string(),
                                "vectracraft-mono/Cargo.toml".to_string(),
                                "check".to_string(),
                            ],
                            None,
                        )?;
                    }
                    cargo_deny_verified = true;
                    rec.cargo_deny_verified = true;
                    steps_run_this_call += 1;
                    record_step_checkpoint(opts.receipt_path, &mut rec, deny_step)?;
                }
            } else {
                println!(
                    "  [WARN] `cargo-deny` binary not installed on this runner; skipping live `cargo deny check`."
                );
            }
        }
    }

    let mut node_count = 0_usize;
    let node_step = "node-verifiers";
    let run_node = opts
        .only_step_filter
        .is_none_or(|filt| node_step.contains(filt));
    if run_node {
        if reusable.contains(node_step) && opts.only_step_filter.is_none() {
            for script_rel in &cfg.required_node_verifiers {
                if repo_root.join(script_rel).exists() {
                    node_count += 1;
                }
            }
            println!(
                "  [SKIP-CHECKPOINTED] {node_step} ({node_count} script(s)) already verified at current workspace Merkle"
            );
        } else {
            if should_yield_time_slice(opts, &suite_started, steps_run_this_call) {
                save_verification_gate_receipt(opts.receipt_path, &rec)?;
                return Ok(GateExecutionOutcome::TimeSliceCheckpointed {
                    receipt: rec,
                    elapsed_secs: suite_started.elapsed().as_secs(),
                });
            }
            for script_rel in &cfg.required_node_verifiers {
                if repo_root.join(script_rel).exists() {
                    run_streaming_subprocess_gate(
                        repo_root,
                        &format!("node verifier ({script_rel})"),
                        "node",
                        std::slice::from_ref(script_rel),
                        None,
                    )?;
                    node_count += 1;
                }
            }
            rec.node_verifiers_count = node_count;
            let _ = steps_run_this_call;
            record_step_checkpoint(opts.receipt_path, &mut rec, node_step)?;
        }
    }

    rec.checked_manifests_count = checked_manifests;
    rec.cargo_deny_verified = cargo_deny_verified;
    rec.node_verifiers_count = node_count;
    rec.verification_tier = if rec.deferred_native_gui_manifests.is_empty()
        && rec.headless_clutch_manifests.is_empty()
    {
        SEAL_TIER_FULL_NATIVE.to_string()
    } else {
        SEAL_TIER_SANDBOX_HEADLESS.to_string()
    };

    if opts.only_step_filter.is_none() {
        rec.verified_tree_merkle_sha256 = opts.seal_merkle.to_string();
        save_verification_gate_receipt(opts.receipt_path, &rec)?;
    }

    Ok(GateExecutionOutcome::FullySealed(rec))
}

#[allow(clippy::too_many_arguments)]
fn build_live_scoreboard_snapshot(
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
        None => format!(
            "All {completed_steps} workspace verification steps sealed cleanly at current workspace Merkle."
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

fn build_v08_scoreboard_extras(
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

#[allow(clippy::too_many_arguments)]
fn print_marathon_banner_and_menu(
    directive: &MarathonDirective,
    stage: &RigStageSummary,
    dead_count: usize,
    backlog: &[(String, usize, usize)],
    next_unhardened_crate: Option<&str>,
    hardened_progress: (usize, usize),
    clipboard_state: &ClipboardWalkState,
    shopkeeper_plan: &ShopkeeperShiftPlan,
) {
    println!("------------------------------------------------------------------------");
    match directive {
        MarathonDirective::AutoChainNextSlot1InSameTurn {
            elapsed_secs,
            target_secs,
            remaining_secs,
        } => {
            println!(
                "MARATHON PACING  : CONTINUE_ACTIVE_MARATHON (elapsed {}m {:02}s / {}m marathon budget, {}m {:02}s remaining)",
                elapsed_secs / 60,
                elapsed_secs % 60,
                target_secs / 60,
                remaining_secs / 60,
                remaining_secs % 60
            );
            println!(
                "AGENT DIRECTIVE  : Keep chaining small RAM-safe bites and advance to the next phase inside the {}m marathon window (reserve ~8m at end for verify-green seal)!",
                target_secs / 60
            );
        }
        MarathonDirective::YieldCleanCheckpointTargetReached {
            elapsed_secs,
            target_secs,
        } => {
            println!(
                "MARATHON PACING  : YIELD_CLEAN_CHECKPOINT (elapsed {}m {:02}s >= {}m marathon session budget)",
                elapsed_secs / 60,
                elapsed_secs % 60,
                target_secs / 60
            );
            println!(
                "AGENT DIRECTIVE  : Marathon 55m session budget reached! Refresh scoreboard, seal cleanly, and present Menu [1]..[6] + Recommended Next Stage."
            );
        }
        MarathonDirective::YieldLowRamSafetyFloor {
            free_ram_mib_rounded,
        } => {
            println!(
                "MARATHON PACING  : YIELD_LOW_RAM_SAFETY (EffectiveAvail={free_ram_mib_rounded} MiB < 1800 MiB floor)"
            );
            println!(
                "AGENT DIRECTIVE  : Run `craft-rig prune-caches --purge-git-db`, checkpoint cleanly, and present Menu [1]..[6] + Recommended Next Stage."
            );
        }
        MarathonDirective::YieldConvergedGreen { elapsed_secs } => {
            println!(
                "MARATHON PACING  : YIELD_CONVERGED_GREEN_CHECKPOINT (sealed at HEAD after {}m {:02}s)",
                elapsed_secs / 60,
                elapsed_secs % 60
            );
            println!(
                "AGENT DIRECTIVE  : Workspace sealed green at HEAD! If substantial time remains in the 55m marathon window and next phases remain queued, chain the next phase; otherwise present Menu [1]..[6] + Recommended Next Stage."
            );
        }
    }
    let next_monolith = pick_largest_monolith_hint(backlog);
    let recommended = recommend_next_stage_v08(
        stage,
        next_unhardened_crate,
        hardened_progress,
        clipboard_state,
        Some(shopkeeper_plan),
    );
    let menu = build_prompt_menu_v08(
        stage,
        dead_count,
        backlog.len(),
        next_monolith.as_deref(),
        next_unhardened_crate,
        hardened_progress,
        clipboard_state,
        Some(shopkeeper_plan),
    );
    println!("========================================================================");
    println!("WHAT STAGE WOULD YOU LIKE TO RUN NEXT? (Model-Agnostic Menu 1..6)");
    println!("------------------------------------------------------------------------");
    for entry in &menu {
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
    println!(
        "  POST-PASS RULE   : Always include this `Recommended Next Stage` (`[Slot {}]`) and rationale at the end of every pass!",
        recommended.slot
    );
    println!("========================================================================");
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("status");
    let target_secs = parse_target_secs(&args);
    let max_wall_secs = parse_max_wall_secs(&args);
    let require_full_native = args.iter().any(|a| a == "--require-full-native")
        || env::var("CRAFTRIG_REQUIRE_FULL_NATIVE").ok().as_deref() == Some("1");
    let repo_root = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

    if cmd == "prune-caches" {
        let purge_git = args.iter().any(|a| a == "--purge-git-db");
        let fix_locks = args.iter().any(|a| a == "--fix-lockfiles");
        let rep =
            prune_disposable_caches(&repo_root, &gate_scratch_target_dir(), purge_git, fix_locks);
        let mem = read_linux_memory_and_cgroup_headroom();
        println!(
            "CRAFT-RIG v0.8 CACHE DIET COMPLETE: gate_target={} | registry_cache={} | git_db={} | orphan_pkg_lock={} | tmp_sysroot={} | stale_pkgconfig_shim={} | MemAvail={:.0}/{:.0} MiB (Shmem={:.0} MiB)",
            rep.removed_gate_target,
            rep.removed_registry_cache,
            rep.removed_git_db,
            rep.removed_orphan_package_lock,
            rep.removed_tmp_sysroot,
            rep.removed_stale_pkgconfig_shim,
            mem.effective_avail_mib,
            mem.total_mib,
            mem.shmem_mib
        );
        return ExitCode::SUCCESS;
    }

    if cmd == "migrate-brand" {
        let plan_rel = args
            .windows(2)
            .find(|w| w[0] == "--plan")
            .map(|w| w[1].as_str())
            .unwrap_or("craft-rig/BRAND_MIGRATION.json");
        let plan_path = repo_root.join(plan_rel);
        let raw_plan = match fs::read_to_string(&plan_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("migrate-brand failed reading {}: {e}", plan_path.display());
                return ExitCode::from(1);
            }
        };
        let plan = match BrandMigrationPlan::from_json_str(&raw_plan) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("migrate-brand JSON parse error: {e}");
                return ExitCode::from(1);
            }
        };
        match execute_brand_migration(&repo_root, &plan_path, &plan) {
            Ok(rec) => {
                println!(
                    "========================================================================"
                );
                println!("CRAFT-RIG v0.8 ATOMIC BRAND & CRYPTOGRAPHIC HASH-CHAIN MIGRATION GREEN!");
                println!(
                    "  moved_paths={} | rewritten_files={} | governance_files={} | resorted_lockfiles={} | residual_legacy_hits={}",
                    rec.moved_paths,
                    rec.rewritten_files,
                    rec.written_governance_files,
                    rec.resorted_lockfiles,
                    rec.residual_legacy_hits
                );
                println!(
                    "========================================================================"
                );
                return ExitCode::SUCCESS;
            }
            Err(err) => {
                eprintln!("CRAFT-RIG MIGRATE-BRAND FAILED: {err}");
                return ExitCode::from(1);
            }
        }
    }

    if cmd == "reseal-hashes" {
        let mono_dir = args
            .windows(2)
            .find(|w| w[0] == "--mono-dir")
            .map(|w| w[1].as_str())
            .unwrap_or("vectracraft-mono");
        let baseline_rel =
            format!("{mono_dir}/source-qualification/baseline-repeatability-v1.json");
        match reseal_workspace_hash_chains(&repo_root, mono_dir, &baseline_rel, "STATE.json") {
            Ok((sm_cnt, st_cnt)) => {
                println!(
                    "CRAFT-RIG v0.8 RESEAL-HASHES GREEN: SOURCE-SHA256.json entries={sm_cnt} | STATE.json hashes={st_cnt}"
                );
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("reseal-hashes error: {e}");
                return ExitCode::from(1);
            }
        }
    }

    if cmd == "session-start" {
        let started = reset_session_clock();
        println!(
            "CRAFT-RIG v0.8 MARATHON CLOCK STARTED at epoch={started} (full session budget = {} minutes; chain consecutive bites & phases while reserving ~8m for final verify-green seal!)",
            target_secs / 60
        );
        return ExitCode::SUCCESS;
    }

    if cmd == "discover-discipline" {
        let disc = discover_discipline_archaeology(&repo_root);
        println!("========================================================================");
        println!(
            "CRAFT-RIG ARCHAEOLOGICAL DISCIPLINE SCAN : {}",
            disc.inferred_cartridge.profile_id
        );
        println!("SUMMARY : {}", disc.inferred_cartridge.philosophy_summary);
        for q in &disc.socratic_calibration_questions {
            println!("  * {q}");
        }
        println!("========================================================================");
        return ExitCode::SUCCESS;
    }

    let cfg_path = repo_root.join("craft-rig.json");
    let cfg = if cfg_path.exists() {
        match CraftRigRepoConfig::load_from_path(&cfg_path) {
            Ok(c) => c,
            Err(err) => {
                eprintln!("craft-rig config error: {err}");
                return ExitCode::from(1);
            }
        }
    } else {
        CraftRigRepoConfig::default()
    };

    if cmd == "fmt-workspace" {
        let check_only = args.iter().any(|a| a == "--check");
        match execute_fmt_workspace(&repo_root, &cfg, check_only, require_full_native) {
            Ok(()) => {
                println!(
                    "CRAFT-RIG v0.8 FMT-WORKSPACE GREEN (check_only={check_only}, edition-resolved, 0 MiB Zed git clone)"
                );
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("CRAFT-RIG FMT-WORKSPACE FAILED: {e}");
                return ExitCode::from(1);
            }
        }
    }

    let mut all_rs_files = BTreeMap::new();
    let mut all_rel_paths = Vec::new();
    walk_workspace_files(
        &repo_root,
        &repo_root,
        &mut all_rs_files,
        &mut all_rel_paths,
    );

    let mut scanned_only = BTreeMap::new();
    let mut raw_only = BTreeMap::new();
    let mut line_counts_only = BTreeMap::new();
    let mut ui_subset = BTreeMap::new();
    let mut file_digests = BTreeMap::new();
    let mut file_digests_and_lines = BTreeMap::new();
    let mut total_lines = 0_usize;

    for (rel, (raw, scanned)) in &all_rs_files {
        if !cfg.scan_roots.is_empty() && !cfg.scan_roots.iter().any(|r| rel.starts_with(r)) {
            continue;
        }
        total_lines += scanned.line_count;
        let hex = sha256_hex(raw.as_bytes());
        file_digests.insert(rel.clone(), hex.clone());
        file_digests_and_lines.insert(rel.clone(), (hex, scanned.line_count));
        line_counts_only.insert(rel.clone(), scanned.line_count);
        scanned_only.insert(rel.clone(), scanned.clone());
        raw_only.insert(rel.clone(), raw.clone());
        if rel.starts_with(&cfg.ui_src_dir) {
            ui_subset.insert(rel.clone(), (raw.clone(), scanned.clone()));
        }
    }

    let hardening_ledger_path = repo_root.join("craft-rig/CRATE_HARDENING_LEDGER.json");
    let gate_receipt_path = repo_root.join("craft-rig/VERIFICATION_GATE_RECEIPT.json");
    let clipboard_state_path = repo_root.join("craft-rig/CLIPBOARD_WALK.json");
    let live_crate_merkles =
        compute_per_crate_merkle_digests(&cfg.hardening_target_crates, &file_digests);

    if cmd == "record-crate-hardened" {
        let Some(target_crate) = args
            .windows(2)
            .find(|w| w[0] == "--crate")
            .map(|w| w[1].trim_end_matches('/'))
        else {
            eprintln!("usage: craft-rig record-crate-hardened --crate <crate_rel_dir>");
            return ExitCode::from(1);
        };
        let Some(crate_sha) = live_crate_merkles.get(target_crate) else {
            eprintln!(
                "record-crate-hardened: crate `{target_crate}` not found among configured hardening_target_crates {:?}",
                cfg.hardening_target_crates
            );
            return ExitCode::from(1);
        };
        let mut ledger = load_crate_hardening_ledger(&hardening_ledger_path);
        ledger.insert(target_crate.to_string(), crate_sha.clone());
        if let Err(e) = save_crate_hardening_ledger(&hardening_ledger_path, &ledger) {
            eprintln!("failed saving CRATE_HARDENING_LEDGER.json: {e}");
            return ExitCode::from(1);
        }
        let (done, total, next_c) = evaluate_crate_hardening_progress(
            &cfg.hardening_target_crates,
            &live_crate_merkles,
            &ledger,
        );
        println!(
            "CRAFT-RIG v0.8 CRATE HARDENING RECORDED: `{target_crate}` -> {} ({done}/{total} crates hardened at HEAD; next={:?})",
            &crate_sha[..16],
            next_c
        );
        return ExitCode::SUCCESS;
    }

    if cmd == "start-clipboard-walk" {
        let scope = args
            .windows(2)
            .find(|w| w[0] == "--scope")
            .map(|w| w[1].as_str())
            .unwrap_or("ALL");
        let bite = parse_usize_flag(&args, "--rooms-per-bite", DEFAULT_CLIPBOARD_ROOMS_PER_BITE);
        let (state, first_slice) = start_fresh_clipboard_walk(&raw_only, scope, bite);
        if let Err(e) = save_clipboard_walk_state(&clipboard_state_path, &state) {
            eprintln!("failed saving CLIPBOARD_WALK.json: {e}");
            return ExitCode::from(1);
        }
        print_clipboard_bite_rooms(&state, &first_slice);
        return ExitCode::SUCCESS;
    }

    if cmd == "clipboard-next" {
        let advance = parse_usize_flag(&args, "--advance", 0);
        let tickets_added = parse_usize_flag(&args, "--tickets-added", 0);
        let mut state = load_clipboard_walk_state(&clipboard_state_path);
        if !state.active && state.total_rooms_snapshot == 0 {
            let (fresh, _) =
                start_fresh_clipboard_walk(&raw_only, "ALL", DEFAULT_CLIPBOARD_ROOMS_PER_BITE);
            state = fresh;
        }
        let next_slice =
            advance_or_peek_clipboard_walk(&mut state, &raw_only, advance, tickets_added);
        if let Err(e) = save_clipboard_walk_state(&clipboard_state_path, &state) {
            eprintln!("failed saving CLIPBOARD_WALK.json: {e}");
            return ExitCode::from(1);
        }
        print_clipboard_bite_rooms(&state, &next_slice);
        return ExitCode::SUCCESS;
    }

    if cmd == "stop-clipboard-walk" {
        let mut state = load_clipboard_walk_state(&clipboard_state_path);
        state.active = false;
        if let Err(e) = save_clipboard_walk_state(&clipboard_state_path, &state) {
            eprintln!("failed saving CLIPBOARD_WALK.json: {e}");
            return ExitCode::from(1);
        }
        println!(
            "CRAFT-RIG v0.8 CLIPBOARD WALK PAUSED/STOPPED at {}/{} rooms (tickets_logged={})",
            state.cursor_index, state.total_rooms_snapshot, state.tickets_logged_this_walk
        );
        return ExitCode::SUCCESS;
    }

    let clipboard_state = load_clipboard_walk_state(&clipboard_state_path);
    let hardening_ledger = load_crate_hardening_ledger(&hardening_ledger_path);
    let (hardened_done, hardened_total, next_unhardened_crate) = evaluate_crate_hardening_progress(
        &cfg.hardening_target_crates,
        &live_crate_merkles,
        &hardening_ledger,
    );

    let mut state_ledgers = Vec::new();
    for anchor in &cfg.oracle_anchor_files {
        if let Ok(txt) = fs::read_to_string(repo_root.join(anchor)) {
            state_ledgers.push(txt);
        }
    }

    let mut discipline_rep = audit_workspace_against_discipline(
        &cfg.discipline_cartridge,
        &all_rel_paths,
        &scanned_only,
        &state_ledgers,
    );
    if let Some(orphan_lock_msg) = detect_orphan_zero_dep_package_lock(&repo_root) {
        discipline_rep
            .forbidden_file_hits
            .push(("package-lock.json".to_string(), orphan_lock_msg));
    }

    let ui_contract_rep = audit_ui_contracts_with_test_blocks(
        &scanned_only,
        &raw_only,
        &cfg.ui_src_dir,
        &cfg.retired_ui_member_tokens,
    );

    let staged_set: BTreeSet<String> = cfg
        .staged_doorknobs
        .iter()
        .map(|s| s.trim_end_matches('(').to_string())
        .collect();

    let doorknob_res =
        verify_ui_doorknobs_balanced(&ui_subset, &cfg.enforced_doorknobs, &cfg.staged_doorknobs);
    let doorknobs_wired = cfg
        .enforced_doorknobs
        .len()
        .saturating_sub(doorknob_res.missing_enforced_tokens.len());

    let dead_candidates = scan_workspace_dead_code_candidates(
        &scanned_only,
        &cfg.sdk_public_prefixes,
        &staged_set,
        &cfg.tidy_verified_keep,
    );
    let spoke_rep = audit_spoke_ceilings_and_sideways_web(
        &scanned_only,
        cfg.soft_warn_lines,
        cfg.hard_ceiling_lines,
        &cfg.grandfathered_line_budgets,
        &cfg.ui_src_dir,
    );

    let active_interrupt = fs::read_to_string(repo_root.join("craft-rig/INGEST_QUEUE.json"))
        .ok()
        .and_then(|q| inspect_pending_ingest_bite(&q));

    let baton_path = repo_root.join("docs/FLEET_BATON.json");
    let baton_snap = match fs::read_to_string(&baton_path) {
        Ok(baton_raw) => inspect_live_fleet_baton(&baton_raw, &file_digests_and_lines),
        Err(_) => LiveBatonSnapshot {
            unread_400_line_rooms: 0,
            open_easy: 0,
            open_medium: 0,
            next_hard_card: None,
            clean_baseline_green_gate_verified: true,
        },
    };
    let open_hard_count = baton_snap.next_hard_card.as_ref().map_or(0, |(_, n)| *n);

    let shopkeeper_plan = plan_shopkeeper_upkeep_shift(
        &spoke_rep.grandfathered_split_backlog,
        &line_counts_only,
        cfg.soft_warn_lines,
        baton_snap.open_easy,
        baton_snap.open_medium,
        open_hard_count,
        dead_candidates.len(),
    );

    if cmd == "shopkeeper-plan" {
        println!("========================================================================");
        println!("CRAFT-RIG v0.8 SHOPKEEPER UPKEEP PLAN (CALM ONE-AISLE SHIFT — MODEL-AGNOSTIC)");
        println!(
            "  MAX_FILES_TO_SPLIT_THIS_SHIFT : {} (anti-panic cap: NEVER shatter multi-thousand-line files at once!)",
            shopkeeper_plan.max_files_to_split_this_shift
        );
        match &shopkeeper_plan.single_chunk_peel {
            Some(peel) => {
                println!(
                    "  1. SINGLE LEAF-SPOKE PEEL     : `{}` ({} lines, current budget ceiling={}L)",
                    peel.target_file, peel.current_lines, peel.current_budget_ceiling
                );
                println!(
                    "     -> Extract STRICTLY ONE cohesive `{}..={}`-line leaf spoke (pure structs, helpers, or out-of-line tests)",
                    peel.peel_lines_min, peel.peel_lines_max
                );
                println!(
                    "     -> Zero algorithm edits, zero sideways spoke imports; lower `grandfathered_line_budgets[\"{}\"]` to `<= {}` in `craft-rig.json`.",
                    peel.target_file, peel.recommended_new_budget_ceiling
                );
            }
            None => {
                println!(
                    "  1. SINGLE LEAF-SPOKE PEEL     : None needed (0 oversized monoliths pending peel)"
                );
            }
        }
        println!(
            "  2. EASY (`TIER_1`) TICKET CAP : fix <= {} card(s) this shift ({} open in `docs/FLEET_BATON.json`)",
            shopkeeper_plan.easy_cards_this_shift_cap, shopkeeper_plan.easy_cards_available
        );
        println!(
            "  3. DEAD-HELPER SWEEP CAP      : prune/demote <= {} symbol(s) this shift ({} candidate(s) in `audit-tidy`)",
            shopkeeper_plan.dead_helpers_this_shift_cap, shopkeeper_plan.dead_helpers_available
        );
        for cand in dead_candidates
            .iter()
            .take(shopkeeper_plan.dead_helpers_this_shift_cap)
        {
            println!(
                "     - [{:?}] `{}` in {}",
                cand.class, cand.symbol_or_file, cand.declaring_file
            );
        }
        println!(
            "  4. PARKED FOR DEEP AUDIT      : {} Medium (`TIER_2`) + {} Hard (`TIER_3`) card(s) -> LEAVE UNTOUCHED!",
            shopkeeper_plan.parked_medium_cards_untouched,
            shopkeeper_plan.parked_hard_cards_untouched
        );
        println!("========================================================================");
        return ExitCode::SUCCESS;
    }

    let tree_merkle = merkle_tree_hex(&file_digests);
    let seal_merkle = build_combined_seal_merkle(&repo_root, &cfg, &file_digests);
    let existing_receipt = load_verification_gate_receipt(&gate_receipt_path);
    let unverified_seal_reason = check_release_seal_freshness_with_policy(
        existing_receipt.as_ref(),
        &seal_merkle,
        baton_snap.clean_baseline_green_gate_verified,
        require_full_native,
    );

    let mem_tel = read_linux_memory_and_cgroup_headroom();
    let elapsed_secs = read_or_init_elapsed_secs();
    let hard_web_violations =
        spoke_rep.hard_ceiling_violations.len() + spoke_rep.sideways_spoke_imports.len();
    let total_discipline_and_contract_violations =
        discipline_rep.total_violations() + ui_contract_rep.violations.len();

    let priority_stage = decide_priority_stage(&PriorityStageInputs {
        active_interrupt,
        discipline_violations: total_discipline_and_contract_violations,
        pending_doorknobs: doorknob_res.pending_staged_tokens.len(),
        hard_web_violations,
        unread_rooms: baton_snap.unread_400_line_rooms,
        open_easy: baton_snap.open_easy,
        open_medium: baton_snap.open_medium,
        next_hard_card: baton_snap.next_hard_card.clone(),
        dead_candidates: dead_candidates.len(),
        unverified_seal_reason: unverified_seal_reason.clone(),
        container_ram_mib: mem_tel.total_mib,
    });

    let live_recommended = recommend_next_stage_v08(
        &priority_stage,
        next_unhardened_crate.as_deref(),
        (hardened_done, hardened_total),
        &clipboard_state,
        Some(&shopkeeper_plan),
    );

    let scoreboard_snap = build_live_scoreboard_snapshot(
        &cfg,
        scanned_only.len(),
        total_lines,
        &seal_merkle,
        &tree_merkle,
        unverified_seal_reason.as_deref(),
        existing_receipt.as_ref(),
        &live_crate_merkles,
        &hardening_ledger,
        hardened_done,
        hardened_total,
        next_unhardened_crate.as_deref(),
        &baton_snap,
        discipline_rep.total_violations(),
        ui_contract_rep.violations.len(),
        doorknobs_wired,
        cfg.enforced_doorknobs.len(),
    );
    let scoreboard_extras =
        build_v08_scoreboard_extras(&clipboard_state, &shopkeeper_plan, &live_recommended);

    if cmd == "sync-scoreboard" {
        match sync_sandbox_cloud_scoreboard_v08(&repo_root, &scoreboard_snap, &scoreboard_extras) {
            Ok(paths) => {
                let rels: Vec<String> = paths
                    .iter()
                    .map(|p| {
                        p.strip_prefix(&repo_root)
                            .unwrap_or(p)
                            .to_string_lossy()
                            .to_string()
                    })
                    .collect();
                println!(
                    "CRAFT-RIG v0.8 CLOUD BUILD SCOREBOARD SYNCED ({} file(s)): {:?} | recommended=[Slot {}] {}",
                    rels.len(),
                    rels,
                    live_recommended.slot,
                    live_recommended.headline
                );
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("sync-scoreboard failed: {e}");
                return ExitCode::from(1);
            }
        }
    }

    let marathon_dir = evaluate_marathon_pacing(
        elapsed_secs,
        target_secs,
        mem_tel.effective_avail_mib,
        &priority_stage,
    );

    match cmd {
        "optimal-batches" => {
            let (b_e, c_e) =
                optimal_tier_batch_size(0.96, 45.0, 6.0, 0.05, 1100.0, 45.0, mem_tel.total_mib);
            let (b_m, c_m) =
                optimal_tier_batch_size(0.84, 45.0, 18.0, 4.5, 1300.0, 220.0, mem_tel.total_mib);
            let (b_h, c_h) =
                optimal_tier_batch_size(0.45, 45.0, 60.0, 35.0, 1650.0, 450.0, mem_tel.total_mib);
            println!(
                "CRAFT-RIG BATCH SCHEDULE (MemTotal={:.0} MiB, EffectiveAvail={:.0} MiB, Shmem={:.0} MiB): Easy={b_e} ({c_e:.1}s/card) | Medium={b_m} ({c_m:.1}s/card) | Hard={b_h} ({c_h:.1}s/card, singleton locked)",
                mem_tel.total_mib, mem_tel.effective_avail_mib, mem_tel.shmem_mib
            );
            ExitCode::SUCCESS
        }
        "audit-ui-contracts" => {
            println!(
                "CRAFT-RIG v0.8 UI CONTRACT & TEST-HARNESS REFEREE: scanned_ui_files={} | indexed_crates={} | indexed_pub_structs={} | violations={}",
                ui_contract_rep.scanned_ui_files,
                ui_contract_rep.indexed_crates,
                ui_contract_rep.indexed_public_structs,
                ui_contract_rep.violations.len()
            );
            for v in &ui_contract_rep.violations {
                eprintln!(
                    "  [{:?}] {} (`{}`): {}",
                    v.kind, v.file_path, v.subject, v.detail
                );
            }
            if !ui_contract_rep.violations.is_empty() {
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        "audit-discipline" => {
            println!(
                "CRAFT-RIG DISCIPLINE CARTRIDGE AUDIT (`{}`): total_violations={}",
                discipline_rep.profile_id,
                discipline_rep.total_violations()
            );
            for (f, ext) in &discipline_rep.forbidden_file_hits {
                eprintln!("  FORBIDDEN FILE ARTIFACT (`{ext}`): {f}");
            }
            for (f, pat) in &discipline_rep.banned_pattern_hits {
                eprintln!("  BANNED PRODUCTION TOKEN (`{pat}`): {f}");
            }
            for (f, rule) in &discipline_rep.layer_import_violations {
                eprintln!("  LAYER BOUNDARY VIOLATION (`{rule}`): {f}");
            }
            for gate in &discipline_rep.usurped_human_gates {
                eprintln!("  USURPED HUMAN SENSORY GATE (must stay human-signed): {gate}");
            }
            if discipline_rep.total_violations() > 0 {
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        "audit-doorknobs" => {
            println!(
                "CRAFT-RIG DOORKNOB AUDIT ({}): {} UI files scanned | missing_enforced={} | pending_staged={} | dead_shims={}",
                cfg.project_name,
                ui_subset.len(),
                doorknob_res.missing_enforced_tokens.len(),
                doorknob_res.pending_staged_tokens.len(),
                doorknob_res.dead_code_shim_files.len()
            );
            if !doorknob_res.missing_enforced_tokens.is_empty()
                || !doorknob_res.dead_code_shim_files.is_empty()
            {
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        "audit-tidy" => {
            println!(
                "CRAFT-RIG v0.8 TIDY & ANTI-WEB REPORT ({}): {} .rs files ({total_lines} lines)",
                cfg.project_name,
                scanned_only.len()
            );
            println!(
                "  Unreviewed Dead/Zombie Candidates : {} (staged_protected={}, tidy_verified_keep_rules={})",
                dead_candidates.len(),
                staged_set.len(),
                cfg.tidy_verified_keep.len()
            );
            for cand in dead_candidates.iter().take(30) {
                println!(
                    "    - [{:?}] `{}` in {}",
                    cand.class, cand.symbol_or_file, cand.declaring_file
                );
            }
            if hard_web_violations > 0 {
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        "verify-green" => {
            let static_only = args.iter().any(|a| a == "--static-only");
            let force_fresh = args.iter().any(|a| a == "--fresh");
            let only_step_filter = args
                .windows(2)
                .find(|w| w[0] == "--only-step")
                .map(|w| w[1].as_str());

            let mut oracle_buf = Vec::new();
            for rel in &cfg.oracle_anchor_files {
                let p = repo_root.join(rel);
                if let Ok(bytes) = fs::read(&p) {
                    oracle_buf.extend_from_slice(rel.as_bytes());
                    oracle_buf.extend_from_slice(&bytes);
                }
            }
            let live_oracle = sha256_hex(&oracle_buf);
            let open_total = baton_snap.open_easy + baton_snap.open_medium + open_hard_count;

            for v in &ui_contract_rep.violations {
                eprintln!(
                    "  [UI_CONTRACT_VIOLATION {:?}] {} (`{}`): {}",
                    v.kind, v.file_path, v.subject, v.detail
                );
            }

            let witness = match mint_machine_green_witness_v06(
                &GreenWitnessInputs {
                    tree_merkle_sha256: &tree_merkle,
                    live_oracle_sha256: &live_oracle,
                    locked_oracle_sha256: &live_oracle,
                    discipline_violations: discipline_rep.total_violations(),
                    missing_enforced_doorknobs: doorknob_res.missing_enforced_tokens.len(),
                    dead_shim_files: doorknob_res.dead_code_shim_files.len(),
                    hard_topology_violations: hard_web_violations,
                    open_defect_cards: open_total,
                    unread_rooms: baton_snap.unread_400_line_rooms,
                },
                ui_contract_rep.violations.len(),
            ) {
                Ok(w) => w,
                Err(reason) => {
                    eprintln!("VERIFY_GREEN_REJECTED (static/contract referee): {reason}");
                    return ExitCode::from(1);
                }
            };

            let mut minted_tier = SEAL_TIER_FULL_NATIVE.to_string();
            let mut sealed_rec_opt: Option<VerificationGateReceipt> = existing_receipt.clone();

            if !static_only {
                println!(
                    "CRAFT-RIG v0.8 TIME-SLICED COMPILE & UI-CONTRACT REFEREE (max_wall_secs={max_wall_secs}s, shared_rmeta=true, require_full_native={require_full_native})..."
                );
                let _ = io::stdout().flush();
                let opts = GateRunOptions {
                    seal_merkle: &seal_merkle,
                    receipt_path: &gate_receipt_path,
                    force_fresh,
                    only_step_filter,
                    require_full_native,
                    max_wall_secs,
                    ui_contract_rep: &ui_contract_rep,
                };
                match execute_full_compile_and_ci_gates(&repo_root, &cfg, &opts) {
                    Ok(GateExecutionOutcome::FullySealed(rec)) => {
                        minted_tier = rec.verification_tier.clone();
                        sealed_rec_opt = Some(rec);
                        if only_step_filter.is_none() {
                            let _ = set_baton_clean_baseline_verified(&baton_path, true);
                        }
                    }
                    Ok(GateExecutionOutcome::TimeSliceCheckpointed {
                        receipt,
                        elapsed_secs,
                    }) => {
                        let partial_snap = build_live_scoreboard_snapshot(
                            &cfg,
                            scanned_only.len(),
                            total_lines,
                            &seal_merkle,
                            &tree_merkle,
                            Some(
                                "partial time-slice checkpoint saved; run verify-green once more to seal",
                            ),
                            Some(&receipt),
                            &live_crate_merkles,
                            &hardening_ledger,
                            hardened_done,
                            hardened_total,
                            next_unhardened_crate.as_deref(),
                            &baton_snap,
                            discipline_rep.total_violations(),
                            ui_contract_rep.violations.len(),
                            doorknobs_wired,
                            cfg.enforced_doorknobs.len(),
                        );
                        let _ = sync_sandbox_cloud_scoreboard_v08(
                            &repo_root,
                            &partial_snap,
                            &scoreboard_extras,
                        );
                        println!(
                            "CRAFT_RIG_VERIFY_SLICE_CHECKPOINTED::saved_steps={}::elapsed={elapsed_secs}s (exiting 0 safely below 6m sandbox timeout; run `craft-rig verify-green` again immediately to finish remaining steps!)",
                            receipt.completed_gate_steps.len()
                        );
                        return ExitCode::SUCCESS;
                    }
                    Err(gate_err) => {
                        eprintln!("VERIFY_GREEN_REJECTED (compile/CI referee): {gate_err}");
                        return ExitCode::from(1);
                    }
                }
            }

            let post_snap = build_live_scoreboard_snapshot(
                &cfg,
                scanned_only.len(),
                total_lines,
                &seal_merkle,
                &tree_merkle,
                if only_step_filter.is_some() {
                    unverified_seal_reason.as_deref()
                } else {
                    None
                },
                sealed_rec_opt.as_ref(),
                &live_crate_merkles,
                &hardening_ledger,
                hardened_done,
                hardened_total,
                next_unhardened_crate.as_deref(),
                &baton_snap,
                discipline_rep.total_violations(),
                ui_contract_rep.violations.len(),
                doorknobs_wired,
                cfg.enforced_doorknobs.len(),
            );
            let post_stage = if only_step_filter.is_some() {
                priority_stage
            } else {
                RigStageSummary::ConvergedGreen
            };
            let post_recommended = recommend_next_stage_v08(
                &post_stage,
                next_unhardened_crate.as_deref(),
                (hardened_done, hardened_total),
                &clipboard_state,
                Some(&shopkeeper_plan),
            );
            let post_extras =
                build_v08_scoreboard_extras(&clipboard_state, &shopkeeper_plan, &post_recommended);
            let _ = sync_sandbox_cloud_scoreboard_v08(&repo_root, &post_snap, &post_extras);

            println!("{witness}::tier={minted_tier}");
            let post_mem = read_linux_memory_and_cgroup_headroom();
            let post_dir = evaluate_marathon_pacing(
                read_or_init_elapsed_secs(),
                target_secs,
                post_mem.effective_avail_mib,
                &post_stage,
            );
            print_marathon_banner_and_menu(
                &post_dir,
                &post_stage,
                dead_candidates.len(),
                &spoke_rep.grandfathered_split_backlog,
                next_unhardened_crate.as_deref(),
                (hardened_done, hardened_total),
                &clipboard_state,
                &shopkeeper_plan,
            );
            ExitCode::SUCCESS
        }
        _ => {
            let _ =
                sync_sandbox_cloud_scoreboard_v08(&repo_root, &scoreboard_snap, &scoreboard_extras);
            println!("========================================================================");
            println!(
                "CRAFT-RIG v0.8 STATUS : project=`{}` | cartridge=`{}` | files={} ({total_lines} lines)",
                cfg.project_name,
                cfg.discipline_cartridge.profile_id,
                scanned_only.len()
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
            println!(
                "DISCIPLINE       : violations={} (forbidden_files={}, banned_tokens={}, layer_breaches={}, usurped_human_gates={})",
                discipline_rep.total_violations(),
                discipline_rep.forbidden_file_hits.len(),
                discipline_rep.banned_pattern_hits.len(),
                discipline_rep.layer_import_violations.len(),
                discipline_rep.usurped_human_gates.len()
            );
            println!(
                "UI CONTRACTS     : violations={} (prod+test ui_files={}, indexed_crates={}, indexed_pub_structs={})",
                ui_contract_rep.violations.len(),
                ui_contract_rep.scanned_ui_files,
                ui_contract_rep.indexed_crates,
                ui_contract_rep.indexed_public_structs
            );
            println!(
                "DOORKNOBS        : enforced_ok={}/{} | staged_pending={} | dead_shims={}",
                doorknobs_wired,
                cfg.enforced_doorknobs.len(),
                doorknob_res.pending_staged_tokens.len(),
                doorknob_res.dead_code_shim_files.len()
            );
            println!(
                "PATROL & QUEUES  : unread_400L_rooms={} | easy={} | medium={} | hard={:?}",
                baton_snap.unread_400_line_rooms,
                baton_snap.open_easy,
                baton_snap.open_medium,
                baton_snap.next_hard_card
            );
            println!(
                "CLIPBOARD WALK   : active={} | scope=`{}` | progress={}/{} rooms | tickets_filed={}",
                clipboard_state.active,
                clipboard_state.scope_prefix,
                clipboard_state.cursor_index,
                clipboard_state.total_rooms_snapshot,
                clipboard_state.tickets_logged_this_walk
            );
            println!(
                "SHOPKEEPER SHIFT : {}",
                shopkeeper_plan.short_scoreboard_summary()
            );
            println!(
                "CRATE HARDENING  : hardened_at_head={hardened_done}/{hardened_total} | next_unhardened={}",
                next_unhardened_crate
                    .as_deref()
                    .unwrap_or("ALL_HARDENED_AT_HEAD")
            );
            match (&unverified_seal_reason, existing_receipt.as_ref()) {
                (None, Some(rec)) => println!(
                    "RELEASE SEAL     : VERIFIED_AT_HEAD (tier={}, headless={:?}, deferred_gui={:?})",
                    rec.verification_tier,
                    rec.headless_clutch_manifests,
                    rec.deferred_native_gui_manifests
                ),
                (None, None) => println!("RELEASE SEAL     : VERIFIED_AT_HEAD"),
                (Some(reason), _) => println!("RELEASE SEAL     : PENDING_FULL_SEAL ({reason})"),
            }
            println!("SCOREBOARD       : craft-rig/CLOUD_BUILD_SCOREBOARD.html (v0.8 auto-synced)");
            println!("ACTIVE STAGE     : {priority_stage:?}");
            print_marathon_banner_and_menu(
                &marathon_dir,
                &priority_stage,
                dead_candidates.len(),
                &spoke_rep.grandfathered_split_backlog,
                next_unhardened_crate.as_deref(),
                (hardened_done, hardened_total),
                &clipboard_state,
                &shopkeeper_plan,
            );
            ExitCode::SUCCESS
        }
    }
}
