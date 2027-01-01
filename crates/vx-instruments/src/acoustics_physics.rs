// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Peer-reviewed acoustic physics & DSP models for VectraCraft.
//!
//! Pure Rust, deterministic, zero runtime network access, and zero external
//! training dependencies. Every equation preserves `docs/MATH_SPEC.md`
//! invariants: published reference parameters are never invented when missing,
//! and bypassed stages remain bit-identical pass-throughs.
//!
//! Implemented models:
//! - ISO 9613-1 atmospheric air absorption (`iso9613_air_absorption_db_per_m`)
//! - Johnson-Champoux-Allard (JCA) porous impedance & oblique reflection (`jca_reflection_magnitude`)
//! - Spherical-wave pressure-gradient proximity effect (Olson 1957 / Eargle 2004) (`ProximityFilter`)
//! - Cepstral minimum-phase FIR synthesis from digitized Mic Archive curves (`minimum_phase_fir_from_fr_points`)
//! - Frequency-dependent 6-band off-axis polar attenuation (`offaxis_6band_pressure`)
//! - Energy-preserving 8-channel Householder Feedback Delay Network (`LateRoomFdn`, Jot & Chaigne 1991)
//! - Stiff-string inharmonicity dispersion (Fletcher 1964) (`stiff_string_ratio`)
//! - 4-tap cubic Lagrange fractional-delay weights (Laakso et al. 1996) (`lagrange4_weights`)

#[cfg(test)]
use crate::studio_catalog::PublishedOffaxisTable;
use crate::studio_catalog::{BiotParameters, Pattern, SourceRegenKind, BANDS_HZ};
use rustfft::{num_complex::Complex, FftPlanner};
use std::f64::consts::{PI, TAU};

// ======================= 1. ISO 9613-1 AIR ABSORPTION =======================

/// ISO 9613-1:1993 atmospheric sound absorption coefficient in dB/m at frequency `freq_hz`,
/// ambient temperature `temp_c` (°C), and relative humidity `rel_humidity_pct` (0..=100%).
/// Assumes standard sea-level atmospheric pressure `p_a = 101.325 kPa`.
pub fn iso9613_air_absorption_db_per_m(freq_hz: f64, temp_c: f64, rel_humidity_pct: f64) -> f64 {
    if !freq_hz.is_finite() || freq_hz <= 0.0 {
        return 0.0;
    }
    let safe_temp = if temp_c.is_finite() {
        temp_c.clamp(-40.0, 60.0)
    } else {
        20.0
    };
    let t_k = safe_temp + 273.15;
    let t0 = 293.15_f64; // reference temperature (20 °C)
    let t01 = 273.16_f64; // triple-point isotherm temperature
    let hr = if rel_humidity_pct.is_finite() {
        rel_humidity_pct.clamp(1.0, 100.0)
    } else {
        50.0
    };
    let pr_ratio = 1.0_f64; // p_a / p_r = 101.325 / 101.325

    // Saturation vapor pressure ratio (ISO 9613-1 Annex B)
    let c_exp = -6.8346 * (t01 / t_k).powf(1.261) + 4.6151;
    let psat_pr = 10.0_f64.powf(c_exp);
    // Molar concentration of water vapor (%)
    let h = hr * psat_pr / pr_ratio;

    // Oxygen and nitrogen vibrational relaxation frequencies (Hz)
    let f_ro = pr_ratio * (24.0 + 4.04e4 * h * (0.02 + h) / (0.391 + h));
    let f_rn = pr_ratio
        * (t_k / t0).powf(-0.5)
        * (9.0 + 280.0 * h * (-4.170 * ((t_k / t0).powf(-1.0 / 3.0) - 1.0)).exp());

    let f2 = freq_hz * freq_hz;
    let term_classic = 1.84e-11 / pr_ratio * (t_k / t0).sqrt();
    let term_o2 = 0.01275 * (-2239.1 / t_k).exp() / (f_ro + f2 / f_ro);
    let term_n2 = 0.1068 * (-3352.0 / t_k).exp() / (f_rn + f2 / f_rn);

    let alpha_db_m = 8.686 * f2 * (term_classic + (t_k / t0).powf(-2.5) * (term_o2 + term_n2));
    if alpha_db_m.is_finite() {
        alpha_db_m.max(0.0)
    } else {
        0.0
    }
}

/// Linear pressure attenuation factor `10^(-alpha_dB * dist_m / 20)` across the
/// 6 octave bands `[125, 250, 500, 1000, 2000, 4000]` Hz for propagation distance `dist_m`.
pub fn air_absorption_amplitude_6band(dist_m: f64, temp_c: f64, rel_humidity_pct: f64) -> [f64; 6] {
    if !dist_m.is_finite() || dist_m <= 0.0 {
        return [1.0; 6];
    }
    BANDS_HZ.map(|f| {
        let db_per_m = iso9613_air_absorption_db_per_m(f, temp_c, rel_humidity_pct);
        10.0_f64.powf(-db_per_m * dist_m / 20.0).clamp(0.0, 1.0)
    })
}

// ======================= 2. JOHNSON-CHAMPOUX-ALLARD (JCA) =======================

