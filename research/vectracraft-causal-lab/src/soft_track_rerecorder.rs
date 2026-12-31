// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Fixed-Preamp `Pianissimo` Full-Headroom `24-Bit` Concert Wave-Image Re-Recorder (`Law 48`).
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`, zero external crates, zero non-test `unwrap`/`expect`)
//! re-recording whisper-quiet single-instrument soft-velocity layers (`-32` to `-44 dBFS`, `8.8` to
//! `10.6` effective bits) onto a `-2.50 dBFS` `24-bit` (`8,388,607`-step) concert-headroom canvas
//! with `0.00 dB` artificial equalization or synthetic body tilt, `0` midband Rayleigh birdies, and
//! `>= +55 dB` high-band (`> 2.8 kHz`) background floor improvement over naive peak-normalized faders.

use std::f64::consts::{PI, TAU};

use super::equal_depth_canvas::{
    encode_stereo_24bit_tpdf_wav_bytes, fft_radix2_eq, wrap_phase_pi, UniversalWav, EQ_HOP_LEN,
    EQ_NUM_BINS, EQ_WIN_LEN,
};

fn build_sine_window_1024() -> [f64; EQ_WIN_LEN] {
    let mut win = [0.0_f64; EQ_WIN_LEN];
    for (k, slot) in win.iter_mut().enumerate() {
        *slot = (PI * ((k as f64) + 0.5) / (EQ_WIN_LEN as f64)).sin();
    }
    win
}

/// Diagnostic telemetry emitted by `rerecord_soft_track_to_24bit_headroom` (`Law 48`).
#[derive(Clone, Debug)]
pub struct SoftTrackReRecordDiagnostics {
    pub label: String,
    pub raw_ac_peak_dbfs: f64,
    pub target_peak_dbfs: f64,
    pub applied_uniform_gain_db: f64,
    pub raw_effective_bits: f64,
    pub raw_preamp_hiss_dbfs: f64,
    pub naive_fader_boosted_hiss_dbfs: f64,
    pub rerecorded_background_floor_dbfs: f64,
    pub hiss_advantage_over_fader_db: f64,
    pub playable_onset_frame: usize,
    pub dc_removed_left_lsbs: f64,
    pub dc_removed_right_lsbs: f64,
    pub estimated_f0_hz: f64,
    pub midband_birdie_count: usize,
    pub harmonic_tilt_deviation_db: f64,
}

/// Full-headroom `24-bit` re-recorded stereo output and diagnostics (`Law 48`).
#[derive(Clone, Debug)]
pub struct SoftTrackReRecordResult {
    pub left_24bit_ready: Vec<f64>,
    pub right_24bit_ready: Vec<f64>,
    pub sample_rate: u32,
    pub diagnostics: SoftTrackReRecordDiagnostics,
}

impl SoftTrackReRecordResult {
    /// Encodes the re-recorded concert-headroom stereo waveform into TPDF-dithered `24-bit` `WAVE` bytes.
    pub fn to_24bit_wav_bytes(&self) -> Vec<u8> {
        encode_stereo_24bit_tpdf_wav_bytes(
            &self.left_24bit_ready,
            &self.right_24bit_ready,
            self.sample_rate,
        )
    }
}

fn estimate_dominant_f0_post_onset(
    spec_pow: &[[f64; EQ_NUM_BINS]],
    onset_hop: usize,
    hz_per_bin: f64,
) -> f64 {
    let probe_start = (onset_hop + 3).min(spec_pow.len().saturating_sub(1));
    let probe_end = (onset_hop + 15).min(spec_pow.len());
    if probe_start >= probe_end {
        return 261.625_565;
    }
    let min_bin = ((55.0 / hz_per_bin).floor() as usize).max(1);
    let max_bin = ((1_600.0 / hz_per_bin).ceil() as usize).min(EQ_NUM_BINS - 2);
    let mut avg_pow = vec![0.0_f64; EQ_NUM_BINS];
    for frame in &spec_pow[probe_start..probe_end] {
        for b in min_bin..=max_bin {
            avg_pow[b] += frame[b];
        }
    }
    let max_p = avg_pow[min_bin..=max_bin]
        .iter()
        .copied()
        .fold(0.0_f64, f64::max);
    // Pick lowest-frequency strong local maximum (>= 18% of dominant partial power) as fundamental f0
    for b in min_bin..=max_bin {
        if avg_pow[b] >= avg_pow[b - 1]
            && avg_pow[b] >= avg_pow[b + 1]
            && avg_pow[b] >= 0.18 * max_p
            && max_p > 1.0e-18
        {
            let p_prev = avg_pow[b - 1].max(1.0e-24).ln();
            let p_curr = avg_pow[b].max(1.0e-24).ln();
            let p_next = avg_pow[b + 1].max(1.0e-24).ln();
            let denom = p_prev - 2.0 * p_curr + p_next;
            let delta = if denom.abs() > 1.0e-12 {
                0.5 * (p_prev - p_next) / denom
            } else {
                0.0
            };
            return ((b as f64) + delta.clamp(-0.5, 0.5)) * hz_per_bin;
        }
    }
    261.625_565
}

fn rerecord_single_soft_channel_unit_scale(
    raw_ch: &[f64],
    dc_bias: f64,
    onset_frame: usize,
    nominal_f0_opt: Option<f64>,
    sample_rate: u32,
) -> (Vec<f64>, f64, usize) {
    let total = raw_ch.len();
    if total == 0 {
        return (Vec::new(), 261.625_565, 0);
    }
    let win = build_sine_window_1024();
    let safe_dc = if dc_bias.is_finite() {
        dc_bias.clamp(-1.0e6, 1.0e6)
    } else {
        0.0
    };
    let ac: Vec<f64> = raw_ch
        .iter()
        .map(|&x| {
            if x.is_finite() {
                x.clamp(-1.0e6, 1.0e6) - safe_dc
            } else {
                0.0
            }
        })
        .collect();

    let num_hops = total.div_ceil(EQ_HOP_LEN) + 3;
    let mut spec_re = vec![[0.0_f64; EQ_NUM_BINS]; num_hops];
    let mut spec_im = vec![[0.0_f64; EQ_NUM_BINS]; num_hops];
    let mut spec_pow = vec![[0.0_f64; EQ_NUM_BINS]; num_hops];
    let mut re = [0.0_f64; EQ_WIN_LEN];
    let mut im = [0.0_f64; EQ_WIN_LEN];

    for h in 0..num_hops {
        let origin = (h as isize - 3) * (EQ_HOP_LEN as isize);
        for k in 0..EQ_WIN_LEN {
            let idx = origin + (k as isize);
            let s = if idx >= 0 && (idx as usize) < total {
                ac[idx as usize]
            } else {
                0.0
            };
            re[k] = s * win[k];
            im[k] = 0.0;
        }
        fft_radix2_eq(&mut re, &mut im, false);
        for b in 0..EQ_NUM_BINS {
            spec_re[h][b] = re[b];
            spec_im[h][b] = im[b];
            spec_pow[h][b] = re[b] * re[b] + im[b] * im[b];
        }
    }

    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let hz_per_bin = f64::from(safe_sr) / (EQ_WIN_LEN as f64);
    let max_f0 = 0.45 * f64::from(safe_sr);
    let onset_hop = (onset_frame / EQ_HOP_LEN + 3).min(num_hops.saturating_sub(1));
    let resolved_f0 = nominal_f0_opt
        .filter(|f| f.is_finite() && *f >= 25.0 && *f <= max_f0)
        .unwrap_or_else(|| estimate_dominant_f0_post_onset(&spec_pow, onset_hop, hz_per_bin));

    // 1. Per-channel 513-bin Rayleigh noise spectrum calibration (alpha = 4.2 < 1.2 kHz, 6.5 >= 1.2 kHz)
    let noise_hops_end = onset_hop.saturating_sub(3).max(4).min(num_hops);
    let mut raw_noise_pow = [1.0e-15_f64; EQ_NUM_BINS];
    for b in 0..EQ_NUM_BINS {
        let mut s = 0.0_f64;
        let mut cnt = 0_usize;
        for frame in &spec_pow[3.min(noise_hops_end)..noise_hops_end] {
            s += frame[b];
            cnt += 1;
        }
        if cnt > 0 {
            raw_noise_pow[b] = (s / (cnt as f64)).max(1.0e-15);
        }
    }
    let mut smooth_noise_pow = [1.0e-15_f64; EQ_NUM_BINS];
    let mut noise_pow = [1.0e-15_f64; EQ_NUM_BINS];
    for (b, slot) in noise_pow.iter_mut().enumerate() {
        let b0 = b.saturating_sub(2);
        let b1 = (b + 2).min(EQ_NUM_BINS - 1);
        let acc: f64 = raw_noise_pow[b0..=b1].iter().sum();
        let unbiased = (acc / ((b1 - b0 + 1) as f64)).max(1.0e-15);
        smooth_noise_pow[b] = unbiased;
        let hz = (b as f64) * hz_per_bin;
        let alpha_rayleigh = if hz < 1_200.0 { 4.2 } else { 6.5 };
        *slot = alpha_rayleigh * unbiased;
    }

    // 2. Instantaneous 35 ms hammer-contact transient lookahead shield (~6 hops at 5.80 ms/hop)
    let hammer_hops = ((0.035 * f64::from(safe_sr)) / (EQ_HOP_LEN as f64)).round() as usize;
    let is_hammer_window =
        |h: usize| -> bool { h + 1 >= onset_hop && h <= onset_hop + hammer_hops.max(5) };

    // 3. 5-Horizon Non-Overlapping (-8, -4, 0, +4, +8 = 185 ms, zero shared PCM) 4-of-5 Persistence
    //    + Stiff-String Harmonic Comb Corridor (> 900 Hz)
    let mut raw_gain = vec![[0.0_f64; EQ_NUM_BINS]; num_hops];

    for h in 0..num_hops {
        if h + 2 < onset_hop {
            continue;
        }
        let in_hammer = is_hammer_window(h);
        let mut assigned = [false; EQ_NUM_BINS];
        let mut peaks: Vec<(usize, f64)> = Vec::new();
        for b in 1..(EQ_NUM_BINS - 1) {
            let p = spec_pow[h][b];
            if p >= spec_pow[h][b - 1] && p >= spec_pow[h][b + 1] && p > noise_pow[b] {
                peaks.push((b, p));
            }
        }
        peaks.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        for (bp, p_curr) in peaks {
            if assigned[bp] {
                continue;
            }
            let freq_hz = (bp as f64) * hz_per_bin;
            if freq_hz > 5_200.0 {
                continue;
            }
            if !in_hammer && freq_hz > 900.0 {
                let b_stiff = 0.00042_f64;
                let mut on_harmonic_comb = false;
                for p_idx in 2..=24_usize {
                    let pf = p_idx as f64;
                    let fp = resolved_f0 * pf * (1.0 + b_stiff * pf * pf).sqrt();
                    if (freq_hz - fp).abs() <= 1.85 * hz_per_bin {
                        on_harmonic_comb = true;
                        break;
                    }
                }
                if !on_harmonic_comb {
                    continue;
                }
            }

            let p_traj = if in_hammer {
                let p_fwd = if h + 4 < num_hops {
                    spec_pow[h + 4][bp]
                } else {
                    p_curr
                };
                0.55 * p_curr + 0.45 * p_fwd
            } else {
                let p_m8 = if h >= 8 {
                    spec_pow[h - 8][bp]
                } else if h >= 4 {
                    spec_pow[h - 4][bp]
                } else {
                    p_curr
                };
                let p_m4 = if h >= 4 { spec_pow[h - 4][bp] } else { p_curr };
                let p_p4 = if h + 4 < num_hops {
                    spec_pow[h + 4][bp]
                } else {
                    p_curr
                };
                let p_p8 = if h + 8 < num_hops {
                    spec_pow[h + 8][bp]
                } else {
                    p_p4
                };
                let mut quint = [p_m8, p_m4, p_curr, p_p4, p_p8];
                quint.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                quint[1] // 4-of-5 non-overlapping persistence
            };

            let xi_gate = (p_traj / noise_pow[bp] - 1.0).max(0.0);
            let gain = if xi_gate <= 0.10 {
                0.0
            } else {
                let xi_true = (p_traj / smooth_noise_pow[bp] - 1.0).max(0.0);
                let w = xi_true / (1.0 + xi_true);
                let conf = ((xi_gate - 0.10) / 1.5).clamp(0.0, 1.0);
                (w * conf * conf).clamp(0.0, 1.0)
            };
            if gain <= 1.0e-4 {
                continue;
            }

            assigned[bp] = true;
            raw_gain[h][bp] = gain;
            if bp >= 1 && !assigned[bp - 1] && spec_pow[h][bp - 1] <= p_curr {
                assigned[bp - 1] = true;
                raw_gain[h][bp - 1] = gain;
            }
            if bp + 1 < EQ_NUM_BINS && !assigned[bp + 1] && spec_pow[h][bp + 1] <= p_curr {
                assigned[bp + 1] = true;
                raw_gain[h][bp + 1] = gain;
            }
        }
    }

    // Passive post-attack decay envelope forbidding spontaneous mid-tail Rayleigh birdies
    let mut clean_re = vec![[0.0_f64; EQ_NUM_BINS]; num_hops];
    let mut clean_im = vec![[0.0_f64; EQ_NUM_BINS]; num_hops];
    let mut bin_conf = vec![[0.0_f64; EQ_NUM_BINS]; num_hops];
    let mut env_cap = [0.0_f64; EQ_NUM_BINS];
    let mut midband_birdies = 0_usize;

    for h in 0..num_hops {
        if h + 2 < onset_hop {
            continue;
        }
        for b in 1..(EQ_NUM_BINS - 1) {
            let g_sm = if h <= onset_hop + hammer_hops.max(5) {
                let g = raw_gain[h][b];
                env_cap[b] = env_cap[b].max(g);
                g
            } else {
                let h0 = h.saturating_sub(2).max(onset_hop);
                let h1 = (h + 2).min(num_hops - 1);
                let mut gs = 0.0_f64;
                for frame_g in &raw_gain[h0..=h1] {
                    gs += frame_g[b];
                }
                let avg_g = gs / ((h1 - h0 + 1) as f64);
                let allowed = (env_cap[b] * 1.35).min(1.0);
                let bounded = avg_g.min(allowed);
                env_cap[b] = (0.985 * env_cap[b]).max(bounded);
                bounded
            };
            clean_re[h][b] = spec_re[h][b] * g_sm;
            clean_im[h][b] = spec_im[h][b] * g_sm;
            bin_conf[h][b] = g_sm;

            // Audit off-comb midband Rayleigh birdies during post-attack decay tail
            let freq_hz = (b as f64) * hz_per_bin;
            if h > onset_hop + 12 && (1_200.0..=5_200.0).contains(&freq_hz) && g_sm > 0.05 {
                let b_stiff = 0.00042_f64;
                let on_comb = (2..=24_usize).any(|p_idx| {
                    let pf = p_idx as f64;
                    let fp = resolved_f0 * pf * (1.0 + b_stiff * pf * pf).sqrt();
                    (freq_hz - fp).abs() <= 2.85 * hz_per_bin
                });
                if !on_comb {
                    midband_birdies += 1;
                }
            }
        }
    }

    // 4. Trichord-safe onset-bounded complex phasor demodulation (3 hops < 520 Hz, 5 hops >= 520 Hz)
    let mut polished_re = clean_re.clone();
    let mut polished_im = clean_im.clone();
    let sustain_start_hop = onset_hop + 4;

    for h in sustain_start_hop..num_hops.saturating_sub(2) {
        for b in 1..(EQ_NUM_BINS - 1) {
            if bin_conf[h][b] < 0.35 {
                continue;
            }
            let freq_hz = (b as f64) * hz_per_bin;
            let half_span: isize = if freq_hz < 520.0 { 1 } else { 2 };
            let nominal_dphi = TAU * (b as f64) * (EQ_HOP_LEN as f64) / (EQ_WIN_LEN as f64);

            let ph_prev = clean_im[h - 1][b].atan2(clean_re[h - 1][b]);
            let ph_curr = clean_im[h][b].atan2(clean_re[h][b]);
            let ph_next = clean_im[h + 1][b].atan2(clean_re[h + 1][b]);
            let d1 = nominal_dphi + wrap_phase_pi((ph_curr - ph_prev) - nominal_dphi);
            let d2 = nominal_dphi + wrap_phase_pi((ph_next - ph_curr) - nominal_dphi);
            let dphi = (0.5 * (d1 + d2)).clamp(nominal_dphi - PI * 0.75, nominal_dphi + PI * 0.75);

            let (mut acc_re, mut acc_im, mut w_sum) = (0.0_f64, 0.0_f64, 0.0_f64);
            for k_off in -half_span..=half_span {
                let hk = (h as isize + k_off) as usize;
                if hk < sustain_start_hop || hk >= num_hops {
                    continue;
                }
                let w_tap = if k_off == 0 {
                    0.44
                } else if k_off.abs() == 1 {
                    0.22
                } else {
                    0.06
                };
                let rot = -(k_off as f64) * dphi;
                let (sr_ang, cr_ang) = rot.sin_cos();
                let xr = clean_re[hk][b];
                let xi = clean_im[hk][b];
                acc_re += w_tap * (xr * cr_ang - xi * sr_ang);
                acc_im += w_tap * (xr * sr_ang + xi * cr_ang);
                w_sum += w_tap;
            }
            if w_sum > 1.0e-9 {
                polished_re[h][b] = acc_re / w_sum;
                polished_im[h][b] = acc_im / w_sum;
            }
        }
    }

    // 5. Tight-Frame 4x-COLA Synthesis (frame bound B = 2.0 -> 0.00 dB artificial EQ tilt)
    let mut out = vec![0.0_f64; total];
    for h in 0..num_hops {
        re.fill(0.0);
        im.fill(0.0);
        re[..EQ_NUM_BINS].copy_from_slice(&polished_re[h]);
        im[..EQ_NUM_BINS].copy_from_slice(&polished_im[h]);
        im[0] = 0.0;
        im[EQ_WIN_LEN / 2] = 0.0;
        for b in 1..(EQ_WIN_LEN / 2) {
            re[EQ_WIN_LEN - b] = re[b];
            im[EQ_WIN_LEN - b] = -im[b];
        }
        fft_radix2_eq(&mut re, &mut im, true);
        let origin = (h as isize - 3) * (EQ_HOP_LEN as isize);
        let k0 = (-origin).max(0) as usize;
        let k1 = ((total as isize - origin).max(0) as usize).min(EQ_WIN_LEN);
        for k in k0..k1 {
            let dst = (origin + (k as isize)) as usize;
            out[dst] += 0.5 * re[k] * win[k];
        }
    }

    (out, resolved_f0, midband_birdies)
}

fn measure_harmonic_spectral_tilt_deviation_db(
    raw_ac: &[f64],
    rerec_scaled: &[f64],
    onset_frame: usize,
    f0_hz: f64,
    sample_rate: u32,
) -> f64 {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    if !f0_hz.is_finite() || f0_hz <= 0.0 {
        return 0.0;
    }
    let start = onset_frame.saturating_add((0.060 * f64::from(safe_sr)) as usize);
    if start.saturating_add(EQ_WIN_LEN) > raw_ac.len().min(rerec_scaled.len()) {
        return 0.0;
    }
    let win = build_sine_window_1024();
    let measure_partial_amps = |sig: &[f64]| -> [f64; 4] {
        let mut re = [0.0_f64; EQ_WIN_LEN];
        let mut im = [0.0_f64; EQ_WIN_LEN];
        for k in 0..EQ_WIN_LEN {
            let v = sig[start + k];
            re[k] = if v.is_finite() {
                v.clamp(-1.0e6, 1.0e6) * win[k]
            } else {
                0.0
            };
        }
        fft_radix2_eq(&mut re, &mut im, false);
        let hz_per_bin = f64::from(safe_sr) / (EQ_WIN_LEN as f64);
        let mut amps = [1.0e-15_f64; 4];
        for (idx, p) in [1_usize, 2, 3, 4].iter().enumerate() {
            let pf = *p as f64;
            let raw_cb = (f0_hz * pf * (1.0 + 0.00042 * pf * pf).sqrt()) / hz_per_bin;
            if !raw_cb.is_finite() || raw_cb > (EQ_NUM_BINS as f64) {
                continue;
            }
            let cb = (raw_cb.round().clamp(0.0, (EQ_NUM_BINS - 1) as f64)) as usize;
            let lo = cb.saturating_sub(2).max(1);
            let hi = cb.saturating_add(2).min(EQ_NUM_BINS - 2);
            if lo > hi {
                continue;
            }
            let mut pk = 1.0e-15_f64;
            for b in lo..=hi {
                pk = pk.max(re[b].hypot(im[b]));
            }
            amps[idx] = pk;
        }
        amps
    };

    let raw_amps = measure_partial_amps(raw_ac);
    let rec_amps = measure_partial_amps(rerec_scaled);
    if raw_amps[0] <= 1.0e-12 || rec_amps[0] <= 1.0e-12 {
        return 0.0;
    }
    let mut max_tilt_dev = 0.0_f64;
    for idx in 1..4 {
        if raw_amps[idx] >= raw_amps[0] * 0.02 {
            let raw_rel_db = 20.0 * (raw_amps[idx] / raw_amps[0]).log10();
            let rec_rel_db = 20.0 * (rec_amps[idx] / rec_amps[0]).log10();
            max_tilt_dev = max_tilt_dev.max((rec_rel_db - raw_rel_db).abs());
        }
    }
    if max_tilt_dev.is_finite() {
        max_tilt_dev
    } else {
        0.0
    }
}

/// Re-records a dedicated soft-velocity (`pianissimo`) mono or stereo `UniversalWav` onto a full
/// `24-bit` concert-headroom canvas (`target_peak_dbfs`, typically `-2.50 dBFS`) with `0.00 dB`
/// artificial EQ tilt (`Law 48`).
pub fn rerecord_soft_track_to_24bit_headroom(
    wav: &UniversalWav,
    target_peak_dbfs: f64,
    nominal_f0_opt: Option<f64>,
) -> SoftTrackReRecordResult {
    let sr = wav.sample_rate.clamp(8_000, 384_000);
    let clamped_target_db = if target_peak_dbfs.is_finite() {
        target_peak_dbfs.clamp(-24.0, -0.5)
    } else {
        -2.5
    };
    let raw_l = wav.ch_data.first().map_or(&[][..], Vec::as_slice);
    let raw_r = if wav.channels > 1 && wav.ch_data.len() > 1 {
        wav.ch_data[1].as_slice()
    } else {
        raw_l
    };
    let n = raw_l.len().min(raw_r.len());
    if n == 0 {
        let max_f0 = 0.45 * f64::from(sr);
        let safe_f0 = nominal_f0_opt
            .filter(|f| f.is_finite() && *f >= 25.0 && *f <= max_f0)
            .unwrap_or(261.625_565);
        return SoftTrackReRecordResult {
            left_24bit_ready: Vec::new(),
            right_24bit_ready: Vec::new(),
            sample_rate: sr,
            diagnostics: SoftTrackReRecordDiagnostics {
                label: String::from("EmptySoftZone"),
                raw_ac_peak_dbfs: -144.0,
                target_peak_dbfs: clamped_target_db,
                applied_uniform_gain_db: 0.0,
                raw_effective_bits: 0.0,
                raw_preamp_hiss_dbfs: -144.0,
                naive_fader_boosted_hiss_dbfs: -144.0,
                rerecorded_background_floor_dbfs: -144.0,
                hiss_advantage_over_fader_db: 0.0,
                playable_onset_frame: 0,
                dc_removed_left_lsbs: 0.0,
                dc_removed_right_lsbs: 0.0,
                estimated_f0_hz: safe_f0,
                midband_birdie_count: 0,
                harmonic_tilt_deviation_db: 0.0,
            },
        };
    }

    let clamp_sample = |v: f64| {
        if v.is_finite() {
            v.clamp(-1.0e6, 1.0e6)
        } else {
            0.0
        }
    };
    let pre_n = ((0.120 * f64::from(sr)) as usize).min(n / 3).max(1);
    let dc_l = raw_l[..pre_n].iter().map(|&v| clamp_sample(v)).sum::<f64>() / (pre_n as f64);
    let dc_r = raw_r[..pre_n].iter().map(|&v| clamp_sample(v)).sum::<f64>() / (pre_n as f64);

    let mut pre_hiss_e = 0.0_f64;
    for i in 0..pre_n {
        let al = clamp_sample(raw_l[i]) - dc_l;
        let ar = clamp_sample(raw_r[i]) - dc_r;
        pre_hiss_e += 0.5 * (al * al + ar * ar);
    }
    let sigma_hiss = (pre_hiss_e / (pre_n as f64)).sqrt();

    let mut ac_peak = 1.0e-12_f64;
    for i in 0..n {
        let vl = clamp_sample(raw_l[i]);
        let vr = clamp_sample(raw_r[i]);
        ac_peak = ac_peak.max((vl - dc_l).abs()).max((vr - dc_r).abs());
    }
    let onset_thr = (sigma_hiss * 8.5).max(ac_peak * 0.10);
    let mut raw_onset = 0_usize;
    for i in 0..n {
        let vl = if raw_l[i].is_finite() { raw_l[i] } else { 0.0 };
        let vr = if raw_r[i].is_finite() { raw_r[i] } else { 0.0 };
        if (vl - dc_l).abs() > onset_thr || (vr - dc_r).abs() > onset_thr {
            raw_onset = i;
            break;
        }
    }
    let preroll = ((0.0025 * f64::from(sr)).round() as usize).max(1);
    let playable_onset = raw_onset.saturating_sub(preroll);

    let (unit_l, est_f0_l, birdies_l) = rerecord_single_soft_channel_unit_scale(
        &raw_l[..n],
        dc_l,
        playable_onset,
        nominal_f0_opt,
        sr,
    );
    let (unit_r, _, birdies_r) = rerecord_single_soft_channel_unit_scale(
        &raw_r[..n],
        dc_r,
        playable_onset,
        Some(est_f0_l),
        sr,
    );

    let clean_peak = unit_l
        .iter()
        .chain(unit_r.iter())
        .fold(
            1.0e-12_f64,
            |m, &v| if v.is_finite() { m.max(v.abs()) } else { m },
        );
    let target_peak_lin = 10.0_f64.powf(clamped_target_db / 20.0);
    let uniform_concert_gain = target_peak_lin / clean_peak;

    let left_24bit_ready: Vec<f64> = unit_l.iter().map(|&v| v * uniform_concert_gain).collect();
    let right_24bit_ready: Vec<f64> = unit_r.iter().map(|&v| v * uniform_concert_gain).collect();

    // Measure high-band (> 2.8 kHz) background floor during sustain/tail after full-headroom boost
    // using a 4-term Blackman-Harris (-92 dB sidelobe) window so low-band fundamentals never leak into > 2.8 kHz
    let hs0 =
        (playable_onset + ((1.10 * f64::from(sr)) as usize)).min(n.saturating_sub(EQ_WIN_LEN));
    let mut bh_win = [0.0_f64; EQ_WIN_LEN];
    let mut w2_sum = 0.0_f64;
    for (k, slot) in bh_win.iter_mut().enumerate() {
        let ph = TAU * (k as f64) / ((EQ_WIN_LEN - 1) as f64);
        let w = 0.358_75 - 0.488_29 * ph.cos() + 0.141_28 * (2.0 * ph).cos()
            - 0.011_68 * (3.0 * ph).cos();
        *slot = w;
        w2_sum += w * w;
    }
    let b_hi_start =
        (((2_800.0 * (EQ_WIN_LEN as f64)) / f64::from(sr)).ceil() as usize).min(EQ_WIN_LEN / 2);
    let fader_gain_lin = target_peak_lin / ac_peak;
    let measure_hb_dbfs = |sig: &[f64], gain_scale: f64, dc_off: f64| -> f64 {
        let mut h_re = [0.0_f64; EQ_WIN_LEN];
        let mut h_im = [0.0_f64; EQ_WIN_LEN];
        for (k, &w) in bh_win.iter().enumerate() {
            if hs0 + k < sig.len() {
                let s = clamp_sample(sig[hs0 + k]);
                h_re[k] = (s - dc_off) * gain_scale * w;
            }
        }
        fft_radix2_eq(&mut h_re, &mut h_im, false);
        let mut hf_e = 0.0_f64;
        for b in b_hi_start..(EQ_WIN_LEN / 2) {
            let p = 2.0 * (h_re[b] * h_re[b] + h_im[b] * h_im[b]);
            if p.is_finite() {
                hf_e += p;
            }
        }
        10.0 * ((hf_e / ((EQ_WIN_LEN as f64) * w2_sum.max(1.0))).max(1.0e-24)).log10()
    };
    let rerec_tail_dbfs = measure_hb_dbfs(&left_24bit_ready, 1.0, 0.0);
    let raw_hiss_dbfs = 20.0 * sigma_hiss.max(1.0e-15).log10();
    let naive_boosted_hiss_dbfs = measure_hb_dbfs(&raw_l[..n], fader_gain_lin, dc_l);

    let lsb_scale = if wav.bits_per_sample >= 24 {
        8_388_608.0
    } else {
        32_768.0
    };
    let max_steps = (ac_peak * lsb_scale).round().max(1.0);
    let eff_bits = (max_steps * 2.0).log2();

    let raw_ac_l: Vec<f64> = raw_l[..n]
        .iter()
        .map(|&v| {
            if v.is_finite() {
                clamp_sample(v) - dc_l
            } else {
                0.0
            }
        })
        .collect();
    let tilt_dev_db = measure_harmonic_spectral_tilt_deviation_db(
        &raw_ac_l,
        &left_24bit_ready,
        playable_onset,
        est_f0_l,
        sr,
    );

    SoftTrackReRecordResult {
        left_24bit_ready,
        right_24bit_ready,
        sample_rate: sr,
        diagnostics: SoftTrackReRecordDiagnostics {
            label: String::from("SoftTrack24BitReRecord"),
            raw_ac_peak_dbfs: 20.0 * ac_peak.log10(),
            target_peak_dbfs: clamped_target_db,
            applied_uniform_gain_db: 20.0 * uniform_concert_gain.log10(),
            raw_effective_bits: eff_bits,
            raw_preamp_hiss_dbfs: raw_hiss_dbfs,
            naive_fader_boosted_hiss_dbfs: naive_boosted_hiss_dbfs,
            rerecorded_background_floor_dbfs: rerec_tail_dbfs,
            hiss_advantage_over_fader_db: (naive_boosted_hiss_dbfs - rerec_tail_dbfs).max(0.0),
            playable_onset_frame: playable_onset,
            dc_removed_left_lsbs: dc_l * lsb_scale,
            dc_removed_right_lsbs: dc_r * lsb_scale,
            estimated_f0_hz: est_f0_l,
            midband_birdie_count: birdies_l + birdies_r,
            harmonic_tilt_deviation_db: tilt_dev_db,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn law48_soft_track_8_8bit_rerecord_hiss_advantage_zero_birdies_and_zero_eq_tilt() {
        let sr = 44_100_u32;
        let frames = 88_200_usize; // 2.0 s stereo
        let onset = 8_820_usize; // 200 ms pre-hammer lead-in
        let mut left = vec![0.0_f64; frames];
        let mut right = vec![0.0_f64; frames];

        let mut rng: u64 = 0xA5A5_5A5A_F0F0_0F0F;
        let mut next_hiss = || -> f64 {
            rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let u1 = ((rng >> 32) as f64) / (u32::MAX as f64);
            rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let u2 = ((rng >> 32) as f64) / (u32::MAX as f64);
            (u1 + u2 - 1.0) * 0.000_16 // ~ -76 dBFS studio preamp hiss
        };

        let dc_bias = 17.0 / 32_768.0;
        let f0 = 440.0_f64; // A4 pianissimo (~ -43 dBFS peak = ~8.8 effective bits in 16-bit PCM)
        for i in 0..frames {
            let hl = next_hiss();
            let hr = next_hiss();
            let mut sig = 0.0_f64;
            if i >= onset {
                let t = ((i - onset) as f64) / f64::from(sr);
                for p in 1..=5_usize {
                    let pf = p as f64;
                    let fp = f0 * pf * (1.0 + 0.00042 * pf * pf).sqrt();
                    let env = (-t * (0.95 + 0.25 * pf)).exp();
                    sig += (0.0046 / (pf * pf)) * env * (TAU * fp * t).sin();
                }
            }
            left[i] = ((dc_bias + sig + hl) * 32_768.0)
                .round()
                .clamp(-32_768.0, 32_767.0)
                / 32_768.0;
            right[i] = ((dc_bias + 0.88 * sig + hr) * 32_768.0)
                .round()
                .clamp(-32_768.0, 32_767.0)
                / 32_768.0;
        }

        let wav = UniversalWav {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 16,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![left, right],
        };

        let res = rerecord_soft_track_to_24bit_headroom(&wav, -2.50, Some(f0));
        let d = &res.diagnostics;

        assert!(
            (d.raw_effective_bits - 8.8).abs() < 0.5,
            "expected ~8.8-bit starved soft track, got {:.2} bits",
            d.raw_effective_bits
        );
        assert!(
            d.hiss_advantage_over_fader_db >= 55.0,
            "expected >= +55 dB high-band (> 2.8 kHz) floor advantage over peak-normalized fader, got {:+.2} dB",
            d.hiss_advantage_over_fader_db
        );
        assert_eq!(
            d.midband_birdie_count, 0,
            "expected 0 midband Rayleigh birdies, got {}",
            d.midband_birdie_count
        );
        assert!(
            d.harmonic_tilt_deviation_db < 0.25,
            "expected < 0.25 dB harmonic spectral-tilt deviation (0.00 dB artificial EQ), got {:.3} dB",
            d.harmonic_tilt_deviation_db
        );

        let wav24 = res.to_24bit_wav_bytes();
        assert!(wav24.len() > 44 + frames * 6 - 12);
    }

    #[test]
    fn adversarial_soft_track_rerecorder_clamps_sr_and_extreme_samples() {
        // B8 & B10: raw sample_rate = u32::MAX and 1.0e200 / NaN samples must stay finite and bounded
        let mut left = vec![0.0_f64; 2048];
        let mut right = vec![0.0_f64; 2048];
        left[300] = 1.0e200;
        right[300] = f64::NAN;
        for i in 400..1800 {
            let t = (i as f64) / 48_000.0;
            left[i] = 0.05 * (TAU * 440.0 * t).sin();
            right[i] = 0.05 * (TAU * 440.0 * t).sin();
        }
        let wav = UniversalWav {
            channels: 2,
            sample_rate: u32::MAX,
            bits_per_sample: 16,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![left, right],
        };
        let res = rerecord_soft_track_to_24bit_headroom(&wav, f64::NAN, Some(f64::INFINITY));
        assert!(res.sample_rate <= 384_000);
        assert!(res.left_24bit_ready.iter().all(|v| v.is_finite()));
        assert!(res.right_24bit_ready.iter().all(|v| v.is_finite()));
        assert!(res.diagnostics.raw_ac_peak_dbfs.is_finite());
        assert!(res.diagnostics.applied_uniform_gain_db.is_finite());
        assert!(res.diagnostics.rerecorded_background_floor_dbfs.is_finite());
        assert!(res.diagnostics.naive_fader_boosted_hiss_dbfs.is_finite());
        assert!(res.diagnostics.harmonic_tilt_deviation_db.is_finite());

        let mut burst_l = vec![0.0_f64; 8_192];
        for (i, slot) in burst_l.iter_mut().enumerate().skip(512) {
            let t = (i as f64) / 48_000.0;
            *slot = 0.04 * (TAU * 440.0 * t).sin();
        }
        burst_l[3_500] = 1.0e308;
        burst_l[3_501] = -1.0e308;
        let wav_burst = UniversalWav {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 24,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![burst_l],
        };
        let res_burst = rerecord_soft_track_to_24bit_headroom(&wav_burst, -2.5, Some(440.0));
        assert!(res_burst.diagnostics.harmonic_tilt_deviation_db.is_finite());
    }
}
