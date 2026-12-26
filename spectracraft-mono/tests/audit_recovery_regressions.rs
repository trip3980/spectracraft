// SPDX-License-Identifier: LicenseRef-MITNC-1.0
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
        pass_step: 1,
        target_partial_index: None,
    }
}

#[test]
fn r04_preset_loader_rejects_invalid_rig_unknown_source_and_full_session_without_mutating() {
    let dir = temp_dir("r04");
    let mut session = AppSession::new(1);
    let initial_source = session.rig.source_index;
    let initial_preamp = session.preamp_drive;
    let initial_epoch = session.epoch();

    // Serialize a genuine valid SessionPresetFile via save_preset_atomic, then mutate one field
    // at a time so every rejection exercises semantic validation instead of serde key errors (M08).
    let baseline_preset = dir.join("valid_baseline.json");
    session.save_preset_atomic(&baseline_preset).unwrap();
    let baseline_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&baseline_preset).unwrap()).unwrap();
    assert!(baseline_json.get("version").is_some());
    assert!(baseline_json.get("kind").is_some());
    assert!(baseline_json.get("selected_source_id").is_some());

    // 1. Reject full_session kind
    let mut full_session_val = baseline_json.clone();
    full_session_val["kind"] = serde_json::json!("full_session");
    let full_session_path = dir.join("full_session.json");
    std::fs::write(
        &full_session_path,
        serde_json::to_string_pretty(&full_session_val).unwrap(),
    )
    .unwrap();
    let err1 = session
        .load_preset_file(&full_session_path)
        .expect_err("full_session preset must be rejected");
    assert!(
        err1.to_string().to_lowercase().contains("preset")
            || err1.to_string().to_lowercase().contains("settings"),
        "expected semantic save-kind rejection, got: {err1}"
    );

    // 2. Reject unknown selected_source_id
    let mut unknown_src_val = baseline_json.clone();
    unknown_src_val["selected_source_id"] = serde_json::json!("nonexistent_alien_instrument_999");
    let unknown_source_path = dir.join("unknown_source.json");
    std::fs::write(
        &unknown_source_path,
        serde_json::to_string_pretty(&unknown_src_val).unwrap(),
    )
    .unwrap();
    let err2 = session
        .load_preset_file(&unknown_source_path)
        .expect_err("unknown selected_source_id must be rejected");
    assert!(
        err2.to_string()
            .contains("nonexistent_alien_instrument_999")
            || err2.to_string().to_lowercase().contains("unknown source"),
        "expected semantic unknown-source rejection, got: {err2}"
    );

    // 3. Reject invalid StudioRig (> 4 mics)
    let mut bad_rig = session.rig.clone();
    while bad_rig.mics.len() < 5 {
        bad_rig.mics.push(bad_rig.mics[0].clone());
    }
    let mut bad_rig_val = baseline_json.clone();
    bad_rig_val["rig"] = serde_json::to_value(&bad_rig).unwrap();
    let bad_rig_path = dir.join("bad_rig.json");
    std::fs::write(
        &bad_rig_path,
        serde_json::to_string_pretty(&bad_rig_val).unwrap(),
    )
    .unwrap();
    let err3 = session
        .load_preset_file(&bad_rig_path)
        .expect_err("rig with > 4 mics must be rejected");
    assert!(
        err3.to_string().to_lowercase().contains("mic")
            || err3.to_string().to_lowercase().contains("rig"),
        "expected semantic rig validation error, got: {err3}"
    );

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
        ..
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
        ..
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

    let cfg = PostDryPipelineConfig {
        mic_enabled: true,
        room_enabled: true,
        rig: StudioRig {
            source_index: 1,
            room_preset: RoomPreset::Small,
            ..StudioRig::default()
        },
        ..Default::default()
    };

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

    let mut cfg = PostDryPipelineConfig {
        mic_enabled: true,
        room_enabled: false,
        rig: StudioRig {
            source_index: 1,
            room_preset: RoomPreset::Direct,
            ..StudioRig::default()
        },
        ..Default::default()
    };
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
        !rep.signatures
            .room
            .inferred_room_type
            .to_lowercase()
            .contains("small")
            && !rep
                .signatures
                .room
                .inferred_room_type
                .to_lowercase()
                .contains("large"),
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
        floor_db_deci: -900,
        color_map: spectracraft_mono::visualization::SpectrogramColorMap::SpectraDark,
        resolution: spectracraft_mono::visualization::SpectrogramResolution::Balanced,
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
    let mut runner = JobRunner::new(1, 8, None);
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
    runner.shutdown();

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

