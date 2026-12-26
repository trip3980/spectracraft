//! Zero-dependency CLI runner for the isolated Track B Causal Lab.
//!
//! Subcommands:
//!   verify [--out PATH.json]            Run deterministic checks across Laws 1-14.
//!   render-four-ontology --out PATH.wav Render 4-regime FourOntologySynth 16-bit PCM WAV.
//!
//! Zero `.unwrap()` / `.expect()`, zero `unsafe`, zero external crates.

use std::env;
use std::f64::consts::PI;
use std::fs;
use std::io::Write;
use std::process::ExitCode;

use spectracraft_causal_lab::auditor::{
    classify_auditor_features, extract_auditor_features, AuditorVerdict,
};
use spectracraft_causal_lab::disentangle::{
    fused_precision_weights, joint_disentangle_fixed_pickup, log_pickup_comb_db, log_pluck_comb_db,
};
use spectracraft_causal_lab::frontier::{
    audit_complex_phasor, classify_rayleigh_nr_regime, convex_hull_gate, Complex, NrRegime,
    PhasorAuditVerdict, RAYLEIGH_P98_P50_GAP_DB,
};
use spectracraft_causal_lab::passivity::{
    audit_coupled_energy_passivity, forward_euler_amplification_sq, EnergyAuditVerdict,
    DEFAULT_ENERGY_JUMP_THRESH,
};
use spectracraft_causal_lab::pipeline::{
    evaluate_full_laws_6_to_14, AcousticContext, FullPipelineAction, FullPipelineInput,
    PipelineInput,
};
use spectracraft_causal_lab::study7::{
    allow_spectral_room_subtraction, audit_neural_phase_smear, classify_body_tomography,
    detect_post_mic_room_dropout, is_pick_scrape_protected, plan_polyphonic_subtraction,
    BodyTomographyInput, PolyphonyAction, TomographyVerdict,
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
    TensionSagModel,
};
use spectracraft_causal_lab::vector_engine::{
    audit_seven_gates, synthesize_physical_test_note, BaseCleanHealMask, KendallGerzonEarlyAir,
    OrganicTailExtrapolator, VectorSonorityLayer,
};
use spectracraft_causal_lab::{CausalMode, FourOntologySynth};

fn beating_phasor(n: usize) -> Vec<Complex> {
    let dt = 0.008;
    (0..n)
        .map(|i| {
            let t = i as f64 * dt;
            let a = (-0.9 * t).exp();
            let b = 0.85 * (-0.95 * t).exp();
            let w = 2.0 * PI * 3.5 * t + 0.5;
            Complex::new(a + b * w.cos(), b * w.sin())
        })
        .collect()
}

fn check_m2_auditor() -> bool {
    let n_modes = 4;
    let n_frames = 200;
    let dt = 0.005;
    let mut vibrato = vec![0.0; n_modes * n_frames];
    let mut repeated = vec![0.0; n_modes * n_frames];
    for m in 0..n_modes {
        for t in 0..n_frames {
            let s = t as f64 * dt;
            let phase = 2.0 * PI * 3.5 * s + 0.1 * m as f64;
            vibrato[m * n_frames + t] = -2.0 * s + 3.0 * phase.sin();
            let glitch = if t % 35 == 10 || t % 35 == 11 {
                -14.0
            } else {
                0.0
            };
            repeated[m * n_frames + t] = -2.0 * s + glitch;
        }
    }
    let fv = extract_auditor_features(&vibrato, n_modes, n_frames, -35.0, 5.0);
    let fr = extract_auditor_features(&repeated, n_modes, n_frames, -35.0, 5.0);
    classify_auditor_features(fv, 0.01, 5.0, 0.90) == AuditorVerdict::IntentionalPulsation
        && classify_auditor_features(fr, 0.01, 5.0, 0.90)
            == AuditorVerdict::RepeatedArtificialDefect
}

