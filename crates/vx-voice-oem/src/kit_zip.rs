//! Pure-Rust deterministic no-I/O `PKZIP` archive builder and IEEE 802.3 CRC-32 verifier
//! for the 13-entry `VX_Voice_Foundation_OEM_Starter_Kit_v3_2.zip` bundle.

use std::fs;
use std::path::Path;

use crate::foundation_lab::{
    EMBEDDED_LICENSE_COMMERCIAL, EMBEDDED_LICENSE_VCSAL_1_0, EMBEDDED_OEM_C99_HEADER,
    EMBEDDED_OEM_RUST_NO_STD_SOURCE, EMBEDDED_PERIPHERAL_NOTICE, EMBEDDED_PRIOR_ART_LEDGER,
    EMBEDDED_README_START_HERE, EMBEDDED_WHITEPAPER_V3_2,
};
use crate::media_stager::stage_kit_media_if_missing;

pub const VX_VOICE_OEM_KIT_ZIP_FILENAME: &str = "VX_Voice_Foundation_OEM_Starter_Kit_v3_2.zip";
pub const VX_VOICE_KIT_DEFAULT_ASSET_DIR: &str = "assets/vx_voice_foundation_oem_kit_v3_2";

pub const VX_VOICE_KIT_13_ARCHIVE_PATHS: [&str; 13] = [
    "vx_voice_foundation_oem_kit_v3_2/README_START_HERE.md",
    "vx_voice_foundation_oem_kit_v3_2/docs/VX_Voice_Whitepaper_And_Mathematical_Specification_v3_2.md",
    "vx_voice_foundation_oem_kit_v3_2/docs/PRIOR_ART_AND_INNOVATION_LEDGER.md",
    "vx_voice_foundation_oem_kit_v3_2/legal/LICENSE-VCSAL-1.0.md",
    "vx_voice_foundation_oem_kit_v3_2/legal/LICENSE-COMMERCIAL.md",
    "vx_voice_foundation_oem_kit_v3_2/legal/NON_SAFETY_OF_LIFE_PERIPHERAL_NOTICE.txt",
    "vx_voice_foundation_oem_kit_v3_2/include/vx_voice_oem.h",
    "vx_voice_foundation_oem_kit_v3_2/src/vx_voice_oem.rs",
    "vx_voice_foundation_oem_kit_v3_2/charts/VX_Voice_DollarBill_Comparison_Female.png",
    "vx_voice_foundation_oem_kit_v3_2/charts/VX_Voice_DollarBill_Comparison_Male.png",
    "vx_voice_foundation_oem_kit_v3_2/audio/VX_Voice_Test1_Male_Shipboard_1_StudioRef_2_NoisyRadio_3_Restored_24Bit.wav",
    "vx_voice_foundation_oem_kit_v3_2/audio/VX_Voice_Test2_Female_ATC_1_StudioRef_2_NoisyRadio_3_Restored_24Bit.wav",
    "vx_voice_foundation_oem_kit_v3_2/audio/VX_Voice_Test3_AlertChime_And_ShipboardBroadcast_1_Before_2_Restored_24Bit.wav",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VxKitArchiveEntry<'a> {
    pub relative_path: &'a str,
    pub payload: &'a [u8],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxKitZipError {
    EmptyArchive,
    EmptyEntryPath,
    UnsafeEntryPath,
    EntryTooLarge,
    MalformedZipHeader,
    Crc32Mismatch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VxVerifiedZipRecord {
    pub relative_path: String,
    pub payload_len: usize,
    pub crc32: u32,
}

/// Compute exact IEEE 802.3 CRC-32 (`0xEDB8_8320` reflected polynomial) with zero lookup tables or heap overhead.
pub fn vx_crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in bytes {
        crc ^= u32::from(b);
        let mut bit = 0;
        while bit < 8 {
            let mask = if (crc & 1) != 0 { 0xEDB8_8320 } else { 0 };
            crc = (crc >> 1) ^ mask;
            bit += 1;
        }
    }
    !crc
}

fn validate_safe_relative_zip_path(path: &str) -> Result<(), VxKitZipError> {
    if path.is_empty() {
        return Err(VxKitZipError::EmptyEntryPath);
    }
    if path.starts_with('/')
        || path.starts_with('\\')
        || path.contains('\\')
        || path.contains(':')
        || path.contains("..")
        || path.bytes().any(|b| b < 0x20 || b == 0x7F)
        || path.split('/').any(|seg| seg.is_empty() || seg == ".")
    {
        return Err(VxKitZipError::UnsafeEntryPath);
    }
    if path.len() > usize::from(u16::MAX) {
        return Err(VxKitZipError::EntryTooLarge);
    }
    Ok(())
}

#[inline]
fn push_u16_le(out: &mut Vec<u8>, val: u16) {
    out.extend_from_slice(&val.to_le_bytes());
}

