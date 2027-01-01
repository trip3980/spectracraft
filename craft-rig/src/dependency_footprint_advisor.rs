// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Law 16 — AI-Sandbox Dependency Footprint Admission Gate, Pure-Rust Workaround
//! Recommender, and `"OUTSIDE AI-CODING DEPARTMENT -> SEND TO CHAT R&D"` Momentum Shield (`<= 24 KiB`).
//!
//! Protects `400`-line room patrols, `<= 24,576 B` stateless Cassette bites, and `< 4 GiB` cloud
//! coding sandboxes from heavy, split-runtime, or uncalibrated dependency/parameter choices:
//! 1. **`WebViewSplitStack` (`tauri`, `tauri-build`, `wry`, `webkit2gtk`, `electron`, `cef`)**:
//!    Flags dual-runtime Rust + HTML/JS WebView IPC boundaries and non-hermetic OS C/C++ sysroot
//!    requirements (`webkit2gtk-4.1`, `WebView2`) that defeat headless pure-Rust widget verification
//!    and lure `< 4 GiB` sessions into wrapper maintenance traps.
//! 2. **`HeavyGitMonorepoGui` (`gpui`, `zed-industries/zed`)**:
//!    Flags unversioned Git-monorepo UI graphs demanding `6-12+ GiB` peak linker RSS (`SIGKILL` /
//!    `exit 137` on `4 GiB` hosts) that force high-RAM skip rules and blind AI coding agents.
//! 3. **`UnguardedNativeSysToolchain` (`ffmpeg-sys`, `opencv`, `qt`, `gtk4`, `torch-sys`, `llvm-sys`)**:
//!    Flags C/C++ `cmake`/`bindgen` `-sys` crates lacking an optional `--no-default-features`
//!    pure-Rust sandbox clutch.
//! 4. **`CompetingDualUiShells` & Lockfile Bloat**:
//!    Flags simultaneous competing UI shells (for example `apps/*` + `src-tauri/*`) or oversized
//!    `Cargo.lock` graphs (`> max_lockfile_packages`) that double patrol rooms and split doorknobs.
//! 5. **`UncalibratedParameterRnd` (`--propose "<topic>"`)**:
//!    Routes open-ended multi-parameter transfer-function exploration and heavy architectural
//!    questions out of the coding sandbox into `craft-rig/CHAT_RND_ESCALATION_BRIEF.md`, keeping
//!    coding-agent compute focused strictly on compilable, well-specified pure-Rust bites.

use std::fs;
use std::path::{Path, PathBuf};

pub const CHAT_RND_ESCALATION_BRIEF_REL: &str = "craft-rig/CHAT_RND_ESCALATION_BRIEF.md";
pub const DEFAULT_MAX_LOCKFILE_PACKAGES: usize = 850;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FootprintHazardClass {
    WebViewSplitStack,
    HeavyGitMonorepoGui,
    UnguardedNativeSysToolchain,
    CompetingDualUiShells,
    UncalibratedParameterRnd,
}

impl FootprintHazardClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WebViewSplitStack => "WEBVIEW_SPLIT_STACK_INCOMPATIBLE_WITH_AI_SANDBOX",
            Self::HeavyGitMonorepoGui => "HEAVY_GIT_MONOREPO_GUI_LINKER_OOM_TRAP",
            Self::UnguardedNativeSysToolchain => "UNGUARDED_NATIVE_SYS_HEADER_DEPENDENCY",
            Self::CompetingDualUiShells => "COMPETING_DUAL_UI_SHELLS_OR_LOCKFILE_BLOAT",
            Self::UncalibratedParameterRnd => "UNCALIBRATED_PARAMETER_FUNCTION_CHAT_RND_REQUIRED",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DepartmentRoutingVerdict {
    AiCodingAgentReady,
    OffloadToChatRndDepartment,
}

