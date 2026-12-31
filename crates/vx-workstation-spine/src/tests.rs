// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Deterministic unit tests for `vx_workstation_spine`.

use super::*;

#[test]
fn vaulted_wav_gate_and_three_level_semantic_zoom() {
    let mut r = RegionEditRecipe::untouched_unity();
    assert!(r.uses_bit_exact_vaulted_wav());
    r.pitch_shift_cents = 1.0;
    assert!(!r.uses_bit_exact_vaulted_wav());

    assert_eq!(
        classify_semantic_zoom(20.0),
        SemanticZoomTier::AmplitudeSilhouette
    );
    assert_eq!(classify_semantic_zoom(110.0), SemanticZoomTier::NoteRibbons);
    assert_eq!(
        classify_semantic_zoom(350.0),
        SemanticZoomTier::CausalBezierHandles
    );
}

#[test]
fn monotone_bezier_prevents_time_reversal_across_extreme_handles() {
    let (s_mid, y_mid) =
        solve_causal_monotone_bezier(0.0, 4.5, -3.0, 1.0, 60.0, 62.0, 65.0, 64.0, 0.5);
    assert!((0.0..=1.0).contains(&s_mid));
    assert!((60.0..=65.0).contains(&y_mid));
}

#[test]
fn vibrato_preserving_pitch_center_snap_and_dual_inspector_shimmy() -> Result<(), SpineError> {
    let target_midi = 64.0; // E4
    let mut contour = Vec::with_capacity(200);
    let mut energy = Vec::with_capacity(200);
    for k in 0..200 {
        let u = (k as f64) / 200.0;
        let scoop = if u < 0.20 {
            let s = 1.0 - (u / 0.20);
            -2.0 * s * s // -200 cent entry scoop!
        } else {
            0.0
        };
        let t = (k as f64) * 0.01;
        let vib = 0.35 * (2.0 * PI * 5.5 * t).sin();
        contour.push(target_midi + scoop + vib);
        energy.push((-0.6 * t).exp());
    }

    let (applied_shift_cents, snapped) =
        snap_note_contour_preserving_vibrato(&contour, &energy, target_midi)?;
    assert!(
        applied_shift_cents.abs() < 1.0,
        "Expected <1c snap error, got {}",
        applied_shift_cents
    );
    // Verify original vibrato excursion peak-to-peak is 100% preserved!
    let orig_vib_delta = contour[125] - contour[116];
    let snap_vib_delta = snapped[125] - snapped[116];
    assert!((orig_vib_delta - snap_vib_delta).abs() < 1e-12);

    let a4 = DualPitchReadout::from_hz(440.0, 440.0)?;
    assert_eq!((a4.note_name, a4.octave), ("A", 4));
    assert!(a4.cents_offset.abs() < 1e-9);
    let nudged = a4.shimmy_cents(1.0, 440.0);
    assert!((nudged.cents_offset - 1.0).abs() < 1e-9);
    assert!(nudged.frequency_hz > 440.25);
    Ok(())
}

#[test]
fn modal_checkpoint_368_and_20ms_heterodyne_phase_projection() -> Result<(), SpineError> {
    let cp = ModalCheckpoint368 {
        timestamp_flicks: 705_600_000,
        fundamental_hz: 220.0,
        modal_re: [0.1; 19],
        modal_im: [-0.1; 19],
        modal_damping: [1.5; 19],
        body_filter_state: [0.0; 16],
        prng_state: 42,
        reserved_meta: [0; 52],
    };
    assert_eq!(cp.to_bytes().len(), 368);

    let fs = 48_000.0;
    let f0 = 220.0;
    let n_splice = 2400usize;
    let mut pcm = vec![0.0_f64; 3200];
    for (n, s_out) in pcm.iter_mut().enumerate() {
        let t = (n as f64) / fs;
        *s_out = 0.45 * (2.0 * PI * f0 * t + 1.15).cos();
    }
    let mut re = [0.0; 19];
    let mut im = [0.0; 19];
    project_heterodyne_modal_state_20ms(&pcm, n_splice, fs, f0, &mut re, &mut im)?;
    // At splice sample, real part of mode 0 matches live waveform instantaneous value closely!
    let expected_at_splice = pcm[n_splice];
    assert!((re[0] - expected_at_splice).abs() < 0.02);
    Ok(())
}

