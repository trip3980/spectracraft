//! Deterministic acoustic conformance unit tests for `VxVoiceOemState` (`v3.2`).

use super::*;
use core::f32::consts::PI;
use std::vec::Vec;

#[test]
fn test_static_sram_budget_fits_on_chip_mcu_tcm() {
    let bytes = VxVoiceOemState::state_size_bytes();
    assert!(
        bytes <= 24_576,
        "OEM state exceeded 24 KiB MCU SRAM target: {bytes} bytes"
    );
}

#[test]
fn test_no_std_math_and_512pt_fft_cola_identity() {
    assert!((vx_sqrt_f32(2.0) - core::f32::consts::SQRT_2).abs() < 1.0e-6);
    assert!((vx_sin_f32(0.5 * PI) - 1.0).abs() < 1.0e-6);
    assert!((vx_exp_f32(vx_ln_f32(0.37)) - 0.37).abs() < 2.0e-3);

    let mut re = [0.0_f32; VX_FFT_LEN];
    let mut im = [0.0_f32; VX_FFT_LEN];
    for (n, slot) in re.iter_mut().enumerate() {
        *slot = vx_sin_f32(0.11 * (n as f32)) * 0.65;
    }
    let orig = re;
    fft_in_place_512(&mut re, &mut im, false);
    fft_in_place_512(&mut re, &mut im, true);
    for n in 0..VX_FFT_LEN {
        assert!(
            (re[n] - orig[n]).abs() < 1.5e-5,
            "512-pt FFT/IFFT roundtrip error at {n}: {} vs {}",
            re[n],
            orig[n]
        );
    }
}

#[test]
fn test_broadband_rf_static_suppressed_by_over_45_db() {
    let fs = 48_000_u32;
    let mut state = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
        VxOemEndpointProfile::FullRangeLuxurySpeaker,
        fs,
    ));
    let mut x = 0x1234_5678_u32;
    let mut static_in = Vec::with_capacity(24_000);
    for _ in 0..24_000 {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        let wn = ((x as f32) / (u32::MAX as f32)) * 2.0 - 1.0;
        static_in.push(wn * 0.03);
    }
    let mut out = static_in.clone();
    for blk in out.chunks_mut(128) {
        state.process_block(blk);
    }
    let mut p_in = 0.0_f64;
    let mut p_out = 0.0_f64;
    for idx in 8_000..23_000 {
        p_in += (static_in[idx] as f64).powi(2);
        p_out += (out[idx] as f64).powi(2);
    }
    let atten_db = 10.0 * (p_out / p_in).log10();
    assert!(
        atten_db < -45.0,
        "Expected >45 dB broadband static suppression, got {atten_db:.2} dB"
    );
}

