// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit and adversarial verification tests for `crates/vx-qa/src/vector_audit.rs`.

use super::*;

#[test]
fn self_audit_suite_passes_healthy_phrase_and_catches_all_negative_controls() {
    let report = run_vector_layer_self_audit_suite();
    assert_eq!(report["passed"], true, "self audit failed: {report}");
    assert_eq!(report["negative_controls"]["all_caught"], true);
}

#[test]
fn study12_hdr_solid_suite_and_buffer_auditor_pass_all_gates() {
    let suite = run_study12_hdr_solid_suite();
    assert!(
        suite.passed,
        "Study 12 Laws 25-28 proof suite failed: {suite:?}"
    );

    let fs = 16_000_u32;
    let phrase_f64 = synthesize_decayed_guitar_phrase(f64::from(fs), 146.83, 0.22);
    let phrase_f32: Vec<f32> = phrase_f64.iter().map(|&v| v as f32).collect();
    let sha = crate::sha256_f32_slice(&phrase_f32);
    let controls = vx_instruments::book_priors::HdrSolidGradingControls {
        max_waves_per_slice: 18,
        ..vx_instruments::book_priors::HdrSolidGradingControls::default()
    };
    let buf_rep = audit_hdr_solid_buffer(
        &sha,
        &phrase_f32,
        fs,
        Some("martin_d28_rosewood_dreadnought"),
        controls,
    )
    .expect("buffer report present");
    assert!(
        buf_rep.all_gates_passed,
        "HDR solid buffer audit failed: {buf_rep:?}"
    );
}

#[test]
fn kingpin_01_and_03_preserve_82hz_guitar_e2_and_keep_48k_96k_psd_invariant() {
    let sig_48: Vec<f64> = (0..4096)
        .map(|i| 0.35 * (2.0 * PI * 82.406_9 * (i as f64) / 48_000.0).sin())
        .collect();
    let sig_96: Vec<f64> = (0..8192)
        .map(|i| 0.35 * (2.0 * PI * 82.406_9 * (i as f64) / 96_000.0).sin())
        .collect();
    let p48 = vx_core::dsp::parseval_invariant_bin_psd_v2_per_hz(&sig_48, 48_000, 82.406_9);
    let p96 = vx_core::dsp::parseval_invariant_bin_psd_v2_per_hz(&sig_96, 96_000, 82.406_9);
    assert!((10.0 * (p96 / p48).log10()).abs() < 0.05);

    let fs = 48_000.0;
    let guitar_e2 = synthesize_decayed_guitar_phrase(fs, 82.406_9, 1.1);
    assert_eq!(
        vx_core::dsp::classify_low_freq_line_from_pcm(&guitar_e2, 82.406_9, fs),
        vx_core::dsp::LowFreqLineVerdict::MusicalStringFundamental
    );
    let mut cleaner = BaseCleanHealMask::from_auto_grid(&guitar_e2, 82.406_9, fs);
    let cleaned = cleaner.process_clean(&guitar_e2);
    let e_before = band_energy_db(&guitar_e2, 75.0, 90.0, fs);
    let e_after = band_energy_db(&cleaned, 75.0, 90.0, fs);
    assert!(
        (e_after - e_before).abs() < 1.5,
        "82.41 Hz guitar E2 fundamental was over-attenuated: before={e_before:.2} after={e_after:.2}"
    );
}

#[test]
fn kendall_gerzon_scales_allpass_delays_and_guitar_phrase_bandlimits_nyquist() {
    // 1. KendallGerzonEarlyAir at 384 kHz must scale Schroeder allpass diffusion delays 8x relative to 48 kHz
    let mut imp_48 = vec![0.0_f64; 4_800];
    imp_48[200] = 1.0;
    let zeros_48 = vec![0.0_f64; 4_800];
    let side_48 =
        KendallGerzonEarlyAir::new(48_000.0, 0.40).process_side_coupled(&imp_48, &zeros_48);

    let mut imp_384 = vec![0.0_f64; 38_400];
    imp_384[1_600] = 1.0;
    let zeros_384 = vec![0.0_f64; 38_400];
    let side_384 =
        KendallGerzonEarlyAir::new(384_000.0, 0.40).process_side_coupled(&imp_384, &zeros_384);

    let centroid_ms = |sig: &[f64], fs: f64| -> f64 {
        let mut num = 0.0_f64;
        let mut den = 0.0_f64;
        for (idx, &v) in sig.iter().enumerate() {
            let e = v * v;
            num += (idx as f64 / fs * 1000.0) * e;
            den += e;
        }
        num / den.max(1.0e-18)
    };
    let c48 = centroid_ms(&side_48, 48_000.0);
    let c384 = centroid_ms(&side_384, 384_000.0);
    assert!(
        (c384 - c48).abs() < 1.5,
        "Kendall-Gerzon early diffusion energy centroid must remain rate-invariant (48k={c48:.2} ms, 384k={c384:.2} ms)"
    );

    // 2. synthesize_decayed_guitar_phrase(16_000.0, 440.0, 0.5) must bandlimit m >= 19 so no aliased tone folds below 440 Hz
    let phrase_16k = synthesize_decayed_guitar_phrase(16_000.0, 440.0, 0.5);
    let f0_db = band_energy_db(&phrase_16k, 415.0, 465.0, 16_000.0);
    let sub_f0_alias_db = band_energy_db(&phrase_16k, 60.0, 380.0, 16_000.0);
    assert!(
        f0_db - sub_f0_alias_db > 32.0,
        "440 Hz guitar phrase at 16 kHz leaked aliased sub-fundamental energy: f0={f0_db:.2} dB, sub={sub_f0_alias_db:.2} dB"
    );
}

