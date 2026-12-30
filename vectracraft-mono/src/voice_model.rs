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

fn analyze_solo_voice_inner(
    input: &[f32],
    rate: u32,
    compute_diagnostics: bool,
    cancel: Option<&CancellationToken>,
) -> Result<(VoiceTrack, Vec<Option<VoiceHarmonicDiagnostics>>)> {
    if !valid_rate(rate)
        || input.is_empty()
        || input.len() > rate as usize * 90
        || input.iter().any(|v| !v.is_finite() || v.abs() > 4.0)
    {
        return Err(
            "Invalid solo-voice input audio (expected finite mono 8–96 kHz, <= 90 s)".into(),
        );
    }

    let hp = highpass_45hz(input, rate);
    let hop_samples = (rate as usize / 100).max(VoiceTrack::min_hop_samples_for_rate(rate));
    let target_win = ((f64::from(rate) * 0.042).round() as usize).max(512);
    let fft_len = target_win.next_power_of_two();
    let yin_len = ((f64::from(rate) * 0.040).round() as usize).max(256);

    let hann: Vec<f64> = (0..fft_len)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / fft_len as f64).cos())
        .collect();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(fft_len);
    let mut fft_buf = vec![Complex::new(0.0, 0.0); fft_len];
    let mut mags = vec![0.0_f64; fft_len / 2 + 1];
    let bin_hz = f64::from(rate) / fft_len as f64;

    let frame_count = VoiceTrack::expected_frame_count(input.len(), hop_samples);
    let mut frames = Vec::with_capacity(frame_count);
    let mut diagnostics = if compute_diagnostics {
        Vec::with_capacity(frame_count)
    } else {
        Vec::new()
    };
    let mut yin_scratch = vec![0.0_f64; yin_len];

    for frame_idx in 0..frame_count {
        if frame_idx.is_multiple_of(32) && cancel.is_some_and(CancellationToken::is_cancelled) {
            return Err("Solo-voice analysis cancelled".into());
        }

        let center = (frame_idx * hop_samples).min(input.len());
        let time_s = (center as f64 / f64::from(rate)) as f32;

        // RMS over one 20 ms centered analysis window (responsive to attacks, quiet tails, and silences).
        let rms_half = hop_samples;
        let rms_start = center.saturating_sub(rms_half);
        let rms_end = (center + rms_half).min(hp.len());
        let (hp_rms, raw_rms, raw_exact_zero) = if rms_end > rms_start {
            let len = (rms_end - rms_start) as f64;
            let hp_sq: f64 = hp[rms_start..rms_end].iter().map(|v| v * v).sum();
            let mut raw_sq = 0.0_f64;
            let mut all_zero = true;
            for &s in &input[rms_start..rms_end] {
                if s != 0.0 {
                    all_zero = false;
                    let sf = f64::from(s);
                    raw_sq += sf * sf;
                }
            }
            ((hp_sq / len).sqrt(), (raw_sq / len).sqrt(), all_zero)
        } else {
            (0.0, 0.0, true)
        };

        // Exact digital silence policy (A11):
        // Only classify as `Silence` (`rms: 0.0`) when raw input samples in the window are exact
        // digital zeros and any residual 45 Hz IIR high-pass ringdown has decayed below -120 dBFS (`1e-6`).
        if raw_exact_zero && hp_rms <= 1e-6 {
            frames.push(VoiceFrame {
                time_s,
                state: VoiceFrameState::Silence,
                f0_hz: None,
                voicing_confidence: 0.0,
                rms: 0.0,
                spectral_envelope_db: [-80.0; VOICE_ENVELOPE_BANDS],
                aperiodicity: [1.0; VOICE_APERIODICITY_BANDS],
            });
            if compute_diagnostics {
                diagnostics.push(None);
            }
            continue;
        }

        // Preserve non-zero measured energy even for sub-45 Hz / weak content.
        let rms = if hp_rms > 0.0 { hp_rms } else { raw_rms };

        // Fill centered Hann-windowed FFT buffer.
        let half_fft = fft_len / 2;
        for (i, slot) in fft_buf.iter_mut().enumerate() {
            let s_idx = (center + i).checked_sub(half_fft);
            let sample = s_idx.and_then(|j| hp.get(j)).copied().unwrap_or(0.0);
            *slot = Complex::new(sample * hann[i], 0.0);
        }
        fft.process(&mut fft_buf);
        for (m, c) in mags.iter_mut().zip(&fft_buf) {
            *m = c.norm();
        }

        // 24-band Bark/ERB smoothed log-magnitude spectral envelope (normalized to peak 0 dB).
        let mut band_power = [0.0_f64; VOICE_ENVELOPE_BANDS];
        let mut total_energy = 0.0_f64;
        let mut hf_energy = 0.0_f64;
        for (k, &mag) in mags.iter().enumerate().skip(1) {
            let hz = k as f64 * bin_hz;
            let e = mag * mag;
            total_energy += e;
            if hz >= 2500.0 {
                hf_energy += e;
            }
        }
        let hf_ratio = if total_energy > 1e-24 {
            hf_energy / total_energy
        } else {
            0.0
        };

        let nyquist_hz = f64::from(rate) * 0.5;
        for b in 0..VOICE_ENVELOPE_BANDS {
            let f_lo = VOICE_BAND_EDGES_HZ[b];
            let f_hi = VOICE_BAND_EDGES_HZ[b + 1];
            if f_lo >= nyquist_hz {
                band_power[b] = 0.0;
                continue;
            }
            let clamped_hi = f_hi.min(nyquist_hz);
            let k_lo = ((f_lo / bin_hz).floor() as usize).clamp(1, mags.len() - 1);
            let k_hi = ((clamped_hi / bin_hz).ceil() as usize).clamp(k_lo, mags.len() - 1);
            let mut sum_e = 0.0_f64;
            let mut count = 0_usize;
            for &mag in &mags[k_lo..=k_hi] {
                sum_e += mag * mag;
                count += 1;
            }
            band_power[b] = if count > 0 {
                (sum_e / count as f64).sqrt()
            } else {
                0.0
            };
        }
        let max_band = band_power.iter().copied().fold(1e-20_f64, f64::max);
        let mut raw_db: [f64; VOICE_ENVELOPE_BANDS] = std::array::from_fn(|b| {
            (20.0 * (band_power[b].max(1e-20) / max_band).log10()).clamp(-80.0, 0.0)
        });

        // Sub-floor policy (A11): non-zero frames below the deliberate `-80 dBFS` floor retain
        // their measured `rms` and spectral envelope as `Uncertain` while abstaining from pitch.
        if rms < VOICE_SYNTHESIS_FLOOR_RMS {
            let mut env_db = [0.0_f32; VOICE_ENVELOPE_BANDS];
            for b in 0..VOICE_ENVELOPE_BANDS {
                let prev = raw_db[b.saturating_sub(1)];
                let cur = raw_db[b];
                let next = raw_db[(b + 1).min(VOICE_ENVELOPE_BANDS - 1)];
                env_db[b] = (0.18 * prev + 0.64 * cur + 0.18 * next).clamp(-80.0, 0.0) as f32;
            }
            let env_peak = env_db.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            if env_peak.is_finite() {
                for v in &mut env_db {
                    *v = (*v - env_peak).clamp(-80.0, 0.0);
                }
            }
            frames.push(VoiceFrame {
                time_s,
                state: VoiceFrameState::Uncertain,
                f0_hz: None,
                voicing_confidence: 0.0,
                rms: (rms as f32).max(f32::MIN_POSITIVE),
                spectral_envelope_db: env_db,
                aperiodicity: [0.85, 0.90, 0.95, 0.98],
            });
            if compute_diagnostics {
                diagnostics.push(None);
            }
            continue;
        }

        // Fill centered unwindowed slice for YIN CMNDF.
        let half_yin = yin_len / 2;
        for (i, slot) in yin_scratch.iter_mut().enumerate() {
            let s_idx = (center + i).checked_sub(half_yin);
            *slot = s_idx.and_then(|j| hp.get(j)).copied().unwrap_or(0.0);
        }

        let yin = yin_estimate(&yin_scratch, rate);

        // Bridge inter-harmonic empty Bark bands for high-F0 voices (`f0 >= 165 Hz`) so vibrato
        // does not ride down -30 dB picket-fence valleys between narrow low-frequency Bark bands.
        if let Some((f0_est, cmndf_est)) = yin {
            if cmndf_est < 0.36 && f0_est >= 165.0 {
                let nyq = f64::from(rate) * 0.45;
                let max_h = ((nyq / f0_est).floor() as usize).clamp(1, 64);
                let mut has_harm = [false; VOICE_ENVELOPE_BANDS];
                for h in 1..=max_h {
                    let fh = h as f64 * f0_est;
                    for b in 0..VOICE_ENVELOPE_BANDS {
                        if fh >= VOICE_BAND_EDGES_HZ[b] && fh <= VOICE_BAND_EDGES_HZ[b + 1] {
                            has_harm[b] = true;
                        }
                    }
                }
                let centers = band_centers_hz();
                let orig_raw = raw_db;
                for b in 0..VOICE_ENVELOPE_BANDS {
                    if has_harm[b] || centers[b] > 5500.0 {
                        continue;
                    }
                    let lo_b = (0..b).rev().find(|&k| has_harm[k]);
                    let hi_b = ((b + 1)..VOICE_ENVELOPE_BANDS).find(|&k| has_harm[k]);
                    if let (Some(lb), Some(hb)) = (lo_b, hi_b) {
                        let t = ((centers[b].ln() - centers[lb].ln())
                            / (centers[hb].ln() - centers[lb].ln()).max(1e-9))
                        .clamp(0.0, 1.0);
                        let bridged = orig_raw[lb] * (1.0 - t) + orig_raw[hb] * t;
                        raw_db[b] = raw_db[b].max(bridged);
                    }
                }
            }
        }

        let mut env_db = [0.0_f32; VOICE_ENVELOPE_BANDS];
        for b in 0..VOICE_ENVELOPE_BANDS {
            let prev = raw_db[b.saturating_sub(1)];
            let cur = raw_db[b];
            let next = raw_db[(b + 1).min(VOICE_ENVELOPE_BANDS - 1)];
            env_db[b] = (0.18 * prev + 0.64 * cur + 0.18 * next).clamp(-80.0, 0.0) as f32;
        }
        let env_peak = env_db.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if env_peak.is_finite() {
            for v in &mut env_db {
                *v = (*v - env_peak).clamp(-80.0, 0.0);
            }
        }

        let compute_ap = |f0: f64, cmndf_min: f64| -> [f32; VOICE_APERIODICITY_BANDS] {
            let mut band_tot = [0.0_f64; VOICE_APERIODICITY_BANDS];
            let mut band_aper = [0.0_f64; VOICE_APERIODICITY_BANDS];
            let harm_bw = (f0 * 0.22).max(bin_hz * 1.6);
            for (k, &mag) in mags.iter().enumerate().skip(1) {
                let hz = k as f64 * bin_hz;
                if hz > f64::from(rate) * 0.45 {
                    break;
                }
                let b = aperiodicity_band_index(hz);
                let e = mag * mag;
                band_tot[b] += e;
                let nearest_k = (hz / f0).round().max(1.0);
                let dist = (hz - nearest_k * f0).abs();
                if dist > harm_bw {
                    band_aper[b] += e;
                }
            }
            std::array::from_fn(|b| {
                let spec_ap = if band_tot[b] > 1e-18 {
                    (band_aper[b] / band_tot[b]).clamp(0.0, 1.0)
                } else {
                    (cmndf_min * 0.5).clamp(0.02, 0.40)
                };
                let blended = (0.78 * spec_ap + 0.22 * cmndf_min).clamp(0.01, 0.98);
                blended as f32
            })
        };

        let cand_diag = yin.map(|(f0, _)| {
            measure_voice_harmonic_diagnostics(&mags, bin_hz, rate, total_energy, &yin_scratch, f0)
        });

        let (state, f0_hz, confidence, aperiodicity) = match (yin, cand_diag) {
            (Some((f0, cmndf_min)), _) if cmndf_min < 0.24 && hf_ratio < 0.88 => (
                VoiceFrameState::Voiced,
                Some(f0 as f32),
                (1.0 - cmndf_min).clamp(0.0, 1.0) as f32,
                compute_ap(f0, cmndf_min),
            ),
            // Strong multi-harmonic vocal resonance during breathy/vibrato/chest transitions:
            // require >= 3 resolved harmonics + >= 52% harmonic energy share + positive lag autocorr.
            (Some((f0, cmndf_min)), Some(d))
                if cmndf_min < 0.34
                    && hf_ratio < 0.65
                    && d.harmonic_count >= 3
                    && d.explained_fraction >= 0.52
                    && d.autocorr >= 0.55 =>
            {
                (
                    VoiceFrameState::Voiced,
                    Some(f0 as f32),
                    (1.0 - cmndf_min).clamp(0.55, 1.0) as f32,
                    compute_ap(f0, cmndf_min),
                )
            }
            (Some((f0, cmndf_min)), _) if cmndf_min < 0.38 && hf_ratio < 0.78 => (
                VoiceFrameState::Uncertain,
                Some(f0 as f32),
                (1.0 - cmndf_min).clamp(0.0, 0.65) as f32,
                compute_ap(f0, cmndf_min),
            ),
            _ => (
                VoiceFrameState::Unvoiced,
                None,
                0.0_f32,
                [1.0; VOICE_APERIODICITY_BANDS],
            ),
        };

        if compute_diagnostics {
            diagnostics.push(if f0_hz.is_some() { cand_diag } else { None });
        }

        frames.push(VoiceFrame {
            time_s,
            state,
            f0_hz,
            voicing_confidence: confidence,
            rms: rms as f32,
            spectral_envelope_db: env_db,
            aperiodicity,
        });
    }

    // Bridge isolated 1–2 frame `Uncertain` micro-dips inside contiguous sustained `Voiced` phrases
    // when the `Uncertain` frame already carries a coherent F0 within < 95 cents of both neighbors.
    if frames.len() >= 4 {
        let mut idx = 1;
        while idx + 1 < frames.len() {
            if frames[idx].state == VoiceFrameState::Uncertain && frames[idx].f0_hz.is_some() {
                let end_u = if idx + 2 < frames.len()
                    && frames[idx + 1].state == VoiceFrameState::Uncertain
                    && frames[idx + 1].f0_hz.is_some()
                {
                    idx + 2
                } else {
                    idx + 1
                };
                if end_u < frames.len()
                    && frames[idx - 1].state == VoiceFrameState::Voiced
                    && frames[end_u].state == VoiceFrameState::Voiced
                {
                    if let (Some(l_f0), Some(r_f0)) = (frames[idx - 1].f0_hz, frames[end_u].f0_hz) {
                        let span_c = (1200.0 * (f64::from(r_f0) / f64::from(l_f0)).log2()).abs();
                        let inner_ok = (idx..end_u).all(|k| {
                            f64::from(frames[k].rms) >= VOICE_SYNTHESIS_FLOOR_RMS * 4.0
                                && frames[k].voicing_confidence >= 0.60
                                && frames[k].f0_hz.is_some_and(|u_f0| {
                                    (1200.0 * (f64::from(u_f0) / f64::from(l_f0)).log2()).abs()
                                        < 95.0
                                })
                        });
                        if span_c < 110.0 && inner_ok {
                            for slot in &mut frames[idx..end_u] {
                                slot.state = VoiceFrameState::Voiced;
                            }
                        }
                    }
                }
                idx = end_u;
            } else {
                idx += 1;
            }
        }
    }

    // Demote isolated <= 8-frame (<= 80 ms) ultra-quiet room/breath micro-bursts (> 32 dB below
    // active p90 vocal RMS and < -58.4 dBFS) from `Voiced` to `Uncertain` (`f0_hz: None`),
    // strictly preserving measured `rms` and `spectral_envelope_db` (`A11`, `SC-LIB-006`).
    {
        let mut voiced_rms: Vec<f32> = frames
            .iter()
            .filter(|f| f.state == VoiceFrameState::Voiced)
            .map(|f| f.rms)
            .collect();
        if voiced_rms.len() >= 25 {
            voiced_rms.sort_by(f32::total_cmp);
            let p90_rms = voiced_rms[(voiced_rms.len() * 90) / 100];
            if p90_rms >= 0.015 {
                let micro_island_ceil = (p90_rms * 0.025).min(0.0012);
                let mut idx = 0usize;
                while idx < frames.len() {
                    if frames[idx].state != VoiceFrameState::Voiced {
                        idx += 1;
                        continue;
                    }
                    let start = idx;
                    let mut island_peak = 0.0_f32;
                    while idx < frames.len() && frames[idx].state == VoiceFrameState::Voiced {
                        island_peak = island_peak.max(frames[idx].rms);
                        idx += 1;
                    }
                    if idx - start <= 8 && island_peak < micro_island_ceil {
                        for slot in &mut frames[start..idx] {
                            slot.state = VoiceFrameState::Uncertain;
                            slot.f0_hz = None;
                            slot.voicing_confidence = 0.0;
                        }
                    } else if idx - start > 8 {
                        let edge_ceil = (p90_rms * 0.022).min(0.0018);
                        let mut trim_hi = idx;
                        while trim_hi > start + 6
                            && idx - trim_hi < 6
                            && frames[trim_hi - 1].rms < edge_ceil
                        {
                            trim_hi -= 1;
                            frames[trim_hi].state = VoiceFrameState::Uncertain;
                            frames[trim_hi].f0_hz = None;
                            frames[trim_hi].voicing_confidence = 0.0;
                        }
                        let mut trim_lo = start;
                        while trim_lo + 6 < trim_hi
                            && trim_lo - start < 6
                            && frames[trim_lo].rms < edge_ceil
                        {
                            frames[trim_lo].state = VoiceFrameState::Uncertain;
                            frames[trim_lo].f0_hz = None;
                            frames[trim_lo].voicing_confidence = 0.0;
                            trim_lo += 1;
                        }
                    }
                }
            }
        }
    }

    // 3-frame median pitch stabilizer strictly across contiguous Voiced frames (never invents voicing).
    if frames.len() >= 3 {
        let orig_f0: Vec<Option<f32>> = frames.iter().map(|f| f.f0_hz).collect();
        let half_fft = fft_len / 2;
        let half_yin = yin_len / 2;
        for i in 1..(frames.len() - 1) {
            if frames[i].state == VoiceFrameState::Voiced
                && frames[i - 1].state == VoiceFrameState::Voiced
                && frames[i + 1].state == VoiceFrameState::Voiced
            {
                if let (Some(a), Some(b), Some(c)) = (orig_f0[i - 1], orig_f0[i], orig_f0[i + 1]) {
                    let mut trio = [a, b, c];
                    trio.sort_by(f32::total_cmp);
                    let stabilized = trio[1];
                    frames[i].f0_hz = Some(stabilized);
                    if compute_diagnostics && (stabilized - b).abs() > 1e-4 {
                        let center = (i * hop_samples).min(input.len());
                        for (k, slot) in fft_buf.iter_mut().enumerate() {
                            let s_idx = (center + k).checked_sub(half_fft);
                            let sample = s_idx.and_then(|j| hp.get(j)).copied().unwrap_or(0.0);
                            *slot = Complex::new(sample * hann[k], 0.0);
                        }
                        fft.process(&mut fft_buf);
                        let mut total_e = 0.0_f64;
                        for (k, (m, c_val)) in mags.iter_mut().zip(&fft_buf).enumerate() {
                            let mag = c_val.norm();
                            *m = mag;
                            if k >= 1 {
                                total_e += mag * mag;
                            }
                        }
                        for (k, slot) in yin_scratch.iter_mut().enumerate() {
                            let s_idx = (center + k).checked_sub(half_yin);
                            *slot = s_idx.and_then(|j| hp.get(j)).copied().unwrap_or(0.0);
                        }
                        diagnostics[i] = Some(measure_voice_harmonic_diagnostics(
                            &mags,
                            bin_hz,
                            rate,
                            total_e,
                            &yin_scratch,
                            f64::from(stabilized),
                        ));
                    }
                }
            }
        }
    }

    let track = VoiceTrack {
        version: VOICE_TRACK_VERSION,
        sample_rate: rate,
        original_frames: input.len(),
        hop_samples,
        seed: DEFAULT_VOICE_SEED,
        frames,
    };
    track.validate_source_free()?;
    Ok((track, diagnostics))
}

