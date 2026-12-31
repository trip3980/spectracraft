// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit, XLR/Hi-Z hum-cancellation, open-`B`/`G` chord-preservation, and C99 ABI tests (`14 / 14`).

use core::f32::consts::PI;

use super::*;
use std::vec::Vec;

fn pearson_corr(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let mut sa = 0.0_f64;
    let mut sb = 0.0_f64;
    let mut sab = 0.0_f64;
    for i in 0..n {
        let va = a[i] as f64;
        let vb = b[i] as f64;
        sa += va * va;
        sb += vb * vb;
        sab += va * vb;
    }
    (sab / ((sa * sb).sqrt() + 1.0e-18)) as f32
}

#[test]
fn test_01_static_sram_footprint_fits_24kib_embedded_mic_budget() {
    let bytes = VxUniversalCaptureState::state_size_bytes();
    std::println!("VxUniversalCaptureState v1.2 exact stereo SRAM size: {bytes} bytes");
    assert!(
        bytes <= VX_CAP_STATE_MAX_BYTES,
        "State size {bytes} exceeded 24 KiB budget ({VX_CAP_STATE_MAX_BYTES})"
    );
}

#[test]
fn test_02_dollar_bill_stereo_archival_unity_passthrough() {
    let fs = 48_000_u32;
    let cfg = VxUniversalCaptureConfig::studio_archival_float32_default(fs);
    let mut cap = VxUniversalCaptureState::new(cfg);

    let frames = 8_192_usize;
    let mut l = Vec::with_capacity(frames);
    let mut r = Vec::with_capacity(frames);
    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        let sl = 0.42 * vx_cap_sin_f32(2.0 * PI * 110.0 * t)
            + 0.28 * vx_cap_sin_f32(2.0 * PI * 440.0 * t)
            + 0.14 * vx_cap_sin_f32(2.0 * PI * 1_760.0 * t);
        let sr = 0.38 * vx_cap_cos_f32(2.0 * PI * 165.0 * t)
            + 0.26 * vx_cap_sin_f32(2.0 * PI * 554.37 * t);
        l.push(sl);
        r.push(sr);
    }
    let orig_l = l.clone();
    let orig_r = r.clone();

    cap.process_planar_stereo(&mut l, &mut r);

    let lat = VX_CAP_TOTAL_LATENCY_FRAMES;
    let mut max_err = 0.0_f32;
    for i in 1_024..(frames - lat - 512) {
        let el = (orig_l[i] - l[i + lat]).abs();
        let er = (orig_r[i] - r[i + lat]).abs();
        max_err = max_err.max(el).max(er);
    }
    assert_eq!(cap.total_repaired_clipped_plateaus(), 0);
    assert!(
        max_err < 2.0e-6,
        "Archival stereo Dollar-Bill unity error {max_err} exceeded 2.0e-6"
    );
}

#[test]
fn test_03_scale_free_hermite_declipper_restores_peaks_in_float32_and_24bit_modes() {
    let fs = 48_000_u32;
    let frames = 6_000_usize;

    let mut true_l = Vec::with_capacity(frames);
    let mut clipped_l = Vec::with_capacity(frames);
    let mut clipped_r = Vec::with_capacity(frames);
    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        let ideal = 1.30 * vx_cap_sin_f32(2.0 * PI * 240.0 * t);
        true_l.push(ideal);
        let cl = ideal.clamp(-0.95, 0.95);
        clipped_l.push(cl);
        clipped_r.push(0.72 * cl);
    }

    let mut l_f32 = clipped_l.clone();
    let mut r_f32 = clipped_r.clone();
    let mut cap_f32 = VxUniversalCaptureState::new(
        VxUniversalCaptureConfig::studio_archival_float32_default(fs),
    );
    cap_f32.process_planar_stereo(&mut l_f32, &mut r_f32);
    let lat = VX_CAP_TOTAL_LATENCY_FRAMES;

    let mut peak_restored = 0.0_f32;
    let mut mse_raw = 0.0_f32;
    let mut mse_healed = 0.0_f32;
    for i in 1_000..4_500 {
        peak_restored = peak_restored.max(l_f32[i + lat].abs());
        let d_raw = true_l[i] - clipped_l[i];
        let d_heal = true_l[i] - l_f32[i + lat];
        mse_raw += d_raw * d_raw;
        mse_healed += d_heal * d_heal;
    }
    assert!(cap_f32.total_repaired_clipped_plateaus() > 10);
    assert!(
        peak_restored > 1.08,
        "Expected float32 crest recovery > 1.08, got {peak_restored}"
    );
    assert!(
        mse_healed < 0.35 * mse_raw,
        "Expected > 4.5 dB MSE drop: healed={mse_healed} vs raw={mse_raw}"
    );

    let mut cfg_24 = VxUniversalCaptureConfig::studio_archival_float32_default(fs);
    cfg_24.headroom_mode = VxCaptureOutputHeadroomMode::FixedPoint24BitSafe as u32;
    cfg_24.output_safe_ceiling = 0.985;
    let mut cap_24 = VxUniversalCaptureState::new(cfg_24);
    let mut l_24 = clipped_l;
    let mut r_24 = clipped_r;
    cap_24.process_planar_stereo(&mut l_24, &mut r_24);

    let max_24 = l_24.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    assert!(max_24 <= 0.985_01, "24-bit safe ceiling exceeded: {max_24}");
}

