// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Tight Gabor `4x`-COLA Identity Lift, 33-Tile Parseval Block-Floating-Point Quantization,
//! Bounded Ephemeral RAM `LRU`, and Causal `1,024`-Frame First-Block Micro-Burst (`Laws 45–46`).

use std::collections::VecDeque;
use std::f64::consts::{PI, TAU};

use crate::sampler_bridge::DsPreflightError;
use crate::wave_image_mount::{transient_read_planar_frames, VirtualZoneDescriptor};

/// Sub-Haas `4x`-COLA Tight Gabor Wave-Image Frame Parameters (`23.22 ms` window, `5.80 ms` hop at `44.1 kHz`).
pub const WAVE_IMG_WIN: usize = 1024;
pub const WAVE_IMG_HOP: usize = 256;
pub const WAVE_IMG_BINS: usize = WAVE_IMG_WIN / 2 + 1; // 513 single-sided complex bins
pub const BFP_TILE_BINS: usize = 16;
pub const BFP_NUM_TILES: usize = WAVE_IMG_BINS.div_ceil(BFP_TILE_BINS); // 33 tiles

/// In-place power-of-two Cooley-Tukey radix-2 `f64` complex FFT (`inverse = false` forward, `true` inverse).
pub fn fft_radix2_f64_inplace(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len().min(im.len());
    if n == 0 || !n.is_power_of_two() {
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
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2_usize;
    while len <= n {
        let half = len >> 1;
        let ang = sign * TAU / (len as f64);
        let (w_im, w_re) = ang.sin_cos();
        let mut start = 0_usize;
        while start < n {
            let (mut cur_re, mut cur_im) = (1.0_f64, 0.0_f64);
            for k in 0..half {
                let u_re = re[start + k];
                let u_im = im[start + k];
                let v_re = re[start + k + half] * cur_re - im[start + k + half] * cur_im;
                let v_im = re[start + k + half] * cur_im + im[start + k + half] * cur_re;
                re[start + k] = u_re + v_re;
                im[start + k] = u_im + v_im;
                re[start + k + half] = u_re - v_re;
                im[start + k + half] = u_im - v_im;
                let nxt_re = cur_re * w_re - cur_im * w_im;
                cur_im = cur_re * w_im + cur_im * w_re;
                cur_re = nxt_re;
            }
            start += len;
        }
        len <<= 1;
    }
    if inverse {
        let inv = 1.0 / (n as f64);
        for idx in 0..n {
            re[idx] *= inv;
            im[idx] *= inv;
        }
    }
}

/// Malvar Modulated Complex Lapped Transform (`MCLT`) Sine Window:
/// `w[n] = sin(pi * (n + 0.5) / 1024)`. Under `4x` overlap (`H = 256`),
/// `sum_m w^2[n - m*H] == 2.0` identically at every sample index `n`.
pub fn build_malvar_sine_window_1024() -> [f64; WAVE_IMG_WIN] {
    let mut win = [0.0_f64; WAVE_IMG_WIN];
    for (n, slot) in win.iter_mut().enumerate() {
        *slot = (PI * ((n as f64) + 0.5) / (WAVE_IMG_WIN as f64)).sin();
    }
    win
}

/// Verifies `Law 45`: maximum Partition-of-Unity deviation `max_n |sum_m w^2[n - m*H] - 2.0|`.
pub fn verify_tight_gabor_partition_of_unity() -> f64 {
    let win = build_malvar_sine_window_1024();
    let mut max_dev = 0.0_f64;
    for n in 0..WAVE_IMG_HOP {
        let sum_sq = win[n].powi(2)
            + win[n + WAVE_IMG_HOP].powi(2)
            + win[n + 2 * WAVE_IMG_HOP].powi(2)
            + win[n + 3 * WAVE_IMG_HOP].powi(2);
        let dev = (sum_sq - 2.0).abs();
        if dev > max_dev {
            max_dev = dev;
        }
    }
    max_dev
}

/// Ephemeral RAM storage tier for Zero-Judgment 2-D Complex Wave-Image columns (`Law 45`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WaveImageTier {
    /// Full `f32` complex spectrum (`>= 150 dB` SNR, `r >= 0.999999999`).
    TierAFloat32,
    /// `33` `16`-bin subband `i8` tile exponents + `513` `(i16, i16)` mantissas (`>= 90 dB` SNR).
    TierBQ15BlockFloat,
    /// `33` `i8` tile exponents + Parseval-scaled dead-zone sparse tuples clamped at `-112 dBFS`
    /// (`16-bit`) or `-144 dBFS` (`24-bit`) (`>= 78 dB` SNR, `<= -105 dBFS` null residual).
    TierCParsevalSparse {
        bits_per_sample: u16,
        zone_peak_lin: f64,
    },
}

