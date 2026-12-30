// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! CraftRig v1.3.0 Station-3 Outer-Wall Stress Cartridge for `vectracraft-causal-lab`.
//!
//! Exercises the public auditor, disentanglement, and multirate coupled-modal surfaces against
//! `NaN`, `Inf`, `-Inf`, subnormals, empty slices, single-sample buffers, and `8_000 Hz` through
//! `384_000 Hz` sample-rate boundaries without modifying any production `src/*.rs` module.

#![forbid(unsafe_code)]

use std::f64::consts::PI;

use vectracraft_causal_lab::auditor::{
    classify_auditor_features, extract_auditor_features, median_inplace, AuditorVerdict,
};
use vectracraft_causal_lab::disentangle::{
    fused_precision_weights, huber_loss, joint_disentangle_fixed_pickup, log_pickup_comb_db,
    log_pluck_comb_db, snr_weight,
};
use vectracraft_causal_lab::{
    dispersion_string, glass_modal_ratio, CoupledModalResonator, FormantBiquad, FourOntologySynth,
    ModalBodyConfig,
};

const ADVERSARIAL_SCALARS: [f64; 14] = [
    f64::NAN,
    f64::INFINITY,
    f64::NEG_INFINITY,
    0.0,
    -0.0,
    1.0e-315,
    -1.0e-315,
    f64::MIN_POSITIVE * 0.25,
    -f64::MIN_POSITIVE * 0.25,
    1.0e-18,
    -1.0e-18,
    0.5,
    -1.0e6,
    1.0e6,
];

const SAMPLE_RATES_HZ: [f64; 9] = [
    8_000.0, 11_025.0, 22_050.0, 44_100.0, 48_000.0, 88_200.0, 96_000.0, 192_000.0, 384_000.0,
];

#[test]
fn median_inplace_handles_empty_single_subnormal_and_non_finite_buffers() {
    let mut empty: [f64; 0] = [];
    assert_eq!(median_inplace(&mut empty), 0.0);

    for &scalar in &ADVERSARIAL_SCALARS {
        let mut single = [scalar];
        let med = median_inplace(&mut single);
        assert!(
            med.is_finite(),
            "single-sample median non-finite for {scalar:?}"
        );
        if scalar.is_finite() {
            assert_eq!(med, scalar);
        } else {
            assert_eq!(med, 0.0);
        }
    }

    let mut all_non_finite = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::NAN];
    assert_eq!(median_inplace(&mut all_non_finite), 0.0);

    let mut mixed = [
        f64::NAN,
        1.0e-312,
        f64::INFINITY,
        -1.0e-312,
        f64::NEG_INFINITY,
        2.5,
        -2.5,
    ];
    let med_mixed = median_inplace(&mut mixed);
    assert!(med_mixed.is_finite());
    assert!((med_mixed - 0.0).abs() <= 1.0e-300);

    let mut odd_subnormals = [1.0e-315, -3.0e-315, 2.0e-315];
    let med_sub = median_inplace(&mut odd_subnormals);
    assert!(med_sub.is_finite());
    assert_eq!(med_sub, 1.0e-315);
}

#[test]
fn huber_loss_stays_non_negative_and_finite_on_adversarial_inputs() {
    for &residual in &ADVERSARIAL_SCALARS {
        for &delta in &ADVERSARIAL_SCALARS {
            let loss = huber_loss(residual, delta);
            assert!(
                loss.is_finite() && loss >= 0.0,
                "huber_loss({residual:?}, {delta:?}) returned {loss:?}"
            );
            if !residual.is_finite() || !delta.is_finite() {
                assert_eq!(loss, 0.0);
            }
        }
    }

    // Symmetry check around zero for finite residuals and positive deltas.
    for &(r, d) in &[(0.25, 1.0), (5.0, 1.0), (1.0e-310, 1.0e-6), (120.0, 0.0)] {
        let pos = huber_loss(r, d);
        let neg = huber_loss(-r, d);
        assert!(pos.is_finite() && neg.is_finite());
        assert!((pos - neg).abs() <= 1.0e-12);
    }
}

#[test]
fn snr_weight_stays_bounded_in_unit_interval_across_extremes() {
    for &snr_db in &ADVERSARIAL_SCALARS {
        for &tau_db in &ADVERSARIAL_SCALARS {
            for &s0 in &[
                f64::NAN,
                f64::INFINITY,
                f64::NEG_INFINITY,
                -5.0,
                0.0,
                1.0e-315,
                3.0,
            ] {
                let w = snr_weight(snr_db, tau_db, s0);
                assert!(
                    w.is_finite() && (0.0..=1.0).contains(&w),
                    "snr_weight({snr_db:?}, {tau_db:?}, {s0:?}) returned {w:?}"
                );
                if !snr_db.is_finite() || !tau_db.is_finite() || !s0.is_finite() {
                    assert_eq!(w, 0.0);
                }
            }
        }
    }

    // Monotonicity at finite thresholds.
    let low = snr_weight(-20.0, 10.0, 4.0);
    let mid = snr_weight(10.0, 10.0, 4.0);
    let high = snr_weight(40.0, 10.0, 4.0);
    assert!(low < mid && mid < high);
    assert!((mid - 0.5).abs() <= 1.0e-12);
}