#[test]
fn test_04_firewall_b_solo_speech_peels_background_hiss_while_preserving_voice() {
    let fs = 48_000_u32;
    let cfg = VxUniversalCaptureConfig::smart_field_and_os_mic_default(fs, true);
    let mut cap = VxUniversalCaptureState::new(cfg);

    let frames = 24_000_usize;
    let mut rng = 0x1234_5678_u32;
    let mut clean_voice = Vec::with_capacity(frames);
    let mut noisy_mic = Vec::with_capacity(frames);

    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let white = (((rng >> 9) as f32) / 4_194_304.0 - 1.0) * 0.032;

        let in_syllable = (3_500..8_000).contains(&n) || (11_000..16_500).contains(&n);
        let v = if in_syllable {
            0.42 * vx_cap_sin_f32(2.0 * PI * 175.0 * t)
                + 0.24 * vx_cap_sin_f32(2.0 * PI * 350.0 * t)
                + 0.14 * vx_cap_sin_f32(2.0 * PI * 875.0 * t)
        } else {
            0.0
        };
        clean_voice.push(v);
        noisy_mic.push(v + white);
    }

    let raw_noisy = noisy_mic.clone();
    let mut out_sig = noisy_mic;
    let mut speech_class_seen = false;
    for chunk in out_sig.chunks_mut(256) {
        cap.process_mono_buffer(chunk);
        let tel = cap.latest_hop_telemetry();
        if tel.content_class == (VxCaptureContentClass::SoloSpeech as u8) {
            speech_class_seen = true;
            assert_eq!(tel.allow_vocal_stroke_rescue, 1);
        }
    }
    assert!(
        speech_class_seen,
        "Expected SoloSpeech classification on syllabic voice"
    );

    let lat = VX_CAP_TOTAL_LATENCY_FRAMES;
    let mut pause_in_pwr = 0.0_f32;
    let mut pause_out_pwr = 0.0_f32;
    for i in 8_800..10_400 {
        pause_in_pwr += raw_noisy[i] * raw_noisy[i];
        pause_out_pwr += out_sig[i + lat] * out_sig[i + lat];
    }
    assert!(
        pause_out_pwr < 0.30 * pause_in_pwr,
        "Expected > 5.2 dB room-hiss reduction in speech pause: out={pause_out_pwr} vs in={pause_in_pwr}"
    );

    let mut voice_ref_pwr = 0.0_f32;
    let mut voice_out_pwr = 0.0_f32;
    for i in 12_500..15_500 {
        voice_ref_pwr += clean_voice[i] * clean_voice[i];
        voice_out_pwr += out_sig[i + lat] * out_sig[i + lat];
    }
    let ratio = voice_out_pwr / voice_ref_pwr;
    assert!(
        (0.75..=1.20).contains(&ratio),
        "Speech body distorted outside safe energy band: ratio={ratio}"
    );
}

