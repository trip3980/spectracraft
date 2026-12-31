// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Pure-Mono 4-Stage Acoustic Vector Solidification & DaVinci Logarithmic Zone Grading Engine.
//!
//! Implements Laws 25, 27, and 28 with 0.0% raw audio passthrough, zero synthetic noise brushes,
//! and strict 1-channel pure-mono output:
//! 1. **Stage 1 (`ResidualHdrPeeler`)**: Multi-scale exact Partition-of-Unity time-domain
//!    orthogonal Gabor wave peeling (up to 400 waves/slice) with cross-slice pitch-persistence
//!    Breiman Non-Negative Garrote shrinkage and soloable discarded trash-bin residual output.
//! 2. **Stage 2 & 3 (`RosettaBiharmonicHealer`)**: Selective anchor-preserving fourth-order
//!    screened biharmonic dropout healing (`mu u'''' - u'' + lam u = rhs_phys`) matching boundary
//!    value and slope (`C^1`) plus Fletcher/Traube/Woodhouse upper-harmonic bandwidth completion.
//! 3. **Stage 4 (`DaVinciAcousticZoneGrader` & `PassiveMonoSympatheticBody`)**: Blackmagic DaVinci
//!    Intermediate logarithmic transfer space, edge-preserving sustain-base vs. pluck-detail split,
//!    Hable filmic soft-knee S-curve zone grading, and unconditionally passive `O(N + B)` centered
//!    mono Sherman-Morrison wooden body and sympathetic open-string coupling.

#![forbid(unsafe_code)]

use super::{InstrumentBookPrior, PhysicalDispersionLaw, PianoScaleParameters};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

const DI_A: f64 = 0.0075;
const DI_B: f64 = 7.0;
const DI_C: f64 = 0.07329248;
const DI_M: f64 = 10.44426855;
const DI_LIN_CUT: f64 = 0.00262409;
const DI_LOG_CUT: f64 = 0.02740668;

/// Flushes non-finite values and ultra-quiet recursive subnormal tails (`|x| < 1.0e-15`, `-300 dBFS`)
/// deterministically to `+0.0` under `#![forbid(unsafe_code)]`, preventing x86 denormal microcode spikes.
#[inline]
fn flush_subnormal_f64(x: f64) -> f64 {
    if x.is_finite() && x.abs() >= 1.0e-15 {
        x
    } else {
        0.0
    }
}

/// Four clean musician-facing grading controls for the ArtCraft 3-pane inspector,
/// paired with the one-click discarded trash-bin solo audition switch.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HdrSolidGradingControls {
    /// Preserves or accentuates 2-ms transient pluck/hammer edge detail (`0.5..=1.8`, default `1.06`).
    pub pluck_snap: f64,
    /// Scales Rosetta-Stone upper-harmonic bandwidth completion (`0.0..=2.0`, default `1.00`).
    pub overtone_shimmer: f64,
    /// Scales passive wooden soundboard and sympathetic open-string depth (`0.0..=1.5`, default `0.35`).
    pub wooden_body_depth: f64,
    /// Adjusts Rayleigh/Garrote floor threshold multiplier (`0.6..=2.2`, default `1.00`).
    pub floor_depth: f64,
    /// Midtone logarithmic fullness boost in DaVinci Intermediate zone units (`-0.08..=0.08`, default `0.028`).
    pub midtone_fullness_zone: f64,
    /// Known or detected brickwall high-frequency cutoff in Hz (`0.0` disables upper completion).
    pub damaged_cutoff_hz: f64,
    /// Optional temporal dropout interval `[start_s, end_s]` to heal via 4th-order biharmonic ODE.
    pub dropout_window_s: Option<[f64; 2]>,
    /// Maximum orthogonal waves peeled per slice (`16..=400`, default `128`).
    pub max_waves_per_slice: usize,
    /// When `true`, outputs the subtracted unpitched trash-bin residual for human ear verification.
    pub solo_discarded_trash_bin: bool,
}

impl Default for HdrSolidGradingControls {
    fn default() -> Self {
        Self {
            pluck_snap: 1.06,
            overtone_shimmer: 1.00,
            wooden_body_depth: 0.35,
            floor_depth: 1.00,
            midtone_fullness_zone: 0.028,
            damaged_cutoff_hz: 0.0,
            dropout_window_s: None,
            max_waves_per_slice: 128,
            solo_discarded_trash_bin: false,
        }
    }
}

/// Telemetry proving passivity, atom counts, and trash-bin floor separation for a solidified render.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HdrSolidTelemetry {
    pub peeled_shadow_atoms: usize,
    pub peeled_highlight_atoms: usize,
    pub healed_upper_partials: usize,
    pub trash_bin_rms_dbfs: f64,
    pub max_passive_energy_delta: f64,
}

/// Single extracted Gabor cosine wave atom `(freq_hz, amp, phase_rad, whitened_snr)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeeledWaveAtom {
    pub freq_hz: f64,
    pub amp: f64,
    pub phase_rad: f64,
    pub snr: f64,
}

/// Encodes relative linear acoustic envelope `lin_l >= 0` into Blackmagic DaVinci Intermediate log space.
#[inline]
pub fn davinci_intermediate_encode(lin_l: f64) -> f64 {
    let x = if lin_l.is_finite() {
        lin_l.max(0.0)
    } else {
        0.0
    };
    if x <= DI_LIN_CUT {
        x * DI_M
    } else {
        ((x + DI_A).log2() + DI_B) * DI_C
    }
}

