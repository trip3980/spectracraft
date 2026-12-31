// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `studio_catalog`.
use super::*;

#[test]
fn catalogs_are_factual_and_honest_with_sm7b_baseline_at_zero() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    assert_eq!(sources.len(), 138);
    assert_eq!(surfaces.len(), 32);
    assert!(mics.len() >= 60);
    // Zero synthetic "Studio LDC Mk" models
    assert!(mics.iter().all(|m| !m.model.contains("Studio LDC Mk")));
    // SM7B baseline at index 0
    assert_eq!(mics[0].id, "shure-sm7b");
    assert_eq!(mics[0].brand, "Shure");
    assert_eq!(mics[0].model, "SM7B");
    assert!(mics[0]
        .curve_provenance
        .contains("not a measured hardware IR"));
    // 2-inch wedge foam ASTM C423 1 kHz value > 1.0 clamps to passive reflectance == 0.0
    assert_eq!(surfaces[1].id, "wedge_foam_2in");
    assert!(surfaces[1].absorption_6band[3] > 1.0);
    assert_eq!(surfaces[1].pressure_reflectance()[3], 0.0);
}

#[test]
fn six_band_complementary_splitter_sums_to_exact_unity() {
    let mut s = SixBandSplit::new(48_000);
    for i in 0..2000 {
        let x = (i as f64 * 0.137).sin() + 0.4 * (i as f64 * 0.51).cos();
        let bands = s.split(x);
        let sum: f64 = bands.iter().sum();
        assert!((sum - x).abs() < 1e-12, "unity mismatch: {sum} vs {x}");
    }
}

#[test]
fn hypercardioid_and_measured_1d_directivity_behave_honestly() {
    assert!((Pattern::Hypercardioid.pressure(1.0) - 1.0).abs() < 1e-12);
    assert!((Pattern::Hypercardioid.pressure(0.0) - 0.25).abs() < 1e-12);
    assert!((Pattern::Hypercardioid.pressure(-1.0) + 0.50).abs() < 1e-12);
    static PARTIAL: [PolarSample; 2] = [
        PolarSample {
            angle_deg: 0.0,
            pressure: 1.0,
        },
        PolarSample {
            angle_deg: 90.0,
            pressure: 0.5,
        },
    ];
    let d = Directivity::Measured1d(&PARTIAL);
    assert!((d.pressure(1.0).unwrap() - 1.0).abs() < 1e-9);
    assert!((d.pressure(0.0).unwrap() - 0.5).abs() < 1e-9);
    // Rejects angles outside supplied measured range (180 deg > 90 deg)
    assert!(d.pressure(-1.0).is_none());
}

#[test]
fn unit_changes_never_resize_physical_room_or_mic() {
    let mut rig = StudioRig::sm7b_foam_reference();
    let before_dims = rig.dimensions_m;
    let before_mic = rig.active_mic().offset_m;
    let before_fp = rig.acoustic_fingerprint();
    for u in Unit::ALL {
        rig.unit = u;
        assert_eq!(rig.dimensions_m, before_dims);
        assert_eq!(rig.active_mic().offset_m, before_mic);
        assert_eq!(rig.acoustic_fingerprint(), before_fp);
        let roundtrip = u.to_metres(u.from_metres(before_dims[0]));
        assert!((roundtrip - before_dims[0]).abs() < 1e-4);
    }
}

#[test]
fn chain_link_scales_linked_dimensions_and_leaves_unlocked_alone() {
    let mut rig = StudioRig {
        dim_linked: [true, true, false],
        ..StudioRig::default()
    };
    let h_before = rig.dimensions_m[2];
    rig.set_dimension_m(0, rig.dimensions_m[0] * 2.0);
    assert!((rig.dimensions_m[0] - 20.0 * FEET_TO_METRES).abs() < 1e-4);
    assert!((rig.dimensions_m[1] - 20.0 * FEET_TO_METRES).abs() < 1e-4);
    assert!((rig.dimensions_m[2] - h_before).abs() < 1e-6);
}

#[test]
fn rotating_and_aiming_mic_never_moves_mic_position() {
    let mut rig = StudioRig::default();
    let pos_before = rig.active_mic().offset_m;
    for dir in GridDirection::ALL {
        rig.active_mic_mut().aim.set_grid_direction(dir);
        assert_eq!(rig.active_mic().offset_m, pos_before);
    }
    rig.active_mic_mut().aim.tilt_x_deg = 22.5;
    rig.active_mic_mut().aim.roll_y_deg = 30.0;
    rig.active_mic_mut().aim.heading_z_deg = 77.0;
    rig.active_mic_mut().aim.snap_angles(15.0);
    assert_eq!(rig.active_mic().offset_m, pos_before);
    assert_eq!(rig.active_mic().aim.heading_z_deg, 75.0);
    let offset = rig.active_mic().offset_m;
    rig.active_mic_mut().aim.point_at_source(offset);
    assert_eq!(rig.active_mic().offset_m, pos_before);
    let d = rig.active_mic().aim.direction();
    assert!(
        (d[1] + 1.0).abs() < 1e-4,
        "expected pointing -Y toward source, got {d:?}"
    );
}