#[test]
fn adversarial_vector_audit_guards_subnormals_nan_rates_and_384k_hdr_solid() {
    let mut bq = Biquad::highpass2(340.0, 48_000.0);
    let mut saw_subnormal = false;
    let _ = bq.step(1.0);
    for _ in 0..40_000 {
        let y = bq.step(0.0);
        if y != 0.0 && y.abs() < f64::MIN_POSITIVE {
            saw_subnormal = true;
            break;
        }
    }
    assert!(
        !saw_subnormal,
        "Biquad::step leaked IEEE-754 subnormal floats on silence tail"
    );

    let mut imp = vec![0.0_f64; 30_000];
    imp[0] = 1.0;
    let ap_out = run_schroeder_allpass(&imp, 7, 0.5);
    assert!(
        ap_out
            .iter()
            .all(|&v| v == 0.0 || v.abs() >= f64::MIN_POSITIVE),
        "run_schroeder_allpass leaked IEEE-754 subnormal floats"
    );

    let mut bad_bq = Biquad::notch(f64::NAN, f64::NAN, 48_000.0);
    assert!(
        bad_bq.step(0.5).is_finite(),
        "Biquad::notch(NaN, NaN, 48k) produced non-finite output"
    );

    let extrap = OrganicTailExtrapolator::new(110.0, 48_000.0);
    let mut dirty = vec![0.0_f64; 2048];
    dirty[100] = f64::NAN;
    dirty[200] = f64::INFINITY;
    let (healed, _) = extrap.heal_if_chopped(&dirty);
    assert!(
        healed.iter().all(|v| v.is_finite()),
        "OrganicTailExtrapolator::heal_if_chopped leaked NaN/Inf"
    );

    let d2 = max_second_diff(&[0.0, f64::NAN, 0.0, 0.0]);
    assert!(
        !d2.is_finite() || d2 > 0.0,
        "max_second_diff swallowed NaN to {d2}"
    );

    assert!(
        audit_mono_f32_buffer(
            "sha-bad-sr",
            &[0.1_f32; 512],
            u32::MAX,
            None,
            VectorLayerMixControls::default(),
        )
        .is_none(),
        "audit_mono_f32_buffer accepted u32::MAX sample rate"
    );
    let zeros = vec![0.0_f64; 512];
    let bad_sr_rep = audit_seven_gates(&zeros, &zeros, &zeros, &zeros, &zeros, 110.0, 1.0e12);
    assert!(
        !bad_sr_rep.all_gates_passed && !bad_sr_rep.gate1_tin_can_pass,
        "audit_seven_gates accepted 1e12 Hz sample rate"
    );

    let sig_384k: Vec<f32> = (0..1024)
        .map(|i| (0.25 * (2.0 * PI * 440.0 * (i as f64) / 384_000.0).sin()) as f32)
        .collect();
    let hdr_384k = audit_hdr_solid_buffer(
        "sha-384k",
        &sig_384k,
        384_000,
        None,
        vx_instruments::book_priors::HdrSolidGradingControls::default(),
    );
    assert!(
        hdr_384k.is_some(),
        "audit_hdr_solid_buffer rejected valid 384 kHz sample rate"
    );
}

#[test]
fn audit_seven_gates_rejects_overflow_extremes_and_clamps_nyquist_f0() {
    let zeros = [0.0_f64; 512];
    let maxes = [f64::MAX; 512];
    let rep_max = audit_seven_gates(&zeros, &zeros, &maxes, &maxes, &zeros, 110.0, 48_000.0);
    assert!(!rep_max.all_gates_passed);
    assert!(!rep_max.gate5_loudness_match_pass);
    assert!(!rep_max.gate6_mains_hum_pass);

    let bound = [1.0e150_f64; 512];
    let rep_bound = audit_seven_gates(&zeros, &zeros, &bound, &bound, &zeros, 100_000.0, 48_000.0);
    assert!(rep_bound.gate5_body_delta_db.is_finite());
    assert!(rep_bound.gate6_max_hum_dbfs.is_finite());
    assert!(!rep_bound.gate5_loudness_match_pass);
}
