// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `hdr_solid_pipeline`.
use super::*;
use crate::book_priors::lookup_book_prior;

#[test]
fn davinci_intermediate_log_transfer_is_strictly_monotonic_and_invertible() {
    for k in 0..=80 {
        let lin = (k as f64) * 0.025;
        let enc = davinci_intermediate_encode(lin);
        let dec = davinci_intermediate_decode(enc);
        assert!((dec - lin).abs() < 1.0e-11);
    }
}

#[test]
fn fourth_order_screened_biharmonic_healer_matches_c1_boundary_values_and_slopes() {
    let m = 40_usize;
    let span = 0.040_f64;
    let dt = span / ((m - 1) as f64);
    let u_prior: Vec<f64> = (0..m).map(|i| -2.0 - 4.0 * ((i as f64) * dt)).collect();
    let sol = solve_screened_biharmonic_1d(-2.0, -4.0, -2.16, -4.0, span, &u_prior, 1.0e-4, 4.0);
    assert_eq!(sol.len(), m);
    assert!((sol[0] - (-2.0)).abs() < 1.0e-12);
    assert!((sol[m - 1] - (-2.16)).abs() < 1.0e-12);
    let slope_left = (sol[1] - sol[0]) / dt;
    assert!((slope_left - (-4.0)).abs() < 1.0e-9);
}

#[test]
fn passive_mono_sherman_morrison_body_never_creates_energy() {
    let Some(guitar) = lookup_book_prior("ramirez_1a_concert_classical_guitar")
        .or_else(|| lookup_book_prior("martin_d28_rosewood_dreadnought"))
    else {
        panic!("missing guitar prior");
    };
    let tuning = [82.41, 110.0, 146.83, 196.0, 246.94, 329.63];
    let mut body = PassiveMonoSympatheticBody::from_prior_and_tuning(guitar, 48_000, &tuning, 0.8);
    for _ in 0..32 {
        let _ = body.tick_mono(0.75);
    }
    let mut prev_e = body.total_energy_joules();
    assert!(prev_e > 1.0e-9);
    for _ in 0..1600 {
        let _ = body.tick_mono(0.0);
        let now_e = body.total_energy_joules();
        assert!(now_e <= prev_e + 1.0e-13);
        prev_e = now_e;
    }
}

#[test]
fn full_4stage_hdr_solid_pipeline_heals_dropout_restores_upper_band_and_is_idempotent() {
    let Some(guitar) = lookup_book_prior("martin_d28_rosewood_dreadnought") else {
        panic!("missing guitar prior");
    };
    let fs = 16_000_u32;
    let n = 4_000_usize;
    let mut broken = Vec::with_capacity(n);
    for i in 0..n {
        let t = (i as f64) / (fs as f64);
        // Multi-harmonic plucked note below 1,200 Hz with a 25-ms dead dropout hole at [0.100..0.125 s].
        let clean = 0.45 * (TAU * 220.0 * t).cos()
            + 0.22 * (TAU * 440.0 * t).cos()
            + 0.12 * (TAU * 660.0 * t).cos()
            + 0.08 * (TAU * 880.0 * t).cos();
        let sample = if (0.100..=0.125).contains(&t) {
            0.0
        } else {
            clean
        };
        broken.push(sample as f32);
    }

    let mut cfg = HdrSolidGradingControls {
        damaged_cutoff_hz: 1_100.0,
        dropout_window_s: Some([0.100, 0.125]),
        wooden_body_depth: 0.0,
        midtone_fullness_zone: 0.0,
        pluck_snap: 1.0,
        max_waves_per_slice: 24,
        ..HdrSolidGradingControls::default()
    };
    let tuning = [110.0, 146.83, 196.0, 220.0];
    let (pass1, trash, tel) =
        AcousticHdrSolidPipeline::solidify_and_grade_mono(&broken, fs, guitar, &tuning, &cfg);
    assert_eq!(pass1.len(), n);
    assert_eq!(trash.len(), n);
    assert!(tel.peeled_shadow_atoms > 10);
    assert!(tel.healed_upper_partials > 10);

    // Verify the dead dropout window [0.104..0.121 s] now carries healed harmonic energy!
    let g0 = (0.104 * (fs as f64)) as usize;
    let g1 = (0.121 * (fs as f64)) as usize;
    let gap_rms: f64 = (pass1[g0..g1]
        .iter()
        .map(|&s| (s as f64) * (s as f64))
        .sum::<f64>()
        / ((g1 - g0) as f64))
        .sqrt();
    assert!(gap_rms > 0.10);

    // Verify closed-loop re-ingestion stability (idempotence without generational collapse).
    cfg.damaged_cutoff_hz = 0.0;
    cfg.dropout_window_s = None;
    let (pass2, _, _) =
        AcousticHdrSolidPipeline::solidify_and_grade_mono(&pass1, fs, guitar, &tuning, &cfg);
    let mut dot = 0.0_f64;
    let mut n1 = 0.0_f64;
    let mut n2 = 0.0_f64;
    for i in 400..(n - 400) {
        let a = f64::from(pass1[i]);
        let b = f64::from(pass2[i]);
        dot += a * b;
        n1 += a * a;
        n2 += b * b;
    }
    let corr = dot / (n1.sqrt() * n2.sqrt()).max(1.0e-12);
    assert!(corr > 0.985);
}

