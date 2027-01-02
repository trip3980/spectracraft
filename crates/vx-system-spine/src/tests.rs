// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! End-to-end cross-crate integration and Living 4-Kit synchronization tests (`9 / 9`).

use super::*;
use core::f32::consts::PI;
use std::fs;
use vx_recorder::{
    decode_vxd1_smart_wav, AudioEndpointDirection, CMD_TRANSPORT_RECORD_READY, CMD_TRANSPORT_TOGGLE,
};

#[test]
fn test_spine_01_living_c99_headers_and_rust_cores_are_100_pct_synchronized() {
    verify_living_system_abi_and_kit_sync()
        .unwrap_or_else(|e| panic!("ABI drift detected across living kits: {e:?}"));
}

#[test]
fn test_spine_02_imported_engine_guitar_clip_gets_xlr_hum_removal_with_zero_frame_offset() {
    let fs = 48_000_u32;
    let frames = 48_000_usize;
    let onset = 18_000_usize;

    let mut clean_guitar = Vec::with_capacity(frames);
    let mut hum_contaminated = Vec::with_capacity(frames);
    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        let buzz = 0.0085 * (2.0 * PI * 60.02 * t + 0.3).sin()
            + 0.0045 * (2.0 * PI * 180.06 * t + 0.8).sin()
            + 0.0025 * (2.0 * PI * 1_000.0 * t).sin();
        let g = if n >= onset {
            let dt = ((n - onset) as f32) / (fs as f32);
            let env = ((n - onset) as f32 / 64.0).min(1.0) / (1.0 + 0.35 * dt);
            env * (0.22 * (2.0 * PI * 123.471 * dt).sin()
                + 0.20 * (2.0 * PI * 184.997 * dt + 0.4).sin()
                + 0.18 * (2.0 * PI * 246.942 * dt + 0.9).sin()
                + 0.15 * (2.0 * PI * 369.994 * dt + 1.3).sin()
                + 0.13 * (2.0 * PI * 493.883 * dt + 1.7).sin()
                + 0.11 * (2.0 * PI * 739.989 * dt + 2.1).sin())
        } else {
            0.0
        };
        clean_guitar.push(g);
        hum_contaminated.push(g + buzz);
    }

    let cfg = VxUniversalCaptureConfig::musician_xlr_hiz_interface_default(fs, true);
    let report = condition_imported_engine_clip_latency_aligned(&hum_contaminated, 1, cfg)
        .unwrap_or_else(|e| panic!("{e}"));

    // Exact sample count & zero frame offset check!
    assert_eq!(report.aligned_samples.len(), clean_guitar.len());
    assert_eq!(report.detected_mains_hum_hz, 60);
    assert!(report.hum_canceler_locked);
    assert_eq!(
        report.overall_content_kind,
        VxRecordedContentKind::PolyphonicInstrumentsOrMusic
    );
    // Firewall B protects imported guitar track from walkie-talkie vocal-stroke rescue!
    assert!(!report.allow_vx_voice_rescue);

    // Verify frame-0 onset alignment and > 99.98% clean guitar correlation without manual shift!
    let mut sa = 0.0_f64;
    let mut sb = 0.0_f64;
    let mut sab = 0.0_f64;
    for i in onset..(frames - 1_024) {
        let a = clean_guitar[i] as f64;
        let b = report.aligned_samples[i] as f64;
        sa += a * a;
        sb += b * b;
        sab += a * b;
    }
    let r = sab / ((sa * sb).sqrt() + 1.0e-18);
    assert!(
        r > 0.9998,
        "Imported engine clip lost alignment or guitar fidelity: r={r}"
    );
    for w in &report.vxd1_hops {
        assert_eq!(w.sum_u32(), u32::from(VXD1_UNITY_WEIGHT_U16));
    }
}

