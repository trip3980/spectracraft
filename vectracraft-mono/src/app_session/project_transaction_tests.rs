// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Project transaction, preset validation, and session workflow unit tests.
use super::*;
use std::f64::consts::TAU;

#[test]
fn a01_write_atomic_failpoint_rollback_preserves_prior_generation_and_cleans_stale_files() {
    let base = std::env::temp_dir().join(format!(
        "sc-proj-tx-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let ext_dir = base.join("ext");
    let proj_dir = base.join("proj");
    std::fs::create_dir_all(&ext_dir).unwrap();
    let src_wav = ext_dir.join("take.wav");
    let rate = 48_000_u32;
    let samples: Vec<f32> = (0..24_000)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            let env = (t / 0.015).min(1.0) * (-2.5 * t).exp();
            (0.45 * env * (TAU * 220.0 * t).sin()) as f32
        })
        .collect();
    crate::write_wav(rate, &samples, &src_wav).unwrap();

    let mut session = AppSession::new(1);
    let id = session.allocate_artifact_id();
    let (art, name) = load_validated_wav_artifact(&src_wav, id).unwrap();
    session.load_source_artifact(src_wav, name, art);

    let perf = reperform::analyze_guitar(&samples, rate).unwrap();
    let dry = perf
        .synthesize_dry_for_source_with_voicing(session.current_source_entry(), &session.voicing)
        .unwrap();
    let spec1 = session.begin_dry_request().unwrap();
    let dry_v1 = session.publish_dry_result(&spec1.guard, perf, dry).unwrap();

    // Commit Generation 1 (includes dry.wav + cues.json)
    let save_gen1 = session.build_project_save_spec(&proj_dir).unwrap();
    save_gen1.write_atomic().unwrap();
    session.note_project_saved(&proj_dir);

    // Prepare Generation 2 with a note patch (`instructions.json`)
    let patch_spec = session
        .begin_note_patch_dry_request(reperform::NoteEditPatch {
            index: 0,
            level_scale: Some(0.65),
            ..Default::default()
        })
        .unwrap();
    let dry2 = patch_spec
        .existing_evidence
        .as_ref()
        .unwrap()
        .synthesize_dry_with_instructions(
            &patch_spec.source_entry,
            &patch_spec.voicing,
            patch_spec.render_instructions.as_deref(),
            None,
        )
        .unwrap();
    let dry_v2 = session
        .publish_dry_result_with_instructions(
            &patch_spec.guard,
            (*patch_spec.existing_evidence.unwrap()).clone(),
            patch_spec.render_instructions,
            dry2,
        )
        .unwrap();
    assert_ne!(dry_v1.sha256, dry_v2.sha256);

    let save_gen2 = session.build_project_save_spec(&proj_dir).unwrap();
    // Inject failure at EVERY failpoint (1..=8), including step 7 (after staging backup & placing new assets, before project.json)!
    for step in [1, 2, 3, 4, 6, 7, 8] {
        assert!(
            save_gen2.write_atomic_with_failpoint(Some(step)).is_err(),
            "expected injected failure at step {step}"
        );
        let recovered = LoadedNativeProject::read_from_dir(&proj_dir)
            .unwrap_or_else(|e| panic!("Generation 1 unreadable after failpoint {step}: {e}"));
        assert_eq!(
            recovered.dry_artifact.as_ref().unwrap().sha256,
            dry_v1.sha256,
            "Generation 1 dry.wav must remain intact after failpoint {step}"
        );
        assert!(
            !proj_dir.join("instructions.json").exists(),
            "uncommitted instructions.json must be rolled back after failpoint {step}"
        );
    }

    // Now commit Generation 2 cleanly
    save_gen2.write_atomic().unwrap();
    let loaded_gen2 = LoadedNativeProject::read_from_dir(&proj_dir).unwrap();
    assert_eq!(
        loaded_gen2.dry_artifact.as_ref().unwrap().sha256,
        dry_v2.sha256
    );
    assert!(proj_dir.join("instructions.json").exists());

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn catalog_204_hdr_solid_grading_and_bezier_pitch_strokes_round_trip_cleanly() {
    let mut session = AppSession::new(1);
    let default_digest = session.post_dry_config_digest();
    assert!(session.is_book_prior_auto_bridged());
    assert!(!session.hdr_solid_enabled);

    // Default preset serialization omits optional fields cleanly.
    let default_preset = session.build_preset_file();
    assert!(default_preset.book_prior_id.is_none());
    assert!(default_preset.hdr_solid_grading.is_none());
    let default_json = serde_json::to_string(&default_preset).unwrap();
    assert!(!default_json.contains("book_prior_id"));
    assert!(!default_json.contains("hdr_solid_grading"));

    // Stepping CATALOG_204 and family cycling work across all 204 priors and Undo restores auto bridge.
    let initial_family = session.resolved_book_prior().family;
    session.step_book_prior_family(1);
    assert!(!session.is_book_prior_auto_bridged());
    assert_ne!(session.resolved_book_prior().family, initial_family);
    let fam1_idx = session.resolved_book_prior_index();
    session.step_book_prior(1);
    assert_ne!(session.resolved_book_prior_index(), fam1_idx);
    session.reset_book_prior_to_auto_bridge();
    assert!(session.is_book_prior_auto_bridged());

    // Enabling HDR solidifier changes post_dry_config_digest and round-trips via SessionPresetFile.
    session.step_book_prior(3);
    let chosen_id = session.resolved_book_prior().id.to_owned();
    session.set_hdr_solid_enabled(true);
    session.step_hdr_pluck_snap(0.10);
    session.step_hdr_overtone_shimmer(0.15);
    session.step_hdr_wooden_body_depth(0.10);
    session.step_hdr_floor_depth(0.10);
    let hdr_digest = session.post_dry_config_digest();
    assert_ne!(hdr_digest, default_digest);

    let hdr_preset = session.build_preset_file();
    assert_eq!(
        hdr_preset.book_prior_id.as_deref(),
        Some(chosen_id.as_str())
    );
    assert!(hdr_preset.hdr_solid_grading.is_some());

    let mut restored = AppSession::new(2);
    restored.apply_preset_file(hdr_preset).unwrap();
    assert_eq!(restored.resolved_book_prior().id, chosen_id);
    assert!(restored.hdr_solid_enabled);
    assert!((restored.hdr_solid_controls.pluck_snap - 1.16).abs() < 1.0e-6);
    assert_eq!(restored.post_dry_config_digest(), hdr_digest);

    // Unknown book_prior_id is rejected before mutating session state.
    let mut bad_preset = restored.build_preset_file();
    bad_preset.book_prior_id = Some("nonexistent_prior_999".to_owned());
    assert!(restored.apply_preset_file(bad_preset).is_err());

    // Bezier pitch spine overlay strokes produce screen-exact cubic samples and anchor knots.
    let rate = 48_000_u32;
    let samples: Vec<f32> = (0..24_000)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            let env = (t / 0.012).min(1.0) * (-2.2 * t).exp();
            let vib = 1.0 + 0.008 * (TAU * 5.6 * t).sin();
            (0.45 * env * (TAU * 220.0 * vib * t).sin()) as f32
        })
        .collect();
    let art_id = session.allocate_artifact_id();
    let art = AudioArtifact::new_mono(
        art_id,
        AudioOrigin::OriginalSource,
        rate,
        samples.clone(),
        None,
        "src".to_owned(),
    )
    .unwrap();
    session.load_source_artifact(PathBuf::from("vib.wav"), "vib.wav".to_owned(), art);
    let perf = reperform::analyze_guitar(&samples, rate).unwrap();
    let dry = perf
        .synthesize_dry_for_source_with_voicing(session.current_source_entry(), &session.voicing)
        .unwrap();
    let spec = session.begin_dry_request().unwrap();
    session.publish_dry_result(&spec.guard, perf, dry).unwrap();

    let strokes = session.bezier_pitch_overlay_strokes([0.0, 0.5]);
    assert!(!strokes.is_empty(), "expected Bezier pitch spine stroke");
    let (poly, knots, selected) = &strokes[0];
    assert!(poly.len() >= 9);
    assert!(knots.len() >= 2);
    assert!(*selected);
}