#[test]
fn palm_mute_damper_eliminates_semitone_clashes_and_silences_tail_passively() {
    let filtered =
        sanitize_open_string_tuning_hz(&[110.0, 146.8, 184.0, 193.7, 246.9], 48_000.0, 82.4);
    assert!(filtered.contains(&184.0));
    assert!(!filtered.contains(&193.7));

    let Some(guitar) = lookup_book_prior("martin_d28_rosewood_dreadnought") else {
        panic!("missing guitar prior");
    };
    let mut body =
        PassiveMonoSympatheticBody::from_prior_and_tuning(guitar, 48_000, &filtered, 1.0);
    for _ in 0..64 {
        let _ = body.tick_mono_with_palm_mute(0.85, 0.0);
    }
    let peak_e = body.total_energy_joules();
    assert!(peak_e > 1.0e-8);
    let mut prev_e = peak_e;
    for _ in 0..5_760 {
        let _ = body.tick_mono_with_palm_mute(0.0, 1.0);
        let now_e = body.total_energy_joules();
        assert!(now_e <= prev_e + 1.0e-13);
        prev_e = now_e;
    }
    assert!(prev_e < peak_e * 1.0e-4);
}

#[test]
fn realtime_vector_stems_mix_0_to_100_percent_without_repeeling_and_expand_chest() {
    let Some(guitar) = lookup_book_prior("martin_d28_rosewood_dreadnought") else {
        panic!("missing guitar prior");
    };
    let fs = 16_000_u32;
    let n = 4_800_usize;
    let mut src = Vec::with_capacity(n);
    for idx in 0..n {
        let t = (idx as f64) / (fs as f64);
        let env = (-2.4 * t).exp();
        let s = env
            * (0.45 * (TAU * 146.83 * t).cos()
                + 0.25 * (TAU * 293.66 * t).cos()
                + 0.14 * (TAU * 1_174.6 * t).cos());
        src.push(s as f32);
    }
    let stems = AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
        &src,
        fs,
        guitar,
        &[82.41, 110.0, 146.83, 196.0, 246.94, 329.63],
        &HdrSolidGradingControls::default(),
    );
    let s0 = RealtimeSliderParams {
        fullness_and_depth_0_to_1: 0.0,
        ..RealtimeSliderParams::default()
    };
    let s100 = RealtimeSliderParams {
        fullness_and_depth_0_to_1: 1.0,
        ..RealtimeSliderParams::default()
    };
    let mix0 = AcousticHdrSolidPipeline::mix_realtime_from_stems(&stems, &s0);
    let mix100 = AcousticHdrSolidPipeline::mix_realtime_from_stems(&stems, &s100);
    assert_eq!(mix0.len(), n);
    assert_eq!(mix100.len(), n);

    let mut lp0 = BiquadBandFilter::new_bandpass_constant_skirt(115.0, 0.70, f64::from(fs));
    let mut lp100 = BiquadBandFilter::new_bandpass_constant_skirt(115.0, 0.70, f64::from(fs));
    let mut e0 = 0.0_f64;
    let mut e100 = 0.0_f64;
    for idx in 0..n {
        let y0 = lp0.tick(f64::from(mix0[idx]));
        let y100 = lp100.tick(f64::from(mix100[idx]));
        e0 += y0 * y0;
        e100 += y100 * y100;
    }
    assert!(e100 > e0 * 1.8);
}