#[test]
fn capture_lab_single_variable_audio_and_unit_invariance() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    // Deterministic rich broadband pulse train (1200 samples @ 48 kHz = 25 ms)
    let rate = 48_000_u32;
    let dry: Vec<f32> = (0..1800)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            let env = (-t * 140.0).exp();
            (env * ((2.0 * std::f64::consts::PI * 220.0 * t).sin()
                + 0.5 * (2.0 * std::f64::consts::PI * 880.0 * t).sin()
                + 0.3 * (2.0 * std::f64::consts::PI * 2640.0 * t).sin())) as f32
        })
        .collect();

    // Start in Medium room (reflective wood/plaster surfaces) with source centered at 5 ft
    let mut base = StudioRig::default();
    base.apply_preset(RoomPreset::Medium);
    assert!((base.source_pos_m()[2] - 5.0 * FEET_TO_METRES).abs() < 1e-5);
    assert_eq!(
        RoomPreset::Open.dimensions_m(),
        [
            50. * FEET_TO_METRES,
            50. * FEET_TO_METRES,
            50. * FEET_TO_METRES
        ]
    );

    let render = |rig: &StudioRig| {
        let plan = capture_paths_6band(rig, &sources, &mics, &surfaces, 2, Timing::AlignDirect);
        render_capture_6band(&dry, rate, &plan)
    };
    let rms_diff = |a: &[f32], b: &[f32]| -> f64 {
        let sq: f64 = a
            .iter()
            .zip(b)
            .map(|(&x, &y)| (f64::from(x) - f64::from(y)).powi(2))
            .sum();
        (sq / a.len().max(1) as f64).sqrt()
    };

    let y_base = render(&base);

    // 1. Move mic -> real audio changes
    let mut moved = base.clone();
    moved.active_mic_mut().offset_m[0] += 0.9;
    assert!(rms_diff(&y_base, &render(&moved)) > 1e-4);

    // 2. Change ONE single wall material (-X left wall only) -> real audio changes; ceiling != floor
    let mut wall_changed = base.clone();
    wall_changed.surface_faces[0] = 0; // open boundary on -X only
    assert_eq!(wall_changed.surface_faces[4], base.surface_faces[4]);
    assert_eq!(wall_changed.surface_faces[5], base.surface_faces[5]);
    assert!(rms_diff(&y_base, &render(&wall_changed)) > 1e-4);

    // 3. Resize room (24 ft with Length+Width linked -> both 24 ft, Height stays 10 ft, source stays centered & 5 ft)
    let mut resized = base.clone();
    resized.dim_linked = [true, true, false];
    resized.set_dimension_m(0, 24.0 * FEET_TO_METRES);
    assert!((resized.dimensions_m[0] - 24.0 * FEET_TO_METRES).abs() < 1e-4);
    assert!((resized.dimensions_m[1] - 24.0 * FEET_TO_METRES).abs() < 1e-4);
    assert!((resized.dimensions_m[2] - 10.0 * FEET_TO_METRES).abs() < 1e-4);
    assert!((resized.source_pos_m()[0] - 12.0 * FEET_TO_METRES).abs() < 1e-4);
    assert!((resized.source_pos_m()[1] - 12.0 * FEET_TO_METRES).abs() < 1e-4);
    assert!((resized.source_pos_m()[2] - 5.0 * FEET_TO_METRES).abs() < 1e-5);
    assert!(rms_diff(&y_base, &render(&resized)) > 1e-4);

    // 4. Independent pickup pattern override -> real audio changes without changing mic model
    let mut pat_changed = base.clone();
    pat_changed.active_mic_mut().pattern_override = Some(Pattern::Figure8);
    assert_eq!(
        pat_changed.active_mic().catalog_index,
        base.active_mic().catalog_index
    );
    assert!(rms_diff(&y_base, &render(&pat_changed)) > 1e-4);

    // 5. Switch ONLY display units & visual-only pattern overlay -> BIT-IDENTICAL audio!
    for u in Unit::ALL {
        let mut unit_only = base.clone();
        unit_only.unit = u;
        unit_only.show_patterns = !base.show_patterns;
        assert_eq!(unit_only.dimensions_m, base.dimensions_m);
        assert_eq!(render(&unit_only), y_base);
    }
}

