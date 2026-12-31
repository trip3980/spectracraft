//! Study 8 Laws 15–17: Self-Supervised Track-Internal Sonority Learning,
//! Psychoacoustic Masking Corridors & Non-Destructive Vector Bloom.
//!
//! Isolated Track B module (zero Track A `vectracraft-mono` coupling).
//! Zero `.unwrap()` / `.expect()`, zero `unsafe`, zero panics in production paths.
//! Maps verbatim to
//! `docs/bible/06_VECTRACRAFT_STUDY8_PSYCHOACOUSTIC_SONORITY_AND_TRACK_LEARNING.md`.

use std::f64::consts::PI;

/// Number of Bark critical bands spanning the audible frequency range.
pub const N_BARK: usize = 24;

/// 24 Bark critical band lower edge frequencies (Hz, Sec. 12.3: 20..15500 Hz).
pub const BARK_EDGES_HZ: [f64; 25] = [
    20.0, 100.0, 200.0, 300.0, 400.0, 510.0, 630.0, 770.0, 920.0, 1080.0, 1270.0, 1480.0, 1720.0,
    2000.0, 2320.0, 2700.0, 3150.0, 3700.0, 4400.0, 5300.0, 6400.0, 7700.0, 9500.0, 12000.0,
    15500.0,
];

/// 24 Bark critical band center frequencies (Hz).
pub const BARK_CENTERS_HZ: [f64; 24] = [
    50.0, 150.0, 250.0, 350.0, 450.0, 570.0, 700.0, 840.0, 1000.0, 1170.0, 1370.0, 1600.0, 1850.0,
    2150.0, 2500.0, 2900.0, 3400.0, 4000.0, 4800.0, 5800.0, 7000.0, 8500.0, 10500.0, 13500.0,
];

/// Law 15: Minimum pitch-diverse notes required before track-internal learning is enabled.
pub const LAW15_MIN_TRACK_NOTES: usize = 4;
/// Law 15: Maximum allowed held-out harmonic prediction MAE (dB) for verified track models.
pub const LAW15_MAX_HELD_OUT_MAE_DB: f64 = 1.60;

/// Law 16: Minimum audibility offset (dB) above cochlear masking floor (`T_mask + 7.0 dB`, Eq. 608).
pub const LAW16_AUDIBILITY_FLOOR_OFFSET_DB: f64 = 7.0;
/// Law 16: Maximum upward-masking power ratio into occupied articulation bands (eta_clarity).
pub const LAW16_MAX_UPWARD_MASK_RATIO: f64 = 0.42;
/// Law 16: Minimum dynamic range threshold below peak (dB) for occupied articulation bands.
pub const LAW16_OCCUPIED_BAND_DYN_RANGE_DB: f64 = 32.0;
/// Law 16: Default pick-scrape transient guard window (seconds).
pub const LAW16_GUARD_WINDOW_S: f64 = 0.006;
/// Law 16: Default body resonance bloom build time constant (seconds).
pub const LAW16_DEFAULT_TAU_BLOOM_S: f64 = 0.036;
/// Law 16: Post-masker cochlear forward temporal masking decay constant (`50 ms`, Eq. 598).
pub const LAW16_FORWARD_MASK_TAU_S: f64 = 0.050;

/// Law 17: Coherence cosine threshold above which sub-masking phase recovery is locked.
pub const LAW17_MIN_PHASE_COHERENCE_COS: f64 = 0.95;
/// Law 17: Maximum global brickwall cutoff error (dB) under physical stiff-string fallback.
pub const LAW17_MAX_FALLBACK_MAE_DB: f64 = 2.20;

/// Law 17: Inaudibility classification tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InaudibilityTier {
    /// Signal component buried beneath louder maskers; recoverable via coherent heterodyne.
    Tier1SubMaskingBuriedTrace,
    /// Isolated missing harmonic surrounded by healthy anchors; recoverable via track learner.
    Tier2IsolatedHarmonicDropout,
    /// Track globally muffled / band-limited; requires passive physical comb roll-off fallback.
    Tier3GlobalCutoffOrDestructiveDamage,
}

/// Map frequency in Hz to Bark critical band index `0..23`.
pub fn freq_to_bark_idx(f_hz: f64) -> usize {
    if f_hz.is_nan() || f_hz <= BARK_EDGES_HZ[0] {
        return 0;
    }
    if f_hz >= BARK_EDGES_HZ[N_BARK] || f_hz.is_infinite() {
        return N_BARK - 1;
    }
    let mut lo = 0usize;
    let mut hi = N_BARK - 1;
    while lo <= hi {
        let mid = (lo + hi) / 2;
        if BARK_EDGES_HZ[mid] <= f_hz && f_hz < BARK_EDGES_HZ[mid + 1] {
            return mid;
        } else if f_hz < BARK_EDGES_HZ[mid] {
            if mid == 0 {
                break;
            }
            hi = mid - 1;
        } else {
            lo = mid + 1;
        }
    }
    lo.min(N_BARK - 1)
}

