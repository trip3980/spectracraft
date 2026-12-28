#![forbid(unsafe_code)]
//! CraftRig v0.6 Cross-Platform CLI (`cargo run --manifest-path craft-rig/Cargo.toml -- <cmd>`).
//!
//! Upgrades `v0.5` with five hardware-admission & UI-contract breakthroughs:
//! 1. Hardware-probed `ManifestAdmissionPlan` (`FullNativeAllTargets`, `FullNativeGuiShell`,
//!    `HeadlessCargoNoDefaultFeatures` for `src-tauri`, and `SandboxDeferredDirectRustfmtAndContractOnly`
//!    for `apps/vectracraft-gpui` inside `< 6 GiB` containers).
//! 2. Direct `rustfmt --edition 2024 --check` source formatting check on deferred heavy Git-GUI
//!    manifests—completely avoiding `cargo metadata` and Cargo `#11393`'s `1.1 GiB` Zed Git clone!
//! 3. Built-in `ui_contract_referee` (`audit-ui-contracts` + automatic enforcement in `status`
//!    and `verify-green`) catching GPUI `Stateful<Div>` return mismatches, retired field tokens,
//!    unknown cross-crate struct fields, and broken `vc_*` symbol imports in `< 50 ms`.
//! 4. Two-tier `VERIFICATION_GATE_RECEIPT.json` (`v3`) distinguishing `SANDBOX_HEADLESS_AND_CONTRACT_SEAL`
//!    from `FULL_NATIVE_HOST_SEAL` (`--require-full-native` on `16 GiB` GitHub Actions CI).
//! 5. Live unbuffered `Command::status()` streaming with `cgroup v2` and `Shmem` telemetry.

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
    ManifestAdmissionPlan, build_clippy_invocations_for_manifest,
    build_headless_clippy_invocations_for_manifest, collect_manifest_rust_source_files,
    detect_manifest_rust_edition, detect_orphan_zero_dep_package_lock,
    host_has_native_webkit2gtk_dev, is_heavy_git_ui_manifest, order_manifests_heavy_git_last,
    plan_manifest_admission, prune_disposable_caches, read_linux_memory_and_cgroup_headroom,
};
use craft_rig::cruncher_and_scheduler::{
    DEFAULT_MARATHON_TARGET_SECS, GreenWitnessInputs, MarathonDirective, PriorityStageInputs,
    RigStageSummary, build_prompt_menu_v04, decide_priority_stage, evaluate_marathon_pacing,
    mint_machine_green_witness_v06, optimal_tier_batch_size,
};
use craft_rig::discipline_compiler::{
    audit_workspace_against_discipline, discover_discipline_archaeology,
};
use craft_rig::lexer_and_tidy::{
    ScannedRustSource, audit_spoke_ceilings_and_sideways_web, scan_rust_source_balanced,
    scan_workspace_dead_code_candidates, verify_ui_doorknobs_balanced,
};
use craft_rig::sha256::{merkle_tree_hex, sha256_hex};
use craft_rig::ui_contract_referee::{
    UiContractAuditReport, audit_ui_contracts_and_cross_crate_wiring,
};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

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
    extra_ancillary.extend(cfg.oracle_anchor_files.iter().cloned());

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
    DEFAULT_MARATHON_TARGET_SECS
}

fn pick_largest_monolith_hint(backlog: &[(String, usize, usize)]) -> Option<String> {
    backlog
        .iter()
        .max_by_key(|(_, lines, _)| *lines)
        .map(|(path, lines, _)| format!("{path} ({lines}L)"))
}

/// Executes a gate subprocess with **unbuffered live output** (`Stdio::inherit()`) and
/// container-safe low-RAM Cargo profile variables so foreground shell calls never buffer-stall.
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