fn check_disentangle_and_fusion() -> bool {
    let n_modes = 10;
    let true_xu = 0.17;
    let true_xps = [0.09, 0.21, 0.31, 0.42];
    let mut obs = Vec::with_capacity(true_xps.len() * n_modes);
    for (k, &xp) in true_xps.iter().enumerate() {
        let a0 = -3.0 + k as f64 * 1.5;
        for m in 1..=n_modes {
            obs.push(
                a0 + log_pluck_comb_db(m, xp, 0.012, 1.0e-4)
                    + log_pickup_comb_db(m, true_xu, 0.015, 1.0e-4),
            );
        }
    }
    let weights = vec![1.0; obs.len()];
    let grid: Vec<f64> = (5..=45).map(|i| i as f64 * 0.01).collect();
    let Some(est) = joint_disentangle_fixed_pickup(
        &obs,
        &weights,
        true_xps.len(),
        n_modes,
        0.012,
        0.015,
        &grid,
        &grid,
        2.5,
    ) else {
        return false;
    };
    let (ls, lm) = fused_precision_weights(10.0, 90.0, 1.0);
    (est.x_u_hat - true_xu).abs() <= 0.02 && lm > ls
}

fn check_laws_8_9_10_and_passivity() -> bool {
    let beat = beating_phasor(120);
    let drops = vec![0.0; 120];
    let l8 = audit_complex_phasor(&beat, &drops, 0.0, 0.0) == PhasorAuditVerdict::CleanOrPhysical;
    let exact = 10.0 * ((1.0_f64 - 0.98).ln() / (1.0_f64 - 0.50).ln()).log10();
    let nr_locked = classify_rayleigh_nr_regime(21.4, 9.0) == NrRegime::SpectralGateNrErosion;
    let l9 = (exact - RAYLEIGH_P98_P50_GAP_DB).abs() < 1.0e-12 && nr_locked;
    let l10 = convex_hull_gate(16, 2) < 0.002 && (convex_hull_gate(2, 2) - 1.0).abs() < 1.0e-12;
    let amp_sq = forward_euler_amplification_sq(4.0, 2.0 * PI * 4_200.0, 1.0 / 22_050.0);
    let euler_unstable = amp_sq > 1.0001;
    let passive_e: Vec<f64> = (0..32).map(|i| (-0.04 * i as f64).exp()).collect();
    let (vp, _) = audit_coupled_energy_passivity(&passive_e, DEFAULT_ENERGY_JUMP_THRESH);
    l8 && l9 && l10 && euler_unstable && vp == EnergyAuditVerdict::PassiveCoupledExchange
}

