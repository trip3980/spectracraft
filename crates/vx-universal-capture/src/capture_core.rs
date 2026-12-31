// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unified `#![no_std]` stereo/mono input capture processor (`23,056` bytes SRAM) with
//! 2-bin Parseval mono Hi-Z guitar chord protection (`Law 66`) and dual-gain float32 stitcher (`Law 67`).

use crate::hum_and_whine::*;
use crate::math_and_types::*;
use crate::*;
use core::f32::consts::PI;

// ============================================================================
// 6. Primary `#![no_std]` Stereo/Mono Universal Capture State (`< 24 KiB`)
// ============================================================================

#[repr(C)]
#[derive(Clone)]
pub struct VxUniversalCaptureState {
    pub(crate) config: VxUniversalCaptureConfig,
    pub(crate) declip_l: VxCapHermiteChannel,
    pub(crate) declip_r: VxCapHermiteChannel,
    pub(crate) hum_canceler: VxPhaseLockedHumCanceler,
    pub(crate) root_hann: [f32; VX_CAP_FFT_LEN],
    pub(crate) tw_cos: [f32; VX_CAP_FFT_HOP],
    pub(crate) tw_sin: [f32; VX_CAP_FFT_HOP],
    pub(crate) in_ring_l: [f32; VX_CAP_FFT_LEN],
    pub(crate) in_ring_r: [f32; VX_CAP_FFT_LEN],
    pub(crate) ola_l: [f32; VX_CAP_FFT_LEN],
    pub(crate) ola_r: [f32; VX_CAP_FFT_LEN],
    pub(crate) work_re: [f32; VX_CAP_FFT_LEN],
    pub(crate) work_im: [f32; VX_CAP_FFT_LEN],
    pub(crate) noise_floor_mid: [f32; VX_CAP_BINS],
    pub(crate) gain_mask: [f32; VX_CAP_BINS],
    pub(crate) smooth_mask: [f32; VX_CAP_BINS],
    pub(crate) chord_hist: [[f32; VX_CAP_CHORD_BINS]; VX_CAP_HIST_HOPS],
    pub(crate) env_hist: [f32; VX_CAP_HIST_HOPS],
    pub(crate) side_ratio_hist: [f32; VX_CAP_HIST_HOPS],
    pub(crate) hist_cursor: usize,
    pub(crate) hist_filled: usize,
    pub(crate) cola_pos: usize,
    pub(crate) hop_frame_counter: usize,
    pub(crate) ema_tot_energy: f32,
    pub(crate) live_speech_blend: f32,
    pub(crate) noise_primed: bool,
    pub(crate) cur_l_min: f32,
    pub(crate) cur_l_max: f32,
    pub(crate) cur_r_min: f32,
    pub(crate) cur_r_max: f32,
    pub(crate) hop_peak_cur: f32,
    pub(crate) hop_peak_prev1: f32,
    pub(crate) hop_peak_prev2: f32,
    pub(crate) ceiling_gain_smooth: f32,
    pub(crate) hop_declip_fired: bool,
    pub(crate) hop_sequence: u32,
    pub(crate) latest_telemetry: VxCaptureHopTelemetry,
    pub(crate) running_vxd1_crc_state: u32,
}

impl VxUniversalCaptureState {
    pub const fn state_size_bytes() -> usize {
        size_of::<Self>()
    }

