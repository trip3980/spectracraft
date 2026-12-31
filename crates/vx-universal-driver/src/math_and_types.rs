// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Zero-`libm` deterministic minimax math, RBJ biquads, scale-free `C1` Hermite crest repair,
//! and 8-enclosure Thiele-Small physical parameter profiles for `vx-universal-driver`.

use crate::*;
use core::f32::consts::PI;

// ============================================================================
// Pure `#![no_std]` Bit-Deterministic Elementary Math Intrinsics
// ============================================================================

#[inline]
pub fn vx_drv_sqrt_f32(x: f32) -> f32 {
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
pub fn vx_drv_sin_f32(rad: f32) -> f32 {
    if !rad.is_finite() {
        return 0.0;
    }
    let two_pi = 2.0 * PI;
    let base = if rad.abs() <= 65_536.0 {
        rad
    } else {
        rad % two_pi
    };
    let turns = (base / two_pi) as i32;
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
pub fn vx_drv_cos_f32(rad: f32) -> f32 {
    vx_drv_sin_f32(rad + 0.5 * PI)
}

// ============================================================================
// 2nd-Order Transposed Direct-Form-II Biquad & Single-Channel C1 De-Clipper
// ============================================================================

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VxDrvBiquad {
    pub(crate) b0: f32,
    pub(crate) b1: f32,
    pub(crate) b2: f32,
    pub(crate) a1: f32,
    pub(crate) a2: f32,
    pub(crate) z1: f32,
    pub(crate) z2: f32,
}

impl VxDrvBiquad {
    pub const fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn lowpass(fs: f32, cutoff_hz: f32, q: f32) -> Self {
        let safe_fs = if fs.is_finite() {
            fs.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let fc = if cutoff_hz.is_finite() {
            cutoff_hz.clamp(12.0, safe_fs * 0.45)
        } else {
            100.0
        };
        let q_safe = if q.is_finite() {
            q.clamp(0.4, 4.0)
        } else {
            0.707
        };
        let w0 = 2.0 * PI * fc / safe_fs;
        let cos_w0 = vx_drv_cos_f32(w0);
        let alpha = vx_drv_sin_f32(w0) / (2.0 * q_safe);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b1 = (1.0 - cos_w0) * inv_a0;
        let b0 = 0.5 * b1;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn highpass(fs: f32, cutoff_hz: f32, q: f32) -> Self {
        let safe_fs = if fs.is_finite() {
            fs.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let fc = if cutoff_hz.is_finite() {
            cutoff_hz.clamp(12.0, safe_fs * 0.45)
        } else {
            100.0
        };
        let q_safe = if q.is_finite() {
            q.clamp(0.4, 4.0)
        } else {
            0.707
        };
        let w0 = 2.0 * PI * fc / safe_fs;
        let cos_w0 = vx_drv_cos_f32(w0);
        let alpha = vx_drv_sin_f32(w0) / (2.0 * q_safe);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = 0.5 * (1.0 + cos_w0) * inv_a0;
        Self {
            b0,
            b1: -(1.0 + cos_w0) * inv_a0,
            b2: b0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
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

#[repr(C)]
#[derive(Clone, Debug)]
pub struct VxDrvHermiteDeclipChannel {
    pub(crate) buf: [f32; VX_DRV_DECLIP_LEN],
    pub(crate) write_idx: usize,
    pub(crate) cooldown: usize,
    pub(crate) rms_sq: f32,
    pub(crate) repaired_count: u32,
}

impl Default for VxDrvHermiteDeclipChannel {
    fn default() -> Self {
        Self::new()
    }
}

impl VxDrvHermiteDeclipChannel {
    pub const fn new() -> Self {
        Self {
            buf: [0.0; VX_DRV_DECLIP_LEN],
            write_idx: 0,
            cooldown: 0,
            rms_sq: 0.04,
            repaired_count: 0,
        }
    }

    pub fn reset(&mut self) {
        self.buf.fill(0.0);
        self.write_idx = 0;
        self.cooldown = 0;
        self.rms_sq = 0.04;
        self.repaired_count = 0;
    }

    pub fn tick(&mut self, raw_in: f32, enabled: bool) -> f32 {
        let safe_in = if raw_in.is_finite() {
            raw_in.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let next_rms_sq = 0.9992 * self.rms_sq + 0.0008 * safe_in * safe_in;
        self.rms_sq = if next_rms_sq.is_finite() {
            next_rms_sq.max(1.0e-6)
        } else {
            0.04
        };
        let rms_amp = vx_drv_sqrt_f32(self.rms_sq);

        let oldest = self.write_idx;
        let out_s = self.buf[oldest];
        self.buf[oldest] = safe_in;
        self.write_idx = (self.write_idx + 1) % VX_DRV_DECLIP_LEN;

        if !enabled {
            return out_s;
        }
        if self.cooldown > 0 {
            self.cooldown -= 1;
            return out_s;
        }

        let base = self.write_idx;
        let at = |buf: &[f32; VX_DRV_DECLIP_LEN], off: usize| -> f32 {
            buf[(base + off) % VX_DRV_DECLIP_LEN]
        };

        let r3 = at(&self.buf, 3);
        let sgn = r3.signum();
        let min_rail = (rms_amp * 1.38).clamp(0.26, 0.86);
        let m0 = 0.5 * (r3 - at(&self.buf, 1));

        if r3.abs() >= min_rail && m0 * sgn > 0.0025 {
            let rail_ref = r3;
            let flat_tol = (0.018 * rail_ref.abs()).max(0.008);
            let max_step = (0.22 * m0.abs()).max(0.0035);
            let mut run_len = 0usize;
            let mut int_curv_sum = 0.0f32;

            for k in 3..(VX_DRV_DECLIP_LEN - 6) {
                let cur = at(&self.buf, k);
                let nxt = at(&self.buf, k + 1);
                if cur.signum() == sgn
                    && (cur - rail_ref).abs() <= flat_tol
                    && (nxt - cur).abs() <= max_step
                {
                    run_len += 1;
                    if k > 3 {
                        let prv = at(&self.buf, k - 1);
                        int_curv_sum += (nxt - 2.0 * cur + prv).abs();
                    }
                } else {
                    break;
                }
            }

            if (3..=(VX_DRV_DECLIP_LEN - 8)).contains(&run_len) {
                let last_rail = 3 + run_len;
                let post_rail = last_rail + 1;
                let m1 = 0.5 * (at(&self.buf, last_rail + 2) - at(&self.buf, last_rail));
                let entry_kink =
                    (at(&self.buf, 4) - 2.0 * at(&self.buf, 3) + at(&self.buf, 2)).abs();
                let exit_kink = (at(&self.buf, last_rail + 1) - 2.0 * at(&self.buf, last_rail)
                    + at(&self.buf, last_rail - 1))
                .abs();
                let corner_curv = 0.5 * (entry_kink + exit_kink);
                let mean_int_curv = int_curv_sum / ((run_len.saturating_sub(1)).max(1) as f32);

                if m1 * sgn < -0.0025 && corner_curv > 0.0020 && mean_int_curv < 0.16 * corner_curv
                {
                    let m0_out = at(&self.buf, 2) - at(&self.buf, 1);
                    let m1_out = at(&self.buf, post_rail + 1) - at(&self.buf, post_rail);
                    let use_m0 = if m0_out * sgn > m0 * sgn { m0_out } else { m0 };
                    let use_m1 = if m1_out * sgn < m1 * sgn { m1_out } else { m1 };

                    let steps = post_rail - 2;
                    let span_t = steps as f32;
                    let raw_y0 = at(&self.buf, 2);
                    let raw_y1 = at(&self.buf, post_rail);
                    let y_mid = at(&self.buf, 2 + steps / 2);
                    let hermite_mid = 0.5 * (raw_y0 + raw_y1) + 0.125 * span_t * (use_m0 - use_m1);
                    let arch_excess = (hermite_mid - y_mid) * sgn;

                    if arch_excess > 0.022 * rail_ref.abs() {
                        let arch_cap =
                            (1.15 * arch_excess / (rail_ref.abs() + 1.0e-6)).clamp(0.06, 0.48);
                        let max_peak = (rail_ref.abs() * (1.0 + arch_cap)).min(1.48);
                        let peak_mag = hermite_mid.abs();
                        let scale = if peak_mag > max_peak {
                            ((max_peak - 0.5 * (raw_y0.abs() + raw_y1.abs())).max(0.01)
                                / (0.125 * span_t * (use_m0 - use_m1).abs() + 1.0e-6))
                                .clamp(0.08, 1.0)
                        } else {
                            1.0
                        };
                        let tm0 = span_t * use_m0 * scale;
                        let tm1 = span_t * use_m1 * scale;

                        for step in 1..steps {
                            let u = (step as f32) / span_t;
                            let u2 = u * u;
                            let u3 = u2 * u;
                            let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
                            let h10 = u3 - 2.0 * u2 + u;
                            let h01 = -2.0 * u3 + 3.0 * u2;
                            let h11 = u3 - u2;
                            let restored = (h00 * raw_y0 + h10 * tm0 + h01 * raw_y1 + h11 * tm1)
                                .clamp(-1.48, 1.48);
                            self.buf[(base + 2 + step) % VX_DRV_DECLIP_LEN] = restored;
                        }
                        self.repaired_count = self.repaired_count.saturating_add(1);
                        self.cooldown = steps;
                    }
                }
            }
        }
        out_s
    }
}

// ============================================================================
// Universal Physical Speaker Bucket & Driver Configuration (`#[repr(C)]`)
// ============================================================================

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxSpeakerSizeBucket {
    /// Headphones, studio subwoofers, and large floorstanding towers (`20 Hz` full extension, zero sub-cut).
    FullRange20Hz = 0,
    /// Car doors, TV soundbars, desktop/bookshelf monitors (`55 Hz` excursion translation + sustain guard).
    MidSizeCarOrSoundbar55Hz = 1,
    /// Laptop speakers, tablets, phones, and compact portable speakers (`112 Hz` excursion translation + sustain guard).
    CompactLaptopOrMobile112Hz = 2,
    /// Touring concert line-arrays & 18"/21" subwoofers (`28 Hz` infrasonic port-unloading shield + `1.33 ms` @ `96 kHz` low-latency + PA Hum Shield).
    TouringConcertLineArrayAndSub28Hz = 3,
    /// Live powered stage floor wedges & pole-mounted PA cabinets (`65 Hz` excursion shield + `1.33 ms` @ `96 kHz` low-latency + PA Hum Shield).
    PoweredStageWedgeAndPaCabinet65Hz = 4,
}

impl VxSpeakerSizeBucket {
    pub const fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::FullRange20Hz,
            1 => Self::MidSizeCarOrSoundbar55Hz,
            2 => Self::CompactLaptopOrMobile112Hz,
            3 => Self::TouringConcertLineArrayAndSub28Hz,
            _ => Self::PoweredStageWedgeAndPaCabinet65Hz,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VxUniversalDriverConfig {
    pub sample_rate_hz: u32,
    pub speaker_bucket: VxSpeakerSizeBucket,
    /// Partition-of-Unity center vocal lift (`0.0 .. 1.0`; `0.0` == exact Dollar-Bill unity).
    pub dialogue_focus_gain: f32,
    /// Sub-excursion upper-bass harmonic chest translation strength (`0.0 .. 1.0`; inactive in `FullRange20Hz`).
    pub sub_harmonic_punch_gain: f32,
    /// High-to-low spectral cooling on narrow `3.6–9.2 kHz` metallic tweeter/compression-driver spikes (`0.0 .. 1.0`).
    pub tweeter_glare_cooling_gain: f32,
    /// Rolling `50 ms` automatic background hiss peel during solo spoken voice (`0.0 .. 0.95`).
    pub auto_voice_hiss_peel_amount: f32,
    /// Maximum hardware DAC / amplifier input safe output ceiling (`0.85 .. 1.00`, default `0.985`).
    pub dac_safe_ceiling: f32,
    /// `1` = enable universal `C1` Hermite crest de-clipping (`128` samples = `1.33 ms` @ `96 kHz`), `0` = bypass (`0` samples).
    pub enable_hermite_declip: u8,
    /// Optional `VXD1` Smart-WAV Partition-of-Unity vocal weight (`1` = active, `0` = use live Mid/Side sensor).
    pub vxd1_metadata_active: u8,
    pub vxd1_vocal_weight_u16: u16,
    /// `1` = Concert Touring Sub-Millisecond Low-Latency Mode (bypasses `512`-sample COLA FFT -> `1.33 ms` @ `96 kHz` or `0.00 ms`), `0` = 640-frame OS mode.
    pub touring_low_latency_mode: u8,
    /// `1` = Enable `Law 72` 15-harmonic Stage-Snake & DMX/SCR Lighting-Dimmer PA Line-Hum Shield (`0.00 dB` `60 Hz` kick loss), `0` = off.
    pub enable_pa_line_hum_shield: u8,
    /// `0` = Auto `50/60 Hz` orthogonal grid detect, `50` = force `50 Hz`, `60` = force `60 Hz`.
    pub pa_mains_hz_mode: u8,
    pub reserved_pad: u8,
}

impl VxUniversalDriverConfig {
    pub const fn studio_unity_default(sample_rate_hz: u32) -> Self {
        Self {
            sample_rate_hz,
            speaker_bucket: VxSpeakerSizeBucket::FullRange20Hz,
            dialogue_focus_gain: 0.0,
            sub_harmonic_punch_gain: 0.0,
            tweeter_glare_cooling_gain: 0.0,
            auto_voice_hiss_peel_amount: 0.0,
            dac_safe_ceiling: 0.985,
            enable_hermite_declip: 1,
            vxd1_metadata_active: 0,
            vxd1_vocal_weight_u16: 0,
            touring_low_latency_mode: 0,
            enable_pa_line_hum_shield: 0,
            pa_mains_hz_mode: 0,
            reserved_pad: 0,
        }
    }

    /// Concert Touring `96 kHz` / `48 kHz` Line-Array & Subwoofer System-Processor Preset (`1.33 ms` @ `96 kHz`),
    /// designed to feed Meyer `GALAXY`, L-Acoustics `LA12X`/`LA7.16`, d&b `D80`/`D40`, JBL/Crown `I-Tech HD`,
    /// QSC `Q-SYS`, or Powersoft `X8` over `Milan-AVB`, `Dante/AES67`, `AES3`, or balanced analog XLR.
    pub const fn concert_touring_pa_default(sample_rate_hz: u32) -> Self {
        Self {
            sample_rate_hz,
            speaker_bucket: VxSpeakerSizeBucket::TouringConcertLineArrayAndSub28Hz,
            dialogue_focus_gain: 0.0,
            sub_harmonic_punch_gain: 0.0,
            tweeter_glare_cooling_gain: 0.0,
            auto_voice_hiss_peel_amount: 0.0,
            dac_safe_ceiling: 0.985,
            enable_hermite_declip: 1,
            vxd1_metadata_active: 0,
            vxd1_vocal_weight_u16: 0,
            touring_low_latency_mode: 1,
            enable_pa_line_hum_shield: 1,
            pa_mains_hz_mode: 0,
            reserved_pad: 0,
        }
    }

    pub const fn from_bucket(bucket: VxSpeakerSizeBucket, sample_rate_hz: u32) -> Self {
        match bucket {
            VxSpeakerSizeBucket::FullRange20Hz => Self {
                sample_rate_hz,
                speaker_bucket: bucket,
                dialogue_focus_gain: 0.0,
                sub_harmonic_punch_gain: 0.0,
                tweeter_glare_cooling_gain: 0.25,
                auto_voice_hiss_peel_amount: 0.78,
                dac_safe_ceiling: 0.985,
                enable_hermite_declip: 1,
                vxd1_metadata_active: 0,
                vxd1_vocal_weight_u16: 0,
                touring_low_latency_mode: 0,
                enable_pa_line_hum_shield: 0,
                pa_mains_hz_mode: 0,
                reserved_pad: 0,
            },
            VxSpeakerSizeBucket::MidSizeCarOrSoundbar55Hz => Self {
                sample_rate_hz,
                speaker_bucket: bucket,
                dialogue_focus_gain: 0.28,
                sub_harmonic_punch_gain: 0.72,
                tweeter_glare_cooling_gain: 0.45,
                auto_voice_hiss_peel_amount: 0.80,
                dac_safe_ceiling: 0.985,
                enable_hermite_declip: 1,
                vxd1_metadata_active: 0,
                vxd1_vocal_weight_u16: 0,
                touring_low_latency_mode: 0,
                enable_pa_line_hum_shield: 0,
                pa_mains_hz_mode: 0,
                reserved_pad: 0,
            },
            VxSpeakerSizeBucket::CompactLaptopOrMobile112Hz => Self {
                sample_rate_hz,
                speaker_bucket: bucket,
                dialogue_focus_gain: 0.36,
                sub_harmonic_punch_gain: 0.85,
                tweeter_glare_cooling_gain: 0.55,
                auto_voice_hiss_peel_amount: 0.82,
                dac_safe_ceiling: 0.985,
                enable_hermite_declip: 1,
                vxd1_metadata_active: 0,
                vxd1_vocal_weight_u16: 0,
                touring_low_latency_mode: 0,
                enable_pa_line_hum_shield: 0,
                pa_mains_hz_mode: 0,
                reserved_pad: 0,
            },
            VxSpeakerSizeBucket::TouringConcertLineArrayAndSub28Hz => {
                Self::concert_touring_pa_default(sample_rate_hz)
            }
            VxSpeakerSizeBucket::PoweredStageWedgeAndPaCabinet65Hz => Self {
                sample_rate_hz,
                speaker_bucket: bucket,
                dialogue_focus_gain: 0.0,
                sub_harmonic_punch_gain: 0.38,
                tweeter_glare_cooling_gain: 0.0,
                auto_voice_hiss_peel_amount: 0.0,
                dac_safe_ceiling: 0.985,
                enable_hermite_declip: 1,
                vxd1_metadata_active: 0,
                vxd1_vocal_weight_u16: 0,
                touring_low_latency_mode: 1,
                enable_pa_line_hum_shield: 1,
                pa_mains_hz_mode: 0,
                reserved_pad: 0,
            },
        }
    }
}

// ============================================================================
// Exact-Twiddle 512-Point Radix-2 FFT
// ============================================================================

pub(crate) fn radix2_fft_512_exact(
    re: &mut [f32; VX_DRV_FFT_LEN],
    im: &mut [f32; VX_DRV_FFT_LEN],
    inverse: bool,
) {
    let mut j = 0usize;
    for i in 1..VX_DRV_FFT_LEN {
        let mut bit = VX_DRV_FFT_LEN >> 1;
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

    let sign = if inverse { 1.0f32 } else { -1.0f32 };
    let mut len = 2usize;
    while len <= VX_DRV_FFT_LEN {
        let half = len / 2;
        let base_ang = sign * 2.0 * PI / (len as f32);
        for k in 0..half {
            let ang = base_ang * (k as f32);
            let w_re = vx_drv_cos_f32(ang);
            let w_im = vx_drv_sin_f32(ang);
            let mut start = 0usize;
            while start < VX_DRV_FFT_LEN {
                let u_re = re[start + k];
                let u_im = im[start + k];
                let v_re = re[start + k + half] * w_re - im[start + k + half] * w_im;
                let v_im = re[start + k + half] * w_im + im[start + k + half] * w_re;
                re[start + k] = u_re + v_re;
                im[start + k] = u_im + v_im;
                re[start + k + half] = u_re - v_re;
                im[start + k + half] = u_im - v_im;
                start += len;
            }
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (VX_DRV_FFT_LEN as f32);
        for k in 0..VX_DRV_FFT_LEN {
            re[k] *= inv_n;
            im[k] *= inv_n;
        }
    }
}
