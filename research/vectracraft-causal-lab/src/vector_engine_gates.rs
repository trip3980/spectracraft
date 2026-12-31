// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Perceptual 7-Gate QA Auditor (Section 16.1) and Stiff-String vs Faraday Hum Classifiers.

use super::*;

/// Verdict for each of the 7 perceptual QA gates in Section 16.1.
#[derive(Clone, Debug, PartialEq)]
pub struct SevenGatesAuditReport {
    pub gate1_tin_can_pass: bool,
    pub gate1_margin_db: f64,
    pub gate2_smooth_shelf_pass: bool,
    pub gate2_max_prominence_db: f64,
    pub gate3_mono_compatibility_pass: bool,
    pub gate3_max_downmix_error: f64,
    pub gate3_correlation: f64,
    pub gate4_click_continuity_pass: bool,
    pub gate4_max_second_diff: f64,
    pub gate4_final_tail_rms_dbfs: f64,
    pub gate5_loudness_match_pass: bool,
    pub gate5_body_delta_db: f64,
    pub gate6_mains_hum_pass: bool,
    pub gate6_max_hum_dbfs: f64,
    pub gate7_anti_sine_stream_fusion_pass: bool,
    pub gate7_overtone_ratio_db: f64,
    pub gate7_pitch_relaxation_cents: f64,
    pub all_gates_passed: bool,
}

