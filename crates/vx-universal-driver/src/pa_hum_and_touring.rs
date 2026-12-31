// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Concert Touring & Powered-Speaker PA Extensions (`Law 72`, `#![no_std]`, zero heap):
//!   1. `VxDrvPaHumServo`: Front-door `15`-harmonic stage-snake ground-loop & DMX/SCR lighting-dimmer
//!      buzz + `4`-harmonic (`1–4 kHz`) LED-wall/USB whine canceler with `128`-sample (`1.33 ms` @ `96 kHz`)
//!      hum-subtracted lookahead innovation freeze clutch (`0.00 dB` `60 Hz` concert kick-drum loss!),
//!      paired with an optional **Post-Amp Speaker-Terminal Voltage-Sense Active Servo** that cancels
//!      power-supply ripple born downstream inside analog Class-D/Class-H amplifier rails.
//!   2. Open-Standard Touring Concert Rack Framing (`IEEE 1722` AVnu `Milan-AVB` `AAF PCM-INT-32`
//!      big-endian network slots & `AES3-2009 / IEC 60958-4` `24-bit` digital XLR subframes) for
//!      zero-modification interoperability with Meyer `GALAXY`, L-Acoustics `LA12X`/`LA7.16`,
//!      d&b `D80`/`D40`, JBL/Crown `I-Tech HD`, QSC `Q-SYS`, and Powersoft `X8` racks.

use crate::math_and_types::*;
use core::f32::consts::PI;

pub const VX_DRV_PA_HUM_HARMONICS: usize = 15;
pub const VX_DRV_PA_USB_HARMONICS: usize = 4;
pub(crate) const VX_DRV_PA_MAX_HARM_AMP: f32 = 0.045;
pub(crate) const VX_DRV_PA_IDLE_PEAK_CEIL: f32 = 0.048;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct VxDrvPaHumServo {
    pub(crate) detected_mains_hz: u8,
    pub(crate) locked: bool,
    pub(crate) freq_snapped: bool,
    pub(crate) idle_samples: u32,
    pub(crate) probe_samples: u32,
    pub(crate) snap_count: u32,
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
    pub(crate) w1_i1: f32,
    pub(crate) w1_q1: f32,
    pub(crate) w1_i3: f32,
    pub(crate) w1_q3: f32,
    pub(crate) w2_i1: f32,
    pub(crate) w2_q1: f32,
    pub(crate) w2_i3: f32,
    pub(crate) w2_q3: f32,
    pub(crate) theta_grid: f32,
    pub(crate) omega_grid: f32,
    pub(crate) theta_usb: f32,
    pub(crate) omega_usb: f32,
    // Front-door stage-snake / XLR input hum & DMX dimmer phasors
    pub(crate) a_l: [f32; VX_DRV_PA_HUM_HARMONICS],
    pub(crate) b_l: [f32; VX_DRV_PA_HUM_HARMONICS],
    pub(crate) a_r: [f32; VX_DRV_PA_HUM_HARMONICS],
    pub(crate) b_r: [f32; VX_DRV_PA_HUM_HARMONICS],
    pub(crate) usb_a_l: [f32; VX_DRV_PA_USB_HARMONICS],
    pub(crate) usb_b_l: [f32; VX_DRV_PA_USB_HARMONICS],
    pub(crate) usb_a_r: [f32; VX_DRV_PA_USB_HARMONICS],
    pub(crate) usb_b_r: [f32; VX_DRV_PA_USB_HARMONICS],
    // Post-amp speaker-terminal voltage-sense active power-rail anti-hum servo phasors (harmonics 1..6)
    pub(crate) servo_active: bool,
    pub(crate) servo_a_l: [f32; 6],
    pub(crate) servo_b_l: [f32; 6],
    pub(crate) servo_a_r: [f32; 6],
    pub(crate) servo_b_r: [f32; 6],
    pub(crate) env_fast: f32,
    pub(crate) locked_res_env: f32,
    pub(crate) attack_freeze_hold: u16,
    pub(crate) hands_off_now: bool,
}

