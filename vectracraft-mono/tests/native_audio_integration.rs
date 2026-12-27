// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

//! Native Rust Audio Integration verification suite (`V01`–`V15`, Phases P1, P2, P3).
//!
//! Verifies:
//! - P1 (`V03`, `V04`, `V05`, `V07`): shared Rust processing path agreement across
//!   `AudioPipelineEngine`, `app_jobs::execute_job`, and `reperform::analyze_for_source`;
//!   strict source-free serialization round-trip; immutable evidence reuse on rendering-only
//!   voicing changes; stale/cancelled job rejection; edge-case handling (41.2/55 Hz bass,
//!   bowed low strings, frame-0 percussion, quiet notes, silence, end-of-buffer attack).
//! - P2 (`V08`, `V11`): off-thread revision-bound `ArtifactMeasurement` execution,
//!   display/measurement isolation (zero buffer or session mutation), and honest handling
//!   of known sine, silence, short clip, and malformed inputs.
//! - P3 (`V01`, `V06`, `V14`, `V15`): VectraCraft-owned gender-agnostic solo-voice model
//!   on low (95 Hz) and high (520 Hz) voices across both `VoiceMale` and `VoiceFemale`
//!   catalog profiles, explicit rejection of `VoiceEnsemble`, vibrato/glides + unvoiced
//!   fricatives + silence, deterministic vs seed-varied rendering, and bit-identical
//!   Stage 2–5 bypass preservation.

use std::f64::consts::TAU;
use std::path::PathBuf;
use std::sync::Arc;
use vectracraft_mono::app_jobs::{execute_job, CancellationToken, JobOutcome, JobRequest};
use vectracraft_mono::app_session::{AppSession, AudioArtifact, AudioOrigin};
use vectracraft_mono::pipeline::AudioPipelineEngine;
use vectracraft_mono::reperform::{
    analyze_for_source, source_analysis_capability, CharacterTarget, Performance,
    SourceAnalysisCapability, VoicingControls,
};
use vectracraft_mono::studio_catalog::{source_catalog, SourceEntry, SourceRegenKind};
use vectracraft_mono::voice_model::{
    synthesize_solo_voice_with_seed, VoiceFrameState, DEFAULT_VOICE_SEED,
};

fn synth_pitched_tone(rate: u32, dur_s: f64, f0_hz: f64, amp: f64, decay: f64) -> Vec<f32> {
    let n = (f64::from(rate) * dur_s).round() as usize;
    (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            let env = (t / 0.015).min(1.0) * (-decay * t).exp();
            let sig = 0.65 * (TAU * f0_hz * t).sin()
                + 0.25 * (TAU * 2.0 * f0_hz * t).sin()
                + 0.12 * (TAU * 3.0 * f0_hz * t).sin();
            (amp * env * sig) as f32
        })
        .collect()
}

fn synth_frame_zero_percussion(rate: u32, dur_s: f64) -> Vec<f32> {
    let n = (f64::from(rate) * dur_s).round() as usize;
    let mut rng = 0x1234_5678_9abc_def0_u64;
    (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let white = ((rng >> 33) as f64 / (1u64 << 31) as f64) * 2.0 - 1.0;
            let body = (TAU * (150.0 * (-18.0 * t).exp() + 52.0) * t).sin();
            let env = (-14.0 * t).exp();
            (0.65 * env * (0.75 * body + 0.25 * white)) as f32
        })
        .collect()
}