/// Audit all 7 perceptual regression inequalities of `02_VECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md`
/// Section 16.1 from real DSP measurements across `(x_raw, x_healed, left, right, v_mid)`.
pub fn audit_seven_gates(
    x_raw: &[f64],
    x_healed: &[f64],
    left: &[f64],
    right: &[f64],
    v_mid: &[f64],
    f0_hz: f64,
    sample_rate: f64,
) -> SevenGatesAuditReport {
    let n = x_raw
        .len()
        .min(x_healed.len())
        .min(left.len())
        .min(right.len())
        .min(v_mid.len());
    let has_non_finite = x_raw[..n].iter().any(|v| !v.is_finite())
        || x_healed[..n].iter().any(|v| !v.is_finite())
        || left[..n].iter().any(|v| !v.is_finite())
        || right[..n].iter().any(|v| !v.is_finite())
        || v_mid[..n].iter().any(|v| !v.is_finite());
    if n < 64 || !sample_rate.is_finite() || sample_rate <= 0.0 || has_non_finite {
        return SevenGatesAuditReport {
            gate1_tin_can_pass: false,
            gate1_margin_db: -120.0,
            gate2_smooth_shelf_pass: false,
            gate2_max_prominence_db: 99.0,
            gate3_mono_compatibility_pass: false,
            gate3_max_downmix_error: 1.0,
            gate3_correlation: 0.0,
            gate4_click_continuity_pass: false,
            gate4_max_second_diff: 1.0,
            gate4_final_tail_rms_dbfs: 0.0,
            gate5_loudness_match_pass: false,
            gate5_body_delta_db: 99.0,
            gate6_mains_hum_pass: false,
            gate6_max_hum_dbfs: 0.0,
            gate7_anti_sine_stream_fusion_pass: false,
            gate7_overtone_ratio_db: -120.0,
            gate7_pitch_relaxation_cents: 0.0,
            all_gates_passed: false,
        };
    }

    let safe_fs = sample_rate.clamp(1.0, 384_000.0);
    let safe_f0 = if f0_hz.is_finite() && f0_hz > 20.0 {
        f0_hz.clamp(20.0, (0.45 * safe_fs).max(20.0))
    } else {
        110.0
    };
    let body_end = (n / 2).max(64).min(n);
    let analysis_end = body_end.min(8192);

    let mut downmix = Vec::with_capacity(n);
    for i in 0..n {
        let l = left[i].clamp(-1.0e6, 1.0e6);
        let r = right[i].clamp(-1.0e6, 1.0e6);
        downmix.push(0.5 * (l + r));
    }

    // Gate 1: Anti-Tin-Can Full-Range Self-Sufficiency (Law 23, Sec. 25)
    let base_low_mid_db = band_energy(&x_healed[..analysis_end], 200.0, 600.0, sample_rate);
    let e_mid_body = band_energy(&v_mid[..analysis_end], 200.0, 600.0, sample_rate);
    let e_mid_presence = band_energy(&v_mid[..analysis_end], 1400.0, 4500.0, sample_rate);
    let raw_margin = e_mid_body - e_mid_presence;
    let gate1_margin_db = if raw_margin.is_finite() {
        raw_margin
    } else {
        -120.0
    };
    let gate1_tin_can_pass =
        raw_margin.is_finite() && (base_low_mid_db <= -45.0 || gate1_margin_db >= -8.0);

    // Gate 2: Smooth Shelf / Anti-Resonant-Ring Gate (Law 23, Sec. 16.1)
    let raw_prom = compute_transfer_prominence_db(
        &x_healed[..analysis_end],
        &v_mid[..analysis_end],
        sample_rate,
    );
    let gate2_max_prominence_db = if raw_prom.is_finite() { raw_prom } else { 99.0 };
    let gate2_smooth_shelf_pass = raw_prom.is_finite() && gate2_max_prominence_db <= 4.5;

    // Gate 3: Exact Mono Downmix & Constructive Coupling Gate (Laws 19 & 24.4, Sec. 16.1)
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    for i in 0..n {
        let xh = x_healed[i].clamp(-1.0e6, 1.0e6);
        let vm = v_mid[i].clamp(-1.0e6, 1.0e6);
        num += (downmix[i] - xh) * vm;
        den += vm * vm;
    }
    let g_vec = if num.is_finite() && den.is_finite() && den > 1.0e-18 {
        (num / den).clamp(0.0, 4.0)
    } else {
        0.0
    };
    let mut max_downmix_err = 0.0_f64;
    for i in 0..n {
        let xh = x_healed[i].clamp(-1.0e6, 1.0e6);
        let vm = v_mid[i].clamp(-1.0e6, 1.0e6);
        let target = xh + g_vec * vm;
        let diff = (downmix[i] - target).abs();
        if diff.is_finite() && diff > max_downmix_err {
            max_downmix_err = diff;
        }
    }
    let corr = compute_correlation(&x_healed[..n], &v_mid[..n]);
    let gate3_mono_compatibility_pass = max_downmix_err.is_finite()
        && corr.is_finite()
        && max_downmix_err <= 1.0e-12
        && corr >= 0.90;

    // Gate 4: Sample-Level Click & Silent-Tail Continuity Gate (Law 18, Sec. 16.1)
    let max_d2_raw = compute_max_second_difference(&x_raw[..n]);
    let max_d2_left = compute_max_second_difference(&left[..n]);
    let max_d2_right = compute_max_second_difference(&right[..n]);
    let max_d2_stereo = max_d2_left.max(max_d2_right);
    let d2_ratio = max_d2_stereo / max_d2_raw.max(1.0e-12);
    let win_35ms = ((0.035 * safe_fs).round() as usize).clamp(1, n);
    let tail_start_35 = n - win_35ms;
    let tail_stereo_e: f64 = (tail_start_35..n)
        .map(|i| {
            let l = left[i].clamp(-1.0e6, 1.0e6);
            let r = right[i].clamp(-1.0e6, 1.0e6);
            0.5 * (l * l + r * r)
        })
        .sum::<f64>()
        / (win_35ms as f64);
    let tail_rms_dbfs = if tail_stereo_e.is_finite() {
        10.0 * tail_stereo_e.max(1.0e-24).log10()
    } else {
        0.0
    };
    let gate4_click_continuity_pass = d2_ratio.is_finite()
        && tail_rms_dbfs.is_finite()
        && d2_ratio <= 1.15
        && tail_rms_dbfs <= -75.0;

    // Gate 5: Honest Loudness-Matched Main-Body A/B Gate (Law 19, Sec. 16.1)
    let raw_body_rms = rms_db(&x_raw[..body_end]);
    let dm_body_rms = rms_db(&downmix[..body_end]);
    let raw_body_delta = (dm_body_rms - raw_body_rms).abs();
    let gate5_body_delta_db = if raw_body_delta.is_finite() {
        raw_body_delta
    } else {
        99.0
    };
    let gate5_loudness_match_pass = raw_body_delta.is_finite() && gate5_body_delta_db <= 0.25;

    // Gate 6: Zero Odd/Even Mains-Transformer Hum Survival Gate (Law 24.1, Sec. 16.1)
    let grid_hz = detect_mains_grid_hz(&x_raw[..n], safe_fs);
    let min_hum_win = scale_invariant_window_size(4096, safe_fs.round() as u32);
    let hum_seg_start = if n >= min_hum_win { (n * 2) / 3 } else { 0 };
    let dm_tail = &downmix[hum_seg_start..n];
    let vm_tail = &v_mid[hum_seg_start..n];
    let mut max_dm_hum_db = -160.0_f64;
    let mut max_vm_hum_db = -160.0_f64;
    for k in 1..=N_MAINS_HARMONICS {
        let fh = (k as f64) * grid_hz;
        if fh < SUB_F0_NOTCH_SAFETY_RATIO * safe_f0 {
            let dm_h = narrowband_power_db(dm_tail, fh, 6.0, safe_fs);
            let vm_h = narrowband_power_db(vm_tail, fh, 6.0, safe_fs);
            if dm_h.is_finite() && dm_h > max_dm_hum_db {
                max_dm_hum_db = dm_h;
            }
            if vm_h.is_finite() && vm_h > max_vm_hum_db {
                max_vm_hum_db = vm_h;
            }
        }
    }
    let gate6_max_hum_dbfs = max_dm_hum_db.max(max_vm_hum_db);
    let gate6_mains_hum_pass = max_dm_hum_db <= -90.0 && max_vm_hum_db <= -95.0;

    // Gate 7: Anti-Sine-Drone Stream-Fusion & Monotonic Solo-Tail Decay Gate (Laws 24.2–24.4)
    let decay_start = (n / 3).min(n - 32);
    let decay_end = ((n * 4) / 5).max(decay_start + 32).min(n);
    let decay_slice = &downmix[decay_start..decay_end];
    let e_f0 = band_energy(decay_slice, 0.88 * safe_f0, 1.12 * safe_f0, safe_fs);
    let e_overtones = band_energy(decay_slice, 1.85 * safe_f0, 4.15 * safe_f0, safe_fs);
    let raw_overtone_ratio = e_overtones - e_f0;
    let gate7_overtone_ratio_db = if raw_overtone_ratio.is_finite() {
        raw_overtone_ratio
    } else {
        -120.0
    };
    let gate7_pitch_relaxation_cents =
        estimate_tail_pitch_std_cents(&downmix[decay_start..n], safe_f0, safe_fs);
    let max_solo_step_db = max_solo_tail_window_step_db(&v_mid[(n / 5)..n], safe_fs);
    let gate7_anti_sine_stream_fusion_pass = raw_overtone_ratio.is_finite()
        && gate7_overtone_ratio_db >= -24.0
        && gate7_pitch_relaxation_cents.is_finite()
        && gate7_pitch_relaxation_cents >= 0.35
        && max_solo_step_db.is_finite()
        && max_solo_step_db <= 0.5;

    let all_passed = gate1_tin_can_pass
        && gate2_smooth_shelf_pass
        && gate3_mono_compatibility_pass
        && gate4_click_continuity_pass
        && gate5_loudness_match_pass
        && gate6_mains_hum_pass
        && gate7_anti_sine_stream_fusion_pass;

    SevenGatesAuditReport {
        gate1_tin_can_pass,
        gate1_margin_db,
        gate2_smooth_shelf_pass,
        gate2_max_prominence_db,
        gate3_mono_compatibility_pass,
        gate3_max_downmix_error: max_downmix_err,
        gate3_correlation: corr,
        gate4_click_continuity_pass,
        gate4_max_second_diff: max_d2_stereo,
        gate4_final_tail_rms_dbfs: tail_rms_dbfs,
        gate5_loudness_match_pass,
        gate5_body_delta_db,
        gate6_mains_hum_pass,
        gate6_max_hum_dbfs,
        gate7_anti_sine_stream_fusion_pass,
        gate7_overtone_ratio_db,
        gate7_pitch_relaxation_cents,
        all_gates_passed: all_passed,
    }
}