/// Compute oblique-incidence pressure reflection magnitude `|R(f, theta)|` for a
/// rigid-backed porous absorber using the Johnson-Champoux-Allard (JCA) equivalent-fluid
/// model (Allard & Atalla 2009).
///
/// Returns `None` if any required Biot-JCA physical parameter or thickness is missing,
/// strictly upholding `docs/MATH_SPEC.md` (never invent missing measurements).
pub fn jca_reflection_magnitude(
    freq_hz: f64,
    incidence_rad: f64,
    thickness_mm: Option<f32>,
    biot: &BiotParameters,
) -> Option<f64> {
    let phi = f64::from(biot.porosity?);
    let sigma = f64::from(biot.airflow_resistivity_pa_s_m2?);
    let alpha_inf = f64::from(biot.tortuosity?);
    let vcl_m = f64::from(biot.vcl_um?) * 1e-6;
    let tcl_m = f64::from(biot.tcl_um?) * 1e-6;
    let d_m = f64::from(thickness_mm?) * 1e-3;

    let omega = TAU * freq_hz;
    if !freq_hz.is_finite()
        || freq_hz <= 0.0
        || !omega.is_finite()
        || !incidence_rad.is_finite()
        || !phi.is_finite()
        || !(0.01..=1.0).contains(&phi)
        || !sigma.is_finite()
        || sigma <= 0.0
        || !alpha_inf.is_finite()
        || alpha_inf < 1.0
        || !vcl_m.is_finite()
        || vcl_m <= 0.0
        || !tcl_m.is_finite()
        || tcl_m <= 0.0
        || !d_m.is_finite()
        || d_m <= 0.0
    {
        return None;
    }
    let rho0 = 1.204_f64; // air density at 20 °C (kg/m³)
    let c0 = 343.0_f64; // speed of sound (m/s)
    let z0 = rho0 * c0; // characteristic acoustic impedance of air
    let eta = 1.81e-5_f64; // dynamic viscosity of air (Pa·s)
    let gamma = 1.4_f64; // ratio of specific heats
    let p0 = 101_325.0_f64; // ambient atmospheric pressure (Pa)
    let prandtl = 0.71_f64; // Prandtl number of air
    let j = Complex::new(0.0_f64, 1.0_f64);

    // Dynamic effective density rho_eff(omega)
    let visc_inner = Complex::new(
        1.0,
        (4.0 * alpha_inf * alpha_inf * eta * rho0 * omega)
            / (sigma * sigma * vcl_m * vcl_m * phi * phi),
    )
    .sqrt();
    let rho_eff = Complex::new(alpha_inf * rho0 / phi, 0.0)
        * (Complex::new(1.0, 0.0)
            + (Complex::new(sigma * phi, 0.0) / (j * (omega * rho0 * alpha_inf))) * visc_inner);

    // Dynamic effective bulk modulus K_eff(omega)
    let therm_inner =
        Complex::new(1.0, (rho0 * omega * prandtl * tcl_m * tcl_m) / (16.0 * eta)).sqrt();
    let denom_therm = Complex::new(1.0, 0.0)
        + (Complex::new(8.0 * eta, 0.0) / (j * (omega * prandtl * rho0 * tcl_m * tcl_m)))
            * therm_inner;
    let k_eff = Complex::new(gamma * p0 / phi, 0.0)
        / (Complex::new(gamma, 0.0) - Complex::new(gamma - 1.0, 0.0) / denom_therm);

    // Characteristic impedance Z_c and complex wavenumber k_c
    let z_c = (rho_eff * k_eff).sqrt();
    let k_c = (rho_eff / k_eff).sqrt() * omega;
    let kd = k_c * d_m;

    // Rigid-backed surface impedance Z_s = -j * Z_c * cot(k_c * d)
    let sin_kd = kd.sin();
    if sin_kd.norm() < 1e-12 {
        return None;
    }
    let z_s = -j * z_c * (kd.cos() / sin_kd);
    let cos_theta = incidence_rad.cos().clamp(0.05, 1.0);
    let z0_c = Complex::new(z0, 0.0);
    let r = (z_s * cos_theta - z0_c) / (z_s * cos_theta + z0_c);
    let mag = r.norm();
    if mag.is_finite() {
        Some(mag.clamp(0.0, 1.0))
    } else {
        None
    }
}

// ======================= 3. SPHERICAL-WAVE PROXIMITY EFFECT =======================

/// First-order spherical-wave pressure-gradient proximity effect filter (Olson 1957; Eargle 2004).
///
/// For a capsule with omnidirectional fraction `alpha` (1.0 = omni, 0.5 = cardioid, 0.0 = figure-8)
/// at distance `distance_m` from a point source, acoustic particle velocity exceeds pressure by
/// `1 + c / (j * omega * r)`, producing the exact low-frequency proximity shelf:
/// `H(s) = 1 + ((1 - alpha) * c / r) / (s + omega_min)`,
/// where `omega_min = 2*pi*28 Hz` models the physical diaphragm low-frequency resonance limit so
/// gain remains bounded and finite at DC.
#[derive(Clone, Copy, Debug)]
pub struct ProximityFilter {
    bypass: bool,
    b0: f64,
    b1: f64,
    a1: f64,
    x1: f64,
    y1: f64,
}

