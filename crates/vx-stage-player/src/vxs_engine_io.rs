// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Seekable `.vxs` tile container codec and AES67 RTP L24 packetizer peeled from `vxs_engine.rs`.

use super::*;

// ============================================================================
// SECTION 4: `.vxs` (VX-Stage) Seekable Tile Container Authoring & Reader
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileIndexEntry {
    pub start_flicks: u64,
    pub byte_offset: u64,
    pub byte_len: u32,
}

#[derive(Debug, Clone)]
pub struct VxsManifest {
    pub duration_flicks: u64,
    pub authored_fps_num: u32,
    pub authored_fps_den: u32,
    pub tile_span_flicks: u64,
    pub languages: Vec<[u8; 4]>,
    pub tiles: Vec<TileIndexEntry>,
}

/// Serializes a multi-hour, multi-language theatrical timeline into a single compact `.vxs` binary.
pub fn write_vxs_container(
    duration_flicks: u64,
    authored_fps_num: u32,
    authored_fps_den: u32,
    tile_span_flicks: u64,
    languages: &[[u8; 4]],
    events: &[VectorGestureEvent],
) -> Result<Vec<u8>, PlayerError> {
    if languages.len() > MAX_LANGUAGES {
        return Err(PlayerError::LimitExceeded("MAX_LANGUAGES"));
    }
    let span = tile_span_flicks.max(FLICKS_PER_SECOND);
    let num_tiles = usize::try_from(duration_flicks.saturating_add(span - 1) / span)
        .map_err(|_| PlayerError::LimitExceeded("MAX_TILES"))?
        .max(1);
    if num_tiles > MAX_TILES {
        return Err(PlayerError::LimitExceeded("MAX_TILES"));
    }

    // Partition events into 10-second tiles by onset_flicks
    let mut tile_blobs: Vec<Vec<u8>> = Vec::with_capacity(num_tiles);
    for t_idx in 0..num_tiles {
        let t0 = (t_idx as u64) * span;
        let t1 = t0.saturating_add(span);
        let matching: Vec<&VectorGestureEvent> = events
            .iter()
            .filter(|ev| ev.onset_flicks >= t0 && ev.onset_flicks < t1)
            .collect();
        if matching.len() > MAX_EVENTS_PER_TILE {
            return Err(PlayerError::LimitExceeded("MAX_EVENTS_PER_TILE"));
        }
        let mut blob = Vec::with_capacity(4 + matching.len() * 54);
        blob.extend_from_slice(&(matching.len() as u32).to_le_bytes());
        for ev in matching {
            blob.extend_from_slice(&ev.onset_flicks.to_le_bytes());
            blob.extend_from_slice(&ev.duration_flicks.to_le_bytes());
            let (role_tag, lang_slot): (u8, u8) = match ev.role {
                VoiceRole::MusicAndEffects => (0, 0),
                VoiceRole::SubBassLfe => (1, 0),
                VoiceRole::Dialogue { language_slot } => (2, language_slot),
            };
            blob.push(role_tag);
            blob.push(lang_slot);
            blob.extend_from_slice(&ev.pitch_midi_start.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.pitch_midi_end.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.bezier_u1.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.bezier_u2.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.vibrato_depth_cents.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.vibrato_rate_hz.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.pick_impulse_gain.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.coherent_sustain_gain.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.body_breath_gain.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.stage_pos.0.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.stage_pos.1.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.stage_pos.2.to_bits().to_le_bytes());
        }
        if blob.len() > MAX_TILE_BYTES {
            return Err(PlayerError::LimitExceeded("MAX_TILE_BYTES"));
        }
        tile_blobs.push(blob);
    }

    // Header size calculation:
    // 8 (magic) + 8 (duration) + 4 (fps_num) + 4 (fps_den) + 8 (tile_span)
    // + 2 (lang_count) + 4 * lang_count + 4 (tile_count) + 20 * tile_count
    let header_len = 8 + 8 + 4 + 4 + 8 + 2 + 4 * languages.len() + 4 + 20 * num_tiles;
    let total_payload: usize = tile_blobs.iter().map(Vec::len).sum();
    let mut out = Vec::with_capacity(header_len + total_payload);

    out.extend_from_slice(&VXS_MAGIC);
    out.extend_from_slice(&duration_flicks.to_le_bytes());
    out.extend_from_slice(&authored_fps_num.to_le_bytes());
    out.extend_from_slice(&authored_fps_den.to_le_bytes());
    out.extend_from_slice(&span.to_le_bytes());
    out.extend_from_slice(&(languages.len() as u16).to_le_bytes());
    for tag in languages {
        out.extend_from_slice(tag);
    }
    out.extend_from_slice(&(num_tiles as u32).to_le_bytes());

    let mut running_offset = header_len as u64;
    for (t_idx, blob) in tile_blobs.iter().enumerate() {
        let start_flicks = (t_idx as u64) * span;
        let len_u32 = blob.len() as u32;
        out.extend_from_slice(&start_flicks.to_le_bytes());
        out.extend_from_slice(&running_offset.to_le_bytes());
        out.extend_from_slice(&len_u32.to_le_bytes());
        running_offset = running_offset.saturating_add(len_u32 as u64);
    }

    for blob in &tile_blobs {
        out.extend_from_slice(blob);
    }
    Ok(out)
}

