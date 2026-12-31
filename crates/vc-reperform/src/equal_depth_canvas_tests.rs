// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit and adversarial tests for Law 49 Equal-Depth Studio-Canvas Re-Recorder.

use super::*;

fn synthesize_piano_like_16bit(
    sr: u32,
    frames: usize,
    onset: usize,
    peak_amp: f64,
    hiss_amp: f64,
    dc_lsbs: f64,
) -> UniversalWav {
    let mut left = vec![0.0_f64; frames];
    let mut right = vec![0.0_f64; frames];
    let mut rng: u64 = 0x517C_C1B7_2722_0A95;
    let mut next_hiss = || -> f64 {
        rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let u1 = ((rng >> 32) as f64) / (u32::MAX as f64);
        rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let u2 = ((rng >> 32) as f64) / (u32::MAX as f64);
        (u1 + u2 - 1.0) * hiss_amp
    };
    let dc = dc_lsbs / 32_768.0;
    for i in 0..frames {
        let hl = next_hiss();
        let hr = next_hiss();
        let mut sig = 0.0_f64;
        if i >= onset {
            let t = ((i - onset) as f64) / f64::from(sr);
            let f0 = 440.0;
            for p in 1..=6_usize {
                let pf = p as f64;
                let fp = f0 * pf * (1.0 + 0.00045 * pf * pf).sqrt();
                let env = (-t * (1.0 + 0.30 * pf)).exp();
                sig += (peak_amp * 0.68 / (pf * pf)) * env * (TAU * fp * t).sin();
            }
        }
        left[i] = ((dc + sig + hl) * 32_768.0)
            .round()
            .clamp(-32_768.0, 32_767.0)
            / 32_768.0;
        right[i] = ((dc + 0.86 * sig + hr) * 32_768.0)
            .round()
            .clamp(-32_768.0, 32_767.0)
            / 32_768.0;
    }
    UniversalWav {
        channels: 2,
        sample_rate: sr,
        bits_per_sample: 16,
        format_tag: 1,
        sub_format: 1,
        ch_data: vec![left, right],
    }
}

#[test]
fn law49_prenormalized_16bit_imposter_quantum_step_and_hiss_suppression() {
    let sr = 44_100_u32;
    // -43.2 dBFS peak (~227 total p2p steps = ~8.82 bits) + -78 dBFS preamp hiss
    let raw_pp = synthesize_piano_like_16bit(sr, 66_150, 8_820, 0.006_9, 0.000_13, 17.0);
    let dc = 17.0 / 32_768.0;
    let raw_ac_pk = raw_pp.ch_data[0]
        .iter()
        .fold(0.0_f64, |m, &v| m.max((v - dc).abs()));
    let dumb_gain = 10.0_f64.powf(-1.10 / 20.0) / raw_ac_pk;

    let imp_ch: Vec<Vec<f64>> = raw_pp
        .ch_data
        .iter()
        .map(|ch| {
            ch.iter()
                .map(|&v| {
                    (((v - dc) * dumb_gain) * 32_767.0)
                        .round()
                        .clamp(-32_768.0, 32_767.0)
                        / 32_768.0
                })
                .collect()
        })
        .collect();
    let imposter_wav = UniversalWav {
        channels: 2,
        sample_rate: sr,
        bits_per_sample: 16,
        format_tag: 1,
        sub_format: 1,
        ch_data: imp_ch,
    };

    let res = rerecord_to_equal_depth_studio_canvas(
        &imposter_wav,
        EqualDepthConfig {
            label: String::from("PreNorm16b.Imposter"),
            ..EqualDepthConfig::default()
        },
    );
    let r = &res.receipt;
    assert!(
        r.detected_quantum_lsb >= 100.0,
        "expected >= 100 LSB quantum step on -1.1 dBFS imposter, got {}",
        r.detected_quantum_lsb
    );
    assert!(
        (r.detected_true_bits - 8.8).abs() < 0.35,
        "expected true bits within 0.35 of 8.8, got {}",
        r.detected_true_bits
    );
    assert!(r.is_prenormalized_imposter);
    assert!(
        r.floor_advantage_over_fader_db >= 55.0,
        "expected >= +55 dB baked-in hiss suppression, got {} dB",
        r.floor_advantage_over_fader_db
    );
}

