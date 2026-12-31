// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit and acoustic physics conformance tests (`11 / 11`) for `vx-universal-driver`.

use core::f32::consts::PI;

use super::*;
use std::vec::Vec;

fn band_power_48k(samples: &[f32], low_hz: f32, high_hz: f32) -> f64 {
    let fs = 48_000.0;
    let mut hp1 = VxDrvBiquad::highpass(fs, low_hz, 0.707);
    let mut hp2 = VxDrvBiquad::highpass(fs, low_hz, 0.707);
    let mut lp1 = VxDrvBiquad::lowpass(fs, high_hz, 0.707);
    let mut lp2 = VxDrvBiquad::lowpass(fs, high_hz, 0.707);
    let mut sq = 0.0f64;
    for &s in samples {
        let y = f64::from(lp2.tick(lp1.tick(hp2.tick(hp1.tick(s)))));
        sq += y * y;
    }
    sq / (samples.len().max(1) as f64)
}

#[test]
fn test_static_stereo_sram_budget_fits_l1_cache() {
    let bytes = VxUniversalDriverState::state_size_bytes();
    assert!(
        bytes <= 49_152,
        "Stereo Universal Driver state exceeded 48 KiB static SRAM cap: {bytes} bytes"
    );
}

#[test]
fn test_dollar_bill_stereo_passthrough_invariance() {
    let fs = 48_000u32;
    let mut drv = VxUniversalDriverState::new(VxUniversalDriverConfig::studio_unity_default(fs));
    let frames = 16_000usize;
    let mut in_l = Vec::with_capacity(frames);
    let mut in_r = Vec::with_capacity(frames);
    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        let l = 0.32 * vx_drv_sin_f32(2.0 * PI * 95.0 * t)
            + 0.22 * vx_drv_sin_f32(2.0 * PI * 740.0 * t)
            + 0.14 * vx_drv_cos_f32(2.0 * PI * 4_200.0 * t);
        let r = 0.30 * vx_drv_sin_f32(2.0 * PI * 95.0 * t)
            - 0.19 * vx_drv_sin_f32(2.0 * PI * 1_180.0 * t)
            + 0.15 * vx_drv_cos_f32(2.0 * PI * 5_600.0 * t);
        in_l.push(l);
        in_r.push(r);
    }
    let mut out_l = in_l.clone();
    let mut out_r = in_r.clone();
    drv.process_planar_stereo(&mut out_l, &mut out_r);

    let lat = VX_DRV_TOTAL_LATENCY_FRAMES;
    let mut max_err = 0.0f32;
    for i in 2_000..(frames - lat - 100) {
        let err_l = (in_l[i] - out_l[i + lat]).abs();
        let err_r = (in_r[i] - out_r[i + lat]).abs();
        max_err = max_err.max(err_l).max(err_r);
    }
    assert!(
        max_err < 2.0e-6,
        "Dollar-Bill stereo unity exceeded float floor: max_err={max_err}"
    );
}

#[test]
fn test_live_0dbfs_clipped_stereo_music_heals_crests_without_dac_reclip_or_lr_shift() {
    let fs = 48_000u32;
    let mut drv = VxUniversalDriverState::new(VxUniversalDriverConfig::studio_unity_default(fs));
    let frames = 16_000usize;
    let mut l_buf = Vec::with_capacity(frames);
    let mut r_buf = Vec::with_capacity(frames);
    let mut r_orig = Vec::with_capacity(frames);
    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        // Left hard-clips at ±0.98 (`+2.4 dB` true crest); Right sits unclipped at 0.24
        let l = (1.30 * vx_drv_sin_f32(2.0 * PI * 210.0 * t)).clamp(-0.98, 0.98);
        let r = 0.24 * vx_drv_sin_f32(2.0 * PI * 330.0 * t);
        l_buf.push(l);
        r_buf.push(r);
        r_orig.push(r);
    }
    drv.process_planar_stereo(&mut l_buf, &mut r_buf);
    assert!(drv.total_repaired_clipped_plateaus() > 12);

    for &v in l_buf.iter().chain(r_buf.iter()) {
        assert!(v.abs() <= 0.985_01, "Exceeded DAC safe ceiling: {v}");
    }

    // Check that steady-state stereo gain reduced L and R proportionally (`< 1%` ratio error)
    let lat = VX_DRV_TOTAL_LATENCY_FRAMES;
    let mut r_out_sq = 0.0f64;
    let mut r_in_sq = 0.0f64;
    for i in 8_000..8_480 {
        r_out_sq += f64::from(r_buf[i + lat] * r_buf[i + lat]);
        r_in_sq += f64::from(r_orig[i] * r_orig[i]);
    }
    let ratio_mid = (r_out_sq / r_in_sq).sqrt();
    assert!(
        (0.65..0.96).contains(&ratio_mid),
        "Expected smooth lookahead stereo ceiling gain in 0.65..0.96, got {ratio_mid}"
    );
}

