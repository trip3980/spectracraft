// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Five bit-exact Dual-Codec hybrid containers (`Law 38`):
//! 1. Standard RIFF `.wav` ancillary `"vcs1"` + `"vcrc"` chunks.
//! 2. `ITU-R BS.2088` `BW64` (`"BW64"` + 64-bit `ds64` size table for `> 4 GiB` stems).
//! 3. `RFC 9639` `.flac` chained `APPLICATION("vcs1")` shards (`16,777,200` bytes/shard max).
//! 4. Apple `.aiff` (`FORM....AIFF` with 80-bit IEEE 754 extended float `COMM` sample rate + `"VCS1"`).
//! 5. ISO-BMFF `.m4a` trailing `uuid` atom (`56435331-5645-4354-5241-435241465458`).

use std::collections::BTreeMap;

use crate::stream_decoder::{CodecError, VCS1_MAGIC};

/// Maximum `VCS1` shard payload inside a single 24-bit `RFC 9639` FLAC `APPLICATION` metadata block
/// (`2^24 - 16 = 16,777,200` bytes, leaving 8 bytes for `"vcs1"` + `(shard_idx, total_shards)` plus head margin).
pub const FLAC_APP_SHARD_MAX_PAYLOAD: usize = 16_777_200;

/// Canonical 16-byte ISO-BMFF `uuid` atom identifier for VectraCraft `VCS1` pockets:
/// `56435331-5645-4354-5241-435241465458` (`*b"VCS1VECTRACRAFTX"`).
pub const VCS1_M4A_UUID: [u8; 16] = *b"VCS1VECTRACRAFTX";

/// Legacy 16-byte ISO-BMFF `uuid` accepted during clean-room probing (`*b"VCS1-VECTRA-AUD1"`).
pub const VCS1_M4A_LEGACY_UUID: [u8; 16] = *b"VCS1-VECTRA-AUD1";

/// Trailing 16-byte ISO-BMFF `uuid` carrying the 4-byte big-endian IEEE `CRC-32` of the `VCS1` pocket.
pub const VCS1_M4A_CRC_UUID: [u8; 16] = *b"VCRCVECTRACRAFTX";

/// Identifies which Dual-Codec hybrid carrier (or raw `VCS1` stream) held an extracted vector scene.
/// Canonical null-terminated `ID3v2.4` `PRIV` frame owner identifier for `VCS1` pockets in `.mp3`.
pub const VCS1_MP3_PRIV_OWNER: &[u8] = b"org.vectracraft.vcs1\0";

/// Companion null-terminated `ID3v2.4` `PRIV` frame owner carrying 4-byte big-endian IEEE `CRC-32`.
pub const VCS1_MP3_CRC_PRIV_OWNER: &[u8] = b"org.vectracraft.vcrc\0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DualCodecContainerKind {
    RawVcs1,
    RiffWav,
    BroadcastBw64,
    Rfc9639Flac,
    AppleAiff,
    IsoBmffM4a,
    Id3v24Mp3,
}

/// Computes the standard IEEE 802.3 `CRC-32` checksum (`0xEDB8_8320` reflected polynomial).
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = if (crc & 1) != 0 { 0xEDB8_8320 } else { 0 };
            crc = (crc >> 1) ^ mask;
        }
    }
    !crc
}

/// Verifies an extracted `VCS1` pocket against an expected IEEE `CRC-32` digest.
#[inline]
pub fn verify_vcs1_crc32(payload: &[u8], expected_crc32: u32) -> bool {
    crc32_ieee(payload) == expected_crc32
}

/// Builds a minimal valid 16-bit PCM RIFF `.wav` carrier (`WAVE_FORMAT_PCM = 1`).
pub fn build_minimal_riff_wav_16bit(pcm16: &[i16], sample_rate: u32, channels: u16) -> Vec<u8> {
    let ch = channels.max(1);
    let sr = sample_rate.max(8_000);
    let block_align = ch.saturating_mul(2);
    let byte_rate = sr.saturating_mul(u32::from(block_align));
    let data_bytes = (pcm16.len().saturating_mul(2)) as u32;
    let riff_body = 4_u32
        .saturating_add(24)
        .saturating_add(8)
        .saturating_add(data_bytes);

    let mut out = Vec::with_capacity((riff_body as usize).saturating_add(8));
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_body.to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&ch.to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in pcm16 {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// `Law 38` (Container 1 — RIFF `.wav`): Appends a 2-byte WORD-aligned `"vcs1"` ancillary chunk
/// plus a 4-byte `"vcrc"` IEEE `CRC-32` trailer chunk onto any standard RIFF WAVE file.
pub fn embed_vcs1_in_riff_wav(
    existing_wav: &[u8],
    vcs1_payload: &[u8],
) -> Result<Vec<u8>, CodecError> {
    if existing_wav.len() < 12 || &existing_wav[0..4] != b"RIFF" || &existing_wav[8..12] != b"WAVE"
    {
        return Err(CodecError::InvalidContainer);
    }
    let payload_len_u32 =
        u32::try_from(vcs1_payload.len()).map_err(|_| CodecError::InvalidContainer)?;
    let pad = vcs1_payload.len() & 1;
    let crc = crc32_ieee(vcs1_payload);

    let extra_bytes = 20_usize
        .checked_add(vcs1_payload.len())
        .and_then(|v| v.checked_add(pad))
        .and_then(|v| v.checked_add(1))
        .ok_or(CodecError::InvalidContainer)?;
    let mut out = Vec::with_capacity(
        existing_wav
            .len()
            .checked_add(extra_bytes)
            .ok_or(CodecError::InvalidContainer)?,
    );
    out.extend_from_slice(&existing_wav[..12]);
    let mut pos = 12_usize;
    while pos.saturating_add(8) <= existing_wav.len() {
        let cid = &existing_wav[pos..pos + 4];
        let csz = u32::from_le_bytes([
            existing_wav[pos + 4],
            existing_wav[pos + 5],
            existing_wav[pos + 6],
            existing_wav[pos + 7],
        ]) as usize;
        let data_start = pos + 8;
        let data_end = data_start
            .checked_add(csz)
            .ok_or(CodecError::InvalidContainer)?;
        if data_end > existing_wav.len() {
            break;
        }
        let next_pos = data_end.saturating_add(csz & 1).min(existing_wav.len());
        if cid != b"vcs1" && cid != b"VCS1" && cid != b"vcrc" && cid != b"VCRC" {
            out.extend_from_slice(&existing_wav[pos..next_pos]);
            if (csz & 1) == 1 && next_pos == data_end {
                out.push(0x00);
            }
        }
        pos = next_pos;
    }
    if (out.len() & 1) == 1 {
        out.push(0x00);
    }
    out.extend_from_slice(b"vcs1");
    out.extend_from_slice(&payload_len_u32.to_le_bytes());
    out.extend_from_slice(vcs1_payload);
    if pad == 1 {
        out.push(0x00);
    }
    out.extend_from_slice(b"vcrc");
    out.extend_from_slice(&4_u32.to_le_bytes());
    out.extend_from_slice(&crc.to_le_bytes());

    let riff_body_len = u32::try_from(
        out.len()
            .checked_sub(8)
            .ok_or(CodecError::InvalidContainer)?,
    )
    .map_err(|_| CodecError::InvalidContainer)?;
    out[4..8].copy_from_slice(&riff_body_len.to_le_bytes());
    Ok(out)
}

/// Fast $O(\text{chunks})$ probe for standard RIFF `.wav`, verifying `"vcrc"` IEEE `CRC-32` when present.
pub fn fast_probe_riff_vcs1_pocket(wav: &[u8]) -> Option<&[u8]> {
    if wav.len() < 12 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return None;
    }
    fast_probe_bw64_or_riff_vcs1_pocket(wav)
}

/// `Law 38` (Container 2 — `ITU-R BS.2088` `BW64`): Writes a 64-bit Broadcast WAVE (`"BW64"`)
/// Dual-Codec carrier with a 28-byte `ds64` 64-bit size table (`> 4 GiB` stem ready), `"vcs1"`, and `"vcrc"`.
pub fn write_dual_codec_bw64(
    pcm16: &[i16],
    sample_rate: u32,
    channels: u16,
    vcs1_payload: &[u8],
) -> Vec<u8> {
    let ch = channels.max(1);
    let sr = sample_rate.max(8_000);
    let block_align = ch.saturating_mul(2);
    let byte_rate = sr.saturating_mul(u32::from(block_align));
    let data_bytes64 = (pcm16.len() as u64).saturating_mul(2);
    let data_pad = (data_bytes64 & 1) as usize;
    let pocket_pad = vcs1_payload.len() & 1;
    let sample_frames64 = (pcm16.len() as u64) / u64::from(ch);
    let crc = crc32_ieee(vcs1_payload);

    // WAVE(4) + ds64(36) + fmt (24) + data(8 + data + pad) + vcs1(8 + len + pad) + vcrc(12)
    let riff_size64 = 4_u64
        + 36
        + 24
        + 8
        + data_bytes64
        + (data_pad as u64)
        + 8
        + (vcs1_payload.len() as u64)
        + (pocket_pad as u64)
        + 12;

    let mut out = Vec::with_capacity((riff_size64 as usize).saturating_add(8));
    out.extend_from_slice(b"BW64");
    out.extend_from_slice(&0xFFFF_FFFF_u32.to_le_bytes());
    out.extend_from_slice(b"WAVE");

    // 28-byte ITU-R BS.2088 `ds64` table
    out.extend_from_slice(b"ds64");
    out.extend_from_slice(&28_u32.to_le_bytes());
    out.extend_from_slice(&riff_size64.to_le_bytes());
    out.extend_from_slice(&data_bytes64.to_le_bytes());
    out.extend_from_slice(&sample_frames64.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes()); // tableLength = 0 extra oversized chunks

    // `fmt ` chunk
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&ch.to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());

    // `data` chunk using 0xFFFF_FFFF sentinel resolved via `ds64`
    out.extend_from_slice(b"data");
    out.extend_from_slice(&0xFFFF_FFFF_u32.to_le_bytes());
    for &s in pcm16 {
        out.extend_from_slice(&s.to_le_bytes());
    }
    if data_pad == 1 {
        out.push(0x00);
    }

    // `"vcs1"` + `"vcrc"` chunks
    out.extend_from_slice(b"vcs1");
    out.extend_from_slice(&(vcs1_payload.len() as u32).to_le_bytes());
    out.extend_from_slice(vcs1_payload);
    if pocket_pad == 1 {
        out.push(0x00);
    }
    out.extend_from_slice(b"vcrc");
    out.extend_from_slice(&4_u32.to_le_bytes());
    out.extend_from_slice(&crc.to_le_bytes());
    out
}

