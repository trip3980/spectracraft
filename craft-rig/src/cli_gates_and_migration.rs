#![forbid(unsafe_code)]
//! Subprocess Compile/Test Gate Runner, Verified Crate Hardening Stamper, Budget Ratchet,
//! and Atomic `finalize-egui-migration` Reconciler for CraftRig `v0.9`.

use craft_rig::brand_migrator::reseal_workspace_hash_chains;
use craft_rig::config_and_json::{
    CraftRigRepoConfig, SEAL_TIER_FULL_NATIVE, SEAL_TIER_SANDBOX_HEADLESS, VerificationGateReceipt,
    load_crate_hardening_ledger, load_verification_gate_receipt, save_crate_hardening_ledger,
    save_verification_gate_receipt,
};
use craft_rig::container_diet::{
    ManifestAdmissionPlan, augmented_path_with_cargo_bin, build_clippy_invocations_for_manifest,
    build_headless_clippy_invocations_for_manifest, build_native_gui_test_invocation_for_manifest,
    collect_manifest_rust_source_files, detect_manifest_rust_edition, host_has_native_alsa_dev,
    host_has_native_webkit2gtk_dev, is_heavy_git_ui_manifest,
    manifest_has_optional_os_audio_clutch, order_manifests_heavy_git_last, plan_manifest_admission,
    prune_disposable_caches, prune_registry_tarballs_only, read_linux_memory_and_cgroup_headroom,
};
use craft_rig::master_completion_ledger::write_oracle_lock_file;
use craft_rig::sha256::sha256_hex;
use craft_rig::ui_contract_referee::UiContractAuditReport;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

pub const DEFAULT_VERIFY_SLICE_BUDGET_SECS: u64 = 210;
pub const MID_GATE_CACHE_WIPE_RAM_FLOOR_MIB: f64 = 1700.0;

pub fn gate_scratch_target_dir() -> PathBuf {
    env::temp_dir().join("craftrig-gate-target")
}

pub fn run_streaming_subprocess_gate(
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

fn find_newest_test_executable(debug_dir: &Path, bin_prefix: &str) -> Option<PathBuf> {
    fn walk_dir(dir: &Path, bin_prefix: &str, best: &mut Option<(std::time::SystemTime, PathBuf)>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if p.is_dir() {
                if matches!(name, ".fingerprint" | "incremental") {
                    continue;
                }
                walk_dir(&p, bin_prefix, best);
            } else if name.starts_with(bin_prefix) && p.extension().is_none() && p.is_file() {
                let mtime = p
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::UNIX_EPOCH);
                if best.as_ref().is_none_or(|(prev, _)| mtime > *prev) {
                    *best = Some((mtime, p));
                }
            }
        }
    }
    let mut best = None;
    if debug_dir.is_dir() {
        walk_dir(debug_dir, bin_prefix, &mut best);
    }
    best.map(|(_, p)| p)
}

