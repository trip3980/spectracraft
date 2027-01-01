// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit and adversarial tests for `crates/vx-codec/src/stream_decoder.rs`.

use super::*;

#[test]
fn resonator_state_recovers_from_nan_inf_and_flushes_subnormals_below_1e_15() {
    let mut st = ResonatorState::new(48_000.0, 1_200.0, 12.0);
    let y_nan = st.step(f64::NAN);
    let y_inf = st.step(f64::INFINITY);
    assert_eq!(y_nan, 0.0);
    assert_eq!(y_inf, 0.0);
    assert!(st.z1.is_finite() && st.z2.is_finite());

    let y_sub = st.step(1.0e-22);
    assert_eq!(y_sub, 0.0);
    assert_eq!(st.z1, 0.0);
    assert_eq!(st.z2, 0.0);

    let y_clean = st.step(0.5);
    assert!(y_clean.is_finite() && y_clean.abs() > 0.0);
}

#[test]
fn vx_stream_decoder_clamps_unbounded_u32_max_preroll_ticks_on_seek() {
    let scene = VectorCodecSceneV1 {
        duration_ticks: MASTER_TICKS_PER_SEC.saturating_mul(120),
        preroll_ticks: u32::MAX,
        master_glue_gain_lin: SteffenSpline::constant(MASTER_TICKS_PER_SEC, 1.0),
        layers: Vec::new(),
    };
    let mut dec = VxStreamDecoder::open(scene, 384_000);
    assert!(
        dec.preroll_ticks <= MASTER_TICKS_PER_SEC as u32,
        "preroll_ticks must be clamped to <= 1 second to block seek CPU DoS"
    );
    dec.seek_to_frame(dec.total_frames() / 2);
    assert_eq!(dec.current_frame(), dec.total_frames() / 2);
}

#[test]
fn peel_and_regenerate_gabor_velvet_survives_1e200_overflow_and_sr_extremes() {
    let mut huge = vec![0.0_f64; 1_024];
    for (i, slot) in huge.iter_mut().enumerate() {
        *slot = 1.0e200 * (TAU * 440.0 * (i as f64) / 48_000.0).sin();
    }
    let peeled = peel_coherent_gabor_velvet(&huge, 999_999, 16);
    assert_eq!(peeled.sample_rate, 384_000);
    assert!(
        peeled.peak_spec_mag.is_finite() && peeled.peak_spec_mag > 0.0,
        "peak_spec_mag must stay finite even on 1.0e200 inputs"
    );
    let pcm = peeled.regenerate_pcm();
    assert_eq!(pcm.len(), huge.len());
    assert!(
        pcm.iter()
            .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)),
        "regenerated PCM must contain strictly finite, subnormal-free samples"
    );
}

#[test]
fn resonator_respects_intra_block_start_tick_and_decoder_flushes_subnormals() {
    let tps = MASTER_TICKS_PER_SEC / 48_000;
    let onset_frame = 31_u64;
    let start_tk = onset_frame * tps;
    let end_tk = 40 * tps;
    let layer = VectorCanvasLayer {
        layer_id: 1,
        role_folder: 1,
        optional_brush_hint: None,
        live_filters: Vec::new(),
        live_filter_ref_sr: 48_000,
        tonal_tubes: Vec::new(),
        resonators: vec![ResonatorStroke {
            start_tick: start_tk,
            end_tick: end_tk,
            center_hz: 1_000.0,
            q_factor: 6.0,
            noise_stream_tag: 0x1234,
            amp_lin: SteffenSpline::constant(MASTER_TICKS_PER_SEC, 0.5),
        }],
        transients: Vec::new(),
    };
    let scene = VectorCodecSceneV1 {
        duration_ticks: MASTER_TICKS_PER_SEC,
        preroll_ticks: 0,
        master_glue_gain_lin: SteffenSpline::constant(MASTER_TICKS_PER_SEC, 1.0),
        layers: vec![layer],
    };
    let mut dec = VxStreamDecoder::open(scene, 48_000);
    let mut buf = vec![0.0_f32; 64 * 2];
    let frames = dec.decode_stereo_interleaved_f32(&mut buf);
    assert_eq!(frames, 64);
    for f in 0..(onset_frame as usize) {
        assert_eq!(buf[f * 2], 0.0, "pre-onset resonator leak at frame {f}");
        assert_eq!(buf[f * 2 + 1], 0.0, "pre-onset resonator leak at frame {f}");
    }
    assert!(
        buf.iter()
            .all(|&s| s.is_finite() && (s == 0.0 || s.abs() >= 1.0e-15)),
        "decoded stereo output must flush subnormals below 1.0e-15"
    );
}

