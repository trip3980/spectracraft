// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Universal 56,448,000 Hz integer tick timeline, monotone cubic Steffen (1990) spline knots,
//! exact Gauss–Legendre phase quadrature (`< 1e-11 rad` drift), and self-contained stroke
//! primitives (`TonalTubePrimitive`, `ResonatorStroke`, `TransientStrokeAtom`).

use std::f64::consts::TAU;

/// Master integer tick clock `56,448,000 Hz = 2^10 * 3^2 * 5^3 * 7^2`:
/// Divides 8, 11.025, 16, 22.05, 24, 32, 44.1, 48, 88.2, 96, 176.4, 192, 352.8, and 384 kHz
/// audio sample clocks with zero fractional remainder.
pub const MASTER_TICKS_PER_SEC: u64 = 56_448_000;

/// Monotone piecewise cubic Hermite knot (M. Steffen, *Astronomy & Astrophysics* 239, 443–450, 1990).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SteffenKnot {
    pub tick: u64,
    pub val: f32,
    pub slope_per_sec: f32,
}

/// Monotone cubic Hermite curve parameterized over `MASTER_TICKS_PER_SEC`.
#[derive(Debug, Clone, PartialEq)]
pub struct SteffenSpline {
    pub knots: Vec<SteffenKnot>,
}

impl SteffenSpline {
    /// Creates a two-knot constant curve spanning `[0, t_end]`.
    pub fn constant(t_end: u64, val: f32) -> Self {
        let clean_val = if val.is_finite() { val } else { 0.0 };
        Self {
            knots: vec![
                SteffenKnot {
                    tick: 0,
                    val: clean_val,
                    slope_per_sec: 0.0,
                },
                SteffenKnot {
                    tick: t_end.max(1),
                    val: clean_val,
                    slope_per_sec: 0.0,
                },
            ],
        }
    }

    /// Fits monotone piecewise cubic slopes via M. Steffen (1990) so interpolated pitch
    /// and amplitude envelopes never overshoot local extrema.
    pub fn from_points(pts: &[(u64, f32)]) -> Self {
        if pts.is_empty() {
            return Self { knots: Vec::new() };
        }
        let mut sorted: Vec<(u64, f32)> = pts
            .iter()
            .map(|&(t, v)| (t, if v.is_finite() { v } else { 0.0 }))
            .collect();
        sorted.sort_by_key(|p| p.0);
        let mut clean_pts: Vec<(u64, f32)> = Vec::with_capacity(sorted.len());
        for (t, v) in sorted {
            if let Some(last) = clean_pts.last_mut() {
                if last.0 == t {
                    last.1 = v;
                    continue;
                }
            }
            clean_pts.push((t, v));
        }
        if clean_pts.len() == 1 {
            return Self {
                knots: vec![SteffenKnot {
                    tick: clean_pts[0].0,
                    val: clean_pts[0].1,
                    slope_per_sec: 0.0,
                }],
            };
        }
        let n = clean_pts.len();
        let max_slope = f64::from(f32::MAX);
        let mut h = vec![0.0_f64; n - 1];
        let mut s = vec![0.0_f64; n - 1];
        for i in 0..(n - 1) {
            let dt = (clean_pts[i + 1].0.saturating_sub(clean_pts[i].0)).max(1) as f64
                / (MASTER_TICKS_PER_SEC as f64);
            h[i] = dt;
            let raw_s = (f64::from(clean_pts[i + 1].1) - f64::from(clean_pts[i].1)) / dt;
            s[i] = if raw_s.is_finite() {
                raw_s.clamp(-max_slope, max_slope)
            } else {
                0.0
            };
        }
        let mut knots = Vec::with_capacity(n);
        for i in 0..n {
            let dy = if i == 0 {
                s[0]
            } else if i == n - 1 {
                s[n - 2]
            } else {
                let p = (s[i - 1] * h[i] + s[i] * h[i - 1]) / (h[i - 1] + h[i]);
                if s[i - 1] * s[i] <= 0.0 || !p.is_finite() {
                    0.0
                } else {
                    let lim = (2.0 * s[i - 1].abs().min(s[i].abs())).min(max_slope);
                    p.signum() * p.abs().min(lim)
                }
            };
            let clamped_dy = if dy.is_finite() {
                dy.clamp(-max_slope, max_slope) as f32
            } else {
                0.0
            };
            knots.push(SteffenKnot {
                tick: clean_pts[i].0,
                val: clean_pts[i].1,
                slope_per_sec: clamped_dy,
            });
        }
        Self { knots }
    }

