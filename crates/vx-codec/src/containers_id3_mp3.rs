// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Container 6 (`ID3v2.4` `.mp3`) Dual-Codec pocket codec peeled from `containers.rs`.

use super::{crc32_ieee, verify_vcs1_crc32, VCS1_MP3_CRC_PRIV_OWNER, VCS1_MP3_PRIV_OWNER};
use crate::stream_decoder::CodecError;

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

        let has_dli = ver_major == 4 && (f_format & 0x01) != 0;
        if has_dli && f_data.len() < 4 {
            return Err(CodecError::InvalidContainer);
        }
        let payload_slice = if has_dli { &f_data[4..] } else { f_data };
        let is_unsynced = (flags & 0x80) != 0 || (ver_major == 4 && (f_format & 0x02) != 0);
        let decoded_probe = if is_unsynced {
            deunsynchronise_id3v24_payload(payload_slice)
        } else {
            payload_slice.to_vec()
        };

        let is_our_priv = fid == b"PRIV"
            && (decoded_probe.starts_with(VCS1_MP3_PRIV_OWNER)
                || decoded_probe.starts_with(VCS1_MP3_CRC_PRIV_OWNER));

        if !is_our_priv {
            let kept_payload: &[u8] = if ver_major == 3 && (flags & 0x80) != 0 {
                decoded_probe.as_slice()
            } else {
                f_data
            };
            let v24_sz = u32::try_from(kept_payload.len())
                .ok()
                .and_then(|n| encode_id3v24_synchsafe_u28(n).ok())
                .ok_or(CodecError::InvalidContainer)?;
            kept_v24_frames.extend_from_slice(fid);
            kept_v24_frames.extend_from_slice(&v24_sz);
            if ver_major == 4 {
                let out_format = if (flags & 0x80) != 0 {
                    f_format | 0x02
                } else {
                    f_format
                };
                kept_v24_frames.push(f_status);
                kept_v24_frames.push(out_format);
            } else {
                kept_v24_frames.push(0x00);
                kept_v24_frames.push(0x00);
            }
            kept_v24_frames.extend_from_slice(kept_payload);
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