#[test]
fn h02_original_overwrite_protection_covers_aliases_links_and_daw_bundle() {
    let dir = temp_dir("h02");
    let orig_wav = dir.join("original.wav");
    make_plucked_wav(&orig_wav, 48_000, 220.0, 0.5);
    let orig_bytes_before = std::fs::read(&orig_wav).unwrap();

    let mut session = AppSession::new(1);
    let guard = session.begin_load_wav_guard(&orig_wav);
    let (loaded, loaded_name) = load_validated_wav_artifact(&orig_wav, 1).unwrap();
    session
        .publish_loaded_wav(&guard, orig_wav.clone(), loaded_name, loaded)
        .unwrap();

    let spec = session.begin_dry_request().unwrap();
    let perf = reperform::analyze_guitar(
        &spec.source_samples[spec.excerpt_span[0]..spec.excerpt_span[1]],
        spec.sample_rate,
    )
    .unwrap();
    let dry = perf
        .synthesize_dry_for_source_with_voicing(&spec.source_entry, &spec.voicing)
        .unwrap();
    let dry_art = session.publish_dry_result(&spec.guard, perf, dry).unwrap();

    // 1. Direct overwrite rejected
    assert!(session
        .export_artifact_atomic(spectracraft_mono::app_session::ExportTarget::Dry, &orig_wav)
        .is_err());

    // 2. Relative alias rejected
    let rel_alias = dir.join("sub").join("..").join("original.wav");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    assert!(session
        .export_artifact_atomic(
            spectracraft_mono::app_session::ExportTarget::Dry,
            &rel_alias
        )
        .is_err());

    // 3. Symlink & hard link aliases rejected on Unix
    #[cfg(unix)]
    {
        let sym = dir.join("orig_symlink.wav");
        std::os::unix::fs::symlink(&orig_wav, &sym).unwrap();
        assert!(session
            .export_artifact_atomic(spectracraft_mono::app_session::ExportTarget::Dry, &sym)
            .is_err());
        assert!(session.save_preset_atomic(&sym).is_err());

        let hard = dir.join("orig_hardlink.wav");
        std::fs::hard_link(&orig_wav, &hard).unwrap();
        assert!(session
            .export_artifact_atomic(spectracraft_mono::app_session::ExportTarget::Dry, &hard)
            .is_err());
    }

    // 4. DAW bundle export cannot overwrite original when stem filename collides
    let daw_collision_dir = temp_dir("h02_daw");
    let stems_dir = daw_collision_dir.join("stems");
    std::fs::create_dir_all(&stems_dir).unwrap();
    let collided_orig = stems_dir.join("dry.wav");
    std::fs::copy(&orig_wav, &collided_orig).unwrap();
    let cfg = session.exported_engine_state_snapshot(false).unwrap();
    let stems = [spectracraft_mono::daw_bridge::StemTrack {
        name: "Dry",
        slug: "dry",
        samples: &dry_art.samples,
    }];
    let req = spectracraft_mono::daw_bridge::InterchangeExportRequest {
        session_title: "Collision Test",
        sample_rate: 48_000,
        bit_depth: spectracraft_mono::daw_bridge::ExportBitDepth::Int24Tpdf,
        target: spectracraft_mono::daw_bridge::EditorTarget::GenericDaw,
        stems: &stems,
        markers: &[],
        engine_state: Some(&cfg),
        source_signature_note: None,
    };
    let daw_res = spectracraft_mono::daw_bridge::export_for_editor_protected(
        &daw_collision_dir,
        &req,
        Some(&collided_orig),
    );
    assert!(
        daw_res.is_err(),
        "DAW bundle export must fail if any target file collides with protected original"
    );
    assert_eq!(std::fs::read(&orig_wav).unwrap(), orig_bytes_before);
    assert_eq!(std::fs::read(&collided_orig).unwrap(), orig_bytes_before);

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&daw_collision_dir);
}