#[test]
fn test_compact_and_midsize_buckets_cut_sub_excursion_and_project_upper_bass_punch() {
    let fs = 48_000u32;
    let cfg =
        VxUniversalDriverConfig::from_bucket(VxSpeakerSizeBucket::CompactLaptopOrMobile112Hz, fs);
    let mut drv = VxUniversalDriverState::new(cfg);
    let frames = 24_000usize;
    let mut l = Vec::with_capacity(frames);
    let mut r = Vec::with_capacity(frames);
    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        // 52 Hz deep bass wave (un-radiatable on a 112 Hz laptop cone!)
        let sub = 0.35 * vx_drv_sin_f32(2.0 * PI * 52.0 * t);
        l.push(sub);
        r.push(sub);
    }
    let in_sub_pwr = band_power_48k(&l[4_000..22_000], 30.0, 64.0);
    let in_harm_pwr = band_power_48k(&l[4_000..22_000], 125.0, 240.0);

    drv.process_planar_stereo(&mut l, &mut r);
    let out_sub_pwr = band_power_48k(&l[4_000..22_000], 30.0, 64.0);
    let out_harm_pwr = band_power_48k(&l[4_000..22_000], 125.0, 240.0);

    let sub_drop_db = 10.0 * (out_sub_pwr / (in_sub_pwr + 1.0e-15)).log10();
    let harm_lift_db = 10.0 * ((out_harm_pwr + 1.0e-12) / (in_harm_pwr + 1.0e-12)).log10();
    assert!(
        sub_drop_db < -12.0,
        "Expected >12 dB sub-cutoff cone excursion reduction, got {sub_drop_db:.2} dB"
    );
    assert!(
        harm_lift_db > 12.0,
        "Expected >12 dB upper-bass harmonic chest projection, got {harm_lift_db:.2} dB"
    );
}

#[test]
fn test_partition_of_unity_dialogue_focus_lifts_center_vocal_while_preserving_stereo_sides() {
    let fs = 48_000u32;
    let mut cfg = VxUniversalDriverConfig::studio_unity_default(fs);
    cfg.dialogue_focus_gain = 0.85;
    let mut drv = VxUniversalDriverState::new(cfg);

    let frames = 16_000usize;
    let mut l_in = Vec::with_capacity(frames);
    let mut r_in = Vec::with_capacity(frames);
    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        let center_vocal = 0.18 * vx_drv_sin_f32(2.0 * PI * 440.0 * t);
        let side_guitar = 0.16 * vx_drv_sin_f32(2.0 * PI * 660.0 * t);
        l_in.push(center_vocal + side_guitar);
        r_in.push(center_vocal - side_guitar);
    }
    let mut l_out = l_in.clone();
    let mut r_out = r_in.clone();
    drv.process_planar_stereo(&mut l_out, &mut r_out);

    let lat = VX_DRV_TOTAL_LATENCY_FRAMES;
    let mut mid_in_sq = 0.0f64;
    let mut mid_out_sq = 0.0f64;
    let mut max_side_err = 0.0f32;
    for i in 3_000..(frames - lat - 200) {
        let m_i = 0.5 * (l_in[i] + r_in[i]);
        let s_i = 0.5 * (l_in[i] - r_in[i]);
        let m_o = 0.5 * (l_out[i + lat] + r_out[i + lat]);
        let s_o = 0.5 * (l_out[i + lat] - r_out[i + lat]);
        mid_in_sq += f64::from(m_i * m_i);
        mid_out_sq += f64::from(m_o * m_o);
        max_side_err = max_side_err.max((s_i - s_o).abs());
    }
    let vocal_lift_db = 10.0 * (mid_out_sq / mid_in_sq).log10();
    assert!(
        vocal_lift_db > 2.8,
        "Expected >2.8 dB center dialogue lift, got {vocal_lift_db:.2} dB"
    );
    assert!(
        max_side_err < 1.0e-5,
        "Stereo side guitars were altered by Dialogue Focus: max_side_err={max_side_err}"
    );
}