/// Parses ONLY the lightweight front `.vxs` manifest & seek table (`~23 KB` for a 4-hour movie)
/// without loading audio tiles into memory.
pub fn read_vxs_manifest<S: ByteSource + ?Sized>(src: &S) -> Result<VxsManifest, PlayerError> {
    let file_len = src.len()?;
    if file_len < 38 {
        return Err(PlayerError::TruncatedInput);
    }
    let mut fixed = [0u8; 38];
    src.read_at(0, &mut fixed)?;
    if fixed[0..8] != VXS_MAGIC {
        return Err(PlayerError::BadMagic);
    }
    let mut cur = ByteCursor::new(&fixed[8..]);
    let duration_flicks = cur.read_u64()?;
    let authored_fps_num = cur.read_u32()?;
    let authored_fps_den = cur.read_u32()?.max(1);
    let tile_span_flicks = cur.read_u64()?.max(1);
    let lang_count = cur.read_u16()? as usize;
    if lang_count > MAX_LANGUAGES {
        return Err(PlayerError::LimitExceeded("MAX_LANGUAGES"));
    }

    let rem_header_probe = 4 * lang_count + 4;
    let mut lang_and_count = vec![0u8; rem_header_probe];
    src.read_at(34, &mut lang_and_count)?;
    let mut lcur = ByteCursor::new(&lang_and_count);
    let mut languages = Vec::with_capacity(lang_count);
    for _ in 0..lang_count {
        let b = lcur.take(4)?;
        languages.push([b[0], b[1], b[2], b[3]]);
    }
    let tile_count = lcur.read_u32()? as usize;
    if tile_count > MAX_TILES {
        return Err(PlayerError::LimitExceeded("MAX_TILES"));
    }

    let table_offset = (34 + rem_header_probe) as u64;
    let table_bytes_len = tile_count
        .checked_mul(20)
        .ok_or(PlayerError::LimitExceeded("tile directory overflow"))?;
    if table_offset.saturating_add(table_bytes_len as u64) > file_len {
        return Err(PlayerError::TruncatedInput);
    }
    let mut table_buf = vec![0u8; table_bytes_len];
    src.read_at(table_offset, &mut table_buf)?;
    let mut tcur = ByteCursor::new(&table_buf);
    let mut tiles = Vec::with_capacity(tile_count);
    let mut prev_start = 0u64;
    for i in 0..tile_count {
        let start_flicks = tcur.read_u64()?;
        let byte_offset = tcur.read_u64()?;
        let byte_len = tcur.read_u32()?;
        if (byte_len as usize) > MAX_TILE_BYTES {
            return Err(PlayerError::LimitExceeded("MAX_TILE_BYTES"));
        }
        if byte_offset.saturating_add(byte_len as u64) > file_len {
            return Err(PlayerError::TruncatedInput);
        }
        if i > 0 && start_flicks < prev_start {
            return Err(PlayerError::InvalidTileOrder);
        }
        prev_start = start_flicks;
        tiles.push(TileIndexEntry {
            start_flicks,
            byte_offset,
            byte_len,
        });
    }

    Ok(VxsManifest {
        duration_flicks,
        authored_fps_num,
        authored_fps_den,
        tile_span_flicks,
        languages,
        tiles,
    })
}