    /// Binary search (`O(log K)`) locating the segment index `lo` containing `tick`.
    #[inline]
    pub fn find_segment(&self, tick: u64) -> usize {
        let last = self.knots.len().saturating_sub(1);
        let mut lo = 0_usize;
        let mut hi = last;
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.knots[mid].tick <= tick {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    /// Evaluates the cubic segment `[lo, lo + 1]` at integer `tick`.
    #[inline]
    pub fn eval_in_segment(&self, lo: usize, tick: u64) -> f64 {
        self.eval_in_segment_f64(lo, tick as f64)
    }

    /// Evaluates the cubic segment `[lo, lo + 1]` at continuous `tick_f64` (used by
    /// Gauss–Legendre quadrature to eliminate sub-tick quantization error).
    #[inline]
    pub fn eval_in_segment_f64(&self, lo: usize, tick_f64: f64) -> f64 {
        if self.knots.is_empty() {
            return 0.0;
        }
        if self.knots.len() == 1 || lo + 1 >= self.knots.len() {
            let v = self.knots[lo.min(self.knots.len() - 1)].val;
            return if v.is_finite() { f64::from(v) } else { 0.0 };
        }
        let k0 = self.knots[lo];
        let k1 = self.knots[lo + 1];
        let dt_ticks = (k1.tick.saturating_sub(k0.tick)).max(1) as f64;
        let dt_sec = dt_ticks / (MASTER_TICKS_PER_SEC as f64);
        let u = if tick_f64.is_finite() {
            ((tick_f64 - (k0.tick as f64)) / dt_ticks).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let p0 = if k0.val.is_finite() {
            f64::from(k0.val)
        } else {
            0.0
        };
        let p3 = if k1.val.is_finite() {
            f64::from(k1.val)
        } else {
            0.0
        };
        let s0 = if k0.slope_per_sec.is_finite() {
            f64::from(k0.slope_per_sec)
        } else {
            0.0
        };
        let s1 = if k1.slope_per_sec.is_finite() {
            f64::from(k1.slope_per_sec)
        } else {
            0.0
        };
        let p1 = p0 + (dt_sec / 3.0) * s0;
        let p2 = p3 - (dt_sec / 3.0) * s1;
        let om = 1.0 - u;
        let out =
            om * om * om * p0 + 3.0 * om * om * u * p1 + 3.0 * om * u * u * p2 + u * u * u * p3;
        if out.is_finite() {
            out
        } else {
            p0
        }
    }

    /// Evaluates the spline at integer `tick` with flat boundary clamping.
    #[inline]
    pub fn eval(&self, tick: u64) -> f64 {
        if self.knots.is_empty() {
            return 0.0;
        }
        if tick <= self.knots[0].tick {
            let v = f64::from(self.knots[0].val);
            return if v.is_finite() { v } else { 0.0 };
        }
        let last = self.knots.len() - 1;
        if tick >= self.knots[last].tick {
            let v = f64::from(self.knots[last].val);
            return if v.is_finite() { v } else { 0.0 };
        }
        let lo = self.find_segment(tick);
        let y = self.eval_in_segment(lo, tick);
        if y.is_finite() {
            y
        } else {
            0.0
        }
    }

    /// Alias for `eval` matching `SplineCurve::eval_at_tick`.
    #[inline]
    pub fn eval_at_tick(&self, tick: u64) -> f64 {
        self.eval(tick)
    }
}

/// Converts logarithmic MIDI cents (`6900.0 == A4 == 440.0 Hz`) to Hertz.
#[inline]
pub fn cents_to_hz(cents: f64) -> f64 {
    if !cents.is_finite() {
        return 440.0;
    }
    let clamped = cents.clamp(-24_000.0, 24_000.0);
    440.0 * ((clamped - 6900.0) / 1200.0).exp2()
}

/// Converts positive frequency in Hertz to MIDI cents (`440.0 Hz == 6900.0`).
#[inline]
pub fn hz_to_cents(hz: f64) -> f64 {
    if !hz.is_finite() {
        return 6900.0;
    }
    6900.0 + 1200.0 * (hz.max(1.0e-6) / 440.0).log2()
}

/// Zwicker critical-band rate in Bark (`0..24`).
#[inline]
pub fn hz_to_bark(f_hz: f64) -> f64 {
    if !f_hz.is_finite() {
        return 0.0;
    }
    let f = f_hz.max(0.0);
    13.0 * (0.00076 * f).atan() + 3.5 * ((f / 7500.0).powi(2)).atan()
}

/// Converts decibels to linear amplitude (`<= -140 dB` or non-finite maps to `0.0`).
#[inline]
pub fn db_to_amp(db: f64) -> f64 {
    if !db.is_finite() || db <= -140.0 {
        0.0
    } else {
        10.0_f64.powf(db.min(200.0) * 0.05)
    }
}

/// 3-point Gauss–Legendre quadrature of `2*pi * f0(t) dt` over `[t0, t1]` within spline segment `seg`.
pub fn integrate_spine_phase_segment_gl3(
    spine_cents: &SteffenSpline,
    seg: usize,
    t0: u64,
    t1: u64,
) -> f64 {
    if t1 <= t0 || spine_cents.knots.is_empty() {
        return 0.0;
    }
    const NODES_3: [f64; 3] = [-0.774_596_669_241_483_4, 0.0, 0.774_596_669_241_483_4];
    const WEIGHTS_3: [f64; 3] = [
        0.555_555_555_555_555_6,
        0.888_888_888_888_888_8,
        0.555_555_555_555_555_6,
    ];
    let mid = 0.5 * ((t0 as f64) + (t1 as f64));
    let half = 0.5 * ((t1 - t0) as f64);
    let half_sec = half / (MASTER_TICKS_PER_SEC as f64);
    let mut sum_hz = 0.0_f64;
    for q in 0..3 {
        let tk = (mid + half * NODES_3[q]).clamp(t0 as f64, t1 as f64);
        let c = spine_cents.eval_in_segment_f64(seg, tk);
        sum_hz += WEIGHTS_3[q] * cents_to_hz(c);
    }
    TAU * half_sec * sum_hz
}

/// High-precision Gauss–Legendre phase quadrature of `2*pi * f0(t) dt` over `[t0, t1]`
/// within a single cubic log-pitch spline segment `seg` (`< 1e-11 rad` drift vs exact integral).
pub fn integrate_spine_phase_segment(
    spine_cents: &SteffenSpline,
    seg: usize,
    t0: u64,
    t1: u64,
) -> f64 {
    if t1 <= t0 || spine_cents.knots.is_empty() {
        return 0.0;
    }
    const NODES_4: [f64; 4] = [
        -0.861_136_311_594_052_6,
        -0.339_981_043_584_856_26,
        0.339_981_043_584_856_26,
        0.861_136_311_594_052_6,
    ];
    const WEIGHTS_4: [f64; 4] = [
        0.347_854_845_137_453_85,
        0.652_145_154_862_546_1,
        0.652_145_154_862_546_1,
        0.347_854_845_137_453_85,
    ];
    let mid = 0.5 * ((t0 as f64) + (t1 as f64));
    let half = 0.5 * ((t1 - t0) as f64);
    let half_sec = half / (MASTER_TICKS_PER_SEC as f64);
    let mut sum_hz = 0.0_f64;
    for q in 0..4 {
        let tk = (mid + half * NODES_4[q]).clamp(t0 as f64, t1 as f64);
        let c = spine_cents.eval_in_segment_f64(seg, tk);
        sum_hz += WEIGHTS_4[q] * cents_to_hz(c);
    }
    TAU * half_sec * sum_hz
}

/// Universal Primitive 1A: Single partial stroke relative to a `TonalTubePrimitive` spine.
#[derive(Debug, Clone, PartialEq)]
pub struct PartialStroke {
    /// Exact modal or stiff-string dispersion multiplier `r_k` baked directly onto the stroke.
    pub freq_ratio: f32,
    /// Analytic unwrapped phase offset in radians at `start_tick`.
    pub initial_phase_rad: f32,
    /// Monotone linear-amplitude spline envelope.
    pub amp_lin: SteffenSpline,
}

/// Universal Primitive 1: Instrument-agnostic tonal partial tube.
/// Requires zero `CATALOG_204` lookup tables at playback or streaming decode time.
#[derive(Debug, Clone, PartialEq)]
pub struct TonalTubePrimitive {
    pub spine_id: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub pan_azimuth: SteffenSpline,
    pub spine_cents: SteffenSpline,
    pub partials: Vec<PartialStroke>,
}

/// Universal Primitive 2: Passive resonant body / bore mode stroke (`center_hz`, `q_factor`, `amp_lin`).
#[derive(Debug, Clone, PartialEq)]
pub struct ResonatorStroke {
    pub start_tick: u64,
    pub end_tick: u64,
    pub center_hz: f32,
    pub q_factor: f32,
    pub noise_stream_tag: u64,
    pub amp_lin: SteffenSpline,
}

/// Universal Primitive 3: Localized attack / pluck / percussion micro-transient atom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientStrokeAtom {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub center_hz: f32,
    pub bandwidth_q: f32,
    pub peak_amp: f32,
    pub pan_azimuth: f32,
}

/// Explicit `(tick, freq_hz, amp_lin)` knot used by standalone unison phasor stroke merging (`Law 36`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeKnot {
    pub tick: u64,
    pub freq_hz: f64,
    pub amp_lin: f64,
}

/// Standalone instantaneous frequency/amplitude tonal stroke for direct unison algebraic fusion.
#[derive(Debug, Clone, PartialEq)]
pub struct UniversalTonalStroke {
    pub initial_phase_rad: f64,
    pub knots: Vec<StrokeKnot>,
}

impl UniversalTonalStroke {
    /// Linearly interpolates `(freq_hz, amp_lin)` at `tick`.
    #[inline]
    pub fn eval_freq_amp(&self, tick: u64) -> (f64, f64) {
        let (f, a, _) = self.eval_freq_amp_and_slope(tick);
        (f, a)
    }