#[test]
fn acceptance_3d_capture_lab_all_six_checks() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let rate = 48_000_u32;
    let dry: Vec<f32> = (0..2400)
        .map(|i| {
            let t = i as f64 / f64::from(rate);
            let env = (-t * 110.0).exp();
            (env * ((2.0 * std::f64::consts::PI * 196.0 * t).sin()
                + 0.45 * (2.0 * std::f64::consts::PI * 588.0 * t).sin()
                + 0.25 * (2.0 * std::f64::consts::PI * 1764.0 * t).sin())) as f32
        })
        .collect();
    let render = |rig: &StudioRig| {
        let plan = capture_paths_6band(rig, &sources, &mics, &surfaces, 2, Timing::AlignDirect);
        render_capture_6band(&dry, rate, &plan)
    };
    let rms_diff = |a: &[f32], b: &[f32]| -> f64 {
        let sq: f64 = a
            .iter()
            .zip(b)
            .map(|(&x, &y)| (f64::from(x) - f64::from(y)).powi(2))
            .sum();
        (sq / a.len().max(1) as f64).sqrt()
    };

    // Start: 10×10×10 ft treated room, Source at center + 5 ft, SM7B at ~2 ft aimed at source
    let mut rig = StudioRig::sm7b_foam_reference();
    rig.surface_faces = [14, 14, 14, 14, 15, 6]; // reflective wood/oak/tile for strong reflections
    let y0 = render(&rig);
    let mic_world_0 = rig.mic_world_pos_m(0);

    // 1. Move source off-center and change height -> mic world stays fixed, capture changes
    let mut s1 = rig.clone();
    s1.set_source_pos_m([1.0, 1.1, 1.0]);
    assert!((s1.source_pos_m()[0] - 1.0).abs() < 1e-4);
    assert!((s1.source_pos_m()[2] - 1.0).abs() < 1e-4);
    assert!((s1.mic_world_pos_m(0)[0] - mic_world_0[0]).abs() < 1e-4);
    assert!(rms_diff(&y0, &render(&s1)) > 1e-4);

    // 2. Move mic in Top (X/Y) and Front (X/Z) -> coordinates update, capture changes
    let mut s2 = rig.clone();
    s2.active_mic_mut().offset_m[0] += 0.55;
    s2.active_mic_mut().offset_m[2] -= 0.35;
    assert!(rms_diff(&y0, &render(&s2)) > 1e-4);

    // 3. Follow Source enabled: moving source re-aims mic without moving mic in world coords
    let mut s3 = rig.clone();
    s3.active_mic_mut().aim.follow_source = true;
    let world_before = s3.mic_world_pos_m(0);
    s3.set_source_pos_m([2.2, 1.2, 1.1]);
    let world_after = s3.mic_world_pos_m(0);
    for i in 0..3 {
        assert!((world_after[i] - world_before[i]).abs() < 1e-4);
    }
    let aim_dir = s3.active_mic().aim.direction();
    let off = s3.active_mic().offset_m;
    let len = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
    let expected_aim = [-off[0] / len, -off[1] / len, -off[2] / len];
    for i in 0..3 {
        assert!((aim_dir[i] - expected_aim[i]).abs() < 1e-3);
    }

    // 4. Swap one wall material -> reflected audio changes
    let mut s4 = rig.clone();
    s4.surface_faces[1] = 0; // +X wall -> open boundary
    assert!(rms_diff(&y0, &render(&s4)) > 1e-4);

    // 5. Visual-only / ruler-unit changes -> audio remains bit-identical
    let mut s5 = rig.clone();
    s5.unit = Unit::Millimetres;
    s5.show_patterns = !rig.show_patterns;
    assert_eq!(render(&s5), y0);

    // 6. Reset Source to Default returns center + 5 ft without affecting mic model or materials
    let mut s6 = s1.clone();
    s6.reset_source_center_5ft();
    assert!((s6.source_pos_m()[0] - rig.dimensions_m[0] * 0.5).abs() < 1e-4);
    assert!((s6.source_pos_m()[1] - rig.dimensions_m[1] * 0.5).abs() < 1e-4);
    assert!((s6.source_pos_m()[2] - 5.0 * FEET_TO_METRES).abs() < 1e-4);
    assert_eq!(s6.active_mic().catalog_index, s1.active_mic().catalog_index);
    assert_eq!(s6.surface_faces, s1.surface_faces);
}