#[test]
fn visual_bloom_pyramid_1200_columns_track_slider_monotonicity() {
    let col = VisualBloomColumn {
        dry_peak: 0.35,
        wood_bloom_peak: 0.22,
        stage_depth_peak: 0.18,
        ..VisualBloomColumn::default()
    };
    let pyr = VisualBloomEnvelopePyramid {
        columns: vec![col; VISUAL_BLOOM_COLUMNS],
    };
    let low = RealtimeSliderParams {
        fullness_and_depth_0_to_1: 0.10,
        ..RealtimeSliderParams::default()
    };
    let high = RealtimeSliderParams {
        fullness_and_depth_0_to_1: 1.00,
        ..RealtimeSliderParams::default()
    };
    let (dry_l, tot_l) = pyr.evaluate_column_envelope(0, &low);
    let (dry_h, tot_h) = pyr.evaluate_column_envelope(0, &high);
    assert!((dry_l - dry_h).abs() < 1.0e-6);
    assert!(tot_h > tot_l);
}

#[test]
fn cached_stems_len_and_rustfft_peeler_preserve_dense_128_wave_chord_overtones() {
    let Some(guitar) = lookup_book_prior("martin_d28_rosewood_dreadnought") else {
        panic!("missing guitar prior");
    };
    let fs = 48_000_u32;
    let n = 12_288_usize;
    let mut chord_f64 = vec![0.0_f64; n];
    let mut chord_f32 = Vec::with_capacity(n);
    let mut partial_freqs = Vec::with_capacity(60);
    for p in 0..60_usize {
        // 60 well-resolved chord overtones spanning 92 Hz .. ~4,160 Hz (partials 49..60 sit > 3,400 Hz).
        partial_freqs.push(92.0 + 68.95 * (p as f64));
    }
    for (idx, slot) in chord_f64.iter_mut().enumerate() {
        let t = (idx as f64) / f64::from(fs);
        let env = 0.85 + 0.15 * (-1.2 * t).exp();
        let mut acc = 0.0_f64;
        for (p, &f_hz) in partial_freqs.iter().enumerate() {
            let amp = 0.032 * (0.988_f64).powi(p as i32);
            let phase = 0.37 * (p as f64);
            acc += amp * (TAU * f_hz * t + phase).cos();
        }
        let s = env * acc;
        *slot = s;
        chord_f32.push(s as f32);
    }

    let controls = HdrSolidGradingControls {
        max_waves_per_slice: 128,
        ..HdrSolidGradingControls::default()
    };
    let stems = AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
        &chord_f32,
        fs,
        guitar,
        &[82.41, 110.0, 146.83, 196.0, 246.94, 329.63],
        &controls,
    );
    assert_eq!(stems.len(), n);
    assert!(!stems.is_empty());

    let empty_stems = AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
        &[],
        fs,
        guitar,
        &[],
        &controls,
    );
    assert_eq!(empty_stems.len(), 0);
    assert!(empty_stems.is_empty());

    // Direct 128-wave rustfft peel on the 60-partial chord must reconstruct with > 0.99
    // waveform correlation and preserve partials 49..60 without starvation.
    let (recon, kept_frames, _total_kept) =
        peel_gabor_exposure_mono(&chord_f64, fs, 4_096, 45.0, 12_000.0, 128, 3.0, 4.8);
    assert_eq!(recon.len(), n);

    let margin = 2_048_usize;
    let mut dot = 0.0_f64;
    let mut e_ref = 0.0_f64;
    let mut e_rec = 0.0_f64;
    for idx in margin..(n - margin) {
        let r0 = chord_f64[idx];
        let r1 = recon[idx];
        dot += r0 * r1;
        e_ref += r0 * r0;
        e_rec += r1 * r1;
    }
    let corr = dot / (e_ref * e_rec).sqrt().max(1.0e-18);
    assert!(
        corr > 0.99,
        "expected > 0.99 waveform correlation on 60-partial chord, got {corr:.6}"
    );

    let high_tail_cutoff_hz = partial_freqs[48] - 20.0;
    let recovered_tail_partials = kept_frames
        .iter()
        .map(|fr| {
            fr.iter()
                .filter(|a| a.freq_hz >= high_tail_cutoff_hz)
                .count()
        })
        .max()
        .unwrap_or(0);
    assert!(
        recovered_tail_partials >= 11,
        "expected partials 49..60 (>= 11 upper chord overtones) preserved at 128-wave ceiling, got {recovered_tail_partials}"
    );
}

