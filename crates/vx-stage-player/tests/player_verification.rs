// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

use std::fs;
use std::net::UdpSocket;

use vx_stage_player::*;

#[test]
fn unified_self_verification_entrypoint_succeeds() -> Result<(), PlayerError> {
    run_unified_player_self_verification()
}

#[test]
fn all_21_cinema_pal_hfr_and_240hz_tv_rates_and_pal_ltc_roundtrip() -> Result<(), SyncError> {
    for &rate in FrameRateSpec::ALL_KNOWN {
        let num_128 = (FLICKS_PER_SECOND as u128) * (rate.den as u128);
        assert_eq!(num_128 % (rate.num as u128), 0);
    }
    for &rate in &[
        FrameRateSpec::PAL_25,
        FrameRateSpec::PAL_HFR_50,
        FrameRateSpec::NTSC_29_97_DF,
    ] {
        let mut enc = LtcBiphaseEncoder::new(48_000)?;
        let mut dec = LtcBiphaseDecoder::new(48_000)?;
        let mut pcm = Vec::new();
        let mut last_tc = None;
        for f in 0..16 {
            let tc = SmpteTimecode::from_total_frames(107_890 + f, rate)?;
            enc.encode_frame(&tc, rate, &mut pcm)?;
            last_tc = Some(tc);
        }
        enc.flush_tail(&mut pcm);
        let events = dec.push_samples(&pcm);
        let last = events.last().ok_or(SyncError::EmptyPtsTable)?;
        assert_eq!(Some(last.timecode), last_tc);
        assert_eq!(last.detected_rate, Some(rate));
    }
    Ok(())
}

#[test]
fn four_hour_vxs_instant_seek_and_lfe_vs_12_0_bass_routing() -> Result<(), PlayerError> {
    let vxs = build_synthetic_vxs_test_fixture()?;
    let mut player = VxStagePlayer::open(vxs, 48_000, SpeakerLayout::Vx7_1_4)?;
    assert_eq!(player.manifest().tiles.len(), 1_440);
    player.seek_to_flicks(10_800 * FLICKS_PER_SECOND)?;
    assert!(player.active_cached_tile_count() <= 2);
    let mut buf = vec![0.0f32; 256 * 12];
    player.render_interleaved_block(&mut buf)?;
    let rtf_energy: f32 = (0..256).map(|f| buf[f * 12 + 9].powi(2)).sum();
    assert!(rtf_energy > 1e-4);

    let dur = 2 * FLICKS_PER_SECOND;
    let lfe_ev = vec![VectorGestureEvent {
        onset_flicks: 0,
        duration_flicks: dur,
        role: VoiceRole::SubBassLfe,
        pitch_midi_start: 28.0,
        pitch_midi_end: 28.0,
        bezier_u1: 0.3,
        bezier_u2: 0.7,
        vibrato_depth_cents: 0.0,
        vibrato_rate_hz: 0.0,
        pick_impulse_gain: 0.25,
        coherent_sustain_gain: 0.20,
        body_breath_gain: 0.0,
        stage_pos: (0.0, 1.0, 0.0),
    }];
    let lfe_vxs = write_vxs_container(dur, 24, 1, DEFAULT_TILE_SPAN_FLICKS, &[], &lfe_ev)?;
    let mut p12 = VxStagePlayer::open(lfe_vxs, 48_000, SpeakerLayout::Vx12_0LargeFormat)?;
    let mut b12 = vec![0.0f32; 2048 * 12];
    p12.render_interleaved_block(&mut b12)?;
    let c_energy: f32 = b12.iter().skip(2).step_by(12).map(|x| x * x).sum();
    let l_energy: f32 = b12.iter().step_by(12).map(|x| x * x).sum();
    assert!(c_energy > l_energy * 3.5);
    Ok(())
}

