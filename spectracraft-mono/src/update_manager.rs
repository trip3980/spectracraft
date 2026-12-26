// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Lightweight, non-blocking update check & controlled three-choice update manager.
//!
//! Covers:
//! - Pinned `storytold/craft-libs` headless Git dependencies (`craft-pdf`, `craft-atomic`,
//!   `craft-wordmodel`, `craft-docx`, `craft-midi`, `craft-settings`; `craft-ui` / `egui` excluded for GPUI)
//! - Direct crates.io dependencies declared in `spectracraft-mono/Cargo.toml`
//!
//! Transactional & Staging Policy (Audit H12, M9):
//! - Never auto-updates on build or launch.
//! - Serializes all mutating update/staging operations behind an exclusive `.spectracraft-update.lock`
//!   file (`create_new(true)`) with stale dead-PID detection and automatic RAII cleanup.
//! - Stages `Cargo.toml` and `Cargo.lock` into an isolated temporary workspace BEFORE running
//!   `cargo update`, `cargo fetch`, or verification tests. Live workspace manifests are only
//!   published atomically AFTER all verification gates pass.
//! - Runs every Cargo subprocess with an explicit timeout and kills the child process on timeout.
//! - Verifies restored SHA-256 bytes before ever reporting `rolled_back: true`.
//! - Persists structured `StagedTarget { pin, kind, display_label }` for `"download_later"` so
//!   subsequent `"update_now"` consumes the exact selected target without pin-validation failure.
//! - Stage 1 dry physics are never altered.

use crate::digest::sha256;
use crate::report_export::{
    ARTCRAFT_SHARED_INTEGRATION_POINTS, CRAFT_LIBS_PIN, CRAFT_LIBS_PINS, CRAFT_LIBS_PIN_KIND,
    CRAFT_LIBS_REPO,
};
use crate::settings_store::{load_settings, mutate_settings};
use crate::Result;
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const UPDATE_LOCK_FILE: &str = ".spectracraft-update.lock";
const UPDATE_CMD_TIMEOUT: Duration = Duration::from_secs(600);

/// Structured staged update target (Audit M9) separating raw pin from display formatting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedTarget {
    pub pin: String,
    pub kind: String,
    pub display_label: String,
}

impl StagedTarget {
    /// Parse a raw pin (`v0.2.0` or commit SHA), legacy `"craft-libs@<pin>"`, or JSON `StagedTarget`.
    pub fn from_raw(raw: &str) -> Result<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("Staged target cannot be empty.".into());
        }
        if trimmed.starts_with('{') {
            if let Ok(parsed) = serde_json::from_str::<StagedTarget>(trimmed) {
                return Self::from_pin(&parsed.pin);
            }
        }
        let pin_part = trimmed
            .strip_prefix("craft-libs@")
            .unwrap_or(trimmed)
            .trim();
        Self::from_pin(pin_part)
    }

    pub fn from_pin(pin: &str) -> Result<Self> {
        let clean = pin.trim();
        if !is_valid_explicit_pin(clean) {
            return Err(format!(
                "Refusing invalid explicit target '{clean}' (expected commit SHA or semver tag)."
            )
            .into());
        }
        let kind = if parse_stable_semver(clean).is_some() {
            "tag".to_string()
        } else {
            "rev".to_string()
        };
        Ok(Self {
            pin: clean.to_string(),
            kind,
            display_label: format!("craft-libs@{clean}"),
        })
    }

    pub fn toml_pin_assignment(&self) -> String {
        format!("{} = \"{}\"", self.kind, self.pin)
    }

    pub fn to_persisted_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| self.pin.clone())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct CraftLibsUpdateEntry {
    pub crate_name: String,
    pub wrapper_module: String,
    pub current_pin_kind: String,
    pub current_pin: String,
    pub latest_tag: Option<String>,
    pub latest_main_rev: Option<String>,
    pub update_available: bool,
    pub incorporated_on_update: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct DirectDepUpdateEntry {
    pub crate_name: String,
    pub current_version: String,
    pub optional: bool,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub status: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct UpdateCheckReport {
    pub checked_at_unix: u64,
    pub online: bool,
    pub has_updates: bool,
    pub has_staged_download: bool,
    pub staged_target: Option<String>,
    pub staged_target_detail: Option<StagedTarget>,
    pub latest_notice_id: String,
    pub summary: String,
    pub craft_libs_repo: String,
    pub craft_libs: Vec<CraftLibsUpdateEntry>,
    pub direct_deps: Vec<DirectDepUpdateEntry>,
    pub shared_artcraft_adopted: Vec<String>,
    pub shared_artcraft_unused: Vec<String>,
    pub incorporation_policy: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct UpdateActionResult {
    pub action: String,
    pub ok: bool,
    pub message: String,
    pub sweep_test_ran: bool,
    pub sweep_test_passed: bool,
    pub unit_tests_passed: bool,
    pub rolled_back: bool,
    pub rollback_verified: bool,
    pub staged_target: Option<String>,
    pub staged_target_detail: Option<StagedTarget>,
    pub dismissed_notice_id: Option<String>,
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn cargo_bin() -> String {
    if let Ok(explicit) = std::env::var("SPECTRACRAFT_CARGO_BIN") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let candidate = PathBuf::from(home).join(".cargo/bin/cargo");
        if candidate.exists() {
            return candidate.display().to_string();
        }
    }
    "cargo".into()
}

/// Parse simple semantic version triples `(major, minor, patch)` ignoring prereleases.
pub fn parse_stable_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches('v').trim_start_matches('=');
    if trimmed.contains('-') || trimmed.contains('+') {
        return None;
    }
    let mut parts = trimmed.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Validate an explicit commit hash (7–40 hex chars) or release tag (`vX.Y.Z` / `X.Y.Z`).
pub fn is_valid_explicit_pin(target: &str) -> bool {
    let t = target.trim();
    if t.is_empty() || t.len() > 64 || t.starts_with('=') {
        return false;
    }
    let is_hex_rev = (7..=40).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_hexdigit());
    let is_semver_tag = parse_stable_semver(t).is_some();
    is_hex_rev || is_semver_tag
}

fn extract_quoted_toml_str(raw: &str) -> Option<&str> {
    let start = raw.find('"')?;
    let rest = &raw[start + 1..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn strip_toml_inline_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_quotes {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quotes = false;
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == '#' {
            return &line[..idx];
        }
    }
    line
}

/// Extract direct crates.io dependency versions from `[workspace.dependencies]` in root `Cargo.toml`.
/// Skips `git =` and `path =` entries.
pub fn parse_workspace_dependencies_from_toml(
    root_toml_text: &str,
) -> std::collections::BTreeMap<String, String> {
    let mut deps = std::collections::BTreeMap::new();
    let mut in_ws_deps = false;
    for raw_line in root_toml_text.lines() {
        let line = strip_toml_inline_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            in_ws_deps = line == "[workspace.dependencies]";
            continue;
        }
        if !in_ws_deps || line.contains("git =") || line.contains("path =") {
            continue;
        }
        let Some((name_part, rhs)) = line.split_once('=') else {
            continue;
        };
        let name = name_part.trim().to_string();
        let rhs = rhs.trim();
        let version = if rhs.starts_with('"') {
            extract_quoted_toml_str(rhs)
                .unwrap_or("")
                .trim_start_matches('=')
                .to_string()
        } else if let Some(idx) = rhs.find("version") {
            let rest = &rhs[idx + 7..];
            if let Some((_, after_eq)) = rest.split_once('=') {
                extract_quoted_toml_str(after_eq.trim())
                    .unwrap_or("")
                    .trim_start_matches('=')
                    .to_string()
            } else {
                continue;
            }
        } else {
            continue;
        };
        if !name.is_empty() && !version.is_empty() {
            deps.insert(name, version);
        }
    }
    deps
}

/// Extract member directory paths declared under `[workspace]` `members = [...]` in root `Cargo.toml`.
pub fn parse_workspace_members_from_toml(root_toml_text: &str) -> Vec<String> {
    let mut members = Vec::new();
    let mut in_workspace = false;
    let mut in_members_array = false;
    for raw_line in root_toml_text.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            in_workspace = line == "[workspace]";
            in_members_array = false;
            continue;
        }
        if !in_workspace {
            continue;
        }
        let scan_slice = if in_members_array {
            line
        } else if let Some(rest) = line.strip_prefix("members") {
            let rest = rest.trim_start();
            if let Some(after_eq) = rest.strip_prefix('=') {
                let after_eq = after_eq.trim_start();
                if let Some(after_bracket) = after_eq.strip_prefix('[') {
                    in_members_array = true;
                    after_bracket
                } else {
                    continue;
                }
            } else {
                continue;
            }
        } else {
            continue;
        };

        let mut chars = scan_slice.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == ']' {
                in_members_array = false;
                break;
            }
            if ch == '"' {
                let mut entry = String::new();
                for inner in chars.by_ref() {
                    if inner == '"' {
                        break;
                    }
                    entry.push(inner);
                }
                if !entry.is_empty() {
                    members.push(entry);
                }
            }
        }
    }
    members
}

