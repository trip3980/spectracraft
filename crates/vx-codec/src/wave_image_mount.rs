// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Zero-Descriptor Virtual Mount and Pure-Rust `STORE` / `RFC 1951 DEFLATE` Range Slicer (`Law 47`).
//!
//! Indexes loose `.wav` folders and PKZIP `.dslibrary` archives in sub-millisecond wall-clock time
//! while retaining zero open operating-system file descriptors at rest and writing zero temporary
//! files to disk. Enforces clean-room creator DRM protection by refusing `.dsproduct` containers.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::containers::crc32_ieee;
use crate::sampler_bridge::DsPreflightError;

/// Parsed RIFF / `WAVE_FORMAT_EXTENSIBLE` header geometry recorded during a transient prefix scan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WavHeaderGeometry {
    pub format_tag: u16,
    pub sub_format: u16,
    pub channels: u16,
    pub sample_rate: u32,
    pub bits_per_sample: u16,
    pub data_offset: u64,
    pub total_frames: usize,
}

/// Read-only storage locator pointing to exact byte ranges inside a loose disk file or PKZIP archive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ZoneStorageLocator {
    LooseDiskFile {
        wav_path: PathBuf,
        pcm_data_offset: u64,
    },
    ZipArchiveStorePcm {
        archive_path: PathBuf,
        pcm_data_offset_in_archive: u64,
    },
    ZipArchiveDeflateEntry {
        archive_path: PathBuf,
        payload_offset_in_archive: u64,
        compressed_size: u32,
        uncompressed_size: u32,
        expected_crc32: u32,
    },
}

/// Lightweight virtual descriptor (~112 bytes) indexing a sample zone without holding file handles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VirtualZoneDescriptor {
    pub zone_id: usize,
    pub label: String,
    pub midi_root: u8,
    pub vel_lo: u8,
    pub vel_hi: u8,
    pub format_tag: u16,
    pub sub_format: u16,
    pub channels: u16,
    pub sample_rate: u32,
    pub bits_per_sample: u16,
    pub total_frames: usize,
    pub locator: ZoneStorageLocator,
}

/// Zero-handle virtual mount registry tracking mounted sample zones from folders and `.dslibrary` archives.
#[derive(Clone, Debug, Default)]
pub struct ZeroHandleVirtualMount {
    pub zones: Vec<VirtualZoneDescriptor>,
    pub total_header_bytes_scanned: u64,
}

impl ZeroHandleVirtualMount {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn descriptor_index_ram_bytes(&self) -> usize {
        self.zones.len() * std::mem::size_of::<VirtualZoneDescriptor>()
    }

    pub fn mount_folder(&mut self, dir: &Path) -> Result<usize, DsPreflightError> {
        let (mut discovered, scanned) = mount_loose_wav_folder_zero_handle(dir)?;
        let base_id = self.zones.len();
        for (offset, zone) in discovered.iter_mut().enumerate() {
            zone.zone_id = base_id + offset;
        }
        let added = discovered.len();
        self.zones.extend(discovered);
        self.total_header_bytes_scanned += scanned;
        Ok(added)
    }

    pub fn mount_pkzip_dslibrary(
        &mut self,
        archive_path: &Path,
    ) -> Result<usize, DsPreflightError> {
        let mut discovered = mount_pkzip_dslibrary_zero_handle(archive_path)?;
        let base_id = self.zones.len();
        for (offset, zone) in discovered.iter_mut().enumerate() {
            zone.zone_id = base_id + offset;
        }
        let added = discovered.len();
        self.zones.extend(discovered);
        Ok(added)
    }
}