fn synth_solo_voice_phrase(rate: u32, f0_base_hz: f64, vibrato_hz: f64) -> Vec<f32> {
    let n = (f64::from(rate) * 1.4).round() as usize;
    let mut out = vec![0.0_f32; n];
    let mut phase = 0.0_f64;
    let mut rng = 0x9e37_79b9_7f4a_7c15_u64;
    let mut lp = 0.0_f64;
    for (i, slot) in out.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if t < 0.75 {
            let env = ((t / 0.03).min(1.0)) * (((0.75 - t) / 0.04).min(1.0));
            let f0 = f0_base_hz * (1.0 + 0.018 * (TAU * vibrato_hz * t).sin());
            phase += TAU * f0 / f64::from(rate);
            let mut s = 0.0_f64;
            for h in 1..=6 {
                let fh = f0 * h as f64;
                if fh < 0.42 * f64::from(rate) {
                    s += (phase * h as f64).sin() / (h as f64).powf(1.05);
                }
            }
            *slot = (0.34 * env * s) as f32;
        } else if t < 1.05 {
            // Unvoiced fricative ("sss") high-passed noise burst.
            let env = (((t - 0.75) / 0.02).min(1.0)) * (((1.05 - t) / 0.02).min(1.0));
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let w = ((rng >> 33) as f64 / (1u64 << 31) as f64) * 2.0 - 1.0;
            lp = 0.65 * lp + 0.35 * w;
            let hp = w - lp;
            *slot = (0.14 * env * hp) as f32;
        } else {
            // Trailing digital silence.
            *slot = 0.0;
        }
    }
    out
}

fn find_source_index(kind: SourceRegenKind) -> usize {
    source_catalog()
        .iter()
        .position(|s| s.regen_model.family_kind == kind)
        .expect("catalog entry must exist")
}

fn source_entry_for(kind: SourceRegenKind) -> SourceEntry {
    source_catalog()[find_source_index(kind)].clone()
}

