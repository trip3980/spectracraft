//! Study 1, 2 & 5 — Multi-Observation Pluck vs. Pickup Disentanglement & Precision Fusion
//! (`docs/bible/02_VECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md` §2.1–2.4, §3.4).
//!
//! Track B isolated research module. Zero `.unwrap()` / `.expect()`.

use std::f64::consts::PI;

use crate::sinc;

/// Huber loss `rho_delta(r)` preventing log-zero comb-notch singularities from
/// dominating least squares (`02` §2.4).
#[inline]
pub fn huber_loss(r: f64, delta: f64) -> f64 {
    if !r.is_finite() || !delta.is_finite() {
        return 0.0;
    }
    let d = delta.max(1.0e-6);
    let a = r.abs();
    if a <= d {
        0.5 * r * r
    } else {
        d * (a - 0.5 * d)
    }
}

/// Smooth SNR confidence weight `sigmoid((snr_db - tau_snr_db) / s0)` (`02` §2.4).
#[inline]
pub fn snr_weight(snr_db: f64, tau_snr_db: f64, s0: f64) -> f64 {
    if !snr_db.is_finite() || !tau_snr_db.is_finite() || !s0.is_finite() {
        return 0.0;
    }
    let z = ((snr_db - tau_snr_db) / s0.max(1.0e-6)).clamp(-40.0, 40.0);
    1.0 / (1.0 + (-z).exp())
}

/// SNR- and coloration-conditioned precision fusion weights `(lambda_static, lambda_move)`
/// (`02` §3.4).
#[inline]
pub fn fused_precision_weights(snr_lin: f64, sigma_color_sq: f64, kappa_c: f64) -> (f64, f64) {
    if !snr_lin.is_finite() || !sigma_color_sq.is_finite() || !kappa_c.is_finite() {
        return (0.5, 0.5);
    }
    let num = snr_lin.max(0.0);
    let den = num + kappa_c.max(0.0) * sigma_color_sq.max(0.0);
    if !den.is_finite() || den <= 1.0e-18 {
        return (0.5, 0.5);
    }
    let l_static = (num / den).clamp(0.0, 1.0);
    (l_static, 1.0 - l_static)
}