#[test]
fn edge_cases_never_panic_or_propagate_nan() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();

    // Zero, negative, huge, and NaN room dimensions + mic exactly on source + out-of-range catalog indices
    let mut rig = StudioRig {
        dimensions_m: [0.0, -10.0, f32::NAN],
        temperature_c: f32::INFINITY,
        source_index: 99_999,
        surface_faces: [99_999; 6],
        ..StudioRig::default()
    };
    rig.active_mic_mut().catalog_index = 99_999;
    rig.active_mic_mut().offset_m = [0.0, 0.0, 0.0];
    rig.set_source_pos_m([999.0, -999.0, f32::NAN]);
    rig.clamp_all();
    assert!(rig
        .dimensions_m
        .iter()
        .all(|d| d.is_finite() && *d >= 1.5 && *d <= 40.0));
    let off = rig.active_mic().offset_m;
    let dist = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
    assert!(
        dist >= 0.199,
        "mic on source must clamp to >= 0.20 m separation"
    );

    // Out-of-range and NaN surface absorption
    let weird_surf = SurfaceEntry {
        id: "weird".into(),
        name: "Weird".into(),
        category: "Test".into(),
        material_type: "Test".into(),
        thickness_mm: None,
        assembly: "test".into(),
        incidence: "test".into(),
        standard: "test".into(),
        response_kind: "Analytical model".into(),
        absorption_6band: [-0.5, 0.0, 0.5, 1.25, f32::NAN, f32::INFINITY],
        biot: BiotParameters::default(),
        provenance: "test".into(),
        notes: "test".into(),
        uncertainties: Vec::new(),
    };
    for r in weird_surf.pressure_reflectance() {
        assert!(r.is_finite() && (0.0..=1.0).contains(&r));
    }

    // NaN/Inf in input audio & zero sample rate must not panic or output NaN
    let plan = capture_paths_6band(&rig, &sources, &mics, &surfaces, 2, Timing::AlignDirect);
    let dirty = vec![0.5, f32::NAN, -0.5, f32::INFINITY, f32::NEG_INFINITY, 0.25];
    let out = render_capture_6band(&dirty, 0, &plan);
    assert_eq!(out.len(), dirty.len());
    assert!(out.iter().all(|s| s.is_finite()));
}

#[test]
fn refactor_guard_delay_from_distance_and_absorption_multipliers() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();

    // Physical timing must equal exact distance / speed_of_sound
    let rig = StudioRig::default();
    let plan_phys = capture_paths_6band(&rig, &sources, &mics, &surfaces, 1, Timing::Physical);
    let expected_c = speed_of_sound_celsius(f64::from(rig.temperature_c));
    let expected_delay = plan_phys.distance_m / expected_c;
    assert!(
        (plan_phys.direct_arrival_s - expected_delay).abs() < 1e-9,
        "direct arrival must equal distance / c"
    );
    assert!(
        (plan_phys.paths[0].delay_s - expected_delay).abs() < 1e-9,
        "order-0 physical path delay must equal distance / c"
    );

    // Passive reflectance must equal sqrt(1 - clamp(alpha, 0, 1)) across all 32 catalog surfaces
    for surf in &surfaces {
        let eff = surf.effective_absorption();
        let refl = surf.pressure_reflectance();
        for b in 0..6 {
            let expected = (1.0 - eff[b]).clamp(0.0, 1.0).sqrt();
            assert!(
                (refl[b] - expected).abs() < 1e-9,
                "surface {} band {} reflectance mismatch",
                surf.id,
                b
            );
        }
    }
}

