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
        v_log.max(0.0)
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
        span_s.max(1.0e-4)
    } else {
        0.05
    };
    let dt = safe_span / ((m - 1) as f64);
    let mut u = vec![0.0_f64; m];
    u[0] = if u_a.is_finite() { u_a } else { 0.0 };
    u[1] = u[0] + (if du_a.is_finite() { du_a } else { 0.0 }) * dt;
    u[m - 1] = if u_b.is_finite() { u_b } else { u[0] };
    u[m - 2] = u[m - 1] - (if du_b.is_finite() { du_b } else { 0.0 }) * dt;

    let n_int = m - 4;
    if n_int == 0 {
        return u;
    }

    let safe_mu = if mu.is_finite() {
        mu.max(1.0e-8)
    } else {
        1.0e-4
    };
    let safe_lam = if lambda.is_finite() {
        lambda.max(0.0)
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
                prior_val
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
        if diag.abs() <= 1.0e-15 {
            continue;
        }
        for r in (k + 1)..n_int {
            let factor = mat[r][k] / diag;
            if factor.abs() <= 1.0e-18 {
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
        sol[k] = if diag.abs() > 1.0e-15 {
            acc / diag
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
        if sliders.solo_removed_air || sliders.pro_solo_stem == SoloVectorStem::RemovedAir {
            let p = col.removed_air_peak.clamp(0.0, 1.0);
            return (p, p);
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

        let dry = (col.dry_peak + g_halo * col.halo_peak + g_pluck.max(0.0) * col.pluck_peak)
            .clamp(0.0, 1.0);
        let total =
            (dry + 0.72 * g_wood * col.wood_bloom_peak + 0.85 * g_stage * col.stage_depth_peak)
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
                let p_sub = 0.5 * atom.phase_rad;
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
    let win_len = (n_win.max(64) / 4) * 4;
    let hop = win_len / 4;
    let n_len = input_mono.len();
    if n_len == 0 {
        return (Vec::new(), Vec::new(), 0);
    }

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
    let b_lo = ((f_min_hz.max(25.0) / df).ceil() as usize).max(2);
    let b_hi = ((f_max_hz.min(0.46 * fs) / df).floor() as usize).min(win_len - 3);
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
        sig_pad[pad + idx] = if s.is_finite() { s } else { 0.0 };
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
            if pk_snr < snr_persist {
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
                snr_persist
            } else {
                snr_orphan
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
pub struct AcousticHdrSolidPipeline;

impl AcousticHdrSolidPipeline {
    /// Runs Stages 1 through 4 on a mono input slice `input_mono`, discarding 100% of raw input
    /// samples (`0.0%` passthrough) and returning `(rendered_pure_mono, discarded_trash_bin_mono, telemetry)`.
    #[allow(clippy::needless_range_loop, clippy::collapsible_if)]
    pub fn solidify_and_grade_mono(
        input_mono: &[f32],
        sample_rate: u32,
        prior: &InstrumentBookPrior,
        open_string_tuning_hz: &[f64],
        controls: &HdrSolidGradingControls,
    ) -> (Vec<f32>, Vec<f32>, HdrSolidTelemetry) {
        let n_len = input_mono.len();
        if n_len == 0 {
            return (
                Vec::new(),
                Vec::new(),
                HdrSolidTelemetry {
                    peeled_shadow_atoms: 0,
                    peeled_highlight_atoms: 0,
                    healed_upper_partials: 0,
                    trash_bin_rms_dbfs: -140.0,
                    max_passive_energy_delta: 0.0,
                },
            );
        }

        let fs = f64::from(sample_rate.clamp(8_000, 384_000));
        let dt = 1.0 / fs;
        let x_in: Vec<f64> = input_mono
            .iter()
            .map(|&s| if s.is_finite() { f64::from(s) } else { 0.0 })
            .collect();

        let floor_mult = if controls.floor_depth.is_finite() {
            controls.floor_depth.clamp(0.6, 2.2)
        } else {
            1.0
        };
        let valid_hi_hz =
            if controls.damaged_cutoff_hz.is_finite() && controls.damaged_cutoff_hz > 250.0 {
                (controls.damaged_cutoff_hz - 40.0).clamp(200.0, 0.44 * fs)
            } else {
                0.44 * fs
            };

        // Stage 1A: Long Shadow & Core Harmonic Exposure Pass.
        let win_shadow = ((0.032 * fs).round() as usize / 4).max(64) * 4;
        let (rec_shadow, shadow_frames, cnt_shadow) = peel_gabor_exposure_mono(
            &x_in,
            sample_rate,
            win_shadow,
            45.0,
            valid_hi_hz,
            controls.max_waves_per_slice,
            2.55 * floor_mult,
            5.80 * floor_mult,
        );

        // Stage 1B: Fast Highlight Transient Exposure Pass on peeled foreground residual.
        let residual_1: Vec<f64> = x_in
            .iter()
            .zip(rec_shadow.iter())
            .map(|(&x, &r)| x - r)
            .collect();
        let win_high = ((0.004 * fs).round() as usize / 4).max(16) * 4;
        let (rec_high, _high_frames, cnt_high) = peel_gabor_exposure_mono(
            &residual_1,
            sample_rate,
            win_high,
            220.0,
            valid_hi_hz,
            (controls.max_waves_per_slice / 4).max(8),
            3.70 * floor_mult,
            5.40 * floor_mult,
        );

        let mut wave_hdr: Vec<f64> = rec_shadow
            .iter()
            .zip(rec_high.iter())
            .map(|(&s, &h)| s + h)
            .collect();

        let trash_bin: Vec<f64> = x_in
            .iter()
            .zip(wave_hdr.iter())
            .map(|(&x, &y)| x - y)
            .collect();
        let mut trash_sq = 0.0_f64;
        for &tv in &trash_bin {
            trash_sq += tv * tv;
        }
        let trash_rms_dbfs = 20.0 * ((trash_sq / (n_len as f64)).sqrt() + 1.0e-12).log10();

        if controls.solo_discarded_trash_bin {
            let trash_f32: Vec<f32> = trash_bin
                .iter()
                .map(|&v| v.clamp(-2.0, 2.0) as f32)
                .collect();
            return (
                trash_f32.clone(),
                trash_f32,
                HdrSolidTelemetry {
                    peeled_shadow_atoms: cnt_shadow,
                    peeled_highlight_atoms: cnt_high,
                    healed_upper_partials: 0,
                    trash_bin_rms_dbfs: trash_rms_dbfs,
                    max_passive_energy_delta: 0.0,
                },
            );
        }

        // Stage 2 & 3A: Selective Fourth-Order Screened Biharmonic Dropout Healing (100% of intact anchors untouched!).
        let hop_shadow = win_shadow / 4;
        if let Some([gap_a, gap_b]) = controls.dropout_window_s {
            if gap_b > gap_a + 1.0e-4 && gap_a >= 0.0 {
                let g0 = ((gap_a * fs).round() as usize).min(n_len);
                let g1 = ((gap_b * fs).round() as usize).min(n_len);
                if g1 > g0 + 8 {
                    let fr_left = ((g0 + win_shadow / 2) / hop_shadow).saturating_sub(2);
                    let fr_right = (((g1 + win_shadow / 2) / hop_shadow) + 2)
                        .min(shadow_frames.len().saturating_sub(1));
                    if fr_right > fr_left
                        && !shadow_frames[fr_left].is_empty()
                        && !shadow_frames[fr_right].is_empty()
                    {
                        let t_l = ((fr_left * hop_shadow) as f64 - 0.5 * (win_shadow as f64)) * dt;
                        let t_r = ((fr_right * hop_shadow) as f64 - 0.5 * (win_shadow as f64)) * dt;
                        let span_s = (t_r - t_l).max(1.0e-3);
                        let i_l = (t_l.max(0.0) * fs).round() as usize;
                        let i_r = ((t_r.max(0.0) * fs).round() as usize).min(n_len);

                        if i_r > i_l + 8 {
                            let mut patch = vec![0.0_f64; i_r - i_l];
                            let decay_db_s = prior.decay_fast_slow_db_per_s.1.clamp(2.0, 40.0);
                            let sigma_base = decay_db_s * (10.0_f64.ln() / 20.0);

                            for atom_l in &shadow_frames[fr_left] {
                                let mut best_opt: Option<&PeeledWaveAtom> = None;
                                let mut best_df = f64::MAX;
                                for cand in &shadow_frames[fr_right] {
                                    let d = (cand.freq_hz - atom_l.freq_hz).abs();
                                    if d < best_df {
                                        best_df = d;
                                        best_opt = Some(cand);
                                    }
                                }
                                let Some(atom_r) = best_opt else {
                                    continue;
                                };
                                if best_df > (0.025 * atom_l.freq_hz).max(24.0) {
                                    continue;
                                }

                                let u_a = (atom_l.amp + 1.0e-12).ln();
                                let u_b = (atom_r.amp + 1.0e-12).ln();
                                let sigma_n = sigma_base + 1.5e-7 * (TAU * atom_l.freq_hz).powi(2);
                                let m_nodes = 48_usize;
                                let mut u_prior = Vec::with_capacity(m_nodes);
                                for k in 0..m_nodes {
                                    let tau_s = span_s * (k as f64) / ((m_nodes - 1) as f64);
                                    u_prior.push(u_a - sigma_n * tau_s);
                                }
                                let u_healed = solve_screened_biharmonic_1d(
                                    u_a, -sigma_n, u_b, -sigma_n, span_s, &u_prior, 1.0e-4, 4.0,
                                );

                                // Phase-lock to intact boundaries at `i_l` and `i_r` via cubic Hermite phase bridge.
                                let dt_start = (i_l as f64) * dt - t_l;
                                let mut phase_acc =
                                    atom_l.phase_rad + TAU * atom_l.freq_hz * dt_start;
                                for idx in 0..(i_r - i_l) {
                                    let t_cur = ((i_l + idx) as f64) * dt;
                                    let u_norm = ((t_cur - t_l) / span_s).clamp(0.0, 1.0);
                                    let pos = u_norm * ((m_nodes - 1) as f64);
                                    let k0 = (pos.floor() as usize).min(m_nodes - 2);
                                    let frac = pos - (k0 as f64);
                                    let ln_a =
                                        u_healed[k0] + frac * (u_healed[k0 + 1] - u_healed[k0]);
                                    let h00 = (1.0 - u_norm).powi(2) * (1.0 + 2.0 * u_norm);
                                    let h01 = u_norm * u_norm * (3.0 - 2.0 * u_norm);
                                    let f_inst = h00 * atom_l.freq_hz + h01 * atom_r.freq_hz;
                                    patch[idx] += ln_a.exp() * phase_acc.cos();
                                    phase_acc += TAU * f_inst * dt;
                                }
                            }

                            let feather = ((0.008 * fs).round() as usize).max(4);
                            for idx in g0..g1 {
                                if idx >= i_l && idx < i_r {
                                    wave_hdr[idx] = patch[idx - i_l];
                                }
                            }
                            let f_start = g0.saturating_sub(feather).max(i_l);
                            for idx in f_start..g0 {
                                let w = 0.5
                                    * (1.0
                                        - (PI * ((idx - f_start) as f64)
                                            / ((g0 - f_start).max(1) as f64))
                                            .cos());
                                wave_hdr[idx] = (1.0 - w) * wave_hdr[idx] + w * patch[idx - i_l];
                            }
                            let f_end = (g1 + feather).min(i_r);
                            for idx in g1..f_end {
                                let w = 0.5
                                    * (1.0
                                        + (PI * ((idx - g1) as f64)
                                            / ((f_end - g1).max(1) as f64))
                                            .cos());
                                wave_hdr[idx] = (1.0 - w) * wave_hdr[idx] + w * patch[idx - i_l];
                            }
                        }
                    }
                }
            }
        }

        // Stage 3B: Rosetta-Stone Upper-Harmonic Bandwidth Completion above `damaged_cutoff_hz`.
        let mut healed_upper_partials = 0_usize;
        let shimmer = if controls.overtone_shimmer.is_finite() {
            controls.overtone_shimmer.clamp(0.0, 2.0)
        } else {
            1.0
        };
        if controls.damaged_cutoff_hz > 250.0
            && controls.damaged_cutoff_hz < 0.42 * fs
            && shimmer > 1.0e-4
        {
            let b_stiff = match prior.dispersion {
                PhysicalDispersionLaw::StiffStringFletcher(b) if b.is_finite() => {
                    b.clamp(0.0, 0.015)
                }
                PhysicalDispersionLaw::ScaleMappedPiano(model) => {
                    PianoScaleParameters::for_model(model)
                        .predicted_inharmonicity_b(60)
                        .clamp(0.0, 0.015)
                }
                _ => 0.0,
            };
            let xp_ratio = 0.145_f64;
            let mut syn_win = vec![0.0_f64; win_shadow];
            let mut t_loc = vec![0.0_f64; win_shadow];
            for idx in 0..win_shadow {
                let w = (PI * ((idx as f64) + 0.5) / (win_shadow as f64)).sin();
                syn_win[idx] = 0.5 * w * w;
                t_loc[idx] = ((idx as f64) + 0.5 - 0.5 * (win_shadow as f64)) * dt;
            }
            let mut up_pad = vec![0.0_f64; n_len + 2 * win_shadow];

            for (fr, atoms) in shadow_frames.iter().enumerate() {
                let Some(fund) = atoms
                    .iter()
                    .filter(|a| a.freq_hz >= prior.f0_range_hz.0 * 0.8 && a.freq_hz <= 900.0)
                    .max_by(|a, b| a.amp.total_cmp(&b.amp))
                else {
                    continue;
                };
                let f0 = fund.freq_hz;
                let s0 = fr * hop_shadow;
                if s0 + win_shadow > up_pad.len() {
                    break;
                }
                for n_h in 4..36_usize {
                    let n_f = n_h as f64;
                    let f_up = n_f * f0 * (1.0 + b_stiff * n_f * n_f).sqrt();
                    if f_up <= controls.damaged_cutoff_hz || f_up >= 0.44 * fs {
                        continue;
                    }
                    let comb = (n_f * PI * xp_ratio).sin().abs();
                    let visc = (-0.000065 * (f_up - controls.damaged_cutoff_hz).max(0.0)).exp();
                    let amp_up = shimmer * fund.amp * comb * visc / n_f.powf(1.92);
                    let phi_up = n_f * fund.phase_rad;
                    let w_up = TAU * f_up;
                    for idx in 0..win_shadow {
                        up_pad[s0 + idx] +=
                            syn_win[idx] * amp_up * (w_up * t_loc[idx] + phi_up).cos();
                    }
                    healed_upper_partials += 1;
                }
            }

            for idx in 0..n_len {
                wave_hdr[idx] += up_pad[win_shadow + idx];
            }
        }

        // Stage 4A: Blackmagic DaVinci Intermediate Log Space + Edge-Preserving Sustain/Pluck Split + Hable S-Curve.
        let mut rms_sq = 0.0_f64;
        for &v in &wave_hdr {
            rms_sq += v * v;
        }
        let rms_ref = (rms_sq / (n_len as f64)).sqrt().max(1.0e-9);
        let fast_rad = ((0.0015 * fs).round() as usize).max(1);
        let mut env_fast = vec![0.0_f64; n_len];
        let mut run_sq = 0.0_f64;
        let win_span = (2 * fast_rad + 1) as f64;
        for idx in 0..n_len {
            let add_v = wave_hdr[idx];
            run_sq += add_v * add_v;
            if idx > 2 * fast_rad {
                let rem_v = wave_hdr[idx - (2 * fast_rad + 1)];
                run_sq = (run_sq - rem_v * rem_v).max(0.0);
            }
            env_fast[idx] = (run_sq / win_span).sqrt();
        }

        let v_di: Vec<f64> = env_fast
            .iter()
            .map(|&e| davinci_intermediate_encode(0.18 * e / rms_ref))
            .collect();

        // Edge-preserving gradient-weighted sustain base filter so sharp plucks stay separated in `v_detail`.
        let mut v_base = vec![0.0_f64; n_len];
        let mut state_b = v_di[0];
        let base_alpha = (TAU * 18.0 / (fs + TAU * 18.0)).clamp(0.0002, 0.25);
        for idx in 0..n_len {
            let grad = if idx > 0 {
                (v_di[idx] - v_di[idx - 1]).abs()
            } else {
                0.0
            };
            let edge_weight = 1.0 / (1.0 + (grad / 0.0020).powf(1.35));
            state_b += (base_alpha * edge_weight) * (v_di[idx] - state_b);
            v_base[idx] = state_b;
        }

        let snap = if controls.pluck_snap.is_finite() {
            controls.pluck_snap.clamp(0.5, 1.8)
        } else {
            1.06
        };
        let mid_boost = if controls.midtone_fullness_zone.is_finite() {
            controls.midtone_fullness_zone.clamp(-0.08, 0.08)
        } else {
            0.028
        };
        let hable_norm = hable_filmic_s_curve(2.0 * 0.18).max(1.0e-9);

        let mut graded_mono = vec![0.0_f64; n_len];
        for idx in 0..n_len {
            let vb = v_base[idx];
            let vd = v_di[idx] - vb;
            let z_mid = (-0.5 * ((vb - 0.336) / 0.13).powi(2)).exp();
            let z_hi = 1.0 / (1.0 + (-(vb - 0.52) / 0.06).exp());
            let v_graded = (vb + mid_boost * z_mid - 0.45 * mid_boost.max(0.0) * z_hi + snap * vd)
                .clamp(0.0, 1.0);
            let l_lin = davinci_intermediate_decode(v_graded);
            let l_filmic = 0.18 * (hable_filmic_s_curve(2.0 * l_lin) / hable_norm);
            let l_orig = (0.18 * env_fast[idx] / rms_ref).max(1.0e-9);
            let gain = (l_filmic / l_orig).clamp(0.72, 1.48);
            graded_mono[idx] = wave_hdr[idx] * gain;
        }

        // Stage 4B: Passive `O(N + B)` Centered 1-Channel Mono Sherman-Morrison Wooden Body & Sympathetic Strings.
        let body_depth = if controls.wooden_body_depth.is_finite() {
            controls.wooden_body_depth.clamp(0.0, 1.5)
        } else {
            0.35
        };
        let mut symp = PassiveMonoSympatheticBody::from_prior_and_tuning(
            prior,
            sample_rate,
            open_string_tuning_hz,
            body_depth,
        );
        let alpha_20 = (TAU * 8.0 / (fs + TAU * 8.0)).clamp(0.0001, 0.2);
        let alpha_90 = (TAU * 1.8 / (fs + TAU * 1.8)).clamp(0.00005, 0.1);
        let alpha_pm = (TAU * 16.0 / (fs + TAU * 16.0)).clamp(0.0001, 0.2);
        let mut sq_20 = 0.0_f64;
        let mut sq_90 = 0.0_f64;
        let mut pm_smooth = 0.0_f64;
        let mut max_passive_delta = 0.0_f64;
        let mut out_f32 = Vec::with_capacity(n_len);
        let mut prev_free_e: Option<f64> = None;

        for &g_samp in &graded_mono {
            let s2 = g_samp * g_samp;
            sq_20 += alpha_20 * (s2 - sq_20);
            sq_90 += alpha_90 * (s2 - sq_90);
            let e20 = sq_20.max(0.0).sqrt();
            let e90 = sq_90.max(0.0).sqrt();
            let rapid_choke = if e90 < 0.18 * rms_ref {
                ((0.62 - e20 / (e90 + 1.0e-9)) / 0.28).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let quiet_rest =
                ((0.015 * rms_ref - e20) / (0.012 * rms_ref).max(1.0e-12)).clamp(0.0, 1.0);
            let pm_raw = rapid_choke.max(quiet_rest);
            pm_smooth += alpha_pm * (pm_raw - pm_smooth);
            let pm = pm_smooth.clamp(0.0, 1.0);

            let force = if g_samp.abs() > 1.0e-7 {
                g_samp * 20.0 * body_depth
            } else {
                0.0
            };
            let body_vel = symp.tick_mono_with_palm_mute(force, pm);
            if force.abs() <= 1.0e-15 {
                let e_now = symp.total_energy_joules();
                if let Some(e_prev) = prev_free_e {
                    if e_now - e_prev > max_passive_delta {
                        max_passive_delta = e_now - e_prev;
                    }
                }
                prev_free_e = Some(e_now);
            } else {
                prev_free_e = None;
            }
            let mute_gate = (1.0 - pm).powf(1.35);
            let y = (g_samp + 0.055 * body_depth * mute_gate * body_vel).clamp(-2.0, 2.0) as f32;
            out_f32.push(if y.is_finite() { y } else { 0.0 });
        }

        let trash_f32: Vec<f32> = trash_bin
            .iter()
            .map(|&v| v.clamp(-2.0, 2.0) as f32)
            .collect();
        (
            out_f32,
            trash_f32,
            HdrSolidTelemetry {
                peeled_shadow_atoms: cnt_shadow,
                peeled_highlight_atoms: cnt_high,
                healed_upper_partials,
                trash_bin_rms_dbfs: trash_rms_dbfs,
                max_passive_energy_delta: max_passive_delta,
            },
        )
    }

    /// Runs the one-time Way-IN multi-exposure peeling scan (`0.0%` raw audio passthrough) and caches
    /// six pure-mono physical vector stems plus the `1,200`-column GPUI visual bloom pyramid so
    /// dragging `Fullness & Depth`, `Pluck Clarity`, `Floor Cleanliness`, or `Solo Removed Air`
    /// runs in `< 1%` CPU with zero re-peeling latency.
    #[allow(clippy::needless_range_loop, clippy::collapsible_if)]
    pub fn prepare_realtime_vector_stems_mono(
        input_mono: &[f32],
        sample_rate: u32,
        prior: &InstrumentBookPrior,
        open_string_tuning_hz: &[f64],
        base_controls: &HdrSolidGradingControls,
    ) -> CachedHdrVectorStems {
        let n_len = input_mono.len();
        if n_len == 0 {
            return CachedHdrVectorStems {
                sample_rate,
                dry_core_strings_mono: Vec::new(),
                soft_persistence_halo_mono: Vec::new(),
                pluck_transient_detail_mono: Vec::new(),
                fullness_wood_bloom_mono: Vec::new(),
                wooden_stage_depth_mono: Vec::new(),
                discarded_trash_bin_mono: Vec::new(),
                ear_mid_dry_rms: 1.0e-6,
                ear_mid_full100_rms: 1.0e-6,
                visual_pyramid_1200: VisualBloomEnvelopePyramid::default(),
                telemetry: HdrSolidTelemetry {
                    peeled_shadow_atoms: 0,
                    peeled_highlight_atoms: 0,
                    healed_upper_partials: 0,
                    trash_bin_rms_dbfs: -140.0,
                    max_passive_energy_delta: 0.0,
                },
            };
        }

        let fs = f64::from(sample_rate.clamp(8_000, 384_000));
        let x_in: Vec<f64> = input_mono
            .iter()
            .map(|&s| if s.is_finite() { f64::from(s) } else { 0.0 })
            .collect();

        let valid_hi_hz = if base_controls.damaged_cutoff_hz.is_finite()
            && base_controls.damaged_cutoff_hz > 250.0
        {
            (base_controls.damaged_cutoff_hz - 40.0).clamp(200.0, 0.44 * fs)
        } else {
            0.44 * fs
        };
        let max_waves = base_controls.max_waves_per_slice.clamp(16, 400);

        let win_shadow = ((0.032 * fs).round() as usize / 4).max(64) * 4;
        let (rec_shadow, shadow_frames, cnt_shadow) = peel_gabor_exposure_mono(
            &x_in,
            sample_rate,
            win_shadow,
            45.0,
            valid_hi_hz,
            max_waves,
            2.65,
            6.40,
        );

        let res_after_shadow: Vec<f64> = x_in
            .iter()
            .zip(rec_shadow.iter())
            .map(|(&x, &s)| x - s)
            .collect();

        let win_high = ((0.004 * fs).round() as usize / 4).max(16) * 4;
        let (rec_high, high_frames, cnt_high) = peel_gabor_exposure_mono(
            &res_after_shadow,
            sample_rate,
            win_high,
            220.0,
            valid_hi_hz,
            (max_waves / 4).max(8),
            3.70,
            5.40,
        );

        let res_after_high: Vec<f64> = res_after_shadow
            .iter()
            .zip(rec_high.iter())
            .map(|(&r, &h)| r - h)
            .collect();

        // Gentle secondary persistence halo for real-time `Floor Cleanliness` interpolation.
        let (rec_halo, _halo_frames, _cnt_halo) = peel_gabor_exposure_mono(
            &res_after_high,
            sample_rate,
            win_shadow,
            55.0,
            valid_hi_hz,
            (max_waves / 3).max(8),
            2.05,
            4.50,
        );

        let dry_core: Vec<f64> = rec_shadow
            .iter()
            .zip(rec_high.iter())
            .map(|(&s, &h)| s + h)
            .collect();

        let trash_bin: Vec<f64> = res_after_high
            .iter()
            .zip(rec_halo.iter())
            .map(|(&r, &hl)| r - hl)
            .collect();
        let trash_sq: f64 = trash_bin.iter().map(|&v| v * v).sum();
        let trash_rms_dbfs = 20.0 * ((trash_sq / (n_len as f64)).sqrt() + 1.0e-12).log10();

        // Farbman edge-preserving split on dry_core to extract `pluck_transient_detail_mono`.
        let dry_rms = (dry_core.iter().map(|&v| v * v).sum::<f64>() / (n_len as f64))
            .sqrt()
            .max(1.0e-9);
        let fast_rad = ((0.0018 * fs).round() as usize).max(1);
        let win_span = (2 * fast_rad + 1) as f64;
        let mut env_fast = vec![0.0_f64; n_len];
        let mut run_sq = 0.0_f64;
        for idx in 0..n_len {
            let av = dry_core[idx];
            run_sq += av * av;
            if idx > 2 * fast_rad {
                let rv = dry_core[idx - (2 * fast_rad + 1)];
                run_sq = (run_sq - rv * rv).max(0.0);
            }
            env_fast[idx] = (run_sq / win_span).sqrt();
        }
        let v_di: Vec<f64> = env_fast
            .iter()
            .map(|&e| davinci_intermediate_encode(0.18 * e / dry_rms))
            .collect();
        let mut v_base = vec![0.0_f64; n_len];
        let mut state_b = v_di[0];
        let base_alpha = (TAU * 18.0 / (fs + TAU * 18.0)).clamp(0.0002, 0.25);
        for idx in 0..n_len {
            let grad = if idx > 0 {
                (v_di[idx] - v_di[idx - 1]).abs()
            } else {
                0.0
            };
            let edge_w = 1.0 / (1.0 + (grad / 0.0018).powf(1.35));
            state_b += (base_alpha * edge_w) * (v_di[idx] - state_b);
            v_base[idx] = state_b;
        }

        let mut pluck_detail = vec![0.0_f64; n_len];
        for idx in 0..n_len {
            let vd = (v_di[idx] - v_base[idx]).max(0.0);
            let l_base = davinci_intermediate_decode(v_base[idx]).max(1.0e-9);
            let l_plus = davinci_intermediate_decode((v_base[idx] + vd).min(1.0));
            let ratio = ((l_plus / l_base) - 1.0).clamp(0.0, 1.25);
            pluck_detail[idx] = dry_core[idx] * ratio;
        }

        // Synthesize 100% concert-body vector strings + DaVinci sustain zone + Hable shoulder.
        let exp_shadow =
            synthesize_100pct_concert_frames(&shadow_frames, n_len, win_shadow, fs, false, true);
        let exp_high =
            synthesize_100pct_concert_frames(&high_frames, n_len, win_high, fs, true, false);
        let mut sculpted_100 = vec![0.0_f64; n_len];
        let hable_ref = hable_filmic_s_curve(2.1 * 0.18).max(1.0e-9);
        for idx in 0..n_len {
            let raw_100 = exp_shadow[idx] + 1.24 * exp_high[idx];
            let vb = v_base[idx];
            let vd = v_di[idx] - vb;
            let sustain_z = (-0.5 * ((vb - 0.285) / 0.155).powi(2)).exp();
            let hi_z = 1.0 / (1.0 + (-(vb - 0.48) / 0.055).exp());
            let v_grd = (vb + 0.115 * sustain_z - 0.045 * hi_z + 1.18 * vd).clamp(0.0, 1.0);
            let l_grd = davinci_intermediate_decode(v_grd);
            let l_film = 0.18 * (hable_filmic_s_curve(2.1 * l_grd) / hable_ref);
            let l_orig = (0.18 * env_fast[idx] / dry_rms).max(1.0e-9);
            let gain = (l_film / l_orig).clamp(0.80, 2.25);
            sculpted_100[idx] = raw_100 * gain;
        }

        // Causal 20-ms vs 90-ms palm-mute detector + pluck-attack ducking envelope.
        let alpha_20 = (TAU * 8.0 / (fs + TAU * 8.0)).clamp(0.0001, 0.2);
        let alpha_90 = (TAU * 1.8 / (fs + TAU * 1.8)).clamp(0.00005, 0.1);
        let alpha_pm = (TAU * 16.0 / (fs + TAU * 16.0)).clamp(0.0001, 0.2);
        let mut sq_20 = 0.0_f64;
        let mut sq_90 = 0.0_f64;
        let mut pm_smooth = 0.0_f64;
        let mut palm_mute_vec = vec![0.0_f64; n_len];
        let mut pluck_duck_vec = vec![1.0_f64; n_len];

        for idx in 0..n_len {
            let s2 = dry_core[idx] * dry_core[idx];
            sq_20 += alpha_20 * (s2 - sq_20);
            sq_90 += alpha_90 * (s2 - sq_90);
            let e20 = sq_20.max(0.0).sqrt();
            let e90 = sq_90.max(0.0).sqrt();
            let rapid_choke = if e90 < 0.18 * dry_rms {
                ((0.62 - e20 / (e90 + 1.0e-9)) / 0.28).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let quiet_rest =
                ((0.015 * dry_rms - e20) / (0.012 * dry_rms).max(1.0e-12)).clamp(0.0, 1.0);
            let pm_raw = rapid_choke.max(quiet_rest);
            pm_smooth += alpha_pm * (pm_raw - pm_smooth);
            palm_mute_vec[idx] = pm_smooth.clamp(0.0, 1.0);

            let base_lin = davinci_intermediate_decode(v_base[idx]) * dry_rms / 0.18 + 1.0e-9;
            let tr_ratio = env_fast[idx] / base_lin;
            pluck_duck_vec[idx] =
                (1.0 - 0.66 * ((tr_ratio - 1.12).clamp(0.0, 1.0))).clamp(0.32, 1.0);
        }

        // Broad low-Q concert rosewood/cedar chamber modes + palm-mute-damped 6-open-string halo.
        let clean_open =
            sanitize_open_string_tuning_hz(open_string_tuning_hz, fs, prior.f0_range_hz.0);
        let f_helm = clean_open
            .first()
            .copied()
            .unwrap_or(82.41)
            .clamp(65.0, 130.0);
        let mut res_modes = [
            (
                BiquadBandFilter::new_bandpass_constant_skirt(f_helm * 1.06, 1.65, fs),
                0.46,
            ),
            (
                BiquadBandFilter::new_bandpass_constant_skirt(f_helm * 1.18, 1.80, fs),
                0.42,
            ),
            (
                BiquadBandFilter::new_bandpass_constant_skirt(146.5, 1.85, fs),
                0.36,
            ),
            (
                BiquadBandFilter::new_bandpass_constant_skirt(194.0, 1.75, fs),
                0.34,
            ),
            (
                BiquadBandFilter::new_bandpass_constant_skirt(278.0, 1.55, fs),
                0.30,
            ),
            (
                BiquadBandFilter::new_bandpass_constant_skirt(1_420.0, 1.70, fs),
                0.24,
            ),
            (
                BiquadBandFilter::new_bandpass_constant_skirt(2_850.0, 1.75, fs),
                0.26,
            ),
        ];

        let mut symp =
            PassiveMonoSympatheticBody::from_prior_and_tuning(prior, sample_rate, &clean_open, 1.0);
        let mut max_passive_delta = 0.0_f64;
        let mut prev_free_e: Option<f64> = None;
        let mut chamber_and_halo = vec![0.0_f64; n_len];
        let mut wood_bloom_delta = vec![0.0_f64; n_len];

        for idx in 0..n_len {
            let sc = sculpted_100[idx];
            let mut ch_sum = 0.0_f64;
            for (filt, gain_m) in &mut res_modes {
                ch_sum += (*gain_m) * filt.tick(sc);
            }
            let pm = palm_mute_vec[idx];
            let force = if sc.abs() > 1.0e-7 { sc * 22.0 } else { 0.0 };
            let halo_v = symp.tick_mono_with_palm_mute(force, pm);
            if force.abs() <= 1.0e-15 {
                let e_now = symp.total_energy_joules();
                if let Some(e_prev) = prev_free_e {
                    if e_now - e_prev > max_passive_delta {
                        max_passive_delta = e_now - e_prev;
                    }
                }
                prev_free_e = Some(e_now);
            } else {
                prev_free_e = None;
            }
            let mute_gate = (1.0 - pm).powf(1.35);
            chamber_and_halo[idx] = ch_sum;
            wood_bloom_delta[idx] = (sc - dry_core[idx])
                + pluck_duck_vec[idx] * mute_gate * (0.56 * ch_sum)
                + 0.11 * mute_gate * halo_v;
        }

        // 3-D Mono Wooden Recital Stage Depth: 3 prime Schroeder allpasses + 6 early wooden taps.
        let mut stage_bp = BiquadBandFilter::new_bandpass_constant_skirt(680.0, 0.42, fs);
        let mut ap1 = SchroederAllpassDiffuser::new(7.3, 0.62, fs);
        let mut ap2 = SchroederAllpassDiffuser::new(11.7, 0.60, fs);
        let mut ap3 = SchroederAllpassDiffuser::new(17.9, 0.58, fs);
        let mut diffused = vec![0.0_f64; n_len];
        for idx in 0..n_len {
            let st_in = stage_bp.tick(sculpted_100[idx] + 0.25 * chamber_and_halo[idx]);
            diffused[idx] = ap3.tick(ap2.tick(ap1.tick(st_in)));
        }

        let mut stage_depth = vec![0.0_f64; n_len];
        for (tap_ms, tap_gain) in [
            (23.5, 0.24),
            (37.2, 0.19),
            (54.8, 0.15),
            (76.3, 0.11),
            (103.7, 0.08),
            (138.4, 0.05),
        ] {
            let d_samp = ((tap_ms * 0.001 * fs).round() as usize).max(1);
            if d_samp < n_len {
                for idx in d_samp..n_len {
                    let mute_gate = (1.0 - palm_mute_vec[idx]).powf(1.35);
                    stage_depth[idx] +=
                        1.12 * tap_gain * diffused[idx - d_samp] * pluck_duck_vec[idx] * mute_gate;
                }
            }
        }

        let full100_ref: Vec<f64> = (0..n_len)
            .map(|idx| dry_core[idx] + wood_bloom_delta[idx] + stage_depth[idx])
            .collect();
        let ear_mid_dry_rms = measure_ear_mid_anchor_rms(&dry_core, fs);
        let ear_mid_full100_rms = measure_ear_mid_anchor_rms(&full100_ref, fs);

        // Build 1,200-column GPUI visual bloom pyramid (`< 28 KB` footprint).
        let mut columns = vec![VisualBloomColumn::default(); VISUAL_BLOOM_COLUMNS];
        for col_idx in 0..VISUAL_BLOOM_COLUMNS {
            let i0 = (col_idx * n_len) / VISUAL_BLOOM_COLUMNS;
            let i1 = (((col_idx + 1) * n_len) / VISUAL_BLOOM_COLUMNS)
                .max(i0 + 1)
                .min(n_len);
            let mut c = VisualBloomColumn::default();
            for idx in i0..i1 {
                c.dry_peak = c.dry_peak.max(dry_core[idx].abs() as f32);
                c.halo_peak = c.halo_peak.max(rec_halo[idx].abs() as f32);
                c.pluck_peak = c.pluck_peak.max(pluck_detail[idx].abs() as f32);
                c.wood_bloom_peak = c.wood_bloom_peak.max(wood_bloom_delta[idx].abs() as f32);
                c.stage_depth_peak = c.stage_depth_peak.max(stage_depth[idx].abs() as f32);
                c.removed_air_peak = c.removed_air_peak.max(trash_bin[idx].abs() as f32);
            }
            columns[col_idx] = c;
        }

        CachedHdrVectorStems {
            sample_rate,
            dry_core_strings_mono: dry_core.iter().map(|&v| v as f32).collect(),
            soft_persistence_halo_mono: rec_halo.iter().map(|&v| v as f32).collect(),
            pluck_transient_detail_mono: pluck_detail.iter().map(|&v| v as f32).collect(),
            fullness_wood_bloom_mono: wood_bloom_delta.iter().map(|&v| v as f32).collect(),
            wooden_stage_depth_mono: stage_depth.iter().map(|&v| v as f32).collect(),
            discarded_trash_bin_mono: trash_bin.iter().map(|&v| v as f32).collect(),
            ear_mid_dry_rms,
            ear_mid_full100_rms,
            visual_pyramid_1200: VisualBloomEnvelopePyramid { columns },
            telemetry: HdrSolidTelemetry {
                peeled_shadow_atoms: cnt_shadow,
                peeled_highlight_atoms: cnt_high,
                healed_upper_partials: 0,
                trash_bin_rms_dbfs: trash_rms_dbfs,
                max_passive_energy_delta: max_passive_delta,
            },
        }
    }

    /// Zero-allocation audio-callback slice mixer evaluating `RealtimeSliderParams` in `< 1%` CPU.
    #[allow(clippy::needless_range_loop)]
    pub fn mix_realtime_slice_into(
        stems: &CachedHdrVectorStems,
        sliders: &RealtimeSliderParams,
        start_idx: usize,
        out_buf: &mut [f32],
    ) {
        let total_len = stems.dry_core_strings_mono.len();
        if start_idx >= total_len {
            out_buf.fill(0.0);
            return;
        }
        let copy_len = out_buf.len().min(total_len - start_idx);
        if sliders.solo_removed_air || sliders.pro_solo_stem == SoloVectorStem::RemovedAir {
            out_buf[..copy_len].copy_from_slice(
                &stems.discarded_trash_bin_mono[start_idx..(start_idx + copy_len)],
            );
            if copy_len < out_buf.len() {
                out_buf[copy_len..].fill(0.0);
            }
            return;
        }
        match sliders.pro_solo_stem {
            SoloVectorStem::PluckDetail => {
                out_buf[..copy_len].copy_from_slice(
                    &stems.pluck_transient_detail_mono[start_idx..(start_idx + copy_len)],
                );
                if copy_len < out_buf.len() {
                    out_buf[copy_len..].fill(0.0);
                }
                return;
            }
            SoloVectorStem::DryStrings => {
                out_buf[..copy_len].copy_from_slice(
                    &stems.dry_core_strings_mono[start_idx..(start_idx + copy_len)],
                );
                if copy_len < out_buf.len() {
                    out_buf[copy_len..].fill(0.0);
                }
                return;
            }
            SoloVectorStem::WoodenBody => {
                out_buf[..copy_len].copy_from_slice(
                    &stems.fullness_wood_bloom_mono[start_idx..(start_idx + copy_len)],
                );
                if copy_len < out_buf.len() {
                    out_buf[copy_len..].fill(0.0);
                }
                return;
            }
            SoloVectorStem::StageDepth => {
                out_buf[..copy_len].copy_from_slice(
                    &stems.wooden_stage_depth_mono[start_idx..(start_idx + copy_len)],
                );
                if copy_len < out_buf.len() {
                    out_buf[copy_len..].fill(0.0);
                }
                return;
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

        let g_wood = s_full.powf(0.82);
        let g_stage = s_full.powf(1.15);
        let g_pluck = (2.0 * s_pluck - 1.0) * 0.55;
        let g_halo = 1.0 - s_clean;
        let ratio_100 =
            (stems.ear_mid_dry_rms / stems.ear_mid_full100_rms.max(1.0e-6)).clamp(0.55, 1.35);
        let mid_parity = 1.0 + s_full.powf(0.85) * (ratio_100 - 1.0);

        for k in 0..copy_len {
            let i = start_idx + k;
            let raw = f64::from(stems.dry_core_strings_mono[i])
                + g_halo * f64::from(stems.soft_persistence_halo_mono[i])
                + g_pluck * f64::from(stems.pluck_transient_detail_mono[i])
                + g_wood * f64::from(stems.fullness_wood_bloom_mono[i])
                + g_stage * f64::from(stems.wooden_stage_depth_mono[i]);
            out_buf[k] = soft_mastering_ceiling(mid_parity * raw, 0.80, 0.94);
        }
        if copy_len < out_buf.len() {
            out_buf[copy_len..].fill(0.0);
        }
    }

    /// Evaluates the full pure-mono output vector from `CachedHdrVectorStems` in `< 0.3 ms`.
    pub fn mix_realtime_from_stems(
        stems: &CachedHdrVectorStems,
        sliders: &RealtimeSliderParams,
    ) -> Vec<f32> {
        let mut out = vec![0.0_f32; stems.dry_core_strings_mono.len()];
        Self::mix_realtime_slice_into(stems, sliders, 0, &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book_priors::lookup_book_prior;

    #[test]
    fn davinci_intermediate_log_transfer_is_strictly_monotonic_and_invertible() {
        for k in 0..=80 {
            let lin = (k as f64) * 0.025;
            let enc = davinci_intermediate_encode(lin);
            let dec = davinci_intermediate_decode(enc);
            assert!((dec - lin).abs() < 1.0e-11);
        }
    }

    #[test]
    fn fourth_order_screened_biharmonic_healer_matches_c1_boundary_values_and_slopes() {
        let m = 40_usize;
        let span = 0.040_f64;
        let dt = span / ((m - 1) as f64);
        let u_prior: Vec<f64> = (0..m).map(|i| -2.0 - 4.0 * ((i as f64) * dt)).collect();
        let sol =
            solve_screened_biharmonic_1d(-2.0, -4.0, -2.16, -4.0, span, &u_prior, 1.0e-4, 4.0);
        assert_eq!(sol.len(), m);
        assert!((sol[0] - (-2.0)).abs() < 1.0e-12);
        assert!((sol[m - 1] - (-2.16)).abs() < 1.0e-12);
        let slope_left = (sol[1] - sol[0]) / dt;
        assert!((slope_left - (-4.0)).abs() < 1.0e-9);
    }

    #[test]
    fn passive_mono_sherman_morrison_body_never_creates_energy() {
        let Some(guitar) = lookup_book_prior("ramirez_1a_concert_classical_guitar")
            .or_else(|| lookup_book_prior("martin_d28_rosewood_dreadnought"))
        else {
            panic!("missing guitar prior");
        };
        let tuning = [82.41, 110.0, 146.83, 196.0, 246.94, 329.63];
        let mut body =
            PassiveMonoSympatheticBody::from_prior_and_tuning(guitar, 48_000, &tuning, 0.8);
        for _ in 0..32 {
            let _ = body.tick_mono(0.75);
        }
        let mut prev_e = body.total_energy_joules();
        assert!(prev_e > 1.0e-9);
        for _ in 0..1600 {
            let _ = body.tick_mono(0.0);
            let now_e = body.total_energy_joules();
            assert!(now_e <= prev_e + 1.0e-13);
            prev_e = now_e;
        }
    }

    #[test]
    fn full_4stage_hdr_solid_pipeline_heals_dropout_restores_upper_band_and_is_idempotent() {
        let Some(guitar) = lookup_book_prior("martin_d28_rosewood_dreadnought") else {
            panic!("missing guitar prior");
        };
        let fs = 16_000_u32;
        let n = 4_000_usize;
        let mut broken = Vec::with_capacity(n);
        for i in 0..n {
            let t = (i as f64) / (fs as f64);
            // Multi-harmonic plucked note below 1,200 Hz with a 25-ms dead dropout hole at [0.100..0.125 s].
            let clean = 0.45 * (TAU * 220.0 * t).cos()
                + 0.22 * (TAU * 440.0 * t).cos()
                + 0.12 * (TAU * 660.0 * t).cos()
                + 0.08 * (TAU * 880.0 * t).cos();
            let sample = if (0.100..=0.125).contains(&t) {
                0.0
            } else {
                clean
            };
            broken.push(sample as f32);
        }

        let mut cfg = HdrSolidGradingControls {
            damaged_cutoff_hz: 1_100.0,
            dropout_window_s: Some([0.100, 0.125]),
            wooden_body_depth: 0.0,
            midtone_fullness_zone: 0.0,
            pluck_snap: 1.0,
            max_waves_per_slice: 24,
            ..HdrSolidGradingControls::default()
        };
        let tuning = [110.0, 146.83, 196.0, 220.0];
        let (pass1, trash, tel) =
            AcousticHdrSolidPipeline::solidify_and_grade_mono(&broken, fs, guitar, &tuning, &cfg);
        assert_eq!(pass1.len(), n);
        assert_eq!(trash.len(), n);
        assert!(tel.peeled_shadow_atoms > 10);
        assert!(tel.healed_upper_partials > 10);

        // Verify the dead dropout window [0.104..0.121 s] now carries healed harmonic energy!
        let g0 = (0.104 * (fs as f64)) as usize;
        let g1 = (0.121 * (fs as f64)) as usize;
        let gap_rms: f64 = (pass1[g0..g1]
            .iter()
            .map(|&s| (s as f64) * (s as f64))
            .sum::<f64>()
            / ((g1 - g0) as f64))
            .sqrt();
        assert!(gap_rms > 0.10);

        // Verify closed-loop re-ingestion stability (idempotence without generational collapse).
        cfg.damaged_cutoff_hz = 0.0;
        cfg.dropout_window_s = None;
        let (pass2, _, _) =
            AcousticHdrSolidPipeline::solidify_and_grade_mono(&pass1, fs, guitar, &tuning, &cfg);
        let mut dot = 0.0_f64;
        let mut n1 = 0.0_f64;
        let mut n2 = 0.0_f64;
        for i in 400..(n - 400) {
            let a = f64::from(pass1[i]);
            let b = f64::from(pass2[i]);
            dot += a * b;
            n1 += a * a;
            n2 += b * b;
        }
        let corr = dot / (n1.sqrt() * n2.sqrt()).max(1.0e-12);
        assert!(corr > 0.985);
    }

    #[test]
    fn palm_mute_damper_eliminates_semitone_clashes_and_silences_tail_passively() {
        let filtered =
            sanitize_open_string_tuning_hz(&[110.0, 146.8, 184.0, 193.7, 246.9], 48_000.0, 82.4);
        assert!(filtered.contains(&184.0));
        assert!(!filtered.contains(&193.7));

        let Some(guitar) = lookup_book_prior("martin_d28_rosewood_dreadnought") else {
            panic!("missing guitar prior");
        };
        let mut body =
            PassiveMonoSympatheticBody::from_prior_and_tuning(guitar, 48_000, &filtered, 1.0);
        for _ in 0..64 {
            let _ = body.tick_mono_with_palm_mute(0.85, 0.0);
        }
        let peak_e = body.total_energy_joules();
        assert!(peak_e > 1.0e-8);
        let mut prev_e = peak_e;
        for _ in 0..5_760 {
            let _ = body.tick_mono_with_palm_mute(0.0, 1.0);
            let now_e = body.total_energy_joules();
            assert!(now_e <= prev_e + 1.0e-13);
            prev_e = now_e;
        }
        assert!(prev_e < peak_e * 1.0e-4);
    }

    #[test]
    fn realtime_vector_stems_mix_0_to_100_percent_without_repeeling_and_expand_chest() {
        let Some(guitar) = lookup_book_prior("martin_d28_rosewood_dreadnought") else {
            panic!("missing guitar prior");
        };
        let fs = 16_000_u32;
        let n = 4_800_usize;
        let mut src = Vec::with_capacity(n);
        for idx in 0..n {
            let t = (idx as f64) / (fs as f64);
            let env = (-2.4 * t).exp();
            let s = env
                * (0.45 * (TAU * 146.83 * t).cos()
                    + 0.25 * (TAU * 293.66 * t).cos()
                    + 0.14 * (TAU * 1_174.6 * t).cos());
            src.push(s as f32);
        }
        let stems = AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
            &src,
            fs,
            guitar,
            &[82.41, 110.0, 146.83, 196.0, 246.94, 329.63],
            &HdrSolidGradingControls::default(),
        );
        let s0 = RealtimeSliderParams {
            fullness_and_depth_0_to_1: 0.0,
            ..RealtimeSliderParams::default()
        };
        let s100 = RealtimeSliderParams {
            fullness_and_depth_0_to_1: 1.0,
            ..RealtimeSliderParams::default()
        };
        let mix0 = AcousticHdrSolidPipeline::mix_realtime_from_stems(&stems, &s0);
        let mix100 = AcousticHdrSolidPipeline::mix_realtime_from_stems(&stems, &s100);
        assert_eq!(mix0.len(), n);
        assert_eq!(mix100.len(), n);

        let mut lp0 = BiquadBandFilter::new_bandpass_constant_skirt(115.0, 0.70, f64::from(fs));
        let mut lp100 = BiquadBandFilter::new_bandpass_constant_skirt(115.0, 0.70, f64::from(fs));
        let mut e0 = 0.0_f64;
        let mut e100 = 0.0_f64;
        for idx in 0..n {
            let y0 = lp0.tick(f64::from(mix0[idx]));
            let y100 = lp100.tick(f64::from(mix100[idx]));
            e0 += y0 * y0;
            e100 += y100 * y100;
        }
        assert!(e100 > e0 * 1.8);
    }

    #[test]
    fn visual_bloom_pyramid_1200_columns_track_slider_monotonicity() {
        let col = VisualBloomColumn {
            dry_peak: 0.35,
            wood_bloom_peak: 0.22,
            stage_depth_peak: 0.18,
            ..VisualBloomColumn::default()
        };
        let pyr = VisualBloomEnvelopePyramid {
            columns: vec![col; VISUAL_BLOOM_COLUMNS],
        };
        let low = RealtimeSliderParams {
            fullness_and_depth_0_to_1: 0.10,
            ..RealtimeSliderParams::default()
        };
        let high = RealtimeSliderParams {
            fullness_and_depth_0_to_1: 1.00,
            ..RealtimeSliderParams::default()
        };
        let (dry_l, tot_l) = pyr.evaluate_column_envelope(0, &low);
        let (dry_h, tot_h) = pyr.evaluate_column_envelope(0, &high);
        assert!((dry_l - dry_h).abs() < 1.0e-6);
        assert!(tot_h > tot_l);
    }

    #[test]
    fn cached_stems_len_and_rustfft_peeler_preserve_dense_128_wave_chord_overtones() {
        let Some(guitar) = lookup_book_prior("martin_d28_rosewood_dreadnought") else {
            panic!("missing guitar prior");
        };
        let fs = 48_000_u32;
        let n = 12_288_usize;
        let mut chord_f64 = vec![0.0_f64; n];
        let mut chord_f32 = Vec::with_capacity(n);
        let mut partial_freqs = Vec::with_capacity(60);
        for p in 0..60_usize {
            // 60 well-resolved chord overtones spanning 92 Hz .. ~4,160 Hz (partials 49..60 sit > 3,400 Hz).
            partial_freqs.push(92.0 + 68.95 * (p as f64));
        }
        for (idx, slot) in chord_f64.iter_mut().enumerate() {
            let t = (idx as f64) / f64::from(fs);
            let env = 0.85 + 0.15 * (-1.2 * t).exp();
            let mut acc = 0.0_f64;
            for (p, &f_hz) in partial_freqs.iter().enumerate() {
                let amp = 0.032 * (0.988_f64).powi(p as i32);
                let phase = 0.37 * (p as f64);
                acc += amp * (TAU * f_hz * t + phase).cos();
            }
            let s = env * acc;
            *slot = s;
            chord_f32.push(s as f32);
        }

        let controls = HdrSolidGradingControls {
            max_waves_per_slice: 128,
            ..HdrSolidGradingControls::default()
        };
        let stems = AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
            &chord_f32,
            fs,
            guitar,
            &[82.41, 110.0, 146.83, 196.0, 246.94, 329.63],
            &controls,
        );
        assert_eq!(stems.len(), n);
        assert!(!stems.is_empty());

        let empty_stems = AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
            &[],
            fs,
            guitar,
            &[],
            &controls,
        );
        assert_eq!(empty_stems.len(), 0);
        assert!(empty_stems.is_empty());

        // Direct 128-wave rustfft peel on the 60-partial chord must reconstruct with > 0.99
        // waveform correlation and preserve partials 49..60 without starvation.
        let (recon, kept_frames, _total_kept) =
            peel_gabor_exposure_mono(&chord_f64, fs, 4_096, 45.0, 12_000.0, 128, 3.0, 4.8);
        assert_eq!(recon.len(), n);

        let margin = 2_048_usize;
        let mut dot = 0.0_f64;
        let mut e_ref = 0.0_f64;
        let mut e_rec = 0.0_f64;
        for idx in margin..(n - margin) {
            let r0 = chord_f64[idx];
            let r1 = recon[idx];
            dot += r0 * r1;
            e_ref += r0 * r0;
            e_rec += r1 * r1;
        }
        let corr = dot / (e_ref * e_rec).sqrt().max(1.0e-18);
        assert!(
            corr > 0.99,
            "expected > 0.99 waveform correlation on 60-partial chord, got {corr:.6}"
        );

        let high_tail_cutoff_hz = partial_freqs[48] - 20.0;
        let recovered_tail_partials = kept_frames
            .iter()
            .map(|fr| {
                fr.iter()
                    .filter(|a| a.freq_hz >= high_tail_cutoff_hz)
                    .count()
            })
            .max()
            .unwrap_or(0);
        assert!(
            recovered_tail_partials >= 11,
            "expected partials 49..60 (>= 11 upper chord overtones) preserved at 128-wave ceiling, got {recovered_tail_partials}"
        );
    }

    #[test]
    fn one_sample_nan_and_8khz_early_dropout_inputs_stay_finite_and_matched_len() {
        let Some(guitar) = lookup_book_prior("martin_d28_rosewood_dreadnought") else {
            panic!("missing guitar prior");
        };
        let cfg_hi = HdrSolidGradingControls {
            damaged_cutoff_hz: 10_000.0,
            dropout_window_s: Some([0.002, 0.014]),
            ..HdrSolidGradingControls::default()
        };

        let one = [0.25_f32];
        let (out1, trash1, tel1) =
            AcousticHdrSolidPipeline::solidify_and_grade_mono(&one, 8_000, guitar, &[], &cfg_hi);
        assert_eq!(out1.len(), 1);
        assert_eq!(trash1.len(), 1);
        assert!(out1[0].is_finite() && trash1[0].is_finite());
        assert!(tel1.trash_bin_rms_dbfs.is_finite());

        let nan_buf = [f32::NAN, 0.3, f32::INFINITY, -0.3, f32::NEG_INFINITY];
        let (out_nan, trash_nan, _) = AcousticHdrSolidPipeline::solidify_and_grade_mono(
            &nan_buf,
            8_000,
            guitar,
            &[],
            &cfg_hi,
        );
        assert_eq!(out_nan.len(), nan_buf.len());
        assert_eq!(trash_nan.len(), nan_buf.len());
        assert!(out_nan.iter().all(|v| v.is_finite()));
        assert!(trash_nan.iter().all(|v| v.is_finite()));

        let stems_nan = AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
            &nan_buf,
            8_000,
            guitar,
            &[],
            &cfg_hi,
        );
        assert_eq!(stems_nan.len(), nan_buf.len());
        assert!(stems_nan
            .dry_core_strings_mono
            .iter()
            .all(|v| v.is_finite()));
    }

    #[test]
    fn subnormal_silence_decay_384khz_and_four_distribution_passivity_hold() {
        let Some(guitar) = lookup_book_prior("martin_d28_rosewood_dreadnought") else {
            panic!("missing guitar prior");
        };
        let tuning = [82.41, 110.0, 146.83, 196.0, 246.94, 329.63];
        let distributions = [1.0_f64, 3.0_f64, 0.01_f64, -1.0_f64];

        for sr in [48_000_u32, 384_000_u32] {
            let expected_dt = 1.0 / f64::from(sr);
            let mut d1_trace = Vec::with_capacity(12_256);
            let mut d4_trace = Vec::with_capacity(12_256);

            for &scale in &distributions {
                let mut body =
                    PassiveMonoSympatheticBody::from_prior_and_tuning(guitar, sr, &tuning, 0.85);
                assert!(
                    (body.dt - expected_dt).abs() <= 1.0e-18,
                    "sr={sr}: expected exact dt={expected_dt}, got {}",
                    body.dt
                );
                let mut bq =
                    BiquadBandFilter::new_bandpass_constant_skirt(220.0, 1.4, f64::from(sr));
                let mut ap = SchroederAllpassDiffuser::new(2.7, 0.52, f64::from(sr));

                for n in 0..256_usize {
                    let t = (n as f64) * expected_dt;
                    let drive = scale
                        * (0.55 * (TAU * 110.0 * t).sin()
                            + 0.30 * (TAU * 220.0 * t).cos()
                            + 0.15 * (TAU * 329.63 * t).sin());
                    let y = body.tick_mono_with_palm_mute(drive, 0.0);
                    let y_bq = bq.tick(y);
                    let y_ap = ap.tick(y_bq);
                    assert!(y.is_finite() && (y == 0.0 || y.is_normal()));
                    assert!(y_ap.is_finite() && (y_ap == 0.0 || y_ap.is_normal()));
                    if (scale - 1.0).abs() < 1.0e-12 {
                        d1_trace.push(y);
                    } else if (scale + 1.0).abs() < 1.0e-12 {
                        d4_trace.push(y);
                    }
                }

                let mut e_prev = body.total_energy_joules();
                assert!(e_prev > 0.0 && e_prev.is_finite());

                for _ in 0..12_000_usize {
                    let y = body.tick_mono_with_palm_mute(0.0, 1.0);
                    let y_bq = bq.tick(0.0);
                    let y_ap = ap.tick(0.0);
                    let e_next = body.total_energy_joules();
                    assert!(
                        e_next <= e_prev + 1.0e-12,
                        "sr={sr} scale={scale}: Hamiltonian energy grew {e_next} > {e_prev}"
                    );
                    assert!(
                        body.q
                            .iter()
                            .chain(body.v.iter())
                            .all(|&s| s == 0.0 || s.is_normal()),
                        "sr={sr} scale={scale}: subnormal or non-finite modal state detected"
                    );
                    assert!(
                        (bq.z1 == 0.0 || bq.z1.is_normal())
                            && (bq.z2 == 0.0 || bq.z2.is_normal())
                            && (y_bq == 0.0 || y_bq.is_normal())
                            && (y_ap == 0.0 || y_ap.is_normal()),
                        "sr={sr} scale={scale}: subnormal filter/allpass state detected"
                    );
                    if (scale - 1.0).abs() < 1.0e-12 {
                        d1_trace.push(y);
                    } else if (scale + 1.0).abs() < 1.0e-12 {
                        d4_trace.push(y);
                    }
                    e_prev = e_next;
                }

                // Complete full palm-mute ring-down (~0.85 s wall-clock) to verify exact +0.0 quiescence.
                let ringdown_rem = ((sr as usize) * 85 / 100).saturating_sub(12_000);
                for _ in 0..ringdown_rem {
                    let y = body.tick_mono_with_palm_mute(0.0, 1.0);
                    assert!(y == 0.0 || y.is_normal());
                }
                assert!(
                    body.q
                        .iter()
                        .chain(body.v.iter())
                        .all(|&s| s == 0.0 && !s.is_sign_negative()),
                    "sr={sr} scale={scale}: expected exact +0.0 quiescent modal state after palm-mute ring-down"
                );
                assert_eq!(body.total_energy_joules(), 0.0);
            }

            assert_eq!(d1_trace.len(), d4_trace.len());
            for (idx, (&yp, &yn)) in d1_trace.iter().zip(d4_trace.iter()).enumerate() {
                assert!(
                    (yp + yn).abs() <= 1.0e-15,
                    "sr={sr} sample={idx}: polarity antisymmetry violated ({yp} vs {yn})"
                );
            }
        }
    }
}
