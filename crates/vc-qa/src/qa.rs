// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Pure Rust engineering measurements, WAV I/O helpers, atomic file writers,
//! deterministic reference fixtures, and bounded SVG spectrogram rendering.
//! These engineering measurements do not certify perceived quality.

use crate::Result;
use rustfft::{num_complex::Complex, FftPlanner};
use serde::Serialize;
use std::path::Path;

/// Crash-safe atomic file write via `craft_atomic::atomic_write`, creating parent directories.
pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    match craft_atomic::atomic_write(path, bytes) {
        Ok(()) => Ok(()),
        Err(err) if craft_atomic::written_but_not_flushed(&err) => Ok(()),
        Err(err) => Err(err.into()),
    }
}

/// Crash-safe exclusive-create file write via `craft_atomic::write_new`
/// (fails with `AlreadyExists` if the target file already exists).
pub fn atomic_write_new_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    match craft_atomic::write_new(path, bytes) {
        Ok(()) => Ok(()),
        Err(err) if craft_atomic::written_but_not_flushed(&err) => Ok(()),
        Err(err) => Err(err.into()),
    }
}

/// Validate WAV channel count, sample rate (8–96 kHz), bit depth, and maximum duration,
/// returning a bounded upfront frame-capacity hint (<= 10 s of frames).
pub fn validate_wav_spec(
    spec: hound::WavSpec,
    duration_frames: u32,
    max_seconds: u32,
    allow_stereo: bool,
) -> Result<usize> {
    let channel_ok = if allow_stereo {
        (1..=2).contains(&spec.channels)
    } else {
        spec.channels == 1
    };
    if !channel_ok || !crate::valid_rate(spec.sample_rate) {
        return Err(if allow_stereo {
            "Expected a mono or stereo WAV at 8–96 kHz".into()
        } else {
            "Expected mono WAV at 8–96 kHz".into()
        });
    }
    let bits_ok = match spec.sample_format {
        hound::SampleFormat::Float => spec.bits_per_sample == 32,
        hound::SampleFormat::Int => matches!(spec.bits_per_sample, 8 | 16 | 24 | 32),
    };
    if !bits_ok {
        return Err(format!(
            "Unsupported WAV sample format ({:?}, {}-bit)",
            spec.sample_format, spec.bits_per_sample
        )
        .into());
    }
    let max_frames = u64::from(spec.sample_rate) * u64::from(max_seconds);
    if u64::from(duration_frames) > max_frames {
        return Err(format!("WAV exceeds maximum duration of {max_seconds} seconds").into());
    }
    // Cap upfront allocation to <= 10 seconds of frames so a truncated/crafted header cannot force huge RAM allocation before EOF.
    let cap_frames = u64::from(duration_frames).min(u64::from(spec.sample_rate) * 10);
    Ok(cap_frames as usize)
}

#[derive(Serialize)]
pub struct StereoMetrics {
    pub frames: usize,
    pub sample_peak_dbfs: Option<f64>,
    pub lr_normalized_dot: Option<f64>,
    pub mono_vs_pooled_channel_power_db: Option<f64>,
}

pub fn stereo(x: &[f32]) -> Result<StereoMetrics> {
    if x.is_empty() || !x.len().is_multiple_of(2) || x.iter().any(|v| !v.is_finite()) {
        return Err("Expected finite interleaved stereo".into());
    }
    let (mut l, mut r, mut cross, mut mono, mut peak) = (0., 0., 0., 0., 0_f64);
    for pair in x.as_chunks::<2>().0 {
        let (a, b) = (pair[0] as f64, pair[1] as f64);
        l += a * a;
        r += b * b;
        cross += a * b;
        mono += ((a + b) * 0.5).powi(2);
        peak = peak.max(a.abs()).max(b.abs());
    }
    Ok(StereoMetrics {
        frames: x.len() / 2,
        sample_peak_dbfs: (peak > 0.).then(|| 20. * peak.log10()),
        lr_normalized_dot: (l * r > 0.).then(|| cross / (l * r).sqrt()),
        mono_vs_pooled_channel_power_db: (mono > 0. && l + r > 0.)
            .then(|| 10. * (2. * mono / (l + r)).log10()),
    })
}

