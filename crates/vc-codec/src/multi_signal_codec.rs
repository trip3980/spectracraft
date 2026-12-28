// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Multi-Signal & Source-Impact Dual-Codec Wire Protocol (`VCS1MSB1`, `Laws 38, 40, 42, 45–49`).
//!
//! Multiplexes every signal addressed during VectraCraft import, healing, upward body lifting,
//! Rosetta Stone catalog matching, and 5-layer sampler decomposition into a single IEEE `CRC-32`-
//! verified `VCS1MSB1` TLV pocket compatible with all five `Law 38` Dual-Codec containers
//! (`RIFF .wav`, `ITU-R BS.2088 BW64`, `RFC 9639 .flac`, `Apple .aiff`, and `ISO-BMFF .m4a`):
//! - **Tag `0x01` (`SourceSignalImpactLedgerV1`)**: Bitmask of every signal addressed in the file,
//!   import intent, `CRC-32` provenance of both untouched source PCM and delivered carrier PCM,
//!   exact `LUFS` / true-peak / noise-floor / fault-heal decibel impact on the source, and fault counts.
//! - **Tag `0x02` (`Rosetta88Signature`)**: Optional `88-byte` physical Rosetta Stone signature
//!   (`68-byte` `SonicSignatureV1` + `20-byte` 4-band and transient energy shares).
//! - **Tag `0x03` (`FiveSignalHopMap`)**: `52-byte` `VCS14BL1` 5-layer sampler receipt plus
//!   `512`-sample hop-synchronous `Q8` broadband transient weights (`~86 bytes/s` at `44.1 kHz`).
//! - **Tag `0x04` (`SourceBodyImpactEnvelope`)**: `512`-sample hop-synchronous 4-band centi-dB
//!   gain deltas enabling post-export dialing between `100%` delivered Upward Body Lift and `0%`
//!   original pre-lift source dynamics without storing a duplicate master WAV.
//! - **Tag `0x05` (`SparseFaultDeltaPatches`)**: Bounded sparse `Q15` pre-heal minus post-heal
//!   waveform patches over repaired dropout holes and declipped plateaus for forensic source audit.
//! - **Tag `0x06` (`EmbeddedLegacyPocket`)**: Optional nested `VectorCodecSceneV1` or
//!   `TransducerBandArchivalReceipt` payload for full backward compatibility.

use crate::containers::{crc32_ieee, probe_any_dual_codec_container, DualCodecContainerKind};
use crate::full_song_band_splicer::{
    TransducerBandArchivalReceipt, TransducerCrossoverBank, SPLICER_BINS, SPLICER_HOP_N,
    SPLICER_WIN_N, TRANSDUCER_BAND_COUNT, TRANSDUCER_RECEIPT_MAGIC,
};
use crate::sampler_4band_layers::{
    split_stereo_zone_into_4band_and_transient_layers, SamplerSplitLayerReceipt,
    SamplerSplitLayerSet, VCS1_4BAND_LAYER_MAGIC, VCS1_4BAND_LAYER_WIRE_LEN,
};
use crate::stream_decoder::{CodecError, VectorCodecSceneV1, VCS1_MAGIC};
use crate::wave_image_frame::{build_malvar_sine_window_1024, fft_radix2_f64_inplace};

/// 8-byte magic header for Multi-Signal Bundle v1 (`VCS1MSB1`). Begins with `"VCS1"` so all five
/// `Law 38` container probers and raw `VCS1` stream detectors recognize the pocket unchanged.
pub const VCS1_MULTI_SIGNAL_MAGIC: [u8; 8] = *b"VCS1MSB1";
/// Wire protocol version for `VCS1MSB1`.
pub const VCS1_MULTI_SIGNAL_VERSION: u16 = 1;

const TAG_SIGNAL_IMPACT_LEDGER: u8 = 0x01;
const TAG_ROSETTA_88_SIGNATURE: u8 = 0x02;
const TAG_FIVE_SIGNAL_HOP_MAP: u8 = 0x03;
const TAG_SOURCE_BODY_IMPACT_ENV: u8 = 0x04;
const TAG_SPARSE_FAULT_DELTAS: u8 = 0x05;
const TAG_EMBEDDED_LEGACY_POCKET: u8 = 0x06;

const LEDGER_V1_WIRE_BYTES: usize = 72;
const MAX_SPARSE_FAULT_PATCHES: usize = 256;
const MAX_PATCH_SPAN_FRAMES: usize = 128;
const MAX_BODY_GAIN_CENTI_DB: i16 = 2_400;

/// Bitflag bit `0`: untouched archival source provenance recorded (`source_pcm_crc32`, `source_lufs`).
pub const SIG_ARCHIVAL_SOURCE_BASELINE: u16 = 1 << 0;
/// Bitflag bit `1`: zero-phase 4-band speaker-driver decomposition addressed (`18-90`, `90-320`, `320-3200`, `3200+ Hz`).
pub const SIG_FOUR_SPEAKER_DRIVER_BANDS: u16 = 1 << 1;
/// Bitflag bit `2`: cycle-safe broadband attack transient signal (`fast_rms / slow_rms`) addressed.
pub const SIG_BROADBAND_ATTACK_TRANSIENT: u16 = 1 << 2;
/// Bitflag bit `3`: passive room-floor hiss and `< 18 Hz` subsonic excursion peeled from carrier.
pub const SIG_PASSIVE_ROOM_HISS_PEELED: u16 = 1 << 3;
/// Bitflag bit `4`: Noise-Floor Decoupled Upward Compression ("Upward Body Lift") applied to carrier.
pub const SIG_UPWARD_BODY_LIFT_APPLIED: u16 = 1 << 4;
/// Bitflag bit `5`: digital buffer micro-dropout holes bridged via `C1` Cubic Hermite interpolation.
pub const SIG_DROPOUT_HOLES_BRIDGED: u16 = 1 << 5;
/// Bitflag bit `6`: flat-topped rail-clipped crests restored via sign-consistent `C1` Cubic Hermite arch.
pub const SIG_CLIPPED_CRESTS_RESTORED: u16 = 1 << 6;
/// Bitflag bit `7`: Band-0 (`18-90 Hz`) microphone-stand / vocal plosives bounded by Rosetta sub-bass prior.
pub const SIG_SUB_PLOSIVE_CONTAINED: u16 = 1 << 7;
/// Bitflag bit `8`: physical `88-byte` Rosetta Stone catalog audio signature bound in Tag `0x02`.
pub const SIG_ROSETTA_204_SIGNATURE_BOUND: u16 = 1 << 8;

