// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

use std::convert::TryFrom;
use std::f64::consts::PI;

use crate::{
    AudioExportFormat, ByteSource, DEFAULT_TILE_SPAN_FLICKS, FLICKS_PER_SECOND, FrameRateSpec,
    HeadlessUiCommandRecorder, NativeVxPlayerApp, PlayerControlId, PlayerError, SpeakerLayout,
    VXS_MAGIC, VectorGestureEvent, VoiceRole, VxStagePlayer, export_theatrical_bwf_rf64_wav,
    write_vxs_container,
};

// ============================================================================
// SECTION 10: Multi-Format Audio Import & Spec-Compliant Multi-Format Export
//             (`WAV`, `MP3`, `FLAC`, `OGG`, `AIFF`, `BWF / RF64`, `.vxs`)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimpleImportedAudioSummary {
    pub is_vxs_container: bool,
    pub is_rf64_wav: bool,
    pub has_bext_broadcast_chunk: bool,
    pub has_vxd1_smart_wav: bool,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub total_frames: u64,
    pub vxs_tile_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SimpleImportedPcmClip {
    pub summary: SimpleImportedAudioSummary,
    pub interleaved_samples: Vec<f32>,
    pub cursor_frame: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SimpleImportedAsset {
    VxStageContainer(SimpleImportedAudioSummary),
    LinearWav(SimpleImportedPcmClip),
}

pub fn import_simple_audio_bytes(raw: &[u8]) -> Result<SimpleImportedAsset, PlayerError> {
    if raw.len() >= 44 && raw[0..8] == VXS_MAGIC {
        let probe = VxStagePlayer::open(raw.to_vec(), 48_000, SpeakerLayout::Vx5_1)?;
        let manifest = probe.manifest();
        return Ok(SimpleImportedAsset::VxStageContainer(
            SimpleImportedAudioSummary {
                is_vxs_container: true,
                is_rf64_wav: false,
                has_bext_broadcast_chunk: false,
                has_vxd1_smart_wav: false,
                sample_rate_hz: 48_000,
                channels: 6,
                bits_per_sample: 24,
                total_frames: manifest.duration_flicks / (FLICKS_PER_SECOND / 48_000),
                vxs_tile_count: manifest.tiles.len() as u32,
            },
        ));
    }

    if raw.len() < 44 {
        return Err(PlayerError::TruncatedInput);
    }
    let is_rf64 = match (&raw[0..4], &raw[8..12]) {
        (b"RIFF", b"WAVE") => false,
        (b"RF64", b"WAVE") => true,
        _ => return Err(PlayerError::BadMagic),
    };

    let mut pos: usize = 12;
    let mut ds64_data_bytes: Option<usize> = None;
    let mut format_tag: u16 = 0;
    let mut subformat_tag: u16 = 0;
    let mut channels: u16 = 0;
    let mut sample_rate_hz: u32 = 0;
    let mut bits_per_sample: u16 = 0;
    let mut has_bext = false;
    let mut has_vxd1 = false;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= raw.len() {
        let cid = &raw[pos..pos + 4];
        let csize_u32 =
            u32::from_le_bytes([raw[pos + 4], raw[pos + 5], raw[pos + 6], raw[pos + 7]]) as usize;
        let payload_start = pos + 8;

        match cid {
            b"ds64" => {
                let ds64_end = payload_start
                    .checked_add(28)
                    .ok_or(PlayerError::TruncatedInput)?;
                if csize_u32 < 28 || ds64_end > raw.len() {
                    return Err(PlayerError::TruncatedInput);
                }
                let d64 = u64::from_le_bytes([
                    raw[payload_start + 8],
                    raw[payload_start + 9],
                    raw[payload_start + 10],
                    raw[payload_start + 11],
                    raw[payload_start + 12],
                    raw[payload_start + 13],
                    raw[payload_start + 14],
                    raw[payload_start + 15],
                ]);
                ds64_data_bytes = usize::try_from(d64).ok();
            }
            b"bext" => has_bext = true,
            b"VXD1" => has_vxd1 = true,
            b"fmt " => {
                let fmt_end = payload_start
                    .checked_add(csize_u32)
                    .ok_or(PlayerError::TruncatedInput)?;
                if csize_u32 < 16 || fmt_end > raw.len() {
                    return Err(PlayerError::TruncatedInput);
                }
                let f = &raw[payload_start..fmt_end];
                format_tag = u16::from_le_bytes([f[0], f[1]]);
                channels = u16::from_le_bytes([f[2], f[3]]);
                sample_rate_hz = u32::from_le_bytes([f[4], f[5], f[6], f[7]]);
                bits_per_sample = u16::from_le_bytes([f[14], f[15]]);
                if format_tag == 0xFFFE && f.len() >= 26 {
                    subformat_tag = u16::from_le_bytes([f[24], f[25]]);
                }
            }
            b"data" => {
                let actual_len = if is_rf64 && csize_u32 == 0xFFFF_FFFF {
                    ds64_data_bytes.ok_or(PlayerError::TruncatedInput)?
                } else {
                    csize_u32
                };
                let end = payload_start
                    .checked_add(actual_len)
                    .ok_or(PlayerError::TruncatedInput)?;
                if end > raw.len() {
                    return Err(PlayerError::TruncatedInput);
                }
                data_slice = Some(&raw[payload_start..end]);
            }
            _ => {}
        }

        if is_rf64 && cid == b"data" && csize_u32 == 0xFFFF_FFFF {
            let actual_len = ds64_data_bytes.ok_or(PlayerError::TruncatedInput)?;
            let pad = actual_len % 2;
            pos = payload_start
                .checked_add(actual_len)
                .and_then(|v| v.checked_add(pad))
                .ok_or(PlayerError::TruncatedInput)?;
        } else {
            let pad = csize_u32 % 2;
            pos = payload_start
                .checked_add(csize_u32)
                .and_then(|v| v.checked_add(pad))
                .ok_or(PlayerError::TruncatedInput)?;
        }
    }

    let pcm_bytes = data_slice.ok_or(PlayerError::TruncatedInput)?;
    if channels == 0 || channels > 16 || sample_rate_hz == 0 {
        return Err(PlayerError::LimitExceeded(
            "unsupported WAV channel count or sample rate",
        ));
    }
    let eff_tag = if format_tag == 0xFFFE {
        subformat_tag
    } else {
        format_tag
    };
    let bytes_per_sample = (bits_per_sample / 8) as usize;
    if bytes_per_sample == 0 {
        return Err(PlayerError::LimitExceeded("unsupported WAV bit depth"));
    }
    let frame_stride = (channels as usize) * bytes_per_sample;
    let total_frames = pcm_bytes.len() / frame_stride;
    if total_frames > 16_000_000 {
        return Err(PlayerError::LimitExceeded(
            "imported WAV frame count exceeds player cap",
        ));
    }

    let mut samples = Vec::with_capacity(total_frames * (channels as usize));
    match (eff_tag, bits_per_sample) {
        (1, 16) => {
            for &chunk in pcm_bytes[..total_frames * frame_stride].as_chunks::<2>().0 {
                let s = i16::from_le_bytes(chunk);
                samples.push((s as f32) / 32_768.0);
            }
        }
        (1, 24) => {
            for &chunk in pcm_bytes[..total_frames * frame_stride].as_chunks::<3>().0 {
                let raw24 =
                    (chunk[0] as i32) | ((chunk[1] as i32) << 8) | ((chunk[2] as i32) << 16);
                let signed = if (raw24 & 0x0080_0000) != 0 {
                    raw24 | !0x00FF_FFFF
                } else {
                    raw24
                };
                samples.push((signed as f32) / 8_388_607.0);
            }
        }
        (1, 32) => {
            for &chunk in pcm_bytes[..total_frames * frame_stride].as_chunks::<4>().0 {
                let s = i32::from_le_bytes(chunk);
                samples.push((s as f32) / 2_147_483_647.0);
            }
        }
        (3, 32) => {
            for &chunk in pcm_bytes[..total_frames * frame_stride].as_chunks::<4>().0 {
                let v = f32::from_le_bytes(chunk);
                samples.push(if !v.is_finite() || f64::from(v).abs() < 1.0e-15 {
                    0.0
                } else {
                    v.clamp(-1.0, 1.0)
                });
            }
        }
        _ => return Err(PlayerError::LimitExceeded("unsupported WAV PCM subformat")),
    }

    let summary = SimpleImportedAudioSummary {
        is_vxs_container: false,
        is_rf64_wav: is_rf64,
        has_bext_broadcast_chunk: has_bext,
        has_vxd1_smart_wav: has_vxd1,
        sample_rate_hz,
        channels,
        bits_per_sample,
        total_frames: total_frames as u64,
        vxs_tile_count: 0,
    };

    Ok(SimpleImportedAsset::LinearWav(SimpleImportedPcmClip {
        summary,
        interleaved_samples: samples,
        cursor_frame: 0,
    }))
}

/// Encodes interleaved stereo `f32` frames (`[L0, R0, L1, R1, ...]`) into a 24-bit Linear PCM `.wav`.
pub fn encode_stereo_wav_24bit(
    interleaved_lr: &[f32],
    sample_rate_hz: u32,
    embed_vxd1_marker: bool,
) -> Vec<u8> {
    let frames = interleaved_lr.len() / 2;
    let pcm_bytes = (frames * 6) as u32;
    let pad = pcm_bytes % 2;
    let vxd1_extra: u32 = if embed_vxd1_marker { 24 } else { 0 };
    let riff_body = 36u32
        .saturating_add(pcm_bytes)
        .saturating_add(pad)
        .saturating_add(vxd1_extra);

    let safe_sr = sample_rate_hz.clamp(8_000, 384_000);
    let mut out = Vec::with_capacity((riff_body + 8) as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_body.to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&safe_sr.to_le_bytes());
    out.extend_from_slice(&(safe_sr.saturating_mul(6)).to_le_bytes());
    out.extend_from_slice(&6u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());

    if embed_vxd1_marker {
        out.extend_from_slice(b"VXD1");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(b"VX-MIRROR-65535\0");
    }

    out.extend_from_slice(b"data");
    out.extend_from_slice(&pcm_bytes.to_le_bytes());
    for &pair in interleaved_lr[..frames * 2].as_chunks::<2>().0 {
        for s in pair {
            let clean = if !s.is_finite() || f64::from(s).abs() < 1.0e-15 {
                0.0
            } else {
                s.clamp(-1.0, 1.0)
            };
            let q = (clean * 8_388_607.0).round() as i32;
            let le = q.to_le_bytes();
            out.extend_from_slice(&[le[0], le[1], le[2]]);
        }
    }
    if pad == 1 {
        out.push(0);
    }
    out
}

/// Encodes interleaved stereo `f32` frames into a 24-bit Apple / Studio `.aiff` (`FORM....AIFF`).
pub fn encode_stereo_aiff_24bit(interleaved_lr: &[f32], sample_rate_hz: u32) -> Vec<u8> {
    let frames = interleaved_lr.len() / 2;
    let ssnd_len = (8 + frames * 6) as u32;
    let pad = ssnd_len % 2;
    let form_body_len = 4 + (8 + 18) + (8 + ssnd_len + pad);

    let sr = sample_rate_hz.max(8_000) as f64;
    let exp = sr.log2().floor() as i32;
    let mant = ((sr / 2.0f64.powi(exp)) * ((1u64 << 63) as f64)).round() as u64;
    let exp_u16 = (16383 + exp) as u16;

    let mut out = Vec::with_capacity((8 + form_body_len) as usize);
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&form_body_len.to_be_bytes());
    out.extend_from_slice(b"AIFFCOMM");
    out.extend_from_slice(&18u32.to_be_bytes());
    out.extend_from_slice(&2i16.to_be_bytes());
    out.extend_from_slice(&(frames as u32).to_be_bytes());
    out.extend_from_slice(&24i16.to_be_bytes());
    out.extend_from_slice(&exp_u16.to_be_bytes());
    out.extend_from_slice(&mant.to_be_bytes());
    out.extend_from_slice(b"SSND");
    out.extend_from_slice(&ssnd_len.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());

    for &pair in interleaved_lr[..frames * 2].as_chunks::<2>().0 {
        for s in pair {
            let clean = if !s.is_finite() || f64::from(s).abs() < 1.0e-15 {
                0.0
            } else {
                s.clamp(-1.0, 1.0)
            };
            let q = (clean * 8_388_607.0).round() as i32;
            let be = q.to_be_bytes();
            out.extend_from_slice(&[be[1], be[2], be[3]]);
        }
    }
    if pad == 1 {
        out.push(0);
    }
    out
}

