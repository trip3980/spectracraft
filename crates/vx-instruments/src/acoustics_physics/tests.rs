// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `acoustics_physics`.
use super::*;

#[test]
fn iso9613_air_absorption_increases_with_frequency_and_distance() {
    let a_125 = iso9613_air_absorption_db_per_m(125.0, 20.0, 50.0);
    let a_1k = iso9613_air_absorption_db_per_m(1000.0, 20.0, 50.0);
    let a_4k = iso9613_air_absorption_db_per_m(4000.0, 20.0, 50.0);
    // ISO 9613-1 at 20 °C, 50% RH: ~0.0004 dB/m @ 125 Hz, ~0.005 dB/m @ 1 kHz, ~0.032 dB/m @ 4 kHz
    assert!(a_125 > 0.0 && a_125 < a_1k && a_1k < a_4k);
    assert!(
        (a_4k - 0.0328).abs() < 0.008,
        "4 kHz ISO 9613-1 unexpected: {a_4k}"
    );

    let g_zero = air_absorption_amplitude_6band(0.0, 20.0, 50.0);
    assert_eq!(g_zero, [1.0; 6]);
    let g_30m = air_absorption_amplitude_6band(30.0, 20.0, 50.0);
    assert!(g_30m[5] < g_30m[0] && g_30m[5] > 0.5);
}

#[test]
fn jca_porous_reflection_returns_none_when_parameters_missing_and_valid_when_present() {
    let missing = BiotParameters::default();
    assert!(jca_reflection_magnitude(1000.0, 0.0, Some(50.0), &missing).is_none());

    // Typical 50 mm fiberglass (Owens Corning 703 class) measured JCA parameters
    let fiberglass = BiotParameters {
        porosity: Some(0.97),
        airflow_resistivity_pa_s_m2: Some(25_000.0),
        tortuosity: Some(1.06),
        vcl_um: Some(56.0),
        tcl_um: Some(119.0),
        standard_ref: "ASTM E1050".into(),
        status: "Measured".into(),
    };
    let r_125 = jca_reflection_magnitude(125.0, 0.0, Some(50.8), &fiberglass).unwrap();
    let r_2000 = jca_reflection_magnitude(2000.0, 0.0, Some(50.8), &fiberglass).unwrap();
    // Porous 2-inch fiberglass reflects much more at 125 Hz than at 2 kHz
    assert!(
        r_125 > r_2000,
        "expected r_125 ({r_125}) > r_2000 ({r_2000})"
    );
    assert!((0.0..=1.0).contains(&r_125) && (0.0..=1.0).contains(&r_2000));
}

#[test]
fn proximity_effect_is_unity_for_omni_and_boosts_low_freq_for_close_cardioid() {
    let rate = 48_000_u32;
    let low_tone: Vec<f32> = (0..4800)
        .map(|i| (0.25 * (TAU * 80.0 * i as f64 / f64::from(rate)).sin()) as f32)
        .collect();

    let mut omni = ProximityFilter::new(rate, Pattern::Omni, 0.15, 343.0);
    assert_eq!(omni.apply_slice(&low_tone), low_tone);

    let mut card_close = ProximityFilter::new(rate, Pattern::Cardioid, 0.15, 343.0);
    let mut card_far = ProximityFilter::new(rate, Pattern::Cardioid, 2.0, 343.0);
    let y_close = card_close.apply_slice(&low_tone);
    let y_far = card_far.apply_slice(&low_tone);

    let rms = |s: &[f32]| {
        (s[1200..]
            .iter()
            .map(|&v| f64::from(v) * f64::from(v))
            .sum::<f64>()
            / (s.len() - 1200) as f64)
            .sqrt()
    };
    assert!(
        rms(&y_close) > rms(&y_far) * 1.15,
        "close cardioid 80 Hz should show stronger proximity boost than far cardioid"
    );
}

