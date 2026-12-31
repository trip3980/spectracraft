// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Real-time-safe, zero-allocation streaming Stage 5 processor for DAW audio callbacks.

use crate::acoustics_physics::sinc8_weights_phase;
use crate::pipeline::{PluginId, PluginSlotConfig};
use crate::Result;
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, Default)]
struct BiquadState {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    #[inline]
    fn tick(&mut self, x0: f64, b0: f64, b1: f64, b2: f64, a1: f64, a2: f64) -> f64 {
        let x_safe = if x0.is_finite() && x0.abs() >= 1.0e-15 {
            x0
        } else {
            0.0
        };
        let raw_y0 = b0 * x_safe + b1 * self.x1 + b2 * self.x2 - a1 * self.y1 - a2 * self.y2;
        let y0 = if !raw_y0.is_finite() || raw_y0.abs() < 1.0e-15 {
            0.0
        } else {
            raw_y0.clamp(-f64::from(f32::MAX), f64::from(f32::MAX))
        };
        self.x2 = self.x1;
        self.x1 = x_safe;
        self.y2 = self.y1;
        self.y1 = y0;
        y0
    }
}

#[inline]
fn flush_subnormal_f32(x: f64) -> f32 {
    if !x.is_finite() || x.abs() < 1.0e-15 {
        return 0.0;
    }
    let y = x.clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32;
    if !y.is_finite() || f64::from(y).abs() < 1.0e-15 {
        0.0
    } else {
        y
    }
}

fn shelf_coeffs(
    rate: f64,
    f0: f64,
    gain_db: f64,
    high_shelf: bool,
) -> Option<(f64, f64, f64, f64, f64)> {
    if !rate.is_finite()
        || !f0.is_finite()
        || !gain_db.is_finite()
        || gain_db.abs() < 1e-3
        || f0 <= 20.0
        || f0 >= rate * 0.45
    {
        return None;
    }
    let a = 10.0_f64.powf(gain_db / 40.0);
    let w0 = TAU * f0 / rate;
    let cos_w = w0.cos();
    let alpha = w0.sin() * 0.5 * 2.0_f64.sqrt();
    let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
    let (b0, b1, b2, a0, a1, a2) = if high_shelf {
        (
            a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w),
            a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha),
            (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha,
            2.0 * ((a - 1.0) - (a + 1.0) * cos_w),
            (a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha,
        )
    } else {
        (
            a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w),
            a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha),
            (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha,
            -2.0 * ((a - 1.0) + (a + 1.0) * cos_w),
            (a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha,
        )
    };
    if !a0.is_finite() || a0.abs() < 1e-12 {
        return None;
    }
    let coeffs = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
    if !coeffs.0.is_finite()
        || !coeffs.1.is_finite()
        || !coeffs.2.is_finite()
        || !coeffs.3.is_finite()
        || !coeffs.4.is_finite()
    {
        return None;
    }
    Some(coeffs)
}

#[derive(Clone, Debug)]
struct LimiterChannelState {
    delay_ring: Vec<f64>,
    tp_ring: Vec<f64>,
    sinc_hist: [f64; 8],
    pos: usize,
    gain: f64,
}

impl LimiterChannelState {
    fn new(lookahead: usize) -> Self {
        let len = lookahead.max(16);
        Self {
            delay_ring: vec![0.0; len],
            tp_ring: vec![0.0; len],
            sinc_hist: [0.0; 8],
            pos: 0,
            gain: 1.0,
        }
    }

    fn reset(&mut self) {
        self.delay_ring.fill(0.0);
        self.tp_ring.fill(0.0);
        self.sinc_hist = [0.0; 8];
        self.pos = 0;
        self.gain = 1.0;
    }
}

/// Real-time-safe, zero-allocation streaming Stage 5 processor for DAW audio callbacks.
///
/// All ring buffers and filter states are pre-allocated in [`Self::prepare`] so
/// [`Self::process_block_mono`] and [`Self::process_block_stereo`] never allocate on the heap.
pub struct RealtimeStage5Processor {
    sample_rate: u32,
    max_block_size: usize,
    lookahead: usize,
    sinc_phases: [[f64; 8]; 3],
    eq_low: [BiquadState; 2],
    eq_high: [BiquadState; 2],
    soft_dyn_env: [f64; 2],
    noise_ctrl_env: [f64; 2],
    limiter: [LimiterChannelState; 2],
    last_active_plugin: [Option<PluginId>; 2],
}