/// Hann-windowed DFT band energy (`dBFS`) across `[f_low, f_high]` using fast phasor recurrence.
pub fn band_energy(sig: &[f64], f_low: f64, f_high: f64, fs: f64) -> f64 {
    let n_total = sig.len();
    if n_total == 0
        || !fs.is_finite()
        || fs <= 0.0
        || !f_low.is_finite()
        || !f_high.is_finite()
        || f_high < 0.0
        || f_high < f_low
    {
        return -160.0;
    }
    let safe_fs = fs.clamp(8_000.0, 384_000.0);
    let f_lo = f_low.max(0.0);
    if f_lo > safe_fs * 0.5 {
        return -160.0;
    }
    let n = n_total.min(scale_invariant_window_size(4096, safe_fs.round() as u32));
    let k_low = ((f_lo * (n as f64) / safe_fs).floor() as usize).max(1);
    let k_high = ((f_high.min(safe_fs * 0.5) * (n as f64) / safe_fs).ceil() as usize).min(n / 2);
    if k_low > k_high {
        return -160.0;
    }
    let mut windowed = Vec::with_capacity(n);
    let denom_w = (n.saturating_sub(1)).max(1) as f64;
    for (i, &v) in sig.iter().take(n).enumerate() {
        let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom_w).cos());
        let s = if v.is_finite() {
            v.clamp(-1.0e6, 1.0e6) * w
        } else {
            0.0
        };
        windowed.push(s);
    }
    let norm_sq = ((n as f64) * 0.5).powi(2).max(1.0);
    let mut energy = 0.0_f64;
    for k in k_low..=k_high {
        let step = 2.0 * PI * (k as f64) / (n as f64);
        let (sin_step, cos_step) = step.sin_cos();
        let mut c = 1.0_f64;
        let mut s = 0.0_f64;
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        for &wv in &windowed {
            re += wv * c;
            im -= wv * s;
            let next_c = c * cos_step - s * sin_step;
            let next_s = s * cos_step + c * sin_step;
            c = next_c;
            s = next_s;
        }
        energy += (re * re + im * im) / norm_sq;
    }
    if energy.is_finite() {
        10.0 * energy.max(1.0e-16).log10()
    } else {
        -160.0
    }
}