#[test]
fn minimum_phase_fir_tracks_digitized_fr_curve() {
    // Synthetic +6 dB presence shelf above 3 kHz
    let pts: Vec<[f32; 2]> = vec![
        [40.0, 0.0],
        [100.0, 0.0],
        [250.0, 0.0],
        [500.0, 0.0],
        [1000.0, 0.0],
        [2000.0, 1.0],
        [4000.0, 6.0],
        [8000.0, 6.0],
        [14000.0, 0.0],
    ];
    let fir = minimum_phase_fir_from_fr_points(&pts, 48_000, 128).expect("valid FIR");
    assert_eq!(fir.len(), 128);
    assert!(fir.iter().all(|v| v.is_finite()));

    // Verify gain at 4 kHz exceeds gain at 250 Hz
    let tone = |hz: f64| -> Vec<f32> {
        (0..4096)
            .map(|i| (0.2 * (TAU * hz * i as f64 / 48_000.0).sin()) as f32)
            .collect()
    };
    let y_low = apply_fir(&tone(250.0), &fir);
    let y_hi = apply_fir(&tone(4000.0), &fir);
    let rms = |s: &[f32]| {
        (s[512..]
            .iter()
            .map(|&v| f64::from(v) * f64::from(v))
            .sum::<f64>()
            / (s.len() - 512) as f64)
            .sqrt()
    };
    assert!(
        rms(&y_hi) > rms(&y_low) * 1.5,
        "minimum-phase FIR should boost 4 kHz relative to 250 Hz"
    );
}

#[test]
fn fdn_late_room_decays_cleanly_and_returns_none_for_anechoic_room() {
    let anechoic = [[0.98; 6]; 6];
    assert!(
        LateRoomFdn::from_room_physics(48_000, [5.0, 5.0, 3.0], &anechoic, 343.0, 1.0, 0.02)
            .is_none()
    );

    let live = [[0.12; 6]; 6];
    let mut fdn = LateRoomFdn::from_room_physics(48_000, [8.0, 6.0, 3.5], &live, 343.0, 1.0, 0.025)
        .expect("live room FDN");
    let mut out = vec![0.0_f64; 48_000];
    for (i, dst) in out.iter_mut().enumerate() {
        *dst = fdn.tick(if i == 0 { 1.0 } else { 0.0 });
    }
    assert!(out.iter().all(|v| v.is_finite()));
    let early_energy: f64 = out[2000..12_000].iter().map(|v| v * v).sum();
    let late_energy: f64 = out[36_000..48_000].iter().map(|v| v * v).sum();
    assert!(
        early_energy > 1e-6,
        "FDN should produce diffuse tail energy"
    );
    assert!(
        late_energy < early_energy,
        "FDN energy must decay passively over time"
    );
}

#[test]
fn stiff_string_dispersion_and_lagrange4_weights_are_exact() {
    assert_eq!(stiff_string_ratio(5.0, 0.0), 5.0);
    assert!(stiff_string_ratio(10.0, 3.5e-4) > 10.017);
    assert_eq!(lagrange4_weights(0.0), [0.0, 1.0, 0.0, 0.0]);
    let w = lagrange4_weights(0.37);
    let sum: f64 = w.iter().sum();
    assert!((sum - 1.0).abs() < 1e-12);
}

#[test]
fn sinc16_fractional_delay_preserves_high_frequency_magnitude() {
    let w0 = sinc16_weights_phase(0.0);
    assert_eq!(w0[7], 1.0);
    assert!(w0
        .iter()
        .enumerate()
        .all(|(i, &v)| i == 7 || v.abs() < 1e-15));

    let w = sinc16_weights_phase(0.5);
    assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    // Symmetric around half-sample delay (offsets -7..+8 -> w[i] == w[15-i])
    for i in 0..8 {
        assert!((w[i] - w[15 - i]).abs() < 1e-12);
    }
    // Evaluate |H(e^{jw})| at 18 kHz / 48 kHz (worst-case frac = 0.5):
    // 16-tap windowed sinc stays within 0.25 dB while 4-tap Lagrange drops >5 dB.
    let omega = TAU * 18_000.0 / 48_000.0;
    let (mut re, mut im) = (0.0_f64, 0.0_f64);
    for (idx, &wt) in w.iter().enumerate() {
        let k = idx as f64 - 7.0;
        re += wt * (omega * k).cos();
        im -= wt * (omega * k).sin();
    }
    let mag_db = 20.0 * (re * re + im * im).sqrt().log10();
    assert!(
        mag_db.abs() < 0.25,
        "16-tap windowed sinc must preserve 18 kHz within 0.25 dB at frac=0.5, got {mag_db:+.3} dB"
    );
}

