// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Source regeneration and capability verification unit tests (part 1).
use super::*;
use crate::studio_catalog::source_catalog;
use std::f64::consts::TAU;

/// Estimate fundamental frequency in a mono audio slice via normalized autocorrelation.
fn estimate_f0_autocorr(slice: &[f32], rate: u32, min_hz: f64, max_hz: f64) -> f64 {
    let min_lag = (f64::from(rate) / max_hz).floor().max(2.0) as usize;
    let max_lag = (f64::from(rate) / min_hz)
        .ceil()
        .min((slice.len() / 2) as f64) as usize;
    let mut best_lag = min_lag;
    let mut best_corr = f64::NEG_INFINITY;
    for lag in min_lag..=max_lag {
        let mut num = 0.0_f64;
        let mut d1 = 0.0_f64;
        let mut d2 = 0.0_f64;
        for i in 0..(slice.len() - lag) {
            let a = f64::from(slice[i]);
            let b = f64::from(slice[i + lag]);
            num += a * b;
            d1 += a * a;
            d2 += b * b;
        }
        let corr = num / (d1 * d2).sqrt().max(1e-12);
        if corr > best_corr {
            best_corr = corr;
            best_lag = lag;
        }
    }
    f64::from(rate) / best_lag as f64
}

#[test]
fn source_selection_changes_timbre_while_preserving_notes_timing_and_out_of_range_cues() {
    let sources = source_catalog();
    assert_eq!(sources.len(), 138);
    let cello = sources
        .iter()
        .find(|s| s.name == "Cello")
        .expect("Cello present in 138-source catalog");
    let soprano = sources
        .iter()
        .find(|s| s.name == "Female Soprano Voice")
        .expect("Female Soprano Voice present in 138-source catalog");

    // Verify Cello has real published range & spectral regions
    assert_eq!(cello.published_range_hz, Some((65.0, 880.0)));
    assert!(cello.spectral_regions.body_warmth_hz.is_some());
    assert!(!cello.source_references.is_empty());
    assert!(!cello.uncertainties.is_empty());

    // Construct a 3-note performance containing:
    // Note 0: 220 Hz (A3 — inside Cello range, BELOW Female Soprano published 262–1047 Hz!)
    // Note 1: 440 Hz (A4 — inside both)
    // Note 2: 1400 Hz (F6 — ABOVE Cello published 65–880 Hz AND above Soprano 1047 Hz!)
    let rate = 48_000_u32;
    let hop_s = 0.005_f64;
    let make_note = |start: f64, dur: f64, hz: f64| Note {
        string_id: None,
        re_picks: None,
        start,
        end: start + dur,
        hz: vec![hz; (dur / hop_s).round() as usize + 1],
        level_steps: vec![0.28; (dur / hop_s).round() as usize + 1],
        _accent: None,
        shape: Shape::default(),
    };
    let perf = Performance {
        rate,
        samples: (rate as usize) * 2,
        hop_s,
        notes: vec![
            make_note(0.05, 0.50, 220.0),
            make_note(0.65, 0.50, 440.0),
            make_note(1.25, 0.50, 1400.0),
        ],
        frame_evidence: vec![],
        voice_track: None,
    };

    let y_cello = perf
        .synthesize_dry_for_source(cello)
        .expect("cello dry render");
    let y_soprano = perf
        .synthesize_dry_for_source(soprano)
        .expect("soprano dry render");

    assert_eq!(y_cello.len(), perf.samples);
    assert_eq!(y_soprano.len(), perf.samples);
    assert_ne!(
        y_cello, y_soprano,
        "different source selections must produce different timbre waveforms"
    );

    // 1. Confirm timbre / spectral character shifted clearly (Soprano brighter / higher centroid than Cello)
    let s_cello = measure_spectral_summary(&y_cello, rate);
    let s_soprano = measure_spectral_summary(&y_soprano, rate);
    assert!(
        s_soprano.spectral_centroid_hz > s_cello.spectral_centroid_hz + 150.0,
        "expected Soprano centroid ({:.1} Hz) > Cello centroid ({:.1} Hz)",
        s_soprano.spectral_centroid_hz,
        s_cello.spectral_centroid_hz
    );
    assert!(
        s_cello.low_band_pct > s_soprano.low_band_pct + 5.0,
        "expected Cello low-band warmth ({:.1}%) > Soprano ({:.1}%)",
        s_cello.low_band_pct,
        s_soprano.low_band_pct
    );

    // 2. Confirm EVERY note (including out-of-range 220 Hz on Soprano & 1400 Hz on Cello!)
    //    preserves exact timing and exact fundamental pitch (never clamped or transposed).
    let windows = [
        (0.18, 0.35, 220.0, 180.0, 270.0),
        (0.78, 0.95, 440.0, 380.0, 520.0),
        (1.38, 1.55, 1400.0, 1200.0, 1650.0),
    ];
    for (t0, t1, expected_hz, lo_hz, hi_hz) in windows {
        let a = (t0 * rate as f64) as usize;
        let b = (t1 * rate as f64) as usize;
        let rms_c = (y_cello[a..b].iter().map(|v| v * v).sum::<f32>() / (b - a) as f32).sqrt();
        let rms_s = (y_soprano[a..b].iter().map(|v| v * v).sum::<f32>() / (b - a) as f32).sqrt();
        assert!(
            rms_c > 0.01 && rms_s > 0.01,
            "note at {expected_hz} Hz must have audible energy in both Cello ({rms_c}) and Soprano ({rms_s})"
        );
        let f0_c = estimate_f0_autocorr(&y_cello[a..b], rate, lo_hz, hi_hz);
        let f0_s = estimate_f0_autocorr(&y_soprano[a..b], rate, lo_hz, hi_hz);
        let cents_c = (1200.0 * (f0_c / expected_hz).log2()).abs();
        let cents_s = (1200.0 * (f0_s / expected_hz).log2()).abs();
        assert!(
            cents_c < 25.0 && cents_s < 25.0,
            "pitch at {expected_hz} Hz drifted! cello={f0_c:.1} Hz ({cents_c:.1}c), soprano={f0_s:.1} Hz ({cents_s:.1}c)"
        );
    }
}