/// Analyze a mono solo-voice signal into a strictly source-free [`VoiceTrack`].
pub fn analyze_solo_voice(input: &[f32], rate: u32) -> Result<VoiceTrack> {
    analyze_solo_voice_cancellable(input, rate, None)
}

/// Cooperative-cancellable variant of [`analyze_solo_voice`] (`A15`).
pub fn analyze_solo_voice_cancellable(
    input: &[f32],
    rate: u32,
    cancel: Option<&CancellationToken>,
) -> Result<VoiceTrack> {
    let (track, _) = analyze_solo_voice_inner(input, rate, false, cancel)?;
    Ok(track)
}

/// Analyze a mono solo-voice signal into a [`Performance`] carrying both the full source-free
/// [`VoiceTrack`] and coherent note/frame evidence for qualification, region editing, and UI timelines.
pub fn analyze_solo_voice_performance(input: &[f32], rate: u32) -> Result<Performance> {
    analyze_solo_voice_performance_cancellable(input, rate, None)
}

/// Cooperative-cancellable variant of [`analyze_solo_voice_performance`] (`A12`, `A15`).
pub fn analyze_solo_voice_performance_cancellable(
    input: &[f32],
    rate: u32,
    cancel: Option<&CancellationToken>,
) -> Result<Performance> {
    let (track, diagnostics) = analyze_solo_voice_inner(input, rate, true, cancel)?;
    let hop_s = track.hop_samples as f64 / f64::from(track.sample_rate);

    let frame_evidence: Vec<FrameEvidence> = track
        .frames
        .iter()
        .enumerate()
        .map(|(idx, fr)| {
            let status = match fr.state {
                VoiceFrameState::Voiced => EvidenceStatus::Supported,
                VoiceFrameState::Uncertain => EvidenceStatus::Uncertain,
                VoiceFrameState::Unvoiced => EvidenceStatus::OutOfTarget,
                VoiceFrameState::Silence => EvidenceStatus::Silence,
            };
            let diag = diagnostics.get(idx).and_then(|d| *d);
            let hypotheses = match (fr.f0_hz, diag) {
                (Some(hz), Some(d)) => vec![PitchHypothesis {
                    hz: f64::from(hz),
                    score: f64::from(fr.voicing_confidence),
                    explained_fraction: d.explained_fraction,
                    harmonic_count: d.harmonic_count,
                    odd_harmonic_ratio: d.odd_harmonic_ratio,
                    autocorr: d.autocorr,
                    yin_confidence: Some(f64::from(fr.voicing_confidence)),
                }],
                (Some(hz), None) => vec![PitchHypothesis {
                    hz: f64::from(hz),
                    score: f64::from(fr.voicing_confidence),
                    explained_fraction: (1.0 - f64::from(fr.aperiodicity[0])).clamp(0.0, 1.0),
                    harmonic_count: 1,
                    odd_harmonic_ratio: 1.0,
                    autocorr: 0.0,
                    yin_confidence: Some(f64::from(fr.voicing_confidence)),
                }],
                (None, _) => Vec::new(),
            };
            FrameEvidence {
                time_s: f64::from(fr.time_s),
                level_rms: f64::from(fr.rms),
                status,
                selected_hz: if fr.state == VoiceFrameState::Voiced {
                    fr.f0_hz.map(f64::from)
                } else {
                    None
                },
                tonal_fraction: diag
                    .map(|d| d.explained_fraction)
                    .unwrap_or_else(|| (1.0 - f64::from(fr.aperiodicity[0])).clamp(0.0, 1.0)),
                hypotheses,
            }
        })
        .collect();

    // Segment contiguous voiced stretches into coherent `Note` entries for timeline & Stage 2 tools.
    let mut notes = Vec::new();
    let mut i = 0;
    while i < track.frames.len() {
        if track.frames[i].state != VoiceFrameState::Voiced {
            i += 1;
            continue;
        }
        let start_idx = i;
        let mut prev_hz = f64::from(track.frames[i].f0_hz.unwrap_or(220.0));
        i += 1;
        while i < track.frames.len() && track.frames[i].state == VoiceFrameState::Voiced {
            let hz = f64::from(track.frames[i].f0_hz.unwrap_or(prev_hz as f32));
            let cents = (1200.0 * (hz / prev_hz).log2()).abs();
            if cents > 180.0 {
                break;
            }
            prev_hz = hz;
            i += 1;
        }
        let end_idx = i;
        if end_idx - start_idx >= 2 {
            let start_s = f64::from(track.frames[start_idx].time_s);
            let end_s = (f64::from(track.frames[end_idx - 1].time_s) + hop_s)
                .min(track.original_frames as f64 / f64::from(track.sample_rate));
            let hz: Vec<f64> = track.frames[start_idx..end_idx]
                .iter()
                .map(|f| f64::from(f.f0_hz.unwrap_or(220.0)))
                .collect();
            let level_steps: Vec<f64> = track.frames[start_idx..end_idx]
                .iter()
                .map(|f| f64::from(f.rms))
                .collect();
            notes.push(Note {
                string_id: Some(0),
                re_picks: None,
                start: start_s,
                end: end_s,
                hz,
                level_steps,
                _accent: None,
                shape: Shape {
                    mode_weights: BTreeMap::new(),
                    decay_per_second: BTreeMap::new(),
                    unpitched_transient: false,
                },
            });
        }
    }

    Ok(Performance {
        rate: track.sample_rate,
        samples: track.original_frames,
        hop_s,
        notes,
        frame_evidence,
        voice_track: Some(track),
    })
}