pub fn pre_onset_ratio(x: &[f32], onset: usize, pre: usize, attack: usize) -> Result<Option<f64>> {
    if onset < pre
        || attack == 0
        || pre == 0
        || onset.checked_add(attack).is_none_or(|n| n > x.len())
        || x.iter().any(|v| !v.is_finite())
    {
        return Err("Invalid onset window".into());
    }
    let energy = |v: &[f32]| v.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    let (a, b) = (
        energy(&x[onset - pre..onset]),
        energy(&x[onset..onset + attack]),
    );
    Ok((a > 0. && b > 0.).then(|| 10. * (a / b).log10()))
}

#[derive(Debug, Serialize)]
pub struct ImpulseMetrics {
    pub direct_to_reflected_db: Option<f64>,
    pub first_reflection_ms: Option<f64>,
}

pub fn impulse(h: &[f32], rate: u32) -> Result<ImpulseMetrics> {
    if h.is_empty() || rate == 0 || h.iter().any(|v| !v.is_finite()) {
        return Err("Invalid impulse response".into());
    }
    let energy = h[1..].iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    Ok(ImpulseMetrics {
        direct_to_reflected_db: (energy > 0. && h[0] != 0.)
            .then(|| 10. * ((h[0] as f64).powi(2) / energy).log10()),
        first_reflection_ms: h[1..]
            .iter()
            .position(|v| *v != 0.)
            .map(|i| (i + 1) as f64 * 1000. / rate as f64),
    })
}

pub fn read_audio(path: &Path) -> Result<(hound::WavSpec, Vec<f32>)> {
    let mut w = hound::WavReader::open(path)?;
    let s = w.spec();
    let initial_cap = validate_wav_spec(s, w.duration(), 600, true)?;
    let mut x = Vec::with_capacity(initial_cap.saturating_mul(s.channels as usize));
    match s.sample_format {
        hound::SampleFormat::Float => {
            for sample in w.samples::<f32>() {
                x.push(sample?);
            }
        }
        hound::SampleFormat::Int => {
            let scale = 2_f32.powi(i32::from(s.bits_per_sample) - 1);
            for sample in w.samples::<i32>() {
                x.push(sample? as f32 / scale);
            }
        }
    }
    if x.is_empty() || x.len() % s.channels as usize != 0 || x.iter().any(|v| !v.is_finite()) {
        return Err("Invalid audio samples".into());
    }
    Ok((s, x))
}

pub fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    atomic_write_new_bytes(path, bytes)
}