/// Codec wire representation of the upfront engineer import intent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecImportIntentTag {
    CatalogSampleZone = 0,
    SoloMicrophoneTake = 1,
    PolyphonicFullTrack = 2,
}

impl CodecImportIntentTag {
    #[inline]
    pub const fn from_u8(code: u8) -> Result<Self, CodecError> {
        match code {
            0 => Ok(Self::CatalogSampleZone),
            1 => Ok(Self::SoloMicrophoneTake),
            2 => Ok(Self::PolyphonicFullTrack),
            _ => Err(CodecError::InvalidContainer),
        }
    }
}

/// Tag `0x01` (`72` bytes): Complete ledger of addressed signals and quantitative impact on the source.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceSignalImpactLedgerV1 {
    pub intent: CodecImportIntentTag,
    pub signal_mask: u16,
    /// `0..204` canonical `CATALOG_204` index, or `0xFFFF` when unbound.
    pub rosetta_catalog_index: u16,
    pub sample_rate: u32,
    pub total_frames: u64,
    pub hop_frames: u16,
    pub source_pcm_crc32: u32,
    pub carrier_pcm_crc32: u32,
    pub upward_body_lift_amount: f32,
    pub source_lufs: f32,
    pub carrier_lufs: f32,
    pub source_true_peak_dbfs: f32,
    pub carrier_true_peak_dbfs: f32,
    pub hiss_floor_delta_db: f32,
    pub heal_waveform_delta_db: f32,
    pub repaired_dropout_spans: u16,
    pub declipped_plateaus: u16,
    pub plosive_frames_contained: u32,
}

impl SourceSignalImpactLedgerV1 {
    /// Net integrated loudness shift (`LU`) imparted on the delivered carrier relative to the source.
    #[inline]
    pub fn net_body_lift_lu(&self) -> f32 {
        let diff = self.carrier_lufs - self.source_lufs;
        if diff.is_finite() {
            diff
        } else {
            0.0
        }
    }

    /// Returns `true` when any forensic or Rosetta fault-repair stage modified the source waveform.
    #[inline]
    pub const fn has_fault_repairs(&self) -> bool {
        (self.signal_mask
            & (SIG_DROPOUT_HOLES_BRIDGED | SIG_CLIPPED_CRESTS_RESTORED | SIG_SUB_PLOSIVE_CONTAINED))
            != 0
    }

    fn to_72_bytes(self) -> [u8; LEDGER_V1_WIRE_BYTES] {
        let mut b = [0_u8; LEDGER_V1_WIRE_BYTES];
        b[0] = self.intent as u8;
        b[1] = 0; // reserved alignment byte
        b[2..4].copy_from_slice(&self.signal_mask.to_le_bytes());
        b[4..6].copy_from_slice(&self.rosetta_catalog_index.to_le_bytes());
        b[6..8].copy_from_slice(&self.hop_frames.to_le_bytes());
        b[8..12].copy_from_slice(&self.sample_rate.to_le_bytes());
        b[12..20].copy_from_slice(&self.total_frames.to_le_bytes());
        b[20..24].copy_from_slice(&self.source_pcm_crc32.to_le_bytes());
        b[24..28].copy_from_slice(&self.carrier_pcm_crc32.to_le_bytes());
        b[28..32].copy_from_slice(&sanitize_f32(self.upward_body_lift_amount).to_le_bytes());
        b[32..36].copy_from_slice(&sanitize_f32(self.source_lufs).to_le_bytes());
        b[36..40].copy_from_slice(&sanitize_f32(self.carrier_lufs).to_le_bytes());
        b[40..44].copy_from_slice(&sanitize_f32(self.source_true_peak_dbfs).to_le_bytes());
        b[44..48].copy_from_slice(&sanitize_f32(self.carrier_true_peak_dbfs).to_le_bytes());
        b[48..52].copy_from_slice(&sanitize_f32(self.hiss_floor_delta_db).to_le_bytes());
        b[52..56].copy_from_slice(&sanitize_f32(self.heal_waveform_delta_db).to_le_bytes());
        b[56..58].copy_from_slice(&self.repaired_dropout_spans.to_le_bytes());
        b[58..60].copy_from_slice(&self.declipped_plateaus.to_le_bytes());
        b[60..64].copy_from_slice(&self.plosive_frames_contained.to_le_bytes());
        // b[64..72] reserved zero bytes for future minor extensions
        b
    }

