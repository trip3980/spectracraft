// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `report_export`.
use super::*;

#[test]
fn craft_libs_pins_are_explicit_non_floating_and_keep_mono_headless() {
    assert!(!CRAFT_LIBS_PINS.is_empty());
    for pin in CRAFT_LIBS_PINS {
        assert_eq!(pin.git, CRAFT_LIBS_REPO);
        assert!(
            pin.pin_kind == "rev" || pin.pin_kind == "tag",
            "craft-libs must never track a floating branch"
        );
        assert!(!pin.pin_value.is_empty());
        assert!(!pin.symbols_used.is_empty());
        assert!(
            !pin.crate_name.starts_with("craft-ui") && pin.crate_name != "craft-window",
            "craft-ui / craft-window must stay excluded from headless vectracraft-mono"
        );
    }
    let status = check_craft_libs_status(false);
    assert_eq!(status["auto_update_enabled"], false);
    assert_eq!(status["fail_build_on_newer_tag"], false);
    assert_eq!(
        status["isolation_module"],
        "vectracraft-mono/src/report_export.rs"
    );
    let guardrail = status["ui_framework_guardrail"].as_str().unwrap_or("");
    assert!(
        guardrail.contains("apps/vectracraft-native")
            && !guardrail.contains("vectracraft-gpui")
            && !guardrail.contains("src-tauri")
    );
}

#[test]
fn craft_midi_smf_cue_roundtrip_encodes_markers_and_notes() {
    let cues = vec![
        SmfCueSpec {
            name: "Note 01 (A3)".into(),
            start_s: 0.25,
            duration_s: 0.50,
            midi_note: Some(57),
            velocity: 96,
        },
        SmfCueSpec {
            name: "Uncertain Frame".into(),
            start_s: 1.0,
            duration_s: 0.0,
            midi_note: None,
            velocity: 64,
        },
    ];
    let smf_bytes =
        encode_session_markers_smf_craft("Solo Guitar Test", &cues).expect("encode SMF");
    assert!(smf_bytes.starts_with(b"MThd"));
    let (marker_count, note_count) = inspect_smf_summary(&smf_bytes).expect("read SMF");
    assert_eq!(marker_count, 2);
    assert_eq!(note_count, 1);
}

#[test]
fn craft_naming_and_docpath_helpers_reject_hostile_inputs() {
    let con = sanitize_export_filename("CON.wav");
    assert!(!con.eq_ignore_ascii_case("CON.wav") && !con.contains(".."));
    let trav = sanitize_export_filename("../../LPT1.json");
    assert!(
        !trav.eq_ignore_ascii_case("LPT1.json")
            && !trav.contains("..")
            && !trav.contains('/')
            && !trav.contains('\\')
    );
    let nul_ctrl = sanitize_export_filename("track\x00\nname.wav");
    assert!(!nul_ctrl.chars().any(char::is_control) && !nul_ctrl.contains(".."));
    for bad in [
        "\\\\attacker\\share\\doc.json",
        "https://example.com/doc.json",
        "smb://host/share/doc.json",
        "note.wav:ads",
    ] {
        assert!(
            validate_local_document_path(bad, None).is_err(),
            "expected hostile document path rejected: {bad:?}"
        );
    }
}

#[test]
fn export_report_pdf_sanitizes_non_finite_plot_values_without_corrupt_tokens() {
    assert_eq!(pdf_export::magma_rgb(f32::NAN), pdf_export::magma_rgb(0.0));
    assert_eq!(
        pdf_export::diverging_diff_rgb(f32::NAN, f32::NAN),
        [24, 28, 36]
    );

    let rate = 48_000_u32;
    let tone: Vec<f32> = (0..4_800)
        .map(|i| (0.2 * (std::f64::consts::TAU * 440.0 * i as f64 / 48_000.0).sin()) as f32)
        .collect();
    let mut report = crate::technical_report::build_technical_report(
        &tone,
        &tone,
        rate,
        "PDF Non-Finite Sanitization",
        "unit-test",
    )
    .expect("build baseline report");

    report.plots.waveform_scale_linear = f32::NAN;
    report.plots.max_hz = f32::NAN;
    report.plots.spectrogram_db_range = [f32::NAN, f32::INFINITY];
    report.plots.diff_db_range = [f32::NEG_INFINITY, f32::NAN];
    if let Some(bin) = report.plots.waveform_before.first_mut() {
        *bin = [f32::NAN, f32::INFINITY];
    }
    if let Some(v) = report.plots.spectrogram_before_db.first_mut() {
        *v = f32::NAN;
    }
    if let Some(v) = report.plots.spectrogram_diff_db.first_mut() {
        *v = f32::NAN;
    }
    if let Some(v) = report.plots.third_octave.before_db.first_mut() {
        *v = f32::NAN;
    }
    if let Some(v) = report.plots.third_octave.after_db.first_mut() {
        *v = f32::NEG_INFINITY;
    }
    if let Some(v) = report.plots.upper_band.before_phase_coherence.first_mut() {
        *v = f32::NAN;
    }
    if let Some(v) = report.plots.upper_band.after_modulation_depth.first_mut() {
        *v = f32::INFINITY;
    }
    report.before.duration_s = f64::NAN;
    report.plots.spectrogram_db_range = [-f32::MAX, f32::MAX];
    report.plots.spectrogram_cols = 2;
    report.plots.spectrogram_rows = 2;
    report.plots.spectrogram_before_db = vec![-200.0, -80.0, -18.0, 6.0];
    report.plots.spectrogram_after_db = vec![-200.0, -80.0, -18.0, 6.0];
    report.plots.spectrogram_diff_db = vec![-12.0, -3.0, 3.0, 12.0];

    let (lo, hi) = super::ordered_db_range([-f32::MAX, f32::MAX]);
    assert_eq!((lo, hi), (-240.0, 240.0));

    let pdf_path = std::env::temp_dir().join(format!(
        "vectracraft_pdf_nan_guard_{}.pdf",
        std::process::id()
    ));
    let receipt = export_report_pdf_craft(&report, &pdf_path).expect("export PDF");
    assert!(receipt.bytes > 1024);
    let raw = std::fs::read(&pdf_path).expect("read exported PDF");
    let _ = std::fs::remove_file(&pdf_path);

    let lossy = String::from_utf8_lossy(&raw);
    let before_images = lossy.split("10 0 obj").next().unwrap_or(&lossy);
    assert!(
        !before_images.contains("NaN")
            && !before_images.contains("inf ")
            && !before_images.contains("-inf ")
            && !before_images.contains("-inf)")
            && !before_images.contains("+/-inf"),
        "PDF content streams must never contain non-finite numeric tokens"
    );
    // Confirm 2x2 RGB spectrogram stream (12 bytes after `stream\n` in object 10) retains distinct colors.
    let obj10_pos = raw
        .windows(b"10 0 obj".len())
        .position(|w| w == b"10 0 obj")
        .expect("object 10 image stream present");
    let stream_marker = b"stream\n";
    let rel_stream = raw[obj10_pos..]
        .windows(stream_marker.len())
        .position(|w| w == stream_marker)
        .expect("object 10 stream header");
    let img_start = obj10_pos + rel_stream + stream_marker.len();
    let img_rgb = &raw[img_start..img_start + 12];
    assert_ne!(
        &img_rgb[0..3],
        &img_rgb[9..12],
        "clamped spectrogram_db_range must preserve contrast across distinct dB cells"
    );
}