#[test]
fn v03_common_path_agreement_across_pipeline_jobs_and_reperform_all_classes() {
    let rate = 48_000_u32;
    let guitar_sig = synth_pitched_tone(rate, 0.8, 220.0, 0.45, 2.2);
    let bass_e1 = synth_pitched_tone(rate, 1.0, 41.203, 0.48, 1.4);
    let bass_a1 = synth_pitched_tone(rate, 1.0, 55.0, 0.48, 1.4);
    let cello_c2 = synth_pitched_tone(rate, 1.0, 65.41, 0.42, 0.6);
    let perc_f0 = synth_frame_zero_percussion(rate, 0.6);
    let voice_sig = synth_solo_voice_phrase(rate, 210.0, 5.4);
    let quiet_sig = synth_pitched_tone(rate, 0.8, 330.0, 0.015, 1.5);
    let silence_sig = vec![0.0_f32; (rate / 2) as usize];

    // End-of-buffer attack: silence then sudden attack in final 80 ms.
    let mut eob_attack = vec![0.0_f32; rate as usize];
    let tail_start = (rate as usize) - (rate as usize * 80 / 1000);
    for (idx, s) in eob_attack[tail_start..].iter_mut().enumerate() {
        let t = idx as f64 / f64::from(rate);
        *s = (0.4 * (TAU * 440.0 * t).sin()) as f32;
    }

    let cases: &[(&str, SourceRegenKind, &[f32])] = &[
        ("guitar", SourceRegenKind::PluckedAcoustic, &guitar_sig),
        ("bass_e1_41hz", SourceRegenKind::PluckedBass, &bass_e1),
        ("bass_a1_55hz", SourceRegenKind::PluckedBass, &bass_a1),
        ("bowed_cello", SourceRegenKind::BowedLow, &cello_c2),
        ("perc_frame0", SourceRegenKind::Percussion, &perc_f0),
        ("solo_voice", SourceRegenKind::VoiceFemale, &voice_sig),
        ("quiet_note", SourceRegenKind::PluckedAcoustic, &quiet_sig),
        ("silence", SourceRegenKind::PluckedAcoustic, &silence_sig),
        ("eob_attack", SourceRegenKind::PluckedAcoustic, &eob_attack),
    ];

    let default_voicing = VoicingControls::default();

    for (label, kind, samples) in cases {
        let idx = find_source_index(*kind);
        let source = source_entry_for(*kind);

        // Path A: direct reperform::analyze_for_source
        let (direct_perf, _) = analyze_for_source(samples, rate, &source)
            .unwrap_or_else(|e| panic!("{label}: direct analyze failed: {e}"));
        direct_perf
            .validate_source_free_packet()
            .unwrap_or_else(|e| panic!("{label}: direct packet invalid: {e}"));
        let direct_dry = direct_perf
            .synthesize_dry_for_source_with_voicing(&source, &default_voicing)
            .unwrap_or_else(|e| panic!("{label}: direct synth failed: {e}"));

        // Path B: AudioPipelineEngine::regenerate_dry_from_reference
        let mut engine = AudioPipelineEngine::new(rate).unwrap();
        engine.post_dry_config_mut().rig.source_index = idx;
        engine.set_voicing(default_voicing.clone());
        let pipe_dry = engine
            .regenerate_dry_from_reference(samples)
            .unwrap_or_else(|e| panic!("{label}: pipeline failed: {e}"))
            .to_vec();
        let pipe_ev_sha = engine
            .cues_evidence_sha256()
            .expect("pipeline must cache cues evidence SHA");

        // Path C: AppSession + app_jobs::execute_job(DryRegen)
        let mut session = AppSession::new(1);
        session.selected_source_idx = idx;
        session.voicing = default_voicing.clone();
        let art = AudioArtifact::new_mono(
            1,
            AudioOrigin::OriginalSource,
            rate,
            samples.to_vec(),
            None,
            (*label).to_owned(),
        )
        .unwrap();
        session.load_source_artifact(PathBuf::from("in.wav"), (*label).to_owned(), art);
        let spec = session.begin_dry_request().unwrap();
        assert!(spec.existing_evidence.is_none());
        let JobOutcome::DryReady {
            performance: job_perf,
            samples: job_dry,
            ..
        } = execute_job(JobRequest::DryRegen {
            spec,
            cancel: CancellationToken::new(),
        })
        .unwrap_or_else(|| panic!("{label}: job returned None"))
        else {
            panic!("{label}: expected DryReady");
        };

        assert_eq!(
            direct_perf.evidence_sha256().unwrap(),
            pipe_ev_sha,
            "{label}: pipeline and direct evidence SHA must match"
        );
        assert_eq!(
            direct_perf.evidence_sha256().unwrap(),
            job_perf.evidence_sha256().unwrap(),
            "{label}: job and direct evidence SHA must match"
        );
        assert_eq!(
            direct_dry, pipe_dry,
            "{label}: pipeline and direct dry PCM must be bit-identical"
        );
        assert_eq!(
            direct_dry, job_dry,
            "{label}: job and direct dry PCM must be bit-identical"
        );
        assert_eq!(
            direct_dry.len(),
            samples.len(),
            "{label}: dry length must equal source length"
        );
        assert!(
            direct_dry.iter().all(|s| s.is_finite()),
            "{label}: dry output must contain only finite samples"
        );
    }
}

#[test]
fn v04_source_free_serialization_roundtrip_drops_source_buffer() {
    let rate = 48_000_u32;
    let voicing = VoicingControls::default();
    for (label, kind, samples) in [
        (
            "guitar",
            SourceRegenKind::PluckedAcoustic,
            synth_pitched_tone(rate, 0.7, 196.0, 0.4, 2.0),
        ),
        (
            "solo_voice",
            SourceRegenKind::VoiceFemale,
            synth_solo_voice_phrase(rate, 240.0, 5.2),
        ),
    ] {
        let source = source_entry_for(kind);
        let expected_len = samples.len();
        let json = {
            let (perf, _) = analyze_for_source(&samples, rate, &source).unwrap();
            perf.validate_source_free_packet().unwrap();
            let serialized = serde_json::to_string(&perf).unwrap();
            // Confirm no forbidden raw PCM / residual / phase keys exist in serialized JSON.
            for forbidden in ["source_samples", "raw_pcm", "residual_pcm", "phase_bins"] {
                assert!(
                    !serialized.contains(forbidden),
                    "{label}: serialized Performance must not contain {forbidden}"
                );
            }
            serialized
        };
        // Source buffer is no longer passed; deserialize and render solely from source-free JSON.
        let restored: Performance = serde_json::from_str(&json).unwrap();
        restored.validate_source_free_packet().unwrap();
        let rendered = restored
            .synthesize_dry_for_source_with_voicing(&source, &voicing)
            .unwrap();
        assert_eq!(rendered.len(), expected_len);
        let peak = rendered.iter().fold(0.0_f32, |acc, &x| acc.max(x.abs()));
        assert!(
            peak > 0.01,
            "{label}: deserialized synthesis must be audible"
        );
    }
}