/// Decodes Blackmagic DaVinci Intermediate log value `v_log >= 0` back to linear amplitude scale.
#[inline]
pub fn davinci_intermediate_decode(v_log: f64) -> f64 {
    let v = if v_log.is_finite() {
        v_log.clamp(0.0, 75.0)
    } else {
        0.0
    };
    if v <= DI_LOG_CUT {
        v / DI_M
    } else {
        2.0_f64.powf(v / DI_C - DI_B) - DI_A
    }
}

/// John Hable (2010) rational toe-and-shoulder filmic S-curve preventing highlight harshness.
#[inline]
pub fn hable_filmic_s_curve(x_in: f64) -> f64 {
    let x = if x_in.is_finite() { x_in.max(0.0) } else { 0.0 };
    let (a, b, c, d, e, f) = (0.15, 0.50, 0.10, 0.20, 0.02, 0.30);
    if x >= 1.0e12 {
        return 1.0 - (e / f);
    }
    ((x * (a * x + c * b) + d * e) / (x * (a * x + b) + d * f)) - (e / f)
}

/// Solves the 1-D Fourth-Order Screened Biharmonic Healing ODE on `num_nodes >= 8` uniform nodes:
/// `mu * u'''' - u'' + lambda * u = lambda * u_prior(t)`
/// subject to exact `C^1` value and slope boundary conditions `(u_a, du_a)` and `(u_b, du_b)`.
#[allow(clippy::too_many_arguments, clippy::needless_range_loop)]
pub fn solve_screened_biharmonic_1d(
    u_a: f64,
    du_a: f64,
    u_b: f64,
    du_b: f64,
    span_s: f64,
    u_prior: &[f64],
    mu: f64,
    lambda: f64,
) -> Vec<f64> {
    let m = u_prior.len().max(8);
    let safe_span = if span_s.is_finite() {
        span_s.clamp(1.0e-4, 3_600.0)
    } else {
        0.05
    };
    let dt = safe_span / ((m - 1) as f64);
    let mut u = vec![0.0_f64; m];
    u[0] = if u_a.is_finite() {
        u_a.clamp(-1.0e6, 1.0e6)
    } else {
        0.0
    };
    let safe_du_a = if du_a.is_finite() {
        du_a.clamp(-1.0e8, 1.0e8)
    } else {
        0.0
    };
    u[1] = u[0] + safe_du_a * dt;
    u[m - 1] = if u_b.is_finite() {
        u_b.clamp(-1.0e6, 1.0e6)
    } else {
        u[0]
    };
    let safe_du_b = if du_b.is_finite() {
        du_b.clamp(-1.0e8, 1.0e8)
    } else {
        0.0
    };
    u[m - 2] = u[m - 1] - safe_du_b * dt;

    let n_int = m - 4;
    if n_int == 0 {
        return u;
    }

    let safe_mu = if mu.is_finite() {
        mu.clamp(1.0e-8, 1.0e6)
    } else {
        1.0e-4
    };
    let safe_lam = if lambda.is_finite() {
        lambda.clamp(0.0, 1.0e8)
    } else {
        4.0
    };
    let c4 = safe_mu / (dt * dt * dt * dt);
    let c2 = 1.0 / (dt * dt);

    // Dense/banded symmetric positive-definite Gaussian elimination on `n_int` interior nodes.
    let mut mat = vec![vec![0.0_f64; n_int]; n_int];
    let mut rhs = vec![0.0_f64; n_int];

    for r in 0..n_int {
        let g = r + 2;
        let prior_val = u_prior.get(g).copied().unwrap_or(u[0]);
        rhs[r] = safe_lam
            * (if prior_val.is_finite() {
                prior_val.clamp(-1.0e6, 1.0e6)
            } else {
                u[0]
            });
        let stencil = [
            (g.wrapping_sub(2), c4),
            (g.wrapping_sub(1), -4.0 * c4 - c2),
            (g, 6.0 * c4 + 2.0 * c2 + safe_lam),
            (g + 1, -4.0 * c4 - c2),
            (g + 2, c4),
        ];
        for &(col_g, coeff) in &stencil {
            if col_g >= 2 && col_g < m - 2 {
                mat[r][col_g - 2] += coeff;
            } else if col_g < m {
                rhs[r] -= coeff * u[col_g];
            }
        }
    }

    // Forward elimination with partial pivoting (0 panics, finite fallback).
    for k in 0..n_int {
        let mut piv = k;
        let mut best = mat[k][k].abs();
        for r in (k + 1)..n_int {
            if mat[r][k].abs() > best {
                best = mat[r][k].abs();
                piv = r;
            }
        }
        if piv != k {
            mat.swap(k, piv);
            rhs.swap(k, piv);
        }
        let diag = mat[k][k];
        if !diag.is_finite() || diag.abs() <= 1.0e-15 {
            continue;
        }
        for r in (k + 1)..n_int {
            let factor = mat[r][k] / diag;
            if !factor.is_finite() || factor.abs() <= 1.0e-18 {
                continue;
            }
            for c in k..n_int {
                mat[r][c] -= factor * mat[k][c];
            }
            rhs[r] -= factor * rhs[k];
        }
    }

    let mut sol = vec![0.0_f64; n_int];
    for k in (0..n_int).rev() {
        let mut acc = rhs[k];
        for c in (k + 1)..n_int {
            acc -= mat[k][c] * sol[c];
        }
        let diag = mat[k][k];
        let cand = if diag.is_finite() && diag.abs() > 1.0e-15 {
            acc / diag
        } else {
            f64::NAN
        };
        sol[k] = if cand.is_finite() {
            cand
        } else {
            u[0] + ((k + 2) as f64 / ((m - 1) as f64)) * (u[m - 1] - u[0])
        };
    }

    u[2..(2 + n_int)].copy_from_slice(&sol);
    u
}

