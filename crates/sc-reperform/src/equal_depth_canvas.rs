// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Universal Intrinsic-Depth & Dynamic-Invariant Studio-Canvas Library Re-Recorder (`Law 49`).
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`, zero external crates, zero non-test `unwrap`/`expect`)
//! re-recording arbitrary `16/24/32-bit` and `0xFFFE` `WAVE_FORMAT_EXTENSIBLE` sample zones onto a
//! uniform, hiss-free `24-bit` foreground studio loudness plane (`-16.0 LUFS` active K-weighted
//! foreground, `-2.20 dBFS` anti-clip peak ceiling, `0.00 dB` artificial equalization tilt) while
//! detecting pre-normalized `16-bit` imposters (`127-LSB` coarse integer steps), resisting `-300 dBFS`
//! zero-gated pre-rolls and `0 ms` continuous-sustain clips, and preserving original capture dynamic
//! offsets losslessly in `EqualDepthZoneReceipt`.

use std::f64::consts::{PI, TAU};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Instant;

pub const EQ_WIN_LEN: usize = 1024; // 23.22 ms Sub-Haas Sine window at 44.1 kHz
pub const EQ_HOP_LEN: usize = 256; // 5.80 ms 4x-COLA stride (sum w^2 == 2.0)
pub const EQ_NUM_BINS: usize = EQ_WIN_LEN / 2 + 1; // 513 single-sided complex bins

/// In-place power-of-two Cooley-Tukey radix-2 `f64` complex FFT (`inverse = false` forward, `true` inverse).
pub fn fft_radix2_eq(re: &mut [f64], im: &mut [f64], inverse: bool) {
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
            let (mut cr, mut ci) = (1.0_f64, 0.0_f64);
            for k in 0..half {
                let ur = re[start + k];
                let ui = im[start + k];
                let vr = re[start + k + half] * cr - im[start + k + half] * ci;
                let vi = re[start + k + half] * ci + im[start + k + half] * cr;
                re[start + k] = ur + vr;
                im[start + k] = ui + vi;
                re[start + k + half] = ur - vr;
                im[start + k + half] = ui - vi;
                let nr = cr * w_re - ci * w_im;
                ci = cr * w_im + ci * w_re;
                cr = nr;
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

fn build_sine_window_1024() -> [f64; EQ_WIN_LEN] {
    let mut win = [0.0_f64; EQ_WIN_LEN];
    for (k, slot) in win.iter_mut().enumerate() {
        *slot = (PI * ((k as f64) + 0.5) / (EQ_WIN_LEN as f64)).sin();
    }
    win
}

#[inline]
pub fn wrap_phase_pi(rad: f64) -> f64 {
    if !rad.is_finite() {
        return 0.0;
    }
    if (-PI..=PI).contains(&rad) {
        return rad;
    }
    let wrapped = (rad + PI).rem_euclid(TAU) - PI;
    if wrapped.is_finite() {
        wrapped
    } else {
        0.0
    }
}

/// Decoded multi-channel RIFF / `WAVE_FORMAT_EXTENSIBLE` audio container (`16/24/32-bit` PCM or `32-bit` float).
#[derive(Clone, Debug)]
pub struct UniversalWav {
    pub channels: usize,
    pub sample_rate: u32,
    pub bits_per_sample: u16,
    pub format_tag: u16,
    pub sub_format: u16,
    pub ch_data: Vec<Vec<f64>>,
}

/// Decodes in-memory RIFF `WAVE` bytes (`0x0001` PCM `16/24/32-bit`, `0x0003` IEEE `32-bit` float,
/// and `0xFFFE` `WAVE_FORMAT_EXTENSIBLE`) into a planar `UniversalWav`.
pub fn decode_universal_wav_bytes(
    bytes: &[u8],
    max_frames: Option<usize>,
) -> Result<UniversalWav, String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(String::from("Invalid RIFF WAVE magic header"));
    }
    let mut pos = 12_usize;
    let mut fmt_tag = 1_u16;
    let mut sub_fmt = 1_u16;
    let mut channels = 1_usize;
    let mut sample_rate = 44_100_u32;
    let mut bps = 16_u16;
    let mut found_fmt = false;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let cid = &bytes[pos..pos + 4];
        let csz = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(csz).min(bytes.len());
        let body = &bytes[body_start..body_end];
        if cid == b"fmt " && body.len() >= 16 {
            fmt_tag = u16::from_le_bytes([body[0], body[1]]);
            channels = usize::from(u16::from_le_bytes([body[2], body[3]])).max(1);
            sample_rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]).max(8_000);
            bps = u16::from_le_bytes([body[14], body[15]]);
            sub_fmt = fmt_tag;
            if fmt_tag == 0xFFFE && body.len() >= 26 {
                sub_fmt = u16::from_le_bytes([body[24], body[25]]);
            }
            found_fmt = true;
        } else if cid == b"data" {
            data_slice = Some(body);
            break;
        }
        pos = body_start.saturating_add(csz + (csz & 1));
    }

    if !found_fmt {
        return Err(String::from("WAVE fmt chunk missing"));
    }
    let raw_data = data_slice.ok_or_else(|| String::from("WAVE data chunk missing"))?;
    let bytes_per_smp = usize::from(bps / 8).max(1);
    let frame_sz = bytes_per_smp * channels;
    let avail_frames = raw_data.len() / frame_sz;
    let n_frames = max_frames.map_or(avail_frames, |cap| avail_frames.min(cap));
    let mut ch_data = vec![Vec::with_capacity(n_frames); channels];

    for (ch_idx, ch_vec) in ch_data.iter_mut().enumerate().take(channels) {
        for frame_idx in 0..n_frames {
            let off = frame_idx * frame_sz + ch_idx * bytes_per_smp;
            let sample = match (sub_fmt, bps) {
                (1, 16) => {
                    let s = i16::from_le_bytes([raw_data[off], raw_data[off + 1]]);
                    f64::from(s) / 32_768.0
                }
                (1, 24) => {
                    let b0 = u32::from(raw_data[off]);
                    let b1 = u32::from(raw_data[off + 1]);
                    let b2 = u32::from(raw_data[off + 2]);
                    let mut iv = (b0 | (b1 << 8) | (b2 << 16)) as i32;
                    if (iv & 0x0080_0000) != 0 {
                        iv -= 0x0100_0000;
                    }
                    f64::from(iv) / 8_388_608.0
                }
                (1, 32) => {
                    let s = i32::from_le_bytes([
                        raw_data[off],
                        raw_data[off + 1],
                        raw_data[off + 2],
                        raw_data[off + 3],
                    ]);
                    f64::from(s) / 2_147_483_648.0
                }
                (3, 32) => {
                    let s = f32::from_le_bytes([
                        raw_data[off],
                        raw_data[off + 1],
                        raw_data[off + 2],
                        raw_data[off + 3],
                    ]);
                    if s.is_finite() {
                        f64::from(s)
                    } else {
                        0.0
                    }
                }
                _ => {
                    return Err(format!(
                        "Unsupported WAVE sub_format=0x{sub_fmt:04X} bits_per_sample={bps}"
                    ));
                }
            };
            ch_vec.push(sample);
        }
    }

    Ok(UniversalWav {
        channels,
        sample_rate,
        bits_per_sample: bps,
        format_tag: fmt_tag,
        sub_format: sub_fmt,
        ch_data,
    })
}

/// Reads a disk `.wav` file into a `UniversalWav` and closes the file descriptor immediately.
pub fn read_universal_wav(path: &Path, max_frames: Option<usize>) -> Result<UniversalWav, String> {
    let mut file = File::open(path).map_err(|err| format!("open {}: {err}", path.display()))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|err| format!("read {}: {err}", path.display()))?;
    decode_universal_wav_bytes(&bytes, max_frames)
}

/// Encodes TPDF-dithered `24-bit` (`8,388,607`-step) stereo PCM `WAVE` bytes in memory.
pub fn encode_stereo_24bit_tpdf_wav_bytes(left: &[f64], right: &[f64], sr: u32) -> Vec<u8> {
    let frames = left.len().min(right.len());
    let data_bytes = (frames * 6) as u32;
    let riff_size = 36_u32.saturating_add(data_bytes);
    let mut buf = Vec::with_capacity((44 + data_bytes) as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16_u32.to_le_bytes());
    buf.extend_from_slice(&1_u16.to_le_bytes());
    buf.extend_from_slice(&2_u16.to_le_bytes());
    buf.extend_from_slice(&sr.to_le_bytes());
    buf.extend_from_slice(&(sr.saturating_mul(6)).to_le_bytes());
    buf.extend_from_slice(&6_u16.to_le_bytes());
    buf.extend_from_slice(&24_u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    let mut dither_state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next_tpdf = || -> f64 {
        dither_state = dither_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let u1 = ((dither_state >> 32) as f64) / (u32::MAX as f64);
        dither_state = dither_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let u2 = ((dither_state >> 32) as f64) / (u32::MAX as f64);
        (u1 - u2) / 8_388_608.0
    };

    for idx in 0..frames {
        for &sample in &[left[idx], right[idx]] {
            let clean = if sample.is_finite() { sample } else { 0.0 };
            let q24 = ((clean + next_tpdf()) * 8_388_607.0)
                .round()
                .clamp(-8_388_608.0, 8_388_607.0) as i32;
            let le = q24.to_le_bytes();
            buf.push(le[0]);
            buf.push(le[1]);
            buf.push(le[2]);
        }
    }
    buf
}

/// Writes TPDF-dithered `24-bit` stereo `WAVE` bytes to `path`.
pub fn write_24bit_stereo_wav(
    path: &Path,
    left: &[f64],
    right: &[f64],
    sr: u32,
) -> Result<(), String> {
    let bytes = encode_stereo_24bit_tpdf_wav_bytes(left, right, sr);
    let mut file = File::create(path).map_err(|err| format!("create {}: {err}", path.display()))?;
    file.write_all(&bytes)
        .map_err(|err| format!("write {}: {err}", path.display()))
}

fn gcd_i64(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// Pre-Normalized `16-Bit` Imposter Quantum-Step Detector (`Law 49.1`):
/// Deduplicates and sorts non-zero integer PCM levels `q = round(x_AC * 2^(B_file - 1))`,
/// distinguishes true coarse quantization lattices (integer GCD or repeated level collisions)
/// from continuous `24-bit` Poisson sample-count sparsity, and recovers underlying quantization
/// resolution `B_true = log2(2 * A_AC,peak * 2^(B_file - 1) / Delta_LSB)`.
pub fn detect_true_quantization_bits(
    samples: &[f64],
    container_bits: u16,
    ac_peak: f64,
) -> (f64, f64) {
    if samples.is_empty() || ac_peak <= 1.0e-15 {
        return (0.0, 1.0);
    }
    let scale = match container_bits {
        0..=16 => 32_768.0,
        17..=24 => 8_388_608.0,
        _ => 2_147_483_648.0,
    };
    let step_stride = (samples.len() / 96_000).max(1);
    let mut levels: Vec<i64> = samples
        .iter()
        .step_by(step_stride)
        .filter(|v| v.is_finite())
        .map(|&v| (v * scale).round().clamp(-4.0e15, 4.0e15) as i64)
        .filter(|&q| q != 0)
        .collect();
    let n_nonzero = levels.len();
    if n_nonzero == 0 {
        return (0.0, 1.0);
    }
    levels.sort_unstable();
    levels.dedup();
    let mut level_gaps: Vec<i64> = levels
        .windows(2)
        .map(|pair| pair[1].saturating_sub(pair[0]).saturating_abs())
        .filter(|&gap| gap > 0)
        .collect();
    if level_gaps.len() < 8 {
        let effective_steps = (2.0 * ac_peak * scale).max(1.0);
        return (effective_steps.log2(), 1.0);
    }
    let mut exact_gcd = level_gaps[0];
    for &g in &level_gaps[1..] {
        exact_gcd = gcd_i64(exact_gcd, g);
        if exact_gcd <= 1 {
            break;
        }
    }
    level_gaps.sort_unstable();
    let min_gap = level_gaps[0];
    let p02 = level_gaps[level_gaps.len() / 50].max(1);
    let p10 = level_gaps[level_gaps.len() / 10].max(1);
    let p50 = level_gaps[level_gaps.len() / 2].max(1);
    let is_coarse_lattice = exact_gcd >= 3
        || levels.len().saturating_mul(2) <= n_nonzero
        || (min_gap >= 3 && (p50 as f64) <= 1.5 * (p02 as f64));
    let quantum_lsb = if is_coarse_lattice {
        p10.max(exact_gcd) as f64
    } else {
        1.0
    };
    let effective_steps = (2.0 * ac_peak * scale / quantum_lsb).max(1.0);
    (effective_steps.log2(), quantum_lsb)
}

/// Computes sample-rate-adapting (`44.1 / 48 / 88.2 / 96 kHz` bilinear transform) ITU-R BS.1770-4
/// K-weighting biquad coefficients `(b_shelf, a_shelf, b_hp, a_hp)`.
fn k_weighting_biquads_for_sample_rate(sr: u32) -> ([f64; 3], [f64; 2], [f64; 3], [f64; 2]) {
    let fs = f64::from(sr.clamp(8_000, 384_000));
    // Stage 1: Acoustic head-diffraction high-shelf analog prototype (ITU-R BS.1770-4)
    let f0_hs = 1_681.974_450_955_533_f64;
    let g_db = 3.999_843_853_973_347_f64;
    let q_hs = 0.707_175_236_955_419_6_f64;
    let k_hs = (PI * f0_hs / fs).tan();
    let vh = 10.0_f64.powf(g_db / 20.0);
    let vb = vh.powf(0.499_666_774_154_541_6);
    let a0_hs = 1.0 + k_hs / q_hs + k_hs * k_hs;
    let b_hs = [
        (vh + vb * k_hs / q_hs + k_hs * k_hs) / a0_hs,
        2.0 * (k_hs * k_hs - vh) / a0_hs,
        (vh - vb * k_hs / q_hs + k_hs * k_hs) / a0_hs,
    ];
    let a_hs = [
        2.0 * (k_hs * k_hs - 1.0) / a0_hs,
        (1.0 - k_hs / q_hs + k_hs * k_hs) / a0_hs,
    ];

    // Stage 2: Revised Low-Frequency B-curve (RLB) high-pass analog prototype
    let f0_hp = 38.135_470_876_024_44_f64;
    let q_hp = 0.500_327_037_323_877_3_f64;
    let k_hp = (PI * f0_hp / fs).tan();
    let a0_hp = 1.0 + k_hp / q_hp + k_hp * k_hp;
    let b_hp = [1.0 / a0_hp, -2.0 / a0_hp, 1.0 / a0_hp];
    let a_hp = [
        2.0 * (k_hp * k_hp - 1.0) / a0_hp,
        (1.0 - k_hp / q_hp + k_hp * k_hp) / a0_hp,
    ];
    (b_hs, a_hs, b_hp, a_hp)
}

/// Sample-rate-adapting ITU-R BS.1770-4 foreground gated K-weighted loudness (`LUFS_active`):
/// applies dual-speaker mono parity (`2.0x`), `100 ms` blocks (`75%` overlap), and a `-10 LU`
/// relative gate anchored at the 85th-percentile active foreground block.
pub fn measure_active_k_loudness_lufs(channels: &[Vec<f64>], onset_frame: usize, sr: u32) -> f64 {
    if channels.is_empty() || channels[0].is_empty() {
        return -70.0;
    }
    let (b1_hs, a1_hs, b2_hp, a2_hp) = k_weighting_biquads_for_sample_rate(sr);
    let n = channels.iter().map(Vec::len).min().unwrap_or(0);
    if n < 64 {
        return -70.0;
    }
    let start = onset_frame.min(n.saturating_sub(1));
    let eval_end = (start + (sr.max(8_000) as usize) * 5 / 2).min(n);
    if eval_end <= start + 256 {
        return -70.0;
    }

    let span = eval_end - start;
    let mut sum_pow = vec![0.0_f64; span];
    for ch in channels {
        let (mut z1_a, mut z2_a) = (0.0_f64, 0.0_f64);
        let (mut z1_b, mut z2_b) = (0.0_f64, 0.0_f64);
        for (idx, &raw) in ch[start..eval_end].iter().enumerate() {
            let x = if raw.is_finite() { raw } else { 0.0 };
            let y1 = b1_hs[0] * x + z1_a;
            z1_a = b1_hs[1] * x - a1_hs[0] * y1 + z2_a;
            z2_a = b1_hs[2] * x - a1_hs[1] * y1;

            let y2 = b2_hp[0] * y1 + z1_b;
            z1_b = b2_hp[1] * y1 - a2_hp[0] * y2 + z2_b;
            z2_b = b2_hp[2] * y1 - a2_hp[1] * y2;

            sum_pow[idx] += y2 * y2;
        }
    }

    let ch_norm = if channels.len() == 1 { 2.0 } else { 1.0 };
    let blk = ((sr.max(8_000) as usize) / 10).max(256).min(span);
    let step = (blk / 4).max(64);
    let mut blocks: Vec<f64> = Vec::new();
    let mut cursor = 0_usize;
    while cursor + blk <= sum_pow.len() {
        let mean_sq = ch_norm * sum_pow[cursor..cursor + blk].iter().sum::<f64>() / (blk as f64);
        let lk = -0.691 + 10.0 * (mean_sq + 1.0e-15).log10();
        if lk > -70.0 {
            blocks.push(lk);
        }
        cursor += step;
    }
    if blocks.is_empty() {
        let mean_sq = ch_norm * sum_pow.iter().sum::<f64>() / (sum_pow.len() as f64);
        return -0.691 + 10.0 * (mean_sq + 1.0e-15).log10();
    }
    blocks.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let anchor_lu = blocks[(blocks.len() * 85) / 100];
    let rel_gate = anchor_lu - 10.0;
    let mut lin_acc = 0.0_f64;
    let mut cnt = 0_usize;
    for &lk in &blocks {
        if lk >= rel_gate {
            lin_acc += 10.0_f64.powf((lk + 0.691) / 10.0);
            cnt += 1;
        }
    }
    -0.691 + 10.0 * (lin_acc / (cnt.max(1) as f64) + 1.0e-15).log10()
}

/// Target studio canvas policy for `rerecord_to_equal_depth_studio_canvas` (`Law 49`).
#[derive(Clone, Debug)]
pub struct EqualDepthConfig {
    pub label: String,
    pub target_lufs: f64,
    pub peak_ceiling_dbfs: f64,
    pub target_clean_floor_dbfs: f64,
}

impl Default for EqualDepthConfig {
    fn default() -> Self {
        Self {
            label: String::from("EqualDepthZone"),
            target_lufs: -16.0,
            peak_ceiling_dbfs: -2.20,
            target_clean_floor_dbfs: -94.0,
        }
    }
}

/// Non-destructive per-zone diagnostic receipt for the Right-Pane GPUI Equal-Depth Studio Inspector.
#[derive(Clone, Debug)]
pub struct EqualDepthZoneReceipt {
    pub label: String,
    pub container_bits: u16,
    pub detected_true_bits: f64,
    pub detected_quantum_lsb: f64,
    pub is_prenormalized_imposter: bool,
    pub raw_peak_dbfs: f64,
    pub raw_lufs_active: f64,
    pub raw_analog_floor_dbfs: f64,
    pub raw_intrinsic_snr_db: f64,
    pub applied_lift_db: f64,
    pub original_capture_gain_offset_db: f64,
    pub peel_strength_pct: f64,
    pub out_peak_dbfs: f64,
    pub out_lufs_active: f64,
    pub out_highband_floor_dbfs: f64,
    pub fader_boosted_floor_dbfs: f64,
    pub floor_advantage_over_fader_db: f64,
    pub playable_onset_frame: usize,
    pub onset_trim_ms: f64,
    pub dc_offset_removed_lsbs: f64,
    pub elapsed_ms: f64,
}

/// Re-recorded Equal-Depth `24-bit` Studio-Canvas output waveform and telemetry receipt (`Law 49`).
#[derive(Clone, Debug)]
pub struct EqualDepthWaveImageResult {
    pub receipt: EqualDepthZoneReceipt,
    pub out_channels: Vec<Vec<f64>>,
    pub sample_rate: u32,
}

/// Universal Intrinsic-Depth & Dynamic-Invariant Studio-Canvas Re-Recorder (`Law 49`):
/// Diagnoses true quantum depth, un-gated 2-D phase-incoherent analog floor, playable onset,
/// converter DC bias, and foreground K-weighted loudness, then re-records the zone onto a clean
/// `24-bit` `-16.0 LUFS` foreground studio canvas (`<= -2.20 dBFS` peak ceiling).
pub fn rerecord_to_equal_depth_studio_canvas(
    wav: &UniversalWav,
    config: EqualDepthConfig,
) -> EqualDepthWaveImageResult {
    let t0 = Instant::now();
    let n_frames = if wav.ch_data.is_empty() {
        0
    } else {
        wav.ch_data.iter().map(Vec::len).min().unwrap_or(0)
    };
    let sr = wav.sample_rate.max(8_000);
    if wav.channels == 0 || wav.ch_data.is_empty() || n_frames == 0 {
        return EqualDepthWaveImageResult {
            receipt: EqualDepthZoneReceipt {
                label: config.label,
                container_bits: wav.bits_per_sample,
                detected_true_bits: 0.0,
                detected_quantum_lsb: 1.0,
                is_prenormalized_imposter: false,
                raw_peak_dbfs: -144.0,
                raw_lufs_active: -70.0,
                raw_analog_floor_dbfs: -144.0,
                raw_intrinsic_snr_db: 0.0,
                applied_lift_db: 0.0,
                original_capture_gain_offset_db: 0.0,
                peel_strength_pct: 0.0,
                out_peak_dbfs: -144.0,
                out_lufs_active: -70.0,
                out_highband_floor_dbfs: -144.0,
                fader_boosted_floor_dbfs: -144.0,
                floor_advantage_over_fader_db: 0.0,
                playable_onset_frame: 0,
                onset_trim_ms: 0.0,
                dc_offset_removed_lsbs: 0.0,
                elapsed_ms: 0.0,
            },
            out_channels: vec![Vec::new(); wav.channels],
            sample_rate: sr,
        };
    }

    let gate_power_floor = if wav.bits_per_sample >= 24 {
        1.0e-15
    } else {
        1.0e-12
    };
    let lsb_scale = if wav.bits_per_sample >= 24 {
        8_388_608.0
    } else {
        32_768.0
    };

    // 1. Measure DC bias strictly across un-gated frames so -300 dBFS zeroed pre-rolls never skew DC
    let mut ac_channels: Vec<Vec<f64>> = Vec::with_capacity(wav.ch_data.len());
    let mut raw_peak = 1.0e-15_f64;
    let mut max_dc_lsbs = 0.0_f64;

    for raw_vec in &wav.ch_data {
        let raw = &raw_vec[..n_frames];
        let mut s_nonzero = 0.0_f64;
        let mut cnt_nonzero = 0_usize;
        for &v in raw {
            if v.is_finite() && v.abs() > 1.0e-7 {
                s_nonzero += v;
                cnt_nonzero += 1;
            }
        }
        let blk = ((sr as usize) / 100).max(128).min(raw.len());
        let mut quiet_ungated_sum = 0.0_f64;
        let mut quiet_ungated_cnt = 0_usize;
        let rough_pk = raw.iter().fold(
            0.0_f64,
            |m, &v| if v.is_finite() { m.max(v.abs()) } else { m },
        );
        let mut b_idx = 0_usize;
        while b_idx + blk <= raw.len() {
            let slice = &raw[b_idx..b_idx + blk];
            let mean = slice.iter().sum::<f64>() / (blk as f64);
            let ac_e = slice.iter().map(|&v| (v - mean) * (v - mean)).sum::<f64>() / (blk as f64);
            let tot_e = slice.iter().map(|&v| v * v).sum::<f64>() / (blk as f64);
            if tot_e > gate_power_floor && ac_e.sqrt() < rough_pk * 0.04 + 1.0e-6 {
                quiet_ungated_sum += slice.iter().sum::<f64>();
                quiet_ungated_cnt += blk;
            }
            b_idx += blk;
        }
        let raw_dc = if quiet_ungated_cnt >= blk * 2 {
            quiet_ungated_sum / (quiet_ungated_cnt as f64)
        } else if cnt_nonzero > 0 {
            // Cycle-locked mean strictly between first and last rising zero-crossings
            // so non-integer buffer periods on continuous pitched waveforms never inject fake DC
            let mut first_zc = None;
            let mut last_zc = None;
            for idx in 1..raw.len() {
                let prev = raw[idx - 1];
                let curr = raw[idx];
                if prev.is_finite() && curr.is_finite() && prev <= 0.0 && curr > 0.0 {
                    if first_zc.is_none() {
                        first_zc = Some(idx);
                    }
                    last_zc = Some(idx);
                }
            }
            let cand_mean = match (first_zc, last_zc) {
                (Some(z0), Some(z1)) if z1 > z0 + blk => {
                    let span_slice = &raw[z0..z1];
                    span_slice.iter().filter(|v| v.is_finite()).sum::<f64>()
                        / (span_slice.len() as f64)
                }
                _ => s_nonzero / (cnt_nonzero as f64),
            };
            if cand_mean.abs() < 0.005 {
                cand_mean
            } else {
                0.0
            }
        } else {
            0.0
        };
        let dc = if raw_dc.abs() * lsb_scale < 0.75 {
            0.0
        } else {
            raw_dc
        };
        max_dc_lsbs = max_dc_lsbs.max(dc.abs() * lsb_scale);
        let ac: Vec<f64> = raw
            .iter()
            .map(|&v| if v.is_finite() { v - dc } else { 0.0 })
            .collect();
        for &v in &ac {
            raw_peak = raw_peak.max(v.abs());
        }
        ac_channels.push(ac);
    }

    let raw_peak_dbfs = 20.0 * raw_peak.log10();
    let (detected_true_bits, detected_quantum_lsb) =
        detect_true_quantization_bits(&ac_channels[0], wav.bits_per_sample, raw_peak);
    let is_prenormalized_imposter = detected_quantum_lsb > 2.0;

    // 2. Detect playable onset (immune to -300 dBFS zeroed pre-rolls and 0 ms trimmed starts)
    let env_blk = 128_usize.min(n_frames).max(1);
    let num_env = n_frames / env_blk;
    let mut env_rms = Vec::with_capacity(num_env);
    let mut ungated_quiet: Vec<f64> = Vec::new();
    for i in 0..num_env {
        let mut e = 0.0_f64;
        for ac in &ac_channels {
            for &v in &ac[i * env_blk..(i + 1) * env_blk] {
                e += v * v;
            }
        }
        e /= (env_blk * ac_channels.len().max(1)) as f64;
        let r = e.sqrt();
        env_rms.push(r);
        if e > gate_power_floor && r < raw_peak * 0.05 {
            ungated_quiet.push(r);
        }
    }
    ungated_quiet.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let analog_room_sigma = if ungated_quiet.len() >= 6 {
        ungated_quiet[ungated_quiet.len() / 4]
    } else {
        0.0
    };
    let onset_thresh = (8.5 * analog_room_sigma).max(0.08 * raw_peak);
    let mut onset_blk = 0_usize;
    for (idx, &r) in env_rms.iter().enumerate() {
        if r >= onset_thresh {
            onset_blk = idx;
            break;
        }
    }
    let preroll_frames = ((0.0025 * f64::from(sr)).round() as usize).max(1);
    let playable_onset_frame = (onset_blk * env_blk).saturating_sub(preroll_frames);
    let onset_trim_ms = (playable_onset_frame as f64) * 1_000.0 / f64::from(sr);

    // 3. Measure active foreground K-weighted loudness and compute dynamic-invariant alignment gain
    let raw_lufs_active = measure_active_k_loudness_lufs(&ac_channels, playable_onset_frame, sr);
    let gain_lufs_db = config.target_lufs - raw_lufs_active;
    let gain_peak_cap_db = config.peak_ceiling_dbfs - raw_peak_dbfs;
    let mut applied_lift_db = gain_lufs_db.min(gain_peak_cap_db);
    let applied_lift_lin = 10.0_f64.powf(applied_lift_db / 20.0);

    // 4. Forward 4x-COLA Sine-window Wave-Image transform + Gate-Immune 2-D Phase-Incoherent Floor
    let win = build_sine_window_1024();
    let num_hops = n_frames.div_ceil(EQ_HOP_LEN) + 3;
    let onset_hop = (playable_onset_frame / EQ_HOP_LEN + 3).min(num_hops.saturating_sub(1));
    let hz_per_bin = f64::from(sr) / (EQ_WIN_LEN as f64);
    let parseval_time_norm = 4.0 / ((EQ_WIN_LEN as f64) * (EQ_WIN_LEN as f64));

    // KINGPIN-01 sample-rate-scaled upper-band start bin for Path B (>= 12 kHz, clamped safely below Nyquist)
    let upper_band_min_bin =
        ((12_000.0 / hz_per_bin).round() as usize).clamp(64, EQ_NUM_BINS.saturating_sub(16));

    let mut out_channels: Vec<Vec<f64>> = Vec::with_capacity(wav.channels);
    let mut raw_analog_floor_pow_max = 1.0e-16_f64;
    let mut out_highband_floor_pow_max = 1.0e-16_f64;
    let mut fader_highband_floor_pow_max = 1.0e-16_f64;
    let mut peel_strength_report = 0.0_f64;

    for ac in &ac_channels {
        let mut spec_re = vec![[0.0_f64; EQ_NUM_BINS]; num_hops];
        let mut spec_im = vec![[0.0_f64; EQ_NUM_BINS]; num_hops];
        let mut spec_pow = vec![[0.0_f64; EQ_NUM_BINS]; num_hops];
        let mut re = [0.0_f64; EQ_WIN_LEN];
        let mut im = [0.0_f64; EQ_WIN_LEN];
        let mut hop_broadband_rms = vec![0.0_f64; num_hops];

        for h in 0..num_hops {
            let origin = (h as isize - 3) * (EQ_HOP_LEN as isize);
            let mut e_hop = 0.0_f64;
            for k in 0..EQ_WIN_LEN {
                let idx = origin + (k as isize);
                let s = if idx >= 0 && (idx as usize) < n_frames {
                    ac[idx as usize]
                } else {
                    0.0
                };
                e_hop += s * s;
                re[k] = s * win[k];
                im[k] = 0.0;
            }
            hop_broadband_rms[h] = (e_hop / (EQ_WIN_LEN as f64)).sqrt();
            fft_radix2_eq(&mut re, &mut im, false);
            for b in 0..EQ_NUM_BINS {
                spec_re[h][b] = re[b];
                spec_im[h][b] = im[b];
                spec_pow[h][b] = re[b] * re[b] + im[b] * im[b];
            }
        }

        let mut inst_bin = vec![[0.0_f64; EQ_NUM_BINS]; num_hops];
        let mut phase_accel_err = vec![[PI; EQ_NUM_BINS]; num_hops];
        let expected_step = TAU * (EQ_HOP_LEN as f64) / (EQ_WIN_LEN as f64);
        for h in 1..num_hops {
            for b in 1..(EQ_NUM_BINS - 1) {
                let ph_curr = spec_im[h][b].atan2(spec_re[h][b]);
                let ph_prev = spec_im[h - 1][b].atan2(spec_re[h - 1][b]);
                let dphi = wrap_phase_pi(ph_curr - ph_prev - (b as f64) * expected_step);
                inst_bin[h][b] = (b as f64) + dphi / expected_step;
                if h + 1 < num_hops {
                    let ph_next = spec_im[h + 1][b].atan2(spec_re[h + 1][b]);
                    let d1 = ph_curr - ph_prev;
                    let d2 = ph_next - ph_curr;
                    phase_accel_err[h][b] = wrap_phase_pi(d2 - d1).abs();
                }
            }
        }

        let ungated_rms_min = gate_power_floor.sqrt();
        let pre_hop_indices: Vec<usize> = (3..num_hops.saturating_sub(3))
            .filter(|&h| h + 3 < onset_hop && hop_broadband_rms[h] > ungated_rms_min)
            .collect();
        let tail_hop_indices: Vec<usize> = (3..num_hops.saturating_sub(3))
            .filter(|&h| {
                h > onset_hop + 20
                    && hop_broadband_rms[h] > ungated_rms_min
                    && hop_broadband_rms[h] < raw_peak * 0.008
            })
            .collect();
        let quiet_hop_indices: Vec<usize> = if pre_hop_indices.len() >= 5 {
            pre_hop_indices
        } else {
            tail_hop_indices
        };

        let mut noise_psd = [1.0e-15_f64; EQ_NUM_BINS];
        if quiet_hop_indices.len() >= 5 {
            // Priority Path A: Un-gated pre-onset (or silent decay tail) Rayleigh Q_{1/3} / -ln(1 - 1/3)
            for b in 0..EQ_NUM_BINS {
                let mut vals: Vec<f64> =
                    quiet_hop_indices.iter().map(|&h| spec_pow[h][b]).collect();
                vals.sort_by(|a, b_v| a.partial_cmp(b_v).unwrap_or(std::cmp::Ordering::Equal));
                let q33 = vals[vals.len() / 3].max(1.0e-16);
                noise_psd[b] = q33 / 0.405_465;
            }
        } else {
            // Fallback Path B: 0 ms continuous-sustain clip — upper-band (>= 12 kHz) local minima
            // exhibiting random-phase frequency jitter |f_hat[h,b] - f_hat[h-1,b]| > 0.75 bins!
            let mut incoherent_cells: Vec<f64> = Vec::new();
            for h in 4..num_hops.saturating_sub(3) {
                if hop_broadband_rms[h] <= ungated_rms_min {
                    continue;
                }
                for b in upper_band_min_bin..(EQ_NUM_BINS - 6) {
                    let is_local_min = spec_pow[h][b] <= spec_pow[h][b - 1]
                        && spec_pow[h][b] <= spec_pow[h][b + 1];
                    let phase_jitter = (inst_bin[h][b] - inst_bin[h - 1][b]).abs();
                    if is_local_min && phase_jitter > 0.75 {
                        incoherent_cells.push(spec_pow[h][b]);
                    }
                }
            }
            let flat_psd = if incoherent_cells.len() >= 12 {
                incoherent_cells
                    .sort_by(|a, b_v| a.partial_cmp(b_v).unwrap_or(std::cmp::Ordering::Equal));
                incoherent_cells[(incoherent_cells.len() * 15) / 100].max(1.0e-16) / 0.162_519
            } else {
                // Ultra-clean synthetic or band-limited continuous signal with zero upper-band jitter
                1.0e-15
            };
            noise_psd.fill(flat_psd);
        }

        let mut smooth_noise_psd = [1.0e-15_f64; EQ_NUM_BINS];
        let mut hb_noise_sum = 0.0_f64;
        for (b, slot) in smooth_noise_psd.iter_mut().enumerate() {
            let b0 = b.saturating_sub(2);
            let b1 = (b + 2).min(EQ_NUM_BINS - 1);
            let acc: f64 = noise_psd[b0..=b1].iter().sum();
            *slot = acc / ((b1 - b0 + 1) as f64);
            if (b as f64) * hz_per_bin >= 2_000.0 {
                hb_noise_sum += *slot;
            }
        }
        let ch_hb_floor_pow = (hb_noise_sum * parseval_time_norm).max(1.0e-16);
        raw_analog_floor_pow_max = raw_analog_floor_pow_max.max(ch_hb_floor_pow);
        let ch_hb_floor_dbfs = 10.0 * ch_hb_floor_pow.log10();
        let boosted_floor_dbfs = ch_hb_floor_dbfs + applied_lift_db;

        // 5. Self-Scaling Peel Strength rho in [0, 1] (Law 49.4)
        let needed_peel_db = (boosted_floor_dbfs - config.target_clean_floor_dbfs).max(0.0);
        let bit_starvation = ((13.5 - detected_true_bits) / 4.5).clamp(0.0, 1.0);
        let peel_rho = ((needed_peel_db / 28.0).clamp(0.0, 1.0)).max(bit_starvation * 0.85);
        peel_strength_report = peel_strength_report.max(peel_rho * 100.0);

        if peel_rho < 0.03 {
            // 100% bit-transparent zero-DC wave-image gain alignment on already-clean studio zones
            let mut y = vec![0.0_f64; n_frames];
            let mut wsum = vec![0.0_f64; n_frames];
            for h in 0..num_hops {
                re[0] = spec_re[h][0];
                im[0] = 0.0;
                re[EQ_WIN_LEN / 2] = spec_re[h][EQ_WIN_LEN / 2];
                im[EQ_WIN_LEN / 2] = 0.0;
                for b in 1..(EQ_WIN_LEN / 2) {
                    re[b] = spec_re[h][b];
                    im[b] = spec_im[h][b];
                    re[EQ_WIN_LEN - b] = spec_re[h][b];
                    im[EQ_WIN_LEN - b] = -spec_im[h][b];
                }
                fft_radix2_eq(&mut re, &mut im, true);
                let origin = (h as isize - 3) * (EQ_HOP_LEN as isize);
                for k in 0..EQ_WIN_LEN {
                    let idx = origin + (k as isize);
                    if idx >= 0 && (idx as usize) < n_frames {
                        let u = idx as usize;
                        y[u] += re[k] * win[k];
                        wsum[u] += win[k] * win[k];
                    }
                }
            }
            for i in 0..n_frames {
                y[i] = (y[i] / wsum[i].max(1.0e-12)) * applied_lift_lin;
            }
            let hb_out = ch_hb_floor_pow * applied_lift_lin * applied_lift_lin;
            out_highband_floor_pow_max = out_highband_floor_pow_max.max(hb_out);
            fader_highband_floor_pow_max = fader_highband_floor_pow_max.max(hb_out);
            out_channels.push(y);
            continue;
        }

        // 6. Pitch-Free Second-Order Phase-Acceleration Coherence & Transient Shield
        let mut is_transient_hop = vec![false; num_hops];
        for h in 3..num_hops {
            let prev_r = hop_broadband_rms[h - 2].max(ungated_rms_min);
            let curr_r = hop_broadband_rms[h];
            let jump =
                curr_r > 2.6 * prev_r && curr_r > 5.0 * analog_room_sigma.max(ungated_rms_min);
            if jump || (h + 1 >= onset_hop && h <= onset_hop + 5) {
                for slot in is_transient_hop
                    .iter_mut()
                    .take((h + 5).min(num_hops - 1) + 1)
                    .skip(h.saturating_sub(1))
                {
                    *slot = true;
                }
            }
        }

        let g_floor = 10.0_f64.powf(-72.0 * peel_rho / 20.0);
        let mut raw_gain = vec![[g_floor; EQ_NUM_BINS]; num_hops];

        for h in 0..num_hops {
            if h + 2 < onset_hop && quiet_hop_indices.len() >= 6 {
                raw_gain[h].fill(0.0);
                continue;
            }
            let in_transient = is_transient_hop[h];
            let mut assigned = [false; EQ_NUM_BINS];
            let mut peaks: Vec<(usize, f64)> = Vec::new();

            for b in 1..(EQ_NUM_BINS - 1) {
                let hz = (b as f64) * hz_per_bin;
                let alpha = if hz < 1_200.0 {
                    1.0 + 3.6 * peel_rho
                } else if hz < 3_500.0 {
                    1.0 + 6.5 * peel_rho
                } else {
                    1.0 + 8.5 * peel_rho
                };
                let p = spec_pow[h][b];
                if p >= spec_pow[h][b - 1]
                    && p >= spec_pow[h][b + 1]
                    && p > alpha * smooth_noise_psd[b]
                {
                    peaks.push((b, p));
                }
            }
            peaks.sort_by(|a, b_v| b_v.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

            for (bp, p_curr) in peaks {
                if assigned[bp] {
                    continue;
                }
                let hz = (bp as f64) * hz_per_bin;
                let alpha = if hz < 1_200.0 {
                    1.0 + 3.6 * peel_rho
                } else if hz < 3_500.0 {
                    1.0 + 6.5 * peel_rho
                } else {
                    1.0 + 8.5 * peel_rho
                };
                let thresh = alpha * smooth_noise_psd[bp];

                let pass_power = if in_transient {
                    let trans_gate = if hz > 2_500.0 { 1.8 * thresh } else { thresh };
                    if p_curr < trans_gate {
                        continue;
                    }
                    let h_f1 = (h + 2).min(num_hops - 1);
                    let p_f1 = spec_pow[h_f1][bp - 1]
                        .max(spec_pow[h_f1][bp])
                        .max(spec_pow[h_f1][bp + 1]);
                    p_curr.max(0.85 * p_f1)
                } else {
                    let horizons: [isize; 5] = [-8, -4, 0, 4, 8];
                    let mut valid_p: Vec<f64> = Vec::with_capacity(5);
                    let mut coherent_cnt = 0_usize;
                    let max_accel = 0.58 + 0.45 * (1.0 - peel_rho);

                    for &dh in &horizons {
                        let hh_i = (h as isize) + dh;
                        if hh_i >= (onset_hop as isize) && (hh_i as usize) + 1 < num_hops {
                            let hh = hh_i as usize;
                            let b_lo = bp.saturating_sub(1).max(1);
                            let b_hi = (bp + 1).min(EQ_NUM_BINS - 2);
                            let mut best_b = bp;
                            let mut best_p = spec_pow[hh][bp];
                            for (cand, &cand_p) in
                                spec_pow[hh].iter().enumerate().take(b_hi + 1).skip(b_lo)
                            {
                                if cand_p > best_p {
                                    best_p = cand_p;
                                    best_b = cand;
                                }
                            }
                            valid_p.push(best_p);
                            let is_phase_smooth = phase_accel_err[hh][best_b] <= max_accel;
                            if best_p > 0.90 * thresh && (hz < 700.0 || is_phase_smooth) {
                                coherent_cnt += 1;
                            }
                        }
                    }
                    let req = if valid_p.len() >= 5 {
                        4
                    } else {
                        valid_p.len().saturating_sub(1).max(1)
                    };
                    if coherent_cnt < req {
                        continue;
                    }
                    valid_p
                        .sort_by(|a, b_v| a.partial_cmp(b_v).unwrap_or(std::cmp::Ordering::Equal));
                    valid_p[valid_p.len() / 2]
                };

                let snr_excess = (pass_power - thresh).max(0.0) / (pass_power + 1.0e-30);
                let g_wiener = (snr_excess / (snr_excess + 0.14 * peel_rho))
                    .sqrt()
                    .max(g_floor);
                let lo = bp.saturating_sub(1);
                let hi = (bp + 1).min(EQ_NUM_BINS - 1);
                for b in lo..=hi {
                    raw_gain[h][b] = raw_gain[h][b].max(g_wiener);
                    assigned[b] = true;
                }
            }
        }

        let mut gain = raw_gain.clone();
        for b in 0..EQ_NUM_BINS {
            for h in (onset_hop + 1)..num_hops.saturating_sub(1) {
                if !is_transient_hop[h] {
                    gain[h][b] = 0.25 * raw_gain[h - 1][b]
                        + 0.50 * raw_gain[h][b]
                        + 0.25 * raw_gain[h + 1][b];
                }
            }
        }

        // 7. Proportional Complex Phasor De-Gritting scaled by bit_starvation
        let mut out_re = vec![[0.0_f64; EQ_NUM_BINS]; num_hops];
        let mut out_im = vec![[0.0_f64; EQ_NUM_BINS]; num_hops];

        for h in 0..num_hops {
            let in_transient = is_transient_hop[h];
            for b in 0..EQ_NUM_BINS {
                let g = gain[h][b];
                let xr = spec_re[h][b] * g;
                let xi = spec_im[h][b] * g;
                if bit_starvation < 0.05
                    || in_transient
                    || g <= g_floor * 1.5
                    || b == 0
                    || b >= EQ_NUM_BINS - 1
                {
                    out_re[h][b] = xr;
                    out_im[h][b] = xi;
                    continue;
                }
                let omega_step = TAU * inst_bin[h][b] * (EQ_HOP_LEN as f64) / (EQ_WIN_LEN as f64);
                let radius: isize = if (b as f64) * hz_per_bin < 520.0 {
                    1
                } else {
                    2
                };
                let mut acc_r = 0.0_f64;
                let mut acc_i = 0.0_f64;
                let mut w_tot = 0.0_f64;
                for d in -radius..=radius {
                    let hh_i = (h as isize) + d;
                    if hh_i < (onset_hop as isize) || (hh_i as usize) >= num_hops {
                        continue;
                    }
                    let hh = hh_i as usize;
                    if is_transient_hop[hh] && d != 0 {
                        continue;
                    }
                    let rot = -(d as f64) * omega_step;
                    let (sr_ang, cr_ang) = rot.sin_cos();
                    let vr = spec_re[hh][b] * gain[hh][b];
                    let vi = spec_im[hh][b] * gain[hh][b];
                    let dr = vr * cr_ang - vi * sr_ang;
                    let di = vr * sr_ang + vi * cr_ang;
                    let wt = if d == 0 {
                        1.0
                    } else if d.abs() == 1 {
                        0.55 * bit_starvation
                    } else {
                        0.25 * bit_starvation
                    };
                    acc_r += wt * dr;
                    acc_i += wt * di;
                    w_tot += wt;
                }
                out_re[h][b] = acc_r / w_tot.max(1.0e-12);
                out_im[h][b] = acc_i / w_tot.max(1.0e-12);
            }
        }

        let audit_hops: Vec<usize> = if !quiet_hop_indices.is_empty() {
            quiet_hop_indices.clone()
        } else {
            (3..num_hops.saturating_sub(3)).collect()
        };
        let mut out_hb_acc = 0.0_f64;
        let mut fader_hb_acc = 0.0_f64;
        let mut hb_cnt = 0_usize;
        for &h in &audit_hops {
            let mut e_out = 0.0_f64;
            let mut e_fad = 0.0_f64;
            for b in 0..EQ_NUM_BINS {
                if (b as f64) * hz_per_bin >= 2_500.0 {
                    if quiet_hop_indices.is_empty() && gain[h][b] > g_floor * 2.0 {
                        continue;
                    }
                    let rr = out_re[h][b] * applied_lift_lin;
                    let ii = out_im[h][b] * applied_lift_lin;
                    e_out += rr * rr + ii * ii;
                    e_fad += spec_pow[h][b] * applied_lift_lin * applied_lift_lin;
                }
            }
            out_hb_acc += e_out * parseval_time_norm;
            fader_hb_acc += e_fad * parseval_time_norm;
            hb_cnt += 1;
        }
        if hb_cnt > 0 {
            out_highband_floor_pow_max =
                out_highband_floor_pow_max.max((out_hb_acc / (hb_cnt as f64)).max(1.0e-18));
            fader_highband_floor_pow_max =
                fader_highband_floor_pow_max.max((fader_hb_acc / (hb_cnt as f64)).max(1.0e-18));
        }

        let mut y = vec![0.0_f64; n_frames];
        let mut wsum = vec![0.0_f64; n_frames];
        for h in 0..num_hops {
            re[0] = out_re[h][0];
            im[0] = 0.0;
            re[EQ_WIN_LEN / 2] = out_re[h][EQ_WIN_LEN / 2];
            im[EQ_WIN_LEN / 2] = 0.0;
            for b in 1..(EQ_WIN_LEN / 2) {
                re[b] = out_re[h][b];
                im[b] = out_im[h][b];
                re[EQ_WIN_LEN - b] = out_re[h][b];
                im[EQ_WIN_LEN - b] = -out_im[h][b];
            }
            fft_radix2_eq(&mut re, &mut im, true);
            let origin = (h as isize - 3) * (EQ_HOP_LEN as isize);
            for k in 0..EQ_WIN_LEN {
                let idx = origin + (k as isize);
                if idx >= 0 && (idx as usize) < n_frames {
                    let u = idx as usize;
                    y[u] += re[k] * win[k];
                    wsum[u] += win[k] * win[k];
                }
            }
        }
        for i in 0..n_frames {
            y[i] = (y[i] / wsum[i].max(1.0e-12)) * applied_lift_lin;
        }
        out_channels.push(y);
    }

    let mut out_peak = 1.0e-15_f64;
    for ch in &out_channels {
        for &v in ch {
            out_peak = out_peak.max(v.abs());
        }
    }
    let ceil_lin = 10.0_f64.powf(config.peak_ceiling_dbfs / 20.0);
    if out_peak > ceil_lin {
        let trim = ceil_lin / out_peak;
        for ch in &mut out_channels {
            for sample in ch.iter_mut() {
                *sample *= trim;
            }
        }
        applied_lift_db += 20.0 * trim.log10();
        out_peak = ceil_lin;
    }

    let out_peak_dbfs = 20.0 * out_peak.log10();
    let out_lufs_active = measure_active_k_loudness_lufs(&out_channels, playable_onset_frame, sr);
    let raw_analog_floor_dbfs = 10.0 * raw_analog_floor_pow_max.log10();
    let out_highband_floor_dbfs = 10.0 * out_highband_floor_pow_max.log10();
    let fader_boosted_floor_dbfs = 10.0 * fader_highband_floor_pow_max.log10();
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1_000.0;

    EqualDepthWaveImageResult {
        receipt: EqualDepthZoneReceipt {
            label: config.label,
            container_bits: wav.bits_per_sample,
            detected_true_bits,
            detected_quantum_lsb,
            is_prenormalized_imposter,
            raw_peak_dbfs,
            raw_lufs_active,
            raw_analog_floor_dbfs,
            raw_intrinsic_snr_db: raw_peak_dbfs - raw_analog_floor_dbfs,
            applied_lift_db,
            original_capture_gain_offset_db: -applied_lift_db,
            peel_strength_pct: peel_strength_report,
            out_peak_dbfs,
            out_lufs_active,
            out_highband_floor_dbfs,
            fader_boosted_floor_dbfs,
            floor_advantage_over_fader_db: (fader_boosted_floor_dbfs - out_highband_floor_dbfs)
                .max(0.0),
            playable_onset_frame,
            onset_trim_ms,
            dc_offset_removed_lsbs: max_dc_lsbs,
            elapsed_ms,
        },
        out_channels,
        sample_rate: sr,
    }
}

/// Applies the Right-Pane `Dynamic Velocity Blend` slider (`0.0 = 100%` consistent Equal-Depth
/// `-16.0 LUFS` foreground; `1.0 = 100%` original capture dynamic spread) in `32-bit` floating point
/// to the hiss-free `24-bit` Equal-Depth master without ever re-introducing hiss or low-bit grit.
pub fn apply_dynamic_velocity_blend(
    out_channels: &[Vec<f64>],
    original_capture_gain_offset_db: f64,
    velocity_offset_blend: f64,
) -> Vec<Vec<f32>> {
    let blend = if velocity_offset_blend.is_finite() {
        velocity_offset_blend.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let safe_offset_db = if original_capture_gain_offset_db.is_finite() {
        original_capture_gain_offset_db.clamp(-144.0, 144.0)
    } else {
        0.0
    };
    let gain_db = blend * safe_offset_db;
    let gain_lin = 10.0_f64.powf(gain_db / 20.0);
    out_channels
        .iter()
        .map(|ch| {
            ch.iter()
                .map(|&v| {
                    let sv = if v.is_finite() { v } else { 0.0 };
                    (sv * gain_lin) as f32
                })
                .collect()
        })
        .collect()
}

/// Renders a strictly locked Two-Take Stereo `24-bit` A/B comparison `WAVE` byte buffer where
/// **Take 1 = Untouched Raw Audio** and **Take 2 = Equal-Depth `24-Bit` Re-Recorded Output**
/// aligned at identical playable onset frame `n0`.
pub fn build_locked_two_take_ab_wav_24bit(
    raw_wav: &UniversalWav,
    rerecorded: &EqualDepthWaveImageResult,
    note_duration_frames: Option<usize>,
    gap_frames: usize,
) -> Vec<u8> {
    let n0 = rerecorded.receipt.playable_onset_frame;
    let raw_total = if raw_wav.ch_data.is_empty() {
        0
    } else {
        raw_wav.ch_data.iter().map(Vec::len).min().unwrap_or(0)
    };
    let rec_total = if rerecorded.out_channels.is_empty() {
        0
    } else {
        rerecorded
            .out_channels
            .iter()
            .map(Vec::len)
            .min()
            .unwrap_or(0)
    };
    let avail = raw_total.min(rec_total).saturating_sub(n0);
    let take_frames = note_duration_frames.map_or(avail, |req| avail.min(req));
    let total_len = take_frames.saturating_mul(2).saturating_add(gap_frames);
    let mut ab_l = vec![0.0_f64; total_len];
    let mut ab_r = vec![0.0_f64; total_len];
    let fade_len = ((0.030 * f64::from(rerecorded.sample_rate)) as usize)
        .min(take_frames / 4)
        .max(1);

    for idx in 0..take_frames {
        let src = n0 + idx;
        let env = if idx + fade_len > take_frames {
            let rem = (take_frames - idx) as f64 / (fade_len as f64);
            0.5 * (1.0 - (PI * rem).cos())
        } else {
            1.0
        };
        let raw_l_val = raw_wav.ch_data[0][src];
        let raw_l = if raw_l_val.is_finite() {
            raw_l_val
        } else {
            0.0
        };
        let raw_r_val = if raw_wav.channels > 1 && raw_wav.ch_data.len() > 1 {
            raw_wav.ch_data[1][src]
        } else {
            raw_l
        };
        let raw_r = if raw_r_val.is_finite() {
            raw_r_val
        } else {
            0.0
        };
        ab_l[idx] = raw_l * env;
        ab_r[idx] = raw_r * env;

        let rec_l_val = rerecorded.out_channels[0][src];
        let rec_l = if rec_l_val.is_finite() {
            rec_l_val
        } else {
            0.0
        };
        let rec_r_val = if rerecorded.out_channels.len() > 1 {
            rerecorded.out_channels[1][src]
        } else {
            rec_l
        };
        let rec_r = if rec_r_val.is_finite() {
            rec_r_val
        } else {
            0.0
        };
        let t2 = take_frames + gap_frames + idx;
        ab_l[t2] = rec_l * env;
        ab_r[t2] = rec_r * env;
    }

    encode_stereo_24bit_tpdf_wav_bytes(&ab_l, &ab_r, rerecorded.sample_rate)
}

/// Fixed bounded streaming chunk size (`32,768` frames = `64` hops of `512` frames) for
/// arbitrary-length polyphonic full-mix archival re-recording without `6 s` or `30 s` truncation.
pub const ARCHIVAL_STREAM_CHUNK_FRAMES: usize = 32_768;
const ARCHIVAL_SPLICER_HOP: usize = EQ_WIN_LEN / 2;

/// Per-band archival headroom diagnostics computed during a full-mix streaming splice pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FullMixArchivalBandMetrics {
    pub label: &'static str,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub crest_db: f64,
    pub subsonic_excursion_ratio: f64,
    pub energy_share_pct: f64,
}

/// Result and 4-band transducer headroom receipt from `stream_full_mix_archival_spliced_master`.
#[derive(Debug, Clone, PartialEq)]
pub struct FullMixArchivalSplicedResult {
    pub sample_rate: u32,
    pub total_frames: usize,
    pub chunk_frames: usize,
    pub chunks_processed: usize,
    pub null_residual_dbfs: f64,
    pub max_abs_reconstruction_err: f64,
    pub dc_offset_left: f64,
    pub dc_offset_right: f64,
    pub subsonic_excursion_ratio: f64,
    pub bands: [FullMixArchivalBandMetrics; 4],
    pub wav_24bit_tpdf_bytes: Vec<u8>,
}

impl FullMixArchivalSplicedResult {
    /// Compact one-line summary for archival export receipts and CLI/UI diagnostics.
    pub fn one_line_summary(&self) -> String {
        let dur_s = if self.sample_rate > 0 {
            (self.total_frames as f64) / f64::from(self.sample_rate)
        } else {
            0.0
        };
        format!(
            "Full-Mix Archival ({:.1}s @ {}Hz, null {:.1} dBFS) | Sub {:.1} dBFS ({:.0}%) | LowMid {:.1} dBFS ({:.0}%) | VocalMid {:.1} dBFS ({:.0}%) | Air {:.1} dBFS ({:.0}%)",
            dur_s,
            self.sample_rate,
            self.null_residual_dbfs,
            self.bands[0].rms_dbfs,
            self.bands[0].energy_share_pct,
            self.bands[1].rms_dbfs,
            self.bands[1].energy_share_pct,
            self.bands[2].rms_dbfs,
            self.bands[2].energy_share_pct,
            self.bands[3].rms_dbfs,
            self.bands[3].energy_share_pct
        )
    }
}

#[inline]
fn archival_raised_cosine_lp(freq_hz: f64, fc_hz: f64, half_width_hz: f64) -> f64 {
    let lo = fc_hz - half_width_hz;
    let hi = fc_hz + half_width_hz;
    if freq_hz <= lo {
        1.0
    } else if freq_hz >= hi {
        0.0
    } else {
        let u = (freq_hz - lo) / (2.0 * half_width_hz);
        0.5 * (1.0 + (PI * u).cos())
    }
}

#[inline]
fn archival_lin_to_dbfs(amp: f64) -> f64 {
    if amp <= 1.0e-8 {
        -160.0
    } else {
        20.0 * amp.log10()
    }
}

struct ArchivalFft1024 {
    bit_rev: [u16; EQ_WIN_LEN],
    cos_fwd: [f64; ARCHIVAL_SPLICER_HOP],
    sin_fwd: [f64; ARCHIVAL_SPLICER_HOP],
}

impl ArchivalFft1024 {
    fn new() -> Self {
        let mut bit_rev = [0_u16; EQ_WIN_LEN];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            let mut x = i;
            let mut r = 0_usize;
            for _ in 0..10 {
                r = (r << 1) | (x & 1);
                x >>= 1;
            }
            *slot = r as u16;
        }
        let mut cos_fwd = [0.0_f64; ARCHIVAL_SPLICER_HOP];
        let mut sin_fwd = [0.0_f64; ARCHIVAL_SPLICER_HOP];
        for k in 0..ARCHIVAL_SPLICER_HOP {
            let ang = -TAU * (k as f64) / (EQ_WIN_LEN as f64);
            cos_fwd[k] = ang.cos();
            sin_fwd[k] = ang.sin();
        }
        Self {
            bit_rev,
            cos_fwd,
            sin_fwd,
        }
    }

    fn transform_inplace(
        &self,
        re: &mut [f64; EQ_WIN_LEN],
        im: &mut [f64; EQ_WIN_LEN],
        inverse: bool,
    ) {
        for (i, &rev) in self.bit_rev.iter().take(EQ_WIN_LEN).enumerate() {
            let j = usize::from(rev);
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let sign = if inverse { -1.0 } else { 1.0 };
        let mut half = 1_usize;
        let mut step = ARCHIVAL_SPLICER_HOP;
        while half < EQ_WIN_LEN {
            let len = half << 1;
            let mut base = 0_usize;
            while base < EQ_WIN_LEN {
                for j in 0..half {
                    let tw = j * step;
                    let wr = self.cos_fwd[tw];
                    let wi = sign * self.sin_fwd[tw];
                    let i0 = base + j;
                    let i1 = i0 + half;
                    let tr = re[i1] * wr - im[i1] * wi;
                    let ti = re[i1] * wi + im[i1] * wr;
                    re[i1] = re[i0] - tr;
                    im[i1] = im[i0] - ti;
                    re[i0] += tr;
                    im[i0] += ti;
                }
                base += len;
            }
            half = len;
            step >>= 1;
        }
        if inverse {
            let inv_n = 1.0 / (EQ_WIN_LEN as f64);
            for i in 0..EQ_WIN_LEN {
                re[i] *= inv_n;
                im[i] *= inv_n;
            }
        }
    }
}

/// Streams a `UniversalWav` of arbitrary multi-minute length in fixed `32,768`-frame `2x`-COLA
/// Malvar-sine (`1,024`-window, `512`-hop) overlap-add windows without truncating at `6 s` or `30 s`,
/// computing 4-band orthogonal zero-phase transducer headroom diagnostics (`SubBassDriver`,
/// `LowMidWoofer`, `VocalPresenceMid`, `TrebleRibbonAir`) while preserving `100%` polyphonic phase
/// coherence (`<= -120 dBFS` null residual) and streaming `24`-bit TPDF-dithered export parity.
pub fn stream_full_mix_archival_spliced_master(
    wav: &UniversalWav,
    emit_wav_24bit: bool,
) -> FullMixArchivalSplicedResult {
    const BAND_LABELS: [&str; 4] = [
        "SubBassDriver (18-90 Hz)",
        "LowMidWoofer (90-320 Hz)",
        "VocalPresenceMid (320-3200 Hz)",
        "TrebleRibbonAir (3200 Hz-Nyquist)",
    ];
    let sr = wav.sample_rate.clamp(8_000, 384_000);
    let total_frames = if wav.ch_data.is_empty() {
        0
    } else {
        wav.ch_data.iter().map(Vec::len).min().unwrap_or(0)
    };
    let left_src: &[f64] = wav.ch_data.first().map_or(&[], Vec::as_slice);
    let right_src: &[f64] = if wav.ch_data.len() > 1 {
        wav.ch_data[1].as_slice()
    } else {
        left_src
    };

    let win = build_sine_window_1024();
    let fft = ArchivalFft1024::new();
    let df = f64::from(sr) / (EQ_WIN_LEN as f64);
    let mut masks = [[0.0_f64; EQ_NUM_BINS]; 4];
    let [r0, r1, r2, r3] = &mut masks;
    for (k, (((s0, s1), s2), s3)) in r0
        .iter_mut()
        .zip(r1.iter_mut())
        .zip(r2.iter_mut())
        .zip(r3.iter_mut())
        .enumerate()
    {
        let freq_hz = (k as f64) * df;
        let lp1 = archival_raised_cosine_lp(freq_hz, 90.0, 42.0);
        let lp2 = archival_raised_cosine_lp(freq_hz, 320.0, 60.0);
        let lp3 = archival_raised_cosine_lp(freq_hz, 3_200.0, 480.0);
        let m0 = lp1;
        let m1 = (lp2 - lp1).clamp(0.0, 1.0);
        let m2 = (lp3 - lp2).clamp(0.0, 1.0);
        let m3 = (1.0 - m0 - m1 - m2).clamp(0.0, 1.0);
        *s0 = m0;
        *s1 = m1;
        *s2 = m2;
        *s3 = m3;
    }

    let mut wav_bytes = if emit_wav_24bit {
        let data_bytes = (total_frames.saturating_mul(6)) as u32;
        let riff_size = 36_u32.saturating_add(data_bytes);
        let mut buf = Vec::with_capacity(44 + total_frames.saturating_mul(6));
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&riff_size.to_le_bytes());
        buf.extend_from_slice(b"WAVEfmt ");
        buf.extend_from_slice(&16_u32.to_le_bytes());
        buf.extend_from_slice(&1_u16.to_le_bytes());
        buf.extend_from_slice(&2_u16.to_le_bytes());
        buf.extend_from_slice(&sr.to_le_bytes());
        buf.extend_from_slice(&(sr.saturating_mul(6)).to_le_bytes());
        buf.extend_from_slice(&6_u16.to_le_bytes());
        buf.extend_from_slice(&24_u16.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_bytes.to_le_bytes());
        buf
    } else {
        Vec::new()
    };

    let mut dither_state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next_tpdf = || -> f64 {
        dither_state = dither_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let u1 = ((dither_state >> 32) as f64) / (u32::MAX as f64);
        dither_state = dither_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let u2 = ((dither_state >> 32) as f64) / (u32::MAX as f64);
        (u1 - u2) / 8_388_608.0
    };

    let mut prev_in_l = [0.0_f64; ARCHIVAL_SPLICER_HOP];
    let mut prev_in_r = [0.0_f64; ARCHIVAL_SPLICER_HOP];
    let mut out_ov_l = [[0.0_f64; ARCHIVAL_SPLICER_HOP]; 4];
    let mut out_ov_r = [[0.0_f64; ARCHIVAL_SPLICER_HOP]; 4];
    let mut fft_re = [0.0_f64; EQ_WIN_LEN];
    let mut fft_im = [0.0_f64; EQ_WIN_LEN];
    let mut spec_l_re = [0.0_f64; EQ_WIN_LEN];
    let mut spec_l_im = [0.0_f64; EQ_WIN_LEN];
    let mut spec_r_re = [0.0_f64; EQ_WIN_LEN];
    let mut spec_r_im = [0.0_f64; EQ_WIN_LEN];

    let mut dc_sum_l = 0.0_f64;
    let mut dc_sum_r = 0.0_f64;
    let mut err_sq_sum = 0.0_f64;
    let mut max_abs_err = 0.0_f64;
    let mut subsonic_total_spec = 0.0_f64;
    let mut full_band_spec = 0.0_f64;
    let mut band_peak = [0.0_f64; 4];
    let mut band_sq = [0.0_f64; 4];
    let mut band_sub_spec = [0.0_f64; 4];
    let mut band_tot_spec = [0.0_f64; 4];
    let mut chunks_processed = 0_usize;
    let mut first_hop_primed = false;

    let mut process_hop = |new_l: &[f64; ARCHIVAL_SPLICER_HOP],
                           new_r: &[f64; ARCHIVAL_SPLICER_HOP],
                           emit_count: usize| {
        for n in 0..ARCHIVAL_SPLICER_HOP {
            let w0 = win[n];
            let w1 = win[n + ARCHIVAL_SPLICER_HOP];
            fft_re[n] = prev_in_l[n] * w0;
            fft_im[n] = prev_in_r[n] * w0;
            fft_re[n + ARCHIVAL_SPLICER_HOP] = new_l[n] * w1;
            fft_im[n + ARCHIVAL_SPLICER_HOP] = new_r[n] * w1;
        }
        fft.transform_inplace(&mut fft_re, &mut fft_im, false);

        for k in 0..EQ_NUM_BINS {
            let nk = if k == 0 { 0 } else { EQ_WIN_LEN - k };
            let zr = fft_re[k];
            let zi = fft_im[k];
            let czr = fft_re[nk];
            let czi = -fft_im[nk];
            let xl_r = 0.5 * (zr + czr);
            let xl_i = 0.5 * (zi + czi);
            let xr_r = 0.5 * (zi - czi);
            let xr_i = -0.5 * (zr - czr);

            spec_l_re[k] = xl_r;
            spec_l_im[k] = xl_i;
            spec_r_re[k] = xr_r;
            spec_r_im[k] = xr_i;
            if k > 0 && k < ARCHIVAL_SPLICER_HOP {
                spec_l_re[nk] = xl_r;
                spec_l_im[nk] = -xl_i;
                spec_r_re[nk] = xr_r;
                spec_r_im[nk] = -xr_i;
            }

            let weight_sym = if k == 0 || k == ARCHIVAL_SPLICER_HOP {
                1.0
            } else {
                2.0
            };
            let bin_e = weight_sym * (xl_r * xl_r + xl_i * xl_i + xr_r * xr_r + xr_i * xr_i);
            let is_sub = (k as f64) * df < 18.0;
            full_band_spec += bin_e;
            if is_sub {
                subsonic_total_spec += bin_e;
            }
            for b in 0..4 {
                let m = masks[b][k];
                let be = m * m * bin_e;
                band_tot_spec[b] += be;
                if is_sub {
                    band_sub_spec[b] += be;
                }
            }
        }

        let mut cur_l = [[0.0_f64; ARCHIVAL_SPLICER_HOP]; 4];
        let mut cur_r = [[0.0_f64; ARCHIVAL_SPLICER_HOP]; 4];
        let mut next_ov_l = [[0.0_f64; ARCHIVAL_SPLICER_HOP]; 4];
        let mut next_ov_r = [[0.0_f64; ARCHIVAL_SPLICER_HOP]; 4];

        for &(b0, b1) in &[(0_usize, 1_usize), (2_usize, 3_usize)] {
            for k in 0..EQ_WIN_LEN {
                let mk = if k <= ARCHIVAL_SPLICER_HOP {
                    k
                } else {
                    EQ_WIN_LEN - k
                };
                let m0 = masks[b0][mk];
                let m1 = masks[b1][mk];
                let xr = spec_l_re[k];
                let xi = spec_l_im[k];
                fft_re[k] = m0 * xr - m1 * xi;
                fft_im[k] = m0 * xi + m1 * xr;
            }
            fft.transform_inplace(&mut fft_re, &mut fft_im, true);
            for n in 0..ARCHIVAL_SPLICER_HOP {
                let w0 = win[n];
                let w1 = win[n + ARCHIVAL_SPLICER_HOP];
                cur_l[b0][n] = out_ov_l[b0][n] + fft_re[n] * w0;
                cur_l[b1][n] = out_ov_l[b1][n] + fft_im[n] * w0;
                next_ov_l[b0][n] = fft_re[n + ARCHIVAL_SPLICER_HOP] * w1;
                next_ov_l[b1][n] = fft_im[n + ARCHIVAL_SPLICER_HOP] * w1;
            }

            for k in 0..EQ_WIN_LEN {
                let mk = if k <= ARCHIVAL_SPLICER_HOP {
                    k
                } else {
                    EQ_WIN_LEN - k
                };
                let m0 = masks[b0][mk];
                let m1 = masks[b1][mk];
                let xr = spec_r_re[k];
                let xi = spec_r_im[k];
                fft_re[k] = m0 * xr - m1 * xi;
                fft_im[k] = m0 * xi + m1 * xr;
            }
            fft.transform_inplace(&mut fft_re, &mut fft_im, true);
            for n in 0..ARCHIVAL_SPLICER_HOP {
                let w0 = win[n];
                let w1 = win[n + ARCHIVAL_SPLICER_HOP];
                cur_r[b0][n] = out_ov_r[b0][n] + fft_re[n] * w0;
                cur_r[b1][n] = out_ov_r[b1][n] + fft_im[n] * w0;
                next_ov_r[b0][n] = fft_re[n + ARCHIVAL_SPLICER_HOP] * w1;
                next_ov_r[b1][n] = fft_im[n + ARCHIVAL_SPLICER_HOP] * w1;
            }
        }

        if first_hop_primed && emit_count > 0 {
            let valid = emit_count.min(ARCHIVAL_SPLICER_HOP);
            for n in 0..valid {
                let mut sum_l = 0.0_f64;
                let mut sum_r = 0.0_f64;
                for b in 0..4 {
                    let sl = cur_l[b][n];
                    let sr_v = cur_r[b][n];
                    sum_l += sl;
                    sum_r += sr_v;
                    let pk = sl.abs().max(sr_v.abs());
                    if pk > band_peak[b] {
                        band_peak[b] = pk;
                    }
                    band_sq[b] += sl * sl + sr_v * sr_v;
                }
                let el = (sum_l - prev_in_l[n]).abs();
                let er = (sum_r - prev_in_r[n]).abs();
                err_sq_sum += el * el + er * er;
                max_abs_err = max_abs_err.max(el).max(er);

                if emit_wav_24bit {
                    for sample in [sum_l, sum_r] {
                        let clean = if sample.is_finite() { sample } else { 0.0 };
                        let q24 = ((clean + next_tpdf()) * 8_388_607.0)
                            .round()
                            .clamp(-8_388_608.0, 8_388_607.0)
                            as i32;
                        let le = q24.to_le_bytes();
                        wav_bytes.push(le[0]);
                        wav_bytes.push(le[1]);
                        wav_bytes.push(le[2]);
                    }
                }
            }
        } else {
            first_hop_primed = true;
        }

        prev_in_l = *new_l;
        prev_in_r = *new_r;
        out_ov_l = next_ov_l;
        out_ov_r = next_ov_r;
    };

    if total_frames > 0 {
        let mut pending_l = [0.0_f64; ARCHIVAL_SPLICER_HOP];
        let mut pending_r = [0.0_f64; ARCHIVAL_SPLICER_HOP];
        let mut pending_len = 0_usize;

        let mut chunk_start = 0_usize;
        while chunk_start < total_frames {
            let chunk_end = (chunk_start + ARCHIVAL_STREAM_CHUNK_FRAMES).min(total_frames);
            chunks_processed += 1;
            for idx in chunk_start..chunk_end {
                let l_raw = left_src[idx];
                let r_raw = right_src[idx];
                let l = if l_raw.is_finite() { l_raw } else { 0.0 };
                let r = if r_raw.is_finite() { r_raw } else { 0.0 };
                dc_sum_l += l;
                dc_sum_r += r;
                pending_l[pending_len] = l;
                pending_r[pending_len] = r;
                pending_len += 1;
                if pending_len == ARCHIVAL_SPLICER_HOP {
                    process_hop(&pending_l, &pending_r, ARCHIVAL_SPLICER_HOP);
                    pending_len = 0;
                }
            }
            chunk_start = chunk_end;
        }

        let tail_valid = if pending_len > 0 {
            let mut pad_l = [0.0_f64; ARCHIVAL_SPLICER_HOP];
            let mut pad_r = [0.0_f64; ARCHIVAL_SPLICER_HOP];
            pad_l[..pending_len].copy_from_slice(&pending_l[..pending_len]);
            pad_r[..pending_len].copy_from_slice(&pending_r[..pending_len]);
            process_hop(&pad_l, &pad_r, ARCHIVAL_SPLICER_HOP);
            pending_len
        } else {
            ARCHIVAL_SPLICER_HOP
        };
        let zeros = [0.0_f64; ARCHIVAL_SPLICER_HOP];
        process_hop(&zeros, &zeros, tail_valid);
    }

    let total_samples = (total_frames.max(1) as f64) * 2.0;
    let null_rms = (err_sq_sum / total_samples).sqrt();
    let null_residual_dbfs = if null_rms <= 1.0e-15 {
        -300.0
    } else {
        20.0 * null_rms.log10()
    };
    let total_band_sq: f64 = band_sq.iter().sum();
    let mut bands = [FullMixArchivalBandMetrics {
        label: BAND_LABELS[0],
        peak_dbfs: -160.0,
        rms_dbfs: -160.0,
        crest_db: 0.0,
        subsonic_excursion_ratio: 0.0,
        energy_share_pct: 0.0,
    }; 4];
    for (b, slot) in bands.iter_mut().enumerate() {
        let pk_db = archival_lin_to_dbfs(band_peak[b]);
        let rms_db = archival_lin_to_dbfs((band_sq[b] / total_samples).sqrt());
        *slot = FullMixArchivalBandMetrics {
            label: BAND_LABELS[b],
            peak_dbfs: pk_db,
            rms_dbfs: rms_db,
            crest_db: (pk_db - rms_db).max(0.0),
            subsonic_excursion_ratio: if band_tot_spec[b] > 1.0e-30 {
                (band_sub_spec[b] / band_tot_spec[b]).clamp(0.0, 1.0)
            } else {
                0.0
            },
            energy_share_pct: if total_band_sq > 1.0e-30 {
                100.0 * band_sq[b] / total_band_sq
            } else {
                0.0
            },
        };
    }

    FullMixArchivalSplicedResult {
        sample_rate: sr,
        total_frames,
        chunk_frames: ARCHIVAL_STREAM_CHUNK_FRAMES,
        chunks_processed,
        null_residual_dbfs,
        max_abs_reconstruction_err: max_abs_err,
        dc_offset_left: dc_sum_l / (total_frames.max(1) as f64),
        dc_offset_right: dc_sum_r / (total_frames.max(1) as f64),
        subsonic_excursion_ratio: if full_band_spec > 1.0e-30 {
            (subsonic_total_spec / full_band_spec).clamp(0.0, 1.0)
        } else {
            0.0
        },
        bands,
        wav_24bit_tpdf_bytes: wav_bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthesize_piano_like_16bit(
        sr: u32,
        frames: usize,
        onset: usize,
        peak_amp: f64,
        hiss_amp: f64,
        dc_lsbs: f64,
    ) -> UniversalWav {
        let mut left = vec![0.0_f64; frames];
        let mut right = vec![0.0_f64; frames];
        let mut rng: u64 = 0x517C_C1B7_2722_0A95;
        let mut next_hiss = || -> f64 {
            rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let u1 = ((rng >> 32) as f64) / (u32::MAX as f64);
            rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let u2 = ((rng >> 32) as f64) / (u32::MAX as f64);
            (u1 + u2 - 1.0) * hiss_amp
        };
        let dc = dc_lsbs / 32_768.0;
        for i in 0..frames {
            let hl = next_hiss();
            let hr = next_hiss();
            let mut sig = 0.0_f64;
            if i >= onset {
                let t = ((i - onset) as f64) / f64::from(sr);
                let f0 = 440.0;
                for p in 1..=6_usize {
                    let pf = p as f64;
                    let fp = f0 * pf * (1.0 + 0.00045 * pf * pf).sqrt();
                    let env = (-t * (1.0 + 0.30 * pf)).exp();
                    sig += (peak_amp * 0.68 / (pf * pf)) * env * (TAU * fp * t).sin();
                }
            }
            left[i] = ((dc + sig + hl) * 32_768.0)
                .round()
                .clamp(-32_768.0, 32_767.0)
                / 32_768.0;
            right[i] = ((dc + 0.86 * sig + hr) * 32_768.0)
                .round()
                .clamp(-32_768.0, 32_767.0)
                / 32_768.0;
        }
        UniversalWav {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 16,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![left, right],
        }
    }

    #[test]
    fn law49_prenormalized_16bit_imposter_quantum_step_and_hiss_suppression() {
        let sr = 44_100_u32;
        // -43.2 dBFS peak (~227 total p2p steps = ~8.82 bits) + -78 dBFS preamp hiss
        let raw_pp = synthesize_piano_like_16bit(sr, 66_150, 8_820, 0.006_9, 0.000_13, 17.0);
        let dc = 17.0 / 32_768.0;
        let raw_ac_pk = raw_pp.ch_data[0]
            .iter()
            .fold(0.0_f64, |m, &v| m.max((v - dc).abs()));
        let dumb_gain = 10.0_f64.powf(-1.10 / 20.0) / raw_ac_pk;

        let imp_ch: Vec<Vec<f64>> = raw_pp
            .ch_data
            .iter()
            .map(|ch| {
                ch.iter()
                    .map(|&v| {
                        (((v - dc) * dumb_gain) * 32_767.0)
                            .round()
                            .clamp(-32_768.0, 32_767.0)
                            / 32_768.0
                    })
                    .collect()
            })
            .collect();
        let imposter_wav = UniversalWav {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 16,
            format_tag: 1,
            sub_format: 1,
            ch_data: imp_ch,
        };

        let res = rerecord_to_equal_depth_studio_canvas(
            &imposter_wav,
            EqualDepthConfig {
                label: String::from("PreNorm16b.Imposter"),
                ..EqualDepthConfig::default()
            },
        );
        let r = &res.receipt;
        assert!(
            r.detected_quantum_lsb >= 100.0,
            "expected >= 100 LSB quantum step on -1.1 dBFS imposter, got {}",
            r.detected_quantum_lsb
        );
        assert!(
            (r.detected_true_bits - 8.8).abs() < 0.35,
            "expected true bits within 0.35 of 8.8, got {}",
            r.detected_true_bits
        );
        assert!(r.is_prenormalized_imposter);
        assert!(
            r.floor_advantage_over_fader_db >= 55.0,
            "expected >= +55 dB baked-in hiss suppression, got {} dB",
            r.floor_advantage_over_fader_db
        );
    }

    #[test]
    fn law49_gate_immune_preroll_continuous_sawtooth_and_multidynamic_convergence() {
        let sr = 44_100_u32;
        let frames = 66_150_usize;

        // 1. -300 dBFS hard-gated pre-roll (first 200 ms exact 0.0) followed by tone + -92 dBFS un-gated tail
        let mut gated_l = vec![0.0_f64; frames];
        let mut gated_r = vec![0.0_f64; frames];
        let mut rng: u64 = 0x1234_5678_9ABC_DEF0;
        for i in 8_820..frames {
            rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let n_val = (((rng >> 32) as f64) / (u32::MAX as f64) - 0.5) * 0.000_05;
            let t = ((i - 8_820) as f64) / f64::from(sr);
            let env = if t < 0.75 { (-2.2 * t).exp() } else { 0.0 };
            let s = 0.22 * env * (TAU * 196.0 * t).sin() + n_val;
            gated_l[i] = s;
            gated_r[i] = s * 0.95;
        }
        let wav_gated = UniversalWav {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 24,
            format_tag: 0xFFFE,
            sub_format: 1,
            ch_data: vec![gated_l, gated_r],
        };
        let res_gated =
            rerecord_to_equal_depth_studio_canvas(&wav_gated, EqualDepthConfig::default());
        assert!(
            res_gated.receipt.raw_analog_floor_dbfs.is_finite()
                && res_gated.receipt.raw_analog_floor_dbfs > -155.0,
            "hard-gated -300 dBFS pre-roll must never yield zero noise floor"
        );

        // 2. 0 ms continuous multi-harmonic sawtooth/guitar clip (25 harmonics at C3 = 130.81 Hz)
        let mut saw_l = vec![0.0_f64; frames];
        let mut saw_r = vec![0.0_f64; frames];
        for i in 0..frames {
            let t = (i as f64) / f64::from(sr);
            let mut s = 0.0_f64;
            for h in 1..=25_usize {
                let hf = h as f64;
                s += (0.20 / hf) * (TAU * 130.8128 * hf * t).sin();
            }
            saw_l[i] = s;
            saw_r[i] = s * 0.97;
        }
        let wav_saw = UniversalWav {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 24,
            format_tag: 0xFFFE,
            sub_format: 1,
            ch_data: vec![saw_l.clone(), saw_r],
        };
        let res_saw = rerecord_to_equal_depth_studio_canvas(&wav_saw, EqualDepthConfig::default());
        assert!(
            res_saw.receipt.peel_strength_pct < 3.0,
            "0 ms continuous multi-harmonic sawtooth must incur 0% false harmonic stripping, got {}%",
            res_saw.receipt.peel_strength_pct
        );
        // Verify bit-transparent harmonic preservation after undoing uniform gain lift
        let inv_gain = 10.0_f64.powf(res_saw.receipt.original_capture_gain_offset_db / 20.0);
        let (mut sp, mut ep) = (0.0_f64, 0.0_f64);
        for (&s, &r) in saw_l[1024..(frames - 1024)]
            .iter()
            .zip(res_saw.out_channels[0][1024..(frames - 1024)].iter())
        {
            let rec = r * inv_gain;
            sp += s * s;
            ep += (s - rec).powi(2);
        }
        let saw_snr = 10.0 * (sp / ep.max(1.0e-30)).log10();
        assert!(
            saw_snr >= 100.0,
            "continuous sawtooth must retain >= 100 dB harmonic fidelity, got {saw_snr:.1} dB"
        );

        // 3. Multi-dynamic pp / mf / ff + sustained wind/synth loudness convergence <= 3.8 LU & peak <= -2.20 dBFS
        let wav_pp = synthesize_piano_like_16bit(sr, frames, 6_615, 0.008_0, 0.000_11, 14.0);
        let wav_mf = synthesize_piano_like_16bit(sr, frames, 6_615, 0.075_0, 0.000_11, 11.0);
        let wav_ff = synthesize_piano_like_16bit(sr, frames, 6_615, 0.420_0, 0.000_11, 28.0);
        let wind_ch: Vec<f64> = (0..frames)
            .map(|i| {
                let t = (i as f64) / f64::from(sr);
                0.58 * (TAU * 523.25 * t).sin() + 0.14 * (TAU * 1046.50 * t).sin()
            })
            .collect();
        let wav_wind = UniversalWav {
            channels: 1,
            sample_rate: sr,
            bits_per_sample: 16,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![wind_ch],
        };

        let suite = [&wav_pp, &wav_mf, &wav_ff, &wav_wind, &wav_saw];
        let mut lufs_vals = Vec::with_capacity(suite.len());
        for w in suite {
            let r = rerecord_to_equal_depth_studio_canvas(w, EqualDepthConfig::default());
            assert!(
                r.receipt.out_peak_dbfs <= -2.20 + 1.0e-6,
                "peak exceeded -2.20 dBFS ceiling: {}",
                r.receipt.out_peak_dbfs
            );
            lufs_vals.push(r.receipt.out_lufs_active);
        }
        let min_lu = lufs_vals.iter().copied().fold(f64::INFINITY, f64::min);
        let max_lu = lufs_vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(
            max_lu - min_lu <= 3.8,
            "expected multi-dynamic + wind/synth foreground LUFS convergence <= 3.8 LU, got {:.2} LU ({min_lu:.2}..{max_lu:.2})",
            max_lu - min_lu
        );

        // 4. Dynamic Velocity Blend & Locked Two-Take 24-bit WAV A/B Export
        let r_pp = rerecord_to_equal_depth_studio_canvas(&wav_pp, EqualDepthConfig::default());
        let blended_orig = apply_dynamic_velocity_blend(
            &r_pp.out_channels,
            r_pp.receipt.original_capture_gain_offset_db,
            1.0,
        );
        let pk_orig_blend = blended_orig[0].iter().fold(0.0_f32, |m, &v| m.max(v.abs()));
        assert!(
            pk_orig_blend < 0.02,
            "100% velocity blend restores original pp amplitude"
        );

        let ab_wav = build_locked_two_take_ab_wav_24bit(&wav_pp, &r_pp, Some(8_820), 2_205);
        let decoded_ab = decode_universal_wav_bytes(&ab_wav, None).unwrap();
        assert_eq!(decoded_ab.bits_per_sample, 24);
        assert_eq!(decoded_ab.ch_data[0].len(), 8_820 * 2 + 2_205);
    }

    #[test]
    fn full_mix_archival_streaming_splicer_preserves_phase_coherence_and_24bit_parity() {
        let sr = 44_100_u32;
        // 36.0 seconds (> 30 s, proving zero 6 s or 30 s truncation) = 1,587,600 stereo frames
        let frames = 36 * (sr as usize);
        let mut left = vec![0.0_f64; frames];
        let mut right = vec![0.0_f64; frames];
        let inv_sr = 1.0 / f64::from(sr);
        for i in 0..frames {
            let t = (i as f64) * inv_sr;
            let sub = 0.18 * (TAU * 55.0 * t).sin();
            let body = 0.14 * (TAU * 185.0 * t + 0.15).sin();
            let vocal_l = 0.12 * (TAU * 880.0 * t).sin();
            let vocal_r = 0.12 * (TAU * 880.0 * t + 0.35).sin();
            let air = 0.05 * (TAU * 6_400.0 * t).sin();
            left[i] = sub + body + vocal_l + air;
            right[i] = sub + body * 0.95 + vocal_r + air;
        }
        let wav = UniversalWav {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 24,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![left.clone(), right.clone()],
        };
        let res = stream_full_mix_archival_spliced_master(&wav, true);
        assert_eq!(res.total_frames, frames);
        assert!(res.chunks_processed >= 48);
        assert!(
            res.null_residual_dbfs <= -120.0,
            "archival null residual {:.2} dBFS exceeded -120 dBFS",
            res.null_residual_dbfs
        );
        assert!(
            res.max_abs_reconstruction_err < 1.0e-6,
            "max_abs_reconstruction_err {:e} exceeded 1e-6",
            res.max_abs_reconstruction_err
        );
        for b in &res.bands {
            assert!(b.energy_share_pct > 1.0 && b.rms_dbfs > -55.0);
        }

        // Verify 24-bit TPDF WAV export parity across full 36-second stereo master
        let decoded = decode_universal_wav_bytes(&res.wav_24bit_tpdf_bytes, None).unwrap();
        assert_eq!(decoded.bits_per_sample, 24);
        assert_eq!(decoded.channels, 2);
        assert_eq!(decoded.ch_data[0].len(), frames);
        let (mut sig_e, mut err_e) = (0.0_f64, 0.0_f64);
        for idx in (0..frames).step_by(17) {
            let dl = left[idx] - decoded.ch_data[0][idx];
            let dr = right[idx] - decoded.ch_data[1][idx];
            sig_e += left[idx] * left[idx] + right[idx] * right[idx];
            err_e += dl * dl + dr * dr;
        }
        let snr_24_db = 10.0 * (sig_e / err_e.max(1.0e-32)).log10();
        assert!(
            snr_24_db >= 125.0,
            "24-bit TPDF export parity SNR {:.2} dB fell below 125 dB",
            snr_24_db
        );
    }
}