#[test]
fn refactor_guard_catalog_reachability_and_mic_swap_preserves_placement() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    assert_eq!(sources.len(), 138);
    assert_eq!(mics.len(), 972);
    assert_eq!(surfaces.len(), 32);

    // Verify late-catalog Sennheiser & DPA Mic Archive entries carry real published data
    let mkh50_idx = mics
        .iter()
        .position(|m| m.id == "sennheiser-mkh-50")
        .expect("Sennheiser MKH 50 present in 972-mic catalog");
    assert!(mkh50_idx > 700, "Sennheiser MKH 50 must be late in catalog");
    assert!(!mics[mkh50_idx].published_fr_points.is_empty());
    assert!(mics[mkh50_idx].published_sensitivity_dbv.is_some());
    assert!(mics[mkh50_idx].published_self_noise_dba.is_some());

    let dpa_idx = mics
        .iter()
        .position(|m| m.id == "dpa-4011a")
        .expect("DPA 4011A present in 972-mic catalog");
    assert!(!mics[dpa_idx].published_fr_points.is_empty());

    let mut rig = StudioRig::default();
    rig.active_mic_mut().offset_m = [0.42, 1.15, 0.25];
    rig.active_mic_mut().aim = MicAim {
        tilt_x_deg: -12.0,
        roll_y_deg: 5.0,
        heading_z_deg: -18.0,
        follow_source: false,
    };
    let pos_before = rig.active_mic().offset_m;
    let aim_before = rig.active_mic().aim;

    // Swap to late-catalog Sennheiser MKH 50 — position and aim must NOT change
    rig.swap_mic_model(0, mkh50_idx);
    assert_eq!(rig.active_mic().catalog_index, mkh50_idx);
    assert_eq!(
        rig.active_mic().offset_m,
        pos_before,
        "swapping mic model must never move position"
    );
    assert_eq!(
        rig.active_mic().aim,
        aim_before,
        "swapping mic model must never reset aim"
    );

    // Swapping to the very last catalog entry (index 971) also preserves placement
    let last_idx = mics.len() - 1;
    rig.swap_mic_model(0, last_idx);
    assert_eq!(rig.active_mic().catalog_index, last_idx);
    assert_eq!(rig.active_mic().offset_m, pos_before);
    assert_eq!(rig.active_mic().aim, aim_before);

    // Selecting a late-catalog figure-8 or supercardioid mic changes the actual rendered capture
    let dry: Vec<f32> = (0..1200)
        .map(|i| ((i as f32) * 0.08).sin() * (-((i as f32) / 600.0)).exp())
        .collect();
    let dry_copy = dry.clone();

    let mut rig_a = StudioRig::default();
    rig_a.swap_mic_model(0, 0); // SM7B cardioid
    let mut rig_b = rig_a.clone();
    rig_b.swap_mic_model(0, mkh50_idx); // Sennheiser MKH 50 supercardioid
    assert_eq!(rig_a.active_mic().offset_m, rig_b.active_mic().offset_m);
    assert_eq!(rig_a.active_mic().aim, rig_b.active_mic().aim);

    let out_a = render_capture_6band(
        &dry,
        48_000,
        &capture_paths_6band(&rig_a, &sources, &mics, &surfaces, 2, Timing::AlignDirect),
    );
    let out_b = render_capture_6band(
        &dry,
        48_000,
        &capture_paths_6band(&rig_b, &sources, &mics, &surfaces, 2, Timing::AlignDirect),
    );
    assert_eq!(dry, dry_copy, "dry buffer must never be mutated in place");
    assert_ne!(
        out_a, out_b,
        "late-catalog Sennheiser MKH 50 must change rendered capture relative to SM7B"
    );

    // Open preset uses ONLY ground surface; changing a wall face in Open mode leaves audio identical
    let mut open_a = StudioRig::default();
    open_a.apply_preset(RoomPreset::Open);
    let mut open_b = open_a.clone();
    open_b.surface_faces[0] = 28; // sheet steel on -X wall (ignored in Open mode)
    let open_plan_a =
        capture_paths_6band(&open_a, &sources, &mics, &surfaces, 2, Timing::AlignDirect);
    let open_plan_b =
        capture_paths_6band(&open_b, &sources, &mics, &surfaces, 2, Timing::AlignDirect);
    assert_eq!(
        open_plan_a.paths.len(),
        2,
        "Open preset has direct + single ground bounce"
    );
    assert_eq!(
        render_capture_6band(&dry, 48_000, &open_plan_a),
        render_capture_6band(&dry, 48_000, &open_plan_b),
        "wall changes must not affect Open mode"
    );
    // Changing ground material in Open mode MUST change reflected capture
    let mut open_c = open_a.clone();
    open_c.surface_faces[4] = 31; // asphalt instead of grass over soil
    let open_plan_c =
        capture_paths_6band(&open_c, &sources, &mics, &surfaces, 2, Timing::AlignDirect);
    assert_ne!(
        render_capture_6band(&dry, 48_000, &open_plan_a),
        render_capture_6band(&dry, 48_000, &open_plan_c),
        "changing ground material in Open mode must alter capture audio"
    );
}

#[test]
fn refactor_guard_display_only_actions_keep_audio_bit_identical() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let dry: Vec<f32> = (0..960).map(|i| ((i as f32) * 0.11).sin() * 0.4).collect();

    let base = StudioRig::default();
    let base_fp = base.acoustic_fingerprint();
    let base_out = render_capture_6band(
        &dry,
        48_000,
        &capture_paths_6band(&base, &sources, &mics, &surfaces, 2, Timing::AlignDirect),
    );

    for unit in Unit::ALL {
        for show_patterns in [false, true] {
            let mut mutated = base.clone();
            mutated.unit = unit;
            mutated.show_patterns = show_patterns;
            assert_eq!(mutated.acoustic_fingerprint(), base_fp);
            let out = render_capture_6band(
                &dry,
                48_000,
                &capture_paths_6band(&mutated, &sources, &mics, &surfaces, 2, Timing::AlignDirect),
            );
            assert_eq!(
                out, base_out,
                "display unit {unit:?} / patterns={show_patterns} must leave audio bit-identical"
            );
        }
    }
}

