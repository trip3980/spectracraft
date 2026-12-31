// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! VectraCraft-owned Harmonic-Plus-Stochastic Source-Filter Solo-Voice Model (Decision D07).
//!
//! Independently implemented in native Rust using only VectraCraft's existing `rustfft`
//! primitive and source-free parameter contracts (`SC-LIB-001` through `SC-LIB-018`):
//!
//! - Gender-agnostic fundamental estimation (`60.0–1100.0 Hz`) via YIN cumulative mean
//!   normalized difference function (CMNDF) — catalog labels (`VoiceMale` / `VoiceFemale`)
//!   never clamp valid vocal pitch.
//! - Explicit per-frame states: `Voiced`, `Unvoiced`, `Uncertain`, and `Silence`.
//!   Exact digital silence is distinguished from weak/sub-floor content (`< -80 dBFS`),
//!   preserving measured `rms` without peak-relative gating that could erase quiet vocal tails.
//! - Source-free 24-band Bark/ERB smoothed magnitude spectral envelope (`[-80, 0] dB`) and
//!   4-band harmonic-vs-aperiodic ratio (`0.0..=1.0`). Zero original PCM, zero source phase,
//!   zero sampled attacks, and zero copied residual waveforms ever enter `VoiceTrack`.
//! - Fresh synthesis combining a continuous phase-accumulating band-limited (`< 0.45 * fs`)
//!   harmonic oscillator bank with deterministically seeded overlap-add shaped noise.
//! - Scope boundary: single solo voice only; vocal ensembles/choirs remain explicitly unsupported.

use crate::app_jobs::CancellationToken;
use crate::region_edit::RegionFixAction;
use crate::reperform::{
    CharacterTarget, DryRenderInstructions, EvidenceStatus, FrameEvidence, Note, Performance,
    PitchHypothesis, Shape, SourceCharacterVariant, StraightenMode, VoicingControls,
};
use crate::{valid_rate, Result};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// Current serialization schema version for [`VoiceTrack`].
pub const VOICE_TRACK_VERSION: u32 = 1;
/// Number of Bark/ERB-spaced spectral envelope bands.
pub const VOICE_ENVELOPE_BANDS: usize = 24;
/// Number of broad frequency bands for periodic/aperiodic decomposition.
pub const VOICE_APERIODICITY_BANDS: usize = 4;
/// Default deterministic synthesis seed (strictly independent of source phase).
pub const DEFAULT_VOICE_SEED: u64 = 0x5350_4543_564f_4943;

/// Gender-agnostic solo-voice fundamental bounds (Hz).
pub const SOLO_VOICE_MIN_F0_HZ: f64 = 60.0;
pub const SOLO_VOICE_MAX_F0_HZ: f64 = 1100.0;

/// Deliberate `-80 dBFS` (`1e-4` linear RMS) pitch-reliability & stochastic synthesis floor.
/// Frames with non-zero signal below this floor retain their measured `rms` as `Uncertain`
/// (with `f0_hz: None`) rather than being relabeled as exact digital `Silence`.
pub const VOICE_SYNTHESIS_FLOOR_RMS: f64 = 1.0e-4;

/// 25 edges (Hz) defining 24 Bark/ERB-like spectral envelope bands up to 16 kHz.
pub const VOICE_BAND_EDGES_HZ: [f64; VOICE_ENVELOPE_BANDS + 1] = [
    60.0, 120.0, 180.0, 250.0, 330.0, 420.0, 520.0, 640.0, 780.0, 940.0, 1120.0, 1340.0, 1600.0,
    1900.0, 2250.0, 2650.0, 3150.0, 3750.0, 4450.0, 5300.0, 6300.0, 7500.0, 9000.0, 11000.0,
    16000.0,
];

/// Upper edge (Hz) of the first 3 broad aperiodicity bands (4th band extends to Nyquist).
const APERIODICITY_SPLIT_HZ: [f64; 3] = [1000.0, 3000.0, 6000.0];