impl DepartmentRoutingVerdict {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AiCodingAgentReady => "AI_CODING_DEPARTMENT_READY",
            Self::OffloadToChatRndDepartment => "OUTSIDE_AI_CODING_DEPARTMENT_SEND_TO_CHAT_RND",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FootprintFinding {
    pub hazard_class: FootprintHazardClass,
    pub blocking: bool,
    pub source_location: String,
    pub detected_token: String,
    pub estimated_peak_rss_mib: usize,
    pub why_hostile_to_ai_coding: String,
    pub pure_rust_workarounds: Vec<String>,
    pub chat_rnd_parameter_questions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceFootprintReport {
    pub scanned_manifests: Vec<String>,
    pub gui_shell_manifests: Vec<String>,
    pub max_observed_lockfile_packages: usize,
    pub max_allowed_lockfile_packages: usize,
    pub verdict: DepartmentRoutingVerdict,
    pub findings: Vec<FootprintFinding>,
}

impl WorkspaceFootprintReport {
    pub fn blocking_hazard_count(&self) -> usize {
        self.findings.iter().filter(|f| f.blocking).count()
    }

    pub fn short_status_line(&self) -> String {
        if self.findings.is_empty() {
            format!(
                "CLEAN (verdict={}, manifests={}, shells={}, max_lock_pkgs={}/{})",
                self.verdict.as_str(),
                self.scanned_manifests.len(),
                self.gui_shell_manifests.len(),
                self.max_observed_lockfile_packages,
                self.max_allowed_lockfile_packages
            )
        } else {
            format!(
                "ALERT [{}] findings={} (blocking={}) -> run `craft-rig audit-footprint --write-brief` to offload R&D to Chat!",
                self.verdict.as_str(),
                self.findings.len(),
                self.blocking_hazard_count()
            )
        }
    }
}

fn collect_manifest_and_lock_files(
    root: &Path,
    dir: &Path,
    manifests_out: &mut Vec<PathBuf>,
    locks_out: &mut Vec<PathBuf>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut sorted: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    sorted.sort();
    for p in sorted {
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if matches!(
            name,
            ".git" | "target" | "node_modules" | ".aistudio" | ".runtime-telemetry" | "examples"
        ) {
            continue;
        }
        if p.strip_prefix(root).ok() == Some(Path::new("craft-rig")) {
            continue;
        }
        if p.is_dir() {
            collect_manifest_and_lock_files(root, &p, manifests_out, locks_out);
        } else if name == "Cargo.toml" || name == "package.json" {
            manifests_out.push(p);
        } else if name == "Cargo.lock" {
            locks_out.push(p);
        }
    }
}

pub(crate) fn build_webview_finding(location: &str, token: &str) -> FootprintFinding {
    FootprintFinding {
        hazard_class: FootprintHazardClass::WebViewSplitStack,
        blocking: true,
        source_location: location.to_string(),
        detected_token: token.to_string(),
        estimated_peak_rss_mib: 3_600,
        why_hostile_to_ai_coding: "Splits types across Rust JSON IPC strings, HTML/JS DOM assets, and non-hermetic OS WebView C/C++ packages (`webkit2gtk-4.1`, `gtk+-3.0`, Windows `WebView2`), defeating headless `< 4 GiB` container UI verification and funneling coding sessions into broken wrapper maintenance instead of domain code.".to_string(),
        pure_rust_workarounds: vec![
            "Consolidate desktop UI onto a single pure-Rust `crates.io` `egui` + `eframe` crate with `egui_kittest` headless click tests and an optional `os-audio-dialogs` (`--no-default-features`) sandbox clutch.".to_string(),
            "Expose embedded or mobile host surfaces through a zero-UI pure-Rust `staticlib`/`cdylib` C-ABI boundary (`--no-default-features`) rather than shipping a WebView wrapper shell.".to_string(),
        ],
        chat_rnd_parameter_questions: vec![
            "Which OS windowing, native dialog, or audio capabilities required by Windows, Linux, and macOS can map directly onto pure-Rust `eframe`/`rfd`/`cpal` behind an optional feature clutch (`<= 1.9 GiB` linker RSS)?".to_string(),
            "If an external mobile or DAW host needs engine access, what minimal C99 struct and buffer callback contract (`<= 80` spine lines, `#![forbid(unsafe_code)]` core) isolates host packaging completely outside this repository?".to_string(),
        ],
    }
}

pub(crate) fn build_heavy_git_gui_finding(location: &str, token: &str) -> FootprintFinding {
    FootprintFinding {
        hazard_class: FootprintHazardClass::HeavyGitMonorepoGui,
        blocking: true,
        source_location: location.to_string(),
        detected_token: token.to_string(),
        estimated_peak_rss_mib: 9_200,
        why_hostile_to_ai_coding: "Pulls a multi-hundred-crate unversioned Git monorepo demanding `6-12+ GiB` peak linker RSS (`SIGKILL` / `exit 137` inside `4 GiB` sandboxes), forcing high-RAM compile lockouts that blind coding agents and push sessions toward secondary WebView workarounds.".to_string(),
        pure_rust_workarounds: vec![
            "Use versioned `crates.io` `egui` + `eframe` (`~1.1-1.9 GiB` peak RSS under `CARGO_BUILD_JOBS=1`), enabling real compiler + `egui_kittest` widget verification inside `< 4 GiB` containers.".to_string(),
            "Keep all domain math, state ledgers, and render models inside UI-free core crates (`<= 24 KiB` cartridges) so UI panels remain thin stateless projections.".to_string(),
        ],
        chat_rnd_parameter_questions: vec![
            "How should custom 2-D/3-D vector primitives, theme tokens, and progressive-disclosure popovers be parameterized over pure `egui::Painter` meshes without pulling a multi-gigabyte Git monorepo?".to_string(),
            "What frame-time (`<= 4 ms`) and peak-RSS (`<= 2,000 MiB`) invariants must the UI cartridge satisfy under headless `egui_kittest` tests?".to_string(),
        ],
    }
}

pub(crate) fn build_unguarded_sys_finding(location: &str, token: &str) -> FootprintFinding {
    FootprintFinding {
        hazard_class: FootprintHazardClass::UnguardedNativeSysToolchain,
        blocking: true,
        source_location: location.to_string(),
        detected_token: token.to_string(),
        estimated_peak_rss_mib: 4_500,
        why_hostile_to_ai_coding: "Requires host C/C++ `cmake`, `clang`, or `pkg-config` native headers absent in ephemeral `< 4 GiB` cloud sandboxes, burning coding-agent cycles on build-script troubleshooting instead of verified Rust logic.".to_string(),
        pure_rust_workarounds: vec![
            "Prefer a pure safe Rust `crates.io` implementation (`#![forbid(unsafe_code)]`) with deterministic unit tests.".to_string(),
            "When an OS device dependency (such as ALSA or native file dialogs) is unavoidable, mark that dependency `optional = true` behind a default `os-audio-dialogs` feature so `--no-default-features` compiles 100% pure Rust inside bare containers.".to_string(),
        ],
        chat_rnd_parameter_questions: vec![
            "Can the required signal-processing, codec, or math kernel be formulated cleanly in pure safe Rust (`<= 24 KiB` leaf cartridges) with closed-form numerical bounds rather than wrapping a C/C++ `-sys` library?".to_string(),
        ],
    }
}

fn manifest_declares_dependency_key(manifest_raw: &str, crate_name: &str) -> bool {
    let needle = crate_name.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return false;
    }
    let mut in_dep_section = false;
    for line in manifest_raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') || trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('[') {
            let low = trimmed.to_ascii_lowercase();
            in_dep_section = low.contains("dependencies");
            continue;
        }
        if !in_dep_section {
            continue;
        }
        if let Some((lhs, rhs)) = trimmed.split_once('=') {
            let key = lhs.trim().trim_matches('"').to_ascii_lowercase();
            let rhs_low = rhs.to_ascii_lowercase();
            if key == needle
                || rhs_low.contains(&format!("package = \"{needle}\""))
                || (needle == "gpui" && rhs_low.contains("zed-industries/zed"))
            {
                return true;
            }
        }
    }
    false
}