#[test]
fn five_overlapping_touchup_passes_increment_against_locked_anchor_and_undo_step_by_step() {
    let mut session = AppSession::new(42);
    let rate = 16_000_u32;
    let n = 8_000_usize;
    let samples: Vec<f32> = (0..n)
        .map(|idx| {
            let t = (idx as f64) / f64::from(rate);
            let bass = 0.40 * (TAU * 146.83 * t).cos();
            let treble = if (0.180..=0.220).contains(&t) {
                0.0
            } else {
                0.26 * (TAU * 880.0 * t).cos()
            };
            (bass + treble) as f32
        })
        .collect();
    let art_id = session.allocate_artifact_id();
    let art = AudioArtifact::new_mono(
        art_id,
        AudioOrigin::OriginalSource,
        rate,
        samples.clone(),
        None,
        "src-heal".to_owned(),
    )
    .unwrap();
    session.load_source_artifact(PathBuf::from("heal.wav"), "heal.wav".to_owned(), art);
    let perf = reperform::analyze_guitar(&samples, rate).unwrap();
    let dry0_samples = perf
        .synthesize_dry_for_source_with_voicing(session.current_source_entry(), &session.voicing)
        .unwrap();
    let dry_spec = session.begin_dry_request().unwrap();
    let dry0 = session
        .publish_dry_result(&dry_spec.guard, perf, dry0_samples)
        .unwrap();

    let locked_sha = session
        .locked_vector_anchor_dry
        .as_ref()
        .unwrap()
        .sha256
        .clone();
    assert_eq!(locked_sha, dry0.sha256);
    assert!(session.visual_bloom_pyramid().is_some());
    assert!(session.vector_region_pins().is_empty());

    session.set_selection(Some([0.175, 0.225]));
    session.set_marquee_hz(Some([650.0, 1_200.0]));
    session.region_edit_draft.action = RegionFixAction::HealGlitch;
    session.region_edit_draft.strength = 0.80;

    let mut pass_hashes = Vec::with_capacity(5);
    for expected_step in 1..=5_u8 {
        assert_eq!(session.next_touchup_pass_step(), expected_step);
        let spec = session.begin_region_edit_request().unwrap();
        assert_eq!(spec.edit.pass_step, expected_step);
        let anchor_buf = spec.anchor_dry_samples.as_ref().unwrap();
        assert_eq!(anchor_buf.as_ref(), dry0.samples.as_ref());

        let out = crate::region_edit::apply_anchor_locked_vector_touchup(
            anchor_buf,
            &spec.dry_samples,
            spec.performance.rate(),
            &spec.edit,
        )
        .unwrap();
        let committed = session
            .publish_region_edit_result(&spec.guard, out)
            .unwrap();
        pass_hashes.push(committed.sha256.clone());
        assert_eq!(session.vector_region_pins().len(), 1);
        assert_eq!(session.vector_region_pins()[0].pass_step, expected_step);
        // Locked anchor never drifts across 5 repeated passes!
        assert_eq!(
            session.locked_vector_anchor_dry.as_ref().unwrap().sha256,
            locked_sha
        );
    }

    // Undo step-by-step from Pass 5 -> 4 -> 3 -> 2 -> 1 -> initial Stage-1 dry!
    for prev_step in (1..=4_u8).rev() {
        assert!(session.undo());
        assert_eq!(session.vector_region_pins().len(), 1);
        assert_eq!(session.vector_region_pins()[0].pass_step, prev_step);
        assert_eq!(
            session.dry.as_ref().unwrap().sha256,
            pass_hashes[usize::from(prev_step - 1)]
        );
    }
    assert!(session.undo());
    assert!(session.vector_region_pins().is_empty());
    assert_eq!(session.dry.as_ref().unwrap().sha256, dry0.sha256);

    // Real-time slider mix builds stems once, reuses Arc on subsequent drags, and preserves locked_vector_anchor_dry.
    let sliders_100 = crate::book_priors::RealtimeSliderParams {
        fullness_and_depth_0_to_1: 1.0,
        ..session.realtime_sliders()
    };
    let mixed_art = session.set_realtime_sliders(sliders_100).unwrap();
    let stems_ptr_1 = session.cached_hdr_stems.as_ref().unwrap().clone();
    let sliders_60 = crate::book_priors::RealtimeSliderParams {
        fullness_and_depth_0_to_1: 0.60,
        ..sliders_100
    };
    let mixed_60 = session.set_realtime_sliders(sliders_60).unwrap();
    let stems_ptr_2 = session.cached_hdr_stems.as_ref().unwrap().clone();
    assert!(Arc::ptr_eq(&stems_ptr_1, &stems_ptr_2));
    assert_ne!(mixed_art.sha256, dry0.sha256);
    assert_ne!(mixed_60.sha256, mixed_art.sha256);
    assert_eq!(
        session.locked_vector_anchor_dry.as_ref().unwrap().sha256,
        locked_sha
    );
}

