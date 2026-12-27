// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `evolve_gate`.
#[cfg(test)]
mod suite {
    use super::super::*;
    use crate::rosetta_v2_contract::{PhysicalDispersionKind, RosettaFamily, RosettaPriorView};
    use crate::scvec_v2_engine::{
        audit_outgest_with_rosetta_receipt, ingest_with_rosetta_prior, outgest_with_rosetta_prior,
        RosettaMirrorVerdict,
    };

    fn test_signal(len: usize) -> Vec<f64> {
        (0..len)
            .map(|n| 0.45 * (0.031 * n as f64).sin() + 0.15 * (0.097 * n as f64).cos())
            .collect()
    }

    #[test]
    fn cascade_verifies_chebyshev_equivalence_across_all_four_distributions() {
        let sig = test_signal(2_048);
        let omega = std::f64::consts::TAU * 220.0 / 48_000.0;
        let verdict = evaluate_dsp_challenger_cascade(
            |x| reference_direct_trig_harmonic_sum(x, omega, 16),
            |x| challenger_chebyshev_harmonic_sum(x, omega, 16),
            &sig,
            true,
            1.0e-11,
            1.05,
            9,
        );
        match verdict {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup { max_abs_err, .. }
            | EvolveDisposition::EquivalentNoMaterialSpeedup { max_abs_err, .. } => {
                assert!(max_abs_err <= 1.0e-11, "max_abs_err={max_abs_err}");
            }
            other => panic!("unexpected verdict: {other:?}"),
        }
    }

    #[test]
    fn cascade_catches_sign_shortcut_on_d4_inverted_input() {
        let sig = test_signal(512);
        let verdict = evaluate_dsp_challenger_cascade(
            |x| x.iter().map(|&v| 0.5 * v).collect(),
            |x| x.iter().map(|&v| 0.5 * v.abs()).collect(), // Sign-shortcut reward hack!
            &sig,
            true,
            1.0e-12,
            1.15,
            5,
        );
        assert!(matches!(
            verdict,
            EvolveDisposition::RejectedStage1SignShortcutTrap { .. }
        ));
    }

    #[test]
    fn cascade_flags_subnormal_leak_in_stage2_silence_tail() {
        let sig = test_signal(64);
        let verdict = evaluate_dsp_challenger_cascade(
            |x| x.to_vec(),
            |x| {
                let mut out = x.to_vec();
                if let Some(last) = out.last_mut() {
                    *last = 1.0e-315_f64; // IEEE-754 f64 subnormal leak!
                }
                out
            },
            &sig,
            false,
            1.0e-12,
            1.15,
            5,
        );
        assert_eq!(
            verdict,
            EvolveDisposition::RejectedStage2SubnormalTailLeak { subnormal_count: 1 }
        );
    }

    #[test]
    fn cascade_routes_perceptual_variant_to_ear_audit_and_mutation_check_kills_mutant() {
        let sig = test_signal(512);
        let verdict = evaluate_dsp_challenger_cascade(
            |x| x.iter().map(|&v| 0.8 * v).collect(),
            |x| x.iter().map(|&v| 0.82 * v.tanh()).collect(),
            &sig,
            true,
            1.0e-12,
            1.15,
            5,
        );
        assert!(matches!(
            verdict,
            EvolveDisposition::CandidateAwaitingHumanEarAudit { .. }
        ));
        assert!(verify_mutant_is_killed(
            |x| challenger_chebyshev_harmonic_sum(x, 0.02, 8),
            |x| {
                // Mutant flips sign in Chebyshev recurrence (`+ s_prev` instead of `- s_prev`)
                x.iter().map(|&v| -v).collect()
            },
            &sig,
            1.0e-6,
        ));
    }

