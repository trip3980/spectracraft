// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Blind single-signal acoustic measurement and signature extraction spoke.
use super::*;

pub(super) fn measure_single_signal_blind(samples: &[f32], rate: u32) -> Result<BlindMetrics> {
    if samples.is_empty() || !(8_000..=192_000).contains(&rate) {
        return Err("Technical report requires non-empty mono audio at 8–192 kHz".into());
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

    // 1/3-octave band levels (dBFS)
    let third_oct_factor = 2.0_f64.powf(1.0 / 6.0);
    let mut third_octave_dbfs = Vec::with_capacity(THIRD_OCTAVE_CENTERS_HZ.len());
    for &fc in &THIRD_OCTAVE_CENTERS_HZ {
        let f_lo = fc / third_oct_factor;
        let f_hi = fc * third_oct_factor;
        let mut p_sum = 0.0_f64;
        let mut hits = 0usize;
        for (k, &p) in avg_psd.iter().enumerate().skip(1) {
            let hz = k as f64 * bin_hz;
            if hz >= f_lo && hz <= f_hi {
                p_sum += p;
                hits += 1;
            }
        }
        if hits == 0 {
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

/// Strictly blind single-buffer acoustic signature extractor.
/// Inspects ONLY the provided buffer and its own blind metrics — zero access to
/// pipeline settings, target rig specs, or any other audio buffer.
#[allow(clippy::too_many_arguments)]
pub(super) fn extract_blind_signatures(
    samples: &[f32],
    rate: u32,
    avg_psd: &[f64],
    bin_hz: f64,
    third_octave_dbfs: &[f64],
    frame_rms_db: &[f64],
    active_thresh: f64,
    noise_floor_dbfs: f64,
    estimated_snr_db: f64,
    estimated_rt60_s: Option<f64>,
    stationary_noise_ratio: f64,
    click_count: usize,
    upper_band_phase_coherence: f64,
    body_100hz_prominence_db: f64,
    body_200hz_prominence_db: f64,
    low_band_dbfs: f64,
    mid_band_dbfs: f64,
    presence_band_dbfs: f64,
    air_band_dbfs: f64,
    centroid_hz: f64,
    spectral_tilt_db_per_oct: f64,
) -> BlindSignatureProfile {
    let fs = f64::from(rate.max(8_000));
    let n = samples.len();

    // --- A. Spectral rolloff (95% cumulative power) & effective bandwidth (-30 dB edge) ---
    let total_pow: f64 = avg_psd.iter().skip(1).sum::<f64>().max(1e-24);
    let mut cum_pow = 0.0_f64;
    let mut spectral_rolloff_95_hz = 0.0_f64;
    for (k, &p) in avg_psd.iter().enumerate().skip(1) {
        cum_pow += p;
        if cum_pow >= 0.95 * total_pow {
            spectral_rolloff_95_hz = k as f64 * bin_hz;
            break;
        }
    }
    let peak_mid_3oct = third_octave_dbfs
        .iter()
        .skip(5)
        .take(16)
        .copied()
        .fold(-120.0_f64, f64::max);
    let mut effective_bandwidth_hz = 200.0_f64;
    for (&fc, &db) in THIRD_OCTAVE_CENTERS_HZ.iter().zip(third_octave_dbfs.iter()) {
        if db >= peak_mid_3oct - 30.0 {
            effective_bandwidth_hz = fc;
        }
    }

    // --- B. Voiced frame F0, HNR, odd/even harmonic ratio, and partial richness ---
    let f0_win = ((0.046 * fs).round() as usize)
        .clamp(512, 4096)
        .min(n.max(1));
    let f0_hop = ((0.040 * fs).round() as usize).max(256);
    let min_lag = ((fs / 1_600.0).floor() as usize).max(4);
    let max_lag = ((fs / 62.0).ceil() as usize).min(f0_win.saturating_sub(2));
    let nfft_h = 2048_usize;
    let h_bin_hz = fs / nfft_h as f64;
    let fft_h = FftPlanner::<f64>::new().plan_fft_forward(nfft_h);
    let win_h: Vec<f64> = (0..nfft_h)
        .map(|i| 0.5 * (1.0 - (TAU * i as f64 / nfft_h as f64).cos()))
        .collect();
    let mut h_buf = vec![Complex::new(0.0_f64, 0.0_f64); nfft_h];

    let mut f0_list: Vec<f64> = Vec::new();
    let mut hnr_list: Vec<f64> = Vec::new();
    let mut odd_even_list: Vec<f64> = Vec::new();
    let mut partials_list: Vec<f64> = Vec::new();
    let mut active_frames_checked = 0usize;

    // Sample up to 240 evenly spaced frames across the recording so analysis stays fast.
    let total_possible = if n >= f0_win {
        (n - f0_win) / f0_hop + 1
    } else {
        0
    };
    let stride = (total_possible / 240).max(1);
    let mut idx_f = 0usize;
    while idx_f < total_possible {
        let start = idx_f * f0_hop;
        let seg = &samples[start..start + f0_win];
        let mut mean = 0.0_f64;
        for &s in seg {
            if s.is_finite() {
                mean += f64::from(s);
            }
        }
        mean /= f0_win as f64;
        let mut energy = 0.0_f64;
        for &s in seg {
            let v = if s.is_finite() {
                f64::from(s) - mean
            } else {
                0.0
            };
            energy += v * v;
        }
        let rms_db = db_from_power(energy / f0_win as f64);
        if rms_db >= active_thresh + 2.0 && max_lag > min_lag + 2 {
            active_frames_checked += 1;
            // Normalized autocorrelation peak search with first-major-peak preference to avoid
            // sub-harmonic octave doubling.
            let mut best_corr = 0.0_f64;
            let mut best_lag = 0usize;
            let mut corrs = Vec::with_capacity(max_lag - min_lag + 1);
            let check_len = f0_win - max_lag;
            let mut e0 = 0.0_f64;
            for &sample in &seg[..check_len] {
                let a = if sample.is_finite() {
                    f64::from(sample) - mean
                } else {
                    0.0
                };
                e0 += a * a;
            }
            if e0 > 1e-18 {
                for lag in min_lag..=max_lag {
                    let mut num = 0.0_f64;
                    let mut e1 = 0.0_f64;
                    for j in 0..check_len {
                        let sj = seg[j];
                        let sl = seg[j + lag];
                        let a = if sj.is_finite() {
                            f64::from(sj) - mean
                        } else {
                            0.0
                        };
                        let b = if sl.is_finite() {
                            f64::from(sl) - mean
                        } else {
                            0.0
                        };
                        num += a * b;
                        e1 += b * b;
                    }
                    let r = num / (e0 * e1).sqrt().max(1e-18);
                    corrs.push((lag, r));
                    if r > best_corr {
                        best_corr = r;
                        best_lag = lag;
                    }
                }
                // Pick the shortest lag that is a local maximum within 88% of global peak.
                if best_corr >= 0.42 {
                    let thresh = best_corr * 0.88;
                    for w in corrs.windows(3) {
                        if w[1].1 >= thresh && w[1].1 >= w[0].1 && w[1].1 >= w[2].1 {
                            best_lag = w[1].0;
                            break;
                        }
                    }
                    let f0 = fs / best_lag as f64;
                    if (65.0..=1_550.0).contains(&f0) {
                        f0_list.push(f0);
                        // Measure harmonic-to-noise ratio and odd/even partial balance via FFT
                        for i in 0..nfft_h {
                            let s = samples.get(start + i).copied().unwrap_or(0.0);
                            let v = if s.is_finite() {
                                f64::from(s) - mean
                            } else {
                                0.0
                            };
                            h_buf[i] = Complex::new(v * win_h[i], 0.0);
                        }
                        fft_h.process(&mut h_buf);
                        let max_bin = nfft_h / 2;
                        let mut harm_e = 0.0_f64;
                        let mut valley_e = 0.0_f64;
                        let mut odd_e = 0.0_f64;
                        let mut even_e = 0.0_f64;
                        let mut active_partials = 0usize;
                        let bin_peak = |freq: f64| -> f64 {
                            let c = (freq / h_bin_hz).round() as isize;
                            let mut mx = 0.0_f64;
                            for d in -1..=1 {
                                let k = (c + d).clamp(1, max_bin as isize - 1) as usize;
                                mx = mx.max(h_buf[k].norm_sqr());
                            }
                            mx
                        };
                        let f1_pow = bin_peak(f0).max(1e-24);
                        for h_idx in 1..=8 {
                            let fh = f0 * h_idx as f64;
                            if fh >= fs * 0.42 {
                                break;
                            }
                            let hp = bin_peak(fh);
                            let vp = bin_peak(fh + 0.5 * f0);
                            harm_e += hp;
                            valley_e += vp;
                            if h_idx % 2 == 1 {
                                odd_e += hp;
                            } else {
                                even_e += hp;
                            }
                            if hp > f1_pow * 1e-3 && hp > vp * 2.0 {
                                active_partials += 1;
                            }
                        }
                        let hnr_db = 10.0 * (harm_e / valley_e.max(1e-24)).log10();
                        let oe_db = 10.0 * (odd_e.max(1e-24) / even_e.max(1e-24)).log10();
                        hnr_list.push(hnr_db.clamp(-10.0, 45.0));
                        odd_even_list.push(oe_db.clamp(-24.0, 24.0));
                        partials_list.push(active_partials as f64);
                    }
                }
            }
        }
        idx_f += stride;
    }

    let median_of = |vals: &mut Vec<f64>| -> f64 {
        if vals.is_empty() {
            return 0.0;
        }
        vals.sort_by(f64::total_cmp);
        vals[vals.len() / 2]
    };
    let percentile_of = |sorted: &[f64], p: f64| -> f64 {
        if sorted.is_empty() {
            return 0.0;
        }
        let idx = ((sorted.len() as f64 * p).floor() as usize).min(sorted.len() - 1);
        sorted[idx]
    };

    f0_list.sort_by(f64::total_cmp);
    let fundamental_range_hz = if f0_list.len() >= 3 {
        [percentile_of(&f0_list, 0.10), percentile_of(&f0_list, 0.90)]
    } else if !f0_list.is_empty() {
        [f0_list[0], f0_list[f0_list.len() - 1]]
    } else {
        [0.0, 0.0]
    };
    let median_f0_hz = if !f0_list.is_empty() {
        f0_list[f0_list.len() / 2]
    } else {
        0.0
    };
    let harmonic_to_noise_ratio_db = median_of(&mut hnr_list);
    let odd_even_harmonic_ratio_db = median_of(&mut odd_even_list);
    let harmonic_richness_partials = median_of(&mut partials_list);
    let voiced_frame_fraction = if active_frames_checked > 0 {
        (f0_list.len() as f64 / active_frames_checked as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // --- C. Envelope attack sharpness & post-onset decay slope (plucked vs sustained vs sweep) ---
    let mut attack_rises = Vec::new();
    let mut decay_rates = Vec::new();
    let mut direct_vs_tail_diffs = Vec::new();
    let frame_step_s = 0.010_f64; // 20 ms frames with 50% overlap -> 10 ms hop
    if frame_rms_db.len() >= 14 {
        let mut i = 2usize;
        while i + 10 < frame_rms_db.len() {
            let rise = frame_rms_db[i] - frame_rms_db[i - 2];
            if frame_rms_db[i] > active_thresh + 6.0
                && rise >= 4.0
                && frame_rms_db[i] >= frame_rms_db[i - 1]
                && frame_rms_db[i] >= frame_rms_db[i + 1]
            {
                attack_rises.push(rise);
                // Measure decay slope over next 80 ms (8 frames) unless interrupted by next onset
                let mut end_k = 1usize;
                for k in 2..=8 {
                    if frame_rms_db[i + k] > frame_rms_db[i + k - 1] + 2.5 {
                        break;
                    }
                    end_k = k;
                }
                if end_k >= 3 {
                    let drop = (frame_rms_db[i] - frame_rms_db[i + end_k]).max(0.0);
                    decay_rates.push(drop / (end_k as f64 * frame_step_s));
                    // Direct peak vs early tail (30-60 ms later) gives blind DRR proxy
                    let early_tail = frame_rms_db[i + 3..=(i + end_k).min(i + 6)]
                        .iter()
                        .sum::<f64>()
                        / ((i + end_k).min(i + 6) - (i + 3) + 1) as f64;
                    direct_vs_tail_diffs.push((frame_rms_db[i] - early_tail).max(0.0));
                }
                i += 4;
                continue;
            }
            i += 1;
        }
    }
    let mean_attack_sharpness = if !attack_rises.is_empty() {
        attack_rises.iter().sum::<f64>() / attack_rises.len() as f64
    } else {
        0.0
    };
    let mean_decay_rate_db_per_s = if !decay_rates.is_empty() {
        decay_rates.iter().sum::<f64>() / decay_rates.len() as f64
    } else {
        0.0
    };

    // Detect monotonic test sine sweep / continuous single-tone signal (so sweeps are never
    // misclassified as musical instruments).
    let is_monotonic_sweep_or_tone = attack_rises.len() <= 2
        && harmonic_richness_partials <= 2.5
        && upper_band_phase_coherence >= 0.55;

    // --- D. Instrument family inference & foreign signature check ---
    let mut detected_foreign_signatures = Vec::new();
    let sub_55hz_band = 0.5 * (third_octave_dbfs[2] + third_octave_dbfs[3]); // 40 & 50 Hz
    let low_125_250 = (third_octave_dbfs[7]
        + third_octave_dbfs[8]
        + third_octave_dbfs[9]
        + third_octave_dbfs[10])
        / 4.0;
    let sub_55hz_rolloff_db = sub_55hz_band - low_125_250;

    let (inferred_family, display_name, confidence) = if is_monotonic_sweep_or_tone {
        (
            "test_sweep_or_synthetic".to_string(),
            "Test Sweep / Continuous Pure Tone".to_string(),
            0.92,
        )
    } else if voiced_frame_fraction >= 0.25
        && (70.0..=1_450.0).contains(&median_f0_hz)
        && harmonic_to_noise_ratio_db >= 4.0
        && mean_attack_sharpness >= 4.5
        && mean_decay_rate_db_per_s >= 12.0
    {
        // Plucked acoustic string / solo guitar signature: guitar pitch register, impulsive pluck
        // attacks, natural exponential string decay, harmonic series with both odd & even partials.
        let mut conf = 0.70_f64;
        if (90.0..=650.0).contains(&median_f0_hz) {
            conf += 0.12;
        }
        if odd_even_harmonic_ratio_db.abs() <= 10.0 {
            conf += 0.08;
        }
        if harmonic_richness_partials >= 3.0 {
            conf += 0.06;
        }
        (
            "plucked_string_guitar".to_string(),
            "Solo Plucked String (Acoustic Guitar)".to_string(),
            conf.min(0.96),
        )
    } else if voiced_frame_fraction >= 0.25
        && harmonic_to_noise_ratio_db >= 6.0
        && mean_decay_rate_db_per_s < 12.0
    {
        if harmonic_richness_partials <= 3.0 || odd_even_harmonic_ratio_db > 9.0 {
            (
                "woodwind_flute".to_string(),
                "Solo Woodwind / Sustained Tone".to_string(),
                0.72,
            )
        } else {
            (
                "bowed_string".to_string(),
                "Solo Bowed String".to_string(),
                0.72,
            )
        }
    } else if voiced_frame_fraction < 0.15 && mean_attack_sharpness >= 6.0 {
        (
            "percussive_unpitched".to_string(),
            "Unpitched Percussive / Transient".to_string(),
            0.70,
        )
    } else {
        (
            "unknown_or_mixed".to_string(),
            "Mixed / Unclassified Acoustic Source".to_string(),
            0.40,
        )
    };

    // Foreign signature audit relative to the identified solo instrument family
    if inferred_family == "plucked_string_guitar" {
        if sub_55hz_rolloff_db > -6.0 && sub_55hz_band > noise_floor_dbfs + 18.0 {
            detected_foreign_signatures.push(format!(
                "Excessive sub-55 Hz energy ({sub_55hz_rolloff_db:+.1} dB vs low-mid; possible bass/kick/rumble)"
            ));
        }
        if odd_even_harmonic_ratio_db > 12.0 {
            detected_foreign_signatures.push(format!(
                "Odd-only harmonic dominance ({odd_even_harmonic_ratio_db:+.1} dB; reed/woodwind anomaly)"
            ));
        }
        if fundamental_range_hz[1] > 1_800.0 {
            detected_foreign_signatures.push(format!(
                "Out-of-register upper fundamental ({:.0} Hz)",
                fundamental_range_hz[1]
            ));
        }
        if air_band_dbfs > mid_band_dbfs - 4.0 && upper_band_phase_coherence < 0.15 {
            detected_foreign_signatures.push(
                "Incoherent high-band broadband energy (cymbal/hiss/percussive artifact)".into(),
            );
        }
    }

    let harmonic_profile_summary = if is_monotonic_sweep_or_tone {
        "Single-frequency continuous sweep / tonal test stimulus".to_string()
    } else if inferred_family == "plucked_string_guitar" {
        format!(
            "Harmonic plucked-string series (median F0 {:.1} Hz, range {:.0}–{:.0} Hz, HNR {:.1} dB, odd/even {:+.1} dB, ~{:.1} partials)",
            median_f0_hz,
            fundamental_range_hz[0],
            fundamental_range_hz[1],
            harmonic_to_noise_ratio_db,
            odd_even_harmonic_ratio_db,
            harmonic_richness_partials
        )
    } else {
        format!(
            "Median F0 {:.1} Hz (range {:.0}–{:.0} Hz), HNR {:.1} dB, odd/even {:+.1} dB",
            median_f0_hz,
            fundamental_range_hz[0],
            fundamental_range_hz[1],
            harmonic_to_noise_ratio_db,
            odd_even_harmonic_ratio_db
        )
    };

    let harmonic = HarmonicSignature {
        fundamental_range_hz,
        median_f0_hz,
        harmonic_to_noise_ratio_db,
        odd_even_harmonic_ratio_db,
        mean_attack_sharpness,
        mean_decay_rate_db_per_s,
        spectral_rolloff_95_hz,
        harmonic_richness_partials,
        voiced_frame_fraction,
        harmonic_profile_summary,
    };

    let instrument = InstrumentSignature {
        inferred_family,
        display_name,
        confidence,
        detected_foreign_signatures,
    };

    // --- E. Spatial relationships (DRR, early-reflection cepstral delay, distance & height cues) ---
    // Inspect real power cepstrum across active onset windows to detect coherent early boundary
    // reflections in the 3.0..20.0 ms quefrency window (e.g., floor/ceiling/wall bounce).
    let cep_nfft = 2048_usize;
    let cep_fwd = FftPlanner::<f64>::new().plan_fft_forward(cep_nfft);
    let cep_inv = FftPlanner::<f64>::new().plan_fft_inverse(cep_nfft);
    let cep_win: Vec<f64> = (0..cep_nfft)
        .map(|i| 0.5 * (1.0 - (TAU * i as f64 / cep_nfft as f64).cos()))
        .collect();
    let mut cep_buf = vec![Complex::new(0.0_f64, 0.0_f64); cep_nfft];
    let q_lo = ((0.0035 * fs).round() as usize).clamp(16, cep_nfft / 2 - 5);
    let q_hi = ((0.0180 * fs).round() as usize).clamp(q_lo + 4, cep_nfft / 2 - 1);
    let mut avg_cep = vec![0.0_f64; q_hi + 1];
    let mut cep_frames = 0usize;
    let cep_hop = ((0.08 * fs).round() as usize).max(cep_nfft / 2);
    let mut c_pos = 0usize;
    while c_pos + cep_nfft <= n && cep_frames < 120 {
        let seg = &samples[c_pos..c_pos + cep_nfft];
        let p_seg = seg
            .iter()
            .map(|&s| {
                let v = if s.is_finite() { f64::from(s) } else { 0.0 };
                v * v
            })
            .sum::<f64>()
            / cep_nfft as f64;
        if db_from_power(p_seg) >= active_thresh + 4.0 {
            for i in 0..cep_nfft {
                let sv = if seg[i].is_finite() {
                    f64::from(seg[i])
                } else {
                    0.0
                };
                cep_buf[i] = Complex::new(sv * cep_win[i], 0.0);
            }
            cep_fwd.process(&mut cep_buf);
            for z in &mut cep_buf {
                let lp = (z.norm_sqr() + 1e-12).ln();
                *z = Complex::new(lp, 0.0);
            }
            cep_inv.process(&mut cep_buf);
            for q in q_lo..=q_hi {
                avg_cep[q] += (cep_buf[q].re / cep_nfft as f64).abs();
            }
            cep_frames += 1;
        }
        c_pos += cep_hop;
    }

    let mut early_reflection_delay_ms = None;
    let mut early_reflection_energy_db = -30.0_f64;
    if cep_frames >= 4 {
        for v in &mut avg_cep[q_lo..=q_hi] {
            *v /= cep_frames as f64;
        }
        // Exclude fundamental pitch period +/- 15% when searching for early room reflection peak
        let f0_lag = if median_f0_hz > 40.0 {
            (fs / median_f0_hz).round() as usize
        } else {
            0
        };
        let mut vals: Vec<f64> = avg_cep[q_lo..=q_hi].to_vec();
        vals.sort_by(f64::total_cmp);
        let med_q = vals[vals.len() / 2].max(1e-9);
        let mut best_q = 0usize;
        let mut best_ratio = 0.0_f64;
        for (q, &cep_val) in avg_cep.iter().enumerate().take(q_hi + 1).skip(q_lo) {
            // Skip pitch harmonics (within 12% of integer multiples of f0_lag)
            let is_pitch_peak = f0_lag > 10
                && (1..=4).any(|m| {
                    let target = f0_lag * m;
                    let tol = ((target as f64) * 0.12).round() as usize;
                    q.abs_diff(target) <= tol
                });
            if is_pitch_peak {
                continue;
            }
            let ratio = cep_val / med_q;
            if ratio > best_ratio {
                best_ratio = ratio;
                best_q = q;
            }
        }
        if best_q > 0 && best_ratio >= 1.45 {
            early_reflection_delay_ms = Some((best_q as f64 / fs) * 1000.0);
            early_reflection_energy_db =
                (20.0 * (best_ratio - 1.0).max(1e-3).log10() - 18.0).clamp(-36.0, -4.0);
        }
    }

    // Blind Direct-to-Reverberant Ratio (DRR) proxy from onset-vs-early-tail contrast,
    // harmonic-to-noise clarity, upper-band phase coherence, and SNR.
    // Note: on sustaining acoustic instruments (e.g. plucked guitar), raw 30-60 ms envelope drop
    // is bounded by natural string sustain rather than diffuse room reverb. When upper-band phase
    // remains coherent and inter-harmonic noise is very low (high HNR + strong HF damping),
    // the post-onset tail is tonal instrument sustain rather than diffuse wall reflections.
    let hf_damping_ratio_db = (mid_band_dbfs - air_band_dbfs).clamp(-10.0, 48.0);
    let tonal_sustain_clarity_bonus = if estimated_snr_db >= 25.0
        && harmonic_to_noise_ratio_db >= 14.0
        && upper_band_phase_coherence >= 0.25
        && hf_damping_ratio_db >= 14.0
    {
        // High coherence + high HNR + steep HF damping indicates direct-dominated damped capture
        // whose slow post-onset drop comes from instrument sustain rather than diffuse reflections.
        ((hf_damping_ratio_db - 12.0) * 0.25).clamp(0.0, 4.0)
    } else {
        0.0
    };
    let raw_drr = if !direct_vs_tail_diffs.is_empty() {
        let mut d = direct_vs_tail_diffs;
        d.sort_by(f64::total_cmp);
        d[d.len() / 2] + 4.5 + tonal_sustain_clarity_bonus
    } else if let Some(rt) = estimated_rt60_s {
        if rt < 0.25 {
            11.0
        } else if rt < 0.45 {
            6.5 + tonal_sustain_clarity_bonus
        } else {
            2.5 + tonal_sustain_clarity_bonus * 0.5
        }
    } else {
        12.0
    };
    // Vintage surface noise masks direct/reverberant clarity
    let noise_penalty = if estimated_snr_db < 18.0 {
        (18.0 - estimated_snr_db) * 0.45
    } else {
        0.0
    };
    let direct_to_reverberant_ratio_db = (raw_drr - noise_penalty).clamp(-4.0, 24.0);

    // Audit R18: Active-signal validity gate — pure silence or signals below the -90 dBFS
    // analysis floor have zero acoustic evidence, so spatial/room/mic classifiers must abstain
    // instead of fabricating an 8.5 ft distance or vintage chain/room labels.
    let signal_peak = samples
        .iter()
        .filter(|s| s.is_finite())
        .map(|s| s.abs())
        .fold(0.0_f32, f32::max);
    let signal_rms = if samples.is_empty() {
        0.0
    } else {
        (samples
            .iter()
            .map(|&s| {
                let v = if s.is_finite() { f64::from(s) } else { 0.0 };
                v * v
            })
            .sum::<f64>()
            / samples.len() as f64)
            .sqrt()
    };
    let signal_rms_dbfs = if signal_rms > 1e-12 {
        20.0 * signal_rms.log10()
    } else {
        -120.0
    };
    let signal_is_silent = signal_rms_dbfs <= -90.0 || signal_peak < 1e-5;

    // Blind mic distance estimate (ft) from DRR and low-mid proximity cue (uncertain mono heuristic):
    // Close capture (DRR >= 8 dB, low noise): ~1.5–3.0 ft; medium: ~4–7 ft; distant/reverberant: >8 ft.
    let estimated_mic_distance_ft = if signal_is_silent {
        None
    } else if estimated_snr_db < 15.0 && click_count > 5 {
        Some(5.0)
    } else if direct_to_reverberant_ratio_db >= 8.5 {
        Some((2.0 + (12.0 - direct_to_reverberant_ratio_db.min(12.0)) * 0.25).clamp(1.2, 3.2))
    } else if direct_to_reverberant_ratio_db >= 5.0 {
        Some((3.5 + (8.5 - direct_to_reverberant_ratio_db) * 0.8).clamp(3.2, 7.0))
    } else {
        Some(8.5)
    };

    // Pure geometric boundary-elevation inversion when a coherent early reflection delay is found:
    // Path_bounce = d + c * tau, and for horizontal source-mic separation d at shared height h:
    // h = 0.5 * sqrt(Path_bounce^2 - d^2).
    let estimated_source_height_ft = if signal_is_silent {
        None
    } else {
        match (early_reflection_delay_ms, estimated_mic_distance_ft) {
            (Some(tau_ms), Some(d_ft)) if estimated_snr_db >= 18.0 => {
                let c_ft_per_ms = 1.1267_f64; // 343.42 m/s in ft/ms
                let path_ft = d_ft + c_ft_per_ms * tau_ms;
                let rad = (path_ft * path_ft - d_ft * d_ft).max(0.0);
                let h_ft = 0.5 * rad.sqrt();
                if (2.0..=10.0).contains(&h_ft) {
                    Some(h_ft)
                } else {
                    None
                }
            }
            _ => None,
        }
    };

    let spatial_assessment = if signal_is_silent {
        "Abstained — input is silent or below active analysis floor (< -90 dBFS); spatial geometry cannot be inferred.".to_string()
    } else {
        match (
            estimated_mic_distance_ft,
            estimated_source_height_ft,
            early_reflection_delay_ms,
        ) {
            (Some(d), Some(h), Some(tau)) => format!(
                "Close/direct-dominated pickup (signal-inferred est. ~{d:.1} ft ±1.5 ft, DRR {direct_to_reverberant_ratio_db:.1} dB; coherent {tau:.1} ms boundary bounce -> est. source elevation ~{h:.1} ft; mono heuristic)"
            ),
            (Some(d), None, Some(tau)) => format!(
                "Signal-inferred est. mic distance ~{d:.1} ft ±1.5 ft (DRR {direct_to_reverberant_ratio_db:.1} dB; early reflection at {tau:.1} ms; source elevation indeterminate from mono track)"
            ),
            (Some(d), None, None) => format!(
                "Signal-inferred est. mic distance ~{d:.1} ft ±1.5 ft (DRR {direct_to_reverberant_ratio_db:.1} dB; no isolated floor-bounce comb peak above noise/damping floor; mono heuristic)"
            ),
            _ => format!(
                "DRR {direct_to_reverberant_ratio_db:.1} dB; spatial geometry indeterminate from mono track"
            ),
        }
    };

    let spatial = SpatialSignature {
        direct_to_reverberant_ratio_db,
        early_reflection_delay_ms: if signal_is_silent {
            None
        } else {
            early_reflection_delay_ms
        },
        estimated_mic_distance_ft,
        estimated_source_height_ft,
        spatial_assessment,
    };

    // --- F. Room type & materials (HF boundary damping vs low-mid sustain) ---
    // Note: single-channel audio cannot observe walls directly; room material and size remain
    // uncertain signal-derived heuristics distinct from deterministic signal/provenance checks.
    let is_vintage_noise_masked = !signal_is_silent
        && estimated_snr_db < 18.0
        && (click_count >= 5 || stationary_noise_ratio >= 0.03);

    // On plucked strings, raw envelope decay (~0.35-0.55 s) is dominated by string decay
    // when noise floor is very low, HF damping is steep, and DRR is high; true diffuse room RT60
    // is much shorter in a padded/damped room.
    let effective_room_rt60_s = if signal_is_silent {
        None
    } else if is_vintage_noise_masked {
        estimated_rt60_s
    } else if direct_to_reverberant_ratio_db >= 8.5 && hf_damping_ratio_db >= 14.0 {
        Some(
            estimated_rt60_s
                .map(|rt| (rt * 0.35).clamp(0.10, 0.24))
                .unwrap_or(0.15),
        )
    } else {
        estimated_rt60_s
    };

    let (inferred_room_type, inferred_material_class) = if signal_is_silent {
        (
            "Indeterminate / abstained (silent input; no active acoustic excitation)".into(),
            "Indeterminate / abstained (silent input)".into(),
        )
    } else if is_vintage_noise_masked {
        (
            format!(
                "Vintage acoustic-era room (signal-inferred est. RT60 ~{:.2} s, partially masked by archival surface noise; uncertain)",
                estimated_rt60_s.unwrap_or(0.50)
            ),
            "Reflective / untreated historical studio (masked by shellac surface noise; uncertain)".into(),
        )
    } else if direct_to_reverberant_ratio_db >= 8.5
        && hf_damping_ratio_db >= 14.0
        && effective_room_rt60_s.unwrap_or(0.15) <= 0.28
    {
        (
            "Small padded / foam-treated room (~10×10×10 ft class; signal-inferred, uncertain)".into(),
            "Padded / heavy porous acoustic absorption (wedge foam class; signal-inferred, uncertain)".into(),
        )
    } else if effective_room_rt60_s.unwrap_or(0.0) >= 0.45 && upper_band_phase_coherence < 0.22 {
        (
            "Live reverberant room / hall (signal-inferred, uncertain)".into(),
            "Hard reflective walls (plaster/wood/stone class; signal-inferred, uncertain)".into(),
        )
    } else {
        (
            "Small-to-medium controlled studio room (signal-inferred, uncertain)".into(),
            "Light-to-moderate acoustic treatment (signal-inferred, uncertain)".into(),
        )
    };

    let room = RoomSignature {
        estimated_rt60_s: effective_room_rt60_s,
        hf_damping_ratio_db,
        early_reflection_energy_db,
        inferred_room_type,
        inferred_material_class,
    };

    // --- G. Microphone model / class blind signature (Shure SM7 compatibility audit) ---
    let band_160_250 = (third_octave_dbfs[8] + third_octave_dbfs[9] + third_octave_dbfs[10]) / 3.0;
    let band_500_1k = (third_octave_dbfs[13]
        + third_octave_dbfs[14]
        + third_octave_dbfs[15]
        + third_octave_dbfs[16])
        / 4.0;
    let band_2k5_6k3 = (third_octave_dbfs[20]
        + third_octave_dbfs[21]
        + third_octave_dbfs[22]
        + third_octave_dbfs[23]
        + third_octave_dbfs[24])
        / 5.0;
    let band_10k_12k5 = 0.5 * (third_octave_dbfs[26] + third_octave_dbfs[27]);

    let low_mid_warmth_200hz_db = band_160_250 - band_500_1k;
    let presence_3_to_6khz_db = band_2k5_6k3 - band_500_1k;
    let hf_rolloff_above_10khz_db = band_10k_12k5 - band_2k5_6k3;

    // Score blind SM7-class match strictly from measured signal properties (0.0 .. 1.0)
    let mut sm7_score = 0.0_f64;
    if !signal_is_silent {
        if sub_55hz_rolloff_db <= -6.0 {
            sm7_score += 0.22;
        } else if sub_55hz_rolloff_db <= -2.0 {
            sm7_score += 0.10;
        }
        if (-14.0..=8.0).contains(&low_mid_warmth_200hz_db) {
            sm7_score += 0.18;
        }
        if (-24.0..=4.0).contains(&presence_3_to_6khz_db) {
            sm7_score += 0.16;
        }
        let air_vs_presence = air_band_dbfs - presence_band_dbfs;
        if hf_rolloff_above_10khz_db <= -3.5 && air_vs_presence <= -4.5 {
            sm7_score += 0.24;
        } else if hf_rolloff_above_10khz_db <= -1.5 && air_vs_presence <= -2.0 {
            sm7_score += 0.10;
        }
        if !is_vintage_noise_masked && upper_band_phase_coherence >= 0.20 && click_count == 0 {
            sm7_score += 0.20;
        }
    }
    let sm7_signature_score = sm7_score.clamp(0.0, 1.0);
    let matches_sm7_class =
        !signal_is_silent && sm7_signature_score >= 0.70 && !is_vintage_noise_masked;

    let inferred_mic_model = if signal_is_silent {
        "Indeterminate / abstained (silent input; no active signal to characterize transducer)"
            .into()
    } else if is_vintage_noise_masked {
        format!(
            "Vintage 78rpm / early electrical-era band-limited chain (NOT Shure SM7; SM7 score {:.2}, hiss-dominated air band)",
            sm7_signature_score
        )
    } else if matches_sm7_class {
        format!(
            "Shure SM7-class dynamic cardioid (sub-55 Hz rolloff {:.1} dB, >10 kHz rolloff {:.1} dB, SM7 fit {:.2})",
            sub_55hz_rolloff_db, hf_rolloff_above_10khz_db, sm7_signature_score
        )
    } else if hf_rolloff_above_10khz_db > -2.0 && air_band_dbfs > presence_band_dbfs - 3.0 {
        format!(
            "Wideband condenser / bright capture (NOT Shure SM7; SM7 fit {:.2})",
            sm7_signature_score
        )
    } else {
        format!(
            "Neutral / dark dynamic or ribbon transducer (SM7 fit {:.2}, centroid {:.0} Hz, tilt {:+.1} dB/oct)",
            sm7_signature_score, centroid_hz, spectral_tilt_db_per_oct
        )
    };

    let mic = MicSignature {
        sub_55hz_rolloff_db,
        low_mid_warmth_200hz_db,
        presence_3_to_6khz_db,
        hf_rolloff_above_10khz_db,
        effective_bandwidth_hz,
        sm7_signature_score,
        matches_sm7_class,
        inferred_mic_model,
    };

    // Suppress unused-variable warning if body prominence is factored via findings
    let _ = (
        body_100hz_prominence_db,
        body_200hz_prominence_db,
        low_band_dbfs,
    );

    BlindSignatureProfile {
        instrument,
        harmonic,
        spatial,
        room,
        mic,
    }
}