#[test]
fn test_05_firewall_b_sustained_guitar_chord_locks_out_speech_filter_automatically() {
    let fs = 48_000_u32;
    let mut cfg = VxUniversalCaptureConfig::smart_field_and_os_mic_default(fs, false);
    cfg.enable_hum_canceler = 0; // Tested separately in tests 10..12
    let mut cap = VxUniversalCaptureState::new(cfg);

    let frames = 16_384_usize;
    let mut l = Vec::with_capacity(frames);
    let mut r = Vec::with_capacity(frames);
    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        if n < 4_096 {
            let env = if (n / 1_000) % 2 == 0 { 0.45 } else { 0.05 };
            let v = env * vx_cap_sin_f32(2.0 * PI * 180.0 * t);
            l.push(v);
            r.push(v);
        } else {
            let chord_l = 0.25 * vx_cap_sin_f32(2.0 * PI * 220.0 * t)
                + 0.22 * vx_cap_sin_f32(2.0 * PI * 277.18 * t)
                + 0.20 * vx_cap_sin_f32(2.0 * PI * 329.63 * t)
                + 0.16 * vx_cap_sin_f32(2.0 * PI * 440.0 * t);
            let chord_r = 0.25 * vx_cap_cos_f32(2.0 * PI * 220.0 * t)
                + 0.22 * vx_cap_sin_f32(2.0 * PI * 277.18 * t + 0.7)
                + 0.20 * vx_cap_cos_f32(2.0 * PI * 329.63 * t)
                + 0.16 * vx_cap_sin_f32(2.0 * PI * 659.25 * t);
            l.push(chord_l);
            r.push(chord_r);
        }
    }
    let orig_l = l.clone();
    cap.process_planar_stereo(&mut l, &mut r);

    let tel = cap.latest_hop_telemetry();
    assert_eq!(
        tel.content_class,
        VxCaptureContentClass::PolyphonicMusic as u8
    );
    assert_eq!(tel.allow_vocal_stroke_rescue, 0);
    assert!(cap.live_speech_cleanup_blend() < 0.02);

    let lat = VX_CAP_TOTAL_LATENCY_FRAMES;
    let mut max_chord_err = 0.0_f32;
    for i in 8_000..(frames - lat - 512) {
        max_chord_err = max_chord_err.max((orig_l[i] - l[i + lat]).abs());
    }
    assert!(
        max_chord_err < 5.0e-4,
        "Sustained musical chord suffered unwanted coloration: max_err={max_chord_err}"
    );
}

#[test]
fn test_06_signaling_alert_tone_veto_protects_emergency_chimes() {
    let fs = 48_000_u32;
    let cfg = VxUniversalCaptureConfig::smart_field_and_os_mic_default(fs, true);
    let mut cap = VxUniversalCaptureState::new(cfg);

    let frames = 8_192_usize;
    let mut chime = Vec::with_capacity(frames);
    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        let s = 0.35 * vx_cap_sin_f32(2.0 * PI * 750.0 * t)
            + 0.30 * vx_cap_sin_f32(2.0 * PI * 1_500.0 * t);
        chime.push(s);
    }
    let orig = chime.clone();
    cap.process_mono_buffer(&mut chime);

    let tel = cap.latest_hop_telemetry();
    assert_eq!(
        tel.content_class,
        VxCaptureContentClass::SignalingTone as u8
    );
    assert_eq!(tel.allow_vocal_stroke_rescue, 0);

    let lat = VX_CAP_TOTAL_LATENCY_FRAMES;
    let mut in_e = 0.0_f32;
    let mut out_e = 0.0_f32;
    for i in 3_000..(frames - lat - 512) {
        in_e += orig[i] * orig[i];
        out_e += chime[i + lat] * chime[i + lat];
    }
    let gain_ratio = out_e / in_e;
    assert!(
        (0.96..=1.04).contains(&gain_ratio),
        "Alert chime attenuated: gain_ratio={gain_ratio}"
    );
}

#[test]
fn test_07_vxd1_partition_of_unity_65535_invariant_and_live_q15_peaks() {
    let fs = 48_000_u32;
    let cfg = VxUniversalCaptureConfig::studio_archival_float32_default(fs);
    let mut cap = VxUniversalCaptureState::new(cfg);

    let mut max_trans_weight = 0_u16;
    for hop in 0..24_usize {
        let mut block_l = [0.0_f32; VX_CAP_FFT_HOP];
        let mut block_r = [0.0_f32; VX_CAP_FFT_HOP];
        for k in 0..VX_CAP_FFT_HOP {
            let n = hop * VX_CAP_FFT_HOP + k;
            let t = (n as f32) / (fs as f32);
            let sample = if hop == 10 {
                0.85 * vx_cap_sin_f32(2.0 * PI * 2_400.0 * t)
            } else {
                0.12 * vx_cap_sin_f32(2.0 * PI * 200.0 * t)
            };
            block_l[k] = sample;
            block_r[k] = sample;
        }
        cap.process_planar_stereo(&mut block_l, &mut block_r);
        let tel = cap.latest_hop_telemetry();
        assert_eq!(tel.hop_ready_flag, 1);
        assert_eq!(
            tel.partition_sum_u32(),
            u32::from(VX_CAP_VXD1_UNITY_U16),
            "Partition of Unity failed at hop {hop}"
        );
        if tel.transient_weight_u16 > max_trans_weight {
            max_trans_weight = tel.transient_weight_u16;
        }
        if hop == 12 {
            assert!((tel.peak_left_max_q15 - 3_932).abs() <= 16);
            assert!((tel.peak_left_min_q15 + 3_932).abs() <= 16);
        }
    }
    assert!(max_trans_weight > 24_000);
}

