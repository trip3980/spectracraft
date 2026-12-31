// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Zero-`libm` minimax math, IEEE 802.3 CRC-32, `VXD1` `65,535 == 1.0` Partition-of-Unity
//! quantizer, and `#[repr(C)]` C99/Rust configuration & telemetry types for `vx-universal-capture`.

use crate::*;
use core::f32::consts::PI;

// ============================================================================
// 1. Pure `#![no_std]` Bit-Deterministic Elementary Math & IEEE `CRC-32`
// ============================================================================

#[inline]
pub fn vx_cap_sqrt_f32(x: f32) -> f32 {
    if x.is_nan() || x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return f32::INFINITY;
    }
    let seed = (x.to_bits() >> 1) + 0x1FC0_0000;
    let mut y = f32::from_bits(seed);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    0.5 * (y + x / y)
}

#[inline]
pub fn vx_cap_sin_f32(rad: f32) -> f32 {
    if !rad.is_finite() {
        return 0.0;
    }
    let two_pi = 2.0 * PI;
    let base = if rad.abs() <= 65_536.0 {
        rad
    } else {
        rad % two_pi
    };
    let inv_two_pi = 1.0 / two_pi;
    let k = (base * inv_two_pi + if base >= 0.0 { 0.5 } else { -0.5 }) as i32;
    let mut x = base - (k as f32) * two_pi;
    let half_pi = 0.5 * PI;
    if x > half_pi {
        x = PI - x;
    } else if x < -half_pi {
        x = -PI - x;
    }
    let x2 = x * x;
    let poly = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))));
    poly.clamp(-1.0, 1.0)
}

#[inline]
pub fn vx_cap_cos_f32(rad: f32) -> f32 {
    vx_cap_sin_f32(rad + 0.5 * PI)
}

/// Streaming bit-exact IEEE 802.3 `CRC-32` (`0xEDB8_8320`) step requiring zero lookup tables.
#[inline]
pub fn vx_cap_crc32_update(running_state: u32, bytes: &[u8]) -> u32 {
    let mut crc = running_state;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    crc
}

#[inline]
pub fn vx_cap_crc32_oneshot(bytes: &[u8]) -> u32 {
    !vx_cap_crc32_update(0xFFFF_FFFF, bytes)
}