#[test]
fn test_post_ptt_squelch_tail_muted_while_bandlimited_sibilant_preserved() {
    let fs = 48_000_u32;
    let mut state = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
        VxOemEndpointProfile::FullRangeLuxurySpeaker,
        fs,
    ));
    let mut x = 0x9E37_79B9_u32;
    let mut next_wn = || -> f32 {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        ((x as f32) / (u32::MAX as f32)) * 2.0 - 1.0
    };

    let mut sibilant_hp = VxBiquad::highpass(fs as f32, 1900.0, 0.8);
    let mut sibilant_lp = VxBiquad::lowpass(fs as f32, 2850.0, 0.8);
    let mut hull_lp = VxBiquad::lowpass(fs as f32, 160.0, 0.9);

    let mut clean_sib_only = Vec::with_capacity(30_000);
    let mut stream = Vec::with_capacity(30_000);
    for n in 0..30_000 {
        let hull = hull_lp.tick(next_wn()) * 0.055;
        let rf_static = next_wn() * 0.016;
        let sib = if (8_000..15_000).contains(&n) {
            sibilant_lp.tick(sibilant_hp.tick(next_wn())) * 0.22
        } else {
            0.0
        };
        let squelch_tail = if (20_000..27_000).contains(&n) {
            next_wn() * 0.12
        } else {
            0.0
        };
        clean_sib_only.push(sib);
        stream.push(hull + rf_static + sib + squelch_tail);
    }
    let orig = stream.clone();
    for blk in stream.chunks_mut(128) {
        state.process_block(blk);
    }

    let rms_slice = |buf: &[f32]| -> f64 {
        let s: f64 = buf.iter().map(|&v| (v as f64).powi(2)).sum();
        (s / (buf.len() as f64)).sqrt()
    };
    let sib_in_db = 20.0
        * rms_slice(&clean_sib_only[9_000..14_000])
            .max(1.0e-9)
            .log10();
    let sib_out_db = 20.0 * rms_slice(&stream[9_600..14_600]).max(1.0e-9).log10();
    let sq_in_db = 20.0 * rms_slice(&orig[22_000..26_800]).max(1.0e-9).log10();
    let sq_out_db = 20.0 * rms_slice(&stream[22_000..26_800]).max(1.0e-9).log10();

    assert!(
        sib_out_db > sib_in_db - 1.8,
        "Bandlimited human sibilant was attenuated by more than 1.8 dB: in={sib_in_db:.2} dB, out={sib_out_db:.2} dB"
    );
    assert!(
        sq_out_db - sq_in_db < -45.0,
        "Post-PTT squelch tail was not suppressed by >45 dB: in={sq_in_db:.1} dB, out={sq_out_db:.1} dB"
    );
}

#[test]
fn test_arinc_714a_selcal_dual_tone_passthrough_and_zero_click_continuity() {
    let fs = 48_000_u32;
    let mut state = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
        VxOemEndpointProfile::MaritimeCompartmentSpeaker,
        fs,
    ));
    let len = 40_000_usize;
    let mut input = Vec::with_capacity(len);
    for n in 0..len {
        let t = (n as f32) / (fs as f32);
        let tone = if n < 4096 {
            0.002 * vx_sin_f32(2.0 * PI * 60.0 * t)
        } else if n < 28_000 {
            let fade =
                (((n - 4096) as f32) / 480.0).min(1.0) * (((28_000 - n) as f32) / 480.0).min(1.0);
            fade * (0.28 * vx_sin_f32(2.0 * PI * 312.6 * t)
                + 0.28 * vx_sin_f32(2.0 * PI * 716.1 * t))
        } else {
            let fade = (((n - 28_000) as f32) / 480.0).min(1.0);
            fade * (0.20 * vx_sin_f32(2.0 * PI * 130.0 * t)
                + 0.18 * vx_sin_f32(2.0 * PI * 390.0 * t)
                + 0.12 * vx_sin_f32(2.0 * PI * 650.0 * t))
        };
        input.push(tone);
    }
    let mut output = input.clone();
    for block in output.chunks_mut(128) {
        state.process_block(block);
    }

    let mut in_pow = 0.0_f64;
    let mut out_pow = 0.0_f64;
    for idx in 14_000..26_000 {
        let ref_s = input[idx - VX_TOTAL_LATENCY_SAMPLES] as f64;
        let out_s = output[idx] as f64;
        in_pow += ref_s * ref_s;
        out_pow += out_s * out_s;
    }
    let gain_err_db = (10.0 * (out_pow / in_pow).log10()).abs();
    assert!(
        gain_err_db < 0.25,
        "SELCAL dual-tone gain error exceeded 0.25 dB: {gain_err_db:.4} dB"
    );

    let mut max_d2 = 0.0_f32;
    for idx in 1_000..(len - 2) {
        let d2 = (output[idx + 1] - 2.0 * output[idx] + output[idx - 1]).abs();
        if d2 > max_d2 {
            max_d2 = d2;
        }
    }
    assert!(
        max_d2 < 0.025,
        "Detected waveform click discontinuity during SELCAL->voice transition: max_d2={max_d2}"
    );
}

