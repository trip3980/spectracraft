#![forbid(unsafe_code)]
//! Cloud-Sandbox & Low-RAM Container Diet + Hardware-Probed GUI Admission Controller (`v0.9`).
//!
//! Upgrades `v0.8` with native under-`4 GiB` `egui 0.36` desktop compilation and testing:
//! 1. Recognizes pure `crates.io` `egui 0.36` / `eframe 0.36` desktop manifests
//!    (`is_egui_native_ui_manifest`) and admits them for full native `cargo clippy` +
//!    `cargo test` (`egui_kittest` headless click tests) inside `< 4 GiB` containers
//!    (`FULL_NATIVE_EGUI_MIN_TOTAL_MIB = 3072.0`), eliminating skipped-GUI false greens.
//! 2. Preserves the `6,144 MiB` guard strictly for legacy Zed `gpui` Git-monorepo manifests.
//! 3. Resolves workspace-inherited Rust editions (`detect_manifest_rust_edition`) and sweeps
//!    disposable `tmpfs` / `.crate` tarball caches mid-suite so peak RAM stays under `4 GiB`.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const FULL_NATIVE_GUI_MIN_TOTAL_MIB: f64 = 6144.0;
pub const FULL_NATIVE_GUI_MIN_AVAIL_MIB: f64 = 2600.0;

/// Lean `crates.io` `egui 0.36` / `eframe 0.36` desktop shells compile cleanly inside `< 4 GiB`
/// cloud containers with `CARGO_BUILD_JOBS=1` (`~1.1-1.9 GiB` peak RSS, zero Zed Git fetch).
pub const FULL_NATIVE_EGUI_MIN_TOTAL_MIB: f64 = 3072.0;
pub const FULL_NATIVE_EGUI_MIN_AVAIL_MIB: f64 = 1250.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContainerMemoryTelemetry {
    pub total_mib: f64,
    pub proc_avail_mib: f64,
    pub shmem_mib: f64,
    pub cgroup_headroom_mib: Option<f64>,
    pub effective_avail_mib: f64,
}

/// Pure parser computing remaining `cgroup` RAM headroom (`max - current`) in MiB.
pub fn parse_cgroup_headroom_mib(max_raw: Option<&str>, current_raw: Option<&str>) -> Option<f64> {
    let max_s = max_raw?.trim();
    if max_s.is_empty() || max_s == "max" {
        return None;
    }
    let max_bytes = max_s.parse::<u128>().ok()?;
    if max_bytes == 0 || max_bytes >= (1_u128 << 40) {
        return None;
    }
    let cur_bytes = current_raw?.trim().parse::<u128>().ok()?;
    let rem_bytes = max_bytes.saturating_sub(cur_bytes);
    Some((rem_bytes as f64) / (1024.0 * 1024.0))
}

