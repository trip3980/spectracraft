// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Law 16 Chat-R&D Escalation Brief Renderer & `audit-footprint` CLI Handler (`<= 24 KiB`).

use crate::config_and_json::CraftRigRepoConfig;
use crate::dependency_footprint_advisor::{
    CHAT_RND_ESCALATION_BRIEF_REL, DEFAULT_MAX_LOCKFILE_PACKAGES, DepartmentRoutingVerdict,
    FootprintFinding, FootprintHazardClass, WorkspaceFootprintReport,
    audit_workspace_dependency_footprint, build_heavy_git_gui_finding, build_unguarded_sys_finding,
    build_webview_finding, scan_cargo_toml_for_hazards,
};
use crate::prompt_cassette_interceptor::CassetteOperation;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

/// Evaluates a proposed architectural choice, dependency addition, or open-ended parameter-function
/// R&D topic (`craft-rig audit-footprint --propose "<text>"`), emitting `"OUTSIDE AI-CODING DEPARTMENT"`
/// Chat-R&D handoff guidance whenever the proposal threatens sandbox momentum.
pub fn evaluate_proposed_choice_or_rnd(
    proposal_text: &str,
    forbidden_crates: &[String],
) -> WorkspaceFootprintReport {
    let low = proposal_text.to_ascii_lowercase();
    let mut findings = Vec::new();

    for tok in ["tauri", "wry", "webkit2gtk", "webview2", "electron", "cef"] {
        if low.contains(tok) {
            findings.push(build_webview_finding("proposal:--propose", tok));
            break;
        }
    }
    for tok in ["gpui", "zed-industries/zed"] {
        if low.contains(tok) {
            findings.push(build_heavy_git_gui_finding("proposal:--propose", tok));
            break;
        }
    }
    for tok in [
        "ffmpeg-sys",
        "opencv",
        "torch-sys",
        "llvm-sys",
        "qt",
        "gtk4",
        "bindgen",
        "cmake",
    ] {
        if low.contains(tok) {
            findings.push(build_unguarded_sys_finding("proposal:--propose", tok));
            break;
        }
    }
    for cf in forbidden_crates {
        let c = cf.trim().to_ascii_lowercase();
        if !c.is_empty()
            && low.contains(&c)
            && !findings
                .iter()
                .any(|f| f.detected_token.eq_ignore_ascii_case(&c))
        {
            findings.push(build_unguarded_sys_finding("proposal:--propose", &c));
        }
    }

    let mentions_rnd_or_params = [
        "parameter",
        "transfer",
        "curve",
        "explore",
        "experiment",
        "rnd",
        "r&d",
        "tune",
        "formula",
        "tradeoff",
        "trade-off",
        "architecture",
        "workaround",
    ]
    .iter()
    .any(|kw| low.contains(kw));
    let has_sealed_contract = low.contains("<= 24")
        || low.contains("breaking_input")
        || low.contains("ulp")
        || low.contains("sha256");

    if mentions_rnd_or_params && !has_sealed_contract {
        findings.push(FootprintFinding {
            hazard_class: FootprintHazardClass::UncalibratedParameterRnd,
            blocking: false,
            source_location: "proposal:--propose".to_string(),
            detected_token: proposal_text.trim().chars().take(96).collect(),
            estimated_peak_rss_mib: 1_900,
            why_hostile_to_ai_coding: "Open-ended parameter-function design and architectural trade-off exploration inside a coding agent wastes sandbox compile cycles on trial-and-error edits across `400`-line rooms. Coding agents excel at implementing sealed equations, not improvising uncalibrated transfer functions mid-build.".to_string(),
            pure_rust_workarounds: vec![
                "Keep the coding agent working on active `[1]..[6]` pure-Rust tickets while offloading open parameter-function R&D to conversational Chat.".to_string(),
                "Return from Chat R&D only after locking closed-form equations, clamped parameter domains, `<= 24 KiB` leaf cartridge slots, and falsifiable numerical unit tests.".to_string(),
            ],
            chat_rnd_parameter_questions: vec![
                format!("For `{}`: what exact closed-form parameter function f(x; theta), valid parameter domain bounds, and NaN/denormal/singularity guards preserve real-time determinism?", proposal_text.trim()),
                "What `<= 80`-line pure-Rust trait socket and `<= 24,576 B` leaf cartridge decomposition keeps single-crate `--lib` compilation under `1.9 GiB` RSS?".to_string(),
                "What concrete `breaking_input` fixtures and quantitative pass/fail thresholds (in dB, milliseconds, or ULPs) prove the parameter function works before touching UI spokes?".to_string(),
            ],
        });
    }

    let verdict = if findings.is_empty() {
        DepartmentRoutingVerdict::AiCodingAgentReady
    } else {
        DepartmentRoutingVerdict::OffloadToChatRndDepartment
    };

    WorkspaceFootprintReport {
        scanned_manifests: Vec::new(),
        gui_shell_manifests: Vec::new(),
        max_observed_lockfile_packages: 0,
        max_allowed_lockfile_packages: DEFAULT_MAX_LOCKFILE_PACKAGES,
        verdict,
        findings,
    }
}

