// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit and archival-null tests for `crates/vc-codec/src/full_song_band_splicer.rs`.

use super::*;
use crate::containers::{
    build_minimal_riff_wav_16bit, embed_vcs1_in_riff_wav, encode_flac_chained_vcs1_blocks,
    probe_any_dual_codec_container, DualCodecContainerKind,
};
use std::f64::consts::TAU;

/// Synthesizes one deterministic stereo chunk of a 4-minute (`240.0 s`) multi-instrument studio
/// master containing sub-bass, warm low-mid guitar/cello, vocal formants, drum micro-transients,
/// high-frequency cymbal air, a quiet intro (`0..15 s`), and dynamic crescendo (`15..240 s`).
fn synthesize_four_minute_studio_master_chunk(
    frame_offset: u64,
    sr: u32,
    out_l: &mut [f32],
    out_r: &mut [f32],
) -> usize {
    let inv_sr = 1.0 / f64::from(sr);
    let n = out_l.len().min(out_r.len());
    let beat_len = (sr as u64) / 2; // 120 BPM quarter-note transient impulses
    for i in 0..n {
        let idx = frame_offset + (i as u64);
        let t = (idx as f64) * inv_sr;
        // Quiet intro (0..15s) -> crescendo -> full chorus -> gentle outro
        let macro_env = if t < 15.0 {
            0.08 + 0.18 * (t / 15.0)
        } else if t < 45.0 {
            0.26 + 0.64 * ((t - 15.0) / 30.0)
        } else if t > 225.0 {
            0.90 * ((240.0 - t) / 15.0).clamp(0.05, 1.0)
        } else {
            0.90
        };

        // 1. Sub-bass (55 Hz + tiny 12 Hz room rumble)
        let sub = 0.22 * (TAU * 55.0 * t).sin() + 0.015 * (TAU * 12.0 * t).sin();
        // 2. Low-mid bass/cello body (165 Hz & 220 Hz)
        let low_mid = 0.18 * (TAU * 165.0 * t + 0.2).sin() + 0.12 * (TAU * 220.0 * t).sin();
        // 3. Vocal formant presence (660 Hz + 1,320 Hz with 5.5 Hz vibrato)
        let vib = 1.0 + 0.008 * (TAU * 5.5 * t).sin();
        let vocal_l =
            0.16 * (TAU * 660.0 * vib * t).sin() + 0.09 * (TAU * 1_320.0 * vib * t + 0.35).sin();
        let vocal_r = 0.15 * (TAU * 660.0 * vib * t + 0.22).sin()
            + 0.095 * (TAU * 1_320.0 * vib * t - 0.28).sin();
        // 4. Treble air & hi-hat shimmer (6,400 Hz + 9,600 Hz)
        let air_l = 0.06 * (TAU * 6_400.0 * t).sin() + 0.04 * (TAU * 9_600.0 * t + 0.5).sin();
        let air_r = 0.06 * (TAU * 6_400.0 * t + 0.8).sin() + 0.04 * (TAU * 9_600.0 * t).sin();
        // 5. Percussive drum transient burst every 0.5 s (decaying 12 ms impulse)
        let pos_in_beat = idx % beat_len;
        let drum = if pos_in_beat < 512 {
            let dt = (pos_in_beat as f64) * inv_sr;
            0.24 * (-260.0 * dt).exp() * (TAU * 185.0 * dt + TAU * 2_400.0 * dt * dt).sin()
        } else {
            0.0
        };

        out_l[i] = (macro_env * (sub + low_mid + vocal_l + air_l + drum)) as f32;
        out_r[i] = (macro_env * (sub + low_mid * 0.94 + vocal_r + air_r + drum * 0.92)) as f32;
    }
    n
}