impl ProximityFilter {
    pub fn new(
        sample_rate: u32,
        pattern: Pattern,
        distance_m: f64,
        speed_of_sound_mps: f64,
    ) -> Self {
        let grad_frac = (1.0 - pattern.alpha()).clamp(0.0, 1.0);
        let r = if distance_m.is_finite() {
            distance_m.max(0.05)
        } else {
            0.40
        };
        let c = if speed_of_sound_mps.is_finite() {
            speed_of_sound_mps.clamp(250.0, 420.0)
        } else {
            343.0
        };
        let fs = f64::from(sample_rate.clamp(8_000, 384_000));

        // Pure omni (alpha == 1.0) or very far field (> 8 m) has negligible proximity boost.
        if grad_frac < 1e-6 || r > 8.0 {
            return Self {
                bypass: true,
                b0: 1.0,
                b1: 0.0,
                a1: 0.0,
                x1: 0.0,
                y1: 0.0,
            };
        }

        // Physical corner frequency omega_p = (1 - alpha) * c / r, bounded to realistic capsule LF boost
        let omega_min = TAU * 28.0; // physical diaphragm rolloff pole (~28 Hz)
        let max_lf_gain = 4.0; // cap at +12 dB at 28 Hz to prevent subsonic overload
        let omega_zero_raw = omega_min + grad_frac * c / r;
        let omega_zero = omega_zero_raw.min(omega_min * max_lf_gain);

        // Bilinear transform of H(s) = (s + omega_zero) / (s + omega_min)
        let k = 2.0 * fs;
        let denom = k + omega_min;
        let b0 = (k + omega_zero) / denom;
        let b1 = (omega_zero - k) / denom;
        let a1 = (omega_min - k) / denom;

        Self {
            bypass: false,
            b0,
            b1,
            a1,
            x1: 0.0,
            y1: 0.0,
        }
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let safe_x = if x.is_finite() {
            flush_subnormal(x)
        } else {
            0.0
        };
        if self.bypass {
            return safe_x;
        }
        let y = flush_subnormal(self.b0 * safe_x + self.b1 * self.x1 - self.a1 * self.y1);
        self.x1 = safe_x;
        self.y1 = y;
        y
    }

    pub fn apply_slice(&mut self, input: &[f32]) -> Vec<f32> {
        if self.bypass {
            return input.to_vec();
        }
        input
            .iter()
            .map(|&s| {
                let v = if s.is_finite() { f64::from(s) } else { 0.0 };
                let out = self.process(v);
                if out.is_finite() {
                    flush_subnormal_f32(out as f32)
                } else {
                    0.0
                }
            })
            .collect()
    }
}

// ======================= 4. DIGITIZED MIC FR MINIMUM-PHASE FIR =======================

/// Interpolate a digitized frequency-response curve `[[hz, db], ...]` in log-frequency space,
/// clamping cleanly to endpoint values outside the published range.
fn interpolate_fr_db(points: &[[f32; 2]], freq_hz: f64) -> f64 {
    if points.is_empty() {
        return 0.0;
    }
    let f = freq_hz.max(1.0);
    if f <= f64::from(points[0][0]) {
        return f64::from(points[0][1]).clamp(-18.0, 18.0);
    }
    let last = points[points.len() - 1];
    if f >= f64::from(last[0]) {
        return f64::from(last[1]).clamp(-18.0, 18.0);
    }
    let log_f = f.ln();
    for pair in points.windows(2) {
        let f0 = f64::from(pair[0][0]).max(1.0);
        let f1 = f64::from(pair[1][0]).max(f0 + 1e-6);
        if f >= f0 && f <= f1 {
            let t = ((log_f - f0.ln()) / (f1.ln() - f0.ln())).clamp(0.0, 1.0);
            let db = f64::from(pair[0][1]) + t * (f64::from(pair[1][1]) - f64::from(pair[0][1]));
            return db.clamp(-18.0, 18.0);
        }
    }
    0.0
}