/// Terhardt (1979) Absolute Threshold of Hearing (dB SPL).
pub fn terhardt_ath_spl(f_hz: f64) -> f64 {
    let f = if f_hz.is_finite() {
        f_hz.clamp(20.0, 20000.0)
    } else {
        1000.0
    };
    let khz = f / 1000.0;
    let t1 = 3.64 * khz.powf(-0.8);
    let t2 = -6.5 * (-(0.6 * (khz - 3.3).powi(2))).exp();
    let t3 = 1.0e-3 * khz.powi(4);
    t1 + t2 + t3
}

/// Terhardt ATH normalized to internal digital full scale (dB relative to 90 dB SPL).
pub fn ath_internal_db(f_hz: f64) -> f64 {
    terhardt_ath_spl(f_hz) - 90.0
}

/// Terhardt SPL-level-dependent upward cochlear masking slope in dB/Bark (Sec. 12.3 Eq. 588):
/// `s_up(z_j) = clamp(-11.5 + 0.07 * max(0, L_Bark(z_j) - 65), -11.5, -7.0)`.
pub fn terhardt_upward_slope_db_per_bark(l_bark_spl_db: f64) -> f64 {
    if !l_bark_spl_db.is_finite() {
        return -11.5;
    }
    (-11.5 + 0.07 * (l_bark_spl_db - 65.0).max(0.0)).clamp(-11.5, -7.0)
}

/// Level-dependent Zwicker/Schroeder cochlear spreading factor (Sec. 12.3 Eq. 592).
pub fn schroeder_spreading_factor_spl(z_probe: usize, z_masker: usize, masker_spl_db: f64) -> f64 {
    let dz = (z_probe as f64) - (z_masker as f64);
    if dz >= 0.0 {
        let s_up = terhardt_upward_slope_db_per_bark(masker_spl_db);
        10.0_f64.powf((s_up / 10.0) * dz)
    } else {
        10.0_f64.powf(2.60 * dz)
    }
}

/// Asymmetric Zwicker/Schroeder cochlear spreading factor at nominal <= 65 dB SPL.
///
/// `dz = z_probe - z_masker`.
/// `dz >= 0`: upward masking slope `-11.5 dB/Bark`.
/// `dz < 0`: steep downward masking slope `-26.0 dB/Bark`.
pub fn schroeder_spreading_factor(z_probe: usize, z_masker: usize) -> f64 {
    schroeder_spreading_factor_spl(z_probe, z_masker, 65.0)
}

/// Ideal physical comb filter spectral envelope in dB for plucking location `xp`.
pub fn physical_comb_shape_db(m: usize, xp: f64) -> f64 {
    if m == 0 {
        return 0.0;
    }
    let m_f = m as f64;
    let x_safe = if xp.is_finite() {
        xp.clamp(0.05, 0.45)
    } else {
        0.22
    };
    let amp = (1.0 / m_f.powf(1.25)) * (0.20 + 0.80 * (m_f * PI * x_safe).sin().abs());
    20.0 * amp.max(1.0e-12).log10()
}

/// Solve linear system `A * x = b` via Gaussian elimination with partial pivoting.
/// Returns zero vector if system is singular or poorly conditioned.
pub fn solve_linear_system(a: &[Vec<f64>], b: &[f64]) -> Vec<f64> {
    let n = a.len();
    if n == 0 || b.len() != n {
        return Vec::new();
    }
    let mut m: Vec<Vec<f64>> = Vec::with_capacity(n);
    for i in 0..n {
        if a[i].len() != n || !b[i].is_finite() || a[i].iter().any(|v| !v.is_finite()) {
            return vec![0.0; n];
        }
        let mut row = Vec::with_capacity(n + 1);
        row.extend_from_slice(&a[i]);
        row.push(b[i]);
        m.push(row);
    }

    for i in 0..n {
        let mut max_row = i;
        let mut max_val = m[i][i].abs();
        for (r, row_r) in m.iter().enumerate().take(n).skip(i + 1) {
            let val = row_r[i].abs();
            if val > max_val {
                max_val = val;
                max_row = r;
            }
        }
        if max_row != i {
            m.swap(i, max_row);
        }
        let pivot = m[i][i];
        if !pivot.is_finite() || pivot.abs() < 1.0e-14 {
            return vec![0.0; n];
        }
        for cell in m[i].iter_mut().take(n + 1).skip(i) {
            *cell /= pivot;
        }
        for r in 0..n {
            if r != i {
                let (target, pivot_row) = if r < i {
                    let (lo, hi) = m.split_at_mut(i);
                    (&mut lo[r], &hi[0])
                } else {
                    let (lo, hi) = m.split_at_mut(r);
                    (&mut hi[0], &lo[i])
                };
                let factor = target[i];
                for (t_cell, &p_cell) in target[i..=n].iter_mut().zip(&pivot_row[i..=n]) {
                    *t_cell -= factor * p_cell;
                }
            }
        }
    }

    let mut x = vec![0.0; n];
    for i in 0..n {
        let val = m[i][n];
        x[i] = if val.is_finite() { val } else { 0.0 };
    }
    x
}