#[test]
fn shape_prompt_end_to_end_synthesizes_from_cues_plus_capture_without_original_samples() {
    use crate::{capture, studio_catalog};
    let rate = 48_000_u32;
    let sources = studio_catalog::source_catalog();
    let mics = studio_catalog::mic_catalog();
    let surfaces = studio_catalog::surface_catalog();

    let cello_idx = sources
        .iter()
        .position(|s| s.name == "Cello")
        .expect("Cello present in source catalog");
    let soprano_idx = sources
        .iter()
        .position(|s| s.name == "Female Soprano Voice")
        .expect("Female Soprano Voice present in source catalog");
    let mkh_idx = mics
        .iter()
        .position(|m| m.model.contains("MKH 50"))
        .unwrap_or(1);

    // Fixed Performance shape (no original WAV passed to synthesis or capture)
    let perf = Performance {
        rate,
        samples: rate as usize,
        hop_s: 0.005,
        notes: vec![Note {
            string_id: None,
            re_picks: None,
            start: 0.08,
            end: 0.72,
            hz: vec![220.0; 129],
            level_steps: vec![0.40; 129],
            _accent: None,
            shape: Shape::default(),
        }],
        frame_evidence: vec![],
        voice_track: None,
    };

    let render_prompt = |rig: &studio_catalog::StudioRig| -> Vec<f32> {
        let dry = perf
            .synthesize_dry_for_source(&sources[rig.source_index])
            .expect("shape-guided dry synthesis");
        capture::render_studio_rig(&dry, rate, rig, &sources, &mics, &surfaces)
    };

    let base_rig = studio_catalog::StudioRig {
        source_index: cello_idx,
        ..Default::default()
    };
    let out_base = render_prompt(&base_rig);

    // 1. Changing Source updates prompt output
    let mut src_rig = base_rig.clone();
    src_rig.source_index = soprano_idx;
    assert_ne!(
        out_base,
        render_prompt(&src_rig),
        "Source change must update signal"
    );

    // 2. Changing Mic updates prompt output
    let mut mic_rig = base_rig.clone();
    mic_rig.mics[0].catalog_index = mkh_idx;
    assert_ne!(
        out_base,
        render_prompt(&mic_rig),
        "Mic change must update signal"
    );

    // 3. Changing Materials updates prompt output
    let mut mat_rig = base_rig.clone();
    mat_rig.surface_faces[0] = 28; // Sheet steel
    assert_ne!(
        out_base,
        render_prompt(&mat_rig),
        "Material change must update signal"
    );

    // 4. Changing Room dimensions updates prompt output
    let mut room_rig = base_rig.clone();
    room_rig.dimensions_m = [8.0, 7.0, 4.0];
    assert_ne!(
        out_base,
        render_prompt(&room_rig),
        "Room change must update signal"
    );

    // 5. Display-only unit & overlay changes leave prompt output bit-identical
    let mut unit_rig = base_rig.clone();
    unit_rig.unit = studio_catalog::Unit::Centimetres;
    unit_rig.show_patterns = !base_rig.show_patterns;
    assert_eq!(
        out_base,
        render_prompt(&unit_rig),
        "Display-only changes must keep audio bit-identical"
    );
}

