//! Study 6 Frontier Discovery Laws 8, 9, and 10
//! (`docs/bible/04_VECTRACRAFT_FRONTIER_DISCOVERY_ADDENDUM.md`).
//!
//! - Law 8: Complex Phasor AR(3) linear-recurrence auditor over log-dB curvature.
//! - Law 9: Universal Rayleigh `7.516 dB` (`P98 - P50`) quantile gate & conservative
//!   heterodyned modal inpainting (`beta <= 0.50`).
//! - Law 10: Harmonic Convex-Hull Leverage Shrinkage Gate preventing viscoelastic
//!   damping blow-up when extrapolating beyond the highest surviving anchor harmonic.
//!
//! Track B isolated research module. Zero `.unwrap()` / `.expect()`, zero external crates.

use std::f64::consts::PI;

/// Theoretical off-harmonic Rayleigh `P98 - P50` quantile spread in decibels:
/// `10 * log10(ln(1 - 0.98) / ln(1 - 0.50)) ~= 7.516 dB`.
pub const RAYLEIGH_P98_P50_GAP_DB: f64 = 7.515_759_390_328_793;

/// Viscoelastic damping exponent used in Study 6 Discovery 3 & Law 10.
pub const VISCOELASTIC_EXPONENT: f64 = 1.65;

/// Law 9 canonical conservative heterodyned modal inpainting blend (`beta_NR = 0.48 <= 0.50`).
pub const BETA_NR_DEFAULT: f64 = 0.48;

/// Minimal dependency-free complex scalar for Track B phasor recurrence auditing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

#[allow(clippy::should_implement_trait)]
impl Complex {
    #[inline]
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    #[inline]
    pub fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }

    #[inline]
    pub fn sub(self, rhs: Self) -> Self {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }

    #[inline]
    pub fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }

    #[inline]
    pub fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }

    #[inline]
    pub fn scale(self, s: f64) -> Self {
        Self {
            re: self.re * s,
            im: self.im * s,
        }
    }

    #[inline]
    pub fn norm_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    #[inline]
    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    #[inline]
    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }

    #[inline]
    pub fn div(self, rhs: Self) -> Option<Self> {
        let den = rhs.norm_sq();
        if !den.is_finite() || den <= 1.0e-30 {
            return None;
        }
        Some(self.mul(rhs.conj()).scale(1.0 / den))
    }
}

/// Law 8 verdict for a demodulated complex partial trajectory `Z_m[n]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhasorAuditVerdict {
    CleanOrPhysical,
    FmAmVibratoCoupled,
    ArtificialDropoutDetected,
}

/// Wrap any radian angle into `[-pi, pi]`.
#[inline]
pub fn wrap_angle_rad(angle: f64) -> f64 {
    if !angle.is_finite() {
        return 0.0;
    }
    let mut x = (angle + PI) % (2.0 * PI);
    if !x.is_finite() {
        return 0.0;
    }
    if x < 0.0 {
        x += 2.0 * PI;
    }
    x - PI
}

/// Solve a `3 x 3` complex linear system `A x = b` via Gaussian elimination with
/// partial pivoting. Returns `None` if singular or non-finite.
fn solve_3x3_complex(mut a: [[Complex; 3]; 3], mut b: [Complex; 3]) -> Option<[Complex; 3]> {
    for col in 0..3 {
        let mut pivot_row = col;
        let mut pivot_norm = a[col][col].norm_sq();
        for (row, a_row) in a.iter().enumerate().skip(col + 1) {
            let cand = a_row[col].norm_sq();
            if cand > pivot_norm {
                pivot_norm = cand;
                pivot_row = row;
            }
        }
        if !pivot_norm.is_finite() || pivot_norm <= 1.0e-30 {
            return None;
        }
        if pivot_row != col {
            a.swap(col, pivot_row);
            b.swap(col, pivot_row);
        }
        let piv = a[col][col];
        let pivot_vals = a[col];
        for row in (col + 1)..3 {
            let factor = a[row][col].div(piv)?;
            a[row][col] = Complex::default();
            for (cell, &piv_val) in a[row][(col + 1)..3]
                .iter_mut()
                .zip(&pivot_vals[(col + 1)..3])
            {
                let prod = factor.mul(piv_val);
                *cell = cell.sub(prod);
            }
            let prod_b = factor.mul(b[col]);
            b[row] = b[row].sub(prod_b);
        }
    }
    let mut x = [Complex::default(); 3];
    for row in (0..3).rev() {
        let mut rhs = b[row];
        for k in (row + 1)..3 {
            rhs = rhs.sub(a[row][k].mul(x[k]));
        }
        x[row] = rhs.div(a[row][row])?;
    }
    Some(x)
}