#[test]
fn fused_precision_weights_preserve_simplex_conservation() {
    for &snr_lin in &ADVERSARIAL_SCALARS {
        for &sigma_sq in &ADVERSARIAL_SCALARS {
            for &kappa_c in &[
                f64::NAN,
                f64::INFINITY,
                f64::NEG_INFINITY,
                -1.0,
                0.0,
                1.0e-315,
                2.5,
            ] {
                let (w_static, w_move) = fused_precision_weights(snr_lin, sigma_sq, kappa_c);
                assert!(
                    w_static.is_finite() && w_move.is_finite(),
                    "non-finite weights for ({snr_lin:?}, {sigma_sq:?}, {kappa_c:?})"
                );
                assert!((0.0..=1.0).contains(&w_static));
                assert!((0.0..=1.0).contains(&w_move));
                assert!(
                    ((w_static + w_move) - 1.0).abs() <= 1.0e-12,
                    "weights failed simplex sum: {w_static} + {w_move}"
                );
            }
        }
    }
}

#[test]
fn log_pluck_and_pickup_combs_stay_finite_across_modes_and_extremes() {
    let modes = [0usize, 1, 2, 5, 16, 64, 512, 4_096];
    for &mode_index in &modes {
        for &pos in &ADVERSARIAL_SCALARS {
            for &width in &[
                f64::NAN,
                f64::INFINITY,
                f64::NEG_INFINITY,
                -0.5,
                0.0,
                1.0e-315,
                0.1,
                2.0,
            ] {
                for &floor in &[
                    f64::NAN,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    -1.0,
                    0.0,
                    1.0e-315,
                    1.0e-4,
                    5.0,
                ] {
                    let pluck_db = log_pluck_comb_db(mode_index, pos, width, floor);
                    let pickup_db = log_pickup_comb_db(mode_index, pos, width, floor);
                    assert!(
                        pluck_db.is_finite(),
                        "log_pluck_comb_db non-finite for m={mode_index} pos={pos:?} w={width:?} floor={floor:?}"
                    );
                    assert!(
                        pickup_db.is_finite(),
                        "log_pickup_comb_db non-finite for m={mode_index} pos={pos:?} w={width:?} floor={floor:?}"
                    );
                    if mode_index == 0 {
                        assert_eq!(pluck_db, -120.0);
                        assert_eq!(pickup_db, -120.0);
                    } else {
                        assert!(pluck_db >= -120.0001);
                        assert!(pickup_db >= -120.0001);
                    }
                }
            }
        }
    }
}

#[test]
fn extract_and_classify_auditor_features_guard_empty_single_and_corrupted_matrices() {
    let empty: [f64; 0] = [];
    let f_empty = extract_auditor_features(&empty, 0, 0, -40.0, 5.0);
    assert!(!f_empty.floor_gate_open);
    assert_eq!(
        classify_auditor_features(f_empty, 0.01, 5.0, 0.90),
        AuditorVerdict::CleanOrFading
    );

    let single = [-12.0_f64];
    let f_single = extract_auditor_features(&single, 1, 1, -40.0, 5.0);
    assert!(!f_single.floor_gate_open);

    // Overflowing dimensions return the safe default without panicking.
    let f_overflow = extract_auditor_features(&single, usize::MAX, 2, -40.0, 5.0);
    assert!(!f_overflow.floor_gate_open);

    // Corrupted matrix with NaN, Inf, -Inf, and subnormals stays finite.
    let mut corrupted = vec![-18.0_f64; 4 * 24];
    corrupted[0] = f64::NAN;
    corrupted[7] = f64::INFINITY;
    corrupted[24 + 5] = f64::NEG_INFINITY;
    corrupted[48 + 11] = 1.0e-314;
    corrupted[72 + 19] = -1.0e-314;
    let f_corrupt = extract_auditor_features(&corrupted, 4, 24, -40.0, 5.0);
    assert!(f_corrupt.max_edge_z.is_finite());
    assert!(f_corrupt.sync_edge_rate.is_finite());
    assert!(f_corrupt.rank2_smooth_r2.is_finite());
    assert!(f_corrupt.passive_slope_violation_db_s.is_finite());
    assert!(f_corrupt.max_single_neg_dip_z.is_finite());
    assert!(f_corrupt.max_single_mode_edge_rate.is_finite());
    let _verdict = classify_auditor_features(f_corrupt, 0.01, 5.0, 0.90);
}

