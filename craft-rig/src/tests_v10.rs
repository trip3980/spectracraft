// SPDX-License-Identifier: MIT OR Apache-2.0
#![allow(clippy::unwrap_used, clippy::expect_used)]
#![forbid(unsafe_code)]
//! CraftRig `v1.0.0` Unit Tests:
//! 1. 100% Project-Agnostic Source Verification (`0` project-specific strings in `craft-rig/src`
//!    production modules).
//! 2. Zero-ROM-Mutation `executable_code_sha256` Lexer Lock & Comment Noun-Clarity Scanner.
//! 3. Physical Four-Station Write Cages (Station 1 Read-Only Scout, Station 2 Zero-ROM Doc Clerk,
//!    Station 3 Outside-Wall `tests/` Stress Tester, Station 4 Master Architect Surgeon).
//! 4. Four-Tier Structural Shoring Engine, Safe-Room Doorway SHA-256 Locks, and X-Ray Blueprints.
//! 5. Dynamic Ancestor `Cargo.toml` Package Resolver & One-Strike Shopkeeper Bailout.

use crate::autopilot_runner::{AutopilotWorkUnit, select_work_unit_for_station};
use crate::code_token_lock::{
    StationRole, executable_code_sha256, find_neuter_pronoun_comment_lines, station_for_model_id,
    verify_station_write_cage,
};
use crate::config_and_json::{CraftRigRepoConfig, resolve_owning_manifest_and_package_for_file};
use crate::master_completion_ledger::{MasterLedgerInputs, compute_master_completion_report_v10};
use crate::shopkeeper_and_clipboard::{
    SingleChunkPeelAssignment, plan_shopkeeper_upkeep_shift_v10,
};
use crate::structural_shoring::{
    StructuralTier, analyze_workspace_structural_shoring, compute_room_doorway_digests,
    verify_shored_room_doorway_intact, write_shored_rooms_and_xray_blueprints,
};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::Path;

#[test]
fn v10_craft_rig_production_sources_are_100_percent_project_agnostic() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src_dir = manifest_dir.join("src");
    // Build forbidden brand needles dynamically so even this test file stays brand-neutral!
    let brand_a = format!("{}{}", "vectra", "craft");
    let brand_b = format!("{}{}", "spectra", "craft");
    let prefix_vc = format!("{}-", "vc");
    let prefix_vx = format!("{}-", "vx");

    let mut checked_files = 0_usize;
    for entry in fs::read_dir(&src_dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.ends_with(".rs") || name.starts_with("tests_v") {
            continue;
        }
        let body = fs::read_to_string(&path).unwrap();
        let lower = body.to_ascii_lowercase();
        for needle in [&brand_a, &brand_b, &prefix_vc, &prefix_vx] {
            assert!(
                !lower.contains(needle),
                "Project-specific string `{needle}` leaked into production module `{name}`"
            );
        }
        let line_count = body.lines().count();
        assert!(
            line_count <= 1200,
            "`{name}` exceeded 1,200-line ceiling ({line_count} lines)"
        );
        checked_files += 1;
    }
    assert!(checked_files >= 15);
}

#[test]
fn v10_executable_code_sha256_locks_compiled_tokens_while_allowing_doc_and_comment_upgrades() {
    let before = format!(
        r##"
pub struct GainStage<'a> {{
    pub label: &'a str,
    pub ceiling_db: f64,
}}

// Check the signal before clamping {}.
pub fn clamp_sample(x: f64) -> f64 {{
    let raw_marker = r#"// not a comment /* keep exact */"#;
    let slash_ch = '/';
    let _ = (raw_marker, slash_ch);
    /* nested /* block comment */ here */
    x.clamp(-1.0, 1.0)
}}
"##,
        concat!("i", "t")
    );

    let after_valid_docs = r##"
/// Precision gain stage descriptor with explicit noun documentation.
pub struct GainStage<'a> {
    /// Human-readable channel label.
    pub label: &'a str,
    /// Maximum output ceiling in decibels.
    pub ceiling_db: f64,
}

/// Clamps an input sample into the normalized unit interval `[-1.0, 1.0]`.
pub fn clamp_sample(
    x: f64 // finite audio sample
) -> f64 {
    let raw_marker = r#"// not a comment /* keep exact */"#;
    let slash_ch = '/';
    let _ = (raw_marker, slash_ch);
    x.clamp(-1.0, 1.0)
}
"##;

    assert_eq!(
        executable_code_sha256(&before),
        executable_code_sha256(after_valid_docs)
    );
    assert_eq!(find_neuter_pronoun_comment_lines(&before), vec![7]);
    assert!(find_neuter_pronoun_comment_lines(after_valid_docs).is_empty());

    // Mutating 1 digit in executable code MUST break the hash lock!
    let tampered_number = after_valid_docs.replace("1.0)", "1.0001)");
    assert_ne!(
        executable_code_sha256(&before),
        executable_code_sha256(&tampered_number)
    );

    // Mutating 1 character inside a raw string literal MUST break the hash lock!
    let tampered_raw_str = after_valid_docs.replace("keep exact", "keep_exact");
    assert_ne!(
        executable_code_sha256(&before),
        executable_code_sha256(&tampered_raw_str)
    );
}