#[test]
fn extensible_source_catalog_accepts_new_and_corrected_entries_without_engine_changes() {
    let custom_json = r#"{
        "sources": [
            {
                "id": "custom_hurdy_gurdy",
                "name": "Hurdy-Gurdy (Custom Entry)",
                "category": "Instrument",
                "family": "Strings — Wheel Bowed",
                "symbol": "bowed",
                "synthesis_model_hint": "bowed",
                "published_range_hz": [196, 1046],
                "spectral_regions": {
                    "body_warmth_hz": [180, 420],
                    "presence_attack_hz": [1400, 3200],
                    "air_high_hz": null,
                    "formants_and_resonances_note": "Wheel-bowed drone & chanter; upper air peak intentionally omitted."
                },
                "source_references": ["User custom capture-reference entry"],
                "uncertainties": ["Air band missing in reference data — left null without invention."]
            }
        ]
    }"#;
    let parsed = parse_source_catalog_json(custom_json).expect("custom catalog parses");
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].synthesis_model_hint, "bowed");
    assert_eq!(parsed[0].regen_model.family_kind, SourceRegenKind::BowedLow);
    assert!(parsed[0].spectral_regions.air_high_hz.is_none());

    // Immediately evaluable with zero Rust engine changes
    let cues = crate::SimplePerformanceCues {
        rate: 48_000,
        samples: 24_000,
        hop_s: 0.005,
        notes: vec![vc_reperform::reperform::Note {
            string_id: None,
            re_picks: None,
            start: 0.05,
            end: 0.40,
            hz: vec![293.66; 71],
            level_steps: vec![0.35; 71],
            _accent: None,
            shape: vc_reperform::reperform::Shape::default(),
        }],
        frame_evidence: vec![],
    };
    let samples: Vec<f32> = (0..24_000)
        .map(|i| (0.25 * (std::f64::consts::TAU * 293.66 * i as f64 / 48_000.0).sin()) as f32)
        .collect();
    let shape =
        crate::shape_profile::extract_reference_shape(&samples, 48_000, &cues, Some(&parsed[0]))
            .expect("custom catalog entry evaluates reference shape cleanly");
    assert_eq!(shape.pitch_trajectory.out_of_published_range_notes, 0);
}

#[test]
fn a16_studio_rig_validate_rejects_non_finite_and_out_of_range_aim_angles() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let base = StudioRig::default();
    base.validate(sources.len(), mics.len(), surfaces.len())
        .expect("default StudioRig must validate");

    for bad_heading in [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        180.5,
        -181.0,
        1.0e9,
    ] {
        let mut r = base.clone();
        r.mics[0].aim.follow_source = false;
        r.mics[0].aim.heading_z_deg = bad_heading;
        assert!(
            r.validate(sources.len(), mics.len(), surfaces.len())
                .is_err(),
            "heading_z_deg={bad_heading} must be rejected"
        );
    }
    for bad_tilt in [f32::NAN, f32::INFINITY, 95.0, -90.5] {
        let mut r = base.clone();
        r.mics[0].aim.follow_source = false;
        r.mics[0].aim.tilt_x_deg = bad_tilt;
        assert!(
            r.validate(sources.len(), mics.len(), surfaces.len())
                .is_err(),
            "tilt_x_deg={bad_tilt} must be rejected"
        );
    }
    for bad_roll in [f32::NAN, f32::NEG_INFINITY, 185.0, -200.0] {
        let mut r = base.clone();
        r.mics[0].aim.follow_source = false;
        r.mics[0].aim.roll_y_deg = bad_roll;
        assert!(
            r.validate(sources.len(), mics.len(), surfaces.len())
                .is_err(),
            "roll_y_deg={bad_roll} must be rejected"
        );
    }
}

#[test]
fn clamp_all_heals_non_finite_source_offsets_and_passes_validate() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let mut rig = StudioRig {
        source_offset_m: [f32::NAN, f32::INFINITY, f32::NEG_INFINITY],
        temperature_c: f32::NAN,
        dimensions_m: [f32::NAN, 0.2, 999.0],
        ..StudioRig::default()
    };
    rig.mics[0].offset_m = [f32::NAN, f32::INFINITY, -999.0];
    rig.clamp_all();
    assert!(rig.source_offset_m.iter().all(|v| v.is_finite()));
    rig.validate(sources.len(), mics.len(), surfaces.len())
        .expect("clamped StudioRig must pass validate()");
}

