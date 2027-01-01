// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

use super::*;

struct PanicBackend;

impl QualificationBackend for PanicBackend {
    fn analyze_and_render_case(
        &self,
        _samples: &[f32],
        _rate: u32,
        _source_idx: usize,
        _source_entry: &SourceEntry,
        _sources: &[SourceEntry],
        _mics: &[MicEntry],
        _surfaces: &[SurfaceEntry],
        _voicing: &VoicingControls,
        _check_stage2_to_5_bypass: bool,
    ) -> Result<CaseRenderOutcome> {
        Err("backend must not be called for blocked cases".into())
    }

    fn run_legacy_vs_current_routing(
        &self,
        _samples: &[f32],
        _rate: u32,
        _source_entry: &SourceEntry,
        _source_cap: SourceAnalysisCapability,
        _voicing: &VoicingControls,
    ) -> Result<RoutingComparisonOutcome> {
        Err("backend must not be called in pure unit test".into())
    }
}

fn qual_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vectracraft-mono/source-qualification")
}

#[test]
fn coverage_matrix_matches_138_source_catalog_ids() {
    let matrix_path = qual_dir().join("coverage-matrix.json");
    let val: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(matrix_path).expect("read matrix"))
            .expect("parse matrix");
    let rows = val["rows"].as_array().expect("rows array");
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    assert_eq!(rows.len(), sources.len());
    for (row, src) in rows.iter().zip(sources.iter()) {
        assert_eq!(row["catalog_id"].as_str(), Some(src.id.as_str()));
        assert_eq!(row["human_review_status"].as_str(), Some("NOT RUN"));
    }
}

#[test]
fn r09_all_manifest_catalog_ids_resolve_in_source_catalog() {
    let manifest_path = qual_dir().join("manifest.json");
    let manifest: QualificationManifest =
        serde_json::from_str(&std::fs::read_to_string(manifest_path).expect("read manifest"))
            .expect("parse manifest");
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    for case in &manifest.cases {
        assert!(
            find_catalog_source(&sources, &case.source_catalog_id).is_some(),
            "Manifest case '{}' references missing catalog ID '{}'",
            case.case_id,
            case.source_catalog_id
        );
    }
}

