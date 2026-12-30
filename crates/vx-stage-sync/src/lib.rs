// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! `vx_stage_sync` — Frame-Rate-Agnostic Cinema, PAL, HFR & Modern 120Hz/240Hz TV
//! Synchronization & SMPTE ST 12-1 / ST 12-3 Linear Timecode (LTC) Engine for `VX-Stage`.
//!
//! Architectural Guarantees (VectraCraft VX & Craft House Rules):
//! - `#![forbid(unsafe_code)]` across the entire module.
//! - Zero non-test `.unwrap()`, `.expect()`, `panic!`, `todo!`, or `unimplemented!`.
//! - Anchored on the `705,600,000 Hz` (`u64` Flicks) rational master clock, dividing
//!   cinema (`23.976`, `24`, `48`), European PAL (`25`, `50`, `100`, `200`), NTSC/Broadcast
//!   (`29.97 DF/NDF`, `30`, `59.94 DF/NDF`, `60`), HFR (`96`, `119.88`, `120`), VR (`90`),
//!   and modern OLED/Mini-LED television refresh rates (`120 Hz`, `144 Hz`, `240 Hz`,
//!   `360 Hz`, `480 Hz`) plus all standard audio sample rates (`8 kHz..192 kHz`) into
//!   exact whole integers with zero remainder over an 829-year `u64` timeline.

#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

use std::fmt;

/// Master rational clock ticks per second (`2^9 * 3^2 * 5^5 * 7^2 = 705,600,000`).
pub const FLICKS_PER_SECOND: u64 = 705_600_000;

/// SMPTE 12M forward 16-bit sync word (`bits 64..80`: `0011_1111_1111_1101` LSB-first -> `0xBFFC` wire / `0x3FFD` canonical).
/// In LSB-first 80-bit shift order (`bit 64` at bit 0 of the 16-bit sync register),
/// the canonical SMPTE sync pattern `0011 1111 1111 1101` (left-to-right bits 64..=79)
/// places `0,0,1,1,1,1,1,1,1,1,1,1,1,1,0,1` into bits `0..16`, which equals `0xBFFC`.
/// Reversed tape/shuttle playback reverses bit arrival order to `0x3FFD`.
pub const LTC_SYNC_FORWARD_LSB_FIRST: u16 = 0xBFFC;
pub const LTC_SYNC_REVERSE_LSB_FIRST: u16 = 0x3FFD;

/// Typed synchronization and timecode errors (never panics on hostile or noisy input).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncError {
    ZeroDenominator,
    ZeroSampleRate,
    InvalidTimecodeField {
        field: &'static str,
        value: u32,
        max: u32,
    },
    UnsupportedDropFrameRate(FrameRateSpec),
    EmptyPtsTable,
    NonMonotonicPts {
        index: usize,
        prev_flicks: u64,
        next_flicks: u64,
    },
    SelfVerificationInvariant(&'static str),
}

impl fmt::Display for SyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDenominator => write!(f, "rational frame rate denominator cannot be zero"),
            Self::ZeroSampleRate => write!(f, "audio sample rate cannot be zero"),
            Self::InvalidTimecodeField { field, value, max } => {
                write!(
                    f,
                    "timecode field {} value {} exceeds maximum {}",
                    field, value, max
                )
            }
            Self::UnsupportedDropFrameRate(rate) => {
                write!(
                    f,
                    "drop-frame timecode is unsupported on rate {}/{}",
                    rate.num, rate.den
                )
            }
            Self::EmptyPtsTable => write!(f, "presentation timestamp table cannot be empty"),
            Self::NonMonotonicPts {
                index,
                prev_flicks,
                next_flicks,
            } => write!(
                f,
                "non-monotonic presentation timestamp at frame {}: {} -> {}",
                index, prev_flicks, next_flicks
            ),
            Self::SelfVerificationInvariant(msg) => {
                write!(f, "sync self-verification invariant failed: {}", msg)
            }
        }
    }
}

impl std::error::Error for SyncError {}

/// Exact rational frame or display refresh rate (`num / den` frames per second).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRateSpec {
    pub num: u64,
    pub den: u64,
    pub drop_frame: bool,
    pub label: &'static str,
}

impl FrameRateSpec {
    pub const FILM_23_976: Self = Self {
        num: 24_000,
        den: 1_001,
        drop_frame: false,
        label: "23.976 fps",
    };
    pub const DCI_24: Self = Self {
        num: 24,
        den: 1,
        drop_frame: false,
        label: "24 fps (DCI)",
    };
    pub const PAL_25: Self = Self {
        num: 25,
        den: 1,
        drop_frame: false,
        label: "25 fps (PAL)",
    };
    pub const NTSC_29_97_DF: Self = Self {
        num: 30_000,
        den: 1_001,
        drop_frame: true,
        label: "29.97 fps DF",
    };
    pub const NTSC_29_97_NDF: Self = Self {
        num: 30_000,
        den: 1_001,
        drop_frame: false,
        label: "29.97 fps NDF",
    };
    pub const BROADCAST_30: Self = Self {
        num: 30,
        den: 1,
        drop_frame: false,
        label: "30 fps",
    };
    pub const HFR_47_952: Self = Self {
        num: 48_000,
        den: 1_001,
        drop_frame: false,
        label: "47.952 fps",
    };
    pub const DCI_HFR_48: Self = Self {
        num: 48,
        den: 1,
        drop_frame: false,
        label: "48 fps (DCI HFR)",
    };
    pub const PAL_HFR_50: Self = Self {
        num: 50,
        den: 1,
        drop_frame: false,
        label: "50 fps (PAL HFR)",
    };
    pub const HFR_59_94_DF: Self = Self {
        num: 60_000,
        den: 1_001,
        drop_frame: true,
        label: "59.94 fps DF",
    };
    pub const HFR_59_94_NDF: Self = Self {
        num: 60_000,
        den: 1_001,
        drop_frame: false,
        label: "59.94 fps NDF",
    };
    pub const HFR_60: Self = Self {
        num: 60,
        den: 1,
        drop_frame: false,
        label: "60 fps",
    };
    pub const VR_90: Self = Self {
        num: 90,
        den: 1,
        drop_frame: false,
        label: "90 Hz (VR)",
    };
    pub const DCI_HFR_96: Self = Self {
        num: 96,
        den: 1,
        drop_frame: false,
        label: "96 fps",
    };
    pub const PAL_VRR_100: Self = Self {
        num: 100,
        den: 1,
        drop_frame: false,
        label: "100 Hz (PAL VRR)",
    };
    pub const HFR_119_88_NDF: Self = Self {
        num: 120_000,
        den: 1_001,
        drop_frame: false,
        label: "119.88 fps",
    };
    pub const TV_HFR_120: Self = Self {
        num: 120,
        den: 1,
        drop_frame: false,
        label: "120 fps / 120 Hz TV",
    };
    pub const DISPLAY_144: Self = Self {
        num: 144,
        den: 1,
        drop_frame: false,
        label: "144 Hz VRR",
    };
    pub const PAL_VRR_200: Self = Self {
        num: 200,
        den: 1,
        drop_frame: false,
        label: "200 Hz (PAL 240-Class VRR)",
    };
    pub const TV_239_76: Self = Self {
        num: 240_000,
        den: 1_001,
        drop_frame: false,
        label: "239.76 Hz",
    };
    pub const TV_240: Self = Self {
        num: 240,
        den: 1,
        drop_frame: false,
        label: "240 Hz Modern TV",
    };

