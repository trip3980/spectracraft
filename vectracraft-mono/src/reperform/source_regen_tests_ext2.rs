// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Extended source-catalog passband and micro-buffer Stage 1 regression tests.
use super::*;
use std::f64::consts::TAU;

#[test]
fn all_138_sources_map_without_guitar_defaulting_and_separate_acoustic_passbands() {
    let sources = crate::studio_catalog::source_catalog();
    assert_eq!(sources.len(), 138);
    assert_eq!(
        crate::studio_catalog::default_unspecified_source_index(&sources),
        0
    );
    assert_eq!(
        sources[0].id,
        crate::studio_catalog::DEFAULT_UNSPECIFIED_SOURCE_ID
    );

    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    for src in &sources {
        let desc = describe_source_capability(src);
        *counts.entry(desc.capability_id.clone()).or_insert(0) += 1;

        // Every entry routed to GuitarPitched must genuinely be a guitar or guitar amp/cabinet.
        if desc.capability == SourceAnalysisCapability::GuitarPitched {
            assert!(
                src.id.contains("guitar"),
                "Non-guitar entry '{}' ({}) must not route through GuitarPitched",
                src.name,
                src.id
            );
        }

        // Acoustic passbands (cabinets, unpitched percussion, whisper air bands) must NEVER
        // be mislabeled as musical fundamental pitch compasses.
        match desc.range_semantics {
            CatalogRangeSemantics::CabinetChainPassband
            | CatalogRangeSemantics::BroadbandPercussionBandwidth
            | CatalogRangeSemantics::WhisperTurbulenceBandwidth
            | CatalogRangeSemantics::EnsembleCompositeCompass
            | CatalogRangeSemantics::Unspecified => {
                assert!(
                    desc.published_fundamental_range_hz.is_none(),
                    "Entry '{}' ({:?}) must not expose non-fundamental range as published_fundamental_range_hz",
                    src.id,
                    desc.range_semantics
                );
            }
            CatalogRangeSemantics::MusicalFundamentalCompass => {
                assert!(
                    desc.published_fundamental_range_hz.is_some(),
                    "Pitched musical entry '{}' must retain its published_fundamental_range_hz",
                    src.id
                );
            }
        }
    }

    // Exact 138-entry distribution across all 15 capability classes.
    assert_eq!(
        counts.get("neutral_single_source_pitched_32_2200hz_hp24hz"),
        Some(&1)
    );
    assert_eq!(
        counts.get("pitched_guitar_analyzer_75_1400hz_hp65hz"),
        Some(&17)
    );
    assert_eq!(
        counts.get("plucked_extended_pitched_30_3200hz_hp24hz"),
        Some(&11)
    );
    assert_eq!(counts.get("low_register_bass_28_420hz_hp22hz"), Some(&7));
    assert_eq!(counts.get("bowed_low_wide_36_1600hz_hp28hz"), Some(&5));
    assert_eq!(counts.get("bowed_high_pitched_125_3200hz_hp95hz"), Some(&5));
    assert_eq!(
        counts.get("woodwind_flute_pitched_120_4200hz_hp95hz"),
        Some(&10)
    );
    assert_eq!(
        counts.get("woodwind_reed_pitched_28_1800hz_hp22hz"),
        Some(&11)
    );
    assert_eq!(counts.get("brass_pitched_28_1600hz_hp22hz"), Some(&13));
    assert_eq!(
        counts.get("keyboard_struck_pitched_27_5_4200hz_hp22hz"),
        Some(&6)
    );
    assert_eq!(
        counts.get("keyboard_sustained_pitched_32_4200hz_hp25hz"),
        Some(&5)
    );
    assert_eq!(
        counts.get("pitched_percussion_modal_55_4200hz_hp42hz"),
        Some(&6)
    );
    assert_eq!(
        counts.get("solo_voice_60_1100hz_harmonic_stochastic"),
        Some(&18)
    );
    assert_eq!(counts.get("unpitched_percussion_transient_hits"), Some(&18));
    assert_eq!(counts.get("unsupported_source_capability"), Some(&5));
}

