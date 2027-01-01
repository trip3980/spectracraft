// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

use super::*;
use crate::digest;
use crate::source_qualification::controls::synthesize_builtin_control;
use crate::source_qualification::types::QualificationCriteria;
use std::f64::consts::TAU;
use std::path::Path;

fn criteria_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../vectracraft-mono/source-qualification/criteria.json")
}

#[test]
fn r10_corrupted_dry_audio_fails_independent_pitch_scoring() {
    let rate = 48_000_u32;
    let expected = [
        ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.15,
            offset_s: 0.65,
            hz: Some(220.0),
        },
        ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.75,
            offset_s: 1.25,
            hz: Some(330.0),
        },
    ];
    let exp_refs: Vec<&ExpectedEvent> = expected.iter().collect();

    // Synthesize audio with an octave error on the second note (660 Hz instead of 330 Hz)
    let mut bad_dry = vec![0.0_f32; rate as usize * 2];
    for (onset, offset, hz) in [(0.15, 0.65, 220.0), (0.75, 1.25, 660.0)] {
        let s = (onset * rate as f64) as usize;
        let e = (offset * rate as f64) as usize;
        for (offset_idx, sample) in bad_dry[s..e].iter_mut().enumerate() {
            let lt = offset_idx as f64 / rate as f64;
            *sample = (0.3 * (TAU * hz * lt).sin()) as f32;
        }
    }
    let frames = compute_audio_pitch_frames(&bad_dry, rate);
    let note_criteria = PitchedNoteCriteria {
        min_precision: 0.95,
        min_recall: 0.95,
        onset_tolerance_ms: 50.0,
        pitch_tolerance_cents: 50.0,
        offset_tolerance_min_ms: 50.0,
        offset_tolerance_duration_fraction: 0.20,
        allow_octave_folding: false,
    };
    let cont_criteria = ContinuousVoicedPitchCriteria {
        min_frame_accuracy_within_cents: 0.95,
        pitch_tolerance_cents: 50.0,
        max_raw_octave_error_rate: 0.01,
        count_unresolved_as_incorrect: true,
    };
    let (prec, rec, _, _) = score_pitched_events_from_audio(&exp_refs, &frames, &note_criteria);
    assert!(
        rec < 0.95 || prec < 0.95,
        "Octave-shifted dry audio must fail pitched event scoring (p={prec}, r={rec})"
    );
    let (acc, oct_err) =
        score_continuous_voiced_pitch(&exp_refs, &frames, &cont_criteria).expect("cont score");
    assert!(acc < 0.6, "Expected low continuous accuracy, got {acc}");
    assert!(
        oct_err > 0.3,
        "Expected high raw octave error rate, got {oct_err}"
    );
}