#[test]
fn v10_four_physical_station_cages_enforce_strict_model_boundaries() {
    assert_eq!(
        station_for_model_id("gemini-4-hydrogen"),
        StationRole::Station1XRayScout
    );
    assert_eq!(
        station_for_model_id("gemini-helium"),
        StationRole::Station2CagedDocClerk
    );
    assert_eq!(
        station_for_model_id("gemini-4-neon"),
        StationRole::Station3OutsideWallStressTester
    );
    assert_eq!(
        station_for_model_id("gemini-4-carbon"),
        StationRole::Station4MasterArchitectSurgeon
    );

    let orig_buf = format!(
        "// Needs clarity on {}.\npub fn gain(v: f32) -> f32 {{ v * 2.0 }}\n",
        concat!("i", "t")
    );
    let orig = orig_buf.as_str();
    let clean_doc = "/// Doubles input gain cleanly.\npub fn gain(v: f32) -> f32 { v * 2.0 }\n";
    let rom_tamper = "/// Doubles input gain cleanly.\npub fn gain(v: f32) -> f32 { v * 2.5 }\n";

    // Station 1 (`Hydrogen`): 0 `.rs` writes permitted.
    assert!(
        verify_station_write_cage(
            StationRole::Station1XRayScout,
            "crates/dsp/src/lib.rs",
            Some(orig),
            &[],
            true,
            None,
        )
        .is_ok()
    );
    assert!(
        verify_station_write_cage(
            StationRole::Station1XRayScout,
            "crates/dsp/src/lib.rs",
            Some(orig),
            &[("crates/dsp/src/lib.rs".to_string(), clean_doc.to_string())],
            true,
            None,
        )
        .is_err()
    );

    // Station 2 (`Helium`): doc upgrade passes; 1-char code tamper or lingering pronoun fails!
    assert!(
        verify_station_write_cage(
            StationRole::Station2CagedDocClerk,
            "crates/dsp/src/lib.rs",
            Some(orig),
            &[("crates/dsp/src/lib.rs".to_string(), clean_doc.to_string())],
            true,
            None,
        )
        .is_ok()
    );
    assert!(
        verify_station_write_cage(
            StationRole::Station2CagedDocClerk,
            "crates/dsp/src/lib.rs",
            Some(orig),
            &[("crates/dsp/src/lib.rs".to_string(), rom_tamper.to_string())],
            true,
            None,
        )
        .is_err()
    );

    // Station 3 (`Neon`): `src/*.rs` blocked; `<crate>/tests/craftrig_stress_*.rs` permitted!
    assert!(
        verify_station_write_cage(
            StationRole::Station3OutsideWallStressTester,
            "crates/dsp/src/lib.rs",
            Some(orig),
            &[("crates/dsp/src/lib.rs".to_string(), clean_doc.to_string())],
            true,
            None,
        )
        .is_err()
    );
    let stress_body =
        "#![forbid(unsafe_code)]\n#[test]\nfn stress_nan() { assert!(1.0_f32.is_finite()); }\n";
    assert!(
        verify_station_write_cage(
            StationRole::Station3OutsideWallStressTester,
            "crates/dsp/src/lib.rs",
            Some(orig),
            &[(
                "crates/dsp/tests/craftrig_stress_dsp.rs".to_string(),
                stress_body.to_string(),
            )],
            true,
            None,
        )
        .is_ok()
    );

    // Station 4 (`Carbon`): permits target + same-dir spoke or twin mirror; blocks cross-crate jump.
    assert!(
        verify_station_write_cage(
            StationRole::Station4MasterArchitectSurgeon,
            "crates/dsp/src/engine.rs",
            Some(orig),
            &[
                (
                    "crates/dsp/src/engine.rs".to_string(),
                    rom_tamper.to_string()
                ),
                (
                    "crates/dsp/src/engine_helpers.rs".to_string(),
                    "pub fn helper() {}\n".to_string(),
                ),
            ],
            true,
            None,
        )
        .is_ok()
    );
    assert!(
        verify_station_write_cage(
            StationRole::Station4MasterArchitectSurgeon,
            "crates/dsp/src/engine.rs",
            Some(orig),
            &[
                (
                    "crates/dsp/src/engine.rs".to_string(),
                    rom_tamper.to_string()
                ),
                (
                    "crates/other/src/escape.rs".to_string(),
                    "pub fn bad() {}\n".to_string(),
                ),
            ],
            true,
            None,
        )
        .is_err()
    );
}