impl RealtimeStage5Processor {
    pub fn new(sample_rate: u32, max_block_size: usize) -> Result<Self> {
        if !(8_000..=384_000).contains(&sample_rate) {
            return Err(format!(
                "Unsupported sample rate {sample_rate} Hz (expected 8000..=384000)"
            )
            .into());
        }
        let lookahead = ((0.003 * f64::from(sample_rate)).round() as usize).clamp(16, 1152);
        Ok(Self {
            sample_rate,
            max_block_size: max_block_size.max(16),
            lookahead,
            sinc_phases: [
                sinc8_weights_phase(0.25),
                sinc8_weights_phase(0.50),
                sinc8_weights_phase(0.75),
            ],
            eq_low: [BiquadState::default(); 2],
            eq_high: [BiquadState::default(); 2],
            soft_dyn_env: [0.0; 2],
            noise_ctrl_env: [0.0; 2],
            limiter: [
                LimiterChannelState::new(lookahead),
                LimiterChannelState::new(lookahead),
            ],
            last_active_plugin: [None; 2],
        })
    }

    pub fn prepare(&mut self, sample_rate: u32, max_block_size: usize) -> Result<()> {
        if !(8_000..=384_000).contains(&sample_rate) {
            return Err(format!(
                "Unsupported sample rate {sample_rate} Hz (expected 8000..=384000)"
            )
            .into());
        }
        self.sample_rate = sample_rate;
        self.max_block_size = max_block_size.max(16);
        let lookahead = ((0.003 * f64::from(sample_rate)).round() as usize).clamp(16, 1152);
        if self.lookahead != lookahead {
            self.lookahead = lookahead;
            self.limiter = [
                LimiterChannelState::new(lookahead),
                LimiterChannelState::new(lookahead),
            ];
        }
        self.reset();
        Ok(())
    }

    fn reset_channel(&mut self, ch: usize) {
        self.eq_low[ch].reset();
        self.eq_high[ch].reset();
        self.soft_dyn_env[ch] = 0.0;
        self.noise_ctrl_env[ch] = 0.0;
        self.limiter[ch].reset();
        self.last_active_plugin[ch] = None;
    }

    pub fn reset(&mut self) {
        for ch in 0..2 {
            self.reset_channel(ch);
        }
    }

    #[inline]
    fn sync_active_plugin(&mut self, ch: usize, active: Option<PluginId>) {
        if self.last_active_plugin[ch] != active {
            self.reset_channel(ch);
            self.last_active_plugin[ch] = active;
        }
    }

    /// Reported plugin delay compensation (PDC) latency in samples for the current Stage 5 config.
    pub fn latency_samples(&self, slot: &PluginSlotConfig) -> usize {
        if slot.enabled && slot.plugin_id == PluginId::PhaseLimiter {
            self.lookahead
        } else {
            0
        }
    }

    pub fn max_block_size(&self) -> usize {
        self.max_block_size
    }

    /// Zero-allocation mono audio callback processing for Stage 5.
    pub fn process_block_mono(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        slot: &PluginSlotConfig,
    ) -> Result<()> {
        if input.len() != output.len() {
            return Err("Mono block input/output length mismatch".into());
        }
        if input.iter().any(|s| !s.is_finite()) {
            return Err("Non-finite input sample rejected in real-time Stage 5 callback".into());
        }
        output.copy_from_slice(input);
        self.process_channel_in_place(0, output, slot);
        Ok(())
    }

    /// Zero-allocation in-place mono audio callback processing for Stage 5 (DAW in-place buffers).
    pub fn process_block_mono_in_place(
        &mut self,
        buf: &mut [f32],
        slot: &PluginSlotConfig,
    ) -> Result<()> {
        if buf.iter().any(|s| !s.is_finite()) {
            return Err("Non-finite input sample rejected in real-time Stage 5 callback".into());
        }
        self.process_channel_in_place(0, buf, slot);
        Ok(())
    }