#[test]
fn source_physics_constrains_voicing_without_overriding_bends_atypical_decay_or_uncertainty() {
    let sources = source_catalog();
    let piano = sources
        .iter()
        .find(|s| s.name == "Concert Grand Piano (Lid Open)")
        .expect("Concert Grand Piano (Lid Open) present");
    let bass = sources
        .iter()
        .find(|s| s.name == "Bass Guitar (4-String)")
        .expect("Bass Guitar (4-String) present");
    let soprano = sources
        .iter()
        .find(|s| s.name == "Female Soprano Voice")
        .expect("Female Soprano Voice present");
    let percussion = sources
        .iter()
        .find(|s| s.regen_model.family_kind == crate::studio_catalog::SourceRegenKind::Percussion)
        .expect("Percussion source present");

    // Confirm physics constraint metadata is consistent & non-empty across families
    assert_eq!(
        bass.regen_model
            .family_kind
            .physics_constraint()
            .harmonic_ceiling_hz,
        Some(3800.0)
    );
    assert!(
        soprano
            .regen_model
            .family_kind
            .physics_constraint()
            .breath_texture_amount
            > 0.0
    );

    let rate = 48_000_u32;
    let hop_s = 0.005_f64;
    let dur = 1.0_f64;
    let frames = (dur / hop_s).round() as usize + 1;

    // Note 0 (0.05..1.05 s): atypical continuous +3 semitone bend (220 Hz -> 261.63 Hz)
    // AND atypical crescendo / swelling sustain envelope (0.12 -> 0.48),
    // followed by 0.65 s of uncertain/silent span (1.15..1.80 s) with NO supported note.
    let hz: Vec<f64> = (0..frames)
        .map(|i| {
            let u = i as f64 / (frames - 1) as f64;
            220.0 * 2.0_f64.powf(3.0 * u / 12.0)
        })
        .collect();
    let level_steps: Vec<f64> = (0..frames)
        .map(|i| {
            let u = i as f64 / (frames - 1) as f64;
            0.12 + 0.36 * u
        })
        .collect();

    let total_samples = (rate as usize) * 2;
    let total_ev_frames = (2.0 / hop_s).round() as usize;
    let frame_evidence: Vec<FrameEvidence> = (0..total_ev_frames)
        .map(|i| {
            let t = i as f64 * hop_s;
            let status = if (0.05..=1.05).contains(&t) {
                EvidenceStatus::Supported
            } else if (1.20..=1.65).contains(&t) {
                EvidenceStatus::Uncertain
            } else {
                EvidenceStatus::Silence
            };
            FrameEvidence {
                time_s: t,
                level_rms: if status == EvidenceStatus::Supported {
                    0.25
                } else {
                    0.01
                },
                status,
                selected_hz: if status == EvidenceStatus::Supported {
                    Some(220.0)
                } else {
                    None
                },
                tonal_fraction: if status == EvidenceStatus::Supported {
                    0.88
                } else {
                    0.15
                },
                hypotheses: vec![],
            }
        })
        .collect();

    let perf = Performance {
        rate,
        samples: total_samples,
        hop_s,
        notes: vec![Note {
            string_id: None,
            re_picks: None,
            start: 0.05,
            end: 1.05,
            hz,
            level_steps,
            _accent: None,
            shape: Shape::default(),
        }],
        frame_evidence,
        voice_track: None,
    };

    let y_piano = perf.synthesize_dry_for_source(piano).expect("piano render");
    let y_bass = perf.synthesize_dry_for_source(bass).expect("bass render");
    let y_soprano = perf
        .synthesize_dry_for_source(soprano)
        .expect("soprano render");
    let y_perc = perf
        .synthesize_dry_for_source(percussion)
        .expect("percussion render");

    // 1. Implausible-band constraint: Bass (3.8 kHz lowpass) suppresses high-band energy vs Soprano
    let s_bass = measure_spectral_summary(&y_bass, rate);
    let s_soprano = measure_spectral_summary(&y_soprano, rate);
    assert!(
        s_bass.high_band_pct < s_soprano.high_band_pct,
        "Bass should suppress high-band energy ({:.2}%) vs Soprano ({:.2}%)",
        s_bass.high_band_pct,
        s_soprano.high_band_pct
    );

    // 2. Cue precedence over textbook physics: Acoustic Piano STILL follows the +3 st cue bend!
    let f0_start = estimate_f0_autocorr(
        &y_piano[(0.12 * rate as f64) as usize..(0.24 * rate as f64) as usize],
        rate,
        180.0,
        320.0,
    );
    let f0_end = estimate_f0_autocorr(
        &y_piano[(0.84 * rate as f64) as usize..(0.96 * rate as f64) as usize],
        rate,
        180.0,
        320.0,
    );
    let bend_cents = 1200.0 * (f0_end / f0_start).log2();
    assert!(
        bend_cents > 160.0 && bend_cents < 320.0,
        "Piano must still follow cue bend instead of snapping to equal temperament (got {bend_cents:.1}c: {f0_start:.1} -> {f0_end:.1} Hz)"
    );

    // 3. Atypical swelling sustain on Percussion still follows cue envelope growth rather than dying immediately
    let rms_window = |buf: &[f32], t0: f64, t1: f64| -> f32 {
        let a = (t0 * rate as f64) as usize;
        let b = (t1 * rate as f64) as usize;
        (buf[a..b].iter().map(|v| v * v).sum::<f32>() / (b - a) as f32).sqrt()
    };
    let perc_early = rms_window(&y_perc, 0.12, 0.25);
    let perc_late = rms_window(&y_perc, 0.78, 0.92);
    assert!(
        perc_late > perc_early * 0.85 && perc_late > 0.02,
        "Percussion must respect atypical swelling cue sustain (early={perc_early:.4}, late={perc_late:.4})"
    );

    // 4. Uncertain & silent spans NEVER invent synthetic notes across any source model
    let u0 = (1.25 * rate as f64) as usize;
    let u1 = (1.60 * rate as f64) as usize;
    for (label, buf) in [
        ("piano", &y_piano),
        ("bass", &y_bass),
        ("soprano", &y_soprano),
        ("percussion", &y_perc),
    ] {
        let peak = buf[u0..u1].iter().fold(0.0_f32, |m, &v| m.max(v.abs()));
        assert!(
            peak < 1e-4,
            "{label} must not invent tones during uncertain/unsupported frames (peak={peak})"
        );
    }
}

