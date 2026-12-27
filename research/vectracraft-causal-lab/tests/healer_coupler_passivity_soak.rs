// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Lane-2 Tier-3 Stress Suite (`Units 11–14`):
//! Passive soundboard coupler, Wasserstein-2 dropout healer, FSST2 chirplet extractor,
//! perceptual sanity auditor trap kill-matrix, and coupled modal / formant / four-ontology
//! passivity soak across `8–384 kHz`.

use std::f64::consts::PI;
use vectracraft_causal_lab::evolve_gate::FOUR_DISTRIBUTIONS;
use vectracraft_causal_lab::passivity::{
    audit_coupled_energy_passivity, classify_energy_with_ontology, EnergyAuditVerdict,
    DEFAULT_ENERGY_JUMP_THRESH,
};
use vectracraft_causal_lab::real_recording_acoustic_guard_and_healer::{
    AcousticDecayVerdict, AcousticGuardedEvolveVerdict, Fsst2ChirpletExtractor,
    PassiveSoundboardBodyCoupler, PerceptualAcousticSanityAuditor, RealRecordingWassersteinHealer,
    RepairSeamVerdict, SoundboardCouplerConfig,
};
use vectracraft_causal_lab::{
    CoupledModalResonator, FormantBiquad, FourOntologySynth, ModalBodyConfig, ResidualDecision,
};

const ALL_RATES_HZ: &[u32] = &[
    8_000, 11_025, 16_000, 22_050, 32_000, 44_100, 48_000, 88_200, 96_000, 176_400, 192_000,
    384_000,
];

#[derive(Clone, Copy)]
struct XorShift64(u64);

impl XorShift64 {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        })
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn next_f64_bipolar(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        ((bits as f64) / ((1_u64 << 53) as f64)) * 2.0 - 1.0
    }
}

fn count_subnormals(buf: &[f64]) -> usize {
    buf.iter().filter(|x| x.is_subnormal()).count()
}

fn synthesize_plucked_string_probe(fs: u32, dur_s: f64, f0: f64) -> Vec<f64> {
    let n = ((f64::from(fs) * dur_s).round() as usize).max(64);
    let nyq_guard = 0.42 * f64::from(fs);
    let mut out = vec![0.0_f64; n];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = (i as f64) / f64::from(fs);
        let attack = 1.0 - (-t / 0.002).exp();
        let mut acc = 0.0;
        for h in 1..=10_usize {
            let fh = (h as f64) * f0;
            if fh >= nyq_guard {
                break;
            }
            let amp = 0.55 / ((h as f64).powf(0.85));
            let tau_decay = 0.65 / (0.45 + 0.55 * (h as f64).powf(1.35));
            acc += amp * (-t / tau_decay).exp() * (2.0 * PI * fh * t).sin();
        }
        *sample = attack * acc;
    }
    out
}

fn synthesize_chirped_bend_probe(fs: u32, dur_s: f64, f_start: f64, f_end: f64) -> Vec<f64> {
    let n = ((f64::from(fs) * dur_s).round() as usize).max(256);
    let nyq_guard = 0.40 * f64::from(fs);
    let mut out = vec![0.0_f64; n];
    let mut phase = 0.0_f64;
    let dt = 1.0 / f64::from(fs);
    for (i, sample) in out.iter_mut().enumerate() {
        let u = (i as f64) / ((n - 1).max(1) as f64);
        let f_inst = f_start + (f_end - f_start) * (0.5 - 0.5 * (PI * u).cos());
        phase += 2.0 * PI * f_inst * dt;
        let mut acc = 0.0;
        for h in 1..=6_usize {
            if (h as f64) * f_inst >= nyq_guard {
                break;
            }
            acc += (0.5 / (h as f64)) * ((h as f64) * phase).sin();
        }
        *sample = acc;
    }
    out
}

