// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit and adversarial verification tests for `crates/vx-qa/src/baseline_repeatability.rs`.

use super::baseline_repeatability_probes::{cents_error, pearson_r, rms_envelope};
use super::*;

struct NoopBackend;

impl RepeatabilityBackend for NoopBackend {
    fn run_determinism_triple(
        &self,
        _samples: &[f32],
        _rate: u32,
        _source: &SourceEntry,
    ) -> Result<DeterminismTripleResult> {
        Err("NoopBackend does not execute Stage-1 synthesis".into())
    }

    fn read_mono_wav(&self, _path: &Path) -> Result<(u32, Vec<f32>)> {
        Err("NoopBackend does not read WAVs".into())
    }

    fn write_dry_wav_sha256(&self, _path: &Path, _rate: u32, _samples: &[f32]) -> Result<String> {
        Err("NoopBackend does not write WAVs".into())
    }
}

struct StubPassBackend;

impl RepeatabilityBackend for StubPassBackend {
    fn run_determinism_triple(
        &self,
        samples: &[f32],
        rate: u32,
        _source: &SourceEntry,
    ) -> Result<DeterminismTripleResult> {
        let dur_s = samples.len() as f64 / f64::from(rate.max(1));
        let note = Note {
            string_id: Some(0),
            re_picks: None,
            start: 0.10,
            end: dur_s.max(0.50),
            hz: vec![65.4064, 65.4064],
            level_steps: vec![0.25, 0.25],
            _accent: None,
            shape: vx_reperform::reperform::Shape {
                mode_weights: BTreeMap::new(),
                decay_per_second: BTreeMap::new(),
                unpitched_transient: false,
            },
        };
        Ok(DeterminismTripleResult {
            notes: vec![note],
            voice_frames: None,
            dry1: samples.to_vec(),
            cues_sha256_run1: "a".repeat(64),
            cues_sha256_run2: "a".repeat(64),
            cues_sha256_v04: "a".repeat(64),
            dry_pcm_sha256_run1: "b".repeat(64),
            dry_pcm_sha256_run2: "b".repeat(64),
            dry_pcm_sha256_v04: "b".repeat(64),
        })
    }

    fn read_mono_wav(&self, _path: &Path) -> Result<(u32, Vec<f32>)> {
        Ok((44_100, vec![0.1_f32; 44_100]))
    }

    fn write_dry_wav_sha256(&self, _path: &Path, _rate: u32, _samples: &[f32]) -> Result<String> {
        Ok("c".repeat(64))
    }
}

fn workspace_manifest_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../vectracraft-mono/source-qualification/baseline-repeatability-v1.json")
}

#[test]
fn manifest_loads_eight_verified_slots_and_separates_pending_s6() {
    let m = load_manifest(&workspace_manifest_path()).expect("valid baseline manifest");
    assert_eq!(m.verified_slot_count, 8);
    assert_eq!(m.verified_fixture_count, 40);
    assert_eq!(m.verified_passed_fixture_count, 40);
    assert_eq!(m.slots.len(), 8);
    assert_eq!(m.pending_slots.len(), 1);
    assert_eq!(m.pending_slots[0].slot_id, "CSB-S6-ROOM-MIKED-TEMPLATE");
    assert_eq!(m.pending_slots[0].status, "pending_not_verified");
    assert_eq!(m.pending_slots[0].verification_status, "NOT_RUN");
}

#[test]
fn manifest_validator_rejects_pending_slot_claiming_pass() {
    let mut m = load_manifest(&workspace_manifest_path()).expect("valid baseline manifest");
    m.pending_slots[0].verification_status = "PASS".into();
    let err = validate_manifest(&m).expect_err("pending PASS must be rejected");
    assert!(err.to_string().contains("must not claim PASS"));
}

#[test]
fn unknown_slot_returns_clear_error() {
    let err = run_repeat_baseline_with_backend(
        &workspace_manifest_path(),
        "NO-SUCH-SLOT",
        None,
        &NoopBackend,
    )
    .expect_err("unknown slot must fail");
    assert!(err.to_string().contains("Unknown baseline slot"));
}

#[test]
fn pending_s6_slot_reports_not_run_and_never_passes() {
    let rep = run_repeat_baseline_with_backend(
        &workspace_manifest_path(),
        "CSB-S6-ROOM-MIKED-TEMPLATE",
        None,
        &NoopBackend,
    )
    .expect("pending slot report");
    assert_eq!(rep.overall_status, "NOT_RUN");
    assert_eq!(rep.verified_slots_checked, 0);
    assert_eq!(rep.pending_slots_reported, 1);
    assert_eq!(rep.slot_results[0].overall_status, "NOT_RUN");
}

#[test]
fn all_eight_deterministic_probes_synthesize_finite_non_silent_audio() {
    let m = load_manifest(&workspace_manifest_path()).expect("valid baseline manifest");
    for slot in &m.slots {
        let probe = build_probe(&slot.deterministic_probe_id)
            .unwrap_or_else(|e| panic!("probe {} failed: {e}", slot.deterministic_probe_id));
        assert!(probe.rate >= 16_000);
        assert!(!probe.samples.is_empty());
        assert!(probe.samples.iter().all(|v| v.is_finite()));
        let peak = probe
            .samples
            .iter()
            .fold(0.0_f32, |acc, &v| acc.max(v.abs()));
        assert!(
            peak > 1.0e-4,
            "probe {} was silent",
            slot.deterministic_probe_id
        );
        let _ =
            catalog_source_by_id(probe.catalog_source_id).expect("catalog source id must resolve");
    }
}