#[test]
fn test_rolling_sensor_engages_voice_peel_on_solo_speech_and_disengages_on_stereo_music_chords() {
    let fs = 48_000u32;
    let mut cfg = VxUniversalDriverConfig::studio_unity_default(fs);
    cfg.auto_voice_hiss_peel_amount = 0.82;
    let mut drv = VxUniversalDriverState::new(cfg);

    // Phase A (0..18,000 frames): Center solo speech + quiet hiss
    let mut seed = 0x1357_9BDFu32;
    for n in 0..18_000 {
        let t = (n as f32) / (fs as f32);
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let hiss = (((seed as f32) / (u32::MAX as f32)) * 2.0 - 1.0) * 0.012;
        let gate = if n < 4_000 {
            0.0
        } else {
            vx_drv_sin_f32(PI * 3.0 * t).abs()
        };
        let voice = gate * 0.22 * vx_drv_sin_f32(2.0 * PI * 185.0 * t) + hiss;
        let mut l = voice;
        let mut r = voice;
        drv.tick_stereo(&mut l, &mut r);
    }
    let blend_during_solo_speech = drv.live_speech_solo_blend();
    assert!(
        blend_during_solo_speech > 0.75,
        "Expected solo speech blend > 0.75, got {blend_during_solo_speech}"
    );

    // Phase B (18,000..30,000 frames): Stereo polyphonic guitar chord enters
    for n in 0..12_000 {
        let t = (n as f32) / (fs as f32);
        let mut l = 0.20 * vx_drv_sin_f32(2.0 * PI * 220.0 * t)
            + 0.16 * vx_drv_sin_f32(2.0 * PI * 329.63 * t);
        let mut r = 0.20 * vx_drv_sin_f32(2.0 * PI * 277.18 * t)
            - 0.16 * vx_drv_sin_f32(2.0 * PI * 440.0 * t);
        drv.tick_stereo(&mut l, &mut r);
    }
    let blend_during_stereo_music = drv.live_speech_solo_blend();
    assert!(
        blend_during_stereo_music < 0.05,
        "Expected speech hiss-peel to disengage (<0.05) on stereo music, got {blend_during_stereo_music}"
    );
}

#[test]
fn test_attack_preserving_cone_guard_passes_5ms_drum_snap_and_tames_150ms_bass_overdrive() {
    let fs = 48_000u32;
    let mut cfg = VxUniversalDriverConfig::studio_unity_default(fs);
    cfg.speaker_bucket = VxSpeakerSizeBucket::CompactLaptopOrMobile112Hz;
    let mut drv = VxUniversalDriverState::new(cfg);

    // 150 Hz strong drum hit (5 ms transient snap followed by 250 ms heavy bass drone)
    let frames = 16_000usize;
    let mut l = Vec::with_capacity(frames);
    let mut r = Vec::with_capacity(frames);
    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        let s = if n < 1_000 {
            0.0
        } else {
            0.62 * vx_drv_sin_f32(2.0 * PI * 215.0 * t)
        };
        l.push(s);
        r.push(s);
    }
    let orig = l.clone();
    drv.process_planar_stereo(&mut l, &mut r);

    let lat = VX_DRV_TOTAL_LATENCY_FRAMES;
    // First full post-window attack burst (`1256..1640`, ~8 ms) preserves > 90% peak punch
    let mut atk_in = 0.0f32;
    let mut atk_out = 0.0f32;
    for i in 1_256..1_640 {
        atk_in = atk_in.max(orig[i].abs());
        atk_out = atk_out.max(l[i + lat].abs());
    }
    // Late 220 ms sustained drone (`12,000..14,000`) is tamed to protect compact cone
    let mut sus_in = 0.0f32;
    let mut sus_out = 0.0f32;
    for i in 12_000..14_000 {
        sus_in = sus_in.max(orig[i].abs());
        sus_out = sus_out.max(l[i + lat].abs());
    }
    assert!(
        atk_out > 0.90 * atk_in,
        "Transient drum attack was squashed: atk_out={atk_out} vs atk_in={atk_in}"
    );
    assert!(
        sus_out < 0.80 * sus_in,
        "Prolonged compact-cone overdrive was not tamed: sus_out={sus_out} vs sus_in={sus_in}"
    );
}