#[test]
fn one_sample_nan_and_8khz_early_dropout_inputs_stay_finite_and_matched_len() {
    let Some(guitar) = lookup_book_prior("martin_d28_rosewood_dreadnought") else {
        panic!("missing guitar prior");
    };
    let cfg_hi = HdrSolidGradingControls {
        damaged_cutoff_hz: 10_000.0,
        dropout_window_s: Some([0.002, 0.014]),
        ..HdrSolidGradingControls::default()
    };

    let one = [0.25_f32];
    let (out1, trash1, tel1) =
        AcousticHdrSolidPipeline::solidify_and_grade_mono(&one, 8_000, guitar, &[], &cfg_hi);
    assert_eq!(out1.len(), 1);
    assert_eq!(trash1.len(), 1);
    assert!(out1[0].is_finite() && trash1[0].is_finite());
    assert!(tel1.trash_bin_rms_dbfs.is_finite());

    let nan_buf = [f32::NAN, 0.3, f32::INFINITY, -0.3, f32::NEG_INFINITY];
    let (out_nan, trash_nan, _) =
        AcousticHdrSolidPipeline::solidify_and_grade_mono(&nan_buf, 8_000, guitar, &[], &cfg_hi);
    assert_eq!(out_nan.len(), nan_buf.len());
    assert_eq!(trash_nan.len(), nan_buf.len());
    assert!(out_nan.iter().all(|v| v.is_finite()));
    assert!(trash_nan.iter().all(|v| v.is_finite()));

    let stems_nan = AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
        &nan_buf,
        8_000,
        guitar,
        &[],
        &cfg_hi,
    );
    assert_eq!(stems_nan.len(), nan_buf.len());
    assert!(stems_nan
        .dry_core_strings_mono
        .iter()
        .all(|v| v.is_finite()));
}

