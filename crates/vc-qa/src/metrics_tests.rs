// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit and adversarial verification tests for `crates/vc-qa/src/metrics.rs`.

use super::*;
use std::f64::consts::TAU;

fn sine_wave(rate: u32, dur_s: f64, hz: f64, peak: f64) -> Vec<f32> {
    let n = (f64::from(rate) * dur_s).round() as usize;
    (0..n)
        .map(|i| (peak * (TAU * hz * i as f64 / f64::from(rate)).sin()) as f32)
        .collect()
}

#[test]
fn fixed_gates_detect_timing_and_tonal_mismatch() {
    let rate = 48000;
    let x: Vec<_> = (0..48000)
        .map(|i| {
            if i < 4800 {
                0.
            } else {
                (0.2 * (-((i - 4800) as f64) / 18000.).exp()
                    * (std::f64::consts::TAU * 440. * i as f64 / rate as f64).sin())
                    as f32
            }
        })
        .collect();
    assert!(frozen_score(&x, &x, rate, true).unwrap().failed.is_empty());
    let mut delayed = vec![0.; x.len()];
    delayed[480..].copy_from_slice(&x[..x.len() - 480]);
    assert!(frozen_score(&x, &delayed, rate, true)
        .unwrap()
        .failed
        .contains(&"attack_ms".into()));
    let y: Vec<_> = x
        .iter()
        .enumerate()
        .map(|(i, v)| v * (std::f64::consts::TAU * 800. * i as f64 / rate as f64).cos() as f32)
        .collect();
    assert!(frozen_score(&x, &y, rate, true)
        .unwrap()
        .failed
        .contains(&"peak_share_db".into()));
}

#[test]
fn envelope_landmarks_stft_and_criteria_guard_zero_and_empty_inputs() {
    assert!(envelope(&[0.5; 16], 0).is_empty());
    assert!(landmarks(&[0.5; 16], 0).is_empty());
    assert!(landmarks(&[0.5; 16], 100).is_empty());
    let (f, t, z) = stft(&[0.5; 16], 44_100, 0, 128);
    assert!(f.is_empty() && t.is_empty() && z.is_empty());
    let (f2, t2, z2) = stft(&[0.5; 16], 44_100, 64, 0);
    assert!(f2.is_empty() && t2.is_empty() && z2.is_empty());
    let (f3, t3, z3) = stft(&[0.5; 16], 0, 64, 16);
    assert!(f3.is_empty() && t3.is_empty() && z3.is_empty());
    assert!(
        criteria_from_pitch_tracks(&[0.0; 16], &[0.0; 16], 44_100, 16, &[], &[], &[], &[])
            .is_err()
    );
}

