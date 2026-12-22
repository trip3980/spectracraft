// SPDX-License-Identifier: LicenseRef-MITNC-1.0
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
            h.push(dt);
            delta.push((pair[1].1 - pair[0].1) / dt);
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
                    let hyp_sq = alpha * alpha + beta * beta;
                    if hyp_sq > 9.0 {
                        let tau = 3.0 / hyp_sq.sqrt();
                        slopes[k] = tau * alpha * dk;
                        slopes[k + 1] = tau * beta * dk;
                    }
                }
            }
        }

        let mut anchors = Vec::with_capacity(n);
        for (idx, &(t, y)) in pts.iter().enumerate() {
            let m = slopes[idx];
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
        if !time_s.is_finite() || time_s <= first.time_s || self.anchors.len() == 1 {
            return first.value;
        }
        if time_s >= last.time_s {
            return last.value;
        }
        let seg_idx = self
            .anchors
            .partition_point(|a| a.time_s <= time_s)
            .saturating_sub(1)
            .min(self.anchors.len() - 2);
        let a0 = self.anchors[seg_idx].to_craft_anchor();
        let a1 = self.anchors[seg_idx + 1].to_craft_anchor();
        let x0 = a0.p.x;
        let x3 = a1.p.x;
        let dt = (x3 - x0).max(1.0e-9);
        let x1 = a0.h_out.x.clamp(x0, x3);
        let x2 = a1.h_in.x.clamp(x0, x3);
        let u = if (x1 - (x0 + dt / 3.0)).abs() > 1.0e-7 || (x2 - (x3 - dt / 3.0)).abs() > 1.0e-7 {
            solve_monotonic_cubic_u_for_x(x0, x1, x2, x3, time_s.clamp(x0, x3))
        } else {
            ((time_s - x0) / dt).clamp(0.0, 1.0)
        };
        eval_cubic_bernstein(a0.p.y, a0.h_out.y, a1.h_in.y, a1.p.y, u)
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
        base_hz * 2.0_f64.powf((v_scale * res_cents) / 1200.0)
    }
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
        || hop_s <= 0.0
    {
        return None;
    }
    let clean_hz: Vec<f64> = hz_hops
        .iter()
        .copied()
        .map(|v| if v.is_finite() && v >= 20.0 { v } else { 220.0 })
        .collect();

    let anchor_count = max_anchors.clamp(2, 8).min(n);
    let win_radius = (n / (anchor_count * 2)).clamp(1, 6);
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
            && self.tail_heal_extension_s.is_none_or(|e| e <= 1.0e-6)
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
            spine.validate()?;
            for a in &spine.anchors {
                if !(20.0..=max_nyquist_hz.min(20_000.0)).contains(&a.value) {
                    return Err("Bezier pitch spine anchor falls outside [20 Hz, Nyquist]".into());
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
}
