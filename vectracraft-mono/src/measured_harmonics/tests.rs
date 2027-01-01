// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `measured_harmonics`.
use super::*;

#[allow(clippy::too_many_arguments)]
fn make_synth_tone(
    rate: u32,
    dur_s: f64,
    t_start: f64,
    t_end: f64,
    f0: f64,
    partials: &[(usize, f64, f64)],
    noise_level: f64,
    inharmonicity_b: f64,
) -> Vec<f32> {
    let n = (f64::from(rate) * dur_s).round() as usize;
    let fs = f64::from(rate);
    let mut out = vec![0.0_f32; n];
    let mut phases: Vec<f64> = partials.iter().map(|&(k, _, _)| 0.3 * k as f64).collect();
    let mut rng = 0x1234_5678_9ABC_DEF0_u64;
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f64 / fs;
        if t >= t_start && t < t_end {
            let dt = t - t_start;
            let rem = t_end - t;
            let env = (dt / 0.045).min(1.0) * (rem / 0.060).min(1.0);
            let mut acc = 0.0_f64;
            for (idx, &(k, a, d)) in partials.iter().enumerate() {
                let kf = k as f64;
                let fk = kf * f0 * (1.0 + inharmonicity_b * kf * kf).sqrt();
                phases[idx] += TAU * fk / fs;
                acc += a * (-d * dt).exp() * phases[idx].sin();
            }
            let nval = if noise_level > 0.0 {
                noise_level * splitmix64_next(&mut rng) * 3.0_f64.sqrt()
            } else {
                0.0
            };
            *s = (0.22 * env * (acc + nval)) as f32;
        }
    }
    out
}

#[test]
fn measures_distinct_violin_profiles_and_preserves_identity_separation() {
    let rate = 44_100_u32;
    let f0 = 440.0_f64;
    let violin_a = make_synth_tone(
        rate,
        2.0,
        0.05,
        1.85,
        f0,
        &[
            (1, 1.0, 0.25),
            (2, 0.55, 0.35),
            (3, 0.22, 0.55),
            (4, 0.08, 0.85),
        ],
        0.0,
        0.0,
    );
    let violin_b = make_synth_tone(
        rate,
        2.0,
        0.05,
        1.85,
        f0,
        &[
            (1, 0.45, 0.30),
            (2, 0.65, 0.40),
            (3, 0.90, 0.45),
            (4, 0.85, 0.50),
            (5, 0.60, 0.65),
        ],
        0.0,
        0.0,
    );

    let pa = measure_note_harmonics(&violin_a, rate, 0.05, 1.85, f0, false).expect("violin A");
    let pb = measure_note_harmonics(&violin_b, rate, 0.05, 1.85, f0, false).expect("violin B");
    pa.validate().expect("valid A");
    pb.validate().expect("valid B");

    assert!(pa.harmonics[0].relative_amplitude > pb.harmonics[0].relative_amplitude * 1.8);
    assert!(pb.harmonics[3].relative_amplitude > pa.harmonics[3].relative_amplitude * 4.0);
    // Interior decay must NOT be inflated by the 60 ms release ramp.
    assert!(
        (pa.harmonics[0].decay_per_s - 0.25).abs() < 0.08,
        "got {}",
        pa.harmonics[0].decay_per_s
    );

    let overlapped =
        measure_note_harmonics(&violin_a, rate, 0.05, 1.85, f0, true).expect("overlap");
    assert!(overlapped.harmonics[0].confidence < pa.harmonics[0].confidence);
}

