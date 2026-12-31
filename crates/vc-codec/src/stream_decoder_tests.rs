// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit and adversarial tests for `crates/vc-codec/src/stream_decoder.rs`.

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
fn vc_stream_decoder_clamps_unbounded_u32_max_preroll_ticks_on_seek() {
    let scene = VectorCodecSceneV1 {
        duration_ticks: MASTER_TICKS_PER_SEC.saturating_mul(120),
        preroll_ticks: u32::MAX,
        master_glue_gain_lin: SteffenSpline::constant(MASTER_TICKS_PER_SEC, 1.0),
        layers: Vec::new(),
    };
    let mut dec = VcStreamDecoder::open(scene, 384_000);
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
    let mut dec = VcStreamDecoder::open(scene, 48_000);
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
