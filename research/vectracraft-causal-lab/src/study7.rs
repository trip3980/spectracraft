//! Study 7 Laws 11–14: Multi-Note Body Tomography, Step S6 Room Survival,
//! Polyphonic Ring-Over Complex Subtraction, and Cross-Harmonic Phase Locking.
//!
//! Isolated Track B module (zero Track A `vectracraft-mono` coupling).
//! Zero `.unwrap()` / `.expect()`, zero `unsafe`, zero panics in production paths.
//! Maps verbatim to `docs/bible/05_VECTRACRAFT_STUDY7_MULTINOTE_ROOM_POLYPHONY_AND_AI_SMEAR.md`.

use std::f64::consts::PI;

/// Law 11: Minimum pitch-diverse notes required for body tomography inference.
pub const LAW11_MIN_NOTES: usize = 8;
/// Law 11: Maximum allowed per-band relative frequency std (`std / mean < 1.5%`).
pub const LAW11_MAX_FREQ_REL_STD: f64 = 0.015;
/// Law 11: Minimum cross-note log-energy Lorentzian admittance correlation (`R >= 0.78`).
pub const LAW11_MIN_LORENTZ_R: f64 = 0.78;
/// Law 11: Resonance proximity threshold for 2-way mechanical bridge drawdown check.
pub const LAW11_MIN_RESONANCE_PROX: f64 = 0.20;
/// Law 11: Minimum mean decay-rate excess (`alpha_obs - alpha_fit > 0.18 1/s`) on resonance.
pub const LAW11_MIN_TWO_WAY_LOAD_SHIFT: f64 = 0.18;
/// Law 11: Minimum OLS bridge-admittance coupling slope (`kappa_hat > 0.25 1/s`).
pub const LAW11_MIN_KAPPA_SLOPE: f64 = 0.25;
/// Law 11: Maximum shimmer energy below which a phrase is considered clean dry.
pub const LAW11_MIN_SHIMMER_ENERGY: f64 = 5.0e-4;

/// Law 12: Minimum pitch-diverse notes before spectral room subtraction is permitted.
pub const LAW12_MIN_DEROOMING_NOTES: usize = 12;
/// Law 12: Broadband synchronous notch threshold (`dB`) for post-mic room dropout detection.
pub const LAW12_BROADBAND_NOTCH_DB: f64 = 8.5;
/// Law 12: Thermodynamic slope safety factor over nominal `60 / RT60` room decay rate.
pub const LAW12_THERMO_SAFETY_FACTOR: f64 = 3.2;
/// Law 12: Additive reverberant transient margin (`85.0 dB/s`, Sec. 11.2 Eq. 525).
pub const LAW12_THERMO_MARGIN_DB_PER_S: f64 = 85.0;
/// Law 12: Clamped lower bound on estimated `RT60` (seconds).
pub const LAW12_MIN_RT60_S: f64 = 0.15;
/// Law 12: Clamped upper bound on estimated `RT60` (seconds).
pub const LAW12_MAX_RT60_S: f64 = 2.50;

/// Law 13: Minimum pre-onset lead time (seconds) required to lock Note 1 state.
pub const LAW13_MIN_PRE_ONSET_LEAD_S: f64 = 0.060;

/// Law 14: Causal pick-scrape attack protection window (seconds) after note onset.
pub const LAW14_PICK_SCRAPE_PROTECT_S: f64 = 0.045;
/// Law 14: Mean second-circular-difference phase roughness threshold.
pub const LAW14_MAX_PHASE_ROUGHNESS: f64 = 0.06;

/// Complex phasor `(re, im)`.
pub type Complex64 = (f64, f64);

/// Law 11 multi-note body tomography classification outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TomographyVerdict {
    InsufficientContext,
    Clean,
    ConsistentOneWayResonator,
    TwoWayMechanicalBodyConfirmed,
    ArtificialShimmerDetected,
}

/// Law 13 polyphonic ring-over subtraction policy decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolyphonyAction {
    SubtractComplexState,
    AbstainSimultaneousCollision,
}

/// Inputs to the Law 11 whole-performance body tomography classifier.
pub struct BodyTomographyInput<'a> {
    pub num_notes: usize,
    pub max_shimmer_energy: f64,
    pub shimmer_freqs_hz: &'a [f64],
    pub obs_energies: &'a [f64],
    pub lorentz_expected: &'a [f64],
    pub string_decay_excess: &'a [f64],
    pub resonance_proximities: &'a [f64],
}