#[test]
fn v11_artifact_measurement_known_sine_silence_short_and_malformed() {
    let rate = 48_000_u32;
    let sig = sine_wave(rate, 2.0, 1000.0, 0.1);
    let m = compute_artifact_measurement(7, "sha-1k".into(), &sig, 1, rate).unwrap();
    assert_eq!(m.validity, MeasurementValidity::Valid);
    assert_eq!(m.artifact_id, 7);
    assert_eq!(m.artifact_sha256, "sha-1k");
    assert!((m.sample_peak_dbfs.unwrap() - (-20.0)).abs() < 0.05);
    assert!((m.rms_dbfs.unwrap() - (-23.01)).abs() < 0.05);
    assert!((m.crest_factor_db.unwrap() - 3.01).abs() < 0.05);
    let spec = m.spectral.as_ref().expect("spectral distribution");
    assert!(spec.mid_pct > 95.0, "1 kHz sine must sit in mid band");
    assert!((spec.centroid_hz.unwrap() - 1000.0).abs() < 35.0);

    let json = serde_json::to_string(&m).unwrap();
    assert!(!json.contains("NaN") && !json.contains("Infinity"));

    #[cfg(feature = "loudness")]
    {
        assert!(m.loudness.available);
        assert_eq!(m.loudness.validity, MeasurementValidity::Valid);
        let lufs = m.loudness.integrated_lufs.expect("integrated LUFS");
        assert!(
            (lufs - (-23.01)).abs() < 0.15,
            "expected ~-23.01 LUFS for mono 1 kHz -20 dBFS peak sine, got {lufs:.2}"
        );
        let tp = m.loudness.true_peak_dbfs.expect("true peak dBTP");
        assert!(
            (tp - (-20.0)).abs() < 0.15,
            "expected ~-20.0 dBTP, got {tp:.2}"
        );
    }

    let silence = vec![0.0_f32; rate as usize];
    let ms = compute_artifact_measurement(8, "sha-sil".into(), &silence, 1, rate).unwrap();
    assert_eq!(ms.validity, MeasurementValidity::Silent);
    assert!(ms.sample_peak_dbfs.is_none());
    assert!(ms.rms_dbfs.is_none());
    assert!(ms.loudness.integrated_lufs.is_none());

    let short = sine_wave(rate, 0.05, 1000.0, 0.25);
    let mshort = compute_artifact_measurement(9, "sha-short".into(), &short, 1, rate).unwrap();
    assert_eq!(mshort.validity, MeasurementValidity::InsufficientDuration);
    assert!(mshort.sample_peak_dbfs.is_some());
    assert!(mshort.rms_dbfs.is_some());
    assert!(mshort.loudness.integrated_lufs.is_none());

    for r in [44_100_u32, 96_000_u32] {
        let mono = sine_wave(r, 1.0, 440.0, 0.2);
        let mut stereo = Vec::with_capacity(mono.len() * 2);
        for s in mono {
            stereo.push(s);
            stereo.push(s);
        }
        let mst = compute_artifact_measurement(10, "sha-st".into(), &stereo, 2, r).unwrap();
        assert_eq!(mst.channels, 2);
        assert_eq!(mst.sample_rate, r);
        assert_eq!(mst.validity, MeasurementValidity::Valid);
    }

    assert!(compute_artifact_measurement(11, "bad".into(), &[f32::NAN; 100], 1, rate).is_err());
    assert!(compute_artifact_measurement(12, "bad".into(), &[0.0; 100], 0, rate).is_err());
    assert!(compute_artifact_measurement(13, "bad".into(), &[0.0; 100], 1, 200).is_err());
}

#[test]
fn a10_stereo_antiphase_correlated_unequal_and_single_sided_psd() {
    let rate = 48_000_u32;
    let mono_1k = sine_wave(rate, 1.0, 1000.0, 0.25);

    let mut antiphase = Vec::with_capacity(mono_1k.len() * 2);
    for &s in &mono_1k {
        antiphase.push(s);
        antiphase.push(-s);
    }
    let m_anti =
        compute_artifact_measurement(21, "sha-anti".into(), &antiphase, 2, rate).unwrap();
    assert_eq!(m_anti.validity, MeasurementValidity::Valid);
    let spec_anti = m_anti
        .spectral
        .as_ref()
        .expect("antiphase stereo must still produce valid per-channel energy PSD");
    assert!(
        spec_anti.mid_pct > 95.0,
        "1 kHz antiphase stereo must measure >95% mid-band energy, got {:.2}%",
        spec_anti.mid_pct
    );
    assert!(
        (spec_anti.centroid_hz.unwrap() - 1000.0).abs() < 35.0,
        "antiphase centroid must remain near 1000 Hz, got {:?}",
        spec_anti.centroid_hz
    );
    assert!(
        spec_anti.mono_fold_cancellation_db.unwrap() <= -60.0,
        "antiphase mono-fold diagnostic must report deep cancellation, got {:?}",
        spec_anti.mono_fold_cancellation_db
    );

    let mut correlated = Vec::with_capacity(mono_1k.len() * 2);
    for &s in &mono_1k {
        correlated.push(s);
        correlated.push(s);
    }
    let m_corr =
        compute_artifact_measurement(22, "sha-corr".into(), &correlated, 2, rate).unwrap();
    let spec_corr = m_corr.spectral.as_ref().unwrap();
    assert!((spec_corr.centroid_hz.unwrap() - 1000.0).abs() < 35.0);
    assert!(spec_corr.mono_fold_cancellation_db.unwrap().abs() < 0.05);

    let mut single_sided = Vec::with_capacity(mono_1k.len() * 2);
    for &s in &mono_1k {
        single_sided.push(s);
        single_sided.push(0.0);
    }
    let m_single =
        compute_artifact_measurement(23, "sha-single".into(), &single_sided, 2, rate).unwrap();
    let spec_single = m_single.spectral.as_ref().unwrap();
    assert!(spec_single.mid_pct > 95.0);
    assert!((spec_single.mono_fold_cancellation_db.unwrap() - (-3.01)).abs() < 0.1);

    let low_120 = sine_wave(rate, 1.0, 120.0, 0.25);
    let high_6k = sine_wave(rate, 1.0, 6000.0, 0.25);
    let mut split_lr = Vec::with_capacity(low_120.len() * 2);
    for (&l, &r) in low_120.iter().zip(&high_6k) {
        split_lr.push(l);
        split_lr.push(r);
    }
    let m_split =
        compute_artifact_measurement(24, "sha-split".into(), &split_lr, 2, rate).unwrap();
    let spec_split = m_split.spectral.as_ref().unwrap();
    assert!((spec_split.low_pct - 50.0).abs() < 2.0);
    assert!((spec_split.high_pct - 50.0).abs() < 2.0);
}

