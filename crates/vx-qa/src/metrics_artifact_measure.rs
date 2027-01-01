// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Revision-bound artifact measurement and EBU R128 loudness helpers
//! peeled from `crates/vx-qa/src/metrics.rs`.

use super::{
    compute_rendered_pitch_frames, valid_rate, welch, ArtifactMeasurement, LoudnessMeasurement,
    MeasurementValidity, SpectralDistribution, ARTIFACT_MEASUREMENT_VERSION,
};
use crate::Result;

fn finite_opt(v: f64) -> Option<f64> {
    v.is_finite().then_some(v)
}

fn linear_to_dbfs(val: f64) -> Option<f64> {
    if !val.is_finite() || val <= 1e-12 {
        None
    } else {
        finite_opt(20.0 * val.log10())
    }
}

#[cfg(feature = "loudness")]
pub(super) fn compute_ebur128_loudness(
    samples: &[f32],
    channels: u16,
    sample_rate: u32,
    duration_s: f64,
    is_silent: bool,
) -> LoudnessMeasurement {
    const BACKEND: &str = "craft-audio-dsp 0.1.0 (ITU-R BS.1770-4 / EBU R128)";
    if is_silent {
        return LoudnessMeasurement {
            available: true,
            validity: MeasurementValidity::Silent,
            integrated_lufs: None,
            short_term_max_lufs: None,
            loudness_range_lu: None,
            true_peak_dbfs: None,
            backend: BACKEND.to_owned(),
            note: Some("Digital silence (below -70 LUFS EBU R128 absolute gate)".to_owned()),
        };
    }

    if !(1..=64).contains(&channels) || sample_rate < 1_000 {
        return LoudnessMeasurement {
            available: false,
            validity: MeasurementValidity::UnsupportedConfig,
            integrated_lufs: None,
            short_term_max_lufs: None,
            loudness_range_lu: None,
            true_peak_dbfs: None,
            backend: BACKEND.to_owned(),
            note: Some("craft-audio-dsp rejected sample_rate/channel configuration".to_owned()),
        };
    }

    let ch = usize::from(channels);
    let usable_len = (samples.len() / ch) * ch;
    if usable_len == 0 {
        return LoudnessMeasurement {
            available: false,
            validity: MeasurementValidity::UnsupportedConfig,
            integrated_lufs: None,
            short_term_max_lufs: None,
            loudness_range_lu: None,
            true_peak_dbfs: None,
            backend: BACKEND.to_owned(),
            note: Some("Buffer contained no complete audio frames".to_owned()),
        };
    }

    let mut meter = craft_audio_dsp::loudness::LoudnessMeter::new(f64::from(sample_rate), ch);
    meter.process_interleaved(&samples[..usable_len]);
    meter.end_program();

    let tp_db = meter.true_peak_dbtp();
    let true_peak_dbfs = (tp_db.is_finite() && tp_db > -240.0).then_some(tp_db);

    // EBU R128 momentary gating requires at least 400 ms.
    if duration_s < 0.4 {
        return LoudnessMeasurement {
            available: true,
            validity: MeasurementValidity::InsufficientDuration,
            integrated_lufs: None,
            short_term_max_lufs: None,
            loudness_range_lu: None,
            true_peak_dbfs,
            backend: BACKEND.to_owned(),
            note: Some(format!(
                "Duration {:.0} ms is shorter than the 400 ms EBU R128 momentary window; sample/true peak remain valid",
                duration_s * 1000.0
            )),
        };
    }

    let raw_i = meter.integrated();
    let integrated_lufs = (raw_i.is_finite() && raw_i > -120.0).then_some(raw_i);
    let short_term_max_lufs = if duration_s >= 3.0 {
        let st = meter.max_short_term();
        (st.is_finite() && st > -120.0).then_some(st)
    } else {
        None
    };
    let loudness_range_lu = if duration_s >= 3.0 && integrated_lufs.is_some() {
        let lra = meter.loudness_range();
        (lra.is_finite() && lra >= 0.0).then_some(lra)
    } else {
        None
    };

    let (validity, note) = if integrated_lufs.is_some() {
        (MeasurementValidity::Valid, None)
    } else {
        (
            MeasurementValidity::Silent,
            Some("Signal fell below the -70 LUFS EBU R128 absolute gate".to_owned()),
        )
    };

    LoudnessMeasurement {
        available: true,
        validity,
        integrated_lufs,
        short_term_max_lufs,
        loudness_range_lu,
        true_peak_dbfs,
        backend: BACKEND.to_owned(),
        note,
    }
}