/// Fitted self-supervised track sonority model parameters (Law 15).
#[derive(Clone, Debug)]
pub struct TrackSonorityModel {
    pub xp_plucking: f64,
    pub beta_vel_bloom: f64,
    pub body_grid_hz: Vec<f64>,
    pub body_weights: Vec<f64>,
    pub note_bias_db: Vec<f64>,
}

impl Default for TrackSonorityModel {
    fn default() -> Self {
        Self {
            xp_plucking: 0.22,
            beta_vel_bloom: 1.0,
            body_grid_hz: vec![100.0, 200.0, 320.0, 480.0, 700.0, 950.0, 1200.0],
            body_weights: vec![0.0; 7],
            note_bias_db: Vec::new(),
        }
    }
}

/// Law 15: Fit physics-regularized self-supervised track sonority model.
///
/// Disentangles track-wide physical excitation comb prior from note velocities and
/// coupled body resonance basis without unobserved frequency gap divergence.
pub fn fit_physics_regularized_track_model(
    obs_levels_db: &[Vec<f64>],
    obs_mask: &[Vec<bool>],
    f0_notes_hz: &[f64],
    max_harmonics: usize,
) -> Result<TrackSonorityModel, &'static str> {
    let n_notes = obs_levels_db.len();
    if n_notes < LAW15_MIN_TRACK_NOTES {
        return Err("insufficient notes for track-internal learning (minimum 4 required)");
    }
    if obs_mask.len() != n_notes || f0_notes_hz.len() != n_notes || max_harmonics == 0 {
        return Err("mismatched input dimensions in track model fitting");
    }
    if f0_notes_hz.iter().any(|&f0| !f0.is_finite() || f0 <= 0.0) {
        return Err("non-finite or non-positive f0 in track model fitting");
    }

    // Estimate relative note velocities from healthy low harmonics
    let mut v_hat = Vec::with_capacity(n_notes);
    for k in 0..n_notes {
        let mut healthy = Vec::new();
        let m_max = obs_levels_db[k].len().min(max_harmonics).min(6);
        for (m_idx, &lvl) in obs_levels_db[k].iter().enumerate().take(m_max) {
            if lvl.is_finite() && obs_mask[k].get(m_idx).copied().unwrap_or(false) {
                let lvl_c = lvl.clamp(-240.0, 240.0);
                let m = (m_idx + 1) as f64;
                healthy.push(lvl_c + 20.0 * m.log10());
            }
        }
        let v = if !healthy.is_empty() {
            healthy.sort_by(|a, b| a.total_cmp(b));
            healthy[healthy.len() / 2]
        } else {
            0.0
        };
        v_hat.push(v);
    }
    let mean_v = v_hat.iter().sum::<f64>() / (n_notes as f64);
    for v in &mut v_hat {
        *v -= mean_v;
    }

    // Grid search for track plucking location xp in 0.11..0.35
    let mut best_loss = f64::INFINITY;
    let mut best_xp = 0.22_f64;
    for step in 0..25 {
        let xp_cand = 0.11 + (step as f64) * 0.01;
        let mut loss = 0.0_f64;
        for k in 0..n_notes {
            let m_max = obs_levels_db[k].len().min(max_harmonics);
            let mut residuals = Vec::new();
            for (m_idx, &lvl) in obs_levels_db[k].iter().enumerate().take(m_max) {
                if lvl.is_finite() && obs_mask[k].get(m_idx).copied().unwrap_or(false) {
                    let lvl_c = lvl.clamp(-240.0, 240.0);
                    let comb = physical_comb_shape_db(m_idx + 1, xp_cand);
                    residuals.push(lvl_c - (comb + v_hat[k]));
                }
            }
            if !residuals.is_empty() {
                residuals.sort_by(|a, b| a.total_cmp(b));
                let med = residuals[residuals.len() / 2];
                for r in residuals {
                    loss += (r - med).abs();
                }
            }
        }
        if loss.is_finite() && loss < best_loss {
            best_loss = loss;
            best_xp = xp_cand;
        }
    }

    // Solve regularized residual system for velocity bloom & body resonance weights
    let body_grid = vec![100.0, 200.0, 320.0, 480.0, 700.0, 950.0, 1200.0];
    let n_body = body_grid.len();
    let n_params = n_notes + 1 + n_body;
    let mut phi_t_phi = vec![vec![0.0; n_params]; n_params];
    let mut phi_t_r = vec![0.0; n_params];

    for k in 0..n_notes {
        let f0 = f0_notes_hz[k].clamp(1.0, 192_000.0);
        let m_max = obs_levels_db[k].len().min(max_harmonics);
        for (m_idx, &lvl) in obs_levels_db[k].iter().enumerate().take(m_max) {
            if !lvl.is_finite() || !obs_mask[k].get(m_idx).copied().unwrap_or(false) {
                continue;
            }
            let lvl_c = lvl.clamp(-240.0, 240.0);
            let m = m_idx + 1;
            let m_f = m as f64;
            let f_hz = m_f * f0;
            let bloom = v_hat[k] * (((m_f - 1.0) / (max_harmonics as f64)).max(0.0).powf(1.3));

            let mut phi = vec![0.0; n_params];
            phi[k] = 1.0;
            phi[n_notes] = bloom;
            for (q, &bg) in body_grid.iter().enumerate() {
                phi[n_notes + 1 + q] = 1.0 / (1.0 + ((f_hz - bg) / 50.0).powi(2));
            }

            let phys_prior = physical_comb_shape_db(m, best_xp);
            let r_val = lvl_c - phys_prior;

            for r_idx in 0..n_params {
                phi_t_r[r_idx] += phi[r_idx] * r_val;
                for c_idx in 0..n_params {
                    phi_t_phi[r_idx][c_idx] += phi[r_idx] * phi[c_idx];
                }
            }
        }
    }

    // Tikhonov regularizer
    for (i, row_i) in phi_t_phi.iter_mut().enumerate().take(n_notes) {
        row_i[i] += 0.05;
    }
    phi_t_phi[n_notes][n_notes] += 0.15;
    for q in 0..n_body {
        phi_t_phi[n_notes + 1 + q][n_notes + 1 + q] += 1.8;
    }

    let w = solve_linear_system(&phi_t_phi, &phi_t_r);
    let note_bias_db = w[..n_notes].to_vec();
    let beta_vel_bloom = w.get(n_notes).copied().unwrap_or(1.0);
    let body_weights = if w.len() >= n_params {
        w[n_notes + 1..n_notes + 1 + n_body].to_vec()
    } else {
        vec![0.0; n_body]
    };

    Ok(TrackSonorityModel {
        xp_plucking: best_xp,
        beta_vel_bloom,
        body_grid_hz: body_grid,
        body_weights,
        note_bias_db,
    })
}