/// Filters candidate sympathetic pitches to strictly ascending physical open-string tunings
/// separated by at least `3.5` semitones (frequency ratio `>= 1.222`), capped at `6` open strings.
pub fn sanitize_open_string_tuning_hz(raw_hz: &[f64], fs: f64, fallback_low_hz: f64) -> Vec<f64> {
    let nyq_cap = 0.42 * fs;
    let mut cand: Vec<f64> = raw_hz
        .iter()
        .copied()
        .filter(|f| f.is_finite() && *f >= 25.0 && *f < nyq_cap)
        .collect();
    cand.sort_by(|a, b| a.total_cmp(b));

    let mut clean: Vec<f64> = Vec::with_capacity(6);
    for f in cand {
        if clean.last().is_none_or(|&prev| f >= prev * 1.222) {
            clean.push(f);
            if clean.len() == 6 {
                break;
            }
        }
    }
    if clean.is_empty() {
        let base = if fallback_low_hz.is_finite() {
            fallback_low_hz.clamp(55.0, 330.0)
        } else {
            82.41
        };
        for mult in [1.0, 1.3348, 1.7818, 2.3784, 2.9966, 4.0] {
            if base * mult < nyq_cap {
                clean.push(base * mult);
            }
        }
    }
    clean
}

/// Unconditionally passive `O(N + B)` centered 1-channel mono Sherman-Morrison shared-bridge
/// open-string and wooden soundboard resonator (`H[n+1] - H[n] <= 0` under zero external input).
#[derive(Debug, Clone)]
pub struct PassiveMonoSympatheticBody {
    n_strings: usize,
    masses: Vec<f64>,
    stiffs: Vec<f64>,
    gamma: Vec<f64>,
    inv_lam: Vec<f64>,
    sm_u: Vec<f64>,
    sm_denom: f64,
    c_gamma: f64,
    k_c: f64,
    dt: f64,
    ext_w: Vec<f64>,
    read_w: Vec<f64>,
    q: Vec<f64>,
    v: Vec<f64>,
    z_scratch: Vec<f64>,
}

impl PassiveMonoSympatheticBody {
    pub fn from_prior_and_tuning(
        prior: &InstrumentBookPrior,
        sample_rate: u32,
        open_string_hz: &[f64],
        depth_0_to_1: f64,
    ) -> Self {
        let fs = f64::from(sample_rate.clamp(8_000, 384_000));
        let dt = 1.0 / fs;
        let depth = if depth_0_to_1.is_finite() {
            depth_0_to_1.clamp(0.0, 1.5)
        } else {
            0.35
        };

        let str_freqs = sanitize_open_string_tuning_hz(open_string_hz, fs, prior.f0_range_hz.0);

        let mut body_freqs = Vec::with_capacity(3);
        for &mf in prior.modal_or_formant_hz.iter().take(3) {
            if mf.is_finite() && mf >= 45.0 && mf < 0.42 * fs {
                body_freqs.push(mf);
            }
        }
        if body_freqs.is_empty() {
            body_freqs.extend([98.0, 205.0, 440.0]);
        }

        let n_str = str_freqs.len();
        let n_bod = body_freqs.len();
        let n_tot = n_str + n_bod;

        let mut masses = Vec::with_capacity(n_tot);
        let mut damps = Vec::with_capacity(n_tot);
        let mut stiffs = Vec::with_capacity(n_tot);
        let mut gamma = Vec::with_capacity(n_tot);
        let mut ext_w = Vec::with_capacity(n_tot);
        let mut read_w = Vec::with_capacity(n_tot);

        for f in str_freqs {
            let w = TAU * f;
            masses.push(1.0);
            damps.push(1.45);
            stiffs.push(w * w);
            gamma.push(1.0);
            ext_w.push(0.65);
            read_w.push(0.85);
        }
        for f in body_freqs {
            let w = TAU * f;
            masses.push(6.0);
            damps.push(108.0);
            stiffs.push(6.0 * w * w);
            gamma.push(-1.0);
            ext_w.push(1.0);
            read_w.push(0.30);
        }

        let k_c = 1850.0 * (0.25 + 0.75 * depth);
        let d_c = 0.55;
        let c_gamma = 0.25 * dt * dt * k_c + 0.5 * dt * d_c;

        let mut inv_lam = Vec::with_capacity(n_tot);
        let mut sm_u = Vec::with_capacity(n_tot);
        let mut dot_gu = 0.0_f64;
        for i in 0..n_tot {
            let lam = masses[i] + 0.5 * dt * damps[i] + 0.25 * dt * dt * stiffs[i];
            let il = 1.0 / lam.max(1.0e-18);
            let ui = il * gamma[i];
            inv_lam.push(il);
            sm_u.push(ui);
            dot_gu += gamma[i] * ui;
        }
        let sm_denom = (1.0 + c_gamma * dot_gu).max(1.0e-18);

        Self {
            n_strings: n_str,
            masses,
            stiffs,
            gamma,
            inv_lam,
            sm_u,
            sm_denom,
            c_gamma,
            k_c,
            dt,
            ext_w,
            read_w,
            q: vec![0.0; n_tot],
            v: vec![0.0; n_tot],
            z_scratch: vec![0.0; n_tot],
        }
    }

    /// Advances the coupled bridge-string-body system by one sample and returns centered mono velocity.
    #[inline]
    pub fn tick_mono(&mut self, bridge_force: f64) -> f64 {
        self.tick_mono_with_palm_mute(bridge_force, 0.0)
    }