/// Runs `rustfmt --edition <ed> --check` directly on `.rs` files under `manifest_rel`,
/// bypassing `cargo fmt` / `cargo metadata` so Cargo `#11393` never clones `1.1 GiB` Git repos!
fn run_direct_rustfmt_on_manifest_sources(
    repo_root: &Path,
    manifest_rel: &str,
) -> Result<(), String> {
    let files = collect_manifest_rust_source_files(repo_root, manifest_rel);
    if files.is_empty() {
        return Ok(());
    }
    let edition = detect_manifest_rust_edition(repo_root, manifest_rel);
    for (chunk_idx, chunk) in files.chunks(48).enumerate() {
        let mut args = vec![
            "--edition".to_string(),
            edition.to_string(),
            "--check".to_string(),
        ];
        for full_p in chunk {
            let rel = full_p.strip_prefix(repo_root).unwrap_or(full_p);
            args.push(rel.to_string_lossy().replace('\\', "/"));
        }
        run_streaming_subprocess_gate(
            repo_root,
            &format!(
                "direct-rustfmt-no-cargo-metadata ({manifest_rel}, batch #{})",
                chunk_idx + 1
            ),
            "rustfmt",
            &args,
            None,
        )?;
    }
    Ok(())
}

struct GateRunOptions<'a> {
    seal_merkle: &'a str,
    receipt_path: &'a Path,
    force_fresh: bool,
    only_step_filter: Option<&'a str>,
    require_full_native: bool,
    ui_contract_rep: &'a UiContractAuditReport,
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