pub(super) fn single_freq_power(sig: &[f64], freq_hz: f64, fs: f64) -> f64 {
    let n = sig
        .len()
        .min(scale_invariant_window_size(16_384, fs.round() as u32));
    if n == 0 || !fs.is_finite() || fs <= 0.0 {
        return 0.0;
    }
    let step = 2.0 * PI * freq_hz / fs;
    let (sin_step, cos_step) = step.sin_cos();
    let denom_w = (n.saturating_sub(1)).max(1) as f64;
    let mut c = 1.0_f64;
    let mut s = 0.0_f64;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for (i, &val) in sig.iter().take(n).enumerate() {
        let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom_w).cos());
        let wv = if val.is_finite() {
            val.clamp(-1.0e6, 1.0e6) * w
        } else {
            0.0
        };
        re += wv * c;
        im -= wv * s;
        let next_c = c * cos_step - s * sin_step;
        let next_s = s * cos_step + c * sin_step;
        c = next_c;
        s = next_s;
    }
    let norm_sq = ((n as f64) * 0.5).powi(2).max(1.0);
    let p = (re * re + im * im) / norm_sq;
    if p.is_finite() {
        p
    } else {
        0.0
    }
}

fn narrowband_power_db(sig: &[f64], center_hz: f64, half_bw_hz: f64, fs: f64) -> f64 {
    let mut max_p = 1.0e-16_f64;
    for frac in [-1.0_f64, -0.5, 0.0, 0.5, 1.0] {
        let f = (center_hz + frac * half_bw_hz).max(1.0);
        let p = single_freq_power(sig, f, fs);
        if p > max_p {
            max_p = p;
        }
    }
    10.0 * max_p.log10()
}

/// Gate 2: Compute maximum narrow prominence (`dB`) of `H_eff(f) = P_dB(v_mid) - P_dB(x_healed)`
/// above the transfer curve's 1-octave moving average across 1/6-octave bands in `300..6000 Hz`.
fn compute_transfer_prominence_db(x_healed: &[f64], v_mid: &[f64], fs: f64) -> f64 {
    const N_SUBBANDS: usize = 27;
    let mut base_db = [-160.0_f64; N_SUBBANDS];
    let mut vec_db = [-160.0_f64; N_SUBBANDS];
    let mut peak_base = -160.0_f64;
    let half_band = (1.0_f64 / 12.0).exp2();

    for j in 0..N_SUBBANDS {
        let fc = 300.0 * ((j as f64) / 6.0).exp2();
        if fc * half_band >= 0.46 * fs {
            break;
        }
        let b = band_energy(x_healed, fc / half_band, fc * half_band, fs);
        let v = band_energy(v_mid, fc / half_band, fc * half_band, fs);
        base_db[j] = b;
        vec_db[j] = v;
        if b > peak_base {
            peak_base = b;
        }
    }

    let active_floor = peak_base - 42.0;
    let mut active_idx = Vec::with_capacity(N_SUBBANDS);
    let mut h_eff = [0.0_f64; N_SUBBANDS];
    for j in 0..N_SUBBANDS {
        if base_db[j] > active_floor && base_db[j] > -130.0 {
            h_eff[j] = vec_db[j] - base_db[j];
            active_idx.push(j);
        }
    }
    if active_idx.len() < 2 {
        return 0.0;
    }

    let mut max_prom = 0.0_f64;
    for &j in &active_idx {
        let mut sum = 0.0_f64;
        let mut cnt = 0usize;
        for &k in &active_idx {
            if k.abs_diff(j) <= 3 {
                sum += h_eff[k];
                cnt += 1;
            }
        }
        if cnt > 0 {
            let trend = sum / (cnt as f64);
            let prom = (h_eff[j] - trend).max(0.0);
            if prom > max_prom {
                max_prom = prom;
            }
        }
    }
    max_prom
}