/// Law 15: Predict expected level (dB) of harmonic `m` for note index `k`.
pub fn predict_track_harmonic_level(
    model: &TrackSonorityModel,
    note_idx: usize,
    m: usize,
    f0_hz: f64,
    vel_hat: f64,
    max_m: usize,
) -> f64 {
    if !f0_hz.is_finite() || f0_hz <= 0.0 {
        return 0.0;
    }
    let m_clamped = m.max(1);
    let m_f = m_clamped as f64;
    let max_m_f = max_m.max(1) as f64;
    let f_hz = m_f * f0_hz;
    let comb = physical_comb_shape_db(m, model.xp_plucking);
    let note_bias = model
        .note_bias_db
        .get(note_idx)
        .copied()
        .filter(|v| v.is_finite())
        .unwrap_or(0.0);
    let safe_beta = if model.beta_vel_bloom.is_finite() {
        model.beta_vel_bloom
    } else {
        0.0
    };
    let safe_vel = if vel_hat.is_finite() { vel_hat } else { 0.0 };
    let bloom = if m_clamped <= 1 {
        0.0
    } else {
        safe_beta * safe_vel * (((m_f - 1.0) / max_m_f).max(0.0).powf(1.3))
    };
    let mut body_sum = 0.0_f64;
    for (q, &bg) in model.body_grid_hz.iter().enumerate() {
        if !bg.is_finite() {
            continue;
        }
        let weight = model
            .body_weights
            .get(q)
            .copied()
            .filter(|v| v.is_finite())
            .unwrap_or(0.0);
        let basis = 1.0 / (1.0 + ((f_hz - bg) / 50.0).powi(2));
        if basis.is_finite() {
            body_sum += weight * basis;
        }
    }
    let out = comb + note_bias + bloom + body_sum;
    if out.is_finite() {
        out
    } else {
        0.0
    }
}

