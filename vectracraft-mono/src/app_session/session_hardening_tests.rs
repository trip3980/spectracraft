// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Session hardening, roundtrip, DST, and Wave 2 regression tests.
use super::*;
use crate::pipeline::PluginId;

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
        right_samples: None,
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

    let extreme = apply_zero_phase_rbj_bandpass(
        &[f32::MAX, -f32::MAX, 1.0e-30, 0.0, 0.0],
        48_000,
        200.0,
        800.0,
    );
    assert!(extreme
        .iter()
        .all(|&v| v.is_finite() && (v == 0.0 || f64::from(v).abs() >= 1.0e-15)));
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

#[test]
fn wave2_session_controls_candidate_preview_history_budget_and_orphan_capture_guards() {
    // 1. Non-finite pin overlap returns false cleanly.
    let nan_pin = VectorRegionPin {
        pin_id: "p-nan".to_owned(),
        start_s: f64::NAN,
        end_s: 0.5,
        min_hz: Some(100.0),
        max_hz: Some(500.0),
        action: RegionFixAction::HealGlitch,
        pass_step: 1,
        strength: 0.5,
    };
    assert!(!region_pin_overlaps_60pct(
        &nan_pin,
        0.0,
        0.5,
        Some(100.0),
        Some(500.0)
    ));

    // 2. Oversized single snapshot evicts past[0] strictly under max_audio_bytes.
    let mut session = AppSession::new(701);
    let art = AudioArtifact::new_mono(
        1,
        AudioOrigin::OriginalSource,
        48_000,
        vec![0.1_f32; 4_800],
        None,
        "src".to_owned(),
    )
    .unwrap();
    session.load_source_artifact(PathBuf::from("src.wav"), "src.wav".to_owned(), art);
    let dry_art = AudioArtifact::new_mono(
        2,
        AudioOrigin::Stage1Dry,
        48_000,
        vec![0.2_f32; 4_800],
        Some(1),
        "dry".to_owned(),
    )
    .unwrap();
    let mut history = SessionHistory {
        past: Vec::new(),
        future: Vec::new(),
        max_depth: 8,
        max_unique_dry: 4,
        max_audio_bytes: 1_024,
    };
    session.dry = Some(Arc::new(dry_art.clone()));
    history.push(session.snapshot());
    assert!(
        history.past.is_empty(),
        "single snapshot exceeding max_audio_bytes must be evicted"
    );

    // 3. Staging synthetic Equal-Depth preview without analyzed performance leaves existing_evidence None.
    let mut fresh = AppSession::new(702);
    let src2 = AudioArtifact::new_mono(
        1,
        AudioOrigin::OriginalSource,
        48_000,
        vec![0.15_f32; 4_800],
        None,
        "src2".to_owned(),
    )
    .unwrap();
    fresh.load_source_artifact(PathBuf::from("src2.wav"), "src2.wav".to_owned(), src2);
    let eq_art = AudioArtifact::new_mono(
        2,
        AudioOrigin::Stage1Dry,
        48_000,
        vec![0.15_f32; 4_800],
        Some(1),
        "eq".to_owned(),
    )
    .unwrap();
    fresh.stage_equal_depth_candidate_preview(eq_art);
    let cand_spec = fresh.begin_candidate_preview_request().unwrap();
    assert!(cand_spec.existing_evidence.is_none());

    // 4. Unvalidated setters sanitize and clamp finite bounds.
    fresh.set_voicing(VoicingControls {
        profile_guidance_strength: f64::NAN,
        noise_reduction_override: Some(f64::INFINITY),
        smooth_hf_override: Some(2.5),
        ..Default::default()
    });
    assert_eq!(fresh.voicing.profile_guidance_strength, 0.0);
    assert_eq!(fresh.voicing.noise_reduction_override, None);
    assert_eq!(fresh.voicing.smooth_hf_override, Some(1.0));

    fresh.set_plugin_slot(PluginSlotConfig {
        enabled: true,
        plugin_id: PluginId::PhaseLimiter,
        eq_low_db: f64::NAN,
        eq_high_db: 99.0,
        amount: f64::INFINITY,
        ceiling_dbfs: 12.0,
    });
    assert_eq!(fresh.plugin_slot.eq_low_db, 0.0);
    assert_eq!(fresh.plugin_slot.eq_high_db, 6.0);
    assert_eq!(fresh.plugin_slot.amount, 0.45);
    assert_eq!(fresh.plugin_slot.ceiling_dbfs, -0.1);

    let mut bad_draft = fresh.region_edit_draft.clone();
    bad_draft.id = "bad\x07id".to_owned();
    bad_draft.strength = f64::INFINITY;
    bad_draft.crossfade_ms = f64::NAN;
    fresh.set_region_edit_draft(bad_draft);
    assert_eq!(fresh.region_edit_draft.id, "badid");
    assert_eq!(fresh.region_edit_draft.strength, 0.5);
    assert_eq!(fresh.region_edit_draft.crossfade_ms, 12.0);

    // 5. Preset validators reject control-char pin IDs and apply_preset_file clears mismatched pins.
    let mut bad_preset = fresh.build_preset_file();
    bad_preset.vector_region_pins = vec![VectorRegionPin {
        pin_id: "pin\n1".to_owned(),
        start_s: 0.0,
        end_s: 0.1,
        min_hz: None,
        max_hz: None,
        action: RegionFixAction::HealGlitch,
        pass_step: 1,
        strength: 0.5,
    }];
    assert!(fresh.apply_preset_file(bad_preset).is_err());

    fresh.vector_region_pins = vec![VectorRegionPin {
        pin_id: "stale-pin".to_owned(),
        start_s: 0.0,
        end_s: 0.1,
        min_hz: None,
        max_hz: None,
        action: RegionFixAction::HealGlitch,
        pass_step: 1,
        strength: 0.5,
    }];
    let mut mismatched_preset = fresh.build_preset_file();
    mismatched_preset.dry_sha256 = Some("0".repeat(64));
    mismatched_preset.vector_region_pins.clear();
    fresh.apply_preset_file(mismatched_preset).unwrap();
    assert!(fresh.vector_region_pins.is_empty());

    // 6. LoadedNativeProject::read_from_dir rejects orphan capture.wav without dry.wav.
    let tmp_dir = std::env::temp_dir().join(format!(
        "sc-orphan-cap-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let src_wav_samples = vec![0.1_f32; 4_800];
    let cap_wav_samples = vec![0.1_f32; 800];
    crate::write_wav(48_000, &src_wav_samples, &tmp_dir.join("source.wav")).unwrap();
    crate::write_wav(8_000, &cap_wav_samples, &tmp_dir.join("capture.wav")).unwrap();
    let (loaded_src, _) = load_validated_wav_artifact(&tmp_dir.join("source.wav"), 1).unwrap();
    let (loaded_cap, _) = load_validated_wav_artifact(&tmp_dir.join("capture.wav"), 3).unwrap();
    let mut preset = fresh.build_preset_file();
    preset.kind = SaveKind::FullSession;
    let manifest = NativeProjectManifest {
        version: 2,
        kind: SaveKind::FullSession,
        source_name: "source.wav".to_owned(),
        original_source_path: None,
        source_sample_rate: 48_000,
        source_pcm_sha256: loaded_src.sha256,
        dry_origin: None,
        dry_pcm_sha256: None,
        locked_anchor_dry_pcm_sha256: None,
        unmixed_vector_basis_dry_pcm_sha256: None,
        dry_excerpt_span: None,
        dry_producing_source_id: None,
        dry_producing_voicing: None,
        evidence_sha256: None,
        render_instructions_sha256: None,
        evidence_capability: None,
        capture_pcm_sha256: Some(loaded_cap.sha256),
        capture_stale: false,
        capture_producing_config: None,
        capture_summary: None,
        preset,
    };
    std::fs::write(
        tmp_dir.join("project.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    assert!(LoadedNativeProject::read_from_dir(&tmp_dir).is_err());
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn u64_max_pin_id_resolves_next_touchup_pin_without_infinite_loop() {
    let mut session = AppSession::new(903);
    session.vector_region_pins.push(VectorRegionPin {
        pin_id: "pin-18446744073709551615".to_owned(),
        start_s: 0.05,
        end_s: 0.15,
        min_hz: None,
        max_hz: None,
        action: RegionFixAction::TightenTail,
        pass_step: 1,
        strength: 0.5,
    });
    session.set_selection(Some([0.30, 0.45]));
    session.region_edit_draft.action = RegionFixAction::TightenTail;
    assert_eq!(session.next_touchup_pass_step(), 1);
    let (resolved, matched_idx) = session.resolved_region_edit_for_request();
    assert!(matched_idx.is_none());
    assert_eq!(resolved.id, "pin-1");
    assert_ne!(resolved.id, "pin-18446744073709551615");
}

#[test]
fn delete_vector_region_pin_restores_384khz_true_stereo_span_accurately() {
    let mut session = AppSession::new(191);
    let rate = 384_000_u32;
    // 0.50 s at 384 kHz = 192,000 frames; pin spans [0.20, 0.40] s = [76,800..153,600].
    let frames = 192_000_usize;
    let anchor_l = vec![0.25_f32; frames];
    let anchor_r = vec![-0.35_f32; frames];
    let anchor_id = session.allocate_artifact_id();
    let anchor = Arc::new(
        AudioArtifact::new_stereo(
            anchor_id,
            AudioOrigin::Stage1Dry,
            rate,
            anchor_l.clone(),
            anchor_r.clone(),
            None,
            "anchor-384k-stereo".to_owned(),
        )
        .expect("384 kHz stereo anchor"),
    );

    let mut edited_l = anchor_l.clone();
    let mut edited_r = anchor_r.clone();
    for k in 76_800..153_600 {
        edited_l[k] = 0.80;
        edited_r[k] = -0.80;
    }
    let edited_id = session.allocate_artifact_id();
    let edited = Arc::new(
        AudioArtifact::new_stereo(
            edited_id,
            AudioOrigin::Stage2SurgicalDry,
            rate,
            edited_l,
            edited_r,
            Some(anchor_id),
            "edited-384k-stereo".to_owned(),
        )
        .expect("384 kHz stereo edited"),
    );

    session.locked_vector_anchor_dry = Some(anchor);
    session.unmixed_vector_basis_dry = Some(edited.clone());
    session.dry = Some(edited);
    session.vector_region_pins.push(VectorRegionPin {
        pin_id: "pin-1".to_owned(),
        start_s: 0.20,
        end_s: 0.40,
        min_hz: None,
        max_hz: None,
        action: RegionFixAction::TightenTail,
        pass_step: 1,
        strength: 0.6,
    });

    let restored = session
        .delete_vector_region_pin("pin-1")
        .expect("delete 384 kHz stereo pin");
    assert_eq!(restored.sample_rate, 384_000);
    assert!(restored.is_true_stereo());
    assert_eq!(restored.samples.as_ref(), anchor_l.as_slice());
    assert_eq!(restored.right_samples.as_deref(), Some(anchor_r.as_slice()));
}