#[cfg(not(feature = "loudness"))]
pub(super) fn compute_ebur128_loudness(
    _samples: &[f32],
    _channels: u16,
    _sample_rate: u32,
    _duration_s: f64,
    is_silent: bool,
) -> LoudnessMeasurement {
    LoudnessMeasurement {
        available: false,
        validity: if is_silent {
            MeasurementValidity::Silent
        } else {
            MeasurementValidity::UnsupportedConfig
        },
        integrated_lufs: None,
        short_term_max_lufs: None,
        loudness_range_lu: None,
        true_peak_dbfs: None,
        backend: "unavailable (compile with --features loudness for EBU R128)".to_owned(),
        note: Some(
            "EBU R128 loudness and true-peak require the narrow `loudness` crate feature"
                .to_owned(),
        ),
    }
}

/// Compute observational, revision-bound measurements (sample peak, RMS, crest factor, DC offset,
/// Hann-windowed spectral band distribution, and optional EBU R128 loudness/true peak) for an
/// interleaved mono, stereo, or multichannel (`1..=64`) PCM buffer. Never mutates audio or emits NaN/Inf.
pub fn compute_artifact_measurement(
    artifact_id: u64,
    artifact_sha256: String,
    samples: &[f32],
    channels: u16,
    sample_rate: u32,
) -> Result<ArtifactMeasurement> {
    if !valid_rate(sample_rate) {
        return Err(
            format!("Unsupported sample rate {sample_rate} Hz (expected 8,000–96,000 Hz)").into(),
        );
    }
    if !(1..=64).contains(&channels) {
        return Err(format!("Unsupported channel count {channels} (expected 1..=64)").into());
    }
    if samples.is_empty() || !samples.len().is_multiple_of(usize::from(channels)) {
        return Err("Measurement buffer is empty or not aligned to channel count".into());
    }
    if samples.iter().any(|v| !v.is_finite()) {
        return Err("Measurement buffer contains non-finite (NaN/Inf) samples".into());
    }

    let ch = usize::from(channels);
    let frames = samples.len() / ch;
    let duration_s = frames as f64 / f64::from(sample_rate);

    let mut peak_lin = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut sum_dc = 0.0_f64;
    for &s in samples {
        let v = f64::from(s);
        peak_lin = peak_lin.max(v.abs());
        sum_sq += v * v;
        sum_dc += v;
    }
    let rms_lin = (sum_sq / samples.len() as f64).sqrt();
    let dc_offset = sum_dc / samples.len() as f64;
    let is_silent = peak_lin <= 1e-9 || rms_lin <= 1e-12;

    let sample_peak_dbfs = linear_to_dbfs(peak_lin);
    let rms_dbfs = linear_to_dbfs(rms_lin);
    let crest_factor_db = match (sample_peak_dbfs, rms_dbfs) {
        (Some(p), Some(r)) => finite_opt((p - r).max(0.0)),
        _ => None,
    };

    let spectral = if !is_silent && frames >= 16 {
        let fft_size = frames.min(4096).next_power_of_two().min(frames).max(16);
        let seg = if fft_size > frames {
            (fft_size / 2).max(2)
        } else {
            fft_size
        };
        let psd_pair: Option<(Vec<f64>, Vec<f64>, Option<f64>)> = if channels == 1 {
            welch(samples, sample_rate, seg)
                .ok()
                .map(|(freqs, power)| (freqs, power, None))
        } else {
            let mut ch_bufs: Vec<Vec<f32>> = (0..ch).map(|_| Vec::with_capacity(frames)).collect();
            let inv_ch = 1.0 / (ch as f64);
            let mut mono_sum_sq = 0.0_f64;
            let mut chan_sum_sq = 0.0_f64;
            for frame in samples.chunks_exact(ch) {
                let mut frame_sum = 0.0_f64;
                let mut frame_sq_sum = 0.0_f64;
                for (c, &s) in frame.iter().enumerate() {
                    ch_bufs[c].push(s);
                    let vf = f64::from(s);
                    frame_sum += vf;
                    frame_sq_sum += vf * vf;
                }
                let m = frame_sum * inv_ch;
                mono_sum_sq += m * m;
                chan_sum_sq += frame_sq_sum * inv_ch;
            }
            let mono_fold_db = if chan_sum_sq > 1e-24 {
                let ratio = (mono_sum_sq / chan_sum_sq).sqrt().max(1e-6);
                finite_opt(20.0 * ratio.log10())
            } else {
                None
            };
            let mut freqs_ref: Option<Vec<f64>> = None;
            let mut sum_power: Vec<f64> = Vec::new();
            let mut all_ok = true;
            for ch_buf in &ch_bufs {
                match welch(ch_buf, sample_rate, seg) {
                    Ok((freqs, p)) => {
                        if freqs_ref.is_none() {
                            sum_power = p;
                            freqs_ref = Some(freqs);
                        } else if sum_power.len() == p.len() {
                            for (acc, v) in sum_power.iter_mut().zip(p) {
                                *acc += v;
                            }
                        } else {
                            all_ok = false;
                            break;
                        }
                    }
                    Err(_) => {
                        all_ok = false;
                        break;
                    }
                }
            }
            if all_ok {
                if let Some(freqs) = freqs_ref {
                    for v in &mut sum_power {
                        *v *= inv_ch;
                    }
                    Some((freqs, sum_power, mono_fold_db))
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some((freqs, power, mono_fold_cancellation_db)) = psd_pair {
            let mut low = 0.0_f64;
            let mut mid = 0.0_f64;
            let mut high = 0.0_f64;
            let mut weighted_f = 0.0_f64;
            for (&hz, &p) in freqs.iter().zip(&power).skip(1) {
                if p <= 0.0 || !p.is_finite() {
                    continue;
                }
                if hz < 250.0 {
                    low += p;
                } else if hz < 4000.0 {
                    mid += p;
                } else {
                    high += p;
                }
                weighted_f += hz * p;
            }
            let total = low + mid + high;
            if total > 1e-24 {
                Some(SpectralDistribution {
                    low_pct: 100.0 * low / total,
                    mid_pct: 100.0 * mid / total,
                    high_pct: 100.0 * high / total,
                    centroid_hz: finite_opt(weighted_f / total),
                    fft_size: seg,
                    window: "hann".to_owned(),
                    mono_fold_cancellation_db,
                })
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    let loudness = compute_ebur128_loudness(samples, channels, sample_rate, duration_s, is_silent);
    let pitch_frames = compute_rendered_pitch_frames(samples, channels, sample_rate, is_silent);
    let validity = if is_silent {
        MeasurementValidity::Silent
    } else if duration_s < 0.4 {
        MeasurementValidity::InsufficientDuration
    } else {
        MeasurementValidity::Valid
    };

    Ok(ArtifactMeasurement {
        schema_version: ARTIFACT_MEASUREMENT_VERSION,
        artifact_id,
        artifact_sha256,
        sample_rate,
        channels,
        frames,
        duration_s,
        validity,
        sample_peak_linear: peak_lin,
        sample_peak_dbfs,
        rms_linear: rms_lin,
        rms_dbfs,
        crest_factor_db,
        dc_offset,
        spectral,
        loudness,
        pitch_frames,
    })
}
