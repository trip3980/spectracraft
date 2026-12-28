// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
pub mod app_jobs;
pub mod app_session;
pub mod baseline_repeatability;
#[cfg(feature = "bench")]
pub mod bench;
pub mod capture;
pub mod cue_passes;
pub mod daw_bridge;
pub mod edge;
pub mod figures;
pub mod gap;
pub mod harmonic;
pub mod layers;
pub use app_session::VectorRegionPin;
pub use vc_codec;
pub use vc_codec::full_song_band_splicer;
pub use vc_core::{attack_guard, continuation, digest, dsp};
pub use vc_instruments::{
    acoustic_math, acoustics_physics, book_priors, reference_profiles, rosetta_204_signature_bank,
    shape_profile, studio_catalog, PerformanceCuesView,
};
#[cfg(feature = "multi-codec")]
pub use vc_instruments::{codec_and_library_autodiscovery, non_destructive_batch_mirror};
pub use vc_qa::{research_diagnostics, vector_audit};
pub use vc_reperform::ingest_router::intent_body_lift as ingest_intent_body_lift;
pub use vc_reperform::{
    equal_depth_canvas, four_layer_triangulation, ingest_router,
    real_recording_acoustic_guard_and_healer, region_edit, rosetta_swatches, rosetta_v2_contract,
    scvec_v2_engine, soft_track_rerecorder, string_state, vector_bezier,
};
pub mod masked;
pub mod measured_harmonics;
pub mod metrics;
pub mod migration;
pub mod pipeline;
pub mod platform;
pub mod plugin_host;
pub mod preflight;
pub mod qa;
pub mod reperform;
pub mod report_export;
#[cfg(feature = "bench")]
pub mod room_bench;
pub mod session_ledger;
pub mod settings_store;
pub mod source_qualification;
pub mod technical_report;
pub mod translation_layer;
pub mod update_manager;
pub mod visualization;
pub mod voice_model;
pub mod workspace;
use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};
use std::{f64::consts::TAU, path::Path};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const MAX_SECONDS: usize = 30;
const MAX_TRACKS: usize = 20;
const VERSION: u32 = 1;
const TEXTURE_EDGES: [f32; 9] = [
    500., 800., 1250., 2000., 3150., 5000., 8000., 12500., 20000.,
];
type TextureFrame = [f32; TEXTURE_EDGES.len() - 1];
fn band(hz: f32) -> Option<usize> {
    TEXTURE_EDGES
        .windows(2)
        .position(|x| x[0] <= hz && hz < x[1])
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Partial {
    hz: f32,
    amplitude: f32,
}
type Frame = [Partial; MAX_TRACKS];
const OFF: Partial = Partial {
    hz: 0.,
    amplitude: 0.,
};
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    version: u32,
    sample_rate: u32,
    frames: usize,
    hop: usize,
    partials: Vec<Frame>,
    #[serde(default)]
    texture: Vec<TextureFrame>,
}

fn valid_rate(rate: u32) -> bool {
    (8_000..=96_000).contains(&rate)
}

