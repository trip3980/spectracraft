// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Blind single-signal acoustic measurement and signature extraction spoke.
use super::*;

pub(super) fn measure_single_signal_blind(samples: &[f32], rate: u32) -> Result<BlindMetrics> {
    if samples.is_empty() || !(8_000..=384_000).contains(&rate) {
        return Err("Technical report requires non-empty mono audio at 8–384 kHz".into());
    }
    let fs = f64::from(rate);
    let n = samples.len();
    let duration_s = n as f64 / fs;

    // 1. Time-domain DC, RMS, peak, clipping
    let mut sum = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut peak = 0.0_f64;
    let mut clipped_samples = 0usize;
    for &s in samples {
        let v = if s.is_finite() { f64::from(s) } else { 0.0 };
        sum += v;
        sum_sq += v * v;
        let av = v.abs();
        if av > peak {
            peak = av;
        }
        if av >= 0.999 {
            clipped_samples += 1;
        }
    }
    let dc_offset = sum / n as f64;
    let dc_offset_dbfs = db_from_amp(dc_offset.abs());
    let dc_present = dc_offset.abs() >= 1.5e-3;
    let rms = (sum_sq / n as f64).sqrt();
    let rms_dbfs = db_from_amp(rms);
    let sample_peak_dbfs = db_from_amp(peak);
    let crest_factor_db = (sample_peak_dbfs - rms_dbfs).max(0.0);
    let clipping_present = clipped_samples >= 3 || peak >= 0.9995;

    // 2. ITU-R BS.1770-4 integrated loudness & 4x oversampled true peak
    let loudness = acoustics_physics::measure_loudness_bs1770(&[samples], rate);
    let true_peak_dbtp = loudness.true_peak_dbtp;
    let integrated_lufs = loudness.integrated_lufs;

    // 3. Bedroom Translator blind profile (noise floor, hum detection, RT60 estimate)
    let (_, bedroom_profile) = translation_layer::condition_bedroom_for_analysis(samples, rate);
    let hum_50hz_db = probe_narrowband_tone_db(samples, fs, 50.0);
    let hum_60hz_db = probe_narrowband_tone_db(samples, fs, 60.0);

    // 4. Short-frame envelope for dynamic range, dropouts, clicks, and tail decay
    // Audit R17: Safely bound window to [1, n] so buffers shorter than 128 frames never panic.
    let frame_len = ((0.020 * fs).round() as usize).max(128).min(n).max(1);
    let frame_hop = (frame_len / 2).max(1);
    let mut frame_rms_db = Vec::new();
    let mut pos = 0usize;
    while pos + frame_len <= n {
        let ms = samples[pos..pos + frame_len]
            .iter()
            .map(|&s| {
                let v = if s.is_finite() { f64::from(s) } else { 0.0 };
                v * v
            })
            .sum::<f64>()
            / frame_len as f64;
        frame_rms_db.push(db_from_power(ms));
        pos += frame_hop;
    }
    if frame_rms_db.is_empty() {
        frame_rms_db.push(rms_dbfs);
    }

    let mut sorted_frames = frame_rms_db.clone();
    sorted_frames.sort_by(f64::total_cmp);
    let p10 = sorted_frames
        [((sorted_frames.len() as f64 * 0.10).floor() as usize).min(sorted_frames.len() - 1)];
    let p95 = sorted_frames
        [((sorted_frames.len() as f64 * 0.95).floor() as usize).min(sorted_frames.len() - 1)];
    let active_thresh = (p95 - 30.0).max(-72.0);
    let active_sorted: Vec<f64> = sorted_frames
        .iter()
        .copied()
        .filter(|&v| v >= active_thresh)
        .collect();
    let dynamic_range_db = if active_sorted.len() >= 4 {
        let lo = active_sorted[active_sorted.len() / 10];
        let hi = active_sorted[(active_sorted.len() * 95) / 100];
        (hi - lo).max(0.0)
    } else {
        (p95 - p10).max(0.0)
    };

    // Dropout detection: sudden abrupt > 24 dB drop out of a steady sustained region followed
    // by an abrupt recovery to a comparable level (distinguishes genuine buffer/splice dropouts
    // from natural musical rests where a plucked note decays smoothly downward before silence).
    let mut dropout_count = 0usize;
    if frame_rms_db.len() >= 7 {
        let mut i = 3usize;
        while i + 3 < frame_rms_db.len() {
            let l_prev = frame_rms_db[i - 3];
            let l_edge = frame_rms_db[i - 2];
            let r_edge = frame_rms_db[i + 2];
            let r_next = frame_rms_db[i + 3];
            let left = l_prev.min(l_edge);
            let right = r_edge.min(r_next);
            let anchor = left.min(right);
            // A genuine buffer/splice dropout interrupts a steady sustained region and resumes
            // at a comparable steady level, rather than smoothly fading monotonically into a
            // musical rest before a brand-new plucked note attack.
            let pre_steady = (l_prev - l_edge).abs() <= 2.5;
            let post_steady = (r_next - r_edge).abs() <= 3.0;
            let post_matched = (r_edge - l_edge).abs() <= 6.0;
            let monotonic_fade = l_prev > l_edge + 1.0
                && l_edge > frame_rms_db[i - 1] + 2.0
                && frame_rms_db[i - 1] > frame_rms_db[i] + 2.0;
            let abrupt_drop = frame_rms_db[i] < anchor - 24.0;
            if anchor > active_thresh + 8.0
                && pre_steady
                && post_steady
                && post_matched
                && !monotonic_fade
                && abrupt_drop
            {
                dropout_count += 1;
                i += 3;
                continue;
            }
            i += 1;
        }
    }

    // Click / impulse transient detection using 2nd-difference ratio against local RMS
    // (ignores smooth musical transients and high-frequency sine waves by normalizing against
    // local derivative envelope in a 10 ms neighborhood).
    let mut click_count = 0usize;
    if n >= 66 {
        let d2: Vec<f64> = (1..n - 1)
            .map(|i| {
                let a = if samples[i - 1].is_finite() {
                    f64::from(samples[i - 1])
                } else {
                    0.0
                };
                let b = if samples[i].is_finite() {
                    f64::from(samples[i])
                } else {
                    0.0
                };
                let c = if samples[i + 1].is_finite() {
                    f64::from(samples[i + 1])
                } else {
                    0.0
                };
                (c - 2.0 * b + a).abs()
            })
            .collect();
        let block = ((0.010 * fs).round() as usize).max(64).min(d2.len()).max(1);
        let mut b_start = 0usize;
        while b_start + block <= d2.len() {
            let slice = &d2[b_start..b_start + block];
            let mean = slice.iter().sum::<f64>() / block as f64;
            let max_v = slice.iter().copied().fold(0.0_f64, f64::max);
            // A genuine single-sample digital click has peak 2nd-diff >> 22x local mean & > 0.08 full scale
            if max_v > 0.08 && max_v > mean.max(1e-5) * 22.0 {
                click_count += 1;
            }
            b_start += block;
        }
    }

    // Tail decay (last 5% of signal vs peak active RMS)
    let tail_start = (frame_rms_db.len() * 95) / 100;
    let tail_decay_dbfs = if tail_start < frame_rms_db.len() {
        frame_rms_db[tail_start..].iter().sum::<f64>()
            / (frame_rms_db.len() - tail_start).max(1) as f64
    } else {
        rms_dbfs
    };

    // 5. STFT spectral balance, 1/3-octave spectrum, stationary noise ratio, shimmer & upper-band coherence
    let nfft = if rate > 48_000 {
        4096_usize
    } else {
        2048_usize
    };
    let hop = nfft / 2;
    let n_bins = nfft / 2 + 1;
    let bin_hz = fs / nfft as f64;
    let win: Vec<f64> = (0..nfft)
        .map(|i| 0.5 * (1.0 - (TAU * i as f64 / nfft as f64).cos()))
        .collect();
    let win_pow_sum: f64 = win.iter().map(|w| w * w).sum::<f64>().max(1.0);
    let fft = FftPlanner::<f64>::new().plan_fft_forward(nfft);
    let mut fft_buf = vec![Complex::new(0.0_f64, 0.0_f64); nfft];

    let n_frames = if n >= nfft { (n - nfft) / hop + 1 } else { 1 };
    let mut avg_psd = vec![0.0_f64; n_bins];
    let mut frame_hi_env = Vec::with_capacity(n_frames);
    let mut prev_phase = vec![0.0_f64; n_bins];
    let mut prev_dphase = vec![0.0_f64; n_bins];
    let mut coherence_sum = 0.0_f64;
    let mut coherence_frames = 0usize;

    let has_upper_band = fs * 0.5 > 4_000.0 + bin_hz && n_bins >= 3;
    let hi_lo = ((4_000.0 / bin_hz).ceil() as usize).clamp(1, n_bins.saturating_sub(2).max(1));
    let hi_hi =
        ((16_000.0 / bin_hz).floor() as usize).clamp(hi_lo, n_bins.saturating_sub(2).max(hi_lo));

    for f_idx in 0..n_frames {
        let start = f_idx * hop;
        for i in 0..nfft {
            let s = samples.get(start + i).copied().unwrap_or(0.0);
            let v = if s.is_finite() { f64::from(s) } else { 0.0 };
            fft_buf[i] = Complex::new(v * win[i], 0.0);
        }
        fft.process(&mut fft_buf);
        let mut hi_e = 0.0_f64;
        let mut coh_re = 0.0_f64;
        let mut coh_im = 0.0_f64;
        let mut coh_w = 0.0_f64;

        for k in 0..n_bins {
            let mag2 = fft_buf[k].norm_sqr();
            let scale = if k == 0 || k == n_bins - 1 { 1.0 } else { 2.0 };
            let p = scale * mag2 / (nfft as f64 * win_pow_sum);
            avg_psd[k] += p;

            if has_upper_band && k >= hi_lo && k <= hi_hi {
                hi_e += p;
                let ph = fft_buf[k].arg();
                if f_idx >= 1 {
                    let mut dp = ph - prev_phase[k];
                    while dp > std::f64::consts::PI {
                        dp -= TAU;
                    }
                    while dp < -std::f64::consts::PI {
                        dp += TAU;
                    }
                    if f_idx >= 2 {
                        let ddp = dp - prev_dphase[k];
                        let w_bin = p.sqrt();
                        coh_re += w_bin * ddp.cos();
                        coh_im += w_bin * ddp.sin();
                        coh_w += w_bin;
                    }
                    prev_dphase[k] = dp;
                }
                prev_phase[k] = ph;
            }
        }
        frame_hi_env.push(hi_e.sqrt());
        if has_upper_band && f_idx >= 2 && coh_w > 1e-10 {
            coherence_sum += (coh_re * coh_re + coh_im * coh_im).sqrt() / coh_w;
            coherence_frames += 1;
        }
    }

    for v in &mut avg_psd {
        *v /= n_frames.max(1) as f64;
    }

    // Band energies (sum of PSD power inside each frequency band -> dBFS)
    let band_power = |f_lo: f64, f_hi: f64| -> f64 {
        let mut total = 0.0_f64;
        for (k, &p) in avg_psd.iter().enumerate().skip(1) {
            let hz = k as f64 * bin_hz;
            if hz >= f_lo && hz < f_hi {
                total += p;
            }
        }
        total
    };
    let low_band_dbfs = db_from_power(band_power(20.0, 250.0));
    let mid_band_dbfs = db_from_power(band_power(250.0, 2_000.0));
    let presence_band_dbfs = db_from_power(band_power(2_000.0, 6_000.0));
    let air_band_dbfs = db_from_power(band_power(6_000.0, (fs * 0.49).min(20_000.0)));

    // Spectral centroid
    let mut cent_num = 0.0_f64;
    let mut cent_den = 0.0_f64;
    for (k, &p) in avg_psd.iter().enumerate().skip(1) {
        let hz = k as f64 * bin_hz;
        cent_num += hz * p;
        cent_den += p;
    }
    let centroid_hz = if cent_den > 1e-24 {
        cent_num / cent_den
    } else {
        0.0
    };

    // 1/3-octave band levels (dBFS); bands entirely at or above Nyquist report -120.0 dBFS floor.
    let nyquist = fs * 0.5;
    let third_oct_factor = 2.0_f64.powf(1.0 / 6.0);
    let mut third_octave_dbfs = Vec::with_capacity(THIRD_OCTAVE_CENTERS_HZ.len());
    for &fc in &THIRD_OCTAVE_CENTERS_HZ {
        let f_lo = fc / third_oct_factor;
        let f_hi = fc * third_oct_factor;
        if f_lo >= nyquist {
            third_octave_dbfs.push(-120.0);
            continue;
        }
        let mut p_sum = 0.0_f64;
        let mut hits = 0usize;
        for (k, &p) in avg_psd.iter().enumerate().skip(1) {
            let hz = k as f64 * bin_hz;
            if hz >= f_lo && hz <= f_hi && hz <= nyquist {
                p_sum += p;
                hits += 1;
            }
        }
        if hits == 0 {
            if fc >= nyquist {
                third_octave_dbfs.push(-120.0);
                continue;
            }
            let nearest = ((fc / bin_hz).round() as usize).clamp(1, n_bins - 1);
            p_sum = avg_psd[nearest];
        }
        third_octave_dbfs.push(db_from_power(p_sum));
    }

    // Body resonance prominence at 100 Hz (index 6) and 200 Hz (index 9) relative to flanking
    // 1/3-octave bands (strictly blind — computed solely on this single buffer!).
    // 100 Hz flanks: 63 Hz (idx 4) & 160 Hz (idx 8)
    // 200 Hz flanks: 160 Hz (idx 8) & 315 Hz (idx 11)
    let flank_100 = 0.5 * (third_octave_dbfs[4] + third_octave_dbfs[8]);
    let body_100hz_prominence_db = third_octave_dbfs[6] - flank_100;
    let flank_200 = 0.5 * (third_octave_dbfs[8] + third_octave_dbfs[11]);
    let body_200hz_prominence_db = third_octave_dbfs[9] - flank_200;

    // Upper-band shimmer / modulation index (coefficient of variation of 4-16 kHz amplitude envelope)
    let active_hi: Vec<f64> = frame_hi_env.iter().copied().filter(|&v| v > 1e-6).collect();
    let upper_band_shimmer_index = if active_hi.len() >= 4 {
        let mean = active_hi.iter().sum::<f64>() / active_hi.len() as f64;
        let var = active_hi
            .iter()
            .map(|&v| (v - mean) * (v - mean))
            .sum::<f64>()
            / active_hi.len() as f64;
        (var.sqrt() / mean.max(1e-12)).clamp(0.0, 2.0)
    } else {
        0.0
    };
    let upper_band_phase_coherence = if coherence_frames > 0 {
        (coherence_sum / coherence_frames as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // Stationary noise ratio: ratio of 12th-percentile noise floor energy to total RMS energy
    let stationary_noise_ratio = 10.0_f64
        .powf((bedroom_profile.noise_floor_dbfs - rms_dbfs) / 10.0)
        .clamp(0.0, 1.0);

    // Parseval energy conservation check (diagnostic only — never modifies audio)
    let p_len = 4096_usize.min(n).max(16);
    let p_start = (n / 2).saturating_sub(p_len / 2);
    let p_slice = &samples[p_start..(p_start + p_len).min(n)];
    let (parseval_verified, parseval_max_rel_err) =
        match research_diagnostics::check_rustfft_real_frame_f32(p_slice) {
            Ok((full, one_sided)) => (
                full.passes && one_sided.passes,
                full.relative_error
                    .unwrap_or(0.0)
                    .max(one_sided.relative_error.unwrap_or(0.0)),
            ),
            Err(_) => (false, 1.0),
        };

    // 6. Strictly blind acoustic signature extraction (instrument, harmonic, spatial, room, mic)
    let signatures = extract_blind_signatures(
        samples,
        rate,
        &avg_psd,
        bin_hz,
        &third_octave_dbfs,
        &frame_rms_db,
        active_thresh,
        bedroom_profile.noise_floor_dbfs,
        bedroom_profile.estimated_snr_db,
        bedroom_profile.estimated_room_rt60_s,
        stationary_noise_ratio,
        click_count,
        upper_band_phase_coherence,
        body_100hz_prominence_db,
        body_200hz_prominence_db,
        low_band_dbfs,
        mid_band_dbfs,
        presence_band_dbfs,
        air_band_dbfs,
        centroid_hz,
        bedroom_profile.spectral_tilt_db_per_oct,
    );

    Ok(BlindMetrics {
        sample_rate: rate,
        samples: n,
        duration_s,
        rms_dbfs,
        sample_peak_dbfs,
        true_peak_dbtp,
        integrated_lufs,
        noise_floor_dbfs: bedroom_profile.noise_floor_dbfs,
        estimated_snr_db: bedroom_profile.estimated_snr_db,
        dynamic_range_db,
        crest_factor_db,
        dc_offset,
        dc_offset_dbfs,
        dc_present,
        clipped_samples,
        clipping_present,
        hum_50hz_db,
        hum_60hz_db,
        detected_mains_hum_hz: bedroom_profile.mains_hum_hz,
        stationary_noise_ratio,
        spectral_balance: SpectralBalance {
            centroid_hz,
            tilt_db_per_oct: bedroom_profile.spectral_tilt_db_per_oct,
            low_band_dbfs,
            mid_band_dbfs,
            presence_band_dbfs,
            air_band_dbfs,
        },
        third_octave_dbfs,
        body_100hz_prominence_db,
        body_200hz_prominence_db,
        upper_band_shimmer_index,
        upper_band_phase_coherence,
        dropout_count,
        click_count,
        estimated_rt60_s: bedroom_profile.estimated_room_rt60_s,
        tail_decay_dbfs,
        signatures,
        parseval_verified,
        parseval_max_rel_err,
    })
}