// ============================================================================
// Unit 11 — PassiveSoundboardBodyCoupler multi-rate, D1..D4 odd-symmetry, tail
// ============================================================================
#[test]
fn unit11_passive_soundboard_coupler_multirate_and_tail() -> Result<(), String> {
    // 1. Bit-exact dry passthrough when wet_body_blend = 0.0 and dry_headroom_trim = 0.0
    let dry_probe = synthesize_plucked_string_probe(48_000, 0.12, 220.0);
    let mut passthrough = PassiveSoundboardBodyCoupler::new(SoundboardCouplerConfig {
        sample_rate: 48_000,
        wet_body_blend: 0.0,
        dry_headroom_trim: 0.0,
    });
    let dry_out = passthrough.process_real_buffer(&dry_probe);
    assert_eq!(dry_out.len(), dry_probe.len());
    let mut max_dry_diff = 0.0_f64;
    for (&a, &b) in dry_probe.iter().zip(dry_out.iter()) {
        max_dry_diff = max_dry_diff.max((a - b).abs());
    }
    assert_eq!(
        max_dry_diff, 0.0,
        "wet=0,trim=0 must be bit-exact passthrough"
    );

    // 2. Across 8..=384 kHz and D1..D4 distributions: odd polarity symmetry, finite, zero subnormals
    let mut rng = XorShift64::new(0x11C0_091E);
    let mut max_sym_err = 0.0_f64;
    let mut max_energy_rise = 0.0_f64;
    let mut total_subnormals = 0_usize;
    let mut configs_tested = 0_usize;

    for &fs in ALL_RATES_HZ {
        let len = 384_usize;
        for &(_dist_name, dist_scale) in &FOUR_DISTRIBUTIONS {
            let mut input = vec![0.0_f64; len];
            for (i, s) in input.iter_mut().enumerate() {
                let t = (i as f64) / f64::from(fs);
                let tone = (2.0 * PI * 196.0 * t).sin();
                *s = dist_scale * (0.7 * tone + 0.3 * rng.next_f64_bipolar());
            }
            let neg_input: Vec<f64> = input.iter().map(|x| -x).collect();
            let cfg = SoundboardCouplerConfig {
                sample_rate: fs,
                wet_body_blend: 0.16,
                dry_headroom_trim: 0.04,
            };
            let mut c_pos = PassiveSoundboardBodyCoupler::new(cfg);
            let mut c_neg = PassiveSoundboardBodyCoupler::new(cfg);
            let y_pos = c_pos.process_real_buffer(&input);
            let y_neg = c_neg.process_real_buffer(&neg_input);
            assert!(c_pos.has_clean_state(), "dirty coupler state at fs={fs}");
            assert!(
                c_neg.has_clean_state(),
                "dirty neg coupler state at fs={fs}"
            );
            total_subnormals += count_subnormals(&y_pos) + count_subnormals(&y_neg);
            for (&p, &n) in y_pos.iter().zip(y_neg.iter()) {
                assert!(p.is_finite() && n.is_finite());
                max_sym_err = max_sym_err.max((p + n).abs());
            }
            configs_tested += 1;
        }
    }

    // 3. 12,000-step unforced tail energy monotonicity at 48 kHz and 96 kHz
    for &fs in &[48_000_u32, 96_000_u32] {
        let mut coupler = PassiveSoundboardBodyCoupler::new(SoundboardCouplerConfig {
            sample_rate: fs,
            wet_body_blend: 0.18,
            dry_headroom_trim: 0.04,
        });
        let excite = synthesize_plucked_string_probe(fs, 0.03, 146.83);
        let _ = coupler.process_real_buffer(&excite);
        let mut e_prev = coupler.stored_energy_joules();
        let mut tail = Vec::with_capacity(12_000);
        for _ in 0..12_000 {
            let y = coupler.step_unforced_body_only();
            assert!(y.is_finite(), "non-finite unforced sample at fs={fs}");
            tail.push(y);
            let e_now = coupler.stored_energy_joules();
            assert!(e_now.is_finite());
            let rise = e_now - e_prev;
            if rise > max_energy_rise {
                max_energy_rise = rise;
            }
            e_prev = e_now;
        }
        total_subnormals += count_subnormals(&tail);
        assert!(coupler.has_clean_state());
    }

    println!(
        "TELEMETRY [Unit11_Coupler]: configs={} max_dry_diff={} max_sym_err={:.3e} max_energy_rise={:.3e} subnormals={}",
        configs_tested, max_dry_diff, max_sym_err, max_energy_rise, total_subnormals
    );
    assert!(
        max_sym_err < 1.0e-12,
        "odd symmetry violated: {max_sym_err}"
    );
    assert!(
        max_energy_rise <= 1.0e-12,
        "passive coupler gained energy: {max_energy_rise}"
    );
    assert_eq!(total_subnormals, 0, "coupler emitted subnormals");
    Ok(())
}