#[test]
fn test_08_zero_heap_vxd1_header_serializer_and_ieee_crc32() {
    assert_eq!(vx_cap_crc32_oneshot(b"123456789"), 0xCBF4_3926);

    let mut hdr = [0_u8; VX_CAP_VXD1_HEADER_BYTES];
    let spec = VxVxd1HeaderSpec {
        total_frames: 96_000,
        sample_rate_hz: 48_000,
        clipped_plateaus: 7,
        recommended_headroom_gain: 0.985,
        hop_count: 375,
        peak_bucket_count: 375,
        channels: 2,
        overall_class: VxCaptureContentClass::SoloSpeech as u8,
        declip_applied: 1,
    };
    let rc = (VX_UNIVERSAL_CAPTURE_C_ABI.encode_vxd1_header)(Some(&spec), Some(&mut hdr));
    assert_eq!(rc, 0);
    assert_eq!(u16::from_le_bytes([hdr[0], hdr[1]]), 1);
    assert_eq!(u16::from_le_bytes([hdr[2], hdr[3]]), 2);
    assert_eq!(u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]), 48_000);
    assert_eq!(hdr[18], VxCaptureContentClass::SoloSpeech as u8);
    assert_eq!(hdr[19], 1);
}

#[test]
fn test_09_c_abi_vtable_mono_and_interleaved_roundtrip() {
    let mut cfg = VxUniversalCaptureConfig::studio_archival_float32_default(48_000);
    assert_eq!(
        (VX_UNIVERSAL_CAPTURE_C_ABI.default_config)(2, 1, 48_000, Some(&mut cfg)),
        0
    );
    assert_eq!(cfg.enable_hum_canceler, 1);
    let mut state = VxUniversalCaptureState::new(cfg);
    assert_eq!(
        (VX_UNIVERSAL_CAPTURE_C_ABI.init_in_place)(Some(&mut state), Some(&cfg)),
        0
    );

    let mut mono_blk = [0.25_f32; VX_CAP_BLOCK_FRAMES];
    for _ in 0..8 {
        (VX_UNIVERSAL_CAPTURE_C_ABI.process_mono_64)(Some(&mut state), Some(&mut mono_blk));
    }

    let mut tel = VxCaptureHopTelemetry::zeroed();
    assert_eq!(
        (VX_UNIVERSAL_CAPTURE_C_ABI.latest_telemetry)(Some(&state), Some(&mut tel)),
        0
    );
    assert_eq!(tel.partition_sum_u32(), u32::from(VX_CAP_VXD1_UNITY_U16));
}

#[test]
fn test_10_xlr_hiz_drifted_60hz_ground_loop_and_1khz_usb_whine_canceled_over_30db() {
    let fs = 48_000_u32;
    let cfg = VxUniversalCaptureConfig::musician_xlr_hiz_interface_default(fs, true);
    let mut cap = VxUniversalCaptureState::new(cfg);

    // 1.0 second (`48,000` frames) of realistic off-nominal `60.025 Hz` XLR/Hi-Z ground-loop buzz
    // (fundamental + rectifier `120.05 Hz` + magnetic `180.075 Hz` + `240.10 Hz` + `300.125 Hz`)
    // PLUS `1,000.0 Hz` and `2,000.0 Hz` USB packet whine!
    let frames = 48_000_usize;
    let f_grid = 60.025_f32;
    let mut hum_stream = Vec::with_capacity(frames);
    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        let buzz = 0.0080 * vx_cap_sin_f32(2.0 * PI * f_grid * t + 0.4)
            + 0.0045 * vx_cap_cos_f32(2.0 * PI * 2.0 * f_grid * t - 0.2)
            + 0.0055 * vx_cap_sin_f32(2.0 * PI * 3.0 * f_grid * t + 1.1)
            + 0.0022 * vx_cap_cos_f32(2.0 * PI * 4.0 * f_grid * t + 0.7)
            + 0.0030 * vx_cap_sin_f32(2.0 * PI * 5.0 * f_grid * t - 0.5)
            + 0.0025 * vx_cap_sin_f32(2.0 * PI * 1_000.0 * t + 0.3)
            + 0.0012 * vx_cap_cos_f32(2.0 * PI * 2_000.0 * t - 0.8);
        hum_stream.push(buzz);
    }

    let raw_hum = hum_stream.clone();
    cap.process_mono_buffer(&mut hum_stream);

    let tel = cap.latest_hop_telemetry();
    assert_eq!(
        tel.detected_mains_hz, 60,
        "Failed to auto-detect 60 Hz mains"
    );
    assert_eq!(tel.hum_canceler_locked, 1, "Expected hum canceler lock");

    let lat = VX_CAP_TOTAL_LATENCY_FRAMES;
    let mut in_pwr = 0.0_f64;
    let mut out_pwr = 0.0_f64;
    for i in 28_000..(frames - lat - 512) {
        let ri = raw_hum[i] as f64;
        let ro = hum_stream[i + lat] as f64;
        in_pwr += ri * ri;
        out_pwr += ro * ro;
    }
    let reduction_db = 10.0 * (in_pwr / (out_pwr + 1.0e-18)).log10();
    std::println!("Drifted 60.025 Hz buzz + 1 kHz USB whine cancellation: {reduction_db:.2} dB");
    assert!(
        reduction_db > 30.0,
        "Expected > 30 dB XLR/Hi-Z hum + USB whine cancellation, got {reduction_db:.2} dB"
    );
}

