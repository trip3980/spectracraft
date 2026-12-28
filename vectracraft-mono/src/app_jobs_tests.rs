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