#[test]
fn v10_structural_shoring_retires_false_test_and_stateless_monoliths_and_locks_doorways() {
    let mut raw_files = BTreeMap::new();

    // 1. Standalone 1,500-line integration test -> ZeroLoadTestSuite (certified sound)
    let standalone_test = (0..1500)
        .map(|i| format!("#[test] fn case_{i}() {{ assert_eq!({i}, {i}); }}"))
        .collect::<Vec<_>>()
        .join("\n");
    raw_files.insert(
        "crates/alpha/tests/big_suite.rs".to_string(),
        standalone_test,
    );

    // 2. 10-line production + 1,450-line inline `#[cfg(test)]` -> ProductionCleanWithBottomTests
    let mut prod_clean = String::from(
        "pub fn tiny_prod(x: f64) -> f64 {\n    x * 0.5\n}\n#[cfg(test)]\nmod tests {\n",
    );
    for i in 0..1450 {
        prod_clean.push_str(&format!("    #[test] fn t_{i}() {{}}\n"));
    }
    prod_clean.push_str("}\n");
    raw_files.insert("crates/alpha/src/capture_like.rs".to_string(), prod_clean);

    // 3. 1,380-line pure stateless catalog (`0` `&mut self`) -> CertifiedStatelessOrBorderlineSound
    let stateless_catalog = (0..1380)
        .map(|i| format!("pub const COEFF_{i}: f64 = {i}.0;"))
        .collect::<Vec<_>>()
        .join("\n");
    raw_files.insert(
        "crates/alpha/src/stateless_table.rs".to_string(),
        stateless_catalog,
    );

    // 4. 1,460-line stateful engine (`&mut self` > 0, `prod_lines > 1320`) -> TrueStatefulMonolith!
    let mut stateful = String::from(
        "pub struct CoreEngine { state: f64 }\nimpl CoreEngine {\n    pub fn tick(&mut self, v: f64) -> f64 { self.state += v; self.state }\n}\n",
    );
    for i in 0..340 {
        stateful.push_str(&format!(
            "pub fn stateless_helper_{i}(x: f64) -> f64 {{\n    let y = x + {i}.0;\n    y * 0.5\n}}\n"
        ));
    }
    raw_files.insert(
        "crates/alpha/src/stateful_monolith.rs".to_string(),
        stateful.clone(),
    );

    let rep = analyze_workspace_structural_shoring(&raw_files, &[], 1200, true);
    assert_eq!(rep.certified_over_ceiling_files.len(), 3);
    assert_eq!(rep.red_tagged_stateful_monoliths.len(), 1);
    let red = &rep.red_tagged_stateful_monoliths[0];
    assert_eq!(red.rel_path, "crates/alpha/src/stateful_monolith.rs");
    assert_eq!(red.tier, StructuralTier::TrueStatefulMonolith);
    assert!(red.outside_in_blueprint_hint.contains("Step B"));

    // Verify Shopkeeper v1.0 and MasterLedger v1.0 count ONLY the 1 TrueStatefulMonolith!
    let line_counts: BTreeMap<String, usize> = raw_files
        .iter()
        .map(|(k, v)| (k.clone(), v.lines().count()))
        .collect();
    let plan =
        plan_shopkeeper_upkeep_shift_v10(&[], &line_counts, 1200, 0, 0, 0, 0, &[], Some(&rep));
    assert_eq!(plan.total_monoliths_in_backlog, 1);
    assert_eq!(
        plan.single_chunk_peel.as_ref().unwrap().target_file,
        "crates/alpha/src/stateful_monolith.rs"
    );

    // Doorway SHA-256 lock verification
    let room = rep
        .green_shored_rooms
        .iter()
        .find(|r| r.rel_path == "crates/alpha/src/stateful_monolith.rs")
        .unwrap();
    assert!(verify_shored_room_doorway_intact(&stateful, room, room.end_line_1based).is_ok());
    let breached_upper = stateful.replacen("state: f64", "state: f32", 1);
    assert!(
        verify_shored_room_doorway_intact(&breached_upper, room, room.end_line_1based).is_err()
    );
    let _ = compute_room_doorway_digests(&stateful, 1, 10);

    // Persist SHORED_ROOMS.json & XRAY_BLUEPRINTS.json to a temp workspace
    let tmp = env::temp_dir().join(format!("craftrig_v10_shoring_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let (cert_cnt, red_cnt) = write_shored_rooms_and_xray_blueprints(&tmp, &rep).unwrap();
    assert_eq!((cert_cnt, red_cnt), (3, 1));
    assert!(tmp.join("craft-rig/SHORED_ROOMS.json").is_file());
    assert!(tmp.join("craft-rig/XRAY_BLUEPRINTS.json").is_file());

    let master_v10 = compute_master_completion_report_v10(
        &MasterLedgerInputs {
            repo_root: &tmp,
            workspace_line_counts: &line_counts,
            soft_warn_lines: 1200,
            grandfathered_budgets: &BTreeMap::new(),
            active_open_tickets: 0,
            unread_400l_rooms: 0,
            discipline_and_ui_violations: 0,
            dead_code_candidates: 0,
            hardened_done: 4,
            hardened_total: 4,
            next_unhardened_crate: None,
            unverified_seal_reason: None,
            deferred_gui_count: 0,
            recently_peeled_files: &[],
        },
        &[],
        &[],
        Some(&rep),
    );
    assert_eq!(master_v10.certified_shored_over_ceiling_count, 3);
    assert_eq!(master_v10.oversized_files.len(), 1);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn v10_dynamic_manifest_package_resolver_and_one_strike_bailout_hold() {
    let tmp = env::temp_dir().join(format!("craftrig_v10_pkgres_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("crates/audio-kernel/src")).unwrap();
    fs::create_dir_all(tmp.join("apps/studio-shell/src")).unwrap();

    fs::write(
        tmp.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/audio-kernel\"]\nexclude = [\"apps/studio-shell\"]\n",
    )
    .unwrap();
    fs::write(
        tmp.join("crates/audio-kernel/Cargo.toml"),
        "[package]\nname = \"audio-kernel\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    fs::write(
        tmp.join("crates/audio-kernel/src/lib.rs"),
        "pub fn process_frame(v: f32) -> f32 { v }\n",
    )
    .unwrap();
    fs::write(
        tmp.join("apps/studio-shell/Cargo.toml"),
        "[package]\nname = \"studio-shell\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    fs::write(tmp.join("apps/studio-shell/src/main.rs"), "fn main() {}\n").unwrap();

    let cfg = CraftRigRepoConfig {
        scan_roots: vec!["crates".to_string(), "apps".to_string()],
        required_compile_manifests: vec![
            "Cargo.toml".to_string(),
            "apps/studio-shell/Cargo.toml".to_string(),
        ],
        ..CraftRigRepoConfig::default()
    };

    let (m1, p1) =
        resolve_owning_manifest_and_package_for_file(&tmp, "crates/audio-kernel/src/lib.rs", &cfg);
    assert_eq!(m1, "Cargo.toml");
    assert_eq!(p1.as_deref(), Some("audio-kernel"));

    let (m2, p2) =
        resolve_owning_manifest_and_package_for_file(&tmp, "apps/studio-shell/src/main.rs", &cfg);
    assert_eq!(m2, "apps/studio-shell/Cargo.toml");
    assert_eq!(p2.as_deref(), Some("studio-shell"));

    // Station 3 (`Neon`) gets outside-the-wall stress test on `crates/audio-kernel`, NEVER `src/`.
    let (s3_unit, _) = select_work_unit_for_station(
        &tmp,
        &cfg,
        StationRole::Station3OutsideWallStressTester,
        &BTreeSet::new(),
    )
    .unwrap();
    assert!(matches!(
        s3_unit,
        AutopilotWorkUnit::Station3OutsideWallStressTest { .. }
    ));
    assert_eq!(s3_unit.max_attempts_allowed(), 1);

    // One-Strike Shopkeeper Bailout: monolith peels strictly cap at 1 attempt under Station 4!
    let peel_unit = AutopilotWorkUnit::ShopkeeperSpokePeel {
        peel: SingleChunkPeelAssignment {
            target_file: "crates/audio-kernel/src/big.rs".to_string(),
            current_lines: 1450,
            current_budget_ceiling: 1450,
            peel_lines_min: 200,
            peel_lines_max: 350,
            recommended_new_budget_ceiling: 1190,
        },
        tracked_in_budgets: true,
        outside_in_blueprint: "Step A".to_string(),
    };
    assert_eq!(peel_unit.max_attempts_allowed(), 1);
    assert_eq!(
        peel_unit.required_station(),
        StationRole::Station4MasterArchitectSurgeon
    );

    let _ = fs::remove_dir_all(&tmp);
}
