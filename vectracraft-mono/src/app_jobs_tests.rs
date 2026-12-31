// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Out-of-line worker job-execution and queue-eviction unit tests for `app_jobs`.

use super::*;
use crate::app_session::{AppSession, AudioOrigin};
use std::f64::consts::TAU;

#[test]
fn f02_dry_regen_job_uses_source_aware_analyzer_for_low_bass() {
    let rate = 48_000_u32;
    let mut bass_sig = vec![0.0_f32; rate as usize * 2];
    for (onset, offset, hz) in [(0.15_f64, 0.90_f64, 41.20_f64), (1.00, 1.75, 55.00)] {
        let start = (onset * f64::from(rate)) as usize;
        let end = (offset * f64::from(rate)) as usize;
        for (k, sample) in bass_sig[start..end].iter_mut().enumerate() {
            let lt = k as f64 / f64::from(rate);
            let env = (lt / 0.012).min(1.0) * (-lt / 0.55).exp();
            *sample +=
                (0.35 * env * ((TAU * hz * lt).sin() + 0.35 * (TAU * 2.0 * hz * lt).sin())) as f32;
        }
    }
    let mut session = AppSession::new(1);
    let bass_idx = session
        .sources
        .iter()
        .position(|s| s.id == "strings___plucked_&_fretted_bass_guitar__4_string_")
        .expect("bass guitar in catalog");
    let id = session.allocate_artifact_id();
    let art = AudioArtifact::new_mono(
        id,
        AudioOrigin::OriginalSource,
        rate,
        bass_sig.clone(),
        None,
        "bass-ref".into(),
    )
    .unwrap();
    session.load_source_artifact(PathBuf::from("bass.wav"), "bass.wav".into(), art);
    session.set_source_index(bass_idx);
    let spec = session.begin_dry_request().expect("begin_dry_request");
    let outcome = execute_job(JobRequest::DryRegen {
        spec,
        cancel: CancellationToken::new(),
    })
    .expect("DryRegen outcome");
    match outcome {
        JobOutcome::DryReady {
            performance,
            samples,
            ..
        } => {
            assert_eq!(performance.notes().len(), 2);
            assert_eq!(samples.len(), bass_sig.len());
            let rms = (samples
                .iter()
                .map(|&v| f64::from(v) * f64::from(v))
                .sum::<f64>()
                / samples.len() as f64)
                .sqrt();
            assert!(
                rms > 0.02,
                "expected nonzero bass synthesis, got rms={rms:.5}"
            );
        }
        _ => panic!("expected DryReady for low-bass DryRegen job"),
    }
}

