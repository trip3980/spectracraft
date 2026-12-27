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
    let dir = std::env::temp_dir().join(format!("vc-qa-qual-f14-stereo-{}", std::process::id()));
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