    fn from_72_bytes(b: &[u8]) -> Result<Self, CodecError> {
        if b.len() < LEDGER_V1_WIRE_BYTES {
            return Err(CodecError::TruncatedInput);
        }
        let intent = CodecImportIntentTag::from_u8(b[0])?;
        let signal_mask = u16::from_le_bytes([b[2], b[3]]);
        let rosetta_catalog_index = u16::from_le_bytes([b[4], b[5]]);
        let hop_frames = u16::from_le_bytes([b[6], b[7]]);
        let sample_rate = u32::from_le_bytes([b[8], b[9], b[10], b[11]]);
        if !(8_000..=384_000).contains(&sample_rate) || hop_frames == 0 {
            return Err(CodecError::InvalidContainer);
        }
        let total_frames =
            u64::from_le_bytes([b[12], b[13], b[14], b[15], b[16], b[17], b[18], b[19]]);
        let source_pcm_crc32 = u32::from_le_bytes([b[20], b[21], b[22], b[23]]);
        let carrier_pcm_crc32 = u32::from_le_bytes([b[24], b[25], b[26], b[27]]);

        let read_checked_f32 = |off: usize| -> Result<f32, CodecError> {
            let v = f32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]]);
            if v.is_finite() {
                Ok(v)
            } else {
                Err(CodecError::InvalidContainer)
            }
        };

        let upward_body_lift_amount = read_checked_f32(28)?;
        if !(0.0..=1.001).contains(&upward_body_lift_amount) {
            return Err(CodecError::InvalidContainer);
        }

        Ok(Self {
            intent,
            signal_mask,
            rosetta_catalog_index,
            sample_rate,
            total_frames,
            hop_frames,
            source_pcm_crc32,
            carrier_pcm_crc32,
            upward_body_lift_amount,
            source_lufs: read_checked_f32(32)?,
            carrier_lufs: read_checked_f32(36)?,
            source_true_peak_dbfs: read_checked_f32(40)?,
            carrier_true_peak_dbfs: read_checked_f32(44)?,
            hiss_floor_delta_db: read_checked_f32(48)?,
            heal_waveform_delta_db: read_checked_f32(52)?,
            repaired_dropout_spans: u16::from_le_bytes([b[56], b[57]]),
            declipped_plateaus: u16::from_le_bytes([b[58], b[59]]),
            plosive_frames_contained: u32::from_le_bytes([b[60], b[61], b[62], b[63]]),
        })
    }
}

/// Tag `0x04`: Hop-synchronous (`512`-frame hop) 4-band centi-dB (`0.01 dB`) gain impact trajectory
/// measuring how Upward Body Lift and passive floor peeling modified each speaker band relative to
/// the healed un-lifted baseline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceBodyImpactEnvelope {
    pub hop_frames: u16,
    /// `[band_0_centi_db, band_1_centi_db, band_2_centi_db, band_3_centi_db]` per hop.
    pub hop_band_gain_centi_db: Vec<[i16; TRANSDUCER_BAND_COUNT]>,
}

/// Tag `0x05`: Sparse `Q15` (`[-1.0, +1.0)`) residual patch storing `(raw_damaged - healed_baseline)`
/// over localized repaired dropout spans and declipped plateaus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SparseFaultDeltaPatch {
    pub start_frame: u32,
    pub delta_left_q15: Vec<i16>,
    pub delta_right_q15: Vec<i16>,
}

/// Complete multiplexed `VCS1MSB1` Dual-Codec Multi-Signal & Source-Impact Bundle.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiSignalCodecBundle {
    pub ledger: SourceSignalImpactLedgerV1,
    pub rosetta_signature_88: Option<[u8; 88]>,
    pub five_layer_receipt: Option<SamplerSplitLayerReceipt>,
    pub transient_hop_weights_q8: Vec<u8>,
    pub body_impact_envelope: Option<SourceBodyImpactEnvelope>,
    pub sparse_fault_patches: Vec<SparseFaultDeltaPatch>,
    pub embedded_legacy_pocket: Option<Vec<u8>>,
}

/// Unified result of decoding any `Law 38` Dual-Codec `"vcs1"` pocket across `.wav`, `BW64`,
/// `.flac`, `.aiff`, `.m4a`, or raw `.vcs1` streams.
#[derive(Debug, Clone, PartialEq)]
pub enum DecodedVcs1Pocket {
    MultiSignalBundle(Box<MultiSignalCodecBundle>),
    SamplerFiveLayerReceipt(SamplerSplitLayerReceipt),
    FullSongTransducerReceipt(Box<TransducerBandArchivalReceipt>),
    VectorSceneV1(Box<VectorCodecSceneV1>),
}

/// Idempotent re-import guard decision computed when an engineer brings an existing Dual-Codec file
/// back into VectraCraft or a sampler workbench.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReimportSignalGuardPlan {
    /// Net additional upward body lift (`0.0..=1.0`) safe to apply directly without double-compression.
    pub incremental_upward_body_lift: f32,
    /// Target `0.0..=1.0` dial argument for `dial_carrier_between_source_and_lifted_body` when
    /// the engineer requests *less* body lift than the carrier currently holds.
    pub dial_back_carrier_ratio: Option<f32>,
    /// `true` when passive room-floor hiss was already peeled and must not be peeled a second time.
    pub skip_redundant_hiss_peel: bool,
    /// `true` when dropouts/clips/plosives were already repaired and `carrier_pcm_crc32` still matches.
    pub skip_redundant_fault_heal: bool,
}

#[inline]
fn sanitize_f32(v: f32) -> f32 {
    if !v.is_finite() || v.abs() < 1.0e-15 {
        0.0
    } else {
        v
    }
}

#[inline]
fn flush_f64(v: f64) -> f64 {
    if !v.is_finite() || v.abs() < 1.0e-15 {
        0.0
    } else {
        v
    }
}