#[test]
fn section6_independent_scorer_audit_without_production_renderer() {
    let criteria_bytes = std::fs::read(criteria_path()).expect("read criteria.json");
    assert_eq!(
        digest::sha256(&criteria_bytes),
        "32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96",
        "Frozen criteria.json digest must never be modified or weakened"
    );
    let criteria: QualificationCriteria =
        serde_json::from_slice(&criteria_bytes).expect("parse criteria.json");
    assert!(!criteria.musical_targets.pitched_notes.allow_octave_folding);

    let rate = 48_000_u32;
    let fs = f64::from(rate);

    // 1. Low bass fundamental (E1 = 41.20 Hz) + pre-onset silence guard (0% false voicing)
    let mut bass_sig = vec![0.0_f32; rate as usize * 2];
    let s1 = (0.30 * fs) as usize;
    let e1 = (1.20 * fs) as usize;
    for (i, slot) in bass_sig[s1..e1].iter_mut().enumerate() {
        let lt = i as f64 / fs;
        let env = (lt / 0.010).min(1.0) * (-(lt / 0.70)).exp();
        *slot = (0.32 * env * ((TAU * 41.20 * lt).sin() + 0.40 * (TAU * 82.40 * lt).sin())) as f32;
    }
    let exp_bass = [ExpectedEvent {
        kind: "pitched".to_string(),
        onset_s: 0.30,
        offset_s: 1.20,
        hz: Some(41.20),
    }];
    let exp_bass_refs: Vec<&ExpectedEvent> = exp_bass.iter().collect();
    let bass_frames = compute_audio_pitch_frames_for_capability(
        &bass_sig,
        rate,
        SourceAnalysisCapability::LowRegisterBassPitched,
    );
    let (bp, br, _, _) = score_pitched_events_from_audio(
        &exp_bass_refs,
        &bass_frames,
        &criteria.musical_targets.pitched_notes,
    );
    let (b_acc, b_oct) = score_continuous_voiced_pitch(
        &exp_bass_refs,
        &bass_frames,
        &criteria.musical_targets.continuous_voiced_pitch,
    )
    .unwrap();
    let b_fv = score_unvoiced_false_voicing_rate(&exp_bass_refs, &bass_frames).unwrap();
    assert_eq!((bp, br), (1.0, 1.0), "low bass 41.20 Hz onset match");
    assert!(
        b_acc >= 0.98 && b_oct == 0.0,
        "low bass acc={b_acc}, oct={b_oct}"
    );
    assert_eq!(
        b_fv, 0.0,
        "pre-onset half-window silence must produce 0 false voicing"
    );

    // 2. Low brass fundamental (D1 = 36.71 Hz)
    let mut tuba_sig = vec![0.0_f32; rate as usize * 2];
    for (i, slot) in tuba_sig[s1..e1].iter_mut().enumerate() {
        let lt = i as f64 / fs;
        let env = (lt / 0.025).min(1.0);
        *slot = (0.30
            * env
            * ((TAU * 36.71 * lt).sin()
                + 0.50 * (TAU * 73.42 * lt).sin()
                + 0.25 * (TAU * 110.13 * lt).sin())) as f32;
    }
    let exp_tuba = [ExpectedEvent {
        kind: "pitched".to_string(),
        onset_s: 0.30,
        offset_s: 1.20,
        hz: Some(36.71),
    }];
    let exp_tuba_refs: Vec<&ExpectedEvent> = exp_tuba.iter().collect();
    let tuba_frames = compute_audio_pitch_frames_for_capability(
        &tuba_sig,
        rate,
        SourceAnalysisCapability::BrassPitched,
    );
    let (tp, tr, _, _) = score_pitched_events_from_audio(
        &exp_tuba_refs,
        &tuba_frames,
        &criteria.musical_targets.pitched_notes,
    );
    let (t_acc, t_oct) = score_continuous_voiced_pitch(
        &exp_tuba_refs,
        &tuba_frames,
        &criteria.musical_targets.continuous_voiced_pitch,
    )
    .unwrap();
    assert_eq!((tp, tr), (1.0, 1.0));
    assert!(t_acc >= 0.98 && t_oct == 0.0);

    // 3. Solo voice vibrato (+/- 30 cents at 5.5 Hz around 220 Hz)
    let mut vib_sig = vec![0.0_f32; rate as usize * 2];
    let mut phase = 0.0_f64;
    for (i, slot) in vib_sig[s1..e1].iter_mut().enumerate() {
        let lt = i as f64 / fs;
        let cents_mod = 30.0 * (TAU * 5.5 * lt).sin();
        let inst_hz = 220.0 * 2.0_f64.powf(cents_mod / 1200.0);
        phase += TAU * inst_hz / fs;
        *slot = (0.28 * (phase.sin() + 0.35 * (2.0 * phase).sin())) as f32;
    }
    let exp_vib = [ExpectedEvent {
        kind: "pitched".to_string(),
        onset_s: 0.30,
        offset_s: 1.20,
        hz: Some(220.0),
    }];
    let exp_vib_refs: Vec<&ExpectedEvent> = exp_vib.iter().collect();
    let vib_frames = compute_audio_pitch_frames_for_capability(
        &vib_sig,
        rate,
        SourceAnalysisCapability::SoloVoice,
    );
    let (v_acc, v_oct) = score_continuous_voiced_pitch(
        &exp_vib_refs,
        &vib_frames,
        &criteria.musical_targets.continuous_voiced_pitch,
    )
    .unwrap();
    assert!(
        v_acc >= 0.95 && v_oct == 0.0,
        "vibrato acc={v_acc}, oct={v_oct}"
    );

    // 4. Continuous pitch bend (196 Hz -> 220 Hz = +200 cents bend -> single continuous contour)
    let mut bend_sig = vec![0.0_f32; rate as usize * 2];
    let mut b_phase = 0.0_f64;
    for (i, slot) in bend_sig[s1..e1].iter_mut().enumerate() {
        let frac = i as f64 / (e1 - s1) as f64;
        let inst_hz = 196.0 * 2.0_f64.powf((200.0 * frac) / 1200.0);
        b_phase += TAU * inst_hz / fs;
        *slot = (0.28 * (b_phase.sin() + 0.30 * (2.0 * b_phase).sin())) as f32;
    }
    let bend_frames = compute_audio_pitch_frames_for_capability(
        &bend_sig,
        rate,
        SourceAnalysisCapability::GuitarPitched,
    );
    let voiced_bend: Vec<f64> = bend_frames.iter().filter_map(|&(_, f)| f).collect();
    assert!(voiced_bend.len() >= 75);
    assert!((voiced_bend.first().unwrap() - 196.0).abs() < 6.0);
    assert!((voiced_bend.last().unwrap() - 220.0).abs() < 6.0);

    // 5. Natural exponential release decay
    let mut decay_sig = vec![0.0_f32; rate as usize * 2];
    let sd = (0.20 * fs) as usize;
    let ed = (1.60 * fs) as usize;
    for (i, slot) in decay_sig[sd..ed].iter_mut().enumerate() {
        let lt = i as f64 / fs;
        let env = (-lt / 0.22).exp();
        *slot = (0.35 * env * (TAU * 330.0 * lt).sin()) as f32;
    }
    let decay_frames = compute_audio_pitch_frames_for_capability(
        &decay_sig,
        rate,
        SourceAnalysisCapability::KeyboardStruckPitched,
    );
    let decay_events = detect_audio_pitched_events(&decay_frames);
    assert_eq!(
        decay_events.len(),
        1,
        "natural decay must not fragment into multiple events"
    );
    assert!(cents_diff(decay_events[0].median_hz, 330.0) < 10.0);

    // 6. Unvoiced broadband breath/fricative noise + silence -> 0% false voicing
    let mut noise_sig = vec![0.0_f32; rate as usize * 2];
    let mut rng = 0x9e37_79b9_7f4a_7c15_u64;
    for slot in &mut noise_sig[s1..e1] {
        rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let u = ((rng >> 32) as f64 / f64::from(u32::MAX)) * 2.0 - 1.0;
        *slot = (0.12 * u) as f32;
    }
    let noise_frames = compute_audio_pitch_frames_for_capability(
        &noise_sig,
        rate,
        SourceAnalysisCapability::SoloVoice,
    );
    let noise_fv = score_unvoiced_false_voicing_rate(&[], &noise_frames).unwrap();
    assert_eq!(
        noise_fv, 0.0,
        "broadband aperiodic noise must report 0 false voicing"
    );

    // 7. Octave error injection on low brass (73.42 Hz synthesized vs 36.71 Hz expected -> MUST FAIL)
    let mut oct_bad = vec![0.0_f32; rate as usize * 2];
    for (i, slot) in oct_bad[s1..e1].iter_mut().enumerate() {
        let lt = i as f64 / fs;
        *slot = (0.30 * (TAU * 73.42 * lt).sin()) as f32;
    }
    let oct_frames = compute_audio_pitch_frames_for_capability(
        &oct_bad,
        rate,
        SourceAnalysisCapability::BrassPitched,
    );
    let (oct_acc, oct_err) = score_continuous_voiced_pitch(
        &exp_tuba_refs,
        &oct_frames,
        &criteria.musical_targets.continuous_voiced_pitch,
    )
    .unwrap();
    assert_eq!(oct_acc, 0.0);
    assert!(
        oct_err
            > criteria
                .musical_targets
                .continuous_voiced_pitch
                .max_raw_octave_error_rate,
        "2f octave error must exceed 1% ceiling without octave folding (got {oct_err})"
    );

    // 8. Pitched percussion mallet strikes (523.25 Hz + 4f overtone) & high woodwind (2637 Hz)
    let mut mallet_sig = vec![0.0_f32; rate as usize * 2];
    for (on, off, hz) in [(0.20, 0.75, 523.25), (0.90, 1.50, 2637.02)] {
        let ms = (on * fs) as usize;
        let me = (off * fs) as usize;
        for (i, slot) in mallet_sig[ms..me].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let env = (lt / 0.004).min(1.0) * (-lt / 0.45).exp();
            *slot =
                (0.30 * env * ((TAU * hz * lt).sin() + 0.20 * (TAU * 4.0 * hz * lt).sin())) as f32;
        }
    }
    let exp_mallet = [
        ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.20,
            offset_s: 0.75,
            hz: Some(523.25),
        },
        ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.90,
            offset_s: 1.50,
            hz: Some(2637.02),
        },
    ];
    let exp_mallet_refs: Vec<&ExpectedEvent> = exp_mallet.iter().collect();
    let mallet_frames = compute_audio_pitch_frames_for_capability(
        &mallet_sig,
        rate,
        SourceAnalysisCapability::PitchedPercussionModal,
    );
    let (mp, mr, _, _) = score_pitched_events_from_audio(
        &exp_mallet_refs,
        &mallet_frames,
        &criteria.musical_targets.pitched_notes,
    );
    assert_eq!((mp, mr), (1.0, 1.0));

    // 9. Unpitched percussion noise transients
    let unpitched_buf = synthesize_builtin_control(
        "builtin:ctrl_unpitched_percussion_clicks",
        rate,
        rate as usize * 2,
    )
    .unwrap();
    let exp_hits = [
        ExpectedEvent {
            kind: "unpitched".to_string(),
            onset_s: 0.20,
            offset_s: 0.28,
            hz: None,
        },
        ExpectedEvent {
            kind: "unpitched".to_string(),
            onset_s: 0.70,
            offset_s: 0.78,
            hz: None,
        },
        ExpectedEvent {
            kind: "unpitched".to_string(),
            onset_s: 1.20,
            offset_s: 1.28,
            hz: None,
        },
    ];
    let exp_hit_refs: Vec<&ExpectedEvent> = exp_hits.iter().collect();
    let (up, ur) = score_unpitched_events(
        &exp_hit_refs,
        &unpitched_buf,
        rate,
        &criteria.musical_targets.unpitched_hits,
    );
    assert_eq!((up, ur), (1.0, 1.0));
}

