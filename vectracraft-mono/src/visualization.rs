// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Framework-neutral audio visualization math and bounded spectrogram tile cache.
//!
//! Provides canonical waveform min/max peak downsampling, Hann-windowed dBFS
//! spectrogram calibration, above-Nyquist marking, and bounded LRU tile caching
//! for `apps/vectracraft-gpui` and other frontends without pulling any GUI crate
//! into `vectracraft-mono`.

use rustfft::{num_complex::Complex32, FftPlanner};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

pub const SPECTRUM_H: usize = 144;
pub const SPECTRUM_BOTTOM: f32 = -90.0;
pub const SPECTRUM_TOP: f32 = 0.0;

/// Downsampled `(min, max)` amplitude pairs for waveform rendering.
pub type Peaks = Vec<(f32, f32)>;

/// Compute min/max waveform envelope bins using the canonical 2048-bin cap.
pub fn measure_peaks(wave: &[f32]) -> Peaks {
    measure_peaks_bins(wave, 2048)
}

/// Compute min/max waveform envelope bins for up to `max_bins` horizontal columns.
pub fn measure_peaks_bins(wave: &[f32], max_bins: usize) -> Peaks {
    if wave.is_empty() || max_bins == 0 {
        return Vec::new();
    }
    let n = wave.len().min(max_bins);
    (0..n)
        .map(|i| {
            let a = i * wave.len() / n;
            let b = ((i + 1) * wave.len() / n).max(a + 1).min(wave.len());
            let mut lo = f32::INFINITY;
            let mut hi = f32::NEG_INFINITY;
            for &v in &wave[a..b] {
                if v.is_finite() {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
            if lo.is_finite() && hi.is_finite() {
                (lo, hi)
            } else {
                (0_f32, 0_f32)
            }
        })
        .collect()
}

/// Convert linear amplitude into dBFS with a `-200 dBFS` numeric floor.
pub fn to_dbfs(amplitude: f32) -> f32 {
    let safe_amp = if amplitude.is_finite() {
        amplitude.clamp(1e-10, 1.0e10)
    } else {
        1e-10
    };
    20.0 * safe_amp.log10()
}

/// Map a dBFS spectrogram value onto the VectraCraft perceptual dark-mode RGB ramp using the
/// canonical `-90.0 dBFS` floor. Non-finite (`NaN`) cells mark frequency bands above Nyquist
/// and render in neutral dark slate (`[36, 36, 44]`).
pub fn spectrum_color_rgb(dbfs: f32) -> [u8; 3] {
    spectrum_color_rgb_with_floor(dbfs, SPECTRUM_BOTTOM)
}

/// Map a dBFS spectrogram value onto the VectraCraft perceptual dark-mode RGB ramp using an
/// explicit display floor (`-120.0..=-35.0 dBFS`). Strictly display-only (`V08`).
pub fn spectrum_color_rgb_with_floor(dbfs: f32, floor_db: f32) -> [u8; 3] {
    spectrum_color_rgb_mapped(dbfs, floor_db, SpectrogramColorMap::SpectraDark)
}

/// Map a dBFS spectrogram value onto the selected display color ramp (`SpectraDark`, `Viridis`,
/// `Magma`, or `Monochrome`). Non-finite (`NaN`) cells mark frequency bands above Nyquist and
/// render in neutral dark slate (`[36, 36, 44]`). Strictly display-only (`V08`).
pub fn spectrum_color_rgb_mapped(
    dbfs: f32,
    floor_db: f32,
    color_map: SpectrogramColorMap,
) -> [u8; 3] {
    if !dbfs.is_finite() {
        return [36, 36, 44];
    }
    const SPECTRA_DARK: [[f32; 3]; 5] = [
        [15., 20., 32.],
        [28., 66., 115.],
        [21., 136., 154.],
        [202., 172., 76.],
        [255., 248., 213.],
    ];
    const VIRIDIS: [[f32; 3]; 5] = [
        [68., 1., 84.],
        [59., 82., 139.],
        [33., 145., 140.],
        [94., 201., 98.],
        [253., 231., 37.],
    ];
    const MAGMA: [[f32; 3]; 5] = [
        [12., 9., 38.],
        [81., 18., 124.],
        [183., 55., 121.],
        [252., 137., 97.],
        [252., 253., 191.],
    ];
    const MONO: [[f32; 3]; 5] = [
        [16., 17., 21.],
        [62., 66., 76.],
        [122., 128., 142.],
        [190., 196., 210.],
        [246., 248., 252.],
    ];
    let ramp = match color_map {
        SpectrogramColorMap::SpectraDark => &SPECTRA_DARK,
        SpectrogramColorMap::Viridis => &VIRIDIS,
        SpectrogramColorMap::Magma => &MAGMA,
        SpectrogramColorMap::Monochrome => &MONO,
    };
    let safe_floor = if floor_db.is_finite() {
        floor_db.clamp(-120.0, -35.0)
    } else {
        SPECTRUM_BOTTOM
    };
    let span = (SPECTRUM_TOP - safe_floor).max(1.0);
    let a = ((dbfs.clamp(safe_floor, SPECTRUM_TOP) - safe_floor) / span) * 4.0;
    let lo = (a.floor() as usize).min(3);
    let f = a - lo as f32;
    let c = |i| ((1.0 - f) * ramp[lo][i] + f * ramp[lo + 1][i]) as u8;
    [c(0), c(1), c(2)]
}

/// Convert Hz (`>= 0`) to perceptual Mel scale (`2595 * log10(1 + hz / 700)`).
pub fn hz_to_mel(hz: f32) -> f32 {
    let safe_hz = if hz.is_finite() {
        hz.clamp(0.0, 1.0e7)
    } else {
        0.0
    };
    2595.0 * (1.0 + safe_hz / 700.0).log10()
}

/// Convert perceptual Mel value (`>= 0`) back to Hz.
pub fn mel_to_hz(mel: f32) -> f32 {
    let safe_mel = if mel.is_finite() {
        mel.clamp(0.0, 12_000.0)
    } else {
        0.0
    };
    700.0 * (10.0_f32.powf(safe_mel / 2595.0) - 1.0)
}

/// Map normalized vertical spectrogram position (`0.0` = bottom / low Hz, `1.0` = top / `max_hz`)
/// into frequency in Hz under the active `FrequencyScale` (supports extended low-frequency ceilings down to `150 Hz`).
pub fn y_frac_to_freq_hz(frac_from_bottom: f32, max_hz: f32, scale: FrequencyScale) -> f32 {
    let f = if frac_from_bottom.is_finite() {
        frac_from_bottom.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let ceiling = if max_hz.is_finite() {
        max_hz.max(150.0)
    } else {
        12_000.0
    };
    match scale {
        FrequencyScale::Linear => f * ceiling,
        FrequencyScale::Log => {
            let min_log_hz = 20.0_f32.min(ceiling * 0.5).max(1.0);
            let ratio = (ceiling / min_log_hz).max(1.01);
            min_log_hz * ratio.powf(f)
        }
        FrequencyScale::Mel => {
            let max_mel = hz_to_mel(ceiling);
            mel_to_hz(f * max_mel).clamp(0.0, ceiling)
        }
    }
}

/// Inverse of `y_frac_to_freq_hz`: map `freq_hz` (`0..=max_hz`) to `[0.0, 1.0]` from bottom.
pub fn freq_hz_to_y_frac(freq_hz: f32, max_hz: f32, scale: FrequencyScale) -> f32 {
    let ceiling = if max_hz.is_finite() {
        max_hz.max(150.0)
    } else {
        12_000.0
    };
    let hz = if freq_hz.is_finite() {
        freq_hz.clamp(0.0, ceiling)
    } else {
        0.0
    };
    match scale {
        FrequencyScale::Linear => (hz / ceiling).clamp(0.0, 1.0),
        FrequencyScale::Log => {
            let min_log_hz = 20.0_f32.min(ceiling * 0.5).max(1.0);
            if hz <= min_log_hz {
                0.0
            } else {
                ((hz / min_log_hz).ln() / (ceiling / min_log_hz).max(1.01).ln()).clamp(0.0, 1.0)
            }
        }
        FrequencyScale::Mel => {
            let max_mel = hz_to_mel(ceiling).max(1e-3);
            (hz_to_mel(hz) / max_mel).clamp(0.0, 1.0)
        }
    }
}

/// Format an acoustic frequency in Hz into `(midi_note_number, note_name, cents_offset)`.
pub fn hz_to_midi_pitch_readout(freq_hz: f32) -> Option<(i32, String, f32)> {
    if !freq_hz.is_finite() || !(16.0..=24_000.0).contains(&freq_hz) {
        return None;
    }
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let exact_midi = 69.0_f32 + 12.0 * (freq_hz / 440.0).log2();
    let midi = exact_midi.round() as i32;
    let cents = (exact_midi - midi as f32) * 100.0;
    let pc = midi.rem_euclid(12) as usize;
    let octave = midi.div_euclid(12) - 1;
    Some((midi, format!("{}{octave}", NAMES[pc]), cents))
}

/// Live observational cursor measurement at a timeline timestamp and optional spectrogram hover frequency.
#[derive(Clone, Debug, PartialEq)]
pub struct CursorMeasurementReadout {
    pub time_s: f64,
    pub frame_idx: usize,
    pub sample_value: f32,
    pub window_rms_dbfs: f32,
    pub window_peak_dbfs: f32,
    pub nyquist_hz: f32,
    pub freq_hz: Option<f32>,
    pub above_nyquist: bool,
    pub midi_note: Option<i32>,
    pub note_name: Option<String>,
    pub cents_offset: Option<f32>,
}

/// Compute instantaneous and 20 ms local RMS/peak measurements at `time_s` without mutating audio.
pub fn measure_cursor_at(
    samples: &[f32],
    sample_rate: u32,
    time_s: f64,
    hover_freq_hz: Option<f32>,
) -> Option<CursorMeasurementReadout> {
    if samples.is_empty() || sample_rate == 0 || !time_s.is_finite() {
        return None;
    }
    let nyquist_hz = sample_rate as f32 * 0.5;
    let max_idx = samples.len() - 1;
    let frame_idx = ((time_s.max(0.0) * f64::from(sample_rate)).round() as usize).min(max_idx);
    let clamped_time_s = frame_idx as f64 / f64::from(sample_rate);
    let raw_sample = samples[frame_idx];
    let sample_value = if raw_sample.is_finite() && raw_sample.abs() >= f32::MIN_POSITIVE {
        raw_sample
    } else {
        0.0
    };

    let half_win = ((sample_rate as usize) / 100).clamp(8, 192_000); // ~20 ms bounded window
    let w0 = frame_idx.saturating_sub(half_win);
    let w1 = frame_idx
        .saturating_add(half_win)
        .saturating_add(1)
        .min(samples.len());
    let win = &samples[w0..w1];
    let mut sum_sq = 0.0_f64;
    let mut peak = 0.0_f32;
    for &v in win {
        if v.is_finite() {
            sum_sq += f64::from(v) * f64::from(v);
            peak = peak.max(v.abs());
        }
    }
    let rms = ((sum_sq / win.len().max(1) as f64).sqrt()) as f32;
    let window_rms_dbfs = to_dbfs(rms);
    let window_peak_dbfs = to_dbfs(peak);

    let clean_freq = hover_freq_hz.filter(|f| f.is_finite() && *f >= 0.0);
    let above_nyquist = clean_freq.is_some_and(|f| f > nyquist_hz);
    let (midi_note, note_name, cents_offset) = match clean_freq {
        Some(f) if !above_nyquist => match hz_to_midi_pitch_readout(f) {
            Some((m, n, c)) => (Some(m), Some(n), Some(c)),
            None => (None, None, None),
        },
        _ => (None, None, None),
    };

    Some(CursorMeasurementReadout {
        time_s: clamped_time_s,
        frame_idx,
        sample_value,
        window_rms_dbfs,
        window_peak_dbfs,
        nyquist_hz,
        freq_hz: clean_freq,
        above_nyquist,
        midi_note,
        note_name,
        cents_offset,
    })
}

/// Precomputed overview spectrogram grid (row 0 = top / `max_hz`, row `SPECTRUM_H - 1` = DC).
#[derive(Clone, Debug)]
pub struct Spectrum {
    pub width: usize,
    pub max_hz: f32,
    pub nyquist_hz: f32,
    pub dbfs: Vec<f32>,
}

impl Spectrum {
    /// Measure a spectrogram using the default `min(12 kHz, Nyquist)` display ceiling.
    pub fn measure(wave: &[f32], rate: u32) -> Self {
        Self::measure_range(wave, rate, 12_000_f32.min(rate as f32 * 0.5))
    }

    /// Measure a calibrated Hann-windowed spectrogram up to `display_max_hz`.
    /// Rows whose lower frequency bound meets or exceeds Nyquist are explicitly marked `f32::NAN`.
    pub fn measure_range(wave: &[f32], rate: u32, display_max_hz: f32) -> Self {
        let nyquist_hz = rate as f32 * 0.5;
        let max_hz = if display_max_hz.is_finite() {
            display_max_hz.clamp(150.0, 192_000.0)
        } else {
            12_000.0_f32.min(nyquist_hz.max(150.0))
        };
        if wave.is_empty() || rate == 0 {
            return Self {
                width: 1,
                max_hz,
                nyquist_hz,
                dbfs: vec![SPECTRUM_BOTTOM; SPECTRUM_H],
            };
        }
        let width = wave
            .len()
            .div_ceil((rate as usize / 100).max(1))
            .clamp(1, 700);
        let n = (rate as usize / 24).next_power_of_two().clamp(64, 16_384);
        let window: Vec<f32> = (0..n)
            .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())
            .collect();
        let norm = 2.0 / window.iter().sum::<f32>();
        let hz_to_bin = n as f32 / rate as f32;
        let bands: Vec<Option<std::ops::Range<usize>>> = (0..SPECTRUM_H)
            .map(|y| {
                let f_lo = (SPECTRUM_H - 1 - y) as f32 / SPECTRUM_H as f32 * max_hz;
                let f_hi = (SPECTRUM_H - y) as f32 / SPECTRUM_H as f32 * max_hz;
                if f_lo >= nyquist_hz {
                    return None; // Above Nyquist -> no data
                }
                let lo = (f_lo * hz_to_bin).ceil() as usize;
                let hi = (f_hi.min(nyquist_hz) * hz_to_bin).ceil() as usize;
                let start = lo.min(n / 2);
                Some(start..hi.max(start + 1).min(n / 2 + 1))
            })
            .collect();
        let mut dbfs = vec![SPECTRUM_BOTTOM; width * SPECTRUM_H];
        let fft = FftPlanner::<f32>::new().plan_fft_forward(n);
        let mut block = vec![Complex32::default(); n];
        let mut scratch = vec![Complex32::default(); fft.get_inplace_scratch_len()];
        for col in 0..width {
            let center = ((2 * col + 1) * wave.len()) / (2 * width);
            for (k, v) in block.iter_mut().enumerate() {
                let x = (center + k)
                    .checked_sub(n / 2)
                    .and_then(|i| wave.get(i))
                    .copied()
                    .filter(|s| s.is_finite())
                    .unwrap_or(0.0);
                *v = Complex32::new(window[k] * x, 0.0);
            }
            fft.process_with_scratch(&mut block, &mut scratch);
            for (y, maybe_band) in bands.iter().enumerate() {
                if let Some(band) = maybe_band {
                    let peak = band
                        .clone()
                        .map(|i| {
                            let endpoint_scale = if i == 0 || i == n / 2 { 0.5 } else { 1.0 };
                            block[i].norm() * endpoint_scale
                        })
                        .fold(0_f32, f32::max);
                    dbfs[y * width + col] = to_dbfs(peak * norm);
                } else {
                    dbfs[y * width + col] = f32::NAN;
                }
            }
        }
        Self {
            width,
            max_hz,
            nyquist_hz,
            dbfs,
        }
    }

    /// Encode this spectrogram grid into packed RGBA8 bytes (`width * SPECTRUM_H * 4`).
    pub fn to_rgba8(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.dbfs.len() * 4);
        for &db in &self.dbfs {
            let [r, g, b] = spectrum_color_rgb(db);
            out.extend_from_slice(&[r, g, b, 255]);
        }
        out
    }
}

/// Combined peak envelope + calibrated spectrogram overview for an audio buffer.
#[derive(Clone, Debug)]
pub struct Visual {
    pub peaks: Peaks,
    pub spectrum: Spectrum,
}

impl Visual {
    pub fn measure(wave: &[f32], rate: u32) -> Self {
        Self::measure_range(wave, rate, 12_000_f32.min(rate as f32 * 0.5))
    }

    pub fn measure_range(wave: &[f32], rate: u32, max_hz: f32) -> Self {
        Self {
            peaks: measure_peaks(wave),
            spectrum: Spectrum::measure_range(wave, rate, max_hz),
        }
    }

    pub fn peak_dbfs(&self) -> String {
        let peak = self
            .peaks
            .iter()
            .fold(0_f32, |v, (lo, hi)| v.max(lo.abs()).max(hi.abs()));
        if peak == 0.0 {
            "silence".to_owned()
        } else {
            format!("{:+.1} dBFS peak", to_dbfs(peak))
        }
    }
}

/// Frequency-axis mapping for cached spectrogram tiles (strictly display-only, `V08`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrequencyScale {
    Linear,
    Log,
    Mel,
}

