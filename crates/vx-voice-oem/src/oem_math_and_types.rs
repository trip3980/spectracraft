//! # VectraCraft `vx-voice-oem` — `#![no_std]` Deterministic Intrinsics, 512-Pt FFT & OEM Types (v3.2)
//!
//! SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Commercial OEM Production License: `LICENSE-COMMERCIAL.md`

use core::f32::consts::PI;

/// Wide-crest trajectory de-clipper lookahead (`2.00 ms` @ `48 kHz`).
pub const VX_DECLIP_LOOKAHEAD_SAMPLES: usize = 96;
pub const VX_FFT_LEN: usize = 512;
pub const VX_FFT_HOP: usize = VX_FFT_LEN / 2;
pub const VX_SPECTRUM_BINS: usize = VX_FFT_LEN / 2 + 1;
pub const VX_PITCH_DECIM_SAMPLES: usize = 256;

/// Total pipeline latency (`96` declip + `512` Root-Hann COLA = `608` samples = `12.67 ms` @ `48 kHz`).
pub const VX_TOTAL_LATENCY_SAMPLES: usize = VX_DECLIP_LOOKAHEAD_SAMPLES + VX_FFT_LEN;

// ============================================================================
// Pure `#![no_std]` Deterministic Transcendental & Algebraic Intrinsics
// ============================================================================

#[inline]
pub fn vx_sqrt_f32(x: f32) -> f32 {
    if x.is_nan() || x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return f32::INFINITY;
    }
    let bits = x.to_bits();
    let seed_bits = (bits >> 1) + 0x1FC0_0000;
    let mut y = f32::from_bits(seed_bits);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    0.5 * (y + x / y)
}