    pub const ALL_KNOWN: &'static [FrameRateSpec] = &[
        Self::FILM_23_976,
        Self::DCI_24,
        Self::PAL_25,
        Self::NTSC_29_97_DF,
        Self::NTSC_29_97_NDF,
        Self::BROADCAST_30,
        Self::HFR_47_952,
        Self::DCI_HFR_48,
        Self::PAL_HFR_50,
        Self::HFR_59_94_DF,
        Self::HFR_59_94_NDF,
        Self::HFR_60,
        Self::VR_90,
        Self::DCI_HFR_96,
        Self::PAL_VRR_100,
        Self::HFR_119_88_NDF,
        Self::TV_HFR_120,
        Self::DISPLAY_144,
        Self::PAL_VRR_200,
        Self::TV_239_76,
        Self::TV_240,
    ];

    /// Exact duration of a single frame in `Flicks` (`0` rounding error on all 21 rates).
    pub fn frame_duration_flicks(&self) -> Result<u64, SyncError> {
        if self.den == 0 || self.num == 0 {
            return Err(SyncError::ZeroDenominator);
        }
        let num_128 = (FLICKS_PER_SECOND as u128) * (self.den as u128);
        Ok((num_128 / (self.num as u128)) as u64)
    }

    /// Floating-point frames per second for telemetry and UI inspectors.
    pub fn as_f64(&self) -> f64 {
        if self.den == 0 {
            return 0.0;
        }
        (self.num as f64) / (self.den as f64)
    }

    /// Nominal integer frames per second (`24`, `25`, `30`, `48`, `50`, `60`, `96`, `100`, `120`, `240`).
    pub fn nominal_fps(&self) -> u32 {
        if self.den == 0 {
            return 24;
        }
        (self.num.saturating_add(self.den / 2) / self.den).min(u32::MAX as u64) as u32
    }

    /// Returns true if this rate uses the European PAL `25 / 50 / 100 / 200` family
    /// (which swaps SMPTE 12M LTC flag bits `27` and `59`).
    pub fn is_pal_family(&self) -> bool {
        matches!(self.nominal_fps(), 25 | 50 | 100 | 200)
    }

    /// SMPTE ST 12-3 super-frame divisor (`1` for `<=30 fps`, `2` for `48/50/60`,
    /// `4` for `96/100/120`, `8` for `240`) so 80-bit LTC carries base BCD `0..29`
    /// while encoding the sub-frame slice cleanly in user/flag metadata.
    pub fn st12_3_subframe_multiplier(&self) -> u32 {
        let nom = self.nominal_fps();
        if nom <= 30 {
            1
        } else if nom <= 60 {
            2
        } else if nom <= 120 {
            4
        } else {
            8
        }
    }

    /// Base SMPTE ST 12-1 super-frame ceiling (`24`, `25`, or `30`).
    pub fn st12_3_superframe_base(&self) -> u32 {
        let mult = self.st12_3_subframe_multiplier();
        (self.nominal_fps() / mult).clamp(1, 30)
    }
}

// ============================================================================
// SECTION 1: SMPTE ST 12-1 (NTSC / Cinema / PAL 25) & ST 12-3 (HFR 48..240)
//            Linear Timecode (LTC) Address, 80-Bit Packer & Manchester Codec
// ============================================================================

/// Decoded SMPTE timecode address supporting both standard `<=30 fps` and
/// `SMPTE ST 12-3` High-Frame-Rate (`48`, `50`, `60`, `96`, `100`, `120`, `240`) sub-frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    /// Full frame index within the second (`0 .. nominal_fps - 1`, e.g. `0..119` at `120 fps`).
    pub frame: u8,
    pub drop_frame: bool,
    pub color_frame: bool,
    /// Preserved 24-bit production user payload (reel / camera ID); top byte reserved for ST 12-3 HFR tag.
    pub user_payload_24: u32,
}

impl SmpteTimecode {
    /// Converts a sequential zero-based frame counter into a valid `HH:MM:SS:FF` address,
    /// including exact SMPTE `29.97` / `59.94` Drop-Frame label skipping (frames `00..mult*2-1`
    /// skipped at the start of every minute except every 10th minute).
    pub fn from_total_frames(
        mut total_frames: u64,
        rate: FrameRateSpec,
    ) -> Result<Self, SyncError> {
        let nom = rate.nominal_fps() as u64;
        if nom == 0 {
            return Err(SyncError::ZeroDenominator);
        }
        if rate.drop_frame {
            let mult = rate.st12_3_subframe_multiplier() as u64;
            let base = rate.st12_3_superframe_base();
            if base != 30 {
                return Err(SyncError::UnsupportedDropFrameRate(rate));
            }
            let drop_per_min = 2u64.saturating_mul(mult); // 2 frames @ 29.97, 4 frames @ 59.94
            let frames_per_10min = nom
                .saturating_mul(600)
                .saturating_sub(9u64.saturating_mul(drop_per_min))
                .max(1);
            let frames_per_min_dropped = nom.saturating_mul(60).saturating_sub(drop_per_min).max(1);

            let d = total_frames / frames_per_10min;
            let m = total_frames % frames_per_10min;
            let extra_drop = if m >= nom.saturating_mul(60) {
                let extra_mins =
                    1u64.saturating_add((m - nom.saturating_mul(60)) / frames_per_min_dropped);
                drop_per_min.saturating_mul(9u64.saturating_mul(d).saturating_add(extra_mins))
            } else {
                drop_per_min.saturating_mul(9u64.saturating_mul(d))
            };
            total_frames = total_frames.saturating_add(extra_drop);
        }

        let ff = (total_frames % nom) as u8;
        let total_secs = total_frames / nom;
        let ss = (total_secs % 60) as u8;
        let total_mins = total_secs / 60;
        let mm = (total_mins % 60) as u8;
        let hh = ((total_mins / 60) % 24) as u8;

        Ok(Self {
            hours: hh,
            minutes: mm,
            seconds: ss,
            frame: ff,
            drop_frame: rate.drop_frame,
            color_frame: false,
            user_payload_24: 0,
        })
    }