const KSDATAFORMAT_SUBTYPE_TAIL: [u8; 14] = [
    0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

const MAX_INFLATE_OUTPUT_BYTES: usize = 256 * 1024 * 1024;

fn validate_pcm_or_float_subformat(sub_format: u16, bits_per_sample: u16) -> bool {
    matches!(
        (sub_format, bits_per_sample),
        (0x0001, 16) | (0x0001, 24) | (0x0001, 32) | (0x0003, 32)
    )
}

/// Parses a RIFF `WAVE` byte prefix (`0x0001` PCM `16/24/32-bit`, `0x0003` IEEE Float `32-bit`,
/// and `0xFFFE` `WAVE_FORMAT_EXTENSIBLE`), stepping across intermediate metadata chunks.
pub fn parse_wav_header_bytes(prefix: &[u8]) -> Result<WavHeaderGeometry, DsPreflightError> {
    if prefix.len() < 44 || &prefix[0..4] != b"RIFF" || &prefix[8..12] != b"WAVE" {
        return Err(DsPreflightError::MalformedArchive(String::from(
            "Missing RIFF WAVE magic bytes in header prefix",
        )));
    }
    let mut pos = 12_usize;
    let mut fmt_fields: Option<(u16, u16, u16, u32, u16)> = None;

    while pos + 8 <= prefix.len() {
        let chunk_id = &prefix[pos..pos + 4];
        let chunk_sz = u32::from_le_bytes([
            prefix[pos + 4],
            prefix[pos + 5],
            prefix[pos + 6],
            prefix[pos + 7],
        ]) as usize;
        let body_start = pos + 8;

        if chunk_id == b"fmt " {
            if body_start + 16 > prefix.len() || chunk_sz < 16 {
                return Err(DsPreflightError::MalformedArchive(String::from(
                    "Truncated WAVE fmt chunk in header prefix",
                )));
            }
            let format_tag = u16::from_le_bytes([prefix[body_start], prefix[body_start + 1]]);
            let channels = u16::from_le_bytes([prefix[body_start + 2], prefix[body_start + 3]]);
            let sample_rate = u32::from_le_bytes([
                prefix[body_start + 4],
                prefix[body_start + 5],
                prefix[body_start + 6],
                prefix[body_start + 7],
            ]);
            let bits_per_sample =
                u16::from_le_bytes([prefix[body_start + 14], prefix[body_start + 15]]);
            let mut sub_format = format_tag;
            if format_tag == 0xFFFE {
                if chunk_sz < 40 || body_start + 40 > prefix.len() {
                    return Err(DsPreflightError::MalformedArchive(String::from(
                        "Truncated WAVE_FORMAT_EXTENSIBLE 40-byte fmt chunk",
                    )));
                }
                if prefix[body_start + 26..body_start + 40] != KSDATAFORMAT_SUBTYPE_TAIL {
                    return Err(DsPreflightError::MalformedArchive(String::from(
                        "Non-KSDATAFORMAT vendor SubFormat GUID in WAVE_FORMAT_EXTENSIBLE header",
                    )));
                }
                sub_format = u16::from_le_bytes([prefix[body_start + 24], prefix[body_start + 25]]);
            }
            if channels == 0
                || sample_rate == 0
                || !validate_pcm_or_float_subformat(sub_format, bits_per_sample)
            {
                return Err(DsPreflightError::MalformedArchive(format!(
                    "Unsupported WAVE encoding format_tag=0x{format_tag:04X} sub_format=0x{sub_format:04X} bits={bits_per_sample}"
                )));
            }
            fmt_fields = Some((
                format_tag,
                sub_format,
                channels,
                sample_rate,
                bits_per_sample,
            ));
        } else if chunk_id == b"data" {
            let (format_tag, sub_format, channels, sample_rate, bits_per_sample) = fmt_fields
                .ok_or_else(|| {
                    DsPreflightError::MalformedArchive(String::from(
                        "WAVE data chunk encountered prior to fmt chunk",
                    ))
                })?;
            let bytes_per_frame = usize::from(channels) * (usize::from(bits_per_sample) / 8);
            if bytes_per_frame == 0 {
                return Err(DsPreflightError::MalformedArchive(String::from(
                    "Zero bytes per frame in WAVE header",
                )));
            }
            return Ok(WavHeaderGeometry {
                format_tag,
                sub_format,
                channels,
                sample_rate,
                bits_per_sample,
                data_offset: body_start as u64,
                total_frames: chunk_sz / bytes_per_frame,
            });
        }
        let step = chunk_sz.saturating_add(chunk_sz & 1);
        pos = body_start.saturating_add(step);
    }

    Err(DsPreflightError::MalformedArchive(String::from(
        "WAVE data chunk not located inside header prefix",
    )))
}

/// Scans a loose `.wav` file header transiently (`512–4096` byte fast prefix with `Seek` fallback
/// across oversized `LIST`/`INFO`/`JUNK`/`smpl`/`cue ` metadata chunks) and drops the `File`
/// handle before returning (`0` retained OS file descriptors).
pub fn scan_wav_header_prefix(path: &Path) -> Result<(WavHeaderGeometry, u64), DsPreflightError> {
    if path
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("dsproduct"))
    {
        return Err(DsPreflightError::EncryptedDsProductUnsupported(
            path.display().to_string(),
        ));
    }

    let mut file = File::open(path).map_err(|err| {
        DsPreflightError::MissingReferencedAsset(format!("{}: {err}", path.display()))
    })?;
    let file_len = file
        .metadata()
        .map_err(|err| DsPreflightError::MalformedArchive(format!("{}: {err}", path.display())))?
        .len();

    let mut prefix = [0_u8; 512];
    let first_read = file
        .read(&mut prefix)
        .map_err(|err| DsPreflightError::MalformedArchive(format!("{}: {err}", path.display())))?;
    let mut bytes_scanned = first_read as u64;

    if let Ok(mut geom) = parse_wav_header_bytes(&prefix[..first_read]) {
        let bpf = u64::from(geom.channels) * (u64::from(geom.bits_per_sample) / 8);
        if bpf > 0 && geom.data_offset <= file_len {
            let max_avail = ((file_len - geom.data_offset) / bpf) as usize;
            geom.total_frames = geom.total_frames.min(max_avail);
        }
        return Ok((geom, bytes_scanned));
    }

    if first_read < 12 || &prefix[0..4] != b"RIFF" || &prefix[8..12] != b"WAVE" {
        return Err(DsPreflightError::MalformedArchive(format!(
            "{}: invalid RIFF WAVE container signature",
            path.display()
        )));
    }

    let mut cursor = 12_u64;
    let mut fmt_fields: Option<(u16, u16, u16, u32, u16)> = None;
    let mut chunk_hdr = [0_u8; 8];

    while cursor + 8 <= file_len {
        file.seek(SeekFrom::Start(cursor)).map_err(|err| {
            DsPreflightError::MalformedArchive(format!("{}: {err}", path.display()))
        })?;
        file.read_exact(&mut chunk_hdr).map_err(|err| {
            DsPreflightError::MalformedArchive(format!("{}: {err}", path.display()))
        })?;
        bytes_scanned += 8;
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
            if read_len < 16 || body_off + (read_len as u64) > file_len {
                return Err(DsPreflightError::MalformedArchive(format!(
                    "{}: truncated fmt chunk",
                    path.display()
                )));
            }
            let mut fmt_buf = [0_u8; 48];
            file.read_exact(&mut fmt_buf[..read_len]).map_err(|err| {
                DsPreflightError::MalformedArchive(format!("{}: {err}", path.display()))
            })?;
            bytes_scanned += read_len as u64;
            let format_tag = u16::from_le_bytes([fmt_buf[0], fmt_buf[1]]);
            let channels = u16::from_le_bytes([fmt_buf[2], fmt_buf[3]]);
            let sample_rate = u32::from_le_bytes([fmt_buf[4], fmt_buf[5], fmt_buf[6], fmt_buf[7]]);
            let bits_per_sample = u16::from_le_bytes([fmt_buf[14], fmt_buf[15]]);
            let mut sub_format = format_tag;
            if format_tag == 0xFFFE {
                if csz < 40 || read_len < 40 {
                    return Err(DsPreflightError::MalformedArchive(format!(
                        "{}: truncated WAVE_FORMAT_EXTENSIBLE 40-byte header",
                        path.display()
                    )));
                }
                if fmt_buf[26..40] != KSDATAFORMAT_SUBTYPE_TAIL {
                    return Err(DsPreflightError::MalformedArchive(format!(
                        "{}: non-KSDATAFORMAT vendor SubFormat GUID",
                        path.display()
                    )));
                }
                sub_format = u16::from_le_bytes([fmt_buf[24], fmt_buf[25]]);
            }
            if channels == 0
                || sample_rate == 0
                || !validate_pcm_or_float_subformat(sub_format, bits_per_sample)
            {
                return Err(DsPreflightError::MalformedArchive(format!(
                    "{}: unsupported WAVE sub_format=0x{sub_format:04X} bits={bits_per_sample}",
                    path.display()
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
            let (format_tag, sub_format, channels, sample_rate, bits_per_sample) = fmt_fields
                .ok_or_else(|| {
                    DsPreflightError::MalformedArchive(format!(
                        "{}: data chunk appeared before fmt chunk",
                        path.display()
                    ))
                })?;
            let bpf = u64::from(channels) * (u64::from(bits_per_sample) / 8);
            let avail_bytes = file_len.saturating_sub(body_off).min(csz);
            return Ok((
                WavHeaderGeometry {
                    format_tag,
                    sub_format,
                    channels,
                    sample_rate,
                    bits_per_sample,
                    data_offset: body_off,
                    total_frames: (avail_bytes / bpf.max(1)) as usize,
                },
                bytes_scanned,
            ));
        }
        cursor = body_off.saturating_add(csz + (csz & 1));
    }

    Err(DsPreflightError::MalformedArchive(format!(
        "{}: WAVE data chunk missing",
        path.display()
    )))
}

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_pos: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_pos: 0,
        }
    }

    fn read_bit(&mut self) -> Result<u32, DsPreflightError> {
        if self.byte_pos >= self.data.len() {
            return Err(DsPreflightError::MalformedArchive(String::from(
                "RFC 1951 DEFLATE stream reached unexpected end of input",
            )));
        }
        let bit = u32::from((self.data[self.byte_pos] >> self.bit_pos) & 1);
        self.bit_pos += 1;
        if self.bit_pos == 8 {
            self.bit_pos = 0;
            self.byte_pos += 1;
        }
        Ok(bit)
    }

    fn read_bits(&mut self, count: u8) -> Result<u32, DsPreflightError> {
        let mut acc = 0_u32;
        for shift in 0..count {
            acc |= self.read_bit()? << shift;
        }
        Ok(acc)
    }

    fn align_to_byte(&mut self) {
        if self.bit_pos != 0 {
            self.bit_pos = 0;
            self.byte_pos += 1;
        }
    }

    fn read_aligned_u16_le(&mut self) -> Result<u16, DsPreflightError> {
        self.align_to_byte();
        if self.byte_pos + 2 > self.data.len() {
            return Err(DsPreflightError::MalformedArchive(String::from(
                "RFC 1951 stored block header truncated",
            )));
        }
        let val = u16::from_le_bytes([self.data[self.byte_pos], self.data[self.byte_pos + 1]]);
        self.byte_pos += 2;
        Ok(val)
    }
}

