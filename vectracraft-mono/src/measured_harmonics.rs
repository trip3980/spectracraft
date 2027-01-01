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
    let i_start = ((start_s.max(0.0) * fs).round() as usize).min(input.len());
    let i_end = ((end_s.max(0.0) * fs).round() as usize).min(input.len());
    if i_end <= i_start.saturating_add(64) {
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
            if !self.prev_lp[b].is_finite() || self.prev_lp[b].abs() < 1.0e-15 {
                self.prev_lp[b] = 0.0;
            }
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
    let i0 = ((t_start_s.max(0.0) * fs).round() as usize).min(samples.len());
    let i1 = ((t_end_s.max(0.0) * fs).round() as usize).min(samples.len());
    if i1 <= i0.saturating_add(1024) || f0_hint_hz < 25.0 || f0_hint_hz > fs * 0.15 {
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

mod noise_and_events;
#[cfg(test)]
use self::noise_and_events::SpectralNoiseShaper;
pub use self::noise_and_events::{
    analyze_dynamic_performance_cues, detect_autonomous_events, render_blind_bundle,
    render_dynamic_performance,
};

#[cfg(test)]
mod tests;
