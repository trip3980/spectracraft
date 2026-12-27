// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Offline `1.38-MB` Rosetta Master Swatch Bank (`RSB1`), 68-Byte Pitch-Invariant
//! `SonicSignatureV1`, Over-Edit Guardrail (`OverEditVerdict`), and 3-Tier DRM-Free Export
//! (`Laws 39, 41 & 42`).

use std::cmp::Ordering;
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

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
        let (re, im) = spec[b];
        if !re.is_finite() || !im.is_finite() {
            continue;
        }
        let m = re.hypot(im);
        if !m.is_finite() {
            continue;
        }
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
    let fs = f64::from(sr.clamp(8_000, 384_000));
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
    let fs = f64::from(sr.clamp(8_000, 384_000));
    let num_bins = SWATCH_WIN_LEN / 2 + 1;
    let w = sine_cola_window(SWATCH_WIN_LEN);
    let mut acc_bark = [0.0_f64; 10];
    let mut frames_cnt = 0_usize;
    let mut off = 0_usize;
    let mut win_buf = vec![0.0_f64; SWATCH_WIN_LEN];
    while off + SWATCH_WIN_LEN <= pre_silence.len() {
        for i in 0..SWATCH_WIN_LEN {
            let s = pre_silence[off + i];
            win_buf[i] = if s.is_finite() { s * w[i] } else { 0.0 };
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
    let safe_sr = sr.clamp(8_000, 384_000);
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
                    if fl_r.is_finite() && fl_r > 0.0 {
                        rms_val = (rms_val * rms_val - 0.92 * fl_r * fl_r).max(0.0).sqrt();
                    }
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
            && self.frames.len() <= u16::MAX as usize
        {
            out.push(5_u8);
            out.extend_from_slice(&self.sample_rate.to_le_bytes());
            out.extend_from_slice(&self.total_frames.to_le_bytes());
            out.extend_from_slice(&self.mean_f0_hz.to_le_bytes());
            out.extend_from_slice(&self.deterministic_seed.to_le_bytes());
            out.extend_from_slice(&(self.frames.len() as u16).to_le_bytes());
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
            if bytes.len().saturating_sub(pos) < 10 {
                return Err("truncated VCS1 bark air envelope");
            }
            let mut bark_air_u8 = [0_u8; 10];
            bark_air_u8.copy_from_slice(&bytes[pos..pos + 10]);
            pos += 10;

            let mut ridges = Vec::with_capacity(ridge_cnt);
            for _ in 0..ridge_cnt {
                if bytes.len().saturating_sub(pos) < 2 {
                    return Err("truncated VCS1 ridge header");
                }
                let raw_cb = u16::from_le_bytes([bytes[pos], bytes[pos + 1]]);
                pos += 2;
                if (raw_cb & 0x8000) != 0 {
                    if bytes.len().saturating_sub(pos) < 22 {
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
                    if bytes.len().saturating_sub(pos) < 7 {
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
                if bytes.len().saturating_sub(pos) < 4 {
                    return Err("truncated PhaseLockedTransientPacket header");
                }
                let gain_q16 = u16::from_le_bytes([bytes[pos], bytes[pos + 1]]);
                let bin_cnt = u16::from_le_bytes([bytes[pos + 2], bytes[pos + 3]]) as usize;
                pos += 4;
                if bytes.len().saturating_sub(pos) < bin_cnt.saturating_mul(4) {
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
    let st = 12.0 * (observed_f0_hz / meta_hz).log2();
    if (10.5..=13.5).contains(&st) {
        Some(12)
    } else if (-13.5..=-10.5).contains(&st) {
        Some(-12)
    } else {
        None
    }
}

#[path = "rosetta_swatches_bank_and_tiers.rs"]
mod rosetta_swatches_bank_and_tiers;
pub use rosetta_swatches_bank_and_tiers::*;