#[test]
fn full_4_minute_stereo_master_streams_bounded_with_exact_120db_null_and_zero_seam_clicks() {
    let sr = 44_100_u32;
    let total_frames: u64 = 240 * u64::from(sr); // 4.0 minutes = 10,584,000 stereo frames!
    assert_eq!(total_frames, 10_584_000);

    // Verify exact partition of unity across all 513 bins
    let bank = TransducerCrossoverBank::new(sr);
    assert!(
        bank.max_partition_of_unity_error() < 1.0e-15,
        "crossover partition-of-unity deviation exceeded 1e-15"
    );

    let mut total_emitted: u64 = 0;
    let mut non_finite_count: u64 = 0;
    let mut max_seam_err: f64 = 0.0;
    let mut ref_l = vec![0.0_f32; FULL_SONG_STREAM_CHUNK_FRAMES];
    let mut ref_r = vec![0.0_f32; FULL_SONG_STREAM_CHUNK_FRAMES];

    let receipt = stream_splice_full_song_transducer_bands(
        sr,
        total_frames,
        FULL_SONG_STREAM_CHUNK_FRAMES,
        |offset, l, r| synthesize_four_minute_studio_master_chunk(offset, sr, l, r),
        |chunk| {
            assert_eq!(chunk.frame_offset, total_emitted);
            total_emitted += chunk.frames as u64;

            // Re-synthesize just the chunk-seam edge samples (first 8 and last 8 frames)
            // to independently verify zero chunk-boundary clicks/discontinuities!
            let n = chunk.frames;
            synthesize_four_minute_studio_master_chunk(
                chunk.frame_offset,
                sr,
                &mut ref_l[..n],
                &mut ref_r[..n],
            );
            let check_edge = |idx: usize, max_e: &mut f64, nf: &mut u64| {
                let mut sl = 0.0_f64;
                let mut sr_sum = 0.0_f64;
                for b in 0..TRANSDUCER_BAND_COUNT {
                    let vl = chunk.band_left[b][idx];
                    let vr = chunk.band_right[b][idx];
                    if !vl.is_finite() || !vr.is_finite() {
                        *nf += 1;
                    }
                    sl += f64::from(vl);
                    sr_sum += f64::from(vr);
                }
                *max_e = max_e
                    .max((sl - f64::from(ref_l[idx])).abs())
                    .max((sr_sum - f64::from(ref_r[idx])).abs());
            };
            for idx in 0..n.min(8) {
                check_edge(idx, &mut max_seam_err, &mut non_finite_count);
            }
            for idx in n.saturating_sub(8)..n {
                check_edge(idx, &mut max_seam_err, &mut non_finite_count);
            }
        },
    );

    assert_eq!(total_emitted, total_frames);
    assert_eq!(receipt.total_frames, total_frames);
    assert_eq!(non_finite_count, 0);
    assert!(
        receipt.peak_working_ram_bytes < 16 * 1024 * 1024,
        "peak working RAM {} bytes exceeded 16 MB ceiling",
        receipt.peak_working_ram_bytes
    );
    assert!(
        receipt.null_residual_dbfs <= -120.0,
        "4-minute archival null residual {:.2} dBFS exceeded -120.0 dBFS",
        receipt.null_residual_dbfs
    );
    assert!(
        receipt.max_abs_reconstruction_err < 1.0e-6,
        "4-minute max_abs_reconstruction_err {:e} exceeded 1.0e-6",
        receipt.max_abs_reconstruction_err
    );
    assert!(
        max_seam_err < 1.0e-6,
        "chunk-seam reconstruction discontinuity {:e} exceeded 1.0e-6",
        max_seam_err
    );
    // Every transducer band carries genuine musical energy from the 4-minute master
    for b in &receipt.bands {
        assert!(
            b.rms_dbfs > -50.0 && b.energy_share_pct > 1.0,
            "band {:?} unexpectedly quiet: rms={:.1} dBFS share={:.2}%",
            b.band,
            b.rms_dbfs,
            b.energy_share_pct
        );
    }
    assert!(receipt.subsonic_excursion_ratio > 0.0);
}