/// Gate 7: Estimate short-window fundamental pitch standard deviation (`cents`) across active
/// decay frames using two-subwindow heterodyne phase-slope estimation around `f0_hz`.
fn estimate_tail_pitch_std_cents(tail_sig: &[f64], f0_hz: f64, fs: f64) -> f64 {
    if !fs.is_finite() || fs <= 0.0 || !f0_hz.is_finite() || f0_hz <= 0.0 {
        return 0.0;
    }
    let safe_fs = fs.clamp(1.0, 384_000.0);
    let sub_w = ((0.036 * safe_fs).round() as usize).max(64);
    let delta_samps = ((0.016 * safe_fs).round() as usize).max(16);
    let frame_len = sub_w.saturating_add(delta_samps);
    let hop = ((0.040 * safe_fs).round() as usize).max(32);
    if tail_sig.len() < frame_len.saturating_add(hop) {
        return 0.0;
    }
    let dt = (delta_samps as f64) / safe_fs;
    let step = 2.0 * PI * f0_hz / safe_fs;
    let (sin_step, cos_step) = step.sin_cos();
    let denom_w = (sub_w.saturating_sub(1)).max(1) as f64;

    let mut cents_track = Vec::new();
    let mut start = 0usize;
    while start.saturating_add(frame_len) <= tail_sig.len() {
        let frame = &tail_sig[start..start + frame_len];
        if rms_db(frame) > -58.0 {
            let (re1, im1) = heterodyne_subwindow(&frame[..sub_w], sin_step, cos_step, denom_w);
            let (re2, im2) = heterodyne_subwindow(
                &frame[delta_samps..delta_samps + sub_w],
                sin_step,
                cos_step,
                denom_w,
            );
            let carrier_adv = 2.0 * PI * f0_hz * dt;
            let (sa, ca) = carrier_adv.sin_cos();
            let z1_rot_re = re1 * ca - im1 * sa;
            let z1_rot_im = im1 * ca + re1 * sa;
            let cross_re = re2 * z1_rot_re + im2 * z1_rot_im;
            let cross_im = im2 * z1_rot_re - re2 * z1_rot_im;
            let mag = (cross_re * cross_re + cross_im * cross_im).sqrt();
            if mag > 1.0e-14 {
                let dphi = cross_im.atan2(cross_re);
                let df = dphi / (2.0 * PI * dt);
                let f_hat = (f0_hz + df).max(20.0);
                let c = 1200.0 * (f_hat / f0_hz).log2();
                if c.is_finite() && c.abs() < 80.0 {
                    cents_track.push(c);
                }
            }
        }
        start += hop;
    }

    if cents_track.len() < 2 {
        return 0.0;
    }
    let mean_c = cents_track.iter().sum::<f64>() / (cents_track.len() as f64);
    let var_c = cents_track
        .iter()
        .map(|&c| (c - mean_c) * (c - mean_c))
        .sum::<f64>()
        / (cents_track.len() as f64);
    var_c.max(0.0).sqrt()
}

fn heterodyne_subwindow(slice: &[f64], sin_step: f64, cos_step: f64, denom_w: f64) -> (f64, f64) {
    let mut c = 1.0_f64;
    let mut s = 0.0_f64;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for (i, &val) in slice.iter().enumerate() {
        let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom_w).cos());
        let wv = if val.is_finite() { val * w } else { 0.0 };
        re += wv * c;
        im -= wv * s;
        let next_c = c * cos_step - s * sin_step;
        let next_s = s * cos_step + c * sin_step;
        c = next_c;
        s = next_s;
    }
    (re, im)
}

/// Gate 7: Maximum consecutive `250 ms` RMS change (`dB`) on soloed `v_mid` post-bloom decay.
fn max_solo_tail_window_step_db(v_mid_post_bloom: &[f64], fs: f64) -> f64 {
    if !fs.is_finite() || fs <= 0.0 {
        return 0.0;
    }
    let safe_fs = fs.clamp(1.0, 384_000.0);
    let win = ((0.250 * safe_fs).round() as usize).max(64);
    if v_mid_post_bloom.len() < win.saturating_mul(2) {
        return 0.0;
    }
    let mut levels = Vec::new();
    for chunk in v_mid_post_bloom.chunks_exact(win) {
        let db = rms_db(chunk);
        if db > -90.0 {
            levels.push(db);
        }
    }
    if levels.len() < 2 {
        return 0.0;
    }
    let mut max_step = f64::NEG_INFINITY;
    for i in 1..levels.len() {
        let step = levels[i] - levels[i - 1];
        if step > max_step {
            max_step = step;
        }
    }
    if max_step.is_finite() {
        max_step
    } else {
        0.0
    }
}