/// Synthesize a causal minimum-phase FIR kernel (Oppenheim & Schafer real-cepstrum method)
/// from digitized manufacturer frequency-response points `[[hz, db], ...]`.
///
/// Returns `None` when fewer than 8 valid points exist (in which case callers fall back
/// cleanly to the parametric `MicRendererProfile`). The resulting filter is unity-calibrated
/// at 1 kHz and transparently labeled as digitized-spec-derived (not a measured hardware IR).
pub fn minimum_phase_fir_from_fr_points(
    raw_points: &[[f32; 2]],
    sample_rate: u32,
    taps: usize,
) -> Option<Vec<f64>> {
    let mut pts: Vec<[f32; 2]> = raw_points
        .iter()
        .copied()
        .filter(|p| p[0].is_finite() && p[1].is_finite() && p[0] > 1.0)
        .collect();
    if pts.len() < 8 {
        return None;
    }
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]));

    let n_taps = taps.clamp(32, 256);
    let fft_len = (n_taps * 8).next_power_of_two().max(512);
    let fs = f64::from(sample_rate.clamp(8_000, 384_000));

    // Normalize curve relative to 1 kHz reference so overall loudness stays calibrated
    let ref_1k_db = interpolate_fr_db(&pts, 1000.0);

    let mut planner = FftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(fft_len);
    let ifft = planner.plan_fft_inverse(fft_len);

    // 1. Build log-magnitude spectrum ln(|H(k)|)
    let mut log_mag = vec![Complex::new(0.0_f64, 0.0_f64); fft_len];
    for k in 0..=fft_len / 2 {
        let freq = (k as f64) * fs / (fft_len as f64);
        let db = if k == 0 {
            // Gentle subsonic anchor at 15 Hz so DC stays stable
            interpolate_fr_db(&pts, 15.0) - ref_1k_db
        } else {
            interpolate_fr_db(&pts, freq) - ref_1k_db
        };
        let lin = 10.0_f64.powf(db.clamp(-18.0, 15.0) / 20.0).max(1e-4);
        let lm = Complex::new(lin.ln(), 0.0);
        log_mag[k] = lm;
        if k > 0 && k < fft_len / 2 {
            log_mag[fft_len - k] = lm;
        }
    }

    // 2. Inverse FFT -> real cepstrum c[n]
    let mut cep = log_mag;
    ifft.process(&mut cep);
    let inv_n = 1.0 / (fft_len as f64);
    for v in &mut cep {
        *v *= inv_n;
    }

    // 3. Causal minimum-phase lifter: c_min[0] = c[0], c_min[1..N/2] = 2*c[n], c_min[N/2] = c[N/2], 0 elsewhere
    for v in cep.iter_mut().take(fft_len / 2).skip(1) {
        *v *= 2.0;
    }
    for v in cep.iter_mut().skip(fft_len / 2 + 1) {
        *v = Complex::new(0.0, 0.0);
    }

    // 4. Forward FFT -> complex log spectrum -> exp -> Inverse FFT -> minimum-phase impulse response
    fft.process(&mut cep);
    for v in &mut cep {
        *v = v.exp();
    }
    ifft.process(&mut cep);

    // Extract first `n_taps` with half-Hann fade on the tail quarter to prevent truncation ripple
    let mut kernel = Vec::with_capacity(n_taps);
    let fade_start = (n_taps * 3) / 4;
    for (i, c) in cep.iter().take(n_taps).enumerate() {
        let mut h = c.re * inv_n;
        if i >= fade_start {
            let t = (i - fade_start) as f64 / ((n_taps - fade_start).max(1) as f64);
            h *= 0.5 * (1.0 + (PI * t).cos());
        }
        if !h.is_finite() {
            return None;
        }
        kernel.push(h);
    }
    Some(kernel)
}

/// Apply a causal FIR kernel cleanly to a mono signal (preserving input length).
pub fn apply_fir(input: &[f32], kernel: &[f64]) -> Vec<f32> {
    if input.is_empty() || kernel.is_empty() {
        return input.to_vec();
    }
    let n = input.len();
    let m = kernel.len();
    let mut out = vec![0.0_f32; n];
    for (i, dst) in out.iter_mut().enumerate() {
        let max_k = m.min(i + 1);
        let mut acc = 0.0_f64;
        for (k, &h_k) in kernel.iter().take(max_k).enumerate() {
            let s = f64::from(input[i - k]);
            if s.is_finite() && h_k.is_finite() {
                acc += s * h_k;
            }
        }
        *dst = if acc.is_finite() {
            flush_subnormal_f32(acc as f32)
        } else {
            0.0
        };
    }
    out
}

#[path = "acoustics_offaxis_and_fdn.rs"]
mod acoustics_offaxis_and_fdn;
pub use acoustics_offaxis_and_fdn::*;

#[inline]
pub(crate) fn flush_subnormal(v: f64) -> f64 {
    if v.is_finite() && v.abs() >= 1.0e-30 {
        v
    } else {
        0.0
    }
}

#[inline]
pub(crate) fn flush_subnormal_f32(v: f32) -> f32 {
    if v.is_finite() && v.abs() >= 1.0e-30 {
        v
    } else {
        0.0
    }
}

// ======================= 7. STIFF-STRING INHARMONICITY =======================

/// Fletcher (1964) stiff-string partial frequency ratio: `k * sqrt(1 + B * k^2)`.
/// Returns exact `k` when `inharmonicity_b <= 0.0`.
#[inline]
pub fn stiff_string_ratio(harmonic: f64, inharmonicity_b: f64) -> f64 {
    if !harmonic.is_finite() || harmonic <= 0.0 {
        return 0.0;
    }
    if inharmonicity_b <= 0.0 || !inharmonicity_b.is_finite() {
        harmonic
    } else {
        let b = inharmonicity_b.min(1.0);
        let ratio = harmonic * (1.0 + b * harmonic * harmonic).sqrt();
        if ratio.is_finite() {
            ratio
        } else {
            1.0e12
        }
    }
}

/// Physically representative dispersion coefficient `B` by source family
/// (zero for air-column / voice / neutral models so non-string instruments stay harmonic).
pub const fn inharmonicity_b_for_source(kind: SourceRegenKind) -> f64 {
    match kind {
        SourceRegenKind::PluckedElectric | SourceRegenKind::AmpCabinet => 8.0e-5,
        SourceRegenKind::PluckedAcoustic => 3.5e-5,
        SourceRegenKind::PluckedBass => 2.8e-4,
        SourceRegenKind::KeyboardStruck => 3.5e-4,
        _ => 0.0,
    }
}

// ======================= 8. CUBIC LAGRANGE FRACTIONAL DELAY =======================