/// Reads `/proc/meminfo` (`MemTotal`, `MemAvailable`, `Shmem`) and Linux `cgroup v2`/`v1`
/// memory counters, clamping `effective_avail_mib` to the tighter of the two bounds.
pub fn read_linux_memory_and_cgroup_headroom() -> ContainerMemoryTelemetry {
    let mut total_mib = 4096.0_f64;
    let mut proc_avail_mib = 3200.0_f64;
    let mut shmem_mib = 0.0_f64;

    if let Ok(meminfo) = fs::read_to_string("/proc/meminfo") {
        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:")
                && let Some(mib) = parse_meminfo_kib_to_mib(rest)
            {
                total_mib = mib.max(256.0);
            } else if let Some(rest) = line.strip_prefix("MemAvailable:")
                && let Some(mib) = parse_meminfo_kib_to_mib(rest)
            {
                proc_avail_mib = mib.max(64.0);
            } else if let Some(rest) = line.strip_prefix("Shmem:")
                && let Some(mib) = parse_meminfo_kib_to_mib(rest)
            {
                shmem_mib = mib.max(0.0);
            }
        }
    }

    let cg_v2_max = fs::read_to_string("/sys/fs/cgroup/memory.max").ok();
    let cg_v2_cur = fs::read_to_string("/sys/fs/cgroup/memory.current").ok();
    let cg_v1_max = fs::read_to_string("/sys/fs/cgroup/memory/memory.limit_in_bytes").ok();
    let cg_v1_cur = fs::read_to_string("/sys/fs/cgroup/memory/memory.usage_in_bytes").ok();

    let cgroup_headroom_mib = parse_cgroup_headroom_mib(cg_v2_max.as_deref(), cg_v2_cur.as_deref())
        .or_else(|| parse_cgroup_headroom_mib(cg_v1_max.as_deref(), cg_v1_cur.as_deref()));

    if let Some(max_s) = cg_v2_max.as_deref().or(cg_v1_max.as_deref())
        && let Ok(max_b) = max_s.trim().parse::<u128>()
        && max_b > 0
        && max_b < (1_u128 << 40)
    {
        let cg_total_mib = (max_b as f64) / (1024.0 * 1024.0);
        total_mib = total_mib.min(cg_total_mib);
    }

    let effective_avail_mib = match cgroup_headroom_mib {
        Some(cg_rem) => proc_avail_mib.min(cg_rem),
        None => proc_avail_mib,
    };

    ContainerMemoryTelemetry {
        total_mib,
        proc_avail_mib,
        shmem_mib,
        cgroup_headroom_mib,
        effective_avail_mib,
    }
}

fn parse_meminfo_kib_to_mib(rest: &str) -> Option<f64> {
    let digits: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
    let kib = digits.parse::<f64>().ok()?;
    Some(kib / 1024.0)
}

/// Builds an augmented `PATH` prepending `$CARGO_HOME/bin`, `/tmp/rustup/cargo/bin`, and `$HOME/.cargo/bin`
/// when present on disk so `cargo`, `rustfmt`, and `cargo-deny` resolve reliably across container subshells.
pub fn augmented_path_with_cargo_bin() -> Option<OsString> {
    let mut candidate_bins: Vec<PathBuf> = Vec::new();
    if let Some(ch) = resolve_cargo_home() {
        candidate_bins.push(ch.join("bin"));
    }
    candidate_bins.push(PathBuf::from("/var/tmp/rustup/cargo/bin"));
    candidate_bins.push(PathBuf::from("/tmp/rustup/cargo/bin"));
    if let Ok(home) = env::var("HOME")
        && !home.trim().is_empty()
    {
        candidate_bins.push(PathBuf::from(home).join(".cargo/bin"));
    }

    let mut final_paths: Vec<PathBuf> = Vec::new();
    for bin_dir in candidate_bins {
        if bin_dir.is_dir() && !final_paths.contains(&bin_dir) {
            final_paths.push(bin_dir);
        }
    }
    if let Some(existing_path) = env::var_os("PATH") {
        for p in env::split_paths(&existing_path) {
            if !final_paths.contains(&p) {
                final_paths.push(p);
            }
        }
    }
    env::join_paths(final_paths).ok()
}

/// Returns `true` when a manifest pulls `gpui` or Zed's large Git monorepo.
pub fn is_heavy_git_ui_manifest(repo_root: &Path, manifest_rel: &str) -> bool {
    let lower = manifest_rel.to_ascii_lowercase();
    if lower.contains("gpui") {
        return true;
    }
    if let Ok(raw) = fs::read_to_string(repo_root.join(manifest_rel)) {
        return raw.contains("zed-industries/zed") || raw.contains("package = \"gpui\"");
    }
    false
}

/// Returns `true` when `manifest_rel` is a lean `crates.io` `egui` / `eframe` desktop manifest
/// with zero Zed `gpui` Git-monorepo dependencies.
pub fn is_egui_native_ui_manifest(repo_root: &Path, manifest_rel: &str) -> bool {
    if is_heavy_git_ui_manifest(repo_root, manifest_rel) || is_tauri_shell_manifest(manifest_rel) {
        return false;
    }
    let Ok(raw) = fs::read_to_string(repo_root.join(manifest_rel)) else {
        return false;
    };
    (raw.contains("egui") || raw.contains("eframe")) && !raw.contains("zed-industries/zed")
}