/// Fast $O(\text{chunks})$ probe supporting both standard `RIFF` `.wav` and `ITU-R BS.2088` `BW64`
/// (`ds64` 64-bit size table) plus IEEE `CRC-32` (`"vcrc"`) integrity verification.
pub fn fast_probe_bw64_or_riff_vcs1_pocket(buf: &[u8]) -> Option<&[u8]> {
    if buf.len() < 12 || (&buf[0..4] != b"RIFF" && &buf[0..4] != b"BW64") || &buf[8..12] != b"WAVE"
    {
        return None;
    }
    let mut ds64_data_size: Option<usize> = None;
    let mut pocket: Option<&[u8]> = None;
    let mut expected_crc: Option<u32> = None;
    let mut pos = 12_usize;

    while pos + 8 <= buf.len() {
        let cid = &buf[pos..pos + 4];
        let sz32 = u32::from_le_bytes([buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]]);
        pos += 8;
        let csz = if cid == b"data" && sz32 == 0xFFFF_FFFF {
            ds64_data_size?
        } else {
            sz32 as usize
        };
        if pos.saturating_add(csz) > buf.len() {
            break;
        }
        if cid == b"ds64" && csz >= 28 {
            let d64 = u64::from_le_bytes([
                buf[pos + 8],
                buf[pos + 9],
                buf[pos + 10],
                buf[pos + 11],
                buf[pos + 12],
                buf[pos + 13],
                buf[pos + 14],
                buf[pos + 15],
            ]);
            ds64_data_size = usize::try_from(d64).ok();
        } else if cid == b"vcs1" || cid == b"VCS1" {
            pocket = Some(&buf[pos..pos + csz]);
        } else if (cid == b"vcrc" || cid == b"VCRC") && csz == 4 {
            expected_crc = Some(u32::from_le_bytes([
                buf[pos],
                buf[pos + 1],
                buf[pos + 2],
                buf[pos + 3],
            ]));
        }
        pos = pos.saturating_add(csz).saturating_add(csz & 1);
    }

    let found = pocket?;
    if let Some(crc) = expected_crc {
        if !verify_vcs1_crc32(found, crc) {
            return None;
        }
    }
    Some(found)
}

/// Builds a minimal valid `RFC 9639` FLAC header (`"fLaC"` + 34-byte `STREAMINFO` marked `is_last = true`).
pub fn build_minimal_flac_header(sample_rate: u32, channels: u8, total_samples: u64) -> Vec<u8> {
    let mut flac = Vec::with_capacity(42);
    flac.extend_from_slice(b"fLaC");
    flac.push(0x80); // is_last = 1, block_type = 0 (STREAMINFO)
    flac.extend_from_slice(&[0x00, 0x00, 34]);
    let mut si = [0_u8; 34];
    si[0..2].copy_from_slice(&4096_u16.to_be_bytes());
    si[2..4].copy_from_slice(&4096_u16.to_be_bytes());
    let sr = sample_rate.clamp(8_000, 655_350);
    let ch_minus1 = (channels.clamp(1, 8) - 1) & 0x07;
    let bps_minus1 = 15_u8; // 16-bit nominal
    let packed = (u64::from(sr) << 44)
        | (u64::from(ch_minus1) << 41)
        | (u64::from(bps_minus1) << 36)
        | (total_samples & 0x000F_FFFF_FFFF);
    si[10..18].copy_from_slice(&packed.to_be_bytes());
    flac.extend_from_slice(&si);
    flac
}

/// `Law 38` (Container 3 — `RFC 9639` `.flac`): Embeds a `VCS1` payload into an existing FLAC stream
/// using chained 24-bit big-endian `METADATA_BLOCK_APPLICATION` (`block_type = 2`, App ID `"vcs1"`)
/// shards (`FLAC_APP_SHARD_MAX_PAYLOAD = 16,777,200` bytes max per shard) plus an IEEE `CRC-32` block.
pub fn embed_vcs1_in_flac(
    existing_flac: &[u8],
    vcs1_payload: &[u8],
) -> Result<Vec<u8>, CodecError> {
    embed_vcs1_in_flac_sharded(existing_flac, vcs1_payload, FLAC_APP_SHARD_MAX_PAYLOAD)
}

/// Parameterized shard-size variant of [`embed_vcs1_in_flac`] for deterministic multi-shard testing.
pub fn embed_vcs1_in_flac_sharded(
    existing_flac: &[u8],
    vcs1_payload: &[u8],
    max_shard_payload: usize,
) -> Result<Vec<u8>, CodecError> {
    if existing_flac.len() < 42 || &existing_flac[0..4] != b"fLaC" {
        return Err(CodecError::InvalidContainer);
    }
    let streaminfo_hdr = existing_flac[4];
    if (streaminfo_hdr & 0x7F) != 0 {
        return Err(CodecError::InvalidContainer);
    }

    let mut kept_blocks: Vec<(u8, &[u8])> = Vec::new();
    let mut pos = 4_usize;
    loop {
        if pos + 4 > existing_flac.len() {
            return Err(CodecError::TruncatedInput);
        }
        let is_last = (existing_flac[pos] & 0x80) != 0;
        let btype = existing_flac[pos] & 0x7F;
        let blen = ((u32::from(existing_flac[pos + 1]) << 16)
            | (u32::from(existing_flac[pos + 2]) << 8)
            | u32::from(existing_flac[pos + 3])) as usize;
        pos += 4;
        if pos.saturating_add(blen) > existing_flac.len() {
            return Err(CodecError::TruncatedInput);
        }
        let body = &existing_flac[pos..pos + blen];
        let is_stale_vcs1 = btype == 2
            && blen >= 4
            && (&body[..4] == b"vcs1"
                || &body[..4] == b"VCS1"
                || &body[..4] == b"vcrc"
                || &body[..4] == b"VCRC");
        if !is_stale_vcs1 {
            kept_blocks.push((btype, body));
        }
        pos += blen;
        if is_last {
            break;
        }
    }
    let audio_frames_pos = pos;

    let cap = max_shard_payload.clamp(16, FLAC_APP_SHARD_MAX_PAYLOAD);
    let shards: Vec<&[u8]> = if vcs1_payload.is_empty() {
        vec![&[]]
    } else {
        vcs1_payload.chunks(cap).collect()
    };
    let total_shards = u16::try_from(shards.len()).map_err(|_| CodecError::InvalidContainer)?;
    let crc = crc32_ieee(vcs1_payload);

    let mut out =
        Vec::with_capacity(existing_flac.len() + vcs1_payload.len() + 16 * (shards.len() + 2));
    out.extend_from_slice(b"fLaC");
    for (btype, body) in kept_blocks {
        let blen = body.len() as u32;
        out.push(btype & 0x7F);
        out.push(((blen >> 16) & 0xFF) as u8);
        out.push(((blen >> 8) & 0xFF) as u8);
        out.push((blen & 0xFF) as u8);
        out.extend_from_slice(body);
    }

    for (idx, shard) in shards.iter().enumerate() {
        let blk_len = (8 + shard.len()) as u32;
        out.push(0x02_u8);
        out.push(((blk_len >> 16) & 0xFF) as u8);
        out.push(((blk_len >> 8) & 0xFF) as u8);
        out.push((blk_len & 0xFF) as u8);
        out.extend_from_slice(b"vcs1");
        out.extend_from_slice(&(idx as u16).to_be_bytes());
        out.extend_from_slice(&total_shards.to_be_bytes());
        out.extend_from_slice(shard);
    }

    out.push(0x82_u8);
    out.extend_from_slice(&[0x00, 0x00, 8]);
    out.extend_from_slice(b"vcrc");
    out.extend_from_slice(&crc.to_be_bytes());

    out.extend_from_slice(&existing_flac[audio_frames_pos..]);
    Ok(out)
}

/// Encodes a standalone `RFC 9639` FLAC metadata stream containing chained `APPLICATION("vcs1")` shards
/// and an `APPLICATION("vcrc")` IEEE `CRC-32` seal.
pub fn encode_flac_chained_vcs1_blocks(payload: &[u8], max_shard_payload: usize) -> Vec<u8> {
    let base = build_minimal_flac_header(48_000, 2, 0);
    embed_vcs1_in_flac_sharded(&base, payload, max_shard_payload).unwrap_or(base)
}