fn flac_crc8(data: &[u8]) -> u8 {
    let mut crc: u8 = 0;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            crc = if (crc & 0x80) != 0 {
                (crc << 1) ^ 0x07
            } else {
                crc << 1
            };
        }
    }
    crc
}

fn flac_crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if (crc & 0x8000) != 0 {
                (crc << 1) ^ 0x8005
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// Encodes a 32-bit FLAC frame index using full 1-to-6-byte RFC 9639 extended UTF-8 coding.
pub fn flac_utf8_index(n: u32) -> Vec<u8> {
    if n < 0x80 {
        vec![n as u8]
    } else if n < 0x800 {
        vec![(0xC0 | (n >> 6)) as u8, (0x80 | (n & 0x3F)) as u8]
    } else if n < 0x10_000 {
        vec![
            (0xE0 | (n >> 12)) as u8,
            (0x80 | ((n >> 6) & 0x3F)) as u8,
            (0x80 | (n & 0x3F)) as u8,
        ]
    } else if n < 0x20_0000 {
        vec![
            (0xF0 | (n >> 18)) as u8,
            (0x80 | ((n >> 12) & 0x3F)) as u8,
            (0x80 | ((n >> 6) & 0x3F)) as u8,
            (0x80 | (n & 0x3F)) as u8,
        ]
    } else if n < 0x400_0000 {
        vec![
            (0xF8 | (n >> 24)) as u8,
            (0x80 | ((n >> 18) & 0x3F)) as u8,
            (0x80 | ((n >> 12) & 0x3F)) as u8,
            (0x80 | ((n >> 6) & 0x3F)) as u8,
            (0x80 | (n & 0x3F)) as u8,
        ]
    } else {
        vec![
            (0xFC | (n >> 30)) as u8,
            (0x80 | ((n >> 24) & 0x3F)) as u8,
            (0x80 | ((n >> 18) & 0x3F)) as u8,
            (0x80 | ((n >> 12) & 0x3F)) as u8,
            (0x80 | ((n >> 6) & 0x3F)) as u8,
            (0x80 | (n & 0x3F)) as u8,
        ]
    }
}

fn build_flac_streaminfo_and_frames(
    interleaved_lr: &[f32],
    sample_rate_hz: u32,
    last_metadata_block: bool,
) -> (Vec<u8>, Vec<(Vec<u8>, u64)>) {
    let total_frames = interleaved_lr.len() / 2;
    let block_size: u16 = 1152;
    let mut si = Vec::with_capacity(38);
    si.push(if last_metadata_block { 0x80 } else { 0x00 });
    si.extend_from_slice(&[0x00, 0x00, 34]);
    si.extend_from_slice(&block_size.to_be_bytes());
    si.extend_from_slice(&block_size.to_be_bytes());
    si.extend_from_slice(&[0u8; 6]);
    let safe_sr = sample_rate_hz.clamp(8_000, 384_000);
    let val64: u64 = (((safe_sr as u64) & 0xFFFFF) << 44)
        | (1u64 << 41)
        | (15u64 << 36)
        | ((total_frames as u64) & 0xF_FFFF_FFFF);
    si.extend_from_slice(&val64.to_be_bytes());
    si.extend_from_slice(&[0u8; 16]);

    let sr_code: u8 = match safe_sr {
        44_100 => 0x09,
        96_000 => 0x0B,
        _ => 0x0A,
    };

    let mut packets = Vec::new();
    let mut pos = 0usize;
    let mut fnum = 0u32;
    while pos < total_frames {
        let cur = (total_frames - pos).min(block_size as usize);
        let mut pkt = Vec::with_capacity(16 + cur * 4);
        pkt.push(0xFF);
        pkt.push(0xF8);
        pkt.push((0x07 << 4) | sr_code);
        pkt.push((0x01 << 4) | (0x04 << 1));
        pkt.extend_from_slice(&flac_utf8_index(fnum));
        pkt.extend_from_slice(&((cur as u16) - 1).to_be_bytes());
        let c8 = flac_crc8(&pkt);
        pkt.push(c8);

        for ch in 0..2usize {
            pkt.push(0x02); // SUBFRAME_VERBATIM
            for i in 0..cur {
                let s = interleaved_lr[(pos + i) * 2 + ch];
                let clean_s = if s.is_finite() {
                    s.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let q = (clean_s * 32_767.0).round() as i16;
                pkt.extend_from_slice(&q.to_be_bytes());
            }
        }
        let c16 = flac_crc16(&pkt);
        pkt.extend_from_slice(&c16.to_be_bytes());
        pos += cur;
        fnum += 1;
        packets.push((pkt, pos as u64));
    }
    (si, packets)
}

/// Encodes interleaved stereo `f32` frames into a spec-compliant RFC 9639 Lossless `.flac` stream.
pub fn encode_stereo_flac_lossless(interleaved_lr: &[f32], sample_rate_hz: u32) -> Vec<u8> {
    let (si, frames) = build_flac_streaminfo_and_frames(interleaved_lr, sample_rate_hz, true);
    let total_bytes: usize = 4 + si.len() + frames.iter().map(|(p, _)| p.len()).sum::<usize>();
    let mut out = Vec::with_capacity(total_bytes);
    out.extend_from_slice(b"fLaC");
    out.extend_from_slice(&si);
    for (pkt, _) in frames {
        out.extend_from_slice(&pkt);
    }
    out
}

fn ogg_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0;
    for &b in data {
        crc ^= (b as u32) << 24;
        for _ in 0..8 {
            crc = if (crc & 0x8000_0000) != 0 {
                (crc << 1) ^ 0x04C1_1DB7
            } else {
                crc << 1
            };
        }
    }
    crc
}

fn build_ogg_page(header_type: u8, granule: u64, serial: u32, seq: u32, payload: &[u8]) -> Vec<u8> {
    let mut segs = Vec::with_capacity(payload.len() / 255 + 1);
    let mut rem = payload.len();
    while rem >= 255 {
        segs.push(255u8);
        rem -= 255;
    }
    segs.push(rem as u8);

    let mut page = Vec::with_capacity(27 + segs.len() + payload.len());
    page.extend_from_slice(b"OggS");
    page.push(0);
    page.push(header_type);
    page.extend_from_slice(&granule.to_le_bytes());
    page.extend_from_slice(&serial.to_le_bytes());
    page.extend_from_slice(&seq.to_le_bytes());
    page.extend_from_slice(&0u32.to_le_bytes());
    page.push(segs.len() as u8);
    page.extend_from_slice(&segs);
    page.extend_from_slice(payload);

    let crc = ogg_crc32(&page);
    page[22..26].copy_from_slice(&crc.to_le_bytes());
    page
}

/// Encodes interleaved stereo `f32` frames into a spec-compliant RFC 3533 / RFC 9639 `.ogg` audio file.
pub fn encode_stereo_ogg_lossless(interleaved_lr: &[f32], sample_rate_hz: u32) -> Vec<u8> {
    let (si, frames) = build_flac_streaminfo_and_frames(interleaved_lr, sample_rate_hz, false);
    let mut bos = Vec::with_capacity(13 + si.len());
    bos.extend_from_slice(b"\x7FFLAC\x01\x00\x00\x01fLaC");
    bos.extend_from_slice(&si);

    let vendor = b"VectraCraft VX Player";
    let vc_body_len = (4 + vendor.len() + 4) as u32;
    let mut vc_pkt = Vec::with_capacity(4 + vc_body_len as usize);
    vc_pkt.extend_from_slice(&[0x84, 0x00, 0x00, vc_body_len as u8]);
    vc_pkt.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    vc_pkt.extend_from_slice(vendor);
    vc_pkt.extend_from_slice(&0u32.to_le_bytes());

    let serial = 0x5658_3031u32;
    let mut out = Vec::new();
    out.extend_from_slice(&build_ogg_page(0x02, 0, serial, 0, &bos));
    out.extend_from_slice(&build_ogg_page(0x00, 0, serial, 1, &vc_pkt));
    let count = frames.len();
    for (idx, (pkt, end_sample)) in frames.into_iter().enumerate() {
        let htype = if idx + 1 == count { 0x04 } else { 0x00 };
        out.extend_from_slice(&build_ogg_page(
            htype,
            end_sample,
            serial,
            (idx + 2) as u32,
            &pkt,
        ));
    }
    out
}

struct Mp3BitWriter {
    bytes: Vec<u8>,
    acc: u8,
    bits: u8,
}

impl Mp3BitWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            acc: 0,
            bits: 0,
        }
    }

    fn write(&mut self, val: u32, nbits: u8) {
        for b in (0..nbits).rev() {
            let bit = ((val >> b) & 1) as u8;
            self.acc = (self.acc << 1) | bit;
            self.bits += 1;
            if self.bits == 8 {
                self.bytes.push(self.acc);
                self.acc = 0;
                self.bits = 0;
            }
        }
    }

    fn bit_len(&self) -> usize {
        self.bytes.len() * 8 + (self.bits as usize)
    }
}

