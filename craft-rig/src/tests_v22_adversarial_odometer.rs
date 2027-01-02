// SPDX-License-Identifier: MIT OR Apache-2.0
#![allow(clippy::unwrap_used, clippy::expect_used)]
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Laws 25 & 26 Unit Tests: Zero-Self-Grading Odometer, Untested `pub fn`
//! Census, Multi-Crate Ring-1 `.rlib` `/tmp` Smoke-Alarm Runner, and Three-Ring Triage.

use crate::adversarial_smoke_and_odometer::{
    ODOMETER_CYCLE_LEDGER_REL, OdometerCycleLedger, load_or_seed_odometer_ledger,
    render_dry_three_stage_odometer_card, resolve_crate_dir_rel, resolve_crate_name_for_path,
    run_scratch_mutation_smoke_alarm, save_odometer_ledger,
    scan_workspace_untested_pub_fn_blind_spots,
};
use crate::pre_ingest_cartridge::{
    CartridgeRole, DEFAULT_MAX_CARTRIDGE_BYTES, DEFAULT_MAX_SPINE_BYTES,
    classify_and_measure_cartridge,
};
use crate::three_ring_fast_lane::{
    CrateDependencyRing, ShellFunctionBucket, analyze_three_ring_workspace,
    classify_function_for_three_ring_triage,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;

#[test]
fn law25_and_law26_cartridges_obey_24kib_attention_page_and_zero_brand_leakage() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    for fname in [
        "adversarial_smoke_and_odometer.rs",
        "three_ring_fast_lane.rs",
    ] {
        let raw = fs::read_to_string(manifest_dir.join("src").join(fname)).expect("read cartridge");
        let metrics = classify_and_measure_cartridge(
            fname,
            &raw,
            DEFAULT_MAX_CARTRIDGE_BYTES,
            DEFAULT_MAX_SPINE_BYTES,
            1200,
        );
        assert!(
            metrics.prod_bytes <= DEFAULT_MAX_CARTRIDGE_BYTES,
            "{fname} exceeded 24,576 B ({} B)",
            metrics.prod_bytes
        );
        assert_ne!(metrics.role, CartridgeRole::MixedRoleViolation);
        let lower = raw.to_ascii_lowercase();
        for forbidden in [["vectra", "craft"].concat(), ["spectra", "craft"].concat()] {
            assert!(!lower.contains(&forbidden), "{fname} leaked {forbidden}");
        }
    }
}

#[test]
fn law25_resolves_crate_names_from_rs_file_paths_and_scans_untested_pub_fns() {
    assert_eq!(
        resolve_crate_name_for_path("crates/audio-rec/src/session_and_wav.rs"),
        "audio-rec"
    );
    assert_eq!(
        resolve_crate_name_for_path("apps/desktop-shell/src/io_outcomes.rs"),
        "desktop-shell"
    );
    assert_eq!(
        resolve_crate_name_for_path("mono-engine/src/plugin_host.rs"),
        "mono-engine"
    );

    let mut raw_files = BTreeMap::new();
    raw_files.insert(
        "crates/demo/src/dsp.rs".to_string(),
        "pub fn tested_limiter_gain(x: f32) -> f32 { x }\npub fn dark_untested_clickwrap_gate(v: u32) -> bool { v > 0 }\n#[cfg(test)]\nmod tests {\n  use super::*;\n  #[test]\n  fn check_limiter() { assert_eq!(tested_limiter_gain(0.5), 0.5); }\n}\n".to_string(),
    );
    let rep = scan_workspace_untested_pub_fn_blind_spots(&raw_files);
    assert_eq!(rep.total_production_modules, 1);
    assert_eq!(rep.total_pub_fns, 2);
    assert_eq!(rep.tested_pub_fns, 1);
    assert_eq!(rep.untested_pub_fns, 1);
    assert_eq!(
        rep.modules_with_blind_spots[0].untested_pub_fns,
        vec!["dark_untested_clickwrap_gate".to_string()]
    );
}

