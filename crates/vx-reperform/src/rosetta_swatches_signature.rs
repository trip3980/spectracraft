// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Pitch-invariant 68-byte `SonicSignatureV1` extraction, perceptual comparison,
//! and blind octave-shift detection (`Laws 39 & 41`), peeled from `rosetta_swatches.rs`.

use std::cmp::Ordering;
use std::f64::consts::{PI, TAU};

use super::{
    l2_normalize_8, u8_to_gain, unpack_frame_packet, SonicSignatureV1, Vcs1VectorClip,
    BARK_10_EDGES_HZ,
};

pub fn extract_sonic_signature(clip: &Vcs1VectorClip, mono: &[f64]) -> SonicSignatureV1 {
    let fs = f64::from(clip.sample_rate.clamp(8_000, 384_000));
    let win_len = usize::from(clip.win_len).clamp(256, 32_768);
    let num_bins = win_len / 2 + 1;
    let hop = usize::from(clip.hop_len).max(1);
    let raw_f0 = f64::from(clip.mean_f0_hz);
    let f0 = if raw_f0.is_finite() {
        raw_f0.clamp(27.5, 4200.0)
    } else {
        220.0
    };
    let bin_hz = fs / (win_len as f64);

    let mut harm_e = [0.0_f64; 12];
    let mut harm_freq_num = [0.0_f64; 12];
    let mut harm_freq_den = [0.0_f64; 12];
    let mut body_e = [0.0_f64; 8];
    let mut all_tonal_bark_e = [0.0_f64; 10];
    let mut air_rms_acc = [0.0_f64; 10];
    let mut tonal_rms_acc = 0.0_f64;
    let mut active_frames = 0_usize;
    let mut total_tonal_e = 0.0_f64;
    let mut hf_air_e = 0.0_f64;

    let mut h_phases: [Vec<f64>; 6] = [
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ];
    let mut frame_db: Vec<(f64, f64)> = Vec::new();
    let mut dominant_bin_e = vec![0.0_f64; num_bins];

    for (fi, opt) in clip.frames.iter().enumerate() {
        let Some(pkt) = opt else { continue };
        let mut spec = vec![(0.0_f64, 0.0_f64); num_bins];
        let mut used = vec![false; num_bins];
        unpack_frame_packet(pkt, win_len, &mut spec, &mut used);

        let mut frame_tonal = 0.0_f64;
        for b in 1..(num_bins - 1) {
            if !used[b] {
                continue;
            }
            let pwr = spec[b].0 * spec[b].0 + spec[b].1 * spec[b].1;
            if !pwr.is_finite() || pwr <= 0.0 {
                continue;
            }
            let fb = (b as f64) * bin_hz;
            total_tonal_e += pwr;
            frame_tonal += pwr;
            if (160.0..=6500.0).contains(&fb) {
                dominant_bin_e[b] += pwr;
            }

            for bi in 0..10 {
                if fb >= BARK_10_EDGES_HZ[bi] && fb < BARK_10_EDGES_HZ[bi + 1] {
                    all_tonal_bark_e[bi] += pwr;
                    if (1..9).contains(&bi) {
                        body_e[bi - 1] += pwr;
                    }
                    break;
                }
            }

            let h_idx_f = (fb / f0).round();
            if (1.0..=12.0).contains(&h_idx_f) {
                let hi = (h_idx_f as usize) - 1;
                if (fb - h_idx_f * f0).abs() <= 0.36 * f0 {
                    harm_e[hi] += pwr;
                    harm_freq_num[hi] += fb * pwr;
                    harm_freq_den[hi] += pwr;
                }
            }
        }

        if frame_tonal > 1.0e-12 {
            active_frames += 1;
            tonal_rms_acc += frame_tonal.sqrt();
            for (acc, &bark_u8) in air_rms_acc.iter_mut().zip(pkt.bark_air_u8.iter()) {
                *acc += u8_to_gain(bark_u8, win_len);
            }
            if fi > 0 {
                frame_db.push(((fi * hop) as f64 / fs, 10.0 * frame_tonal.log10()));
            }
        }

        for (m, ph_slot) in h_phases.iter_mut().enumerate() {
            let target_b = (((m + 1) as f64) * f0 / bin_hz).round() as usize;
            if target_b >= 1 && target_b < num_bins - 1 {
                let z = spec[target_b];
                if z.0 * z.0 + z.1 * z.1 > 1.0e-10 {
                    ph_slot.push(z.1.atan2(z.0));
                }
            }
        }

        for bi in 8..10 {
            let a_rms = u8_to_gain(pkt.bark_air_u8[bi], win_len);
            let bw_bins = ((BARK_10_EDGES_HZ[bi + 1] - BARK_10_EDGES_HZ[bi]) / bin_hz).max(1.0);
            hf_air_e += a_rms * a_rms * bw_bins;
        }
    }
    hf_air_e += all_tonal_bark_e[8] + all_tonal_bark_e[9];

    let mut donor_tonal_bark_share = [0.0_f64; 10];
    for bi in 0..10 {
        donor_tonal_bark_share[bi] =
            (all_tonal_bark_e[bi] / total_tonal_e.max(1.0e-15)).clamp(1.0e-6, 1.0);
    }
    let low_warmth_share_db = 10.0
        * ((donor_tonal_bark_share[0] + donor_tonal_bark_share[1]).max(1.0e-6)
            / (donor_tonal_bark_share[2] + donor_tonal_bark_share[3]).max(1.0e-6))
        .log10();

    let mut dom_b = 10_usize.min(num_bins.saturating_sub(1));
    let mut dom_v = -1.0_f64;
    for (b, &v) in dominant_bin_e.iter().enumerate() {
        if v > dom_v {
            dom_v = v;
            dom_b = b;
        }
    }
    let dominant_formant_hz = (dom_b as f64) * bin_hz;

    let h1_amp = harm_e[0].sqrt().max(1.0e-9);
    let mut harmonic_amp_ratios = [0.0_f64; 12];
    for m in 0..12 {
        harmonic_amp_ratios[m] = (harm_e[m].sqrt() / h1_amp).clamp(0.000_5, 8.0);
    }

    let mut natural_bark_air_ratios = [0.0_f64; 10];
    let mean_tonal = (tonal_rms_acc / (active_frames.max(1) as f64)).max(1.0e-9);
    for bi in 0..10 {
        let mean_air = air_rms_acc[bi] / (active_frames.max(1) as f64);
        natural_bark_air_ratios[bi] = (mean_air / mean_tonal).clamp(1.0e-6, 0.5);
    }

    let sum_harm_e = harm_e[..8].iter().sum::<f64>().max(1.0e-15);
    let mut h_db = [0.0_f64; 8];
    for m in 0..8 {
        h_db[m] = 10.0 * ((harm_e[m] + 1.0e-12 * sum_harm_e) / sum_harm_e).log10();
    }
    let mut mx = 0.0_f64;
    let mut my = 0.0_f64;
    for (m, &val_db) in h_db.iter().enumerate() {
        mx += ((m + 1) as f64).log2() / 8.0;
        my += val_db / 8.0;
    }
    let (mut cov_h, mut var_h) = (0.0_f64, 0.0_f64);
    for (m, &val_db) in h_db.iter().enumerate() {
        let x = ((m + 1) as f64).log2() - mx;
        cov_h += x * (val_db - my);
        var_h += x * x;
    }
    let harmonic_tilt_db_per_oct = cov_h / var_h.max(1.0e-9);

    let even_e = harm_e[1] + harm_e[3] + harm_e[5] + harm_e[7];
    let odd_e = harm_e[2] + harm_e[4] + harm_e[6];
    let even_odd_balance_db = 10.0 * ((even_e + 1.0e-12) / (odd_e + 1.0e-12)).log10();

    let mut b_vals = Vec::new();
    for m in 1..8 {
        if harm_freq_den[m] > 1.0e-6 * sum_harm_e {
            let fm = harm_freq_num[m] / harm_freq_den[m];
            let k = (m + 1) as f64;
            let ratio_sq = (fm / (k * f0)).powi(2);
            let b_est = ((ratio_sq - 1.0) / (k * k)).clamp(0.0, 0.02);
            b_vals.push(b_est);
        }
    }
    b_vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    let stiffness_dispersion_b = if b_vals.is_empty() {
        0.0
    } else {
        b_vals[b_vals.len() / 2]
    };

    let mut b_db = [0.0_f64; 8];
    for i in 0..8 {
        b_db[i] = 10.0 * (body_e[i] + 1.0e-12).log10();
    }
    let body_formant_shape = l2_normalize_8(&b_db);
    let hf_air_frost_db = 10.0 * (hf_air_e.max(1.0e-15) / total_tonal_e.max(1.0e-15)).log10();

    let first_note_slice = &mono[..mono.len().min((0.45 * fs) as usize)];
    let peak_abs = first_note_slice
        .iter()
        .copied()
        .filter(|x| x.is_finite())
        .map(f64::abs)
        .fold(1.0e-9_f64, f64::max);
    let sq_sum: f64 = first_note_slice
        .iter()
        .map(|&x| {
            if x.is_finite() {
                let s = x.clamp(-1.0e6, 1.0e6);
                s * s
            } else {
                0.0
            }
        })
        .sum();
    let global_rms = (sq_sum / (first_note_slice.len().max(1) as f64))
        .sqrt()
        .max(1.0e-9);
    let crest_factor_db = 20.0 * (peak_abs.min(1.0e6) / global_rms).log10();

    let env_win = (0.005 * fs).round().max(32.0) as usize;
    let mut env = Vec::new();
    let mut peak_env = 0.0_f64;
    let mut peak_idx = 0_usize;
    let step = (env_win / 2).max(16);
    let mut pos = 0_usize;
    while pos + env_win <= first_note_slice.len() {
        let rms = (first_note_slice[pos..pos + env_win]
            .iter()
            .map(|&x| {
                if x.is_finite() {
                    let s = x.clamp(-1.0e6, 1.0e6);
                    s * s
                } else {
                    0.0
                }
            })
            .sum::<f64>()
            / (env_win as f64))
            .sqrt();
        if rms.is_finite() && rms > peak_env {
            peak_env = rms;
            peak_idx = env.len();
        }
        env.push(if rms.is_finite() { rms } else { 0.0 });
        pos += step;
    }
    let mut i10 = 0_usize;
    let mut i90 = peak_idx;
    for (idx, &v) in env.iter().enumerate().take(peak_idx + 1) {
        if v < 0.12 * peak_env {
            i10 = idx;
        }
        if v >= 0.90 * peak_env {
            i90 = idx;
            break;
        }
    }
    let attack_rise_ms =
        (((i90.saturating_sub(i10).max(1)) * step) as f64 * 1000.0 / fs).clamp(1.5, 400.0);

    let window_frames = ((0.36 * fs) / (hop as f64)).round().clamp(8.0, 64.0) as usize;
    let first_frames = &frame_db[..frame_db.len().min(window_frames)];
    let mut pk_f = 0_usize;
    let mut pk_db = -999.0_f64;
    for (idx, &(_, dbv)) in first_frames.iter().enumerate() {
        if dbv > pk_db {
            pk_db = dbv;
            pk_f = idx;
        }
    }
    let tail = &first_frames[pk_f..];
    let decay_slope_db_per_s = if tail.len() >= 3 {
        let n = tail.len() as f64;
        let mt = tail.iter().map(|x| x.0).sum::<f64>() / n;
        let my = tail.iter().map(|x| x.1).sum::<f64>() / n;
        let (mut cov, mut vart) = (0.0_f64, 0.0_f64);
        for &(t, y) in tail {
            cov += (t - mt) * (y - my);
            vart += (t - mt) * (t - mt);
        }
        (cov / vart.max(1.0e-9)).clamp(-80.0, 25.0)
    } else {
        -12.0
    };

    let mut coh_acc = 0.0_f64;
    let mut coh_cnt = 0_usize;
    for ph in &h_phases {
        if ph.len() >= 4 {
            let mut d2 = Vec::with_capacity(ph.len() - 2);
            for k in 1..(ph.len() - 1) {
                let raw = ph[k + 1] - 2.0 * ph[k] + ph[k - 1];
                let wrapped = (raw + PI).rem_euclid(TAU) - PI;
                d2.push(wrapped);
            }
            let mean = d2.iter().sum::<f64>() / (d2.len() as f64);
            let var = d2.iter().map(|&x| (x - mean) * (x - mean)).sum::<f64>() / (d2.len() as f64);
            let jitter_norm = (var.sqrt() / (0.60 * PI)).clamp(0.0, 1.0);
            coh_acc += 1.0 - jitter_norm;
            coh_cnt += 1;
        }
    }
    let phase_coherence = if coh_cnt > 0 {
        (coh_acc / (coh_cnt as f64)).clamp(0.0, 1.0)
    } else {
        0.5
    };

    SonicSignatureV1 {
        observed_f0_hz: f0,
        harmonic_tilt_db_per_oct,
        even_odd_balance_db,
        stiffness_dispersion_b,
        harmonic_amp_ratios,
        body_formant_shape,
        donor_tonal_bark_share,
        natural_bark_air_ratios,
        low_warmth_share_db,
        dominant_formant_hz,
        hf_air_frost_db,
        crest_factor_db,
        attack_rise_ms,
        decay_slope_db_per_s,
        phase_coherence,
    }
}