#[test]
fn dynamic_rust_pipeline_preserves_identity_energy_separation_and_determinism() {
    let rate = 44_100_u32;
    let cfg = DynamicAnalysisConfig::default();
    let ref_a = make_synth_tone(
        rate,
        1.8,
        0.08,
        1.68,
        440.0,
        &[
            (1, 1.0, 0.18),
            (2, 0.72, 0.24),
            (3, 0.30, 0.42),
            (4, 0.12, 0.70),
        ],
        0.0,
        0.0,
    );
    let ref_b = make_synth_tone(
        rate,
        1.8,
        0.08,
        1.68,
        440.0,
        &[
            (1, 0.28, 0.24),
            (2, 0.55, 0.26),
            (3, 0.92, 0.28),
            (4, 1.0, 0.30),
            (5, 0.85, 0.34),
        ],
        0.0,
        0.0,
    );

    let ca =
        analyze_dynamic_performance_cues(&ref_a, rate, 440.0, 0.08, 1.68, &cfg).expect("cues A");
    let cb =
        analyze_dynamic_performance_cues(&ref_b, rate, 440.0, 0.08, 1.68, &cfg).expect("cues B");
    ca.validate().expect("valid dyn A");
    cb.validate().expect("valid dyn B");
    assert_eq!(ca.excitation_regime, ExcitationRegime::ContinuouslyExcited);

    let ra = render_dynamic_performance(&ca, ref_a.len(), true, false, 1.0).expect("render A");
    let json_roundtrip: DynamicHarmonicProfile =
        serde_json::from_str(&serde_json::to_string(&ca).expect("ser")).expect("de");
    let ra_v04 =
        render_dynamic_performance(&json_roundtrip, ref_a.len(), true, false, 1.0).expect("v04 A");
    assert_eq!(
        ra, ra_v04,
        "JSON round-trip cues-only replay must be bit-identical"
    );

    // Energy independence: -12 dB gain scale must preserve L2 harmonic ratios identically.
    let quiet = render_dynamic_performance(&ca, ref_a.len(), false, false, 0.25).expect("quiet");
    let cq =
        analyze_dynamic_performance_cues(&quiet, rate, 440.0, 0.08, 1.68, &cfg).expect("cues Q");
    let mid = ca.frames.len() / 2;
    assert!((ca.frames[mid].rel_harmonics[0] - cq.frames[mid].rel_harmonics[0]).abs() < 1.0e-3);

    // Acoustic identity separation: A mid H1 >> B mid H1, B mid H4 >> A mid H4.
    assert!(ca.frames[mid].rel_harmonics[0] > cb.frames[mid].rel_harmonics[0] * 2.0);
    assert!(cb.frames[mid].rel_harmonics[3] > ca.frames[mid].rel_harmonics[3] * 4.0);
}

#[test]
fn calibrated_4band_shaper_matches_unit_rms_across_sample_rates() {
    for &rate in &[44_100_u32, 48_000_u32, 96_000_u32] {
        for weights in [
            [1.0, 0.0, 0.0, 0.0],
            [0.25, 0.25, 0.25, 0.25],
            [0.05, 0.15, 0.30, 0.50],
        ] {
            let mut shaper = Calibrated4BandShaper::new(rate);
            let mut rng = 0xCAFE_BABE_1234_5678_u64;
            let n = 40_000_usize;
            let mut sq = 0.0_f64;
            for _ in 0..n {
                let s = shaper.next_sample(&mut rng, &weights);
                sq += s * s;
            }
            let rms = (sq / n as f64).sqrt();
            assert!(
                (rms - 1.0).abs() < 0.08,
                "rate={rate} weights={weights:?} rms={rms}"
            );
        }
    }
}

#[test]
fn detects_free_decay_and_handles_adaptive_windows_and_wide_slides() {
    let rate = 44_100_u32;
    let plucked = make_synth_tone(
        rate,
        2.0,
        0.05,
        1.90,
        196.0,
        &[(1, 0.9, 1.1), (2, 1.0, 1.4), (3, 0.7, 1.9), (4, 0.4, 2.5)],
        0.008,
        3.5e-5,
    );
    let cfg = DynamicAnalysisConfig {
        adaptive_window: true,
        inharmonicity_b: 3.5e-5,
        ..Default::default()
    };
    let cp =
        analyze_dynamic_performance_cues(&plucked, rate, 196.0, 0.05, 1.90, &cfg).expect("plucked");
    assert_eq!(cp.excitation_regime, ExcitationRegime::FreeDecay);
    assert!(cp.interior_drop_db < -6.0);

    // Short staccato note must adapt window cleanly without failing.
    let short_cfg = DynamicAnalysisConfig {
        adaptive_window: true,
        hop_s: 0.005,
        ..Default::default()
    };
    let short_note = make_synth_tone(
        rate,
        0.25,
        0.02,
        0.16,
        440.0,
        &[(1, 1.0, 0.1), (2, 0.5, 0.2)],
        0.0,
        0.0,
    );
    let cs = analyze_dynamic_performance_cues(&short_note, rate, 440.0, 0.02, 0.16, &short_cfg)
        .expect("short");
    assert!(cs.window_periods_used >= 5.5);
    cs.validate().expect("valid short");
}