impl FrequencyScale {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Log => "Log",
            Self::Mel => "Mel",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Linear => "Lin",
            Self::Log => "Log",
            Self::Mel => "Mel",
        }
    }

    pub const fn as_pref_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Log => "log",
            Self::Mel => "mel",
        }
    }

    pub fn from_pref_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "log" => Self::Log,
            "mel" => Self::Mel,
            _ => Self::Linear,
        }
    }
}

/// Display-only spectrogram color palette (`V08`, Priority 6.2).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SpectrogramColorMap {
    #[default]
    SpectraDark,
    Viridis,
    Magma,
    Monochrome,
}

impl SpectrogramColorMap {
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::SpectraDark => "Dark",
            Self::Viridis => "Viridis",
            Self::Magma => "Magma",
            Self::Monochrome => "Mono",
        }
    }

    pub const fn as_pref_str(self) -> &'static str {
        match self {
            Self::SpectraDark => "spectra_dark",
            Self::Viridis => "viridis",
            Self::Magma => "magma",
            Self::Monochrome => "monochrome",
        }
    }

    pub fn from_pref_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "viridis" => Self::Viridis,
            "magma" => Self::Magma,
            "monochrome" | "mono" => Self::Monochrome,
            _ => Self::SpectraDark,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::SpectraDark => Self::Viridis,
            Self::Viridis => Self::Magma,
            Self::Magma => Self::Monochrome,
            Self::Monochrome => Self::SpectraDark,
        }
    }
}

