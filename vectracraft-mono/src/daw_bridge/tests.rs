// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `daw_bridge`.
use super::*;
use crate::pipeline::AudioPipelineEngine;
use std::f64::consts::TAU;

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn test_tone(rate: u32, hz: f64, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|i| (0.3 * (TAU * hz * i as f64 / f64::from(rate)).sin()) as f32)
        .collect()
}

#[test]
fn all_editor_targets_export_valid_wavs_markers_and_engine_state() {
    let rate = 48_000_u32;
    let dry = test_tone(rate, 220.0, 2400);
    let final_take = test_tone(rate, 220.0, 2400);
    let mut engine = AudioPipelineEngine::new(rate).expect("engine init");
    engine.post_dry_config_mut().mic_enabled = true;
    let snapshot = engine.snapshot_state();

    let markers = vec![
        SessionMarker {
            name: "Note 01".into(),
            start_s: 0.01,
            duration_s: 0.02,
            kind: MarkerKind::Onset,
            comment: "A3 dry onset".into(),
        },
        SessionMarker {
            name: "Uncertain 01".into(),
            start_s: 0.035,
            duration_s: 0.0,
            kind: MarkerKind::UncertainFrame,
            comment: "Low confidence".into(),
        },
    ];

    let stems = vec![
        StemTrack {
            name: "Dry Take (Stage 1)",
            slug: "dry-take",
            samples: &dry,
        },
        StemTrack {
            name: "Final Take (Stages 3-5)",
            slug: "final-take",
            samples: &final_take,
        },
    ];

    let base_guard = TempDirGuard::new("vectracraft-daw-test");
    let base = base_guard.path();

    for target in EditorTarget::ALL {
        let out_dir = base.join(target.id());
        let req = InterchangeExportRequest {
            session_title: "Solo Guitar Test",
            sample_rate: rate,
            bit_depth: ExportBitDepth::Int24Tpdf,
            target,
            stems: &stems,
            markers: &markers,
            engine_state: Some(&snapshot),
            source_signature_note: Some("Solo guitar · Shure SM7 · 10x10x10 padded"),
        };
        let receipt = export_for_editor(&out_dir, &req).expect("interchange export");
        assert_eq!(receipt.target_id, target.id());
        assert_eq!(receipt.stem_count, 2);
        assert_eq!(receipt.marker_count, 2);
        assert!(!receipt.original_audio_opened);
        assert!(out_dir.join("interchange-receipt.json").is_file());
        let smf_raw = std::fs::read(out_dir.join("cues-markers.mid")).unwrap();
        assert!(smf_raw.starts_with(b"MThd"));
        let (smf_markers, smf_notes) = crate::report_export::inspect_smf_summary(&smf_raw).unwrap();
        assert_eq!(smf_markers, 2);
        assert_eq!(smf_notes, 1);

        // Verify EngineStateSnapshot round-trip from exported preset JSON.
        let state_raw = std::fs::read(out_dir.join("vectracraft-state.json")).unwrap();
        let mut restored = AudioPipelineEngine::new(rate).unwrap();
        restored.import_state_json(&state_raw).unwrap();
        assert!(restored.post_dry_config().mic_enabled);

        // Verify exported WAV files are readable lossless mono WAVs of exact length.
        let wav_rel = if target == EditorTarget::SoundCraft {
            "Audio Files/dry-take.wav"
        } else {
            "stems/dry-take.wav"
        };
        let reader = hound::WavReader::open(out_dir.join(wav_rel)).unwrap();
        assert_eq!(reader.spec().channels, 1);
        assert_eq!(reader.spec().sample_rate, rate);
        assert_eq!(reader.spec().bits_per_sample, 24);
        assert_eq!(reader.len() as usize, dry.len());

        // Verify target-specific artifacts exist and contain expected structure.
        match target {
            EditorTarget::AdobeAudition => {
                let tsv = std::fs::read_to_string(out_dir.join("audition-markers.csv")).unwrap();
                assert!(tsv.starts_with("Name\tStart\tDuration\tTime Format\tType\tDescription"));
                assert!(tsv.contains("Note 01"));
                let sesx = std::fs::read_to_string(out_dir.join("solo-guitar-test.sesx")).unwrap();
                assert!(sesx.contains("<sesx version=\"1.9\">"));
                assert!(sesx.contains("stems/dry-take.wav"));
            }
            EditorTarget::LogicPro => {
                let csv = std::fs::read_to_string(out_dir.join("logic-markers.csv")).unwrap();
                assert!(csv.contains("StartSample"));
                assert!(csv.contains("Note 01"));
                let manifest: serde_json::Value = serde_json::from_slice(
                    &std::fs::read(out_dir.join("logic-interchange.json")).unwrap(),
                )
                .unwrap();
                assert_eq!(manifest["format"], "logic-pro-interchange");
                assert_eq!(manifest["tracks"].as_array().unwrap().len(), 2);
            }
            EditorTarget::GenericDaw => {
                let csv = std::fs::read_to_string(out_dir.join("markers.csv")).unwrap();
                assert!(csv.contains("StartSec"));
                let manifest: serde_json::Value = serde_json::from_slice(
                    &std::fs::read(out_dir.join("daw-interchange.json")).unwrap(),
                )
                .unwrap();
                assert_eq!(manifest["stems"].as_array().unwrap().len(), 2);
            }
            EditorTarget::SoundCraft => {
                let doc: serde_json::Value = serde_json::from_slice(
                    &std::fs::read(out_dir.join("solo-guitar-test.scraft.json")).unwrap(),
                )
                .unwrap();
                assert_eq!(doc["compatible_crate"], "craft-scraft-format");
                assert_eq!(doc["sources"][0]["format"], "Wav");
                assert_eq!(doc["sources"][0]["path"], "Audio Files/dry-take.wav");
                assert_eq!(doc["memory_locations"].as_array().unwrap().len(), 2);
                assert_eq!(doc["memory_locations"][0]["kind"], "Selection");
                assert_eq!(doc["memory_locations"][1]["kind"], "Marker");
            }
        }
    }

    drop(base_guard);
}