    /// Advances the coupled bridge-string-body system by one sample and applies strictly passive
    /// performer palm-mute / damper-release velocity dissipation `palm_mute_0_to_1` (`0.0..=1.0`).
    #[inline]
    pub fn tick_mono_with_palm_mute(&mut self, bridge_force: f64, palm_mute_0_to_1: f64) -> f64 {
        let f_in = if bridge_force.is_finite() {
            bridge_force
        } else {
            0.0
        };
        let pm = if palm_mute_0_to_1.is_finite() {
            palm_mute_0_to_1.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let n_tot = self.masses.len();
        let half_dt = 0.5 * self.dt;

        let mut du = 0.0_f64;
        for idx in 0..n_tot {
            du += self.gamma[idx] * self.q[idx];
        }

        if self.z_scratch.len() != n_tot {
            self.z_scratch.resize(n_tot, 0.0);
        }
        let mut gamma_dot_z = 0.0_f64;
        for idx in 0..n_tot {
            let rhs = self.masses[idx] * self.v[idx]
                - half_dt * self.stiffs[idx] * self.q[idx]
                - half_dt * self.k_c * self.gamma[idx] * du
                + half_dt * f_in * self.ext_w[idx];
            let zi = self.inv_lam[idx] * rhs;
            self.z_scratch[idx] = zi;
            gamma_dot_z += self.gamma[idx] * zi;
        }

        let scale = (self.c_gamma * gamma_dot_z) / self.sm_denom;
        let (str_mute_atten, body_mute_atten) = if pm > 1.0e-4 {
            ((-96.0 * pm * self.dt).exp(), (-78.0 * pm * self.dt).exp())
        } else {
            (1.0, 1.0)
        };

        let mut out_mono = 0.0_f64;
        for idx in 0..n_tot {
            let v_mid = self.z_scratch[idx] - scale * self.sm_u[idx];
            self.q[idx] = flush_subnormal_f64(self.q[idx] + self.dt * v_mid);
            let mut v_next = 2.0 * v_mid - self.v[idx];
            v_next *= if idx < self.n_strings {
                str_mute_atten
            } else {
                body_mute_atten
            };
            self.v[idx] = flush_subnormal_f64(v_next);
            out_mono += self.read_w[idx] * self.v[idx];
        }
        flush_subnormal_f64(out_mono)
    }

    /// Exact discrete Hamiltonian stored energy `H[n] >= 0` in Joules.
    pub fn total_energy_joules(&self) -> f64 {
        let n_tot = self.masses.len();
        let mut e = 0.0_f64;
        let mut du = 0.0_f64;
        for i in 0..n_tot {
            e += 0.5 * self.masses[i] * self.v[i] * self.v[i]
                + 0.5 * self.stiffs[i] * self.q[i] * self.q[i];
            du += self.gamma[i] * self.q[i];
        }
        e + 0.5 * self.k_c * du * du
    }
}

/// Number of downsampled overview columns in the GPUI real-time visual bloom pyramid (`60–120 fps`).
pub const VISUAL_BLOOM_COLUMNS: usize = 1_200;

/// Selectable individual vector layer for the Pro Engineer `Inspect Vector Layers` disclosure drawer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoloVectorStem {
    #[default]
    FullMix,
    PluckDetail,
    DryStrings,
    WoodenBody,
    StageDepth,
    RemovedAir,
}

/// Three human-feel `0.0..=1.0` (`0%..100%`) real-time macro sliders plus layer solo selection.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RealtimeSliderParams {
    pub fullness_and_depth_0_to_1: f64,
    pub pluck_clarity_0_to_1: f64,
    pub floor_cleanliness_0_to_1: f64,
    pub solo_removed_air: bool,
    pub pro_solo_stem: SoloVectorStem,
}

impl Default for RealtimeSliderParams {
    fn default() -> Self {
        Self {
            fullness_and_depth_0_to_1: 0.35,
            pluck_clarity_0_to_1: 0.53,
            floor_cleanliness_0_to_1: 0.50,
            solo_removed_air: false,
            pro_solo_stem: SoloVectorStem::FullMix,
        }
    }
}

/// Single column in the 1,200-column GPUI live waveform & concert-bloom visual envelope pyramid.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct VisualBloomColumn {
    pub dry_peak: f32,
    pub halo_peak: f32,
    pub pluck_peak: f32,
    pub wood_bloom_peak: f32,
    pub stage_depth_peak: f32,
    pub removed_air_peak: f32,
}

/// Lightweight 1,200-column precomputed visual pyramid updating Zed GPUI in `< 0.05 ms` on slider drag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VisualBloomEnvelopePyramid {
    pub columns: Vec<VisualBloomColumn>,
}

impl Default for VisualBloomEnvelopePyramid {
    fn default() -> Self {
        Self {
            columns: vec![VisualBloomColumn::default(); VISUAL_BLOOM_COLUMNS],
        }
    }
}