/// Checks parsed Cassette operations strictly on *added/written* manifest payloads (`FullFileWrite`
/// and `SurgicalSearchReplace.replace_block` targeting `Cargo.toml` / `package.json`), ignoring
/// `DeleteFile` and `search_block` so retirement prompts removing Tauri or GPUI pass cleanly.
pub fn audit_prompt_operations_for_hostile_additions(
    prompt_name: &str,
    ops: &[CassetteOperation],
    forbidden_crates: &[String],
) -> Vec<FootprintFinding> {
    let mut findings = Vec::new();
    let mut dummy_shells = Vec::new();
    for op in ops {
        match op {
            CassetteOperation::FullFileWrite {
                rel_path, content, ..
            } if rel_path.ends_with("Cargo.toml") => {
                let loc = format!("{prompt_name} -> {rel_path}");
                scan_cargo_toml_for_hazards(
                    &loc,
                    content,
                    forbidden_crates,
                    &mut findings,
                    &mut dummy_shells,
                );
            }
            CassetteOperation::SurgicalSearchReplace {
                rel_path,
                replace_block,
                ..
            } if rel_path.ends_with("Cargo.toml") => {
                let loc = format!("{prompt_name} -> {rel_path}");
                let synthetic = format!("[dependencies]\n{replace_block}\n");
                scan_cargo_toml_for_hazards(
                    &loc,
                    &synthetic,
                    forbidden_crates,
                    &mut findings,
                    &mut dummy_shells,
                );
            }
            _ => {}
        }
    }
    findings
}

/// Renders a copy-pasteable `"OUTSIDE AI-CODING DEPARTMENT -> CHAT R&D ESCALATION BRIEF"` Markdown
/// document so the human creator can explore workarounds and parameter functions in Chat without
/// stalling active pure-Rust coding shifts.
pub fn render_chat_rnd_escalation_brief(
    project_name: &str,
    proposal_context: Option<&str>,
    rep: &WorkspaceFootprintReport,
) -> String {
    let mut md = String::with_capacity(4_096);
    md.push_str("# CraftRig Law 16 — Chat R&D Escalation & Sandbox Footprint Brief\n\n");
    md.push_str(&format!(
        "- **Project**: `{project_name}`\n- **Department Routing Verdict**: `{}`\n",
        rep.verdict.as_str()
    ));
    if let Some(ctx) = proposal_context
        && !ctx.trim().is_empty()
    {
        md.push_str(&format!(
            "- **Evaluated Choice / R&D Topic**: `{}`\n",
            ctx.trim()
        ));
    }
    md.push_str(
        "\n## Coding-Agent Department Boundary Notice\n\n\
         **This decision lies outside the AI Coding Agent department.** Heavy dependency additions, \
         WebView/monorepo UI wrappers, and uncalibrated multi-parameter transfer-function R&D consume \
         `< 4 GiB` container RAM and `24 KiB` Cassette attention budgets without advancing verified code. \
         Park this topic in **Conversational Chat R&D** using the prompt below while the coding agent \
         continues uninterrupted execution on active `[1]..[6]` pure-Rust work units.\n\n",
    );

    if rep.findings.is_empty() {
        md.push_str("## Workspace Footprint Status\n\nAll scanned manifests satisfy Law 16 pure-Rust `< 4 GiB` sandbox constraints (`0` WebView split-stacks, `0` heavy Git-monorepo GUIs, single unified UI shell).\n");
        return md;
    }

    md.push_str("## Detected Project-Impact Risks & Pure-Rust Workarounds\n\n");
    for (idx, f) in rep.findings.iter().enumerate() {
        md.push_str(&format!(
            "### {}. `{}` (`{}` in `{}` — est. peak linker RSS `~{} MiB`)\n",
            idx + 1,
            f.hazard_class.as_str(),
            f.detected_token,
            f.source_location,
            f.estimated_peak_rss_mib
        ));
        md.push_str(&format!(
            "- **Why Hostile to AI Coding**: {}\n",
            f.why_hostile_to_ai_coding
        ));
        for w in &f.pure_rust_workarounds {
            md.push_str(&format!("- **Pure-Rust Workaround**: {w}\n"));
        }
        md.push('\n');
    }

    md.push_str("## Copy-Paste Prompt for Conversational Chat R&D\n\n````markdown\n");
    md.push_str(&format!(
        "We are designing a pure-Rust module for `{project_name}` governed by CraftRig Law 16:\n\
         - Hard sandbox envelope: 100% safe Rust (`#![forbid(unsafe_code)]`), versioned `crates.io` crates only, `< 1.9 GiB` peak linker RSS under `CARGO_BUILD_JOBS=1` inside `< 4 GiB` Linux containers, zero Tauri/WebView/HTML/JS split, zero heavy Git-monorepo UI pulls (`gpui`), and `--no-default-features` headless testability (`egui_kittest` / `--lib`).\n\
         - Cartridge geometry: `<= 80`-line trait/routing spine + `<= 24,576 B` (`<= 400`-line room friendly) single-role leaf modules.\n\n\
         Please help flesh out the math, parameter functions, and pure-Rust architecture for:\n"
    ));
    for f in &rep.findings {
        for q in &f.chat_rnd_parameter_questions {
            md.push_str(&format!("- {q}\n"));
        }
    }
    md.push_str(
        "\nReturn:\n\
         1. Closed-form parameter equations f(x; theta) with explicit clamped parameter domains, units, and NaN/Inf/subnormal guards.\n\
         2. Pure-Rust workaround comparison (`0` C/C++ `-sys` build scripts in headless test mode).\n\
         3. Exact `<= 24,576 B` file-slot breakdown and falsifiable unit-test invariants (`breaking_input` + numerical tolerance) ready for a CraftRig Cassette prompt.\n````\n",
    );
    md
}

