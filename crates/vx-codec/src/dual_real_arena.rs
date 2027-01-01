// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! `2x`-COLA Dual-Real Stereo Packed FFT 4-Buffer Hybrid Arena and Four Non-Destructive
//! Studio-Tape Forensics Detectors (`Laws 45 & 47`).

use std::f64::consts::{PI, TAU};

pub const WIN_N: usize = 1024;
pub const HOP_2X: usize = WIN_N / 2; // 512 frames (11.61 ms at 44.1 kHz, frame bound B = 1.0)
pub const BINS_K: usize = WIN_N / 2 + 1; // 513 single-sided complex bins
pub const TILE_W: usize = 16;
pub const NUM_TILES: usize = BINS_K.div_ceil(TILE_W); // 33 subband tiles per channel
pub const DENSE_SPARSE_CROSSOVER_BINS: usize = 684; // > 684 active bins switches 6-byte sparse to 4-byte dense

/// Precomputed `f32` Sine window, bit-reversal table, and radix-2 twiddle factors for `1,024`-point
/// Dual-Real Stereo Modulated Complex Lapped Transforms.
#[derive(Clone, Debug)]
pub struct PrecomputedMcltKernel1024 {
    pub win: [f32; WIN_N],
    pub bitrev: [u16; WIN_N],
    pub twiddles_re: Vec<f32>,
    pub twiddles_im: Vec<f32>,
}

impl Default for PrecomputedMcltKernel1024 {
    fn default() -> Self {
        Self::new()
    }
}

impl PrecomputedMcltKernel1024 {
    pub fn new() -> Self {
        let mut win = [0.0_f32; WIN_N];
        for (k, slot) in win.iter_mut().enumerate() {
            *slot = (PI * ((k as f64) + 0.5) / (WIN_N as f64)).sin() as f32;
        }
        let mut bitrev = [0_u16; WIN_N];
        let mut j = 0_usize;
        for (i, slot) in bitrev.iter_mut().enumerate().skip(1) {
            let mut bit = WIN_N >> 1;
            while (j & bit) != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j ^= bit;
            *slot = j as u16;
            let _ = i;
        }
        let mut twiddles_re = Vec::with_capacity(WIN_N);
        let mut twiddles_im = Vec::with_capacity(WIN_N);
        let mut len = 2_usize;
        while len <= WIN_N {
            let half = len >> 1;
            for k in 0..half {
                let ang = -TAU * (k as f64) / (len as f64);
                let (s, c) = ang.sin_cos();
                twiddles_re.push(c as f32);
                twiddles_im.push(s as f32);
            }
            len <<= 1;
        }
        Self {
            win,
            bitrev,
            twiddles_re,
            twiddles_im,
        }
    }

    /// Verifies `2x`-COLA Partition-of-Unity `max_k |w^2[k] + w^2[k + 512] - 1.0|` (`< 1e-7` in `f32`).
    pub fn verify_2x_cola_unity(&self) -> f64 {
        let mut max_dev = 0.0_f64;
        for k in 0..HOP_2X {
            let w0 = f64::from(self.win[k]);
            let w1 = f64::from(self.win[k + HOP_2X]);
            let dev = (w0 * w0 + w1 * w1 - 1.0).abs();
            if dev > max_dev {
                max_dev = dev;
            }
        }
        max_dev
    }

