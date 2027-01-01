// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `capture`.
use super::*;
#[test]
fn virtual_mic_and_room_change_paths_not_direct_timing() {
    let mut s = Setup::default();
    let a = predict(s);
    let x = vec![0.0; 4000];
    assert_eq!(render(&x, 48000, s), x);
    let mut impulse = x;
    impulse[30] = 1.0;
    let y = render(&impulse, 48000, s);
    assert_eq!(y.len(), impulse.len());
    assert!((y[30] - 1.).abs() < 1e-5);
    assert!(y[31..].iter().any(|v| v.abs() > 0.001));
    s.room = Room::Hall;
    assert!(predict(s).last_path_ms > a.last_path_ms);
    let b = predict(s);
    s.mic = Mic::Omni;
    assert!(predict(s).reflected_path_db.unwrap() > b.reflected_path_db.unwrap());
    s.room = Room::Direct;
    assert_eq!(render(&impulse, 48000, s), impulse);
}
#[test]
fn catalog_surfaces_size_and_signed_capsule_are_independent() {
    let base = Setup::default();
    let metal = Setup {
        custom_materials: Some([Material::MetalLike; 3]),
        ..base
    };
    let a = predict(base);
    let b = predict(metal);
    assert_eq!(a.distance_m, b.distance_m);
    assert_eq!(a.first_reflection_ms, b.first_reflection_ms);
    assert!(b.reflected_path_db.unwrap() > a.reflected_path_db.unwrap() + 6.);
    let big = Setup {
        custom_dimensions: Some([12., 9., 5.5]),
        ..base
    };
    assert!(predict(big).last_path_ms > predict(base).last_path_ms);
    assert_eq!(Mic::FigureEight.pressure(-1.), -1.);
    assert_eq!(Mic::Cardioid.pressure(-1.), 0.);
    let open = Setup {
        room: Room::Open,
        ..base
    };
    assert_eq!(paths(open).1.len(), 2);
}
#[test]
fn stereo_cues_do_not_replace_left_channel() {
    struct TempFileGuard(std::path::PathBuf);
    impl Drop for TempFileGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let file = TempFileGuard(
        std::env::temp_dir().join(format!("spectral-cues-{}-{nanos}.wav", std::process::id())),
    );
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 48000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut w = hound::WavWriter::create(&file.0, spec).unwrap();
    for x in [0.5f32, -0.5, 0.25, -0.25] {
        w.write_sample(x).unwrap();
        w.write_sample(x * 0.5).unwrap();
    }
    w.finalize().unwrap();
    let (_, l, r) = load_wav_for_capture(&file.0).unwrap();
    assert_eq!(l, [0.5, -0.5, 0.25, -0.25]);
    assert!((r.left_minus_right_db.unwrap() - 6.0206).abs() < 1e-4);
    assert!((r.lr_similarity.unwrap() - 1.).abs() < 1e-6);
}
#[test]
fn studio_rig_single_variable_changes_produce_real_acoustic_differences() {
    use crate::studio_catalog::*;
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let rate = 48000;
    let mut impulse = vec![0.0_f32; 4800];
    impulse[40] = 0.8;

    let base = StudioRig::default();
    let y_base = render_studio_rig(&impulse, rate, &base, &sources, &mics, &surfaces);
    let p_base = predict_studio_rig(&base, &sources, &mics, &surfaces);

    // 1. Visual-only toggles (unit + Patterns overlay) MUST NOT change audio.
    let mut visual_only = base.clone();
    visual_only.unit = Unit::Millimetres;
    visual_only.show_patterns = true;
    assert_eq!(
        render_studio_rig(&impulse, rate, &visual_only, &sources, &mics, &surfaces),
        y_base
    );

    // 2. Geometry change (Small -> Large) lengthens wall reflection paths & changes tail audio
    // (floor bounce at identical source/mic Z height remains the earliest bounce).
    let mut large = base.clone();
    large.apply_preset(RoomPreset::Large);
    let p_large = predict_studio_rig(&large, &sources, &mics, &surfaces);
    assert!(p_large.first_reflection_ms.unwrap() >= p_base.first_reflection_ms.unwrap());
    assert!(p_large.last_path_ms > p_base.last_path_ms);
    assert_ne!(
        render_studio_rig(&impulse, rate, &large, &sources, &mics, &surfaces),
        y_base
    );

    // 3. Material change (2" Wedge Foam -> Oak Wood -> Rough Concrete -> Sheet Steel) monotonically raises reflection energy.
    let mut prev_db = p_base.reflected_path_db.unwrap();
    for mat_idx in [15usize, 21usize, 28usize] {
        let mut mrig = base.clone();
        mrig.surface_faces = [mat_idx; 6];
        let pm = predict_studio_rig(&mrig, &sources, &mics, &surfaces);
        assert!(
            pm.reflected_path_db.unwrap() > prev_db,
            "expected material {mat_idx} reflection dB {} > {prev_db}",
            pm.reflected_path_db.unwrap()
        );
        prev_db = pm.reflected_path_db.unwrap();
        assert_ne!(
            render_studio_rig(&impulse, rate, &mrig, &sources, &mics, &surfaces),
            y_base
        );
    }

    // 4. Aim change (0 deg toward source -> 90 deg off-axis) changes pickup without moving mic!
    let mut aimed = base.clone();
    aimed.mics[0].aim.follow_source = false;
    aimed.mics[0].aim.heading_z_deg = 90.0;
    let p_90 = predict_studio_rig(&aimed, &sources, &mics, &surfaces);
    assert_eq!(aimed.active_mic().offset_m, base.active_mic().offset_m);
    assert!(p_90.direct_pickup_gain < p_base.direct_pickup_gain - 0.3);
    let y_90 = render_studio_rig(&impulse, rate, &aimed, &sources, &mics, &surfaces);
    assert_ne!(y_90, y_base);

    // 5. Open field has ground reflection only (reflection_count == 1).
    let mut open = base.clone();
    open.apply_preset(RoomPreset::Open);
    let p_open = predict_studio_rig(&open, &sources, &mics, &surfaces);
    assert_eq!(p_open.reflection_count, 1);

    // 6. 6-band DRR path proxy reflects 2-inch wedge foam strong HF absorption vs LF reflection
    assert!(p_base.six_band_drr_db[0].is_some());
    assert!(
        p_base.six_band_drr_db[3].is_none(),
        "2-inch foam 1 kHz absorption > 1.0 clamps reflectance to 0 -> no 1 kHz reflection energy"
    );
}