struct CanonicalHuffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl CanonicalHuffman {
    fn from_code_lengths(lengths: &[u8]) -> Result<Self, DsPreflightError> {
        let mut counts = [0_u16; 16];
        for &len in lengths {
            if usize::from(len) >= 16 {
                return Err(DsPreflightError::MalformedArchive(String::from(
                    "Canonical Huffman code length exceeds 15 bits",
                )));
            }
            if len > 0 {
                counts[usize::from(len)] = counts[usize::from(len)].saturating_add(1);
            }
        }
        let mut kraft_left = 1_i32;
        for &cnt in &counts[1..16] {
            kraft_left = (kraft_left << 1) - i32::from(cnt);
            if kraft_left < 0 {
                return Err(DsPreflightError::MalformedArchive(String::from(
                    "Oversubscribed canonical Huffman tree violates Kraft inequality",
                )));
            }
        }
        let mut offsets = [0_u16; 16];
        let mut total = 0_u16;
        for bits in 1..16 {
            offsets[bits] = total;
            total = total.saturating_add(counts[bits]);
        }
        if (total > 1 && kraft_left != 0) || (total == 1 && counts[1] != 1) {
            return Err(DsPreflightError::MalformedArchive(String::from(
                "Incomplete canonical Huffman tree violates RFC 1951 prefix completeness",
            )));
        }
        let mut symbols = vec![0_u16; usize::from(total)];
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let idx = usize::from(offsets[usize::from(len)]);
                if idx < symbols.len() {
                    symbols[idx] = sym as u16;
                }
                offsets[usize::from(len)] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode_symbol(&self, reader: &mut BitReader<'_>) -> Result<u16, DsPreflightError> {
        let mut code = 0_i32;
        let mut first = 0_i32;
        let mut index = 0_i32;
        for bits in 1..16 {
            code = (code << 1) | (reader.read_bit()? as i32);
            let cnt = i32::from(self.counts[bits]);
            if code - cnt < first {
                let sym_idx = (index + (code - first)) as usize;
                return self.symbols.get(sym_idx).copied().ok_or_else(|| {
                    DsPreflightError::MalformedArchive(String::from(
                        "Huffman symbol table index out of range",
                    ))
                });
            }
            index += cnt;
            first = (first + cnt) << 1;
        }
        Err(DsPreflightError::MalformedArchive(String::from(
            "Unmatched canonical Huffman prefix code in DEFLATE stream",
        )))
    }
}

/// Pure-Rust `RFC 1951` raw `DEFLATE` stream inflater supporting uncompressed blocks (`BTYPE=00`),
/// fixed canonical Huffman blocks (`BTYPE=01`), and dynamic code-length + literal/length + `32-KiB`
/// LZ77 distance Huffman trees (`BTYPE=10`) strictly in ephemeral RAM (`0` temporary files).
pub fn inflate_rfc1951_raw_stream(
    compressed: &[u8],
    expected_capacity: usize,
) -> Result<Vec<u8>, DsPreflightError> {
    const LEN_BASE: [usize; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [usize; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];
    const CL_ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];

    if expected_capacity > MAX_INFLATE_OUTPUT_BYTES {
        return Err(DsPreflightError::MalformedArchive(String::from(
            "DEFLATE expected output size exceeds 256-MiB safety ceiling",
        )));
    }
    let max_output_bytes = if expected_capacity == 0 {
        64 * 1024 * 1024
    } else {
        expected_capacity
            .saturating_add(65_536)
            .min(MAX_INFLATE_OUTPUT_BYTES)
    };
    let mut reader = BitReader::new(compressed);
    let mut output = Vec::with_capacity(expected_capacity.min(16 * 1024 * 1024));

    loop {
        let bfinal = reader.read_bit()?;
        let btype = reader.read_bits(2)?;
        match btype {
            0 => {
                let len = usize::from(reader.read_aligned_u16_le()?);
                let nlen = usize::from(reader.read_aligned_u16_le()?);
                if (len ^ 0xFFFF) != nlen {
                    return Err(DsPreflightError::MalformedArchive(String::from(
                        "RFC 1951 stored block NLEN complement check failed",
                    )));
                }
                if reader.byte_pos + len > compressed.len() {
                    return Err(DsPreflightError::MalformedArchive(String::from(
                        "RFC 1951 stored block payload truncated",
                    )));
                }
                if output.len().saturating_add(len) > max_output_bytes {
                    return Err(DsPreflightError::MalformedArchive(String::from(
                        "RFC 1951 stored block exceeds maximum output byte bound",
                    )));
                }
                output.extend_from_slice(&compressed[reader.byte_pos..reader.byte_pos + len]);
                reader.byte_pos += len;
            }
            1 | 2 => {
                let (lit_tree, dist_tree) = if btype == 1 {
                    let mut lit_lens = vec![0_u8; 288];
                    lit_lens[0..=143].fill(8);
                    lit_lens[144..=255].fill(9);
                    lit_lens[256..=279].fill(7);
                    lit_lens[280..=287].fill(8);
                    let dist_lens = vec![5_u8; 32];
                    (
                        CanonicalHuffman::from_code_lengths(&lit_lens)?,
                        CanonicalHuffman::from_code_lengths(&dist_lens)?,
                    )
                } else {
                    let hlit = (reader.read_bits(5)? as usize) + 257;
                    let hdist = (reader.read_bits(5)? as usize) + 1;
                    let hclen = (reader.read_bits(4)? as usize) + 4;
                    if hlit > 286 || hdist > 30 {
                        return Err(DsPreflightError::MalformedArchive(String::from(
                            "DEFLATE dynamic Huffman HLIT/HDIST exceeds RFC 1951 range",
                        )));
                    }
                    let total_codes = hlit + hdist;
                    let mut cl_lens = [0_u8; 19];
                    for idx in 0..hclen {
                        cl_lens[CL_ORDER[idx]] = reader.read_bits(3)? as u8;
                    }
                    let cl_tree = CanonicalHuffman::from_code_lengths(&cl_lens)?;
                    let mut combined = Vec::with_capacity(total_codes);
                    while combined.len() < total_codes {
                        let sym = cl_tree.decode_symbol(&mut reader)?;
                        match sym {
                            0..=15 => combined.push(sym as u8),
                            16 => {
                                let prev = *combined.last().ok_or_else(|| {
                                    DsPreflightError::MalformedArchive(String::from(
                                        "DEFLATE code-length symbol 16 lacks predecessor",
                                    ))
                                })?;
                                let repeat = (reader.read_bits(2)? as usize) + 3;
                                if combined.len() + repeat > total_codes {
                                    return Err(DsPreflightError::MalformedArchive(String::from(
                                        "DEFLATE RLE symbol 16 overflows declared code-length table",
                                    )));
                                }
                                combined.extend(std::iter::repeat_n(prev, repeat));
                            }
                            17 => {
                                let repeat = (reader.read_bits(3)? as usize) + 3;
                                if combined.len() + repeat > total_codes {
                                    return Err(DsPreflightError::MalformedArchive(String::from(
                                        "DEFLATE RLE symbol 17 overflows declared code-length table",
                                    )));
                                }
                                combined.extend(std::iter::repeat_n(0_u8, repeat));
                            }
                            18 => {
                                let repeat = (reader.read_bits(7)? as usize) + 11;
                                if combined.len() + repeat > total_codes {
                                    return Err(DsPreflightError::MalformedArchive(String::from(
                                        "DEFLATE RLE symbol 18 overflows declared code-length table",
                                    )));
                                }
                                combined.extend(std::iter::repeat_n(0_u8, repeat));
                            }
                            _ => {
                                return Err(DsPreflightError::MalformedArchive(String::from(
                                    "DEFLATE invalid code-length symbol",
                                )));
                            }
                        }
                    }
                    (
                        CanonicalHuffman::from_code_lengths(&combined[..hlit])?,
                        CanonicalHuffman::from_code_lengths(&combined[hlit..total_codes])?,
                    )
                };

                loop {
                    let sym = usize::from(lit_tree.decode_symbol(&mut reader)?);
                    if sym < 256 {
                        if output.len() >= max_output_bytes {
                            return Err(DsPreflightError::MalformedArchive(String::from(
                                "DEFLATE literal stream exceeds maximum output byte bound",
                            )));
                        }
                        output.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let len_idx = sym - 257;
                        if len_idx >= 29 {
                            return Err(DsPreflightError::MalformedArchive(String::from(
                                "DEFLATE invalid literal/length symbol > 285",
                            )));
                        }
                        let match_len =
                            LEN_BASE[len_idx] + (reader.read_bits(LEN_EXTRA[len_idx])? as usize);
                        let dist_sym = usize::from(dist_tree.decode_symbol(&mut reader)?);
                        if dist_sym >= 30 {
                            return Err(DsPreflightError::MalformedArchive(String::from(
                                "DEFLATE invalid distance symbol >= 30",
                            )));
                        }
                        let distance = DIST_BASE[dist_sym]
                            + (reader.read_bits(DIST_EXTRA[dist_sym])? as usize);
                        if distance == 0 || distance > 32_768 || distance > output.len() {
                            return Err(DsPreflightError::MalformedArchive(String::from(
                                "DEFLATE LZ77 back-reference outside 32-KiB sliding window",
                            )));
                        }
                        if output.len().saturating_add(match_len) > max_output_bytes {
                            return Err(DsPreflightError::MalformedArchive(String::from(
                                "DEFLATE LZ77 match expansion exceeds maximum output byte bound",
                            )));
                        }
                        for _ in 0..match_len {
                            let b = output[output.len() - distance];
                            output.push(b);
                        }
                    }
                }
            }
            _ => {
                return Err(DsPreflightError::MalformedArchive(String::from(
                    "Reserved DEFLATE block type 3 encountered",
                )));
            }
        }
        if bfinal == 1 {
            break;
        }
    }

    Ok(output)
}

/// Pure-Rust `RFC 1951` Fixed-Huffman + short-window LZ77 compressor for deterministic archive tests.
pub fn deflate_rfc1951_fixed_huffman(raw: &[u8]) -> Vec<u8> {
    struct BitWriter {
        buf: Vec<u8>,
        cur: u8,
        bits: u8,
    }

    impl BitWriter {
        fn push_lsb(&mut self, val: u32, count: u8) {
            for shift in 0..count {
                if ((val >> shift) & 1) != 0 {
                    self.cur |= 1 << self.bits;
                }
                self.bits += 1;
                if self.bits == 8 {
                    self.buf.push(self.cur);
                    self.cur = 0;
                    self.bits = 0;
                }
            }
        }

        fn push_msb(&mut self, code: u32, count: u8) {
            for shift in (0..count).rev() {
                self.push_lsb((code >> shift) & 1, 1);
            }
        }

        fn finish(mut self) -> Vec<u8> {
            if self.bits > 0 {
                self.buf.push(self.cur);
            }
            self.buf
        }
    }

    let mut writer = BitWriter {
        buf: Vec::with_capacity(raw.len()),
        cur: 0,
        bits: 0,
    };
    writer.push_lsb(1, 1); // BFINAL = 1
    writer.push_lsb(1, 2); // BTYPE = 01 (Fixed Huffman)

    let mut pos = 0_usize;
    while pos < raw.len() {
        let mut best_dist = 0_usize;
        let mut best_len = 0_usize;
        for dist in 1..=4_usize.min(pos) {
            let mut match_len = 0_usize;
            while match_len < 10
                && pos + match_len < raw.len()
                && raw[pos + match_len] == raw[pos + match_len - dist]
            {
                match_len += 1;
            }
            if (3..=10).contains(&match_len) && match_len > best_len {
                best_len = match_len;
                best_dist = dist;
            }
        }
        if best_len >= 3 {
            let sym = (257 + (best_len - 3)) as u32;
            writer.push_msb(sym - 256, 7);
            writer.push_msb((best_dist - 1) as u32, 5);
            pos += best_len;
        } else {
            let byte_val = u32::from(raw[pos]);
            if byte_val <= 143 {
                writer.push_msb(0x30 + byte_val, 8);
            } else {
                writer.push_msb(0x190 + (byte_val - 144), 9);
            }
            pos += 1;
        }
    }
    writer.push_msb(0, 7); // End-of-block symbol 256
    writer.finish()
}

/// Validated builder for mixed `STORE` (`method = 0`) and `DEFLATE` (`method = 8`) PKZIP `.dslibrary` archives.
pub fn try_build_mixed_pkzip_dslibrary(
    entries: &[(&str, &[u8], bool)],
) -> Result<Vec<u8>, DsPreflightError> {
    let entry_count = u16::try_from(entries.len()).map_err(|_| {
        DsPreflightError::MalformedArchive(String::from(
            "PKZIP 32-bit EOCD supports at most 65,535 entries",
        ))
    })?;
    let mut archive = Vec::new();
    let mut central_dir = Vec::new();

    for &(name, raw, use_deflate) in entries {
        let local_off = u32::try_from(archive.len()).map_err(|_| {
            DsPreflightError::MalformedArchive(String::from(
                "PKZIP local header offset exceeds 4 GiB",
            ))
        })?;
        let raw_len = u32::try_from(raw.len()).map_err(|_| {
            DsPreflightError::MalformedArchive(String::from(
                "PKZIP entry uncompressed payload exceeds 4 GiB",
            ))
        })?;
        let name_bytes = name.as_bytes();
        let name_len = u16::try_from(name_bytes.len()).map_err(|_| {
            DsPreflightError::MalformedArchive(String::from(
                "PKZIP entry filename exceeds 65,535 bytes",
            ))
        })?;
        let crc = crc32_ieee(raw);
        let (method, payload): (u16, Vec<u8>) = if use_deflate {
            (8, deflate_rfc1951_fixed_huffman(raw))
        } else {
            (0, raw.to_vec())
        };
        let payload_len = u32::try_from(payload.len()).map_err(|_| {
            DsPreflightError::MalformedArchive(String::from(
                "PKZIP entry compressed payload exceeds 4 GiB",
            ))
        })?;

        archive.extend_from_slice(&0x0403_4B50_u32.to_le_bytes());
        archive.extend_from_slice(&20_u16.to_le_bytes());
        archive.extend_from_slice(&0_u16.to_le_bytes());
        archive.extend_from_slice(&method.to_le_bytes());
        archive.extend_from_slice(&0_u16.to_le_bytes());
        archive.extend_from_slice(&0_u16.to_le_bytes());
        archive.extend_from_slice(&crc.to_le_bytes());
        archive.extend_from_slice(&payload_len.to_le_bytes());
        archive.extend_from_slice(&raw_len.to_le_bytes());
        archive.extend_from_slice(&name_len.to_le_bytes());
        archive.extend_from_slice(&0_u16.to_le_bytes());
        archive.extend_from_slice(name_bytes);
        archive.extend_from_slice(&payload);

        central_dir.extend_from_slice(&0x0201_4B50_u32.to_le_bytes());
        central_dir.extend_from_slice(&20_u16.to_le_bytes());
        central_dir.extend_from_slice(&20_u16.to_le_bytes());
        central_dir.extend_from_slice(&0_u16.to_le_bytes());
        central_dir.extend_from_slice(&method.to_le_bytes());
        central_dir.extend_from_slice(&0_u16.to_le_bytes());
        central_dir.extend_from_slice(&0_u16.to_le_bytes());
        central_dir.extend_from_slice(&crc.to_le_bytes());
        central_dir.extend_from_slice(&payload_len.to_le_bytes());
        central_dir.extend_from_slice(&raw_len.to_le_bytes());
        central_dir.extend_from_slice(&name_len.to_le_bytes());
        central_dir.extend_from_slice(&0_u16.to_le_bytes());
        central_dir.extend_from_slice(&0_u16.to_le_bytes());
        central_dir.extend_from_slice(&0_u16.to_le_bytes());
        central_dir.extend_from_slice(&0_u16.to_le_bytes());
        central_dir.extend_from_slice(&0_u32.to_le_bytes());
        central_dir.extend_from_slice(&local_off.to_le_bytes());
        central_dir.extend_from_slice(name_bytes);
    }

    let cd_off = u32::try_from(archive.len()).map_err(|_| {
        DsPreflightError::MalformedArchive(String::from(
            "PKZIP central directory offset exceeds 4 GiB",
        ))
    })?;
    let cd_len = u32::try_from(central_dir.len()).map_err(|_| {
        DsPreflightError::MalformedArchive(String::from(
            "PKZIP central directory size exceeds 4 GiB",
        ))
    })?;
    archive.extend_from_slice(&central_dir);
    archive.extend_from_slice(&0x0605_4B50_u32.to_le_bytes());
    archive.extend_from_slice(&0_u16.to_le_bytes());
    archive.extend_from_slice(&0_u16.to_le_bytes());
    archive.extend_from_slice(&entry_count.to_le_bytes());
    archive.extend_from_slice(&entry_count.to_le_bytes());
    archive.extend_from_slice(&cd_len.to_le_bytes());
    archive.extend_from_slice(&cd_off.to_le_bytes());
    archive.extend_from_slice(&0_u16.to_le_bytes());
    Ok(archive)
}

/// Builds a mixed `STORE` (`method = 0`) and `DEFLATE` (`method = 8`) PKZIP `.dslibrary` byte buffer,
/// skipping or capping entries that exceed 32-bit PKZIP `u16`/`u32` limits so offsets never wrap.
pub fn build_mixed_pkzip_dslibrary(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
    if let Ok(archive) = try_build_mixed_pkzip_dslibrary(entries) {
        return archive;
    }
    let filtered: Vec<(&str, &[u8], bool)> = entries
        .iter()
        .copied()
        .filter(|&(name, raw, _)| {
            u16::try_from(name.len()).is_ok() && u32::try_from(raw.len()).is_ok()
        })
        .take(usize::from(u16::MAX))
        .collect();
    try_build_mixed_pkzip_dslibrary(&filtered).unwrap_or_default()
}

fn infer_midi_key_and_velocity(stem: &str) -> (u8, u8, u8) {
    let leaf = stem.rsplit(['/', '\\']).next().unwrap_or(stem);
    let clean_stem =
        if leaf.len() > 4 && leaf.as_bytes()[leaf.len() - 4..].eq_ignore_ascii_case(b".wav") {
            &leaf[..leaf.len() - 4]
        } else {
            leaf
        };
    let (vel_lo, vel_hi) = if clean_stem.contains(".pp.")
        || clean_stem.contains("_pp_")
        || clean_stem.ends_with("_pp")
    {
        (1, 45)
    } else if clean_stem.contains(".mf.")
        || clean_stem.contains("_mf_")
        || clean_stem.ends_with("_mf")
    {
        (46, 90)
    } else if clean_stem.contains(".ff.")
        || clean_stem.contains("_ff_")
        || clean_stem.ends_with("_ff")
    {
        (91, 127)
    } else {
        (1, 127)
    };
    let tail = clean_stem
        .rsplit(['.', '_', '/'])
        .next()
        .unwrap_or(clean_stem);
    let midi_root = crate::sampler_bridge::parse_note_token(tail, false).unwrap_or(60);
    (midi_root, vel_lo, vel_hi)
}

/// Mounts all loose `.wav` files in `dir` by scanning strictly header prefixes and dropping every
/// `File` handle immediately (`0` retained OS file descriptors).
pub fn mount_loose_wav_folder_zero_handle(
    dir: &Path,
) -> Result<(Vec<VirtualZoneDescriptor>, u64), DsPreflightError> {
    let read_dir = fs::read_dir(dir).map_err(|err| {
        DsPreflightError::MissingReferencedAsset(format!("{}: {err}", dir.display()))
    })?;
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry_res in read_dir {
        let entry = entry_res.map_err(|err| {
            DsPreflightError::MalformedArchive(format!("{}: {err}", dir.display()))
        })?;
        let path = entry.path();
        if path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("dsproduct"))
        {
            return Err(DsPreflightError::EncryptedDsProductUnsupported(
                path.display().to_string(),
            ));
        }
        if path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
        {
            paths.push(path);
        }
    }
    paths.sort();