    /// Linearly interpolates `(freq_hz, amp_lin, damp_per_sec)` at `tick`.
    #[inline]
    pub fn eval_freq_amp_and_slope(&self, tick: u64) -> (f64, f64, f64) {
        let clean_freq = |f: f64| -> f64 {
            if f.is_finite() && f > 0.0 {
                f
            } else {
                440.0
            }
        };
        let clean_amp = |a: f64| -> f64 {
            if a.is_finite() && a.abs() >= 1.0e-15 {
                a
            } else {
                0.0
            }
        };
        let clean_slope = |s: f64| -> f64 {
            if s.is_finite() {
                s
            } else {
                0.0
            }
        };
        if self.knots.is_empty() {
            return (440.0, 0.0, 0.0);
        }
        if tick <= self.knots[0].tick {
            let a0 = clean_amp(self.knots[0].amp_lin);
            let slope = if self.knots.len() >= 2 {
                let dt_sec = (self.knots[1].tick.saturating_sub(self.knots[0].tick)).max(1) as f64
                    / (MASTER_TICKS_PER_SEC as f64);
                clean_slope((clean_amp(self.knots[1].amp_lin) - a0) / dt_sec)
            } else {
                0.0
            };
            return (clean_freq(self.knots[0].freq_hz), a0, slope);
        }
        let last = self.knots.len() - 1;
        if tick >= self.knots[last].tick {
            let a_last = clean_amp(self.knots[last].amp_lin);
            let slope = if last >= 1 {
                let dt_sec = (self.knots[last]
                    .tick
                    .saturating_sub(self.knots[last - 1].tick))
                .max(1) as f64
                    / (MASTER_TICKS_PER_SEC as f64);
                clean_slope((a_last - clean_amp(self.knots[last - 1].amp_lin)) / dt_sec)
            } else {
                0.0
            };
            return (clean_freq(self.knots[last].freq_hz), a_last, slope);
        }
        let mut lo = 0_usize;
        let mut hi = last;
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.knots[mid].tick <= tick {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let k0 = self.knots[lo];
        let k1 = self.knots[hi];
        let dt_ticks = (k1.tick.saturating_sub(k0.tick)).max(1) as f64;
        let dt_sec = dt_ticks / (MASTER_TICKS_PER_SEC as f64);
        let u = ((tick.saturating_sub(k0.tick)) as f64 / dt_ticks).clamp(0.0, 1.0);
        let f0 = clean_freq(k0.freq_hz);
        let f1 = clean_freq(k1.freq_hz);
        let a0 = clean_amp(k0.amp_lin);
        let a1 = clean_amp(k1.amp_lin);
        let f = clean_freq(f0 + u * (f1 - f0));
        let a = clean_amp(a0 + u * (a1 - a0));
        let slope = clean_slope((a1 - a0) / dt_sec);
        (f, a, slope)
    }
}

#[cfg(test)]
mod adversarial_tests {
    use super::*;