#[test]
fn f14_stereo_wav_with_expected_channels_2_is_unconditionally_blocked() {
    let dir = std::env::temp_dir().join(format!("vx-qa-qual-f14-stereo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let stereo_wav = dir.join("stereo_silence.wav");
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    {
        let mut w = hound::WavWriter::create(&stereo_wav, spec).unwrap();
        for _ in 0..(48_000 * 2) {
            w.write_sample(0.0_f32).unwrap();
        }
        w.finalize().unwrap();
    }
    let case = FixtureCase {
        case_id: "f14_stereo_silence_probe".to_string(),
        source_catalog_id:
            "strings___plucked_&_fretted_electric_guitar__clean_1x12_open_back_combo_".to_string(),
        display_family: "Electric Guitar".to_string(),
        provenance_class: "real_recording".to_string(),
        partition: "control".to_string(),
        performance_group: "stereo_reject".to_string(),
        required_capabilities: vec!["deterministic_dry_render".to_string()],
        dataset: None,
        source_url: None,
        asset_identifier: None,
        attribution: None,
        license: None,
        performer_identity: None,
        release_identifier: None,
        publisher_checksum: None,
        conversion_lineage: None,
        annotation_reference: None,
        annotation_sha256: None,
        upstream_original_sha256: None,
        local_wav_env_var: None,
        local_wav_path: Some(stereo_wav.display().to_string()),
        expected_wav_sha256: None,
        expected_sample_rate: Some(48_000),
        expected_channels: Some(2),
        expected_frame_count: Some(48_000),
        recording_specific_diagnostic_windows_s: Vec::new(),
        required_application_surfaces: vec!["cli".to_string()],
        expected_events: Vec::new(),
        notes: None,
    };
    let criteria: QualificationCriteria =
        serde_json::from_str(&std::fs::read_to_string(qual_dir().join("criteria.json")).unwrap())
            .unwrap();
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let mics = mic_catalog();
    let surfaces = surface_catalog();

    let res = evaluate_case(
        &PanicBackend,
        &case,
        &criteria,
        &sources,
        &mics,
        &surfaces,
        &dir,
        ScorerVersion::V2_0MultiPitchAndContour,
        PitchPlacementMode::Off,
    )
    .unwrap();
    assert_eq!(res.asset_provenance_status, "BLOCKED");
    assert_eq!(res.application_surface_status, "NOT RUN");
    assert_eq!(res.overall_automated_status, "BLOCKED");
    assert!(res.detail.contains("1-channel"));
    let _ = std::fs::remove_dir_all(&dir);
}

struct NanRenderBackend {
    cue_voiced_fraction: f64,
}

impl QualificationBackend for NanRenderBackend {
    fn analyze_and_render_case(
        &self,
        samples: &[f32],
        _rate: u32,
        _source_idx: usize,
        _source_entry: &SourceEntry,
        _sources: &[SourceEntry],
        _mics: &[MicEntry],
        _surfaces: &[SurfaceEntry],
        _voicing: &VoicingControls,
        _check_stage2_to_5_bypass: bool,
    ) -> Result<CaseRenderOutcome> {
        let mut dry = vec![0.0_f32; samples.len()];
        if !dry.is_empty() {
            dry[0] = f32::NAN;
        }
        Ok(CaseRenderOutcome {
            analyzer_used_label: "adversarial_nan_backend".to_string(),
            cues_json: "{}".to_string(),
            cue_sha: "0".repeat(64),
            cue_voiced_fraction: self.cue_voiced_fraction,
            cue_notes_count: 0,
            dry_a: dry.clone(),
            dry_b: dry,
            bypass_failures: Vec::new(),
        })
    }

    fn run_legacy_vs_current_routing(
        &self,
        _samples: &[f32],
        _rate: u32,
        _source_entry: &SourceEntry,
        _source_cap: SourceAnalysisCapability,
        _voicing: &VoicingControls,
    ) -> Result<RoutingComparisonOutcome> {
        Err("unused in adversarial test".into())
    }
}

#[test]
fn adversarial_campaign_blocks_nan_gate_bypasses_and_control_oom() {
    // 1. Synthetic control must reject out-of-range sample rates and OOM frame counts
    assert!(
        synthesize_builtin_control("builtin:ctrl_true_silence", 1_000_000, 1024).is_none(),
        "synthesize_builtin_control must reject >384 kHz sample rate"
    );
    assert!(
        synthesize_builtin_control("builtin:ctrl_true_silence", 48_000, 100_000_000_000).is_none(),
        "synthesize_builtin_control must reject absurd OOM frame count"
    );

    // 2. Silence case with NaN cue_voiced_fraction and NaN dry_a must FAIL musical and technical gates
    // even when require_all_samples_finite is toggled off (no NaN.max(0.0)==0.0 or NaN>1e-6==false bypass!)
    let dir = std::env::temp_dir().join(format!("vx-qa-qual-adv-nan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let case = FixtureCase {
        case_id: "adv_true_silence_nan".to_string(),
        source_catalog_id:
            "strings___plucked_&_fretted_electric_guitar__clean_1x12_open_back_combo_".to_string(),
        display_family: "Electric Guitar".to_string(),
        provenance_class: "synthetic_control".to_string(),
        partition: "control".to_string(),
        performance_group: "silence_nan_probe".to_string(),
        required_capabilities: vec![],
        dataset: None,
        source_url: None,
        asset_identifier: Some("builtin:ctrl_true_silence".to_string()),
        attribution: None,
        license: None,
        performer_identity: None,
        release_identifier: None,
        publisher_checksum: None,
        conversion_lineage: None,
        annotation_reference: None,
        annotation_sha256: None,
        upstream_original_sha256: None,
        local_wav_env_var: None,
        local_wav_path: None,
        expected_wav_sha256: None,
        expected_sample_rate: Some(48_000),
        expected_channels: Some(1),
        expected_frame_count: Some(4096),
        recording_specific_diagnostic_windows_s: Vec::new(),
        required_application_surfaces: vec!["cli".to_string()],
        expected_events: Vec::new(),
        notes: None,
    };
    let mut criteria: QualificationCriteria =
        serde_json::from_str(&std::fs::read_to_string(qual_dir().join("criteria.json")).unwrap())
            .unwrap();
    criteria.technical_gates.require_all_samples_finite = false;
    criteria.technical_gates.require_deterministic_repeat_render = false;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let mics = mic_catalog();
    let surfaces = surface_catalog();

    let res = evaluate_case(
        &NanRenderBackend {
            cue_voiced_fraction: f64::NAN,
        },
        &case,
        &criteria,
        &sources,
        &mics,
        &surfaces,
        &dir,
        ScorerVersion::V1_1Checkpoint6Mono,
        PitchPlacementMode::Off,
    )
    .unwrap();
    assert_eq!(
        res.musical_status, "FAIL",
        "NaN cue_voiced_fraction + NaN dry_rms bypassed silence musical gate: {:?}",
        res.detail
    );
    assert_eq!(
        res.technical_status, "FAIL",
        "NaN dry sample bypassed headroom gate: {:?}",
        res.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn historical_evaluator_rejects_duplicate_revisions_and_unknown_catalog_id_and_matrix_uses_desktop_native(
) {
    let matrix = build_coverage_matrix(&qual_dir().join("manifest.json"))
        .expect("build coverage matrix from authoritative catalog");
    let first_surfaces = &matrix["rows"][0]["application_surfaces"];
    assert_eq!(first_surfaces["desktop_native"].as_str(), Some("NOT RUN"));
    assert!(
        first_surfaces.get("desktop_gpui").is_none(),
        "retired desktop_gpui surface key must not appear in build_coverage_matrix"
    );

    let dir = std::env::temp_dir().join(format!("vx-qa-qual-hist-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let d1 = dir.join("rev_a");
    let d2 = dir.join("rev_b");
    std::fs::create_dir_all(&d1).unwrap();
    std::fs::create_dir_all(&d2).unwrap();

    // 1. Duplicate revision label ("r1", d1), ("r1", d2) must fail
    let dup_err = evaluate_verified_historical_artifact_dirs(
        &qual_dir().join("manifest.json"),
        &qual_dir().join("criteria.json"),
        &[("r1".to_string(), d1.clone()), ("r1".to_string(), d2)],
        &dir.join("out_dup.json"),
    )
    .expect_err("duplicate revision labels must fail");
    assert!(dup_err
        .to_string()
        .contains("Duplicate historical revision label"));

    // 2. Unknown source_catalog_id in real_recording manifest must return explicit error instead of skipping
    let mut manifest: QualificationManifest =
        serde_json::from_str(&std::fs::read_to_string(qual_dir().join("manifest.json")).unwrap())
            .unwrap();
    let real_idx = manifest
        .cases
        .iter()
        .position(|c| c.provenance_class == "real_recording")
        .expect("real_recording case present");
    manifest.cases[real_idx].source_catalog_id = "nonexistent_catalog_source_xyz".to_string();
    let bad_manifest_path = dir.join("bad_manifest.json");
    std::fs::write(
        &bad_manifest_path,
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();
    let unk_err = evaluate_verified_historical_artifact_dirs(
        &bad_manifest_path,
        &qual_dir().join("criteria.json"),
        &[("r1".to_string(), d1)],
        &dir.join("out_unk.json"),
    )
    .expect_err("unknown source_catalog_id must fail");
    assert!(unk_err.to_string().contains("Unknown source_catalog_id"));

    let _ = std::fs::remove_dir_all(&dir);
}

struct FiniteSilentRenderBackend;

impl QualificationBackend for FiniteSilentRenderBackend {
    fn analyze_and_render_case(
        &self,
        samples: &[f32],
        _rate: u32,
        _source_idx: usize,
        _source_entry: &SourceEntry,
        _sources: &[SourceEntry],
        _mics: &[MicEntry],
        _surfaces: &[SurfaceEntry],
        _voicing: &VoicingControls,
        _check_stage2_to_5_bypass: bool,
    ) -> Result<CaseRenderOutcome> {
        let dry = vec![0.05_f32; samples.len()];
        Ok(CaseRenderOutcome {
            analyzer_used_label: "finite_silent_pitch_backend".to_string(),
            cues_json: "{}".to_string(),
            cue_sha: "1".repeat(64),
            cue_voiced_fraction: 0.0,
            cue_notes_count: 0,
            dry_a: dry.clone(),
            dry_b: dry,
            bypass_failures: Vec::new(),
        })
    }

    fn run_legacy_vs_current_routing(
        &self,
        _samples: &[f32],
        _rate: u32,
        _source_entry: &SourceEntry,
        _source_cap: SourceAnalysisCapability,
        _voicing: &VoicingControls,
    ) -> Result<RoutingComparisonOutcome> {
        Err("unused in musical target threshold test".into())
    }
}

#[test]
fn evaluate_case_rejects_nan_musical_target_thresholds() {
    let dir = std::env::temp_dir().join(format!("vx-qa-qual-nan-thresh-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mono_wav = dir.join("mono_pitched_probe.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    {
        let mut w = hound::WavWriter::create(&mono_wav, spec).unwrap();
        for i in 0..9_600 {
            let t = i as f64 / 48_000.0;
            let sample = (0.20 * (std::f64::consts::TAU * 440.0 * t).sin()) as f32;
            w.write_sample(sample).unwrap();
        }
        w.finalize().unwrap();
    }
    let mut pitched_case = FixtureCase {
        case_id: "nan_threshold_pitched_probe".to_string(),
        source_catalog_id:
            "strings___plucked_&_fretted_electric_guitar__clean_1x12_open_back_combo_".to_string(),
        display_family: "Electric Guitar".to_string(),
        provenance_class: "real_recording".to_string(),
        partition: "control".to_string(),
        performance_group: "nan_threshold_probe".to_string(),
        required_capabilities: Vec::new(),
        dataset: None,
        source_url: None,
        asset_identifier: None,
        attribution: None,
        license: None,
        performer_identity: None,
        release_identifier: None,
        publisher_checksum: None,
        conversion_lineage: None,
        annotation_reference: None,
        annotation_sha256: None,
        upstream_original_sha256: None,
        local_wav_env_var: None,
        local_wav_path: Some(mono_wav.display().to_string()),
        expected_wav_sha256: None,
        expected_sample_rate: Some(48_000),
        expected_channels: Some(1),
        expected_frame_count: Some(9_600),
        recording_specific_diagnostic_windows_s: Vec::new(),
        required_application_surfaces: vec!["cli".to_string()],
        expected_events: vec![ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.02,
            offset_s: 0.14,
            hz: Some(440.0),
        }],
        notes: None,
    };

    let mut criteria: QualificationCriteria =
        serde_json::from_str(&std::fs::read_to_string(qual_dir().join("criteria.json")).unwrap())
            .unwrap();
    criteria.musical_targets.pitched_notes.min_precision = f64::NAN;
    criteria.musical_targets.pitched_notes.min_recall = f64::NAN;
    criteria
        .musical_targets
        .continuous_voiced_pitch
        .min_frame_accuracy_within_cents = f64::NAN;
    criteria
        .musical_targets
        .continuous_voiced_pitch
        .max_raw_octave_error_rate = f64::NAN;
    criteria
        .musical_targets
        .false_voicing
        .max_false_voicing_unvoiced_rate = f64::NAN;

    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let mics = mic_catalog();
    let surfaces = surface_catalog();

    let pitched_res = evaluate_case(
        &FiniteSilentRenderBackend,
        &pitched_case,
        &criteria,
        &sources,
        &mics,
        &surfaces,
        &dir,
        ScorerVersion::V2_1PitchCoverage,
        PitchPlacementMode::Off,
    )
    .unwrap();
    assert_eq!(pitched_res.musical_status, "FAIL");
    assert_eq!(pitched_res.overall_automated_status, "FAIL");

    pitched_case.case_id = "nan_threshold_unpitched_probe".to_string();
    pitched_case.expected_events = vec![ExpectedEvent {
        kind: "unpitched".to_string(),
        onset_s: 0.03,
        offset_s: 0.08,
        hz: None,
    }];
    criteria.musical_targets.unpitched_hits.min_precision = f64::NAN;
    criteria.musical_targets.unpitched_hits.min_recall = f64::NAN;
    let unpitched_res = evaluate_case(
        &FiniteSilentRenderBackend,
        &pitched_case,
        &criteria,
        &sources,
        &mics,
        &surfaces,
        &dir,
        ScorerVersion::V2_1PitchCoverage,
        PitchPlacementMode::Off,
    )
    .unwrap();
    assert_eq!(unpitched_res.musical_status, "FAIL");
    assert_eq!(unpitched_res.overall_automated_status, "FAIL");

    let _ = std::fs::remove_dir_all(&dir);
}