#[test]
fn priority1_and_2_multipitch_contour_and_resonance_vs_false_excitation_audit() {
    let rate = 48_000_u32;
    let fs = f64::from(rate);
    let criteria: QualificationCriteria =
        serde_json::from_str(&std::fs::read_to_string(criteria_path()).unwrap()).unwrap();

    // 1. Priority 1: Identical audio evaluated under V1_0 vs V1_1 isolates pre-onset YIN boundary delta
    let mut onset_sig = vec![0.0_f32; rate as usize * 2];
    let on_i = (0.40 * fs) as usize;
    let off_i = (0.95 * fs) as usize;
    for (i, slot) in onset_sig[on_i..off_i].iter_mut().enumerate() {
        let lt = i as f64 / fs;
        *slot = (0.32 * (TAU * 330.0 * lt).sin() + 0.16 * (TAU * 660.0 * lt).sin()) as f32;
    }
    let v1_0_frames = compute_audio_pitch_frames_for_scorer(
        &onset_sig,
        rate,
        SourceAnalysisCapability::GuitarPitched,
        ScorerVersion::V1_0Checkpoint5Mono,
    );
    let v1_1_frames = compute_audio_pitch_frames_for_scorer(
        &onset_sig,
        rate,
        SourceAnalysisCapability::GuitarPitched,
        ScorerVersion::V1_1Checkpoint6Mono,
    );
    let v1_0_pre = v1_0_frames
        .iter()
        .filter(|&&(t, f0)| t < 0.395 && f0.is_some())
        .count();
    let v1_1_pre = v1_1_frames
        .iter()
        .filter(|&&(t, f0)| t < 0.395 && f0.is_some())
        .count();
    assert!(
        v1_1_pre == 0 && v1_0_pre >= v1_1_pre,
        "V1_1 pre-onset guard eliminates pre-onset window smear on identical audio (v1_0={v1_0_pre}, v1_1={v1_1_pre})"
    );

    // 2. Priority 2(a): Multi-pitch simultaneous triad (C4 + E4 + G4) passes without octave folding,
    // while octave-corrupted triad (G5 instead of G4) fails!
    let mut triad_good = vec![0.0_f32; rate as usize * 2];
    let mut triad_oct_bad = vec![0.0_f32; rate as usize * 2];
    let ts = (0.25 * fs) as usize;
    let te = (1.05 * fs) as usize;
    for i in 0..(te - ts) {
        let lt = i as f64 / fs;
        let env = (lt / 0.010).min(1.0) * (((te - ts - i) as f64) / (0.015 * fs)).min(1.0);
        let voice = |f0: f64| {
            (TAU * f0 * lt).sin()
                + 0.42 * (TAU * 2.0 * f0 * lt).sin()
                + 0.20 * (TAU * 3.0 * f0 * lt).sin()
        };
        triad_good[ts + i] = (0.14 * env * (voice(261.63) + voice(329.63) + voice(392.00))) as f32;
        triad_oct_bad[ts + i] =
            (0.14 * env * (voice(261.63) + voice(329.63) + voice(784.00))) as f32;
    }
    let exp_triad = [
        ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.25,
            offset_s: 1.05,
            hz: Some(261.63),
        },
        ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.25,
            offset_s: 1.05,
            hz: Some(329.63),
        },
        ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.25,
            offset_s: 1.05,
            hz: Some(392.00),
        },
    ];
    let exp_refs: Vec<&ExpectedEvent> = exp_triad.iter().collect();
    let mp_good_frames =
        estimate_multi_pitch_frames(&triad_good, rate, SourceAnalysisCapability::GuitarPitched);
    let mono_good_frames = compute_audio_pitch_frames(&triad_good, rate);
    let (mp_good, _) = evaluate_multi_pitch_and_mismatch_table(
        "triad_good",
        ScorerVersion::V2_0MultiPitchAndContour,
        &exp_refs,
        &mono_good_frames,
        &mp_good_frames,
        &criteria.musical_targets.pitched_notes,
    );
    assert_eq!(mp_good.multi_pitch_recall, Some(1.0));
    assert_eq!(mp_good.multi_pitch_precision, Some(1.0));
    assert_eq!(mp_good.polyphonic_overlap_matched_count, 3);

    let mp_bad_frames = estimate_multi_pitch_frames(
        &triad_oct_bad,
        rate,
        SourceAnalysisCapability::GuitarPitched,
    );
    let mono_bad_frames = compute_audio_pitch_frames(&triad_oct_bad, rate);
    let (mp_bad, bad_tbl) = evaluate_multi_pitch_and_mismatch_table(
        "triad_oct_bad",
        ScorerVersion::V2_0MultiPitchAndContour,
        &exp_refs,
        &mono_bad_frames,
        &mp_bad_frames,
        &criteria.musical_targets.pitched_notes,
    );
    assert!(
        mp_bad.multi_pitch_recall.unwrap() < 0.75,
        "Octave-shifted voice in triad must NOT match without octave folding: {:?}",
        mp_bad
    );
    assert!(!bad_tbl.unmatched_detected_notes.is_empty());

    // 3. Priority 2(b): Contour evaluator preserves expressive bend/vibrato velocity correlation
    let mut ref_bend = vec![0.0_f32; rate as usize * 2];
    let mut dry_faithful = vec![0.0_f32; rate as usize * 2];
    let mut dry_flattened = vec![0.0_f32; rate as usize * 2];
    let mut ph_ref = 0.0_f64;
    let mut ph_faith = 0.0_f64;
    for i in 0..(te - ts) {
        let lt = i as f64 / fs;
        let frac = i as f64 / (te - ts) as f64;
        let cents_expr = 160.0 * frac + 22.0 * (TAU * 5.5 * lt).sin();
        let hz_ref = 220.0 * 2.0_f64.powf(cents_expr / 1200.0);
        let hz_faith = 220.0 * 2.0_f64.powf((cents_expr + 2.0) / 1200.0);
        ph_ref += TAU * hz_ref / fs;
        ph_faith += TAU * hz_faith / fs;
        ref_bend[ts + i] = (0.28 * (ph_ref.sin() + 0.35 * (2.0 * ph_ref).sin())) as f32;
        dry_faithful[ts + i] = (0.28 * (ph_faith.sin() + 0.35 * (2.0 * ph_faith).sin())) as f32;
        dry_flattened[ts + i] =
            (0.28 * ((TAU * 220.0 * lt).sin() + 0.35 * (TAU * 440.0 * lt).sin())) as f32;
    }
    let cont_good = evaluate_reference_vs_dry_contour(
        &ref_bend,
        &dry_faithful,
        rate,
        SourceAnalysisCapability::GuitarPitched,
    );
    let cont_flat = evaluate_reference_vs_dry_contour(
        &ref_bend,
        &dry_flattened,
        rate,
        SourceAnalysisCapability::GuitarPitched,
    );
    assert!(
        cont_good.pitch_velocity_correlation.unwrap_or(0.0) > 0.85,
        "Faithful bend+vibrato must have high velocity correlation, got {:?}",
        cont_good.pitch_velocity_correlation
    );
    assert!(
        cont_flat.pitch_velocity_correlation.unwrap_or(1.0) < 0.15,
        "Flattened/quantized pitch must fail velocity correlation, got {:?}",
        cont_flat.pitch_velocity_correlation
    );

    // 4. Priority 2(c): Physical resonance vs false excitation separation
    let mut ref_ring = vec![0.0_f32; rate as usize * 2];
    let mut dry_resonance_only = vec![0.0_f32; rate as usize * 2];
    let mut dry_with_false_blip = vec![0.0_f32; rate as usize * 2];
    let n_on = (0.20 * fs) as usize;
    let n_nom_off = (0.70 * fs) as usize;
    let n_tail_end = (1.25 * fs) as usize;
    for i in n_on..n_tail_end {
        let lt = (i - n_on) as f64 / fs;
        let env = if i < n_nom_off {
            0.30 * (-lt / 0.65).exp()
        } else {
            let tail_t = (i - n_nom_off) as f64 / fs;
            0.30 * (-0.50 / 0.65_f64).exp() * (-tail_t / 0.22).exp()
        };
        let s = (env * ((TAU * 220.0 * lt).sin() + 0.30 * (TAU * 440.0 * lt).sin())) as f32;
        ref_ring[i] = s;
        dry_resonance_only[i] = s;
        dry_with_false_blip[i] = s;
    }
    let bs = (1.45 * fs) as usize;
    let be = (1.75 * fs) as usize;
    for (i, slot) in dry_with_false_blip[bs..be].iter_mut().enumerate() {
        let lt = i as f64 / fs;
        *slot = (0.24 * (TAU * 370.0 * lt).sin()) as f32;
    }
    let exp_single = [ExpectedEvent {
        kind: "pitched".to_string(),
        onset_s: 0.20,
        offset_s: 0.70,
        hz: Some(220.0),
    }];
    let exp_single_refs: Vec<&ExpectedEvent> = exp_single.iter().collect();

    let res_clean_mono = compute_audio_pitch_frames(&dry_resonance_only, rate);
    let res_clean_mp = estimate_multi_pitch_frames(
        &dry_resonance_only,
        rate,
        SourceAnalysisCapability::GuitarPitched,
    );
    let rep_clean = evaluate_resonance_vs_false_excitation(
        &exp_single_refs,
        &ref_ring,
        &dry_resonance_only,
        rate,
        SourceAnalysisCapability::GuitarPitched,
        &res_clean_mono,
        &res_clean_mp,
    );
    assert!(
        rep_clean.physical_resonance_frames > 0 && rep_clean.false_excitation_frames == 0,
        "Causal decaying post-offset tail must classify as physical resonance with 0 false excitation: {:?}",
        rep_clean
    );

    let res_blip_mono = compute_audio_pitch_frames(&dry_with_false_blip, rate);
    let res_blip_mp = estimate_multi_pitch_frames(
        &dry_with_false_blip,
        rate,
        SourceAnalysisCapability::GuitarPitched,
    );
    let rep_blip = evaluate_resonance_vs_false_excitation(
        &exp_single_refs,
        &ref_ring,
        &dry_with_false_blip,
        rate,
        SourceAnalysisCapability::GuitarPitched,
        &res_blip_mono,
        &res_blip_mp,
    );
    assert!(
        rep_blip.false_excitation_frames >= 15 && rep_blip.silent_hallucination_frames >= 15,
        "Spurious post-offset blip must classify as false excitation: {:?}",
        rep_blip
    );
}

