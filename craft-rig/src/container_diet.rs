#![forbid(unsafe_code)]
//! Cloud-Sandbox & Low-RAM Container Diet Utilities (`v0.5`).
//!
//! Solves five real-world container bottlenecks in pure `std` Rust:
//! 1. Reads both `/proc/meminfo` (`MemAvailable`, `Shmem`) and Linux `cgroup v2`/`v1` caps
//!    (`memory.max - memory.current`) so OOM headroom reflects real container enforcement.
//! 2. Orders `required_compile_manifests` so `craft-rig` runs first and heavy Git-monorepo GUI
//!    manifests (`apps/vectracraft-gpui`, pulling Zed's `1.1 GiB` repo) run **last**.
//! 3. Selects Clippy target invocations that avoid `--all-targets` double library compilation
//!    on heavy GUI shells (`--no-deps` default `lib+bins`, plus a separate `--no-deps --tests`
//!    pass strictly when `#[test]` targets exist in that GUI package).
//! 4. Purges disposable `$CARGO_HOME/registry/cache` `.crate` tarballs after extraction, and
//!    purges `$CARGO_HOME/git/db` strictly **after** heavy Git manifests complete (avoiding
//!    mid-run `1.1 GiB` re-downloads).
//! 5. Detects and optionally removes orphan `package-lock.json` files beside zero-dependency
//!    `package.json` manifests that break `bun install --frozen-lockfile`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContainerMemoryTelemetry {
    pub total_mib: f64,
    pub proc_avail_mib: f64,
    pub shmem_mib: f64,
    pub cgroup_headroom_mib: Option<f64>,
    pub effective_avail_mib: f64,
}

/// Pure parser computing remaining `cgroup` RAM headroom (`max - current`) in MiB.
/// Ignores unbounded `"max"` or huge sentinel limits (`>= 1 TiB`).
pub fn parse_cgroup_headroom_mib(max_raw: Option<&str>, current_raw: Option<&str>) -> Option<f64> {
    let max_s = max_raw?.trim();
    if max_s.is_empty() || max_s == "max" {
        return None;
    }
    let max_bytes = max_s.parse::<u128>().ok()?;
    // Ignore host-unlimited sentinel values (>= 1 TiB)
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

/// Returns `true` for standalone desktop/mobile UI wrapper manifests (`apps/*`, `src-tauri/*`).
pub fn is_gui_shell_manifest(manifest_rel: &str) -> bool {
    manifest_rel.starts_with("apps/")
        || manifest_rel.starts_with("src-tauri/")
        || manifest_rel.contains("gpui")
        || manifest_rel.contains("tauri")
}

/// Orders `manifests` deterministically so:
/// - Tier 0: `craft-rig/Cargo.toml` runs first (fast `<3s` self-check).
/// - Tier 1: Non-GUI core/research workspaces (`Cargo.toml`, `research/...`) run second.
/// - Tier 2: Non-Zed GUI wrappers (`src-tauri/Cargo.toml`) run third.
/// - Tier 3: Heavy Git-monorepo GUI manifests (`apps/vectracraft-gpui/Cargo.toml`) run **last**
///   so Zed's `1.1 GiB` `~/.cargo/git/db` never crowds `Shmem` during Tiers 0–2 and can be
///   safely purged right after Tier 3 completes without triggering a re-download.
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

/// Scans `manifest_dir/src` and `manifest_dir/tests` to check whether a package actually
/// declares any `#[test]` functions or integration test files.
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

/// Builds 1 or 2 `cargo clippy` argument lists for `manifest_rel`:
/// - Core / research workspaces (`!is_gui_shell_manifest`): single `--all-targets` pass.
/// - GUI shell wrappers (`apps/vectracraft-gpui`, `src-tauri`):
///   - Always passes `--no-deps` (local `path` crates `vc-*` are already linted by root `Cargo.toml`,
///     and external crates already carry `--cap-lints allow`).
///   - Pass 1 runs default shipping targets (omitting `--all-targets`, so Cargo checks all `lib` and
///     `bin` targets once without compiling a duplicate `--test` library harness or failing on
///     bin-only/lib-only layouts).
///   - Pass 2 (`--no-deps --tests`) is appended **only** if `manifest_has_any_test_targets` is `true`,
///     reusing the same `CARGO_TARGET_DIR` `.rmeta` dependencies after Pass 1's `rustc` process exits.
pub fn build_clippy_invocations_for_manifest(
    repo_root: &Path,
    manifest_rel: &str,
) -> Vec<(String, Vec<String>)> {
    let lint_tail = [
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
    ];

    if !is_gui_shell_manifest(manifest_rel) {
        let mut args = vec![
            "clippy".to_string(),
            "--locked".to_string(),
            "--manifest-path".to_string(),
            manifest_rel.to_string(),
            "--all-targets".to_string(),
        ];
        args.extend(lint_tail.iter().map(|s| (*s).to_string()));
        return vec![(format!("clippy-all-targets ({manifest_rel})"), args)];
    }

    let mut invocations = Vec::new();
    let mut shipping_args = vec![
        "clippy".to_string(),
        "--locked".to_string(),
        "--manifest-path".to_string(),
        manifest_rel.to_string(),
        "--no-deps".to_string(),
    ];
    shipping_args.extend(lint_tail.iter().map(|s| (*s).to_string()));
    invocations.push((
        format!("clippy-shipping-lib-bins ({manifest_rel})"),
        shipping_args,
    ));

    if manifest_has_any_test_targets(repo_root, manifest_rel) {
        let mut test_args = vec![
            "clippy".to_string(),
            "--locked".to_string(),
            "--manifest-path".to_string(),
            manifest_rel.to_string(),
            "--no-deps".to_string(),
            "--tests".to_string(),
        ];
        test_args.extend(lint_tail.iter().map(|s| (*s).to_string()));
        invocations.push((format!("clippy-unit-tests ({manifest_rel})"), test_args));
    }

    invocations
}

/// Checks whether root `package.json` has zero `dependencies`/`devDependencies` while an orphan
/// `package-lock.json` sits on disk (which causes `bun install --frozen-lockfile` to fail).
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

/// Pure JSON check verifying neither `"dependencies"` nor `"devDependencies"` declares packages.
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CachePurgeReport {
    pub removed_registry_cache: bool,
    pub removed_git_db: bool,
    pub removed_gate_target: bool,
    pub removed_orphan_package_lock: bool,
}

fn resolve_cargo_home() -> Option<PathBuf> {
    if let Ok(ch) = env::var("CARGO_HOME")
        && !ch.trim().is_empty()
    {
        return Some(PathBuf::from(ch));
    }
    env::var("HOME")
        .ok()
        .filter(|h| !h.trim().is_empty())
        .map(|h| PathBuf::from(h).join(".cargo"))
}

/// Safely reclaims `Shmem` / `tmpfs` space without touching `.cargo/bin`, `.cargo/config.toml`,
/// credentials, `registry/index`, or `git/checkouts`.
/// Only purges `$CARGO_HOME/git/db` when `purge_git_db == true` (after heavy Git manifests finish!).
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

    if let Some(cargo_home) = resolve_cargo_home() {
        let reg_cache = cargo_home.join("registry").join("cache");
        if reg_cache.exists() && fs::remove_dir_all(&reg_cache).is_ok() {
            rep.removed_registry_cache = true;
        }
        if purge_git_db {
            let git_db = cargo_home.join("git").join("db");
            if git_db.exists() && fs::remove_dir_all(&git_db).is_ok() {
                rep.removed_git_db = true;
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