#[test]
fn h03_h04_stale_load_after_undo_rejected_and_stage2_config_drift_detected() {
    let dir = temp_dir("h03_h04");
    let wav = dir.join("src.wav");
    make_plucked_wav(&wav, 48_000, 220.0, 0.5);

    let mut session = AppSession::new(1);
    let (loaded1, name1) = load_validated_wav_artifact(&wav, 1).unwrap();
    let (loaded2, name2) = load_validated_wav_artifact(&wav, 2).unwrap();

    // H03: start a LoadWav, then load-preset mutates epoch; stale LoadWav must be rejected.
    let stale_guard = session.begin_load_wav_guard(&wav);
    let preset_path = dir.join("preset.json");
    session.save_preset_atomic(&preset_path).unwrap();
    session.load_preset_file(&preset_path).unwrap();
    assert!(
        session
            .publish_loaded_wav(&stale_guard, wav.clone(), name1, loaded1)
            .is_err(),
        "LoadWav started before preset load must be rejected"
    );

    // Load cleanly and publish Stage 1 dry + Stage 2 surgical edit.
    let fresh_guard = session.begin_load_wav_guard(&wav);
    session
        .publish_loaded_wav(&fresh_guard, wav.clone(), name2, loaded2)
        .unwrap();
    let s1 = session.begin_dry_request().unwrap();
    let perf = reperform::analyze_guitar(
        &s1.source_samples[s1.excerpt_span[0]..s1.excerpt_span[1]],
        s1.sample_rate,
    )
    .unwrap();
    let dry = perf
        .synthesize_dry_for_source_with_voicing(&s1.source_entry, &s1.voicing)
        .unwrap();
    session.publish_dry_result(&s1.guard, perf, dry).unwrap();

    session.set_selection(Some([0.10, 0.35]));
    let mut draft = make_edit(RegionFixAction::Smooth, 0.5);
    draft.start_s = 0.10;
    draft.end_s = 0.35;
    session.set_region_edit_draft(draft);
    let s2 = session.begin_region_edit_request().unwrap();
    let edit_out = apply_dry_region_edit(
        &s2.dry_samples,
        &*s2.performance,
        &s2.source_entry,
        &s2.voicing,
        &s2.edit,
    )
    .unwrap();
    session
        .publish_region_edit_result(&s2.guard, edit_out)
        .unwrap();
    assert!(session.dry_matches_current_config());

    // H04: Mutate voicing after Stage 2 edit -> dry_matches_current_config must turn false,
    // while exported_engine_state_snapshot preserves the actual producing voicing.
    let producing_voicing = session.voicing.clone();
    session.voicing.character_target = spectracraft_mono::reperform::CharacterTarget::Digital;
    assert!(
        !session.dry_matches_current_config(),
        "Mutating Stage 1 voicing after Stage 2 edit must mark dry stale"
    );
    let snap = session.exported_engine_state_snapshot(false).unwrap();
    assert_eq!(
        snap.voicing, producing_voicing,
        "exported_engine_state_snapshot must emit producing voicing, not unsynthesized UI draft"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn h08_m01_m02_common_span_report_smooth_delta_and_gentle_eq_tail() {
    let rate = 48_000u32;

    // H08: 2s before with severe clipping ONLY in [1.2s..1.8s] vs 1s clean after.
    // Common span [0..1s] has zero clipping in both, so comparison must NOT falsely claim clipping cleared.
    let mut before = vec![0.0_f32; rate as usize * 2];
    for (i, s) in before.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        let base = 0.25 * (TAU * 220.0 * t).sin();
        *s = if (1.2..=1.8).contains(&t) {
            (base * 8.0).clamp(-1.0, 1.0) as f32
        } else {
            base as f32
        };
    }
    let after = before[..rate as usize].to_vec();
    let report = spectracraft_mono::technical_report::build_technical_report(
        &before,
        &after,
        rate,
        "Span Alignment Test",
        "Test",
    )
    .unwrap();
    assert_eq!(
        report.comparison.common_span_samples,
        Some(rate as usize),
        "common_span_samples must record aligned comparison span"
    );
    assert!(report.comparison.span_mismatch_note.is_some());
    assert!(
        !report
            .comparison
            .deltas
            .iter()
            .any(|d| d.summary.to_lowercase().contains("clipping cleared")),
        "unrendered tail clipping must not produce a false 'Clipping cleared' delta"
    );

    // M01: Smooth action preserves mode_weights attenuation delta vs unmodified perf baseline
    let mut pluck = vec![0.0_f32; rate as usize];
    for (i, s) in pluck.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.10..=0.70).contains(&t) {
            let lt = t - 0.10;
            let env = (lt / 0.008).min(1.0) * (-lt / 0.35).exp();
            let mut sum = 0.0;
            for h in 1..=10 {
                sum += (1.0 / h as f64) * (TAU * 220.0 * h as f64 * lt).sin();
            }
            *s = (0.30 * env * sum) as f32;
        }
    }
    let perf = reperform::analyze_guitar(&pluck, rate).unwrap();
    let sources = spectracraft_mono::studio_catalog::source_catalog();
    let src = &sources[0];
    let dry = perf
        .synthesize_dry_for_source_with_voicing(src, &VoicingControls::default())
        .unwrap();
    let mut edit_zero = make_edit(RegionFixAction::Smooth, 0.0);
    edit_zero.start_s = 0.10;
    edit_zero.end_s = 0.65;
    let smooth_zero =
        apply_dry_region_edit(&dry, &perf, src, &VoicingControls::default(), &edit_zero).unwrap();
    assert_eq!(smooth_zero.edited_dry, dry);
    let mut edit_high = make_edit(RegionFixAction::Smooth, 0.85);
    edit_high.start_s = 0.10;
    edit_high.end_s = 0.65;
    let smooth_high =
        apply_dry_region_edit(&dry, &perf, src, &VoicingControls::default(), &edit_high).unwrap();
    let diff_energy: f64 = smooth_high
        .edited_dry
        .iter()
        .zip(dry.iter())
        .map(|(a, b)| f64::from(a - b).powi(2))
        .sum();
    assert!(
        diff_energy > 1e-5,
        "Smooth action must produce non-zero harmonic smoothing delta (diff_energy={diff_energy})"
    );

    // M02: GentleEq with preserve_tail = true drains biquad IIR ring-out tail
    let mut impulse_end = vec![0.0_f32; 2048];
    impulse_end[2040] = 0.85;
    let mut cfg = PostDryPipelineConfig::default();
    cfg.plugin_slot.enabled = true;
    cfg.plugin_slot.plugin_id = spectracraft_mono::pipeline::PluginId::GentleEq;
    cfg.plugin_slot.eq_low_db = 5.5;
    cfg.plugin_slot.eq_high_db = 4.5;
    let mics = spectracraft_mono::studio_catalog::mic_catalog();
    let surfaces = spectracraft_mono::studio_catalog::surface_catalog();
    let fixed = run_post_dry_pipeline_with_options(
        &impulse_end,
        rate,
        &cfg,
        &sources,
        &mics,
        &surfaces,
        Timing::Physical,
        false,
    );
    assert_eq!(fixed.samples.len(), impulse_end.len());
    let drained = run_post_dry_pipeline_with_options(
        &impulse_end,
        rate,
        &cfg,
        &sources,
        &mics,
        &surfaces,
        Timing::Physical,
        true,
    );
    assert!(
        drained.samples.len() > impulse_end.len(),
        "GentleEq preserve_tail=true must append drained IIR tail samples"
    );
    assert!(drained.summary.tail_complete);
    assert!(!drained.summary.tail_capped);
}