impl VxDrvPaHumServo {
    pub(crate) const fn new() -> Self {
        Self {
            detected_mains_hz: 0,
            locked: false,
            freq_snapped: false,
            idle_samples: 0,
            probe_samples: 0,
            snap_count: 0,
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
            w1_i1: 0.0,
            w1_q1: 0.0,
            w1_i3: 0.0,
            w1_q3: 0.0,
            w2_i1: 0.0,
            w2_q1: 0.0,
            w2_i3: 0.0,
            w2_q3: 0.0,
            theta_grid: 0.0,
            omega_grid: 0.0,
            theta_usb: 0.0,
            omega_usb: 0.0,
            a_l: [0.0; VX_DRV_PA_HUM_HARMONICS],
            b_l: [0.0; VX_DRV_PA_HUM_HARMONICS],
            a_r: [0.0; VX_DRV_PA_HUM_HARMONICS],
            b_r: [0.0; VX_DRV_PA_HUM_HARMONICS],
            usb_a_l: [0.0; VX_DRV_PA_USB_HARMONICS],
            usb_b_l: [0.0; VX_DRV_PA_USB_HARMONICS],
            usb_a_r: [0.0; VX_DRV_PA_USB_HARMONICS],
            usb_b_r: [0.0; VX_DRV_PA_USB_HARMONICS],
            servo_active: false,
            servo_a_l: [0.0; 6],
            servo_b_l: [0.0; 6],
            servo_a_r: [0.0; 6],
            servo_b_r: [0.0; 6],
            env_fast: 0.0,
            locked_res_env: 0.0005,
            attack_freeze_hold: 0,
            hands_off_now: false,
        }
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
        let lim_sq = VX_DRV_PA_MAX_HARM_AMP * VX_DRV_PA_MAX_HARM_AMP;
        if mag_sq > lim_sq {
            let scale = VX_DRV_PA_MAX_HARM_AMP / vx_drv_sqrt_f32(mag_sq);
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
    fn synth_line_hum(
        &self,
        grid_active: bool,
        theta_g: f32,
        theta_u: f32,
    ) -> (
        f32,
        f32,
        [f32; VX_DRV_PA_HUM_HARMONICS],
        [f32; VX_DRV_PA_HUM_HARMONICS],
        [f32; VX_DRV_PA_USB_HARMONICS],
        [f32; VX_DRV_PA_USB_HARMONICS],
    ) {
        let mut ch = [0.0_f32; VX_DRV_PA_HUM_HARMONICS];
        let mut sh = [0.0_f32; VX_DRV_PA_HUM_HARMONICS];
        if grid_active {
            let c1 = vx_drv_cos_f32(theta_g);
            let s1 = vx_drv_sin_f32(theta_g);
            ch[0] = c1;
            sh[0] = s1;
            ch[1] = 2.0 * c1 * c1 - 1.0;
            sh[1] = 2.0 * s1 * c1;
            for k in 2..VX_DRV_PA_HUM_HARMONICS {
                ch[k] = 2.0 * c1 * ch[k - 1] - ch[k - 2];
                sh[k] = 2.0 * c1 * sh[k - 1] - sh[k - 2];
            }
        }
        let mut cu = [0.0_f32; VX_DRV_PA_USB_HARMONICS];
        let mut su = [0.0_f32; VX_DRV_PA_USB_HARMONICS];
        let cu1 = vx_drv_cos_f32(theta_u);
        let su1 = vx_drv_sin_f32(theta_u);
        cu[0] = cu1;
        su[0] = su1;
        cu[1] = 2.0 * cu1 * cu1 - 1.0;
        su[1] = 2.0 * su1 * cu1;
        for m in 2..VX_DRV_PA_USB_HARMONICS {
            cu[m] = 2.0 * cu1 * cu[m - 1] - cu[m - 2];
            su[m] = 2.0 * cu1 * su[m - 1] - su[m - 2];
        }

        let mut hl = 0.0_f32;
        let mut hr = 0.0_f32;
        if grid_active {
            for k in 0..VX_DRV_PA_HUM_HARMONICS {
                hl += self.a_l[k] * ch[k] + self.b_l[k] * sh[k];
                hr += self.a_r[k] * ch[k] + self.b_r[k] * sh[k];
            }
        }
        for m in 0..VX_DRV_PA_USB_HARMONICS {
            hl += self.usb_a_l[m] * cu[m] + self.usb_b_l[m] * su[m];
            hr += self.usb_a_r[m] * cu[m] + self.usb_b_r[m] * su[m];
        }
        (hl, hr, ch, sh, cu, su)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_pa_front_door(
        &mut self,
        sample_rate_hz: u32,
        mains_hz_mode: u8,
        lookahead_samples: usize,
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
        if (mains_hz_mode == 50 || mains_hz_mode == 60) && self.detected_mains_hz != mains_hz_mode {
            self.detected_mains_hz = mains_hz_mode;
            self.omega_grid = two_pi * (mains_hz_mode as f32) / fs;
            self.theta_grid = 0.0;
            self.idle_samples = 0;
            self.locked = false;
            self.freq_snapped = false;
            self.snap_count = 0;
        }

        let grid_active = self.detected_mains_hz != 0;
        let (hum_l, hum_r, ch, sh, cu, su) =
            self.synth_line_hum(grid_active, self.theta_grid, self.theta_usb);

        let safe_dl = if dl_io.is_finite() {
            dl_io.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let safe_dr = if dr_io.is_finite() {
            dr_io.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let safe_fut_l = if future_raw_l.is_finite() {
            future_raw_l.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let safe_fut_r = if future_raw_r.is_finite() {
            future_raw_r.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };

        // Subtract front-door stage-snake / DMX dimmer hum
        let mut err_l = safe_dl - hum_l;
        let mut err_r = safe_dr - hum_r;
        if !err_l.is_finite() || err_l.abs() < 1.0e-15 {
            err_l = 0.0;
        }
        if !err_r.is_finite() || err_r.abs() < 1.0e-15 {
            err_r = 0.0;
        }

        // Also subtract post-amp terminal-sense power-rail anti-hum servo correction if active!
        let mut servo_l = 0.0_f32;
        let mut servo_r = 0.0_f32;
        if self.servo_active && grid_active {
            for k in 0..6 {
                servo_l += self.servo_a_l[k] * ch[k] + self.servo_b_l[k] * sh[k];
                servo_r += self.servo_a_r[k] * ch[k] + self.servo_b_r[k] * sh[k];
            }
        }
        let mut out_l = err_l - servo_l;
        let mut out_r = err_r - servo_r;
        if !out_l.is_finite() || out_l.abs() < 1.0e-15 {
            out_l = 0.0;
        }
        if !out_r.is_finite() || out_r.abs() < 1.0e-15 {
            out_r = 0.0;
        }
        *dl_io = out_l;
        *dr_io = out_r;

        let future_raw_peak = safe_fut_l.abs().max(safe_fut_r.abs());
        let cur_raw_peak = (err_l + hum_l).abs().max((err_r + hum_r).abs());
        let cur_res_peak = err_l.abs().max(err_r.abs());

        let note_or_kick_active = if self.locked {
            let lead = lookahead_samples as f32;
            let tg_fut = Self::wrap_two_pi(self.theta_grid + lead * self.omega_grid);
            let tu_fut = Self::wrap_two_pi(self.theta_usb + lead * self.omega_usb);
            let (fut_hl, fut_hr, _, _, _, _) = self.synth_line_hum(grid_active, tg_fut, tu_fut);
            let fut_innov = (safe_fut_l - fut_hl).abs().max((safe_fut_r - fut_hr).abs());
            let ceil = (4.5 * self.locked_res_env + 0.0014).min(VX_DRV_PA_IDLE_PEAK_CEIL);
            fut_innov > ceil || cur_res_peak > ceil
        } else {
            future_raw_peak > VX_DRV_PA_IDLE_PEAK_CEIL || cur_raw_peak > VX_DRV_PA_IDLE_PEAK_CEIL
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

        if note_or_kick_active {
            self.attack_freeze_hold = ((safe_sr / 32).min(6_000)) as u16;
        } else if self.attack_freeze_hold > 0 {
            self.attack_freeze_hold -= 1;
        }
        let hands_off_idle = self.attack_freeze_hold == 0 && (self.locked || self.env_fast < 0.036);
        self.hands_off_now = hands_off_idle;

        if mains_hz_mode == 0 && self.detected_mains_hz == 0 && hands_off_idle {
            let w50 = two_pi * 50.0 / fs;
            let w60 = two_pi * 60.0 / fs;
            let xp = 0.5 * (err_l + err_r);

            let c50 = vx_drv_cos_f32(self.probe50_theta);
            let s50 = vx_drv_sin_f32(self.probe50_theta);
            self.p50_i1 += xp * c50;
            self.p50_q1 += xp * s50;
            self.p50_i2 += xp * (2.0 * c50 * c50 - 1.0);
            self.p50_q2 += xp * (2.0 * s50 * c50);

            let c60 = vx_drv_cos_f32(self.probe60_theta);
            let s60 = vx_drv_sin_f32(self.probe60_theta);
            self.p60_i1 += xp * c60;
            self.p60_q1 += xp * s60;
            self.p60_i2 += xp * (2.0 * c60 * c60 - 1.0);
            self.p60_q2 += xp * (2.0 * s60 * c60);

            self.probe50_theta = Self::wrap_two_pi(self.probe50_theta + w50);
            self.probe60_theta = Self::wrap_two_pi(self.probe60_theta + w60);
            self.probe_samples += 1;

            let win_len = (safe_sr / 10).max(800);
            if self.probe_samples >= win_len {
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

        let mut pll_nudge = 0.0_f32;
        if hands_off_idle {
            self.idle_samples = self.idle_samples.saturating_add(1);

            if self.detected_mains_hz != 0 && !self.freq_snapped {
                let raw_cur = err_l + hum_l;
                let win_n = (safe_sr / 10).max(800);
                let nom_w = two_pi * (self.detected_mains_hz as f32) / fs;
                let ph = Self::wrap_two_pi(nom_w * (self.snap_count as f32));
                let c1 = vx_drv_cos_f32(ph);
                let s1 = vx_drv_sin_f32(ph);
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

            let fast_win =
                (((safe_sr as u64).saturating_mul(38)) / 100).clamp(6_000, u32::MAX as u64) as u32;
            let (mu, pll_g) = if self.idle_samples < fast_win {
                (
                    0.0085_f32,
                    if self.freq_snapped {
                        3.0e-7_f32
                    } else {
                        2.5e-6_f32
                    },
                )
            } else {
                self.locked = self.detected_mains_hz != 0;
                self.locked_res_env =
                    (0.994 * self.locked_res_env + 0.006 * cur_res_peak).clamp(0.00020, 0.012);
                (0.0012_f32, 1.5e-7_f32)
            };

            if self.detected_mains_hz != 0 {
                let mut pe_num = 0.0_f32;
                let mut pe_den = 1.0e-7_f32;
                for k in 0..VX_DRV_PA_HUM_HARMONICS {
                    let ck = ch[k];
                    let sk = sh[k];
                    if k < 5 && self.idle_samples > (safe_sr / 25) {
                        let pk = self.a_l[k] * self.a_l[k] + self.b_l[k] * self.b_l[k];
                        if pk > 1.0e-9 {
                            pe_num +=
                                (-self.a_l[k] * sk + self.b_l[k] * ck) * err_l / ((k + 1) as f32);
                            pe_den += pk;
                        }
                    }
                    self.a_l[k] += mu * err_l * ck;
                    self.b_l[k] += mu * err_l * sk;
                    Self::clamp_phasor(&mut self.a_l[k], &mut self.b_l[k]);
                    self.a_r[k] += mu * err_r * ck;
                    self.b_r[k] += mu * err_r * sk;
                    Self::clamp_phasor(&mut self.a_r[k], &mut self.b_r[k]);
                }
                let raw_npe = pe_num / pe_den;
                let npe = if raw_npe.is_finite() {
                    raw_npe.clamp(-0.25, 0.25)
                } else {
                    0.0
                };
                pll_nudge = 0.0032 * npe;
                let nom_w = two_pi * (self.detected_mains_hz as f32) / fs;
                let max_dw = two_pi * 0.45 / fs;
                self.omega_grid =
                    (self.omega_grid + pll_g * npe).clamp(nom_w - max_dw, nom_w + max_dw);
            }

            for m in 0..VX_DRV_PA_USB_HARMONICS {
                let cm = cu[m];
                let sm = su[m];
                self.usb_a_l[m] += mu * err_l * cm;
                self.usb_b_l[m] += mu * err_l * sm;
                Self::clamp_phasor(&mut self.usb_a_l[m], &mut self.usb_b_l[m]);
                self.usb_a_r[m] += mu * err_r * cm;
                self.usb_b_r[m] += mu * err_r * sm;
                Self::clamp_phasor(&mut self.usb_a_r[m], &mut self.usb_b_r[m]);
            }
        }

        if self.detected_mains_hz != 0 {
            self.theta_grid = Self::wrap_two_pi(self.theta_grid + self.omega_grid + pll_nudge);
        }
        self.theta_usb = Self::wrap_two_pi(self.theta_usb + self.omega_usb);
    }

    /// Law 72b: Active Speaker-Terminal Voltage-Sense Power-Supply Hum Servo.
    /// Accepts attenuated speaker output-terminal voltage sense `(sense_left_v, sense_right_v)`
    /// together with the power amplifier's linear voltage gain (`amp_linear_gain`, e.g. `40.0` for `+32 dB`).
    /// During hands-off stage silence, learns and cancels 50/60/120/180/240/300/360 Hz power-rail ripple
    /// generated downstream *inside* the analog power amplifier!
    pub(crate) fn feed_terminal_voltage_sense(
        &mut self,
        sense_left_v: f32,
        sense_right_v: f32,
        amp_linear_gain: f32,
    ) {
        if !self.hands_off_now
            || self.detected_mains_hz == 0
            || !sense_left_v.is_finite()
            || !sense_right_v.is_finite()
            || !amp_linear_gain.is_finite()
        {
            return;
        }
        let inv_gain = 1.0 / amp_linear_gain.clamp(1.0, 400.0);
        // Normalize terminal voltage back to input-referred DAC scale (`theta_grid` just stepped by 1 sample)
        let theta_prev = Self::wrap_two_pi(self.theta_grid - self.omega_grid);
        let c1 = vx_drv_cos_f32(theta_prev);
        let s1 = vx_drv_sin_f32(theta_prev);
        let mut ch = [0.0_f32; 6];
        let mut sh = [0.0_f32; 6];
        ch[0] = c1;
        sh[0] = s1;
        ch[1] = 2.0 * c1 * c1 - 1.0;
        sh[1] = 2.0 * s1 * c1;
        for k in 2..6 {
            ch[k] = 2.0 * c1 * ch[k - 1] - ch[k - 2];
            sh[k] = 2.0 * c1 * sh[k - 1] - sh[k - 2];
        }
        let term_err_l = (sense_left_v * inv_gain).clamp(-0.25, 0.25);
        let term_err_r = (sense_right_v * inv_gain).clamp(-0.25, 0.25);
        let mu_servo = 0.0055_f32;
        self.servo_active = true;
        for k in 0..6 {
            self.servo_a_l[k] += mu_servo * term_err_l * ch[k];
            self.servo_b_l[k] += mu_servo * term_err_l * sh[k];
            Self::clamp_phasor(&mut self.servo_a_l[k], &mut self.servo_b_l[k]);
            self.servo_a_r[k] += mu_servo * term_err_r * ch[k];
            self.servo_b_r[k] += mu_servo * term_err_r * sh[k];
            Self::clamp_phasor(&mut self.servo_a_r[k], &mut self.servo_b_r[k]);
        }
    }
}

// ============================================================================
// Open-Standard Concert Touring Audio Network & Digital XLR Interop Helpers
// (`IEEE 1722` AVnu `Milan-AVB` `AAF PCM-INT-32` & `AES3 / IEC 60958-4` `24-Bit`)
// ============================================================================

/// Packs normalized `[-1.0, 1.0]` float32 audio into big-endian `IEEE 1722-2016` `AAF PCM-INT-32`
/// network bytes spoken natively by Milan-certified concert processors (Meyer `GALAXY`, L-Acoustics
/// `LA12X` / `LA7.16`, d&b `D40` / `DS10`).
#[inline]
pub fn pack_milan_avb_aaf_pcm32_be(sample: f32) -> [u8; 4] {
    let clamped = if sample.is_finite() {
        sample.clamp(-0.999_999_94, 0.999_999_94)
    } else {
        0.0
    };
    let scaled = (clamped as f64 * 2_147_483_647.0) as i32;
    scaled.to_be_bytes()
}

/// Unpacks big-endian `IEEE 1722-2016` `AAF PCM-INT-32` network bytes back to normalized `f32`.
#[inline]
pub fn unpack_milan_avb_aaf_pcm32_be(bytes_be: [u8; 4]) -> f32 {
    let raw = i32::from_be_bytes(bytes_be);
    ((raw as f64) / 2_147_483_647.0) as f32
}

/// Packs normalized `[-1.0, 1.0]` float32 audio into a 32-bit `AES3-2009 / IEC 60958-4` `24-bit`
/// digital XLR subframe word (bits `4..=27` signed 24-bit linear PCM, bit `28` validity `0`,
/// bit `31` even parity across bits `4..=30`) for direct AES/EBU digital amplifier feeds.
#[inline]
pub fn pack_aes3_24bit_subframe_le(sample: f32) -> u32 {
    let clamped = if sample.is_finite() {
        sample.clamp(-0.999_999_9, 0.999_999_9)
    } else {
        0.0
    };
    let pcm24 = ((clamped * 8_388_607.0) as i32).clamp(-8_388_607, 8_388_607);
    let mut word = ((pcm24 as u32) & 0x00FF_FFFF) << 4;
    if (word.count_ones() & 1) != 0 {
        word |= 1_u32 << 31;
    }
    word
}

/// Unpacks a 32-bit `AES3-2009 / IEC 60958-4` `24-bit` subframe word back to normalized `f32`.
#[inline]
pub fn unpack_aes3_24bit_subframe_le(subframe_word: u32) -> f32 {
    let raw24 = ((subframe_word >> 4) & 0x00FF_FFFF) as i32;
    let signed24 = (raw24 << 8) >> 8;
    (signed24 as f32) / 8_388_607.0
}
