// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Time-monotonic cubic Bezier curves and Base-Spine + Micro-Residual pitch/harmonic/bloom/tail-heal
//! decomposition backed directly by upstream `storytold/craft-libs` (`craft-geom`, `craft-pathops`,
//! and `craft-ease`).
//!
//! Uses `craft_geom::{Anchor, AnchorKind, CubicBez, Point, Vec2}` as the canonical vector anchor and
//! cubic Bezier geometry types, `craft_pathops::fit_cubics_through` for macro pitch-spine fitting,
//! and `craft_ease::{CustomEase, EasePoint}` for normalized monotonic curve envelopes while keeping
//! `y(t)` strictly single-valued across arbitrary output sample rates (including 96 kHz / 32-bit float).

use craft_ease::{CustomEase, EasePoint, Vec2 as EaseVec2, MAX_EASE_POINTS, MAX_EASE_Y};
use craft_geom::{Anchor, AnchorKind, CubicBez, Point, Vec2};
use craft_pathops::fit_cubics_through;
use serde::{Deserialize, Serialize};

/// `(start_p0, end_to_p3, control_a_p1, control_b_p2)` tuple pre-ordered for Zed GPUI
/// `PathBuilder::cubic_bezier_to(to, control_a, control_b)`.
pub type GpuiCubicSegment = ([f64; 2], [f64; 2], [f64; 2], [f64; 2]);

/// Handle tangency behavior matching upstream `craft_geom::AnchorKind`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BezierAnchorKind {
    #[default]
    Corner,
    Smooth,
}

impl From<AnchorKind> for BezierAnchorKind {
    fn from(kind: AnchorKind) -> Self {
        match kind {
            AnchorKind::Corner => Self::Corner,
            AnchorKind::Smooth => Self::Smooth,
        }
    }
}

impl From<BezierAnchorKind> for AnchorKind {
    fn from(kind: BezierAnchorKind) -> Self {
        match kind {
            BezierAnchorKind::Corner => Self::Corner,
            BezierAnchorKind::Smooth => Self::Smooth,
        }
    }
}

/// Editable 2D vector audio anchor storing `[time_s, value]` plus incoming and outgoing handles,
/// interconverting losslessly with `craft_geom::Anchor`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BezierAnchor2D {
    pub time_s: f64,
    pub value: f64,
    pub handle_in: [f64; 2],
    pub handle_out: [f64; 2],
    #[serde(default)]
    pub kind: BezierAnchorKind,
}

impl BezierAnchor2D {
    /// Converts this vector audio anchor into an upstream `craft_geom::Anchor`.
    pub fn to_craft_anchor(self) -> Anchor {
        Anchor {
            p: Point::new(self.time_s, self.value),
            h_in: Point::new(self.handle_in[0], self.handle_in[1]),
            h_out: Point::new(self.handle_out[0], self.handle_out[1]),
            kind: self.kind.into(),
        }
    }

    /// Constructs a vector audio anchor from an upstream `craft_geom::Anchor`.
    pub fn from_craft_anchor(anchor: Anchor) -> Self {
        Self {
            time_s: anchor.p.x,
            value: anchor.p.y,
            handle_in: [anchor.h_in.x, anchor.h_in.y],
            handle_out: [anchor.h_out.x, anchor.h_out.y],
            kind: anchor.kind.into(),
        }
    }
}

/// Strictly time-monotonic piecewise cubic Bezier spline over `[t_start, t_end]` backed by
/// `craft-geom` cubics, `craft-pathops::fit_cubics_through` fitting, and `craft-ease` envelopes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MonotoneBezierCurve {
    pub anchors: Vec<BezierAnchor2D>,
}

impl MonotoneBezierCurve {
    /// Builds an overshoot-free, time-monotonic cubic Bezier spline through `(time_s, value)`
    /// keyframes using Fritsch-Butland weighted-harmonic tangents and Fritsch-Carlson clamping.
    pub fn from_keyframes(raw_points: &[(f64, f64)]) -> Option<Self> {
        let mut pts: Vec<(f64, f64)> = raw_points
            .iter()
            .copied()
            .filter(|(t, y)| t.is_finite() && *t >= 0.0 && y.is_finite())
            .collect();
        pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        pts.dedup_by(|b, a| (b.0 - a.0).abs() < 1.0e-7);
        let n = pts.len();
        if !(2..=256).contains(&n) {
            return None;
        }

        let mut h = Vec::with_capacity(n - 1);
        let mut delta = Vec::with_capacity(n - 1);
        for pair in pts.windows(2) {
            let dt = (pair[1].0 - pair[0].0).max(1.0e-7);
            let d = (pair[1].1 - pair[0].1) / dt;
            if !d.is_finite() {
                return None;
            }
            h.push(dt);
            delta.push(d);
        }

        let mut slopes = vec![0.0_f64; n];
        if n == 2 {
            slopes[0] = delta[0];
            slopes[1] = delta[0];
        } else {
            slopes[0] = endpoint_slope(h[0], h[1], delta[0], delta[1]);
            for k in 1..(n - 1) {
                let d_prev = delta[k - 1];
                let d_curr = delta[k];
                if d_prev * d_curr > 0.0 {
                    let w1 = 2.0 * h[k] + h[k - 1];
                    let w2 = h[k] + 2.0 * h[k - 1];
                    slopes[k] = (w1 + w2) / (w1 / d_prev + w2 / d_curr);
                } else {
                    slopes[k] = 0.0;
                }
            }
            slopes[n - 1] = endpoint_slope(h[n - 2], h[n - 3], delta[n - 2], delta[n - 3]);

            for k in 0..(n - 1) {
                let dk = delta[k];
                if dk.abs() <= 1.0e-12 {
                    slopes[k] = 0.0;
                    slopes[k + 1] = 0.0;
                } else {
                    let alpha = slopes[k] / dk;
                    let beta = slopes[k + 1] / dk;
                    let hyp = alpha.hypot(beta);
                    if !hyp.is_finite() {
                        return None;
                    }
                    if hyp > 3.0 {
                        let tau = 3.0 / hyp;
                        slopes[k] = tau * alpha * dk;
                        slopes[k + 1] = tau * beta * dk;
                    }
                }
            }
        }

        let mut anchors = Vec::with_capacity(n);
        for (idx, &(t, y)) in pts.iter().enumerate() {
            let m = slopes[idx];
            if !m.is_finite() {
                return None;
            }
            let h_in = if idx == 0 {
                Point::new(t, y)
            } else {
                let dt_prev = h[idx - 1] / 3.0;
                Point::new(t - dt_prev, y - m * dt_prev)
            };
            let h_out = if idx + 1 == n {
                Point::new(t, y)
            } else {
                let dt_next = h[idx] / 3.0;
                Point::new(t + dt_next, y + m * dt_next)
            };
            if !h_in.x.is_finite()
                || !h_in.y.is_finite()
                || !h_out.x.is_finite()
                || !h_out.y.is_finite()
            {
                return None;
            }
            let craft_anchor = Anchor {
                p: Point::new(t, y),
                h_in,
                h_out,
                kind: AnchorKind::Smooth,
            };
            anchors.push(BezierAnchor2D::from_craft_anchor(craft_anchor));
        }
        Some(Self { anchors })
    }