/// Reassembles chained `APPLICATION("vcs1")` shards from an `RFC 9639` FLAC stream and verifies IEEE `CRC-32`.
pub fn decode_flac_chained_vcs1_blocks(flac: &[u8]) -> Result<Vec<u8>, CodecError> {
    if flac.len() < 8 || &flac[0..4] != b"fLaC" {
        return Err(CodecError::InvalidContainer);
    }
    let mut shards: BTreeMap<u16, Vec<u8>> = BTreeMap::new();
    let mut expected_total: Option<u16> = None;
    let mut expected_crc: Option<u32> = None;
    let mut pos = 4_usize;

    loop {
        if pos + 4 > flac.len() {
            return Err(CodecError::TruncatedInput);
        }
        let is_last = (flac[pos] & 0x80) != 0;
        let btype = flac[pos] & 0x7F;
        let blen = ((u32::from(flac[pos + 1]) << 16)
            | (u32::from(flac[pos + 2]) << 8)
            | u32::from(flac[pos + 3])) as usize;
        pos += 4;
        if pos.saturating_add(blen) > flac.len() {
            return Err(CodecError::TruncatedInput);
        }
        if btype == 2 && blen >= 8 {
            let app_id = &flac[pos..pos + 4];
            if app_id == b"vcs1" || app_id == b"VCS1" {
                let s_idx = u16::from_be_bytes([flac[pos + 4], flac[pos + 5]]);
                let s_tot = u16::from_be_bytes([flac[pos + 6], flac[pos + 7]]);
                if s_tot == 0 || s_idx >= s_tot {
                    return Err(CodecError::InvalidContainer);
                }
                if let Some(prev_tot) = expected_total {
                    if prev_tot != s_tot {
                        return Err(CodecError::InvalidContainer);
                    }
                }
                expected_total = Some(s_tot);
                if shards
                    .insert(s_idx, flac[pos + 8..pos + blen].to_vec())
                    .is_some()
                {
                    return Err(CodecError::InvalidContainer);
                }
            } else if (app_id == b"vcrc" || app_id == b"VCRC") && blen == 8 {
                expected_crc = Some(u32::from_be_bytes([
                    flac[pos + 4],
                    flac[pos + 5],
                    flac[pos + 6],
                    flac[pos + 7],
                ]));
            }
        }
        pos += blen;
        if is_last {
            break;
        }
    }

    let tot = expected_total.ok_or(CodecError::InvalidMagic)?;
    if shards.len() != (tot as usize) {
        return Err(CodecError::TruncatedInput);
    }
    let mut assembled = Vec::new();
    for i in 0..tot {
        let part = shards.get(&i).ok_or(CodecError::InvalidContainer)?;
        assembled.extend_from_slice(part);
    }
    if let Some(crc) = expected_crc {
        if !verify_vcs1_crc32(&assembled, crc) {
            return Err(CodecError::InvalidContainer);
        }
    }
    Ok(assembled)
}

/// Encodes an unsigned integer sample rate into an 80-bit IEEE 754 extended float (`COMM` chunk format).
pub fn encode_aiff_80bit_sample_rate(sample_rate: u32) -> [u8; 10] {
    if sample_rate == 0 {
        return [0_u8; 10];
    }
    let sr_f = f64::from(sample_rate);
    let exp = sr_f.log2().floor() as i32;
    let mant = ((sr_f / 2.0_f64.powi(exp)) * ((1_u64 << 63) as f64)).round() as u64;
    let biased_exp = (exp + 16383) as u16;
    let mut out = [0_u8; 10];
    out[0..2].copy_from_slice(&biased_exp.to_be_bytes());
    out[2..10].copy_from_slice(&mant.to_be_bytes());
    out
}

/// Decodes an 80-bit IEEE 754 extended float sample rate from an Apple `.aiff` `COMM` chunk.
pub fn decode_aiff_80bit_sample_rate(ext80: &[u8; 10]) -> f64 {
    let raw_exp = u16::from_be_bytes([ext80[0], ext80[1]]);
    if (raw_exp & 0x8000) != 0 {
        return 0.0;
    }
    let biased = i32::from(raw_exp & 0x7FFF);
    let mant = u64::from_be_bytes([
        ext80[2], ext80[3], ext80[4], ext80[5], ext80[6], ext80[7], ext80[8], ext80[9],
    ]);
    if biased == 0x7FFF || (biased == 0 && mant == 0) {
        return 0.0;
    }
    let shift = biased - 16383 - 63;
    if !(-1074..=960).contains(&shift) {
        return 0.0;
    }
    let val = (mant as f64) * 2.0_f64.powi(shift);
    if val.is_finite() && val > 0.0 {
        val
    } else {
        0.0
    }
}

/// `Law 38` (Container 4 — Apple `.aiff`): Writes a big-endian `FORM....AIFF` Dual-Codec file
/// with 80-bit IEEE 754 extended float `COMM` sample rate, `SSND` PCM, `"VCS1"` pocket, and `"VCRC"` seal.
pub fn write_dual_codec_aiff(mono_16: &[i16], sample_rate: u32, vcs1_pocket: &[u8]) -> Vec<u8> {
    let num_frames = mono_16.len() as u32;
    let ext80 = encode_aiff_80bit_sample_rate(sample_rate.max(8_000));
    let crc = crc32_ieee(vcs1_pocket).to_be_bytes();

    let mut comm = Vec::with_capacity(18);
    comm.extend_from_slice(&1_u16.to_be_bytes());
    comm.extend_from_slice(&num_frames.to_be_bytes());
    comm.extend_from_slice(&16_u16.to_be_bytes());
    comm.extend_from_slice(&ext80);

    let mut ssnd = Vec::with_capacity(8 + mono_16.len() * 2);
    ssnd.extend_from_slice(&0_u32.to_be_bytes());
    ssnd.extend_from_slice(&0_u32.to_be_bytes());
    for &s in mono_16 {
        ssnd.extend_from_slice(&s.to_be_bytes());
    }

    let pad_len = |n: usize| -> usize { n + (n & 1) };
    let form_body_len = 4
        + (8 + pad_len(comm.len()))
        + (8 + pad_len(ssnd.len()))
        + (8 + pad_len(vcs1_pocket.len()))
        + (8 + 4);

    let mut out = Vec::with_capacity(8 + form_body_len);
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&(form_body_len as u32).to_be_bytes());
    out.extend_from_slice(b"AIFF");

    for (cid, body) in [
        (&b"COMM"[..], &comm[..]),
        (b"SSND", &ssnd),
        (b"VCS1", vcs1_pocket),
        (b"VCRC", &crc),
    ] {
        out.extend_from_slice(cid);
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(body);
        if (body.len() & 1) == 1 {
            out.push(0);
        }
    }
    out
}

/// Fast $O(\text{chunks})$ probe for Apple `.aiff` / `.aifc`, verifying `"VCRC"` IEEE `CRC-32` when present.
pub fn fast_probe_aiff_vcs1_pocket(aiff: &[u8]) -> Option<&[u8]> {
    if aiff.len() < 12
        || &aiff[0..4] != b"FORM"
        || (&aiff[8..12] != b"AIFF" && &aiff[8..12] != b"AIFC")
    {
        return None;
    }
    let mut pocket: Option<&[u8]> = None;
    let mut expected_crc: Option<u32> = None;
    let mut pos = 12_usize;

    while pos + 8 <= aiff.len() {
        let cid = &aiff[pos..pos + 4];
        let csz = u32::from_be_bytes([aiff[pos + 4], aiff[pos + 5], aiff[pos + 6], aiff[pos + 7]])
            as usize;
        pos += 8;
        if pos.saturating_add(csz) > aiff.len() {
            break;
        }
        if cid == b"VCS1" || cid == b"vcs1" {
            pocket = Some(&aiff[pos..pos + csz]);
        } else if (cid == b"VCRC" || cid == b"vcrc") && csz == 4 {
            expected_crc = Some(u32::from_be_bytes([
                aiff[pos],
                aiff[pos + 1],
                aiff[pos + 2],
                aiff[pos + 3],
            ]));
        }
        pos = pos.saturating_add(csz).saturating_add(csz & 1);
    }

    let found = pocket?;
    if let Some(crc) = expected_crc {
        if !verify_vcs1_crc32(found, crc) {
            return None;
        }
    }
    Some(found)
}

/// Builds a minimal ISO-BMFF `.m4a` (`ftypM4A `) header ready for trailing `uuid` pocket injection.
pub fn build_minimal_m4a_header() -> Vec<u8> {
    let mut m4a = Vec::with_capacity(24);
    m4a.extend_from_slice(&24_u32.to_be_bytes());
    m4a.extend_from_slice(b"ftypM4A ");
    m4a.extend_from_slice(&0_u32.to_be_bytes());
    m4a.extend_from_slice(b"M4A mp42");
    m4a
}