impl VisualBloomEnvelopePyramid {
    #[inline]
    pub fn evaluate_column_envelope(
        &self,
        col_idx: usize,
        sliders: &RealtimeSliderParams,
    ) -> (f32, f32) {
        let Some(col) = self.columns.get(col_idx) else {
            return (0.0, 0.0);
        };
        let clean_peak = |p: f32| {
            if p.is_finite() {
                p.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        if sliders.solo_removed_air || sliders.pro_solo_stem == SoloVectorStem::RemovedAir {
            let p = clean_peak(col.removed_air_peak);
            return (p, p);
        }
        match sliders.pro_solo_stem {
            SoloVectorStem::PluckDetail => {
                let p = clean_peak(col.pluck_peak);
                return (p, p);
            }
            SoloVectorStem::DryStrings => {
                let p = clean_peak(col.dry_peak);
                return (p, p);
            }
            SoloVectorStem::WoodenBody => {
                let p = clean_peak(col.wood_bloom_peak);
                return (p, p);
            }
            SoloVectorStem::StageDepth => {
                let p = clean_peak(col.stage_depth_peak);
                return (p, p);
            }
            SoloVectorStem::FullMix | SoloVectorStem::RemovedAir => {}
        }
        let s_full = if sliders.fullness_and_depth_0_to_1.is_finite() {
            sliders.fullness_and_depth_0_to_1.clamp(0.0, 1.0)
        } else {
            0.35
        };
        let s_pluck = if sliders.pluck_clarity_0_to_1.is_finite() {
            sliders.pluck_clarity_0_to_1.clamp(0.0, 1.0)
        } else {
            0.53
        };
        let s_clean = if sliders.floor_cleanliness_0_to_1.is_finite() {
            sliders.floor_cleanliness_0_to_1.clamp(0.0, 1.0)
        } else {
            0.50
        };
        let g_wood = s_full.powf(0.82) as f32;
        let g_stage = s_full.powf(1.15) as f32;
        let g_pluck = ((2.0 * s_pluck - 1.0) * 0.55) as f32;
        let g_halo = (1.0 - s_clean) as f32;

        let dry = (clean_peak(col.dry_peak)
            + g_halo * clean_peak(col.halo_peak)
            + g_pluck.max(0.0) * clean_peak(col.pluck_peak))
        .clamp(0.0, 1.0);
        let total = (dry
            + 0.72 * g_wood * clean_peak(col.wood_bloom_peak)
            + 0.85 * g_stage * clean_peak(col.stage_depth_peak))
        .clamp(0.0, 1.0);
        (dry, total.max(dry))
    }
}

/// Immutable pre-split pure-mono vector component cache computed once per imported or edited take.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CachedHdrVectorStems {
    pub sample_rate: u32,
    pub dry_core_strings_mono: Vec<f32>,
    pub soft_persistence_halo_mono: Vec<f32>,
    pub pluck_transient_detail_mono: Vec<f32>,
    pub fullness_wood_bloom_mono: Vec<f32>,
    pub wooden_stage_depth_mono: Vec<f32>,
    pub discarded_trash_bin_mono: Vec<f32>,
    pub ear_mid_dry_rms: f64,
    pub ear_mid_full100_rms: f64,
    pub visual_pyramid_1200: VisualBloomEnvelopePyramid,
    pub telemetry: HdrSolidTelemetry,
}

impl CachedHdrVectorStems {
    /// Total mono audio frames across every sample-aligned vector stem.
    #[inline]
    pub fn len(&self) -> usize {
        self.dry_core_strings_mono.len()
    }

