// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Isolated Track B Causal Acoustic Physics, Coupled-Modal Synthesis & Two-Lane Breakthrough Lab.
//!
//! Strictly separated from Track A (`vectracraft-mono`) per `.agents/AGENTS.md`
//! and `docs/research/ACOUSTIC_RESEARCH_CHARTER.md`.
//! Zero `.unwrap()` / `.expect()` calls; zero heap allocations inside sample-step methods.
//!
//! Equation citations map directly to `docs/MATH_SPEC.md` and `WHITEPAPER.md` (Laws 1–34).

#![forbid(unsafe_code)]

use std::f64::consts::PI;

pub mod acoustic_evolve_adapter;
pub mod auditor;
pub mod community_benchmark;
pub mod disentangle;
pub mod equal_depth_canvas;
pub mod evolve_gate;
pub mod four_layer_triangulation;
pub mod frontier;
pub mod ingest_router;
pub mod inpainting;
pub mod passivity;
pub mod pipeline;
pub mod real_recording_acoustic_guard_and_healer;
pub mod rosetta_swatches;
pub mod rosetta_v2_contract;
pub mod scvec_v2_engine;
pub mod soft_track_rerecorder;
pub mod study7;
pub mod study8;
pub mod study9;
pub mod vector_engine;

/// Explicit causal ontology prior preventing `One Sound, Two Causes` destruction
/// (`docs/MATH_SPEC.md` Law 6 & `docs/research/ACOUSTIC_RESEARCH_CHARTER.md`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CausalMode {
    KnownInstrumentRestoration { instrument_id: &'static str },
    ConservativeArtifactOnly,
    GenerativeInstrumentDesign,
}

/// Decision partition for physical consistency residuals (`02` Section 8.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResidualDecision {
    PhysicallyExplainable,
    CausallyAmbiguous,
    CredibleArtificialInterference,
}

/// `02` Section 1.2: Stiff string dispersion factor `sqrt(1 + B_stiff * m^2)`.
#[inline]
pub fn dispersion_string(mode_index: usize, b_stiff: f64) -> f64 {
    let b_safe = if b_stiff.is_finite() {
        b_stiff.max(0.0)
    } else {
        0.0
    };
    let m = mode_index as f64;
    let rad = 1.0 + b_safe * m * m;
    if rad.is_finite() {
        rad.sqrt()
    } else {
        1.0
    }
}

/// `02` Section 1.2: Wind/brass bore dispersion factor `1 + c1/m + c2*m^2`.
#[inline]
pub fn dispersion_bore(mode_index: usize, c1: f64, c2: f64) -> f64 {
    let c1_safe = if c1.is_finite() { c1 } else { 0.0 };
    let c2_safe = if c2.is_finite() { c2 } else { 0.0 };
    let m = (mode_index.max(1)) as f64;
    let ratio = 1.0 + c1_safe / m + c2_safe * m * m;
    if ratio.is_finite() {
        ratio
    } else {
        1.0
    }
}

/// `02` Section 1.2: Elastic bar / glass resonator frequency ratio `(lambda_m / lambda_1)^2`.
#[inline]
pub fn glass_modal_ratio(mode_index: usize) -> f64 {
    let m = mode_index.max(1) as f64;
    let l1 = 1.5 * PI;
    let lm = (m + 0.5) * PI;
    let r = lm / l1;
    r * r
}

/// Normalized sinc function `sin(pi * u) / (pi * u)`.
#[inline]
pub fn sinc(u: f64) -> f64 {
    if !u.is_finite() {
        return 0.0;
    }
    if u.abs() < 1.0e-12 {
        1.0
    } else {
        let x = PI * u;
        if !x.is_finite() {
            0.0
        } else {
            x.sin() / x
        }
    }
}

/// `02` Section 2.1: Pluck spatial comb and finite contact-width modal displacement amplitude.
pub fn pluck_modal_amplitude(mode_index: usize, x_p: f64, w_p: f64, length: f64, h0: f64) -> f64 {
    if mode_index == 0
        || !x_p.is_finite()
        || !w_p.is_finite()
        || !length.is_finite()
        || !h0.is_finite()
        || length <= 0.0
        || x_p <= 0.0
        || x_p >= length
    {
        return 0.0;
    }
    let m = mode_index as f64;
    let denom = m * m * PI * PI * x_p * (length - x_p);
    if !denom.is_finite() || denom <= 0.0 {
        return 0.0;
    }
    let base = (2.0 * h0 * length * length) / denom;
    let out = base * (m * PI * x_p / length).sin() * sinc(m * w_p.max(0.0) / (2.0 * length));
    if out.is_finite() {
        out
    } else {
        0.0
    }
}

