// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Stage 5 post-dry plugin-slot DSP processors (`GentleEq`, `SoftDynamics`, `NoiseControl`,
//! and 4x oversampled true-peak `PhaseLimiter` across mono, stereo, and tail-draining buses).
//!
//! Extracted leaf spoke of `pipeline` (`Law 10` Anti-Web Hub-and-Spoke Topology:
//! zero sideways spoke imports and `< 400` lines).

use super::{
    apply_biquad_shelf, apply_biquad_shelf_with_tail, flush_subnormal_f64, PluginId,
    PluginSlotConfig,
};

pub(super) fn apply_plugin_slot_with_tail(
    buf: &mut Vec<f32>,
    rate: u32,
    slot: &PluginSlotConfig,
    preserve_tail: bool,
) -> (bool, bool) {
    if preserve_tail && slot.plugin_id == PluginId::GentleEq {
        let fs = f64::from(rate.clamp(8_000, 384_000));
        let low = if slot.eq_low_db.is_finite() {
            slot.eq_low_db.clamp(-6.0, 6.0)
        } else {
            0.0
        };
        let high = if slot.eq_high_db.is_finite() {
            slot.eq_high_db.clamp(-6.0, 6.0)
        } else {
            0.0
        };
        let (c1, cap1) = apply_biquad_shelf_with_tail(buf, fs, 160.0, low, false, true);
        let (c2, cap2) = apply_biquad_shelf_with_tail(buf, fs, 4500.0, high, true, true);
        return (c1 && c2, cap1 || cap2);
    }
    apply_plugin_slot(buf, rate, slot);
    (true, false)
}

pub(super) fn apply_plugin_slot_stereo_with_tail(
    left: &mut Vec<f32>,
    right: &mut Vec<f32>,
    rate: u32,
    slot: &PluginSlotConfig,
    preserve_tail: bool,
) -> (bool, bool) {
    if preserve_tail && slot.plugin_id == PluginId::GentleEq {
        let (cl, cap_l) = apply_plugin_slot_with_tail(left, rate, slot, true);
        let (cr, cap_r) = apply_plugin_slot_with_tail(right, rate, slot, true);
        let max_len = left.len().max(right.len());
        left.resize(max_len, 0.0);
        right.resize(max_len, 0.0);
        return (cl && cr, cap_l || cap_r);
    }
    apply_plugin_slot_stereo(left, right, rate, slot);
    (true, false)
}