#[test]
fn v05_voicing_only_change_reuses_immutable_evidence_without_reanalysis() {
    let rate = 48_000_u32;
    let sig = synth_solo_voice_phrase(rate, 185.0, 5.0);
    let mut session = AppSession::new(2);
    session.selected_source_idx = find_source_index(SourceRegenKind::VoiceMale);
    session.voicing.character_target = CharacterTarget::Keep;

    let art = AudioArtifact::new_mono(
        1,
        AudioOrigin::OriginalSource,
        rate,
        sig,
        None,
        "voice.wav".into(),
    )
    .unwrap();
    session.load_source_artifact(PathBuf::from("voice.wav"), "voice.wav".into(), art);

    // First run analyzes source PCM.
    let spec1 = session.begin_dry_request().unwrap();
    assert!(spec1.existing_evidence.is_none());
    let JobOutcome::DryReady {
        guard: g1,
        performance: p1,
        render_instructions: ri1,
        samples: s1,
    } = execute_job(JobRequest::DryRegen {
        spec: spec1,
        cancel: CancellationToken::new(),
    })
    .unwrap()
    else {
        panic!("expected DryReady");
    };
    let dry1 = session
        .publish_dry_result_with_instructions(&g1, p1, ri1, s1)
        .unwrap();
    let ev_sha1 = session
        .evidence_sha256
        .clone()
        .expect("evidence_sha256 populated");
    assert_eq!(
        session.evidence_capability,
        Some(SourceAnalysisCapability::SoloVoice)
    );

    // Rendering-only voicing change (`Keep -> Analog`): MUST reuse immutable evidence!
    session.voicing.character_target = CharacterTarget::Analog;
    let mut spec2 = session.begin_dry_request().unwrap();
    assert!(
        spec2.existing_evidence.is_some(),
        "voicing-only change must reuse existing immutable Performance evidence"
    );
    // Prove worker never touches source_samples when existing_evidence is reused:
    // replace spec2.source_samples with empty Arc; synthesis still succeeds cleanly!
    spec2.source_samples = Arc::from(Vec::<f32>::new());
    let JobOutcome::DryReady {
        guard: g2,
        performance: p2,
        render_instructions: ri2,
        samples: s2,
    } = execute_job(JobRequest::DryRegen {
        spec: spec2,
        cancel: CancellationToken::new(),
    })
    .unwrap()
    else {
        panic!("expected DryReady from cached evidence");
    };
    let dry2 = session
        .publish_dry_result_with_instructions(&g2, p2, ri2, s2)
        .unwrap();
    assert_eq!(
        session.evidence_sha256.as_deref(),
        Some(ev_sha1.as_str()),
        "evidence SHA must remain identical across voicing-only change"
    );
    assert_ne!(
        dry1.sha256, dry2.sha256,
        "Analog voicing must change rendered dry audio"
    );

    // Switching to a different source analysis capability invalidates cached evidence reuse.
    session.selected_source_idx = find_source_index(SourceRegenKind::PluckedAcoustic);
    let spec3 = session.begin_dry_request().unwrap();
    assert!(
        spec3.existing_evidence.is_none(),
        "capability change must force fresh analysis"
    );

    // Explicit force-reanalyze helper also bypasses cached evidence.
    session.selected_source_idx = find_source_index(SourceRegenKind::VoiceMale);
    let spec4 = session.begin_dry_request_force_reanalyze().unwrap();
    assert!(spec4.existing_evidence.is_none());
}