/// Display-only spectrogram time/frequency resolution & adaptive sparse ridge mode (`V08`, Priority 6.2).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SpectrogramResolution {
    #[default]
    Balanced,
    FinePitch,
    FastTransient,
    AdaptiveSparse,
}

impl SpectrogramResolution {
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Balanced => "Bal",
            Self::FinePitch => "FineHz",
            Self::FastTransient => "FastT",
            Self::AdaptiveSparse => "Sparse",
        }
    }

    pub const fn as_pref_str(self) -> &'static str {
        match self {
            Self::Balanced => "balanced",
            Self::FinePitch => "fine_pitch",
            Self::FastTransient => "fast_transient",
            Self::AdaptiveSparse => "adaptive_sparse",
        }
    }

    pub fn from_pref_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "fine_pitch" | "fine" => Self::FinePitch,
            "fast_transient" | "fast" => Self::FastTransient,
            "adaptive_sparse" | "sparse" => Self::AdaptiveSparse,
            _ => Self::Balanced,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Balanced => Self::FinePitch,
            Self::FinePitch => Self::FastTransient,
            Self::FastTransient => Self::AdaptiveSparse,
            Self::AdaptiveSparse => Self::Balanced,
        }
    }

    pub fn fft_size_for(self, sample_rate: u32) -> usize {
        let base = SpectrogramTileKey::recommended_fft_size(sample_rate);
        match self {
            Self::Balanced => base,
            Self::FinePitch => (base * 4).clamp(1024, 16_384),
            Self::FastTransient => (base / 4).clamp(128, 2048),
            Self::AdaptiveSparse => (base * 2).clamp(512, 8192),
        }
    }
}

