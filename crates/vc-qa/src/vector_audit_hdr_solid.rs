// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Study 12 (`Laws 25–28`) Pure-Mono Acoustic HDR Solidification 5-Gate Buffer Auditor
//! and 4-Proof Empirical Verification Suite (`crates/vc-qa/src/vector_audit_hdr_solid.rs`).

use super::*;

/// 5-Gate physical & perceptual audit report for Laws 25, 27 & 28 pure-mono HDR solidification
/// on an arbitrary mono audio buffer (`vectracraft-qa audit-hdr-solid --input <WAV>`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HdrSolidBufferAuditReport {
    pub artifact_sha256: String,
    pub output_sha256: String,
    pub trash_bin_sha256: String,
    pub sample_rate_hz: u32,
    pub frames_audited: usize,
    pub book_prior_id: String,
    pub book_prior_display_name: String,
    pub telemetry: vc_instruments::book_priors::HdrSolidTelemetry,
    pub input_rms_dbfs: f64,
    pub solid_rms_dbfs: f64,
    pub midband_anchor_correlation: f64,
    pub upper_band_gain_db: f64,
    pub closed_loop_reingest_correlation: f64,
    pub closed_loop_rms_drift_db: f64,
    pub gate1_finite_and_bounded_pass: bool,
    pub gate2_passive_sherman_morrison_pass: bool,
    pub gate3_trash_bin_separation_pass: bool,
    pub gate4_anchor_or_upper_completion_pass: bool,
    pub gate5_closed_loop_idempotence_pass: bool,
    pub all_gates_passed: bool,
}

/// Deterministic Study 12 (`Laws 25–28`) 4-proof empirical benchmark report emitted by
/// `vectracraft-qa audit-hdr-solid` / `vectracraft-qa audit-hdr-solid --study12-suite`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HdrSolidStudy12SuiteReport {
    pub passed: bool,
    pub sample_rate_hz: u32,
    pub prior_id: String,
    pub proof1_staircase_hiss_peeling_pass: bool,
    pub proof1_clean_anchor_correlation: f64,
    pub proof1_peeled_shadow_atoms: usize,
    pub proof1_trash_bin_rms_dbfs: f64,
    pub proof2_dropout_biharmonic_healing_pass: bool,
    pub proof2_dropout_recovery_gain_db: f64,
    pub proof2_intact_outside_max_diff: f64,
    pub proof3_brickwall_rosetta_completion_pass: bool,
    pub proof3_healed_upper_partials: usize,
    pub proof3_upper_band_restoration_db: f64,
    pub proof4_passivity_and_law26_vibrato_pass: bool,
    pub proof4_max_passive_energy_delta: f64,
    pub proof4_stretched_vibrato_rate_hz: f64,
    pub proof4_vibrato_rate_error_hz: f64,
}

fn resolve_audit_book_prior(
    prior_hint: Option<&str>,
) -> &'static vc_instruments::book_priors::InstrumentBookPrior {
    if let Some(hint) = prior_hint {
        if let Some(exact) = vc_instruments::book_priors::lookup_book_prior(hint) {
            return exact;
        }
        if let Some(bridged) = vc_instruments::book_priors::bridge_legacy_studio_source(hint) {
            return bridged;
        }
    }
    vc_instruments::book_priors::lookup_book_prior("martin_d28_rosewood_dreadnought")
        .unwrap_or(&vc_instruments::book_priors::CATALOG_204[0])
}