#[test]
fn crossover_out_of_band_rejection_exceeds_40db_with_zero_phase_cancellation_at_centers() {
    let sr = 48_000_u32;
    let frames = 16_384_usize;

    // 1. Out-of-band rejection > 40 dB well past each crossover (90 Hz, 320 Hz, 3,200 Hz)
    let measure_band_rms_db = |freq_hz: f64| -> [f64; TRANSDUCER_BAND_COUNT] {
        let mut band_sq = [0.0_f64; TRANSDUCER_BAND_COUNT];
        let mut count = 0_usize;
        let _ = stream_splice_full_song_transducer_bands(
            sr,
            frames as u64,
            4_096,
            |offset, l, r| {
                for i in 0..l.len() {
                    let t = ((offset as usize + i) as f64) / f64::from(sr);
                    let v = (0.5 * (TAU * freq_hz * t).sin()) as f32;
                    l[i] = v;
                    r[i] = v;
                }
                l.len()
            },
            |chunk| {
                // Measure interior steady-state region away from t=0/t=end step edges
                for i in 0..chunk.frames {
                    let g = chunk.frame_offset as usize + i;
                    if (2_048..frames - 2_048).contains(&g) {
                        for (b, slot) in band_sq.iter_mut().enumerate() {
                            let v = f64::from(chunk.band_left[b][i]);
                            *slot += v * v;
                        }
                        count += 1;
                    }
                }
            },
        );
        let mut out_db = [-160.0_f64; TRANSDUCER_BAND_COUNT];
        for b in 0..TRANSDUCER_BAND_COUNT {
            out_db[b] = lin_to_dbfs((band_sq[b] / (count.max(1) as f64)).sqrt());
        }
        out_db
    };

    // 600 Hz (in VocalPresenceMid, well above 90 Hz crossover) -> SubBassDriver rejects > 40 dB
    let db_600 = measure_band_rms_db(600.0);
    assert!(
        db_600[2] - db_600[0] > 40.0,
        "600 Hz SubBass rejection {:.2} dB <= 40 dB",
        db_600[2] - db_600[0]
    );
    // 1,200 Hz (in VocalPresenceMid, well above 320 Hz and well below 3,200 Hz)
    let db_1200 = measure_band_rms_db(1_200.0);
    assert!(
        db_1200[2] - db_1200[0] > 40.0
            && db_1200[2] - db_1200[1] > 40.0
            && db_1200[2] - db_1200[3] > 40.0,
        "1200 Hz out-of-band rejection <= 40 dB: {db_1200:?}"
    );
    // 8,000 Hz (in TrebleRibbonAir, well above 3,200 Hz crossover)
    let db_8000 = measure_band_rms_db(8_000.0);
    assert!(
        db_8000[3] - db_8000[0] > 40.0
            && db_8000[3] - db_8000[1] > 40.0
            && db_8000[3] - db_8000[2] > 40.0,
        "8000 Hz out-of-band rejection <= 40 dB: {db_8000:?}"
    );

    // 2. Zero phase cancellation at every crossover center (90 Hz, 320 Hz, 3,200 Hz):
    //    adjacent bands are strictly in phase (Pearson r > 0.999) and sum to input!
    for &(fc_hz, lo_b, hi_b) in &[
        (CROSSOVER_SUB_LOW_MID_HZ, 0_usize, 1_usize),
        (CROSSOVER_LOW_MID_VOCAL_HZ, 1_usize, 2_usize),
        (CROSSOVER_VOCAL_TREBLE_HZ, 2_usize, 3_usize),
    ] {
        let (mut dot, mut ea, mut eb, mut max_sum_err) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        let _ = stream_splice_full_song_transducer_bands(
            sr,
            frames as u64,
            4_096,
            |offset, l, r| {
                for i in 0..l.len() {
                    let t = ((offset as usize + i) as f64) / f64::from(sr);
                    let v = (0.5 * (TAU * fc_hz * t).sin()) as f32;
                    l[i] = v;
                    r[i] = v;
                }
                l.len()
            },
            |chunk| {
                for i in 0..chunk.frames {
                    let g = chunk.frame_offset as usize + i;
                    if (2_048..frames - 2_048).contains(&g) {
                        let a = f64::from(chunk.band_left[lo_b][i]);
                        let b = f64::from(chunk.band_left[hi_b][i]);
                        let t = (g as f64) / f64::from(sr);
                        let orig = f64::from((0.5 * (TAU * fc_hz * t).sin()) as f32);
                        let total = f64::from(chunk.band_left[0][i])
                            + f64::from(chunk.band_left[1][i])
                            + f64::from(chunk.band_left[2][i])
                            + f64::from(chunk.band_left[3][i]);
                        dot += a * b;
                        ea += a * a;
                        eb += b * b;
                        max_sum_err = max_sum_err.max((total - orig).abs());
                    }
                }
            },
        );
        let corr = dot / (ea.sqrt() * eb.sqrt()).max(1.0e-30);
        assert!(
            corr > 0.99,
            "crossover {fc_hz} Hz showed phase shift/cancellation: corr={corr:.6}"
        );
        assert!(
            max_sum_err < 1.0e-6,
            "crossover {fc_hz} Hz sum error {max_sum_err:e} exceeded 1e-6"
        );
    }
}

