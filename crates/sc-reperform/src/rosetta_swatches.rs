// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Offline `1.38-MB` Rosetta Master Swatch Bank (`RSB1`), 68-Byte Pitch-Invariant
//! `SonicSignatureV1`, Over-Edit Guardrail (`OverEditVerdict`), and 3-Tier DRM-Free Export
//! (`Laws 39, 41 & 42`).

use std::cmp::Ordering;
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};
use std::fs;
use std::path::Path;

pub const VCS1_SWATCH_MAGIC: [u8; 4] = *b"VCS1";
pub const RSB1_BANK_MAGIC: [u8; 4] = *b"RSB1";
pub const SWATCH_WIN_LEN: usize = 2048;
pub const SWATCH_HOP_LEN: usize = 1024;
pub const WORKBENCH_WIN_LEN: usize = 1024;
pub const WORKBENCH_HOP_LEN: usize = 256;

pub const BARK_10_EDGES_HZ: [f64; 11] = [
    45.0, 180.0, 380.0, 680.0, 1080.0, 1550.0, 2250.0, 3400.0, 5500.0, 9500.0, 18500.0,
];

pub fn fft_radix2(buf: &mut [(f64, f64)], inverse: bool) {
    let n = buf.len();
    if n <= 1 || !n.is_power_of_two() {
        return;
    }
    let mut j = 0_usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            buf.swap(i, j);
        }
    }
    let sign = if inverse { 1.0_f64 } else { -1.0_f64 };
    let mut len = 2_usize;
    while len <= n {
        let half = len / 2;
        let ang = sign * TAU / (len as f64);
        let (w_im, w_re) = ang.sin_cos();
        let mut start = 0_usize;
        while start < n {
            let (mut cur_re, mut cur_im) = (1.0_f64, 0.0_f64);
            for k in 0..half {
                let u = buf[start + k];
                let v = buf[start + k + half];
                let t_re = v.0 * cur_re - v.1 * cur_im;
                let t_im = v.0 * cur_im + v.1 * cur_re;
                buf[start + k] = (u.0 + t_re, u.1 + t_im);
                buf[start + k + half] = (u.0 - t_re, u.1 - t_im);
                let nxt_re = cur_re * w_re - cur_im * w_im;
                let nxt_im = cur_re * w_im + cur_im * w_re;
                cur_re = nxt_re;
                cur_im = nxt_im;
            }
            start += len;
        }
        len <<= 1;
    }
    if inverse {
        let inv_n = 1.0 / (n as f64);
        for slot in buf.iter_mut() {
            slot.0 *= inv_n;
            slot.1 *= inv_n;
        }
    }
}

pub fn rfft_n(real_in: &[f64], win_len: usize) -> Vec<(f64, f64)> {
    if win_len == 0 {
        return Vec::new();
    }
    if !win_len.is_power_of_two() {
        return vec![(0.0_f64, 0.0_f64); win_len / 2 + 1];
    }
    let mut c = vec![(0.0_f64, 0.0_f64); win_len];
    for (i, &x) in real_in.iter().take(win_len).enumerate() {
        c[i].0 = if x.is_finite() { x } else { 0.0 };
    }
    fft_radix2(&mut c, false);
    c.truncate(win_len / 2 + 1);
    c
}

pub fn irfft_n(half_spec: &[(f64, f64)], win_len: usize) -> Vec<f64> {
    if win_len < 2 || !win_len.is_power_of_two() || half_spec.len() < win_len / 2 + 1 {
        return vec![0.0; win_len];
    }
    let mut c = vec![(0.0_f64, 0.0_f64); win_len];
    let dc = if half_spec[0].0.is_finite() {
        half_spec[0].0
    } else {
        0.0
    };
    let nyq = if half_spec[win_len / 2].0.is_finite() {
        half_spec[win_len / 2].0
    } else {
        0.0
    };
    c[0] = (dc, 0.0);
    c[win_len / 2] = (nyq, 0.0);
    for k in 1..(win_len / 2) {
        let re = if half_spec[k].0.is_finite() {
            half_spec[k].0
        } else {
            0.0
        };
        let im = if half_spec[k].1.is_finite() {
            half_spec[k].1
        } else {
            0.0
        };
        c[k] = (re, im);
        c[win_len - k] = (re, -im);
    }
    fft_radix2(&mut c, true);
    c.into_iter().map(|z| z.0).collect()
}

pub fn sine_cola_window(win_len: usize) -> Vec<f64> {
    if win_len == 0 {
        return Vec::new();
    }
    (0..win_len)
        .map(|n| (PI * ((n as f64) + 0.5) / (win_len as f64)).sin())
        .collect()
}

pub fn next_gaussian_pair(state: &mut u64) -> (f64, f64) {
    let mut next_u01 = || -> f64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (((z >> 11) as f64) + 0.5) / ((1_u64 << 53) as f64)
    };
    let u1 = next_u01().clamp(1.0e-12, 1.0 - 1.0e-12);
    let u2 = next_u01();
    let rad = (-2.0 * u1.ln()).sqrt();
    let (sn, cs) = (TAU * u2).sin_cos();
    (rad * cs, rad * sn)
}

