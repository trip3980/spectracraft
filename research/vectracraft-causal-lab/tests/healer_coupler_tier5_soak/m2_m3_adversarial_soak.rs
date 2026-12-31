// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Tier 5 adversarial soak for `passivity`, `inpainting`, `disentangle`, and `auditor`.

use super::*;

/// Tier 5 adversarial soak covering previously lightly-tested Track-B modules:
/// `passivity`, `inpainting`, `disentangle`, and `auditor`.
/// Uses `HELIUM_ADV_ROUND` for deterministic seeded rounds; prints findings without
/// mutating any Lane-1 source file.
#[test]
#[ignore]
fn tier5_m2_m3_passivity_disentangle_adversarial_soak() -> Result<(), String> {
    use vectracraft_causal_lab::auditor::{
        classify_auditor_features, extract_auditor_features, median_inplace, AuditorVerdict,
    };
    use vectracraft_causal_lab::disentangle::{
        fused_precision_weights, huber_loss, joint_disentangle_fixed_pickup, log_pickup_comb_db,
        log_pluck_comb_db, snr_weight,
    };
    use vectracraft_causal_lab::inpainting::{
        classify_contamination, decide_repair_action, extract_contamination_features,
        inpaint_eroded_envelope_db, ContaminationKind, RepairAction,
    };
    use vectracraft_causal_lab::passivity::{
        forward_euler_amplification_sq, interpolate_vowel_formants, max_normalized_energy_jump,
        smooth_energy_window,
    };
    use vectracraft_causal_lab::CausalMode;

    let round: u64 = std::env::var("HELIUM_ADV_ROUND")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let seed = 0xAD7E_5A11_0000_0000_u64 ^ round.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut rng = XorShift64::new(seed);

    // 1. Passivity edge cases: NaN/Inf first-5 samples, NaN threshold, short windows, vowel formants
    let mut passivity_nan_false_pass = 0usize;
    let mut passivity_nan_thresh_false_pass = 0usize;
    let mut euler_unstable_count = 0usize;
    for &fs_u in ALL_RATES_HZ {
        let dt = 1.0 / f64::from(fs_u);
        let w = 2.0 * PI * (0.40 * f64::from(fs_u));
        let amp = forward_euler_amplification_sq(2.5, w, dt);
        if amp > 1.0 {
            euler_unstable_count += 1;
        }
    }
    let poisoned_head = [f64::NAN, 1.0, 1.0, 1.0, 1.0, 1.0e6, 1.0e9, 1.0e12];
    let (v_head, j_head) =
        audit_coupled_energy_passivity(&poisoned_head, DEFAULT_ENERGY_JUMP_THRESH);
    if v_head == EnergyAuditVerdict::PassiveCoupledExchange {
        passivity_nan_false_pass += 1;
    }
    let jump_sig = [1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 5.0, 10.0];
    let (v_nt, _j_nt) = audit_coupled_energy_passivity(&jump_sig, f64::NAN);
    if v_nt == EnergyAuditVerdict::PassiveCoupledExchange {
        passivity_nan_thresh_false_pass += 1;
    }
    let (v_short, j_short) =
        audit_coupled_energy_passivity(&[1.0, 2.0, 3.0], DEFAULT_ENERGY_JUMP_THRESH);
    assert_eq!(v_short, EnergyAuditVerdict::InsufficientWindow);
    assert_eq!(j_short, 0.0);
    assert!(j_head.is_finite());
    assert!(max_normalized_energy_jump(&[0.0; 12]) == 0.0);

    let mut smooth_in = vec![0.0_f64; 64];
    let mut smooth_out = vec![0.0_f64; 64];
    for (i, slot) in smooth_in.iter_mut().enumerate() {
        *slot = if i % 11 == 3 {
            f64::NAN
        } else {
            (i as f64 * 0.1).sin().abs()
        };
    }
    smooth_energy_window(&smooth_in, &mut smooth_out, 3);
    assert!(smooth_out.iter().all(|v| v.is_finite()));
    for &p in &[
        f64::NAN,
        f64::NEG_INFINITY,
        -5.0,
        0.0,
        0.5,
        1.0,
        1.5,
        2.0,
        9.0,
        f64::INFINITY,
    ] {
        let f = interpolate_vowel_formants(p);
        assert!(f.iter().all(|x| x.is_finite() && *x > 100.0 && *x < 4000.0));
    }

    // 2. Inpainting: exhaustive 24-cell policy truth table + 64-trial bit-identical zero-mask audit
    let modes = [
        CausalMode::KnownInstrumentRestoration {
            instrument_id: "piano",
        },
        CausalMode::ConservativeArtifactOnly,
        CausalMode::GenerativeInstrumentDesign,
    ];
    let kinds = [
        ContaminationKind::Clean,
        ContaminationKind::AdditiveTonalInterference,
        ContaminationKind::SubtractiveNrErosion,
        ContaminationKind::Ambiguous,
    ];
    let mut policy_checked = 0usize;
    for mode in &modes {
        for &kind in &kinds {
            for &coupled in &[false, true] {
                let act = decide_repair_action(kind, mode, coupled);
                if kind == ContaminationKind::Clean {
                    assert_eq!(act, RepairAction::PreserveUntouched);
                }
                if kind == ContaminationKind::AdditiveTonalInterference && coupled {
                    assert_eq!(act, RepairAction::PreserveUntouched);
                }
                if matches!(mode, CausalMode::GenerativeInstrumentDesign)
                    && kind != ContaminationKind::Ambiguous
                {
                    assert_eq!(act, RepairAction::PreserveUntouched);
                }
                policy_checked += 1;
            }
        }
    }
    let mut bit_exact_fails = 0usize;
    let mut peak_modified = 0usize;
    let mut beta_nan_panics = 0usize;
    for trial in 0..64usize {
        let n = 96 + (trial % 17);
        let mut obs = vec![0.0_f64; n];
        let mut phys = vec![-12.0_f64; n];
        let mut mask = vec![0.0_f64; n];
        let mut out = vec![99.0_f64; n];
        for i in 0..n {
            phys[i] = -10.0 - 0.1 * (i as f64);
            obs[i] = if i % 19 == (trial % 19) {
                f64::NAN
            } else if i % 23 == 0 {
                phys[i] + 8.0
            } else if i % 7 == 0 {
                phys[i] - 25.0
            } else {
                phys[i] + 0.5 * rng.next_f64_bipolar()
            };
            mask[i] = if i % 3 == 0 {
                0.0
            } else {
                (0.5 + 0.5 * rng.next_f64_bipolar()).clamp(0.0, 1.0)
            };
        }
        let beta_max = match trial % 8 {
            0 => f64::NAN,
            1 => -0.5,
            _ => 0.65,
        };
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            inpaint_eroded_envelope_db(&obs, &phys, &mask, &mut out, beta_max, 9.0, 1.0);
        }))
        .is_err();
        if panicked {
            beta_nan_panics += 1;
            continue;
        }
        for i in 0..n {
            if mask[i] == 0.0 && out[i].to_bits() != obs[i].to_bits() {
                bit_exact_fails += 1;
            }
            if obs[i].is_finite() && obs[i] >= phys[i] && out[i].to_bits() != obs[i].to_bits() {
                peak_modified += 1;
            }
        }
        let feat = extract_contamination_features(&obs, &phys, 4.5, 6.0, -45.0);
        let _ck = classify_contamination(feat);
    }

    // 3. Disentangle: seeded recovery accuracy + Huber outlier resilience + NaN cells
    let xu_grid: Vec<f64> = (6..=44).step_by(2).map(|i| (i as f64) * 0.01).collect();
    let xp_grid: Vec<f64> = (6..=44).step_by(2).map(|i| (i as f64) * 0.01).collect();
    let mut dis_trials = 0usize;
    let mut dis_exact_ok = 0usize;
    let mut dis_max_xu_err = 0.0_f64;
    for t in 0..16usize {
        let n_modes = 8 + (t % 5);
        let n_obs = 4;
        let true_xu = xu_grid[rng.next_u64() as usize % xu_grid.len()];
        let mut obs = Vec::with_capacity(n_obs * n_modes);
        let mut wts = Vec::with_capacity(n_obs * n_modes);
        for k in 0..n_obs {
            let xp = xp_grid[rng.next_u64() as usize % xp_grid.len()];
            let a0 = -4.0 + (k as f64) * 2.0 + 0.3 * rng.next_f64_bipolar();
            for m in 1..=n_modes {
                let noise = 0.25 * rng.next_f64_bipolar();
                let mut v = a0
                    + log_pluck_comb_db(m, xp, 0.012, 1.0e-4)
                    + log_pickup_comb_db(m, true_xu, 0.015, 1.0e-4)
                    + noise;
                if t >= 12 && m == 3 && k == 1 {
                    v = f64::NAN;
                } else if t >= 8 && m == 5 && k == 2 {
                    v += 35.0; // comb outlier for Huber robustness
                }
                obs.push(v);
                wts.push(if t >= 14 && m == 2 { 0.0 } else { 1.0 });
            }
        }
        let est = joint_disentangle_fixed_pickup(
            &obs, &wts, n_obs, n_modes, 0.012, 0.015, &xu_grid, &xp_grid, 2.5,
        );
        if let Some(e) = est {
            let err = (e.x_u_hat - true_xu).abs();
            dis_max_xu_err = dis_max_xu_err.max(err);
            if err <= 0.04 {
                dis_exact_ok += 1;
            }
            assert!(e.total_loss.is_finite());
        }
        dis_trials += 1;
    }
    assert!(joint_disentangle_fixed_pickup(&[], &[], 0, 0, 0.01, 0.01, &[], &[], 1.0).is_none());
    assert!(huber_loss(10.0, -1.0).is_finite());
    assert!(
        snr_weight(f64::NAN, 10.0, 2.0).is_finite() || snr_weight(f64::NAN, 10.0, 2.0).is_nan()
    );
    let (ls_nan, lm_nan) = fused_precision_weights(f64::INFINITY, 1.0, 1.0);
    assert!(ls_nan.is_finite() && lm_nan.is_finite());

    // 4. Auditor: 24 pulsation trials + 24 repeated sync glitch trials + 24 single-harmonic notches + NaN poison
    let n_modes = 4usize;
    let n_frames = 180usize;
    let dt = 0.005_f64;
    let mut puls_ok = 0usize;
    let mut sync_ok = 0usize;
    let mut notch_ok = 0usize;
    let mut nan_edge_nonfinite = 0usize;
    for t in 0..24usize {
        let freq = 2.8 + 0.05 * (t as f64);
        let mut puls = vec![0.0_f64; n_modes * n_frames];
        for m in 0..n_modes {
            for f in 0..n_frames {
                let s = (f as f64) * dt;
                puls[m * n_frames + f] = -1.5 * s
                    + 2.5 * (2.0 * PI * freq * s + 0.15 * (m as f64)).sin()
                    + 0.05 * rng.next_f64_bipolar();
            }
        }
        let fp = extract_auditor_features(&puls, n_modes, n_frames, -35.0, 5.0);
        if matches!(
            classify_auditor_features(fp, 0.01, 5.0, 0.90),
            AuditorVerdict::IntentionalPulsation | AuditorVerdict::CleanOrFading
        ) {
            puls_ok += 1;
        }

        let mut rep = vec![0.0_f64; n_modes * n_frames];
        let period = 28 + (t % 12);
        for m in 0..n_modes {
            for f in 0..n_frames {
                let s = (f as f64) * dt;
                let glitch = if f % period == 10 || f % period == 11 {
                    -15.0
                } else {
                    0.0
                };
                rep[m * n_frames + f] = -1.5 * s + glitch + 0.05 * rng.next_f64_bipolar();
            }
        }
        let fr = extract_auditor_features(&rep, n_modes, n_frames, -35.0, 5.0);
        if classify_auditor_features(fr, 0.01, 5.0, 0.90)
            == AuditorVerdict::RepeatedArtificialDefect
        {
            sync_ok += 1;
        }

        let mut notch = vec![0.0_f64; n_modes * n_frames];
        let target_m = t % n_modes;
        let hit_f = 40 + (t * 4);
        for m in 0..n_modes {
            for f in 0..n_frames {
                let s = (f as f64) * dt;
                let dip = if m == target_m && f == hit_f {
                    -18.0
                } else {
                    0.0
                };
                notch[m * n_frames + f] = -1.5 * s + dip + 0.05 * rng.next_f64_bipolar();
            }
        }
        let fn_ = extract_auditor_features(&notch, n_modes, n_frames, -35.0, 5.0);
        if classify_auditor_features(fn_, 0.01, 5.0, 0.90)
            == AuditorVerdict::SingleHarmonicLocalizedDefect
        {
            notch_ok += 1;
        }
    }
    let mut poisoned = vec![-2.0_f64; n_modes * n_frames];
    poisoned[17] = f64::NAN;
    poisoned[211] = f64::INFINITY;
    let f_pois = extract_auditor_features(&poisoned, n_modes, n_frames, -35.0, 5.0);
    if !f_pois.max_edge_z.is_finite() || !f_pois.rank2_smooth_r2.is_finite() {
        nan_edge_nonfinite += 1;
    }
    assert_eq!(median_inplace(&mut []), 0.0);
    assert_eq!(median_inplace(&mut [f64::NAN, f64::INFINITY]), 0.0);
    assert_eq!(median_inplace(&mut [3.0, 1.0, 2.0, f64::NAN]), 2.0);

    println!(
        "TELEMETRY [Tier5_Adv_R{round:02}]: seed={seed:#018x} euler_unstable={euler_unstable_count}/{} pass_nan_fp={passivity_nan_false_pass} pass_nt_fp={passivity_nan_thresh_false_pass} policy={policy_checked}/24 beta_nan_panics={beta_nan_panics} bit_fails={bit_exact_fails} peak_mod={peak_modified} dis_ok={dis_exact_ok}/{dis_trials} dis_max_err={dis_max_xu_err:.3} puls_ok={puls_ok}/24 sync_ok={sync_ok}/24 notch_ok={notch_ok}/24 aud_nan_nf={nan_edge_nonfinite}",
        ALL_RATES_HZ.len()
    );
    assert_eq!(
        bit_exact_fails, 0,
        "zero-mask samples were not bit-identical"
    );
    assert_eq!(
        peak_modified, 0,
        "inpainting modified peaks above physical envelope"
    );
    Ok(())
}