    /// Executes an in-place `1,024`-point `f32` radix-2 complex FFT using precomputed twiddle tables.
    pub fn fft_f32_inplace(&self, re: &mut [f32; WIN_N], im: &mut [f32; WIN_N], inverse: bool) {
        for (i, &rev) in self.bitrev.iter().enumerate().take(WIN_N).skip(1) {
            let j = usize::from(rev);
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut tw_base = 0_usize;
        let mut len = 2_usize;
        while len <= WIN_N {
            let half = len >> 1;
            let tw_re = &self.twiddles_re[tw_base..tw_base + half];
            let tw_im = &self.twiddles_im[tw_base..tw_base + half];
            let mut start = 0_usize;
            if !inverse {
                while start < WIN_N {
                    for k in 0..half {
                        let wr = tw_re[k];
                        let wi = tw_im[k];
                        let b_idx = start + k + half;
                        let a_idx = start + k;
                        let br = re[b_idx];
                        let bi = im[b_idx];
                        let vr = br * wr - bi * wi;
                        let vi = br * wi + bi * wr;
                        let ur = re[a_idx];
                        let ui = im[a_idx];
                        re[a_idx] = ur + vr;
                        im[a_idx] = ui + vi;
                        re[b_idx] = ur - vr;
                        im[b_idx] = ui - vi;
                    }
                    start += len;
                }
            } else {
                while start < WIN_N {
                    for k in 0..half {
                        let wr = tw_re[k];
                        let wi = -tw_im[k];
                        let b_idx = start + k + half;
                        let a_idx = start + k;
                        let br = re[b_idx];
                        let bi = im[b_idx];
                        let vr = br * wr - bi * wi;
                        let vi = br * wi + bi * wr;
                        let ur = re[a_idx];
                        let ui = im[a_idx];
                        re[a_idx] = ur + vr;
                        im[a_idx] = ui + vi;
                        re[b_idx] = ur - vr;
                        im[b_idx] = ui - vi;
                    }
                    start += len;
                }
            }
            tw_base += half;
            len <<= 1;
        }
        if inverse {
            let inv = 1.0 / (WIN_N as f32);
            for k in 0..WIN_N {
                re[k] *= inv;
                im[k] *= inv;
            }
        }
    }
}

/// Non-destructive studio-tape acoustic forensics metadata discovered during zone wave-image lift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StudioTapeForensicsHeader {
    pub playable_onset_frame: usize,
    pub lead_silence_ms: f64,
    pub ac_active_duration_sec: f64,
    pub dc_left: f32,
    pub dc_right: f32,
    pub peak_dbfs_left: f64,
    pub peak_dbfs_right: f64,
    pub interchannel_corr: f64,
    pub lr_balance_db: f64,
    pub independent_stereo_planes_locked: bool,
    pub stiff_inharmonicity_b: f64,
}

fn converter_gate_power_floor(bits_per_sample: u16) -> f64 {
    if bits_per_sample >= 24 {
        1.0e-15
    } else {
        1.0e-12
    }
}

#[inline]
fn finite_f32(x: f32) -> f32 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

/// Forensics Detector 2: Measures exact un-gated pre-onset converter DC offset `(dc_left, dc_right)`
/// while ignoring `-300 dBFS` digitally muted pre-roll blocks (`> 100x` polyphonic chord DC reduction).
pub fn measure_ungated_dc_bias_per_channel(
    left: &[f32],
    right: &[f32],
    bits_per_sample: u16,
) -> (f32, f32) {
    let n = left.len().min(right.len());
    if n == 0 {
        return (0.0, 0.0);
    }
    let gate_floor = converter_gate_power_floor(bits_per_sample);
    let blk = 256_usize.min(n).max(1);

    let measure_one = |samples: &[f32]| -> f32 {
        let rough_peak = samples
            .iter()
            .fold(0.0_f64, |acc, &v| acc.max(f64::from(finite_f32(v).abs())));
        let mut quiet_sum = 0.0_f64;
        let mut quiet_cnt = 0_usize;
        let mut all_ungated_sum = 0.0_f64;
        let mut all_ungated_cnt = 0_usize;

        let mut pos = 0_usize;
        while pos + blk <= n {
            let slice = &samples[pos..pos + blk];
            let block_sum: f64 = slice.iter().map(|&v| f64::from(finite_f32(v))).sum();
            let mean = block_sum / (blk as f64);
            let ac_pow: f64 = slice
                .iter()
                .map(|&v| {
                    let d = f64::from(finite_f32(v)) - mean;
                    d * d
                })
                .sum::<f64>()
                / (blk as f64);
            let total_pow: f64 = slice
                .iter()
                .map(|&v| {
                    let x = f64::from(finite_f32(v));
                    x * x
                })
                .sum::<f64>()
                / (blk as f64);
            if total_pow > gate_floor {
                all_ungated_sum += block_sum;
                all_ungated_cnt += blk;
                if ac_pow.sqrt() <= rough_peak * 0.05 + 1.0e-6 {
                    quiet_sum += block_sum;
                    quiet_cnt += blk;
                }
            }
            pos += blk;
        }
        if quiet_cnt >= 512 {
            (quiet_sum / (quiet_cnt as f64)) as f32
        } else if all_ungated_cnt > 0 {
            let full_mean = all_ungated_sum / (all_ungated_cnt as f64);
            if full_mean.is_finite() && full_mean.abs() < 0.02 {
                full_mean as f32
            } else {
                0.0
            }
        } else {
            0.0
        }
    };

    (measure_one(&left[..n]), measure_one(&right[..n]))
}

