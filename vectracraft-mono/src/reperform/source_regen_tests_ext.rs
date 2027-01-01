// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Source regeneration, extreme register, and patch editing unit tests (part 2).
use super::*;
use rustfft::{num_complex::Complex, FftPlanner};
use std::f64::consts::TAU;

#[test]
fn non_guitar_extreme_registers_tuba_piccolo_and_vibraphone_track_without_clipping() {
    let rate = 48_000_u32;
    let sources = crate::studio_catalog::source_catalog();
    let cases = [
        ("winds___brass_bbb_tuba", 36.71_f64),
        ("winds___woodwinds_piccolo", 2637.02_f64),
        ("percussion_vibraphone", 587.33_f64),
        ("strings___bowed_violin__solo_", 1975.53_f64),
        ("winds___woodwinds_contrabassoon", 32.70_f64),
    ];
    for (id, exp_hz) in cases {
        let src = sources
            .iter()
            .find(|s| s.id == id)
            .unwrap_or_else(|| panic!("missing {id}"));
        let mut sig = vec![0.0_f32; rate as usize];
        let s = (0.12 * f64::from(rate)) as usize;
        let e = (0.72 * f64::from(rate)) as usize;
        for (k, slot) in sig[s..e].iter_mut().enumerate() {
            let lt = k as f64 / f64::from(rate);
            let env = (lt / 0.015).min(1.0) * ((0.60 - lt) / 0.03).clamp(0.0, 1.0);
            *slot = (0.28
                * env
                * ((TAU * exp_hz * lt).sin()
                    + 0.45 * (TAU * 2.0 * exp_hz * lt).sin()
                    + 0.20 * (TAU * 3.0 * exp_hz * lt).sin())) as f32;
        }
        let (perf, _) = analyze_for_source(&sig, rate, src)
            .unwrap_or_else(|err| panic!("analyze {id} at {exp_hz} Hz: {err}"));
        perf.validate_source_free_packet().unwrap();
        assert_eq!(perf.notes.len(), 1, "{id} should extract 1 note");
        let med = dsp::median(&perf.notes[0].hz);
        let cents = cents_diff(med, exp_hz).abs();
        assert!(
            cents < 25.0,
            "{id} expected {exp_hz} Hz, got {med:.2} Hz ({cents:.1} cents)"
        );
        let dry = perf.synthesize_dry_for_source(src).unwrap();
        assert_eq!(dry.len(), sig.len());
        assert!(dry.iter().any(|&v| v.abs() > 0.01));
    }
}

