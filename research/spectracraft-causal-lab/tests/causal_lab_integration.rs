//! External-API integration tests for `spectracraft-causal-lab` (Track B).
//!
//! Exercises public crate items from outside the crate boundary with zero external
//! dependencies, zero `.unwrap()` / `.expect()`, zero `unsafe`, and zero `panic!`.

use spectracraft_causal_lab::auditor::{
    classify_auditor_features, extract_auditor_features, median_inplace, AuditorVerdict,
};
use spectracraft_causal_lab::disentangle::{
    joint_disentangle_fixed_pickup, log_pickup_comb_db, log_pluck_comb_db,
};
use spectracraft_causal_lab::frontier::{
    classify_rayleigh_nr_regime, rayleigh_p98_p50_spread_db, Complex, NrRegime,
    RAYLEIGH_P98_P50_GAP_DB,
};
use spectracraft_causal_lab::inpainting::{
    extract_contamination_features, inpaint_eroded_envelope_db,
};
use spectracraft_causal_lab::passivity::{
    audit_coupled_energy_passivity, classify_energy_with_ontology, interpolate_vowel_formants,
    smooth_energy_window, DEFAULT_ENERGY_JUMP_THRESH, VOWEL_A_HZ,
};
use spectracraft_causal_lab::pipeline::{
    evaluate_full_laws_6_to_14, AcousticContext, FullPipelineAction, FullPipelineInput,
    PipelineInput,
};
use spectracraft_causal_lab::study7::{
    audit_neural_phase_smear, centered_dtft_phasor, classify_body_tomography, BodyTomographyInput,
    TomographyVerdict,
};
use spectracraft_causal_lab::{
    inject_local_residual_delta, CausalMode, CoupledModalResonator, FormantBiquad,
    FourOntologySynth, ModalBodyConfig, ResidualDecision,
};

#[test]
fn nan_hardening_holds_across_public_module_apis() {
    // frontier: single NaN bin must not disable Rayleigh NR-erosion lockout.
    let mut eroded_floor = vec![-20.0; 100];
    for v in eroded_floor.iter_mut().take(35) {
        *v = -48.0;
    }
    eroded_floor[0] = f64::NAN;
    let spread = rayleigh_p98_p50_spread_db(&mut eroded_floor);
    assert!(spread.is_finite());
    assert!(spread > 15.0);
    assert_eq!(
        classify_rayleigh_nr_regime(spread, 10.0),
        NrRegime::SpectralGateNrErosion
    );

    let mut all_nan = [f64::NAN; 4];
    assert_eq!(
        rayleigh_p98_p50_spread_db(&mut all_nan),
        RAYLEIGH_P98_P50_GAP_DB
    );

    // inpainting: NaN pairs skipped; masked non-finite inputs preserved bit-identically.
    let obs = [-12.0, -12.0, f64::NAN, -30.0];
    let phys = [-12.0, -12.0, -12.0, -12.0];
    let feat = extract_contamination_features(&obs, &phys, 4.5, 6.0, -45.0);
    assert!(feat.mean_signed_diff_db.is_finite());
    assert!((feat.mean_signed_diff_db - (-6.0)).abs() < 1.0e-12);
    let mask = [0.0, 1.0, 1.0, 1.0];
    let mut out = [0.0; 4];
    inpaint_eroded_envelope_db(&obs, &phys, &mask, &mut out, 0.50, 9.0, 1.0);
    assert_eq!(out[0].to_bits(), obs[0].to_bits());
    assert!(out[2].is_nan());
    assert!(out[3] > obs[3] && out[3].is_finite());

    // auditor: median_inplace and extract_auditor_features ignore isolated NaN entries.
    let mut buf = [f64::NAN, 3.0, 1.0, 2.0, f64::INFINITY];
    assert!((median_inplace(&mut buf) - 2.0).abs() < 1.0e-12);
    let n_modes = 3;
    let n_frames = 30;
    let mut matrix = vec![-10.0; n_modes * n_frames];
    matrix[5] = f64::NAN;
    let af = extract_auditor_features(&matrix, n_modes, n_frames, -35.0, 5.0);
    assert!(af.floor_gate_open);
    assert!(af.rank2_smooth_r2.is_finite());
    assert!(af.max_edge_z.is_finite());
    assert_ne!(
        classify_auditor_features(af, 0.01, 5.0, 0.90),
        AuditorVerdict::RepeatedArtificialDefect
    );
}