#[inline]
fn push_u32_le(out: &mut Vec<u8>, val: u32) {
    out.extend_from_slice(&val.to_le_bytes());
}

/// Assemble a deterministic `PKZIP` (`STORE`, version `2.0`, fixed MS-DOS timestamp `2026-12-28 00:00:00`)
/// byte buffer in memory with zero filesystem I/O and zero external crates.
pub fn build_deterministic_pkzip(
    entries: &[VxKitArchiveEntry<'_>],
) -> Result<Vec<u8>, VxKitZipError> {
    if entries.is_empty() {
        return Err(VxKitZipError::EmptyArchive);
    }
    if entries.len() > usize::from(u16::MAX) {
        return Err(VxKitZipError::EntryTooLarge);
    }

    // Fixed MS-DOS date for 2026-12-28 ((2026 - 1980) << 9 | (12 << 5) | 28 = 0x5D9C), time 00:00:00.
    const FIXED_DOS_TIME: u16 = 0x0000;
    const FIXED_DOS_DATE: u16 = 0x5D9C;

    let mut total_est: usize = 22;
    for entry in entries {
        validate_safe_relative_zip_path(entry.relative_path)?;
        if entry.payload.len() > (u32::MAX as usize) / 2 {
            return Err(VxKitZipError::EntryTooLarge);
        }
        total_est = total_est
            .saturating_add(30 + 46)
            .saturating_add(entry.relative_path.len() * 2)
            .saturating_add(entry.payload.len());
    }

    let mut out = Vec::with_capacity(total_est);
    let mut local_offsets: Vec<(u32, u32)> = Vec::with_capacity(entries.len());

    for entry in entries {
        if out.len() > u32::MAX as usize {
            return Err(VxKitZipError::EntryTooLarge);
        }
        let local_offset = out.len() as u32;
        let crc = vx_crc32_ieee(entry.payload);
        let size_u32 = entry.payload.len() as u32;
        let name_bytes = entry.relative_path.as_bytes();
        let name_len = name_bytes.len() as u16;

        // Local file header (`0x04034b50`)
        push_u32_le(&mut out, 0x0403_4B50);
        push_u16_le(&mut out, 20); // Version needed to extract (2.0)
        push_u16_le(&mut out, 0x0800); // Bit 11 = UTF-8 filenames
        push_u16_le(&mut out, 0); // Method 0 = STORE
        push_u16_le(&mut out, FIXED_DOS_TIME);
        push_u16_le(&mut out, FIXED_DOS_DATE);
        push_u32_le(&mut out, crc);
        push_u32_le(&mut out, size_u32);
        push_u32_le(&mut out, size_u32);
        push_u16_le(&mut out, name_len);
        push_u16_le(&mut out, 0); // Extra field length
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(entry.payload);

        local_offsets.push((local_offset, crc));
    }

    if out.len() > u32::MAX as usize {
        return Err(VxKitZipError::EntryTooLarge);
    }
    let central_dir_offset = out.len() as u32;

    for (idx, entry) in entries.iter().enumerate() {
        let (local_offset, crc) = local_offsets[idx];
        let size_u32 = entry.payload.len() as u32;
        let name_bytes = entry.relative_path.as_bytes();
        let name_len = name_bytes.len() as u16;

        // Central directory file header (`0x02014b50`)
        push_u32_le(&mut out, 0x0201_4B50);
        push_u16_le(&mut out, 20); // Version made by
        push_u16_le(&mut out, 20); // Version needed
        push_u16_le(&mut out, 0x0800); // UTF-8 flag
        push_u16_le(&mut out, 0); // Method 0 = STORE
        push_u16_le(&mut out, FIXED_DOS_TIME);
        push_u16_le(&mut out, FIXED_DOS_DATE);
        push_u32_le(&mut out, crc);
        push_u32_le(&mut out, size_u32);
        push_u32_le(&mut out, size_u32);
        push_u16_le(&mut out, name_len);
        push_u16_le(&mut out, 0); // Extra length
        push_u16_le(&mut out, 0); // Comment length
        push_u16_le(&mut out, 0); // Disk number start
        push_u16_le(&mut out, 0); // Internal attributes
        push_u32_le(&mut out, 0); // External attributes
        push_u32_le(&mut out, local_offset);
        out.extend_from_slice(name_bytes);
    }

    let central_dir_bytes = (out.len() as u32).saturating_sub(central_dir_offset);
    let count_u16 = entries.len() as u16;

    // End of central directory record (`0x06054b50`)
    push_u32_le(&mut out, 0x0605_4B50);
    push_u16_le(&mut out, 0); // Number of this disk
    push_u16_le(&mut out, 0); // Disk where central directory starts
    push_u16_le(&mut out, count_u16);
    push_u16_le(&mut out, count_u16);
    push_u32_le(&mut out, central_dir_bytes);
    push_u32_le(&mut out, central_dir_offset);
    push_u16_le(&mut out, 0); // Archive comment length

    Ok(out)
}

/// Parse a `STORE` `PKZIP` archive and verify every local file header, central directory count,
/// and IEEE 802.3 `CRC-32` payload checksum without external crates.
pub fn parse_and_verify_pkzip_entries(
    zip_bytes: &[u8],
) -> Result<Vec<VxVerifiedZipRecord>, VxKitZipError> {
    if zip_bytes.len() < 22 {
        return Err(VxKitZipError::MalformedZipHeader);
    }
    let eocd_pos = zip_bytes.len() - 22;
    let eocd_sig = u32::from_le_bytes([
        zip_bytes[eocd_pos],
        zip_bytes[eocd_pos + 1],
        zip_bytes[eocd_pos + 2],
        zip_bytes[eocd_pos + 3],
    ]);
    if eocd_sig != 0x0605_4B50 {
        return Err(VxKitZipError::MalformedZipHeader);
    }
    let expected_entries = usize::from(u16::from_le_bytes([
        zip_bytes[eocd_pos + 10],
        zip_bytes[eocd_pos + 11],
    ]));
    let cd_offset = u32::from_le_bytes([
        zip_bytes[eocd_pos + 16],
        zip_bytes[eocd_pos + 17],
        zip_bytes[eocd_pos + 18],
        zip_bytes[eocd_pos + 19],
    ]) as usize;
    if cd_offset > eocd_pos {
        return Err(VxKitZipError::MalformedZipHeader);
    }

    let mut pos = 0_usize;
    let mut records = Vec::with_capacity(expected_entries);
    while pos < cd_offset {
        if pos + 30 > cd_offset {
            return Err(VxKitZipError::MalformedZipHeader);
        }
        let sig = u32::from_le_bytes([
            zip_bytes[pos],
            zip_bytes[pos + 1],
            zip_bytes[pos + 2],
            zip_bytes[pos + 3],
        ]);
        if sig != 0x0403_4B50 {
            return Err(VxKitZipError::MalformedZipHeader);
        }
        let method = u16::from_le_bytes([zip_bytes[pos + 8], zip_bytes[pos + 9]]);
        if method != 0 {
            return Err(VxKitZipError::MalformedZipHeader);
        }
        let expected_crc = u32::from_le_bytes([
            zip_bytes[pos + 14],
            zip_bytes[pos + 15],
            zip_bytes[pos + 16],
            zip_bytes[pos + 17],
        ]);
        let comp_size = u32::from_le_bytes([
            zip_bytes[pos + 18],
            zip_bytes[pos + 19],
            zip_bytes[pos + 20],
            zip_bytes[pos + 21],
        ]) as usize;
        let uncomp_size = u32::from_le_bytes([
            zip_bytes[pos + 22],
            zip_bytes[pos + 23],
            zip_bytes[pos + 24],
            zip_bytes[pos + 25],
        ]) as usize;
        if comp_size != uncomp_size {
            return Err(VxKitZipError::MalformedZipHeader);
        }
        let name_len = usize::from(u16::from_le_bytes([
            zip_bytes[pos + 26],
            zip_bytes[pos + 27],
        ]));
        let extra_len = usize::from(u16::from_le_bytes([
            zip_bytes[pos + 28],
            zip_bytes[pos + 29],
        ]));
        let name_start = pos
            .checked_add(30)
            .ok_or(VxKitZipError::MalformedZipHeader)?;
        let name_end = name_start
            .checked_add(name_len)
            .ok_or(VxKitZipError::MalformedZipHeader)?;
        let payload_start = name_end
            .checked_add(extra_len)
            .ok_or(VxKitZipError::MalformedZipHeader)?;
        let payload_end = payload_start
            .checked_add(comp_size)
            .ok_or(VxKitZipError::MalformedZipHeader)?;
        if payload_end > cd_offset {
            return Err(VxKitZipError::MalformedZipHeader);
        }
        let path_str = core::str::from_utf8(&zip_bytes[name_start..name_end])
            .map_err(|_| VxKitZipError::MalformedZipHeader)?;
        validate_safe_relative_zip_path(path_str)?;
        let payload = &zip_bytes[payload_start..payload_end];
        let actual_crc = vx_crc32_ieee(payload);
        if actual_crc != expected_crc {
            return Err(VxKitZipError::Crc32Mismatch);
        }
        records.push(VxVerifiedZipRecord {
            relative_path: path_str.to_string(),
            payload_len: payload.len(),
            crc32: actual_crc,
        });
        pos = payload_end;
    }

    if records.len() != expected_entries {
        return Err(VxKitZipError::MalformedZipHeader);
    }
    Ok(records)
}

/// Ensure all 5 media files exist under `kit_root` (synthesizing missing PNG charts or 24-bit WAV reels
/// deterministically if needed) and assemble the complete 13-entry `VX_Voice_Foundation_OEM_Starter_Kit_v3_2.zip` archive.
pub fn assemble_vx_voice_oem_starter_kit_zip(kit_root: &Path) -> Result<Vec<u8>, String> {
    stage_kit_media_if_missing(kit_root)?;

    let png_female = fs::read(
        kit_root
            .join("charts")
            .join("VX_Voice_DollarBill_Comparison_Female.png"),
    )
    .map_err(|err| format!("Failed reading Female Dollar-Bill PNG chart: {err}"))?;
    let png_male = fs::read(
        kit_root
            .join("charts")
            .join("VX_Voice_DollarBill_Comparison_Male.png"),
    )
    .map_err(|err| format!("Failed reading Male Dollar-Bill PNG chart: {err}"))?;
    let wav_test1 = fs::read(
        kit_root
            .join("audio")
            .join("VX_Voice_Test1_Male_Shipboard_1_StudioRef_2_NoisyRadio_3_Restored_24Bit.wav"),
    )
    .map_err(|err| format!("Failed reading Test 1 Male Shipboard 24-bit WAV reel: {err}"))?;
    let wav_test2 = fs::read(
        kit_root
            .join("audio")
            .join("VX_Voice_Test2_Female_ATC_1_StudioRef_2_NoisyRadio_3_Restored_24Bit.wav"),
    )
    .map_err(|err| format!("Failed reading Test 2 Female ATC 24-bit WAV reel: {err}"))?;
    let wav_test3 = fs::read(
        kit_root
            .join("audio")
            .join("VX_Voice_Test3_AlertChime_And_ShipboardBroadcast_1_Before_2_Restored_24Bit.wav"),
    )
    .map_err(|err| format!("Failed reading Test 3 SELCAL & Shipboard 24-bit WAV reel: {err}"))?;

    let entries: [VxKitArchiveEntry<'_>; 13] = [
        VxKitArchiveEntry {
            relative_path: VX_VOICE_KIT_13_ARCHIVE_PATHS[0],
            payload: EMBEDDED_README_START_HERE.as_bytes(),
        },
        VxKitArchiveEntry {
            relative_path: VX_VOICE_KIT_13_ARCHIVE_PATHS[1],
            payload: EMBEDDED_WHITEPAPER_V3_2.as_bytes(),
        },
        VxKitArchiveEntry {
            relative_path: VX_VOICE_KIT_13_ARCHIVE_PATHS[2],
            payload: EMBEDDED_PRIOR_ART_LEDGER.as_bytes(),
        },
        VxKitArchiveEntry {
            relative_path: VX_VOICE_KIT_13_ARCHIVE_PATHS[3],
            payload: EMBEDDED_LICENSE_VCSAL_1_0.as_bytes(),
        },
        VxKitArchiveEntry {
            relative_path: VX_VOICE_KIT_13_ARCHIVE_PATHS[4],
            payload: EMBEDDED_LICENSE_COMMERCIAL.as_bytes(),
        },
        VxKitArchiveEntry {
            relative_path: VX_VOICE_KIT_13_ARCHIVE_PATHS[5],
            payload: EMBEDDED_PERIPHERAL_NOTICE.as_bytes(),
        },
        VxKitArchiveEntry {
            relative_path: VX_VOICE_KIT_13_ARCHIVE_PATHS[6],
            payload: EMBEDDED_OEM_C99_HEADER.as_bytes(),
        },
        VxKitArchiveEntry {
            relative_path: VX_VOICE_KIT_13_ARCHIVE_PATHS[7],
            payload: EMBEDDED_OEM_RUST_NO_STD_SOURCE.as_bytes(),
        },
        VxKitArchiveEntry {
            relative_path: VX_VOICE_KIT_13_ARCHIVE_PATHS[8],
            payload: &png_female,
        },
        VxKitArchiveEntry {
            relative_path: VX_VOICE_KIT_13_ARCHIVE_PATHS[9],
            payload: &png_male,
        },
        VxKitArchiveEntry {
            relative_path: VX_VOICE_KIT_13_ARCHIVE_PATHS[10],
            payload: &wav_test1,
        },
        VxKitArchiveEntry {
            relative_path: VX_VOICE_KIT_13_ARCHIVE_PATHS[11],
            payload: &wav_test2,
        },
        VxKitArchiveEntry {
            relative_path: VX_VOICE_KIT_13_ARCHIVE_PATHS[12],
            payload: &wav_test3,
        },
    ];

    build_deterministic_pkzip(&entries)
        .map_err(|err| format!("Deterministic PKZIP assembly error: {err:?}"))
}