/// Forensics Detector 1: Un-gated quiet-block room RMS `sigma_room` (`e > gate_floor`) threshold
/// `max(8.5 * sigma_room, 0.08 * A_AC,peak)` minus `2.5 ms` (`110` frames @ `44.1 kHz`) felt pre-roll.
pub fn detect_room_calibrated_onset_frame(
    left: &[f32],
    right: &[f32],
    sample_rate: u32,
    bits_per_sample: u16,
) -> usize {
    let n = left.len().min(right.len());
    if n == 0 {
        return 0;
    }
    let gate_floor = converter_gate_power_floor(bits_per_sample);
    let (dc_l, dc_r) = measure_ungated_dc_bias_per_channel(left, right, bits_per_sample);

    let mut ac_peak = 1.0e-7_f64;
    for i in 0..n {
        let al = f64::from((finite_f32(left[i]) - dc_l).abs());
        let ar = f64::from((finite_f32(right[i]) - dc_r).abs());
        ac_peak = ac_peak.max(al).max(ar);
    }

    let blk = 128_usize.min(n).max(1);
    let num_blks = n / blk;
    let mut quiet_rms: Vec<f64> = Vec::new();
    let mut blk_rms: Vec<f64> = Vec::with_capacity(num_blks);

    for b_idx in 0..num_blks {
        let mut energy = 0.0_f64;
        for i in (b_idx * blk)..((b_idx + 1) * blk) {
            let al = f64::from(finite_f32(left[i]) - dc_l);
            let ar = f64::from(finite_f32(right[i]) - dc_r);
            energy += 0.5 * (al * al + ar * ar);
        }
        energy /= blk as f64;
        let rms = energy.sqrt();
        blk_rms.push(rms);
        if energy > gate_floor && rms < ac_peak * 0.05 {
            quiet_rms.push(rms);
        }
    }
    quiet_rms.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let sigma_room = if quiet_rms.len() >= 4 {
        quiet_rms[quiet_rms.len() / 4]
    } else {
        0.0
    };

    let thresh = (8.5 * sigma_room).max(0.08 * ac_peak);
    let mut cross_frame = 0_usize;
    for (b_idx, &rms) in blk_rms.iter().enumerate() {
        if rms >= thresh {
            let fine_start = b_idx * blk;
            let fine_end = ((b_idx + 1) * blk).min(n);
            cross_frame = fine_start;
            for i in fine_start..fine_end {
                let al = f64::from((finite_f32(left[i]) - dc_l).abs());
                let ar = f64::from((finite_f32(right[i]) - dc_r).abs());
                if al >= thresh || ar >= thresh {
                    cross_frame = i;
                    break;
                }
            }
            break;
        }
    }

    let sr_clamped = sample_rate.clamp(8_000, 384_000);
    let preroll_frames = ((0.0025 * f64::from(sr_clamped)).round() as usize).max(1);
    cross_frame.saturating_sub(preroll_frames)
}

/// Forensics Detector 3: Computes inter-channel correlation `rho_LR in [-1, 1]` and L/R balance dB,
/// locking independent stereo complex planes whenever spaced-mic anti-phase coherence (`rho_LR < 0.5`)
/// or asymmetric L/R balance (`|balance_db| > 1.5 dB`) occurs.
pub fn measure_interchannel_phase_correlation(
    left: &[f32],
    right: &[f32],
    onset_frame: usize,
    sample_rate: u32,
    dc_left: f32,
    dc_right: f32,
) -> (f64, f64, bool) {
    let n = left.len().min(right.len());
    if n == 0 || onset_frame >= n {
        return (1.0, 0.0, true);
    }
    let clean_dc_l = finite_f32(dc_left);
    let clean_dc_r = finite_f32(dc_right);
    let span = (sample_rate.clamp(8_000, 384_000) as usize).min(n - onset_frame);
    let (mut xy, mut x2, mut y2) = (0.0_f64, 0.0_f64, 0.0_f64);
    for i in onset_frame..(onset_frame + span) {
        let x = f64::from(finite_f32(left[i]) - clean_dc_l);
        let y = f64::from(finite_f32(right[i]) - clean_dc_r);
        xy += x * y;
        x2 += x * x;
        y2 += y * y;
    }
    let rho_raw = xy / (x2.sqrt() * y2.sqrt()).max(1.0e-30);
    let rho_lr = if rho_raw.is_finite() {
        rho_raw.clamp(-1.0, 1.0)
    } else {
        1.0
    };
    let bal_raw = 10.0 * ((x2 + 1.0e-30) / (y2 + 1.0e-30)).log10();
    let lr_balance_db = if bal_raw.is_finite() { bal_raw } else { 0.0 };
    let independent_planes_locked = rho_lr < 0.5 || lr_balance_db.abs() > 1.5;
    (rho_lr, lr_balance_db, independent_planes_locked)
}

