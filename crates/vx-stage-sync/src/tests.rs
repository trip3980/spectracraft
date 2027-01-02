// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Deterministic unit tests for `vx_stage_sync`.

use super::*;

#[test]
fn self_verification_entrypoint_succeeds() -> Result<(), SyncError> {
    run_sync_self_verification()
}

#[test]
fn all_21_rates_divide_flicks_with_zero_remainder() {
    for &rate in FrameRateSpec::ALL_KNOWN {
        let num_128 = (FLICKS_PER_SECOND as u128) * (rate.den as u128);
        assert_eq!(
            num_128 % (rate.num as u128),
            0,
            "Non-zero remainder on {}",
            rate.label
        );
    }
    for &audio_hz in &[
        8_000u64, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 88_200, 96_000, 176_400, 192_000,
    ] {
        assert_eq!(FLICKS_PER_SECOND % audio_hz, 0);
    }
}

#[test]
fn pal_25_and_50_ltc_parity_and_biphase_audio_roundtrip() -> Result<(), SyncError> {
    for &rate in &[FrameRateSpec::PAL_25, FrameRateSpec::PAL_HFR_50] {
        let mut enc = LtcBiphaseEncoder::new(48_000)?;
        let mut dec = LtcBiphaseDecoder::new(48_000)?;
        let mut audio = Vec::new();
        let mut expected_last = None;
        for f in 0..16 {
            let mut tc = SmpteTimecode::from_total_frames(90_000 + f, rate)?;
            tc.user_payload_24 = 0xAB_CD_EF;
            let word = tc.encode_ltc_80bit(rate)?;
            let zeros = 80 - (word & ((1u128 << 80) - 1)).count_ones();
            assert_eq!(
                zeros % 2,
                0,
                "PAL biphase parity bit failed to produce even zero count"
            );
            enc.encode_frame(&tc, rate, &mut audio)?;
            expected_last = Some(tc);
        }
        enc.flush_tail(&mut audio);
        let decoded = dec.push_samples(&audio);
        assert!(decoded.len() >= 14);
        let last = decoded.last().ok_or(SyncError::EmptyPtsTable)?;
        assert_eq!(Some(last.timecode), expected_last);
        assert_eq!(last.detected_rate, Some(rate));
    }
    Ok(())
}

#[test]
fn drop_frame_29_97_and_59_94_exact_hourly_count() -> Result<(), SyncError> {
    let tc_2997 = SmpteTimecode::from_total_frames(107_892, FrameRateSpec::NTSC_29_97_DF)?;
    assert_eq!(
        (
            tc_2997.hours,
            tc_2997.minutes,
            tc_2997.seconds,
            tc_2997.frame
        ),
        (1, 0, 0, 0)
    );
    assert_eq!(
        tc_2997.to_total_frames(FrameRateSpec::NTSC_29_97_DF)?,
        107_892
    );

    let tc_min1 = SmpteTimecode::from_total_frames(1_800, FrameRateSpec::NTSC_29_97_DF)?;
    assert_eq!((tc_min1.minutes, tc_min1.seconds, tc_min1.frame), (1, 0, 2));

    let tc_5994 = SmpteTimecode::from_total_frames(215_784, FrameRateSpec::HFR_59_94_DF)?;
    assert_eq!(
        (
            tc_5994.hours,
            tc_5994.minutes,
            tc_5994.seconds,
            tc_5994.frame
        ),
        (1, 0, 0, 0)
    );
    Ok(())
}

#[test]
fn hfr_120_and_240_st12_3_subframe_roundtrip() -> Result<(), SyncError> {
    for &rate in &[FrameRateSpec::TV_HFR_120, FrameRateSpec::TV_240] {
        for f in [0u64, 1, 3, 7, 119, 239, 14_405] {
            let tc = SmpteTimecode::from_total_frames(f, rate)?;
            let word = tc.encode_ltc_80bit(rate)?;
            let (decoded_tc, _, _) = SmpteTimecode::decode_ltc_80bit(word)?;
            assert_eq!(decoded_tc, tc);
            assert_eq!(decoded_tc.to_total_frames(rate)?, f);
        }
    }
    Ok(())
}

