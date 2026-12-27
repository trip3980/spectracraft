// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Experimental source-free measured harmonic profile & dynamic reconstruction engine (Phase 2 / Rev 22).
//!
//! Architectural invariants:
//! - Strictly opt-in and separate from Rev 19 production defaults (`lib.rs` / `reperform.rs`)
//!   and user-editable `reperform::Shape::mode_weights`.
//! - Source-free: discards raw PCM, complex source phase, and residual waveforms; retains only
//!   bounded harmonic magnitudes, continuous pitch/energy trajectories, interior decay slopes,
//!   excitation regime classification, 4-band aperiodic energy weights, and deterministic seed.
//! - Zero Python runtime dependencies; uses `rustfft` for O(N log N) inter-harmonic PSD estimation.
//! - Exact Parseval-calibrated 4-band 1-pole noise shaping guarantees unit-variance stochastic
//!   texture across any supported sample rate without hardcoded empirical band multipliers.

use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Initial experimental harmonic count matching `build_source_note_modes` (`1..=19`)
/// so the effect of measured weighting is isolated from increasing harmonic count.
pub const MEASURED_HARMONIC_COUNT: usize = 19;

/// Default deterministic PRNG seed matching the Revision 21 Python prototype.
pub const DEFAULT_TEXTURE_SEED: u64 = 0x5350_4543_5452_4132;

/// 4-band aperiodicity split frequencies aligned with `crate::voice_model` (`[1, 3, 6] kHz`).
pub const APERIODICITY_SPLIT_HZ: [f64; 3] = [1000.0, 3000.0, 6000.0];

/// Default noise-fraction suppression threshold (~`-48 dB`) preventing numerical leakage
/// on pure harmonic tones from synthesizing artificial hiss.
pub const NOISE_FLOOR_THRESHOLD: f64 = 0.004;

/// Per-harmonic measurement derived strictly from a single-note analysis window.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HarmonicMeasurement {
    /// Integer harmonic number (`1..=19`).
    pub harmonic: usize,
    /// Relative normalized magnitude (`0.0..=1.0`, normalized to L2 energy of measured partials).
    pub relative_amplitude: f64,
    /// Estimated exponential amplitude decay rate in `1/s` (bounded to `[0.0, 24.0]`).
    pub decay_per_s: f64,
    /// Local peak-to-interharmonic-noise prominence in dB (`>= 0.0`).
    pub prominence_db: f64,
    /// Confidence score in `[0.0, 1.0]` combining SNR, Nyquist margin, window resolution,
    /// neighbor-harmonic separation, and polyphonic overlap penalty.
    pub confidence: f64,
}

/// Source-free per-note harmonic identity profile suitable for experimental `A0` rendering.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeasuredHarmonicProfile {
    pub schema_version: u32,
    pub sample_rate: u32,
    pub median_f0_hz: f64,
    pub analysis_window_samples: usize,
    pub overlap_penalty_applied: bool,
    pub harmonic_to_noise_db: f64,
    pub attack_10_90_ms: f64,
    /// Measured harmonic entries (`1..=19`).
    pub harmonics: Vec<HarmonicMeasurement>,
}

/// Configuration for confidence-weighted blending between measured harmonics and static fallbacks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlendConfig {
    /// Minimum per-harmonic confidence required before deviating from the static template.
    pub min_confidence: f64,
    /// Maximum allowed blend weight (`0.0` = pure static baseline, `1.0` = full measured).
    pub max_blend: f64,
    /// Clamp factor preventing extreme single-partial spikes relative to static fallback energy.
    pub max_gain_ratio: f64,
    /// Optional flag indicating whether measured decay slopes should also blend.
    pub blend_decay: bool,
}

impl Default for BlendConfig {
    fn default() -> Self {
        Self {
            min_confidence: 0.35,
            max_blend: 1.0,
            max_gain_ratio: 6.0,
            blend_decay: true,
        }
    }
}

/// Physical excitation regime estimated strictly from interior RMS energy trajectory
/// (never from hardcoded instrument names).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExcitationRegime {
    ContinuouslyExcited,
    FreeDecay,
    Unknown,
}

/// Opt-in configuration for dynamic harmonic analysis (independent of Rev 19 defaults).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DynamicAnalysisConfig {
    pub hop_s: f64,
    pub max_harmonics: usize,
    pub inharmonicity_b: f64,
    pub seed: u64,
    /// Adapt Blackman-Harris window length safely for short notes and very low registers.
    pub adaptive_window: bool,
    /// Follow wide pitch slides continuously by seeding local autocorrelation from the
    /// previous high-confidence frame (still bounded away from octave jumps).
    pub follow_pitch: bool,
    /// Estimate 4-band stochastic aperiodicity from inter-harmonic median PSD.
    pub estimate_texture: bool,
    /// Maximum target analysis periods (`12.0` matches Rev 21 Blackman-Harris geometry).
    pub target_periods: f64,
    /// Number of aperiodicity noise-shaping bands (`4` = Rev 22 1-pole default; `12` or `16` = opt-in ERB/log FFT shaper).
    pub noise_bands: usize,
    /// Jointly estimate stiff-string inharmonicity `B >= 0` from peak-SNR interior frames (opt-in).
    pub auto_inharmonicity: bool,
    /// Taper inter-harmonic noise estimation smoothly on very quiet decay tails (`local_rms < 0.03 * peak_rms`).
    pub gate_quiet_noise: bool,
}

impl Default for DynamicAnalysisConfig {
    fn default() -> Self {
        Self {
            hop_s: 0.010,
            max_harmonics: MEASURED_HARMONIC_COUNT,
            inharmonicity_b: 0.0,
            seed: DEFAULT_TEXTURE_SEED,
            adaptive_window: false,
            follow_pitch: false,
            estimate_texture: true,
            target_periods: 12.0,
            noise_bands: 4,
            auto_inharmonicity: false,
            gate_quiet_noise: false,
        }
    }
}

/// Source-free per-frame dynamic harmonic representation separating:
/// - continuous pitch `f0_hz`
/// - global performance energy `rms`
/// - L2-normalized harmonic distribution `rel_harmonics` (`||h||_2 == 1`)
/// - 4-band harmonic-vs-aperiodic weights `ap_weights_4` (aligned with `voice_model.rs`)
/// - optional fine ERB/log-band aperiodic weights `ap_weights_fine` (Rev 23 opt-in)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DynamicHarmonicFrame {
    pub t_s: f64,
    pub f0_hz: f64,
    pub rms: f64,
    pub confidence: f64,
    pub rel_harmonics: Vec<f64>,
    pub noise_ratio: f64,
    pub ap_weights_4: [f64; 4],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ap_weights_fine: Option<Vec<f64>>,
}

/// Compact source-free dynamic trajectory across one musical event (zero PCM, phase, or residual).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DynamicHarmonicProfile {
    pub schema_version: u32,
    pub source_free: bool,
    pub sample_rate: u32,
    pub start_s: f64,
    pub end_s: f64,
    pub hop_s: f64,
    pub max_harmonics: usize,
    pub analysis_window_samples: usize,
    pub window_periods_used: f64,
    pub inharmonicity_b: f64,
    pub seed: u64,
    pub excitation_regime: ExcitationRegime,
    pub interior_drop_db: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ap_band_edges_hz: Option<Vec<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_inharmonicity_estimated: Option<bool>,
    pub frames: Vec<DynamicHarmonicFrame>,
}

/// Multi-event source-free autonomous performance bundle (blind mode output).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DynamicPerformanceBundle {
    pub schema_version: u32,
    pub source_free: bool,
    pub sample_rate: u32,
    pub total_samples: usize,
    pub discovery_mode: String,
    pub events: Vec<DynamicHarmonicProfile>,
}

/// Deterministic splitmix64 PRNG returning uniform sample in `[-1.0, +1.0]`.
#[inline]
fn splitmix64_next(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 11) as f64) * (1.0 / ((1_u64 << 53) as f64)) * 2.0 - 1.0
}

#[inline]
fn ap_band_index(hz: f64) -> usize {
    if hz < APERIODICITY_SPLIT_HZ[0] {
        0
    } else if hz < APERIODICITY_SPLIT_HZ[1] {
        1
    } else if hz < APERIODICITY_SPLIT_HZ[2] {
        2
    } else {
        3
    }
}

fn hann_window(n: usize) -> Vec<f64> {
    if n <= 1 {
        return vec![1.0; n];
    }
    let denom = (n - 1) as f64;
    (0..n)
        .map(|i| 0.5 * (1.0 - (TAU * i as f64 / denom).cos()))
        .collect()
}

/// 4-term Minimum Blackman-Harris window (`-92 dB` sidelobes) for leakage-free
/// inter-harmonic noise estimation and harmonic projection.
fn blackman_harris_window(n: usize) -> Vec<f64> {
    if n <= 1 {
        return vec![1.0; n];
    }
    let denom = (n - 1) as f64;
    let (a0, a1, a2, a3) = (0.35875, 0.48829, 0.14128, 0.01168);
    (0..n)
        .map(|i| {
            let x = TAU * i as f64 / denom;
            a0 - a1 * x.cos() + a2 * (2.0 * x).cos() - a3 * (3.0 * x).cos()
        })
        .collect()
}

/// Measure windowed DFT magnitude (phase discarded) at exact frequency `freq_hz`.
fn windowed_tone_magnitude(
    samples: &[f32],
    window: &[f64],
    win_sum: f64,
    rate: f64,
    freq_hz: f64,
) -> f64 {
    if samples.is_empty()
        || window.is_empty()
        || win_sum <= 1.0e-12
        || freq_hz <= 0.0
        || freq_hz >= rate * 0.49
    {
        return 0.0;
    }
    let step = TAU * freq_hz / rate;
    let (s_step, c_step) = step.sin_cos();
    let mut cos_a = 1.0_f64;
    let mut sin_a = 0.0_f64;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for (&s, &w) in samples.iter().zip(window.iter()) {
        let weighted = f64::from(s) * w;
        re += weighted * cos_a;
        im -= weighted * sin_a;
        // Stable recurrence avoids trig per sample/partial while preserving precision over <= 8192 samples.
        let next_cos = cos_a * c_step - sin_a * s_step;
        let next_sin = sin_a * c_step + cos_a * s_step;
        cos_a = next_cos;
        sin_a = next_sin;
    }
    (2.0 / win_sum) * re.hypot(im)
}