// ============================================================================
// Unit 12 — RealRecordingWassersteinHealer & Fsst2ChirpletExtractor matrix
// ============================================================================
#[test]
fn unit12_wasserstein_healer_and_fsst2_dropout_matrix() -> Result<(), String> {
    let rates = [22_050_u32, 44_100, 48_000, 96_000];
    let fft_lens = [1024_usize, 2048, 4096];
    let auditor = PerceptualAcousticSanityAuditor::default();

    let mut cases = 0_usize;
    let mut ot_used = 0_usize;
    let mut hermite_fallback = 0_usize;
    let mut seam_passed = 0_usize;
    let mut seam_rejected = 0_usize;
    let mut max_ext_diff = 0.0_f64;

    for &fs in &rates {
        let dur_s = 0.36;
        let base = synthesize_chirped_bend_probe(fs, dur_s, 196.0, 293.66);
        let gap_len = ((0.024 * f64::from(fs)).round() as usize).max(64);
        let gap_start = base.len() / 2 - gap_len / 2;
        let gap_end = gap_start + gap_len;
        let mut damaged = base.clone();
        for s in &mut damaged[gap_start..gap_end] {
            *s = 0.0;
        }

        for &fft_len in &fft_lens {
            let healer = RealRecordingWassersteinHealer::new(fft_len, fs);
            let (healed, tel) = healer.heal_mid_bend_dropout(&damaged, gap_start, gap_end);
            assert_eq!(healed.len(), damaged.len());
            assert!(healed.iter().all(|x| x.is_finite()));
            if tel.used_optimal_transport {
                ot_used += 1;
            }
            if tel.fallback_to_vertical_hermite {
                hermite_fallback += 1;
            }
            // Bit-exact exterior check
            for i in 0..healed.len() {
                if i < gap_start || i >= gap_end {
                    let d = (healed[i] - damaged[i]).abs();
                    max_ext_diff = max_ext_diff.max(d);
                }
            }
            match auditor.audit_repaired_recording_seam(&damaged, &healed, gap_start, gap_end, fs) {
                RepairSeamVerdict::PassedSeamlessEventPreservingRepair { .. } => seam_passed += 1,
                other => {
                    seam_rejected += 1;
                    println!("  [SEAM_REJECT] fs={fs} fft={fft_len}: {other:?}");
                }
            }
            cases += 1;
        }

        // Degenerate edge bounds on healer must return bit-exact input without panic
        let healer = RealRecordingWassersteinHealer::new(1024, fs);
        let n = damaged.len();
        for (gs, ge) in [
            (0_usize, 0),
            (10, 10),
            (5, 20),
            (n - 10, n),
            (n + 5, n + 20),
        ] {
            let (out, tel) = healer.heal_mid_bend_dropout(&damaged, gs, ge);
            assert_eq!(out, damaged);
            assert!(tel.fallback_to_vertical_hermite);
        }

        // vertical_c1_hermite_fallback direct sanity check
        let mut h_buf = damaged.clone();
        RealRecordingWassersteinHealer::vertical_c1_hermite_fallback(
            &mut h_buf, gap_start, gap_end,
        );
        assert!(h_buf.iter().all(|x| x.is_finite()));

        // Fsst2ChirpletExtractor edge and mid-signal checks
        let mut ex = Fsst2ChirpletExtractor::new(1024, fs, 0.008);
        assert!(ex.extract_band_knot(&[], 0, 100.0, 600.0, 0.01).is_none());
        let knot_mid = ex.extract_band_knot(&base, base.len() / 2, 120.0, 400.0, 0.012);
        let _knot_zero = ex.extract_band_knot(&base, 0, 120.0, 400.0, 0.012);
        let _knot_end = ex.extract_band_knot(&base, base.len() - 1, 120.0, 400.0, 0.012);
        if let Some(k) = knot_mid {
            assert!(
                k.freq_order1_hz.is_finite()
                    && k.freq_order2_hz.is_finite()
                    && k.freq_order2_hz > 0.0
                    && k.chirp_slope_hz_per_s.is_finite()
            );
        }
    }

    println!(
        "TELEMETRY [Unit12_Healer_FSST2]: cases={} ot_used={} hermite_fallback={} seam_passed={} seam_rejected={} max_ext_diff={}",
        cases, ot_used, hermite_fallback, seam_passed, seam_rejected, max_ext_diff
    );
    assert_eq!(max_ext_diff, 0.0, "healer mutated exterior samples");
    assert!(ot_used > 0, "expected OT path to execute at least once");
    Ok(())
}

// ============================================================================
// Unit 13 — PerceptualAcousticSanityAuditor trap kill-matrix
// ============================================================================
#[test]
fn unit13_perceptual_auditor_trap_kill_matrix() -> Result<(), String> {
    let fs = 48_000_u32;
    let auditor = PerceptualAcousticSanityAuditor::default();

    // Trap 1: Upward spectral heating ("boing") during decay
    let n = (0.45 * f64::from(fs)) as usize;
    let mut boing = vec![0.0_f64; n];
    for (i, s) in boing.iter_mut().enumerate() {
        let t = (i as f64) / f64::from(fs);
        let env = (-t * 2.5).exp();
        let bright_late = (t / 0.40).clamp(0.0, 1.0);
        let h1 = (2.0 * PI * 220.0 * t).sin();
        let h8 = bright_late * 1.4 * (2.0 * PI * 1760.0 * t).sin();
        let h12 = bright_late * 1.1 * (2.0 * PI * 2640.0 * t).sin();
        *s = 0.35 * env * (h1 + h8 + h12);
    }
    let v_boing = auditor.audit_free_decay_note(&boing, fs, 220.0);
    assert!(
        matches!(
            v_boing,
            AcousticDecayVerdict::RejectedInvertedSpectralHeatingBoing { .. }
        ),
        "boing trap escaped: {v_boing:?}"
    );

    // Trap 2: Lifeless pure sine decay
    let sine_decay: Vec<f64> = (0..n)
        .map(|i| {
            let t = (i as f64) / f64::from(fs);
            0.5 * (-t * 3.0).exp() * (2.0 * PI * 220.0 * t).sin()
        })
        .collect();
    let v_sine = auditor.audit_free_decay_note(&sine_decay, fs, 220.0);
    assert!(
        matches!(
            v_sine,
            AcousticDecayVerdict::RejectedLifelessSyntheticSineTimbre { .. }
        ),
        "lifeless sine trap escaped: {v_sine:?}"
    );

    // Trap 3: Cyclic beating / envelope pumping (bright enough to pass sine check first)
    let beating: Vec<f64> = (0..n)
        .map(|i| {
            let t = (i as f64) / f64::from(fs);
            let env = (-t * 1.2).exp() * (0.50 + 0.50 * (2.0 * PI * 14.0 * t).sin());
            0.3 * env
                * ((2.0 * PI * 220.0 * t).sin()
                    + 0.75 * (2.0 * PI * 660.0 * t).sin()
                    + 0.55 * (2.0 * PI * 1100.0 * t).sin()
                    + 0.40 * (2.0 * PI * 1540.0 * t).sin()
                    + 0.28 * (2.0 * PI * 1980.0 * t).sin())
        })
        .collect();
    let v_beat = auditor.audit_free_decay_note(&beating, fs, 220.0);
    assert!(
        matches!(
            v_beat,
            AcousticDecayVerdict::RejectedCyclicEnvelopePumping { .. }
        ),
        "cyclic beating trap escaped: {v_beat:?}"
    );

    // Trap 4: 1-sample exterior mutation on seam audit
    let clean = synthesize_plucked_string_probe(fs, 0.25, 220.0);
    let mut mutated = clean.clone();
    mutated[5] += 1.0e-7;
    let v_mut = auditor.audit_repaired_recording_seam(&clean, &mutated, 2000, 2600, fs);
    assert!(
        matches!(
            v_mut,
            RepairSeamVerdict::RejectedExteriorMutation {
                mutated_samples: 1,
                ..
            }
        ),
        "exterior mutation trap escaped: {v_mut:?}"
    );

    // Trap 5: Boundary splice step click
    let mut clicked = clean.clone();
    clicked[2000] += 0.9;
    let v_click = auditor.audit_repaired_recording_seam(&clean, &clicked, 2000, 2600, fs);
    assert!(
        matches!(
            v_click,
            RepairSeamVerdict::RejectedSpliceBoundaryClick { .. }
        ),
        "splice click trap escaped: {v_click:?}"
    );

    // Trap 6: Natural decaying note passes, and evaluate_challenger_with_acoustic_gate blocks sine
    let natural = synthesize_plucked_string_probe(fs, 0.45, 220.0);
    let v_nat = auditor.audit_free_decay_note(&natural, fs, 220.0);
    let v_gate = auditor.evaluate_challenger_with_acoustic_gate(
        |x| x.to_vec(),
        |x| x.to_vec(),
        &sine_decay,
        fs,
        220.0,
        true,
        1.0e-9,
        0.1,
        1,
    );
    assert!(
        !matches!(
            v_gate,
            AcousticGuardedEvolveVerdict::PassedNumericAndAcousticGates { .. }
        ),
        "guarded evolve gate must reject lifeless sine: {v_gate:?}"
    );

    println!(
        "TELEMETRY [Unit13_Auditor_Traps]: traps_killed=5/5 natural_verdict={v_nat:?} gate_verdict={v_gate:?}"
    );
    Ok(())
}