#[test]
fn test_11_guitar_open_b_strings_preserved_99_98_pct_over_60hz_interface_buzz() {
    let fs = 48_000_u32;
    let cfg = VxUniversalCaptureConfig::musician_xlr_hiz_interface_default(fs, true);
    let mut cap = VxUniversalCaptureState::new(cfg);

    // `0.0 .. 0.45 s` (`21,600` frames): hands-off interface ground-loop buzz (`60.02 Hz` comb + `1 kHz` USB whine).
    // `0.45 .. 1.35 s` (`43,200` frames): loud plucked open B-chord (`B1 = 61.74 Hz`, `B2 = 123.47 Hz`,
    // `F#3 = 185.00 Hz`, open B string `B3 = 246.94 Hz`) ringing RIGHT NEXT TO `60, 120, 180, 240 Hz`!
    let frames = 64_800_usize;
    let onset = 21_600_usize;
    let f_grid = 60.02_f32;

    let mut clean_guitar = Vec::with_capacity(frames);
    let mut guitar_plus_hum = Vec::with_capacity(frames);

    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        let buzz = 0.0090 * vx_cap_sin_f32(2.0 * PI * f_grid * t + 0.25)
            + 0.0050 * vx_cap_cos_f32(2.0 * PI * 2.0 * f_grid * t - 0.4)
            + 0.0055 * vx_cap_sin_f32(2.0 * PI * 3.0 * f_grid * t + 0.9)
            + 0.0030 * vx_cap_cos_f32(2.0 * PI * 4.0 * f_grid * t + 0.1)
            + 0.0025 * vx_cap_sin_f32(2.0 * PI * 1_000.0 * t + 0.6);

        let g = if n >= onset {
            let dt = ((n - onset) as f32) / (fs as f32);
            // Natural fast plucked string attack + exponential decay
            let attack = ((n - onset) as f32 / 96.0).min(1.0);
            let decay = 1.0 / (1.0 + 1.8 * dt);
            let env = attack * decay;
            env * (0.30 * vx_cap_sin_f32(2.0 * PI * 61.735 * dt)
                + 0.26 * vx_cap_sin_f32(2.0 * PI * 123.471 * dt + 0.3)
                + 0.20 * vx_cap_sin_f32(2.0 * PI * 184.997 * dt + 0.7)
                + 0.18 * vx_cap_sin_f32(2.0 * PI * 246.942 * dt + 1.2))
        } else {
            0.0
        };
        clean_guitar.push(g);
        guitar_plus_hum.push(g + buzz);
    }

    let raw_contaminated = guitar_plus_hum.clone();
    let mut processed = guitar_plus_hum;
    cap.process_mono_buffer(&mut processed);

    let lat = VX_CAP_TOTAL_LATENCY_FRAMES;
    let eval_start = onset + 256;
    let eval_end = frames - lat - 512;

    let ref_slice = &clean_guitar[eval_start..eval_end];
    let out_slice = &processed[(eval_start + lat)..(eval_end + lat)];

    let corr = pearson_corr(ref_slice, out_slice);
    let mut mse_before = 0.0_f64;
    let mut mse_after = 0.0_f64;
    let mut ref_pwr = 0.0_f64;
    let mut out_pwr = 0.0_f64;
    for i in eval_start..eval_end {
        let g_true = clean_guitar[i] as f64;
        let g_raw = raw_contaminated[i] as f64;
        let g_out = processed[i + lat] as f64;
        mse_before += (g_raw - g_true) * (g_raw - g_true);
        mse_after += (g_out - g_true) * (g_out - g_true);
        ref_pwr += g_true * g_true;
        out_pwr += g_out * g_out;
    }
    let under_chord_hum_drop_db = 10.0 * (mse_before / (mse_after + 1.0e-18)).log10();
    let guitar_energy_delta_db = (10.0 * (out_pwr / ref_pwr).log10()).abs();
    std::println!(
        "Open B1/B2/B3 Guitar over 60 Hz buzz -> r={corr:.6}, under-chord hum drop={under_chord_hum_drop_db:.2} dB, guitar tone delta={guitar_energy_delta_db:.4} dB"
    );

    assert!(
        corr > 0.9998,
        "Open B guitar strings lost waveform fidelity: r={corr}"
    );
    assert!(
        under_chord_hum_drop_db > 15.0,
        "Expected > 15 dB hum reduction even underneath active open-B chord, got {under_chord_hum_drop_db:.2} dB"
    );
    assert!(
        guitar_energy_delta_db < 0.08,
        "Guitar B1/B2/B3 chord suffered tone loss: {guitar_energy_delta_db:.4} dB"
    );
}