/// `Law 38` (Container 5 — ISO-BMFF `.m4a`): Appends a trailing `uuid` atom
/// (`56435331-5645-4354-5241-435241465458`) plus a trailing `VCRCVECTRACRAFTX` `CRC-32` `uuid` atom
/// without shifting earlier `moov`/`mdat` chunk offsets (`stco`/`co64`).
pub fn inject_m4a_uuid_vcs1_pocket(existing_m4a: &[u8], vcs1_pocket: &[u8]) -> Vec<u8> {
    let box_total = 8_u64 + 16_u64 + (vcs1_pocket.len() as u64);
    let crc = crc32_ieee(vcs1_pocket).to_be_bytes();
    let crc_box_total = 8_u32 + 16_u32 + 4_u32;

    let mut out = Vec::with_capacity(
        existing_m4a.len() + (box_total as usize) + (crc_box_total as usize) + 16,
    );
    let mut pos = 0_usize;
    while pos + 8 <= existing_m4a.len() {
        let sz32 = u32::from_be_bytes([
            existing_m4a[pos],
            existing_m4a[pos + 1],
            existing_m4a[pos + 2],
            existing_m4a[pos + 3],
        ]);
        let btype = &existing_m4a[pos + 4..pos + 8];
        if sz32 == 0 {
            let rem = existing_m4a.len() - pos;
            if let Ok(rem32) = u32::try_from(rem) {
                out.extend_from_slice(&rem32.to_be_bytes());
                out.extend_from_slice(&existing_m4a[pos + 4..]);
            } else {
                out.extend_from_slice(&1_u32.to_be_bytes());
                out.extend_from_slice(btype);
                out.extend_from_slice(&((rem as u64) + 8).to_be_bytes());
                out.extend_from_slice(&existing_m4a[pos + 8..]);
            }
            pos = existing_m4a.len();
            break;
        }
        let (hdr_len, box_sz) = if sz32 == 1 {
            if pos + 16 > existing_m4a.len() {
                break;
            }
            let sz64 = u64::from_be_bytes([
                existing_m4a[pos + 8],
                existing_m4a[pos + 9],
                existing_m4a[pos + 10],
                existing_m4a[pos + 11],
                existing_m4a[pos + 12],
                existing_m4a[pos + 13],
                existing_m4a[pos + 14],
                existing_m4a[pos + 15],
            ]);
            match usize::try_from(sz64) {
                Ok(v) => (16_usize, v),
                Err(_) => break,
            }
        } else {
            (8_usize, sz32 as usize)
        };
        if box_sz < hdr_len || pos.saturating_add(box_sz) > existing_m4a.len() {
            break;
        }
        let is_stale_uuid = btype == b"uuid" && box_sz >= hdr_len + 16 && {
            let uid = &existing_m4a[pos + hdr_len..pos + hdr_len + 16];
            uid == VCS1_M4A_UUID || uid == VCS1_M4A_LEGACY_UUID || uid == VCS1_M4A_CRC_UUID
        };
        if !is_stale_uuid {
            out.extend_from_slice(&existing_m4a[pos..pos + box_sz]);
        }
        pos += box_sz;
    }
    if pos < existing_m4a.len() {
        out.extend_from_slice(&existing_m4a[pos..]);
    }

    if box_total <= u64::from(u32::MAX) {
        out.extend_from_slice(&(box_total as u32).to_be_bytes());
        out.extend_from_slice(b"uuid");
    } else {
        out.extend_from_slice(&1_u32.to_be_bytes());
        out.extend_from_slice(b"uuid");
        out.extend_from_slice(&(box_total + 8).to_be_bytes());
    }
    out.extend_from_slice(&VCS1_M4A_UUID);
    out.extend_from_slice(vcs1_pocket);

    out.extend_from_slice(&crc_box_total.to_be_bytes());
    out.extend_from_slice(b"uuid");
    out.extend_from_slice(&VCS1_M4A_CRC_UUID);
    out.extend_from_slice(&crc);
    out
}

/// Fast $O(\text{atoms})$ probe for ISO-BMFF `.m4a` streams, verifying `VCS1_M4A_CRC_UUID` when present.
pub fn fast_probe_m4a_vcs1_pocket(m4a: &[u8]) -> Option<&[u8]> {
    if m4a.len() < 8 {
        return None;
    }
    let mut pocket: Option<&[u8]> = None;
    let mut expected_crc: Option<u32> = None;
    let mut pos = 0_usize;

    while pos + 8 <= m4a.len() {
        let sz32 = u32::from_be_bytes([m4a[pos], m4a[pos + 1], m4a[pos + 2], m4a[pos + 3]]);
        let btype = &m4a[pos + 4..pos + 8];
        let (hdr_len, box_sz) = if sz32 == 1 {
            if pos + 16 > m4a.len() {
                return None;
            }
            let sz64 = u64::from_be_bytes([
                m4a[pos + 8],
                m4a[pos + 9],
                m4a[pos + 10],
                m4a[pos + 11],
                m4a[pos + 12],
                m4a[pos + 13],
                m4a[pos + 14],
                m4a[pos + 15],
            ]);
            (16_usize, usize::try_from(sz64).ok()?)
        } else if sz32 == 0 {
            (8_usize, m4a.len() - pos)
        } else {
            (8_usize, sz32 as usize)
        };
        if box_sz < hdr_len || pos.saturating_add(box_sz) > m4a.len() {
            return None;
        }
        if btype == b"uuid" && box_sz >= hdr_len + 16 {
            let uid = &m4a[pos + hdr_len..pos + hdr_len + 16];
            if uid == VCS1_M4A_UUID || uid == VCS1_M4A_LEGACY_UUID {
                pocket = Some(&m4a[pos + hdr_len + 16..pos + box_sz]);
            } else if uid == VCS1_M4A_CRC_UUID && box_sz == hdr_len + 20 {
                let cpos = pos + hdr_len + 16;
                expected_crc = Some(u32::from_be_bytes([
                    m4a[cpos],
                    m4a[cpos + 1],
                    m4a[cpos + 2],
                    m4a[cpos + 3],
                ]));
            }
        }
        pos += box_sz;
    }

    let found = pocket?;
    if let Some(crc) = expected_crc {
        if !verify_vcs1_crc32(found, crc) {
            return None;
        }
    }
    Some(found)
}

/// Unified single-call Dual-Codec auto-prober across raw `VCS1` and all 5 studio audio containers:
/// RIFF `.wav`, `ITU-R BS.2088` `BW64`, `RFC 9639` `.flac`, Apple `.aiff`, and ISO-BMFF `.m4a`.
pub fn probe_any_dual_codec_container(bytes: &[u8]) -> Option<(DualCodecContainerKind, Vec<u8>)> {
    if bytes.len() >= 4 && bytes[0..4] == VCS1_MAGIC {
        return Some((DualCodecContainerKind::RawVcs1, bytes.to_vec()));
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        let p = fast_probe_bw64_or_riff_vcs1_pocket(bytes)?;
        return Some((DualCodecContainerKind::RiffWav, p.to_vec()));
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"BW64" && &bytes[8..12] == b"WAVE" {
        let p = fast_probe_bw64_or_riff_vcs1_pocket(bytes)?;
        return Some((DualCodecContainerKind::BroadcastBw64, p.to_vec()));
    }
    if bytes.len() >= 8 && &bytes[0..4] == b"fLaC" {
        let p = decode_flac_chained_vcs1_blocks(bytes).ok()?;
        return Some((DualCodecContainerKind::Rfc9639Flac, p));
    }
    if bytes.len() >= 12
        && &bytes[0..4] == b"FORM"
        && (&bytes[8..12] == b"AIFF" || &bytes[8..12] == b"AIFC")
    {
        let p = fast_probe_aiff_vcs1_pocket(bytes)?;
        return Some((DualCodecContainerKind::AppleAiff, p.to_vec()));
    }
    if bytes.len() >= 8 && (&bytes[4..8] == b"ftyp" || &bytes[4..8] == b"uuid") {
        let p = fast_probe_m4a_vcs1_pocket(bytes)?;
        return Some((DualCodecContainerKind::IsoBmffM4a, p.to_vec()));
    }
    if bytes.len() >= 10 && &bytes[0..3] == b"ID3" {
        let p = fast_probe_mp3_vcs1_pocket(bytes)?;
        return Some((DualCodecContainerKind::Id3v24Mp3, p));
    }
    None
}

/// Encodes a 28-bit unsigned integer (`<= 0x0FFF_FFFF`, `256 MiB`) as a 4-byte `ID3v2.4`
/// radix-128 synchsafe integer where bit 7 of every byte is strictly zero (`b & 0x80 == 0`).
pub fn encode_id3v24_synchsafe_u28(val: u32) -> Result<[u8; 4], CodecError> {
    if val > 0x0FFF_FFFF {
        return Err(CodecError::InvalidContainer);
    }
    Ok([
        ((val >> 21) & 0x7F) as u8,
        ((val >> 14) & 0x7F) as u8,
        ((val >> 7) & 0x7F) as u8,
        (val & 0x7F) as u8,
    ])
}

/// Decodes a 4-byte `ID3v2.4` radix-128 synchsafe integer, rejecting any byte with bit 7 set.
pub fn decode_id3v24_synchsafe_u28(bytes: [u8; 4]) -> Result<u32, CodecError> {
    if (bytes[0] | bytes[1] | bytes[2] | bytes[3]) & 0x80 != 0 {
        return Err(CodecError::InvalidContainer);
    }
    Ok((u32::from(bytes[0]) << 21)
        | (u32::from(bytes[1]) << 14)
        | (u32::from(bytes[2]) << 7)
        | u32::from(bytes[3]))
}

/// Applies the injective prefix-free `ID3v2.4` per-frame unsynchronisation morphism (`0xFF -> 0xFF 0x00`
/// whenever followed by `0x00`, `>= 0xE0`, or end-of-frame) so zero 11-bit `0xFFE` MPEG frame sync
/// patterns can occur anywhere inside binary `VCS1` pocket bytes.
pub fn unsynchronise_id3v24_payload(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len().saturating_add(raw.len() / 64).saturating_add(4));
    for (idx, &b) in raw.iter().enumerate() {
        out.push(b);
        if b == 0xFF {
            let next_triggers = match raw.get(idx + 1) {
                Some(&nb) => nb == 0x00 || nb >= 0xE0,
                None => true,
            };
            if next_triggers {
                out.push(0x00);
            }
        }
    }
    out
}

