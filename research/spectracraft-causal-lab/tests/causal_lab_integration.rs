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
use spectracraft_causal_lab::study8::{
    anti_mud_upward_masking_ceiling, classify_inaudibility_tier, delayed_timbral_bloom_envelope,
    fallback_physical_stiff_string_power, fit_physics_regularized_track_model, freq_to_bark_idx,
    occupied_articulation_bands, predict_track_harmonic_level, InaudibilityTier,
};
use spectracraft_causal_lab::study9::{
    accumulate_carrier_phase, chamber_bloom_envelope, classify_excitation_family,
    dynamic_defizz_cutoff_hz, extract_organic_breathing_ratio, prior_for_family,
    recommended_vector_blend, upper_harmonic_confidence_gate, ExcitationFamily, InstrumentFamilyId,
    TensionSagModel, LAW22_CONSERVATIVE_BLEND_CEILING,
};
use spectracraft_causal_lab::vector_engine::{
    audit_seven_gates, synthesize_physical_test_note, BaseCleanHealMask, KendallGerzonEarlyAir,
    OrganicTailExtrapolator, VectorSonorityLayer,
};
use spectracraft_causal_lab::{
    inject_local_residual_delta, CausalMode, CoupledModalResonator, FormantBiquad,
    FourOntologySynth, ModalBodyConfig, ResidualDecision,
};