/// Returns `true` when `manifest_rel` is the Tauri desktop/mobile shell manifest.
pub fn is_tauri_shell_manifest(manifest_rel: &str) -> bool {
    manifest_rel.starts_with("src-tauri/") || manifest_rel.contains("tauri")
}

/// Returns `true` for standalone desktop/mobile UI wrapper manifests (`apps/*`, `src-tauri/*`).
pub fn is_gui_shell_manifest(manifest_rel: &str) -> bool {
    manifest_rel.starts_with("apps/")
        || manifest_rel.starts_with("src-tauri/")
        || manifest_rel.contains("gpui")
        || manifest_rel.contains("tauri")
}

/// Checks whether `src-tauri/Cargo.toml` defines the `tauri-native` feature clutch with
/// `optional = true` on `tauri` and `tauri-build`.
pub fn manifest_has_optional_tauri_clutch(repo_root: &Path, manifest_rel: &str) -> bool {
    let Ok(raw) = fs::read_to_string(repo_root.join(manifest_rel)) else {
        return false;
    };
    raw.contains("tauri-native") && raw.contains("optional = true")
}

/// Returns `true` on macOS/Windows or on Linux when real native `webkit2gtk-4.1` and `gtk+-3.0`
/// development headers are installed (ignoring broken `/tmp/sysroot` shims).
/// Checks whether an `egui` desktop manifest declares the optional `os-audio-dialogs` clutch
/// so bare Linux cloud sandboxes lacking `pkg-config`/`libasound2-dev` still compile and run
/// 100% of `egui 0.36`, `eframe 0.36`, and `egui_kittest 0.36` tests natively via `--no-default-features`.
pub fn manifest_has_optional_os_audio_clutch(repo_root: &Path, manifest_rel: &str) -> bool {
    let Ok(raw) = fs::read_to_string(repo_root.join(manifest_rel)) else {
        return false;
    };
    raw.contains("os-audio-dialogs")
}