    /// Converts `HH:MM:SS:FF` back to an exact zero-based sequential frame index.
    pub fn to_total_frames(&self, rate: FrameRateSpec) -> Result<u64, SyncError> {
        let nom = rate.nominal_fps();
        if self.hours >= 24 {
            return Err(SyncError::InvalidTimecodeField {
                field: "hours",
                value: self.hours as u32,
                max: 23,
            });
        }
        if self.minutes >= 60 {
            return Err(SyncError::InvalidTimecodeField {
                field: "minutes",
                value: self.minutes as u32,
                max: 59,
            });
        }
        if self.seconds >= 60 {
            return Err(SyncError::InvalidTimecodeField {
                field: "seconds",
                value: self.seconds as u32,
                max: 59,
            });
        }
        if (self.frame as u32) >= nom {
            return Err(SyncError::InvalidTimecodeField {
                field: "frame",
                value: self.frame as u32,
                max: nom.saturating_sub(1),
            });
        }

        let total_minutes = (self.hours as u64) * 60 + (self.minutes as u64);
        let mut frames =
            ((total_minutes * 60 + (self.seconds as u64)) * (nom as u64)) + (self.frame as u64);

        if rate.drop_frame {
            let base = rate.st12_3_superframe_base();
            if base != 30 {
                return Err(SyncError::UnsupportedDropFrameRate(rate));
            }
            let mult = rate.st12_3_subframe_multiplier() as u64;
            let drop_per_min = 2 * mult;
            let dropped = drop_per_min * (total_minutes - total_minutes / 10);
            frames = frames.saturating_sub(dropped);
        }
        Ok(frames)
    }

    /// Exact wall-clock timestamp of this frame in `705,600,000 Hz` `Flicks`.
    pub fn to_flicks(&self, rate: FrameRateSpec) -> Result<u64, SyncError> {
        let frame_idx = self.to_total_frames(rate)?;
        let frame_dur = rate.frame_duration_flicks()?;
        Ok(frame_idx.saturating_mul(frame_dur))
    }

    /// Packs this address into an 80-bit `SMPTE ST 12-1 / ST 12-3` LTC word (`u128` bits `0..80`),
    /// honoring the European PAL (`25 / 50 fps`) bit-27 / bit-59 swap and computing the exact
    /// biphase mark parity correction bit so every 80-bit frame contains an even number of `0` bits.
    pub fn encode_ltc_80bit(&self, rate: FrameRateSpec) -> Result<u128, SyncError> {
        let _ = self.to_total_frames(rate)?; // Validate bounds
        let mult = rate.st12_3_subframe_multiplier() as u8;
        let super_frame = self.frame / mult;
        let sub_frame = self.frame % mult; // 0..7 for ST 12-3 HFR up to 240 fps

        let f_units = (super_frame % 10) as u128;
        let f_tens = ((super_frame / 10) & 0x03) as u128;
        let s_units = (self.seconds % 10) as u128;
        let s_tens = ((self.seconds / 10) & 0x07) as u128;
        let m_units = (self.minutes % 10) as u128;
        let m_tens = ((self.minutes / 10) & 0x07) as u128;
        let h_units = (self.hours % 10) as u128;
        let h_tens = ((self.hours / 10) & 0x03) as u128;

        let mut word: u128 = 0;
        // BCD Time Address nibbles (LSB-first at standard SMPTE 12M bit positions)
        word |= f_units & 0x0F;
        word |= (f_tens & 0x03) << 8;
        if self.drop_frame {
            word |= 1u128 << 10;
        }
        if self.color_frame {
            word |= 1u128 << 11;
        }
        word |= (s_units & 0x0F) << 16;
        word |= (s_tens & 0x07) << 24;
        word |= (m_units & 0x0F) << 32;
        word |= (m_tens & 0x07) << 40;
        word |= (h_units & 0x0F) << 48;
        word |= (h_tens & 0x03) << 56;

        // 24-bit production user bits in BG1..BG6 (bits 4..7, 12..15, 20..23, 28..31, 36..39, 44..47)
        let ub = self.user_payload_24 as u128;
        word |= (ub & 0x0F) << 4;
        word |= ((ub >> 4) & 0x0F) << 12;
        word |= ((ub >> 8) & 0x0F) << 20;
        word |= ((ub >> 12) & 0x0F) << 28;
        word |= ((ub >> 16) & 0x0F) << 36;
        word |= ((ub >> 20) & 0x0F) << 44;

        // BG7 (bits 52..55): ST 12-3 sub-frame index (bits 0..3 -> 0..7 for up to 240 fps)
        word |= ((sub_frame as u128) & 0x07) << 52;
        // BG8 (bits 60..63): ST 12-3 multiplier code (0=1x, 1=2x, 2=4x, 3=8x) + PAL tag in bit 62
        let mult_code: u128 = match mult {
            1 => 0,
            2 => 1,
            4 => 2,
            _ => 3,
        };
        let pal_tag: u128 = if rate.is_pal_family() { 1 } else { 0 };
        word |= (mult_code | (pal_tag << 2)) << 60;

        // PAL vs non-PAL Flag & Field-Pair Bit Placement (SMPTE 12M-1 Section 6 / Section 7):
        // - Non-PAL (24 / 29.97 / 30 / 48 / 60 / 120 / 240):
        //   Bit 27 = Biphase Mark Phase Correction, Bit 43 = BGF0, Bit 59 = BGF2 / Field-Pair LSB
        // - PAL (25 / 50 / 100 / 200):
        //   Bit 27 = BGF0, Bit 43 = BGF2, Bit 59 = Biphase Mark Phase Correction
        let parity_bit_pos: u32 = if rate.is_pal_family() {
            if self.user_payload_24 != 0 {
                word |= 1u128 << 27; // PAL BGF0
            }
            59
        } else {
            if self.user_payload_24 != 0 {
                word |= 1u128 << 43; // Non-PAL BGF0
            }
            if mult >= 2 && (sub_frame & 1) == 1 {
                word |= 1u128 << 59; // SMPTE 12M-1 59.94/60 frame-pair flag
            }
            27
        };

        // Sync word at bits 64..80
        word |= (LTC_SYNC_FORWARD_LSB_FIRST as u128) << 64;

        // Biphase mark polarity correction: total count of `0` bits across 0..80 MUST be even
        // so every frame starts at consistent AC phase without DC drift.
        let ones_count = (word & ((1u128 << 80) - 1)).count_ones();
        let zeros_count = 80 - ones_count;
        if !zeros_count.is_multiple_of(2) {
            word |= 1u128 << parity_bit_pos;
        }
        Ok(word)
    }