#[test]
fn stereo_fdn_is_decorrelated_and_passive() {
    let live = [[0.14; 6]; 6];
    let mut fdn = LateRoomFdn::from_room_physics(48_000, [8.0, 6.0, 3.5], &live, 343.0, 1.0, 0.025)
        .expect("live room FDN");
    let mut l = vec![0.0_f64; 24_000];
    let mut r = vec![0.0_f64; 24_000];
    for i in 0..24_000 {
        let [vl, vr] = fdn.tick_stereo(if i == 0 { 1.0 } else { 0.0 });
        l[i] = vl;
        r[i] = vr;
    }
    let el: f64 = l.iter().map(|v| v * v).sum();
    let er: f64 = r.iter().map(|v| v * v).sum();
    let cross: f64 = l.iter().zip(r.iter()).map(|(a, b)| a * b).sum();
    let corr = (cross / (el * er).sqrt().max(1e-12)).abs();
    assert!(el > 1e-6 && er > 1e-6);
    assert!(
        corr < 0.35,
        "stereo FDN L/R should be well decorrelated, got corr={corr}"
    );
}

#[test]
fn lr4_six_band_crossover_isolates_bands_with_flat_sum() {
    let mut xover = Lr4SixBandSplit::new(48_000);
    let rate = 48_000.0_f64;
    let mut b0_e = 0.0_f64;
    let mut b5_e = 0.0_f64;
    let mut sum_e = 0.0_f64;
    let mut in_e = 0.0_f64;
    for i in 0..4800 {
        let x = (TAU * 125.0 * i as f64 / rate).sin();
        let bands = xover.split(x);
        if i >= 1200 {
            b0_e += bands[0] * bands[0];
            b5_e += bands[5] * bands[5];
            let s: f64 = bands.iter().sum();
            sum_e += s * s;
            in_e += x * x;
        }
    }
    assert!(
        b0_e > b5_e * 100.0,
        "LR4 125 Hz tone should isolate cleanly into band 0"
    );
    assert!(
        (sum_e / in_e - 1.0).abs() < 0.05,
        "LR4 band sum energy should be flat"
    );
}

#[test]
fn preamp_stage_is_bit_identical_at_zero_drive_and_zero_on_silence() {
    let sig: Vec<f32> = (0..1024)
        .map(|i| (0.25 * (TAU * 440.0 * i as f64 / 48_000.0).sin()) as f32)
        .collect();
    let mut bypassed = PreampStage::new(48_000, 0.0);
    assert_eq!(bypassed.apply_slice(&sig), sig);

    let silence = vec![0.0_f32; 512];
    let mut driven = PreampStage::new(48_000, 0.65);
    assert_eq!(driven.apply_slice(&silence), silence);
    assert_ne!(driven.apply_slice(&sig), sig);
}

#[test]
fn bs1770_loudness_4x_true_peak_and_tpdf_dither_are_accurate() {
    // 1 kHz sine at -20 dBFS RMS (amp = 0.1 * sqrt(2)) -> ~-20.0 LUFS
    let amp = 0.1 * 2.0_f64.sqrt();
    let tone: Vec<f32> = (0..48_000)
        .map(|i| (amp * (TAU * 1000.0 * i as f64 / 48_000.0).sin()) as f32)
        .collect();
    let m = measure_loudness_bs1770(&[&tone], 48_000);
    assert!(
        (m.integrated_lufs - (-20.0)).abs() < 1.2,
        "1 kHz -20 dBFS RMS should read ~-20 LUFS, got {}",
        m.integrated_lufs
    );

    // Inter-sample peak test: Nyquist/2 signal sampled at +/-45° has sample peak 0.7071 but true peak ~1.0
    let isp: Vec<f32> = (0..64)
        .map(|i| (TAU * 0.25 * i as f64 + PI * 0.25).sin() as f32)
        .collect();
    let tp = measure_true_peak_4x_linear(&isp);
    assert!(
        tp > 0.90,
        "4x true peak should exceed 0.707 sample peak, got {tp}"
    );

    let q = quantize_i24_tpdf(&[0.0, 0.5, -0.5, 1.0, -1.0], 42);
    assert!(q[0].abs() <= 1);
    assert!((q[1] - 4_194_304).abs() <= 2);
    assert_eq!(q[3], 8_388_607);
}