#[test]
fn test_12_european_50hz_auto_detect_preserves_open_g_guitar_strings() {
    let fs = 48_000_u32;
    let cfg = VxUniversalCaptureConfig::musician_xlr_hiz_interface_default(fs, true);
    let mut cap = VxUniversalCaptureState::new(cfg);

    let frames = 56_000_usize;
    let onset = 20_000_usize;
    let f_grid = 49.98_f32;

    let mut clean_g_chord = Vec::with_capacity(frames);
    let mut contaminated = Vec::with_capacity(frames);
    for n in 0..frames {
        let t = (n as f32) / (fs as f32);
        let buzz50 = 0.0085 * vx_cap_sin_f32(2.0 * PI * f_grid * t + 0.5)
            + 0.0045 * vx_cap_cos_f32(2.0 * PI * 2.0 * f_grid * t - 0.3)
            + 0.0048 * vx_cap_sin_f32(2.0 * PI * 3.0 * f_grid * t + 0.8)
            + 0.0028 * vx_cap_cos_f32(2.0 * PI * 4.0 * f_grid * t - 0.1);

        // Open G-major guitar chord (`G2 = 98.00 Hz`, `D3 = 146.83 Hz`, open G string `G3 = 196.00 Hz`)
        // sitting just `2 Hz` from `100 Hz` and `4 Hz` from `200 Hz`!
        let g = if n >= onset {
            let dt = ((n - onset) as f32) / (fs as f32);
            let env = ((n - onset) as f32 / 80.0).min(1.0) / (1.0 + 1.6 * dt);
            env * (0.32 * vx_cap_sin_f32(2.0 * PI * 97.999 * dt)
                + 0.25 * vx_cap_sin_f32(2.0 * PI * 146.832 * dt + 0.4)
                + 0.24 * vx_cap_sin_f32(2.0 * PI * 195.998 * dt + 0.9))
        } else {
            0.0
        };
        clean_g_chord.push(g);
        contaminated.push(g + buzz50);
    }

    cap.process_mono_buffer(&mut contaminated);
    assert_eq!(
        cap.detected_mains_hum_hz(),
        50,
        "Failed to auto-detect 50 Hz European mains"
    );

    let lat = VX_CAP_TOTAL_LATENCY_FRAMES;
    let eval_start = onset + 256;
    let eval_end = frames - lat - 512;
    let corr = pearson_corr(
        &clean_g_chord[eval_start..eval_end],
        &contaminated[(eval_start + lat)..(eval_end + lat)],
    );
    std::println!("European 50 Hz auto-detect + Open G2/G3 Guitar Chord correlation: r={corr:.6}");
    assert!(
        corr > 0.9998,
        "Open G guitar chord lost fidelity near 50/100/200 Hz: r={corr}"
    );
}

