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

fn decode_rfc9639_utf8_u32(bytes: &[u8]) -> Option<u32> {
    let b0 = *bytes.first()?;
    let (len, mut acc) = if b0 < 0x80 {
        (1usize, u32::from(b0))
    } else if (b0 & 0xE0) == 0xC0 {
        (2usize, u32::from(b0 & 0x1F))
    } else if (b0 & 0xF0) == 0xE0 {
        (3usize, u32::from(b0 & 0x0F))
    } else if (b0 & 0xF8) == 0xF0 {
        (4usize, u32::from(b0 & 0x07))
    } else if (b0 & 0xFC) == 0xF8 {
        (5usize, u32::from(b0 & 0x03))
    } else if (b0 & 0xFE) == 0xFC {
        (6usize, u32::from(b0 & 0x01))
    } else {
        return None;
    };
    if bytes.len() != len {
        return None;
    }
    for &cont in &bytes[1..] {
        if (cont & 0xC0) != 0x80 {
            return None;
        }
        acc = (acc << 6) | u32::from(cont & 0x3F);
    }
    Some(acc)
}

#[test]
fn flac_utf8_extended_frame_indices_and_mp3_nan_rail_sanitization() {
    for &(frame_idx, expected_len) in &[
        (0u32, 1usize),
        (0x7F, 1),
        (0x80, 2),
        (0x7FF, 2),
        (0x800, 3),
        (0xFFFF, 3),
        (0x1_0000, 4),
        (0x1F_FFFF, 4),
        (0x20_0000, 5),
        (0x3FF_FFFF, 5),
        (0x400_0000, 6),
        (0x7FFF_FFFF, 6),
    ] {
        let coded = flac_utf8_index(frame_idx);
        assert_eq!(coded.len(), expected_len);
        assert_eq!(decode_rfc9639_utf8_u32(&coded), Some(frame_idx));
    }

    let hostile_lr = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        -f32::MAX,
        0.25,
    ];
    let mp3 = encode_stereo_mp3_320kbps_48khz(&hostile_lr);
    assert_eq!(mp3.len(), 960);
    assert_eq!(&mp3[0..4], &[0xFF, 0xFB, 0xE4, 0x04]);

    let flac = encode_stereo_flac_lossless(&hostile_lr, 48_000);
    assert!(flac.starts_with(b"fLaC"));
}

#[test]
fn recent_media_menu_and_playlist_switching_swap_vxs_and_wav_backing_cleanly()
-> Result<(), PlayerError> {
    let vxs = build_synthetic_vxs_test_fixture()?;
    let player = VxStagePlayer::open(vxs, 48_000, SpeakerLayout::Stereo2_0)?;
    let mut app = NativeVxPlayerApp::new_idle(player);

    app.open_vxs_stream_title("TrackA.vxs");
    let wav_bytes = encode_stereo_wav_24bit(&vec![0.5f32; 512], 48_000, false);
    app.load_imported_audio_bytes("TrackB.wav", &wav_bytes)?;

    assert_eq!(
        app.recent_media,
        vec![String::from("TrackB.wav"), String::from("TrackA.vxs")]
    );
    assert!(app.imported_pcm_clip.is_some());

    // Selecting playlist[0] ("TrackA.vxs") must clear imported_pcm_clip so .vxs renders instead of WAV.
    app.handle_control_action(PlayerControlId::SelectPlaylistIndex(0))?;
    assert_eq!(app.active_media_title.as_deref(), Some("TrackA.vxs"));
    assert!(app.imported_pcm_clip.is_none());

    // Selecting Open Recent Media slot 0 ("TrackB.wav") must activate playlist[1] ("TrackB.wav") and restore WAV clip.
    app.handle_control_action(PlayerControlId::SelectRecentMediaIndex(0))?;
    assert_eq!(app.active_media_title.as_deref(), Some("TrackB.wav"));
    assert_eq!(app.current_playlist_index, Some(1));
    assert!(app.imported_pcm_clip.is_some());

    // PreviousTrack -> TrackA.vxs (no imported clip), NextTrack -> TrackB.wav (imported clip restored).
    app.handle_control_action(PlayerControlId::PreviousTrack)?;
    assert_eq!(app.active_media_title.as_deref(), Some("TrackA.vxs"));
    assert!(app.imported_pcm_clip.is_none());

    app.handle_control_action(PlayerControlId::NextTrack)?;
    assert_eq!(app.active_media_title.as_deref(), Some("TrackB.wav"));
    assert!(app.imported_pcm_clip.is_some());
    Ok(())
}