/// Law 8: Relative AR(3) complex linear prediction residual
/// `||y - X a||_2 / ||y||_2` on a demodulated phasor sequence `z`.
///
/// Exact for rank-1 decay, rank-2 two-mode sympathetic beating, and rank-3
/// sinusoidal expressive tremolo (carrier + upper/lower sidebands).
pub fn ar3_prediction_residual(z: &[Complex]) -> f64 {
    if z.iter().any(|c| !c.re.is_finite() || !c.im.is_finite()) {
        return 1.0;
    }
    if z.len() < 8 {
        return 0.0;
    }
    let peak = z
        .iter()
        .fold(0.0_f64, |m, c| m.max(c.re.abs()).max(c.im.abs()));
    if peak <= 1.0e-13 {
        return 0.0;
    }
    let norm_scale = if peak > 1.0 { peak } else { 1.0 };
    let scale_c = |c: Complex| Complex::new(c.re / norm_scale, c.im / norm_scale);

    let n_rows = z.len() - 3;
    let mut y_norm_sq = 0.0;
    let mut xhx = [[Complex::default(); 3]; 3];
    let mut xhy = [Complex::default(); 3];

    for t in 0..n_rows {
        let row = [scale_c(z[t + 2]), scale_c(z[t + 1]), scale_c(z[t])];
        let y = scale_c(z[t + 3]);
        y_norm_sq += y.norm_sq();
        for i in 0..3 {
            let ci = row[i].conj();
            xhy[i] = xhy[i].add(ci.mul(y));
            for j in 0..3 {
                xhx[i][j] = xhx[i][j].add(ci.mul(row[j]));
            }
        }
    }
    if !y_norm_sq.is_finite() {
        return 1.0;
    }
    if y_norm_sq <= 1.0e-24 {
        return 0.0;
    }
    // Tiny Tikhonov diagonal ridge stabilizes rank-1 / rank-2 trajectories.
    let ridge = 1.0e-12 * (y_norm_sq / n_rows as f64).max(1.0e-18);
    for (i, diag_row) in xhx.iter_mut().enumerate() {
        diag_row[i].re += ridge;
    }
    let Some(coef) = solve_3x3_complex(xhx, xhy) else {
        return 0.0;
    };
    let mut err_sq = 0.0;
    for t in 0..n_rows {
        let pred = coef[0]
            .mul(scale_c(z[t + 2]))
            .add(coef[1].mul(scale_c(z[t + 1])))
            .add(coef[2].mul(scale_c(z[t])));
        err_sq += scale_c(z[t + 3]).sub(pred).norm_sq();
    }
    let resid = (err_sq / y_norm_sq).sqrt();
    if resid.is_finite() {
        resid
    } else {
        1.0
    }
}

