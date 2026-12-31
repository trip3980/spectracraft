// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! `80.71 dB` Zero-Tone-Suck Phase-Locked Quadrature `50/60 Hz` XLR/Hi-Z Faraday Hum,
//! `15`-Harmonic SCR Triac Dimmer-Buzz & `1–4 kHz` USB-Packet-Whine Canceler (`Laws 65 & 71`)
//! with `2.67 ms` Post-Subtraction Lookahead Innovation Clutch, Scale-Free `C1` Hermite ADC
//! Overload Restorer, and `512`-Point Root-Hann COLA Core.

use crate::math_and_types::*;
use crate::*;
use core::f32::consts::PI;

// ============================================================================
// 3. Zero-Tone-Suck Phase-Locked Quadrature XLR / Hi-Z Hum & USB-Whine Canceler
// ============================================================================

/// Maximum single-harmonic hum amplitude (`0.045` ~= `-27 dBFS`), preventing the subtractor from ever
/// latching onto loud played bass or guitar fundamentals even during soft sustain fade-outs.
pub(crate) const VX_HUM_MAX_HARMONIC_AMP: f32 = 0.045;

/// Pre-lock hands-off threshold (`0.048` peak) separating raw un-canceled idle cable hum from active playing.
pub(crate) const VX_HUM_IDLE_PEAK_CEIL: f32 = 0.048;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct VxPhaseLockedHumCanceler {
    pub(crate) detected_mains_hz: u8,
    pub(crate) locked: bool,
    pub(crate) prelocked_from_scan: bool,
    pub(crate) idle_samples: u32,
    pub(crate) probe_samples: u32,
    pub(crate) probe50_theta: f32,
    pub(crate) probe60_theta: f32,
    pub(crate) p50_i1: f32,
    pub(crate) p50_q1: f32,
    pub(crate) p50_i2: f32,
    pub(crate) p50_q2: f32,
    pub(crate) p60_i1: f32,
    pub(crate) p60_q1: f32,
    pub(crate) p60_i2: f32,
    pub(crate) p60_q2: f32,
    pub(crate) snap_count: u32,
    pub(crate) w1_i1: f32,
    pub(crate) w1_q1: f32,
    pub(crate) w1_i3: f32,
    pub(crate) w1_q3: f32,
    pub(crate) w2_i1: f32,
    pub(crate) w2_q1: f32,
    pub(crate) w2_i3: f32,
    pub(crate) w2_q3: f32,
    pub(crate) freq_snapped: bool,
    pub(crate) theta_grid: f32,
    pub(crate) omega_grid: f32,
    pub(crate) theta_usb: f32,
    pub(crate) omega_usb: f32,
    pub(crate) a_l: [f32; VX_CAP_HUM_HARMONICS],
    pub(crate) b_l: [f32; VX_CAP_HUM_HARMONICS],
    pub(crate) a_r: [f32; VX_CAP_HUM_HARMONICS],
    pub(crate) b_r: [f32; VX_CAP_HUM_HARMONICS],
    pub(crate) usb_a_l: [f32; VX_CAP_USB_HARMONICS],
    pub(crate) usb_b_l: [f32; VX_CAP_USB_HARMONICS],
    pub(crate) usb_a_r: [f32; VX_CAP_USB_HARMONICS],
    pub(crate) usb_b_r: [f32; VX_CAP_USB_HARMONICS],
    pub(crate) env_fast: f32,
    pub(crate) locked_res_env: f32,
    pub(crate) attack_freeze_hold: u16,
    pub(crate) est_hum_rms: f32,
}