/// 4-tap cubic Lagrange interpolation weights for fractional delay `frac` in `[0.0, 1.0)`
/// relative to tap indices `[-1, 0, +1, +2]` around integer delay `d0` (Laakso et al. 1996).
/// At `frac == 0.0`, returns `[0.0, 1.0, 0.0, 0.0]` identically.
#[inline]
pub fn lagrange4_weights(frac: f64) -> [f64; 4] {
    let f = if frac.is_finite() {
        frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let w_m1 = -f * (f - 1.0) * (f - 2.0) / 6.0;
    let w_0 = (f + 1.0) * (f - 1.0) * (f - 2.0) / 2.0;
    let w_p1 = -(f + 1.0) * f * (f - 2.0) / 2.0;
    let w_p2 = (f + 1.0) * f * (f - 1.0) / 6.0;
    [w_m1, w_0, w_p1, w_p2]
}

/// 16-tap Hann-windowed sinc fractional-delay weights for `frac` in `[0.0, 1.0)`
/// across tap offsets `[-7, -6, ..., 0, ..., +8]` around integer delay `d0`.
/// Preserves flat high-frequency magnitude across 20 Hz..20 kHz on physical direct paths
/// without the steep >10 kHz droop of 4-tap Lagrange interpolation.
pub fn sinc16_weights_phase(frac: f64) -> [f64; 16] {
    let f = if frac.is_finite() {
        frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut w = [0.0_f64; 16];
    if f <= 1e-12 {
        w[7] = 1.0;
        return w;
    }
    let mut sum = 0.0_f64;
    for (idx, k) in (-7_i32..=8_i32).enumerate() {
        let d = f64::from(k) - f;
        let sinc = if d.abs() < 1e-12 {
            1.0
        } else {
            let x = PI * d;
            x.sin() / x
        };
        let win = 0.5 * (1.0 + (PI * d / 8.5).cos());
        w[idx] = sinc * win;
        sum += w[idx];
    }
    if sum.abs() > 1e-12 {
        for v in &mut w {
            *v /= sum;
        }
    }
    w
}

// ======================= 9. LR4 6-BAND CROSSOVER =======================

#[derive(Clone, Copy, Debug)]
struct Biquad2 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad2 {
    fn unity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn from_norm(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        if !a0.is_finite() || a0.abs() < 1e-12 {
            return Self::unity();
        }
        let (nb0, nb1, nb2, na1, na2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
        if !nb0.is_finite()
            || !nb1.is_finite()
            || !nb2.is_finite()
            || !na1.is_finite()
            || !na2.is_finite()
        {
            return Self::unity();
        }
        Self {
            b0: nb0,
            b1: nb1,
            b2: nb2,
            a1: na1,
            a2: na2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn sanitize_fs_fc(fs: f64, fc: f64, min_fc: f64, nyq_frac: f64) -> (f64, f64) {
        let safe_fs = if fs.is_finite() {
            fs.clamp(100.0, 768_000.0)
        } else {
            48_000.0
        };
        let max_fc = (safe_fs * nyq_frac).max(min_fc);
        let safe_fc = if fc.is_finite() {
            fc.clamp(min_fc, max_fc)
        } else {
            min_fc
        };
        (safe_fs, safe_fc)
    }

    fn butterworth_lp(fs: f64, fc: f64) -> Self {
        let (fs, fc) = Self::sanitize_fs_fc(fs, fc, 15.0, 0.45);
        let w = TAU * fc / fs;
        let (s, c) = w.sin_cos();
        let alpha = s / 2.0_f64.sqrt();
        Self::from_norm(
            (1.0 - c) * 0.5,
            1.0 - c,
            (1.0 - c) * 0.5,
            1.0 + alpha,
            -2.0 * c,
            1.0 - alpha,
        )
    }

    fn butterworth_hp(fs: f64, fc: f64) -> Self {
        let (fs, fc) = Self::sanitize_fs_fc(fs, fc, 15.0, 0.45);
        let w = TAU * fc / fs;
        let (s, c) = w.sin_cos();
        let alpha = s / 2.0_f64.sqrt();
        Self::from_norm(
            (1.0 + c) * 0.5,
            -(1.0 + c),
            (1.0 + c) * 0.5,
            1.0 + alpha,
            -2.0 * c,
            1.0 - alpha,
        )
    }

    fn bandpass_const_peak(fs: f64, fc: f64, q: f64) -> Self {
        let (fs, fc) = Self::sanitize_fs_fc(fs, fc, 20.0, 0.45);
        let safe_q = if q.is_finite() { q.max(0.5) } else { 0.707 };
        let w = TAU * fc / fs;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * safe_q);
        Self::from_norm(alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * c, 1.0 - alpha)
    }

    fn highpass_q(fs: f64, fc: f64, q: f64) -> Self {
        let (fs, fc) = Self::sanitize_fs_fc(fs, fc, 10.0, 0.45);
        let safe_q = if q.is_finite() { q.max(0.25) } else { 0.707 };
        let w = TAU * fc / fs;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * safe_q);
        Self::from_norm(
            (1.0 + c) * 0.5,
            -(1.0 + c),
            (1.0 + c) * 0.5,
            1.0 + alpha,
            -2.0 * c,
            1.0 - alpha,
        )
    }

    fn lowpass_q(fs: f64, fc: f64, q: f64) -> Self {
        let (fs, fc) = Self::sanitize_fs_fc(fs, fc, 20.0, 0.46);
        let safe_q = if q.is_finite() { q.max(0.25) } else { 0.707 };
        let w = TAU * fc / fs;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * safe_q);
        Self::from_norm(
            (1.0 - c) * 0.5,
            1.0 - c,
            (1.0 - c) * 0.5,
            1.0 + alpha,
            -2.0 * c,
            1.0 - alpha,
        )
    }

    fn high_shelf(fs: f64, fc: f64, q: f64, gain_db: f64) -> Self {
        let (fs, fc) = Self::sanitize_fs_fc(fs, fc, 20.0, 0.45);
        let safe_q = if q.is_finite() { q.max(0.25) } else { 0.707 };
        let safe_gain = if gain_db.is_finite() {
            gain_db.clamp(-36.0, 36.0)
        } else {
            0.0
        };
        let w = TAU * fc / fs;
        let (s, c) = w.sin_cos();
        let a = 10.0_f64.powf(safe_gain / 40.0);
        let beta = (a.sqrt() / safe_q) * s;
        Self::from_norm(
            a * ((a + 1.0) + (a - 1.0) * c + beta),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
            a * ((a + 1.0) + (a - 1.0) * c - beta),
            (a + 1.0) - (a - 1.0) * c + beta,
            2.0 * ((a - 1.0) - (a + 1.0) * c),
            (a + 1.0) - (a - 1.0) * c - beta,
        )
    }

    /// 2nd-order Butterworth allpass matching the phase response of `LP4 + HP4` at `fc`.
    fn allpass_butterworth(fs: f64, fc: f64) -> Self {
        let (fs, fc) = Self::sanitize_fs_fc(fs, fc, 20.0, 0.45);
        let w = TAU * fc / fs;
        let (s, c) = w.sin_cos();
        let alpha = s * std::f64::consts::FRAC_1_SQRT_2;
        Self::from_norm(
            1.0 - alpha,
            -2.0 * c,
            1.0 + alpha,
            1.0 + alpha,
            -2.0 * c,
            1.0 - alpha,
        )
    }

    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        let safe_x = if x.is_finite() {
            flush_subnormal(x)
        } else {
            0.0
        };
        let y = self.b0 * safe_x + self.z1;
        self.z1 = flush_subnormal(self.b1 * safe_x - self.a1 * y + self.z2);
        self.z2 = flush_subnormal(self.b2 * safe_x - self.a2 * y);
        flush_subnormal(y)
    }
}

#[derive(Clone, Copy, Debug)]
struct Lr4Pair {
    lp1: Biquad2,
    lp2: Biquad2,
    hp1: Biquad2,
    hp2: Biquad2,
}

impl Lr4Pair {
    fn new(fs: f64, fc: f64) -> Self {
        Self {
            lp1: Biquad2::butterworth_lp(fs, fc),
            lp2: Biquad2::butterworth_lp(fs, fc),
            hp1: Biquad2::butterworth_hp(fs, fc),
            hp2: Biquad2::butterworth_hp(fs, fc),
        }
    }

    #[inline]
    fn split(&mut self, x: f64) -> (f64, f64) {
        let lo = self.lp2.tick(self.lp1.tick(x));
        let hi = self.hp2.tick(self.hp1.tick(x));
        (lo, hi)
    }
}

/// 4th-order Linkwitz-Riley (LR4, 24 dB/oct) 6-band octave crossover for reflected
/// room paths across `[125, 250, 500, 1000, 2000, 4000]` Hz.
///
/// Cascaded LR4 pairs sum to flat allpass unity magnitude across all frequencies while
/// providing 4× steeper inter-band isolation than a 1-pole crossover.
pub struct Lr4SixBandSplit {
    c0: Lr4Pair, // 176.8 Hz
    c1: Lr4Pair, // 353.6 Hz
    c2: Lr4Pair, // 707.1 Hz
    c3: Lr4Pair, // 1414.2 Hz
    c4: Lr4Pair, // 2828.4 Hz
    ap_c0_for_b2: Biquad2,
    ap_c4_for_b3: Biquad2,
    ap_c3_for_lo: Biquad2,
    ap_c4_for_lo: Biquad2,
    ap_c1_for_hi: Biquad2,
    ap_c0_for_hi: Biquad2,
}

impl Lr4SixBandSplit {
    pub fn new(sample_rate: u32) -> Self {
        let fs = f64::from(sample_rate.clamp(8_000, 384_000));
        let f0 = (125.0_f64 * 250.0).sqrt();
        let f1 = (250.0_f64 * 500.0).sqrt();
        let f2 = (500.0_f64 * 1000.0).sqrt();
        let f3 = (1000.0_f64 * 2000.0).sqrt();
        let f4 = (2000.0_f64 * 4000.0).sqrt();
        Self {
            c0: Lr4Pair::new(fs, f0),
            c1: Lr4Pair::new(fs, f1),
            c2: Lr4Pair::new(fs, f2),
            c3: Lr4Pair::new(fs, f3),
            c4: Lr4Pair::new(fs, f4),
            ap_c0_for_b2: Biquad2::allpass_butterworth(fs, f0),
            ap_c4_for_b3: Biquad2::allpass_butterworth(fs, f4),
            ap_c3_for_lo: Biquad2::allpass_butterworth(fs, f3),
            ap_c4_for_lo: Biquad2::allpass_butterworth(fs, f4),
            ap_c1_for_hi: Biquad2::allpass_butterworth(fs, f1),
            ap_c0_for_hi: Biquad2::allpass_butterworth(fs, f0),
        }
    }

    #[inline]
    pub fn split(&mut self, x: f64) -> [f64; 6] {
        // Phase-compensated balanced binary-tree LR4 split: every band traverses
        // the exact same total allpass phase A(c0)*A(c1)*A(c2)*A(c3)*A(c4),
        // guaranteeing unity flat magnitude when bands are summed.
        let (low_raw, high_raw) = self.c2.split(x);
        let low_half = self.ap_c4_for_lo.tick(self.ap_c3_for_lo.tick(low_raw));
        let high_half = self.ap_c0_for_hi.tick(self.ap_c1_for_hi.tick(high_raw));

        let (b01, b2_raw) = self.c1.split(low_half);
        let (b0, b1) = self.c0.split(b01);
        let b2 = self.ap_c0_for_b2.tick(b2_raw);

        let (b3_raw, b45) = self.c3.split(high_half);
        let b3 = self.ap_c4_for_b3.tick(b3_raw);
        let (b4, b5) = self.c4.split(b45);
        [b0, b1, b2, b3, b4, b5]
    }
}

// ======================= 10. MODAL BODY RESONATOR & ONSET TRANSIENT =======================

/// Multi-mode acoustic body, plate, cabinet, or vocal-tract parallel resonator bank
/// replacing flat static EQ with physically coupled resonant modes (`A0` Helmholtz air mode,
/// main wood/plate dipole `T(1,1)` / `B1-` / `B1+`, bridge hill, speaker cone breakup, or
/// formant clusters) summed cleanly with direct acoustic radiation.
pub struct ModalBodyResonator {
    modes: Vec<(Biquad2, f64)>,
    dry_mix: f64,
}

impl ModalBodyResonator {
    pub fn for_source(sample_rate: f64, kind: SourceRegenKind) -> Option<Self> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 {
            return None;
        }
        // (center_hz, Q, modal_gain)
        let specs: (&[(f64, f64, f64)], f64) = match kind {
            SourceRegenKind::Neutral => return None,
            SourceRegenKind::PluckedAcoustic => (
                &[
                    (98.0, 9.0, 0.28),   // A0 Helmholtz soundhole air mode
                    (196.0, 8.5, 0.32),  // T(1,1) main top-plate monopole
                    (265.0, 7.0, 0.16),  // back-plate coupled mode
                    (415.0, 6.5, 0.18),  // T(2,1) cross-dipole
                    (740.0, 5.5, 0.14),  // upper bout wood resonance
                    (1380.0, 4.5, 0.12), // bridge saddle coupling
                    (2650.0, 3.8, 0.14), // spruce shimmer / pick radiation
                ],
                0.76,
            ),
            SourceRegenKind::PluckedElectric | SourceRegenKind::AmpCabinet => (
                &[
                    (112.0, 5.0, 0.24),  // 1x12 open/closed-back cabinet resonance
                    (240.0, 3.5, 0.15),  // lower speaker box warmth
                    (920.0, 3.2, 0.16),  // paper-cone mid punch
                    (2350.0, 4.0, 0.24), // Celestion-class cone breakup presence peak
                    (3650.0, 4.2, 0.16), // voice-coil / dust-cap edge
                ],
                0.78,
            ),
            SourceRegenKind::PluckedBass => (
                &[
                    (68.0, 6.5, 0.30),  // cabinet / bass body fundamental support
                    (132.0, 5.5, 0.24), // wood body chest mode
                    (310.0, 4.5, 0.15), // neck/body growl
                    (820.0, 3.8, 0.12), // fingerboard articulation
                ],
                0.78,
            ),
            SourceRegenKind::BowedLow => (
                &[
                    (66.0, 10.0, 0.22),  // Cello A0 Helmholtz air mode
                    (134.0, 9.0, 0.30),  // B1- main wood resonance
                    (178.0, 8.5, 0.26),  // B1+ upper main wood mode
                    (395.0, 6.0, 0.16),  // body cavity resonance
                    (1180.0, 4.5, 0.18), // cello bridge hill
                    (2350.0, 4.0, 0.12), // bow rosin air
                ],
                0.74,
            ),
            SourceRegenKind::BowedHigh => (
                &[
                    (276.0, 11.0, 0.26), // Violin A0 Helmholtz air mode
                    (465.0, 9.5, 0.28),  // B1- signature body mode
                    (538.0, 9.0, 0.26),  // B1+ signature body mode
                    (1120.0, 6.0, 0.16), // transition hill
                    (2620.0, 4.8, 0.32), // BH bridge hill (signature Strad-class projection)
                    (4200.0, 4.2, 0.14), // E-string brilliance
                ],
                0.72,
            ),
            SourceRegenKind::KeyboardStruck => (
                &[
                    (110.0, 7.5, 0.22),  // spruce soundboard fundamental rib mode
                    (235.0, 6.5, 0.20),  // bridge-plate belly mode
                    (540.0, 5.5, 0.16),  // mid soundboard projection
                    (1450.0, 4.5, 0.14), // hammer-felt treble clarity
                    (2950.0, 4.0, 0.10), // cast-iron frame ring
                ],
                0.80,
            ),
            SourceRegenKind::WoodwindFlute | SourceRegenKind::WoodwindReed => (
                &[
                    (320.0, 5.0, 0.18),
                    (980.0, 5.5, 0.22),
                    (1780.0, 5.0, 0.24),
                    (3250.0, 4.2, 0.16),
                ],
                0.78,
            ),
            SourceRegenKind::BrassBright | SourceRegenKind::BrassWarm => (
                &[
                    (280.0, 4.5, 0.18),
                    (780.0, 5.0, 0.22),
                    (1650.0, 5.2, 0.26),
                    (2900.0, 4.8, 0.22),
                ],
                0.76,
            ),
            SourceRegenKind::VoiceMale => (
                &[
                    (510.0, 6.5, 0.28),  // F1 vocal-tract formant
                    (1280.0, 7.5, 0.24), // F2 vocal-tract formant
                    (2580.0, 8.0, 0.24), // F3 / singer's formant cluster
                    (3120.0, 7.0, 0.18), // F4 brilliance
                ],
                0.70,
            ),
            SourceRegenKind::VoiceFemale | SourceRegenKind::VoiceEnsemble => (
                &[
                    (660.0, 6.5, 0.28),  // F1
                    (1620.0, 7.5, 0.24), // F2
                    (2950.0, 8.0, 0.26), // F3 / presence cluster
                    (3850.0, 6.5, 0.16), // F4 air
                ],
                0.70,
            ),
            SourceRegenKind::KeyboardOrgan => (
                &[
                    (130.0, 5.0, 0.18),  // windchest / cabinet warmth
                    (480.0, 4.5, 0.16),  // principal pipe body
                    (1650.0, 4.2, 0.14), // upperwork presence
                    (3400.0, 4.0, 0.10), // pipe chiff air
                ],
                0.80,
            ),
            SourceRegenKind::Percussion => (
                &[
                    (125.0, 6.0, 0.26),  // shell fundamental cavity
                    (290.0, 5.5, 0.22),  // membrane dipole mode
                    (860.0, 4.5, 0.18),  // rim / shell crack
                    (2450.0, 4.0, 0.16), // stick / beater articulation
                ],
                0.74,
            ),
        };
        let safe_fs = sample_rate.clamp(8_000.0, 384_000.0);
        let modes = specs
            .0
            .iter()
            .filter(|&&(fc, _, _)| fc < safe_fs * 0.44)
            .map(|&(fc, q, g)| (Biquad2::bandpass_const_peak(safe_fs, fc, q), g))
            .collect();
        Some(Self {
            modes,
            dry_mix: specs.1,
        })
    }

    pub fn process_inplace(&mut self, buf: &mut [f64]) {
        for sample in buf.iter_mut() {
            let x = if sample.is_finite() {
                flush_subnormal(*sample)
            } else {
                0.0
            };
            let mut body = 0.0_f64;
            for (filt, gain) in &mut self.modes {
                body += filt.tick(x) * *gain;
            }
            *sample = flush_subnormal(self.dry_mix * x + body);
        }
    }
}