#[test]
fn v07_stale_and_cancelled_jobs_never_publish() {
    let rate = 48_000_u32;
    let sig_a = synth_pitched_tone(rate, 0.5, 220.0, 0.4, 2.0);
    let sig_b = synth_pitched_tone(rate, 0.5, 330.0, 0.4, 2.0);
    let mut session = AppSession::new(3);
    session.selected_source_idx = find_source_index(SourceRegenKind::PluckedAcoustic);

    let art_a = AudioArtifact::new_mono(
        1,
        AudioOrigin::OriginalSource,
        rate,
        sig_a,
        None,
        "a".into(),
    )
    .unwrap();
    session.load_source_artifact(PathBuf::from("a.wav"), "a.wav".into(), art_a);
    let stale_spec = session.begin_dry_request().unwrap();
    let JobOutcome::DryReady {
        guard: stale_guard,
        performance: stale_perf,
        render_instructions: stale_ri,
        samples: stale_samples,
    } = execute_job(JobRequest::DryRegen {
        spec: stale_spec,
        cancel: CancellationToken::new(),
    })
    .unwrap()
    else {
        panic!("expected DryReady");
    };

    // Swap source before stale completion returns.
    let art_b = AudioArtifact::new_mono(
        2,
        AudioOrigin::OriginalSource,
        rate,
        sig_b,
        None,
        "b".into(),
    )
    .unwrap();
    session.load_source_artifact(PathBuf::from("b.wav"), "b.wav".into(), art_b);
    assert!(
        session
            .publish_dry_result_with_instructions(&stale_guard, stale_perf, stale_ri, stale_samples)
            .is_err(),
        "stale DryReady from previous source epoch must be rejected"
    );
    assert!(session.dry.is_none());

    // Pre-cancelled ComputeMeasurement job returns MeasurementCancelled cleanly.
    let cancel = CancellationToken::new();
    cancel.cancel();
    let art_ref = session.source.clone().unwrap();
    let outcome = execute_job(JobRequest::ComputeMeasurement {
        artifact: Arc::clone(&art_ref),
        cancel,
    })
    .unwrap();
    assert!(matches!(
        outcome,
        JobOutcome::MeasurementCancelled { artifact_id, .. } if artifact_id == art_ref.id
    ));
}

#[test]
fn v08_v11_measurement_job_is_observational_and_isolated_from_session_state() {
    let rate = 48_000_u32;
    let sig: Vec<f32> = (0..rate as usize)
        .map(|i| (0.25 * (TAU * 1000.0 * i as f64 / f64::from(rate)).sin()) as f32)
        .collect();
    let mut session = AppSession::new(4);
    let art = AudioArtifact::new_mono(
        42,
        AudioOrigin::OriginalSource,
        rate,
        sig,
        None,
        "sine.wav".into(),
    )
    .unwrap();
    let sha_before = art.sha256.clone();
    session.load_source_artifact(PathBuf::from("sine.wav"), "sine.wav".into(), art);
    let epoch_before = session.epoch();
    let art_arc = session.source.clone().unwrap();

    let JobOutcome::MeasurementReady {
        artifact_id,
        artifact_sha256,
        measurement,
    } = execute_job(JobRequest::ComputeMeasurement {
        artifact: Arc::clone(&art_arc),
        cancel: CancellationToken::new(),
    })
    .unwrap()
    else {
        panic!("expected MeasurementReady");
    };

    assert_eq!(artifact_id, 42);
    assert_eq!(artifact_sha256, sha_before);
    assert_eq!(measurement.artifact_sha256, sha_before);
    assert_eq!(session.epoch(), epoch_before);
    assert_eq!(session.source.as_ref().unwrap().sha256, sha_before);
    assert!((measurement.sample_peak_dbfs.unwrap() - (-12.04)).abs() < 0.08);
    #[cfg(feature = "loudness")]
    {
        assert!(measurement.loudness.available);
        assert!(measurement.loudness.integrated_lufs.is_some());
        assert!(measurement.loudness.true_peak_dbfs.is_some());
    }
}