#[test]
fn adversarial_baseline_repeatability_guards_nan_cents_pearson_and_manifest_overflow() {
    let c_nan = cents_error(f64::NAN, 535.0);
    assert!(
        c_nan.is_infinite() && c_nan.is_sign_positive(),
        "cents_error(NaN, 535.0) must be +Inf, got {c_nan}"
    );
    assert!(c_nan.abs() > 35.0);

    let r_nan = pearson_r(&[f64::NAN, 1.0, 2.0], &[1.0, 2.0, 3.0]);
    assert!(
        r_nan.is_finite() && r_nan < 0.90,
        "pearson_r leaked {r_nan}"
    );

    let mut m = load_manifest(&workspace_manifest_path()).expect("valid baseline manifest");
    m.slots[0].passed_fixture_count = m.slots[0].fixture_count + 1;
    assert!(
        validate_manifest(&m).is_err(),
        "passed_fixture_count > fixture_count must be rejected"
    );

    let mut m_ovf = load_manifest(&workspace_manifest_path()).expect("valid baseline manifest");
    m_ovf.slots[0].fixture_count = usize::MAX;
    m_ovf.slots[0].passed_fixture_count = usize::MAX;
    assert!(
        validate_manifest(&m_ovf).is_err(),
        "usize::MAX fixture_count overflow must be rejected"
    );

    assert!(rms_envelope(&[0.25_f32; 32], 0, 32, 0).is_empty());
    let env_clean = rms_envelope(&[f32::NAN, 0.5, f32::INFINITY, -0.5], 0, 4, 2);
    assert_eq!(env_clean.len(), 2);
    assert!(env_clean.iter().all(|v| v.is_finite() && *v >= 0.0));
}

#[test]
fn corpus_symlink_cycle_terminates_and_missing_contract_or_report_fails() {
    let dir = std::env::temp_dir().join(format!("vx-qa-repeat-symlink-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let corpus_dir = dir.join("corpus");
    std::fs::create_dir_all(&corpus_dir).unwrap();
    #[cfg(unix)]
    {
        let loop_link = corpus_dir.join("cycle_back");
        std::os::unix::fs::symlink(&corpus_dir, &loop_link).unwrap();
    }
    let indexed = index_corpus_wavs(&corpus_dir).expect("symlink loop must terminate cleanly");
    assert!(indexed.is_empty());

    let mut m = load_manifest(&workspace_manifest_path()).expect("valid baseline manifest");
    let cello_slot = m
        .slots
        .iter()
        .find(|s| s.deterministic_probe_id == "bowed_low_cello_and_contrabass_attack")
        .cloned()
        .expect("cello slot present");
    m.slots = vec![cello_slot];
    m.verified_slot_count = 1;
    m.verified_fixture_count = m.slots[0].fixture_count;
    m.verified_passed_fixture_count = m.slots[0].passed_fixture_count;

    // 1. Missing frozen contract must force overall_status == "FAIL"
    let mut m_missing_contract = m.clone();
    m_missing_contract.frozen_contracts.insert(
        "deleted_contract".to_string(),
        FrozenContractRef {
            path: dir
                .join("does-not-exist-contract.json")
                .display()
                .to_string(),
            sha256: "0".repeat(64),
        },
    );
    let manifest_file_a = dir.join("manifest_missing_contract.json");
    std::fs::write(
        &manifest_file_a,
        serde_json::to_string_pretty(&m_missing_contract).unwrap(),
    )
    .unwrap();
    let rep_a = run_repeat_baseline_with_backend(
        &manifest_file_a,
        "CSB-S6-ROOM-MIKED-TEMPLATE",
        Some(&corpus_dir),
        &NoopBackend,
    )
    .expect("missing contract report");
    assert_eq!(rep_a.overall_status, "FAIL");

    // 2. Missing slot report file ("MISSING") must force slot_ok = false and overall_status == "FAIL"
    let mut m_missing_report = m;
    for cref in m_missing_report.frozen_contracts.values_mut() {
        let resolved = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(&cref.path);
        cref.path = resolved.display().to_string();
    }
    m_missing_report.slots[0].report_path =
        dir.join("missing-slot-report.json").display().to_string();
    let manifest_file_b = dir.join("manifest_missing_report.json");
    std::fs::write(
        &manifest_file_b,
        serde_json::to_string_pretty(&m_missing_report).unwrap(),
    )
    .unwrap();
    let slot_id = m_missing_report.slots[0].slot_id.clone();
    let rep_b = run_repeat_baseline_with_backend(
        &manifest_file_b,
        &slot_id,
        Some(&corpus_dir),
        &StubPassBackend,
    )
    .expect("missing slot report run");
    assert_eq!(rep_b.slot_results[0].report_integrity_status, "MISSING");
    assert_eq!(rep_b.slot_results[0].overall_status, "FAIL");
    assert_eq!(rep_b.overall_status, "FAIL");

    let _ = std::fs::remove_dir_all(&dir);
}
