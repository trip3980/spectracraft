// SPDX-License-Identifier: LicenseRef-MITNC-1.0
#![forbid(unsafe_code)]

//! Lane-2 adversarial crash-test scout #3 for Track B (`research/spectracraft-causal-lab`):
//! Completes full module coverage across `auditor`, `disentangle`, `inpainting`, `study7`,
//! `study8`, `study9`, `lib.rs` core DSP, and `pipeline.rs` on empty, mismatched, zero,
//! negative, and `NaN`/`±Inf` inputs.

use spectracraft_causal_lab::auditor::median_inplace;
use spectracraft_causal_lab::disentangle::{
    joint_disentangle_fixed_pickup, log_pickup_comb_db, log_pluck_comb_db,
};
use spectracraft_causal_lab::inpainting::{
    classify_contamination, decide_repair_action, inpaint_eroded_envelope_db,
    ContaminationFeatures, ContaminationKind,
};
use spectracraft_causal_lab::study7::{
    allow_spectral_room_subtraction, audit_neural_phase_smear, centered_dtft_phasor,
    detect_post_mic_room_dropout, estimate_bridge_coupling_kappa, estimate_rt60_seconds,
    has_three_invariant_world_modes, lorentzian_admittance, pearson_correlation,
    plan_polyphonic_subtraction, propagate_ringing_phasor, relative_waveshaper_unit_phasor,
    room_thermodynamic_drop_bound_db_per_s, second_circular_diff_roughness,
    subtract_complex_phasor,
};
use spectracraft_causal_lab::study8::{
    anti_mud_upward_masking_ceiling, ath_internal_db, corridor_target_level_db,
    fit_physics_regularized_track_model, freq_to_bark_idx, occupied_articulation_bands,
    physical_comb_shape_db, schroeder_spreading_factor_spl, solve_linear_system, terhardt_ath_spl,
    terhardt_upward_slope_db_per_bark,
};
use spectracraft_causal_lab::study9::{
    accumulate_carrier_phase, accumulate_dispersive_carrier_phase, chamber_bloom_envelope,
    chorus_suppression_gate, classify_excitation_family, dynamic_defizz_cutoff_hz,
    extract_organic_breathing_ratio, phase_locking_value, recommended_vector_blend,
    upper_harmonic_confidence_gate,
};
use spectracraft_causal_lab::{CausalMode, ResidualDecision};

#[test]
fn fuzz_auditor_disentangle_and_inpainting_extremes() {
    for mut buf in [
        vec![],
        vec![0.0_f64],
        vec![f64::NAN, f64::INFINITY, f64::NEG_INFINITY],
        vec![f64::NAN, 3.0, -1.0, 2.0, f64::INFINITY],
    ] {
        let _ = median_inplace(&mut buf);
    }

    for &v in &[
        0.0_f64,
        -1.0,
        2.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(log_pluck_comb_db(0, v, v, v).is_finite());
        assert!(log_pickup_comb_db(0, v, v, v).is_finite());
    }

    // Disentangle rejects empty, zero-mode, or non-finite inputs cleanly
    assert!(joint_disentangle_fixed_pickup(&[], &[], 0, 0, 0.2, 0.3, &[], &[], 1.0).is_none());
    let obs = vec![f64::NAN, -10.0, f64::INFINITY, -20.0];
    let wts = vec![1.0, -1.0, f64::NAN, 0.5];
    let _ =
        joint_disentangle_fixed_pickup(&obs, &wts, 2, 2, 0.2, 0.3, &[0.1, 0.2], &[0.1, 0.3], 0.0);

    // Inpainting bit-exact untouched guarantee even under NaN/Inf masks
    let obs_db = [-12.0_f64, -24.0, f64::NAN, -18.0];
    let phys_db = [-10.0_f64, -10.0, -10.0, f64::INFINITY];
    let mask = [0.0_f64, 1.0, 0.5, f64::NAN];
    let mut out_db = [999.0_f64; 4];
    inpaint_eroded_envelope_db(&obs_db, &phys_db, &mask, &mut out_db, 0.48, 1.0, 1.0);
    assert_eq!(out_db[0].to_bits(), obs_db[0].to_bits());
    assert!(out_db[2].is_nan());
    assert_eq!(out_db[3].to_bits(), obs_db[3].to_bits());

    let _ = classify_contamination(ContaminationFeatures {
        excess_pos_ratio: f64::NAN,
        deficit_hole_ratio: f64::INFINITY,
        floor_clamp_ratio: f64::NEG_INFINITY,
        mean_signed_diff_db: -1.0,
    });
    let _ = decide_repair_action(
        ContaminationKind::SubtractiveNrErosion,
        &CausalMode::GenerativeInstrumentDesign,
        false,
    );
}