pub fn compare_sonic_signature(a: &SonicSignatureV1, b: &SonicSignatureV1) -> (f64, f64) {
    let finite_or = |v: f64, fallback: f64| if v.is_finite() { v } else { fallback };
    let body_l2 = (0..8)
        .map(|i| {
            (finite_or(a.body_formant_shape[i], 0.0) - finite_or(b.body_formant_shape[i], 0.0))
                .powi(2)
        })
        .sum::<f64>()
        .sqrt();
    let a_f0 = finite_or(a.observed_f0_hz, 220.0);
    let b_f0 = finite_or(b.observed_f0_hz, 220.0);
    let warmth_d = if a_f0 < 340.0 && b_f0 < 340.0 {
        (finite_or(a.low_warmth_share_db, 0.0) - finite_or(b.low_warmth_share_db, 0.0)).abs()
    } else {
        0.0
    };
    let tilt_d = (finite_or(a.harmonic_tilt_db_per_oct, 0.0)
        - finite_or(b.harmonic_tilt_db_per_oct, 0.0))
    .abs();
    let eo_d =
        (finite_or(a.even_odd_balance_db, 0.0) - finite_or(b.even_odd_balance_db, 0.0)).abs();
    let frost_d = (finite_or(a.hf_air_frost_db, 0.0) - finite_or(b.hf_air_frost_db, 0.0)).abs();
    let crest_d = (finite_or(a.crest_factor_db, 0.0) - finite_or(b.crest_factor_db, 0.0)).abs();
    let att_a = finite_or(a.attack_rise_ms, 1.5).max(1.0);
    let att_b = finite_or(b.attack_rise_ms, 1.5).max(1.0);
    let att_ln = (att_a / att_b).ln().abs();
    let dec_d =
        (finite_or(a.decay_slope_db_per_s, 0.0) - finite_or(b.decay_slope_db_per_s, 0.0)).abs();
    let coh_d = (finite_or(a.phase_coherence, 0.5) - finite_or(b.phase_coherence, 0.5)).abs();

    let d_sq = 0.28 * (body_l2 / 0.38).powi(2)
        + 0.14 * (warmth_d / 7.0).powi(2)
        + 0.10 * (tilt_d / 6.0).powi(2)
        + 0.05 * (eo_d / 8.5).powi(2)
        + 0.16 * (frost_d / 7.5).powi(2)
        + 0.19 * ((att_ln / 0.85).powi(2) + (crest_d / 4.2).powi(2) + (dec_d / 16.0).powi(2))
        + 0.08 * (coh_d / 0.16).powi(2);

    let dist = if d_sq.is_finite() {
        d_sq.max(0.0).sqrt()
    } else {
        100.0
    };
    let pct = (100.0 * (-0.38 * dist).exp()).clamp(0.0, 100.0);
    (dist, pct)
}

/// Blind `-12` / `+12` semitone metadata octave-bug detector (`Law 41`).
/// Returns `Some(-12)` or `Some(12)` when observed waveform `f0` disagrees with metadata pitch by 1 octave.
pub fn detect_octave_shift_semitones(observed_f0_hz: f64, metadata_midi: u8) -> Option<i8> {
    if !observed_f0_hz.is_finite() || observed_f0_hz <= 0.0 {
        return None;
    }
    let meta_hz = 440.0 * 2.0_f64.powf((f64::from(metadata_midi) - 69.0) / 12.0);
    let st = 12.0 * (observed_f0_hz.log2() - meta_hz.log2());
    if !st.is_finite() {
        return None;
    }
    if (10.5..=13.5).contains(&st) {
        Some(12)
    } else if (-13.5..=-10.5).contains(&st) {
        Some(-12)
    } else {
        None
    }
}