#[test]
fn ddsp_voicing_character_path_and_bend_preserving_straightening() {
    let sources = source_catalog();
    let violin = sources
        .iter()
        .find(|s| s.name.contains("Violin"))
        .unwrap_or(&sources[1]);
    let rate = 48_000_u32;
    let hop_s = 0.005_f64;
    let frames = 121_usize;
    // Note 0: wobbly steady pitch around 440 Hz (+/- 20 cents jitter)
    let wobbly_hz: Vec<f64> = (0..frames)
        .map(|i| 440.0 * if i.is_multiple_of(2) { 1.012 } else { 0.988 })
        .collect();
    // Note 1: intentional +3 semitone bend (330 -> 392.4 Hz)
    let bend_hz: Vec<f64> = (0..frames)
        .map(|i| 330.0 * 2.0_f64.powf(3.0 * (i as f64 / (frames - 1) as f64) / 12.0))
        .collect();
    let perf = Performance {
        rate,
        samples: (rate as usize) * 2,
        hop_s,
        notes: vec![
            Note {
                string_id: None,
                re_picks: None,
                start: 0.05,
                end: 0.65,
                hz: wobbly_hz.clone(),
                level_steps: vec![0.35; frames],
                _accent: None,
                shape: Shape::default(),
            },
            Note {
                string_id: None,
                re_picks: None,
                start: 0.95,
                end: 1.55,
                hz: bend_hz.clone(),
                level_steps: vec![0.35; frames],
                _accent: None,
                shape: Shape::default(),
            },
        ],
        frame_evidence: vec![],
        voice_track: None,
    };

    // 1. Character targets produce distinct waveforms (Natural vs Analog vs Digital)
    let y_nat = perf
        .synthesize_dry_for_source_with_voicing(
            violin,
            &VoicingControls {
                character_target: CharacterTarget::Natural,
                ..VoicingControls::default()
            },
        )
        .unwrap();
    let y_ana = perf
        .synthesize_dry_for_source_with_voicing(
            violin,
            &VoicingControls {
                character_target: CharacterTarget::Analog,
                ..VoicingControls::default()
            },
        )
        .unwrap();
    let y_dig = perf
        .synthesize_dry_for_source_with_voicing(
            violin,
            &VoicingControls {
                character_target: CharacterTarget::Digital,
                ..VoicingControls::default()
            },
        )
        .unwrap();
    assert_ne!(y_nat, y_ana);
    assert_ne!(y_ana, y_dig);
    assert_ne!(y_nat, y_dig);

    // 2. Mild stabilization reduces steady-note wobble while preserving intentional +3 st bend!
    let stab_wobble = stabilize_note_pitch_mild(&wobbly_hz, StraightenMode::Moderate, true);
    let raw_std =
        (wobbly_hz.iter().map(|&f| (f - 440.0).powi(2)).sum::<f64>() / frames as f64).sqrt();
    let stab_std = (stab_wobble
        .iter()
        .map(|&f| (f - 440.0).powi(2))
        .sum::<f64>()
        / frames as f64)
        .sqrt();
    assert!(
        stab_std < raw_std * 0.5,
        "stabilization must reduce steady-note wobble ({stab_std:.2} vs {raw_std:.2})"
    );

    let stab_bend = stabilize_note_pitch_mild(&bend_hz, StraightenMode::Moderate, true);
    let bend_span_st = 12.0 * (stab_bend[frames - 1] / stab_bend[0]).log2();
    assert!(
        (bend_span_st - 3.0).abs() < 0.15,
        "intentional bend must be preserved under bend-preserving straightening (got {bend_span_st:.2} st)"
    );
}

