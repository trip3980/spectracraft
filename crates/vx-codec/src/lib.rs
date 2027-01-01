// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! VectraCraft & VectraCraft VX (**Vector Exchange**) Stroke-Primitive, 4-Band Wave-Image,
//! Six-Container Dual-Codec (`+ MP3 ID3v2.4`), Clean-Room Sampler Bridge, Pure-Physics
//! Spleeter-Topology Attribution Socket, and Offline Polar Provenance Engine (`crates/vx-codec`,
//! `Laws 35–40, 45–47`, Volume V).
//!
//! Licensed under `VCSAL-1.0` (`LicenseRef-VectraCraft-Source-Available-1.0`): `100%` free forever
//! for interactive human creative authoring in `VectraCraft` with `100%` royalty-free creator output
//! ownership (`LICENSE` Section 1), and commercially licensed via `LICENSE-COMMERCIAL.md` (`polar.sh`)
//! for downstream corporate pipelines, cloud APIs, and OEM integrations (`VectraCraft VX`).

pub mod appearance_flatten;
pub mod auto_label_ucs;
pub mod containers;
pub mod dual_real_arena;
pub mod full_song_band_splicer;
pub mod multi_signal_codec;
pub mod sampler_4band_layers;
pub mod sampler_bridge;
pub mod stream_decoder;
pub mod tick_spline;
pub mod vx_license_and_provenance;
pub mod vx_stem_attribution_foundation;
pub mod wave_image_frame;
pub mod wave_image_mount;

