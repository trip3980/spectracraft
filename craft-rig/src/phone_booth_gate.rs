// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Project-Agnostic Single-Crate `--lib` Phone-Booth Verification Gate & Station-3 Standalone
//! Integration Stress-Test Runner (`v1.0.0`).
//!
//! Confines Cargo compilation, Clippy linting, and unit-test execution to the single owning
//! package of an edited `.rs` file under `< 4 GiB` RAM, reclaiming `/tmp/craftrig-phonebooth-target`
//! immediately after verification so container disk and `tmpfs` memory stay clean.

use crate::brand_migrator::reseal_workspace_hash_chains;
use crate::config_and_json::{CraftRigRepoConfig, resolve_owning_manifest_and_package_for_file};
use crate::container_diet::{host_has_native_alsa_dev, manifest_has_optional_os_audio_clutch};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) fn reseal_if_configured(repo_root: &Path, cfg: &CraftRigRepoConfig) {
    if !cfg.source_manifest_crate_dir.is_empty() {
        let _ = reseal_workspace_hash_chains(
            repo_root,
            &cfg.source_manifest_crate_dir,
            &cfg.repeatability_baseline_rel,
            &cfg.state_ratchet_rel,
        );
    }
}

fn phone_booth_target_dir() -> PathBuf {
    if let Ok(explicit) = env::var("CARGO_TARGET_DIR") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    let var_tmp = Path::new("/var/tmp");
    if var_tmp.is_dir() {
        return var_tmp.join("craftrig-phonebooth-target");
    }
    env::temp_dir().join("craftrig-phonebooth-target")
}

/// Fast Single-Crate `--lib` Phone-Booth verification gate (`< 4 GiB` RAM):
/// 1. Resolves ONLY the owning Cargo manifest and single package name for `target_file`.
/// 2. Runs `cargo fmt`, `cargo clippy --lib -- -D warnings`, and `cargo test --lib` on that single
///    package using `CARGO_BUILD_JOBS=1` and `CARGO_PROFILE_DEV_DEBUG=0`.
/// 3. Reclaims `/tmp/craftrig-phonebooth-target` immediately and refreshes configured hash chains
///    plus Node contract verifiers.
pub fn run_single_crate_phone_booth_gate(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    target_file: &str,
) -> Result<String, String> {
    let (manifest_rel, pkg_opt) =
        resolve_owning_manifest_and_package_for_file(repo_root, target_file, cfg);
    let needs_alsa_clutch = !host_has_native_alsa_dev()
        && manifest_has_optional_os_audio_clutch(repo_root, &manifest_rel);
    let pb_target = phone_booth_target_dir();

    let fmt_out = Command::new("cargo")
        .current_dir(repo_root)
        .args(["fmt", "--manifest-path", &manifest_rel, "--all"])
        .output()
        .map_err(|e| e.to_string())?;
    if !fmt_out.status.success() {
        return Err(format!(
            "cargo fmt failed on `{manifest_rel}`:\n{}",
            String::from_utf8_lossy(&fmt_out.stderr)
        ));
    }

    let lib_exists = pkg_opt.as_ref().is_none_or(|_| {
        let dir = manifest_rel.trim_end_matches("Cargo.toml");
        let check_dir = target_file
            .split("/src/")
            .next()
            .unwrap_or(dir.trim_end_matches('/'));
        repo_root.join(format!("{check_dir}/src/lib.rs")).exists()
    });

    let mut clippy_args: Vec<String> = vec![
        "clippy".to_string(),
        "--manifest-path".to_string(),
        manifest_rel.clone(),
    ];
    if let Some(pkg) = &pkg_opt {
        clippy_args.push("-p".to_string());
        clippy_args.push(pkg.clone());
    }
    if needs_alsa_clutch {
        clippy_args.push("--no-default-features".to_string());
    }
    if lib_exists {
        clippy_args.push("--lib".to_string());
    } else {
        clippy_args.push("--bins".to_string());
    }
    clippy_args.extend(["--".to_string(), "-D".to_string(), "warnings".to_string()]);

    let clippy_out = Command::new("cargo")
        .current_dir(repo_root)
        .env("CARGO_TARGET_DIR", &pb_target)
        .env("CARGO_BUILD_JOBS", "1")
        .env("CARGO_PROFILE_DEV_DEBUG", "0")
        .env("CARGO_PROFILE_TEST_DEBUG", "0")
        .args(&clippy_args)
        .output()
        .map_err(|e| e.to_string())?;
    if !clippy_out.status.success() {
        let _ = fs::remove_dir_all(&pb_target);
        return Err(format!(
            "Phone-Booth clippy failed (`{manifest_rel}`, pkg={pkg_opt:?}):\n{}",
            String::from_utf8_lossy(&clippy_out.stderr)
        ));
    }

    let mut test_args: Vec<String> = vec![
        "test".to_string(),
        "--manifest-path".to_string(),
        manifest_rel.clone(),
    ];
    if let Some(pkg) = &pkg_opt {
        test_args.push("-p".to_string());
        test_args.push(pkg.clone());
    }
    if needs_alsa_clutch {
        test_args.push("--no-default-features".to_string());
    }
    if lib_exists {
        test_args.push("--lib".to_string());
    }
    test_args.extend(["--".to_string(), "--test-threads=1".to_string()]);

    let test_out = Command::new("cargo")
        .current_dir(repo_root)
        .env("CARGO_TARGET_DIR", &pb_target)
        .env("CARGO_BUILD_JOBS", "1")
        .env("CARGO_PROFILE_DEV_DEBUG", "0")
        .env("CARGO_PROFILE_TEST_DEBUG", "0")
        .args(&test_args)
        .output()
        .map_err(|e| e.to_string())?;
    let _ = fs::remove_dir_all(&pb_target);

    if !test_out.status.success() {
        return Err(format!(
            "Phone-Booth unit tests failed (`{manifest_rel}`, pkg={pkg_opt:?}):\n{}\n{}",
            String::from_utf8_lossy(&test_out.stdout),
            String::from_utf8_lossy(&test_out.stderr)
        ));
    }

    reseal_if_configured(repo_root, cfg);

    for verifier in &cfg.required_node_verifiers {
        if repo_root.join(verifier).is_file() {
            let v_out = Command::new("node")
                .current_dir(repo_root)
                .arg(verifier)
                .output()
                .map_err(|e| e.to_string())?;
            if !v_out.status.success() {
                return Err(format!(
                    "Node verifier `{verifier}` failed:\n{}\n{}",
                    String::from_utf8_lossy(&v_out.stdout),
                    String::from_utf8_lossy(&v_out.stderr)
                ));
            }
        }
    }

    Ok(format!(
        "PHONE_BOOTH_GREEN: manifest=`{manifest_rel}` | package={:?} | target=`{target_file}`",
        pkg_opt.as_deref().unwrap_or("workspace-root")
    ))
}