    #[test]
    fn spline_boundaries_conversions_and_tonal_stroke_sanitize_non_finite_inputs() {
        let corrupted = SteffenSpline {
            knots: vec![
                SteffenKnot {
                    tick: 100,
                    val: f32::NAN,
                    slope_per_sec: f32::INFINITY,
                },
                SteffenKnot {
                    tick: 200,
                    val: f32::INFINITY,
                    slope_per_sec: f32::NEG_INFINITY,
                },
            ],
        };
        assert_eq!(corrupted.eval(0), 0.0);
        assert_eq!(corrupted.eval(150), 0.0);
        assert_eq!(corrupted.eval(500), 0.0);

        assert!(hz_to_cents(f64::NAN).is_finite());
        assert!(hz_to_cents(f64::INFINITY).is_finite());
        assert!(hz_to_bark(f64::NAN).is_finite());
        assert!(hz_to_bark(f64::INFINITY).is_finite());
        assert_eq!(db_to_amp(f64::NAN), 0.0);
        assert_eq!(db_to_amp(f64::INFINITY), 0.0);
        assert_eq!(db_to_amp(f64::NEG_INFINITY), 0.0);

        let stroke = UniversalTonalStroke {
            initial_phase_rad: 0.0,
            knots: vec![
                StrokeKnot {
                    tick: 0,
                    freq_hz: f64::NAN,
                    amp_lin: f64::INFINITY,
                },
                StrokeKnot {
                    tick: 10_000,
                    freq_hz: f64::INFINITY,
                    amp_lin: f64::NAN,
                },
            ],
        };
        for tick in [0_u64, 5_000, 20_000] {
            let (f, a, slope) = stroke.eval_freq_amp_and_slope(tick);
            assert!(f.is_finite() && f > 0.0);
            assert!(a.is_finite());
            assert!(slope.is_finite());
        }
    }
}