/// Returns `true` on macOS/Windows or on Linux when `pkg-config --exists alsa` succeeds.
pub fn host_has_native_alsa_dev() -> bool {
    if !cfg!(target_os = "linux") {
        return true;
    }
    Command::new("pkg-config")
        .args(["--exists", "alsa"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn host_has_native_webkit2gtk_dev() -> bool {
    if !cfg!(target_os = "linux") {
        return true;
    }
    Command::new("pkg-config")
        .args(["--exists", "webkit2gtk-4.1", "gtk+-3.0"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManifestAdmissionPlan {
    FullNativeAllTargets,
    FullNativeGuiShell,
    HeadlessCargoNoDefaultFeatures { reason: String },
    SandboxDeferredDirectRustfmtAndContractOnly { reason: String },
}

/// Decides the safest highest-fidelity verification mode for `manifest_rel`.
pub fn plan_manifest_admission(
    repo_root: &Path,
    manifest_rel: &str,
    mem: ContainerMemoryTelemetry,
    webkit2gtk_ready: bool,
    require_full_native: bool,
) -> ManifestAdmissionPlan {
    if !is_gui_shell_manifest(manifest_rel) {
        return ManifestAdmissionPlan::FullNativeAllTargets;
    }
    if require_full_native {
        return ManifestAdmissionPlan::FullNativeGuiShell;
    }

    if is_egui_native_ui_manifest(repo_root, manifest_rel) {
        let egui_ram_ok = mem.total_mib >= FULL_NATIVE_EGUI_MIN_TOTAL_MIB
            && mem.effective_avail_mib >= FULL_NATIVE_EGUI_MIN_AVAIL_MIB;
        if egui_ram_ok {
            return ManifestAdmissionPlan::FullNativeGuiShell;
        }
        return ManifestAdmissionPlan::SandboxDeferredDirectRustfmtAndContractOnly {
            reason: format!(
                "container RAM {:.0}/{:.0} MiB < {:.0}/{:.0} MiB floor required for native egui 0.36 check+test",
                mem.effective_avail_mib,
                mem.total_mib,
                FULL_NATIVE_EGUI_MIN_AVAIL_MIB,
                FULL_NATIVE_EGUI_MIN_TOTAL_MIB
            ),
        };
    }

    let ram_sufficient = mem.total_mib >= FULL_NATIVE_GUI_MIN_TOTAL_MIB
        && mem.effective_avail_mib >= FULL_NATIVE_GUI_MIN_AVAIL_MIB;

    if is_heavy_git_ui_manifest(repo_root, manifest_rel) {
        if ram_sufficient {
            return ManifestAdmissionPlan::FullNativeGuiShell;
        }
        return ManifestAdmissionPlan::SandboxDeferredDirectRustfmtAndContractOnly {
            reason: format!(
                "container RAM {:.0}/{:.0} MiB < {:.0}/{:.0} MiB floor required for Zed gpui clone+rustc (Cargo #11393)",
                mem.effective_avail_mib,
                mem.total_mib,
                FULL_NATIVE_GUI_MIN_AVAIL_MIB,
                FULL_NATIVE_GUI_MIN_TOTAL_MIB
            ),
        };
    }

    if is_tauri_shell_manifest(manifest_rel) {
        if ram_sufficient && webkit2gtk_ready {
            return ManifestAdmissionPlan::FullNativeGuiShell;
        }
        let why = if !webkit2gtk_ready {
            "Linux runner lacks native webkit2gtk-4.1/gtk+-3.0 pkg-config headers".to_string()
        } else {
            format!(
                "container RAM {:.0}/{:.0} MiB < {:.0}/{:.0} MiB native WebKit floor",
                mem.effective_avail_mib,
                mem.total_mib,
                FULL_NATIVE_GUI_MIN_AVAIL_MIB,
                FULL_NATIVE_GUI_MIN_TOTAL_MIB
            )
        };
        if manifest_has_optional_tauri_clutch(repo_root, manifest_rel) {
            return ManifestAdmissionPlan::HeadlessCargoNoDefaultFeatures { reason: why };
        }
        return ManifestAdmissionPlan::SandboxDeferredDirectRustfmtAndContractOnly {
            reason: format!("{why} and `tauri-native` optional clutch not yet wired"),
        };
    }

    if ram_sufficient {
        ManifestAdmissionPlan::FullNativeGuiShell
    } else {
        ManifestAdmissionPlan::SandboxDeferredDirectRustfmtAndContractOnly {
            reason: format!(
                "container RAM {:.0}/{:.0} MiB below native GUI threshold",
                mem.effective_avail_mib, mem.total_mib
            ),
        }
    }
}

fn parse_explicit_edition_literal(toml_raw: &str) -> Option<&'static str> {
    for line in toml_raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') || !trimmed.starts_with("edition") {
            continue;
        }
        if let Some((_, rhs)) = trimmed.split_once('=') {
            let val = rhs.split('#').next().unwrap_or(rhs).trim();
            if val == "\"2024\"" {
                return Some("2024");
            }
            if val == "\"2021\"" {
                return Some("2021");
            }
            if val == "\"2018\"" {
                return Some("2018");
            }
        }
    }
    None
}

/// Resolves the true Rust edition (`"2024"`, `"2021"`, or `"2018"`) for `manifest_rel`,
/// automatically following `edition.workspace = true` back to root `Cargo.toml` so direct
/// `rustfmt` never applies `2024` import sorting onto a `2021`-edition crate.
pub fn detect_manifest_rust_edition(repo_root: &Path, manifest_rel: &str) -> &'static str {
    if let Ok(raw) = fs::read_to_string(repo_root.join(manifest_rel))
        && let Some(explicit) = parse_explicit_edition_literal(&raw)
    {
        return explicit;
    }
    if let Ok(root_raw) = fs::read_to_string(repo_root.join("Cargo.toml"))
        && let Some(ws_ed) = parse_explicit_edition_literal(&root_raw)
    {
        return ws_ed;
    }
    "2024"
}

/// Collects all `.rs` source files belonging to `manifest_rel` in deterministic sorted order.
pub fn collect_manifest_rust_source_files(repo_root: &Path, manifest_rel: &str) -> Vec<PathBuf> {
    let manifest_path = repo_root.join(manifest_rel);
    let pkg_dir = manifest_path.parent().unwrap_or(repo_root);
    let mut files = Vec::new();
    let build_rs = pkg_dir.join("build.rs");
    if build_rs.is_file() {
        files.push(build_rs);
    }
    for sub in ["src", "tests", "examples", "benches"] {
        collect_rs_recursive(&pkg_dir.join(sub), &mut files);
    }
    files.sort();
    files
}

fn collect_rs_recursive(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_rs_recursive(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

/// Orders `manifests` deterministically (`craft-rig` -> core/research -> native GUI -> heavy Git last).
pub fn order_manifests_heavy_git_last(repo_root: &Path, manifests: &[String]) -> Vec<String> {
    let mut tier0 = Vec::new();
    let mut tier1 = Vec::new();
    let mut tier2 = Vec::new();
    let mut tier3_heavy_git = Vec::new();

    for m in manifests {
        if m == "craft-rig/Cargo.toml" {
            tier0.push(m.clone());
        } else if is_heavy_git_ui_manifest(repo_root, m) {
            tier3_heavy_git.push(m.clone());
        } else if is_gui_shell_manifest(m) {
            tier2.push(m.clone());
        } else {
            tier1.push(m.clone());
        }
    }

    let mut ordered = Vec::with_capacity(manifests.len());
    ordered.extend(tier0);
    ordered.extend(tier1);
    ordered.extend(tier2);
    ordered.extend(tier3_heavy_git);
    ordered
}

pub fn manifest_has_any_test_targets(repo_root: &Path, manifest_rel: &str) -> bool {
    let manifest_path = repo_root.join(manifest_rel);
    let dir = manifest_path.parent().unwrap_or(repo_root);
    let tests_dir = dir.join("tests");
    if dir_contains_rs_test(&tests_dir, true) {
        return true;
    }
    let src_dir = dir.join("src");
    dir_contains_rs_test(&src_dir, false)
}

fn dir_contains_rs_test(dir: &Path, any_rs_file_counts: bool) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if dir_contains_rs_test(&p, any_rs_file_counts) {
                return true;
            }
            continue;
        }
        if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            if any_rs_file_counts {
                return true;
            }
            if let Ok(raw) = fs::read_to_string(&p)
                && (raw.contains("#[test]")
                    || raw.contains("#[tokio::test]")
                    || raw.contains("#[gpui::test]"))
            {
                return true;
            }
        }
    }
    false
}