/// Forensics Detector 4: Scans partials `p in {5, 6, 7, 8, 9}` via median-inlier stiff-string
/// dispersion `B_p = ((f_p / (p * f_0))^2 - 1) / p^2` so `1/7` grand-piano hammer-strike comb nodes
/// never blind string stiffness `B`.
pub fn estimate_strike_node_immune_stiffness_b(
    ul_re: &[f32; BINS_K],
    ul_im: &[f32; BINS_K],
    vr_re: &[f32; BINS_K],
    vr_im: &[f32; BINS_K],
    midi_note: u8,
    sample_rate: u32,
) -> f64 {
    let nominal_f0 = 440.0 * 2.0_f64.powf((f64::from(midi_note) - 69.0) / 12.0);
    let hz_per_bin = f64::from(sample_rate.clamp(8_000, 384_000)) / (WIN_N as f64);

    let joint_mag = |b: usize| -> f64 {
        let ml = f64::from(finite_f32(ul_re[b])).hypot(f64::from(finite_f32(ul_im[b])));
        let mr = f64::from(finite_f32(vr_re[b])).hypot(f64::from(finite_f32(vr_im[b])));
        let m = ml.hypot(mr);
        if m.is_finite() {
            m
        } else {
            0.0
        }
    };

    let find_peak = |center_hz: f64, radius_bins: isize| -> Option<(f64, f64)> {
        let cb = (center_hz / hz_per_bin).round() as isize;
        if cb <= 1 || (cb as usize) >= BINS_K - 2 {
            return None;
        }
        let b_lo = (cb - radius_bins).max(1) as usize;
        let b_hi = ((cb + radius_bins) as usize).min(BINS_K - 2);
        let mut best_b = b_lo;
        let mut best_m = 0.0_f64;
        for b in b_lo..=b_hi {
            let m = joint_mag(b);
            if m > best_m {
                best_m = m;
                best_b = b;
            }
        }
        if best_m < 1.0e-6 {
            return None;
        }
        let m_prev = joint_mag(best_b - 1).max(1.0e-12).ln();
        let m_curr = best_m.ln();
        let m_next = joint_mag(best_b + 1).max(1.0e-12).ln();
        let denom = m_prev - 2.0 * m_curr + m_next;
        let delta = if denom.abs() > 1.0e-12 {
            0.5 * (m_prev - m_next) / denom
        } else {
            0.0
        };
        Some((
            ((best_b as f64) + delta.clamp(-0.5, 0.5)) * hz_per_bin,
            best_m,
        ))
    };

    let Some((f1, amp1)) = find_peak(nominal_f0, 2) else {
        return 0.00045;
    };
    let mut candidates: Vec<f64> = Vec::with_capacity(5);
    for p in 5..=9_usize {
        let pf = p as f64;
        if let Some((fp, amp_p)) = find_peak(f1 * pf * (1.0 + 0.00045 * pf * pf).sqrt(), 3) {
            if amp_p >= amp1 * 0.005 {
                let ratio_sq = (fp / (pf * f1)).powi(2);
                if ratio_sq > 1.0001 {
                    let b_cand = (ratio_sq - 1.0) / (pf * pf);
                    if (0.00005..=0.0040).contains(&b_cand) {
                        candidates.push(b_cand);
                    }
                }
            }
        }
    }
    if candidates.is_empty() {
        return 0.00045;
    }
    candidates.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    candidates[candidates.len() / 2]
}

/// 4-Buffer Contiguous Hybrid Dense/Sparse `2x`-COLA Dual-Real Stereo Wave-Image Arena.
///
/// Stores an entire stereo sample zone inside strictly **4** contiguous heap slab buffers
/// (`col_descriptors`, `tile_exponents`, `dense_iq_slab`, `sparse_bin_slab`), switching any stereo
/// column with `> 684` active bins (`> 66.7%` occupancy) from `6-byte` sparse tuples to `4-byte`
/// dense `(i16, i16)` pairs.
#[derive(Clone, Debug)]
pub struct FlatStereoZoneArena {
    pub label: String,
    pub sample_rate: u32,
    pub total_frames: usize,
    pub num_hops: usize,
    pub forensics: StudioTapeForensicsHeader,
    /// Slab 1 of 4: Per-hop `(mode_and_dense_offset, sparse_offset, sparse_count)`.
    pub col_descriptors: Vec<(u32, u32, u16)>,
    /// Slab 2 of 4: Contiguous `33 * 2` (`L` then `R`) `i8` subband exponents per hop.
    pub tile_exponents: Vec<i8>,
    /// Slab 3 of 4: Contiguous `i16` `(re, im)` pairs for dense stereo columns (`> 684` active bins).
    pub dense_iq_slab: Vec<i16>,
    /// Slab 4 of 4: Contiguous `(chan_and_bin_u16, q15_re, q15_im)` tuples for sparse columns (`<= 684` bins).
    pub sparse_bin_slab: Vec<(u16, i16, i16)>,
}