pub(crate) enum StressTestGateOutcome {
    CompiledAndPassed,
    CompileRejected(String),
    CompiledButExposedBug(String),
}

pub(crate) fn verify_station3_stress_test_file(
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
    sample_source_file: &str,
    stress_test_path: &str,
) -> StressTestGateOutcome {
    let (manifest_rel, pkg_opt) =
        resolve_owning_manifest_and_package_for_file(repo_root, sample_source_file, cfg);
    let test_stem = Path::new(stress_test_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("craftrig_stress");
    let pb_target = phone_booth_target_dir();

    let mut compile_args = vec![
        "test".to_string(),
        "--manifest-path".to_string(),
        manifest_rel.clone(),
    ];
    if let Some(pkg) = &pkg_opt {
        compile_args.push("-p".to_string());
        compile_args.push(pkg.clone());
    }
    compile_args.extend([
        "--test".to_string(),
        test_stem.to_string(),
        "--no-run".to_string(),
    ]);

    let comp_out = Command::new("cargo")
        .current_dir(repo_root)
        .env("CARGO_TARGET_DIR", &pb_target)
        .env("CARGO_BUILD_JOBS", "1")
        .env("CARGO_PROFILE_DEV_DEBUG", "0")
        .env("CARGO_PROFILE_TEST_DEBUG", "0")
        .args(&compile_args)
        .output();

    match comp_out {
        Ok(res) if res.status.success() => {}
        Ok(res) => {
            let _ = fs::remove_dir_all(&pb_target);
            return StressTestGateOutcome::CompileRejected(
                String::from_utf8_lossy(&res.stderr).into_owned(),
            );
        }
        Err(e) => {
            let _ = fs::remove_dir_all(&pb_target);
            return StressTestGateOutcome::CompileRejected(e.to_string());
        }
    }

    let mut run_args = vec![
        "test".to_string(),
        "--manifest-path".to_string(),
        manifest_rel,
    ];
    if let Some(pkg) = &pkg_opt {
        run_args.push("-p".to_string());
        run_args.push(pkg.clone());
    }
    run_args.extend([
        "--test".to_string(),
        test_stem.to_string(),
        "--".to_string(),
        "--test-threads=1".to_string(),
    ]);

    let run_out = Command::new("cargo")
        .current_dir(repo_root)
        .env("CARGO_TARGET_DIR", &pb_target)
        .args(&run_args)
        .output();
    let _ = fs::remove_dir_all(&pb_target);

    match run_out {
        Ok(res) if res.status.success() => StressTestGateOutcome::CompiledAndPassed,
        Ok(res) => {
            let diag = format!(
                "{}\n{}",
                String::from_utf8_lossy(&res.stdout),
                String::from_utf8_lossy(&res.stderr)
            );
            StressTestGateOutcome::CompiledButExposedBug(diag)
        }
        Err(e) => StressTestGateOutcome::CompileRejected(e.to_string()),
    }
}