/// Computes a deterministic quantized-24-bit IEEE `CRC-32` fingerprint over stereo `f32` frames so
/// the codec verifies whether carrier audio matches the provenance recorded in `SourceSignalImpactLedgerV1`.
pub fn fingerprint_stereo_pcm24_crc32(left: &[f32], right: &[f32]) -> u32 {
    let n = left.len().min(right.len());
    let mut crc = 0xFFFF_FFFF_u32;
    for (&sl, &sr_val) in left.iter().zip(right.iter()).take(n) {
        for s in [sl, sr_val] {
            let clean = if s.is_finite() {
                s.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let q24 = (f64::from(clean) * 8_388_607.0).round() as i32;
            let le = q24.to_le_bytes();
            for &byte in &le[0..3] {
                crc ^= u32::from(byte);
                for _ in 0..8 {
                    let mask = (crc & 1).wrapping_neg();
                    crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
                }
            }
        }
    }
    !crc
}

impl MultiSignalCodecBundle {
    /// Serializes the complete multi-signal bundle into a `VCS1MSB1` binary payload with trailing
    /// IEEE `CRC-32`, ready to pass directly into `embed_vcs1_in_riff_wav`, `write_dual_codec_bw64`,
    /// `embed_vcs1_in_flac_sharded`, `write_dual_codec_aiff`, or `inject_m4a_uuid_vcs1_pocket`.
    pub fn to_vcs1_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(256);
        out.extend_from_slice(&VCS1_MULTI_SIGNAL_MAGIC);
        out.extend_from_slice(&VCS1_MULTI_SIGNAL_VERSION.to_le_bytes());

        let mut chunk_count = 1_u16; // Tag 0x01 always present
        if self.rosetta_signature_88.is_some() {
            chunk_count += 1;
        }
        if self.five_layer_receipt.is_some() {
            chunk_count += 1;
        }
        if self.body_impact_envelope.is_some() {
            chunk_count += 1;
        }
        if !self.sparse_fault_patches.is_empty() {
            chunk_count += 1;
        }
        if self.embedded_legacy_pocket.is_some() {
            chunk_count += 1;
        }
        out.extend_from_slice(&chunk_count.to_le_bytes());

        let push_tlv = |buf: &mut Vec<u8>, tag: u8, payload: &[u8]| {
            if let Ok(len32) = u32::try_from(payload.len()) {
                buf.push(tag);
                buf.extend_from_slice(&len32.to_le_bytes());
                buf.extend_from_slice(payload);
            }
        };

        // Tag 0x01: SourceSignalImpactLedgerV1 (72 B)
        let ledger_bytes = self.ledger.to_72_bytes();
        push_tlv(&mut out, TAG_SIGNAL_IMPACT_LEDGER, &ledger_bytes);

        // Tag 0x02: Rosetta88Signature (88 B)
        if let Some(ref sig88) = self.rosetta_signature_88 {
            push_tlv(&mut out, TAG_ROSETTA_88_SIGNATURE, sig88);
        }

        // Tag 0x03: FiveSignalHopMap (52 B VCS14BL1 + u32 hop_count + Q8 weights)
        if let Some(ref receipt5) = self.five_layer_receipt {
            let mut p3 = Vec::with_capacity(
                VCS1_4BAND_LAYER_WIRE_LEN + 4 + self.transient_hop_weights_q8.len(),
            );
            p3.extend_from_slice(&receipt5.to_vcs1_layer_pocket_bytes());
            let hc = u32::try_from(self.transient_hop_weights_q8.len()).unwrap_or(u32::MAX);
            p3.extend_from_slice(&hc.to_le_bytes());
            p3.extend_from_slice(&self.transient_hop_weights_q8[..hc as usize]);
            push_tlv(&mut out, TAG_FIVE_SIGNAL_HOP_MAP, &p3);
        }

        // Tag 0x04: SourceBodyImpactEnvelope (u16 hop_frames + u32 hop_count + 4 x i16 per hop)
        if let Some(ref env) = self.body_impact_envelope {
            let hc = env.hop_band_gain_centi_db.len();
            if let Ok(hc32) = u32::try_from(hc) {
                let mut p4 = Vec::with_capacity(6 + hc * 8);
                p4.extend_from_slice(&env.hop_frames.to_le_bytes());
                p4.extend_from_slice(&hc32.to_le_bytes());
                for row in &env.hop_band_gain_centi_db {
                    for &cdb in row {
                        p4.extend_from_slice(&cdb.to_le_bytes());
                    }
                }
                push_tlv(&mut out, TAG_SOURCE_BODY_IMPACT_ENV, &p4);
            }
        }

        // Tag 0x05: SparseFaultDeltaPatches
        if !self.sparse_fault_patches.is_empty() {
            let capped = self
                .sparse_fault_patches
                .len()
                .min(MAX_SPARSE_FAULT_PATCHES);
            let mut p5 = Vec::new();
            p5.extend_from_slice(&(capped as u16).to_le_bytes());
            for patch in self.sparse_fault_patches.iter().take(capped) {
                let span = patch
                    .delta_left_q15
                    .len()
                    .min(patch.delta_right_q15.len())
                    .min(MAX_PATCH_SPAN_FRAMES);
                p5.extend_from_slice(&patch.start_frame.to_le_bytes());
                p5.extend_from_slice(&(span as u16).to_le_bytes());
                for idx in 0..span {
                    p5.extend_from_slice(&patch.delta_left_q15[idx].to_le_bytes());
                    p5.extend_from_slice(&patch.delta_right_q15[idx].to_le_bytes());
                }
            }
            push_tlv(&mut out, TAG_SPARSE_FAULT_DELTAS, &p5);
        }

        // Tag 0x06: EmbeddedLegacyPocket
        if let Some(ref legacy) = self.embedded_legacy_pocket {
            push_tlv(&mut out, TAG_EMBEDDED_LEGACY_POCKET, legacy);
        }

        let crc = crc32_ieee(&out);
        out.extend_from_slice(&crc.to_le_bytes());
        out
    }

    /// Decodes and validates a `VCS1MSB1` binary payload including IEEE `CRC-32` integrity check.
    pub fn from_vcs1_bytes(bytes: &[u8]) -> Result<Self, CodecError> {
        // Minimum: 8 magic + 2 ver + 2 count + (1 tag + 4 len + 72 ledger) + 4 crc = 93 bytes
        if bytes.len() < 93 {
            return Err(CodecError::TruncatedInput);
        }
        if bytes[0..8] != VCS1_MULTI_SIGNAL_MAGIC {
            return Err(CodecError::InvalidMagic);
        }
        let ver = u16::from_le_bytes([bytes[8], bytes[9]]);
        if ver != VCS1_MULTI_SIGNAL_VERSION {
            return Err(CodecError::UnsupportedVersion(ver));
        }
        let body_end = bytes.len() - 4;
        let expected_crc = crc32_ieee(&bytes[..body_end]);
        let stored_crc = u32::from_le_bytes([
            bytes[body_end],
            bytes[body_end + 1],
            bytes[body_end + 2],
            bytes[body_end + 3],
        ]);
        if expected_crc != stored_crc {
            return Err(CodecError::ChecksumMismatch);
        }

        let chunk_count = usize::from(u16::from_le_bytes([bytes[10], bytes[11]]));
        let mut pos = 12_usize;
        let mut ledger_opt: Option<SourceSignalImpactLedgerV1> = None;
        let mut rosetta_signature_88: Option<[u8; 88]> = None;
        let mut five_layer_receipt: Option<SamplerSplitLayerReceipt> = None;
        let mut transient_hop_weights_q8: Vec<u8> = Vec::new();
        let mut body_impact_envelope: Option<SourceBodyImpactEnvelope> = None;
        let mut sparse_fault_patches: Vec<SparseFaultDeltaPatch> = Vec::new();
        let mut embedded_legacy_pocket: Option<Vec<u8>> = None;

        for _ in 0..chunk_count {
            if pos + 5 > body_end {
                return Err(CodecError::TruncatedInput);
            }
            let tag = bytes[pos];
            let len = u32::from_le_bytes([
                bytes[pos + 1],
                bytes[pos + 2],
                bytes[pos + 3],
                bytes[pos + 4],
            ]) as usize;
            pos += 5;
            let end = pos.checked_add(len).ok_or(CodecError::TruncatedInput)?;
            if end > body_end {
                return Err(CodecError::TruncatedInput);
            }
            let payload = &bytes[pos..end];
            pos = end;

            match tag {
                TAG_SIGNAL_IMPACT_LEDGER => {
                    ledger_opt = Some(SourceSignalImpactLedgerV1::from_72_bytes(payload)?);
                }
                TAG_ROSETTA_88_SIGNATURE => {
                    if payload.len() != 88 {
                        return Err(CodecError::InvalidContainer);
                    }
                    for idx in 0..22_usize {
                        let o = idx * 4;
                        let fv = f32::from_le_bytes([
                            payload[o],
                            payload[o + 1],
                            payload[o + 2],
                            payload[o + 3],
                        ]);
                        if !fv.is_finite() {
                            return Err(CodecError::InvalidContainer);
                        }
                    }
                    let mut arr = [0_u8; 88];
                    arr.copy_from_slice(payload);
                    rosetta_signature_88 = Some(arr);
                }
                TAG_FIVE_SIGNAL_HOP_MAP => {
                    if payload.len() < VCS1_4BAND_LAYER_WIRE_LEN + 4 {
                        return Err(CodecError::TruncatedInput);
                    }
                    let receipt = SamplerSplitLayerReceipt::from_vcs1_layer_pocket_bytes(
                        &payload[..VCS1_4BAND_LAYER_WIRE_LEN],
                    )?;
                    let hc = u32::from_le_bytes([
                        payload[VCS1_4BAND_LAYER_WIRE_LEN],
                        payload[VCS1_4BAND_LAYER_WIRE_LEN + 1],
                        payload[VCS1_4BAND_LAYER_WIRE_LEN + 2],
                        payload[VCS1_4BAND_LAYER_WIRE_LEN + 3],
                    ]) as usize;
                    let weights_start = VCS1_4BAND_LAYER_WIRE_LEN + 4;
                    if weights_start.checked_add(hc) != Some(payload.len()) {
                        return Err(CodecError::TruncatedInput);
                    }
                    five_layer_receipt = Some(receipt);
                    transient_hop_weights_q8 = payload[weights_start..].to_vec();
                }
                TAG_SOURCE_BODY_IMPACT_ENV => {
                    if payload.len() < 6 {
                        return Err(CodecError::TruncatedInput);
                    }
                    let hop_frames = u16::from_le_bytes([payload[0], payload[1]]);
                    let hc = u32::from_le_bytes([payload[2], payload[3], payload[4], payload[5]])
                        as usize;
                    let expected_len = 6_usize
                        .checked_add(hc.checked_mul(8).ok_or(CodecError::InvalidContainer)?)
                        .ok_or(CodecError::InvalidContainer)?;
                    if hop_frames == 0 || payload.len() != expected_len {
                        return Err(CodecError::InvalidContainer);
                    }
                    let mut rows = Vec::with_capacity(hc);
                    for h_idx in 0..hc {
                        let base = 6 + h_idx * 8;
                        let row = [
                            i16::from_le_bytes([payload[base], payload[base + 1]]),
                            i16::from_le_bytes([payload[base + 2], payload[base + 3]]),
                            i16::from_le_bytes([payload[base + 4], payload[base + 5]]),
                            i16::from_le_bytes([payload[base + 6], payload[base + 7]]),
                        ];
                        if row.iter().any(|&cdb| {
                            !(-MAX_BODY_GAIN_CENTI_DB..=MAX_BODY_GAIN_CENTI_DB).contains(&cdb)
                        }) {
                            return Err(CodecError::InvalidContainer);
                        }
                        rows.push(row);
                    }
                    body_impact_envelope = Some(SourceBodyImpactEnvelope {
                        hop_frames,
                        hop_band_gain_centi_db: rows,
                    });
                }
                TAG_SPARSE_FAULT_DELTAS => {
                    if payload.len() < 2 {
                        return Err(CodecError::TruncatedInput);
                    }
                    let count = usize::from(u16::from_le_bytes([payload[0], payload[1]]));
                    if count > MAX_SPARSE_FAULT_PATCHES {
                        return Err(CodecError::InvalidContainer);
                    }
                    let mut p_off = 2_usize;
                    let mut patches = Vec::with_capacity(count);
                    for _ in 0..count {
                        if p_off + 6 > payload.len() {
                            return Err(CodecError::TruncatedInput);
                        }
                        let start_frame = u32::from_le_bytes([
                            payload[p_off],
                            payload[p_off + 1],
                            payload[p_off + 2],
                            payload[p_off + 3],
                        ]);
                        let span = usize::from(u16::from_le_bytes([
                            payload[p_off + 4],
                            payload[p_off + 5],
                        ]));
                        p_off += 6;
                        if span > MAX_PATCH_SPAN_FRAMES {
                            return Err(CodecError::InvalidContainer);
                        }
                        let byte_span = span * 4;
                        if p_off
                            .checked_add(byte_span)
                            .is_none_or(|e| e > payload.len())
                        {
                            return Err(CodecError::TruncatedInput);
                        }
                        let mut dl = Vec::with_capacity(span);
                        let mut dr = Vec::with_capacity(span);
                        for k in 0..span {
                            let o = p_off + k * 4;
                            dl.push(i16::from_le_bytes([payload[o], payload[o + 1]]));
                            dr.push(i16::from_le_bytes([payload[o + 2], payload[o + 3]]));
                        }
                        p_off += byte_span;
                        patches.push(SparseFaultDeltaPatch {
                            start_frame,
                            delta_left_q15: dl,
                            delta_right_q15: dr,
                        });
                    }
                    if p_off != payload.len() {
                        return Err(CodecError::InvalidContainer);
                    }
                    sparse_fault_patches = patches;
                }
                TAG_EMBEDDED_LEGACY_POCKET => {
                    embedded_legacy_pocket = Some(payload.to_vec());
                }
                _ => {
                    // Forward-compatible skip for unknown future optional TLV tags
                }
            }
        }

        if pos != body_end {
            return Err(CodecError::InvalidContainer);
        }

        let ledger = ledger_opt.ok_or(CodecError::InvalidContainer)?;
        Ok(Self {
            ledger,
            rosetta_signature_88,
            five_layer_receipt,
            transient_hop_weights_q8,
            body_impact_envelope,
            sparse_fault_patches,
            embedded_legacy_pocket,
        })
    }
}