fn shared_clippy_lint_tail() -> [&'static str; 11] {
    [
        "--",
        "-D",
        "warnings",
        "-A",
        "clippy::needless_range_loop",
        "-A",
        "clippy::too_many_arguments",
        "-A",
        "clippy::type_complexity",
        "-A",
        "clippy::if_same_then_else",
    ]
}

pub fn build_clippy_invocations_for_manifest(
    repo_root: &Path,
    manifest_rel: &str,
) -> Vec<(String, Vec<String>)> {
    let lint_tail = shared_clippy_lint_tail();
    let has_lockfile = repo_root
        .join(manifest_rel)
        .parent()
        .is_some_and(|d| d.join("Cargo.lock").is_file())
        || repo_root.join("Cargo.lock").is_file();

    if !is_gui_shell_manifest(manifest_rel) {
        let mut args = vec!["clippy".to_string()];
        if has_lockfile {
            args.push("--locked".to_string());
        }
        args.extend([
            "--manifest-path".to_string(),
            manifest_rel.to_string(),
            "--all-targets".to_string(),
        ]);
        args.extend(lint_tail.iter().map(|s| (*s).to_string()));
        let mut invocations = vec![(format!("clippy-all-targets ({manifest_rel})"), args)];
        let no_default_pkgs =
            crate::friction_history_ring::discover_workspace_no_default_feature_packages(
                repo_root,
                manifest_rel,
            );
        if !no_default_pkgs.is_empty() {
            let mut nd_args = vec!["clippy".to_string()];
            if has_lockfile {
                nd_args.push("--locked".to_string());
            }
            nd_args.extend(["--manifest-path".to_string(), manifest_rel.to_string()]);
            for pkg in &no_default_pkgs {
                nd_args.extend(["-p".to_string(), pkg.clone()]);
            }
            nd_args.extend([
                "--lib".to_string(),
                "--bins".to_string(),
                "--no-default-features".to_string(),
                "--no-deps".to_string(),
            ]);
            nd_args.extend(lint_tail.iter().map(|s| (*s).to_string()));
            invocations.push((
                format!("clippy-no-default-features ({manifest_rel})"),
                nd_args,
            ));
        }
        return invocations;
    }

    let pkg_has_own_lock = repo_root
        .join(manifest_rel)
        .parent()
        .is_some_and(|d| d.join("Cargo.lock").is_file());

    let mut invocations = Vec::new();
    let use_no_default_os_audio = is_egui_native_ui_manifest(repo_root, manifest_rel)
        && manifest_has_optional_os_audio_clutch(repo_root, manifest_rel)
        && !host_has_native_alsa_dev();

    let mut shipping_args = vec!["clippy".to_string()];
    if pkg_has_own_lock {
        shipping_args.push("--locked".to_string());
    }
    shipping_args.extend(["--manifest-path".to_string(), manifest_rel.to_string()]);
    if use_no_default_os_audio {
        shipping_args.push("--no-default-features".to_string());
    }
    shipping_args.push("--no-deps".to_string());
    shipping_args.extend(lint_tail.iter().map(|s| (*s).to_string()));
    invocations.push((
        format!("clippy-shipping-lib-bins ({manifest_rel})"),
        shipping_args,
    ));

    if manifest_has_any_test_targets(repo_root, manifest_rel) {
        let mut test_args = vec!["clippy".to_string()];
        if pkg_has_own_lock {
            test_args.push("--locked".to_string());
        }
        test_args.extend(["--manifest-path".to_string(), manifest_rel.to_string()]);
        if use_no_default_os_audio {
            test_args.push("--no-default-features".to_string());
        }
        test_args.extend(["--no-deps".to_string(), "--tests".to_string()]);
        test_args.extend(lint_tail.iter().map(|s| (*s).to_string()));
        invocations.push((format!("clippy-unit-tests ({manifest_rel})"), test_args));
    }

    invocations
}