/// `02` Section 2.2: Single magnetic pickup velocity-sensing spatial aperture gain.
pub fn pickup_velocity_gain(
    mode_index: usize,
    x_u: f64,
    w_u: f64,
    length: f64,
    omega_m: f64,
) -> f64 {
    if mode_index == 0
        || !x_u.is_finite()
        || !w_u.is_finite()
        || !length.is_finite()
        || !omega_m.is_finite()
        || length <= 0.0
        || x_u <= 0.0
        || x_u >= length
    {
        return 0.0;
    }
    let m = mode_index as f64;
    let out = omega_m * (m * PI * x_u / length).sin() * sinc(m * w_u.max(0.0) / (2.0 * length));
    if out.is_finite() {
        out
    } else {
        0.0
    }
}

/// `02` Section 6.1: Empirical-Bayes conservative partial shrinkage factor `beta_m(n)`.
pub fn partial_shrinkage_beta(
    beta_max: f64,
    w_taper: f64,
    p_defect: f64,
    sigma_obs_sq: f64,
    sigma_phys_sq: f64,
) -> f64 {
    if !beta_max.is_finite()
        || !w_taper.is_finite()
        || !p_defect.is_finite()
        || !sigma_obs_sq.is_finite()
        || !sigma_phys_sq.is_finite()
    {
        return 0.0;
    }
    let bmax = beta_max.clamp(0.0, 0.65);
    let w = w_taper.clamp(0.0, 1.0);
    let p = p_defect.clamp(0.0, 1.0);
    let vo = sigma_obs_sq.max(0.0);
    let vp = sigma_phys_sq.max(0.0);
    let den = vo + vp;
    if !den.is_finite() || den <= 1.0e-18 {
        return 0.0;
    }
    (bmax * w * p * (vo / den)).clamp(0.0, bmax)
}

/// `02` Section 6.1: Blend log-amplitude (dB) and complex unit-circle phase conservatively.
pub fn partial_interpolate_log_amp_phase(
    l_obs_db: f64,
    phi_obs: f64,
    l_phys_db: f64,
    phi_phys: f64,
    beta: f64,
) -> (f64, f64) {
    let obs_l = if l_obs_db.is_finite() { l_obs_db } else { 0.0 };
    let obs_phi = if phi_obs.is_finite() { phi_obs } else { 0.0 };
    let b = if beta.is_finite() {
        beta.clamp(0.0, 0.65)
    } else {
        0.0
    };
    if b == 0.0 || !l_phys_db.is_finite() || !phi_phys.is_finite() {
        return (obs_l, obs_phi);
    }
    let l_part = (1.0 - b) * obs_l + b * l_phys_db;
    let re = (1.0 - b) * obs_phi.cos() + b * phi_phys.cos();
    let im = (1.0 - b) * obs_phi.sin() + b * phi_phys.sin();
    let phi_part = if re.is_finite() && im.is_finite() && re.abs() + im.abs() > 1.0e-15 {
        im.atan2(re)
    } else {
        obs_phi
    };
    (if l_part.is_finite() { l_part } else { obs_l }, phi_part)
}

/// `02` Section 6.2: Residual synthesis injection preserving untouched regions (`mask == 0`).
pub fn inject_local_residual_delta(y_obs: &mut [f64], s_obs: &[f64], s_part: &[f64], mask: &[f64]) {
    let n = y_obs
        .len()
        .min(s_obs.len())
        .min(s_part.len())
        .min(mask.len());
    for i in 0..n {
        let w = mask[i];
        if y_obs[i].is_finite()
            && w.is_finite()
            && w != 0.0
            && s_part[i].is_finite()
            && s_obs[i].is_finite()
        {
            let diff = s_part[i] - s_obs[i];
            let delta = w * diff;
            let next = y_obs[i] + delta;
            if diff.is_finite() && delta.is_finite() && next.is_finite() {
                y_obs[i] = next;
            }
        }
    }
}

/// `02` Section 8.4: Evaluate physical consistency residuals and return decision partition.
pub fn evaluate_physical_residuals(
    r_passivity: f64,
    r_disp: f64,
    r_couple: f64,
    tau_phys: f64,
    tau_crit: f64,
    floor_gate_open: bool,
    secondary_body_in_ontology: bool,
) -> ResidualDecision {
    if floor_gate_open && (r_passivity > tau_crit || r_disp > tau_crit) {
        return ResidualDecision::CredibleArtificialInterference;
    }
    if r_passivity <= tau_phys && r_disp <= tau_phys && r_couple <= tau_phys {
        return ResidualDecision::PhysicallyExplainable;
    }
    // Uncertified residuals above tau_phys (including missing secondary body ontology
    // or closed floor_gate_open) must remain CausallyAmbiguous.
    let _ = secondary_body_in_ontology;
    ResidualDecision::CausallyAmbiguous
}