#[test]
fn opt_in_three_stage_studio_capture_connects_96khz_bezier_rebody_and_preserves_bypass_identity() {
    use crate::book_priors::ThreeStageSessionConfig;
    use crate::vector_bezier::MonotoneBezierCurve;

    let rate = 96_000_u32;
    let f0_curve =
        MonotoneBezierCurve::from_keyframes(&[(0.0, 220.0), (0.04, 221.5), (0.08, 220.0)]).unwrap();
    let amp_curve =
        MonotoneBezierCurve::from_keyframes(&[(0.0, 0.05), (0.02, 0.45), (0.08, 0.12)]).unwrap();

    let n_samples = 7_680_usize;
    let mut phase = 0.0_f64;
    let mut dry_96k = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f64 / f64::from(rate);
        let hz = f0_curve.eval_at(t);
        let amp = amp_curve.eval_at(t);
        phase = (phase + std::f64::consts::TAU * hz / f64::from(rate))
            .rem_euclid(std::f64::consts::TAU);
        dry_96k.push((amp * phase.sin()) as f32);
    }

    let bypass_cfg = ThreeStageSessionConfig {
        explicit_book_prior_id: Some("guarneri_1735_plowden_violin".to_owned()),
        enable_virtual_room_and_mic_out: false,
        ..ThreeStageSessionConfig::default()
    };
    let guard = analyze_three_stage_input_guard(&bypass_cfg, 220.0, 0.55);
    assert_eq!(
        guard.resolved_stage1_prior_id,
        Some("guarneri_1735_plowden_violin")
    );

    let dry_passthrough = render_three_stage_studio_capture(&dry_96k, rate, &bypass_cfg);
    assert_eq!(dry_passthrough.audio_mono, dry_96k);

    let mut active_cfg = bypass_cfg;
    active_cfg.enable_virtual_room_and_mic_out = true;
    active_cfg.character_macro_id = Some("natural".to_owned());
    let studio_out = render_three_stage_studio_capture(&dry_96k, rate, &active_cfg);
    assert!(studio_out.audio_mono.len() > dry_96k.len());
    assert!(studio_out.audio_mono.iter().all(|s| s.is_finite()));
    assert!(studio_out.integrated_lufs.is_finite());
    assert_ne!(&studio_out.audio_mono[..dry_96k.len()], &dry_96k[..]);
}

