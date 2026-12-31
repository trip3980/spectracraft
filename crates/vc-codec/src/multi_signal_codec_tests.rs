// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit and adversarial tests for `crates/vc-codec/src/multi_signal_codec.rs`.

use super::*;
use crate::containers::{
    build_minimal_flac_header, build_minimal_m4a_header, build_minimal_riff_wav_16bit,
    embed_vcs1_in_flac_sharded, embed_vcs1_in_riff_wav, inject_m4a_uuid_vcs1_pocket,
    write_dual_codec_aiff, write_dual_codec_bw64,
};
use std::f64::consts::TAU;

#[test]
fn verify_hydrogen_install_multi_signal_codec_across_all_5_containers_and_source_recovery() {
    let sr = 44_100_u32;
    let fs = f64::from(sr);
    let n = 16_384_usize;

    let mut clean_base_l = vec![0.0_f32; n];
    let mut clean_base_r = vec![0.0_f32; n];
    let mut raw_damaged_l = vec![0.0_f32; n];
    let mut raw_damaged_r = vec![0.0_f32; n];
    let mut body_lifted_l = vec![0.0_f32; n];
    let mut body_lifted_r = vec![0.0_f32; n];

    for i in 0..n {
        let t = (i as f64) / fs;
        let strike = if t >= 0.02 {
            0.30 * (-(t - 0.02) / 0.0025).exp() * (TAU * 2_200.0 * (t - 0.02)).sin()
        } else {
            0.0
        };
        let quiet_body = 0.06
            * ((TAU * 110.0 * t).sin()
                + 0.8 * (TAU * 330.0 * t).sin()
                + 0.6 * (TAU * 990.0 * t).sin()
                + 0.3 * (TAU * 4_400.0 * t).sin());
        let base_val = (strike + quiet_body) as f32;
        clean_base_l[i] = base_val;
        clean_base_r[i] = 0.95 * base_val;
        raw_damaged_l[i] = clean_base_l[i];
        raw_damaged_r[i] = clean_base_r[i];

        // Carrier has +5.0 dB upward body lift on quiet sustain while keeping strike intact
        let lifted_val = (strike + 1.78 * quiet_body) as f32;
        body_lifted_l[i] = lifted_val;
        body_lifted_r[i] = 0.95 * lifted_val;
    }

    // Inject an 18-sample dropout hole in raw_damaged that healed_base repaired
    for k in 0..18_usize {
        raw_damaged_l[6_000 + k] = 0.0;
        raw_damaged_r[6_000 + k] = 0.0;
    }

    let mut rosetta_88 = [0_u8; 88];
    for idx in 0..22_usize {
        let o = idx * 4;
        rosetta_88[o..o + 4].copy_from_slice(&((idx as f32) * 1.25).to_le_bytes());
    }

    let mask =
        SIG_UPWARD_BODY_LIFT_APPLIED | SIG_PASSIVE_ROOM_HISS_PEELED | SIG_DROPOUT_HOLES_BRIDGED;
    let bundle = build_multi_signal_codec_bundle(
        sr,
        CodecImportIntentTag::PolyphonicFullTrack,
        mask,
        Some(1), // steinway_model_b_211_uiowa
        Some(rosetta_88),
        0.85,
        -18.40,
        -14.20,
        -4.50,
        1,
        0,
        0,
        &raw_damaged_l,
        &raw_damaged_r,
        &clean_base_l,
        &clean_base_r,
        &body_lifted_l,
        &body_lifted_r,
    );

    assert!((bundle.ledger.net_body_lift_lu() - 4.20).abs() < 1.0e-3);
    assert!(bundle.ledger.has_fault_repairs());
    assert_eq!(bundle.sparse_fault_patches.len(), 1);

    let payload = bundle.to_vcs1_bytes();
    let pcm16: Vec<i16> = body_lifted_l
        .iter()
        .take(512)
        .map(|&x| (x.clamp(-1.0, 1.0) * 32_767.0) as i16)
        .collect();

    // 1. Prove VCS1MSB1 embeds & round-trips losslessly across ALL FIVE Law 38 containers + raw VCS1!
    let wav_base = build_minimal_riff_wav_16bit(&pcm16, sr, 1);
    let c_wav = embed_vcs1_in_riff_wav(&wav_base, &payload).expect("embed RIFF WAV");
    let c_bw64 = write_dual_codec_bw64(&pcm16, sr, 1, &payload);
    let flac_hdr = build_minimal_flac_header(sr, 1, 512);
    let c_flac = embed_vcs1_in_flac_sharded(&flac_hdr, &payload, 4_096).expect("embed FLAC");
    let c_aiff = write_dual_codec_aiff(&pcm16, sr, &payload);
    let m4a_hdr = build_minimal_m4a_header();
    let c_m4a = inject_m4a_uuid_vcs1_pocket(&m4a_hdr, &payload);

    for (expected_kind, bytes) in [
        (DualCodecContainerKind::RawVcs1, payload.as_slice()),
        (DualCodecContainerKind::RiffWav, c_wav.as_slice()),
        (DualCodecContainerKind::BroadcastBw64, c_bw64.as_slice()),
        (DualCodecContainerKind::Rfc9639Flac, c_flac.as_slice()),
        (DualCodecContainerKind::AppleAiff, c_aiff.as_slice()),
        (DualCodecContainerKind::IsoBmffM4a, c_m4a.as_slice()),
    ] {
        let (kind, decoded) = probe_and_decode_any_dual_codec_container(bytes)
            .expect("valid container")
            .expect("pocket found");
        assert_eq!(kind, expected_kind);
        match decoded {
            DecodedVcs1Pocket::MultiSignalBundle(b) => assert_eq!(*b, bundle),
            other => panic!("unexpected pocket variant: {other:?}"),
        }
    }

    // 2. Prove dialing body lift back to 0.0 recovers original un-lifted sustain RMS within 0.25 dB!
    let (rec_base_l, rec_base_r) = dial_carrier_between_source_and_lifted_body(
        sr,
        &body_lifted_l,
        &body_lifted_r,
        &bundle,
        0.0,
    );
    let sustain_range = 4_096..14_336;
    let rms_of = |buf: &[f32]| -> f64 {
        (buf[sustain_range.clone()]
            .iter()
            .map(|&v| f64::from(v) * f64::from(v))
            .sum::<f64>()
            / (sustain_range.len() as f64))
            .sqrt()
    };
    let orig_rms_db = 20.0 * rms_of(&clean_base_l).log10();
    let lifted_rms_db = 20.0 * rms_of(&body_lifted_l).log10();
    let recovered_rms_db = 20.0 * rms_of(&rec_base_l).log10();
    assert!(lifted_rms_db - orig_rms_db > 4.2);
    assert!(
        (recovered_rms_db - orig_rms_db).abs() < 0.25,
        "0% dial recovery RMS ({recovered_rms_db:.2} dB) must match original un-lifted source ({orig_rms_db:.2} dB)"
    );

    // 3. Prove sparse fault patches restore the localized 18-sample dropout for forensic source audit
    let (forensic_raw_l, _forensic_raw_r) = reconstruct_pre_heal_source_from_patches(
        &rec_base_l,
        &rec_base_r,
        &bundle.sparse_fault_patches,
    );
    let hole_rms = (forensic_raw_l[6_002..6_016]
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum::<f64>()
        / 14.0)
        .sqrt();
    assert!(
        hole_rms < 0.015,
        "forensic dropout patch must restore near-zero hole, got {hole_rms}"
    );

    // 4. Prove idempotent re-import guard prevents double-lifting & double-healing
    let same_guard = plan_idempotent_reimport(&bundle, &body_lifted_l, &body_lifted_r, 0.85);
    assert!(same_guard.incremental_upward_body_lift.abs() < 1.0e-6);
    assert_eq!(same_guard.dial_back_carrier_ratio, None);
    assert!(same_guard.skip_redundant_hiss_peel);
    assert!(same_guard.skip_redundant_fault_heal);

    let lower_guard = plan_idempotent_reimport(&bundle, &body_lifted_l, &body_lifted_r, 0.425);
    assert!(lower_guard.incremental_upward_body_lift.abs() < 1.0e-6);
    assert!((lower_guard.dial_back_carrier_ratio.expect("dial back") - 0.50).abs() < 0.01);
}

