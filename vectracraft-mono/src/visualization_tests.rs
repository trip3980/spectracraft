// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for `visualization` and stereo plane tile projection.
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
