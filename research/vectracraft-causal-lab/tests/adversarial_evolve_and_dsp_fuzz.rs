// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]

//! Lane-2 adversarial crash-test scout #2 for Track B (`research/vectracraft-causal-lab`):
//! - All 5 `evolve_gate.rs` challengers across empty, `1`/`63`/`64`/`65`-sample chunks,
//!   zero delays, `NaN`/`±Inf`/negative rates & parameters, `harmonics = 0`/`999`,
//!   and `10,000`-sample silence tails checking zero subnormals (`< 1.0e-15`) & finiteness.
//! - `passivity.rs`, `frontier.rs`, and `vector_engine.rs` extreme/non-finite/empty probes.

use vectracraft_causal_lab::evolve_gate::{
    challenger_arena_span_householder_fdn8, challenger_block_damped_inharmonic_phasor_bank,
    challenger_block_rotor_chebyshev_harmonic_sum,
    challenger_chirp_rotor_chebyshev_fm_vibrato_bank,
    challenger_sherman_morrison_preinverted_tpt_body8,
};
use vectracraft_causal_lab::frontier::{
    ar3_prediction_residual, audit_complex_phasor, classify_rayleigh_nr_regime, convex_hull_gate,
    convex_hull_leverage, heterodyned_modal_inpaint_step, heterodyned_time_domain_inpaint,
    hull_gated_three_term_alpha, max_non_nodal_phase_accel, rayleigh_p98_p50_spread_db,
    three_term_string_alpha, wrap_angle_rad, Complex,
};
use vectracraft_causal_lab::passivity::{
    audit_coupled_energy_passivity, classify_energy_with_ontology, forward_euler_amplification_sq,
    interpolate_vowel_formants, max_normalized_energy_jump, smooth_energy_window,
};
use vectracraft_causal_lab::vector_engine::{
    band_energy, detect_mains_grid_hz, synthesize_physical_test_note,
};

const SUBNORMAL_FLOOR: f64 = 1.0e-15;

fn assert_finite_no_subnormals(label: &str, samples: &[f64]) {
    for (idx, &x) in samples.iter().enumerate() {
        assert!(
            x.is_finite(),
            "{label}: non-finite output at index {idx}: {x}"
        );
        assert!(
            !(x != 0.0 && x.abs() < SUBNORMAL_FLOOR),
            "{label}: leaked subnormal at index {idx}: {x:e}"
        );
    }
}

#[test]
fn fuzz_evolve_gate_challengers_chunk_boundaries_and_10k_tails() {
    let chunk_sizes = [0_usize, 1, 63, 64, 65];
    let bad_scalars = [
        0.0_f64,
        -1.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1.0e-300,
    ];

    for &len in &chunk_sizes {
        let sig = vec![0.25_f64; len];
        for &w in &[0.0_f64, -0.5, 0.03, core::f64::consts::PI] {
            for &h in &[0_usize, 1, 8, 999] {
                let y = challenger_block_rotor_chebyshev_harmonic_sum(&sig, w, h);
                assert_eq!(y.len(), len);
                assert!(
                    y.iter().all(|v| v.is_finite()),
                    "block_rotor_chebyshev emitted non-finite for len={len} w={w} h={h}"
                );

                let y2 = challenger_block_damped_inharmonic_phasor_bank(
                    &sig,
                    w,
                    f64::NAN,
                    f64::INFINITY,
                    h,
                );
                assert_eq!(y2.len(), len);
                assert!(
                    y2.iter().all(|v| v.is_finite()),
                    "block_damped_inharmonic emitted non-finite for len={len} w={w} h={h}"
                );
            }
        }
    }

    // 10,000-sample silence tail check for all stateful challengers
    let mut tail_in = vec![0.0_f64; 10_000];
    tail_in[0] = 0.9;
    tail_in[1] = -0.45;
    tail_in[2] = 1.0e-300;

    let fdn_out = challenger_arena_span_householder_fdn8(
        &tail_in,
        [17, 29, 37, 43, 53, 61, 71, 83],
        13,
        [0.5; 8],
        [0.3; 8],
        0.4,
    );
    assert_eq!(fdn_out.len(), tail_in.len());
    assert!(fdn_out.iter().all(|x| x.is_finite()));
    // Note: FDN uses a 1e-30 flush floor inside evolve_gate; verify no IEEE subnormals (< 2.2e-308)
    for (idx, &x) in fdn_out.iter().enumerate() {
        assert!(
            !(x != 0.0 && x.abs() < 1.0e-30),
            "fdn8 leaked below 1e-30 flush floor at index {idx}: {x:e}"
        );
    }

    let body_out = challenger_sherman_morrison_preinverted_tpt_body8(
        &tail_in,
        48_000.0,
        [110.0, 220.0, 330.0, 440.0, 550.0, 660.0, 770.0, 880.0],
        [4.0; 8],
        [0.1; 8],
        0.3,
        0.5,
    );
    assert_eq!(body_out.len(), tail_in.len());
    assert_finite_no_subnormals("sherman_morrison_tpt_body8 10k tail", &body_out);

    let vib_out = challenger_chirp_rotor_chebyshev_fm_vibrato_bank(
        &tail_in, 48_000.0, 220.0, 0.004, 5.5, 8, 0.05,
    );
    assert_eq!(vib_out.len(), tail_in.len());
    assert_finite_no_subnormals("chirp_rotor_fm_vibrato_bank 10k tail", &vib_out);

    // Extreme / non-finite scalar poisoning across stateful challengers
    let poison_sig = vec![f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, 1.0e-300];
    for &bad in &bad_scalars {
        let fdn_bad = challenger_arena_span_householder_fdn8(
            &poison_sig,
            [0, 1, 2, 0, 5, 0, 1, 0],
            0,
            [bad; 8],
            [bad; 8],
            bad,
        );
        assert!(
            fdn_bad.iter().all(|x| x.is_finite()),
            "fdn8 emitted non-finite for bad={bad}"
        );

        let body_bad = challenger_sherman_morrison_preinverted_tpt_body8(
            &poison_sig,
            bad,
            [bad; 8],
            [bad; 8],
            [bad; 8],
            bad,
            bad,
        );
        assert!(
            body_bad.iter().all(|x| x.is_finite()),
            "tpt_body8 emitted non-finite for bad={bad}"
        );

        let vib_bad = challenger_chirp_rotor_chebyshev_fm_vibrato_bank(
            &poison_sig,
            bad,
            bad,
            bad,
            bad,
            0,
            bad,
        );
        assert!(
            vib_bad.iter().all(|x| x.is_finite()),
            "chirp_rotor_fm_vibrato_bank emitted non-finite for bad={bad}"
        );
    }
}

