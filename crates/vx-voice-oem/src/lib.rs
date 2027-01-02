#![forbid(unsafe_code)]

//! VectraCraft `vx-voice-oem` (v3.2) — Clean-Invariance ("Dollar-Bill") Physical Vocal-Stroke
//! Restoration Engine, In-App Foundation White Paper Lab, Voice-Only Pre-Ingest / Post-Stem
//! Vocal Stroke Rescue Conditioner, and Zero-Dependency Deterministic `PKZIP` Starter Kit Bundler.

pub mod engine_primitives;
pub mod foundation_lab;
pub mod kit_zip;
pub mod media_stager;
pub mod oem_core;
pub mod oem_math_and_types;
pub mod vocal_rescue;

pub use engine_primitives::{
    analyze_audio_clip_for_engine_routing, count_clipped_plateaus, declip_mono_latency_aligned,
    declip_stereo_interleaved_latency_aligned, VxContentAnalysisReport, VxDeclipReport,
    VxDetectedAudioClass, VxUniversalHermiteDeclipper, VxZeroPhaseCola512,
    VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES,
};
pub use foundation_lab::{
    decode_mono_pcm_riff_wav_f32, evaluate_foundation_download_gate, VxFoundationDownloadTrack,
    VxFoundationGateDecision, VxFoundationLabTab, VxLegalDocPreview, VxListeningReelSpec,
    VxReelCuePoint, CHART_FEMALE_REL_PATH, CHART_MALE_REL_PATH, CMD_EXPORT_VX_VOICE_OEM_KIT,
    CMD_OPEN_VX_VOICE_LAB, CMD_TOGGLE_UNIVERSAL_HERMITE_DECLIP, CMD_TOGGLE_VOCAL_STROKE_RESCUE,
    EMBEDDED_LICENSE_COMMERCIAL, EMBEDDED_LICENSE_VCSAL_1_0, EMBEDDED_OEM_C99_HEADER,
    EMBEDDED_OEM_RUST_NO_STD_SOURCE, EMBEDDED_PERIPHERAL_NOTICE, EMBEDDED_PRIOR_ART_LEDGER,
    EMBEDDED_README_START_HERE, EMBEDDED_WHITEPAPER_V3_2, REEL_1_CUES, REEL_2_CUES, REEL_3_CUES,
    VX_VOICE_LISTENING_REELS,
};
pub use kit_zip::{
    assemble_vx_voice_oem_starter_kit_zip, build_deterministic_pkzip,
    parse_and_verify_pkzip_entries, vx_crc32_ieee, VxKitArchiveEntry, VxKitZipError,
    VxVerifiedZipRecord, VX_VOICE_KIT_13_ARCHIVE_PATHS, VX_VOICE_KIT_DEFAULT_ASSET_DIR,
    VX_VOICE_OEM_KIT_ZIP_FILENAME,
};
pub use media_stager::stage_kit_media_if_missing;
pub use oem_core::{
    vx_cos_f32, vx_exp_f32, vx_ln_f32, vx_pow10_f32, vx_sin_f32, vx_sqrt_f32, VxBiquad,
    VxOemEndpointProfile, VxVoiceOemConfig, VxVoiceOemState, VX_DECLIP_LOOKAHEAD_SAMPLES,
    VX_FFT_HOP, VX_FFT_LEN, VX_PITCH_DECIM_SAMPLES, VX_SPECTRUM_BINS, VX_TOTAL_LATENCY_SAMPLES,
};
pub use vocal_rescue::{
    process_mono_voice_clip_latency_aligned, verify_vocal_stroke_rescue_stage,
    vx_endpoint_profile_label, VxPipelineStage, VxTrackContentKind, VxVocalRescueRejection,
    ALL_VX_OEM_ENDPOINT_PROFILES,
};