#[test]
fn disentangle_ignores_nan_outliers_and_recovers_pickup() -> Result<(), &'static str> {
    let n_modes = 8;
    let true_xu = 0.19;
    let true_xps = [0.11, 0.27, 0.36];
    let mut obs = Vec::with_capacity(true_xps.len() * n_modes);
    for &xp in &true_xps {
        for m in 1..=n_modes {
            obs.push(
                log_pluck_comb_db(m, xp, 0.012, 1.0e-4)
                    + log_pickup_comb_db(m, true_xu, 0.015, 1.0e-4),
            );
        }
    }
    let mut weights = vec![1.0; obs.len()];
    // Inject isolated NaN value and NaN weight; solver must ignore both cleanly.
    obs[3] = f64::NAN;
    weights[11] = f64::NAN;

    let xu_grid: Vec<f64> = (8..=38).map(|i| i as f64 * 0.01).collect();
    let xp_grid: Vec<f64> = (8..=40).map(|i| i as f64 * 0.01).collect();
    let est = joint_disentangle_fixed_pickup(
        &obs,
        &weights,
        true_xps.len(),
        n_modes,
        0.012,
        0.015,
        &xu_grid,
        &xp_grid,
        2.5,
    )
    .ok_or("disentangle returned None")?;

    assert!(est.total_loss.is_finite());
    assert!((est.x_u_hat - true_xu).abs() <= 0.02);
    for (hat, expected) in est.x_p_hats.iter().zip(true_xps.iter()) {
        assert!((hat - expected).abs() <= 0.02);
    }
    Ok(())
}

#[test]
fn multinote_artificial_shimmer_obeys_law9_lockout_and_nan_safety() {
    let freqs = [180.0, 290.0, 410.0, 560.0, 740.0, 910.0, 1120.0, 1380.0];
    let obs_e = [0.20, 0.21, 0.19, 0.22, 0.20, 0.21, 0.20, 0.22];
    let lor = [0.95, 0.80, 0.45, 0.25, 0.65, 0.15, 0.55, 0.30];
    let excess = [0.01; 8];
    let prox = [0.40; 8];
    let tomo = BodyTomographyInput {
        num_notes: 8,
        max_shimmer_energy: 0.22,
        shimmer_freqs_hz: &freqs,
        obs_energies: &obs_e,
        lorentz_expected: &lor,
        string_decay_excess: &excess,
        resonance_proximities: &prox,
    };
    assert_eq!(
        classify_body_tomography(&tomo),
        TomographyVerdict::ArtificialShimmerDetected
    );

    let mut off_harmonic = vec![-18.0; 100];
    for v in off_harmonic.iter_mut().take(35) {
        *v = -46.0;
    }
    off_harmonic[7] = f64::NAN;
    let phasor = [Complex::new(1.0, 0.0); 12];
    let drop_db = [0.0; 12];
    let energy = [1.0, 0.96, 0.93, 0.90, 0.87, 0.84, 0.81, 0.78];
    let obs_db = [-12.0; 16];
    let phys_db = [-12.0; 16];
    let mode = CausalMode::KnownInstrumentRestoration {
        instrument_id: "acoustic_guitar",
    };

    let verdict = evaluate_full_laws_6_to_14(FullPipelineInput {
        context: AcousticContext::MultiNotePhrase { num_notes: 8 },
        single_note: PipelineInput {
            mode: &mode,
            off_harmonic_db: &mut off_harmonic,
            ridge_score: 9.0,
            phasor: &phasor,
            drop_db: &drop_db,
            vib_cents_std: 0.0,
            fm_am_corr: 0.0,
            energy_post_onset: &energy,
            energy_jump_thresh: DEFAULT_ENERGY_JUMP_THRESH,
            is_periodic_anomaly: false,
            is_coupled_body_resonance: false,
            obs_db: &obs_db,
            phys_db: &phys_db,
            target_mode: 4,
            m_max_anchor: 6,
            sigma0_hat: 0.3,
            sigma1_hat: 0.05,
            alpha_prior: 1.2,
        },
        room_broadband_db: &[],
        dtft_phase_roughness: &[],
        tomography: Some(&tomo),
    });
    assert_eq!(
        verdict.tomography_verdict,
        Some(TomographyVerdict::ArtificialShimmerDetected)
    );
    assert_eq!(verdict.action, FullPipelineAction::ModalInpaintDeficitOnly);

    // Fewer than 2 finite pairs must return InsufficientContext.
    let sparse_obs = [0.20, f64::NAN, f64::NAN, f64::NAN];
    let sparse_lor = [0.80, 0.70, 0.60, 0.50];
    let sparse_tomo = BodyTomographyInput {
        num_notes: 8,
        max_shimmer_energy: 0.20,
        shimmer_freqs_hz: &freqs[..4],
        obs_energies: &sparse_obs,
        lorentz_expected: &sparse_lor,
        string_decay_excess: &excess[..4],
        resonance_proximities: &prox[..4],
    };
    assert_eq!(
        classify_body_tomography(&sparse_tomo),
        TomographyVerdict::InsufficientContext
    );
}