#[test]
fn fuzz_study7_study8_and_study9_boundaries_and_non_finite() {
    let bad = [
        0.0_f64,
        -1.0,
        1.0e-300,
        1.0e100,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];

    for &v in &bad {
        let _ = lorentzian_admittance(v, v, v);
        let _ = estimate_rt60_seconds(v);
        let _ = room_thermodynamic_drop_bound_db_per_s(v);
        let _ = plan_polyphonic_subtraction(v);
        let _ = freq_to_bark_idx(v);
        let _ = terhardt_ath_spl(v);
        let _ = ath_internal_db(v);
        let _ = terhardt_upward_slope_db_per_bark(v);
        let _ = schroeder_spreading_factor_spl(0, 23, v);
        let _ = physical_comb_shape_db(0, v);
        let _ = corridor_target_level_db(v, v, v);
        let _ = chorus_suppression_gate(0, v);
        let _ = upper_harmonic_confidence_gate(10, v);
        let _ = chamber_bloom_envelope(1, v);
        let _ = classify_excitation_family(v, v);
        let _ = dynamic_defizz_cutoff_hz(0, v);
        let _ = recommended_vector_blend(
            v,
            spectracraft_causal_lab::study9::ExcitationFamily::PluckedWoodenCavity,
            false,
        );
        let _ = propagate_ringing_phasor((1.0, 0.0), v, v, v);
    }

    // Study 7 slice & complex probes
    let xs = [f64::NAN, 1.0, 2.0, f64::INFINITY];
    let ys = [1.0, -1.0, f64::NEG_INFINITY, 3.0];
    assert!(pearson_correlation(&[], &[]).is_finite());
    assert!(pearson_correlation(&xs, &ys).is_finite());
    assert!(!has_three_invariant_world_modes(&xs));
    assert!(estimate_bridge_coupling_kappa(&xs, &ys).is_finite());
    let _ = detect_post_mic_room_dropout(&xs, 0.0, f64::NAN);
    let _ = allow_spectral_room_subtraction(0);
    let _ = subtract_complex_phasor((f64::NAN, 1.0), (1.0, f64::INFINITY));
    let _ = centered_dtft_phasor(&xs, &ys, 0.0, f64::NAN);
    let _ = relative_waveshaper_unit_phasor((f64::NAN, 0.0), (0.0, 0.0), 3);
    let _ = second_circular_diff_roughness(&[(f64::NAN, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
    let _ = audit_neural_phase_smear(&xs);

    // Study 8 singular/mismatched linear solver & sparse track fitter
    assert!(solve_linear_system(&[], &[]).is_empty());
    let singular = vec![vec![1.0, 2.0], vec![2.0, 4.0]];
    assert!(solve_linear_system(&singular, &[1.0, 2.0])
        .iter()
        .all(|v| v.is_finite()));
    let _ = occupied_articulation_bands(&[]);
    let _ = occupied_articulation_bands(&xs);
    let _ = anti_mud_upward_masking_ceiling(3, &[], &xs);
    assert!(fit_physics_regularized_track_model(&[], &[], &[], 0).is_err());

    // Study 9 empty / mismatched / non-finite carrier & PLV probes
    assert!(accumulate_dispersive_carrier_phase(&[], 1, 1.0, 44_100.0).is_empty());
    assert!(accumulate_dispersive_carrier_phase(&xs, 0, f64::NAN, 44_100.0).is_empty());
    let _ = accumulate_carrier_phase(&xs, 2, 0.0);
    assert!(phase_locking_value(&xs, &ys[..2]).is_finite());
    assert!(phase_locking_value(&xs, &ys).is_finite());
    let _ = extract_organic_breathing_ratio(&xs, &ys);
}

#[test]
fn fuzz_lib_core_and_pipeline_extremes() {
    use spectracraft_causal_lab::pipeline::{
        apply_safe_pipeline_repair, evaluate_full_laws_6_to_14, AcousticContext, FullPipelineInput,
        InpaintConfig, PipelineInput,
    };
    use spectracraft_causal_lab::{
        dispersion_bore, dispersion_string, evaluate_physical_residuals, felt_hammer_force,
        glass_modal_ratio, inject_local_residual_delta, partial_interpolate_log_amp_phase,
        partial_shrinkage_beta, pickup_velocity_gain, pluck_modal_amplitude, sinc, FormantBiquad,
        FourOntologySynth,
    };

    let bad = [
        0.0_f64,
        -1.0,
        1.0e-300,
        1.0e100,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];

    for &v in &bad {
        let _ = dispersion_string(0, v);
        let _ = dispersion_bore(0, v, v);
        let _ = sinc(v);
        let _ = pluck_modal_amplitude(0, v, v, v, v);
        let _ = pickup_velocity_gain(0, v, v, v, v);
        let _ = partial_shrinkage_beta(v, v, v, v, v);
        let _ = partial_interpolate_log_amp_phase(v, v, v, v, v);
        let _ = felt_hammer_force(v, v, v, v, v, v, v);
        let _ = evaluate_physical_residuals(v, v, v, v, v, false, false);
        let _ = evaluate_physical_residuals(v, v, v, v, v, true, true);
    }
    assert_eq!(
        evaluate_physical_residuals(f64::NAN, f64::NAN, f64::NAN, 0.1, 0.5, true, true),
        ResidualDecision::CausallyAmbiguous
    );
    // Track B finding: felt_hammer_force does not guard NaN in comp/k_h/p_h (1.0.powf(NaN) == 1.0,
    // while comp=2.0 with p_h=NaN and comp=NaN / k_h=NaN all propagate NaN).
    assert!(felt_hammer_force(2.0, 0.0, 0.0, 0.0, 1.0, f64::NAN, 0.0).is_nan());
    assert!(felt_hammer_force(f64::NAN, 0.0, 0.0, 0.0, 1.0, 2.5, 0.0).is_nan());
    assert!(felt_hammer_force(2.0, 0.0, 0.0, 0.0, f64::NAN, 2.5, 0.0).is_nan());
    let _ = glass_modal_ratio(0);
    let _ = glass_modal_ratio(usize::MAX);

    // FormantBiquad rejects invalid sample_rate and sanitizes non-finite center_hz/q to defaults
    assert!(FormantBiquad::new(0.0, 500.0, 1.0).is_err());
    assert!(FormantBiquad::new(f64::NAN, 500.0, 1.0).is_err());
    if let Ok(mut sanitized_bq) = FormantBiquad::new(48_000.0, f64::NAN, f64::INFINITY) {
        assert!(sanitized_bq.process_sample(1.0).is_finite());
    } else {
        panic!("FormantBiquad::new should sanitize non-finite center_hz/q to defaults");
    }
    assert!(FourOntologySynth::new(0.0, 110.0, 100.0, 1.0).is_err());
    assert!(FourOntologySynth::new(48_000.0, f64::NAN, 100.0, 1.0).is_err());

    if let Ok(mut bq) = FormantBiquad::new(48_000.0, 800.0, 2.0) {
        bq.set_params(f64::NAN, f64::INFINITY);
        let y = bq.process_sample(f64::NAN);
        assert!(y.is_finite(), "FormantBiquad emitted non-finite: {y}");
    }
    if let Ok(mut synth) = FourOntologySynth::new(48_000.0, 110.0, 500.0, 1.0) {
        let _ = synth.set_coupling(f64::NAN, f64::INFINITY);
        synth.set_formants(f64::NAN, -100.0);
        synth.strike_hammer(2.0);
        let (dry_ok, shaped_ok) = synth.step_sample(1.0, 0.5, f64::NAN);
        assert!(dry_ok.is_finite() && shaped_ok.is_finite());
        assert!(synth.total_mechanical_energy().is_finite());
    }
    // Track B finding: strike_hammer(NaN) + step_sample(NaN, Inf, ...) poisons dry/shaped state
    if let Ok(mut synth) = FourOntologySynth::new(48_000.0, 110.0, 500.0, 1.0) {
        synth.strike_hammer(f64::NAN);
        let (dry, shaped) = synth.step_sample(f64::NAN, f64::INFINITY, f64::NEG_INFINITY);
        assert!(!dry.is_finite() && !shaped.is_finite());
    }

    // Residual injection keeps mask==0 untouched even under NaN delta
    let mut y_obs = [1.0_f64, 2.0, 3.0];
    inject_local_residual_delta(
        &mut y_obs,
        &[f64::NAN, 1.0, 2.0],
        &[0.0, 0.0, 0.0],
        &[0.0, 1.0, f64::NAN],
    );
    assert_eq!(y_obs[0].to_bits(), 1.0_f64.to_bits());

    // Full Laws 6-14 pipeline under empty / NaN buffers
    let mut off_harm = [f64::NAN, f64::INFINITY, -40.0];
    let obs = [-12.0_f64, -18.0];
    let phys = [-10.0_f64, -15.0];
    let mode = CausalMode::ConservativeArtifactOnly;
    let verdict = evaluate_full_laws_6_to_14(FullPipelineInput {
        context: AcousticContext::AnechoicSingleNote,
        single_note: PipelineInput {
            mode: &mode,
            off_harmonic_db: &mut off_harm,
            ridge_score: f64::NAN,
            phasor: &[],
            drop_db: &[],
            vib_cents_std: f64::NAN,
            fm_am_corr: f64::INFINITY,
            energy_post_onset: &[],
            energy_jump_thresh: f64::NAN,
            is_periodic_anomaly: false,
            is_coupled_body_resonance: false,
            obs_db: &obs,
            phys_db: &phys,
            target_mode: 0,
            m_max_anchor: 0,
            sigma0_hat: f64::NAN,
            sigma1_hat: f64::INFINITY,
            alpha_prior: f64::NAN,
        },
        room_broadband_db: &[],
        dtft_phase_roughness: &[],
        tomography: None,
    });
    let _ = verdict;

    let mut out_db = [0.0_f64; 2];
    let dummy_decision =
        spectracraft_causal_lab::pipeline::evaluate_causal_pipeline(PipelineInput {
            mode: &mode,
            off_harmonic_db: &mut off_harm,
            ridge_score: 0.0,
            phasor: &[],
            drop_db: &[],
            vib_cents_std: 0.0,
            fm_am_corr: 0.0,
            energy_post_onset: &[],
            energy_jump_thresh: 0.0,
            is_periodic_anomaly: false,
            is_coupled_body_resonance: false,
            obs_db: &obs,
            phys_db: &phys,
            target_mode: 1,
            m_max_anchor: 4,
            sigma0_hat: 1.0,
            sigma1_hat: 0.05,
            alpha_prior: 2.0,
        });
    apply_safe_pipeline_repair(
        &dummy_decision,
        &obs,
        &phys,
        &[0.0, 1.0],
        &mut out_db,
        InpaintConfig {
            beta_max: 10.0,
            sigma_obs_sq: 1.0,
            sigma_phys_sq: 1.0,
        },
    );
    assert!(out_db.iter().all(|v| v.is_finite()));
}