fn compute_correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let clamp_v = |v: f64| {
        if v.is_finite() {
            v.clamp(-1.0e6, 1.0e6)
        } else {
            0.0
        }
    };
    let mean_a = a[..n].iter().map(|&v| clamp_v(v)).sum::<f64>() / (n as f64);
    let mean_b = b[..n].iter().map(|&v| clamp_v(v)).sum::<f64>() / (n as f64);
    let mut num = 0.0;
    let mut den_a = 0.0;
    let mut den_b = 0.0;
    for i in 0..n {
        let da = clamp_v(a[i]) - mean_a;
        let db = clamp_v(b[i]) - mean_b;
        num += da * db;
        den_a += da * da;
        den_b += db * db;
    }
    let denom = (den_a * den_b).sqrt();
    if num.is_finite() && denom.is_finite() && denom > 1.0e-12 {
        (num / denom).clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn compute_max_second_difference(sig: &[f64]) -> f64 {
    let n = sig.len();
    if n < 3 {
        return 0.0;
    }
    let clamp_v = |v: f64| {
        if v.is_finite() {
            v.clamp(-1.0e6, 1.0e6)
        } else {
            0.0
        }
    };
    let mut max_d2 = 0.0_f64;
    for i in 2..n {
        let d2 = (clamp_v(sig[i]) - 2.0 * clamp_v(sig[i - 1]) + clamp_v(sig[i - 2])).abs();
        if d2.is_finite() && d2 > max_d2 {
            max_d2 = d2;
        }
    }
    max_d2
}

pub(super) fn rms_db(sig: &[f64]) -> f64 {
    let n = sig.len();
    if n == 0 {
        return -160.0;
    }
    let e = sig
        .iter()
        .map(|&x| {
            if x.is_finite() {
                let c = x.clamp(-1.0e6, 1.0e6);
                c * c
            } else {
                0.0
            }
        })
        .sum::<f64>()
        / (n as f64);
    if e.is_finite() {
        10.0 * e.max(1.0e-24).log10()
    } else {
        -160.0
    }
}

/// `KINGPIN-01`: Sample-rate-invariant power-of-two STFT window sizing (`[256, 32768]`).
pub fn scale_invariant_window_size(base_48k_win: usize, sample_rate: u32) -> usize {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let scaled = ((base_48k_win.max(64)) as f64) * (f64::from(safe_sr) / 48_000.0);
    let pow2 = scaled.max(256.0).log2().round() as u32;
    1_usize << pow2.clamp(8, 15)
}

/// `KINGPIN-03`: Verdict separating a musical stiff-string fundamental from stationary Faraday hum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LowFreqLineVerdict {
    MusicalStringFundamental,
    StationaryFaradayHum,
}

/// `KINGPIN-03`: Stiff-string dispersion + acoustic decay classifier.
pub fn classify_82hz_guitar_vs_faraday_hum(
    early_rms: f64,
    late_rms: f64,
    elapsed_sec: f64,
    measured_partial_4_hz: f64,
    measured_f0_hz: f64,
) -> LowFreqLineVerdict {
    if !early_rms.is_finite()
        || !late_rms.is_finite()
        || !elapsed_sec.is_finite()
        || !measured_partial_4_hz.is_finite()
        || !measured_f0_hz.is_finite()
        || early_rms <= 0.0
        || late_rms < 0.0
        || elapsed_sec <= 0.0
        || measured_partial_4_hz <= 0.0
        || measured_f0_hz <= 0.0
    {
        return LowFreqLineVerdict::StationaryFaradayHum;
    }
    let decay_rate_per_sec =
        (late_rms.max(1.0e-9) / early_rms.max(1.0e-9)).ln() / elapsed_sec.max(0.05);
    let ratio_4 = measured_partial_4_hz / measured_f0_hz.max(1.0);
    let estimated_b = ((ratio_4 / 4.0).powi(2) - 1.0) / 16.0;
    let physical_string_dispersion =
        estimated_b.is_finite() && (2.5e-5..=0.01).contains(&estimated_b);
    let acoustic_decay = decay_rate_per_sec.is_finite() && decay_rate_per_sec <= -0.12;
    if physical_string_dispersion || acoustic_decay {
        LowFreqLineVerdict::MusicalStringFundamental
    } else {
        LowFreqLineVerdict::StationaryFaradayHum
    }
}