fn decompose_4bands_f64(
    sample_rate: u32,
    left: &[f32],
    right: &[f32],
) -> (
    [Vec<f64>; TRANSDUCER_BAND_COUNT],
    [Vec<f64>; TRANSDUCER_BAND_COUNT],
    usize,
    usize,
) {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let n = left.len().min(right.len());
    let bank = TransducerCrossoverBank::new(safe_sr);
    let win = build_malvar_sine_window_1024();
    let pad = SPLICER_HOP_N;
    let num_hops = (n + SPLICER_HOP_N).div_ceil(SPLICER_HOP_N) + 1;
    let padded_len = num_hops * SPLICER_HOP_N + SPLICER_WIN_N;

    let mut pad_l = vec![0.0_f64; padded_len];
    let mut pad_r = vec![0.0_f64; padded_len];
    for (i, (&sl, &sr_val)) in left.iter().zip(right.iter()).take(n).enumerate() {
        pad_l[pad + i] = flush_f64(f64::from(sl));
        pad_r[pad + i] = flush_f64(f64::from(sr_val));
    }

    let mut ola_l: [Vec<f64>; TRANSDUCER_BAND_COUNT] =
        std::array::from_fn(|_| vec![0.0_f64; padded_len]);
    let mut ola_r: [Vec<f64>; TRANSDUCER_BAND_COUNT] =
        std::array::from_fn(|_| vec![0.0_f64; padded_len]);

    let mut re_l = [0.0_f64; SPLICER_WIN_N];
    let mut im_l = [0.0_f64; SPLICER_WIN_N];
    let mut re_r = [0.0_f64; SPLICER_WIN_N];
    let mut im_r = [0.0_f64; SPLICER_WIN_N];
    let mut tr_l = [0.0_f64; SPLICER_WIN_N];
    let mut ti_l = [0.0_f64; SPLICER_WIN_N];
    let mut tr_r = [0.0_f64; SPLICER_WIN_N];
    let mut ti_r = [0.0_f64; SPLICER_WIN_N];

    let mut pos = 0_usize;
    while pos + SPLICER_WIN_N <= padded_len {
        for (i, &w_val) in win.iter().enumerate() {
            re_l[i] = pad_l[pos + i] * w_val;
            im_l[i] = 0.0;
            re_r[i] = pad_r[pos + i] * w_val;
            im_r[i] = 0.0;
        }
        fft_radix2_f64_inplace(&mut re_l, &mut im_l, false);
        fft_radix2_f64_inplace(&mut re_r, &mut im_r, false);

        for b in 0..TRANSDUCER_BAND_COUNT {
            for k in 0..SPLICER_BINS {
                let m = bank.masks[b][k];
                tr_l[k] = re_l[k] * m;
                ti_l[k] = im_l[k] * m;
                tr_r[k] = re_r[k] * m;
                ti_r[k] = im_r[k] * m;
                if k > 0 && k < SPLICER_WIN_N / 2 {
                    let mk = SPLICER_WIN_N - k;
                    tr_l[mk] = tr_l[k];
                    ti_l[mk] = -ti_l[k];
                    tr_r[mk] = tr_r[k];
                    ti_r[mk] = -ti_r[k];
                }
            }
            fft_radix2_f64_inplace(&mut tr_l, &mut ti_l, true);
            fft_radix2_f64_inplace(&mut tr_r, &mut ti_r, true);
            for (i, &w_val) in win.iter().enumerate() {
                ola_l[b][pos + i] += tr_l[i] * w_val;
                ola_r[b][pos + i] += tr_r[i] * w_val;
            }
        }
        pos += SPLICER_HOP_N;
    }

    (ola_l, ola_r, pad, n)
}