/// Parse direct crates.io dependencies declared in `spectracraft-mono/Cargo.toml`.
pub fn parse_direct_deps_from_toml(toml_text: &str) -> Vec<(String, String, bool)> {
    parse_direct_deps_with_workspace(toml_text, None)
}

/// Parse direct crates.io dependencies from a member crate `Cargo.toml`, resolving any
/// `workspace = true` / `<crate>.workspace = true` entries against `[workspace.dependencies]`
/// in root `Cargo.toml` when provided.
pub fn parse_direct_deps_with_workspace(
    crate_toml_text: &str,
    root_toml_text: Option<&str>,
) -> Vec<(String, String, bool)> {
    let ws_deps = root_toml_text
        .map(parse_workspace_dependencies_from_toml)
        .unwrap_or_default();
    let mut deps = Vec::new();
    let mut in_deps = false;
    for raw_line in crate_toml_text.lines() {
        let line = strip_toml_inline_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            in_deps = line == "[dependencies]";
            continue;
        }
        if !in_deps || line.contains("git =") || line.contains("path =") {
            continue;
        }
        let Some((name_part, rhs)) = line.split_once('=') else {
            continue;
        };
        let raw_name = name_part.trim();
        let rhs = rhs.trim();
        let (name, is_dotted_workspace) = if let Some(base) = raw_name.strip_suffix(".workspace") {
            (base.trim().to_string(), rhs.starts_with("true"))
        } else {
            (raw_name.to_string(), false)
        };
        let optional = rhs.contains("optional = true");
        let is_workspace_inherited = is_dotted_workspace || rhs.contains("workspace = true");
        let version = if is_workspace_inherited {
            match ws_deps.get(&name) {
                Some(v) => v.clone(),
                None => continue,
            }
        } else if rhs.starts_with('"') {
            extract_quoted_toml_str(rhs)
                .unwrap_or("")
                .trim_start_matches('=')
                .to_string()
        } else if let Some(idx) = rhs.find("version") {
            let rest = &rhs[idx + 7..];
            if let Some((_, after_eq)) = rest.split_once('=') {
                extract_quoted_toml_str(after_eq.trim())
                    .unwrap_or("")
                    .trim_start_matches('=')
                    .to_string()
            } else {
                continue;
            }
        } else {
            continue;
        };
        if !name.is_empty() && !version.is_empty() {
            deps.push((name, version, optional));
        }
    }
    deps
}

#[derive(Debug, Deserialize, Serialize)]
struct UpdateLockPayload {
    pid: u32,
    created_at_unix: u64,
}

fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    if pid == std::process::id() {
        return true;
    }
    #[cfg(target_os = "linux")]
    {
        Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(true)
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        true
    }
}

/// RAII exclusive update lock preventing concurrent manifest/lockfile mutations (Audit H12).
struct UpdateLockGuard {
    lock_path: PathBuf,
    pid: u32,
}

impl UpdateLockGuard {
    fn acquire(workspace_root: &Path) -> Result<Self> {
        Self::acquire_with_liveness(workspace_root, std::process::id(), is_pid_alive)
    }

    fn acquire_with_liveness(
        workspace_root: &Path,
        pid: u32,
        check_alive: fn(u32) -> bool,
    ) -> Result<Self> {
        let lock_path = workspace_root.join(UPDATE_LOCK_FILE);
        let payload = UpdateLockPayload {
            pid,
            created_at_unix: unix_now(),
        };
        let encoded = serde_json::to_vec(&payload)?;

        let try_create = |path: &Path| -> std::io::Result<()> {
            let mut f = OpenOptions::new().write(true).create_new(true).open(path)?;
            f.write_all(&encoded)?;
            f.sync_all()?;
            Ok(())
        };

        match try_create(&lock_path) {
            Ok(()) => Ok(Self { lock_path, pid }),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                let stale = std::fs::read_to_string(&lock_path)
                    .ok()
                    .and_then(|raw| serde_json::from_str::<UpdateLockPayload>(&raw).ok())
                    .map(|existing| existing.pid != pid && !check_alive(existing.pid))
                    .unwrap_or(false);
                if stale {
                    let _ = std::fs::remove_file(&lock_path);
                    try_create(&lock_path).map_err(|_| {
                        "Another SpectraCraft update process acquired the update lock concurrently."
                    })?;
                    return Ok(Self { lock_path, pid });
                }
                Err("Another SpectraCraft dependency update is already in progress.".into())
            }
            Err(err) => Err(format!("Failed to acquire update lock: {err}").into()),
        }
    }
}

impl Drop for UpdateLockGuard {
    fn drop(&mut self) {
        if let Ok(raw) = std::fs::read_to_string(&self.lock_path) {
            if let Ok(parsed) = serde_json::from_str::<UpdateLockPayload>(&raw) {
                if parsed.pid == self.pid {
                    let _ = std::fs::remove_file(&self.lock_path);
                }
            }
        }
    }
}

#[derive(Debug)]
struct TimedCommandOutput {
    success: bool,
    timed_out: bool,
    stderr: String,
}