#[test]
fn test_13_mono_hiz_guitar_cable_chord_classified_as_polyphonic_music() {
    let fs = 48_000_u32;
    let cfg = VxUniversalCaptureConfig::musician_xlr_hiz_interface_default(fs, true);
    let mut cap = VxUniversalCaptureState::new(cfg);
    let mut poly_seen = false;
    for hop in 0..48_usize {
        let mut blk = [0.0_f32; 256];
        for (k, slot) in blk.iter_mut().enumerate() {
            let n = hop * 256 + k;
            let dt = (n as f32) / 48_000.0;
            let env = (n as f32 / 64.0).min(1.0) / (1.0 + 0.35 * dt);
            *slot = env
                * (0.22 * vx_cap_sin_f32(2.0 * PI * 123.471 * dt)
                    + 0.20 * vx_cap_sin_f32(2.0 * PI * 184.997 * dt + 0.4)
                    + 0.18 * vx_cap_sin_f32(2.0 * PI * 246.942 * dt + 0.9)
                    + 0.15 * vx_cap_sin_f32(2.0 * PI * 369.994 * dt + 1.3)
                    + 0.13 * vx_cap_sin_f32(2.0 * PI * 493.883 * dt + 1.7)
                    + 0.11 * vx_cap_sin_f32(2.0 * PI * 739.989 * dt + 2.1));
        }
        cap.process_mono_buffer(&mut blk);
        let tel = cap.latest_hop_telemetry();
        if tel.content_class == (VxCaptureContentClass::PolyphonicMusic as u8) {
            poly_seen = true;
            assert_eq!(tel.allow_vocal_stroke_rescue, 0);
        }
    }
    assert!(
        poly_seen,
        "Mono Hi-Z guitar chord should trigger Firewall-B PolyphonicMusic"
    );
}

#[test]
fn test_14_soft_fingerpicked_guitar_ramp_freezes_via_lookahead_innovation_clutch() {
    let fs = 44_100_u32;
    let lead_in = (fs as usize) / 2;
    let play_len = fs as usize * 2;
    let total = lead_in + play_len;
    let mut cfg = VxUniversalCaptureConfig::musician_xlr_hiz_interface_default(fs, true);
    cfg.mono_capsule_mode = 1;
    let mut st = VxUniversalCaptureState::new(cfg);

    let mut clean = std::vec![0.0_f32; total];
    let mut dirty = std::vec![0.0_f32; total];
    for n in 0..total {
        let t = (n as f32) / (fs as f32);
        let f0 = 60.03_f32;
        let buzz = 0.012 * vx_cap_sin_f32(2.0 * PI * f0 * t + 0.3)
            + 0.008 * vx_cap_sin_f32(2.0 * PI * 3.0 * f0 * t + 0.9)
            + 0.005 * vx_cap_sin_f32(2.0 * PI * 5.0 * f0 * t - 0.6)
            + 0.003 * vx_cap_cos_f32(2.0 * PI * 11.0 * f0 * t + 0.8)
            + 0.0025 * vx_cap_sin_f32(2.0 * PI * 13.0 * f0 * t - 1.1)
            + 0.002 * vx_cap_sin_f32(2.0 * PI * 3_000.0 * t + 0.4);
        let g = if n >= lead_in {
            let dt = ((n - lead_in) as f32) / (fs as f32);
            // Gentle 35 ms fingerpicked ramp starting at 0.000 -> crosses 0.002 long before 0.048!
            let ramp = (((n - lead_in) as f32) / 1_540.0).min(1.0);
            let decay = 1.0 / (1.0 + 0.45 * dt);
            ramp * decay
                * (0.14 * vx_cap_sin_f32(2.0 * PI * 98.00 * dt)
                    + 0.12 * vx_cap_sin_f32(2.0 * PI * 146.83 * dt + 0.5)
                    + 0.09 * vx_cap_sin_f32(2.0 * PI * 293.66 * dt + 1.0)
                    + 0.07 * vx_cap_sin_f32(2.0 * PI * 392.00 * dt + 1.4))
        } else {
            0.0
        };
        clean[n] = g;
        dirty[n] = g + buzz;
    }

    let lat = VX_CAP_TOTAL_LATENCY_FRAMES;
    let mut out = Vec::with_capacity(total);
    for i in 0..(total + lat) {
        let mut l = dirty.get(i).copied().unwrap_or(0.0);
        let mut r = l;
        st.tick_stereo(&mut l, &mut r);
        if i >= lat {
            out.push(l);
        }
    }

    let mut sig_e = 0.0_f64;
    let mut err_before = 0.0_f64;
    let mut err_after = 0.0_f64;
    for i in lead_in..total {
        let c = clean[i] as f64;
        let d = dirty[i] as f64;
        let o = out[i] as f64;
        sig_e += c * c;
        err_before += (d - c) * (d - c);
        err_after += (o - c) * (o - c);
    }
    let snr_before = 10.0 * (sig_e / err_before).log10();
    let snr_after = 10.0 * (sig_e / err_after).log10();
    let improvement_db = snr_after - snr_before;
    assert!(
        improvement_db > 28.0,
        "Expected > 28 dB hum + 13th-harmonic dimmer cancellation across soft fingerpicked ramp, got {improvement_db:.2} dB"
    );
}

