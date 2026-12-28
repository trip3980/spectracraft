// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Transient zero-handle planar PCM range slicer and file-descriptor audit helpers (`Law 47`).
//!
//! Decodes exact `[frame_start .. frame_start + frame_count)` slices from loose `.wav` files,
//! PKZIP `STORE` PCM zones, and verified `RFC 1951 DEFLATE` archive entries while dropping all
//! operating-system file handles before returning.

use super::*;

/// Decodes interleaved PCM (`16/24/32-bit`) or IEEE Float (`32-bit`) bytes into planar `[ch][frame]`.
pub fn decode_interleaved_bytes_to_planar_f32(
    raw: &[u8],
    sub_format: u16,
    channels: u16,
    bits_per_sample: u16,
    frames: usize,
) -> Vec<Vec<f32>> {
    let ch_count = usize::from(channels);
    let bytes_per_sample = usize::from(bits_per_sample) / 8;
    let stride = ch_count * bytes_per_sample;
    if stride == 0 {
        return vec![Vec::new(); ch_count];
    }
    let mut planar = vec![vec![0.0_f32; frames]; ch_count];

    for (ch_idx, ch_buf) in planar.iter_mut().enumerate().take(ch_count) {
        for (frame_idx, dst_slot) in ch_buf.iter_mut().enumerate().take(frames) {
            let base = frame_idx * stride;
            if base + stride > raw.len() {
                break;
            }
            let off = base + ch_idx * bytes_per_sample;
            let sample = match (sub_format, bits_per_sample) {
                (1, 16) => {
                    let s = i16::from_le_bytes([raw[off], raw[off + 1]]);
                    f32::from(s) / 32_768.0
                }
                (1, 24) => {
                    let s = ((i32::from(raw[off + 2]) << 24)
                        | (i32::from(raw[off + 1]) << 16)
                        | (i32::from(raw[off]) << 8))
                        >> 8;
                    (s as f32) / 8_388_608.0
                }
                (1, 32) => {
                    let s =
                        i32::from_le_bytes([raw[off], raw[off + 1], raw[off + 2], raw[off + 3]]);
                    (f64::from(s) / 2_147_483_648.0) as f32
                }
                (3, 32) => f32::from_le_bytes([raw[off], raw[off + 1], raw[off + 2], raw[off + 3]]),
                _ => 0.0,
            };
            *dst_slot = if sample.is_finite() && sample.abs() >= 1.0e-15 {
                sample
            } else {
                0.0
            };
        }
    }
    planar
}

