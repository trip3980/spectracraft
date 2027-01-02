// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! `VXD1` `65,535 == 1.0` Partition-of-Unity hop weights, `Q15` min/max peak mipmaps,
//! scale-free `C1` Hermite crest probe, and `VXD1` binary RIFF/RF64 chunk codec.

use crate::clock_and_ring::*;
use crate::*;

// ============================================================================
// 7. Scale-Free `C1` Hermite Stage-0 Input De-Clipper & `VXD1` Smart-WAV Writer
// ============================================================================

/// Matches `craft-audio::BitDepth` PCM storage options for recorded takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordBitDepth {
    Pcm24Le,
    Float32Le,
}

/// Firewall-A-compliant input conditioning mode:
/// - `BitTrueArchivalWithVxd1Telemetry` (default): writes exact ADC samples with zero mutation
///   while embedding clipping & routing telemetry inside the `VXD1` chunk.
/// - `Stage0UniversalHermiteDeclip`: runs scale-free `T * (m0 - m1)` `128`-frame `C1` Hermite
///   crest restoration live before writing `Float32Le` or headroom-trimmed `Pcm24Le`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxInputConditioningMode {
    BitTrueArchivalWithVxd1Telemetry,
    Stage0UniversalHermiteDeclip,
}

/// Firewall-B acoustic content tag embedded inside every `VXD1` take chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum VxRecordedContentKind {
    Silence = 0,
    MonophonicHumanVoice = 1,
    PolyphonicInstrumentsOrMusic = 2,
    PureSignalingOrSynthTone = 3,
}

impl VxRecordedContentKind {
    pub const fn from_u8(tag: u8) -> Self {
        match tag {
            1 => Self::MonophonicHumanVoice,
            2 => Self::PolyphonicInstrumentsOrMusic,
            3 => Self::PureSignalingOrSynthTone,
            _ => Self::Silence,
        }
    }

    /// Firewall B: vocal-tract single-throat rescue is unlocked solely on monophonic human voice.
    pub const fn allow_vocal_stroke_rescue(self) -> bool {
        matches!(self, Self::MonophonicHumanVoice)
    }
}

/// Per-hop (`256` frames) unsigned 16-bit Partition-of-Unity weights (`sum == 65,535 == 1.0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vxd1HopWeights {
    pub vocal_u16: u16,
    pub transient_u16: u16,
    pub residual_u16: u16,
}

impl Vxd1HopWeights {
    pub fn from_unit_priors(vocal_prior: f32, transient_prior: f32) -> Self {
        let v_clamped = vocal_prior.clamp(0.0, 1.0);
        let vocal_u16 = (v_clamped * f32::from(VXD1_UNITY_WEIGHT_U16) + 0.5)
            .floor()
            .clamp(0.0, f32::from(VXD1_UNITY_WEIGHT_U16)) as u16;
        let remaining_u16 = VXD1_UNITY_WEIGHT_U16 - vocal_u16;
        let t_clamped = transient_prior.clamp(0.0, 1.0);
        let raw_t = (t_clamped * f32::from(VXD1_UNITY_WEIGHT_U16) + 0.5)
            .floor()
            .clamp(0.0, f32::from(remaining_u16)) as u16;
        let transient_u16 = raw_t.min(remaining_u16);
        let residual_u16 = VXD1_UNITY_WEIGHT_U16 - vocal_u16 - transient_u16;
        Self {
            vocal_u16,
            transient_u16,
            residual_u16,
        }
    }

    pub const fn sum_u32(self) -> u32 {
        (self.vocal_u16 as u32) + (self.transient_u16 as u32) + (self.residual_u16 as u32)
    }
}

/// Min/max waveform overview bucket (`256` frames/bucket) matching `SoundCraft` `Peaks` (`#2229`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeakPairI16 {
    pub min_q15: i16,
    pub max_q15: i16,
}

/// Scale-free single-channel `128`-sample `C1` Cubic-Hermite plateau detector & crest restorer
/// (`Delta_arch = 0.125 * T * (m0 - m1)`). Leaves unclipped waves 100% bit-identical (`0` mutations).
#[derive(Clone, Debug)]
pub struct ScaleFreeHermiteChannelProbe {
    pub(crate) buf: [f32; VX_REC_DECLIP_LOOKAHEAD_FRAMES],
    pub(crate) write_idx: usize,
    pub(crate) cooldown: usize,
    pub(crate) repaired_plateaus: u32,
    pub(crate) peak_abs_seen: f32,
    pub(crate) segment_plateaus: u32,
    pub(crate) segment_peak_abs: f32,
}

impl Default for ScaleFreeHermiteChannelProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl ScaleFreeHermiteChannelProbe {
    pub const fn new() -> Self {
        Self {
            buf: [0.0; VX_REC_DECLIP_LOOKAHEAD_FRAMES],
            write_idx: 0,
            cooldown: 0,
            repaired_plateaus: 0,
            peak_abs_seen: 0.0,
            segment_plateaus: 0,
            segment_peak_abs: 0.0,
        }
    }

    pub const fn repaired_plateaus(&self) -> u32 {
        self.repaired_plateaus
    }

    pub const fn peak_abs_seen(&self) -> f32 {
        self.peak_abs_seen
    }

    pub(crate) fn take_segment_telemetry(&mut self) -> (u32, f32) {
        let plateaus = self.segment_plateaus;
        let peak = self.segment_peak_abs;
        self.segment_plateaus = 0;
        self.segment_peak_abs = 0.0;
        (plateaus, peak)
    }

    pub fn tick(&mut self, sample_in: f32, apply_in_place_repair: bool) -> f32 {
        let clean_in = if !sample_in.is_finite() || sample_in.abs() < 1.0e-15 {
            0.0_f32
        } else {
            sample_in.clamp(-16.0, 16.0)
        };
        let oldest = self.write_idx;
        let raw_out = self.buf[oldest];
        let out = if !raw_out.is_finite() || raw_out.abs() < 1.0e-15 {
            0.0_f32
        } else {
            raw_out
        };
        self.buf[oldest] = clean_in;
        self.write_idx = (self.write_idx + 1) % VX_REC_DECLIP_LOOKAHEAD_FRAMES;

        let abs_out = out.abs();
        if abs_out.is_finite() {
            if abs_out > self.peak_abs_seen {
                self.peak_abs_seen = abs_out;
            }
            if abs_out > self.segment_peak_abs {
                self.segment_peak_abs = abs_out;
            }
        }

        if self.cooldown > 0 {
            self.cooldown -= 1;
            return out;
        }

        let base = self.write_idx;
        let at =
            |offset: usize| -> f32 { self.buf[(base + offset) % VX_REC_DECLIP_LOOKAHEAD_FRAMES] };
        let y2 = at(2);
        let rail_abs = y2.abs();
        if !rail_abs.is_finite() || rail_abs < 0.88 {
            return out;
        }
        let sign = y2.signum();
        let rail_f64 = f64::from(rail_abs);
        let sign_f64 = f64::from(sign);
        let mut span = 1_usize;
        while 2 + span < VX_REC_DECLIP_LOOKAHEAD_FRAMES - 3 {
            let yk = at(2 + span);
            if !yk.is_finite()
                || yk.signum() != sign
                || (f64::from(yk.abs()) - rail_f64).abs() > 0.012 * rail_f64
            {
                break;
            }
            span += 1;
        }
        if !(3..=96).contains(&span) {
            return out;
        }
        let y0 = f64::from(at(0));
        let y1 = f64::from(at(1));
        let y2_f64 = f64::from(y2);
        let right_edge = 2 + span - 1;
        let y_right = f64::from(at(right_edge));
        let yr1 = f64::from(at(right_edge + 1));
        let yr2 = f64::from(at(right_edge + 2));

        // Require genuine entry and exit slopes marching toward and away from the clipped rail.
        let m0 = y2_f64 - y0;
        let m1 = yr2 - y_right;
        if sign_f64 * m0 <= 0.004 * rail_f64 || sign_f64 * m1 >= -0.004 * rail_f64 {
            return out;
        }
        // Corner kink gate prevents false triggers on smooth low-frequency sine crests.
        let corner_kink = (y2_f64 - 2.0 * y1 + y0).abs() + (yr2 - 2.0 * yr1 + y_right).abs();
        if corner_kink < 0.008 * rail_f64 {
            return out;
        }

        self.repaired_plateaus = self.repaired_plateaus.saturating_add(1);
        self.segment_plateaus = self.segment_plateaus.saturating_add(1);
        let t_span = (span + 1) as f64;
        let arch_peak = (rail_f64 + (0.125 * t_span * (m0 - m1).abs()).min(0.48 * rail_f64))
            .clamp(0.0, 24.0) as f32;
        if arch_peak.is_finite() {
            if arch_peak > self.peak_abs_seen {
                self.peak_abs_seen = arch_peak;
            }
            if arch_peak > self.segment_peak_abs {
                self.segment_peak_abs = arch_peak;
            }
        }

        if apply_in_place_repair {
            for k in 0..span {
                let u = ((k + 1) as f64) / t_span;
                let h00 = 2.0 * u * u * u - 3.0 * u * u + 1.0;
                let h10 = u * u * u - 2.0 * u * u + u;
                let h01 = -2.0 * u * u * u + 3.0 * u * u;
                let h11 = u * u * u - u * u;
                let rec_f64 = h00 * y1
                    + h10 * t_span * (y2_f64 - y1)
                    + h01 * yr1
                    + h11 * t_span * (yr1 - y_right);
                let reconstructed = if !rec_f64.is_finite() || rec_f64.abs() < 1.0e-15 {
                    0.0_f32
                } else {
                    rec_f64.clamp(-1.48, 1.48) as f32
                };
                let idx = (base + 2 + k) % VX_REC_DECLIP_LOOKAHEAD_FRAMES;
                self.buf[idx] = reconstructed;
            }
        }
        self.cooldown = span;
        out
    }
}