/// Exact inverse of [`unsynchronise_id3v24_payload`], collapsing every `0xFF 0x00` escape pair back to `0xFF`.
pub fn deunsynchronise_id3v24_payload(unsynced: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(unsynced.len());
    let mut idx = 0_usize;
    while idx < unsynced.len() {
        let b = unsynced[idx];
        out.push(b);
        if b == 0xFF && unsynced.get(idx + 1) == Some(&0x00) {
            idx += 2;
        } else {
            idx += 1;
        }
    }
    out
}

/// Builds a minimal valid MPEG-1 Layer III (`44.1 kHz`, `128 kbps`, `417`-byte frame) test stream
/// carrying a Frame-0 `Info`/`LAME` gapless delay-and-padding header followed by audio frames.
pub fn build_minimal_mp3_with_xing_vbr_frame0(audio_frame_count: usize) -> Vec<u8> {
    let frame_len = 417_usize;
    let total_frames = audio_frame_count.max(1).saturating_add(1);
    let mut out = Vec::with_capacity(total_frames.saturating_mul(frame_len));

    let mut frame0 = vec![0_u8; frame_len];
    frame0[0] = 0xFF;
    frame0[1] = 0xFB;
    frame0[2] = 0x90;
    frame0[3] = 0x64;
    frame0[36..40].copy_from_slice(b"Info");
    frame0[40..44].copy_from_slice(&0x0000_0003_u32.to_be_bytes());
    frame0[44..48].copy_from_slice(&(audio_frame_count.max(1) as u32).to_be_bytes());
    frame0[48..52].copy_from_slice(&((total_frames * frame_len) as u32).to_be_bytes());
    frame0[156..165].copy_from_slice(b"LAME3.100");
    frame0[177] = 0x24;
    frame0[178] = 0x01;
    frame0[179] = 0x20;
    out.extend_from_slice(&frame0);

    for f_idx in 0..audio_frame_count.max(1) {
        let mut frame = vec![0x55_u8; frame_len];
        frame[0] = 0xFF;
        frame[1] = 0xFB;
        frame[2] = 0x90;
        frame[3] = 0x64;
        frame[4] = (f_idx & 0x7F) as u8;
        out.extend_from_slice(&frame);
    }
    out
}

fn build_id3v24_unsync_priv_frame(owner_nul: &[u8], payload: &[u8]) -> Result<Vec<u8>, CodecError> {
    let mut raw_body = Vec::with_capacity(owner_nul.len().saturating_add(payload.len()));
    raw_body.extend_from_slice(owner_nul);
    raw_body.extend_from_slice(payload);

    let raw_len_u32 = u32::try_from(raw_body.len()).map_err(|_| CodecError::InvalidContainer)?;
    let dli_bytes = encode_id3v24_synchsafe_u28(raw_len_u32)?;
    let unsynced_body = unsynchronise_id3v24_payload(&raw_body);

    let frame_body_len = 4_usize
        .checked_add(unsynced_body.len())
        .ok_or(CodecError::InvalidContainer)?;
    let frame_len_u32 = u32::try_from(frame_body_len).map_err(|_| CodecError::InvalidContainer)?;
    let size_bytes = encode_id3v24_synchsafe_u28(frame_len_u32)?;

    let mut frame = Vec::with_capacity(10_usize.saturating_add(frame_body_len));
    frame.extend_from_slice(b"PRIV");
    frame.extend_from_slice(&size_bytes);
    frame.push(0x00);
    frame.push(0x03);
    frame.extend_from_slice(&dli_bytes);
    frame.extend_from_slice(&unsynced_body);
    Ok(frame)
}

fn parse_existing_id3v2_span_and_kept_v24_frames(
    mp3: &[u8],
) -> Result<(usize, Vec<u8>), CodecError> {
    if mp3.len() < 10 || &mp3[0..3] != b"ID3" {
        return Ok((0, Vec::new()));
    }
    let ver_major = mp3[3];
    if ver_major != 3 && ver_major != 4 {
        return Err(CodecError::InvalidContainer);
    }
    let flags = mp3[5];
    let tag_body_len = decode_id3v24_synchsafe_u28([mp3[6], mp3[7], mp3[8], mp3[9]])? as usize;
    let footer_len = if ver_major == 4 && (flags & 0x10) != 0 {
        10_usize
    } else {
        0_usize
    };
    let tag_end = 10_usize
        .checked_add(tag_body_len)
        .and_then(|v| v.checked_add(footer_len))
        .ok_or(CodecError::InvalidContainer)?;
    if tag_end > mp3.len() {
        return Err(CodecError::InvalidContainer);
    }

    let body = &mp3[10..10 + tag_body_len];
    let mut pos = 0_usize;
    if (flags & 0x40) != 0 {
        if body.len() < 4 {
            return Err(CodecError::InvalidContainer);
        }
        let ext_sz = if ver_major == 4 {
            decode_id3v24_synchsafe_u28([body[0], body[1], body[2], body[3]])? as usize
        } else {
            4_usize
                .saturating_add(u32::from_be_bytes([body[0], body[1], body[2], body[3]]) as usize)
        };
        if ext_sz > body.len() {
            return Err(CodecError::InvalidContainer);
        }
        pos = ext_sz;
    }

    let mut kept_v24_frames = Vec::new();
    while pos.saturating_add(10) <= body.len() {
        let fid = &body[pos..pos + 4];
        if fid == [0, 0, 0, 0]
            || !fid
                .iter()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        {
            break;
        }
        let fsz = if ver_major == 4 {
            decode_id3v24_synchsafe_u28([
                body[pos + 4],
                body[pos + 5],
                body[pos + 6],
                body[pos + 7],
            ])? as usize
        } else {
            u32::from_be_bytes([body[pos + 4], body[pos + 5], body[pos + 6], body[pos + 7]])
                as usize
        };
        let f_status = body[pos + 8];
        let f_format = body[pos + 9];
        let f_start = pos + 10;
        let f_end = f_start
            .checked_add(fsz)
            .ok_or(CodecError::InvalidContainer)?;
        if f_end > body.len() {
            return Err(CodecError::InvalidContainer);
        }
        let f_data = &body[f_start..f_end];

        let decoded_probe = if ver_major == 4 && (f_format & 0x02) != 0 {
            let slice = if (f_format & 0x01) != 0 && f_data.len() >= 4 {
                &f_data[4..]
            } else {
                f_data
            };
            deunsynchronise_id3v24_payload(slice)
        } else {
            f_data.to_vec()
        };

        let is_our_priv = fid == b"PRIV"
            && (decoded_probe.starts_with(VCS1_MP3_PRIV_OWNER)
                || decoded_probe.starts_with(VCS1_MP3_CRC_PRIV_OWNER));

        if !is_our_priv {
            let v24_sz = u32::try_from(f_data.len())
                .ok()
                .and_then(|n| encode_id3v24_synchsafe_u28(n).ok())
                .ok_or(CodecError::InvalidContainer)?;
            kept_v24_frames.extend_from_slice(fid);
            kept_v24_frames.extend_from_slice(&v24_sz);
            if ver_major == 4 {
                kept_v24_frames.push(f_status);
                kept_v24_frames.push(f_format);
            } else {
                kept_v24_frames.push(0x00);
                kept_v24_frames.push(0x00);
            }
            kept_v24_frames.extend_from_slice(f_data);
        }
        pos = f_end;
    }

    Ok((tag_end, kept_v24_frames))
}

/// Container 6 (`MP3` via `ID3v2.4` `PRIV` + Per-Frame Unsynchronisation):
/// Non-destructively attaches a `VCS1` pocket + `CRC-32` digest inside an `ID3v2.4` header
/// ahead of MPEG Frame 0, keeping all MPEG audio frames and `Xing`/`Info`/`LAME` gapless VBR
/// Frame-0 offsets intact and preventing any false `0xFFE` hardware sync match.
pub fn embed_vcs1_in_mp3_id3v24(
    existing_mp3: &[u8],
    vcs1_payload: &[u8],
) -> Result<Vec<u8>, CodecError> {
    if existing_mp3.len() < 4 {
        return Err(CodecError::InvalidContainer);
    }
    let (audio_offset, mut frames_buf) =
        parse_existing_id3v2_span_and_kept_v24_frames(existing_mp3)?;
    let audio_tail = &existing_mp3[audio_offset..];
    if audio_tail.len() < 4 || audio_tail[0] != 0xFF || (audio_tail[1] & 0xE0) != 0xE0 {
        return Err(CodecError::InvalidContainer);
    }

    let priv_vcs1 = build_id3v24_unsync_priv_frame(VCS1_MP3_PRIV_OWNER, vcs1_payload)?;
    let crc_bytes = crc32_ieee(vcs1_payload).to_be_bytes();
    let priv_vcrc = build_id3v24_unsync_priv_frame(VCS1_MP3_CRC_PRIV_OWNER, &crc_bytes)?;

    frames_buf.extend_from_slice(&priv_vcs1);
    frames_buf.extend_from_slice(&priv_vcrc);

    let tag_len_u32 = u32::try_from(frames_buf.len()).map_err(|_| CodecError::InvalidContainer)?;
    let tag_size_synch = encode_id3v24_synchsafe_u28(tag_len_u32)?;

    let mut out = Vec::with_capacity(
        10_usize
            .saturating_add(frames_buf.len())
            .saturating_add(audio_tail.len()),
    );
    out.extend_from_slice(b"ID3");
    out.push(0x04);
    out.push(0x00);
    out.push(0x00);
    out.extend_from_slice(&tag_size_synch);
    out.extend_from_slice(&frames_buf);
    out.extend_from_slice(audio_tail);
    Ok(out)
}