/// Reads an exact sub-range `[frame_start .. frame_start + frame_count)` from a virtual zone
/// locator and drops the operating-system file handle before returning (`0` retained handles).
pub fn transient_read_planar_frames(
    zone: &VirtualZoneDescriptor,
    frame_start: usize,
    frame_count: usize,
) -> Result<Vec<Vec<f32>>, DsPreflightError> {
    let avail = zone.total_frames.saturating_sub(frame_start);
    let frames = frame_count.min(avail);
    let stride = usize::from(zone.channels)
        .checked_mul(usize::from(zone.bits_per_sample) / 8)
        .ok_or_else(|| {
            DsPreflightError::MalformedArchive(String::from("WAVE frame byte stride overflow"))
        })?;
    if stride == 0 {
        return Err(DsPreflightError::MalformedArchive(String::from(
            "WAVE descriptor has zero frame byte stride",
        )));
    }
    let start_byte_rel = (frame_start as u64)
        .checked_mul(stride as u64)
        .ok_or_else(|| {
            DsPreflightError::MalformedArchive(String::from(
                "WAVE frame_start byte offset overflow",
            ))
        })?;
    let read_bytes_usize = frames.checked_mul(stride).ok_or_else(|| {
        DsPreflightError::MalformedArchive(String::from("WAVE frame slice byte count overflow"))
    })?;
    if read_bytes_usize > MAX_INFLATE_OUTPUT_BYTES {
        return Err(DsPreflightError::MalformedArchive(String::from(
            "WAVE transient frame slice exceeds 256-MiB single-read bound",
        )));
    }

    match &zone.locator {
        ZoneStorageLocator::LooseDiskFile {
            wav_path,
            pcm_data_offset,
        } => {
            let seek_off = pcm_data_offset.checked_add(start_byte_rel).ok_or_else(|| {
                DsPreflightError::MalformedArchive(String::from(
                    "WAVE loose file seek offset overflow",
                ))
            })?;
            let mut raw = vec![0_u8; read_bytes_usize];
            if !raw.is_empty() {
                let mut file = File::open(wav_path).map_err(|err| {
                    DsPreflightError::MissingReferencedAsset(format!(
                        "{}: {err}",
                        wav_path.display()
                    ))
                })?;
                file.seek(SeekFrom::Start(seek_off)).map_err(|err| {
                    DsPreflightError::MalformedArchive(format!("{}: {err}", wav_path.display()))
                })?;
                file.read_exact(&mut raw).map_err(|err| {
                    DsPreflightError::MalformedArchive(format!("{}: {err}", wav_path.display()))
                })?;
            }
            Ok(decode_interleaved_bytes_to_planar_f32(
                &raw,
                zone.sub_format,
                zone.channels,
                zone.bits_per_sample,
                frames,
            ))
        }
        ZoneStorageLocator::ZipArchiveStorePcm {
            archive_path,
            pcm_data_offset_in_archive,
        } => {
            let seek_off = pcm_data_offset_in_archive
                .checked_add(start_byte_rel)
                .ok_or_else(|| {
                    DsPreflightError::MalformedArchive(String::from(
                        "PKZIP STORE archive seek offset overflow",
                    ))
                })?;
            let mut raw = vec![0_u8; read_bytes_usize];
            if !raw.is_empty() {
                let mut file = File::open(archive_path).map_err(|err| {
                    DsPreflightError::MissingReferencedAsset(format!(
                        "{}: {err}",
                        archive_path.display()
                    ))
                })?;
                file.seek(SeekFrom::Start(seek_off)).map_err(|err| {
                    DsPreflightError::MalformedArchive(format!("{}: {err}", archive_path.display()))
                })?;
                file.read_exact(&mut raw).map_err(|err| {
                    DsPreflightError::MalformedArchive(format!("{}: {err}", archive_path.display()))
                })?;
            }
            Ok(decode_interleaved_bytes_to_planar_f32(
                &raw,
                zone.sub_format,
                zone.channels,
                zone.bits_per_sample,
                frames,
            ))
        }
        ZoneStorageLocator::ZipArchiveDeflateEntry {
            archive_path,
            payload_offset_in_archive,
            compressed_size,
            uncompressed_size,
            expected_crc32,
        } => {
            if (*compressed_size as usize) > MAX_INFLATE_OUTPUT_BYTES {
                return Err(DsPreflightError::MalformedArchive(String::from(
                    "DEFLATE compressed slice exceeds 256-MiB safety ceiling",
                )));
            }
            let wav_bytes = {
                let mut file = File::open(archive_path).map_err(|err| {
                    DsPreflightError::MissingReferencedAsset(format!(
                        "{}: {err}",
                        archive_path.display()
                    ))
                })?;
                let file_len = file
                    .metadata()
                    .map_err(|err| {
                        DsPreflightError::MalformedArchive(format!(
                            "{}: {err}",
                            archive_path.display()
                        ))
                    })?
                    .len();
                let comp_end = payload_offset_in_archive
                    .checked_add(u64::from(*compressed_size))
                    .ok_or_else(|| {
                        DsPreflightError::MalformedArchive(String::from(
                            "DEFLATE compressed range offset overflow",
                        ))
                    })?;
                if comp_end > file_len {
                    return Err(DsPreflightError::MalformedArchive(String::from(
                        "DEFLATE compressed range extends past archive file end",
                    )));
                }
                file.seek(SeekFrom::Start(*payload_offset_in_archive))
                    .map_err(|err| {
                        DsPreflightError::MalformedArchive(format!(
                            "{}: {err}",
                            archive_path.display()
                        ))
                    })?;
                let mut comp = vec![0_u8; *compressed_size as usize];
                file.read_exact(&mut comp).map_err(|err| {
                    DsPreflightError::MalformedArchive(format!("{}: {err}", archive_path.display()))
                })?;
                inflate_rfc1951_raw_stream(&comp, *uncompressed_size as usize)?
            };
            if crc32_ieee(&wav_bytes) != *expected_crc32 {
                return Err(DsPreflightError::MalformedArchive(format!(
                    "IEEE CRC-32 mismatch during DEFLATE range slice on {}",
                    zone.label
                )));
            }
            let geom = parse_wav_header_bytes(&wav_bytes)?;
            let start_rel_usize = usize::try_from(start_byte_rel).map_err(|_| {
                DsPreflightError::MalformedArchive(String::from(
                    "DEFLATE frame_start byte offset exceeds address space",
                ))
            })?;
            let data_off_usize = usize::try_from(geom.data_offset).map_err(|_| {
                DsPreflightError::MalformedArchive(String::from(
                    "DEFLATE data chunk offset exceeds address space",
                ))
            })?;
            let byte_off = data_off_usize.saturating_add(start_rel_usize);
            let byte_end = byte_off
                .saturating_add(read_bytes_usize)
                .min(wav_bytes.len());
            let slice = if byte_off <= byte_end {
                &wav_bytes[byte_off..byte_end]
            } else {
                &[]
            };
            Ok(decode_interleaved_bytes_to_planar_f32(
                slice,
                zone.sub_format,
                zone.channels,
                zone.bits_per_sample,
                frames,
            ))
        }
    }
}