    /// Fits raw `(time_s, value)` points using upstream `craft_pathops::fit_cubics_through` and
    /// clamps horizontal handle abscissas to preserve single-valued time monotonicity.
    pub fn from_fit_cubics(raw_points: &[(f64, f64)], tol: f64) -> Option<Self> {
        let mut pts: Vec<Point> = raw_points
            .iter()
            .copied()
            .filter(|(t, y)| t.is_finite() && *t >= 0.0 && y.is_finite())
            .map(|(t, y)| Point::new(t, y))
            .collect();
        pts.sort_by(|a, b| a.x.total_cmp(&b.x));
        pts.dedup_by(|b, a| (b.x - a.x).abs() < 1.0e-7);
        if !(2..=256).contains(&pts.len()) {
            return None;
        }
        let first = pts[0];
        let second = pts[1];
        let prev_last = pts[pts.len() - 2];
        let last = pts[pts.len() - 1];
        let raw_t0 = Vec2::new(second.x - first.x, second.y - first.y);
        let raw_t1 = Vec2::new(last.x - prev_last.x, last.y - prev_last.y);
        let len0 = raw_t0.length();
        let t0 = if raw_t0.x.is_finite() && raw_t0.y.is_finite() && len0 > 1.0e-9 {
            raw_t0 / len0
        } else {
            Vec2::new(1.0, 0.0)
        };
        let len1 = raw_t1.length();
        let t1 = if raw_t1.x.is_finite() && raw_t1.y.is_finite() && len1 > 1.0e-9 {
            raw_t1 / len1
        } else {
            Vec2::new(1.0, 0.0)
        };
        let safe_tol = if tol.is_finite() {
            tol.max(1.0e-6)
        } else {
            0.25
        };
        let cubics = fit_cubics_through(&pts, t0, t1, safe_tol);
        if cubics.is_empty() || cubics.len() + 1 > 256 {
            return Self::from_keyframes(raw_points);
        }

        // Reject degenerate non-ascending fits cleanly by falling back to monotone keyframes.
        let mut anchors: Vec<BezierAnchor2D> = Vec::with_capacity(cubics.len() + 1);
        for (idx, seg) in cubics.iter().enumerate() {
            if !seg.p0.x.is_finite()
                || !seg.p0.y.is_finite()
                || !seg.p3.x.is_finite()
                || !seg.p3.y.is_finite()
                || seg.p3.x <= seg.p0.x + 1.0e-7
            {
                return Self::from_keyframes(raw_points);
            }
            let c1_x = seg.p1.x.clamp(seg.p0.x, seg.p3.x);
            let c2_x = seg.p2.x.clamp(seg.p0.x, seg.p3.x);
            let c1_y = if seg.p1.y.is_finite() {
                seg.p1.y
            } else {
                seg.p0.y
            };
            let c2_y = if seg.p2.y.is_finite() {
                seg.p2.y
            } else {
                seg.p3.y
            };
            if idx == 0 {
                anchors.push(BezierAnchor2D {
                    time_s: seg.p0.x,
                    value: seg.p0.y,
                    handle_in: [seg.p0.x, seg.p0.y],
                    handle_out: [c1_x, c1_y],
                    kind: BezierAnchorKind::Smooth,
                });
            } else if let Some(prev) = anchors.last_mut() {
                prev.handle_out = [c1_x, c1_y];
            }
            anchors.push(BezierAnchor2D {
                time_s: seg.p3.x,
                value: seg.p3.y,
                handle_in: [c2_x, c2_y],
                handle_out: [seg.p3.x, seg.p3.y],
                kind: BezierAnchorKind::Smooth,
            });
        }
        let fitted = Self { anchors };
        if fitted.validate().is_ok() {
            Some(fitted)
        } else {
            Self::from_keyframes(raw_points)
        }
    }