fn check_full_laws_6_to_14_and_nan_guards() -> bool {
    let mut nr_bins = [
        -48.0, -47.0, -46.0, -45.0, -44.0, -43.0, -42.0, -41.0, -14.0, -10.0,
    ];
    let phasor = beating_phasor(48);
    let drops = vec![0.0; 48];
    let passive_e: Vec<f64> = (0..32).map(|i| (-0.04 * i as f64).exp()).collect();
    let phys = vec![-12.0; 24];
    let mode = CausalMode::KnownInstrumentRestoration {
        instrument_id: "guitar",
    };

    let mut freqs = Vec::with_capacity(18);
    for _ in 0..6 {
        freqs.push(350.0);
        freqs.push(550.0);
        freqs.push(840.0);
    }
    let exp = [0.02, 0.05, 0.12, 0.25, 0.04, 0.18, 0.30, 0.09, 0.15];
    let fake_obs = [0.30, 0.01, 0.22, 0.02, 0.28, 0.01, 0.03, 0.29, 0.01];
    let prox = [0.05, 0.45, 0.62, 0.03];
    let exc = [0.01, 0.02, -0.01, 0.00];
    let tomo = BodyTomographyInput {
        num_notes: 12,
        max_shimmer_energy: 0.30,
        shimmer_freqs_hz: &freqs,
        obs_energies: &fake_obs,
        lorentz_expected: &exp,
        string_decay_excess: &exc,
        resonance_proximities: &prox,
    };
    let lockout = evaluate_full_laws_6_to_14(FullPipelineInput {
        context: AcousticContext::MultiNotePhrase { num_notes: 12 },
        single_note: PipelineInput {
            mode: &mode,
            off_harmonic_db: &mut nr_bins,
            ridge_score: 9.5,
            phasor: &phasor,
            drop_db: &drops,
            vib_cents_std: 0.0,
            fm_am_corr: 0.0,
            energy_post_onset: &passive_e,
            energy_jump_thresh: DEFAULT_ENERGY_JUMP_THRESH,
            is_periodic_anomaly: false,
            is_coupled_body_resonance: false,
            obs_db: &phys,
            phys_db: &phys,
            target_mode: 4,
            m_max_anchor: 8,
            sigma0_hat: 1.8,
            sigma1_hat: 0.05,
            alpha_prior: 2.3,
        },
        room_broadband_db: &[],
        dtft_phase_roughness: &[],
        tomography: Some(&tomo),
    });

    let nan_obs = [f64::NAN; 9];
    let nan_tomo = classify_body_tomography(&BodyTomographyInput {
        num_notes: 12,
        max_shimmer_energy: 0.30,
        shimmer_freqs_hz: &freqs,
        obs_energies: &nan_obs,
        lorentz_expected: &exp,
        string_decay_excess: &exc,
        resonance_proximities: &prox,
    }) == TomographyVerdict::InsufficientContext;

    let mut room = vec![-20.0_f64; 60];
    for (i, v) in room.iter_mut().enumerate() {
        *v -= (i as f64) * 0.12;
    }
    room[25] = f64::NAN;
    let room_no_dropout = !detect_post_mic_room_dropout(&room, 0.008, 0.5);
    let room_nan_safe = room_no_dropout
        && !allow_spectral_room_subtraction(4)
        && allow_spectral_room_subtraction(12);

    lockout.tomography_verdict == Some(TomographyVerdict::ArtificialShimmerDetected)
        && lockout.action == FullPipelineAction::ModalInpaintDeficitOnly
        && nan_tomo
        && room_nan_safe
        && plan_polyphonic_subtraction(0.18) == PolyphonyAction::SubtractComplexState
        && plan_polyphonic_subtraction(0.0) == PolyphonyAction::AbstainSimultaneousCollision
        && is_pick_scrape_protected(0.025)
        && !is_pick_scrape_protected(0.060)
        && audit_neural_phase_smear(&[0.20, 0.24, 0.26])
}

fn check_study8_laws_15_to_17() -> bool {
    let n_notes = 6;
    let max_m = 10;
    let obs = vec![vec![-20.0; max_m]; n_notes];
    let mut mask = vec![vec![true; max_m]; n_notes];
    for row in mask.iter_mut().take(n_notes) {
        row[2] = false;
        row[6] = false;
    }
    let f0s = [130.0, 146.0, 164.0, 174.0, 196.0, 220.0];
    let Ok(model) = fit_physics_regularized_track_model(&obs, &mask, &f0s, max_m) else {
        return false;
    };
    let pred = predict_track_harmonic_level(&model, 0, 3, 130.0, 0.0, max_m);
    let l15_ok = model.xp_plucking >= 0.10 && model.xp_plucking <= 0.40 && pred.is_finite();

    let mut bark_p = vec![1.0e-6; 24];
    bark_p[10] = 1.0e-3;
    let occ = occupied_articulation_bands(&bark_p);
    let ceil = anti_mud_upward_masking_ceiling(freq_to_bark_idx(300.0), &occ, &bark_p);
    let snap = delayed_timbral_bloom_envelope(0.010, 0.006, 0.036, 1.0);
    let peak = delayed_timbral_bloom_envelope(0.040, 0.006, 0.036, 1.0);
    let l16_ok = ceil.is_finite() && snap < peak * 0.40;

    let t1 = classify_inaudibility_tier(-10.0, false, false);
    let t3 = classify_inaudibility_tier(5.0, false, true);
    let fb = fallback_physical_stiff_string_power(6, 140.0, 3.8e-5, 0.22, -18.0);
    let l17_ok = t1 == InaudibilityTier::Tier1SubMaskingBuriedTrace
        && t3 == InaudibilityTier::Tier3GlobalCutoffOrDestructiveDamage
        && fb.is_finite()
        && fb < -18.0;

    l15_ok && l16_ok && l17_ok
}

