// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Bundled integration test suite for `vc-core`.

#![forbid(unsafe_code)]

use std::f64::consts::TAU;
use vc_core::{attack_guard, continuation, digest, dsp};

#[test]
fn sha256_million_byte_vector() {
    assert_eq!(
        digest::sha256(&vec![b'a'; 1_000_000]),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

#[test]
fn bandpass_passes_in_band_and_attenuates_out_of_band() {
    let rate = 48_000_u32;
    let n = 4_800_usize;
    let in_band: Vec<f64> = (0..n)
        .map(|i| (TAU * 1_000.0 * i as f64 / f64::from(rate)).sin())
        .collect();
    let out_band: Vec<f64> = (0..n)
        .map(|i| (TAU * 8_000.0 * i as f64 / f64::from(rate)).sin())
        .collect();
    let y_in = dsp::bandpass(&in_band, rate, 700.0, 1_400.0, 2);
    let y_out = dsp::bandpass(&out_band, rate, 700.0, 1_400.0, 2);
    assert!(dsp::rms(&y_in[1_200..]) > 0.60);
    assert!(dsp::rms(&y_out[1_200..]) < 0.05);
}

#[test]
fn quiet_entry_and_prefix_modal_continuation_contracts() {
    let mut reference = vec![0.0_f32; 12_000];
    reference[4800..5184].fill(0.04);
    reference[5184..9000].fill(0.3);
    let evidence = attack_guard::measure_quiet_attacks(&reference, 48_000).unwrap();
    assert_eq!(evidence.len(), 1);
    let mut render = reference;
    render[4800..5184].fill(0.015);
    let gain = attack_guard::quiet_entry_gain(&render, &evidence).unwrap();
    assert!(gain[5100] > 2.0);
    assert!(gain[6000..].iter().all(|&g| g == 1.0));

    let rate = 44_100_u32;
    let x: Vec<f32> = (0..rate)
        .map(|i| {
            let t = f64::from(i) / f64::from(rate);
            let env = if t >= 0.5 {
                (-(t - 0.5) / 0.045).exp()
            } else {
                1.0
            };
            (env * (0.12 * (TAU * 560.0 * t).sin() + 0.07 * (TAU * 1110.0 * t + 0.2).cos())) as f32
        })
        .collect();
    assert!(
        continuation::extract(&x[..(0.4 * f64::from(rate)) as usize], rate)
            .unwrap()
            .is_empty()
    );
    let modes = continuation::extract(&x[..(0.58 * f64::from(rate)) as usize], rate).unwrap();
    assert_eq!(modes.len(), 2);
    assert!(modes.iter().all(|m| (m.decay_time_s - 0.045).abs() < 0.006));
    let a = continuation::generate(&modes, rate, 0.12, 714, true).unwrap();
    let b = continuation::generate(&modes, rate, 0.12, 911, true).unwrap();
    assert_ne!(a, b);
    assert_eq!(
        a,
        continuation::generate(&modes, rate, 0.12, 714, true).unwrap()
    );
    assert!(a.iter().all(|v| v.is_finite()));
}