/// Passive modal description for resonator body A or B (`02` Section 8.1).
#[derive(Clone, Debug)]
pub struct ModalBodyConfig {
    pub mass: Vec<f64>,
    pub omega: Vec<f64>,
    pub alpha: Vec<f64>,
    pub psi_couple: Vec<f64>,
    pub psi_pickup: Vec<f64>,
}

/// `02` Section 8.1–8.3: Two-system coupled modal resonator using the unconditionally passive
/// trapezoidal (midpoint) rule with exact `O(M_A + M_B)` Sherman-Morrison rank-1 solve.
///
/// Zero heap allocations occur inside `step_sample()`.
#[derive(Clone, Debug)]
pub struct CoupledModalResonator {
    sample_rate: f64,
    dt: f64,
    n_a: usize,
    n_total: usize,
    k_c: f64,
    d_c: f64,
    mass: Vec<f64>,
    d_diag: Vec<f64>,
    k_diag: Vec<f64>,
    gamma: Vec<f64>,
    psi_pickup_a: Vec<f64>,
    psi_pickup_b: Vec<f64>,
    q: Vec<f64>,
    v: Vec<f64>,
    f_prev: Vec<f64>,
    rhs: Vec<f64>,
    lam_inv: Vec<f64>,
    lam_inv_gamma: Vec<f64>,
    denom: f64,
    c_gamma: f64,
}