#[test]
fn post_dry_job_preserves_dry_bypass_and_executes_hdr_solidifier_when_enabled() {
    let rate = 16_000_u32;
    let samples: Vec<f32> = (0..6_400)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            let env = (t / 0.010).min(1.0) * (-2.6 * t).exp();
            (0.38 * env * ((TAU * 220.0 * t).sin() + 0.35 * (TAU * 440.0 * t).sin())) as f32
        })
        .collect();

    let mut session = AppSession::new(7);
    let src_id = session.allocate_artifact_id();
    let src_art = AudioArtifact::new_mono(
        src_id,
        AudioOrigin::OriginalSource,
        rate,
        samples.clone(),
        None,
        "src".into(),
    )
    .unwrap();
    session.load_source_artifact(PathBuf::from("gtr.wav"), "gtr.wav".into(), src_art);
    let perf = reperform::analyze_guitar(&samples, rate).unwrap();
    let dry = perf
        .synthesize_dry_for_source_with_voicing(session.current_source_entry(), &session.voicing)
        .unwrap();
    let dry_spec = session.begin_dry_request().unwrap();
    let dry_art = session
        .publish_dry_result(&dry_spec.guard, perf, dry)
        .unwrap();

    // 1. Default post-dry (hdr_solid_enabled == false) remains 100% bit-identical to dry.
    let bypass_spec = session.begin_post_dry_request().unwrap();
    assert!(bypass_spec.hdr_solid.is_none());
    let bypass_outcome = execute_job(JobRequest::PostDry {
        spec: bypass_spec,
        cancel: CancellationToken::new(),
    })
    .unwrap();
    match bypass_outcome {
        JobOutcome::PostDryReady { guard, output } => {
            assert!(output.summary.bit_identical_to_dry);
            assert!(output.hdr_telemetry.is_none());
            let cap = session.publish_post_dry_result(&guard, output).unwrap();
            assert_eq!(cap.sha256, dry_art.sha256);
        }
        _ => panic!("expected PostDryReady"),
    }

    // 2. Enabling Laws 25-28 HDR Solidifier runs pure-mono solidification & publishes telemetry.
    session.step_book_prior(1);
    session.hdr_solid_controls.max_waves_per_slice = 24;
    session.set_hdr_solid_enabled(true);
    assert!(session.capture_stale);
    let hdr_spec = session.begin_post_dry_request().unwrap();
    assert!(hdr_spec.hdr_solid.is_some());
    let hdr_outcome = execute_job(JobRequest::PostDry {
        spec: hdr_spec,
        cancel: CancellationToken::new(),
    })
    .unwrap();
    match hdr_outcome {
        JobOutcome::PostDryReady { guard, output } => {
            let telem = output.hdr_telemetry.expect("expected HdrSolidTelemetry");
            assert!(telem.max_passive_energy_delta <= 1.0e-12);
            let cap = session.publish_post_dry_result(&guard, output).unwrap();
            assert!(!session.capture_stale);
            assert!(session.last_hdr_solid_telemetry.is_some());
            assert_eq!(cap.frames, dry_art.frames);
        }
        _ => panic!("expected PostDryReady for HDR solidifier"),
    }
}

#[test]
fn prewarm_vector_stems_job_produces_ready_stems_and_honors_cancellation() {
    let rate = 16_000_u32;
    let samples: Vec<f32> = (0..3_200)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            (0.25 * (TAU * 220.0 * t).sin()) as f32
        })
        .collect();
    let art = Arc::new(
        AudioArtifact::new_mono(
            42,
            AudioOrigin::Stage1Dry,
            rate,
            samples.clone(),
            None,
            "dry-cfg".into(),
        )
        .unwrap(),
    );
    let controls = crate::book_priors::HdrSolidGradingControls {
        max_waves_per_slice: 16,
        ..Default::default()
    };
    let outcome = execute_job(JobRequest::PrewarmVectorStems {
        basis_artifact: art.clone(),
        prior_id: crate::book_priors::CATALOG_204[0].id.to_owned(),
        controls,
        cancel: CancellationToken::new(),
    })
    .expect("PrewarmVectorStems outcome");
    match outcome {
        JobOutcome::VectorStemsReady {
            basis_artifact_id,
            basis_sha256,
            stems,
        } => {
            assert_eq!(basis_artifact_id, 42);
            assert_eq!(basis_sha256, art.sha256);
            assert_eq!(stems.dry_core_strings_mono.len(), samples.len());
        }
        _ => panic!("expected VectorStemsReady"),
    }

    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let cancelled_out = execute_job(JobRequest::PrewarmVectorStems {
        basis_artifact: art,
        prior_id: crate::book_priors::CATALOG_204[0].id.to_owned(),
        controls,
        cancel: cancelled,
    });
    assert!(matches!(
        cancelled_out,
        Some(JobOutcome::VectorStemsCancelled {
            basis_artifact_id: 42
        })
    ));
}