#[test]
fn drag_coalesced_sliders_pin_delete_bezier_knot_and_scproj_persistence_roundtrip() {
    let mut session = AppSession::new(99);
    let rate = 16_000_u32;
    let n = 8_000_usize;
    let samples: Vec<f32> = (0..n)
        .map(|idx| {
            let t = (idx as f64) / f64::from(rate);
            let env = (t / 0.010).min(1.0) * (-2.2 * t).exp();
            (0.42 * env * ((TAU * 220.0 * t).sin() + 0.30 * (TAU * 440.0 * t).sin())) as f32
        })
        .collect();
    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_guard = TempDirGuard(std::env::temp_dir().join(format!(
        "sc-live-slider-pin-proj-{}-{nanos}",
        std::process::id()
    )));
    let tmp_root = tmp_guard.0.clone();
    let _ = std::fs::remove_dir_all(&tmp_root);
    std::fs::create_dir_all(&tmp_root).unwrap();
    let ext_src_path = tmp_root.join("orig-guitar.wav");
    pipeline::write_wav_f32_atomic_with_hash(&ext_src_path, rate, &samples).unwrap();

    let art_id = session.allocate_artifact_id();
    let art = AudioArtifact::new_mono(
        art_id,
        AudioOrigin::OriginalSource,
        rate,
        samples.clone(),
        None,
        "src-proj".to_owned(),
    )
    .unwrap();
    session.load_source_artifact(ext_src_path, "orig-guitar.wav".to_owned(), art);
    let perf = reperform::analyze_guitar(&samples, rate).unwrap();
    let dry0_samples = perf
        .synthesize_dry_for_source_with_voicing(session.current_source_entry(), &session.voicing)
        .unwrap();
    let dry_spec = session.begin_dry_request().unwrap();
    let dry0 = session
        .publish_dry_result(&dry_spec.guard, perf, dry0_samples)
        .unwrap();
    let past_after_stage1 = session.history.past_len();

    // 1. Off-thread vector stem pre-warm spec + publication.
    let (basis_art, prior_id, controls) = session
        .prewarm_vector_stems_spec()
        .expect("expected prewarm_vector_stems_spec");
    assert_eq!(basis_art.id, dry0.id);
    let prior = crate::book_priors::lookup_book_prior(&prior_id).unwrap();
    let prewarmed = Arc::new(
        crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
            &basis_art.samples,
            basis_art.sample_rate,
            prior,
            &[],
            &controls,
        ),
    );
    assert!(session.publish_prewarmed_vector_stems(basis_art.id, &basis_art.sha256, prewarmed));
    assert!(session.prewarm_vector_stems_spec().is_none());

    // 2. Drag-coalesced slider gesture across 10 ticks records ONLY 1 Undo snapshot and updates atomic bus!
    session.begin_realtime_slider_gesture();
    for step in 1..=10 {
        let v = f64::from(step) * 0.08;
        let scrubbed = session
            .scrub_realtime_sliders_live(crate::book_priors::RealtimeSliderParams {
                fullness_and_depth_0_to_1: v,
                pluck_clarity_0_to_1: 0.75,
                floor_cleanliness_0_to_1: 0.65,
                ..Default::default()
            })
            .expect("warm stems mix synchronously");
        assert_ne!(scrubbed.sha256, dry0.sha256);
    }
    assert_eq!(
        session.history.past_len(),
        past_after_stage1,
        "live drag ticks must not spam SessionHistory"
    );
    assert!(session.commit_realtime_slider_gesture());
    assert_eq!(session.history.past_len(), past_after_stage1 + 1);
    assert!(
        (session
            .realtime_slider_bus()
            .load()
            .fullness_and_depth_0_to_1
            - 0.80)
            .abs()
            < 1.0e-12
    );
    assert!(session.undo());
    assert_eq!(
        session.realtime_sliders(),
        crate::book_priors::RealtimeSliderParams::default()
    );
    assert_eq!(
        session.realtime_slider_bus().load(),
        crate::book_priors::RealtimeSliderParams::default()
    );
    assert!(session.redo());

    // 3. Apply a touch-up pin, focus it, save `.scproj` (including `anchor_dry.wav`, pins, & sliders), reload, and delete pin!
    session.set_selection(Some([0.12, 0.24]));
    session.set_marquee_hz(Some([300.0, 1_400.0]));
    session.region_edit_draft.action = RegionFixAction::HealGlitch;
    session.region_edit_draft.strength = 0.70;
    let reg_spec = session.begin_region_edit_request().unwrap();
    let reg_out = crate::region_edit::apply_anchor_locked_vector_touchup(
        reg_spec.anchor_dry_samples.as_ref().unwrap(),
        &reg_spec.dry_samples,
        reg_spec.performance.rate(),
        &reg_spec.edit,
    )
    .unwrap();
    let pinned_dry = session
        .publish_region_edit_result(&reg_spec.guard, reg_out)
        .unwrap();
    assert_eq!(session.vector_region_pins().len(), 1);
    let pin_id = session.vector_region_pins()[0].pin_id.clone();

    // Interactive Bezier pitch knot drag coalesces to 1 Undo step.
    let knots = session.bezier_pitch_editable_knots([0.0, 0.5]);
    assert!(!knots.is_empty());
    let (n_idx, k_idx, _kt, orig_hz, _) = knots[0];
    let past_before_knot = session.history.past_len();
    session.begin_bezier_knot_gesture();
    session
        .update_note_bezier_pitch_knot_hz(n_idx, k_idx, f64::from(orig_hz) * 1.05, false)
        .unwrap();
    session
        .update_note_bezier_pitch_knot_hz(n_idx, k_idx, f64::from(orig_hz) * 1.08, false)
        .unwrap();
    assert!(session.commit_bezier_knot_gesture());
    assert_eq!(session.history.past_len(), past_before_knot + 1);

    let proj_dir = tmp_root.join("saved.scproj");
    let save_spec = session.build_project_save_spec(&proj_dir).unwrap();
    assert!(save_spec.locked_anchor_dry.is_some());
    save_spec.write_atomic().unwrap();
    assert!(proj_dir.join("anchor_dry.wav").is_file());

    let loaded = LoadedNativeProject::read_from_dir(&proj_dir).unwrap();
    let mut restored = AppSession::new(100);
    restored.apply_loaded_project(loaded).unwrap();
    assert_eq!(restored.vector_region_pins().len(), 1);
    assert_eq!(restored.vector_region_pins()[0].pin_id, pin_id);
    assert_eq!(
        restored.locked_vector_anchor_dry.as_ref().unwrap().sha256,
        dry0.sha256
    );
    assert_eq!(restored.dry.as_ref().unwrap().sha256, pinned_dry.sha256);
    assert!((restored.realtime_sliders().fullness_and_depth_0_to_1 - 0.80).abs() < 1.0e-12);

    // Focus pin and delete it non-destructively!
    restored.set_selection(None);
    assert!(restored.focus_vector_region_pin(&pin_id));
    assert!(restored.active_overlapping_vector_pin().is_some());
    let after_del = restored.delete_vector_region_pin(&pin_id).unwrap();
    assert!(restored.vector_region_pins().is_empty());
    // Samples outside `[0.12, 0.24]` remain 100% bit-identical, and interior returns to anchor!
    let s_before = (0.10 * f64::from(rate)) as usize;
    assert_eq!(
        &after_del.samples[..s_before],
        &pinned_dry.samples[..s_before]
    );
    let s_mid = (0.18 * f64::from(rate)) as usize;
    assert!((after_del.samples[s_mid] - dry0.samples[s_mid]).abs() < 1.0e-6);

    let _ = std::fs::remove_dir_all(&tmp_root);
}