#[test]
fn smart_wav_riff_rf64_zero_copy_promotion_and_3tier_landmark_relinker() -> Result<(), SpineError> {
    let pcm = vec![0x33u8; 1023]; // odd byte count -> exercises RIFF even-byte padding
    let vxd = vec![0x77u8; 255];
    let umid = [0xABu8; 64];
    let riff = write_smart_wav_dual_carrier(&pcm, 2, 48_000, &umid, &vxd, false);
    let rf64 = write_smart_wav_dual_carrier(&pcm, 2, 48_000, &umid, &vxd, true);
    assert_eq!(riff.len(), rf64.len());
    assert_eq!(riff.len() % 2, 0);

    let ex_a = extract_smart_wav_vxd1(&riff)?;
    let ex_b = extract_smart_wav_vxd1(&rf64)?;
    assert_eq!(ex_a.umid_64, umid);
    assert_eq!(ex_b.umid_64, umid);
    assert_eq!(
        ex_a.pcm_data_span, ex_b.pcm_data_span,
        "Zero-copy promotion must preserve exact PCM data byte offset"
    );
    assert_eq!(ex_a.vxd1_payload, Some(vxd.as_slice()));
    assert_eq!(ex_b.vxd1_payload, Some(vxd.as_slice()));

    // Tier-3 Acoustic Landmark Relinker across 48->44.1 kHz resample + -3.7 dB gain + 1.376s trim
    let fs_orig = 48_000.0;
    let notes = [
        (0.0, 0.9, 220.0),
        (0.9, 1.7, 261.63),
        (1.7, 2.6, 329.63),
        (2.6, 3.5, 392.00),
        (3.5, 4.6, 293.66),
        (4.6, 6.0, 440.00),
    ];
    let mut orig = vec![0.0; (6.0 * fs_orig) as usize];
    for (i, sample) in orig.iter_mut().enumerate() {
        let t = (i as f64) / fs_orig;
        for &(t0, t1, f0) in &notes {
            if t >= t0 && t < t1 {
                let lt = t - t0;
                let mut val = 0.0;
                for h in 1..=6 {
                    val += ((-lt * (1.2 + 0.4 * (h as f64))).exp() / (h as f64))
                        * (2.0 * PI * f0 * (h as f64) * lt).sin();
                }
                *sample = 0.5 * val;
            }
        }
    }
    let vault_lm = extract_acoustic_constellation_landmarks(&orig, fs_orig);
    let trim_s = 1.376;
    let trimmed = &orig[(trim_s * fs_orig) as usize..((trim_s + 2.6) * fs_orig) as usize];
    let fs_daw = 44_100.0;
    let n_daw = ((trimmed.len() as f64) * (fs_daw / fs_orig)) as usize;
    let mut daw_clip = Vec::with_capacity(n_daw);
    for i in 0..n_daw {
        let pos = (i as f64) * (fs_orig / fs_daw);
        let idx = (pos as usize).min(trimmed.len() - 1);
        daw_clip.push(trimmed[idx] * 0.65);
    }
    let query_lm = extract_acoustic_constellation_landmarks(&daw_clip, fs_daw);
    let (rec_offset, best_v, second_v) = relink_subclip_by_landmarks(&vault_lm, &query_lm);
    assert!((rec_offset - trim_s).abs() <= 0.017);
    assert!(best_v >= second_v.max(1) * 4);
    Ok(())
}