#[test]
fn sanitizes_control_chars_xml_and_csv_formulas() {
    assert_eq!(xml_escape("<a&b>\x00\x07"), "&lt;a&amp;b&gt;");
    assert_eq!(csv_escape("=CMD()"), "'=CMD()");
    assert_eq!(csv_escape("+SUM(A1,A2)"), "\"'+SUM(A1,A2)\"");
    assert_eq!(csv_escape(" =CMD()"), "' =CMD()");
    assert_eq!(csv_escape("\t=SUM(A1)"), "'\t=SUM(A1)");
    assert_eq!(tsv_sanitize("=1+1\tbad\x00"), "'=1+1 bad");
    assert_eq!(tsv_sanitize("\t=CMD()"), "' =CMD()");
    assert_eq!(tsv_sanitize("  +HYPERLINK(\"x\")"), "'  +HYPERLINK(\"x\")");
    assert_eq!(
        sanitize_display_text("My\r\nTake\x00", "Fallback", 64),
        "My  Take"
    );
}

#[test]
fn f08_existing_destination_export_preserves_bundle_on_directory_collision() {
    let rate = 48_000;
    let dry_a: Vec<f32> = (0..1024)
        .map(|i| 0.25 * (2.0 * std::f32::consts::PI * 220.0 * i as f32 / rate as f32).sin())
        .collect();
    let dry_b: Vec<f32> = (0..1024)
        .map(|i| 0.40 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / rate as f32).sin())
        .collect();
    let engine = AudioPipelineEngine::new(rate).unwrap();
    let snapshot = engine.snapshot_state();
    let markers = vec![SessionMarker {
        name: "Note 01".into(),
        start_s: 0.005,
        duration_s: 0.010,
        kind: MarkerKind::Onset,
        comment: "A3".into(),
    }];

    let base_guard = TempDirGuard::new("vectracraft-f08-dir-collision");
    let base = base_guard.path();
    let out_dir = base.join("bundle");

    // Export bundle A cleanly.
    let stems_a = vec![StemTrack {
        name: "Dry A",
        slug: "dry-take",
        samples: &dry_a,
    }];
    let req_a = InterchangeExportRequest {
        session_title: "Bundle A",
        sample_rate: rate,
        bit_depth: ExportBitDepth::Float32,
        target: EditorTarget::GenericDaw,
        stems: &stems_a,
        markers: &markers,
        engine_state: Some(&snapshot),
        source_signature_note: Some("Bundle A signature"),
    };
    export_for_editor(&out_dir, &req_a).expect("export bundle A");

    // Snapshot all files from bundle A except markers.csv (which we turn into a directory).
    let preserved_files = [
        "stems/dry-take.wav",
        "vectracraft-state.json",
        "daw-interchange.json",
        "interchange-receipt.json",
    ];
    let snapshots_a: Vec<(&str, Vec<u8>)> = preserved_files
        .iter()
        .map(|rel| (*rel, std::fs::read(out_dir.join(rel)).unwrap()))
        .collect();

    // Replace markers.csv with a directory so bundle B cannot overwrite it.
    std::fs::remove_file(out_dir.join("markers.csv")).unwrap();
    std::fs::create_dir(out_dir.join("markers.csv")).unwrap();

    let stems_b = vec![StemTrack {
        name: "Dry B",
        slug: "dry-take",
        samples: &dry_b,
    }];
    let req_b = InterchangeExportRequest {
        session_title: "Bundle B",
        sample_rate: rate,
        bit_depth: ExportBitDepth::Float32,
        target: EditorTarget::GenericDaw,
        stems: &stems_b,
        markers: &markers,
        engine_state: Some(&snapshot),
        source_signature_note: Some("Bundle B signature"),
    };
    let err = export_for_editor(&out_dir, &req_b)
        .expect_err("export B must fail when markers.csv is a directory");
    assert!(
        err.to_string().contains("markers.csv"),
        "unexpected error: {err}"
    );

    // Every existing file from bundle A and its receipt must remain byte-identical.
    for (rel, expected_bytes) in snapshots_a {
        let actual = std::fs::read(out_dir.join(rel)).unwrap();
        assert_eq!(
            actual, expected_bytes,
            "bundle A artifact '{rel}' was mutated after failed export B"
        );
    }
    assert!(out_dir.join("markers.csv").is_dir());

    drop(base_guard);
}