#[test]
fn cancel_all_pending_cancels_in_flight_worker_and_evicts_measurements_and_sanitizes_inf_hz() {
    // 1. Non-finite / +Inf OverviewVisual max_hz is sanitized before FFT binning & outcome publication.
    let art = Arc::new(
        AudioArtifact::new_mono(
            77,
            AudioOrigin::OriginalSource,
            48_000,
            vec![0.12_f32; 2_400],
            None,
            "src-77".into(),
        )
        .unwrap(),
    );
    assert_eq!(overview_max_hz_milli(f32::NAN), 0);
    assert_eq!(overview_max_hz_milli(f32::INFINITY), 0);
    assert_eq!(overview_max_hz_milli(-50.0), 0);
    assert_eq!(overview_max_hz_milli(f32::MAX), 1_000_000_000);
    for bad_hz in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -100.0, 0.0] {
        let out = execute_job(JobRequest::OverviewVisual {
            artifact: art.clone(),
            max_hz: bad_hz,
            cancel: CancellationToken::new(),
        })
        .expect("OverviewVisual outcome");
        match out {
            JobOutcome::OverviewVisualReady { max_hz, visual, .. } => {
                assert!(max_hz.is_finite() && (150.0..=192_000.0).contains(&max_hz));
                assert!(visual.spectrum.max_hz.is_finite());
                assert!(visual.spectrum.dbfs.iter().all(|v| v.is_finite()));
            }
            _ => panic!("expected OverviewVisualReady"),
        }
    }

    // 2. Active in-flight DryRegen worker popped from pending queue MUST still be cancelled by
    //    cancel_all_pending(), and full-queue ComputeMeasurement eviction MUST emit MeasurementCancelled.
    let rate = 48_000_u32;
    let long_sig: Vec<f32> = (0..(rate as usize * 6))
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            (0.30 * (TAU * 220.0 * t).sin() + 0.12 * (TAU * 440.0 * t).sin()) as f32
        })
        .collect();
    let mut session = AppSession::new(9);
    let src_id = session.allocate_artifact_id();
    let src_art = AudioArtifact::new_mono(
        src_id,
        AudioOrigin::OriginalSource,
        rate,
        long_sig,
        None,
        "long-src".into(),
    )
    .unwrap();
    session.load_source_artifact(PathBuf::from("long.wav"), "long.wav".into(), src_art);
    let dry_spec = session.begin_dry_request().unwrap();

    let runner = JobRunner::new(1, 2, None);
    let in_flight_tok = CancellationToken::new();
    runner
        .submit(JobRequest::DryRegen {
            spec: dry_spec,
            cancel: in_flight_tok.clone(),
        })
        .unwrap();

    // Wait until the worker thread pops DryRegen from pending and begins executing DryRegen.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while runner.in_flight_count() == 0 && std::time::Instant::now() < deadline {
        std::thread::yield_now();
    }

    // While worker 0 is busy, fill max_pending (2) with ComputeMeasurement jobs and then
    // submit a non-coalescable LoadWav job to verify ComputeMeasurement eviction emits
    // terminal MeasurementCancelled instead of failing with queue-full.
    runner
        .submit(JobRequest::ComputeMeasurement {
            artifact: art.clone(),
            cancel: CancellationToken::new(),
        })
        .unwrap();
    runner
        .submit(JobRequest::ComputeMeasurement {
            artifact: art.clone(),
            cancel: CancellationToken::new(),
        })
        .unwrap();
    runner
        .submit(JobRequest::LoadWav {
            guard: None,
            path: PathBuf::from("/nonexistent-eviction-probe.wav"),
            artifact_id: 999,
            cancel: CancellationToken::new(),
        })
        .unwrap();

    // Now cancel all pending AND in-flight work: in_flight_tok MUST be signalled if worker 0
    // was still executing DryRegen when cancel_all_pending acquired the queue lock.
    let active_before_cancel = runner.in_flight_count() > 0;
    runner.cancel_all_pending();
    let was_cancelled = in_flight_tok.is_cancelled();

    let mut saw_measurement_cancelled = false;
    let mut saw_dry_completed_before_cancel = false;
    let drain_deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < drain_deadline {
        for item in runner.drain_outcomes() {
            match item {
                JobOutcome::MeasurementCancelled {
                    artifact_id: 77, ..
                } => {
                    saw_measurement_cancelled = true;
                }
                JobOutcome::DryReady { .. } => {
                    saw_dry_completed_before_cancel = true;
                }
                _ => {}
            }
        }
        if saw_measurement_cancelled && runner.in_flight_count() == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        was_cancelled || (!active_before_cancel && saw_dry_completed_before_cancel),
        "cancel_all_pending must signal active in-flight worker CancellationToken unless DryRegen already finished"
    );
    assert!(
        saw_measurement_cancelled,
        "evicted/cancelled ComputeMeasurement must emit MeasurementCancelled"
    );
}