fn check_study9_laws_20_to_22() -> bool {
    let sag_model = TensionSagModel::new(24.59, 0.060, 110.0);
    let f_atk = sag_model.instantaneous_f0(0.002);
    let f_sus = sag_model.instantaneous_f0(0.500);
    let l20_sag_ok = f_atk > 111.0 && (f_sus - 110.0).abs() < 0.05;

    let phases = accumulate_carrier_phase(&[110.0; 64], 1, 44100.0);
    let g_clean = upper_harmonic_confidence_gate(8, 0.98);
    let g_wobble = upper_harmonic_confidence_gate(8, 0.50);
    let l20_gate_ok = phases.len() == 64 && g_clean > 0.25 && g_wobble < 0.05;

    let anc = [0.10, 0.50, 20.0];
    let exp_s = [1.0, 1.0, 1.0];
    let ratios = extract_organic_breathing_ratio(&anc, &exp_s);
    let b_early = chamber_bloom_envelope(1, 0.005);
    let b_late = chamber_bloom_envelope(1, 0.100);
    let l21_ok = ratios.len() == 3
        && (ratios[0] - 0.45).abs() < 1e-6
        && (ratios[2] - 2.20).abs() < 1e-6
        && b_early < 0.65
        && b_late > 0.98;

    let guitar = classify_excitation_family(8.5, 1.2);
    let cello = classify_excitation_family(2.1, 1.5);
    let trumpet = classify_excitation_family(1.2, 0.35);
    let cut = dynamic_defizz_cutoff_hz(8, 90.0);
    let blend_hi = recommended_vector_blend(320.0, ExcitationFamily::BowedWoodenPlate, false);
    let blend_lo = recommended_vector_blend(110.0, ExcitationFamily::PluckedWoodenCavity, false);
    let priors_ok = InstrumentFamilyId::ALL
        .iter()
        .all(|&fam| prior_for_family(fam).meyer_presence_formant_hz >= 900.0);
    let l22_ok = guitar == ExcitationFamily::PluckedWoodenCavity
        && cello == ExcitationFamily::BowedWoodenPlate
        && trumpet == ExcitationFamily::AirColumnReedBrass
        && cut < 1000.0
        && (blend_hi - 0.35).abs() < 1e-6
        && (blend_lo - 0.85).abs() < 1e-6
        && priors_ok;

    l20_sag_ok && l20_gate_ok && l21_ok && l22_ok
}

fn check_vector_engine_laws_18_to_24() -> bool {
    let fs = 44_100.0;
    let f0 = 110.0;
    let mut raw = synthesize_physical_test_note(fs, f0, 1.5);
    for (i, slot) in raw.iter_mut().enumerate() {
        let t = i as f64 / fs;
        *slot += 0.0012 * (2.0 * PI * 60.0 * t).sin();
    }
    let mut cleaner = BaseCleanHealMask::from_auto_grid(&raw, f0, fs);
    let cleaned = cleaner.process_clean(&raw);

    let vec_layer = VectorSonorityLayer::new(fs);
    let v_mid = vec_layer.process_v_mid(&cleaned);

    let mut stereo_air = KendallGerzonEarlyAir::new(fs, 0.40);
    let v_side = stereo_air.process_side_coupled(&cleaned, &v_mid);
    let (xh_m, vm_m, left, right, _scale) = stereo_air.encode_stereo_loudness_matched(
        &raw,
        &cleaned,
        &v_mid,
        &v_side,
        0.38,
        cleaned.len() / 2,
    );

    let mut mono_ok = true;
    for i in 0..xh_m.len() {
        let dm = 0.5 * (left[i] + right[i]);
        let target = xh_m[i] + 0.38 * vm_m[i];
        if (dm - target).abs() > 1e-12 {
            mono_ok = false;
            break;
        }
    }

    let tail_extrap = OrganicTailExtrapolator::new(f0, fs);
    let mut chopped = raw.clone();
    let chop_at = (0.70 * fs) as usize;
    for slot in chopped.iter_mut().skip(chop_at) {
        *slot = 0.0;
    }
    let healed = tail_extrap.heal_truncated_note(&chopped);

    let report = audit_seven_gates(&raw, &xh_m, &left, &right, &vm_m, f0, fs);

    mono_ok
        && cleaned.len() == raw.len()
        && v_mid.len() == raw.len()
        && healed.len() == raw.len()
        && report.all_gates_passed
}