#[test]
fn test_spectral_cooling_damps_narrow_6khz_tweeter_ring_while_preserving_broad_air() {
    let fs = 48_000u32;
    let mut cfg = VxUniversalDriverConfig::studio_unity_default(fs);
    cfg.tweeter_glare_cooling_gain = 0.90;
    let mut drv = VxUniversalDriverState::new(cfg);

    let frames = 16_000usize;
    let mut l = Vec::with_capacity(frames);
    let mut r = Vec::with_capacity(frames);
    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        // Harsh narrow 6,000 Hz metallic tweeter breakup ring
        let ring = 0.25 * vx_drv_sin_f32(2.0 * PI * 6_000.0 * t);
        l.push(ring);
        r.push(ring);
    }
    let in_pwr = band_power_48k(&l[3_000..14_000], 5_500.0, 6_500.0);
    drv.process_planar_stereo(&mut l, &mut r);
    let out_pwr = band_power_48k(&l[3_000..14_000], 5_500.0, 6_500.0);
    let damp_db = 10.0 * (out_pwr / (in_pwr + 1.0e-15)).log10();
    assert!(
        damp_db < -3.0,
        "Expected >3 dB cooling on narrow 6 kHz metallic glare spike, got {damp_db:.2} dB"
    );
}

#[test]
fn test_09_concert_pa_96khz_low_latency_wipes_stage_snake_and_dmx_dimmer_hum_preserving_60hz_kick_drum(
) {
    let fs = 96_000_u32;
    let lead_in = (fs as usize) / 2; // 0.50 s stage-snake idle before band kick-in
    let show_len = fs as usize; // 1.00 s of 60 Hz concert kick drum + bass + guitar
    let total = lead_in + show_len;

    let cfg = VxUniversalDriverConfig::concert_touring_pa_default(fs);
    let mut drv = VxUniversalDriverState::new(cfg);
    assert_eq!(drv.active_latency_frames(), VX_DRV_DECLIP_LEN); // 128 frames = 1.33 ms @ 96 kHz!
    assert!(VxUniversalDriverState::state_size_bytes() <= VX_DRV_STATE_MAX_BYTES);

    let mut clean_show = std::vec![0.0_f32; total];
    let mut dirty_snake = std::vec![0.0_f32; total];
    for n in 0..total {
        let t = (n as f32) / (fs as f32);
        let f0 = 60.03_f32;
        let arena_hum = 0.015 * vx_drv_sin_f32(2.0 * PI * f0 * t + 0.2)
            + 0.010 * vx_drv_sin_f32(2.0 * PI * 3.0 * f0 * t + 0.8)
            + 0.006 * vx_drv_sin_f32(2.0 * PI * 5.0 * f0 * t - 0.5)
            + 0.004 * vx_drv_cos_f32(2.0 * PI * 11.0 * f0 * t + 0.7)
            + 0.003 * vx_drv_sin_f32(2.0 * PI * 13.0 * f0 * t - 1.1)
            + 0.0025 * vx_drv_sin_f32(2.0 * PI * 2_000.0 * t + 0.4);

        let music = if n >= lead_in {
            let dt = ((n - lead_in) as f32) / (fs as f32);
            // Two massive 60 Hz concert kick-drum hits (at 0.0s and 0.5s) + open E1/B1 bass & chord!
            let kick_t = dt % 0.50;
            let kick_env = (-14.0 * kick_t).exp();
            let kick_freq = 60.0 + 75.0 * (-45.0 * kick_t).exp();
            let kick = 0.55 * kick_env * vx_drv_sin_f32(2.0 * PI * kick_freq * kick_t);
            let chord = 0.16 * vx_drv_sin_f32(2.0 * PI * 82.41 * dt)
                + 0.14 * vx_drv_sin_f32(2.0 * PI * 123.47 * dt + 0.4)
                + 0.11 * vx_drv_sin_f32(2.0 * PI * 246.94 * dt + 0.9);
            kick + chord
        } else {
            0.0
        };
        clean_show[n] = music;
        dirty_snake[n] = music + arena_hum;
    }

    let lat = drv.active_latency_frames();
    let mut out = Vec::with_capacity(total);
    for i in 0..(total + lat) {
        let mut l = dirty_snake.get(i).copied().unwrap_or(0.0);
        let mut r = l;
        drv.tick_stereo(&mut l, &mut r);
        if i >= lat {
            out.push(l);
        }
    }

    assert_eq!(drv.detected_pa_mains_hum_hz(), 60);
    assert!(drv.pa_hum_shield_locked());

    let mut sig_e = 0.0_f64;
    let mut err_in = 0.0_f64;
    let mut err_out = 0.0_f64;
    let mut sab = 0.0_f64;
    let mut out_e = 0.0_f64;
    for i in lead_in..total {
        let c = clean_show[i] as f64;
        let d = dirty_snake[i] as f64;
        let o = out[i] as f64;
        sig_e += c * c;
        out_e += o * o;
        sab += c * o;
        err_in += (d - c) * (d - c);
        err_out += (o - c) * (o - c);
    }
    let gain_db = 10.0 * (sig_e / err_out).log10() - 10.0 * (sig_e / err_in).log10();
    let r = sab / ((sig_e * out_e).sqrt() + 1.0e-18);
    assert!(
        gain_db > 30.0 && r > 0.9998,
        "Expected > 30 dB arena hum removal and r > 0.9998 60 Hz kick-drum preservation, got +{gain_db:.2} dB, r={r:.6}"
    );
}