#[test]
fn controlled_single_string_pure_bend_vs_additive_repick_and_polyphony() {
    let rate = 48_000_u32;
    let hop_s = 0.005_f64;
    let frames = 161; // 0.80 s
    let bend_hz: Vec<f64> = (0..frames)
        .map(|i| 220.0 * 2.0_f64.powf(2.0 * (i as f64 / (frames - 1) as f64) / 12.0))
        .collect();

    let pure_bend = Performance {
        rate,
        samples: rate as usize,
        hop_s,
        notes: vec![Note {
            string_id: Some(0),
            re_picks: None,
            start: 0.10,
            end: 0.90,
            hz: bend_hz.clone(),
            level_steps: vec![0.18; frames],
            _accent: None,
            shape: Shape::default(),
        }],
        frame_evidence: vec![],
        voice_track: None,
    };
    let repicked_bend = Performance {
        rate,
        samples: rate as usize,
        hop_s,
        notes: vec![Note {
            string_id: Some(0),
            re_picks: Some(vec![Strike {
                offset_s: 0.30,
                strength: 0.55,
            }]),
            start: 0.10,
            end: 0.90,
            hz: bend_hz,
            level_steps: vec![0.18; frames],
            _accent: None,
            shape: Shape::default(),
        }],
        frame_evidence: vec![],
        voice_track: None,
    };

    let y_bend = pure_bend.synthesize_dry().unwrap();
    let y_repick = repicked_bend.synthesize_dry().unwrap();
    let strike_sample = ((0.10 + 0.30) * f64::from(rate)).round() as usize; // 19200
    assert_eq!(y_bend[..=strike_sample], y_repick[..=strike_sample]);
    assert!(y_bend[..4800].iter().all(|&v| v == 0.0));
    assert!(y_bend[43200..].iter().all(|&v| v == 0.0));
    let e_bend: f64 = y_bend[strike_sample + 1..strike_sample + 4800]
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum();
    let e_repick: f64 = y_repick[strike_sample + 1..strike_sample + 4800]
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum();
    assert!(e_repick > e_bend * 1.15);

    // Basic polyphony: different string_ids render independently and sum linearly.
    let note_s0 = Note {
        string_id: Some(0),
        re_picks: None,
        start: 0.10,
        end: 0.60,
        hz: vec![220.0; 101],
        level_steps: vec![0.14; 101],
        _accent: None,
        shape: Shape::default(),
    };
    let note_s1 = Note {
        string_id: Some(1),
        re_picks: None,
        start: 0.25,
        end: 0.75,
        hz: vec![329.63; 101],
        level_steps: vec![0.14; 101],
        _accent: None,
        shape: Shape::default(),
    };
    let p0 = Performance {
        rate,
        samples: rate as usize,
        hop_s,
        notes: vec![note_s0.clone()],
        frame_evidence: vec![],
        voice_track: None,
    }
    .synthesize_dry()
    .unwrap();
    let p1 = Performance {
        rate,
        samples: rate as usize,
        hop_s,
        notes: vec![note_s1.clone()],
        frame_evidence: vec![],
        voice_track: None,
    }
    .synthesize_dry()
    .unwrap();
    let poly = Performance {
        rate,
        samples: rate as usize,
        hop_s,
        notes: vec![note_s0.clone(), note_s1],
        frame_evidence: vec![],
        voice_track: None,
    }
    .synthesize_dry()
    .unwrap();
    for i in 0..poly.len() {
        assert!((poly[i] - (p0[i] + p1[i])).abs() < 1e-6);
    }

    // Shared string_id carries persistent vibration state across sequential notes without reset.
    let shared_second = Note {
        string_id: Some(0),
        re_picks: None,
        start: 0.60,
        end: 0.90,
        hz: vec![246.94; 61],
        level_steps: vec![0.14; 61],
        _accent: None,
        shape: Shape::default(),
    };
    let shared_out = Performance {
        rate,
        samples: rate as usize,
        hop_s,
        notes: vec![note_s0, shared_second.clone()],
        frame_evidence: vec![],
        voice_track: None,
    }
    .synthesize_dry()
    .unwrap();
    let fresh_second_out = Performance {
        rate,
        samples: rate as usize,
        hop_s,
        notes: vec![shared_second],
        frame_evidence: vec![],
        voice_track: None,
    }
    .synthesize_dry()
    .unwrap();
    assert_ne!(shared_out[28_800..33_600], fresh_second_out[28_800..33_600]);

    // Optional simple body resonance produces finite colored dry output.
    let body_out = pure_bend
        .synthesize_dry_with_body_resonance(&crate::string_state::BodyResonanceConfig::default())
        .unwrap();
    assert_eq!(body_out.len(), y_bend.len());
    assert!(body_out.iter().all(|v| v.is_finite()));
    assert_ne!(body_out, y_bend);
}