/// Builds the live headless `egui_kittest` or Tauri-shell unit-test execution command for admitted GUI shells.
pub fn build_native_gui_test_invocation_for_manifest(
    repo_root: &Path,
    manifest_rel: &str,
) -> Option<(String, Vec<String>)> {
    let is_egui = is_egui_native_ui_manifest(repo_root, manifest_rel);
    let is_tauri = is_tauri_shell_manifest(manifest_rel);
    if (!is_egui && !is_tauri) || !manifest_has_any_test_targets(repo_root, manifest_rel) {
        return None;
    }
    let pkg_has_own_lock = repo_root
        .join(manifest_rel)
        .parent()
        .is_some_and(|d| d.join("Cargo.lock").is_file());
    let mut args = vec!["test".to_string()];
    if pkg_has_own_lock {
        args.push("--locked".to_string());
    }
    args.extend(["--manifest-path".to_string(), manifest_rel.to_string()]);
    let disable_defaults = (is_egui
        && manifest_has_optional_os_audio_clutch(repo_root, manifest_rel)
        && !host_has_native_alsa_dev())
        || (is_tauri
            && manifest_has_optional_tauri_clutch(repo_root, manifest_rel)
            && !host_has_native_webkit2gtk_dev());
    if disable_defaults {
        args.push("--no-default-features".to_string());
    }
    args.extend(["--".to_string(), "--test-threads=1".to_string()]);
    let label_prefix = if is_tauri {
        "tauri-shell-unit-tests"
    } else {
        "egui-kittest-and-unit-tests"
    };
    Some((format!("{label_prefix} ({manifest_rel})"), args))
}