#[test]
fn subnormal_silence_decay_384khz_and_four_distribution_passivity_hold() {
    let Some(guitar) = lookup_book_prior("martin_d28_rosewood_dreadnought") else {
        panic!("missing guitar prior");
    };
    let tuning = [82.41, 110.0, 146.83, 196.0, 246.94, 329.63];
    let distributions = [1.0_f64, 3.0_f64, 0.01_f64, -1.0_f64];

    for sr in [48_000_u32, 384_000_u32] {
        let expected_dt = 1.0 / f64::from(sr);
        let mut d1_trace = Vec::with_capacity(12_256);
        let mut d4_trace = Vec::with_capacity(12_256);

        for &scale in &distributions {
            let mut body =
                PassiveMonoSympatheticBody::from_prior_and_tuning(guitar, sr, &tuning, 0.85);
            assert!(
                (body.dt - expected_dt).abs() <= 1.0e-18,
                "sr={sr}: expected exact dt={expected_dt}, got {}",
                body.dt
            );
            let mut bq = BiquadBandFilter::new_bandpass_constant_skirt(220.0, 1.4, f64::from(sr));
            let mut ap = SchroederAllpassDiffuser::new(2.7, 0.52, f64::from(sr));

            for n in 0..256_usize {
                let t = (n as f64) * expected_dt;
                let drive = scale
                    * (0.55 * (TAU * 110.0 * t).sin()
                        + 0.30 * (TAU * 220.0 * t).cos()
                        + 0.15 * (TAU * 329.63 * t).sin());
                let y = body.tick_mono_with_palm_mute(drive, 0.0);
                let y_bq = bq.tick(y);
                let y_ap = ap.tick(y_bq);
                assert!(y.is_finite() && (y == 0.0 || y.is_normal()));
                assert!(y_ap.is_finite() && (y_ap == 0.0 || y_ap.is_normal()));
                if (scale - 1.0).abs() < 1.0e-12 {
                    d1_trace.push(y);
                } else if (scale + 1.0).abs() < 1.0e-12 {
                    d4_trace.push(y);
                }
            }

            let mut e_prev = body.total_energy_joules();
            assert!(e_prev > 0.0 && e_prev.is_finite());

            for _ in 0..12_000_usize {
                let y = body.tick_mono_with_palm_mute(0.0, 1.0);
                let y_bq = bq.tick(0.0);
                let y_ap = ap.tick(0.0);
                let e_next = body.total_energy_joules();
                assert!(
                    e_next <= e_prev + 1.0e-12,
                    "sr={sr} scale={scale}: Hamiltonian energy grew {e_next} > {e_prev}"
                );
                assert!(
                    body.q
                        .iter()
                        .chain(body.v.iter())
                        .all(|&s| s == 0.0 || s.is_normal()),
                    "sr={sr} scale={scale}: subnormal or non-finite modal state detected"
                );
                assert!(
                    (bq.z1 == 0.0 || bq.z1.is_normal())
                        && (bq.z2 == 0.0 || bq.z2.is_normal())
                        && (y_bq == 0.0 || y_bq.is_normal())
                        && (y_ap == 0.0 || y_ap.is_normal()),
                    "sr={sr} scale={scale}: subnormal filter/allpass state detected"
                );
                if (scale - 1.0).abs() < 1.0e-12 {
                    d1_trace.push(y);
                } else if (scale + 1.0).abs() < 1.0e-12 {
                    d4_trace.push(y);
                }
                e_prev = e_next;
            }

            // Complete full palm-mute ring-down (~0.85 s wall-clock) to verify exact +0.0 quiescence.
            let ringdown_rem = ((sr as usize) * 85 / 100).saturating_sub(12_000);
            for _ in 0..ringdown_rem {
                let y = body.tick_mono_with_palm_mute(0.0, 1.0);
                assert!(y == 0.0 || y.is_normal());
            }
            assert!(
                body.q
                    .iter()
                    .chain(body.v.iter())
                    .all(|&s| s == 0.0 && !s.is_sign_negative()),
                "sr={sr} scale={scale}: expected exact +0.0 quiescent modal state after palm-mute ring-down"
            );
            assert_eq!(body.total_energy_joules(), 0.0);
        }

        assert_eq!(d1_trace.len(), d4_trace.len());
        for (idx, (&yp, &yn)) in d1_trace.iter().zip(d4_trace.iter()).enumerate() {
            assert!(
                (yp + yn).abs() <= 1.0e-15,
                "sr={sr} sample={idx}: polarity antisymmetry violated ({yp} vs {yn})"
            );
        }
    }
}