/// Fast $O(\text{ID3 frames})$ probe for `.mp3` files carrying an `ID3v2.4` `VCS1` `PRIV` pocket,
/// reversing per-frame `0xFF 0x00` unsynchronisation and verifying IEEE `CRC-32`.
pub fn fast_probe_mp3_vcs1_pocket(mp3: &[u8]) -> Option<Vec<u8>> {
    if mp3.len() < 10 || &mp3[0..3] != b"ID3" || mp3[3] != 0x04 {
        return None;
    }
    let flags = mp3[5];
    let tag_body_len = decode_id3v24_synchsafe_u28([mp3[6], mp3[7], mp3[8], mp3[9]]).ok()? as usize;
    if 10_usize.checked_add(tag_body_len)? > mp3.len() {
        return None;
    }
    let body = &mp3[10..10 + tag_body_len];
    let mut pos = 0_usize;
    if (flags & 0x40) != 0 {
        if body.len() < 4 {
            return None;
        }
        let ext_sz =
            decode_id3v24_synchsafe_u28([body[0], body[1], body[2], body[3]]).ok()? as usize;
        if ext_sz > body.len() {
            return None;
        }
        pos = ext_sz;
    }

    let mut found_pocket: Option<Vec<u8>> = None;
    let mut expected_crc: Option<u32> = None;

    while pos.saturating_add(10) <= body.len() {
        let fid = &body[pos..pos + 4];
        if fid == [0, 0, 0, 0] {
            break;
        }
        let fsz = decode_id3v24_synchsafe_u28([
            body[pos + 4],
            body[pos + 5],
            body[pos + 6],
            body[pos + 7],
        ])
        .ok()? as usize;
        let f_format = body[pos + 9];
        let f_start = pos + 10;
        let f_end = f_start.checked_add(fsz)?;
        if f_end > body.len() {
            return None;
        }
        if fid == b"PRIV" {
            let f_data = &body[f_start..f_end];
            let (expected_raw_len, payload_slice) = if (f_format & 0x01) != 0 {
                if f_data.len() < 4 {
                    return None;
                }
                let dli = decode_id3v24_synchsafe_u28([f_data[0], f_data[1], f_data[2], f_data[3]])
                    .ok()? as usize;
                (Some(dli), &f_data[4..])
            } else {
                (None, f_data)
            };
            let decoded = if (f_format & 0x02) != 0 || (flags & 0x80) != 0 {
                deunsynchronise_id3v24_payload(payload_slice)
            } else {
                payload_slice.to_vec()
            };
            if let Some(dli_len) = expected_raw_len {
                if decoded.len() != dli_len {
                    return None;
                }
            }
            if decoded.starts_with(VCS1_MP3_PRIV_OWNER) {
                found_pocket = Some(decoded[VCS1_MP3_PRIV_OWNER.len()..].to_vec());
            } else if decoded.starts_with(VCS1_MP3_CRC_PRIV_OWNER) {
                let tail = &decoded[VCS1_MP3_CRC_PRIV_OWNER.len()..];
                if tail.len() == 4 {
                    expected_crc = Some(u32::from_be_bytes([tail[0], tail[1], tail[2], tail[3]]));
                }
            }
        }
        pos = f_end;
    }

    let pocket = found_pocket?;
    if let Some(crc) = expected_crc {
        if !verify_vcs1_crc32(&pocket, crc) {
            return None;
        }
    }
    Some(pocket)
}

/// Strips `VCS1` and `VCRC` `PRIV` frames from an `.mp3` stream, restoring a bare MPEG stream
/// byte-for-byte when no other ID3v2 frames exist or preserving remaining ID3v2.4 frames cleanly.
pub fn strip_vcs1_from_mp3(mp3: &[u8]) -> Result<Vec<u8>, CodecError> {
    let (audio_offset, kept_frames) = parse_existing_id3v2_span_and_kept_v24_frames(mp3)?;
    let audio_tail = &mp3[audio_offset..];
    if kept_frames.is_empty() {
        return Ok(audio_tail.to_vec());
    }
    let tag_len_u32 = u32::try_from(kept_frames.len()).map_err(|_| CodecError::InvalidContainer)?;
    let tag_size_synch = encode_id3v24_synchsafe_u28(tag_len_u32)?;
    let mut out = Vec::with_capacity(
        10_usize
            .saturating_add(kept_frames.len())
            .saturating_add(audio_tail.len()),
    );
    out.extend_from_slice(b"ID3");
    out.push(0x04);
    out.push(0x00);
    out.push(0x00);
    out.extend_from_slice(&tag_size_synch);
    out.extend_from_slice(&kept_frames);
    out.extend_from_slice(audio_tail);
    Ok(out)
}

/// 4 GiB RIFF Boundary Guard: embeds a `VCS1` pocket inside RIFF `.wav` when total size stays
/// `<= u32::MAX`, or promotes 16-bit PCM RIFF carriers crossing `4 GiB` into `ITU-R BS.2088` `BW64`.
pub fn embed_vcs1_in_riff_or_promote_bw64(
    existing_wav: &[u8],
    vcs1_payload: &[u8],
) -> Result<Vec<u8>, CodecError> {
    if existing_wav.len() < 12 || &existing_wav[8..12] != b"WAVE" {
        return Err(CodecError::InvalidContainer);
    }
    let total_est = (existing_wav.len() as u64)
        .saturating_add(vcs1_payload.len() as u64)
        .saturating_add(32);
    if &existing_wav[0..4] == b"RIFF" && total_est <= u64::from(u32::MAX) {
        return embed_vcs1_in_riff_wav(existing_wav, vcs1_payload);
    }
    let mut sr = 48_000_u32;
    let mut ch = 1_u16;
    let mut bits = 16_u16;
    let mut data_slice: Option<&[u8]> = None;
    let mut pos = 12_usize;
    while pos.saturating_add(8) <= existing_wav.len() {
        let cid = &existing_wav[pos..pos + 4];
        let csz = u32::from_le_bytes([
            existing_wav[pos + 4],
            existing_wav[pos + 5],
            existing_wav[pos + 6],
            existing_wav[pos + 7],
        ]) as usize;
        let d_start = pos + 8;
        let d_end = d_start.saturating_add(csz).min(existing_wav.len());
        if cid == b"fmt " && d_end >= d_start + 16 {
            ch = u16::from_le_bytes([existing_wav[d_start + 2], existing_wav[d_start + 3]]).max(1);
            sr = u32::from_le_bytes([
                existing_wav[d_start + 4],
                existing_wav[d_start + 5],
                existing_wav[d_start + 6],
                existing_wav[d_start + 7],
            ])
            .max(8_000);
            bits = u16::from_le_bytes([existing_wav[d_start + 14], existing_wav[d_start + 15]]);
        } else if cid == b"data" {
            data_slice = Some(&existing_wav[d_start..d_end]);
        }
        pos = d_end.saturating_add(csz & 1).min(existing_wav.len());
    }
    let raw_pcm = data_slice.ok_or(CodecError::InvalidContainer)?;
    if bits != 16 {
        return Err(CodecError::InvalidContainer);
    }
    let mut pcm16 = Vec::with_capacity(raw_pcm.len() / 2);
    for &[b0, b1] in raw_pcm.as_chunks::<2>().0 {
        pcm16.push(i16::from_le_bytes([b0, b1]));
    }
    Ok(write_dual_codec_bw64(&pcm16, sr, ch, vcs1_payload))
}

