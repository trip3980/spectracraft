// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Unit and adversarial regression tests peeled from `ingest_intent_body_lift.rs` (`<= 24 KiB`).

use super::*;
use crate::real_recording_acoustic_guard_and_healer::RealRecordingWassersteinHealer;
use crate::rosetta_v2_contract::{PhysicalDispersionKind, RosettaFamily, RosettaPriorView};
use crate::scvec_v2_engine::{
    audit_outgest_with_rosetta_receipt, ingest_with_rosetta_prior, RosettaMirrorVerdict,
};

#[test]
fn verify_hydrogen_install_ingest_intent_body_lift_and_4band_healer() {
    let sr = 44_100_u32;
    let fs = f64::from(sr);
    let n = 44_100_usize;

    let mut clean_l = vec![0.0_f64; n];
    let mut clean_r = vec![0.0_f64; n];
    for (i, (sl, sr_slot)) in clean_l.iter_mut().zip(clean_r.iter_mut()).enumerate() {
        let t = (i as f64) / fs;
        let accent = if t < 0.12 {
            0.72 * (-14.0 * t).exp() * (TAU * 220.0 * t).sin()
        } else {
            0.0
        };
        let sustain = 0.055
            * ((TAU * 196.0 * t).sin()
                + 0.75 * (TAU * 392.0 * t).sin()
                + 0.45 * (TAU * 1_174.66 * t).sin()
                + 0.25 * (TAU * 4_698.63 * t).sin());
        *sl = (accent + sustain).clamp(-0.82, 0.82);
        *sr_slot = (0.90 * accent + 1.05 * sustain).clamp(-0.82, 0.82);
    }

    let stereo_wav = UniversalWav {
        channels: 2,
        sample_rate: sr,
        bits_per_sample: 24,
        format_tag: 1,
        sub_format: 1,
        ch_data: vec![clean_l.clone(), clean_r.clone()],
    };

    // 1. 0% Archival Pass-Through preserves exact LUFS and stays <= -1.00 dBFS
    let pass_res = execute_engineer_audio_import(
        &stereo_wav,
        EngineerImportOptions::archival_passthrough(UserImportIntent::PolyphonicFullTrack),
        IngestPolicy::default(),
    );
    assert!((pass_res.body_gain_delta_lu).abs() < 0.02);
    assert!(pass_res.output_true_peak_dbfs <= -0.99);

    // 2. +85% Upward Body Lift raises quiet inner musical sustain >= +3.5 dB while holding true peak <= -1.00 dBFS
    let mut lift_opts =
        EngineerImportOptions::with_upward_body_lift(UserImportIntent::PolyphonicFullTrack, 0.85);
    lift_opts.repair_detected_faults = false;
    let lift_res = execute_engineer_audio_import(&stereo_wav, lift_opts, IngestPolicy::default());
    let quiet_slice = 12_000..40_000;
    let rms_before = (stereo_wav.ch_data[0][quiet_slice.clone()]
        .iter()
        .map(|v| v * v)
        .sum::<f64>()
        / (quiet_slice.len() as f64))
        .sqrt();
    let rms_after = (lift_res.wav.ch_data[0][quiet_slice.clone()]
        .iter()
        .map(|v| v * v)
        .sum::<f64>()
        / (quiet_slice.len() as f64))
        .sqrt();
    let quiet_body_lift_db = 20.0 * (rms_after / rms_before.max(1.0e-12)).log10();
    assert!(
        quiet_body_lift_db >= 3.5,
        "Expected >= +3.5 dB upward body lift on quiet musical sustain, got {:+.2} dB",
        quiet_body_lift_db
    );
    assert!(
        lift_res.body_gain_delta_lu >= 0.9,
        "Expected positive integrated LUFS gain, got {:+.2} LU",
        lift_res.body_gain_delta_lu
    );
    assert!(
        lift_res.output_true_peak_dbfs <= -0.99,
        "True peak exceeded -1.00 dBFS ceiling: {:+.2} dBFS",
        lift_res.output_true_peak_dbfs
    );

    // 3. 4-Band + Rosetta Prior Healer repairs simultaneous 38 Hz plosive + -6 dBFS clip + 18-sample dropout
    let mut dmg_l = clean_l.clone();
    let mut dmg_r = clean_r.clone();
    for i in 8_000..24_000 {
        let u = ((i - 8_000) as f64) / 16_000.0;
        let boom = 0.28 * (PI * u).sin() * (TAU * 38.0 * ((i as f64) / fs)).sin();
        dmg_l[i] += boom;
        dmg_r[i] += boom;
    }
    let rail = 0.50_f64;
    for (sl, sr_slot) in dmg_l.iter_mut().zip(dmg_r.iter_mut()) {
        *sl = sl.clamp(-rail, rail);
        *sr_slot = sr_slot.clamp(-rail, rail);
    }
    for k in 0..18_usize {
        dmg_l[15_000 + k] = 0.0;
        dmg_r[15_000 + k] = 0.0;
    }

    let snr_db = |tl: &[f64], tr: &[f64]| -> f64 {
        let mut sig = 0.0_f64;
        let mut err = 0.0_f64;
        for i in 0..n {
            sig += clean_l[i] * clean_l[i] + clean_r[i] * clean_r[i];
            let dl = tl[i] - clean_l[i];
            let dr = tr[i] - clean_r[i];
            err += dl * dl + dr * dr;
        }
        10.0 * (sig / err.max(1.0e-18)).log10()
    };

    let before_snr = snr_db(&dmg_l, &dmg_r);
    let (healed_l, healed_r, heal_sum) =
        heal_4band_with_rosetta_prior(sr, &dmg_l, &dmg_r, rail, 0.002);
    let after_snr = snr_db(&healed_l, &healed_r);

    assert!(heal_sum.repaired_dropout_spans >= 2);
    assert!(heal_sum.declipped_plateaus >= 1);
    assert!(heal_sum.attenuated_sub_plosive_frames > 100);
    assert!(
        after_snr - before_snr >= 6.5,
        "Expected >= +6.5 dB 4-band Rosetta SNR recovery, got before={before_snr:.2} dB, after={after_snr:.2} dB"
    );

    // 4. Re-importing an already +85% lifted carrier with PriorCodecSignalState applies 0.0 double-lift
    let reimport_res = execute_idempotent_engineer_audio_import(
        &lift_res.wav,
        lift_opts,
        Some(PriorCodecSignalState {
            already_upward_body_lift: 0.85,
            already_peeled_room_hiss: true,
            already_healed_faults: true,
            original_source_lufs: Some(lift_res.input_lufs),
        }),
        IngestPolicy::default(),
    );
    assert!(reimport_res.applied_upward_body_lift.abs() < 1.0e-9);
    assert!((reimport_res.output_lufs - lift_res.output_lufs).abs() < 0.02);
}

