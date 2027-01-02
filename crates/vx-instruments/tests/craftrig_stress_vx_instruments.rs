// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Integration stress suite for public acoustic math functions in `vx_instruments`.
#![forbid(unsafe_code)]

use vx_instruments::acoustic_math::{
    distance_to_delay_ms, distance_to_delay_s, frequency_from_wavelength_hz, intensity_ratio_to_db,
    pressure_ratio_to_db, wavelength_m,
};

/// Build finite, zero, subnormal, boundary, and non-finite scalar samples for stress sweeps.
fn stress_values() -> [f64; 19] {
    [
        0.0,
        -0.0,
        f64::MIN_POSITIVE * 0.5,
        f64::MIN_POSITIVE,
        1.0e-15,
        1.0e-12,
        1.0 - f64::EPSILON,
        1.0,
        1.0 + f64::EPSILON,
        0.343,
        343.0,
        1.0e9,
        f64::MAX,
        -1.0e-12,
        -1.0,
        f64::MIN,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ]
}

/// Assert an optional scalar result holds a finite value within a tolerance of an expected value.
fn assert_some_near(actual: Option<f64>, expected: f64, tolerance: f64) {
    let is_near = match actual {
        Some(value) => value.is_finite() && (value - expected).abs() <= tolerance,
        None => false,
    };
    assert!(
        is_near,
        "expected Some({expected}) within {tolerance}, received {actual:?}"
    );
}

#[test]
fn distance_delay_functions_handle_finite_zero_boundary_and_non_finite_inputs() {
    // Finite propagation baselines for seconds and milliseconds.
    assert!((distance_to_delay_s(343.0, 343.0) - 1.0).abs() < 1.0e-12);
    assert!((distance_to_delay_ms(343.0, 343.0) - 1000.0).abs() < 1.0e-9);
    assert!((distance_to_delay_s(0.343, 343.0) - 0.001).abs() < 1.0e-12);
    assert!((distance_to_delay_ms(0.343, 343.0) - 1.0).abs() < 1.0e-9);

    // Zero-length distances, negative distances, and sub-threshold speeds clamp to zero.
    for distance in [0.0, -0.0, -10.0, f64::MIN] {
        assert_eq!(distance_to_delay_s(distance, 343.0), 0.0);
        assert_eq!(distance_to_delay_ms(distance, 343.0), 0.0);
    }
    for speed in [1.0, 1.0 - f64::EPSILON, 0.0, -0.0, -343.0, f64::MIN] {
        assert_eq!(distance_to_delay_s(10.0, speed), 0.0);
        assert_eq!(distance_to_delay_ms(10.0, speed), 0.0);
    }

    // Just-above-boundary speed and saturating extreme distances remain finite and bounded.
    let near_s = distance_to_delay_s(1.0, 1.0 + f64::EPSILON);
    let near_ms = distance_to_delay_ms(1.0, 1.0 + f64::EPSILON);
    assert!(near_s.is_finite() && near_s > 0.0 && near_s <= 1.0);
    assert!(near_ms.is_finite() && near_ms > 0.0 && near_ms <= 1000.0);
    assert_eq!(distance_to_delay_s(f64::MAX, 2.0), 1.0e9);
    assert_eq!(distance_to_delay_ms(f64::MAX, 2.0), 1.0e12);

    // Non-finite inputs return zero without panicking.
    for non_finite in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(distance_to_delay_s(non_finite, 343.0), 0.0);
        assert_eq!(distance_to_delay_s(10.0, non_finite), 0.0);
        assert_eq!(distance_to_delay_ms(non_finite, 343.0), 0.0);
        assert_eq!(distance_to_delay_ms(10.0, non_finite), 0.0);
    }

    // Exhaustive Cartesian sweep verifies bounded finite outputs across scalar edge cases.
    let values = stress_values();
    for distance in values {
        for speed in values {
            let delay_s = distance_to_delay_s(distance, speed);
            let delay_ms = distance_to_delay_ms(distance, speed);
            assert!(delay_s.is_finite() && (0.0..=1.0e9).contains(&delay_s));
            assert!(delay_ms.is_finite() && (0.0..=1.0e12).contains(&delay_ms));
        }
    }
}