#[cfg(test)]
mod foundation_integration_tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn crc32_matches_ieee_standard_check_value() {
        assert_eq!(vx_crc32_ieee(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn riff_wav_mono_decoder_mixes_stereo_channels_and_accepts_24bit_extensible() {
        // Build a 192 kHz, 2-channel, 24-bit WAVE_FORMAT_EXTENSIBLE (`0xFFFE`) buffer with
        // L = +0.25 (`+2,097,152`) and R = +0.75 (`+6,291,456`) -> mono mixdown MUST equal +0.50!
        let mut wav = Vec::new();
        let data_bytes = 6_u32; // 1 stereo 24-bit frame
        let fmt_len = 40_u32;
        let riff_len = 4 + (8 + fmt_len) + (8 + data_bytes);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&riff_len.to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&fmt_len.to_le_bytes());
        wav.extend_from_slice(&0xFFFE_u16.to_le_bytes()); // WAVE_FORMAT_EXTENSIBLE
        wav.extend_from_slice(&2_u16.to_le_bytes()); // 2 channels (stereo)
        wav.extend_from_slice(&192_000_u32.to_le_bytes()); // 192 kHz archival studio rate
        wav.extend_from_slice(&(192_000_u32 * 6).to_le_bytes());
        wav.extend_from_slice(&6_u16.to_le_bytes());
        wav.extend_from_slice(&24_u16.to_le_bytes()); // 24-bit
        wav.extend_from_slice(&22_u16.to_le_bytes()); // cbSize = 22
        wav.extend_from_slice(&24_u16.to_le_bytes()); // wValidBitsPerSample
        wav.extend_from_slice(&3_u32.to_le_bytes()); // dwChannelMask = FL | FR
                                                     // KSDATAFORMAT_SUBTYPE_PCM GUID (`00000001-0000-0010-8000-00AA00389B71`)
        wav.extend_from_slice(&[
            0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38,
            0x9B, 0x71,
        ]);
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_bytes.to_le_bytes());
        let l_i32 = 2_097_152_i32; // +0.25
        let r_i32 = 6_291_456_i32; // +0.75
        wav.extend_from_slice(&l_i32.to_le_bytes()[..3]);
        wav.extend_from_slice(&r_i32.to_le_bytes()[..3]);

        let (sr, bits, mono) =
            decode_mono_pcm_riff_wav_f32(&wav).expect("decode extensible stereo");
        assert_eq!(sr, 192_000);
        assert_eq!(bits, 24);
        assert_eq!(mono.len(), 1);
        assert!(
            (mono[0] - 0.50).abs() < 1.0e-5,
            "expected stereo L=0.25 + R=0.75 mono mixdown 0.50, got {}",
            mono[0]
        );
    }

    #[test]
    fn pkzip_builder_rejects_unsafe_paths_and_builds_deterministic_bytes() {
        let bad = [VxKitArchiveEntry {
            relative_path: "../escape.txt",
            payload: b"no",
        }];
        assert_eq!(
            build_deterministic_pkzip(&bad),
            Err(VxKitZipError::UnsafeEntryPath)
        );
        assert_eq!(
            build_deterministic_pkzip(&[]),
            Err(VxKitZipError::EmptyArchive)
        );

        let good = [
            VxKitArchiveEntry {
                relative_path: "kit/a.txt",
                payload: b"123456789",
            },
            VxKitArchiveEntry {
                relative_path: "kit/sub/b.bin",
                payload: &[0u8, 1, 2, 3, 255],
            },
        ];
        let z1 = build_deterministic_pkzip(&good);
        let z2 = build_deterministic_pkzip(&good);
        assert!(z1.is_ok());
        assert_eq!(z1, z2);

        if let Ok(bytes) = z1 {
            let parsed = parse_and_verify_pkzip_entries(&bytes);
            assert!(parsed.is_ok());
            if let Ok(records) = parsed {
                assert_eq!(records.len(), 2);
                assert_eq!(records[0].crc32, 0xCBF4_3926);
            }
            let mut tampered = bytes;
            tampered[8] = 8; // Deflate method != 0 (STORE)
            assert_eq!(
                parse_and_verify_pkzip_entries(&tampered),
                Err(VxKitZipError::MalformedZipHeader)
            );
        }

        for unsafe_path in [
            "C:/Windows/evil.dll",
            "kit/./evil.txt",
            "./evil.txt",
            "kit//evil.txt",
            "kit/evil\0.txt",
        ] {
            assert_eq!(
                build_deterministic_pkzip(&[VxKitArchiveEntry {
                    relative_path: unsafe_path,
                    payload: b"x",
                }]),
                Err(VxKitZipError::UnsafeEntryPath)
            );
        }
    }

    #[test]
    fn oem_math_intrinsics_guard_non_finite_and_extreme_angles() {
        assert_eq!(vx_sqrt_f32(f32::INFINITY), f32::INFINITY);
        assert_eq!(vx_sqrt_f32(f32::NAN), 0.0);
        let s = vx_sin_f32(1.0e12);
        assert!(s.is_finite() && (-1.0..=1.0).contains(&s));
        assert_eq!(vx_sin_f32(f32::INFINITY), 0.0);
        let p = vx_pow10_f32(f32::NAN);
        assert!((p - 1.0).abs() < 1.0e-6);
        assert_eq!(vx_ln_f32(f32::INFINITY), f32::INFINITY);
        assert_eq!(vx_ln_f32(f32::NAN), 0.0);
    }