pub fn try_dispatch_v16_footprint_subcommand(
    cmd: &str,
    args: &[String],
    repo_root: &Path,
    cfg: &CraftRigRepoConfig,
) -> Option<ExitCode> {
    if cmd != "audit-footprint" {
        return None;
    }
    let proposal = args
        .windows(2)
        .find(|w| w[0] == "--propose")
        .map(|w| w[1].as_str());
    let write_brief = args.iter().any(|a| a == "--write-brief");
    let enforce = args.iter().any(|a| a == "--enforce");

    let rep = if let Some(prop_txt) = proposal {
        let mut combined = audit_workspace_dependency_footprint(
            repo_root,
            &cfg.forbidden_dependency_crates,
            cfg.max_lockfile_packages,
        );
        let prop_rep = evaluate_proposed_choice_or_rnd(prop_txt, &cfg.forbidden_dependency_crates);
        combined.findings.extend(prop_rep.findings);
        if !combined.findings.is_empty() {
            combined.verdict = DepartmentRoutingVerdict::OffloadToChatRndDepartment;
        }
        combined
    } else {
        audit_workspace_dependency_footprint(
            repo_root,
            &cfg.forbidden_dependency_crates,
            cfg.max_lockfile_packages,
        )
    };

    println!(
        "CRAFT-RIG v1.6 LAW-16 SANDBOX FOOTPRINT & CHAT-R&D GATE (`{}`): {}",
        cfg.project_name,
        rep.short_status_line()
    );
    for f in &rep.findings {
        println!(
            "  [{}] `{}` at `{}` (~{} MiB RSS) :: {}",
            f.hazard_class.as_str(),
            f.detected_token,
            f.source_location,
            f.estimated_peak_rss_mib,
            f.why_hostile_to_ai_coding
        );
        for w in &f.pure_rust_workarounds {
            println!("    -> WORKAROUND: {w}");
        }
    }

    if write_brief || (!rep.findings.is_empty() && proposal.is_some()) {
        let brief = render_chat_rnd_escalation_brief(&cfg.project_name, proposal, &rep);
        let out_path = repo_root.join(CHAT_RND_ESCALATION_BRIEF_REL);
        if let Err(e) = fs::write(&out_path, brief.as_bytes()) {
            eprintln!("failed writing `{CHAT_RND_ESCALATION_BRIEF_REL}`: {e}");
            return Some(ExitCode::from(1));
        }
        println!(
            "  [NOT MY DEPARTMENT -> OFF-SANDBOX CHAT R&D BRIEF WRITTEN] `{CHAT_RND_ESCALATION_BRIEF_REL}` (take this brief to Chat R&D while coding shifts keep moving!)"
        );
    }

    if enforce && rep.blocking_hazard_count() > 0 {
        Some(ExitCode::from(1))
    } else {
        Some(ExitCode::SUCCESS)
    }
}