#[inline]
pub fn vx_sin_f32(rad: f32) -> f32 {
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
    let turns = (base * inv_two_pi) as i32;
    let mut x = base - (turns as f32) * two_pi;
    if x > PI {
        x -= two_pi;
    } else if x < -PI {
        x += two_pi;
    }
    if x > 0.5 * PI {
        x = PI - x;
    } else if x < -0.5 * PI {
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
pub fn vx_cos_f32(rad: f32) -> f32 {
    vx_sin_f32(rad + 0.5 * PI)
}

#[inline]
pub fn vx_pow10_f32(x: f32) -> f32 {
    if x.is_nan() {
        return 1.0;
    }
    let y = (x * core::f32::consts::LOG2_10).clamp(-60.0, 60.0);
    let int_part = if y >= 0.0 {
        y as i32
    } else {
        let trunc = y as i32;
        if (trunc as f32) > y {
            trunc - 1
        } else {
            trunc
        }
    };
    let frac = y - (int_part as f32);
    let poly = 1.0
        + frac
            * (core::f32::consts::LN_2
                + frac * (0.240_226_5 + frac * (0.055_504_11 + frac * 0.009_618_13)));
    let exp_bits = ((int_part + 127).clamp(1, 254) as u32) << 23;
    poly * f32::from_bits(exp_bits)
}

#[inline]
pub fn vx_ln_f32(x: f32) -> f32 {
    if x.is_nan() {
        return 0.0;
    }
    if x == f32::INFINITY {
        return f32::INFINITY;
    }
    let clamped = if x.is_finite() {
        x.max(1.0e-20)
    } else {
        1.0e-20
    };
    let bits = clamped.to_bits();
    let exp = ((bits >> 23) as i32) - 127;
    let mant = f32::from_bits((bits & 0x007F_FFFF) | 0x3F80_0000);
    let u = (mant - 1.0) / (mant + 1.0);
    let u2 = u * u;
    let ln_mant = 2.0 * u * (1.0 + u2 * ((1.0 / 3.0) + u2 * (1.0 / 5.0)));
    (exp as f32) * core::f32::consts::LN_2 + ln_mant
}

#[inline]
pub fn vx_exp_f32(x: f32) -> f32 {
    vx_pow10_f32(x * core::f32::consts::LOG10_E)
}

// ============================================================================
// Drift-Free In-Place 512-Point Radix-2 Complex FFT / IFFT
// ============================================================================

pub(crate) fn fft_in_place_512(
    re: &mut [f32; VX_FFT_LEN],
    im: &mut [f32; VX_FFT_LEN],
    inverse: bool,
) {
    let mut j = 0_usize;
    for i in 1..VX_FFT_LEN {
        let mut bit = VX_FFT_LEN >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let sign = if inverse { 1.0_f32 } else { -1.0_f32 };
    let mut len = 2_usize;
    while len <= VX_FFT_LEN {
        let half = len >> 1;
        let inv_len = 1.0 / (len as f32);
        for k in 0..half {
            let angle = sign * 2.0 * PI * (k as f32) * inv_len;
            let w_re = vx_cos_f32(angle);
            let w_im = vx_sin_f32(angle);
            let mut base = 0_usize;
            while base < VX_FFT_LEN {
                let even = base + k;
                let odd = even + half;
                let t_re = w_re * re[odd] - w_im * im[odd];
                let t_im = w_re * im[odd] + w_im * re[odd];
                re[odd] = re[even] - t_re;
                im[odd] = im[even] - t_im;
                re[even] += t_re;
                im[even] += t_im;
                base += len;
            }
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (VX_FFT_LEN as f32);
        for k in 0..VX_FFT_LEN {
            re[k] *= inv_n;
            im[k] *= inv_n;
        }
    }
}

// ============================================================================
// OEM C99-Compatible Configuration & Factory Endpoint Presets
// ============================================================================

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxOemEndpointProfile {
    FullRangeLuxurySpeaker = 0,
    MaritimeCompartmentSpeaker = 1,
    CompactTransceiverSpeaker = 2,
    VoiceLoggingRecorder = 3,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VxVoiceOemConfig {
    pub sample_rate_hz: u32,
    /// Physical transducer mechanical excursion high-pass boundary in Hz (`35.0 .. 400.0`).
    pub driver_highpass_hz: f32,
    /// Asymmetric glottal stroke (`82-330 Hz`) + lower-skirt (`115-275 Hz`) completion (`0.0 .. 1.0`).
    pub chest_warmth_gain: f32,
    /// Upper-skirt (`2.65-4.6 kHz`) + continuous orthogonal vowel/consonant overtones (`0.0 .. 1.0`).
    pub intelligibility_tilt_gain: f32,
    /// Self-calibrating `255-3,150 Hz` limiter-dome relaxation & valley clearing (`0.0 .. 1.0`).
    pub compartment_deboom_gain: f32,
    /// 512-point Root-Hann COLA Erlang-3 minimum-statistics noise separation (`0.0 .. 0.995`).
    pub noise_peel_amount: f32,
    /// `1` = preserve `ARINC 714A` SELCAL, `DTMF`, and steady alarm chimes along unity path, `0` = off.
    pub preserve_signaling_tones: u8,
}

impl VxVoiceOemConfig {
    pub fn from_profile(profile: VxOemEndpointProfile, sample_rate_hz: u32) -> Self {
        let safe_sr = sample_rate_hz.clamp(8_000, 96_000);
        match profile {
            VxOemEndpointProfile::FullRangeLuxurySpeaker => Self {
                sample_rate_hz: safe_sr,
                driver_highpass_hz: 45.0,
                chest_warmth_gain: 0.92,
                intelligibility_tilt_gain: 0.90,
                compartment_deboom_gain: 0.90,
                noise_peel_amount: 0.985,
                preserve_signaling_tones: 1,
            },
            VxOemEndpointProfile::MaritimeCompartmentSpeaker => Self {
                sample_rate_hz: safe_sr,
                driver_highpass_hz: 82.0,
                chest_warmth_gain: 0.88,
                intelligibility_tilt_gain: 0.88,
                compartment_deboom_gain: 0.96,
                noise_peel_amount: 0.988,
                preserve_signaling_tones: 1,
            },
            VxOemEndpointProfile::CompactTransceiverSpeaker => Self {
                sample_rate_hz: safe_sr,
                driver_highpass_hz: 250.0,
                chest_warmth_gain: 0.22,
                intelligibility_tilt_gain: 0.90,
                compartment_deboom_gain: 0.92,
                noise_peel_amount: 0.985,
                preserve_signaling_tones: 1,
            },
            VxOemEndpointProfile::VoiceLoggingRecorder => Self {
                sample_rate_hz: safe_sr,
                driver_highpass_hz: 55.0,
                chest_warmth_gain: 0.88,
                intelligibility_tilt_gain: 0.86,
                compartment_deboom_gain: 0.88,
                noise_peel_amount: 0.978,
                preserve_signaling_tones: 1,
            },
        }
    }
}

// ============================================================================
// Denormal-Safe Band-Isolation & Transducer Excursion Boundary Filter
// (Zero peaking/shelving tone EQs exist anywhere in this module.)
// ============================================================================

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct VxBiquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl VxBiquad {
    pub fn highpass(fs: f32, fc: f32, q: f32) -> Self {
        let safe_fs = if fs.is_finite() {
            fs.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let safe_fc = if fc.is_finite() {
            fc.clamp(20.0, safe_fs * 0.45)
        } else {
            100.0
        };
        let safe_q = if q.is_finite() { q.max(0.1) } else { 0.707 };
        let w0 = 2.0 * PI * safe_fc / safe_fs;
        let cos_w0 = vx_cos_f32(w0);
        let alpha = vx_sin_f32(w0) / (2.0 * safe_q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        Self {
            b0: ((1.0 + cos_w0) * 0.5) * inv_a0,
            b1: -(1.0 + cos_w0) * inv_a0,
            b2: ((1.0 + cos_w0) * 0.5) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn lowpass(fs: f32, fc: f32, q: f32) -> Self {
        let safe_fs = if fs.is_finite() {
            fs.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let safe_fc = if fc.is_finite() {
            fc.clamp(35.0, safe_fs * 0.48)
        } else {
            2_000.0
        };
        let safe_q = if q.is_finite() { q.max(0.1) } else { 0.707 };
        let w0 = 2.0 * PI * safe_fc / safe_fs;
        let cos_w0 = vx_cos_f32(w0);
        let alpha = vx_sin_f32(w0) / (2.0 * safe_q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        Self {
            b0: ((1.0 - cos_w0) * 0.5) * inv_a0,
            b1: (1.0 - cos_w0) * inv_a0,
            b2: ((1.0 - cos_w0) * 0.5) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let safe_x = if x.is_finite() {
            x.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let mut y = self.b0 * safe_x + self.z1;
        let mut next_z1 = self.b1 * safe_x - self.a1 * y + self.z2;
        let mut next_z2 = self.b2 * safe_x - self.a2 * y;
        if !y.is_finite() || y.abs() < 1.0e-15 {
            y = 0.0;
        }
        if !next_z1.is_finite() || next_z1.abs() < 1.0e-15 {
            next_z1 = 0.0;
        }
        if !next_z2.is_finite() || next_z2.abs() < 1.0e-15 {
            next_z2 = 0.0;
        }
        self.z1 = next_z1;
        self.z2 = next_z2;
        y
    }
}