    pub fn new(config: VxUniversalCaptureConfig) -> Self {
        let mut st = Self {
            config,
            declip_l: VxCapHermiteChannel::new(),
            declip_r: VxCapHermiteChannel::new(),
            hum_canceler: VxPhaseLockedHumCanceler::new(),
            root_hann: [0.0; VX_CAP_FFT_LEN],
            tw_cos: [0.0; VX_CAP_FFT_HOP],
            tw_sin: [0.0; VX_CAP_FFT_HOP],
            in_ring_l: [0.0; VX_CAP_FFT_LEN],
            in_ring_r: [0.0; VX_CAP_FFT_LEN],
            ola_l: [0.0; VX_CAP_FFT_LEN],
            ola_r: [0.0; VX_CAP_FFT_LEN],
            work_re: [0.0; VX_CAP_FFT_LEN],
            work_im: [0.0; VX_CAP_FFT_LEN],
            noise_floor_mid: [1.0e-7; VX_CAP_BINS],
            gain_mask: [1.0; VX_CAP_BINS],
            smooth_mask: [1.0; VX_CAP_BINS],
            chord_hist: [[0.0; VX_CAP_CHORD_BINS]; VX_CAP_HIST_HOPS],
            env_hist: [0.0; VX_CAP_HIST_HOPS],
            side_ratio_hist: [0.0; VX_CAP_HIST_HOPS],
            hist_cursor: 0,
            hist_filled: 0,
            cola_pos: 0,
            hop_frame_counter: 0,
            ema_tot_energy: 1.0e-6,
            live_speech_blend: 0.0,
            noise_primed: false,
            cur_l_min: 1.0,
            cur_l_max: -1.0,
            cur_r_min: 1.0,
            cur_r_max: -1.0,
            hop_peak_cur: 0.0,
            hop_peak_prev1: 0.0,
            hop_peak_prev2: 0.0,
            ceiling_gain_smooth: 1.0,
            hop_declip_fired: false,
            hop_sequence: 0,
            latest_telemetry: VxCaptureHopTelemetry::zeroed(),
            running_vxd1_crc_state: 0xFFFF_FFFF,
        };
        st.init_tables();
        st
    }

    pub(crate) fn init_tables(&mut self) {
        let n_f = VX_CAP_FFT_LEN as f32;
        for (n, slot) in self.root_hann.iter_mut().enumerate() {
            *slot = vx_cap_sin_f32(PI * ((n as f32) + 0.5) / n_f);
        }
        for k in 0..VX_CAP_FFT_HOP {
            let angle = 2.0 * PI * (k as f32) / n_f;
            self.tw_cos[k] = vx_cap_cos_f32(angle);
            self.tw_sin[k] = vx_cap_sin_f32(angle);
        }
    }

    pub fn reset(&mut self) {
        self.declip_l.reset();
        self.declip_r.reset();
        self.hum_canceler.reset();
        self.in_ring_l = [0.0; VX_CAP_FFT_LEN];
        self.in_ring_r = [0.0; VX_CAP_FFT_LEN];
        self.ola_l = [0.0; VX_CAP_FFT_LEN];
        self.ola_r = [0.0; VX_CAP_FFT_LEN];
        self.noise_floor_mid = [1.0e-7; VX_CAP_BINS];
        self.gain_mask = [1.0; VX_CAP_BINS];
        self.smooth_mask = [1.0; VX_CAP_BINS];
        self.chord_hist = [[0.0; VX_CAP_CHORD_BINS]; VX_CAP_HIST_HOPS];
        self.env_hist = [0.0; VX_CAP_HIST_HOPS];
        self.side_ratio_hist = [0.0; VX_CAP_HIST_HOPS];
        self.hist_cursor = 0;
        self.hist_filled = 0;
        self.cola_pos = 0;
        self.hop_frame_counter = 0;
        self.ema_tot_energy = 1.0e-6;
        self.live_speech_blend = 0.0;
        self.noise_primed = false;
        self.cur_l_min = 1.0;
        self.cur_l_max = -1.0;
        self.cur_r_min = 1.0;
        self.cur_r_max = -1.0;
        self.hop_peak_cur = 0.0;
        self.hop_peak_prev1 = 0.0;
        self.hop_peak_prev2 = 0.0;
        self.ceiling_gain_smooth = 1.0;
        self.hop_declip_fired = false;
        self.hop_sequence = 0;
        self.latest_telemetry = VxCaptureHopTelemetry::zeroed();
        self.running_vxd1_crc_state = 0xFFFF_FFFF;
    }

    pub fn update_config(&mut self, cfg: VxUniversalCaptureConfig) {
        self.config = cfg;
    }

    pub const fn latest_hop_telemetry(&self) -> VxCaptureHopTelemetry {
        self.latest_telemetry
    }

    pub const fn live_speech_cleanup_blend(&self) -> f32 {
        self.live_speech_blend
    }

    pub const fn detected_mains_hum_hz(&self) -> u8 {
        self.hum_canceler.detected_mains_hz
    }