#[test]
fn section3_wide_window_boundary_recovery_preserves_discontinuity_and_edge_cases() {
    let rate = 48_000_u32;
    let sources = crate::studio_catalog::source_catalog();
    let tuba = crate::studio_catalog::find_source_by_id(&sources, "winds___brass_bbb_tuba")
        .expect("tuba source entry")
        .1;

    let render_brass_tone = |buf: &mut [f32],
                             s_sec: f64,
                             e_sec: f64,
                             amp: f64,
                             att_s: f64,
                             rel_s: f64,
                             mut f0_at: Box<dyn FnMut(f64) -> f64>| {
        let s_idx = (s_sec * f64::from(rate)).round() as usize;
        let end_idx = ((e_sec * f64::from(rate)).round() as usize).min(buf.len());
        let dur = (e_sec - s_sec).max(1e-6);
        let mut phase = 0.0_f64;
        for (k, slot) in buf[s_idx..end_idx].iter_mut().enumerate() {
            let lt = k as f64 / f64::from(rate);
            let hz = f0_at(lt);
            phase += TAU * hz / f64::from(rate);
            let att = if att_s > 0.0 {
                (lt / att_s).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let rel = if rel_s > 0.0 {
                ((dur - lt) / rel_s).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let sample = amp
                * att
                * rel
                * (phase.sin()
                    + 0.55 * (2.0 * phase).sin()
                    + 0.30 * (3.0 * phase).sin()
                    + 0.15 * (4.0 * phase).sin());
            *slot += sample as f32;
        }
    };

    // 1. Low-frequency sustained note (36.71 Hz D1): crisp onset/offset recovery.
    {
        let mut sig = vec![0.0_f32; rate as usize];
        render_brass_tone(
            &mut sig,
            0.150,
            0.800,
            0.28,
            0.015,
            0.020,
            Box::new(|_| 36.71),
        );
        let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
        assert_eq!(perf.notes.len(), 1);
        assert!(
            (perf.notes[0].start - 0.150).abs() <= 0.015,
            "low-register onset error too large: start={}",
            perf.notes[0].start
        );
        assert!(
            (perf.notes[0].end - 0.800).abs() <= 0.015,
            "low-register offset error too large: end={}",
            perf.notes[0].end
        );
        assert!(cents_diff(dsp::median(&perf.notes[0].hz), 36.71).abs() < 20.0);
    }

    // 2. Short silent pause (50 ms) between identical low notes: must NOT bridge across silence.
    {
        let mut sig = vec![0.0_f32; rate as usize];
        render_brass_tone(
            &mut sig,
            0.100,
            0.440,
            0.26,
            0.012,
            0.012,
            Box::new(|_| 36.71),
        );
        render_brass_tone(
            &mut sig,
            0.490,
            0.850,
            0.26,
            0.012,
            0.015,
            Box::new(|_| 36.71),
        );
        let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
        assert_eq!(
            perf.notes.len(),
            2,
            "50 ms silent pause between identical low notes must remain split, got {:?}",
            perf.notes
                .iter()
                .map(|n| (n.start, n.end))
                .collect::<Vec<_>>()
        );
        assert!(
            perf.notes[1].start - perf.notes[0].end >= 0.030,
            "silent gap must not be filled by boundary recovery: n0_end={}, n1_start={}",
            perf.notes[0].end,
            perf.notes[1].start
        );
    }

    // 3. Closely spaced unrelated notes (25 ms gap AND 0 ms legato step): must NOT invent continuity.
    {
        let mut sig = vec![0.0_f32; rate as usize * 2];
        render_brass_tone(
            &mut sig,
            0.100,
            0.450,
            0.26,
            0.012,
            0.012,
            Box::new(|_| 36.71),
        );
        render_brass_tone(
            &mut sig,
            0.475,
            0.825,
            0.26,
            0.012,
            0.012,
            Box::new(|_| 51.91),
        );
        render_brass_tone(
            &mut sig,
            0.980,
            1.330,
            0.26,
            0.012,
            0.005,
            Box::new(|_| 36.71),
        );
        render_brass_tone(
            &mut sig,
            1.330,
            1.700,
            0.28,
            0.008,
            0.015,
            Box::new(|_| 55.00),
        );
        let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
        assert_eq!(
            perf.notes.len(),
            4,
            "closely spaced and legato unrelated notes must remain 4 distinct notes, got {:?}",
            perf.notes
                .iter()
                .map(|n| (n.start, n.end, dsp::median(&n.hz)))
                .collect::<Vec<_>>()
        );
        let expected = [36.71, 51.91, 36.71, 55.00];
        for (note, &exp_hz) in perf.notes.iter().zip(&expected) {
            let med = dsp::median(&note.hz);
            assert!(
                cents_diff(med, exp_hz).abs() < 30.0,
                "expected {exp_hz} Hz, got {med} Hz"
            );
        }
    }

    // 4. Quiet coherent fundamental (-38 dBFS peak at 41.20 Hz E1).
    {
        let mut sig = vec![0.0_f32; rate as usize];
        render_brass_tone(
            &mut sig,
            0.150,
            0.780,
            0.012,
            0.015,
            0.020,
            Box::new(|_| 41.20),
        );
        let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
        assert_eq!(perf.notes.len(), 1);
        assert!(cents_diff(dsp::median(&perf.notes[0].hz), 41.20).abs() < 25.0);
    }

    // 5. Overlapping release tail (36.71 Hz release overlapping 55.00 Hz attack at 0.500 s).
    {
        let mut sig = vec![0.0_f32; rate as usize];
        render_brass_tone(
            &mut sig,
            0.100,
            0.560,
            0.24,
            0.015,
            0.110,
            Box::new(|_| 36.71),
        );
        render_brass_tone(
            &mut sig,
            0.500,
            0.880,
            0.30,
            0.012,
            0.020,
            Box::new(|_| 55.00),
        );
        let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
        assert_eq!(
            perf.notes.len(),
            2,
            "overlapping release into unrelated attack must segment into 2 notes"
        );
        assert!(cents_diff(dsp::median(&perf.notes[0].hz), 36.71).abs() < 30.0);
        assert!(cents_diff(dsp::median(&perf.notes[1].hz), 55.00).abs() < 30.0);
    }

    // 6. Continuous pitch bend (43.65 Hz F1 -> 48.99 Hz G1 smooth +200 cent glide).
    {
        let mut sig = vec![0.0_f32; rate as usize];
        render_brass_tone(
            &mut sig,
            0.120,
            0.780,
            0.26,
            0.015,
            0.020,
            Box::new(|lt| {
                let u = ((lt - 0.10) / 0.45).clamp(0.0, 1.0);
                43.65 * 2.0_f64.powf(u * 200.0 / 1200.0)
            }),
        );
        let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
        assert_eq!(
            perf.notes.len(),
            1,
            "smooth continuous bend must remain 1 note"
        );
        let n = &perf.notes[0];
        let head = dsp::median(&n.hz[..8.min(n.hz.len())]);
        let tail = dsp::median(&n.hz[n.hz.len().saturating_sub(8)..]);
        assert!(
            tail - head > 3.5,
            "continuous bend trajectory must be preserved: head={head}, tail={tail}"
        );
    }

    // 7. Vibrato (58.27 Hz Bb1 with 5.5 Hz +-35 cents modulation).
    {
        let mut sig = vec![0.0_f32; rate as usize];
        render_brass_tone(
            &mut sig,
            0.120,
            0.820,
            0.26,
            0.015,
            0.020,
            Box::new(|lt| 58.27 * 2.0_f64.powf((35.0 * (TAU * 5.5 * lt).sin()) / 1200.0)),
        );
        let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
        assert_eq!(perf.notes.len(), 1);
        let hz = &perf.notes[0].hz;
        assert!(cents_diff(dsp::median(hz), 58.27).abs() < 20.0);
        let min_hz = hz.iter().copied().fold(f64::INFINITY, f64::min);
        let max_hz = hz.iter().copied().fold(0.0_f64, f64::max);
        assert!(
            max_hz - min_hz > 1.2,
            "vibrato excursion must survive: min={min_hz}, max={max_hz}"
        );
    }

    // 8. Unpitched broadband excitation: zero pitched notes invented.
    {
        let mut sig = vec![0.0_f32; rate as usize];
        let mut lcg = 0x9E37_79B9_7F4A_7C15_u64;
        let s_idx = (0.15 * f64::from(rate)) as usize;
        let e_idx = (0.55 * f64::from(rate)) as usize;
        for slot in &mut sig[s_idx..e_idx] {
            lcg = lcg.wrapping_mul(6364136223846793005).wrapping_add(1);
            let white = ((lcg >> 33) as f64 / (u32::MAX >> 1) as f64) - 1.0;
            *slot = (0.18 * white) as f32;
        }
        let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
        assert!(
            perf.notes.is_empty(),
            "unpitched broadband excitation must not invent pitched notes, got {}",
            perf.notes.len()
        );
    }

    // 9. True digital silence: zero notes and all Silence status.
    {
        let sig = vec![0.0_f32; rate as usize];
        let (perf, _) = analyze_for_source(&sig, rate, tuba).unwrap();
        assert!(perf.notes.is_empty());
        assert!(perf
            .frame_evidence
            .iter()
            .all(|fe| fe.status == EvidenceStatus::Silence));
    }
}

#[test]
fn priority3_sustained_bowed_high_subharmonic_and_envelope_regression() {
    let rate = 48_000_u32;
    let fs = f64::from(rate);
    let sources = crate::studio_catalog::source_catalog();
    let violin = sources
        .iter()
        .find(|s| source_analysis_capability(s) == SourceAnalysisCapability::BowedHighPitched)
        .expect("bowed high source");
    let cello = sources
        .iter()
        .find(|s| source_analysis_capability(s) == SourceAnalysisCapability::BowedLowWidePitched)
        .expect("bowed low source");

    // 1. High-register bowed violin at 850 Hz with prominent 3rd harmonic (2550 Hz bridge-hill),
    //    5.5 Hz +-24c vibrato, and smooth crescendo -> decrescendo hairpin (0.20..1.40 s).
    //    Must NOT lock onto 170 Hz (F/5), 283 Hz (F/3), 425 Hz (F/2), or 637.5 Hz (3F/4),
    //    must stay a single un-chopped note, and must track the hairpin envelope (> 0.90 corr).
    let mut vln_sig = vec![0.0_f32; rate as usize * 2];
    let s_idx = (0.20 * fs) as usize;
    let e_idx = (1.40 * fs) as usize;
    let mut phase = 0.0_f64;
    for i in 0..(e_idx - s_idx) {
        let lt = i as f64 / fs;
        let u = i as f64 / (e_idx - s_idx) as f64;
        let hairpin = if u < 0.5 {
            0.05 + 0.25 * (u / 0.5)
        } else {
            0.30 - 0.24 * ((u - 0.5) / 0.5)
        };
        let edge = (lt / 0.018).min(1.0) * (((e_idx - s_idx - i) as f64) / (0.022 * fs)).min(1.0);
        let hz = 850.0 * 2.0_f64.powf((24.0 * (TAU * 5.5 * lt).sin()) / 1200.0);
        phase += TAU * hz / fs;
        let wave = 0.72 * phase.sin() + 0.45 * (2.0 * phase).sin() + 1.15 * (3.0 * phase).sin();
        vln_sig[s_idx + i] = (hairpin * edge * wave * 0.65) as f32;
    }
    let (vln_perf, _) = analyze_for_source(&vln_sig, rate, violin).unwrap();
    assert_eq!(
        vln_perf.notes.len(),
        1,
        "850 Hz bowed vibrato hairpin must reconstruct as 1 continuous note without subharmonic chopping, got {:?}",
        vln_perf
            .notes
            .iter()
            .map(|n| (n.start, n.end, dsp::median(&n.hz)))
            .collect::<Vec<_>>()
    );
    let med_hz = dsp::median(&vln_perf.notes[0].hz);
    assert!(
        cents_diff(med_hz, 850.0).abs() < 25.0,
        "Expected ~850 Hz fundamental without 1/3, 1/5, or 3/4 subharmonic lock, got {med_hz} Hz"
    );
    let min_vln = vln_perf.notes[0]
        .hz
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min);
    let max_vln = vln_perf.notes[0].hz.iter().copied().fold(0.0_f64, f64::max);
    assert!(
        max_vln - min_vln > 12.0,
        "Expressive 5.5 Hz vibrato excursion must remain intact: {min_vln:.2}..{max_vln:.2} Hz"
    );
    let vln_dry = vln_perf.synthesize_dry_for_source(violin).unwrap();
    let contour = crate::source_qualification::evaluate_reference_vs_dry_contour(
        &vln_sig,
        &vln_dry,
        rate,
        SourceAnalysisCapability::BowedHighPitched,
    );
    assert!(
        contour.envelope_correlation.unwrap_or(0.0) > 0.92,
        "Sustained bowed hairpin envelope correlation must exceed 0.92 without plucked swell, got {:?}",
        contour.envelope_correlation
    );
    assert!(
        contour.contour_within_50c_rate.unwrap_or(0.0) > 0.95,
        "Sustained bowed 850 Hz dry contour accuracy must exceed 0.95, got {:?}",
        contour.contour_within_50c_rate
    );

    // 2. Quiet -40 dBFS bowed-low D2 (73.42 Hz) cello entrance after 0.35 s of silence:
    //    must be captured cleanly without pre-onset false voicing!
    let mut vx_sig = vec![0.0_f32; rate as usize * 2];
    let cs = (0.35 * fs) as usize;
    let ce = (1.25 * fs) as usize;
    for i in 0..(ce - cs) {
        let lt = i as f64 / fs;
        let edge = (lt / 0.020).min(1.0) * (((ce - cs - i) as f64) / (0.025 * fs)).min(1.0);
        let s = 0.0095
            * edge
            * ((TAU * 73.42 * lt).sin()
                + 0.65 * (TAU * 146.84 * lt).sin()
                + 0.40 * (TAU * 220.26 * lt).sin());
        vx_sig[cs + i] = s as f32;
    }
    let (vx_perf, _) = analyze_for_source(&vx_sig, rate, cello).unwrap();
    assert_eq!(vx_perf.notes.len(), 1);
    assert!(
        vx_perf.notes[0].start >= 0.335,
        "Pre-onset guard must prevent pre-attack smear before 0.35s, got start={}",
        vx_perf.notes[0].start
    );
    assert!(cents_diff(dsp::median(&vx_perf.notes[0].hz), 73.42).abs() < 25.0);
}

#[test]
fn priority5_automatic_pitch_placement_invariants_uncertainty_bends_and_manual_authority() {
    let rate = 48_000_u32;
    let sources = crate::studio_catalog::source_catalog();
    let flute = sources
        .iter()
        .find(|s| source_analysis_capability(s) == SourceAnalysisCapability::WoodwindReedPitched)
        .expect("woodwind source");

    // Build a synthetic Performance with:
    //   Note 0: C5 (523.25 Hz, Supported frame evidence, clean)
    //   Note 1: E5 slightly flat by -28 cents (~648.68 Hz vs 659.26 Hz, Supported, with +-22c vibrato)
    //   Note 2: G5 (783.99 Hz, Supported, clean)
    //   Note 3: Uncertain low-confidence note (466.16 Hz - 24c, EvidenceStatus::Uncertain frames)
    //   Note 4: Expressive 220-cent upward slide (523.25 Hz -> 594.26 Hz, Supported)
    //   Note 5: Simultaneous chord companion with Note 0 (G4 392.00 Hz, string_id = Some(1))
    let make_hz = |base_hz: f64, frames: usize, vib_cents: f64, slide_cents: f64| -> Vec<f64> {
        (0..frames)
            .map(|i| {
                let u = i as f64 / (frames.saturating_sub(1).max(1)) as f64;
                let c = slide_cents * u + vib_cents * (TAU * 5.5 * (i as f64 * 0.01)).sin();
                base_hz * 2.0_f64.powf(c / 1200.0)
            })
            .collect()
    };
    let make_lvl = |frames: usize| vec![0.18_f64; frames];
    let mut frame_evidence = Vec::new();
    for f_idx in 0..300usize {
        let t = f_idx as f64 * 0.010;
        let (status, tonal_fraction, selected_hz) = if (1.58..=1.92).contains(&t) {
            (EvidenceStatus::Uncertain, 0.28, Some(459.74))
        } else if (0.08..=0.52).contains(&t)
            || (0.58..=1.02).contains(&t)
            || (1.08..=1.52).contains(&t)
            || (1.98..=2.52).contains(&t)
        {
            (EvidenceStatus::Supported, 0.92, Some(523.25))
        } else {
            (EvidenceStatus::Silence, 0.0, None)
        };
        frame_evidence.push(FrameEvidence {
            time_s: t,
            level_rms: if status == EvidenceStatus::Silence {
                0.0
            } else {
                0.18
            },
            status,
            selected_hz,
            tonal_fraction,
            hypotheses: Vec::new(),
        });
    }

    let perf = Performance {
        rate,
        samples: rate as usize * 3,
        hop_s: 0.010,
        notes: vec![
            Note {
                string_id: Some(0),
                re_picks: None,
                start: 0.10,
                end: 0.50,
                hz: make_hz(523.251, 41, 0.0, 0.0),
                level_steps: make_lvl(41),
                _accent: None,
                shape: Shape::default(),
            },
            Note {
                string_id: Some(0),
                re_picks: None,
                start: 0.60,
                end: 1.00,
                hz: make_hz(659.255 * 2.0_f64.powf(-28.0 / 1200.0), 41, 22.0, 0.0),
                level_steps: make_lvl(41),
                _accent: None,
                shape: Shape::default(),
            },
            Note {
                string_id: Some(0),
                re_picks: None,
                start: 1.10,
                end: 1.50,
                hz: make_hz(783.991, 41, 0.0, 0.0),
                level_steps: make_lvl(41),
                _accent: None,
                shape: Shape::default(),
            },
            Note {
                string_id: Some(0),
                re_picks: None,
                start: 1.60,
                end: 1.90,
                hz: make_hz(466.164 * 2.0_f64.powf(-24.0 / 1200.0), 31, 0.0, 0.0),
                level_steps: make_lvl(31),
                _accent: None,
                shape: Shape::default(),
            },
            Note {
                string_id: Some(0),
                re_picks: None,
                start: 2.00,
                end: 2.50,
                hz: make_hz(523.251 * 2.0_f64.powf(-25.0 / 1200.0), 51, 0.0, 220.0),
                level_steps: make_lvl(51),
                _accent: None,
                shape: Shape::default(),
            },
            Note {
                string_id: Some(1),
                re_picks: None,
                start: 0.12,
                end: 0.48,
                hz: make_hz(391.995, 37, 0.0, 0.0),
                level_steps: make_lvl(37),
                _accent: None,
                shape: Shape::default(),
            },
        ],
        frame_evidence,
        voice_track: None,
        analysis_capability: None,
    };

    let ev_sha_before = perf.evidence_sha256().unwrap();
    // Simultaneous chord detection returns the sorted chord group ([0, 5]) and [1] for solo note 1.
    assert_eq!(perf.overlapping_chord_notes(0), vec![0, 5]);
    assert_eq!(perf.overlapping_chord_notes(5), vec![0, 5]);
    assert_eq!(perf.overlapping_chord_notes(1), vec![1]);

    // 1. A0 (`Off`) produces zero contextual shifts and bit-identical dry audio to default VoicingControls.
    let v_a0 = VoicingControls::default();
    assert_eq!(v_a0.pitch_placement_mode, PitchPlacementMode::Off);
    assert_eq!(
        perf.compute_contextual_pitch_shifts_cents(&v_a0, None),
        vec![0.0; 6]
    );
    let dry_default = perf.synthesize_dry_for_source(flute).unwrap();
    let dry_a0 = perf
        .synthesize_dry_with_instructions(flute, &v_a0, None, None)
        .unwrap();
    assert_eq!(dry_default, dry_a0);

    // 2. A1 (`On`) gently pulls Note 1 (-28c flat E5) upward toward E5 (> +10c, <= max_pull),
    //    leaves Uncertain Note 3 at EXACTLY 0.0c, and leaves wide 220c slide Note 4 at EXACTLY 0.0c!
    let v_a1 = VoicingControls {
        pitch_placement_mode: PitchPlacementMode::On,
        ..VoicingControls::default()
    };
    let shifts_a1 = perf.compute_contextual_pitch_shifts_cents(&v_a1, None);
    assert!(
        shifts_a1[1] > 10.0 && shifts_a1[1] <= 35.0,
        "Expected gentle upward contextual pull on -28c E5 in C-major triad context, got {:.2}c",
        shifts_a1[1]
    );
    assert_eq!(
        shifts_a1[3], 0.0,
        "Uncertain low-confidence note must NEVER be shifted by Automatic Pitch Placement"
    );
    assert_eq!(
        shifts_a1[4], 0.0,
        "Expressive >115c slide must NEVER be shifted or flattened by Automatic Pitch Placement"
    );

    // Verify vibrato excursion and Uncertain frame counts remain intact in contextual summary & dry render!
    let sum_a1 = perf.summarize_notes_with_context(&v_a1, None);
    let vib_span_cents = 1200.0 * (sum_a1[1].max_hz / sum_a1[1].min_hz).log2();
    assert!(
        vib_span_cents > 38.0,
        "Expressive +-22c vibrato (~44c peak-to-peak) must remain intact under A1, got {vib_span_cents:.2}c"
    );
    assert!(
        sum_a1[3].uncertain_overlap_count >= 25,
        "Uncertain frame count must remain explicitly preserved, got {}",
        sum_a1[3].uncertain_overlap_count
    );
    let dry_a1 = perf
        .synthesize_dry_with_instructions(flute, &v_a1, None, None)
        .unwrap();
    assert_ne!(dry_a0, dry_a1);
    assert_eq!(perf.evidence_sha256().unwrap(), ev_sha_before);

    // 3. Authoritative manual override (`target_midi = Some(76)` = E5 = 659.255 Hz) wins in BOTH A0 and A1!
    let mut instr = DryRenderInstructions::new(ev_sha_before.clone());
    instr
        .upsert_patch(
            &perf,
            NoteEditPatch {
                index: 1,
                target_midi: Some(76),
                ..Default::default()
            },
        )
        .unwrap();
    let shifts_a1_manual = perf.compute_contextual_pitch_shifts_cents(&v_a1, Some(&instr));
    assert_eq!(
        shifts_a1_manual[1], 0.0,
        "Manual target_midi override must suppress automatic contextual shift completely"
    );
    let sum_a0_manual = perf.summarize_notes_with_context(&v_a0, Some(&instr));
    let sum_a1_manual = perf.summarize_notes_with_context(&v_a1, Some(&instr));
    let med_a0 = sum_a0_manual[1].median_hz;
    let med_a1 = sum_a1_manual[1].median_hz;
    assert!(
        cents_diff(med_a0, 659.255).abs() < 2.5 && (med_a0 - med_a1).abs() < 1e-6,
        "Authoritative target_midi=76 must produce identical E5 center in both A0 ({med_a0:.3} Hz) and A1 ({med_a1:.3} Hz)"
    );

    // 4. Optional Note Consistency aligns repeated pitch-class notes gently without touching Uncertain or bends.
    let mut perf_repeat = perf.clone();
    perf_repeat.notes[2].hz = make_hz(523.251 * 2.0_f64.powf(18.0 / 1200.0), 41, 0.0, 0.0); // repeated C5 +18c sharp
    let v_cons = VoicingControls {
        pitch_placement_mode: PitchPlacementMode::Off,
        pitch_interpretation: PitchInterpretationConfig {
            note_consistency_enabled: true,
            note_consistency_strength: 0.75,
            ..PitchInterpretationConfig::default()
        },
        ..VoicingControls::default()
    };
    let cons_shifts = perf_repeat.compute_contextual_pitch_shifts_cents(&v_cons, None);
    assert!(cons_shifts[0] > 2.0 && cons_shifts[2] < -2.0);
    assert_eq!(cons_shifts[3], 0.0);
    assert_eq!(cons_shifts[4], 0.0);
    assert_eq!(perf.evidence_sha256().unwrap(), ev_sha_before);

    // 5. Complete Note Consistency contract: Chromatic & ManualScale modes, A4=442 Hz reference,
    //    3c deadband, 35c conservative limit, skipped-note diagnostics, and noncumulative evaluation.
    let v_chrom_442 = VoicingControls {
        pitch_placement_mode: PitchPlacementMode::Off,
        pitch_interpretation: PitchInterpretationConfig {
            note_consistency_enabled: true,
            note_consistency_strength: 1.0,
            note_consistency_mode: NoteConsistencyTargetMode::Chromatic,
            reference_a4_hz: 442.0,
            note_consistency_max_cents: 35.0,
            note_consistency_deadband_cents: 3.0,
            ..PitchInterpretationConfig::default()
        },
        ..VoicingControls::default()
    };
    let d_first = perf.evaluate_pitch_interpretation(&v_chrom_442, Some(&instr));
    let d_second = perf.evaluate_pitch_interpretation(&v_chrom_442, Some(&instr));
    assert_eq!(
        d_first, d_second,
        "Repeated interpretation evaluations must be strictly noncumulative"
    );
    assert_eq!(
        d_first.skip_reasons[1].as_deref(),
        Some("manual_pitch_override")
    );
    assert_eq!(
        d_first.skip_reasons[3].as_deref(),
        Some("high_frame_uncertainty")
    );
    assert_eq!(
        d_first.skip_reasons[4].as_deref(),
        Some("preserved_bend_or_slide")
    );
    // Note 0 is 523.251 Hz (0c at A4=440 Hz, -7.8518c at A4=442 Hz); subtracting 3.0c deadband gives +4.8518c!
    assert!(
        (d_first.consistency_shifts_cents[0] - 4.8518).abs() < 0.02,
        "Chromatic A4=442 Hz shift with 3.0c deadband must equal +4.8518c, got {}",
        d_first.consistency_shifts_cents[0]
    );
    // Sub-deadband check (A4=440.5 Hz -> +1.97c < 3.0c deadband -> 0.0c shift with deadband skip reason):
    let mut v_deadband = v_chrom_442.clone();
    v_deadband.pitch_interpretation.reference_a4_hz = 440.5;
    let d_db = perf.evaluate_pitch_interpretation(&v_deadband, Some(&instr));
    assert_eq!(d_db.consistency_shifts_cents[0], 0.0);
    assert_eq!(d_db.skip_reasons[0].as_deref(), Some("within_deadband"));

    // ManualScale mode (C major): F#4 (~369.99 Hz) is 100c away from F4/G4 (> 35c limit), so it abstains!
    let mut perf_fsharp = perf.clone();
    perf_fsharp.notes[0].hz = make_hz(369.994, 41, 0.0, 0.0);
    let v_manual_c_maj = VoicingControls {
        pitch_placement_mode: PitchPlacementMode::Off,
        pitch_interpretation: PitchInterpretationConfig {
            note_consistency_enabled: true,
            note_consistency_strength: 1.0,
            note_consistency_mode: NoteConsistencyTargetMode::ManualScale,
            manual_scale_root_pc: 0,
            manual_scale_mask: 0x0ab5,
            note_consistency_max_cents: 35.0,
            note_consistency_deadband_cents: 3.0,
            ..PitchInterpretationConfig::default()
        },
        ..VoicingControls::default()
    };
    let d_scale = perf_fsharp.evaluate_pitch_interpretation(&v_manual_c_maj, None);
    assert_eq!(
        d_scale.consistency_shifts_cents[0], 0.0,
        "ManualScale must not force deliberate chromatic F#4 across semitones beyond 35c limit"
    );
    assert_eq!(
        d_scale.skip_reasons[0].as_deref(),
        Some("outside_manual_scale_limit")
    );

    // 6. Verify explicit target_midi and target_hz against ACTUAL rendered PCM output frequencies (not just offsets).
    let mut instr_pcm = DryRenderInstructions::new(ev_sha_before.clone());
    instr_pcm
        .upsert_patch(
            &perf,
            NoteEditPatch {
                index: 1,
                target_midi: Some(74), // D5 = 587.330 Hz
                ..Default::default()
            },
        )
        .unwrap();
    instr_pcm
        .upsert_patch(
            &perf,
            NoteEditPatch {
                index: 2,
                target_hz: Some(466.164), // A#4 / Bb4 = 466.164 Hz (deliberate out-of-scale target)
                ..Default::default()
            },
        )
        .unwrap();
    let rendered_pcm = perf
        .synthesize_dry_with_instructions(flute, &v_a1, Some(&instr_pcm), None)
        .unwrap();
    let nfft = 4096_usize;
    let hann = dsp::hann(nfft);
    let mut planner = FftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(nfft);
    let dominant_fft_hz = |t_start_s: f64| -> f64 {
        let i0 = (t_start_s * 48_000.0) as usize;
        let mut buf: Vec<Complex<f64>> = rendered_pcm[i0..(i0 + nfft)]
            .iter()
            .zip(hann.iter())
            .map(|(&s, &w)| Complex::new(f64::from(s) * w, 0.0))
            .collect();
        fft.process(&mut buf);
        let best_bin = (10..(nfft / 2))
            .max_by(|&a, &b| buf[a].norm().total_cmp(&buf[b].norm()))
            .unwrap();
        best_bin as f64 * 48_000.0 / nfft as f64
    };
    let peak_midi_hz = dominant_fft_hz(0.72);
    let peak_target_hz = dominant_fft_hz(1.22);
    assert!(
        cents_diff(peak_midi_hz, 587.330).abs() < 35.0,
        "Rendered PCM fundamental ({peak_midi_hz:.2} Hz) must honor explicit target_midi=74 (587.33 Hz) under A1"
    );
    assert!(
        cents_diff(peak_target_hz, 466.164).abs() < 35.0,
        "Rendered PCM fundamental ({peak_target_hz:.2} Hz) must honor explicit out-of-scale target_hz=466.164 Hz under A1"
    );
}

#[test]
fn retarget_vector_clock_rasterizes_16khz_blueprint_natively_at_96khz() {
    let sources = crate::studio_catalog::source_catalog();
    let flute = sources
        .iter()
        .find(|s| source_analysis_capability(s) == SourceAnalysisCapability::WoodwindReedPitched)
        .expect("woodwind source");

    let hop_s = 0.010;
    let frames = 41;
    let perf_16k = Performance {
        rate: 16_000,
        samples: 8_000, // 0.5 s at 16 kHz
        hop_s,
        notes: vec![Note {
            string_id: Some(0),
            re_picks: None,
            start: 0.05,
            end: 0.45,
            hz: vec![440.0; frames],
            level_steps: vec![0.18; frames],
            _accent: None,
            shape: Shape::default(),
        }],
        frame_evidence: Vec::new(),
        voice_track: None,
        analysis_capability: None,
    };

    let y_16k = perf_16k.synthesize_dry_for_source(flute).unwrap();
    let y_96k = perf_16k
        .synthesize_dry_with_instructions_at_rate(
            flute,
            &VoicingControls::default(),
            None,
            96_000,
            None,
        )
        .unwrap();
    assert_eq!(y_16k.len(), 8_000);
    assert_eq!(y_96k.len(), y_16k.len() * 6);
    assert!(y_96k.iter().all(|s| s.is_finite()));
    let rms_96k = (y_96k
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / y_96k.len() as f64)
        .sqrt();
    assert!(
        rms_96k > 1e-4,
        "expected finite non-zero 96 kHz energy, got {rms_96k}"
    );
    assert_eq!(perf_16k.rate, 16_000);
    assert_eq!(perf_16k.hop_s, hop_s);
}

#[test]
fn vector_bezier_patch_shifts_macro_spine_preserving_micro_vibrato() {
    let hop_s = 0.004;
    let start_s = 0.10;
    let frames = 80;
    let orig_hz: Vec<f64> = (0..frames)
        .map(|k| {
            let t = (k as f64) * hop_s;
            let vib_cents = 30.0 * (TAU * 6.0 * t).sin();
            440.0 * 2.0_f64.powf(vib_cents / 1200.0)
        })
        .collect();
    let end_s = start_s + ((frames - 1) as f64) * hop_s;

    let mut perf = Performance {
        rate: 48_000,
        samples: 48_000,
        hop_s,
        notes: vec![Note {
            string_id: Some(0),
            re_picks: None,
            start: start_s,
            end: end_s,
            hz: orig_hz.clone(),
            level_steps: vec![0.20; frames],
            _accent: None,
            shape: Shape::default(),
        }],
        frame_evidence: Vec::new(),
        voice_track: None,
        analysis_capability: None,
    };

    let shifted_spine = vx_reperform::vector_bezier::MonotoneBezierCurve::from_keyframes(&[
        (start_s, 880.0),
        (0.5 * (start_s + end_s), 880.0),
        (end_s, 880.0),
    ])
    .expect("spine curve");
    let tilt_curve = vx_reperform::vector_bezier::MonotoneBezierCurve::from_keyframes(&[
        (start_s, -6.0),
        (end_s, -6.0),
    ])
    .expect("tilt curve");
    let bloom_curve = vx_reperform::vector_bezier::MonotoneBezierCurve::from_keyframes(&[
        (start_s, 0.0),
        (end_s, 6.0),
    ])
    .expect("bloom curve");

    let ev_sha = perf.evidence_sha256().unwrap();
    let mut instr = DryRenderInstructions::new(ev_sha.clone());
    let patch = NoteEditPatch {
        index: 0,
        vector_curves: Some(vx_reperform::vector_bezier::NoteVectorBezierPatch {
            pitch_spine_hz: Some(shifted_spine),
            vibrato_micro_scale: Some(1.0),
            harmonic_tilt_db_per_oct: Some(tilt_curve),
            timbre_bloom_gain_db: Some(bloom_curve),
            tail_heal_extension_s: Some(0.08),
            tail_heal_decay_db: None,
        }),
        ..Default::default()
    };
    instr.upsert_patch(&perf, patch.clone()).unwrap();
    // Verify DryRenderInstructions v1 baseline stays at version 1 and round-trips vector_curves.
    assert_eq!(instr.version, DRY_RENDER_INSTRUCTIONS_VERSION);
    assert_eq!(instr.note_patches.len(), 1);
    assert!(instr.note_patches[0].vector_curves.is_some());

    let orig_decomp =
        vx_reperform::vector_bezier::decompose_note_pitch_spine(&orig_hz, start_s, hop_s, 5)
            .expect("orig decomp");
    perf.apply_note_patches(&[patch]).unwrap();
    let edited = &perf.notes[0];
    // Original frames shifted up ~1 octave (880 Hz) while retaining exact micro-vibrato residual.
    let mut min_hz = f64::INFINITY;
    let mut max_hz = f64::NEG_INFINITY;
    for (k, &orig) in orig_hz.iter().enumerate() {
        let shifted = edited.hz[k];
        min_hz = min_hz.min(shifted);
        max_hz = max_hz.max(shifted);
        let expected_res = 880.0 * 2.0_f64.powf(orig_decomp.micro_residual_cents[k] / 1200.0);
        let res_err = (1200.0 * (shifted / expected_res).log2()).abs();
        assert!(
            res_err < 0.05,
            "expected frame {k} to preserve exact micro-residual, got err={res_err:.4}c"
        );
        let err_from_octave = (1200.0 * (shifted / (orig * 2.0)).log2()).abs();
        let bound = if (10..(frames - 10)).contains(&k) {
            20.0
        } else {
            35.0
        };
        assert!(
            err_from_octave < bound,
            "expected frame {k} near 2x orig vibrato pitch (< {bound:.0}c), got err={err_from_octave:.2}c"
        );
    }
    let vib_span_cents = 1200.0 * (max_hz / min_hz).log2();
    assert!(
        vib_span_cents > 40.0,
        "expected preserved vibrato excursion > 40c, got {vib_span_cents:.2}c"
    );
    // Harmonic tilt populated mode_weights[2] = -6 dB (0.5x).
    let w2 = edited.shape.mode_weights.get(&2).copied().unwrap_or(1.0);
    assert!(
        (w2 - 0.501_187).abs() < 0.01,
        "expected -6 dB tilt on H2, got {w2}"
    );
    // Bloom curve boosted end of original envelope by ~+6 dB (~2x).
    assert!(edited.level_steps[frames - 1] > edited.level_steps[0] * 1.8);
    // Tail-heal appended 20 hops (0.08 s / 0.004 s) and extended note.end.
    assert_eq!(edited.hz.len(), frames + 20);
    assert_eq!(edited.level_steps.len(), frames + 20);
    assert!((edited.end - (end_s + 0.08)).abs() < 1e-6);
    assert!(edited.level_steps.last().copied().unwrap_or(1.0) < 1e-9);
}