#[test]
fn acoustics_physics_primitives_stay_finite_on_nan_inputs() {
    assert!(iso9613_air_absorption_db_per_m(1000.0, f64::NAN, f64::NAN).is_finite());
    let mut prox = ProximityFilter::new(48_000, Pattern::Cardioid, f64::NAN, f64::NAN);
    let y = prox.apply_slice(&[0.25_f32; 64]);
    assert!(y.iter().all(|v| v.is_finite()));

    assert!(LateRoomFdn::from_room_physics(
        48_000,
        [f64::NAN, 5.0, 3.0],
        &[[0.2; 6]; 6],
        343.0,
        1.0,
        0.02,
    )
    .is_none());

    assert!(lagrange4_weights(f64::NAN).iter().all(|v| v.is_finite()));
    assert!(sinc16_weights_phase(f64::NAN).iter().all(|v| v.is_finite()));
    assert!(sinc8_weights_phase(f64::NAN).iter().all(|v| v.is_finite()));

    let mut preamp = PreampStage::new(48_000, f64::NAN);
    assert_eq!(preamp.apply_slice(&[0.1_f32, -0.1]), vec![0.1_f32, -0.1]);

    for bad_fs in [0.0, -48_000.0, 20.0, f64::NAN, f64::INFINITY] {
        let mut bq = Biquad2::high_shelf(bad_fs, f64::NAN, f64::NAN, f64::NAN);
        assert!(bq.tick(0.25).is_finite());
        let mut lp = Biquad2::butterworth_lp(bad_fs, f64::INFINITY);
        assert!(lp.tick(0.25).is_finite());
    }
    assert!(ModalBodyResonator::for_source(f64::NAN, SourceRegenKind::PluckedAcoustic).is_none());
    assert!(
        ModalBodyResonator::for_source(f64::INFINITY, SourceRegenKind::PluckedAcoustic).is_none()
    );
    assert!(ModalBodyResonator::for_source(0.0, SourceRegenKind::PluckedAcoustic).is_none());
}