/// Validate a WAV header before decoding and return a safe capped initial `Vec` capacity
/// so crafted headers with huge declared durations or invalid bit depths cannot overflow or OOM.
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
    if !channel_ok || !valid_rate(spec.sample_rate) {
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

pub fn load_wav(path: &Path) -> Result<(u32, Vec<f32>)> {
    let mut wav = hound::WavReader::open(path)?;
    let s = wav.spec();
    let initial_cap = validate_wav_spec(s, wav.duration(), MAX_SECONDS as u32, false)?;
    let max_frames = (s.sample_rate as usize).saturating_mul(MAX_SECONDS);
    let mut x = Vec::with_capacity(initial_cap.min(max_frames));
    match s.sample_format {
        hound::SampleFormat::Float => {
            for sample in wav.samples::<f32>() {
                if x.len() >= max_frames {
                    return Err(
                        format!("WAV exceeds maximum duration of {MAX_SECONDS} seconds").into(),
                    );
                }
                x.push(sample?);
            }
        }
        hound::SampleFormat::Int => {
            let scale = 2_f32.powi(i32::from(s.bits_per_sample) - 1);
            for sample in wav.samples::<i32>() {
                if x.len() >= max_frames {
                    return Err(
                        format!("WAV exceeds maximum duration of {MAX_SECONDS} seconds").into(),
                    );
                }
                x.push(sample? as f32 / scale);
            }
        }
    }
    if x.is_empty() || x.iter().any(|v| !v.is_finite() || v.abs() > 4.) {
        return Err("Invalid or unsupported mono audio".into());
    }
    Ok((s.sample_rate, x))
}

pub fn analyze_wav(path: &Path) -> Result<Model> {
    let (rate, x) = load_wav(path)?;
    analyze(&x, rate)
}

pub fn analyze(x: &[f32], rate: u32) -> Result<Model> {
    analyze_with_texture(x, rate, false)
}

pub fn analyze_with_texture(x: &[f32], rate: u32, include_texture: bool) -> Result<Model> {
    if !valid_rate(rate)
        || x.is_empty()
        || x.len() > rate as usize * MAX_SECONDS
        || x.iter().any(|x| !x.is_finite() || x.abs() > 4.)
    {
        return Err("Invalid or unsupported mono audio".into());
    }
    let hop = rate as usize / 200;
    let n = (rate as usize / 24).next_power_of_two();
    let win: Vec<_> = (0..n)
        .map(|i| (0.5 - 0.5 * (TAU * i as f64 / n as f64).cos()) as f32)
        .collect();
    let window_sum: f32 = win.iter().sum();
    let stream_fft = FftPlanner::new().plan_fft_forward(n);
    let mut buf = vec![Complex::<f32>::new(0., 0.); n];
    let mut mags = vec![0_f32; n / 2 + 1];
    let mut last = [OFF; MAX_TRACKS];
    let mut frames = Vec::new();
    let mut texture = Vec::new();
    for center in (0..=x.len().div_ceil(hop)).map(|i| i * hop) {
        for (i, z) in buf.iter_mut().enumerate() {
            let idx = (center + i).checked_sub(n / 2);
            *z = Complex::new(
                idx.and_then(|j| x.get(j)).copied().unwrap_or(0.) * win[i],
                0.,
            );
        }
        stream_fft.process(&mut buf);
        for (m, z) in mags.iter_mut().zip(&buf) {
            *m = z.norm();
        }
        let strongest = mags[1..].iter().copied().fold(0_f32, f32::max);
        let floor = (strongest * 0.007).max(window_sum * 0.00004);
        let mut peaks = Vec::new();
        let mut quiet_peaks = Vec::new();
        let bin_hz = rate as f32 / n as f32;
        for k in 1..mags.len() - 1 {
            let m = mags[k];
            if m < (0.6 * floor).max(window_sum * 0.00004) || m <= mags[k - 1] || m < mags[k + 1] {
                continue;
            }
            let a = mags[k - 1].max(1e-20).ln();
            let b = m.ln();
            let c = mags[k + 1].max(1e-20).ln();
            let offset = (0.5 * (a - c) / (a - 2. * b + c).min(-1e-8)).clamp(-0.5, 0.5);
            let hz = (k as f32 + offset) * bin_hz;
            if !(35. ..=12_000.).contains(&hz) {
                continue;
            }
            let parabolic_mag = (b - 0.25 * (a - c) * offset).exp();
            let clamped_mag = if parabolic_mag.is_finite() {
                parabolic_mag.min(2.0 * m)
            } else {
                m
            };
            let amp = (2. * clamped_mag / window_sum).clamp(0.0, 20.0);
            let partial = Partial { hz, amplitude: amp };
            if m >= floor {
                peaks.push(partial);
            } else {
                quiet_peaks.push(partial);
            }
        }
        peaks.sort_unstable_by(|a, b| b.amplitude.total_cmp(&a.amplitude));
        peaks.truncate(MAX_TRACKS);
        let mut pairs = Vec::new();
        for (slot, old) in last.iter().enumerate().filter(|(_, p)| p.hz > 0.) {
            for (i, p) in peaks.iter().enumerate() {
                let d = (old.hz - p.hz).abs();
                if d <= (0.8 * bin_hz).max(old.hz * 0.018).min(70.) {
                    pairs.push((d, slot, i));
                }
            }
        }
        pairs.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut next = [OFF; MAX_TRACKS];
        let mut used = [false; MAX_TRACKS];
        for (_, slot, i) in pairs {
            if next[slot].hz == 0. && !used[i] {
                next[slot] = peaks[i];
                used[i] = true;
            }
        }
        for (_, p) in peaks.into_iter().enumerate().filter(|(i, _)| !used[*i]) {
            if let Some(slot) = (0..MAX_TRACKS).find(|&s| last[s].hz == 0. && next[s].hz == 0.) {
                next[slot] = p;
            }
        }
        // Keep the original selection and birth behavior. Only a preexisting
        // unmatched oscillator may use an observed quieter local peak.
        let mut continuations = Vec::new();
        for (slot, old) in last
            .iter()
            .enumerate()
            .filter(|(s, p)| p.hz > 0. && next[*s].hz == 0.)
        {
            for (i, p) in quiet_peaks.iter().enumerate() {
                let d = (old.hz - p.hz).abs();
                if d <= (0.8 * bin_hz).max(old.hz * 0.018).min(70.) {
                    continuations.push((d, slot, i));
                }
            }
        }
        continuations.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut used_quiet = vec![false; quiet_peaks.len()];
        for (_, slot, i) in continuations {
            if next[slot].hz == 0. && !used_quiet[i] {
                next[slot] = quiet_peaks[i];
                used_quiet[i] = true;
            }
        }
        if include_texture {
            let mut bins: [Vec<f32>; TEXTURE_EDGES.len() - 1] = std::array::from_fn(|_| Vec::new());
            for (k, &amp) in mags.iter().enumerate().take(n / 2).skip(1) {
                let Some(b) = band(k as f32 * bin_hz) else {
                    continue;
                };
                if next
                    .iter()
                    .any(|p| p.hz > 0. && (p.hz - k as f32 * bin_hz).abs() < 3.0 * bin_hz)
                {
                    continue;
                }
                bins[b].push(amp * amp);
            }
            let mut broad = [0.; TEXTURE_EDGES.len() - 1];
            for (b, v) in bins.iter_mut().enumerate() {
                if v.len() < 5 {
                    continue;
                }
                v.sort_unstable_by(f32::total_cmp);
                let plateau = v[(v.len() * 3) / 4];
                // Limit the effect of missed narrow tonal peaks. This layer is
                // synthesized noise, not copied residual PCM or source phase.
                broad[b] =
                    (v.iter().map(|power| power.min(plateau)).sum::<f32>() / v.len() as f32).sqrt();
            }
            texture.push(broad);
        }
        frames.push(next);
        last = next;
    }
    Ok(Model {
        version: VERSION,
        sample_rate: rate,
        frames: x.len(),
        hop,
        partials: frames,
        texture,
    })
}

fn initial_phase(seed: u64, frame: usize, slot: usize) -> f64 {
    let mut z =
        seed.wrapping_add(((frame * MAX_TRACKS + slot) as u64).wrapping_mul(0x9e3779b97f4a7c15));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((z ^ (z >> 31)) >> 11) as f64 / ((1u64 << 53) as f64) * TAU
}

pub(crate) fn validate_model(model: &Model) -> Result<()> {
    let rate = model.sample_rate;
    if model.version != VERSION
        || !valid_rate(rate)
        || model.hop != rate as usize / 200
        || model.frames == 0
        || model.frames > rate as usize * MAX_SECONDS
        || model.partials.len() != model.frames.div_ceil(model.hop) + 1
        || model.partials.iter().flatten().any(|p| {
            !p.hz.is_finite()
                || !p.amplitude.is_finite()
                || p.hz < 0.
                || p.hz >= rate as f32 / 2.
                || !(0. ..=20.).contains(&p.amplitude)
                || (p.hz == 0. && p.amplitude != 0.)
        })
    {
        return Err("Invalid feature model".into());
    }
    if !model.texture.is_empty()
        && (model.texture.len() != model.partials.len()
            || model
                .texture
                .iter()
                .flatten()
                .any(|v| !v.is_finite() || !(0. ..=32768.).contains(v)))
    {
        return Err("Invalid texture model".into());
    }
    Ok(())
}

pub fn synthesize(model: &Model, seed: u64) -> Result<Vec<f32>> {
    validate_model(model)?;
    let rate = model.sample_rate;
    let mut phase = [0.0; MAX_TRACKS];
    let mut y = vec![0.; model.frames];
    for (i, (block, pair)) in y
        .chunks_mut(model.hop)
        .zip(model.partials.windows(2))
        .enumerate()
    {
        for s in 0..MAX_TRACKS {
            let (a, b) = (pair[0][s], pair[1][s]);
            if a.hz == 0. && b.hz == 0. {
                continue;
            }
            if i == 0 || a.hz == 0. {
                phase[s] = initial_phase(seed, i, s);
            }
            let start = if a.hz == 0. { b.hz } else { a.hz };
            let end = if b.hz == 0. { a.hz } else { b.hz };
            for (j, v) in block.iter_mut().enumerate() {
                let t = j as f32 / model.hop as f32;
                let hz = start + (end - start) * t;
                let amp = a.amplitude + (b.amplitude - a.amplitude) * t;
                *v += amp * phase[s].sin() as f32;
                phase[s] = (phase[s] + TAU * hz as f64 / rate as f64) % TAU;
            }
        }
    }
    if !model.texture.is_empty() {
        add_texture(&mut y, model, seed);
    } else {
        for v in &mut y {
            if !v.is_finite() || v.abs() < f32::MIN_POSITIVE {
                *v = 0.0;
            }
        }
    }
    Ok(y)
}

fn add_texture(y: &mut [f32], m: &Model, seed: u64) {
    let rate = m.sample_rate as usize;
    let n = (rate / 24).next_power_of_two();
    let hop = n / 4;
    let fft = FftPlanner::new().plan_fft_inverse(n);
    let mut f = vec![Complex::<f32>::default(); n];
    let mut scratch = vec![Complex::<f32>::default(); fft.get_inplace_scratch_len()];
    let window: Vec<f32> = (0..n)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())
        .collect();
    let gain = 1.0 / (n as f32 * (3.0_f32 / 8.0).sqrt());
    let bands: Vec<_> = (0..n / 2)
        .map(|i| band(i as f32 * rate as f32 / n as f32))
        .collect();
    let mut noise = vec![0.; y.len()];
    let mut coverage = vec![0.; y.len()];
    for (frame, center) in (0..=y.len().div_ceil(hop)).map(|i| (i, i * hop)) {
        let i = center / m.hop;
        let Some(a) = m.texture.get(i) else {
            break;
        };
        let b = m.texture.get(i + 1).unwrap_or(a);
        let t = (center % m.hop) as f32 / m.hop as f32;
        f.fill(Complex::<f32>::default());
        for k in 1..n / 2 {
            let Some(j) = bands[k] else {
                continue;
            };
            let amp = a[j] + (b[j] - a[j]) * t;
            // Separate deterministic, uncorrelated random phases per block and bin.
            let p =
                initial_phase(seed ^ 0xa0761d6478bd642f, frame * (n / MAX_TRACKS + 1), k) as f32;
            f[k] = Complex::from_polar(amp, p);
            f[n - k] = f[k].conj();
        }
        fft.process_with_scratch(&mut f, &mut scratch);
        for (k, v) in f.iter().enumerate() {
            if let Some(j) = (center + k).checked_sub(n / 2).filter(|j| *j < y.len()) {
                noise[j] += v.re * window[k] * gain;
                coverage[j] += window[k] * window[k];
            }
        }
    }
    for i in 0..y.len() {
        if coverage[i] > 0.0 {
            let next = y[i] + noise[i] / coverage[i].sqrt();
            y[i] = if next.is_finite() && next.abs() >= f32::MIN_POSITIVE {
                next
            } else {
                0.0
            };
        } else if !y[i].is_finite() || y[i].abs() < f32::MIN_POSITIVE {
            y[i] = 0.0;
        }
    }
}