#[test]
fn priority3_pitch_coverage_separates_conditional_accuracy_from_total_coverage_and_handles_silence()
{
    let mut ref_frames = Vec::new();
    let mut rec_frames = Vec::new();
    for i in 0..150usize {
        let t = i as f64 * 0.010;
        let r = if i < 100 { Some(440.0) } else { None };
        let d = if i < 40 {
            Some(440.0)
        } else if (110..115).contains(&i) {
            Some(330.0)
        } else {
            None
        };
        ref_frames.push((t, r));
        rec_frames.push((t, d));
    }
    let cov = evaluate_pitch_coverage_from_frames(&ref_frames, &rec_frames, 50.0);
    assert_eq!(cov.total_frames, 150);
    assert_eq!(cov.reference_voiced_frames, 100);
    assert_eq!(cov.reconstructed_voiced_frames, 45);
    assert_eq!(cov.jointly_voiced_frames, 40);
    assert_eq!(cov.correct_jointly_voiced_frames, 40);
    assert_eq!(cov.missed_reference_voicing, 60);
    assert_eq!(cov.false_reconstructed_voicing, 5);
    assert_eq!(cov.conditional_pitch_accuracy, Some(1.0));
    assert_eq!(cov.correct_reference_pitch_coverage, Some(0.40));
    assert_eq!(
        cov.correct_reference_pitch_coverage,
        Some(cov.correct_jointly_voiced_frames as f64 / cov.reference_voiced_frames as f64)
    );
    assert_eq!(cov.missed_reference_voicing_rate, Some(0.60));
    assert_eq!(cov.false_reconstructed_voicing_rate, Some(5.0 / 50.0));

    let silent_ref: Vec<(f64, Option<f64>)> = (0..50).map(|i| (i as f64 * 0.01, None)).collect();
    let hallucinated_rec: Vec<(f64, Option<f64>)> = (0..50)
        .map(|i| (i as f64 * 0.01, if i < 3 { Some(220.0) } else { None }))
        .collect();
    let cov_sil = evaluate_pitch_coverage_from_frames(&silent_ref, &hallucinated_rec, 50.0);
    assert_eq!(cov_sil.reference_voiced_frames, 0);
    assert_eq!(cov_sil.reconstructed_voiced_frames, 3);
    assert_eq!(cov_sil.jointly_voiced_frames, 0);
    assert_eq!(cov_sil.correct_jointly_voiced_frames, 0);
    assert_eq!(cov_sil.missed_reference_voicing, 0);
    assert_eq!(cov_sil.false_reconstructed_voicing, 3);
    assert_eq!(cov_sil.conditional_pitch_accuracy, None);
    assert_eq!(cov_sil.correct_reference_pitch_coverage, None);
    assert_eq!(cov_sil.missed_reference_voicing_rate, None);
    assert_eq!(cov_sil.false_reconstructed_voicing_rate, Some(3.0 / 50.0));
}