#[test]
fn procedural_noise_is_centered_deterministic_and_finite() {
    let mut s1 = 0x51a7_9911_u64;
    let mut s2 = 0x51a7_9911_u64;
    let n = 100_000_usize;
    let mut pos = 0usize;
    let mut neg = 0usize;
    let mut sum = 0.0_f64;
    for _ in 0..n {
        let a = next_centered_white_noise(&mut s1);
        let b = next_centered_white_noise(&mut s2);
        assert_eq!(a, b, "noise generator must be deterministic for same seed");
        assert!(
            a.is_finite() && (-1.0..=1.0).contains(&a),
            "out of bounds: {a}"
        );
        if a > 0.0 {
            pos += 1;
        } else if a < 0.0 {
            neg += 1;
        }
        sum += a;
    }
    let mean = sum / n as f64;
    assert!(
        pos > 45_000 && neg > 45_000,
        "expected both polarities, pos={pos} neg={neg}"
    );
    assert!(
        mean.abs() < 0.015,
        "expected zero-centered mean, got {mean}"
    );
}

#[test]
fn f12_bowed_low_viola_and_cello_preserve_raw_pitch_without_octave_folding() {
    let rate = 48_000_u32;
    let sources = crate::studio_catalog::load_source_catalog_from_disk_or_embedded();
    let viola = sources
        .iter()
        .find(|s| s.name == "Viola")
        .expect("Viola in source catalog");
    let cello = sources
        .iter()
        .find(|s| s.name == "Cello")
        .expect("Cello in source catalog");
    assert_eq!(
        source_analysis_capability(viola),
        SourceAnalysisCapability::BowedLowWidePitched
    );
    assert_eq!(
        source_analysis_capability(cello),
        SourceAnalysisCapability::BowedLowWidePitched
    );

    // 4 viola notes across 220 / 440 / 660 / 880 Hz (plus cello 65.41 Hz below)
    let expected_hz = [220.0_f64, 440.0, 660.0, 880.0];
    let mut sig = vec![0.0_f32; rate as usize * 3];
    for (idx, &hz) in expected_hz.iter().enumerate() {
        let start = ((0.15 + idx as f64 * 0.65) * f64::from(rate)) as usize;
        let end = start + (0.45 * f64::from(rate)) as usize;
        for (k, sample) in sig[start..end].iter_mut().enumerate() {
            let lt = k as f64 / f64::from(rate);
            let env = (lt / 0.02).min(1.0);
            *sample += (0.30
                * env
                * ((TAU * hz * lt).sin()
                    + 0.45 * (TAU * 2.0 * hz * lt).sin()
                    + 0.20 * (TAU * 3.0 * hz * lt).sin())) as f32;
        }
    }
    let (perf, _label) = analyze_for_source(&sig, rate, viola).expect("viola analysis");
    assert_eq!(
        perf.notes.len(),
        4,
        "expected all 4 viola notes (220/440/660/880 Hz), got {}",
        perf.notes.len()
    );
    for (note, &exp_hz) in perf.notes.iter().zip(expected_hz.iter()) {
        let mut hzs = note.hz.clone();
        hzs.sort_by(|a, b| a.total_cmp(b));
        let med = hzs[hzs.len() / 2];
        let cents = 1200.0 * (med / exp_hz).log2().abs();
        assert!(
            cents < 25.0,
            "viola note expected {exp_hz} Hz, got {med:.2} Hz ({cents:.1} cents)"
        );
    }

    // Verify cello C2 (65.41 Hz) also resolves accurately through BowedLowWidePitched
    let mut cello_sig = vec![0.0_f32; rate as usize];
    let start = (0.10 * f64::from(rate)) as usize;
    let end = (0.80 * f64::from(rate)) as usize;
    for (k, sample) in cello_sig[start..end].iter_mut().enumerate() {
        let lt = k as f64 / f64::from(rate);
        *sample = (0.35 * ((TAU * 65.41 * lt).sin() + 0.4 * (TAU * 130.82 * lt).sin())) as f32;
    }
    let (cello_perf, _) = analyze_for_source(&cello_sig, rate, cello).expect("cello C2");
    assert_eq!(cello_perf.notes.len(), 1);
    let mut c_hzs = cello_perf.notes[0].hz.clone();
    c_hzs.sort_by(|a, b| a.total_cmp(b));
    let c_med = c_hzs[c_hzs.len() / 2];
    assert!(
        1200.0 * (c_med / 65.41).log2().abs() < 25.0,
        "cello C2 expected 65.41 Hz, got {c_med:.2} Hz"
    );
}

