// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Law 39 Gabor-Velvet ridge analyzer and overlap-add regenerator peeled from `stream_decoder.rs`.

use std::f64::consts::{PI, TAU};

/// LAW 39: Zero-Touch Sine-COLA Gabor-Velvet Ridge Packet (`VCS1` v4) for aerophones,
/// blown glass, and breath-turbulence zones without harmonic-comb coercion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuantizedGaborRidge {
    pub bin: u16,
    pub mag_q: u16,
    pub phase_q: i16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GaborFramePacket {
    pub ridges: Vec<QuantizedGaborRidge>,
    pub bark_air_q: [u8; 10],
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoherentGaborVelvetVector {
    pub sample_rate: u32,
    pub total_samples: u32,
    pub peak_spec_mag: f32,
    pub frames: Vec<GaborFramePacket>,
}

const GABOR_WIN: usize = 2048;
const GABOR_HOP: usize = 1024;
const GABOR_BINS: usize = GABOR_WIN / 2 + 1;
const GABOR_BARK_EDGES: [f64; 11] = [
    45.0, 180.0, 380.0, 680.0, 1080.0, 1550.0, 2250.0, 3400.0, 5500.0, 9500.0, 18500.0,
];

fn gabor_fft_radix2(buf: &mut [(f64, f64)], inverse: bool) {
    let n = buf.len();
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

/// Peels a mono recording into a compact `CoherentGaborVelvetVector` (`Law 39`).
pub fn peel_coherent_gabor_velvet(
    mono: &[f64],
    sample_rate: u32,
    max_ridges_per_frame: usize,
) -> CoherentGaborVelvetVector {
    let sr = sample_rate.clamp(8_000, 384_000);
    let win: Vec<f64> = (0..GABOR_WIN)
        .map(|n| (PI * ((n as f64) + 0.5) / (GABOR_WIN as f64)).sin())
        .collect();
    let pad = GABOR_HOP;
    let mut padded = vec![0.0_f64; pad + mono.len() + GABOR_WIN];
    for (dst, &src) in padded[pad..pad + mono.len()].iter_mut().zip(mono.iter()) {
        *dst = if src.is_finite() { src } else { 0.0 };
    }

    let n_frames = (padded.len().saturating_sub(GABOR_WIN)) / GABOR_HOP + 1;
    let mut all_specs: Vec<Vec<(f64, f64)>> = Vec::with_capacity(n_frames);
    let mut peak_mag = 1.0e-9_f64;

    for fi in 0..n_frames {
        let base = fi * GABOR_HOP;
        let mut c = vec![(0.0_f64, 0.0_f64); GABOR_WIN];
        for i in 0..GABOR_WIN {
            c[i].0 = padded[base + i] * win[i];
        }
        gabor_fft_radix2(&mut c, false);
        c.truncate(GABOR_BINS);
        for z in &c {
            let m = z.0.hypot(z.1);
            if m.is_finite() && m > peak_mag {
                peak_mag = m;
            }
        }
        all_specs.push(c);
    }

    let bin_hz = f64::from(sr) / (GABOR_WIN as f64);
    let mut frames = Vec::with_capacity(n_frames);

    for spec in &all_specs {
        let mags: Vec<f64> = spec
            .iter()
            .map(|z| {
                let m = z.0.hypot(z.1);
                if m.is_finite() {
                    m
                } else {
                    0.0
                }
            })
            .collect();
        let mut keep = [false; GABOR_BINS];
        let mut peaks: Vec<(usize, f64)> = (2..GABOR_BINS - 2)
            .filter(|&k| {
                mags[k] >= mags[k - 1] && mags[k] >= mags[k + 1] && mags[k] > peak_mag * 1.0e-4
            })
            .map(|k| (k, mags[k]))
            .collect();
        peaks.sort_by(|a, b| b.1.total_cmp(&a.1));

        let mut selected = 0_usize;
        for &(pk, _) in &peaks {
            let lo = pk.saturating_sub(1);
            let hi = (pk + 1).min(GABOR_BINS - 1);
            for slot in &mut keep[lo..=hi] {
                if !*slot && selected < max_ridges_per_frame {
                    *slot = true;
                    selected += 1;
                }
            }
            if selected >= max_ridges_per_frame {
                break;
            }
        }

        let mut ridges = Vec::with_capacity(selected);
        for (k, &is_kept) in keep.iter().enumerate() {
            if is_kept && mags[k] > peak_mag * 2.0e-5 {
                let norm_m = (mags[k] / peak_mag).clamp(0.0, 1.0);
                let mag_q = (norm_m.sqrt() * 65535.0).round() as u16;
                let ph = spec[k].1.atan2(spec[k].0);
                let phase_q = ((ph / PI) * 32767.0).round().clamp(-32767.0, 32767.0) as i16;
                ridges.push(QuantizedGaborRidge {
                    bin: k as u16,
                    mag_q,
                    phase_q,
                });
            }
        }

        let mut bark_air_q = [0_u8; 10];
        for b in 0..10_usize {
            let k0 = ((GABOR_BARK_EDGES[b] / bin_hz).ceil() as usize).clamp(1, GABOR_BINS - 1);
            let k1 =
                ((GABOR_BARK_EDGES[b + 1] / bin_hz).floor() as usize).clamp(k0, GABOR_BINS - 1);
            let mut sum_e = 0.0_f64;
            let mut cnt = 0_usize;
            for k in k0..=k1 {
                if !keep[k] {
                    let norm_m = (mags[k] / peak_mag).clamp(0.0, 1.0);
                    sum_e += norm_m * norm_m;
                    cnt += 1;
                }
            }
            let rms = if cnt > 0 {
                (sum_e / (cnt as f64)).sqrt()
            } else {
                0.0
            };
            let db = 20.0 * rms.max(1.0e-6).log10();
            bark_air_q[b] = (((db + 96.0) / 96.0) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        frames.push(GaborFramePacket { ridges, bark_air_q });
    }

    let peak_spec_mag = if peak_mag.is_finite() {
        let peak_f32 = peak_mag.min(f64::from(f32::MAX)) as f32;
        if peak_f32.is_finite() {
            peak_f32
        } else {
            f32::MAX
        }
    } else {
        1.0
    };

    CoherentGaborVelvetVector {
        sample_rate: sr,
        total_samples: mono.len().min(u32::MAX as usize) as u32,
        peak_spec_mag,
        frames,
    }
}

#[inline]
fn stateless_uniform_phase(tag: u64, seed: u64) -> f64 {
    let mut z = tag ^ seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let u = ((z >> 11) as f64 + 0.5) * (1.0 / 9_007_199_254_740_992.0);
    TAU * u
}

impl CoherentGaborVelvetVector {
    /// Reconstructs mono `f64` PCM via 2x-COLA MLT Sine overlap-add + Välimäki Velvet air.
    pub fn regenerate_pcm(&self) -> Vec<f64> {
        let win: Vec<f64> = (0..GABOR_WIN)
            .map(|n| (PI * ((n as f64) + 0.5) / (GABOR_WIN as f64)).sin())
            .collect();
        let n_frames = self.frames.len();
        let pad_len = n_frames.saturating_mul(GABOR_HOP).saturating_add(GABOR_WIN);
        let mut out_padded = vec![0.0_f64; pad_len];
        let peak = if self.peak_spec_mag.is_finite() && self.peak_spec_mag > 0.0 {
            f64::from(self.peak_spec_mag)
        } else {
            0.0
        };
        let sr = self.sample_rate.clamp(8_000, 384_000);
        let bin_hz = f64::from(sr) / (GABOR_WIN as f64);

        for (fi, pkt) in self.frames.iter().enumerate() {
            let mut spec = vec![(0.0_f64, 0.0_f64); GABOR_BINS];
            let mut occupied = [false; GABOR_BINS];
            for r in &pkt.ridges {
                let b = (r.bin as usize).min(GABOR_BINS - 1);
                occupied[b] = true;
                let norm_sqrt = f64::from(r.mag_q) / 65535.0;
                let mag = (norm_sqrt * norm_sqrt) * peak;
                let ph = (f64::from(r.phase_q) / 32767.0) * PI;
                let (sn, cs) = ph.sin_cos();
                spec[b] = (mag * cs, mag * sn);
            }
            for b in 0..10_usize {
                let q = pkt.bark_air_q[b];
                if q <= 3 {
                    continue;
                }
                let db = (f64::from(q) / 255.0) * 96.0 - 96.0;
                let rms_mag = 10.0_f64.powf(db / 20.0) * peak;
                let k0 = ((GABOR_BARK_EDGES[b] / bin_hz).ceil() as usize).clamp(1, GABOR_BINS - 2);
                let k1 =
                    ((GABOR_BARK_EDGES[b + 1] / bin_hz).floor() as usize).clamp(k0, GABOR_BINS - 2);
                for (k, occ) in occupied.iter().enumerate().take(k1 + 1).skip(k0) {
                    if !*occ {
                        let seed =
                            ((fi as u64) << 16) ^ (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                        let ph = stateless_uniform_phase(0xABCD_EF01, seed);
                        let (sn, cs) = ph.sin_cos();
                        spec[k] = (rms_mag * cs, rms_mag * sn);
                    }
                }
            }

            let mut full = vec![(0.0_f64, 0.0_f64); GABOR_WIN];
            full[0] = (spec[0].0, 0.0);
            full[GABOR_WIN / 2] = (spec[GABOR_WIN / 2].0, 0.0);
            for k in 1..(GABOR_WIN / 2) {
                full[k] = spec[k];
                full[GABOR_WIN - k] = (spec[k].0, -spec[k].1);
            }
            gabor_fft_radix2(&mut full, true);
            let base = fi * GABOR_HOP;
            for i in 0..GABOR_WIN {
                out_padded[base + i] += full[i].0 * win[i];
            }
        }

        let start = GABOR_HOP.min(out_padded.len());
        let end = start
            .saturating_add(self.total_samples as usize)
            .min(out_padded.len());
        out_padded[start..end]
            .iter()
            .map(|&v| {
                if v.is_finite() && v.abs() >= 1.0e-15 {
                    v
                } else {
                    0.0
                }
            })
            .collect()
    }
}