#[test]
fn test_electrical_bus_hum_lockout_prevents_false_bypass() {
    let fs = 48_000_u32;
    let mut state = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
        VxOemEndpointProfile::FullRangeLuxurySpeaker,
        fs,
    ));
    let mut hum = Vec::with_capacity(24_000);
    for n in 0..24_000 {
        let t = (n as f32) / (fs as f32);
        hum.push(
            0.015 * vx_sin_f32(2.0 * PI * 60.0 * t) + 0.010 * vx_sin_f32(2.0 * PI * 400.0 * t),
        );
    }
    for chunk in hum.chunks_mut(128) {
        state.process_block(chunk);
    }
    assert!(
        state.current_tone_bypass_blend() < 0.05,
        "Stationary 60/400 Hz bus hum falsely triggered SELCAL tone bypass"
    );
}

#[test]
fn test_pinched_female_220hz_voice_restores_fundamental_with_zero_wobble_and_zero_clicks() {
    let fs = 48_000_u32;
    let mut state = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
        VxOemEndpointProfile::FullRangeLuxurySpeaker,
        fs,
    ));
    let mut fem = Vec::with_capacity(32_000);
    for n in 0..32_000 {
        let t = (n as f32) / (fs as f32);
        let env = if n < 4096 { 0.001 } else { 0.26 };
        fem.push(
            env * (0.08 * vx_sin_f32(2.0 * PI * 220.0 * t)
                + 0.45 * vx_sin_f32(2.0 * PI * 440.0 * t + 0.3)
                + 0.32 * vx_sin_f32(2.0 * PI * 660.0 * t + 0.7)
                + 0.18 * vx_sin_f32(2.0 * PI * 880.0 * t + 1.1)),
        );
    }
    for chunk in fem.chunks_mut(128) {
        state.process_block(chunk);
    }
    let win = 1091_usize;
    let mut rms_vals = [0.0_f32; 6];
    for (w_idx, slot) in rms_vals.iter_mut().enumerate() {
        let start = 22_000 + w_idx * win;
        let mut sq = 0.0_f32;
        for &s in &fem[start..start + win] {
            sq += s * s;
        }
        *slot = vx_sqrt_f32(sq / (win as f32));
    }
    let min_r = rms_vals.iter().fold(10.0_f32, |a, &b| a.min(b));
    let max_r = rms_vals.iter().fold(0.0_f32, |a, &b| a.max(b));
    assert!(
        max_r / (min_r + 1.0e-9) < 1.025,
        "Detected envelope wobble on pinched 220 Hz female harmonic complex: min={min_r}, max={max_r}"
    );

    let mut max_d2 = 0.0_f32;
    for idx in 8_000..31_900 {
        let d2 = (fem[idx + 1] - 2.0 * fem[idx] + fem[idx - 1]).abs();
        if d2 > max_d2 {
            max_d2 = d2;
        }
    }
    assert!(
        max_d2 < 0.024,
        "Detected click discontinuity on pinched 220 Hz female vowel: max_d2={max_d2}"
    );
}

#[test]
fn test_wideband_open_air_voice_experiences_minimal_pinch_intervention() {
    let fs = 48_000_u32;
    let mut state = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
        VxOemEndpointProfile::FullRangeLuxurySpeaker,
        fs,
    ));
    let mut wb = Vec::with_capacity(28_000);
    for n in 0..28_000 {
        let t = (n as f32) / (fs as f32);
        let env = if n < 4096 { 0.0005 } else { 0.22 };
        let mut s = 0.0_f32;
        for m in 1..=30 {
            s += (1.0 / (m as f32)) * vx_sin_f32(2.0 * PI * 180.0 * (m as f32) * t);
        }
        wb.push(env * s * 0.45);
    }
    for chunk in wb.chunks_mut(128) {
        state.process_block(chunk);
    }
    assert!(
        state.low_pinch_smooth < 0.05 && state.high_pinch_smooth < 0.05,
        "Wideband open-air voice falsely triggered narrowband pinch intervention: low={}, high={}",
        state.low_pinch_smooth,
        state.high_pinch_smooth
    );
}