pub fn build_headless_clippy_invocations_for_manifest(
    repo_root: &Path,
    manifest_rel: &str,
) -> Vec<(String, Vec<String>)> {
    let lint_tail = shared_clippy_lint_tail();
    let mut invocations = Vec::new();

    let mut shipping_args = vec![
        "clippy".to_string(),
        "--locked".to_string(),
        "--manifest-path".to_string(),
        manifest_rel.to_string(),
        "--no-default-features".to_string(),
        "--no-deps".to_string(),
    ];
    shipping_args.extend(lint_tail.iter().map(|s| (*s).to_string()));
    invocations.push((
        format!("clippy-headless-clutch-lib-bins ({manifest_rel})"),
        shipping_args,
    ));

    if manifest_has_any_test_targets(repo_root, manifest_rel) {
        let mut test_args = vec![
            "clippy".to_string(),
            "--locked".to_string(),
            "--manifest-path".to_string(),
            manifest_rel.to_string(),
            "--no-default-features".to_string(),
            "--no-deps".to_string(),
            "--tests".to_string(),
        ];
        test_args.extend(lint_tail.iter().map(|s| (*s).to_string()));
        invocations.push((
            format!("clippy-headless-clutch-tests ({manifest_rel})"),
            test_args,
        ));
    }

    invocations
}

pub fn detect_orphan_zero_dep_package_lock(repo_root: &Path) -> Option<String> {
    let pkg_json_path = repo_root.join("package.json");
    let pkg_lock_path = repo_root.join("package-lock.json");
    if !pkg_json_path.exists() || !pkg_lock_path.exists() {
        return None;
    }
    let raw = fs::read_to_string(&pkg_json_path).ok()?;
    if package_json_has_zero_npm_deps(&raw) {
        return Some(
            "package-lock.json exists beside zero-dependency package.json (breaks Bun --frozen-lockfile)"
                .to_string(),
        );
    }
    None
}

pub fn package_json_has_zero_npm_deps(raw_pkg_json: &str) -> bool {
    for section in ["\"dependencies\"", "\"devDependencies\""] {
        if let Some(pos) = raw_pkg_json.find(section) {
            let tail = &raw_pkg_json[pos + section.len()..];
            if let Some(open_b) = tail.find('{')
                && let Some(close_b) = tail[open_b + 1..].find('}')
            {
                let inside = tail[open_b + 1..open_b + 1 + close_b].trim();
                if !inside.is_empty() {
                    return false;
                }
            }
        }
    }
    true
}