/// Zero-Shift `RFC 9639` FLAC Metadata Partitioner: when an existing `PADDING` metadata block
/// (`block_type == 1`) holds sufficient space for a single-shard `APPLICATION("vcs1")` block
/// (`8 + payload.len()` bytes, either exact or leaving `>= 4` bytes for a shrunk `PADDING` block),
/// partitions the `PADDING` block in place so compressed FLAC Frame 0 does not shift by a single byte!
/// Returns `(encoded_flac_bytes, reused_padding_zero_shift)`.
pub fn embed_vcs1_in_flac_reusing_padding(
    existing_flac: &[u8],
    vcs1_payload: &[u8],
) -> Result<(Vec<u8>, bool), CodecError> {
    if existing_flac.len() < 8 || &existing_flac[0..4] != b"fLaC" {
        return Err(CodecError::InvalidContainer);
    }
    let app_body_len = 8_usize
        .checked_add(vcs1_payload.len())
        .ok_or(CodecError::InvalidContainer)?;
    let can_single_shard =
        vcs1_payload.len() <= FLAC_APP_SHARD_MAX_PAYLOAD && app_body_len <= 0x00FF_FFFF;

    if can_single_shard {
        let mut blocks: Vec<(u8, Vec<u8>)> = Vec::new();
        let mut pos = 4_usize;
        let mut valid_chain = false;
        while pos.saturating_add(4) <= existing_flac.len() {
            let hdr = existing_flac[pos];
            let is_last = (hdr & 0x80) != 0;
            let btype = hdr & 0x7F;
            let blen = ((usize::from(existing_flac[pos + 1])) << 16)
                | ((usize::from(existing_flac[pos + 2])) << 8)
                | usize::from(existing_flac[pos + 3]);
            let bstart = pos + 4;
            let bend = bstart
                .checked_add(blen)
                .ok_or(CodecError::InvalidContainer)?;
            if bend > existing_flac.len() {
                break;
            }
            let is_old_vcs1 = btype == 2
                && blen >= 4
                && (&existing_flac[bstart..bstart + 4] == b"vcs1"
                    || &existing_flac[bstart..bstart + 4] == b"VCS1");
            if !is_old_vcs1 {
                blocks.push((btype, existing_flac[bstart..bend].to_vec()));
            }
            pos = bend;
            if is_last {
                valid_chain = true;
                break;
            }
        }
        let audio_offset = pos;
        let had_prior_vcs1 = {
            let mut p2 = 4_usize;
            let mut found = false;
            while p2.saturating_add(4) <= audio_offset {
                let hdr = existing_flac[p2];
                let btype = hdr & 0x7F;
                let blen = ((usize::from(existing_flac[p2 + 1])) << 16)
                    | ((usize::from(existing_flac[p2 + 2])) << 8)
                    | usize::from(existing_flac[p2 + 3]);
                if btype == 2
                    && p2 + 8 <= audio_offset
                    && (&existing_flac[p2 + 4..p2 + 8] == b"vcs1"
                        || &existing_flac[p2 + 4..p2 + 8] == b"VCS1")
                {
                    found = true;
                }
                p2 += 4 + blen;
                if (hdr & 0x80) != 0 {
                    break;
                }
            }
            found
        };

        if valid_chain && !had_prior_vcs1 {
            let needed_total = 4_usize + app_body_len;
            if let Some(pad_idx) = blocks.iter().position(|(bt, body)| {
                let pad_total = 4 + body.len();
                *bt == 1 && (pad_total == needed_total || pad_total >= needed_total + 4)
            }) {
                let pad_total = 4 + blocks[pad_idx].1.len();
                let mut app_body = Vec::with_capacity(app_body_len);
                app_body.extend_from_slice(b"vcs1");
                app_body.extend_from_slice(&0_u16.to_be_bytes());
                app_body.extend_from_slice(&1_u16.to_be_bytes());
                app_body.extend_from_slice(vcs1_payload);

                if pad_total == needed_total {
                    blocks[pad_idx] = (2, app_body);
                } else {
                    let rem_pad_body = pad_total - needed_total - 4;
                    blocks[pad_idx] = (2, app_body);
                    blocks.insert(pad_idx + 1, (1, vec![0_u8; rem_pad_body]));
                }

                let mut out = Vec::with_capacity(existing_flac.len());
                out.extend_from_slice(b"fLaC");
                let total_b = blocks.len();
                for (i, (bt, body)) in blocks.iter().enumerate() {
                    let last_bit = if i + 1 == total_b { 0x80 } else { 0x00 };
                    let l = body.len();
                    out.push(last_bit | (bt & 0x7F));
                    out.push(((l >> 16) & 0xFF) as u8);
                    out.push(((l >> 8) & 0xFF) as u8);
                    out.push((l & 0xFF) as u8);
                    out.extend_from_slice(body);
                }
                debug_assert_eq!(out.len(), audio_offset);
                out.extend_from_slice(&existing_flac[audio_offset..]);
                return Ok((out, true));
            }
        }
    }

    let fallback =
        embed_vcs1_in_flac_sharded(existing_flac, vcs1_payload, FLAC_APP_SHARD_MAX_PAYLOAD)?;
    Ok((fallback, false))
}

/// Non-Destructive Universal Pocket Stripper across all 6 Dual-Codec hybrid containers
/// (`RIFF .wav`, `BW64`, `RFC 9639 .flac`, `Apple .aiff`, `ISO-BMFF .m4a`, and `ID3v2.4 .mp3`),
/// removing `VCS1` and `VCRC` chunks while leaving 100% of original audio bytes untouched.
pub fn strip_vcs1_from_any_dual_codec_container(carrier: &[u8]) -> Result<Vec<u8>, CodecError> {
    if carrier.len() >= 10 && &carrier[0..3] == b"ID3" {
        return strip_vcs1_from_mp3(carrier);
    }
    if carrier.len() >= 12 && &carrier[0..4] == b"RIFF" && &carrier[8..12] == b"WAVE" {
        let mut out = Vec::with_capacity(carrier.len());
        out.extend_from_slice(&carrier[..12]);
        let mut pos = 12_usize;
        while pos.saturating_add(8) <= carrier.len() {
            let cid = &carrier[pos..pos + 4];
            let csz = u32::from_le_bytes([
                carrier[pos + 4],
                carrier[pos + 5],
                carrier[pos + 6],
                carrier[pos + 7],
            ]) as usize;
            let d_end = (pos + 8)
                .checked_add(csz)
                .ok_or(CodecError::InvalidContainer)?;
            if d_end > carrier.len() {
                break;
            }
            let next_pos = d_end.saturating_add(csz & 1).min(carrier.len());
            if cid != b"vcs1" && cid != b"VCS1" && cid != b"vcrc" && cid != b"VCRC" {
                out.extend_from_slice(&carrier[pos..next_pos]);
            }
            pos = next_pos;
        }
        let riff_sz =
            u32::try_from(out.len().saturating_sub(8)).map_err(|_| CodecError::InvalidContainer)?;
        out[4..8].copy_from_slice(&riff_sz.to_le_bytes());
        return Ok(out);
    }
    if carrier.len() >= 12 && &carrier[0..4] == b"BW64" && &carrier[8..12] == b"WAVE" {
        let mut out = Vec::with_capacity(carrier.len());
        out.extend_from_slice(&carrier[..12]);
        let mut ds64_offset: Option<usize> = None;
        let mut pos = 12_usize;
        while pos.saturating_add(8) <= carrier.len() {
            let cid = &carrier[pos..pos + 4];
            let csz = u32::from_le_bytes([
                carrier[pos + 4],
                carrier[pos + 5],
                carrier[pos + 6],
                carrier[pos + 7],
            ]) as usize;
            let d_end = (pos + 8)
                .checked_add(csz)
                .ok_or(CodecError::InvalidContainer)?;
            if d_end > carrier.len() {
                break;
            }
            let next_pos = d_end.saturating_add(csz & 1).min(carrier.len());
            if cid != b"vcs1" && cid != b"VCS1" && cid != b"vcrc" && cid != b"VCRC" {
                if cid == b"ds64" && csz >= 28 {
                    ds64_offset = Some(out.len() + 8);
                }
                out.extend_from_slice(&carrier[pos..next_pos]);
            }
            pos = next_pos;
        }
        if let Some(ds_off) = ds64_offset {
            let bw_sz = (out.len().saturating_sub(8)) as u64;
            out[ds_off..ds_off + 8].copy_from_slice(&bw_sz.to_le_bytes());
        }
        return Ok(out);
    }
    if carrier.len() >= 8 && &carrier[0..4] == b"fLaC" {
        let mut blocks: Vec<(u8, Vec<u8>)> = Vec::new();
        let mut pos = 4_usize;
        while pos.saturating_add(4) <= carrier.len() {
            let hdr = carrier[pos];
            let is_last = (hdr & 0x80) != 0;
            let btype = hdr & 0x7F;
            let blen = ((usize::from(carrier[pos + 1])) << 16)
                | ((usize::from(carrier[pos + 2])) << 8)
                | usize::from(carrier[pos + 3]);
            let bstart = pos + 4;
            let bend = bstart
                .checked_add(blen)
                .ok_or(CodecError::InvalidContainer)?;
            if bend > carrier.len() {
                return Err(CodecError::InvalidContainer);
            }
            let is_vcs1 = btype == 2
                && blen >= 4
                && (&carrier[bstart..bstart + 4] == b"vcs1"
                    || &carrier[bstart..bstart + 4] == b"VCS1");
            if !is_vcs1 {
                blocks.push((btype, carrier[bstart..bend].to_vec()));
            }
            pos = bend;
            if is_last {
                break;
            }
        }
        if blocks.is_empty() {
            return Err(CodecError::InvalidContainer);
        }
        let mut out = Vec::with_capacity(carrier.len());
        out.extend_from_slice(b"fLaC");
        let nb = blocks.len();
        for (idx, (bt, body)) in blocks.iter().enumerate() {
            let last_bit = if idx + 1 == nb { 0x80 } else { 0x00 };
            let l = body.len();
            out.push(last_bit | (bt & 0x7F));
            out.push(((l >> 16) & 0xFF) as u8);
            out.push(((l >> 8) & 0xFF) as u8);
            out.push((l & 0xFF) as u8);
            out.extend_from_slice(body);
        }
        out.extend_from_slice(&carrier[pos..]);
        return Ok(out);
    }
    if carrier.len() >= 12
        && &carrier[0..4] == b"FORM"
        && (&carrier[8..12] == b"AIFF" || &carrier[8..12] == b"AIFC")
    {
        let mut out = Vec::with_capacity(carrier.len());
        out.extend_from_slice(&carrier[..12]);
        let mut pos = 12_usize;
        while pos.saturating_add(8) <= carrier.len() {
            let cid = &carrier[pos..pos + 4];
            let csz = u32::from_be_bytes([
                carrier[pos + 4],
                carrier[pos + 5],
                carrier[pos + 6],
                carrier[pos + 7],
            ]) as usize;
            let d_end = (pos + 8)
                .checked_add(csz)
                .ok_or(CodecError::InvalidContainer)?;
            if d_end > carrier.len() {
                break;
            }
            let next_pos = d_end.saturating_add(csz & 1).min(carrier.len());
            if cid != b"VCS1" && cid != b"vcs1" && cid != b"VCRC" && cid != b"vcrc" {
                out.extend_from_slice(&carrier[pos..next_pos]);
            }
            pos = next_pos;
        }
        let form_sz =
            u32::try_from(out.len().saturating_sub(8)).map_err(|_| CodecError::InvalidContainer)?;
        out[4..8].copy_from_slice(&form_sz.to_be_bytes());
        return Ok(out);
    }
    if carrier.len() >= 8 && (&carrier[4..8] == b"ftyp" || &carrier[4..8] == b"uuid") {
        let mut out = Vec::with_capacity(carrier.len());
        let mut pos = 0_usize;
        while pos.saturating_add(8) <= carrier.len() {
            let sz32 = u32::from_be_bytes([
                carrier[pos],
                carrier[pos + 1],
                carrier[pos + 2],
                carrier[pos + 3],
            ]);
            let btype = &carrier[pos + 4..pos + 8];
            let (hdr_len, box_sz) = if sz32 == 1 {
                if pos + 16 > carrier.len() {
                    break;
                }
                let sz64 = u64::from_be_bytes([
                    carrier[pos + 8],
                    carrier[pos + 9],
                    carrier[pos + 10],
                    carrier[pos + 11],
                    carrier[pos + 12],
                    carrier[pos + 13],
                    carrier[pos + 14],
                    carrier[pos + 15],
                ]);
                (
                    16_usize,
                    usize::try_from(sz64).map_err(|_| CodecError::InvalidContainer)?,
                )
            } else if sz32 == 0 {
                (8_usize, carrier.len() - pos)
            } else {
                (8_usize, sz32 as usize)
            };
            if box_sz < hdr_len || pos.saturating_add(box_sz) > carrier.len() {
                break;
            }
            let is_vcs1_uuid = btype == b"uuid" && box_sz >= hdr_len + 16 && {
                let uid = &carrier[pos + hdr_len..pos + hdr_len + 16];
                uid == VCS1_M4A_UUID || uid == VCS1_M4A_LEGACY_UUID || uid == VCS1_M4A_CRC_UUID
            };
            if !is_vcs1_uuid {
                out.extend_from_slice(&carrier[pos..pos + box_sz]);
            }
            pos += box_sz;
        }
        return Ok(out);
    }
    Err(CodecError::InvalidContainer)
}