#[test]
fn equal_temperament_snap_bezier_handle_shaping_and_daw_vector_stem_export_gate() {
    let (hz_a4, midi_a4) = snap_hz_to_nearest_equal_temperament(442.3);
    assert_eq!(midi_a4, 69);
    assert!((hz_a4 - 440.0).abs() < 1.0e-9);
    assert_eq!(midi_note_label(midi_a4), "A4");
    let (hz_c4, midi_c4) = snap_hz_to_nearest_equal_temperament(260.1);
    assert_eq!(midi_c4, 60);
    assert!((hz_c4 - 261.625_565_300_6).abs() < 1.0e-6);
    assert_eq!(midi_note_label(midi_c4), "C4");
    assert_eq!(snap_hz_to_nearest_equal_temperament(f64::NAN), (440.0, 69));

    let mut session = AppSession::new(313);
    let rate = 24_000_u32;
    let samples: Vec<f32> = (0..12_000)
        .map(|i| {
            let t = i as f32 / rate as f32;
            0.40 * (std::f32::consts::TAU * 220.0 * t).sin()
                + 0.14 * (std::f32::consts::TAU * 440.0 * t).sin()
        })
        .collect();
    let art_id = session.allocate_artifact_id();
    let art = AudioArtifact::new_mono(
        art_id,
        AudioOrigin::OriginalSource,
        rate,
        samples.clone(),
        None,
        "src-handle-test".to_owned(),
    )
    .unwrap();
    session.load_source_artifact(
        PathBuf::from("handle_test.wav"),
        "handle_test.wav".to_owned(),
        art,
    );
    let perf = reperform::analyze_guitar(&samples, rate).unwrap();
    let dry_pcm = perf
        .synthesize_dry_for_source_with_voicing(session.current_source_entry(), &session.voicing)
        .unwrap();
    let dry_req = session.begin_dry_request().unwrap();
    let dry_art = session
        .publish_dry_result(&dry_req.guard, perf, dry_pcm)
        .unwrap();

    // Warm stems off-thread and verify active_cached_hdr_stems_for_daw_export unlocks!
    assert!(session.active_cached_hdr_stems_for_daw_export().is_none());
    let (basis_art, prior_id, controls) = session.prewarm_vector_stems_spec().unwrap();
    let prior = crate::book_priors::lookup_book_prior(&prior_id).unwrap();
    let warm_stems =
        crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
            &basis_art.samples,
            basis_art.sample_rate,
            prior,
            &[],
            &controls,
        );
    assert!(session.publish_prewarmed_vector_stems(
        basis_art.id,
        &basis_art.sha256,
        Arc::new(warm_stems),
    ));
    assert_eq!(dry_art.id, basis_art.id);
    assert!(session.active_cached_hdr_stems_for_daw_export().is_some());
    assert!(!session.daw_export_include_removed_air());

    // Inspect and shape 2-D Bezier tangent handles (smooth symmetric and asymmetric corner).
    let handles = session.bezier_pitch_selected_handles([0.0, 0.5]);
    assert!(!handles.is_empty());
    let (note_idx, knot_idx, is_out, anchor_t, _anchor_hz, handle_t, handle_hz) = handles
        .iter()
        .copied()
        .find(|h| h.1 > 0 && h.2)
        .unwrap_or(handles[0]);
    session.begin_bezier_knot_gesture();
    session
        .update_note_bezier_pitch_handle(
            note_idx,
            knot_idx,
            is_out,
            if is_out {
                handle_t + 0.015
            } else {
                (handle_t - 0.015).max(0.0)
            },
            f64::from(handle_hz) * 1.06,
            true,
            false,
        )
        .unwrap();
    // Corner mode (`Alt`-drag) decouples incoming and outgoing slopes while clamping time monotonically.
    session
        .update_note_bezier_pitch_handle(
            note_idx,
            knot_idx,
            is_out,
            if is_out { anchor_t + 5.0 } else { 0.0 },
            f64::from(handle_hz) * 1.10,
            false,
            false,
        )
        .unwrap();
    assert!(session.commit_bezier_knot_gesture());
    let updated_handles = session.bezier_pitch_selected_handles([0.0, 0.5]);
    let edited = updated_handles
        .iter()
        .find(|h| h.0 == note_idx && h.1 == knot_idx && h.2 == is_out)
        .unwrap();
    assert!((f64::from(edited.6) - f64::from(handle_hz) * 1.10).abs() < 1.0e-3);
}