#[test]
fn law49_gate_immune_preroll_continuous_sawtooth_and_multidynamic_convergence() {
    let sr = 44_100_u32;
    let frames = 66_150_usize;

    // 1. -300 dBFS hard-gated pre-roll (first 200 ms exact 0.0) followed by tone + -92 dBFS un-gated tail
    let mut gated_l = vec![0.0_f64; frames];
    let mut gated_r = vec![0.0_f64; frames];
    let mut rng: u64 = 0x1234_5678_9ABC_DEF0;
    for i in 8_820..frames {
        rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let n_val = (((rng >> 32) as f64) / (u32::MAX as f64) - 0.5) * 0.000_05;
        let t = ((i - 8_820) as f64) / f64::from(sr);
        let env = if t < 0.75 { (-2.2 * t).exp() } else { 0.0 };
        let s = 0.22 * env * (TAU * 196.0 * t).sin() + n_val;
        gated_l[i] = s;
        gated_r[i] = s * 0.95;
    }
    let wav_gated = UniversalWav {
        channels: 2,
        sample_rate: sr,
        bits_per_sample: 24,
        format_tag: 0xFFFE,
        sub_format: 1,
        ch_data: vec![gated_l, gated_r],
    };
    let res_gated = rerecord_to_equal_depth_studio_canvas(&wav_gated, EqualDepthConfig::default());
    assert!(
        res_gated.receipt.raw_analog_floor_dbfs.is_finite()
            && res_gated.receipt.raw_analog_floor_dbfs > -155.0,
        "hard-gated -300 dBFS pre-roll must never yield zero noise floor"
    );

    // 2. 0 ms continuous multi-harmonic sawtooth/guitar clip (25 harmonics at C3 = 130.81 Hz)
    let mut saw_l = vec![0.0_f64; frames];
    let mut saw_r = vec![0.0_f64; frames];
    for i in 0..frames {
        let t = (i as f64) / f64::from(sr);
        let mut s = 0.0_f64;
        for h in 1..=25_usize {
            let hf = h as f64;
            s += (0.20 / hf) * (TAU * 130.8128 * hf * t).sin();
        }
        saw_l[i] = s;
        saw_r[i] = s * 0.97;
    }
    let wav_saw = UniversalWav {
        channels: 2,
        sample_rate: sr,
        bits_per_sample: 24,
        format_tag: 0xFFFE,
        sub_format: 1,
        ch_data: vec![saw_l.clone(), saw_r],
    };
    let res_saw = rerecord_to_equal_depth_studio_canvas(&wav_saw, EqualDepthConfig::default());
    assert!(
        res_saw.receipt.peel_strength_pct < 3.0,
        "0 ms continuous multi-harmonic sawtooth must incur 0% false harmonic stripping, got {}%",
        res_saw.receipt.peel_strength_pct
    );
    // Verify bit-transparent harmonic preservation after undoing uniform gain lift
    let inv_gain = 10.0_f64.powf(res_saw.receipt.original_capture_gain_offset_db / 20.0);
    let (mut sp, mut ep) = (0.0_f64, 0.0_f64);
    for (&s, &r) in saw_l[1024..(frames - 1024)]
        .iter()
        .zip(res_saw.out_channels[0][1024..(frames - 1024)].iter())
    {
        let rec = r * inv_gain;
        sp += s * s;
        ep += (s - rec).powi(2);
    }
    let saw_snr = 10.0 * (sp / ep.max(1.0e-30)).log10();
    assert!(
        saw_snr >= 100.0,
        "continuous sawtooth must retain >= 100 dB harmonic fidelity, got {saw_snr:.1} dB"
    );

    // 3. Multi-dynamic pp / mf / ff + sustained wind/synth loudness convergence <= 3.8 LU & peak <= -2.20 dBFS
    let wav_pp = synthesize_piano_like_16bit(sr, frames, 6_615, 0.008_0, 0.000_11, 14.0);
    let wav_mf = synthesize_piano_like_16bit(sr, frames, 6_615, 0.075_0, 0.000_11, 11.0);
    let wav_ff = synthesize_piano_like_16bit(sr, frames, 6_615, 0.420_0, 0.000_11, 28.0);
    let wind_ch: Vec<f64> = (0..frames)
        .map(|i| {
            let t = (i as f64) / f64::from(sr);
            0.58 * (TAU * 523.25 * t).sin() + 0.14 * (TAU * 1046.50 * t).sin()
        })
        .collect();
    let wav_wind = UniversalWav {
        channels: 1,
        sample_rate: sr,
        bits_per_sample: 16,
        format_tag: 1,
        sub_format: 1,
        ch_data: vec![wind_ch],
    };

    let suite = [&wav_pp, &wav_mf, &wav_ff, &wav_wind, &wav_saw];
    let mut lufs_vals = Vec::with_capacity(suite.len());
    for w in suite {
        let r = rerecord_to_equal_depth_studio_canvas(w, EqualDepthConfig::default());
        assert!(
            r.receipt.out_peak_dbfs <= -2.20 + 1.0e-6,
            "peak exceeded -2.20 dBFS ceiling: {}",
            r.receipt.out_peak_dbfs
        );
        lufs_vals.push(r.receipt.out_lufs_active);
    }
    let min_lu = lufs_vals.iter().copied().fold(f64::INFINITY, f64::min);
    let max_lu = lufs_vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!(
        max_lu - min_lu <= 3.8,
        "expected multi-dynamic + wind/synth foreground LUFS convergence <= 3.8 LU, got {:.2} LU ({min_lu:.2}..{max_lu:.2})",
        max_lu - min_lu
    );

    // 4. Dynamic Velocity Blend & Locked Two-Take 24-bit WAV A/B Export
    let r_pp = rerecord_to_equal_depth_studio_canvas(&wav_pp, EqualDepthConfig::default());
    let blended_orig = apply_dynamic_velocity_blend(
        &r_pp.out_channels,
        r_pp.receipt.original_capture_gain_offset_db,
        1.0,
    );
    let pk_orig_blend = blended_orig[0].iter().fold(0.0_f32, |m, &v| m.max(v.abs()));
    assert!(
        pk_orig_blend < 0.02,
        "100% velocity blend restores original pp amplitude"
    );

    let ab_wav = build_locked_two_take_ab_wav_24bit(&wav_pp, &r_pp, Some(8_820), 2_205);
    let decoded_ab = decode_universal_wav_bytes(&ab_wav, None).unwrap();
    assert_eq!(decoded_ab.bits_per_sample, 24);
    assert_eq!(decoded_ab.ch_data[0].len(), 8_820 * 2 + 2_205);
}

