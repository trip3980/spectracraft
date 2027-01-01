//! Independent F0 pitch agreement auditor, boundary evidence extraction, and smoothing helpers.

use crate::{dsp, valid_rate, Result};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[inline]
pub fn cents_diff(a: f64, b: f64) -> f64 {
    if !a.is_finite() || !b.is_finite() || a <= 0. || b <= 0. {
        return f64::INFINITY;
    }
    1200. * (a.log2() - b.log2())
}

pub fn interp(x: &[f64], t: f64) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    if t.is_nan() || t <= 0.0 {
        return if x[0].is_finite() { x[0] } else { 0.0 };
    }
    let last = x.len() - 1;
    if t >= last as f64 {
        return if x[last].is_finite() { x[last] } else { 0.0 };
    }
    let i = t as usize;
    let lo = x[i];
    let hi = x[i + 1];
    if !lo.is_finite() || !hi.is_finite() {
        return 0.0;
    }
    let a = (t - i as f64).clamp(0.0, 1.0);
    let out = lo * (1.0 - a) + hi * a;
    if out.is_finite() {
        out
    } else {
        0.0
    }
}

fn smooth_kernel() -> &'static [f64; 17] {
    static KERNEL: OnceLock<[f64; 17]> = OnceLock::new();
    KERNEL.get_or_init(|| {
        let mut weights = [0.0_f64; 17];
        let mut sum = 0.0_f64;
        for (j, slot) in weights.iter_mut().enumerate() {
            let k = j as i32 - 8;
            let w = (-f64::from(k * k) / 8.0).exp();
            *slot = w;
            sum += w;
        }
        let inv_sum = 1.0 / sum;
        for w in &mut weights {
            *w *= inv_sum;
        }
        weights
    })
}

pub fn smooth(x: &[f64]) -> Vec<f64> {
    if x.is_empty() {
        return Vec::new();
    }
    let kernel = smooth_kernel();
    let len = x.len() as isize;
    let period = 2 * len;
    (0..x.len())
        .map(|i| {
            let base = i as isize - 8;
            let mut acc = 0.0_f64;
            for (j, &w) in kernel.iter().enumerate() {
                let k = (base + j as isize).rem_euclid(period);
                let idx = if k < len { k } else { period - 1 - k } as usize;
                let v = x[idx];
                if v.is_finite() {
                    acc += w * v;
                }
            }
            acc
        })
        .collect()
}

pub fn median_of_slice(values: &[f64]) -> f64 {
    let mut scratch: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    let n = scratch.len();
    if n == 0 {
        return 0.0;
    }
    let hi_idx = n / 2;
    let (_, &mut hi, _) = scratch.select_nth_unstable_by(hi_idx, f64::total_cmp);
    if n.is_multiple_of(2) {
        let lo = scratch[..hi_idx]
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        lo * 0.5 + hi * 0.5
    } else {
        hi
    }
}

pub fn local_floor_at_scratch(
    spec: &[f64],
    k: usize,
    max_bin: usize,
    pad_bins: usize,
    buf: &mut Vec<f64>,
) -> f64 {
    if spec.len() <= 1 {
        return 1e-12;
    }
    let last_bin = max_bin.min(spec.len() - 1);
    let guard = pad_bins.saturating_mul(2).max(4);
    let span = pad_bins.saturating_mul(5).max(16);
    buf.clear();
    let left_hi = k.saturating_sub(guard).min(spec.len());
    let left_lo = k.saturating_sub(span).max(1).min(left_hi);
    if left_lo < left_hi {
        buf.extend(
            spec[left_lo..left_hi]
                .iter()
                .copied()
                .filter(|v| v.is_finite()),
        );
    }
    let right_lo = k.saturating_add(guard).saturating_add(1);
    let right_hi = k.saturating_add(span).min(last_bin);
    if right_lo <= right_hi {
        buf.extend(
            spec[right_lo..=right_hi]
                .iter()
                .copied()
                .filter(|v| v.is_finite()),
        );
    }
    if buf.is_empty() {
        return 1e-12;
    }
    let mid = buf.len() / 2;
    let (_, &mut median, _) = buf.select_nth_unstable_by(mid, f64::total_cmp);
    median.max(1e-12)
}