impl WaveImageTier {
    /// Computes the Parseval-scaled single-bin magnitude dead-zone threshold for `TierCParsevalSparse`.
    pub fn parseval_bin_threshold(bits_per_sample: u16, zone_peak_lin: f64) -> f64 {
        let thermal_clamp_db = if bits_per_sample <= 16 {
            -112.0
        } else {
            -144.0
        };
        let peak_db = 20.0 * zone_peak_lin.abs().max(1.0e-7).log10();
        let floor_db = (peak_db - 86.0).min(-96.0).max(thermal_clamp_db);
        10.0_f64.powf(floor_db / 20.0) * ((WAVE_IMG_WIN as f64) * 0.5)
            / ((WAVE_IMG_BINS as f64).sqrt())
    }
}

/// Single `513`-bin complex wave-image column encoded under `Tier A`, `Tier B`, or `Tier C`.
#[derive(Clone, Debug)]
pub enum WaveImageColumn {
    TierAFloat32 {
        re: Vec<f32>,
        im: Vec<f32>,
    },
    TierBQ15BlockFloat {
        tile_log2_exp: Vec<i8>,
        q15_re: Vec<i16>,
        q15_im: Vec<i16>,
    },
    TierCParsevalSparse {
        tile_log2_exp: Vec<i8>,
        active_bins: Vec<(u16, i16, i16)>,
    },
}

impl WaveImageColumn {
    pub fn ram_bytes(&self) -> usize {
        match self {
            Self::TierAFloat32 { re, im } => (re.len() + im.len()) * 4,
            Self::TierBQ15BlockFloat {
                tile_log2_exp,
                q15_re,
                q15_im,
            } => tile_log2_exp.len() + (q15_re.len() + q15_im.len()) * 2,
            Self::TierCParsevalSparse {
                tile_log2_exp,
                active_bins,
            } => tile_log2_exp.len() + active_bins.len() * 6,
        }
    }

    pub fn from_spectrum_tier_a(re: &[f64], im: &[f64]) -> Self {
        let to_clean_f32 = |v: f64| -> f32 {
            if !v.is_finite() || v.abs() < 1.0e-15 {
                0.0
            } else {
                let s = v.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32;
                if s.is_finite() {
                    s
                } else {
                    0.0
                }
            }
        };
        Self::TierAFloat32 {
            re: re
                .iter()
                .take(WAVE_IMG_BINS)
                .map(|&v| to_clean_f32(v))
                .collect(),
            im: im
                .iter()
                .take(WAVE_IMG_BINS)
                .map(|&v| to_clean_f32(v))
                .collect(),
        }
    }

    pub fn from_spectrum_tier_b(re: &[f64], im: &[f64]) -> Self {
        let mut tile_log2_exp = Vec::with_capacity(BFP_NUM_TILES);
        let mut q15_re = vec![0_i16; WAVE_IMG_BINS];
        let mut q15_im = vec![0_i16; WAVE_IMG_BINS];

        for tile_idx in 0..BFP_NUM_TILES {
            let b0 = tile_idx * BFP_TILE_BINS;
            let b1 = (b0 + BFP_TILE_BINS).min(WAVE_IMG_BINS);
            let mut max_abs = 0.0_f64;
            for b in b0..b1 {
                let rv = re.get(b).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
                let iv = im.get(b).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
                max_abs = max_abs.max(rv.abs()).max(iv.abs());
            }
            if max_abs < 1.0e-15 {
                tile_log2_exp.push(-120);
                continue;
            }
            let clamped_exp = (max_abs.log2().ceil() as i32).clamp(-120, 60) as i8;
            tile_log2_exp.push(clamped_exp);
            let scale = 32_767.0 / 2.0_f64.powi(i32::from(clamped_exp));
            for b in b0..b1 {
                let rv = re.get(b).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
                let iv = im.get(b).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
                q15_re[b] = (rv * scale).round().clamp(-32_767.0, 32_767.0) as i16;
                q15_im[b] = (iv * scale).round().clamp(-32_767.0, 32_767.0) as i16;
            }
        }

        Self::TierBQ15BlockFloat {
            tile_log2_exp,
            q15_re,
            q15_im,
        }
    }