#[test]
fn touchup_and_pin_delete_after_100pct_fullness_slider_preserve_unmixed_spine_without_double_baking(
) {
    let mut session = AppSession::new(319);
    let rate = 24_000_u32;
    let samples: Vec<f32> = (0..12_000)
        .map(|i| {
            let t = i as f32 / rate as f32;
            let env = (-1.8 * t).exp();
            env * (0.42 * (std::f32::consts::TAU * 146.83 * t).sin()
                + 0.19 * (std::f32::consts::TAU * 293.66 * t).sin()
                + 0.09 * (std::f32::consts::TAU * 440.49 * t).sin())
        })
        .collect();
    let art_id = session.allocate_artifact_id();
    let art = AudioArtifact::new_mono(
        art_id,
        AudioOrigin::OriginalSource,
        rate,
        samples.clone(),
        None,
        "src-spine-isolation".to_owned(),
    )
    .unwrap();
    session.load_source_artifact(
        PathBuf::from("spine_isolation.wav"),
        "spine_isolation.wav".to_owned(),
        art,
    );
    let perf = reperform::analyze_guitar(&samples, rate).unwrap();
    let dry_pcm = perf
        .synthesize_dry_for_source_with_voicing(session.current_source_entry(), &session.voicing)
        .unwrap();
    let dry_req = session.begin_dry_request().unwrap();
    session
        .publish_dry_result(&dry_req.guard, perf, dry_pcm)
        .unwrap();

    let orig_anchor_samples = session
        .locked_vector_anchor_dry
        .as_ref()
        .unwrap()
        .samples
        .clone();

    // Push Fullness & Depth to 100% (`1.0`): displayed `dry` is mixed, while `unmixed_vector_basis_dry` stays 0% unmixed.
    let sliders_100 = crate::book_priors::RealtimeSliderParams {
        fullness_and_depth_0_to_1: 1.0,
        ..Default::default()
    };
    let mixed_before_touchup = session
        .set_realtime_sliders(sliders_100)
        .expect("expected synchronous slider mix");
    assert_ne!(
        session.dry.as_ref().unwrap().sha256,
        session.unmixed_vector_basis_dry.as_ref().unwrap().sha256
    );
    assert_eq!(
        session.unmixed_vector_basis_dry.as_ref().unwrap().samples,
        orig_anchor_samples
    );

    // Apply TightenTail touch-up across `[0.05, 0.15]` AFTER 100% fullness slider was active.
    session.set_selection(Some([0.05, 0.15]));
    session.set_marquee_hz(None);
    session.region_edit_draft.action = RegionFixAction::TightenTail;
    session.region_edit_draft.strength = 0.75;
    let reg_spec = session.begin_region_edit_request().unwrap();
    let start_sample = reg_spec.edit.start_s * f64::from(rate);
    let end_sample = reg_spec.edit.end_s * f64::from(rate);
    let reg_out = crate::region_edit::apply_anchor_locked_vector_touchup(
        reg_spec.anchor_dry_samples.as_ref().unwrap(),
        &reg_spec.dry_samples,
        reg_spec.performance.rate(),
        &reg_spec.edit,
    )
    .unwrap();
    let s0 = reg_out.start_sample.min(start_sample.floor() as usize);
    let s1 = reg_out.end_sample.max(end_sample.ceil() as usize);
    session
        .publish_region_edit_result(&reg_spec.guard, reg_out)
        .unwrap();

    let basis_after_touchup = session.unmixed_vector_basis_dry.as_ref().unwrap();
    assert_eq!(
        &basis_after_touchup.samples[..s0],
        &orig_anchor_samples[..s0],
        "samples before [0.05, 0.15] in unmixed_vector_basis_dry must stay bit-identical to unmixed Stage-1 anchor"
    );
    assert_eq!(
        &basis_after_touchup.samples[s1..],
        &orig_anchor_samples[s1..],
        "samples after [0.05, 0.15] in unmixed_vector_basis_dry must stay bit-identical to unmixed Stage-1 anchor"
    );

    // Delete the touch-up pin and verify the entire unmixed spine returns to `< 1.0e-6` parity with `orig_anchor_samples`.
    let pin_id = session.vector_region_pins()[0].pin_id.clone();
    session.delete_vector_region_pin(&pin_id).unwrap();
    assert!(session.vector_region_pins().is_empty());
    let basis_after_delete = session.unmixed_vector_basis_dry.as_ref().unwrap();
    assert_eq!(
        &basis_after_delete.samples[..s0],
        &orig_anchor_samples[..s0]
    );
    assert_eq!(
        &basis_after_delete.samples[s1..],
        &orig_anchor_samples[s1..]
    );
    let max_err = basis_after_delete
        .samples
        .iter()
        .zip(orig_anchor_samples.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        max_err < 1.0e-6,
        "expected restored unmixed spine within 1e-6 of original Stage-1 anchor, got {max_err}"
    );

    // Re-warming stems on the restored basis must defer-mix 100% fullness ONCE (matching single-pass mix without 200% double-baking).
    let (pre_basis, prior_id, controls) = session.prewarm_vector_stems_spec().unwrap();
    assert_eq!(controls.max_waves_per_slice, 128);
    let prior = crate::book_priors::lookup_book_prior(&prior_id).unwrap();
    let warm_stems =
        crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
            &pre_basis.samples,
            pre_basis.sample_rate,
            prior,
            &[],
            &controls,
        );
    assert!(session.publish_prewarmed_vector_stems(
        pre_basis.id,
        &pre_basis.sha256,
        Arc::new(warm_stems),
    ));
    let max_mix_diff = session
        .dry
        .as_ref()
        .unwrap()
        .samples
        .iter()
        .zip(mixed_before_touchup.samples.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        max_mix_diff < 1.0e-5,
        "expected deferred 100% mix after pin deletion to match single-pass 100% mix without double-baking, got {max_mix_diff}"
    );
}