    /// Validates finite coordinates, strictly ascending anchor times, and non-looping handles.
    pub fn validate(&self) -> std::result::Result<(), String> {
        if self.anchors.len() < 2 {
            return Err("MonotoneBezierCurve requires at least 2 anchors".into());
        }
        if self.anchors.len() > 256 {
            return Err("MonotoneBezierCurve exceeds 256 anchors per note".into());
        }
        for (idx, a) in self.anchors.iter().enumerate() {
            let ca = a.to_craft_anchor();
            if !ca.p.x.is_finite()
                || ca.p.x < 0.0
                || !ca.p.y.is_finite()
                || !ca.h_in.x.is_finite()
                || !ca.h_in.y.is_finite()
                || !ca.h_out.x.is_finite()
                || !ca.h_out.y.is_finite()
            {
                return Err(format!("Invalid coordinate on Bezier anchor {idx}"));
            }
            if idx > 0 {
                let prev = self.anchors[idx - 1].to_craft_anchor();
                if ca.p.x <= prev.p.x + 1.0e-7 {
                    return Err("Bezier anchor timestamps must increase strictly".into());
                }
                if prev.h_out.x < prev.p.x - 1.0e-7
                    || ca.h_in.x > ca.p.x + 1.0e-7
                    || prev.h_out.x > ca.p.x + 1.0e-7
                    || ca.h_in.x < prev.p.x - 1.0e-7
                {
                    return Err("Bezier control handle loops outside segment time span".into());
                }
            }
        }
        Ok(())
    }

    /// Closed-form `O(log K)` evaluation at arbitrary continuous `time_s` (clamped at endpoints).
    #[inline]
    pub fn eval_at(&self, time_s: f64) -> f64 {
        let Some(first) = self.anchors.first() else {
            return 0.0;
        };
        let Some(last) = self.anchors.last() else {
            return first.value;
        };
        let finite_or = |v: f64, fallback: f64| if v.is_finite() { v } else { fallback };
        if !time_s.is_finite() || time_s <= first.time_s || self.anchors.len() == 1 {
            return finite_or(first.value, 0.0);
        }
        if time_s >= last.time_s {
            return finite_or(last.value, 0.0);
        }
        let seg_idx = self
            .anchors
            .partition_point(|a| a.time_s <= time_s)
            .saturating_sub(1)
            .min(self.anchors.len() - 2);
        let a0 = self.anchors[seg_idx].to_craft_anchor();
        let a1 = self.anchors[seg_idx + 1].to_craft_anchor();
        let x0 = finite_or(a0.p.x, 0.0);
        let x3 = finite_or(a1.p.x, x0 + 1.0e-9).max(x0 + 1.0e-9);
        let dt = (x3 - x0).max(1.0e-9);
        let x1 = finite_or(a0.h_out.x, x0).clamp(x0, x3);
        let x2 = finite_or(a1.h_in.x, x3).clamp(x0, x3);
        let u = if (x1 - (x0 + dt / 3.0)).abs() > 1.0e-7 || (x2 - (x3 - dt / 3.0)).abs() > 1.0e-7 {
            solve_monotonic_cubic_u_for_x(x0, x1, x2, x3, time_s.clamp(x0, x3))
        } else {
            ((time_s - x0) / dt).clamp(0.0, 1.0)
        };
        let y0 = finite_or(a0.p.y, 0.0);
        let y3 = finite_or(a1.p.y, y0);
        let y1 = finite_or(a0.h_out.y, y0);
        let y2 = finite_or(a1.h_in.y, y3);
        let out = eval_cubic_bernstein(y0, y1, y2, y3, u);
        if out.is_finite() {
            out
        } else {
            y0
        }
    }