/// `KINGPIN-03`: Direct PCM probe classifying `candidate_hz` as musical string vs stationary hum.
pub fn classify_low_freq_line_from_pcm(
    signal: &[f64],
    candidate_hz: f64,
    sample_rate: f64,
) -> LowFreqLineVerdict {
    if signal.len() < 1024
        || !candidate_hz.is_finite()
        || !sample_rate.is_finite()
        || candidate_hz < 25.0
        || sample_rate < 8_000.0
    {
        return LowFreqLineVerdict::StationaryFaradayHum;
    }
    let safe_fs = sample_rate.min(384_000.0);
    let peak = signal.iter().fold(
        0.0_f64,
        |m, &v| if v.is_finite() { m.max(v.abs()) } else { m },
    );
    if peak <= 0.0 {
        return LowFreqLineVerdict::StationaryFaradayHum;
    }
    let norm_scale = if peak > 1.0 { peak } else { 1.0 };
    let global_rms = (signal
        .iter()
        .map(|&v| {
            if v.is_finite() {
                let s = v / norm_scale;
                s * s
            } else {
                0.0
            }
        })
        .sum::<f64>()
        / (signal.len() as f64))
        .sqrt();
    let skip = ((0.045 * safe_fs).round() as usize).min(signal.len() / 6);
    let usable = signal.len().saturating_sub(skip);
    let third = (usable / 3).max(256).min(signal.len());
    let early_slice = &signal[skip..(skip + third).min(signal.len())];
    let late_slice = &signal[signal.len() - third..];
    let measure_amp = |seg: &[f64], freq: f64| -> f64 {
        let step = 2.0 * PI * freq / safe_fs;
        let (ss, cs) = step.sin_cos();
        let (mut c, mut s, mut re, mut im) = (1.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        let denom = seg.len().saturating_sub(1).max(1) as f64;
        for (i, &val) in seg.iter().enumerate() {
            let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom).cos());
            let x = if val.is_finite() {
                (val / norm_scale) * w
            } else {
                0.0
            };
            re += x * c;
            im -= x * s;
            let nc = c * cs - s * ss;
            let ns = s * cs + c * ss;
            c = nc;
            s = ns;
        }
        4.0 * re.hypot(im) / (seg.len().max(1) as f64)
    };

    let early_amp = measure_amp(early_slice, candidate_hz);
    if global_rms > 1.0e-7 / norm_scale && early_amp < 0.04 * global_rms {
        return LowFreqLineVerdict::StationaryFaradayHum;
    }
    let late_amp = measure_amp(late_slice, candidate_hz);
    let elapsed_sec = ((signal.len().saturating_sub(skip + third)) as f64) / safe_fs;

    let mut best_f4 = 4.0 * candidate_hz;
    let mut best_a4 = 0.0_f64;
    if 4.35 * candidate_hz < 0.46 * safe_fs {
        for step_idx in 0..=24 {
            let f_try = 4.0 * candidate_hz * (1.0 + 0.0002 * (step_idx as f64));
            let a_try = measure_amp(early_slice, f_try);
            if a_try > best_a4 {
                best_a4 = a_try;
                best_f4 = f_try;
            }
        }
    }
    let flank_valley = if 4.35 * candidate_hz < 0.46 * safe_fs {
        0.5 * (measure_amp(early_slice, 3.65 * candidate_hz)
            + measure_amp(early_slice, 4.35 * candidate_hz))
    } else {
        0.0
    };
    let effective_f4 =
        if best_a4 > 0.015 * early_amp.max(1.0e-9 / norm_scale) && best_a4 > 3.5 * flank_valley {
            best_f4
        } else {
            4.0 * candidate_hz
        };
    classify_82hz_guitar_vs_faraday_hum(
        early_amp,
        late_amp,
        elapsed_sec,
        effective_f4,
        candidate_hz,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_rebodied_pipeline_passes_all_seven_real_gates_and_catches_negative_controls() {
        let fs = 44_100.0;
        let f0 = 110.0;
        let mut raw = synthesize_physical_test_note(fs, f0, 1.5);
        for (i, v) in raw.iter_mut().enumerate() {
            let t = (i as f64) / fs;
            *v += 0.0015 * (2.0 * PI * 60.0 * t).sin();
        }

        let mut cleaner = BaseCleanHealMask::from_auto_grid(&raw, f0, fs);
        assert_eq!(cleaner.detected_grid_hz, 60.0);
        let cleaned = cleaner.process_clean(&raw);

        let vec_layer = VectorSonorityLayer::new(fs);
        let v_mid = vec_layer.process_v_mid(&cleaned);
        let mut stereo_air = KendallGerzonEarlyAir::new(fs, 0.40);
        let v_side = stereo_air.process_side_coupled(&cleaned, &v_mid);
        let body_end = cleaned.len() / 2;
        let (xh_m, vm_m, left, right, _scale) = stereo_air
            .encode_stereo_loudness_matched(&raw, &cleaned, &v_mid, &v_side, 0.38, body_end);

        let rep = audit_seven_gates(&raw, &xh_m, &left, &right, &vm_m, f0, fs);
        assert!(rep.gate1_tin_can_pass, "g1={}", rep.gate1_margin_db);
        assert!(
            rep.gate2_smooth_shelf_pass,
            "g2={}",
            rep.gate2_max_prominence_db
        );
        assert!(
            rep.gate3_mono_compatibility_pass,
            "g3 err={} corr={}",
            rep.gate3_max_downmix_error, rep.gate3_correlation
        );
        assert!(
            rep.gate4_click_continuity_pass,
            "g4 d2={} tail={}",
            rep.gate4_max_second_diff, rep.gate4_final_tail_rms_dbfs
        );
        assert!(
            rep.gate5_loudness_match_pass,
            "g5={}",
            rep.gate5_body_delta_db
        );
        assert!(rep.gate6_mains_hum_pass, "g6={}", rep.gate6_max_hum_dbfs);
        assert!(
            rep.gate7_anti_sine_stream_fusion_pass,
            "g7 ov={} cents={}",
            rep.gate7_overtone_ratio_db, rep.gate7_pitch_relaxation_cents
        );
        assert!(rep.all_gates_passed);

        let mut bad_sine = vec![0.0; raw.len()];
        for (i, slot) in bad_sine.iter_mut().enumerate() {
            let t = (i as f64) / fs;
            *slot = 0.25 * (2.0 * PI * f0 * t).sin() + 0.01 * (2.0 * PI * 60.0 * t).sin();
        }
        let bad_rep = audit_seven_gates(&raw, &bad_sine, &bad_sine, &bad_sine, &bad_sine, f0, fs);
        assert!(!bad_rep.gate4_click_continuity_pass);
        assert!(!bad_rep.gate6_mains_hum_pass);
        assert!(!bad_rep.gate7_anti_sine_stream_fusion_pass);
        assert!(!bad_rep.all_gates_passed);
    }

    #[test]
    fn organic_tail_extrapolator_restores_chopped_note_below_minus_79_dbfs() {
        let fs = 44_100.0;
        let f0 = 110.0;
        let mut note = synthesize_physical_test_note(fs, f0, 1.4);
        let chop_at = (0.70 * fs) as usize;
        for slot in note.iter_mut().skip(chop_at) {
            *slot = 0.0;
        }
        let extrap = OrganicTailExtrapolator::new(f0, fs);
        assert!(extrap.detect_gate_chop(&note).is_some());
        let healed = extrap.heal_truncated_note(&note);
        let mid_tail_rms = rms_db(&healed[chop_at..chop_at + 4096]);
        let end_tail_rms = rms_db(&healed[healed.len() - 1600..]);
        assert!(
            mid_tail_rms > -48.0,
            "extrapolated tail must sustain smoothly"
        );
        assert!(end_tail_rms <= -79.0, "end_tail_rms={end_tail_rms}");
    }

    #[test]
    fn synthesize_physical_test_note_bounds_non_finite_and_huge_duration() {
        let nan_note = synthesize_physical_test_note(44_100.0, 110.0, f64::NAN);
        assert_eq!(nan_note.len(), 22_050);
        assert!(nan_note.iter().all(|v| v.is_finite()));

        let inf_note = synthesize_physical_test_note(44_100.0, 110.0, f64::INFINITY);
        assert_eq!(inf_note.len(), 22_050);
        assert!(inf_note.iter().all(|v| v.is_finite()));

        let huge_note = synthesize_physical_test_note(8_000.0, 110.0, 1.0e9);
        assert_eq!(huge_note.len(), 8_000 * 60);
    }

    #[test]
    fn kingpin_01_and_03_preserve_82hz_guitar_e2_and_scale_window_invariantly() {
        assert_eq!(scale_invariant_window_size(2048, 48_000), 2048);
        assert_eq!(scale_invariant_window_size(2048, 96_000), 4096);
        let fs = 48_000.0;
        let e2_note = synthesize_physical_test_note(fs, 82.406_9, 1.2);
        assert_eq!(
            classify_low_freq_line_from_pcm(&e2_note, 82.406_9, fs),
            LowFreqLineVerdict::MusicalStringFundamental
        );
        let mut cleaner = BaseCleanHealMask::from_auto_grid(&e2_note, 82.406_9, fs);
        let cleaned = cleaner.process_clean(&e2_note);
        let e_before = band_energy(&e2_note, 75.0, 90.0, fs);
        let e_after = band_energy(&cleaned, 75.0, 90.0, fs);
        assert!((e_after - e_before).abs() < 1.5);

        assert_eq!(band_energy(&[0.5; 512], f64::NAN, 600.0, 48_000.0), -160.0);
        let scaled_e2: Vec<f64> = e2_note.iter().map(|&v| v * 1.0e200).collect();
        assert_eq!(
            classify_low_freq_line_from_pcm(&scaled_e2, 82.406_9, fs),
            LowFreqLineVerdict::MusicalStringFundamental
        );
        let v_ext = VectorSonorityLayer::new(48_000.0)
            .with_bark_corridor(&[f64::NAN; N_BARK])
            .process_v_mid(&[1.0e308, -1.0e308, 0.0, 0.0]);
        assert!(v_ext
            .iter()
            .all(|v| v.is_finite() && (*v == 0.0 || v.abs() >= 1.0e-15)));
        let mut nf = NotchFilter::new(60.0, 35.0, 48_000.0);
        let _ = nf.step(1.0e-12);
        for _ in 0..4096 {
            let y = nf.step(0.0);
            assert!(y.is_finite() && (y == 0.0 || y.abs() >= 1.0e-15));
        }
    }
}