#[test]
fn estimates_inharmonicity_and_preserves_pure_harmonic_zero() {
    let rate = 44_100_u32;
    let pure = make_synth_tone(
        rate,
        1.6,
        0.05,
        1.50,
        261.63,
        &[
            (1, 1.0, 0.4),
            (2, 0.8, 0.5),
            (3, 0.6, 0.6),
            (4, 0.5, 0.8),
            (5, 0.4, 1.0),
            (6, 0.3, 1.2),
            (7, 0.25, 1.4),
            (8, 0.2, 1.6),
            (9, 0.15, 1.8),
            (10, 0.12, 2.0),
        ],
        0.0,
        0.0,
    );
    let b_pure = estimate_inharmonicity_b(&pure, rate, 261.63, 0.05, 1.50);
    assert_eq!(b_pure, 0.0, "pure harmonic tone must yield B=0.0");

    let stiff = make_synth_tone(
        rate,
        1.6,
        0.05,
        1.50,
        261.63,
        &[
            (1, 1.0, 0.4),
            (2, 0.8, 0.5),
            (3, 0.6, 0.6),
            (4, 0.5, 0.8),
            (5, 0.4, 1.0),
            (6, 0.3, 1.2),
            (7, 0.25, 1.4),
            (8, 0.2, 1.6),
            (9, 0.15, 1.8),
            (10, 0.12, 2.0),
        ],
        0.0,
        2.0e-4,
    );
    let b_est = estimate_inharmonicity_b(&stiff, rate, 261.63, 0.05, 1.50);
    assert!(
        (b_est - 2.0e-4).abs() < 4.0e-5,
        "expected B~2.0e-4, got {b_est}"
    );
}

#[test]
fn fine_erb_spectral_shaper_conserves_unit_rms() {
    let rate = 44_100_u32;
    let edges = build_erb_band_edges(rate, 16);
    assert_eq!(edges.len(), 17);
    let mut shaper = SpectralNoiseShaper::new(rate, edges.clone());
    let mut rng = 0xDEAD_BEEF_1122_3344_u64;
    // Peak energy inside one narrow ERB band near ~2.2 kHz
    let target_b = find_band_index(&edges, 2200.0);
    let mut w = vec![0.0_f64; 16];
    w[target_b] = 1.0;
    let n = 32_768_usize;
    let mut sq = 0.0_f64;
    for _ in 0..n {
        let v = shaper.next_sample(&mut rng, &w);
        sq += v * v;
    }
    let rms = (sq / n as f64).sqrt();
    assert!((rms - 1.0).abs() < 0.08, "fine shaper rms={rms}");
}

#[test]
fn detects_blind_autonomous_events_without_external_hints() {
    let rate = 44_100_u32;
    let mut seq = make_synth_tone(
        rate,
        2.2,
        0.10,
        0.90,
        220.0,
        &[(1, 1.0, 0.2), (2, 0.6, 0.3), (3, 0.3, 0.4)],
        0.0,
        0.0,
    );
    let note2 = make_synth_tone(
        rate,
        2.2,
        1.20,
        2.00,
        440.0,
        &[(1, 1.0, 0.2), (2, 0.5, 0.3), (3, 0.25, 0.4)],
        0.0,
        0.0,
    );
    for (d, s) in seq.iter_mut().zip(note2.iter()) {
        *d += *s;
    }
    let events = detect_autonomous_events(&seq, rate);
    assert_eq!(events.len(), 2, "expected 2 events, got {events:?}");
    assert!((events[0].2 - 220.0).abs() < 3.0, "ev0 f0={}", events[0].2);
    assert!((events[1].2 - 440.0).abs() < 5.0, "ev1 f0={}", events[1].2);
}

#[test]
fn rejects_invalid_noise_bands_and_malformed_fine_band_profiles() {
    let rate = 44_100_u32;
    let tone = make_synth_tone(rate, 0.5, 0.05, 0.45, 440.0, &[(1, 1.0, 0.2)], 0.0, 0.0);
    let bad_cfg = DynamicAnalysisConfig {
        noise_bands: 6,
        ..Default::default()
    };
    assert!(analyze_dynamic_performance_cues(&tone, rate, 440.0, 0.05, 0.45, &bad_cfg).is_err());

    let good_cfg = DynamicAnalysisConfig {
        noise_bands: 12,
        ..Default::default()
    };
    let mut prof =
        analyze_dynamic_performance_cues(&tone, rate, 440.0, 0.05, 0.45, &good_cfg).unwrap();
    prof.validate().expect("valid 12-band profile");

    // Reversed time span must be rejected.
    let mut bad_time = prof.clone();
    bad_time.end_s = 0.01;
    assert!(bad_time.validate().is_err());

    // Non-monotonic band edges must be rejected.
    let mut bad_edges = prof.clone();
    if let Some(edges) = bad_edges.ap_band_edges_hz.as_mut() {
        edges.swap(2, 3);
    }
    assert!(bad_edges.validate().is_err());

    // Mismatched frame fine-weight length must be rejected.
    prof.frames[0].ap_weights_fine = Some(vec![1.0; 4]);
    assert!(prof.validate().is_err());
}