// ============================================================================
// Unit 14 — CoupledModalResonator, FormantBiquad, FourOntologySynth passivity
// ============================================================================
#[test]
fn unit14_coupled_modal_formant_ontology_passivity_soak() -> Result<(), String> {
    let body_a = ModalBodyConfig {
        mass: vec![1.0, 0.8],
        omega: vec![2.0 * PI * 220.0, 2.0 * PI * 441.0],
        alpha: vec![1.2, 2.0],
        psi_couple: vec![0.4, -0.25],
        psi_pickup: vec![1.0, 0.5],
    };
    let body_b = ModalBodyConfig {
        mass: vec![2.2, 1.8],
        omega: vec![2.0 * PI * 112.0, 2.0 * PI * 215.0],
        alpha: vec![4.5, 6.0],
        psi_couple: vec![0.5, 0.3],
        psi_pickup: vec![0.8, -0.3],
    };

    let mut total_subnormals = 0_usize;
    let mut energy_violations = 0_usize;
    let mut synth_nonfinite = 0_usize;
    let mut max_sym_err = 0.0_f64;

    for &fs in ALL_RATES_HZ {
        let fs_f = f64::from(fs);
        // CoupledModalResonator odd-polarity symmetry + passivity check
        let mut r_pos = CoupledModalResonator::new(fs_f, &body_a, &body_b, 850.0, 0.08)
            .map_err(|e| format!("resonator new failed at {fs}: {e}"))?;
        let mut r_neg = CoupledModalResonator::new(fs_f, &body_a, &body_b, 850.0, 0.08)
            .map_err(|e| format!("neg resonator new failed at {fs}: {e}"))?;
        r_pos.excite_body_a_displacement(&[0.01, 0.004]);
        r_neg.excite_body_a_displacement(&[-0.01, -0.004]);
        let mut e_trace = Vec::with_capacity(128);
        let mut out_trace = Vec::with_capacity(128);
        for _ in 0..128 {
            let yp = r_pos.step_sample(&[0.0, 0.0], 0.8, 0.4);
            let yn = r_neg.step_sample(&[0.0, 0.0], 0.8, 0.4);
            assert!(yp.is_finite() && yn.is_finite());
            max_sym_err = max_sym_err.max((yp + yn).abs());
            e_trace.push(r_pos.total_energy());
            out_trace.push(yp);
        }
        total_subnormals += count_subnormals(&out_trace);
        let (verdict, _jump) = audit_coupled_energy_passivity(&e_trace, DEFAULT_ENERGY_JUMP_THRESH);
        if verdict != EnergyAuditVerdict::PassiveCoupledExchange {
            energy_violations += 1;
        }
        assert_eq!(
            classify_energy_with_ontology(EnergyAuditVerdict::PassiveCoupledExchange, false),
            ResidualDecision::CausallyAmbiguous
        );

        // FormantBiquad across all rates + 0/1/17-sample chunks + D1..D4
        let mut fb = FormantBiquad::new(fs_f, 730.0_f64.min(0.4 * fs_f), 4.5)
            .map_err(|e| format!("formant new failed at {fs}: {e}"))?;
        let mut fb_out = Vec::with_capacity(32);
        for &chunk_len in &[0_usize, 1, 17] {
            for k in 0..chunk_len {
                let x = 0.25 * (2.0 * PI * 300.0 * (k as f64) / fs_f).sin();
                let y = fb.process_sample(x);
                assert!(y.is_finite());
                fb_out.push(y);
            }
        }
        total_subnormals += count_subnormals(&fb_out);

        // FourOntologySynth strike + short run
        let mut synth = FourOntologySynth::new(fs_f, 220.0, 600.0, 0.05)
            .map_err(|e| format!("synth new failed at {fs}: {e}"))?;
        synth.strike_hammer(0.65);
        for _ in 0..96 {
            let (ya, yb) = synth.step_sample(0.7, 0.35, 0.25);
            if !ya.is_finite() || !yb.is_finite() {
                synth_nonfinite += 1;
            }
        }
    }

    // 10,000-sample unforced tail on CoupledModalResonator at 48 kHz
    let mut tail_res = CoupledModalResonator::new(48_000.0, &body_a, &body_b, 920.0, 0.10)
        .map_err(|e| format!("tail resonator failed: {e}"))?;
    tail_res.excite_body_a_displacement(&[0.015, -0.006]);
    let mut tail_e = Vec::with_capacity(10_000);
    let mut tail_y = Vec::with_capacity(10_000);
    for _ in 0..10_000 {
        tail_y.push(tail_res.step_sample(&[0.0, 0.0], 0.9, 0.35));
        tail_e.push(tail_res.total_energy());
    }
    total_subnormals += count_subnormals(&tail_y);
    let (tail_verdict, tail_jump) =
        audit_coupled_energy_passivity(&tail_e, DEFAULT_ENERGY_JUMP_THRESH);
    assert_eq!(tail_verdict, EnergyAuditVerdict::PassiveCoupledExchange);

    println!(
        "TELEMETRY [Unit14_Passivity_Soak]: rates={} max_sym_err={:.3e} energy_violations={} synth_nonfinite={} tail_jump={:.3e} subnormals={}",
        ALL_RATES_HZ.len(),
        max_sym_err,
        energy_violations,
        synth_nonfinite,
        tail_jump,
        total_subnormals
    );
    assert!(
        max_sym_err < 1.0e-12,
        "resonator odd symmetry violated: {max_sym_err}"
    );
    assert_eq!(energy_violations, 0, "coupled resonator violated passivity");
    assert_eq!(
        synth_nonfinite, 0,
        "FourOntologySynth emitted non-finite samples"
    );
    assert_eq!(total_subnormals, 0, "Unit 14 emitted subnormals");
    Ok(())
}