/// Returns active process open file-descriptor count on Linux (`/proc/self/fd`), or `0` on hosts
/// without `/proc/self/fd`.
pub fn count_open_file_descriptors() -> usize {
    fs::read_dir("/proc/self/fd").map_or(0, Iterator::count)
}

#[cfg(test)]
mod adversarial_tests {
    use super::*;

    #[test]
    fn deflate_4gib_compressed_size_rejected_before_heap_allocation() {
        let mut archive = build_mixed_pkzip_dslibrary(&[("note_c4.wav", &[0_u8; 64], true)]);
        // Patch the Central Directory compressed_size (bytes +20..+24 after PK\x01\x02) to u32::MAX
        let cd_pos = archive
            .windows(4)
            .position(|w| w == b"PK\x01\x02")
            .expect("central dir signature");
        archive[cd_pos + 20..cd_pos + 24].copy_from_slice(&u32::MAX.to_le_bytes());

        let tmp_path = std::env::temp_dir().join("vc_codec_adv_deflate_4gib.dslibrary");
        fs::write(&tmp_path, &archive).expect("write crafted archive");
        let mount_res = mount_pkzip_dslibrary_zero_handle(&tmp_path);
        assert!(
            matches!(mount_res, Err(DsPreflightError::MalformedArchive(_))),
            "4-GiB compressed_size must be rejected before allocating comp buffer"
        );

        let fake_zone = VirtualZoneDescriptor {
            zone_id: 0,
            label: String::from("note_c4.wav"),
            midi_root: 60,
            vel_lo: 1,
            vel_hi: 127,
            format_tag: 1,
            sub_format: 1,
            channels: 2,
            sample_rate: 48_000,
            bits_per_sample: 16,
            total_frames: 64,
            locator: ZoneStorageLocator::ZipArchiveDeflateEntry {
                archive_path: tmp_path.clone(),
                payload_offset_in_archive: 41,
                compressed_size: u32::MAX,
                uncompressed_size: 64,
                expected_crc32: 0,
            },
        };
        let slice_res = transient_read_planar_frames(&fake_zone, 0, 16);
        let _ = fs::remove_file(&tmp_path);
        assert!(
            matches!(slice_res, Err(DsPreflightError::MalformedArchive(_))),
            "4-GiB ZipArchiveDeflateEntry compressed_size must be rejected before allocation"
        );
    }

    #[test]
    fn zero_stride_wave_descriptor_rejected_without_oom() {
        let empty = decode_interleaved_bytes_to_planar_f32(&[], 1, 2, 0, usize::MAX);
        assert_eq!(empty.len(), 2);
        assert!(empty.iter().all(Vec::is_empty));

        let bad_zone = VirtualZoneDescriptor {
            zone_id: 0,
            label: String::from("zero_stride.wav"),
            midi_root: 60,
            vel_lo: 1,
            vel_hi: 127,
            format_tag: 1,
            sub_format: 1,
            channels: 2,
            sample_rate: 48_000,
            bits_per_sample: 0,
            total_frames: usize::MAX,
            locator: ZoneStorageLocator::LooseDiskFile {
                wav_path: PathBuf::from("/nonexistent/zero_stride.wav"),
                pcm_data_offset: 44,
            },
        };
        assert!(matches!(
            transient_read_planar_frames(&bad_zone, 0, usize::MAX),
            Err(DsPreflightError::MalformedArchive(_))
        ));
    }
}