/// Law 8: Peak wrapped second-difference phase jump gated outside amplitude nodes
/// using both caller `drop_db` and the phasor's own local-envelope magnitude ratio.
pub fn max_non_nodal_phase_accel(z: &[Complex], drop_db: &[f64], min_amp_ratio: f64) -> f64 {
    let n = z.len().min(drop_db.len());
    if n < 3 {
        return 0.0;
    }
    if z[..n]
        .iter()
        .any(|c| !c.re.is_finite() || !c.im.is_finite())
    {
        return PI;
    }
    let peak = z[..n]
        .iter()
        .fold(0.0_f64, |m, c| m.max(c.re.abs()).max(c.im.abs()));
    if peak <= 1.0e-12 {
        return 0.0;
    }
    let norm_scale = if peak > 1.0 { peak } else { 1.0 };
    let scale_c = |c: Complex| Complex::new(c.re / norm_scale, c.im / norm_scale);
    let min_local_peak = 1.0e-12 / norm_scale;

    let half_win = 12usize;
    let mut max_acc = 0.0_f64;
    for t in 1..(n - 1) {
        let amp_ratio = 10.0_f64.powf(-drop_db[t].max(0.0) / 20.0);
        if amp_ratio < min_amp_ratio {
            continue;
        }
        let lo = t.saturating_sub(half_win);
        let hi = (t + half_win + 1).min(n);
        let mut local_peak = 0.0_f64;
        for item in &z[lo..hi] {
            let mag = scale_c(*item).norm();
            if mag > local_peak {
                local_peak = mag;
            }
        }
        let zt = scale_c(z[t]);
        if local_peak <= min_local_peak || (zt.norm() / local_peak) < min_amp_ratio {
            continue;
        }
        let z_prev = scale_c(z[t - 1]);
        let z_next = scale_c(z[t + 1]);
        let d0 = zt.mul(z_prev.conj()).arg();
        let d1 = z_next.mul(zt.conj()).arg();
        let acc = wrap_angle_rad(d1 - d0).abs();
        if acc > max_acc {
            max_acc = acc;
        }
    }
    max_acc
}

/// Law 8: Classify periodic anomaly using complex AR(3) residual, non-nodal phase
/// continuity, and FM-AM vibrato-resonance coupling veto.
pub fn audit_complex_phasor(
    z: &[Complex],
    drop_db: &[f64],
    vib_cents_std: f64,
    fm_am_corr: f64,
) -> PhasorAuditVerdict {
    if z.iter().any(|c| !c.re.is_finite() || !c.im.is_finite())
        || drop_db.iter().any(|d| !d.is_finite())
    {
        return PhasorAuditVerdict::ArtificialDropoutDetected;
    }
    if vib_cents_std.is_finite()
        && fm_am_corr.is_finite()
        && vib_cents_std >= 15.0
        && fm_am_corr >= 0.45
    {
        return PhasorAuditVerdict::FmAmVibratoCoupled;
    }
    let ar3_resid = ar3_prediction_residual(z);
    let non_nodal_phase = max_non_nodal_phase_accel(z, drop_db, 0.30);
    if !ar3_resid.is_finite()
        || !non_nodal_phase.is_finite()
        || ar3_resid > 0.14
        || non_nodal_phase > 0.32
    {
        PhasorAuditVerdict::ArtificialDropoutDetected
    } else {
        PhasorAuditVerdict::CleanOrPhysical
    }
}

/// Law 9 causal regime derived from the broadband Rayleigh `P98 - P50` quantile gap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NrRegime {
    Clean,
    AdditiveInterference,
    SpectralGateNrErosion,
}

/// Linearly interpolated percentile of an already-sorted non-empty slice.
fn sorted_percentile(sorted: &[f64], pct: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let p = pct.clamp(0.0, 100.0) / 100.0;
    let pos = p * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = (lo + 1).min(sorted.len() - 1);
    let frac = pos - lo as f64;
    sorted[lo] + frac * (sorted[hi] - sorted[lo])
}

/// Law 9: Compute `P98 - P50` quantile spread (dB) on off-harmonic bins in place.
/// Stationary Gaussian studio floors concentrate near `7.516 dB`.
/// Non-finite entries are excluded so a single `NaN` bin cannot disable NR lockout.
pub fn rayleigh_p98_p50_spread_db(values_db: &mut [f64]) -> f64 {
    let mut finite: Vec<f64> = values_db
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .collect();
    if finite.is_empty() {
        return RAYLEIGH_P98_P50_GAP_DB;
    }
    finite.sort_by(f64::total_cmp);
    sorted_percentile(&finite, 98.0) - sorted_percentile(&finite, 50.0)
}