pub(super) fn decode_tile_events<S: ByteSource + ?Sized>(
    src: &S,
    entry: TileIndexEntry,
) -> Result<Vec<VectorGestureEvent>, PlayerError> {
    let mut buf = vec![0u8; entry.byte_len as usize];
    src.read_at(entry.byte_offset, &mut buf)?;
    let mut cur = ByteCursor::new(&buf);
    let count = cur.read_u32()? as usize;
    if count > MAX_EVENTS_PER_TILE {
        return Err(PlayerError::LimitExceeded("MAX_EVENTS_PER_TILE"));
    }
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let onset_flicks = cur.read_u64()?;
        let duration_flicks = cur.read_u64()?;
        let role_tag = cur.read_u8()?;
        let lang_slot = cur.read_u8()?;
        let role = match role_tag {
            0 => VoiceRole::MusicAndEffects,
            1 => VoiceRole::SubBassLfe,
            _ => VoiceRole::Dialogue {
                language_slot: lang_slot,
            },
        };
        let finite_or = |v: f32, fb: f32| if v.is_finite() { v } else { fb };
        let pitch_midi_start = finite_or(cur.read_f32()?, 69.0).clamp(0.0, 127.0);
        let pitch_midi_end = finite_or(cur.read_f32()?, pitch_midi_start).clamp(0.0, 127.0);
        let bezier_u1 = finite_or(cur.read_f32()?, 0.25).clamp(0.02, 0.98);
        let bezier_u2 = finite_or(cur.read_f32()?, 0.75).clamp(bezier_u1, 0.98);
        let vibrato_depth_cents = finite_or(cur.read_f32()?, 0.0).clamp(0.0, 200.0);
        let vibrato_rate_hz = finite_or(cur.read_f32()?, 0.0).clamp(0.0, 30.0);
        let pick_impulse_gain = finite_or(cur.read_f32()?, 0.0).clamp(0.0, 4.0);
        let coherent_sustain_gain = finite_or(cur.read_f32()?, 0.0).clamp(0.0, 4.0);
        let body_breath_gain = finite_or(cur.read_f32()?, 0.0).clamp(0.0, 4.0);
        let sx = finite_or(cur.read_f32()?, 0.0).clamp(-10.0, 10.0);
        let sy = finite_or(cur.read_f32()?, 1.0).clamp(-10.0, 10.0);
        let sz = finite_or(cur.read_f32()?, 0.0).clamp(-10.0, 10.0);

        out.push(VectorGestureEvent {
            onset_flicks,
            duration_flicks,
            role,
            pitch_midi_start,
            pitch_midi_end,
            bezier_u1,
            bezier_u2,
            vibrato_depth_cents,
            vibrato_rate_hz,
            pick_impulse_gain,
            coherent_sustain_gain,
            body_breath_gain,
            stage_pos: (sx, sy, sz),
        });
    }
    Ok(out)
}

// ============================================================================
// SECTION 6: Zero-Dependency Cinema `AES67` (`RFC 3550` RTP `L24`) Network Wire
// ============================================================================

/// Pure standard-library `AES67` (`RTP` 12-byte header + uncompressed `24-bit` big-endian `L24` PCM)
/// packetizer and UDP cinema amplifier transmitter (zero external networking crates required).
pub struct Aes67RtpPacketizer {
    ssrc: u32,
    sequence_number: u16,
    rtp_sample_timestamp: u32,
    payload_type: u8,
}

impl Aes67RtpPacketizer {
    pub fn new(ssrc: u32) -> Self {
        Self {
            ssrc,
            sequence_number: 0,
            rtp_sample_timestamp: 0,
            payload_type: 96, // Dynamic RTP payload type for L24/48000 or L24/96000 per AES67
        }
    }