pub fn render_wav(model: &Model, seed: u64, path: &Path) -> Result<f32> {
    let y = synthesize(model, seed)?;
    write_wav(model.sample_rate, &y, path)
}

static WAV_TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn write_wav_atomic_no_overwrite(rate: u32, y: &[f32], gain: f32, path: &Path) -> Result<f32> {
    if !valid_rate(rate) || y.is_empty() || !gain.is_finite() || y.iter().any(|v| !v.is_finite()) {
        return Err("Invalid output signal".into());
    }
    if path.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "Destination WAV already exists",
        )
        .into());
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("export.wav");
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = WAV_TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{stem}.tmp-{pid}-{nanos}-{seq}"));

    let write_res: Result<()> = (|| {
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        let mut out = hound::WavWriter::new(
            std::io::BufWriter::new(file),
            hound::WavSpec {
                channels: 1,
                sample_rate: rate,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            },
        )?;
        for &x in y {
            out.write_sample(x * gain)?;
        }
        out.finalize()?;
        // Sync temp file before publishing so interrupted writes never leave a partial WAV.
        let sync_file = std::fs::File::open(&tmp_path)?;
        let _ = sync_file.sync_all();
        // Atomic no-overwrite publish via hard_link (fails cleanly with AlreadyExists if raced).
        match std::fs::hard_link(&tmp_path, path) {
            Ok(()) => {
                let _ = std::fs::remove_file(&tmp_path);
                Ok(())
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(e.into()),
            Err(_) => {
                // Fallback for filesystems without hard links (e.g. FAT32): re-check then rename.
                if path.exists() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::AlreadyExists,
                        "Destination WAV already exists",
                    )
                    .into());
                }
                std::fs::rename(&tmp_path, path)?;
                Ok(())
            }
        }
    })();

    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(gain)
}

/// Write mono 32-bit IEEE float WAV preserving exact samples (gain = 1.0) with atomic
/// no-overwrite publication so interrupted writes never leave partial files on disk.
pub fn write_wav(rate: u32, y: &[f32], path: &Path) -> Result<f32> {
    write_wav_atomic_no_overwrite(rate, y, 1.0, path)
}