/// Run Laws 25, 27 & 28 pure-mono HDR solidification on `samples_f32` and return the solidified
/// buffer, discarded trash-bin residual, and 5-gate physical/perceptual audit report.
pub fn audit_hdr_solid_buffer_with_outputs(
    artifact_sha256: &str,
    samples_f32: &[f32],
    sample_rate: u32,
    prior_id: Option<&str>,
    controls: vc_instruments::book_priors::HdrSolidGradingControls,
) -> Option<(Vec<f32>, Vec<f32>, HdrSolidBufferAuditReport)> {
    if samples_f32.len() < 256 || !(8_000..=384_000).contains(&sample_rate) {
        return None;
    }
    let prior = resolve_audit_book_prior(prior_id);
    let max_frames = (sample_rate as usize)
        .saturating_mul(6)
        .min(samples_f32.len());
    let slice = &samples_f32[..max_frames];
    let mut eval_controls = controls;
    eval_controls.solo_discarded_trash_bin = false;

    let (solid, trash, telemetry) =
        vc_instruments::book_priors::AcousticHdrSolidPipeline::solidify_and_grade_mono(
            slice,
            sample_rate,
            prior,
            &[],
            &eval_controls,
        );
    if solid.len() != slice.len() || trash.len() != slice.len() {
        return None;
    }

    let in_f64: Vec<f64> = slice
        .iter()
        .map(|&s| if s.is_finite() { f64::from(s) } else { 0.0 })
        .collect();
    let solid_f64: Vec<f64> = solid.iter().map(|&s| f64::from(s)).collect();
    let fs = f64::from(sample_rate);
    let input_rms_dbfs = rms_db(&in_f64);
    let solid_rms_dbfs = rms_db(&solid_f64);

    let finite_bounded = solid.iter().all(|s| s.is_finite() && s.abs() <= 2.0)
        && trash.iter().all(|s| s.is_finite() && s.abs() <= 2.0);
    let gate1_finite_and_bounded_pass =
        finite_bounded && (input_rms_dbfs <= -70.0 || solid_rms_dbfs > -80.0);
    let gate2_passive_sherman_morrison_pass = telemetry.max_passive_energy_delta.is_finite()
        && telemetry.max_passive_energy_delta <= 1.0e-12;
    let total_atoms = telemetry
        .peeled_shadow_atoms
        .saturating_add(telemetry.peeled_highlight_atoms);
    let gate3_trash_bin_separation_pass =
        input_rms_dbfs <= -70.0 || (total_atoms > 0 && telemetry.trash_bin_rms_dbfs.is_finite());

    let midband_anchor_correlation = compute_correlation(&in_f64, &solid_f64);
    let damaged_active =
        eval_controls.damaged_cutoff_hz.is_finite() && eval_controls.damaged_cutoff_hz > 250.0;
    let upper_lo = if damaged_active {
        (eval_controls.damaged_cutoff_hz * 1.12).min(0.38 * fs)
    } else {
        1_800.0_f64.min(0.30 * fs)
    };
    let upper_hi = (0.44 * fs).max(upper_lo + 120.0);
    let upper_in_db = band_energy_db(&in_f64, upper_lo, upper_hi, fs);
    let upper_out_db = band_energy_db(&solid_f64, upper_lo, upper_hi, fs);
    let upper_band_gain_db = upper_out_db - upper_in_db;
    let gate4_anchor_or_upper_completion_pass = if damaged_active {
        telemetry.healed_upper_partials > 0
            && upper_band_gain_db.is_finite()
            && upper_band_gain_db >= 4.0
    } else {
        input_rms_dbfs <= -70.0
            || (midband_anchor_correlation.is_finite() && midband_anchor_correlation >= 0.72)
    };

    // Gate 5: Closed-loop re-ingestion idempotence under neutral grading controls.
    let reingest_controls = vc_instruments::book_priors::HdrSolidGradingControls {
        pluck_snap: 1.0,
        overtone_shimmer: 0.0,
        wooden_body_depth: 0.0,
        floor_depth: 1.0,
        midtone_fullness_zone: 0.0,
        damaged_cutoff_hz: 0.0,
        dropout_window_s: None,
        max_waves_per_slice: eval_controls.max_waves_per_slice.clamp(8, 32),
        solo_discarded_trash_bin: false,
    };
    let (reingested, _, _) =
        vc_instruments::book_priors::AcousticHdrSolidPipeline::solidify_and_grade_mono(
            &solid,
            sample_rate,
            prior,
            &[],
            &reingest_controls,
        );
    let reingest_f64: Vec<f64> = reingested.iter().map(|&s| f64::from(s)).collect();
    let closed_loop_reingest_correlation = compute_correlation(&solid_f64, &reingest_f64);
    let closed_loop_rms_drift_db = (rms_db(&reingest_f64) - solid_rms_dbfs).abs();
    let gate5_closed_loop_idempotence_pass = input_rms_dbfs <= -70.0
        || (closed_loop_reingest_correlation.is_finite()
            && closed_loop_reingest_correlation >= 0.90
            && closed_loop_rms_drift_db.is_finite()
            && closed_loop_rms_drift_db <= 1.75);

    let all_gates_passed = gate1_finite_and_bounded_pass
        && gate2_passive_sherman_morrison_pass
        && gate3_trash_bin_separation_pass
        && gate4_anchor_or_upper_completion_pass
        && gate5_closed_loop_idempotence_pass;

    let report = HdrSolidBufferAuditReport {
        artifact_sha256: artifact_sha256.to_owned(),
        output_sha256: crate::sha256_f32_slice(&solid),
        trash_bin_sha256: crate::sha256_f32_slice(&trash),
        sample_rate_hz: sample_rate,
        frames_audited: slice.len(),
        book_prior_id: prior.id.to_owned(),
        book_prior_display_name: prior.display_name.to_owned(),
        telemetry,
        input_rms_dbfs,
        solid_rms_dbfs,
        midband_anchor_correlation,
        upper_band_gain_db,
        closed_loop_reingest_correlation,
        closed_loop_rms_drift_db,
        gate1_finite_and_bounded_pass,
        gate2_passive_sherman_morrison_pass,
        gate3_trash_bin_separation_pass,
        gate4_anchor_or_upper_completion_pass,
        gate5_closed_loop_idempotence_pass,
        all_gates_passed,
    };
    Some((solid, trash, report))
}