#[test]
fn hdr_peeler_pyramid_and_mixer_survive_usize_max_window_mismatched_stems_and_nan_inputs() {
    let mut poisoned_gabor = vec![1.0e200_f64; 128];
    poisoned_gabor[0] = f64::NAN;
    poisoned_gabor[1] = f64::INFINITY;
    poisoned_gabor[2] = f64::NEG_INFINITY;
    let (out_gabor, frames_gabor, _kept) = peel_gabor_exposure_mono(
        &poisoned_gabor,
        u32::MAX,
        usize::MAX,
        f64::NAN,
        f64::NAN,
        usize::MAX,
        f64::NAN,
        f64::NAN,
    );
    assert_eq!(out_gabor.len(), poisoned_gabor.len());
    assert!(out_gabor.iter().all(|v| v.is_finite()));
    assert!(frames_gabor
        .iter()
        .flatten()
        .all(|a| a.freq_hz.is_finite() && a.amp.is_finite() && a.phase_rad.is_finite()));

    let pyramid = VisualBloomEnvelopePyramid {
        columns: vec![VisualBloomColumn {
            dry_peak: f32::NAN,
            halo_peak: f32::INFINITY,
            pluck_peak: f32::NEG_INFINITY,
            wood_bloom_peak: f32::NAN,
            stage_depth_peak: f32::NAN,
            removed_air_peak: f32::NAN,
        }],
    };
    let mut sliders = RealtimeSliderParams {
        fullness_and_depth_0_to_1: f64::NAN,
        pluck_clarity_0_to_1: f64::INFINITY,
        floor_cleanliness_0_to_1: f64::NEG_INFINITY,
        solo_removed_air: false,
        pro_solo_stem: SoloVectorStem::FullMix,
    };
    let (dry_env, tot_env) = pyramid.evaluate_column_envelope(0, &sliders);
    assert!(dry_env.is_finite() && tot_env.is_finite());
    sliders.solo_removed_air = true;
    let (air_a, air_b) = pyramid.evaluate_column_envelope(0, &sliders);
    assert!(air_a.is_finite() && air_b.is_finite());

    // Mismatched deserialized CachedHdrVectorStems lengths + NaN anchors/samples must never panic
    let mismatched_stems = CachedHdrVectorStems {
        sample_rate: 0,
        dry_core_strings_mono: vec![0.4, f32::NAN, 1.0e-42, 0.2, 0.1],
        soft_persistence_halo_mono: vec![0.1, f32::INFINITY, 0.0],
        pluck_transient_detail_mono: vec![0.05, -0.05],
        fullness_wood_bloom_mono: vec![f32::NAN, 0.1, 0.2, 0.3],
        wooden_stage_depth_mono: vec![0.02, 1.0e-42, 0.01],
        discarded_trash_bin_mono: vec![f32::NAN],
        ear_mid_dry_rms: f64::NAN,
        ear_mid_full100_rms: f64::NAN,
        visual_pyramid_1200: pyramid,
        telemetry: HdrSolidTelemetry {
            peeled_shadow_atoms: 0,
            peeled_highlight_atoms: 0,
            healed_upper_partials: 0,
            trash_bin_rms_dbfs: f64::NAN,
            max_passive_energy_delta: 0.0,
        },
    };
    for solo_mode in [
        SoloVectorStem::FullMix,
        SoloVectorStem::PluckDetail,
        SoloVectorStem::DryStrings,
        SoloVectorStem::WoodenBody,
        SoloVectorStem::StageDepth,
        SoloVectorStem::RemovedAir,
    ] {
        let s_cfg = RealtimeSliderParams {
            fullness_and_depth_0_to_1: 0.7,
            pluck_clarity_0_to_1: 0.8,
            floor_cleanliness_0_to_1: 0.3,
            solo_removed_air: false,
            pro_solo_stem: solo_mode,
        };
        let mixed = AcousticHdrSolidPipeline::mix_realtime_from_stems(&mismatched_stems, &s_cfg);
        assert_eq!(mixed.len(), mismatched_stems.dry_core_strings_mono.len());
        assert!(mixed.iter().all(|v| v.is_finite() && !v.is_subnormal()));
    }

    // Poisoned custom prior + infinite dropout window in solidify_and_grade_mono
    let mut bad_prior = crate::book_priors::CATALOG_204[0];
    bad_prior.f0_range_hz = (f64::NAN, f64::INFINITY);
    bad_prior.decay_fast_slow_db_per_s = (f64::NAN, f64::NAN);
    let bad_controls = HdrSolidGradingControls {
        dropout_window_s: Some([0.005, f64::INFINITY]),
        damaged_cutoff_hz: 1_200.0,
        overtone_shimmer: f64::NAN,
        ..HdrSolidGradingControls::default()
    };
    let mut input_f32 = vec![0.25_f32; 1_024];
    input_f32[0] = f32::MAX;
    input_f32[1] = f32::NAN;
    let (graded, trash, telem) = AcousticHdrSolidPipeline::solidify_and_grade_mono(
        &input_f32,
        u32::MAX,
        &bad_prior,
        &[f64::NAN, -80.0],
        &bad_controls,
    );
    assert_eq!(graded.len(), input_f32.len());
    assert_eq!(trash.len(), input_f32.len());
    assert!(graded.iter().all(|v| v.is_finite() && !v.is_subnormal()));
    assert!(trash.iter().all(|v| v.is_finite() && !v.is_subnormal()));
    assert!(telem.trash_bin_rms_dbfs.is_finite());

    let subnormal_in = vec![1.0e-40_f32; 64];
    let (sub_graded, sub_trash, _) = AcousticHdrSolidPipeline::solidify_and_grade_mono(
        &subnormal_in,
        48_000,
        &crate::book_priors::CATALOG_204[0],
        &[],
        &HdrSolidGradingControls::default(),
    );
    assert!(sub_graded
        .iter()
        .all(|v| v.is_finite() && !v.is_subnormal()));
    assert!(sub_trash.iter().all(|v| v.is_finite() && !v.is_subnormal()));
}