fn render_four_ontology_wav(out_path: &str) -> Result<usize, String> {
    let sr_hz: u32 = 48_000;
    let regime_len: usize = 24_000; // 0.5 s per regime -> 2.0 s total
    let total_len = regime_len * 4;
    let mut synth = FourOntologySynth::new(sr_hz as f64, 130.81, 4_000.0, 2.0)
        .map_err(|e| format!("synth init failed: {e}"))?;
    let mut samples = Vec::with_capacity(total_len);
    for i in 0..total_len {
        if i == 0 {
            synth
                .set_coupling(0.0, 0.5)
                .map_err(|e| format!("set_coupling regime 0 failed: {e}"))?;
            synth.set_formants(520.0, 1450.0);
            synth.strike_hammer(1.8);
        } else if i == regime_len {
            synth
                .set_coupling(4_500.0, 1.5)
                .map_err(|e| format!("set_coupling regime 1 failed: {e}"))?;
            synth.set_formants(730.0, 1090.0);
            synth.strike_hammer(1.5);
        } else if i == regime_len * 2 {
            synth
                .set_coupling(18_000.0, 1.0)
                .map_err(|e| format!("set_coupling regime 2 failed: {e}"))?;
            synth.set_formants(270.0, 2290.0);
            synth.strike_hammer(1.6);
        } else if i == regime_len * 3 {
            synth
                .set_coupling(12_000.0, 0.8)
                .map_err(|e| format!("set_coupling regime 3 failed: {e}"))?;
            synth.set_formants(300.0, 870.0);
        }
        let (dry, shaped) = synth.step_sample(
            if i >= regime_len * 3 { 0.0 } else { 0.85 },
            if i < regime_len { 0.0 } else { 0.65 },
            if i < regime_len * 2 { 0.15 } else { 0.55 },
        );
        let s = if i < regime_len * 2 { dry } else { shaped };
        if !s.is_finite() {
            return Err("non-finite sample generated".to_string());
        }
        samples.push(s);
    }
    let peak = samples.iter().fold(0.0_f64, |acc, &v| acc.max(v.abs()));
    let gain = if peak > 1.0e-12 { 0.85 / peak } else { 1.0 };

    let data_bytes = (total_len * 2) as u32;
    let riff_size = 36 + data_bytes;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1_u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sr_hz.to_le_bytes());
    wav.extend_from_slice(&(sr_hz * 2).to_le_bytes()); // byte rate
    wav.extend_from_slice(&2_u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16_u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in &samples {
        let clamped = (s * gain).clamp(-1.0, 1.0);
        let pcm = (clamped * 32_767.0).round() as i16;
        wav.extend_from_slice(&pcm.to_le_bytes());
    }
    if let Some(parent) = std::path::Path::new(out_path).parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
        }
    }
    let mut f = fs::File::create(out_path).map_err(|e| format!("create failed: {e}"))?;
    f.write_all(&wav)
        .map_err(|e| format!("write failed: {e}"))?;
    Ok(wav.len())
}

fn finite_json_f64(v: f64) -> f64 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

fn parse_cli_flags(
    args: &[String],
    allow_out: bool,
    allow_out_dir: bool,
) -> Result<(Option<String>, Option<String>), String> {
    let mut out_arg: Option<String> = None;
    let mut out_dir_arg: Option<String> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--out" if allow_out => {
                let Some(val) = args.get(i + 1) else {
                    return Err("missing path value after --out".to_string());
                };
                if val.starts_with("--") {
                    return Err(format!("missing path value after --out (got flag '{val}')"));
                }
                out_arg = Some(val.clone());
                i += 2;
            }
            "--out-dir" if allow_out_dir => {
                let Some(val) = args.get(i + 1) else {
                    return Err("missing directory value after --out-dir".to_string());
                };
                if val.starts_with("--") {
                    return Err(format!(
                        "missing directory value after --out-dir (got flag '{val}')"
                    ));
                }
                out_dir_arg = Some(val.clone());
                i += 2;
            }
            other => {
                return Err(format!("unknown or unsupported CLI flag: '{other}'"));
            }
        }
    }
    Ok((out_arg, out_dir_arg))
}