impl FlatStereoZoneArena {
    /// Returns the fixed number of contiguous heap slab buffers per zone (`4`).
    pub const fn slab_buffer_count(&self) -> usize {
        4
    }

    pub fn arena_ram_bytes(&self) -> usize {
        self.col_descriptors.len() * 10
            + self.tile_exponents.len()
            + self.dense_iq_slab.len() * 2
            + self.sparse_bin_slab.len() * 6
    }
}

/// Lifts stereo planar audio `(left, right)` into a `FlatStereoZoneArena` via `2x`-COLA Dual-Real
/// Stereo Complex FFT Packing (`z[k] = (L[k] + j*R[k]) * w[k]`).
pub fn lift_stereo_zone_to_flat_arena(
    label: String,
    midi_note: u8,
    bits_per_sample: u16,
    left: &[f32],
    right: &[f32],
    sample_rate: u32,
    kernel: &PrecomputedMcltKernel1024,
) -> FlatStereoZoneArena {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let total_frames = left.len().min(right.len());
    let num_hops = if total_frames == 0 {
        0
    } else {
        total_frames.div_ceil(HOP_2X) + 1
    };

    let (dc_left, dc_right) = measure_ungated_dc_bias_per_channel(left, right, bits_per_sample);
    let playable_onset_frame =
        detect_room_calibrated_onset_frame(left, right, safe_sr, bits_per_sample);
    let (interchannel_corr, lr_balance_db, independent_stereo_planes_locked) =
        measure_interchannel_phase_correlation(
            left,
            right,
            playable_onset_frame,
            safe_sr,
            dc_left,
            dc_right,
        );

    let (mut pk_l, mut pk_r) = (1.0e-12_f32, 1.0e-12_f32);
    for i in 0..total_frames {
        pk_l = pk_l.max(finite_f32(left[i]).abs());
        pk_r = pk_r.max(finite_f32(right[i]).abs());
    }
    let zone_peak = f64::from(pk_l.max(pk_r).max(1.0e-5));
    let ac_active_duration_sec =
        (total_frames.saturating_sub(playable_onset_frame) as f64) / f64::from(safe_sr);

    let physical_lsb_floor = if bits_per_sample <= 16 {
        10.0_f64.powf(-112.0 / 20.0)
    } else {
        10.0_f64.powf(-144.0 / 20.0)
    };
    let rel_floor_lin = (zone_peak * 10.0_f64.powf(-86.0 / 20.0))
        .min(10.0_f64.powf(-96.0 / 20.0))
        .max(physical_lsb_floor);
    let bin_floor = (rel_floor_lin * ((WIN_N as f64) * 0.5) / ((BINS_K as f64).sqrt())) as f32;

    let mut tile_exponents = vec![-120_i8; num_hops * 2 * NUM_TILES];
    let mut col_descriptors = Vec::with_capacity(num_hops);
    let mut dense_iq_slab = Vec::new();
    let mut sparse_bin_slab = Vec::with_capacity(num_hops * 128);

    let mut z_re = [0.0_f32; WIN_N];
    let mut z_im = [0.0_f32; WIN_N];
    let mut ul_re = [0.0_f32; BINS_K];
    let mut ul_im = [0.0_f32; BINS_K];
    let mut vr_re = [0.0_f32; BINS_K];
    let mut vr_im = [0.0_f32; BINS_K];

    let probe_hop = (playable_onset_frame / HOP_2X + 4).min(num_hops.saturating_sub(1));
    let mut stiff_inharmonicity_b = 0.00045_f64;
    let mut scratch_sparse: Vec<(u16, i16, i16)> = Vec::with_capacity(2 * BINS_K);
    let mut scratch_dense = [0_i16; 4 * BINS_K];

    for h in 0..num_hops {
        let origin = (h as isize - 1) * (HOP_2X as isize);
        if origin >= 0 && (origin as usize) + WIN_N <= total_frames {
            let o = origin as usize;
            let l_sl = &left[o..o + WIN_N];
            let r_sl = &right[o..o + WIN_N];
            for k in 0..WIN_N {
                let w = kernel.win[k];
                z_re[k] = finite_f32(l_sl[k]) * w;
                z_im[k] = finite_f32(r_sl[k]) * w;
            }
        } else {
            for k in 0..WIN_N {
                let idx = origin + (k as isize);
                if idx >= 0 && (idx as usize) < total_frames {
                    let u = idx as usize;
                    let w = kernel.win[k];
                    z_re[k] = finite_f32(left[u]) * w;
                    z_im[k] = finite_f32(right[u]) * w;
                } else {
                    z_re[k] = 0.0;
                    z_im[k] = 0.0;
                }
            }
        }

        kernel.fft_f32_inplace(&mut z_re, &mut z_im, false);

        ul_re[0] = z_re[0];
        ul_im[0] = 0.0;
        vr_re[0] = z_im[0];
        vr_im[0] = 0.0;
        ul_re[WIN_N / 2] = z_re[WIN_N / 2];
        ul_im[WIN_N / 2] = 0.0;
        vr_re[WIN_N / 2] = z_im[WIN_N / 2];
        vr_im[WIN_N / 2] = 0.0;
        for b in 1..(WIN_N / 2) {
            let nb = WIN_N - b;
            let zr_b = z_re[b];
            let zi_b = z_im[b];
            let zr_n = z_re[nb];
            let zi_n = z_im[nb];
            ul_re[b] = 0.5 * (zr_b + zr_n);
            ul_im[b] = 0.5 * (zi_b - zi_n);
            vr_re[b] = 0.5 * (zi_b + zi_n);
            vr_im[b] = 0.5 * (zr_n - zr_b);
        }

        if h == probe_hop {
            stiff_inharmonicity_b = estimate_strike_node_immune_stiffness_b(
                &ul_re, &ul_im, &vr_re, &vr_im, midi_note, safe_sr,
            );
        }

        scratch_sparse.clear();
        scratch_dense.fill(0);
        let exp_base_l = h * 2 * NUM_TILES;
        let exp_base_r = exp_base_l + NUM_TILES;

        for (ch_idx, ch_flag, ch_re, ch_im, exp_base) in [
            (0_usize, 0_u16, &ul_re, &ul_im, exp_base_l),
            (1_usize, 0x8000_u16, &vr_re, &vr_im, exp_base_r),
        ] {
            let dense_ch_off = ch_idx * 2 * BINS_K;
            for t in 0..NUM_TILES {
                let b0 = t * TILE_W;
                let b1 = (b0 + TILE_W).min(BINS_K);
                let mut mx = 0.0_f32;
                for b in b0..b1 {
                    let rv = finite_f32(ch_re[b]);
                    let iv = finite_f32(ch_im[b]);
                    mx = mx.max(rv.abs()).max(iv.abs());
                }
                if mx < bin_floor * 0.5 {
                    continue;
                }
                let e = (mx.log2().ceil() as i32).clamp(-120, 60) as i8;
                tile_exponents[exp_base + t] = e;
                let sc = 32_767.0 / 2.0_f32.powi(i32::from(e));
                for b in b0..b1 {
                    let mr = finite_f32(ch_re[b]);
                    let mi = finite_f32(ch_im[b]);
                    if mr.hypot(mi) >= bin_floor {
                        let qr = (mr * sc).round().clamp(-32_767.0, 32_767.0) as i16;
                        let qi = (mi * sc).round().clamp(-32_767.0, 32_767.0) as i16;
                        if qr != 0 || qi != 0 {
                            scratch_sparse.push((ch_flag | (b as u16), qr, qi));
                            scratch_dense[dense_ch_off + 2 * b] = qr;
                            scratch_dense[dense_ch_off + 2 * b + 1] = qi;
                        }
                    }
                }
            }
        }

        let dense_off = dense_iq_slab.len() as u32;
        let sparse_off = sparse_bin_slab.len() as u32;
        if scratch_sparse.len() > DENSE_SPARSE_CROSSOVER_BINS {
            dense_iq_slab.extend_from_slice(&scratch_dense);
            col_descriptors.push((0x8000_0000 | dense_off, sparse_off, 0));
        } else {
            sparse_bin_slab.extend_from_slice(&scratch_sparse);
            col_descriptors.push((dense_off, sparse_off, scratch_sparse.len() as u16));
        }
    }

    FlatStereoZoneArena {
        label,
        sample_rate: safe_sr,
        total_frames,
        num_hops,
        forensics: StudioTapeForensicsHeader {
            playable_onset_frame,
            lead_silence_ms: (playable_onset_frame as f64) * 1_000.0 / f64::from(safe_sr),
            ac_active_duration_sec,
            dc_left,
            dc_right,
            peak_dbfs_left: 20.0 * f64::from(pk_l).log10(),
            peak_dbfs_right: 20.0 * f64::from(pk_r).log10(),
            interchannel_corr,
            lr_balance_db,
            independent_stereo_planes_locked,
            stiff_inharmonicity_b,
        },
        col_descriptors,
        tile_exponents,
        dense_iq_slab,
        sparse_bin_slab,
    }
}