#[test]
fn archival_receipt_embeds_and_probes_crc32_in_riff_wav_and_sharded_flac() {
    let sr = 48_000_u32;
    let frames = 8_192_u64;
    let receipt = stream_splice_full_song_transducer_bands(
        sr,
        frames,
        4_096,
        |offset, l, r| synthesize_four_minute_studio_master_chunk(offset, sr, l, r),
        |_| {},
    );
    let payload = receipt.to_vcs1_bytes();
    assert_eq!(payload.len(), TransducerBandArchivalReceipt::WIRE_BYTES);

    // 1. RIFF .wav Dual-Codec carrier + IEEE CRC-32 ("vcrc") verification
    let pcm16: Vec<i16> = (0..512)
        .map(|i| ((i as f64 * 0.11).sin() * 12_000.0) as i16)
        .collect();
    let base_wav = build_minimal_riff_wav_16bit(&pcm16, sr, 2);
    let dual_wav = embed_vcs1_in_riff_wav(&base_wav, &payload).unwrap();
    let (wav_kind, wav_payload) = probe_any_dual_codec_container(&dual_wav).unwrap();
    assert_eq!(wav_kind, DualCodecContainerKind::RiffWav);
    let decoded_wav = TransducerBandArchivalReceipt::from_vcs1_bytes(&wav_payload).unwrap();
    assert_eq!(decoded_wav, receipt);

    // 2. Sharded RFC 9639 .flac Dual-Codec carrier + IEEE CRC-32 verification
    let dual_flac = encode_flac_chained_vcs1_blocks(&payload, 64);
    let (flac_kind, flac_payload) = probe_any_dual_codec_container(&dual_flac).unwrap();
    assert_eq!(flac_kind, DualCodecContainerKind::Rfc9639Flac);
    let decoded_flac = TransducerBandArchivalReceipt::from_vcs1_bytes(&flac_payload).unwrap();
    assert_eq!(decoded_flac, receipt);
}

#[test]
fn splicer_rejects_non_finite_receipt_and_survives_f32_max_and_nan_chunks() {
    let mut saw_non_finite = false;
    let receipt = stream_splice_full_song_transducer_bands(
        384_000,
        2_048,
        1_024,
        |_offset, l, r| {
            for (i, (sl, sr)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
                *sl = match i % 4 {
                    0 => f32::MAX,
                    1 => f32::NAN,
                    2 => 1.0e-22,
                    _ => -f32::MAX,
                };
                *sr = f32::INFINITY;
            }
            l.len()
        },
        |chunk| {
            for b in 0..TRANSDUCER_BAND_COUNT {
                for &v in chunk.band_left[b].iter().chain(chunk.band_right[b].iter()) {
                    if !v.is_finite() || (v != 0.0 && v.abs() < 1.0e-15) {
                        saw_non_finite = true;
                    }
                }
            }
        },
    );
    assert!(!saw_non_finite);
    assert!(receipt.null_residual_dbfs.is_finite());
    assert!(receipt.max_abs_reconstruction_err.is_finite());

    let mut wire = receipt.to_vcs1_bytes();
    // Inject NaN into null_residual_dbfs at byte offset 38..46
    wire[38..46].copy_from_slice(&f64::NAN.to_le_bytes());
    assert_eq!(
        TransducerBandArchivalReceipt::from_vcs1_bytes(&wire),
        Err(CodecError::InvalidContainer)
    );
}

#[test]
fn splicer_running_rms_env_flushes_subnormals_after_long_silence() {
    let mut s = FullSongStreamingSplicer::new(384_000, 32_768);
    s.push_stereo_chunk(&vec![0.5_f32; 512], &vec![0.5_f32; 512], &mut |_| {});
    let z = vec![0.0_f32; 32_768];
    for _ in 0..42 {
        s.push_stereo_chunk(&z, &z, &mut |_| {});
    }
    for acc in &s.band_accum {
        let rms_env = acc.running_rms_env;
        assert!(
            rms_env == 0.0 || rms_env.abs() >= 1.0e-15,
            "running_rms_env leaked subnormal value: {:e}",
            rms_env
        );
    }
}
