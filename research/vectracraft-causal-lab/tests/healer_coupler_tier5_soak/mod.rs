// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Tier 5 frontier/pipeline (Laws 6–14) and Studies 7–9 (Laws 11–21) soak tests
//! peeled from `research/vectracraft-causal-lab/tests/healer_coupler_passivity_soak.rs`.

use super::*;

/// Tier 5 soak exercising `frontier.rs` (Laws 8, 9, 10) and `pipeline.rs` (Laws 6-14 chaining)
/// across multiple sample rates including prime `47_999 Hz`.
#[test]
#[ignore]
fn tier5_frontier_pipeline_laws6_14_soak() -> Result<(), String> {
    use vectracraft_causal_lab::frontier::{
        ar3_prediction_residual, audit_complex_phasor, classify_rayleigh_nr_regime,
        convex_hull_gate, heterodyned_modal_inpaint_step, heterodyned_time_domain_inpaint,
        rayleigh_p98_p50_spread_db, three_term_string_alpha, Complex, NrRegime, PhasorAuditVerdict,
        BETA_NR_DEFAULT, RAYLEIGH_P98_P50_GAP_DB,
    };
    use vectracraft_causal_lab::inpainting::RepairAction;
    use vectracraft_causal_lab::pipeline::{
        apply_safe_pipeline_repair, evaluate_causal_pipeline, InpaintConfig, PipelineInput,
    };
    use vectracraft_causal_lab::CausalMode;

    let round: u64 = std::env::var("HELIUM_FR_ROUND")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let seed = 0xF007_1E20_0000_0000_u64 ^ round.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut rng = XorShift64::new(seed);

    // 1. Law 8: AR(3) complex phasor exactness for rank-1/2/3 vs dropout detection
    let n = 128usize;
    let dt = 0.005_f64;
    let mut r1 = Vec::with_capacity(n);
    let mut r2 = Vec::with_capacity(n);
    let mut r3 = Vec::with_capacity(n);
    let mut glitch = Vec::with_capacity(n);
    let drop_zero = vec![0.0_f64; n];
    for t in 0..n {
        let s = (t as f64) * dt;
        let env = (-1.2 * s).exp();
        let (s1, c1) = (2.0 * PI * 3.0 * s).sin_cos();
        let (s2, c2) = (2.0 * PI * 4.5 * s).sin_cos();
        r1.push(Complex::new(env * c1, env * s1));
        r2.push(Complex::new(env * (c1 + 0.45 * c2), env * (s1 + 0.45 * s2)));
        let am = 1.0 + 0.35 * (2.0 * PI * 5.0 * s).sin();
        r3.push(Complex::new(env * am * c1, env * am * s1));
        let mut g = Complex::new(env * c1, env * s1);
        if (50..56).contains(&t) {
            g = g.scale(0.02);
        }
        glitch.push(g);
    }
    let res1 = ar3_prediction_residual(&r1);
    let res2 = ar3_prediction_residual(&r2);
    let res3 = ar3_prediction_residual(&r3);
    let resg = ar3_prediction_residual(&glitch);
    assert!(
        res1 < 1.0e-4 && res2 < 1.0e-4 && res3 < 1.0e-4,
        "AR3 residuals: {res1},{res2},{res3}"
    );
    assert_eq!(
        audit_complex_phasor(&r3, &drop_zero, 0.0, 0.0),
        PhasorAuditVerdict::CleanOrPhysical
    );
    assert_eq!(
        audit_complex_phasor(&r3, &drop_zero, 22.0, 0.7),
        PhasorAuditVerdict::FmAmVibratoCoupled
    );
    let glitch_verdict = audit_complex_phasor(&glitch, &drop_zero, 0.0, 0.0);
    let glitch_caught = u8::from(glitch_verdict == PhasorAuditVerdict::ArtificialDropoutDetected);

    // 2. Law 9: Rayleigh spread with stationary exponential floor + NaN resilience + NR erosion
    let mut ray_clean = Vec::with_capacity(512);
    for _ in 0..512 {
        let u = (rng.next_f64_bipolar() * 0.5 + 0.5).clamp(1.0e-9, 1.0 - 1.0e-9);
        let p = -u.ln();
        ray_clean.push(10.0 * p.max(1.0e-12).log10() - 40.0);
    }
    ray_clean[17] = f64::NAN;
    let spread_clean = rayleigh_p98_p50_spread_db(&mut ray_clean);
    let spread_err = (spread_clean - RAYLEIGH_P98_P50_GAP_DB).abs();
    let mut ray_eroded = vec![-35.0_f64; 256];
    for v in ray_eroded.iter_mut().take(160) {
        *v = -78.0;
    }
    let spread_eroded = rayleigh_p98_p50_spread_db(&mut ray_eroded);
    assert_eq!(
        classify_rayleigh_nr_regime(spread_eroded, 2.0),
        NrRegime::SpectralGateNrErosion
    );

    // 3. Law 9: heterodyned_time_domain_inpaint multi-rate + NaN phase probe
    let rates = [22_050_u32, 44_100, 47_999, 48_000, 96_000];
    let mut het_subnormals = 0usize;
    let mut het_nan_phase_leaks = 0usize;
    for &fs_u in &rates {
        let fs = f64::from(fs_u);
        let ns = ((0.18 * fs).round() as usize).max(256);
        let mut y_obs = vec![0.0_f64; ns];
        let mut ph = vec![0.0_f64; ns];
        let mut pred = vec![0.0_f64; ns];
        for i in 0..ns {
            let t = (i as f64) / fs;
            let amp = 0.5 * (-2.0 * t).exp();
            let gap = if i > ns / 3 && i < ns / 2 { 0.15 } else { 1.0 };
            ph[i] = 2.0 * PI * 330.0 * t;
            pred[i] = amp;
            y_obs[i] = amp * gap * ph[i].cos();
        }
        let healed = heterodyned_time_domain_inpaint(&y_obs, &ph, &pred, fs, BETA_NR_DEFAULT);
        assert_eq!(healed.len(), ns);
        assert!(healed.iter().all(|v| v.is_finite()));
        het_subnormals += count_subnormals(&healed);

        // Adversarial NaN in inst_phase_rad
        let mut ph_bad = ph;
        ph_bad[ns / 2] = f64::NAN;
        let healed_bad = heterodyned_time_domain_inpaint(&y_obs, &ph_bad, &pred, fs, f64::NAN);
        if healed_bad.iter().any(|v| !v.is_finite()) {
            het_nan_phase_leaks += 1;
        }
    }
    let _step_ok = heterodyned_modal_inpaint_step(
        Complex::new(0.1, 0.0),
        0.5,
        Complex::new(1.0, 0.0),
        0.8,
        0.8,
    );

    // 4. Law 10: convex hull gate monotonic decay for m > m_max_anchor
    let mut prev_g = 1.0_f64;
    for m in 1..=32 {
        let g = convex_hull_gate(m, 8);
        assert!(g.is_finite() && g > 0.0 && g <= 1.0);
        if m <= 8 {
            assert_eq!(g, 1.0);
        } else {
            assert!(g <= prev_g + 1.0e-15);
        }
        prev_g = g;
        let a = three_term_string_alpha(2.0, 110.0 * (m as f64), 0.4, 0.02, m);
        assert!(a.is_finite() && a > 0.0);
    }

    // 5. Pipeline chaining: Law 6 generative lockout + Law 9 NR lockout + beta_max=NaN probe
    let mut off_eroded = vec![-35.0_f64; 128];
    for v in off_eroded.iter_mut().take(80) {
        *v = -75.0;
    }
    let energy_passive: Vec<f64> = (0..40).map(|i| (-0.05 * (i as f64)).exp()).collect();
    let obs_db = vec![-12.0_f64; 64];
    let phys_db = vec![-10.0_f64; 64];
    let mask = vec![1.0_f64; 64];
    let mut out_db = vec![0.0_f64; 64];

    let dec_gen = evaluate_causal_pipeline(PipelineInput {
        mode: &CausalMode::GenerativeInstrumentDesign,
        off_harmonic_db: &mut off_eroded.clone(),
        ridge_score: 9.0,
        phasor: &glitch,
        drop_db: &drop_zero,
        vib_cents_std: 0.0,
        fm_am_corr: 0.0,
        energy_post_onset: &energy_passive,
        energy_jump_thresh: DEFAULT_ENERGY_JUMP_THRESH,
        is_periodic_anomaly: true,
        is_coupled_body_resonance: false,
        obs_db: &obs_db,
        phys_db: &phys_db,
        target_mode: 12,
        m_max_anchor: 8,
        sigma0_hat: 0.4,
        sigma1_hat: 0.03,
        alpha_prior: 0.5,
    });
    assert_eq!(dec_gen.action, RepairAction::PreserveUntouched);
    assert!(dec_gen.subtractive_locked_out);

    let dec_nr = evaluate_causal_pipeline(PipelineInput {
        mode: &CausalMode::KnownInstrumentRestoration {
            instrument_id: "piano",
        },
        off_harmonic_db: &mut off_eroded,
        ridge_score: 2.0,
        phasor: &r1,
        drop_db: &drop_zero,
        vib_cents_std: 0.0,
        fm_am_corr: 0.0,
        energy_post_onset: &energy_passive,
        energy_jump_thresh: DEFAULT_ENERGY_JUMP_THRESH,
        is_periodic_anomaly: false,
        is_coupled_body_resonance: false,
        obs_db: &obs_db,
        phys_db: &phys_db,
        target_mode: 12,
        m_max_anchor: 8,
        sigma0_hat: 0.4,
        sigma1_hat: 0.03,
        alpha_prior: 0.5,
    });
    assert_eq!(dec_nr.action, RepairAction::ModalInpaintDeficitOnly);
    let pipe_nan_panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        apply_safe_pipeline_repair(
            &dec_nr,
            &obs_db,
            &phys_db,
            &mask,
            &mut out_db,
            InpaintConfig {
                beta_max: f64::NAN,
                sigma_obs_sq: 4.0,
                sigma_phys_sq: 1.0,
            },
        );
    }))
    .is_err();

    println!(
        "TELEMETRY [Tier5_Frontier_R{round:02}]: seed={seed:#018x} ar3=({res1:.1e},{res2:.1e},{res3:.1e},g={resg:.2},caught={glitch_caught}) ray_err={spread_err:.2}dB het_sub={het_subnormals} het_nan_leak={het_nan_phase_leaks}/{} pipe_nan_panic={}",
        rates.len(),
        pipe_nan_panic as u8
    );
    assert_eq!(het_subnormals, 0, "heterodyned inpaint emitted subnormals");
    Ok(())
}