#[test]
fn multi_signal_bundle_and_dial_sanitize_nan_inf_and_subnormal_samples() {
    let mut raw_l = vec![0.12_f32; 1_024];
    let mut raw_r = vec![-0.12_f32; 1_024];
    raw_l[0] = f32::INFINITY;
    raw_r[1] = f32::NAN;
    raw_l[2] = 1.0e-22;
    raw_r[3] = f32::NEG_INFINITY;

    let bundle = build_multi_signal_codec_bundle(
        48_000,
        CodecImportIntentTag::PolyphonicFullTrack,
        0,
        None,
        None,
        0.5,
        f32::NAN,
        f32::INFINITY,
        f32::NAN,
        0,
        0,
        0,
        &raw_l,
        &raw_r,
        &raw_l,
        &raw_r,
        &raw_l,
        &raw_r,
    );
    assert!(bundle.ledger.source_true_peak_dbfs.is_finite());
    assert!(bundle.ledger.carrier_true_peak_dbfs.is_finite());
    assert!(bundle.ledger.net_body_lift_lu().is_finite());
    let wire = bundle.to_vcs1_bytes();
    let parsed = MultiSignalCodecBundle::from_vcs1_bytes(&wire).unwrap();
    assert_eq!(parsed.ledger, bundle.ledger);

    let (dl, dr) =
        dial_carrier_between_source_and_lifted_body(48_000, &raw_l, &raw_r, &bundle, 1.0);
    assert!(dl
        .iter()
        .chain(dr.iter())
        .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)));

    let (rl, rr) = reconstruct_pre_heal_source_from_patches(&raw_l, &raw_r, &[]);
    assert!(rl
        .iter()
        .chain(rr.iter())
        .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)));
}

