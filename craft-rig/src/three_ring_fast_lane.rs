// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Law 26: Three-Ring Classifier (`three-ring`), Multi-Crate Ring-1 `.rlib`
//! Fast-Lane Smoke-Alarm Linker, UI-Leak Guard, and Stranded Pure-Kernel Peel-on-Repair Triage.

use crate::adversarial_smoke_and_odometer::{
    SmokeAlarmMutationReport, resolve_crate_name_for_path,
};
use crate::container_diet::augmented_path_with_cargo_bin;
use crate::deep_logic_audit_ledger::is_production_audit_module;
use crate::lexer_and_tidy::scan_rust_source_balanced;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrateDependencyRing {
    Ring1ZeroExternalDeps,
    Ring2HeadlessAdapters,
    Ring3NativeUiShell,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrateManifestNode {
    pub pkg_name: String,
    pub rel_dir: String,
    pub edition: String,
    pub has_std: bool,
    pub deps: Vec<String>,
    pub ring: CrateDependencyRing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellFunctionBucket {
    ShellNativePaintOrThinWire,
    WiringPinnedInPlace,
    StrandedPureKernel,
    CoupledStateOrIoGlue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrandedPureKernelEntry {
    pub rel_path: String,
    pub fn_name: String,
    pub line_count: usize,
    pub tested: bool,
    pub wiring_pinned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreeRingWorkspaceReport {
    pub crates: Vec<CrateManifestNode>,
    pub ui_leaks: Vec<String>,
    pub thin_wires: usize,
    pub pinned_fns: usize,
    pub stranded_kernels: Vec<StrandedPureKernelEntry>,
}

const UI_SHELL_TOKENS: [&str; 12] = [
    "egui::",
    "eframe::",
    "request_repaint",
    "ui.horizontal",
    "ui.vertical",
    "ui.label",
    "ui.button",
    "ui.painter",
    "&mut egui::Ui",
    "egui::Context",
    "rfd::",
    "cpal::",
];

const IO_OR_SPAWN_TOKENS: [&str; 7] = [
    "std::fs::",
    "fs::read",
    "fs::write",
    "File::create",
    "File::open",
    "thread::spawn",
    "Command::new",
];

fn parse_single_manifest(repo_root: &Path, rel_dir: &str) -> Option<CrateManifestNode> {
    let raw = fs::read_to_string(repo_root.join(rel_dir).join("Cargo.toml")).ok()?;
    let mut pkg = resolve_crate_name_for_path(rel_dir);
    let mut ed = "2021".to_string();
    let mut has_std = false;
    let mut in_deps = false;
    let mut ws_only = false;
    let mut has_pkg = false;
    let mut deps = Vec::new();

    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if t.starts_with('[') {
            if t == "[package]" {
                has_pkg = true;
            }
            if t == "[workspace]" {
                ws_only = true;
            }
            in_deps = t == "[dependencies]" || t.starts_with("[dependencies.");
            continue;
        }
        if t.starts_with("std") && t.contains('=') {
            has_std = true;
        }
        if !in_deps {
            if let Some(r) = t.strip_prefix("name")
                && let Some(q1) = r.find('"')
                && let Some(q2) = r[q1 + 1..].find('"')
            {
                pkg = r[q1 + 1..q1 + 1 + q2].to_string();
            } else if let Some(r) = t.strip_prefix("edition")
                && !r.contains("workspace")
                && let Some(q1) = r.find('"')
                && let Some(q2) = r[q1 + 1..].find('"')
            {
                ed = r[q1 + 1..q1 + 1 + q2].to_string();
            }
        } else if let Some((lhs, _)) = t.split_once('=') {
            let dep_key = lhs.trim().trim_end_matches(".workspace").trim();
            if !dep_key.is_empty() && !deps.iter().any(|d| d == dep_key) {
                deps.push(dep_key.to_string());
            }
        }
    }
    if ws_only && !has_pkg {
        return None;
    }
    Some(CrateManifestNode {
        pkg_name: pkg,
        rel_dir: rel_dir.to_string(),
        edition: ed,
        has_std,
        deps,
        ring: CrateDependencyRing::Ring2HeadlessAdapters,
    })
}

/// Classifies all non-`craft-rig` `Cargo.toml` manifests into Rings 1..3.
pub fn discover_three_ring_manifests(repo_root: &Path) -> (Vec<CrateManifestNode>, Vec<String>) {
    let mut cdirs = BTreeSet::new();
    for group in ["crates", "apps", "research"] {
        if let Ok(entries) = fs::read_dir(repo_root.join(group)) {
            for e in entries.flatten() {
                if e.path().join("Cargo.toml").is_file()
                    && let Some(name) = e.file_name().to_str()
                {
                    cdirs.insert(format!("{group}/{name}"));
                }
            }
        }
    }
    if let Ok(entries) = fs::read_dir(repo_root) {
        for e in entries.flatten() {
            let p = e.path();
            if let Some(name) = e.file_name().to_str()
                && name != "craft-rig"
                && name != "target"
                && !name.starts_with('.')
                && p.is_dir()
                && p.join("Cargo.toml").is_file()
            {
                cdirs.insert(name.to_string());
            }
        }
    }

    let mut nodes: Vec<CrateManifestNode> = cdirs
        .into_iter()
        .filter_map(|d| parse_single_manifest(repo_root, &d))
        .collect();

    let mut r1_set = BTreeSet::new();
    loop {
        let mut added = false;
        for n in &nodes {
            if !r1_set.contains(&n.pkg_name) && n.deps.iter().all(|d| r1_set.contains(d)) {
                r1_set.insert(n.pkg_name.clone());
                added = true;
            }
        }
        if !added {
            break;
        }
    }

    let mut ui_leaks = Vec::new();
    for n in &mut nodes {
        let links_ui = n.deps.iter().any(|d| {
            d == "egui" || d == "eframe" || d.starts_with("craft-ui") || d == "craft-window"
        });
        if r1_set.contains(&n.pkg_name) {
            n.ring = CrateDependencyRing::Ring1ZeroExternalDeps;
        } else if links_ui || n.rel_dir.starts_with("apps/") {
            n.ring = CrateDependencyRing::Ring3NativeUiShell;
            if !n.rel_dir.starts_with("apps/") && links_ui {
                ui_leaks.push(format!(
                    "`{}` links UI dependency ({}) outside `apps/*` shell!",
                    n.rel_dir,
                    n.deps.join(", ")
                ));
            }
        } else {
            n.ring = CrateDependencyRing::Ring2HeadlessAdapters;
        }
    }
    (nodes, ui_leaks)
}

fn load_wiring_pins(repo_root: &Path) -> Vec<String> {
    let Ok(raw) = fs::read_to_string(repo_root.join("scripts/verify-ui-wiring.mjs")) else {
        return Vec::new();
    };
    let mut pins = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if let Some(q1) = t.find('\'')
            && let Some(q2) = t[q1 + 1..].find('\'')
        {
            let tok = &t[q1 + 1..q1 + 1 + q2];
            if (tok.ends_with('(') || tok.starts_with("CMD_") || tok.contains("::"))
                && tok.len() >= 6
            {
                pins.push(tok.to_string());
            }
        }
    }
    pins
}

pub fn classify_function_for_three_ring_triage(
    body: &str,
    line_count: usize,
    wiring_pins: &[String],
) -> ShellFunctionBucket {
    if UI_SHELL_TOKENS.iter().any(|tok| body.contains(tok)) || line_count <= 10 {
        return ShellFunctionBucket::ShellNativePaintOrThinWire;
    }
    if wiring_pins.iter().any(|pin| body.contains(pin.as_str())) {
        return ShellFunctionBucket::WiringPinnedInPlace;
    }
    let has_self = body.contains("&self") || body.contains("&mut self");
    let has_io = IO_OR_SPAWN_TOKENS.iter().any(|tok| body.contains(tok));
    if !has_self && !has_io && line_count >= 14 {
        return ShellFunctionBucket::StrandedPureKernel;
    }
    ShellFunctionBucket::CoupledStateOrIoGlue
}

fn extract_fn_bodies(src: &str) -> Vec<(String, usize, String)> {
    let prod = src.split("#[cfg(test)]").next().unwrap_or(src);
    let lines: Vec<&str> = prod.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim_start();
        if !t.starts_with("//")
            && let Some(fn_pos) = t.find("fn ")
            && (fn_pos == 0 || t.as_bytes()[fn_pos - 1].is_ascii_whitespace())
        {
            let after = &t[fn_pos + 3..];
            let fn_name: String = after
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !fn_name.is_empty() {
                let (mut depth, mut opened, mut j) = (0_i32, false, i);
                while j < lines.len() {
                    let code_ln = lines[j].split("//").next().unwrap_or("");
                    for ch in code_ln.chars() {
                        if ch == '{' {
                            depth += 1;
                            opened = true;
                        } else if ch == '}' {
                            depth -= 1;
                        }
                    }
                    if opened && depth <= 0 {
                        break;
                    }
                    if !opened && code_ln.contains(';') {
                        break;
                    }
                    j += 1;
                }
                if opened {
                    let end_j = j.min(lines.len().saturating_sub(1));
                    let slice = lines[i..=end_j].join("\n");
                    out.push((fn_name, end_j - i + 1, slice));
                    i = end_j + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

pub fn analyze_three_ring_workspace(
    repo_root: &Path,
    raw_files: &BTreeMap<String, String>,
) -> ThreeRingWorkspaceReport {
    let (crates, ui_leaks) = discover_three_ring_manifests(repo_root);
    let pins = load_wiring_pins(repo_root);
    let mut all_test_idents = BTreeSet::new();
    for (rel, src) in raw_files {
        if rel.starts_with("craft-rig/") {
            continue;
        }
        let sc = scan_rust_source_balanced(src);
        if !is_production_audit_module(rel) {
            all_test_idents.extend(sc.prod_identifiers);
        }
        all_test_idents.extend(sc.test_identifiers);
    }

    let ring1_dirs: BTreeSet<&str> = crates
        .iter()
        .filter(|c| c.ring == CrateDependencyRing::Ring1ZeroExternalDeps)
        .map(|c| c.rel_dir.as_str())
        .collect();

    let mut thin_wires = 0_usize;
    let mut pinned_fns = 0_usize;
    let mut stranded = Vec::new();

    for (rel, src) in raw_files {
        if rel.starts_with("craft-rig/") || !is_production_audit_module(rel) {
            continue;
        }
        if ring1_dirs.iter().any(|d| rel.starts_with(&format!("{d}/"))) {
            continue;
        }
        let apply_pins = if rel.starts_with("apps/") {
            pins.as_slice()
        } else {
            &[]
        };
        for (fn_name, lcnt, body) in extract_fn_bodies(src) {
            match classify_function_for_three_ring_triage(&body, lcnt, apply_pins) {
                ShellFunctionBucket::ShellNativePaintOrThinWire => thin_wires += 1,
                ShellFunctionBucket::WiringPinnedInPlace => {
                    pinned_fns += 1;
                    stranded.push(StrandedPureKernelEntry {
                        rel_path: rel.clone(),
                        fn_name: fn_name.clone(),
                        line_count: lcnt,
                        tested: all_test_idents.contains(&fn_name),
                        wiring_pinned: true,
                    });
                }
                ShellFunctionBucket::StrandedPureKernel => {
                    stranded.push(StrandedPureKernelEntry {
                        rel_path: rel.clone(),
                        fn_name: fn_name.clone(),
                        line_count: lcnt,
                        tested: all_test_idents.contains(&fn_name),
                        wiring_pinned: false,
                    });
                }
                ShellFunctionBucket::CoupledStateOrIoGlue => {}
            }
        }
    }

    stranded.sort_by(|a, b| {
        a.tested
            .cmp(&b.tested)
            .then_with(|| a.wiring_pinned.cmp(&b.wiring_pinned))
            .then_with(|| {
                b.rel_path
                    .starts_with("apps/")
                    .cmp(&a.rel_path.starts_with("apps/"))
            })
            .then_with(|| b.line_count.cmp(&a.line_count))
    });

    ThreeRingWorkspaceReport {
        crates,
        ui_leaks,
        thin_wires,
        pinned_fns,
        stranded_kernels: stranded,
    }
}

pub fn render_three_ring_report(rep: &ThreeRingWorkspaceReport, top_n: usize) -> String {
    let r1: Vec<&str> = rep
        .crates
        .iter()
        .filter(|c| c.ring == CrateDependencyRing::Ring1ZeroExternalDeps)
        .map(|c| c.pkg_name.as_str())
        .collect();
    let r2: Vec<&str> = rep
        .crates
        .iter()
        .filter(|c| c.ring == CrateDependencyRing::Ring2HeadlessAdapters)
        .map(|c| c.pkg_name.as_str())
        .collect();
    let r3: Vec<&str> = rep
        .crates
        .iter()
        .filter(|c| c.ring == CrateDependencyRing::Ring3NativeUiShell)
        .map(|c| c.pkg_name.as_str())
        .collect();
    let dark_peelable = rep
        .stranded_kernels
        .iter()
        .filter(|k| !k.tested && !k.wiring_pinned)
        .count();

    let mut out = format!(
        "=== CRAFT-RIG LAW-26 THREE-RING TOPOLOGY & STRANDED-KERNEL TRIAGE ===\nRING 1 FAST-LANE ({:>2} crates, `.rlib` `salt-mine`): {}\nRING 2 HEADLESS  ({:>2} `craft-libs`/DSP crates, UI-leak violations={}): {}\nRING 3 UI SHELL  ({:>2} `egui` shell): {}\nSHELL TRIAGE     : {} thin `<=10L` wires skipped | {} wiring bridges pinned | {} dark Stranded Pure Kernels\n",
        r1.len(),
        r1.join(", "),
        r2.len(),
        rep.ui_leaks.len(),
        r2.join(", "),
        r3.len(),
        r3.join(", "),
        rep.thin_wires,
        rep.pinned_fns,
        dark_peelable
    );
    for v in &rep.ui_leaks {
        out.push_str(&format!("  [UI-LEAK VIOLATION] {v}\n"));
    }
    for k in rep
        .stranded_kernels
        .iter()
        .filter(|k| !k.tested)
        .take(top_n.clamp(1, 30))
    {
        let tag = if k.wiring_pinned {
            "REPAIR_IN_PLACE_PINNED"
        } else {
            "PEEL_ON_REPAIR_VIA_PUB_USE"
        };
        out.push_str(&format!(
            "  - [{tag}] `{}` :: `{}` ({} lines, 0 UI, 0 tests)\n",
            k.rel_path, k.fn_name, k.line_count
        ));
    }
    out
}

fn copy_dir_filtered(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
        let name = entry.file_name();
        let Some(s) = name.to_str() else {
            continue;
        };
        if s == "target" || s.starts_with('.') {
            continue;
        }
        let sp = entry.path();
        let dp = dst.join(&name);
        if sp.is_dir() {
            copy_dir_filtered(&sp, &dp)?;
        } else if sp.is_file() {
            fs::copy(&sp, &dp).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn link_ro_assets(repo_root: &Path, scratch_root: &Path) {
    for folder in ["assets", "docs", "include"] {
        let src = repo_root.join(folder);
        let dst = scratch_root.join(folder);
        if src.exists() && !dst.exists() {
            #[cfg(unix)]
            {
                let _ = std::os::unix::fs::symlink(&src, &dst);
            }
            #[cfg(not(unix))]
            {
                let _ = copy_dir_filtered(&src, &dst);
            }
        }
    }
}

fn topo_r1(
    pkg: &str,
    by_name: &BTreeMap<String, CrateManifestNode>,
    visited: &mut BTreeSet<String>,
    order: &mut Vec<CrateManifestNode>,
) {
    if !visited.insert(pkg.to_string()) {
        return;
    }
    if let Some(node) = by_name.get(pkg) {
        for dep in &node.deps {
            topo_r1(dep, by_name, visited, order);
        }
        order.push(node.clone());
    }
}

fn compile_ring1_node(
    crate_dir: &Path,
    node: &CrateManifestNode,
    deps_dir: &Path,
    is_test_bin: bool,
    out_path: &Path,
) -> Result<bool, String> {
    let entry = if crate_dir.join("src/lib.rs").is_file() {
        crate_dir.join("src/lib.rs")
    } else if is_test_bin && crate_dir.join("src/main.rs").is_file() {
        crate_dir.join("src/main.rs")
    } else {
        return Err(format!("missing src/lib.rs in `{}`", node.rel_dir));
    };
    let snake = node.pkg_name.replace('-', "_");
    let mut cmd = Command::new("rustc");
    if is_test_bin {
        cmd.arg("--test");
    } else {
        cmd.args(["--crate-type", "rlib"]);
    }
    cmd.args([
        "--crate-name",
        &snake,
        "--edition",
        &node.edition,
        "-C",
        "debuginfo=0",
        "-A",
        "warnings",
        "-L",
    ])
    .arg(format!("dependency={}", deps_dir.display()));
    if node.has_std {
        cmd.args(["--cfg", "feature=\"std\""]);
    }
    for dep in &node.deps {
        let dep_snake = dep.replace('-', "_");
        let rlib = deps_dir.join(format!("lib{dep_snake}.rlib"));
        cmd.arg("--extern")
            .arg(format!("{dep_snake}={}", rlib.display()));
    }
    cmd.arg(&entry)
        .arg("-o")
        .arg(out_path)
        .env("CARGO_PKG_NAME", &node.pkg_name)
        .env("CARGO_PKG_VERSION", "1.0.0")
        .env("CARGO_MANIFEST_DIR", crate_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(p) = augmented_path_with_cargo_bin() {
        cmd.env("PATH", p);
    }
    Ok(cmd.status().map_err(|e| e.to_string())?.success())
}

/// Runs `/tmp` `.rlib` smoke-alarm mutation checks on any Ring-1 crate or chain.
pub fn run_ring1_chain_smoke_alarm(
    repo_root: &Path,
    crate_dir_rel: &str,
    max_samples: usize,
) -> Result<SmokeAlarmMutationReport, String> {
    if !repo_root.join(crate_dir_rel).join("Cargo.toml").is_file() {
        return Err(format!("`{crate_dir_rel}/Cargo.toml` not found"));
    }
    let (nodes, _) = discover_three_ring_manifests(repo_root);
    let by_name: BTreeMap<String, CrateManifestNode> =
        nodes.into_iter().map(|n| (n.pkg_name.clone(), n)).collect();
    let Some(target_node) = by_name
        .values()
        .find(|n| n.rel_dir == crate_dir_rel)
        .cloned()
    else {
        return Err(format!("manifest parse failed for `{crate_dir_rel}`"));
    };
    if target_node.ring != CrateDependencyRing::Ring1ZeroExternalDeps {
        return Err(format!(
            "`{crate_dir_rel}` is outside Ring-1 fast-lane; run `three-ring` + `cargo test -p {}`",
            target_node.pkg_name
        ));
    }

    let scratch = env::temp_dir().join(format!(
        "craftrig_ring1_salt_{}_{}",
        std::process::id(),
        target_node.pkg_name
    ));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(scratch.join("deps")).map_err(|e| e.to_string())?;
    link_ro_assets(repo_root, &scratch);

    let mut chain = Vec::new();
    topo_r1(
        &target_node.pkg_name,
        &by_name,
        &mut BTreeSet::new(),
        &mut chain,
    );
    let deps_dir = scratch.join("deps");
    for up in chain.iter().filter(|n| n.pkg_name != target_node.pkg_name) {
        let up_dst = scratch.join(&up.rel_dir);
        copy_dir_filtered(&repo_root.join(&up.rel_dir), &up_dst)?;
        let rlib_out = deps_dir.join(format!("lib{}.rlib", up.pkg_name.replace('-', "_")));
        if !compile_ring1_node(&up_dst, up, &deps_dir, false, &rlib_out)? {
            let _ = fs::remove_dir_all(&scratch);
            return Err(format!(
                "upstream Ring-1 rlib `{}` failed to compile",
                up.pkg_name
            ));
        }
    }

    let sc_crate = scratch.join(crate_dir_rel);
    copy_dir_filtered(&repo_root.join(crate_dir_rel), &sc_crate)?;
    let base_bin = scratch.join("base_test_bin");
    let run_test = |bin: &Path| -> Result<bool, String> {
        if !compile_ring1_node(&sc_crate, &target_node, &deps_dir, true, bin)? {
            return Ok(false);
        }
        Ok(Command::new(bin)
            .args(["--test-threads=1", "-q"])
            .current_dir(&sc_crate)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| e.to_string())?
            .success())
    };

    if !run_test(&base_bin)? {
        let _ = fs::remove_dir_all(&scratch);
        return Ok(SmokeAlarmMutationReport {
            crate_dir_rel: crate_dir_rel.to_string(),
            crate_name: target_node.pkg_name,
            baseline_passed: false,
            mutations_salted: 0,
            mutations_caught: 0,
            surviving_blind_spots: Vec::new(),
        });
    }

    let mut rs_files = Vec::new();
    collect_prod_rs(&sc_crate.join("src"), &sc_crate, &mut rs_files);
    rs_files.sort();
    let ops = [
        (" < ", " <= ", "`<` -> `<=`"),
        (" <= ", " < ", "`<=` -> `<`"),
        (" > ", " >= ", "`>` -> `>=`"),
        (" >= ", " > ", "`>=` -> `>`"),
        (" + 1", " + 0", "`+ 1` -> `+ 0`"),
        (" - 1", " - 0", "`- 1` -> `- 0`"),
    ];
    let mut cands = Vec::new();
    for rsf in &rs_files {
        let Ok(raw) = fs::read_to_string(rsf) else {
            continue;
        };
        for (idx, ln) in raw.lines().enumerate() {
            let s = ln.trim();
            if s.starts_with("#[cfg(test)]") {
                break;
            }
            if s.starts_with("//") || s.contains("const ") || s.contains("static ") {
                continue;
            }
            for (o, n, lbl) in ops {
                if ln.matches(o).count() == 1 {
                    cands.push((rsf.clone(), idx, o, n, lbl));
                    break;
                }
            }
            if cands.len() >= 32 {
                break;
            }
        }
    }

    let cap = max_samples.clamp(1, 16);
    let step = (cands.len() / cap).max(1);
    let sampled: Vec<_> = cands.into_iter().step_by(step).take(cap).collect();
    let (mut caught, mut survivors) = (0_usize, Vec::new());

    for (m_idx, (rsf, l_idx, old_op, new_op, lbl)) in sampled.iter().enumerate() {
        let Ok(orig) = fs::read_to_string(rsf) else {
            continue;
        };
        let mut lines: Vec<String> = orig.lines().map(String::from).collect();
        let orig_ln = lines[*l_idx].clone();
        lines[*l_idx] = orig_ln.replacen(old_op, new_op, 1);
        let _ = fs::write(rsf, format!("{}\n", lines.join("\n")));

        let passed = run_test(&scratch.join(format!("m_{m_idx}"))).unwrap_or(false);
        let _ = fs::write(rsf, orig.as_bytes());
        if !passed {
            caught += 1;
        } else {
            let rel_f = rsf
                .strip_prefix(&sc_crate)
                .unwrap_or(rsf)
                .to_string_lossy()
                .replace('\\', "/");
            let snip: String = orig_ln.trim().chars().take(64).collect();
            survivors.push(format!(
                "{crate_dir_rel}/{rel_f}:L{} ({lbl} on `{snip}`)",
                l_idx + 1
            ));
        }
    }

    let _ = fs::remove_dir_all(&scratch);
    Ok(SmokeAlarmMutationReport {
        crate_dir_rel: crate_dir_rel.to_string(),
        crate_name: target_node.pkg_name,
        baseline_passed: true,
        mutations_salted: sampled.len(),
        mutations_caught: caught,
        surviving_blind_spots: survivors,
    })
}

fn collect_prod_rs(dir: &Path, root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_prod_rs(&p, root, out);
        } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
            let rel = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            if is_production_audit_module(&rel) {
                out.push(p);
            }
        }
    }
}