/// Complete decoded or freshly recorded `VXD1` Smart-WAV metadata payload.
#[derive(Clone, Debug, PartialEq)]
pub struct Vxd1ChunkPayload {
    pub format_version: u16,
    pub channels: u16,
    pub sample_rate: u32,
    pub total_frames: u64,
    pub hop_frames: u16,
    pub content_kind: VxRecordedContentKind,
    pub declip_applied_stage0: bool,
    pub clipped_plateau_count: u32,
    pub recommended_headroom_gain: f32,
    pub hop_weights: Vec<Vxd1HopWeights>,
    /// Channel-major min/max peak buckets (`channels * peak_bucket_count`).
    pub peak_buckets_per_channel: Vec<Vec<PeakPairI16>>,
    pub crc32: u32,
}

impl Vxd1ChunkPayload {
    pub fn serialize_chunk_body(&self) -> Vec<u8> {
        let hop_count = self.hop_weights.len() as u32;
        let bucket_count = self
            .peak_buckets_per_channel
            .first()
            .map_or(0_u32, |v| v.len() as u32);
        let ch = usize::from(self.channels);
        let capacity = 36 + (self.hop_weights.len() * 6) + (ch * (bucket_count as usize) * 4) + 4;
        let mut buf = Vec::with_capacity(capacity);

        buf.extend_from_slice(&self.format_version.to_le_bytes());
        buf.extend_from_slice(&self.channels.to_le_bytes());
        buf.extend_from_slice(&self.sample_rate.to_le_bytes());
        buf.extend_from_slice(&self.total_frames.to_le_bytes());
        buf.extend_from_slice(&self.hop_frames.to_le_bytes());
        buf.push(self.content_kind as u8);
        buf.push(u8::from(self.declip_applied_stage0));
        buf.extend_from_slice(&self.clipped_plateau_count.to_le_bytes());
        buf.extend_from_slice(&self.recommended_headroom_gain.to_le_bytes());
        buf.extend_from_slice(&hop_count.to_le_bytes());
        buf.extend_from_slice(&bucket_count.to_le_bytes());

        for w in &self.hop_weights {
            buf.extend_from_slice(&w.vocal_u16.to_le_bytes());
            buf.extend_from_slice(&w.transient_u16.to_le_bytes());
            buf.extend_from_slice(&w.residual_u16.to_le_bytes());
        }
        for c in 0..ch {
            let chan_peaks = self
                .peak_buckets_per_channel
                .get(c)
                .map_or(&[][..], Vec::as_slice);
            for i in 0..(bucket_count as usize) {
                let pair = chan_peaks.get(i).copied().unwrap_or(PeakPairI16 {
                    min_q15: 0,
                    max_q15: 0,
                });
                buf.extend_from_slice(&pair.min_q15.to_le_bytes());
                buf.extend_from_slice(&pair.max_q15.to_le_bytes());
            }
        }

        let crc = ieee_crc32(&buf);
        buf.extend_from_slice(&crc.to_le_bytes());
        buf
    }