    /// Emits upstream `craft_geom::CubicBez` segments (`p0, p1, p2, p3`).
    pub fn to_craft_cubic_segments(&self) -> Vec<CubicBez> {
        if self.anchors.len() < 2 {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(self.anchors.len() - 1);
        for pair in self.anchors.windows(2) {
            let a0 = pair[0].to_craft_anchor();
            let a1 = pair[1].to_craft_anchor();
            out.push(CubicBez::new(a0.p, a0.h_out, a1.h_in, a1.p));
        }
        out
    }

    /// Emits `(start_p0, end_to_p3, control_a_p1, control_b_p2)` tuples pre-ordered for Zed GPUI
    /// `PathBuilder::cubic_bezier_to(to, control_a, control_b)` (endpoint `to` first).
    pub fn gpui_cubic_segments(&self) -> Vec<GpuiCubicSegment> {
        self.to_craft_cubic_segments()
            .into_iter()
            .map(|c| {
                (
                    [c.p0.x, c.p0.y],
                    [c.p3.x, c.p3.y],
                    [c.p1.x, c.p1.y],
                    [c.p2.x, c.p2.y],
                )
            })
            .collect()
    }

    /// Exports a normalized `[0, 1]` envelope representation as upstream `craft_ease::CustomEase`
    /// when anchor count fits `MAX_EASE_POINTS` and endpoints differ.
    pub fn to_custom_ease(&self) -> Option<CustomEase> {
        if self.anchors.len() < 2 || self.anchors.len() > MAX_EASE_POINTS {
            return None;
        }
        let first = self.anchors.first()?;
        let last = self.anchors.last()?;
        let dt = last.time_s - first.time_s;
        let dy = last.value - first.value;
        if !dt.is_finite() || dt <= 1.0e-7 || !dy.is_finite() || dy.abs() <= 1.0e-7 {
            return None;
        }
        let n = self.anchors.len();
        let mut pts = Vec::with_capacity(n);
        for (idx, a) in self.anchors.iter().enumerate() {
            let nx = ((a.time_s - first.time_s) / dt).clamp(0.0, 1.0);
            let ny = ((a.value - first.value) / dy).clamp(-MAX_EASE_Y, MAX_EASE_Y);
            let h_in = if idx == 0 {
                EaseVec2::new(0.0, 0.0)
            } else {
                EaseVec2::new(
                    ((a.handle_in[0] - a.time_s) / dt).clamp(-1.0, 0.0),
                    ((a.handle_in[1] - a.value) / dy).clamp(-MAX_EASE_Y, MAX_EASE_Y),
                )
            };
            let out = if idx + 1 == n {
                EaseVec2::new(0.0, 0.0)
            } else {
                EaseVec2::new(
                    ((a.handle_out[0] - a.time_s) / dt).clamp(0.0, 1.0),
                    ((a.handle_out[1] - a.value) / dy).clamp(-MAX_EASE_Y, MAX_EASE_Y),
                )
            };
            pts.push(EasePoint {
                at: EaseVec2::new(nx, ny),
                h_in,
                out,
                smooth: a.kind == BezierAnchorKind::Smooth,
            });
        }
        CustomEase::try_new(pts).ok()
    }
}

#[inline]
fn eval_cubic_bernstein(c0: f64, c1: f64, c2: f64, c3: f64, u: f64) -> f64 {
    let om = 1.0 - u;
    om * om * om * c0 + 3.0 * om * om * u * c1 + 3.0 * om * u * u * c2 + u * u * u * c3
}

/// Solves monotonic cubic `x(u) = (1-u)^3 x0 + 3(1-u)^2 u x1 + 3(1-u) u^2 x2 + u^3 x3 = target_x`
/// on `u in [0, 1]` using bounded Newton-bisection so 96 kHz DSP evaluation matches GPUI Bezier
/// rendering even when control handles are asymmetric or fitted via `fit_cubics_through`.
#[inline]
fn solve_monotonic_cubic_u_for_x(x0: f64, x1: f64, x2: f64, x3: f64, target_x: f64) -> f64 {
    let dt = (x3 - x0).max(1.0e-9);
    if target_x <= x0 {
        return 0.0;
    }
    if target_x >= x3 {
        return 1.0;
    }
    let tol_x = 1.0e-13 * dt.max(1.0);
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let mut u = ((target_x - x0) / dt).clamp(0.0, 1.0);
    for step in 0..24 {
        let x_u = eval_cubic_bernstein(x0, x1, x2, x3, u);
        let fx = x_u - target_x;
        if fx.abs() <= tol_x || (hi - lo) <= 1.0e-13 {
            break;
        }
        if fx < 0.0 {
            lo = u;
        } else {
            hi = u;
        }
        let om = 1.0 - u;
        let dx = 3.0 * (om * om * (x1 - x0) + 2.0 * om * u * (x2 - x1) + u * u * (x3 - x2));
        // Take Newton step when derivative is well-conditioned and stays strictly inside (lo, hi),
        // periodically bisecting on degenerate zero-slope cusps to guarantee superlinear bracket collapse.
        if (step < 8 || step % 2 == 0) && dx > 1.0e-12 * dt {
            let cand = u - fx / dx;
            if cand > lo && cand < hi {
                u = cand;
                continue;
            }
        }
        u = 0.5 * (lo + hi);
    }
    u.clamp(0.0, 1.0)
}

#[inline]
fn endpoint_slope(h0: f64, h1: f64, d0: f64, d1: f64) -> f64 {
    let raw = ((2.0 * h0 + h1) * d0 - h0 * d1) / (h0 + h1).max(1.0e-9);
    if raw * d0 <= 0.0 {
        0.0
    } else if d0 * d1 <= 0.0 && raw.abs() > 3.0 * d0.abs() {
        3.0 * d0
    } else {
        raw
    }
}

/// Melodyne / Synthesizer-V pitch decomposition separating a clean 3-to-8 anchor Bezier macro
/// spine (fitted via `craft_pathops::fit_cubics_through`) from the performer's frame-rate
/// micro-vibrato and bow/breath residual in cents.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PitchSpineDecomposition {
    pub note_start_s: f64,
    pub hop_s: f64,
    pub spine_hz: MonotoneBezierCurve,
    pub micro_residual_cents: Vec<f64>,
}

impl PitchSpineDecomposition {
    /// Evaluates `f0(t) = spine_hz(t) * 2^(vibrato_scale * residual_cents(t) / 1200)` at any rate.
    #[inline]
    pub fn eval_pitch_hz(&self, time_s: f64, vibrato_scale: f64) -> f64 {
        let base_hz = self.spine_hz.eval_at(time_s).max(20.0);
        if !time_s.is_finite()
            || !vibrato_scale.is_finite()
            || self.micro_residual_cents.is_empty()
            || vibrato_scale.abs() <= 1.0e-9
        {
            return base_hz;
        }
        let pos = ((time_s - self.note_start_s) / self.hop_s.max(1.0e-6)).max(0.0);
        let i0 = (pos.floor() as usize).min(self.micro_residual_cents.len() - 1);
        let i1 = (i0 + 1).min(self.micro_residual_cents.len() - 1);
        let frac = (pos - (i0 as f64)).clamp(0.0, 1.0);
        let res_cents =
            (1.0 - frac) * self.micro_residual_cents[i0] + frac * self.micro_residual_cents[i1];
        if !res_cents.is_finite() {
            return base_hz;
        }
        let v_scale = vibrato_scale.clamp(-1.0, 2.0);
        let scaled_cents = (v_scale * res_cents).clamp(-2400.0, 2400.0);
        let out = base_hz * 2.0_f64.powf(scaled_cents / 1200.0);
        if out.is_finite() {
            out
        } else {
            base_hz
        }
    }