#[test]
fn prepared_tube_delayed_onset_preserves_phase_continuity_at_knot0() {
    let tps = MASTER_TICKS_PER_SEC / 48_000;
    let onset_tick = 24_000 * tps; // 0.5 s = 28_224_000 ticks
    let end_tick = 30_000 * tps;
    let pitch_cents = crate::tick_spline::hz_to_cents(441.0) as f32;
    let tube = TonalTubePrimitive {
        spine_id: 1,
        start_tick: onset_tick,
        end_tick,
        pan_azimuth: SteffenSpline::constant(MASTER_TICKS_PER_SEC, 0.0),
        spine_cents: SteffenSpline {
            knots: vec![
                SteffenKnot {
                    tick: onset_tick,
                    val: pitch_cents,
                    slope_per_sec: 0.0,
                },
                SteffenKnot {
                    tick: end_tick,
                    val: pitch_cents,
                    slope_per_sec: 0.0,
                },
            ],
        },
        partials: vec![PartialStroke {
            freq_ratio: 1.0,
            initial_phase_rad: 0.0,
            amp_lin: SteffenSpline::constant(MASTER_TICKS_PER_SEC, 0.8),
        }],
    };
    let pt = PreparedTube::new(tube.clone());
    let ph_before = pt.phase_at_tick(onset_tick);
    let ph_after = pt.phase_at_tick(onset_tick + 32 * tps);
    let expected_delta = TAU * cents_to_hz(f64::from(pitch_cents)) * (32.0 / 48_000.0);
    assert!(
        ((ph_after - ph_before) - expected_delta).abs() < 1.0e-6,
        "phase discontinuity at knot0: ph_before={ph_before}, ph_after={ph_after}, expected_delta={expected_delta}"
    );

    let layer = VectorCanvasLayer {
        layer_id: 1,
        role_folder: 0,
        optional_brush_hint: None,
        live_filters: Vec::new(),
        live_filter_ref_sr: 48_000,
        tonal_tubes: vec![tube],
        resonators: Vec::new(),
        transients: Vec::new(),
    };
    let scene = VectorCodecSceneV1 {
        duration_ticks: MASTER_TICKS_PER_SEC,
        preroll_ticks: 0,
        master_glue_gain_lin: SteffenSpline::constant(MASTER_TICKS_PER_SEC, 1.0),
        layers: vec![layer],
    };
    let mut dec = VxStreamDecoder::open(scene, 48_000);
    dec.seek_to_frame(24_000);
    let mut stereo = vec![0.0_f32; 96 * 2];
    let n = dec.decode_stereo_interleaved_f32(&mut stereo);
    assert_eq!(n, 96);
    // Block boundary sample 31->32 transition must follow continuous 441 Hz derivative without a polarity flip
    let s31 = f64::from(stereo[31 * 2]);
    let s32 = f64::from(stereo[32 * 2]);
    let s30 = f64::from(stereo[30 * 2]);
    let expected_step = (s31 - s30).abs().max(0.05);
    assert!(
        (s32 - s31).abs() < expected_step * 2.0,
        "hard click detected across 32-sample block seam at delayed knot0: s30={s30}, s31={s31}, s32={s32}"
    );
}