#[test]
fn modern_tv_120hz_240hz_pal_vrr_and_pullup_negotiation() -> Result<(), SyncError> {
    let dur_2h = 7_200 * FLICKS_PER_SECOND;
    let p120 = negotiate_display_sync(
        dur_2h,
        Some(172_800),
        FrameRateSpec::DCI_24,
        dur_2h,
        Some(172_800),
        FrameRateSpec::TV_HFR_120,
        false,
        0,
        true,
    )?;
    assert_eq!(
        p120.cadence,
        TvRefreshCadence::ExactIntegerPulldown {
            repeats_per_frame: 5
        }
    );
    assert_eq!(p120.audio_delay_offset_flicks, 2 * (FLICKS_PER_SECOND / 24));

    let dur_pal_pullup = 172_800 * (FLICKS_PER_SECOND / 25);
    let ppal = negotiate_display_sync(
        dur_2h,
        Some(172_800),
        FrameRateSpec::DCI_24,
        dur_pal_pullup,
        Some(172_800),
        FrameRateSpec::PAL_VRR_100,
        true,
        35,
        false,
    )?;
    assert_eq!(
        ppal.speed_strategy,
        TimelineSpeedStrategy::FrameForFramePull {
            num: dur_2h,
            den: dur_pal_pullup
        }
    );
    Ok(())
}

#[test]
fn live_pll_chases_projector_drift_with_zero_pitch_warble() -> Result<(), SyncError> {
    let dur = 3_600 * FLICKS_PER_SECOND;
    let plan = negotiate_display_sync(
        dur,
        None,
        FrameRateSpec::PAL_25,
        dur,
        None,
        FrameRateSpec::PAL_VRR_100,
        true,
        0,
        false,
    )?;
    let mut clock = VxStageSyncClock::new(48_000, &plan)?;
    let samples_per_pal_frame = 48_000 / 25;
    let mut proj_flicks: f64 = 0.0;
    let true_skew = 1.000_75;

    let mut last_state = clock.advance_audio_block(0);
    for _ in 0..400 {
        proj_flicks += ((FLICKS_PER_SECOND / 25) as f64) * true_skew;
        last_state = clock.advance_audio_block(samples_per_pal_frame);
        clock.observe_external_timecode(proj_flicks as u64, 1.0 / 25.0);
    }
    let err_ms =
        ((proj_flicks - (clock.source_pos_flicks_f64)).abs() / (FLICKS_PER_SECOND as f64)) * 1000.0;
    assert!(
        err_ms < 0.02,
        "PLL sync error {} ms exceeded 0.02 ms",
        err_ms
    );
    assert_eq!(last_state.acoustic_pitch_ratio, 1.0);
    Ok(())
}

#[test]
fn ltc_rejects_out_of_range_sample_rates_and_invalid_bcd_nibbles() {
    assert!(LtcBiphaseEncoder::new(u32::MAX).is_err());
    assert!(LtcBiphaseEncoder::new(4_000).is_err());
    assert!(LtcBiphaseDecoder::new(u32::MAX).is_err());
    assert!(SmpteTimecode::decode_ltc_80bit(0x0F).is_err());
    assert!(SmpteTimecode::decode_ltc_80bit(0x0A << 16).is_err());
    assert!(SmpteTimecode::decode_ltc_80bit((3u128 << 8) | 2u128).is_err());
}