#[test]
fn estimate_multi_pitch_frames_ignores_nan_frames_without_panic() {
    let mut sig = vec![0.25_f32; 8_192];
    sig[500] = f32::NAN;
    let frames = estimate_multi_pitch_frames(&sig, 48_000, SourceAnalysisCapability::GuitarPitched);
    assert!(!frames.is_empty());
    assert!(frames
        .iter()
        .all(|(t, f0s)| t.is_finite() && f0s.iter().all(|f| f.is_finite())));
    assert!(
        estimate_multi_pitch_frames(&[0.25; 512], 20, SourceAnalysisCapability::GuitarPitched,)
            .iter()
            .all(|(t, f0s)| t.is_finite() && f0s.iter().all(|f| f.is_finite()))
    );
}

#[test]
fn adversarial_scorer_guards_nan_cents_coverage_resonance_and_extreme_rates() {
    // 1. cents_diff must return +Inf (not NaN) on NaN/Inf inputs
    assert!(
        cents_diff(f64::NAN, 440.0).is_infinite(),
        "cents_diff(NaN, 440.0) leaked NaN"
    );
    assert!(
        cents_diff(f64::INFINITY, f64::INFINITY).is_infinite(),
        "cents_diff(Inf, Inf) leaked NaN"
    );

    // 2. evaluate_pitch_coverage_from_frames must treat Some(NaN) / Some(-10.0) as unvoiced
    let cov = evaluate_pitch_coverage_from_frames(
        &[(0.10, Some(f64::NAN)), (0.11, Some(-50.0))],
        &[(0.10, Some(440.0)), (0.11, Some(f64::INFINITY))],
        50.0,
    );
    assert_eq!(cov.reference_voiced_frames, 0);
    assert_eq!(cov.reconstructed_voiced_frames, 1);
    assert_eq!(cov.jointly_voiced_frames, 0);

    // 3. detect_audio_pitched_events must ignore non-finite f0 frames
    let bad_frames = vec![
        (0.10, Some(f64::NAN)),
        (0.11, Some(f64::NAN)),
        (0.12, Some(f64::NAN)),
        (0.13, Some(f64::NAN)),
    ];
    assert!(
        detect_audio_pitched_events(&bad_frames).is_empty(),
        "detect_audio_pitched_events emitted NaN note"
    );

    // 4. evaluate_resonance_vs_false_excitation must catch silent hallucination even if reference has NaN
    let rate = 48_000_u32;
    let mut ref_nan = vec![0.0_f32; rate as usize];
    ref_nan[24_000] = f32::NAN;
    let dry_blip = vec![0.25_f32; rate as usize];
    let exp = [ExpectedEvent {
        kind: "pitched".to_string(),
        onset_s: 0.05,
        offset_s: 0.20,
        hz: Some(220.0),
    }];
    let exp_refs: Vec<&ExpectedEvent> = exp.iter().collect();
    let mono_frames = vec![(0.50, Some(370.0))];
    let res = evaluate_resonance_vs_false_excitation(
        &exp_refs,
        &ref_nan,
        &dry_blip,
        rate,
        SourceAnalysisCapability::GuitarPitched,
        &mono_frames,
        &[],
    );
    assert_eq!(
        res.silent_hallucination_frames, 1,
        "NaN in silent reference bypassed silent_hallucination check: {res:?}"
    );

    // 5. Extreme sample rates / win_ms must return empty cleanly without overflow or OOM
    assert!(compute_audio_pitch_frames_with_bounds(
        &[0.25; 1024],
        u32::MAX,
        60,
        32.0,
        2000.0,
        true
    )
    .is_empty());
    assert!(compute_audio_pitch_frames_with_bounds(
        &[0.25; 1024],
        48_000,
        usize::MAX,
        32.0,
        2000.0,
        true
    )
    .is_empty());
    assert!(estimate_multi_pitch_frames(
        &[0.25; 1024],
        u32::MAX,
        SourceAnalysisCapability::GuitarPitched
    )
    .is_empty());
}