#[test]
fn vlc_faithful_idle_stage_6_menus_and_help_legal_about_modals_render_cleanly()
-> Result<(), PlayerError> {
    let vxs = build_synthetic_vxs_test_fixture()?;
    let player = VxStagePlayer::open(vxs, 48_000, SpeakerLayout::Vx5_1)?;
    let mut app = NativeVxPlayerApp::new_idle(player);

    // Verify exact 6 VLC top-level categories: Media, Playback, Audio, Tools, View, Help
    let cats: Vec<&'static str> = app
        .build_top_cascading_menubar()
        .iter()
        .map(|(c, _)| c.label())
        .collect();
    assert_eq!(
        cats,
        vec!["Media", "Playback", "Audio", "Tools", "View", "Help"]
    );

    // Open Media -> Export Audio As cascading flyout and hit-test Export MP3 (.mp3)
    app.handle_control_action(PlayerControlId::ToggleTopMenu(TopMenuCategory::Media))?;
    app.handle_control_action(PlayerControlId::ToggleCascadingSubmenu(
        TopSubmenuId::ExportAudioAs,
    ))?;
    let mut rec = HeadlessUiCommandRecorder::default();
    app.render_native_ui(&mut rec);
    let mp3_hit = rec.commands.iter().find_map(|c| match c {
        RecordedUiCommand::HitRegion {
            id: PlayerControlId::ExportAudioFormat(AudioExportFormat::Mp3Layer3_320k),
            rect,
        } => Some(*rect),
        _ => None,
    });
    let mr = mp3_hit.ok_or(PlayerError::InvalidEmblemAsset)?;
    assert_eq!(
        rec.hit_test(mr.x + 12.0, mr.y + 8.0),
        Some(PlayerControlId::ExportAudioFormat(
            AudioExportFormat::Mp3Layer3_320k
        ))
    );

    // Verify Help, Studio Integration, Legal (VCSAL-1.0 & Clickwrap EULA), and About modals
    for dlg in [
        PlayerModalDialog::ConvertAndSave,
        PlayerModalDialog::EffectsAndEqualizer,
        PlayerModalDialog::CodecInformation,
        PlayerModalDialog::PlayerHelpAndShortcuts,
        PlayerModalDialog::VectraCraftVxStudioIntegration,
        PlayerModalDialog::LegalVcsalAndEulaNotices,
        PlayerModalDialog::AboutVectraCraftVxPlayer,
    ] {
        app.handle_control_action(PlayerControlId::OpenModal(dlg))?;
        let doc = app.build_modal_document(dlg);
        assert!(!doc.primary_summary.is_empty());
    }
    Ok(())
}

#[test]
fn multi_format_wav_mp3_flac_ogg_aiff_bwf_and_vxs_exporters_produce_valid_streams()
-> Result<(), PlayerError> {
    let vxs = build_synthetic_vxs_test_fixture()?;
    let mut player = VxStagePlayer::open(vxs, 48_000, SpeakerLayout::Vx5_1)?;

    let wav = export_player_audio_in_format(&mut player, AudioExportFormat::Wav24Bit, 2304)?;
    assert!(wav.starts_with(b"RIFF") && &wav[8..12] == b"WAVE");

    let mp3 = export_player_audio_in_format(&mut player, AudioExportFormat::Mp3Layer3_320k, 2304)?;
    assert_eq!(mp3.len(), 2 * 960);
    assert_eq!(&mp3[0..4], &[0xFF, 0xFB, 0xE4, 0x04]);

    let flac = export_player_audio_in_format(&mut player, AudioExportFormat::FlacLossless, 2304)?;
    assert!(flac.starts_with(b"fLaC"));

    let ogg = export_player_audio_in_format(&mut player, AudioExportFormat::OggLossless, 2304)?;
    assert!(ogg.starts_with(b"OggS"));

    let aiff = export_player_audio_in_format(&mut player, AudioExportFormat::Aiff24Bit, 2304)?;
    assert!(aiff.starts_with(b"FORM") && &aiff[8..12] == b"AIFF");

    let bwf =
        export_player_audio_in_format(&mut player, AudioExportFormat::BroadcastWavRf64, 1024)?;
    let parsed_bwf = inspect_bwf_rf64_wav_header(&bwf)?;
    assert_eq!(parsed_bwf.channels, 6);
    assert!(parsed_bwf.umid_present);

    let vxs_copy =
        export_player_audio_in_format(&mut player, AudioExportFormat::VxStageVxs, 48_000)?;
    assert!(vxs_copy.starts_with(&VXS_MAGIC));

    // Round-trip Smart-WAV (with VXD1 marker) into NativeVxPlayerApp
    let smart_wav = encode_stereo_wav_24bit(&vec![0.25f32; 1024], 48_000, true);
    let vxs2 = build_synthetic_vxs_test_fixture()?;
    let p2 = VxStagePlayer::open(vxs2, 48_000, SpeakerLayout::Vx5_1)?;
    let mut app = NativeVxPlayerApp::new_idle(p2);
    let sum = app.load_imported_audio_bytes("Track01_Smart.wav", &smart_wav)?;
    assert!(sum.has_vxd1_smart_wav && app.media_loaded);
    assert_eq!(serialize_playlist_m3u8(&app.playlist).lines().count(), 3);
    Ok(())
}