#[test]
fn joint_disentangle_fixed_pickup_handles_empty_and_non_finite_grids() {
    let empty: [f64; 0] = [];
    assert!(
        joint_disentangle_fixed_pickup(&empty, &empty, 0, 0, 0.02, 0.04, &empty, &empty, 1.0)
            .is_none()
    );

    let obs = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -12.0];
    let weights = [1.0, 1.0, 1.0, 0.0];
    let grid = [0.15, 0.25, 0.35];
    assert!(
        joint_disentangle_fixed_pickup(&obs, &weights, 1, 4, 0.02, 0.04, &grid, &grid, 1.0)
            .is_none()
    );

    let single_obs = [-10.0_f64];
    let single_w = [1.0_f64];
    let single_grid = [0.22_f64];
    let est = joint_disentangle_fixed_pickup(
        &single_obs,
        &single_w,
        1,
        1,
        0.01,
        0.02,
        &single_grid,
        &single_grid,
        1.5,
    );
    assert!(est.is_some());
    if let Some(result) = est {
        assert!(result.x_u_hat.is_finite());
        assert!(result.total_loss.is_finite());
        assert_eq!(result.x_p_hats.len(), 1);
    }
}

#[test]
fn multirate_8khz_to_384khz_resonator_biquad_and_synth_stay_passive_and_finite() {
    for &sr in &SAMPLE_RATES_HZ {
        let mut biquad = match FormantBiquad::new(sr, 520.0, 5.5) {
            Ok(filter) => filter,
            Err(err) => panic!("FormantBiquad failed at {sr} Hz: {err}"),
        };
        for &sample in &ADVERSARIAL_SCALARS {
            let out = biquad.process_sample(sample);
            assert!(out.is_finite(), "FormantBiquad non-finite at {sr} Hz");
        }
        biquad.set_params(f64::NAN, f64::INFINITY);
        assert!(biquad.process_sample(0.25).is_finite());

        let body_a = ModalBodyConfig {
            mass: vec![1.0; 3],
            omega: (1..=3)
                .map(|m| 2.0 * PI * 110.0 * m as f64 * dispersion_string(m, 3.0e-5))
                .collect(),
            alpha: vec![0.4, 0.8, 1.3],
            psi_couple: vec![0.25, 0.4, 0.3],
            psi_pickup: vec![0.35, 0.5, 0.25],
        };
        let body_b = ModalBodyConfig {
            mass: vec![1.2; 2],
            omega: (1..=2)
                .map(|k| 2.0 * PI * 220.0 * glass_modal_ratio(k))
                .collect(),
            alpha: vec![0.25, 0.45],
            psi_couple: vec![0.3, 0.2],
            psi_pickup: vec![0.4, 0.25],
        };
        let mut res = match CoupledModalResonator::new(sr, &body_a, &body_b, 6_000.0, 1.5) {
            Ok(r) => r,
            Err(err) => panic!("CoupledModalResonator failed at {sr} Hz: {err}"),
        };
        // Excite with mixed finite, subnormal, and non-finite entries.
        res.excite_body_a_displacement(&[0.01, f64::NAN, 1.0e-314]);
        let mut prev_energy = res.total_energy();
        assert!(prev_energy.is_finite() && prev_energy >= 0.0);

        // Single-sample and short-buffer free decay check under empty external force slice.
        let empty_force: [f64; 0] = [];
        for _ in 0..64 {
            let y = res.step_sample(&empty_force, 0.9, 0.4);
            assert!(y.is_finite(), "resonator sample non-finite at {sr} Hz");
            let now_energy = res.total_energy();
            assert!(
                now_energy.is_finite() && now_energy <= prev_energy * (1.0 + 1.0e-11),
                "resonator energy grew at {sr} Hz: {now_energy} > {prev_energy}"
            );
            prev_energy = now_energy;
        }
        // Adversarial force vector must never poison internal state.
        let bad_force = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
        let y_bad = res.step_sample(&bad_force, f64::NAN, f64::INFINITY);
        assert!(y_bad.is_finite() && y_bad == 0.0);

        let mut synth = match FourOntologySynth::new(sr, 130.81, 4_000.0, 2.0) {
            Ok(s) => s,
            Err(err) => panic!("FourOntologySynth failed at {sr} Hz: {err}"),
        };
        synth.strike_hammer(1.4);
        for _ in 0..32 {
            let (dry, wet) = synth.step_sample(0.8, 0.5, 0.4);
            assert!(dry.is_finite() && wet.is_finite());
        }
        assert!(synth.total_mechanical_energy().is_finite());
    }
}