#[derive(Clone, Debug, Serialize)]
pub struct IndependentPitchReport {
    pub hop_s: f64,
    pub start_s: f64,
    pub end_s: f64,
    pub total_frames: usize,
    pub both_resolved_frames: usize,
    pub agreed_within_100_cents: usize,
    pub octave_errors: usize,
    pub disagreed_non_octave: usize,
    pub unresolved_frames: usize,
    pub unresolved_reference: usize,
    pub unresolved_dry: usize,
    pub unresolved_both: usize,
    pub median_abs_cents_when_resolved: Option<f64>,
    pub envelope_correlation: Option<f64>,
}

#[allow(clippy::too_many_arguments)]
fn independent_f0_frame(
    x: &[f32],
    rate: u32,
    center: usize,
    window: &[f64],
    win_sum: f64,
    fft: &dyn rustfft::Fft<f64>,
    buf: &mut [Complex<f64>],
    scratch: &mut [Complex<f64>],
    floor_rms: f64,
) -> Option<f64> {
    let win = window.len();
    let nfft = buf.len();
    let mut energy = 0.0_f64;
    buf.fill(Complex::new(0., 0.));
    for i in 0..win {
        let v = (center + i)
            .checked_sub(win / 2)
            .and_then(|j| x.get(j))
            .copied()
            .unwrap_or(0.) as f64;
        energy += v * v;
        buf[i].re = v * window[i];
    }
    let rms = (energy / win as f64).sqrt();
    if rms < floor_rms {
        return None;
    }
    fft.process_with_scratch(buf, scratch);
    let df = f64::from(rate) / nfft as f64;
    let max_hz = 5000.0_f64.min(f64::from(rate) * 0.45);
    let max_bin = ((max_hz / df).floor() as usize).min(nfft / 2 - 1);
    let spec: Vec<f64> = buf[..=max_bin + 1]
        .iter()
        .map(|z| z.norm() * 2. / win_sum)
        .collect();
    let max_amp = spec[1..=max_bin].iter().copied().fold(0., f64::max);
    if max_amp < 1e-6 {
        return None;
    }
    let mut best_f = 0.0;
    let mut best_s = 0.0;
    let mut second_f = 0.0;
    let mut second_s = 0.0;
    let steps = 204usize;
    let mut grid_scores = vec![(0.0_f64, 0.0_f64); steps];
    let pad_bins = (nfft / win).max(2);
    let min_pk = max_amp * 0.03;
    let mut floor_scratch: Vec<f64> = Vec::with_capacity(128);
    for (idx, slot) in grid_scores.iter_mut().enumerate() {
        let f0 = 75.0 * 2_f64.powf(idx as f64 / 48.0);
        if f0 > 1400.0 {
            break;
        }
        let mut odd_s = 0.0;
        let mut even_s = 0.0;
        let mut hits = 0usize;
        let mut h1_ok = false;
        let max_h = ((max_hz / f0).floor() as usize).clamp(1, 8);
        for h in 1..=max_h {
            let k = ((h as f64 * f0 / df).round() as usize).clamp(1, max_bin);
            let lo = k.saturating_sub(1).max(1);
            let hi = (k + 1).min(max_bin);
            let pk = spec[lo..=hi].iter().copied().fold(0., f64::max);
            if pk > min_pk {
                let fl = local_floor_at_scratch(&spec, k, max_bin, pad_bins, &mut floor_scratch);
                if pk > fl * 2.4 {
                    let contrib = (pk / max_amp).sqrt() / (h as f64).powf(0.35);
                    if h == 1 {
                        h1_ok = true;
                    }
                    if h % 2 == 1 {
                        odd_s += contrib;
                    } else {
                        even_s += contrib;
                    }
                    hits += 1;
                }
            }
        }
        if hits == 0 || (hits < 2 && !h1_ok) {
            continue;
        }
        let odd_share = odd_s / (odd_s + even_s).max(1e-12);
        let penalty = if odd_share < 0.08 { 0.35 } else { 1.0 };
        let total = (odd_s + even_s) * penalty;
        *slot = (f0, total);
    }
    for idx in 1..steps - 1 {
        let (f0, sc) = grid_scores[idx];
        if sc > 0. && sc >= grid_scores[idx - 1].1 && sc >= grid_scores[idx + 1].1 {
            if sc > best_s {
                if cents_diff(f0, best_f).abs() > 100.0 {
                    second_f = best_f;
                    second_s = best_s;
                }
                best_f = f0;
                best_s = sc;
            } else if sc > second_s && cents_diff(f0, best_f).abs() > 100.0 {
                second_f = f0;
                second_s = sc;
            }
        }
    }
    if best_s < 0.85 || (second_f > 0. && second_s / best_s > 0.88) {
        return None;
    }
    Some(best_f)
}