    /// Evaluates Law-26 scale-separated time-elastic pitch `f0(t')` under horizontal note stretch
    /// `horizontal_stretch_ratio`: the macro Bezier pitch spine stretches horizontally with the
    /// note (`tau = note_start_s + (t' - note_start_s) / stretch`), while physiological vibrato
    /// (`micro_residual_cents`) advances at unwarped 1.0x wall-clock rate `t'` with phase-locked
    /// autocorrelation period continuation when `stretch > 1.0`.
    pub fn eval_time_elastic_pitch_hz(
        &self,
        wall_time_s: f64,
        horizontal_stretch_ratio: f64,
        vibrato_scale: f64,
    ) -> f64 {
        let safe_stretch = if horizontal_stretch_ratio.is_finite() {
            horizontal_stretch_ratio.clamp(0.125, 8.0)
        } else {
            1.0
        };
        if !wall_time_s.is_finite() {
            return self.spine_hz.eval_at(self.note_start_s).max(20.0);
        }
        let dt_wall = (wall_time_s - self.note_start_s).max(0.0);
        let warped_spine_time_s = self.note_start_s + dt_wall / safe_stretch;
        let base_hz = self.spine_hz.eval_at(warped_spine_time_s).max(20.0);

        let n = self.micro_residual_cents.len();
        if !vibrato_scale.is_finite() || n < 2 || vibrato_scale.abs() <= 1.0e-9 {
            return base_hz;
        }

        let hop = self.hop_s.max(1.0e-6);
        let raw_pos = dt_wall / hop;
        let max_pos = (n - 1) as f64;
        let edge_trim = if n > 32 { (n / 10).min(12) } else { 0 };
        let wrap_hi = ((n - 1).saturating_sub(edge_trim) as f64).max(1.0);
        let pos = if raw_pos <= wrap_hi {
            raw_pos
        } else {
            let period_hops = self.estimate_vibrato_period_hops(edge_trim);
            let cycles_back = ((raw_pos - wrap_hi) / period_hops).ceil().max(1.0);
            let wrapped = raw_pos - cycles_back * period_hops;
            if wrapped >= 0.0 && wrapped <= max_pos {
                wrapped
            } else {
                raw_pos.rem_euclid(max_pos.max(1.0))
            }
        };

        let i0 = (pos.floor() as usize).min(n - 1);
        let i1 = (i0 + 1).min(n - 1);
        let frac = (pos - (i0 as f64)).clamp(0.0, 1.0);
        let res_cents =
            (1.0 - frac) * self.micro_residual_cents[i0] + frac * self.micro_residual_cents[i1];
        if !res_cents.is_finite() {
            return base_hz;
        }
        let v_scale = vibrato_scale.clamp(-1.0, 2.0);
        let scaled_cents = (v_scale * res_cents).clamp(-2400.0, 2400.0);
        let out = base_hz * 2.0_f64.powf(scaled_cents / 1200.0);
        if out.is_finite() {
            out
        } else {
            base_hz
        }
    }

    fn estimate_vibrato_period_hops(&self, edge_trim: usize) -> f64 {
        let n = self.micro_residual_cents.len();
        let max_pos = (n.saturating_sub(1) as f64).max(1.0);
        let slice_end = n.saturating_sub(edge_trim);
        let interior = if slice_end > edge_trim + 16 {
            &self.micro_residual_cents[edge_trim..slice_end]
        } else {
            &self.micro_residual_cents[..]
        };
        let m = interior.len();
        let hop = self.hop_s.max(1.0e-6);
        if m < 12 || (m as f64) * hop < 0.20 {
            return max_pos;
        }

        let mut sum = 0.0_f64;
        let mut cnt = 0_usize;
        for &v in interior {
            if v.is_finite() {
                sum += v;
                cnt += 1;
            }
        }
        let mean = if cnt > 0 { sum / (cnt as f64) } else { 0.0 };

        // Hann-windowed quadrature sweep across physiological vibrato band [3.6..8.8 Hz] (0.10 Hz grid).
        let num_grid = 53_usize;
        let f_lo = 3.6_f64;
        let df = 0.10_f64;
        let mut mags = [0.0_f64; 53];
        let mut best_k = 0_usize;
        let mut best_mag = 0.0_f64;
        let denom_w = ((m - 1).max(1)) as f64;

        for (k, slot) in mags.iter_mut().enumerate().take(num_grid) {
            let f_hz = f_lo + (k as f64) * df;
            let omega_hop = std::f64::consts::TAU * f_hz * hop;
            let mut re = 0.0_f64;
            let mut im = 0.0_f64;
            for (i, &raw_v) in interior.iter().enumerate() {
                let v = if raw_v.is_finite() { raw_v - mean } else { 0.0 };
                let w = 0.5 * (1.0 - (std::f64::consts::TAU * (i as f64) / denom_w).cos());
                let ang = omega_hop * (i as f64);
                re += v * w * ang.cos();
                im += v * w * ang.sin();
            }
            let mag = re.hypot(im);
            *slot = mag;
            if mag > best_mag {
                best_mag = mag;
                best_k = k;
            }
        }

        if best_mag <= 1.0e-6 {
            return max_pos;
        }
        let delta = if best_k > 0 && best_k + 1 < num_grid {
            let y0 = (mags[best_k - 1] + 1.0e-15).ln();
            let y1 = (mags[best_k] + 1.0e-15).ln();
            let y2 = (mags[best_k + 1] + 1.0e-15).ln();
            let denom = y0 - 2.0 * y1 + y2;
            if denom.abs() > 1.0e-12 {
                (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
            } else {
                0.0
            }
        } else {
            0.0
        };
        let f_est = (f_lo + ((best_k as f64) + delta) * df).clamp(3.2, 9.5);
        (1.0 / (f_est * hop)).clamp(2.0, max_pos)
    }
}

/// Evaluates Law-26 scale-separated time-elastic pitch `f0(t')` for a decomposed note spine.
#[inline]
pub fn eval_time_elastic_pitch_hz(
    decomp: &PitchSpineDecomposition,
    wall_time_s: f64,
    horizontal_stretch_ratio: f64,
    vibrato_scale: f64,
) -> f64 {
    decomp.eval_time_elastic_pitch_hz(wall_time_s, horizontal_stretch_ratio, vibrato_scale)
}

/// Decomposes raw per-hop `hz_hops` into `max_anchors` (`3..=8`) smooth Bezier knots fitted via
/// `craft_pathops::fit_cubics_through` plus the exact micro-vibrato residual in cents
/// (`arXiv:2510.06204` anti-oversmoothing safeguard).
pub fn decompose_note_pitch_spine(
    hz_hops: &[f64],
    note_start_s: f64,
    hop_s: f64,
    max_anchors: usize,
) -> Option<PitchSpineDecomposition> {
    let n = hz_hops.len();
    if n < 2
        || !note_start_s.is_finite()
        || note_start_s < 0.0
        || !hop_s.is_finite()
        || hop_s < 1.0e-6
    {
        return None;
    }
    let clean_hz: Vec<f64> = hz_hops
        .iter()
        .copied()
        .map(|v| {
            if v.is_finite() && v >= 20.0 {
                v.min(192_000.0)
            } else {
                220.0
            }
        })
        .collect();

    let anchor_count = max_anchors.clamp(2, 8).min(n);
    let phys_vib_half_cycle = ((0.086 / hop_s).round() as usize).clamp(1, (n / 3).max(1));
    let win_radius = (n / (anchor_count * 2))
        .clamp(1, 6)
        .max(phys_vib_half_cycle);
    let mut keyframes = Vec::with_capacity(anchor_count);

    for a_idx in 0..anchor_count {
        let center_idx = if anchor_count == 1 {
            0
        } else {
            (a_idx * (n - 1)) / (anchor_count - 1)
        };
        let lo = center_idx.saturating_sub(win_radius);
        let hi = (center_idx + win_radius).min(n - 1);
        let mut log_sum = 0.0_f64;
        let mut count = 0_usize;
        for &val in &clean_hz[lo..=hi] {
            log_sum += val.ln();
            count += 1;
        }
        let smoothed_hz = (log_sum / (count.max(1) as f64)).exp();
        let t = note_start_s + (center_idx as f64) * hop_s;
        keyframes.push((t, smoothed_hz));
    }

    let spine_hz = MonotoneBezierCurve::from_fit_cubics(&keyframes, 0.25)?;
    let mut micro_residual_cents = Vec::with_capacity(n);
    for (k, &orig_hz) in clean_hz.iter().enumerate() {
        let tk = note_start_s + (k as f64) * hop_s;
        let sp_hz = spine_hz.eval_at(tk).max(20.0);
        micro_residual_cents.push(1200.0 * (orig_hz / sp_hz).log2());
    }

    Some(PitchSpineDecomposition {
        note_start_s,
        hop_s,
        spine_hz,
        micro_residual_cents,
    })
}

/// Four-layer non-destructive Illustrator-style Bezier audio curves attached to `NoteEditPatch`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NoteVectorBezierPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_spine_hz: Option<MonotoneBezierCurve>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vibrato_micro_scale: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harmonic_tilt_db_per_oct: Option<MonotoneBezierCurve>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timbre_bloom_gain_db: Option<MonotoneBezierCurve>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail_heal_extension_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail_heal_decay_db: Option<MonotoneBezierCurve>,
}