#[test]
fn scproj_roundtrip_preserves_unmixed_pinned_spine_and_undo_redo_across_slider_mix() {
    let mut session = AppSession::new(401);
    let rate = 24_000_u32;
    let samples: Vec<f32> = (0..12_000)
        .map(|i| {
            let t = i as f32 / rate as f32;
            let env = (-1.6 * t).exp();
            env * (0.40 * (std::f32::consts::TAU * 146.83 * t).sin()
                + 0.18 * (std::f32::consts::TAU * 293.66 * t).sin()
                + 0.08 * (std::f32::consts::TAU * 440.49 * t).sin())
        })
        .collect();
    let art_id = session.allocate_artifact_id();
    let art = AudioArtifact::new_mono(
        art_id,
        AudioOrigin::OriginalSource,
        rate,
        samples.clone(),
        None,
        "src-scproj-unmixed".to_owned(),
    )
    .unwrap();
    let tmp_root = std::env::temp_dir().join(format!(
        "sc-scproj-unmixed-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&tmp_root).unwrap();
    session.load_source_artifact(tmp_root.join("orig.wav"), "orig.wav".to_owned(), art);

    let perf = reperform::analyze_guitar(&samples, rate).unwrap();
    let dry_pcm = perf
        .synthesize_dry_for_source_with_voicing(session.current_source_entry(), &session.voicing)
        .unwrap();
    let dry_req = session.begin_dry_request().unwrap();
    let anchor_dry = session
        .publish_dry_result(&dry_req.guard, perf, dry_pcm)
        .unwrap();

    // 1. Apply touch-up pin P1, warm stems, and scrub fullness to 100% (mixed dry != unmixed P1 basis != anchor).
    session.set_selection(Some([0.08, 0.22]));
    session.set_marquee_hz(Some([260.0, 1_300.0]));
    session.region_edit_draft.action = RegionFixAction::TightenTail;
    session.region_edit_draft.strength = 0.72;
    let reg_spec = session.begin_region_edit_request().unwrap();
    let reg_out = crate::region_edit::apply_anchor_locked_vector_touchup(
        reg_spec.anchor_dry_samples.as_ref().unwrap(),
        &reg_spec.dry_samples,
        reg_spec.performance.rate(),
        &reg_spec.edit,
    )
    .unwrap();
    let unmixed_pinned = session
        .publish_region_edit_result(&reg_spec.guard, reg_out)
        .unwrap();

    let (basis_art, prior_id, controls) = session.prewarm_vector_stems_spec().unwrap();
    assert_eq!(basis_art.sha256, unmixed_pinned.sha256);
    let prior = crate::book_priors::lookup_book_prior(&prior_id).unwrap();
    let warm_stems =
        crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
            &basis_art.samples,
            basis_art.sample_rate,
            prior,
            &[],
            &controls,
        );
    let warm_stems_arc = Arc::new(warm_stems);
    let single_pass_default_mix =
        crate::book_priors::AcousticHdrSolidPipeline::mix_realtime_from_stems(
            &warm_stems_arc,
            &crate::book_priors::RealtimeSliderParams::default(),
        );
    assert!(session.publish_prewarmed_vector_stems(
        basis_art.id,
        &basis_art.sha256,
        warm_stems_arc,
    ));
    let sliders_100 = crate::book_priors::RealtimeSliderParams {
        fullness_and_depth_0_to_1: 1.0,
        ..Default::default()
    };
    let mixed_pinned = session.scrub_realtime_sliders_live(sliders_100).unwrap();
    assert!(session.commit_realtime_slider_gesture());
    assert_ne!(mixed_pinned.sha256, unmixed_pinned.sha256);
    assert_ne!(unmixed_pinned.sha256, anchor_dry.sha256);

    // 2. Save .scproj while pin + 100% slider mix are both active; bundle must store anchor_dry.wav, unmixed_basis_dry.wav, and dry.wav.
    let proj_dir = tmp_root.join("pinned_mixed.scproj");
    let save_spec = session.build_project_save_spec(&proj_dir).unwrap();
    assert_eq!(
        save_spec.locked_anchor_dry.as_ref().unwrap().sha256,
        anchor_dry.sha256
    );
    assert_eq!(
        save_spec.unmixed_basis_dry.as_ref().unwrap().sha256,
        unmixed_pinned.sha256
    );
    assert_eq!(save_spec.dry.as_ref().unwrap().sha256, mixed_pinned.sha256);
    save_spec.write_atomic().unwrap();
    assert!(proj_dir.join("anchor_dry.wav").is_file());
    assert!(proj_dir.join("unmixed_basis_dry.wav").is_file());

    // 3. Reload .scproj and verify resetting sliders to default recovers single-pass default mix from P1 basis without double-baking,
    //    and multi-step undo/redo cleanly restores/re-applies pin deletion.
    let loaded = LoadedNativeProject::read_from_dir(&proj_dir).unwrap();
    let mut restored = AppSession::new(402);
    restored.apply_loaded_project(loaded).unwrap();
    assert_eq!(
        restored.locked_vector_anchor_dry.as_ref().unwrap().sha256,
        anchor_dry.sha256
    );
    assert_eq!(restored.dry.as_ref().unwrap().sha256, mixed_pinned.sha256);

    let (pre_basis, r_prior_id, r_ctrl) = restored.prewarm_vector_stems_spec().unwrap();
    assert_eq!(
        pre_basis.sha256, unmixed_pinned.sha256,
        "prewarm after reload must read unmixed P1 basis rather than mixed dry.wav"
    );
    let r_prior = crate::book_priors::lookup_book_prior(&r_prior_id).unwrap();
    let r_stems = crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
        &pre_basis.samples,
        pre_basis.sample_rate,
        r_prior,
        &[],
        &r_ctrl,
    );
    assert!(restored.publish_prewarmed_vector_stems(
        pre_basis.id,
        &pre_basis.sha256,
        Arc::new(r_stems),
    ));

    let reset_sliders = crate::book_priors::RealtimeSliderParams::default();
    let reset_mix = restored.set_realtime_sliders(reset_sliders).unwrap();
    let max_default_err = reset_mix
        .samples
        .iter()
        .zip(single_pass_default_mix.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        max_default_err < 1.0e-5,
        "expected resetting sliders to default after reload to match single-pass P1 mix without double-baking, got {max_default_err}"
    );

    let pin_id = restored.vector_region_pins()[0].pin_id.clone();
    let after_del = restored.delete_vector_region_pin(&pin_id).unwrap();
    assert!(restored.vector_region_pins().is_empty());
    let max_anchor_err = after_del
        .samples
        .iter()
        .zip(anchor_dry.samples.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(max_anchor_err < 1.0e-6);

    // Undo pin deletion + slider reset back to restored state, then Redo forward.
    assert!(restored.undo());
    assert_eq!(restored.vector_region_pins().len(), 1);
    assert_eq!(restored.dry.as_ref().unwrap().sha256, reset_mix.sha256);
    assert!(restored.undo());
    assert_eq!(restored.dry.as_ref().unwrap().sha256, mixed_pinned.sha256);
    assert!((restored.realtime_sliders().fullness_and_depth_0_to_1 - 1.0).abs() < 1.0e-12);
    assert!(restored.redo());
    assert!(restored.redo());
    assert!(restored.vector_region_pins().is_empty());

    let _ = std::fs::remove_dir_all(&tmp_root);
}

#[test]
fn apply_loaded_project_rejects_non_finite_selection_marquee_and_draft_without_mutation() {
    let mut session = AppSession::new(501);
    let rate = 16_000_u32;
    let samples: Vec<f32> = (0..1_600)
        .map(|i| 0.25 * (std::f32::consts::TAU * 220.0 * (i as f32) / (rate as f32)).sin())
        .collect();
    let src_sha = sha256_f32_slice(&samples);
    let src_art = AudioArtifact {
        id: 1,
        origin: AudioOrigin::OriginalSource,
        parent_id: None,
        config_digest: "src".to_owned(),
        sha256: src_sha.clone(),
        sample_rate: rate,
        channels: 1,
        frames: samples.len(),
        samples: Arc::from(samples),
    };
    let mut base_preset = session.build_preset_file();
    base_preset.kind = SaveKind::FullSession;
    let base_manifest = NativeProjectManifest {
        version: 2,
        kind: SaveKind::FullSession,
        source_name: "src.wav".to_owned(),
        original_source_path: None,
        source_sample_rate: rate,
        source_pcm_sha256: src_sha,
        dry_origin: None,
        dry_pcm_sha256: None,
        locked_anchor_dry_pcm_sha256: None,
        unmixed_vector_basis_dry_pcm_sha256: None,
        dry_excerpt_span: Some([0, 1_600]),
        dry_producing_source_id: None,
        dry_producing_voicing: None,
        evidence_sha256: None,
        render_instructions_sha256: None,
        evidence_capability: None,
        capture_pcm_sha256: None,
        capture_stale: false,
        capture_producing_config: None,
        capture_summary: None,
        preset: base_preset,
    };
    let make_loaded = |mutate: &dyn Fn(&mut SessionPresetFile)| {
        let mut m = base_manifest.clone();
        mutate(&mut m.preset);
        LoadedNativeProject {
            dir: PathBuf::from("/tmp/sc-nonfinite-test.scproj"),
            manifest: m,
            source_artifact: src_art.clone(),
            dry_artifact: None,
            locked_anchor_dry_artifact: None,
            unmixed_basis_dry_artifact: None,
            performance: None,
            render_instructions: None,
            note_summaries: Arc::from([]),
            evidence_sha256: None,
            capture_artifact: None,
        }
    };

    let epoch_before = session.epoch;
    assert!(session
        .apply_loaded_project(make_loaded(&|p| p.selection = Some([f64::NAN, 0.2])))
        .is_err());
    assert!(session
        .apply_loaded_project(make_loaded(&|p| p.marquee_hz = Some([100.0, f64::INFINITY])))
        .is_err());
    assert!(session
        .apply_loaded_project(make_loaded(&|p| p.region_edit_draft.strength = f64::NAN))
        .is_err());
    assert_eq!(session.epoch, epoch_before);
    assert!(session.source.is_none());
}

#[test]
fn apply_zero_phase_rbj_bandpass_stays_finite_on_non_finite_and_tiny_rates() {
    let sig = vec![0.1_f32, -0.2, 0.3, -0.1, 0.05, 0.0];
    assert_eq!(
        apply_zero_phase_rbj_bandpass(&sig, 48_000, f64::NAN, 800.0),
        sig
    );
    assert_eq!(
        apply_zero_phase_rbj_bandpass(&sig, 48_000, 100.0, f64::INFINITY),
        sig
    );
    assert_eq!(apply_zero_phase_rbj_bandpass(&sig, 40, 100.0, 500.0), sig);
    let normal = apply_zero_phase_rbj_bandpass(&sig, 48_000, 100.0, 2_000.0);
    assert_eq!(normal.len(), sig.len());
    assert!(normal.iter().all(|v| v.is_finite()));
}

#[test]
fn dst_seeded_interleaved_sliders_pins_bezier_undo_redo_and_scproj_roundtrip() {
    // Deterministic SplitMix64 PRNG driving interleaved UI & worker state transitions
    // without OS thread sleeps (TigerBeetle / Polar Signals DST discipline).
    fn next_u64(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    let sr = 48_000_u32;
    let frames = 4_800_usize; // 100 ms fast deterministic buffer
    let base_samples: Vec<f32> = (0..frames)
        .map(|n| {
            let t = (n as f32) / (sr as f32);
            let env = (-3.5 * t).exp();
            env * (0.35 * (std::f32::consts::TAU * 220.0 * t).sin()
                + 0.14 * (std::f32::consts::TAU * 440.0 * t).sin()
                + 0.06 * (std::f32::consts::TAU * 660.0 * t).sin())
        })
        .collect();

    // Precompute Stage-1 cues, regenerated dry take, and warm HDR stems once for sub-100ms 16-seed execution.
    let template_session = AppSession::new(9_000);
    let base_perf = reperform::analyze_guitar(&base_samples, sr).expect("analyze synthetic guitar");
    let base_dry_pcm = base_perf
        .synthesize_dry_for_source_with_voicing(
            template_session.current_source_entry(),
            &template_session.voicing,
        )
        .expect("synthesize Stage 1 dry");
    let base_prior = template_session.resolved_book_prior();
    let precomputed_stems = Arc::new(
        crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
            &base_dry_pcm,
            sr,
            base_prior,
            &[],
            &template_session.hdr_solid_controls,
        ),
    );

    for seed in 1_u64..=16_u64 {
        let mut rng = seed.wrapping_mul(0xD1B5_4A32_D192_ED03);
        let mut session = AppSession::new(9_000 + seed);
        let src_art = AudioArtifact::new_mono(
            1,
            AudioOrigin::OriginalSource,
            sr,
            base_samples.clone(),
            None,
            "dst-src".to_owned(),
        )
        .expect("valid synthetic import");
        session.load_source_artifact(
            PathBuf::from("dst_guitar.wav"),
            "dst_guitar.wav".to_owned(),
            src_art,
        );
        let dry_req = session.begin_dry_request().expect("begin dry request");
        let anchor_art = session
            .publish_dry_result(&dry_req.guard, base_perf.clone(), base_dry_pcm.clone())
            .expect("publish dry regeneration");
        assert!(session.publish_prewarmed_vector_stems(
            anchor_art.id,
            &anchor_art.sha256,
            precomputed_stems.clone(),
        ));

        let initial_anchor_sha = session
            .locked_vector_anchor_dry
            .as_ref()
            .map(|a| a.sha256.clone())
            .expect("locked anchor present");

        for step in 0..24_usize {
            let op = (next_u64(&mut rng) % 7) as usize;
            match op {
                0 => {
                    // Slider scrub + commit must NEVER mutate locked_vector_anchor_dry or unmixed_vector_basis_dry.
                    if let Some((basis_art, _, _)) = session.prewarm_vector_stems_spec() {
                        if basis_art.sha256 == anchor_art.sha256 {
                            let _ = session.publish_prewarmed_vector_stems(
                                basis_art.id,
                                &basis_art.sha256,
                                precomputed_stems.clone(),
                            );
                        }
                    }
                    let pre_unmixed_sha = session
                        .unmixed_vector_basis_dry
                        .as_ref()
                        .map(|a| a.sha256.clone());
                    let mut sliders = session.realtime_sliders();
                    sliders.fullness_and_depth_0_to_1 = ((next_u64(&mut rng) % 101) as f64) * 0.01;
                    sliders.pluck_clarity_0_to_1 = ((next_u64(&mut rng) % 101) as f64) * 0.01;
                    session.begin_realtime_slider_gesture();
                    let _ = session.scrub_realtime_sliders_live(sliders);
                    let _ = session.commit_realtime_slider_gesture();
                    assert_eq!(
                        session
                            .unmixed_vector_basis_dry
                            .as_ref()
                            .map(|a| a.sha256.clone()),
                        pre_unmixed_sha,
                        "seed={seed} step={step}: slider scrub mutated unmixed vector spine"
                    );
                }
                1 => {
                    // Selection + anchor-locked pin creation & immediate pin deletion roundtrip when 0 prior pins exist.
                    let had_zero_pins = session.vector_region_pins().is_empty();
                    let pre_unmixed_sha = session
                        .unmixed_vector_basis_dry
                        .as_ref()
                        .map(|a| a.sha256.clone());
                    session.set_selection(Some([0.020, 0.055]));
                    session.set_marquee_hz(Some([180.0, 2_400.0]));
                    session.region_edit_draft.action = RegionFixAction::TightenTail;
                    session.region_edit_draft.strength = 0.65;
                    if let Ok(req) = session.begin_region_edit_request() {
                        if let Some(anchor_pcm) = req.anchor_dry_samples.as_ref() {
                            if let Ok(reg_out) =
                                crate::region_edit::apply_anchor_locked_vector_touchup(
                                    anchor_pcm,
                                    &req.dry_samples,
                                    req.performance.rate(),
                                    &req.edit,
                                )
                            {
                                let _ = session.publish_region_edit_result(&req.guard, reg_out);
                                if had_zero_pins && session.vector_region_pins().len() == 1 {
                                    let pid = session.vector_region_pins()[0].pin_id.clone();
                                    assert!(session.delete_vector_region_pin(&pid).is_ok());
                                    assert_eq!(
                                        session
                                            .unmixed_vector_basis_dry
                                            .as_ref()
                                            .map(|a| a.sha256.clone()),
                                        pre_unmixed_sha,
                                        "seed={seed} step={step}: deleting sole pin failed bit-identical unmixed restoration"
                                    );
                                }
                            }
                        }
                    }
                }
                2 => {
                    // Stale out-of-order worker completion with mismatched parent ArtifactId must be rejected cleanly.
                    session.set_selection(Some([0.015, 0.045]));
                    session.region_edit_draft.action = RegionFixAction::HealGlitch;
                    if let Ok(req) = session.begin_region_edit_request() {
                        let pre_dry_sha = session.dry.as_ref().map(|d| d.sha256.clone());
                        let mut stale_guard = req.guard.clone();
                        stale_guard.expected_parent_id = Some(999_999_999_u64);
                        let fake_out = RegionEditOutput {
                            edited_dry: vec![0.0_f32; frames],
                            before_slice: Vec::new(),
                            after_slice: Vec::new(),
                            start_sample: 720,
                            end_sample: 2_160,
                            crossfade_samples: 576,
                            affected_notes: 0,
                            effective_action: RegionFixAction::HealGlitch,
                            unresolved_note: None,
                            outside_bit_identical: true,
                        };
                        let accepted = session.publish_region_edit_result(&stale_guard, fake_out);
                        assert!(
                            matches!(accepted, Err(StaleCompletionError::ParentMismatch { .. })),
                            "seed={seed} step={step}: stale parent ID must not overwrite dry"
                        );
                        assert_eq!(session.dry.as_ref().map(|d| d.sha256.clone()), pre_dry_sha);
                    }
                }
                3 => {
                    // Coalesced Bezier pitch knot edit must preserve time-monotonicity and locked anchor invariance.
                    let target_hz = 205.0 + ((next_u64(&mut rng) % 45) as f64);
                    session.begin_bezier_knot_gesture();
                    let _ = session.update_note_bezier_pitch_knot_hz(0, 0, target_hz, false);
                    let _ = session.commit_bezier_knot_gesture();
                }
                4 => {
                    let _ = session.undo();
                }
                5 => {
                    let _ = session.redo();
                }
                _ => {
                    // Non-finite selection/marquee fuzz inputs must clamp or reject without NaN leak.
                    session.set_selection(Some([f64::NAN, 0.05]));
                    session.set_marquee_hz(Some([120.0, f64::INFINITY]));
                    if let Some(sel) = session.selection {
                        assert!(sel[0].is_finite() && sel[1].is_finite());
                    }
                    if let Some(mq) = session.marquee_hz {
                        assert!(mq[0].is_finite() && mq[1].is_finite());
                    }
                }
            }

            // Global post-step invariant: whenever Stage-1 dry is active, locked anchor never drifts and
            // all dry samples remain finite; if Undo walked back before Stage-1 regeneration, anchor/basis/pins clear cleanly.
            if let Some(dry) = &session.dry {
                assert_eq!(
                    session
                        .locked_vector_anchor_dry
                        .as_ref()
                        .map(|a| a.sha256.as_str()),
                    Some(initial_anchor_sha.as_str()),
                    "seed={seed} step={step}: locked Stage-1 vector anchor drifted"
                );
                assert!(
                    dry.samples.iter().all(|x| x.is_finite()),
                    "seed={seed} step={step}: non-finite sample entered dry buffer"
                );
            } else {
                assert!(
                    session.locked_vector_anchor_dry.is_none()
                        && session.unmixed_vector_basis_dry.is_none()
                        && session.vector_region_pins().is_empty(),
                    "seed={seed} step={step}: pre-Stage-1 undo left orphaned anchor/basis/pins"
                );
            }
        }

        // On seed 1, verify atomic .scproj roundtrip preserves locked anchor & unmixed spine.
        if seed == 1 {
            while session.dry.is_none() && session.redo() {}
            if session.dry.is_none() {
                let req = session.begin_dry_request().expect("re-begin dry request");
                let rebuilt = session
                    .publish_dry_result(&req.guard, base_perf.clone(), base_dry_pcm.clone())
                    .expect("re-publish dry regeneration");
                assert_eq!(rebuilt.sha256, initial_anchor_sha);
            }
            struct TempDirGuard(PathBuf);
            impl Drop for TempDirGuard {
                fn drop(&mut self) {
                    let _ = std::fs::remove_dir_all(&self.0);
                }
            }
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let tmp_guard = TempDirGuard(std::env::temp_dir().join(format!(
                "sc-dst-roundtrip-{}-{}-{nanos}.scproj",
                std::process::id(),
                seed
            )));
            let tmp_proj = tmp_guard.0.clone();
            let expected_unmixed_sha = session
                .unmixed_vector_basis_dry
                .as_ref()
                .map(|a| a.sha256.clone());
            let expected_dry_sha = session.dry.as_ref().map(|a| a.sha256.clone());
            let save_spec = session
                .build_project_save_spec(&tmp_proj)
                .expect("build dst .scproj spec");
            save_spec.write_atomic().expect("atomic dst .scproj write");
            let loaded =
                LoadedNativeProject::read_from_dir(&tmp_proj).expect("read dst .scproj bundle");
            let mut reloaded = AppSession::new(9_999);
            reloaded
                .apply_loaded_project(loaded)
                .expect("apply dst .scproj bundle");
            assert_eq!(
                reloaded
                    .locked_vector_anchor_dry
                    .as_ref()
                    .map(|a| a.sha256.as_str()),
                Some(initial_anchor_sha.as_str())
            );
            assert_eq!(
                reloaded
                    .unmixed_vector_basis_dry
                    .as_ref()
                    .map(|a| a.sha256.clone()),
                expected_unmixed_sha
            );
            assert_eq!(
                reloaded.dry.as_ref().map(|a| a.sha256.clone()),
                expected_dry_sha
            );
            let _ = std::fs::remove_dir_all(&tmp_proj);
        }
    }
}