#[test]
fn cancel_all_pending_emits_tile_cancelled_outcomes() {
    use crate::app_session::AudioOrigin;
    use crate::visualization::FrequencyScale;

    let woke = Arc::new(AtomicUsize::new(0));
    let woke_cb = woke.clone();
    let runner = JobRunner::new(
        1,
        8,
        Some(Arc::new(move || {
            woke_cb.fetch_add(1, Ordering::SeqCst);
        })),
    );
    let art = Arc::new(
        AudioArtifact::new_mono(
            1,
            AudioOrigin::OriginalSource,
            48_000,
            vec![0.0_f32; 4800],
            None,
            "cfg".into(),
        )
        .unwrap(),
    );
    let key = SpectrogramTileKey {
        artifact_id: 1,
        sample_rate: 48_000,
        channel: 0,
        frame_start: 0,
        frame_end: 4800,
        fft_size: 1024,
        width: 64,
        height: 32,
        max_hz_milli: 8_000_000,
        scale: FrequencyScale::Linear,
        floor_db_deci: -900,
        color_map: visualization::SpectrogramColorMap::SpectraDark,
        resolution: visualization::SpectrogramResolution::Balanced,
    };
    let tok = CancellationToken::new();
    tok.cancel();
    runner
        .submit(JobRequest::SpectrogramTile {
            artifact: art,
            key,
            cancel: tok,
        })
        .unwrap();
    runner.cancel_all_pending();
    let mut outcomes = runner.drain_outcomes();
    if outcomes.is_empty() {
        if let Some(item) = runner.recv_timeout(std::time::Duration::from_secs(2)) {
            outcomes.push(item);
        }
    }
    assert!(
        outcomes
            .iter()
            .any(|o| matches!(o, JobOutcome::SpectrogramTileCancelled { key: k } if *k == key)),
        "cancelled SpectrogramTile must emit SpectrogramTileCancelled"
    );
    assert!(woke.load(Ordering::SeqCst) >= 1);
}