/// Law 16: Identify occupied upper-mid articulation Bark bands `9..17`.
pub fn occupied_articulation_bands(bark_power_lin: &[f64]) -> Vec<usize> {
    if bark_power_lin.len() < N_BARK {
        return vec![10, 11, 12];
    }
    let peak_p = bark_power_lin
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| v.min(1.0e120))
        .fold(1.0e-12_f64, |acc, v| if v > acc { v } else { acc });
    let thresh = peak_p * 10.0_f64.powf(-LAW16_OCCUPIED_BAND_DYN_RANGE_DB / 10.0);
    let mut occ = Vec::new();
    for (z, &pwr) in bark_power_lin.iter().enumerate().take(18).skip(9) {
        if pwr.is_finite() && pwr.min(1.0e120) > thresh {
            occ.push(z);
        }
    }
    if occ.is_empty() {
        vec![10, 11, 12]
    } else {
        occ
    }
}

/// Law 16: Upward-masking ceiling power (linear) for harmonic in band `z_m`.
pub fn anti_mud_upward_masking_ceiling(
    z_m: usize,
    occupied_bands: &[usize],
    bark_power_lin: &[f64],
) -> f64 {
    let p_m = bark_power_lin
        .get(z_m)
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(1.0e-18);
    let masker_spl_db = 10.0 * p_m.max(1.0e-18).log10() + 90.0;
    let mut min_ceil = f64::INFINITY;
    for &z_art in occupied_bands {
        let Some(p_art) = bark_power_lin
            .get(z_art)
            .copied()
            .filter(|v| v.is_finite() && *v > 0.0)
        else {
            continue;
        };
        let spread = schroeder_spreading_factor_spl(z_art, z_m, masker_spl_db);
        let cand = (LAW16_MAX_UPWARD_MASK_RATIO * p_art) / spread.max(1.0e-12);
        if cand.is_finite() && cand > 0.0 && cand < min_ceil {
            min_ceil = cand;
        }
    }
    if min_ceil.is_finite() && min_ceil > 0.0 {
        min_ceil
    } else {
        1.0e-6
    }
}

/// Law 16: Compute corridor target level in dB.
pub fn corridor_target_level_db(expected_db: f64, mask_floor_db: f64, ceiling_db: f64) -> f64 {
    let safe_expected = if expected_db.is_finite() {
        expected_db
    } else {
        -120.0
    };
    let safe_floor = if mask_floor_db.is_finite() {
        mask_floor_db
    } else {
        -120.0
    };
    let floor_target = safe_floor + LAW16_AUDIBILITY_FLOOR_OFFSET_DB;
    let target = safe_expected.max(floor_target);
    let out = if ceiling_db.is_finite() {
        target.min(ceiling_db)
    } else {
        target
    };
    if out.is_finite() {
        out
    } else {
        -120.0
    }
}

/// Law 16: Forward-masking delayed timbral bloom envelope.
pub fn delayed_timbral_bloom_envelope(
    t_s: f64,
    guard_s: f64,
    tau_bloom_s: f64,
    alpha_decay: f64,
) -> f64 {
    if !t_s.is_finite() || t_s <= 0.0 {
        return 0.0;
    }
    let guard = guard_s.max(0.0);
    let tau = tau_bloom_s.max(0.005);
    let alpha = alpha_decay.max(0.0);
    let attack_progress = (t_s - guard).max(0.0);
    let rise = 1.0 - (-attack_progress / tau).exp();
    let decay = (-alpha * t_s).exp();
    rise * decay
}