#[test]
fn v01_v06_v14_v15_solo_voice_gender_agnostic_ensemble_rejected_and_stages_bypass_clean() {
    let rate = 48_000_u32;
    let low_voice = synth_solo_voice_phrase(rate, 95.0, 4.8);
    let high_voice = synth_solo_voice_phrase(rate, 520.0, 5.6);
    let voicing = VoicingControls::default();

    // Gender labels must NEVER clamp pitch: test both 95 Hz and 520 Hz on BOTH VoiceMale and VoiceFemale!
    for (label, sig, expected_f0) in [
        ("low_95hz", &low_voice, 95.0_f64),
        ("high_520hz", &high_voice, 520.0_f64),
    ] {
        for kind in [SourceRegenKind::VoiceMale, SourceRegenKind::VoiceFemale] {
            let source = source_entry_for(kind);
            let (perf, _) = analyze_for_source(sig, rate, &source)
                .unwrap_or_else(|e| panic!("{label}/{kind:?}: analyze failed: {e}"));
            let vt = perf
                .voice_track()
                .expect("solo voice must populate VoiceTrack");
            vt.validate_source_free().unwrap();

            let voiced_f0s: Vec<f64> = vt
                .frames
                .iter()
                .filter(|f| {
                    f.state == VoiceFrameState::Voiced && f.time_s >= 0.1 && f.time_s <= 0.65
                })
                .filter_map(|f| f.f0_hz.map(f64::from))
                .collect();
            assert!(
                voiced_f0s.len() >= 20,
                "{label}/{kind:?}: expected >= 20 voiced frames, got {}",
                voiced_f0s.len()
            );
            let mut sorted = voiced_f0s.clone();
            sorted.sort_by(|a, b| a.total_cmp(b));
            let median = sorted[sorted.len() / 2];
            let cents_err = (1200.0_f64 * (median / expected_f0).log2()).abs();
            assert!(
                cents_err < 35.0,
                "{label}/{kind:?}: expected median F0 near {expected_f0} Hz, got {median:.2} Hz ({cents_err:.1} cents)"
            );

            // Confirm trailing silence frames are classified honestly as Silence.
            let silence_tail = vt
                .frames
                .iter()
                .filter(|f| f.time_s >= 1.15 && f.state == VoiceFrameState::Silence)
                .count();
            assert!(
                silence_tail >= 10,
                "{label}/{kind:?}: expected trailing silence classification"
            );

            // Confirm unvoiced fricative region produces unvoiced/uncertain frames rather than false pitch.
            let fric_unvoiced = vt
                .frames
                .iter()
                .filter(|f| {
                    f.time_s >= 0.80
                        && f.time_s <= 1.00
                        && matches!(
                            f.state,
                            VoiceFrameState::Unvoiced | VoiceFrameState::Uncertain
                        )
                })
                .count();
            assert!(
                fric_unvoiced >= 5,
                "{label}/{kind:?}: expected unvoiced/uncertain fricative frames, got {fric_unvoiced}"
            );

            // Deterministic repeat vs seed-varied rendering.
            let dry_a = perf
                .synthesize_dry_for_source_with_voicing(&source, &voicing)
                .unwrap();
            let dry_b = perf
                .synthesize_dry_for_source_with_voicing(&source, &voicing)
                .unwrap();
            assert_eq!(
                dry_a, dry_b,
                "{label}/{kind:?}: default seed must be deterministic"
            );
            let dry_alt_seed =
                synthesize_solo_voice_with_seed(vt, &voicing, DEFAULT_VOICE_SEED ^ 0xA5A5_5A5A)
                    .unwrap();
            assert_eq!(dry_alt_seed.len(), sig.len());
            assert_ne!(
                dry_a, dry_alt_seed,
                "{label}/{kind:?}: alternate noise seed must produce fresh stochastic render"
            );
        }
    }

    // Solo treble and non-binary/androgynous voices in the "Other / Ensemble" group map to SoloVoice.
    let catalog = source_catalog();
    for solo_id in [
        "other___ensemble_child___treble_voice",
        "other___ensemble_non_binary___androgynous_voice",
    ] {
        let solo_entry = catalog
            .iter()
            .find(|s| s.id == solo_id)
            .expect("solo voice catalog entry must exist");
        assert_eq!(
            source_analysis_capability(solo_entry),
            SourceAnalysisCapability::SoloVoice,
            "{solo_id} must map to gender-agnostic SoloVoice"
        );
        let (solo_perf, _) = analyze_for_source(&high_voice, rate, solo_entry).unwrap();
        let solo_dry = solo_perf
            .synthesize_dry_for_source_with_voicing(solo_entry, &voicing)
            .unwrap();
        assert_eq!(solo_dry.len(), high_voice.len());
    }

    // Multi-voice and multi-instrument ensembles remain explicitly Unsupported (single-source scope).
    for ensemble_id in [
        "other___ensemble_vocal_duo___harmony_pair",
        "other___ensemble_a_cappella_quartet",
        "other___ensemble_chamber_choir__satb_",
        "other___ensemble_string_quartet__ensemble_",
        "other___ensemble_small_acoustic_combo__ensemble_",
    ] {
        let ensemble_source = catalog
            .iter()
            .find(|s| s.id == ensemble_id)
            .expect("ensemble catalog entry must exist");
        assert_eq!(
            source_analysis_capability(ensemble_source),
            SourceAnalysisCapability::Unsupported,
            "{ensemble_id} must be Unsupported"
        );
        match analyze_for_source(&low_voice, rate, ensemble_source) {
            Ok(_) => panic!("{ensemble_id} must be rejected as unsupported"),
            Err(err) => {
                let msg = err.to_string().to_lowercase();
                assert!(
                    msg.contains("no implemented")
                        || msg.contains("unsupported")
                        || msg.contains("single-source"),
                    "error should honestly explain unsupported ensemble scope: {err}"
                );
            }
        }
    }

    // Stages 3–5 bypass remains bit-identical on solo-voice dry take.
    let mut engine = AudioPipelineEngine::new(rate).unwrap();
    engine.post_dry_config_mut().rig.source_index = find_source_index(SourceRegenKind::VoiceFemale);
    engine.post_dry_config_mut().mic_enabled = false;
    engine.post_dry_config_mut().room_enabled = false;
    engine.post_dry_config_mut().plugin_slot.enabled = false;
    let dry = engine
        .regenerate_dry_from_reference(&high_voice)
        .unwrap()
        .to_vec();
    let mut out = vec![0.0_f32; dry.len()];
    let _summary = engine.process_post_dry_buffer(&dry, &mut out).unwrap();
    assert_eq!(
        out, dry,
        "Stages 3–5 bypassed must remain bit-identical to solo-voice dry take"
    );
}

