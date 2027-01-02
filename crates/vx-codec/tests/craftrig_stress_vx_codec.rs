#![forbid(unsafe_code)]
//! Integration stress suite exercising vx_codec BiquadTransfer, fft_radix2, and crc32_ieee.

use vx_codec::{crc32_ieee, fft_radix2, BiquadTransfer};

/// Verifies finite coefficients for BiquadTransfer.
fn assert_biquad_finite(filter: BiquadTransfer) {
    assert!(filter.b0.is_finite() && filter.b1.is_finite() && filter.b2.is_finite());
    assert!(filter.a1.is_finite() && filter.a2.is_finite());
}

/// Verifies finite magnitude, phase, and group delay bounds for BiquadTransfer.
fn assert_transfer_valid(mag: f64, phase_rad: f64, group_delay_sec: f64) {
    assert!(mag.is_finite() && mag >= 0.0);
    assert!(phase_rad.is_finite() && group_delay_sec.is_finite());
    assert!((0.0..=0.050).contains(&group_delay_sec));
}

/// Exercises peaking_eq, low_shelf, and high_shelf with finite, boundary, NaN, and Infinity inputs.
#[test]
fn biquad_constructors_survive_finite_boundary_nan_and_infinity() {
    let flat_filters = [
        BiquadTransfer::peaking_eq(48_000.0, 1_000.0, 1.0, 0.0),
        BiquadTransfer::low_shelf(48_000.0, 200.0, 0.0),
        BiquadTransfer::high_shelf(48_000.0, 8_000.0, 0.0),
    ];
    for filter in flat_filters {
        assert_biquad_finite(filter);
        let (mag, phase_rad, group_delay_sec) = filter.mag_phase_delay_at(1_000.0, 48_000.0);
        assert_transfer_valid(mag, phase_rad, group_delay_sec);
        assert!((mag - 1.0).abs() < 1.0e-9 && phase_rad.abs() < 1.0e-9);
    }

    let peak_boost = BiquadTransfer::peaking_eq(48_000.0, 1_000.0, 1.0, 6.0);
    let (boost_mag, boost_phase, boost_gd) = peak_boost.mag_phase_delay_at(1_000.0, 48_000.0);
    assert_transfer_valid(boost_mag, boost_phase, boost_gd);
    assert!((boost_mag - 10.0_f64.powf(6.0 / 20.0)).abs() < 1.0e-6);

    let rates = [
        0.0,
        -48_000.0,
        8_000.0,
        384_000.0,
        1.0e9,
        f64::MIN_POSITIVE,
        f64::MAX,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    let freqs = [0.0, -100.0, 10.0, 24_000.0, 1.0e9, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    let qs = [0.0, -2.0, 0.25, 100.0, f64::MAX, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    let gains = [-200.0, -96.0, 0.0, 96.0, 200.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

    for &sr in &rates {
        for &hz in &freqs {
            for &gain in &gains {
                let ls = BiquadTransfer::low_shelf(sr, hz, gain);
                let hs = BiquadTransfer::high_shelf(sr, hz, gain);
                assert_biquad_finite(ls);
                assert_biquad_finite(hs);
                let (lm, lp, lg) = ls.mag_phase_delay_at(hz, sr);
                let (hm, hp, hg) = hs.mag_phase_delay_at(hz, sr);
                assert_transfer_valid(lm, lp, lg);
                assert_transfer_valid(hm, hp, hg);
            }
        }
        for &q in &qs {
            for &(hz, gain) in &[
                (0.0, -200.0),
                (1_000.0, 12.0),
                (f64::NAN, f64::INFINITY),
                (f64::INFINITY, f64::NEG_INFINITY),
            ] {
                let pk = BiquadTransfer::peaking_eq(sr, hz, q, gain);
                assert_biquad_finite(pk);
                let (pm, pp, pg) = pk.mag_phase_delay_at(hz, sr);
                assert_transfer_valid(pm, pp, pg);
            }
        }
    }
}

/// Exercises mag_phase_delay_at with degenerate, overflow, NaN, and Infinity coefficients.
#[test]
fn biquad_mag_phase_delay_handles_corrupt_coefficients_and_extremes() {
    let cases = [
        BiquadTransfer { b0: 0.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 },
        BiquadTransfer { b0: 1.0, b1: 0.0, b2: 0.0, a1: -2.0, a2: 1.0 },
        BiquadTransfer { b0: f64::NAN, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 },
        BiquadTransfer { b0: 1.0, b1: f64::INFINITY, b2: 0.0, a1: 0.0, a2: 0.0 },
        BiquadTransfer { b0: 1.0, b1: 0.0, b2: f64::NEG_INFINITY, a1: 0.0, a2: 0.0 },
        BiquadTransfer { b0: 1.0, b1: 0.0, b2: 0.0, a1: f64::NAN, a2: f64::INFINITY },
        BiquadTransfer { b0: f64::MAX, b1: f64::MIN, b2: f64::MAX, a1: f64::MAX, a2: f64::MIN },
    ];
    let probe_freqs = [0.0, -50.0, 1.0, 24_000.0, f64::MAX, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    let probe_rates = [0.0, -1.0, 8_000.0, 384_000.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

    for filter in cases {
        for &freq_hz in &probe_freqs {
            for &sample_rate in &probe_rates {
                let (mag, phase_rad, group_delay_sec) = filter.mag_phase_delay_at(freq_hz, sample_rate);
                assert_transfer_valid(mag, phase_rad, group_delay_sec);
            }
        }
    }
}

/// Exercises fft_radix2 with zero-length, single-sample, finite, NaN, and Infinity buffers.
#[test]
fn fft_radix2_handles_zero_length_boundary_finite_nan_and_infinity() {
    let mut empty_re: [f64; 0] = [];
    let mut empty_im: [f64; 0] = [];
    fft_radix2(&mut empty_re, &mut empty_im, false);
    fft_radix2(&mut empty_re, &mut empty_im, true);

    let mut single_re = [42.0_f64];
    let mut single_im = [-7.0_f64];
    fft_radix2(&mut single_re, &mut single_im, false);
    fft_radix2(&mut single_re, &mut single_im, true);
    assert!(single_re[0].is_finite() && single_im[0].is_finite());

    for len in [2_usize, 4, 8, 16] {
        let mut zero_re = vec![0.0_f64; len];
        let mut zero_im = vec![0.0_f64; len];
        fft_radix2(&mut zero_re, &mut zero_im, false);
        fft_radix2(&mut zero_re, &mut zero_im, true);
        assert!(zero_re.iter().all(|&val| val == 0.0) && zero_im.iter().all(|&val| val == 0.0));

        let mut imp_re = vec![0.0_f64; len];
        let mut imp_im = vec![0.0_f64; len];
        imp_re[0] = 1.0;
        fft_radix2(&mut imp_re, &mut imp_im, false);
        assert!(imp_re.iter().all(|val| val.is_finite()) && imp_im.iter().all(|val| val.is_finite()));
        let base_mag = imp_re[0].hypot(imp_im[0]);
        for idx in 1..len {
            assert!((imp_re[idx].hypot(imp_im[idx]) - base_mag).abs() < 1.0e-12);
        }
        fft_radix2(&mut imp_re, &mut imp_im, true);
        assert!(imp_re[0].is_finite() && imp_re[0] > 0.0);
        for idx in 1..len {
            assert!(imp_re[idx].abs() < 1.0e-12 && imp_im[idx].abs() < 1.0e-12);
        }
    }

    let mut nonfinite_re = [f64::NAN, 1.0, f64::INFINITY, f64::NEG_INFINITY];
    let mut nonfinite_im = [f64::NEG_INFINITY, f64::NAN, -0.0, f64::INFINITY];
    fft_radix2(&mut nonfinite_re, &mut nonfinite_im, false);
    fft_radix2(&mut nonfinite_re, &mut nonfinite_im, true);
    assert_eq!(nonfinite_re.len(), 4);
    assert_eq!(nonfinite_im.len(), 4);

    let mut extreme_re = [f64::MAX, f64::MIN, f64::MIN_POSITIVE, -f64::MIN_POSITIVE];
    let mut extreme_im = [f64::MIN, f64::MAX, 0.0, -0.0];
    fft_radix2(&mut extreme_re, &mut extreme_im, false);
    fft_radix2(&mut extreme_re, &mut extreme_im, true);
    assert_eq!(extreme_re.len(), 4);
    assert_eq!(extreme_im.len(), 4);
}

/// Exercises crc32_ieee with zero-length, single-byte, IEEE 802.3, and multi-kilobyte payloads.
#[test]
fn crc32_ieee_handles_zero_length_boundary_and_standard_vectors() {
    assert_eq!(crc32_ieee(&[]), 0x0000_0000);
    assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
    assert_eq!(crc32_ieee(&[0x00]), 0xD202_EF8D);
    assert_eq!(crc32_ieee(&[0xFF]), 0xFF00_0000);

    let alphabet: Vec<u8> = (0_u8..=255_u8).collect();
    let alphabet_crc = crc32_ieee(&alphabet);
    assert_eq!(alphabet_crc, crc32_ieee(&alphabet));

    let mut payload = vec![0xA5_u8; 4_096];
    let original_crc = crc32_ieee(&payload);
    assert_eq!(original_crc, crc32_ieee(&payload));
    payload[2_048] ^= 0x01;
    assert_ne!(original_crc, crc32_ieee(&payload));
}
