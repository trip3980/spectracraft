// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Out-of-line unit tests for `vectracraft-mono` root API, WAV validation, and Volume V contracts.

use super::*;

#[test]
fn independent_tone_matches_level_and_varies_with_synthesis_seed() {
    let rate = 48000;
    let x: Vec<_> = (0..rate / 4)
        .map(|i| (0.2 * (TAU * 440. * i as f64 / rate as f64).sin()) as f32)
        .collect();
    let m = analyze(&x, rate).unwrap();
    let y = synthesize(&m, 12345).unwrap();
    assert_eq!(y, synthesize(&m, 12345).unwrap());
    assert_ne!(y, synthesize(&m, 6789).unwrap());
    assert_eq!(x.len(), y.len());
    let rms = |a: &[f32]| (a.iter().map(|x| x * x).sum::<f32>() / a.len() as f32).sqrt();
    let a = rms(&y[2400..9600]);
    assert!((a / rms(&x[2400..9600]) - 1.).abs() < 0.08, "{a}");
    let crossings = y[2400..9600]
        .windows(2)
        .filter(|p| p[0] <= 0. && p[1] > 0.)
        .count();
    assert!((65..=67).contains(&crossings), "{crossings}");
}

#[test]
fn quieter_evidenced_partial_continues_without_birthing_or_bridging_silence() {
    let rate = 48_000;
    let x: Vec<_> = (0..rate * 2)
        .map(|i| {
            let t = i as f64 / rate as f64;
            if (1.1..1.5).contains(&t) {
                return 0.0;
            }
            let level = if (0.3..0.7).contains(&t) {
                0.012
            } else {
                0.003
            };
            let elapsed = if t < 1.5 { t } else { t - 1.5 };
            let fade = 0.5 - 0.5 * (std::f64::consts::PI * (elapsed / 0.08).clamp(0.0, 1.0)).cos();
            (fade * (0.55 * (TAU * 1_000. * t).sin() + level * (TAU * 3_000. * t).sin())) as f32
        })
        .collect();
    let m = analyze(&x, rate).unwrap();
    let slot = |t: f64| {
        m.partials[(t * rate as f64 / m.hop as f64).round() as usize]
            .iter()
            .position(|p| (p.hz - 3_000.).abs() < 10.)
    };
    assert_eq!(slot(0.15), None);
    assert!(slot(0.55).is_some());
    assert_eq!(slot(0.55), slot(0.95));
    assert_eq!(slot(1.3), None);
    assert_eq!(slot(1.8), None);
    let y = synthesize(&m, 12345).unwrap();
    assert!(y[57_600..67_200].iter().all(|&v| v == 0.0));
}

#[test]
fn texture_model_adds_seeded_sound_and_keeps_silence() {
    let x = vec![0.; 9600];
    let mut m = analyze_with_texture(&x, 48000, true).unwrap();
    assert!(m.texture.iter().flatten().all(|&v| v == 0.));
    assert_eq!(synthesize(&m, 1).unwrap(), x);
    for row in &mut m.texture {
        row[5] = 1.0;
    }
    let a = synthesize(&m, 1).unwrap();
    assert_eq!(a, synthesize(&m, 1).unwrap());
    assert_ne!(a, synthesize(&m, 2).unwrap());
    assert!(a.iter().all(|v| v.is_finite()));
    assert!(a.iter().any(|&v| v.abs() > 0.001));
}

#[test]
fn silence_stays_silent_and_malformed_inputs_fail() {
    let x = vec![0.; 997];
    let mut m = analyze(&x, 44100).unwrap();
    assert_eq!(synthesize(&m, 9).unwrap(), x);
    m.hop = 0;
    assert!(synthesize(&m, 9).is_err());
    assert!(analyze(&[f32::NAN], 48000).is_err());
    assert!(analyze(&[0.], 200).is_err());
}