#[test]
fn overview_visual_per_artifact_coalescing_and_terminal_cancellation_outcomes() {
    use crate::app_session::AudioOrigin;

    let runner = JobRunner::new(1, 4, None);
    let art_a = Arc::new(
        AudioArtifact::new_mono(
            10,
            AudioOrigin::OriginalSource,
            48_000,
            vec![0.1_f32; 4800],
            None,
            "cfg-a".into(),
        )
        .unwrap(),
    );
    let art_b = Arc::new(
        AudioArtifact::new_mono(
            20,
            AudioOrigin::Stage1Dry,
            48_000,
            vec![0.2_f32; 4800],
            None,
            "cfg-b".into(),
        )
        .unwrap(),
    );
    let req_zoom1 = JobRequest::OverviewVisual {
        artifact: art_a.clone(),
        max_hz: 6_000.0,
        cancel: CancellationToken::new(),
    };
    let req_zoom2 = JobRequest::OverviewVisual {
        artifact: art_a.clone(),
        max_hz: 0.0,
        cancel: CancellationToken::new(),
    };
    assert_eq!(req_zoom1.coalesce_lane(), req_zoom2.coalesce_lane());

    let tok_a = CancellationToken::new();
    let tok_b = CancellationToken::new();
    runner
        .submit(JobRequest::OverviewVisual {
            artifact: art_a.clone(),
            max_hz: 8000.0,
            cancel: tok_a.clone(),
        })
        .unwrap();
    runner
        .submit(JobRequest::OverviewVisual {
            artifact: art_b.clone(),
            max_hz: 8000.0,
            cancel: tok_b.clone(),
        })
        .unwrap();
    assert!(
        !tok_a.is_cancelled(),
        "submitting artifact B must not cancel artifact A"
    );

    let mut ready_ids = std::collections::HashSet::new();
    for _ in 0..2 {
        let item = runner
            .recv_timeout(std::time::Duration::from_secs(3))
            .expect("expected terminal outcome for overview visual");
        match item {
            JobOutcome::OverviewVisualReady { artifact_id, .. } => {
                ready_ids.insert(artifact_id);
            }
            other => panic!("unexpected outcome: {:?}", std::mem::discriminant(&other)),
        }
    }
    assert!(ready_ids.contains(&10));
    assert!(ready_ids.contains(&20));

    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let outcome = execute_job(JobRequest::OverviewVisual {
        artifact: art_a,
        max_hz: 8000.0,
        cancel: cancelled,
    });
    assert!(matches!(
        outcome,
        Some(JobOutcome::OverviewVisualCancelled { artifact_id: 10 })
    ));
}

#[test]
fn coalesced_candidate_preview_emits_cancelled_failed_outcome_with_accurate_stage() {
    let sources = AppSession::new(1).sources;
    let make_spec = |seq: u64| DryJobSpec {
        guard: CompletionGuard {
            session_id: 1,
            epoch: 1,
            request_seq: seq,
            expected_parent_id: Some(1),
            config_digest: format!("cfg-{seq}"),
        },
        source_samples: Arc::from(vec![0.1_f32; 48_000]),
        sample_rate: 48_000,
        excerpt_span: [0, 48_000],
        source_entry: sources[0].clone(),
        voicing: crate::reperform::VoicingControls::default(),
        existing_evidence: None,
        render_instructions: None,
    };

    let queued_outcome = cancelled_outcome_for_queued(JobRequest::CandidateDryPreview {
        spec: make_spec(7),
        cancel: CancellationToken::new(),
    });
    assert!(matches!(
        queued_outcome,
        Some(JobOutcome::Failed {
            guard: Some(ref g),
            error: JobError {
                stage: "candidate_preview",
                cancelled: true,
                ..
            },
        }) if g.request_seq == 7
    ));

    let runner = JobRunner::new(1, 8, None);
    let c0 = CancellationToken::new();
    let c1 = CancellationToken::new();
    let c2 = CancellationToken::new();
    runner
        .submit(JobRequest::CandidateDryPreview {
            spec: make_spec(10),
            cancel: c0,
        })
        .unwrap();
    runner
        .submit(JobRequest::CandidateDryPreview {
            spec: make_spec(11),
            cancel: c1.clone(),
        })
        .unwrap();
    runner
        .submit(JobRequest::CandidateDryPreview {
            spec: make_spec(12),
            cancel: c2.clone(),
        })
        .unwrap();
    assert!(c1.is_cancelled());
    c2.cancel();
    runner.cancel_all_pending();

    let mut saw_cancelled_preview = false;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        for item in runner.drain_outcomes() {
            if let JobOutcome::Failed {
                guard: Some(g),
                error,
            } = item
            {
                if g.request_seq == 11 && error.stage == "candidate_preview" && error.cancelled {
                    saw_cancelled_preview = true;
                }
            }
        }
        if saw_cancelled_preview && runner.in_flight_count() == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        saw_cancelled_preview,
        "superseded CandidateDryPreview must emit Failed {{ stage: \"candidate_preview\", cancelled: true }}"
    );
}