/// Physically scaled short acoustic excitation impulse at note onset (plectrum click,
/// piano hammer felt thump, bow hair catch, or vocal/wind breath consonant).
/// Returns exact `0.0` for `Neutral` or past the onset window (~8 ms).
#[inline]
pub fn synthesize_onset_transient(
    kind: SourceRegenKind,
    t_s: f64,
    white_sample: f64,
    onset_level: f64,
) -> f64 {
    if !t_s.is_finite()
        || !(0.0..=0.012).contains(&t_s)
        || !white_sample.is_finite()
        || !onset_level.is_finite()
    {
        return 0.0;
    }
    let (tau_s, amp) = match kind {
        SourceRegenKind::Neutral => return 0.0,
        SourceRegenKind::PluckedAcoustic => (0.0022, 0.11),
        SourceRegenKind::PluckedElectric | SourceRegenKind::AmpCabinet => (0.0018, 0.085),
        SourceRegenKind::PluckedBass => (0.0032, 0.075),
        SourceRegenKind::KeyboardStruck => (0.0028, 0.12),
        SourceRegenKind::BowedLow | SourceRegenKind::BowedHigh => (0.0065, 0.055),
        SourceRegenKind::WoodwindFlute | SourceRegenKind::WoodwindReed => (0.0055, 0.065),
        SourceRegenKind::BrassBright | SourceRegenKind::BrassWarm => (0.0040, 0.075),
        SourceRegenKind::VoiceMale
        | SourceRegenKind::VoiceFemale
        | SourceRegenKind::VoiceEnsemble => (0.0050, 0.045),
        SourceRegenKind::KeyboardOrgan => (0.0035, 0.040),
        SourceRegenKind::Percussion => (0.0016, 0.16),
    };
    let env = (-t_s / tau_s).exp();
    flush_subnormal(amp * onset_level.clamp(0.05, 1.5) * env * white_sample)
}

#[path = "acoustics_preamp_and_loudness.rs"]
mod acoustics_preamp_and_loudness;
pub use acoustics_preamp_and_loudness::*;

#[cfg(test)]
mod tests;