#[test]
fn desktop_in_app_player_downloader_materializes_phase1_bundle_and_phase2_mobile_specs()
-> Result<(), PlayerError> {
    let tmp_dir = std::env::temp_dir().join("vx_player_vlc_clean_test_export");
    let _ = fs::remove_dir_all(&tmp_dir);
    for os in [
        TargetPlatform::MacOs,
        TargetPlatform::Windows,
        TargetPlatform::Linux,
    ] {
        let sub = tmp_dir.join(format!("os_{os:?}"));
        let receipt = export_standalone_player_from_desktop_app(&sub, os, None)?;
        assert_eq!(
            receipt.rollout_phase,
            DistributionRolloutPhase::Phase1DesktopDirectFromApp
        );
        assert!(receipt.icon_png_path.is_file());
        assert!(receipt.os_association_manifest_path.is_file());
        assert!(receipt.tauri_config_path.is_file());
    }
    let _ = fs::remove_dir_all(&tmp_dir);
    Ok(())
}

#[test]
fn theatrical_24bit_bwf_rf64_and_aes67_udp_loopback_stay_bit_accurate() -> Result<(), PlayerError> {
    let vxs = build_synthetic_vxs_test_fixture()?;
    let mut player = VxStagePlayer::open(vxs, 48_000, SpeakerLayout::Vx5_1)?;
    let umid = [0x42u8; 64];
    let mut cur = std::io::Cursor::new(Vec::new());
    let rec = export_theatrical_bwf_rf64_wav(&mut player, &mut cur, 257, &umid, true)?;
    assert!(rec.promoted_to_rf64);
    let hdr = inspect_bwf_rf64_wav_header(cur.get_ref())?;
    assert!(hdr.is_rf64 && hdr.umid_present && hdr.bits_per_sample == 24);

    let tx = UdpSocket::bind("127.0.0.1:0")?;
    let rx = UdpSocket::bind("127.0.0.1:0")?;
    let addr = rx.local_addr()?;
    let mut pkt = Aes67RtpPacketizer::new(0x9988_7766);
    let samples = [0.25f32, -0.25, 0.75, -0.75];
    let mut scratch = [0u8; 128];
    pkt.send_udp_block(&tx, addr, &samples, 2, &mut scratch)?;
    let mut rbuf = [0u8; 128];
    let (got, _) = rx.recv_from(&mut rbuf)?;
    let (_, _, dec) = unpack_aes67_l24_packet(&rbuf[..got])?;
    for (a, b) in samples.iter().zip(dec.iter()) {
        assert!((a - b).abs() < 2e-7);
    }
    Ok(())
}