#[test]
fn law25_and_law26_multi_crate_ring1_rlib_smoke_alarm_runs_without_touching_repo() {
    let tmp = env::temp_dir().join("craftrig_law26_multicrate_salt_mine_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("crates/core-math/src")).unwrap();
    fs::create_dir_all(tmp.join("crates/stage-gate/src")).unwrap();

    fs::write(
        tmp.join("crates/core-math/Cargo.toml"),
        "[package]\nname = \"core-math\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n",
    )
    .unwrap();
    fs::write(
        tmp.join("crates/core-math/src/lib.rs"),
        "pub fn non_zero_tag(m: u32) -> bool { m + 1 > 0 }\n",
    )
    .unwrap();

    let stage_toml = "[package]\nname = \"stage-gate\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\ncore-math.workspace = true\n";
    let stage_lib = "pub fn guarded_gate(m: u32) -> bool {\n    if m >= 60 {\n        return false;\n    }\n    core_math::non_zero_tag(m)\n}\n\npub fn unguarded_slack(avail: usize, cap: usize) -> bool {\n    if avail < cap - 1 {\n        return true;\n    }\n    false\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn checks_exact_boundary() {\n        assert!(guarded_gate(59));\n        assert!(!guarded_gate(60));\n    }\n}\n";
    fs::write(tmp.join("crates/stage-gate/Cargo.toml"), stage_toml).unwrap();
    fs::write(tmp.join("crates/stage-gate/src/lib.rs"), stage_lib).unwrap();

    assert_eq!(
        resolve_crate_dir_rel(&tmp, "stage-gate").as_deref(),
        Some("crates/stage-gate")
    );
    let smoke = run_scratch_mutation_smoke_alarm(&tmp, "crates/stage-gate", 8).unwrap();
    assert!(smoke.baseline_passed);
    assert!(smoke.mutations_salted >= 2);
    assert!(smoke.mutations_caught >= 1);
    assert!(
        smoke
            .surviving_blind_spots
            .iter()
            .any(|s| s.contains("src/lib.rs:L9"))
    );
    assert_eq!(
        fs::read_to_string(tmp.join("crates/stage-gate/src/lib.rs")).unwrap(),
        stage_lib
    );

    let ledger = OdometerCycleLedger {
        cycle_number: 1,
        active_stage: "STAGE_2_BREAKER_SMOKE_AND_TORTURE".to_string(),
        last_smoke_crate: smoke.crate_name.clone(),
        last_smoke_salted: smoke.mutations_salted,
        last_smoke_caught: smoke.mutations_caught,
        last_smoke_survivors: smoke.surviving_blind_spots.len(),
        bugs_fixed_this_cycle: 2,
        last_leg_note: "Finished stage-gate smoke check.".to_string(),
    };
    save_odometer_ledger(&tmp, &ledger).unwrap();
    assert!(tmp.join(ODOMETER_CYCLE_LEDGER_REL).is_file());
    let loaded = load_or_seed_odometer_ledger(&tmp);
    let blind = scan_workspace_untested_pub_fn_blind_spots(&BTreeMap::new());
    let card = render_dry_three_stage_odometer_card(&loaded, &blind, 6, 316, 0);
    assert!(card.contains("ZERO SELF-GRADING"));
    assert!(card.contains("Completed this leg. Run next leg when ready?"));
    assert!(!card.contains("CLEAN ENGINE BASELINE RESTORED"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn law26_three_ring_triage_skips_thin_repaint_wires_pins_wiring_bridges_and_ranks_stranded_kernels()
{
    let pins = vec!["export_by_tier(".to_string()];
    assert_eq!(
        classify_function_for_three_ring_triage(
            "pub fn step_idx(&mut self) {\n  self.idx += 1;\n  self.request_repaint();\n}",
            4,
            &pins
        ),
        ShellFunctionBucket::ShellNativePaintOrThinWire
    );
    let pinned_body = "pub fn bridge_export(buf: &[f32]) -> Vec<u8> {\n  let a = buf.len();\n  let b = a + 1;\n  let c = b * 2;\n  let d = c.saturating_sub(1);\n  let e = d.max(1);\n  let f = e + 2;\n  let g = f + 3;\n  let h = g + 4;\n  let i = h + 5;\n  let j = i + 6;\n  let k = j + 7;\n  let m = k + 8;\n  export_by_tier(m)\n}";
    assert_eq!(
        classify_function_for_three_ring_triage(pinned_body, 15, &pins),
        ShellFunctionBucket::WiringPinnedInPlace
    );
    let pure_body = "pub fn decode_riff_pcm(bytes: &[u8]) -> Result<Vec<f32>, String> {\n  if bytes.len() < 44 {\n    return Err(String::from(\"short\"));\n  }\n  let mut out = Vec::new();\n  let mut idx = 0usize;\n  while idx + 2 <= bytes.len() {\n    let s = i16::from_le_bytes([bytes[idx], bytes[idx + 1]]);\n    out.push(f32::from(s) / 32768.0);\n    idx += 2;\n  }\n  if out.is_empty() {\n    return Err(String::from(\"empty\"));\n  }\n  Ok(out)\n}";
    assert_eq!(
        classify_function_for_three_ring_triage(pure_body, 16, &pins),
        ShellFunctionBucket::StrandedPureKernel
    );

    let tmp = env::temp_dir().join("craftrig_law26_three_ring_topology_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("crates/pure-dsp/src")).unwrap();
    fs::create_dir_all(tmp.join("crates/headless-io/src")).unwrap();
    fs::create_dir_all(tmp.join("apps/studio-shell/src")).unwrap();
    fs::write(
        tmp.join("crates/pure-dsp/Cargo.toml"),
        "[package]\nname = \"pure-dsp\"\nversion = \"0.1.0\"\n[dependencies]\n",
    )
    .unwrap();
    fs::write(
        tmp.join("crates/headless-io/Cargo.toml"),
        "[package]\nname = \"headless-io\"\nversion = \"0.1.0\"\n[dependencies]\npure-dsp.workspace = true\ncraft-atomic.workspace = true\n",
    )
    .unwrap();
    fs::write(
        tmp.join("apps/studio-shell/Cargo.toml"),
        "[package]\nname = \"studio-shell\"\nversion = \"0.1.0\"\n[dependencies]\negui = \"0.36\"\nheadless-io = { path = \"../../crates/headless-io\" }\n",
    )
    .unwrap();

    let mut raw = BTreeMap::new();
    raw.insert(
        "apps/studio-shell/src/panel.rs".to_string(),
        format!("pub fn click_wire(&mut self) {{ self.request_repaint(); }}\n{pure_body}\n"),
    );
    let rep = analyze_three_ring_workspace(&tmp, &raw);
    assert!(rep.ui_leaks.is_empty());
    assert!(
        rep.crates
            .iter()
            .any(|c| c.pkg_name == "pure-dsp"
                && c.ring == CrateDependencyRing::Ring1ZeroExternalDeps)
    );
    assert!(rep.crates.iter().any(
        |c| c.pkg_name == "headless-io" && c.ring == CrateDependencyRing::Ring2HeadlessAdapters
    ));
    assert!(
        rep.crates
            .iter()
            .any(|c| c.pkg_name == "studio-shell"
                && c.ring == CrateDependencyRing::Ring3NativeUiShell)
    );
    assert_eq!(rep.thin_wires, 1);
    assert_eq!(rep.stranded_kernels.len(), 1);
    assert_eq!(rep.stranded_kernels[0].fn_name, "decode_riff_pcm");

    let _ = fs::remove_dir_all(&tmp);
}