/// Explicitly normalize peaks above `target_peak` before writing a mono 32-bit float WAV
/// with atomic no-overwrite publication.
pub fn write_wav_normalized(rate: u32, y: &[f32], path: &Path, target_peak: f32) -> Result<f32> {
    if !target_peak.is_finite() || target_peak <= 0.0 || target_peak > 1.0 {
        return Err("target_peak must be in (0.0, 1.0]".into());
    }
    let peak = y.iter().map(|x| x.abs()).fold(0_f32, f32::max);
    let gain = if peak > target_peak {
        target_peak / peak
    } else {
        1.0
    };
    write_wav_atomic_no_overwrite(rate, y, gain, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_tone_matches_level_and_varies_with_synthesis_seed() {
        let rate = 48000;
        let x: Vec<_> = (0..rate / 4)
            .map(|i| (0.2 * (TAU * 440. * i as f64 / rate as f64).sin()) as f32)
            .collect();
        let m = analyze(&x, rate).unwrap();
        let y = synthesize(&m, 12345).unwrap();
        assert_eq!(y, synthesize(&m, 12345).unwrap());
        assert_ne!(y, synthesize(&m, 6789).unwrap());
        assert_eq!(x.len(), y.len());
        let rms = |a: &[f32]| (a.iter().map(|x| x * x).sum::<f32>() / a.len() as f32).sqrt();
        let a = rms(&y[2400..9600]);
        assert!((a / rms(&x[2400..9600]) - 1.).abs() < 0.08, "{a}");
        let crossings = y[2400..9600]
            .windows(2)
            .filter(|p| p[0] <= 0. && p[1] > 0.)
            .count();
        assert!((65..=67).contains(&crossings), "{crossings}");
    }

    #[test]
    fn quieter_evidenced_partial_continues_without_birthing_or_bridging_silence() {
        let rate = 48_000;
        let x: Vec<_> = (0..rate * 2)
            .map(|i| {
                let t = i as f64 / rate as f64;
                if (1.1..1.5).contains(&t) {
                    return 0.0;
                }
                let level = if (0.3..0.7).contains(&t) {
                    0.012
                } else {
                    0.003
                };
                let elapsed = if t < 1.5 { t } else { t - 1.5 };
                let fade =
                    0.5 - 0.5 * (std::f64::consts::PI * (elapsed / 0.08).clamp(0.0, 1.0)).cos();
                (fade * (0.55 * (TAU * 1_000. * t).sin() + level * (TAU * 3_000. * t).sin())) as f32
            })
            .collect();
        let m = analyze(&x, rate).unwrap();
        let slot = |t: f64| {
            m.partials[(t * rate as f64 / m.hop as f64).round() as usize]
                .iter()
                .position(|p| (p.hz - 3_000.).abs() < 10.)
        };
        assert_eq!(slot(0.15), None);
        assert!(slot(0.55).is_some());
        assert_eq!(slot(0.55), slot(0.95));
        assert_eq!(slot(1.3), None);
        assert_eq!(slot(1.8), None);
        let y = synthesize(&m, 12345).unwrap();
        assert!(y[57_600..67_200].iter().all(|&v| v == 0.0));
    }

    #[test]
    fn texture_model_adds_seeded_sound_and_keeps_silence() {
        let x = vec![0.; 9600];
        let mut m = analyze_with_texture(&x, 48000, true).unwrap();
        assert!(m.texture.iter().flatten().all(|&v| v == 0.));
        assert_eq!(synthesize(&m, 1).unwrap(), x);
        for row in &mut m.texture {
            row[5] = 1.0;
        }
        let a = synthesize(&m, 1).unwrap();
        assert_eq!(a, synthesize(&m, 1).unwrap());
        assert_ne!(a, synthesize(&m, 2).unwrap());
        assert!(a.iter().all(|v| v.is_finite()));
        assert!(a.iter().any(|&v| v.abs() > 0.001));
    }

    #[test]
    fn silence_stays_silent_and_malformed_inputs_fail() {
        let x = vec![0.; 997];
        let mut m = analyze(&x, 44100).unwrap();
        assert_eq!(synthesize(&m, 9).unwrap(), x);
        m.hop = 0;
        assert!(synthesize(&m, 9).is_err());
        assert!(analyze(&[f32::NAN], 48000).is_err());
        assert!(analyze(&[0.], 200).is_err());
    }

    #[test]
    fn validate_wav_spec_rejects_bad_bit_depths_and_caps_initial_allocation() {
        let bad_zero = hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 0,
            sample_format: hound::SampleFormat::Int,
        };
        assert!(validate_wav_spec(bad_zero, 48_000, 30, true).is_err());

        let bad_float = hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 64,
            sample_format: hound::SampleFormat::Float,
        };
        assert!(validate_wav_spec(bad_float, 48_000, 30, true).is_err());

        let valid_long = hound::WavSpec {
            channels: 2,
            sample_rate: 96_000,
            bits_per_sample: 24,
            sample_format: hound::SampleFormat::Int,
        };
        // 600 s accepted, initial pre-allocation capped to 10 s of frames (960_000)
        assert_eq!(
            validate_wav_spec(valid_long, 96_000 * 600, 600, true).unwrap(),
            960_000
        );
        // 601 s rejected without u32 overflow
        assert!(validate_wav_spec(valid_long, 96_000 * 601, 600, true).is_err());
    }

    #[test]
    fn write_wav_preserves_float32_samples_atomically_without_auto_normalization() {
        struct TempDirGuard(std::path::PathBuf);
        impl Drop for TempDirGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let seq = WAV_TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir_guard = TempDirGuard(std::env::temp_dir().join(format!(
            "vectracraft-lib-wav-test-{}-{nanos}-{seq}",
            std::process::id()
        )));
        let dir = &dir_guard.0;
        let _ = std::fs::create_dir_all(dir);
        let raw_path = dir.join("exact-float32.wav");
        let norm_path = dir.join("normalized-float32.wav");
        let _ = std::fs::remove_file(&raw_path);
        let _ = std::fs::remove_file(&norm_path);

        let samples = vec![0.0_f32, 0.95, -0.98, 1.02, -0.50, 0.25];
        let gain = write_wav(48_000, &samples, &raw_path).unwrap();
        assert_eq!(gain, 1.0, "ordinary float32 write_wav must not rescale");

        let mut reader = hound::WavReader::open(&raw_path).unwrap();
        let read_back: Vec<f32> = reader.samples::<f32>().map(|s| s.unwrap()).collect();
        assert_eq!(
            read_back, samples,
            "written float32 samples must match input bit-for-bit"
        );

        // No-overwrite guarantee
        assert!(
            write_wav(48_000, &samples, &raw_path).is_err(),
            "write_wav must refuse to overwrite an existing WAV"
        );

        // Explicit opt-in normalization rescales peaks above target_peak
        let norm_gain = write_wav_normalized(48_000, &samples, &norm_path, 0.89).unwrap();
        assert!(norm_gain < 1.0);
        let mut norm_reader = hound::WavReader::open(&norm_path).unwrap();
        let norm_peak = norm_reader
            .samples::<f32>()
            .map(|s| s.unwrap().abs())
            .fold(0.0_f32, f32::max);
        assert!(
            (norm_peak - 0.89).abs() < 1e-4,
            "expected 0.89 peak, got {norm_peak}"
        );
    }

    #[test]
    fn reexported_continuation_matches_qa_continuation_score() {
        let rate = 44_100_u32;
        let x: Vec<f32> = (0..rate)
            .map(|i| {
                let t = f64::from(i) / f64::from(rate);
                let env = if t >= 0.5 {
                    (-(t - 0.5) / 0.045).exp()
                } else {
                    1.0
                };
                (env * (0.12 * (TAU * 560.0 * t).sin() + 0.07 * (TAU * 1110.0 * t + 0.2).cos()))
                    as f32
            })
            .collect();
        let cut = (0.58 * f64::from(rate)) as usize;
        let modes = continuation::extract(&x[..cut], rate).unwrap();
        let a = continuation::generate(&modes, rate, 0.12, 714, true).unwrap();
        let score = crate::qa::continuation_score(&x[cut..cut + a.len()], &a, rate).unwrap();
        assert!(
            score["magnitude_error_relative_to_silence_db"]
                .as_f64()
                .unwrap()
                < -20.0
        );
    }

    #[test]
    fn reexported_region_edit_modifies_only_bounds_and_supports_solo_voice() {
        use crate::region_edit::{apply_dry_region_edit, DryRegionEdit, RegionFixAction};
        use crate::reperform::{Note, Performance, Shape, VoicingControls};
        use crate::studio_catalog::source_catalog;

        let sources = source_catalog();
        let cello = sources.iter().find(|s| s.name == "Cello").unwrap();
        let rate = 48_000_u32;
        let frames = 101_usize;
        let wobbly_hz: Vec<f64> = (0..frames)
            .map(|i| 220.0 * if i.is_multiple_of(2) { 1.015 } else { 0.985 })
            .collect();
        let perf = Performance {
            rate,
            samples: (rate as usize) * 2,
            hop_s: 0.005,
            notes: vec![
                Note {
                    string_id: None,
                    re_picks: None,
                    start: 0.10,
                    end: 0.60,
                    hz: wobbly_hz,
                    level_steps: vec![0.35; frames],
                    _accent: None,
                    shape: Shape::default(),
                },
                Note {
                    string_id: None,
                    re_picks: None,
                    start: 1.10,
                    end: 1.60,
                    hz: vec![330.0; frames],
                    level_steps: vec![0.35; frames],
                    _accent: None,
                    shape: Shape::default(),
                },
            ],
            frame_evidence: vec![],
            voice_track: None,
        };
        let base_voicing = VoicingControls::default();
        let cached_dry = perf
            .synthesize_dry_for_source_with_voicing(cello, &base_voicing)
            .unwrap();
        let edit = DryRegionEdit {
            id: "r1".into(),
            kind: "marquee".into(),
            start_s: 0.08,
            end_s: 0.64,
            min_hz: Some(150.0),
            max_hz: Some(1200.0),
            note: "straighten pitch wobble".into(),
            action: RegionFixAction::Straighten,
            strength: 0.75,
            crossfade_ms: 12.0,
            pass_step: 1,
            target_partial_index: None,
        };
        let out = apply_dry_region_edit(&cached_dry, &perf, cello, &base_voicing, &edit).unwrap();
        assert!(out.outside_bit_identical);
        assert_eq!(out.affected_notes, 1);
        assert_ne!(out.before_slice, out.after_slice);
        let n1_a = (1.10 * rate as f64) as usize;
        let n1_b = (1.60 * rate as f64) as usize;
        assert_eq!(out.edited_dry[n1_a..n1_b], cached_dry[n1_a..n1_b]);
    }

    #[test]
    fn reexported_vc_instruments_custom_catalog_and_shape_integration() {
        use crate::acoustic_math::analyze_studio_rig;
        use crate::reference_profiles::estimate_signal_character;
        use crate::reperform::{Note, Performance, Shape};
        use crate::shape_profile::extract_reference_shape;
        use crate::studio_catalog::{
            mic_catalog, parse_source_catalog_json, source_catalog, surface_catalog,
            SourceRegenKind, StudioRig,
        };

        let custom_json = r#"{
            "sources": [
                {
                    "id": "custom_hurdy_gurdy",
                    "name": "Hurdy-Gurdy (Custom Entry)",
                    "category": "Instrument",
                    "family": "Strings — Wheel Bowed",
                    "symbol": "bowed",
                    "synthesis_model_hint": "bowed",
                    "published_range_hz": [196, 1046],
                    "spectral_regions": {
                        "body_warmth_hz": [180, 420],
                        "presence_attack_hz": [1400, 3200],
                        "air_high_hz": null,
                        "formants_and_resonances_note": "Wheel-bowed drone & chanter; upper air peak intentionally omitted."
                    },
                    "source_references": ["User custom capture-reference entry"],
                    "uncertainties": ["Air band missing in reference data — left null without invention."]
                }
            ]
        }"#;
        let parsed = parse_source_catalog_json(custom_json).unwrap();
        assert_eq!(parsed[0].regen_model.family_kind, SourceRegenKind::BowedLow);

        let perf = Performance {
            rate: 48_000,
            samples: 24_000,
            hop_s: 0.005,
            notes: vec![Note {
                string_id: None,
                re_picks: None,
                start: 0.05,
                end: 0.40,
                hz: vec![293.66; 71],
                level_steps: vec![0.35; 71],
                _accent: None,
                shape: Shape::default(),
            }],
            frame_evidence: vec![],
            voice_track: None,
        };
        let dry = perf.synthesize_dry_for_source(&parsed[0]).unwrap();
        assert_eq!(dry.len(), 24_000);
        assert!(dry.iter().any(|&v| v.abs() > 0.01));

        let character = estimate_signal_character(&dry, 48_000, &perf, &[0.0; 6], 0.0);
        assert!(!character.confidence.is_empty() && character.crest_factor_db.is_finite());
        let shape = extract_reference_shape(&dry, 48_000, &perf, Some(&parsed[0])).unwrap();
        assert_eq!(shape.pitch_trajectory.out_of_published_range_notes, 0);

        let rig = StudioRig::default();
        let report =
            analyze_studio_rig(&rig, &source_catalog(), &mic_catalog(), &surface_catalog());
        assert!(report.speed_of_sound_mps > 300.0);
    }
}

