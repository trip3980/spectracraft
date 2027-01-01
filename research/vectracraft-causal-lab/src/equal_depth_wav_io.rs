// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! RIFF / `WAVE_FORMAT_EXTENSIBLE` Universal Container Decoder & `24-Bit` TPDF Encoder (`Law 49`).
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`, zero external crates, zero non-test `unwrap`/`expect`)
//! decoding `16/24/32-bit` PCM, `32-bit` IEEE float, and `0xFFFE` `WAVE_FORMAT_EXTENSIBLE` streams
//! with regular-file verification and `256 MiB` bounded reads, plus `24-bit` TPDF-dithered stereo
//! `WAVE` and locked Two-Take A/B comparison encoding.

use std::f64::consts::PI;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use super::EqualDepthWaveImageResult;

pub const MAX_UNIVERSAL_WAV_FILE_BYTES: u64 = 256 * 1024 * 1024;
pub const MAX_STEREO_24BIT_WAV_FRAMES: usize = ((u32::MAX as usize) - 44) / 6;

/// Decoded multi-channel RIFF / `WAVE_FORMAT_EXTENSIBLE` audio container (`16/24/32-bit` PCM or `32-bit` float).
#[derive(Clone, Debug)]
pub struct UniversalWav {
    pub channels: usize,
    pub sample_rate: u32,
    pub bits_per_sample: u16,
    pub format_tag: u16,
    pub sub_format: u16,
    pub ch_data: Vec<Vec<f64>>,
}

/// Decodes in-memory RIFF `WAVE` bytes (`0x0001` PCM `16/24/32-bit`, `0x0003` IEEE `32-bit` float,
/// and `0xFFFE` `WAVE_FORMAT_EXTENSIBLE`) into a planar `UniversalWav`.
pub fn decode_universal_wav_bytes(
    bytes: &[u8],
    max_frames: Option<usize>,
) -> Result<UniversalWav, String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(String::from("Invalid RIFF WAVE magic header"));
    }
    let mut pos = 12_usize;
    let mut fmt_tag = 1_u16;
    let mut sub_fmt = 1_u16;
    let mut channels = 1_usize;
    let mut sample_rate = 44_100_u32;
    let mut bps = 16_u16;
    let mut found_fmt = false;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let cid = &bytes[pos..pos + 4];
        let csz = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(csz).min(bytes.len());
        let body = &bytes[body_start..body_end];
        if cid == b"fmt " && body.len() >= 16 {
            fmt_tag = u16::from_le_bytes([body[0], body[1]]);
            channels = usize::from(u16::from_le_bytes([body[2], body[3]]));
            sample_rate =
                u32::from_le_bytes([body[4], body[5], body[6], body[7]]).clamp(8_000, 384_000);
            bps = u16::from_le_bytes([body[14], body[15]]);
            sub_fmt = fmt_tag;
            if fmt_tag == 0xFFFE && body.len() >= 26 {
                sub_fmt = u16::from_le_bytes([body[24], body[25]]);
            }
            found_fmt = true;
        } else if cid == b"data" && data_slice.is_none() {
            data_slice = Some(body);
        }
        if found_fmt && data_slice.is_some() {
            break;
        }
        let padded_csz = csz.saturating_add(csz & 1);
        pos = body_start.saturating_add(padded_csz);
    }

    if !found_fmt {
        return Err(String::from("WAVE fmt chunk missing"));
    }
    if !(1..=64).contains(&channels) {
        return Err(format!("Unsupported WAVE channel count {channels}"));
    }
    if !matches!((sub_fmt, bps), (1, 16) | (1, 24) | (1, 32) | (3, 32)) {
        return Err(format!(
            "Unsupported WAVE sub_format=0x{sub_fmt:04X} bits_per_sample={bps}"
        ));
    }
    let raw_data = data_slice.ok_or_else(|| String::from("WAVE data chunk missing"))?;
    let bytes_per_smp = usize::from(bps / 8);
    let frame_sz = bytes_per_smp
        .checked_mul(channels)
        .filter(|&sz| sz > 0)
        .ok_or_else(|| String::from("WAVE frame size overflow"))?;
    let avail_frames = raw_data.len() / frame_sz;
    let n_frames = max_frames.map_or(avail_frames, |cap| avail_frames.min(cap));
    let mut ch_data = vec![Vec::with_capacity(n_frames); channels];

    for (ch_idx, ch_vec) in ch_data.iter_mut().enumerate().take(channels) {
        for frame_idx in 0..n_frames {
            let off = frame_idx * frame_sz + ch_idx * bytes_per_smp;
            let sample = match (sub_fmt, bps) {
                (1, 16) => {
                    let s = i16::from_le_bytes([raw_data[off], raw_data[off + 1]]);
                    f64::from(s) / 32_768.0
                }
                (1, 24) => {
                    let b0 = u32::from(raw_data[off]);
                    let b1 = u32::from(raw_data[off + 1]);
                    let b2 = u32::from(raw_data[off + 2]);
                    let mut iv = (b0 | (b1 << 8) | (b2 << 16)) as i32;
                    if (iv & 0x0080_0000) != 0 {
                        iv -= 0x0100_0000;
                    }
                    f64::from(iv) / 8_388_608.0
                }
                (1, 32) => {
                    let s = i32::from_le_bytes([
                        raw_data[off],
                        raw_data[off + 1],
                        raw_data[off + 2],
                        raw_data[off + 3],
                    ]);
                    f64::from(s) / 2_147_483_648.0
                }
                (3, 32) => {
                    let s = f32::from_le_bytes([
                        raw_data[off],
                        raw_data[off + 1],
                        raw_data[off + 2],
                        raw_data[off + 3],
                    ]);
                    if !s.is_finite() {
                        0.0
                    } else {
                        let v = f64::from(s);
                        if v.abs() < 1.0e-15 {
                            0.0
                        } else {
                            v.clamp(-1.0e4, 1.0e4)
                        }
                    }
                }
                _ => {
                    return Err(format!(
                        "Unsupported WAVE sub_format=0x{sub_fmt:04X} bits_per_sample={bps}"
                    ));
                }
            };
            ch_vec.push(sample);
        }
    }

    Ok(UniversalWav {
        channels,
        sample_rate,
        bits_per_sample: bps,
        format_tag: fmt_tag,
        sub_format: sub_fmt,
        ch_data,
    })
}

/// Reads a disk `.wav` file into a `UniversalWav` and closes the file descriptor immediately.
pub fn read_universal_wav(path: &Path, max_frames: Option<usize>) -> Result<UniversalWav, String> {
    let meta =
        std::fs::symlink_metadata(path).map_err(|err| format!("stat {}: {err}", path.display()))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(format!(
            "not a regular non-symlink file: {}",
            path.display()
        ));
    }
    if meta.len() > MAX_UNIVERSAL_WAV_FILE_BYTES {
        return Err(format!(
            "WAVE file exceeds 256 MiB safety cap ({} bytes)",
            meta.len()
        ));
    }
    let file = File::open(path).map_err(|err| format!("open {}: {err}", path.display()))?;
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_UNIVERSAL_WAV_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|err| format!("read {}: {err}", path.display()))?;
    if (bytes.len() as u64) > MAX_UNIVERSAL_WAV_FILE_BYTES {
        return Err(String::from("WAVE stream exceeded 256 MiB safety cap"));
    }
    decode_universal_wav_bytes(&bytes, max_frames)
}

/// Encodes TPDF-dithered `24-bit` (`8,388,607`-step) stereo PCM `WAVE` bytes in memory.
pub fn encode_stereo_24bit_tpdf_wav_bytes(left: &[f64], right: &[f64], sr: u32) -> Vec<u8> {
    let safe_sr = sr.clamp(8_000, 384_000);
    let frames = left.len().min(right.len()).min(MAX_STEREO_24BIT_WAV_FRAMES);
    let data_bytes = (frames * 6) as u32;
    let riff_size = 36_u32.saturating_add(data_bytes);
    let mut buf = Vec::with_capacity(44_usize.saturating_add(frames * 6));
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16_u32.to_le_bytes());
    buf.extend_from_slice(&1_u16.to_le_bytes());
    buf.extend_from_slice(&2_u16.to_le_bytes());
    buf.extend_from_slice(&safe_sr.to_le_bytes());
    buf.extend_from_slice(&(safe_sr.saturating_mul(6)).to_le_bytes());
    buf.extend_from_slice(&6_u16.to_le_bytes());
    buf.extend_from_slice(&24_u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    let mut dither_state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next_tpdf = || -> f64 {
        dither_state = dither_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let u1 = ((dither_state >> 32) as f64) / (u32::MAX as f64);
        dither_state = dither_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let u2 = ((dither_state >> 32) as f64) / (u32::MAX as f64);
        (u1 - u2) / 8_388_608.0
    };

    for idx in 0..frames {
        for &sample in &[left[idx], right[idx]] {
            let clean = if sample.is_finite() {
                sample.clamp(-2.0, 2.0)
            } else {
                0.0
            };
            let q24 = ((clean + next_tpdf()) * 8_388_607.0)
                .round()
                .clamp(-8_388_608.0, 8_388_607.0) as i32;
            let le = q24.to_le_bytes();
            buf.push(le[0]);
            buf.push(le[1]);
            buf.push(le[2]);
        }
    }
    buf
}

/// Writes TPDF-dithered `24-bit` stereo `WAVE` bytes atomically to `path` via temp-and-rename.
pub fn write_24bit_stereo_wav(
    path: &Path,
    left: &[f64],
    right: &[f64],
    sr: u32,
) -> Result<(), String> {
    let bytes = encode_stereo_24bit_tpdf_wav_bytes(left, right, sr);
    let tmp_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map_or_else(|| String::from(".vx_wav_tmp"), |n| format!(".{n}.vx_tmp"));
    let tmp_path = path.with_file_name(tmp_name);
    let write_res = (|| -> Result<(), String> {
        let mut file = File::create(&tmp_path)
            .map_err(|err| format!("create temp {}: {err}", tmp_path.display()))?;
        file.write_all(&bytes)
            .map_err(|err| format!("write temp {}: {err}", tmp_path.display()))?;
        file.sync_all()
            .map_err(|err| format!("sync temp {}: {err}", tmp_path.display()))?;
        std::fs::rename(&tmp_path, path)
            .map_err(|err| format!("rename {} -> {}: {err}", tmp_path.display(), path.display()))
    })();
    if write_res.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }
    write_res
}

/// Renders a strictly locked Two-Take Stereo `24-bit` A/B comparison `WAVE` byte buffer where
/// **Take 1 = Untouched Raw Audio** and **Take 2 = Equal-Depth `24-Bit` Re-Recorded Output**
/// aligned at identical playable onset time `n0 / sr` (linearly resampling Take 1 when `raw_wav`
/// and `rerecorded` sample rates differ).
pub fn build_locked_two_take_ab_wav_24bit(
    raw_wav: &UniversalWav,
    rerecorded: &EqualDepthWaveImageResult,
    note_duration_frames: Option<usize>,
    gap_frames: usize,
) -> Vec<u8> {
    let n0 = rerecorded.receipt.playable_onset_frame;
    let raw_total = if raw_wav.ch_data.is_empty() {
        0
    } else {
        raw_wav.ch_data.iter().map(Vec::len).min().unwrap_or(0)
    };
    let rec_total = if rerecorded.out_channels.is_empty() {
        0
    } else {
        rerecorded
            .out_channels
            .iter()
            .map(Vec::len)
            .min()
            .unwrap_or(0)
    };
    let safe_sr = rerecorded.sample_rate.clamp(8_000, 384_000);
    let raw_sr = raw_wav.sample_rate.clamp(8_000, 384_000);
    let sr_ratio = f64::from(raw_sr) / f64::from(safe_sr);
    let raw_equiv_total = if raw_sr == safe_sr {
        raw_total
    } else {
        ((raw_total as f64) / sr_ratio).floor() as usize
    };
    let avail = raw_equiv_total.min(rec_total).saturating_sub(n0);
    let take_frames = note_duration_frames.map_or(avail, |req| avail.min(req));
    let safe_gap_frames = gap_frames.min((safe_sr as usize).saturating_mul(10));
    let max_take = MAX_STEREO_24BIT_WAV_FRAMES.saturating_sub(safe_gap_frames) / 2;
    let take_frames = take_frames.min(max_take).min(16_777_216);
    let total_len = take_frames
        .saturating_mul(2)
        .saturating_add(safe_gap_frames)
        .min(33_554_432);
    let mut ab_l = vec![0.0_f64; total_len];
    let mut ab_r = vec![0.0_f64; total_len];
    let fade_len = ((0.030 * f64::from(safe_sr)) as usize)
        .min(take_frames / 4)
        .max(1);

    let sample_raw_ch = |ch: &[f64], out_idx: usize| -> f64 {
        if ch.is_empty() {
            return 0.0;
        }
        if raw_sr == safe_sr {
            let v = ch[out_idx.min(ch.len() - 1)];
            return if v.is_finite() {
                v.clamp(-1.0e4, 1.0e4)
            } else {
                0.0
            };
        }
        let pos = (out_idx as f64) * sr_ratio;
        let i0 = (pos.floor() as usize).min(ch.len() - 1);
        let i1 = (i0 + 1).min(ch.len() - 1);
        let frac = (pos - (i0 as f64)).clamp(0.0, 1.0);
        let v0 = if ch[i0].is_finite() {
            ch[i0].clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let v1 = if ch[i1].is_finite() {
            ch[i1].clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        v0 + frac * (v1 - v0)
    };

    for idx in 0..take_frames {
        let src = n0 + idx;
        let env = if idx + fade_len > take_frames {
            let rem = (take_frames - idx) as f64 / (fade_len as f64);
            0.5 * (1.0 - (PI * rem).cos())
        } else {
            1.0
        };
        let raw_l = sample_raw_ch(&raw_wav.ch_data[0], src);
        let raw_r = if raw_wav.channels > 1 && raw_wav.ch_data.len() > 1 {
            sample_raw_ch(&raw_wav.ch_data[1], src)
        } else {
            raw_l
        };
        ab_l[idx] = raw_l * env;
        ab_r[idx] = raw_r * env;

        let rec_l_val = rerecorded.out_channels[0][src];
        let rec_l = if rec_l_val.is_finite() {
            rec_l_val
        } else {
            0.0
        };
        let rec_r_val = if rerecorded.out_channels.len() > 1 {
            rerecorded.out_channels[1][src]
        } else {
            rec_l
        };
        let rec_r = if rec_r_val.is_finite() {
            rec_r_val
        } else {
            0.0
        };
        let t2 = take_frames
            .saturating_add(safe_gap_frames)
            .saturating_add(idx);
        if t2 < total_len {
            ab_l[t2] = rec_l * env;
            ab_r[t2] = rec_r * env;
        }
    }

    encode_stereo_24bit_tpdf_wav_bytes(&ab_l, &ab_r, safe_sr)
}