/// Derive a synthesis-ready [`VoiceTrack`] by applying non-destructive rendering instructions
/// (per-note `level_scale`) and `VoicingControls.straighten_mode` over exact frame bounds,
/// leaving measured evidence untouched (`A03`, `A04`).
pub fn derive_voice_track_for_render(
    track: &VoiceTrack,
    notes: &[Note],
    voicing: &VoicingControls,
    instructions: Option<&DryRenderInstructions>,
) -> VoiceTrack {
    derive_voice_track_for_render_with_context(track, notes, &[], voicing, instructions)
}

/// Derive a synthesis-ready [`VoiceTrack`] applying `A1` / `Note Consistency` contextual cents shifts
/// (strictly on already-`Voiced` frames, never fabricating pitch on `Uncertain`/`Unvoiced`/`Silence` frames)
/// followed by authoritative [`DryRenderInstructions`] overrides (`target_hz`/`target_midi`, `pitch_offset_cents`,
/// `pitch_center_blend`, `level_scale`, `damping_scale`, `muted`).
pub fn derive_voice_track_for_render_with_context(
    track: &VoiceTrack,
    notes: &[Note],
    contextual_shifts_cents: &[f64],
    voicing: &VoicingControls,
    instructions: Option<&DryRenderInstructions>,
) -> VoiceTrack {
    let mut derived = track.clone();
    if let Some(seed_override) = voicing.render_seed_override {
        derived.seed = seed_override;
    }

    let note_frame_matches = |t: f64, note: &Note, next_note_start: Option<f64>| -> bool {
        let touches_next = next_note_start.is_some_and(|ns| (ns - note.end).abs() <= 1e-3);
        if touches_next {
            t >= note.start - 1e-6 && t < note.end - 1e-6
        } else {
            t >= note.start - 1e-6 && t <= note.end + 1e-6
        }
    };

    let nyquist_guard = (f64::from(derived.sample_rate) * 0.44).max(SOLO_VOICE_MIN_F0_HZ);
    if contextual_shifts_cents
        .iter()
        .any(|c| c.is_finite() && c.abs() >= 1e-6)
    {
        for (note_idx, note) in notes.iter().enumerate() {
            let shift_c = contextual_shifts_cents
                .get(note_idx)
                .copied()
                .unwrap_or(0.0);
            if !shift_c.is_finite() || shift_c.abs() < 1e-6 {
                continue;
            }
            let ratio = 2.0_f64.powf(shift_c / 1200.0);
            let next_start = notes.get(note_idx + 1).map(|n| n.start);
            for fr in &mut derived.frames {
                let t = f64::from(fr.time_s);
                if note_frame_matches(t, note, next_start) && fr.state == VoiceFrameState::Voiced {
                    if let Some(f0) = fr.f0_hz {
                        let shifted = (f64::from(f0) * ratio)
                            .clamp(SOLO_VOICE_MIN_F0_HZ * 0.82, nyquist_guard);
                        fr.f0_hz = Some(shifted as f32);
                    }
                }
            }
        }
    }

    if let Some(instr) = instructions {
        for patch in &instr.note_patches {
            let Some(note) = notes.get(patch.index) else {
                continue;
            };
            let next_start = notes.get(patch.index + 1).map(|n| n.start);
            let span = (note.end - note.start).max(1e-3);

            if patch.muted == Some(true) {
                for fr in &mut derived.frames {
                    let t = f64::from(fr.time_s);
                    if note_frame_matches(t, note, next_start) {
                        fr.rms = 0.0;
                        fr.state = VoiceFrameState::Silence;
                        fr.f0_hz = None;
                        fr.voicing_confidence = 0.0;
                    }
                }
                continue;
            }

            let level_scale = patch
                .level_scale
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.0, 2.0))
                .unwrap_or(1.0);
            let damping_scale = patch
                .damping_scale
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.25, 4.0))
                .unwrap_or(1.0);
            let explicit_target_hz = patch
                .resolved_explicit_target_hz()
                .filter(|v| v.is_finite() && *v > 0.0)
                .map(|v| v.clamp(SOLO_VOICE_MIN_F0_HZ * 0.82, nyquist_guard));
            let center_blend = patch
                .pitch_center_blend
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.0, 1.0))
                .unwrap_or(0.0);
            let offset_cents = patch
                .pitch_offset_cents
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(-2400.0, 2400.0))
                .unwrap_or(0.0);
            let pitch_ratio = 2.0_f64.powf(offset_cents / 1200.0);

            let note_fallback_hz = note.hz.first().copied().unwrap_or(0.0);
            let note_median_f0 = if center_blend > 1e-6 || explicit_target_hz.is_some() {
                let mut voiced_f0s: Vec<f64> = derived
                    .frames
                    .iter()
                    .filter(|fr| {
                        let t = f64::from(fr.time_s);
                        note_frame_matches(t, note, next_start)
                            && fr.state == VoiceFrameState::Voiced
                    })
                    .filter_map(|fr| fr.f0_hz.map(f64::from))
                    .filter(|&hz| hz.is_finite() && hz > 0.0)
                    .collect();
                if voiced_f0s.is_empty() {
                    note_fallback_hz
                } else {
                    voiced_f0s.sort_by(|a, b| a.total_cmp(b));
                    voiced_f0s[voiced_f0s.len() / 2]
                }
            } else {
                note_fallback_hz
            };
            let target_ratio = match explicit_target_hz {
                Some(thz) if note_median_f0 > 0.0 => thz / note_median_f0,
                _ => 1.0,
            };

            for fr in &mut derived.frames {
                let t = f64::from(fr.time_s);
                if !note_frame_matches(t, note, next_start) {
                    continue;
                }
                let frac = ((t - note.start) / span).clamp(0.0, 1.0);
                let damp_env = if (damping_scale - 1.0).abs() > 1e-6 {
                    (1.0 - (damping_scale - 1.0) * 0.28 * frac).clamp(0.18, 1.55)
                } else {
                    1.0
                };
                let eff_scale = level_scale * damp_env;
                if (eff_scale - 1.0).abs() > 1e-6 {
                    let scaled = (f64::from(fr.rms) * eff_scale).clamp(0.0, 3.85) as f32;
                    if scaled <= 1e-7 {
                        fr.rms = 0.0;
                        fr.state = VoiceFrameState::Silence;
                        fr.f0_hz = None;
                        fr.voicing_confidence = 0.0;
                        continue;
                    }
                    fr.rms = scaled;
                }
                if let Some(raw_f0) = fr.f0_hz {
                    let mut hz = f64::from(raw_f0) * target_ratio;
                    let eff_med = note_median_f0 * target_ratio;
                    if center_blend > 1e-6 && eff_med > 0.0 && hz > 0.0 {
                        let dev_cents = 1200.0 * (hz / eff_med).log2().abs();
                        // Preserve wide expressive vocal slides (> 115 cents) while stabilizing wobble.
                        let eff_pull = if dev_cents > 115.0 {
                            center_blend * 0.20
                        } else {
                            center_blend
                        };
                        hz += (eff_med - hz) * eff_pull;
                    }
                    if offset_cents.abs() > 1e-6 {
                        hz *= pitch_ratio;
                    }
                    fr.f0_hz = Some(hz.clamp(SOLO_VOICE_MIN_F0_HZ * 0.82, nyquist_guard) as f32);
                }
            }
        }
    }

    if voicing.straighten_mode != StraightenMode::Off {
        apply_voice_straighten_runs(
            &mut derived.frames,
            voicing.straighten_mode,
            voicing.straighten_preserve_bends,
        );
    }

    derived
}

mod synthesis_and_directives;
use self::synthesis_and_directives::apply_voice_straighten_runs;
pub use self::synthesis_and_directives::{
    apply_voice_region_directive, synthesize_solo_voice, synthesize_solo_voice_with_context,
    synthesize_solo_voice_with_instructions, synthesize_solo_voice_with_seed,
    synthesize_solo_voice_with_seed_cancellable,
};

#[cfg(test)]
mod tests;