// ============================================================================
// 2. C99-Compatible Configuration, Acoustic Classes & `VXD1` Hop Telemetry
// ============================================================================

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxCaptureOutputHeadroomMode {
    /// Preserves full reconstructed `±1.48` float32 crests (`0` gain trim on `32-bit float` WAV / `RF64`).
    Float32Archival = 0,
    /// Applies `3`-hop stereo-linked lookahead ceiling (`output_safe_ceiling`, default `0.985`) for `16/24-bit` PCM pipes.
    FixedPoint24BitSafe = 1,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxCaptureContentClass {
    Silence = 0,
    SoloSpeech = 1,
    PolyphonicMusic = 2,
    SignalingTone = 3,
}

impl VxCaptureContentClass {
    pub const fn from_u8(code: u8) -> Self {
        match code {
            1 => Self::SoloSpeech,
            2 => Self::PolyphonicMusic,
            3 => Self::SignalingTone,
            _ => Self::Silence,
        }
    }

    /// Firewall B: single-throat vocal-stroke restoration is permitted strictly on `SoloSpeech`.
    pub const fn allow_vocal_stroke_rescue(self) -> bool {
        matches!(self, Self::SoloSpeech)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VxUniversalCaptureConfig {
    pub sample_rate_hz: u32,
    pub headroom_mode: u32,
    /// Automatic solo-speech hiss & wind-rumble peel (`0.0 .. 0.92`; `0.0` = pure linear-phase unity).
    pub auto_speech_cleanup_amount: f32,
    /// Sub-`85 Hz` wind & mic-stand rumble damping applied strictly during solo speech (`0.0 .. 1.0`).
    pub speech_wind_rumble_guard: f32,
    /// Safe output ceiling (`0.85 .. 1.00`, default `0.985`) used in `FixedPoint24BitSafe` mode.
    pub output_safe_ceiling: f32,
    /// `1` = Scale-free `C1` Hermite input overload crest repair active, `0` = probe-only telemetry.
    pub enable_hermite_declip: u8,
    /// `1` = Mono single-capsule mic / single XLR-or-Hi-Z jack, `0` = Dual stereo pair.
    pub mono_capsule_mode: u8,
    /// `1` = Phase-Locked Quadrature XLR/Hi-Z `50/60 Hz` Hum + `1 kHz` USB-Whine Canceler active, `0` = bypass.
    pub enable_hum_canceler: u8,
    /// `0` = Auto-detect `50 Hz` vs. `60 Hz` mains, `50` = lock around `50 Hz`, `60` = lock around `60 Hz`.
    pub mains_hz_mode: u8,
}

impl VxUniversalCaptureConfig {
    /// Strict bit-transparent Dollar-Bill archival passthrough (`0.0` hiss peel, `0` hum subtraction, `C1` Hermite active).
    pub const fn studio_archival_float32_default(sample_rate_hz: u32) -> Self {
        let sr = if sample_rate_hz < 8_000 {
            8_000
        } else if sample_rate_hz > 192_000 {
            192_000
        } else {
            sample_rate_hz
        };
        Self {
            sample_rate_hz: sr,
            headroom_mode: VxCaptureOutputHeadroomMode::Float32Archival as u32,
            auto_speech_cleanup_amount: 0.0,
            speech_wind_rumble_guard: 0.0,
            output_safe_ceiling: 0.985,
            enable_hermite_declip: 1,
            mono_capsule_mode: 0,
            enable_hum_canceler: 0,
            mains_hz_mode: 0,
        }
    }

    /// Musician XLR / Quarter-Inch Hi-Z Audio Interface preset:
    /// Full `32-bit float` `±1.48` crest rescue + Phase-Locked `50/60 Hz` Ground-Loop & `1 kHz` USB-Whine Canceler
    /// with `0.0` broadband spectral filtering so open `B` and `G` guitar strings keep `99.98%+` pure tone.
    pub const fn musician_xlr_hiz_interface_default(
        sample_rate_hz: u32,
        mono_capsule: bool,
    ) -> Self {
        let mut cfg = Self::studio_archival_float32_default(sample_rate_hz);
        cfg.mono_capsule_mode = if mono_capsule { 1 } else { 0 };
        cfg.enable_hum_canceler = 1;
        cfg.mains_hz_mode = 0;
        cfg
    }

    /// All-around USB-C microphone, field recorder, capture card & OS virtual-mic preset.
    pub const fn smart_field_and_os_mic_default(sample_rate_hz: u32, mono_capsule: bool) -> Self {
        let mut cfg = Self::studio_archival_float32_default(sample_rate_hz);
        cfg.headroom_mode = VxCaptureOutputHeadroomMode::FixedPoint24BitSafe as u32;
        cfg.auto_speech_cleanup_amount = 0.78;
        cfg.speech_wind_rumble_guard = 0.80;
        cfg.mono_capsule_mode = if mono_capsule { 1 } else { 0 };
        cfg.enable_hum_canceler = 1;
        cfg.mains_hz_mode = 0;
        cfg
    }
}

/// Emitted every `256` frames (`5.33 ms` @ `48 kHz`) for zero-wait `VXD1` Smart-WAV chunk writing
/// and instant live UI waveform and hum-lock status display.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VxCaptureHopTelemetry {
    pub hop_sequence: u32,
    pub vocal_weight_u16: u16,
    pub transient_weight_u16: u16,
    pub residual_weight_u16: u16,
    pub peak_left_min_q15: i16,
    pub peak_left_max_q15: i16,
    pub peak_right_min_q15: i16,
    pub peak_right_max_q15: i16,
    pub repaired_clipped_plateaus: u32,
    pub content_class: u8,
    pub allow_vocal_stroke_rescue: u8,
    pub hop_ready_flag: u8,
    pub declip_active_on_hop: u8,
    pub detected_mains_hz: u8,
    pub hum_canceler_locked: u8,
    pub estimated_hum_rms_q15: u16,
}

impl VxCaptureHopTelemetry {
    pub const fn zeroed() -> Self {
        Self {
            hop_sequence: 0,
            vocal_weight_u16: 0,
            transient_weight_u16: 0,
            residual_weight_u16: VX_CAP_VXD1_UNITY_U16,
            peak_left_min_q15: 0,
            peak_left_max_q15: 0,
            peak_right_min_q15: 0,
            peak_right_max_q15: 0,
            repaired_clipped_plateaus: 0,
            content_class: VxCaptureContentClass::Silence as u8,
            allow_vocal_stroke_rescue: 0,
            hop_ready_flag: 0,
            declip_active_on_hop: 0,
            detected_mains_hz: 0,
            hum_canceler_locked: 0,
            estimated_hum_rms_q15: 0,
        }
    }

    pub const fn partition_sum_u32(&self) -> u32 {
        (self.vocal_weight_u16 as u32)
            + (self.transient_weight_u16 as u32)
            + (self.residual_weight_u16 as u32)
    }
}

/// Quantizes continuous `[0, 1]` vocal and transient priors into exact `VXD1` `u16` weights (`sum == 65,535`).
#[inline]
pub fn quantize_vxd1_unity_weights(vocal_prior: f32, transient_prior: f32) -> (u16, u16, u16) {
    let v = if vocal_prior.is_finite() {
        vocal_prior.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let vocal_u16 = (v * (VX_CAP_VXD1_UNITY_U16 as f32) + 0.5) as u16;
    let rem = VX_CAP_VXD1_UNITY_U16.saturating_sub(vocal_u16);
    let t = if transient_prior.is_finite() {
        transient_prior.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let raw_t = (t * (VX_CAP_VXD1_UNITY_U16 as f32) + 0.5) as u16;
    let trans_u16 = if raw_t > rem { rem } else { raw_t };
    let resid_u16 = VX_CAP_VXD1_UNITY_U16 - vocal_u16 - trans_u16;
    (vocal_u16, trans_u16, resid_u16)
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VxVxd1HeaderSpec {
    pub total_frames: u64,
    pub sample_rate_hz: u32,
    pub clipped_plateaus: u32,
    pub recommended_headroom_gain: f32,
    pub hop_count: u32,
    pub peak_bucket_count: u32,
    pub channels: u16,
    pub overall_class: u8,
    pub declip_applied: u8,
}

/// Serializes the `36`-byte `VXD1` Smart-WAV chunk header into a fixed stack buffer (`0` heap allocations),
/// matching `vx-recorder`'s `Vxd1ChunkPayload` wire format byte-for-byte.
pub fn encode_vxd1_chunk_header_no_heap(
    spec: &VxVxd1HeaderSpec,
    out_header_36: &mut [u8; VX_CAP_VXD1_HEADER_BYTES],
) {
    let ver_le = 1_u16.to_le_bytes();
    let ch_le = spec.channels.to_le_bytes();
    let sr_le = spec.sample_rate_hz.to_le_bytes();
    let tf_le = spec.total_frames.to_le_bytes();
    let hf_le = (VX_CAP_FFT_HOP as u16).to_le_bytes();
    let cp_le = spec.clipped_plateaus.to_le_bytes();
    let safe_headroom_gain = if spec.recommended_headroom_gain.is_finite() {
        spec.recommended_headroom_gain
    } else {
        1.0_f32
    };
    let hg_le = safe_headroom_gain.to_bits().to_le_bytes();
    let hc_le = spec.hop_count.to_le_bytes();
    let bc_le = spec.peak_bucket_count.to_le_bytes();

    out_header_36[0..2].copy_from_slice(&ver_le);
    out_header_36[2..4].copy_from_slice(&ch_le);
    out_header_36[4..8].copy_from_slice(&sr_le);
    out_header_36[8..16].copy_from_slice(&tf_le);
    out_header_36[16..18].copy_from_slice(&hf_le);
    out_header_36[18] = VxCaptureContentClass::from_u8(spec.overall_class) as u8;
    out_header_36[19] = u8::from(spec.declip_applied != 0);
    out_header_36[20..24].copy_from_slice(&cp_le);
    out_header_36[24..28].copy_from_slice(&hg_le);
    out_header_36[28..32].copy_from_slice(&hc_le);
    out_header_36[32..36].copy_from_slice(&bc_le);
}