    /// Encodes one interleaved `f32` multi-channel audio block (`frames * channels`, e.g. `48` frames
    /// = `1 ms` AES67 packet time at `48 kHz`) into an `RFC 3550` + `L24` big-endian byte buffer.
    pub fn pack_l24_packet(
        &mut self,
        interleaved_samples: &[f32],
        channels: usize,
        dst_packet: &mut [u8],
    ) -> Result<usize, PlayerError> {
        if channels == 0 {
            return Err(PlayerError::RtpPayloadTooSmall);
        }
        let frames = interleaved_samples.len() / channels;
        let payload_bytes = frames * channels * 3;
        let total_len = 12 + payload_bytes;
        if dst_packet.len() < total_len {
            return Err(PlayerError::RtpPayloadTooSmall);
        }

        // 12-byte RFC 3550 RTP Header (Big-Endian network byte order)
        dst_packet[0] = 0x80; // Version 2, P=0, X=0, CC=0
        dst_packet[1] = self.payload_type & 0x7F;
        dst_packet[2..4].copy_from_slice(&self.sequence_number.to_be_bytes());
        dst_packet[4..8].copy_from_slice(&self.rtp_sample_timestamp.to_be_bytes());
        dst_packet[8..12].copy_from_slice(&self.ssrc.to_be_bytes());

        // Pack 24-bit signed big-endian (`L24`) PCM samples
        let mut cursor = 12;
        for &s in interleaved_samples.iter().take(frames * channels) {
            let clean = if !s.is_finite() || f64::from(s).abs() < 1.0e-15 {
                0.0
            } else {
                s.clamp(-1.0, 1.0)
            };
            let scaled = (clean * 8_388_607.0).round() as i32;
            let be = scaled.to_be_bytes(); // [sign_msb, b2, b1, b0] -> 24-bit signed is [be[1], be[2], be[3]]
            dst_packet[cursor] = be[1];
            dst_packet[cursor + 1] = be[2];
            dst_packet[cursor + 2] = be[3];
            cursor += 3;
        }

        self.sequence_number = self.sequence_number.wrapping_add(1);
        self.rtp_sample_timestamp = self.rtp_sample_timestamp.wrapping_add(frames as u32);
        Ok(total_len)
    }

    /// Sends one `AES67` `L24` packet directly over a standard library `UdpSocket`.
    pub fn send_udp_block(
        &mut self,
        socket: &UdpSocket,
        target: SocketAddr,
        interleaved_samples: &[f32],
        channels: usize,
        scratch: &mut [u8],
    ) -> Result<usize, PlayerError> {
        let len = self.pack_l24_packet(interleaved_samples, channels, scratch)?;
        let sent = socket.send_to(&scratch[..len], target)?;
        Ok(sent)
    }
}

/// Unpacks an `AES67` `L24` `RTP` packet back into `(sequence_number, rtp_timestamp, Vec<f32>)`
/// for loopback receiver verification and auditorium monitor nodes.
pub fn unpack_aes67_l24_packet(packet: &[u8]) -> Result<(u16, u32, Vec<f32>), PlayerError> {
    if packet.len() < 12 || !(packet.len() - 12).is_multiple_of(3) {
        return Err(PlayerError::TruncatedInput);
    }
    let seq = u16::from_be_bytes([packet[2], packet[3]]);
    let ts = u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]);
    let num_samples = (packet.len() - 12) / 3;
    let mut out = Vec::with_capacity(num_samples);
    let mut c = 12;
    for _ in 0..num_samples {
        let b0 = packet[c];
        let b1 = packet[c + 1];
        let b2 = packet[c + 2];
        let sign_ext = if (b0 & 0x80) != 0 { 0xFF } else { 0x00 };
        let val_i32 = i32::from_be_bytes([sign_ext, b0, b1, b2]);
        out.push((val_i32 as f32) / 8_388_607.0);
        c += 3;
    }
    Ok((seq, ts, out))
}