#[test]
fn wavelength_and_frequency_handle_finite_zero_boundary_and_non_finite_inputs() {
    // Finite wavelength and frequency round-trip identities.
    assert_some_near(wavelength_m(1000.0, 343.0), 0.343, 1.0e-12);
    assert_some_near(frequency_from_wavelength_hz(0.343, 343.0), 1000.0, 1.0e-9);
    let speed_above_one = 1.0 + f64::EPSILON;
    assert_some_near(wavelength_m(1.0, speed_above_one), speed_above_one, 1.0e-12);
    assert_some_near(
        frequency_from_wavelength_hz(1.0, speed_above_one),
        speed_above_one,
        1.0e-12,
    );

    // Zero-length, negative, sub-threshold speed, overflow, and non-finite inputs yield None.
    let invalid_primary = [0.0, -0.0, -1.0, f64::MIN, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    for value in invalid_primary {
        assert_eq!(wavelength_m(value, 343.0), None);
        assert_eq!(frequency_from_wavelength_hz(value, 343.0), None);
    }
    let invalid_speed = [1.0, 1.0 - f64::EPSILON, 0.0, -343.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    for speed in invalid_speed {
        assert_eq!(wavelength_m(440.0, speed), None);
        assert_eq!(frequency_from_wavelength_hz(0.5, speed), None);
    }
    assert_eq!(wavelength_m(f64::MIN_POSITIVE, f64::MAX), None);
    assert_eq!(frequency_from_wavelength_hz(f64::MIN_POSITIVE, f64::MAX), None);
    assert!(matches!(wavelength_m(f64::MAX, 2.0), Some(wl) if wl.is_finite() && wl >= 0.0));
    assert!(matches!(
        frequency_from_wavelength_hz(f64::MAX, 2.0),
        Some(hz) if hz.is_finite() && hz >= 0.0
    ));

    // Exhaustive Cartesian sweep verifies returned acoustic values stay finite and non-negative.
    let values = stress_values();
    for primary in values {
        for speed in values {
            if let Some(wl) = wavelength_m(primary, speed) {
                assert!(wl.is_finite() && wl >= 0.0);
                assert!(primary.is_finite() && primary > 0.0 && speed.is_finite() && speed > 1.0);
            }
            if let Some(hz) = frequency_from_wavelength_hz(primary, speed) {
                assert!(hz.is_finite() && hz >= 0.0);
                assert!(primary.is_finite() && primary > 0.0 && speed.is_finite() && speed > 1.0);
            }
        }
    }
}

#[test]
fn pressure_and_intensity_db_handle_finite_zero_boundary_and_non_finite_inputs() {
    // Finite decibel baselines for pressure ratios and intensity ratios.
    assert_some_near(pressure_ratio_to_db(1.0), 0.0, 1.0e-12);
    assert_some_near(pressure_ratio_to_db(-1.0), 0.0, 1.0e-12);
    assert_some_near(pressure_ratio_to_db(10.0), 20.0, 1.0e-12);
    assert_some_near(pressure_ratio_to_db(-10.0), 20.0, 1.0e-12);
    assert_some_near(pressure_ratio_to_db(1.0e-11), -220.0, 1.0e-9);
    assert_some_near(pressure_ratio_to_db(-1.0e-11), -220.0, 1.0e-9);
    assert_some_near(intensity_ratio_to_db(1.0), 0.0, 1.0e-12);
    assert_some_near(intensity_ratio_to_db(10.0), 10.0, 1.0e-12);
    assert_some_near(intensity_ratio_to_db(100.0), 20.0, 1.0e-12);
    assert_some_near(intensity_ratio_to_db(1.0e-14), -140.0, 1.0e-9);

    // Zero, threshold-floor, negative intensity, and non-finite inputs yield None.
    let invalid_pressure = [
        0.0, -0.0, 1.0e-12, -1.0e-12, 1.0e-13, f64::MIN_POSITIVE, f64::NAN, f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    for ratio in invalid_pressure {
        assert_eq!(pressure_ratio_to_db(ratio), None);
    }
    let invalid_intensity = [
        0.0, -0.0, 1.0e-15, 1.0e-16, -1.0, f64::MIN, f64::MIN_POSITIVE, f64::NAN, f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    for ratio in invalid_intensity {
        assert_eq!(intensity_ratio_to_db(ratio), None);
    }

    // Extreme finite ratios stay finite, and scalar sweeps remain panic-free.
    assert!(matches!(pressure_ratio_to_db(f64::MAX), Some(db) if db.is_finite()));
    assert!(matches!(pressure_ratio_to_db(f64::MIN), Some(db) if db.is_finite()));
    assert!(matches!(intensity_ratio_to_db(f64::MAX), Some(db) if db.is_finite()));
    for ratio in stress_values() {
        if let Some(db) = pressure_ratio_to_db(ratio) {
            assert!(db.is_finite() && ratio.is_finite() && ratio.abs() > 1.0e-12);
        }
        if let Some(db) = intensity_ratio_to_db(ratio) {
            assert!(db.is_finite() && ratio.is_finite() && ratio > 1.0e-15);
        }
    }
}