/// Law 11: Lorentzian mechanical admittance `Gamma^2 / ((f - Omega)^2 + Gamma^2)`.
#[inline]
pub fn lorentzian_admittance(freq_hz: f64, mode_freq_hz: f64, bandwidth_hz: f64) -> f64 {
    if !freq_hz.is_finite() || !mode_freq_hz.is_finite() || !bandwidth_hz.is_finite() {
        return 0.0;
    }
    let gb = bandwidth_hz.max(1.0e-9);
    let ratio = (freq_hz - mode_freq_hz) / gb;
    let denom = 1.0 + ratio * ratio;
    if denom.is_finite() {
        1.0 / denom
    } else {
        0.0
    }
}

fn peak_abs(xs: &[f64]) -> f64 {
    xs.iter().fold(
        0.0_f64,
        |m, v| if v.is_finite() { m.max(v.abs()) } else { m },
    )
}

fn mean(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    let peak = peak_abs(xs);
    if peak <= 0.0 {
        return 0.0;
    }
    let scale = if peak > 1.0e100 { peak } else { 1.0 };
    (xs.iter().map(|v| *v / scale).sum::<f64>() / (xs.len() as f64)) * scale
}

fn pop_std(xs: &[f64], mu: f64) -> f64 {
    if xs.is_empty() || !mu.is_finite() {
        return 0.0;
    }
    let peak = peak_abs(xs).max(mu.abs());
    if peak <= 0.0 {
        return 0.0;
    }
    let scale = if peak > 1.0e50 { peak } else { 1.0 };
    let mu_s = mu / scale;
    let var = xs
        .iter()
        .map(|v| {
            let d = (*v / scale) - mu_s;
            d * d
        })
        .sum::<f64>()
        / (xs.len() as f64);
    if var.is_finite() {
        let out = var.max(0.0).sqrt() * scale;
        if out.is_finite() {
            out
        } else {
            0.0
        }
    } else {
        0.0
    }
}

