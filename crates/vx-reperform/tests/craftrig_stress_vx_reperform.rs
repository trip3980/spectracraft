// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Outside-wall stress tests covering `vx_reperform::equal_depth_canvas` entry points.
#![forbid(unsafe_code)]

use std::f64::consts::{PI, TAU};
use std::fs;
use std::path::PathBuf;
use std::process;

use vx_reperform::equal_depth_canvas::{
    apply_dynamic_velocity_blend, detect_true_quantization_bits,
    encode_stereo_24bit_tpdf_wav_bytes, fft_radix2_eq, measure_active_k_loudness_lufs,
    read_universal_wav, rerecord_to_equal_depth_studio_canvas, wrap_phase_pi, EqualDepthConfig,
};

fn build_temp_wav_path(tag: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("vx_reperform_stress_{}_{}.wav", process::id(), tag));
    path
}

#[test]
fn stress_fft_radix2_eq_finite_boundary_and_non_finite() {
    let mut empty_re: [f64; 0] = [];
    let mut empty_im: [f64; 0] = [];
    fft_radix2_eq(&mut empty_re, &mut empty_im, false);
    fft_radix2_eq(&mut empty_re, &mut empty_im, true);

    let mut single_re = [2.5_f64];
    let mut single_im = [-1.25_f64];
    fft_radix2_eq(&mut single_re, &mut single_im, false);
    assert_eq!(single_re, [2.5]);
    assert_eq!(single_im, [-1.25]);
    fft_radix2_eq(&mut single_re, &mut single_im, true);
    assert_eq!(single_re, [2.5]);
    assert_eq!(single_im, [-1.25]);

    // Non-power-of-two FFT lengths return immediately without modifying input slices.
    let mut odd_re = [1.0_f64, 2.0, 3.0];
    let mut odd_im = [-1.0_f64, 0.5, 4.0];
    fft_radix2_eq(&mut odd_re, &mut odd_im, false);
    assert_eq!(odd_re, [1.0, 2.0, 3.0]);
    assert_eq!(odd_im, [-1.0, 0.5, 4.0]);

    let mut short_re = [0.25_f64, -0.5, 0.75, -1.0];
    let mut long_im = [0.0_f64; 6];
    fft_radix2_eq(&mut short_re, &mut long_im, false);
    fft_radix2_eq(&mut short_re, &mut long_im, true);

    let mut orig_re = [0.0_f64; 16];
    let mut orig_im = [0.0_f64; 16];
    for idx in 0..16 {
        let angle = TAU * (idx as f64) / 16.0;
        orig_re[idx] = angle.cos() + 0.5 * (3.0 * angle).sin();
        orig_im[idx] = -0.25 * (2.0 * angle).cos();
    }
    let mut work_re = orig_re;
    let mut work_im = orig_im;
    fft_radix2_eq(&mut work_re, &mut work_im, false);
    fft_radix2_eq(&mut work_re, &mut work_im, true);
    for idx in 0..16 {
        assert!((work_re[idx] - orig_re[idx]).abs() < 1.0e-11);
        assert!((work_im[idx] - orig_im[idx]).abs() < 1.0e-11);
    }

    let mut poison_re = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, f64::MIN, -0.0, 1.0, -1.0];
    let mut poison_im = [f64::NEG_INFINITY, f64::NAN, f64::MAX, f64::INFINITY, 0.0, f64::MIN_POSITIVE, -f64::MIN_POSITIVE, 0.5];
    fft_radix2_eq(&mut poison_re, &mut poison_im, false);
    fft_radix2_eq(&mut poison_re, &mut poison_im, true);
}

#[test]
fn stress_wrap_phase_pi_finite_boundary_and_non_finite() {
    let finite_angles = [
        0.0_f64, -0.0, PI, -PI, TAU, -TAU, 3.0 * PI, -7.5 * PI, 1.0e12, -1.0e12, f64::MAX,
        f64::MIN, f64::MIN_POSITIVE, -f64::MIN_POSITIVE,
    ];
    for angle in finite_angles {
        let wrapped = wrap_phase_pi(angle);
        assert!(wrapped.is_finite());
        assert!((-PI..=PI).contains(&wrapped));
    }
    assert_eq!(wrap_phase_pi(0.0), 0.0);
    assert_eq!(wrap_phase_pi(PI), PI);
    assert_eq!(wrap_phase_pi(-PI), -PI);
    assert_eq!(wrap_phase_pi(f64::NAN), 0.0);
    assert_eq!(wrap_phase_pi(f64::INFINITY), 0.0);
    assert_eq!(wrap_phase_pi(f64::NEG_INFINITY), 0.0);
}