    /// Unpacks an 80-bit `SMPTE ST 12-1 / ST 12-3` LTC word back into `SmpteTimecode` + PAL/HFR metadata.
    pub fn decode_ltc_80bit(word: u128) -> Result<(Self, u8, bool), SyncError> {
        let f_units = (word & 0x0F) as u8;
        let f_tens = ((word >> 8) & 0x03) as u8;
        let super_frame = f_tens * 10 + f_units;

        let drop_frame = ((word >> 10) & 1) != 0;
        let color_frame = ((word >> 11) & 1) != 0;

        let s_units = ((word >> 16) & 0x0F) as u8;
        let s_tens = ((word >> 24) & 0x07) as u8;
        let seconds = s_tens * 10 + s_units;

        let m_units = ((word >> 32) & 0x0F) as u8;
        let m_tens = ((word >> 40) & 0x07) as u8;
        let minutes = m_tens * 10 + m_units;

        let h_units = ((word >> 48) & 0x0F) as u8;
        let h_tens = ((word >> 56) & 0x03) as u8;
        let hours = h_tens * 10 + h_units;

        if hours >= 24 {
            return Err(SyncError::InvalidTimecodeField {
                field: "hours",
                value: hours as u32,
                max: 23,
            });
        }
        if minutes >= 60 {
            return Err(SyncError::InvalidTimecodeField {
                field: "minutes",
                value: minutes as u32,
                max: 59,
            });
        }
        if seconds >= 60 {
            return Err(SyncError::InvalidTimecodeField {
                field: "seconds",
                value: seconds as u32,
                max: 59,
            });
        }

        let mut ub: u32 = 0;
        ub |= ((word >> 4) & 0x0F) as u32;
        ub |= (((word >> 12) & 0x0F) as u32) << 4;
        ub |= (((word >> 20) & 0x0F) as u32) << 8;
        ub |= (((word >> 28) & 0x0F) as u32) << 12;
        ub |= (((word >> 36) & 0x0F) as u32) << 16;
        ub |= (((word >> 44) & 0x0F) as u32) << 20;

        let sub_frame = ((word >> 52) & 0x07) as u8;
        let bg8 = ((word >> 60) & 0x0F) as u8;
        let mult: u8 = match bg8 & 0x03 {
            0 => 1,
            1 => 2,
            2 => 4,
            _ => 8,
        };
        let is_pal = ((bg8 >> 2) & 1) != 0;
        let full_frame = super_frame.saturating_mul(mult).saturating_add(sub_frame);

        Ok((
            Self {
                hours,
                minutes,
                seconds,
                frame: full_frame,
                drop_frame,
                color_frame,
                user_payload_24: ub,
            },
            mult,
            is_pal,
        ))
    }
}

/// Generates a band-softened Bi-Phase Mark (Manchester) audio waveform (`f32`) for a sequence
/// of SMPTE LTC frames at any audio sample rate (`44.1 kHz`, `48 kHz`, `96 kHz`, `192 kHz`).
pub struct LtcBiphaseEncoder {
    sample_rate_hz: f64,
    phase_accum_bits: f64,
    level: f32,
}

impl LtcBiphaseEncoder {
    pub fn new(sample_rate_hz: u32) -> Result<Self, SyncError> {
        if sample_rate_hz == 0 {
            return Err(SyncError::ZeroSampleRate);
        }
        Ok(Self {
            sample_rate_hz: sample_rate_hz as f64,
            phase_accum_bits: 0.0,
            level: -0.75,
        })
    }

    /// Appends one encoded 80-bit SMPTE LTC audio frame into `out_samples`.
    /// Note: For rates `> 60 fps` (such as `120` or `240`), physical analog LTC audio lines run
    /// at the base super-frame rate (`24 / 25 / 30` frames/sec) while digital/AES3 ATC carries
    /// every sub-frame; callers can encode either super-frame wire speed or direct full-rate
    /// high-sample-rate digital LTC!
    pub fn encode_frame(
        &mut self,
        tc: &SmpteTimecode,
        rate: FrameRateSpec,
        out_samples: &mut Vec<f32>,
    ) -> Result<(), SyncError> {
        let word = tc.encode_ltc_80bit(rate)?;
        let bits_per_sec = 80.0 * rate.as_f64();
        let half_bits_per_sample = (2.0 * bits_per_sec) / self.sample_rate_hz;

        // Emit ~4 lead-in samples on a brand-new stream so the very first edge has a clean baseline
        if out_samples.is_empty() {
            for _ in 0..4 {
                out_samples.push(self.level);
            }
        }
        for cur_half_bit in 0..160usize {
            let bit_idx = cur_half_bit / 2;
            let is_second_half = (cur_half_bit % 2) == 1;
            let bit_val = ((word >> bit_idx) & 1) as u8;
            if !is_second_half {
                // Start of a new bit period: ALWAYS transition in Bi-Phase Mark!
                self.level = -self.level;
            } else if bit_val == 1 {
                // Midpoint of a `1` bit: second transition! (`0` bit holds level steady)
                self.level = -self.level;
            }
            while self.phase_accum_bits < 1.0 {
                out_samples.push(self.level);
                self.phase_accum_bits += half_bits_per_sample;
            }
            self.phase_accum_bits -= 1.0;
        }
        Ok(())
    }

    /// Flushes the final Manchester boundary transition level into `out_samples` at the end of a stream.
    pub fn flush_tail(&mut self, out_samples: &mut Vec<f32>) {
        self.level = -self.level;
        for _ in 0..4 {
            out_samples.push(self.level);
        }
    }
}

