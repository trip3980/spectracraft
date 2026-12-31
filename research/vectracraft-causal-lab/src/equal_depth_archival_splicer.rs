// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Bounded Streaming Full-Mix Archival Splicer & 4-Band Orthogonal Transducer Headroom Auditor (`Law 49`).

use super::*;

/// Fixed bounded streaming chunk size (`32,768` frames = `64` hops of `512` frames) for
/// arbitrary-length polyphonic full-mix archival re-recording without `6 s` or `30 s` truncation.
pub const ARCHIVAL_STREAM_CHUNK_FRAMES: usize = 32_768;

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

struct ArchivalFft {
    win_len: usize,
    hop_len: usize,
    bit_rev: Vec<usize>,
    cos_fwd: Vec<f64>,
    sin_fwd: Vec<f64>,
}

impl ArchivalFft {
    fn new(win_len: usize) -> Self {
        let hop_len = win_len / 2;
        let bits = win_len.trailing_zeros() as usize;
        let mut bit_rev = vec![0_usize; win_len];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            let mut x = i;
            let mut r = 0_usize;
            for _ in 0..bits {
                r = (r << 1) | (x & 1);
                x >>= 1;
            }
            *slot = r;
        }
        let mut cos_fwd = vec![0.0_f64; hop_len];
        let mut sin_fwd = vec![0.0_f64; hop_len];
        for k in 0..hop_len {
            let ang = -TAU * (k as f64) / (win_len as f64);
            cos_fwd[k] = ang.cos();
            sin_fwd[k] = ang.sin();
        }
        Self {
            win_len,
            hop_len,
            bit_rev,
            cos_fwd,
            sin_fwd,
        }
    }

    fn transform_inplace(&self, re: &mut [f64], im: &mut [f64], inverse: bool) {
        let n = self.win_len;
        for (i, &j) in self.bit_rev.iter().take(n).enumerate() {
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let sign = if inverse { -1.0 } else { 1.0 };
        let mut half = 1_usize;
        let mut step = self.hop_len;
        while half < n {
            let len = half << 1;
            let mut base = 0_usize;
            while base < n {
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
            let inv_n = 1.0 / (n as f64);
            for i in 0..n {
                re[i] *= inv_n;
                im[i] *= inv_n;
            }
        }
    }
}

/// Streams a `UniversalWav` of arbitrary multi-minute length in fixed `32,768`-frame `2x`-COLA
/// Malvar-sine (`1,024..8,192` sample-rate-scaled window) overlap-add windows without truncating
/// at `6 s` or `30 s`, computing 4-band orthogonal zero-phase transducer headroom diagnostics
/// (`SubBassDriver`, `LowMidWoofer`, `VocalPresenceMid`, `TrebleRibbonAir`) while preserving
/// `100%` polyphonic phase coherence (`<= -120 dBFS` null residual) and streaming `24`-bit
/// TPDF-dithered export parity.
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

    let scale_mult = (sr as usize).div_ceil(48_000).next_power_of_two();
    let win_len = (EQ_WIN_LEN * scale_mult).clamp(1024, 8192);
    let hop_len = win_len / 2;
    let num_bins = hop_len + 1;
    let win: Vec<f64> = (0..win_len)
        .map(|n| (PI * ((n as f64) + 0.5) / (win_len as f64)).sin())
        .collect();
    let fft = ArchivalFft::new(win_len);
    let df = f64::from(sr) / (win_len as f64);
    let mut masks = [
        vec![0.0_f64; num_bins],
        vec![0.0_f64; num_bins],
        vec![0.0_f64; num_bins],
        vec![0.0_f64; num_bins],
    ];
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

    let max_riff_frames = ((u32::MAX - 44) / 6) as usize;
    let wav_emit_frames = total_frames.min(max_riff_frames);
    let mut emitted_wav_frames = 0_usize;
    let mut wav_bytes = if emit_wav_24bit {
        let data_bytes = (wav_emit_frames.saturating_mul(6)) as u32;
        let riff_size = 36_u32.saturating_add(data_bytes);
        let mut buf = Vec::with_capacity(44_usize.saturating_add(data_bytes as usize));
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

    let mut prev_in_l = vec![0.0_f64; hop_len];
    let mut prev_in_r = vec![0.0_f64; hop_len];
    let mut out_ov_l = [
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
    ];
    let mut out_ov_r = [
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
    ];
    let mut fft_re = vec![0.0_f64; win_len];
    let mut fft_im = vec![0.0_f64; win_len];
    let mut spec_l_re = vec![0.0_f64; win_len];
    let mut spec_l_im = vec![0.0_f64; win_len];
    let mut spec_r_re = vec![0.0_f64; win_len];
    let mut spec_r_im = vec![0.0_f64; win_len];
    let mut cur_l = [
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
    ];
    let mut cur_r = [
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
    ];
    let mut next_ov_l = [
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
    ];
    let mut next_ov_r = [
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
        vec![0.0_f64; hop_len],
    ];

    // Sample-rate-invariant 2-stage 18 Hz time-domain subsonic probe (accurate 8..384 kHz)
    let sub_alpha = (1.0 - (-TAU * 18.0 / f64::from(sr)).exp()).clamp(1.0e-6, 1.0);
    let mut mix_sub_s1 = [0.0_f64; 2];
    let mut mix_sub_s2 = [0.0_f64; 2];
    let mut band_sub_s1 = [[0.0_f64; 2]; 4];
    let mut band_sub_s2 = [[0.0_f64; 2]; 4];

    let mut dc_sum_l = 0.0_f64;
    let mut dc_sum_r = 0.0_f64;
    let mut err_sq_sum = 0.0_f64;
    let mut max_abs_err = 0.0_f64;
    let mut subsonic_total_sq = 0.0_f64;
    let mut full_band_sq = 0.0_f64;
    let mut band_peak = [0.0_f64; 4];
    let mut band_sq = [0.0_f64; 4];
    let mut band_sub_sq = [0.0_f64; 4];
    let mut chunks_processed = 0_usize;
    let mut first_hop_primed = false;

    let flush_sub = |v: f64| {
        if !v.is_finite() || v.abs() < 1.0e-15 {
            0.0
        } else {
            v
        }
    };

    let mut process_hop = |new_l: &[f64], new_r: &[f64], emit_count: usize| {
        for n in 0..hop_len {
            let w0 = win[n];
            let w1 = win[n + hop_len];
            fft_re[n] = prev_in_l[n] * w0;
            fft_im[n] = prev_in_r[n] * w0;
            fft_re[n + hop_len] = new_l[n] * w1;
            fft_im[n + hop_len] = new_r[n] * w1;
        }
        fft.transform_inplace(&mut fft_re, &mut fft_im, false);

        for k in 0..num_bins {
            let nk = if k == 0 { 0 } else { win_len - k };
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
            if k > 0 && k < hop_len {
                spec_l_re[nk] = xl_r;
                spec_l_im[nk] = -xl_i;
                spec_r_re[nk] = xr_r;
                spec_r_im[nk] = -xr_i;
            }
        }

        for &(b0, b1) in &[(0_usize, 1_usize), (2_usize, 3_usize)] {
            for k in 0..win_len {
                let mk = if k <= hop_len { k } else { win_len - k };
                let m0 = masks[b0][mk];
                let m1 = masks[b1][mk];
                let xr = spec_l_re[k];
                let xi = spec_l_im[k];
                fft_re[k] = m0 * xr - m1 * xi;
                fft_im[k] = m0 * xi + m1 * xr;
            }
            fft.transform_inplace(&mut fft_re, &mut fft_im, true);
            for n in 0..hop_len {
                let w0 = win[n];
                let w1 = win[n + hop_len];
                cur_l[b0][n] = out_ov_l[b0][n] + fft_re[n] * w0;
                cur_l[b1][n] = out_ov_l[b1][n] + fft_im[n] * w0;
                next_ov_l[b0][n] = fft_re[n + hop_len] * w1;
                next_ov_l[b1][n] = fft_im[n + hop_len] * w1;
            }

            for k in 0..win_len {
                let mk = if k <= hop_len { k } else { win_len - k };
                let m0 = masks[b0][mk];
                let m1 = masks[b1][mk];
                let xr = spec_r_re[k];
                let xi = spec_r_im[k];
                fft_re[k] = m0 * xr - m1 * xi;
                fft_im[k] = m0 * xi + m1 * xr;
            }
            fft.transform_inplace(&mut fft_re, &mut fft_im, true);
            for n in 0..hop_len {
                let w0 = win[n];
                let w1 = win[n + hop_len];
                cur_r[b0][n] = out_ov_r[b0][n] + fft_re[n] * w0;
                cur_r[b1][n] = out_ov_r[b1][n] + fft_im[n] * w0;
                next_ov_r[b0][n] = fft_re[n + hop_len] * w1;
                next_ov_r[b1][n] = fft_im[n + hop_len] * w1;
            }
        }

        if first_hop_primed && emit_count > 0 {
            let valid = emit_count.min(hop_len);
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
                    band_sub_s1[b][0] =
                        flush_sub(band_sub_s1[b][0] + sub_alpha * (sl - band_sub_s1[b][0]));
                    band_sub_s2[b][0] = flush_sub(
                        band_sub_s2[b][0] + sub_alpha * (band_sub_s1[b][0] - band_sub_s2[b][0]),
                    );
                    band_sub_s1[b][1] =
                        flush_sub(band_sub_s1[b][1] + sub_alpha * (sr_v - band_sub_s1[b][1]));
                    band_sub_s2[b][1] = flush_sub(
                        band_sub_s2[b][1] + sub_alpha * (band_sub_s1[b][1] - band_sub_s2[b][1]),
                    );
                    band_sub_sq[b] += band_sub_s2[b][0] * band_sub_s2[b][0]
                        + band_sub_s2[b][1] * band_sub_s2[b][1];
                }
                full_band_sq += sum_l * sum_l + sum_r * sum_r;
                mix_sub_s1[0] = flush_sub(mix_sub_s1[0] + sub_alpha * (sum_l - mix_sub_s1[0]));
                mix_sub_s2[0] =
                    flush_sub(mix_sub_s2[0] + sub_alpha * (mix_sub_s1[0] - mix_sub_s2[0]));
                mix_sub_s1[1] = flush_sub(mix_sub_s1[1] + sub_alpha * (sum_r - mix_sub_s1[1]));
                mix_sub_s2[1] =
                    flush_sub(mix_sub_s2[1] + sub_alpha * (mix_sub_s1[1] - mix_sub_s2[1]));
                subsonic_total_sq += mix_sub_s2[0] * mix_sub_s2[0] + mix_sub_s2[1] * mix_sub_s2[1];

                let el = (sum_l - prev_in_l[n]).abs();
                let er = (sum_r - prev_in_r[n]).abs();
                err_sq_sum += el * el + er * er;
                max_abs_err = max_abs_err.max(el).max(er);

                if emit_wav_24bit && emitted_wav_frames < wav_emit_frames {
                    emitted_wav_frames += 1;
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

        prev_in_l.copy_from_slice(&new_l[..hop_len]);
        prev_in_r.copy_from_slice(&new_r[..hop_len]);
        for b in 0..4 {
            out_ov_l[b].copy_from_slice(&next_ov_l[b][..hop_len]);
            out_ov_r[b].copy_from_slice(&next_ov_r[b][..hop_len]);
        }
    };

    if total_frames > 0 {
        let mut pending_l = vec![0.0_f64; hop_len];
        let mut pending_r = vec![0.0_f64; hop_len];
        let mut pending_len = 0_usize;

        let mut chunk_start = 0_usize;
        while chunk_start < total_frames {
            let chunk_end = (chunk_start + ARCHIVAL_STREAM_CHUNK_FRAMES).min(total_frames);
            chunks_processed += 1;
            for idx in chunk_start..chunk_end {
                let l_raw = left_src[idx];
                let r_raw = right_src[idx];
                let l = if !l_raw.is_finite() || l_raw.abs() < 1.0e-15 {
                    0.0
                } else {
                    l_raw.clamp(-1.0e6, 1.0e6)
                };
                let r = if !r_raw.is_finite() || r_raw.abs() < 1.0e-15 {
                    0.0
                } else {
                    r_raw.clamp(-1.0e6, 1.0e6)
                };
                dc_sum_l += l;
                dc_sum_r += r;
                pending_l[pending_len] = l;
                pending_r[pending_len] = r;
                pending_len += 1;
                if pending_len == hop_len {
                    process_hop(&pending_l, &pending_r, hop_len);
                    pending_len = 0;
                }
            }
            chunk_start = chunk_end;
        }

        let tail_valid = if pending_len > 0 {
            let mut pad_l = vec![0.0_f64; hop_len];
            let mut pad_r = vec![0.0_f64; hop_len];
            pad_l[..pending_len].copy_from_slice(&pending_l[..pending_len]);
            pad_r[..pending_len].copy_from_slice(&pending_r[..pending_len]);
            process_hop(&pad_l, &pad_r, hop_len);
            pending_len
        } else {
            hop_len
        };
        let zeros = vec![0.0_f64; hop_len];
        process_hop(&zeros, &zeros, tail_valid);
    }

    let total_samples = (total_frames.max(1) as f64) * 2.0;
    let null_rms = (err_sq_sum / total_samples).sqrt();
    let null_residual_dbfs = if !null_rms.is_finite() || null_rms <= 1.0e-15 {
        -300.0
    } else {
        20.0 * null_rms.log10()
    };
    let total_band_sq: f64 = band_sq.iter().filter(|v| v.is_finite()).sum();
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
            subsonic_excursion_ratio: if band_sq[b].is_finite()
                && band_sq[b] > 1.0e-30
                && band_sub_sq[b].is_finite()
            {
                (band_sub_sq[b] / band_sq[b]).clamp(0.0, 1.0)
            } else {
                0.0
            },
            energy_share_pct: if total_band_sq.is_finite()
                && total_band_sq > 1.0e-30
                && band_sq[b].is_finite()
            {
                (100.0 * band_sq[b] / total_band_sq).clamp(0.0, 100.0)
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
        max_abs_reconstruction_err: if max_abs_err.is_finite() {
            max_abs_err
        } else {
            0.0
        },
        dc_offset_left: dc_sum_l / (total_frames.max(1) as f64),
        dc_offset_right: dc_sum_r / (total_frames.max(1) as f64),
        subsonic_excursion_ratio: if full_band_sq.is_finite()
            && full_band_sq > 1.0e-30
            && subsonic_total_sq.is_finite()
        {
            (subsonic_total_sq / full_band_sq).clamp(0.0, 1.0)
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

    #[test]
    fn adversarial_archival_splicer_handles_extreme_amplitude_and_zero_len() {
        // B7: 1.0e200 finite samples must not overflow band_sq to +Inf -> energy_share_pct = NaN
        let mut extreme_l = vec![0.0_f64; 1024];
        let mut extreme_r = vec![0.0_f64; 1024];
        extreme_l[100] = 1.0e200;
        extreme_r[100] = -1.0e200;
        extreme_l[101] = f64::NAN;
        let wav = UniversalWav {
            channels: 2,
            sample_rate: u32::MAX,
            bits_per_sample: 24,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![extreme_l, extreme_r],
        };
        let res = stream_full_mix_archival_spliced_master(&wav, true);
        assert!(res.sample_rate <= 384_000);
        assert!(res.null_residual_dbfs.is_finite());
        assert!(res.max_abs_reconstruction_err.is_finite());
        assert!(res.subsonic_excursion_ratio.is_finite());
        for b in &res.bands {
            assert!(b.peak_dbfs.is_finite());
            assert!(b.rms_dbfs.is_finite());
            assert!(b.crest_db.is_finite());
            assert!(b.subsonic_excursion_ratio.is_finite());
            assert!(b.energy_share_pct.is_finite());
        }
    }
}