#[test]
fn stress_measure_active_k_loudness_lufs_edge_cases() {
    assert_eq!(measure_active_k_loudness_lufs(&[], 0, 44_100), -70.0);
    assert_eq!(measure_active_k_loudness_lufs(&[Vec::new()], 0, 48_000), -70.0);
    let mismatched = vec![vec![0.1_f64; 2_048], Vec::new()];
    assert_eq!(measure_active_k_loudness_lufs(&mismatched, 0, 48_000), -70.0);
    let short_mono = vec![vec![0.25_f64; 63]];
    assert_eq!(measure_active_k_loudness_lufs(&short_mono, 0, 44_100), -70.0);

    let frames = 8_192_usize;
    let sine: Vec<f64> = (0..frames)
        .map(|idx| 0.25 * (TAU * 1_000.0 * (idx as f64) / 48_000.0).sin())
        .collect();
    let stereo = vec![sine.clone(), sine];
    let finite_lufs = measure_active_k_loudness_lufs(&stereo, 0, 48_000);
    assert!(finite_lufs.is_finite() && finite_lufs > -70.0 && finite_lufs < 0.0);

    // Extreme onset offsets and clamped sample rates produce finite loudness values.
    assert_eq!(measure_active_k_loudness_lufs(&stereo, usize::MAX, 48_000), -70.0);
    assert!(measure_active_k_loudness_lufs(&stereo, 0, 0).is_finite());
    assert!(measure_active_k_loudness_lufs(&stereo, 0, u32::MAX).is_finite());

    let silent = vec![vec![0.0_f64; frames]];
    assert!(measure_active_k_loudness_lufs(&silent, 0, 44_100).is_finite());

    let poison_pattern = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, f64::MIN];
    let poison_channel: Vec<f64> = (0..4_096)
        .map(|idx| poison_pattern[idx % poison_pattern.len()])
        .collect();
    assert!(measure_active_k_loudness_lufs(&[poison_channel], 0, 44_100).is_finite());
}

#[test]
fn stress_wav_io_canvas_and_blend_edge_cases() {
    let empty_bytes = encode_stereo_24bit_tpdf_wav_bytes(&[], &[], 44_100);
    assert!(empty_bytes.is_empty() || empty_bytes.len() >= 44);
    let _ = encode_stereo_24bit_tpdf_wav_bytes(&[0.25; 64], &[0.5; 16], 0);
    let poison = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, f64::MIN, -2.0, 2.0, -0.0];
    let poison_bytes = encode_stereo_24bit_tpdf_wav_bytes(&poison, &poison, 384_000);
    assert!(poison_bytes.len() >= 44);

    // Invalid WAV paths and truncated headers return errors without panicking.
    let missing_path = build_temp_wav_path("missing");
    let _ = fs::remove_file(&missing_path);
    assert!(read_universal_wav(&missing_path, None).is_err());

    let bad_path = build_temp_wav_path("corrupt");
    if fs::write(&bad_path, b"RIFF\x04\x00\x00\x00WAVEfmt ").is_ok() {
        assert!(read_universal_wav(&bad_path, None).is_err());
        let _ = fs::remove_file(&bad_path);
    }
    let zero_path = build_temp_wav_path("zero");
    if fs::write(&zero_path, &empty_bytes).is_ok() {
        let _ = read_universal_wav(&zero_path, None);
        let _ = fs::remove_file(&zero_path);
    }

    let left: Vec<f64> = (0..1_024)
        .map(|idx| 0.3 * (TAU * 440.0 * (idx as f64) / 48_000.0).sin())
        .collect();
    let right: Vec<f64> = (0..1_024)
        .map(|idx| 0.3 * (TAU * 660.0 * (idx as f64) / 48_000.0).sin())
        .collect();
    let wav_bytes = encode_stereo_24bit_tpdf_wav_bytes(&left, &right, 48_000);
    let valid_path = build_temp_wav_path("valid");
    assert!(fs::write(&valid_path, &wav_bytes).is_ok());

    let decoded = read_universal_wav(&valid_path, None);
    let _ = read_universal_wav(&valid_path, Some(0));
    let trimmed = read_universal_wav(&valid_path, Some(64));
    let _ = read_universal_wav(&valid_path, Some(usize::MAX));
    let _ = fs::remove_file(&valid_path);

    assert!(decoded.is_ok());
    if let Ok(wav) = decoded {
        assert_eq!(wav.sample_rate, 48_000);
        assert_eq!(wav.ch_data.len(), 2);
        assert_eq!(wav.ch_data[0].len(), 1_024);
        let config = EqualDepthConfig {
            label: String::from("StressCanvas"),
            target_lufs: f64::NAN,
            peak_ceiling_dbfs: f64::INFINITY,
            target_clean_floor_dbfs: f64::NEG_INFINITY,
        };
        let canvas = rerecord_to_equal_depth_studio_canvas(&wav, config);
        assert_eq!(canvas.out_channels.len(), 2);
        assert!(canvas.out_channels[0].iter().all(|v| v.is_finite()));
        let blended = apply_dynamic_velocity_blend(&canvas.out_channels, f64::NAN, f64::INFINITY);
        assert_eq!(blended.len(), 2);
        assert!(blended[0].iter().all(|v| v.is_finite()));
    }
    if let Ok(short_wav) = trimmed {
        assert!(short_wav.ch_data.iter().all(|ch| ch.len() <= 64));
    }

    assert_eq!(detect_true_quantization_bits(&[], 16, 0.5), (0.0, 1.0));
    let (bits_inf, q_inf) = detect_true_quantization_bits(&poison, u16::MAX, f64::INFINITY);
    assert!(bits_inf.is_finite() && q_inf.is_finite());
    let (bits_fin, q_fin) = detect_true_quantization_bits(&poison, 24, 1.0);
    assert!(bits_fin.is_finite() && q_fin.is_finite());
    let blend_poison = apply_dynamic_velocity_blend(&[poison.to_vec()], -12.0, 0.5);
    assert!(blend_poison[0].iter().all(|v| v.is_finite()));
    assert!(apply_dynamic_velocity_blend(&[], f64::NEG_INFINITY, f64::NAN).is_empty());
}
