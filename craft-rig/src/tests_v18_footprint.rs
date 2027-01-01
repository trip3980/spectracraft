// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Unit and adversarial tests for `CraftRig v1.6.0` Law 16 (`dependency_footprint_advisor.rs`)
//! and `CassetteOperation::BrandMigration` (`MigrateBrand:`) live-disk reconciliation.

use crate::cli_v16_footprint::render_chat_rnd_escalation_brief;
use crate::dependency_footprint_advisor::{
    DepartmentRoutingVerdict, FootprintHazardClass, audit_prompt_operations_for_hostile_additions,
    audit_workspace_dependency_footprint, evaluate_proposed_choice_or_rnd,
};
use crate::prompt_cassette_interceptor::{
    CassettePhase, parse_prompt_into_operations, slice_and_reconcile_prompt_cassette,
};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_sandbox_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir =
        std::env::temp_dir().join(format!("craftrig_v16_{tag}_{}_{nanos}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn v16_sole_native_egui_workstation_with_os_audio_clutch_passes_clean() {
    let tmp = temp_sandbox_dir("clean_egui");
    fs::create_dir_all(tmp.join("crates/vx-core/src")).unwrap();
    fs::create_dir_all(tmp.join("apps/studio-native/src")).unwrap();
    fs::write(
        tmp.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/vx-core\"]\nexclude = [\"apps/studio-native\"]\n",
    )
    .unwrap();
    fs::write(
        tmp.join("crates/vx-core/Cargo.toml"),
        "[package]\nname = \"vx-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\nrustfft = \"6\"\n",
    )
    .unwrap();
    fs::write(
        tmp.join("apps/studio-native/Cargo.toml"),
        "[package]\nname = \"studio-native\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\
         [features]\ndefault = [\"os-audio-dialogs\"]\nos-audio-dialogs = []\n\
         [dependencies]\negui = \"0.36\"\neframe = \"0.36\"\n",
    )
    .unwrap();

    let forbidden = vec!["tauri".to_string(), "wry".to_string(), "gpui".to_string()];
    let rep = audit_workspace_dependency_footprint(&tmp, &forbidden, 850);
    assert_eq!(rep.verdict, DepartmentRoutingVerdict::AiCodingAgentReady);
    assert_eq!(rep.blocking_hazard_count(), 0);
    assert!(rep.findings.is_empty());
    assert_eq!(
        rep.gui_shell_manifests,
        vec!["apps/studio-native/Cargo.toml".to_string()]
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn v16_detects_gpui_and_tauri_dual_shell_trap_and_explains_workarounds() {
    let tmp = temp_sandbox_dir("gpui_tauri_trap");
    fs::create_dir_all(tmp.join("apps/legacy-gpui")).unwrap();
    fs::create_dir_all(tmp.join("src-tauri")).unwrap();
    fs::write(
        tmp.join("apps/legacy-gpui/Cargo.toml"),
        "[package]\nname = \"legacy-gpui\"\nversion = \"0.1.0\"\n[dependencies]\n\
         gpui = { git = \"https://github.com/zed-industries/zed\" }\n",
    )
    .unwrap();
    fs::write(
        tmp.join("src-tauri/Cargo.toml"),
        "[package]\nname = \"legacy-tauri\"\nversion = \"0.1.0\"\n[dependencies]\n\
         tauri = { version = \"2\", optional = true }\n[build-dependencies]\ntauri-build = \"2\"\n",
    )
    .unwrap();

    let rep = audit_workspace_dependency_footprint(&tmp, &[], 850);
    assert_eq!(
        rep.verdict,
        DepartmentRoutingVerdict::OffloadToChatRndDepartment
    );
    assert!(rep.blocking_hazard_count() >= 3);
    assert!(
        rep.findings
            .iter()
            .any(|f| f.hazard_class == FootprintHazardClass::WebViewSplitStack)
    );
    assert!(
        rep.findings
            .iter()
            .any(|f| f.hazard_class == FootprintHazardClass::HeavyGitMonorepoGui)
    );
    assert!(
        rep.findings
            .iter()
            .any(|f| f.hazard_class == FootprintHazardClass::CompetingDualUiShells)
    );

    let brief = render_chat_rnd_escalation_brief("audio-workstation", None, &rep);
    assert!(brief.contains("OUTSIDE_AI_CODING_DEPARTMENT_SEND_TO_CHAT_RND"));
    assert!(brief.contains("egui_kittest"));
    assert!(brief.contains("Copy-Paste Prompt for Conversational Chat R&D"));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn v16_propose_routes_uncalibrated_parameter_rnd_to_chat_brief() {
    let rep = evaluate_proposed_choice_or_rnd(
        "Explore multi-parameter room decay transfer curve tradeoff and Tauri Windows wrapper",
        &["tauri".to_string()],
    );
    assert_eq!(
        rep.verdict,
        DepartmentRoutingVerdict::OffloadToChatRndDepartment
    );
    assert!(
        rep.findings
            .iter()
            .any(|f| f.hazard_class == FootprintHazardClass::WebViewSplitStack)
    );
    assert!(
        rep.findings
            .iter()
            .any(|f| f.hazard_class == FootprintHazardClass::UncalibratedParameterRnd)
    );
    let brief = render_chat_rnd_escalation_brief(
        "studio-engine",
        Some("Explore multi-parameter room decay transfer curve tradeoff"),
        &rep,
    );
    assert!(brief.contains("Closed-form parameter equations f(x; theta)"));
    assert!(brief.contains("<= 24,576 B"));
}

#[test]
fn v16_prompt_addition_check_allows_tauri_removal_and_flags_tauri_reintroduction() {
    let removal_prompt = "\
\x23\x23\x23 Edit: `Cargo.toml`\n\
<<<<SEARCH\n\
exclude = [\"apps/studio-native\", \"src-tauri\"]\n\
====\n\
exclude = [\"apps/studio-native\"]\n\
>>>>REPLACE\n\
\x23\x23\x23 Delete: `src-tauri/Cargo.toml`\n";
    let removal_ops = parse_prompt_into_operations(removal_prompt);
    let clean = audit_prompt_operations_for_hostile_additions("retire.md", &removal_ops, &[]);
    assert!(clean.is_empty());

    let addition_prompt = "\
\x23\x23\x23 File: `src-tauri/Cargo.toml`\n\
\x60\x60\x60\x60toml\n\
[package]\n\
name = \"readded-tauri\"\n\
[dependencies]\n\
tauri = \"2.0\"\n\
\x60\x60\x60\x60\n";
    let add_ops = parse_prompt_into_operations(addition_prompt);
    let flagged = audit_prompt_operations_for_hostile_additions("readd.md", &add_ops, &[]);
    assert!(!flagged.is_empty());
    assert_eq!(
        flagged[0].hazard_class,
        FootprintHazardClass::WebViewSplitStack
    );
}

#[test]
fn v16_cassette_brand_migration_directive_orders_last_and_reconciles_on_disk() {
    let tmp = temp_sandbox_dir("cassette_migrate");
    fs::create_dir_all(tmp.join("crates/old-dsp")).unwrap();
    fs::create_dir_all(tmp.join("craft-rig")).unwrap();
    let plan_json = "{\n\
      \"path_moves\": [[\"crates/old-dsp\", \"crates/vx-dsp\"]],\n\
      \"delete_paths\": [\"src-tauri\"],\n\
      \"self_purge_plan_file\": false\n\
    }\n";
    fs::write(tmp.join("craft-rig/PLAN.json"), plan_json).unwrap();
    fs::create_dir_all(tmp.join("src-tauri")).unwrap();
    fs::write(tmp.join("src-tauri/Cargo.toml"), "[package]\n").unwrap();

    let prompt = "\
\x23\x23\x23 Delete: `src-tauri/Cargo.toml`\n\
\x23\x23\x23 MigrateBrand: `craft-rig/PLAN.json`\n";

    let plan_before = slice_and_reconcile_prompt_cassette(&tmp, "mig.md", prompt, 24_576);
    assert_eq!(plan_before.bites.len(), 2);
    assert_eq!(
        plan_before.bites[0].phase,
        CassettePhase::Phase3DeletionsAndFinalGate
    );
    assert_eq!(
        plan_before.bites[1].phase,
        CassettePhase::Phase3DeletionsAndFinalGate
    );
    assert!(!plan_before.bites[0].applied_on_disk);
    assert!(!plan_before.bites[1].applied_on_disk);

    fs::remove_dir_all(tmp.join("src-tauri")).unwrap();
    fs::rename(tmp.join("crates/old-dsp"), tmp.join("crates/vx-dsp")).unwrap();

    let plan_after = slice_and_reconcile_prompt_cassette(&tmp, "mig.md", prompt, 24_576);
    assert_eq!(plan_after.completed_bites, 2);
    assert!(plan_after.first_pending_bite_index.is_none());
    let _ = fs::remove_dir_all(&tmp);
}