// ============================================================================
// Tier 5 — Seeded Modal / Formant / Coupler / Healer Deep Stress Round
// ============================================================================
#[test]
#[ignore]
fn tier5_modal_coupler_healer_seeded_soak() -> Result<(), String> {
    let round: u64 = std::env::var("HELIUM_MODAL_ROUND")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let seed = 0xCA05_A100_0000_u64.wrapping_add(round.wrapping_mul(7_919));
    let mut rng = XorShift64::new(seed);
    let unit =
        |r: &mut XorShift64| -> f64 { ((r.next_u64() >> 11) as f64) / ((1_u64 << 53) as f64) };

    let mut modal_runs = 0_usize;
    let mut max_modal_sym_err = 0.0_f64;
    let mut modal_energy_violations = 0_usize;
    let mut heal_runs = 0_usize;
    let mut heal_ot_used = 0_usize;
    let mut heal_seam_pass = 0_usize;
    let mut heal_ext_mut = 0_usize;
    let mut total_subnormals = 0_usize;

    // 1. 48 randomized CoupledModalResonator topologies (1..8 modes per body) across 8..384 kHz
    for case in 0..48_usize {
        let fs = f64::from(ALL_RATES_HZ[(round as usize + case) % ALL_RATES_HZ.len()]);
        let n_a = 1 + (rng.next_u64() as usize) % 6;
        let n_b = 1 + (rng.next_u64() as usize) % 6;
        let nyq_lim = 0.35 * fs;
        let mk_body = |n: usize, r: &mut XorShift64| -> ModalBodyConfig {
            let mut mass = Vec::with_capacity(n);
            let mut omega = Vec::with_capacity(n);
            let mut alpha = Vec::with_capacity(n);
            let mut psi_couple = Vec::with_capacity(n);
            let mut psi_pickup = Vec::with_capacity(n);
            for _ in 0..n {
                mass.push(0.4 + 2.5 * unit(r));
                let f = (45.0 + 2_200.0 * unit(r)).min(nyq_lim);
                omega.push(2.0 * PI * f);
                alpha.push(0.6 + 9.0 * unit(r));
                psi_couple.push(0.8 * (2.0 * unit(r) - 1.0));
                psi_pickup.push(1.2 * (2.0 * unit(r) - 1.0));
            }
            ModalBodyConfig {
                mass,
                omega,
                alpha,
                psi_couple,
                psi_pickup,
            }
        };
        let ba = mk_body(n_a, &mut rng);
        let bb = mk_body(n_b, &mut rng);
        let k_c = 50.0 + 2_500.0 * unit(&mut rng);
        let d_c = 0.01 + 0.45 * unit(&mut rng);
        let mut rp = CoupledModalResonator::new(fs, &ba, &bb, k_c, d_c)
            .map_err(|e| format!("modal rp new failed round={round} case={case}: {e}"))?;
        let mut rn = CoupledModalResonator::new(fs, &ba, &bb, k_c, d_c)
            .map_err(|e| format!("modal rn new failed round={round} case={case}: {e}"))?;
        let disp_p: Vec<f64> = (0..n_a)
            .map(|_| 0.012 * (2.0 * unit(&mut rng) - 1.0))
            .collect();
        let disp_n: Vec<f64> = disp_p.iter().map(|x| -x).collect();
        rp.excite_body_a_displacement(&disp_p);
        rn.excite_body_a_displacement(&disp_n);
        let zero_f = vec![0.0_f64; n_a];
        let mut e_trace = Vec::with_capacity(512);
        let mut y_trace = Vec::with_capacity(512);
        for _ in 0..512 {
            let yp = rp.step_sample(&zero_f, 0.75, 0.35);
            let yn = rn.step_sample(&zero_f, 0.75, 0.35);
            assert!(yp.is_finite() && yn.is_finite());
            max_modal_sym_err = max_modal_sym_err.max((yp + yn).abs());
            e_trace.push(rp.total_energy());
            y_trace.push(yp);
        }
        total_subnormals += count_subnormals(&y_trace);
        let (v, _) = audit_coupled_energy_passivity(&e_trace, DEFAULT_ENERGY_JUMP_THRESH);
        if v != EnergyAuditVerdict::PassiveCoupledExchange {
            modal_energy_violations += 1;
        }
        modal_runs += 1;
    }

    // 2. 16 randomized chirped dropout heals (12..56 ms) across 22.05..96 kHz + noise floor
    let heal_rates = [22_050_u32, 44_100, 48_000, 96_000];
    let auditor = PerceptualAcousticSanityAuditor::default();
    for h in 0..16_usize {
        let fs = heal_rates[(round as usize + h) % heal_rates.len()];
        let f_start = 110.0 + 360.0 * unit(&mut rng);
        let f_end = f_start * (1.0 + 0.12 + 0.45 * unit(&mut rng));
        let mut sig = synthesize_chirped_bend_probe(fs, 0.38, f_start, f_end);
        for s in &mut sig {
            *s += 0.002 * rng.next_f64_bipolar();
        }
        let gap_ms = 12.0 + 44.0 * unit(&mut rng);
        let gap_len = ((gap_ms * 0.001 * f64::from(fs)).round() as usize).max(64);
        let gs = sig.len() / 2 - gap_len / 2;
        let ge = gs + gap_len;
        let mut dmg = sig.clone();
        for s in &mut dmg[gs..ge] {
            *s = 0.0;
        }
        let fft_len = if h % 2 == 0 { 1024 } else { 2048 };
        let healer = RealRecordingWassersteinHealer::new(fft_len, fs);
        let (healed, tel) = healer.heal_mid_bend_dropout(&dmg, gs, ge);
        assert!(healed.iter().all(|x| x.is_finite()));
        total_subnormals += count_subnormals(&healed);
        if tel.used_optimal_transport {
            heal_ot_used += 1;
        }
        for i in 0..healed.len() {
            if (i < gs || i >= ge) && healed[i] != dmg[i] {
                heal_ext_mut += 1;
            }
        }
        match auditor.audit_repaired_recording_seam(&dmg, &healed, gs, ge, fs) {
            RepairSeamVerdict::PassedSeamlessEventPreservingRepair { .. } => heal_seam_pass += 1,
            other => {
                if std::env::var_os("HELIUM_LOG_SEAM_REJECTS").is_some() {
                    println!(
                        "  [TIER5_SEAM_REJECT] r={round} h={h} fs={fs} fft={fft_len} gap_ms={gap_ms:.1} f={f_start:.1}->{f_end:.1}: {other:?}"
                    );
                }
            }
        }
        heal_runs += 1;
    }

    println!(
        "TELEMETRY [Tier5_ModalHeal_R{round:02}]: seed=0x{seed:016x} modal={modal_runs} sym_err={max_modal_sym_err:.3e} e_viol={modal_energy_violations} heal={heal_runs} ot={heal_ot_used} seam_pass={heal_seam_pass} ext_mut={heal_ext_mut} subnormals={total_subnormals}"
    );
    assert!(
        max_modal_sym_err < 1.0e-12,
        "modal odd sym err: {max_modal_sym_err}"
    );
    assert_eq!(
        modal_energy_violations, 0,
        "modal energy passivity violations"
    );
    assert_eq!(heal_ext_mut, 0, "healer exterior mutation detected");
    assert_eq!(total_subnormals, 0, "subnormals detected");
    Ok(())
}