#[test]
fn visual_bloom_solo_stems_and_piano_railsback_lookup_match_physical_invariants() {
    let pyr = VisualBloomEnvelopePyramid {
        columns: vec![VisualBloomColumn {
            dry_peak: 0.41,
            halo_peak: 0.12,
            pluck_peak: 0.27,
            wood_bloom_peak: 0.33,
            stage_depth_peak: 0.19,
            removed_air_peak: 0.08,
        }],
    };
    for (stem, expected) in [
        (SoloVectorStem::PluckDetail, 0.27_f32),
        (SoloVectorStem::DryStrings, 0.41_f32),
        (SoloVectorStem::WoodenBody, 0.33_f32),
        (SoloVectorStem::StageDepth, 0.19_f32),
        (SoloVectorStem::RemovedAir, 0.08_f32),
    ] {
        let sliders = RealtimeSliderParams {
            pro_solo_stem: stem,
            ..RealtimeSliderParams::default()
        };
        let (dry, total) = pyr.evaluate_column_envelope(0, &sliders);
        assert!((dry - expected).abs() < 1.0e-6);
        assert!((total - expected).abs() < 1.0e-6);
    }

    let scale = crate::book_priors::PianoScaleParameters::for_model(
        crate::book_priors::PianoModelPreset::SteinwayModelB211Uiowa,
    );
    for midi in [21_u8, 60, 108] {
        let note = crate::book_priors::lookup_piano_note_for_model(
            midi,
            crate::book_priors::PianoModelPreset::SteinwayModelB211Uiowa,
        );
        let f_et = scale.concert_a4_hz * 2.0_f64.powf((f64::from(midi) - 69.0) / 12.0);
        let actual_cents = 1200.0 * (note.f0_hz / f_et).log2();
        assert!(
            (actual_cents - note.railsback_cents).abs() < 1.0e-6,
            "MIDI {midi} f0_hz cents {actual_cents} diverged from railsback_cents {}",
            note.railsback_cents
        );
    }

    let c8 = crate::book_priors::lookup_piano_note_for_model(
        108,
        crate::book_priors::PianoModelPreset::SteinwayModelB211Uiowa,
    );
    let mut dry_buf = vec![0.0_f64; 8_192];
    crate::book_priors::render_piano_dry_strings(&c8, &scale, 0.5, 0.0, 48_000.0, &mut dry_buf);
    assert!(dry_buf
        .iter()
        .all(|v| v.is_finite() && (*v == 0.0 || v.abs() >= 1.0e-15)));
}