#[test]
fn f08_transactional_commit_rolls_back_already_overwritten_files() {
    let base_guard = TempDirGuard::new("vectracraft-f08-mid-commit");
    let base = base_guard.path();
    let out_dir = base.join("out");
    let stage_dir = base.join("stage");
    let backup_dir = base.join("backup");
    std::fs::create_dir_all(out_dir.join("stems")).unwrap();
    std::fs::create_dir_all(stage_dir.join("stems")).unwrap();

    let original_wav = b"ORIGINAL-BUNDLE-A-WAV-BYTES".to_vec();
    let original_receipt = b"{\"session_title\":\"Bundle A\"}".to_vec();
    std::fs::write(out_dir.join("stems/dry-take.wav"), &original_wav).unwrap();
    std::fs::write(out_dir.join("interchange-receipt.json"), &original_receipt).unwrap();

    // Stage two valid files and reference a third missing file so commit fails mid-transaction.
    std::fs::write(
        stage_dir.join("stems/dry-take.wav"),
        b"OVERWRITTEN-BUNDLE-B-WAV-BYTES",
    )
    .unwrap();
    std::fs::write(stage_dir.join("new-extra.txt"), b"SHOULD-BE-REMOVED").unwrap();

    let rels = vec![
        "stems/dry-take.wav".to_string(),
        "new-extra.txt".to_string(),
        "missing-staged-file.csv".to_string(),
    ];
    let err = commit_staged_bundle(&stage_dir, &out_dir, &rels, &backup_dir)
        .expect_err("mid-commit missing staged file must fail");
    assert!(
        err.to_string().contains("missing-staged-file.csv"),
        "unexpected error: {err}"
    );

    assert_eq!(
        std::fs::read(out_dir.join("stems/dry-take.wav")).unwrap(),
        original_wav,
        "overwritten file must be rolled back byte-identically"
    );
    assert_eq!(
        std::fs::read(out_dir.join("interchange-receipt.json")).unwrap(),
        original_receipt,
        "untouched receipt must stay byte-identical"
    );
    assert!(
        !out_dir.join("new-extra.txt").exists(),
        "newly written file must be removed on rollback"
    );
    assert!(
        !backup_dir.exists(),
        "backup directory must be cleaned up after clean rollback"
    );

    drop(base_guard);
}

