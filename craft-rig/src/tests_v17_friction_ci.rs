// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig` durable `FRICTION_HISTORY_RING.jsonl` persistence and local-vs-CI gate parity tests.

use super::*;
use crate::config_and_json::CraftRigRepoConfig;
use crate::container_diet::{
    build_clippy_invocations_for_manifest, build_native_gui_test_invocation_for_manifest,
};
use crate::friction_report_renderer::generate_readonly_rig_refinement_report;
use crate::friction_telemetry::{
    FrictionReceipt, TELEMETRY_DIR_REL, load_all_friction_receipts, write_atomic_friction_receipt,
};
use std::sync::atomic::{AtomicUsize, Ordering};

static V17_COUNTER: AtomicUsize = AtomicUsize::new(1);

fn unique_v17_scratch_repo(tag: &str) -> PathBuf {
    let n = V17_COUNTER.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!("craftrig_v17_{tag}_{}_{}", std::process::id(), n));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(p.join("crates/core_pkg/src")).expect("mkdir scratch");
    p
}

fn sample_receipt(epoch_secs: u64, fp: &str, diag: &str) -> FrictionReceipt {
    FrictionReceipt {
        seq: 0,
        epoch_secs,
        kind: "GATE_COMPILE_OR_TEST_FAILURE".to_string(),
        ticket_id: "TICKET_CI_PARITY".to_string(),
        cassette_bite_id: "BITE_01".to_string(),
        target_file: "crates/core_pkg/src/lib.rs".to_string(),
        target_bytes: 4096,
        target_lines: 120,
        byte_cliff_zone: "GREEN_SAFE_LE_32KB".to_string(),
        import_fan_out: 3,
        command_summary: "cargo clippy --no-default-features".to_string(),
        exit_code: 101,
        wasted_wall_secs: 18,
        mem_avail_mib: 2400,
        shmem_tmp_mib: 32,
        container_reset: false,
        non_progress_strikes: 1,
        stage2_breaker_advisory: "NOMINAL_PROGRESS".to_string(),
        unlock_tuple: "tok=aaaa::lock=bbbb::rig=v1.6.0".to_string(),
        fp_strict_hex: fp.to_string(),
        fp_coarse_hex: fp.to_string(),
        strict_template: diag.to_string(),
        coarse_template: diag.to_string(),
        primary_diagnostic: diag.to_string(),
        matched_pattern_id: "UNCATALOGED".to_string(),
        known_pattern_regression: false,
        recommended_defense: "PER_TICKET_CIRCUIT_BREAKER_WATCH".to_string(),
    }
}