#[test]
fn vcs1msb1_rejects_extreme_centi_db_gain_bomb_and_unparsed_trailing_bytes() {
    let raw_l = vec![0.25_f32; 1_024];
    let raw_r = vec![-0.25_f32; 1_024];
    let mut bundle = build_multi_signal_codec_bundle(
        48_000,
        CodecImportIntentTag::CatalogSampleZone,
        SIG_UPWARD_BODY_LIFT_APPLIED,
        None,
        None,
        0.5,
        -18.0,
        -14.0,
        -3.0,
        0,
        0,
        0,
        &raw_l,
        &raw_r,
        &raw_l,
        &raw_r,
        &raw_l,
        &raw_r,
    );

    // Concrete breaking input 1 (>= 12 chars): VCS1MSB1 Tag 0x04 with [i16::MIN; 4] (-327.68 dB) row
    bundle.body_impact_envelope = Some(SourceBodyImpactEnvelope {
        hop_frames: 512,
        hop_band_gain_centi_db: vec![[i16::MIN; TRANSDUCER_BAND_COUNT]; 2],
    });
    let poisoned_wire = bundle.to_vcs1_bytes();
    assert_eq!(
        MultiSignalCodecBundle::from_vcs1_bytes(&poisoned_wire),
        Err(CodecError::InvalidContainer),
        "VCS1MSB1 decoder must reject Tag 0x04 centi-dB rows outside [-2400, +2400]"
    );

    // Even when constructed directly in memory, dialing to 0.0 must clamp inverse band gain to <= +24 dB
    let (dialed_l, dialed_r) =
        dial_carrier_between_source_and_lifted_body(48_000, &raw_l, &raw_r, &bundle, 0.0);
    let peak = dialed_l
        .iter()
        .chain(dialed_r.iter())
        .fold(0.0_f32, |acc, &v| acc.max(v.abs()));
    assert!(
        peak.is_finite() && peak <= 16.0,
        "Dialing in-memory extreme SourceBodyImpactEnvelope must stay bounded within +24 dB, got peak={peak}"
    );

    // Concrete breaking input 2 (>= 12 chars): VCS1MSB1 packet with smuggled trailing gap bytes before CRC-32
    bundle.body_impact_envelope = Some(SourceBodyImpactEnvelope {
        hop_frames: 512,
        hop_band_gain_centi_db: vec![[300; TRANSDUCER_BAND_COUNT]; 2],
    });
    let clean_wire = bundle.to_vcs1_bytes();
    let body_end = clean_wire.len() - 4;
    let mut smuggled = Vec::with_capacity(clean_wire.len() + 16);
    smuggled.extend_from_slice(&clean_wire[..body_end]);
    smuggled.extend_from_slice(b"SMUGGLED_PAYLOAD");
    let new_crc = crc32_ieee(&smuggled);
    smuggled.extend_from_slice(&new_crc.to_le_bytes());
    assert_eq!(
        MultiSignalCodecBundle::from_vcs1_bytes(&smuggled),
        Err(CodecError::InvalidContainer),
        "VCS1MSB1 decoder must reject unparsed trailing bytes between final TLV chunk and CRC-32"
    );
}