    #[test]
    fn cascade_evaluates_block_rotor_chebyshev_challenger_at_1e12_and_20_reps() {
        let sig = test_signal(4_096);
        let omega = std::f64::consts::TAU * 220.0 / 48_000.0;
        let verdict = evaluate_dsp_challenger_cascade(
            |x| reference_direct_trig_harmonic_sum(x, omega, 16),
            |x| challenger_block_rotor_chebyshev_harmonic_sum(x, omega, 16),
            &sig,
            true,
            1.0e-12,
            1.15,
            20,
        );
        eprintln!("BLOCK_ROTOR_CHEBYSHEV_VERDICT: {verdict:?}");
        match verdict {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup {
                max_abs_err,
                speedup_ratio,
            } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
                assert!(speedup_ratio >= 1.15, "speedup_ratio={speedup_ratio:.3}");
            }
            EvolveDisposition::EquivalentNoMaterialSpeedup { max_abs_err, .. } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
            }
            other => panic!("unexpected verdict: {other:?}"),
        }

        // Anti-ghosting check: flipping the rotor imaginary sign (`c1 * cos_w + s1 * sin_w`)
        // must be killed immediately by verify_mutant_is_killed.
        assert!(verify_mutant_is_killed(
            |x| challenger_block_rotor_chebyshev_harmonic_sum(x, omega, 16),
            |x| challenger_block_rotor_chebyshev_harmonic_sum(x, -omega, 16),
            &sig,
            1.0e-6,
        ));
    }

    #[test]
    fn cascade_evaluates_damped_inharmonic_phasor_challenger_at_1e12_and_20_reps() {
        let sig = test_signal(4_096);
        let omega = std::f64::consts::TAU * 220.0 / 48_000.0;
        let inharm_b = 3.5e-4_f64; // Acoustic steel-string / piano stiff-string dispersion B > 0
        let base_decay = 2.4 / 48_000.0;
        let verdict = evaluate_dsp_challenger_cascade(
            |x| reference_direct_inharmonic_damped_modal_bank(x, omega, inharm_b, base_decay, 16),
            |x| challenger_block_damped_inharmonic_phasor_bank(x, omega, inharm_b, base_decay, 16),
            &sig,
            true,
            1.0e-12,
            1.15,
            20,
        );
        eprintln!("DAMPED_INHARMONIC_PHASOR_VERDICT: {verdict:?}");
        match verdict {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup {
                max_abs_err,
                speedup_ratio,
            } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
                assert!(speedup_ratio >= 1.15, "speedup_ratio={speedup_ratio:.3}");
            }
            EvolveDisposition::EquivalentNoMaterialSpeedup { max_abs_err, .. } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
            }
            other => panic!("unexpected verdict: {other:?}"),
        }

        // Anti-ghosting check: dropping stiff-string dispersion (`inharm_b = 0.0`) or damping (`0.0`)
        // must be killed immediately by verify_mutant_is_killed.
        assert!(verify_mutant_is_killed(
            |x| challenger_block_damped_inharmonic_phasor_bank(x, omega, inharm_b, base_decay, 16),
            |x| challenger_block_damped_inharmonic_phasor_bank(x, omega, 0.0, base_decay, 16),
            &sig,
            1.0e-6,
        ));
        assert!(verify_mutant_is_killed(
            |x| challenger_block_damped_inharmonic_phasor_bank(x, omega, inharm_b, base_decay, 16),
            |x| challenger_block_damped_inharmonic_phasor_bank(x, omega, inharm_b, 0.0, 16),
            &sig,
            1.0e-6,
        ));
    }

    #[test]
    fn cascade_evaluates_arena_span_householder_fdn_at_1e12_and_20_reps() {
        let sig = test_signal(8_192);
        let delay_lens: [usize; 8] = [149, 191, 239, 293, 353, 419, 499, 577];
        let predelay_len = 96_usize;
        let g_dc: [f64; 8] = [0.945, 0.938, 0.931, 0.922, 0.914, 0.903, 0.892, 0.881];
        let g_lp: [f64; 8] = [0.22, 0.24, 0.26, 0.28, 0.30, 0.32, 0.34, 0.36];
        let wet_gain = 0.28_f64;

        let verdict = evaluate_dsp_challenger_cascade(
            |x| {
                reference_modulo_vec_householder_fdn8(
                    x,
                    delay_lens,
                    predelay_len,
                    g_dc,
                    g_lp,
                    wet_gain,
                )
            },
            |x| {
                challenger_arena_span_householder_fdn8(
                    x,
                    delay_lens,
                    predelay_len,
                    g_dc,
                    g_lp,
                    wet_gain,
                )
            },
            &sig,
            true,
            1.0e-12,
            1.15,
            20,
        );
        eprintln!("ARENA_SPAN_HOUSEHOLDER_FDN_VERDICT: {verdict:?}");
        match verdict {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup {
                max_abs_err,
                speedup_ratio,
            } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
                assert!(speedup_ratio >= 1.15, "speedup_ratio={speedup_ratio:.3}");
            }
            EvolveDisposition::EquivalentNoMaterialSpeedup { max_abs_err, .. } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
            }
            other => panic!("unexpected verdict: {other:?}"),
        }

        // Anti-ghosting checks: mutating Eyring damping (`g_lp = [0.0; 8]`) or feedback (`g_dc = [0.5; 8]`)
        // must be killed immediately by verify_mutant_is_killed.
        assert!(verify_mutant_is_killed(
            |x| {
                challenger_arena_span_householder_fdn8(
                    x,
                    delay_lens,
                    predelay_len,
                    g_dc,
                    g_lp,
                    wet_gain,
                )
            },
            |x| {
                challenger_arena_span_householder_fdn8(
                    x,
                    delay_lens,
                    predelay_len,
                    g_dc,
                    [0.0; 8],
                    wet_gain,
                )
            },
            &sig,
            1.0e-6,
        ));
        assert!(verify_mutant_is_killed(
            |x| {
                challenger_arena_span_householder_fdn8(
                    x,
                    delay_lens,
                    predelay_len,
                    g_dc,
                    g_lp,
                    wet_gain,
                )
            },
            |x| {
                challenger_arena_span_householder_fdn8(
                    x,
                    delay_lens,
                    predelay_len,
                    [0.5; 8],
                    g_lp,
                    wet_gain,
                )
            },
            &sig,
            1.0e-6,
        ));
    }

    #[test]
    fn cascade_evaluates_sherman_morrison_tpt_shared_bridge_body8_at_1e12_and_20_reps() {
        let sig = test_signal(4_096);
        let fs = 48_000.0_f64;
        let freqs_hz = [98.0, 146.83, 196.0, 246.94, 329.63, 440.0, 587.33, 783.99];
        let q_factors = [18.0, 22.0, 26.0, 30.0, 34.0, 38.0, 42.0, 46.0];
        let coupling = [0.62, 0.54, 0.48, 0.43, 0.37, 0.32, 0.27, 0.22];
        let bridge_kappa = 0.24_f64;
        let out_gain = 0.35_f64;

        let verdict = evaluate_dsp_challenger_cascade(
            |x| {
                reference_dense_gaussian_shared_bridge_tpt_body8(
                    x,
                    fs,
                    freqs_hz,
                    q_factors,
                    coupling,
                    bridge_kappa,
                    out_gain,
                )
            },
            |x| {
                challenger_sherman_morrison_preinverted_tpt_body8(
                    x,
                    fs,
                    freqs_hz,
                    q_factors,
                    coupling,
                    bridge_kappa,
                    out_gain,
                )
            },
            &sig,
            true,
            1.0e-12,
            1.15,
            20,
        );
        eprintln!("SHERMAN_MORRISON_TPT_BODY8_VERDICT: {verdict:?}");
        match verdict {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup {
                max_abs_err,
                speedup_ratio,
            } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
                assert!(speedup_ratio >= 1.15, "speedup_ratio={speedup_ratio:.3}");
            }
            EvolveDisposition::EquivalentNoMaterialSpeedup { max_abs_err, .. } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
            }
            other => panic!("unexpected verdict: {other:?}"),
        }

        // Anti-ghosting checks: dropping Sherman-Morrison shared-bridge coupling (`bridge_kappa = 0.0`)
        // or collapsing modal Q factors (`[4.0; 8]`) must be killed immediately by verify_mutant_is_killed.
        assert!(verify_mutant_is_killed(
            |x| {
                challenger_sherman_morrison_preinverted_tpt_body8(
                    x,
                    fs,
                    freqs_hz,
                    q_factors,
                    coupling,
                    bridge_kappa,
                    out_gain,
                )
            },
            |x| {
                challenger_sherman_morrison_preinverted_tpt_body8(
                    x, fs, freqs_hz, q_factors, coupling, 0.0, out_gain,
                )
            },
            &sig,
            1.0e-4,
        ));
        assert!(verify_mutant_is_killed(
            |x| {
                challenger_sherman_morrison_preinverted_tpt_body8(
                    x,
                    fs,
                    freqs_hz,
                    q_factors,
                    coupling,
                    bridge_kappa,
                    out_gain,
                )
            },
            |x| {
                challenger_sherman_morrison_preinverted_tpt_body8(
                    x,
                    fs,
                    freqs_hz,
                    [4.0; 8],
                    coupling,
                    bridge_kappa,
                    out_gain,
                )
            },
            &sig,
            1.0e-4,
        ));
    }

    #[test]
    fn cascade_and_stage4_rosetta_verify_chirp_rotor_chebyshev_fm_vibrato_bank() {
        let sig = test_signal(8_192);
        let fs = 48_000.0_f64;
        let base_f0 = 587.33_f64;
        let vib_depth = 0.0085_f64;
        let vib_rate = 5.6_f64;
        let harmonics = 12_usize;
        let aero_mix = 0.015_f64;

        let verdict = evaluate_dsp_challenger_cascade(
            |x| {
                reference_per_sample_trig_chebyshev_fm_vibrato_bank(
                    x, fs, base_f0, vib_depth, vib_rate, harmonics, aero_mix,
                )
            },
            |x| {
                challenger_chirp_rotor_chebyshev_fm_vibrato_bank(
                    x, fs, base_f0, vib_depth, vib_rate, harmonics, aero_mix,
                )
            },
            &sig,
            true,
            1.0e-12,
            1.15,
            20,
        );
        eprintln!("CHIRP_ROTOR_CHEBYSHEV_SCVEC_V2_VERDICT: {verdict:?}");
        match verdict {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup {
                max_abs_err,
                speedup_ratio,
            } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
                assert!(speedup_ratio >= 1.15, "speedup_ratio={speedup_ratio:.3}");
            }
            EvolveDisposition::EquivalentNoMaterialSpeedup { max_abs_err, .. } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
            }
            other => panic!("unexpected verdict: {other:?}"),
        }

        // Anti-ghosting mutation checks (2/2 killed):
        // Mutant 1: zeroing FM vibrato chirp (`vib_depth = 0.0`) must be killed immediately.
        assert!(verify_mutant_is_killed(
            |x| {
                challenger_chirp_rotor_chebyshev_fm_vibrato_bank(
                    x, fs, base_f0, vib_depth, vib_rate, harmonics, aero_mix,
                )
            },
            |x| {
                challenger_chirp_rotor_chebyshev_fm_vibrato_bank(
                    x, fs, base_f0, 0.0, vib_rate, harmonics, aero_mix,
                )
            },
            &sig,
            1.0e-4,
        ));
        // Mutant 2: truncating upper Chebyshev harmonics (`12 -> 6`) must be killed immediately.
        assert!(verify_mutant_is_killed(
            |x| {
                challenger_chirp_rotor_chebyshev_fm_vibrato_bank(
                    x, fs, base_f0, vib_depth, vib_rate, harmonics, aero_mix,
                )
            },
            |x| {
                challenger_chirp_rotor_chebyshev_fm_vibrato_bank(
                    x, fs, base_f0, vib_depth, vib_rate, 6, aero_mix,
                )
            },
            &sig,
            1.0e-4,
        ));

        // Stage-4 Rosetta Multi-Family Perceptual Gate across three contrasting RosettaFamily priors:
        // (1) WoodwindsAndFreeReeds (Boehm Concert Flute — Chebyshev + CycleLockedAeroVelocity)
        let sr = 48_000_u32;
        let fs_u = f64::from(sr);
        let flute = RosettaPriorView {
            id: "boehm_1847_unsw_pearl_concert_flute",
            family: RosettaFamily::WoodwindsAndFreeReeds,
            dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
            f0_range_hz: (246.94, 2349.3),
            overtone_ratios: &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0],
            characteristic_cutoff_or_peak_hz: 2050.0,
            loaded_q_or_brassiness: 0.35,
            decay_fast_slow_db_per_s: (0.0, 18.0),
        };
        let flute_len = (1.6 * fs_u) as usize;
        let mut flute_ph = 0.0_f64;
        let flute_sig: Vec<f64> = (0..flute_len)
            .map(|n| {
                let t = (n as f64) / fs_u;
                let env = if t < 0.07 {
                    t / 0.07
                } else if t > 1.32 {
                    ((1.56 - t) / 0.24).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let f0_inst = 587.33 * (1.0 + 0.0055 * (std::f64::consts::TAU * 5.6 * t).sin());
                flute_ph = (flute_ph + std::f64::consts::TAU * f0_inst / fs_u)
                    .rem_euclid(std::f64::consts::TAU);
                let h3_mod = 1.0 + 0.35 * (std::f64::consts::TAU * 5.6 * t).sin();
                env * (0.50 * flute_ph.sin()
                    + 0.16 * (2.0 * flute_ph).sin()
                    + 0.08 * h3_mod * (3.0 * flute_ph).sin()
                    + 0.03 * (4.0 * flute_ph).sin())
            })
            .collect();
        let flute_doc = ingest_with_rosetta_prior(&flute_sig, sr, &flute);
        let flute_out = outgest_with_rosetta_prior(&flute_doc, sr, &flute);
        let flute_verdict =
            audit_outgest_with_rosetta_receipt(&flute_out, sr, &flute_doc.receipt, &flute, 587.33);
        assert!(
            matches!(
                flute_verdict,
                RosettaMirrorVerdict::PassedCleanPerceptualParity { .. }
            ),
            "Stage-4 Rosetta flute verdict failed: {flute_verdict:?}"
        );

        // (2) BowedStrings (Stradivari Solo Violin — Chebyshev + HelmholtzCornerStickSlip)
        let violin = RosettaPriorView {
            id: "stradivari_1715_cremona_solo_violin",
            family: RosettaFamily::BowedStrings,
            dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
            f0_range_hz: (196.0, 3520.0),
            overtone_ratios: &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0],
            characteristic_cutoff_or_peak_hz: 3400.0,
            loaded_q_or_brassiness: 0.55,
            decay_fast_slow_db_per_s: (0.0, 14.0),
        };
        let mut vln_ph = 0.0_f64;
        let vln_sig: Vec<f64> = (0..flute_len)
            .map(|n| {
                let t = (n as f64) / fs_u;
                let env = if t < 0.09 {
                    t / 0.09
                } else if t > 1.32 {
                    ((1.56 - t) / 0.24).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let f0_inst = 440.0 * (1.0 + 0.0075 * (std::f64::consts::TAU * 6.0 * t).sin());
                vln_ph = (vln_ph + std::f64::consts::TAU * f0_inst / fs_u)
                    .rem_euclid(std::f64::consts::TAU);
                let mut saw = 0.0_f64;
                for k in 1..=7 {
                    let am = if k == 3 {
                        1.0 + 0.38 * (std::f64::consts::TAU * 6.0 * t).sin()
                    } else {
                        1.0
                    };
                    saw += (0.42 / (k as f64)) * am * ((k as f64) * vln_ph).sin();
                }
                env * saw
            })
            .collect();
        let vln_doc = ingest_with_rosetta_prior(&vln_sig, sr, &violin);
        let vln_out = outgest_with_rosetta_prior(&vln_doc, sr, &violin);
        let vln_verdict =
            audit_outgest_with_rosetta_receipt(&vln_out, sr, &vln_doc.receipt, &violin, 440.0);
        assert!(
            matches!(
                vln_verdict,
                RosettaMirrorVerdict::PassedCleanPerceptualParity { .. }
            ),
            "Stage-4 Rosetta bowed violin verdict failed: {vln_verdict:?}"
        );

        // (3) GrandAndUprightPianos (Steinway Model B — Fletcher B > 0 dispersive + ImpulsiveFreeDecay)
        let piano = RosettaPriorView {
            id: "steinway_model_b_211_uiowa",
            family: RosettaFamily::GrandAndUprightPianos,
            dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_43),
            f0_range_hz: (27.5, 4186.0),
            overtone_ratios: &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0],
            characteristic_cutoff_or_peak_hz: 1100.0,
            loaded_q_or_brassiness: 0.68,
            decay_fast_slow_db_per_s: (28.1, 2.45),
        };
        let p_ratios = piano.partial_frequency_ratios(8);
        let p_len = (0.85 * fs_u) as usize;
        let p_sig: Vec<f64> = (0..p_len)
            .map(|n| {
                let t = (n as f64) / fs_u;
                let mut acc = 0.0_f64;
                for (k, &r) in p_ratios.iter().enumerate() {
                    let decay = (-t * (2.6 + 1.45 * (k as f64))).exp();
                    let amp = 0.42 / ((k + 1) as f64).powf(0.82);
                    acc += amp * decay * (std::f64::consts::TAU * 220.0 * r * t).sin();
                }
                acc
            })
            .collect();
        let p_doc = ingest_with_rosetta_prior(&p_sig, sr, &piano);
        let p_out = outgest_with_rosetta_prior(&p_doc, sr, &piano);
        let p_verdict =
            audit_outgest_with_rosetta_receipt(&p_out, sr, &p_doc.receipt, &piano, 220.0);
        assert!(
            matches!(
                p_verdict,
                RosettaMirrorVerdict::PassedCleanPerceptualParity { .. }
            ),
            "Stage-4 Rosetta Steinway dispersive verdict failed: {p_verdict:?}"
        );

        assert!(verify_parseval_sample_rate_invariance(41.203_4, 0.05));
    }
}