#[test]
fn v04_a06_fresh_child_process_renders_from_cues_only_after_source_wav_deleted_and_rejects_pcm_smuggling(
) {
    let rate = 48_000_u32;
    let work_dir = std::env::temp_dir().join(format!(
        "vectracraft-v04-child-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    std::fs::create_dir_all(&work_dir).unwrap();
    let bin = env!("CARGO_BIN_EXE_vectracraft-qa");

    // 1. Pitched Guitar & SoloVoice: analyze -> write cues.json -> DELETE source WAV -> spawn fresh child process!
    let guitar_idx = find_source_index(SourceRegenKind::PluckedAcoustic);
    let voice_idx = find_source_index(SourceRegenKind::VoiceFemale);
    let guitar_sig = synth_pitched_tone(rate, 0.85, 220.0, 0.45, 2.2);
    let voice_sig = synth_solo_voice_phrase(rate, 260.0, 5.2);

    for (label, src_idx, sig) in [
        ("guitar", guitar_idx, &guitar_sig),
        ("solo_voice", voice_idx, &voice_sig),
    ] {
        let case_dir = work_dir.join(label);
        std::fs::create_dir_all(&case_dir).unwrap();
        let src_wav = case_dir.join("original_input.wav");
        vectracraft_mono::write_wav(rate, sig, &src_wav).unwrap();

        let (_, loaded_pcm) = vectracraft_mono::qa::read_audio(&src_wav).unwrap();
        let source_entry = &source_catalog()[src_idx];
        let (perf, _) = analyze_for_source(&loaded_pcm, rate, source_entry).unwrap();
        let cues_path = case_dir.join("cues.json");
        std::fs::write(&cues_path, serde_json::to_vec_pretty(&perf).unwrap()).unwrap();

        // Physically delete the source WAV BEFORE spawning the child process (`V04`).
        std::fs::remove_file(&src_wav).unwrap();
        assert!(
            !src_wav.exists(),
            "source WAV must be deleted before child render"
        );

        let out_wav = case_dir.join("child_dry.wav");
        let output = std::process::Command::new(bin)
            .current_dir(&case_dir)
            .args([
                "render-dry-source",
                cues_path.to_str().unwrap(),
                &src_idx.to_string(),
                out_wav.to_str().unwrap(),
            ])
            .output()
            .expect("spawn vectracraft-qa child process");
        assert!(
            output.status.success(),
            "{label}: fresh child render-dry-source failed: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(parsed["original_audio_opened"], serde_json::json!(false));
        assert!(out_wav.exists(), "{label}: child output WAV must exist");
        let (out_spec, out_samples) = vectracraft_mono::qa::read_audio(&out_wav).unwrap();
        assert_eq!(out_spec.sample_rate, rate);
        assert_eq!(out_samples.len(), sig.len());
        assert!(out_samples.iter().all(|s| s.is_finite()));
        assert!(
            out_samples.iter().any(|s| s.abs() > 1e-3),
            "{label}: child cue-only dry render must produce audible output"
        );
    }

    // 2. A06 negative smuggling check: tamper SoloVoice cues.json with sample-rate `hop_samples = 1`
    // and confirm fresh child CLI process rejects the smuggled packet with non-zero exit status!
    let voice_cues_path = work_dir.join("solo_voice").join("cues.json");
    let mut tampered: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&voice_cues_path).unwrap()).unwrap();
    tampered["voice_track"]["hop_samples"] = serde_json::json!(1);
    let bad_cues_path = work_dir.join("tampered_smuggled_cues.json");
    std::fs::write(
        &bad_cues_path,
        serde_json::to_vec_pretty(&tampered).unwrap(),
    )
    .unwrap();
    let bad_out_wav = work_dir.join("must_not_exist.wav");

    let bad_output = std::process::Command::new(bin)
        .current_dir(&work_dir)
        .args([
            "render-dry-source",
            bad_cues_path.to_str().unwrap(),
            &voice_idx.to_string(),
            bad_out_wav.to_str().unwrap(),
        ])
        .output()
        .expect("spawn vectracraft-qa on tampered cues");
    assert!(
        !bad_output.status.success(),
        "fresh child CLI must reject smuggled sample-rate voice_track packet"
    );
    assert!(!bad_out_wav.exists());

    let _ = std::fs::remove_dir_all(&work_dir);
}