#[test]
fn stage1_handles_8k_to_384k_micro_buffers_prompt_cancellation_and_subnormal_free_tails() {
    let sources = crate::studio_catalog::source_catalog();
    let acoustic = sources
        .iter()
        .find(|s| {
            s.regen_model.family_kind == crate::studio_catalog::SourceRegenKind::PluckedAcoustic
        })
        .expect("acoustic source");
    let bowed = sources
        .iter()
        .find(|s| s.name == "Cello")
        .expect("cello source");

    // 1. NaN/Inf poison and invalid sample rates (0, 7999, 384001 Hz) reject cleanly.
    for bad_rate in [0_u32, 7_999, 384_001] {
        assert!(analyze_guitar(&[0.1; 128], bad_rate).is_err());
        assert!(analyze_for_source(&[0.1; 128], bad_rate, bowed).is_err());
        assert!(analyze_unpitched_percussion(&[0.1; 128], bad_rate).is_err());
    }
    assert!(analyze_guitar(&[], 48_000).is_err());
    assert!(analyze_guitar(&[0.1, f32::NAN, 0.1], 48_000).is_err());
    assert!(analyze_for_source(&[0.1, f32::INFINITY, 0.1], 48_000, bowed).is_err());

    // 2. Micro-buffers (1, 3, 511 samples) across 8 kHz and 384 kHz analyze, validate, round-trip JSON, and synthesize.
    for rate in [8_000_u32, 384_000_u32] {
        for len in [1_usize, 3_usize, 511_usize] {
            let micro: Vec<f32> = (0..len)
                .map(|i| 0.2 * (TAU * 220.0 * i as f64 / f64::from(rate)).sin() as f32)
                .collect();
            let (perf, _) = analyze_for_source(&micro, rate, acoustic).unwrap();
            perf.validate_source_free_packet().unwrap();
            let json = serde_json::to_vec(&perf).unwrap();
            let restored: Performance = serde_json::from_slice(&json).unwrap();
            restored.validate_source_free_packet().unwrap();
            let dry = restored.synthesize_dry_for_source(acoustic).unwrap();
            assert_eq!(dry.len(), len);
            assert!(dry.iter().all(|v| v.is_finite() && !v.is_subnormal()));
        }
    }

    // 3. 384 kHz pitched guitar + YIN bowed analysis, vector-clock retargeting, and subnormal-free 10,000-sample silence decay.
    let rate_384k = 384_000_u32;
    let note_samples = 96_000_usize; // 250 ms active note at 384 kHz
    let total_samples = note_samples + 16_000; // >10,000-sample post-note digital silence tail
    let mut sig_384k = vec![0.0_f32; total_samples];
    for (i, slot) in sig_384k.iter_mut().take(note_samples).enumerate() {
        let t = i as f64 / f64::from(rate_384k);
        let env = (t / 0.008).min(1.0) * (-2.2 * t).exp();
        *slot = (0.30
            * env
            * ((TAU * 220.0 * t).sin()
                + 0.45 * (TAU * 440.0 * t).sin()
                + 0.22 * (TAU * 660.0 * t).sin())) as f32;
    }
    let (perf_384k, _) = analyze_for_source(&sig_384k, rate_384k, acoustic).unwrap();
    assert!(
        !perf_384k.notes.is_empty(),
        "expected detected 220 Hz note at 384 kHz"
    );
    let med_hz = dsp::median(&perf_384k.notes[0].hz);
    assert!(
        (med_hz - 220.0).abs() < 4.0,
        "expected ~220 Hz at 384 kHz, got {med_hz:.2} Hz"
    );
    let dry_384k = perf_384k.synthesize_dry_for_source(acoustic).unwrap();
    assert_eq!(dry_384k.len(), total_samples);
    assert!(dry_384k.iter().all(|v| v.is_finite() && !v.is_subnormal()));

    // Retarget 8 kHz packet -> 384 kHz vector clock and rasterize cleanly.
    let perf_8k = perf_384k.retarget_vector_clock(8_000).unwrap();
    let retargeted_384k = perf_8k.retarget_vector_clock(384_000).unwrap();
    let dry_retargeted = retargeted_384k
        .synthesize_dry_with_instructions_at_rate(
            bowed,
            &VoicingControls::default(),
            None,
            384_000,
            None,
        )
        .unwrap();
    assert_eq!(dry_retargeted.len(), retargeted_384k.samples);
    assert!(dry_retargeted
        .iter()
        .all(|v| v.is_finite() && !v.is_subnormal()));

    // 4. Cooperative cancellation aborts promptly during both downsampling and mid-note single long-note synthesis.
    let pre_cancelled = crate::app_jobs::CancellationToken::new();
    pre_cancelled.cancel();
    assert!(
        analyze_for_source_cancellable(&sig_384k, rate_384k, acoustic, Some(&pre_cancelled))
            .is_err()
    );
    assert!(
        analyze_for_source_cancellable(&sig_384k, rate_384k, bowed, Some(&pre_cancelled)).is_err()
    );
    let single_long_note = Performance {
        rate: 384_000,
        samples: 384_000 * 20,
        hop_s: 0.010,
        notes: vec![Note {
            string_id: None,
            re_picks: None,
            start: 0.0,
            end: 20.0,
            hz: vec![220.0; 2_000],
            level_steps: vec![0.25; 2_000],
            _accent: None,
            shape: Shape::default(),
        }],
        frame_evidence: Vec::new(),
        voice_track: None,
    };
    let mid_cancel = crate::app_jobs::CancellationToken::new();
    let trigger = mid_cancel.clone();
    let cancel_handle = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(5));
        trigger.cancel();
    });
    let synth_res = single_long_note.synthesize_dry_with_instructions(
        bowed,
        &VoicingControls::default(),
        None,
        Some(&mid_cancel),
    );
    cancel_handle.join().unwrap();
    assert!(
        synth_res.is_err(),
        "mid-note cancellation during single 20s 384 kHz note must abort synthesis with Err"
    );
}