pub fn write_wav_new_i16(rate: u32, samples: &[i16], path: &Path) -> Result<()> {
    if !crate::valid_rate(rate) || samples.is_empty() {
        return Err("Invalid i16 WAV samples or sample rate".into());
    }
    let mut buf = Vec::with_capacity(samples.len().saturating_mul(2).saturating_add(64));
    {
        let mut w = hound::WavWriter::new(
            std::io::Cursor::new(&mut buf),
            hound::WavSpec {
                channels: 1,
                sample_rate: rate,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        for &s in samples {
            w.write_sample(s)?;
        }
        w.finalize()?;
    }
    write_new(path, &buf)
}

pub fn write_float_wav_unscaled(rate: u32, samples: &[f32], path: &Path) -> Result<()> {
    if !crate::valid_rate(rate) || samples.is_empty() || samples.iter().any(|v| !v.is_finite()) {
        return Err("Invalid float WAV samples".into());
    }
    let mut buf = Vec::with_capacity(samples.len() * 4 + 64);
    {
        let mut w = hound::WavWriter::new(
            std::io::Cursor::new(&mut buf),
            hound::WavSpec {
                channels: 1,
                sample_rate: rate,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            },
        )?;
        for &s in samples {
            w.write_sample(s)?;
        }
        w.finalize()?;
    }
    write_new(path, &buf)
}

pub fn signal_stats(samples: &[f32]) -> (f64, Option<f64>, Option<f64>) {
    let mut peak = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for &v in samples {
        if v.is_finite() {
            let x = f64::from(v).abs();
            if x > peak {
                peak = x;
            }
            sum_sq += x * x;
        }
    }
    let rms = if samples.is_empty() || !sum_sq.is_finite() {
        0.0
    } else {
        (sum_sq / samples.len() as f64).sqrt()
    };
    let peak_dbfs = (peak > 0.0 && peak.is_finite()).then(|| 20.0 * peak.log10());
    let rms_dbfs = (rms > 0.0 && rms.is_finite()).then(|| 20.0 * rms.log10());
    (peak, peak_dbfs, rms_dbfs)
}

pub fn six_note() -> (Vec<i16>, serde_json::Value) {
    let fs = 48000;
    let mut out = vec![0i16; 4 * fs];
    let mut notes = Vec::new();
    for (i, (midi, velocity)) in [60, 62, 64, 65, 67, 69]
        .into_iter()
        .zip([0.50, 0.75, 0.62, 0.90, 0.67, 0.80])
        .enumerate()
    {
        let start = fs / 4 + i * fs / 2;
        let duration = (fs as f64 * if i < 5 { 0.42 } else { 1.10 }) as usize;
        let hz = 440. * 2_f64.powf((midi as f64 - 69.) / 12.);
        notes.push(serde_json::json!({"midi":midi,"frequency_hz":hz,"onset_frame":start,"relative_strength":velocity}));
        for n in 0..duration {
            let t = n as f64 / fs as f64;
            let env =
                1_f64.min(n as f64 / 160.).min((duration - n) as f64 / 480.) * (-5. * t).exp();
            let partials = [0.64, 0.21, 0.10, 0.05]
                .into_iter()
                .enumerate()
                .map(|(k, a)| {
                    let k = (k + 1) as f64;
                    a * (std::f64::consts::TAU * hz * k * (1. + 0.00015 * k * k) * t).sin()
                        * (-k * t).exp()
                })
                .sum::<f64>();
            out[start + n] = (24000. * velocity * env * partials).round_ties_even() as i16;
        }
    }
    let meta = serde_json::json!({"sample_rate":fs,"channels":1,"frames":out.len(),"peak_pcm":out.iter().map(|v|v.abs()).max(),"notes":notes});
    (out, meta)
}

/// A bounded spectrogram with one fixed amplitude scale (-104 to -29 dBFS).
/// Rust produces SVG directly; no plotting interpreter or browser code is used.
pub fn spectrogram_svg(x: &[f32], rate: u32) -> Result<String> {
    if !(8000..=96000).contains(&rate) || x.is_empty() || x.iter().any(|v| !v.is_finite()) {
        return Err("Invalid spectrogram input".into());
    }
    let n = 1024;
    let columns = x.len().div_ceil(128).min(800);
    let rows = 128;
    let fft = FftPlanner::new().plan_fft_forward(n);
    let win: Vec<_> = (0..n)
        .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos())
        .collect();
    let sum: f64 = win.iter().sum();
    let max_hz = 8000_f64.min(rate as f64 / 2.);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"960\" height=\"440\" viewBox=\"0 0 960 440\"><title>Mono spectrogram</title><rect width=\"960\" height=\"440\" fill=\"#101522\"/><g fill=\"#ffffff\" font-family=\"sans-serif\" font-size=\"16\"><text x=\"60\" y=\"28\">Spectrogram · fixed scale −104 to −29 dBFS</text><text x=\"60\" y=\"420\">0 to {:.3} seconds · 0 to {:.0} Hz (bottom to top)</text></g>",
        x.len() as f64 / rate as f64,
        max_hz
    );
    for col in 0..columns {
        let center = ((col as u128).saturating_mul(x.len() as u128) / (columns as u128)) as usize;
        let mut buf: Vec<_> = (0..n)
            .map(|i| {
                Complex::new(
                    (center + i)
                        .checked_sub(n / 2)
                        .and_then(|j| x.get(j))
                        .copied()
                        .unwrap_or(0.) as f64
                        * win[i],
                    0.,
                )
            })
            .collect();
        fft.process(&mut buf);
        for row in 0..rows {
            let lo = ((row as f64 / rows as f64 * max_hz * n as f64 / rate as f64).floor()
                as usize)
                .min(n / 2);
            let hi = (((row + 1) as f64 / rows as f64 * max_hz * n as f64 / rate as f64).ceil()
                as usize)
                .min(n / 2)
                .max(lo);
            let amp = (lo..=hi)
                .map(|k| {
                    let gain = if k == 0 || k == n / 2 { 1.0 } else { 2.0 };
                    gain * buf[k].norm() / sum
                })
                .fold(0., f64::max);
            let u = ((20. * amp.max(1e-12).log10() + 104.) / 75.).clamp(0., 1.);
            let (r, g, b) = (
                (12. + 243. * u) as u8,
                (15. + 220. * u * u) as u8,
                (26. + 143. * u) as u8,
            );
            svg.push_str(&format!(
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"2.7\" fill=\"#{r:02x}{g:02x}{b:02x}\"/>",
                60. + col as f64 * 840. / columns as f64,
                48. + (rows - 1 - row) as f64 * 2.65,
                840. / columns as f64 + 0.01
            ));
        }
    }
    svg.push_str("</svg>");
    Ok(svg)
}