pub use appearance_flatten::{
    cull_schroeder_occluded_tubes, expand_appearance_layer, flatten_layers_to_compound_vector,
    merge_unison_strokes_to_single_stroke, render_universal_strokes, unflatten_compound_layer,
    BiquadTransfer, CompoundFlattenReceipt, VectorCanvasLayer,
};
pub use auto_label_ucs::{
    apply_passive_rebody_brush, auto_ingest_audio_clip, fft_radix2,
    synthesize_infinite_nature_pack, AutoLabelFoundation, PhysicalSoundRegime,
};
pub use containers::{
    build_minimal_flac_header, build_minimal_m4a_header, build_minimal_mp3_with_xing_vbr_frame0,
    build_minimal_riff_wav_16bit, crc32_ieee, decode_aiff_80bit_sample_rate,
    decode_flac_chained_vcs1_blocks, decode_id3v24_synchsafe_u28, deunsynchronise_id3v24_payload,
    embed_vcs1_in_flac, embed_vcs1_in_flac_reusing_padding, embed_vcs1_in_flac_sharded,
    embed_vcs1_in_mp3_id3v24, embed_vcs1_in_riff_or_promote_bw64, embed_vcs1_in_riff_wav,
    encode_aiff_80bit_sample_rate, encode_flac_chained_vcs1_blocks, encode_id3v24_synchsafe_u28,
    fast_probe_aiff_vcs1_pocket, fast_probe_bw64_or_riff_vcs1_pocket, fast_probe_m4a_vcs1_pocket,
    fast_probe_mp3_vcs1_pocket, fast_probe_riff_vcs1_pocket, inject_m4a_uuid_vcs1_pocket,
    probe_any_dual_codec_container, strip_vcs1_from_any_dual_codec_container, strip_vcs1_from_mp3,
    unsynchronise_id3v24_payload, verify_vcs1_crc32, write_dual_codec_aiff, write_dual_codec_bw64,
    DualCodecContainerKind, FLAC_APP_SHARD_MAX_PAYLOAD, VCS1_M4A_CRC_UUID, VCS1_M4A_LEGACY_UUID,
    VCS1_M4A_UUID, VCS1_MP3_CRC_PRIV_OWNER, VCS1_MP3_PRIV_OWNER,
};
pub use dual_real_arena::{
    detect_room_calibrated_onset_frame, estimate_strike_node_immune_stiffness_b,
    lift_stereo_zone_to_flat_arena, measure_interchannel_phase_correlation,
    measure_ungated_dc_bias_per_channel, render_stereo_slice_from_arena, FlatStereoZoneArena,
    PrecomputedMcltKernel1024, StudioTapeForensicsHeader, DENSE_SPARSE_CROSSOVER_BINS, HOP_2X,
    WIN_N,
};
pub use full_song_band_splicer::{
    stream_splice_full_song_transducer_bands, FullSongStreamingSplicer, SplicedStereoChunk,
    TransducerBand, TransducerBandArchivalReceipt, TransducerBandMetrics, TransducerCrossoverBank,
    CROSSOVER_LOW_MID_VOCAL_HALF_WIDTH_HZ, CROSSOVER_LOW_MID_VOCAL_HZ,
    CROSSOVER_SUB_LOW_MID_HALF_WIDTH_HZ, CROSSOVER_SUB_LOW_MID_HZ,
    CROSSOVER_VOCAL_TREBLE_HALF_WIDTH_HZ, CROSSOVER_VOCAL_TREBLE_HZ, FULL_SONG_STREAM_CHUNK_FRAMES,
    SPLICER_BINS, SPLICER_HOP_N, SPLICER_WIN_N, SUBSONIC_EXCURSION_CEILING_HZ,
    TRANSDUCER_BAND_COUNT, TRANSDUCER_RECEIPT_MAGIC, TRANSDUCER_RECEIPT_VERSION,
};
pub use multi_signal_codec::{
    build_multi_signal_codec_bundle, decode_any_vcs1_pocket_bytes,
    dial_carrier_between_source_and_lifted_body, extract_5_playable_signals_from_carrier,
    fingerprint_stereo_pcm24_crc32, plan_idempotent_reimport,
    probe_and_decode_any_dual_codec_container, reconstruct_pre_heal_source_from_patches,
    CodecImportIntentTag, DecodedVcs1Pocket, MultiSignalCodecBundle, ReimportSignalGuardPlan,
    SourceBodyImpactEnvelope, SourceSignalImpactLedgerV1, SparseFaultDeltaPatch,
    SIG_ARCHIVAL_SOURCE_BASELINE, SIG_BROADBAND_ATTACK_TRANSIENT, SIG_CLIPPED_CRESTS_RESTORED,
    SIG_DROPOUT_HOLES_BRIDGED, SIG_FOUR_SPEAKER_DRIVER_BANDS, SIG_PASSIVE_ROOM_HISS_PEELED,
    SIG_ROSETTA_204_SIGNATURE_BOUND, SIG_SUB_PLOSIVE_CONTAINED, SIG_UPWARD_BODY_LIFT_APPLIED,
    VCS1_MULTI_SIGNAL_MAGIC, VCS1_MULTI_SIGNAL_VERSION,
};
pub use sampler_4band_layers::{
    emit_decent_sampler_5layer_groups_xml, emit_sfz_5layer_regions,
    split_stereo_zone_into_4band_and_transient_layers, split_vector_sample_zone_into_5_layers,
    SamplerSplitLayer, SamplerSplitLayerReceipt, SamplerSplitLayerSet, SAMPLER_SPLIT_LAYER_COUNT,
    VCS1_4BAND_LAYER_MAGIC, VCS1_4BAND_LAYER_WIRE_LEN,
};
pub use sampler_bridge::{
    apply_loop_crossfade, bessel_j, decode_any_pcm_wav_and_smpl, detect_clean_room_sampler_format,
    dispatch_clean_room_sampler_import, emit_dssnapshot_xml, export_schema_verified_dspreset,
    extract_riff_wav_cue_slices, import_and_validate_dspreset, import_clean_room_exs24,
    import_clean_room_sf2_sfbk, import_clean_room_sfz, import_dslibrary_archive,
    levenshtein_distance, lower_fm_operator_pair_to_vcs1_harmonics, parse_ds_volume_to_db,
    parse_note_token, preflight_and_heal_dspreset_paths, read_pkzip_store, write_pkzip_store,
    CleanRoomSamplerFormat, DsEngineVocabulary, DsPreflightError, Exs24CleanRoomZone,
    UnifiedSamplerCatalog, UnifiedZoneSpec, ValidatedBinding, VectorSampleZone,
};
pub use stream_decoder::{
    cull_schroeder_occluded_overtones, peel_coherent_gabor_velvet, stateless_noise, CodecError,
    CoherentGaborVelvetVector, GaborFramePacket, QuantizedGaborRidge, VectorCodecSceneV1,
    VxDecoderRegistry, VxSafeStreamRegistry, VxStreamDecoder, VxStreamInfo, DEFAULT_PREROLL_TICKS,
    VCS1_MAGIC, VCS1_VERSION,
};
pub use tick_spline::{
    cents_to_hz, db_to_amp, hz_to_bark, hz_to_cents, integrate_spine_phase_segment,
    integrate_spine_phase_segment_gl3, PartialStroke, ResonatorStroke, SteffenKnot, SteffenSpline,
    StrokeKnot, TonalTubePrimitive, TransientStrokeAtom, UniversalTonalStroke,
    MASTER_TICKS_PER_SEC,
};
pub use vx_license_and_provenance::{
    active_vx_provenance_banner, compute_vx_key_tag_hex8, embedded_vcsal_license_sha256_hex,
    evaluate_clickwrap_eula_gate, evaluate_vx_surface_compliance, mint_eula_acceptance_receipt,
    vcsal_sha256_hex, verify_offline_vx_key, vx_commercial_tier_schedule, VxAiTrainingClearanceTag,
    VxClickwrapStatus, VxEulaAcceptanceReceipt, VxExecutionSurface, VxLicenseError, VxLicenseTier,
    VxSurfaceCompliance, VxTierSpec, EMBEDDED_VCSAL_LICENSE_TEXT,
    VCSAL_CONSPICUOUS_CLICKWRAP_NOTICE, VCSAL_VERSION_ID, VECTRACRAFT_CODEC_DIGNITY_CHARTER,
    VECTRACRAFT_COMMERCIAL_SPEC_URL, VECTRACRAFT_CREATOR_WORKSTATION_TITLE,
    VECTRACRAFT_LICENSE_SPDX, VECTRACRAFT_POLAR_PORTAL_URL, VECTRACRAFT_SUITE_TITLE,
    VX_ACCEPT_EULA_CLI_FLAG, VX_ACCEPT_EULA_ENV_VAR, VX_LICENSE_ENV_VAR,
};
pub use vx_stem_attribution_foundation::{
    recombine_projected_stem_bricks, PassthroughObservationalFoundation,
    VxBrickPhysicalObservables, VxBrickStemSimplex, VxLayerAttributionFoundation,
    VxObservableLayerCue, VxStemRole, VxStemTopology, VxTransducerBand, MAX_VX_STEM_LANES,
    VX_SIMPLEX_UNITY_Q16,
};
pub use wave_image_frame::{
    build_malvar_sine_window_1024, fft_radix2_f64_inplace, lift_planar_to_wave_image,
    render_slice_from_wave_image, stream_cold_note_on_first_block,
    verify_tight_gabor_partition_of_unity, warm_zone_from_onset_into_lru, BoundedWaveImageLruCache,
    ColdMicroBurstReceipt, EphemeralWaveImage, WaveImageColumn, WaveImageTier, BFP_NUM_TILES,
    BFP_TILE_BINS, WAVE_IMG_BINS, WAVE_IMG_HOP, WAVE_IMG_WIN,
};
pub use wave_image_mount::{
    build_mixed_pkzip_dslibrary, count_open_file_descriptors,
    decode_interleaved_bytes_to_planar_f32, deflate_rfc1951_fixed_huffman,
    inflate_rfc1951_raw_stream, mount_loose_wav_folder_zero_handle,
    mount_pkzip_dslibrary_zero_handle, parse_wav_header_bytes, scan_wav_header_prefix,
    transient_read_planar_frames, VirtualZoneDescriptor, WavHeaderGeometry, ZeroHandleVirtualMount,
    ZoneStorageLocator,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn build_test_scene(dur_sec: u64, n_partials: usize) -> VectorCodecSceneV1 {
        let dur_ticks = dur_sec * MASTER_TICKS_PER_SEC;
        let spine = SteffenSpline::from_points(&[
            (0, 5700.0),
            (dur_ticks / 2, 5725.0),
            (dur_ticks, 5690.0),
        ]);
        let pan = SteffenSpline::from_points(&[(0, -0.15), (dur_ticks, 0.15)]);
        let mut partials = Vec::with_capacity(n_partials);
        for h in 1..=n_partials {
            let amp = if h <= 4 {
                0.18 / (h as f32)
            } else {
                1.0e-6 / (h as f32) // masked sub-threshold overtones for Law 37 culling
            };
            partials.push(PartialStroke {
                freq_ratio: h as f32,
                initial_phase_rad: 0.2 * (h as f32),
                amp_lin: SteffenSpline::from_points(&[
                    (0, amp),
                    (dur_ticks / 2, amp * 0.7),
                    (dur_ticks, amp * 0.2),
                ]),
            });
        }
        let layer = VectorCanvasLayer {
            layer_id: 1,
            role_folder: 1,
            optional_brush_hint: Some(7),
            live_filters: vec![BiquadTransfer::peaking_eq(48_000.0, 1_100.0, 1.4, 3.5)],
            live_filter_ref_sr: 48_000,
            tonal_tubes: vec![TonalTubePrimitive {
                spine_id: 42,
                start_tick: 0,
                end_tick: dur_ticks,
                pan_azimuth: pan,
                spine_cents: spine,
                partials,
            }],
            resonators: vec![ResonatorStroke {
                start_tick: 0,
                end_tick: dur_ticks,
                center_hz: 240.0,
                q_factor: 6.0,
                noise_stream_tag: 0x5150_2026,
                amp_lin: SteffenSpline::from_points(&[(0, 0.002), (dur_ticks, 0.001)]),
            }],
            transients: vec![TransientStrokeAtom {
                start_tick: MASTER_TICKS_PER_SEC / 10,
                duration_ticks: MASTER_TICKS_PER_SEC / 200,
                center_hz: 2_400.0,
                bandwidth_q: 2.5,
                peak_amp: 0.04,
                pan_azimuth: 0.0,
            }],
        };
        VectorCodecSceneV1 {
            duration_ticks: dur_ticks,
            preroll_ticks: DEFAULT_PREROLL_TICKS,
            master_glue_gain_lin: SteffenSpline::constant(dur_ticks, 1.0),
            layers: vec![layer],
        }
    }

    #[test]
    fn law35_and_law36_phase_quadrature_wkb_bake_and_reversible_flatten() {
        assert_eq!(MASTER_TICKS_PER_SEC, 56_448_000);
        // Exact tick divisibility across all standard studio sample rates
        for &sr in &[44_100_u64, 48_000, 88_200, 96_000, 176_400, 192_000] {
            assert_eq!(MASTER_TICKS_PER_SEC % sr, 0);
        }

        // Constant-pitch spine quadrature matches analytic TAU * f0 * dt within < 1e-11 rad
        let f0_cents = 6900.0_f32; // 440.0 Hz exact
        let sp = SteffenSpline::from_points(&[(0, f0_cents), (MASTER_TICKS_PER_SEC, f0_cents)]);
        let phase_gl = integrate_spine_phase_segment(&sp, 0, 0, MASTER_TICKS_PER_SEC);
        let phase_gl3 = integrate_spine_phase_segment_gl3(&sp, 0, 0, MASTER_TICKS_PER_SEC);
        let exact = TAU * 440.0;
        assert!((phase_gl - exact).abs() < 1.0e-11);
        assert!((phase_gl3 - exact).abs() < 1.0e-11);

        // Unison co-spine merge achieves >= 150 dB SNR vs independent stroke sum
        let dur_unison = MASTER_TICKS_PER_SEC / 4;
        let knots_a = vec![
            StrokeKnot {
                tick: 0,
                freq_hz: cents_to_hz(5700.0),
                amp_lin: db_to_amp(-12.0),
            },
            StrokeKnot {
                tick: dur_unison,
                freq_hz: cents_to_hz(5718.0),
                amp_lin: db_to_amp(-15.0),
            },
        ];
        let knots_b = vec![
            StrokeKnot {
                tick: 0,
                freq_hz: cents_to_hz(5700.0),
                amp_lin: db_to_amp(-15.0),
            },
            StrokeKnot {
                tick: dur_unison,
                freq_hz: cents_to_hz(5718.0),
                amp_lin: db_to_amp(-18.0),
            },
        ];
        let s1 = UniversalTonalStroke {
            initial_phase_rad: 0.25,
            knots: knots_a,
        };
        let s2 = UniversalTonalStroke {
            initial_phase_rad: 1.15,
            knots: knots_b,
        };
        let merged =
            merge_unison_strokes_to_single_stroke(&[s1.clone(), s2.clone()], dur_unison, 200);
        let l_sep = render_universal_strokes(&[s1, s2], dur_unison, 48_000);
        let l_uni = render_universal_strokes(&[merged], dur_unison, 48_000);
        let sig_e: f64 = l_sep.iter().map(|&x| x * x).sum();
        let err_e: f64 = l_sep
            .iter()
            .zip(&l_uni)
            .map(|(&a, &b)| (a - b).powi(2))
            .sum();
        let unison_snr_db = 10.0 * (sig_e / err_e.max(1.0e-30)).log10();
        assert!(
            unison_snr_db >= 150.0,
            "expected >= 150 dB unison Phasor Unite SNR, got {unison_snr_db:.2} dB"
        );

        // Reversible Flatten / Unflatten via CompoundFlattenReceipt
        let scene = build_test_scene(1, 8);
        let l0 = scene.layers[0].clone();
        let mut l1 = l0.clone();
        l1.layer_id = 2;
        let orig_pair = vec![l0, l1];
        let (compound, receipt) =
            flatten_layers_to_compound_vector(orig_pair.clone(), 99, 1, MASTER_TICKS_PER_SEC, 18.0);
        assert!(
            compound.live_filters.is_empty(),
            "Law 35 baked all live biquads"
        );
        assert_eq!(
            compound.tonal_tubes.len(),
            1,
            "co-spine tubes united into 1"
        );
        let restored = unflatten_compound_layer(receipt);
        assert_eq!(restored, orig_pair);
    }

    #[test]
    fn law37_bark_culling_preroll_seek_and_5op_registry() {
        let mut scene = build_test_scene(1, 12);
        let (before, after) = cull_schroeder_occluded_overtones(&mut scene, 18.0);
        assert_eq!(before, 12);
        assert!(after < before && after >= 4);

        let vcs1_bytes = scene.to_vcs1_bytes();
        let decoded_scene = VectorCodecSceneV1::from_vcs1_bytes(&vcs1_bytes).unwrap();

        // Continuous render vs 80 ms pre-rolled mid-stream seek seam discontinuity <= -60 dBFS
        let mut dec_full = VxStreamDecoder::open(decoded_scene.clone(), 48_000);
        let mut full_lr = vec![0.0_f32; 48_000 * 2];
        assert_eq!(dec_full.decode_stereo_interleaved_f32(&mut full_lr), 48_000);

        let target_frame = 24_000_u64;
        let mut dec_seek = VxStreamDecoder::open(decoded_scene, 48_000);
        dec_seek.seek_to_frame(target_frame);
        let mut seek_lr = vec![0.0_f32; 1024 * 2];
        assert_eq!(dec_seek.decode_stereo_interleaved_f32(&mut seek_lr), 1024);

        let seam_diff = (full_lr[(target_frame as usize) * 2] - seek_lr[0]).abs();
        let seam_dbfs = 20.0 * f64::from(seam_diff).max(1.0e-12).log10();
        assert!(
            seam_dbfs <= -60.0,
            "expected <= -60 dBFS seek seam discontinuity, got {seam_dbfs:.2} dBFS"
        );

        // Safe 5-operation handle table (`open`, `seek`, `read_f32`, `inspect_metadata`, `close`)
        let mut reg = VxDecoderRegistry::new();
        let h = reg.open(&vcs1_bytes, 48_000).unwrap();
        let info = reg.inspect_metadata(h).unwrap();
        assert_eq!(info.total_frames, 48_000);
        assert!(reg.seek(h, 12_000));
        let mut block = [0.0_f32; 256];
        assert_eq!(reg.read_f32(h, &mut block), 128);
        assert!(reg.close(h));
        assert!(reg.inspect_metadata(h).is_none());
    }

    #[test]
    fn law38_all_five_dual_codec_containers_and_crc32_integrity() {
        let scene = build_test_scene(1, 5);
        let payload = scene.to_vcs1_bytes();
        let pcm16: Vec<i16> = (0..512)
            .map(|i| ((i as f64 * 0.09).sin() * 14_000.0) as i16)
            .collect();

        // 1. RIFF .wav
        let base_wav = build_minimal_riff_wav_16bit(&pcm16, 48_000, 1);
        let dual_wav = embed_vcs1_in_riff_wav(&base_wav, &payload).unwrap();
        assert_eq!(
            probe_any_dual_codec_container(&dual_wav),
            Some((DualCodecContainerKind::RiffWav, payload.clone()))
        );
        // Flip 1 byte in embedded payload -> IEEE CRC-32 ("vcrc") rejects corrupted pocket
        let mut corrupt_wav = dual_wav.clone();
        let flip_idx = corrupt_wav.len() - 20;
        corrupt_wav[flip_idx] ^= 0x55;
        assert_eq!(probe_any_dual_codec_container(&corrupt_wav), None);

        // 2. ITU-R BS.2088 BW64
        let dual_bw64 = write_dual_codec_bw64(&pcm16, 48_000, 1, &payload);
        assert_eq!(
            probe_any_dual_codec_container(&dual_bw64),
            Some((DualCodecContainerKind::BroadcastBw64, payload.clone()))
        );

        // 3. RFC 9639 .flac chained APPLICATION("vcs1") shards
        let dual_flac = encode_flac_chained_vcs1_blocks(&payload, 64);
        assert_eq!(
            probe_any_dual_codec_container(&dual_flac),
            Some((DualCodecContainerKind::Rfc9639Flac, payload.clone()))
        );

        // 4. Apple .aiff with 80-bit IEEE 754 extended float sample rate
        let ext80 = encode_aiff_80bit_sample_rate(96_000);
        assert!((decode_aiff_80bit_sample_rate(&ext80) - 96_000.0).abs() < 1.0e-6);
        let dual_aiff = write_dual_codec_aiff(&pcm16, 48_000, &payload);
        assert_eq!(
            probe_any_dual_codec_container(&dual_aiff),
            Some((DualCodecContainerKind::AppleAiff, payload.clone()))
        );

        // 5. ISO-BMFF .m4a trailing uuid atom (56435331-5645-4354-5241-435241465458)
        assert_eq!(&VCS1_M4A_UUID, b"VCS1VECTRACRAFTX");
        let base_m4a = build_minimal_m4a_header();
        let dual_m4a = inject_m4a_uuid_vcs1_pocket(&base_m4a, &payload);
        assert_eq!(
            probe_any_dual_codec_container(&dual_m4a),
            Some((DualCodecContainerKind::IsoBmffM4a, payload))
        );
    }

    #[test]
    fn law39_and_law40_drm_guard_four_sampler_bridges_fm_bessel_and_ucs() {
        let vocab = DsEngineVocabulary::default_embedded();
        assert_eq!(vocab.levels.len(), 8);
        assert_eq!(vocab.types.len(), 14);
        assert_eq!(vocab.seq_modes.len(), 4);

        // Legacy + Levenshtein typo healing
        let (hl, ht, hp, _) = vocab
            .validate_and_heal_binding("global", "knob", "AMP_VOLUM")
            .unwrap();
        assert_eq!(
            (hl.as_str(), ht.as_str(), hp.as_str()),
            ("instrument", "control", "AMP_VOLUME")
        );

        // Mandatory .dsproduct DRM refusal
        let drm_res =
            dispatch_clean_room_sampler_import("CommercialLocked.dsproduct", b"locked", &vocab);
        assert!(matches!(
            drm_res,
            Err(DsPreflightError::EncryptedDsProductUnsupported(_))
        ));

        // 5-attribute case-mismatch healer (`path`, `bgImage`, `pushedImage`, `trackImage`, `knobImage`)
        let preset_xml = "<DecentSampler minVersion=\"1.15.0\"><ui bgImage=\"ui/bg.png\" pushedImage=\"ui/push.png\" trackImage=\"ui/trk.png\" knobImage=\"ui/knb.png\"/><groups><group><sample path=\"samples/c3.wav\" rootNote=\"C3\"/></group></groups></DecentSampler>";
        let archive_files = vec![
            String::from("UI/BG.png"),
            String::from("UI/Push.png"),
            String::from("UI/Trk.png"),
            String::from("UI/Knb.png"),
            String::from("Samples/C3.wav"),
        ];
        let (healed_xml, fixes) =
            preflight_and_heal_dspreset_paths(preset_xml, &archive_files).unwrap();
        assert_eq!(fixes.len(), 5);

        // 1. .dslibrary PKZIP import
        let zip = write_pkzip_store(&[
            ("Demo/Demo.dspreset", healed_xml.as_bytes()),
            ("Demo/UI/BG.png", &[1, 2]),
            ("Demo/UI/Push.png", &[1, 2]),
            ("Demo/UI/Trk.png", &[1, 2]),
            ("Demo/UI/Knb.png", &[1, 2]),
            (
                "Demo/Samples/C3.wav",
                &build_minimal_riff_wav_16bit(&[0; 64], 48_000, 1),
            ),
        ]);
        let ds_cat = dispatch_clean_room_sampler_import("Demo.dslibrary", &zip, &vocab).unwrap();
        assert_eq!(ds_cat.zones.len(), 1);
        assert_eq!(ds_cat.zones[0].root_midi, 60);

        // 2. .sfz import
        let sfz = "<control>\ndefault_path=Samples/\n<region> sample=note.wav pitch_keycenter=c4 tune=-4\n";
        let sfz_cat =
            dispatch_clean_room_sampler_import("patch.sfz", sfz.as_bytes(), &vocab).unwrap();
        assert_eq!(sfz_cat.zones.len(), 1);
        assert_eq!(sfz_cat.zones[0].root_midi, 60);

        // 3. .sf2 (RIFF sfbk) import
        let mut sfbk_pdta = Vec::from(&b"pdta"[..]);
        let ibag = [0_u8, 0, 0, 0, 2, 0, 0, 0];
        let mut igen = Vec::new();
        igen.extend_from_slice(&58_u16.to_le_bytes());
        igen.extend_from_slice(&64_u16.to_le_bytes());
        igen.extend_from_slice(&53_u16.to_le_bytes());
        igen.extend_from_slice(&0_u16.to_le_bytes());
        let mut shdr = vec![0_u8; 92];
        shdr[..6].copy_from_slice(b"ToneE4");
        shdr[24..28].copy_from_slice(&32_u32.to_le_bytes());
        shdr[36..40].copy_from_slice(&48_000_u32.to_le_bytes());
        shdr[40] = 64;
        shdr[46..49].copy_from_slice(b"EOS");
        for (id, body) in [
            (&b"ibag"[..], &ibag[..]),
            (b"igen", &igen),
            (b"shdr", &shdr),
        ] {
            sfbk_pdta.extend_from_slice(id);
            sfbk_pdta.extend_from_slice(&(body.len() as u32).to_le_bytes());
            sfbk_pdta.extend_from_slice(body);
        }
        let mut sdta = Vec::from(&b"sdtasmpl"[..]);
        sdta.extend_from_slice(&128_u32.to_le_bytes());
        sdta.extend_from_slice(&[0_u8; 128]);
        let mut sfbk = Vec::from(&b"sfbk"[..]);
        for lp in [&sdta, &sfbk_pdta] {
            sfbk.extend_from_slice(b"LIST");
            sfbk.extend_from_slice(&(lp.len() as u32).to_le_bytes());
            sfbk.extend_from_slice(lp);
        }
        let mut sf2 = Vec::from(&b"RIFF"[..]);
        sf2.extend_from_slice(&(sfbk.len() as u32).to_le_bytes());
        sf2.extend_from_slice(&sfbk);
        let sf2_cat = dispatch_clean_room_sampler_import("bank.sf2", &sf2, &vocab).unwrap();
        assert_eq!(sf2_cat.zones.len(), 1);
        assert_eq!(sf2_cat.zones[0].root_midi, 64);

        // 4. Apple Logic EXS24 (.exs) import
        let mut exs = vec![0_u8; 84 + 108 + 84 + 256];
        exs[0..4].copy_from_slice(&1_u32.to_le_bytes());
        exs[4..8].copy_from_slice(&108_u32.to_le_bytes());
        exs[16..20].copy_from_slice(b"SOBT");
        exs[85] = 57; // A3
        exs[90] = 55;
        exs[91] = 60;
        exs[94] = 127;
        let s_off = 84 + 108;
        exs[s_off..s_off + 4].copy_from_slice(&3_u32.to_le_bytes());
        exs[s_off + 4..s_off + 8].copy_from_slice(&256_u32.to_le_bytes());
        exs[s_off + 16..s_off + 20].copy_from_slice(b"SOBT");
        exs[s_off + 20..s_off + 26].copy_from_slice(b"A3.wav");
        let exs_cat = dispatch_clean_room_sampler_import("harp.exs", &exs, &vocab).unwrap();
        assert_eq!(exs_cat.zones.len(), 1);
        assert_eq!(exs_cat.zones[0].root_midi, 57);

        // Closed-form Jacobi-Anger FM Bessel lowering >= 150 dB SNR
        let fm_harms = lower_fm_operator_pair_to_vcs1_harmonics(2, 2.4, 56);
        let (mut fm_sig, mut fm_err) = (0.0_f64, 0.0_f64);
        let fs = 48_000.0;
        let fc = 220.0;
        for i in 0..2400 {
            let t = (i as f64) / fs;
            let exact = (TAU * fc * t + 2.4 * (TAU * 2.0 * fc * t).sin()).sin();
            let mut approx = 0.0;
            for (hi, &(sa, _)) in fm_harms.iter().enumerate() {
                approx += sa * (TAU * ((hi + 1) as f64) * fc * t).sin();
            }
            fm_sig += exact * exact;
            fm_err += (exact - approx).powi(2);
        }
        let fm_snr_db = 10.0 * (fm_sig / fm_err.max(1.0e-32)).log10();
        assert!(
            fm_snr_db >= 150.0,
            "expected >= 150 dB Jacobi-Anger FM SNR, got {fm_snr_db:.2} dB"
        );

        // UCS 4-regime auto-labeling + passive H_inf rebody brush + Law 39 Gabor Velvet peeler
        let sr = 48_000_u32;
        let kalimba: Vec<f64> = (0..48_000)
            .map(|n| {
                let t = (n as f64) / 48_000.0;
                (1..=6)
                    .map(|h| {
                        (0.30 / (h as f64))
                            * (-3.0 * t).exp()
                            * (TAU * 261.6256 * (h as f64) * t).sin()
                    })
                    .sum::<f64>()
            })
            .collect();
        let lbl = auto_ingest_audio_clip(&kalimba, sr, Some("kalimba_c4.wav"));
        assert_eq!(lbl.regime, PhysicalSoundRegime::PitchedHarmonic);

        let gabor = peel_coherent_gabor_velvet(&kalimba, sr, 12);
        let regen = gabor.regenerate_pcm();
        assert_eq!(regen.len(), kalimba.len());

        let (_, safe_rebody) =
            apply_passive_rebody_brush(&kalimba[..4800], sr, &[(261.63, 35.0)], 0.75);
        let peak_safe = safe_rebody.iter().map(|x| x.abs()).fold(0.0_f64, f64::max);
        assert!(peak_safe <= 1.0);
    }

    fn build_wav_extensible_24bit_stereo(left: &[f32], right: &[f32], sr: u32) -> Vec<u8> {
        let frames = left.len().min(right.len());
        let bytes_per_sample = 3_u32;
        let channels = 2_u16;
        let block_align = channels * (bytes_per_sample as u16);
        let byte_rate = sr * u32::from(block_align);
        let data_bytes = (frames as u32) * u32::from(block_align);
        // 40-byte WAVE_FORMAT_EXTENSIBLE (0xFFFE) fmt payload + 16-byte JUNK pad + data
        let fmt_len = 40_u32;
        let junk_len = 16_u32;
        let riff_len = 4 + (8 + fmt_len) + (8 + junk_len) + (8 + data_bytes);
        let mut buf = Vec::with_capacity((riff_len + 8) as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&riff_len.to_le_bytes());
        buf.extend_from_slice(b"WAVE");
        buf.extend_from_slice(b"JUNK");
        buf.extend_from_slice(&junk_len.to_le_bytes());
        buf.extend_from_slice(&[0_u8; 16]);
        buf.extend_from_slice(b"fmt ");
        buf.extend_from_slice(&fmt_len.to_le_bytes());
        buf.extend_from_slice(&0xFFFE_u16.to_le_bytes());
        buf.extend_from_slice(&channels.to_le_bytes());
        buf.extend_from_slice(&sr.to_le_bytes());
        buf.extend_from_slice(&byte_rate.to_le_bytes());
        buf.extend_from_slice(&block_align.to_le_bytes());
        buf.extend_from_slice(&24_u16.to_le_bytes());
        buf.extend_from_slice(&22_u16.to_le_bytes()); // cbSize
        buf.extend_from_slice(&24_u16.to_le_bytes()); // wValidBitsPerSample
        buf.extend_from_slice(&0x0000_0003_u32.to_le_bytes()); // SPEAKER_FRONT_LEFT | RIGHT
        buf.extend_from_slice(&0x0001_u16.to_le_bytes()); // KSDATAFORMAT_SUBTYPE_PCM head
        buf.extend_from_slice(&[
            0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
        ]);
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..frames {
            for &v in &[left[i], right[i]] {
                let q = (f64::from(v) * 8_388_607.0)
                    .round()
                    .clamp(-8_388_608.0, 8_388_607.0) as i32;
                let le = q.to_le_bytes();
                buf.push(le[0]);
                buf.push(le[1]);
                buf.push(le[2]);
            }
        }
        buf
    }

    fn snr_and_pearson_f32(ref_sig: &[f32], test_sig: &[f32]) -> (f64, f64, f64) {
        let n = ref_sig.len().min(test_sig.len());
        let (mut s2, mut e2, mut max_err) = (0.0_f64, 0.0_f64, 0.0_f64);
        let mean_r = ref_sig[..n].iter().map(|&x| f64::from(x)).sum::<f64>() / (n.max(1) as f64);
        let mean_t = test_sig[..n].iter().map(|&x| f64::from(x)).sum::<f64>() / (n.max(1) as f64);
        let (mut cov, mut vr, mut vt) = (0.0_f64, 0.0_f64, 0.0_f64);
        for i in 0..n {
            let r = f64::from(ref_sig[i]);
            let t = f64::from(test_sig[i]);
            let d = (r - t).abs();
            s2 += r * r;
            e2 += d * d;
            max_err = max_err.max(d);
            cov += (r - mean_r) * (t - mean_t);
            vr += (r - mean_r).powi(2);
            vt += (t - mean_t).powi(2);
        }
        let snr_db = 10.0 * (s2 / e2.max(1.0e-32)).log10();
        let pearson = cov / (vr.sqrt() * vt.sqrt()).max(1.0e-30);
        let null_rms_dbfs = 10.0 * (e2 / (n.max(1) as f64) + 1.0e-32).log10();
        (snr_db, pearson, null_rms_dbfs)
    }

    #[test]
    fn law45_tight_4x_and_2x_cola_unity_and_three_wave_image_tiers() {
        let dev_4x = verify_tight_gabor_partition_of_unity();
        assert!(
            dev_4x < 1.0e-14,
            "Law 45.1 4x-COLA Sine unity deviation {dev_4x:e} exceeded 1e-14"
        );
        let kernel_2x = PrecomputedMcltKernel1024::new();
        let dev_2x = kernel_2x.verify_2x_cola_unity();
        assert!(
            dev_2x < 1.0e-7,
            "Law 45.2 2x-COLA Sine f32 unity deviation {dev_2x:e} exceeded 1e-7"
        );

        // Challenging multi-regime test clip: step transient + stiff piano chord + velvet air
        let sr = 44_100_u32;
        let frames = 16_384_usize;
        let mut ch_l = vec![0.0_f32; frames];
        let mut ch_r = vec![0.0_f32; frames];
        for i in 0..frames {
            let t = (i as f64) / f64::from(sr);
            let env = (-3.2 * t).exp();
            let transient = if (512..540).contains(&i) {
                0.35 * ((i - 512) as f64 * 0.45).sin()
            } else {
                0.0
            };
            let mut chord_l = 0.0_f64;
            let mut chord_r = 0.0_f64;
            for p in 1..=14_usize {
                let pf = p as f64;
                let f_disp = 261.625_565 * pf * (1.0 + 0.00042 * pf * pf).sqrt();
                chord_l += (0.28 / pf) * env * (TAU * f_disp * t).sin();
                chord_r += (0.26 / pf) * env * (TAU * f_disp * t + 0.37 * pf).cos();
            }
            ch_l[i] = (transient + chord_l) as f32;
            ch_r[i] = (transient * 0.8 + chord_r) as f32;
        }
        let planar = vec![ch_l.clone(), ch_r.clone()];

        let img_a = lift_planar_to_wave_image(&planar, sr, WaveImageTier::TierAFloat32);
        let rec_a = render_slice_from_wave_image(&img_a, 0, frames);
        let (snr_a, r_a, _) = snr_and_pearson_f32(&ch_l, &rec_a[0]);
        assert!(
            snr_a >= 140.0 && r_a >= 0.999_999_999,
            "Tier A expected >= 140 dB f32 SNR & r >= 0.999999999, got {snr_a:.2} dB / {r_a:.12}"
        );

        let img_b = lift_planar_to_wave_image(&planar, sr, WaveImageTier::TierBQ15BlockFloat);
        let rec_b = render_slice_from_wave_image(&img_b, 0, frames);
        let (snr_b, r_b, _) = snr_and_pearson_f32(&ch_l, &rec_b[0]);
        assert!(
            snr_b >= 88.0 && r_b >= 0.999_999,
            "Tier B expected >= 88 dB Q15 BFP SNR, got {snr_b:.2} dB / {r_b:.9}"
        );

        let img_c = lift_planar_to_wave_image(
            &planar,
            sr,
            WaveImageTier::TierCParsevalSparse {
                bits_per_sample: 24,
                zone_peak_lin: 0.0,
            },
        );
        let rec_c = render_slice_from_wave_image(&img_c, 0, frames);
        let (snr_c, _, null_c_dbfs) = snr_and_pearson_f32(&ch_l, &rec_c[0]);
        assert!(
            snr_c >= 78.0 && null_c_dbfs <= -92.0,
            "Tier C expected >= 78 dB SNR & low Parseval null floor, got {snr_c:.2} dB / {null_c_dbfs:.2} dBFS"
        );
    }

    #[test]
    fn law46_causal_1024_microburst_exact_zero_error_fd_hygiene_and_bounded_lru() {
        let dir = std::env::temp_dir().join(format!(
            "sc-law46-microburst-{}-{}",
            std::process::id(),
            4601
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let sr = 44_100_u32;
        let frames = 12_000_usize;
        let mut left = vec![0.0_f32; frames];
        let mut right = vec![0.0_f32; frames];
        let onset_n0 = 1_850_usize;
        for i in onset_n0..frames {
            let t = ((i - onset_n0) as f64) / f64::from(sr);
            left[i] = (0.45 * (-2.4 * t).exp() * (TAU * 329.63 * t).sin()) as f32;
            right[i] = (0.42 * (-2.4 * t).exp() * (TAU * 329.63 * t + 0.4).sin()) as f32;
        }
        for z_idx in 0..4_usize {
            let wav_bytes = build_wav_extensible_24bit_stereo(&left, &right, sr);
            std::fs::write(dir.join(format!("piano_mf_E4_{z_idx}.wav")), wav_bytes).unwrap();
        }

        let fd_before = count_open_file_descriptors();
        let (zones, scanned_bytes) = mount_loose_wav_folder_zero_handle(&dir).unwrap();
        assert_eq!(zones.len(), 4);
        assert!(scanned_bytes < 4 * 4096);
        assert_eq!(
            count_open_file_descriptors(),
            fd_before,
            "Zero-handle loose folder mount leaked file descriptors"
        );

        // Compare cold 1,024-frame micro-burst first 256 frames against full-zone transform anchored at n0
        let mut lru = BoundedWaveImageLruCache::new(400_000);
        let tier = WaveImageTier::TierAFloat32;
        let cold = stream_cold_note_on_first_block(&zones[0], onset_n0, tier, &mut lru).unwrap();
        assert!(!cold.served_from_lru);
        assert_eq!(cold.frames_read_from_source, WAVE_IMG_WIN);
        assert_eq!(cold.first_block_planar[0].len(), WAVE_IMG_HOP);

        let full_from_n0 =
            transient_read_planar_frames(&zones[0], onset_n0, zones[0].total_frames - onset_n0)
                .unwrap();
        let full_img = lift_planar_to_wave_image(&full_from_n0, sr, tier);
        let ref_first_256 = render_slice_from_wave_image(&full_img, 0, WAVE_IMG_HOP);

        let mut max_diff = 0.0_f32;
        for (cold_ch, ref_ch) in cold
            .first_block_planar
            .iter()
            .zip(ref_first_256.iter())
            .take(2)
        {
            for (&c_v, &r_v) in cold_ch.iter().zip(ref_ch.iter()).take(WAVE_IMG_HOP) {
                max_diff = max_diff.max((c_v - r_v).abs());
            }
        }
        assert_eq!(
            max_diff, 0.0,
            "Law 46.1 violated: cold 1,024-frame micro-burst differed from full-zone transform by {max_diff:e}"
        );

        // Warm all 4 zones (~192 KB each in Tier-B) into tight 400 KB LRU budget (~2 zones capacity)
        for zone in &zones {
            let _ = warm_zone_from_onset_into_lru(
                zone,
                onset_n0,
                WaveImageTier::TierBQ15BlockFloat,
                &mut lru,
            )
            .unwrap();
            assert!(
                lru.current_ram_bytes <= lru.max_ram_bytes,
                "LRU exceeded budget: {} > {}",
                lru.current_ram_bytes,
                lru.max_ram_bytes
            );
        }
        assert!(lru.eviction_count >= 2);
        let warm_hit = stream_cold_note_on_first_block(
            &zones[3],
            onset_n0,
            WaveImageTier::TierBQ15BlockFloat,
            &mut lru,
        )
        .unwrap();
        assert!(warm_hit.served_from_lru);
        assert_eq!(warm_hit.frames_read_from_source, 0);

        assert_eq!(
            count_open_file_descriptors(),
            fd_before,
            "Micro-burst + LRU warm paging leaked file descriptors"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn law47_pure_rust_rfc1951_deflate_pkzip_eocd_drm_guard_and_4buffer_dual_real_arena() {
        let dir = std::env::temp_dir().join(format!(
            "sc-law47-pkzip-arena-{}-{}",
            std::process::id(),
            4702
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let sr = 44_100_u32;
        let frames = 22_050_usize;
        let mut left = vec![0.0_f32; frames];
        let mut right = vec![0.0_f32; frames];
        let lead_frames = 2_205_usize; // 50 ms room lead-in before note strike
        let true_b = 0.00052_f64;
        let f0 = 261.625_565_f64; // MIDI 60 (C4)
        for i in 0..frames {
            // Un-gated low room floor + converter DC asymmetry (+0.0032 L, -0.0021 R)
            let room = 0.000_04 * (((i * 73 + 19) % 97) as f64 / 48.5 - 1.0);
            let mut note_l = 0.0_f64;
            let mut note_r = 0.0_f64;
            if i >= lead_frames {
                let t = ((i - lead_frames) as f64) / f64::from(sr);
                let env = (-2.6 * t).exp();
                for p in 1..=11_usize {
                    if p == 7 {
                        continue; // 1/7 hammer-strike comb node missing 7th partial!
                    }
                    let pf = p as f64;
                    let fp = f0 * pf * (1.0 + true_b * pf * pf).sqrt();
                    note_l += (0.30 / pf) * env * (TAU * fp * t).sin();
                    // Spaced-mic decorrelated right channel (rho_LR < 0.5 -> independent planes locked)
                    note_r += (0.28 / pf) * env * (TAU * fp * t + 1.45 * pf).sin();
                }
            }
            left[i] = (0.0032 + room + note_l) as f32;
            right[i] = (-0.0021 - room + note_r) as f32;
        }

        let wav_store = build_wav_extensible_24bit_stereo(&left, &right, sr);
        let wav_deflate = build_wav_extensible_24bit_stereo(&right, &left, sr);
        let preset_xml = b"<DecentSampler><groups><group/></groups></DecentSampler>";
        let archive_bytes = build_mixed_pkzip_dslibrary(&[
            ("Samples/grand_store_C4.wav", &wav_store, false),
            ("Samples/grand_deflate_C4.wav", &wav_deflate, true),
            ("Grand.dspreset", preset_xml, true),
        ]);
        let lib_path = dir.join("CleanGrand.dslibrary");
        std::fs::write(&lib_path, &archive_bytes).unwrap();

        let files_before: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
        assert_eq!(files_before.len(), 1);

        // Reject .dsproduct DRM container cleanly
        let drm_path = dir.join("LockedCommercial.dsproduct");
        std::fs::write(&drm_path, &archive_bytes).unwrap();
        let drm_err = mount_pkzip_dslibrary_zero_handle(&drm_path);
        assert!(matches!(
            drm_err,
            Err(DsPreflightError::EncryptedDsProductUnsupported(_))
        ));
        std::fs::remove_file(&drm_path).unwrap();

        let mounted = mount_pkzip_dslibrary_zero_handle(&lib_path).unwrap();
        assert_eq!(mounted.len(), 2);
        assert_eq!(mounted[0].format_tag, 0xFFFE);

        let p_store = transient_read_planar_frames(&mounted[0], 0, frames).unwrap();
        let p_deflate = transient_read_planar_frames(&mounted[1], 0, frames).unwrap();
        assert_eq!(p_store[0].len(), frames);
        assert_eq!(p_deflate[0].len(), frames);
        // Deflated entry swapped L/R — verify bit-exact round-trip parity against stored entry!
        assert_eq!(p_store[0], p_deflate[1]);
        assert_eq!(p_store[1], p_deflate[0]);

        // Zero extracted temporary files created on disk
        let files_after: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
        assert_eq!(files_after.len(), 1);

        // Lift into 4-Buffer Dual-Real Stereo Arena and verify all 4 Studio-Tape Forensics detectors
        let kernel = PrecomputedMcltKernel1024::new();
        let arena = lift_stereo_zone_to_flat_arena(
            String::from("grand_store_C4"),
            60,
            24,
            &p_store[0],
            &p_store[1],
            sr,
            &kernel,
        );
        assert_eq!(arena.slab_buffer_count(), 4);
        assert!(
            (arena.forensics.dc_left - 0.0032).abs() < 0.0005
                && (arena.forensics.dc_right - (-0.0021)).abs() < 0.0005,
            "DC bias detector drifted: L={} R={}",
            arena.forensics.dc_left,
            arena.forensics.dc_right
        );
        assert!(
            (1_950..=2_250).contains(&arena.forensics.playable_onset_frame),
            "Room-calibrated onset expected near 2205 - 110 frames, got {}",
            arena.forensics.playable_onset_frame
        );
        assert!(
            arena.forensics.independent_stereo_planes_locked,
            "Spaced-mic stereo pair must lock independent complex planes"
        );
        assert!(
            (arena.forensics.stiff_inharmonicity_b - true_b).abs() < 0.00018,
            "1/7 strike-node-immune stiffness B expected near {true_b}, got {}",
            arena.forensics.stiff_inharmonicity_b
        );

        let (rec_l, rec_r) = render_stereo_slice_from_arena(&arena, 0, frames, false, &kernel);
        let (snr_l, _, _) = snr_and_pearson_f32(&p_store[0], &rec_l);
        let (snr_r, _, _) = snr_and_pearson_f32(&p_store[1], &rec_r);
        assert!(
            snr_l >= 75.0 && snr_r >= 75.0,
            "4-Buffer Dual-Real Stereo Arena expected >= 75 dB SNR, got L={snr_l:.2} R={snr_r:.2}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