#[test]
fn wave3b_boundary_zero_hz_384k_report_and_voice_subnormal_flush_hold() {
    // #23: boundary_evidence must ignore non-positive Hz without NaN/Inf divide-by-zero.
    let rate = 48_000_u32;
    let src = vec![0.0_f32; 4_800];
    let perf = Performance {
        rate,
        samples: src.len(),
        hop_s: 0.005,
        notes: vec![Note {
            start: 0.01,
            end: 0.03,
            hz: vec![0.0, 220.0, 0.0, 440.0],
            level_steps: vec![0.1, 0.1, 0.1, 0.1],
            re_picks: None,
            string_id: None,
            _accent: None,
            shape: Shape::default(),
        }],
        frame_evidence: Vec::new(),
        voice_track: None,
    };
    if let Ok(ev) = perf.boundary_evidence(&src, rate) {
        assert!(ev
            .iter()
            .all(|row| row.from_hz.is_finite() && row.to_hz.is_finite()));
    }

    // #26: measure_single_signal_blind must accept 384 kHz audio.
    let hi_rate = vec![0.1_f32; 8_192];
    let before = crate::technical_report::analyze_before_blind(&hi_rate, 384_000)
        .expect("384 kHz blind analysis");
    assert_eq!(before.sample_rate, 384_000);

    // #29: voice synthesis must flush tiny < 1e-15 values to exact 0.0.
    let quiet_track = crate::voice_model::VoiceTrack {
        version: 1,
        sample_rate: 48_000,
        original_frames: 2_400,
        hop_samples: 240,
        seed: 7,
        frames: (0..11)
            .map(|idx| crate::voice_model::VoiceFrame {
                time_s: idx as f32 * 0.005,
                state: crate::voice_model::VoiceFrameState::Voiced,
                f0_hz: Some(220.0),
                rms: 1.0e-20,
                voicing_confidence: 0.9,
                spectral_envelope_db: [-60.0; crate::voice_model::VOICE_ENVELOPE_BANDS],
                aperiodicity: [0.0; crate::voice_model::VOICE_APERIODICITY_BANDS],
            })
            .collect(),
    };
    let rendered =
        crate::voice_model::synthesize_solo_voice(&quiet_track, &VoicingControls::default())
            .expect("quiet voice synth");
    assert!(rendered.iter().all(|&x| x == 0.0 || x.abs() >= 1.0e-15));
}