/// Pure-Rust zero-dependency ISO/IEC 11172-3 MPEG-1 Layer III (`.mp3`, 320 kbps, 48 kHz Stereo)
/// encoder using 32-band PQMF analysis + 36-point MDCT + Huffman Table 1 quantization.
pub fn encode_stereo_mp3_320kbps_48khz(interleaved_lr: &[f32]) -> Vec<u8> {
    let total_frames = (interleaved_lr.len() / 2).max(1);
    let mp3_frames = total_frames.div_ceil(1152);

    let mut win36 = [0.0f64; 36];
    for (n, slot) in win36.iter_mut().enumerate() {
        *slot = (PI / 36.0 * ((n as f64) + 0.5)).sin();
    }
    let mut cos_mdct = [[0.0f64; 36]; 18];
    for (k, row) in cos_mdct.iter_mut().enumerate() {
        for (n, cell) in row.iter_mut().enumerate() {
            *cell = (PI / 72.0 * ((2 * n + 19) as f64) * ((2 * k + 1) as f64)).cos();
        }
    }
    let mut cos_pqmf = [[0.0f64; 64]; 32];
    for (sb, row) in cos_pqmf.iter_mut().enumerate() {
        for (k, cell) in row.iter_mut().enumerate() {
            *cell = (((2 * sb + 1) as f64) * ((k as f64) - 16.0) * PI / 64.0).cos();
        }
    }
    let mut proto = [0.0f64; 512];
    for (i, slot) in proto.iter_mut().enumerate() {
        let x = (i as isize) - 256;
        let sinc = if x == 0 {
            1.0
        } else {
            let xf = x as f64;
            (PI * xf / 32.0).sin() / (PI * xf)
        };
        let hann = 0.5 * (1.0 - (2.0 * PI * (i as f64) / 511.0).cos());
        let sgn = if ((i >> 6) & 1) != 0 { -1.0 } else { 1.0 };
        *slot = sgn * sinc * hann * 32.0;
    }

    let mut hist = [[0.0f64; 512]; 2];
    let mut prev_sb = [[0.0f64; 32 * 18]; 2];
    let mut out = Vec::with_capacity(mp3_frames * 960);

    for f in 0..mp3_frames {
        let mut g_writers = Vec::with_capacity(4);
        let mut g_gains = [190u32; 4];

        for gr in 0..2usize {
            let start_frame = f * 1152 + gr * 576;
            for ch in 0..2usize {
                let mut cur_sb = [0.0f64; 32 * 18];
                for t in 0..18usize {
                    hist[ch].copy_within(0..480, 32);
                    for (j, hslot) in hist[ch].iter_mut().enumerate().take(32) {
                        let f_idx = start_frame + t * 32 + (31 - j);
                        let s_idx = f_idx * 2 + ch;
                        let raw = interleaved_lr.get(s_idx).copied().unwrap_or(0.0);
                        *hslot = if raw.is_finite() {
                            f64::from(raw.clamp(-1.0, 1.0))
                        } else {
                            0.0
                        };
                    }
                    let mut y = [0.0f64; 64];
                    for (k, yslot) in y.iter_mut().enumerate() {
                        let mut acc = 0.0;
                        for j in 0..8usize {
                            let idx = k + 64 * j;
                            acc += hist[ch][idx] * proto[idx];
                        }
                        *yslot = acc;
                    }
                    for sb in 0..32usize {
                        let mut s_val = 0.0;
                        for k in 0..64usize {
                            s_val += cos_pqmf[sb][k] * y[k];
                        }
                        cur_sb[sb * 18 + t] = s_val;
                    }
                }

                let mut mdct = [0.0f64; 576];
                for sb in 0..32usize {
                    let base = sb * 18;
                    let mut blk = [0.0f64; 36];
                    for n in 0..18usize {
                        blk[n] = prev_sb[ch][base + n] * win36[n];
                        blk[18 + n] = cur_sb[base + n] * win36[18 + n];
                        prev_sb[ch][base + n] = cur_sb[base + n];
                    }
                    for k in 0..18usize {
                        let mut v = 0.0;
                        for n in 0..36usize {
                            v += blk[n] * cos_mdct[k][n];
                        }
                        if (sb & 1) != 0 && (k & 1) != 0 {
                            v = -v;
                        }
                        mdct[base + k] = v;
                    }
                }

                let mut peak = 1e-6f64;
                for &c in &mdct {
                    peak = peak.max(c.abs());
                }
                let gg = (210.0 + 4.0 * (peak * 0.14).log2())
                    .round()
                    .clamp(96.0, 250.0) as u32;
                let step = 2.0f64.powf(((gg as f64) - 210.0) / 4.0);

                let mut bw = Mp3BitWriter::new();
                for p in 0..288usize {
                    let c0 = mdct[2 * p];
                    let c1 = mdct[2 * p + 1];
                    let x: i8 = if c0.abs() >= step * 0.48 {
                        if c0 < 0.0 { -1 } else { 1 }
                    } else {
                        0
                    };
                    let y: i8 = if c1.abs() >= step * 0.48 {
                        if c1 < 0.0 { -1 } else { 1 }
                    } else {
                        0
                    };
                    match (x != 0, y != 0) {
                        (false, false) => bw.write(1, 1),
                        (true, false) => {
                            bw.write(0b01, 2);
                            bw.write(if x < 0 { 1 } else { 0 }, 1);
                        }
                        (false, true) => {
                            bw.write(0b001, 3);
                            bw.write(if y < 0 { 1 } else { 0 }, 1);
                        }
                        (true, true) => {
                            bw.write(0b000, 3);
                            bw.write(if x < 0 { 1 } else { 0 }, 1);
                            bw.write(if y < 0 { 1 } else { 0 }, 1);
                        }
                    }
                }
                g_gains[gr * 2 + ch] = gg;
                g_writers.push(bw);
            }
        }

        let mut si = Mp3BitWriter::new();
        si.write(0, 9);
        si.write(0, 3);
        si.write(0, 8);
        for g in 0..4usize {
            si.write(g_writers[g].bit_len() as u32, 12);
            si.write(288, 9);
            si.write(g_gains[g], 8);
            si.write(0, 4);
            si.write(0, 1);
            si.write(1, 5);
            si.write(1, 5);
            si.write(1, 5);
            si.write(7, 4);
            si.write(13, 3);
            si.write(0, 1);
            si.write(0, 1);
            si.write(0, 1);
        }

        let mut md = Mp3BitWriter::new();
        for w in &g_writers {
            for &byte_val in &w.bytes {
                md.write(byte_val as u32, 8);
            }
            if w.bits > 0 {
                md.write(w.acc as u32, w.bits);
            }
        }
        while md.bytes.len() < 924 {
            md.write(0, 8);
        }

        out.extend_from_slice(&[0xFF, 0xFB, 0xE4, 0x04]);
        for i in 0..32usize {
            out.push(*si.bytes.get(i).unwrap_or(&0));
        }
        out.extend_from_slice(&md.bytes[..924]);
    }
    out
}