/// Convenience wrapper returning only [`HdrSolidBufferAuditReport`].
pub fn audit_hdr_solid_buffer(
    artifact_sha256: &str,
    samples_f32: &[f32],
    sample_rate: u32,
    prior_id: Option<&str>,
    controls: vc_instruments::book_priors::HdrSolidGradingControls,
) -> Option<HdrSolidBufferAuditReport> {
    audit_hdr_solid_buffer_with_outputs(
        artifact_sha256,
        samples_f32,
        sample_rate,
        prior_id,
        controls,
    )
    .map(|(_, _, rep)| rep)
}

/// Execute the deterministic Study 12 (`Laws 25–28`) 4-proof synthetic verification suite.
pub fn run_study12_hdr_solid_suite() -> HdrSolidStudy12SuiteReport {
    let sample_rate = 16_000_u32;
    let fs = f64::from(sample_rate);
    let n = 3_600_usize; // 0.225 s deterministic stiff-string note
    let prior = resolve_audit_book_prior(Some("martin_d28_rosewood_dreadnought"));
    let f0 = 196.0_f64;
    let b_disp = 0.00018_f64;

    // Reference clean dispersive stiff-string note + band-limited 1.25 kHz brickwall variant.
    let mut clean_ref = vec![0.0_f32; n];
    let mut brickwall_in = vec![0.0_f32; n];
    for i in 0..n {
        let t = (i as f64) / fs;
        let atk = (t / 0.003).min(1.0);
        let mut full = 0.0_f64;
        let mut low_only = 0.0_f64;
        for k in 1..=28_usize {
            let kf = k as f64;
            let fk = kf * f0 * (1.0 + b_disp * kf * kf).sqrt();
            if fk >= 0.44 * fs {
                break;
            }
            let env = atk * (-(2.1 + 0.34 * kf) * t).exp() / kf.powf(0.86);
            let wave = env * (2.0 * PI * fk * t + 0.17 * kf).cos();
            full += 0.38 * wave;
            if fk <= 1_250.0 {
                low_only += 0.38 * wave;
            }
        }
        clean_ref[i] = full as f32;
        brickwall_in[i] = low_only as f32;
    }

    // Proof 1: 9-bit quantization staircase + deterministic LCG white hiss -> peeling & anchor fidelity.
    let mut lcg = 0x5EED_1225_9876_4321_u64;
    let mut staircase_noisy = vec![0.0_f32; n];
    for i in 0..n {
        lcg = lcg
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let u = ((lcg >> 32) as f64) / (f64::from(u32::MAX)) - 0.5;
        let quant_9bit = (f64::from(clean_ref[i]) * 256.0).round() / 256.0;
        staircase_noisy[i] = (quant_9bit + 0.008 * u) as f32;
    }
    let neutral_hdr = vc_instruments::book_priors::HdrSolidGradingControls {
        pluck_snap: 1.0,
        overtone_shimmer: 0.0,
        wooden_body_depth: 0.25,
        floor_depth: 1.0,
        midtone_fullness_zone: 0.015,
        damaged_cutoff_hz: 0.0,
        dropout_window_s: None,
        max_waves_per_slice: 18,
        solo_discarded_trash_bin: false,
    };
    let (solid_p1, _trash_p1, tel_p1) =
        vc_instruments::book_priors::AcousticHdrSolidPipeline::solidify_and_grade_mono(
            &staircase_noisy,
            sample_rate,
            prior,
            &[82.41, 110.0, 146.83, 196.0, 246.94, 329.63],
            &neutral_hdr,
        );
    let clean_f64: Vec<f64> = clean_ref.iter().map(|&v| f64::from(v)).collect();
    let solid_p1_f64: Vec<f64> = solid_p1.iter().map(|&v| f64::from(v)).collect();
    let proof1_clean_anchor_correlation = compute_correlation(&clean_f64, &solid_p1_f64);
    let proof1_staircase_hiss_peeling_pass = tel_p1.peeled_shadow_atoms > 10
        && proof1_clean_anchor_correlation >= 0.85
        && tel_p1.trash_bin_rms_dbfs < -28.0;

    // Proof 2: 25-ms severed dropout [0.095, 0.120] s healed via Law 27.1 4th-order screened biharmonic ODE.
    let g0 = ((0.095 * fs).round() as usize).min(n);
    let g1 = ((0.120 * fs).round() as usize).min(n);
    let mut severed = clean_ref.clone();
    for s in &mut severed[g0..g1] {
        *s = 0.0;
    }
    let no_heal_cfg = vc_instruments::book_priors::HdrSolidGradingControls {
        wooden_body_depth: 0.0,
        midtone_fullness_zone: 0.0,
        pluck_snap: 1.0,
        overtone_shimmer: 0.0,
        dropout_window_s: None,
        ..neutral_hdr
    };
    let heal_cfg = vc_instruments::book_priors::HdrSolidGradingControls {
        dropout_window_s: Some([0.095, 0.120]),
        ..no_heal_cfg
    };
    let (unhealed_gap, _, _) =
        vc_instruments::book_priors::AcousticHdrSolidPipeline::solidify_and_grade_mono(
            &severed,
            sample_rate,
            prior,
            &[],
            &no_heal_cfg,
        );
    let (healed_gap, _, _) =
        vc_instruments::book_priors::AcousticHdrSolidPipeline::solidify_and_grade_mono(
            &severed,
            sample_rate,
            prior,
            &[],
            &heal_cfg,
        );
    let mid_g0 = g0 + (g1 - g0) / 4;
    let mid_g1 = g1 - (g1 - g0) / 4;
    let unhealed_gap_db = rms_db(
        &unhealed_gap[mid_g0..mid_g1]
            .iter()
            .map(|&v| f64::from(v))
            .collect::<Vec<_>>(),
    );
    let healed_gap_db = rms_db(
        &healed_gap[mid_g0..mid_g1]
            .iter()
            .map(|&v| f64::from(v))
            .collect::<Vec<_>>(),
    );
    let proof2_dropout_recovery_gain_db = healed_gap_db - unhealed_gap_db;
    let anchor_check_end = g0.saturating_sub(640).max(128);
    let healed_outside: Vec<f64> = healed_gap[..anchor_check_end]
        .iter()
        .map(|&v| f64::from(v))
        .collect();
    let unhealed_outside: Vec<f64> = unhealed_gap[..anchor_check_end]
        .iter()
        .map(|&v| f64::from(v))
        .collect();
    let intact_outside_corr = compute_correlation(&healed_outside, &unhealed_outside);
    let proof2_intact_outside_max_diff = (0..anchor_check_end)
        .map(|idx| (healed_outside[idx] - unhealed_outside[idx]).abs())
        .fold(0.0_f64, f64::max);
    let proof2_dropout_biharmonic_healing_pass = proof2_dropout_recovery_gain_db >= 15.0
        && intact_outside_corr >= 0.9995
        && proof2_intact_outside_max_diff <= 0.015;

    // Proof 3: Brickwall 1.28 kHz cutoff -> Law 27.2 Rosetta-Stone upper-harmonic completion.
    let rosetta_cfg = vc_instruments::book_priors::HdrSolidGradingControls {
        damaged_cutoff_hz: 1_280.0,
        overtone_shimmer: 1.25,
        wooden_body_depth: 0.20,
        ..neutral_hdr
    };
    let (completed, _, tel_p3) =
        vc_instruments::book_priors::AcousticHdrSolidPipeline::solidify_and_grade_mono(
            &brickwall_in,
            sample_rate,
            prior,
            &[],
            &rosetta_cfg,
        );
    let bw_in_f64: Vec<f64> = brickwall_in.iter().map(|&v| f64::from(v)).collect();
    let comp_f64: Vec<f64> = completed.iter().map(|&v| f64::from(v)).collect();
    let hi_before_db = band_energy_db(&bw_in_f64, 1_500.0, 5_800.0, fs);
    let hi_after_db = band_energy_db(&comp_f64, 1_500.0, 5_800.0, fs);
    let proof3_upper_band_restoration_db = hi_after_db - hi_before_db;
    let proof3_brickwall_rosetta_completion_pass =
        tel_p3.healed_upper_partials > 0 && proof3_upper_band_restoration_db >= 10.0;

    // Proof 4: Passive mono Sherman-Morrison energy bound (<= 1e-12) + Law 26 5.8 Hz vibrato invariance at 2.0x stretch.
    let hop_s = 0.010_f64;
    let pitch_hops: Vec<f64> = (0..90_usize)
        .map(|k| {
            let t = (k as f64) * hop_s;
            let cents = 28.0 * (2.0 * PI * 5.8 * t).sin();
            220.0 * 2.0_f64.powf(cents / 1200.0)
        })
        .collect();
    let (proof4_stretched_vibrato_rate_hz, proof4_vibrato_rate_error_hz) = if let Some(decomp) =
        vc_reperform::vector_bezier::decompose_note_pitch_spine(&pitch_hops, 0.0, hop_s, 6)
    {
        let stretched_samples: Vec<f64> = (0..180_usize)
            .map(|k| {
                let wt = (k as f64) * hop_s;
                let hz = decomp.eval_time_elastic_pitch_hz(wt, 2.0, 1.0);
                1200.0 * (hz / 220.0).log2()
            })
            .collect();
        let mut best_f = 0.0_f64;
        let mut best_p = -1.0_f64;
        for step_idx in 0..=80_usize {
            let cand_hz = 3.0 + (step_idx as f64) * 0.05;
            let p = single_freq_power(&stretched_samples, cand_hz, 1.0 / hop_s);
            if p > best_p {
                best_p = p;
                best_f = cand_hz;
            }
        }
        (best_f, (best_f - 5.8).abs())
    } else {
        (0.0, 5.8)
    };
    let max_passive = tel_p1
        .max_passive_energy_delta
        .max(tel_p3.max_passive_energy_delta);
    let proof4_passivity_and_law26_vibrato_pass =
        max_passive <= 1.0e-12 && proof4_vibrato_rate_error_hz <= 0.15;

    let passed = proof1_staircase_hiss_peeling_pass
        && proof2_dropout_biharmonic_healing_pass
        && proof3_brickwall_rosetta_completion_pass
        && proof4_passivity_and_law26_vibrato_pass;

    HdrSolidStudy12SuiteReport {
        passed,
        sample_rate_hz: sample_rate,
        prior_id: prior.id.to_owned(),
        proof1_staircase_hiss_peeling_pass,
        proof1_clean_anchor_correlation,
        proof1_peeled_shadow_atoms: tel_p1.peeled_shadow_atoms,
        proof1_trash_bin_rms_dbfs: tel_p1.trash_bin_rms_dbfs,
        proof2_dropout_biharmonic_healing_pass,
        proof2_dropout_recovery_gain_db,
        proof2_intact_outside_max_diff,
        proof3_brickwall_rosetta_completion_pass,
        proof3_healed_upper_partials: tel_p3.healed_upper_partials,
        proof3_upper_band_restoration_db,
        proof4_passivity_and_law26_vibrato_pass,
        proof4_max_passive_energy_delta: max_passive,
        proof4_stretched_vibrato_rate_hz,
        proof4_vibrato_rate_error_hz,
    }
}