/// Complete cache identity for a rendered spectrogram tile.
/// Display-only playhead movement never changes this key, so panning/playback
/// redraws require zero FFT recomputation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpectrogramTileKey {
    pub artifact_id: u64,
    pub sample_rate: u32,
    pub channel: u16,
    pub frame_start: usize,
    pub frame_end: usize,
    pub fft_size: usize,
    pub width: u32,
    pub height: u32,
    pub max_hz_milli: u32,
    pub floor_db_deci: i16,
    pub scale: FrequencyScale,
    pub color_map: SpectrogramColorMap,
    pub resolution: SpectrogramResolution,
}

impl SpectrogramTileKey {
    pub fn max_hz(self) -> f32 {
        (self.max_hz_milli as f32 / 1000.0).max(150.0)
    }

    pub fn floor_db(self) -> f32 {
        if self.floor_db_deci == 0 {
            SPECTRUM_BOTTOM
        } else {
            (f32::from(self.floor_db_deci) / 10.0).clamp(-120.0, -35.0)
        }
    }

    pub fn floor_db_to_deci(floor_db: f32) -> i16 {
        let clamped = if floor_db.is_finite() {
            floor_db.clamp(-120.0, -35.0)
        } else {
            SPECTRUM_BOTTOM
        };
        (clamped * 10.0).round() as i16
    }