#[test]
fn f13_percussion_hit_at_frame_zero_matches_shifted_hit() {
    let rate = 48_000_u32;
    let len = rate as usize;
    let mut hit_at_zero = vec![0.0_f32; len];
    let mut hit_shifted = vec![0.0_f32; len];
    let shift = (0.10 * f64::from(rate)) as usize;
    let hit_len = (0.08 * f64::from(rate)) as usize;
    let mut rng = 0x517c_c1b7_2722_0a95_u64;
    for k in 0..hit_len {
        let lt = k as f64 / f64::from(rate);
        let u = next_centered_white_noise(&mut rng);
        let v = (0.45 * (-lt / 0.015).exp() * u) as f32;
        hit_at_zero[k] = v;
        hit_shifted[shift + k] = v;
    }

    let p0 = analyze_unpitched_percussion(&hit_at_zero, rate).expect("frame-0 hit");
    let p1 = analyze_unpitched_percussion(&hit_shifted, rate).expect("100ms shifted hit");
    assert_eq!(p0.samples, len);
    assert_eq!(p1.samples, len);
    assert_eq!(p0.notes.len(), 1, "frame-0 percussion hit must be detected");
    assert_eq!(p1.notes.len(), 1, "shifted percussion hit must be detected");
    assert!(p0.notes[0].start <= 0.005, "start={}", p0.notes[0].start);
    assert!(
        (p1.notes[0].start - 0.10).abs() <= 0.010,
        "shifted start={}",
        p1.notes[0].start
    );
    let dur0 = p0.notes[0].end - p0.notes[0].start;
    let dur1 = p1.notes[0].end - p1.notes[0].start;
    assert!(
        (dur0 - dur1).abs() <= 0.015,
        "frame-0 duration {dur0:.3}s should match shifted duration {dur1:.3}s"
    );
}

#[test]
fn unified_cue_patching_and_note_summarization_roundtrip() {
    let mut perf = Performance {
        rate: 48_000,
        samples: 48_000,
        hop_s: 0.004,
        notes: vec![Note {
            string_id: Some(0),
            re_picks: None,
            start: 0.10,
            end: 0.60,
            hz: vec![220.0, 222.0, 224.0],
            level_steps: vec![0.20, 0.30, 0.25],
            _accent: None,
            shape: Shape::default(),
        }],
        frame_evidence: vec![FrameEvidence {
            time_s: 0.25,
            level_rms: 0.1,
            status: EvidenceStatus::Uncertain,
            selected_hz: Some(222.0),
            tonal_fraction: 0.7,
            hypotheses: vec![],
        }],
        voice_track: None,
    };
    let bad_patch: NoteEditPatch = serde_json::from_value(serde_json::json!({
        "index": 0,
        "gainScale": 1.5,
        "rePicks": [
            { "offset_s": 0.30, "strength": 0.7 },
            { "offset_s": 9.99, "strength": 0.5 }
        ]
    }))
    .unwrap();
    assert!(
        perf.apply_note_patches(&[bad_patch]).is_err(),
        "out-of-duration rePicks offset must be rejected"
    );
    let patch: NoteEditPatch = serde_json::from_value(serde_json::json!({
        "index": 0,
        "gainScale": 1.5,
        "rePicks": [
            { "offset_s": 0.30, "strength": 0.7 },
            { "offset_s": 0.12, "strength": 0.5 }
        ]
    }))
    .unwrap();
    perf.apply_note_patches(&[patch]).unwrap();
    let summaries = perf.summarize_notes();
    assert_eq!(summaries.len(), 1);
    assert!((summaries[0].peak_level - 0.45).abs() < 1e-9);
    assert_eq!(summaries[0].re_picks.len(), 2);
    assert!((summaries[0].re_picks[0].offset_s - 0.12).abs() < 1e-9);
    assert_eq!(summaries[0].uncertain_overlap_count, 1);
    assert_eq!(perf.transition_evidence().len(), 1);
}

