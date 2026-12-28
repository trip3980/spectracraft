// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Stage-4 deep single-crate edge-case hardening verification suite for
//! `vectracraft-causal-lab` (Crate 9/9).
//!
//! Exercises adversarial non-finite floats, sample-rate extremes (`0`, `8_000`,
//! `384_000`, `u32::MAX`), malformed RIFF/WAVE containers, directory/non-regular
//! paths, oversized grids, and arithmetic boundary edges across all hardened
//! modules without panics, NaN propagation, or unbounded allocations.

#![forbid(unsafe_code)]

use std::f64::consts::PI;
use std::path::Path;

use vectracraft_causal_lab::disentangle::{
    joint_disentangle_fixed_pickup, log_pickup_comb_db, log_pluck_comb_db,
};
use vectracraft_causal_lab::equal_depth_canvas::{
    build_locked_two_take_ab_wav_24bit, decode_universal_wav_bytes, detect_true_quantization_bits,
    encode_stereo_24bit_tpdf_wav_bytes, measure_active_k_loudness_lufs, read_universal_wav,
    rerecord_to_equal_depth_studio_canvas, stream_full_mix_archival_spliced_master,
    EqualDepthConfig, UniversalWav,
};
use vectracraft_causal_lab::four_layer_triangulation::{
    solve_four_layer_triangulation, FourLayerTriangulationConfig,
};
use vectracraft_causal_lab::ingest_router::{
    route_incoming_audio_asset, splice_stereo_4_speaker_bands, IngestPolicy,
};
use vectracraft_causal_lab::real_recording_acoustic_guard_and_healer::RealRecordingWassersteinHealer;
use vectracraft_causal_lab::rosetta_swatches::{
    classify_against_swatch_bank, pack_rosetta_swatch_bank, read_any_wav_file,
    unpack_rosetta_swatch_bank, HarvestedRosettaSwatch, SonicSignatureV1,
};
use vectracraft_causal_lab::rosetta_v2_contract::{
    PhysicalDispersionKind, RosettaFamily, RosettaPriorView,
};
use vectracraft_causal_lab::scvec_v2_engine::{
    ingest_with_rosetta_prior, outgest_with_rosetta_prior, ScvecTransientAtom,
};
use vectracraft_causal_lab::soft_track_rerecorder::rerecord_soft_track_to_24bit_headroom;

fn synth_tone(sr: u32, frames: usize, f0_hz: f64, amp: f64) -> Vec<f64> {
    let fs = f64::from(sr.max(1));
    (0..frames)
        .map(|i| {
            let t = (i as f64) / fs;
            amp * (2.0 * PI * f0_hz * t).sin() + 0.35 * amp * (4.0 * PI * f0_hz * t).sin()
        })
        .collect()
}