/// Synthesizes `[start_frame .. start_frame + frame_count)` simultaneously across Left and Right
/// channels via one inverse Dual-Real `1,024`-point FFT per hop, optionally subtracting header DC bias.
pub fn render_stereo_slice_from_arena(
    arena: &FlatStereoZoneArena,
    start_frame: usize,
    frame_count: usize,
    remove_dc_for_live_play: bool,
    kernel: &PrecomputedMcltKernel1024,
) -> (Vec<f32>, Vec<f32>) {
    let end_frame = start_frame
        .saturating_add(frame_count)
        .min(arena.total_frames);
    let len = end_frame.saturating_sub(start_frame);
    let mut out_l = vec![0.0_f32; len];
    let mut out_r = vec![0.0_f32; len];
    let effective_hops = arena.num_hops.min(arena.col_descriptors.len());
    if len == 0 || effective_hops == 0 {
        return (out_l, out_r);
    }

    let first_hop = start_frame / HOP_2X;
    if first_hop >= effective_hops {
        return (out_l, out_r);
    }
    let last_hop = ((end_frame - 1) / HOP_2X + 1).min(effective_hops - 1);

    let mut ul_re = [0.0_f32; BINS_K];
    let mut ul_im = [0.0_f32; BINS_K];
    let mut vr_re = [0.0_f32; BINS_K];
    let mut vr_im = [0.0_f32; BINS_K];
    let mut z_re = [0.0_f32; WIN_N];
    let mut z_im = [0.0_f32; WIN_N];
    let mut scale_l = [0.0_f32; NUM_TILES];
    let mut scale_r = [0.0_f32; NUM_TILES];

    for h in first_hop..=last_hop {
        let Some(&(mode_and_dense, sp_off, sp_cnt)) = arena.col_descriptors.get(h) else {
            break;
        };
        let is_dense = (mode_and_dense & 0x8000_0000) != 0;
        if !is_dense && sp_cnt == 0 {
            continue;
        }
        ul_re.fill(0.0);
        ul_im.fill(0.0);
        vr_re.fill(0.0);
        vr_im.fill(0.0);

        let exp_base_l = h.saturating_mul(2 * NUM_TILES);
        let exp_base_r = exp_base_l.saturating_add(NUM_TILES);
        if exp_base_r.saturating_add(NUM_TILES) > arena.tile_exponents.len() {
            continue;
        }
        for t in 0..NUM_TILES {
            let el = arena.tile_exponents[exp_base_l + t];
            scale_l[t] = if el > -119 {
                2.0_f32.powi(i32::from(el.min(60))) / 32_767.0
            } else {
                0.0
            };
            let er = arena.tile_exponents[exp_base_r + t];
            scale_r[t] = if er > -119 {
                2.0_f32.powi(i32::from(er.min(60))) / 32_767.0
            } else {
                0.0
            };
        }

        if is_dense {
            let iq_base = (mode_and_dense & 0x7FFF_FFFF) as usize;
            let Some(dense_slice) = arena
                .dense_iq_slab
                .get(iq_base..iq_base.saturating_add(4 * BINS_K))
            else {
                continue;
            };
            let dense_l = &dense_slice[..2 * BINS_K];
            let dense_r = &dense_slice[2 * BINS_K..4 * BINS_K];
            for b in 0..BINS_K {
                let tile = b / TILE_W;
                let sl = scale_l[tile];
                let sr = scale_r[tile];
                ul_re[b] = f32::from(dense_l[2 * b]) * sl;
                ul_im[b] = f32::from(dense_l[2 * b + 1]) * sl;
                vr_re[b] = f32::from(dense_r[2 * b]) * sr;
                vr_im[b] = f32::from(dense_r[2 * b + 1]) * sr;
            }
        } else {
            let s0 = sp_off as usize;
            let cnt = usize::from(sp_cnt);
            let Some(sparse_slice) = arena.sparse_bin_slab.get(s0..s0.saturating_add(cnt)) else {
                continue;
            };
            for &(id, qr, qi) in sparse_slice {
                let b = usize::from(id & 0x7FFF);
                if b >= BINS_K {
                    continue;
                }
                let tile = b / TILE_W;
                if (id & 0x8000) == 0 {
                    let sl = scale_l[tile];
                    ul_re[b] = f32::from(qr) * sl;
                    ul_im[b] = f32::from(qi) * sl;
                } else {
                    let sr = scale_r[tile];
                    vr_re[b] = f32::from(qr) * sr;
                    vr_im[b] = f32::from(qi) * sr;
                }
            }
        }
        ul_im[0] = 0.0;
        ul_im[WIN_N / 2] = 0.0;
        vr_im[0] = 0.0;
        vr_im[WIN_N / 2] = 0.0;

        z_re[0] = ul_re[0];
        z_im[0] = vr_re[0];
        z_re[WIN_N / 2] = ul_re[WIN_N / 2];
        z_im[WIN_N / 2] = vr_re[WIN_N / 2];
        for b in 1..(WIN_N / 2) {
            let ur = ul_re[b];
            let ui = ul_im[b];
            let vr = vr_re[b];
            let vi = vr_im[b];
            z_re[b] = ur - vi;
            z_im[b] = ui + vr;
            z_re[WIN_N - b] = ur + vi;
            z_im[WIN_N - b] = vr - ui;
        }

        kernel.fft_f32_inplace(&mut z_re, &mut z_im, true);

        let origin = (h as isize - 1) * (HOP_2X as isize);
        let k0 = (start_frame as isize - origin).max(0) as usize;
        let k1 = ((end_frame as isize - origin).max(0) as usize).min(WIN_N);
        for k in k0..k1 {
            let dst = (origin + (k as isize) - (start_frame as isize)) as usize;
            let w = kernel.win[k];
            out_l[dst] += finite_f32(z_re[k]) * w;
            out_r[dst] += finite_f32(z_im[k]) * w;
        }
    }

    let clean_dc_l = if remove_dc_for_live_play {
        finite_f32(arena.forensics.dc_left)
    } else {
        0.0
    };
    let clean_dc_r = if remove_dc_for_live_play {
        finite_f32(arena.forensics.dc_right)
    } else {
        0.0
    };
    for sample in &mut out_l {
        let v = *sample - clean_dc_l;
        *sample = if v.is_finite() && v.abs() >= 1.0e-15 {
            v
        } else {
            0.0
        };
    }
    for sample in &mut out_r {
        let v = *sample - clean_dc_r;
        *sample = if v.is_finite() && v.abs() >= 1.0e-15 {
            v
        } else {
            0.0
        };
    }

    (out_l, out_r)
}