#[test]
fn ltc_bounds_lr4_crossover_bezier_and_aes67_hostile_inputs_stay_finite() -> Result<(), PlayerError>
{
    assert!(LtcBiphaseEncoder::new(u32::MAX).is_err());
    assert!(LtcBiphaseEncoder::new(100).is_err());
    assert!(LtcBiphaseDecoder::new(u32::MAX).is_err());

    // Non-BCD unit nibble (0x0E = 14) and out-of-range super_frame (35) must fail LTC 80-bit decode
    assert!(SmpteTimecode::decode_ltc_80bit(0x0E).is_err());
    let over_frame_word = (3u128 << 8) | 5u128; // super_frame = 35 >= 30
    assert!(SmpteTimecode::decode_ltc_80bit(over_frame_word).is_err());

    let mut xover = LinkwitzRiley4Crossover::new(70.0, 100.0);
    for _ in 0..256 {
        let (lo, hi) = xover.split(0.25);
        assert!(lo.is_finite() && hi.is_finite() && lo.abs() <= 2.0 && hi.abs() <= 2.0);
    }
    let mut xover_nan = LinkwitzRiley4Crossover::new(f64::NAN, 0.0);
    let (lo_n, hi_n) = xover_nan.split(0.5);
    assert!(lo_n.is_finite() && hi_n.is_finite());

    let y_bez = eval_causal_bezier_y_at_u(0.5, 0.25, f64::NAN, 0.75, f64::INFINITY, f64::NAN, 1.0);
    assert!(y_bez.is_finite());

    let mut pkt = Aes67RtpPacketizer::new(1);
    let mut dst = [0u8; 24];
    let n = pkt.pack_l24_packet(&[f32::NAN, f32::INFINITY, 1.0e-30, -0.5], 2, &mut dst)?;
    let (_, _, unpacked) = unpack_aes67_l24_packet(&dst[..n])?;
    assert_eq!(unpacked.len(), 4);
    assert_eq!(unpacked[0], 0.0);
    assert_eq!(unpacked[1], 0.0);
    assert_eq!(unpacked[2], 0.0);
    assert!((unpacked[3] + 0.5).abs() < 2e-7);
    Ok(())
}

#[test]
fn qms_vrr_ceiling_fractional_multiples_and_missed_sync_ltc_rate_stability() -> Result<(), SyncError>
{
    let dur = 3_600 * FLICKS_PER_SECOND;

    // 1. 23.976 fps on 120.00 Hz and 240.00 Hz VRR TVs must recommend 119.88 Hz and 239.76 Hz
    //    exact 5x/10x multiples rather than integer 120/240 Hz (which causes 1001-frame drift).
    let p_23976_120 = negotiate_display_sync(
        dur,
        None,
        FrameRateSpec::FILM_23_976,
        dur,
        None,
        FrameRateSpec::TV_HFR_120,
        true,
        0,
        false,
    )?;
    assert_eq!(
        p_23976_120.cadence,
        TvRefreshCadence::RecommendQmsVrrTarget {
            optimal_vrr_hz: FrameRateSpec::HFR_119_88_NDF,
        }
    );

    let p_23976_240 = negotiate_display_sync(
        dur,
        None,
        FrameRateSpec::FILM_23_976,
        dur,
        None,
        FrameRateSpec::TV_240,
        true,
        0,
        false,
    )?;
    assert_eq!(
        p_23976_240.cadence,
        TvRefreshCadence::RecommendQmsVrrTarget {
            optimal_vrr_hz: FrameRateSpec::TV_239_76,
        }
    );

    // 2. 48 fps on 120 Hz VRR TV must recommend 96 Hz (2x 48), and PAL 50 fps on 60 Hz VRR TV
    //    must recommend 50 Hz (<= 60 Hz panel ceiling, never 100 Hz).
    let p_48_120 = negotiate_display_sync(
        dur,
        None,
        FrameRateSpec::DCI_HFR_48,
        dur,
        None,
        FrameRateSpec::TV_HFR_120,
        true,
        0,
        false,
    )?;
    assert_eq!(
        p_48_120.cadence,
        TvRefreshCadence::RecommendQmsVrrTarget {
            optimal_vrr_hz: FrameRateSpec::DCI_HFR_96,
        }
    );

    let p_pal50_60 = negotiate_display_sync(
        dur,
        None,
        FrameRateSpec::PAL_HFR_50,
        dur,
        None,
        FrameRateSpec::HFR_60,
        true,
        0,
        false,
    )?;
    assert_eq!(
        p_pal50_60.cadence,
        TvRefreshCadence::RecommendQmsVrrTarget {
            optimal_vrr_hz: FrameRateSpec::PAL_HFR_50,
        }
    );

    // 3. 30 fps on a 50 Hz VRR panel has no >= 48 Hz integer multiple <= 50 Hz, so negotiation
    //    must fall back to asymmetric pulldown rather than exceeding the 50 Hz panel ceiling.
    let p_30_50 = negotiate_display_sync(
        dur,
        None,
        FrameRateSpec::BROADCAST_30,
        dur,
        None,
        FrameRateSpec::PAL_HFR_50,
        true,
        0,
        false,
    )?;
    assert!(matches!(
        p_30_50.cadence,
        TvRefreshCadence::AsymmetricPulldownFallback { .. }
    ));

    // 4. Corrupted LTC sync word across one dropped frame must not poison 24.000 vs 23.976 fps
    //    automatic rate classification.
    let rate = FrameRateSpec::DCI_24;
    let mut enc = LtcBiphaseEncoder::new(48_000)?;
    let mut dec = LtcBiphaseDecoder::new(48_000)?;
    let mut pcm = Vec::new();
    for f in 0..12 {
        let tc = SmpteTimecode::from_total_frames(1_000 + f, rate)?;
        let before_len = pcm.len();
        enc.encode_frame(&tc, rate, &mut pcm)?;
        if f == 5 {
            // Zero out the trailing sync-word region of frame 5 to simulate a tape sync dropout.
            let wipe_start = pcm.len().saturating_sub((pcm.len() - before_len) / 5);
            for slot in &mut pcm[wipe_start..] {
                *slot = 0.0;
            }
        }
    }
    enc.flush_tail(&mut pcm);
    let events = dec.push_samples(&pcm);
    let final_event = events.last().ok_or(SyncError::EmptyPtsTable)?;
    assert_eq!(final_event.detected_rate, Some(FrameRateSpec::DCI_24));
    Ok(())
}