    pub fn recommended_fft_size(sample_rate: u32) -> usize {
        (sample_rate as usize / 24)
            .next_power_of_two()
            .clamp(256, 8192)
    }
}

/// Upper per-axis dimension ceiling for a single spectrogram tile.
pub const MAX_SPECTROGRAM_TILE_DIM: u32 = 4096;
/// Upper total-pixel budget (`1,048,576` pixels = `4 MiB` RGBA) for a single spectrogram tile.
pub const MAX_SPECTROGRAM_TILE_PIXELS: usize = 1_048_576;

fn clamped_spectrogram_tile_dims(key: &SpectrogramTileKey) -> (usize, usize, usize) {
    let mut width = key.width.clamp(1, MAX_SPECTROGRAM_TILE_DIM) as usize;
    let mut height = key.height.clamp(1, MAX_SPECTROGRAM_TILE_DIM) as usize;
    if width
        .checked_mul(height)
        .is_none_or(|px| px > MAX_SPECTROGRAM_TILE_PIXELS)
    {
        width = width.min(1024);
        height = (MAX_SPECTROGRAM_TILE_PIXELS / width.max(1)).clamp(1, height);
    }
    let pixels = width.checked_mul(height).unwrap_or(1);
    (width, height, pixels)
}

/// Immutable cached spectrogram tile ready for GPU upload or direct canvas painting.
#[derive(Clone, Debug)]
pub struct SpectrogramTile {
    pub key: SpectrogramTileKey,
    pub nyquist_hz: f32,
    pub dbfs: Arc<[f32]>,
    pub rgba: Arc<[u8]>,
}

impl SpectrogramTile {
    pub fn approx_bytes(&self) -> usize {
        self.dbfs
            .len()
            .saturating_mul(std::mem::size_of::<f32>())
            .saturating_add(self.rgba.len())
    }
}

fn fill_fft_grid(
    samples: &[f32],
    start: usize,
    slice_len: usize,
    key: &SpectrogramTileKey,
    n: usize,
) -> Vec<f32> {
    let sample_rate = key.sample_rate;
    let (width, height, pixels) = clamped_spectrogram_tile_dims(key);
    let max_hz = key.max_hz();
    let scale = key.scale;
    let floor_db = key.floor_db();
    let nyquist_hz = sample_rate as f32 * 0.5;
    let window: Vec<f32> = (0..n)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())
        .collect();
    let norm = 2.0 / window.iter().sum::<f32>();
    let hz_to_bin = n as f32 / sample_rate as f32;
    let bands: Vec<Option<std::ops::Range<usize>>> = (0..height)
        .map(|y| {
            let f_lo = y_frac_to_freq_hz((height - 1 - y) as f32 / height as f32, max_hz, scale);
            let f_hi = y_frac_to_freq_hz((height - y) as f32 / height as f32, max_hz, scale);
            if f_lo >= nyquist_hz {
                return None;
            }
            let lo = (f_lo * hz_to_bin).ceil() as usize;
            let hi = (f_hi.min(nyquist_hz) * hz_to_bin).ceil() as usize;
            let b_start = lo.min(n / 2);
            Some(b_start..hi.max(b_start + 1).min(n / 2 + 1))
        })
        .collect();

    let mut dbfs = vec![floor_db; pixels];
    let fft = FftPlanner::<f32>::new().plan_fft_forward(n);
    let mut block = vec![Complex32::default(); n];
    let mut scratch = vec![Complex32::default(); fft.get_inplace_scratch_len()];
    let denom = (2_u128 * (width as u128)).max(1);

    for col in 0..width {
        let numer = (2_u128 * (col as u128) + 1).saturating_mul(slice_len as u128);
        let offset = usize::try_from(numer / denom).unwrap_or(slice_len);
        let center = start.saturating_add(offset);
        for (k, v) in block.iter_mut().enumerate() {
            let x = center
                .saturating_add(k)
                .checked_sub(n / 2)
                .and_then(|i| samples.get(i))
                .copied()
                .filter(|s| s.is_finite())
                .unwrap_or(0.0);
            *v = Complex32::new(window[k] * x, 0.0);
        }
        fft.process_with_scratch(&mut block, &mut scratch);
        for (y, maybe_band) in bands.iter().enumerate() {
            if let Some(band) = maybe_band {
                let peak = band
                    .clone()
                    .map(|i| {
                        let endpoint_scale = if i == 0 || i == n / 2 { 0.5 } else { 1.0 };
                        block[i].norm() * endpoint_scale
                    })
                    .fold(0_f32, f32::max);
                dbfs[y * width + col] = to_dbfs(peak * norm);
            } else {
                dbfs[y * width + col] = f32::NAN;
            }
        }
    }
    dbfs
}