pub fn pearson_correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let ma = a[..n].iter().sum::<f64>() / (n as f64);
    let mb = b[..n].iter().sum::<f64>() / (n as f64);
    let (mut num, mut da, mut db) = (0.0_f64, 0.0_f64, 0.0_f64);
    for i in 0..n {
        let xa = a[i] - ma;
        let xb = b[i] - mb;
        num += xa * xb;
        da += xa * xa;
        db += xb * xb;
    }
    let corr = num / (da * db).sqrt().max(1.0e-15);
    if corr.is_finite() {
        corr.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuantizedGaborRidge {
    Primary5 {
        center_bin: u16,
        gain_q16: u16,
        coeffs_i16: [(i16, i16); 5],
    },
    Secondary3 {
        center_bin: u16,
        gain_u8: u8,
        coeffs_i8: [(i8, i8); 3],
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseLockedTransientPacket {
    pub gain_q16: u16,
    pub bins: Vec<(u16, i8, i8)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GaborFramePacket {
    pub is_pinned_transient: bool,
    pub ridges: Vec<QuantizedGaborRidge>,
    pub transient_wavelet: Option<PhaseLockedTransientPacket>,
    pub bark_air_u8: [u8; 10],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vcs1VectorClip {
    pub sample_rate: u32,
    pub win_len: u16,
    pub hop_len: u16,
    pub min_air_bark_idx: u8,
    pub total_frames: u32,
    pub mean_f0_hz: f32,
    pub deterministic_seed: u64,
    pub frames: Vec<Option<GaborFramePacket>>,
}

pub fn gain_to_q16(loc_max: f64, win_len: usize) -> u16 {
    let db = 20.0 * (loc_max.max(0.0) / ((win_len.max(1) as f64) * 0.5) + 1.0e-12).log10();
    (((db + 110.0) * (65535.0 / 120.0))
        .round()
        .clamp(0.0, 65535.0)) as u16
}

pub fn q16_to_gain(q: u16, win_len: usize) -> f64 {
    let db = (f64::from(q) * (120.0 / 65535.0)) - 110.0;
    ((win_len as f64) * 0.5) * 10.0_f64.powf(db / 20.0)
}

pub fn gain_to_u8(val: f64, win_len: usize) -> u8 {
    if !val.is_finite() || val <= 1.0e-9 {
        return 0;
    }
    let db = 20.0 * (val / ((win_len.max(1) as f64) * 0.5)).log10();
    (((db + 125.0) * (255.0 / 95.0)).round().clamp(1.0, 255.0)) as u8
}

pub fn u8_to_gain(q: u8, win_len: usize) -> f64 {
    if q == 0 {
        return 0.0;
    }
    let db = (f64::from(q) * (95.0 / 255.0)) - 125.0;
    ((win_len as f64) * 0.5) * 10.0_f64.powf(db / 20.0)
}

pub fn unpack_frame_packet(
    pkt: &GaborFramePacket,
    win_len: usize,
    spec: &mut [(f64, f64)],
    used: &mut [bool],
) {
    let num_bins = win_len / 2 + 1;
    if spec.len() < num_bins || used.len() < num_bins {
        return;
    }
    used[0] = true;
    used[num_bins - 1] = true;
    for r in &pkt.ridges {
        match r {
            QuantizedGaborRidge::Primary5 {
                center_bin,
                gain_q16,
                coeffs_i16,
            } => {
                let scale = q16_to_gain(*gain_q16, win_len);
                let c = *center_bin as isize;
                for (off_i, &(qr, qi)) in coeffs_i16.iter().enumerate() {
                    let nb = c + (off_i as isize) - 2;
                    if nb >= 1
                        && (nb as usize) < num_bins - 1
                        && !used[nb as usize]
                        && (qr != 0 || qi != 0)
                    {
                        used[nb as usize] = true;
                        spec[nb as usize] = (
                            (f64::from(qr) / 32767.0) * scale,
                            (f64::from(qi) / 32767.0) * scale,
                        );
                    }
                }
            }
            QuantizedGaborRidge::Secondary3 {
                center_bin,
                gain_u8,
                coeffs_i8,
            } => {
                let scale = u8_to_gain(*gain_u8, win_len);
                let c = *center_bin as isize;
                for (off_i, &(qr, qi)) in coeffs_i8.iter().enumerate() {
                    let nb = c + (off_i as isize) - 1;
                    if nb >= 1
                        && (nb as usize) < num_bins - 1
                        && !used[nb as usize]
                        && (qr != 0 || qi != 0)
                    {
                        used[nb as usize] = true;
                        spec[nb as usize] = (
                            (f64::from(qr) / 127.0) * scale,
                            (f64::from(qi) / 127.0) * scale,
                        );
                    }
                }
            }
        }
    }
    if let Some(tw) = &pkt.transient_wavelet {
        let scale = q16_to_gain(tw.gain_q16, win_len);
        for &(b_u16, qr, qi) in &tw.bins {
            let b = b_u16 as usize;
            if b >= 1 && b < num_bins - 1 && !used[b] && (qr != 0 || qi != 0) {
                used[b] = true;
                spec[b] = (
                    (f64::from(qr) / 127.0) * scale,
                    (f64::from(qi) / 127.0) * scale,
                );
            }
        }
    }
}

pub fn pack_swatch_spectrum_to_ridges(
    spec: &[(f64, f64)],
    is_transient: bool,
    sustain_ridges: usize,
) -> Vec<QuantizedGaborRidge> {
    let num_bins = SWATCH_WIN_LEN / 2 + 1;
    if spec.len() < num_bins {
        return Vec::new();
    }
    let mut mag = vec![0.0_f64; num_bins];
    let mut pkm = 0.0_f64;
    for b in 1..(num_bins - 1) {
        let m = (spec[b].0 * spec[b].0 + spec[b].1 * spec[b].1).sqrt();
        mag[b] = m;
        if m > pkm {
            pkm = m;
        }
    }
    if pkm < 1.0e-5 * ((SWATCH_WIN_LEN as f64) * 0.5) {
        return Vec::new();
    }
    let mut work = mag.clone();
    let fl = pkm * 10.0_f64.powf(-75.0 / 20.0);
    let mut ridges = Vec::new();
    let cap = if is_transient && sustain_ridges >= 12 {
        (sustain_ridges * 2).min(62)
    } else {
        sustain_ridges.min(62)
    };
    let primary_limit = if is_transient { 10 } else { 5 };

    for rk in 0..cap {
        let mut best_b = 1_usize;
        let mut best_v = 0.0_f64;
        for (b, &v) in work.iter().enumerate().take(num_bins - 1).skip(1) {
            if v > best_v {
                best_v = v;
                best_b = b;
            }
        }
        if best_v < fl {
            break;
        }
        if rk < primary_limit {
            let lo = best_b.saturating_sub(2).max(1);
            let hi = (best_b + 2).min(num_bins - 2);
            let loc_max = mag[lo..=hi].iter().copied().fold(1.0e-12_f64, f64::max);
            let mut coeffs_i16 = [(0_i16, 0_i16); 5];
            for (off_i, coeff_slot) in coeffs_i16.iter_mut().enumerate() {
                let nb = (best_b as isize) + (off_i as isize) - 2;
                if nb >= 1 && (nb as usize) < num_bins - 1 && work[nb as usize] > 0.0 {
                    let z = spec[nb as usize];
                    *coeff_slot = (
                        ((z.0 / loc_max) * 32767.0).round().clamp(-32767.0, 32767.0) as i16,
                        ((z.1 / loc_max) * 32767.0).round().clamp(-32767.0, 32767.0) as i16,
                    );
                    work[nb as usize] = 0.0;
                }
            }
            ridges.push(QuantizedGaborRidge::Primary5 {
                center_bin: best_b as u16,
                gain_q16: gain_to_q16(loc_max, SWATCH_WIN_LEN),
                coeffs_i16,
            });
        } else {
            let lo = best_b.saturating_sub(1).max(1);
            let hi = (best_b + 1).min(num_bins - 2);
            let loc_max = mag[lo..=hi].iter().copied().fold(1.0e-12_f64, f64::max);
            let mut coeffs_i8 = [(0_i8, 0_i8); 3];
            for (off_i, coeff_slot) in coeffs_i8.iter_mut().enumerate() {
                let nb = (best_b as isize) + (off_i as isize) - 1;
                if nb >= 1 && (nb as usize) < num_bins - 1 && work[nb as usize] > 0.0 {
                    let z = spec[nb as usize];
                    *coeff_slot = (
                        ((z.0 / loc_max) * 127.0).round().clamp(-127.0, 127.0) as i8,
                        ((z.1 / loc_max) * 127.0).round().clamp(-127.0, 127.0) as i8,
                    );
                    work[nb as usize] = 0.0;
                }
            }
            ridges.push(QuantizedGaborRidge::Secondary3 {
                center_bin: best_b as u16,
                gain_u8: gain_to_u8(loc_max, SWATCH_WIN_LEN),
                coeffs_i8,
            });
        }
        work[best_b] = 0.0;
    }
    ridges
}

pub fn blind_discover_f0_hz(sig: &[f64], sr: u32) -> f64 {
    let fs = f64::from(sr.max(8_000));
    let win = 4096.min(sig.len());
    if win < 256 {
        return 220.0;
    }
    let skip = if sig.len() > win + 2048 { 1536 } else { 0 };
    let mut best_off = skip;
    let mut best_e = -1.0_f64;
    let mut off = skip;
    while off + win <= sig.len() {
        let e: f64 = sig[off..off + win]
            .iter()
            .map(|&x| if x.is_finite() { x * x } else { 0.0 })
            .sum();
        if e.is_finite() && e > best_e {
            best_e = e;
            best_off = off;
        }
        off += 512;
    }
    let clean_slice: Vec<f64> = sig[best_off..best_off + win]
        .iter()
        .map(|&x| if x.is_finite() { x } else { 0.0 })
        .collect();
    let slice = clean_slice.as_slice();

    let mut low_band_e = 0.0_f64;
    let mut total_spec_e = 0.0_f64;
    if slice.len() >= SWATCH_WIN_LEN {
        let w = sine_cola_window(SWATCH_WIN_LEN);
        let windowed: Vec<f64> = slice[..SWATCH_WIN_LEN]
            .iter()
            .zip(w.iter())
            .map(|(&x, &wi)| x * wi)
            .collect();
        let sp = rfft_n(&windowed, SWATCH_WIN_LEN);
        for (b, &(re, im)) in sp.iter().enumerate().take(SWATCH_WIN_LEN / 2).skip(2) {
            let pwr = re * re + im * im;
            let fb = (b as f64) * fs / (SWATCH_WIN_LEN as f64);
            total_spec_e += pwr;
            if fb <= 650.0 {
                low_band_e += pwr;
            }
        }
    }
    let max_f0_hz = if total_spec_e > 0.0 && (low_band_e / total_spec_e) > 0.18 {
        700.0
    } else {
        2600.0
    };

    let max_lag_cap = win.saturating_sub(2).max(1);
    let min_lag =
        ((fs / max_f0_hz).floor().max(8.0) as usize).min(max_lag_cap.saturating_sub(1).max(1));
    let max_lag = ((fs / 55.0).ceil() as usize)
        .clamp(min_lag.saturating_add(1), max_lag_cap)
        .min(win - 1);
    let mut best_lag = min_lag;
    let mut max_corr = -1.0_f64;
    let mut corrs = vec![0.0_f64; max_lag + 1];
    for lag in min_lag..=max_lag {
        let (mut num, mut e0, mut e1) = (0.0_f64, 0.0_f64, 0.0_f64);
        for i in 0..(win - lag) {
            num += slice[i] * slice[i + lag];
            e0 += slice[i] * slice[i];
            e1 += slice[i + lag] * slice[i + lag];
        }
        let c = num / (e0 * e1).sqrt().max(1.0e-15);
        corrs[lag] = c;
        if c > max_corr {
            max_corr = c;
            best_lag = lag;
        }
    }
    let thresh = 0.88 * max_corr;
    for lag in (min_lag + 1)..max_lag {
        if corrs[lag] >= thresh && corrs[lag] >= corrs[lag - 1] && corrs[lag] >= corrs[lag + 1] {
            best_lag = lag;
            break;
        }
    }
    let coarse = fs / (best_lag.max(1) as f64);
    let (mut fine_f0, mut fine_sc) = (coarse, -1.0_f64);
    for c in -60..=60_i32 {
        let cf = coarse * 2.0_f64.powf((c as f64 * 0.5) / 1200.0);
        let (mut re, mut im) = (0.0_f64, 0.0_f64);
        for (i, &x) in slice.iter().enumerate() {
            let w = 0.5 * (1.0 - (TAU * (i as f64) / (win as f64)).cos());
            let (sn, cs) = (TAU * cf * (i as f64) / fs).sin_cos();
            re += x * w * cs;
            im += x * w * sn;
        }
        let sc = re * re + im * im;
        if sc > fine_sc {
            fine_sc = sc;
            fine_f0 = cf;
        }
    }
    fine_f0.clamp(27.5, 4200.0)
}

pub fn estimate_pre_onset_bark_floor(pre_silence: &[f64], sr: u32) -> [f64; 10] {
    if pre_silence.len() < SWATCH_WIN_LEN {
        return [0.0; 10];
    }
    let fs = f64::from(sr.max(8_000));
    let num_bins = SWATCH_WIN_LEN / 2 + 1;
    let w = sine_cola_window(SWATCH_WIN_LEN);
    let mut acc_bark = [0.0_f64; 10];
    let mut frames_cnt = 0_usize;
    let mut off = 0_usize;
    let mut win_buf = vec![0.0_f64; SWATCH_WIN_LEN];
    while off + SWATCH_WIN_LEN <= pre_silence.len() {
        for i in 0..SWATCH_WIN_LEN {
            win_buf[i] = pre_silence[off + i] * w[i];
        }
        let spec = rfft_n(&win_buf, SWATCH_WIN_LEN);
        for bi in 0..10 {
            let (f_lo, f_hi) = (BARK_10_EDGES_HZ[bi], BARK_10_EDGES_HZ[bi + 1]);
            let (mut e_sum, mut cnt) = (0.0_f64, 0_usize);
            for (b, &(sr_v, si_v)) in spec.iter().enumerate().take(num_bins - 1).skip(1) {
                let fb = (b as f64) * fs / (SWATCH_WIN_LEN as f64);
                if fb >= f_lo && fb < f_hi {
                    e_sum += sr_v * sr_v + si_v * si_v;
                    cnt += 1;
                }
            }
            if cnt > 0 {
                acc_bark[bi] += (e_sum / (cnt as f64)).sqrt();
            }
        }
        frames_cnt += 1;
        off += SWATCH_HOP_LEN;
    }
    if frames_cnt > 0 {
        for slot in &mut acc_bark {
            *slot /= frames_cnt as f64;
        }
    }
    acc_bark
}

pub fn encode_vcs1_with_optional_room_floor(
    mono: &[f64],
    sr: u32,
    sustain_ridges: usize,
    room_bark_floor: Option<&[f64; 10]>,
    deterministic_seed: u64,
) -> Vcs1VectorClip {
    let safe_sr = sr.max(8_000);
    let fs = f64::from(safe_sr);
    let num_bins = SWATCH_WIN_LEN / 2 + 1;
    let mean_f0_hz = blind_discover_f0_hz(mono, safe_sr) as f32;
    let w = sine_cola_window(SWATCH_WIN_LEN);
    let pad = SWATCH_WIN_LEN;
    let mut xp = vec![0.0_f64; mono.len() + 2 * pad];
    for (dst, &src) in xp[pad..pad + mono.len()].iter_mut().zip(mono.iter()) {
        *dst = if src.is_finite() { src } else { 0.0 };
    }
    let nf = (xp.len() - SWATCH_WIN_LEN) / SWATCH_HOP_LEN + 1;

    let mut frame_ridges: Vec<Option<(bool, Vec<QuantizedGaborRidge>)>> = Vec::with_capacity(nf);
    let mut frame_used: Vec<Vec<bool>> = Vec::with_capacity(nf);
    let mut y_ridges = vec![0.0_f64; xp.len()];
    let mut win_buf = vec![0.0_f64; SWATCH_WIN_LEN];
    let mut prev_energy = 0.0_f64;

    for fi in 0..nf {
        let s = fi * SWATCH_HOP_LEN;
        let mut frame_e = 0.0_f64;
        for i in 0..SWATCH_WIN_LEN {
            let v = xp[s + i] * w[i];
            win_buf[i] = v;
            frame_e += v * v;
        }
        let is_transient = frame_e > 1.80 * prev_energy && frame_e > 1.0e-5;
        prev_energy = 0.55 * prev_energy + 0.45 * frame_e;

        let spec = rfft_n(&win_buf, SWATCH_WIN_LEN);
        let ridges = pack_swatch_spectrum_to_ridges(&spec, is_transient, sustain_ridges);
        if ridges.is_empty() {
            frame_ridges.push(None);
            frame_used.push(Vec::new());
            continue;
        }

        let temp_pkt = GaborFramePacket {
            is_pinned_transient: is_transient,
            ridges: ridges.clone(),
            transient_wavelet: None,
            bark_air_u8: [0; 10],
        };
        let mut q_spec = vec![(0.0_f64, 0.0_f64); num_bins];
        let mut used = vec![false; num_bins];
        unpack_frame_packet(&temp_pkt, SWATCH_WIN_LEN, &mut q_spec, &mut used);
        let rec_time = irfft_n(&q_spec, SWATCH_WIN_LEN);
        for i in 0..SWATCH_WIN_LEN {
            y_ridges[s + i] += rec_time[i] * w[i];
        }
        frame_ridges.push(Some((is_transient, ridges)));
        frame_used.push(used);
    }

    let mut res_time = vec![0.0_f64; xp.len()];
    for i in 0..xp.len() {
        res_time[i] = xp[i] - y_ridges[i];
    }

    let mut raw_bark = vec![[0.0_f64; 10]; nf];
    for fi in 0..nf {
        if frame_ridges[fi].is_none() {
            continue;
        }
        let s = fi * SWATCH_HOP_LEN;
        for i in 0..SWATCH_WIN_LEN {
            win_buf[i] = res_time[s + i] * w[i];
        }
        let rspec = rfft_n(&win_buf, SWATCH_WIN_LEN);
        let used = &frame_used[fi];
        for bi in 0..10_usize {
            let (f_lo, f_hi) = (BARK_10_EDGES_HZ[bi], BARK_10_EDGES_HZ[bi + 1]);
            let (mut acc, mut cnt) = (0.0_f64, 0_usize);
            for b in 1..(num_bins - 1) {
                let fb = (b as f64) * fs / (SWATCH_WIN_LEN as f64);
                if !used[b] && fb >= f_lo && fb < f_hi {
                    acc += rspec[b].0 * rspec[b].0 + rspec[b].1 * rspec[b].1;
                    cnt += 1;
                }
            }
            if cnt > 0 {
                let mut rms_val = (acc / (cnt as f64)).sqrt();
                if let Some(fl_arr) = room_bark_floor {
                    let fl_r = fl_arr[bi];
                    rms_val = (rms_val * rms_val - 0.92 * fl_r * fl_r).max(0.0).sqrt();
                }
                raw_bark[fi][bi] = rms_val;
            }
        }
    }

    let mut sm_bark = raw_bark.clone();
    for fi in 1..nf.saturating_sub(1) {
        for bi in 0..10 {
            sm_bark[fi][bi] =
                0.25 * raw_bark[fi - 1][bi] + 0.50 * raw_bark[fi][bi] + 0.25 * raw_bark[fi + 1][bi];
        }
    }

    let mut frames = Vec::with_capacity(nf);
    for fi in 0..nf {
        match &frame_ridges[fi] {
            None => frames.push(None),
            Some((is_tr, rlist)) => {
                let mut bark_air_u8 = [0_u8; 10];
                for bi in 0..10 {
                    bark_air_u8[bi] = gain_to_u8(sm_bark[fi][bi], SWATCH_WIN_LEN);
                }
                frames.push(Some(GaborFramePacket {
                    is_pinned_transient: *is_tr,
                    ridges: rlist.clone(),
                    transient_wavelet: None,
                    bark_air_u8,
                }));
            }
        }
    }

    Vcs1VectorClip {
        sample_rate: safe_sr,
        win_len: SWATCH_WIN_LEN as u16,
        hop_len: SWATCH_HOP_LEN as u16,
        min_air_bark_idx: 0,
        total_frames: mono.len() as u32,
        mean_f0_hz,
        deterministic_seed,
        frames,
    }
}
pub const RMS1_CARD_MAGIC: [u8; 4] = *b"RMS1";

impl Vcs1VectorClip {
    pub fn to_vcs1_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&VCS1_SWATCH_MAGIC);
        if self.win_len == (SWATCH_WIN_LEN as u16)
            && self.hop_len == (SWATCH_HOP_LEN as u16)
            && self.min_air_bark_idx == 0
        {
            out.push(5_u8);
            out.extend_from_slice(&self.sample_rate.to_le_bytes());
            out.extend_from_slice(&self.total_frames.to_le_bytes());
            out.extend_from_slice(&self.mean_f0_hz.to_le_bytes());
            out.extend_from_slice(&self.deterministic_seed.to_le_bytes());
            out.extend_from_slice(&(self.frames.len().min(u16::MAX as usize) as u16).to_le_bytes());
        } else {
            out.push(6_u8);
            out.extend_from_slice(&self.sample_rate.to_le_bytes());
            out.extend_from_slice(&self.win_len.to_le_bytes());
            out.extend_from_slice(&self.hop_len.to_le_bytes());
            out.push(self.min_air_bark_idx);
            out.extend_from_slice(&self.total_frames.to_le_bytes());
            out.extend_from_slice(&self.mean_f0_hz.to_le_bytes());
            out.extend_from_slice(&self.deterministic_seed.to_le_bytes());
            out.extend_from_slice(&(self.frames.len() as u32).to_le_bytes());
        }
        for opt in &self.frames {
            match opt {
                None => out.push(0_u8),
                Some(pkt) => {
                    let count = pkt.ridges.len().min(62);
                    let hdr = (1_u8 + (count as u8))
                        | if pkt.is_pinned_transient { 0x80 } else { 0 }
                        | if pkt.transient_wavelet.is_some() {
                            0x40
                        } else {
                            0
                        };
                    out.push(hdr);
                    out.extend_from_slice(&pkt.bark_air_u8);
                    for r in pkt.ridges.iter().take(count) {
                        match r {
                            QuantizedGaborRidge::Primary5 {
                                center_bin,
                                gain_q16,
                                coeffs_i16,
                            } => {
                                out.extend_from_slice(&(center_bin | 0x8000).to_le_bytes());
                                out.extend_from_slice(&gain_q16.to_le_bytes());
                                for &(qr, qi) in coeffs_i16 {
                                    out.extend_from_slice(&qr.to_le_bytes());
                                    out.extend_from_slice(&qi.to_le_bytes());
                                }
                            }
                            QuantizedGaborRidge::Secondary3 {
                                center_bin,
                                gain_u8,
                                coeffs_i8,
                            } => {
                                out.extend_from_slice(&(center_bin & 0x7FFF).to_le_bytes());
                                out.push(*gain_u8);
                                for &(qr, qi) in coeffs_i8 {
                                    out.push(qr as u8);
                                    out.push(qi as u8);
                                }
                            }
                        }
                    }
                    if let Some(tw) = &pkt.transient_wavelet {
                        out.extend_from_slice(&tw.gain_q16.to_le_bytes());
                        let tw_len = tw.bins.len().min(u16::MAX as usize);
                        out.extend_from_slice(&(tw_len as u16).to_le_bytes());
                        for &(b, qr, qi) in tw.bins.iter().take(tw_len) {
                            out.extend_from_slice(&b.to_le_bytes());
                            out.push(qr as u8);
                            out.push(qi as u8);
                        }
                    }
                }
            }
        }
        out
    }

    pub fn from_vcs1_bytes(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() < 27 || bytes[0..4] != VCS1_SWATCH_MAGIC {
            return Err("invalid VCS1 swatch magic or truncated header");
        }
        let ver = bytes[4];
        let (
            sample_rate,
            win_len,
            hop_len,
            min_air_bark_idx,
            total_frames,
            mean_f0_hz,
            deterministic_seed,
            frame_count,
            mut pos,
        ) = if ver == 5 {
            let sr = u32::from_le_bytes([bytes[5], bytes[6], bytes[7], bytes[8]]);
            let tf = u32::from_le_bytes([bytes[9], bytes[10], bytes[11], bytes[12]]);
            let f0 = f32::from_le_bytes([bytes[13], bytes[14], bytes[15], bytes[16]]);
            let seed = u64::from_le_bytes([
                bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22], bytes[23],
                bytes[24],
            ]);
            let fc = u16::from_le_bytes([bytes[25], bytes[26]]) as usize;
            (
                sr,
                SWATCH_WIN_LEN as u16,
                SWATCH_HOP_LEN as u16,
                0_u8,
                tf,
                f0,
                seed,
                fc,
                27_usize,
            )
        } else if ver == 6 {
            if bytes.len() < 34 {
                return Err("truncated VCS1 v6 header");
            }
            let sr = u32::from_le_bytes([bytes[5], bytes[6], bytes[7], bytes[8]]);
            let wl = u16::from_le_bytes([bytes[9], bytes[10]]);
            let hl = u16::from_le_bytes([bytes[11], bytes[12]]);
            let mab = bytes[13];
            let tf = u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]);
            let f0 = f32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
            let seed = u64::from_le_bytes([
                bytes[22], bytes[23], bytes[24], bytes[25], bytes[26], bytes[27], bytes[28],
                bytes[29],
            ]);
            let fc = u32::from_le_bytes([bytes[30], bytes[31], bytes[32], bytes[33]]) as usize;
            (sr, wl, hl, mab, tf, f0, seed, fc, 34_usize)
        } else {
            return Err("unsupported VCS1 swatch version");
        };

        let wl = usize::from(win_len);
        let hl = usize::from(hop_len);
        if !(64..=32_768).contains(&wl) || !wl.is_power_of_two() {
            return Err("invalid VCS1 win_len");
        }
        if hl == 0 || hl > wl {
            return Err("invalid VCS1 hop_len");
        }
        if !(8_000..=384_000).contains(&sample_rate) {
            return Err("invalid VCS1 sample_rate");
        }
        if !mean_f0_hz.is_finite() || mean_f0_hz < 0.0 {
            return Err("invalid VCS1 mean_f0_hz");
        }
        if frame_count > 262_144 {
            return Err("VCS1 frame count exceeds safety cap");
        }
        let max_total_frames = frame_count.saturating_mul(hl).saturating_add(wl);
        if (total_frames as usize) > 16_777_216 || (total_frames as usize) > max_total_frames {
            return Err("VCS1 total_frames exceeds safety cap");
        }
        let remaining = bytes.len().saturating_sub(pos);
        if frame_count > remaining {
            return Err("truncated VCS1 frame stream");
        }
        let mut frames = Vec::with_capacity(frame_count);
        for _ in 0..frame_count {
            if pos >= bytes.len() {
                return Err("truncated VCS1 frame stream");
            }
            let hdr = bytes[pos];
            pos += 1;
            if hdr == 0 {
                frames.push(None);
                continue;
            }
            let is_pinned_transient = (hdr & 0x80) != 0;
            let has_tw = (hdr & 0x40) != 0;
            let ridge_cnt = ((hdr & 0x3F).saturating_sub(1)) as usize;
            if pos + 10 > bytes.len() {
                return Err("truncated VCS1 bark air envelope");
            }
            let mut bark_air_u8 = [0_u8; 10];
            bark_air_u8.copy_from_slice(&bytes[pos..pos + 10]);
            pos += 10;

            let mut ridges = Vec::with_capacity(ridge_cnt);
            for _ in 0..ridge_cnt {
                if pos + 2 > bytes.len() {
                    return Err("truncated VCS1 ridge header");
                }
                let raw_cb = u16::from_le_bytes([bytes[pos], bytes[pos + 1]]);
                pos += 2;
                if (raw_cb & 0x8000) != 0 {
                    if pos + 22 > bytes.len() {
                        return Err("truncated Primary5 ridge");
                    }
                    let gain_q16 = u16::from_le_bytes([bytes[pos], bytes[pos + 1]]);
                    pos += 2;
                    let mut coeffs_i16 = [(0_i16, 0_i16); 5];
                    for slot in &mut coeffs_i16 {
                        let qr = i16::from_le_bytes([bytes[pos], bytes[pos + 1]]);
                        let qi = i16::from_le_bytes([bytes[pos + 2], bytes[pos + 3]]);
                        pos += 4;
                        *slot = (qr, qi);
                    }
                    ridges.push(QuantizedGaborRidge::Primary5 {
                        center_bin: raw_cb & 0x7FFF,
                        gain_q16,
                        coeffs_i16,
                    });
                } else {
                    if pos + 7 > bytes.len() {
                        return Err("truncated Secondary3 ridge");
                    }
                    let gain_u8 = bytes[pos];
                    pos += 1;
                    let mut coeffs_i8 = [(0_i8, 0_i8); 3];
                    for slot in &mut coeffs_i8 {
                        let qr = bytes[pos] as i8;
                        let qi = bytes[pos + 1] as i8;
                        pos += 2;
                        *slot = (qr, qi);
                    }
                    ridges.push(QuantizedGaborRidge::Secondary3 {
                        center_bin: raw_cb,
                        gain_u8,
                        coeffs_i8,
                    });
                }
            }

            let transient_wavelet = if has_tw {
                if pos + 4 > bytes.len() {
                    return Err("truncated PhaseLockedTransientPacket header");
                }
                let gain_q16 = u16::from_le_bytes([bytes[pos], bytes[pos + 1]]);
                let bin_cnt = u16::from_le_bytes([bytes[pos + 2], bytes[pos + 3]]) as usize;
                pos += 4;
                if pos + bin_cnt * 4 > bytes.len() {
                    return Err("truncated PhaseLockedTransientPacket bins");
                }
                let mut bins = Vec::with_capacity(bin_cnt);
                for _ in 0..bin_cnt {
                    let b = u16::from_le_bytes([bytes[pos], bytes[pos + 1]]);
                    let qr = bytes[pos + 2] as i8;
                    let qi = bytes[pos + 3] as i8;
                    pos += 4;
                    bins.push((b, qr, qi));
                }
                Some(PhaseLockedTransientPacket { gain_q16, bins })
            } else {
                None
            };

            frames.push(Some(GaborFramePacket {
                is_pinned_transient,
                ridges,
                transient_wavelet,
                bark_air_u8,
            }));
        }

        Ok(Self {
            sample_rate,
            win_len,
            hop_len,
            min_air_bark_idx,
            total_frames,
            mean_f0_hz,
            deterministic_seed,
            frames,
        })
    }

    pub fn synthesize_wave(&self, include_air: bool) -> Vec<f64> {
        let fs = f64::from(self.sample_rate.clamp(8_000, 384_000));
        let raw_wl = usize::from(self.win_len);
        if !(64..=32_768).contains(&raw_wl) || !raw_wl.is_power_of_two() {
            return Vec::new();
        }
        let win_len = raw_wl;
        let num_bins = win_len / 2 + 1;
        let hop = usize::from(self.hop_len).clamp(1, win_len);
        let ola_scale = (2.0 * (hop as f64)) / (win_len as f64);
        let w = sine_cola_window(win_len);
        let pad = win_len;
        let max_from_frames = self
            .frames
            .len()
            .saturating_mul(hop)
            .saturating_add(win_len);
        let n_orig = (self.total_frames as usize)
            .min(max_from_frames)
            .min(16_777_216);
        let needed_len = n_orig.saturating_add(pad.saturating_mul(2));
        let mut out_padded = vec![0.0_f64; needed_len];
        let mut rng_state = self.deterministic_seed;
        let min_bi = usize::from(self.min_air_bark_idx).min(10);

        for (fi, opt) in self.frames.iter().enumerate() {
            let s = fi.saturating_mul(hop);
            if s >= needed_len {
                break;
            }
            let Some(pkt) = opt else { continue };
            let mut spec = vec![(0.0_f64, 0.0_f64); num_bins];
            let mut used = vec![false; num_bins];
            unpack_frame_packet(pkt, win_len, &mut spec, &mut used);

            if include_air {
                for bi in min_bi..10_usize {
                    let target_rms = u8_to_gain(pkt.bark_air_u8[bi], win_len);
                    if target_rms <= 0.0 {
                        continue;
                    }
                    let (f_lo, f_hi) = (BARK_10_EDGES_HZ[bi], BARK_10_EDGES_HZ[bi + 1]);
                    for b in 1..(num_bins - 1) {
                        let fb = (b as f64) * fs / (win_len as f64);
                        if !used[b] && fb >= f_lo && fb < f_hi {
                            let (g0, g1) = next_gaussian_pair(&mut rng_state);
                            spec[b] = (
                                target_rms * FRAC_1_SQRT_2 * g0,
                                target_rms * FRAC_1_SQRT_2 * g1,
                            );
                        }
                    }
                }
            }
            let frame_time = irfft_n(&spec, win_len);
            for i in 0..win_len {
                if let Some(slot) = out_padded.get_mut(s.saturating_add(i)) {
                    *slot += frame_time[i] * w[i] * ola_scale;
                }
            }
        }
        out_padded[pad..pad + n_orig].to_vec()
    }
}