#[test]
fn validate_wav_spec_rejects_bad_bit_depths_supports_384k_and_caps_initial_allocation() {
    let bad_zero = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 0,
        sample_format: hound::SampleFormat::Int,
    };
    assert!(validate_wav_spec(bad_zero, 48_000, 30, true).is_err());

    let bad_float = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 64,
        sample_format: hound::SampleFormat::Float,
    };
    assert!(validate_wav_spec(bad_float, 48_000, 30, true).is_err());

    let valid_long = hound::WavSpec {
        channels: 2,
        sample_rate: 96_000,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    assert_eq!(
        validate_wav_spec(valid_long, 96_000 * 600, 600, true).unwrap(),
        960_000
    );
    assert!(validate_wav_spec(valid_long, 96_000 * 601, 600, true).is_err());

    let valid_384k = hound::WavSpec {
        channels: 1,
        sample_rate: 384_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    assert!(valid_rate(192_000));
    assert!(valid_rate(384_000));
    assert!(!valid_rate(384_001));
    assert_eq!(
        validate_wav_spec(valid_384k, 384_000 * 2, 30, false).unwrap(),
        384_000 * 2
    );
}

#[test]
fn write_wav_preserves_float32_samples_atomically_without_auto_normalization() {
    struct TempDirGuard(std::path::PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let seq = WAV_TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir_guard = TempDirGuard(std::env::temp_dir().join(format!(
        "vectracraft-lib-wav-test-{}-{nanos}-{seq}",
        std::process::id()
    )));
    let dir = &dir_guard.0;
    let _ = std::fs::create_dir_all(dir);
    let raw_path = dir.join("exact-float32.wav");
    let norm_path = dir.join("normalized-float32.wav");
    let _ = std::fs::remove_file(&raw_path);
    let _ = std::fs::remove_file(&norm_path);

    let samples = vec![0.0_f32, 0.95, -0.98, 1.02, -0.50, 0.25];
    let gain = write_wav(48_000, &samples, &raw_path).unwrap();
    assert_eq!(gain, 1.0, "ordinary float32 write_wav must not rescale");

    let mut reader = hound::WavReader::open(&raw_path).unwrap();
    let read_back: Vec<f32> = reader.samples::<f32>().map(|s| s.unwrap()).collect();
    assert_eq!(
        read_back, samples,
        "written float32 samples must match input bit-for-bit"
    );

    assert!(
        write_wav(48_000, &samples, &raw_path).is_err(),
        "write_wav must refuse to overwrite an existing WAV"
    );

    let norm_gain = write_wav_normalized(48_000, &samples, &norm_path, 0.89).unwrap();
    assert!(norm_gain < 1.0);
    let mut norm_reader = hound::WavReader::open(&norm_path).unwrap();
    let norm_peak = norm_reader
        .samples::<f32>()
        .map(|s| s.unwrap().abs())
        .fold(0.0_f32, f32::max);
    assert!(
        (norm_peak - 0.89).abs() < 1e-4,
        "expected 0.89 peak, got {norm_peak}"
    );

    let sub_path = dir.join("subnormal-normalized.wav");
    write_wav_normalized(48_000, &[2.0_f32, 1.5e-38_f32], &sub_path, 0.5).unwrap();
    let mut sub_reader = hound::WavReader::open(&sub_path).unwrap();
    let sub_samples: Vec<f32> = sub_reader.samples::<f32>().map(|s| s.unwrap()).collect();
    assert_eq!(sub_samples, vec![0.5_f32, 0.0_f32]);
}

#[test]
fn reexported_continuation_matches_qa_continuation_score() {
    let rate = 44_100_u32;
    let x: Vec<f32> = (0..rate)
        .map(|i| {
            let t = f64::from(i) / f64::from(rate);
            let env = if t >= 0.5 {
                (-(t - 0.5) / 0.045).exp()
            } else {
                1.0
            };
            (env * (0.12 * (TAU * 560.0 * t).sin() + 0.07 * (TAU * 1110.0 * t + 0.2).cos())) as f32
        })
        .collect();
    let cut = (0.58 * f64::from(rate)) as usize;
    let modes = continuation::extract(&x[..cut], rate).unwrap();
    let a = continuation::generate(&modes, rate, 0.12, 714, true).unwrap();
    let score = crate::qa::continuation_score(&x[cut..cut + a.len()], &a, rate).unwrap();
    assert!(
        score["magnitude_error_relative_to_silence_db"]
            .as_f64()
            .unwrap()
            < -20.0
    );
}

#[test]
fn reexported_region_edit_modifies_only_bounds_and_supports_solo_voice() {
    use crate::region_edit::{apply_dry_region_edit, DryRegionEdit, RegionFixAction};
    use crate::reperform::{Note, Performance, Shape, VoicingControls};
    use crate::studio_catalog::source_catalog;

    let sources = source_catalog();
    let cello = sources.iter().find(|s| s.name == "Cello").unwrap();
    let rate = 48_000_u32;
    let frames = 101_usize;
    let wobbly_hz: Vec<f64> = (0..frames)
        .map(|i| 220.0 * if i.is_multiple_of(2) { 1.015 } else { 0.985 })
        .collect();
    let perf = Performance {
        rate,
        samples: (rate as usize) * 2,
        hop_s: 0.005,
        notes: vec![
            Note {
                string_id: None,
                re_picks: None,
                start: 0.10,
                end: 0.60,
                hz: wobbly_hz,
                level_steps: vec![0.35; frames],
                _accent: None,
                shape: Shape::default(),
            },
            Note {
                string_id: None,
                re_picks: None,
                start: 1.10,
                end: 1.60,
                hz: vec![330.0; frames],
                level_steps: vec![0.35; frames],
                _accent: None,
                shape: Shape::default(),
            },
        ],
        frame_evidence: vec![],
        voice_track: None,
        analysis_capability: None,
    };
    let base_voicing = VoicingControls::default();
    let cached_dry = perf
        .synthesize_dry_for_source_with_voicing(cello, &base_voicing)
        .unwrap();
    let edit = DryRegionEdit {
        id: "r1".into(),
        kind: "marquee".into(),
        start_s: 0.08,
        end_s: 0.64,
        min_hz: Some(150.0),
        max_hz: Some(1200.0),
        note: "straighten pitch wobble".into(),
        action: RegionFixAction::Straighten,
        strength: 0.75,
        crossfade_ms: 12.0,
        pass_step: 1,
        target_partial_index: None,
    };
    let out = apply_dry_region_edit(&cached_dry, &perf, cello, &base_voicing, &edit).unwrap();
    assert!(out.outside_bit_identical);
    assert_eq!(out.affected_notes, 1);
    assert_ne!(out.before_slice, out.after_slice);
    let n1_a = (1.10 * rate as f64) as usize;
    let n1_b = (1.60 * rate as f64) as usize;
    assert_eq!(out.edited_dry[n1_a..n1_b], cached_dry[n1_a..n1_b]);
}

#[test]
fn reexported_vx_instruments_custom_catalog_and_shape_integration() {
    use crate::acoustic_math::analyze_studio_rig;
    use crate::reference_profiles::estimate_signal_character;
    use crate::reperform::{Note, Performance, Shape};
    use crate::shape_profile::extract_reference_shape;
    use crate::studio_catalog::{
        mic_catalog, parse_source_catalog_json, source_catalog, surface_catalog, SourceRegenKind,
        StudioRig,
    };

    let custom_json = r#"{
        "sources": [
            {
                "id": "custom_hurdy_gurdy",
                "name": "Hurdy-Gurdy (Custom Entry)",
                "category": "Instrument",
                "family": "Strings — Wheel Bowed",
                "symbol": "bowed",
                "synthesis_model_hint": "bowed",
                "published_range_hz": [196, 1046],
                "spectral_regions": {
                    "body_warmth_hz": [180, 420],
                    "presence_attack_hz": [1400, 3200],
                    "air_high_hz": null,
                    "formants_and_resonances_note": "Wheel-bowed drone & chanter; upper air peak intentionally omitted."
                },
                "source_references": ["User custom capture-reference entry"],
                "uncertainties": ["Air band missing in reference data — left null without invention."]
            }
        ]
    }"#;
    let parsed = parse_source_catalog_json(custom_json).unwrap();
    assert_eq!(parsed[0].regen_model.family_kind, SourceRegenKind::BowedLow);

    let perf = Performance {
        rate: 48_000,
        samples: 24_000,
        hop_s: 0.005,
        notes: vec![Note {
            string_id: None,
            re_picks: None,
            start: 0.05,
            end: 0.40,
            hz: vec![293.66; 71],
            level_steps: vec![0.35; 71],
            _accent: None,
            shape: Shape::default(),
        }],
        frame_evidence: vec![],
        voice_track: None,
        analysis_capability: None,
    };
    let dry = perf.synthesize_dry_for_source(&parsed[0]).unwrap();
    assert_eq!(dry.len(), 24_000);
    assert!(dry.iter().any(|&v| v.abs() > 0.01));

    let character = estimate_signal_character(&dry, 48_000, &perf, &[0.0; 6], 0.0);
    assert!(!character.confidence.is_empty() && character.crest_factor_db.is_finite());
    let shape = extract_reference_shape(&dry, 48_000, &perf, Some(&parsed[0])).unwrap();
    assert_eq!(shape.pitch_trajectory.out_of_published_range_notes, 0);

    let rig = StudioRig::default();
    let report = analyze_studio_rig(&rig, &source_catalog(), &mic_catalog(), &surface_catalog());
    assert!(report.speed_of_sound_mps > 300.0);
}

#[cfg(feature = "multi-codec")]
mod gpui_volume_v_contract_tests {
    use std::fs;
    use std::path::PathBuf;

    use crate::codec_and_library_autodiscovery::{
        approve_all_pending_libraries, default_platform_host_codec_roots,
        default_platform_sample_library_roots, discover_universal_codec_inventory,
        ingest_opted_in_libraries_into_catalog, save_discovery_state_ledger_atomic,
        scan_codecs_and_sample_libraries_fast, set_library_opt_in_decision,
        AutoDiscoveryScanConfig, DiscoveryPassSummary, DiscoveryStateLedger, LibraryOptInDecision,
        LibraryOptInState, OptInIngestedSamplerCatalog, UniversalCodecInventory,
    };
    use crate::equal_depth_canvas::UniversalWav;
    use crate::ingest_intent_body_lift::{
        execute_idempotent_engineer_audio_import, measure_stereo_k_weighted_lufs,
        EngineerImportOptions, EngineerImportResult, PriorCodecSignalState, UserImportIntent,
    };
    use crate::ingest_router::IngestPolicy;
    use crate::non_destructive_batch_mirror::{
        lookup_mirrored_vector_for_source_file, lookup_vector_in_consolidated_vxpack_vault,
        run_non_destructive_batch_mirror, strip_hybrid_pockets_from_tree, BatchMirrorConfig,
        BatchMirrorRunReport, BatchOutputMode, StandaloneVectorExtension,
    };
    use crate::rosetta_204_signature_bank::{
        heal_stereo_with_rosetta_204_catalog, lookup_rosetta_204_index,
        match_top3_rosetta_204_signatures, materialize_rosetta_204_signature_bank,
        Rosetta204CatalogMatch, Rosetta204HealReport, Rosetta204SignatureBank,
    };
    use crate::vx_codec::{
        build_minimal_mp3_with_xing_vbr_frame0, build_minimal_riff_wav_16bit,
        build_multi_signal_codec_bundle, dial_carrier_between_source_and_lifted_body,
        embed_vcs1_in_mp3_id3v24, embed_vcs1_in_riff_wav, emit_decent_sampler_5layer_groups_xml,
        emit_sfz_5layer_regions, plan_idempotent_reimport,
        probe_and_decode_any_dual_codec_container, reconstruct_pre_heal_source_from_patches,
        split_stereo_zone_into_4band_and_transient_layers,
        stream_splice_full_song_transducer_bands, CodecImportIntentTag, DecodedVcs1Pocket,
        DualCodecContainerKind, MultiSignalCodecBundle, SamplerSplitLayerSet, TransducerBand,
        UnifiedZoneSpec, FULL_SONG_STREAM_CHUNK_FRAMES, SIG_DROPOUT_HOLES_BRIDGED,
        SIG_UPWARD_BODY_LIFT_APPLIED,
    };

    #[test]
    fn gpui_volume_v_and_shadow_mirror_api_contract_roundtrip() {
        let base_dir: PathBuf =
            std::env::temp_dir().join(format!("sc_gpui_vol_v_contract_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base_dir);
        let src_root = base_dir.join("Source_Master");
        let mirror_root = base_dir.join("Shadow_Mirror");
        let vault_path = base_dir.join("Vault_Out/Consolidated.vxpack");
        let hybrid_copy_root = base_dir.join("Hybrid_Copy");
        let lib_scan_root = base_dir.join("Sample_Libraries/Acoustic_Guitar");
        let ledger_path = base_dir.join("discovery_ledger.json");

        fs::create_dir_all(src_root.join("Keys")).unwrap();
        fs::create_dir_all(&lib_scan_root).unwrap();

        let sr = 44_100_u32;
        let frames = 4_096_usize;
        let mut stereo_i16 = Vec::with_capacity(frames * 2);
        let mut raw_left_f64 = Vec::with_capacity(frames);
        let mut raw_right_f64 = Vec::with_capacity(frames);
        for n in 0..frames {
            let t = (n as f64) / f64::from(sr);
            let env = if n < 512 { 0.72 } else { 0.08 };
            let val = env
                * (0.65 * (std::f64::consts::TAU * 220.0 * t).sin()
                    + 0.25 * (std::f64::consts::TAU * 660.0 * t).sin());
            raw_left_f64.push(val);
            raw_right_f64.push(val * 0.96);
            let q = (val * 32_767.0).round().clamp(-32_767.0, 32_767.0) as i16;
            stereo_i16.push(q);
            stereo_i16.push(q);
        }

        let wav_fixture = build_minimal_riff_wav_16bit(&stereo_i16, sr, 2);
        let mp3_fixture = build_minimal_mp3_with_xing_vbr_frame0(4);
        let wav_src_path = src_root.join("Keys/Grand_C4.wav");
        let mp3_src_path = src_root.join("Keys/Preview_Take.mp3");
        fs::write(&wav_src_path, &wav_fixture).unwrap();
        fs::write(&mp3_src_path, &mp3_fixture).unwrap();

        let sfz_path = lib_scan_root.join("concert_guitar.sfz");
        let sample_in_lib = lib_scan_root.join("A3.wav");
        fs::write(&sample_in_lib, &wav_fixture).unwrap();
        fs::write(&sfz_path, b"<region> sample=A3.wav pitch_keycenter=57\n").unwrap();

        let bank: Rosetta204SignatureBank = materialize_rosetta_204_signature_bank();
        assert_eq!(bank.entries.len(), 204);

        let mut cfg =
            BatchMirrorConfig::mirrored_folder_archival(src_root.clone(), mirror_root.clone());
        cfg.output_mode = BatchOutputMode::MirroredVectorFolder {
            mirror_root: mirror_root.clone(),
            extension: StandaloneVectorExtension::Vcs1,
        };
        let rep_mirror: BatchMirrorRunReport =
            run_non_destructive_batch_mirror(&cfg, Some(&bank)).unwrap();
        assert!(rep_mirror.newly_processed_files >= 1);
        let (mirrored_rec, mirrored_pocket) =
            lookup_mirrored_vector_for_source_file(&mirror_root, &wav_src_path).unwrap();
        assert_eq!(mirrored_rec.source_rel_path, "Keys/Grand_C4.wav");
        assert!(matches!(
            mirrored_pocket,
            DecodedVcs1Pocket::MultiSignalBundle(_)
        ));

        cfg.output_mode = BatchOutputMode::ConsolidatedVxpackVault {
            vault_path: vault_path.clone(),
        };
        let rep_vault = run_non_destructive_batch_mirror(&cfg, Some(&bank)).unwrap();
        assert!(rep_vault.newly_processed_files >= 1);
        let (vault_rec, _) = lookup_vector_in_consolidated_vxpack_vault(
            &vault_path,
            Some("Keys/Grand_C4.wav"),
            None,
        )
        .unwrap();
        assert_eq!(vault_rec.pcm24_crc32, mirrored_rec.pcm24_crc32);

        cfg.output_mode = BatchOutputMode::AtomicHybridContainerAttach {
            copy_output_root: Some(hybrid_copy_root.clone()),
        };
        let rep_hybrid = run_non_destructive_batch_mirror(&cfg, Some(&bank)).unwrap();
        assert!(rep_hybrid.newly_processed_files >= 1);
        let stripped_count = strip_hybrid_pockets_from_tree(&hybrid_copy_root).unwrap();
        assert!(stripped_count >= 1);
        assert_eq!(
            fs::read(hybrid_copy_root.join("Keys/Grand_C4.wav")).unwrap(),
            wav_fixture
        );
        if hybrid_copy_root.join("Keys/Preview_Take.mp3").exists() {
            assert_eq!(
                fs::read(hybrid_copy_root.join("Keys/Preview_Take.mp3")).unwrap(),
                mp3_fixture
            );
        }

        let mut ledger = DiscoveryStateLedger::default();
        let default_cfg = AutoDiscoveryScanConfig {
            library_roots: default_platform_sample_library_roots(),
            host_codec_roots: default_platform_host_codec_roots(),
            max_depth: 1,
            max_entries: 32,
            run_codec_self_tests: false,
        };
        let boot_inv: UniversalCodecInventory =
            discover_universal_codec_inventory(&default_cfg, &mut ledger);
        assert_eq!(boot_inv.native_codecs.len(), 24);

        let scan_cfg = AutoDiscoveryScanConfig {
            library_roots: Vec::from([base_dir.join("Sample_Libraries")]),
            host_codec_roots: Vec::new(),
            max_depth: 4,
            max_entries: 128,
            run_codec_self_tests: false,
        };
        let (_inv2, pass_summary): (UniversalCodecInventory, DiscoveryPassSummary) =
            scan_codecs_and_sample_libraries_fast(&scan_cfg, &mut ledger);
        assert!(pass_summary.pending_user_opt_in_count >= 1);
        let first_lib_id = ledger.libraries.keys().next().cloned().unwrap();
        let declined =
            set_library_opt_in_decision(&mut ledger, &first_lib_id, LibraryOptInDecision::Decline)
                .unwrap();
        assert_eq!(declined, LibraryOptInState::DeclinedByUser);
        let reset = set_library_opt_in_decision(
            &mut ledger,
            &first_lib_id,
            LibraryOptInDecision::ResetToPending,
        )
        .unwrap();
        assert_eq!(reset, LibraryOptInState::PendingUserOptIn);
        let approved_n = approve_all_pending_libraries(&mut ledger);
        assert!(approved_n >= 1);
        let catalog: OptInIngestedSamplerCatalog =
            ingest_opted_in_libraries_into_catalog(&mut ledger).unwrap();
        assert!(!catalog.entries.is_empty());
        save_discovery_state_ledger_atomic(&ledger_path, &ledger).unwrap();
        assert!(ledger_path.exists());

        let mut dropout_l = raw_left_f64.clone();
        let mut dropout_r = raw_right_f64.clone();
        for idx in 1_200..1_214 {
            dropout_l[idx] = 0.0;
            dropout_r[idx] = 0.0;
        }
        let univ = UniversalWav {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 24,
            format_tag: 1,
            sub_format: 1,
            ch_data: Vec::from([dropout_l.clone(), dropout_r.clone()]),
        };
        let archival_opts =
            EngineerImportOptions::with_upward_body_lift(UserImportIntent::SoloMicrophoneTake, 0.0);
        let archival_res: EngineerImportResult = execute_idempotent_engineer_audio_import(
            &univ,
            archival_opts,
            None,
            IngestPolicy::default(),
        );
        let lifted_opts = EngineerImportOptions::with_upward_body_lift(
            UserImportIntent::SoloMicrophoneTake,
            0.65,
        );
        let lifted_res: EngineerImportResult = execute_idempotent_engineer_audio_import(
            &univ,
            lifted_opts,
            Some(PriorCodecSignalState::default()),
            IngestPolicy::default(),
        );
        let measured_lufs = measure_stereo_k_weighted_lufs(
            &lifted_res.wav.ch_data[0],
            &lifted_res.wav.ch_data[1],
            sr,
        );
        assert!(measured_lufs.is_finite());
        assert!(lifted_res.output_lufs >= archival_res.input_lufs - 0.5);

        let raw_l_f32: Vec<f32> = dropout_l.iter().map(|&v| v as f32).collect();
        let raw_r_f32: Vec<f32> = dropout_r.iter().map(|&v| v as f32).collect();
        let healed_l_f32: Vec<f32> = lifted_res
            .healed_pre_lift_left
            .iter()
            .map(|&v| v as f32)
            .collect();
        let healed_r_f32: Vec<f32> = lifted_res
            .healed_pre_lift_right
            .iter()
            .map(|&v| v as f32)
            .collect();
        let carrier_l_f32: Vec<f32> = lifted_res.wav.ch_data[0]
            .iter()
            .map(|&v| v as f32)
            .collect();
        let carrier_r_f32: Vec<f32> = lifted_res.wav.ch_data[1]
            .iter()
            .map(|&v| v as f32)
            .collect();

        let top3: Vec<Rosetta204CatalogMatch> =
            match_top3_rosetta_204_signatures(&raw_left_f64, sr, &bank);
        assert_eq!(top3.len(), 3);
        let matched_idx = lookup_rosetta_204_index(top3[0].id);
        let sig_88 = matched_idx.map(|i| bank.entries[usize::from(i)].wire_88_bytes);

        let bundle: MultiSignalCodecBundle = build_multi_signal_codec_bundle(
            sr,
            CodecImportIntentTag::SoloMicrophoneTake,
            SIG_UPWARD_BODY_LIFT_APPLIED | SIG_DROPOUT_HOLES_BRIDGED,
            matched_idx,
            sig_88,
            0.65,
            lifted_res.input_lufs as f32,
            lifted_res.output_lufs as f32,
            -2.0,
            lifted_res.heal_summary.repaired_dropout_spans as u16,
            lifted_res.heal_summary.declipped_plateaus as u16,
            lifted_res.heal_summary.attenuated_sub_plosive_frames as u32,
            &raw_l_f32,
            &raw_r_f32,
            &healed_l_f32,
            &healed_r_f32,
            &carrier_l_f32,
            &carrier_r_f32,
        );
        let (dial_zero_l, dial_zero_r) = dial_carrier_between_source_and_lifted_body(
            sr,
            &carrier_l_f32,
            &carrier_r_f32,
            &bundle,
            0.0,
        );
        let (dial_full_l, _) = dial_carrier_between_source_and_lifted_body(
            sr,
            &carrier_l_f32,
            &carrier_r_f32,
            &bundle,
            1.0,
        );
        assert_eq!(dial_full_l.len(), carrier_l_f32.len());
        let (recovered_l, _recovered_r) = reconstruct_pre_heal_source_from_patches(
            &dial_zero_l,
            &dial_zero_r,
            &bundle.sparse_fault_patches,
        );
        assert_eq!(recovered_l.len(), raw_l_f32.len());
        let reimport_plan = plan_idempotent_reimport(&bundle, &carrier_l_f32, &carrier_r_f32, 0.65);
        assert!(reimport_plan.incremental_upward_body_lift.abs() < 1.0e-4);

        let bundle_bytes = bundle.to_vcs1_bytes();
        let dual_wav = embed_vcs1_in_riff_wav(&wav_fixture, &bundle_bytes).unwrap();
        let dual_mp3 = embed_vcs1_in_mp3_id3v24(&mp3_fixture, &bundle_bytes).unwrap();
        let decoded_wav = probe_and_decode_any_dual_codec_container(&dual_wav)
            .unwrap()
            .unwrap();
        assert_eq!(decoded_wav.0, DualCodecContainerKind::RiffWav);
        let decoded_mp3 = probe_and_decode_any_dual_codec_container(&dual_mp3)
            .unwrap()
            .unwrap();
        assert_eq!(decoded_mp3.0, DualCodecContainerKind::Id3v24Mp3);

        let heal_rep: Rosetta204HealReport = heal_stereo_with_rosetta_204_catalog(
            sr,
            &dropout_l,
            &dropout_r,
            Some(top3[0].id),
            0.98,
            &bank,
        );
        assert!(heal_rep.heal_summary.repaired_dropout_spans >= 1);
        assert_eq!(heal_rep.healed_left.len(), dropout_l.len());

        let mut band_acc = Vec::with_capacity(carrier_l_f32.len());
        let splice_receipt = stream_splice_full_song_transducer_bands(
            sr,
            carrier_l_f32.len() as u64,
            FULL_SONG_STREAM_CHUNK_FRAMES,
            |offset, out_l, out_r| {
                let s0 = offset as usize;
                let count = out_l.len().min(carrier_l_f32.len().saturating_sub(s0));
                out_l[..count].copy_from_slice(&carrier_l_f32[s0..s0 + count]);
                out_r[..count].copy_from_slice(&carrier_r_f32[s0..s0 + count]);
                count
            },
            |chunk| {
                let idx = TransducerBand::VocalPresenceMid.index();
                band_acc.extend_from_slice(chunk.band_left[idx]);
            },
        );
        assert!(splice_receipt.null_residual_dbfs < -110.0);
        assert_eq!(band_acc.len(), carrier_l_f32.len());

        let layer_set: SamplerSplitLayerSet =
            split_stereo_zone_into_4band_and_transient_layers(sr, &carrier_l_f32, &carrier_r_f32);
        let (recomb_l, recomb_r) =
            layer_set.recombine_with_layer_gains_db(&[0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(recomb_l.len(), carrier_l_f32.len());
        assert_eq!(recomb_r.len(), carrier_r_f32.len());

        let zone_spec = UnifiedZoneSpec {
            sample_path: String::from("Samples/Grand_C4.wav"),
            root_midi: 60,
            lo_midi: 48,
            hi_midi: 72,
            lo_vel: 1,
            hi_vel: 127,
            ..UnifiedZoneSpec::default()
        };
        let ds_xml = emit_decent_sampler_5layer_groups_xml(&zone_spec, "Samples/Grand_C4");
        let sfz_txt = emit_sfz_5layer_regions(&zone_spec, "Samples/Grand_C4");
        assert!(ds_xml.contains("<groups>") && ds_xml.contains("BroadbandAttackTransient"));
        assert!(sfz_txt.contains("<region>") && sfz_txt.contains("amplitude_oncc74=100"));

        let _ = fs::remove_dir_all(&base_dir);
    }

    #[test]
    fn textureless_model_synthesis_flushes_ieee754_f32_subnormals() {
        use crate::{synthesize, Model, Partial, MAX_TRACKS, OFF, VERSION};
        let mut frame = [OFF; MAX_TRACKS];
        frame[0] = Partial {
            hz: 440.0,
            amplitude: 1.0e-38,
        };
        let model = Model {
            version: VERSION,
            sample_rate: 48_000,
            frames: 480,
            hop: 240,
            partials: vec![frame, frame, frame],
            texture: Vec::new(),
        };
        let y = synthesize(&model, 7).unwrap();
        assert_eq!(y.len(), 480);
        for (idx, &s) in y.iter().enumerate() {
            assert!(s.is_finite(), "sample {idx} must be finite");
            assert!(
                s == 0.0 || s.abs() >= f32::MIN_POSITIVE,
                "sample {idx} leaked IEEE-754 f32 subnormal {s:e}"
            );
        }
    }
}
