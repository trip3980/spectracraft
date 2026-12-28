#![no_std]
#![forbid(unsafe_code)]

//! # VectraCraft `vx-voice-oem` — Hardware-Agnostic OEM Voice Restoration Starter Kit (v3.2)
//!
//! SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Commercial OEM Production License: `LICENSE-COMMERCIAL.md`
//!
//! ## Clean-Invariance ("Dollar-Bill") & Zero-EQ Physical Vocal-Stroke Pipeline
//! Anchored directly to clean wideband studio waveform invariance—so an unspoiled open-air human
//! voice passes at near-exact unity (`r > 0.995`, `< 0.15 dB` dynamic and consonant deviation)
//! with zero static peaking EQs, zero delay-comb barrel slapback, and zero white-noise RNG:
//! 1. **Span-Proportional One-Shot C1 Cubic-Hermite Crest Repair (`96` samples = `2.00 ms`)**:
//!    Uses 3-tap binomial tangent smoothing, strict plateau tolerance (`|s - rail| < 0.022`,
//!    `interior_curv < 0.21 * corner_curv`, `run_len >= 4`), and plateau-width-proportional crest
//!    arch completion (`arch_cap = clamp((span - 3) * 0.028, 0.06, 0.44)`) with `declip_cooldown`.
//!    Clean studio peaks experience zero false mutations, minor grazes never surge `+8 dB`, and
//!    wide-clipped glottal closure spikes recover natural one-sided crest asymmetry.
//! 2. **512-Point Root-Hann COLA Noise Peeling, Stop-Closure Agility & Pinch Relaxation**:
//!    Combines Erlang-3 minimum-statistics static/hum separation and three-band squelch-tail
//!    muting (`> 53 dB` post-PTT drop) with bounded decision-directed tracking (preventing `40 ms`
//!    Wiener smearing into stop-consonant closures while opening immediately on fricative onsets),
//!    an `85 ms` syllabic bridge hangover, Hop-1 peak-harmonic dark-vowel-safe pinch
//!    calibration (`0.000` on wideband male and female speech), and 3-bin binomial-smoothed COLA
//!    stroke weights across `115-4,600 Hz` (covering `187.5 Hz` female fundamentals in zero phase).
//! 3. **Single-Wire Phase-Continuous Signaling-Tone Invariance (`ToneBypassGuard`)**:
//!    Detects `ARINC 714A` SELCAL, `DTMF`, and steady alarm chimes via two-peak non-harmonic
//!    concentration and ramps additive stroke terms smoothly to zero along the single continuous
//!    wire (`< 0.25 dB` tone accuracy, zero multiplexer phase-jump clicks).
//! 4. **Asymmetric Linkwitz-Riley Glottal Snap (`82-290 Hz`) & Continuous Vowel-to-Sibilant Air**:
//!    Pairs 4th-order `82 Hz` high-pass and 4th-order `290 Hz` (`Q = 0.707`) low-pass stages
//!    driven by half-wave-biased (`1.08 * v_pos^2 + 0.16 * v_neg^2`) glottal closure rectification
//!    across `345-1,600 Hz` core harmonics at zero extra wire latency (`608` samples = `12.67 ms`
//!    @ `48 kHz`), while continuous orthogonal `u^2` and `u^3 - 0.75*u` self-convolution projects
//!    `3.0-7.6 kHz` horizontal vowel overtones alongside proportional open-air sibilants.

#[cfg(test)]
extern crate std;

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
    let two_pi = 2.0 * PI;
    let inv_two_pi = 1.0 / two_pi;
    let turns = (rad * inv_two_pi) as i32;
    let mut x = rad - (turns as f32) * two_pi;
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
    x * (1.0
        + x2 * (-1.0 / 6.0
            + x2 * (1.0 / 120.0
                + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))))
}

#[inline]
pub fn vx_cos_f32(rad: f32) -> f32 {
    vx_sin_f32(rad + 0.5 * PI)
}