pub fn continuation_score(
    reference: &[f32],
    generated: &[f32],
    rate: u32,
) -> Result<serde_json::Value> {
    if !(8_000..=384_000).contains(&rate)
        || reference.len() != generated.len()
        || reference.len() < 512
        || reference.iter().chain(generated).any(|v| !v.is_finite())
    {
        return Err("Invalid continuation score".into());
    }
    let target_n = ((512_u64 * u64::from(rate)).div_ceil(48_000) as usize)
        .next_power_of_two()
        .max(512);
    let max_pow2 = 1_usize << (usize::BITS - 1 - reference.len().leading_zeros());
    let n_fft = target_n.min(max_pow2).max(512);
    let hop = (n_fft / 4).max(128);
    let window: Vec<_> = (0..n_fft)
        .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n_fft as f64).cos())
        .collect();
    let (mut band_error, mut band_power) = (0., 0.);
    let (mut full_error, mut full_power) = (0., 0.);
    for start in (0..=reference.len() - n_fft).step_by(hop) {
        let spectrum = |x: &[f32]| {
            crate::dsp::spectrum(
                &x[start..start + n_fft]
                    .iter()
                    .map(|v| *v as f64)
                    .collect::<Vec<_>>(),
                &window,
                n_fft,
            )
        };
        let a = spectrum(reference);
        let b = spectrum(generated);
        for k in 0..a.len() {
            let hz = k as f64 * rate as f64 / n_fft as f64;
            let err_k = (a[k] - b[k]).powi(2);
            let pow_k = a[k] * a[k];
            full_error += err_k;
            full_power += pow_k;
            if (125. ..=12000.).contains(&hz) {
                band_error += err_k;
                band_power += pow_k;
            }
        }
    }
    let (error, power) = if band_power > 1.0e-20 || full_power <= 1.0e-24 {
        (band_error, band_power)
    } else {
        (full_error, full_power)
    };
    let energy = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    Ok(serde_json::json!({
        "magnitude_error_relative_to_silence_db": 10. * (error.max(1e-24) / power.max(1e-24)).log10(),
        "level_delta_db": 10. * (energy(generated).max(1e-24) / energy(reference).max(1e-24)).log10()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planted_pre_echo_is_gain_invariant() {
        let mut x = vec![0.; 96000];
        for i in 0..480 {
            let v = (std::f64::consts::TAU * 3000. * i as f64 / 48000.).sin() as f32;
            x[48000 + i] = v;
            x[47040 + i] = v * 0.1;
        }
        let a = pre_onset_ratio(&x, 48000, 960, 480).unwrap().unwrap();
        assert!((a + 20.).abs() < 1e-6);
        for v in &mut x {
            *v *= 0.5;
        }
        assert!((pre_onset_ratio(&x, 48000, 960, 480).unwrap().unwrap() - a).abs() < 1e-10);
        x[..48000].fill(0.);
        assert_eq!(pre_onset_ratio(&x, 48000, 960, 480).unwrap(), None);
    }

    #[test]
    fn stereo_and_silence_have_explicit_undefined_metrics() {
        let m = stereo(&[1., -1., -1., 1.]).unwrap();
        assert_eq!(m.lr_normalized_dot, Some(-1.));
        assert_eq!(m.mono_vs_pooled_channel_power_db, None);
        let s = stereo(&[0.; 8]).unwrap();
        assert_eq!(s.sample_peak_dbfs, None);
        assert!(serde_json::to_string(&s).is_ok());
        assert!(stereo(&[f32::NAN, 0.]).is_err());
    }

    #[test]
    fn known_ir_level_and_delay_are_independent() {
        for delay in [960, 1920] {
            for db in [0., 12.] {
                let mut h = vec![0.; 24000];
                h[0] = 1.;
                h[delay] = 10_f32.powf(-db / 20.);
                for g in [0.1, 0.7, 1.] {
                    let v: Vec<_> = h.iter().map(|v| v * g).collect();
                    let m = impulse(&v, 48000).unwrap();
                    assert!((m.direct_to_reflected_db.unwrap() - db as f64).abs() < 1e-5);
                    assert_eq!(m.first_reflection_ms, Some(delay as f64 / 48.));
                }
            }
        }
        assert_eq!(
            impulse(&[1., 0.], 48000).unwrap().direct_to_reflected_db,
            None
        );
    }

    #[test]
    fn electrical_response_matches_analytic_control() {
        let mut h = vec![Complex::new(0_f64, 0.); 8];
        h[0].re = 0.75;
        h[1].re = 0.25;
        FftPlanner::new().plan_fft_forward(8).process(&mut h);
        for k in [0, 1, 2, 4] {
            let expected = (0.75_f64.powi(2)
                + 0.25_f64.powi(2)
                + 2. * 0.75 * 0.25 * (std::f64::consts::TAU * k as f64 / 8.).cos())
            .sqrt();
            assert!((h[k].norm() - expected).abs() < 1e-12);
        }
    }

    #[test]
    fn fixture_matches_original_recipe_and_silence_bounds() {
        let (x, m) = six_note();
        assert_eq!(x.len(), 192000);
        assert!(x[..12000].iter().all(|v| *v == 0));
        assert!(x[184800..].iter().all(|v| *v == 0));
        assert_eq!(m["notes"].as_array().unwrap().len(), 6);
        assert_eq!(six_note().0, x);
    }

    #[test]
    fn continuation_score_rejects_zero_rate_and_non_finite_samples() {
        let ok = vec![0.1_f32; 512];
        assert!(continuation_score(&ok, &ok, 0).is_err());
        let mut bad = ok.clone();
        bad[10] = f32::NAN;
        assert!(continuation_score(&bad, &ok, 44_100).is_err());
        assert!(continuation_score(&ok, &bad, 44_100).is_err());
        assert!(continuation_score(&ok, &ok, 44_100).is_ok());
    }

    #[test]
    fn adversarial_qa_rejects_invalid_rates_and_empty_wav_writes() {
        let ok = vec![0.1_f32; 512];
        assert!(continuation_score(&ok, &vec![0.5_f32; 512], u32::MAX).is_err());
        assert!(continuation_score(&ok, &ok, 1_000).is_err());

        let tmp =
            std::env::temp_dir().join(format!("vc-qa-adversarial-wav-{}.wav", std::process::id()));
        let _ = std::fs::remove_file(&tmp);
        assert!(write_wav_new_i16(0, &[100_i16], &tmp).is_err());
        assert!(write_wav_new_i16(48_000, &[], &tmp).is_err());
        assert!(
            !tmp.exists(),
            "rejected WAV write must not leave file on disk"
        );
    }

    #[test]
    fn spectrogram_dc_scaling_and_continuation_score_384khz_sub125hz_bass() {
        // 1. Constant DC = 0.01 (-40 dBFS) vs interior sine of amplitude 0.01 (-40 dBFS) must match bottom-row fill
        let dc_pcm = vec![0.01_f32; 4096];
        let svg_dc = spectrogram_svg(&dc_pcm, 48_000).expect("dc spectrogram");
        let sine_pcm: Vec<f32> = (0..4096)
            .map(|i| (0.01 * (std::f64::consts::TAU * 93.75 * i as f64 / 48_000.0).sin()) as f32)
            .collect();
        let svg_sine = spectrogram_svg(&sine_pcm, 48_000).expect("sine spectrogram");
        // At -40 dBFS, u = (-40 + 104) / 75 = 64 / 75 = 0.85333 -> r = (12 + 243 * 0.85333) as u8 = 219 (0xdb)
        // With the old 2x DC bug (-33.98 dBFS), u = 0.9336 -> r = 238 (0xee)
        assert!(
            svg_dc.contains("fill=\"#db") && svg_sine.contains("fill=\"#db"),
            "DC bin must use 1x single-sided scaling matching -40 dBFS sine peak"
        );

        // 2. At 384 kHz, 220 Hz low-mid and 80 Hz bass mismatch must be accurately scored instead of hitting 0.0 floor
        let rate_hi = 384_000_u32;
        let bass_80hz_ref: Vec<f32> = (0..8192)
            .map(|i| (0.25 * (std::f64::consts::TAU * 80.0 * i as f64 / 384_000.0).sin()) as f32)
            .collect();
        let bass_half: Vec<f32> = bass_80hz_ref.iter().map(|&v| 0.5 * v).collect();
        let score = continuation_score(&bass_80hz_ref, &bass_half, rate_hi).unwrap();
        let err_db = score["magnitude_error_relative_to_silence_db"]
            .as_f64()
            .unwrap();
        // |a - 0.5*a|^2 / |a|^2 = 0.25 -> -6.0206 dB
        assert!(
            (err_db - (-6.0206)).abs() < 0.25,
            "80 Hz bass 0.5x amplitude at 384 kHz must report ~-6.02 dB error, got {err_db:.3} dB"
        );
    }
}
