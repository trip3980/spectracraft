// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Carrier dialing, forensic patch reconstruction, re-import planning, and universal pocket decoding peeled from `multi_signal_codec.rs`.

use super::*;

/// Continuously re-grades a Dual-Codec carrier waveform between `target_body_dial = 1.0` (`100%`
/// delivered Upward Body Lift as stored in the carrier) and `target_body_dial = 0.0` (`0%` original
/// pre-lift source dynamics recovered via Tag `0x04` 4-band centi-dB inverse envelope).
pub fn dial_carrier_between_source_and_lifted_body(
    sample_rate: u32,
    carrier_l: &[f32],
    carrier_r: &[f32],
    bundle: &MultiSignalCodecBundle,
    target_body_dial: f32,
) -> (Vec<f32>, Vec<f32>) {
    let n = carrier_l.len().min(carrier_r.len());
    if n == 0 {
        return (Vec::new(), Vec::new());
    }
    let dial = if target_body_dial.is_finite() {
        f64::from(target_body_dial).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let Some(ref env) = bundle.body_impact_envelope else {
        return (
            carrier_l[..n].iter().map(|&v| sanitize_f32(v)).collect(),
            carrier_r[..n].iter().map(|&v| sanitize_f32(v)).collect(),
        );
    };
    if (dial - 1.0).abs() < 1.0e-4 || env.hop_band_gain_centi_db.is_empty() {
        return (
            carrier_l[..n].iter().map(|&v| sanitize_f32(v)).collect(),
            carrier_r[..n].iter().map(|&v| sanitize_f32(v)).collect(),
        );
    }

    let (carr_bl, carr_br, pad, _) =
        decompose_4bands_f64(sample_rate, &carrier_l[..n], &carrier_r[..n]);
    let hop = usize::from(env.hop_frames.max(1));
    let hop_len = env.hop_band_gain_centi_db.len();
    let undo_frac = 1.0 - dial;

    let mut out_l = vec![0.0_f32; n];
    let mut out_r = vec![0.0_f32; n];

    for i in 0..n {
        let pos_f = (i as f64) / (hop as f64);
        let h0 = (pos_f.floor() as usize).min(hop_len - 1);
        let h1 = (h0 + 1).min(hop_len - 1);
        let frac = (pos_f - (h0 as f64)).clamp(0.0, 1.0);

        let mut acc_l = 0.0_f64;
        let mut acc_r = 0.0_f64;
        for b in 0..TRANSDUCER_BAND_COUNT {
            let g0_db = (f64::from(env.hop_band_gain_centi_db[h0][b]) * 0.01).clamp(-24.0, 24.0);
            let g1_db = (f64::from(env.hop_band_gain_centi_db[h1][b]) * 0.01).clamp(-24.0, 24.0);
            let interp_db = (1.0 - frac) * g0_db + frac * g1_db;
            let inv_lin = 10.0_f64.powf((-undo_frac * interp_db) / 20.0);
            acc_l += carr_bl[b][pad + i] * inv_lin;
            acc_r += carr_br[b][pad + i] * inv_lin;
        }
        out_l[i] = sanitize_f32(acc_l.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32);
        out_r[i] = sanitize_f32(acc_r.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32);
    }
    (out_l, out_r)
}

/// Applies stored Tag `0x05` sparse `Q15` fault-repair patches onto a `0%`-dialed baseline waveform
/// to reconstruct localized pre-heal dropout holes or clipped plateaus during forensic auditing.
pub fn reconstruct_pre_heal_source_from_patches(
    baseline_l: &[f32],
    baseline_r: &[f32],
    patches: &[SparseFaultDeltaPatch],
) -> (Vec<f32>, Vec<f32>) {
    let n = baseline_l.len().min(baseline_r.len());
    let mut out_l: Vec<f32> = baseline_l[..n].iter().map(|&v| sanitize_f32(v)).collect();
    let mut out_r: Vec<f32> = baseline_r[..n].iter().map(|&v| sanitize_f32(v)).collect();
    for patch in patches {
        let start = patch.start_frame as usize;
        let span = patch.delta_left_q15.len().min(patch.delta_right_q15.len());
        for k in 0..span {
            let idx = start.saturating_add(k);
            if idx < n {
                out_l[idx] = sanitize_f32(
                    (out_l[idx] + (f32::from(patch.delta_left_q15[k]) / 32_767.0)).clamp(-1.0, 1.0),
                );
                out_r[idx] = sanitize_f32(
                    (out_r[idx] + (f32::from(patch.delta_right_q15[k]) / 32_767.0))
                        .clamp(-1.0, 1.0),
                );
            }
        }
    }
    (out_l, out_r)
}

/// Extracts all five playable phase-locked signals (`SubBassBody`, `LowMidBody`, `VocalPresenceBody`,
/// `TrebleAirBody`, `BroadbandAttackTransient`) on demand from the carrier audio stream.
pub fn extract_5_playable_signals_from_carrier(
    sample_rate: u32,
    carrier_l: &[f32],
    carrier_r: &[f32],
) -> SamplerSplitLayerSet {
    split_stereo_zone_into_4band_and_transient_layers(sample_rate, carrier_l, carrier_r)
}

/// Computes an idempotent re-import guard plan from `bundle` so re-importing a Dual-Codec file
/// never double-compresses already-lifted body, double-peels room hiss, or re-heals clean audio.
pub fn plan_idempotent_reimport(
    bundle: &MultiSignalCodecBundle,
    current_carrier_l: &[f32],
    current_carrier_r: &[f32],
    requested_upward_body_lift: f32,
) -> ReimportSignalGuardPlan {
    let req = sanitize_f32(requested_upward_body_lift).clamp(0.0, 1.0);
    let current_crc = fingerprint_stereo_pcm24_crc32(current_carrier_l, current_carrier_r);
    let carrier_intact = current_crc == bundle.ledger.carrier_pcm_crc32;
    let prev_lift =
        if carrier_intact && (bundle.ledger.signal_mask & SIG_UPWARD_BODY_LIFT_APPLIED) != 0 {
            bundle.ledger.upward_body_lift_amount.clamp(0.0, 1.0)
        } else {
            0.0
        };

    let (incremental_upward_body_lift, dial_back_carrier_ratio) = if req >= prev_lift {
        (req - prev_lift, None)
    } else if prev_lift > 1.0e-4 {
        (0.0, Some((req / prev_lift).clamp(0.0, 1.0)))
    } else {
        (0.0, None)
    };

    ReimportSignalGuardPlan {
        incremental_upward_body_lift,
        dial_back_carrier_ratio,
        skip_redundant_hiss_peel: carrier_intact
            && (bundle.ledger.signal_mask & SIG_PASSIVE_ROOM_HISS_PEELED) != 0,
        skip_redundant_fault_heal: carrier_intact && bundle.ledger.has_fault_repairs(),
    }
}

/// Universal Dual-Codec pocket decoder recognizing `VCS1MSB1` Multi-Signal Bundles, `VCS14BL1`
/// 5-layer sampler receipts, `VCS1TB4R` full-song transducer receipts, and `VCS1` vector scenes.
pub fn decode_any_vcs1_pocket_bytes(pocket: &[u8]) -> Result<DecodedVcs1Pocket, CodecError> {
    if pocket.len() < 4 {
        return Err(CodecError::TruncatedInput);
    }
    if pocket.len() >= 8 && pocket[0..8] == VCS1_MULTI_SIGNAL_MAGIC {
        let bundle = MultiSignalCodecBundle::from_vcs1_bytes(pocket)?;
        return Ok(DecodedVcs1Pocket::MultiSignalBundle(Box::new(bundle)));
    }
    if pocket.len() >= 8 && pocket[0..8] == VCS1_4BAND_LAYER_MAGIC {
        let receipt = SamplerSplitLayerReceipt::from_vcs1_layer_pocket_bytes(pocket)?;
        return Ok(DecodedVcs1Pocket::SamplerFiveLayerReceipt(receipt));
    }
    if pocket.len() >= 8 && pocket[0..8] == TRANSDUCER_RECEIPT_MAGIC {
        let receipt = TransducerBandArchivalReceipt::from_vcs1_bytes(pocket)?;
        return Ok(DecodedVcs1Pocket::FullSongTransducerReceipt(Box::new(
            receipt,
        )));
    }
    if pocket[0..4] == VCS1_MAGIC {
        let scene = VectorCodecSceneV1::from_vcs1_bytes(pocket)?;
        return Ok(DecodedVcs1Pocket::VectorSceneV1(Box::new(scene)));
    }
    Err(CodecError::InvalidMagic)
}

/// Probes any of the five `Law 38` Dual-Codec containers (`.wav`, `BW64`, `.flac`, `.aiff`, `.m4a`)
/// or raw `.vcs1` bytes and decodes the embedded pocket into `DecodedVcs1Pocket`.
pub fn probe_and_decode_any_dual_codec_container(
    container_bytes: &[u8],
) -> Result<Option<(DualCodecContainerKind, DecodedVcs1Pocket)>, CodecError> {
    let Some((kind, pocket)) = probe_any_dual_codec_container(container_bytes) else {
        return Ok(None);
    };
    let decoded = decode_any_vcs1_pocket_bytes(&pocket)?;
    Ok(Some((kind, decoded)))
}