/// Unified multi-format audio exporter dispatching `WAV`, `MP3`, `FLAC`, `OGG`, `AIFF`,
/// `Broadcast WAV / RF64`, and `.vxs` directly from `Media -> Export Audio As ▸`.
pub fn export_player_audio_in_format<S: ByteSource>(
    player: &mut VxStagePlayer<S>,
    format: AudioExportFormat,
    frames_to_export: u64,
) -> Result<Vec<u8>, PlayerError> {
    const MAX_EXPORT_FRAMES: u64 = 48_000 * 60 * 15; // 15-minute bounded studio export cap
    if frames_to_export > MAX_EXPORT_FRAMES {
        return Err(PlayerError::LimitExceeded("MAX_EXPORT_FRAMES"));
    }
    match format {
        AudioExportFormat::BroadcastWavRf64 => {
            let mut cur = std::io::Cursor::new(Vec::new());
            let umid = [0x56u8; 64];
            export_theatrical_bwf_rf64_wav(player, &mut cur, frames_to_export, &umid, false)?;
            Ok(cur.into_inner())
        }
        AudioExportFormat::VxStageVxs => {
            let secs = frames_to_export.max(48_000) / 48_000;
            let dur = secs
                .checked_mul(FLICKS_PER_SECOND)
                .ok_or(PlayerError::LimitExceeded("MAX_EXPORT_FRAMES"))?;
            write_vxs_container(dur, 24, 1, DEFAULT_TILE_SPAN_FLICKS, &[*b"en\0\0"], &[])
        }
        AudioExportFormat::Wav24Bit
        | AudioExportFormat::Mp3Layer3_320k
        | AudioExportFormat::FlacLossless
        | AudioExportFormat::OggLossless
        | AudioExportFormat::Aiff24Bit => {
            let prev_layout = player.speaker_layout();
            player.set_speaker_layout(SpeakerLayout::Stereo2_0);
            let sr = player.sample_rate_hz;
            let count = usize::try_from(frames_to_export)
                .ok()
                .and_then(|f| f.checked_mul(2))
                .ok_or(PlayerError::LimitExceeded("MAX_EXPORT_FRAMES"))?;
            let mut stereo = vec![0.0f32; count];
            player.render_interleaved_block(&mut stereo)?;
            player.set_speaker_layout(prev_layout);

            let encoded = match format {
                AudioExportFormat::Wav24Bit => encode_stereo_wav_24bit(&stereo, sr, false),
                AudioExportFormat::Mp3Layer3_320k => encode_stereo_mp3_320kbps_48khz(&stereo),
                AudioExportFormat::FlacLossless => encode_stereo_flac_lossless(&stereo, sr),
                AudioExportFormat::OggLossless => encode_stereo_ogg_lossless(&stereo, sr),
                AudioExportFormat::Aiff24Bit => encode_stereo_aiff_24bit(&stereo, sr),
                AudioExportFormat::BroadcastWavRf64 | AudioExportFormat::VxStageVxs => Vec::new(),
            };
            Ok(encoded)
        }
    }
}