/// 15-feature pitch-invariant `SonicSignatureV1` with exact 68-byte compact wire descriptor (`Law 42`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SonicSignatureV1 {
    pub observed_f0_hz: f64,
    pub harmonic_tilt_db_per_oct: f64,
    pub even_odd_balance_db: f64,
    pub stiffness_dispersion_b: f64,
    pub harmonic_amp_ratios: [f64; 12],
    pub body_formant_shape: [f64; 8],
    pub donor_tonal_bark_share: [f64; 10],
    pub natural_bark_air_ratios: [f64; 10],
    pub low_warmth_share_db: f64,
    pub dominant_formant_hz: f64,
    pub hf_air_frost_db: f64,
    pub crest_factor_db: f64,
    pub attack_rise_ms: f64,
    pub decay_slope_db_per_s: f64,
    pub phase_coherence: f64,
}

impl SonicSignatureV1 {
    /// Packs the core pitch-invariant descriptor into its canonical 68-byte (`17 x f32` LE) wire block.
    pub fn to_68_bytes(&self) -> [u8; 68] {
        let mut out = [0_u8; 68];
        let fields: [f32; 17] = [
            self.observed_f0_hz as f32,
            self.harmonic_tilt_db_per_oct as f32,
            self.even_odd_balance_db as f32,
            self.stiffness_dispersion_b as f32,
            self.low_warmth_share_db as f32,
            self.hf_air_frost_db as f32,
            self.crest_factor_db as f32,
            self.attack_rise_ms as f32,
            self.decay_slope_db_per_s as f32,
            self.body_formant_shape[0] as f32,
            self.body_formant_shape[1] as f32,
            self.body_formant_shape[2] as f32,
            self.body_formant_shape[3] as f32,
            self.body_formant_shape[4] as f32,
            self.body_formant_shape[5] as f32,
            self.body_formant_shape[6] as f32,
            self.body_formant_shape[7] as f32,
        ];
        for (i, f) in fields.iter().enumerate() {
            let b = f.to_le_bytes();
            out[i * 4..i * 4 + 4].copy_from_slice(&b);
        }
        out
    }

