//! SpectraCraft-owned Harmonic-Plus-Stochastic Source-Filter Solo-Voice Model (Decision D07).
//!
//! Independently implemented in native Rust using only SpectraCraft's existing `rustfft`
//! primitive and source-free parameter contracts (`SC-LIB-001` through `SC-LIB-018`):
//!
//! - Gender-agnostic fundamental estimation (`60.0–1100.0 Hz`) via YIN cumulative mean
//!   normalized difference function (CMNDF) — catalog labels (`VoiceMale` / `VoiceFemale`)
//!   never clamp valid vocal pitch.
//! - Explicit per-frame states: `Voiced`, `Unvoiced`, `Uncertain`, and `Silence`.
//! - Source-free 24-band Bark/ERB smoothed magnitude spectral envelope (`[-80, 0] dB`) and
//!   4-band harmonic-vs-aperiodic ratio (`0.0..=1.0`). Zero original PCM, zero source phase,
//!   zero sampled attacks, and zero copied residual waveforms ever enter `VoiceTrack`.
//! - Fresh synthesis combining a continuous phase-accumulating band-limited (`< 0.45 * fs`)
//!   harmonic oscillator bank with deterministically seeded overlap-add shaped noise.
//! - Scope boundary: single solo voice only; vocal ensembles/choirs remain explicitly unsupported.

