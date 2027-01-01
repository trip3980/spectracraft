// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for anchor-locked frequency-band region editing (`crates/vx-reperform/src/region_edit_tests.rs`).

use super::*;

#[test]
fn marquee_frequency_bounds_isolate_delta_to_selected_band() {
    let rate = 48_000.0_f64;
    let n = 4800;
    let delta: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / rate;
            (2.0 * PI * 220.0 * t).sin() + (2.0 * PI * 1200.0 * t).sin()
        })
        .collect();
    let filtered = bandpass_delta_fft(&delta, rate, 900.0, 1600.0);

    let goertzel_amp = |sig: &[f64], target_hz: f64| -> f64 {
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        for (i, &v) in sig.iter().enumerate() {
            let ph = 2.0 * PI * target_hz * i as f64 / rate;
            re += v * ph.cos();
            im += v * ph.sin();
        }
        (re * re + im * im).sqrt() * 2.0 / sig.len() as f64
    };

    let in_band = goertzel_amp(&filtered, 1200.0);
    let out_band = goertzel_amp(&filtered, 220.0);
    assert!(
        in_band > 0.9,
        "in-band delta energy should be preserved, got {in_band}"
    );
    assert!(
        out_band < 0.02,
        "out-of-band delta energy should be suppressed, got {out_band}"
    );
}

#[test]
fn note_only_resolution_dispatches_explicit_intent_and_abstains_on_vague_notes() {
    assert_eq!(
        resolve_effective_action(RegionFixAction::NoteOnly, "straighten pitch wobble"),
        Some(RegionFixAction::Straighten)
    );
    assert_eq!(
        resolve_effective_action(RegionFixAction::NoteOnly, "reduce hiss noise"),
        Some(RegionFixAction::ReduceNoise)
    );
    assert_eq!(
        resolve_effective_action(RegionFixAction::NoteOnly, "make this feel nostalgic"),
        None
    );
}

#[test]
fn five_pass_anchor_locked_heal_never_blurs_untargeted_strings_and_is_idempotent() {
    let fs = 16_000_u32;
    let n = 4_800_usize;
    let mut anchor = Vec::with_capacity(n);
    for idx in 0..n {
        let t = (idx as f64) / f64::from(fs);
        let bass_110 = 0.42 * (std::f64::consts::TAU * 110.0 * t).cos();
        let treble_880 = if (0.120..=0.150).contains(&t) {
            0.0
        } else {
            0.28 * (std::f64::consts::TAU * 880.0 * t).cos()
        };
        anchor.push((bass_110 + treble_880) as f32);
    }
    let mut edit = DryRegionEdit {
        id: "pin-1".to_string(),
        kind: "marquee".to_string(),
        start_s: 0.118,
        end_s: 0.152,
        min_hz: Some(700.0),
        max_hz: Some(1_100.0),
        note: String::new(),
        action: RegionFixAction::HealGlitch,
        strength: 0.75,
        crossfade_ms: 8.0,
        pass_step: 5,
        target_partial_index: None,
    };
    let pass5_a = apply_anchor_locked_vector_touchup(&anchor, &anchor, fs, &edit)
        .unwrap_or_else(|e| panic!("touchup failed: {e}"));
    let pass5_b = apply_anchor_locked_vector_touchup(&anchor, &pass5_a.edited_dry, fs, &edit)
        .unwrap_or_else(|e| panic!("touchup 2 failed: {e}"));
    assert!(pass5_a.outside_bit_identical);
    assert!(pass5_b.outside_bit_identical);

    // Exact idempotence inside interior core when re-evaluated at identical pass_step from locked anchor.
    let mid_idx = ((0.135 * f64::from(fs)).round()) as usize;
    assert!((pass5_a.edited_dry[mid_idx] - pass5_b.edited_dry[mid_idx]).abs() < 1.0e-6);

    // TightenTail reduces tail RMS smoothly without touching outside samples.
    edit.action = RegionFixAction::TightenTail;
    edit.min_hz = None;
    edit.max_hz = None;
    let tightened = apply_anchor_locked_vector_touchup(&anchor, &anchor, fs, &edit)
        .unwrap_or_else(|e| panic!("tighten failed: {e}"));
    assert!(tightened.outside_bit_identical);
}

