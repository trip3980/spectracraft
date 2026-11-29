//! Focused regression tests for SpectraCraft audit recovery findings
//! R04, R06, R07, R08, R16, R17, R18, R20, R21.

use spectracraft_mono::app_jobs::{
    execute_job, CancellationToken, JobOutcome, JobRequest, JobRunner,
};
use spectracraft_mono::app_session::{
    load_validated_wav_artifact, AppSession, AudioArtifact, AudioOrigin, StaleCompletionError,
};
use spectracraft_mono::pipeline::{
    run_post_dry_pipeline, run_post_dry_pipeline_stereo, run_post_dry_pipeline_with_options,
    PostDryPipelineConfig,
};
use spectracraft_mono::region_edit::{apply_dry_region_edit, DryRegionEdit, RegionFixAction};
use spectracraft_mono::reperform::{self, VoicingControls};
use spectracraft_mono::studio_catalog::{
    self, MicAim, MicSlot, Pattern, RoomPreset, StudioRig, Timing,
};
use spectracraft_mono::technical_report::analyze_before_blind;
use spectracraft_mono::visualization::{
    compute_spectrogram_tile, FrequencyScale, SpectrogramTileCache, SpectrogramTileKey,
};
use std::f64::consts::TAU;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "spectracraft-recovery-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_plucked_wav(path: &std::path::Path, rate: u32, freq_hz: f64, secs: f64) -> Vec<f32> {
    let n = (f64::from(rate) * secs).round() as usize;
    let samples: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            let env = (t / 0.012).min(1.0) * (-2.0 * t).exp();
            let s = 0.50 * (TAU * freq_hz * t).sin()
                + 0.24 * (TAU * 2.0 * freq_hz * t).sin()
                + 0.12 * (TAU * 3.0 * freq_hz * t).sin()
                + 0.06 * (TAU * 4.0 * freq_hz * t).sin();
            (env * s) as f32
        })
        .collect();
    spectracraft_mono::write_wav(rate, &samples, path).unwrap();
    samples
}

fn make_edit(action: RegionFixAction, strength: f64) -> DryRegionEdit {
    DryRegionEdit {
        id: "r-test".into(),
        kind: "range".into(),
        start_s: 0.08,
        end_s: 0.35,
        min_hz: None,
        max_hz: None,
        note: String::new(),
        action,
        strength,
        crossfade_ms: 12.0,
    }
}