    #[test]
    fn vocal_rescue_gate_allows_speech_and_blocks_instruments_and_full_mix() {
        assert_eq!(
            verify_vocal_stroke_rescue_stage(
                VxTrackContentKind::IsolatedSpeechOrDialogue,
                VxPipelineStage::Stage0PreIngest
            ),
            Ok(())
        );
        assert_eq!(
            verify_vocal_stroke_rescue_stage(
                VxTrackContentKind::IsolatedVocalStem,
                VxPipelineStage::PostStemSeparation
            ),
            Ok(())
        );
        assert_eq!(
            verify_vocal_stroke_rescue_stage(
                VxTrackContentKind::PolyphonicInstrumentTrack,
                VxPipelineStage::Stage0PreIngest
            ),
            Err(VxVocalRescueRejection::PolyphonicInstrumentsUnsupported)
        );
        assert_eq!(
            verify_vocal_stroke_rescue_stage(
                VxTrackContentKind::FullMixedMusicMaster,
                VxPipelineStage::Stage0PreIngest
            ),
            Err(VxVocalRescueRejection::FullMixRequiresStemSeparationFirst)
        );
        assert_eq!(
            verify_vocal_stroke_rescue_stage(
                VxTrackContentKind::IsolatedSpeechOrDialogue,
                VxPipelineStage::MasterBus
            ),
            Err(VxVocalRescueRejection::MasterBusStageUnsupported)
        );
    }

    #[test]
    fn latency_aligned_offline_voice_helper_preserves_exact_length_and_clean_unity() {
        let sr = 48_000u32;
        let len = 4_800usize;
        let mut studio_like = Vec::with_capacity(len);
        for n in 0..len {
            let t = (n as f32) / (sr as f32);
            let s = 0.22 * (2.0 * core::f32::consts::PI * 160.0 * t).sin()
                + 0.14 * (2.0 * core::f32::consts::PI * 480.0 * t).sin()
                + 0.08 * (2.0 * core::f32::consts::PI * 1900.0 * t).sin()
                + 0.04 * (2.0 * core::f32::consts::PI * 5200.0 * t).sin();
            studio_like.push(s);
        }
        let out = process_mono_voice_clip_latency_aligned(
            &studio_like,
            sr,
            VxOemEndpointProfile::FullRangeLuxurySpeaker,
        );
        assert_eq!(out.len(), studio_like.len());

        let mut num = 0.0f64;
        let mut da = 0.0f64;
        let mut db = 0.0f64;
        for i in 800..4000 {
            let a = f64::from(studio_like[i]);
            let b = f64::from(out[i]);
            num += a * b;
            da += a * a;
            db += b * b;
        }
        let r = num / (da.sqrt() * db.sqrt());
        assert!(
            r > 0.995,
            "Expected zero-lag clean correlation > 0.995, got {r}"
        );
    }

    #[test]
    fn latency_aligned_offline_voice_helper_sanitizes_non_finite_samples() {
        let mut dirty = vec![0.12_f32; 2048];
        dirty[17] = f32::NAN;
        dirty[513] = f32::INFINITY;
        dirty[1029] = f32::NEG_INFINITY;
        let out = process_mono_voice_clip_latency_aligned(
            &dirty,
            48_000,
            VxOemEndpointProfile::VoiceLoggingRecorder,
        );
        assert_eq!(out.len(), dirty.len());
        assert!(out.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn dual_track_foundation_gate_requires_acknowledgment() {
        let locked = evaluate_foundation_download_gate(
            VxFoundationDownloadTrack::ScienceAndPersonalTinkeringVcsal,
            false,
        );
        assert!(!locked.allow_kit_zip_download);

        let science = evaluate_foundation_download_gate(
            VxFoundationDownloadTrack::ScienceAndPersonalTinkeringVcsal,
            true,
        );
        assert!(science.allow_kit_zip_download);
        assert_eq!(
            science.active_license_spdx,
            "LicenseRef-VectraCraft-Source-Available-1.0"
        );

        let commercial = evaluate_foundation_download_gate(
            VxFoundationDownloadTrack::CommercialOemEvaluationAndLicensing,
            true,
        );
        assert!(commercial.allow_kit_zip_download);
        assert_eq!(
            commercial.active_license_spdx,
            "LicenseRef-VectraCraft-Commercial-Required"
        );
    }

    #[test]
    fn starter_kit_packager_packs_all_13_entries_with_valid_ieee_crc32_checksums() {
        let workspace_kit = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/vx_voice_foundation_oem_kit_v3_2");
        let zip_res = assemble_vx_voice_oem_starter_kit_zip(&workspace_kit);
        assert!(
            zip_res.is_ok(),
            "13-entry starter kit ZIP assembly failed: {zip_res:?}"
        );
        if let Ok(zip_bytes) = zip_res {
            let verified_res = parse_and_verify_pkzip_entries(&zip_bytes);
            assert!(
                verified_res.is_ok(),
                "13-entry PKZIP CRC-32 verification failed: {verified_res:?}"
            );
            if let Ok(records) = verified_res {
                assert_eq!(records.len(), 13);
                for (idx, expected_path) in VX_VOICE_KIT_13_ARCHIVE_PATHS.iter().enumerate() {
                    assert_eq!(records[idx].relative_path, *expected_path);
                    assert!(
                        records[idx].payload_len > 64,
                        "Archive entry {} unexpectedly small: {} bytes",
                        records[idx].relative_path,
                        records[idx].payload_len
                    );
                }
            }
        }
    }
}