#[test]
fn validates_and_replays_blind_bundles_across_edge_cases() {
    let rate = 44_100_u32;
    let cfg = DynamicAnalysisConfig {
        adaptive_window: true,
        follow_pitch: true,
        noise_bands: 16,
        max_harmonics: 16,
        ..Default::default()
    };
    let n_total = (f64::from(rate) * 1.4).round() as usize;
    let note1 = make_synth_tone(
        rate,
        1.4,
        0.05,
        0.45,
        220.0,
        &[(1, 1.0, 0.3), (2, 0.5, 0.5), (3, 0.25, 0.7)],
        0.0,
        0.0,
    );
    let note2 = make_synth_tone(
        rate,
        1.4,
        0.85,
        1.30,
        330.0,
        &[(1, 1.0, 0.25), (2, 0.6, 0.4), (3, 0.3, 0.6)],
        0.0,
        0.0,
    );
    let p1 = analyze_dynamic_performance_cues(&note1, rate, 220.0, 0.05, 0.45, &cfg).unwrap();
    let p2 = analyze_dynamic_performance_cues(&note2, rate, 330.0, 0.85, 1.30, &cfg).unwrap();

    // Empty bundle renders exact silence.
    let empty = DynamicPerformanceBundle {
        schema_version: 1,
        source_free: true,
        sample_rate: rate,
        total_samples: 1024,
        discovery_mode: "blind_autonomous_rms_autocorr".into(),
        events: vec![],
    };
    let empty_pcm = render_blind_bundle(&empty, true).unwrap();
    assert_eq!(empty_pcm.len(), 1024);
    assert!(empty_pcm.iter().all(|&s| s == 0.0));

    // Single-event bundle matches direct render_dynamic_performance bit-for-bit.
    let single = DynamicPerformanceBundle {
        schema_version: 1,
        source_free: true,
        sample_rate: rate,
        total_samples: n_total,
        discovery_mode: "blind_autonomous_rms_autocorr".into(),
        events: vec![p1.clone()],
    };
    let direct = render_dynamic_performance(&p1, n_total, true, false, 1.0).unwrap();
    let via_bundle = render_blind_bundle(&single, true).unwrap();
    assert_eq!(direct, via_bundle);

    // Multi-event bundle with silence gap keeps gap strictly silent and survives JSON round-trip.
    let multi = DynamicPerformanceBundle {
        schema_version: 1,
        source_free: true,
        sample_rate: rate,
        total_samples: n_total,
        discovery_mode: "blind_autonomous_rms_autocorr".into(),
        events: vec![p1, p2],
    };
    let pcm_a = render_blind_bundle(&multi, true).unwrap();
    let encoded = serde_json::to_vec(&multi).unwrap();
    let decoded: DynamicPerformanceBundle = serde_json::from_slice(&encoded).unwrap();
    let pcm_b = render_blind_bundle(&decoded, true).unwrap();
    assert_eq!(pcm_a, pcm_b);
    let gap_lo = (0.50 * f64::from(rate)) as usize;
    let gap_hi = (0.80 * f64::from(rate)) as usize;
    assert!(pcm_a[gap_lo..gap_hi].iter().all(|&s| s == 0.0));

    // Invalid bundles must be rejected before allocation/rendering.
    let mut bad_schema = multi.clone();
    bad_schema.schema_version = 99;
    assert!(render_blind_bundle(&bad_schema, true).is_err());

    let mut bad_source_free = multi.clone();
    bad_source_free.source_free = false;
    assert!(render_blind_bundle(&bad_source_free, true).is_err());

    let mut bad_rate = multi.clone();
    bad_rate.sample_rate = 0;
    assert!(render_blind_bundle(&bad_rate, true).is_err());

    let mut bad_mode = multi.clone();
    bad_mode.discovery_mode = "   ".into();
    assert!(render_blind_bundle(&bad_mode, true).is_err());

    let mut bad_len = multi.clone();
    bad_len.total_samples = (rate as usize).saturating_mul(3601);
    assert!(render_blind_bundle(&bad_len, true).is_err());

    let mut bad_ev_rate = multi.clone();
    bad_ev_rate.events[0].sample_rate = 48_000;
    assert!(render_blind_bundle(&bad_ev_rate, true).is_err());

    let mut bad_ts = multi.clone();
    bad_ts.events[0].frames[0].t_s = f64::NAN;
    assert!(render_blind_bundle(&bad_ts, true).is_err());

    let mut bad_ts_order = multi.clone();
    if bad_ts_order.events[0].frames.len() >= 2 {
        let t1 = bad_ts_order.events[0].frames[1].t_s;
        bad_ts_order.events[0].frames[0].t_s = t1 + 0.01;
        assert!(render_blind_bundle(&bad_ts_order, true).is_err());
    }

    let mut bad_harm = multi;
    bad_harm.events[0].frames[0].rel_harmonics[0] = f64::NAN;
    assert!(render_blind_bundle(&bad_harm, true).is_err());
}