impl CoupledModalResonator {
    /// Construct a validated strictly passive coupled-modal resonator.
    pub fn new(
        sample_rate: f64,
        body_a: &ModalBodyConfig,
        body_b: &ModalBodyConfig,
        k_c: f64,
        d_c: f64,
    ) -> Result<Self, &'static str> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 {
            return Err("sample_rate must be finite and positive");
        }
        if !k_c.is_finite() || k_c < 0.0 || !d_c.is_finite() || d_c < 0.0 {
            return Err("coupling stiffness and damping must be finite and non-negative");
        }
        let n_a = body_a.mass.len();
        let n_b = body_b.mass.len();
        if n_a == 0
            || body_a.omega.len() != n_a
            || body_a.alpha.len() != n_a
            || body_a.psi_couple.len() != n_a
            || body_a.psi_pickup.len() != n_a
            || body_b.omega.len() != n_b
            || body_b.alpha.len() != n_b
            || body_b.psi_couple.len() != n_b
            || body_b.psi_pickup.len() != n_b
        {
            return Err("modal body array lengths must match");
        }
        let n_total = n_a + n_b;
        let mut mass = Vec::with_capacity(n_total);
        let mut d_diag = Vec::with_capacity(n_total);
        let mut k_diag = Vec::with_capacity(n_total);
        let mut gamma = Vec::with_capacity(n_total);

        for i in 0..n_a {
            let m = body_a.mass[i];
            let w = body_a.omega[i];
            let a = body_a.alpha[i];
            let pc = body_a.psi_couple[i];
            let pp = body_a.psi_pickup[i];
            if !m.is_finite()
                || m <= 0.0
                || !w.is_finite()
                || w <= 0.0
                || !a.is_finite()
                || a < 0.0
                || !pc.is_finite()
                || !pp.is_finite()
            {
                return Err("body_a modal parameters invalid");
            }
            let d_i = 2.0 * m * a;
            let k_i = m * w * w;
            if !d_i.is_finite() || !k_i.is_finite() {
                return Err("body_a derived modal damping or stiffness overflow");
            }
            mass.push(m);
            d_diag.push(d_i);
            k_diag.push(k_i);
            gamma.push(pc);
        }
        for i in 0..n_b {
            let m = body_b.mass[i];
            let w = body_b.omega[i];
            let a = body_b.alpha[i];
            let pc = body_b.psi_couple[i];
            let pp = body_b.psi_pickup[i];
            if !m.is_finite()
                || m <= 0.0
                || !w.is_finite()
                || w <= 0.0
                || !a.is_finite()
                || a < 0.0
                || !pc.is_finite()
                || !pp.is_finite()
            {
                return Err("body_b modal parameters invalid");
            }
            let d_i = 2.0 * m * a;
            let k_i = m * w * w;
            if !d_i.is_finite() || !k_i.is_finite() {
                return Err("body_b derived modal damping or stiffness overflow");
            }
            mass.push(m);
            d_diag.push(d_i);
            k_diag.push(k_i);
            gamma.push(-pc);
        }

        let mut res = Self {
            sample_rate,
            dt: 1.0 / sample_rate,
            n_a,
            n_total,
            k_c,
            d_c,
            mass,
            d_diag,
            k_diag,
            gamma,
            psi_pickup_a: body_a.psi_pickup.clone(),
            psi_pickup_b: body_b.psi_pickup.clone(),
            q: vec![0.0; n_total],
            v: vec![0.0; n_total],
            f_prev: vec![0.0; n_total],
            rhs: vec![0.0; n_total],
            lam_inv: vec![0.0; n_total],
            lam_inv_gamma: vec![0.0; n_total],
            denom: 1.0,
            c_gamma: 0.0,
        };
        res.recompute_sherman_morrison(k_c, d_c)?;
        Ok(res)
    }

    fn recompute_sherman_morrison(&mut self, k_c: f64, d_c: f64) -> Result<(), &'static str> {
        let dt = self.dt;
        let dt2_4 = 0.25 * dt * dt;
        let new_c_gamma = 0.5 * dt * d_c + dt2_4 * k_c;
        if !new_c_gamma.is_finite() || new_c_gamma < 0.0 {
            return Err("coupling operator scalar overflow");
        }
        let mut new_lam_inv = Vec::with_capacity(self.n_total);
        let mut new_lam_inv_gamma = Vec::with_capacity(self.n_total);
        let mut g_li_g = 0.0;
        for i in 0..self.n_total {
            let lam = self.mass[i] + 0.5 * dt * self.d_diag[i] + dt2_4 * self.k_diag[i];
            if !lam.is_finite() || lam <= 0.0 {
                return Err("modal diagonal operator invalid or overflowed");
            }
            let inv = 1.0 / lam;
            let lig = inv * self.gamma[i];
            let contrib = self.gamma[i] * lig;
            if !inv.is_finite() || !lig.is_finite() || !contrib.is_finite() {
                return Err("sherman-morrison inverse operator overflow");
            }
            new_lam_inv.push(inv);
            new_lam_inv_gamma.push(lig);
            g_li_g += contrib;
        }
        let new_denom = 1.0 + new_c_gamma * g_li_g;
        if !g_li_g.is_finite() || !new_denom.is_finite() || new_denom <= 0.0 {
            return Err("sherman-morrison denominator invalid or overflowed");
        }
        self.k_c = k_c;
        self.d_c = d_c;
        self.c_gamma = new_c_gamma;
        self.lam_inv = new_lam_inv;
        self.lam_inv_gamma = new_lam_inv_gamma;
        self.denom = new_denom;
        Ok(())
    }

    /// Safely update passive coupling `(k_c >= 0, d_c >= 0)` without state reset.
    pub fn set_coupling(&mut self, k_c: f64, d_c: f64) -> Result<(), &'static str> {
        if !k_c.is_finite() || k_c < 0.0 || !d_c.is_finite() || d_c < 0.0 {
            return Err("coupling parameters must be finite and non-negative");
        }
        self.recompute_sherman_morrison(k_c, d_c)
    }

    /// Inject an initial pluck displacement onto body A without clearing existing energy.
    pub fn excite_body_a_displacement(&mut self, dq_a: &[f64]) {
        let n = self.n_a.min(dq_a.len());
        for (q_slot, &dq) in self.q.iter_mut().zip(dq_a.iter()).take(n) {
            if dq.is_finite() {
                let next_q = *q_slot + dq.clamp(-1.0e6, 1.0e6);
                *q_slot = if next_q.is_finite() {
                    next_q.clamp(-1.0e6, 1.0e6)
                } else {
                    0.0
                };
            }
        }
    }

    /// Advance one audio sample using the exact `O(M_A + M_B)` Sherman-Morrison solve
    /// (`02` Section 8.3) and return mixed readout `g_a * y_a + g_b * y_b`.
    pub fn step_sample(&mut self, f_ext_a: &[f64], g_a: f64, g_b: f64) -> f64 {
        let dt = self.dt;
        let dt2_4 = 0.25 * dt * dt;

        // Compute gamma^T q and gamma^T v for rank-1 K and D contributions.
        let mut gq = 0.0;
        let mut gv = 0.0;
        for i in 0..self.n_total {
            if !self.q[i].is_finite() {
                self.q[i] = 0.0;
            }
            if !self.v[i].is_finite() {
                self.v[i] = 0.0;
            }
            gq += self.gamma[i] * self.q[i];
            gv += self.gamma[i] * self.v[i];
        }

        // rhs = (M - dt/2 D - dt^2/4 K) v^n - dt K q^n + dt/2 (f^n + f^{n+1})
        let mut g_li_r = 0.0;
        for i in 0..self.n_total {
            let f_next = if i < self.n_a {
                let raw = f_ext_a.get(i).copied().unwrap_or(0.0);
                if raw.is_finite() {
                    raw.clamp(-1.0e6, 1.0e6)
                } else {
                    0.0
                }
            } else {
                0.0
            };
            let diag_coeff = self.mass[i] - 0.5 * dt * self.d_diag[i] - dt2_4 * self.k_diag[i];
            let diag_part = diag_coeff * self.v[i] - dt * self.k_diag[i] * self.q[i];
            let rank1_part =
                -self.c_gamma * self.gamma[i] * gv - dt * self.k_c * self.gamma[i] * gq;
            let force_part = 0.5 * dt * (self.f_prev[i] + f_next);
            let r_raw = diag_part + rank1_part + force_part;
            let r = if r_raw.is_finite() { r_raw } else { 0.0 };
            self.rhs[i] = r;
            self.f_prev[i] = f_next;
            g_li_r += self.gamma[i] * self.lam_inv[i] * r;
        }

        let scale_raw = (self.c_gamma * g_li_r) / self.denom;
        let scale = if scale_raw.is_finite() {
            scale_raw
        } else {
            0.0
        };
        let mut ya = 0.0;
        let mut yb = 0.0;
        for i in 0..self.n_total {
            let v_raw = self.lam_inv[i] * self.rhs[i] - scale * self.lam_inv_gamma[i];
            let v_new = if !v_raw.is_finite() || v_raw.abs() < 1.0e-15 {
                0.0
            } else {
                v_raw.clamp(-1.0e12, 1.0e12)
            };
            let q_raw = self.q[i] + 0.5 * dt * (self.v[i] + v_new);
            self.q[i] = if !q_raw.is_finite() || q_raw.abs() < 1.0e-15 {
                0.0
            } else {
                q_raw.clamp(-1.0e12, 1.0e12)
            };
            self.v[i] = v_new;
            if i < self.n_a {
                ya += self.psi_pickup_a[i] * v_new;
            } else {
                yb += self.psi_pickup_b[i - self.n_a] * v_new;
            }
        }
        let ga = if g_a.is_finite() { g_a } else { 0.0 };
        let gb = if g_b.is_finite() { g_b } else { 0.0 };
        let out = ga * ya + gb * yb;
        if out.is_finite() && out.abs() >= 1.0e-15 {
            out
        } else {
            0.0
        }
    }

    /// `02` Section 8.2: Exact total stored mechanical energy `E(t) >= 0`.
    pub fn total_energy(&self) -> f64 {
        let mut e = 0.0;
        let mut du = 0.0;
        for i in 0..self.n_total {
            let vi = if self.v[i].is_finite() {
                self.v[i]
            } else {
                0.0
            };
            let qi = if self.q[i].is_finite() {
                self.q[i]
            } else {
                0.0
            };
            e += 0.5 * self.mass[i] * vi * vi;
            e += 0.5 * self.k_diag[i] * qi * qi;
            du += self.gamma[i] * qi;
        }
        let total = e + 0.5 * self.k_c * du * du;
        if total.is_finite() && total >= 0.0 {
            total
        } else {
            0.0
        }
    }

    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }
}

