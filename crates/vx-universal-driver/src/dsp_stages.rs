// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Six-stage deterministic `#![no_std]` stereo speaker physics processor (`23,880` bytes SRAM).

use crate::math_and_types::*;
use crate::pa_hum_and_touring::*;
use crate::*;
use core::f32::consts::PI;

// ============================================================================
// Fixed Static Stereo Universal Driver State (`VxUniversalDriverState`)
// ============================================================================

#[repr(C)]
pub struct VxUniversalDriverState {
    pub(crate) config: VxUniversalDriverConfig,
    // Stage 1: Stereo Scale-Free C1 Cubic-Hermite De-Clippers
    pub(crate) declip_l: VxDrvHermiteDeclipChannel,
    pub(crate) declip_r: VxDrvHermiteDeclipChannel,
    // Stage 2: 512-Point Zero-Phase Root-Hann Mid/Side COLA Engine
    pub(crate) sine_win: [f32; VX_DRV_FFT_LEN],
    pub(crate) mid_in_ring: [f32; VX_DRV_FFT_LEN],
    pub(crate) side_in_ring: [f32; VX_DRV_FFT_LEN],
    pub(crate) mid_out_accum: [f32; VX_DRV_FFT_LEN],
    pub(crate) side_out_accum: [f32; VX_DRV_FFT_LEN],
    pub(crate) mid_hop_fifo: [f32; VX_DRV_FFT_HOP],
    pub(crate) side_hop_fifo: [f32; VX_DRV_FFT_HOP],
    pub(crate) sub_delay_ring: [f32; VX_DRV_FFT_LEN],
    pub(crate) ola_pos: usize,
    pub(crate) hops_processed: u32,
    // Stage 3: Rolling Zero-AI Speech-vs.-Music Sensor & Minimum-Statistics Hiss Tracker
    pub(crate) smooth_mid_psd: [f32; VX_DRV_BINS],
    pub(crate) noise_mid_psd: [f32; VX_DRV_BINS],
    pub(crate) min_slots: [[f32; VX_DRV_BINS]; 4],
    pub(crate) min_slot_idx: usize,
    pub(crate) min_slot_hops: u32,
    pub(crate) chord_min_window: [f32; VX_DRV_BINS],
    pub(crate) chord_avg_window: [f32; VX_DRV_BINS],
    pub(crate) chord_window_hops: u32,
    pub(crate) sustained_chord_ratio: f32,
    pub(crate) speech_solo_blend: f32,
    pub(crate) hop_attack_openness: f32,
    // Stage 4: Sub-Excursion Harmonic Chest Translator & Attack-Preserving Cone Sustain Guard
    pub(crate) sub_extract_lp1: VxDrvBiquad,
    pub(crate) sub_extract_lp2: VxDrvBiquad,
    pub(crate) sub_harm_hp: VxDrvBiquad,
    pub(crate) sub_harm_lp: VxDrvBiquad,
    pub(crate) sub_env: f32,
    pub(crate) bass_sense_lp: VxDrvBiquad,
    pub(crate) bass_env_fast: f32,
    pub(crate) bass_env_slow: f32,
    pub(crate) sustain_tame_gain: f32,
    // Stage 5: 3-Hop (512-Frame) Lookahead-Synchronized Stereo-Linked DAC Safe Ceiling
    pub(crate) hop_peak_cur: f32,
    pub(crate) hop_peak_prev1: f32,
    pub(crate) hop_peak_prev2: f32,
    pub(crate) ceiling_gain_smooth: f32,
    // Stage 6 (Law 72): Concert PA Stage-Snake & DMX Dimmer Hum Shield + Post-Amp Terminal Servo + 28 Hz Infrasonic HPF
    pub(crate) pa_hum_servo: VxDrvPaHumServo,
    pub(crate) subsonic_hp_l1: VxDrvBiquad,
    pub(crate) subsonic_hp_l2: VxDrvBiquad,
    pub(crate) subsonic_hp_r1: VxDrvBiquad,
    pub(crate) subsonic_hp_r2: VxDrvBiquad,
}

impl VxUniversalDriverState {
    pub const fn state_size_bytes() -> usize {
        core::mem::size_of::<Self>()
    }