    /// Zero-allocation stereo audio callback processing for Stage 5 (with linked stereo limiting).
    pub fn process_block_stereo(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
        slot: &PluginSlotConfig,
    ) -> Result<()> {
        if in_left.len() != out_left.len()
            || in_right.len() != out_right.len()
            || in_left.len() != in_right.len()
        {
            return Err("Stereo block input/output length mismatch".into());
        }
        if in_left.iter().any(|s| !s.is_finite()) || in_right.iter().any(|s| !s.is_finite()) {
            return Err("Non-finite stereo sample rejected in real-time Stage 5 callback".into());
        }
        out_left.copy_from_slice(in_left);
        out_right.copy_from_slice(in_right);
        self.process_stereo_in_place_internal(out_left, out_right, slot);
        Ok(())
    }

    /// Zero-allocation in-place stereo audio callback processing for Stage 5 (with linked stereo limiting).
    pub fn process_block_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        slot: &PluginSlotConfig,
    ) -> Result<()> {
        if left.len() != right.len() {
            return Err("Stereo block channel length mismatch".into());
        }
        if left.iter().any(|s| !s.is_finite()) || right.iter().any(|s| !s.is_finite()) {
            return Err("Non-finite stereo sample rejected in real-time Stage 5 callback".into());
        }
        self.process_stereo_in_place_internal(left, right, slot);
        Ok(())
    }

    fn process_stereo_in_place_internal(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        slot: &PluginSlotConfig,
    ) {
        let active = if slot.enabled && slot.plugin_id != PluginId::None {
            Some(slot.plugin_id)
        } else {
            None
        };
        if active == Some(PluginId::PhaseLimiter) {
            self.sync_active_plugin(0, active);
            self.sync_active_plugin(1, active);
            let fs = f64::from(self.sample_rate.max(1));
            let amount = if slot.amount.is_finite() {
                slot.amount.clamp(0.0, 1.0)
            } else {
                0.45
            };
            let ceiling_db = if slot.ceiling_dbfs.is_finite() {
                slot.ceiling_dbfs.clamp(-6.0, -0.1)
            } else {
                -1.0
            };
            let ceiling = 10.0_f64.powf(ceiling_db / 20.0);
            let drive = 10.0_f64.powf((3.5 * amount) / 20.0);
            let rel = (-1.0 / (0.060 * fs)).exp();
            let sinc_phases = self.sinc_phases;
            let [lim_l, lim_r] = &mut self.limiter;
            let ring_len = lim_l.delay_ring.len().min(lim_r.delay_ring.len()).max(1);

            for (dst_l, dst_r) in left.iter_mut().zip(right.iter_mut()) {
                let raw_l = f64::from(*dst_l) * drive;
                let raw_r = f64::from(*dst_r) * drive;
                let driven_l = if raw_l.is_finite() && raw_l.abs() >= 1.0e-15 {
                    raw_l
                } else {
                    0.0
                };
                let driven_r = if raw_r.is_finite() && raw_r.abs() >= 1.0e-15 {
                    raw_r
                } else {
                    0.0
                };

                lim_l.sinc_hist.copy_within(1..8, 0);
                lim_l.sinc_hist[7] = driven_l;
                let mut pk_l = lim_l.sinc_hist[3].abs().max(driven_l.abs());
                for w in &sinc_phases {
                    let y: f64 = lim_l
                        .sinc_hist
                        .iter()
                        .zip(w.iter())
                        .map(|(&h, &wt)| h * wt)
                        .sum();
                    pk_l = pk_l.max(y.abs());
                }
                if !pk_l.is_finite() || pk_l < 1.0e-15 {
                    pk_l = 0.0;
                }

                lim_r.sinc_hist.copy_within(1..8, 0);
                lim_r.sinc_hist[7] = driven_r;
                let mut pk_r = lim_r.sinc_hist[3].abs().max(driven_r.abs());
                for w in &sinc_phases {
                    let y: f64 = lim_r
                        .sinc_hist
                        .iter()
                        .zip(w.iter())
                        .map(|(&h, &wt)| h * wt)
                        .sum();
                    pk_r = pk_r.max(y.abs());
                }
                if !pk_r.is_finite() || pk_r < 1.0e-15 {
                    pk_r = 0.0;
                }

                let delayed_l = lim_l.delay_ring[lim_l.pos];
                lim_l.delay_ring[lim_l.pos] = driven_l;
                lim_l.tp_ring[lim_l.pos] = pk_l;
                lim_l.pos = (lim_l.pos + 1) % ring_len;

                let delayed_r = lim_r.delay_ring[lim_r.pos];
                lim_r.delay_ring[lim_r.pos] = driven_r;
                lim_r.tp_ring[lim_r.pos] = pk_r;
                lim_r.pos = (lim_r.pos + 1) % ring_len;

                let mut window_peak = 0.0_f64;
                for &v in &lim_l.tp_ring[..ring_len] {
                    if v > window_peak {
                        window_peak = v;
                    }
                }
                for &v in &lim_r.tp_ring[..ring_len] {
                    if v > window_peak {
                        window_peak = v;
                    }
                }
                let target_gain = if window_peak > ceiling {
                    ceiling / window_peak
                } else {
                    1.0
                };
                if target_gain < lim_l.gain {
                    lim_l.gain = target_gain;
                } else {
                    lim_l.gain = rel * lim_l.gain + (1.0 - rel) * target_gain;
                    if (1.0 - lim_l.gain).abs() < 1e-15 && (1.0 - target_gain).abs() < 1e-15 {
                        lim_l.gain = 1.0;
                    }
                }
                lim_r.gain = lim_l.gain;
                *dst_l = flush_subnormal_f32((delayed_l * lim_l.gain).clamp(-ceiling, ceiling));
                *dst_r = flush_subnormal_f32((delayed_r * lim_l.gain).clamp(-ceiling, ceiling));
            }
            return;
        }
        self.process_channel_in_place(0, left, slot);
        self.process_channel_in_place(1, right, slot);
    }

    fn process_channel_in_place(&mut self, ch: usize, buf: &mut [f32], slot: &PluginSlotConfig) {
        let active = if slot.enabled && slot.plugin_id != PluginId::None {
            Some(slot.plugin_id)
        } else {
            None
        };
        self.sync_active_plugin(ch, active);
        let Some(plugin_id) = active else {
            return;
        };
        let fs = f64::from(self.sample_rate.max(1));
        let amount = if slot.amount.is_finite() {
            slot.amount.clamp(0.0, 1.0)
        } else {
            0.45
        };

        match plugin_id {
            PluginId::None => {}
            PluginId::GentleEq => {
                let low_db = if slot.eq_low_db.is_finite() {
                    slot.eq_low_db.clamp(-6.0, 6.0)
                } else {
                    0.0
                };
                let high_db = if slot.eq_high_db.is_finite() {
                    slot.eq_high_db.clamp(-6.0, 6.0)
                } else {
                    0.0
                };
                let low_c = shelf_coeffs(fs, 160.0, low_db, false);
                let high_c = shelf_coeffs(fs, 4500.0, high_db, true);
                if low_c.is_none() && high_c.is_none() {
                    for dst in buf.iter_mut() {
                        *dst = flush_subnormal_f32(f64::from(*dst));
                    }
                    return;
                }
                for dst in buf.iter_mut() {
                    let mut x = f64::from(*dst);
                    if let Some((b0, b1, b2, a1, a2)) = low_c {
                        x = self.eq_low[ch].tick(x, b0, b1, b2, a1, a2);
                    }
                    if let Some((b0, b1, b2, a1, a2)) = high_c {
                        x = self.eq_high[ch].tick(x, b0, b1, b2, a1, a2);
                    }
                    *dst = flush_subnormal_f32(x);
                }
            }
            PluginId::SoftDynamics => {
                let thresh = 10.0_f64.powf((-20.0 + (1.0 - amount) * 8.0) / 20.0);
                let ratio = 1.5 + 2.0 * amount;
                let atk = (-1.0 / (0.012 * fs)).exp();
                let rel = (-1.0 / (0.120 * fs)).exp();
                let makeup = 1.0 + 0.18 * amount;
                let env = &mut self.soft_dyn_env[ch];
                for dst in buf.iter_mut() {
                    let s = f64::from(*dst);
                    let x = s.abs();
                    *env = if x > *env {
                        atk * *env + (1.0 - atk) * x
                    } else {
                        rel * *env + (1.0 - rel) * x
                    };
                    if *env < 1e-15 {
                        *env = 0.0;
                    }
                    let g = if *env > thresh {
                        (*env / thresh).powf(1.0 / ratio - 1.0)
                    } else {
                        1.0
                    };
                    *dst = flush_subnormal_f32((s * g * makeup).clamp(-0.98, 0.98));
                }
            }
            PluginId::NoiseControl => {
                let thresh = 10.0_f64.powf((-54.0 + amount * 14.0) / 20.0);
                let floor_gain = (1.0 - 0.85 * amount).clamp(0.1, 1.0);
                let atk = (-1.0 / (0.005 * fs)).exp();
                let rel = (-1.0 / (0.080 * fs)).exp();
                let env = &mut self.noise_ctrl_env[ch];
                for dst in buf.iter_mut() {
                    let s = f64::from(*dst);
                    let x = s.abs();
                    *env = if x > *env {
                        atk * *env + (1.0 - atk) * x
                    } else {
                        rel * *env + (1.0 - rel) * x
                    };
                    if *env < 1e-15 {
                        *env = 0.0;
                    }
                    let g = if *env >= thresh {
                        1.0
                    } else {
                        let t = (*env / thresh.max(1e-9)).clamp(0.0, 1.0);
                        floor_gain + (1.0 - floor_gain) * t * t
                    };
                    *dst = flush_subnormal_f32(s * g);
                }
            }
            PluginId::PhaseLimiter => {
                let ceiling_db = if slot.ceiling_dbfs.is_finite() {
                    slot.ceiling_dbfs.clamp(-6.0, -0.1)
                } else {
                    -1.0
                };
                let ceiling = 10.0_f64.powf(ceiling_db / 20.0);
                let drive = 10.0_f64.powf((3.5 * amount) / 20.0);
                let rel = (-1.0 / (0.060 * fs)).exp();
                let sinc_phases = self.sinc_phases;
                let lim = &mut self.limiter[ch];
                let ring_len = lim.delay_ring.len();
                for dst in buf.iter_mut() {
                    let raw = f64::from(*dst) * drive;
                    let driven = if raw.is_finite() && raw.abs() >= 1.0e-15 {
                        raw
                    } else {
                        0.0
                    };
                    // Shift 8-tap sinc history without heap allocation
                    lim.sinc_hist.copy_within(1..8, 0);
                    lim.sinc_hist[7] = driven;
                    let mut pk = lim.sinc_hist[3].abs().max(driven.abs());
                    for w in &sinc_phases {
                        let y: f64 = lim
                            .sinc_hist
                            .iter()
                            .zip(w.iter())
                            .map(|(&h, &wt)| h * wt)
                            .sum();
                        pk = pk.max(y.abs());
                    }
                    if !pk.is_finite() || pk < 1.0e-15 {
                        pk = 0.0;
                    }
                    let delayed_sample = lim.delay_ring[lim.pos];
                    lim.delay_ring[lim.pos] = driven;
                    lim.tp_ring[lim.pos] = pk;
                    lim.pos = (lim.pos + 1) % ring_len;

                    let mut window_peak = 0.0_f64;
                    for &v in &lim.tp_ring {
                        if v > window_peak {
                            window_peak = v;
                        }
                    }
                    let target_gain = if window_peak > ceiling {
                        ceiling / window_peak
                    } else {
                        1.0
                    };
                    if target_gain < lim.gain {
                        lim.gain = target_gain;
                    } else {
                        lim.gain = rel * lim.gain + (1.0 - rel) * target_gain;
                        if (1.0 - lim.gain).abs() < 1e-15 && (1.0 - target_gain).abs() < 1e-15 {
                            lim.gain = 1.0;
                        }
                    }
                    *dst =
                        flush_subnormal_f32((delayed_sample * lim.gain).clamp(-ceiling, ceiling));
                }
            }
        }
    }
}