/// `02` Section 8.4: Hertzian nonlinear felt-hammer force law (piano attack operator).
#[inline]
pub fn felt_hammer_force(
    y_hammer: f64,
    v_hammer: f64,
    y_string: f64,
    v_string: f64,
    k_h: f64,
    p_h: f64,
    tau_felt: f64,
) -> f64 {
    if !y_hammer.is_finite()
        || !v_hammer.is_finite()
        || !y_string.is_finite()
        || !v_string.is_finite()
        || !k_h.is_finite()
        || !p_h.is_finite()
        || !tau_felt.is_finite()
    {
        return 0.0;
    }
    let comp = y_hammer - y_string;
    if !comp.is_finite() || comp <= 0.0 || k_h <= 0.0 {
        return 0.0;
    }
    let rel_vel = v_hammer - v_string;
    let hyst = (1.0 + tau_felt.max(0.0) * rel_vel).max(0.0);
    let force = k_h * comp.powf(p_h.clamp(2.2, 3.5)) * hyst;
    if force.is_finite() {
        force
    } else {
        0.0
    }
}

/// Constant-Q bandpass formant biquad (Direct Form II Transposed, passive peak-normalized).
/// Used for continuous vocal formant shaping in the Milestone M4 four-ontology preset.
#[derive(Clone, Debug)]
pub struct FormantBiquad {
    sample_rate: f64,
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl FormantBiquad {
    pub fn new(sample_rate: f64, center_hz: f64, q: f64) -> Result<Self, &'static str> {
        if !sample_rate.is_finite() || !(100.0..=1.0e9).contains(&sample_rate) {
            return Err("sample_rate must be finite within 100.0..=1.0e9 Hz");
        }
        let mut f = Self {
            sample_rate,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        f.set_params(center_hz, q);
        Ok(f)
    }

    pub fn set_params(&mut self, center_hz: f64, q: f64) {
        let sr = if self.sample_rate.is_finite() && (100.0..=1.0e9).contains(&self.sample_rate) {
            self.sample_rate
        } else {
            48_000.0
        };
        let safe_hz = if center_hz.is_finite() {
            center_hz
        } else {
            520.0
        };
        let safe_q = if q.is_finite() { q } else { 5.5 };
        let hi = (0.45 * sr).max(1.0).min(0.49 * sr);
        let lo = 40.0_f64.min(hi);
        let fc = safe_hz.clamp(lo, hi);
        let q_clamped = safe_q.clamp(0.5, 24.0);
        let w0 = 2.0 * PI * (fc / sr);
        if !w0.is_finite() || !(0.0..PI).contains(&w0) {
            self.b0 = 0.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let alpha = w0.sin() / (2.0 * q_clamped);
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b1 = 0.0;
        self.b2 = -alpha / a0;
        self.a1 = (-2.0 * w0.cos()) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    #[inline]
    pub fn process_sample(&mut self, x: f64) -> f64 {
        let x_safe = if x.is_finite() {
            x.clamp(-1.0e6, 1.0e6)
        } else {
            0.0
        };
        let y_raw = self.b0 * x_safe + self.z1;
        let y = if !y_raw.is_finite() || y_raw.abs() < 1.0e-15 {
            0.0
        } else {
            y_raw
        };
        let next_z1 = self.b1 * x_safe - self.a1 * y + self.z2;
        let next_z2 = self.b2 * x_safe - self.a2 * y;
        self.z1 = if !next_z1.is_finite() || next_z1.abs() < 1.0e-15 {
            0.0
        } else {
            next_z1
        };
        self.z2 = if !next_z2.is_finite() || next_z2.abs() < 1.0e-15 {
            0.0
        } else {
            next_z2
        };
        y
    }
}

/// Milestone M4: Four-ontology composable physical instrument preset:
/// 1. Bowed/plucked stiff cello string (`body_a`)
/// 2. Secondary inharmonic glass shell (`body_b`)
/// 3. Nonlinear Hertzian felt-hammer excitation (`felt_hammer_force`)
/// 4. Continuous parallel vocal formant filterbank (`f1`, `f2`)
#[derive(Clone, Debug)]
pub struct FourOntologySynth {
    resonator: CoupledModalResonator,
    hammer_y: f64,
    hammer_v: f64,
    hammer_mass: f64,
    hammer_k: f64,
    hammer_p: f64,
    hammer_tau: f64,
    formant_1: FormantBiquad,
    formant_2: FormantBiquad,
    f_ext: [f64; 6],
    n_a: usize,
}

impl FourOntologySynth {
    pub fn new(sample_rate: f64, f0_hz: f64, k_c: f64, d_c: f64) -> Result<Self, &'static str> {
        if !f0_hz.is_finite() || f0_hz <= 0.0 {
            return Err("f0_hz must be finite and positive");
        }
        let f0 = f0_hz.clamp(40.0, 2000.0);
        let n_a = 6;
        let omega_a: Vec<f64> = (1..=n_a)
            .map(|m| 2.0 * PI * f0 * m as f64 * dispersion_string(m, 3.8e-5))
            .collect();
        let body_a = ModalBodyConfig {
            mass: vec![1.0; n_a],
            omega: omega_a,
            alpha: vec![0.45, 0.72, 1.05, 1.45, 1.95, 2.55],
            psi_couple: vec![0.25, 0.42, 0.50, 0.38, 0.30, 0.22],
            psi_pickup: (1..=n_a).map(|m| (m as f64 * PI * 0.14).sin()).collect(),
        };
        let n_b = 4;
        let body_b = ModalBodyConfig {
            mass: vec![1.35; n_b],
            omega: (1..=n_b)
                .map(|k| 2.0 * PI * (f0 * 2.0) * glass_modal_ratio(k))
                .collect(),
            alpha: vec![0.22, 0.36, 0.55, 0.80],
            psi_couple: vec![0.28, 0.40, 0.32, 0.18],
            psi_pickup: vec![0.40, 0.35, 0.22, 0.14],
        };
        let resonator = CoupledModalResonator::new(sample_rate, &body_a, &body_b, k_c, d_c)?;
        Ok(Self {
            resonator,
            hammer_y: -0.002,
            hammer_v: 0.0,
            hammer_mass: 0.012,
            hammer_k: 4.5e7,
            hammer_p: 2.5,
            hammer_tau: 1.5e-4,
            formant_1: FormantBiquad::new(sample_rate, 520.0, 5.5)?,
            formant_2: FormantBiquad::new(sample_rate, 1450.0, 6.5)?,
            f_ext: [0.0; 6],
            n_a,
        })
    }

    pub fn strike_hammer(&mut self, velocity: f64) {
        self.hammer_y = 0.0;
        self.hammer_v = if velocity.is_finite() {
            velocity.clamp(0.0, 8.0)
        } else {
            0.0
        };
    }

    pub fn set_coupling(&mut self, k_c: f64, d_c: f64) -> Result<(), &'static str> {
        self.resonator.set_coupling(k_c, d_c)
    }

    pub fn set_formants(&mut self, f1_hz: f64, f2_hz: f64) {
        self.formant_1.set_params(f1_hz, 5.5);
        self.formant_2.set_params(f2_hz, 6.5);
    }

    /// Zero-allocation sample step returning `(dry_coupled, formant_shaped)`.
    pub fn step_sample(&mut self, g_a: f64, g_b: f64, formant_mix: f64) -> (f64, f64) {
        let dt = 1.0 / self.resonator.sample_rate();
        let mut y_str = 0.0;
        let mut v_str = 0.0;
        for i in 0..self.n_a {
            let w = self.resonator.psi_pickup_a[i];
            y_str += w * self.resonator.q[i];
            v_str += w * self.resonator.v[i];
        }
        let fh = felt_hammer_force(
            self.hammer_y,
            self.hammer_v,
            y_str,
            v_str,
            self.hammer_k,
            self.hammer_p,
            self.hammer_tau,
        );
        // Clamp impulse force numerically to keep discrete hammer bounce bounded.
        let fh_safe = fh.clamp(0.0, 2.0e3);
        let a_h = -fh_safe / self.hammer_mass;
        self.hammer_v += dt * a_h;
        self.hammer_y += dt * self.hammer_v;
        if self.hammer_y < -0.05 {
            self.hammer_y = -0.05;
            self.hammer_v = 0.0;
        }
        for i in 0..self.n_a {
            self.f_ext[i] = fh_safe * self.resonator.psi_pickup_a[i];
        }
        let dry = self
            .resonator
            .step_sample(&self.f_ext[..self.n_a], g_a, g_b);
        let wet1 = self.formant_1.process_sample(dry);
        let wet2 = self.formant_2.process_sample(dry);
        let wet = 0.6 * wet1 + 0.4 * wet2;
        let m = if formant_mix.is_finite() {
            formant_mix.clamp(0.0, 1.0)
        } else {
            0.0
        };
        (dry, (1.0 - m) * dry + m * wet)
    }

    pub fn total_mechanical_energy(&self) -> f64 {
        self.resonator.total_energy()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coupled_modal_resonator_is_strictly_passive_in_free_decay() {
        let body_a = ModalBodyConfig {
            mass: vec![1.0; 4],
            omega: (1..=4)
                .map(|m| 2.0 * PI * 130.81 * m as f64 * dispersion_string(m, 4.0e-5))
                .collect(),
            alpha: vec![0.4, 0.7, 1.1, 1.6],
            psi_couple: vec![0.2, 0.35, 0.5, 0.6],
            psi_pickup: vec![0.3, 0.5, 0.4, 0.2],
        };
        let body_b = ModalBodyConfig {
            mass: vec![1.2; 3],
            omega: (1..=3)
                .map(|k| 2.0 * PI * 260.0 * glass_modal_ratio(k))
                .collect(),
            alpha: vec![0.2, 0.35, 0.55],
            psi_couple: vec![0.25, 0.4, 0.3],
            psi_pickup: vec![0.4, 0.3, 0.2],
        };
        let mut res = match CoupledModalResonator::new(48_000.0, &body_a, &body_b, 8_000.0, 2.5) {
            Ok(r) => r,
            Err(e) => panic!("resonator init failed: {e}"),
        };
        res.excite_body_a_displacement(&[0.01, -0.005, 0.003, -0.001]);
        let mut e_prev = res.total_energy();
        let zeros: [f64; 4] = [0.0; 4];
        for _ in 0..4_800 {
            let y = res.step_sample(&zeros, 1.0, 0.5);
            assert!(y.is_finite());
            let e_now = res.total_energy();
            assert!(
                e_now <= e_prev * (1.0 + 1.0e-12),
                "energy grew: {e_now} > {e_prev}"
            );
            e_prev = e_now;
        }
    }

    #[test]
    fn evaluate_physical_residuals_never_defaults_uncertain_cases_to_explainable() {
        assert_eq!(
            evaluate_physical_residuals(0.5, 0.1, 0.1, 0.2, 1.0, true, false),
            ResidualDecision::CausallyAmbiguous
        );
        assert_eq!(
            evaluate_physical_residuals(1.5, 0.1, 0.1, 0.2, 1.0, false, false),
            ResidualDecision::CausallyAmbiguous
        );
        assert_eq!(
            evaluate_physical_residuals(0.1, 0.1, 0.9, 0.2, 1.0, true, true),
            ResidualDecision::CausallyAmbiguous
        );
        assert_eq!(
            evaluate_physical_residuals(0.1, 0.1, 0.1, 0.2, 1.0, true, true),
            ResidualDecision::PhysicallyExplainable
        );
        assert_eq!(
            evaluate_physical_residuals(1.5, 0.1, 0.1, 0.2, 1.0, true, false),
            ResidualDecision::CredibleArtificialInterference
        );
    }

    #[test]
    fn four_ontology_synth_is_deterministic_and_bounded_under_extreme_sweeps() {
        let run = || -> Vec<f64> {
            let mut s = match FourOntologySynth::new(48_000.0, 130.81, 4_000.0, 2.0) {
                Ok(v) => v,
                Err(e) => panic!("synth init failed: {e}"),
            };
            s.strike_hammer(1.8);
            let mut out = Vec::with_capacity(2_400);
            for n in 0..2_400 {
                if n == 600 {
                    let _ = s.set_coupling(50_000.0, 0.5);
                    s.set_formants(740.0, 1180.0);
                } else if n == 1_200 {
                    let _ = s.set_coupling(0.0, 0.0);
                    s.set_formants(310.0, 2250.0);
                    s.strike_hammer(1.2);
                }
                let (_dry, shaped) = s.step_sample(0.8, 0.5, 0.45);
                assert!(shaped.is_finite() && shaped.abs() < 1.0e4);
                out.push(shaped);
            }
            out
        };
        let a = run();
        let b = run();
        assert_eq!(a, b);
    }

    #[test]
    fn partial_shrinkage_hammer_and_resonator_guard_non_finite_inputs() {
        assert_eq!(partial_shrinkage_beta(f64::NAN, 1.0, 1.0, 1.0, 1.0), 0.0);
        assert_eq!(partial_shrinkage_beta(0.5, f64::NAN, 1.0, 1.0, 1.0), 0.0);
        assert_eq!(
            partial_shrinkage_beta(0.5, 1.0, f64::INFINITY, 1.0, 1.0),
            0.0
        );

        let mut s = match FourOntologySynth::new(48_000.0, 130.81, 4_000.0, 2.0) {
            Ok(v) => v,
            Err(e) => panic!("synth init failed: {e}"),
        };
        s.strike_hammer(f64::NAN);
        assert!(s.hammer_v.is_finite() && s.hammer_v == 0.0);
        let (dry, shaped) = s.step_sample(0.8, 0.5, 0.45);
        assert!(dry.is_finite() && shaped.is_finite());
        assert!(s.hammer_v.is_finite() && s.hammer_y.is_finite());

        s.strike_hammer(1.5);
        let (dry2, shaped2) = s.step_sample(0.8, 0.5, 0.45);
        assert!(dry2.is_finite() && shaped2.is_finite());

        assert_eq!(dispersion_string(0, f64::INFINITY), 1.0);
        assert_eq!(dispersion_string(2, f64::NAN), 1.0);
        assert_eq!(dispersion_bore(1, f64::NAN, 0.0), 1.0);
        assert_eq!(dispersion_bore(2, 0.0, f64::INFINITY), 1.0);
    }

    #[test]
    fn residual_delta_overflow_and_sub_hertz_formant_biquad_are_rejected_cleanly() {
        let mut y_obs = [0.5_f64];
        inject_local_residual_delta(&mut y_obs, &[-1.0e308], &[1.0e308], &[1.0]);
        assert_eq!(y_obs, [0.5_f64]);

        assert!(FormantBiquad::new(1.0e-305, 520.0, 5.5).is_err());
        assert!(FormantBiquad::new(99.0, 520.0, 5.5).is_err());
    }
}