/// Spawn a subprocess with an explicit timeout and guaranteed kill + reap on timeout (Audit H12).
fn run_command_with_timeout(
    program: &str,
    args: &[&str],
    cwd: &Path,
    extra_env: &[(&str, &Path)],
    timeout: Duration,
) -> Result<TimedCommandOutput> {
    let mut cmd = Command::new(program);
    cmd.current_dir(cwd)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    for (k, v) in extra_env {
        cmd.env(k, v);
    }

    let mut child = cmd
        .spawn()
        .map_err(|err| format!("Failed to start '{program}': {err}"))?;
    let mut stderr_pipe = child.stderr.take();
    let stderr_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(ref mut pipe) = stderr_pipe {
            let _ = pipe.take(64 * 1024).read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).trim().to_string()
    });

    let start = Instant::now();
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };

    let stderr = stderr_handle.join().unwrap_or_default();
    Ok(TimedCommandOutput {
        success: status.map(|s| s.success()).unwrap_or(false),
        timed_out,
        stderr,
    })
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else if ty.is_file() {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

fn link_or_copy_entry(src: &Path, dst: &Path) -> std::io::Result<()> {
    if !src.exists() {
        return Ok(());
    }
    #[cfg(unix)]
    {
        if std::os::unix::fs::symlink(src, dst).is_ok() {
            return Ok(());
        }
    }
    if src.is_dir() {
        copy_dir_recursive(src, dst)
    } else {
        std::fs::copy(src, dst)?;
        Ok(())
    }
}

fn is_safe_relative_member_path(rel: &str) -> bool {
    let p = Path::new(rel);
    if p.is_absolute() || rel.is_empty() {
        return false;
    }
    p.components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
}

fn stage_workspace_member(
    workspace_root: &Path,
    stage_root: &Path,
    rel_member: &str,
) -> std::io::Result<()> {
    if !is_safe_relative_member_path(rel_member) {
        return Ok(());
    }
    let src_member = workspace_root.join(rel_member);
    if !src_member.is_dir() || !src_member.join("Cargo.toml").is_file() {
        return Ok(());
    }
    let dst_member = stage_root.join(rel_member);
    std::fs::create_dir_all(&dst_member)?;
    std::fs::copy(src_member.join("Cargo.toml"), dst_member.join("Cargo.toml"))?;
    for item in [
        "rust-toolchain.toml",
        "src",
        "tests",
        "benches",
        "assets",
        "data",
        "build.rs",
    ] {
        let from = src_member.join(item);
        let to = dst_member.join(item);
        link_or_copy_entry(&from, &to)?;
    }
    Ok(())
}

/// Isolated temporary Cargo staging workspace so failed resolution/tests never mutate live manifests.
struct StagedWorkspace {
    root: PathBuf,
    root_toml_path: Option<PathBuf>,
    cargo_toml_path: PathBuf,
    cargo_lock_path: PathBuf,
}

impl StagedWorkspace {
    #[cfg_attr(not(test), allow(dead_code))]
    fn create(
        workspace_root: &Path,
        patched_crate_toml: &str,
        orig_lock: Option<&[u8]>,
    ) -> Result<Self> {
        let orig_root_toml = std::fs::read_to_string(workspace_root.join("Cargo.toml")).ok();
        Self::create_with_root(
            workspace_root,
            orig_root_toml.as_deref(),
            patched_crate_toml,
            orig_lock,
        )
    }

    fn create_with_root(
        workspace_root: &Path,
        patched_root_toml: Option<&str>,
        patched_crate_toml: &str,
        orig_lock: Option<&[u8]>,
    ) -> Result<Self> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "spectracraft-update-stage-{}-{stamp}",
            std::process::id()
        ));
        let crate_dir = root.join("spectracraft-mono");
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(&root)?;
        }
        #[cfg(not(unix))]
        {
            std::fs::DirBuilder::new().create(&root)?;
        }
        std::fs::create_dir_all(&crate_dir)?;

        let root_toml_path = if let Some(root_toml) = patched_root_toml {
            let dst = root.join("Cargo.toml");
            std::fs::write(&dst, root_toml.as_bytes())?;
            Some(dst)
        } else {
            let root_toml_src = workspace_root.join("Cargo.toml");
            if root_toml_src.exists() {
                let dst = root.join("Cargo.toml");
                std::fs::copy(&root_toml_src, &dst)?;
                Some(dst)
            } else {
                None
            }
        };
        let cargo_lock_path = root.join("Cargo.lock");
        if let Some(lock_bytes) = orig_lock {
            std::fs::write(&cargo_lock_path, lock_bytes)?;
        }

        let cargo_toml_path = crate_dir.join("Cargo.toml");
        std::fs::write(&cargo_toml_path, patched_crate_toml.as_bytes())?;

        let src_crate_dir = workspace_root.join("spectracraft-mono");
        for item in [
            "src",
            "tests",
            "benches",
            "assets",
            "data",
            "build.rs",
            "source-qualification",
            "capture-reference",
        ] {
            let from = src_crate_dir.join(item);
            let to = crate_dir.join(item);
            link_or_copy_entry(&from, &to)?;
        }

        // Stage additional workspace members (such as `apps/spectracraft-gpui` once unified)
        // so Cargo can parse the complete root workspace and resolve the single root `Cargo.lock`.
        if let Some(root_toml) = patched_root_toml {
            for member in parse_workspace_members_from_toml(root_toml) {
                if member != "spectracraft-mono" {
                    stage_workspace_member(workspace_root, &root, &member)?;
                }
            }
        }

        Ok(Self {
            root,
            root_toml_path,
            cargo_toml_path,
            cargo_lock_path,
        })
    }
}

impl Drop for StagedWorkspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn restore_and_verify_file(path: &Path, orig_bytes: &[u8]) -> bool {
    let expected_sha = sha256(orig_bytes);
    let _ = crate::report_export::atomic_write_bytes(path, orig_bytes);
    std::fs::read(path)
        .map(|b| sha256(&b) == expected_sha)
        .unwrap_or(false)
}

/// Restore pre-update bytes and verify SHA-256 matches original snapshot BEFORE reporting rollback success.
fn restore_and_verify_snapshot(
    cargo_toml_path: &Path,
    orig_toml_bytes: &[u8],
    cargo_lock_path: &Path,
    orig_lock_bytes: Option<&[u8]>,
) -> bool {
    let toml_ok = restore_and_verify_file(cargo_toml_path, orig_toml_bytes);
    let lock_ok = match orig_lock_bytes {
        Some(orig_lock) => restore_and_verify_file(cargo_lock_path, orig_lock),
        None => true,
    };
    toml_ok && lock_ok
}

fn resolve_cargo_target_dir(workspace_root: &Path) -> PathBuf {
    if let Some(existing) = std::env::var_os("CARGO_TARGET_DIR") {
        if !existing.is_empty() {
            return PathBuf::from(existing);
        }
    }
    workspace_root.join("target")
}

fn patch_craft_libs_pin_in_line(line: &str, target: &StagedTarget) -> (String, bool) {
    if !line.contains("storytold/craft-libs") {
        return (line.to_string(), false);
    }
    let replacement = target.toml_pin_assignment();
    let bytes = line.as_bytes();
    for key in ["rev", "tag"] {
        let mut search_from = 0usize;
        while let Some(rel_idx) = line[search_from..].find(key) {
            let idx = search_from + rel_idx;
            let prev_ok =
                idx == 0 || (!bytes[idx - 1].is_ascii_alphanumeric() && bytes[idx - 1] != b'_');
            let after_key = idx + key.len();
            if prev_ok && after_key < line.len() {
                let mut pos = after_key;
                while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                    pos += 1;
                }
                if pos < bytes.len() && bytes[pos] == b'=' {
                    pos += 1;
                    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                        pos += 1;
                    }
                    if pos < bytes.len() && bytes[pos] == b'"' {
                        let val_start = pos + 1;
                        if let Some(rel_end) = line[val_start..].find('"') {
                            let val_end = val_start + rel_end;
                            let current_val = &line[val_start..val_end];
                            let assignment_end = val_end + 1;
                            if current_val == target.pin && key == target.kind {
                                return (line.to_string(), false);
                            }
                            let mut patched = String::with_capacity(line.len() + 16);
                            patched.push_str(&line[..idx]);
                            patched.push_str(&replacement);
                            patched.push_str(&line[assignment_end..]);
                            return (patched, true);
                        }
                    }
                }
            }
            search_from = after_key;
        }
    }
    (line.to_string(), false)
}

fn patch_craft_libs_pin(orig_toml: &str, target: &StagedTarget) -> (String, bool) {
    let mut out = String::with_capacity(orig_toml.len() + 64);
    let mut changed = false;
    for segment in orig_toml.split_inclusive('\n') {
        let (line_body, line_ending) = if let Some(stripped) = segment.strip_suffix("\r\n") {
            (stripped, "\r\n")
        } else if let Some(stripped) = segment.strip_suffix('\n') {
            (stripped, "\n")
        } else {
            (segment, "")
        };
        let (patched_line, line_changed) = patch_craft_libs_pin_in_line(line_body, target);
        if line_changed {
            changed = true;
        }
        out.push_str(&patched_line);
        out.push_str(line_ending);
    }
    (out, changed)
}