pub(crate) fn scan_cargo_toml_for_hazards(
    rel_path: &str,
    raw: &str,
    forbidden_crates: &[String],
    findings: &mut Vec<FootprintFinding>,
    gui_shells: &mut Vec<String>,
) {
    let webview_crates = [
        "tauri",
        "tauri-build",
        "tauri-plugin-shell",
        "wry",
        "webkit2gtk",
        "webkit2gtk-sys",
        "cef",
    ];
    let heavy_git_gui_crates = ["gpui", "gpui_platform"];
    let heavy_unguarded_sys = [
        "ffmpeg-sys",
        "ffmpeg-next",
        "opencv",
        "torch-sys",
        "tch",
        "llvm-sys",
        "qt_widgets",
        "gtk4",
    ];

    let mut is_gui_shell = false;
    for tok in ["eframe", "egui", "gpui", "tauri", "wry", "iced", "slint"] {
        if manifest_declares_dependency_key(raw, tok) && !rel_path.eq("Cargo.toml") {
            is_gui_shell = true;
        }
    }
    if rel_path.starts_with("src-tauri/") || rel_path.starts_with("apps/") {
        is_gui_shell = true;
    }
    if is_gui_shell && !gui_shells.contains(&rel_path.to_string()) {
        gui_shells.push(rel_path.to_string());
    }

    for w in webview_crates {
        if manifest_declares_dependency_key(raw, w) {
            findings.push(build_webview_finding(rel_path, w));
        }
    }
    for g in heavy_git_gui_crates {
        if manifest_declares_dependency_key(raw, g) {
            findings.push(build_heavy_git_gui_finding(rel_path, g));
        }
    }
    let has_optional_clutch = raw.contains("optional = true")
        && (raw.contains("os-audio-dialogs") || raw.contains("[features]"));
    for s in heavy_unguarded_sys {
        if manifest_declares_dependency_key(raw, s) && !has_optional_clutch {
            findings.push(build_unguarded_sys_finding(rel_path, s));
        }
    }

    for custom_forbidden in forbidden_crates {
        let cf = custom_forbidden.trim().to_ascii_lowercase();
        if cf.is_empty() {
            continue;
        }
        let already_recorded = findings
            .iter()
            .any(|f| f.source_location == rel_path && f.detected_token.eq_ignore_ascii_case(&cf));
        if !already_recorded && manifest_declares_dependency_key(raw, &cf) {
            if cf.contains("tauri") || cf.contains("wry") || cf.contains("webkit") {
                findings.push(build_webview_finding(rel_path, &cf));
            } else if cf.contains("gpui") || cf.contains("zed") {
                findings.push(build_heavy_git_gui_finding(rel_path, &cf));
            } else {
                findings.push(build_unguarded_sys_finding(rel_path, &cf));
            }
        }
    }
}