/// Normalized log-magnitude spatial comb `G_m(x_p, w_p)` in dB (relative, clamped floor)
/// (`02` §2.1).
pub fn log_pluck_comb_db(mode_index: usize, x_p_frac: f64, w_p_frac: f64, floor_lin: f64) -> f64 {
    if mode_index == 0 {
        return -120.0;
    }
    let m = mode_index as f64;
    let x = if x_p_frac.is_finite() {
        x_p_frac.clamp(0.01, 0.99)
    } else {
        0.5
    };
    let w = if w_p_frac.is_finite() {
        w_p_frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let floor = if floor_lin.is_finite() {
        floor_lin.clamp(1.0e-6, 1.0)
    } else {
        1.0e-6
    };
    let raw = (m * PI * x).sin().abs() * sinc(m * w * 0.5).abs() / (m * m);
    20.0 * raw.max(floor).log10()
}

/// Normalized log-magnitude single-pickup velocity comb `E_m(x_u, w_u)` in dB (`02` §2.2).
pub fn log_pickup_comb_db(mode_index: usize, x_u_frac: f64, w_u_frac: f64, floor_lin: f64) -> f64 {
    if mode_index == 0 {
        return -120.0;
    }
    let m = mode_index as f64;
    let x = if x_u_frac.is_finite() {
        x_u_frac.clamp(0.01, 0.99)
    } else {
        0.5
    };
    let w = if w_u_frac.is_finite() {
        w_u_frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let floor = if floor_lin.is_finite() {
        floor_lin.clamp(1.0e-6, 1.0)
    } else {
        1.0e-6
    };
    let raw = m * (m * PI * x).sin().abs() * sinc(m * w * 0.5).abs();
    20.0 * raw.max(floor).log10()
}

/// Result of joint fixed-pickup disentanglement across `K` notes (`02` §2.4).
#[derive(Clone, Debug, PartialEq)]
pub struct DisentangleEstimate {
    pub x_u_hat: f64,
    pub x_p_hats: Vec<f64>,
    pub total_loss: f64,
}

/// Jointly estimate a single shared pickup fraction `x_u` and per-note pluck fractions
/// `{x_{p,k}}` by Huber-robust profile minimization over discrete physical candidate grids.
///
/// Each observation row is flattened row-major as `obs_db[k * n_modes + m]` (modes `1..=n_modes`).
#[allow(clippy::too_many_arguments)]
pub fn joint_disentangle_fixed_pickup(
    obs_db: &[f64],
    weights: &[f64],
    n_obs: usize,
    n_modes: usize,
    w_p_frac: f64,
    w_u_frac: f64,
    x_u_grid: &[f64],
    x_p_grid: &[f64],
    huber_delta: f64,
) -> Option<DisentangleEstimate> {
    let total_cells = n_obs.checked_mul(n_modes)?;
    if n_obs == 0
        || n_modes == 0
        || x_u_grid.is_empty()
        || x_p_grid.is_empty()
        || obs_db.len() < total_cells
        || weights.len() < total_cells
        || !w_p_frac.is_finite()
        || !w_u_frac.is_finite()
        || !huber_delta.is_finite()
    {
        return None;
    }
    let first_finite_xu = x_u_grid.iter().copied().find(|v| v.is_finite())?;
    let first_finite_xp = x_p_grid.iter().copied().find(|v| v.is_finite())?;
    let has_valid_obs = obs_db[..total_cells]
        .iter()
        .zip(&weights[..total_cells])
        .any(|(&o, &w)| o.is_finite() && w.is_finite() && w > 0.0);
    if !has_valid_obs {
        return None;
    }
    let g_cells = x_p_grid.len().checked_mul(n_modes)?;
    if g_cells > 4_194_304 {
        return None;
    }
    let floor_lin = 1.0e-4;
    let mut best_loss = f64::INFINITY;
    let mut best_xu = first_finite_xu;
    let mut best_xps = vec![first_finite_xp; n_obs];
    let mut cur_xps = vec![first_finite_xp; n_obs];

    // Precompute pluck comb tables for candidate x_p grid points.
    let mut g_table = vec![0.0; g_cells];
    for (pi, &xp) in x_p_grid.iter().enumerate() {
        for m in 0..n_modes {
            g_table[pi * n_modes + m] = log_pluck_comb_db(m + 1, xp, w_p_frac, floor_lin);
        }
    }
    let mut e_vec = vec![0.0; n_modes];

    for &xu in x_u_grid {
        if !xu.is_finite() {
            continue;
        }
        for (m, e_slot) in e_vec.iter_mut().enumerate() {
            *e_slot = log_pickup_comb_db(m + 1, xu, w_u_frac, floor_lin);
        }
        let mut total = 0.0;
        for k in 0..n_obs {
            let row_o = &obs_db[k * n_modes..(k + 1) * n_modes];
            let row_w = &weights[k * n_modes..(k + 1) * n_modes];
            let mut k_best_loss = f64::INFINITY;
            let mut k_best_xp = first_finite_xp;
            for (pi, &xp) in x_p_grid.iter().enumerate() {
                if !xp.is_finite() {
                    continue;
                }
                let row_g = &g_table[pi * n_modes..(pi + 1) * n_modes];
                // Weighted mean offset cancels arbitrary per-note pluck strength a_{0,k}.
                let mut wsum = 0.0;
                let mut rsum = 0.0;
                for m in 0..n_modes {
                    let o = row_o[m];
                    let w = row_w[m];
                    if !o.is_finite() || !w.is_finite() || w <= 0.0 {
                        continue;
                    }
                    wsum += w;
                    rsum += w * (o - row_g[m] - e_vec[m]);
                }
                let a0 = if wsum > 1.0e-12 { rsum / wsum } else { 0.0 };
                let mut loss = 0.0;
                for m in 0..n_modes {
                    let o = row_o[m];
                    let w = row_w[m];
                    if !o.is_finite() || !w.is_finite() || w <= 0.0 {
                        continue;
                    }
                    loss += w * huber_loss(o - a0 - row_g[m] - e_vec[m], huber_delta);
                }
                if loss.is_finite() && loss < k_best_loss {
                    k_best_loss = loss;
                    k_best_xp = xp;
                }
            }
            cur_xps[k] = k_best_xp;
            total += k_best_loss;
        }
        if total.is_finite() && total < best_loss {
            best_loss = total;
            best_xu = xu;
            best_xps.copy_from_slice(&cur_xps);
        }
    }

    if !best_loss.is_finite() {
        return None;
    }
    Some(DisentangleEstimate {
        x_u_hat: best_xu,
        x_p_hats: best_xps,
        total_loss: best_loss,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joint_disentangle_recovers_shared_pickup_and_pluck_positions() {
        let n_modes = 10;
        let true_xu = 0.17;
        let true_xps = [0.09, 0.21, 0.31, 0.42];
        let mut obs = Vec::with_capacity(true_xps.len() * n_modes);
        for (k, &xp) in true_xps.iter().enumerate() {
            let a0 = -3.0 + k as f64 * 1.5;
            for m in 1..=n_modes {
                let v = a0
                    + log_pluck_comb_db(m, xp, 0.012, 1.0e-4)
                    + log_pickup_comb_db(m, true_xu, 0.015, 1.0e-4);
                obs.push(v);
            }
        }
        let weights = vec![1.0; obs.len()];
        let xu_grid: Vec<f64> = (5..=45).map(|i| i as f64 * 0.01).collect();
        let xp_grid: Vec<f64> = (5..=45).map(|i| i as f64 * 0.01).collect();
        let est = match joint_disentangle_fixed_pickup(
            &obs,
            &weights,
            true_xps.len(),
            n_modes,
            0.012,
            0.015,
            &xu_grid,
            &xp_grid,
            2.5,
        ) {
            Some(e) => e,
            None => panic!("disentangle returned None"),
        };
        assert!((est.x_u_hat - true_xu).abs() <= 0.02);
        for (hat, tr) in est.x_p_hats.iter().zip(true_xps.iter()) {
            assert!((hat - tr).abs() <= 0.02);
        }
    }

    #[test]
    fn precision_fusion_shifts_from_static_to_move_under_coloration() {
        let (ls_clean, lm_clean) = fused_precision_weights(100.0, 0.0, 1.0);
        let (ls_color, lm_color) = fused_precision_weights(10.0, 90.0, 1.0);
        assert!((ls_clean - 1.0).abs() < 1.0e-12 && lm_clean < 1.0e-12);
        assert!(lm_color > ls_color);
    }

    #[test]
    fn huber_snr_and_checked_mul_guard_non_finite_and_overflow() {
        assert_eq!(huber_loss(f64::NAN, 1.0), 0.0);
        assert_eq!(huber_loss(1.0, f64::INFINITY), 0.0);
        assert_eq!(snr_weight(f64::NAN, 0.0, 1.0), 0.0);
        assert_eq!(snr_weight(10.0, f64::NAN, 1.0), 0.0);
        assert_eq!(snr_weight(10.0, 0.0, f64::INFINITY), 0.0);
        assert!(joint_disentangle_fixed_pickup(
            &[0.0],
            &[1.0],
            usize::MAX,
            2,
            0.01,
            0.01,
            &[0.2],
            &[0.2],
            1.0
        )
        .is_none());
    }
}