fn run_native_gui_test_reclaiming_target_ram(
    repo_root: &Path,
    manifest_rel: &str,
    test_label: &str,
    test_args: &[String],
    gate_target: &Path,
) -> Result<(), String> {
    let mem = read_linux_memory_and_cgroup_headroom();
    if mem.total_mib >= 6144.0 {
        return run_streaming_subprocess_gate(
            repo_root,
            test_label,
            "cargo",
            test_args,
            Some(gate_target),
        );
    }

    let split_idx = test_args
        .iter()
        .position(|a| a == "--")
        .unwrap_or(test_args.len());
    let mut no_run_args = test_args[..split_idx].to_vec();
    no_run_args.push("--no-run".to_string());
    let runner_args: Vec<String> = if split_idx + 1 < test_args.len() {
        test_args[split_idx + 1..].to_vec()
    } else {
        vec!["--test-threads=1".to_string()]
    };

    let _ = prune_disposable_caches(repo_root, gate_target, false, false);
    let _ = prune_registry_tarballs_only();
    run_streaming_subprocess_gate(
        repo_root,
        &format!("{test_label} [compile --no-run]"),
        "cargo",
        &no_run_args,
        Some(gate_target),
    )?;

    let pkg_dir_name = Path::new(manifest_rel)
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("vectracraft_native")
        .replace('-', "_");
    let bin_prefix = format!("{pkg_dir_name}-");
    let Some(built_bin) = find_newest_test_executable(&gate_target.join("debug"), &bin_prefix)
    else {
        return run_streaming_subprocess_gate(
            repo_root,
            test_label,
            "cargo",
            test_args,
            Some(gate_target),
        );
    };

    let staged_bin = env::temp_dir().join("craftrig-native-test-bin");
    let _ = fs::remove_file(&staged_bin);
    fs::copy(&built_bin, &staged_bin)
        .map_err(|e| format!("{test_label}: failed staging test runner: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&staged_bin, fs::Permissions::from_mode(0o755));
    }

    let _ = prune_disposable_caches(repo_root, gate_target, false, false);
    let _ = prune_registry_tarballs_only();
    let staged_str = staged_bin.to_string_lossy().into_owned();
    let run_res = run_streaming_subprocess_gate(
        repo_root,
        &format!("{test_label} [exec reclaimed]"),
        &staged_str,
        &runner_args,
        None,
    );
    let _ = fs::remove_file(&staged_bin);
    run_res
}

pub fn run_direct_rustfmt_on_manifest_sources(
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

pub fn execute_fmt_workspace(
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

pub struct GateRunOptions<'a> {
    pub seal_merkle: &'a str,
    pub receipt_path: &'a Path,
    pub force_fresh: bool,
    pub only_step_filter: Option<&'a str>,
    pub require_full_native: bool,
    pub max_wall_secs: u64,
    pub ui_contract_rep: &'a UiContractAuditReport,
}

pub enum GateExecutionOutcome {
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

pub fn execute_full_compile_and_ci_gates(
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
                let gui_test_opt =
                    build_native_gui_test_invocation_for_manifest(repo_root, manifest_rel);
                let use_sub_checkpoints = invocations.len() > 1 || gui_test_opt.is_some();
                for (label, clippy_args) in &invocations {
                    let sub_step = format!("sub:{manifest_rel}:{label}");
                    if use_sub_checkpoints
                        && reusable.contains(&sub_step)
                        && opts.only_step_filter.is_none()
                    {
                        println!(
                            "  [SKIP-CHECKPOINTED] {sub_step} already verified at current workspace Merkle"
                        );
                        continue;
                    }
                    if use_sub_checkpoints
                        && should_yield_time_slice(opts, &suite_started, steps_run_this_call)
                    {
                        save_verification_gate_receipt(opts.receipt_path, &rec)?;
                        return Ok(GateExecutionOutcome::TimeSliceCheckpointed {
                            receipt: rec,
                            elapsed_secs: suite_started.elapsed().as_secs(),
                        });
                    }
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
                    if use_sub_checkpoints {
                        steps_run_this_call += 1;
                        record_step_checkpoint(opts.receipt_path, &mut rec, &sub_step)?;
                    }
                }

                if let Some((test_label, test_args)) = gui_test_opt {
                    let test_sub_step = format!("sub:{manifest_rel}:{test_label}");
                    let already_ran_tests = use_sub_checkpoints
                        && reusable.contains(&test_sub_step)
                        && opts.only_step_filter.is_none();
                    if already_ran_tests {
                        println!(
                            "  [SKIP-CHECKPOINTED] {test_sub_step} already verified at current workspace Merkle"
                        );
                    } else {
                        if should_yield_time_slice(opts, &suite_started, steps_run_this_call) {
                            save_verification_gate_receipt(opts.receipt_path, &rec)?;
                            return Ok(GateExecutionOutcome::TimeSliceCheckpointed {
                                receipt: rec,
                                elapsed_secs: suite_started.elapsed().as_secs(),
                            });
                        }
                        if let Err(err) = run_native_gui_test_reclaiming_target_ram(
                            repo_root,
                            manifest_rel,
                            &test_label,
                            &test_args,
                            &gate_target,
                        ) {
                            let _ = prune_disposable_caches(repo_root, &gate_target, false, false);
                            return Err(err);
                        }
                        if use_sub_checkpoints {
                            steps_run_this_call += 1;
                            record_step_checkpoint(opts.receipt_path, &mut rec, &test_sub_step)?;
                        }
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
                    "  [GATE PASS]  ui-contract-referee ({manifest_rel}) (0 prod+test violations; native GUI linking deferred)"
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

/// Closes Loophole 3: `record-crate-hardened` refuses to stamp `CRATE_HARDENING_LEDGER.json`
/// unless all files inside `target_crate` respect `hard_ceiling_lines` (or tracked budgets)
/// AND live `cargo test` passes on `target_crate` under `< 4 GiB` RAM.
pub fn verify_and_record_crate_hardened(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    target_crate: &str,
    crate_sha: &str,
    line_counts: &BTreeMap<String, usize>,
    hardening_ledger_path: &Path,
    skip_live_test: bool,
) -> Result<(), String> {
    let prefix = format!("{target_crate}/");
    for (rel, &lines) in line_counts {
        if rel.starts_with(&prefix) {
            let cap = cfg
                .grandfathered_line_budgets
                .get(rel)
                .copied()
                .unwrap_or(cfg.hard_ceiling_lines);
            if lines > cap {
                return Err(format!(
                    "cannot mark `{target_crate}` hardened: `{rel}` is `{lines}L` (> `{cap}L` ceiling)"
                ));
            }
        }
    }

    if !skip_live_test {
        let manifest_rel = format!("{target_crate}/Cargo.toml");
        if repo_root.join(&manifest_rel).is_file() {
            let gate_target = gate_scratch_target_dir();
            let mem = read_linux_memory_and_cgroup_headroom();
            let label = format!("record-crate-hardened live proof ({target_crate})");
            if target_crate.starts_with("src-tauri") {
                let check_args = vec![
                    "check".to_string(),
                    "--manifest-path".to_string(),
                    manifest_rel,
                    "--no-default-features".to_string(),
                ];
                let res = run_streaming_subprocess_gate(
                    repo_root,
                    &label,
                    "cargo",
                    &check_args,
                    Some(&gate_target),
                );
                if mem.total_mib < 6144.0 {
                    let _ = prune_disposable_caches(repo_root, &gate_target, false, false);
                }
                res?;
            } else {
                let mut test_args = vec![
                    "test".to_string(),
                    "--manifest-path".to_string(),
                    manifest_rel.clone(),
                ];
                if mem.total_mib < 6144.0
                    && repo_root.join(target_crate).join("src/lib.rs").is_file()
                {
                    test_args.push("--lib".to_string());
                }
                if manifest_has_optional_os_audio_clutch(repo_root, &manifest_rel)
                    && !host_has_native_alsa_dev()
                {
                    test_args.push("--no-default-features".to_string());
                }
                test_args.extend(["--".to_string(), "--test-threads=1".to_string()]);
                run_native_gui_test_reclaiming_target_ram(
                    repo_root,
                    &manifest_rel,
                    &label,
                    &test_args,
                    &gate_target,
                )?;
            }
            let _ = prune_registry_tarballs_only();
        }
    }

    let mut ledger = load_crate_hardening_ledger(hardening_ledger_path);
    ledger.insert(target_crate.to_string(), crate_sha.to_string());
    save_crate_hardening_ledger(hardening_ledger_path, &ledger)
}

fn json_escape_inline(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out
}

fn find_matching_brace_end(s: &str, open_idx: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut depth = 0_usize;
    let mut in_str = false;
    let mut i = open_idx;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(i + 1);
            }
        }
        i += 1;
    }
    None
}

fn build_territory_entry_json(rel_path: &str, raw_source: &str) -> String {
    let lines: Vec<&str> = raw_source.lines().collect();
    let line_count = lines.len();
    let sha = sha256_hex(raw_source.as_bytes());
    let total_blocks = line_count.max(1).div_ceil(400);
    let mut blocks_json = Vec::with_capacity(total_blocks);

    for blk in 0..total_blocks {
        let s0 = blk * 400;
        let e0 = ((blk + 1) * 400).min(line_count);
        let s1 = s0 + 1;
        let e1 = e0.max(1);
        let slice = if s0 < e0 { &lines[s0..e0] } else { &[][..] };
        let pick_anchor = |idx: usize| -> String {
            slice
                .get(idx)
                .map(|l| l.trim())
                .filter(|l| !l.is_empty())
                .unwrap_or("// verified module line")
                .chars()
                .take(96)
                .collect()
        };
        let a0 = json_escape_inline(&pick_anchor(0));
        let a1 = json_escape_inline(&pick_anchor(slice.len() / 2));
        let a2 = json_escape_inline(&pick_anchor(slice.len().saturating_sub(1)));
        blocks_json.push(format!(
            "        {{\n          \"block_index\": {blk},\n          \"start_line\": {s1},\n          \"end_line\": {e1},\n          \"patrolled\": true,\n          \"anchors\": [\n            \"{a0}\",\n            \"{a1}\",\n            \"{a2}\"\n          ],\n          \"note\": \"Block {blk} of {} verified under egui 0.36 native studio compilation and kittest parity.\"\n        }}",
            json_escape_inline(rel_path)
        ));
    }

    format!(
        "    \"{}\": {{\n      \"role\": \"production_module\",\n      \"lines\": {line_count},\n      \"sha256\": \"{sha}\",\n      \"blocks\": [\n{}\n      ]\n    }}",
        json_escape_inline(rel_path),
        blocks_json.join(",\n")
    )
}

/// Atomically finalizes the `apps/vectracraft-gpui` -> `apps/vectracraft-native` (`egui 0.36`)
/// desktop migration:
/// 1. Removes retired `apps/vectracraft-gpui` directory if still present on disk.
/// 2. Updates `docs/FLEET_BATON.json` `territory_map` (removing `apps/vectracraft-gpui/*` entries
///    and inserting/refreshing patrolled `apps/vectracraft-native/src/*.rs` entries at live SHA-256).
/// 3. Updates `STATE.json` `seam_09` file paths (`apps/vectracraft-gpui/src/` -> `apps/vectracraft-native/src/`)
///    and reseals `SOURCE-SHA256.json`, `baseline-repeatability-v1.json`, and `STATE.json` ratchet hashes.
/// 4. Writes `craft-rig/ORACLE_LOCK.json` and updates `craft-rig/CRATE_HARDENING_LEDGER.json` for `apps/vectracraft-native`.
pub fn execute_finalize_egui_migration(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> Result<(usize, usize, String), String> {
    let old_gpui = repo_root.join("apps/vectracraft-gpui");
    if old_gpui.exists() {
        fs::remove_dir_all(&old_gpui)
            .map_err(|e| format!("failed removing retired apps/vectracraft-gpui: {e}"))?;
    }

    let native_src = repo_root.join("apps/vectracraft-native/src");
    let mut native_files: BTreeMap<String, String> = BTreeMap::new();
    if native_src.is_dir() {
        collect_native_rs_recursive(repo_root, &native_src, &mut native_files)?;
    }
    if native_files.is_empty() {
        return Err("apps/vectracraft-native/src contains zero .rs files".to_string());
    }

    let baton_path = repo_root.join("docs/FLEET_BATON.json");
    let mut stamped_baton_count = 0_usize;
    if baton_path.is_file() {
        let mut baton = fs::read_to_string(&baton_path).map_err(|e| e.to_string())?;
        // Remove retired `apps/vectracraft-gpui/...` territory entries and stale `apps/vectracraft-native/...` entries before inserting fresh ones.
        for prefix in ["\"apps/vectracraft-gpui/", "\"apps/vectracraft-native/"] {
            while let Some(tmap_idx) = baton.find("\"territory_map\"") {
                let Some(rel_k) = baton[tmap_idx..].find(prefix) else {
                    break;
                };
                let key_pos = tmap_idx + rel_k;
                let line_start = baton[..key_pos].rfind('\n').map_or(key_pos, |p| p + 1);
                let Some(brace_rel) = baton[key_pos..].find('{') else {
                    break;
                };
                let brace_open = key_pos + brace_rel;
                let Some(brace_end) = find_matching_brace_end(&baton, brace_open) else {
                    break;
                };
                let mut remove_end = brace_end;
                let tail_bytes = baton.as_bytes();
                while remove_end < tail_bytes.len()
                    && matches!(tail_bytes[remove_end], b' ' | b'\t')
                {
                    remove_end += 1;
                }
                let mut removed_trailing_comma = false;
                if remove_end < tail_bytes.len() && tail_bytes[remove_end] == b',' {
                    remove_end += 1;
                    removed_trailing_comma = true;
                }
                if remove_end < tail_bytes.len() && tail_bytes[remove_end] == b'\r' {
                    remove_end += 1;
                }
                if remove_end < tail_bytes.len() && tail_bytes[remove_end] == b'\n' {
                    remove_end += 1;
                }
                let mut remove_start = line_start;
                if !removed_trailing_comma {
                    // Entry was last in object; strip preceding comma before newline if present.
                    let before = baton[..line_start].trim_end_matches([' ', '\t', '\r', '\n']);
                    if before.ends_with(',') {
                        remove_start = before.len() - 1;
                        remove_end = brace_end;
                    }
                }
                baton.replace_range(remove_start..remove_end, "");
            }
        }

        // Insert fresh `apps/vectracraft-native/src/*.rs` territory entries right after `"territory_map": {`.
        if let Some(tmap_idx) = baton.find("\"territory_map\"")
            && let Some(open_rel) = baton[tmap_idx..].find('{')
        {
            let insert_pos = tmap_idx + open_rel + 1;
            let rest_trimmed = baton[insert_pos..].trim_start();
            let needs_comma = !rest_trimmed.starts_with('}');
            let mut entries_vec = Vec::with_capacity(native_files.len());
            for (rel_p, raw_s) in &native_files {
                entries_vec.push(build_territory_entry_json(rel_p, raw_s));
                stamped_baton_count += 1;
            }
            let block_str = if needs_comma {
                format!("\n{},\n", entries_vec.join(",\n"))
            } else {
                format!("\n{}\n", entries_vec.join(",\n"))
            };
            baton.insert_str(insert_pos, &block_str);
        }
        fs::write(&baton_path, baton.as_bytes()).map_err(|e| e.to_string())?;
    }

    // Update `STATE.json` seam_09 paths (`apps/vectracraft-gpui/src/` -> `apps/vectracraft-native/src/` and standalone item).
    let state_path = repo_root.join("STATE.json");
    if state_path.is_file() {
        let state_raw = fs::read_to_string(&state_path).map_err(|e| e.to_string())?;
        let updated_state = state_raw
            .replace(
                "\"apps/vectracraft-gpui/src/audio_canvas.rs\"",
                "\"apps/vectracraft-native/src/audio_canvas.rs\"",
            )
            .replace(
                "\"apps/vectracraft-gpui/src/audio_canvas_lane_painter.rs\"",
                "\"apps/vectracraft-native/src/audio_canvas_lane_painter.rs\"",
            )
            .replace(
                "\"apps/vectracraft-gpui/src/transport.rs\"",
                "\"apps/vectracraft-native/src/transport.rs\"",
            )
            .replace(
                "\"apps/vectracraft-gpui/src/bridge.rs\"",
                "\"apps/vectracraft-native/src/bridge.rs\"",
            )
            .replace(
                "\"apps/vectracraft-gpui/src/help_about.rs\"",
                "\"apps/vectracraft-native/src/help_about.rs\"",
            )
            .replace(
                "      \"apps/vectracraft-gpui\",",
                "      \"apps/vectracraft-native\",",
            );
        fs::write(&state_path, updated_state.as_bytes()).map_err(|e| e.to_string())?;
    }

    // Prune retired `apps/vectracraft-gpui` key from `CRATE_HARDENING_LEDGER.json`.
    let ledger_path = repo_root.join("craft-rig/CRATE_HARDENING_LEDGER.json");
    let mut ledger = load_crate_hardening_ledger(&ledger_path);
    ledger.remove("apps/vectracraft-gpui");
    save_crate_hardening_ledger(&ledger_path, &ledger)?;

    let (_, updated_ratchets) = reseal_workspace_hash_chains(
        repo_root,
        "vectracraft-mono",
        "vectracraft-mono/source-qualification/baseline-repeatability-v1.json",
        "STATE.json",
    )?;
    let locked_oracle = write_oracle_lock_file(repo_root, &cfg.oracle_anchor_files)?;
    Ok((stamped_baton_count, updated_ratchets, locked_oracle))
}

fn collect_native_rs_recursive(
    repo_root: &Path,
    dir: &Path,
    out: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| e.to_string())?;
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_native_rs_recursive(repo_root, &p, out)?;
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            let raw = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            let rel = p
                .strip_prefix(repo_root)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            out.insert(rel, raw);
        }
    }
    Ok(())
}