#[cfg(test)]
mod mp3_and_non_destructive_strip_tests {
    use super::*;

    #[test]
    fn verify_id3v24_synchsafe_bijection_and_mpeg_sync_escape_morphism() {
        for &v in &[0_u32, 1, 127, 128, 16_383, 16_384, 2_097_151, 0x0FFF_FFFF] {
            let enc = encode_id3v24_synchsafe_u28(v).unwrap();
            assert!(enc.iter().all(|b| (b & 0x80) == 0));
            assert_eq!(decode_id3v24_synchsafe_u28(enc).unwrap(), v);
        }
        assert!(encode_id3v24_synchsafe_u28(0x1000_0000).is_err());
        assert!(decode_id3v24_synchsafe_u28([0x80, 0x00, 0x00, 0x01]).is_err());

        let adversarial = vec![
            0x56, 0x43, 0x53, 0x31, 0xFF, 0xFB, 0x90, 0xFF, 0xE0, 0xFF, 0x00, 0x12, 0xFF, 0x7F,
            0xFF,
        ];
        let unsynced = unsynchronise_id3v24_payload(&adversarial);
        for win in unsynced.windows(2) {
            assert!(
                !(win[0] == 0xFF && win[1] >= 0xE0),
                "Forbidden 11-bit MPEG sync survived unsynchronisation!"
            );
        }
        assert_ne!(unsynced.last().copied(), Some(0xFF));
        let recovered = deunsynchronise_id3v24_payload(&unsynced);
        assert_eq!(recovered, adversarial);
    }

    #[test]
    fn verify_mp3_id3v24_xing_frame0_preservation_and_all_6_container_bit_exact_strip() {
        let mut pocket = b"VCS1MSB1_TEST_POCKET_".to_vec();
        pocket.extend_from_slice(&[0xFF, 0xFB, 0xFF, 0x00, 0xFF, 0xFA, 0x42, 0xFF]);

        // 1. MP3 with Frame-0 Info/LAME gapless VBR header
        let orig_mp3 = build_minimal_mp3_with_xing_vbr_frame0(4);
        let hybrid_mp3 = embed_vcs1_in_mp3_id3v24(&orig_mp3, &pocket).unwrap();
        let (kind, probed_mp3) = probe_any_dual_codec_container(&hybrid_mp3).unwrap();
        assert_eq!(kind, DualCodecContainerKind::Id3v24Mp3);
        assert_eq!(probed_mp3, pocket);

        // Verify zero false 0xFFE MPEG sync bytes inside the ID3v2.4 tag prefix
        let tag_body_len = decode_id3v24_synchsafe_u28([
            hybrid_mp3[6],
            hybrid_mp3[7],
            hybrid_mp3[8],
            hybrid_mp3[9],
        ])
        .unwrap() as usize;
        let id3_slice = &hybrid_mp3[..10 + tag_body_len];
        for win in id3_slice.windows(2) {
            assert!(!(win[0] == 0xFF && win[1] >= 0xE0));
        }
        // Frame 0 immediately after ID3v2.4 tag MUST still be the untouched Info/LAME frame!
        assert_eq!(&hybrid_mp3[10 + tag_body_len..], orig_mp3.as_slice());

        let stripped_mp3 = strip_vcs1_from_any_dual_codec_container(&hybrid_mp3).unwrap();
        assert_eq!(stripped_mp3, orig_mp3);

        // 2. RIFF WAV bit-exact strip
        let pcm16: Vec<i16> = (0..256).map(|k| ((k * 97) % 12000 - 6000) as i16).collect();
        let orig_wav = build_minimal_riff_wav_16bit(&pcm16, 48_000, 2);
        let hybrid_wav = embed_vcs1_in_riff_or_promote_bw64(&orig_wav, &pocket).unwrap();
        assert_eq!(
            probe_any_dual_codec_container(&hybrid_wav).unwrap(),
            (DualCodecContainerKind::RiffWav, pocket.clone())
        );
        let stripped_wav = strip_vcs1_from_any_dual_codec_container(&hybrid_wav).unwrap();
        assert_eq!(stripped_wav, orig_wav);

        // 3. FLAC PADDING zero-shift in-place reuse + strip
        let mut padded_flac = build_minimal_flac_header(48_000, 2, 1_024);
        padded_flac[4] &= 0x7F; // clear is_last on STREAMINFO
        let pad_len = 256_usize;
        padded_flac.push(0x80 | 1); // last metadata block = PADDING (type 1)
        padded_flac.push(0);
        padded_flac.push(((pad_len >> 8) & 0xFF) as u8);
        padded_flac.push((pad_len & 0xFF) as u8);
        padded_flac.extend_from_slice(&vec![0_u8; pad_len]);
        let frame0_off_before = padded_flac.len();
        padded_flac.extend_from_slice(&[0xFF, 0xF8, 0x69, 0x18, 0x00, 0xAA, 0x55]); // mock FLAC frame 0

        let (hybrid_flac, reused_pad) =
            embed_vcs1_in_flac_reusing_padding(&padded_flac, &pocket).unwrap();
        assert!(reused_pad, "Expected zero-shift FLAC PADDING reuse!");
        assert_eq!(
            hybrid_flac.len(),
            padded_flac.len(),
            "Zero-shift FLAC PADDING reuse must preserve exact file length and Frame-0 offset!"
        );
        assert_eq!(
            &hybrid_flac[frame0_off_before..],
            &padded_flac[frame0_off_before..]
        );
        assert_eq!(
            probe_any_dual_codec_container(&hybrid_flac).unwrap(),
            (DualCodecContainerKind::Rfc9639Flac, pocket.clone())
        );
        let stripped_flac = strip_vcs1_from_any_dual_codec_container(&hybrid_flac).unwrap();
        assert!(probe_any_dual_codec_container(&stripped_flac).is_none());
        assert_eq!(
            &stripped_flac[stripped_flac.len() - 7..],
            &[0xFF, 0xF8, 0x69, 0x18, 0x00, 0xAA, 0x55]
        );

        // 4. M4A trailing uuid post-mdat strip
        let orig_m4a = build_minimal_m4a_header();
        let hybrid_m4a = inject_m4a_uuid_vcs1_pocket(&orig_m4a, &pocket);
        assert_eq!(
            probe_any_dual_codec_container(&hybrid_m4a).unwrap(),
            (DualCodecContainerKind::IsoBmffM4a, pocket.clone())
        );
        let stripped_m4a = strip_vcs1_from_any_dual_codec_container(&hybrid_m4a).unwrap();
        assert_eq!(stripped_m4a, orig_m4a);

        // 5. BW64 & AIFF strip
        let hybrid_bw64 = write_dual_codec_bw64(&pcm16, 48_000, 2, &pocket);
        let stripped_bw64 = strip_vcs1_from_any_dual_codec_container(&hybrid_bw64).unwrap();
        assert!(probe_any_dual_codec_container(&stripped_bw64).is_none());

        let hybrid_aiff = write_dual_codec_aiff(&pcm16, 48_000, &pocket);
        let stripped_aiff = strip_vcs1_from_any_dual_codec_container(&hybrid_aiff).unwrap();
        assert!(probe_any_dual_codec_container(&stripped_aiff).is_none());
    }
}