impl NoteVectorBezierPatch {
    pub fn is_empty(&self) -> bool {
        self.pitch_spine_hz.is_none()
            && self
                .vibrato_micro_scale
                .is_none_or(|s| (s - 1.0).abs() < 1.0e-6)
            && self.harmonic_tilt_db_per_oct.is_none()
            && self.timbre_bloom_gain_db.is_none()
            && self
                .tail_heal_extension_s
                .is_none_or(|e| e.is_finite() && (0.0..=1.0e-6).contains(&e))
            && self.tail_heal_decay_db.is_none()
    }

    pub fn validate(
        &self,
        is_unpitched_transient: bool,
        max_nyquist_hz: f64,
    ) -> std::result::Result<(), String> {
        if let Some(ref spine) = self.pitch_spine_hz {
            if is_unpitched_transient {
                return Err("Bezier pitch spine cannot be applied to unpitched transients".into());
            }
            if !max_nyquist_hz.is_finite() || max_nyquist_hz < 20.0 {
                return Err("max_nyquist_hz must be finite and at least 20 Hz".into());
            }
            spine.validate()?;
            let hz_bounds = 20.0..=max_nyquist_hz.min(20_000.0);
            for a in &spine.anchors {
                if !hz_bounds.contains(&a.value)
                    || !hz_bounds.contains(&a.handle_in[1])
                    || !hz_bounds.contains(&a.handle_out[1])
                {
                    return Err(
                        "Bezier pitch spine anchor or control handle falls outside [20 Hz, Nyquist]"
                            .into(),
                    );
                }
            }
        }
        if let Some(v_scale) = self.vibrato_micro_scale {
            if !v_scale.is_finite() || !(-1.0..=2.0).contains(&v_scale) {
                return Err("vibrato_micro_scale must be within [-1.0, 2.0]".into());
            }
        }
        if let Some(ref tilt) = self.harmonic_tilt_db_per_oct {
            tilt.validate()?;
        }
        if let Some(ref bloom) = self.timbre_bloom_gain_db {
            bloom.validate()?;
        }
        if let Some(ext) = self.tail_heal_extension_s {
            if !ext.is_finite() || !(0.0..=4.0).contains(&ext) {
                return Err("tail_heal_extension_s must be within [0.0, 4.0] seconds".into());
            }
        }
        if let Some(ref tail_c) = self.tail_heal_decay_db {
            tail_c.validate()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn monotone_bezier_prevents_overshoot_on_sharp_step_jumps() {
        let keys = [(0.0, 220.0), (0.05, 220.0), (0.08, 440.0), (0.25, 440.0)];
        let Some(curve) = MonotoneBezierCurve::from_keyframes(&keys) else {
            panic!("failed to construct curve");
        };
        assert!(curve.validate().is_ok());
        for step in 0..=250 {
            let t = (step as f64) * 0.001;
            let y = curve.eval_at(t);
            assert!(y >= 220.0 - 1.0e-9);
            assert!(y <= 440.0 + 1.0e-9);
        }
        let segs = curve.gpui_cubic_segments();
        assert_eq!(segs.len(), 3);
        assert!((segs[1].1[1] - 440.0).abs() < 1.0e-9);
    }

    #[test]
    fn pitch_spine_plus_micro_residual_roundtrips_vibrato_at_96khz() {
        let hop_s = 0.004;
        let start_s = 1.0;
        let hops: Vec<f64> = (0..80)
            .map(|k| {
                let t = (k as f64) * hop_s;
                let vibrato_cents = 35.0 * (2.0 * PI * 6.0 * t).sin();
                440.0 * 2.0_f64.powf(vibrato_cents / 1200.0)
            })
            .collect();

        let Some(decomp) = decompose_note_pitch_spine(&hops, start_s, hop_s, 5) else {
            panic!("decomposition failed");
        };
        for (k, &orig) in hops.iter().enumerate() {
            let tk = start_s + (k as f64) * hop_s;
            let reconstructed = decomp.eval_pitch_hz(tk, 1.0);
            let err_cents = (1200.0 * (reconstructed / orig).log2()).abs();
            assert!(err_cents < 0.01);
        }
        let flat_mid = decomp.eval_pitch_hz(start_s + 0.16, 0.0);
        assert!((flat_mid - 440.0).abs() < 3.0);
    }

    #[test]
    fn craft_geom_pathops_and_ease_roundtrip_cleanly() {
        let keys = [(0.0, 220.0), (0.12, 330.0), (0.25, 440.0)];
        let Some(fitted) = MonotoneBezierCurve::from_fit_cubics(&keys, 0.5) else {
            panic!("fit_cubics_through failed");
        };
        assert!(fitted.validate().is_ok());
        let cubics = fitted.to_craft_cubic_segments();
        assert!(!cubics.is_empty());
        for a in &fitted.anchors {
            let rt = BezierAnchor2D::from_craft_anchor(a.to_craft_anchor());
            assert_eq!(rt, *a);
        }
        let Some(ease) = fitted.to_custom_ease() else {
            panic!("expected valid craft_ease::CustomEase");
        };
        let mid = ease.apply(0.5);
        assert!(mid.is_finite() && (0.0..=1.0).contains(&mid));
    }

    #[test]
    fn degenerate_flat_nonfinite_and_oversized_curve_inputs_are_safe() {
        assert!(MonotoneBezierCurve::from_keyframes(&[]).is_none());
        assert!(MonotoneBezierCurve::from_keyframes(&[(0.0, 440.0)]).is_none());
        assert!(MonotoneBezierCurve::from_keyframes(&[
            (-1.0, 220.0),
            (f64::NAN, 440.0),
            (0.0, f64::INFINITY)
        ])
        .is_none());
        let flat = MonotoneBezierCurve::from_fit_cubics(
            &[(0.0, 440.0), (0.1, 440.0), (0.2, 440.0)],
            f64::NAN,
        );
        let Some(flat_curve) = flat else {
            panic!("flat curve should fit cleanly via horizontal tangent fallback");
        };
        assert!(flat_curve.validate().is_ok());
        assert!(flat_curve.eval_at(f64::NAN).is_finite());
        assert!((flat_curve.eval_at(0.1) - 440.0).abs() < 1.0e-6);

        let too_many: Vec<(f64, f64)> = (0..300).map(|i| (i as f64 * 0.01, 440.0)).collect();
        assert!(MonotoneBezierCurve::from_keyframes(&too_many).is_none());
        assert!(MonotoneBezierCurve::from_fit_cubics(&too_many, 0.25).is_none());

        assert!(decompose_note_pitch_spine(&[5.0, 10.0, f64::NAN], -0.5, 0.01, 4).is_none());
        let Some(sub20) = decompose_note_pitch_spine(&[5.0, 10.0, 0.0, f64::NAN], 0.0, 0.01, 4)
        else {
            panic!("sub-20Hz pitch contour should sanitize safely");
        };
        assert!(sub20.eval_pitch_hz(f64::NAN, f64::NAN).is_finite());
        assert!(sub20.eval_pitch_hz(0.01, 1.0) >= 20.0);

        // Stage 4: non-finite unvalidated Bezier handles, tiny hop_s, extreme Hz, and NaN Nyquist
        let poisoned_curve = MonotoneBezierCurve {
            anchors: vec![
                BezierAnchor2D {
                    time_s: 0.0,
                    value: f64::NAN,
                    handle_in: [0.0, f64::NAN],
                    handle_out: [0.1, f64::INFINITY],
                    kind: BezierAnchorKind::Smooth,
                },
                BezierAnchor2D {
                    time_s: 0.5,
                    value: 440.0,
                    handle_in: [0.4, f64::NEG_INFINITY],
                    handle_out: [0.5, 440.0],
                    kind: BezierAnchorKind::Smooth,
                },
            ],
        };
        assert!(poisoned_curve.eval_at(0.25).is_finite());
        assert!(decompose_note_pitch_spine(&[440.0, 445.0, 442.0], 0.0, 1.0e-300, 4).is_none());
        let huge_decomp = decompose_note_pitch_spine(&[1.0e308, 440.0, 442.0], 0.0, 0.01, 3);
        assert!(huge_decomp.is_some());
        let valid_patch = NoteVectorBezierPatch {
            pitch_spine_hz: Some(flat_curve),
            ..Default::default()
        };
        assert!(valid_patch.validate(false, f64::NAN).is_err());
        assert!(valid_patch.validate(false, 10.0).is_err());
    }

    #[test]
    fn asymmetric_free_handles_match_gpui_parametric_cubic_within_1e9() {
        let curve = MonotoneBezierCurve {
            anchors: vec![
                BezierAnchor2D {
                    time_s: 0.10,
                    value: 220.0,
                    handle_in: [0.10, 220.0],
                    handle_out: [0.125, 390.0],
                    kind: BezierAnchorKind::Smooth,
                },
                BezierAnchor2D {
                    time_s: 0.50,
                    value: 440.0,
                    handle_in: [0.485, 250.0],
                    handle_out: [0.53, 510.0],
                    kind: BezierAnchorKind::Corner,
                },
                BezierAnchor2D {
                    time_s: 0.85,
                    value: 330.0,
                    handle_in: [0.60, 310.0],
                    handle_out: [0.85, 330.0],
                    kind: BezierAnchorKind::Smooth,
                },
            ],
        };
        assert!(curve.validate().is_ok());
        let gpui_segs = curve.gpui_cubic_segments();
        assert_eq!(gpui_segs.len(), 2);

        for &(p0, p3, p1, p2) in &gpui_segs {
            for k in 0..=200 {
                let u = (k as f64) / 200.0;
                let param_t = eval_cubic_bernstein(p0[0], p1[0], p2[0], p3[0], u);
                let param_y = eval_cubic_bernstein(p0[1], p1[1], p2[1], p3[1], u);
                let audio_y = curve.eval_at(param_t);
                assert!(
                    (audio_y - param_y).abs() < 1.0e-9,
                    "screen-vs-audio mismatch at u={u} (t={param_t}): audio={audio_y}, gpui={param_y}"
                );
            }
        }

        // Verify fitted curves from fit_cubics_through also satisfy < 1e-9 parametric parity.
        let fitted_pts = [
            (0.0, 220.0),
            (0.04, 260.0),
            (0.15, 415.0),
            (0.32, 370.0),
            (0.60, 440.0),
        ];
        let Some(fitted) = MonotoneBezierCurve::from_fit_cubics(&fitted_pts, 0.05) else {
            panic!("expected non-empty fitted Bezier curve");
        };
        for (p0, p3, p1, p2) in fitted.gpui_cubic_segments() {
            for k in 1..100 {
                let u = (k as f64) / 100.0;
                let param_t = eval_cubic_bernstein(p0[0], p1[0], p2[0], p3[0], u);
                let param_y = eval_cubic_bernstein(p0[1], p1[1], p2[1], p3[1], u);
                let audio_y = fitted.eval_at(param_t);
                assert!(
                    (audio_y - param_y).abs() < 1.0e-9,
                    "fitted curve screen-vs-audio mismatch at u={u}: audio={audio_y}, gpui={param_y}"
                );
            }
        }
    }

    #[test]
    fn time_elastic_pitch_preserves_5_8hz_vibrato_rate_under_2x_horizontal_stretch() {
        let hop_s = 0.004;
        let start_s = 0.50;
        let orig_hops = 151_usize; // 0.60 s original note duration
        let orig_dur_s = ((orig_hops - 1) as f64) * hop_s;
        let f_vib_target = 5.8_f64;

        let hops: Vec<f64> = (0..orig_hops)
            .map(|k| {
                let t = (k as f64) * hop_s;
                let glide_hz = 220.0 + 110.0 * (t / orig_dur_s);
                let vib_cents = 35.0 * (2.0 * PI * f_vib_target * t).sin();
                glide_hz * 2.0_f64.powf(vib_cents / 1200.0)
            })
            .collect();

        let Some(decomp) = decompose_note_pitch_spine(&hops, start_s, hop_s, 6) else {
            panic!("expected pitch spine decomposition");
        };

        // Under 2.0x stretch (1.20 s stretched wall-clock duration), macro spine midpoint (t' = +0.60 s)
        // must match unstretched midpoint (t = +0.30 s).
        let unstretched_mid = decomp.eval_pitch_hz(start_s + 0.30, 0.0);
        let stretched_mid = eval_time_elastic_pitch_hz(&decomp, start_s + 0.60, 2.0, 0.0);
        assert!((stretched_mid - unstretched_mid).abs() < 1.0e-9);

        // Measure wall-clock vibrato frequency across the full 2.0x stretched note [0.06..1.14 s].
        let sample_dt = 0.001_f64;
        let n_eval = 1080_usize;
        let mut cents_trace = Vec::with_capacity(n_eval);
        for i in 0..n_eval {
            let rel_wall_s = 0.06 + (i as f64) * sample_dt;
            let wall_t = start_s + rel_wall_s;
            let f_full = eval_time_elastic_pitch_hz(&decomp, wall_t, 2.0, 1.0);
            let f_macro = eval_time_elastic_pitch_hz(&decomp, wall_t, 2.0, 0.0);
            cents_trace.push(1200.0 * (f_full / f_macro).log2());
        }
        let mean_c = cents_trace.iter().sum::<f64>() / (n_eval as f64);

        // Sweep candidate frequencies [2.0..8.5 Hz] in 0.01 Hz steps with Hann windowing.
        let mut best_freq = 0.0_f64;
        let mut best_mag = 0.0_f64;
        let mut w_sum = 0.0_f64;
        for i in 0..n_eval {
            w_sum += 0.5 * (1.0 - (2.0 * PI * (i as f64) / ((n_eval - 1) as f64)).cos());
        }
        for step in 200..=850 {
            let f_cand = (step as f64) * 0.01;
            let mut re = 0.0_f64;
            let mut im = 0.0_f64;
            for (i, &c_val) in cents_trace.iter().enumerate() {
                let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / ((n_eval - 1) as f64)).cos());
                let t = 0.06 + (i as f64) * sample_dt;
                let ang = 2.0 * PI * f_cand * t;
                re += (c_val - mean_c) * w * ang.cos();
                im += (c_val - mean_c) * w * ang.sin();
            }
            let mag = re.hypot(im) * 2.0 / w_sum;
            if mag > best_mag {
                best_mag = mag;
                best_freq = f_cand;
            }
        }

        assert!(
            (best_freq - f_vib_target).abs() <= 0.05,
            "expected 5.8 Hz wall-clock vibrato invariance under 2.0x stretch, measured {best_freq:.3} Hz"
        );
        assert!(
            best_mag > 28.0,
            "vibrato amplitude must remain intact across both halves of 2.0x stretched note, got {best_mag:.2} cents"
        );
    }
}