/// Audits all active manifests and lockfiles in `repo_root` against Law 16 AI-sandbox footprint limits.
pub fn audit_workspace_dependency_footprint(
    repo_root: &Path,
    forbidden_crates: &[String],
    max_lockfile_packages: usize,
) -> WorkspaceFootprintReport {
    let cap_pkgs = if max_lockfile_packages == 0 {
        DEFAULT_MAX_LOCKFILE_PACKAGES
    } else {
        max_lockfile_packages
    };
    let mut manifest_paths = Vec::new();
    let mut lock_paths = Vec::new();
    collect_manifest_and_lock_files(repo_root, repo_root, &mut manifest_paths, &mut lock_paths);

    let mut scanned_manifests = Vec::new();
    let mut gui_shell_manifests = Vec::new();
    let mut findings = Vec::new();

    for mp in manifest_paths {
        let rel = mp
            .strip_prefix(repo_root)
            .unwrap_or(&mp)
            .to_string_lossy()
            .replace('\\', "/");
        let Ok(raw) = fs::read_to_string(&mp) else {
            continue;
        };
        scanned_manifests.push(rel.clone());
        if rel.ends_with("Cargo.toml") {
            scan_cargo_toml_for_hazards(
                &rel,
                &raw,
                forbidden_crates,
                &mut findings,
                &mut gui_shell_manifests,
            );
        } else if rel.ends_with("package.json") {
            let low = raw.to_ascii_lowercase();
            for js_heavy in ["\"@tauri-apps/cli\"", "\"@tauri-apps/api\"", "\"electron\""] {
                if low.contains(js_heavy) {
                    findings.push(build_webview_finding(&rel, js_heavy.trim_matches('"')));
                }
            }
        }
    }

    if gui_shell_manifests.len() >= 2 {
        findings.push(FootprintFinding {
            hazard_class: FootprintHazardClass::CompetingDualUiShells,
            blocking: true,
            source_location: gui_shell_manifests.join(" + "),
            detected_token: format!("{} competing UI shell manifests", gui_shell_manifests.len()),
            estimated_peak_rss_mib: 4_200,
            why_hostile_to_ai_coding: "Maintaining two UI shells simultaneously doubles `400`-line patrol rooms, fragments enforced UI doorknobs, and causes `< 4 GiB` coding sessions to drift into whichever shell compiles cheaper rather than advancing one unified native workstation.".to_string(),
            pure_rust_workarounds: vec![
                "Retire secondary wrapper shells completely and consolidate all desktop platforms (Windows, Linux, macOS) onto a single `egui` + `eframe` native crate.".to_string(),
            ],
            chat_rnd_parameter_questions: vec![
                "Which platform feature gaps originally motivated adding a second UI shell, and how can those platform adapters plug directly into the sole native `egui` workstation crate?".to_string(),
            ],
        });
    }

    let mut max_observed_pkgs = 0_usize;
    for lp in lock_paths {
        let rel = lp
            .strip_prefix(repo_root)
            .unwrap_or(&lp)
            .to_string_lossy()
            .replace('\\', "/");
        if let Ok(raw) = fs::read_to_string(&lp) {
            let count = raw.matches("[[package]]").count();
            if count > max_observed_pkgs {
                max_observed_pkgs = count;
            }
            if count > cap_pkgs {
                findings.push(FootprintFinding {
                    hazard_class: FootprintHazardClass::CompetingDualUiShells,
                    blocking: false,
                    source_location: rel,
                    detected_token: format!("{count} lockfile packages (> {cap_pkgs} budget)"),
                    estimated_peak_rss_mib: 3_500,
                    why_hostile_to_ai_coding: "Bloated transitive dependency graphs inflate cold-cache compile times past `210s` gate slices and exhaust `< 4 GiB` container memory.".to_string(),
                    pure_rust_workarounds: vec![
                        "Trim default features (`default-features = false`) on large transitive dependencies and replace multi-hundred-crate wrappers with focused pure-Rust leaf crates.".to_string(),
                    ],
                    chat_rnd_parameter_questions: vec![
                        "Which top transitive dependency subtrees in `Cargo.lock` can be replaced by a self-contained `<= 24 KiB` pure-Rust module?".to_string(),
                    ],
                });
            }
        }
    }

    let verdict = if findings.is_empty() {
        DepartmentRoutingVerdict::AiCodingAgentReady
    } else {
        DepartmentRoutingVerdict::OffloadToChatRndDepartment
    };

    WorkspaceFootprintReport {
        scanned_manifests,
        gui_shell_manifests,
        max_observed_lockfile_packages: max_observed_pkgs,
        max_allowed_lockfile_packages: cap_pkgs,
        verdict,
        findings,
    }
}

pub use crate::cli_v16_footprint::{
    audit_prompt_operations_for_hostile_additions, evaluate_proposed_choice_or_rnd,
};