    fn sanitize_config(mut cfg: VxUniversalDriverConfig) -> VxUniversalDriverConfig {
        cfg.sample_rate_hz = cfg.sample_rate_hz.clamp(8_000, 384_000);
        let finite_or = |v: f32, lo: f32, hi: f32, fb: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                fb
            }
        };
        cfg.dac_safe_ceiling = finite_or(cfg.dac_safe_ceiling, 0.85, 1.00, 0.975);
        cfg.auto_voice_hiss_peel_amount =
            finite_or(cfg.auto_voice_hiss_peel_amount, 0.0, 0.95, 0.0);
        cfg.dialogue_focus_gain = finite_or(cfg.dialogue_focus_gain, 0.0, 1.0, 0.0);
        cfg.sub_harmonic_punch_gain = finite_or(cfg.sub_harmonic_punch_gain, 0.0, 1.0, 0.0);
        cfg.tweeter_glare_cooling_gain = finite_or(cfg.tweeter_glare_cooling_gain, 0.0, 1.0, 0.0);
        cfg
    }

    pub fn new(config: VxUniversalDriverConfig) -> Self {
        let safe_cfg = Self::sanitize_config(config);
        let safe_sr = safe_cfg.sample_rate_hz;
        let fs = safe_sr as f32;

        let mut sine_win = [0.0f32; VX_DRV_FFT_LEN];
        for (n, slot) in sine_win.iter_mut().enumerate() {
            *slot = vx_drv_sin_f32(PI * ((n as f32) + 0.5) / (VX_DRV_FFT_LEN as f32));
        }

        let sub_fc = Self::bucket_cutoff_hz(safe_cfg.speaker_bucket).max(20.0);
        Self {
            config: safe_cfg,
            declip_l: VxDrvHermiteDeclipChannel::new(),
            declip_r: VxDrvHermiteDeclipChannel::new(),
            sine_win,
            mid_in_ring: [0.0; VX_DRV_FFT_LEN],
            side_in_ring: [0.0; VX_DRV_FFT_LEN],
            mid_out_accum: [0.0; VX_DRV_FFT_LEN],
            side_out_accum: [0.0; VX_DRV_FFT_LEN],
            mid_hop_fifo: [0.0; VX_DRV_FFT_HOP],
            side_hop_fifo: [0.0; VX_DRV_FFT_HOP],
            sub_delay_ring: [0.0; VX_DRV_FFT_LEN],
            ola_pos: 0,
            hops_processed: 0,
            smooth_mid_psd: [1.0e-8; VX_DRV_BINS],
            noise_mid_psd: [1.0e-8; VX_DRV_BINS],
            min_slots: [[1.0e-4; VX_DRV_BINS]; 4],
            min_slot_idx: 0,
            min_slot_hops: 0,
            chord_min_window: [f32::MAX; VX_DRV_BINS],
            chord_avg_window: [0.0; VX_DRV_BINS],
            chord_window_hops: 0,
            sustained_chord_ratio: 0.0,
            speech_solo_blend: 0.0,
            hop_attack_openness: 0.0,
            sub_extract_lp1: VxDrvBiquad::lowpass(fs, sub_fc, 0.707),
            sub_extract_lp2: VxDrvBiquad::lowpass(fs, sub_fc, 0.707),
            sub_harm_hp: VxDrvBiquad::highpass(fs, sub_fc * 0.82, 0.707),
            sub_harm_lp: VxDrvBiquad::lowpass(fs, (sub_fc * 2.85).min(340.0), 0.707),
            sub_env: 0.001,
            bass_sense_lp: VxDrvBiquad::lowpass(fs, 260.0, 0.707),
            bass_env_fast: 0.0,
            bass_env_slow: 0.0,
            sustain_tame_gain: 1.0,
            hop_peak_cur: 0.0,
            hop_peak_prev1: 0.0,
            hop_peak_prev2: 0.0,
            ceiling_gain_smooth: 1.0,
            pa_hum_servo: VxDrvPaHumServo::new(),
            subsonic_hp_l1: VxDrvBiquad::highpass(fs, sub_fc, 0.707),
            subsonic_hp_l2: VxDrvBiquad::highpass(fs, sub_fc, 0.707),
            subsonic_hp_r1: VxDrvBiquad::highpass(fs, sub_fc, 0.707),
            subsonic_hp_r2: VxDrvBiquad::highpass(fs, sub_fc, 0.707),
        }
    }

    #[inline]
    pub(crate) const fn bucket_cutoff_hz(bucket: VxSpeakerSizeBucket) -> f32 {
        match bucket {
            VxSpeakerSizeBucket::FullRange20Hz => 0.0,
            VxSpeakerSizeBucket::TouringConcertLineArrayAndSub28Hz => 24.0,
            VxSpeakerSizeBucket::MidSizeCarOrSoundbar55Hz => 55.0,
            VxSpeakerSizeBucket::PoweredStageWedgeAndPaCabinet65Hz => 65.0,
            VxSpeakerSizeBucket::CompactLaptopOrMobile112Hz => 112.0,
        }
    }

    /// Returns the exact active pipeline latency in sample frames (`640` in OS mode; `128` = `1.33 ms` @ `96 kHz`
    /// in Concert Touring Low-Latency mode with Hermite de-clip; `0` frames when Hermite de-clip is bypassed).
    pub const fn active_latency_frames(&self) -> usize {
        let declip_lat = if self.config.enable_hermite_declip != 0 {
            VX_DRV_DECLIP_LEN
        } else {
            0
        };
        if self.config.touring_low_latency_mode != 0 {
            declip_lat
        } else {
            VX_DRV_DECLIP_LEN + VX_DRV_FFT_LEN
        }
    }

    pub const fn detected_pa_mains_hum_hz(&self) -> u8 {
        self.pa_hum_servo.detected_mains_hz
    }

    pub const fn pa_hum_shield_locked(&self) -> bool {
        self.pa_hum_servo.locked
    }

    /// Feeds live speaker output-terminal voltage sense `(sense_left_v, sense_right_v)` back into
    /// the `Law 72b` active power-supply hum servo so hum born *after* the DSP chip inside analog
    /// amplifier rails is canceled during idle stage breaks.
    pub fn feed_post_amp_terminal_sense(
        &mut self,
        sense_left_v: f32,
        sense_right_v: f32,
        amp_linear_gain: f32,
    ) {
        if self.config.enable_pa_line_hum_shield != 0 {
            self.pa_hum_servo.feed_terminal_voltage_sense(
                sense_left_v,
                sense_right_v,
                amp_linear_gain,
            );
        }
    }

    pub fn update_config(&mut self, config: VxUniversalDriverConfig) {
        let safe_cfg = Self::sanitize_config(config);
        let safe_sr = safe_cfg.sample_rate_hz;
        let prev_bucket = self.config.speaker_bucket;
        let prev_sr = self.config.sample_rate_hz;
        self.config = safe_cfg;
        if prev_bucket != self.config.speaker_bucket || prev_sr != safe_sr {
            let fs = safe_sr as f32;
            let sub_fc = Self::bucket_cutoff_hz(self.config.speaker_bucket).max(20.0);
            self.sub_extract_lp1 = VxDrvBiquad::lowpass(fs, sub_fc, 0.707);
            self.sub_extract_lp2 = VxDrvBiquad::lowpass(fs, sub_fc, 0.707);
            self.sub_harm_hp = VxDrvBiquad::highpass(fs, sub_fc * 0.82, 0.707);
            self.sub_harm_lp = VxDrvBiquad::lowpass(fs, (sub_fc * 2.85).min(340.0), 0.707);
            self.bass_sense_lp = VxDrvBiquad::lowpass(fs, 260.0, 0.707);
            self.subsonic_hp_l1 = VxDrvBiquad::highpass(fs, sub_fc, 0.707);
            self.subsonic_hp_l2 = VxDrvBiquad::highpass(fs, sub_fc, 0.707);
            self.subsonic_hp_r1 = VxDrvBiquad::highpass(fs, sub_fc, 0.707);
            self.subsonic_hp_r2 = VxDrvBiquad::highpass(fs, sub_fc, 0.707);
        }
    }

    pub fn supply_vxd1_vocal_weight_u16(&mut self, active: bool, vocal_weight_u16: u16) {
        self.config.vxd1_metadata_active = u8::from(active);
        self.config.vxd1_vocal_weight_u16 = vocal_weight_u16;
    }

    pub fn reset(&mut self) {
        let cfg = self.config;
        *self = Self::new(cfg);
    }

    pub const fn live_speech_solo_blend(&self) -> f32 {
        self.speech_solo_blend
    }

    pub const fn total_repaired_clipped_plateaus(&self) -> u32 {
        self.declip_l
            .repaired_count
            .saturating_add(self.declip_r.repaired_count)
    }

    pub(crate) fn process_mid_side_cola_hop(&mut self) {
        let fs = self.config.sample_rate_hz as f32;
        let bin_hz = fs / (VX_DRV_FFT_LEN as f32);

        let mut re_m = [0.0f32; VX_DRV_FFT_LEN];
        let mut im_m = [0.0f32; VX_DRV_FFT_LEN];
        let mut re_s = [0.0f32; VX_DRV_FFT_LEN];
        let mut im_s = [0.0f32; VX_DRV_FFT_LEN];

        for k in 0..VX_DRV_FFT_LEN {
            let idx = (self.ola_pos + k) % VX_DRV_FFT_LEN;
            let w = self.sine_win[k];
            re_m[k] = self.mid_in_ring[idx] * w;
            re_s[k] = self.side_in_ring[idx] * w;
        }
        radix2_fft_512_exact(&mut re_m, &mut im_m, false);
        radix2_fft_512_exact(&mut re_s, &mut im_s, false);

        self.hops_processed = self.hops_processed.saturating_add(1);

        let mut psd_m = [0.0f32; VX_DRV_BINS];
        let mut psd_s = [0.0f32; VX_DRV_BINS];
        for k in 0..VX_DRV_BINS {
            let pm = re_m[k] * re_m[k] + im_m[k] * im_m[k];
            let ps = re_s[k] * re_s[k] + im_s[k] * im_s[k];
            psd_m[k] = pm;
            psd_s[k] = ps;
            if self.hops_processed <= 3 {
                self.smooth_mid_psd[k] = pm + 1.0e-14;
            } else {
                self.smooth_mid_psd[k] = 0.64 * self.smooth_mid_psd[k] + 0.36 * (pm + 1.0e-14);
            }
        }

        // Rolling minimum-statistics noise floor (`~384 ms` across 4 slots x 18 hops)
        let in_boot = self.hops_processed <= 6;
        for k in 0..VX_DRV_BINS {
            let sp = self.smooth_mid_psd[k];
            if in_boot {
                self.noise_mid_psd[k] = sp;
                let seed = sp / 2.35;
                for slot in &mut self.min_slots {
                    slot[k] = seed;
                }
            } else {
                if sp < self.min_slots[self.min_slot_idx][k] {
                    self.min_slots[self.min_slot_idx][k] = sp;
                }
                let mut rmin = self.min_slots[0][k];
                for slot in self.min_slots.iter().skip(1) {
                    if slot[k] < rmin {
                        rmin = slot[k];
                    }
                }
                let target_n = rmin * 2.35;
                let n_rate = if target_n > self.noise_mid_psd[k] {
                    0.08
                } else {
                    0.35
                };
                self.noise_mid_psd[k] += n_rate * (target_n - self.noise_mid_psd[k]);
            }
        }
        if !in_boot {
            self.min_slot_hops += 1;
            if self.min_slot_hops >= 18 {
                self.min_slot_hops = 0;
                self.min_slot_idx = (self.min_slot_idx + 1) & 3;
                self.min_slots[self.min_slot_idx] = self.smooth_mid_psd;
            }
        }

        // Rolling 50 ms Zero-AI Speech-vs.-Polyphonic-Music Sensor
        let k_150 = ((150.0 / bin_hz) as usize).clamp(1, 16);
        let k_3400 = ((3_400.0 / bin_hz) as usize).clamp(k_150 + 6, VX_DRV_BINS - 3);
        let mut mid_voice_band = 0.0f32;
        let mut side_voice_band = 0.0f32;
        let mut noise_voice_band = 0.0f32;
        for k in k_150..=k_3400 {
            mid_voice_band += psd_m[k];
            side_voice_band += psd_s[k];
            noise_voice_band += self.noise_mid_psd[k];
        }

        // Update 16-hop (`~85 ms`) sustained chord persistence window on active signal hops
        let active_snr = mid_voice_band / (noise_voice_band + 1.0e-11);
        if active_snr > 3.2 {
            self.chord_window_hops += 1;
            for (k, &pm_val) in psd_m.iter().enumerate().take(k_3400 + 1).skip(k_150) {
                self.chord_avg_window[k] += pm_val;
                if pm_val < self.chord_min_window[k] {
                    self.chord_min_window[k] = pm_val;
                }
            }
            if self.chord_window_hops >= 32 {
                let inv_h = 1.0 / (self.chord_window_hops as f32);
                let mut m_sum = 0.0f32;
                let mut a_sum = 0.0f32;
                let mut sustained_peaks = 0u32;
                for k in k_150..=k_3400 {
                    let avg_k = self.chord_avg_window[k] * inv_h;
                    let min_k = if self.chord_min_window[k] < f32::MAX {
                        self.chord_min_window[k]
                    } else {
                        0.0
                    };
                    if avg_k > self.noise_mid_psd[k] * 6.0 && min_k > 0.30 * avg_k {
                        sustained_peaks += 1;
                    }
                    m_sum += min_k;
                    a_sum += avg_k;
                    self.chord_min_window[k] = f32::MAX;
                    self.chord_avg_window[k] = 0.0;
                }
                self.chord_window_hops = 0;
                let persist = if sustained_peaks >= 5 {
                    (m_sum / (a_sum + 1.0e-11)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                self.sustained_chord_ratio = 0.40 * self.sustained_chord_ratio + 0.60 * persist;
            }
        }

        let side_to_mid = side_voice_band / (mid_voice_band + 1.0e-11);
        let peel_cfg = if self.config.auto_voice_hiss_peel_amount.is_finite() {
            self.config.auto_voice_hiss_peel_amount.clamp(0.0, 0.95)
        } else {
            0.0
        };
        // Solo center speech / quiet pause between spoken words vs wide stereo / sustained polyphonic music:
        let is_poly_or_stereo_music =
            (mid_voice_band > 1.0e-7 && side_to_mid > 0.16) || self.sustained_chord_ratio > 0.22;
        let speech_target = if peel_cfg <= 0.001 || is_poly_or_stereo_music {
            0.0
        } else {
            1.0
        };
        let blend_rate = if speech_target < self.speech_solo_blend {
            0.36
        } else {
            0.14
        };
        self.speech_solo_blend += blend_rate * (speech_target - self.speech_solo_blend);

        let sub_cut_hz = Self::bucket_cutoff_hz(self.config.speaker_bucket);
        let diag_cfg = self.config.dialogue_focus_gain.clamp(0.0, 1.0);
        let cool_cfg = self.config.tweeter_glare_cooling_gain.clamp(0.0, 1.0);
        let vxd1_active = self.config.vxd1_metadata_active != 0;
        let vxd1_weight = (self.config.vxd1_vocal_weight_u16 as f32) / 65_535.0;

        // Precompute raw Partition-of-Unity vocal mask `V_k` and raw Mid/Side zero-phase weights
        let mut vocal_mask_raw = [0.0f32; VX_DRV_BINS];
        if diag_cfg > 0.0001 {
            for k in 1..VX_DRV_BINS {
                let f = (k as f32) * bin_hz;
                if (150.0..=3_850.0).contains(&f) {
                    let band_taper = if f < 260.0 {
                        (f - 150.0) / 110.0
                    } else if f <= 2_850.0 {
                        1.0
                    } else {
                        (3_850.0 - f) / 1_000.0
                    };
                    let center_coh = psd_m[k] / (psd_m[k] + 1.35 * psd_s[k] + 1.0e-12);
                    let base_v = if vxd1_active {
                        vxd1_weight * band_taper * center_coh
                    } else {
                        band_taper * center_coh
                    };
                    vocal_mask_raw[k] = base_v.clamp(0.0, 1.0);
                }
            }
        }

        let mut raw_gm = [1.0f32; VX_DRV_BINS];
        let mut raw_gs = [1.0f32; VX_DRV_BINS];

        for k in 0..VX_DRV_BINS {
            let f = (k as f32) * bin_hz;
            let mut gm = 1.0f32;
            let mut gs = 1.0f32;

            // 1. Zero-phase sub-cutoff cone excursion protection (`Compact 112 Hz` / `MidSize 55 Hz`)
            if sub_cut_hz > 1.0 && f < sub_cut_hz {
                let u = (f / sub_cut_hz).clamp(0.0, 1.0);
                let s = vx_drv_sin_f32(0.5 * PI * u);
                let hp_w = s * s * s * s;
                gm *= hp_w;
                gs *= hp_w;
            }

            // 2. Partition-of-Unity Mid/Side Dialogue Focus (`V_sm * (1 + boost) + (1 - V_sm) == 1 + boost * V_sm`)
            if diag_cfg > 0.0001 && k > 0 {
                let v_sm = 0.25 * vocal_mask_raw[k - 1]
                    + 0.50 * vocal_mask_raw[k]
                    + 0.25 * vocal_mask_raw[(k + 1).min(VX_DRV_BINS - 1)];
                gm *= 1.0 + 0.85 * diag_cfg * v_sm;
                // `gs` stays at 1.000000 so stereo side instruments and width never pump!
            }

            // 3. Rolling Zero-AI Background Hiss Peel (active strictly during solo center speech)
            let eff_peel = peel_cfg * self.speech_solo_blend;
            if eff_peel > 0.002 && !in_boot {
                let g_floor = (1.0 - eff_peel).clamp(0.05, 1.0);
                let gamma = self.smooth_mid_psd[k] / (self.noise_mid_psd[k] + 1.0e-14);
                let post = (gamma - 1.55).max(0.0);
                let wiener = (post / (1.0 + post)).clamp(g_floor, 1.0);
                let h_gain = 1.0 - eff_peel * (1.0 - wiener);
                gm *= h_gain;
                gs *= h_gain;
            }

            // 4. High-to-Low Spectral Cooling on narrow persistent `3.6–9.2 kHz` metallic tweeter spikes
            if cool_cfg > 0.001 && (3_600.0..=9_200.0).contains(&f) && k >= 7 && k + 7 < VX_DRV_BINS
            {
                let neigh_m = (psd_m[k - 6]
                    + psd_m[k - 5]
                    + psd_m[k - 4]
                    + psd_m[k - 3]
                    + psd_m[k + 3]
                    + psd_m[k + 4]
                    + psd_m[k + 5]
                    + psd_m[k + 6])
                    * 0.125;
                let spike_ratio = psd_m[k] / (neigh_m + 1.0e-12);
                if spike_ratio > 4.5 {
                    let cool_depth = ((spike_ratio - 4.5) / 14.0).clamp(0.0, 0.62);
                    let sustain_weight = (1.0 - self.hop_attack_openness).clamp(0.15, 1.0);
                    let cool_g = 1.0 - cool_cfg * sustain_weight * cool_depth;
                    gm *= cool_g;
                    gs *= cool_g;
                }
            }

            raw_gm[k] = gm;
            raw_gs[k] = gs;
        }

        // Apply 3-bin binomial zero-phase mask smoothing (except exact 1.0 unity bypass)
        for k in 0..VX_DRV_BINS {
            let gm = if k == 0 || k == VX_DRV_BINS - 1 {
                raw_gm[k]
            } else {
                0.25 * raw_gm[k - 1] + 0.50 * raw_gm[k] + 0.25 * raw_gm[k + 1]
            };
            let gs = if k == 0 || k == VX_DRV_BINS - 1 {
                raw_gs[k]
            } else {
                0.25 * raw_gs[k - 1] + 0.50 * raw_gs[k] + 0.25 * raw_gs[k + 1]
            };

            re_m[k] *= gm;
            im_m[k] *= gm;
            re_s[k] *= gs;
            im_s[k] *= gs;

            if k > 0 && k < VX_DRV_BINS - 1 {
                let mirror = VX_DRV_FFT_LEN - k;
                re_m[mirror] = re_m[k];
                im_m[mirror] = -im_m[k];
                re_s[mirror] = re_s[k];
                im_s[mirror] = -im_s[k];
            }
        }
        im_m[0] = 0.0;
        im_m[VX_DRV_BINS - 1] = 0.0;
        im_s[0] = 0.0;
        im_s[VX_DRV_BINS - 1] = 0.0;

        radix2_fft_512_exact(&mut re_m, &mut im_m, true);
        radix2_fft_512_exact(&mut re_s, &mut im_s, true);

        for k in 0..VX_DRV_FFT_LEN {
            let w = self.sine_win[k];
            self.mid_out_accum[k] += re_m[k] * w;
            self.side_out_accum[k] += re_s[k] * w;
        }
        self.mid_hop_fifo
            .copy_from_slice(&self.mid_out_accum[0..VX_DRV_FFT_HOP]);
        self.side_hop_fifo
            .copy_from_slice(&self.side_out_accum[0..VX_DRV_FFT_HOP]);
        for k in 0..VX_DRV_FFT_HOP {
            self.mid_out_accum[k] = self.mid_out_accum[k + VX_DRV_FFT_HOP];
            self.mid_out_accum[k + VX_DRV_FFT_HOP] = 0.0;
            self.side_out_accum[k] = self.side_out_accum[k + VX_DRV_FFT_HOP];
            self.side_out_accum[k + VX_DRV_FFT_HOP] = 0.0;
        }

        // Advance 3-hop lookahead peak pipeline
        self.hop_peak_prev2 = self.hop_peak_prev1;
        self.hop_peak_prev1 = self.hop_peak_cur;
        self.hop_peak_cur = 0.0;
    }

    /// Process one stereo sample frame `(left, right)` in place with zero heap allocations.
    #[inline]
    pub fn tick_stereo(&mut self, left_io: &mut f32, right_io: &mut f32) {
        let raw_l = if left_io.is_finite() {
            left_io.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let raw_r = if right_io.is_finite() {
            right_io.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let declip_on = self.config.enable_hermite_declip != 0;
        let touring_ll = self.config.touring_low_latency_mode != 0;

        let (mut dec_l, mut dec_r, lookahead_n) = if touring_ll && !declip_on {
            (raw_l, raw_r, 0_usize)
        } else {
            (
                self.declip_l.tick(raw_l, declip_on),
                self.declip_r.tick(raw_r, declip_on),
                VX_DRV_DECLIP_LEN,
            )
        };

        // Law 72a: Front-door Concert PA Stage-Snake Ground-Loop & 15-Harmonic DMX/SCR Dimmer Hum Shield
        // + Law 72b Post-Amp Terminal-Sense Servo (freezes 1.33 ms ahead @ 96 kHz on 60 Hz kick drums!).
        if self.config.enable_pa_line_hum_shield != 0 {
            self.pa_hum_servo.tick_pa_front_door(
                self.config.sample_rate_hz,
                self.config.pa_mains_hz_mode,
                lookahead_n,
                raw_l,
                raw_r,
                &mut dec_l,
                &mut dec_r,
            );
        }

        let frame_peak = dec_l.abs().max(dec_r.abs());
        if frame_peak > self.hop_peak_cur {
            self.hop_peak_cur = frame_peak;
        }

        let bucket = self.config.speaker_bucket;
        let (mut mid_out, side_out, sub_delayed) = if touring_ll {
            // Sub-millisecond / 1.33 ms @ 96 kHz Concert Touring Signal Path (bypasses 512-sample COLA buffer):
            // Applies optional 4th-order Linkwitz-Riley subsonic excursion protection on stage wedges (65 Hz),
            // preserving 100% phase-locked 60 Hz kick-drum chest impact on Touring Line-Array & Sub rigs!
            let (filt_l, filt_r) =
                if bucket == VxSpeakerSizeBucket::PoweredStageWedgeAndPaCabinet65Hz {
                    (
                        self.subsonic_hp_l2.tick(self.subsonic_hp_l1.tick(dec_l)),
                        self.subsonic_hp_r2.tick(self.subsonic_hp_r1.tick(dec_r)),
                    )
                } else {
                    (dec_l, dec_r)
                };
            self.ola_pos = (self.ola_pos + 1) % VX_DRV_FFT_LEN;
            if self.ola_pos.is_multiple_of(VX_DRV_FFT_HOP) {
                self.hop_peak_prev2 = self.hop_peak_prev1;
                self.hop_peak_prev1 = self.hop_peak_cur;
                self.hop_peak_cur = 0.0;
            }
            let m = 0.5 * (filt_l + filt_r);
            let s = 0.5 * (filt_l - filt_r);
            let sub_now = self
                .sub_extract_lp2
                .tick(self.sub_extract_lp1.tick(0.5 * (dec_l + dec_r)));
            (m, s, sub_now)
        } else {
            let mid_in = 0.5 * (dec_l + dec_r);
            let side_in = 0.5 * (dec_l - dec_r);
            let sub_raw = self.sub_extract_lp2.tick(self.sub_extract_lp1.tick(mid_in));
            let sub_del = self.sub_delay_ring[self.ola_pos];
            self.sub_delay_ring[self.ola_pos] = sub_raw;

            let hop_idx = self.ola_pos % VX_DRV_FFT_HOP;
            let m_out = self.mid_hop_fifo[hop_idx];
            let s_out = self.side_hop_fifo[hop_idx];

            self.mid_in_ring[self.ola_pos] = mid_in;
            self.side_in_ring[self.ola_pos] = side_in;
            self.ola_pos = (self.ola_pos + 1) % VX_DRV_FFT_LEN;
            if self.ola_pos.is_multiple_of(VX_DRV_FFT_HOP) {
                self.process_mid_side_cola_hop();
            }
            (m_out, s_out, sub_del)
        };

        // Sub-Excursion Orthogonal Upper-Bass Chest Translator (`2f` and `3f` phase-locked harmonics)
        let punch_cfg = self.config.sub_harmonic_punch_gain.clamp(0.0, 1.0);
        if !matches!(
            bucket,
            VxSpeakerSizeBucket::FullRange20Hz
                | VxSpeakerSizeBucket::TouringConcertLineArrayAndSub28Hz
        ) && punch_cfg > 0.001
        {
            let sub_abs = sub_delayed.abs();
            let env_rate = if sub_abs > self.sub_env { 0.04 } else { 0.002 };
            self.sub_env += env_rate * (sub_abs - self.sub_env);
            if !self.sub_env.is_finite() || self.sub_env.abs() < 1.0e-15 {
                self.sub_env = 0.0;
            }
            let norm_u = sub_delayed / (1.10 * self.sub_env + 1.0e-4);
            let soft_u = norm_u / vx_drv_sqrt_f32(1.0 + norm_u * norm_u);
            let p2 = (soft_u * soft_u - 0.32) * self.sub_env;
            let p3 = (soft_u * soft_u * soft_u - 0.75 * soft_u) * self.sub_env;
            let harm_raw = 2.60 * p2 + 3.60 * p3;
            let harm_bp = self.sub_harm_lp.tick(self.sub_harm_hp.tick(harm_raw));
            mid_out += punch_cfg * 1.25 * harm_bp;
        }

        // Attack-Preserving Cone Sustain Guard (protects 5-8 ms transient snap, tames >80 ms bass drone)
        let bass_s = self.bass_sense_lp.tick(mid_out).abs();
        let f_rate = if bass_s > self.bass_env_fast {
            0.025
        } else {
            0.003
        };
        let s_rate = if bass_s > self.bass_env_slow {
            0.0005
        } else {
            0.0003
        };
        self.bass_env_fast += f_rate * (bass_s - self.bass_env_fast);
        self.bass_env_slow += s_rate * (bass_s - self.bass_env_slow);
        if !self.bass_env_fast.is_finite() || self.bass_env_fast.abs() < 1.0e-15 {
            self.bass_env_fast = 0.0;
        }
        if !self.bass_env_slow.is_finite() || self.bass_env_slow.abs() < 1.0e-15 {
            self.bass_env_slow = 0.0;
        }

        let atk_open = ((self.bass_env_fast - 1.12 * self.bass_env_slow)
            / (0.55 * self.bass_env_fast + 1.0e-5))
            .clamp(0.0, 1.0);
        self.hop_attack_openness = 0.98 * self.hop_attack_openness + 0.02 * atk_open;

        if !matches!(
            bucket,
            VxSpeakerSizeBucket::FullRange20Hz
                | VxSpeakerSizeBucket::TouringConcertLineArrayAndSub28Hz
        ) {
            let sustain_thresh = match bucket {
                VxSpeakerSizeBucket::CompactLaptopOrMobile112Hz => 0.22,
                VxSpeakerSizeBucket::PoweredStageWedgeAndPaCabinet65Hz => 0.28,
                VxSpeakerSizeBucket::MidSizeCarOrSoundbar55Hz => 0.30,
                VxSpeakerSizeBucket::FullRange20Hz
                | VxSpeakerSizeBucket::TouringConcertLineArrayAndSub28Hz => 10.0,
            };
            let target_tame = if self.bass_env_slow > sustain_thresh && atk_open < 0.35 {
                let raw_t = (sustain_thresh / (self.bass_env_slow + 1.0e-6)).clamp(0.45, 1.0);
                raw_t + atk_open * (1.0 - raw_t)
            } else {
                1.0
            };
            let t_rate = if target_tame < self.sustain_tame_gain {
                0.008
            } else {
                0.015
            };
            self.sustain_tame_gain += t_rate * (target_tame - self.sustain_tame_gain);
            mid_out *= self.sustain_tame_gain;
        } else {
            self.sustain_tame_gain = 1.0;
        }

        let mut out_l = mid_out + side_out;
        let mut out_r = mid_out - side_out;

        // 512-Frame Lookahead-Synchronized Stereo-Linked DAC Safe Ceiling (`0.0000 dB` L/R shift)
        let dac_ceil = if self.config.dac_safe_ceiling.is_finite() {
            self.config.dac_safe_ceiling.clamp(0.85, 1.00)
        } else {
            0.975
        };
        let pipe_max = self
            .hop_peak_cur
            .max(self.hop_peak_prev1)
            .max(self.hop_peak_prev2)
            .max(out_l.abs())
            .max(out_r.abs());

        let target_ceil_g = if pipe_max.is_finite() && pipe_max > dac_ceil {
            (dac_ceil / pipe_max).clamp(0.50, 1.0)
        } else {
            1.0
        };
        if target_ceil_g < self.ceiling_gain_smooth {
            self.ceiling_gain_smooth += 0.045 * (target_ceil_g - self.ceiling_gain_smooth);
        } else if self.ceiling_gain_smooth < 0.999_99 {
            self.ceiling_gain_smooth += 0.0015 * (1.0 - self.ceiling_gain_smooth);
        } else {
            self.ceiling_gain_smooth = 1.0;
        }

        out_l *= self.ceiling_gain_smooth;
        out_r *= self.ceiling_gain_smooth;

        // Final hard DAC rail safety (`<= dac_ceil` if sudden ultrasonic step exceeded lookahead ramp)
        *left_io = if out_l.is_finite() && out_l.abs() >= 1.0e-15 {
            out_l.clamp(-dac_ceil, dac_ceil)
        } else {
            0.0
        };
        *right_io = if out_r.is_finite() && out_r.abs() >= 1.0e-15 {
            out_r.clamp(-dac_ceil, dac_ceil)
        } else {
            0.0
        };
    }

    pub fn process_interleaved_stereo(&mut self, interleaved_lr: &mut [f32]) {
        let frames = interleaved_lr.len() / 2;
        for i in 0..frames {
            let mut l = interleaved_lr[i * 2];
            let mut r = interleaved_lr[i * 2 + 1];
            self.tick_stereo(&mut l, &mut r);
            interleaved_lr[i * 2] = l;
            interleaved_lr[i * 2 + 1] = r;
        }
    }

    pub fn process_planar_stereo(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len().min(right.len());
        for i in 0..frames {
            self.tick_stereo(&mut left[i], &mut right[i]);
        }
    }
}