// ============================================================================
// SELF-VERIFICATION ENTRY POINT
// ============================================================================

/// Builds a synthetic 4-hour (`1,440`-tile) `.vxs` test fixture for automated verification.
pub fn build_synthetic_vxs_test_fixture() -> Result<Vec<u8>, PlayerError> {
    let four_hours = 14_400 * FLICKS_PER_SECOND;
    let langs = [*b"en\0\0", *b"es\0\0", *b"ja\0\0"];
    let events = vec![
        VectorGestureEvent {
            onset_flicks: 0,
            duration_flicks: 2 * FLICKS_PER_SECOND,
            role: VoiceRole::MusicAndEffects,
            pitch_midi_start: 48.0,
            pitch_midi_end: 48.0,
            bezier_u1: 0.33,
            bezier_u2: 0.67,
            vibrato_depth_cents: 22.0,
            vibrato_rate_hz: 5.4,
            pick_impulse_gain: 0.35,
            coherent_sustain_gain: 0.30,
            body_breath_gain: 0.20,
            stage_pos: (-0.4, 0.9, 0.0),
        },
        VectorGestureEvent {
            onset_flicks: 0,
            duration_flicks: 2 * FLICKS_PER_SECOND,
            role: VoiceRole::SubBassLfe,
            pitch_midi_start: 27.0,
            pitch_midi_end: 24.0,
            bezier_u1: 0.25,
            bezier_u2: 0.75,
            vibrato_depth_cents: 0.0,
            vibrato_rate_hz: 0.0,
            pick_impulse_gain: 0.40,
            coherent_sustain_gain: 0.25,
            body_breath_gain: 0.0,
            stage_pos: (0.0, 1.0, 0.0),
        },
        VectorGestureEvent {
            onset_flicks: 0,
            duration_flicks: FLICKS_PER_SECOND,
            role: VoiceRole::Dialogue { language_slot: 0 },
            pitch_midi_start: 57.0,
            pitch_midi_end: 58.0,
            bezier_u1: 0.3,
            bezier_u2: 0.7,
            vibrato_depth_cents: 15.0,
            vibrato_rate_hz: 5.2,
            pick_impulse_gain: 0.28,
            coherent_sustain_gain: 0.22,
            body_breath_gain: 0.10,
            stage_pos: (0.0, 1.0, 0.0),
        },
        VectorGestureEvent {
            onset_flicks: 10_800 * FLICKS_PER_SECOND,
            duration_flicks: 2 * FLICKS_PER_SECOND,
            role: VoiceRole::MusicAndEffects,
            pitch_midi_start: 72.0,
            pitch_midi_end: 76.0,
            bezier_u1: 0.25,
            bezier_u2: 0.80,
            vibrato_depth_cents: 28.0,
            vibrato_rate_hz: 6.0,
            pick_impulse_gain: 0.45,
            coherent_sustain_gain: 0.35,
            body_breath_gain: 0.15,
            stage_pos: (0.5, 0.5, 0.85),
        },
    ];
    write_vxs_container(four_hours, 24, 1, DEFAULT_TILE_SPAN_FLICKS, &langs, &events)
}