#[test]
fn stage4_sync_guards_zero_rates_extreme_clocks_and_nan_ltc_streams() -> Result<(), SyncError> {
    let zero_den = FrameRateSpec {
        num: 24,
        den: 0,
        drop_frame: false,
        label: "bad-zero-den",
    };
    let tiny_rate = FrameRateSpec {
        num: 1,
        den: u64::MAX,
        drop_frame: false,
        label: "tiny-rate",
    };
    assert_eq!(
        tiny_rate.frame_duration_flicks()?,
        u64::MAX,
        "Extreme denominator must saturate Flicks duration cleanly"
    );

    let tc_zero = SmpteTimecode::from_total_frames(0, FrameRateSpec::DCI_24)?;
    assert_eq!(
        tc_zero.to_total_frames(zero_den),
        Err(SyncError::ZeroDenominator)
    );
    let mut enc = LtcBiphaseEncoder::new(8_000)?;
    let mut out = Vec::new();
    assert_eq!(
        enc.encode_frame(&tc_zero, zero_den, &mut out),
        Err(SyncError::ZeroDenominator)
    );
    assert!(out.is_empty());

    let mut dec_384 = LtcBiphaseDecoder::new(384_000)?;
    let hostile_samples = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        0.0,
        1.0e-30,
        -1.0e-30,
    ];
    let _ = dec_384.push_samples(&hostile_samples);

    let plan = DisplaySyncPlan {
        cadence: TvRefreshCadence::ExactIntegerPulldown {
            repeats_per_frame: 1,
        },
        speed_strategy: TimelineSpeedStrategy::FrameForFramePull {
            num: u64::MAX,
            den: 1,
        },
        audio_delay_offset_flicks: 0,
    };
    assert!(VxStageSyncClock::new(u32::MAX, &plan).is_err());
    assert!(VxStageSyncClock::new(4_000, &plan).is_err());
    let mut clock = VxStageSyncClock::new(384_000, &plan)?;
    let state = clock.advance_audio_block(u64::MAX);
    assert!(state.timeline_velocity.is_finite());
    assert!((0.5..=2.0).contains(&state.timeline_velocity));
    clock.observe_external_timecode(1_000_000, 1.0e308);
    let after = clock.advance_audio_block(480);
    assert!(after.timeline_velocity.is_finite());
    assert_eq!(after.acoustic_pitch_ratio, 1.0);
    Ok(())
}

#[test]
fn qms_vrr_ceiling_fractional_multiples_and_missed_sync_ltc_rate_stability() -> Result<(), SyncError>
{
    let dur = 3_600 * FLICKS_PER_SECOND;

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

    let rate = FrameRateSpec::DCI_24;
    let mut enc = LtcBiphaseEncoder::new(48_000)?;
    let mut dec = LtcBiphaseDecoder::new(48_000)?;
    let mut pcm = Vec::new();
    for f in 0..12 {
        let tc = SmpteTimecode::from_total_frames(1_000 + f, rate)?;
        let before_len = pcm.len();
        enc.encode_frame(&tc, rate, &mut pcm)?;
        if f == 5 {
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

#[test]
fn ltc_bcd_minutes_and_pal_ntsc_super_frame_exact_boundary_smoke_alarms() -> Result<(), SyncError> {
    assert!(LtcBiphaseDecoder::new(0).is_err());

    let valid_ntsc_29 = SmpteTimecode {
        hours: 23,
        minutes: 59,
        seconds: 59,
        frame: 29,
        drop_frame: false,
        color_frame: false,
        user_payload_24: 0,
    };
    let w_ntsc = valid_ntsc_29.encode_ltc_80bit(FrameRateSpec::BROADCAST_30)?;
    let (dec_ntsc, _, _) = SmpteTimecode::decode_ltc_80bit(w_ntsc)?;
    assert_eq!(dec_ntsc.minutes, 59);
    assert_eq!(dec_ntsc.frame, 29);

    let bad_m_units = (w_ntsc & !(0x0F_u128 << 32)) | (10_u128 << 32);
    assert!(matches!(
        SmpteTimecode::decode_ltc_80bit(bad_m_units),
        Err(SyncError::InvalidTimecodeField {
            field: "minutes_units_bcd",
            value: 10,
            max: 9
        })
    ));

    let bad_min_60 = (w_ntsc & !((0x07_u128 << 40) | (0x0F_u128 << 32))) | (6_u128 << 40);
    assert!(matches!(
        SmpteTimecode::decode_ltc_80bit(bad_min_60),
        Err(SyncError::InvalidTimecodeField {
            field: "minutes",
            value: 60,
            max: 59
        })
    ));

    let valid_pal_24 = SmpteTimecode {
        hours: 0,
        minutes: 0,
        seconds: 0,
        frame: 24,
        drop_frame: false,
        color_frame: false,
        user_payload_24: 0,
    };
    let w_pal = valid_pal_24.encode_ltc_80bit(FrameRateSpec::PAL_25)?;
    assert_eq!(SmpteTimecode::decode_ltc_80bit(w_pal)?.0.frame, 24);
    let bad_pal_25 = (w_pal & !((0x03_u128 << 8) | 0x0F_u128)) | (2_u128 << 8) | 5_u128;
    assert!(matches!(
        SmpteTimecode::decode_ltc_80bit(bad_pal_25),
        Err(SyncError::InvalidTimecodeField {
            field: "frame",
            value: 25,
            max: 24
        })
    ));
    Ok(())
}