    pub fn from_spectrum_tier_c(re: &[f64], im: &[f64], parseval_bin_floor: f64) -> Self {
        let floor = if parseval_bin_floor.is_finite() && parseval_bin_floor >= 0.0 {
            parseval_bin_floor
        } else {
            0.0
        };
        let mut tile_log2_exp = Vec::with_capacity(BFP_NUM_TILES);
        let mut active_bins = Vec::new();

        for tile_idx in 0..BFP_NUM_TILES {
            let b0 = tile_idx * BFP_TILE_BINS;
            let b1 = (b0 + BFP_TILE_BINS).min(WAVE_IMG_BINS);
            let mut max_abs = 0.0_f64;
            for b in b0..b1 {
                let rv = re.get(b).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
                let iv = im.get(b).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
                max_abs = max_abs.max(rv.abs()).max(iv.abs());
            }
            if max_abs < (floor * 0.5).max(1.0e-15) {
                tile_log2_exp.push(-120);
                continue;
            }
            let clamped_exp = (max_abs.log2().ceil() as i32).clamp(-120, 60) as i8;
            tile_log2_exp.push(clamped_exp);
            let scale = 32_767.0 / 2.0_f64.powi(i32::from(clamped_exp));
            for b in b0..b1 {
                let rv = re.get(b).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
                let iv = im.get(b).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
                let mag = rv.hypot(iv);
                if mag >= floor {
                    let qr = (rv * scale).round().clamp(-32_767.0, 32_767.0) as i16;
                    let qi = (iv * scale).round().clamp(-32_767.0, 32_767.0) as i16;
                    if qr != 0 || qi != 0 {
                        active_bins.push((b as u16, qr, qi));
                    }
                }
            }
        }

        Self::TierCParsevalSparse {
            tile_log2_exp,
            active_bins,
        }
    }

    pub fn from_spectrum_with_tier(re: &[f64], im: &[f64], tier: WaveImageTier) -> Self {
        match tier {
            WaveImageTier::TierAFloat32 => Self::from_spectrum_tier_a(re, im),
            WaveImageTier::TierBQ15BlockFloat => Self::from_spectrum_tier_b(re, im),
            WaveImageTier::TierCParsevalSparse {
                bits_per_sample,
                zone_peak_lin,
            } => {
                let safe_peak = if zone_peak_lin.is_finite() && zone_peak_lin > 0.0 {
                    zone_peak_lin
                } else {
                    1.0
                };
                let thresh = WaveImageTier::parseval_bin_threshold(bits_per_sample, safe_peak);
                Self::from_spectrum_tier_c(re, im, thresh)
            }
        }
    }

    pub fn unpack_hermitian_spectrum(&self, out_re: &mut [f64], out_im: &mut [f64]) {
        out_re.fill(0.0);
        out_im.fill(0.0);
        let out_cap = out_re.len().min(out_im.len());
        let bins_cap = WAVE_IMG_BINS.min(out_cap);
        match self {
            Self::TierAFloat32 { re, im } => {
                for b in 0..bins_cap.min(re.len()).min(im.len()) {
                    let rv = re[b];
                    let iv = im[b];
                    out_re[b] = if rv.is_finite() { f64::from(rv) } else { 0.0 };
                    out_im[b] = if iv.is_finite() { f64::from(iv) } else { 0.0 };
                }
            }
            Self::TierBQ15BlockFloat {
                tile_log2_exp,
                q15_re,
                q15_im,
            } => {
                let q_cap = bins_cap.min(q15_re.len()).min(q15_im.len());
                for (tile_idx, &exp) in tile_log2_exp.iter().enumerate() {
                    if exp <= -119 {
                        continue;
                    }
                    let inv_scale = 2.0_f64.powi(i32::from(exp.min(62))) / 32_767.0;
                    let b0 = tile_idx * BFP_TILE_BINS;
                    let b1 = (b0 + BFP_TILE_BINS).min(q_cap);
                    if b0 >= b1 {
                        continue;
                    }
                    for b in b0..b1 {
                        out_re[b] = f64::from(q15_re[b]) * inv_scale;
                        out_im[b] = f64::from(q15_im[b]) * inv_scale;
                    }
                }
            }
            Self::TierCParsevalSparse {
                tile_log2_exp,
                active_bins,
            } => {
                for &(bin, qr, qi) in active_bins {
                    let b = usize::from(bin);
                    if b < bins_cap && (b / BFP_TILE_BINS) < tile_log2_exp.len() {
                        let exp = tile_log2_exp[b / BFP_TILE_BINS];
                        if exp > -119 {
                            let inv_scale = 2.0_f64.powi(i32::from(exp.min(62))) / 32_767.0;
                            out_re[b] = f64::from(qr) * inv_scale;
                            out_im[b] = f64::from(qi) * inv_scale;
                        }
                    }
                }
            }
        }
        if out_cap > 0 {
            out_im[0] = 0.0;
        }
        if out_cap > WAVE_IMG_WIN / 2 {
            out_im[WAVE_IMG_WIN / 2] = 0.0;
        }
        if out_cap >= WAVE_IMG_WIN {
            for b in 1..(WAVE_IMG_WIN / 2) {
                out_re[WAVE_IMG_WIN - b] = out_re[b];
                out_im[WAVE_IMG_WIN - b] = -out_im[b];
            }
        }
    }
}