fn make_minimal_riff_wav(
    channels: u16,
    sample_rate: u32,
    bits_per_sample: u16,
    format_tag: u16,
    data_payload: &[u8],
) -> Vec<u8> {
    let fmt_size: u32 = 16;
    let data_size: u32 = data_payload.len() as u32;
    let block_align = channels.saturating_mul(bits_per_sample / 8).max(1);
    let byte_rate = sample_rate.saturating_mul(u32::from(block_align));
    let riff_size = 4_u32
        .saturating_add(8 + fmt_size)
        .saturating_add(8 + data_size);
    let mut out = Vec::with_capacity(44 + data_payload.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&fmt_size.to_le_bytes());
    out.extend_from_slice(&format_tag.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(data_payload);
    out
}

#[test]
fn stage4_disentangle_guards_non_finite_and_oversized_grids() {
    for &bad in &[f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let p = log_pluck_comb_db(3, bad, bad, bad);
        let u = log_pickup_comb_db(3, bad, bad, bad);
        assert!(p.is_finite(), "log_pluck_comb_db must remain finite");
        assert!(u.is_finite(), "log_pickup_comb_db must remain finite");
    }

    // All-NaN candidate grids must return None instead of propagating NaN into estimates.
    let obs = vec![-12.0, -18.0, -24.0, -30.0];
    let weights = vec![1.0; 4];
    assert!(joint_disentangle_fixed_pickup(
        &obs,
        &weights,
        1,
        4,
        0.02,
        0.03,
        &[f64::NAN, f64::INFINITY],
        &[0.2, 0.4],
        1.5,
    )
    .is_none());
    assert!(joint_disentangle_fixed_pickup(
        &obs,
        &weights,
        1,
        4,
        0.02,
        0.03,
        &[0.15, 0.25],
        &[f64::NAN, f64::NEG_INFINITY],
        1.5,
    )
    .is_none());
    assert!(joint_disentangle_fixed_pickup(
        &obs,
        &weights,
        1,
        4,
        f64::NAN,
        0.03,
        &[0.15, 0.25],
        &[0.2, 0.4],
        1.5,
    )
    .is_none());
    assert!(joint_disentangle_fixed_pickup(
        &obs,
        &weights,
        1,
        4,
        0.02,
        0.03,
        &[0.15, 0.25],
        &[0.2, 0.4],
        f64::INFINITY,
    )
    .is_none());

    // Mixed finite + NaN grid with valid observation must pick finite estimates only.
    let est = joint_disentangle_fixed_pickup(
        &obs,
        &weights,
        1,
        4,
        0.02,
        0.03,
        &[f64::NAN, 0.18, 0.28],
        &[f64::NAN, 0.22, 0.45],
        2.0,
    );
    assert!(est.is_some());
    if let Some(res) = est {
        assert!(res.x_u_hat.is_finite());
        assert!(res.total_loss.is_finite());
        assert!(res.x_p_hats.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn stage4_equal_depth_canvas_rejects_malformed_wav_and_sanitizes_extremes() {
    // Adversarial headers: 0 channels, 65535 channels, unsupported format_tag 99.
    let zero_ch = make_minimal_riff_wav(0, 48_000, 16, 1, &[0_u8; 8]);
    assert!(decode_universal_wav_bytes(&zero_ch, None).is_err());

    let huge_ch = make_minimal_riff_wav(65_535, 48_000, 16, 1, &[0_u8; 8]);
    assert!(decode_universal_wav_bytes(&huge_ch, None).is_err());

    let bad_fmt = make_minimal_riff_wav(2, 48_000, 16, 99, &[0_u8; 8]);
    assert!(decode_universal_wav_bytes(&bad_fmt, None).is_err());

    // Extreme sample rate clamps safely into [8_000, 384_000] during decode.
    let extreme_sr = make_minimal_riff_wav(1, u32::MAX, 16, 1, &[0_u8, 0, 100, 0, 0, 0, 50, 0]);
    let decoded = decode_universal_wav_bytes(&extreme_sr, None);
    assert!(decoded.is_ok());
    if let Ok(wav) = decoded {
        assert!((8_000..=384_000).contains(&wav.sample_rate));
        assert_eq!(wav.channels, 1);
    }

    // Directory path must be rejected by regular-file check.
    assert!(read_universal_wav(Path::new("."), None).is_err());

    // Non-finite ac_peak must return finite defaults.
    let (bits_nan, lsb_nan) = detect_true_quantization_bits(&[0.1, -0.2, 0.3], 16, f64::NAN);
    assert!(bits_nan.is_finite() && lsb_nan.is_finite());

    // Extreme sample rates in loudness measurement and 24-bit encoding must remain finite & bounded.
    let tone = synth_tone(48_000, 4_096, 220.0, 0.25);
    let lufs_hi = measure_active_k_loudness_lufs(std::slice::from_ref(&tone), 0, u32::MAX);
    let lufs_lo = measure_active_k_loudness_lufs(std::slice::from_ref(&tone), 0, 0);
    assert!(lufs_hi.is_finite() && lufs_lo.is_finite());

    let encoded_hi = encode_stereo_24bit_tpdf_wav_bytes(&tone[..256], &tone[..256], u32::MAX);
    assert_eq!(encoded_hi.len(), 44 + 256 * 6);

    // Mismatched wav.channels = usize::MAX on empty ch_data must NOT OOM or panic.
    let empty_hostile = UniversalWav {
        channels: usize::MAX,
        sample_rate: u32::MAX,
        bits_per_sample: 24,
        format_tag: 1,
        sub_format: 1,
        ch_data: Vec::new(),
    };
    let bad_cfg = EqualDepthConfig {
        label: String::from("AdversarialEmpty"),
        target_lufs: f64::NAN,
        peak_ceiling_dbfs: f64::INFINITY,
        target_clean_floor_dbfs: f64::NEG_INFINITY,
    };
    let empty_res = rerecord_to_equal_depth_studio_canvas(&empty_hostile, bad_cfg.clone());
    assert!(empty_res.out_channels.is_empty());
    assert!((8_000..=384_000).contains(&empty_res.sample_rate));

    // Quiet-block NaN samples and huge gap_frames in locked A/B builder must stay finite & bounded.
    let mut dirty = synth_tone(44_100, 4_096, 261.63, 0.2);
    dirty[0] = f64::NAN;
    dirty[1] = f64::INFINITY;
    dirty[2] = f64::NEG_INFINITY;
    let dirty_wav = UniversalWav {
        channels: 1,
        sample_rate: u32::MAX,
        bits_per_sample: 24,
        format_tag: 1,
        sub_format: 1,
        ch_data: vec![dirty],
    };
    let rec = rerecord_to_equal_depth_studio_canvas(&dirty_wav, bad_cfg);
    assert!(rec.receipt.out_peak_dbfs.is_finite());
    assert!(rec.receipt.dc_offset_removed_lsbs.is_finite());
    assert!(rec.out_channels.iter().flatten().all(|v| v.is_finite()));

    let ab_bytes = build_locked_two_take_ab_wav_24bit(&dirty_wav, &rec, Some(512), usize::MAX);
    assert!(ab_bytes.len() >= 44);
    assert_eq!(&ab_bytes[0..4], b"RIFF");
}

#[test]
fn stage4_archival_splicer_and_soft_track_guard_non_finite_and_sr_extremes() {
    let mut left = synth_tone(48_000, 3_072, 110.0, 0.3);
    left[10] = f64::NAN;
    left[20] = f64::INFINITY;
    left[30] = 1.0e200;
    let right = synth_tone(48_000, 3_072, 220.0, 0.25);

    for &sr in &[0_u32, 8_000, 384_000, u32::MAX] {
        let wav = UniversalWav {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 24,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![left.clone(), right.clone()],
        };
        let spliced = stream_full_mix_archival_spliced_master(&wav, false);
        assert!(spliced.null_residual_dbfs.is_finite());
        assert!(spliced.max_abs_reconstruction_err.is_finite());
        assert!(spliced.subsonic_excursion_ratio.is_finite());
        for band in &spliced.bands {
            assert!(band.peak_dbfs.is_finite());
            assert!(band.rms_dbfs.is_finite());
            assert!(band.energy_share_pct.is_finite());
        }
    }

    let soft_wav = UniversalWav {
        channels: 1,
        sample_rate: u32::MAX,
        bits_per_sample: 16,
        format_tag: 1,
        sub_format: 1,
        ch_data: vec![synth_tone(48_000, 4_096, 261.63, 0.05)],
    };
    let soft_res = rerecord_soft_track_to_24bit_headroom(&soft_wav, f64::NAN, Some(f64::INFINITY));
    assert!((8_000..=384_000).contains(&soft_res.sample_rate));
    assert!(soft_res.diagnostics.target_peak_dbfs.is_finite());
    assert!(soft_res.left_24bit_ready.iter().all(|v| v.is_finite()));
}

#[test]
fn stage4_scvec_v2_outgest_guards_nan_prior_and_overflow_transient_ticks() {
    let overtones: [f64; 6] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    let prior = RosettaPriorView {
        id: "stage4-flute-adversarial",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (260.0, 1200.0),
        overtone_ratios: &overtones,
        characteristic_cutoff_or_peak_hz: 1_800.0,
        loaded_q_or_brassiness: f64::NAN,
        decay_fast_slow_db_per_s: (4.0, 2.0),
    };
    let sig = synth_tone(44_100, 4_410, 440.0, 0.35);
    let mut doc = ingest_with_rosetta_prior(&sig, 44_100, &prior);

    // Inject an adversarial transient atom at u64::MAX start_tick and NaN curve anchors.
    doc.transient_atoms.push(ScvecTransientAtom {
        start_tick: u64::MAX,
        duration_ticks: u64::MAX,
        center_hz: f32::NAN,
        bandwidth_q: f32::INFINITY,
        peak_amp: 0.5,
    });
    if let Some(first_anchor) = doc.f0_cents.anchors.first_mut() {
        first_anchor.val = f32::NAN;
    }

    for &target_sr in &[8_000_u32, 384_000_u32] {
        let rendered = outgest_with_rosetta_prior(&doc, target_sr, &prior);
        assert!(!rendered.is_empty());
        assert!(rendered.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn stage4_rosetta_bank_and_four_layer_triangulation_guard_malformed_inputs() {
    // Directory rejection in read_any_wav_file.
    assert!(read_any_wav_file(Path::new("."), 1.0).is_err());

    // Overflowing vcs_len inside a packed Rosetta swatch bank must fail cleanly without panic.
    let swatch = HarvestedRosettaSwatch {
        rosetta_id: String::from("stage4-test-swatch"),
        display_name: String::from("Stage4 Test Swatch"),
        nominal_midi: 60,
        detected_midi: 60,
        octave_bug_semitones: 0,
        textbook_formant_hz: 600.0,
        pre_onset_room_snr_db: 50.0,
        tonal_spine_fidelity: 0.95,
        vcs1_bytes: vec![1, 2, 3, 4],
        signature: SonicSignatureV1 {
            observed_f0_hz: 261.63,
            harmonic_tilt_db_per_oct: -4.0,
            even_odd_balance_db: 0.5,
            stiffness_dispersion_b: 1.0e-5,
            harmonic_amp_ratios: [
                1.0, 0.5, 0.3, 0.2, 0.1, 0.08, 0.05, 0.03, 0.02, 0.01, 0.01, 0.01,
            ],
            body_formant_shape: [0.125; 8],
            donor_tonal_bark_share: [
                f64::NAN,
                f64::INFINITY,
                0.2,
                0.2,
                0.1,
                0.1,
                0.1,
                0.1,
                0.1,
                0.1,
            ],
            natural_bark_air_ratios: [0.05; 10],
            low_warmth_share_db: -6.0,
            dominant_formant_hz: 600.0,
            hf_air_frost_db: -24.0,
            crest_factor_db: 12.0,
            attack_rise_ms: 8.0,
            decay_slope_db_per_s: -6.0,
            phase_coherence: 0.95,
        },
    };
    let mut packed = pack_rosetta_swatch_bank(std::slice::from_ref(&swatch));
    // Corrupt the trailing vcs_len u32 to u32::MAX to force checked_add rejection.
    let tail_len = packed.len();
    if tail_len >= 8 {
        let len_offset = tail_len - 8;
        packed[len_offset..len_offset + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    }
    assert!(unpack_rosetta_swatch_bank(&packed).is_err());

    // Extreme sample rate in classify_against_swatch_bank must clamp safely.
    let probe = synth_tone(44_100, 2_048, 261.63, 0.25);
    let matches = classify_against_swatch_bank(&probe, u32::MAX, std::slice::from_ref(&swatch));
    assert_eq!(matches.len(), 1);
    assert!(matches[0].similarity_pct.is_finite());

    // FourLayerTriangulationConfig::new clamps sample_rate and triangulation stays finite with NaN donor shares.
    let cfg = FourLayerTriangulationConfig::new(u32::MAX, f64::NAN);
    assert_eq!(cfg.sample_rate, 384_000);

    let cfg_ok = FourLayerTriangulationConfig::new(44_100, 0.85);
    let tri = solve_four_layer_triangulation(&probe, None, &swatch, None, &cfg_ok);
    assert!(tri.layer4_working_pcm.iter().all(|v| v.is_finite()));
    assert!(tri.match_after_pct.is_finite());
    assert!(tri.low_body_restored_db.is_finite());
}

#[test]
fn stage4_ingest_router_body_lift_and_wasserstein_healer_guard_boundaries() {
    let mut left = synth_tone(48_000, 4_096, 196.0, 0.25);
    let mut right = synth_tone(48_000, 4_096, 293.66, 0.25);
    left[128] = f64::NAN;
    left[129] = 1.0e200;
    right[256] = f64::NEG_INFINITY;

    let wav = UniversalWav {
        channels: 2,
        sample_rate: u32::MAX,
        bits_per_sample: 24,
        format_tag: 1,
        sub_format: 1,
        ch_data: vec![left.clone(), right.clone()],
    };
    let receipt = route_incoming_audio_asset(&wav, IngestPolicy::default());
    assert!(receipt.equal_depth_receipt.raw_peak_dbfs.is_finite());

    let (bands_l, bands_r) = splice_stereo_4_speaker_bands(u32::MAX, &left, &right, true);
    for b in 0..4 {
        assert_eq!(bands_l[b].len(), left.len());
        assert_eq!(bands_r[b].len(), right.len());
        assert!(bands_l[b].iter().all(|v| v.is_finite()));
        assert!(bands_r[b].iter().all(|v| v.is_finite()));
    }

    // RealRecordingWassersteinHealer boundary heal check with non-finite samples inside gap.
    let healer = RealRecordingWassersteinHealer::new(1_024, u32::MAX);
    let mut sig = synth_tone(48_000, 4_096, 330.0, 0.3);
    for slot in &mut sig[1_500..1_620] {
        *slot = 0.0;
    }
    let (healed, tel) = healer.heal_mid_bend_dropout(&sig, 1_500, 1_620);
    assert_eq!(healed.len(), sig.len());
    assert!(healed.iter().all(|v| v.is_finite()));
    assert!(tel.wasserstein_w2_hz.is_finite());
}