/// Law 16: Full 24-Bark simultaneous + `50 ms` forward temporal masking threshold `T_mask,dB`
/// combined with Terhardt ATH floor (Sec. 12.3 Eq. 595–602).
pub fn bark_masking_threshold_db(
    bark_power_lin: &[f64],
    prev_fwd_power_lin: &mut [f64; N_BARK],
    hop_dt_s: f64,
    spl_ref_offset_db: f64,
) -> [f64; N_BARK] {
    let dt = if hop_dt_s.is_finite() && hop_dt_s > 0.0 {
        hop_dt_s
    } else {
        0.010
    };
    let spl_off = if spl_ref_offset_db.is_finite() {
        spl_ref_offset_db
    } else {
        90.0
    };
    let decay = (-dt / LAW16_FORWARD_MASK_TAU_S).exp();
    let mut masker_spl = [0.0_f64; N_BARK];
    for (z, slot) in masker_spl.iter_mut().enumerate() {
        let p = bark_power_lin
            .get(z)
            .copied()
            .filter(|v| v.is_finite() && *v > 0.0)
            .map(|v| v.min(1.0e120))
            .unwrap_or(1.0e-18);
        *slot = 10.0 * p.max(1.0e-18).log10() + spl_off;
    }

    let mut out_db = [0.0_f64; N_BARK];
    for z_i in 0..N_BARK {
        let mut raw_sim = 0.0_f64;
        for (z_j, &spl_j) in masker_spl.iter().enumerate() {
            let p_j = bark_power_lin
                .get(z_j)
                .copied()
                .filter(|v| v.is_finite() && *v > 0.0)
                .map(|v| v.min(1.0e120))
                .unwrap_or(0.0);
            let contrib = p_j * schroeder_spreading_factor_spl(z_i, z_j, spl_j);
            if contrib.is_finite() {
                raw_sim += contrib;
            }
        }
        let e_sim = if raw_sim.is_finite() && raw_sim >= 0.0 {
            (0.25 * raw_sim).min(1.0e120)
        } else {
            1.0e120
        };
        let prev = if prev_fwd_power_lin[z_i].is_finite() && prev_fwd_power_lin[z_i] > 0.0 {
            prev_fwd_power_lin[z_i].min(1.0e120)
        } else {
            0.0
        };
        let f_z = e_sim.max(decay * prev).min(1.0e120);
        prev_fwd_power_lin[z_i] = if f_z.is_finite() && f_z >= 1.0e-15 {
            f_z
        } else {
            0.0
        };
        let ath_db = terhardt_ath_spl(BARK_CENTERS_HZ[z_i]) - spl_off;
        let mask_db = 10.0 * (e_sim + 0.32 * f_z + 1.0e-18).max(1.0e-18).log10();
        let combined = ath_db.max(mask_db);
        out_db[z_i] = if combined.is_finite() {
            combined
        } else {
            ath_db
        };
    }
    out_db
}

/// Law 17: Envelope-weighted instantaneous-phase coherent heterodyne detection statistic
/// `C_het,m` (Sec. 12.2 Eq. 570).
pub fn submasking_coherent_heterodyne_stat(
    y_obs: &[f64],
    amp_env: &[f64],
    inst_phase_rad: &[f64],
    local_noise_sigma: &[f64],
) -> f64 {
    let n = y_obs
        .len()
        .min(amp_env.len())
        .min(inst_phase_rad.len())
        .min(local_noise_sigma.len());
    if n == 0 {
        return 0.0;
    }
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    let mut denom_sq = 0.0_f64;
    for i in 0..n {
        let y = y_obs[i];
        let a = amp_env[i];
        let ph = inst_phase_rad[i];
        let sig = local_noise_sigma[i];
        if !(y.is_finite() && a.is_finite() && ph.is_finite() && sig.is_finite()) {
            continue;
        }
        let y_c = y.clamp(-1.0e6, 1.0e6);
        let a_pos = a.clamp(0.0, 1.0e6);
        let sig_c = sig.clamp(-1.0e6, 1.0e6);
        let (s, c) = ph.sin_cos();
        re += a_pos * y_c * c;
        im -= a_pos * y_c * s;
        denom_sq += a_pos * a_pos * sig_c * sig_c;
    }
    let num = re.hypot(im);
    let denom = (denom_sq + 1.0e-18).sqrt();
    if num.is_finite() && denom.is_finite() && denom > 0.0 {
        let stat = num / denom;
        if stat.is_finite() {
            stat
        } else {
            0.0
        }
    } else {
        0.0
    }
}

/// Law 17: Whole-note phase-locked heterodyne integration to extract carrier phase.
pub fn heterodyne_coherent_phase(
    signal: &[f64],
    f_carrier_hz: f64,
    sample_rate: f64,
    t_start_s: f64,
    t_end_s: f64,
) -> (f64, f64, f64) {
    if signal.is_empty()
        || !sample_rate.is_finite()
        || sample_rate <= 0.0
        || !f_carrier_hz.is_finite()
        || !t_start_s.is_finite()
        || !t_end_s.is_finite()
    {
        return (0.0, 1.0, 0.0);
    }
    let dt = 1.0 / sample_rate;
    let peak = signal
        .iter()
        .enumerate()
        .filter_map(|(n, &s)| {
            let t = (n as f64) * dt;
            if t >= t_start_s && t <= t_end_s && s.is_finite() {
                Some(s.abs())
            } else {
                None
            }
        })
        .fold(0.0_f64, f64::max);
    if peak <= 0.0 {
        return (0.0, 1.0, 0.0);
    }
    let scale = if peak > 1.0e6 { peak } else { 1.0 };
    let mut re_sum = 0.0_f64;
    let mut im_sum = 0.0_f64;
    let mut count = 0usize;

    for (n, &s) in signal.iter().enumerate() {
        let t = (n as f64) * dt;
        if t >= t_start_s && t <= t_end_s && s.is_finite() {
            let cycles = f_carrier_hz * t;
            let phi = if cycles.is_finite() {
                2.0 * PI * cycles.rem_euclid(1.0)
            } else {
                0.0
            };
            let s_norm = s / scale;
            re_sum += s_norm * phi.cos();
            im_sum -= s_norm * phi.sin();
            count += 1;
        }
    }

    if count == 0 {
        return (0.0, 1.0, 0.0);
    }
    let mag = re_sum.hypot(im_sum);
    if mag.is_finite() && mag > 1.0e-12 {
        let phase = im_sum.atan2(re_sum);
        let u_re = re_sum / mag;
        let u_im = im_sum / mag;
        (phase, u_re, u_im)
    } else {
        (0.0, 1.0, 0.0)
    }
}