/// Law 9: Gate anomaly cleaning strictly on broadband Rayleigh `P98 - P50` violation.
/// When `p80_spread_db > 15.0`, harmonic subtraction is disabled in favor of
/// conservative heterodyned modal inpainting.
pub fn classify_rayleigh_nr_regime(p80_spread_db: f64, ridge_score: f64) -> NrRegime {
    if !p80_spread_db.is_finite() || !ridge_score.is_finite() || p80_spread_db > 15.0 {
        NrRegime::SpectralGateNrErosion
    } else if ridge_score >= 7.0 {
        NrRegime::AdditiveInterference
    } else {
        NrRegime::Clean
    }
}

/// Law 9: Conservative time-domain heterodyned complex modal inpainting step.
/// Enforces `beta <= 0.50` and leaves surviving energy strictly untouched whenever
/// `pred_amp <= obs.norm()` or `deficit_weight <= 0.0`.
pub fn heterodyned_modal_inpaint_step(
    obs: Complex,
    pred_amp: f64,
    smooth_unit_phasor: Complex,
    deficit_weight: f64,
    beta_max: f64,
) -> Complex {
    let obs_amp = obs.norm();
    let deficit = pred_amp - obs_amp;
    if !deficit.is_finite()
        || !deficit_weight.is_finite()
        || !beta_max.is_finite()
        || deficit <= 0.0
        || deficit_weight <= 0.0
    {
        return obs;
    }
    let unit_norm = smooth_unit_phasor.norm();
    if !unit_norm.is_finite() || unit_norm <= 1.0e-12 {
        return obs;
    }
    let beta = beta_max.clamp(0.0, 0.50) * deficit_weight.clamp(0.0, 1.0);
    let unit = smooth_unit_phasor.scale(1.0 / unit_norm);
    obs.add(unit.scale(beta * deficit))
}