    pub fn deserialize_chunk_body(bytes: &[u8]) -> Result<Self, VxRecordError> {
        if bytes.len() < 40 {
            return Err(VxRecordError::MalformedWavContainer(String::from(
                "VXD1 chunk shorter than 40-byte header + CRC32",
            )));
        }
        let body_end = bytes.len() - 4;
        let expected_crc = read_u32_le(bytes, body_end)?;
        let actual_crc = ieee_crc32(&bytes[..body_end]);
        if expected_crc != actual_crc {
            return Err(VxRecordError::Vxd1CrcMismatch {
                expected: expected_crc,
                actual: actual_crc,
            });
        }

        let format_version = read_u16_le(bytes, 0)?;
        let channels = read_u16_le(bytes, 2)?;
        if channels == 0 || channels > 64 {
            return Err(VxRecordError::InvalidChannelCount(channels));
        }
        let sample_rate = read_u32_le(bytes, 4)?;
        let total_frames = read_u64_le(bytes, 8)?;
        let hop_frames = read_u16_le(bytes, 16)?;
        let content_kind = VxRecordedContentKind::from_u8(bytes[18]);
        let declip_applied_stage0 = bytes[19] != 0;
        let clipped_plateau_count = read_u32_le(bytes, 20)?;
        let recommended_headroom_gain = f32::from_bits(read_u32_le(bytes, 24)?);
        if !recommended_headroom_gain.is_finite() || recommended_headroom_gain < 0.0 {
            return Err(VxRecordError::MalformedWavContainer(String::from(
                "non-finite or negative VXD1 recommended_headroom_gain",
            )));
        }
        let hop_count = read_u32_le(bytes, 28)? as usize;
        let bucket_count = read_u32_le(bytes, 32)? as usize;

        let ch = usize::from(channels);
        let needed_body = hop_count
            .checked_mul(6)
            .and_then(|h| {
                ch.checked_mul(bucket_count)
                    .and_then(|b| b.checked_mul(4))
                    .and_then(|p| h.checked_add(p))
            })
            .and_then(|payload| payload.checked_add(36))
            .ok_or_else(|| {
                VxRecordError::MalformedWavContainer(String::from("VXD1 chunk count overflow"))
            })?;

        if needed_body != body_end {
            return Err(VxRecordError::MalformedWavContainer(format!(
                "VXD1 payload byte mismatch: expected {needed_body}, found {body_end}"
            )));
        }

        let mut cursor = 36_usize;
        let mut hop_weights = Vec::with_capacity(hop_count);
        for idx in 0..hop_count {
            let vocal_u16 = read_u16_le(bytes, cursor)?;
            let transient_u16 = read_u16_le(bytes, cursor + 2)?;
            let residual_u16 = read_u16_le(bytes, cursor + 4)?;
            cursor += 6;
            let w = Vxd1HopWeights {
                vocal_u16,
                transient_u16,
                residual_u16,
            };
            let sum_u32 = w.sum_u32();
            if sum_u32 != u32::from(VXD1_UNITY_WEIGHT_U16) {
                return Err(VxRecordError::Vxd1UnityInvariantViolation {
                    hop_index: idx,
                    sum_u32,
                });
            }
            hop_weights.push(w);
        }

        let mut peak_buckets_per_channel = Vec::with_capacity(ch);
        for _ in 0..ch {
            let mut buckets = Vec::with_capacity(bucket_count);
            for _ in 0..bucket_count {
                let min_q15 = read_u16_le(bytes, cursor)? as i16;
                let max_q15 = read_u16_le(bytes, cursor + 2)? as i16;
                cursor += 4;
                buckets.push(PeakPairI16 { min_q15, max_q15 });
            }
            peak_buckets_per_channel.push(buckets);
        }

        Ok(Self {
            format_version,
            channels,
            sample_rate,
            total_frames,
            hop_frames,
            content_kind,
            declip_applied_stage0,
            clipped_plateau_count,
            recommended_headroom_gain,
            hop_weights,
            peak_buckets_per_channel,
            crc32: actual_crc,
        })
    }
}

pub(crate) fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, VxRecordError> {
    let slice = bytes.get(offset..offset + 2).ok_or_else(|| {
        VxRecordError::MalformedWavContainer(String::from("unexpected EOF reading u16"))
    })?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

pub(crate) fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, VxRecordError> {
    let slice = bytes.get(offset..offset + 4).ok_or_else(|| {
        VxRecordError::MalformedWavContainer(String::from("unexpected EOF reading u32"))
    })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

pub(crate) fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, VxRecordError> {
    let slice = bytes.get(offset..offset + 8).ok_or_else(|| {
        VxRecordError::MalformedWavContainer(String::from("unexpected EOF reading u64"))
    })?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}