fn patch_report_export_pin_constants(orig_rs: &str, target: &StagedTarget) -> (String, bool) {
    let old_pin_decl = format!("pub const CRAFT_LIBS_PIN: &str = \"{CRAFT_LIBS_PIN}\";");
    let new_pin_decl = format!("pub const CRAFT_LIBS_PIN: &str = \"{}\";", target.pin);
    let old_kind_decl = format!("pub const CRAFT_LIBS_PIN_KIND: &str = \"{CRAFT_LIBS_PIN_KIND}\";");
    let new_kind_decl = format!("pub const CRAFT_LIBS_PIN_KIND: &str = \"{}\";", target.kind);
    let mut updated = orig_rs.to_string();
    let mut changed = false;
    if updated.contains(&old_pin_decl) && old_pin_decl != new_pin_decl {
        updated = updated.replace(&old_pin_decl, &new_pin_decl);
        changed = true;
    }
    if updated.contains(&old_kind_decl) && old_kind_decl != new_kind_decl {
        updated = updated.replace(&old_kind_decl, &new_kind_decl);
        changed = true;
    }
    (updated, changed)
}

fn query_craft_libs_remote() -> (Option<String>, Option<String>) {
    let Ok(refs) = crate::report_export::query_craft_libs_remote_refs() else {
        return (None, None);
    };
    let mut best_tag: Option<((u64, u64, u64), String)> = None;
    for (tag, _) in refs.tags {
        if let Some(sv) = parse_stable_semver(&tag) {
            if best_tag.as_ref().map(|(v, _)| sv > *v).unwrap_or(true) {
                best_tag = Some((sv, tag));
            }
        }
    }
    (best_tag.map(|(_, t)| t), refs.main_rev)
}

