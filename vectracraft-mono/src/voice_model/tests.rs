// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `voice_model`.
use super::*;
use crate::reperform::{NoteEditPatch, DRY_RENDER_INSTRUCTIONS_VERSION};

fn make_vowel(rate: u32, dur_s: f64, f0_hz: f64, vibrato_hz: f64, vibrato_cents: f64) -> Vec<f32> {
    let n = (f64::from(rate) * dur_s).round() as usize;
    let mut out = vec![0.0_f32; n];
    let mut phase = 0.0_f64;
    for (i, slot) in out.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        let env = (t / 0.025).min(1.0) * ((dur_s - t) / 0.035).clamp(0.0, 1.0);
        let inst_f0 = if vibrato_hz > 0.0 {
            f0_hz * 2.0_f64.powf((vibrato_cents * (TAU * vibrato_hz * t).sin()) / 1200.0)
        } else {
            f0_hz
        };
        phase = (phase + TAU * inst_f0 / f64::from(rate)) % TAU;
        let val = 0.26
            * env
            * (phase.sin()
                + 0.45 * (2.0 * phase).sin()
                + 0.25 * (3.0 * phase).sin()
                + 0.12 * (4.0 * phase).sin());
        *slot = val as f32;
    }
    out
}

#[test]
fn voice_model_tracks_gender_agnostic_low_and_high_registers_and_roundtrips_source_free() {
    let rate = 48_000;
    for target_f0 in [95.0_f64, 520.0_f64] {
        let sig = make_vowel(rate, 0.9, target_f0, 0.0, 0.0);
        let track = analyze_solo_voice(&sig, rate).expect("analyze_solo_voice");
        track
            .validate_source_free()
            .expect("valid source-free track");

        let voiced_f0s: Vec<f64> = track
            .frames
            .iter()
            .filter(|f| f.state == VoiceFrameState::Voiced)
            .filter_map(|f| f.f0_hz.map(f64::from))
            .collect();
        assert!(
            voiced_f0s.len() >= 60,
            "expected voiced frames for {target_f0} Hz, got {}",
            voiced_f0s.len()
        );
        let mut sorted = voiced_f0s.clone();
        sorted.sort_by(f64::total_cmp);
        let med = sorted[sorted.len() / 2];
        let cents_err = (1200.0 * (med / target_f0).log2()).abs();
        assert!(
            cents_err < 20.0,
            "expected median F0 near {target_f0} Hz, got {med:.2} Hz ({cents_err:.1} cents)"
        );

        // Serialize, drop original signal, deserialize, synthesize fresh audio.
        let json = serde_json::to_string(&track).expect("serialize VoiceTrack");
        drop(sig);
        let loaded: VoiceTrack = serde_json::from_str(&json).expect("deserialize VoiceTrack");
        let dry_a = synthesize_solo_voice(&loaded, &VoicingControls::default()).unwrap();
        let dry_b = synthesize_solo_voice(&loaded, &VoicingControls::default()).unwrap();
        let dry_c = synthesize_solo_voice_with_seed(
            &loaded,
            &VoicingControls::default(),
            DEFAULT_VOICE_SEED ^ 0x1234,
        )
        .unwrap();
        assert_eq!(dry_a.len(), loaded.original_frames);
        assert_eq!(
            dry_a, dry_b,
            "deterministic repeat render must match bit-for-bit"
        );
        assert_ne!(
            dry_a, dry_c,
            "distinct seed must produce distinct fresh phase/noise"
        );
        assert!(dry_a.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn voice_model_handles_unvoiced_fricatives_vibrato_and_silence_honestly() {
    let rate = 48_000;
    let silence = vec![0.0_f32; rate as usize / 2];
    let silent_track = analyze_solo_voice(&silence, rate).unwrap();
    assert!(silent_track
        .frames
        .iter()
        .all(|f| f.state == VoiceFrameState::Silence && f.f0_hz.is_none()));
    let silent_out = synthesize_solo_voice(&silent_track, &VoicingControls::default()).unwrap();
    assert!(silent_out.iter().all(|&v| v == 0.0));

    // Build voiced vibrato vowel -> unvoiced high-frequency fricative ('s') -> silence.
    let mut combined = make_vowel(rate, 0.6, 260.0, 5.5, 45.0);
    let mut rng = 0x91e1_0da5_c79e_7b1d_u64;
    let mut prev = 0.0_f64;
    for _ in 0..(rate as usize / 3) {
        rng = splitmix64(rng);
        let white = ((rng >> 11) as f64 / ((1_u64 << 53) as f64)) * 2.0 - 1.0;
        // High-pass difference emphasizes 4–12 kHz fricative band.
        let hp = 0.16 * (white - prev);
        prev = white;
        combined.push(hp as f32);
    }
    combined.extend(std::iter::repeat_n(0.0_f32, rate as usize / 4));

    let track = analyze_solo_voice(&combined, rate).unwrap();
    let voiced_count = track
        .frames
        .iter()
        .filter(|f| f.state == VoiceFrameState::Voiced)
        .count();
    let unvoiced_count = track
        .frames
        .iter()
        .filter(|f| f.state == VoiceFrameState::Unvoiced)
        .count();
    let silence_count = track
        .frames
        .iter()
        .filter(|f| f.state == VoiceFrameState::Silence)
        .count();
    assert!(
        voiced_count >= 40,
        "expected voiced frames, got {voiced_count}"
    );
    assert!(
        unvoiced_count >= 20,
        "expected unvoiced fricative frames, got {unvoiced_count}"
    );
    assert!(
        silence_count >= 15,
        "expected trailing silence frames, got {silence_count}"
    );

    let rendered = synthesize_solo_voice(&track, &VoicingControls::default()).unwrap();
    assert_eq!(rendered.len(), combined.len());
    let fric_start = (0.65 * f64::from(rate)) as usize;
    let fric_end = (0.88 * f64::from(rate)) as usize;
    let fric_rms = (rendered[fric_start..fric_end]
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum::<f64>()
        / (fric_end - fric_start) as f64)
        .sqrt();
    assert!(
        fric_rms > 0.015,
        "expected synthesized unvoiced fricative energy, got rms={fric_rms:.5}"
    );
    let tail_start = combined.len() - (rate as usize / 8);
    let tail_peak = rendered[tail_start..]
        .iter()
        .map(|v| v.abs())
        .fold(0.0_f32, f32::max);
    assert!(
        tail_peak < 1e-4,
        "expected trailing silence to remain silent, got peak={tail_peak}"
    );
}

#[test]
fn voice_track_validation_rejects_unsupported_version_dense_hops_and_malformed_data() {
    let mut track = analyze_solo_voice(&vec![0.0_f32; 4800], 48_000).unwrap();
    track.version = 99;
    assert!(track.validate_source_free().is_err());

    let mut track2 = analyze_solo_voice(&vec![0.0_f32; 4800], 48_000).unwrap();
    track2.frames[0].f0_hz = Some(440.0); // silence frame must not carry f0
    assert!(track2.validate_source_free().is_err());

    // A06: sample-rate dense hop (`hop_samples = 1`) must be rejected before synthesis.
    let dense = VoiceTrack {
        version: VOICE_TRACK_VERSION,
        sample_rate: 48_000,
        original_frames: 64,
        hop_samples: 1,
        seed: DEFAULT_VOICE_SEED,
        frames: (0..=64)
            .map(|i| VoiceFrame {
                time_s: i as f32 / 48_000.0,
                state: VoiceFrameState::Silence,
                f0_hz: None,
                voicing_confidence: 0.0,
                rms: 0.0,
                spectral_envelope_db: [-80.0; VOICE_ENVELOPE_BANDS],
                aperiodicity: [1.0; VOICE_APERIODICITY_BANDS],
            })
            .collect(),
    };
    assert!(dense.validate_source_free().is_err());

    // A06: mismatched frame coverage or non-monotonic timestamps must be rejected.
    let mut bad_count = analyze_solo_voice(&vec![0.0_f32; 4800], 48_000).unwrap();
    bad_count.frames.pop();
    assert!(bad_count.validate_source_free().is_err());

    let mut non_mono = analyze_solo_voice(&vec![0.0_f32; 4800], 48_000).unwrap();
    non_mono.frames[3].time_s = 0.005;
    assert!(non_mono.validate_source_free().is_err());
}

#[test]
fn a11_loud_peak_preserves_quiet_voiced_tail_and_subfloor_retains_measured_rms() {
    let rate = 48_000_u32;
    // 0.35 s near-0 dBFS loud vowel followed by 0.55 s quiet -55 dBFS coherent voiced tail.
    let mut sig = Vec::with_capacity(rate as usize);
    let mut phase = 0.0_f64;
    for i in 0..(rate as usize) {
        let t = i as f64 / f64::from(rate);
        let amp = if t < 0.35 {
            0.78 // ~ -2 dBFS peak
        } else if t < 0.90 {
            0.0018 // ~ -55 dBFS tail (well above -80 dBFS floor, previously erased by 0.0025 * global_peak!)
        } else {
            0.0
        };
        phase = (phase + TAU * 220.0 / f64::from(rate)) % TAU;
        let val = amp * (phase.sin() + 0.45 * (2.0 * phase).sin() + 0.2 * (3.0 * phase).sin());
        sig.push(val as f32);
    }
    let track = analyze_solo_voice(&sig, rate).expect("analyze mixed-level voice");
    let tail_voiced = track
        .frames
        .iter()
        .filter(|f| f.time_s >= 0.42 && f.time_s <= 0.82 && f.state == VoiceFrameState::Voiced)
        .count();
    assert!(
        tail_voiced >= 30,
        "quiet -55 dBFS coherent vocal tail must remain Voiced despite loud peak, got {tail_voiced}"
    );
    let rendered = synthesize_solo_voice(&track, &VoicingControls::default()).unwrap();
    let tail_slice = &rendered[(0.45 * rate as f64) as usize..(0.80 * rate as f64) as usize];
    let tail_rms = (tail_slice
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum::<f64>()
        / tail_slice.len() as f64)
        .sqrt();
    assert!(
        tail_rms > 4.0e-4,
        "quiet vocal tail must synthesize audible energy instead of zeroing out, got {tail_rms:.6}"
    );

    // Sub-floor (~ -89 dBFS) non-zero tone must NOT be labeled digital Silence and must retain measured rms.
    let weak_tone: Vec<f32> = (0..9600)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            (5.0e-5 * (TAU * 220.0 * t).sin()) as f32
        })
        .collect();
    let weak_track = analyze_solo_voice(&weak_tone, rate).expect("analyze weak subfloor tone");
    let mid = &weak_track.frames[10];
    assert_eq!(mid.state, VoiceFrameState::Uncertain);
    assert!(mid.f0_hz.is_none());
    assert!(
        mid.rms > 1.0e-5 && mid.rms < 1.0e-4,
        "expected measured sub-floor rms retained (~3.5e-5), got {}",
        mid.rms
    );
}

#[test]
fn a12_voice_performance_reports_real_measured_harmonics_and_odd_even_ratio() {
    let rate = 48_000_u32;
    let n = (rate as usize) / 2;
    // Odd-only harmonic waveform (h = 1, 3, 5, 7) vs even-heavy waveform (h = 1, 2, 4, 6).
    let odd_wave: Vec<f32> = (0..n)
        .map(|i| {
            let ph = TAU * 200.0 * (i as f64 / f64::from(rate));
            (0.22
                * (ph.sin()
                    + 0.55 * (3.0 * ph).sin()
                    + 0.35 * (5.0 * ph).sin()
                    + 0.20 * (7.0 * ph).sin())) as f32
        })
        .collect();
    let even_wave: Vec<f32> = (0..n)
        .map(|i| {
            let ph = TAU * 200.0 * (i as f64 / f64::from(rate));
            (0.22
                * (0.45 * ph.sin()
                    + 0.85 * (2.0 * ph).sin()
                    + 0.60 * (4.0 * ph).sin()
                    + 0.35 * (6.0 * ph).sin())) as f32
        })
        .collect();

    let odd_perf = analyze_solo_voice_performance(&odd_wave, rate).unwrap();
    let even_perf = analyze_solo_voice_performance(&even_wave, rate).unwrap();

    let odd_hyp = odd_perf.frame_evidence()[25]
        .hypotheses
        .first()
        .expect("odd hypothesis");
    let even_hyp = even_perf.frame_evidence()[25]
        .hypotheses
        .first()
        .expect("even hypothesis");

    assert_eq!(odd_hyp.harmonic_count, 4);
    assert!(
        odd_hyp.odd_harmonic_ratio > 0.95,
        "odd-only wave should have odd_harmonic_ratio > 0.95, got {}",
        odd_hyp.odd_harmonic_ratio
    );
    assert!(odd_hyp.autocorr > 0.90);
    assert!(odd_hyp.yin_confidence.unwrap_or(0.0) > 0.85);

    assert_eq!(even_hyp.harmonic_count, 4);
    assert!(
        even_hyp.odd_harmonic_ratio < 0.25,
        "even-dominated wave should have low odd_harmonic_ratio, got {}",
        even_hyp.odd_harmonic_ratio
    );
}

#[test]
fn a04_a15_voice_note_gain_straighten_and_cancellation_are_effective() {
    let rate = 48_000_u32;
    let vibrato_sig = make_vowel(rate, 0.8, 240.0, 6.0, 55.0);
    let perf = analyze_solo_voice_performance(&vibrato_sig, rate).unwrap();
    let ev_before = perf.evidence_sha256().unwrap();
    assert!(!perf.notes().is_empty());

    let track = perf.voice_track().unwrap();
    let base_dry = synthesize_solo_voice_with_instructions(
        track,
        perf.notes(),
        &VoicingControls::default(),
        None,
        None,
    )
    .unwrap();

    // Zero note gain silences the note while keeping measured Performance immutable.
    let instr = DryRenderInstructions {
        version: DRY_RENDER_INSTRUCTIONS_VERSION,
        parent_evidence_sha256: ev_before.clone(),
        note_patches: vec![NoteEditPatch {
            index: 0,
            level_scale: Some(0.0),
            ..Default::default()
        }],
    };
    let muted_dry = synthesize_solo_voice_with_instructions(
        track,
        perf.notes(),
        &VoicingControls::default(),
        Some(&instr),
        None,
    )
    .unwrap();
    let note0 = &perf.notes()[0];
    let s0 = ((note0.start + 0.05) * f64::from(rate)) as usize;
    let s1 = ((note0.end - 0.05) * f64::from(rate)) as usize;
    let muted_rms = (muted_dry[s0..s1]
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum::<f64>()
        / (s1 - s0) as f64)
        .sqrt();
    assert!(
        muted_rms < 1e-4,
        "level_scale = 0.0 must silence voice note interior, got rms={muted_rms}"
    );
    assert_eq!(perf.evidence_sha256().unwrap(), ev_before);

    // StraightenMode::Moderate alters wobbly vibrato synthesis relative to Off.
    let straight_voicing = VoicingControls {
        straighten_mode: StraightenMode::Moderate,
        straighten_preserve_bends: false,
        ..VoicingControls::default()
    };
    let straight_dry =
        synthesize_solo_voice_with_instructions(track, perf.notes(), &straight_voicing, None, None)
            .unwrap();
    assert_ne!(base_dry, straight_dry);

    // Cooperative cancellation aborts promptly without returning partial output.
    let tok = CancellationToken::new();
    tok.cancel();
    assert!(analyze_solo_voice_cancellable(&vibrato_sig, rate, Some(&tok)).is_err());
    assert!(synthesize_solo_voice_with_instructions(
        track,
        perf.notes(),
        &VoicingControls::default(),
        None,
        Some(&tok),
    )
    .is_err());
}

#[test]
fn highpass_45hz_flushes_subnormals_on_silence_tail_and_recovers_from_nan() {
    let rate = 48_000_u32;
    let mut signal = make_vowel(rate, 0.35, 220.0, 0.0, 0.0);
    signal.resize(signal.len() + (rate as usize) * 3, 0.0_f32);

    let filtered = highpass_45hz(&signal, rate);
    assert_eq!(filtered.len(), signal.len());
    assert!(
        filtered
            .iter()
            .all(|&y| y.is_finite() && (y == 0.0 || y.abs() >= 1.0e-15)),
        "highpass_45hz must flush recursive decay below 1.0e-15 to exact zero"
    );
    assert_eq!(filtered.last().copied(), Some(0.0));

    let track = analyze_solo_voice(&signal, rate).unwrap();
    assert!(track
        .frames
        .iter()
        .any(|fr| fr.state == VoiceFrameState::Voiced));

    let mut spiked = make_vowel(rate, 0.45, 220.0, 0.0, 0.0);
    spiked[1_200] = f32::NAN;
    spiked[1_201] = f32::INFINITY;
    let spiked_filtered = highpass_45hz(&spiked, rate);
    assert!(spiked_filtered.iter().all(|y| y.is_finite()));
    assert!(
        spiked_filtered[2_000..].iter().any(|&y| y.abs() > 0.05),
        "trailing highpass_45hz output must recover after a non-finite input spike"
    );
    assert!(analyze_solo_voice(&spiked, rate).is_err());
}

#[test]
fn synthesize_solo_voice_ignores_nan_voicing_overrides_without_collapsing_output() {
    let rate = 48_000_u32;
    let signal = make_vowel(rate, 0.6, 240.0, 4.0, 25.0);
    let track = analyze_solo_voice(&signal, rate).unwrap();

    let default_pcm = synthesize_solo_voice(&track, &VoicingControls::default()).unwrap();
    let nan_override_pcm = synthesize_solo_voice(
        &track,
        &VoicingControls {
            smooth_hf_override: Some(f64::NAN),
            noise_reduction_override: Some(f64::NAN),
            ..VoicingControls::default()
        },
    )
    .unwrap();

    assert_eq!(default_pcm, nan_override_pcm);
    let rms = (nan_override_pcm
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / nan_override_pcm.len() as f64)
        .sqrt();
    assert!(
        rms > 0.02,
        "synthesized vocal output with NaN voicing overrides must stay audible, got rms={rms}"
    );
}