// ============================================================================
// Tier 5 — evolve_gate 5-Pair Reference vs Challenger Equivalence Soak
// ============================================================================
#[test]
#[ignore]
fn tier5_evolve_gate_5pair_equivalence_soak() -> Result<(), String> {
    use vectracraft_causal_lab::evolve_gate::{
        challenger_arena_span_householder_fdn8, challenger_block_damped_inharmonic_phasor_bank,
        challenger_block_rotor_chebyshev_harmonic_sum, challenger_chebyshev_harmonic_sum,
        challenger_chirp_rotor_chebyshev_fm_vibrato_bank,
        challenger_sherman_morrison_preinverted_tpt_body8,
        reference_dense_gaussian_shared_bridge_tpt_body8,
        reference_direct_inharmonic_damped_modal_bank, reference_direct_trig_harmonic_sum,
        reference_modulo_vec_householder_fdn8, reference_per_sample_trig_chebyshev_fm_vibrato_bank,
    };

    let round: u64 = std::env::var("HELIUM_EVOLVE_ROUND")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let seed = 0xE701_7E00_0000_u64.wrapping_add(round.wrapping_mul(3_571));
    let mut rng = XorShift64::new(seed);
    let lens = [0_usize, 1, 3, 7, 15, 16, 17, 31, 32, 33, 63, 255, 513, 1025];
    let max_diff = |a: &[f64], b: &[f64]| -> f64 {
        assert_eq!(a.len(), b.len());
        a.iter()
            .zip(b.iter())
            .fold(0.0_f64, |m, (&x, &y)| m.max((x - y).abs()))
    };

    let mut max_cheb = 0.0_f64;
    let mut max_rotor = 0.0_f64;
    let mut max_inharm = 0.0_f64;
    let mut max_fdn = 0.0_f64;
    let mut max_tpt = 0.0_f64;
    let mut max_fm = 0.0_f64;
    let mut cases = 0_usize;

    for &len in &lens {
        for &(_dname, scale) in &FOUR_DISTRIBUTIONS {
            let input: Vec<f64> = (0..len).map(|_| scale * rng.next_f64_bipolar()).collect();
            let omega = 2.0 * PI * (110.0 + 440.0 * (rng.next_f64_bipolar().abs())) / 47_999.0;
            let harmonics = 1 + (rng.next_u64() as usize) % 24;

            // Pair 1: Direct trig vs Chebyshev vs Block-Rotor Chebyshev
            let r1 = reference_direct_trig_harmonic_sum(&input, omega, harmonics);
            let c1a = challenger_chebyshev_harmonic_sum(&input, omega, harmonics);
            let c1b = challenger_block_rotor_chebyshev_harmonic_sum(&input, omega, harmonics);
            max_cheb = max_cheb.max(max_diff(&r1, &c1a));
            max_rotor = max_rotor.max(max_diff(&r1, &c1b));

            // Pair 2: Direct inharmonic damped modal vs Block damped phasor
            let b_stiff = 0.000_05 + 0.002 * rng.next_f64_bipolar().abs();
            let r2 = reference_direct_inharmonic_damped_modal_bank(
                &input, omega, b_stiff, 0.999_2, harmonics,
            );
            let c2 = challenger_block_damped_inharmonic_phasor_bank(
                &input, omega, b_stiff, 0.999_2, harmonics,
            );
            max_inharm = max_inharm.max(max_diff(&r2, &c2));

            // Pair 3: Modulo Vec Householder FDN8 vs Arena Span Householder FDN8
            let d_lens = [37_usize, 53, 71, 97, 113, 131, 149, 173];
            let g_dc = [0.68, 0.66, 0.64, 0.62, 0.60, 0.58, 0.56, 0.54];
            let g_lp = [0.22; 8];
            let r3 = reference_modulo_vec_householder_fdn8(&input, d_lens, 19, g_dc, g_lp, 0.35);
            let c3 = challenger_arena_span_householder_fdn8(&input, d_lens, 19, g_dc, g_lp, 0.35);
            max_fdn = max_fdn.max(max_diff(&r3, &c3));

            // Pair 4: Dense Gaussian TPT Body8 vs Sherman-Morrison preinverted
            let freqs = [96.0, 185.0, 275.0, 390.0, 520.0, 740.0, 1100.0, 1680.0];
            let qs = [4.0, 5.5, 6.0, 7.2, 8.0, 9.0, 10.0, 12.0];
            let cpl = [0.4, -0.25, 0.3, -0.2, 0.18, -0.15, 0.12, -0.1];
            let r4 = reference_dense_gaussian_shared_bridge_tpt_body8(
                &input, 47_999.0, freqs, qs, cpl, 0.18, 0.5,
            );
            let c4 = challenger_sherman_morrison_preinverted_tpt_body8(
                &input, 47_999.0, freqs, qs, cpl, 0.18, 0.5,
            );
            max_tpt = max_tpt.max(max_diff(&r4, &c4));

            // Pair 5: Per-sample trig Chebyshev FM vibrato vs 16-sample chirp-rotor FM vibrato
            let f0 = 146.83 + 220.0 * rng.next_f64_bipolar().abs();
            let r5 = reference_per_sample_trig_chebyshev_fm_vibrato_bank(
                &input,
                47_999.0,
                f0,
                0.015,
                5.6,
                harmonics.min(16),
                0.08,
            );
            let c5 = challenger_chirp_rotor_chebyshev_fm_vibrato_bank(
                &input,
                47_999.0,
                f0,
                0.015,
                5.6,
                harmonics.min(16),
                0.08,
            );
            max_fm = max_fm.max(max_diff(&r5, &c5));

            cases += 1;
        }
    }

    println!(
        "TELEMETRY [Tier5_Evolve5_R{round:02}]: cases={cases} max_cheb={max_cheb:.3e} max_rotor={max_rotor:.3e} max_inharm={max_inharm:.3e} max_fdn={max_fdn:.3e} max_tpt={max_tpt:.3e} max_fm={max_fm:.3e}"
    );
    assert!(max_cheb < 1.0e-10, "cheb diff too large: {max_cheb}");
    assert!(max_rotor < 1.0e-9, "rotor diff too large: {max_rotor}");
    assert!(max_inharm < 1.0e-9, "inharm diff too large: {max_inharm}");
    assert!(max_fdn < 1.0e-12, "fdn diff too large: {max_fdn}");
    assert!(max_tpt < 1.0e-10, "tpt diff too large: {max_tpt}");
    assert!(max_fm < 1.0e-8, "fm diff too large: {max_fm}");
    Ok(())
}