/// Narrow normalized autocorrelation pitch estimator with parabolic lag refinement.
fn estimate_f0_autocorr(frame: &[f32], rate: f64, f0_hint: f64) -> (f64, f64) {
    let lo_f = (f0_hint * 0.85).max(35.0);
    let hi_f = (f0_hint * 1.15).min(rate * 0.25);
    let tau_min = (rate / hi_f).floor().max(4.0) as usize;
    let tau_max = ((rate / lo_f).ceil() as usize).min(frame.len() / 2);
    if tau_max <= tau_min + 2 || frame.len() <= tau_max + 16 {
        return (0.0, 0.0);
    }
    let w = frame.len() - tau_max;
    let e0: f64 = frame[..w]
        .iter()
        .map(|&v| {
            let x = f64::from(v);
            x * x
        })
        .sum();
    if e0 < 1.0e-10 {
        return (0.0, 0.0);
    }

    let mut rs = Vec::with_capacity(tau_max - tau_min + 1);
    let mut best_r = -1.0_f64;
    let mut best_idx = 0_usize;
    for tau in tau_min..=tau_max {
        let mut cross = 0.0_f64;
        let mut et = 0.0_f64;
        for j in 0..w {
            let a = f64::from(frame[j]);
            let b = f64::from(frame[j + tau]);
            cross += a * b;
            et += b * b;
        }
        let den = (e0 * et).sqrt();
        let r = if den > 1.0e-18 { cross / den } else { 0.0 };
        if r > best_r {
            best_r = r;
            best_idx = rs.len();
        }
        rs.push(r);
    }

    let best_tau = tau_min + best_idx;
    let tau_ref = if best_idx > 0 && best_idx + 1 < rs.len() {
        let y0 = rs[best_idx - 1];
        let y1 = rs[best_idx];
        let y2 = rs[best_idx + 1];
        let denom = y0 - 2.0 * y1 + y2;
        let shift = if denom.abs() > 1.0e-12 {
            (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        best_tau as f64 + shift
    } else {
        best_tau as f64
    };
    (rate / tau_ref, best_r.clamp(0.0, 1.0))
}

/// Estimate 10%-to-90% RMS attack rise time in milliseconds on a single-note slice.
fn estimate_attack_10_90_ms(slice: &[f32], rate: u32) -> f64 {
    let hop = ((0.005 * f64::from(rate)).round() as usize).max(16);
    if slice.len() < hop * 2 {
        return 0.0;
    }
    let mut env = Vec::new();
    let mut p = 0_usize;
    while p + hop <= slice.len() {
        let sum_sq: f64 = slice[p..p + hop]
            .iter()
            .map(|&v| {
                let x = f64::from(v);
                x * x
            })
            .sum();
        env.push((sum_sq / hop as f64).sqrt());
        p += hop;
    }
    let peak = env.iter().copied().fold(0.0_f64, f64::max);
    if peak <= 1.0e-7 {
        return 0.0;
    }
    let lo = 0.10 * peak;
    let hi = 0.90 * peak;
    let i_lo = env.iter().position(|&v| v >= lo);
    let i_hi = i_lo.and_then(|start| {
        env[start..]
            .iter()
            .position(|&v| v >= hi)
            .map(|d| start + d)
    });
    match (i_lo, i_hi) {
        (Some(a), Some(b)) => (b.saturating_sub(a) * hop) as f64 * 1000.0 / f64::from(rate),
        _ => 0.0,
    }
}

/// Extract a source-free [`MeasuredHarmonicProfile`] from one isolated note span.
///
/// Uses clean interior decay bounds (`[start + 0.08, end - 0.08]` when note length permits)
/// so release ramps never contaminate exponential partial decay measurements.
pub fn measure_note_harmonics(
    input: &[f32],
    rate: u32,
    start_s: f64,
    end_s: f64,
    median_f0_hz: f64,
    overlapping_note_present: bool,
) -> Option<MeasuredHarmonicProfile> {
    if rate == 0
        || input.is_empty()
        || !median_f0_hz.is_finite()
        || median_f0_hz < 20.0
        || !start_s.is_finite()
        || !end_s.is_finite()
        || end_s <= start_s
    {
        return None;
    }
    let fs = f64::from(rate);
    let i_start = (start_s.max(0.0) * fs).round() as usize;
    let i_end = ((end_s.max(0.0) * fs).round() as usize).min(input.len());
    if i_end <= i_start + 64 {
        return None;
    }
    let note_slice = &input[i_start..i_end];
    if note_slice.iter().any(|v| !v.is_finite()) {
        return None;
    }

    // Interior slice excludes attack and release ramps when duration supports it.
    let margin = if end_s - start_s >= 0.28 {
        (0.08 * fs).round() as usize
    } else {
        (0.02 * fs).round() as usize
    };
    let interior = if note_slice.len() > margin * 2 + 128 {
        &note_slice[margin..note_slice.len() - margin]
    } else {
        note_slice
    };

    let min_win = ((6.0 * fs / median_f0_hz).ceil() as usize).clamp(512, 8192);
    let win_len = interior.len().min(min_win).max(256.min(interior.len()));
    let window = hann_window(win_len);
    let win_sum: f64 = window.iter().sum();

    let early_slice = &interior[..win_len];
    let can_measure_decay = interior.len() >= win_len * 2;
    let late_offset = interior.len().saturating_sub(win_len);
    let late_slice = &interior[late_offset..late_offset + win_len];
    let dt_decay_s = if can_measure_decay && late_offset > 0 {
        late_offset as f64 / fs
    } else {
        0.0
    };

    let nyquist_margin = fs * 0.46;
    let mut raw_mags = [0.0_f64; MEASURED_HARMONIC_COUNT];
    let mut raw_noise = [0.0_f64; MEASURED_HARMONIC_COUNT];
    let mut raw_decays = [0.0_f64; MEASURED_HARMONIC_COUNT];

    let mut tonal_pow = 0.0_f64;
    let mut noise_pow = 0.0_f64;
    let overlap_factor = if overlapping_note_present { 0.45 } else { 1.0 };

    let hann_half_bw_hz = 2.0 * fs / win_len as f64;
    let resolution_ok = median_f0_hz > hann_half_bw_hz * 1.15;

    for idx in 0..MEASURED_HARMONIC_COUNT {
        let k = idx + 1;
        let f_k = k as f64 * median_f0_hz;
        if f_k >= nyquist_margin {
            continue;
        }
        let mag = windowed_tone_magnitude(early_slice, &window, win_sum, fs, f_k);
        let n_hi =
            windowed_tone_magnitude(early_slice, &window, win_sum, fs, f_k + 0.5 * median_f0_hz);
        let n_lo = if k > 1 {
            windowed_tone_magnitude(early_slice, &window, win_sum, fs, f_k - 0.5 * median_f0_hz)
        } else {
            n_hi
        };
        let local_floor = 0.5 * (n_hi + n_lo);
        raw_mags[idx] = mag;
        raw_noise[idx] = local_floor;
        tonal_pow += mag * mag;
        noise_pow += local_floor * local_floor;

        if can_measure_decay && dt_decay_s >= 0.05 && mag > 1.0e-5 {
            let late_mag = windowed_tone_magnitude(late_slice, &window, win_sum, fs, f_k);
            if late_mag > 1.0e-6 {
                raw_decays[idx] = (-(late_mag / mag).ln() / dt_decay_s).clamp(0.0, 24.0);
            }
        }
    }

    let l2 = tonal_pow.sqrt();
    if l2 <= 1.0e-8 || !l2.is_finite() {
        return None;
    }

    let hnr_db = if noise_pow > 1.0e-18 {
        (10.0 * (tonal_pow / noise_pow).log10()).clamp(-20.0, 80.0)
    } else {
        80.0
    };

    let mut harmonics = Vec::with_capacity(MEASURED_HARMONIC_COUNT);
    for idx in 0..MEASURED_HARMONIC_COUNT {
        let k = idx + 1;
        let f_k = k as f64 * median_f0_hz;
        let rel = raw_mags[idx] / l2;
        if f_k >= nyquist_margin {
            harmonics.push(HarmonicMeasurement {
                harmonic: k,
                relative_amplitude: 0.0,
                decay_per_s: 0.0,
                prominence_db: 0.0,
                confidence: 0.0,
            });
            continue;
        }
        let prom_db = if raw_noise[idx] > 1.0e-9 {
            (20.0 * (raw_mags[idx].max(1.0e-12) / raw_noise[idx]).log10()).max(0.0)
        } else if raw_mags[idx] > 1.0e-6 {
            40.0
        } else {
            0.0
        };
        let snr_conf = ((prom_db - 3.0) / 18.0).clamp(0.0, 1.0);
        let energy_conf = ((rel - 0.005) / 0.08).clamp(0.0, 1.0);
        let nyquist_conf = ((nyquist_margin - f_k) / (0.08 * fs)).clamp(0.0, 1.0);
        let res_conf = if resolution_ok { 1.0 } else { 0.45 };
        let conf = (snr_conf.max(energy_conf * 0.6) * nyquist_conf * res_conf * overlap_factor)
            .clamp(0.0, 1.0);

        harmonics.push(HarmonicMeasurement {
            harmonic: k,
            relative_amplitude: rel,
            decay_per_s: raw_decays[idx],
            prominence_db: prom_db,
            confidence: conf,
        });
    }

    Some(MeasuredHarmonicProfile {
        schema_version: 1,
        sample_rate: rate,
        median_f0_hz,
        analysis_window_samples: win_len,
        overlap_penalty_applied: overlapping_note_present,
        harmonic_to_noise_db: hnr_db,
        attack_10_90_ms: estimate_attack_10_90_ms(note_slice, rate),
        harmonics,
    })
}

impl MeasuredHarmonicProfile {
    /// Validate that the profile contains only finite, bounded, source-free scalars.
    pub fn validate(&self) -> std::result::Result<(), String> {
        if self.schema_version != 1 {
            return Err(format!(
                "Unsupported MeasuredHarmonicProfile version {}",
                self.schema_version
            ));
        }
        if self.harmonics.len() != MEASURED_HARMONIC_COUNT {
            return Err(format!(
                "Expected {} harmonics, got {}",
                MEASURED_HARMONIC_COUNT,
                self.harmonics.len()
            ));
        }
        if !self.median_f0_hz.is_finite() || self.median_f0_hz <= 0.0 {
            return Err("Invalid median_f0_hz".into());
        }
        for (i, h) in self.harmonics.iter().enumerate() {
            if h.harmonic != i + 1 {
                return Err(format!("Harmonic index mismatch at {i}: {}", h.harmonic));
            }
            if !h.relative_amplitude.is_finite()
                || !(0.0..=1.001).contains(&h.relative_amplitude)
                || !h.decay_per_s.is_finite()
                || !(0.0..=24.0).contains(&h.decay_per_s)
                || !h.confidence.is_finite()
                || !(0.0..=1.0).contains(&h.confidence)
            {
                return Err(format!(
                    "Non-finite or out-of-range harmonic entry {}",
                    h.harmonic
                ));
            }
        }
        Ok(())
    }

    /// Confidence-weighted blend against existing `build_source_note_modes` `(h, w, d)` tuples.
    pub fn blend_with_fallback_modes(
        &self,
        fallback_modes: &[(f64, f64, f64)],
        cfg: BlendConfig,
    ) -> Vec<(f64, f64, f64)> {
        if !cfg.min_confidence.is_finite()
            || !cfg.max_blend.is_finite()
            || !cfg.max_gain_ratio.is_finite()
            || cfg.max_gain_ratio <= 0.0
        {
            return fallback_modes.to_vec();
        }
        let min_confidence = cfg.min_confidence.clamp(0.0, 1.0);
        let max_blend = cfg.max_blend.clamp(0.0, 1.0);
        let max_gain_ratio = cfg.max_gain_ratio;
        let fb_l2 = fallback_modes
            .iter()
            .map(|&(_, w, _)| w * w)
            .sum::<f64>()
            .sqrt()
            .max(1.0e-9);
        fallback_modes
            .iter()
            .enumerate()
            .map(|(i, &(h, w_fb, d_fb))| {
                let Some(m) = self.harmonics.get(i) else {
                    return (h, w_fb, d_fb);
                };
                if !m.confidence.is_finite()
                    || !m.relative_amplitude.is_finite()
                    || m.confidence < min_confidence
                    || max_blend <= 0.0
                {
                    return (h, w_fb, d_fb);
                }
                let alpha = (m.confidence * max_blend).clamp(0.0, 1.0);
                let target_mag = (m.relative_amplitude * fb_l2)
                    .min(w_fb.abs().max(fb_l2 * 0.05) * max_gain_ratio);
                let sign = if w_fb < 0.0 { -1.0 } else { 1.0 };
                let blended_w = (1.0 - alpha) * w_fb + alpha * (sign * target_mag);
                let blended_d =
                    if cfg.blend_decay && m.decay_per_s.is_finite() && m.decay_per_s > 0.0 {
                        (1.0 - alpha) * d_fb + alpha * m.decay_per_s
                    } else {
                        d_fb
                    };
                (h, blended_w, blended_d)
            })
            .collect()
    }
}

/// Select an analysis window length suitable for the note duration, register, and mode.
///
/// - When `adaptive_window` is `false`, matches Revision 21 exactly: `ceil(12 * fs / f0)` clamped `[512, 4096]`.
/// - When `adaptive_window` is `true`, expands up to `8192` for bass registers (`< 110 Hz`) when note length permits,
///   and shrinks safely down to `>= 6` periods (`>= 256` samples) for very short staccato notes so rapid articulation
///   is never smeared across silence or neighboring events.
pub fn select_analysis_window(
    rate: u32,
    f0_hint_hz: f64,
    span_samples: usize,
    cfg: &DynamicAnalysisConfig,
) -> (usize, f64) {
    let fs = f64::from(rate.max(8_000));
    let safe_f0 = if f0_hint_hz.is_finite() {
        f0_hint_hz.clamp(35.0, fs * 0.45)
    } else {
        110.0
    };
    let safe_target_periods = if cfg.target_periods.is_finite() {
        cfg.target_periods.clamp(2.0, 64.0)
    } else {
        12.0
    };
    let raw_target = (safe_target_periods * fs / safe_f0).ceil() as usize;
    let win_len = if cfg.adaptive_window {
        let max_cap = if safe_f0 < 110.0 { 8192 } else { 4096 };
        let desired = raw_target.clamp(512, max_cap);
        if span_samples > 0 && span_samples < desired {
            let min_short = ((6.0 * fs / safe_f0).ceil() as usize).clamp(256, max_cap);
            span_samples
                .min(desired)
                .max(min_short.min(span_samples.max(64)))
        } else {
            desired
        }
    } else {
        raw_target.clamp(512, 4096)
    };
    let periods_used = win_len as f64 * safe_f0 / fs;
    (win_len, periods_used)
}

/// Exact discrete-time 4-band 1-pole filter bank with Parseval-calibrated covariance normalization.
///
/// Splits unit-variance white noise into `[<1 kHz, 1–3 kHz, 3–6 kHz, >6 kHz]` matching
/// `APERIODICITY_SPLIT_HZ` and computes exact 4x4 cross-covariance over the Nyquist band so
/// synthesized noise RMS matches `noise_frac * target_rms` at ANY sample rate without magic gains.
struct Calibrated4BandShaper {
    a: [f64; 3],
    prev_lp: [f64; 3],
    cov: [[f64; 4]; 4],
}

impl Calibrated4BandShaper {
    fn new(rate: u32) -> Self {
        let fs = f64::from(rate.max(1));
        let a = [
            1.0 - (-TAU * APERIODICITY_SPLIT_HZ[0] / fs).exp(),
            1.0 - (-TAU * APERIODICITY_SPLIT_HZ[1] / fs).exp(),
            1.0 - (-TAU * APERIODICITY_SPLIT_HZ[2] / fs).exp(),
        ];
        // Compute exact discrete-time 4x4 band cross-covariance by integrating H_i(w) * conj(H_j(w))
        let k_bins = 512_usize;
        let mut cov = [[0.0_f64; 4]; 4];
        for m in 0..k_bins {
            let w = std::f64::consts::PI * (m as f64 + 0.5) / k_bins as f64;
            let (sw, cw) = w.sin_cos();
            let mut h_lp = [Complex::new(0.0_f64, 0.0_f64); 3];
            for (b, &ab) in a.iter().enumerate() {
                let p = 1.0 - ab;
                let den = Complex::new(1.0 - p * cw, p * sw);
                h_lp[b] = Complex::new(ab, 0.0) / den;
            }
            let h = [
                h_lp[0],
                h_lp[1] - h_lp[0],
                h_lp[2] - h_lp[1],
                Complex::new(1.0, 0.0) - h_lp[2],
            ];
            for i in 0..4 {
                for j in 0..4 {
                    cov[i][j] += (h[i] * h[j].conj()).re;
                }
            }
        }
        let inv = 1.0 / k_bins as f64;
        for row in &mut cov {
            for cell in row.iter_mut() {
                *cell *= inv;
            }
        }
        Self {
            a,
            prev_lp: [0.0; 3],
            cov,
        }
    }

    /// Generate one exact-RMS-normalized shaped noise sample matching target power weights `ap_w`.
    #[inline]
    fn next_sample(&mut self, rng_state: &mut u64, ap_w: &[f64; 4]) -> f64 {
        let w_unit = splitmix64_next(rng_state) * 3.0_f64.sqrt();
        for b in 0..3 {
            self.prev_lp[b] += self.a[b] * (w_unit - self.prev_lp[b]);
        }
        let bands = [
            self.prev_lp[0],
            self.prev_lp[1] - self.prev_lp[0],
            self.prev_lp[2] - self.prev_lp[1],
            w_unit - self.prev_lp[2],
        ];
        // Scale each band to unit variance before weighting by sqrt(target_power_share)
        let mut g = [0.0_f64; 4];
        for b in 0..4 {
            let vb = self.cov[b][b].max(1.0e-12);
            g[b] = ap_w[b].max(0.0).sqrt() / vb.sqrt();
        }
        let mut raw = 0.0_f64;
        let mut exact_var = 0.0_f64;
        for i in 0..4 {
            raw += g[i] * bands[i];
            for j in 0..4 {
                exact_var += g[i] * g[j] * self.cov[i][j];
            }
        }
        if exact_var > 1.0e-12 {
            raw / exact_var.sqrt()
        } else {
            0.0
        }
    }
}

/// Build `n_bands + 1` monotonically increasing ERB-spaced frequency edges covering `[120 Hz, fs * 0.46]`.
///
/// Using Glasberg & Moore ERB scale gives crisp narrowband selectivity around `500–4000 Hz`
/// (e.g., flute air-jet peaks near `2.2 kHz`) while keeping low/high variance controlled.
pub fn build_erb_band_edges(rate: u32, n_bands: usize) -> Vec<f64> {
    let fs = f64::from(rate.max(1));
    let f_lo = 120.0_f64.min(fs * 0.10);
    if n_bands == 0 {
        return vec![f_lo];
    }
    let f_hi = (fs * 0.46).max(f_lo + 100.0);
    let hz_to_erb = |f: f64| 21.4 * (0.00437 * f + 1.0).log10();
    let erb_to_hz = |e: f64| (10.0_f64.powf(e / 21.4) - 1.0) / 0.00437;
    let e0 = hz_to_erb(f_lo);
    let e1 = hz_to_erb(f_hi);
    (0..=n_bands)
        .map(|i| erb_to_hz(e0 + (e1 - e0) * (i as f64 / n_bands as f64)))
        .collect()
}

/// Map frequency `hz` to its ERB band index inside `edges` (`len == n_bands + 1`).
#[inline]
fn find_band_index(edges: &[f64], hz: f64) -> usize {
    let n_bands = edges.len().saturating_sub(1);
    if n_bands == 0 {
        return 0;
    }
    for b in 0..n_bands {
        if hz < edges[b + 1] {
            return b;
        }
    }
    n_bands - 1
}

/// Estimate stiff-string inharmonicity coefficient `B >= 0` directly from the peak-energy
/// interior window by maximizing coherent partial energy `sum_{k=2..=14} |X(k*f0*sqrt(1+B*k^2))|^2`
/// with a tiny parsimony preference for `B = 0.0` when tones are genuinely harmonic.
pub fn estimate_inharmonicity_b(
    samples: &[f32],
    rate: u32,
    f0_hint_hz: f64,
    t_start_s: f64,
    t_end_s: f64,
) -> f64 {
    if rate == 0 || !f0_hint_hz.is_finite() || !t_start_s.is_finite() || !t_end_s.is_finite() {
        return 0.0;
    }
    let fs = f64::from(rate);
    let i0 = (t_start_s.max(0.0) * fs).round() as usize;
    let i1 = ((t_end_s.max(0.0) * fs).round() as usize).min(samples.len());
    if i1 <= i0 + 1024 || f0_hint_hz < 25.0 || f0_hint_hz > fs * 0.15 {
        return 0.0;
    }
    // Use peak-RMS interior window so attack transients & silence tails do not bias B.
    let win_len = ((14.0 * fs / f0_hint_hz).ceil() as usize)
        .clamp(2048, 8192)
        .min(i1 - i0);
    let mut best_pos = i0;
    let mut best_e = -1.0_f64;
    let scan_step = (win_len / 4).max(256);
    let mut p = i0;
    while p + win_len <= i1 {
        let e: f64 = samples[p..p + win_len]
            .iter()
            .step_by(4)
            .map(|&v| f64::from(v) * f64::from(v))
            .sum();
        if e > best_e {
            best_e = e;
            best_pos = p;
        }
        p += scan_step;
    }
    let seg = &samples[best_pos..best_pos + win_len];
    let bh = blackman_harris_window(win_len);
    let bh_sum: f64 = bh.iter().sum::<f64>().max(1.0e-12);
    let nyq = fs * 0.45;
    let k_max = 14_usize;

    let score_fn = |f0_c: f64, b_c: f64| -> f64 {
        let mut pwr = 0.0_f64;
        for k in 2..=k_max {
            let kf = k as f64;
            let fk = kf * f0_c * (1.0 + b_c * kf * kf).sqrt();
            if fk >= nyq {
                break;
            }
            let m = windowed_tone_magnitude(seg, &bh, bh_sum, fs, fk);
            // Weight upper partials slightly higher so B-dependent stretching dominates SNR.
            pwr += (m * m) * (1.0 + 0.08 * kf);
        }
        pwr
    };

    // Refine f0_base to the actual k=1 fundamental DFT peak (autocorrelation on stiff strings
    // is pulled sharp toward stretched upper partials k=2..10, masking B=0 error).
    let (f0_ref, _) = estimate_f0_autocorr(seg, fs, f0_hint_hz);
    let f0_seed = if f0_ref >= f0_hint_hz * 0.90 && f0_ref <= f0_hint_hz * 1.10 {
        f0_ref
    } else {
        f0_hint_hz
    };
    let mut f0_base = f0_seed;
    let mut f1_best = windowed_tone_magnitude(seg, &bh, bh_sum, fs, f0_seed);
    // Search slightly below seed as well since stiff partials pull autocorr sharp.
    let f_lo = (f0_seed * 0.97).max(25.0);
    let f_hi = (f0_seed * 1.02).min(nyq);
    for step in 0..=24 {
        let fc = f_lo + (f_hi - f_lo) * (step as f64 / 24.0);
        let m = windowed_tone_magnitude(seg, &bh, bh_sum, fs, fc);
        if m > f1_best {
            f1_best = m;
            f0_base = fc;
        }
    }

    let s_zero = score_fn(f0_base, 0.0);
    if s_zero <= 1.0e-12 {
        return 0.0;
    }

    // Coarse grid covering guitar (~2e-5) through stiff bass/upright piano (~2.5e-3).
    let mut best_b = 0.0_f64;
    let mut best_s = s_zero;
    let grid: [f64; 18] = [
        0.0, 1.0e-5, 2.5e-5, 5.0e-5, 8.0e-5, 1.2e-4, 1.6e-4, 2.0e-4, 2.8e-4, 3.8e-4, 5.0e-4,
        6.5e-4, 8.5e-4, 1.1e-3, 1.4e-3, 1.75e-3, 2.1e-3, 2.5e-3,
    ];
    for &b in &grid {
        let s = score_fn(f0_base, b);
        if s > best_s {
            best_s = s;
            best_b = b;
        }
    }
    // Parsimony guard: require >= +2% coherent partial energy gain over B=0 to accept stiffness.
    if best_b == 0.0 || best_s < s_zero * 1.02 {
        return 0.0;
    }
    // Fine local search around winning coarse B.
    let span = (best_b * 0.45).max(1.5e-5);
    let lo = (best_b - span).max(0.0);
    let hi = (best_b + span).min(0.004);
    for step in 0..=12 {
        let b = lo + (hi - lo) * (step as f64 / 12.0);
        let s = score_fn(f0_base, b);
        if s > best_s {
            best_s = s;
            best_b = b;
        }
    }
    if best_s < s_zero * 1.02 {
        0.0
    } else {
        best_b
    }
}

/// Deterministic overlap-add FFT spectral noise shaper for crisp narrowband (`12–16` ERB)
/// stochastic texture synthesis with exact Parseval RMS calibration.
struct SpectralNoiseShaper {
    n_fft: usize,
    hop: usize,
    rate: f64,
    win: Vec<f64>,
    fft_fwd: std::sync::Arc<dyn rustfft::Fft<f64>>,
    fft_inv: std::sync::Arc<dyn rustfft::Fft<f64>>,
    buf: Vec<Complex<f64>>,
    scratch_fwd: Vec<Complex<f64>>,
    scratch_inv: Vec<Complex<f64>>,
    ola: Vec<f64>,
    out_queue: Vec<f64>,
    queue_pos: usize,
    band_edges: Vec<f64>,
    band_bw_fracs: Vec<f64>,
}

impl SpectralNoiseShaper {
    fn new(rate: u32, band_edges: Vec<f64>) -> Self {
        let n_fft = 1024_usize;
        let hop = n_fft / 2;
        let fs = f64::from(rate.max(1));
        let mut planner = FftPlanner::<f64>::new();
        let fft_fwd = planner.plan_fft_forward(n_fft);
        let fft_inv = planner.plan_fft_inverse(n_fft);
        let scratch_fwd = vec![Complex::new(0.0, 0.0); fft_fwd.get_inplace_scratch_len()];
        let scratch_inv = vec![Complex::new(0.0, 0.0); fft_inv.get_inplace_scratch_len()];
        // sqrt(Hann) gives exact constant overlap-add energy at 50% overlap.
        let win: Vec<f64> = (0..n_fft)
            .map(|i| (0.5 * (1.0 - (TAU * i as f64 / n_fft as f64).cos())).sqrt())
            .collect();
        let nyq = (fs * 0.5).max(1.0);
        let n_bands = band_edges.len().saturating_sub(1);
        let band_bw_fracs: Vec<f64> = (0..n_bands)
            .map(|b| ((band_edges[b + 1] - band_edges[b]).max(1.0)) / nyq)
            .collect();
        Self {
            n_fft,
            hop,
            rate: fs,
            win,
            fft_fwd,
            fft_inv,
            buf: vec![Complex::new(0.0, 0.0); n_fft],
            scratch_fwd,
            scratch_inv,
            ola: vec![0.0; n_fft],
            out_queue: vec![0.0; hop],
            queue_pos: hop,
            band_edges,
            band_bw_fracs,
        }
    }

    /// Generate one unit-variance-calibrated noise sample shaped to `ap_w` (power share per ERB band).
    fn next_sample(&mut self, rng_state: &mut u64, ap_w: &[f64]) -> f64 {
        if self.queue_pos >= self.hop {
            // Synthesize next deterministic white noise block
            let inv_n = 1.0 / self.n_fft as f64;
            let bin_hz = self.rate / self.n_fft as f64;
            let n_bands = self.band_bw_fracs.len().min(ap_w.len());
            // Target PSD density per band = share / band_width_fraction; linear-in-ERB amp shaping
            let mut band_amp = vec![0.0_f64; n_bands];
            for b in 0..n_bands {
                let density = ap_w[b].max(0.0) / self.band_bw_fracs[b].max(1.0e-6);
                band_amp[b] = density.sqrt();
            }
            for i in 0..self.n_fft {
                let w_unit = splitmix64_next(rng_state) * 3.0_f64.sqrt();
                self.buf[i] = Complex::new(w_unit * self.win[i], 0.0);
            }
            self.fft_fwd
                .process_with_scratch(&mut self.buf, &mut self.scratch_fwd);

            // Apply exact frequency-domain magnitude envelope matching target ERB power shares.
            let nyq_idx = self.n_fft / 2;
            self.buf[0] = Complex::new(0.0, 0.0);
            self.buf[nyq_idx] = Complex::new(0.0, 0.0);
            for k in 1..nyq_idx {
                let hz = k as f64 * bin_hz;
                let gain = if n_bands > 0 {
                    let b = find_band_index(&self.band_edges, hz).min(n_bands - 1);
                    band_amp[b]
                } else {
                    1.0
                };
                let c = self.buf[k] * gain;
                self.buf[k] = c;
                self.buf[self.n_fft - k] = c.conj();
            }
            self.fft_inv
                .process_with_scratch(&mut self.buf, &mut self.scratch_inv);
            // Exact time-domain energy normalization after sqrt(Hann) synthesis windowing:
            // each 50%-overlapped block contributes exactly `hop` units of variance so the
            // overlap-add sum has unit RMS (1.0) regardless of band width or sample rate.
            let mut block_e = 0.0_f64;
            for i in 0..self.n_fft {
                let wv = self.buf[i].re * inv_n * self.win[i];
                block_e += wv * wv;
            }
            let block_gain = if block_e > 1.0e-18 {
                (self.hop as f64 / block_e).sqrt()
            } else {
                0.0
            };
            for i in 0..self.n_fft {
                self.ola[i] += self.buf[i].re * inv_n * self.win[i] * block_gain;
            }
            self.out_queue.copy_from_slice(&self.ola[..self.hop]);
            self.ola.copy_within(self.hop.., 0);
            self.ola[self.hop..].fill(0.0);
            self.queue_pos = 0;
        }
        let v = self.out_queue[self.queue_pos];
        self.queue_pos += 1;
        v
    }
}

/// Blindly detect monophonic pitch-bearing events (start_s, end_s, median_f0_hz) from raw audio
/// using RMS onset/offset hysteresis and coarse autocorrelation (zero external metadata).
pub fn detect_autonomous_events(samples: &[f32], rate: u32) -> Vec<(f64, f64, f64)> {
    if rate == 0 || samples.len() < 1024 || samples.iter().any(|v| !v.is_finite()) {
        return Vec::new();
    }
    let fs = f64::from(rate);
    let hop = ((0.015 * fs).round() as usize).max(128);
    let n_frames = samples.len() / hop;
    if n_frames < 4 {
        return Vec::new();
    }
    let mut env = Vec::with_capacity(n_frames);
    for i in 0..n_frames {
        let s0 = i * hop;
        let sq: f64 = samples[s0..s0 + hop]
            .iter()
            .map(|&v| f64::from(v) * f64::from(v))
            .sum();
        env.push((sq / hop as f64).sqrt());
    }
    let peak = env.iter().copied().fold(0.0_f64, f64::max);
    if peak <= 1.0e-5 {
        return Vec::new();
    }
    let on_thr = peak * 0.04; // ~-28 dB onset gate
    let off_thr = peak * 0.012; // ~-38 dB sustain/tail gate

    let mut spans = Vec::new();
    let mut in_note = false;
    let mut start_i = 0_usize;
    let mut quiet_run = 0_usize;
    for (i, &e) in env.iter().enumerate() {
        if !in_note && e >= on_thr {
            in_note = true;
            start_i = i.saturating_sub(1);
            quiet_run = 0;
        } else if in_note {
            if e < off_thr {
                quiet_run += 1;
                if quiet_run >= 6 {
                    let end_i = (i + 1).saturating_sub(quiet_run - 1);
                    if end_i > start_i + 4 {
                        spans.push((start_i * hop, (end_i * hop).min(samples.len())));
                    }
                    in_note = false;
                    quiet_run = 0;
                }
            } else {
                quiet_run = 0;
            }
        }
    }
    if in_note {
        let end_i = n_frames;
        if end_i > start_i + 4 {
            spans.push((start_i * hop, (end_i * hop).min(samples.len())));
        }
    }

    let mut events = Vec::new();
    for (s0, s1) in spans {
        let f0 = estimate_wide_f0_autocorr(&samples[s0..s1], fs, 45.0, 1800.0);
        if let Some(hz) = f0 {
            let t0 = s0 as f64 / fs;
            let t1 = s1 as f64 / fs;
            if t1 - t0 >= 0.08 {
                events.push((t0, t1, hz));
            }
        }
    }
    events
}

/// Wide-range normalized autocorrelation F0 estimator with octave-error resistance (first strong peak >= 0.85 * global max).
fn estimate_wide_f0_autocorr(slice: &[f32], rate: f64, f_min: f64, f_max: f64) -> Option<f64> {
    let win_len = slice.len().min(8192);
    if win_len < 512 {
        return None;
    }
    // Choose the loudest interior window for highest SNR
    let mut best_p = 0_usize;
    let mut best_e = -1.0_f64;
    let step = (win_len / 2).max(256);
    let mut p = 0_usize;
    while p + win_len <= slice.len() {
        let e: f64 = slice[p..p + win_len]
            .iter()
            .step_by(4)
            .map(|&v| f64::from(v) * f64::from(v))
            .sum();
        if e > best_e {
            best_e = e;
            best_p = p;
        }
        p += step;
    }
    let frame = &slice[best_p..best_p + win_len];
    let tau_min = (rate / f_max.min(rate * 0.25)).floor().max(4.0) as usize;
    let tau_max = ((rate / f_min.max(25.0)).ceil() as usize).min(frame.len() / 2);
    if tau_max <= tau_min + 2 {
        return None;
    }
    let w = frame.len() - tau_max;
    let e0: f64 = frame[..w]
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum();
    if e0 < 1.0e-9 {
        return None;
    }
    let mut rs = Vec::with_capacity(tau_max - tau_min + 1);
    let mut max_r = -1.0_f64;
    for tau in tau_min..=tau_max {
        let mut cross = 0.0_f64;
        let mut et = 0.0_f64;
        for j in 0..w {
            let a = f64::from(frame[j]);
            let b = f64::from(frame[j + tau]);
            cross += a * b;
            et += b * b;
        }
        let den = (e0 * et).sqrt();
        let r = if den > 1.0e-18 { cross / den } else { 0.0 };
        if r > max_r {
            max_r = r;
        }
        rs.push(r);
    }
    if max_r < 0.35 {
        return None;
    }
    // Prefer the shortest lag (highest F0, avoiding sub-harmonic octave halving) that is a local peak >= 0.88 * max_r.
    let threshold = max_r * 0.88;
    let mut chosen = 0_usize;
    let mut found = false;
    for idx in 1..rs.len().saturating_sub(1) {
        if rs[idx] >= threshold && rs[idx] >= rs[idx - 1] && rs[idx] >= rs[idx + 1] {
            chosen = idx;
            found = true;
            break;
        }
    }
    if !found {
        chosen = rs
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, _)| i)
            .unwrap_or(0);
    }
    let tau = tau_min + chosen;
    let tau_ref = if chosen > 0 && chosen + 1 < rs.len() {
        let y0 = rs[chosen - 1];
        let y1 = rs[chosen];
        let y2 = rs[chosen + 1];
        let den = y0 - 2.0 * y1 + y2;
        let shift = if den.abs() > 1.0e-12 {
            (0.5 * (y0 - y2) / den).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        tau as f64 + shift
    } else {
        tau as f64
    };
    Some(rate / tau_ref)
}

impl DynamicPerformanceBundle {
    /// Validate bundle schema, source-free guarantee, allocation cap, and every event profile.
    pub fn validate(&self) -> std::result::Result<(), String> {
        if self.schema_version != 1 {
            return Err(format!(
                "Unsupported DynamicPerformanceBundle schema_version {}",
                self.schema_version
            ));
        }
        if !self.source_free {
            return Err("Bundle must remain source_free=true".into());
        }
        if self.sample_rate == 0 {
            return Err("Invalid bundle sample_rate".into());
        }
        if self.discovery_mode.trim().is_empty() {
            return Err("Bundle discovery_mode must not be empty".into());
        }
        let max_samples = (self.sample_rate as usize).saturating_mul(3600);
        if self.total_samples > max_samples {
            return Err(format!(
                "Bundle total_samples ({}) exceeds 1-hour cap ({max_samples})",
                self.total_samples
            ));
        }
        if self.events.len() > 4096 {
            return Err(format!(
                "Bundle events count ({}) exceeds limit (4096)",
                self.events.len()
            ));
        }
        for (idx, ev) in self.events.iter().enumerate() {
            if ev.sample_rate != self.sample_rate {
                return Err(format!(
                    "Bundle event {idx} sample_rate ({}) does not match bundle sample_rate ({})",
                    ev.sample_rate, self.sample_rate
                ));
            }
            ev.validate()
                .map_err(|e| format!("Bundle event {idx} invalid: {e}"))?;
        }
        Ok(())
    }
}

/// Render all events in a validated source-free [`DynamicPerformanceBundle`] into one mono buffer.
pub fn render_blind_bundle(
    bundle: &DynamicPerformanceBundle,
    enable_texture: bool,
) -> std::result::Result<Vec<f32>, String> {
    bundle.validate()?;
    let mut out = vec![0.0_f32; bundle.total_samples];
    for ev in &bundle.events {
        let ev_pcm =
            render_dynamic_performance(ev, bundle.total_samples, enable_texture, false, 1.0)?;
        for (dst, src) in out.iter_mut().zip(ev_pcm.iter()) {
            *dst += *src;
        }
    }
    Ok(out)
}

/// Extract a strictly source-free [`DynamicHarmonicProfile`] from one audio event span.
pub fn analyze_dynamic_performance_cues(
    samples: &[f32],
    rate: u32,
    f0_hint_hz: f64,
    t_start_s: f64,
    t_end_s: f64,
    cfg: &DynamicAnalysisConfig,
) -> std::result::Result<DynamicHarmonicProfile, String> {
    if rate == 0 || samples.is_empty() {
        return Err("Invalid sample rate or empty audio input".into());
    }
    if !f0_hint_hz.is_finite() || f0_hint_hz < 20.0 || f0_hint_hz >= f64::from(rate) * 0.45 {
        return Err(format!("Invalid f0_hint_hz: {f0_hint_hz}"));
    }
    if !cfg.hop_s.is_finite() || cfg.hop_s <= 0.0 {
        return Err("Invalid hop_s".into());
    }
    if cfg.max_harmonics == 0 || cfg.max_harmonics > 64 {
        return Err("max_harmonics must be in 1..=64".into());
    }
    if !cfg.inharmonicity_b.is_finite() || cfg.inharmonicity_b < 0.0 {
        return Err("Invalid inharmonicity_b".into());
    }

    if !t_start_s.is_finite() || !t_end_s.is_finite() || t_start_s < 0.0 || t_end_s <= t_start_s {
        return Err(format!(
            "Invalid event time bounds: [{t_start_s}, {t_end_s}]"
        ));
    }
    let fs = f64::from(rate);
    let i_start = (t_start_s.max(0.0) * fs).round() as usize;
    let i_end = ((t_end_s.max(0.0) * fs).round() as usize).min(samples.len());
    if i_end <= i_start + 16 {
        return Err("Event span too short for dynamic harmonic analysis".into());
    }
    if samples[i_start..i_end].iter().any(|v| !v.is_finite()) {
        return Err("Non-finite audio sample in dynamic harmonic analysis span".into());
    }

    let inharm_b = if cfg.auto_inharmonicity {
        estimate_inharmonicity_b(samples, rate, f0_hint_hz, t_start_s, t_end_s)
    } else {
        cfg.inharmonicity_b
    };

    let fine_edges: Option<Vec<f64>> = if cfg.noise_bands == 4 {
        None
    } else if (8..=32).contains(&cfg.noise_bands) {
        Some(build_erb_band_edges(rate, cfg.noise_bands))
    } else {
        return Err(format!(
            "noise_bands must be 4 or in 8..=32, got {}",
            cfg.noise_bands
        ));
    };

    let hop = ((cfg.hop_s * fs).round() as usize).max(64);
    let (win_len, window_periods_used) =
        select_analysis_window(rate, f0_hint_hz, i_end - i_start, cfg);
    let bh_win = blackman_harris_window(win_len);
    let bh_sum: f64 = bh_win.iter().sum::<f64>().max(1.0e-12);
    let bh_pow: f64 = bh_win.iter().map(|v| v * v).sum::<f64>().max(1.0e-12);
    let bh_lobe_half_hz = 4.0 * fs / win_len as f64;
    let half_win = win_len / 2;

    let rms_win_len = ((3.0 * fs / f0_hint_hz.max(35.0)).ceil() as usize)
        .max(hop)
        .min(2048);
    let rms_win = hann_window(rms_win_len);
    let rms_w_pow: f64 = rms_win.iter().map(|v| v * v).sum::<f64>().max(1.0e-12);
    let rms_half = rms_win_len / 2;

    // Reusable FFT buffer and planner for fast O(N log N) inter-harmonic noise estimation.
    let n_fft = win_len.next_power_of_two();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(n_fft);
    let mut fft_buf = vec![Complex::new(0.0_f64, 0.0_f64); n_fft];
    let mut scratch = vec![Complex::new(0.0_f64, 0.0_f64); fft.get_inplace_scratch_len()];
    let mut seg_buf = vec![0.0_f32; win_len];

    let nyq_top = fs * 0.46;
    let bw_fracs = [
        1000.0 / nyq_top,
        2000.0 / nyq_top,
        3000.0 / nyq_top,
        (nyq_top - 6000.0).max(0.0) / nyq_top,
    ];
    let default_ap = [0.15, 0.25, 0.30, 0.30];

    let fine_bw_fracs: Option<Vec<f64>> = fine_edges.as_ref().map(|edges| {
        let nb = edges.len() - 1;
        (0..nb)
            .map(|b| ((edges[b + 1] - edges[b]).max(1.0)) / nyq_top)
            .collect()
    });

    // Event peak RMS used only by opt-in quiet-tail noise gating.
    let event_peak_rms = if cfg.gate_quiet_noise {
        let mut pk = 0.0_f64;
        let mut p = i_start;
        let step = hop.max(128);
        while p + step <= i_end {
            let sq: f64 = samples[p..p + step]
                .iter()
                .map(|&v| f64::from(v) * f64::from(v))
                .sum();
            let r = (sq / step as f64).sqrt();
            if r > pk {
                pk = r;
            }
            p += step;
        }
        pk
    } else {
        0.0
    };

    let mut positions: Vec<usize> = (i_start..i_end).step_by(hop).collect();
    if positions.last().copied().unwrap_or(0) < i_end {
        positions.push(i_end);
    }

    let mut frames = Vec::with_capacity(positions.len());
    let mut tracked_f0 = f0_hint_hz;

    for p in positions {
        // Fill analysis window slice safely without leaking outside event span when span >= win_len.
        if i_end - i_start >= win_len {
            let w0 = p.saturating_sub(half_win).max(i_start).min(i_end - win_len);
            seg_buf.copy_from_slice(&samples[w0..w0 + win_len]);
        } else {
            let w0 = p.saturating_sub(half_win);
            let w1 = (w0 + win_len).min(samples.len());
            let copy_len = w1.saturating_sub(w0);
            seg_buf.fill(0.0);
            seg_buf[..copy_len].copy_from_slice(&samples[w0..w1]);
        }

        // Pitch-synchronous Hann-weighted RMS envelope (asymmetric edge handling preserves ramps).
        let local_rms = if p - i_start < rms_half {
            let r0 = i_start;
            let r1 = (p + (p - i_start).max(8)).max(i_start + 16).min(i_end);
            let n = (r1 - r0).max(1) as f64;
            let sq: f64 = samples[r0..r1]
                .iter()
                .map(|&v| {
                    let x = f64::from(v);
                    x * x
                })
                .sum();
            (sq / n).sqrt()
        } else if i_end.saturating_sub(p) < rms_win_len - rms_half {
            let r1 = i_end;
            let r0 = p
                .saturating_sub((i_end - p).max(8))
                .min(i_end.saturating_sub(16))
                .max(i_start);
            let n = (r1 - r0).max(1) as f64;
            let sq: f64 = samples[r0..r1]
                .iter()
                .map(|&v| {
                    let x = f64::from(v);
                    x * x
                })
                .sum();
            (sq / n).sqrt()
        } else {
            let rw0 = p - rms_half;
            let sq: f64 = samples[rw0..rw0 + rms_win_len]
                .iter()
                .zip(rms_win.iter())
                .map(|(&s, &w)| {
                    let x = f64::from(s) * w;
                    x * x
                })
                .sum();
            (sq / rms_w_pow).sqrt()
        };

        let hint = if cfg.follow_pitch {
            tracked_f0
        } else {
            f0_hint_hz
        };
        let (f0_use, conf) = if local_rms > 0.004 {
            let (est, c) = estimate_f0_autocorr(&seg_buf, fs, hint);
            if c >= 0.45 && est >= 25.0 && est < fs * 0.25 {
                if cfg.follow_pitch && c >= 0.55 {
                    tracked_f0 = est;
                }
                (est, c)
            } else {
                (hint, c)
            }
        } else {
            (hint, 0.0)
        };

        // Per-harmonic Blackman-Harris DFT magnitude projection (zero phase stored).
        let mut mags = vec![0.0_f64; cfg.max_harmonics];
        let mut tone_est_sq = 0.0_f64;
        for k in 1..=cfg.max_harmonics {
            let kf = k as f64;
            let fk = kf * f0_use * (1.0 + inharm_b * kf * kf).sqrt();
            if fk >= nyq_top {
                continue;
            }
            let m = windowed_tone_magnitude(&seg_buf, &bh_win, bh_sum, fs, fk);
            mags[k - 1] = m;
            tone_est_sq += m * m;
        }

        let quiet_gate = if cfg.gate_quiet_noise && event_peak_rms > 1.0e-6 {
            ((local_rms / event_peak_rms - 0.015) / 0.045).clamp(0.0, 1.0)
        } else {
            1.0
        };

        let l2 = tone_est_sq.sqrt();
        let (rel_harmonics, noise_ratio, ap_weights_4, ap_weights_fine) = if l2 > 1.0e-6 {
            let rel: Vec<f64> = mags.iter().map(|&m| m / l2).collect();
            let (nr, ap, ap_fine) = if cfg.estimate_texture && quiet_gate > 0.0 {
                fft_buf.fill(Complex::new(0.0, 0.0));
                for (i, (&s, &w)) in seg_buf.iter().zip(bh_win.iter()).enumerate() {
                    fft_buf[i] = Complex::new(f64::from(s) * w, 0.0);
                }
                fft.process_with_scratch(&mut fft_buf, &mut scratch);
                let bin_hz = fs / n_fft as f64;
                let harm_bw = (f0_use * 0.38).min((f0_use * 0.22).max(bh_lobe_half_hz * 0.90));
                let mut band_vals: [Vec<f64>; 4] = Default::default();
                let mut fine_vals: Option<Vec<Vec<f64>>> = fine_edges
                    .as_ref()
                    .map(|edges| vec![Vec::new(); edges.len() - 1]);

                for (b_idx, cval) in fft_buf.iter().enumerate().take(n_fft / 2).skip(2) {
                    let hz = b_idx as f64 * bin_hz;
                    if hz > nyq_top {
                        break;
                    }
                    let k_est = (hz / f0_use.max(20.0)).round().max(1.0) as isize;
                    let mut min_dist = f64::MAX;
                    for kk in (k_est - 2).max(1)..=(k_est + 2) {
                        let kf = kk as f64;
                        let fk = kf * f0_use * (1.0 + inharm_b * kf * kf).sqrt();
                        let d = (hz - fk).abs();
                        if d < min_dist {
                            min_dist = d;
                        }
                    }
                    if min_dist > harm_bw {
                        let psd_bin = cval.norm_sqr() / bh_pow;
                        band_vals[ap_band_index(hz)].push(psd_bin);
                        if let (Some(edges), Some(fv)) = (fine_edges.as_ref(), fine_vals.as_mut()) {
                            let fb = find_band_index(edges, hz);
                            fv[fb].push(psd_bin);
                        }
                    }
                }
                let mut band_means = [0.0_f64; 4];
                let mut has_any = false;
                for b in 0..4 {
                    let vals = &mut band_vals[b];
                    if vals.len() >= 3 {
                        vals.sort_by(f64::total_cmp);
                        // median / ln(2) converts exponential periodogram power to mean PSD
                        band_means[b] = vals[vals.len() / 2] / std::f64::consts::LN_2;
                        has_any = true;
                    }
                }

                // Compute fine ERB band weights when enabled; use exact band median PSD
                // (falling back to the parent 4-band median when a narrow band has < 3 inter-harmonic bins).
                let computed_fine: Option<(Vec<f64>, f64)> =
                    if let (Some(edges), Some(fv), Some(fbw)) = (
                        fine_edges.as_ref(),
                        fine_vals.as_mut(),
                        fine_bw_fracs.as_ref(),
                    ) {
                        let nb = fbw.len();
                        let mut shares = vec![0.0_f64; nb];
                        for b in 0..nb {
                            let vals = &mut fv[b];
                            let mean_psd = if vals.len() >= 2 {
                                vals.sort_by(f64::total_cmp);
                                vals[vals.len() / 2] / std::f64::consts::LN_2
                            } else {
                                let fc = 0.5 * (edges[b] + edges[b + 1]);
                                band_means[ap_band_index(fc)]
                            };
                            shares[b] = (mean_psd * fbw[b]).max(0.0);
                        }
                        let ssum: f64 = shares.iter().sum();
                        let w_norm = if ssum > 1.0e-18 {
                            shares.iter().map(|v| v / ssum).collect()
                        } else {
                            vec![1.0 / nb.max(1) as f64; nb]
                        };
                        Some((w_norm, ssum))
                    } else {
                        None
                    };

                if has_any {
                    let total_noise_var = if let Some((_, fvar)) = computed_fine.as_ref() {
                        *fvar
                    } else {
                        (0..4).map(|b| band_means[b] * bw_fracs[b]).sum()
                    };
                    let est_noise_rms = total_noise_var.max(0.0).sqrt();
                    let tone_rms = (0.5 * tone_est_sq).sqrt();
                    let raw_frac = est_noise_rms
                        / (tone_rms * tone_rms + est_noise_rms * est_noise_rms + 1.0e-18).sqrt();
                    let noise_frac = raw_frac * quiet_gate;
                    if noise_frac < NOISE_FLOOR_THRESHOLD {
                        (0.0, default_ap, computed_fine.map(|(w, _)| w))
                    } else {
                        let shares: [f64; 4] = std::array::from_fn(|b| band_means[b] * bw_fracs[b]);
                        let ssum: f64 = shares.iter().sum();
                        let ap = if ssum > 1.0e-18 {
                            std::array::from_fn(|b| shares[b] / ssum)
                        } else {
                            default_ap
                        };
                        (noise_frac.min(0.85), ap, computed_fine.map(|(w, _)| w))
                    }
                } else {
                    (0.0, default_ap, computed_fine.map(|(w, _)| w))
                }
            } else {
                let empty_fine = fine_bw_fracs
                    .as_ref()
                    .map(|fbw| vec![1.0 / fbw.len().max(1) as f64; fbw.len()]);
                (0.0, default_ap, empty_fine)
            };
            (rel, nr, ap, ap_fine)
        } else {
            let mut rel = vec![0.0_f64; cfg.max_harmonics];
            rel[0] = 1.0;
            let empty_fine = fine_bw_fracs
                .as_ref()
                .map(|fbw| vec![1.0 / fbw.len().max(1) as f64; fbw.len()]);
            (rel, 0.0, default_ap, empty_fine)
        };

        frames.push(DynamicHarmonicFrame {
            t_s: p as f64 / fs,
            f0_hz: f0_use,
            rms: local_rms,
            confidence: conf,
            rel_harmonics,
            noise_ratio,
            ap_weights_4,
            ap_weights_fine,
        });
    }

    let (excitation_regime, interior_drop_db) =
        DynamicHarmonicProfile::classify_excitation_regime(&frames, t_start_s, t_end_s);

    Ok(DynamicHarmonicProfile {
        schema_version: 2,
        source_free: true,
        sample_rate: rate,
        start_s: t_start_s,
        end_s: t_end_s,
        hop_s: cfg.hop_s,
        max_harmonics: cfg.max_harmonics,
        analysis_window_samples: win_len,
        window_periods_used,
        inharmonicity_b: inharm_b,
        seed: cfg.seed,
        excitation_regime,
        interior_drop_db,
        ap_band_edges_hz: fine_edges,
        auto_inharmonicity_estimated: if cfg.auto_inharmonicity {
            Some(true)
        } else {
            None
        },
        frames,
    })
}

/// Render audio strictly from a validated source-free [`DynamicHarmonicProfile`].
///
/// Guarantees:
/// - Zero original PCM, zero copied source phase, zero residual audio.
/// - Continuous sample-by-sample phase accumulation (zero frame-reset clicks).
/// - Strict energy/identity separation (`||h(t)||_2 == 1`, scaled once by `target_rms * sqrt(2)`).
/// - Deterministic, Parseval-calibrated 4-band stochastic texture preserving total frame RMS.
pub fn render_dynamic_performance(
    profile: &DynamicHarmonicProfile,
    n_samples: usize,
    enable_texture: bool,
    force_static_harmonics: bool,
    gain_scale: f64,
) -> std::result::Result<Vec<f32>, String> {
    profile.validate()?;
    if !gain_scale.is_finite() || gain_scale < 0.0 {
        return Err("Invalid gain_scale".into());
    }
    let mut out = vec![0.0_f32; n_samples];
    if profile.frames.is_empty() || n_samples == 0 {
        return Ok(out);
    }

    let fs = f64::from(profile.sample_rate);
    let nyq_top = fs * 0.46;
    let max_k = profile.max_harmonics;
    let static_h = if force_static_harmonics {
        Some(
            profile.frames[profile.frames.len() / 2]
                .rel_harmonics
                .as_slice(),
        )
    } else {
        None
    };

    let mut phases = vec![0.0_f64; max_k];
    let mut h_raw = vec![0.0_f64; max_k];
    let mut shaper = Calibrated4BandShaper::new(profile.sample_rate);
    let mut fine_shaper = profile
        .ap_band_edges_hz
        .as_ref()
        .filter(|e| e.len() >= 3)
        .map(|edges| SpectralNoiseShaper::new(profile.sample_rate, edges.clone()));
    let mut fine_w_buf: Vec<f64> = profile
        .ap_band_edges_hz
        .as_ref()
        .map(|e| vec![0.0; e.len().saturating_sub(1)])
        .unwrap_or_default();
    let mut rng_state = profile.seed;

    let i_start = (profile.start_s.max(0.0) * fs).round() as usize;
    let i_end = ((profile.end_s.max(0.0) * fs).round() as usize).min(n_samples);
    let edge_samples = (0.002 * fs).round().max(1.0) as usize;
    let sqrt2 = std::f64::consts::SQRT_2;

    let mut f_idx = 0_usize;
    let n_frames = profile.frames.len();

    for (i, sample_out) in out.iter_mut().enumerate().take(i_end).skip(i_start) {
        let t = i as f64 / fs;
        while f_idx + 1 < n_frames && profile.frames[f_idx + 1].t_s <= t {
            f_idx += 1;
        }
        let f0 = &profile.frames[f_idx];
        let (f1, alpha) = if f_idx + 1 < n_frames {
            let next = &profile.frames[f_idx + 1];
            let span = (next.t_s - f0.t_s).max(1.0e-9);
            (next, ((t - f0.t_s) / span).clamp(0.0, 1.0))
        } else {
            (f0, 0.0)
        };

        let inst_f0 = (1.0 - alpha) * f0.f0_hz + alpha * f1.f0_hz;
        let target_rms = ((1.0 - alpha) * f0.rms + alpha * f1.rms) * gain_scale;

        let edge = if i - i_start < edge_samples {
            (i - i_start) as f64 / edge_samples as f64
        } else if i_end - 1 - i < edge_samples {
            (i_end - 1 - i) as f64 / edge_samples as f64
        } else {
            1.0
        };

        let h_slice: &[f64] = if let Some(sh) = static_h {
            sh
        } else {
            let mut norm_sq = 0.0_f64;
            for (k, slot) in h_raw.iter_mut().enumerate() {
                let v = (1.0 - alpha) * f0.rel_harmonics[k] + alpha * f1.rel_harmonics[k];
                *slot = v;
                norm_sq += v * v;
            }
            let l2 = norm_sq.sqrt();
            if l2 > 1.0e-9 {
                let inv = 1.0 / l2;
                for slot in &mut h_raw {
                    *slot *= inv;
                }
            } else {
                h_raw.fill(0.0);
                h_raw[0] = 1.0;
            }
            &h_raw
        };

        let mut tone = 0.0_f64;
        for (k, &hk) in h_slice.iter().enumerate() {
            let kf = (k + 1) as f64;
            let fk = kf * inst_f0 * (1.0 + profile.inharmonicity_b * kf * kf).sqrt();
            if fk >= nyq_top {
                continue;
            }
            phases[k] += TAU * fk / fs;
            if phases[k] > TAU {
                phases[k] -= TAU;
            }
            if hk > 1.0e-6 {
                tone += hk * phases[k].sin();
            }
        }

        let val = if enable_texture {
            let nr = ((1.0 - alpha) * f0.noise_ratio + alpha * f1.noise_ratio).clamp(0.0, 0.85);
            if nr > NOISE_FLOOR_THRESHOLD {
                let tone_gain = (1.0 - nr * nr).max(0.0).sqrt();
                let shaped = if let (Some(fs_shaper), Some(w0), Some(w1)) = (
                    fine_shaper.as_mut(),
                    f0.ap_weights_fine.as_deref(),
                    f1.ap_weights_fine.as_deref(),
                ) {
                    let nb = fine_w_buf.len().min(w0.len()).min(w1.len());
                    for b in 0..nb {
                        fine_w_buf[b] = (1.0 - alpha) * w0[b] + alpha * w1[b];
                    }
                    fs_shaper.next_sample(&mut rng_state, &fine_w_buf[..nb])
                } else {
                    let ap_w: [f64; 4] = std::array::from_fn(|b| {
                        (1.0 - alpha) * f0.ap_weights_4[b] + alpha * f1.ap_weights_4[b]
                    });
                    shaper.next_sample(&mut rng_state, &ap_w)
                };
                edge * target_rms * (tone_gain * sqrt2 * tone + nr * shaped)
            } else {
                edge * target_rms * sqrt2 * tone
            }
        } else {
            edge * target_rms * sqrt2 * tone
        };
        let sample_f32 = if val.is_finite() { val as f32 } else { 0.0 };
        *sample_out = if sample_f32.abs() < f32::MIN_POSITIVE {
            0.0
        } else {
            sample_f32
        };
    }

    Ok(out)
}

impl DynamicHarmonicProfile {
    /// Classify physical excitation regime purely from interior frame RMS slope.
    pub fn classify_excitation_regime(
        frames: &[DynamicHarmonicFrame],
        start_s: f64,
        end_s: f64,
    ) -> (ExcitationRegime, f64) {
        let interior: Vec<f64> = frames
            .iter()
            .filter(|f| f.t_s >= start_s + 0.08 && f.t_s <= end_s - 0.08)
            .map(|f| f.rms)
            .collect();
        if interior.len() < 4 {
            return (ExcitationRegime::Unknown, 0.0);
        }
        let max_rms = interior.iter().copied().fold(0.0_f64, f64::max);
        if max_rms <= 1.0e-5 {
            return (ExcitationRegime::Unknown, 0.0);
        }
        let q = (interior.len() / 4).max(1);
        let early: f64 = interior[..q].iter().sum::<f64>() / q as f64;
        let late: f64 = interior[interior.len() - q..].iter().sum::<f64>() / q as f64;
        let drop_db = 20.0 * (late.max(1.0e-6) / early.max(1.0e-6)).log10();
        let regime = if drop_db < -6.0 {
            ExcitationRegime::FreeDecay
        } else {
            ExcitationRegime::ContinuouslyExcited
        };
        (regime, drop_db)
    }

    /// Validate that every frame contains strictly finite, bounded, normalized source-free data.
    pub fn validate(&self) -> std::result::Result<(), String> {
        if self.schema_version != 2 {
            return Err(format!(
                "Unsupported DynamicHarmonicProfile version {}",
                self.schema_version
            ));
        }
        if !self.source_free {
            return Err("DynamicHarmonicProfile must remain source_free=true".into());
        }
        if self.sample_rate == 0 || !self.hop_s.is_finite() || self.hop_s <= 0.0 {
            return Err("Invalid sample_rate or hop_s".into());
        }
        if self.max_harmonics == 0 || self.max_harmonics > 64 {
            return Err("Invalid max_harmonics".into());
        }
        if !self.inharmonicity_b.is_finite() || self.inharmonicity_b < 0.0 {
            return Err("Invalid inharmonicity_b".into());
        }
        if !self.start_s.is_finite()
            || !self.end_s.is_finite()
            || self.start_s < 0.0
            || self.end_s < self.start_s
        {
            return Err("Invalid start_s/end_s".into());
        }
        let expected_fine_bands = if let Some(edges) = self.ap_band_edges_hz.as_ref() {
            if edges.len() < 3 || edges.len() > 33 {
                return Err("ap_band_edges_hz length must be in 3..=33".into());
            }
            let nyq = f64::from(self.sample_rate) * 0.5;
            for (i, &e) in edges.iter().enumerate() {
                if !e.is_finite() || e <= 0.0 || e >= nyq {
                    return Err(format!("ap_band_edges_hz[{i}] out of range ({e})"));
                }
                if i > 0 && e <= edges[i - 1] {
                    return Err(format!(
                        "ap_band_edges_hz must be strictly increasing at {i}"
                    ));
                }
            }
            Some(edges.len() - 1)
        } else {
            None
        };
        for (idx, f) in self.frames.iter().enumerate() {
            if f.rel_harmonics.len() != self.max_harmonics {
                return Err(format!(
                    "Frame {idx}: expected {} harmonics, got {}",
                    self.max_harmonics,
                    f.rel_harmonics.len()
                ));
            }
            if !f.t_s.is_finite() || f.t_s < 0.0 {
                return Err(format!("Frame {idx}: invalid t_s ({})", f.t_s));
            }
            if idx > 0 && f.t_s < self.frames[idx - 1].t_s {
                return Err(format!(
                    "Frame {idx}: non-monotonic t_s ({} < {})",
                    f.t_s,
                    self.frames[idx - 1].t_s
                ));
            }
            if !f.f0_hz.is_finite()
                || f.f0_hz <= 0.0
                || !f.rms.is_finite()
                || f.rms < 0.0
                || !f.confidence.is_finite()
                || !f.noise_ratio.is_finite()
                || !(0.0..=0.95).contains(&f.noise_ratio)
            {
                return Err(format!("Frame {idx}: invalid scalar field"));
            }
            if f.rel_harmonics.iter().any(|v| !v.is_finite()) {
                return Err(format!("Frame {idx}: non-finite rel_harmonics"));
            }
            if f.ap_weights_4.iter().any(|w| !w.is_finite() || *w < 0.0) {
                return Err(format!("Frame {idx}: invalid ap_weights_4"));
            }
            match (expected_fine_bands, f.ap_weights_fine.as_deref()) {
                (Some(nb), Some(wf)) => {
                    if wf.len() != nb || wf.iter().any(|w| !w.is_finite() || *w < 0.0) {
                        return Err(format!("Frame {idx}: invalid ap_weights_fine"));
                    }
                }
                (Some(_), None) => {
                    return Err(format!(
                        "Frame {idx}: missing ap_weights_fine for ap_band_edges_hz"
                    ));
                }
                (None, Some(_)) => {
                    return Err(format!(
                        "Frame {idx}: unexpected ap_weights_fine without ap_band_edges_hz"
                    ));
                }
                (None, None) => {}
            }
            let norm_sq: f64 = f.rel_harmonics.iter().map(|v| v * v).sum();
            if !norm_sq.is_finite() || (norm_sq.sqrt() - 1.0).abs() > 0.02 {
                return Err(format!(
                    "Frame {idx}: rel_harmonics not L2-normalized ({})",
                    norm_sq.sqrt()
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::too_many_arguments)]
    fn make_synth_tone(
        rate: u32,
        dur_s: f64,
        t_start: f64,
        t_end: f64,
        f0: f64,
        partials: &[(usize, f64, f64)],
        noise_level: f64,
        inharmonicity_b: f64,
    ) -> Vec<f32> {
        let n = (f64::from(rate) * dur_s).round() as usize;
        let fs = f64::from(rate);
        let mut out = vec![0.0_f32; n];
        let mut phases: Vec<f64> = partials.iter().map(|&(k, _, _)| 0.3 * k as f64).collect();
        let mut rng = 0x1234_5678_9ABC_DEF0_u64;
        for (i, s) in out.iter_mut().enumerate() {
            let t = i as f64 / fs;
            if t >= t_start && t < t_end {
                let dt = t - t_start;
                let rem = t_end - t;
                let env = (dt / 0.045).min(1.0) * (rem / 0.060).min(1.0);
                let mut acc = 0.0_f64;
                for (idx, &(k, a, d)) in partials.iter().enumerate() {
                    let kf = k as f64;
                    let fk = kf * f0 * (1.0 + inharmonicity_b * kf * kf).sqrt();
                    phases[idx] += TAU * fk / fs;
                    acc += a * (-d * dt).exp() * phases[idx].sin();
                }
                let nval = if noise_level > 0.0 {
                    noise_level * splitmix64_next(&mut rng) * 3.0_f64.sqrt()
                } else {
                    0.0
                };
                *s = (0.22 * env * (acc + nval)) as f32;
            }
        }
        out
    }

    #[test]
    fn measures_distinct_violin_profiles_and_preserves_identity_separation() {
        let rate = 44_100_u32;
        let f0 = 440.0_f64;
        let violin_a = make_synth_tone(
            rate,
            2.0,
            0.05,
            1.85,
            f0,
            &[
                (1, 1.0, 0.25),
                (2, 0.55, 0.35),
                (3, 0.22, 0.55),
                (4, 0.08, 0.85),
            ],
            0.0,
            0.0,
        );
        let violin_b = make_synth_tone(
            rate,
            2.0,
            0.05,
            1.85,
            f0,
            &[
                (1, 0.45, 0.30),
                (2, 0.65, 0.40),
                (3, 0.90, 0.45),
                (4, 0.85, 0.50),
                (5, 0.60, 0.65),
            ],
            0.0,
            0.0,
        );

        let pa = measure_note_harmonics(&violin_a, rate, 0.05, 1.85, f0, false).expect("violin A");
        let pb = measure_note_harmonics(&violin_b, rate, 0.05, 1.85, f0, false).expect("violin B");
        pa.validate().expect("valid A");
        pb.validate().expect("valid B");

        assert!(pa.harmonics[0].relative_amplitude > pb.harmonics[0].relative_amplitude * 1.8);
        assert!(pb.harmonics[3].relative_amplitude > pa.harmonics[3].relative_amplitude * 4.0);
        // Interior decay must NOT be inflated by the 60 ms release ramp.
        assert!(
            (pa.harmonics[0].decay_per_s - 0.25).abs() < 0.08,
            "got {}",
            pa.harmonics[0].decay_per_s
        );

        let overlapped =
            measure_note_harmonics(&violin_a, rate, 0.05, 1.85, f0, true).expect("overlap");
        assert!(overlapped.harmonics[0].confidence < pa.harmonics[0].confidence);
    }

    #[test]
    fn dynamic_rust_pipeline_preserves_identity_energy_separation_and_determinism() {
        let rate = 44_100_u32;
        let cfg = DynamicAnalysisConfig::default();
        let ref_a = make_synth_tone(
            rate,
            1.8,
            0.08,
            1.68,
            440.0,
            &[
                (1, 1.0, 0.18),
                (2, 0.72, 0.24),
                (3, 0.30, 0.42),
                (4, 0.12, 0.70),
            ],
            0.0,
            0.0,
        );
        let ref_b = make_synth_tone(
            rate,
            1.8,
            0.08,
            1.68,
            440.0,
            &[
                (1, 0.28, 0.24),
                (2, 0.55, 0.26),
                (3, 0.92, 0.28),
                (4, 1.0, 0.30),
                (5, 0.85, 0.34),
            ],
            0.0,
            0.0,
        );

        let ca = analyze_dynamic_performance_cues(&ref_a, rate, 440.0, 0.08, 1.68, &cfg)
            .expect("cues A");
        let cb = analyze_dynamic_performance_cues(&ref_b, rate, 440.0, 0.08, 1.68, &cfg)
            .expect("cues B");
        ca.validate().expect("valid dyn A");
        cb.validate().expect("valid dyn B");
        assert_eq!(ca.excitation_regime, ExcitationRegime::ContinuouslyExcited);

        let ra = render_dynamic_performance(&ca, ref_a.len(), true, false, 1.0).expect("render A");
        let json_roundtrip: DynamicHarmonicProfile =
            serde_json::from_str(&serde_json::to_string(&ca).expect("ser")).expect("de");
        let ra_v04 = render_dynamic_performance(&json_roundtrip, ref_a.len(), true, false, 1.0)
            .expect("v04 A");
        assert_eq!(
            ra, ra_v04,
            "JSON round-trip cues-only replay must be bit-identical"
        );

        // Energy independence: -12 dB gain scale must preserve L2 harmonic ratios identically.
        let quiet =
            render_dynamic_performance(&ca, ref_a.len(), false, false, 0.25).expect("quiet");
        let cq = analyze_dynamic_performance_cues(&quiet, rate, 440.0, 0.08, 1.68, &cfg)
            .expect("cues Q");
        let mid = ca.frames.len() / 2;
        assert!((ca.frames[mid].rel_harmonics[0] - cq.frames[mid].rel_harmonics[0]).abs() < 1.0e-3);

        // Acoustic identity separation: A mid H1 >> B mid H1, B mid H4 >> A mid H4.
        assert!(ca.frames[mid].rel_harmonics[0] > cb.frames[mid].rel_harmonics[0] * 2.0);
        assert!(cb.frames[mid].rel_harmonics[3] > ca.frames[mid].rel_harmonics[3] * 4.0);
    }

    #[test]
    fn calibrated_4band_shaper_matches_unit_rms_across_sample_rates() {
        for &rate in &[44_100_u32, 48_000_u32, 96_000_u32] {
            for weights in [
                [1.0, 0.0, 0.0, 0.0],
                [0.25, 0.25, 0.25, 0.25],
                [0.05, 0.15, 0.30, 0.50],
            ] {
                let mut shaper = Calibrated4BandShaper::new(rate);
                let mut rng = 0xCAFE_BABE_1234_5678_u64;
                let n = 40_000_usize;
                let mut sq = 0.0_f64;
                for _ in 0..n {
                    let s = shaper.next_sample(&mut rng, &weights);
                    sq += s * s;
                }
                let rms = (sq / n as f64).sqrt();
                assert!(
                    (rms - 1.0).abs() < 0.08,
                    "rate={rate} weights={weights:?} rms={rms}"
                );
            }
        }
    }

    #[test]
    fn detects_free_decay_and_handles_adaptive_windows_and_wide_slides() {
        let rate = 44_100_u32;
        let plucked = make_synth_tone(
            rate,
            2.0,
            0.05,
            1.90,
            196.0,
            &[(1, 0.9, 1.1), (2, 1.0, 1.4), (3, 0.7, 1.9), (4, 0.4, 2.5)],
            0.008,
            3.5e-5,
        );
        let cfg = DynamicAnalysisConfig {
            adaptive_window: true,
            inharmonicity_b: 3.5e-5,
            ..Default::default()
        };
        let cp = analyze_dynamic_performance_cues(&plucked, rate, 196.0, 0.05, 1.90, &cfg)
            .expect("plucked");
        assert_eq!(cp.excitation_regime, ExcitationRegime::FreeDecay);
        assert!(cp.interior_drop_db < -6.0);

        // Short staccato note must adapt window cleanly without failing.
        let short_cfg = DynamicAnalysisConfig {
            adaptive_window: true,
            hop_s: 0.005,
            ..Default::default()
        };
        let short_note = make_synth_tone(
            rate,
            0.25,
            0.02,
            0.16,
            440.0,
            &[(1, 1.0, 0.1), (2, 0.5, 0.2)],
            0.0,
            0.0,
        );
        let cs = analyze_dynamic_performance_cues(&short_note, rate, 440.0, 0.02, 0.16, &short_cfg)
            .expect("short");
        assert!(cs.window_periods_used >= 5.5);
        cs.validate().expect("valid short");
    }

    #[test]
    fn estimates_inharmonicity_and_preserves_pure_harmonic_zero() {
        let rate = 44_100_u32;
        let pure = make_synth_tone(
            rate,
            1.6,
            0.05,
            1.50,
            261.63,
            &[
                (1, 1.0, 0.4),
                (2, 0.8, 0.5),
                (3, 0.6, 0.6),
                (4, 0.5, 0.8),
                (5, 0.4, 1.0),
                (6, 0.3, 1.2),
                (7, 0.25, 1.4),
                (8, 0.2, 1.6),
                (9, 0.15, 1.8),
                (10, 0.12, 2.0),
            ],
            0.0,
            0.0,
        );
        let b_pure = estimate_inharmonicity_b(&pure, rate, 261.63, 0.05, 1.50);
        assert_eq!(b_pure, 0.0, "pure harmonic tone must yield B=0.0");

        let stiff = make_synth_tone(
            rate,
            1.6,
            0.05,
            1.50,
            261.63,
            &[
                (1, 1.0, 0.4),
                (2, 0.8, 0.5),
                (3, 0.6, 0.6),
                (4, 0.5, 0.8),
                (5, 0.4, 1.0),
                (6, 0.3, 1.2),
                (7, 0.25, 1.4),
                (8, 0.2, 1.6),
                (9, 0.15, 1.8),
                (10, 0.12, 2.0),
            ],
            0.0,
            2.0e-4,
        );
        let b_est = estimate_inharmonicity_b(&stiff, rate, 261.63, 0.05, 1.50);
        assert!(
            (b_est - 2.0e-4).abs() < 4.0e-5,
            "expected B~2.0e-4, got {b_est}"
        );
    }

    #[test]
    fn fine_erb_spectral_shaper_conserves_unit_rms() {
        let rate = 44_100_u32;
        let edges = build_erb_band_edges(rate, 16);
        assert_eq!(edges.len(), 17);
        let mut shaper = SpectralNoiseShaper::new(rate, edges.clone());
        let mut rng = 0xDEAD_BEEF_1122_3344_u64;
        // Peak energy inside one narrow ERB band near ~2.2 kHz
        let target_b = find_band_index(&edges, 2200.0);
        let mut w = vec![0.0_f64; 16];
        w[target_b] = 1.0;
        let n = 32_768_usize;
        let mut sq = 0.0_f64;
        for _ in 0..n {
            let v = shaper.next_sample(&mut rng, &w);
            sq += v * v;
        }
        let rms = (sq / n as f64).sqrt();
        assert!((rms - 1.0).abs() < 0.08, "fine shaper rms={rms}");
    }

    #[test]
    fn detects_blind_autonomous_events_without_external_hints() {
        let rate = 44_100_u32;
        let mut seq = make_synth_tone(
            rate,
            2.2,
            0.10,
            0.90,
            220.0,
            &[(1, 1.0, 0.2), (2, 0.6, 0.3), (3, 0.3, 0.4)],
            0.0,
            0.0,
        );
        let note2 = make_synth_tone(
            rate,
            2.2,
            1.20,
            2.00,
            440.0,
            &[(1, 1.0, 0.2), (2, 0.5, 0.3), (3, 0.25, 0.4)],
            0.0,
            0.0,
        );
        for (d, s) in seq.iter_mut().zip(note2.iter()) {
            *d += *s;
        }
        let events = detect_autonomous_events(&seq, rate);
        assert_eq!(events.len(), 2, "expected 2 events, got {events:?}");
        assert!((events[0].2 - 220.0).abs() < 3.0, "ev0 f0={}", events[0].2);
        assert!((events[1].2 - 440.0).abs() < 5.0, "ev1 f0={}", events[1].2);
    }

    #[test]
    fn rejects_invalid_noise_bands_and_malformed_fine_band_profiles() {
        let rate = 44_100_u32;
        let tone = make_synth_tone(rate, 0.5, 0.05, 0.45, 440.0, &[(1, 1.0, 0.2)], 0.0, 0.0);
        let bad_cfg = DynamicAnalysisConfig {
            noise_bands: 6,
            ..Default::default()
        };
        assert!(
            analyze_dynamic_performance_cues(&tone, rate, 440.0, 0.05, 0.45, &bad_cfg).is_err()
        );

        let good_cfg = DynamicAnalysisConfig {
            noise_bands: 12,
            ..Default::default()
        };
        let mut prof =
            analyze_dynamic_performance_cues(&tone, rate, 440.0, 0.05, 0.45, &good_cfg).unwrap();
        prof.validate().expect("valid 12-band profile");

        // Reversed time span must be rejected.
        let mut bad_time = prof.clone();
        bad_time.end_s = 0.01;
        assert!(bad_time.validate().is_err());

        // Non-monotonic band edges must be rejected.
        let mut bad_edges = prof.clone();
        if let Some(edges) = bad_edges.ap_band_edges_hz.as_mut() {
            edges.swap(2, 3);
        }
        assert!(bad_edges.validate().is_err());

        // Mismatched frame fine-weight length must be rejected.
        prof.frames[0].ap_weights_fine = Some(vec![1.0; 4]);
        assert!(prof.validate().is_err());
    }

    #[test]
    fn validates_and_replays_blind_bundles_across_edge_cases() {
        let rate = 44_100_u32;
        let cfg = DynamicAnalysisConfig {
            adaptive_window: true,
            follow_pitch: true,
            noise_bands: 16,
            max_harmonics: 16,
            ..Default::default()
        };
        let n_total = (f64::from(rate) * 1.4).round() as usize;
        let note1 = make_synth_tone(
            rate,
            1.4,
            0.05,
            0.45,
            220.0,
            &[(1, 1.0, 0.3), (2, 0.5, 0.5), (3, 0.25, 0.7)],
            0.0,
            0.0,
        );
        let note2 = make_synth_tone(
            rate,
            1.4,
            0.85,
            1.30,
            330.0,
            &[(1, 1.0, 0.25), (2, 0.6, 0.4), (3, 0.3, 0.6)],
            0.0,
            0.0,
        );
        let p1 = analyze_dynamic_performance_cues(&note1, rate, 220.0, 0.05, 0.45, &cfg).unwrap();
        let p2 = analyze_dynamic_performance_cues(&note2, rate, 330.0, 0.85, 1.30, &cfg).unwrap();

        // Empty bundle renders exact silence.
        let empty = DynamicPerformanceBundle {
            schema_version: 1,
            source_free: true,
            sample_rate: rate,
            total_samples: 1024,
            discovery_mode: "blind_autonomous_rms_autocorr".into(),
            events: vec![],
        };
        let empty_pcm = render_blind_bundle(&empty, true).unwrap();
        assert_eq!(empty_pcm.len(), 1024);
        assert!(empty_pcm.iter().all(|&s| s == 0.0));

        // Single-event bundle matches direct render_dynamic_performance bit-for-bit.
        let single = DynamicPerformanceBundle {
            schema_version: 1,
            source_free: true,
            sample_rate: rate,
            total_samples: n_total,
            discovery_mode: "blind_autonomous_rms_autocorr".into(),
            events: vec![p1.clone()],
        };
        let direct = render_dynamic_performance(&p1, n_total, true, false, 1.0).unwrap();
        let via_bundle = render_blind_bundle(&single, true).unwrap();
        assert_eq!(direct, via_bundle);

        // Multi-event bundle with silence gap keeps gap strictly silent and survives JSON round-trip.
        let multi = DynamicPerformanceBundle {
            schema_version: 1,
            source_free: true,
            sample_rate: rate,
            total_samples: n_total,
            discovery_mode: "blind_autonomous_rms_autocorr".into(),
            events: vec![p1, p2],
        };
        let pcm_a = render_blind_bundle(&multi, true).unwrap();
        let encoded = serde_json::to_vec(&multi).unwrap();
        let decoded: DynamicPerformanceBundle = serde_json::from_slice(&encoded).unwrap();
        let pcm_b = render_blind_bundle(&decoded, true).unwrap();
        assert_eq!(pcm_a, pcm_b);
        let gap_lo = (0.50 * f64::from(rate)) as usize;
        let gap_hi = (0.80 * f64::from(rate)) as usize;
        assert!(pcm_a[gap_lo..gap_hi].iter().all(|&s| s == 0.0));

        // Invalid bundles must be rejected before allocation/rendering.
        let mut bad_schema = multi.clone();
        bad_schema.schema_version = 99;
        assert!(render_blind_bundle(&bad_schema, true).is_err());

        let mut bad_source_free = multi.clone();
        bad_source_free.source_free = false;
        assert!(render_blind_bundle(&bad_source_free, true).is_err());

        let mut bad_rate = multi.clone();
        bad_rate.sample_rate = 0;
        assert!(render_blind_bundle(&bad_rate, true).is_err());

        let mut bad_mode = multi.clone();
        bad_mode.discovery_mode = "   ".into();
        assert!(render_blind_bundle(&bad_mode, true).is_err());

        let mut bad_len = multi.clone();
        bad_len.total_samples = (rate as usize).saturating_mul(3601);
        assert!(render_blind_bundle(&bad_len, true).is_err());

        let mut bad_ev_rate = multi.clone();
        bad_ev_rate.events[0].sample_rate = 48_000;
        assert!(render_blind_bundle(&bad_ev_rate, true).is_err());

        let mut bad_ts = multi.clone();
        bad_ts.events[0].frames[0].t_s = f64::NAN;
        assert!(render_blind_bundle(&bad_ts, true).is_err());

        let mut bad_ts_order = multi.clone();
        if bad_ts_order.events[0].frames.len() >= 2 {
            let t1 = bad_ts_order.events[0].frames[1].t_s;
            bad_ts_order.events[0].frames[0].t_s = t1 + 0.01;
            assert!(render_blind_bundle(&bad_ts_order, true).is_err());
        }

        let mut bad_harm = multi;
        bad_harm.events[0].frames[0].rel_harmonics[0] = f64::NAN;
        assert!(render_blind_bundle(&bad_harm, true).is_err());
    }

    #[test]
    fn select_analysis_window_stays_finite_on_zero_rate_and_non_finite_hints() {
        let mut cfg = DynamicAnalysisConfig::default();
        let (w0, p0) = select_analysis_window(0, f64::NAN, 0, &cfg);
        assert!((512..=8192).contains(&w0));
        assert!(p0.is_finite() && p0 > 0.0);

        cfg.target_periods = f64::INFINITY;
        let (w1, p1) = select_analysis_window(48_000, f64::INFINITY, 200, &cfg);
        assert!((64..=8192).contains(&w1));
        assert!(p1.is_finite() && p1 > 0.0);
    }

    #[test]
    fn erb_edges_inharmonicity_and_eof_odd_rms_window_stay_safe() {
        let edges0 = build_erb_band_edges(44_100, 0);
        assert_eq!(edges0.len(), 1);
        assert!(edges0[0].is_finite());

        let tone = vec![0.1_f32; 8_192];
        assert_eq!(estimate_inharmonicity_b(&tone, 0, 220.0, 0.0, 0.1), 0.0);
        assert_eq!(
            estimate_inharmonicity_b(&tone, 44_100, f64::NAN, 0.0, 0.1),
            0.0
        );
        assert_eq!(
            estimate_inharmonicity_b(&tone, 44_100, 220.0, f64::NAN, 0.1),
            0.0
        );

        let rate = 44_100_u32;
        let sig = make_synth_tone(
            rate,
            0.5,
            0.0,
            0.5,
            201.0,
            &[(1, 1.0, 0.1), (2, 0.5, 0.1)],
            0.0,
            0.0,
        );
        let cfg = DynamicAnalysisConfig {
            hop_s: 0.001,
            ..DynamicAnalysisConfig::default()
        };
        let profile = analyze_dynamic_performance_cues(&sig, rate, 201.0, 0.0, 0.5, &cfg)
            .expect("odd rms_win_len at EOF must not panic");
        assert!(!profile.frames.is_empty());
    }
}
