// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit and adversarial boundary tests for `four_layer_triangulation` (`Laws 39, 43 & 44`).

use std::f64::consts::TAU;

use super::*;
use crate::rosetta_swatches::{
    harvest_single_instrument_swatch_from_pcm, synthesize_physical_swatch_specimen,
};

fn build_classical_guitar_phrase(sr: u32) -> Vec<f64> {
    let fs = f64::from(sr);
    let dur_s = 3.40_f64;
    let len = (dur_s * fs).round() as usize;
    let mut out = vec![0.0_f64; len];
    // Four-note fingerpicked classical nylon guitar phrase (A2 -> E3 -> C#4+E4 dyad -> A2)
    // spanning both dropout hole windows (0.58..0.78 s and 2.52..2.74 s)
    let notes: &[(f64, f64, f64)] = &[
        (0.05, 110.00, 1.35),
        (1.18, 164.81, 1.15),
        (1.95, 220.00, 1.40),
        (1.96, 138.59, 1.38),
    ];
    let formants = [98.0_f64, 204.0, 410.0, 2150.0];
    let b_coeff = 0.000_045_f64;

    for &(t_on, f0, dur) in notes {
        let i0 = (t_on * fs).round() as usize;
        let n_samp = (dur * fs).round() as usize;
        for k in 0..n_samp {
            if i0 + k >= len {
                break;
            }
            let dt = (k as f64) / fs;
            let att = 1.0 - (-dt / 0.0018).exp();
            let env = att * (-1.35 * dt).exp();
            let mut s = 0.0_f64;
            for p in 1..=14_usize {
                let pf = p as f64;
                let fk = pf * f0 * (1.0 + b_coeff * pf * pf).sqrt();
                if fk >= 4800.0 {
                    break;
                }
                let mut amp = 10.0_f64.powf((-7.8 * pf.log2()) / 20.0);
                if p % 2 == 0 {
                    amp *= 1.15;
                }
                for &fm in &formants {
                    let bw = (0.22 * fm).max(35.0);
                    let u = (fk - fm) / bw;
                    amp *= 1.0 + 1.45 / (1.0 + u * u);
                }
                let p_dec = (-0.22 * (pf - 1.0) * dt).exp();
                s += amp * p_dec * (TAU * fk * dt + 0.17 * pf).sin();
            }
            out[i0 + k] += env * s;
        }
    }
    let pk = out.iter().map(|x| x.abs()).fold(1.0e-9_f64, f64::max);
    for slot in &mut out {
        *slot *= 0.68 / pk;
    }
    out
}

#[test]
fn peer_reviewed_five_dsp_theorems_hold() {
    assert!(mlt_sine_window_normalized_mag(1.5) < 1.0e-15);
    assert!(20.0 * mlt_sine_window_normalized_mag(2.0).log10() < -23.0);

    let (_df, _df_pk, rough) = plomp_levelt_sethares_roughness(1318.5, 1378.125);
    assert!(rough > 0.94);

    let (bv_ml, _bv_c, bv_nc, og_c, og_nc) = verify_cappe_cohen_musical_noise_and_onset();
    assert!(20.0 * (bv_nc / bv_ml).log10() < -26.0);
    assert!(og_nc > 2.2 * og_c);

    let (_gd_chop, gd_rigid, pe_chop, pe_sub) = verify_laroche_dolson_and_sub_haas_pre_echo();
    assert!(gd_rigid < 1.0e-12);
    assert!(pe_sub < 1.0e-12 && pe_chop > 0.05);

    let (snr_1tap, snr_mf, triad_ret) = verify_schroter_multiframe_complex_vs_1tap_real();
    assert!(snr_mf > snr_1tap + 5.5);
    assert!(triad_ret > 0.75);
}