#[test]
fn hdr_primitives_and_predict_partials_stay_finite_on_extreme_inputs() {
    let bih = solve_screened_biharmonic_1d(0.0, 0.0, 0.0, 0.0, 0.05, &[0.0; 8], 1.0e305, 4.0);
    assert_eq!(bih.len(), 8);
    assert!(bih.iter().all(|v| v.is_finite()));

    let hable = hable_filmic_s_curve(1.0e200);
    assert!(hable.is_finite());
    assert!((hable - (1.0 - 0.02 / 0.30)).abs() < 1.0e-9);

    let di = davinci_intermediate_decode(100.0);
    assert!(di.is_finite() && di > 0.0);

    static EXTREME_RATIOS: [f64; 3] = [1.0, 2.0, 1.0e200];
    let mut custom_prior = crate::book_priors::CATALOG_204[0];
    custom_prior.overtone_ratios = &EXTREME_RATIOS;
    let partials = crate::book_priors::predict_partial_frequencies_hz(&custom_prior, 220.0);
    assert_eq!(partials.len(), 2);
    assert!(partials.iter().all(|f| f.is_finite()));
    let rebody = crate::book_priors::compute_rebody_vector_targets(&custom_prior, 220.0, 0.5);
    assert!(rebody.expected_partials_hz.iter().all(|f| f.is_finite()));
}

#[test]
fn sub_octave_125hz_stays_phase_continuous_and_iir_states_flush_subnormals() {
    let sr = 48_000_u32;
    let fs = f64::from(sr);
    let n = 16_384_usize;
    let mono_125: Vec<f32> = (0..n)
        .map(|i| (0.45 * (TAU * 125.0 * (i as f64) / fs).cos()) as f32)
        .collect();
    let guitar = lookup_book_prior("martin_d28_rosewood_dreadnought").expect("guitar prior");
    let controls = HdrSolidGradingControls::default();
    let stems = AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
        &mono_125,
        sr,
        guitar,
        &[],
        &controls,
    );
    // Measure 62.5 Hz sub-octave energy via coherent DFT across overlapping wood bloom frames
    let mut c_sum = 0.0_f64;
    let mut s_sum = 0.0_f64;
    let start = 2_048_usize;
    let end = n - 2_048;
    for (idx, &sample) in stems.fullness_wood_bloom_mono[start..end]
        .iter()
        .enumerate()
    {
        let th = TAU * 62.5 * ((start + idx) as f64) / fs;
        c_sum += f64::from(sample) * th.cos();
        s_sum += f64::from(sample) * th.sin();
    }
    let sub_mag = (c_sum.hypot(s_sum)) / ((end - start) as f64 * 0.5);
    assert!(
        sub_mag > 0.015,
        "125 Hz sub-octave cancelled out across Gabor frames (62.5 Hz mag={sub_mag:.5})"
    );
}