#[test]
fn durable_friction_ring_survives_ephemeral_runtime_telemetry_wipe_and_caps_at_64() {
    let root = unique_v17_scratch_repo("durable_ring");
    fs::write(
        root.join("crates/core_pkg/src/lib.rs"),
        "#![forbid(unsafe_code)]\npub fn answer() -> u32 { 42 }\n",
    )
    .expect("write lib.rs");

    for i in 1..=70_usize {
        let fp = format!("{i:016x}");
        let diag = format!("error: unused import sample_{i}");
        write_atomic_friction_receipt(&root, sample_receipt(1_800_000_000 + i as u64, &fp, &diag))
            .expect("record receipt");
    }

    let ring_path = root.join(DURABLE_FRICTION_RING_REL);
    assert!(ring_path.is_file(), "durable JSONL ring file must exist");
    let ring_entries = load_durable_friction_history_ring(&root);
    assert_eq!(ring_entries.len(), MAX_DURABLE_FRICTION_RING_ENTRIES);
    assert_eq!(ring_entries.first().map(|r| r.seq), Some(7));
    assert_eq!(ring_entries.last().map(|r| r.seq), Some(70));

    // Simulate an ephemeral container reset wiping `.runtime-telemetry/` completely.
    fs::remove_dir_all(root.join(TELEMETRY_DIR_REL)).expect("wipe ephemeral telemetry");
    assert!(!root.join(TELEMETRY_DIR_REL).exists());

    let recovered = load_all_friction_receipts(&root);
    assert_eq!(recovered.len(), MAX_DURABLE_FRICTION_RING_ENTRIES);
    assert_eq!(recovered.last().map(|r| r.seq), Some(70));

    // Next receipt written after container wipe must continue at seq 71 instead of colliding at 1.
    write_atomic_friction_receipt(
        &root,
        sample_receipt(1_800_000_999, "feedfacecafebeef", "error: post-reset check"),
    )
    .expect("post-reset write");
    let after_reset = load_all_friction_receipts(&root);
    assert_eq!(after_reset.last().map(|r| r.seq), Some(71));

    let cfg = CraftRigRepoConfig {
        project_name: "demo-ring-repo".to_string(),
        scan_roots: vec!["crates".to_string()],
        ..Default::default()
    };
    let report = generate_readonly_rig_refinement_report(&root, &cfg).expect("readonly report");
    assert_eq!(report.total_receipts, MAX_DURABLE_FRICTION_RING_ENTRIES);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn workspace_no_default_features_clippy_and_headless_tauri_tests_close_ci_blind_spots() {
    let root = unique_v17_scratch_repo("ci_parity");
    fs::create_dir_all(root.join("crates/feature_spine/src")).expect("mkdir spine");
    fs::create_dir_all(root.join("crates/no_std_leaf/src")).expect("mkdir nostd");
    fs::create_dir_all(root.join("src-tauri/src")).expect("mkdir tauri");

    fs::write(root.join("Cargo.lock"), "# lock\n").expect("write root lock");
    fs::write(
        root.join("Cargo.toml"),
        r#"[workspace]
members = [
  "crates/core_pkg",
  "crates/feature_spine",
  "crates/no_std_leaf",
]
"#,
    )
    .expect("write workspace Cargo.toml");
    fs::write(
        root.join("crates/core_pkg/Cargo.toml"),
        r#"[package]
name = "core-pkg"
version = "0.1.0"
edition = "2021"
"#,
    )
    .expect("write core_pkg manifest");
    fs::write(
        root.join("crates/feature_spine/Cargo.toml"),
        r#"[package]
name = "feature-spine"
version = "0.1.0"
edition = "2021"

[features]
default = ["report-docx", "extra-codecs"]
report-docx = []
extra-codecs = []
"#,
    )
    .expect("write feature_spine manifest");
    fs::write(
        root.join("crates/no_std_leaf/Cargo.toml"),
        r#"[package]
name = "no-std-leaf"
version = "0.1.0"
edition = "2021"

[features]
default = ["std"]
std = []
"#,
    )
    .expect("write no_std_leaf manifest");

    let pkgs = discover_workspace_no_default_feature_packages(&root, "Cargo.toml");
    assert_eq!(pkgs, vec!["feature-spine".to_string()]);

    let ws_clippy = build_clippy_invocations_for_manifest(&root, "Cargo.toml");
    assert_eq!(ws_clippy.len(), 2);
    assert!(ws_clippy[0].1.contains(&"--all-targets".to_string()));
    assert!(
        ws_clippy[1]
            .1
            .contains(&"--no-default-features".to_string())
    );
    assert!(ws_clippy[1].1.contains(&"feature-spine".to_string()));
    assert!(ws_clippy[1].1.contains(&"--no-deps".to_string()));

    fs::write(root.join("src-tauri/Cargo.lock"), "# tauri lock\n").expect("tauri lock");
    fs::write(
        root.join("src-tauri/Cargo.toml"),
        r#"[package]
name = "desktop-shell"
version = "0.1.0"
edition = "2021"

[features]
default = ["tauri-native"]
tauri-native = []
"#,
    )
    .expect("write tauri manifest");
    fs::write(
        root.join("src-tauri/src/lib.rs"),
        "pub fn ipc_ping() -> u32 { 7 }\n#[cfg(test)]\nmod t { #[test] fn t_ipc() { assert_eq!(super::ipc_ping(), 7); } }\n",
    )
    .expect("write tauri lib.rs");

    let headless_test =
        build_headless_unit_test_invocation_for_manifest(&root, "src-tauri/Cargo.toml")
            .expect("headless unit test command must be emitted for src-tauri");
    assert!(headless_test.1.contains(&"test".to_string()));
    assert!(
        headless_test
            .1
            .contains(&"--no-default-features".to_string())
    );
    assert!(headless_test.1.contains(&"--test-threads=1".to_string()));

    let native_shell_test =
        build_native_gui_test_invocation_for_manifest(&root, "src-tauri/Cargo.toml")
            .expect("native GUI test builder must also cover src-tauri unit tests");
    assert!(native_shell_test.1.contains(&"test".to_string()));
    assert!(
        native_shell_test
            .1
            .contains(&"--test-threads=1".to_string())
    );

    let _ = fs::remove_dir_all(&root);
}