#[test]
fn vector_stems_and_surgical_pin_markers_export_across_all_daw_targets() {
    use crate::book_priors::{AcousticHdrSolidPipeline, HdrSolidGradingControls, CATALOG_204};

    let rate = 48_000_u32;
    let dry: Vec<f32> = (0..4_800)
        .map(|i| {
            let t = f64::from(i) / f64::from(rate);
            (0.32 * (2.0 * std::f64::consts::PI * 220.0 * t).sin()
                + 0.14 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()) as f32
        })
        .collect();
    let controls = HdrSolidGradingControls {
        max_waves_per_slice: 16,
        ..Default::default()
    };
    let cached = AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
        &dry,
        rate,
        &CATALOG_204[0],
        &[],
        &controls,
    );
    let mut stems = vec![StemTrack {
        name: "Stage 1-2 Dry Regeneration",
        slug: "dry",
        samples: &dry,
    }];
    stems.extend(vector_stem_tracks_from_cached(&cached, true));
    assert_eq!(stems.len(), 6);

    let pins = vec![VectorRegionPin {
        pin_id: "pin-1".to_owned(),
        start_s: 0.020,
        end_s: 0.065,
        min_hz: Some(320.0),
        max_hz: Some(1_450.0),
        action: RegionFixAction::HealGlitch,
        pass_step: 3,
        strength: 0.72,
    }];
    let markers = markers_from_performance_and_pins(None, &pins);
    assert_eq!(markers.len(), 1);
    assert_eq!(markers[0].kind, MarkerKind::SurgicalRegion);
    assert!(markers[0].name.contains("P3/8 Heal Glitch"));
    assert!(markers[0].comment.contains("320-1450 Hz"));

    let base_guard = TempDirGuard::new("vectracraft-daw-vector-pins");
    let base = base_guard.path();

    for target in EditorTarget::ALL {
        let out_dir = base.join(target.id());
        let req = InterchangeExportRequest {
            session_title: "Vector Stems & Pins",
            sample_rate: rate,
            bit_depth: ExportBitDepth::Float32,
            target,
            stems: &stems,
            markers: &markers,
            engine_state: None,
            source_signature_note: Some("vector_stems=5 pins=1"),
        };
        let receipt = export_for_editor(&out_dir, &req).expect("export vector stems + pins");
        assert_eq!(receipt.stem_count, 6);
        assert_eq!(receipt.marker_count, 1);
        let stem_rel = format!("{}/{}.wav", target.stem_subdir(), VECTOR_STEM_SLUGS[2]);
        assert!(out_dir.join(&stem_rel).is_file());
    }

    drop(base_guard);
}

#[test]
fn non_finite_markers_serialize_safely_in_daw_adapters() {
    let base_guard = TempDirGuard::new("vectracraft-daw-nonfinite-markers");
    let base = base_guard.path();
    let stem = vec![0.1_f32; 256];
    let stems = [StemTrack {
        name: "Dry",
        slug: "dry",
        samples: &stem,
    }];
    let markers = [
        SessionMarker {
            name: "Inf Marker".to_owned(),
            start_s: f64::INFINITY,
            duration_s: f64::NEG_INFINITY,
            kind: MarkerKind::SurgicalRegion,
            comment: String::new(),
        },
        SessionMarker {
            name: "NaN Marker".to_owned(),
            start_s: f64::NAN,
            duration_s: f64::NAN,
            kind: MarkerKind::CuePoint,
            comment: String::new(),
        },
    ];
    for target in [
        EditorTarget::GenericDaw,
        EditorTarget::LogicPro,
        EditorTarget::AdobeAudition,
        EditorTarget::SoundCraft,
    ] {
        let out_dir = base.join(target.id());
        let req = InterchangeExportRequest {
            session_title: "NonFinite Check",
            sample_rate: 48_000,
            bit_depth: ExportBitDepth::Float32,
            target,
            stems: &stems,
            markers: &markers,
            engine_state: None,
            source_signature_note: None,
        };
        export_for_editor(&out_dir, &req).expect("export with clamped markers");
    }
    let csv = std::fs::read_to_string(base.join("daw/markers.csv")).expect("read csv");
    let rows: Vec<&str> = csv.lines().skip(1).collect();
    assert_eq!(rows.len(), 2);
    for row in rows {
        let cols: Vec<&str> = row.split(',').collect();
        assert_eq!(cols[1], "0.000000");
        assert_eq!(cols[2], "0.000000");
        assert_eq!(cols[3], "0");
    }
    let daw_json_str =
        std::fs::read_to_string(base.join("daw/daw-interchange.json")).expect("read daw json");
    let daw_json: serde_json::Value = serde_json::from_str(&daw_json_str).expect("parse daw json");
    let daw_markers: Vec<SessionMarker> =
        serde_json::from_value(daw_json["markers"].clone()).expect("deserialize daw markers");
    assert_eq!(daw_markers.len(), 2);
    for m in daw_markers {
        assert_eq!(m.start_s, 0.0);
        assert_eq!(m.duration_s, 0.0);
    }
    let sc_json_str = std::fs::read_to_string(base.join("soundcraft/nonfinite-check.scraft.json"))
        .expect("read soundcraft json");
    let sc_json: serde_json::Value =
        serde_json::from_str(&sc_json_str).expect("parse soundcraft json");
    let sc_locs = sc_json["memory_locations"]
        .as_array()
        .expect("soundcraft memory_locations array");
    assert_eq!(sc_locs.len(), 2);
    for loc in sc_locs {
        assert_eq!(loc["start"].as_u64(), Some(0));
        assert_eq!(loc["end"].as_u64(), Some(0));
    }
    let json_str = std::fs::read_to_string(base.join("logic/logic-interchange.json"))
        .expect("read logic json");
    let json: serde_json::Value = serde_json::from_str(&json_str).expect("parse logic json");
    let json_markers = json["markers"].as_array().expect("markers array");
    assert_eq!(json_markers.len(), 2);
    for m in json_markers {
        assert_eq!(m["start_s"].as_f64(), Some(0.0));
        assert_eq!(m["duration_s"].as_f64(), Some(0.0));
        assert_eq!(m["start_sample"].as_u64(), Some(0));
        assert_eq!(m["length_samples"].as_u64(), Some(0));
    }
    drop(base_guard);
}