/// Compute a single spectrogram tile over `[key.frame_start, key.frame_end)` of `samples`.
/// Uses the same Hann-window amplitude normalization and above-Nyquist `NaN` contract as `Spectrum`,
/// with optional multi-resolution band fusion and sparse peak ridge sharpening (`AdaptiveSparse`).
pub fn compute_spectrogram_tile(samples: &[f32], key: SpectrogramTileKey) -> SpectrogramTile {
    let (width, height, pixels) = clamped_spectrogram_tile_dims(&key);
    let rgba_cap = pixels.checked_mul(4).unwrap_or(4);
    let nyquist_hz = key.sample_rate as f32 * 0.5;
    let max_hz = key.max_hz();
    let floor_db = key.floor_db();
    let start = key.frame_start.min(samples.len());
    let end = key.frame_end.clamp(start, samples.len());
    let slice_len = end.saturating_sub(start);

    if slice_len == 0 || key.sample_rate == 0 {
        let dbfs = vec![floor_db; pixels];
        let mut rgba = Vec::with_capacity(rgba_cap);
        let [r, g, b] = spectrum_color_rgb_mapped(floor_db, floor_db, key.color_map);
        for _ in 0..pixels {
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
        return SpectrogramTile {
            key,
            nyquist_hz,
            dbfs: Arc::from(dbfs),
            rgba: Arc::from(rgba),
        };
    }

    let n = key
        .fft_size
        .clamp(64, 16_384)
        .next_power_of_two()
        .clamp(64, 16_384);
    let mut dbfs = fill_fft_grid(samples, start, slice_len, &key, n);

    if key.resolution == SpectrogramResolution::AdaptiveSparse {
        // Multi-resolution fusion + sparse harmonic ridge sharpening (strictly display-only):
        // blend a fast transient grid above 1.2 kHz and attenuate non-local-maximum side skirts.
        let n_fast = (n / 4).next_power_of_two().clamp(128, 2048);
        if n_fast < n {
            let fast_grid = fill_fft_grid(samples, start, slice_len, &key, n_fast);
            for y in 0..height {
                let f_mid =
                    y_frac_to_freq_hz((height - y) as f32 / height as f32, max_hz, key.scale);
                let fast_w = ((f_mid - 700.0) / 1500.0).clamp(0.0, 0.72);
                if fast_w > 0.01 {
                    for col in 0..width {
                        let a = dbfs[y * width + col];
                        let b = fast_grid[y * width + col];
                        if a.is_finite() && b.is_finite() {
                            dbfs[y * width + col] = (1.0 - fast_w) * a + fast_w * b;
                        }
                    }
                }
            }
        }
        let prev_grid = dbfs.clone();
        for col in 0..width {
            let mut col_max = floor_db;
            for y in 0..height {
                let v = prev_grid[y * width + col];
                if v.is_finite() && v > col_max {
                    col_max = v;
                }
            }
            for y in 0..height {
                let v = prev_grid[y * width + col];
                if !v.is_finite() {
                    continue;
                }
                let up = if y > 0 {
                    prev_grid[(y - 1) * width + col]
                } else {
                    floor_db
                };
                let dn = if y + 1 < height {
                    prev_grid[(y + 1) * width + col]
                } else {
                    floor_db
                };
                let is_ridge =
                    (!up.is_finite() || v >= up - 1.5) && (!dn.is_finite() || v >= dn - 1.5);
                if !is_ridge || v < col_max - 24.0 {
                    dbfs[y * width + col] = (v - 9.0).max(floor_db);
                }
            }
        }
    }

    let mut rgba = Vec::with_capacity(rgba_cap);
    for &db in &dbfs {
        let [r, g, b] = spectrum_color_rgb_mapped(db, floor_db, key.color_map);
        rgba.extend_from_slice(&[r, g, b, 255]);
    }

    SpectrogramTile {
        key,
        nyquist_hz,
        dbfs: Arc::from(dbfs),
        rgba: Arc::from(rgba),
    }
}

/// Bounded LRU spectrogram tile cache with explicit tile-count and byte budgets.
pub struct SpectrogramTileCache {
    max_tiles: usize,
    max_bytes: usize,
    current_bytes: usize,
    entries: HashMap<SpectrogramTileKey, Arc<SpectrogramTile>>,
    order: VecDeque<SpectrogramTileKey>,
    fft_compute_count: u64,
    cache_hits: u64,
}

impl SpectrogramTileCache {
    /// Create a cache with explicit entry and byte limits (default GPUI budget: 64 tiles / 32 MiB).
    pub fn new(max_tiles: usize, max_bytes: usize) -> Self {
        Self {
            max_tiles: max_tiles.max(1),
            max_bytes: max_bytes.max(1024),
            current_bytes: 0,
            entries: HashMap::new(),
            order: VecDeque::new(),
            fft_compute_count: 0,
            cache_hits: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn current_bytes(&self) -> usize {
        self.current_bytes
    }

    pub fn fft_compute_count(&self) -> u64 {
        self.fft_compute_count
    }

    pub fn cache_hits(&self) -> u64 {
        self.cache_hits
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.current_bytes = 0;
    }

    /// Look up an already-computed tile without triggering any FFT work.
    pub fn get(&mut self, key: &SpectrogramTileKey) -> Option<Arc<SpectrogramTile>> {
        let tile = self.entries.get(key).cloned()?;
        self.touch(*key);
        self.cache_hits += 1;
        Some(tile)
    }

    /// Retrieve a cached tile or compute & cache it on miss.
    pub fn get_or_compute(
        &mut self,
        samples: &[f32],
        key: SpectrogramTileKey,
    ) -> Arc<SpectrogramTile> {
        if let Some(hit) = self.get(&key) {
            return hit;
        }
        let tile = Arc::new(compute_spectrogram_tile(samples, key));
        self.insert_computed(tile.clone());
        tile
    }

    /// Insert a tile computed on a background worker thread and increment `fft_compute_count`.
    pub fn insert_computed(&mut self, tile: Arc<SpectrogramTile>) {
        self.fft_compute_count = self.fft_compute_count.saturating_add(1);
        self.insert(tile);
    }

    /// Insert a precomputed tile while enforcing LRU budgets.
    pub fn insert(&mut self, tile: Arc<SpectrogramTile>) {
        let key = tile.key;
        if let Some(prev) = self.entries.remove(&key) {
            self.current_bytes = self.current_bytes.saturating_sub(prev.approx_bytes());
            self.order.retain(|k| k != &key);
        }
        let tile_bytes = tile.approx_bytes();
        self.entries.insert(key, tile);
        self.order.push_back(key);
        self.current_bytes = self.current_bytes.saturating_add(tile_bytes);
        self.evict_to_budget();
    }

    fn touch(&mut self, key: SpectrogramTileKey) {
        if self.order.back() == Some(&key) {
            return;
        }
        self.order.retain(|k| k != &key);
        self.order.push_back(key);
    }

    fn evict_to_budget(&mut self) {
        while self.entries.len() > self.max_tiles || self.current_bytes > self.max_bytes {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest) {
                self.current_bytes = self.current_bytes.saturating_sub(removed.approx_bytes());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    fn sine_wave(rate: u32, freq_hz: f32, amp: f32, secs: f32) -> Vec<f32> {
        let n = (rate as f32 * secs).round() as usize;
        (0..n)
            .map(|i| amp * (TAU * freq_hz * i as f32 / rate as f32).sin())
            .collect()
    }

    #[test]
    fn peak_dbfs_and_half_amplitude_scale_accurately() {
        let full = sine_wave(48_000, 1000.0, 1.0, 0.25);
        let half = sine_wave(48_000, 1000.0, 0.5, 0.25);
        let v_full = Visual::measure(&full, 48_000);
        let v_half = Visual::measure(&half, 48_000);

        let max_db = |s: &Spectrum| {
            s.dbfs
                .iter()
                .copied()
                .filter(|v| v.is_finite())
                .fold(f32::NEG_INFINITY, f32::max)
        };
        let db_full = max_db(&v_full.spectrum);
        let db_half = max_db(&v_half.spectrum);
        assert!(
            db_full.abs() < 0.75,
            "full-scale 1 kHz sine should read near 0 dBFS, got {db_full}"
        );
        let diff = db_full - db_half;
        assert!(
            (diff - 6.0206).abs() < 0.15,
            "half amplitude must drop ~6.02 dB, got {diff}"
        );
    }

    #[test]
    fn impulses_and_tones_hold_calibration_across_sample_rates() {
        for &rate in &[8_000_u32, 44_100, 48_000, 96_000] {
            let tone_hz = if rate == 8_000 { 1_000.0 } else { 2_000.0 };
            let wave = sine_wave(rate, tone_hz, 0.5, 0.2);
            let spec = Spectrum::measure_range(&wave, rate, 12_000.0);
            let peaks = measure_peaks(&wave);
            assert!(!peaks.is_empty());

            // For 8 kHz (Nyquist 4 kHz), rows above 4 kHz up to 12 kHz MUST be marked NaN (unavailable).
            if rate == 8_000 {
                let top_row = &spec.dbfs[0..spec.width];
                assert!(
                    top_row.iter().all(|v| v.is_nan()),
                    "above-Nyquist rows at 8 kHz must be marked NaN"
                );
                assert_eq!(spectrum_color_rgb(f32::NAN), [36, 36, 44]);
            }

            // Locate expected row for tone_hz in [0, 12_000]
            let expected_y = ((1.0 - tone_hz / 12_000.0) * SPECTRUM_H as f32) as usize;
            let mid_col = spec.width / 2;
            let mut best_y = 0;
            let mut best_db = f32::NEG_INFINITY;
            for y in 0..SPECTRUM_H {
                let v = spec.dbfs[y * spec.width + mid_col];
                if v.is_finite() && v > best_db {
                    best_db = v;
                    best_y = y;
                }
            }
            assert!(
                best_y.abs_diff(expected_y) <= 2,
                "rate {rate}: expected peak near row {expected_y}, got {best_y} ({best_db:.2} dBFS)"
            );
            assert!(
                (best_db - (-6.02)).abs() < 1.0,
                "rate {rate}: expected ~-6.02 dBFS for 0.5 amp sine, got {best_db:.2}"
            );
        }

        // Single impulse preserves peak visibility across downsampling.
        let mut imp = vec![0.0_f32; 48_000];
        imp[12_345] = 0.9;
        let peaks = measure_peaks(&imp);
        let max_peak = peaks.iter().map(|&(_, hi)| hi).fold(0.0_f32, f32::max);
        assert!((max_peak - 0.9).abs() < 1e-6);
    }

    #[test]
    fn mel_scale_floor_and_cursor_measurement_roundtrip_cleanly() {
        for scale in [
            FrequencyScale::Linear,
            FrequencyScale::Log,
            FrequencyScale::Mel,
        ] {
            let hz = y_frac_to_freq_hz(0.55, 16_000.0, scale);
            let frac = freq_hz_to_y_frac(hz, 16_000.0, scale);
            assert!(
                (frac - 0.55).abs() < 1e-3,
                "scale {scale:?} failed roundtrip: {hz} Hz -> {frac}"
            );
        }
        let wave = sine_wave(48_000, 440.0, 0.5, 0.25);
        let cur = measure_cursor_at(&wave, 48_000, 0.10, Some(440.0)).unwrap();
        assert_eq!(cur.frame_idx, 4_800);
        assert_eq!(cur.midi_note, Some(69));
        assert_eq!(cur.note_name.as_deref(), Some("A4"));
        assert!(cur.cents_offset.unwrap().abs() < 0.05);
        assert!(!cur.above_nyquist);
        assert!(
            (cur.window_peak_dbfs - (-6.02)).abs() < 0.25,
            "expected ~-6.02 dBFS peak, got {}",
            cur.window_peak_dbfs
        );
        let above = measure_cursor_at(&wave, 8_000, 0.05, Some(6_500.0)).unwrap();
        assert!(above.above_nyquist);
        assert!(above.midi_note.is_none());
    }

    #[test]
    fn tile_cache_does_zero_ffts_on_playhead_redraw_and_enforces_lru_eviction() {
        let wave = sine_wave(48_000, 880.0, 0.5, 0.5);
        let key_a = SpectrogramTileKey {
            artifact_id: 1,
            sample_rate: 48_000,
            channel: 0,
            frame_start: 0,
            frame_end: wave.len(),
            fft_size: 2048,
            width: 128,
            height: 64,
            max_hz_milli: 12_000_000,
            floor_db_deci: -900,
            scale: FrequencyScale::Linear,
            color_map: SpectrogramColorMap::SpectraDark,
            resolution: SpectrogramResolution::Balanced,
        };
        let mut cache = SpectrogramTileCache::new(2, 512 * 1024);
        let tile1 = cache.get_or_compute(&wave, key_a);
        assert_eq!(cache.fft_compute_count(), 1);
        assert_eq!(tile1.rgba.len(), 128 * 64 * 4);

        // Simulate 100 playhead-only redraws: same tile key -> 0 additional FFTs.
        for _ in 0..100 {
            let hit = cache.get_or_compute(&wave, key_a);
            assert!(Arc::ptr_eq(&tile1, &hit));
        }
        assert_eq!(cache.fft_compute_count(), 1);
        assert_eq!(cache.cache_hits(), 100);

        // Insert 3 distinct tiles into max_tiles=2 cache -> LRU evicts oldest, keeping <= 2 tiles.
        let mut key_b = key_a;
        key_b.artifact_id = 2;
        let mut key_c = key_a;
        key_c.artifact_id = 3;
        cache.get_or_compute(&wave, key_b);
        cache.get_or_compute(&wave, key_c);
        assert_eq!(cache.len(), 2);
        assert!(cache.current_bytes() <= 512 * 1024);
        assert!(cache.get(&key_a).is_none(), "oldest tile should be evicted");
        assert!(cache.get(&key_b).is_some());
        assert!(cache.get(&key_c).is_some());
    }

    #[test]
    fn extreme_sample_rate_and_non_finite_inputs_stay_bounded_and_finite() {
        assert!(to_dbfs(f32::NAN).is_finite());
        assert!(to_dbfs(f32::INFINITY).is_finite());
        assert!(hz_to_mel(f32::INFINITY).is_finite());
        assert!(mel_to_hz(1.0e6).is_finite());

        let dirty = [
            f32::NAN,
            f32::INFINITY,
            1.0e-40_f32,
            0.25_f32,
            f32::NEG_INFINITY,
        ];
        let spec = Spectrum::measure(&dirty, u32::MAX);
        assert_eq!(spec.dbfs.len(), spec.width * SPECTRUM_H);
        assert_eq!(spec.to_rgba8().len(), spec.width * SPECTRUM_H * 4);

        let cur_nan = measure_cursor_at(&dirty, u32::MAX, 0.0, Some(f32::NAN)).unwrap();
        assert_eq!(cur_nan.sample_value, 0.0);
        assert!(cur_nan.window_rms_dbfs.is_finite());
        assert!(cur_nan.window_peak_dbfs.is_finite());
        assert!(cur_nan.freq_hz.is_none());
    }

    #[test]
    fn oversized_fft_and_tile_dimensions_clamp_without_overflow_or_oom() {
        let base_key = SpectrogramTileKey {
            artifact_id: 1,
            sample_rate: 48_000,
            channel: 0,
            frame_start: 0,
            frame_end: 256,
            fft_size: 256,
            width: 4,
            height: 4,
            max_hz_milli: 12_000_000,
            floor_db_deci: -900,
            scale: FrequencyScale::Linear,
            color_map: SpectrogramColorMap::SpectraDark,
            resolution: SpectrogramResolution::Balanced,
        };
        let tile_fft_max = compute_spectrogram_tile(
            &[0.5_f32; 256],
            SpectrogramTileKey {
                fft_size: usize::MAX,
                ..base_key
            },
        );
        assert_eq!(tile_fft_max.dbfs.len(), 16);
        assert_eq!(tile_fft_max.rgba.len(), 64);

        let tile_dim_max = compute_spectrogram_tile(
            &[0.5_f32; 64],
            SpectrogramTileKey {
                frame_end: 64,
                width: u32::MAX,
                height: u32::MAX,
                ..base_key
            },
        );
        assert_eq!(tile_dim_max.dbfs.len(), MAX_SPECTROGRAM_TILE_PIXELS);
        assert_eq!(tile_dim_max.rgba.len(), MAX_SPECTROGRAM_TILE_PIXELS * 4);
    }
}