#[test]
fn four_ontology_synth_free_decay_remains_passive_and_deterministic() -> Result<(), &'static str> {
    let mut synth = FourOntologySynth::new(48_000.0, 196.0, 120.0, 0.02)?;
    synth.strike_hammer(2.4);
    // Advance past hammer contact (~6 ms).
    for _ in 0..320 {
        let (dry, wet) = synth.step_sample(0.8, 0.2, 0.25);
        assert!(dry.is_finite() && wet.is_finite());
    }
    let mut energies = Vec::with_capacity(64);
    for step in 0..2560 {
        let (dry, wet) = synth.step_sample(0.8, 0.2, 0.25);
        assert!(dry.is_finite() && wet.is_finite());
        if step.is_multiple_of(40) {
            energies.push(synth.total_mechanical_energy());
        }
    }
    let (ev, jump) = audit_coupled_energy_passivity(&energies, DEFAULT_ENERGY_JUMP_THRESH);
    assert!(jump.is_finite());
    assert_eq!(
        classify_energy_with_ontology(ev, true),
        ResidualDecision::PhysicallyExplainable
    );
    Ok(())
}

#[test]
fn nan_guards_hold_in_core_dsp_passivity_and_dtft_paths() -> Result<(), &'static str> {
    // lib.rs: inject_local_residual_delta skips NaN mask / s_part / s_obs cleanly.
    let mut y = [1.0, 2.0, 3.0, 4.0];
    let s_obs = [1.0, 1.0, f64::NAN, 1.0];
    let s_part = [2.0, f64::NAN, 2.0, 2.0];
    let mask = [f64::NAN, 1.0, 1.0, 0.5];
    inject_local_residual_delta(&mut y, &s_obs, &s_part, &mask);
    assert_eq!(y, [1.0, 2.0, 3.0, 4.5]);

    // lib.rs: CoupledModalResonator::new rejects NaN psi_couple / psi_pickup.
    let bad_body = ModalBodyConfig {
        mass: vec![1.0],
        omega: vec![1000.0],
        alpha: vec![0.5],
        psi_couple: vec![f64::NAN],
        psi_pickup: vec![0.5],
    };
    let good_body = ModalBodyConfig {
        mass: vec![1.0],
        omega: vec![1200.0],
        alpha: vec![0.5],
        psi_couple: vec![0.5],
        psi_pickup: vec![0.5],
    };
    assert!(CoupledModalResonator::new(48_000.0, &bad_body, &good_body, 100.0, 0.1).is_err());

    // lib.rs: FormantBiquad ignores NaN params and NaN input without poisoning state.
    let mut bq = FormantBiquad::new(48_000.0, f64::NAN, f64::NAN)?;
    assert!(bq.process_sample(f64::NAN).is_finite());
    assert!(bq.process_sample(0.25).is_finite());

    // passivity.rs: NaN position falls back safely; smooth_energy_window skips NaN.
    assert_eq!(interpolate_vowel_formants(f64::NAN), VOWEL_A_HZ);
    let e_in = [1.0, f64::NAN, 1.0, 1.0, 1.0];
    let mut e_out = [0.0; 5];
    smooth_energy_window(&e_in, &mut e_out, 1);
    assert!(e_out.iter().all(|v| v.is_finite()));
    assert!((e_out[1] - 1.0).abs() < 1.0e-12);

    // study7.rs: centered_dtft_phasor skips NaN samples; neural smear ignores NaN.
    let frame = [0.0, f64::NAN, 1.0, 0.0, -1.0];
    let win = [1.0; 5];
    let (re, im) = centered_dtft_phasor(&frame, &win, 16_000.0, 1000.0);
    assert!(re.is_finite() && im.is_finite());
    assert!(audit_neural_phase_smear(&[0.25, f64::NAN, 0.18]));
    assert!(!audit_neural_phase_smear(&[f64::NAN, f64::INFINITY]));
    Ok(())
}