#[test]
fn rendered_pitch_observation_distinguishes_measured_hz_polyphony_and_mute() {
    let rate = 44_100;
    let tone_440 = sine_wave(rate, 1.0, 440.0, 0.35);
    let m_mono =
        compute_artifact_measurement(31, "sha-440".into(), &tone_440, 1, rate).unwrap();
    match m_mono.resolve_rendered_note_pitch(0.10, 0.90, false, false) {
        RenderedPitchObservation::MeasuredHz(hz) => {
            assert!(
                (hz - 440.0).abs() < 3.0,
                "expected ~440 Hz from rendered waveform, got {hz:.2} Hz"
            );
        }
        other => panic!("expected MeasuredHz(~440), got {other:?}"),
    }
    assert_eq!(
        m_mono.resolve_rendered_note_pitch(0.10, 0.90, false, true),
        RenderedPitchObservation::Muted
    );
    assert_eq!(
        m_mono.resolve_rendered_note_pitch(0.10, 0.90, true, false),
        RenderedPitchObservation::AmbiguousPolyphonic
    );

    let n = rate as usize;
    let triad: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            (0.22 * (TAU * 329.63 * t).sin()
                + 0.22 * (TAU * 415.30 * t).sin()
                + 0.22 * (TAU * 493.88 * t).sin()) as f32
        })
        .collect();
    let m_triad =
        compute_artifact_measurement(32, "sha-triad".into(), &triad, 1, rate).unwrap();
    assert_eq!(
        m_triad.resolve_rendered_note_pitch(0.10, 0.90, false, false),
        RenderedPitchObservation::AmbiguousPolyphonic
    );
}

#[test]
fn antiphase_stereo_and_multichannel_preserve_rendered_pitch_observation() {
    let rate = 48_000_u32;
    let mono_440 = sine_wave(rate, 1.0, 440.0, 0.35);

    let mut antiphase_stereo = Vec::with_capacity(mono_440.len() * 2);
    for &s in &mono_440 {
        antiphase_stereo.push(s);
        antiphase_stereo.push(-s);
    }
    let m_anti =
        compute_artifact_measurement(41, "anti".into(), &antiphase_stereo, 2, rate).unwrap();
    match m_anti.resolve_rendered_note_pitch(0.10, 0.90, false, false) {
        RenderedPitchObservation::MeasuredHz(hz) => {
            assert!(
                (hz - 440.0).abs() < 3.0,
                "antiphase stereo must preserve 440 Hz pitch measurement, got {hz:.2} Hz"
            );
        }
        other => panic!("expected MeasuredHz(~440) on antiphase stereo, got {other:?}"),
    }

    let mut quad_ch3 = Vec::with_capacity(mono_440.len() * 4);
    for &s in &mono_440 {
        quad_ch3.extend_from_slice(&[0.0, 0.0, 0.0, s]);
    }
    let m_quad =
        compute_artifact_measurement(42, "quad-ch3".into(), &quad_ch3, 4, rate).unwrap();
    match m_quad.resolve_rendered_note_pitch(0.10, 0.90, false, false) {
        RenderedPitchObservation::MeasuredHz(hz) => {
            assert!(
                (hz - 440.0).abs() < 3.0,
                "4-channel audio on channel index 3 must preserve 440 Hz pitch, got {hz:.2} Hz"
            );
        }
        other => panic!("expected MeasuredHz(~440) on 4-channel stream, got {other:?}"),
    }
}