#[cfg(all(test, feature = "multi-codec"))]
mod gpui_volume_v_contract_tests {
    use std::fs;
    use std::path::PathBuf;

    use crate::codec_and_library_autodiscovery::{
        approve_all_pending_libraries, default_platform_host_codec_roots,
        default_platform_sample_library_roots, discover_universal_codec_inventory,
        ingest_opted_in_libraries_into_catalog, save_discovery_state_ledger_atomic,
        scan_codecs_and_sample_libraries_fast, set_library_opt_in_decision,
        AutoDiscoveryScanConfig, DiscoveryPassSummary, DiscoveryStateLedger, LibraryOptInDecision,
        LibraryOptInState, OptInIngestedSamplerCatalog, UniversalCodecInventory,
    };
    use crate::equal_depth_canvas::UniversalWav;
    use crate::ingest_intent_body_lift::{
        execute_idempotent_engineer_audio_import, measure_stereo_k_weighted_lufs,
        EngineerImportOptions, EngineerImportResult, PriorCodecSignalState, UserImportIntent,
    };
    use crate::ingest_router::IngestPolicy;
    use crate::non_destructive_batch_mirror::{
        lookup_mirrored_vector_for_source_file, lookup_vector_in_consolidated_vcpack_vault,
        run_non_destructive_batch_mirror, strip_hybrid_pockets_from_tree, BatchMirrorConfig,
        BatchMirrorRunReport, BatchOutputMode, StandaloneVectorExtension,
    };
    use crate::rosetta_204_signature_bank::{
        heal_stereo_with_rosetta_204_catalog, lookup_rosetta_204_index,
        match_top3_rosetta_204_signatures, materialize_rosetta_204_signature_bank,
        Rosetta204CatalogMatch, Rosetta204HealReport, Rosetta204SignatureBank,
    };
    use crate::vc_codec::{
        build_minimal_mp3_with_xing_vbr_frame0, build_minimal_riff_wav_16bit,
        build_multi_signal_codec_bundle, dial_carrier_between_source_and_lifted_body,
        embed_vcs1_in_mp3_id3v24, embed_vcs1_in_riff_wav, emit_decent_sampler_5layer_groups_xml,
        emit_sfz_5layer_regions, plan_idempotent_reimport,
        probe_and_decode_any_dual_codec_container, reconstruct_pre_heal_source_from_patches,
        split_stereo_zone_into_4band_and_transient_layers,
        stream_splice_full_song_transducer_bands, CodecImportIntentTag, DecodedVcs1Pocket,
        DualCodecContainerKind, MultiSignalCodecBundle, SamplerSplitLayerSet, TransducerBand,
        UnifiedZoneSpec, FULL_SONG_STREAM_CHUNK_FRAMES, SIG_DROPOUT_HOLES_BRIDGED,
        SIG_UPWARD_BODY_LIFT_APPLIED,
    };