#[test]
fn damaged_classical_guitar_four_layer_triangulation_meets_all_four_targets() {
    let sr = 44_100_u32;
    let swatch_pcm = synthesize_physical_swatch_specimen(
        110.0,
        0.000_045,
        &[98.0, 204.0, 410.0, 2150.0],
        -7.8,
        1.15,
        4.0,
        -9.5,
        sr,
    );
    let swatch = harvest_single_instrument_swatch_from_pcm(
        "raimundo_118_nylon_guitar",
        "Raimundo 118 Classical Nylon Guitar",
        45,
        204.0,
        sr,
        &swatch_pcm,
    );

    let clean_guitar = build_classical_guitar_phrase(sr);
    let damaged_stem = degrade_into_ai_split_stem_fixture(&clean_guitar, sr);
    let baseline_v6 = encode_vcs1_sub_haas_master(&damaged_stem, sr, 50, 0x4444_0002);

    let cfg = FourLayerTriangulationConfig {
        sample_rate: sr,
        donor_strength: 0.97,
        working_take_blend: 0.0,
        pothole_probe_window_s: (2.56, 2.70),
    };
    let res =
        solve_four_layer_triangulation(&damaged_stem, Some(&baseline_v6), &swatch, None, &cfg);

    let full_corr = pearson_correlation(&clean_guitar, &res.layer4_working_pcm);
    let h1_a = (0.58 * f64::from(sr)) as usize;
    let h1_b = (0.78 * f64::from(sr)) as usize;
    let h2_a = (2.52 * f64::from(sr)) as usize;
    let h2_b = (2.74 * f64::from(sr)) as usize;
    let hole1_corr = pearson_correlation(
        &clean_guitar[h1_a..h1_b],
        &res.layer4_working_pcm[h1_a..h1_b],
    );
    let hole2_corr = pearson_correlation(
        &clean_guitar[h2_a..h2_b],
        &res.layer4_working_pcm[h2_a..h2_b],
    );

    assert!(
        full_corr >= 0.980,
        "full-track correlation {:.4} < 0.980",
        full_corr
    );
    assert!(
        hole1_corr >= 0.970 && hole2_corr >= 0.970,
        "dropout hole correlations ({:.4}, {:.4}) < 0.970",
        hole1_corr,
        hole2_corr
    );
    assert!(
        res.shimmer_change_db <= -25.0,
        "shimmer change {:.2} dB > -25.0 dB",
        res.shimmer_change_db
    );
    assert!(
        res.low_body_restored_db >= 8.0,
        "chest restoration +{:.2} dB < +8.0 dB",
        res.low_body_restored_db
    );
    assert!(res.layer2_tonal_spine_fidelity > 0.998);
    assert_eq!(res.guardrail_status, GuardrailStatus::LockedAndCompetitive);

    // Guardrail backoff check when donor_strength > 1.0
    let res_guard =
        solve_four_layer_triangulation_auto(&damaged_stem, sr, &swatch, (2.56, 2.70), 1.50);
    assert_eq!(
        res_guard.guardrail_status,
        GuardrailStatus::AutoBackedOffToProtectVibe
    );
}

#[test]
fn adversarial_four_layer_triangulation_handles_nan_inf_and_unbounded_sr() {
    // A9: degrade_into_ai_split_stem_fixture must not leak NaN from corrupted input
    let mut bad_clean = vec![0.2_f64; 4096];
    bad_clean[0] = f64::NAN;
    bad_clean[512] = f64::INFINITY;
    let degraded = degrade_into_ai_split_stem_fixture(&bad_clean, u32::MAX);
    assert_eq!(degraded.len(), bad_clean.len());
    assert!(degraded.iter().all(|v| v.is_finite()));

    // A10: mlt_sine_window_normalized_mag on NaN and Infinity
    assert_eq!(mlt_sine_window_normalized_mag(f64::NAN), 0.0);
    assert_eq!(mlt_sine_window_normalized_mag(f64::INFINITY), 0.0);
    assert_eq!(mlt_sine_window_normalized_mag(f64::NEG_INFINITY), 0.0);

    // A11: FourLayerTriangulationConfig::new & encode_vcs1_sub_haas_master clamp sr <= 384_000
    let cfg = FourLayerTriangulationConfig::new(u32::MAX, f64::NAN);
    assert!(cfg.sample_rate <= 384_000);
    let sub = encode_vcs1_sub_haas_master(&bad_clean, u32::MAX, 16, 0x1234);
    assert!(sub.sample_rate <= 384_000);

    // A11: pack_sub_haas_polyphonic_frame hypot overflow safety on (1.0e200, 0.0)
    let num_bins = WORKBENCH_WIN_LEN / 2 + 1;
    let mut spec = vec![(0.0_f64, 0.0_f64); num_bins];
    spec[24] = (1.0e200, 0.0);
    spec[30] = (f64::NAN, 0.0);
    let (ridges, _) = pack_sub_haas_polyphonic_frame(&spec, u32::MAX, true, 8);
    assert!(!ridges.is_empty());
    match ridges[0] {
        QuantizedGaborRidge::Primary5 { coeffs_i16, .. } => {
            assert_eq!(coeffs_i16[2].0, 32767);
        }
        QuantizedGaborRidge::Secondary3 { .. } => panic!("expected Primary5"),
    }

    // A11: find_bounded_sine_mainlobes ignores NaN/Inf bins
    let mut mag_row = vec![0.0_f64; 32];
    mag_row[5] = f64::NAN;
    mag_row[10] = f64::INFINITY;
    mag_row[20] = 1.0;
    let lobes = find_bounded_sine_mainlobes(&mag_row);
    assert!(lobes.iter().all(|(_, pk)| *pk != 5 && *pk != 10));
}