    pub const fn total_repaired_clipped_plateaus(&self) -> u32 {
        self.declip_l
            .repaired_plateaus
            .saturating_add(self.declip_r.repaired_plateaus)
    }

    /// Seeds frame-0 pre-locked stationary mains-hum (`1..15` harmonics) and `1..4 kHz` USB-whine
    /// quadrature phasors discovered via offline clip tomography (`Law 71b`).
    #[allow(clippy::too_many_arguments)]
    pub fn seed_prelocked_mains_hum(
        &mut self,
        mains_hz: u8,
        exact_grid_hz: f32,
        a_l: &[f32; VX_CAP_HUM_HARMONICS],
        b_l: &[f32; VX_CAP_HUM_HARMONICS],
        a_r: &[f32; VX_CAP_HUM_HARMONICS],
        b_r: &[f32; VX_CAP_HUM_HARMONICS],
        usb_a_l: &[f32; VX_CAP_USB_HARMONICS],
        usb_b_l: &[f32; VX_CAP_USB_HARMONICS],
        usb_a_r: &[f32; VX_CAP_USB_HARMONICS],
        usb_b_r: &[f32; VX_CAP_USB_HARMONICS],
    ) {
        self.hum_canceler.seed_prelocked_frame0(
            self.config.sample_rate_hz,
            mains_hz,
            exact_grid_hz,
            a_l,
            b_l,
            a_r,
            b_r,
            usb_a_l,
            usb_b_l,
            usb_a_r,
            usb_b_r,
        );
    }

    pub const fn current_vxd1_hop_crc32(&self) -> u32 {
        !self.running_vxd1_crc_state
    }