/// Law 9: Full time-domain heterodyned phase-coherent modal inpainting (Sec. 10.2 Eq. 482–486).
///
/// Demodulates `y_obs` at instantaneous phase `inst_phase_rad`, applies a zero-phase `45 Hz`
/// baseband low-pass filter (`z_het = 2 * LP_45Hz{ y_obs * exp(-i * Phi_m) }`), locks a smooth
/// `55 ms` Hann energy-weighted unit phasor `u_lock`, and blends missing amplitude deficit
/// conservatively (`beta_nr <= 0.50`, default `BETA_NR_DEFAULT = 0.48`).
pub fn heterodyned_time_domain_inpaint(
    y_obs: &[f64],
    inst_phase_rad: &[f64],
    pred_amp: &[f64],
    sample_rate: f64,
    beta_nr: f64,
) -> Vec<f64> {
    let sanitize_sample = |v: f64| -> f64 {
        if v.is_finite() {
            v.clamp(-1.0e6, 1.0e6)
        } else {
            0.0
        }
    };
    let n = y_obs.len().min(inst_phase_rad.len()).min(pred_amp.len());
    if n == 0 || !sample_rate.is_finite() || sample_rate <= 0.0 {
        return y_obs.iter().map(|&v| sanitize_sample(v)).collect();
    }
    let fs = sample_rate.clamp(1.0, 384_000.0);
    let fc = (45.0_f64).min(0.45 * fs);
    let alpha = 1.0 - (-2.0 * PI * fc / fs).exp();

    let mut demod = vec![Complex::default(); n];
    for i in 0..n {
        let y = sanitize_sample(y_obs[i]);
        let ph = if inst_phase_rad[i].is_finite() {
            inst_phase_rad[i]
        } else {
            0.0
        };
        let (s, c) = ph.sin_cos();
        demod[i] = Complex::new(2.0 * y * c, -2.0 * y * s);
    }

    // Forward-backward zero-phase 45 Hz low-pass filter
    let mut fwd = vec![Complex::default(); n];
    let mut st = demod[0];
    for i in 0..n {
        st = st.add(demod[i].sub(st).scale(alpha));
        fwd[i] = st;
    }
    let mut z_het = vec![Complex::default(); n];
    st = fwd[n - 1];
    for i in (0..n).rev() {
        st = st.add(fwd[i].sub(st).scale(alpha));
        z_het[i] = st;
    }

    // Energy-weighted phasor `|z_het|^2 * z_het` smoothed with a 55 ms Hann kernel
    let mut weighted = vec![Complex::default(); n];
    for i in 0..n {
        let nsq = z_het[i].norm_sq();
        weighted[i] = if nsq.is_finite() {
            z_het[i].scale(nsq)
        } else {
            Complex::default()
        };
    }
    let half_w = ((0.0275 * fs).round() as usize).clamp(1, 32_768);
    let hop = if n <= 2048 {
        1
    } else {
        ((0.001 * fs).round() as usize).clamp(1, 4_096)
    };
    let mut taps = Vec::with_capacity(2 * half_w + 1);
    let win_len = (2 * half_w) as f64;
    for k in 0..=(2 * half_w) {
        taps.push(0.5 * (1.0 - (2.0 * PI * (k as f64) / win_len).cos()));
    }

    let mut grid_pts = Vec::with_capacity(n / hop + 2);
    let mut idx = 0usize;
    while idx < n {
        grid_pts.push(idx);
        idx += hop;
    }
    if *grid_pts.last().unwrap_or(&0) != n - 1 {
        grid_pts.push(n - 1);
    }
    let mut grid_vals = Vec::with_capacity(grid_pts.len());
    for &center in &grid_pts {
        let mut acc = Complex::default();
        let k_start = half_w.saturating_sub(center);
        let k_end = (2 * half_w).min(n - 1 + half_w - center);
        for (offset, &w) in taps[k_start..=k_end].iter().enumerate() {
            let k = k_start + offset;
            let sample_idx = center + k - half_w;
            acc = acc.add(weighted[sample_idx].scale(w));
        }
        grid_vals.push(acc);
    }

    let beta = if beta_nr.is_finite() {
        beta_nr.clamp(0.0, 0.50)
    } else {
        BETA_NR_DEFAULT
    };
    let mut out: Vec<f64> = y_obs.iter().map(|&v| sanitize_sample(v)).collect();
    let mut seg = 0usize;
    for i in 0..n {
        while seg + 1 < grid_pts.len() && grid_pts[seg + 1] < i {
            seg += 1;
        }
        let sm = if seg + 1 >= grid_pts.len() || grid_pts[seg + 1] == grid_pts[seg] {
            grid_vals[seg]
        } else {
            let t = (i - grid_pts[seg]) as f64 / (grid_pts[seg + 1] - grid_pts[seg]) as f64;
            grid_vals[seg]
                .scale(1.0 - t)
                .add(grid_vals[seg + 1].scale(t))
        };
        let sm_norm = sm.norm();
        if !sm_norm.is_finite() || sm_norm <= 1.0e-15 {
            continue;
        }
        let u_lock = sm.scale(1.0 / (sm_norm + 1.0e-12));
        let p_amp = if pred_amp[i].is_finite() {
            pred_amp[i].clamp(0.0, 1.0e6)
        } else {
            0.0
        };
        let z_norm = z_het[i].norm();
        let deficit = if z_norm.is_finite() {
            (p_amp - z_norm).max(0.0)
        } else {
            0.0
        };
        if deficit > 0.0 && inst_phase_rad[i].is_finite() {
            let (s, c) = inst_phase_rad[i].sin_cos();
            let carrier = u_lock.re * c - u_lock.im * s;
            let cand = out[i] + beta * deficit * carrier;
            if cand.is_finite() {
                out[i] = cand;
            }
        }
    }
    out
}

/// Law 10: Viscoelastic extrapolation leverage `L(m) = (m / m_max)^1.65` for `m > m_max`.
#[inline]
pub fn convex_hull_leverage(mode_index: usize, m_max_anchor: usize) -> f64 {
    if m_max_anchor == 0 || mode_index <= m_max_anchor {
        return 1.0;
    }
    (mode_index as f64 / m_max_anchor as f64).powf(VISCOELASTIC_EXPONENT)
}