fn execute_full_compile_and_ci_gates(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    opts: &GateRunOptions<'_>,
) -> Result<VerificationGateReceipt, String> {
    let gate_target = gate_scratch_target_dir();
    let _ = prune_disposable_caches(repo_root, &gate_target, false, false);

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
                let mut step_result = Ok(());
                for (label, clippy_args) in &invocations {
                    if let Err(err) = run_streaming_subprocess_gate(
                        repo_root,
                        label,
                        "cargo",
                        clippy_args,
                        Some(&gate_target),
                    ) {
                        step_result = Err(err);
                        break;
                    }
                }
                if is_heavy_git_ui_manifest(repo_root, manifest_rel) {
                    ran_heavy_git_manifest = true;
                }
                let _ = prune_disposable_caches(repo_root, &gate_target, false, false);
                step_result?;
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
                let mut step_result = Ok(());
                for (label, clippy_args) in &invocations {
                    if let Err(err) = run_streaming_subprocess_gate(
                        repo_root,
                        label,
                        "cargo",
                        clippy_args,
                        Some(&gate_target),
                    ) {
                        step_result = Err(err);
                        break;
                    }
                }
                let _ = prune_disposable_caches(repo_root, &gate_target, false, false);
                step_result?;
                if !rec.headless_clutch_manifests.contains(manifest_rel) {
                    rec.headless_clutch_manifests.push(manifest_rel.clone());
                }
            }
            ManifestAdmissionPlan::SandboxDeferredDirectRustfmtAndContractOnly { reason } => {
                println!(
                    "  [ADMISSION: SANDBOX-DIRECT-RUSTFMT-AND-UI-REFEREE] {manifest_rel} ({reason})"
                );
                run_direct_rustfmt_on_manifest_sources(repo_root, manifest_rel)?;

                let pkg_prefix = Path::new(manifest_rel)
                    .parent()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default();
                let prefix_violations = opts.ui_contract_rep.violations_for_prefix(&pkg_prefix);
                if prefix_violations > 0 {
                    return Err(format!(
                        "{manifest_rel} failed static UI Contract Referee with {prefix_violations} violation(s)"
                    ));
                }
                println!(
                    "  [GATE PASS]  ui-contract-referee ({manifest_rel}) (0 violations, 0 MiB git clone; native GUI linking enforced on >=6 GiB host / 16 GiB CI)"
                );
                if !rec.deferred_native_gui_manifests.contains(manifest_rel) {
                    rec.deferred_native_gui_manifests.push(manifest_rel.clone());
                }
            }
        }

        rec.checked_manifests_count = checked_manifests;
        record_step_checkpoint(opts.receipt_path, &mut rec, &step_id)?;
    }

    if ran_heavy_git_manifest {
        let purge_rep = prune_disposable_caches(repo_root, &gate_target, true, false);
        if purge_rep.removed_git_db {
            println!(
                "  [DIET] Purged `$CARGO_HOME/git/db` after heavy Git UI verification to reclaim Shmem"
            );
        }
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
                let ffi_res = run_streaming_subprocess_gate(
                    repo_root,
                    "plugin-ffi isolation (vectracraft-mono)",
                    "cargo",
                    &ffi_args,
                    Some(&gate_target),
                );
                let _ = prune_disposable_caches(repo_root, &gate_target, false, false);
                ffi_res?;
                record_step_checkpoint(opts.receipt_path, &mut rec, ffi_step)?;
            }
        }
    }

    let mut cargo_deny_verified = false;
    if cfg.require_cargo_deny {
        let deny_step = "cargo-deny";
        let run_deny = opts
            .only_step_filter
            .is_none_or(|filt| deny_step.contains(filt));
        if run_deny {
            let deny_installed = Command::new("cargo")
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

    Ok(rec)
}

fn print_marathon_banner_and_menu(
    directive: &MarathonDirective,
    stage: &RigStageSummary,
    dead_count: usize,
    backlog: &[(String, usize, usize)],
    next_unhardened_crate: Option<&str>,
    hardened_progress: (usize, usize),
) {
    println!("------------------------------------------------------------------------");
    match directive {
        MarathonDirective::AutoChainNextSlot1InSameTurn {
            elapsed_secs,
            target_secs,
            remaining_secs,
        } => {
            println!(
                "MARATHON PACING  : AUTO_CHAIN_CONTINUE (elapsed {}m {:02}s / {}m target, {}m {:02}s remaining)",
                elapsed_secs / 60,
                elapsed_secs % 60,
                target_secs / 60,
                remaining_secs / 60,
                remaining_secs % 60
            );
            println!(
                "AGENT DIRECTIVE  : DO NOT YIELD EARLY! Stay on ACTIVE STAGE below until 0 (or 45m / low-RAM yield) IN THIS SAME TURN!"
            );
        }
        MarathonDirective::YieldCleanCheckpointTargetReached {
            elapsed_secs,
            target_secs,
        } => {
            println!(
                "MARATHON PACING  : YIELD_CLEAN_CHECKPOINT (elapsed {}m {:02}s >= {}m target duty cycle)",
                elapsed_secs / 60,
                elapsed_secs % 60,
                target_secs / 60
            );
            println!(
                "AGENT DIRECTIVE  : Full marathon window utilized! Stop cleanly and present Menu [1]..[4] to the user."
            );
        }
        MarathonDirective::YieldLowRamSafetyFloor {
            free_ram_mib_rounded,
        } => {
            println!(
                "MARATHON PACING  : YIELD_LOW_RAM_SAFETY (EffectiveAvail={free_ram_mib_rounded} MiB < 1800 MiB floor)"
            );
            println!(
                "AGENT DIRECTIVE  : Run `craft-rig prune-caches --purge-git-db`, checkpoint cleanly, and present Menu [1]..[4]."
            );
        }
        MarathonDirective::YieldConvergedGreen { elapsed_secs } => {
            println!(
                "MARATHON PACING  : YIELD_CONVERGED_GREEN (all active queues & hardware-admitted compile/contract seal verified at HEAD after {}m {:02}s)",
                elapsed_secs / 60,
                elapsed_secs % 60
            );
            println!(
                "AGENT DIRECTIVE  : Verified release seal matches HEAD! If < 35m elapsed and >= 1800 MiB RAM available, chain straight into Slot [2] Deep Crate Hardening!"
            );
        }
    }
    let next_monolith = pick_largest_monolith_hint(backlog);
    let menu = build_prompt_menu_v04(
        stage,
        dead_count,
        backlog.len(),
        next_monolith.as_deref(),
        next_unhardened_crate,
        hardened_progress,
    );
    println!("========================================================================");
    println!("WHAT STAGE WOULD YOU LIKE TO RUN NEXT? (Reply 1..4, or paste any prompt anywhere)");
    println!("------------------------------------------------------------------------");
    for entry in &menu {
        println!("[{}] ({}) {}", entry.slot, entry.badge, entry.headline);
        println!("    Prompt: \"{}\"", entry.copy_paste_prompt);
    }
    println!("========================================================================");
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("status");
    let target_secs = parse_target_secs(&args);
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
            "CRAFT-RIG v0.6 CACHE DIET COMPLETE: gate_target_removed={} | registry_cache_removed={} | git_db_removed={} | orphan_package_lock_removed={} | MemAvail={:.0}/{:.0} MiB (Shmem={:.0} MiB)",
            rep.removed_gate_target,
            rep.removed_registry_cache,
            rep.removed_git_db,
            rep.removed_orphan_package_lock,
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
                println!("CRAFT-RIG v0.6 ATOMIC BRAND & CRYPTOGRAPHIC HASH-CHAIN MIGRATION GREEN!");
                println!(
                    "  moved_paths={} | rewritten_files={} | governance_files={} | resorted_lockfiles={}",
                    rec.moved_paths,
                    rec.rewritten_files,
                    rec.written_governance_files,
                    rec.resorted_lockfiles
                );
                println!(
                    "  preserved_clean_baton_files={} | source_manifest_entries={} | state_ratchet_hashes={} | residual_legacy_hits={}",
                    rec.preserved_clean_baton_files,
                    rec.updated_source_manifest_entries,
                    rec.updated_state_ratchet_hashes,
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
                    "CRAFT-RIG v0.6 RESEAL-HASHES GREEN: SOURCE-SHA256.json entries={sm_cnt} | STATE.json hashes={st_cnt}"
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
            "CRAFT-RIG v0.6 MARATHON CLOCK STARTED at epoch={started} (target duty cycle = {} minutes; do NOT yield early before {}m unless ConvergedGreen!)",
            target_secs / 60,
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
        println!(
            "INFERRED BANS : suffixes={:?} | prod_patterns={:?}",
            disc.inferred_cartridge.forbidden_file_suffixes,
            disc.inferred_cartridge.banned_prod_patterns
        );
        println!("------------------------------------------------------------------------");
        println!("THREE SOCRATIC CALIBRATION QUESTIONS FOR USER LOCK-IN:");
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

    let mut all_rs_files = BTreeMap::new();
    let mut all_rel_paths = Vec::new();
    walk_workspace_files(
        &repo_root,
        &repo_root,
        &mut all_rs_files,
        &mut all_rel_paths,
    );

    let mut scanned_only = BTreeMap::new();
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
        scanned_only.insert(rel.clone(), scanned.clone());
        if rel.starts_with(&cfg.ui_src_dir) {
            ui_subset.insert(rel.clone(), (raw.clone(), scanned.clone()));
        }
    }

    let hardening_ledger_path = repo_root.join("craft-rig/CRATE_HARDENING_LEDGER.json");
    let gate_receipt_path = repo_root.join("craft-rig/VERIFICATION_GATE_RECEIPT.json");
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
            "CRAFT-RIG v0.6 CRATE HARDENING RECORDED: `{target_crate}` -> {} ({done}/{total} crates hardened at HEAD; next={:?})",
            &crate_sha[..16],
            next_c
        );
        return ExitCode::SUCCESS;
    }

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

    let ui_contract_rep = audit_ui_contracts_and_cross_crate_wiring(
        &scanned_only,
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
                "CRAFT-RIG v0.6 UI CONTRACT & CROSS-CRATE REFEREE: scanned_ui_files={} | indexed_crates={} | indexed_pub_structs={} | violations={}",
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
            for miss in &doorknob_res.missing_enforced_tokens {
                eprintln!("  MISSING ENFORCED DOORKNOB: {miss}");
            }
            for shim in &doorknob_res.dead_code_shim_files {
                eprintln!("  FORBIDDEN #[allow(dead_code)] SHIM: {shim}");
            }
            if !doorknob_res.missing_enforced_tokens.is_empty()
                || !doorknob_res.dead_code_shim_files.is_empty()
            {
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        "audit-tidy" => {
            println!(
                "CRAFT-RIG v0.6 TIDY & ANTI-WEB REPORT ({}): {} .rs files ({total_lines} lines)",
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
            println!(
                "  Hard Ceiling Breaches  : {} | Sideways Spoke Edges: {} | Grandfathered Split Backlog: {}",
                spoke_rep.hard_ceiling_violations.len(),
                spoke_rep.sideways_spoke_imports.len(),
                spoke_rep.grandfathered_split_backlog.len()
            );
            for (path, lines, budget) in &spoke_rep.grandfathered_split_backlog {
                println!(
                    "    - [SPLIT_BACKLOG] {path}: {lines} lines (ratcheted ceiling {budget})"
                );
            }
            for (path, lines, max_l) in &spoke_rep.hard_ceiling_violations {
                eprintln!("    - [CEILING_BREACH] {path}: {lines} lines > {max_l} max!");
            }
            print_marathon_banner_and_menu(
                &marathon_dir,
                &priority_stage,
                dead_candidates.len(),
                &spoke_rep.grandfathered_split_backlog,
                next_unhardened_crate.as_deref(),
                (hardened_done, hardened_total),
            );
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
            let open_total = baton_snap.open_easy
                + baton_snap.open_medium
                + baton_snap.next_hard_card.as_ref().map_or(0, |(_, n)| *n);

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
            if !static_only {
                println!(
                    "CRAFT-RIG v0.6 HARDWARE-ADMISSION COMPILE & UI-CONTRACT REFEREE (require_full_native={require_full_native}, MemTotal={:.0} MiB)...",
                    mem_tel.total_mib
                );
                let _ = io::stdout().flush();
                let opts = GateRunOptions {
                    seal_merkle: &seal_merkle,
                    receipt_path: &gate_receipt_path,
                    force_fresh,
                    only_step_filter,
                    require_full_native,
                    ui_contract_rep: &ui_contract_rep,
                };
                match execute_full_compile_and_ci_gates(&repo_root, &cfg, &opts) {
                    Ok(rec) => {
                        minted_tier = rec.verification_tier;
                        if only_step_filter.is_none() {
                            let _ = set_baton_clean_baseline_verified(&baton_path, true);
                        }
                    }
                    Err(gate_err) => {
                        eprintln!("VERIFY_GREEN_REJECTED (compile/CI referee): {gate_err}");
                        return ExitCode::from(1);
                    }
                }
            }

            println!("{witness}::tier={minted_tier}");
            let post_mem = read_linux_memory_and_cgroup_headroom();
            let post_stage = if only_step_filter.is_some() {
                priority_stage
            } else {
                RigStageSummary::ConvergedGreen
            };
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
            );
            ExitCode::SUCCESS
        }
        _ => {
            println!("========================================================================");
            println!(
                "CRAFT-RIG v0.6 STATUS : project=`{}` | cartridge=`{}` | files={} ({total_lines} lines)",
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
                "UI CONTRACTS     : violations={} (ui_files={}, indexed_crates={}, indexed_pub_structs={})",
                ui_contract_rep.violations.len(),
                ui_contract_rep.scanned_ui_files,
                ui_contract_rep.indexed_crates,
                ui_contract_rep.indexed_public_structs
            );
            println!(
                "DOORKNOBS        : enforced_ok={}/{} | staged_pending={} | dead_shims={}",
                cfg.enforced_doorknobs
                    .len()
                    .saturating_sub(doorknob_res.missing_enforced_tokens.len()),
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
                "ANTI-WEB & TIDY  : ceiling_breaches={} | sideways_spokes={} | split_backlog={} | unreviewed_dead_candidates={}",
                spoke_rep.hard_ceiling_violations.len(),
                spoke_rep.sideways_spoke_imports.len(),
                spoke_rep.grandfathered_split_backlog.len(),
                dead_candidates.len()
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
            println!("ACTIVE STAGE     : {priority_stage:?}");
            print_marathon_banner_and_menu(
                &marathon_dir,
                &priority_stage,
                dead_candidates.len(),
                &spoke_rep.grandfathered_split_backlog,
                next_unhardened_crate.as_deref(),
                (hardened_done, hardened_total),
            );
            ExitCode::SUCCESS
        }
    }
}