#[test]
fn contour_zero_frames_tsv_formula_quoting_ghost_hits_and_polyphonic_false_excitation() {
    // 1. Short 64-sample buffers produce 0 YIN frames and must report voicing_agreement_rate == 0.0
    let short_buf = [0.1_f32; 64];
    let short_cont = evaluate_reference_vs_dry_contour(
        &short_buf,
        &short_buf,
        48_000,
        SourceAnalysisCapability::GuitarPitched,
    );
    assert_eq!(short_cont.total_frames, 0);
    assert_eq!(short_cont.voicing_agreement_rate, 0.0);

    // 2. Leading tabs/spaces before spreadsheet formula sigils must be quoted in TSV output
    let tbl = CaseMismatchTable {
        case_id: "tsv_formula_probe".to_string(),
        scorer_version: "2.1.0".to_string(),
        expected_notes: vec![NoteMismatchEntry {
            expected_index: 0,
            kind: "\t=CMD()".to_string(),
            expected_onset_s: 0.1,
            expected_offset_s: 0.5,
            expected_hz: Some(440.0),
            overlaps_simultaneous_note: false,
            mono_matched: false,
            mono_detected_onset_s: None,
            mono_detected_offset_s: None,
            mono_detected_hz: None,
            mono_onset_err_ms: None,
            mono_offset_err_ms: None,
            mono_cents_err: None,
            multi_pitch_matched: false,
            multi_detected_onset_s: None,
            multi_detected_offset_s: None,
            multi_detected_hz: None,
            classification: " =1+1".to_string(),
        }],
        unmatched_detected_notes: Vec::new(),
    };
    let tsv = format_mismatch_table_tsv(&tbl);
    assert!(
        tsv.contains("' =CMD()") && tsv.contains("' =1+1"),
        "TSV formula cells with leading whitespace must be quoted: {tsv}"
    );

    // 3. Ghost unpitched hits must be excluded from recall denominator when include_ghost_notes_in_denominator == false
    let rate = 48_000_u32;
    let mut one_hit_pcm = vec![0.0_f32; rate as usize];
    for sample in &mut one_hit_pcm[9_600..11_000] {
        *sample = 0.35;
    }
    let main_hit = ExpectedEvent {
        kind: "unpitched".to_string(),
        onset_s: 0.20,
        offset_s: 0.28,
        hz: None,
    };
    let ghost_hit = ExpectedEvent {
        kind: "unpitched_ghost".to_string(),
        onset_s: 0.65,
        offset_s: 0.70,
        hz: None,
    };
    let hit_refs = [&main_hit, &ghost_hit];
    let crit_exclude = crate::source_qualification::types::UnpitchedHitCriteria {
        min_precision: 0.90,
        min_recall: 0.90,
        onset_tolerance_ms: 45.0,
        include_ghost_notes_in_denominator: false,
    };
    let crit_include = crate::source_qualification::types::UnpitchedHitCriteria {
        include_ghost_notes_in_denominator: true,
        ..crit_exclude.clone()
    };
    assert_eq!(
        score_unpitched_events(&hit_refs, &one_hit_pcm, rate, &crit_exclude),
        (1.0, 1.0)
    );
    assert_eq!(
        score_unpitched_events(&hit_refs, &one_hit_pcm, rate, &crit_include),
        (1.0, 0.5)
    );

    // 4. Piccolo control at 8 kHz must bandlimit harmonics >= 4 kHz so 3*2637.02 Hz never aliases to 88.94 Hz
    let pic_8k =
        synthesize_builtin_control("builtin:ctrl_woodwind_piccolo_high_register", 8_000, 20_000)
            .expect("piccolo 8 kHz control");
    let alias_re_im = pic_8k[12_800..16_800].iter().enumerate().fold(
        (0.0_f64, 0.0_f64),
        |(re, im), (idx, &s)| {
            let ang = TAU * 88.94 * (idx as f64) / 8_000.0;
            (re + f64::from(s) * ang.cos(), im - f64::from(s) * ang.sin())
        },
    );
    let alias_amp =
        2.0 * (alias_re_im.0 * alias_re_im.0 + alias_re_im.1 * alias_re_im.1).sqrt() / 4_000.0;
    assert!(
        alias_amp < 1.0e-3,
        "Piccolo 8 kHz control leaked aliased 88.94 Hz partial: amp={alias_amp}"
    );

    // 5. Polyphonic spurious upper voice [220.0_decaying, 1760.0_spurious] must be flagged as false excitation
    let mut ref_decay = vec![0.0_f32; rate as usize * 2];
    let mut dry_decay = vec![0.0_f32; rate as usize * 2];
    for (idx, (r_slot, d_slot)) in ref_decay.iter_mut().zip(dry_decay.iter_mut()).enumerate() {
        let t = idx as f64 / f64::from(rate);
        if (0.20..1.20).contains(&t) {
            let env = 0.25 * (-(t - 0.20) / 0.40).exp();
            let s = (env * (TAU * 220.0 * t).sin()) as f32;
            *r_slot = s;
            *d_slot = s;
        }
    }
    let exp_note = ExpectedEvent {
        kind: "pitched".to_string(),
        onset_s: 0.20,
        offset_s: 0.70,
        hz: Some(220.0),
    };
    let exp_slice = [&exp_note];
    let mono_frames = vec![(0.75, Some(220.0)), (0.90, Some(220.0))];
    let multi_frames = vec![(0.75, vec![220.0]), (0.90, vec![220.0, 1760.0])];
    let res_poly = evaluate_resonance_vs_false_excitation(
        &exp_slice,
        &ref_decay,
        &dry_decay,
        rate,
        SourceAnalysisCapability::GuitarPitched,
        &mono_frames,
        &multi_frames,
    );
    assert_eq!(res_poly.false_excitation_frames, 1);
    assert_eq!(res_poly.spurious_pitch_frames, 1);
}

#[test]
fn contour_from_frames_filters_non_finite_and_non_positive_f0_values() {
    let ref_pcm = [0.1_f32; 1024];
    let dry_pcm = [0.1_f32; 1024];
    let ref_frames = [
        (0.10, Some(f64::NAN)),
        (0.11, Some(-50.0)),
        (0.12, Some(f64::INFINITY)),
        (0.13, Some(440.0)),
    ];
    let dry_frames = [
        (0.10, Some(440.0)),
        (0.11, Some(440.0)),
        (0.12, Some(440.0)),
        (0.13, Some(440.0)),
    ];
    let rep = evaluate_reference_vs_dry_contour_from_frames(
        &ref_pcm,
        &dry_pcm,
        48_000,
        &ref_frames,
        &dry_frames,
    );
    assert_eq!(rep.jointly_voiced_frames, 1);
    assert_eq!(rep.contour_cents_mae, Some(0.0));
    assert_eq!(rep.contour_median_abs_cents, Some(0.0));
    assert!(
        serde_json::to_string(&rep).is_ok(),
        "contour evaluation report must serialize cleanly to JSON"
    );
}