pub fn run_unified_player_self_verification() -> Result<(), PlayerError> {
    for &rate in FrameRateSpec::ALL_KNOWN {
        let num_128 = (FLICKS_PER_SECOND as u128) * (rate.den as u128);
        assert_eq!(num_128 % (rate.num as u128), 0);
    }

    let vxs_bytes = build_synthetic_vxs_test_fixture()?;
    let player = VxStagePlayer::open(vxs_bytes, 48_000, SpeakerLayout::Vx5_1)?;
    let mut app = NativeVxPlayerApp::new_idle(player);

    // Clean idle startup: no media loaded, 6 classic VLC menus at top
    assert!(!app.media_loaded);
    assert!(app.active_media_title.is_none());
    assert_eq!(app.build_top_cascading_menubar().len(), 6);

    let mut recorder = HeadlessUiCommandRecorder::default();
    app.render_native_ui(&mut recorder);
    assert!(!app.theme.uses_backdrop_blur);
    assert!(!app.theme.header_emblem.backing_circle && !app.theme.header_emblem.bevel_ring);

    // Now open media and verify audio steps cleanly
    app.open_vxs_stream_title("Session_Track.vxs");
    app.handle_control_action(PlayerControlId::PlayPauseToggle)?;
    let mut audio_buf = vec![0.0f32; 256 * 6];
    app.step_audio_block(&mut audio_buf)?;
    assert!(audio_buf.iter().any(|&s| s.abs() > 1e-3));

    Ok(())
}