pub fn independent_pitch_check(
    reference: &[f32],
    dry: &[f32],
    rate: u32,
    start_s: f64,
    end_s: f64,
) -> Result<IndependentPitchReport> {
    if reference.len() != dry.len()
        || !valid_rate(rate)
        || reference.is_empty()
        || !start_s.is_finite()
        || !end_s.is_finite()
        || end_s <= start_s
    {
        return Err("Invalid independent pitch check arguments".into());
    }
    if reference.iter().any(|s| !s.is_finite()) || dry.iter().any(|s| !s.is_finite()) {
        return Err(
            "Independent pitch check audio buffers must contain only finite samples".into(),
        );
    }
    let hop_s = 0.010;
    let total_dur = reference.len() as f64 / f64::from(rate);
    let lo_s = start_s.max(0.0);
    let hi_s = end_s.min(total_dur);
    let total_frames = ((hi_s - lo_s) / hop_s).round() as usize;
    if total_frames == 0 {
        return Err("Empty evaluation window".into());
    }
    let win = ((0.046 * f64::from(rate)).round() as usize).clamp(256, 4096);
    let nfft = (win * 4).next_power_of_two().max(4096);
    let window = dsp::hann(win);
    let win_sum: f64 = window.iter().sum();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(nfft);
    let mut buf = vec![Complex::new(0., 0.); nfft];
    let mut scratch = vec![Complex::new(0., 0.); fft.get_inplace_scratch_len()];

    let hop_samples = (hop_s * f64::from(rate)).round().max(1.) as usize;
    let ref_peak_rms = reference
        .chunks(hop_samples)
        .map(|w| (w.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / w.len() as f64).sqrt())
        .fold(0., f64::max);
    let dry_peak_rms = dry
        .chunks(hop_samples)
        .map(|w| (w.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / w.len() as f64).sqrt())
        .fold(0., f64::max);
    let ref_floor = (ref_peak_rms * 0.03).max(0.001);
    let dry_floor = (dry_peak_rms * 0.03).max(0.001);

    let mut both_resolved = 0usize;
    let mut agreed = 0usize;
    let mut octave_errors = 0usize;
    let mut disagreed_non_octave = 0usize;
    let mut unres_ref = 0usize;
    let mut unres_dry = 0usize;
    let mut unres_both = 0usize;
    let mut abs_cents = Vec::new();
    let mut env_ref = Vec::with_capacity(total_frames);
    let mut env_dry = Vec::with_capacity(total_frames);

    for k in 0..total_frames {
        let t = lo_s + (k as f64 + 0.5) * hop_s;
        let center = (t * f64::from(rate)).round() as usize;
        let half = hop_samples / 2;
        let a = center.saturating_sub(half);
        let b = (center + half).min(reference.len());
        let rms_slice = |sl: &[f32]| {
            if sl.is_empty() {
                0.0
            } else {
                (sl.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / sl.len() as f64).sqrt()
            }
        };
        env_ref.push(rms_slice(&reference[a..b]));
        env_dry.push(rms_slice(&dry[a..b]));

        let fr = independent_f0_frame(
            reference,
            rate,
            center,
            &window,
            win_sum,
            fft.as_ref(),
            &mut buf,
            &mut scratch,
            ref_floor,
        );
        let fd = independent_f0_frame(
            dry,
            rate,
            center,
            &window,
            win_sum,
            fft.as_ref(),
            &mut buf,
            &mut scratch,
            dry_floor,
        );
        match (fr, fd) {
            (Some(r), Some(d)) => {
                both_resolved += 1;
                let c = cents_diff(d, r).abs();
                abs_cents.push(c);
                if c <= 100.0 {
                    agreed += 1;
                } else if (c - 1200.0).abs() <= 150.0 || (c - 2400.0).abs() <= 150.0 {
                    octave_errors += 1;
                } else {
                    disagreed_non_octave += 1;
                }
            }
            (None, None) => unres_both += 1,
            (None, Some(_)) => unres_ref += 1,
            (Some(_), None) => unres_dry += 1,
        }
    }

    let envelope_correlation = if env_ref.len() > 1 {
        let ma = env_ref.iter().sum::<f64>() / env_ref.len() as f64;
        let mb = env_dry.iter().sum::<f64>() / env_dry.len() as f64;
        let sa = env_ref
            .iter()
            .map(|v| (v - ma).abs())
            .fold(0.0_f64, f64::max);
        let sb = env_dry
            .iter()
            .map(|v| (v - mb).abs())
            .fold(0.0_f64, f64::max);
        if sa > 1e-18 && sb > 1e-18 && sa.is_finite() && sb.is_finite() {
            let num: f64 = env_ref
                .iter()
                .zip(&env_dry)
                .map(|(a, b)| ((a - ma) / sa) * ((b - mb) / sb))
                .sum();
            let den = (env_ref
                .iter()
                .map(|v| ((v - ma) / sa).powi(2))
                .sum::<f64>()
                .sqrt())
                * (env_dry
                    .iter()
                    .map(|v| ((v - mb) / sb).powi(2))
                    .sum::<f64>()
                    .sqrt());
            if den.is_finite() && den > 1e-18 {
                let corr = (num / den).clamp(-1.0, 1.0);
                corr.is_finite().then_some(corr)
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    Ok(IndependentPitchReport {
        hop_s,
        start_s: lo_s,
        end_s: hi_s,
        total_frames,
        both_resolved_frames: both_resolved,
        agreed_within_100_cents: agreed,
        octave_errors,
        disagreed_non_octave,
        unresolved_frames: unres_ref + unres_dry + unres_both,
        unresolved_reference: unres_ref,
        unresolved_dry: unres_dry,
        unresolved_both: unres_both,
        median_abs_cents_when_resolved: (!abs_cents.is_empty()).then(|| dsp::median(&abs_cents)),
        envelope_correlation,
    })
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundaryPatch {
    pub start_s: f64,
    pub end_s: f64,
    pub approximate_hz: f64,
}

#[derive(Debug, Serialize)]
pub struct BoundaryEvidence {
    pub time_s: f64,
    pub from_hz: f64,
    pub to_hz: f64,
    pub before_audio_hz: Option<f64>,
    pub after_audio_hz: Option<f64>,
}

pub fn local_peaks(
    source: &[f32],
    rate: u32,
    time: f64,
    half_seconds: f64,
) -> Result<Vec<(f64, f64)>> {
    if !valid_rate(rate)
        || !time.is_finite()
        || time < 0.
        || !half_seconds.is_finite()
        || half_seconds <= 0.
    {
        return Err("Invalid boundary time or sample rate".into());
    }
    let center = (time * rate as f64).round_ties_even() as usize;
    let half = (half_seconds * rate as f64).round_ties_even() as usize;
    if half == 0
        || center < half
        || center
            .checked_add(half)
            .is_none_or(|end| end > source.len())
    {
        return Err("Insufficient source context for boundary evidence".into());
    }
    let slice = &source[center - half..center + half];
    if slice.iter().any(|v| !v.is_finite()) {
        return Err("Source context contains non-finite samples".into());
    }
    let x: Vec<_> = slice.iter().map(|v| *v as f64).collect();
    let nfft = x.len().next_power_of_two().clamp(16384, 65536);
    let spec = crate::dsp::spectrum(&x, &crate::dsp::hann(x.len()), nfft);
    let mut peaks: Vec<_> = crate::dsp::peaks(&spec)
        .into_iter()
        .map(|k| (k as f64 * rate as f64 / nfft as f64, spec[k]))
        .filter(|(hz, _)| *hz > 175. && *hz < 5500.)
        .collect();
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
    Ok(peaks)
}

pub fn contour(source: &[f32], rate: u32, time: f64) -> Option<f64> {
    let peaks = local_peaks(source, rate, time, 0.02).ok()?;
    let (mut best, mut selected) = (0., None);
    for &(hz, _) in peaks.iter().take(10) {
        for divisor in 1..6 {
            let f = hz / divisor as f64;
            if !(180. ..1200.).contains(&f) {
                continue;
            }
            let score = peaks
                .iter()
                .take(12)
                .map(|&(p, a)| {
                    let h = (p / f).round();
                    if (1. ..=12.).contains(&h) && (p - h * f).abs() < 10_f64.max(p * 0.012) {
                        a * a
                    } else {
                        0.
                    }
                })
                .sum::<f64>()
                / (1. + 0.014 * (divisor - 1) as f64);
            if score > best {
                best = score;
                selected = Some(f);
            }
        }
    }
    selected
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn independent_pitch_check_agrees_on_harmonic_tone() {
        let rate = 48_000_u32;
        let sig: Vec<f32> = (0..rate as usize)
            .map(|i| {
                let t = i as f64 / rate as f64;
                (0.25 * (TAU * 220.0 * t).sin() + 0.12 * (TAU * 440.0 * t).sin()) as f32
            })
            .collect();
        let rep = independent_pitch_check(&sig, &sig, rate, 0.1, 0.8).unwrap();
        assert!(rep.both_resolved_frames > 10);
        assert_eq!(rep.agreed_within_100_cents, rep.both_resolved_frames);
    }

    #[test]
    fn interp_handles_empty_negative_and_non_finite_positions() {
        assert_eq!(interp(&[], 0.5), 0.0);
        assert_eq!(interp(&[42.0], 0.5), 42.0);
        assert_eq!(interp(&[10.0, 20.0], -5.0), 10.0);
        assert_eq!(interp(&[10.0, 20.0], f64::NAN), 10.0);
        assert_eq!(interp(&[10.0, 20.0], f64::NEG_INFINITY), 10.0);
        assert_eq!(interp(&[10.0, 20.0], f64::INFINITY), 20.0);
        assert!((interp(&[10.0, 20.0], 0.25) - 12.5).abs() < 1e-12);
    }

    #[test]
    fn adversarial_pitch_audit_guards_nan_inf_in_cents_median_interp_and_smooth() {
        // C6: cents_diff with NaN or Inf/Inf must return +Inf, never NaN
        assert_eq!(cents_diff(f64::NAN, 440.0), f64::INFINITY);
        assert_eq!(cents_diff(440.0, f64::NAN), f64::INFINITY);
        assert_eq!(cents_diff(f64::INFINITY, f64::INFINITY), f64::INFINITY);

        // C7: smooth on slice containing NaN must not smear NaN into neighbors
        let sm = smooth(&[1.0, f64::NAN, 2.0, 3.0]);
        assert!(sm.iter().all(|v| v.is_finite()));
        assert!(smooth(&[]).is_empty());

        // C8: median_of_slice with NaN or [-Inf, +Inf] must stay finite
        assert!(median_of_slice(&[100.0, f64::NAN]).is_finite());
        assert!(median_of_slice(&[f64::NEG_INFINITY, f64::INFINITY]).is_finite());

        // C9: local_floor_at_scratch ignores +Inf / NaN bins
        let mut scratch = Vec::new();
        let spec = vec![f64::INFINITY; 64];
        let fl = local_floor_at_scratch(&spec, 20, 60, 2, &mut scratch);
        assert!(fl.is_finite() && fl > 0.0);

        // C10: interp with [Inf, Inf] must not return Inf - Inf = NaN
        assert!(interp(&[f64::INFINITY, f64::INFINITY], 0.5).is_finite());

        // Stage 4 overflow guards on extreme finite magnitudes and 384 kHz local_peaks
        assert!(cents_diff(1.0e300, 1.0e-300).is_finite());
        assert!(median_of_slice(&[f64::MAX, f64::MAX]).is_finite());
        assert!(interp(&[f64::MAX, -f64::MAX], 0.5).is_finite());
        let rate_384k = 384_000_u32;
        let sig_384k: Vec<f32> = (0..40_000)
            .map(|i| (0.25 * (TAU * 440.0 * i as f64 / f64::from(rate_384k)).sin()) as f32)
            .collect();
        let peaks = local_peaks(&sig_384k, rate_384k, 0.05, 0.025).unwrap();
        assert!(!peaks.is_empty());
        assert!((peaks[0].0 - 440.0).abs() < 25.0);
    }
}