/// Ephemeral in-RAM 2-D Complex Wave Image anchored at a zone's playable start (`Law 45`).
#[derive(Clone, Debug)]
pub struct EphemeralWaveImage {
    pub channels: u16,
    pub sample_rate: u32,
    pub total_frames: usize,
    pub playable_onset_frame: usize,
    pub channel_columns: Vec<Vec<WaveImageColumn>>,
}

impl EphemeralWaveImage {
    pub fn total_ram_bytes(&self) -> usize {
        let base = std::mem::size_of::<Self>().saturating_add(
            self.channel_columns
                .len()
                .saturating_mul(std::mem::size_of::<Vec<WaveImageColumn>>()),
        );
        self.channel_columns
            .iter()
            .flat_map(|cols| cols.iter())
            .fold(base, |acc, col| acc.saturating_add(col.ram_bytes()))
    }
}

/// Lifts planar channel audio `planar[ch][frame]` into a Zero-Judgment 2-D Complex Wave Image.
pub fn lift_planar_to_wave_image(
    planar: &[Vec<f32>],
    sample_rate: u32,
    tier: WaveImageTier,
) -> EphemeralWaveImage {
    let channels = planar.len();
    let total_frames = planar.iter().map(Vec::len).max().unwrap_or(0);
    let win = build_malvar_sine_window_1024();
    let num_hops = if total_frames == 0 {
        0
    } else {
        total_frames.div_ceil(WAVE_IMG_HOP) + 3
    };

    let resolved_tier = match tier {
        WaveImageTier::TierCParsevalSparse {
            bits_per_sample,
            zone_peak_lin,
        } if !zone_peak_lin.is_finite() || zone_peak_lin <= 0.0 => {
            let measured_peak = planar
                .iter()
                .flat_map(|ch| ch.iter())
                .fold(0.0_f64, |acc, &v| {
                    if v.is_finite() {
                        acc.max(f64::from(v.abs()))
                    } else {
                        acc
                    }
                });
            WaveImageTier::TierCParsevalSparse {
                bits_per_sample,
                zone_peak_lin: measured_peak.max(1.0e-5),
            }
        }
        other => other,
    };

    let mut channel_columns = Vec::with_capacity(channels);
    let mut re = vec![0.0_f64; WAVE_IMG_WIN];
    let mut im = vec![0.0_f64; WAVE_IMG_WIN];

    for ch_data in planar {
        let ch_len = ch_data.len();
        let mut cols = Vec::with_capacity(num_hops);
        for hop_idx in 0..num_hops {
            let start_isize = (hop_idx as isize - 3) * (WAVE_IMG_HOP as isize);
            for k in 0..WAVE_IMG_WIN {
                let s_idx = start_isize + (k as isize);
                let sample = if s_idx >= 0 && (s_idx as usize) < ch_len {
                    let raw = ch_data[s_idx as usize];
                    if raw.is_finite() {
                        f64::from(raw)
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                re[k] = sample * win[k];
                im[k] = 0.0;
            }
            fft_radix2_f64_inplace(&mut re, &mut im, false);
            cols.push(WaveImageColumn::from_spectrum_with_tier(
                &re[..WAVE_IMG_BINS],
                &im[..WAVE_IMG_BINS],
                resolved_tier,
            ));
        }
        channel_columns.push(cols);
    }

    EphemeralWaveImage {
        channels: channels.min(usize::from(u16::MAX)) as u16,
        sample_rate,
        total_frames,
        playable_onset_frame: 0,
        channel_columns,
    }
}

/// Synthesizes `[start_frame .. start_frame + block_frames)` directly from an `EphemeralWaveImage`
/// in $O(B / H)$ local inverse FFTs (`Law 45` & `Law 46`).
pub fn render_slice_from_wave_image(
    img: &EphemeralWaveImage,
    start_frame: usize,
    block_frames: usize,
) -> Vec<Vec<f32>> {
    let end_frame = start_frame
        .saturating_add(block_frames)
        .min(img.total_frames);
    let actual_len = end_frame.saturating_sub(start_frame);
    let ch_count = usize::from(img.channels);
    let mut out = vec![vec![0.0_f32; actual_len]; ch_count];
    if actual_len == 0 {
        return out;
    }

    let win = build_malvar_sine_window_1024();
    let first_hop = start_frame / WAVE_IMG_HOP;
    let last_hop = (end_frame - 1) / WAVE_IMG_HOP + 3;

    let mut re = vec![0.0_f64; WAVE_IMG_WIN];
    let mut im = vec![0.0_f64; WAVE_IMG_WIN];
    let mut acc = vec![0.0_f64; actual_len];

    for (ch, out_ch) in out.iter_mut().enumerate().take(ch_count) {
        acc.fill(0.0);
        let Some(cols) = img.channel_columns.get(ch) else {
            continue;
        };
        if cols.is_empty() {
            continue;
        }
        let end_hop = last_hop.min(cols.len() - 1);
        if first_hop > end_hop {
            continue;
        }
        for (hop_idx, col) in cols.iter().enumerate().take(end_hop + 1).skip(first_hop) {
            col.unpack_hermitian_spectrum(&mut re, &mut im);
            fft_radix2_f64_inplace(&mut re, &mut im, true);
            let frame_origin = (hop_idx as isize - 3) * (WAVE_IMG_HOP as isize);
            let k_min = (start_frame as isize - frame_origin).max(0) as usize;
            let k_max = ((end_frame as isize - frame_origin).max(0) as usize).min(WAVE_IMG_WIN);
            for k in k_min..k_max {
                let dst = (frame_origin + (k as isize) - (start_frame as isize)) as usize;
                acc[dst] += 0.5 * re[k] * win[k];
            }
        }
        for (dst_slot, &val) in out_ch.iter_mut().zip(acc.iter()) {
            *dst_slot = if val.is_finite() && val.abs() >= 1.0e-15 {
                let s = val.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32;
                if s.is_finite() {
                    s
                } else {
                    0.0
                }
            } else {
                0.0
            };
        }
    }

    out
}

/// Capacity-bounded ephemeral RAM Least-Recently-Used (`LRU`) cache guaranteeing
/// `current_ram_bytes <= max_ram_bytes` across arbitrary library mounts (`Law 47`).
#[derive(Clone, Debug)]
pub struct BoundedWaveImageLruCache {
    pub max_ram_bytes: usize,
    pub current_ram_bytes: usize,
    pub eviction_count: usize,
    entries: VecDeque<((usize, usize), EphemeralWaveImage)>,
}

impl BoundedWaveImageLruCache {
    pub fn new(max_ram_bytes: usize) -> Self {
        Self {
            max_ram_bytes,
            current_ram_bytes: 0,
            eviction_count: 0,
            entries: VecDeque::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains_zone(&self, zone_id: usize, playable_onset_frame: usize) -> bool {
        self.entries
            .iter()
            .any(|(key, _)| *key == (zone_id, playable_onset_frame))
    }

    pub fn get_and_touch(
        &mut self,
        zone_id: usize,
        playable_onset_frame: usize,
    ) -> Option<&EphemeralWaveImage> {
        let key = (zone_id, playable_onset_frame);
        let pos = self.entries.iter().position(|(k, _)| *k == key)?;
        let item = self.entries.remove(pos)?;
        self.entries.push_back(item);
        self.entries.back().map(|(_, img)| img)
    }

    /// Inserts an `EphemeralWaveImage`, evicting least-recently-used entries first so
    /// `current_ram_bytes <= max_ram_bytes` holds unconditionally.
    pub fn insert_with_eviction(
        &mut self,
        zone_id: usize,
        playable_onset_frame: usize,
        mut img: EphemeralWaveImage,
    ) -> usize {
        img.playable_onset_frame = playable_onset_frame;
        let key = (zone_id, playable_onset_frame);
        if let Some(existing_pos) = self.entries.iter().position(|(k, _)| *k == key) {
            if let Some((_, old_img)) = self.entries.remove(existing_pos) {
                self.current_ram_bytes = self
                    .current_ram_bytes
                    .saturating_sub(old_img.total_ram_bytes());
            }
        }

        let img_bytes = img.total_ram_bytes();
        if img_bytes > self.max_ram_bytes {
            return 0;
        }

        while !self.entries.is_empty()
            && self.current_ram_bytes.saturating_add(img_bytes) > self.max_ram_bytes
        {
            if let Some((_, evicted)) = self.entries.pop_front() {
                self.current_ram_bytes = self
                    .current_ram_bytes
                    .saturating_sub(evicted.total_ram_bytes());
                self.eviction_count = self.eviction_count.saturating_add(1);
            }
        }

        self.current_ram_bytes = self.current_ram_bytes.saturating_add(img_bytes);
        self.entries.push_back((key, img));
        img_bytes
    }
}

/// Receipt emitted by `stream_cold_note_on_first_block` (`Law 46`).
#[derive(Clone, Debug)]
pub struct ColdMicroBurstReceipt {
    pub first_block_planar: Vec<Vec<f32>>,
    pub frames_read_from_source: usize,
    pub zone_id: usize,
    pub playable_onset_frame: usize,
    pub served_from_lru: bool,
}

/// `Law 46` Causal First-Block Micro-Burst Streamer:
/// - If `(zone.zone_id, playable_onset_frame)` already resides in `lru`, synthesizes the first
///   `256` frames directly from ephemeral RAM (`0` source frames read).
/// - On a cold Note-On, transiently reads strictly `[n0 .. min(total_frames, n0 + 1024))` (`4 KB`
///   for `16-bit` stereo, `6 KB` for `24-bit` stereo), transforms strictly the `4` causal boundary
///   columns `m in {-3, -2, -1, 0}`, and emits the first `256` output frames with exact `0.000e0`
///   causal truncation error relative to a full-zone transform anchored at `n0`.
pub fn stream_cold_note_on_first_block(
    zone: &VirtualZoneDescriptor,
    playable_onset_frame: usize,
    tier: WaveImageTier,
    lru: &mut BoundedWaveImageLruCache,
) -> Result<ColdMicroBurstReceipt, DsPreflightError> {
    if let Some(cached_img) = lru.get_and_touch(zone.zone_id, playable_onset_frame) {
        let block = render_slice_from_wave_image(cached_img, 0, WAVE_IMG_HOP);
        return Ok(ColdMicroBurstReceipt {
            first_block_planar: block,
            frames_read_from_source: 0,
            zone_id: zone.zone_id,
            playable_onset_frame,
            served_from_lru: true,
        });
    }

    let micro_planar = transient_read_planar_frames(zone, playable_onset_frame, WAVE_IMG_WIN)?;
    let frames_read = micro_planar.iter().map(Vec::len).max().unwrap_or(0);
    let out_len = frames_read.min(WAVE_IMG_HOP);
    let ch_count = micro_planar.len();
    if out_len == 0 || ch_count == 0 {
        return Ok(ColdMicroBurstReceipt {
            first_block_planar: vec![Vec::new(); ch_count],
            frames_read_from_source: frames_read,
            zone_id: zone.zone_id,
            playable_onset_frame,
            served_from_lru: false,
        });
    }

    let resolved_tier = match tier {
        WaveImageTier::TierCParsevalSparse {
            bits_per_sample,
            zone_peak_lin,
        } if !zone_peak_lin.is_finite() || zone_peak_lin <= 0.0 => {
            let measured_peak =
                micro_planar
                    .iter()
                    .flat_map(|ch| ch.iter())
                    .fold(0.0_f64, |acc, &v| {
                        if v.is_finite() {
                            acc.max(f64::from(v.abs()))
                        } else {
                            acc
                        }
                    });
            WaveImageTier::TierCParsevalSparse {
                bits_per_sample,
                zone_peak_lin: measured_peak.max(1.0e-5),
            }
        }
        other => other,
    };

    // Transform strictly the 4 causal boundary columns m in {-3, -2, -1, 0} (hop_idx in 0..4)!
    let win = build_malvar_sine_window_1024();
    let mut re = vec![0.0_f64; WAVE_IMG_WIN];
    let mut im = vec![0.0_f64; WAVE_IMG_WIN];
    let mut channel_columns = Vec::with_capacity(ch_count);

    for ch_data in &micro_planar {
        let ch_len = ch_data.len();
        let mut cols = Vec::with_capacity(4);
        for hop_idx in 0..4_usize {
            let start_isize = (hop_idx as isize - 3) * (WAVE_IMG_HOP as isize);
            for k in 0..WAVE_IMG_WIN {
                let s_idx = start_isize + (k as isize);
                let sample = if s_idx >= 0 && (s_idx as usize) < ch_len {
                    let raw = ch_data[s_idx as usize];
                    if raw.is_finite() {
                        f64::from(raw)
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                re[k] = sample * win[k];
                im[k] = 0.0;
            }
            fft_radix2_f64_inplace(&mut re, &mut im, false);
            cols.push(WaveImageColumn::from_spectrum_with_tier(
                &re[..WAVE_IMG_BINS],
                &im[..WAVE_IMG_BINS],
                resolved_tier,
            ));
        }
        channel_columns.push(cols);
    }

    let causal_img = EphemeralWaveImage {
        channels: ch_count as u16,
        sample_rate: zone.sample_rate,
        total_frames: out_len,
        playable_onset_frame,
        channel_columns,
    };
    let first_block = render_slice_from_wave_image(&causal_img, 0, out_len);

    Ok(ColdMicroBurstReceipt {
        first_block_planar: first_block,
        frames_read_from_source: frames_read,
        zone_id: zone.zone_id,
        playable_onset_frame,
        served_from_lru: false,
    })
}

/// Asynchronously/on-demand pages the full playable zone `[playable_onset_frame .. total_frames)`
/// into `BoundedWaveImageLruCache` after the sub-millisecond cold Note-On micro-burst completes.
pub fn warm_zone_from_onset_into_lru(
    zone: &VirtualZoneDescriptor,
    playable_onset_frame: usize,
    tier: WaveImageTier,
    lru: &mut BoundedWaveImageLruCache,
) -> Result<usize, DsPreflightError> {
    if let Some(existing) = lru.get_and_touch(zone.zone_id, playable_onset_frame) {
        return Ok(existing.total_ram_bytes());
    }
    let rem_frames = zone.total_frames.saturating_sub(playable_onset_frame);
    let planar = transient_read_planar_frames(zone, playable_onset_frame, rem_frames)?;
    let img = lift_planar_to_wave_image(&planar, zone.sample_rate, tier);
    Ok(lru.insert_with_eviction(zone.zone_id, playable_onset_frame, img))
}

#[cfg(test)]
mod adversarial_tests {
    use super::*;

    #[test]
    fn tier_a_and_render_slice_reject_f64_overflow_to_f32_inf_and_flush_subnormals() {
        let mut re = vec![0.0_f64; WAVE_IMG_BINS];
        let mut im = vec![0.0_f64; WAVE_IMG_BINS];
        re[1] = 1.0e200;
        im[1] = -1.0e200;
        re[2] = 1.0e-22;
        im[2] = f64::NAN;
        let col = WaveImageColumn::from_spectrum_tier_a(&re, &im);
        if let WaveImageColumn::TierAFloat32 {
            re: stored_re,
            im: stored_im,
        } = &col
        {
            assert!(stored_re
                .iter()
                .chain(stored_im.iter())
                .all(|v| v.is_finite()));
            assert_eq!(stored_re[2], 0.0);
        } else {
            panic!("expected TierAFloat32");
        }

        let img = EphemeralWaveImage {
            channels: 1,
            sample_rate: 48_000,
            total_frames: 256,
            playable_onset_frame: 0,
            channel_columns: vec![vec![col.clone(); 4]],
        };
        let rendered = render_slice_from_wave_image(&img, 0, 256);
        assert!(rendered[0]
            .iter()
            .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)));
    }
}