/// Returns `true` strictly when `shim_path` is a small custom shell script (`< 4 KiB`, `#!`)
/// referencing `/tmp/sysroot` (such as leftover `pkg-config` wrappers from older container runs).
pub fn is_stale_sysroot_pkgconfig_shim(shim_path: &Path) -> bool {
    let Ok(meta) = fs::metadata(shim_path) else {
        return false;
    };
    if !meta.is_file() || meta.len() > 4096 {
        return false;
    }
    let Ok(raw) = fs::read_to_string(shim_path) else {
        return false;
    };
    raw.starts_with("#!") && raw.contains("/tmp/sysroot")
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CachePurgeReport {
    pub removed_registry_cache: bool,
    pub removed_git_db: bool,
    pub shielded_git_db: bool,
    pub removed_gate_target: bool,
    pub removed_orphan_package_lock: bool,
    pub removed_tmp_sysroot: bool,
    pub removed_stale_pkgconfig_shim: bool,
}

fn resolve_cargo_home() -> Option<PathBuf> {
    if let Ok(ch) = env::var("CARGO_HOME")
        && !ch.trim().is_empty()
    {
        if ch.trim().starts_with("/tmp/") && Path::new("/var/tmp/rustup/cargo/bin").is_dir() {
            return Some(PathBuf::from("/var/tmp/rustup/cargo"));
        }
        return Some(PathBuf::from(ch));
    }
    if Path::new("/var/tmp/rustup/cargo/bin").is_dir() {
        return Some(PathBuf::from("/var/tmp/rustup/cargo"));
    }
    if Path::new("/tmp/rustup/cargo/bin").is_dir() {
        return Some(PathBuf::from("/tmp/rustup/cargo"));
    }
    env::var("HOME")
        .ok()
        .filter(|h| !h.trim().is_empty())
        .map(|h| PathBuf::from(h).join(".cargo"))
}

/// Purges only `$CARGO_HOME/registry/cache` `.crate` tarballs without wiping `gate_target`,
/// allowing `verify-green` to keep warm `.rmeta` artifacts across sequential manifests.
pub fn prune_registry_tarballs_only() -> bool {
    if let Some(cargo_home) = resolve_cargo_home() {
        let reg_cache = cargo_home.join("registry").join("cache");
        if reg_cache.exists() && fs::remove_dir_all(&reg_cache).is_ok() {
            return true;
        }
    }
    false
}

/// Safely reclaims `Shmem` / `tmpfs` space, including stale `/tmp/sysroot` and custom `pkg-config`
/// wrapper shims inside `< 6,144 MiB` containers.
pub fn prune_disposable_caches(
    repo_root: &Path,
    gate_target: &Path,
    purge_git_db: bool,
    fix_orphan_package_lock: bool,
) -> CachePurgeReport {
    let mut rep = CachePurgeReport::default();

    if gate_target.exists() && fs::remove_dir_all(gate_target).is_ok() {
        rep.removed_gate_target = true;
    }

    let mem_pre = read_linux_memory_and_cgroup_headroom();
    let _ = crate::command_hygiene_and_toolchain_diet::evacuate_tmp_rustup_onto_var_tmp(
        mem_pre.total_mib,
        Path::new(crate::command_hygiene_and_toolchain_diet::TMP_RAM_RUSTUP_ROOT),
        Path::new(crate::command_hygiene_and_toolchain_diet::DEFAULT_DISK_RUSTUP_ROOT),
    );
    if let Some(cargo_home) = resolve_cargo_home() {
        let _ = crate::command_hygiene_and_toolchain_diet::heal_torn_cargo_registry_src_dirs(
            &cargo_home,
        );
        let reg_cache = cargo_home.join("registry").join("cache");
        if reg_cache.exists() && fs::remove_dir_all(&reg_cache).is_ok() {
            rep.removed_registry_cache = true;
        }
        if purge_git_db {
            if crate::causal_bundle_and_repair_guards::should_shield_cargo_git_db(
                repo_root,
                &cargo_home,
                false,
            ) {
                rep.shielded_git_db = true;
            } else {
                let git_db = cargo_home.join("git").join("db");
                if git_db.exists() && fs::remove_dir_all(&git_db).is_ok() {
                    rep.removed_git_db = true;
                }
            }
        }
        let pkg_shim = cargo_home.join("bin").join("pkg-config");
        if is_stale_sysroot_pkgconfig_shim(&pkg_shim) && fs::remove_file(&pkg_shim).is_ok() {
            rep.removed_stale_pkgconfig_shim = true;
        }
    }

    let tmp_rustup_shim = Path::new("/tmp/rustup/cargo/bin/pkg-config");
    if is_stale_sysroot_pkgconfig_shim(tmp_rustup_shim) && fs::remove_file(tmp_rustup_shim).is_ok()
    {
        rep.removed_stale_pkgconfig_shim = true;
    }

    let mem = read_linux_memory_and_cgroup_headroom();
    if mem.total_mib < FULL_NATIVE_GUI_MIN_TOTAL_MIB {
        for sys_dir in ["/tmp/sysroot", "/tmp/debs"] {
            let p = Path::new(sys_dir);
            if p.exists() && fs::remove_dir_all(p).is_ok() {
                rep.removed_tmp_sysroot = true;
            }
        }
    }

    if fix_orphan_package_lock
        && detect_orphan_zero_dep_package_lock(repo_root).is_some()
        && fs::remove_file(repo_root.join("package-lock.json")).is_ok()
    {
        rep.removed_orphan_package_lock = true;
    }

    rep
}