/// Explicit per-frame vocal evidence classification (`SC-LIB-006`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceFrameState {
    Voiced,
    Unvoiced,
    Uncertain,
    Silence,
}

/// Source-free parameter frame describing one 10 ms analysis slice of a solo voice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceFrame {
    pub time_s: f32,
    pub state: VoiceFrameState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub f0_hz: Option<f32>,
    pub voicing_confidence: f32,
    pub rms: f32,
    pub spectral_envelope_db: [f32; VOICE_ENVELOPE_BANDS],
    pub aperiodicity: [f32; VOICE_APERIODICITY_BANDS],
}

/// Localized Stage 2 surgical edit directive applied over exact `VoiceTrack` frame bounds.
#[derive(Clone, Debug)]
pub struct VoiceRegionDirective {
    pub start_s: f64,
    pub end_s: f64,
    pub band_bounds: Option<(f64, f64)>,
    pub action: RegionFixAction,
    pub strength: f64,
}

/// Versioned, strictly source-free solo-voice representation (`SC-LIB-004`, Decision D07).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceTrack {
    pub version: u32,
    pub sample_rate: u32,
    pub original_frames: usize,
    pub hop_samples: usize,
    pub seed: u64,
    pub frames: Vec<VoiceFrame>,
}

impl VoiceTrack {
    /// Minimum supported parameter hop (`>= 5 ms`, at least 8 samples) so dense sample-rate
    /// frame grids (`hop_samples == 1`) can never smuggle waveform samples through `VoiceTrack`.
    pub fn min_hop_samples_for_rate(sample_rate: u32) -> usize {
        (sample_rate as usize / 200).max(8)
    }

    /// Maximum supported parameter hop (`<= 50 ms`).
    pub fn max_hop_samples_for_rate(sample_rate: u32) -> usize {
        (sample_rate as usize / 20).max(Self::min_hop_samples_for_rate(sample_rate))
    }

    /// Exact expected frame count including the terminal endpoint frame covering `original_frames`.
    pub fn expected_frame_count(original_frames: usize, hop_samples: usize) -> usize {
        original_frames.div_ceil(hop_samples.max(1)) + 1
    }