    pub fn from_68_bytes(raw: &[u8; 68]) -> Self {
        let mut f = [0.0_f64; 17];
        for (i, slot) in f.iter_mut().enumerate() {
            let v =
                f32::from_le_bytes([raw[i * 4], raw[i * 4 + 1], raw[i * 4 + 2], raw[i * 4 + 3]]);
            *slot = if v.is_finite() { f64::from(v) } else { 0.0 };
        }
        let body_formant_shape = [f[9], f[10], f[11], f[12], f[13], f[14], f[15], f[16]];
        let mut harmonic_amp_ratios = [1.0_f64; 12];
        for (m, slot) in harmonic_amp_ratios.iter_mut().enumerate().skip(1) {
            let oct = ((m + 1) as f64).log2();
            *slot = 10.0_f64.powf((f[1] * oct) / 20.0).clamp(0.000_5, 8.0);
        }
        let low_ratio = 10.0_f64.powf(f[4] / 10.0).clamp(0.01, 20.0);
        let low_each = (0.18 * low_ratio).clamp(1.0e-4, 0.45);
        let donor_tonal_bark_share = [
            low_each, low_each, 0.18, 0.18, 0.12, 0.08, 0.05, 0.03, 0.01, 0.01,
        ];
        Self {
            observed_f0_hz: f[0].max(27.5),
            harmonic_tilt_db_per_oct: f[1],
            even_odd_balance_db: f[2],
            stiffness_dispersion_b: f[3],
            harmonic_amp_ratios,
            body_formant_shape,
            donor_tonal_bark_share,
            natural_bark_air_ratios: [0.002; 10],
            low_warmth_share_db: f[4],
            dominant_formant_hz: (f[0] * 2.0).clamp(120.0, 4000.0),
            hf_air_frost_db: f[5],
            crest_factor_db: f[6],
            attack_rise_ms: f[7].max(1.5),
            decay_slope_db_per_s: f[8],
            phase_coherence: 0.88,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HarvestedRosettaSwatch {
    pub rosetta_id: String,
    pub display_name: String,
    pub nominal_midi: u8,
    pub detected_midi: u8,
    pub octave_bug_semitones: i8,
    pub textbook_formant_hz: f64,
    pub pre_onset_room_snr_db: f64,
    pub tonal_spine_fidelity: f64,
    pub vcs1_bytes: Vec<u8>,
    pub signature: SonicSignatureV1,
}

fn l2_normalize_8(v: &[f64; 8]) -> [f64; 8] {
    let mean = v.iter().sum::<f64>() / 8.0;
    let mut centered = [0.0_f64; 8];
    let mut norm_sq = 0.0_f64;
    for i in 0..8 {
        centered[i] = v[i] - mean;
        norm_sq += centered[i] * centered[i];
    }
    let inv = 1.0 / norm_sq.sqrt().max(1.0e-9);
    for slot in &mut centered {
        *slot *= inv;
    }
    centered
}

pub fn extract_sonic_signature(clip: &Vcs1VectorClip, mono: &[f64]) -> SonicSignatureV1 {
    let fs = f64::from(clip.sample_rate.max(8_000));
    let win_len = usize::from(clip.win_len).max(256);
    let num_bins = win_len / 2 + 1;
    let hop = usize::from(clip.hop_len).max(1);
    let f0 = f64::from(clip.mean_f0_hz).max(27.5);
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
            if pwr <= 0.0 {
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
        .map(|x| x.abs())
        .fold(1.0e-9_f64, f64::max);
    let global_rms = (first_note_slice.iter().map(|&x| x * x).sum::<f64>()
        / (first_note_slice.len().max(1) as f64))
        .sqrt()
        .max(1.0e-9);
    let crest_factor_db = 20.0 * (peak_abs / global_rms).log10();

    let env_win = (0.005 * fs).round().max(32.0) as usize;
    let mut env = Vec::new();
    let mut peak_env = 0.0_f64;
    let mut peak_idx = 0_usize;
    let step = (env_win / 2).max(16);
    let mut pos = 0_usize;
    while pos + env_win <= first_note_slice.len() {
        let rms = (first_note_slice[pos..pos + env_win]
            .iter()
            .map(|&x| x * x)
            .sum::<f64>()
            / (env_win as f64))
            .sqrt();
        if rms > peak_env {
            peak_env = rms;
            peak_idx = env.len();
        }
        env.push(rms);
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
    let body_l2 = (0..8)
        .map(|i| (a.body_formant_shape[i] - b.body_formant_shape[i]).powi(2))
        .sum::<f64>()
        .sqrt();
    let warmth_d = if a.observed_f0_hz < 340.0 && b.observed_f0_hz < 340.0 {
        (a.low_warmth_share_db - b.low_warmth_share_db).abs()
    } else {
        0.0
    };
    let tilt_d = (a.harmonic_tilt_db_per_oct - b.harmonic_tilt_db_per_oct).abs();
    let eo_d = (a.even_odd_balance_db - b.even_odd_balance_db).abs();
    let frost_d = (a.hf_air_frost_db - b.hf_air_frost_db).abs();
    let crest_d = (a.crest_factor_db - b.crest_factor_db).abs();
    let att_ln = (a.attack_rise_ms / b.attack_rise_ms.max(1.0)).ln().abs();
    let dec_d = (a.decay_slope_db_per_s - b.decay_slope_db_per_s).abs();
    let coh_d = (a.phase_coherence - b.phase_coherence).abs();

    let d_sq = 0.28 * (body_l2 / 0.38).powi(2)
        + 0.14 * (warmth_d / 7.0).powi(2)
        + 0.10 * (tilt_d / 6.0).powi(2)
        + 0.05 * (eo_d / 8.5).powi(2)
        + 0.16 * (frost_d / 7.5).powi(2)
        + 0.19 * ((att_ln / 0.85).powi(2) + (crest_d / 4.2).powi(2) + (dec_d / 16.0).powi(2))
        + 0.08 * (coh_d / 0.16).powi(2);

    let dist = d_sq.sqrt();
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
    let st = 12.0 * (observed_f0_hz / meta_hz).log2();
    if (10.5..=13.5).contains(&st) {
        Some(12)
    } else if (-13.5..=-10.5).contains(&st) {
        Some(-12)
    } else {
        None
    }
}

pub fn read_any_wav_bytes(wav: &[u8], max_seconds: f64) -> Result<(u32, Vec<f64>), &'static str> {
    if wav.len() < 44 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return Err("invalid RIFF WAVE header");
    }
    if !max_seconds.is_finite() || max_seconds <= 0.0 {
        return Err("invalid max_seconds bound");
    }
    let (mut sr, mut ch, mut bits, mut is_float) = (44_100_u32, 1_u16, 16_u16, false);
    let mut fmt_tag = 0_u16;
    let mut sub_fmt = 0_u16;
    let mut has_fmt = false;
    let mut data_body: Option<&[u8]> = None;
    let mut pos = 12_usize;
    while pos + 8 <= wav.len() {
        let cid = &wav[pos..pos + 4];
        let csz =
            u32::from_le_bytes([wav[pos + 4], wav[pos + 5], wav[pos + 6], wav[pos + 7]]) as usize;
        pos += 8;
        if pos.checked_add(csz).is_none_or(|end| end > wav.len()) {
            break;
        }
        let body = &wav[pos..pos + csz];
        if cid == b"fmt " && csz >= 16 {
            fmt_tag = u16::from_le_bytes([body[0], body[1]]);
            ch = u16::from_le_bytes([body[2], body[3]]);
            sr = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            bits = u16::from_le_bytes([body[14], body[15]]);
            sub_fmt = if fmt_tag == 0xFFFE && csz >= 26 {
                u16::from_le_bytes([body[24], body[25]])
            } else {
                fmt_tag
            };
            is_float = fmt_tag == 3 || (fmt_tag == 0xFFFE && sub_fmt == 3);
            has_fmt = true;
        } else if cid == b"data" && data_body.is_none() {
            data_body = Some(body);
        }
        pos = pos.saturating_add(csz).saturating_add(csz & 1);
    }
    if !has_fmt {
        return Err("missing WAVE fmt chunk");
    }
    if ch == 0 || sr == 0 {
        return Err("invalid WAVE channel count or sample rate");
    }
    let supported_pcm =
        (fmt_tag == 1 || (fmt_tag == 0xFFFE && sub_fmt == 1)) && matches!(bits, 16 | 24 | 32);
    let supported_float = is_float && bits == 32;
    if !supported_pcm && !supported_float {
        return Err("unsupported WAVE format or bit depth");
    }
    let body = data_body.ok_or("WAVE data chunk empty or missing")?;
    let safe_sr = sr.clamp(8_000, 384_000);
    let bps = (bits as usize) / 8;
    let fb = bps.saturating_mul(ch as usize);
    if fb == 0 {
        return Err("invalid WAVE frame byte width");
    }
    let max_f = ((max_seconds.min(600.0) * f64::from(safe_sr)).round() as usize).max(1);
    let nf = (body.len() / fb).min(max_f);
    let mut mono = Vec::with_capacity(nf);
    for f in 0..nf {
        let mut acc = 0.0_f64;
        for c in 0..(ch as usize) {
            let o = f * fb + c * bps;
            if o + bps > body.len() {
                break;
            }
            let v = if bps == 2 {
                f64::from(i16::from_le_bytes([body[o], body[o + 1]])) / 32768.0
            } else if bps == 3 {
                let raw = ((body[o + 2] as i8 as i32) << 16)
                    | ((body[o + 1] as i32) << 8)
                    | (body[o] as i32);
                (raw as f64) / 8_388_608.0
            } else if bps == 4 && is_float {
                let fv = f32::from_le_bytes([body[o], body[o + 1], body[o + 2], body[o + 3]]);
                if fv.is_finite() {
                    f64::from(fv)
                } else {
                    0.0
                }
            } else {
                let raw = i32::from_le_bytes([body[o], body[o + 1], body[o + 2], body[o + 3]]);
                (raw as f64) / 2_147_483_648.0
            };
            acc += v;
        }
        mono.push(acc / f64::from(ch));
    }
    if mono.is_empty() {
        return Err("WAVE data chunk empty or missing");
    }
    Ok((safe_sr, mono))
}

pub fn read_any_wav_file(path: &Path, max_seconds: f64) -> Result<(u32, Vec<f64>), &'static str> {
    let wav = fs::read(path).map_err(|_| "failed reading wav path")?;
    read_any_wav_bytes(&wav, max_seconds)
}

pub fn harvest_single_instrument_swatch_from_pcm(
    rosetta_id: &str,
    display_name: &str,
    nominal_midi: u8,
    textbook_formant_hz: f64,
    sr: u32,
    full_mono: &[f64],
) -> HarvestedRosettaSwatch {
    let safe_sr = sr.clamp(8_000, 384_000);
    let clean_owned: Option<Vec<f64>> = if full_mono.iter().all(|v| v.is_finite()) {
        None
    } else {
        Some(
            full_mono
                .iter()
                .map(|&x| if x.is_finite() { x } else { 0.0 })
                .collect(),
        )
    };
    let full_mono = clean_owned.as_deref().unwrap_or(full_mono);
    let peak_all = full_mono.iter().map(|x| x.abs()).fold(1.0e-9_f64, f64::max);
    let thresh = (0.14 * peak_all).max(1.0e-3);
    let mut onset_idx = 0_usize;
    for (i, &x) in full_mono.iter().enumerate() {
        if x.abs() >= thresh {
            onset_idx = i;
            break;
        }
    }

    let pre_end = onset_idx.saturating_sub(1024);
    let scale_norm = 0.5 / peak_all;
    let (room_snr_db, room_floor_opt) = if pre_end >= SWATCH_WIN_LEN {
        let pre_scaled: Vec<f64> = full_mono[..pre_end]
            .iter()
            .map(|&x| x * scale_norm)
            .collect();
        let pre_rms =
            (pre_scaled.iter().map(|&x| x * x).sum::<f64>() / (pre_scaled.len() as f64)).sqrt();
        let fl = estimate_pre_onset_bark_floor(&pre_scaled, safe_sr);
        let note_end = (onset_idx + (0.35 * f64::from(safe_sr)) as usize).min(full_mono.len());
        let note_rms = (full_mono[onset_idx..note_end]
            .iter()
            .map(|&x| (x * scale_norm).powi(2))
            .sum::<f64>()
            / ((note_end.saturating_sub(onset_idx)).max(1) as f64))
            .sqrt();
        let snr = 20.0 * (note_rms / pre_rms.max(1.0e-7)).log10();
        (snr, Some(fl))
    } else {
        (96.0, None)
    };

    let start = onset_idx.saturating_sub(512);
    let need = (0.35 * f64::from(safe_sr)).round() as usize;
    let end = (start + need).min(full_mono.len());
    let mut swatch_pcm: Vec<f64> = full_mono[start..end]
        .iter()
        .map(|&x| x * scale_norm)
        .collect();
    if swatch_pcm.len() < SWATCH_WIN_LEN {
        swatch_pcm.resize(SWATCH_WIN_LEN, 0.0);
    }
    let loc_pk = swatch_pcm
        .iter()
        .map(|x| x.abs())
        .fold(1.0e-9_f64, f64::max);
    for slot in &mut swatch_pcm {
        *slot *= 0.5 / loc_pk;
    }

    let clip = encode_vcs1_with_optional_room_floor(
        &swatch_pcm,
        safe_sr,
        26,
        room_floor_opt.as_ref(),
        0x517C_FA01_u64,
    );
    let ref_dense =
        encode_vcs1_with_optional_room_floor(&swatch_pcm, safe_sr, 52, None, 0x517C_FA01_u64);
    let tonal_spine_fidelity = pearson_correlation(
        &ref_dense.synthesize_wave(false),
        &clip.synthesize_wave(false),
    );
    let sig = extract_sonic_signature(&clip, &swatch_pcm);
    let detected_midi = (69.0 + 12.0 * (sig.observed_f0_hz / 440.0).log2())
        .round()
        .clamp(0.0, 127.0) as u8;
    let octave_bug_semitones =
        detect_octave_shift_semitones(sig.observed_f0_hz, nominal_midi).unwrap_or(0);
    let vcs1_bytes = clip.to_vcs1_bytes();

    HarvestedRosettaSwatch {
        rosetta_id: String::from(rosetta_id),
        display_name: String::from(display_name),
        nominal_midi,
        detected_midi,
        octave_bug_semitones,
        textbook_formant_hz,
        pre_onset_room_snr_db: room_snr_db,
        tonal_spine_fidelity,
        vcs1_bytes,
        signature: sig,
    }
}

pub fn harvest_single_instrument_swatch_wav(
    rosetta_id: &str,
    display_name: &str,
    nominal_midi: u8,
    textbook_formant_hz: f64,
    wav_path: &Path,
) -> Result<HarvestedRosettaSwatch, &'static str> {
    let (sr, full_mono) = read_any_wav_file(wav_path, 8.0)?;
    Ok(harvest_single_instrument_swatch_from_pcm(
        rosetta_id,
        display_name,
        nominal_midi,
        textbook_formant_hz,
        sr,
        &full_mono,
    ))
}

/// Packs a slice of `HarvestedRosettaSwatch` records into a compact `RSB1` Master Swatch Bank (`~6.94 KB`/instrument).
pub fn pack_rosetta_swatch_bank(swatches: &[HarvestedRosettaSwatch]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + swatches.len() * 7100);
    out.extend_from_slice(&RSB1_BANK_MAGIC);
    out.push(1_u8); // format version 1
    out.extend_from_slice(&(swatches.len().min(u16::MAX as usize) as u16).to_le_bytes());
    for sw in swatches.iter().take(u16::MAX as usize) {
        let id_b = sw.rosetta_id.as_bytes();
        let name_b = sw.display_name.as_bytes();
        let id_len = id_b.len().min(255);
        let name_len = name_b.len().min(255);
        out.push(id_len as u8);
        out.extend_from_slice(&id_b[..id_len]);
        out.push(name_len as u8);
        out.extend_from_slice(&name_b[..name_len]);
        out.push(sw.nominal_midi);
        out.push(sw.detected_midi);
        out.push(sw.octave_bug_semitones as u8);
        out.extend_from_slice(&(sw.textbook_formant_hz as f32).to_le_bytes());
        out.extend_from_slice(&(sw.pre_onset_room_snr_db as f32).to_le_bytes());
        out.extend_from_slice(&(sw.tonal_spine_fidelity as f32).to_le_bytes());
        out.extend_from_slice(&sw.signature.to_68_bytes());
        out.extend_from_slice(&(sw.signature.dominant_formant_hz as f32).to_le_bytes());
        out.extend_from_slice(&(sw.signature.phase_coherence as f32).to_le_bytes());
        for &sh in &sw.signature.donor_tonal_bark_share {
            out.extend_from_slice(&(sh as f32).to_le_bytes());
        }
        for &hr in &sw.signature.harmonic_amp_ratios {
            out.extend_from_slice(&(hr as f32).to_le_bytes());
        }
        for &ar in &sw.signature.natural_bark_air_ratios {
            out.extend_from_slice(&(ar as f32).to_le_bytes());
        }
        out.extend_from_slice(&(sw.vcs1_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&sw.vcs1_bytes);
    }
    out
}

pub fn unpack_rosetta_swatch_bank(
    bytes: &[u8],
) -> Result<Vec<HarvestedRosettaSwatch>, &'static str> {
    if bytes.len() < 7 || bytes[0..4] != RSB1_BANK_MAGIC {
        return Err("invalid RSB1 magic header");
    }
    if bytes[4] != 1 {
        return Err("unsupported RSB1 format version");
    }
    let count = u16::from_le_bytes([bytes[5], bytes[6]]) as usize;
    let mut pos = 7_usize;
    let mut out = Vec::with_capacity(count.min(1024));
    for _ in 0..count {
        if pos >= bytes.len() {
            return Err("truncated RSB1 id length");
        }
        let id_len = bytes[pos] as usize;
        pos += 1;
        if pos + id_len >= bytes.len() {
            return Err("truncated RSB1 id string");
        }
        let rosetta_id = std::str::from_utf8(&bytes[pos..pos + id_len])
            .map_err(|_| "invalid UTF-8 rosetta_id")?
            .to_string();
        pos += id_len;
        let name_len = bytes[pos] as usize;
        pos += 1;
        if pos + name_len + 15 + 68 + 8 + 40 + 48 + 40 + 4 > bytes.len() {
            return Err("truncated RSB1 swatch entry");
        }
        let display_name = std::str::from_utf8(&bytes[pos..pos + name_len])
            .map_err(|_| "invalid UTF-8 display_name")?
            .to_string();
        pos += name_len;
        let nominal_midi = bytes[pos];
        let detected_midi = bytes[pos + 1];
        let octave_bug_semitones = bytes[pos + 2] as i8;
        pos += 3;
        let read_finite_f64 = |off: usize, fallback: f64| -> f64 {
            let v = f64::from(f32::from_le_bytes([
                bytes[off],
                bytes[off + 1],
                bytes[off + 2],
                bytes[off + 3],
            ]));
            if v.is_finite() {
                v
            } else {
                fallback
            }
        };
        let textbook_formant_hz = read_finite_f64(pos, 0.0);
        let pre_onset_room_snr_db = read_finite_f64(pos + 4, 0.0);
        let tonal_spine_fidelity = read_finite_f64(pos + 8, 0.0);
        pos += 12;

        let mut sig_raw = [0_u8; 68];
        sig_raw.copy_from_slice(&bytes[pos..pos + 68]);
        pos += 68;
        let mut signature = SonicSignatureV1::from_68_bytes(&sig_raw);
        signature.dominant_formant_hz = read_finite_f64(pos, 0.0).max(0.0);
        signature.phase_coherence = read_finite_f64(pos + 4, 0.0).clamp(0.0, 1.0);
        pos += 8;
        for slot in &mut signature.donor_tonal_bark_share {
            *slot = read_finite_f64(pos, 0.0).clamp(0.0, 1.0);
            pos += 4;
        }
        for slot in &mut signature.harmonic_amp_ratios {
            *slot = read_finite_f64(pos, 0.0).max(0.0);
            pos += 4;
        }
        for slot in &mut signature.natural_bark_air_ratios {
            *slot = read_finite_f64(pos, 0.0).max(0.0);
            pos += 4;
        }
        let vcs_len =
            u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
                as usize;
        pos += 4;
        if pos + vcs_len > bytes.len() {
            return Err("truncated RSB1 embedded VCS1 bytes");
        }
        let vcs1_bytes = bytes[pos..pos + vcs_len].to_vec();
        pos += vcs_len;

        out.push(HarvestedRosettaSwatch {
            rosetta_id,
            display_name,
            nominal_midi,
            detected_midi,
            octave_bug_semitones,
            textbook_formant_hz,
            pre_onset_room_snr_db,
            tonal_spine_fidelity,
            vcs1_bytes,
            signature,
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwatchMatchEntry {
    pub rosetta_id: String,
    pub display_name: String,
    pub similarity_pct: f64,
    pub distance: f64,
}

pub fn classify_against_swatch_bank(
    unknown_pcm: &[f64],
    sr: u32,
    bank: &[HarvestedRosettaSwatch],
) -> Vec<SwatchMatchEntry> {
    let clip = encode_vcs1_with_optional_room_floor(unknown_pcm, sr.max(8_000), 26, None, 0x9999);
    let sig = extract_sonic_signature(&clip, unknown_pcm);
    let mut ranked: Vec<SwatchMatchEntry> = bank
        .iter()
        .map(|sw| {
            let (distance, similarity_pct) = compare_sonic_signature(&sig, &sw.signature);
            SwatchMatchEntry {
                rosetta_id: sw.rosetta_id.clone(),
                display_name: sw.display_name.clone(),
                similarity_pct,
                distance,
            }
        })
        .collect();
    ranked.sort_by(|a, b| {
        b.similarity_pct
            .partial_cmp(&a.similarity_pct)
            .unwrap_or(Ordering::Equal)
    });
    ranked
}

pub fn match_top3_rosetta_swatches(
    unknown_pcm: &[f64],
    sr: u32,
    bank: &[HarvestedRosettaSwatch],
) -> Vec<SwatchMatchEntry> {
    let mut all = classify_against_swatch_bank(unknown_pcm, sr, bank);
    all.truncate(3);
    all
}

/// Four-regime diagnostic guardrail auditing Layer-4 working edits against baseline and Rosetta swatch (`Law 42`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverEditVerdict {
    Balanced,
    ExcessiveBrightness,
    BodyStarved,
    PhaseHollowed,
}

impl OverEditVerdict {
    pub fn is_healthy(self) -> bool {
        matches!(self, Self::Balanced)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced",
            Self::ExcessiveBrightness => "Excessive Brightness",
            Self::BodyStarved => "Body Starved",
            Self::PhaseHollowed => "Phase Hollowed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverEditAuditReport {
    pub verdict: OverEditVerdict,
    pub master_match_before_pct: f64,
    pub master_match_after_pct: f64,
    pub attack_dulling_ratio: f64,
    pub mid_body_loss_db: f64,
    pub brightness_excess_db: f64,
    pub phase_coherence_drop: f64,
}

pub fn audit_working_take_over_edit(
    baseline_pcm: &[f64],
    baseline_sig: &SonicSignatureV1,
    working_pcm: &[f64],
    working_sig: &SonicSignatureV1,
    master_swatch_sig: &SonicSignatureV1,
) -> OverEditAuditReport {
    let (_, master_match_before_pct) = compare_sonic_signature(baseline_sig, master_swatch_sig);
    let (_, master_match_after_pct) = compare_sonic_signature(working_sig, master_swatch_sig);
    let attack_dulling_ratio = working_sig.attack_rise_ms / baseline_sig.attack_rise_ms.max(1.0);

    let n = baseline_pcm.len().min(working_pcm.len());
    let base_rms =
        (baseline_pcm[..n].iter().map(|&x| x * x).sum::<f64>() / (n.max(1) as f64)).sqrt();
    let work_rms =
        (working_pcm[..n].iter().map(|&x| x * x).sum::<f64>() / (n.max(1) as f64)).sqrt();
    let mid_body_loss_db =
        (20.0 * (base_rms.max(1.0e-12) / work_rms.max(1.0e-12)).log10()).max(0.0);

    let ref_frost = baseline_sig
        .hf_air_frost_db
        .max(master_swatch_sig.hf_air_frost_db);
    let brightness_excess_db = (working_sig.hf_air_frost_db - ref_frost).max(0.0);
    let phase_coherence_drop =
        (baseline_sig.phase_coherence - working_sig.phase_coherence).max(0.0);

    let verdict = if phase_coherence_drop > 0.18 {
        OverEditVerdict::PhaseHollowed
    } else if brightness_excess_db > 4.5 {
        OverEditVerdict::ExcessiveBrightness
    } else if mid_body_loss_db > 1.75 || attack_dulling_ratio > 1.38 {
        OverEditVerdict::BodyStarved
    } else {
        OverEditVerdict::Balanced
    };

    OverEditAuditReport {
        verdict,
        master_match_before_pct,
        master_match_after_pct,
        attack_dulling_ratio,
        mid_body_loss_db,
        brightness_excess_db,
        phase_coherence_drop,
    }
}

/// Three clean, DRM-free export tiers separating studio archival from bare consumer playback (`Law 42`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportTier {
    /// Rosetta Master Catalog card (`RMS1` + kilobyte `VCS1` swatch + `SonicSignatureV1` 68-byte descriptor).
    RosettaMasterCatalog,
    /// Pure consumer audio (`16`-bit RIFF WAVE, zero DRM, zero extra metadata chunks).
    ConsumerPlayOnly,
    /// Studio DAW Dual-Codec (`24`-bit RIFF WAVE + `vcs1` pocket for `O(1)` vector reopening).
    DawDualCodec,
}

impl ExportTier {
    pub fn label(self) -> &'static str {
        match self {
            Self::RosettaMasterCatalog => "Tier 1: Rosetta Master Swatch (RMS1, DRM-Free)",
            Self::ConsumerPlayOnly => "Tier 2: Consumer Play-Only (16-bit PCM, Zero Pocket)",
            Self::DawDualCodec => "Tier 3: DAW Dual-Codec (24-bit PCM + VCS1 Pocket)",
        }
    }
}

pub fn write_clean_wav_tier(
    pcm: &[f64],
    sample_rate: u32,
    bits: u16,
    optional_vcs1: Option<&[u8]>,
) -> Vec<u8> {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let bps = ((bits / 8).clamp(2, 3)) as u32;
    let pocket_len_u32 = optional_vcs1.and_then(|p| u32::try_from(p.len()).ok());
    let pocket_total = pocket_len_u32
        .and_then(|plen| plen.checked_add(plen & 1)?.checked_add(8))
        .unwrap_or(0);
    let include_pocket = optional_vcs1.is_some() && pocket_total > 0;
    let max_data_bytes = u32::MAX.saturating_sub(44).saturating_sub(pocket_total);
    let max_samples = (max_data_bytes / bps) as usize;
    let used_pcm = &pcm[..pcm.len().min(max_samples)];
    let data_bytes = (used_pcm.len() as u32).saturating_mul(bps);
    let data_pad = data_bytes & 1;
    let riff_sz = 36_u32
        .saturating_add(data_bytes)
        .saturating_add(data_pad)
        .saturating_add(if include_pocket { pocket_total } else { 0 });

    let mut w = Vec::with_capacity((riff_sz as usize).saturating_add(8));
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&riff_sz.to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16_u32.to_le_bytes());
    w.extend_from_slice(&1_u16.to_le_bytes());
    w.extend_from_slice(&1_u16.to_le_bytes());
    w.extend_from_slice(&safe_sr.to_le_bytes());
    w.extend_from_slice(&safe_sr.saturating_mul(bps).to_le_bytes());
    w.extend_from_slice(&(bps as u16).to_le_bytes());
    w.extend_from_slice(&((bps * 8) as u16).to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data_bytes.to_le_bytes());
    for &x in used_pcm {
        let cl = if x.is_finite() {
            x.clamp(-0.999_9, 0.999_9)
        } else {
            0.0
        };
        if bps == 3 {
            let q = (cl * 8_388_607.0).round() as i32;
            let le = q.to_le_bytes();
            w.extend_from_slice(&[le[0], le[1], le[2]]);
        } else {
            let q = (cl * 32767.0).round() as i16;
            w.extend_from_slice(&q.to_le_bytes());
        }
    }
    if data_pad == 1 {
        w.push(0);
    }
    if include_pocket {
        if let Some(p) = optional_vcs1 {
            w.extend_from_slice(b"vcs1");
            w.extend_from_slice(&(p.len() as u32).to_le_bytes());
            w.extend_from_slice(p);
            if (p.len() & 1) == 1 {
                w.push(0);
            }
        }
    }
    w
}

pub fn export_by_tier(
    tier: ExportTier,
    rosetta_id: &str,
    clip: &Vcs1VectorClip,
    sig: &SonicSignatureV1,
) -> Vec<u8> {
    let rendered_pcm = clip.synthesize_wave(true);
    let vcs1 = clip.to_vcs1_bytes();
    match tier {
        ExportTier::RosettaMasterCatalog => {
            let mut buf = Vec::with_capacity(84 + rosetta_id.len() + vcs1.len());
            buf.extend_from_slice(&RMS1_CARD_MAGIC);
            let id_b = rosetta_id.as_bytes();
            let id_len = id_b.len().min(u16::MAX as usize);
            buf.extend_from_slice(&(id_len as u16).to_le_bytes());
            buf.extend_from_slice(&id_b[..id_len]);
            buf.extend_from_slice(&sig.to_68_bytes());
            buf.extend_from_slice(&(vcs1.len() as u32).to_le_bytes());
            buf.extend_from_slice(&vcs1);
            buf
        }
        ExportTier::ConsumerPlayOnly => {
            write_clean_wav_tier(&rendered_pcm, clip.sample_rate, 16, None)
        }
        ExportTier::DawDualCodec => {
            write_clean_wav_tier(&rendered_pcm, clip.sample_rate, 24, Some(&vcs1))
        }
    }
}

/// Synthesizes a deterministic `0.35 s` physical book-prior calibration specimen when raw studio WAV
/// stems are offline, allowing `harvest-swatches` or startup fallback to materialize a deterministic
/// `RSB1` swatch from physical modal/dispersion parameters.
#[allow(clippy::too_many_arguments)]
pub fn synthesize_physical_swatch_specimen(
    f0_hz: f64,
    stiffness_b: f64,
    formants_hz: &[f64],
    tilt_db_per_oct: f64,
    even_gain: f64,
    attack_ms: f64,
    decay_db_per_s: f64,
    sr: u32,
) -> Vec<f64> {
    let safe_sr = sr.clamp(8_000, 384_000);
    let fs = f64::from(safe_sr);
    let lead_in = 1024_usize;
    let active_len = (0.35 * fs).round() as usize;
    let mut pcm = vec![0.0_f64; lead_in + active_len];
    let f0 = if f0_hz.is_finite() {
        f0_hz.clamp(32.7, 2093.0)
    } else {
        220.0
    };
    let b_coeff = if stiffness_b.is_finite() {
        stiffness_b.clamp(0.0, 0.015)
    } else {
        0.0
    };
    let safe_tilt = if tilt_db_per_oct.is_finite() {
        tilt_db_per_oct.clamp(-36.0, 12.0)
    } else {
        -6.0
    };
    let safe_even_gain = if even_gain.is_finite() {
        even_gain.clamp(0.0, 4.0)
    } else {
        1.0
    };
    let safe_attack_ms = if attack_ms.is_finite() {
        attack_ms.clamp(1.5, 250.0)
    } else {
        10.0
    };
    let safe_decay_db = if decay_db_per_s.is_finite() {
        decay_db_per_s.min(-1.5)
    } else {
        -6.0
    };
    let att_tau = (safe_attack_ms * 0.001) / 2.2;
    let dec_rate = (-safe_decay_db / 8.685_889_6).clamp(0.15, 18.0);

    for i in 0..active_len {
        let t = (i as f64) / fs;
        let att = 1.0 - (-t / att_tau).exp();
        let env = att * (-dec_rate * t).exp();
        let mut s = 0.0_f64;
        for p in 1..=14_usize {
            let pf = p as f64;
            let fk = pf * f0 * (1.0 + b_coeff * pf * pf).sqrt();
            if fk >= 0.45 * fs {
                break;
            }
            let oct = pf.log2();
            let mut amp = 10.0_f64.powf((safe_tilt * oct) / 20.0);
            if p % 2 == 0 {
                amp *= safe_even_gain;
            }
            for &fm in formants_hz.iter().take(4) {
                if fm.is_finite() && fm > 30.0 {
                    let bw = (0.22 * fm).max(35.0);
                    let u = (fk - fm) / bw;
                    amp *= 1.0 + 1.35 / (1.0 + u * u);
                }
            }
            let partial_decay = (-0.18 * (pf - 1.0) * dec_rate * t).exp();
            s += amp * partial_decay * (TAU * fk * t + 0.13 * pf).sin();
        }
        pcm[lead_in + i] = env * s;
    }
    let pk = pcm
        .iter()
        .map(|x| if x.is_finite() { x.abs() } else { 0.0 })
        .fold(1.0e-9_f64, f64::max);
    for slot in &mut pcm {
        *slot = if slot.is_finite() {
            *slot * (0.5 / pk)
        } else {
            0.0
        };
    }
    pcm
}

/// Offline CLI harvester scanning `--input-dir` for `.wav` files and writing `RSB1` bank to `out_path`.
pub fn harvest_directory_to_rsb1(
    input_dir: &Path,
    out_path: &Path,
) -> Result<Vec<HarvestedRosettaSwatch>, String> {
    let rd = fs::read_dir(input_dir).map_err(|e| {
        format!(
            "failed reading input directory {}: {e}",
            input_dir.display()
        )
    })?;
    let mut wav_paths = Vec::new();
    for entry_res in rd {
        let entry = entry_res.map_err(|e| format!("dir entry error: {e}"))?;
        let p = entry.path();
        let is_wav = p
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"));
        if p.is_file() && is_wav {
            wav_paths.push(p);
        }
    }
    wav_paths.sort();
    if wav_paths.is_empty() {
        return Err(format!("no .wav files found in {}", input_dir.display()));
    }

    let mut swatches = Vec::with_capacity(wav_paths.len());
    for p in &wav_paths {
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("specimen");
        let clean_id: String = stem
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        let (sr, full_mono) = read_any_wav_file(p, 8.0)
            .map_err(|e| format!("failed reading {}: {e}", p.display()))?;
        let f0_est = blind_discover_f0_hz(&full_mono, sr);
        let est_midi = (69.0 + 12.0 * (f0_est / 440.0).log2())
            .round()
            .clamp(0.0, 127.0) as u8;
        let sw = harvest_single_instrument_swatch_from_pcm(
            &clean_id,
            stem,
            est_midi,
            (f0_est * 2.0).clamp(110.0, 3500.0),
            sr,
            &full_mono,
        );
        swatches.push(sw);
    }

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed creating parent dir {}: {e}", parent.display()))?;
        }
    }
    let bytes = pack_rosetta_swatch_bank(&swatches);
    fs::write(out_path, &bytes)
        .map_err(|e| format!("failed writing RSB1 bank {}: {e}", out_path.display()))?;
    Ok(swatches)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sonic_signature_68_byte_wire_and_rsb1_roundtrip() {
        let sr = 44_100_u32;
        let guitar_a2 = synthesize_physical_swatch_specimen(
            110.0,
            0.000_05,
            &[98.0, 204.0, 410.0, 2150.0],
            -7.5,
            1.15,
            4.5,
            -9.5,
            sr,
        );
        let guitar_e2 = synthesize_physical_swatch_specimen(
            82.41,
            0.000_05,
            &[98.0, 204.0, 410.0, 2150.0],
            -7.5,
            1.15,
            5.0,
            -9.2,
            sr,
        );
        let cello_g2 = synthesize_physical_swatch_specimen(
            98.0,
            0.000_02,
            &[190.0, 520.0, 1150.0],
            -5.2,
            0.85,
            68.0,
            -3.0,
            sr,
        );

        let sw_guitar = harvest_single_instrument_swatch_from_pcm(
            "hauser_1937_segovia_classical",
            "Hauser 1937 Classical Guitar",
            45,
            204.0,
            sr,
            &guitar_a2,
        );
        let sw_cello = harvest_single_instrument_swatch_from_pcm(
            "montagnana_cremonese_concert_cello",
            "Montagnana Concert Cello",
            43,
            190.0,
            sr,
            &cello_g2,
        );

        assert!(sw_guitar.tonal_spine_fidelity > 0.995);
        assert_eq!(sw_guitar.octave_bug_semitones, 0);
        // Verify blind -12/+12 octave bug detector catches Yamaha/Roland C3 vs C4 mismatch
        assert_eq!(detect_octave_shift_semitones(261.63, 48), Some(12));
        assert_eq!(detect_octave_shift_semitones(130.81, 60), Some(-12));
        assert_eq!(detect_octave_shift_semitones(261.63, 60), None);

        let raw68 = sw_guitar.signature.to_68_bytes();
        assert_eq!(raw68.len(), 68);
        let dec68 = SonicSignatureV1::from_68_bytes(&raw68);
        assert!((dec68.observed_f0_hz - sw_guitar.signature.observed_f0_hz).abs() < 0.05);

        let bank = vec![sw_guitar.clone(), sw_cello.clone()];
        let rsb1 = pack_rosetta_swatch_bank(&bank);
        let unpacked = unpack_rosetta_swatch_bank(&rsb1).expect("unpack RSB1");
        assert_eq!(unpacked.len(), 2);
        assert_eq!(unpacked[0].rosetta_id, "hauser_1937_segovia_classical");
        let clip_rt =
            Vcs1VectorClip::from_vcs1_bytes(&unpacked[0].vcs1_bytes).expect("VCS1 roundtrip");
        assert_eq!(clip_rt.sample_rate, sr);

        // Pitch-invariant Top-3 matching: E2 note on same guitar ranks guitar #1 ahead of cello
        let top = match_top3_rosetta_swatches(&guitar_e2, sr, &unpacked);
        assert_eq!(top[0].rosetta_id, "hauser_1937_segovia_classical");
        assert!(top[0].similarity_pct > top[1].similarity_pct);

        // Verify 3-Tier DRM-free export & OverEditVerdict
        let clip_g = Vcs1VectorClip::from_vcs1_bytes(&sw_guitar.vcs1_bytes).expect("clip");
        let t1 = export_by_tier(
            ExportTier::RosettaMasterCatalog,
            &sw_guitar.rosetta_id,
            &clip_g,
            &sw_guitar.signature,
        );
        let t2 = export_by_tier(
            ExportTier::ConsumerPlayOnly,
            &sw_guitar.rosetta_id,
            &clip_g,
            &sw_guitar.signature,
        );
        let t3 = export_by_tier(
            ExportTier::DawDualCodec,
            &sw_guitar.rosetta_id,
            &clip_g,
            &sw_guitar.signature,
        );
        assert_eq!(&t1[0..4], b"RMS1");
        assert!(!t2.windows(4).any(|w| w == b"vcs1"));
        assert!(t3.windows(4).any(|w| w == b"vcs1"));

        let balanced = audit_working_take_over_edit(
            &guitar_a2,
            &sw_guitar.signature,
            &guitar_a2,
            &sw_guitar.signature,
            &sw_guitar.signature,
        );
        assert_eq!(balanced.verdict, OverEditVerdict::Balanced);

        let starved_pcm: Vec<f64> = guitar_a2.iter().map(|&x| x * 0.55).collect();
        let starved = audit_working_take_over_edit(
            &guitar_a2,
            &sw_guitar.signature,
            &starved_pcm,
            &sw_guitar.signature,
            &sw_guitar.signature,
        );
        assert_eq!(starved.verdict, OverEditVerdict::BodyStarved);
    }
}