    #[test]
    fn gpui_volume_v_and_shadow_mirror_api_contract_roundtrip() {
        let base_dir: PathBuf =
            std::env::temp_dir().join(format!("sc_gpui_vol_v_contract_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base_dir);
        let src_root = base_dir.join("Source_Master");
        let mirror_root = base_dir.join("Shadow_Mirror");
        let vault_path = base_dir.join("Vault_Out/Consolidated.vcpack");
        let hybrid_copy_root = base_dir.join("Hybrid_Copy");
        let lib_scan_root = base_dir.join("Sample_Libraries/Acoustic_Guitar");
        let ledger_path = base_dir.join("discovery_ledger.json");

        fs::create_dir_all(src_root.join("Keys")).unwrap();
        fs::create_dir_all(&lib_scan_root).unwrap();

        let sr = 44_100_u32;
        let frames = 4_096_usize;
        let mut stereo_i16 = Vec::with_capacity(frames * 2);
        let mut raw_left_f64 = Vec::with_capacity(frames);
        let mut raw_right_f64 = Vec::with_capacity(frames);
        for n in 0..frames {
            let t = (n as f64) / f64::from(sr);
            let env = if n < 512 { 0.72 } else { 0.08 };
            let val = env
                * (0.65 * (std::f64::consts::TAU * 220.0 * t).sin()
                    + 0.25 * (std::f64::consts::TAU * 660.0 * t).sin());
            raw_left_f64.push(val);
            raw_right_f64.push(val * 0.96);
            let q = (val * 32_767.0).round().clamp(-32_767.0, 32_767.0) as i16;
            stereo_i16.push(q);
            stereo_i16.push(q);
        }

        let wav_fixture = build_minimal_riff_wav_16bit(&stereo_i16, sr, 2);
        let mp3_fixture = build_minimal_mp3_with_xing_vbr_frame0(4);
        let wav_src_path = src_root.join("Keys/Grand_C4.wav");
        let mp3_src_path = src_root.join("Keys/Preview_Take.mp3");
        fs::write(&wav_src_path, &wav_fixture).unwrap();
        fs::write(&mp3_src_path, &mp3_fixture).unwrap();

        let sfz_path = lib_scan_root.join("concert_guitar.sfz");
        let sample_in_lib = lib_scan_root.join("A3.wav");
        fs::write(&sample_in_lib, &wav_fixture).unwrap();
        fs::write(&sfz_path, b"<region> sample=A3.wav pitch_keycenter=57\n").unwrap();

        let bank: Rosetta204SignatureBank = materialize_rosetta_204_signature_bank();
        assert_eq!(bank.entries.len(), 204);

        // Subsystem 9: Three-mode Non-Destructive Batch Shadow-Mirror, Vault & Hybrid Strip
        let mut cfg =
            BatchMirrorConfig::mirrored_folder_archival(src_root.clone(), mirror_root.clone());
        cfg.output_mode = BatchOutputMode::MirroredVectorFolder {
            mirror_root: mirror_root.clone(),
            extension: StandaloneVectorExtension::Vcs1,
        };
        let rep_mirror: BatchMirrorRunReport =
            run_non_destructive_batch_mirror(&cfg, Some(&bank)).unwrap();
        assert!(rep_mirror.newly_processed_files >= 1);
        let (mirrored_rec, mirrored_pocket) =
            lookup_mirrored_vector_for_source_file(&mirror_root, &wav_src_path).unwrap();
        assert_eq!(mirrored_rec.source_rel_path, "Keys/Grand_C4.wav");
        assert!(matches!(
            mirrored_pocket,
            DecodedVcs1Pocket::MultiSignalBundle(_)
        ));

        cfg.output_mode = BatchOutputMode::ConsolidatedVcpackVault {
            vault_path: vault_path.clone(),
        };
        let rep_vault = run_non_destructive_batch_mirror(&cfg, Some(&bank)).unwrap();
        assert!(rep_vault.newly_processed_files >= 1);
        let (vault_rec, _) = lookup_vector_in_consolidated_vcpack_vault(
            &vault_path,
            Some("Keys/Grand_C4.wav"),
            None,
        )
        .unwrap();
        assert_eq!(vault_rec.pcm24_crc32, mirrored_rec.pcm24_crc32);

        cfg.output_mode = BatchOutputMode::AtomicHybridContainerAttach {
            copy_output_root: Some(hybrid_copy_root.clone()),
        };
        let rep_hybrid = run_non_destructive_batch_mirror(&cfg, Some(&bank)).unwrap();
        assert!(rep_hybrid.newly_processed_files >= 1);
        let stripped_count = strip_hybrid_pockets_from_tree(&hybrid_copy_root).unwrap();
        assert!(stripped_count >= 1);
        assert_eq!(
            fs::read(hybrid_copy_root.join("Keys/Grand_C4.wav")).unwrap(),
            wav_fixture
        );
        if hybrid_copy_root.join("Keys/Preview_Take.mp3").exists() {
            assert_eq!(
                fs::read(hybrid_copy_root.join("Keys/Preview_Take.mp3")).unwrap(),
                mp3_fixture
            );
        }

        // Subsystem 10: 24-Family Codec Auto-Discovery & PendingUserOptIn Sample-Library Browser
        let mut ledger = DiscoveryStateLedger::default();
        let default_cfg = AutoDiscoveryScanConfig {
            library_roots: default_platform_sample_library_roots(),
            host_codec_roots: default_platform_host_codec_roots(),
            max_depth: 1,
            max_entries: 32,
            run_codec_self_tests: false,
        };
        let boot_inv: UniversalCodecInventory =
            discover_universal_codec_inventory(&default_cfg, &mut ledger);
        assert_eq!(boot_inv.native_codecs.len(), 24);

        let scan_cfg = AutoDiscoveryScanConfig {
            library_roots: Vec::from([base_dir.join("Sample_Libraries")]),
            host_codec_roots: Vec::new(),
            max_depth: 4,
            max_entries: 128,
            run_codec_self_tests: false,
        };
        let (_inv2, pass_summary): (UniversalCodecInventory, DiscoveryPassSummary) =
            scan_codecs_and_sample_libraries_fast(&scan_cfg, &mut ledger);
        assert!(pass_summary.pending_user_opt_in_count >= 1);
        let first_lib_id = ledger.libraries.keys().next().cloned().unwrap();
        let declined =
            set_library_opt_in_decision(&mut ledger, &first_lib_id, LibraryOptInDecision::Decline)
                .unwrap();
        assert_eq!(declined, LibraryOptInState::DeclinedByUser);
        let reset = set_library_opt_in_decision(
            &mut ledger,
            &first_lib_id,
            LibraryOptInDecision::ResetToPending,
        )
        .unwrap();
        assert_eq!(reset, LibraryOptInState::PendingUserOptIn);
        let approved_n = approve_all_pending_libraries(&mut ledger);
        assert!(approved_n >= 1);
        let catalog: OptInIngestedSamplerCatalog =
            ingest_opted_in_libraries_into_catalog(&mut ledger).unwrap();
        assert!(!catalog.entries.is_empty());
        save_discovery_state_ledger_atomic(&ledger_path, &ledger).unwrap();
        assert!(ledger_path.exists());

        // Subsystem 11: Engineer Import Intent & Noise-Decoupled Upward Body Lift
        let mut dropout_l = raw_left_f64.clone();
        let mut dropout_r = raw_right_f64.clone();
        for idx in 1_200..1_214 {
            dropout_l[idx] = 0.0;
            dropout_r[idx] = 0.0;
        }
        let univ = UniversalWav {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 24,
            format_tag: 1,
            sub_format: 1,
            ch_data: Vec::from([dropout_l.clone(), dropout_r.clone()]),
        };
        let archival_opts =
            EngineerImportOptions::with_upward_body_lift(UserImportIntent::SoloMicrophoneTake, 0.0);
        let archival_res: EngineerImportResult = execute_idempotent_engineer_audio_import(
            &univ,
            archival_opts,
            None,
            IngestPolicy::default(),
        );
        let lifted_opts = EngineerImportOptions::with_upward_body_lift(
            UserImportIntent::SoloMicrophoneTake,
            0.65,
        );
        let lifted_res: EngineerImportResult = execute_idempotent_engineer_audio_import(
            &univ,
            lifted_opts,
            Some(PriorCodecSignalState::default()),
            IngestPolicy::default(),
        );
        let measured_lufs = measure_stereo_k_weighted_lufs(
            &lifted_res.wav.ch_data[0],
            &lifted_res.wav.ch_data[1],
            sr,
        );
        assert!(measured_lufs.is_finite());
        assert!(lifted_res.output_lufs >= archival_res.input_lufs - 0.5);

        // Subsystem 12: Multi-Signal VCS1MSB1 0..100% Body-Lift Dial & Source Recovery
        let raw_l_f32: Vec<f32> = dropout_l.iter().map(|&v| v as f32).collect();
        let raw_r_f32: Vec<f32> = dropout_r.iter().map(|&v| v as f32).collect();
        let healed_l_f32: Vec<f32> = lifted_res
            .healed_pre_lift_left
            .iter()
            .map(|&v| v as f32)
            .collect();
        let healed_r_f32: Vec<f32> = lifted_res
            .healed_pre_lift_right
            .iter()
            .map(|&v| v as f32)
            .collect();
        let carrier_l_f32: Vec<f32> = lifted_res.wav.ch_data[0]
            .iter()
            .map(|&v| v as f32)
            .collect();
        let carrier_r_f32: Vec<f32> = lifted_res.wav.ch_data[1]
            .iter()
            .map(|&v| v as f32)
            .collect();

        let top3: Vec<Rosetta204CatalogMatch> =
            match_top3_rosetta_204_signatures(&raw_left_f64, sr, &bank);
        assert_eq!(top3.len(), 3);
        let matched_idx = lookup_rosetta_204_index(top3[0].id);
        let sig_88 = matched_idx.map(|i| bank.entries[usize::from(i)].wire_88_bytes);

        let bundle: MultiSignalCodecBundle = build_multi_signal_codec_bundle(
            sr,
            CodecImportIntentTag::SoloMicrophoneTake,
            SIG_UPWARD_BODY_LIFT_APPLIED | SIG_DROPOUT_HOLES_BRIDGED,
            matched_idx,
            sig_88,
            0.65,
            lifted_res.input_lufs as f32,
            lifted_res.output_lufs as f32,
            -2.0,
            lifted_res.heal_summary.repaired_dropout_spans as u16,
            lifted_res.heal_summary.declipped_plateaus as u16,
            lifted_res.heal_summary.attenuated_sub_plosive_frames as u32,
            &raw_l_f32,
            &raw_r_f32,
            &healed_l_f32,
            &healed_r_f32,
            &carrier_l_f32,
            &carrier_r_f32,
        );
        let (dial_zero_l, dial_zero_r) = dial_carrier_between_source_and_lifted_body(
            sr,
            &carrier_l_f32,
            &carrier_r_f32,
            &bundle,
            0.0,
        );
        let (dial_full_l, _) = dial_carrier_between_source_and_lifted_body(
            sr,
            &carrier_l_f32,
            &carrier_r_f32,
            &bundle,
            1.0,
        );
        assert_eq!(dial_full_l.len(), carrier_l_f32.len());
        let (recovered_l, _recovered_r) = reconstruct_pre_heal_source_from_patches(
            &dial_zero_l,
            &dial_zero_r,
            &bundle.sparse_fault_patches,
        );
        assert_eq!(recovered_l.len(), raw_l_f32.len());
        let reimport_plan = plan_idempotent_reimport(&bundle, &carrier_l_f32, &carrier_r_f32, 0.65);
        assert!(reimport_plan.incremental_upward_body_lift.abs() < 1.0e-4);

        let bundle_bytes = bundle.to_vcs1_bytes();
        let dual_wav = embed_vcs1_in_riff_wav(&wav_fixture, &bundle_bytes).unwrap();
        let dual_mp3 = embed_vcs1_in_mp3_id3v24(&mp3_fixture, &bundle_bytes).unwrap();
        let decoded_wav = probe_and_decode_any_dual_codec_container(&dual_wav)
            .unwrap()
            .unwrap();
        assert_eq!(decoded_wav.0, DualCodecContainerKind::RiffWav);
        let decoded_mp3 = probe_and_decode_any_dual_codec_container(&dual_mp3)
            .unwrap()
            .unwrap();
        assert_eq!(decoded_mp3.0, DualCodecContainerKind::Id3v24Mp3);

        // Subsystem 13: Rosetta 204 RSB2 Signature Match & 3-Stage 4-Band Stereo Healer
        let heal_rep: Rosetta204HealReport = heal_stereo_with_rosetta_204_catalog(
            sr,
            &dropout_l,
            &dropout_r,
            Some(top3[0].id),
            0.98,
            &bank,
        );
        assert!(heal_rep.heal_summary.repaired_dropout_spans >= 1);
        assert_eq!(heal_rep.healed_left.len(), dropout_l.len());

        // Subsystem 14: 4-Band Transducer Streaming Audition & 5-Layer .dspreset/.sfz Export
        let mut band_acc = Vec::with_capacity(carrier_l_f32.len());
        let splice_receipt = stream_splice_full_song_transducer_bands(
            sr,
            carrier_l_f32.len() as u64,
            FULL_SONG_STREAM_CHUNK_FRAMES,
            |offset, out_l, out_r| {
                let s0 = offset as usize;
                let count = out_l.len().min(carrier_l_f32.len().saturating_sub(s0));
                out_l[..count].copy_from_slice(&carrier_l_f32[s0..s0 + count]);
                out_r[..count].copy_from_slice(&carrier_r_f32[s0..s0 + count]);
                count
            },
            |chunk| {
                let idx = TransducerBand::VocalPresenceMid.index();
                band_acc.extend_from_slice(chunk.band_left[idx]);
            },
        );
        assert!(splice_receipt.null_residual_dbfs < -110.0);
        assert_eq!(band_acc.len(), carrier_l_f32.len());

        let layer_set: SamplerSplitLayerSet =
            split_stereo_zone_into_4band_and_transient_layers(sr, &carrier_l_f32, &carrier_r_f32);
        let (recomb_l, recomb_r) =
            layer_set.recombine_with_layer_gains_db(&[0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(recomb_l.len(), carrier_l_f32.len());
        assert_eq!(recomb_r.len(), carrier_r_f32.len());

        let zone_spec = UnifiedZoneSpec {
            sample_path: String::from("Samples/Grand_C4.wav"),
            root_midi: 60,
            lo_midi: 48,
            hi_midi: 72,
            lo_vel: 1,
            hi_vel: 127,
            ..UnifiedZoneSpec::default()
        };
        let ds_xml = emit_decent_sampler_5layer_groups_xml(&zone_spec, "Samples/Grand_C4");
        let sfz_txt = emit_sfz_5layer_regions(&zone_spec, "Samples/Grand_C4");
        assert!(ds_xml.contains("<groups>") && ds_xml.contains("BroadbandAttackTransient"));
        assert!(sfz_txt.contains("<region>") && sfz_txt.contains("amplitude_oncc74=100"));

        let _ = fs::remove_dir_all(&base_dir);
    }

    #[test]
    fn textureless_model_synthesis_flushes_ieee754_f32_subnormals() {
        use crate::{synthesize, Model, Partial, MAX_TRACKS, OFF, VERSION};
        let mut frame = [OFF; MAX_TRACKS];
        frame[0] = Partial {
            hz: 440.0,
            amplitude: 1.0e-38,
        };
        let model = Model {
            version: VERSION,
            sample_rate: 48_000,
            frames: 480,
            hop: 240,
            partials: vec![frame, frame, frame],
            texture: Vec::new(),
        };
        let y = synthesize(&model, 7).unwrap();
        assert_eq!(y.len(), 480);
        for (idx, &s) in y.iter().enumerate() {
            assert!(s.is_finite(), "sample {idx} must be finite");
            assert!(
                s == 0.0 || s.abs() >= f32::MIN_POSITIVE,
                "sample {idx} leaked IEEE-754 f32 subnormal {s:e}"
            );
        }
    }
}