#[test]
fn adversarial_equal_depth_canvas_rejects_nan_config_bad_wav_and_unbounded_sr() {
    // B3: detect_true_quantization_bits with ac_peak = NaN and Infinity must stay finite
    let (bits_nan, q_nan) = detect_true_quantization_bits(&[0.1, 0.2, 0.3], 16, f64::NAN);
    assert!(bits_nan.is_finite() && q_nan.is_finite());
    let (bits_inf, q_inf) = detect_true_quantization_bits(&[0.1, 0.2, 0.3], 16, f64::INFINITY);
    assert!(bits_inf.is_finite() && q_inf.is_finite());

    // B1: decode_universal_wav_bytes rejects unsupported bps=0 / excessive channels before allocation
    let mut bad_wav = encode_stereo_24bit_tpdf_wav_bytes(&[0.0; 16], &[0.0; 16], 48_000);
    // Set channels = 65535 (bytes 22..24) and bps = 0 (bytes 34..36)
    bad_wav[22] = 0xFF;
    bad_wav[23] = 0xFF;
    bad_wav[34] = 0x00;
    bad_wav[35] = 0x00;
    assert!(decode_universal_wav_bytes(&bad_wav, None).is_err());

    // B4: measure_active_k_loudness_lufs with sr = u32::MAX & huge finite sample 1.0e200 stays finite
    let extreme = vec![vec![1.0e200_f64; 1024]];
    let lufs_ext = measure_active_k_loudness_lufs(&extreme, 0, u32::MAX);
    assert!(lufs_ext.is_finite());

    // B5: rerecord_to_equal_depth_studio_canvas with NaN config fields & NaN sample & sr = u32::MAX
    let mut ch = vec![0.0_f64; 2048];
    for (i, slot) in ch.iter_mut().enumerate() {
        *slot = 0.25 * (TAU * 440.0 * (i as f64) / 48_000.0).sin();
    }
    ch[10] = f64::NAN;
    let wav = UniversalWav {
        channels: 1,
        sample_rate: u32::MAX,
        bits_per_sample: 24,
        format_tag: 1,
        sub_format: 1,
        ch_data: vec![ch],
    };
    let nan_cfg = EqualDepthConfig {
        label: String::from("AdversarialNanConfig"),
        target_lufs: f64::NAN,
        peak_ceiling_dbfs: f64::INFINITY,
        target_clean_floor_dbfs: f64::NEG_INFINITY,
    };
    let res = rerecord_to_equal_depth_studio_canvas(&wav, nan_cfg);
    assert!(res.sample_rate <= 384_000);
    assert!(res.receipt.applied_lift_db.is_finite());
    assert!(res.receipt.out_peak_dbfs.is_finite());
    assert!(res.out_channels[0].iter().all(|v| v.is_finite()));

    let blended_huge = apply_dynamic_velocity_blend(&[vec![1.0e38_f64, -1.0e38_f64]], 20.0, 1.0);
    assert!(blended_huge[0].iter().all(|v| v.is_finite()));
}