/// Decoded LTC frame event emitted by `LtcBiphaseDecoder`.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedLtcEvent {
    pub timecode: SmpteTimecode,
    pub sample_end_index: u64,
    pub reverse_direction: bool,
    pub detected_rate: Option<FrameRateSpec>,
}

/// Self-clocking Bi-Phase Mark (Manchester) SMPTE LTC audio stream decoder with
/// automatic 13+ rate classification (including PAL `25/50`, `23.976` vs `24`, `29.97 DF/NDF` vs `30`, `60`, `120`).
pub struct LtcBiphaseDecoder {
    sample_rate_hz: f64,
    total_samples_seen: u64,
    prev_sign: bool,
    samples_since_edge: u64,
    est_bit_samples: f64,
    waiting_second_half: bool,
    shift_reg_80: u128,
    bits_collected: u32,
    last_sync_sample: Option<u64>,
    frame_intervals: [u64; 12],
    interval_count: usize,
    interval_cursor: usize,
}

impl LtcBiphaseDecoder {
    pub fn new(sample_rate_hz: u32) -> Result<Self, SyncError> {
        if sample_rate_hz == 0 {
            return Err(SyncError::ZeroSampleRate);
        }
        // Initial guess ~24 fps -> 80 * 24 = 1920 bits/sec
        let init_bit = (sample_rate_hz as f64) / 1920.0;
        Ok(Self {
            sample_rate_hz: sample_rate_hz as f64,
            total_samples_seen: 0,
            prev_sign: false,
            samples_since_edge: 0,
            est_bit_samples: init_bit,
            waiting_second_half: false,
            shift_reg_80: 0,
            bits_collected: 0,
            last_sync_sample: None,
            frame_intervals: [0; 12],
            interval_count: 0,
            interval_cursor: 0,
        })
    }

    /// Feeds a chunk of audio samples (`f32`) from a projector or camera LTC line and returns
    /// any completed, sync-verified `DecodedLtcEvent` frames.
    pub fn push_samples(&mut self, samples: &[f32]) -> Vec<DecodedLtcEvent> {
        let mut events = Vec::new();
        for &s in samples {
            // Hysteresis zero-crossing sign check
            let sign = if s > 0.05 {
                true
            } else if s < -0.05 {
                false
            } else {
                self.prev_sign
            };
            self.total_samples_seen += 1;
            self.samples_since_edge += 1;

            if sign != self.prev_sign {
                self.prev_sign = sign;
                let dt = self.samples_since_edge as f64;
                self.samples_since_edge = 0;

                // Adaptive threshold between short half-bit (0.5 * T_bit) and full-bit (1.0 * T_bit)
                let threshold = 0.75 * self.est_bit_samples;
                if dt > 3.5 * self.est_bit_samples || dt < 0.15 * self.est_bit_samples {
                    // Wild dropout or startup transient: re-seed bit duration estimate
                    self.est_bit_samples =
                        (0.85 * self.est_bit_samples + 0.15 * dt).clamp(2.0, 500.0);
                    self.waiting_second_half = false;
                    continue;
                }

                if dt >= threshold {
                    // Full-period transition -> decoded `0` bit!
                    self.est_bit_samples = 0.92 * self.est_bit_samples + 0.08 * dt;
                    self.waiting_second_half = false;
                    if let Some(ev) = self.push_decoded_bit(0) {
                        events.push(ev);
                    }
                } else if self.waiting_second_half {
                    // Second short half-period transition -> completed `1` bit!
                    self.est_bit_samples = 0.92 * self.est_bit_samples + 0.08 * (2.0 * dt);
                    self.waiting_second_half = false;
                    if let Some(ev) = self.push_decoded_bit(1) {
                        events.push(ev);
                    }
                } else {
                    // First short half-period transition of a `1` bit
                    self.waiting_second_half = true;
                }
            }
        }
        events
    }

    fn push_decoded_bit(&mut self, bit: u8) -> Option<DecodedLtcEvent> {
        self.shift_reg_80 = (self.shift_reg_80 >> 1) | ((bit as u128) << 79);
        self.bits_collected = self.bits_collected.saturating_add(1);
        if self.bits_collected < 80 {
            return None;
        }

        let top_sync = ((self.shift_reg_80 >> 64) & 0xFFFF) as u16;
        let is_forward = top_sync == LTC_SYNC_FORWARD_LSB_FIRST;
        let is_reverse = top_sync == LTC_SYNC_REVERSE_LSB_FIRST;
        if !is_forward && !is_reverse {
            return None;
        }

        let word = if is_forward {
            self.shift_reg_80
        } else {
            reverse_80_bits(self.shift_reg_80)
        };
        self.bits_collected = 0;

        let now_sample = self.total_samples_seen;
        if let Some(prev_sync) = self.last_sync_sample {
            let delta = now_sample.saturating_sub(prev_sync);
            self.frame_intervals[self.interval_cursor] = delta;
            self.interval_cursor = (self.interval_cursor + 1) % self.frame_intervals.len();
            if self.interval_count < self.frame_intervals.len() {
                self.interval_count += 1;
            }
        }
        self.last_sync_sample = Some(now_sample);

        let Ok((tc, hfr_mult, is_pal_hint)) = SmpteTimecode::decode_ltc_80bit(word) else {
            return None;
        };

        let detected_rate = self.classify_rate(tc.drop_frame, hfr_mult, is_pal_hint);
        Some(DecodedLtcEvent {
            timecode: tc,
            sample_end_index: now_sample,
            reverse_direction: is_reverse,
            detected_rate,
        })
    }

    fn classify_rate(
        &self,
        drop_frame: bool,
        hfr_mult: u8,
        is_pal_hint: bool,
    ) -> Option<FrameRateSpec> {
        if self.interval_count < 4 {
            return None;
        }
        let sum: u64 = self.frame_intervals.iter().take(self.interval_count).sum();
        let avg_samples = (sum as f64) / (self.interval_count as f64);
        if avg_samples <= 1.0 {
            return None;
        }
        let measured_wire_fps = self.sample_rate_hz / avg_samples;

        let mut best: Option<FrameRateSpec> = None;
        let mut best_err = f64::MAX;
        for &cand in FrameRateSpec::ALL_KNOWN {
            if cand.drop_frame != drop_frame {
                continue;
            }
            if cand.st12_3_subframe_multiplier() != (hfr_mult as u32) {
                continue;
            }
            if is_pal_hint && !cand.is_pal_family() {
                continue;
            }
            let cand_fps = cand.as_f64();
            let rel_err = ((measured_wire_fps - cand_fps) / cand_fps).abs();
            if rel_err < best_err {
                best_err = rel_err;
                best = Some(cand);
            }
        }
        best
    }
}

