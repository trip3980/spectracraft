// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Zero-handle PKZIP `.dslibrary` End-of-Central-Directory (`EOCD`) archive mount (`Law 47`).
//!
//! Indexes `STORE` (`method = 0`) PCM offsets for sub-range frame reads and `DEFLATE`
//! (`method = 8`) entries via pure-Rust `RFC 1951` RAM inflation while rejecting `.dsproduct`
//! DRM containers and retaining zero open operating-system file descriptors.

use super::*;

/// Mounts a PKZIP `.dslibrary` archive via $O(1)$ End-of-Central-Directory (`EOCD`) tail seek,
/// rejecting `.dsproduct` DRM containers, indexing `STORE` (`method = 0`) byte offsets for sub-range
/// frame reads, and indexing `DEFLATE` (`method = 8`) entries via pure-Rust `RFC 1951` RAM inflation.
pub fn mount_pkzip_dslibrary_zero_handle(
    archive_path: &Path,
) -> Result<Vec<VirtualZoneDescriptor>, DsPreflightError> {
    let lower_path = archive_path.to_string_lossy().to_ascii_lowercase();
    if lower_path.ends_with(".dsproduct") {
        return Err(DsPreflightError::EncryptedDsProductUnsupported(
            archive_path.display().to_string(),
        ));
    }

    let cd_records = {
        let mut file = File::open(archive_path).map_err(|err| {
            DsPreflightError::MissingReferencedAsset(format!("{}: {err}", archive_path.display()))
        })?;
        let file_len = file
            .metadata()
            .map_err(|err| {
                DsPreflightError::MalformedArchive(format!("{}: {err}", archive_path.display()))
            })?
            .len();
        if file_len < 22 {
            return Err(DsPreflightError::MalformedArchive(String::from(
                "Archive shorter than 22-byte PKZIP EOCD record",
            )));
        }
        let tail_len = file_len.min(65_558) as usize;
        file.seek(SeekFrom::Start(file_len - (tail_len as u64)))
            .map_err(|err| {
                DsPreflightError::MalformedArchive(format!("{}: {err}", archive_path.display()))
            })?;
        let mut tail = vec![0_u8; tail_len];
        file.read_exact(&mut tail).map_err(|err| {
            DsPreflightError::MalformedArchive(format!("{}: {err}", archive_path.display()))
        })?;

        let mut eocd_opt = None;
        for idx in (0..=tail.len().saturating_sub(22)).rev() {
            if &tail[idx..idx + 4] == b"PK\x05\x06" {
                let comment_len = u16::from_le_bytes([tail[idx + 20], tail[idx + 21]]) as usize;
                if idx + 22 + comment_len == tail.len() {
                    eocd_opt = Some(idx);
                    break;
                }
            }
        }
        let eocd = eocd_opt.ok_or_else(|| {
            DsPreflightError::MalformedArchive(String::from(
                "PKZIP End-of-Central-Directory (PK\\x05\\x06) signature missing",
            ))
        })?;

        let total_entries = u16::from_le_bytes([tail[eocd + 10], tail[eocd + 11]]) as usize;
        let cd_size = u32::from_le_bytes([
            tail[eocd + 12],
            tail[eocd + 13],
            tail[eocd + 14],
            tail[eocd + 15],
        ]) as usize;
        let cd_offset = u64::from(u32::from_le_bytes([
            tail[eocd + 16],
            tail[eocd + 17],
            tail[eocd + 18],
            tail[eocd + 19],
        ]));

        if cd_size > 64 * 1024 * 1024 || cd_offset.saturating_add(cd_size as u64) > file_len {
            return Err(DsPreflightError::MalformedArchive(String::from(
                "PKZIP Central Directory bounds exceed archive length or 64-MiB safety ceiling",
            )));
        }
        file.seek(SeekFrom::Start(cd_offset)).map_err(|err| {
            DsPreflightError::MalformedArchive(format!("{}: {err}", archive_path.display()))
        })?;
        let mut cd_buf = vec![0_u8; cd_size];
        file.read_exact(&mut cd_buf).map_err(|err| {
            DsPreflightError::MalformedArchive(format!("{}: {err}", archive_path.display()))
        })?;

        let mut parsed = Vec::new();
        let mut cursor = 0_usize;
        for _ in 0..total_entries {
            if cursor + 46 > cd_buf.len() || &cd_buf[cursor..cursor + 4] != b"PK\x01\x02" {
                return Err(DsPreflightError::MalformedArchive(String::from(
                    "Truncated or corrupt PKZIP Central Directory entry",
                )));
            }
            let flags = u16::from_le_bytes([cd_buf[cursor + 8], cd_buf[cursor + 9]]);
            if (flags & 1) != 0 {
                return Err(DsPreflightError::EncryptedDsProductUnsupported(
                    archive_path.display().to_string(),
                ));
            }
            let method = u16::from_le_bytes([cd_buf[cursor + 10], cd_buf[cursor + 11]]);
            let crc = u32::from_le_bytes([
                cd_buf[cursor + 16],
                cd_buf[cursor + 17],
                cd_buf[cursor + 18],
                cd_buf[cursor + 19],
            ]);
            let comp_sz = u32::from_le_bytes([
                cd_buf[cursor + 20],
                cd_buf[cursor + 21],
                cd_buf[cursor + 22],
                cd_buf[cursor + 23],
            ]);
            let uncomp_sz = u32::from_le_bytes([
                cd_buf[cursor + 24],
                cd_buf[cursor + 25],
                cd_buf[cursor + 26],
                cd_buf[cursor + 27],
            ]);
            let name_len = u16::from_le_bytes([cd_buf[cursor + 28], cd_buf[cursor + 29]]) as usize;
            let extra_len = u16::from_le_bytes([cd_buf[cursor + 30], cd_buf[cursor + 31]]) as usize;
            let cmt_len = u16::from_le_bytes([cd_buf[cursor + 32], cd_buf[cursor + 33]]) as usize;
            let local_off = u64::from(u32::from_le_bytes([
                cd_buf[cursor + 42],
                cd_buf[cursor + 43],
                cd_buf[cursor + 44],
                cd_buf[cursor + 45],
            ]));
            if cursor + 46 + name_len > cd_buf.len() {
                return Err(DsPreflightError::MalformedArchive(String::from(
                    "PKZIP Central Directory entry filename truncated",
                )));
            }
            let entry_name =
                String::from_utf8_lossy(&cd_buf[cursor + 46..cursor + 46 + name_len]).to_string();
            let entry_lower = entry_name.to_ascii_lowercase();
            if entry_lower.ends_with(".dsproduct") {
                return Err(DsPreflightError::EncryptedDsProductUnsupported(entry_name));
            }
            if entry_lower.ends_with(".wav") {
                file.seek(SeekFrom::Start(local_off)).map_err(|err| {
                    DsPreflightError::MalformedArchive(format!("{}: {err}", archive_path.display()))
                })?;
                let mut lfh = [0_u8; 30];
                file.read_exact(&mut lfh).map_err(|err| {
                    DsPreflightError::MalformedArchive(format!("{}: {err}", archive_path.display()))
                })?;
                if &lfh[0..4] != b"PK\x03\x04" {
                    return Err(DsPreflightError::MalformedArchive(String::from(
                        "PKZIP Local File Header signature PK\\x03\\x04 mismatch",
                    )));
                }
                let l_name = u64::from(u16::from_le_bytes([lfh[26], lfh[27]]));
                let l_extra = u64::from(u16::from_le_bytes([lfh[28], lfh[29]]));
                let payload_off = local_off + 30 + l_name + l_extra;
                parsed.push((entry_name, method, crc, comp_sz, uncomp_sz, payload_off));
            }
            cursor += 46 + name_len + extra_len + cmt_len;
        }
        parsed
    };

    let mut zones = Vec::with_capacity(cd_records.len());
    for (entry_name, method, crc, comp_sz, uncomp_sz, payload_off) in cd_records {
        let stem_for_note = Path::new(&entry_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&entry_name);
        let (midi_root, vel_lo, vel_hi) = infer_midi_key_and_velocity(stem_for_note);
        if method == 0 {
            if comp_sz != uncomp_sz {
                return Err(DsPreflightError::MalformedArchive(format!(
                    "STORE entry {entry_name} compressed_size ({comp_sz}) != uncompressed_size ({uncomp_sz})"
                )));
            }
            let geom = {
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
                let entry_len = u64::from(uncomp_sz);
                let entry_end = payload_off.checked_add(entry_len).ok_or_else(|| {
                    DsPreflightError::MalformedArchive(format!(
                        "STORE entry {entry_name} byte span overflow"
                    ))
                })?;
                if entry_end > file_len {
                    return Err(DsPreflightError::MalformedArchive(format!(
                        "STORE entry {entry_name} extends past archive file end"
                    )));
                }
                let prefix_len = 4096_usize.min(uncomp_sz as usize);
                let mut prefix = vec![0_u8; prefix_len];
                file.seek(SeekFrom::Start(payload_off)).map_err(|err| {
                    DsPreflightError::MalformedArchive(format!("{}: {err}", archive_path.display()))
                })?;
                file.read_exact(&mut prefix).map_err(|err| {
                    DsPreflightError::MalformedArchive(format!("{}: {err}", archive_path.display()))
                })?;
                if let Ok(mut g) = parse_wav_header_bytes(&prefix) {
                    let bpf = u64::from(g.channels) * (u64::from(g.bits_per_sample) / 8);
                    if let Some(raw_avail) =
                        entry_len.saturating_sub(g.data_offset).checked_div(bpf)
                    {
                        let max_avail = usize::try_from(raw_avail).unwrap_or(usize::MAX);
                        g.total_frames = g.total_frames.min(max_avail);
                    }
                    g
                } else {
                    if prefix.len() < 12 || &prefix[0..4] != b"RIFF" || &prefix[8..12] != b"WAVE" {
                        return Err(DsPreflightError::MalformedArchive(format!(
                            "{entry_name}: invalid RIFF WAVE header in STORE entry"
                        )));
                    }
                    let mut cursor = 12_u64;
                    let mut fmt_fields: Option<(u16, u16, u16, u32, u16)> = None;
                    let mut chunk_hdr = [0_u8; 8];
                    let mut found_geom = None;
                    while cursor.saturating_add(8) <= entry_len {
                        file.seek(SeekFrom::Start(payload_off + cursor))
                            .map_err(|err| {
                                DsPreflightError::MalformedArchive(format!("{entry_name}: {err}"))
                            })?;
                        file.read_exact(&mut chunk_hdr).map_err(|err| {
                            DsPreflightError::MalformedArchive(format!("{entry_name}: {err}"))
                        })?;
                        let cid = [chunk_hdr[0], chunk_hdr[1], chunk_hdr[2], chunk_hdr[3]];
                        let csz = u64::from(u32::from_le_bytes([
                            chunk_hdr[4],
                            chunk_hdr[5],
                            chunk_hdr[6],
                            chunk_hdr[7],
                        ]));
                        let body_off = cursor + 8;
                        if &cid == b"fmt " {
                            let read_len = (csz.min(48)) as usize;
                            if read_len < 16 || body_off.saturating_add(read_len as u64) > entry_len
                            {
                                return Err(DsPreflightError::MalformedArchive(format!(
                                    "{entry_name}: truncated fmt chunk"
                                )));
                            }
                            let mut fmt_buf = [0_u8; 48];
                            file.read_exact(&mut fmt_buf[..read_len]).map_err(|err| {
                                DsPreflightError::MalformedArchive(format!("{entry_name}: {err}"))
                            })?;
                            let format_tag = u16::from_le_bytes([fmt_buf[0], fmt_buf[1]]);
                            let channels = u16::from_le_bytes([fmt_buf[2], fmt_buf[3]]);
                            let sample_rate = u32::from_le_bytes([
                                fmt_buf[4], fmt_buf[5], fmt_buf[6], fmt_buf[7],
                            ]);
                            let bits_per_sample = u16::from_le_bytes([fmt_buf[14], fmt_buf[15]]);
                            let mut sub_format = format_tag;
                            if format_tag == 0xFFFE {
                                if csz < 40
                                    || read_len < 40
                                    || fmt_buf[26..40] != KSDATAFORMAT_SUBTYPE_TAIL
                                {
                                    return Err(DsPreflightError::MalformedArchive(format!(
                                        "{entry_name}: invalid WAVE_FORMAT_EXTENSIBLE header"
                                    )));
                                }
                                sub_format = u16::from_le_bytes([fmt_buf[24], fmt_buf[25]]);
                            }
                            if channels == 0
                                || sample_rate == 0
                                || !validate_pcm_or_float_subformat(sub_format, bits_per_sample)
                            {
                                return Err(DsPreflightError::MalformedArchive(format!(
                                    "{entry_name}: unsupported WAVE format"
                                )));
                            }
                            fmt_fields = Some((
                                format_tag,
                                sub_format,
                                channels,
                                sample_rate,
                                bits_per_sample,
                            ));
                        } else if &cid == b"data" {
                            let (format_tag, sub_format, channels, sample_rate, bits_per_sample) =
                                fmt_fields.ok_or_else(|| {
                                    DsPreflightError::MalformedArchive(format!(
                                        "{entry_name}: data chunk before fmt chunk"
                                    ))
                                })?;
                            let bpf = u64::from(channels) * (u64::from(bits_per_sample) / 8);
                            let avail_bytes = entry_len.saturating_sub(body_off).min(csz);
                            found_geom = Some(WavHeaderGeometry {
                                format_tag,
                                sub_format,
                                channels,
                                sample_rate,
                                bits_per_sample,
                                data_offset: body_off,
                                total_frames: usize::try_from(avail_bytes / bpf.max(1))
                                    .unwrap_or(usize::MAX),
                            });
                            break;
                        }
                        cursor = body_off.saturating_add(csz.saturating_add(csz & 1));
                    }
                    found_geom.ok_or_else(|| {
                        DsPreflightError::MalformedArchive(format!(
                            "{entry_name}: WAVE data chunk missing in STORE entry"
                        ))
                    })?
                }
            };
            let pcm_off = payload_off.checked_add(geom.data_offset).ok_or_else(|| {
                DsPreflightError::MalformedArchive(format!(
                    "STORE entry {entry_name} PCM offset overflow"
                ))
            })?;
            let zone_id = zones.len();
            zones.push(VirtualZoneDescriptor {
                zone_id,
                label: entry_name,
                midi_root,
                vel_lo,
                vel_hi,
                format_tag: geom.format_tag,
                sub_format: geom.sub_format,
                channels: geom.channels,
                sample_rate: geom.sample_rate,
                bits_per_sample: geom.bits_per_sample,
                total_frames: geom.total_frames,
                locator: ZoneStorageLocator::ZipArchiveStorePcm {
                    archive_path: archive_path.to_path_buf(),
                    pcm_data_offset_in_archive: pcm_off,
                },
            });
        } else if method == 8 {
            if (comp_sz as usize) > MAX_INFLATE_OUTPUT_BYTES {
                return Err(DsPreflightError::MalformedArchive(format!(
                    "DEFLATE entry {entry_name} compressed size exceeds 256-MiB safety ceiling"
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
                let comp_end = payload_off.checked_add(u64::from(comp_sz)).ok_or_else(|| {
                    DsPreflightError::MalformedArchive(format!(
                        "DEFLATE entry {entry_name} compressed byte span overflow"
                    ))
                })?;
                if comp_end > file_len {
                    return Err(DsPreflightError::MalformedArchive(format!(
                        "DEFLATE entry {entry_name} compressed span extends past archive file end"
                    )));
                }
                file.seek(SeekFrom::Start(payload_off)).map_err(|err| {
                    DsPreflightError::MalformedArchive(format!("{}: {err}", archive_path.display()))
                })?;
                let mut comp = vec![0_u8; comp_sz as usize];
                file.read_exact(&mut comp).map_err(|err| {
                    DsPreflightError::MalformedArchive(format!("{}: {err}", archive_path.display()))
                })?;
                inflate_rfc1951_raw_stream(&comp, uncomp_sz as usize)?
            };
            if crc32_ieee(&wav_bytes) != crc {
                return Err(DsPreflightError::MalformedArchive(format!(
                    "IEEE CRC-32 verification failed for DEFLATE entry {entry_name}"
                )));
            }
            let mut geom = parse_wav_header_bytes(&wav_bytes)?;
            let bpf = usize::from(geom.channels) * (usize::from(geom.bits_per_sample) / 8);
            if let Some(avail_frames) = wav_bytes
                .len()
                .saturating_sub(geom.data_offset as usize)
                .checked_div(bpf)
            {
                geom.total_frames = geom.total_frames.min(avail_frames);
            }
            let zone_id = zones.len();
            zones.push(VirtualZoneDescriptor {
                zone_id,
                label: entry_name,
                midi_root,
                vel_lo,
                vel_hi,
                format_tag: geom.format_tag,
                sub_format: geom.sub_format,
                channels: geom.channels,
                sample_rate: geom.sample_rate,
                bits_per_sample: geom.bits_per_sample,
                total_frames: geom.total_frames,
                locator: ZoneStorageLocator::ZipArchiveDeflateEntry {
                    archive_path: archive_path.to_path_buf(),
                    payload_offset_in_archive: payload_off,
                    compressed_size: comp_sz,
                    uncompressed_size: uncomp_sz,
                    expected_crc32: crc,
                },
            });
        } else {
            return Err(DsPreflightError::MalformedArchive(format!(
                "Unsupported PKZIP compression method {method} on entry {entry_name}"
            )));
        }
    }

    Ok(zones)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::containers::build_minimal_riff_wav_16bit;

    #[test]
    fn pkzip_dslibrary_mount_infers_midi_root_from_wav_stem_and_checks_store_size_parity() {
        let wav_bytes = build_minimal_riff_wav_16bit(&[0_i16; 64], 48_000, 1);
        let mut zip_bytes =
            build_mixed_pkzip_dslibrary(&[("Samples/Piano_pp_A5.wav", &wav_bytes, false)]);
        let tmp_dir = std::env::temp_dir();
        let tmp_ok = tmp_dir.join("vc_pkzip_mount_piano_pp_a5_test.dslibrary");
        std::fs::write(&tmp_ok, &zip_bytes).expect("write temp dslibrary");
        let zones = mount_pkzip_dslibrary_zero_handle(&tmp_ok).expect("mount valid dslibrary");
        let _ = std::fs::remove_file(&tmp_ok);
        assert_eq!(zones.len(), 1);
        assert_eq!(zones[0].midi_root, 81, "A5 must resolve to MIDI note 81");
        assert_eq!((zones[0].vel_lo, zones[0].vel_hi), (1, 45));

        // Corrupt Central Directory compressed_size on method-0 STORE entry so comp_sz != uncomp_sz
        if let Some(cd_pos) = zip_bytes.windows(4).position(|w| w == b"PK\x01\x02") {
            let bad_comp = (wav_bytes.len() as u32).saturating_sub(4);
            zip_bytes[cd_pos + 20..cd_pos + 24].copy_from_slice(&bad_comp.to_le_bytes());
        }
        let tmp_bad = tmp_dir.join("vc_pkzip_mount_bad_store_sz_test.dslibrary");
        std::fs::write(&tmp_bad, &zip_bytes).expect("write bad dslibrary");
        let res_bad = mount_pkzip_dslibrary_zero_handle(&tmp_bad);
        let _ = std::fs::remove_file(&tmp_bad);
        assert!(
            res_bad.is_err(),
            "STORE entry with mismatched compressed and uncompressed sizes must be rejected"
        );

        // Multi-byte UTF-8 stem where 2-byte 'é' straddles stem.len() - 4 ("Piano_C4_é123")
        let utf8_dir = tmp_dir.join("vc_loose_mount_utf8_boundary_test");
        let _ = std::fs::remove_dir_all(&utf8_dir);
        std::fs::create_dir_all(&utf8_dir).expect("create temp loose wav dir");
        let utf8_wav = utf8_dir.join("Piano_C4_\u{00e9}123.wav");
        std::fs::write(&utf8_wav, &wav_bytes).expect("write utf8 wav");
        let (loose_zones, _) =
            mount_loose_wav_folder_zero_handle(&utf8_dir).expect("mount multibyte utf8 wav stem");
        let _ = std::fs::remove_dir_all(&utf8_dir);
        assert_eq!(loose_zones.len(), 1);
    }
}