#[test]
fn seam08_physics_handles_8k_to_384k_micro_buffers_nan_healing_and_subnormal_free_decay() {
    // 1. Direct NaN / Inf healing in flush_subnormal, LateRoomFdn, ProximityFilter,
    //    Lr4SixBandSplit, ModalBodyResonator, synthesize_onset_transient, offaxis_6band_pressure, stiff_string_ratio
    assert_eq!(flush_subnormal(f64::NAN), 0.0);
    assert_eq!(flush_subnormal(f64::INFINITY), 0.0);
    assert_eq!(flush_subnormal(1.0e-308), 0.0);
    assert_eq!(flush_subnormal_f32(f32::NAN), 0.0);
    assert_eq!(flush_subnormal_f32(1.0e-40_f32), 0.0);
    assert_eq!(stiff_string_ratio(f64::NAN, 3.5e-4), 0.0);
    assert_eq!(
        synthesize_onset_transient(SourceRegenKind::PluckedAcoustic, f64::NAN, 0.5, 0.8),
        0.0
    );
    assert_eq!(
        synthesize_onset_transient(SourceRegenKind::PluckedAcoustic, 0.001, f64::NAN, 0.8),
        0.0
    );
    assert_eq!(
        synthesize_onset_transient(SourceRegenKind::PluckedAcoustic, 0.001, 0.5, f64::NAN),
        0.0
    );

    let tbl = PublishedOffaxisTable {
        freqs_hz: vec![125.0, 1000.0, 4000.0],
        atten_90deg_db: vec![-6.0, -6.5, -8.0],
        atten_180deg_db: vec![-18.0, -22.0, -20.0],
    };
    let off_nan = offaxis_6band_pressure(&tbl, f64::NAN, Pattern::Cardioid)
        .expect("valid table with NaN cos_theta must fall back cleanly");
    assert!(off_nan.iter().all(|g| g.is_finite()));

    // 2. Extreme rates (0, 8k, 48k, 384k, u32::MAX OOM safety) & micro-buffers (0, 1, 511)
    let live_faces = [[0.14; 6]; 6];
    for &rate in &[0_u32, 8_000, 48_000, 192_000, 384_000, u32::MAX] {
        let mut fdn =
            LateRoomFdn::from_room_physics(rate, [8.0, 6.0, 3.5], &live_faces, 343.0, 1.0, 0.020)
                .expect("live room FDN builds safely across all clamped sample rates");

        // Inject NaN and Inf directly into tick() and tick_stereo() — delay lines must self-heal!
        let y_nan = fdn.tick(f64::NAN);
        let [l_inf, r_inf] = fdn.tick_stereo(f64::INFINITY);
        let y_imp = fdn.tick(0.5);
        assert!(y_nan.is_finite() && l_inf.is_finite() && r_inf.is_finite() && y_imp.is_finite());
        for _ in 0..512 {
            let y = fdn.tick(0.0);
            assert!(y.is_finite() && !y.is_subnormal());
        }

        let mut prox = ProximityFilter::new(rate, Pattern::Figure8, 0.12, 343.0);
        assert!(prox.apply_slice(&[]).is_empty());
        assert_eq!(prox.apply_slice(&[0.25]).len(), 1);
        assert!(prox.process(f64::NAN).is_finite());
        let p511 = prox.apply_slice(&vec![0.1_f32; 511]);
        assert_eq!(p511.len(), 511);
        assert!(p511.iter().all(|s| s.is_finite() && !s.is_subnormal()));

        let mut preamp = PreampStage::new(rate, 0.55);
        assert!(preamp.apply_slice(&[]).is_empty());
        assert_eq!(preamp.apply_slice(&[f32::NAN]).len(), 1);

        let m0 = measure_loudness_bs1770(&[&[]], rate);
        let m1 = measure_loudness_bs1770(&[&[0.25_f32]], rate);
        assert!(m0.integrated_lufs.is_finite() && m1.true_peak_dbtp.is_finite());
    }

    // 3. 10,000-sample post-impulse silence decay at 384 kHz emits zero f64 or f32 subnormals
    let mut prox_384 = ProximityFilter::new(384_000, Pattern::Figure8, 0.10, 343.0);
    let mut tail_in = vec![0.0_f32; 10_200];
    tail_in[0] = 1.0e-28_f32;
    let prox_tail = prox_384.apply_slice(&tail_in);
    assert!(
        prox_tail.iter().all(|s| s.is_finite() && !s.is_subnormal()),
        "ProximityFilter 384 kHz tail must contain zero f32 subnormals"
    );

    let mut xover = Lr4SixBandSplit::new(384_000);
    let _ = xover.split(f64::NAN);
    let _ = xover.split(1.0e-28);
    for _ in 0..10_000 {
        let b = xover.split(0.0);
        assert!(b.iter().all(|v| v.is_finite() && !v.is_subnormal()));
    }

    let mut body =
        ModalBodyResonator::for_source(384_000.0, SourceRegenKind::BowedHigh).expect("body");
    let mut body_buf = vec![0.0_f64; 10_002];
    body_buf[0] = f64::NAN;
    body_buf[1] = 1.0e-28;
    body.process_inplace(&mut body_buf);
    assert!(body_buf.iter().all(|v| v.is_finite() && !v.is_subnormal()));

    // 4. Stiff-string negative/overflow harmonics & JCA infinite Biot parameter rejection
    assert_eq!(stiff_string_ratio(-3.0, 0.001), 0.0);
    assert_eq!(stiff_string_ratio(0.0, 0.001), 0.0);
    assert!(stiff_string_ratio(1.0e200, 1.0).is_finite());

    let inf_biot = BiotParameters {
        porosity: Some(0.95),
        airflow_resistivity_pa_s_m2: Some(f32::INFINITY),
        tortuosity: Some(1.05),
        vcl_um: Some(100.0),
        tcl_um: Some(200.0),
        standard_ref: "ASTM E1050".into(),
        status: "Adversarial".into(),
    };
    assert!(jca_reflection_magnitude(1000.0, 0.2, Some(50.0), &inf_biot).is_none());
    let valid_biot = BiotParameters {
        porosity: Some(0.95),
        airflow_resistivity_pa_s_m2: Some(12_000.0),
        tortuosity: Some(1.05),
        vcl_um: Some(100.0),
        tcl_um: Some(200.0),
        standard_ref: "ASTM E1050".into(),
        status: "Measured".into(),
    };
    assert!(jca_reflection_magnitude(1000.0, 0.2, Some(f32::INFINITY), &valid_biot).is_none());
    assert!(jca_reflection_magnitude(1.0e308, 0.2, Some(50.0), &valid_biot).is_none());
}