#[test]
fn h09_h10_bass_percussion_controls_and_strict_qualification_gates() {
    let dir = temp_dir("h09_h10");
    let manifest_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("source-qualification")
        .join("manifest.json");
    let criteria_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("source-qualification")
        .join("criteria.json");

    // H09: Low-register bass control passes with sub-75 Hz bass analyzer
    let bass = spectracraft_mono::source_qualification::run_qualification_campaign(
        &manifest_path,
        &criteria_path,
        &dir,
        Some("ctrl_bass_low_register"),
    )
    .unwrap();
    assert_eq!(bass.cases[0].technical_status, "PASS");
    assert_eq!(
        bass.cases[0].musical_status, "PASS",
        "ctrl_bass_low_register failed: {}",
        bass.cases[0].detail
    );
    assert_eq!(bass.cases[0].overall_automated_status, "PASS");

    // H09: Unpitched percussion control passes with 0% false voicing
    let perc = spectracraft_mono::source_qualification::run_qualification_campaign(
        &manifest_path,
        &criteria_path,
        &dir,
        Some("ctrl_unpitched_percussion_clicks"),
    )
    .unwrap();
    assert_eq!(perc.cases[0].technical_status, "PASS");
    assert_eq!(
        perc.cases[0].musical_status, "PASS",
        "ctrl_unpitched_percussion_clicks failed: {}",
        perc.cases[0].detail
    );
    assert_eq!(perc.cases[0].overall_automated_status, "PASS");
    assert_eq!(perc.cases[0].false_voicing_unvoiced_rate, Some(0.0));

    // H10: Unimplemented capability MUST fail; non-CLI required surface MUST NOT claim PASS;
    // WAV sample_rate mismatch MUST block.
    let mut custom_manifest: spectracraft_mono::source_qualification::QualificationManifest =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    let guitar_case = custom_manifest
        .cases
        .iter()
        .find(|c| c.case_id == "ctrl_guitar_plucked_arpeggio")
        .unwrap()
        .clone();

    let mut unsupported_case = guitar_case.clone();
    unsupported_case.case_id = "test_unsupported_cap".into();
    unsupported_case
        .required_capabilities
        .push("polyphonic_lyrics_whisper_unimplemented".into());

    let mut multi_surface_case = guitar_case.clone();
    multi_surface_case.case_id = "test_multi_surface".into();
    multi_surface_case.required_application_surfaces = vec!["cli".into(), "desktop_gpui".into()];

    let bad_sr_wav = dir.join("sr44100.wav");
    make_plucked_wav(&bad_sr_wav, 44_100, 220.0, 0.4);
    let mut mismatch_case = guitar_case;
    mismatch_case.case_id = "test_wav_sr_mismatch".into();
    mismatch_case.provenance_class = "real_recording".into();
    mismatch_case.local_wav_path = Some(bad_sr_wav.display().to_string());
    mismatch_case.expected_sample_rate = Some(48_000);
    mismatch_case.expected_frame_count = None;

    custom_manifest.cases = vec![unsupported_case, multi_surface_case, mismatch_case];
    let custom_manifest_path = dir.join("custom_manifest.json");
    std::fs::write(
        &custom_manifest_path,
        serde_json::to_string_pretty(&custom_manifest).unwrap(),
    )
    .unwrap();
    let custom_rep = spectracraft_mono::source_qualification::run_qualification_campaign(
        &custom_manifest_path,
        &criteria_path,
        &dir,
        None,
    )
    .unwrap();
    assert_eq!(custom_rep.cases[0].overall_automated_status, "FAIL");
    assert_eq!(custom_rep.cases[1].overall_automated_status, "NOT RUN");
    assert_eq!(
        custom_rep.cases[1].unverified_application_surfaces,
        vec!["desktop_gpui".to_string()]
    );
    assert_eq!(custom_rep.cases[2].overall_automated_status, "BLOCKED");

    let _ = std::fs::remove_dir_all(&dir);
}