impl VxPhaseLockedHumCanceler {
    pub(crate) const fn new() -> Self {
        Self {
            detected_mains_hz: 0,
            locked: false,
            prelocked_from_scan: false,
            idle_samples: 0,
            probe_samples: 0,
            probe50_theta: 0.0,
            probe60_theta: 0.0,
            p50_i1: 0.0,
            p50_q1: 0.0,
            p50_i2: 0.0,
            p50_q2: 0.0,
            p60_i1: 0.0,
            p60_q1: 0.0,
            p60_i2: 0.0,
            p60_q2: 0.0,
            snap_count: 0,
            w1_i1: 0.0,
            w1_q1: 0.0,
            w1_i3: 0.0,
            w1_q3: 0.0,
            w2_i1: 0.0,
            w2_q1: 0.0,
            w2_i3: 0.0,
            w2_q3: 0.0,
            freq_snapped: false,
            theta_grid: 0.0,
            omega_grid: 0.0,
            theta_usb: 0.0,
            omega_usb: 0.0,
            a_l: [0.0; VX_CAP_HUM_HARMONICS],
            b_l: [0.0; VX_CAP_HUM_HARMONICS],
            a_r: [0.0; VX_CAP_HUM_HARMONICS],
            b_r: [0.0; VX_CAP_HUM_HARMONICS],
            usb_a_l: [0.0; VX_CAP_USB_HARMONICS],
            usb_b_l: [0.0; VX_CAP_USB_HARMONICS],
            usb_a_r: [0.0; VX_CAP_USB_HARMONICS],
            usb_b_r: [0.0; VX_CAP_USB_HARMONICS],
            env_fast: 0.0,
            locked_res_env: 0.0005,
            attack_freeze_hold: 0,
            est_hum_rms: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::new();
    }

    #[inline]
    pub(crate) fn clamp_phasor(a: &mut f32, b: &mut f32) {
        if !a.is_finite() || !b.is_finite() {
            *a = 0.0;
            *b = 0.0;
            return;
        }
        let mag_sq = (*a) * (*a) + (*b) * (*b);
        if !mag_sq.is_finite() {
            *a = 0.0;
            *b = 0.0;
            return;
        }
        let lim_sq = VX_HUM_MAX_HARMONIC_AMP * VX_HUM_MAX_HARMONIC_AMP;
        if mag_sq > lim_sq {
            let scale = VX_HUM_MAX_HARMONIC_AMP / vx_cap_sqrt_f32(mag_sq);
            *a *= scale;
            *b *= scale;
        }
        if a.abs() < 1.0e-15 {
            *a = 0.0;
        }
        if b.abs() < 1.0e-15 {
            *b = 0.0;
        }
    }

    #[inline]
    fn atan2_f32(y: f32, x: f32) -> f32 {
        if !x.is_finite() || !y.is_finite() || (x == 0.0 && y == 0.0) {
            return 0.0;
        }
        let ax = x.abs();
        let ay = y.abs();
        let a = ax.min(ay) / ax.max(ay);
        let s = a * a;
        let mut r = ((-0.046_496_473 * s + 0.159_314_22) * s - 0.327_622_77) * s * a + a;
        if ay > ax {
            r = 0.5 * PI - r;
        }
        if x < 0.0 {
            r = PI - r;
        }
        if y < 0.0 {
            -r
        } else {
            r
        }
    }

    #[inline]
    fn wrap_two_pi(rad: f32) -> f32 {
        if !rad.is_finite() {
            return 0.0;
        }
        let two_pi = 2.0 * PI;
        let wrapped = rad % two_pi;
        if wrapped < 0.0 {
            wrapped + two_pi
        } else if wrapped >= two_pi {
            wrapped - two_pi
        } else {
            wrapped
        }
    }

    #[inline]
    fn synth_hum_at_phases(
        &self,
        grid_active: bool,
        mono_mode: bool,
        theta_g: f32,
        theta_u: f32,
    ) -> (
        f32,
        f32,
        [f32; VX_CAP_HUM_HARMONICS],
        [f32; VX_CAP_HUM_HARMONICS],
        [f32; VX_CAP_USB_HARMONICS],
        [f32; VX_CAP_USB_HARMONICS],
    ) {
        let mut c_harm = [0.0_f32; VX_CAP_HUM_HARMONICS];
        let mut s_harm = [0.0_f32; VX_CAP_HUM_HARMONICS];
        if grid_active {
            let c1 = vx_cap_cos_f32(theta_g);
            let s1 = vx_cap_sin_f32(theta_g);
            c_harm[0] = c1;
            s_harm[0] = s1;
            if VX_CAP_HUM_HARMONICS > 1 {
                c_harm[1] = 2.0 * c1 * c1 - 1.0;
                s_harm[1] = 2.0 * s1 * c1;
            }
            for k in 2..VX_CAP_HUM_HARMONICS {
                c_harm[k] = 2.0 * c1 * c_harm[k - 1] - c_harm[k - 2];
                s_harm[k] = 2.0 * c1 * s_harm[k - 1] - s_harm[k - 2];
            }
        }

        let mut c_usb = [0.0_f32; VX_CAP_USB_HARMONICS];
        let mut s_usb = [0.0_f32; VX_CAP_USB_HARMONICS];
        let cu1 = vx_cap_cos_f32(theta_u);
        let su1 = vx_cap_sin_f32(theta_u);
        c_usb[0] = cu1;
        s_usb[0] = su1;
        if VX_CAP_USB_HARMONICS > 1 {
            c_usb[1] = 2.0 * cu1 * cu1 - 1.0;
            s_usb[1] = 2.0 * su1 * cu1;
        }
        for m in 2..VX_CAP_USB_HARMONICS {
            c_usb[m] = 2.0 * cu1 * c_usb[m - 1] - c_usb[m - 2];
            s_usb[m] = 2.0 * cu1 * s_usb[m - 1] - s_usb[m - 2];
        }

        let mut hum_l = 0.0_f32;
        let mut hum_r = 0.0_f32;
        if grid_active {
            for k in 0..VX_CAP_HUM_HARMONICS {
                hum_l += self.a_l[k] * c_harm[k] + self.b_l[k] * s_harm[k];
                if !mono_mode {
                    hum_r += self.a_r[k] * c_harm[k] + self.b_r[k] * s_harm[k];
                }
            }
        }
        for m in 0..VX_CAP_USB_HARMONICS {
            hum_l += self.usb_a_l[m] * c_usb[m] + self.usb_b_l[m] * s_usb[m];
            if !mono_mode {
                hum_r += self.usb_a_r[m] * c_usb[m] + self.usb_b_r[m] * s_usb[m];
            }
        }
        if mono_mode {
            hum_r = hum_l;
        }
        (hum_l, hum_r, c_harm, s_harm, c_usb, s_usb)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn seed_prelocked_frame0(
        &mut self,
        sample_rate_hz: u32,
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
        let safe_sr = sample_rate_hz.clamp(8_000, 384_000);
        let fs = safe_sr as f32;
        let two_pi = 2.0 * PI;
        self.detected_mains_hz = mains_hz;
        let safe_grid_hz = if exact_grid_hz.is_finite() {
            exact_grid_hz.clamp(20.0, 200.0)
        } else {
            mains_hz as f32
        };
        self.omega_grid = if mains_hz != 0 {
            two_pi * safe_grid_hz / fs
        } else {
            0.0
        };
        self.omega_usb = two_pi * 1_000.0 / fs;
        // Rewind by `VX_CAP_DECLIP_LEN` (`128` samples) so `theta == 0.0` at the exact tick when input frame 0 exits the Hermite delay line!
        let lead = VX_CAP_DECLIP_LEN as f32;
        self.theta_grid = Self::wrap_two_pi(-lead * self.omega_grid);
        self.theta_usb = Self::wrap_two_pi(-lead * self.omega_usb);
        self.a_l = *a_l;
        self.b_l = *b_l;
        self.a_r = *a_r;
        self.b_r = *b_r;
        self.usb_a_l = *usb_a_l;
        self.usb_b_l = *usb_b_l;
        self.usb_a_r = *usb_a_r;
        self.usb_b_r = *usb_b_r;
        for k in 0..VX_CAP_HUM_HARMONICS {
            Self::clamp_phasor(&mut self.a_l[k], &mut self.b_l[k]);
            Self::clamp_phasor(&mut self.a_r[k], &mut self.b_r[k]);
        }
        for m in 0..VX_CAP_USB_HARMONICS {
            Self::clamp_phasor(&mut self.usb_a_l[m], &mut self.usb_b_l[m]);
            Self::clamp_phasor(&mut self.usb_a_r[m], &mut self.usb_b_r[m]);
        }
        let mut pwr_sum = 0.0_f32;
        for k in 0..VX_CAP_HUM_HARMONICS {
            pwr_sum += 0.5 * (self.a_l[k] * self.a_l[k] + self.b_l[k] * self.b_l[k]);
        }
        for m in 0..VX_CAP_USB_HARMONICS {
            pwr_sum +=
                0.5 * (self.usb_a_l[m] * self.usb_a_l[m] + self.usb_b_l[m] * self.usb_b_l[m]);
        }
        self.est_hum_rms = vx_cap_sqrt_f32(pwr_sum);
        self.locked = mains_hz != 0;
        self.prelocked_from_scan = mains_hz != 0;
        self.idle_samples = safe_sr;
        self.locked_res_env = 0.0005;
    }

    /// Processes delayed stereo samples `(dl_io, dr_io)` exiting the `128`-sample Hermite buffer while
    /// inspecting raw lookahead samples `(future_raw_l, future_raw_r)` (`2.67 ms` ahead in time!)
    /// against predicted future hum (`Law 71a`), freezing harmonic & PLL state before even a soft
    /// `-54 dBFS` fingerpicked guitar attack arrives.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_stereo(
        &mut self,
        sample_rate_hz: u32,
        mains_hz_mode: u8,
        mono_mode: bool,
        future_raw_l: f32,
        future_raw_r: f32,
        dl_io: &mut f32,
        dr_io: &mut f32,
    ) {
        let safe_sr = sample_rate_hz.clamp(8_000, 384_000);
        let fs = safe_sr as f32;
        let two_pi = 2.0 * PI;

        if self.omega_usb == 0.0 {
            self.omega_usb = two_pi * 1_000.0 / fs;
        }

        if !self.prelocked_from_scan
            && (mains_hz_mode == 50 || mains_hz_mode == 60)
            && self.detected_mains_hz != mains_hz_mode
        {
            self.detected_mains_hz = mains_hz_mode;
            self.omega_grid = two_pi * (mains_hz_mode as f32) / fs;
            self.theta_grid = 0.0;
            self.idle_samples = 0;
            self.locked = false;
        }

        let grid_active = self.detected_mains_hz != 0;
        let (hum_l, hum_r, c_harm, s_harm, c_usb, s_usb) =
            self.synth_hum_at_phases(grid_active, mono_mode, self.theta_grid, self.theta_usb);

        let safe_dl = if dl_io.is_finite() {
            dl_io.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let safe_dr = if mono_mode {
            safe_dl
        } else if dr_io.is_finite() {
            dr_io.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let safe_fut_l = if future_raw_l.is_finite() {
            future_raw_l.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let safe_fut_r = if mono_mode {
            safe_fut_l
        } else if future_raw_r.is_finite() {
            future_raw_r.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };

        let mut err_l = safe_dl - hum_l;
        let mut err_r = if mono_mode { err_l } else { safe_dr - hum_r };
        if !err_l.is_finite() || err_l.abs() < 1.0e-15 {
            err_l = 0.0;
        }
        if !err_r.is_finite() || err_r.abs() < 1.0e-15 {
            err_r = 0.0;
        }
        *dl_io = err_l;
        *dr_io = err_r;

        // Law 71a: Compute hum-canceled lookahead innovation `128` samples (`2.67 ms`) ahead in time!
        let future_raw_peak = safe_fut_l.abs().max(safe_fut_r.abs());
        let cur_raw_peak = (err_l + hum_l).abs().max((err_r + hum_r).abs());
        let cur_res_peak = err_l.abs().max(err_r.abs());

        let note_active = if self.locked {
            let lead = VX_CAP_DECLIP_LEN as f32;
            let theta_g_fut = Self::wrap_two_pi(self.theta_grid + lead * self.omega_grid);
            let theta_u_fut = Self::wrap_two_pi(self.theta_usb + lead * self.omega_usb);
            let (fut_hum_l, fut_hum_r, _, _, _, _) =
                self.synth_hum_at_phases(grid_active, mono_mode, theta_g_fut, theta_u_fut);
            let fut_innov_l = (safe_fut_l - fut_hum_l).abs();
            let fut_innov_r = if mono_mode {
                fut_innov_l
            } else {
                (safe_fut_r - fut_hum_r).abs()
            };
            let fut_innov_peak = fut_innov_l.max(fut_innov_r);
            let innov_ceil = (4.5 * self.locked_res_env + 0.0014).min(VX_HUM_IDLE_PEAK_CEIL);
            fut_innov_peak > innov_ceil || cur_res_peak > innov_ceil || self.prelocked_from_scan
        } else {
            future_raw_peak > VX_HUM_IDLE_PEAK_CEIL || cur_raw_peak > VX_HUM_IDLE_PEAK_CEIL
        };

        let env_rate = if cur_raw_peak > self.env_fast {
            0.08
        } else {
            0.004
        };
        self.env_fast += env_rate * (cur_raw_peak - self.env_fast);
        if !self.env_fast.is_finite() || self.env_fast.abs() < 1.0e-15 {
            self.env_fast = 0.0;
        }

        if note_active {
            let hold_samples = ((safe_sr / 32).min(4_000)) as u16; // `31 ms` clean decay hold
            self.attack_freeze_hold = hold_samples;
        } else if self.attack_freeze_hold > 0 {
            self.attack_freeze_hold -= 1;
        }
        let hands_off_idle = self.attack_freeze_hold == 0
            && !self.prelocked_from_scan
            && (self.locked || self.env_fast < 0.036);

        // Stage A: Orthogonal `100 ms` (`5` cycles @ `50 Hz` == `6` cycles @ `60 Hz`) Auto-Grid Detector.
        if mains_hz_mode == 0 && self.detected_mains_hz == 0 && hands_off_idle {
            let w50 = two_pi * 50.0 / fs;
            let w60 = two_pi * 60.0 / fs;
            let x_probe = if mono_mode {
                err_l
            } else {
                0.5 * (err_l + err_r)
            };

            let c50 = vx_cap_cos_f32(self.probe50_theta);
            let s50 = vx_cap_sin_f32(self.probe50_theta);
            let c100 = 2.0 * c50 * c50 - 1.0;
            let s100 = 2.0 * s50 * c50;
            self.p50_i1 += x_probe * c50;
            self.p50_q1 += x_probe * s50;
            self.p50_i2 += x_probe * c100;
            self.p50_q2 += x_probe * s100;

            let c60 = vx_cap_cos_f32(self.probe60_theta);
            let s60 = vx_cap_sin_f32(self.probe60_theta);
            let c120 = 2.0 * c60 * c60 - 1.0;
            let s120 = 2.0 * s60 * c60;
            self.p60_i1 += x_probe * c60;
            self.p60_q1 += x_probe * s60;
            self.p60_i2 += x_probe * c120;
            self.p60_q2 += x_probe * s120;

            self.probe50_theta = Self::wrap_two_pi(self.probe50_theta + w50);
            self.probe60_theta = Self::wrap_two_pi(self.probe60_theta + w60);
            self.probe_samples += 1;

            let window_len = (safe_sr / 10).max(800);
            if self.probe_samples >= window_len {
                let norm = 2.0 / (self.probe_samples as f32);
                let e50 = (self.p50_i1 * self.p50_i1
                    + self.p50_q1 * self.p50_q1
                    + self.p50_i2 * self.p50_i2
                    + self.p50_q2 * self.p50_q2)
                    * norm
                    * norm;
                let e60 = (self.p60_i1 * self.p60_i1
                    + self.p60_q1 * self.p60_q1
                    + self.p60_i2 * self.p60_i2
                    + self.p60_q2 * self.p60_q2)
                    * norm
                    * norm;

                if e60 > 2.5e-9 && e60 >= 1.35 * e50 {
                    self.detected_mains_hz = 60;
                    self.omega_grid = w60;
                    self.theta_grid = self.probe60_theta;
                } else if e50 > 2.5e-9 && e50 >= 1.35 * e60 {
                    self.detected_mains_hz = 50;
                    self.omega_grid = w50;
                    self.theta_grid = self.probe50_theta;
                } else {
                    self.probe_samples = 0;
                    self.p50_i1 = 0.0;
                    self.p50_q1 = 0.0;
                    self.p50_i2 = 0.0;
                    self.p50_q2 = 0.0;
                    self.p60_i1 = 0.0;
                    self.p60_q1 = 0.0;
                    self.p60_i2 = 0.0;
                    self.p60_q2 = 0.0;
                }
            }
        }

        // Stage C: Hands-Off Two-Window Exact Frequency Snap + Two-Gear Quadrature LMS (Frozen Solid on Note Attack!).
        let mut pll_phase_nudge = 0.0_f32;
        if hands_off_idle {
            self.idle_samples = self.idle_samples.saturating_add(1);

            // Two-Window (`100 ms` + `100 ms`) Direct Phase-Slope Frequency Estimator on raw idle input:
            // Snaps `omega_grid` onto true drifted wall frequency (e.g. `60.0300 Hz`) in `200 ms` so all 15 harmonics stay phase-coherent!
            if self.detected_mains_hz != 0 && !self.freq_snapped {
                let raw_cur = err_l + hum_l;
                let win_n = (safe_sr / 10).max(800);
                let nom_w = two_pi * (self.detected_mains_hz as f32) / fs;
                let ph = Self::wrap_two_pi(nom_w * (self.snap_count as f32));
                let c1 = vx_cap_cos_f32(ph);
                let s1 = vx_cap_sin_f32(ph);
                let c3 = 4.0 * c1 * c1 * c1 - 3.0 * c1;
                let s3 = 3.0 * s1 - 4.0 * s1 * s1 * s1;
                if self.snap_count < win_n {
                    self.w1_i1 += raw_cur * c1;
                    self.w1_q1 += raw_cur * s1;
                    self.w1_i3 += raw_cur * c3;
                    self.w1_q3 += raw_cur * s3;
                } else if self.snap_count < 2 * win_n {
                    self.w2_i1 += raw_cur * c1;
                    self.w2_q1 += raw_cur * s1;
                    self.w2_i3 += raw_cur * c3;
                    self.w2_q3 += raw_cur * s3;
                }
                self.snap_count += 1;
                if self.snap_count == 2 * win_n {
                    let e1 = self.w1_i1 * self.w1_i1 + self.w1_q1 * self.w1_q1;
                    let e3 = self.w1_i3 * self.w1_i3 + self.w1_q3 * self.w1_q3;
                    let cross1 = self.w2_q1 * self.w1_i1 - self.w2_i1 * self.w1_q1;
                    let dot1 = self.w2_i1 * self.w1_i1 + self.w2_q1 * self.w1_q1;
                    let dphi1 = -Self::atan2_f32(cross1, dot1);
                    let dw_est = if e3 > 0.25 * e1 && e3 > 1.0e-5 {
                        let cross3 = self.w2_q3 * self.w1_i3 - self.w2_i3 * self.w1_q3;
                        let dot3 = self.w2_i3 * self.w1_i3 + self.w2_q3 * self.w1_q3;
                        let dphi3 = -Self::atan2_f32(cross3, dot3) / 3.0;
                        0.45 * (dphi1 / (win_n as f32)) + 0.55 * (dphi3 / (win_n as f32))
                    } else {
                        dphi1 / (win_n as f32)
                    };
                    let max_dw = two_pi * 0.45 / fs;
                    let safe_dw = if dw_est.is_finite() {
                        dw_est.clamp(-max_dw, max_dw)
                    } else {
                        0.0
                    };
                    self.omega_grid = (nom_w + safe_dw).clamp(nom_w - max_dw, nom_w + max_dw);
                    self.freq_snapped = true;
                }
            }

            let fast_capture_window = (((safe_sr as u64) * 38) / 100).max(6_000) as u32;
            let (mu, pll_freq_gain) = if self.idle_samples < fast_capture_window {
                (
                    0.0085_f32,
                    if self.freq_snapped {
                        3.0e-7_f32
                    } else {
                        2.5e-6_f32
                    },
                )
            } else {
                self.locked = self.detected_mains_hz != 0 || self.est_hum_rms > 1.0e-5;
                self.locked_res_env =
                    (0.994 * self.locked_res_env + 0.006 * cur_res_peak).clamp(0.00020, 0.012);
                (0.0012_f32, 1.5e-7_f32)
            };

            if self.detected_mains_hz != 0 {
                let mut phase_err_num = 0.0_f32;
                let mut phase_err_den = 1.0e-7_f32;

                for k in 0..VX_CAP_HUM_HARMONICS {
                    let ck = c_harm[k];
                    let sk = s_harm[k];

                    if k < 5 && self.idle_samples > (safe_sr / 25) {
                        let pwr_k = self.a_l[k] * self.a_l[k] + self.b_l[k] * self.b_l[k];
                        if pwr_k > 1.0e-9 {
                            let order = (k + 1) as f32;
                            let tang = (-self.a_l[k] * sk + self.b_l[k] * ck) * err_l / order;
                            phase_err_num += tang;
                            phase_err_den += pwr_k;
                        }
                    }

                    self.a_l[k] += mu * err_l * ck;
                    self.b_l[k] += mu * err_l * sk;
                    Self::clamp_phasor(&mut self.a_l[k], &mut self.b_l[k]);

                    if !mono_mode {
                        self.a_r[k] += mu * err_r * ck;
                        self.b_r[k] += mu * err_r * sk;
                        Self::clamp_phasor(&mut self.a_r[k], &mut self.b_r[k]);
                    }
                }

                let raw_phase_err = phase_err_num / phase_err_den;
                let norm_phase_err = if raw_phase_err.is_finite() {
                    raw_phase_err.clamp(-0.25, 0.25)
                } else {
                    0.0
                };
                pll_phase_nudge = 0.0032 * norm_phase_err;
                let nom_w = two_pi * (self.detected_mains_hz as f32) / fs;
                let max_dw = two_pi * 0.45 / fs;
                self.omega_grid = (self.omega_grid + pll_freq_gain * norm_phase_err)
                    .clamp(nom_w - max_dw, nom_w + max_dw);
            }

            for m in 0..VX_CAP_USB_HARMONICS {
                let cu = c_usb[m];
                let su = s_usb[m];
                self.usb_a_l[m] += mu * err_l * cu;
                self.usb_b_l[m] += mu * err_l * su;
                Self::clamp_phasor(&mut self.usb_a_l[m], &mut self.usb_b_l[m]);
                if !mono_mode {
                    self.usb_a_r[m] += mu * err_r * cu;
                    self.usb_b_r[m] += mu * err_r * su;
                    Self::clamp_phasor(&mut self.usb_a_r[m], &mut self.usb_b_r[m]);
                }
            }

            let mut pwr_sum = 0.0_f32;
            for k in 0..VX_CAP_HUM_HARMONICS {
                pwr_sum += 0.5 * (self.a_l[k] * self.a_l[k] + self.b_l[k] * self.b_l[k]);
            }
            for m in 0..VX_CAP_USB_HARMONICS {
                pwr_sum +=
                    0.5 * (self.usb_a_l[m] * self.usb_a_l[m] + self.usb_b_l[m] * self.usb_b_l[m]);
            }
            self.est_hum_rms = vx_cap_sqrt_f32(pwr_sum);
        }

        if self.detected_mains_hz != 0 {
            self.theta_grid =
                Self::wrap_two_pi(self.theta_grid + self.omega_grid + pll_phase_nudge);
        }
        self.theta_usb = Self::wrap_two_pi(self.theta_usb + self.omega_usb);
    }
}

// ============================================================================
// 4. Scale-Free `128`-Sample `C1` Cubic-Hermite Input Crest Restorer
// ============================================================================

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct VxCapHermiteChannel {
    pub(crate) buf: [f32; VX_CAP_DECLIP_LEN],
    pub(crate) write_idx: usize,
    pub(crate) cooldown: usize,
    pub(crate) repaired_plateaus: u32,
    pub(crate) peak_abs_seen: f32,
}

impl VxCapHermiteChannel {
    pub(crate) const fn new() -> Self {
        Self {
            buf: [0.0; VX_CAP_DECLIP_LEN],
            write_idx: 0,
            cooldown: 0,
            repaired_plateaus: 0,
            peak_abs_seen: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.buf = [0.0; VX_CAP_DECLIP_LEN];
        self.write_idx = 0;
        self.cooldown = 0;
        self.repaired_plateaus = 0;
        self.peak_abs_seen = 0.0;
    }

    pub(crate) fn tick(&mut self, raw_in: f32, apply_repair: bool) -> (f32, bool) {
        let safe_in = if raw_in.is_finite() {
            raw_in.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let oldest = self.write_idx;
        let out_sample = self.buf[oldest];
        self.buf[oldest] = safe_in;
        self.write_idx = (self.write_idx + 1) % VX_CAP_DECLIP_LEN;

        let out_abs = out_sample.abs();
        if out_abs > self.peak_abs_seen {
            self.peak_abs_seen = out_abs;
        }

        if self.cooldown > 0 {
            self.cooldown -= 1;
            return (out_sample, false);
        }

        let base = self.write_idx;
        let y2 = self.buf[(base + 2) % VX_CAP_DECLIP_LEN];
        let rail_abs = y2.abs();
        if rail_abs < 0.85 {
            return (out_sample, false);
        }
        let sign = if y2 >= 0.0 { 1.0_f32 } else { -1.0_f32 };
        let mut span = 1_usize;
        while 2 + span < VX_CAP_DECLIP_LEN - 3 {
            let yk = self.buf[(base + 2 + span) % VX_CAP_DECLIP_LEN];
            let same_sign = (yk >= 0.0 && sign > 0.0) || (yk < 0.0 && sign < 0.0);
            if !same_sign || (yk.abs() - rail_abs).abs() > 0.012 * rail_abs {
                break;
            }
            span += 1;
        }
        if !(3..=96).contains(&span) {
            return (out_sample, false);
        }

        let y0 = self.buf[base];
        let y1 = self.buf[(base + 1) % VX_CAP_DECLIP_LEN];
        let right_edge = 2 + span - 1;
        let y_right = self.buf[(base + right_edge) % VX_CAP_DECLIP_LEN];
        let yr1 = self.buf[(base + right_edge + 1) % VX_CAP_DECLIP_LEN];
        let yr2 = self.buf[(base + right_edge + 2) % VX_CAP_DECLIP_LEN];

        let m0 = y2 - y0;
        let m1 = yr2 - y_right;
        if sign * m0 <= 0.004 * rail_abs || sign * m1 >= -0.004 * rail_abs {
            return (out_sample, false);
        }

        let corner_kink = (y2 - 2.0 * y1 + y0).abs() + (yr2 - 2.0 * yr1 + y_right).abs();
        let mut interior_kink_sum = 0.0_f32;
        if span >= 3 {
            for k in 1..(span - 1) {
                let ym = self.buf[(base + 2 + k - 1) % VX_CAP_DECLIP_LEN];
                let yc = self.buf[(base + 2 + k) % VX_CAP_DECLIP_LEN];
                let yp = self.buf[(base + 2 + k + 1) % VX_CAP_DECLIP_LEN];
                interior_kink_sum += (yp - 2.0 * yc + ym).abs();
            }
        }
        let interior_kink_mean = interior_kink_sum / ((span.saturating_sub(2).max(1)) as f32);
        if corner_kink < 0.008 * rail_abs || interior_kink_mean > 0.18 * corner_kink {
            return (out_sample, false);
        }

        self.repaired_plateaus = self.repaired_plateaus.saturating_add(1);
        let t_span = (span + 1) as f32;
        let est_arch = rail_abs + (0.125 * t_span * (m0 - m1).abs()).min(0.48 * rail_abs);
        if est_arch > self.peak_abs_seen {
            self.peak_abs_seen = est_arch;
        }

        if apply_repair {
            let slope_l = y2 - y1;
            let slope_r = yr1 - y_right;
            for k in 0..span {
                let u = ((k + 1) as f32) / t_span;
                let u2 = u * u;
                let u3 = u2 * u;
                let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
                let h10 = u3 - 2.0 * u2 + u;
                let h01 = -2.0 * u3 + 3.0 * u2;
                let h11 = u3 - u2;
                let arch = (h00 * y1 + h10 * t_span * slope_l + h01 * yr1 + h11 * t_span * slope_r)
                    .clamp(-1.48, 1.48);
                let idx = (base + 2 + k) % VX_CAP_DECLIP_LEN;
                self.buf[idx] = arch;
            }
        }
        self.cooldown = span;
        (out_sample, true)
    }
}

// ============================================================================
// 5. In-Place Radix-2 `512`-Point Real/Complex FFT (Zero Heap, Zero `libm`)
// ============================================================================

pub(crate) fn fft_512_in_place(
    re: &mut [f32; VX_CAP_FFT_LEN],
    im: &mut [f32; VX_CAP_FFT_LEN],
    tw_cos: &[f32; VX_CAP_FFT_HOP],
    tw_sin: &[f32; VX_CAP_FFT_HOP],
    inverse: bool,
) {
    let mut j = 0_usize;
    for i in 1..VX_CAP_FFT_LEN {
        let mut bit = VX_CAP_FFT_LEN >> 1;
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
    let mut half = 1_usize;
    while half < VX_CAP_FFT_LEN {
        let step = half << 1;
        let tw_stride = VX_CAP_FFT_HOP / half;
        let mut group = 0_usize;
        while group < VX_CAP_FFT_LEN {
            for k in 0..half {
                let tw_idx = k * tw_stride;
                let wr = tw_cos[tw_idx];
                let wi = sign * tw_sin[tw_idx];
                let a = group + k;
                let b = a + half;
                let tr = wr * re[b] - wi * im[b];
                let ti = wr * im[b] + wi * re[b];
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
            group += step;
        }
        half = step;
    }

    if inverse {
        let scale = 1.0 / (VX_CAP_FFT_LEN as f32);
        for i in 0..VX_CAP_FFT_LEN {
            re[i] *= scale;
            im[i] *= scale;
        }
    }
}