pub(super) fn apply_plugin_slot_stereo(
    left: &mut [f32],
    right: &mut [f32],
    rate: u32,
    slot: &PluginSlotConfig,
) {
    if slot.plugin_id == PluginId::PhaseLimiter {
        let fs = f64::from(rate.clamp(8_000, 384_000));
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
        let n = left.len().min(right.len());
        for s in &mut left[n..] {
            *s = if s.is_finite() {
                flush_subnormal_f64((f64::from(*s) * drive).clamp(-ceiling, ceiling)) as f32
            } else {
                0.0
            };
        }
        for s in &mut right[n..] {
            *s = if s.is_finite() {
                flush_subnormal_f64((f64::from(*s) * drive).clamp(-ceiling, ceiling)) as f32
            } else {
                0.0
            };
        }
        if n == 0 {
            return;
        }
        let lookahead = ((0.003 * fs).round() as usize).clamp(16, 1152);

        let driven_l: Vec<f64> = left[..n]
            .iter()
            .map(|&s| {
                if s.is_finite() {
                    flush_subnormal_f64(f64::from(s) * drive)
                } else {
                    0.0
                }
            })
            .collect();
        let driven_r: Vec<f64> = right[..n]
            .iter()
            .map(|&s| {
                if s.is_finite() {
                    flush_subnormal_f64(f64::from(s) * drive)
                } else {
                    0.0
                }
            })
            .collect();
        let phases = [
            crate::acoustics_physics::sinc8_weights_phase(0.25),
            crate::acoustics_physics::sinc8_weights_phase(0.50),
            crate::acoustics_physics::sinc8_weights_phase(0.75),
        ];
        let mut tp_env = vec![0.0_f64; n];
        for i in 0..n {
            let mut pk = driven_l[i].abs().max(driven_r[i].abs());
            if i >= 3 && i + 4 < n {
                for w in &phases {
                    let mut yl = 0.0_f64;
                    let mut yr = 0.0_f64;
                    for (t, &wt) in w.iter().enumerate() {
                        yl += driven_l[i + t - 3] * wt;
                        yr += driven_r[i + t - 3] * wt;
                    }
                    pk = pk.max(yl.abs()).max(yr.abs());
                }
            }
            tp_env[i] = pk;
        }
        let mut gain_curve = vec![1.0_f64; n];
        for i in 0..n {
            let end = (i + lookahead).min(n);
            let mut local_peak = 0.0_f64;
            for &v in &tp_env[i..end] {
                local_peak = local_peak.max(v);
            }
            if local_peak > ceiling {
                gain_curve[i] = ceiling / local_peak;
            }
        }
        let rel = (-1.0 / (0.060 * fs)).exp();
        let mut g = 1.0_f64;
        for i in 0..n {
            if gain_curve[i] < g {
                g = gain_curve[i];
            } else {
                g = rel * g + (1.0 - rel) * gain_curve[i];
                if (1.0 - g).abs() < 1.0e-15 && (1.0 - gain_curve[i]).abs() < 1.0e-15 {
                    g = 1.0;
                }
            }
            left[i] = flush_subnormal_f64((driven_l[i] * g).clamp(-ceiling, ceiling)) as f32;
            right[i] = flush_subnormal_f64((driven_r[i] * g).clamp(-ceiling, ceiling)) as f32;
        }
        return;
    }
    apply_plugin_slot(left, rate, slot);
    apply_plugin_slot(right, rate, slot);
}

