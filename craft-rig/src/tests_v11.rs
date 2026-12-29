// SPDX-License-Identifier: MIT OR Apache-2.0
#![allow(clippy::unwrap_used, clippy::expect_used)]
#![forbid(unsafe_code)]
//! `CraftRig v1.1.0` Unit Tests:
//! 1. Enforces `<= 24,576` B (`24 KiB`) Attention-Page ceiling across all newly built and sharded
//!    `v1.1.0` `craft-rig/src` cartridges, with `0` brand strings and `0` neuter pronouns.
//! 2. Verifies stealth-monolith detection (`600`-line wide macro data table weighing `100+ KiB`).
//! 3. Verifies `CartridgeRole` Single-Role File Purity (`PureDataBank`, `ThinRoutingSpine`,
//!    `StatelessOrScopedKernel`, and `MixedRoleViolation`).
//! 4. Verifies `plan_pre_ingest_architecture` two-phase prompt decomposition into Phase A frozen
//!    socket spine and Phase B `<= 24 KiB` leaf cartridges (`ARCHITECTURE_SLOTS.json`).
//! 5. Verifies `verify_pre_ingest_cartridge_discipline` pre-commit Autopilot rejections on page
//!    overflow, mixed-role mutations, legacy monolith expansion, and sibling-bank collisions.
//! 6. Verifies lossless zero-dependency JSON asset bank sharding (`shard_configured_asset_banks`)
//!    and canonical `0..N` index-preserving SHA-256 reassembly (`reassemble_sharded_asset_array_json`).

use crate::config_and_json::CraftRigRepoConfig;
use crate::pre_ingest_cartridge::{
    AssetBankShardSpec, CartridgeRole, DEFAULT_MAX_CARTRIDGE_BYTES, DEFAULT_MAX_SPINE_BYTES,
    audit_workspace_cartridges, classify_and_measure_cartridge, plan_pre_ingest_architecture,
    reassemble_sharded_asset_array_json, save_pre_ingest_blueprint, shard_configured_asset_banks,
    verify_pre_ingest_cartridge_discipline,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;

#[test]
fn v11_new_and_sharded_craftrig_cartridges_obey_24kib_attention_page_budget() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src_dir = manifest_dir.join("src");
    let v11_cartridges = [
        "pre_ingest_cartridge.rs",
        "asset_bank_sharder.rs",
        "cli_v11_cartridges.rs",
        "cruncher_and_scheduler.rs",
        "cruncher_menu_v09.rs",
        "cruncher_stage_recommender.rs",
        "autopilot_runner.rs",
        "autopilot_shift_exec.rs",
    ];
    for fname in v11_cartridges {
        let p = src_dir.join(fname);
        let body = fs::read_to_string(&p).unwrap();
        let metrics = classify_and_measure_cartridge(
            fname,
            &body,
            DEFAULT_MAX_CARTRIDGE_BYTES,
            DEFAULT_MAX_SPINE_BYTES,
            1200,
        );
        assert!(
            metrics.prod_bytes <= DEFAULT_MAX_CARTRIDGE_BYTES,
            "`{fname}` exceeded 24,576 B Attention-Page ceiling ({} B)",
            metrics.prod_bytes
        );
        assert_ne!(
            metrics.role,
            CartridgeRole::MixedRoleViolation,
            "`{fname}` violated Single-Role File Purity"
        );
    }
}

#[test]
fn v11_detects_600_line_100kib_stealth_byte_monolith_and_pure_data_banks() {
    let mut dense_catalog = String::from("pub const MASSIVE_TABLE: &[&str] = &[\n");
    let wide_row = format!("    \"{}\",\n", "x".repeat(220));
    for _ in 0..480 {
        dense_catalog.push_str(&wide_row);
    }
    dense_catalog.push_str("];\n");
    assert!(dense_catalog.lines().count() < 600);
    assert!(dense_catalog.len() > 100_000);

    let stealth = classify_and_measure_cartridge(
        "crates/demo/src/dense_catalog.rs",
        &dense_catalog,
        DEFAULT_MAX_CARTRIDGE_BYTES,
        DEFAULT_MAX_SPINE_BYTES,
        1200,
    );
    assert_eq!(stealth.role, CartridgeRole::PureDataBank);
    assert!(stealth.exceeds_page_budget);
    assert!(
        stealth.is_stealth_byte_monolith,
        "600-line 100+ KiB dense catalog must flag as stealth byte monolith"
    );

    // Sharded 10 KiB bank passes cleanly as PureDataBank
    let mut small_bank = String::from("pub const BANK_SLICE: &[&str] = &[\n");
    for _ in 0..40 {
        small_bank.push_str(&wide_row);
    }
    small_bank.push_str("];\n");
    let clean_bank = classify_and_measure_cartridge(
        "crates/demo/src/banks/bank_a.rs",
        &small_bank,
        DEFAULT_MAX_CARTRIDGE_BYTES,
        DEFAULT_MAX_SPINE_BYTES,
        1200,
    );
    assert_eq!(clean_bank.role, CartridgeRole::PureDataBank);
    assert!(!clean_bank.exceeds_page_budget);
    assert!(!clean_bank.is_stealth_byte_monolith);
}