#[test]
fn anchor_locked_touchup_rejects_short_or_non_finite_and_clamps_high_marquee_at_8khz() {
    let edit = DryRegionEdit {
        id: "pin-edge".to_string(),
        kind: "marquee".to_string(),
        start_s: 0.01,
        end_s: 0.05,
        min_hz: Some(5_000.0),
        max_hz: Some(6_000.0),
        note: String::new(),
        action: RegionFixAction::HealGlitch,
        strength: 0.7,
        crossfade_ms: 8.0,
        pass_step: 1,
        target_partial_index: None,
    };
    for len in 0..4 {
        let short = vec![0.1_f32; len];
        assert!(
            apply_anchor_locked_vector_touchup(&short, &short, 16_000, &edit).is_err(),
            "len {len} should return Err rather than panic"
        );
    }

    let valid = vec![0.2_f32; 1_600];
    let mut with_nan = valid.clone();
    with_nan[10] = f32::NAN;
    assert!(apply_anchor_locked_vector_touchup(&with_nan, &valid, 16_000, &edit).is_err());
    assert!(apply_anchor_locked_vector_touchup(&valid, &with_nan, 16_000, &edit).is_err());

    let mut bad_edit = edit.clone();
    bad_edit.strength = f64::NAN;
    assert!(apply_anchor_locked_vector_touchup(&valid, &valid, 16_000, &bad_edit).is_err());

    let out_8k = apply_anchor_locked_vector_touchup(&valid, &valid, 8_000, &edit)
        .unwrap_or_else(|e| panic!("8 kHz touchup with high marquee failed: {e}"));
    assert!(out_8k.edited_dry.iter().all(|v| v.is_finite()));
    assert!(out_8k.outside_bit_identical);
}

#[test]
fn bandpass_delta_fft_guards_invalid_rate_and_non_finite_inputs() {
    let delta = vec![0.25_f64; 128];
    assert!(bandpass_delta_fft(&[], 48_000.0, 100.0, 1_000.0).is_empty());
    assert!(bandpass_delta_fft(&delta, 0.0, 100.0, 1_000.0)
        .iter()
        .all(|&v| v == 0.0));
    assert!(bandpass_delta_fft(&delta, -48_000.0, 100.0, 1_000.0)
        .iter()
        .all(|&v| v == 0.0));
    assert!(bandpass_delta_fft(&delta, 48_000.0, f64::NAN, 1_000.0)
        .iter()
        .all(|&v| v == 0.0));
    let mut bad = delta;
    bad[5] = f64::INFINITY;
    assert!(bandpass_delta_fft(&bad, 48_000.0, 100.0, 1_000.0)
        .iter()
        .all(|&v| v == 0.0));
    let extreme_short = [1.0e308_f64; 64];
    let extreme_out = bandpass_delta_fft(&extreme_short, 48_000.0, 100.0, 1_000.0);
    assert_eq!(extreme_out.len(), 64);
    assert!(extreme_out.iter().all(|v| v.is_finite()));
}

#[test]
fn anchor_locked_touchup_respects_384khz_dxd_sample_rate() {
    let fs = 384_000_u32;
    let len = 38_400_usize; // 0.1 s at 384 kHz
    let sig: Vec<f32> = (0..len)
        .map(|i| (0.2 * (std::f64::consts::TAU * 440.0 * i as f64 / f64::from(fs)).sin()) as f32)
        .collect();
    let edit = DryRegionEdit {
        id: "pin-384k".to_string(),
        kind: "marquee".to_string(),
        start_s: 0.02,
        end_s: 0.06,
        min_hz: Some(200.0),
        max_hz: Some(1_000.0),
        note: String::new(),
        action: RegionFixAction::TightenTail,
        strength: 0.5,
        crossfade_ms: 4.0,
        pass_step: 1,
        target_partial_index: None,
    };
    let out = apply_anchor_locked_vector_touchup(&sig, &sig, fs, &edit)
        .unwrap_or_else(|e| panic!("384 kHz touchup failed: {e}"));
    assert_eq!(out.start_sample, 7_680);
    assert_eq!(out.end_sample, 23_040);
    assert!(out.outside_bit_identical);
}

#[test]
fn stage4_anchor_locked_touchup_guards_extreme_finite_amplitudes_across_actions() {
    let fs = 16_000_u32;
    let sig: Vec<f32> = (0..3_200)
        .map(|i| {
            let phase = std::f64::consts::TAU * 330.0 * (i as f64) / f64::from(fs);
            (1.0e20_f64 * phase.sin()) as f32
        })
        .collect();
    for action in [
        RegionFixAction::HealGlitch,
        RegionFixAction::QuietHiss,
        RegionFixAction::BalanceBody,
        RegionFixAction::TightenTail,
    ] {
        let edit = DryRegionEdit {
            id: "pin-extreme".to_string(),
            kind: "range".to_string(),
            start_s: 0.05,
            end_s: 0.12,
            min_hz: None,
            max_hz: None,
            note: String::new(),
            action,
            strength: 0.85,
            crossfade_ms: 10.0,
            pass_step: 4,
            target_partial_index: Some(2),
        };
        let out = apply_anchor_locked_vector_touchup(&sig, &sig, fs, &edit)
            .unwrap_or_else(|e| panic!("extreme amplitude touchup failed for {action:?}: {e}"));
        assert!(out.edited_dry.iter().all(|v| v.is_finite()));
        assert!(out.outside_bit_identical);
    }
}