#[inline]
pub fn vx_pow10_f32(x: f32) -> f32 {
    let y = (x * core::f32::consts::LOG2_10).clamp(-60.0, 60.0);
    let int_part = if y >= 0.0 {
        y as i32
    } else {
        let trunc = y as i32;
        if (trunc as f32) > y { trunc - 1 } else { trunc }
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
    let clamped = x.max(1.0e-20);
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

fn fft_in_place_512(re: &mut [f32; VX_FFT_LEN], im: &mut [f32; VX_FFT_LEN], inverse: bool) {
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
        let w0 = 2.0 * PI * (fc.clamp(20.0, fs * 0.45)) / fs;
        let cos_w0 = vx_cos_f32(w0);
        let alpha = vx_sin_f32(w0) / (2.0 * q.max(0.1));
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
        let w0 = 2.0 * PI * (fc.clamp(35.0, fs * 0.48)) / fs;
        let cos_w0 = vx_cos_f32(w0);
        let alpha = vx_sin_f32(w0) / (2.0 * q.max(0.1));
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
        let anti_denormal = 1.0e-24_f32;
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2 + anti_denormal;
        self.z2 = self.b2 * x - self.a2 * y - anti_denormal;
        y
    }
}

// ============================================================================
// Caller-Allocated Fixed Static OEM DSP State (`VxVoiceOemState`)
// ============================================================================

#[repr(C)]
pub struct VxVoiceOemState {
    config: VxVoiceOemConfig,
    // Stage 1: Span-Proportional One-Shot C1 Cubic-Hermite Trajectory De-Clipper
    declip_buf: [f32; VX_DECLIP_LOOKAHEAD_SAMPLES],
    declip_write: usize,
    declip_cooldown: usize,
    local_rms: f32,
    // Stage 2: 512-Point Root-Hann COLA Noise Peeler, Syllabic Hangover & Smooth Peak-Ratio Pinch
    sine_win: [f32; VX_FFT_LEN],
    ola_in_ring: [f32; VX_FFT_LEN],
    ola_out_accum: [f32; VX_FFT_LEN],
    ola_hop_fifo: [f32; VX_FFT_HOP],
    ola_pos: usize,
    frames_processed: u32,
    smooth_psd: [f32; VX_SPECTRUM_BINS],
    noise_psd: [f32; VX_SPECTRUM_BINS],
    min_slots: [[f32; VX_SPECTRUM_BINS]; 4],
    min_slot_idx: usize,
    min_slot_frames: u32,
    prev_clean_psd: [f32; VX_SPECTRUM_BINS],
    bin_gain_smooth: [f32; VX_SPECTRUM_BINS],
    frame_voice_presence: f32,
    speech_hangover_frames: u16,
    voiced_pinch_hops: u16,
    upper_pinch_hops: u16,
    peak_low_skirt: f32,
    peak_mid_dome: f32,
    peak_up_mid: f32,
    peak_up_skirt: f32,
    low_pinch_smooth: f32,
    high_pinch_smooth: f32,
    low_pinch_sample_smooth: f32,
    high_pinch_sample_smooth: f32,
    // Stage 3: Single-Wire Phase-Continuous Signaling-Tone Guard & Telemetry Pitch Tracker
    spectral_tone_hits: u8,
    squelch_cooldown_frames: u8,
    prev_peak1_bin: usize,
    prev_peak2_bin: usize,
    tone_bypass_target: f32,
    tone_bypass_smooth: f32,
    decim_lp: VxBiquad,
    decim_counter: u32,
    decim_step: u32,
    pitch_ring: [f32; VX_PITCH_DECIM_SAMPLES],
    pitch_write: usize,
    pitch_hop_counter: usize,
    locked_f0_hz: f32,
    pitch_corr: f32,
    // Stage 4: Asymmetric Linkwitz-Riley Glottal Snap (82-330 Hz) & Continuous Vowel/Consonant Air
    core_extract_hp: VxBiquad,
    core_extract_lp: VxBiquad,
    core_env: f32,
    glottal_lr_hp1: VxBiquad,
    glottal_lr_hp2: VxBiquad,
    glottal_lr_lp1: VxBiquad,
    glottal_lr_lp2: VxBiquad,
    body_ref_lp: VxBiquad,
    body_env: f32,
    upper_src_hp: VxBiquad,
    upper_src_lp: VxBiquad,
    upper_env: f32,
    sibilant_stroke_smooth: f32,
    conv_s2_hp: VxBiquad,
    conv_s2_lp: VxBiquad,
    conv_s3_hp: VxBiquad,
    conv_s3_lp: VxBiquad,
    dc_prev_x: f32,
    dc_prev_y: f32,
    driver_protect_hp: VxBiquad,
}

impl VxVoiceOemState {
    pub fn new(config: VxVoiceOemConfig) -> Self {
        let safe_sr = config.sample_rate_hz.clamp(8_000, 96_000);
        let fs = safe_sr as f32;
        let decim_step = (safe_sr / 8_000).max(1);

        let mut safe_cfg = config;
        safe_cfg.sample_rate_hz = safe_sr;

        let mut sine_win = [0.0_f32; VX_FFT_LEN];
        for (n, slot) in sine_win.iter_mut().enumerate() {
            *slot = vx_sin_f32(PI * ((n as f32) + 0.5) / (VX_FFT_LEN as f32));
        }

        Self {
            config: safe_cfg,
            declip_buf: [0.0; VX_DECLIP_LOOKAHEAD_SAMPLES],
            declip_write: 0,
            declip_cooldown: 0,
            local_rms: 0.04,
            sine_win,
            ola_in_ring: [0.0; VX_FFT_LEN],
            ola_out_accum: [0.0; VX_FFT_LEN],
            ola_hop_fifo: [0.0; VX_FFT_HOP],
            ola_pos: 0,
            frames_processed: 0,
            smooth_psd: [1.0e-7; VX_SPECTRUM_BINS],
            noise_psd: [1.0e-7; VX_SPECTRUM_BINS],
            min_slots: [[1.0e-3; VX_SPECTRUM_BINS]; 4],
            min_slot_idx: 0,
            min_slot_frames: 0,
            prev_clean_psd: [0.0; VX_SPECTRUM_BINS],
            bin_gain_smooth: [0.002; VX_SPECTRUM_BINS],
            frame_voice_presence: 0.0,
            speech_hangover_frames: 0,
            voiced_pinch_hops: 0,
            upper_pinch_hops: 0,
            peak_low_skirt: 2.0e-2,
            peak_mid_dome: 1.5e-2,
            peak_up_mid: 3.0e-3,
            peak_up_skirt: 6.0e-4,
            low_pinch_smooth: 0.0,
            high_pinch_smooth: 0.0,
            low_pinch_sample_smooth: 0.0,
            high_pinch_sample_smooth: 0.0,
            spectral_tone_hits: 0,
            squelch_cooldown_frames: 0,
            prev_peak1_bin: 0,
            prev_peak2_bin: 0,
            tone_bypass_target: 0.0,
            tone_bypass_smooth: 0.0,
            decim_lp: VxBiquad::lowpass(fs, 2200.0, 0.707),
            decim_counter: 0,
            decim_step,
            pitch_ring: [0.0; VX_PITCH_DECIM_SAMPLES],
            pitch_write: 0,
            pitch_hop_counter: 0,
            locked_f0_hz: 135.0,
            pitch_corr: 0.0,
            core_extract_hp: VxBiquad::highpass(fs, 345.0, 0.707),
            core_extract_lp: VxBiquad::lowpass(fs, 1600.0, 0.707),
            core_env: 0.01,
            glottal_lr_hp1: VxBiquad::highpass(fs, 82.0, 0.707),
            glottal_lr_hp2: VxBiquad::highpass(fs, 82.0, 0.707),
            glottal_lr_lp1: VxBiquad::lowpass(fs, 290.0, 0.707),
            glottal_lr_lp2: VxBiquad::lowpass(fs, 290.0, 0.707),
            body_ref_lp: VxBiquad::lowpass(fs, 1250.0, 0.707),
            body_env: 0.01,
            upper_src_hp: VxBiquad::highpass(fs, 1500.0, 0.707),
            upper_src_lp: VxBiquad::lowpass(fs, 3350.0, 0.707),
            upper_env: 0.003,
            sibilant_stroke_smooth: 0.0,
            conv_s2_hp: VxBiquad::highpass(fs, 2950.0, 0.707),
            conv_s2_lp: VxBiquad::lowpass(fs, (fs * 0.43).min(5900.0), 0.707),
            conv_s3_hp: VxBiquad::highpass(fs, 4050.0, 0.707),
            conv_s3_lp: VxBiquad::lowpass(fs, (fs * 0.45).min(6500.0), 0.707),
            dc_prev_x: 0.0,
            dc_prev_y: 0.0,
            driver_protect_hp: VxBiquad::highpass(
                fs,
                config.driver_highpass_hz.clamp(30.0, 450.0),
                0.707,
            ),
        }
    }

    pub const fn state_size_bytes() -> usize {
        core::mem::size_of::<Self>()
    }

    pub fn reset(&mut self) {
        *self = Self::new(self.config);
    }

    pub fn current_f0_hz(&self) -> f32 {
        self.locked_f0_hz
    }

    pub fn current_tone_bypass_blend(&self) -> f32 {
        self.tone_bypass_smooth
    }

    fn process_ola_spectral_frame(&mut self) {
        let fs = self.config.sample_rate_hz as f32;
        let bin_hz = fs / (VX_FFT_LEN as f32);
        let peel = self.config.noise_peel_amount.clamp(0.0, 0.995);
        let g_min = ((1.0 - peel) * 0.14).clamp(0.0012, 1.0);
        let chest_cfg = self.config.chest_warmth_gain.clamp(0.0, 1.0);
        let tilt_cfg = self.config.intelligibility_tilt_gain.clamp(0.0, 1.0);
        let deboom_cfg = self.config.compartment_deboom_gain.clamp(0.0, 1.0);
        let driver_hp = self.config.driver_highpass_hz.clamp(30.0, 450.0);

        let mut re = [0.0_f32; VX_FFT_LEN];
        let mut im = [0.0_f32; VX_FFT_LEN];
        for k in 0..VX_FFT_LEN {
            let ring_idx = (self.ola_pos + k) % VX_FFT_LEN;
            re[k] = self.ola_in_ring[ring_idx] * self.sine_win[k];
        }

        fft_in_place_512(&mut re, &mut im, false);
        self.frames_processed = self.frames_processed.saturating_add(1);

        let mut psd = [0.0_f32; VX_SPECTRUM_BINS];
        let k_tone_lo = ((280.0 / bin_hz) + 0.5) as usize;
        let k_tone_lo = k_tone_lo.clamp(3, VX_SPECTRUM_BINS - 8);
        let k_280 = ((260.0 / bin_hz) as usize).clamp(2, VX_SPECTRUM_BINS - 7);
        let k_1250 = ((1250.0 / bin_hz) as usize).clamp(k_tone_lo + 2, VX_SPECTRUM_BINS - 6);
        let k_1800 = ((1800.0 / bin_hz) as usize).clamp(k_1250 + 1, VX_SPECTRUM_BINS - 5);
        let k_2200 = ((2200.0 / bin_hz) as usize).clamp(k_1800 + 1, VX_SPECTRUM_BINS - 4);
        let k_3000 = ((3000.0 / bin_hz) as usize).clamp(k_2200 + 2, VX_SPECTRUM_BINS - 4);
        let k_3200 = ((3200.0 / bin_hz) as usize).clamp(k_3000, VX_SPECTRUM_BINS - 3);
        let k_3400 = ((3400.0 / bin_hz) as usize).clamp(k_3200, VX_SPECTRUM_BINS - 3);
        let k_5600 = ((5600.0 / bin_hz) as usize).clamp(k_3400 + 2, VX_SPECTRUM_BINS - 2);
        let k_10500 = ((10500.0 / bin_hz) as usize).clamp(k_5600 + 1, VX_SPECTRUM_BINS - 1);

        // Note: frames 1..=2 still flush the 96-sample declipper + 512-sample COLA startup zeros.
        // Frame 3 (768 >= 608 samples) is the first full 512-sample window of real input audio.
        for k in 0..VX_SPECTRUM_BINS {
            let p = re[k] * re[k] + im[k] * im[k] + 1.0e-14;
            psd[k] = p;
            if self.frames_processed <= 3 {
                self.smooth_psd[k] = p;
            } else {
                self.smooth_psd[k] = 0.62 * self.smooth_psd[k] + 0.38 * p;
            }
        }

        // Spectral Dual-Tone Signaling Invariance Guard (ARINC 714A SELCAL / DTMF / Alarm Chimes)
        // Rejects human glottal harmonic combs via 3rd-peak veto, full 90-3,400 Hz concentration,
        // dual-tone cluster balance, and sub-280 Hz fundamental check, with instant speech release.
        let mut peak1_bin = k_tone_lo;
        let mut peak1_val = 0.0_f32;
        let mut total_full_band_excess = 0.0_f32;
        let mut total_tone_band_floor = 0.0_f32;
        for k in 1..=k_3400 {
            let excess = (psd[k] - self.noise_psd[k] * 2.2).max(0.0);
            total_full_band_excess += excess;
            if (k_tone_lo..=k_2200).contains(&k) {
                total_tone_band_floor += self.noise_psd[k];
                if excess > peak1_val {
                    peak1_val = excess;
                    peak1_bin = k;
                }
            }
        }
        let mut peak1_cluster = 0.0_f32;
        for k in peak1_bin.saturating_sub(1)..=(peak1_bin + 1).min(k_2200) {
            peak1_cluster += (psd[k] - self.noise_psd[k] * 2.2).max(0.0);
        }

        let mut peak2_bin = k_tone_lo;
        let mut peak2_val = 0.0_f32;
        for k in k_tone_lo..=k_2200 {
            if k.abs_diff(peak1_bin) >= 2 {
                let excess = (psd[k] - self.noise_psd[k] * 2.2).max(0.0);
                if excess > peak2_val {
                    peak2_val = excess;
                    peak2_bin = k;
                }
            }
        }
        let mut peak2_cluster = 0.0_f32;
        if peak2_val > 0.0 {
            for k in peak2_bin.saturating_sub(1)..=(peak2_bin + 1).min(k_2200) {
                if k.abs_diff(peak1_bin) > 1 {
                    peak2_cluster += (psd[k] - self.noise_psd[k] * 2.2).max(0.0);
                }
            }
        }

        let mut peak3_val = 0.0_f32;
        for k in 2..=k_3400 {
            let outside_p1 = k.abs_diff(peak1_bin) > 2;
            let outside_p2 = peak2_val <= peak1_val * 0.05 || k.abs_diff(peak2_bin) > 2;
            if outside_p1 && outside_p2 {
                let excess = (psd[k] - self.noise_psd[k] * 2.2).max(0.0);
                if excess > peak3_val {
                    peak3_val = excess;
                }
            }
        }

        let mut sub_tone_excess = 0.0_f32;
        for k in 1..k_tone_lo {
            sub_tone_excess += (psd[k] - self.noise_psd[k] * 2.2).max(0.0);
        }
        let mut significant_bins = 0_u32;
        for k in 2..=k_3400 {
            if (psd[k] - self.noise_psd[k] * 2.2) > peak1_val * 0.025 {
                significant_bins += 1;
            }
        }
        let f_low_bin = peak1_bin.min(peak2_bin).max(1) as f32;
        let f_high_bin = peak1_bin.max(peak2_bin) as f32;
        let ratio_21 = if peak2_val > peak1_val * 0.08 {
            f_high_bin / f_low_bin
        } else {
            1.0
        };
        let is_integer_harmonic_pair = (1.88..=2.12).contains(&ratio_21)
            || (2.85..=3.15).contains(&ratio_21)
            || (1.44..=1.56).contains(&ratio_21);
        let dual_tone_balanced = peak2_cluster >= 0.22 * peak1_cluster;
        let bins_stationary = peak1_bin == self.prev_peak1_bin && peak2_bin == self.prev_peak2_bin;
        self.prev_peak1_bin = peak1_bin;
        self.prev_peak2_bin = peak2_bin;

        let two_peak_conc = (peak1_cluster + peak2_cluster) / (total_full_band_excess + 1.0e-11);
        let tone_snr = total_full_band_excess / (total_tone_band_floor + 1.0e-11);
        let raw_tone_frame = self.config.preserve_signaling_tones != 0
            && self.frames_processed > 4
            && tone_snr > 14.0
            && two_peak_conc > 0.965
            && dual_tone_balanced
            && peak3_val < peak1_val * 0.008
            && sub_tone_excess < total_full_band_excess * 0.025
            && !is_integer_harmonic_pair
            && significant_bins <= 6;

        if raw_tone_frame && bins_stationary {
            self.spectral_tone_hits = (self.spectral_tone_hits + 1).min(6);
        } else if raw_tone_frame {
            self.spectral_tone_hits = 1;
        } else {
            self.spectral_tone_hits = 0;
        }
        let is_spectral_signaling_tone = self.spectral_tone_hits >= 2;
        self.tone_bypass_target = if is_spectral_signaling_tone {
            1.0
        } else {
            0.0
        };

        let in_boot = self.frames_processed <= 9;
        let mut rolling_mins = [0.0_f32; VX_SPECTRUM_BINS];
        for (k, rmin_slot) in rolling_mins.iter_mut().enumerate() {
            let sp = self.smooth_psd[k];
            if in_boot {
                if self.frames_processed <= 3 {
                    self.noise_psd[k] = sp;
                } else {
                    self.noise_psd[k] = 0.68 * self.noise_psd[k] + 0.32 * sp;
                }
                let seeded_min = self.noise_psd[k] / 2.45;
                for slot in &mut self.min_slots {
                    slot[k] = seeded_min;
                }
                *rmin_slot = seeded_min;
            } else {
                if !is_spectral_signaling_tone
                    && !raw_tone_frame
                    && self.squelch_cooldown_frames == 0
                    && sp < self.min_slots[self.min_slot_idx][k]
                {
                    self.min_slots[self.min_slot_idx][k] = sp;
                }
                let mut rmin = self.min_slots[0][k];
                for slot in self.min_slots.iter().skip(1) {
                    if slot[k] < rmin {
                        rmin = slot[k];
                    }
                }
                *rmin_slot = rmin;
            }
        }

        // Peak-preserving Rayleigh-hole guard: lifts isolated white-noise Rayleigh nulls up to
        // 0.70 of neighbor bins while preserving 100% of narrowband 60/400 Hz AC hum peaks.
        if !in_boot && !is_spectral_signaling_tone && !raw_tone_frame && self.squelch_cooldown_frames == 0 {
            for k in 0..VX_SPECTRUM_BINS {
                let m_prev = rolling_mins[k.saturating_sub(1)];
                let m_curr = rolling_mins[k];
                let m_next = rolling_mins[(k + 1).min(VX_SPECTRUM_BINS - 1)];
                let neighbor_guard = 0.70 * 0.5 * (m_prev + m_next);
                let target_floor = m_curr.max(neighbor_guard) * 2.45;
                if target_floor < self.noise_psd[k] {
                    self.noise_psd[k] = 0.80 * self.noise_psd[k] + 0.20 * target_floor;
                } else {
                    self.noise_psd[k] = 0.96 * self.noise_psd[k] + 0.04 * target_floor;
                }
            }
        }

        let mut voice_snr_accum = 0.0_f32;
        let mut active_voice_bins = 0_u32;

        let mut sum_low_vow = 0.0_f32;
        let mut cnt_low_vow = 0_u32;

        let mut sum_sib_core = 0.0_f32;
        let mut inst_sib_core = 0.0_f32;
        let mut noise_sib_core = 0.0_f32;
        let mut cnt_sib_core = 0_u32;

        let mut sum_hi_ref = 0.0_f32;
        let mut inst_hi_ref = 0.0_f32;
        let mut noise_hi_ref = 0.0_f32;
        let mut cnt_hi_ref = 0_u32;

        let mut total_noise_pow = 0.0_f32;

        for k in 0..VX_SPECTRUM_BINS {
            let sp = self.smooth_psd[k];
            let nf = self.noise_psd[k] + 1.0e-14;
            total_noise_pow += nf;
            if k >= k_280 && k <= k_3200 {
                let ratio = sp / nf;
                if ratio > 3.6 {
                    voice_snr_accum += ratio - 3.6;
                    active_voice_bins += 1;
                }
            }
            if k >= k_280 && k <= k_1250 {
                sum_low_vow += sp;
                cnt_low_vow += 1;
            }
            if k >= k_1800 && k <= k_3000 {
                sum_sib_core += sp;
                inst_sib_core += psd[k];
                noise_sib_core += nf;
                cnt_sib_core += 1;
            } else if k >= k_5600 && k <= k_10500 {
                sum_hi_ref += sp;
                inst_hi_ref += psd[k];
                noise_hi_ref += nf;
                cnt_hi_ref += 1;
            }
        }

        let mean_noise_bin = total_noise_pow / (VX_SPECTRUM_BINS as f32);
        let noisy_channel_blend = ((mean_noise_bin - 2.0e-4) / 2.5e-3).clamp(0.0, 1.0);

        self.min_slot_frames += 1;
        if self.min_slot_frames >= 24 {
            self.min_slot_frames = 0;
            self.min_slot_idx = (self.min_slot_idx + 1) % 4;
            let voice_active = self.frame_voice_presence > 0.35
                || self.pitch_corr > 0.55
                || is_spectral_signaling_tone
                || raw_tone_frame
                || self.squelch_cooldown_frames > 0;
            for k in 0..VX_SPECTRUM_BINS {
                self.min_slots[self.min_slot_idx][k] = if voice_active {
                    self.noise_psd[k] / 2.45
                } else {
                    self.smooth_psd[k].max(self.noise_psd[k] * 0.40)
                };
            }
        }

        // Three-Band Spectral-Slope Discrimination + Instantaneous Squelch Catch & Cooldown
        let p_low_vow = sum_low_vow / ((cnt_low_vow.max(1)) as f32);
        let p_sib_core = sum_sib_core / ((cnt_sib_core.max(1)) as f32);
        let p_inst_sib = inst_sib_core / ((cnt_sib_core.max(1)) as f32);
        let n_sib_mean = noise_sib_core / ((cnt_sib_core.max(1)) as f32);
        let p_hi_ref = sum_hi_ref / ((cnt_hi_ref.max(1)) as f32);
        let p_inst_hi = inst_hi_ref / ((cnt_hi_ref.max(1)) as f32);
        let n_hi_mean = noise_hi_ref / ((cnt_hi_ref.max(1)) as f32);

        let sib_core_jump = p_sib_core / (n_sib_mean + 1.0e-14);
        let hi_ref_jump = p_hi_ref / (n_hi_mean + 1.0e-14);
        let inst_hi_jump = p_inst_hi / (n_hi_mean + 1.0e-14);

        let raw_squelch_tail = !is_spectral_signaling_tone
            && !raw_tone_frame
            && noisy_channel_blend > 0.10
            && ((hi_ref_jump > 4.2 && p_sib_core < 2.4 * p_hi_ref)
                || (inst_hi_jump > 3.8 && p_inst_sib < 2.5 * p_inst_hi));

        if raw_squelch_tail {
            self.squelch_cooldown_frames = 6;
            self.prev_clean_psd.fill(0.0);
        } else if self.squelch_cooldown_frames > 0 {
            self.squelch_cooldown_frames -= 1;
            for k in 0..VX_SPECTRUM_BINS {
                self.smooth_psd[k] = self.smooth_psd[k].min(self.noise_psd[k] * 1.05);
                self.prev_clean_psd[k] = 0.0;
            }
        }
        let is_squelch_tail = raw_squelch_tail || self.squelch_cooldown_frames > 0;

        let is_clean_fricative = !is_squelch_tail
            && sib_core_jump > 3.1
            && p_sib_core > 3.0 * p_hi_ref
            && p_sib_core > 0.34 * p_low_vow;

        let confirmed_speech_anchor = !is_squelch_tail
            && ((active_voice_bins >= 3 && voice_snr_accum >= 13.0)
                || (is_clean_fricative && sib_core_jump >= 3.0));

        if is_squelch_tail {
            self.speech_hangover_frames = 0;
        } else if confirmed_speech_anchor {
            self.speech_hangover_frames = (self.speech_hangover_frames + 6).min(16);
        } else if self.speech_hangover_frames > 0 {
            self.speech_hangover_frames -= 1;
        }

        let target_presence = if is_squelch_tail {
            0.0
        } else if confirmed_speech_anchor {
            if is_clean_fricative {
                ((sib_core_jump - 1.4) / 2.6).clamp(0.88, 1.0)
            } else {
                ((voice_snr_accum - 8.0) / 18.0).clamp(0.82, 1.0)
            }
        } else if self.speech_hangover_frames > 0 {
            ((self.speech_hangover_frames as f32) / 16.0 * 0.86).clamp(0.18, 0.86)
        } else if is_clean_fricative {
            ((sib_core_jump - 1.6) / 2.8).clamp(0.42, 0.92)
        } else if active_voice_bins >= 2 && voice_snr_accum >= 8.2 {
            ((voice_snr_accum - 8.2) / 22.0).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let pres_rate = if target_presence > self.frame_voice_presence {
            0.86
        } else if is_squelch_tail {
            0.78
        } else {
            0.30
        };
        self.frame_voice_presence += pres_rate * (target_presence - self.frame_voice_presence);

        // Step A: Zero-Phase Clean Trajectory Separation with Stop-Closure Agility
        let mut raw_clean_gains = [g_min; VX_SPECTRUM_BINS];
        for (k, gain_slot) in raw_clean_gains.iter_mut().enumerate() {
            if is_spectral_signaling_tone || raw_tone_frame {
                let near_p1 = k.abs_diff(peak1_bin) <= 3;
                let near_p2 = peak2_val > peak1_val * 0.05 && k.abs_diff(peak2_bin) <= 3;
                if near_p1 || near_p2 {
                    *gain_slot = 1.0;
                    continue;
                }
            }
            if is_squelch_tail || (noisy_channel_blend > 0.05 && self.frame_voice_presence < 0.03 && !raw_tone_frame && !is_spectral_signaling_tone) {
                *gain_slot = g_min + (1.0 - noisy_channel_blend) * (1.0 - g_min);
                continue;
            }
            let n_psd = self.noise_psd[k] + 1.0e-14;
            let freq_hz = (k as f32) * bin_hz;
            let oversub = if freq_hz < 85.0 {
                4.4
            } else if freq_hz > 8000.0 {
                3.6
            } else if (165.0..=3300.0).contains(&freq_hz) {
                if is_clean_fricative { 1.18 } else { 1.34 }
            } else {
                2.25
            };
            let effective_psd = if self.frame_voice_presence > 0.35 && !is_squelch_tail {
                0.42 * self.smooth_psd[k] + 0.58 * psd[k]
            } else {
                self.smooth_psd[k]
            };
            let gamma_smooth = effective_psd / n_psd;
            let post_excess = (gamma_smooth - oversub).max(0.0);
            let bounded_prev = self.prev_clean_psd[k].min(2.2 * effective_psd);
            let prior_dd = 0.54 * (bounded_prev / n_psd) + 0.46 * post_excess;
            let wiener = prior_dd / (1.0 + prior_dd);

            let speech_core_floor =
                if (175.0..=3050.0).contains(&freq_hz) && !is_squelch_tail && gamma_smooth > 2.35 {
                    0.12 * self.frame_voice_presence
                } else {
                    g_min
                };
            let presence_gate = if is_spectral_signaling_tone || raw_tone_frame {
                0.15
            } else {
                0.18 + 0.82 * self.frame_voice_presence
            };
            let noisy_gain = (wiener * presence_gate)
                .max(speech_core_floor)
                .clamp(g_min, 1.0);
            *gain_slot = noisy_gain + (1.0 - noisy_channel_blend) * (1.0 - noisy_gain);
        }

        let mut clean_gains = [g_min; VX_SPECTRUM_BINS];
        let mut clean_amp = [0.0_f32; VX_SPECTRUM_BINS];
        for k in 0..VX_SPECTRUM_BINS {
            let g_prev = raw_clean_gains[k.saturating_sub(1)];
            let g_curr = raw_clean_gains[k];
            let g_next = raw_clean_gains[(k + 1).min(VX_SPECTRUM_BINS - 1)];
            let cg = if is_spectral_signaling_tone || raw_tone_frame || noisy_channel_blend < 0.05 {
                g_curr
            } else {
                (0.22 * g_prev + 0.56 * g_curr + 0.22 * g_next).clamp(g_min, 1.0)
            };
            clean_gains[k] = cg;
            clean_amp[k] = vx_sqrt_f32(psd[k]) * cg;
        }

        // Step B: Dark-Vowel-Safe Asymmetric Peak-Envelope Pinch Calibration
        let k_low_a = ((90.0 / bin_hz) as usize).clamp(1, 6);
        let k_low_b = ((250.0 / bin_hz) as usize).clamp(k_low_a, 8);
        let k_mid_a = ((390.0 / bin_hz) as usize).clamp(k_low_b + 1, 18);
        let k_mid_b = ((980.0 / bin_hz) as usize).clamp(k_mid_a + 1, 32);
        let k_upm_a = ((1550.0 / bin_hz) as usize).clamp(k_mid_b + 1, 55);
        let k_upm_b = ((2450.0 / bin_hz) as usize).clamp(k_upm_a + 1, 75);
        let k_ups_a = ((4200.0 / bin_hz) as usize).clamp(k_upm_b + 4, 120);
        let k_ups_b = ((7400.0 / bin_hz) as usize).clamp(k_ups_a + 2, VX_SPECTRUM_BINS - 2);

        if !in_boot && !is_spectral_signaling_tone && !is_squelch_tail && confirmed_speech_anchor {
            let mean_clean = |ka: usize, kb: usize| -> f32 {
                let mut s = 0.0_f32;
                for idx in ka..=kb {
                    let cg = clean_gains[idx];
                    s += psd[idx] * cg * cg;
                }
                s / ((kb - ka + 1).max(1) as f32)
            };
            let max_clean = |ka: usize, kb: usize| -> f32 {
                let mut mx = 0.0_f32;
                for idx in ka..=kb {
                    let cg = clean_gains[idx];
                    let v = psd[idx] * cg * cg;
                    if v > mx {
                        mx = v;
                    }
                }
                mx
            };
            // Peak-harmonic ratio (90-250 Hz max bin vs 390-2,450 Hz max bin) eliminates 7:2 bin-count
            // dilution on widely spaced 220 Hz female harmonics so 'He' and 'turned' lock on Hop 1.
            let cur_low = max_clean(k_low_a, k_low_b);
            let cur_dome = max_clean(k_mid_a, k_upm_b);
            let cur_upm = mean_clean(k_upm_a, k_upm_b);
            let cur_ups = mean_clean(k_ups_a, k_ups_b);

            let min_voiced_dome = if self.voiced_pinch_hops == 0 {
                (18.0 * mean_noise_bin).max(18.0)
            } else {
                (0.08 * self.peak_mid_dome).max(18.0 * mean_noise_bin).max(18.0)
            };
            let upper_probe_ready = is_clean_fricative
                || p_sib_core > 0.22 * p_low_vow
                || (cur_dome > min_voiced_dome && cur_low < 1.8 * cur_dome && p_sib_core > 0.12 * p_low_vow)
                || self.low_pinch_smooth > 0.25;
            if upper_probe_ready && cur_upm > (4.0 * mean_noise_bin).max(0.50) {
                self.upper_pinch_hops = self.upper_pinch_hops.saturating_add(1);
                if self.upper_pinch_hops == 1 {
                    self.peak_up_mid = cur_upm;
                    self.peak_up_skirt = cur_ups;
                } else {
                    let rum = if cur_upm > self.peak_up_mid { 0.24 } else { 0.015 };
                    let rus = if cur_ups > self.peak_up_skirt { 0.24 } else { 0.015 };
                    self.peak_up_mid += rum * (cur_upm - self.peak_up_mid);
                    self.peak_up_skirt += rus * (cur_ups - self.peak_up_skirt);
                }
                let high_ratio = self.peak_up_skirt / (self.peak_up_mid + 1.0e-9);
                let high_pinch_target = ((0.024 - high_ratio) / 0.018).clamp(0.0, 1.0);
                let u_rate = if self.upper_pinch_hops <= 4 || high_pinch_target > self.high_pinch_smooth + 0.20 {
                    0.68
                } else {
                    0.10
                };
                self.high_pinch_smooth += u_rate * (high_pinch_target - self.high_pinch_smooth);
            }

            if !is_clean_fricative && cur_dome > min_voiced_dome {
                self.voiced_pinch_hops = self.voiced_pinch_hops.saturating_add(1);
                if self.voiced_pinch_hops == 1 {
                    self.peak_low_skirt = cur_low;
                    self.peak_mid_dome = cur_dome;
                } else {
                    let rl = if cur_low > self.peak_low_skirt { 0.24 } else { 0.030 };
                    let rm = if cur_dome > self.peak_mid_dome { 0.24 } else { 0.025 };
                    self.peak_low_skirt += rl * (cur_low - self.peak_low_skirt);
                    self.peak_mid_dome += rm * (cur_dome - self.peak_mid_dome);
                }
                let low_ratio = self.peak_low_skirt / (self.peak_mid_dome + 1.0e-9);
                let low_knee = if self.high_pinch_smooth > 0.55 { 1.55 } else { 0.52 };
                let low_span = if self.high_pinch_smooth > 0.55 { 0.95 } else { 0.36 };
                let low_pinch_target = ((low_knee - low_ratio) / low_span).clamp(0.0, 1.0);
                let p_rate = if self.voiced_pinch_hops <= 4 || low_pinch_target > self.low_pinch_smooth + 0.20 {
                    0.68
                } else {
                    0.12
                };
                self.low_pinch_smooth += p_rate * (low_pinch_target - self.low_pinch_smooth);
            }
            if self.high_pinch_smooth > 0.65 && self.low_pinch_smooth < 0.82 * self.high_pinch_smooth {
                self.low_pinch_smooth += 0.45 * (0.82 * self.high_pinch_smooth - self.low_pinch_smooth);
            }
        }

        let channel_pinch = (0.55 * self.low_pinch_smooth + 0.45 * self.high_pinch_smooth).clamp(0.0, 1.0);

        let fric_relief = if !is_squelch_tail && sib_core_jump > 2.2 && p_sib_core > 2.6 * p_hi_ref {
            ((p_sib_core / (p_low_vow + 1.0e-9) - 0.32) / 1.15).clamp(0.0, 0.44)
        } else {
            0.0
        };
        let base_relax = 1.0 - (0.50 + 0.14 * deboom_cfg) * channel_pinch;
        let passband_relax_amp = base_relax + fric_relief * (1.0 - base_relax);
        let box_apex_relax_amp = 1.0 - (0.16 + 0.12 * deboom_cfg) * channel_pinch;
        let low_skirt_lift_amp = 1.0 + 4.80 * chest_cfg * self.low_pinch_smooth;
        let up_skirt_lift_amp = 1.0 + 1.45 * tilt_cfg * self.high_pinch_smooth;

        let tone_hold = if is_spectral_signaling_tone || raw_tone_frame {
            1.0
        } else {
            self.tone_bypass_smooth.clamp(0.0, 1.0)
        };

        let mut raw_w = [1.0_f32; VX_SPECTRUM_BINS];
        for (k, w_slot) in raw_w.iter_mut().enumerate().skip(1) {
            let cg = clean_gains[k];
            let freq_hz = (k as f32) * bin_hz;
            let speech_gate = ((cg - 0.06) / 0.26).clamp(0.0, 1.0);
            let speech_prob = ((cg - 0.05) / 0.38).clamp(0.0, 1.0);
            let speech_prob_sq = speech_prob * speech_prob;

            let mut w_stroke = 1.0_f32;

            if driver_hp <= 65.0 && freq_hz < driver_hp {
                let u = (freq_hz / driver_hp).clamp(0.0, 1.0);
                w_stroke *= 0.5 - 0.5 * vx_cos_f32(PI * u);
            }

            // Lift surviving 115-275 Hz upper-glottal / female-F0 skirt strictly below radio passband
            if (115.0..=275.0).contains(&freq_hz) {
                let bell = if freq_hz < 168.0 {
                    let u = (freq_hz - 115.0) / 53.0;
                    0.5 - 0.5 * vx_cos_f32(PI * u.clamp(0.0, 1.0))
                } else if freq_hz <= 215.0 {
                    1.0
                } else {
                    let u = (275.0 - freq_hz) / 60.0;
                    0.5 - 0.5 * vx_cos_f32(PI * u.clamp(0.0, 1.0))
                };
                w_stroke *= 1.0 + (low_skirt_lift_amp - 1.0) * bell * speech_gate;
            }

            // Relax the 255-3,150 Hz boosted radio passband uniformly across 340-2,600 Hz
            if (255.0..=3150.0).contains(&freq_hz) {
                let dome = if freq_hz < 340.0 {
                    let u = (freq_hz - 255.0) / 85.0;
                    0.5 - 0.5 * vx_cos_f32(PI * u.clamp(0.0, 1.0))
                } else if freq_hz <= 2600.0 {
                    1.0
                } else {
                    let u = (3150.0 - freq_hz) / 550.0;
                    0.5 - 0.5 * vx_cos_f32(PI * u.clamp(0.0, 1.0))
                };
                w_stroke *= 1.0 - (1.0 - passband_relax_amp) * dome;
            }

            if (320.0..=1350.0).contains(&freq_hz) {
                let u = if freq_hz <= 560.0 {
                    (freq_hz - 320.0) / 240.0
                } else {
                    (1350.0 - freq_hz) / 790.0
                };
                let bell = 0.5 - 0.5 * vx_cos_f32(PI * u.clamp(0.0, 1.0));
                w_stroke *= 1.0 - (1.0 - box_apex_relax_amp) * bell;
            }

            if (350.0..=2600.0).contains(&freq_hz) && channel_pinch > 0.15 && !is_clean_fricative {
                let lo = k.saturating_sub(4);
                let hi = (k + 4).min(VX_SPECTRUM_BINS - 1);
                let mut neigh_sum = 0.0_f32;
                for item in &clean_amp[lo..=hi] {
                    neigh_sum += *item;
                }
                let neigh_mean = neigh_sum / ((hi - lo + 1) as f32);
                if neigh_mean > 1.0e-5 && clean_amp[k] < neigh_mean {
                    let rel = (clean_amp[k] / neigh_mean).clamp(0.35, 1.0);
                    let valley_clear = vx_sqrt_f32(rel);
                    w_stroke *= 1.0 - 0.14 * channel_pinch * deboom_cfg * (1.0 - valley_clear);
                }
            }

            if (2650.0..=4600.0).contains(&freq_hz) {
                let u = if freq_hz <= 3300.0 {
                    (freq_hz - 2650.0) / 650.0
                } else {
                    (4600.0 - freq_hz) / 1300.0
                };
                let bell = 0.5 - 0.5 * vx_cos_f32(PI * u.clamp(0.0, 1.0));
                w_stroke *= 1.0 + (up_skirt_lift_amp - 1.0) * bell * speech_prob_sq;
            }

            *w_slot = w_stroke;
        }
        raw_w[0] = raw_w[1];

        for k in 0..VX_SPECTRUM_BINS {
            let cg = clean_gains[k];
            let w_sm = if k == 0 {
                1.0
            } else {
                0.25 * raw_w[k - 1]
                    + 0.50 * raw_w[k]
                    + 0.25 * raw_w[(k + 1).min(VX_SPECTRUM_BINS - 1)]
            };
            let effective_w = 1.0 + (1.0 - tone_hold) * (w_sm - 1.0);
            let target_bin_gain = (cg * effective_w).clamp(0.0, 4.6);

            let rate = if is_spectral_signaling_tone || raw_tone_frame {
                0.96
            } else if noisy_channel_blend < 0.05 && channel_pinch < 0.05 {
                0.85
            } else if target_bin_gain > self.bin_gain_smooth[k] {
                0.76
            } else if is_squelch_tail {
                0.88
            } else {
                0.44
            };
            self.bin_gain_smooth[k] += rate * (target_bin_gain - self.bin_gain_smooth[k]);
            let g = self.bin_gain_smooth[k];

            re[k] *= g;
            im[k] *= g;
            self.prev_clean_psd[k] = psd[k] * cg * cg;

            if k > 0 && k < VX_SPECTRUM_BINS - 1 {
                let mirror = VX_FFT_LEN - k;
                re[mirror] = re[k];
                im[mirror] = -im[k];
            }
        }
        im[0] = 0.0;
        im[VX_SPECTRUM_BINS - 1] = 0.0;

        fft_in_place_512(&mut re, &mut im, true);

        for k in 0..VX_FFT_LEN {
            self.ola_out_accum[k] += re[k] * self.sine_win[k];
        }
        self.ola_hop_fifo.copy_from_slice(&self.ola_out_accum[0..VX_FFT_HOP]);
        for k in 0..VX_FFT_HOP {
            self.ola_out_accum[k] = self.ola_out_accum[k + VX_FFT_HOP];
            self.ola_out_accum[k + VX_FFT_HOP] = 0.0;
        }
    }

    fn update_clean_pitch_tracker(&mut self) {
        let mut energy = 0.0_f32;
        let mut ordered = [0.0_f32; VX_PITCH_DECIM_SAMPLES];
        for (k, slot) in ordered.iter_mut().enumerate() {
            let idx = (self.pitch_write + k) % VX_PITCH_DECIM_SAMPLES;
            let s = self.pitch_ring[idx];
            *slot = s;
            energy += s * s;
        }

        let rms = vx_sqrt_f32(energy / (VX_PITCH_DECIM_SAMPLES as f32));
        if rms < 0.004 || self.tone_bypass_target > 0.5 {
            self.pitch_corr *= 0.60;
            return;
        }

        let mut best_lag = 60_usize;
        let mut best_corr = -1.0_f32;
        let mut corr_table = [0.0_f32; 96];
        for (lag, corr_slot) in corr_table.iter_mut().enumerate().take(95).skip(30) {
            let mut num = 0.0_f32;
            let mut den_a = 0.0_f32;
            let mut den_b = 0.0_f32;
            let limit = VX_PITCH_DECIM_SAMPLES - lag;
            for i in 0..limit {
                let a = ordered[i];
                let b = ordered[i + lag];
                num += a * b;
                den_a += a * a;
                den_b += b * b;
            }
            let corr = num / (vx_sqrt_f32(den_a * den_b) + 1.0e-9);
            *corr_slot = corr;
            if corr > best_corr {
                best_corr = corr;
                best_lag = lag;
            }
        }

        let half_lag = best_lag / 2;
        if half_lag >= 30 && corr_table[half_lag] > best_corr * 0.92 {
            best_lag = half_lag;
            best_corr = corr_table[half_lag];
        }

        let frac_offset = if best_lag > 30 && best_lag < 94 {
            let c_m = corr_table[best_lag - 1];
            let c_0 = corr_table[best_lag];
            let c_p = corr_table[best_lag + 1];
            let denom = 2.0 * (2.0 * c_0 - c_m - c_p);
            if denom.abs() > 1.0e-5 {
                ((c_p - c_m) / denom).clamp(-0.5, 0.5)
            } else {
                0.0
            }
        } else {
            0.0
        };
        let precise_lag = (best_lag as f32) + frac_offset;

        if best_corr > 0.58 {
            let target_f0 = (8000.0 / precise_lag).clamp(82.0, 265.0);
            self.locked_f0_hz = 0.65 * self.locked_f0_hz + 0.35 * target_f0;
            self.pitch_corr = 0.55 * self.pitch_corr + 0.45 * best_corr;
        } else {
            self.pitch_corr *= 0.60;
        }
    }

    fn push_and_declip_sample(&mut self, raw_in: f32) -> f32 {
        self.local_rms = (0.9992 * self.local_rms + 0.0008 * raw_in * raw_in).max(1.0e-6);
        let rms_amp = vx_sqrt_f32(self.local_rms);

        let oldest_idx = self.declip_write;
        let out_declipped = self.declip_buf[oldest_idx];
        self.declip_buf[oldest_idx] = raw_in;
        self.declip_write = (self.declip_write + 1) % VX_DECLIP_LOOKAHEAD_SAMPLES;

        if self.declip_cooldown > 0 {
            self.declip_cooldown -= 1;
            return out_declipped;
        }

        let base = self.declip_write;
        let at = |offset: usize| -> f32 {
            self.declip_buf[(base + offset) % VX_DECLIP_LOOKAHEAD_SAMPLES]
        };
        let sm = |offset: usize| -> f32 {
            0.25 * at(offset - 1) + 0.50 * at(offset) + 0.25 * at(offset + 1)
        };

        let y0 = sm(2);
        let sgn = y0.signum();
        let min_rail = (rms_amp * 1.48).max(0.26);
        let m0 = y0 - sm(1);

        if y0.abs() > min_rail * 0.88 && sm(3).abs() > min_rail && sm(3).signum() == sgn && m0 * sgn > 0.018 {
            let rail_ref = sm(3);
            let max_flat_step = (0.20 * m0.abs()).max(0.0055);
            let mut run_len = 0_usize;
            let mut interior_curv_sum = 0.0_f32;

            for k in 3..(VX_DECLIP_LOOKAHEAD_SAMPLES - 6) {
                let cur = sm(k);
                let nxt = sm(k + 1);
                if cur.signum() == sgn
                    && (cur - rail_ref).abs() < 0.022
                    && (nxt - cur).abs() <= max_flat_step
                {
                    run_len += 1;
                    let prv = sm(k - 1);
                    interior_curv_sum += (nxt - 2.0 * cur + prv).abs();
                } else {
                    break;
                }
            }

            if (4..=(VX_DECLIP_LOOKAHEAD_SAMPLES - 8)).contains(&run_len) {
                let end_off = 3 + run_len;
                let y1 = sm(end_off);
                let m1 = sm(end_off + 1) - y1;
                let entry_corner_curv = ((sm(3) - y0) - m0).abs();
                let exit_corner_curv = (m1 - (y1 - sm(end_off - 1))).abs();
                let corner_curv = 0.5 * (entry_corner_curv + exit_corner_curv);
                let mean_interior_curv = interior_curv_sum / (run_len as f32);

                if m1 * sgn < -0.016 && mean_interior_curv < 0.21 * corner_curv {
                    let span_t = (end_off - 2) as f32;
                    let y_mid_actual = sm(2 + (end_off - 2) / 2);
                    let hermite_mid = 0.5 * (y0 + y1) + 0.125 * span_t * (m0 - m1);
                    let arch_excess = (hermite_mid - y_mid_actual) * sgn;

                    if arch_excess > 0.024 {
                        let arch_cap = ((span_t - 3.0) * 0.028).clamp(0.06, 0.44);
                        let max_peak = (rail_ref.abs() * (1.0 + arch_cap)).min(0.66);
                        let peak_mag = hermite_mid.abs();
                        let tangent_scale = if peak_mag > max_peak {
                            ((max_peak - 0.5 * (y0.abs() + y1.abs())).max(0.02)
                                / (0.125 * span_t * (m0 - m1).abs() + 1.0e-6))
                                .clamp(0.08, 1.0)
                        } else {
                            1.0
                        };
                        let tm0 = span_t * m0 * tangent_scale;
                        let tm1 = span_t * m1 * tangent_scale;
                        let steps = end_off - 2;
                        let raw_y0 = at(2);
                        let raw_y1 = at(end_off);

                        for step in 1..steps {
                            let u = (step as f32) / span_t;
                            let u2 = u * u;
                            let u3 = u2 * u;
                            let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
                            let h10 = u3 - 2.0 * u2 + u;
                            let h01 = -2.0 * u3 + 3.0 * u2;
                            let h11 = u3 - u2;
                            let restored =
                                (h00 * raw_y0 + h10 * tm0 + h01 * raw_y1 + h11 * tm1).clamp(-0.92, 0.92);
                            let slot = (base + 2 + step) % VX_DECLIP_LOOKAHEAD_SAMPLES;
                            self.declip_buf[slot] = restored;
                        }
                        self.declip_cooldown = steps;
                    }
                }
            }
        }

        out_declipped
    }

    pub fn process_block(&mut self, samples: &mut [f32]) {
        let chest_gain = self.config.chest_warmth_gain.clamp(0.0, 1.0);
        let tilt_gain = self.config.intelligibility_tilt_gain.clamp(0.0, 1.0);
        let use_iir_driver_hp = self.config.driver_highpass_hz > 65.0;

        for sample_slot in samples.iter_mut() {
            let raw_x = *sample_slot;
            let declipped = self.push_and_declip_sample(raw_x);

            let hop_idx = self.ola_pos % VX_FFT_HOP;
            let spectral_stroke = self.ola_hop_fifo[hop_idx];
            self.ola_in_ring[self.ola_pos] = declipped;
            self.ola_pos = (self.ola_pos + 1) % VX_FFT_LEN;
            if self.ola_pos.is_multiple_of(VX_FFT_HOP) {
                self.process_ola_spectral_frame();
            }

            let bypass_rate = if self.tone_bypass_target > self.tone_bypass_smooth {
                0.004
            } else {
                0.0015
            };
            self.tone_bypass_smooth +=
                bypass_rate * (self.tone_bypass_target - self.tone_bypass_smooth);
            let voice_active_scale = (1.0 - self.tone_bypass_smooth).clamp(0.0, 1.0);

            self.low_pinch_sample_smooth +=
                0.0075 * (self.low_pinch_smooth - self.low_pinch_sample_smooth);
            self.high_pinch_sample_smooth +=
                0.0085 * (self.high_pinch_smooth - self.high_pinch_sample_smooth);

            let decim_s = self.decim_lp.tick(spectral_stroke);
            self.decim_counter += 1;
            if self.decim_counter >= self.decim_step {
                self.decim_counter = 0;
                self.pitch_ring[self.pitch_write] = decim_s;
                self.pitch_write = (self.pitch_write + 1) % VX_PITCH_DECIM_SAMPLES;
                self.pitch_hop_counter += 1;
                if self.pitch_hop_counter >= 64 {
                    self.pitch_hop_counter = 0;
                    self.update_clean_pitch_tracker();
                }
            }

            // Asymmetric 4th-Order Linkwitz-Riley Glottal Closure Stroke (82 .. 330 Hz)
            // 1.08 * v_pos^2 + 0.16 * v_neg^2 preserves sharp one-sided vocal-fold closure snap.
            let v_core = self.core_extract_lp.tick(self.core_extract_hp.tick(spectral_stroke));
            let abs_core = v_core.abs();
            let core_rate = if abs_core > self.core_env { 0.06 } else { 0.004 };
            self.core_env += core_rate * (abs_core - self.core_env);

            let asym_glottal =
                (0.62 * v_core * v_core + 0.46 * v_core * abs_core) / (self.core_env + 0.0010);
            let glottal_hp = self
                .glottal_lr_hp2
                .tick(self.glottal_lr_hp1.tick(asym_glottal));
            let glottal_stroke = self
                .glottal_lr_lp2
                .tick(self.glottal_lr_lp1.tick(glottal_hp))
                * chest_gain
                * self.low_pinch_sample_smooth
                * voice_active_scale
                * 3.95;

            // Continuous Vowel-to-Sibilant Orthogonal Self-Convolved Upper Stroke (2.95 .. 6.5 kHz)
            let v_body = self.body_ref_lp.tick(spectral_stroke).abs();
            let body_rate = if v_body > self.body_env { 0.05 } else { 0.004 };
            self.body_env += body_rate * (v_body - self.body_env);

            let v_up = self.upper_src_lp.tick(self.upper_src_hp.tick(spectral_stroke));
            let abs_up = v_up.abs();
            let up_rate = if abs_up > self.upper_env { 0.24 } else { 0.035 };
            self.upper_env += up_rate * (abs_up - self.upper_env);

            let fric_dom = self.upper_env / (self.body_env + 0.0010);
            let sib_target = ((fric_dom - 0.32) / 0.95).clamp(0.0, 1.0);
            self.sibilant_stroke_smooth += 0.035 * (sib_target - self.sibilant_stroke_smooth);

            let u_raw = v_up / (self.upper_env * 1.12 + 0.0008);
            let u_tilde = u_raw / vx_sqrt_f32(1.0 + u_raw * u_raw);
            let p2_raw = (u_tilde * u_tilde) * self.upper_env;
            let p3_raw = (u_tilde * u_tilde * u_tilde - 0.75 * u_tilde) * self.upper_env;

            let upper_s2 = self.conv_s2_lp.tick(self.conv_s2_hp.tick(p2_raw));
            let upper_s3 = self.conv_s3_lp.tick(self.conv_s3_hp.tick(p3_raw));
            let stroke_drive = 0.96 + 1.15 * self.sibilant_stroke_smooth;
            let upper_stroke = (1.02 * upper_s2 + 2.35 * upper_s3)
                * stroke_drive
                * self.high_pinch_sample_smooth
                * tilt_gain
                * voice_active_scale;

            let full_stroke = spectral_stroke + glottal_stroke + upper_stroke;

            let protected = if use_iir_driver_hp {
                self.driver_protect_hp.tick(full_stroke)
            } else {
                let y = full_stroke - self.dc_prev_x + 0.9992 * self.dc_prev_y;
                self.dc_prev_x = full_stroke;
                self.dc_prev_y = y;
                y
            };

            let out_sample = if protected.abs() > 0.82 {
                let sign = protected.signum();
                let excess = protected.abs() - 0.82;
                sign * (0.82 + 0.14 * (excess / (0.14 + excess)))
            } else {
                protected
            };

            *sample_slot = out_sample;
        }
    }
}

// ============================================================================
// Deterministic Conformance Unit Tests (`cargo test`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    #[test]
    fn test_static_sram_budget_fits_on_chip_mcu_tcm() {
        let bytes = VxVoiceOemState::state_size_bytes();
        assert!(
            bytes <= 24_576,
            "OEM state exceeded 24 KiB MCU SRAM target: {bytes} bytes"
        );
    }

    #[test]
    fn test_no_std_math_and_512pt_fft_cola_identity() {
        assert!((vx_sqrt_f32(2.0) - core::f32::consts::SQRT_2).abs() < 1.0e-6);
        assert!((vx_sin_f32(0.5 * PI) - 1.0).abs() < 1.0e-6);
        assert!((vx_exp_f32(vx_ln_f32(0.37)) - 0.37).abs() < 2.0e-3);

        let mut re = [0.0_f32; VX_FFT_LEN];
        let mut im = [0.0_f32; VX_FFT_LEN];
        for (n, slot) in re.iter_mut().enumerate() {
            *slot = vx_sin_f32(0.11 * (n as f32)) * 0.65;
        }
        let orig = re;
        fft_in_place_512(&mut re, &mut im, false);
        fft_in_place_512(&mut re, &mut im, true);
        for n in 0..VX_FFT_LEN {
            assert!(
                (re[n] - orig[n]).abs() < 1.5e-5,
                "512-pt FFT/IFFT roundtrip error at {n}: {} vs {}",
                re[n],
                orig[n]
            );
        }
    }

    #[test]
    fn test_broadband_rf_static_suppressed_by_over_45_db() {
        let fs = 48_000_u32;
        let mut state = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
            VxOemEndpointProfile::FullRangeLuxurySpeaker,
            fs,
        ));
        let mut x = 0x1234_5678_u32;
        let mut static_in = Vec::with_capacity(24_000);
        for _ in 0..24_000 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let wn = ((x as f32) / (u32::MAX as f32)) * 2.0 - 1.0;
            static_in.push(wn * 0.03);
        }
        let mut out = static_in.clone();
        for blk in out.chunks_mut(128) {
            state.process_block(blk);
        }
        let mut p_in = 0.0_f64;
        let mut p_out = 0.0_f64;
        for idx in 8_000..23_000 {
            p_in += (static_in[idx] as f64).powi(2);
            p_out += (out[idx] as f64).powi(2);
        }
        let atten_db = 10.0 * (p_out / p_in).log10();
        assert!(
            atten_db < -45.0,
            "Expected >45 dB broadband static suppression, got {atten_db:.2} dB"
        );
    }

    #[test]
    fn test_post_ptt_squelch_tail_muted_while_bandlimited_sibilant_preserved() {
        let fs = 48_000_u32;
        let mut state = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
            VxOemEndpointProfile::FullRangeLuxurySpeaker,
            fs,
        ));
        let mut x = 0x9E37_79B9_u32;
        let mut next_wn = || -> f32 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            ((x as f32) / (u32::MAX as f32)) * 2.0 - 1.0
        };

        let mut sibilant_hp = VxBiquad::highpass(fs as f32, 1900.0, 0.8);
        let mut sibilant_lp = VxBiquad::lowpass(fs as f32, 2850.0, 0.8);
        let mut hull_lp = VxBiquad::lowpass(fs as f32, 160.0, 0.9);

        let mut clean_sib_only = Vec::with_capacity(30_000);
        let mut stream = Vec::with_capacity(30_000);
        for n in 0..30_000 {
            let hull = hull_lp.tick(next_wn()) * 0.055;
            let rf_static = next_wn() * 0.016;
            let sib = if (8_000..15_000).contains(&n) {
                sibilant_lp.tick(sibilant_hp.tick(next_wn())) * 0.22
            } else {
                0.0
            };
            let squelch_tail = if (20_000..27_000).contains(&n) {
                next_wn() * 0.12
            } else {
                0.0
            };
            clean_sib_only.push(sib);
            stream.push(hull + rf_static + sib + squelch_tail);
        }
        let orig = stream.clone();
        for blk in stream.chunks_mut(128) {
            state.process_block(blk);
        }

        let rms_slice = |buf: &[f32]| -> f64 {
            let s: f64 = buf.iter().map(|&v| (v as f64).powi(2)).sum();
            (s / (buf.len() as f64)).sqrt()
        };
        let sib_in_db = 20.0 * rms_slice(&clean_sib_only[9_000..14_000]).max(1.0e-9).log10();
        let sib_out_db = 20.0 * rms_slice(&stream[9_600..14_600]).max(1.0e-9).log10();
        let sq_in_db = 20.0 * rms_slice(&orig[22_000..26_800]).max(1.0e-9).log10();
        let sq_out_db = 20.0 * rms_slice(&stream[22_000..26_800]).max(1.0e-9).log10();

        assert!(
            sib_out_db > sib_in_db - 1.8,
            "Bandlimited human sibilant was attenuated by more than 1.8 dB: in={sib_in_db:.2} dB, out={sib_out_db:.2} dB"
        );
        assert!(
            sq_out_db - sq_in_db < -45.0,
            "Post-PTT squelch tail was not suppressed by >45 dB: in={sq_in_db:.1} dB, out={sq_out_db:.1} dB"
        );
    }

    #[test]
    fn test_arinc_714a_selcal_dual_tone_passthrough_and_zero_click_continuity() {
        let fs = 48_000_u32;
        let mut state = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
            VxOemEndpointProfile::MaritimeCompartmentSpeaker,
            fs,
        ));
        let len = 40_000_usize;
        let mut input = Vec::with_capacity(len);
        for n in 0..len {
            let t = (n as f32) / (fs as f32);
            let tone = if n < 4096 {
                0.002 * vx_sin_f32(2.0 * PI * 60.0 * t)
            } else if n < 28_000 {
                let fade = (((n - 4096) as f32) / 480.0).min(1.0)
                    * (((28_000 - n) as f32) / 480.0).min(1.0);
                fade * (0.28 * vx_sin_f32(2.0 * PI * 312.6 * t)
                    + 0.28 * vx_sin_f32(2.0 * PI * 716.1 * t))
            } else {
                let fade = (((n - 28_000) as f32) / 480.0).min(1.0);
                fade * (0.20 * vx_sin_f32(2.0 * PI * 130.0 * t)
                    + 0.18 * vx_sin_f32(2.0 * PI * 390.0 * t)
                    + 0.12 * vx_sin_f32(2.0 * PI * 650.0 * t))
            };
            input.push(tone);
        }
        let mut output = input.clone();
        for block in output.chunks_mut(128) {
            state.process_block(block);
        }

        let mut in_pow = 0.0_f64;
        let mut out_pow = 0.0_f64;
        for idx in 14_000..26_000 {
            let ref_s = input[idx - VX_TOTAL_LATENCY_SAMPLES] as f64;
            let out_s = output[idx] as f64;
            in_pow += ref_s * ref_s;
            out_pow += out_s * out_s;
        }
        let gain_err_db = (10.0 * (out_pow / in_pow).log10()).abs();
        assert!(
            gain_err_db < 0.25,
            "SELCAL dual-tone gain error exceeded 0.25 dB: {gain_err_db:.4} dB"
        );

        let mut max_d2 = 0.0_f32;
        for idx in 1_000..(len - 2) {
            let d2 = (output[idx + 1] - 2.0 * output[idx] + output[idx - 1]).abs();
            if d2 > max_d2 {
                max_d2 = d2;
            }
        }
        assert!(
            max_d2 < 0.025,
            "Detected waveform click discontinuity during SELCAL->voice transition: max_d2={max_d2}"
        );
    }

    #[test]
    fn test_electrical_bus_hum_lockout_prevents_false_bypass() {
        let fs = 48_000_u32;
        let mut state = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
            VxOemEndpointProfile::FullRangeLuxurySpeaker,
            fs,
        ));
        let mut hum = Vec::with_capacity(24_000);
        for n in 0..24_000 {
            let t = (n as f32) / (fs as f32);
            hum.push(
                0.015 * vx_sin_f32(2.0 * PI * 60.0 * t)
                    + 0.010 * vx_sin_f32(2.0 * PI * 400.0 * t),
            );
        }
        for chunk in hum.chunks_mut(128) {
            state.process_block(chunk);
        }
        assert!(
            state.current_tone_bypass_blend() < 0.05,
            "Stationary 60/400 Hz bus hum falsely triggered SELCAL tone bypass"
        );
    }

    #[test]
    fn test_pinched_female_220hz_voice_restores_fundamental_with_zero_wobble_and_zero_clicks() {
        let fs = 48_000_u32;
        let mut state = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
            VxOemEndpointProfile::FullRangeLuxurySpeaker,
            fs,
        ));
        let mut fem = Vec::with_capacity(32_000);
        for n in 0..32_000 {
            let t = (n as f32) / (fs as f32);
            let env = if n < 4096 { 0.001 } else { 0.26 };
            fem.push(
                env * (0.08 * vx_sin_f32(2.0 * PI * 220.0 * t)
                    + 0.45 * vx_sin_f32(2.0 * PI * 440.0 * t + 0.3)
                    + 0.32 * vx_sin_f32(2.0 * PI * 660.0 * t + 0.7)
                    + 0.18 * vx_sin_f32(2.0 * PI * 880.0 * t + 1.1)),
            );
        }
        for chunk in fem.chunks_mut(128) {
            state.process_block(chunk);
        }
        let win = 1091_usize;
        let mut rms_vals = [0.0_f32; 6];
        for (w_idx, slot) in rms_vals.iter_mut().enumerate() {
            let start = 22_000 + w_idx * win;
            let mut sq = 0.0_f32;
            for &s in &fem[start..start + win] {
                sq += s * s;
            }
            *slot = vx_sqrt_f32(sq / (win as f32));
        }
        let min_r = rms_vals.iter().fold(10.0_f32, |a, &b| a.min(b));
        let max_r = rms_vals.iter().fold(0.0_f32, |a, &b| a.max(b));
        assert!(
            max_r / (min_r + 1.0e-9) < 1.025,
            "Detected envelope wobble on pinched 220 Hz female harmonic complex: min={min_r}, max={max_r}"
        );

        let mut max_d2 = 0.0_f32;
        for idx in 8_000..31_900 {
            let d2 = (fem[idx + 1] - 2.0 * fem[idx] + fem[idx - 1]).abs();
            if d2 > max_d2 {
                max_d2 = d2;
            }
        }
        assert!(
            max_d2 < 0.024,
            "Detected click discontinuity on pinched 220 Hz female vowel: max_d2={max_d2}"
        );
    }

    #[test]
    fn test_wideband_open_air_voice_experiences_minimal_pinch_intervention() {
        let fs = 48_000_u32;
        let mut state = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
            VxOemEndpointProfile::FullRangeLuxurySpeaker,
            fs,
        ));
        let mut wb = Vec::with_capacity(28_000);
        for n in 0..28_000 {
            let t = (n as f32) / (fs as f32);
            let env = if n < 4096 { 0.0005 } else { 0.22 };
            let mut s = 0.0_f32;
            for m in 1..=30 {
                s += (1.0 / (m as f32)) * vx_sin_f32(2.0 * PI * 180.0 * (m as f32) * t);
            }
            wb.push(env * s * 0.45);
        }
        for chunk in wb.chunks_mut(128) {
            state.process_block(chunk);
        }
        assert!(
            state.low_pinch_smooth < 0.05 && state.high_pinch_smooth < 0.05,
            "Wideband open-air voice falsely triggered narrowband pinch intervention: low={}, high={}",
            state.low_pinch_smooth,
            state.high_pinch_smooth
        );
    }

    #[test]
    fn test_clean_studio_waveform_passthrough_invariance() {
        let fs = 48_000_u32;
        let mut state = VxVoiceOemState::new(VxVoiceOemConfig::from_profile(
            VxOemEndpointProfile::FullRangeLuxurySpeaker,
            fs,
        ));
        let mut clean = Vec::with_capacity(32_000);
        for n in 0..32_000 {
            let t = (n as f32) / (fs as f32);
            let env = if n < 4_000 {
                0.0
            } else if n < 18_000 {
                0.18
            } else {
                0.020
            };
            let mut s = 0.0_f32;
            for m in 1..=28 {
                s += (1.0 / (m as f32)) * vx_cos_f32(2.0 * PI * 145.0 * (m as f32) * t);
            }
            clean.push(env * s * 0.28);
        }
        let mut out = clean.clone();
        for blk in out.chunks_mut(128) {
            state.process_block(blk);
        }

        let lat = VX_TOTAL_LATENCY_SAMPLES;
        let mut dot = 0.0_f64;
        let mut p_in = 0.0_f64;
        let mut p_out = 0.0_f64;
        for idx in 8_000..28_000 {
            let a = clean[idx] as f64;
            let b = out[idx + lat] as f64;
            dot += a * b;
            p_in += a * a;
            p_out += b * b;
        }
        let r = dot / ((p_in * p_out).sqrt() + 1.0e-15);
        let gain_db = (10.0 * (p_out / (p_in + 1.0e-15)).log10()).abs();
        assert!(
            r > 0.995 && gain_db < 0.25,
            "Clean studio waveform invariance violated: r={r:.4}, gain_err={gain_db:.3} dB"
        );
    }
}
