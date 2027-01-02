// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Law 21: Failed-Command Hygiene, Disk-Backed `/var/tmp/rustup` Toolchain
//! Evacuation (`~1.95 GiB` `shmem` Reclaim), `cargo-fmt` -> `rustfmt` Auto-Format Pre-Pass,
//! Honest Non-Cliff Failure Classification, Torn `registry/src` `.cargo-ok` Self-Healing,
//! and Non-Ticket Wrapper-Stall Suppression.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const DEFAULT_DISK_RUSTUP_ROOT: &str = "/var/tmp/rustup";
pub const TMP_RAM_RUSTUP_ROOT: &str = "/tmp/rustup";
pub const LOW_RAM_TOOLCHAIN_GUARD_MIB: f64 = 6144.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatterBackend {
    CargoFmt,
    StandaloneRustfmt,
    MissingFormatter,
}

/// Resolves safe disk-backed `(CARGO_HOME, RUSTUP_HOME, redirected)` overrides when active
/// environment variables point inside RAM-backed `/tmp/` on `< 6,144 MiB` containers.
pub fn resolve_safe_disk_backed_toolchain_homes(
    cargo_home_env: Option<&str>,
    rustup_home_env: Option<&str>,
    total_mib: f64,
    var_tmp_root: &Path,
) -> (Option<PathBuf>, Option<PathBuf>, bool) {
    if total_mib >= LOW_RAM_TOOLCHAIN_GUARD_MIB {
        return (None, None, false);
    }
    let disk_rustup = var_tmp_root.join("rustup");
    let disk_cargo = disk_rustup.join("cargo");

    let mut redirected = false;
    let cargo_override = match cargo_home_env.map(str::trim).filter(|s| !s.is_empty()) {
        Some(ch) if ch.starts_with("/tmp/") => {
            redirected = true;
            Some(disk_cargo.clone())
        }
        None if disk_cargo.join("bin").is_dir() => Some(disk_cargo.clone()),
        _ => None,
    };

    let rustup_override = match rustup_home_env.map(str::trim).filter(|s| !s.is_empty()) {
        Some(rh) if rh.starts_with("/tmp/") => {
            redirected = true;
            Some(disk_rustup)
        }
        None if disk_rustup.join("toolchains").is_dir() => Some(disk_rustup),
        _ => None,
    };

    (cargo_override, rustup_override, redirected)
}

fn copy_dir_recursive_preserving_exec(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("mkdir {}: {e}", dst.display()))?;
    let entries = fs::read_dir(src).map_err(|e| format!("readdir {}: {e}", src.display()))?;
    for entry in entries.flatten() {
        let sp = entry.path();
        let dp = dst.join(entry.file_name());
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            #[cfg(unix)]
            if let Ok(target) = fs::read_link(&sp) {
                let _ = fs::remove_file(&dp);
                let _ = std::os::unix::fs::symlink(target, &dp);
            }
        } else if ft.is_dir() {
            copy_dir_recursive_preserving_exec(&sp, &dp)?;
        } else if ft.is_file() {
            fs::copy(&sp, &dp).map_err(|e| format!("copy {}: {e}", sp.display()))?;
            #[cfg(unix)]
            if let Ok(meta) = fs::metadata(&sp) {
                let _ = fs::set_permissions(&dp, meta.permissions());
            }
        }
    }
    Ok(())
}

/// Evacuates a real `/tmp/rustup` directory off RAM-backed `tmpfs` onto disk-backed `/var/tmp/rustup`
/// on `< 6,144 MiB` containers, replacing `/tmp/rustup` with a zero-RAM symlink.
pub fn evacuate_tmp_rustup_onto_var_tmp(
    total_mib: f64,
    tmp_rustup: &Path,
    var_tmp_rustup: &Path,
) -> Result<bool, String> {
    if total_mib >= LOW_RAM_TOOLCHAIN_GUARD_MIB {
        return Ok(false);
    }
    let Ok(meta) = fs::symlink_metadata(tmp_rustup) else {
        return Ok(false);
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Ok(false);
    }
    copy_dir_recursive_preserving_exec(tmp_rustup, var_tmp_rustup)?;
    fs::remove_dir_all(tmp_rustup).map_err(|e| format!("remove {}: {e}", tmp_rustup.display()))?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(var_tmp_rustup, tmp_rustup)
            .map_err(|e| format!("symlink {}: {e}", tmp_rustup.display()))?;
    }
    Ok(true)
}