    let mut zones = Vec::with_capacity(paths.len());
    let mut total_scanned = 0_u64;

    for (zone_id, wav_path) in paths.into_iter().enumerate() {
        let (geom, scanned) = scan_wav_header_prefix(&wav_path)?;
        total_scanned += scanned;
        let label = wav_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("zone")
            .to_string();
        let (midi_root, vel_lo, vel_hi) = infer_midi_key_and_velocity(&label);
        zones.push(VirtualZoneDescriptor {
            zone_id,
            label,
            midi_root,
            vel_lo,
            vel_hi,
            format_tag: geom.format_tag,
            sub_format: geom.sub_format,
            channels: geom.channels,
            sample_rate: geom.sample_rate,
            bits_per_sample: geom.bits_per_sample,
            total_frames: geom.total_frames,
            locator: ZoneStorageLocator::LooseDiskFile {
                wav_path,
                pcm_data_offset: geom.data_offset,
            },
        });
    }

    Ok((zones, total_scanned))
}

#[path = "wave_image_pkzip_mount.rs"]
mod wave_image_pkzip_mount;
pub use wave_image_pkzip_mount::mount_pkzip_dslibrary_zero_handle;

#[path = "wave_image_range_slicer.rs"]
mod wave_image_range_slicer;
pub use wave_image_range_slicer::{
    count_open_file_descriptors, decode_interleaved_bytes_to_planar_f32,
    transient_read_planar_frames,
};