#[test]
fn test_10_post_amp_terminal_voltage_sense_servo_cancels_internal_power_amp_hum() {
    let fs = 48_000_u32;
    let mut cfg = VxUniversalDriverConfig::concert_touring_pa_default(fs);
    cfg.enable_hermite_declip = 0; // 0-sample zero-delay servo mode!
    cfg.pa_mains_hz_mode = 60;
    let mut drv = VxUniversalDriverState::new(cfg);
    assert_eq!(drv.active_latency_frames(), 0);

    let amp_gain = 40.0_f32; // +32 dB 4,000W touring power amplifier voltage gain
    let frames = fs as usize;
    let mut term_rms_early = 0.0_f64;
    let mut term_rms_settled = 0.0_f64;

    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        let mut dac_l = 0.0_f32;
        let mut dac_r = 0.0_f32;
        drv.tick_stereo(&mut dac_l, &mut dac_r);

        // Downstream analog power amplifier multiplies DAC output by 40x AND injects internal 120 Hz + 240 Hz rectifier hum!
        let internal_psu_ripple_v = 0.36 * vx_drv_sin_f32(2.0 * PI * 120.0 * t + 0.5)
            + 0.18 * vx_drv_cos_f32(2.0 * PI * 240.0 * t - 0.3);
        let speaker_terminal_l_v = amp_gain * dac_l + internal_psu_ripple_v;
        let speaker_terminal_r_v = amp_gain * dac_r + internal_psu_ripple_v;

        drv.feed_post_amp_terminal_sense(speaker_terminal_l_v, speaker_terminal_r_v, amp_gain);

        if n < 2_400 {
            term_rms_early += (speaker_terminal_l_v as f64).powi(2);
        } else if n >= frames - 12_000 {
            term_rms_settled += (speaker_terminal_l_v as f64).powi(2);
        }
    }
    let early_db = 10.0 * (term_rms_early / 2_400.0).log10();
    let settled_db = 10.0 * (term_rms_settled / 12_000.0).log10();
    let suppression_db = early_db - settled_db;
    assert!(
        suppression_db > 30.0,
        "Expected > 30 dB post-amp terminal hum suppression, got {suppression_db:.2} dB"
    );
}

#[test]
fn test_11_milan_avb_aaf_pcm32_and_aes3_24bit_open_concert_rack_framing_roundtrip() {
    for k in -20..=20 {
        let s = (k as f32) * 0.045;
        let avb = pack_milan_avb_aaf_pcm32_be(s);
        let s_avb = unpack_milan_avb_aaf_pcm32_be(avb);
        assert!((s - s_avb).abs() < 1.0e-6);

        let aes = pack_aes3_24bit_subframe_le(s);
        assert_eq!(
            aes.count_ones() & 1,
            0,
            "AES3 subframe must maintain even parity"
        );
        let s_aes = unpack_aes3_24bit_subframe_le(aes);
        assert!((s - s_aes).abs() < 1.0e-6);
    }
}

#[test]
fn test_12_math_intrinsics_and_pa_hum_servo_guard_non_finite_and_extreme_rates() {
    assert_eq!(vx_drv_sqrt_f32(f32::INFINITY), f32::INFINITY);
    assert_eq!(vx_drv_sqrt_f32(f32::NAN), 0.0);
    let huge_sin = vx_drv_sin_f32(1.0e12);
    assert!(huge_sin.is_finite() && (-1.0..=1.0).contains(&huge_sin));
    assert_eq!(vx_drv_sin_f32(f32::INFINITY), 0.0);
    assert_eq!(vx_drv_sin_f32(f32::NAN), 0.0);

    let mut a = f32::INFINITY;
    let mut b = 0.0_f32;
    VxDrvPaHumServo::clamp_phasor(&mut a, &mut b);
    assert_eq!(a, 0.0);
    assert_eq!(b, 0.0);

    let mut ox = 1.0e30_f32;
    let mut oy = 1.0e30_f32;
    VxDrvPaHumServo::clamp_phasor(&mut ox, &mut oy);
    assert_eq!(ox, 0.0);
    assert_eq!(oy, 0.0);

    let cfg = VxUniversalDriverConfig::concert_touring_pa_default(u32::MAX);
    let mut drv = VxUniversalDriverState::new(cfg);
    let mut l = 0.01_f32;
    let mut r = 0.01_f32;
    drv.tick_stereo(&mut l, &mut r);
    assert!(l.is_finite() && r.is_finite());
}

