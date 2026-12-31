// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! RIFF-to-BW64 promotion, FLAC padding reuse, and universal non-destructive pocket stripping peeled from `containers.rs`.

use super::*;

/// 4 GiB RIFF Boundary Guard: embeds a `VCS1` pocket inside RIFF `.wav` when total size stays
/// `<= u32::MAX`, or promotes 16-bit PCM RIFF carriers crossing `4 GiB` into `ITU-R BS.2088` `BW64`.
pub fn embed_vcs1_in_riff_or_promote_bw64(
    existing_wav: &[u8],
    vcs1_payload: &[u8],
) -> Result<Vec<u8>, CodecError> {
    if existing_wav.len() < 12
        || (&existing_wav[0..4] != b"RIFF" && &existing_wav[0..4] != b"BW64")
        || &existing_wav[8..12] != b"WAVE"
    {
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
    let mut ds64_data_size: Option<u64> = None;
    let mut data_slice: Option<&[u8]> = None;
    let mut pos = 12_usize;
    while pos.saturating_add(8) <= existing_wav.len() {
        let cid = &existing_wav[pos..pos + 4];
        let sz32 = u32::from_le_bytes([
            existing_wav[pos + 4],
            existing_wav[pos + 5],
            existing_wav[pos + 6],
            existing_wav[pos + 7],
        ]);
        let csz: usize = if cid == b"data" && sz32 == 0xFFFF_FFFF {
            let resolved = ds64_data_size.ok_or(CodecError::InvalidContainer)?;
            usize::try_from(resolved).map_err(|_| CodecError::InvalidContainer)?
        } else {
            sz32 as usize
        };
        let d_start = pos + 8;
        let d_end = d_start
            .checked_add(csz)
            .ok_or(CodecError::InvalidContainer)?;
        if d_end > existing_wav.len() {
            break;
        }
        if cid == b"ds64" && csz >= 28 {
            ds64_data_size = Some(u64::from_le_bytes([
                existing_wav[d_start + 8],
                existing_wav[d_start + 9],
                existing_wav[d_start + 10],
                existing_wav[d_start + 11],
                existing_wav[d_start + 12],
                existing_wav[d_start + 13],
                existing_wav[d_start + 14],
                existing_wav[d_start + 15],
            ]));
        } else if cid == b"fmt " && d_end >= d_start + 16 {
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
                    || &existing_flac[bstart..bstart + 4] == b"VCS1"
                    || &existing_flac[bstart..bstart + 4] == b"vcrc"
                    || &existing_flac[bstart..bstart + 4] == b"VCRC");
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
                        || &existing_flac[p2 + 4..p2 + 8] == b"VCS1"
                        || &existing_flac[p2 + 4..p2 + 8] == b"vcrc"
                        || &existing_flac[p2 + 4..p2 + 8] == b"VCRC")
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
            let vcrc_total = 12_usize;
            let needed_total = 4_usize + app_body_len + vcrc_total;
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

                let mut vcrc_body = Vec::with_capacity(8);
                vcrc_body.extend_from_slice(b"vcrc");
                vcrc_body.extend_from_slice(&crc32_ieee(vcs1_payload).to_be_bytes());

                if pad_total == needed_total {
                    blocks[pad_idx] = (2, app_body);
                    blocks.insert(pad_idx + 1, (2, vcrc_body));
                } else {
                    let rem_pad_body = pad_total - needed_total - 4;
                    blocks[pad_idx] = (2, app_body);
                    blocks.insert(pad_idx + 1, (2, vcrc_body));
                    blocks.insert(pad_idx + 2, (1, vec![0_u8; rem_pad_body]));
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
        let mut ds64_data_size: Option<u64> = None;
        let mut pos = 12_usize;
        while pos.saturating_add(8) <= carrier.len() {
            let cid = &carrier[pos..pos + 4];
            let sz32 = u32::from_le_bytes([
                carrier[pos + 4],
                carrier[pos + 5],
                carrier[pos + 6],
                carrier[pos + 7],
            ]);
            let csz: usize = if cid == b"data" && sz32 == 0xFFFF_FFFF {
                let Some(resolved) = ds64_data_size else {
                    break;
                };
                match usize::try_from(resolved) {
                    Ok(v) => v,
                    Err(_) => break,
                }
            } else {
                sz32 as usize
            };
            let d_end = (pos + 8)
                .checked_add(csz)
                .ok_or(CodecError::InvalidContainer)?;
            if d_end > carrier.len() {
                break;
            }
            let next_pos = d_end.saturating_add(csz & 1).min(carrier.len());
            if cid == b"ds64" && csz >= 28 {
                let ds_body = &carrier[pos + 8..pos + 36];
                ds64_data_size = Some(u64::from_le_bytes([
                    ds_body[8],
                    ds_body[9],
                    ds_body[10],
                    ds_body[11],
                    ds_body[12],
                    ds_body[13],
                    ds_body[14],
                    ds_body[15],
                ]));
            }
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
                    || &carrier[bstart..bstart + 4] == b"VCS1"
                    || &carrier[bstart..bstart + 4] == b"vcrc"
                    || &carrier[bstart..bstart + 4] == b"VCRC");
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