#[cfg(feature = "loudness")]
#[test]
fn craft_audio_dsp_loudness_edge_cases_never_leak_zero_or_panic() {
    let bad_ch = compute_ebur128_loudness(&[0.1; 100], 0, 48_000, 1.0, false);
    assert!(!bad_ch.available);
    assert_eq!(bad_ch.validity, MeasurementValidity::UnsupportedConfig);

    let bad_sr = compute_ebur128_loudness(&[0.1; 100], 1, 500, 1.0, false);
    assert!(!bad_sr.available);
    assert_eq!(bad_sr.validity, MeasurementValidity::UnsupportedConfig);

    let empty = compute_ebur128_loudness(&[], 2, 48_000, 0.0, false);
    assert!(!empty.available);

    let partial = compute_ebur128_loudness(&[0.2], 2, 48_000, 0.0, false);
    assert!(!partial.available);

    let silence = compute_ebur128_loudness(&[0.0; 48_000], 1, 48_000, 1.0, true);
    assert_eq!(silence.validity, MeasurementValidity::Silent);
    assert!(silence.integrated_lufs.is_none());
    assert!(silence.short_term_max_lufs.is_none());
    assert!(silence.loudness_range_lu.is_none());
    assert!(silence.true_peak_dbfs.is_none());

    let one_sec = sine_wave(48_000, 1.0, 1_000.0, 0.25);
    let short_m = compute_ebur128_loudness(&one_sec, 1, 48_000, 1.0, false);
    assert!(short_m.available);
    assert!(short_m.true_peak_dbfs.is_some());
    assert!(short_m.short_term_max_lufs.is_none());
    assert!(short_m.loudness_range_lu.is_none());

    let mut stereo_odd = vec![0.1_f32; 48_000 * 2 + 1];
    stereo_odd[48_000 * 2] = 0.9;
    let odd_m = compute_ebur128_loudness(&stereo_odd, 2, 48_000, 1.0, false);
    assert!(odd_m.available);
    assert!(odd_m.true_peak_dbfs.is_some());
}

#[test]
fn adversarial_metrics_rejects_nan_gate_bypass_stft_div_zero_and_bad_pitch_windows() {
    let (times, freqs, frames) = stft(&[0.5_f32; 16], 48_000, 1, 4);
    assert!(
        times.is_empty() && freqs.is_empty() && frames.is_empty(),
        "stft(n=1) must return empty rather than NaN magnitudes"
    );

    let env = envelope(
        &[f32::NAN, 0.25, f32::INFINITY, -0.5, 0.1, 0.2, 0.3, 0.4],
        4,
    );
    assert!(
        env.iter().all(|v| v.is_finite() && *v >= 0.0),
        "envelope leaked non-finite sample: {env:?}"
    );

    let rate = 44_100;
    let tone = sine_wave(rate, 0.5, 440.0, 0.35);
    let mut m = compute_artifact_measurement(99, "sha-adv".into(), &tone, 1, rate).unwrap();
    assert_eq!(
        m.resolve_rendered_note_pitch(f64::NAN, 0.4, false, false),
        RenderedPitchObservation::NotMeasured
    );
    assert_eq!(
        m.resolve_rendered_note_pitch(0.0, f64::INFINITY, false, false),
        RenderedPitchObservation::NotMeasured
    );
    for pf in &mut m.pitch_frames {
        pf.f0_hz = Some(f64::NAN);
    }
    assert_eq!(
        m.resolve_rendered_note_pitch(0.1, 0.4, false, false),
        RenderedPitchObservation::Unresolved
    );
}