#[test]
fn nan_hardening_holds_across_public_module_apis() {
    // frontier: single NaN bin must not disable Rayleigh NR-erosion lockout.
    let mut eroded_floor = vec![-48.0; 100];
    for v in eroded_floor.iter_mut().rev().take(10) {
        *v = -10.0;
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

    let mut off_harmonic = vec![-46.0; 100];
    for v in off_harmonic.iter_mut().rev().take(10) {
        *v = -18.0;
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
        if step % 40 == 0 {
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

#[test]
fn study8_laws_15_to_17_hold_in_external_integration() -> Result<(), &'static str> {
    // Law 15: Self-supervised track model fitting & missing harmonic prediction
    let n_notes = 6;
    let max_m = 10;
    let obs_db = vec![vec![-18.0; max_m]; n_notes];
    let mut obs_mask = vec![vec![true; max_m]; n_notes];
    for row in obs_mask.iter_mut().take(n_notes) {
        row[2] = false;
        row[5] = false;
    }
    let f0s = [125.0, 140.0, 155.0, 175.0, 195.0, 220.0];
    let model = fit_physics_regularized_track_model(&obs_db, &obs_mask, &f0s, max_m)?;
    assert!(model.xp_plucking >= 0.10 && model.xp_plucking <= 0.40);
    let pred_m3 = predict_track_harmonic_level(&model, 1, 3, f0s[1], 0.0, max_m);
    assert!(pred_m3.is_finite() && pred_m3 < 5.0 && pred_m3 > -50.0);

    // Law 16: Upward-masking ceiling & delayed timbral bloom
    let mut bark_p = vec![1.0e-6; 24];
    bark_p[10] = 2.0e-3;
    bark_p[11] = 1.5e-3;
    let occ = occupied_articulation_bands(&bark_p);
    assert!(!occ.is_empty());
    let ceil = anti_mud_upward_masking_ceiling(freq_to_bark_idx(280.0), &occ, &bark_p);
    assert!(ceil.is_finite() && ceil > 0.0);
    let bloom_10ms = delayed_timbral_bloom_envelope(0.010, 0.006, 0.036, 1.0);
    let bloom_40ms = delayed_timbral_bloom_envelope(0.040, 0.006, 0.036, 1.0);
    assert!(bloom_10ms < bloom_40ms * 0.40);

    // Law 17: Inaudibility tier classification & stiff-string comb fallback
    assert_eq!(
        classify_inaudibility_tier(-12.0, false, false),
        InaudibilityTier::Tier1SubMaskingBuriedTrace
    );
    assert_eq!(
        classify_inaudibility_tier(0.0, true, false),
        InaudibilityTier::Tier2IsolatedHarmonicDropout
    );
    assert_eq!(
        classify_inaudibility_tier(10.0, false, true),
        InaudibilityTier::Tier3GlobalCutoffOrDestructiveDamage
    );
    let fb = fallback_physical_stiff_string_power(8, 130.0, 4.0e-5, 0.22, -16.0);
    assert!(fb.is_finite() && fb < -16.0);
    Ok(())
}

#[test]
fn study9_laws_20_to_22_hold_in_external_integration() -> Result<(), Box<dyn std::error::Error>> {
    let sag_model = TensionSagModel::new(24.59, 0.060, 110.0);
    let f_atk = sag_model.instantaneous_f0(0.002);
    let f_sus = sag_model.instantaneous_f0(0.500);
    assert!(f_atk > 111.0);
    assert!((f_sus - 110.0).abs() < 0.05);

    let phases = accumulate_carrier_phase(&[110.0; 128], 1, 44100.0);
    assert_eq!(phases.len(), 128);
    let g_clean = upper_harmonic_confidence_gate(8, 0.98);
    let g_wobble = upper_harmonic_confidence_gate(8, 0.50);
    assert!(g_clean > 0.25);
    assert!(g_wobble < 0.05);

    let anc = [0.10, 0.50, 20.0];
    let exp_s = [1.0, 1.0, 1.0];
    let ratios = extract_organic_breathing_ratio(&anc, &exp_s);
    assert_eq!(ratios.len(), 3);
    assert!((ratios[0] - 0.45).abs() < 1e-6);
    assert!((ratios[2] - 2.20).abs() < 1e-6);
    let b_early = chamber_bloom_envelope(1, 0.005);
    let b_late = chamber_bloom_envelope(1, 0.100);
    assert!(b_early < 0.65);
    assert!(b_late > 0.98);

    let guitar = classify_excitation_family(8.5, 1.2);
    let cello = classify_excitation_family(2.1, 1.5);
    let trumpet = classify_excitation_family(1.2, 0.35);
    assert_eq!(guitar, ExcitationFamily::PluckedWoodenCavity);
    assert_eq!(cello, ExcitationFamily::BowedWoodenPlate);
    assert_eq!(trumpet, ExcitationFamily::AirColumnReedBrass);
    assert_eq!(guitar.chest_slope_db_per_octave(), 13.5);

    let cut = dynamic_defizz_cutoff_hz(8, 90.0);
    assert!(cut < 1000.0);
    let blend_hi = recommended_vector_blend(320.0, ExcitationFamily::BowedWoodenPlate, false);
    assert_eq!(blend_hi, LAW22_CONSERVATIVE_BLEND_CEILING);
    let blend_lo = recommended_vector_blend(110.0, ExcitationFamily::PluckedWoodenCavity, false);
    assert_eq!(blend_lo, 0.85);

    assert_eq!(InstrumentFamilyId::ALL.len(), 5);
    assert!(
        (prior_for_family(InstrumentFamilyId::Strings).meyer_presence_formant_hz - 958.0).abs()
            < 1e-9
    );
    assert!(
        (prior_for_family(InstrumentFamilyId::Vocals).meyer_presence_formant_hz - 1300.0).abs()
            < 1e-9
    );

    Ok(())
}

#[test]
fn vector_engine_laws_18_to_24_integration() -> Result<(), Box<dyn std::error::Error>> {
    let fs = 44_100.0;
    let f0 = 110.0;
    // 1. Faraday mains comb & dynamic sub-f0 cleaner
    let mut raw = synthesize_physical_test_note(fs, f0, 1.5);
    for (i, v) in raw.iter_mut().enumerate() {
        let t = i as f64 / fs;
        *v += 0.0012 * (2.0 * std::f64::consts::PI * 60.0 * t).sin();
    }
    let mut cleaner = BaseCleanHealMask::from_auto_grid(&raw, f0, fs);
    assert_eq!(cleaner.detected_grid_hz, 60.0);
    let cleaned = cleaner.process_clean(&raw);
    assert_eq!(cleaned.len(), raw.len());

    // 2. Constructive full-range first-order vector layer
    let vec_layer = VectorSonorityLayer::new(fs);
    let v_mid = vec_layer.process_v_mid(&cleaned);
    assert_eq!(v_mid.len(), raw.len());

    // 3. Kendall/Gerzon 4-stage diffusive all-pass Mid/Side stereo air + loudness match
    let mut stereo_air = KendallGerzonEarlyAir::new(fs, 0.40);
    let v_side = stereo_air.process_side_coupled(&cleaned, &v_mid);
    assert_eq!(v_side.len(), raw.len());
    let (xh_m, vm_m, left, right, _scale) = stereo_air.encode_stereo_loudness_matched(
        &raw,
        &cleaned,
        &v_mid,
        &v_side,
        0.38,
        cleaned.len() / 2,
    );
    assert_eq!(left.len(), raw.len());
    assert_eq!(right.len(), raw.len());

    // Exact mono downmix: 0.5 * (L + R) == xh_m + 0.38 * vm_m
    for i in 0..xh_m.len() {
        let dm = 0.5 * (left[i] + right[i]);
        let target = xh_m[i] + 0.38 * vm_m[i];
        assert!((dm - target).abs() <= 1e-12);
    }

    // 4. Pre-knee organic tail extrapolator
    let tail_extrap = OrganicTailExtrapolator::new(f0, fs);
    let mut test_sig = raw.clone();
    let chop_at = (0.70 * fs) as usize;
    for v in test_sig.iter_mut().skip(chop_at) {
        *v = 0.0;
    }
    let healed = tail_extrap.heal_truncated_note(&test_sig);
    assert_eq!(healed.len(), raw.len());

    // 5. All seven mandatory perceptual QA gates (Section 16.1)
    let report = audit_seven_gates(&raw, &xh_m, &left, &right, &vm_m, f0, fs);
    assert!(report.gate1_tin_can_pass);
    assert!(report.gate2_smooth_shelf_pass);
    assert!(report.gate3_mono_compatibility_pass);
    assert!(report.gate4_click_continuity_pass);
    assert!(report.gate5_loudness_match_pass);
    assert!(report.gate6_mains_hum_pass);
    assert!(report.gate7_anti_sine_stream_fusion_pass);
    assert!(report.all_gates_passed);

    Ok(())
}

#[test]
fn community_benchmark_runs_in_native_rust() -> Result<(), Box<dyn std::error::Error>> {
    struct TempDirGuard(std::path::PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let guard = TempDirGuard(std::env::temp_dir().join(format!(
        "test-community-benchmark-rust-{}-{nanos}",
        std::process::id()
    )));
    let test_dir = guard.0.to_string_lossy().into_owned();
    let report = spectracraft_causal_lab::community_benchmark::run_community_benchmark(&test_dir)?;

    assert_eq!(report.discoveries.len(), 6);
    assert!(report.all_discoveries_passed);
    for d in &report.discoveries {
        assert!(d.passed);
        assert!(d.negative_control_flagged);
    }

    assert!(report.all_gates_passed);
    assert!(report.gates_report.gate1_tin_can_pass);
    assert!(report.gates_report.gate2_smooth_shelf_pass);
    assert!(report.gates_report.gate3_mono_compatibility_pass);
    assert!(report.gates_report.gate4_click_continuity_pass);
    assert!(report.gates_report.gate5_loudness_match_pass);
    assert!(report.gates_report.gate6_mains_hum_pass);
    assert!(report.gates_report.gate7_anti_sine_stream_fusion_pass);

    assert!(report.audition_wav_frames > 200_000);
    assert!(std::path::Path::new(&report.audition_wav_path).exists());
    assert!(std::path::Path::new(&report.certificate_json_path).exists());
    assert!(std::path::Path::new(&report.summary_md_path).exists());

    Ok(())
}

#[test]
fn adversarial_boundary_thresholds_laws_6_to_14() {
    use spectracraft_causal_lab::frontier::{convex_hull_gate, wrap_angle_rad};
    use spectracraft_causal_lab::study7::{
        allow_spectral_room_subtraction, detect_post_mic_room_dropout, is_pick_scrape_protected,
        plan_polyphonic_subtraction, room_thermodynamic_drop_bound_db_per_s, PolyphonyAction,
    };

    let mut freqs = Vec::with_capacity(18);
    for _ in 0..6 {
        freqs.extend_from_slice(&[350.0, 550.0, 840.0]);
    }
    let exp = [0.02, 0.05, 0.12, 0.25, 0.04, 0.18, 0.30, 0.09, 0.15];
    let fake_obs = [0.30, 0.01, 0.22, 0.02, 0.28, 0.01, 0.03, 0.29, 0.01];
    let prox = [0.05, 0.45, 0.62, 0.03];
    let exc = [0.01, 0.02, -0.01, 0.00];

    // 1. Law 11 all-NaN energy observations -> InsufficientContext
    let nan_obs = [f64::NAN; 9];
    assert_eq!(
        classify_body_tomography(&BodyTomographyInput {
            num_notes: 12,
            max_shimmer_energy: 0.30,
            shimmer_freqs_hz: &freqs,
            obs_energies: &nan_obs,
            lorentz_expected: &exp,
            string_decay_excess: &exc,
            resonance_proximities: &prox,
        }),
        TomographyVerdict::InsufficientContext
    );

    // 2. Law 11 partial NaN pair still classifies valid remainder + note boundary 7 vs 8
    let mut partial_nan_obs = fake_obs;
    partial_nan_obs[0] = f64::NAN;
    assert_eq!(
        classify_body_tomography(&BodyTomographyInput {
            num_notes: 12,
            max_shimmer_energy: 0.30,
            shimmer_freqs_hz: &freqs,
            obs_energies: &partial_nan_obs,
            lorentz_expected: &exp,
            string_decay_excess: &exc,
            resonance_proximities: &prox,
        }),
        TomographyVerdict::ArtificialShimmerDetected
    );
    assert_eq!(
        classify_body_tomography(&BodyTomographyInput {
            num_notes: 7,
            max_shimmer_energy: 0.30,
            shimmer_freqs_hz: &freqs,
            obs_energies: &fake_obs,
            lorentz_expected: &exp,
            string_decay_excess: &exc,
            resonance_proximities: &prox,
        }),
        TomographyVerdict::InsufficientContext
    );
    assert_eq!(
        classify_body_tomography(&BodyTomographyInput {
            num_notes: 8,
            max_shimmer_energy: 0.30,
            shimmer_freqs_hz: &freqs,
            obs_energies: &fake_obs,
            lorentz_expected: &exp,
            string_decay_excess: &exc,
            resonance_proximities: &prox,
        }),
        TomographyVerdict::ArtificialShimmerDetected
    );

    // 3. Law 12 room dropout NaN immunity, short/zero/NaN hop guards & K=11 vs 12 gate
    let mut room_clean: Vec<f64> = (0..60).map(|i| -20.0 - 0.12 * (i as f64)).collect();
    room_clean[25] = f64::NAN;
    let mut room_drop = room_clean.clone();
    for slot in room_drop.iter_mut().take(34).skip(30) {
        *slot -= 18.0;
    }
    assert!(!detect_post_mic_room_dropout(&room_clean, 0.008, 0.5));
    assert!(detect_post_mic_room_dropout(&room_drop, 0.008, 0.5));
    assert!(!detect_post_mic_room_dropout(&[-20.0; 10], 0.008, 0.5));
    assert!(!detect_post_mic_room_dropout(&room_drop, 0.0, 0.5));
    assert!(!detect_post_mic_room_dropout(&room_drop, f64::NAN, 0.5));
    assert_eq!(
        room_thermodynamic_drop_bound_db_per_s(0.01),
        room_thermodynamic_drop_bound_db_per_s(0.15)
    );
    assert_eq!(
        room_thermodynamic_drop_bound_db_per_s(9.0),
        room_thermodynamic_drop_bound_db_per_s(2.50)
    );
    assert!(!allow_spectral_room_subtraction(11));
    assert!(allow_spectral_room_subtraction(12));

    // 4. Law 13 onset lead boundary (59 ms abstains, 60 ms subtracts) & Law 14 pick-scrape window
    assert_eq!(
        plan_polyphonic_subtraction(0.059),
        PolyphonyAction::AbstainSimultaneousCollision
    );
    assert_eq!(
        plan_polyphonic_subtraction(0.060),
        PolyphonyAction::SubtractComplexState
    );
    assert!(is_pick_scrape_protected(0.045));
    assert!(!is_pick_scrape_protected(0.046));
    assert!(!is_pick_scrape_protected(-0.001));

    // 5. Law 10 m_max == 0 guard and +/-PI angle wrap continuity
    assert_eq!(convex_hull_gate(5, 0), 1.0);
    let pi = std::f64::consts::PI;
    assert!((wrap_angle_rad(pi + 0.25) - (-pi + 0.25)).abs() < 1.0e-12);
    assert!((wrap_angle_rad(-pi - 0.25) - (pi - 0.25)).abs() < 1.0e-12);
}

#[test]
fn deterministic_1000_trial_property_and_monte_carlo_invariants() -> Result<(), &'static str> {
    use spectracraft_causal_lab::frontier::{convex_hull_gate, wrap_angle_rad};
    use spectracraft_causal_lab::study7::lorentzian_admittance;
    use spectracraft_causal_lab::{partial_shrinkage_beta, sinc};

    fn next_u64(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn uniform(state: &mut u64, lo: f64, hi: f64) -> f64 {
        let u = ((next_u64(state) >> 11) as f64) * (1.0 / ((1_u64 << 53) as f64));
        lo + (hi - lo) * u
    }

    let mut seed = 20_261_223_u64;
    let pi = std::f64::consts::PI;

    // 1. 200 trials: angle-wrapping idempotency & [-pi, pi] range
    for _ in 0..200 {
        let a = uniform(&mut seed, -1000.0, 1000.0);
        let w1 = wrap_angle_rad(a);
        let w2 = wrap_angle_rad(w1);
        assert!((-pi..=pi).contains(&w1));
        assert!((w1 - w2).abs() < 1.0e-12);
    }

    // 2. 200 trials: Empirical-Bayes shrinkage beta bounds & zero-variance safety
    for _ in 0..200 {
        let bmax = uniform(&mut seed, -1.0, 2.0);
        let w = uniform(&mut seed, -0.5, 1.5);
        let p = uniform(&mut seed, -0.5, 1.5);
        let vo = uniform(&mut seed, -1.0, 50.0);
        let vp = uniform(&mut seed, -1.0, 50.0);
        let b = partial_shrinkage_beta(bmax, w, p, vo, vp);
        assert!(b.is_finite() && (0.0..=0.65).contains(&b));
    }
    assert_eq!(partial_shrinkage_beta(0.5, 1.0, 1.0, 0.0, 0.0), 0.0);

    // 3. 150 trials: convex-hull gate monotonic non-increasing for m >= m_max
    for _ in 0..150 {
        let m_max = ((next_u64(&mut seed) % 8) as usize) + 1;
        let mut prev = convex_hull_gate(m_max, m_max);
        assert!((prev - 1.0).abs() <= 1.0e-15);
        for m in (m_max + 1)..(m_max + 12) {
            let cur = convex_hull_gate(m, m_max);
            assert!(cur > 0.0 && cur <= prev + 1.0e-15);
            prev = cur;
        }
    }

    // 4. 150 trials: Lorentzian admittance [0, 1] bounds & resonance peak identity
    for _ in 0..150 {
        let f0 = uniform(&mut seed, 50.0, 4000.0);
        let bw = uniform(&mut seed, 1.0, 200.0);
        let f = uniform(&mut seed, 0.0, 8000.0);
        let val = lorentzian_admittance(f, f0, bw);
        let peak = lorentzian_admittance(f0, f0, bw);
        assert!((0.0..=1.0).contains(&val));
        assert!((peak - 1.0).abs() <= 1.0e-15);
    }

    // 5. 150 trials: NaN/Inf resilience on smooth_energy_window & audit_neural_phase_smear
    for _ in 0..150 {
        let mut arr = [0.0_f64; 12];
        for slot in &mut arr {
            *slot = uniform(&mut seed, 0.1, 2.0);
        }
        arr[(next_u64(&mut seed) % 12) as usize] = f64::NAN;
        arr[(next_u64(&mut seed) % 12) as usize] = f64::INFINITY;
        let mut sm = [0.0_f64; 12];
        smooth_energy_window(&arr, &mut sm, 2);
        assert!(sm.iter().all(|x| x.is_finite() && *x >= 0.0));

        let smear = [
            f64::NAN,
            uniform(&mut seed, 0.15, 0.45),
            uniform(&mut seed, 0.15, 0.45),
            uniform(&mut seed, 0.15, 0.45),
        ];
        assert!(audit_neural_phase_smear(&smear));
    }
    assert!(!audit_neural_phase_smear(&[f64::NAN, f64::INFINITY]));

    // 6. 150 trials x 200 steps: CoupledModalResonator Sherman-Morrison free-decay passivity
    let rates = [16_000.0_f64, 22_050.0, 44_100.0, 48_000.0];
    for _ in 0..150 {
        let fs = rates[(next_u64(&mut seed) % 4) as usize];
        let k_c = uniform(&mut seed, 0.0, 25_000.0);
        let d_c = uniform(&mut seed, 0.0, 5.0);
        let body_a = ModalBodyConfig {
            mass: (0..3).map(|_| uniform(&mut seed, 0.4, 2.5)).collect(),
            omega: (0..3)
                .map(|_| 2.0 * pi * uniform(&mut seed, 90.0, 2200.0))
                .collect(),
            alpha: (0..3).map(|_| uniform(&mut seed, 0.05, 4.0)).collect(),
            psi_couple: (0..3).map(|_| uniform(&mut seed, 0.05, 0.8)).collect(),
            psi_pickup: vec![0.5, 0.3, 0.2],
        };
        let body_b = ModalBodyConfig {
            mass: (0..2).map(|_| uniform(&mut seed, 0.4, 2.5)).collect(),
            omega: (0..2)
                .map(|_| 2.0 * pi * uniform(&mut seed, 90.0, 2200.0))
                .collect(),
            alpha: (0..2).map(|_| uniform(&mut seed, 0.05, 4.0)).collect(),
            psi_couple: (0..2).map(|_| uniform(&mut seed, 0.05, 0.8)).collect(),
            psi_pickup: vec![0.4, 0.4],
        };
        let mut res = CoupledModalResonator::new(fs, &body_a, &body_b, k_c, d_c)?;
        res.excite_body_a_displacement(&[0.012, -0.007, 0.004]);
        let mut e_prev = res.total_energy();
        let zero_ext = [0.0_f64; 3];
        for _ in 0..200 {
            let y = res.step_sample(&zero_ext, 1.0, 1.0);
            assert!(y.is_finite());
            let e_now = res.total_energy();
            assert!(e_now.is_finite());
            if e_prev > 1.0e-18 {
                let rel = (e_now - e_prev) / e_prev;
                assert!(rel <= 1.0e-11);
            }
            e_prev = e_now;
        }
    }

    assert!((sinc(0.0) - 1.0).abs() < 1.0e-15);
    assert!((sinc(0.37) - sinc(-0.37)).abs() < 1.0e-15);
    Ok(())
}