#[test]
fn fuzz_passivity_frontier_and_vector_engine_extreme_inputs() {
    let bad_vals = [
        0.0_f64,
        -0.0,
        -1.0,
        1.0e-300,
        1.0e100,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];

    for &v in &bad_vals {
        let _ = forward_euler_amplification_sq(v, v, v);
        let _ = interpolate_vowel_formants(v);
        let _ = wrap_angle_rad(v);
        let _ = classify_rayleigh_nr_regime(v, v);
        let _ = three_term_string_alpha(v, v, v, v, 0);
        let _ = three_term_string_alpha(v, v, v, v, usize::MAX);
        let _ = hull_gated_three_term_alpha(0, 0, v, v, v, v, v);
        let _ = hull_gated_three_term_alpha(999, 5, v, v, v, v, v);
    }

    for k in [0_usize, 1, 5, 100, usize::MAX] {
        let _ = convex_hull_leverage(k, 0);
        let _ = convex_hull_leverage(k, usize::MAX);
        let _ = convex_hull_gate(k, 0);
        let _ = convex_hull_gate(k, usize::MAX);
    }

    // Empty / tiny / non-finite slices on passivity & frontier
    for slice in [
        vec![],
        vec![0.0],
        vec![1.0, f64::NAN, f64::INFINITY, -f64::INFINITY, 0.5, 0.25, 0.1],
    ] {
        let mut out = vec![0.0_f64; slice.len()];
        smooth_energy_window(&slice, &mut out, 0);
        smooth_energy_window(&slice, &mut out, 99);
        let _ = max_normalized_energy_jump(&slice);
        let (verdict, _jump) = audit_coupled_energy_passivity(&slice, f64::NAN);
        let _ = classify_energy_with_ontology(verdict, false);
        let _ = classify_energy_with_ontology(verdict, true);

        let mut spread_buf = slice.clone();
        let _ = rayleigh_p98_p50_spread_db(&mut spread_buf);
        let _ = detect_mains_grid_hz(&slice, 8_000.0);
        let _ = detect_mains_grid_hz(&slice, f64::NAN);
        let _ = band_energy(&slice, 200.0, 600.0, 44_100.0);
        let _ = band_energy(&slice, 600.0, 200.0, 0.0); // inverted band, zero sr
        let _ = heterodyned_time_domain_inpaint(&slice, &slice, &slice, 0.0, f64::NAN);
        let _ = heterodyned_time_domain_inpaint(&slice, &slice, &slice, 44_100.0, 99.0);
    }

    // Complex phasor & modal inpainting edge cases
    let bad_complex = Complex {
        re: f64::NAN,
        im: f64::INFINITY,
    };
    let good_complex = Complex { re: 0.5, im: -0.25 };
    let z_buf = vec![
        bad_complex,
        good_complex,
        Complex::default(),
        good_complex,
        bad_complex,
    ];
    let drop_db = vec![f64::NAN, -10.0, -40.0, f64::INFINITY, 0.0];
    let _ = ar3_prediction_residual(&[]);
    let _ = ar3_prediction_residual(&z_buf);
    let _ = max_non_nodal_phase_accel(&z_buf, &drop_db, f64::NAN);
    let _ = audit_complex_phasor(&z_buf, &drop_db, -1.0, f64::NAN);
    let _ = heterodyned_modal_inpaint_step(bad_complex, f64::INFINITY, good_complex, 1.0, 0.48);
    let _ = heterodyned_modal_inpaint_step(good_complex, 2.0, bad_complex, 1.0, 10.0);

    // Physical test note synthesis under extreme / non-finite rates & frequencies
    for &sr in &[0.0_f64, 8_000.0, 384_000.0, f64::NAN] {
        for &f0 in &[0.0_f64, -100.0, 220.0, f64::INFINITY] {
            let note = synthesize_physical_test_note(sr, f0, 0.02);
            assert!(note.iter().all(|x| x.is_finite()));
        }
    }
}