fn write_text_output(path: Option<&str>, content: &str) -> Result<(), String> {
    if let Some(p) = path {
        if let Some(parent) = std::path::Path::new(p).parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
            }
        }
        fs::write(p, content).map_err(|e| format!("write failed: {e}"))?;
    } else {
        print!("{content}");
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        eprintln!(
            "usage: causal-lab-cli <verify|render-four-ontology|audit-vector-layer|\
             community-benchmark> [--out PATH] [--out-dir DIR]"
        );
        return ExitCode::from(2);
    };

    match cmd {
        "verify" => {
            let (out_arg, _) = match parse_cli_flags(&args[1..], true, false) {
                Ok(parsed) => parsed,
                Err(err) => {
                    eprintln!("{err}");
                    return ExitCode::from(2);
                }
            };
            let m2 = check_m2_auditor();
            let dis = check_disentangle_and_fusion();
            let l8_10 = check_laws_8_9_10_and_passivity();
            let full = check_full_laws_6_to_14_and_nan_guards();
            let s8 = check_study8_laws_15_to_17();
            let s9 = check_study9_laws_20_to_22();
            let v_eng = check_vector_engine_laws_18_to_24();
            let all_ok = m2 && dis && l8_10 && full && s8 && s9 && v_eng;
            let status = if all_ok { "PASS" } else { "FAIL" };
            let report = format!(
                "{{\n  \"status\": \"{status}\",\n  \"m2_auditor\": {m2},\n  \
                 \"disentangle_and_fusion\": {dis},\n  \
                 \"laws_8_9_10_and_passivity\": {l8_10},\n  \
                 \"full_laws_6_to_14_and_nan_guards\": {full},\n  \
                 \"study8_laws_15_to_17\": {s8},\n  \
                 \"study9_laws_20_to_22\": {s9},\n  \
                 \"vector_engine_laws_18_to_24\": {v_eng}\n}}\n"
            );
            if let Err(err) = write_text_output(out_arg.as_deref(), &report) {
                eprintln!("{err}");
                return ExitCode::from(1);
            }
            if all_ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "audit-vector-layer" => {
            let (out_arg, _) = match parse_cli_flags(&args[1..], true, false) {
                Ok(parsed) => parsed,
                Err(err) => {
                    eprintln!("{err}");
                    return ExitCode::from(2);
                }
            };
            let fs = 44_100.0;
            let f0 = 110.0;
            let mut raw = synthesize_physical_test_note(fs, f0, 1.5);
            for (i, v) in raw.iter_mut().enumerate() {
                let t = i as f64 / fs;
                *v += 0.0012 * (2.0 * PI * 60.0 * t).sin();
            }
            let mut cleaner = BaseCleanHealMask::from_auto_grid(&raw, f0, fs);
            let cleaned = cleaner.process_clean(&raw);
            let vec_layer = VectorSonorityLayer::new(fs);
            let v_mid = vec_layer.process_v_mid(&cleaned);
            let mut stereo_air = KendallGerzonEarlyAir::new(fs, 0.40);
            let v_side = stereo_air.process_side_coupled(&cleaned, &v_mid);
            let (xh_m, vm_m, left, right, _scale) = stereo_air.encode_stereo_loudness_matched(
                &raw,
                &cleaned,
                &v_mid,
                &v_side,
                0.38,
                cleaned.len() / 2,
            );
            let report = audit_seven_gates(&raw, &xh_m, &left, &right, &vm_m, f0, fs);
            let json = format!(
                "{{\n  \"gate1_tin_can\": {},\n  \"gate1_margin_db\": {:.4},\n  \
                 \"gate2_smooth_shelf\": {},\n  \"gate2_max_prominence_db\": {:.4},\n  \
                 \"gate3_mono_compatibility\": {},\n  \"gate3_max_downmix_error\": {:.3e},\n  \
                 \"gate3_correlation\": {:.6},\n  \"gate4_click_continuity\": {},\n  \
                 \"gate4_final_tail_rms_dbfs\": {:.4},\n  \"gate5_loudness_match\": {},\n  \
                 \"gate5_body_delta_db\": {:.6},\n  \"gate6_mains_hum\": {},\n  \
                 \"gate6_max_hum_dbfs\": {:.4},\n  \"gate7_anti_sine_stream_fusion\": {},\n  \
                 \"gate7_overtone_ratio_db\": {:.4},\n  \
                 \"gate7_pitch_relaxation_cents\": {:.4},\n  \"all_gates_passed\": {}\n}}\n",
                report.gate1_tin_can_pass,
                finite_json_f64(report.gate1_margin_db),
                report.gate2_smooth_shelf_pass,
                finite_json_f64(report.gate2_max_prominence_db),
                report.gate3_mono_compatibility_pass,
                finite_json_f64(report.gate3_max_downmix_error),
                finite_json_f64(report.gate3_correlation),
                report.gate4_click_continuity_pass,
                finite_json_f64(report.gate4_final_tail_rms_dbfs),
                report.gate5_loudness_match_pass,
                finite_json_f64(report.gate5_body_delta_db),
                report.gate6_mains_hum_pass,
                finite_json_f64(report.gate6_max_hum_dbfs),
                report.gate7_anti_sine_stream_fusion_pass,
                finite_json_f64(report.gate7_overtone_ratio_db),
                finite_json_f64(report.gate7_pitch_relaxation_cents),
                report.all_gates_passed,
            );
            if let Err(err) = write_text_output(out_arg.as_deref(), &json) {
                eprintln!("{err}");
                return ExitCode::from(1);
            }
            if report.all_gates_passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "render-four-ontology" => {
            let (out_arg, _) = match parse_cli_flags(&args[1..], true, false) {
                Ok(parsed) => parsed,
                Err(err) => {
                    eprintln!("{err}");
                    return ExitCode::from(2);
                }
            };
            let Some(wav_path) = out_arg.as_deref() else {
                eprintln!("render-four-ontology requires --out PATH.wav");
                return ExitCode::from(2);
            };
            match render_four_ontology_wav(wav_path) {
                Ok(n_bytes) => {
                    println!("wrote {wav_path} ({n_bytes} bytes)");
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::from(1)
                }
            }
        }
        "community-benchmark" => {
            let (_, out_dir_arg) = match parse_cli_flags(&args[1..], false, true) {
                Ok(parsed) => parsed,
                Err(err) => {
                    eprintln!("{err}");
                    return ExitCode::from(2);
                }
            };
            let out_dir = match out_dir_arg {
                Some(dir) => dir,
                None => "./community-showcase-out".to_string(),
            };
            println!("SpectraCraft Native Rust Community Benchmark Harness");
            println!("Out directory: {out_dir}");
            match spectracraft_causal_lab::community_benchmark::run_community_benchmark(&out_dir) {
                Ok(report) => {
                    println!(
                        "Benchmark completed: {}/{} discoveries PASS, 7-Gate audit: {}",
                        report.discoveries.iter().filter(|d| d.passed).count(),
                        report.discoveries.len(),
                        if report.all_gates_passed {
                            "PASS"
                        } else {
                            "FAIL"
                        }
                    );
                    println!("Audition WAV: {}", report.audition_wav_path);
                    println!("Certificate: {}", report.certificate_json_path);
                    println!("Summary: {}", report.summary_md_path);
                    if report.all_discoveries_passed && report.all_gates_passed {
                        ExitCode::SUCCESS
                    } else {
                        ExitCode::from(1)
                    }
                }
                Err(err) => {
                    eprintln!("Community benchmark failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        other => {
            eprintln!("unknown subcommand: {other}");
            ExitCode::from(2)
        }
    }
}