use crate::reperform::{
    CharacterTarget, EvidenceStatus, FrameEvidence, Note, Performance, PitchHypothesis, Shape,
    SourceCharacterVariant, VoicingControls,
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
        let expected_hop = (self.sample_rate as usize / 100).max(1);
        if self.hop_samples == 0 || self.hop_samples > expected_hop * 4 {
            return Err("VoiceTrack hop_samples out of supported bounds".into());
        }
        let max_frames = self.original_frames.div_ceil(self.hop_samples) + 4;
        if self.frames.is_empty() || self.frames.len() > max_frames.max(8) {
            return Err("VoiceTrack frame count out of bounds".into());
        }
        let nyquist = f64::from(self.sample_rate) * 0.5;
        for (idx, fr) in self.frames.iter().enumerate() {
            if !fr.time_s.is_finite() || fr.time_s < 0.0 {
                return Err(format!("VoiceTrack frame {idx} has invalid time_s").into());
            }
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
                    if !f0.is_finite()
                        || f64::from(f0) < SOLO_VOICE_MIN_F0_HZ * 0.8
                        || f64::from(f0) >= nyquist * 0.9
                    {
                        return Err(
                            format!("VoiceTrack voiced frame {idx} has out-of-range f0").into()
                        );
                    }
                }
                VoiceFrameState::Uncertain => {
                    if let Some(f0) = fr.f0_hz {
                        if !f0.is_finite()
                            || f64::from(f0) < SOLO_VOICE_MIN_F0_HZ * 0.8
                            || f64::from(f0) >= nyquist * 0.9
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
    let dt = 1.0 / f64::from(rate);
    let rc = 1.0 / (TAU * 45.0);
    let alpha = rc / (rc + dt);
    let mut out = Vec::with_capacity(input.len());
    let mut prev_x = 0.0_f64;
    let mut prev_y = 0.0_f64;
    for &sample in input {
        let x = f64::from(sample);
        let y = alpha * (prev_y + x - prev_x);
        out.push(y);
        prev_x = x;
        prev_y = y;
    }
    out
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
    let best_tau = chosen.unwrap_or_else(|| {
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
    Some((f0, cmndf[best_tau].clamp(0.0, 1.0)))
}

/// Analyze a mono solo-voice signal into a strictly source-free [`VoiceTrack`].
pub fn analyze_solo_voice(input: &[f32], rate: u32) -> Result<VoiceTrack> {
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
    let hop_samples = (rate as usize / 100).max(1);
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

    let global_peak = hp.iter().map(|v| v.abs()).fold(0.0_f64, f64::max);
    let silence_rms_thresh = (global_peak * 0.0025).max(1e-4);

    let frame_count = input.len().div_ceil(hop_samples) + 1;
    let mut frames = Vec::with_capacity(frame_count);
    let mut yin_scratch = vec![0.0_f64; yin_len];

    for frame_idx in 0..frame_count {
        let center = (frame_idx * hop_samples).min(input.len());
        let time_s = (center as f64 / f64::from(rate)) as f32;

        // RMS over one 20 ms centered analysis window (responsive to attacks and silences).
        let rms_half = hop_samples;
        let rms_start = center.saturating_sub(rms_half);
        let rms_end = (center + rms_half).min(hp.len());
        let rms = if rms_end > rms_start {
            let sum_sq: f64 = hp[rms_start..rms_end].iter().map(|v| v * v).sum();
            (sum_sq / (rms_end - rms_start) as f64).sqrt()
        } else {
            0.0
        };

        if rms < silence_rms_thresh || global_peak < 1e-4 {
            frames.push(VoiceFrame {
                time_s,
                state: VoiceFrameState::Silence,
                f0_hz: None,
                voicing_confidence: 0.0,
                rms: 0.0,
                spectral_envelope_db: [-80.0; VOICE_ENVELOPE_BANDS],
                aperiodicity: [1.0; VOICE_APERIODICITY_BANDS],
            });
            continue;
        }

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

        for b in 0..VOICE_ENVELOPE_BANDS {
            let f_lo = VOICE_BAND_EDGES_HZ[b];
            let f_hi = VOICE_BAND_EDGES_HZ[b + 1];
            let k_lo = ((f_lo / bin_hz).floor() as usize).clamp(1, mags.len() - 1);
            let k_hi = ((f_hi / bin_hz).ceil() as usize).clamp(k_lo, mags.len() - 1);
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
        let raw_db: [f64; VOICE_ENVELOPE_BANDS] = std::array::from_fn(|b| {
            (20.0 * (band_power[b].max(1e-20) / max_band).log10()).clamp(-80.0, 0.0)
        });
        // Smooth slightly across adjacent Bark bands to capture vocal-tract envelope cleanly.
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

        // Fill centered unwindowed slice for YIN CMNDF.
        let half_yin = yin_len / 2;
        for (i, slot) in yin_scratch.iter_mut().enumerate() {
            let s_idx = (center + i).checked_sub(half_yin);
            *slot = s_idx.and_then(|j| hp.get(j)).copied().unwrap_or(0.0);
        }

        let yin = yin_estimate(&yin_scratch, rate);
        let (state, f0_hz, confidence, aperiodicity) = match yin {
            Some((f0, cmndf_min)) if cmndf_min < 0.22 && hf_ratio < 0.88 => {
                // Estimate 4-band harmonic vs inter-harmonic energy ratio.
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
                let ap: [f32; VOICE_APERIODICITY_BANDS] = std::array::from_fn(|b| {
                    let spec_ap = if band_tot[b] > 1e-18 {
                        (band_aper[b] / band_tot[b]).clamp(0.0, 1.0)
                    } else {
                        (cmndf_min * 0.5).clamp(0.02, 0.40)
                    };
                    // Blend spectral aperiodicity with YIN dip quality; cap clean periodic bands low.
                    let blended = (0.75 * spec_ap + 0.25 * cmndf_min).clamp(0.01, 0.98);
                    blended as f32
                });
                (
                    VoiceFrameState::Voiced,
                    Some(f0 as f32),
                    (1.0 - cmndf_min).clamp(0.0, 1.0) as f32,
                    ap,
                )
            }
            Some((f0, cmndf_min)) if cmndf_min < 0.36 && hf_ratio < 0.78 => (
                VoiceFrameState::Uncertain,
                Some(f0 as f32),
                (1.0 - cmndf_min).clamp(0.0, 0.65) as f32,
                [0.60, 0.72, 0.85, 0.92],
            ),
            _ => (
                VoiceFrameState::Unvoiced,
                None,
                0.0_f32,
                [1.0; VOICE_APERIODICITY_BANDS],
            ),
        };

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

    // 3-frame median pitch stabilizer strictly across contiguous Voiced frames (never invents voicing).
    if frames.len() >= 3 {
        let orig_f0: Vec<Option<f32>> = frames.iter().map(|f| f.f0_hz).collect();
        for i in 1..(frames.len() - 1) {
            if frames[i].state == VoiceFrameState::Voiced
                && frames[i - 1].state == VoiceFrameState::Voiced
                && frames[i + 1].state == VoiceFrameState::Voiced
            {
                if let (Some(a), Some(b), Some(c)) = (orig_f0[i - 1], orig_f0[i], orig_f0[i + 1]) {
                    let mut trio = [a, b, c];
                    trio.sort_by(f32::total_cmp);
                    frames[i].f0_hz = Some(trio[1]);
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
    Ok(track)
}

/// Analyze a mono solo-voice signal into a [`Performance`] carrying both the full source-free
/// [`VoiceTrack`] and coherent note/frame evidence for qualification, region editing, and UI timelines.
pub fn analyze_solo_voice_performance(input: &[f32], rate: u32) -> Result<Performance> {
    let track = analyze_solo_voice(input, rate)?;
    let hop_s = track.hop_samples as f64 / f64::from(track.sample_rate);

    let frame_evidence: Vec<FrameEvidence> = track
        .frames
        .iter()
        .map(|fr| {
            let status = match fr.state {
                VoiceFrameState::Voiced => EvidenceStatus::Supported,
                VoiceFrameState::Uncertain => EvidenceStatus::Uncertain,
                VoiceFrameState::Unvoiced => EvidenceStatus::OutOfTarget,
                VoiceFrameState::Silence => EvidenceStatus::Silence,
            };
            let hypotheses = fr
                .f0_hz
                .map(|hz| {
                    vec![PitchHypothesis {
                        hz: f64::from(hz),
                        score: f64::from(fr.voicing_confidence),
                        explained_fraction: (1.0 - f64::from(fr.aperiodicity[0])).clamp(0.0, 1.0),
                        harmonic_count: 8,
                        odd_harmonic_ratio: 0.5,
                        autocorr: f64::from(fr.voicing_confidence),
                    }]
                })
                .unwrap_or_default();
            FrameEvidence {
                time_s: f64::from(fr.time_s),
                level_rms: f64::from(fr.rms),
                status,
                selected_hz: if fr.state == VoiceFrameState::Voiced {
                    fr.f0_hz.map(f64::from)
                } else {
                    None
                },
                tonal_fraction: (1.0 - f64::from(fr.aperiodicity[0])).clamp(0.0, 1.0),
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

/// Freshly synthesize solo-voice dry audio strictly from `track` and `voicing` controls
/// using `track.seed` (zero original PCM, zero source phase, zero copied residuals).
pub fn synthesize_solo_voice(track: &VoiceTrack, voicing: &VoicingControls) -> Result<Vec<f32>> {
    synthesize_solo_voice_with_seed(track, voicing, track.seed)
}

/// Freshly synthesize solo-voice dry audio strictly from `track`, `voicing`, and an explicit
/// synthesis `seed` (proving source-free seed-dependent stochastic generation and fresh phase).
pub fn synthesize_solo_voice_with_seed(
    track: &VoiceTrack,
    voicing: &VoicingControls,
    seed: u64,
) -> Result<Vec<f32>> {
    track.validate_source_free()?;

    let rate = f64::from(track.sample_rate);
    let nyquist_limit = rate * 0.45;
    let total_samples = track.original_frames;
    let hop = track.hop_samples;

    // Voicing-derived spectral tilt and stochastic breathiness scaling (purely derived rendering).
    let tilt_db_per_oct = match voicing.source_variant {
        SourceCharacterVariant::Bright => 1.6,
        SourceCharacterVariant::Rich => 0.8,
        SourceCharacterVariant::Warm => -1.8,
        SourceCharacterVariant::Basic => -0.9,
        SourceCharacterVariant::Standard => 0.0,
    } + match voicing.character_target {
        CharacterTarget::Digital => 0.5,
        CharacterTarget::Analog => -0.7,
        CharacterTarget::Natural => 0.25,
        CharacterTarget::Keep => 0.0,
    };
    let smooth_hf_db = voicing
        .smooth_hf_override
        .map(|s| -6.0 * s.clamp(0.0, 1.0))
        .unwrap_or(0.0);
    let char_noise_scale = match voicing.character_target {
        CharacterTarget::Digital => 0.65,
        CharacterTarget::Analog => 0.95,
        CharacterTarget::Natural => 1.08,
        CharacterTarget::Keep => 1.0,
    };
    let nr_scale = voicing
        .noise_reduction_override
        .map(|r| (1.0 - r.clamp(0.0, 0.9)).clamp(0.1, 1.0))
        .unwrap_or(1.0);
    let noise_scale = char_noise_scale * nr_scale;

    let tilt_gain = |hz: f64| -> f64 {
        let oct = (hz.max(120.0) / 1000.0).log2();
        let hf_roll = if hz > 4000.0 {
            smooth_hf_db * ((hz - 4000.0) / 8000.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        10.0_f64.powf(((tilt_db_per_oct * oct + hf_roll).clamp(-18.0, 12.0)) / 20.0)
    };

    // 1. Fresh continuous-phase band-limited harmonic oscillator bank.
    let mut harmonic_out = vec![0.0_f64; total_samples];
    const MAX_HARMONICS: usize = 64;
    let harmonic_phase_offsets: [f64; MAX_HARMONICS] =
        std::array::from_fn(|k| seed_unit_phase(seed ^ 0x243f_6a88_85a3_08d3, 0, k + 1));

    let mut f0_phase = seed_unit_phase(seed, 0, 0);
    let mut was_voiced = false;

    for (frame_idx, pair) in track.frames.windows(2).enumerate() {
        let start_s = frame_idx * hop;
        if start_s >= total_samples {
            break;
        }
        let end_s = (start_s + hop).min(total_samples);
        let block_len = end_s - start_s;
        let a = &pair[0];
        let b = &pair[1];

        let a_periodic = matches!(
            a.state,
            VoiceFrameState::Voiced | VoiceFrameState::Uncertain
        ) && a.f0_hz.is_some();
        let b_periodic = matches!(
            b.state,
            VoiceFrameState::Voiced | VoiceFrameState::Uncertain
        ) && b.f0_hz.is_some();

        if !a_periodic && !b_periodic {
            was_voiced = false;
            continue;
        }

        if !was_voiced {
            f0_phase = seed_unit_phase(seed, frame_idx + 1, 0);
            was_voiced = true;
        }

        let f0_a = f64::from(a.f0_hz.or(b.f0_hz).unwrap_or(220.0));
        let f0_b = f64::from(b.f0_hz.or(a.f0_hz).unwrap_or(f0_a as f32));

        let periodic_rms_of = |fr: &VoiceFrame, is_p: bool| -> f64 {
            if !is_p || fr.rms <= 0.0 {
                return 0.0;
            }
            let ap_mean = 0.25
                * (f64::from(fr.aperiodicity[0])
                    + f64::from(fr.aperiodicity[1])
                    + f64::from(fr.aperiodicity[2])
                    + f64::from(fr.aperiodicity[3]));
            let periodic_share = (1.0 - ap_mean).clamp(0.0, 1.0).sqrt();
            let conf_scale = if fr.state == VoiceFrameState::Uncertain {
                0.55 * f64::from(fr.voicing_confidence)
            } else {
                1.0
            };
            f64::from(fr.rms) * periodic_share * conf_scale
        };

        let rms_a = periodic_rms_of(a, a_periodic);
        let rms_b = periodic_rms_of(b, b_periodic);

        // Precompute harmonic amplitude weights at frame endpoints `a` and `b`.
        let compute_harm_amps =
            |fr: &VoiceFrame, f0: f64, target_rms: f64| -> [f64; MAX_HARMONICS] {
                let mut amps = [0.0_f64; MAX_HARMONICS];
                if target_rms <= 0.0 {
                    return amps;
                }
                let mut power_sum = 0.0_f64;
                for (idx, slot) in amps.iter_mut().enumerate() {
                    let k = (idx + 1) as f64;
                    let hz = k * f0;
                    if hz >= nyquist_limit {
                        break;
                    }
                    let env = sample_envelope_linear(&fr.spectral_envelope_db, hz);
                    let ap = sample_aperiodicity(&fr.aperiodicity, hz);
                    // Smooth Nyquist rolloff over top 10% below nyquist_limit to prevent step clicks.
                    let nyq_taper = if hz > nyquist_limit * 0.90 {
                        ((nyquist_limit - hz) / (nyquist_limit * 0.10)).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let amp = env * (1.0 - ap).clamp(0.0, 1.0).sqrt() * tilt_gain(hz) * nyq_taper;
                    *slot = amp;
                    power_sum += 0.5 * amp * amp;
                }
                if power_sum > 1e-20 {
                    let norm = target_rms / power_sum.sqrt();
                    for slot in &mut amps {
                        *slot *= norm;
                    }
                }
                amps
            };

        let amps_a = compute_harm_amps(a, f0_a, rms_a);
        let amps_b = compute_harm_amps(b, f0_b, rms_b);
        let active_harmonics =
            ((nyquist_limit / f0_a.min(f0_b)).floor() as usize).min(MAX_HARMONICS);

        for j in 0..block_len {
            let t = j as f64 / hop as f64;
            // Geometric pitch interpolation feels linear in semitones during glides/vibrato.
            let f0 = f0_a * (f0_b / f0_a).powf(t);
            let mut sample = 0.0_f64;
            for k_idx in 0..active_harmonics {
                let amp = amps_a[k_idx] + (amps_b[k_idx] - amps_a[k_idx]) * t;
                if amp > 1e-9 {
                    let k = (k_idx + 1) as f64;
                    sample += amp * (k * f0_phase + harmonic_phase_offsets[k_idx]).sin();
                }
            }
            harmonic_out[start_s + j] = sample;
            f0_phase = (f0_phase + TAU * f0 / rate) % TAU;
        }
    }

    // 2. Independently generated stochastic (breath + unvoiced consonant) layer via OLA IFFT.
    let ola_n = ((rate * 0.032).round() as usize)
        .max(512)
        .next_power_of_two();
    let ola_hop = ola_n / 4;
    let ifft = FftPlanner::<f64>::new().plan_fft_inverse(ola_n);
    let mut spec_buf = vec![Complex::new(0.0, 0.0); ola_n];
    let mut scratch = vec![Complex::new(0.0, 0.0); ifft.get_inplace_scratch_len()];
    let ola_win: Vec<f64> = (0..ola_n)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / ola_n as f64).cos())
        .collect();
    let bin_hz = rate / ola_n as f64;

    let mut stoch_out = vec![0.0_f64; total_samples];
    let mut stoch_cov = vec![0.0_f64; total_samples];
    let mut frame_time = vec![0.0_f64; ola_n];

    let ola_frames = total_samples.div_ceil(ola_hop) + 1;
    for ola_idx in 0..ola_frames {
        let center = ola_idx * ola_hop;
        let f_pos = center as f64 / hop as f64;
        let idx0 = (f_pos.floor() as usize).min(track.frames.len() - 1);
        let idx1 = (idx0 + 1).min(track.frames.len() - 1);
        let alpha = (f_pos - idx0 as f64).clamp(0.0, 1.0);
        let fa = &track.frames[idx0];
        let fb = &track.frames[idx1];

        let rms_interp = f64::from(fa.rms) * (1.0 - alpha) + f64::from(fb.rms) * alpha;
        if rms_interp <= 1e-6 {
            continue;
        }

        let mut env_interp = [0.0_f32; VOICE_ENVELOPE_BANDS];
        for b in 0..VOICE_ENVELOPE_BANDS {
            env_interp[b] = (f64::from(fa.spectral_envelope_db[b]) * (1.0 - alpha)
                + f64::from(fb.spectral_envelope_db[b]) * alpha) as f32;
        }
        let mut ap_interp = [0.0_f32; VOICE_APERIODICITY_BANDS];
        for b in 0..VOICE_APERIODICITY_BANDS {
            ap_interp[b] = (f64::from(fa.aperiodicity[b]) * (1.0 - alpha)
                + f64::from(fb.aperiodicity[b]) * alpha) as f32;
        }

        let ap_mean = 0.25
            * (f64::from(ap_interp[0])
                + f64::from(ap_interp[1])
                + f64::from(ap_interp[2])
                + f64::from(ap_interp[3]));
        let target_stoch_rms = rms_interp * ap_mean.clamp(0.0, 1.0).sqrt() * noise_scale;
        if target_stoch_rms <= 1e-6 {
            continue;
        }

        spec_buf.fill(Complex::new(0.0, 0.0));
        for k in 1..(ola_n / 2) {
            let hz = k as f64 * bin_hz;
            if hz < 60.0 || hz >= nyquist_limit {
                continue;
            }
            let env = sample_envelope_linear(&env_interp, hz);
            let ap = sample_aperiodicity(&ap_interp, hz);
            let mag = env * ap.sqrt() * tilt_gain(hz);
            // Fresh uncorrelated phase per OLA frame and bin from deterministic seed.
            let phase = seed_unit_phase(seed ^ 0xa076_1d64_78bd_642f, ola_idx + 1, k);
            let c = Complex::from_polar(mag, phase);
            spec_buf[k] = c;
            spec_buf[ola_n - k] = c.conj();
        }
        ifft.process_with_scratch(&mut spec_buf, &mut scratch);

        // Normalize this OLA frame's synthesized noise RMS to `target_stoch_rms`.
        let mut sq_sum = 0.0_f64;
        for (dst, c) in frame_time.iter_mut().zip(&spec_buf) {
            let v = c.re / ola_n as f64;
            *dst = v;
            sq_sum += v * v;
        }
        let raw_rms = (sq_sum / ola_n as f64).sqrt();
        if raw_rms <= 1e-18 {
            continue;
        }
        let gain = target_stoch_rms / raw_rms;

        let half_ola = ola_n / 2;
        for (k, &v) in frame_time.iter().enumerate() {
            if let Some(j) = (center + k)
                .checked_sub(half_ola)
                .filter(|&j| j < total_samples)
            {
                let w = ola_win[k];
                stoch_out[j] += v * gain * w;
                stoch_cov[j] += w * w;
            }
        }
    }

    // Combine harmonic and stochastic layers with exact COLA normalization and silence preservation.
    let mut out = Vec::with_capacity(total_samples);
    for i in 0..total_samples {
        let stoch = if stoch_cov[i] > 1e-9 {
            stoch_out[i] / stoch_cov[i].sqrt()
        } else {
            0.0
        };
        let combined = harmonic_out[i] + stoch;
        let sample = if combined.is_finite() {
            combined.clamp(-2.0, 2.0) as f32
        } else {
            0.0
        };
        out.push(sample);
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_vowel(
        rate: u32,
        dur_s: f64,
        f0_hz: f64,
        vibrato_hz: f64,
        vibrato_cents: f64,
    ) -> Vec<f32> {
        let n = (f64::from(rate) * dur_s).round() as usize;
        let mut out = vec![0.0_f32; n];
        let mut phase = 0.0_f64;
        for (i, slot) in out.iter_mut().enumerate() {
            let t = i as f64 / f64::from(rate);
            let env = (t / 0.025).min(1.0) * ((dur_s - t) / 0.035).clamp(0.0, 1.0);
            let inst_f0 = if vibrato_hz > 0.0 {
                f0_hz * 2.0_f64.powf((vibrato_cents * (TAU * vibrato_hz * t).sin()) / 1200.0)
            } else {
                f0_hz
            };
            phase = (phase + TAU * inst_f0 / f64::from(rate)) % TAU;
            let val = 0.26
                * env
                * (phase.sin()
                    + 0.45 * (2.0 * phase).sin()
                    + 0.25 * (3.0 * phase).sin()
                    + 0.12 * (4.0 * phase).sin());
            *slot = val as f32;
        }
        out
    }

    #[test]
    fn voice_model_tracks_gender_agnostic_low_and_high_registers_and_roundtrips_source_free() {
        let rate = 48_000;
        for target_f0 in [95.0_f64, 520.0_f64] {
            let sig = make_vowel(rate, 0.9, target_f0, 0.0, 0.0);
            let track = analyze_solo_voice(&sig, rate).expect("analyze_solo_voice");
            track
                .validate_source_free()
                .expect("valid source-free track");

            let voiced_f0s: Vec<f64> = track
                .frames
                .iter()
                .filter(|f| f.state == VoiceFrameState::Voiced)
                .filter_map(|f| f.f0_hz.map(f64::from))
                .collect();
            assert!(
                voiced_f0s.len() >= 60,
                "expected voiced frames for {target_f0} Hz, got {}",
                voiced_f0s.len()
            );
            let mut sorted = voiced_f0s.clone();
            sorted.sort_by(f64::total_cmp);
            let med = sorted[sorted.len() / 2];
            let cents_err = (1200.0 * (med / target_f0).log2()).abs();
            assert!(
                cents_err < 20.0,
                "expected median F0 near {target_f0} Hz, got {med:.2} Hz ({cents_err:.1} cents)"
            );

            // Serialize, drop original signal, deserialize, synthesize fresh audio.
            let json = serde_json::to_string(&track).expect("serialize VoiceTrack");
            drop(sig);
            let loaded: VoiceTrack = serde_json::from_str(&json).expect("deserialize VoiceTrack");
            let dry_a = synthesize_solo_voice(&loaded, &VoicingControls::default()).unwrap();
            let dry_b = synthesize_solo_voice(&loaded, &VoicingControls::default()).unwrap();
            let dry_c = synthesize_solo_voice_with_seed(
                &loaded,
                &VoicingControls::default(),
                DEFAULT_VOICE_SEED ^ 0x1234,
            )
            .unwrap();
            assert_eq!(dry_a.len(), loaded.original_frames);
            assert_eq!(
                dry_a, dry_b,
                "deterministic repeat render must match bit-for-bit"
            );
            assert_ne!(
                dry_a, dry_c,
                "distinct seed must produce distinct fresh phase/noise"
            );
            assert!(dry_a.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn voice_model_handles_unvoiced_fricatives_vibrato_and_silence_honestly() {
        let rate = 48_000;
        let silence = vec![0.0_f32; rate as usize / 2];
        let silent_track = analyze_solo_voice(&silence, rate).unwrap();
        assert!(silent_track
            .frames
            .iter()
            .all(|f| f.state == VoiceFrameState::Silence && f.f0_hz.is_none()));
        let silent_out = synthesize_solo_voice(&silent_track, &VoicingControls::default()).unwrap();
        assert!(silent_out.iter().all(|&v| v == 0.0));

        // Build voiced vibrato vowel -> unvoiced high-frequency fricative ('s') -> silence.
        let mut combined = make_vowel(rate, 0.6, 260.0, 5.5, 45.0);
        let mut rng = 0x91e1_0da5_c79e_7b1d_u64;
        let mut prev = 0.0_f64;
        for _ in 0..(rate as usize / 3) {
            rng = splitmix64(rng);
            let white = ((rng >> 11) as f64 / ((1_u64 << 53) as f64)) * 2.0 - 1.0;
            // High-pass difference emphasizes 4–12 kHz fricative band.
            let hp = 0.16 * (white - prev);
            prev = white;
            combined.push(hp as f32);
        }
        combined.extend(std::iter::repeat_n(0.0_f32, rate as usize / 4));

        let track = analyze_solo_voice(&combined, rate).unwrap();
        let voiced_count = track
            .frames
            .iter()
            .filter(|f| f.state == VoiceFrameState::Voiced)
            .count();
        let unvoiced_count = track
            .frames
            .iter()
            .filter(|f| f.state == VoiceFrameState::Unvoiced)
            .count();
        let silence_count = track
            .frames
            .iter()
            .filter(|f| f.state == VoiceFrameState::Silence)
            .count();
        assert!(
            voiced_count >= 40,
            "expected voiced frames, got {voiced_count}"
        );
        assert!(
            unvoiced_count >= 20,
            "expected unvoiced fricative frames, got {unvoiced_count}"
        );
        assert!(
            silence_count >= 15,
            "expected trailing silence frames, got {silence_count}"
        );

        let rendered = synthesize_solo_voice(&track, &VoicingControls::default()).unwrap();
        assert_eq!(rendered.len(), combined.len());
        let fric_start = (0.65 * f64::from(rate)) as usize;
        let fric_end = (0.88 * f64::from(rate)) as usize;
        let fric_rms = (rendered[fric_start..fric_end]
            .iter()
            .map(|&v| f64::from(v) * f64::from(v))
            .sum::<f64>()
            / (fric_end - fric_start) as f64)
            .sqrt();
        assert!(
            fric_rms > 0.015,
            "expected synthesized unvoiced fricative energy, got rms={fric_rms:.5}"
        );
        let tail_start = combined.len() - (rate as usize / 8);
        let tail_peak = rendered[tail_start..]
            .iter()
            .map(|v| v.abs())
            .fold(0.0_f32, f32::max);
        assert!(
            tail_peak < 1e-4,
            "expected trailing silence to remain silent, got peak={tail_peak}"
        );
    }

    #[test]
    fn voice_track_validation_rejects_unsupported_version_and_malformed_data() {
        let mut track = analyze_solo_voice(&vec![0.0_f32; 4800], 48_000).unwrap();
        track.version = 99;
        assert!(track.validate_source_free().is_err());

        let mut track2 = analyze_solo_voice(&vec![0.0_f32; 4800], 48_000).unwrap();
        track2.frames[0].f0_hz = Some(440.0); // silence frame must not carry f0
        assert!(track2.validate_source_free().is_err());
    }
}