#[test]
fn pixel_plugin_dag_rejects_cycles_invalidates_downstream_only_and_sums_pdc()
-> Result<(), SpineError> {
    let mut dag = PixelPluginCacheDag::new();
    for (id, name, pdc) in [
        (1, "EQ.clap", 64),
        (2, "Verb.vst3", 256),
        (3, "ParallelComp.clap", 128),
    ] {
        dag.upsert_node(PixelPluginNode {
            id,
            plugin_name: name.to_string(),
            param_recipe_hash: 1,
            pdc_latency_samples: pdc,
            background_wav_cache_valid: true,
        });
    }
    dag.connect(1, 2)?;
    assert_eq!(dag.connect(2, 1), Err(SpineError::DagCycleDetected));
    assert_eq!(dag.max_path_pdc_latency_samples()?, 64 + 256);

    // Editing node 1 invalidates 1 and downstream 2, leaving independent parallel node 3 cached!
    let dirty = dag.update_node_recipe_and_invalidate(1, 99)?;
    assert_eq!(dirty, vec![1, 2]);
    assert!(
        dag.nodes
            .get(&3)
            .is_some_and(|n| n.background_wav_cache_valid)
    );

    let rpc =
        format_encodercraft_queue_submit_json("job-01", "/masters/film.vxs", "VX-12.0", 48_000);
    assert!(rpc.contains(r#""method":"queue.submit""#));
    Ok(())
}

#[test]
fn non_finite_inputs_and_extreme_landmark_frame_indices_stay_finite_and_panic_free() {
    let (s_nan, y_nan) = solve_causal_monotone_bezier(
        0.0,
        0.3,
        0.7,
        1.0,
        f64::NAN,
        f64::NAN,
        f64::INFINITY,
        1.0,
        0.5,
    );
    assert!(s_nan.is_finite() && (0.0..=1.0).contains(&s_nan));
    assert!(y_nan.is_finite());

    let (_, y_start_nan) =
        solve_causal_monotone_bezier(0.0, 0.3, 0.7, 1.0, f64::NAN, 0.0, 0.0, 1.0, 0.0);
    assert_eq!(y_start_nan, 0.0);

    let law = compute_resonator_timewarp_law(f64::NAN, f64::INFINITY);
    assert!(law.damping_scale.is_finite() && law.coherent_sustain_gain.is_finite());

    let readout = DualPitchReadout::from_continuous_midi(f64::NAN, f64::NAN);
    assert!(readout.frequency_hz.is_finite() && readout.cents_offset.is_finite());

    let center = estimate_vibrato_preserving_pitch_center_midi(&[f64::NAN, 60.0], &[1.0, 1.0]);
    assert_eq!(center, Ok(60.0));
    assert_eq!(
        estimate_vibrato_preserving_pitch_center_midi(&[f64::NAN], &[1.0]),
        Err(SpineError::InvalidFrequencyHz)
    );

    assert!(extract_acoustic_constellation_landmarks(&[0.5_f64; 1024], 0.0).is_empty());
    assert!(extract_acoustic_constellation_landmarks(&[0.5_f64; 1024], f64::INFINITY).is_empty());
    let _ = extract_acoustic_constellation_landmarks(&[f64::NAN; 4096], 48_000.0);

    let (offset_sec, best_votes, runner_up) =
        relink_subclip_by_landmarks(&[(0, 7)], &[(usize::MAX / 2 + 1, 7)]);
    assert!(offset_sec.is_finite() && offset_sec < 0.0);
    assert_eq!((best_votes, runner_up), (1, 0));
}

#[test]
fn stage4_spine_guards_zoom_log2_heterodyne_subnormals_and_wav_headers() -> Result<(), SpineError> {
    assert_eq!(
        classify_semantic_zoom(f64::NAN),
        SemanticZoomTier::AmplitudeSilhouette
    );
    assert_eq!(
        classify_semantic_zoom(f64::NEG_INFINITY),
        SemanticZoomTier::AmplitudeSilhouette
    );

    let extreme_pitch = DualPitchReadout::from_hz(f64::MAX, 1.0e-300)?;
    assert!(extreme_pitch.continuous_midi.is_finite());
    assert!(extreme_pitch.frequency_hz.is_finite());

    let (s_big, y_big) =
        solve_causal_monotone_bezier(0.0, 0.3, 0.7, 1.0, 1.0e308, 1.0e308, 1.0e308, 1.0e308, 0.5);
    assert!(s_big.is_finite() && y_big.is_finite());

    let mut noisy_pcm = vec![1.0e-20_f64; 512];
    noisy_pcm[100] = f64::NAN;
    noisy_pcm[101] = f64::INFINITY;
    let mut re = [1.0; 19];
    let mut im = [1.0; 19];
    assert_eq!(
        project_heterodyne_modal_state_20ms(&noisy_pcm, 256, f64::NAN, 220.0, &mut re, &mut im),
        Err(SpineError::InvalidSampleRate)
    );
    assert_eq!(
        project_heterodyne_modal_state_20ms(&noisy_pcm, 256, 8_000.0, f64::NAN, &mut re, &mut im),
        Err(SpineError::InvalidFrequencyHz)
    );
    project_heterodyne_modal_state_20ms(&noisy_pcm, 256, 8_000.0, 220.0, &mut re, &mut im)?;
    assert!(re.iter().all(|v| v.is_finite() && *v == 0.0));
    assert!(im.iter().all(|v| v.is_finite() && *v == 0.0));

    let wav = write_smart_wav_dual_carrier(&[0u8; 6], 0, 0, &[0u8; 64], b"ok", false);
    let extracted = extract_smart_wav_vxd1(&wav)?;
    assert_eq!(extracted.vxd1_payload, Some(b"ok".as_slice()));
    let fmt_pos = wav
        .windows(4)
        .position(|w| w == b"fmt ")
        .ok_or(SpineError::MissingChunk("fmt "))?;
    let written_channels = u16::from_le_bytes([wav[fmt_pos + 10], wav[fmt_pos + 11]]);
    let written_rate = u32::from_le_bytes([
        wav[fmt_pos + 12],
        wav[fmt_pos + 13],
        wav[fmt_pos + 14],
        wav[fmt_pos + 15],
    ]);
    assert_eq!(written_channels, 1);
    assert_eq!(written_rate, 8_000);
    Ok(())
}