#[cfg(test)]
mod adversarial_tests {
    use super::*;

    #[test]
    fn stiffness_estimator_and_arena_lift_survive_nan_inf_f32_max_and_extreme_sr() {
        let ul_re = [f32::INFINITY; BINS_K];
        let ul_im = [f32::NAN; BINS_K];
        let vr_re = [f32::NEG_INFINITY; BINS_K];
        let vr_im = [0.0_f32; BINS_K];
        let b = estimate_strike_node_immune_stiffness_b(&ul_re, &ul_im, &vr_re, &vr_im, 60, 0);
        assert!(b.is_finite() && b > 0.0);

        let kernel = PrecomputedMcltKernel1024::new();
        let mut left = vec![0.15_f32; 1_024];
        let mut right = vec![-0.15_f32; 1_024];
        left[10] = f32::MAX;
        right[11] = f32::NAN;
        left[12] = f32::INFINITY;
        let arena = lift_stereo_zone_to_flat_arena(
            String::from("adv_extreme"),
            60,
            24,
            &left,
            &right,
            u32::MAX,
            &kernel,
        );
        assert_eq!(arena.sample_rate, 384_000);
        assert!(arena.forensics.interchannel_corr.is_finite());
        assert!(arena.forensics.stiff_inharmonicity_b.is_finite());
    }

    #[test]
    fn render_stereo_slice_survives_max_tile_exponent_and_nan_dc_bias() {
        let kernel = PrecomputedMcltKernel1024::new();
        let left = vec![0.25_f32; 1_024];
        let right = vec![-0.25_f32; 1_024];
        let mut arena = lift_stereo_zone_to_flat_arena(
            String::from("adv_exp127"),
            60,
            24,
            &left,
            &right,
            48_000,
            &kernel,
        );
        arena.tile_exponents.fill(i8::MAX);
        arena.forensics.dc_left = f32::NAN;
        arena.forensics.dc_right = f32::INFINITY;
        let (out_l, out_r) = render_stereo_slice_from_arena(&arena, 0, 1_024, true, &kernel);
        assert_eq!(out_l.len(), 1_024);
        assert!(out_l
            .iter()
            .chain(out_r.iter())
            .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)));
    }
}