fn reverse_80_bits(word: u128) -> u128 {
    let mut out: u128 = 0;
    for i in 0..80 {
        if ((word >> i) & 1) != 0 {
            out |= 1u128 << (79 - i);
        }
    }
    out
}

// ============================================================================
// SECTION 2: Modern 120 Hz / 144 Hz / 240 Hz Television Cadence, PAL QMS-VRR,
//            and HDMI eARC Motion-Interpolation Lip-Sync Delay Adapter
// ============================================================================

/// Describes how a modern television panel (`60 Hz`, `100 Hz`, `120 Hz`, `144 Hz`, `200 Hz`, `240 Hz`)
/// presents a movie frame rate and how `VX-Stage` compensates audio timing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TvRefreshCadence {
    /// Exact integer pulldown (`5:5` for `24p@120Hz`, `10:10` for `24p@240Hz`, `5:5` for `48p@240Hz`,
    /// `4:4` for `25p@100Hz` or `30p@120Hz`, `8:8` for `25p@200Hz` or `30p@240Hz`). Zero judder!
    ExactIntegerPulldown { repeats_per_frame: u32 },
    /// Panel lacks native integer multiple (e.g. `PAL 25p` on fixed `120 Hz` or `240 Hz`, or `48p` on `120 Hz`),
    /// recommending HDMI 2.1 `QMS-VRR` target rate (`100 Hz`, `200 Hz`, or `96/144 Hz`) when VRR is available!
    RecommendQmsVrrTarget { optimal_vrr_hz: FrameRateSpec },
    /// Fixed panel without VRR falling back to asymmetric cadence (`3:2` for `24p@60Hz` or `5:5:5:5:4` for `PAL 25p@120Hz`).
    AsymmetricPulldownFallback { min_repeats: u32, max_repeats: u32 },
}

/// Distinguishes wall-clock-preserving frame conversion (`1.0x` audio speed) from
/// frame-for-frame projector pull-up / PAL telecine (`v = new_fps / old_fps` at `0.00 cents` pitch shift).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineSpeedStrategy {
    /// Movie wall-clock duration stayed constant (e.g. `24p` movie shown on `120 Hz` / `240 Hz` TV,
    /// `30/60 fps` frame-interpolated stream, or `VFR` video): play audio at `1.0x` wall-clock speed!
    KeepWallClockUnity,
    /// Identical picture frame count projected faster or slower (e.g. `23.976 -> 24.000` DCI theatre
    /// conform or `24 -> 25` European PAL broadcast speedup): scale gesture velocity by `num / den`
    /// while keeping acoustic resonator pitch locked at `1.0x` (`0.00 cents` pitch shift)!
    FrameForFramePull { num: u64, den: u64 },
}

/// Modern TV & Cinema Display Negotiation Result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplaySyncPlan {
    pub cadence: TvRefreshCadence,
    pub speed_strategy: TimelineSpeedStrategy,
    /// Total audio delay offset in `Flicks` accounting for HDMI 2.1 `eARC` + `120/240 Hz` motion-interpolation lookahead.
    pub audio_delay_offset_flicks: u64,
}

/// Negotiates optimal cadence, timeline speed strategy, and lip-sync delay compensation
/// for any combination of movie content rate and modern TV / projector refresh rate.
#[allow(clippy::too_many_arguments)]
pub fn negotiate_display_sync(
    vxs_authored_duration_flicks: u64,
    vxs_authored_frames: Option<u64>,
    content_rate: FrameRateSpec,
    video_container_duration_flicks: u64,
    video_container_frames: Option<u64>,
    panel_refresh_hz: FrameRateSpec,
    panel_supports_qms_vrr: bool,
    hdmi_earc_video_latency_ms: u32,
    motion_interpolation_enabled: bool,
) -> Result<DisplaySyncPlan, SyncError> {
    let content_df = content_rate.frame_duration_flicks()?;
    let panel_df = panel_refresh_hz.frame_duration_flicks()?;

    // 1. Determine TV / Projector refresh cadence
    let cadence = if panel_df > 0 && content_df >= panel_df && (content_df % panel_df) == 0 {
        TvRefreshCadence::ExactIntegerPulldown {
            repeats_per_frame: (content_df / panel_df) as u32,
        }
    } else if panel_supports_qms_vrr {
        // Pick exact integer-multiple VRR refresh ceiling <= panel's max refresh capability
        let panel_max = panel_refresh_hz.nominal_fps();
        let optimal_vrr_hz = if content_rate.is_pal_family() {
            if panel_max >= 200 {
                FrameRateSpec::PAL_VRR_200
            } else {
                FrameRateSpec::PAL_VRR_100
            }
        } else if content_rate.nominal_fps() == 48 && (144..240).contains(&panel_max) {
            FrameRateSpec::DISPLAY_144 // 144 Hz = 3 x 48 fps exact!
        } else if panel_max >= 240 {
            FrameRateSpec::TV_240
        } else {
            FrameRateSpec::TV_HFR_120
        };
        TvRefreshCadence::RecommendQmsVrrTarget { optimal_vrr_hz }
    } else {
        let min_rep = (content_df / panel_df.max(1)).max(1) as u32;
        TvRefreshCadence::AsymmetricPulldownFallback {
            min_repeats: min_rep,
            max_repeats: min_rep + 1,
        }
    };

    // 2. Determine whether audio runs at 1.0x wall-clock unity or frame-for-frame pull-up/down
    let one_frame_tol = content_df;
    let speed_strategy = if vxs_authored_duration_flicks.abs_diff(video_container_duration_flicks)
        <= one_frame_tol
    {
        TimelineSpeedStrategy::KeepWallClockUnity
    } else if let (Some(n_vxs), Some(n_vid)) = (vxs_authored_frames, video_container_frames) {
        if n_vxs == n_vid && video_container_duration_flicks > 0 {
            TimelineSpeedStrategy::FrameForFramePull {
                num: vxs_authored_duration_flicks,
                den: video_container_duration_flicks,
            }
        } else {
            TimelineSpeedStrategy::KeepWallClockUnity
        }
    } else {
        TimelineSpeedStrategy::KeepWallClockUnity
    };

    // 3. Compute HDMI eARC + 120/240 Hz Motion-Smoothing lookahead audio delay (clamped to <= 500 ms)
    //    When a 120Hz/240Hz TV activates motion interpolation without reporting full eARC delay,
    //    the TV buffers at least 2 source frames to interpolate intermediate frames.
    let clamped_earc_ms = hdmi_earc_video_latency_ms.min(500) as u64;
    let mut audio_delay_offset_flicks = (clamped_earc_ms * FLICKS_PER_SECOND) / 1_000;
    if motion_interpolation_enabled && hdmi_earc_video_latency_ms == 0 {
        audio_delay_offset_flicks =
            audio_delay_offset_flicks.saturating_add(content_df.saturating_mul(2));
    }

    Ok(DisplaySyncPlan {
        cadence,
        speed_strategy,
        audio_delay_offset_flicks,
    })
}