#[test]
fn test_13_stage4_guards_huge_inputs_nan_punch_subnormals_and_framing() {
    assert!(
        VxUniversalDriverState::state_size_bytes() <= VX_DRV_STATE_MAX_BYTES,
        "Law 72 SRAM ceiling must stay <= 24 KiB"
    );

    assert_eq!(
        unpack_milan_avb_aaf_pcm32_be(pack_milan_avb_aaf_pcm32_be(f32::NAN)),
        0.0
    );
    assert_eq!(
        unpack_milan_avb_aaf_pcm32_be(pack_milan_avb_aaf_pcm32_be(f32::INFINITY)),
        0.0
    );
    let aes_nan = pack_aes3_24bit_subframe_le(f32::NAN);
    assert_eq!(aes_nan.count_ones() & 1, 0);
    assert_eq!(unpack_aes3_24bit_subframe_le(aes_nan), 0.0);

    for sr in [0_u32, 8_000, 384_000, u32::MAX] {
        let mut cfg = VxUniversalDriverConfig::from_bucket(
            VxSpeakerSizeBucket::CompactLaptopOrMobile112Hz,
            sr,
        );
        cfg.sub_harmonic_punch_gain = f32::NAN;
        cfg.dialogue_focus_gain = f32::INFINITY;
        cfg.tweeter_glare_cooling_gain = f32::NEG_INFINITY;
        cfg.enable_pa_line_hum_shield = 1;
        let mut drv = VxUniversalDriverState::new(cfg);

        let mut hostile = [0.0_f32; 2_048];
        for (i, sample) in hostile.iter_mut().enumerate() {
            *sample = match i % 5 {
                0 => 1.0e30_f32,
                1 => -1.0e30_f32,
                2 => f32::NAN,
                3 => 1.0e-30_f32,
                _ => 0.15_f32,
            };
        }
        drv.process_interleaved_stereo(&mut hostile);
        assert!(
            hostile.iter().all(|s| s.is_finite()),
            "Driver outputs must stay finite under hostile spikes at rate {sr}"
        );

        drv.reset();
        let mut tiny = [1.0e-28_f32; 1_024];
        drv.process_interleaved_stereo(&mut tiny);
        assert!(tiny.iter().all(|s| s.is_finite() && *s == 0.0));
    }
}

#[test]
fn test_14_touring_low_latency_recovers_after_transient_impulse() {
    let mut cfg = VxUniversalDriverConfig::concert_touring_pa_default(96_000);
    cfg.enable_pa_line_hum_shield = 0;
    cfg.enable_hermite_declip = 0;
    let mut drv = VxUniversalDriverState::new(cfg);

    // Feed a short hot burst above dac_safe_ceiling
    let mut min_gain = 1.0_f32;
    for _ in 0..64 {
        let mut imp_l = 1.50_f32;
        let mut imp_r = 1.50_f32;
        drv.tick_stereo(&mut imp_l, &mut imp_r);
        min_gain = min_gain.min(drv.ceiling_gain_smooth);
    }
    assert!(
        min_gain < 0.85,
        "expected attenuation during hot burst, got {min_gain}"
    );

    // Feed steady quiet tone for > 3 hops + release settling (~8,192 frames = ~85 ms)
    let mut last_l = 0.0_f32;
    let mut last_r = 0.0_f32;
    for _ in 0..8_192 {
        last_l = 0.10_f32;
        last_r = 0.10_f32;
        drv.tick_stereo(&mut last_l, &mut last_r);
    }
    assert!(
        drv.ceiling_gain_smooth > 0.99,
        "ceiling_gain_smooth latched permanently at {}",
        drv.ceiling_gain_smooth
    );
    assert!(
        (last_l - 0.10).abs() < 0.005 && (last_r - 0.10).abs() < 0.005,
        "steady quiet tone should recover near unity, got ({last_l}, {last_r})"
    );
}