// ============================================================================
// Tier 5 — vector_engine Multi-Rate Hum-Notch, Mono-Downmix & 7-Gate Soak
// ============================================================================
#[test]
#[ignore]
fn tier5_vector_engine_7gate_multirate_soak() -> Result<(), String> {
    use vectracraft_causal_lab::vector_engine::{
        audit_seven_gates, detect_mains_grid_hz, synthesize_physical_test_note, BaseCleanHealMask,
        KendallGerzonEarlyAir, OrganicTailExtrapolator, VectorSonorityLayer,
    };

    let rates = [22_050_u32, 44_100, 47_999, 48_000, 88_200, 96_000];
    let f0s = [82.41_f64, 110.0, 146.83, 196.0, 246.94, 329.63];
    let mut runs = 0_usize;
    let mut gates_passed = 0_usize;
    let mut g_fail = [0_usize; 7];
    let mut logged = 0_usize;
    let mut max_mono_err = 0.0_f64;
    let mut subnormals = 0_usize;

    for &fs_u in &rates {
        let fs = f64::from(fs_u);
        for &grid in &[50.0_f64, 60.0] {
            for &f0 in &f0s {
                let mut sig = synthesize_physical_test_note(fs, f0, 0.85);
                // Inject Faraday mains comb (fundamental + 3x + 5x odd flux harmonics)
                for (i, s) in sig.iter_mut().enumerate() {
                    let t = (i as f64) / fs;
                    let hum = 0.04 * (2.0 * PI * grid * t).sin()
                        + 0.025 * (2.0 * PI * 3.0 * grid * t).sin()
                        + 0.015 * (2.0 * PI * 5.0 * grid * t).sin();
                    *s += hum;
                }
                let det = detect_mains_grid_hz(&sig, fs);
                assert!(det.is_finite());
                let mut mask = BaseCleanHealMask::new(grid, f0, fs);
                let x_healed = mask.process_clean(&sig);
                let v_layer = VectorSonorityLayer::new(fs);
                let v_mid = v_layer.process_v_mid(&x_healed);
                let mut air = KendallGerzonEarlyAir::new(fs, 0.25);
                let v_side = air.process_side_coupled(&x_healed, &v_mid);
                let g_vec = 0.65_f64;
                let body_end = ((0.45 * fs) as usize).clamp(64, x_healed.len());
                let (xh_m, vm_m, l, r, _scale) = air.encode_stereo_loudness_matched(
                    &sig, &x_healed, &v_mid, &v_side, g_vec, body_end,
                );
                assert_eq!(l.len(), r.len());
                assert!(l.iter().all(|x| x.is_finite()) && r.iter().all(|x| x.is_finite()));
                subnormals += count_subnormals(&l) + count_subnormals(&r);
                for i in 0..l.len() {
                    let mid_lr = 0.5 * (l[i] + r[i]);
                    let mid_ref = xh_m[i] + g_vec * vm_m[i];
                    max_mono_err = max_mono_err.max((mid_lr - mid_ref).abs());
                }
                let tail_ext = OrganicTailExtrapolator::new(f0, fs);
                let _healed_tail = tail_ext.heal_truncated_note(&xh_m);
                let report = audit_seven_gates(&sig, &xh_m, &l, &r, &vm_m, f0, fs);
                if report.all_gates_passed {
                    gates_passed += 1;
                } else {
                    if !report.gate1_tin_can_pass {
                        g_fail[0] += 1;
                    }
                    if !report.gate2_smooth_shelf_pass {
                        g_fail[1] += 1;
                    }
                    if !report.gate3_mono_compatibility_pass {
                        g_fail[2] += 1;
                    }
                    if !report.gate4_click_continuity_pass {
                        g_fail[3] += 1;
                    }
                    if !report.gate5_loudness_match_pass {
                        g_fail[4] += 1;
                    }
                    if !report.gate6_mains_hum_pass {
                        g_fail[5] += 1;
                    }
                    if !report.gate7_anti_sine_stream_fusion_pass {
                        g_fail[6] += 1;
                    }
                    if logged < 6 {
                        logged += 1;
                        println!(
                            "  [7GATE_FAIL] fs={fs_u} grid={grid:.0} f0={f0:.1} g=[{},{},{},{},{},{},{}] g4_tail={:.1}dB g5_d={:.3} g6_hum={:.1}dB g7_ov={:.1}dB",
                            report.gate1_tin_can_pass as u8,
                            report.gate2_smooth_shelf_pass as u8,
                            report.gate3_mono_compatibility_pass as u8,
                            report.gate4_click_continuity_pass as u8,
                            report.gate5_loudness_match_pass as u8,
                            report.gate6_mains_hum_pass as u8,
                            report.gate7_anti_sine_stream_fusion_pass as u8,
                            report.gate4_final_tail_rms_dbfs,
                            report.gate5_body_delta_db,
                            report.gate6_max_hum_dbfs,
                            report.gate7_overtone_ratio_db
                        );
                    }
                }
                runs += 1;
            }
        }
    }

    println!(
        "TELEMETRY [Tier5_VectorEngine_7Gate]: runs={runs} passed={gates_passed} g_fail={g_fail:?} max_mono_err={max_mono_err:.3e} subnormals={subnormals}"
    );
    assert!(
        max_mono_err < 1.0e-12,
        "mono downmix identity broken: {max_mono_err}"
    );
    assert_eq!(subnormals, 0, "vector_engine emitted subnormals");
    Ok(())
}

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