#[test]
fn test_clean_studio_waveform_passthrough_invariance() {
    let fs = 48_000_u32;
    let mut state = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
        VxOemEndpointProfile::FullRangeLuxurySpeaker,
        fs,
    ));
    let mut clean = Vec::with_capacity(32_000);
    for n in 0..32_000 {
        let t = (n as f32) / (fs as f32);
        let env = if n < 4_000 {
            0.0
        } else if n < 18_000 {
            0.18
        } else {
            0.020
        };
        let mut s = 0.0_f32;
        for m in 1..=28 {
            s += (1.0 / (m as f32)) * vx_cos_f32(2.0 * PI * 145.0 * (m as f32) * t);
        }
        clean.push(env * s * 0.28);
    }
    let mut out = clean.clone();
    for blk in out.chunks_mut(128) {
        state.process_block(blk);
    }

    let lat = VX_TOTAL_LATENCY_SAMPLES;
    let mut dot = 0.0_f64;
    let mut p_in = 0.0_f64;
    let mut p_out = 0.0_f64;
    for idx in 8_000..28_000 {
        let a = clean[idx] as f64;
        let b = out[idx + lat] as f64;
        dot += a * b;
        p_in += a * a;
        p_out += b * b;
    }
    let r = dot / ((p_in * p_out).sqrt() + 1.0e-15);
    let gain_db = (10.0 * (p_out / (p_in + 1.0e-15)).log10()).abs();
    assert!(
        r > 0.995 && gain_db < 0.25,
        "Clean studio waveform invariance violated: r={r:.4}, gain_err={gain_db:.3} dB"
    );
}

#[test]
fn test_stage4_oem_guards_huge_inputs_extreme_rates_subnormals_and_zip_bounds() {
    assert!(VxVoiceOemState::state_size_bytes() <= 24_576);

    assert!(
        crate::vocal_rescue::process_mono_voice_clip_latency_aligned(
            &[],
            48_000,
            VxOemEndpointProfile::FullRangeLuxurySpeaker
        )
        .is_empty()
    );

    for sr in [0_u32, 8_000, 96_000, u32::MAX] {
        let mut cfg =
            VxVoiceOemConfig::from_profile(VxOemEndpointProfile::FullRangeLuxurySpeaker, sr);
        cfg.chest_warmth_gain = f32::NAN;
        cfg.intelligibility_tilt_gain = f32::INFINITY;
        cfg.noise_peel_amount = f32::NEG_INFINITY;
        let mut state = VxVoiceOemState::new(cfg);

        let mut hostile = [0.0_f32; 2_048];
        for (i, slot) in hostile.iter_mut().enumerate() {
            *slot = match i % 5 {
                0 => 1.0e30_f32,
                1 => -1.0e30_f32,
                2 => f32::NAN,
                3 => 1.0e-30_f32,
                _ => 0.12_f32,
            };
        }
        state.process_block(&mut hostile);
        assert!(
            hostile.iter().all(|s| s.is_finite()),
            "OEM block outputs must stay finite at rate {sr}"
        );

        let analysis =
            crate::engine_primitives::analyze_audio_clip_for_engine_routing(&hostile, sr);
        assert!(analysis.syllabic_modulation_depth.is_finite());
        assert!(analysis.sustained_chord_persistence.is_finite());

        state.reset();
        let mut tiny = [1.0e-28_f32; 1_024];
        state.process_block(&mut tiny);
        assert!(tiny.iter().all(|s| s.is_finite() && *s == 0.0));
    }

    let mut cola = crate::engine_primitives::VxZeroPhaseCola512::new();
    for i in 0..1_024 {
        let x = if i % 4 == 0 { 1.0e30_f32 } else { f32::NAN };
        let (p, r) = cola.tick_partition_of_unity(x, |_psd, mask| {
            mask[0] = f32::NAN;
            mask[1] = f32::INFINITY;
        });
        assert!(p.is_finite() && r.is_finite());
    }

    assert_eq!(
        crate::kit_zip::parse_and_verify_pkzip_entries(&[0_u8; 10]),
        Err(crate::kit_zip::VxKitZipError::MalformedZipHeader)
    );
}