#[test]
fn adversarial_ingest_intent_body_lift_sanitizes_passthrough_nan_and_biquad() {
    let mut hp = ImportBiquad2::highpass(f64::NAN, f64::NAN, f64::NAN);
    assert!(hp.step(0.5).is_finite());
    let mut hs = ImportBiquad2::k_weight_high_shelf(0.0);
    assert!(hs.step(0.5).is_finite());
    let lufs_huge = measure_stereo_k_weighted_lufs(&[1.0e200_f64; 64], &[0.0_f64; 64], 48_000);
    assert!(lufs_huge.is_finite());

    let mut ch = vec![0.2_f64; 2048];
    ch[0] = f64::NAN;
    ch[1] = f64::INFINITY;
    let wav = UniversalWav {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 24,
        format_tag: 1,
        sub_format: 1,
        ch_data: vec![ch],
    };
    let mut opts =
        EngineerImportOptions::archival_passthrough(UserImportIntent::PolyphonicFullTrack);
    opts.repair_detected_faults = false;
    let res = execute_engineer_audio_import(&wav, opts, IngestPolicy::default());
    assert!(res.healed_pre_lift_left.iter().all(|v| v.is_finite()));
    assert!(res.healed_pre_lift_right.iter().all(|v| v.is_finite()));
    assert!(res.wav.ch_data[0].iter().all(|v| v.is_finite()));
    assert!(res.input_lufs.is_finite() && res.output_lufs.is_finite());
}