#[test]
fn seam08_catalog_capture_handles_8k_to_384k_micro_buffers_scproj_json_roundtrip_and_subnormals() {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();

    // 1. JSON serialization round-trip & poisoned MicAim healing under follow_source == true
    let mut rig = StudioRig::default();
    rig.apply_preset(RoomPreset::Medium);
    let json = serde_json::to_string(&rig).expect("StudioRig serializes");
    let rt: StudioRig = serde_json::from_str(&json).expect("StudioRig deserializes");
    assert_eq!(rt, rig);

    assert!(midi_to_hz(f64::NAN).is_finite());
    assert!(midi_to_hz(f64::INFINITY).is_finite());
    assert!(Unit::Metres.nice_grid_step_m(f32::NAN).is_finite());
    assert!(Unit::Metres.nice_grid_step_m(f32::INFINITY).is_finite());

    let mut bad_rig = rig.clone();
    bad_rig.dimensions_m = [f32::NAN, -10.0, f32::INFINITY];
    bad_rig.mics[0].aim.follow_source = true;
    bad_rig.mics[0].aim.roll_y_deg = f32::NAN;
    bad_rig.mics[0].aim.heading_z_deg = f32::INFINITY;
    bad_rig.mics[0].aim.tilt_x_deg = f32::NAN;
    bad_rig.mics[0].offset_m = [0.0, 0.0, 0.45]; // vertical offset (horiz == 0)
                                                 // Unclamped accessors must never emit NaN
    assert!(bad_rig.source_pos_m().iter().all(|v| v.is_finite()));
    assert!(bad_rig.mic_world_pos_m(0).iter().all(|v| v.is_finite()));
    assert!(bad_rig.mics[0]
        .aim
        .direction()
        .iter()
        .all(|v| v.is_finite()));
    let _ = bad_rig.acoustic_fingerprint();
    bad_rig.clamp_all();
    bad_rig
        .validate(sources.len(), mics.len(), surfaces.len())
        .expect("clamp_all must heal roll_y_deg/heading_z_deg even when follow_source is true");

    // 2. Micro-buffers (0, 1, 511), extreme sample rates (0, 8k, 384k, u32::MAX), & Inf tail overflow safety
    let mut plan = capture_paths_6band(&rig, &sources, &mics, &surfaces, 2, Timing::Physical);
    for &rate in &[0_u32, 8_000, 48_000, 192_000, 384_000, u32::MAX] {
        assert!(render_capture_6band(&[], rate, &plan).is_empty());
        assert!(render_capture_6band_with_tail(&[], rate, &plan, 1.0).is_empty());

        for &len in &[1_usize, 511] {
            let mut sig = vec![0.0_f32; len];
            sig[0] = 0.4;
            let y = render_capture_6band(&sig, rate, &plan);
            assert_eq!(y.len(), len);
            assert!(y.iter().all(|s| s.is_finite() && !s.is_subnormal()));
        }
    }
    let inf_tail = render_capture_6band_with_tail(&[0.25_f32], 8_000, &plan, f64::INFINITY);
    assert!(inf_tail.iter().all(|s| s.is_finite() && !s.is_subnormal()));
    plan.last_path_s = f64::NAN;
    let nan_last = render_capture_6band_with_tail(&[0.25_f32], 8_000, &plan, f64::NAN);
    assert!(nan_last.iter().all(|s| s.is_finite() && !s.is_subnormal()));

    // 3. 10,000-sample post-impulse silence decay at 384 kHz emits zero f32 subnormals
    let clean_plan = capture_paths_6band(&rig, &sources, &mics, &surfaces, 2, Timing::AlignDirect);
    let mut imp = vec![0.0_f32; 10_200];
    imp[0] = 1.0e-26_f32;
    let decayed = render_capture_6band(&imp, 384_000, &clean_plan);
    assert!(
        decayed.iter().all(|s| s.is_finite() && !s.is_subnormal()),
        "render_capture_6band 384 kHz silence tail must contain zero f32 subnormals"
    );

    // 4. Directivity::Measured1d rejects empty and non-finite PolarSample tables cleanly
    const EMPTY_POLAR: [PolarSample; 0] = [];
    const NAN_ANGLE_POLAR: [PolarSample; 1] = [PolarSample {
        angle_deg: f64::NAN,
        pressure: 1.0,
    }];
    const INF_PRESSURE_POLAR: [PolarSample; 2] = [
        PolarSample {
            angle_deg: 0.0,
            pressure: f64::INFINITY,
        },
        PolarSample {
            angle_deg: 180.0,
            pressure: 0.0,
        },
    ];
    assert!(Directivity::Measured1d(&EMPTY_POLAR)
        .pressure(1.0)
        .is_none());
    assert!(Directivity::Measured1d(&NAN_ANGLE_POLAR)
        .pressure(0.5)
        .is_none());
    assert!(Directivity::Measured1d(&INF_PRESSURE_POLAR)
        .pressure(0.5)
        .is_none());

    // 5. Wall-adjacent source dist < 0.20 fallback stays inside room, vertical point_at_source
    //    preserves [-89, 89] tilt clamp, disabled mic mutes paths, and off-axis order-0 applies 6-band HF rolloff.
    let mut wall_rig = StudioRig {
        dimensions_m: [3.0, 3.0, 3.0],
        source_offset_m: [0.0, 1.35, 0.0],
        ..StudioRig::default()
    };
    wall_rig.mics[0].offset_m = [0.0, 0.0, 0.0];
    wall_rig.clamp_all();
    let world_y = wall_rig.source_pos_m()[1] + wall_rig.mics[0].offset_m[1];
    assert!(
        (0.10..=2.90).contains(&world_y),
        "clamped mic world_y {world_y} escaped [0.10, 2.90] room bounds"
    );

    let mut vert_rig = StudioRig::default();
    vert_rig.mics[0].offset_m = [0.0, 0.0, 0.50];
    vert_rig.mics[0].aim.follow_source = true;
    vert_rig.clamp_all();
    assert!(
        (-89.0..=89.0).contains(&vert_rig.mics[0].aim.tilt_x_deg),
        "vertical follow_source tilt {} escaped [-89, 89]",
        vert_rig.mics[0].aim.tilt_x_deg
    );

    if let Some(offaxis_idx) = mics.iter().position(|m| m.published_offaxis.is_some()) {
        let mut off_rig = StudioRig {
            room_preset: RoomPreset::Direct,
            ..StudioRig::default()
        };
        off_rig.mics[0].catalog_index = offaxis_idx;
        off_rig.mics[0].pattern_override = None;
        off_rig.mics[0].aim.follow_source = false;
        off_rig.mics[0].aim.heading_z_deg = 90.0;
        let off_plan =
            capture_paths_6band(&off_rig, &sources, &mics, &surfaces, 0, Timing::AlignDirect);
        assert!(
            off_plan.paths[0].band_gains[5].abs() < off_plan.paths[0].band_gains[0].abs(),
            "90-deg off-axis direct path must roll off 4 kHz relative to 125 Hz: {:?}",
            off_plan.paths[0].band_gains
        );

        off_rig.mics[0].enabled = false;
        let muted_plan =
            capture_paths_6band(&off_rig, &sources, &mics, &surfaces, 2, Timing::AlignDirect);
        assert_eq!(muted_plan.direct_pickup_gain, 0.0);
        assert!(muted_plan
            .paths
            .iter()
            .all(|p| p.band_gains.iter().all(|&g| g == 0.0)));
    }

    let mut close_rig = StudioRig::default();
    close_rig.mics[0].offset_m = [0.0, 0.20, 0.0];
    let close_plan =
        capture_paths_6band(&close_rig, &sources, &mics, &surfaces, 1, Timing::Physical);
    let max_rendered = render_capture_6band(&[f32::MAX; 16], 48_000, &close_plan);
    assert!(
        max_rendered.iter().all(|s| s.is_finite()),
        "render_capture_6band must clamp f64-to-f32 accumulator overflow rather than emitting +/-Inf"
    );

    if let Some(offaxis_idx) = mics.iter().position(|m| m.published_offaxis.is_some()) {
        let mut off_rig = StudioRig {
            room_preset: RoomPreset::Direct,
            ..StudioRig::default()
        };
        off_rig.mics[0].catalog_index = offaxis_idx;
        off_rig.mics[0].pattern_override = None;
        off_rig.mics[0].aim.follow_source = false;
        off_rig.mics[0].aim.heading_z_deg = 90.0;
        let off_plan =
            capture_paths_6band(&off_rig, &sources, &mics, &surfaces, 0, Timing::AlignDirect);
        let tone_4k: Vec<f32> = (0..4_096_usize)
            .map(|i| (0.5 * (std::f64::consts::TAU * 4_000.0 * (i as f64) / 48_000.0).sin()) as f32)
            .collect();
        let rendered_4k = render_capture_6band(&tone_4k, 48_000, &off_plan);
        let rms_4k: f64 = (rendered_4k[1_024..]
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / ((rendered_4k.len() - 1_024) as f64))
            .sqrt();
        let flat_rms = 0.5 / 2.0_f64.sqrt();
        let expected_low_only = flat_rms * off_plan.paths[0].band_gains[0].abs();
        let expected_4k = flat_rms * off_plan.paths[0].band_gains[5].abs();
        assert!(
            (rms_4k - expected_4k).abs() < (rms_4k - expected_low_only).abs(),
            "order-0 off-axis 4 kHz RMS ({rms_4k:.4}) matched low band ({expected_low_only:.4}) instead of 4 kHz band ({expected_4k:.4})"
        );
    }
}