/// Pearson correlation between two equal-length slices (returns `0.0` if degenerate).
pub fn pearson_correlation(xs: &[f64], ys: &[f64]) -> f64 {
    let n = xs.len().min(ys.len());
    if n < 2 {
        return 0.0;
    }
    let xs = &xs[..n];
    let ys = &ys[..n];
    if xs.iter().chain(ys.iter()).any(|v| !v.is_finite()) {
        return 0.0;
    }
    let px = peak_abs(xs);
    let py = peak_abs(ys);
    if px <= 1.0e-300 || py <= 1.0e-300 {
        return 0.0;
    }
    let kx = if px > 1.0 { px } else { 1.0 };
    let ky = if py > 1.0 { py } else { 1.0 };
    let mx = xs.iter().map(|x| *x / kx).sum::<f64>() / (n as f64);
    let my = ys.iter().map(|y| *y / ky).sum::<f64>() / (n as f64);
    let var_x = xs
        .iter()
        .map(|x| {
            let dx = (*x / kx) - mx;
            dx * dx
        })
        .sum::<f64>()
        / (n as f64);
    let var_y = ys
        .iter()
        .map(|y| {
            let dy = (*y / ky) - my;
            dy * dy
        })
        .sum::<f64>()
        / (n as f64);
    let sx = var_x.max(0.0).sqrt();
    let sy = var_y.max(0.0).sqrt();
    if !sx.is_finite() || !sy.is_finite() || sx <= 1.0e-12 || sy <= 1.0e-12 {
        return 0.0;
    }
    let cov = xs
        .iter()
        .zip(ys.iter())
        .map(|(x, y)| ((*x / kx) - mx) * ((*y / ky) - my))
        .sum::<f64>()
        / (n as f64);
    let r = cov / (sx * sy);
    if r.is_finite() {
        r.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// Law 11: Split sorted shimmer frequencies into 3 quantile bands and test stability.
pub fn has_three_invariant_world_modes(shimmer_freqs_hz: &[f64]) -> bool {
    if shimmer_freqs_hz.len() < 6 {
        return false;
    }
    let mut sorted = shimmer_freqs_hz
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .collect::<Vec<f64>>();
    if sorted.len() < 6 {
        return false;
    }
    sorted.sort_by(f64::total_cmp);
    let len = sorted.len();
    let base = len / 3;
    let rem = len % 3;
    let mut start = 0usize;
    let mut max_rel_std = 0.0_f64;
    for b in 0..3 {
        let size = base + usize::from(b < rem);
        if size < 2 {
            return false;
        }
        let band = &sorted[start..start + size];
        start += size;
        let mu = mean(band);
        if !mu.is_finite() || mu <= 0.0 {
            return false;
        }
        let std = pop_std(band, mu);
        let rel_std = std / (mu.abs() + 1.0e-9);
        if !rel_std.is_finite() {
            return false;
        }
        if rel_std > max_rel_std {
            max_rel_std = rel_std;
        }
    }
    max_rel_std.is_finite() && max_rel_std < LAW11_MAX_FREQ_REL_STD
}

/// Law 11: Ordinary-least-squares bridge coupling slope
/// `kappa_hat = cov(delta_alpha, Lambda) / var(Lambda)` (Sec. 11.1 Eq. 518).
pub fn estimate_bridge_coupling_kappa(
    string_decay_excess: &[f64],
    resonance_proximities: &[f64],
) -> f64 {
    let mut pairs = Vec::new();
    let mut max_x = 0.0_f64;
    let mut max_y = 0.0_f64;
    for (&exc, &prox) in string_decay_excess.iter().zip(resonance_proximities.iter()) {
        if exc.is_finite() && prox.is_finite() {
            max_x = max_x.max(prox.abs());
            max_y = max_y.max(exc.abs());
            pairs.push((prox, exc));
        }
    }
    if pairs.len() < 2 {
        return 0.0;
    }
    let sx = if max_x > 1.0e6 { max_x } else { 1.0 };
    let sy = if max_y > 1.0e6 { max_y } else { 1.0 };
    let n = pairs.len() as f64;
    let mean_x = pairs.iter().map(|(x, _)| *x / sx).sum::<f64>() / n;
    let mean_y = pairs.iter().map(|(_, y)| *y / sy).sum::<f64>() / n;
    if !mean_x.is_finite() || !mean_y.is_finite() {
        return 0.0;
    }
    let mut cov = 0.0_f64;
    let mut var_x = 0.0_f64;
    for (x, y) in pairs {
        let dx = (x / sx) - mean_x;
        let dy = (y / sy) - mean_y;
        cov += dx * dy;
        var_x += dx * dx;
    }
    if !var_x.is_finite() || !cov.is_finite() || var_x <= 1.0e-12 {
        0.0
    } else {
        let kappa = (cov / var_x) * (sy / sx);
        if kappa.is_finite() {
            kappa
        } else {
            0.0
        }
    }
}

/// Law 11: Whole-performance body tomography and two-way mechanical coupling classifier.
pub fn classify_body_tomography(input: &BodyTomographyInput<'_>) -> TomographyVerdict {
    if input.num_notes < LAW11_MIN_NOTES {
        return TomographyVerdict::InsufficientContext;
    }
    if !input.max_shimmer_energy.is_finite() || input.max_shimmer_energy < LAW11_MIN_SHIMMER_ENERGY
    {
        return TomographyVerdict::Clean;
    }
    let freq_invariant = has_three_invariant_world_modes(input.shimmer_freqs_hz);
    let mut obs_log = Vec::new();
    let mut exp_log = Vec::new();
    for (&eo, &ee) in input.obs_energies.iter().zip(input.lorentz_expected.iter()) {
        if eo.is_finite() && ee.is_finite() {
            obs_log.push((eo.max(0.0) + 1.0e-6).log10());
            exp_log.push((ee.max(0.0) + 1.0e-6).log10());
        }
    }
    if obs_log.len() < 2 {
        return TomographyVerdict::InsufficientContext;
    }
    let r_lorentz = pearson_correlation(&obs_log, &exp_log);

    if !freq_invariant || r_lorentz < LAW11_MIN_LORENTZ_R {
        return TomographyVerdict::ArtificialShimmerDetected;
    }

    let kappa_hat =
        estimate_bridge_coupling_kappa(input.string_decay_excess, input.resonance_proximities);
    let mut load_sum = 0.0_f64;
    let mut load_count = 0usize;
    for (exc, prox) in input
        .string_decay_excess
        .iter()
        .zip(input.resonance_proximities.iter())
    {
        if exc.is_finite() && prox.is_finite() && *prox > LAW11_MIN_RESONANCE_PROX {
            load_sum += *exc;
            load_count += 1;
        }
    }
    if kappa_hat > LAW11_MIN_KAPPA_SLOPE
        && load_count >= 2
        && (load_sum / (load_count as f64)) > LAW11_MIN_TWO_WAY_LOAD_SHIFT
    {
        TomographyVerdict::TwoWayMechanicalBodyConfirmed
    } else {
        TomographyVerdict::ConsistentOneWayResonator
    }
}

/// Law 12: Estimate clamped reverberation time `RT60` (seconds) from late decay slope (`dB/s`).
#[inline]
pub fn estimate_rt60_seconds(late_slope_db_per_s: f64) -> f64 {
    let slope = late_slope_db_per_s.abs().max(15.0);
    (60.0 / slope).clamp(LAW12_MIN_RT60_S, LAW12_MAX_RT60_S)
}

/// Law 12: Maximum physically allowed broadband room decay slope (`dB/s`, Sec. 11.2 Eq. 525):
/// `3.2 * (60 / RT60) + 85.0 dB/s`.
#[inline]
pub fn room_thermodynamic_drop_bound_db_per_s(rt60_s: f64) -> f64 {
    let safe_rt60 = if rt60_s.is_finite() {
        rt60_s
    } else {
        LAW12_MIN_RT60_S
    };
    let clamped = safe_rt60.clamp(LAW12_MIN_RT60_S, LAW12_MAX_RT60_S);
    LAW12_THERMO_SAFETY_FACTOR * (60.0 / clamped) + LAW12_THERMO_MARGIN_DB_PER_S
}

fn median_slice(vals: &[f64]) -> f64 {
    let mut buf: Vec<f64> = vals.iter().copied().filter(|v| v.is_finite()).collect();
    if buf.is_empty() {
        return 0.0;
    }
    buf.sort_by(f64::total_cmp);
    let mid = buf.len() / 2;
    if buf.len() % 2 == 1 {
        buf[mid]
    } else {
        0.5 * (buf[mid - 1] + buf[mid])
    }
}

/// Law 12: Detect post-microphone digital dropouts violating room `RT60` thermodynamics.
pub fn detect_post_mic_room_dropout(broadband_db: &[f64], hop_dt_s: f64, rt60_s: f64) -> bool {
    if broadband_db.len() < 24 || !hop_dt_s.is_finite() || hop_dt_s <= 0.0 {
        return false;
    }
    let bound = room_thermodynamic_drop_bound_db_per_s(rt60_s);
    let half_k = 7usize;
    let end = broadband_db.len().saturating_sub(12);
    if end <= 10 {
        return false;
    }

    let mut max_notch = 0.0_f64;
    let mut max_drop_rate = 0.0_f64;
    for i in 10..end {
        let lo = i.saturating_sub(half_k);
        let hi = (i + half_k + 1).min(broadband_db.len());
        let bg = median_slice(&broadband_db[lo..hi]);
        let notch = bg - broadband_db[i];
        if notch.is_finite() && notch > max_notch {
            max_notch = notch;
        }
        if i + 1 < broadband_db.len() {
            let rate = -(broadband_db[i + 1] - broadband_db[i]) / hop_dt_s;
            if rate.is_finite() && rate > max_drop_rate {
                max_drop_rate = rate;
            }
        }
    }
    max_notch >= LAW12_BROADBAND_NOTCH_DB && max_drop_rate > bound
}

/// Law 12: Prohibit naive spectral room subtraction when fewer than 12 pitch-diverse notes exist.
#[inline]
pub fn allow_spectral_room_subtraction(num_pitch_diverse_notes: usize) -> bool {
    num_pitch_diverse_notes >= LAW12_MIN_DEROOMING_NOTES
}

/// Law 13: Permit complex-state ring-over subtraction only with `>= 60 ms` pre-onset lead time.
#[inline]
pub fn plan_polyphonic_subtraction(onset_lead_s: f64) -> PolyphonyAction {
    if onset_lead_s.is_finite() && onset_lead_s >= LAW13_MIN_PRE_ONSET_LEAD_S {
        PolyphonyAction::SubtractComplexState
    } else {
        PolyphonyAction::AbstainSimultaneousCollision
    }
}

/// Law 13: Complex vector subtraction `z_mix - z_pred_1` (preserves cross-term phase).
#[inline]
pub fn subtract_complex_phasor(z_mix: Complex64, z_pred_1: Complex64) -> Complex64 {
    if !z_mix.0.is_finite()
        || !z_mix.1.is_finite()
        || !z_pred_1.0.is_finite()
        || !z_pred_1.1.is_finite()
    {
        return (0.0, 0.0);
    }
    let re = z_mix.0 - z_pred_1.0;
    let im = z_mix.1 - z_pred_1.1;
    if re.is_finite() && im.is_finite() {
        (re, im)
    } else {
        (0.0, 0.0)
    }
}

/// Law 13: Propagate a pre-locked ringing harmonic phasor forward by `dt_s` seconds.
#[inline]
pub fn propagate_ringing_phasor(
    z_ref: Complex64,
    alpha_per_s: f64,
    freq_hz: f64,
    dt_s: f64,
) -> Complex64 {
    if !z_ref.0.is_finite()
        || !z_ref.1.is_finite()
        || !alpha_per_s.is_finite()
        || !freq_hz.is_finite()
        || !dt_s.is_finite()
        || dt_s < 0.0
    {
        return (0.0, 0.0);
    }
    let atten = (-alpha_per_s.max(0.0) * dt_s).exp();
    let theta = 2.0 * PI * freq_hz * dt_s;
    if !atten.is_finite() || !theta.is_finite() {
        return (0.0, 0.0);
    }
    let (s, c) = theta.sin_cos();
    let re = atten * (z_ref.0 * c - z_ref.1 * s);
    let im = atten * (z_ref.0 * s + z_ref.1 * c);
    if re.is_finite() && im.is_finite() {
        (re, im)
    } else {
        (0.0, 0.0)
    }
}

/// Law 14: Protect verified pick-scrape attack transients inside `[0, 45 ms]` of note onset.
#[inline]
pub fn is_pick_scrape_protected(time_since_onset_s: f64) -> bool {
    time_since_onset_s.is_finite()
        && (0.0..=LAW14_PICK_SCRAPE_PROTECT_S).contains(&time_since_onset_s)
}

#[inline]
fn cmul(a: Complex64, b: Complex64) -> Complex64 {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

#[inline]
fn conj(a: Complex64) -> Complex64 {
    (a.0, -a.1)
}

#[inline]
fn cnorm(a: Complex64) -> f64 {
    a.0.hypot(a.1)
}

/// Law 14: Window-centered continuous-frequency DTFT phasor (zero bin-rounding phase jumps).
pub fn centered_dtft_phasor(frame: &[f64], window: &[f64], fs: f64, freq_hz: f64) -> Complex64 {
    let w_len = frame.len().min(window.len());
    if w_len == 0 || !fs.is_finite() || fs <= 0.0 || !freq_hz.is_finite() {
        return (0.0, 0.0);
    }
    let half = (w_len as f64) * 0.5;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for j in 0..w_len {
        let fj = frame[j];
        let wj = window[j];
        if !fj.is_finite() || !wj.is_finite() {
            continue;
        }
        let wv = fj.clamp(-1.0e6, 1.0e6) * wj.clamp(-1.0e6, 1.0e6);
        let t_rel = ((j as f64) - half) / fs;
        let cycles = -freq_hz * t_rel;
        let angle = if cycles.is_finite() {
            2.0 * PI * cycles.rem_euclid(1.0)
        } else {
            0.0
        };
        let (s, c) = angle.sin_cos();
        re += wv * c;
        im += wv * s;
    }
    if re.is_finite() && im.is_finite() {
        (re, im)
    } else {
        (0.0, 0.0)
    }
}

/// Law 14: Waveshaper-invariant relative unit phasor `normalize(Z_m * conj(u_1)^m)`.
pub fn relative_waveshaper_unit_phasor(z_m: Complex64, z_1: Complex64, m: u32) -> Complex64 {
    if !z_m.0.is_finite() || !z_m.1.is_finite() || !z_1.0.is_finite() || !z_1.1.is_finite() {
        return (0.0, 0.0);
    }
    let n1 = cnorm(z_1);
    if !n1.is_finite() || n1 <= 1.0e-15 {
        return (0.0, 0.0);
    }
    let theta1 = z_1.1.atan2(z_1.0);
    let ang = -(m as f64) * theta1;
    let (s, c) = ang.sin_cos();
    let pow = (c, s);
    let rel = cmul(z_m, pow);
    let nr = cnorm(rel);
    if !nr.is_finite() || nr <= 1.0e-15 {
        return (0.0, 0.0);
    }
    (rel.0 / nr, rel.1 / nr)
}

/// Law 14: Second circular difference roughness `1 - mean(Re(d2))` over unit phasors.
pub fn second_circular_diff_roughness(u_rel: &[Complex64]) -> f64 {
    if u_rel.len() < 3 {
        return 0.0;
    }
    let mut unit = Vec::with_capacity(u_rel.len());
    for &z in u_rel {
        if !z.0.is_finite() || !z.1.is_finite() {
            return 1.0;
        }
        let n = cnorm(z);
        if !n.is_finite() || n <= 1.0e-15 {
            unit.push((0.0, 0.0));
        } else {
            unit.push((z.0 / n, z.1 / n));
        }
    }
    let mut d1 = Vec::with_capacity(unit.len() - 1);
    for i in 1..unit.len() {
        d1.push(cmul(unit[i], conj(unit[i - 1])));
    }
    let mut re_sum = 0.0_f64;
    let n2 = d1.len() - 1;
    for i in 1..d1.len() {
        let d2 = cmul(d1[i], conj(d1[i - 1]));
        re_sum += d2.0;
    }
    let rough = 1.0 - (re_sum / (n2 as f64));
    if rough.is_finite() {
        rough.clamp(0.0, 2.0)
    } else {
        1.0
    }
}

/// Law 14: Flag neural vocoder/diffusion phase-smear when mean cross-harmonic roughness > `0.06`.
#[inline]
pub fn audit_neural_phase_smear(roughness_per_harmonic: &[f64]) -> bool {
    let mut sum = 0.0_f64;
    let mut count = 0usize;
    for &r in roughness_per_harmonic {
        if r.is_finite() {
            sum += r;
            count += 1;
        }
    }
    count > 0 && (sum / count as f64) > LAW14_MAX_PHASE_ROUGHNESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn law11_separates_two_way_body_one_way_eq_and_fake_shimmer() {
        let mut freqs = Vec::with_capacity(18);
        for _ in 0..6 {
            freqs.push(350.0);
            freqs.push(550.0);
            freqs.push(840.0);
        }
        let exp = [0.02, 0.05, 0.12, 0.25, 0.04, 0.18, 0.30, 0.09, 0.15];
        let obs = exp;
        let prox = [0.05, 0.45, 0.62, 0.03];
        let exc_two_way = [0.01, 0.65, 0.80, 0.02];
        let exc_one_way = [0.01, 0.02, -0.01, 0.00];

        let two_way = classify_body_tomography(&BodyTomographyInput {
            num_notes: 12,
            max_shimmer_energy: 0.30,
            shimmer_freqs_hz: &freqs,
            obs_energies: &obs,
            lorentz_expected: &exp,
            string_decay_excess: &exc_two_way,
            resonance_proximities: &prox,
        });
        assert_eq!(two_way, TomographyVerdict::TwoWayMechanicalBodyConfirmed);

        let one_way = classify_body_tomography(&BodyTomographyInput {
            num_notes: 12,
            max_shimmer_energy: 0.30,
            shimmer_freqs_hz: &freqs,
            obs_energies: &obs,
            lorentz_expected: &exp,
            string_decay_excess: &exc_one_way,
            resonance_proximities: &prox,
        });
        assert_eq!(one_way, TomographyVerdict::ConsistentOneWayResonator);

        let fake_obs = [0.30, 0.01, 0.22, 0.02, 0.28, 0.01, 0.03, 0.29, 0.01];
        let fake = classify_body_tomography(&BodyTomographyInput {
            num_notes: 12,
            max_shimmer_energy: 0.30,
            shimmer_freqs_hz: &freqs,
            obs_energies: &fake_obs,
            lorentz_expected: &exp,
            string_decay_excess: &exc_one_way,
            resonance_proximities: &prox,
        });
        assert_eq!(fake, TomographyVerdict::ArtificialShimmerDetected);
    }

    #[test]
    fn law12_room_dropout_and_derooming_guard() {
        let rt60 = estimate_rt60_seconds(120.0);
        assert!((rt60 - 0.5).abs() < 1.0e-9);
        assert!((estimate_rt60_seconds(25.0) - 2.4).abs() < 1.0e-9);
        assert!((room_thermodynamic_drop_bound_db_per_s(0.5) - 469.0).abs() < 1.0e-9);
        assert!(!allow_spectral_room_subtraction(4));
        assert!(allow_spectral_room_subtraction(12));

        let mut clean = vec![-20.0_f64; 60];
        for (i, v) in clean.iter_mut().enumerate() {
            *v -= (i as f64) * 0.12;
        }
        assert!(!detect_post_mic_room_dropout(&clean, 0.008, rt60));

        let mut dropped = clean;
        for v in dropped.iter_mut().take(34).skip(30) {
            *v -= 18.0;
        }
        assert!(detect_post_mic_room_dropout(&dropped, 0.008, rt60));
    }

    #[test]
    fn law13_and_law14_guards_hold() {
        assert_eq!(
            plan_polyphonic_subtraction(0.180),
            PolyphonyAction::SubtractComplexState
        );
        assert_eq!(
            plan_polyphonic_subtraction(0.0),
            PolyphonyAction::AbstainSimultaneousCollision
        );

        let z1 = (3.2_f64, -1.1_f64);
        let z2 = (-0.7_f64, 0.8_f64);
        let z_mix = (z1.0 + z2.0, z1.1 + z2.1);
        let rec = subtract_complex_phasor(z_mix, z1);
        assert!((rec.0 - z2.0).abs() < 1.0e-12 && (rec.1 - z2.1).abs() < 1.0e-12);

        assert!(is_pick_scrape_protected(0.025));
        assert!(!is_pick_scrape_protected(0.060));
        assert!(!audit_neural_phase_smear(&[0.01, 0.02, 0.015, 0.012]));
        assert!(audit_neural_phase_smear(&[0.14, 0.18, 0.22, 0.19]));
    }

    #[test]
    fn law11_and_law12_ignore_isolated_nan_poisoning() {
        let mut freqs = Vec::with_capacity(18);
        for _ in 0..6 {
            freqs.push(350.0);
            freqs.push(550.0);
            freqs.push(840.0);
        }
        let nan_obs = [f64::NAN; 9];
        let exp = [0.02, 0.05, 0.12, 0.25, 0.04, 0.18, 0.30, 0.09, 0.15];
        let prox = [0.05, 0.45, 0.62, 0.03];
        let exc = [0.01, 0.65, 0.80, 0.02];
        assert_eq!(
            classify_body_tomography(&BodyTomographyInput {
                num_notes: 12,
                max_shimmer_energy: 0.30,
                shimmer_freqs_hz: &freqs,
                obs_energies: &nan_obs,
                lorentz_expected: &exp,
                string_decay_excess: &exc,
                resonance_proximities: &prox,
            }),
            TomographyVerdict::InsufficientContext
        );

        let mut room = vec![-20.0_f64; 60];
        for (i, v) in room.iter_mut().enumerate() {
            *v -= (i as f64) * 0.12;
        }
        room[25] = f64::NAN;
        assert!(!detect_post_mic_room_dropout(&room, 0.008, 0.5));
        for v in room.iter_mut().take(34).skip(30) {
            *v -= 18.0;
        }
        assert!(detect_post_mic_room_dropout(&room, 0.008, 0.5));
    }

    #[test]
    fn study7_scalar_helpers_guard_non_finite_inputs() {
        assert_eq!(lorentzian_admittance(f64::NAN, 440.0, 10.0), 0.0);
        assert_eq!(lorentzian_admittance(440.0, f64::INFINITY, 10.0), 0.0);
        assert_eq!(lorentzian_admittance(440.0, 440.0, f64::NAN), 0.0);
        assert_eq!(
            pearson_correlation(&[1.0, f64::NAN, 3.0], &[1.0, 2.0, 3.0]),
            0.0
        );
        assert!(room_thermodynamic_drop_bound_db_per_s(f64::NAN).is_finite());
        assert!(room_thermodynamic_drop_bound_db_per_s(f64::INFINITY).is_finite());
        let r_huge = pearson_correlation(&[1.0e200, -1.0e200], &[1.0e200, -1.0e200]);
        assert!((r_huge - 1.0).abs() < 1.0e-12);
        let z_huge = centered_dtft_phasor(&[1.0e308; 8], &[1.0; 8], 48_000.0, 6_000.0);
        assert!(z_huge.0.is_finite() && z_huge.1.is_finite());
        assert_eq!(
            subtract_complex_phasor((f64::INFINITY, 0.0), (f64::INFINITY, 0.0)),
            (0.0, 0.0)
        );
    }
}