// ============================================================================
// SECTION 3: Frame-Agnostic Continuous Clock, VFR PTS Follower & Zero-Warble PLL
// ============================================================================

/// Output command passed to the `VectraCraft VX` 19-mode resonator on each audio block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResonatorTransportState {
    /// Exact source gesture position in `705,600,000 Hz` `Flicks` (delayed by display latency offset).
    pub source_position_flicks: u64,
    /// Instantaneous timeline velocity `v = d(tau)/dt` (scales modal sustain `sigma * v^gamma`).
    pub timeline_velocity: f64,
    /// Acoustic pitch multiplier (`1.0` = `0.0000 cents` pitch warble regardless of projector drift!).
    pub acoustic_pitch_ratio: f64,
}

/// Critically damped (`zeta = 1.0`) frame-agnostic player clock supporting:
/// 1. Fixed/Auto rational rates (`23.976`, `24`, `PAL 25`, `29.97`, `30`, `48`, `PAL 50`, `60`, `120`, `240`),
/// 2. Arbitrary Variable Frame Rate (`VFR` / dynamic `24 <-> 48 <-> 120` HFR) `PTS` tables, and
/// 3. Live external `SMPTE LTC` / projector timecode chasing with zero pitch warble.
pub struct VxStageSyncClock {
    sample_rate_hz: u64,
    flicks_per_sample: u64,
    wall_clock_flicks: u64,
    source_pos_flicks_f64: f64,
    nominal_velocity: f64,
    pll_velocity_integrator: f64,
    pll_command_velocity: f64,
    display_delay_flicks: u64,
    pll_omega_n: f64,
}

impl VxStageSyncClock {
    pub fn new(sample_rate_hz: u32, plan: &DisplaySyncPlan) -> Result<Self, SyncError> {
        if sample_rate_hz == 0 {
            return Err(SyncError::ZeroSampleRate);
        }
        let fs = sample_rate_hz as u64;
        let flicks_per_sample = FLICKS_PER_SECOND / fs;
        let nominal_velocity = match plan.speed_strategy {
            TimelineSpeedStrategy::KeepWallClockUnity => 1.0,
            TimelineSpeedStrategy::FrameForFramePull { num, den } => {
                if den == 0 {
                    1.0
                } else {
                    (num as f64) / (den as f64)
                }
            }
        };
        Ok(Self {
            sample_rate_hz: fs,
            flicks_per_sample,
            wall_clock_flicks: 0,
            source_pos_flicks_f64: 0.0,
            nominal_velocity,
            pll_velocity_integrator: nominal_velocity,
            pll_command_velocity: nominal_velocity,
            display_delay_flicks: plan.audio_delay_offset_flicks,
            pll_omega_n: 2.5, // Critically damped 2.5 rad/s loop bandwidth
        })
    }

    /// Returns the active hardware audio sample rate in Hertz.
    pub fn sample_rate_hz(&self) -> u64 {
        self.sample_rate_hz
    }

    /// Updates live HDMI `eARC` / TV motion-smoothing display latency on the fly without glitches.
    pub fn set_display_delay_ms(&mut self, delay_ms: u32) {
        let clamped = delay_ms.min(500) as u64;
        self.display_delay_flicks = (clamped * FLICKS_PER_SECOND) / 1_000;
    }

    /// Advances the audio engine by `num_samples` in free-running or container-locked mode.
    pub fn advance_audio_block(&mut self, num_samples: u64) -> ResonatorTransportState {
        let block_wall_flicks = num_samples.saturating_mul(self.flicks_per_sample);
        self.wall_clock_flicks = self.wall_clock_flicks.saturating_add(block_wall_flicks);
        self.source_pos_flicks_f64 += (block_wall_flicks as f64) * self.pll_command_velocity;

        let delayed_pos =
            (self.source_pos_flicks_f64 as u64).saturating_sub(self.display_delay_flicks);
        ResonatorTransportState {
            source_position_flicks: delayed_pos,
            timeline_velocity: self.pll_command_velocity,
            acoustic_pitch_ratio: 1.0, // Strict 0.0000-cent pitch invariance!
        }
    }

    /// Feeds an external live projector / SMPTE LTC arrival observation (`external_source_flicks`
    /// observed after `dt_wall_sec` seconds), steering timeline velocity smoothly with critical
    /// damping (`zeta = 1.0`, zero overshoot ringing, zero pitch warble).
    pub fn observe_external_timecode(&mut self, external_source_flicks: u64, dt_wall_sec: f64) {
        if dt_wall_sec <= 0.0 || !dt_wall_sec.is_finite() {
            return;
        }
        let wn = self.pll_omega_n;
        let kp = 2.0 * wn; // 2 * zeta * wn with zeta = 1.0
        let ki = wn * wn;

        let err_sec = ((external_source_flicks as f64) - self.source_pos_flicks_f64)
            / (FLICKS_PER_SECOND as f64);

        // Hard jump only on genuine seek / reel change (> 250 ms jump)
        if err_sec.abs() > 0.250 {
            self.source_pos_flicks_f64 = external_source_flicks as f64;
            self.pll_velocity_integrator = self.nominal_velocity;
            self.pll_command_velocity = self.nominal_velocity;
            return;
        }

        self.pll_velocity_integrator =
            (self.pll_velocity_integrator + ki * err_sec * dt_wall_sec).clamp(0.5, 2.0);
        self.pll_command_velocity = (self.pll_velocity_integrator + kp * err_sec).clamp(0.5, 2.0);
    }
}

/// Variable-Frame-Rate (`VFR`) & Dynamic HFR (`24 <-> 48 <-> 60 <-> 120 <-> 240 fps`) PTS Table Mapper.
pub struct VfrPtsTimeline {
    pts_flicks: Vec<u64>,
}