#[test]
fn test_spine_03_end_to_end_live_capture_to_recorder_smart_wav_to_universal_speaker_driver() {
    let fs = 48_000_u32;
    let hw_mic = AudioDeviceDescriptor {
        device_id: String::from("usb_xlr_in"),
        display_name: String::from("Studio USB XLR Interface Input"),
        direction: AudioEndpointDirection::Input,
        channels: 2,
        sample_rate: fs,
        is_default: false,
    };
    let hw_spk = AudioDeviceDescriptor {
        device_id: String::from("car_sim_out"),
        display_name: String::from("Studio Monitor Output"),
        direction: AudioEndpointDirection::Output,
        channels: 2,
        sample_rate: fs,
        is_default: true,
    };

    let cap_cfg = VxUniversalCaptureConfig::smart_field_and_os_mic_default(fs, false);
    let mut bus = VxUnifiedStudioSignalBus::new(
        fs,
        cap_cfg,
        VxSpeakerSizeBucket::MidSizeCarOrSoundbar55Hz,
        &hw_mic,
        &hw_spk,
    )
    .unwrap_or_else(|e| panic!("{e}"));

    // Enable Dialogue Focus on the output speaker driver so live VXD1 vocal weights engage!
    let mut drv_cfg =
        VxUniversalDriverConfig::from_bucket(VxSpeakerSizeBucket::MidSizeCarOrSoundbar55Hz, fs);
    drv_cfg.dialogue_focus_gain = 0.65;
    bus.speaker_driver.update_config(drv_cfg);

    // Arm track -> Record button enters `RecordReady` (`#1820`) -> Spacebar begins recording!
    bus.track_state.record_arm = true;
    assert_eq!(
        bus.dispatch_transport_command(CMD_TRANSPORT_RECORD_READY),
        TransportTransitionEffect::PrimeInputStreamRecordReady
    );
    assert!(matches!(
        bus.dispatch_transport_command(CMD_TRANSPORT_TOGGLE),
        TransportTransitionEffect::BeginRecordingPass { .. }
    ));

    let temp_dir = std::env::temp_dir().join(format!("vx_spine_e2e_{}", std::process::id()));
    let _ = fs::create_dir_all(&temp_dir);
    let rec_cfg = VxRecordSessionConfig::new(&temp_dir, 1, "Vocal Bus", 1, fs, 2)
        .unwrap_or_else(|e| panic!("{e}"));
    let mut take_session = VxStreamingTakeSession::new(rec_cfg);
    let atomic_fs = StdAtomicTakeFs::new();

    let mut drain_scratch = vec![0.0_f32; 1_024];
    let mut mon_scratch = vec![0.0_f32; 512];

    // Stream 16 blocks of 256 stereo frames (`4,096` frames) through Capture -> Ring -> Disk + Cushion -> Speaker Driver!
    for hop in 0..16_usize {
        let mut in_lr = vec![0.0_f32; 512];
        for k in 0..256 {
            let n = hop * 256 + k;
            let t = (n as f32) / (fs as f32);
            let env = if (hop / 4) % 2 == 0 { 0.45 } else { 0.04 };
            let voice = env * (2.0 * PI * 190.0 * t).sin();
            in_lr[k * 2] = voice;
            in_lr[k * 2 + 1] = voice;
        }
        let pushed = bus.process_input_callback_rt(&mut in_lr);
        assert_eq!(pushed, 256);

        let drained = bus
            .drain_to_take_session(&mut take_session, &mut drain_scratch, &atomic_fs)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(drained, 256);

        let mut spk_out = vec![0.0_f32; 512];
        bus.process_speaker_output_callback_rt(&mut spk_out, None, &mut mon_scratch);
        assert!(spk_out.iter().all(|s| s.is_finite() && s.abs() <= 0.99));
    }

    // Non-stopping live punch-out (`#1265`): transport stays `Playing` while take seals to disk!
    let punch_fx = bus.dispatch_transport_command(CMD_TRANSPORT_RECORD_READY);
    assert!(matches!(
        punch_fx,
        TransportTransitionEffect::SealTakeAndKeepPlaying { .. }
    ));
    assert_eq!(bus.current_transport_phase(), RecordTransportPhase::Playing);

    let takes = take_session
        .finish(&atomic_fs)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(takes.len(), 1);

    // Verify recorded Smart-WAV plays back through `lookup_take_vxd1_vocal_weight_at_frame` -> Speaker Driver!
    let raw_wav = fs::read(&takes[0].file_path).unwrap_or_else(|e| panic!("{e}"));
    let decoded = decode_vxd1_smart_wav(&raw_wav).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(decoded.interleaved_samples.len(), 4_096 * 2);

    let w_u16 = lookup_take_vxd1_vocal_weight_at_frame(&takes[0], 1_024);
    assert!(w_u16.is_some());
    let mut play_chunk = decoded.interleaved_samples[0..512].to_vec();
    bus.track_state.record_arm = false;
    bus.process_speaker_output_callback_rt(&mut play_chunk, w_u16, &mut mon_scratch);
    assert!(play_chunk.iter().all(|s| s.is_finite()));

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_spine_04_voicemeeter_virtual_loopback_blocks_live_monitor_feedback_in_unified_bus() {
    let vm_in = AudioDeviceDescriptor {
        device_id: String::from("vm_vaio"),
        display_name: String::from("VoiceMeeter Output (VB-Audio VoiceMeeter VAIO)"),
        direction: AudioEndpointDirection::Input,
        channels: 2,
        sample_rate: 48_000,
        is_default: true,
    };
    let vb_out = AudioDeviceDescriptor {
        device_id: String::from("vb_cable"),
        display_name: String::from("CABLE Input (VB-Audio Virtual Cable)"),
        direction: AudioEndpointDirection::Output,
        channels: 2,
        sample_rate: 48_000,
        is_default: true,
    };
    let mut bus = VxUnifiedStudioSignalBus::new(
        48_000,
        VxUniversalCaptureConfig::studio_archival_float32_default(48_000),
        VxSpeakerSizeBucket::FullRange20Hz,
        &vm_in,
        &vb_out,
    )
    .unwrap_or_else(|e| panic!("{e}"));

    assert!(bus.loopback_hazard_active);
    bus.track_state.record_arm = true;

    let mut hot_input = vec![0.5_f32; 512];
    let _ = bus.process_input_callback_rt(&mut hot_input);
    assert_eq!(bus.drift_cushion.available_frames(), 0);
}

#[test]
fn test_spine_05_all_four_living_foundation_kits_export_valid_self_updating_pkzip_bundles() {
    let kit_ids = [
        VxFoundationKitId::Kit1VxVoiceCommsOem,
        VxFoundationKitId::Kit2VxUniversalSpeakerDriver,
        VxFoundationKitId::Kit3VxUniversalInputCapture,
        VxFoundationKitId::Kit4VxUnifiedRecorderAndSpine,
    ];
    for id in kit_ids {
        let zip_bytes = export_living_foundation_kit_zip(
            id,
            Some(b"// live vx-voice-oem crate source"),
            Some(b"/* live vx_voice_oem.h */"),
        )
        .unwrap_or_else(|e| panic!("failed exporting {id:?}: {e:?}"));

        // Verify PKZIP magic (`PK\x03\x04`) and End-of-Central-Directory (`PK\x05\x06`) + embedded live manifest!
        assert_eq!(&zip_bytes[0..4], b"PK\x03\x04");
        let eocd_pos = zip_bytes.len() - 22;
        assert_eq!(&zip_bytes[eocd_pos..eocd_pos + 4], b"PK\x05\x06");

        let archive_str = String::from_utf8_lossy(&zip_bytes);
        assert!(archive_str.contains("KIT_PROVENANCE_AND_ABI_MANIFEST.json"));
        assert!(archive_str.contains("\"live_capture_stereo_sram_bytes\": 23224"));
        assert!(archive_str.contains("\"vxd1_partition_of_unity_u16\": 65535"));
    }
}

#[test]
fn test_spine_06_abi_referee_catches_simulated_c99_header_drift() {
    let broken_header = "#define VX_UNIVERSAL_CAPTURE_STATE_MAX_BYTES 1024U\n";
    let parsed = parse_c_define_usize(broken_header, "VX_UNIVERSAL_CAPTURE_STATE_MAX_BYTES")
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(parsed, 1024);
    assert!(VxUniversalCaptureState::state_size_bytes() > parsed);
}

#[test]
fn test_spine_07_firewall_b_comms_walkie_talkie_gate_consistency_across_all_modules() {
    let mut tel = VxCaptureHopTelemetry::zeroed();
    tel.content_class = VxCaptureContentClass::SoloSpeech as u8;
    let (_, _, _, rec_speech) = capture_telemetry_to_recorder_hop(&tel);
    assert!(allow_vx_voice_walkie_talkie_rescue(rec_speech));

    tel.content_class = VxCaptureContentClass::PolyphonicMusic as u8;
    let (_, _, _, rec_music) = capture_telemetry_to_recorder_hop(&tel);
    assert!(!allow_vx_voice_walkie_talkie_rescue(rec_music));

    tel.content_class = VxCaptureContentClass::SignalingTone as u8;
    let (_, _, _, rec_tone) = capture_telemetry_to_recorder_hop(&tel);
    assert!(!allow_vx_voice_walkie_talkie_rescue(rec_tone));
}

#[test]
fn test_spine_08_unified_whitepaper_laws_1_to_70_and_speaker_preview_sync_across_all_4_kits() {
    let sr = 48_000_u32;
    let mut clip = Vec::with_capacity(9_600);
    for n in 0..4_800 {
        let t = (n as f32) / (sr as f32);
        let s = 0.25 * (2.0 * PI * 220.0 * t).sin();
        clip.push(s);
        clip.push(s);
    }
    let drv_cfg =
        VxUniversalDriverConfig::from_bucket(VxSpeakerSizeBucket::CompactLaptopOrMobile112Hz, sr);
    let preview = preview_speaker_driver_clip_latency_aligned(&clip, 2, drv_cfg)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(preview.len(), clip.len());
    assert!(preview.iter().all(|v| v.is_finite()));

    for kit in VxFoundationKitId::ALL {
        let zip_bytes = export_living_foundation_kit_zip(kit, None, None)
            .unwrap_or_else(|e| panic!("kit {kit:?} failed: {e:?}"));
        let records = vx_voice_oem::parse_and_verify_pkzip_entries(&zip_bytes)
            .unwrap_or_else(|e| panic!("CRC-32 verification failed on {kit:?}: {e:?}"));
        assert!(records.iter().any(|r| {
            r.relative_path == "docs/VECTRACRAFT_UNIFIED_MASTER_WHITEPAPER_LAWS_1_TO_70.md"
                && r.payload_len > 80_000
        }));
        let raw_text = String::from_utf8_lossy(&zip_bytes);
        assert!(raw_text.contains("10.5281/zenodo.25549024"));
        assert!(raw_text.contains("Laws 1–70"));
        assert!(raw_text.contains("Law 70"));
    }
}

#[test]
fn test_spine_09_cold_start_trimmed_guitar_clip_locks_from_trailing_pause_at_frame_0() {
    let fs = 44_100_u32;
    let play_frames = (fs as usize) * 2;
    let pause_frames = (fs as usize) / 2;
    let total = play_frames + pause_frames;

    let mut clean = vec![0.0_f32; total];
    let mut dirty = vec![0.0_f32; total];
    for n in 0..total {
        let t = (n as f32) / (fs as f32);
        let f0 = 60.03_f32;
        let buzz = 0.011 * (2.0 * PI * f0 * t + 0.4).sin()
            + 0.008 * (2.0 * PI * 3.0 * f0 * t + 1.0).sin()
            + 0.004 * (2.0 * PI * 11.0 * f0 * t - 0.5).cos()
            + 0.003 * (2.0 * PI * 1_000.0 * t + 0.2).sin();
        let g = if n < play_frames {
            // Loud chord starting immediately at frame 0 (`0.00 s` silent lead-in!)
            let env = 1.0 / (1.0 + 0.35 * t);
            env * (0.24 * (2.0 * PI * 123.471 * t).sin()
                + 0.20 * (2.0 * PI * 184.997 * t + 0.3).sin()
                + 0.17 * (2.0 * PI * 246.942 * t + 0.8).sin())
        } else {
            0.0
        };
        clean[n] = g;
        dirty[n] = g + buzz;
    }

    let cfg = VxUniversalCaptureConfig::musician_xlr_hiz_interface_default(fs, true);
    let rep = condition_imported_engine_clip_latency_aligned(&dirty, 1, cfg)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(rep.detected_mains_hum_hz, 60);
    assert!(rep.hum_canceler_locked);

    let mut sig_e = 0.0_f64;
    let mut err_in = 0.0_f64;
    let mut err_out = 0.0_f64;
    for i in 0..play_frames {
        let c = clean[i] as f64;
        let d = dirty[i] as f64;
        let o = rep.aligned_samples[i] as f64;
        sig_e += c * c;
        err_in += (d - c) * (d - c);
        err_out += (o - c) * (o - c);
    }
    let gain_db = 10.0 * (sig_e / err_out).log10() - 10.0 * (sig_e / err_in).log10();
    assert!(
        gain_db > 30.0,
        "Expected > 30 dB frame-0 hum cancellation on cold-start trimmed clip, got {gain_db:.2} dB"
    );
}

#[test]
fn test_spine_10_golden_flight_recorder_five_crate_seam_torture_roundtrip() {
    use vx_recorder::{
        RecordBitDepth, StdAtomicTakeFs, VxInputConditioningMode, VxRecordSessionConfig,
        VxStreamingTakeSession,
    };

    let fs = 48_000_u32;
    let odd_frames = 4_099_usize;
    let mut raw_clip = Vec::with_capacity(odd_frames);
    for n in 0..odd_frames {
        if n == 777 {
            raw_clip.push(f32::NAN);
            continue;
        }
        let t = (n as f32) / (fs as f32);
        let hum = 0.012 * (2.0 * PI * 60.0 * t).sin();
        let note = 1.24 * (2.0 * PI * 220.0 * t).sin() + 0.18 * (2.0 * PI * 440.0 * t).sin();
        raw_clip.push((note + hum).clamp(-0.9999, 0.9999));
    }

    let cap_cfg = VxUniversalCaptureConfig::musician_xlr_hiz_interface_default(fs, true);
    let cond = condition_imported_engine_clip_latency_aligned(&raw_clip, 1, cap_cfg)
        .unwrap_or_else(|e| panic!("capture seam failed: {e}"));
    assert_eq!(cond.aligned_samples.len(), odd_frames);
    assert!(cond.aligned_samples.iter().all(|x| x.is_finite()));

    let tmp_dir =
        std::env::temp_dir().join(format!("vx_flight_recorder_seam10_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    let _ = fs::create_dir_all(&tmp_dir);
    let mut rec_cfg = VxRecordSessionConfig::new(&tmp_dir, 1, "FlightSeam", 1, fs, 1)
        .unwrap_or_else(|e| panic!("{e}"));
    rec_cfg.bit_depth = RecordBitDepth::Pcm24Le;
    rec_cfg.max_frames_per_segment = 1_500;
    rec_cfg.conditioning_mode = VxInputConditioningMode::Stage0UniversalHermiteDeclip;

    let atomic_fs = StdAtomicTakeFs::new();
    let mut session = VxStreamingTakeSession::new(rec_cfg);
    session
        .write_interleaved_frames(&cond.aligned_samples[..2_000], &atomic_fs)
        .unwrap_or_else(|e| panic!("{e}"));
    session
        .write_interleaved_frames(&cond.aligned_samples[2_000..], &atomic_fs)
        .unwrap_or_else(|e| panic!("{e}"));
    let takes = session.finish(&atomic_fs).unwrap_or_else(|e| panic!("{e}"));
    assert!(takes.len() >= 3);

    let mut decoded_all = Vec::new();
    for seg in &takes {
        let raw_wav = fs::read(&seg.file_path).unwrap_or_else(|e| panic!("{e}"));
        let dec = decode_vxd1_smart_wav(&raw_wav).unwrap_or_else(|e| panic!("{e}"));
        decoded_all.extend_from_slice(&dec.interleaved_samples);
    }
    assert_eq!(decoded_all.len(), odd_frames);
    assert!(decoded_all.iter().all(|x| x.is_finite()));

    let drv_cfg =
        VxUniversalDriverConfig::from_bucket(VxSpeakerSizeBucket::CompactLaptopOrMobile112Hz, fs);
    let drv_preview = preview_speaker_driver_clip_latency_aligned(&decoded_all, 1, drv_cfg)
        .unwrap_or_else(|e| panic!("driver seam failed: {e}"));
    assert_eq!(drv_preview.len(), odd_frames);
    assert!(drv_preview.iter().all(|x| x.is_finite()));
    let _ = fs::remove_dir_all(&tmp_dir);
}