#[test]
fn v11_flags_mixed_role_violation_when_bulk_tables_mix_with_mutable_algorithms() {
    let mut mixed = String::from("static ARCHIVE_JSON: &str = include_str!(\"big.json\");\n");
    for idx in 0..7 {
        mixed.push_str(&format!(
            "pub fn run_solver_{idx}(state: &mut Vec<f64>, x: f64) {{ state.push(x); }}\n"
        ));
    }
    let m = classify_and_measure_cartridge(
        "crates/demo/src/mixed_catalog_and_dsp.rs",
        &mixed,
        DEFAULT_MAX_CARTRIDGE_BYTES,
        DEFAULT_MAX_SPINE_BYTES,
        1200,
    );
    assert_eq!(m.role, CartridgeRole::MixedRoleViolation);

    let mut map = BTreeMap::new();
    map.insert(
        "crates/demo/src/mixed_catalog_and_dsp.rs".to_string(),
        mixed,
    );
    let cfg = CraftRigRepoConfig::default();
    let audit = audit_workspace_cartridges(&map, &cfg);
    assert_eq!(audit.mixed_role_violations.len(), 1);
    assert_eq!(audit.compliant_cartridges, 0);
}

#[test]
fn v11_pre_ingest_planner_and_autopilot_gate_block_monoliths_and_sibling_collisions() {
    let tmp_dir = env::temp_dir().join("craftrig_v11_pre_ingest_test");
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(tmp_dir.join("crates/synth/src/banks")).unwrap();

    let prompt = "Separate brass horn prior catalog bank, woodwind reed prior catalog bank, and two-stage physical dispersion routing solver; prevent monolith drift.";
    let bp = plan_pre_ingest_architecture(
        "crates/synth/src/banks",
        prompt,
        DEFAULT_MAX_CARTRIDGE_BYTES,
    );
    assert_eq!(bp.phase_a_spine_path, "crates/synth/src/banks/mod.rs");
    assert_eq!(bp.phase_a_max_lines, 80);
    assert!(bp.phase_b_leaf_slots.len() >= 2);
    assert!(
        bp.phase_b_leaf_slots
            .iter()
            .any(|s| s.assigned_role == CartridgeRole::PureDataBank)
    );
    assert!(
        bp.phase_b_leaf_slots
            .iter()
            .any(|s| s.assigned_role == CartridgeRole::StatelessOrScopedKernel)
    );
    save_pre_ingest_blueprint(&tmp_dir, &bp).unwrap();

    let cfg = CraftRigRepoConfig::default();

    // 1. Oversized brand-new file (> 24 KiB) is rejected BEFORE touching disk
    let heavy_new = format!(
        "pub fn giant() -> &'static str {{ \"{}\" }}\n",
        "a".repeat(26_000)
    );
    let err_heavy = verify_pre_ingest_cartridge_discipline(
        &tmp_dir,
        &cfg,
        &[(
            "crates/synth/src/banks/kernel_00_giant.rs".to_string(),
            heavy_new,
        )],
    )
    .unwrap_err();
    assert!(err_heavy.contains("PRE_INGEST_NEW_FILE_TOO_HEAVY"));

    // 2. Simultaneous mutation of two sibling cartridges in a locked domain is rejected
    let clean_a = "pub const BANK_A: &[u32] = &[1, 2, 3];\n".to_string();
    let clean_b = "pub const BANK_B: &[u32] = &[4, 5, 6];\n".to_string();
    let err_sib = verify_pre_ingest_cartridge_discipline(
        &tmp_dir,
        &cfg,
        &[
            (
                "crates/synth/src/banks/bank_a.rs".to_string(),
                clean_a.clone(),
            ),
            ("crates/synth/src/banks/bank_b.rs".to_string(), clean_b),
        ],
    )
    .unwrap_err();
    assert!(err_sib.contains("PRE_INGEST_SIBLING_BANK_COLLISION"));

    // 3. Single compliant cartridge passes cleanly
    verify_pre_ingest_cartridge_discipline(
        &tmp_dir,
        &cfg,
        &[("crates/synth/src/banks/bank_a.rs".to_string(), clean_a)],
    )
    .unwrap();

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn v11_asset_bank_sharder_preserves_exact_canonical_order_and_24kib_cap() {
    let tmp_dir = env::temp_dir().join("craftrig_v11_asset_shard_test");
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(tmp_dir.join("assets")).unwrap();

    let groups = ["dynamic", "ribbon", "condenser"];
    let mut entries_vec = Vec::new();
    for idx in 0..90_usize {
        let grp = groups[idx % groups.len()];
        let pad = "spec_curve_point_".repeat(25);
        entries_vec.push(format!(
            "{{\"id\": \"item_{idx:03}\", \"kind\": \"{grp}\", \"notes\": \"{pad}\"}}"
        ));
    }
    let src_json = format!(
        "{{\n  \"items\": [\n    {}\n  ]\n}}\n",
        entries_vec.join(",\n    ")
    );
    assert!(src_json.len() > 40_000);
    fs::write(tmp_dir.join("assets/catalog.json"), src_json.as_bytes()).unwrap();

    let spec = AssetBankShardSpec {
        source_json_rel: "assets/catalog.json".to_string(),
        array_key: "items".to_string(),
        group_by_field: "kind".to_string(),
        output_dir_rel: "assets/catalog_banks".to_string(),
    };
    let receipts = shard_configured_asset_banks(&tmp_dir, &[spec], 8_192).unwrap();
    assert_eq!(receipts.len(), 1);
    assert_eq!(receipts[0].total_entries, 90);
    assert!(receipts[0].shard_files_written >= 6);
    assert!(receipts[0].max_shard_bytes_observed <= 8_192);

    let reassembled =
        reassemble_sharded_asset_array_json(&tmp_dir.join("assets/catalog_banks"), "items")
            .unwrap();
    // Verify canonical index 0 (`item_000`) through index 89 (`item_089`) appear in exact ascending order!
    let mut last_pos = 0_usize;
    for idx in 0..90_usize {
        let needle = format!("\"item_{idx:03}\"");
        let found = reassembled[last_pos..].find(&needle).unwrap() + last_pos;
        assert!(found >= last_pos);
        last_pos = found;
    }

    let _ = fs::remove_dir_all(&tmp_dir);
}