/// Tier 5 soak covering `study7`, `study8`, and `study9` (Laws 11-21) boundary & NaN safety.
#[test]
#[ignore]
fn tier5_study7_8_9_laws11_21_soak() -> Result<(), String> {
    use vectracraft_causal_lab::study7::{
        allow_spectral_room_subtraction, audit_neural_phase_smear, detect_post_mic_room_dropout,
        estimate_rt60_seconds, is_pick_scrape_protected, lorentzian_admittance,
        pearson_correlation, plan_polyphonic_subtraction, room_thermodynamic_drop_bound_db_per_s,
    };
    use vectracraft_causal_lab::study8::{
        ath_internal_db, freq_to_bark_idx, physical_comb_shape_db, schroeder_spreading_factor_spl,
        solve_linear_system, terhardt_ath_spl, terhardt_upward_slope_db_per_bark,
    };
    use vectracraft_causal_lab::study9::{
        accumulate_dispersive_carrier_phase, chamber_bloom_envelope, chorus_suppression_gate,
        extract_organic_breathing_ratio, phase_locking_value, upper_harmonic_confidence_gate,
        TensionSagModel,
    };

    // Study 7 (Laws 11-14)
    let mut s7_checks = 0usize;
    let mut lorentz_nan_nf = 0usize;
    for &f in &[f64::NAN, -10.0, 0.0, 110.0, 440.0, 10_000.0] {
        let adm = lorentzian_admittance(f, 440.0, 20.0);
        if !adm.is_finite() || adm < 0.0 {
            lorentz_nan_nf += 1;
        }
        s7_checks += 1;
    }
    let pc = pearson_correlation(&[1.0, 2.0, 3.0, 4.0], &[2.0, 4.0, 6.0, 8.0]);
    assert!((pc - 1.0).abs() < 1.0e-12);
    assert!(pearson_correlation(&[], &[]).is_finite());
    let rt60 = estimate_rt60_seconds(-60.0);
    assert!(rt60.is_finite() && rt60 > 0.0);
    assert!(room_thermodynamic_drop_bound_db_per_s(rt60).is_finite());
    let drop_sig = vec![-20.0_f64, -20.5, -21.0, -55.0, -56.0, -57.0];
    let _room_drop = detect_post_mic_room_dropout(&drop_sig, 0.01, 1.2);
    assert!(!allow_spectral_room_subtraction(1));
    let _poly = plan_polyphonic_subtraction(0.05);
    assert!(is_pick_scrape_protected(0.01));
    assert!(!audit_neural_phase_smear(&[0.01; 8]));
    s7_checks += 7;

    // Study 8 (Laws 15-19)
    let mut prev_bark = 0usize;
    let mut s8_checks = 0usize;
    for hz in (0..=24_000).step_by(250) {
        let f = hz as f64;
        let b = freq_to_bark_idx(f);
        assert!(b >= prev_bark && b < 24);
        prev_bark = b;
        assert!(terhardt_ath_spl(f).is_finite() && ath_internal_db(f).is_finite());
        assert!(terhardt_upward_slope_db_per_bark(f * 0.005).is_finite());
        s8_checks += 1;
    }
    assert_eq!(freq_to_bark_idx(f64::NAN), 0);
    assert_eq!(freq_to_bark_idx(f64::INFINITY), 23);
    assert!(
        schroeder_spreading_factor_spl(8, 5, 85.0) > schroeder_spreading_factor_spl(8, 5, 55.0)
    );
    assert!(physical_comb_shape_db(3, f64::NAN).is_finite());
    let sing = solve_linear_system(&[vec![1.0, 2.0], vec![2.0, 4.0]], &[1.0, 2.0]);
    assert!(sing.iter().all(|v| v.is_finite()));
    let id = solve_linear_system(&[vec![2.0, 0.0], vec![0.0, 4.0]], &[6.0, 12.0]);
    assert!((id[0] - 3.0).abs() < 1.0e-12 && (id[1] - 3.0).abs() < 1.0e-12);

    // Study 9 (Laws 20-21)
    let sag = TensionSagModel::new(18.0, 0.06, 110.0);
    let f_t0 = sag.instantaneous_f0(0.0);
    let f_t1 = sag.instantaneous_f0(0.5);
    assert!(f_t0 > f_t1 && f_t1 >= 110.0 && sag.instantaneous_f0(f64::NAN).is_finite());
    let f0_track: Vec<f64> = (0..1024)
        .map(|i| sag.instantaneous_f0((i as f64) / 47_999.0))
        .collect();
    let ph = accumulate_dispersive_carrier_phase(&f0_track, 3, 1.0005, 47_999.0);
    assert_eq!(ph.len(), f0_track.len());
    assert!(ph.iter().all(|p| p.is_finite() && *p >= -PI && *p <= PI));
    assert_eq!(chorus_suppression_gate(3, 0.2), 1.0);
    assert!(chorus_suppression_gate(8, f64::NAN) == 0.0);
    assert!(upper_harmonic_confidence_gate(9, 0.8).is_finite());
    assert!((phase_locking_value(&[1.0; 16], &[0.0; 16]) - 1.0).abs() < 1.0e-12);
    let breath = extract_organic_breathing_ratio(&[10.0, 0.01, f64::NAN], &[1.0, 1.0, 1.0]);
    assert!(breath.iter().all(|v| {
        v.is_finite()
            && *v >= vectracraft_causal_lab::study9::LAW21_BREATHING_CLAMP_MIN
            && *v <= vectracraft_causal_lab::study9::LAW21_BREATHING_CLAMP_MAX
    }));
    assert!(chamber_bloom_envelope(1, 0.0) < chamber_bloom_envelope(1, 0.08));

    // Explicit NaN probe on study7::estimate_rt60_seconds & study9::phase_locking_value
    let s7_nan_rt60_safe = estimate_rt60_seconds(f64::NAN).is_finite();
    let s9_nan_plv = phase_locking_value(&[f64::NAN, 1.0], &[0.0, 0.0]);
    println!(
        "TELEMETRY [Tier5_Study789]: s7_checks={s7_checks} lorentz_nan_nf={lorentz_nan_nf} s8_checks={s8_checks} rt60_nan_finite={s7_nan_rt60_safe} plv_nan={s9_nan_plv:.3} ph_len={}",
        ph.len()
    );
    Ok(())
}