#[test]
fn select_analysis_window_stays_finite_on_zero_rate_and_non_finite_hints() {
    let mut cfg = DynamicAnalysisConfig::default();
    let (w0, p0) = select_analysis_window(0, f64::NAN, 0, &cfg);
    assert!((512..=8192).contains(&w0));
    assert!(p0.is_finite() && p0 > 0.0);

    cfg.target_periods = f64::INFINITY;
    let (w1, p1) = select_analysis_window(48_000, f64::INFINITY, 200, &cfg);
    assert!((64..=8192).contains(&w1));
    assert!(p1.is_finite() && p1 > 0.0);
}

#[test]
fn erb_edges_inharmonicity_and_eof_odd_rms_window_stay_safe() {
    let edges0 = build_erb_band_edges(44_100, 0);
    assert_eq!(edges0.len(), 1);
    assert!(edges0[0].is_finite());

    let tone = vec![0.1_f32; 8_192];
    assert_eq!(estimate_inharmonicity_b(&tone, 0, 220.0, 0.0, 0.1), 0.0);
    assert_eq!(
        estimate_inharmonicity_b(&tone, 44_100, f64::NAN, 0.0, 0.1),
        0.0
    );
    assert_eq!(
        estimate_inharmonicity_b(&tone, 44_100, 220.0, f64::NAN, 0.1),
        0.0
    );

    let rate = 44_100_u32;
    let sig = make_synth_tone(
        rate,
        0.5,
        0.0,
        0.5,
        201.0,
        &[(1, 1.0, 0.1), (2, 0.5, 0.1)],
        0.0,
        0.0,
    );
    let cfg = DynamicAnalysisConfig {
        hop_s: 0.001,
        ..DynamicAnalysisConfig::default()
    };
    let profile = analyze_dynamic_performance_cues(&sig, rate, 201.0, 0.0, 0.5, &cfg)
        .expect("odd rms_win_len at EOF must not panic");
    assert!(!profile.frames.is_empty());
}

#[test]
fn calibrated_shaper_flushes_subnormals_and_bundle_sum_stays_finite() {
    let mut shaper = Calibrated4BandShaper::new(48_000);
    shaper.prev_lp = [1.0e-300, -1.0e-300, 1.0e-20];
    let mut rng = 0x9e37_79b9_7f4a_7c15_u64;
    let out = shaper.next_sample(&mut rng, &[0.25, 0.25, 0.25, 0.25]);
    assert!(out.is_finite());
    for state in shaper.prev_lp {
        assert!(state == 0.0 || state.abs() >= 1.0e-15);
    }

    let rate = 48_000_u32;
    let sig = make_synth_tone(rate, 0.1, 0.0, 0.1, 220.0, &[(1, 1.0, 0.1)], 0.0, 0.0);
    let cfg = DynamicAnalysisConfig::default();
    let prof = analyze_dynamic_performance_cues(&sig, rate, 220.0, 0.0, 0.1, &cfg).unwrap();
    let bundle = DynamicPerformanceBundle {
        schema_version: 1,
        source_free: true,
        discovery_mode: "regression".into(),
        sample_rate: rate,
        total_samples: 4_800,
        events: vec![prof.clone(), prof],
    };
    let mixed = render_blind_bundle(&bundle, true).unwrap();
    assert_eq!(mixed.len(), 4_800);
    assert!(mixed
        .iter()
        .all(|&s| s.is_finite() && (s == 0.0 || f64::from(s).abs() >= 1.0e-15)));
}

#[test]
fn extreme_finite_timestamps_never_overflow_harmonic_span_guards() {
    let buf = vec![0.25_f32; 4096];
    assert!(measure_note_harmonics(&buf, 48_000, 1.0e18, 2.0e18, 440.0, false).is_none());
    assert_eq!(
        estimate_inharmonicity_b(&buf, 48_000, 440.0, 1.0e18, 2.0e18),
        0.0
    );
    assert!(analyze_dynamic_performance_cues(
        &buf,
        48_000,
        440.0,
        1.0e18,
        2.0e18,
        &DynamicAnalysisConfig::default()
    )
    .is_err());
}