/// Law 10: Harmonic Convex-Hull Leverage Shrinkage Gate `gamma_hull(m) in (0, 1]`.
#[inline]
pub fn convex_hull_gate(mode_index: usize, m_max_anchor: usize) -> f64 {
    if m_max_anchor == 0 || mode_index <= m_max_anchor {
        return 1.0;
    }
    let lev = convex_hull_leverage(mode_index, m_max_anchor);
    let d = lev - 1.0;
    1.0 / (1.0 + d * d)
}

/// Law 10: Three-term Stokes air-viscosity + internal + viscoelastic string damping rate
/// `alpha_m = sigma_{-1} / f_m + sigma_0 + sigma_1 * m^1.65` (Sec. 10.3 Eq. 494).
#[inline]
pub fn three_term_string_alpha(
    sigma_neg1_hz_per_s: f64,
    f_m_hz: f64,
    sigma0_per_s: f64,
    sigma1_per_s: f64,
    mode_index: usize,
) -> f64 {
    let s_neg1 = if sigma_neg1_hz_per_s.is_finite() {
        sigma_neg1_hz_per_s.max(0.0)
    } else {
        0.0
    };
    let s0 = if sigma0_per_s.is_finite() {
        sigma0_per_s.max(0.0)
    } else {
        0.0
    };
    let s1 = if sigma1_per_s.is_finite() {
        sigma1_per_s.max(0.0)
    } else {
        0.0
    };
    let f_safe = if f_m_hz.is_finite() {
        f_m_hz.max(1.0)
    } else {
        110.0
    };
    s_neg1 / f_safe + s0 + s1 * (mode_index.max(1) as f64).powf(VISCOELASTIC_EXPONENT)
}

/// Law 10: Convex-hull leverage-gated three-term damping rate (Sec. 10.3 Eq. 504).
#[inline]
pub fn hull_gated_three_term_alpha(
    mode_index: usize,
    m_max_anchor: usize,
    f_m_hz: f64,
    sigma_neg1_hat: f64,
    sigma0_hat: f64,
    sigma1_hat: f64,
    alpha_prior: f64,
) -> f64 {
    let g = convex_hull_gate(mode_index, m_max_anchor);
    let raw_est =
        three_term_string_alpha(sigma_neg1_hat, f_m_hz, sigma0_hat, sigma1_hat, mode_index);
    let has_prior = alpha_prior.is_finite();
    let prior_clamped = if has_prior { alpha_prior.max(0.0) } else { 0.0 };
    let safe_est = if raw_est.is_finite() {
        raw_est.max(0.0)
    } else {
        prior_clamped
    };
    let safe_prior = if has_prior { prior_clamped } else { safe_est };
    let blended = g * safe_est + (1.0 - g) * safe_prior;
    if blended.is_finite() {
        blended
    } else {
        safe_prior
    }
}

