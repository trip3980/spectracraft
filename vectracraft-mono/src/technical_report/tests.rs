// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `technical_report`.
use super::*;

#[test]
fn blind_after_report_is_completely_independent_of_before_input() {
    let rate = 48_000_u32;
    let n = rate as usize * 2;
    let clean: Vec<f32> = (0..n)
        .map(|i| (0.25 * (TAU * 440.0 * i as f64 / f64::from(rate)).sin()) as f32)
        .collect();
    let noisy_dc: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            (0.08 + 0.15 * (TAU * 60.0 * t).sin() + 0.25 * (TAU * 440.0 * t).sin()) as f32
        })
        .collect();

    let rep_a = build_technical_report(&clean, &clean, rate, "A", "bypass").unwrap();
    let rep_b = build_technical_report(&noisy_dc, &clean, rate, "B", "cleaned").unwrap();

    // After report MUST be byte-for-byte identical regardless of Before input!
    assert_eq!(rep_a.after, rep_b.after);
    assert!(rep_b.before.dc_present);
    assert!(!rep_b.after.dc_present);
    assert!(
        rep_b
            .comparison
            .deltas
            .iter()
            .any(|d| d.metric == "DC offset" && d.summary.contains("DC removed")),
        "Expected DC removal delta: {:?}",
        rep_b.comparison.deltas
    );
}

#[test]
fn dropout_detector_catches_mid_tone_dropouts_and_ignores_musical_rests() {
    let rate = 48_000_u32;
    let fs = f64::from(rate);
    let n = rate as usize * 2;
    // 1. Steady tone with an abrupt 20 ms zero dropout in the middle -> MUST detect >= 1 dropout
    let mut with_dropout: Vec<f32> = (0..n)
        .map(|i| (0.3 * (TAU * 330.0 * i as f64 / fs).sin()) as f32)
        .collect();
    for s in &mut with_dropout[48_000..49_200] {
        *s = 0.0;
    }
    let rep_drop = analyze_after_blind(&with_dropout, rate).unwrap();
    assert!(
        rep_drop.dropout_count >= 1,
        "Expected genuine abrupt 25 ms mid-tone dropout to be caught"
    );

    // 2. Clean plucked notes that naturally decay into short musical rests -> 0 dropouts
    let mut plucked = vec![0.0_f32; n];
    for note_idx in 0..4 {
        let start = note_idx * 24_000;
        let len = 19_200; // 400 ms note followed by 100 ms rest
        for j in 0..len {
            let t = j as f64 / fs;
            let env = (1.0 - (-t / 0.004).exp()) * (-t / 0.09).exp();
            plucked[start + j] = (0.35 * env * (TAU * 220.0 * t).sin()) as f32;
        }
    }
    let rep_plucked = analyze_after_blind(&plucked, rate).unwrap();
    assert_eq!(
        rep_plucked.dropout_count, 0,
        "Natural plucked-note decay into musical rests must not be misclassified as dropouts"
    );
}

#[test]
fn viewer_plots_align_timelines_when_after_preserves_room_tail() {
    let rate = 48_000_u32;
    let before_n = rate as usize;
    let tail_n = rate as usize / 4;
    let before: Vec<f32> = (0..before_n)
        .map(|i| (0.25 * (TAU * 440.0 * i as f64 / f64::from(rate)).sin()) as f32)
        .collect();
    let mut after = before.clone();
    for j in 0..tail_n {
        let env = (-(j as f64) / (0.06 * f64::from(rate))).exp();
        after.push((0.15 * env * (TAU * 440.0 * j as f64 / f64::from(rate)).sin()) as f32);
    }

    let report =
        build_technical_report(&before, &after, rate, "Tail alignment", "room tail").unwrap();
    assert_eq!(report.before.samples, before_n);
    assert_eq!(report.after.samples, before_n + tail_n);
    assert!((report.plots.duration_s - 1.25).abs() < 1e-4);
    let last_t = *report.plots.upper_band.times_s.last().unwrap();
    assert!(
        f64::from(last_t) > 1.20 && f64::from(last_t) <= 1.25,
        "times_s must span the full tail-preserved timeline, got last_t={last_t}"
    );
    // Zero-padded tail region in before waveform is silent while after waveform shows tail
    let tail_bin = report.plots.waveform_bins - 10;
    assert_eq!(report.plots.waveform_before[tail_bin], [0.0, 0.0]);
    assert!(
        report.plots.waveform_after[tail_bin][1] - report.plots.waveform_after[tail_bin][0] > 1e-4
    );
}

#[test]
fn technical_report_handles_high_rates_and_isolated_nan_samples_without_panic_or_nan_cepstrum() {
    assert_eq!(
        probe_narrowband_tone_db(&[0.1; 1024], f64::NAN, 60.0),
        -120.0
    );
    assert_eq!(
        probe_narrowband_tone_db(&[0.1; 1024], 48_000.0, f64::NAN),
        -120.0
    );
    assert!(analyze_before_blind(&[0.1; 4096], 384_000).is_ok());
    assert!(analyze_before_blind(&[0.1; 4096], 768_000).is_err());

    let rate = 192_000_u32;
    let n = 48_000_usize;
    let mut sig: Vec<f32> = (0..n)
        .map(|i| (0.3 * (TAU * 440.0 * i as f64 / f64::from(rate)).sin()) as f32)
        .collect();
    sig[100] = f32::NAN;
    let rep = analyze_before_blind(&sig, rate).expect("192 kHz blind report must succeed");
    assert!(rep
        .signatures
        .spatial
        .direct_to_reverberant_ratio_db
        .is_finite());
    if let Some(dist_ft) = rep.signatures.spatial.estimated_mic_distance_ft {
        assert!(dist_ft.is_finite());
    }
    if let Some(delay_ms) = rep.signatures.spatial.early_reflection_delay_ms {
        assert!(delay_ms.is_finite());
    }
}

#[test]
fn low_rate_8khz_suppresses_above_nyquist_bands_and_matches_before_after_rt60() {
    let rate = 8_000_u32;
    let n = rate as usize * 2;
    let mut sig = vec![0.0_f32; n];
    // Tone near Nyquist (3_800 Hz) plus decaying tail so Nyquist bin has strong power while >= 5 kHz is above Nyquist.
    for (i, slot) in sig.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        let env = if t < 0.8 {
            0.35
        } else {
            0.35 * (-(t - 0.8) / 0.14).exp()
        };
        *slot = (env * ((TAU * 440.0 * t).sin() + 0.8 * (TAU * 3_800.0 * t).sin())) as f32;
    }

    let rep = build_technical_report(&sig, &sig, rate, "8k Parity", "bypass")
        .expect("8 kHz technical report");
    for (&fc, &db) in THIRD_OCTAVE_CENTERS_HZ
        .iter()
        .zip(rep.before.third_octave_dbfs.iter())
    {
        if fc >= 5_000.0 {
            assert_eq!(
                db, -120.0,
                "above-Nyquist 1/3-octave band {fc} Hz at 8 kHz rate must stay at -120.0 dBFS floor, got {db}"
            );
        }
    }
    assert!(
        !rep.before
            .mic_room_signature
            .contains("steep high-frequency rolloff"),
        "8 kHz rate has no 8-20 kHz air band and must not falsely infer mic HF rolloff: {}",
        rep.before.mic_room_signature
    );
    assert_eq!(
        rep.before.estimated_rt60_s, rep.after.room_tail_rt60_s,
        "identical audio must produce identical Before and After RT60 estimates"
    );
}