    /// Returns `true` when the cached vector stems hold zero frames.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.dry_core_strings_mono.is_empty()
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadBandFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadBandFilter {
    fn new_bandpass_constant_skirt(freq_hz: f64, q_val: f64, fs: f64) -> Self {
        let f_clamped = freq_hz.clamp(25.0, 0.44 * fs);
        let q_safe = q_val.clamp(0.25, 16.0);
        let w0 = TAU * f_clamped / fs;
        let (sin_w, cos_w) = w0.sin_cos();
        let alpha = sin_w / (2.0 * q_safe);
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        let x_safe = if x.is_finite() { x } else { 0.0 };
        let y = self.b0 * x_safe + self.z1;
        self.z1 = flush_subnormal_f64(self.b1 * x_safe - self.a1 * y + self.z2);
        self.z2 = flush_subnormal_f64(self.b2 * x_safe - self.a2 * y);
        flush_subnormal_f64(y)
    }
}

#[derive(Debug, Clone)]
struct SchroederAllpassDiffuser {
    buf: Vec<f64>,
    cursor: usize,
    gain: f64,
}

impl SchroederAllpassDiffuser {
    fn new(delay_ms: f64, gain: f64, fs: f64) -> Self {
        let delay_samples = ((delay_ms * 0.001 * fs).round() as usize).clamp(4, 16_384);
        Self {
            buf: vec![0.0; delay_samples],
            cursor: 0,
            gain: gain.clamp(-0.78, 0.78),
        }
    }

    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        let x_safe = if x.is_finite() { x } else { 0.0 };
        let delayed = self.buf[self.cursor];
        let v = x_safe + self.gain * delayed;
        let y = delayed - self.gain * v;
        self.buf[self.cursor] = flush_subnormal_f64(v);
        self.cursor += 1;
        if self.cursor >= self.buf.len() {
            self.cursor = 0;
        }
        flush_subnormal_f64(y)
    }
}

#[inline]
fn vector_100pct_concert_contour_gain(freq_hz: f64, is_transient_pass: bool) -> f64 {
    let f = freq_hz.max(40.0);
    let chest_db = 4.65 * (-0.5 * ((f / 138.0).log2() / 0.92).powi(2)).exp();
    let warm_wood_db = 2.10 * (-0.5 * ((f / 315.0).log2() / 0.58).powi(2)).exp();
    let anti_nasal_db = -0.85 * (-0.5 * ((f / 920.0).log2() / 0.45).powi(2)).exp();
    let silk_top = if is_transient_pass { 2.85 } else { 2.35 };
    let silk_db = silk_top / (1.0 + (-(f - 2_300.0) / 680.0).exp());
    10.0_f64.powf((chest_db + warm_wood_db + anti_nasal_db + silk_db) / 20.0)
}

#[inline]
fn soft_mastering_ceiling(sample: f64, knee: f64, ceiling: f64) -> f32 {
    let x = if sample.is_finite() { sample } else { 0.0 };
    let abs_x = x.abs();
    if abs_x <= knee {
        x as f32
    } else {
        let span = (ceiling - knee).max(1.0e-4);
        let mapped = knee + span * ((abs_x - knee) / span).tanh();
        (x.signum() * mapped) as f32
    }
}

fn measure_ear_mid_anchor_rms(sig: &[f64], fs: f64) -> f64 {
    if sig.is_empty() {
        return 1.0e-6;
    }
    let mut bp_mid = BiquadBandFilter::new_bandpass_constant_skirt(1_350.0, 0.85, fs);
    let mut acc = 0.0_f64;
    for &s in sig {
        let y = bp_mid.tick(s);
        acc += y * y;
    }
    (acc / (sig.len() as f64)).sqrt().max(1.0e-6)
}

#[allow(clippy::needless_range_loop)]
fn synthesize_100pct_concert_frames(
    frames: &[Vec<PeeledWaveAtom>],
    n_len: usize,
    win_len: usize,
    fs: f64,
    is_transient_pass: bool,
    add_sub_and_quadratic_wood: bool,
) -> Vec<f64> {
    if n_len == 0 || frames.is_empty() {
        return vec![0.0; n_len];
    }
    let dt = 1.0 / fs;
    let hop = (win_len / 4).max(1);
    let pad = win_len;
    let mut syn_win = vec![0.0_f64; win_len];
    let mut t_loc = vec![0.0_f64; win_len];
    for idx in 0..win_len {
        let w = (PI * ((idx as f64) + 0.5) / (win_len as f64)).sin();
        syn_win[idx] = 0.5 * w * w;
        t_loc[idx] = ((idx as f64) + 0.5 - 0.5 * (win_len as f64)) * dt;
    }
    let mut out_pad = vec![0.0_f64; n_len + 2 * pad];
    let mut sub_tracks: Vec<(f64, usize, f64)> = Vec::new();
    for (fr, atoms) in frames.iter().enumerate() {
        if atoms.is_empty() {
            continue;
        }
        let s0 = fr * hop;
        if s0 + win_len > out_pad.len() {
            break;
        }
        for atom in atoms {
            let v_a = davinci_intermediate_encode(atom.amp * 8.5);
            let inner_lift = 0.046 * (-0.5 * ((v_a - 0.23) / 0.125).powi(2)).exp();
            let amp_inner = davinci_intermediate_decode(v_a + inner_lift) / 8.5;
            let amp_100 =
                amp_inner * vector_100pct_concert_contour_gain(atom.freq_hz, is_transient_pass);
            let w_main = TAU * atom.freq_hz;
            for idx in 0..win_len {
                out_pad[s0 + idx] +=
                    syn_win[idx] * amp_100 * (w_main * t_loc[idx] + atom.phase_rad).cos();
            }
            if add_sub_and_quadratic_wood
                && (104.0..=265.0).contains(&atom.freq_hz)
                && atom.amp > 0.0045
            {
                let w_sub = TAU * (0.5 * atom.freq_hz);
                let a_sub = 0.24 * atom.amp;
                let best_track = sub_tracks
                    .iter()
                    .enumerate()
                    .filter(|(_, &(prev_f, prev_s0, _))| {
                        s0 > prev_s0
                            && (s0 - prev_s0) <= win_len
                            && ((atom.freq_hz - prev_f).abs() / atom.freq_hz.max(1.0)) <= 0.08
                    })
                    .min_by(|(_, &(fa, sa, _)), (_, &(fb, sb, _))| {
                        let da = (atom.freq_hz - fa).abs() + ((s0 - sa) as f64) * 1.0e-4;
                        let db = (atom.freq_hz - fb).abs() + ((s0 - sb) as f64) * 1.0e-4;
                        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|(idx, &tr)| (idx, tr));

                let p_sub = if let Some((track_idx, (prev_f, prev_s0, prev_p))) = best_track {
                    let dt_fr = ((s0 - prev_s0) as f64) * dt;
                    let p_pred = prev_p + TAU * 0.5 * (0.5 * (prev_f + atom.freq_hz)) * dt_fr;
                    let cand0 = 0.5 * atom.phase_rad;
                    let cand1 = cand0 + PI;
                    let wrap_signed = |c: f64| -> f64 {
                        let mut d = (c - p_pred).rem_euclid(TAU);
                        if d > PI {
                            d -= TAU;
                        }
                        d
                    };
                    let d0 = wrap_signed(cand0);
                    let d1 = wrap_signed(cand1);
                    let chosen = if d0.abs() <= d1.abs() {
                        p_pred + d0
                    } else {
                        p_pred + d1
                    };
                    sub_tracks[track_idx] = (atom.freq_hz, s0, chosen);
                    chosen
                } else {
                    let init_p = 0.5 * atom.phase_rad;
                    sub_tracks.push((atom.freq_hz, s0, init_p));
                    init_p
                };
                let w_quad = TAU * (2.0 * atom.freq_hz);
                let a_quad = 0.16 * atom.amp;
                let p_quad = 2.0 * atom.phase_rad;
                for idx in 0..win_len {
                    let tl = t_loc[idx];
                    let sw = syn_win[idx];
                    out_pad[s0 + idx] += sw
                        * (a_sub * (w_sub * tl + p_sub).cos()
                            + a_quad * (w_quad * tl + p_quad).cos());
                }
            }
        }
    }
    out_pad[pad..(pad + n_len)].to_vec()
}

/// Peels one multi-exposure Partition-of-Unity Gabor pass using `rustfft` O(L log L) exact
/// phase-centered spectral scanning plus continuous sub-bin time-domain orthogonal projection.
#[allow(clippy::too_many_arguments, clippy::needless_range_loop)]
pub fn peel_gabor_exposure_mono(
    input_mono: &[f64],
    sample_rate: u32,
    n_win: usize,
    f_min_hz: f64,
    f_max_hz: f64,
    max_atoms: usize,
    snr_persist: f64,
    snr_orphan: f64,
) -> (Vec<f64>, Vec<Vec<PeeledWaveAtom>>, usize) {
    use rustfft::{num_complex::Complex, FftPlanner};

    let fs = f64::from(sample_rate.clamp(8_000, 384_000));
    let dt = 1.0 / fs;
    let win_len = (n_win.clamp(64, 65_536) / 4) * 4;
    let hop = win_len / 4;
    let n_len = input_mono.len();
    if n_len == 0 {
        return (Vec::new(), Vec::new(), 0);
    }
    let safe_f_min = if f_min_hz.is_finite() {
        f_min_hz.max(25.0)
    } else {
        25.0
    };
    let safe_f_max = if f_max_hz.is_finite() {
        f_max_hz.min(0.46 * fs)
    } else {
        0.46 * fs
    };
    if safe_f_max <= safe_f_min {
        return (vec![0.0; n_len], Vec::new(), 0);
    }
    let safe_snr_persist = if snr_persist.is_finite() {
        snr_persist.clamp(0.5, 1.0e4)
    } else {
        2.55
    };
    let safe_snr_orphan = if snr_orphan.is_finite() {
        snr_orphan.clamp(safe_snr_persist, 1.0e4)
    } else {
        5.80_f64.max(safe_snr_persist)
    };

    let mut win = vec![0.0_f64; win_len];
    let mut syn_win = vec![0.0_f64; win_len];
    let mut t_loc = vec![0.0_f64; win_len];
    let mut sum_w2 = 0.0_f64;
    for idx in 0..win_len {
        let w = (PI * ((idx as f64) + 0.5) / (win_len as f64)).sin();
        win[idx] = w;
        let w2 = w * w;
        sum_w2 += w2;
        syn_win[idx] = 0.5 * w2;
        t_loc[idx] = ((idx as f64) + 0.5 - 0.5 * (win_len as f64)) * dt;
    }

    let n_grid = win_len * 2;
    let df = fs / (n_grid as f64);
    let b_lo = ((safe_f_min / df).ceil() as usize).max(2);
    let b_hi = ((safe_f_max / df).floor() as usize).min(win_len - 3);
    if b_hi <= b_lo {
        return (vec![0.0; n_len], Vec::new(), 0);
    }
    let num_bins = b_hi - b_lo + 1;

    let mut planner = FftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(n_grid);
    let mut fft_scratch = vec![Complex::new(0.0_f64, 0.0_f64); fft.get_inplace_scratch_len()];
    let mut fft_buf = vec![Complex::new(0.0_f64, 0.0_f64); n_grid];

    // Precompute exact basis norms `cc_norm` and `ss_norm` plus phase-centering rotators in O(L log L)
    // using a single forward FFT of `win^2` (zero 40-MB cos/sin table allocations!).
    for idx in 0..win_len {
        fft_buf[idx] = Complex::new(win[idx] * win[idx], 0.0);
    }
    fft.process_with_scratch(&mut fft_buf, &mut fft_scratch);

    let mut rot_cos = vec![0.0_f64; num_bins];
    let mut rot_sin = vec![0.0_f64; num_bins];
    let mut cc_norm = vec![1.0_f64; num_bins];
    let mut ss_norm = vec![1.0_f64; num_bins];
    let phase_scale = PI * (1.0 - (win_len as f64)) / (n_grid as f64);
    for b in 0..num_bins {
        let k = b_lo + b;
        let theta0 = (k as f64) * phase_scale;
        let (s1, c1) = theta0.sin_cos();
        rot_cos[b] = c1;
        rot_sin[b] = s1;

        let (s2, c2) = (2.0 * theta0).sin_cos();
        let w2_bin = fft_buf[(2 * k) % n_grid];
        // Re(conj(w2_bin) * (c2 + i * s2)) = w2_bin.re * c2 + w2_bin.im * s2
        let re_2theta = w2_bin.re * c2 + w2_bin.im * s2;
        cc_norm[b] = (0.5 * (sum_w2 + re_2theta)).max(1.0e-18);
        ss_norm[b] = (0.5 * (sum_w2 - re_2theta)).max(1.0e-18);
    }

    let pad = win_len;
    let mut sig_pad = vec![0.0_f64; n_len + 2 * pad];
    for (idx, &s) in input_mono.iter().enumerate() {
        sig_pad[pad + idx] = if s.is_finite() {
            s.clamp(-1.0e6, 1.0e6)
        } else {
            0.0
        };
    }
    let n_frames = (n_len + pad) / hop + 1;

    let cap_atoms = max_atoms.clamp(1, 400);
    let mut raw_frames: Vec<Vec<PeeledWaveAtom>> = Vec::with_capacity(n_frames);
    let mut mag_buf = vec![0.0_f64; num_bins];
    let mut sorted_mags = vec![0.0_f64; num_bins];
    let mut r_win = vec![0.0_f64; win_len];

    for fr in 0..n_frames {
        let s0 = fr * hop;
        let mut energy = 0.0_f64;
        for idx in 0..win_len {
            let v = sig_pad[s0 + idx] * win[idx];
            r_win[idx] = v;
            energy += v * v;
        }
        if energy < 1.0e-14 {
            raw_frames.push(Vec::new());
            continue;
        }

        // First O(L log L) spectral projection + per-frame median Rayleigh noise floor.
        for idx in 0..win_len {
            fft_buf[idx] = Complex::new(r_win[idx] * win[idx], 0.0);
        }
        for slot in &mut fft_buf[win_len..] {
            *slot = Complex::new(0.0, 0.0);
        }
        fft.process_with_scratch(&mut fft_buf, &mut fft_scratch);
        for b in 0..num_bins {
            let xb = fft_buf[b_lo + b];
            let dc = xb.re * rot_cos[b] + xb.im * rot_sin[b];
            let ds = xb.re * rot_sin[b] - xb.im * rot_cos[b];
            mag_buf[b] = (dc / cc_norm[b]).hypot(ds / ss_norm[b]);
        }
        sorted_mags.copy_from_slice(&mag_buf);
        sorted_mags.sort_by(|a, b| a.total_cmp(b));
        let floor_amp = sorted_mags[num_bins / 2].max(1.0e-9);

        let mut atoms = Vec::new();
        for step_idx in 0..cap_atoms {
            if step_idx > 0 {
                for idx in 0..win_len {
                    fft_buf[idx] = Complex::new(r_win[idx] * win[idx], 0.0);
                }
                for slot in &mut fft_buf[win_len..] {
                    *slot = Complex::new(0.0, 0.0);
                }
                fft.process_with_scratch(&mut fft_buf, &mut fft_scratch);
                for b in 0..num_bins {
                    let xb = fft_buf[b_lo + b];
                    let dc = xb.re * rot_cos[b] + xb.im * rot_sin[b];
                    let ds = xb.re * rot_sin[b] - xb.im * rot_cos[b];
                    mag_buf[b] = (dc / cc_norm[b]).hypot(ds / ss_norm[b]);
                }
            }

            let mut pk_b = 0_usize;
            let mut pk_amp = 0.0_f64;
            for (b, &m_val) in mag_buf.iter().enumerate() {
                if m_val > pk_amp {
                    pk_amp = m_val;
                    pk_b = b;
                }
            }
            let pk_snr = pk_amp / floor_amp;
            if !pk_snr.is_finite() || pk_snr < safe_snr_persist {
                break;
            }

            let delta = if pk_b > 0 && pk_b + 1 < num_bins {
                let y0 = (mag_buf[pk_b - 1] + 1.0e-18).ln();
                let y1 = (pk_amp + 1.0e-18).ln();
                let y2 = (mag_buf[pk_b + 1] + 1.0e-18).ln();
                let denom = y0 - 2.0 * y1 + y2;
                if denom.abs() > 1.0e-12 {
                    (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
                } else {
                    0.0
                }
            } else {
                0.0
            };

            let f_atom = ((b_lo + pk_b) as f64 + delta) * df;
            let w_atom = TAU * f_atom;
            let mut cc = 0.0_f64;
            let mut ss = 0.0_f64;
            let mut dc = 0.0_f64;
            let mut ds = 0.0_f64;
            for idx in 0..win_len {
                let theta = w_atom * t_loc[idx];
                let (s_th, c_th) = theta.sin_cos();
                let cv = c_th * win[idx];
                let sv = s_th * win[idx];
                let rv = r_win[idx];
                cc += cv * cv;
                ss += sv * sv;
                dc += rv * cv;
                ds += rv * sv;
            }
            let a_cos = dc / cc.max(1.0e-18);
            let b_sin = ds / ss.max(1.0e-18);
            for idx in 0..win_len {
                let theta = w_atom * t_loc[idx];
                let (s_th, c_th) = theta.sin_cos();
                r_win[idx] -= (a_cos * c_th + b_sin * s_th) * win[idx];
            }

            atoms.push(PeeledWaveAtom {
                freq_hz: f_atom,
                amp: a_cos.hypot(b_sin),
                phase_rad: (-b_sin).atan2(a_cos),
                snr: pk_snr,
            });
        }
        raw_frames.push(atoms);
    }

    let bin_hz = fs / (win_len as f64);
    let mut kept_frames: Vec<Vec<PeeledWaveAtom>> = Vec::with_capacity(n_frames);
    let mut total_kept = 0_usize;
    let mut out_pad = vec![0.0_f64; sig_pad.len()];

    for fr in 0..n_frames {
        if raw_frames[fr].is_empty() {
            kept_frames.push(Vec::new());
            continue;
        }
        let mut kept = Vec::new();
        for atom in &raw_frames[fr] {
            let tol = (0.006 * atom.freq_hz).clamp(0.75 * bin_hz, 1.40 * bin_hz);
            let has_prev = fr > 0
                && raw_frames[fr - 1]
                    .iter()
                    .any(|p| (p.freq_hz - atom.freq_hz).abs() <= tol);
            let has_next = fr + 1 < n_frames
                && raw_frames[fr + 1]
                    .iter()
                    .any(|n| (n.freq_hz - atom.freq_hz).abs() <= tol);
            let thr = if has_prev || has_next {
                safe_snr_persist
            } else {
                safe_snr_orphan
            };
            if atom.snr < thr {
                continue;
            }
            let lam = (0.86 * thr) * (0.86 * thr);
            let garrote = (1.0 - lam / (atom.snr * atom.snr + 1.0e-12)).clamp(0.0, 1.0);
            let clean_amp = garrote * atom.amp;
            if clean_amp > 1.0e-11 {
                kept.push(PeeledWaveAtom {
                    freq_hz: atom.freq_hz,
                    amp: clean_amp,
                    phase_rad: atom.phase_rad,
                    snr: atom.snr,
                });
                total_kept += 1;
            }
        }

        let s0 = fr * hop;
        for atom in &kept {
            let w_atom = TAU * atom.freq_hz;
            for idx in 0..win_len {
                let wave = atom.amp * (w_atom * t_loc[idx] + atom.phase_rad).cos();
                out_pad[s0 + idx] += syn_win[idx] * wave;
            }
        }
        kept_frames.push(kept);
    }

    let out_mono = out_pad[pad..(pad + n_len)].to_vec();
    (out_mono, kept_frames, total_kept)
}

/// Complete 4-Stage Pure-Mono Acoustic HDR Solidification & DaVinci Logarithmic Zone Pipeline.
mod pipeline_impl;
pub use self::pipeline_impl::AcousticHdrSolidPipeline;

#[cfg(test)]
mod tests;