#[test]
fn extreme_hop_and_control_char_markers_are_bounded_and_sanitized() {
    let mut perf: crate::reperform::Performance = serde_json::from_value(serde_json::json!({
        "rate": 48_000,
        "samples": 48_000,
        "hop_s": 0.01,
        "notes": [],
        "frame_evidence": [
            {
                "time_s": 1.0,
                "level_rms": 0.05,
                "status": "uncertain",
                "selected_hz": null,
                "tonal_fraction": 0.1,
                "hypotheses": []
            }
        ]
    }))
    .expect("construct performance");
    perf.hop_s = 1.0e300;
    let markers = markers_from_performance(&perf);
    assert_eq!(markers.len(), 1);
    assert!((markers[0].start_s - 1.0).abs() < 1e-9);
    assert!((markers[0].duration_s - 10.0).abs() < 1e-9);

    let base_guard = TempDirGuard::new("vectracraft-daw-ctrl-sanitize");
    let base = base_guard.path();
    let stem = vec![0.1_f32; 256];
    let stems = [StemTrack {
        name: "Dry\x00\x07Stem",
        slug: "dry",
        samples: &stem,
    }];
    let ctrl_markers = [SessionMarker {
        name: "Bad\x00\nName".to_owned(),
        start_s: 0.01,
        duration_s: 0.02,
        kind: MarkerKind::CuePoint,
        comment: "Bad\x07\rComment".to_owned(),
    }];
    for target in [
        EditorTarget::LogicPro,
        EditorTarget::GenericDaw,
        EditorTarget::SoundCraft,
    ] {
        let out_dir = base.join(target.id());
        let req = InterchangeExportRequest {
            session_title: "Sanitize Check",
            sample_rate: 48_000,
            bit_depth: ExportBitDepth::Float32,
            target,
            stems: &stems,
            markers: &ctrl_markers,
            engine_state: None,
            source_signature_note: None,
        };
        export_for_editor(&out_dir, &req).expect("export sanitized adapters");
    }
    let logic_json: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(base.join("logic/logic-interchange.json")).unwrap(),
    )
    .unwrap();
    assert!(!logic_json["tracks"][0]["name"]
        .as_str()
        .unwrap()
        .chars()
        .any(char::is_control));
    assert!(!logic_json["markers"][0]["name"]
        .as_str()
        .unwrap()
        .chars()
        .any(char::is_control));
    assert!(!logic_json["markers"][0]["comment"]
        .as_str()
        .unwrap()
        .chars()
        .any(char::is_control));
    drop(base_guard);
}