impl VfrPtsTimeline {
    pub fn from_pts_flicks(pts_flicks: Vec<u64>) -> Result<Self, SyncError> {
        if pts_flicks.is_empty() {
            return Err(SyncError::EmptyPtsTable);
        }
        for i in 1..pts_flicks.len() {
            if pts_flicks[i] < pts_flicks[i - 1] {
                return Err(SyncError::NonMonotonicPts {
                    index: i,
                    prev_flicks: pts_flicks[i - 1],
                    next_flicks: pts_flicks[i],
                });
            }
        }
        Ok(Self { pts_flicks })
    }

    /// Binary-searches the active video frame index and instantaneous frame rate at any `Flicks` timestamp.
    pub fn frame_at_flicks(&self, query_flicks: u64) -> (usize, f64) {
        let idx = match self.pts_flicks.binary_search(&query_flicks) {
            Ok(exact) => exact,
            Err(ins) => ins.saturating_sub(1),
        };
        let clamped_idx = idx.min(self.pts_flicks.len().saturating_sub(1));
        let inst_fps = if clamped_idx + 1 < self.pts_flicks.len() {
            let dt = self.pts_flicks[clamped_idx + 1].saturating_sub(self.pts_flicks[clamped_idx]);
            if dt > 0 {
                (FLICKS_PER_SECOND as f64) / (dt as f64)
            } else {
                0.0
            }
        } else if clamped_idx > 0 {
            let dt = self.pts_flicks[clamped_idx].saturating_sub(self.pts_flicks[clamped_idx - 1]);
            if dt > 0 {
                (FLICKS_PER_SECOND as f64) / (dt as f64)
            } else {
                0.0
            }
        } else {
            24.0
        };
        (clamped_idx, inst_fps)
    }
}

// ============================================================================
// SELF-VERIFICATION ENTRY POINT
// ============================================================================

/// Runs the end-to-end deterministic self-verification suite across all 21 frame and refresh rates
/// without panicking (returns typed `SyncError::SelfVerificationInvariant` on any failure).
pub fn run_sync_self_verification() -> Result<(), SyncError> {
    // 1. Verify exact zero-remainder Flicks divisibility across all 21 cinema, PAL, HFR, and 120Hz/240Hz TV rates
    for &rate in FrameRateSpec::ALL_KNOWN {
        let num_128 = (FLICKS_PER_SECOND as u128) * (rate.den as u128);
        if !(num_128).is_multiple_of(rate.num as u128) {
            return Err(SyncError::SelfVerificationInvariant(
                "non-zero Flicks remainder on known frame rate",
            ));
        }
    }

    // 2. End-to-end SMPTE LTC bi-phase Manchester audio encode -> decode across PAL 25, PAL 50,
    //    23.976, 24, 29.97 DF, 30, 60, and ST 12-3 120 fps!
    let test_rates = [
        FrameRateSpec::FILM_23_976,
        FrameRateSpec::DCI_24,
        FrameRateSpec::PAL_25,
        FrameRateSpec::NTSC_29_97_DF,
        FrameRateSpec::BROADCAST_30,
        FrameRateSpec::PAL_HFR_50,
        FrameRateSpec::HFR_60,
        FrameRateSpec::TV_HFR_120,
    ];
    for &rate in &test_rates {
        let fs = 96_000u32;
        let mut enc = LtcBiphaseEncoder::new(fs)?;
        let mut dec = LtcBiphaseDecoder::new(fs)?;
        let mut pcm = Vec::new();
        let start_frame = 108_000u64; // Past 1-hour mark to exercise Drop-Frame & PAL flags!
        for offset in 0..16 {
            let mut tc = SmpteTimecode::from_total_frames(start_frame + offset, rate)?;
            tc.user_payload_24 = 0x5A_C3_1F;
            enc.encode_frame(&tc, rate, &mut pcm)?;
        }
        let events = dec.push_samples(&pcm);
        if events.len() < 14 {
            return Err(SyncError::SelfVerificationInvariant(
                "fewer than 14 LTC frames decoded across 16-frame burst",
            ));
        }
        let last = &events[events.len() - 1];
        if last.detected_rate != Some(rate) {
            return Err(SyncError::SelfVerificationInvariant(
                "LTC automatic rate detector mismatch",
            ));
        }
        if last.timecode.user_payload_24 != 0x5A_C3_1F {
            return Err(SyncError::SelfVerificationInvariant(
                "24-bit production user payload mismatch",
            ));
        }
    }

    // 3. Verify Modern 120 Hz & 240 Hz TV Cadence + PAL 25p QMS-VRR Negotiation
    let two_hours = 7_200 * FLICKS_PER_SECOND;
    let plan_24_on_240 = negotiate_display_sync(
        two_hours,
        Some(172_800),
        FrameRateSpec::DCI_24,
        two_hours,
        Some(172_800),
        FrameRateSpec::TV_240,
        true,
        85,
        true,
    )?;
    if plan_24_on_240.cadence
        != (TvRefreshCadence::ExactIntegerPulldown {
            repeats_per_frame: 10,
        })
        || plan_24_on_240.speed_strategy != TimelineSpeedStrategy::KeepWallClockUnity
    {
        return Err(SyncError::SelfVerificationInvariant(
            "24p on 240Hz cadence negotiation mismatch",
        ));
    }

    let plan_48_on_240 = negotiate_display_sync(
        two_hours,
        Some(345_600),
        FrameRateSpec::DCI_HFR_48,
        two_hours,
        Some(345_600),
        FrameRateSpec::TV_240,
        false,
        0,
        false,
    )?;
    if plan_48_on_240.cadence
        != (TvRefreshCadence::ExactIntegerPulldown {
            repeats_per_frame: 5,
        })
    {
        return Err(SyncError::SelfVerificationInvariant(
            "48p on 240Hz cadence negotiation mismatch",
        ));
    }

    let plan_pal_on_240_vrr = negotiate_display_sync(
        two_hours,
        Some(180_000),
        FrameRateSpec::PAL_25,
        two_hours,
        Some(180_000),
        FrameRateSpec::TV_240,
        true,
        40,
        false,
    )?;
    if plan_pal_on_240_vrr.cadence
        != (TvRefreshCadence::RecommendQmsVrrTarget {
            optimal_vrr_hz: FrameRateSpec::PAL_VRR_200,
        })
    {
        return Err(SyncError::SelfVerificationInvariant(
            "PAL 25p on 240Hz QMS-VRR negotiation mismatch",
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests;