    /// Validate that this `VoiceTrack` is well-formed, bounded, finite, and adheres to the
    /// source-free parameter contract before synthesis or persistence.
    pub fn validate_source_free(&self) -> Result<()> {
        if self.version != VOICE_TRACK_VERSION {
            return Err(format!(
                "Unsupported VoiceTrack schema version {} (expected {})",
                self.version, VOICE_TRACK_VERSION
            )
            .into());
        }
        if !valid_rate(self.sample_rate) {
            return Err(format!("Unsupported VoiceTrack sample rate {}", self.sample_rate).into());
        }
        if self.original_frames == 0 || self.original_frames > self.sample_rate as usize * 90 {
            return Err("VoiceTrack original_frames out of bounds (1 sample to 90 s)".into());
        }
        let min_hop = Self::min_hop_samples_for_rate(self.sample_rate);
        let max_hop = Self::max_hop_samples_for_rate(self.sample_rate);
        if !(min_hop..=max_hop).contains(&self.hop_samples) {
            return Err(format!(
                "VoiceTrack hop_samples {} out of supported source-free bounds ({}..={})",
                self.hop_samples, min_hop, max_hop
            )
            .into());
        }
        let expected_frames = Self::expected_frame_count(self.original_frames, self.hop_samples);
        if self.frames.len() != expected_frames {
            return Err(format!(
                "VoiceTrack frame count {} does not match exact hop coverage {} for {} samples",
                self.frames.len(),
                expected_frames,
                self.original_frames
            )
            .into());
        }
        let rate_f64 = f64::from(self.sample_rate);
        let nyquist = rate_f64 * 0.5;
        let grid_tol_s = (0.5 * self.hop_samples as f64 / rate_f64).max(1.5e-3);
        let mut prev_time_s: Option<f32> = None;
        for (idx, fr) in self.frames.iter().enumerate() {
            if !fr.time_s.is_finite() || fr.time_s < 0.0 {
                return Err(format!("VoiceTrack frame {idx} has invalid time_s").into());
            }
            if let Some(prev) = prev_time_s {
                if fr.time_s < prev {
                    return Err(format!(
                        "VoiceTrack frame {idx} has non-monotonic time_s ({} < {})",
                        fr.time_s, prev
                    )
                    .into());
                }
            }
            let expected_center = (idx * self.hop_samples).min(self.original_frames);
            let expected_t = expected_center as f64 / rate_f64;
            if (f64::from(fr.time_s) - expected_t).abs() > grid_tol_s {
                return Err(format!(
                    "VoiceTrack frame {idx} time_s {:.6} diverges from hop grid {:.6}",
                    fr.time_s, expected_t
                )
                .into());
            }
            prev_time_s = Some(fr.time_s);

            if !fr.voicing_confidence.is_finite() || !(0.0..=1.0).contains(&fr.voicing_confidence) {
                return Err(
                    format!("VoiceTrack frame {idx} has invalid voicing_confidence").into(),
                );
            }
            if !fr.rms.is_finite() || !(0.0..=4.0).contains(&fr.rms) {
                return Err(format!("VoiceTrack frame {idx} has invalid rms").into());
            }
            match fr.state {
                VoiceFrameState::Silence => {
                    if fr.f0_hz.is_some() || fr.rms > 1e-6 {
                        return Err(format!(
                            "VoiceTrack silence frame {idx} must have no f0 and zero rms"
                        )
                        .into());
                    }
                }
                VoiceFrameState::Unvoiced => {
                    if fr.f0_hz.is_some() {
                        return Err(format!(
                            "VoiceTrack unvoiced frame {idx} must not carry a pitched f0"
                        )
                        .into());
                    }
                }
                VoiceFrameState::Voiced => {
                    let Some(f0) = fr.f0_hz else {
                        return Err(format!("VoiceTrack voiced frame {idx} missing f0_hz").into());
                    };
                    let max_vocal_f0 = (SOLO_VOICE_MAX_F0_HZ * 1.5).min(nyquist * 0.9);
                    if !f0.is_finite()
                        || f64::from(f0) < SOLO_VOICE_MIN_F0_HZ * 0.8
                        || f64::from(f0) > max_vocal_f0
                    {
                        return Err(
                            format!("VoiceTrack voiced frame {idx} has out-of-range f0").into()
                        );
                    }
                }
                VoiceFrameState::Uncertain => {
                    if let Some(f0) = fr.f0_hz {
                        let max_vocal_f0 = (SOLO_VOICE_MAX_F0_HZ * 1.5).min(nyquist * 0.9);
                        if !f0.is_finite()
                            || f64::from(f0) < SOLO_VOICE_MIN_F0_HZ * 0.8
                            || f64::from(f0) > max_vocal_f0
                        {
                            return Err(format!(
                                "VoiceTrack uncertain frame {idx} has out-of-range f0"
                            )
                            .into());
                        }
                    }
                }
            }
            if fr
                .spectral_envelope_db
                .iter()
                .any(|v| !v.is_finite() || !(-100.0..=6.0).contains(v))
            {
                return Err(
                    format!("VoiceTrack frame {idx} has invalid spectral_envelope_db").into(),
                );
            }
            if fr
                .aperiodicity
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
            {
                return Err(format!("VoiceTrack frame {idx} has invalid aperiodicity").into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
struct VoiceHarmonicDiagnostics {
    explained_fraction: f64,
    harmonic_count: usize,
    odd_harmonic_ratio: f64,
    autocorr: f64,
}

fn splitmix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn seed_unit_phase(seed: u64, key_a: usize, key_b: usize) -> f64 {
    let mix = seed
        ^ (key_a as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (key_b as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let bits = splitmix64(mix) >> 11;
    (bits as f64 / ((1_u64 << 53) as f64)) * TAU
}

fn band_centers_hz() -> [f64; VOICE_ENVELOPE_BANDS] {
    std::array::from_fn(|b| (VOICE_BAND_EDGES_HZ[b] * VOICE_BAND_EDGES_HZ[b + 1]).sqrt())
}

/// Interpolate the 24-band relative dB spectral envelope at an arbitrary frequency `hz`.
fn sample_envelope_linear(env_db: &[f32; VOICE_ENVELOPE_BANDS], hz: f64) -> f64 {
    let centers = band_centers_hz();
    let db = if hz <= centers[0] {
        f64::from(env_db[0])
    } else if hz >= centers[VOICE_ENVELOPE_BANDS - 1] {
        f64::from(env_db[VOICE_ENVELOPE_BANDS - 1])
    } else {
        let mut idx = 0;
        while idx + 1 < VOICE_ENVELOPE_BANDS && centers[idx + 1] < hz {
            idx += 1;
        }
        let log_lo = centers[idx].ln();
        let log_hi = centers[idx + 1].ln();
        let alpha = ((hz.ln() - log_lo) / (log_hi - log_lo).max(1e-9)).clamp(0.0, 1.0);
        f64::from(env_db[idx]) * (1.0 - alpha) + f64::from(env_db[idx + 1]) * alpha
    };
    10.0_f64.powf(db.clamp(-80.0, 0.0) / 20.0)
}

/// Interpolate the 4-band aperiodicity profile at frequency `hz`.
fn sample_aperiodicity(ap: &[f32; VOICE_APERIODICITY_BANDS], hz: f64) -> f64 {
    let anchors = [500.0_f64, 2000.0, 4500.0, 9000.0];
    if hz <= anchors[0] {
        return f64::from(ap[0]).clamp(0.0, 1.0);
    }
    if hz >= anchors[3] {
        return f64::from(ap[3]).clamp(0.0, 1.0);
    }
    for i in 0..3 {
        if hz <= anchors[i + 1] {
            let t = (hz - anchors[i]) / (anchors[i + 1] - anchors[i]);
            return (f64::from(ap[i]) * (1.0 - t) + f64::from(ap[i + 1]) * t).clamp(0.0, 1.0);
        }
    }
    f64::from(ap[3]).clamp(0.0, 1.0)
}

/// Compute the Parseval energy-weighted effective aperiodicity across the 24 Bark envelope bands
/// so high-frequency room/breath aperiodicity in -45 dB bands cannot inflate low-formant vowel noise
/// while unvoiced sibilants/fricatives retain full stochastic energy.
fn effective_energy_aperiodicity(
    env_db: &[f32; VOICE_ENVELOPE_BANDS],
    ap: &[f32; VOICE_APERIODICITY_BANDS],
) -> f64 {
    let centers = band_centers_hz();
    let mut tot_pw = 0.0_f64;
    let mut aper_pw = 0.0_f64;
    for b in 0..VOICE_ENVELOPE_BANDS {
        let bw = (VOICE_BAND_EDGES_HZ[b + 1] - VOICE_BAND_EDGES_HZ[b]).max(1.0);
        let mag = 10.0_f64.powf(f64::from(env_db[b]).clamp(-80.0, 0.0) / 20.0);
        let pw = bw * mag * mag;
        let band_ap = sample_aperiodicity(ap, centers[b]);
        tot_pw += pw;
        aper_pw += pw * band_ap;
    }
    if tot_pw > 1e-24 {
        (aper_pw / tot_pw).clamp(0.0, 1.0)
    } else {
        0.25 * (f64::from(ap[0]) + f64::from(ap[1]) + f64::from(ap[2]) + f64::from(ap[3]))
    }
}

fn aperiodicity_band_index(hz: f64) -> usize {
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

/// First-order high-pass filter at 45 Hz to strip DC/rumble without affecting 60 Hz+ voice F0.
fn highpass_45hz(input: &[f32], rate: u32) -> Vec<f64> {
    let dt = 1.0 / f64::from(rate.max(1));
    let rc = 1.0 / (TAU * 45.0);
    let alpha = rc / (rc + dt);
    let mut out = Vec::with_capacity(input.len());
    let mut prev_x = 0.0_f64;
    let mut prev_y = 0.0_f64;
    for &sample in input {
        let x = if sample.is_finite() {
            f64::from(sample)
        } else {
            0.0
        };
        let raw_y = alpha * (prev_y + x - prev_x);
        let y = if raw_y.is_finite() && raw_y.abs() >= 1.0e-15 {
            raw_y
        } else {
            0.0
        };
        out.push(y);
        prev_x = x;
        prev_y = y;
    }
    out
}

/// Compute normalized lag autocorrelation `r(tau) / sqrt(e0 * e_tau)` at fundamental `f0_hz`.
fn normalized_lag_autocorr(frame: &[f64], rate: u32, f0_hz: f64) -> f64 {
    if f0_hz <= 0.0 || frame.len() < 8 {
        return 0.0;
    }
    let tau = (f64::from(rate) / f0_hz).round() as usize;
    if tau == 0 || tau >= frame.len() {
        return 0.0;
    }
    let n = frame.len() - tau;
    let mut cross = 0.0_f64;
    let mut e0 = 0.0_f64;
    let mut et = 0.0_f64;
    for j in 0..n {
        let a = frame[j];
        let b = frame[j + tau];
        cross += a * b;
        e0 += a * a;
        et += b * b;
    }
    let denom = (e0 * et).sqrt();
    if denom > 1e-18 {
        (cross / denom).clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// Measure actual harmonic peak count, odd-harmonic power ratio, explained harmonic energy
/// fraction, and normalized lag autocorrelation for a pitched voice frame (`A12`).
fn measure_voice_harmonic_diagnostics(
    mags: &[f64],
    bin_hz: f64,
    rate: u32,
    total_energy: f64,
    yin_frame: &[f64],
    f0_hz: f64,
) -> VoiceHarmonicDiagnostics {
    let max_eval_hz = f64::from(rate) * 0.45;
    let max_bin = mags.len().saturating_sub(1);
    let max_mag = mags.iter().skip(1).copied().fold(0.0_f64, f64::max);
    let mut harmonic_count = 0_usize;
    let mut odd_power = 0.0_f64;
    let mut even_power = 0.0_f64;
    let mut covered_power = 0.0_f64;
    let mut side_scratch = Vec::with_capacity(32);

    if max_mag > 1e-12 && f0_hz > 0.0 && bin_hz > 0.0 && max_bin >= 4 {
        for h in 1..=16_usize {
            let target_hz = h as f64 * f0_hz;
            if target_hz >= max_eval_hz {
                break;
            }
            let k_c = (target_hz / bin_hz).round() as usize;
            if k_c == 0 || k_c > max_bin {
                break;
            }
            let lobe_lo = k_c.saturating_sub(2).max(1);
            let lobe_hi = (k_c + 2).min(max_bin);
            let mut peak_mag = 0.0_f64;
            let mut lobe_energy = 0.0_f64;
            for &m in &mags[lobe_lo..=lobe_hi] {
                if m > peak_mag {
                    peak_mag = m;
                }
                lobe_energy += m * m;
            }

            side_scratch.clear();
            let left_lo = k_c.saturating_sub(12).max(1);
            let left_hi = k_c.saturating_sub(3);
            if left_lo < left_hi {
                side_scratch.extend_from_slice(&mags[left_lo..left_hi]);
            }
            let right_lo = (k_c + 4).min(max_bin);
            let right_hi = (k_c + 13).min(max_bin + 1);
            if right_lo < right_hi {
                side_scratch.extend_from_slice(&mags[right_lo..right_hi]);
            }
            let local_floor = if side_scratch.is_empty() {
                max_mag * 1e-3
            } else {
                side_scratch.sort_by(f64::total_cmp);
                side_scratch[side_scratch.len() / 2].max(max_mag * 1e-4)
            };

            if peak_mag >= max_mag * 0.015 && peak_mag > 2.5 * local_floor {
                harmonic_count += 1;
                if h % 2 == 1 {
                    odd_power += lobe_energy;
                } else {
                    even_power += lobe_energy;
                }
                covered_power += lobe_energy;
            }
        }
    }

    let harm_total = odd_power + even_power;
    let odd_harmonic_ratio = if harm_total > 1e-24 {
        (odd_power / harm_total).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let explained_fraction = if total_energy > 1e-24 {
        (covered_power / total_energy).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let autocorr = normalized_lag_autocorr(yin_frame, rate, f0_hz);

    VoiceHarmonicDiagnostics {
        explained_fraction,
        harmonic_count,
        odd_harmonic_ratio,
        autocorr,
    }
}

/// YIN CMNDF pitch estimator over gender-agnostic solo-voice range (`60–1100 Hz`).
/// Returns `(best_f0_hz, min_cmndf)` where lower `min_cmndf` indicates stronger periodicity.
fn yin_estimate(frame: &[f64], rate: u32) -> Option<(f64, f64)> {
    let fs = f64::from(rate);
    let tau_min = (fs / SOLO_VOICE_MAX_F0_HZ).floor().max(2.0) as usize;
    let tau_max = ((fs / SOLO_VOICE_MIN_F0_HZ).ceil() as usize).min(frame.len() / 2);
    if tau_max <= tau_min + 2 {
        return None;
    }
    let w = frame.len() - tau_max;
    if w < 16 {
        return None;
    }

    let mut diff = vec![0.0_f64; tau_max + 1];
    for tau in 1..=tau_max {
        let mut sum = 0.0_f64;
        for j in 0..w {
            let d = frame[j] - frame[j + tau];
            sum += d * d;
        }
        diff[tau] = sum;
    }

    let mut cmndf = vec![1.0_f64; tau_max + 1];
    let mut running_sum = 0.0_f64;
    for tau in 1..=tau_max {
        running_sum += diff[tau];
        cmndf[tau] = if running_sum > 1e-18 {
            diff[tau] * (tau as f64) / running_sum
        } else {
            1.0
        };
    }

    // Standard YIN: pick the first dip below threshold (0.20) to avoid subharmonic octave errors.
    let mut chosen: Option<usize> = None;
    let mut tau = tau_min;
    while tau < tau_max {
        if cmndf[tau] < 0.20 {
            while tau + 1 < tau_max && cmndf[tau + 1] <= cmndf[tau] {
                tau += 1;
            }
            chosen = Some(tau);
            break;
        }
        tau += 1;
    }

    // Fallback to global minimum in [tau_min, tau_max) for uncertain / breathy frames.
    let mut best_tau = chosen.unwrap_or_else(|| {
        let mut min_i = tau_min;
        let mut min_v = cmndf[tau_min];
        for (i, &v) in cmndf.iter().enumerate().take(tau_max).skip(tau_min + 1) {
            if v < min_v {
                min_v = v;
                min_i = i;
            }
        }
        min_i
    });

    // Formant-amplified overtone half-period disambiguation:
    // On open vowels (e.g. soprano `/a/` near C5-D5 where F1 ~ 1000-1100 Hz boosts H2 +12..+18 dB
    // above H1), `tau = T0 / 2` can dip below 0.20 (`0.045..0.185`) while odd harmonics still leave
    // substantial residual compared to the true fundamental period `T0 = 2 * tau` (`cmndf < 0.01`).
    // Never demote an already clean fundamental (`cmndf < 0.038`).
    if cmndf[best_tau] >= 0.038 {
        for mult in [2usize, 3usize] {
            let center = best_tau * mult;
            if center >= tau_max {
                break;
            }
            let lo = center.saturating_sub(mult + 1).max(tau_min + 1);
            let hi = (center + mult + 1).min(tau_max - 1);
            if lo <= hi {
                let mut m_tau = lo;
                let mut m_val = cmndf[lo];
                for (i, &v) in cmndf.iter().enumerate().take(hi + 1).skip(lo + 1) {
                    if v < m_val {
                        m_val = v;
                        m_tau = i;
                    }
                }
                if m_val < 0.06 && m_val < cmndf[best_tau] * 0.25 && m_val + 0.030 < cmndf[best_tau]
                {
                    best_tau = m_tau;
                    break;
                }
            }
        }
    }

    let refined_tau = if best_tau > tau_min && best_tau + 1 < tau_max {
        let a = cmndf[best_tau - 1];
        let b = cmndf[best_tau];
        let c = cmndf[best_tau + 1];
        let denom = a - 2.0 * b + c;
        if denom.abs() > 1e-12 {
            best_tau as f64 + (0.5 * (a - c) / denom).clamp(-0.5, 0.5)
        } else {
            best_tau as f64
        }
    } else {
        best_tau as f64
    };

    let f0 = fs / refined_tau;
    if !(SOLO_VOICE_MIN_F0_HZ * 0.95..=SOLO_VOICE_MAX_F0_HZ * 1.05).contains(&f0) {
        return None;
    }
    let mut best_cmndf = cmndf[best_tau].clamp(0.0, 1.0);

    // Fast-vibrato stationarity refinement: for f0 >= ~200 Hz (`best_tau <= frame.len() / 5`),
    // a 40 ms window spans 8–30 cycles across which expressive vibrato or glides shift lag,
    // artificially inflating 40 ms CMNDF. Re-measure centered ~16 ms CMNDF around `best_tau`
    // when 40 ms CMNDF is borderline (`0.20..0.38`) while keeping 40 ms subharmonic protection.
    if (0.20..0.38).contains(&best_cmndf) && best_tau <= frame.len() / 5 {
        let short_len = ((fs * 0.016).round() as usize)
            .max(best_tau * 3 + 8)
            .min(frame.len());
        let short_max_tau = (best_tau + (best_tau / 6).max(3)).min(short_len / 2);
        if short_max_tau > best_tau && short_len > short_max_tau + 16 {
            let s0 = (frame.len() - short_len) / 2;
            let s_slice = &frame[s0..s0 + short_len];
            let sw = short_len - short_max_tau;
            let mut s_run = 0.0_f64;
            let mut s_min = 1.0_f64;
            let check_lo = best_tau.saturating_sub((best_tau / 8).max(2)).max(tau_min);
            let check_hi = (best_tau + (best_tau / 8).max(2)).min(short_max_tau);
            for t_idx in 1..=check_hi {
                let mut d_sum = 0.0_f64;
                for j in 0..sw {
                    let d = s_slice[j] - s_slice[j + t_idx];
                    d_sum += d * d;
                }
                s_run += d_sum;
                if t_idx >= check_lo && s_run > 1e-18 {
                    let c_val = d_sum * (t_idx as f64) / s_run;
                    if c_val < s_min {
                        s_min = c_val;
                    }
                }
            }
            if s_min < best_cmndf {
                best_cmndf = (0.35 * best_cmndf + 0.65 * s_min).clamp(0.0, 1.0);
            }
        }
    }

    Some((f0, best_cmndf))
}

mod analysis;
pub use self::analysis::{
    analyze_solo_voice, analyze_solo_voice_cancellable, analyze_solo_voice_performance,
    analyze_solo_voice_performance_cancellable, derive_voice_track_for_render,
    derive_voice_track_for_render_with_context,
};

mod synthesis_and_directives;
use self::synthesis_and_directives::apply_voice_straighten_runs;
pub use self::synthesis_and_directives::{
    apply_voice_region_directive, synthesize_solo_voice, synthesize_solo_voice_with_context,
    synthesize_solo_voice_with_instructions, synthesize_solo_voice_with_seed,
    synthesize_solo_voice_with_seed_cancellable,
};

#[cfg(test)]
mod tests;