#[test]
fn edge_case_nan_subnormal_and_zero_rate_inputs_remain_finite_across_capture_paths() {
    for mic in Mic::CATALOG {
        let g = mic.pressure(f32::NAN);
        assert!(g.is_finite(), "Mic::pressure(NaN) must stay finite");
    }

    let dirty = [
        0.25_f32,
        f32::NAN,
        1.0e-40_f32,
        f32::INFINITY,
        -0.15_f32,
        f32::NEG_INFINITY,
    ];
    let assert_clean = |buf: &[f32], label: &str| {
        for (idx, &s) in buf.iter().enumerate() {
            assert!(s.is_finite(), "{label}[{idx}] must be finite, got {s}");
            assert!(
                s == 0.0 || s.abs() >= f32::MIN_POSITIVE,
                "{label}[{idx}] leaked IEEE-754 f32 subnormal {s:e}"
            );
        }
    };

    assert_clean(&render(&dirty, 48_000, Setup::default()), "studio_render");
    assert_clean(
        &render_with_tail(&dirty, 48_000, Setup::default()),
        "studio_render_tail",
    );
    assert_clean(
        &render(
            &dirty,
            48_000,
            Setup {
                room: Room::Direct,
                ..Setup::default()
            },
        ),
        "direct_render",
    );
    assert_clean(&render(&dirty, 0, Setup::default()), "zero_rate_render");

    let (hr_nan, gain_nan) = enforce_editing_headroom(&dirty, f32::NAN);
    assert_eq!(gain_nan, 1.0);
    assert_clean(&hr_nan, "headroom_nan_ceiling");

    let (hr_sub, _) = enforce_editing_headroom(&[2.0_f32, 1.5e-38_f32], 0.5);
    assert_clean(&hr_sub, "headroom_scaled_subnormal");
    assert_eq!(hr_sub[1], 0.0);

    for &bad_rate in &[0_u32, 1, u32::MAX] {
        assert_clean(
            &render_natural_amp_mic(&dirty, bad_rate),
            "natural_amp_bad_rate",
        );
        assert_clean(
            &render_digital_direct(&dirty, bad_rate),
            "digital_direct_bad_rate",
        );
        assert_clean(
            &render_analog_circuit(&dirty, bad_rate),
            "analog_circuit_bad_rate",
        );
    }
}

#[test]
fn non_finite_tail_and_flat_ideal_subnormal_guards_hold() {
    assert!(trailing_window_peak(&[0.0_f32, f32::NAN, 0.0_f32], 3).is_infinite());
    assert!(trailing_window_peak(&[0.0_f32, f32::INFINITY, 0.0_f32], 3).is_infinite());

    let mut dst = f32::MAX;
    add_late_f32(&mut dst, f64::from(f32::MAX));
    assert!(dst.is_finite());

    let mut tiny_dst = 0.0_f32;
    add_late_f32(&mut tiny_dst, 1.0e-20);
    assert_eq!(tiny_dst, 0.0);

    let flat_out = apply_mic_profile(
        &[0.1_f32, f32::NAN, 1.0e-40_f32, 1.0e-18_f32, -0.2_f32],
        48_000,
        crate::studio_catalog::MicRendererProfile::FlatIdeal,
    );
    assert_eq!(flat_out, vec![0.1_f32, 0.0, 0.0, 0.0, -0.2_f32]);
}

#[test]
fn studio_rig_clamps_extreme_sample_rates_for_mono_and_stereo_tail_status() {
    use crate::studio_catalog::{mic_catalog, source_catalog, surface_catalog, StudioRig, Timing};
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let rig = StudioRig::default();
    let input = [0.25_f32; 64];

    let (mono_max, status_max) = render_studio_rig_with_timing_order_and_status(
        &input,
        u32::MAX,
        &rig,
        &sources,
        &mics,
        &surfaces,
        Timing::Physical,
        true,
        0.0,
        true,
        4,
    );
    let (mono_384k, status_384k) = render_studio_rig_with_timing_order_and_status(
        &input,
        384_000,
        &rig,
        &sources,
        &mics,
        &surfaces,
        Timing::Physical,
        true,
        0.0,
        true,
        4,
    );
    assert_eq!(mono_max, mono_384k);
    assert_eq!(status_max, status_384k);
    assert!(status_max.tail_complete);

    let (stereo_max, st_status_max) = render_studio_rig_stereo_with_timing_and_status(
        &input,
        u32::MAX,
        &rig,
        &sources,
        &mics,
        &surfaces,
        Timing::Physical,
        true,
        0.0,
        true,
    );
    let (stereo_384k, st_status_384k) = render_studio_rig_stereo_with_timing_and_status(
        &input,
        384_000,
        &rig,
        &sources,
        &mics,
        &surfaces,
        Timing::Physical,
        true,
        0.0,
        true,
    );
    assert_eq!(stereo_max, stereo_384k);
    assert_eq!(st_status_max, st_status_384k);
    assert!(st_status_max.tail_complete);
}
