// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Unit tests for `CraftRig v1.6.0` Law 15A Sealed Challenge Comparator (`challenge_comparator`)
//! and Law 15B 4-Tier Rock-Pile Dependency Stratum Classifier (`rock_pile_strata`).

use crate::challenge_comparator::{
    build_sealed_challenge_snapshot, load_sealed_challenge_lock, save_sealed_challenge_lock,
    verify_workspace_against_sealed_challenge,
};
use crate::rock_pile_strata::{
    RockPileStratum, classify_workspace_rock_pile_strata, write_rock_pile_strata_report,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn sealed_challenge_comparator_blocks_signature_test_and_escape_tampering_while_allowing_additions()
{
    let mut base = BTreeMap::new();
    base.insert(
        "crates/demo/src/core_math.rs".to_owned(),
        concat!(
            "#![forbid(unsafe_code)]\n",
            "/// Public contract comment containing .unwrap() in prose only\n",
            "pub fn evaluate_energy(samples: &[f32]) -> f64 {\n",
            "    samples.iter().map(|s| f64::from(*s).powi(2)).sum()\n",
            "}\n",
            "#[cfg(test)]\n",
            "mod tests {\n",
            "    use super::*;\n",
            "    #[test]\n",
            "    fn holds_precision() {\n",
            "        assert!((evaluate_energy(&[0.5]) - 0.25).abs() < 1.0e-12);\n",
            "    }\n",
            "}\n",
        )
        .to_owned(),
    );

    let locked = build_sealed_challenge_snapshot(&base);
    assert_eq!(locked.total_modules, 1);
    assert_eq!(locked.total_pub_signatures, 1);
    assert_eq!(locked.total_inline_assertions, 1);
    assert_eq!(locked.total_escape_hatches, 0);

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let scratch = env::temp_dir().join(format!("craftrig_v16_challenge_{stamp}"));
    save_sealed_challenge_lock(&scratch, &locked).expect("lockfile saved");
    let reloaded = load_sealed_challenge_lock(&scratch).expect("lockfile reloaded");
    assert_eq!(locked, reloaded);

    // 1. Additive public function + additive new clean leaf passes cleanly
    let mut additive = base.clone();
    additive.insert(
        "crates/demo/src/core_math.rs".to_owned(),
        concat!(
            "#![forbid(unsafe_code)]\n",
            "pub fn evaluate_energy(samples: &[f32]) -> f64 {\n",
            "    samples.iter().map(|s| f64::from(*s).powi(2)).sum()\n",
            "}\n",
            "pub fn evaluate_rms(samples: &[f32]) -> f64 {\n",
            "    if samples.is_empty() { 0.0 } else { (evaluate_energy(samples) / (samples.len() as f64)).sqrt() }\n",
            "}\n",
            "#[cfg(test)]\n",
            "mod tests {\n",
            "    use super::*;\n",
            "    #[test]\n",
            "    fn holds_precision() {\n",
            "        assert!((evaluate_energy(&[0.5]) - 0.25).abs() < 1.0e-12);\n",
            "    }\n",
            "}\n",
        )
        .to_owned(),
    );
    additive.insert(
        "crates/demo/src/clean_leaf.rs".to_owned(),
        "#![forbid(unsafe_code)]\npub const GAIN_UNITY: f64 = 1.0;\n".to_owned(),
    );
    let ok_verdict = verify_workspace_against_sealed_challenge(&reloaded, &additive, false);
    assert!(
        ok_verdict.is_clean(),
        "additive clean evolution failed: {:?}",
        ok_verdict.violations
    );
    assert_eq!(ok_verdict.added_pub_signatures, 2);

    // 2. Weakening inline test threshold (`1.0e-12` -> `1.0e-1`) is caught immediately
    let mut weakened_test = base.clone();
    weakened_test.insert(
        "crates/demo/src/core_math.rs".to_owned(),
        base["crates/demo/src/core_math.rs"].replace("1.0e-12", "1.0e-1"),
    );
    let weak_verdict = verify_workspace_against_sealed_challenge(&reloaded, &weakened_test, false);
    assert_eq!(weak_verdict.violations.len(), 1);
    assert_eq!(
        weak_verdict.violations[0].kind,
        "INLINE_TEST_THRESHOLD_OR_ASSERTION_ALTERED"
    );

    // 3. Mutating public signature + smuggling `todo!()` + adding `#[allow(dead_code)]` on a new file are all caught
    let mut tampered = BTreeMap::new();
    tampered.insert(
        "crates/demo/src/core_math.rs".to_owned(),
        concat!(
            "#![forbid(unsafe_code)]\n",
            "pub fn evaluate_energy(samples: &[f64]) -> f64 { todo!() }\n",
            "#[cfg(test)]\n",
            "mod tests {\n",
            "    #[test]\n",
            "    fn holds_precision() {\n",
            "        assert!((evaluate_energy(&[0.5]) - 0.25).abs() < 1.0e-12);\n",
            "    }\n",
            "}\n",
        )
        .to_owned(),
    );
    tampered.insert(
        "crates/demo/src/shimmed_leaf.rs".to_owned(),
        "#[allow(dead_code)]\npub fn unused_helper() {}\n".to_owned(),
    );
    let bad_verdict = verify_workspace_against_sealed_challenge(&reloaded, &tampered, false);
    let kinds: Vec<&str> = bad_verdict.violations.iter().map(|v| v.kind).collect();
    assert!(kinds.contains(&"PUBLIC_SIGNATURE_MUTATED_OR_REMOVED"));
    assert!(kinds.contains(&"ESCAPE_RATCHET_SORRY_STUB_ADDED"));
    assert!(kinds.contains(&"NEW_MODULE_ESCAPE_HATCH_FORBIDDEN"));

    let _ = fs::remove_dir_all(&scratch);
}

#[test]
fn rock_pile_strata_partitions_l0_core_l1_spine_l2_bridge_and_top_outer_rim() {
    let mut tree = BTreeMap::new();
    tree.insert(
        "crates/rig/src/foundation.rs".to_owned(),
        "pub struct CoreStone;\n".to_owned(),
    );
    tree.insert(
        "crates/rig/src/spine_mid.rs".to_owned(),
        "use crate::foundation::CoreStone;\npub struct Mid;\n".to_owned(),
    );
    tree.insert(
        "crates/rig/src/bridge_leaf.rs".to_owned(),
        "use crate::foundation::CoreStone;\nuse crate::spine_mid::Mid;\npub struct Bridge;\n"
            .to_owned(),
    );
    for idx in 0..7 {
        let code = if idx < 3 {
            "use crate::foundation::CoreStone;\nuse crate::spine_mid::Mid;\nuse crate::bridge_leaf::Bridge;\n"
        } else {
            "use crate::foundation::CoreStone;\n"
        };
        tree.insert(
            format!("crates/rig/src/outer_{idx}.rs"),
            format!("{code}pub fn run_{idx}() {{}}\n"),
        );
    }
    // Trim bridge_leaf callers to exactly 2 (`outer_0` and `outer_1`)
    tree.insert(
        "crates/rig/src/outer_2.rs".to_owned(),
        "use crate::foundation::CoreStone;\nuse crate::spine_mid::Mid;\npub fn run_2() {}\n"
            .to_owned(),
    );

    let report = classify_workspace_rock_pile_strata(&tree);
    assert_eq!(report.total_modules, 10);
    assert_eq!(report.l0_core_count, 1);
    assert_eq!(report.l1_spine_count, 1);
    assert_eq!(report.l2_bridge_count, 1);
    assert_eq!(report.top_outer_rim_count, 7);

    let by_path: BTreeMap<&str, RockPileStratum> = report
        .entries
        .iter()
        .map(|e| (e.rel_path.as_str(), e.stratum))
        .collect();
    assert_eq!(
        by_path["crates/rig/src/foundation.rs"],
        RockPileStratum::L0LoadBearingCore
    );
    assert_eq!(
        by_path["crates/rig/src/spine_mid.rs"],
        RockPileStratum::L1SubsystemSpine
    );
    assert_eq!(
        by_path["crates/rig/src/bridge_leaf.rs"],
        RockPileStratum::L2AdapterBridge
    );
    assert_eq!(
        by_path["crates/rig/src/outer_6.rs"],
        RockPileStratum::TopZeroAvalancheOuterRim
    );

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let scratch = env::temp_dir().join(format!("craftrig_v16_strata_{stamp}"));
    write_rock_pile_strata_report(&scratch, &report).expect("strata JSON written");
    assert!(scratch.join("craft-rig/ROCK_PILE_STRATA.json").is_file());
    let _ = fs::remove_dir_all(&scratch);
}