fn apply_plugin_slot(buf: &mut [f32], rate: u32, slot: &PluginSlotConfig) {
    let fs = f64::from(rate.clamp(8_000, 384_000));
    let amount = if slot.amount.is_finite() {
        slot.amount.clamp(0.0, 1.0)
    } else {
        0.45
    };
    match slot.plugin_id {
        PluginId::None => {}
        PluginId::GentleEq => {
            let low = if slot.eq_low_db.is_finite() {
                slot.eq_low_db.clamp(-6.0, 6.0)
            } else {
                0.0
            };
            let high = if slot.eq_high_db.is_finite() {
                slot.eq_high_db.clamp(-6.0, 6.0)
            } else {
                0.0
            };
            apply_biquad_shelf(buf, fs, 160.0, low, false);
            apply_biquad_shelf(buf, fs, 4500.0, high, true);
        }
        PluginId::SoftDynamics => {
            // Smooth RMS feed-forward soft compressor (ratio ~2:1 to 3.5:1)
            let thresh = 10.0_f64.powf((-20.0 + (1.0 - amount) * 8.0) / 20.0);
            let ratio = 1.5 + 2.0 * amount;
            let atk = (-1.0 / (0.012 * fs)).exp();
            let rel = (-1.0 / (0.120 * fs)).exp();
            let mut env = 0.0_f64;
            let makeup = 1.0 + 0.18 * amount;
            for s in buf.iter_mut() {
                let sample = if s.is_finite() {
                    flush_subnormal_f64(f64::from(*s))
                } else {
                    0.0
                };
                let x = sample.abs();
                env = if x > env {
                    atk * env + (1.0 - atk) * x
                } else {
                    rel * env + (1.0 - rel) * x
                };
                env = flush_subnormal_f64(env);
                let g = if env > thresh {
                    let over = env / thresh;
                    over.powf(1.0 / ratio - 1.0)
                } else {
                    1.0
                };
                *s = flush_subnormal_f64((sample * g * makeup).clamp(-0.98, 0.98)) as f32;
            }
        }
        PluginId::NoiseControl => {
            // Smooth downward expander below noise threshold to gently clean quiet pauses
            let thresh = 10.0_f64.powf((-54.0 + amount * 14.0) / 20.0);
            let floor_gain = (1.0 - 0.85 * amount).clamp(0.1, 1.0);
            let atk = (-1.0 / (0.005 * fs)).exp();
            let rel = (-1.0 / (0.080 * fs)).exp();
            let mut env = 0.0_f64;
            for s in buf.iter_mut() {
                let sample = if s.is_finite() {
                    flush_subnormal_f64(f64::from(*s))
                } else {
                    0.0
                };
                let x = sample.abs();
                env = if x > env {
                    atk * env + (1.0 - atk) * x
                } else {
                    rel * env + (1.0 - rel) * x
                };
                env = flush_subnormal_f64(env);
                let g = if env >= thresh {
                    1.0
                } else {
                    let t = (env / thresh.max(1e-9)).clamp(0.0, 1.0);
                    floor_gain + (1.0 - floor_gain) * t * t
                };
                *s = flush_subnormal_f64(sample * g) as f32;
            }
        }
        PluginId::PhaseLimiter => {
            // Lookahead 4× oversampled true-peak limiter (catches ITU-R BS.1770-4 inter-sample peaks)
            let ceiling_db = if slot.ceiling_dbfs.is_finite() {
                slot.ceiling_dbfs.clamp(-6.0, -0.1)
            } else {
                -1.0
            };
            let ceiling = 10.0_f64.powf(ceiling_db / 20.0);
            let drive = 10.0_f64.powf((3.5 * amount) / 20.0);
            let lookahead = ((0.003 * fs).round() as usize).clamp(16, 1152);
            let n = buf.len();
            if n == 0 {
                return;
            }
            let driven: Vec<f64> = buf
                .iter()
                .map(|&s| {
                    if s.is_finite() {
                        flush_subnormal_f64(f64::from(s) * drive)
                    } else {
                        0.0
                    }
                })
                .collect();
            let phases = [
                crate::acoustics_physics::sinc8_weights_phase(0.25),
                crate::acoustics_physics::sinc8_weights_phase(0.50),
                crate::acoustics_physics::sinc8_weights_phase(0.75),
            ];
            let mut tp_env = vec![0.0_f64; n];
            for i in 0..n {
                let mut pk = driven[i].abs();
                if i >= 3 && i + 4 < n {
                    for w in &phases {
                        let mut y = 0.0_f64;
                        for (t, &wt) in w.iter().enumerate() {
                            y += driven[i + t - 3] * wt;
                        }
                        pk = pk.max(y.abs());
                    }
                }
                tp_env[i] = pk;
            }

            let mut gain_curve = vec![1.0_f64; n];
            for i in 0..n {
                let end = (i + lookahead).min(n);
                let mut local_peak = 0.0_f64;
                for &v in &tp_env[i..end] {
                    local_peak = local_peak.max(v);
                }
                if local_peak > ceiling {
                    gain_curve[i] = ceiling / local_peak;
                }
            }
            // Smooth gain release so true-peak limiting stays transparent and click-free
            let rel = (-1.0 / (0.060 * fs)).exp();
            let mut g = 1.0_f64;
            for i in 0..n {
                if gain_curve[i] < g {
                    g = gain_curve[i];
                } else {
                    g = rel * g + (1.0 - rel) * gain_curve[i];
                    if (1.0 - g).abs() < 1.0e-15 && (1.0 - gain_curve[i]).abs() < 1.0e-15 {
                        g = 1.0;
                    }
                }
                buf[i] = flush_subnormal_f64((driven[i] * g).clamp(-ceiling, ceiling)) as f32;
            }
        }
    }
}