    /// Processes a single stereo or mono-mirrored input frame (`640`-frame = `13.33 ms` latency @ `48 kHz`).
    #[inline]
    pub fn tick_stereo(&mut self, left_io: &mut f32, right_io: &mut f32) {
        let mono_mode = self.config.mono_capsule_mode != 0;
        let raw_l = if left_io.is_finite() {
            left_io.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let raw_r = if mono_mode {
            raw_l
        } else if right_io.is_finite() {
            right_io.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };

        let apply_declip = self.config.enable_hermite_declip != 0;
        let (mut dl, fired_l) = self.declip_l.tick(raw_l, apply_declip);
        let (mut dr, fired_r) = if mono_mode {
            (dl, false)
        } else {
            self.declip_r.tick(raw_r, apply_declip)
        };
        if fired_l || fired_r {
            self.hop_declip_fired = true;
        }

        // Zero-latency Phase-Locked Quadrature XLR/Hi-Z Mains-Hum (`50/60 Hz`) & `1 kHz` USB-Whine Subtraction
        // piggybacking on the `128`-sample Hermite lookahead preview (`future_raw_peak` is `2.67 ms` ahead!).
        if self.config.enable_hum_canceler != 0 {
            self.hum_canceler.tick_stereo(
                self.config.sample_rate_hz,
                self.config.mains_hz_mode,
                mono_mode,
                raw_l,
                raw_r,
                &mut dl,
                &mut dr,
            );
        }

        // Accumulate live 256-frame Q15 waveform overview peaks and lookahead crest demand.
        if self.hop_frame_counter == 0 {
            self.cur_l_min = dl;
            self.cur_l_max = dl;
            self.cur_r_min = dr;
            self.cur_r_max = dr;
        } else {
            if dl < self.cur_l_min {
                self.cur_l_min = dl;
            }
            if dl > self.cur_l_max {
                self.cur_l_max = dl;
            }
            if dr < self.cur_r_min {
                self.cur_r_min = dr;
            }
            if dr > self.cur_r_max {
                self.cur_r_max = dr;
            }
        }
        let abs_max = dl.abs().max(dr.abs());
        if abs_max > self.hop_peak_cur {
            self.hop_peak_cur = abs_max;
        }

        let pos = self.cola_pos;
        let mut out_l = self.ola_l[pos];
        let mut out_r = self.ola_r[pos];
        self.ola_l[pos] = 0.0;
        self.ola_r[pos] = 0.0;

        self.in_ring_l[pos] = dl;
        self.in_ring_r[pos] = dr;

        self.cola_pos = (pos + 1) % VX_CAP_FFT_LEN;
        self.hop_frame_counter += 1;

        if self.hop_frame_counter == VX_CAP_FFT_HOP {
            self.process_cola_hop();
            self.hop_frame_counter = 0;
        }

        if self.config.headroom_mode == (VxCaptureOutputHeadroomMode::FixedPoint24BitSafe as u32) {
            let safe_ceil = if self.config.output_safe_ceiling.is_finite() {
                self.config.output_safe_ceiling.clamp(0.85, 1.00)
            } else {
                0.975
            };
            let demand = self
                .hop_peak_cur
                .max(self.hop_peak_prev1)
                .max(self.hop_peak_prev2)
                .max(out_l.abs())
                .max(out_r.abs());
            let target_g = if demand.is_finite() && demand > safe_ceil {
                (safe_ceil / demand).clamp(0.55, 1.0)
            } else {
                1.0
            };
            if target_g < self.ceiling_gain_smooth {
                self.ceiling_gain_smooth += 0.05 * (target_g - self.ceiling_gain_smooth);
            } else if self.ceiling_gain_smooth < 0.999_99 {
                self.ceiling_gain_smooth += 0.002 * (1.0 - self.ceiling_gain_smooth);
            } else {
                self.ceiling_gain_smooth = 1.0;
            }
            let scaled_l = out_l * self.ceiling_gain_smooth;
            let scaled_r = out_r * self.ceiling_gain_smooth;
            out_l = if scaled_l.is_finite() {
                scaled_l.clamp(-safe_ceil, safe_ceil)
            } else {
                0.0
            };
            out_r = if scaled_r.is_finite() {
                scaled_r.clamp(-safe_ceil, safe_ceil)
            } else {
                0.0
            };
        }

        if !out_l.is_finite() || out_l.abs() < 1.0e-15 {
            out_l = 0.0;
        }
        if !out_r.is_finite() || out_r.abs() < 1.0e-15 {
            out_r = 0.0;
        }
        *left_io = out_l;
        *right_io = if mono_mode { out_l } else { out_r };
    }

    pub fn tick_mono(&mut self, sample_io: &mut f32) {
        let prev_mode = self.config.mono_capsule_mode;
        self.config.mono_capsule_mode = 1;
        let mut mirror = *sample_io;
        self.tick_stereo(sample_io, &mut mirror);
        self.config.mono_capsule_mode = prev_mode;
    }

    pub fn process_interleaved_stereo(&mut self, interleaved_lr: &mut [f32]) {
        let frames = interleaved_lr.len() / 2;
        for f in 0..frames {
            let mut l = interleaved_lr[f * 2];
            let mut r = interleaved_lr[f * 2 + 1];
            self.tick_stereo(&mut l, &mut r);
            interleaved_lr[f * 2] = l;
            interleaved_lr[f * 2 + 1] = r;
        }
    }

    pub fn process_planar_stereo(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len().min(right.len());
        for f in 0..frames {
            self.tick_stereo(&mut left[f], &mut right[f]);
        }
    }

    pub fn process_mono_buffer(&mut self, mono: &mut [f32]) {
        let prev_mode = self.config.mono_capsule_mode;
        self.config.mono_capsule_mode = 1;
        for s in mono.iter_mut() {
            let mut mirror = *s;
            self.tick_stereo(s, &mut mirror);
        }
        self.config.mono_capsule_mode = prev_mode;
    }

    pub(crate) fn process_cola_hop(&mut self) {
        let start = self.cola_pos;

        let mut mid_e = 0.0_f32;
        let mut side_e = 0.0_f32;
        let mut hf_diff_e = 0.0_f32;
        let mut prev_m = 0.0_f32;
        for k in 0..VX_CAP_FFT_LEN {
            let idx = (start + k) % VX_CAP_FFT_LEN;
            let w = self.root_hann[k];
            let l = self.in_ring_l[idx] * w;
            let r = self.in_ring_r[idx] * w;
            let m = 0.5 * (l + r);
            let s = 0.5 * (l - r);
            mid_e += m * m;
            side_e += s * s;
            if k > 0 {
                let dm = m - prev_m;
                hf_diff_e += dm * dm;
            }
            prev_m = m;
        }
        let tot_e = mid_e + side_e + 1.0e-12;
        let onset_flux = ((tot_e - 1.35 * self.ema_tot_energy).max(0.0) / tot_e).clamp(0.0, 1.0);
        self.ema_tot_energy = 0.80 * self.ema_tot_energy + 0.20 * tot_e;
        if !self.ema_tot_energy.is_finite() || self.ema_tot_energy < 1.0e-15 {
            self.ema_tot_energy = 1.0e-12;
        }
        let side_ratio = (side_e / tot_e).clamp(0.0, 1.0);

        for k in 0..VX_CAP_FFT_LEN {
            let idx = (start + k) % VX_CAP_FFT_LEN;
            let m = 0.5 * (self.in_ring_l[idx] + self.in_ring_r[idx]);
            self.work_re[k] = m * self.root_hann[k];
            self.work_im[k] = 0.0;
        }
        fft_512_in_place(
            &mut self.work_re,
            &mut self.work_im,
            &self.tw_cos,
            &self.tw_sin,
            false,
        );

        let sr = self.config.sample_rate_hz.clamp(8_000, 384_000) as f32;
        let bin_hz = sr / (VX_CAP_FFT_LEN as f32);

        let mut speech_band_pwr = 0.0_f32;
        let mut full_band_pwr = 1.0e-12_f32;
        let mut peak1 = 0.0_f32;
        let mut peak2 = 0.0_f32;
        let mut peak1_bin = 0_usize;

        for b in 1..VX_CAP_BINS {
            let p = self.work_re[b] * self.work_re[b] + self.work_im[b] * self.work_im[b];
            full_band_pwr += p;
            let hz = (b as f32) * bin_hz;
            if (110.0..=3_800.0).contains(&hz) {
                speech_band_pwr += p;
            }
            if b <= VX_CAP_CHORD_BINS {
                self.chord_hist[self.hist_cursor][b - 1] = p;
            }
            if p > peak1 {
                if b > peak1_bin + 1 {
                    peak2 = peak1;
                }
                peak1 = p;
                peak1_bin = b;
            } else if b > peak1_bin + 1 && p > peak2 {
                peak2 = p;
            }
        }

        let mut peak12_lobe = 0.0_f32;
        for b in 1..VX_CAP_BINS {
            let p = self.work_re[b] * self.work_re[b] + self.work_im[b] * self.work_im[b];
            if b.abs_diff(peak1_bin) <= 1 {
                peak12_lobe += p;
            }
        }
        peak12_lobe += peak2 * 2.2;

        self.env_hist[self.hist_cursor] = vx_cap_sqrt_f32(tot_e);
        self.side_ratio_hist[self.hist_cursor] = side_ratio;
        self.hist_cursor = (self.hist_cursor + 1) % VX_CAP_HIST_HOPS;
        if self.hist_filled < VX_CAP_HIST_HOPS {
            self.hist_filled += 1;
        }

        let detected_class = self.classify_rolling_hop(full_band_pwr, peak12_lobe);

        let target_speech_blend = match detected_class {
            VxCaptureContentClass::SoloSpeech => 1.0_f32,
            VxCaptureContentClass::Silence => self.live_speech_blend * 0.988,
            VxCaptureContentClass::PolyphonicMusic | VxCaptureContentClass::SignalingTone => 0.0,
        };
        if target_speech_blend < self.live_speech_blend {
            self.live_speech_blend += 0.55 * (target_speech_blend - self.live_speech_blend);
        } else {
            self.live_speech_blend += 0.22 * (target_speech_blend - self.live_speech_blend);
        }
        if !self.live_speech_blend.is_finite() || self.live_speech_blend < 0.002 {
            self.live_speech_blend = 0.0;
        }

        let mean_bin_pwr = full_band_pwr / (VX_CAP_BINS as f32);
        let spectral_crest = peak1 / (mean_bin_pwr + 1.0e-12);
        let is_broadband_noise_hop = spectral_crest < 14.0;

        let allow_floor_adapt = !matches!(
            detected_class,
            VxCaptureContentClass::PolyphonicMusic | VxCaptureContentClass::SignalingTone
        );
        if !self.noise_primed && tot_e > 1.0e-10 && allow_floor_adapt {
            for b in 0..VX_CAP_BINS {
                let p = self.work_re[b] * self.work_re[b] + self.work_im[b] * self.work_im[b];
                let init_scale = if is_broadband_noise_hop { 1.0 } else { 0.08 };
                self.noise_floor_mid[b] = (p * init_scale).max(1.0e-9);
            }
            self.noise_primed = true;
        } else if allow_floor_adapt {
            for b in 0..VX_CAP_BINS {
                let p = self.work_re[b] * self.work_re[b] + self.work_im[b] * self.work_im[b];
                let cur_n = self.noise_floor_mid[b];
                if is_broadband_noise_hop || detected_class == VxCaptureContentClass::Silence {
                    self.noise_floor_mid[b] = (0.82 * cur_n + 0.18 * p).clamp(1.0e-10, 25.0);
                } else if p < cur_n {
                    self.noise_floor_mid[b] = 0.92 * cur_n + 0.08 * p.max(1.0e-10);
                }
            }
        }

        let clean_cfg = if self.config.auto_speech_cleanup_amount.is_finite() {
            self.config.auto_speech_cleanup_amount.clamp(0.0, 0.92)
        } else {
            0.0
        };
        let wind_cfg = if self.config.speech_wind_rumble_guard.is_finite() {
            self.config.speech_wind_rumble_guard.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let effective_cleanup = clean_cfg * self.live_speech_blend;
        let effective_wind = wind_cfg * self.live_speech_blend;

        if effective_cleanup <= 1.0e-4 && effective_wind <= 1.0e-4 {
            for k in 0..VX_CAP_FFT_LEN {
                let idx = (start + k) % VX_CAP_FFT_LEN;
                let w2 = self.root_hann[k] * self.root_hann[k];
                self.ola_l[idx] += self.in_ring_l[idx] * w2;
                self.ola_r[idx] += self.in_ring_r[idx] * w2;
            }
        } else {
            let min_gain = (1.0 - effective_cleanup).clamp(0.08, 1.0);
            for b in 0..VX_CAP_BINS {
                let p =
                    self.work_re[b] * self.work_re[b] + self.work_im[b] * self.work_im[b] + 1.0e-12;
                let n_est = self.noise_floor_mid[b] * (3.2 + 5.5 * effective_cleanup);
                let snr_post = (p / (n_est + 1.0e-12)).max(0.0);
                let wiener = if snr_post > 1.0 {
                    (snr_post - 1.0) / snr_post
                } else {
                    0.0
                };
                let mut g = min_gain + (1.0 - min_gain) * wiener;
                let hz = (b as f32) * bin_hz;
                if hz < 85.0 && effective_wind > 0.0 {
                    let ratio = (hz / 85.0).clamp(0.0, 1.0);
                    let hp = ratio * ratio;
                    g *= (1.0 - effective_wind) + effective_wind * hp;
                }
                self.gain_mask[b] = g.clamp(0.05, 1.0);
            }
            self.smooth_mask[0] = 0.75 * self.gain_mask[0] + 0.25 * self.gain_mask[1];
            for b in 1..(VX_CAP_BINS - 1) {
                self.smooth_mask[b] = 0.25 * self.gain_mask[b - 1]
                    + 0.50 * self.gain_mask[b]
                    + 0.25 * self.gain_mask[b + 1];
            }
            self.smooth_mask[VX_CAP_BINS - 1] =
                0.25 * self.gain_mask[VX_CAP_BINS - 2] + 0.75 * self.gain_mask[VX_CAP_BINS - 1];

            self.apply_zero_phase_mask_to_channel(start, true);
            if self.config.mono_capsule_mode == 0 {
                self.apply_zero_phase_mask_to_channel(start, false);
            } else {
                for k in 0..VX_CAP_FFT_LEN {
                    let idx = (start + k) % VX_CAP_FFT_LEN;
                    self.ola_r[idx] = self.ola_l[idx];
                }
            }
        }

        let center_coherence = 1.0 - side_ratio;
        let speech_focus_ratio = (speech_band_pwr / full_band_pwr).clamp(0.0, 1.0);
        let hf_ratio = (hf_diff_e / tot_e).clamp(0.0, 1.5);
        let trans_prior = (0.72 * onset_flux + 0.16 * hf_ratio).clamp(0.0, 0.88);
        let vocal_base = match detected_class {
            VxCaptureContentClass::SoloSpeech => 0.82 * center_coherence * speech_focus_ratio,
            VxCaptureContentClass::PolyphonicMusic => 0.42 * center_coherence * speech_focus_ratio,
            VxCaptureContentClass::SignalingTone | VxCaptureContentClass::Silence => 0.0,
        };
        let vocal_prior = (vocal_base * (1.0 - 0.55 * trans_prior)).clamp(0.0, 0.94);
        let (vocal_u16, trans_u16, resid_u16) =
            quantize_vxd1_unity_weights(vocal_prior, trans_prior);

        let l_min_q15 = (self.cur_l_min.clamp(-1.0, 1.0) * 32_767.0) as i16;
        let l_max_q15 = (self.cur_l_max.clamp(-1.0, 1.0) * 32_767.0) as i16;
        let r_min_q15 = (self.cur_r_min.clamp(-1.0, 1.0) * 32_767.0) as i16;
        let r_max_q15 = (self.cur_r_max.clamp(-1.0, 1.0) * 32_767.0) as i16;
        let hum_q15 = (self.hum_canceler.est_hum_rms.clamp(0.0, 1.0) * 65_535.0) as u16;

        let mut hop_wire = [0_u8; 6];
        hop_wire[0..2].copy_from_slice(&vocal_u16.to_le_bytes());
        hop_wire[2..4].copy_from_slice(&trans_u16.to_le_bytes());
        hop_wire[4..6].copy_from_slice(&resid_u16.to_le_bytes());
        self.running_vxd1_crc_state = vx_cap_crc32_update(self.running_vxd1_crc_state, &hop_wire);

        self.hop_sequence = self.hop_sequence.wrapping_add(1);
        self.latest_telemetry = VxCaptureHopTelemetry {
            hop_sequence: self.hop_sequence,
            vocal_weight_u16: vocal_u16,
            transient_weight_u16: trans_u16,
            residual_weight_u16: resid_u16,
            peak_left_min_q15: l_min_q15,
            peak_left_max_q15: l_max_q15,
            peak_right_min_q15: r_min_q15,
            peak_right_max_q15: r_max_q15,
            repaired_clipped_plateaus: self.total_repaired_clipped_plateaus(),
            content_class: detected_class as u8,
            allow_vocal_stroke_rescue: u8::from(detected_class.allow_vocal_stroke_rescue()),
            hop_ready_flag: 1,
            declip_active_on_hop: u8::from(self.hop_declip_fired),
            detected_mains_hz: self.hum_canceler.detected_mains_hz,
            hum_canceler_locked: u8::from(self.hum_canceler.locked),
            estimated_hum_rms_q15: hum_q15,
        };

        self.hop_peak_prev2 = self.hop_peak_prev1;
        self.hop_peak_prev1 = self.hop_peak_cur;
        self.hop_peak_cur = 0.0;
        self.hop_declip_fired = false;
    }

    pub(crate) fn apply_zero_phase_mask_to_channel(&mut self, start: usize, is_left: bool) {
        for k in 0..VX_CAP_FFT_LEN {
            let idx = (start + k) % VX_CAP_FFT_LEN;
            let s = if is_left {
                self.in_ring_l[idx]
            } else {
                self.in_ring_r[idx]
            };
            self.work_re[k] = s * self.root_hann[k];
            self.work_im[k] = 0.0;
        }
        fft_512_in_place(
            &mut self.work_re,
            &mut self.work_im,
            &self.tw_cos,
            &self.tw_sin,
            false,
        );

        self.work_re[0] *= self.smooth_mask[0];
        self.work_im[0] = 0.0;
        self.work_re[VX_CAP_FFT_HOP] *= self.smooth_mask[VX_CAP_FFT_HOP];
        self.work_im[VX_CAP_FFT_HOP] = 0.0;
        for b in 1..VX_CAP_FFT_HOP {
            let g = self.smooth_mask[b];
            let mirror = VX_CAP_FFT_LEN - b;
            self.work_re[b] *= g;
            self.work_im[b] *= g;
            self.work_re[mirror] = self.work_re[b];
            self.work_im[mirror] = -self.work_im[b];
        }

        fft_512_in_place(
            &mut self.work_re,
            &mut self.work_im,
            &self.tw_cos,
            &self.tw_sin,
            true,
        );

        for k in 0..VX_CAP_FFT_LEN {
            let idx = (start + k) % VX_CAP_FFT_LEN;
            let sample = self.work_re[k] * self.root_hann[k];
            if is_left {
                self.ola_l[idx] += sample;
            } else {
                self.ola_r[idx] += sample;
            }
        }
    }

    pub(crate) fn classify_rolling_hop(
        &self,
        full_band_pwr: f32,
        peak12_lobe: f32,
    ) -> VxCaptureContentClass {
        let valid_hops = self.hist_filled.max(1);
        let mut mean_env = 0.0_f32;
        let mut mean_side = 0.0_f32;
        for h in 0..valid_hops {
            mean_env += self.env_hist[h];
            mean_side += self.side_ratio_hist[h];
        }
        mean_env /= valid_hops as f32;
        mean_side /= valid_hops as f32;

        let cur_idx = (self.hist_cursor + VX_CAP_HIST_HOPS - 1) % VX_CAP_HIST_HOPS;
        let cur_env = self.env_hist[cur_idx];
        if cur_env < 0.14 && mean_env < 0.16 {
            return VxCaptureContentClass::Silence;
        }

        let mut env_var = 0.0_f32;
        for &env_val in self.env_hist.iter().take(valid_hops) {
            let d = env_val - mean_env;
            env_var += d * d;
        }
        let env_cv = vx_cap_sqrt_f32(env_var / (valid_hops as f32)) / (mean_env + 1.0e-6);

        let dual_tone_conc = peak12_lobe / (full_band_pwr + 1.0e-12);
        if dual_tone_conc > 0.88 && env_cv < 0.18 && mean_side < 0.08 {
            return VxCaptureContentClass::SignalingTone;
        }

        if mean_side > 0.14 {
            return VxCaptureContentClass::PolyphonicMusic;
        }

        if valid_hops >= 6 {
            // Evaluate 2-bin pair-sum persistence `P[b] + P[b+1]` so close chord notes (fifths/thirds
            // within one 93.75 Hz Root-Hann main lobe) conserve Parseval energy without beating dips.
            let mut sum_pair_min = 0.0_f32;
            let mut sum_pair_mean = 1.0e-12_f32;
            let mut active_bins = 0_u32;
            let mut peak_bin_mean = 0.0_f32;
            for b in 0..VX_CAP_CHORD_BINS {
                let mut b_mean = 0.0_f32;
                for row in self.chord_hist.iter().take(valid_hops) {
                    b_mean += row[b];
                }
                b_mean /= valid_hops as f32;
                if b_mean > peak_bin_mean {
                    peak_bin_mean = b_mean;
                }
            }
            for b in 0..(VX_CAP_CHORD_BINS - 1) {
                let mut p_min = f32::MAX;
                let mut p_mean = 0.0_f32;
                let mut single_mean = 0.0_f32;
                for row in self.chord_hist.iter().take(valid_hops) {
                    let pair_v = row[b] + row[b + 1];
                    if pair_v < p_min {
                        p_min = pair_v;
                    }
                    p_mean += pair_v;
                    single_mean += row[b];
                }
                p_mean /= valid_hops as f32;
                single_mean /= valid_hops as f32;
                sum_pair_min += p_min;
                sum_pair_mean += p_mean;
                if single_mean > 0.035 * peak_bin_mean {
                    active_bins += 1;
                }
            }
            let pair_sustain = sum_pair_min / sum_pair_mean;
            if ((pair_sustain > 0.24 && (7..=38).contains(&active_bins))
                || (pair_sustain > 0.48 && (5..=38).contains(&active_bins)))
                && env_cv < 0.24
            {
                return VxCaptureContentClass::PolyphonicMusic;
            }
        }

        VxCaptureContentClass::SoloSpeech
    }
}