fn query_crates_io_latest_stable(crate_name: &str) -> Option<String> {
    const MAX_CRATES_IO_RESPONSE_BYTES: usize = 262_144;
    if !crate_name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return None;
    }
    let url = format!("https://crates.io/api/v1/crates/{crate_name}");
    let out = Command::new("curl")
        .args([
            "-fsS",
            "--max-time",
            "3",
            "--max-filesize",
            "262144",
            "-H",
            "User-Agent: SpectraCraft-UpdateCheck/0.1 (trip3980/spectracraft)",
            &url,
        ])
        .output()
        .ok()?;
    if !out.status.success() || out.stdout.len() > MAX_CRATES_IO_RESPONSE_BYTES {
        return None;
    }
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    val.get("crate")
        .and_then(|c| c.get("max_stable_version"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
}

/// Inspect pinned `craft-libs` crates and direct `Cargo.toml` dependencies without modifying files.
pub fn run_update_check(
    workspace_root: &Path,
    settings_dir: Option<&Path>,
    online: bool,
) -> UpdateCheckReport {
    let snap = load_settings(settings_dir);
    let check_direct = snap.settings.updates.check_direct_dependencies;
    let staged_target_detail = snap
        .settings
        .updates
        .pending_staged_target
        .as_deref()
        .and_then(|raw| StagedTarget::from_raw(raw).ok());
    let staged_target = staged_target_detail.as_ref().map(|s| s.pin.clone());
    let has_staged_download = staged_target_detail.is_some();

    let (latest_tag, latest_main_rev) = if online {
        query_craft_libs_remote()
    } else {
        (None, None)
    };

    let craft_has_newer = if let Some(ref tag) = latest_tag {
        CRAFT_LIBS_PIN_KIND != "tag" || tag != CRAFT_LIBS_PIN
    } else if let Some(ref main_sha) = latest_main_rev {
        main_sha != CRAFT_LIBS_PIN
    } else {
        false
    };

    let craft_libs: Vec<CraftLibsUpdateEntry> = CRAFT_LIBS_PINS
        .iter()
        .map(|pin| {
            let wrapper = if pin.crate_name == "craft-settings" {
                "spectracraft-mono/src/settings_store.rs"
            } else {
                "spectracraft-mono/src/report_export.rs"
            };
            CraftLibsUpdateEntry {
                crate_name: pin.crate_name.to_string(),
                wrapper_module: wrapper.to_string(),
                current_pin_kind: pin.pin_kind.to_string(),
                current_pin: pin.pin_value.to_string(),
                latest_tag: latest_tag.clone(),
                latest_main_rev: latest_main_rev.clone(),
                update_available: craft_has_newer,
                incorporated_on_update: true,
            }
        })
        .collect();

    let root_toml = std::fs::read_to_string(workspace_root.join("Cargo.toml")).ok();
    let cargo_toml_path = workspace_root.join("spectracraft-mono/Cargo.toml");
    let raw_deps = std::fs::read_to_string(&cargo_toml_path)
        .map(|s| parse_direct_deps_with_workspace(&s, root_toml.as_deref()))
        .unwrap_or_default();

    let mut direct_deps = Vec::with_capacity(raw_deps.len());
    let mut direct_updates_count = 0usize;
    let mut direct_sig_parts = Vec::new();

    for (name, current_ver, optional) in raw_deps {
        let should_query = online && check_direct && !optional;
        let latest = if should_query {
            query_crates_io_latest_stable(&name)
        } else {
            None
        };
        let is_newer = match (
            parse_stable_semver(&current_ver),
            latest.as_deref().and_then(parse_stable_semver),
        ) {
            (Some(cur), Some(lat)) => lat > cur,
            _ => false,
        };
        if is_newer {
            direct_updates_count += 1;
            if let Some(ref lat) = latest {
                direct_sig_parts.push(format!("{name}:{lat}"));
            }
        }
        let status = if !online {
            "offline (not queried)".to_string()
        } else if optional {
            "optional feature dep (checked manually)".to_string()
        } else if !check_direct {
            "skipped by settings".to_string()
        } else if is_newer {
            format!(
                "newer release {} available",
                latest.as_deref().unwrap_or("?")
            )
        } else if latest.is_some() {
            "up to date".to_string()
        } else {
            "registry unreachable".to_string()
        };
        direct_deps.push(DirectDepUpdateEntry {
            crate_name: name,
            current_version: current_ver,
            optional,
            latest_version: latest,
            update_available: is_newer,
            status,
        });
    }

    let has_updates = craft_has_newer || direct_updates_count > 0 || has_staged_download;
    let craft_sig = latest_tag
        .clone()
        .or_else(|| {
            latest_main_rev
                .as_ref()
                .map(|s| s[..s.len().min(8)].to_string())
        })
        .unwrap_or_else(|| CRAFT_LIBS_PIN[..CRAFT_LIBS_PIN.len().min(8)].to_string());
    let latest_notice_id = format!(
        "craft:{craft_sig}|deps:{}|staged:{}",
        if direct_sig_parts.is_empty() {
            "none".to_string()
        } else {
            direct_sig_parts.join(",")
        },
        staged_target.as_deref().unwrap_or("none")
    );

    let summary = if let Some(ref detail) = staged_target_detail {
        format!(
            "Downloaded update ({}) is ready to apply on confirmation.",
            detail.display_label
        )
    } else if craft_has_newer && direct_updates_count > 0 {
        format!(
            "Newer craft-libs revision and {direct_updates_count} direct Rust crate release(s) available."
        )
    } else if craft_has_newer {
        if let Some(ref tag) = latest_tag {
            let short_pin = &CRAFT_LIBS_PIN[..CRAFT_LIBS_PIN.len().min(8)];
            format!("Newer craft-libs tag {tag} is available (currently pinned to {CRAFT_LIBS_PIN_KIND} {short_pin}).")
        } else {
            "Newer craft-libs commit is available on storytold/craft-libs.".into()
        }
    } else if direct_updates_count > 0 {
        format!(
            "{direct_updates_count} direct Rust dependency update(s) available ({}).",
            direct_sig_parts.join(", ")
        )
    } else if online {
        "All pinned craft-libs crates and checked direct dependencies are up to date.".into()
    } else {
        "Offline pin check completed (enable online check to query GitHub & crates.io).".into()
    };

    let shared_artcraft_adopted: Vec<String> = CRAFT_LIBS_PINS
        .iter()
        .map(|p| p.crate_name.to_string())
        .collect();
    let shared_artcraft_unused: Vec<String> = ARTCRAFT_SHARED_INTEGRATION_POINTS
        .iter()
        .filter(|pt| !shared_artcraft_adopted.iter().any(|a| a == pt.crate_name))
        .map(|pt| pt.crate_name.to_string())
        .collect();

    UpdateCheckReport {
        checked_at_unix: unix_now(),
        online,
        has_updates,
        has_staged_download,
        staged_target,
        staged_target_detail,
        latest_notice_id,
        summary,
        craft_libs_repo: CRAFT_LIBS_REPO.into(),
        craft_libs,
        direct_deps,
        shared_artcraft_adopted,
        shared_artcraft_unused,
        incorporation_policy: "Only headless ArtCraft crates pinned by SpectraCraft (craft-pdf, craft-atomic, craft-wordmodel, craft-docx, craft-midi, craft-settings) are incorporated behind thin wrappers (report_export.rs, settings_store.rs); craft-ui / egui crates remain strictly excluded so native desktop stays on GPUI.".into(),
    }
}

/// Handle user choice `"not_now"` — does nothing to dependencies, remembers dismissal.
pub fn apply_not_now(settings_dir: Option<&Path>, notice_id: &str) -> Result<UpdateActionResult> {
    let clean = notice_id.trim().chars().take(180).collect::<String>();
    mutate_settings(settings_dir, |s| {
        s.updates.last_action = "not_now".into();
        if !clean.is_empty() {
            s.updates.dismissed_notice_id = Some(clean.clone());
        }
    })?;
    Ok(UpdateActionResult {
        action: "not_now".into(),
        ok: true,
        message: "Update dismissed for this session and version. SpectraCraft will not nag again until next launch or a newer release.".into(),
        sweep_test_ran: false,
        sweep_test_passed: false,
        unit_tests_passed: false,
        rolled_back: false,
        rollback_verified: false,
        staged_target: None,
        staged_target_detail: None,
        dismissed_notice_id: if clean.is_empty() { None } else { Some(clean) },
    })
}

/// Handle user choice `"download_later"` (Audit H12, M9):
/// Acquires exclusive update lock, resolves and fetches the selected target's lockfile and
/// sources inside an isolated temp staging workspace without touching live manifests, and
/// persists a structured `StagedTarget`.
pub fn apply_download_later(
    workspace_root: &Path,
    settings_dir: Option<&Path>,
    target: Option<&str>,
) -> Result<UpdateActionResult> {
    let _lock = UpdateLockGuard::acquire(workspace_root)?;
    let staged = match target.map(str::trim).filter(|t| !t.is_empty()) {
        Some(raw) => StagedTarget::from_raw(raw)?,
        None => StagedTarget::from_pin(CRAFT_LIBS_PIN)?,
    };

    let root_toml_path = workspace_root.join("Cargo.toml");
    let cargo_toml_path = workspace_root.join("spectracraft-mono/Cargo.toml");
    let cargo_lock_path = workspace_root.join("Cargo.lock");
    let orig_root_toml = std::fs::read_to_string(&root_toml_path).ok();
    let orig_toml = std::fs::read_to_string(&cargo_toml_path)?;
    let orig_lock = std::fs::read(&cargo_lock_path).ok();
    let (patched_root_toml, root_changed) = match orig_root_toml.as_deref() {
        Some(raw) => {
            let (patched, c) = patch_craft_libs_pin(raw, &staged);
            (Some(patched), c)
        }
        None => (None, false),
    };
    let (patched_toml, crate_changed) = patch_craft_libs_pin(&orig_toml, &staged);
    let changed = root_changed || crate_changed;

    let stage = StagedWorkspace::create_with_root(
        workspace_root,
        patched_root_toml.as_deref(),
        &patched_toml,
        orig_lock.as_deref(),
    )?;
    let target_dir = resolve_cargo_target_dir(workspace_root);
    let cargo = cargo_bin();

    if changed {
        let mut upd_args: Vec<&str> = Vec::with_capacity(1 + CRAFT_LIBS_PINS.len() * 2);
        upd_args.push("update");
        for pin in CRAFT_LIBS_PINS {
            upd_args.push("-p");
            upd_args.push(pin.crate_name);
        }
        let upd = run_command_with_timeout(
            &cargo,
            &upd_args,
            &stage.root,
            &[("CARGO_TARGET_DIR", target_dir.as_path())],
            UPDATE_CMD_TIMEOUT,
        )?;
        if !upd.success {
            let reason = if upd.timed_out {
                "timed out while resolving staged lockfile".to_string()
            } else {
                upd.stderr
            };
            return Err(format!("cargo update in staging failed: {reason}").into());
        }
    }

    let fetch = run_command_with_timeout(
        &cargo,
        &["fetch", "--locked"],
        &stage.root,
        &[("CARGO_TARGET_DIR", target_dir.as_path())],
        UPDATE_CMD_TIMEOUT,
    )?;
    if !fetch.success {
        let reason = if fetch.timed_out {
            "timed out while fetching selected crate sources".to_string()
        } else {
            fetch.stderr
        };
        return Err(format!("cargo fetch in staging failed: {reason}").into());
    }

    mutate_settings(settings_dir, |s| {
        s.updates.last_action = "download_later".into();
        s.updates.pending_staged_target = Some(staged.to_persisted_json());
    })?;

    Ok(UpdateActionResult {
        action: "download_later".into(),
        ok: true,
        message: format!(
            "Resolved and fetched sources for {} into local Cargo cache via isolated staging. Live manifests remain untouched until you confirm 'Update now'.",
            staged.display_label
        ),
        sweep_test_ran: false,
        sweep_test_passed: false,
        unit_tests_passed: false,
        rolled_back: false,
        rollback_verified: false,
        staged_target: Some(staged.pin.clone()),
        staged_target_detail: Some(staged),
        dismissed_notice_id: None,
    })
}

/// Handle user choice `"update_now"` (Audit H12, M9):
/// Acquires exclusive lock, stages candidate manifests into an isolated temporary workspace,
/// runs `cargo update` + mandatory 20 Hz–20 kHz sweep test + Rust library unit tests with
/// explicit timeouts, and publishes manifests to the live workspace ONLY after all gates pass.
pub fn apply_update_now(
    workspace_root: &Path,
    settings_dir: Option<&Path>,
    target_rev_or_tag: Option<&str>,
) -> Result<UpdateActionResult> {
    let _lock = UpdateLockGuard::acquire(workspace_root)?;

    let root_toml_path = workspace_root.join("Cargo.toml");
    let cargo_toml_path = workspace_root.join("spectracraft-mono/Cargo.toml");
    let cargo_lock_path = workspace_root.join("Cargo.lock");
    let orig_root_toml = std::fs::read_to_string(&root_toml_path).ok();
    let orig_root_toml_bytes = orig_root_toml.as_ref().map(|s| s.as_bytes().to_vec());
    let orig_toml = std::fs::read_to_string(&cargo_toml_path)?;
    let orig_toml_bytes = orig_toml.as_bytes().to_vec();
    let orig_lock_bytes = std::fs::read(&cargo_lock_path).ok();

    let resolved_target: Option<StagedTarget> =
        match target_rev_or_tag.map(str::trim).filter(|t| !t.is_empty()) {
            Some(raw) => Some(StagedTarget::from_raw(raw)?),
            None => load_settings(settings_dir)
                .settings
                .updates
                .pending_staged_target
                .as_deref()
                .and_then(|raw| StagedTarget::from_raw(raw).ok()),
        };

    let (candidate_root_toml, root_pin_changed, candidate_toml, crate_pin_changed, bumped_note) =
        match resolved_target.as_ref() {
            Some(target) => {
                let (patched_root, r_changed) = match orig_root_toml.as_deref() {
                    Some(raw) => {
                        let (p, c) = patch_craft_libs_pin(raw, target);
                        (Some(p), c)
                    }
                    None => (None, false),
                };
                let (patched_crate, c_changed) = patch_craft_libs_pin(&orig_toml, target);
                let note = if r_changed || c_changed {
                    format!(
                        "bumped pinned craft-libs to {}",
                        target.toml_pin_assignment()
                    )
                } else {
                    format!("verified pin {}", target.display_label)
                };
                (patched_root, r_changed, patched_crate, c_changed, note)
            }
            None => (
                orig_root_toml.clone(),
                false,
                orig_toml.clone(),
                false,
                "verified current pins".to_string(),
            ),
        };
    let pin_changed = root_pin_changed || crate_pin_changed;

    let stage = StagedWorkspace::create_with_root(
        workspace_root,
        candidate_root_toml.as_deref(),
        &candidate_toml,
        orig_lock_bytes.as_deref(),
    )?;
    let target_dir = resolve_cargo_target_dir(workspace_root);
    let cargo = cargo_bin();

    if pin_changed {
        let mut upd_args: Vec<&str> = Vec::with_capacity(1 + CRAFT_LIBS_PINS.len() * 2);
        upd_args.push("update");
        for pin in CRAFT_LIBS_PINS {
            upd_args.push("-p");
            upd_args.push(pin.crate_name);
        }
        let upd = match run_command_with_timeout(
            &cargo,
            &upd_args,
            &stage.root,
            &[("CARGO_TARGET_DIR", target_dir.as_path())],
            UPDATE_CMD_TIMEOUT,
        ) {
            Ok(out) => out,
            Err(err) => {
                return Ok(UpdateActionResult {
                    action: "update_now".into(),
                    ok: false,
                    message: format!(
                        "Could not run cargo update in staging ({err}); live workspace was not modified."
                    ),
                    sweep_test_ran: false,
                    sweep_test_passed: false,
                    unit_tests_passed: false,
                    rolled_back: false,
                    rollback_verified: true,
                    staged_target: resolved_target.as_ref().map(|s| s.pin.clone()),
                    staged_target_detail: resolved_target,
                    dismissed_notice_id: None,
                });
            }
        };
        if !upd.success {
            let reason = if upd.timed_out {
                "timed out and subprocess was terminated".to_string()
            } else {
                upd.stderr
            };
            return Ok(UpdateActionResult {
                action: "update_now".into(),
                ok: false,
                message: format!(
                    "Staged cargo update failed ({reason}); live workspace was not modified."
                ),
                sweep_test_ran: false,
                sweep_test_passed: false,
                unit_tests_passed: false,
                rolled_back: false,
                rollback_verified: true,
                staged_target: resolved_target.as_ref().map(|s| s.pin.clone()),
                staged_target_detail: resolved_target,
                dismissed_notice_id: None,
            });
        }
    }

    // Mandatory verification gate 1: 10s 20 Hz–20 kHz sine sweep report + viewer + craft-pdf export test
    let sweep = match run_command_with_timeout(
        &cargo,
        &[
            "test",
            "--locked",
            "--release",
            "-p",
            "spectracraft-mono",
            "--test",
            "technical_report_sweep",
        ],
        &stage.root,
        &[("CARGO_TARGET_DIR", target_dir.as_path())],
        UPDATE_CMD_TIMEOUT,
    ) {
        Ok(out) => out,
        Err(err) => {
            return Ok(UpdateActionResult {
                action: "update_now".into(),
                ok: false,
                message: format!(
                    "Could not execute sweep verification ({err}); live workspace was not modified."
                ),
                sweep_test_ran: false,
                sweep_test_passed: false,
                unit_tests_passed: false,
                rolled_back: false,
                rollback_verified: true,
                staged_target: resolved_target.as_ref().map(|s| s.pin.clone()),
                staged_target_detail: resolved_target,
                dismissed_notice_id: None,
            });
        }
    };
    if !sweep.success {
        let reason = if sweep.timed_out {
            "timed out and subprocess was terminated".to_string()
        } else {
            sweep.stderr
        };
        return Ok(UpdateActionResult {
            action: "update_now".into(),
            ok: false,
            message: format!(
                "Mandatory 20 Hz–20 kHz sweep verification failed in staging ({reason}); live Cargo.toml & Cargo.lock were not modified."
            ),
            sweep_test_ran: true,
            sweep_test_passed: false,
            unit_tests_passed: false,
            rolled_back: false,
            rollback_verified: true,
            staged_target: resolved_target.as_ref().map(|s| s.pin.clone()),
            staged_target_detail: resolved_target,
            dismissed_notice_id: None,
        });
    }

    // Mandatory verification gate 2: full library unit tests (including Stage 1 physics + settings_store)
    let unit = match run_command_with_timeout(
        &cargo,
        &[
            "test",
            "--locked",
            "--release",
            "-p",
            "spectracraft-mono",
            "--lib",
        ],
        &stage.root,
        &[("CARGO_TARGET_DIR", target_dir.as_path())],
        UPDATE_CMD_TIMEOUT,
    ) {
        Ok(out) => out,
        Err(err) => {
            return Ok(UpdateActionResult {
                action: "update_now".into(),
                ok: false,
                message: format!(
                    "Could not execute library unit tests ({err}); live workspace was not modified."
                ),
                sweep_test_ran: true,
                sweep_test_passed: true,
                unit_tests_passed: false,
                rolled_back: false,
                rollback_verified: true,
                staged_target: resolved_target.as_ref().map(|s| s.pin.clone()),
                staged_target_detail: resolved_target,
                dismissed_notice_id: None,
            });
        }
    };
    if !unit.success {
        let reason = if unit.timed_out {
            "timed out and subprocess was terminated".to_string()
        } else {
            unit.stderr
        };
        return Ok(UpdateActionResult {
            action: "update_now".into(),
            ok: false,
            message: format!(
                "Rust library unit tests failed in staging ({reason}); live Cargo.toml & Cargo.lock were not modified."
            ),
            sweep_test_ran: true,
            sweep_test_passed: true,
            unit_tests_passed: false,
            rolled_back: false,
            rollback_verified: true,
            staged_target: resolved_target.as_ref().map(|s| s.pin.clone()),
            staged_target_detail: resolved_target,
            dismissed_notice_id: None,
        });
    }

    // All staging verification gates passed -> atomically publish staged manifests to live workspace.
    if pin_changed {
        let mono_lock_path = workspace_root.join("spectracraft-mono/Cargo.lock");
        let orig_mono_lock_bytes = std::fs::read(&mono_lock_path).ok();
        let report_export_path = workspace_root.join("spectracraft-mono/src/report_export.rs");
        let orig_report_export_bytes = std::fs::read(&report_export_path).ok();
        let patched_report_export = match (
            orig_report_export_bytes
                .as_deref()
                .and_then(|b| std::str::from_utf8(b).ok()),
            resolved_target.as_ref(),
        ) {
            (Some(src), Some(target)) => {
                let (patched, changed_rs) = patch_report_export_pin_constants(src, target);
                changed_rs.then_some(patched.into_bytes())
            }
            _ => None,
        };

        let staged_root_toml_bytes = stage
            .root_toml_path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok());
        let staged_toml_bytes = std::fs::read(&stage.cargo_toml_path)?;
        let staged_lock_bytes = std::fs::read(&stage.cargo_lock_path).ok();

        let publish_res: Result<()> = (|| {
            if root_pin_changed {
                if let Some(ref root_bytes) = staged_root_toml_bytes {
                    crate::report_export::atomic_write_bytes(&root_toml_path, root_bytes)?;
                }
            }
            if crate_pin_changed {
                crate::report_export::atomic_write_bytes(&cargo_toml_path, &staged_toml_bytes)?;
            }
            if let Some(ref lock_bytes) = staged_lock_bytes {
                crate::report_export::atomic_write_bytes(&cargo_lock_path, lock_bytes)?;
                if orig_mono_lock_bytes.is_some() {
                    crate::report_export::atomic_write_bytes(&mono_lock_path, lock_bytes)?;
                }
            }
            if let Some(ref rs_bytes) = patched_report_export {
                crate::report_export::atomic_write_bytes(&report_export_path, rs_bytes)?;
            }
            Ok(())
        })();

        if let Err(err) = publish_res {
            let root_ok = match orig_root_toml_bytes.as_deref() {
                Some(orig_root) if root_pin_changed => {
                    restore_and_verify_file(&root_toml_path, orig_root)
                }
                _ => true,
            };
            let crate_and_lock_ok = restore_and_verify_snapshot(
                &cargo_toml_path,
                &orig_toml_bytes,
                &cargo_lock_path,
                orig_lock_bytes.as_deref(),
            );
            let mono_lock_ok = match orig_mono_lock_bytes.as_deref() {
                Some(orig_mono) => restore_and_verify_file(&mono_lock_path, orig_mono),
                None => true,
            };
            let rs_ok = match (
                orig_report_export_bytes.as_deref(),
                patched_report_export.as_ref(),
            ) {
                (Some(orig_rs), Some(_)) => restore_and_verify_file(&report_export_path, orig_rs),
                _ => true,
            };
            let verified = root_ok && crate_and_lock_ok && mono_lock_ok && rs_ok;
            return Ok(UpdateActionResult {
                action: "update_now".into(),
                ok: false,
                message: if verified {
                    format!(
                        "Failed to publish verified manifests ({err}); rolled back and verified original SHA-256 bytes."
                    )
                } else {
                    format!(
                        "Failed to publish verified manifests ({err}); rollback could not verify restored bytes — inspect Cargo.toml and Cargo.lock."
                    )
                },
                sweep_test_ran: true,
                sweep_test_passed: true,
                unit_tests_passed: true,
                rolled_back: verified,
                rollback_verified: verified,
                staged_target: None,
                staged_target_detail: None,
                dismissed_notice_id: None,
            });
        }
    }

    let now_s = format!("unix:{}", unix_now());
    mutate_settings(settings_dir, |s| {
        s.updates.last_action = "updated".into();
        s.updates.pending_staged_target = None;
        s.updates.dismissed_notice_id = None;
        s.updates.last_updated_at = Some(now_s);
    })?;

    Ok(UpdateActionResult {
        action: "update_now".into(),
        ok: true,
        message: format!(
            "Update verified ({bumped_note}): mandatory 20 Hz–20 kHz sweep test and full Rust unit suite passed 100% in isolated staging before publish."
        ),
        sweep_test_ran: true,
        sweep_test_passed: true,
        unit_tests_passed: true,
        rolled_back: false,
        rollback_verified: false,
        staged_target: None,
        staged_target_detail: None,
        dismissed_notice_id: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "spectracraft_upd_{tag}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn explicit_pin_validation_accepts_tags_and_commits_and_rejects_floating_branches() {
        assert!(is_valid_explicit_pin("v0.1.0"));
        assert!(is_valid_explicit_pin("0.2.4"));
        assert!(is_valid_explicit_pin(
            "05b99ee5dcd64f2c954a693ef361301214ddc3c7"
        ));
        assert!(!is_valid_explicit_pin("main"));
        assert!(!is_valid_explicit_pin("master"));
        assert!(!is_valid_explicit_pin("v1.0.0-alpha.1"));
        assert!(!is_valid_explicit_pin("=0.1.0"));
        assert!(!is_valid_explicit_pin("--help"));
        assert!(!is_valid_explicit_pin(""));
    }

    #[test]
    fn m9_staged_target_roundtrips_raw_legacy_and_json_formats() {
        let from_tag = StagedTarget::from_raw("v0.2.1").unwrap();
        assert_eq!(from_tag.pin, "v0.2.1");
        assert_eq!(from_tag.kind, "tag");
        assert_eq!(from_tag.display_label, "craft-libs@v0.2.1");

        // Legacy display string persisted by older versions parses cleanly without failing validation
        let from_legacy = StagedTarget::from_raw("craft-libs@v0.2.1").unwrap();
        assert_eq!(from_legacy, from_tag);

        // Persisted JSON round-trips cleanly
        let json = from_tag.to_persisted_json();
        let from_json = StagedTarget::from_raw(&json).unwrap();
        assert_eq!(from_json, from_tag);

        // Commit SHA sets kind = "rev"
        let from_rev = StagedTarget::from_raw("craft-libs@abcdef123456").unwrap();
        assert_eq!(from_rev.pin, "abcdef123456");
        assert_eq!(from_rev.kind, "rev");

        // Floating branch rejected
        assert!(StagedTarget::from_raw("craft-libs@main").is_err());
    }

    #[test]
    fn h12_exclusive_update_lock_blocks_live_holder_and_reclaims_stale_pid() {
        let dir = temp_dir("lock");
        fn alive_1001(pid: u32) -> bool {
            pid == 1001
        }
        fn none_alive(_pid: u32) -> bool {
            false
        }

        let guard1 = UpdateLockGuard::acquire_with_liveness(&dir, 1001, alive_1001).unwrap();
        // Second caller while PID 1001 is alive must fail
        assert!(UpdateLockGuard::acquire_with_liveness(&dir, 2002, alive_1001).is_err());

        // Simulate crash (forget guard so lock remains on disk) -> dead PID allows reclamation
        std::mem::forget(guard1);
        let guard2 = UpdateLockGuard::acquire_with_liveness(&dir, 2002, none_alive).unwrap();
        drop(guard2);
        assert!(!dir.join(UPDATE_LOCK_FILE).exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn h12_missing_cargo_leaves_live_workspace_untouched() {
        struct EnvRestoreGuard {
            key: &'static str,
            prev: Option<std::ffi::OsString>,
        }
        impl Drop for EnvRestoreGuard {
            fn drop(&mut self) {
                if let Some(ref val) = self.prev {
                    std::env::set_var(self.key, val);
                } else {
                    std::env::remove_var(self.key);
                }
            }
        }

        let _env_lock = crate::settings_store::test_env_lock()
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let prev = std::env::var_os("SPECTRACRAFT_CARGO_BIN");
        let _restore = EnvRestoreGuard {
            key: "SPECTRACRAFT_CARGO_BIN",
            prev,
        };

        let dir = temp_dir("missing_cargo");
        let crate_dir = dir.join("spectracraft-mono");
        std::fs::create_dir_all(crate_dir.join("src")).unwrap();
        let toml_body = format!(
            "[package]\nname = \"spectracraft-mono\"\n[dependencies]\ncraft-pdf = {{ git = \"https://github.com/storytold/craft-libs\", {CRAFT_LIBS_PIN_KIND} = \"{CRAFT_LIBS_PIN}\" }}\n"
        );
        std::fs::write(
            dir.join("Cargo.toml"),
            "[workspace]\nmembers = [\"spectracraft-mono\"]\n",
        )
        .unwrap();
        std::fs::write(crate_dir.join("Cargo.toml"), &toml_body).unwrap();
        std::fs::write(dir.join("Cargo.lock"), "# original lock\n").unwrap();

        let orig_toml_sha = sha256(toml_body.as_bytes());
        let orig_lock_sha = sha256(b"# original lock\n");

        // Point SPECTRACRAFT_CARGO_BIN at nonexistent executable under synchronized lock
        std::env::set_var(
            "SPECTRACRAFT_CARGO_BIN",
            "/nonexistent/spectracraft-cargo-bin",
        );
        let settings_dir = temp_dir("missing_cargo_settings");
        let res = apply_update_now(&dir, Some(&settings_dir), Some("v9.9.9")).unwrap();
        drop(_restore);

        assert!(!res.ok);
        assert!(res.rollback_verified);
        assert_eq!(
            sha256(&std::fs::read(crate_dir.join("Cargo.toml")).unwrap()),
            orig_toml_sha
        );
        assert_eq!(
            sha256(&std::fs::read(dir.join("Cargo.lock")).unwrap()),
            orig_lock_sha
        );

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&settings_dir);
    }

    #[test]
    fn h12_verified_rollback_checks_restored_sha256_bytes() {
        let dir = temp_dir("rollback_verify");
        let toml_path = dir.join("Cargo.toml");
        let lock_path = dir.join("Cargo.lock");
        let orig_toml = b"orig-toml-bytes";
        let orig_lock = b"orig-lock-bytes";
        std::fs::write(&toml_path, b"corrupted-partial-write").unwrap();
        std::fs::write(&lock_path, b"corrupted-lock").unwrap();

        let ok = restore_and_verify_snapshot(&toml_path, orig_toml, &lock_path, Some(orig_lock));
        assert!(ok);
        assert_eq!(std::fs::read(&toml_path).unwrap(), orig_toml);
        assert_eq!(std::fs::read(&lock_path).unwrap(), orig_lock);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn direct_dep_parser_extracts_exact_versions_and_skips_git_entries() {
        let sample = r#"
[dependencies]
craft-pdf = { git = "https://github.com/storytold/craft-libs", rev = "05b99ee5" }
hound = "=3.5.1"
serde = { version = "=1.0.228", features = ["derive"] }
rfd = { version = "=0.15.4", optional = true }

[dev-dependencies]
png = "=0.18.1"
"#;
        let deps = parse_direct_deps_from_toml(sample);
        assert_eq!(
            deps,
            vec![
                ("hound".into(), "3.5.1".into(), false),
                ("serde".into(), "1.0.228".into(), false),
                ("rfd".into(), "0.15.4".into(), true),
            ]
        );
    }

    #[test]
    fn r14_staged_workspace_copies_source_qualification_and_capture_reference() {
        let dir = temp_dir("r14_staged_assets");
        let crate_dir = dir.join("spectracraft-mono");
        std::fs::create_dir_all(crate_dir.join("src")).unwrap();
        std::fs::create_dir_all(crate_dir.join("source-qualification")).unwrap();
        std::fs::create_dir_all(crate_dir.join("capture-reference")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[workspace]\nmembers=[\"spectracraft-mono\"]\n",
        )
        .unwrap();
        std::fs::write(dir.join("Cargo.lock"), "# lock\n").unwrap();
        std::fs::write(
            crate_dir.join("Cargo.toml"),
            "[package]\nname=\"spectracraft-mono\"\n",
        )
        .unwrap();
        std::fs::write(
            crate_dir.join("source-qualification/manifest.json"),
            "{\"schema_version\":1}",
        )
        .unwrap();
        std::fs::write(
            crate_dir.join("capture-reference/source-profiles-138.json"),
            "[]",
        )
        .unwrap();

        let staged = StagedWorkspace::create(
            &dir,
            "[package]\nname=\"spectracraft-mono\"\n",
            Some(b"# lock\n"),
        )
        .unwrap();
        assert!(staged
            .root
            .join("spectracraft-mono/source-qualification/manifest.json")
            .exists());
        assert!(staged
            .root
            .join("spectracraft-mono/capture-reference/source-profiles-138.json")
            .exists());
        drop(staged);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stage1_workspace_dep_parser_resolves_workspace_inherited_versions_and_skips_git() {
        let root_toml = r#"
[workspace]
members = ["spectracraft-mono", "apps/spectracraft-gpui"]

[workspace.dependencies]
craft-pdf = { git = "https://github.com/storytold/craft-libs", rev = "05b99ee5", default-features = false }
gpui = { git = "https://github.com/zed-industries/zed", rev = "ed8dc1b6" }
hound = "=3.5.1"
serde = { version = "=1.0.228", features = ["derive"] }
rodio = { version = "=0.20.1", default-features = false }
"#;
        let crate_toml = r#"
[dependencies]
craft-pdf.workspace = true
hound.workspace = true
serde = { workspace = true, features = ["derive"] }
rodio = { workspace = true, optional = true }
rustfft = "=6.4.1"
"#;
        assert_eq!(
            parse_workspace_members_from_toml(root_toml),
            vec![
                "spectracraft-mono".to_string(),
                "apps/spectracraft-gpui".to_string()
            ]
        );
        let deps = parse_direct_deps_with_workspace(crate_toml, Some(root_toml));
        assert_eq!(
            deps,
            vec![
                ("hound".into(), "3.5.1".into(), false),
                ("serde".into(), "1.0.228".into(), false),
                ("rodio".into(), "0.20.1".into(), true),
                ("rustfft".into(), "6.4.1".into(), false),
            ]
        );
    }

    #[test]
    fn stage1_staged_workspace_stages_gpui_member_and_patches_root_workspace_pins() {
        let dir = temp_dir("stage1_ws_gpui");
        let crate_dir = dir.join("spectracraft-mono");
        let gpui_dir = dir.join("apps/spectracraft-gpui");
        std::fs::create_dir_all(crate_dir.join("src")).unwrap();
        std::fs::create_dir_all(gpui_dir.join("src")).unwrap();

        let root_toml = format!(
            "[workspace]\nmembers = [\n    \"spectracraft-mono\",\n    \"apps/spectracraft-gpui\",\n]\ndefault-members = [\"spectracraft-mono\"]\n\n[workspace.dependencies]\ncraft-pdf = {{ git = \"https://github.com/storytold/craft-libs\", {CRAFT_LIBS_PIN_KIND} = \"{CRAFT_LIBS_PIN}\" }}\n"
        );
        let crate_toml =
            "[package]\nname = \"spectracraft-mono\"\n[dependencies]\ncraft-pdf.workspace = true\n";
        let gpui_toml = "[package]\nname = \"spectracraft-gpui\"\nversion = \"0.1.0\"\n";
        std::fs::write(dir.join("Cargo.toml"), &root_toml).unwrap();
        std::fs::write(dir.join("Cargo.lock"), "# lock\n").unwrap();
        std::fs::write(crate_dir.join("Cargo.toml"), crate_toml).unwrap();
        std::fs::write(gpui_dir.join("Cargo.toml"), gpui_toml).unwrap();
        std::fs::write(
            gpui_dir.join("rust-toolchain.toml"),
            "[toolchain]\nchannel = \"1.100.0\"\n",
        )
        .unwrap();
        std::fs::write(gpui_dir.join("src/main.rs"), "fn main() {}\n").unwrap();

        let target = StagedTarget::from_raw("v0.2.0").unwrap();
        let (patched_root, root_changed) = patch_craft_libs_pin(&root_toml, &target);
        let (_, crate_changed) = patch_craft_libs_pin(crate_toml, &target);
        assert!(root_changed);
        assert!(!crate_changed);
        assert!(patched_root.contains("tag = \"v0.2.0\""));

        let staged = StagedWorkspace::create_with_root(
            &dir,
            Some(&patched_root),
            crate_toml,
            Some(b"# lock\n"),
        )
        .unwrap();
        assert!(staged
            .root
            .join("apps/spectracraft-gpui/Cargo.toml")
            .is_file());
        assert!(staged
            .root
            .join("apps/spectracraft-gpui/rust-toolchain.toml")
            .exists());
        assert!(staged
            .root
            .join("apps/spectracraft-gpui/src/main.rs")
            .exists());
        assert!(std::fs::read_to_string(staged.root.join("Cargo.toml"))
            .unwrap()
            .contains("tag = \"v0.2.0\""));

        drop(staged);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