#[test]
fn splice_4band_room_peel_normalizes_win_n_across_sample_rates() {
    let n_48 = 16_384_usize;
    let n_384 = 131_072_usize;
    let make_noise = |len: usize| -> Vec<f64> {
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        (0..len)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                let u = ((state >> 11) as f64) / ((1_u64 << 53) as f64);
                (u * 2.0 - 1.0) * 3.16e-5
            })
            .collect()
    };
    let noise_48 = make_noise(n_48);
    let noise_384 = make_noise(n_384);

    let (peeled_48, _) = splice_stereo_4_speaker_bands(48_000, &noise_48, &noise_48, true);
    let (raw_48, _) = splice_stereo_4_speaker_bands(48_000, &noise_48, &noise_48, false);
    let (peeled_384, _) = splice_stereo_4_speaker_bands(384_000, &noise_384, &noise_384, true);
    let (raw_384, _) = splice_stereo_4_speaker_bands(384_000, &noise_384, &noise_384, false);

    let rms_mid_high = |bands: &[Vec<f64>; 4]| -> f64 {
        let e: f64 = bands[2]
            .iter()
            .zip(bands[3].iter())
            .map(|(&a, &b)| {
                let s = a + b;
                s * s
            })
            .sum();
        (e / (bands[2].len().max(1) as f64)).sqrt()
    };
    let ratio_48 = rms_mid_high(&peeled_48) / rms_mid_high(&raw_48).max(1.0e-18);
    let ratio_384 = rms_mid_high(&peeled_384) / rms_mid_high(&raw_384).max(1.0e-18);
    assert!(
        ratio_48 < 0.70 && ratio_384 < 0.70,
        "Expected -90 dBFS noise peeling at both 48 kHz ({ratio_48:.3}) and 384 kHz ({ratio_384:.3})"
    );
}

#[test]
fn ticket_0671_empty_channel_import_healer_bridge_and_rosetta_outgest_overflow_guards() {
    // Ticket #2: empty channel 0 with sample_rate = 0 and non-empty channel 1 clamps sample_rate and clears all channels.
    let ragged_zero_sr = UniversalWav {
        channels: 2,
        sample_rate: 0,
        bits_per_sample: 24,
        format_tag: 1,
        sub_format: 1,
        ch_data: vec![vec![], vec![0.5_f64; 64]],
    };
    let res = execute_engineer_audio_import(
        &ragged_zero_sr,
        EngineerImportOptions::archival_passthrough(UserImportIntent::SoloMicrophoneTake),
        IngestPolicy::default(),
    );
    assert_eq!(res.wav.sample_rate, 8_000);
    assert!(res.wav.ch_data.iter().all(Vec::is_empty));

    let ragged_max_sr = UniversalWav {
        channels: 2,
        sample_rate: u32::MAX,
        bits_per_sample: 24,
        format_tag: 1,
        sub_format: 1,
        ch_data: vec![vec![0.5_f64; 64], vec![]],
    };
    let res_max = execute_engineer_audio_import(
        &ragged_max_sr,
        EngineerImportOptions::archival_passthrough(UserImportIntent::SoloMicrophoneTake),
        IngestPolicy::default(),
    );
    assert_eq!(res_max.wav.sample_rate, 384_000);
    assert!(res_max.wav.ch_data.iter().all(Vec::is_empty));

    // Ticket #5: stationary 1.0e200 envelope must not overflow geometric collar product into false dropouts.
    let stationary_huge = [1.0e200_f64; 9];
    assert!(
        RealRecordingWassersteinHealer::detect_sub6frame_micro_dropouts(&stationary_huge, -12.0)
            .is_empty()
    );

    // Ticket #6: 1.0e200 DC buffer must not overflow rend_rms to Inf -> -120 dBFS fake silence in Rosetta outgest audit.
    let flute_prior = RosettaPriorView {
        id: "boehm_flute",
        family: RosettaFamily::WoodwindsAndFreeReeds,
        dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
        f0_range_hz: (246.94, 2349.3),
        overtone_ratios: &[1.0, 2.0, 3.0, 4.0],
        characteristic_cutoff_or_peak_hz: 2050.0,
        loaded_q_or_brassiness: 0.35,
        decay_fast_slow_db_per_s: (0.0, 18.0),
    };
    let silent_doc = ingest_with_rosetta_prior(&[0.0_f64; 16_384], 48_000, &flute_prior);
    let verdict = audit_outgest_with_rosetta_receipt(
        &[1.0e200_f64; 16_384],
        48_000,
        &silent_doc.receipt,
        &flute_prior,
        440.0,
    );
    assert!(
        matches!(
            verdict,
            RosettaMirrorVerdict::RejectedIntegratedLoudnessDrift { rendered_dbfs, .. }
                if rendered_dbfs > 3000.0
        ),
        "Expected RejectedIntegratedLoudnessDrift on 1.0e200 DC buffer, got {verdict:?}"
    );
}