#[test]
fn test_15_non_finite_config_phasors_and_math_intrinsics_remain_finite() {
    assert_eq!(vx_cap_sqrt_f32(f32::INFINITY), f32::INFINITY);
    assert_eq!(vx_cap_sqrt_f32(f32::NAN), 0.0);
    assert_eq!(vx_cap_sqrt_f32(-4.0), 0.0);
    let huge_sin = vx_cap_sin_f32(1.0e12);
    assert!(huge_sin.is_finite() && (-1.0..=1.0).contains(&huge_sin));
    assert_eq!(vx_cap_sin_f32(f32::NAN), 0.0);
    assert_eq!(vx_cap_sin_f32(f32::INFINITY), 0.0);

    let (v_u16, t_u16, r_u16) = quantize_vxd1_unity_weights(f32::NAN, f32::INFINITY);
    assert_eq!(v_u16, 0);
    assert_eq!(t_u16, 0);
    assert_eq!(r_u16, VX_CAP_VXD1_UNITY_U16);

    let mut cfg = VxUniversalCaptureConfig::smart_field_and_os_mic_default(48_000, false);
    cfg.auto_speech_cleanup_amount = f32::NAN;
    cfg.speech_wind_rumble_guard = f32::NAN;
    let mut st = VxUniversalCaptureState::new(cfg);
    st.seed_prelocked_mains_hum(
        60,
        60.0,
        &[f32::INFINITY; VX_CAP_HUM_HARMONICS],
        &[f32::NAN; VX_CAP_HUM_HARMONICS],
        &[1.0e30; VX_CAP_HUM_HARMONICS],
        &[1.0e30; VX_CAP_HUM_HARMONICS],
        &[f32::INFINITY; VX_CAP_USB_HARMONICS],
        &[0.0; VX_CAP_USB_HARMONICS],
        &[0.0; VX_CAP_USB_HARMONICS],
        &[0.0; VX_CAP_USB_HARMONICS],
    );
    let mut buf = [0.25_f32; 4_096];
    st.process_interleaved_stereo(&mut buf);
    assert!(buf.iter().all(|s| s.is_finite()));
}

#[test]
fn test_16_stage4_guards_huge_inputs_extreme_rates_subnormals_and_header_nan() {
    assert!(
        VxUniversalCaptureState::state_size_bytes() <= VX_CAP_STATE_MAX_BYTES,
        "Law 71 SRAM ceiling must stay <= 24 KiB"
    );

    let bad_spec = VxVxd1HeaderSpec {
        total_frames: 1_024,
        sample_rate_hz: 48_000,
        clipped_plateaus: 3,
        recommended_headroom_gain: f32::NAN,
        hop_count: 4,
        peak_bucket_count: 4,
        channels: 2,
        overall_class: 99,
        declip_applied: 1,
    };
    let mut hdr = [0_u8; VX_CAP_VXD1_HEADER_BYTES];
    encode_vxd1_chunk_header_no_heap(&bad_spec, &mut hdr);
    let decoded_gain = f32::from_le_bytes([hdr[24], hdr[25], hdr[26], hdr[27]]);
    assert!(decoded_gain.is_finite() && (decoded_gain - 1.0).abs() < 1.0e-6);

    for sr in [0_u32, 8_000, 384_000, u32::MAX] {
        let mut cfg = VxUniversalCaptureConfig::smart_field_and_os_mic_default(sr, false);
        cfg.enable_hum_canceler = 1;
        cfg.mains_hz_mode = 0;
        let mut st = VxUniversalCaptureState::new(cfg);

        // Huge finite spikes must never overflow squared COLA energy to Inf/NaN
        let mut hostile = [0.0_f32; 2_048];
        for (i, sample) in hostile.iter_mut().enumerate() {
            *sample = match i % 5 {
                0 => 1.0e30_f32,
                1 => -1.0e30_f32,
                2 => f32::NAN,
                3 => 1.0e-30_f32,
                _ => 0.12_f32,
            };
        }
        st.process_interleaved_stereo(&mut hostile);
        assert!(
            hostile.iter().all(|s| s.is_finite()),
            "All stereo outputs must stay finite at sample rate {sr}"
        );

        // Subnormal inputs must flush cleanly to zero without lingering denormals
        let mut tiny = [1.0e-28_f32; 1_024];
        st.reset();
        st.process_mono_buffer(&mut tiny);
        assert!(tiny.iter().all(|s| s.is_finite() && *s == 0.0));
    }
}