/// Scans `$CARGO_HOME/registry/src/index*/*` and removes any torn half-extracted crate folder
/// missing Cargo's `.cargo-ok` completion sentinel (`seq: 3` `No such file or directory` cure).
pub fn heal_torn_cargo_registry_src_dirs(cargo_home: &Path) -> usize {
    let reg_src = cargo_home.join("registry").join("src");
    let Ok(indices) = fs::read_dir(&reg_src) else {
        return 0;
    };
    let mut healed = 0_usize;
    for idx_entry in indices.flatten() {
        let idx_path = idx_entry.path();
        if !idx_path.is_dir() {
            continue;
        }
        let Ok(crates) = fs::read_dir(&idx_path) else {
            continue;
        };
        for crate_entry in crates.flatten() {
            let crate_dir = crate_entry.path();
            if crate_dir.is_dir()
                && !crate_dir.join(".cargo-ok").is_file()
                && fs::remove_dir_all(&crate_dir).is_ok()
            {
                healed += 1;
            }
        }
    }
    healed
}

/// Probes whether `cargo fmt` or standalone `rustfmt` is runnable on the active `PATH`.
pub fn probe_available_rust_formatter(augmented_path: Option<&OsStr>) -> FormatterBackend {
    let mut c_cmd = Command::new("cargo");
    c_cmd
        .args(["fmt", "--version"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(p) = augmented_path {
        c_cmd.env("PATH", p);
    }
    if c_cmd.status().is_ok_and(|s| s.success()) {
        return FormatterBackend::CargoFmt;
    }

    let mut r_cmd = Command::new("rustfmt");
    r_cmd
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(p) = augmented_path {
        r_cmd.env("PATH", p);
    }
    if r_cmd.status().is_ok_and(|s| s.success()) {
        return FormatterBackend::StandaloneRustfmt;
    }
    FormatterBackend::MissingFormatter
}

/// Returns `true` when a local/studio `--check` format gate should auto-format in place first
/// so minor post-edit whitespace never logs wasted `SEMANTIC_STASIS` strikes (`CI` stays read-only).
pub const fn should_auto_format_before_check(check_only: bool, is_ci_env: bool) -> bool {
    check_only && !is_ci_env
}

/// Classifies non-OOM subprocess gate failures honestly so missing toolchain binaries or torn
/// Cargo registry caches never masquerade as `VIEWER_BYTE_CLIFF_SUSPECT` on large `.rs` files.
pub fn classify_non_oom_gate_failure_kind(
    combined_output: &str,
    explicit_rs_matched: bool,
    referenced_in_cliff_zone: bool,
) -> &'static str {
    if combined_output.contains("is not installed for the toolchain")
        || combined_output.contains("'cargo-fmt' is not installed")
        || combined_output.contains("'clippy-driver' is not installed")
        || combined_output.contains("rustfmt: not found")
    {
        return "TOOLCHAIN_COMPONENT_MISSING";
    }
    if (combined_output.contains("/registry/src/") || combined_output.contains("\\registry\\src\\"))
        && (combined_output.contains("No such file or directory")
            || combined_output.contains("os error 2"))
    {
        return "TORN_CARGO_REGISTRY_SRC";
    }
    if explicit_rs_matched && referenced_in_cliff_zone {
        return "VIEWER_BYTE_CLIFF_SUSPECT";
    }
    "GATE_COMPILE_OR_TEST_FAILURE"
}

/// Determines when passive `.rs` token-delta stall alarms must stay silent: active read-only
/// walks, `UNASSIGNED_SHIFT_WORK` (`0` open tickets), or recent non-`.rs` workspace updates.
pub fn should_suppress_passive_wrapper_stall(
    repo_root: &Path,
    source_manifest_crate_dir: &str,
    prev_ticket: &str,
    live_ticket: &str,
    prev_epoch: u64,
    clipboard_walk_active: bool,
) -> bool {
    if clipboard_walk_active
        || prev_ticket.is_empty()
        || prev_ticket == "UNASSIGNED_SHIFT_WORK"
        || live_ticket.is_empty()
        || live_ticket == "UNASSIGNED_SHIFT_WORK"
    {
        return true;
    }
    let mut watch_paths: Vec<String> = [
        "craft-rig/CLIPBOARD_WALK.json",
        "docs/FLEET_BATON.json",
        "docs/patrol_checkpoints/COMPACTED_PATROL_LEDGER.json",
        "STATE.json",
        "craft-rig.json",
        "craft-rig/SESSION_REPORT.md",
        "craft-rig/VERIFICATION_GATE_RECEIPT.json",
        "craft-rig/state/RND_REPO_SNAPSHOT.json",
        "craft-rig/state/ONBOARDING_RECEIPT.json",
        "craft-rig/state/CONTINUITY_BATON.json",
        "craft-rig/state/DEEP_LOGIC_AUDIT_LEDGER.json",
        ".aiexclude",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    if !source_manifest_crate_dir.trim().is_empty() {
        watch_paths.push(format!(
            "{}/SOURCE-SHA256.json",
            source_manifest_crate_dir.trim().trim_end_matches('/')
        ));
    }
    watch_paths.iter().any(|rel| {
        fs::metadata(repo_root.join(rel))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .is_some_and(|d| d.as_secs() >= prev_epoch)
    })
}