/// Measures the `512`-sample hop-synchronous 4-band centi-dB (`0.01 dB`) gain impact between the
/// healed pre-lift baseline (`healed_base_l/r`) and the delivered carrier (`carrier_l/r`), plus
/// `Q8` broadband transient weights and sparse `Q15` pre-heal fault residual patches against the
/// original raw source (`raw_source_l/r`).
#[allow(clippy::too_many_arguments)]
pub fn build_multi_signal_codec_bundle(
    sample_rate: u32,
    intent: CodecImportIntentTag,
    signal_mask: u16,
    rosetta_catalog_index: Option<u16>,
    rosetta_signature_88: Option<[u8; 88]>,
    upward_body_lift_amount: f32,
    source_lufs: f32,
    carrier_lufs: f32,
    hiss_floor_delta_db: f32,
    repaired_dropout_spans: u16,
    declipped_plateaus: u16,
    plosive_frames_contained: u32,
    raw_source_l: &[f32],
    raw_source_r: &[f32],
    healed_base_l: &[f32],
    healed_base_r: &[f32],
    carrier_l: &[f32],
    carrier_r: &[f32],
) -> MultiSignalCodecBundle {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let n = raw_source_l
        .len()
        .min(raw_source_r.len())
        .min(healed_base_l.len())
        .min(healed_base_r.len())
        .min(carrier_l.len())
        .min(carrier_r.len());

    let source_pcm_crc32 = fingerprint_stereo_pcm24_crc32(&raw_source_l[..n], &raw_source_r[..n]);
    let carrier_pcm_crc32 = fingerprint_stereo_pcm24_crc32(&carrier_l[..n], &carrier_r[..n]);

    let peak_db = |l: &[f32], r: &[f32]| -> f32 {
        let pk = l
            .iter()
            .zip(r.iter())
            .take(n)
            .map(|(&a, &b)| sanitize_f32(a).abs().max(sanitize_f32(b).abs()))
            .fold(0.0_f32, f32::max);
        if !pk.is_finite() || pk <= 1.0e-12 {
            -300.0
        } else {
            let db = 20.0 * pk.log10();
            if db.is_finite() {
                db
            } else {
                -300.0
            }
        }
    };
    let source_true_peak_dbfs = peak_db(raw_source_l, raw_source_r);
    let carrier_true_peak_dbfs = peak_db(carrier_l, carrier_r);

    // Measure surgical fault-repair energy delta vs raw source
    let mut raw_sq = 0.0_f64;
    let mut heal_diff_sq = 0.0_f64;
    for i in 0..n {
        let rl = flush_f64(f64::from(raw_source_l[i]));
        let rr = flush_f64(f64::from(raw_source_r[i]));
        let hl = flush_f64(f64::from(healed_base_l[i]));
        let hr = flush_f64(f64::from(healed_base_r[i]));
        raw_sq += rl * rl + rr * rr;
        let dl = hl - rl;
        let dr = hr - rr;
        heal_diff_sq += dl * dl + dr * dr;
    }
    let heal_waveform_delta_db = if heal_diff_sq <= 1.0e-18 || raw_sq <= 1.0e-18 {
        -160.0
    } else {
        (10.0 * (heal_diff_sq / raw_sq).log10()) as f32
    };

    // Split carrier into 5 sampler signals & build hop-synchronous Q8 transient weights
    let split5 = split_stereo_zone_into_4band_and_transient_layers(
        safe_sr,
        &carrier_l[..n],
        &carrier_r[..n],
    );
    let five_layer_receipt = Some(split5.build_receipt());

    let hop = SPLICER_HOP_N;
    let hop_count = n.div_ceil(hop);
    let mut transient_hop_weights_q8 = Vec::with_capacity(hop_count);
    for h_idx in 0..hop_count {
        let s0 = h_idx * hop;
        let s1 = (s0 + hop).min(n);
        let mut tot_e = 0.0_f64;
        let mut tr_e = 0.0_f64;
        for i in s0..s1 {
            let tl = f64::from(split5.layers_left[4][i]);
            let tr = f64::from(split5.layers_right[4][i]);
            let cl = flush_f64(f64::from(carrier_l[i]));
            let cr = flush_f64(f64::from(carrier_r[i]));
            tr_e += tl * tl + tr * tr;
            tot_e += cl * cl + cr * cr;
        }
        let ratio = if tot_e > 1.0e-15 {
            (tr_e / tot_e).sqrt().clamp(0.0, 1.0)
        } else {
            0.0
        };
        transient_hop_weights_q8.push((ratio * 255.0).round() as u8);
    }

    // Measure 4-band centi-dB upward body impact per 512-frame hop
    let (base_bl, base_br, pad_b, _) =
        decompose_4bands_f64(safe_sr, &healed_base_l[..n], &healed_base_r[..n]);
    let (carr_bl, carr_br, pad_c, _) =
        decompose_4bands_f64(safe_sr, &carrier_l[..n], &carrier_r[..n]);
    let mut hop_band_gain_centi_db = Vec::with_capacity(hop_count);
    for h_idx in 0..hop_count {
        let s0 = h_idx * hop;
        let s1 = (s0 + hop).min(n);
        let mut row = [0_i16; TRANSDUCER_BAND_COUNT];
        for b in 0..TRANSDUCER_BAND_COUNT {
            let mut e_base = 0.0_f64;
            let mut e_carr = 0.0_f64;
            for i in s0..s1 {
                let bl_v = base_bl[b][pad_b + i];
                let br_v = base_br[b][pad_b + i];
                let cl_v = carr_bl[b][pad_c + i];
                let cr_v = carr_br[b][pad_c + i];
                e_base += bl_v * bl_v + br_v * br_v;
                e_carr += cl_v * cl_v + cr_v * cr_v;
            }
            let gain_db = if e_base > 1.0e-14 && e_carr > 1.0e-14 {
                10.0 * (e_carr / e_base).log10()
            } else {
                0.0
            };
            let centi = (gain_db * 100.0).round().clamp(-2_400.0, 2_400.0) as i16;
            row[b] = centi;
        }
        hop_band_gain_centi_db.push(row);
    }

    // Collect sparse Q15 fault-repair patches where dropout bridging or rail declipping altered samples
    let mut sparse_fault_patches = Vec::new();
    let mut idx = 0_usize;
    while idx < n && sparse_fault_patches.len() < MAX_SPARSE_FAULT_PATCHES {
        let dl = flush_f64(f64::from(raw_source_l[idx])) - flush_f64(f64::from(healed_base_l[idx]));
        let dr = flush_f64(f64::from(raw_source_r[idx])) - flush_f64(f64::from(healed_base_r[idx]));
        if dl.abs().max(dr.abs()) > 2.0e-4 {
            let start = idx;
            let mut vec_l = Vec::new();
            let mut vec_r = Vec::new();
            while idx < n && (idx - start) < MAX_PATCH_SPAN_FRAMES {
                let d_l = flush_f64(f64::from(raw_source_l[idx]))
                    - flush_f64(f64::from(healed_base_l[idx]));
                let d_r = flush_f64(f64::from(raw_source_r[idx]))
                    - flush_f64(f64::from(healed_base_r[idx]));
                if d_l.abs().max(d_r.abs()) <= 1.0e-4 {
                    break;
                }
                vec_l.push((d_l * 32_767.0).round().clamp(-32_767.0, 32_767.0) as i16);
                vec_r.push((d_r * 32_767.0).round().clamp(-32_767.0, 32_767.0) as i16);
                idx += 1;
            }
            if !vec_l.is_empty() {
                if let Ok(sf32) = u32::try_from(start) {
                    sparse_fault_patches.push(SparseFaultDeltaPatch {
                        start_frame: sf32,
                        delta_left_q15: vec_l,
                        delta_right_q15: vec_r,
                    });
                }
            }
        } else {
            idx += 1;
        }
    }

    let mut effective_mask = signal_mask
        | SIG_ARCHIVAL_SOURCE_BASELINE
        | SIG_FOUR_SPEAKER_DRIVER_BANDS
        | SIG_BROADBAND_ATTACK_TRANSIENT;
    if rosetta_signature_88.is_some() {
        effective_mask |= SIG_ROSETTA_204_SIGNATURE_BOUND;
    }

    let ledger = SourceSignalImpactLedgerV1 {
        intent,
        signal_mask: effective_mask,
        rosetta_catalog_index: rosetta_catalog_index.unwrap_or(0xFFFF),
        sample_rate: safe_sr,
        total_frames: n as u64,
        hop_frames: hop as u16,
        source_pcm_crc32,
        carrier_pcm_crc32,
        upward_body_lift_amount: sanitize_f32(upward_body_lift_amount).clamp(0.0, 1.0),
        source_lufs: sanitize_f32(source_lufs),
        carrier_lufs: sanitize_f32(carrier_lufs),
        source_true_peak_dbfs,
        carrier_true_peak_dbfs,
        hiss_floor_delta_db: sanitize_f32(hiss_floor_delta_db),
        heal_waveform_delta_db,
        repaired_dropout_spans,
        declipped_plateaus,
        plosive_frames_contained,
    };

    MultiSignalCodecBundle {
        ledger,
        rosetta_signature_88,
        five_layer_receipt,
        transient_hop_weights_q8,
        body_impact_envelope: Some(SourceBodyImpactEnvelope {
            hop_frames: hop as u16,
            hop_band_gain_centi_db,
        }),
        sparse_fault_patches,
        embedded_legacy_pocket: None,
    }
}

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

#[cfg(test)]
mod tests {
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
}