#[cfg(test)]
mod stage4_tests {
    use super::*;
    use crate::{
        DisplaySyncPlan, LtcBiphaseDecoder, LtcBiphaseEncoder, SmpteTimecode, SyncError,
        TimelineSpeedStrategy, TvRefreshCadence, VxStageSyncClock, eval_causal_bezier_y_at_u,
    };

    #[test]
    fn stage4_player_guards_hostile_wav_nan_pcm_zero_ltc_and_extreme_bezier()
    -> Result<(), PlayerError> {
        let mut hostile_wav = Vec::new();
        hostile_wav.extend_from_slice(b"RIFF");
        hostile_wav.extend_from_slice(&44u32.to_le_bytes());
        hostile_wav.extend_from_slice(b"WAVEfmt ");
        hostile_wav.extend_from_slice(&u32::MAX.to_le_bytes());
        hostile_wav.extend_from_slice(&[0u8; 32]);
        assert!(import_simple_audio_bytes(&hostile_wav).is_err());

        let hostile_pcm = [
            f32::NAN,
            f32::INFINITY,
            1.0e-20_f32,
            -1.0e-20_f32,
            0.25,
            -0.25,
        ];
        let wav_bytes = encode_stereo_wav_24bit(&hostile_pcm, 0, true);
        let imported = import_simple_audio_bytes(&wav_bytes)?;
        if let SimpleImportedAsset::LinearWav(clip) = imported {
            assert_eq!(clip.summary.sample_rate_hz, 8_000);
            assert!(clip.summary.has_vxd1_smart_wav);
            assert!(clip.interleaved_samples.iter().all(|s| s.is_finite()));
            assert_eq!(clip.interleaved_samples[0], 0.0);
            assert_eq!(clip.interleaved_samples[2], 0.0);
        } else {
            return Err(PlayerError::BadMagic);
        }
        let aiff_bytes = encode_stereo_aiff_24bit(&hostile_pcm, 0);
        assert!(aiff_bytes.starts_with(b"FORM"));
        let flac_bytes = encode_stereo_flac_lossless(&hostile_pcm, 0);
        assert!(flac_bytes.starts_with(b"fLaC"));
        let ogg_bytes = encode_stereo_ogg_lossless(&hostile_pcm, 384_000);
        assert!(ogg_bytes.starts_with(b"OggS"));

        let bez = eval_causal_bezier_y_at_u(0.5, 0.3, 1.0e308, 0.7, 1.0e308, 1.0e308, 1.0e308);
        assert!(bez.is_finite());

        let zero_den = FrameRateSpec {
            num: 24,
            den: 0,
            drop_frame: false,
            label: "zero-den",
        };
        let tc = SmpteTimecode::from_total_frames(0, FrameRateSpec::DCI_24)?;
        let mut enc = LtcBiphaseEncoder::new(8_000)?;
        let mut ltc_out = Vec::new();
        assert_eq!(
            enc.encode_frame(&tc, zero_den, &mut ltc_out),
            Err(SyncError::ZeroDenominator)
        );
        let mut dec = LtcBiphaseDecoder::new(384_000)?;
        let _ = dec.push_samples(&hostile_pcm);

        let plan = DisplaySyncPlan {
            cadence: TvRefreshCadence::ExactIntegerPulldown {
                repeats_per_frame: 1,
            },
            speed_strategy: TimelineSpeedStrategy::FrameForFramePull {
                num: u64::MAX,
                den: 1,
            },
            audio_delay_offset_flicks: 0,
        };
        assert!(VxStageSyncClock::new(u32::MAX, &plan).is_err());
        let mut clock = VxStageSyncClock::new(384_000, &plan)?;
        let st = clock.advance_audio_block(u64::MAX);
        assert!(st.timeline_velocity.is_finite());
        Ok(())
    }
}