#[test]
fn a03_a04_a06_dry_render_instructions_preserve_evidence_and_reject_solo_voice_repick() {
    let sources = crate::studio_catalog::source_catalog();
    let voice_src = sources
        .iter()
        .find(|s| source_analysis_capability(s) == SourceAnalysisCapability::SoloVoice)
        .expect("solo voice source in catalog");
    let rate = 48_000_u32;
    let sig: Vec<f32> = (0..(rate as usize / 2))
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            let ph = TAU * 220.0 * t;
            (0.25 * (ph.sin() + 0.4 * (2.0 * ph).sin() + 0.2 * (3.0 * ph).sin())) as f32
        })
        .collect();
    let (perf, _) = analyze_for_source(&sig, rate, voice_src).expect("analyze voice");
    let ev_hash = perf.evidence_sha256().unwrap();

    let mut instr = DryRenderInstructions::new(ev_hash.clone());
    // Reject unsupported re-pick on SoloVoice with explicit capability error.
    let bad_repick = NoteEditPatch {
        index: 0,
        repick: Some(RepickPatch {
            offset_s: 0.05,
            strength: 0.7,
        }),
        ..Default::default()
    };
    assert!(instr.upsert_patch(&perf, bad_repick).is_err());

    // Supported level_scale updates render output without mutating measured Performance.
    instr
        .upsert_patch(
            &perf,
            NoteEditPatch {
                index: 0,
                level_scale: Some(0.25),
                ..Default::default()
            },
        )
        .expect("valid voice level_scale patch");
    let base_out = perf
        .synthesize_dry_with_instructions(voice_src, &VoicingControls::default(), None, None)
        .unwrap();
    let edited_out = perf
        .synthesize_dry_with_instructions(
            voice_src,
            &VoicingControls::default(),
            Some(&instr),
            None,
        )
        .unwrap();
    assert_ne!(base_out, edited_out);
    assert_eq!(perf.evidence_sha256().unwrap(), ev_hash);

    // Cross-check outer Performance vs inner VoiceTrack rate/duration/hop (A06).
    let mut mismatched = perf.clone();
    mismatched.samples += 100;
    assert!(mismatched.validate_source_free_packet().is_err());
}

#[test]
fn semitone_legato_pulloff_splits_without_breaking_continuous_slide() {
    let rate = 48_000_u32;
    let total = rate as usize;
    // 1. Two legato 1-semitone fretted notes (G4 392.0 Hz -> F#4 369.99 Hz, pull-off with lower amplitude)
    let mut pulloff = vec![0.0_f32; total];
    let mut phase = 0.0_f64;
    for (idx, slot) in pulloff.iter_mut().enumerate() {
        let t = idx as f64 / f64::from(rate);
        if (0.10..0.55).contains(&t) {
            let (hz, amp) = if t < 0.315 {
                (392.00, 0.26)
            } else if t < 0.325 {
                let frac = (t - 0.315) / 0.010;
                (392.00 + frac * (369.99 - 392.00), 0.22)
            } else {
                (369.99, 0.19)
            };
            phase += TAU * hz / f64::from(rate);
            *slot = (amp * (phase.sin() + 0.45 * (2.0 * phase).sin() + 0.22 * (3.0 * phase).sin()))
                as f32;
        }
    }
    let perf_legato = analyze_guitar(&pulloff, rate).expect("analyze semitone pulloff");
    assert_eq!(
        perf_legato.notes.len(),
        2,
        "1-semitone legato pull-off should segment into 2 notes, got {:?}",
        perf_legato
            .notes
            .iter()
            .map(|n| (n.start, n.end, dsp::median(&n.hz)))
            .collect::<Vec<_>>()
    );

    // 2. Smooth continuous 2-semitone slide over 0.45 s must stay 1 continuous note
    let mut slide = vec![0.0_f32; total];
    phase = 0.0;
    for (idx, slot) in slide.iter_mut().enumerate() {
        let t = idx as f64 / f64::from(rate);
        if (0.10..0.55).contains(&t) {
            let frac = (t - 0.10) / 0.45;
            let hz = 329.63 * 2.0_f64.powf(2.0 * frac / 12.0);
            phase += TAU * hz / f64::from(rate);
            *slot = (0.24 * (phase.sin() + 0.45 * (2.0 * phase).sin() + 0.22 * (3.0 * phase).sin()))
                as f32;
        }
    }
    let perf_slide = analyze_guitar(&slide, rate).expect("analyze continuous slide");
    assert_eq!(
        perf_slide.notes.len(),
        1,
        "Continuous 2-semitone slide must remain 1 note, got {}",
        perf_slide.notes.len()
    );
}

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