#[test]
fn r04_preset_loader_rejects_invalid_rig_unknown_source_and_full_session_without_mutating() {
    let dir = temp_dir("r04");
    let mut session = AppSession::new(1);
    let initial_source = session.rig.source_index;
    let initial_preamp = session.preamp_drive;
    let initial_epoch = session.epoch();
    let valid_rig = serde_json::to_string(&session.rig).unwrap();
    let valid_source_id = session.sources[session.rig.source_index].id.clone();

    // 1. Reject SaveKind::FullSession
    let full_session_path = dir.join("full_session.json");
    std::fs::write(
        &full_session_path,
        format!(
            r#"{{
            "schema_version": 2,
            "save_kind": "FullSession",
            "source_id": "{valid_source_id}",
            "voicing": {{ "bright": 0.0, "body": 0.0, "attack": 0.0, "sustain": 0.0, "noise": 0.0 }},
            "mic_enabled": false,
            "room_enabled": false,
            "preamp_drive": 0.0,
            "rig": {valid_rig},
            "plugin_slot": {{ "enabled": false, "plugin_id": "none", "drive": 0.0, "threshold_db": -18.0, "ratio": 2.0, "low_gain_db": 0.0, "high_gain_db": 0.0, "mix": 1.0 }}
        }}"#
        ),
    )
    .unwrap();
    assert!(session.load_preset_file(&full_session_path).is_err());

    // 2. Reject unknown source_id
    let unknown_source_path = dir.join("unknown_source.json");
    std::fs::write(
        &unknown_source_path,
        format!(
            r#"{{
            "schema_version": 2,
            "save_kind": "SettingsPresetOnly",
            "source_id": "nonexistent_alien_instrument_999",
            "voicing": {{ "bright": 0.0, "body": 0.0, "attack": 0.0, "sustain": 0.0, "noise": 0.0 }},
            "mic_enabled": false,
            "room_enabled": false,
            "preamp_drive": 0.25,
            "rig": {valid_rig},
            "plugin_slot": {{ "enabled": false, "plugin_id": "none", "drive": 0.0, "threshold_db": -18.0, "ratio": 2.0, "low_gain_db": 0.0, "high_gain_db": 0.0, "mix": 1.0 }}
        }}"#
        ),
    )
    .unwrap();
    assert!(session.load_preset_file(&unknown_source_path).is_err());

    // 3. Reject invalid StudioRig (> 4 mics)
    let mut bad_rig = session.rig.clone();
    while bad_rig.mics.len() < 5 {
        bad_rig.mics.push(bad_rig.mics[0].clone());
    }
    let bad_rig_json = serde_json::to_string(&bad_rig).unwrap();
    let bad_rig_path = dir.join("bad_rig.json");
    std::fs::write(
        &bad_rig_path,
        format!(
            r#"{{
            "schema_version": 2,
            "save_kind": "SettingsPresetOnly",
            "source_id": "{valid_source_id}",
            "voicing": {{ "bright": 0.0, "body": 0.0, "attack": 0.0, "sustain": 0.0, "noise": 0.0 }},
            "mic_enabled": true,
            "room_enabled": false,
            "preamp_drive": 0.5,
            "rig": {bad_rig_json},
            "plugin_slot": {{ "enabled": false, "plugin_id": "none", "drive": 0.0, "threshold_db": -18.0, "ratio": 2.0, "low_gain_db": 0.0, "high_gain_db": 0.0, "mix": 1.0 }}
        }}"#
        ),
    )
    .unwrap();
    assert!(session.load_preset_file(&bad_rig_path).is_err());

    // Live session state must remain completely untouched after rejected loads.
    assert_eq!(session.rig.source_index, initial_source);
    assert_eq!(session.preamp_drive, initial_preamp);
    assert_eq!(session.epoch(), initial_epoch);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn r06_guards_reject_stale_load_wav_undo_epoch_and_region_edit_config_drift() {
    let dir = temp_dir("r06");
    let wav_a = dir.join("a.wav");
    let wav_b = dir.join("b.wav");
    make_plucked_wav(&wav_a, 48_000, 220.0, 0.5);
    make_plucked_wav(&wav_b, 48_000, 330.0, 0.5);

    let mut session = AppSession::new(1);

    // 1. LoadWav stale race: start A, then start B; A completes after B -> rejected
    let guard_a = session.begin_load_wav_guard(&wav_a);
    let id_a = session.allocate_artifact_id();
    let (art_a, name_a) = load_validated_wav_artifact(&wav_a, id_a).unwrap();

    let guard_b = session.begin_load_wav_guard(&wav_b);
    let id_b = session.allocate_artifact_id();
    let (art_b, name_b) = load_validated_wav_artifact(&wav_b, id_b).unwrap();

    session
        .publish_loaded_wav(&guard_b, wav_b.clone(), name_b, art_b)
        .unwrap();
    let stale_a = session.publish_loaded_wav(&guard_a, wav_a.clone(), name_a, art_a);
    assert!(
        matches!(
            stale_a,
            Err(StaleCompletionError::SupersededRequest { .. })
                | Err(StaleCompletionError::EpochMismatch { .. })
        ),
        "stale LoadWav A after B must be rejected, got {stale_a:?}"
    );

    // 2. Stage 2 region edit guard rejects selection/action drift
    let dry_spec = session.begin_dry_request().unwrap();
    let JobOutcome::DryReady {
        guard,
        performance,
        samples,
    } = execute_job(JobRequest::DryRegen {
        spec: dry_spec,
        cancel: CancellationToken::new(),
    })
    .unwrap()
    else {
        panic!("expected DryReady");
    };
    session
        .publish_dry_result(&guard, performance, samples)
        .unwrap();

    session.selection = Some([0.08, 0.35]);
    session.region_edit_draft = make_edit(RegionFixAction::Smooth, 0.4);
    let spec1 = session.begin_region_edit_request().unwrap();
    let outcome1 = execute_job(JobRequest::RegionEdit {
        spec: spec1,
        cancel: CancellationToken::new(),
    })
    .unwrap();

    // Mutate draft strength and start a second edit -> config_digest & sequence advance
    session.region_edit_draft = make_edit(RegionFixAction::Smooth, 0.8);
    let _spec2 = session.begin_region_edit_request().unwrap();

    if let JobOutcome::RegionEditReady { guard, output } = outcome1 {
        let err = session.publish_region_edit_result(&guard, output);
        assert!(
            err.is_err(),
            "stale Stage 2 region edit must be rejected when superseded"
        );
    } else {
        panic!("expected RegionEditReady");
    }

    // 3. Cancelling a RegionEdit before execution returns cancelled Failed outcome
    let cancel = CancellationToken::new();
    cancel.cancel();
    session.region_edit_draft = make_edit(RegionFixAction::Smooth, 0.5);
    let spec3 = session.begin_region_edit_request().unwrap();
    let cancelled = execute_job(JobRequest::RegionEdit {
        spec: spec3,
        cancel,
    });
    assert!(
        matches!(cancelled, Some(JobOutcome::Failed { ref error, .. }) if error.cancelled),
        "cancelled RegionEdit must fail with cancelled=true"
    );

    // 4. Undo bumps epoch and invalidates in-flight DryRegen
    let pending_dry = session.begin_dry_request().unwrap();
    session.region_edit_draft = make_edit(RegionFixAction::ReduceNoise, 0.5);
    let commit_spec = session.begin_region_edit_request().unwrap();
    let JobOutcome::RegionEditReady {
        guard: g_reg,
        output,
    } = execute_job(JobRequest::RegionEdit {
        spec: commit_spec,
        cancel: CancellationToken::new(),
    })
    .unwrap()
    else {
        panic!("expected RegionEditReady");
    };
    session.publish_region_edit_result(&g_reg, output).unwrap();
    assert!(session.undo());

    let JobOutcome::DryReady {
        guard: stale_dry_guard,
        performance,
        samples,
    } = execute_job(JobRequest::DryRegen {
        spec: pending_dry,
        cancel: CancellationToken::new(),
    })
    .unwrap()
    else {
        panic!("expected DryReady");
    };
    let err = session.publish_dry_result(&stale_dry_guard, performance, samples);
    assert!(
        matches!(err, Err(StaleCompletionError::EpochMismatch { .. })),
        "in-flight dry regen started before Undo must fail with EpochMismatch, got {err:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn r07_smooth_and_reduce_noise_converge_continuously_as_strength_approaches_zero() {
    let dir = temp_dir("r07");
    let wav = dir.join("plucked.wav");
    let raw = make_plucked_wav(&wav, 48_000, 220.0, 0.7);
    let perf = reperform::analyze_guitar(&raw, 48_000).unwrap();
    let sources = studio_catalog::source_catalog();
    let voicing = VoicingControls::default();
    let dry = perf
        .synthesize_dry_for_source_with_voicing(&sources[1], &voicing)
        .unwrap();

    for action in [RegionFixAction::Smooth, RegionFixAction::ReduceNoise] {
        let edit_zero = make_edit(action, 0.0);
        let res_zero =
            apply_dry_region_edit(&dry, &perf, &sources[1], &voicing, &edit_zero).unwrap();
        assert_eq!(
            res_zero.edited_dry, dry,
            "{action:?} at strength=0.0 must be bit-identical to input"
        );

        let edit_tiny = make_edit(action, 0.000002);
        let res_tiny =
            apply_dry_region_edit(&dry, &perf, &sources[1], &voicing, &edit_tiny).unwrap();
        let max_diff = res_tiny
            .edited_dry
            .iter()
            .zip(dry.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            max_diff < 1e-3,
            "{action:?} at strength=0.000002 had discontinuous jump max_diff={max_diff}"
        );
        // Outside selection must remain bit-identical
        let start_idx = (0.08 * 48_000.0) as usize;
        assert_eq!(&res_tiny.edited_dry[..start_idx], &dry[..start_idx]);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn r08_preserve_tail_drains_crossover_and_mic_impulse_cleanly() {
    let sources = studio_catalog::source_catalog();
    let mics = studio_catalog::mic_catalog();
    let surfaces = studio_catalog::surface_catalog();

    let rate = 48_000_u32;
    let mut short_buf = vec![0.0_f32; 4800];
    short_buf[4799] = 0.5;

    let mut padded_buf = vec![0.0_f32; 4800 + rate as usize];
    padded_buf[4799] = 0.5;

    let mut cfg = PostDryPipelineConfig::default();
    cfg.mic_enabled = true;
    cfg.room_enabled = true;
    cfg.rig = StudioRig::default();
    cfg.rig.source_index = 1;
    cfg.rig.room_preset = RoomPreset::Small;

    let tail_out = run_post_dry_pipeline_with_options(
        &short_buf,
        rate,
        &cfg,
        &sources,
        &mics,
        &surfaces,
        Timing::Physical,
        true,
    );
    let ref_out = run_post_dry_pipeline(&padded_buf, rate, &cfg, &sources, &mics, &surfaces);

    assert!(
        tail_out.samples.len() > short_buf.len() + (rate as usize / 10),
        "preserve_tail must extend well beyond dry length for crossover+mic+room drainage, got {} frames",
        tail_out.samples.len()
    );
    let tail_energy: f64 = tail_out.samples[short_buf.len()..]
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum();
    let ref_tail_energy: f64 = ref_out.samples[short_buf.len()..]
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum();
    assert!(
        tail_energy > 1e-6 && tail_energy >= ref_tail_energy * 0.5,
        "preserve_tail energy ({tail_energy:.6}) should capture drainage comparable to padded reference ({ref_tail_energy:.6})"
    );
}

#[test]
fn r16_stereo_mic_itd_is_not_double_applied() {
    let sources = studio_catalog::source_catalog();
    let mics = studio_catalog::mic_catalog();
    let surfaces = studio_catalog::surface_catalog();

    let rate = 48_000_u32;
    let mut impulse = vec![0.0_f32; 4800];
    impulse[400] = 0.8;

    let mut cfg = PostDryPipelineConfig::default();
    cfg.mic_enabled = true;
    cfg.room_enabled = false;
    cfg.rig = StudioRig::default();
    cfg.rig.source_index = 1;
    cfg.rig.room_preset = RoomPreset::Direct;
    cfg.rig.mics = vec![
        MicSlot {
            label: "Near Left".into(),
            catalog_index: 0,
            pattern_override: Some(Pattern::Omni),
            // x = -0.30, y = sqrt(0.40^2 - 0.30^2) = 0.2646 -> dist = 0.40 m, pan = -1.0 (pure L)
            offset_m: [-0.30, 0.2646, 0.0],
            aim: MicAim::default(),
            enabled: true,
        },
        MicSlot {
            label: "Far Right".into(),
            catalog_index: 0,
            pattern_override: Some(Pattern::Omni),
            // x = +0.30, y = sqrt(0.80^2 - 0.30^2) = 0.7416 -> dist = 0.80 m, pan = +1.0 (pure R)
            offset_m: [0.30, 0.7416, 0.0],
            aim: MicAim::default(),
            enabled: true,
        },
    ];

    let peak_idx = |buf: &[f32]| -> usize {
        buf.iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map(|(i, _)| i)
            .unwrap_or(0)
    };

    for preserve_tail in [true, false] {
        let out = run_post_dry_pipeline_stereo(
            &impulse,
            rate,
            &cfg,
            &sources,
            &mics,
            &surfaces,
            preserve_tail,
        );
        let left_peak = peak_idx(&out.audio.left);
        let right_peak = peak_idx(&out.audio.right);
        let delta = right_peak as isize - left_peak as isize;
        // (0.80 - 0.40) m / 343 m/s * 48_000 Hz = ~56 samples (NOT ~112 samples!)
        assert!(
            (46..=66).contains(&delta),
            "preserve_tail={preserve_tail}: expected ~56-sample stereo ITD between 0.4 m and 0.8 m mics (not doubled ~112), got delta={delta} (L={left_peak}, R={right_peak})"
        );
    }
}

#[test]
fn r17_r18_technical_report_short_buffers_no_panic_and_silence_abstains() {
    for len in [1_usize, 8, 63, 64, 65, 127, 128] {
        let buf = vec![0.01_f32; len];
        let res = analyze_before_blind(&buf, 48_000);
        assert!(
            res.is_ok(),
            "analyze_before_blind failed on {len} frames: {res:?}"
        );
    }

    let silence = vec![0.0_f32; 48_000];
    let rep = analyze_before_blind(&silence, 48_000).unwrap();
    assert!(
        rep.signatures.spatial.estimated_mic_distance_ft.is_none(),
        "1 s silence must abstain from mic distance guess, got {:?}",
        rep.signatures.spatial.estimated_mic_distance_ft
    );
    assert!(
        !rep.signatures.room.inferred_room_type.to_lowercase().contains("small")
            && !rep.signatures.room.inferred_room_type.to_lowercase().contains("large"),
        "1 s silence must not fabricate a room size, got {:?}",
        rep.signatures.room.inferred_room_type
    );
    assert!(
        !rep.mic_room_signature.to_lowercase().contains("vintage"),
        "1 s silence must not fabricate a vintage signal chain, got {:?}",
        rep.mic_room_signature
    );
}

#[test]
fn r20_r21_tile_cache_accounting_cancelled_outcome_and_bypassed_digest_stability() {
    // R20a: insert_computed increments fft_compute_count
    let mut cache = SpectrogramTileCache::new(8, 16 * 1024 * 1024);
    let samples = vec![0.1_f32; 8192];
    let key = SpectrogramTileKey {
        artifact_id: 1,
        sample_rate: 48_000,
        channel: 0,
        frame_start: 0,
        frame_end: 8192,
        fft_size: 512,
        width: 64,
        height: 32,
        max_hz_milli: 12_000_000,
        scale: FrequencyScale::Log,
    };
    let tile = Arc::new(compute_spectrogram_tile(&samples, key));
    assert_eq!(cache.fft_compute_count(), 0);
    cache.insert_computed(tile);
    assert_eq!(cache.fft_compute_count(), 1);

    // R20b: cancelled spectrogram tile job emits SpectrogramTileCancelled so caller clears in-flight state
    let artifact = Arc::new(
        AudioArtifact::new_mono(
            1,
            AudioOrigin::Stage1Dry,
            48_000,
            samples,
            None,
            "test-cfg".into(),
        )
        .unwrap(),
    );
    let runner = JobRunner::new(1, 8, None);
    let cancel = CancellationToken::new();
    cancel.cancel();
    runner
        .submit(JobRequest::SpectrogramTile {
            artifact,
            key,
            cancel,
        })
        .unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    let mut saw_cancelled = false;
    while std::time::Instant::now() < deadline {
        for out in runner.drain_outcomes() {
            if matches!(out, JobOutcome::SpectrogramTileCancelled { key: k } if k == key) {
                saw_cancelled = true;
            }
        }
        if saw_cancelled {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        saw_cancelled,
        "cancelled SpectrogramTile must emit SpectrogramTileCancelled outcome"
    );

    // R21: Changing bypassed preamp_drive does not alter post_dry_config_digest
    let mut session = AppSession::new(1);
    session.mic_enabled = false;
    session.room_enabled = false;
    session.preamp_drive = 0.0;
    let d1 = session.post_dry_config_digest();
    session.preamp_drive = 0.75;
    let d2 = session.post_dry_config_digest();
    assert_eq!(
        d1, d2,
        "mutating bypassed Stage 3 preamp_drive must not change post_dry_config_digest"
    );
    session.mic_enabled = true;
    let d3 = session.post_dry_config_digest();
    assert_ne!(
        d2, d3,
        "enabling Stage 3 mic must change post_dry_config_digest"
    );
}