/// Law 17: Classify inaudibility tier based on SMR and harmonic dropout pattern.
pub fn classify_inaudibility_tier(
    smr_db: f64,
    isolated_dropout: bool,
    global_brickwall: bool,
) -> InaudibilityTier {
    if global_brickwall {
        InaudibilityTier::Tier3GlobalCutoffOrDestructiveDamage
    } else if isolated_dropout {
        InaudibilityTier::Tier2IsolatedHarmonicDropout
    } else if smr_db < 0.0 {
        InaudibilityTier::Tier1SubMaskingBuriedTrace
    } else {
        InaudibilityTier::Tier2IsolatedHarmonicDropout
    }
}

/// Law 17: Passive stiff-string physical comb roll-off fallback power (dB).
pub fn fallback_physical_stiff_string_power(
    m: usize,
    f0_hz: f64,
    b_stiff: f64,
    xp: f64,
    anchor_db: f64,
) -> f64 {
    let m_f = m.max(1) as f64;
    let f0_safe = if f0_hz.is_finite() {
        f0_hz.max(0.0)
    } else {
        0.0
    };
    let f_hz = m_f * f0_safe;
    let b_safe = if b_stiff.is_finite() {
        b_stiff.max(0.0)
    } else {
        0.0
    };
    let anchor_safe = if anchor_db.is_finite() {
        anchor_db
    } else {
        -60.0
    };
    let stiff_disp = 1.0_f64.hypot(b_safe.sqrt() * m_f);
    let damp = (-0.00015 * f_hz * stiff_disp).exp();
    let comb = physical_comb_shape_db(m, xp);
    let out = anchor_safe + comb + 20.0 * damp.max(1.0e-12).log10();
    if out.is_finite() {
        out
    } else {
        anchor_safe
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_24_bark_filterbank_and_ath_behavior() {
        assert_eq!(freq_to_bark_idx(20.0), 0);
        assert_eq!(freq_to_bark_idx(1000.0), 8);
        assert_eq!(freq_to_bark_idx(18000.0), 23);

        let ath_1k = terhardt_ath_spl(1000.0);
        let ath_3k5 = terhardt_ath_spl(3500.0);
        let ath_15k = terhardt_ath_spl(15000.0);
        assert!(
            ath_3k5 < ath_1k,
            "ear should be most sensitive near 3.5 kHz"
        );
        assert!(ath_15k > ath_1k, "high frequencies require more SPL");

        for &fc in &BARK_CENTERS_HZ {
            let int_db = ath_internal_db(fc);
            assert!(int_db.is_finite() && int_db < 0.0);
        }
    }

    #[test]
    fn test_schroeder_spreading_asymmetry() {
        let upward = schroeder_spreading_factor(5, 3);
        let downward = schroeder_spreading_factor(3, 5);
        assert!(
            upward > downward,
            "upward spreading must be broader than steep downward masking"
        );
        let s_same = schroeder_spreading_factor(4, 4);
        assert!((s_same - 1.0).abs() < 1.0e-9);
    }

    #[test]
    fn test_law15_track_model_fitting_and_regularization() {
        let n_notes = 6;
        let max_m = 10;
        let obs_levels = vec![vec![-20.0; max_m]; n_notes];
        let mut obs_mask = vec![vec![true; max_m]; n_notes];
        for mask_row in obs_mask.iter_mut().take(n_notes) {
            mask_row[3] = false;
            mask_row[7] = false;
        }
        let f0_notes = vec![130.0, 146.0, 164.0, 174.0, 196.0, 220.0];

        let model =
            match fit_physics_regularized_track_model(&obs_levels, &obs_mask, &f0_notes, max_m) {
                Ok(m) => m,
                Err(e) => panic!("fit failed: {e}"),
            };

        assert!(model.xp_plucking >= 0.10 && model.xp_plucking <= 0.40);
        for &w in &model.body_weights {
            assert!(w.is_finite() && w.abs() < 25.0);
        }

        let pred = predict_track_harmonic_level(&model, 0, 4, 130.0, 0.0, max_m);
        assert!(pred.is_finite() && pred < 10.0 && pred > -60.0);
    }

    #[test]
    fn test_law16_anti_mud_ceiling_and_bloom_envelope() {
        let mut bark_p = vec![1.0e-6; N_BARK];
        bark_p[10] = 1.0e-3;
        bark_p[11] = 8.0e-4;
        bark_p[12] = 5.0e-4;

        let occ = occupied_articulation_bands(&bark_p);
        assert!(occ.contains(&10) || occ.contains(&11));

        let ceil_p = anti_mud_upward_masking_ceiling(2, &occ, &bark_p);
        assert!(ceil_p.is_finite() && ceil_p > 0.0);

        let env_snap = delayed_timbral_bloom_envelope(0.010, 0.006, 0.036, 1.0);
        let env_peak = delayed_timbral_bloom_envelope(0.040, 0.006, 0.036, 1.0);
        assert!(
            env_snap < env_peak * 0.40,
            "snap region must remain recessed before full bloom develops"
        );
    }

    #[test]
    fn test_law17_inaudibility_tier_and_fallback() {
        let t1 = classify_inaudibility_tier(-8.0, false, false);
        assert_eq!(t1, InaudibilityTier::Tier1SubMaskingBuriedTrace);

        let t3 = classify_inaudibility_tier(10.0, false, true);
        assert_eq!(t3, InaudibilityTier::Tier3GlobalCutoffOrDestructiveDamage);

        let fb = fallback_physical_stiff_string_power(8, 140.0, 4.0e-5, 0.22, -18.0);
        assert!(fb.is_finite() && fb < -18.0);
    }

    #[test]
    fn test_nan_inf_hardening() {
        assert_eq!(freq_to_bark_idx(f64::NAN), 0);
        assert_eq!(freq_to_bark_idx(f64::INFINITY), N_BARK - 1);
        assert!(terhardt_ath_spl(f64::NAN).is_finite());
        assert!(ath_internal_db(f64::INFINITY).is_finite());
        assert!(physical_comb_shape_db(0, 0.22).is_finite());
        assert!(physical_comb_shape_db(4, f64::NAN).is_finite());
        assert!(delayed_timbral_bloom_envelope(f64::NAN, 0.006, 0.036, 1.0).abs() < 1.0e-9);
        let (ph, re, im) = heterodyne_coherent_phase(&[], 200.0, 48000.0, 0.0, 0.5);
        assert_eq!((ph, re, im), (0.0, 1.0, 0.0));
        let extreme_model = fit_physics_regularized_track_model(
            &vec![vec![1.0e308; 4]; 4],
            &vec![vec![true; 4]; 4],
            &[110.0; 4],
            4,
        )
        .expect("extreme finite levels should clamp cleanly");
        assert!(extreme_model.note_bias_db.iter().all(|v| v.is_finite()));
        assert!(extreme_model.body_weights.iter().all(|v| v.is_finite()));
        let mut bark_inf = vec![1.0e-5; N_BARK];
        bark_inf[0] = f64::INFINITY;
        bark_inf[11] = 1.0e-2;
        assert!(occupied_articulation_bands(&bark_inf).contains(&11));
        let (ph_ext, re_ext, im_ext) =
            heterodyne_coherent_phase(&[0.5; 16], 1.0e308, 48_000.0, 0.0, 1.0);
        assert!(ph_ext.is_finite() && re_ext.is_finite() && im_ext.is_finite());
    }

    #[test]
    fn test_level_dependent_spreading_forward_masking_and_heterodyne_stat() {
        assert!((terhardt_upward_slope_db_per_bark(60.0) - (-11.5)).abs() < 1.0e-9);
        assert!((terhardt_upward_slope_db_per_bark(95.0) - (-9.4)).abs() < 1.0e-9);
        assert!((terhardt_upward_slope_db_per_bark(140.0) - (-7.0)).abs() < 1.0e-9);

        let mut fwd = [0.0_f64; N_BARK];
        let mut loud = [1.0e-9_f64; N_BARK];
        loud[4] = 1.0e-1;
        let t_active = bark_masking_threshold_db(&loud, &mut fwd, 0.010, 90.0);
        let quiet = [1.0e-9_f64; N_BARK];
        let t_post = bark_masking_threshold_db(&quiet, &mut fwd, 0.010, 90.0);
        assert!(t_post[4] > -40.0 && t_post[4] < t_active[4]);

        let n = 400usize;
        let fs = 16000.0;
        let mut ph = Vec::with_capacity(n);
        let mut y = Vec::with_capacity(n);
        let env = vec![1.0; n];
        let noise_sig = vec![0.05; n];
        for i in 0..n {
            let p = 2.0 * PI * 440.0 * (i as f64) / fs;
            ph.push(p);
            y.push(0.08 * p.cos());
        }
        let stat = submasking_coherent_heterodyne_stat(&y, &env, &ph, &noise_sig);
        assert!(stat > 10.0);
    }
}