/// Law 10: Blend estimated viscoelastic damping rate with nominal prior using `gamma_hull`.
#[inline]
pub fn hull_gated_alpha(
    mode_index: usize,
    m_max_anchor: usize,
    sigma0_hat: f64,
    sigma1_hat: f64,
    alpha_prior: f64,
) -> f64 {
    hull_gated_three_term_alpha(
        mode_index,
        m_max_anchor,
        110.0,
        0.0,
        sigma0_hat,
        sigma1_hat,
        alpha_prior,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exp_phasor(amp: f64, alpha: f64, omega: f64, phi0: f64, t: f64) -> Complex {
        let mag = amp * (-alpha * t).exp();
        let ang = omega * t + phi0;
        Complex::new(mag * ang.cos(), mag * ang.sin())
    }

    #[test]
    fn law8_ar3_passes_beating_and_tremolo_but_catches_phase_dropout() {
        let dt = 0.008;
        let n = 120;
        let drops = vec![0.0; n];

        // Coupled two-mode beating (rank 2)
        let beat: Vec<Complex> = (0..n)
            .map(|i| {
                let t = i as f64 * dt;
                exp_phasor(1.0, 0.9, 0.0, 0.2, t).add(exp_phasor(
                    0.85,
                    0.95,
                    2.0 * PI * 3.5,
                    0.7,
                    t,
                ))
            })
            .collect();
        assert_eq!(
            audit_complex_phasor(&beat, &drops, 0.0, 0.0),
            PhasorAuditVerdict::CleanOrPhysical
        );
        assert!(ar3_prediction_residual(&beat) < 1.0e-3);

        // Sinusoidal tremolo (rank 3: carrier + +/- f_mod sidebands)
        let trem: Vec<Complex> = (0..n)
            .map(|i| {
                let t = i as f64 * dt;
                let m = 1.0 - 0.35 * (1.0 - (2.0 * PI * 3.5 * t).cos());
                exp_phasor(m, 0.8, 0.0, 0.1, t)
            })
            .collect();
        assert_eq!(
            audit_complex_phasor(&trem, &drops, 0.0, 0.0),
            PhasorAuditVerdict::CleanOrPhysical
        );
        assert!(ar3_prediction_residual(&trem) < 1.0e-3);

        // Non-nodal phase-slip dropout (repeated)
        let mut phase_off = 0.0;
        let mut drop_vec = vec![0.0; n];
        let mut glitch = Vec::with_capacity(n);
        for (i, drop_slot) in drop_vec.iter_mut().enumerate() {
            let t = i as f64 * dt;
            let mut att = 1.0;
            if i == 30 || i == 60 || i == 90 {
                att = 0.45;
                *drop_slot = 6.9;
                phase_off += 1.0;
            }
            glitch.push(exp_phasor(att, 0.8, 0.0, phase_off, t));
        }
        assert_eq!(
            audit_complex_phasor(&glitch, &drop_vec, 0.0, 0.0),
            PhasorAuditVerdict::ArtificialDropoutDetected
        );
    }

    #[test]
    fn law9_rayleigh_constant_gate_and_conservative_inpainting() {
        let exact = 10.0 * ((1.0_f64 - 0.98).ln() / (1.0_f64 - 0.50).ln()).log10();
        assert!((exact - RAYLEIGH_P98_P50_GAP_DB).abs() < 1.0e-12);
        assert_eq!(classify_rayleigh_nr_regime(8.2, 2.0), NrRegime::Clean);
        assert_eq!(
            classify_rayleigh_nr_regime(8.2, 9.0),
            NrRegime::AdditiveInterference
        );
        assert_eq!(
            classify_rayleigh_nr_regime(21.4, 9.0),
            NrRegime::SpectralGateNrErosion
        );

        let obs = Complex::new(0.2, 0.0);
        // Untouched when prediction <= observation
        assert_eq!(
            heterodyned_modal_inpaint_step(obs, 0.1, Complex::new(1.0, 0.0), 1.0, 0.50),
            obs
        );
        // beta clamped to 0.50 even when caller requests 0.95
        let healed = heterodyned_modal_inpaint_step(obs, 1.0, Complex::new(1.0, 0.0), 1.0, 0.95);
        assert!((healed.re - 0.6).abs() < 1.0e-12);
        assert!(healed.im.abs() < 1.0e-12);
    }

    #[test]
    fn law10_convex_hull_gate_prevents_extrapolation_blowup() {
        assert!((convex_hull_gate(2, 2) - 1.0).abs() < 1.0e-12);
        assert!((convex_hull_gate(6, 12) - 1.0).abs() < 1.0e-12);
        let lev16 = convex_hull_leverage(16, 2);
        assert!((lev16 - 8.0_f64.powf(1.65)).abs() < 1.0e-12);
        let g16 = convex_hull_gate(16, 2);
        assert!(g16 < 0.002);
        let alpha = hull_gated_alpha(16, 2, 20.0, 1.5, 4.2);
        assert!((alpha - 4.2).abs() < 0.5);
    }

    #[test]
    fn law9_rayleigh_spread_ignores_isolated_nan_bins() {
        let mut bins = [
            -48.0,
            -47.0,
            -46.0,
            -45.0,
            -44.0,
            -43.0,
            -14.0,
            -10.0,
            f64::NAN,
        ];
        let spread = rayleigh_p98_p50_spread_db(&mut bins);
        assert!(spread.is_finite() && spread > 15.0);
        assert_eq!(
            classify_rayleigh_nr_regime(spread, 9.5),
            NrRegime::SpectralGateNrErosion
        );
        let mut all_nan = [f64::NAN, f64::INFINITY];
        let nan_spread = rayleigh_p98_p50_spread_db(&mut all_nan);
        assert!((nan_spread - RAYLEIGH_P98_P50_GAP_DB).abs() < 1e-12);
    }

    #[test]
    fn law9_time_domain_inpainting_and_law10_three_term_damping_hold() {
        let fs = 8000.0;
        let n = 1600usize;
        let mut ph = Vec::with_capacity(n);
        let mut pred = Vec::with_capacity(n);
        let mut y_eroded = Vec::with_capacity(n);
        for i in 0..n {
            let t = (i as f64) / fs;
            let p = 2.0 * PI * 220.0 * t + 0.3;
            let amp = (-1.5 * t).exp();
            ph.push(p);
            pred.push(amp);
            let gate = if (500..900).contains(&i) { 0.25 } else { 1.0 };
            y_eroded.push(gate * amp * p.cos());
        }
        let healed = heterodyned_time_domain_inpaint(&y_eroded, &ph, &pred, fs, BETA_NR_DEFAULT);
        let rms_before: f64 = y_eroded[600..800].iter().map(|v| v * v).sum();
        let rms_after: f64 = healed[600..800].iter().map(|v| v * v).sum();
        assert!(rms_after > rms_before * 1.8);

        let a1 = three_term_string_alpha(95.0, 110.0, 1.35, 0.085, 1);
        let a4 = three_term_string_alpha(95.0, 440.0, 1.35, 0.085, 4);
        assert!(a1 > 2.0 && a4 > 2.0);
        let gated = hull_gated_three_term_alpha(16, 2, 1760.0, 500.0, 20.0, 2.0, 4.2);
        assert!((gated - 4.2).abs() < 0.6);
    }

    #[test]
    fn frontier_inpaint_and_hull_gate_guard_non_finite_scalars_and_phase() {
        let obs = Complex::new(0.2, 0.1);
        let unit = Complex::new(1.0, 0.0);
        assert_eq!(
            heterodyned_modal_inpaint_step(obs, 1.0, unit, f64::NAN, 0.4),
            obs
        );
        assert_eq!(
            heterodyned_modal_inpaint_step(obs, 1.0, unit, 1.0, f64::NAN),
            obs
        );

        let y = vec![0.2_f64; 64];
        let mut ph: Vec<f64> = (0..64).map(|i| 0.1 * i as f64).collect();
        ph[20] = f64::NAN;
        let pred = vec![1.0_f64; 64];
        let healed = heterodyned_time_domain_inpaint(&y, &ph, &pred, 8000.0, BETA_NR_DEFAULT);
        assert!(healed.iter().all(|v| v.is_finite()));

        let alpha = hull_gated_three_term_alpha(16, 2, 1760.0, 10.0, 1.5, 0.1, f64::NAN);
        assert!(alpha.is_finite());

        assert_eq!(wrap_angle_rad(f64::INFINITY), 0.0);
        assert_eq!(wrap_angle_rad(f64::NAN), 0.0);
        let huge_carrier = [Complex::new(1.0e200, 0.0); 12];
        let resid = ar3_prediction_residual(&huge_carrier);
        assert!(resid.is_finite() && resid < 1.0e-6);
        assert_eq!(
            audit_complex_phasor(&huge_carrier, &[0.0; 12], 0.0, 0.0),
            PhasorAuditVerdict::CleanOrPhysical
        );

        let shrunk = hull_gated_three_term_alpha(16, 2, 110.0, 0.0, 1.0, 1.0e308, 4.2);
        assert!(shrunk.is_finite() && (shrunk - 4.2).abs() < 1.0e-12);
        let double_bad = hull_gated_three_term_alpha(16, 2, 110.0, 0.0, 1.0, 1.0e308, f64::NAN);
        assert_eq!(double_bad, 0.0);
    }
}
