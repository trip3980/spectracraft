// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Upfront Engineer Import Intent Gate, Noise-Floor Decoupled Upward Compression ("Upward Body
//! Lift"), and 3-Stage 4-Band Rosetta-Prior Audio Healer (`Laws 45–49`).

use std::collections::VecDeque;
use std::f64::consts::{PI, TAU};

use super::super::equal_depth_canvas::UniversalWav;
use super::{route_incoming_audio_asset, IngestMode, IngestPolicy, IngestRouteReceipt};

const IMPORT_4BAND_WIN_N: usize = 1024;

/// Upfront engineer-selected import destination declared prior to audio processing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserImportIntent {
    /// Import into a playable Sampler or Rosetta Catalog Zone (`DecentSampler`, `SFZ`, `VCS1` 5-layer split).
    CatalogSampleZone,
    /// Import a Solo Instrument or Vocal Microphone Take (optional soft-take upward body lift + Rosetta heal).
    SoloMicrophoneTake,
    /// Import a Full Polyphonic Song or Studio Bus (4-band zero-phase streaming + optional upward body lift).
    PolyphonicFullTrack,
}

impl UserImportIntent {
    /// Human-readable workstation selector label for the GPUI Import Gate.
    pub const fn badge_label(self) -> &'static str {
        match self {
            Self::CatalogSampleZone => {
                "Intent 1 · Catalog Sample Zone (5-Layer 4-Band + Transient)"
            }
            Self::SoloMicrophoneTake => {
                "Intent 2 · Solo Microphone Take (Optional Upward Body Lift + Rosetta Heal)"
            }
            Self::PolyphonicFullTrack => {
                "Intent 3 · Polyphonic Full Track (4-Band Streaming + Optional Body Lift)"
            }
        }
    }
}

/// Engineer-selectable options controlling upfront audio import, Noise-Floor Decoupled Upward
/// Compression ("Upward Body Lift"), passive room-hiss peeling, and 4-band Rosetta fault repair.
#[derive(Clone, Copy, Debug)]
pub struct EngineerImportOptions {
    pub intent: UserImportIntent,
    /// `0.0` preserves untouched archival dynamics; `0.0..=1.0` applies Noise-Floor Decoupled Upward Compression.
    pub upward_body_lift_amount: f64,
    pub peel_passive_room_hiss: bool,
    pub repair_detected_faults: bool,
    /// Positive amplitude rail (`0.10..=1.00`) above which flat-topped clipped plateaus are reconstructed.
    pub clip_rail_threshold: f64,
    /// Optional Rosetta Stone `18-90 Hz` Band-0 energy-share prior bounding microphone-stand plosives.
    pub rosetta_sub_share_prior: Option<f64>,
}

impl EngineerImportOptions {
    /// Conservative `0%` archival pass-through preserving untouched session dynamics.
    pub const fn archival_passthrough(intent: UserImportIntent) -> Self {
        Self {
            intent,
            upward_body_lift_amount: 0.0,
            peel_passive_room_hiss: false,
            repair_detected_faults: false,
            clip_rail_threshold: 0.985,
            rosetta_sub_share_prior: None,
        }
    }

    /// Configures optional Noise-Floor Decoupled Upward Compression (`amount` clamped to `0.0..=1.0`).
    pub fn with_upward_body_lift(intent: UserImportIntent, amount: f64) -> Self {
        let safe_amt = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            intent,
            upward_body_lift_amount: safe_amt,
            peel_passive_room_hiss: safe_amt > 0.0,
            repair_detected_faults: true,
            clip_rail_threshold: 0.985,
            rosetta_sub_share_prior: None,
        }
    }
}

/// Telemetry counts from 3-stage 4-band + Rosetta-prior fault repair.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Heal4BandSummary {
    pub repaired_dropout_spans: usize,
    pub declipped_plateaus: usize,
    pub attenuated_sub_plosive_frames: usize,
}

/// Prior Dual-Codec signal provenance read from an existing `VCS1MSB1` pocket before re-importing,
/// ensuring re-imported files never undergo destructive double upward compression or double healing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PriorCodecSignalState {
    pub already_upward_body_lift: f64,
    pub already_peeled_room_hiss: bool,
    pub already_healed_faults: bool,
    pub original_source_lufs: Option<f64>,
}

/// Complete receipt and processed `UniversalWav` returned by `execute_engineer_audio_import`.
#[derive(Clone, Debug)]
pub struct EngineerImportResult {
    pub route_receipt: IngestRouteReceipt,
    pub intent: UserImportIntent,
    pub applied_upward_body_lift: f64,
    pub input_lufs: f64,
    pub output_lufs: f64,
    pub body_gain_delta_lu: f64,
    pub output_true_peak_dbfs: f64,
    pub heal_summary: Heal4BandSummary,
    pub healed_pre_lift_left: Vec<f64>,
    pub healed_pre_lift_right: Vec<f64>,
    pub wav: UniversalWav,
}

#[derive(Clone, Copy)]
struct ImportBiquad2 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl ImportBiquad2 {
    fn highpass(sr: f64, fc: f64, q: f64) -> Self {
        let safe_sr = if sr.is_finite() {
            sr.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let safe_fc = if fc.is_finite() {
            fc.clamp(10.0, 0.45 * safe_sr)
        } else {
            38.0
        };
        let safe_q = if q.is_finite() {
            q.clamp(0.2, 20.0)
        } else {
            std::f64::consts::FRAC_1_SQRT_2
        };
        let w0 = TAU * safe_fc / safe_sr;
        let cw = w0.cos();
        let alpha = w0.sin() / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cw) * 0.5) / a0,
            b1: -(1.0 + cw) / a0,
            b2: ((1.0 + cw) * 0.5) / a0,
            a1: (-2.0 * cw) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn k_weight_high_shelf(sr: f64) -> Self {
        let safe_sr = if sr.is_finite() {
            sr.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let f0 = 1_681.974_450_955_533_f64;
        let g = 3.999_843_853_973_347;
        let q = 0.707_175_236_955_419_6;
        let k = (PI * f0.min(0.45 * safe_sr) / safe_sr).tan();
        let vh = 10.0_f64.powf(g / 20.0);
        let vb = vh.powf(0.499_666_774_154_541_6);
        let a0 = 1.0 + k / q + k * k;
        Self {
            b0: (vh + vb * k / q + k * k) / a0,
            b1: 2.0 * (k * k - vh) / a0,
            b2: (vh - vb * k / q + k * k) / a0,
            a1: 2.0 * (k * k - 1.0) / a0,
            a2: (1.0 - k / q + k * k) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn step(&mut self, x: f64) -> f64 {
        let clean_x = flush_import_subnormal(x);
        let y = self.b0 * clean_x + self.z1;
        let n1 = self.b1 * clean_x - self.a1 * y + self.z2;
        let n2 = self.b2 * clean_x - self.a2 * y;
        self.z1 = if !n1.is_finite() || n1.abs() < 1.0e-15 {
            0.0
        } else {
            n1
        };
        self.z2 = if !n2.is_finite() || n2.abs() < 1.0e-15 {
            0.0
        } else {
            n2
        };
        if !y.is_finite() || y.abs() < 1.0e-15 {
            0.0
        } else {
            y
        }
    }
}

#[inline]
fn import_hann_step(f: f64, f0: f64, f1: f64) -> f64 {
    if f <= f0 {
        0.0
    } else if f >= f1 {
        1.0
    } else {
        0.5 * (1.0 - (PI * (f - f0) / (f1 - f0)).cos())
    }
}

#[inline]
fn import_amp_to_db(a: f64) -> f64 {
    if !a.is_finite() || a <= 1.0e-15 {
        -300.0
    } else {
        20.0 * a.log10()
    }
}

#[inline]
fn flush_import_subnormal(v: f64) -> f64 {
    if !v.is_finite() || v.abs() < 1.0e-15 {
        0.0
    } else {
        v.clamp(-1.0e6, 1.0e6)
    }
}

fn import_fft_radix2_inplace(re: &mut [f64], im: &mut [f64], invert: bool) {
    let n = re.len().min(im.len());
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
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2_usize;
    while len <= n {
        let ang = (if invert { TAU } else { -TAU }) / (len as f64);
        let (wlen_im, wlen_re) = ang.sin_cos();
        let half = len >> 1;
        let mut i = 0_usize;
        while i < n {
            let mut w_re = 1.0_f64;
            let mut w_im = 0.0_f64;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let v_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + half] = u_re - v_re;
                im[i + k + half] = u_im - v_im;
                let nw_re = w_re * wlen_re - w_im * wlen_im;
                let nw_im = w_re * wlen_im + w_im * wlen_re;
                w_re = nw_re;
                w_im = nw_im;
            }
            i += len;
        }
        len <<= 1;
    }
    if invert {
        let inv_n = 1.0 / (n as f64);
        for (r_slot, i_slot) in re.iter_mut().zip(im.iter_mut()).take(n) {
            *r_slot *= inv_n;
            *i_slot *= inv_n;
        }
    }
}

/// Measures ITU-R BS.1770 K-weighted integrated stereo loudness (`LUFS`) across `8 kHz..384 kHz`.
pub fn measure_stereo_k_weighted_lufs(left: &[f64], right: &[f64], sample_rate: u32) -> f64 {
    let n = left.len().min(right.len());
    if n == 0 {
        return -120.0;
    }
    let fs = f64::from(sample_rate.clamp(8_000, 384_000));
    let mut sh_l = ImportBiquad2::k_weight_high_shelf(fs);
    let mut sh_r = ImportBiquad2::k_weight_high_shelf(fs);
    let mut hp_l = ImportBiquad2::highpass(fs, 38.135_470_876_024_44, 0.500_327_037_323_877_3);
    let mut hp_r = ImportBiquad2::highpass(fs, 38.135_470_876_024_44, 0.500_327_037_323_877_3);
    let mut sum = 0.0_f64;
    for (&sl, &sr_val) in left.iter().zip(right.iter()).take(n) {
        let yl = hp_l.step(sh_l.step(sl));
        let yr = hp_r.step(sh_r.step(sr_val));
        sum += yl * yl + yr * yr;
    }
    -0.691 + 10.0 * (sum / (n as f64)).max(1.0e-18).log10()
}

fn apply_lookahead_true_peak_guard(left: &mut [f64], right: &mut [f64], fs: f64, ceiling_lin: f64) {
    let n = left.len().min(right.len());
    if n == 0 {
        return;
    }
    let safe_ceil = if ceiling_lin.is_finite() && ceiling_lin > 1.0e-6 {
        ceiling_lin
    } else {
        10.0_f64.powf(-1.00 / 20.0)
    };
    let lookahead = ((0.004 * fs).round() as usize).max(1);
    let rel_lim = (-1.0 / (0.065 * fs)).exp();
    let mut dq: VecDeque<(usize, f64)> = VecDeque::with_capacity(lookahead + 2);
    let mut push_idx = 0_usize;
    let mut lim_gain = 1.0_f64;

    for i in 0..n {
        let win_end = (i + lookahead).min(n);
        while push_idx < win_end {
            let pk = flush_import_subnormal(left[push_idx])
                .abs()
                .max(flush_import_subnormal(right[push_idx]).abs());
            while let Some(&(_idx, back_pk)) = dq.back() {
                if back_pk <= pk {
                    dq.pop_back();
                } else {
                    break;
                }
            }
            dq.push_back((push_idx, pk));
            push_idx += 1;
        }
        while let Some(&(front_idx, _)) = dq.front() {
            if front_idx < i {
                dq.pop_front();
            } else {
                break;
            }
        }
        let local_pk = dq.front().map(|x| x.1).unwrap_or(0.0);
        let target_g = if local_pk > safe_ceil {
            safe_ceil / local_pk
        } else {
            1.0
        };
        if target_g < lim_gain {
            lim_gain = target_g;
        } else {
            lim_gain = rel_lim * lim_gain + (1.0 - rel_lim) * target_g;
        }
        left[i] = flush_import_subnormal((left[i] * lim_gain).clamp(-safe_ceil, safe_ceil));
        right[i] = flush_import_subnormal((right[i] * lim_gain).clamp(-safe_ceil, safe_ceil));
    }
}

/// Decomposes stereo audio orthogonally into 4 zero-phase Malvar-sine speaker bands (`18-90`,
/// `90-320`, `320-3,200`, `3,200 Hz-Nyquist`) with optional passive room-floor hiss peeling.
pub fn splice_stereo_4_speaker_bands(
    sample_rate: u32,
    in_l: &[f64],
    in_r: &[f64],
    peel_room_floor: bool,
) -> ([Vec<f64>; 4], [Vec<f64>; 4]) {
    let n = in_l.len().min(in_r.len());
    if n == 0 {
        return (
            std::array::from_fn(|_| Vec::new()),
            std::array::from_fn(|_| Vec::new()),
        );
    }
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let fs = f64::from(safe_sr);
    let scale_mult = (safe_sr as usize).div_ceil(48_000).next_power_of_two();
    let win_n = (IMPORT_4BAND_WIN_N * scale_mult).clamp(1024, 8192);
    let hop_n = win_n / 2;
    let bins_n = hop_n + 1;
    let df = fs / (win_n as f64);

    let win: Vec<f64> = (0..win_n)
        .map(|i| (PI * ((i as f64) + 0.5) / (win_n as f64)).sin())
        .collect();
    let mut masks = [
        vec![0.0_f64; bins_n],
        vec![0.0_f64; bins_n],
        vec![0.0_f64; bins_n],
        vec![0.0_f64; bins_n],
    ];
    let mut sub_guard = vec![1.0_f64; bins_n];
    for (k, sg_slot) in sub_guard.iter_mut().enumerate() {
        let fk = (k as f64) * df;
        let c1 = import_hann_step(fk, 60.0, 125.0);
        let c2 = import_hann_step(fk, 240.0, 410.0);
        let c3 = import_hann_step(fk, 2_550.0, 3_950.0);
        masks[0][k] = 1.0 - c1;
        masks[1][k] = c1 * (1.0 - c2);
        masks[2][k] = c2 * (1.0 - c3);
        masks[3][k] = c3;
        *sg_slot = if k == 0 {
            0.0
        } else {
            import_hann_step(fk, 16.0, 28.0)
        };
    }

    let pad = hop_n;
    let num_hops = (n + hop_n).div_ceil(hop_n) + 1;
    let padded_len = num_hops * hop_n + win_n;
    let mut pad_l = vec![0.0_f64; padded_len];
    let mut pad_r = vec![0.0_f64; padded_len];
    for (i, (&sl, &sr_val)) in in_l.iter().zip(in_r.iter()).take(n).enumerate() {
        pad_l[pad + i] = flush_import_subnormal(sl);
        pad_r[pad + i] = flush_import_subnormal(sr_val);
    }

    let mut ola_l: [Vec<f64>; 4] = std::array::from_fn(|_| vec![0.0_f64; padded_len]);
    let mut ola_r: [Vec<f64>; 4] = std::array::from_fn(|_| vec![0.0_f64; padded_len]);

    let mut prev_phi = vec![0.0_f64; bins_n];
    let mut prev_dphi = vec![0.0_f64; bins_n];
    let mut smooth_g = vec![1.0_f64; bins_n];

    let mut pos = 0_usize;
    let mut re_l = vec![0.0_f64; win_n];
    let mut im_l = vec![0.0_f64; win_n];
    let mut re_r = vec![0.0_f64; win_n];
    let mut im_r = vec![0.0_f64; win_n];
    let mut tr_l = vec![0.0_f64; win_n];
    let mut ti_l = vec![0.0_f64; win_n];
    let mut tr_r = vec![0.0_f64; win_n];
    let mut ti_r = vec![0.0_f64; win_n];

    while pos + win_n <= padded_len {
        for (i, &w_val) in win.iter().enumerate() {
            re_l[i] = pad_l[pos + i] * w_val;
            im_l[i] = 0.0;
            re_r[i] = pad_r[pos + i] * w_val;
            im_r[i] = 0.0;
        }
        import_fft_radix2_inplace(&mut re_l, &mut im_l, false);
        import_fft_radix2_inplace(&mut re_r, &mut im_r, false);

        for k in 0..bins_n {
            let g = if peel_room_floor {
                let p_l = re_l[k] * re_l[k] + im_l[k] * im_l[k];
                let p_r = re_r[k] * re_r[k] + im_r[k] * im_r[k];
                let p_mid = 0.5 * (p_l + p_r);
                let phi = if p_r > p_l {
                    im_r[k].atan2(re_r[k])
                } else {
                    im_l[k].atan2(re_l[k])
                };
                let mut dphi = phi - prev_phi[k];
                while dphi > PI {
                    dphi -= TAU;
                }
                while dphi < -PI {
                    dphi += TAU;
                }
                let mut ddphi = dphi - prev_dphi[k];
                while ddphi > PI {
                    ddphi -= TAU;
                }
                while ddphi < -PI {
                    ddphi += TAU;
                }
                prev_phi[k] = phi;
                prev_dphi[k] = dphi;
                let win_scale = (win_n as f64) / (IMPORT_4BAND_WIN_N as f64);
                let snr = (p_mid / win_scale) / 2.5e-7;
                let incoh = (ddphi.abs() / 1.35).clamp(0.0, 1.0);
                let w = if snr >= 3.0 {
                    1.0
                } else {
                    ((snr - 0.85 * incoh) / 2.15).clamp(0.30, 1.0)
                };
                w * sub_guard[k]
            } else {
                1.0
            };
            let alpha = if g > smooth_g[k] { 0.25 } else { 0.85 };
            smooth_g[k] = alpha * smooth_g[k] + (1.0 - alpha) * g;
        }

        for ((mask_row, dst_ola_l), dst_ola_r) in
            masks.iter().zip(ola_l.iter_mut()).zip(ola_r.iter_mut())
        {
            for k in 0..bins_n {
                let m = mask_row[k] * smooth_g[k];
                tr_l[k] = re_l[k] * m;
                ti_l[k] = im_l[k] * m;
                tr_r[k] = re_r[k] * m;
                ti_r[k] = im_r[k] * m;
                if k > 0 && k < hop_n {
                    let mk = win_n - k;
                    tr_l[mk] = tr_l[k];
                    ti_l[mk] = -ti_l[k];
                    tr_r[mk] = tr_r[k];
                    ti_r[mk] = -ti_r[k];
                }
            }
            import_fft_radix2_inplace(&mut tr_l, &mut ti_l, true);
            import_fft_radix2_inplace(&mut tr_r, &mut ti_r, true);
            for (i, &w_val) in win.iter().enumerate() {
                dst_ola_l[pos + i] += tr_l[i] * w_val;
                dst_ola_r[pos + i] += tr_r[i] * w_val;
            }
        }
        pos += hop_n;
    }

    let out_l = [
        ola_l[0][pad..pad + n].to_vec(),
        ola_l[1][pad..pad + n].to_vec(),
        ola_l[2][pad..pad + n].to_vec(),
        ola_l[3][pad..pad + n].to_vec(),
    ];
    let out_r = [
        ola_r[0][pad..pad + n].to_vec(),
        ola_r[1][pad..pad + n].to_vec(),
        ola_r[2][pad..pad + n].to_vec(),
        ola_r[3][pad..pad + n].to_vec(),
    ];
    (out_l, out_r)
}

/// Applies optional engineer-controlled 4-Band Noise-Floor Decoupled Upward Compression ("Upward
/// Body Lift"), lifting low/mid-level coherent musical body (`-54..-9.5 dBFS`) while keeping the
/// passive noise floor decoupled and clamping true peaks safely within `-1.00 dBFS`.
pub fn apply_optional_4band_upward_body_lift(
    sample_rate: u32,
    in_l: &[f64],
    in_r: &[f64],
    options: EngineerImportOptions,
) -> (Vec<f64>, Vec<f64>) {
    let n = in_l.len().min(in_r.len());
    if n == 0 {
        return (Vec::new(), Vec::new());
    }
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let fs = f64::from(safe_sr);
    let amt = if options.upward_body_lift_amount.is_finite() {
        options.upward_body_lift_amount.clamp(0.0, 1.0)
    } else {
        0.0
    };

    if amt <= 1.0e-4 && !options.peel_passive_room_hiss {
        let mut out_l: Vec<f64> = in_l
            .iter()
            .take(n)
            .copied()
            .map(flush_import_subnormal)
            .collect();
        let mut out_r: Vec<f64> = in_r
            .iter()
            .take(n)
            .copied()
            .map(flush_import_subnormal)
            .collect();
        let ceiling = 10.0_f64.powf(-1.00 / 20.0);
        let current_pk = out_l
            .iter()
            .zip(&out_r)
            .map(|(l, r)| l.abs().max(r.abs()))
            .fold(0.0_f64, f64::max);
        if current_pk > ceiling {
            apply_lookahead_true_peak_guard(&mut out_l, &mut out_r, fs, ceiling);
        }
        return (out_l, out_r);
    }

    let (mut bl, mut br) =
        splice_stereo_4_speaker_bands(safe_sr, in_l, in_r, options.peel_passive_room_hiss);

    if amt > 1.0e-4 {
        let band_lift_targets_db = [3.6 * amt, 5.2 * amt, 6.2 * amt, 4.8 * amt];
        let band_soft_ceil_db = [-5.2, -4.5, -3.8, -5.5];
        let att_times_ms = [22.0, 14.0, 9.0, 6.0];
        let rel_times_ms = [190.0, 155.0, 130.0, 105.0];

        for b in 0..4 {
            let c_att = (-1.0 / (att_times_ms[b] * 0.001 * fs)).exp();
            let c_rel = (-1.0 / (rel_times_ms[b] * 0.001 * fs)).exp();
            let max_lift_db = band_lift_targets_db[b];
            let knee_lin = 10.0_f64.powf(band_soft_ceil_db[b] / 20.0);
            let mut env_sq = 0.0_f64;

            for (slot_l, slot_r) in bl[b].iter_mut().zip(br[b].iter_mut()) {
                let sl = *slot_l;
                let sr_s = *slot_r;
                let p = 0.5 * (sl * sl + sr_s * sr_s);
                let c = if p > env_sq { c_att } else { c_rel };
                env_sq = flush_import_subnormal(c * env_sq + (1.0 - c) * p);
                let rms_db = import_amp_to_db(env_sq.sqrt());

                let above_noise = import_hann_step(rms_db, -54.0, -40.0);
                let below_ceiling = 1.0 - import_hann_step(rms_db, -22.0, -9.5);
                let gain_db = max_lift_db * above_noise * below_ceiling;
                let gain_lin = 10.0_f64.powf(gain_db / 20.0);

                let mut yl = sl * gain_lin;
                let mut yr = sr_s * gain_lin;
                let pk = yl.abs().max(yr.abs());
                if pk.is_finite() && pk > knee_lin {
                    let ex = (pk - knee_lin) / knee_lin;
                    let comp = knee_lin * (1.0 + ex / (1.0 + 0.70 * ex));
                    let gk = if comp.is_finite() { comp / pk } else { 0.0 };
                    yl *= gk;
                    yr *= gk;
                }
                *slot_l = flush_import_subnormal(yl);
                *slot_r = flush_import_subnormal(yr);
            }
        }
    }

    let mut out_l = vec![0.0_f64; n];
    let mut out_r = vec![0.0_f64; n];
    for (i, (dst_l, dst_r)) in out_l.iter_mut().zip(out_r.iter_mut()).enumerate() {
        *dst_l = flush_import_subnormal(bl[0][i] + bl[1][i] + bl[2][i] + bl[3][i]);
        *dst_r = flush_import_subnormal(br[0][i] + br[1][i] + br[2][i] + br[3][i]);
    }
    let ceiling = 10.0_f64.powf(-1.00 / 20.0);
    apply_lookahead_true_peak_guard(&mut out_l, &mut out_r, fs, ceiling);
    (out_l, out_r)
}

/// Repairs digital buffer dropouts (`C1` Cubic Hermite wave bridge), flat-topped clipped crests
/// (sign-consistent 2-step smoothed `C1` Cubic Hermite declipping prior to band splicing), and
/// Band-0 (`18-90 Hz`) microphone-stand / vocal plosive blasts bounded by a Rosetta sub-bass prior.
pub fn heal_4band_with_rosetta_prior(
    sample_rate: u32,
    in_l: &[f64],
    in_r: &[f64],
    clip_rail: f64,
    rosetta_sub_share_prior: f64,
) -> (Vec<f64>, Vec<f64>, Heal4BandSummary) {
    let n = in_l.len().min(in_r.len());
    if n == 0 {
        return (Vec::new(), Vec::new(), Heal4BandSummary::default());
    }
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let fs = f64::from(safe_sr);
    let safe_rail = if clip_rail.is_finite() {
        clip_rail.clamp(0.10, 1.00)
    } else {
        0.985
    };
    let safe_sub_prior = if rosetta_sub_share_prior.is_finite() {
        rosetta_sub_share_prior.clamp(0.0, 0.50)
    } else {
        0.05
    };

    let mut pre_l: Vec<f64> = in_l
        .iter()
        .take(n)
        .copied()
        .map(flush_import_subnormal)
        .collect();
    let mut pre_r: Vec<f64> = in_r
        .iter()
        .take(n)
        .copied()
        .map(flush_import_subnormal)
        .collect();
    let mut summary = Heal4BandSummary::default();

    // Stage 1: C1 Cubic Hermite slope-continuous wave bridge across sample-rate-scaled zero-hole dropouts
    let max_hole = ((32.0 * fs / 48_000.0).round() as usize).clamp(8, 256);
    for ch_buf in [&mut pre_l, &mut pre_r] {
        let mut i = 4_usize;
        while i + 6 < n {
            let pre_e = ch_buf[i - 3].abs() + ch_buf[i - 2].abs() + ch_buf[i - 1].abs();
            if pre_e > 0.03 && ch_buf[i].abs() < 1.0e-7 && ch_buf[i + 1].abs() < 1.0e-7 {
                let mut hole = 0_usize;
                while i + hole < n && hole < max_hole && ch_buf[i + hole].abs() < 1.0e-7 {
                    hole += 1;
                }
                if hole >= 3 && i + hole + 3 <= n {
                    let p0 = ch_buf[i - 1];
                    let m0 = ch_buf[i - 1] - ch_buf[i - 2];
                    let p1 = ch_buf[i + hole];
                    let m1 = ch_buf[i + hole + 1] - ch_buf[i + hole];
                    let span = (hole + 1) as f64;
                    for k in 0..hole {
                        let t = ((k + 1) as f64) / span;
                        let t2 = t * t;
                        let t3 = t2 * t;
                        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
                        let h10 = t3 - 2.0 * t2 + t;
                        let h01 = -2.0 * t3 + 3.0 * t2;
                        let h11 = t3 - t2;
                        ch_buf[i + k] = flush_import_subnormal(
                            h00 * p0 + h10 * span * m0 + h01 * p1 + h11 * span * m1,
                        );
                    }
                    summary.repaired_dropout_spans += 1;
                    i += hole + 2;
                    continue;
                }
            }
            i += 1;
        }
    }

    // Stage 2: Sign-consistent 2-step smoothed C1 Cubic Hermite crest restoration BEFORE 4-band splicing
    for ch_buf in [&mut pre_l, &mut pre_r] {
        let snap = ch_buf.clone();
        let mut idx = 4_usize;
        while idx + 4 < n {
            if snap[idx].abs() >= safe_rail - 1.0e-4 {
                let sign = if snap[idx] >= 0.0 { 1.0_f64 } else { -1.0_f64 };
                let start = idx;
                while idx + 4 < n && (snap[idx] * sign) >= safe_rail - 1.0e-4 {
                    idx += 1;
                }
                let end = idx;
                let len = end - start;
                if (1..=64).contains(&len) {
                    let y0 = snap[start - 1];
                    let y1 = snap[end];
                    let raw_m0 = 0.5 * (snap[start - 1] - snap[start - 3]);
                    let raw_m1 = 0.5 * (snap[end + 2] - snap[end]);
                    let m0 = if sign > 0.0 {
                        raw_m0.clamp(0.0, 0.16)
                    } else {
                        raw_m0.clamp(-0.16, 0.0)
                    };
                    let m1 = if sign > 0.0 {
                        raw_m1.clamp(-0.16, 0.0)
                    } else {
                        raw_m1.clamp(0.0, 0.16)
                    };
                    let span = (len + 1) as f64;
                    for k in 0..len {
                        let t = ((k + 1) as f64) / span;
                        let t2 = t * t;
                        let t3 = t2 * t;
                        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
                        let h10 = t3 - 2.0 * t2 + t;
                        let h01 = -2.0 * t3 + 3.0 * t2;
                        let h11 = t3 - t2;
                        ch_buf[start + k] = flush_import_subnormal(
                            (h00 * y0 + h10 * span * m0 + h01 * y1 + h11 * span * m1)
                                .clamp(-0.92, 0.92),
                        );
                    }
                    summary.declipped_plateaus += 1;
                }
            } else {
                idx += 1;
            }
        }
    }

    // Stage 3: Zero-phase 4-band splice isolating sub-bass plosives inside Band 0 (18-90 Hz)
    let (mut bl, mut br) = splice_stereo_4_speaker_bands(safe_sr, &pre_l, &pre_r, false);
    let mid_energy: f64 = bl[2]
        .iter()
        .zip(&br[2])
        .map(|(l, r)| l * l + r * r)
        .sum::<f64>()
        / (n as f64);
    let max_healthy_sub_rms = (mid_energy * safe_sub_prior * 2.0).sqrt().max(0.012);
    let sub_att = (-1.0 / (0.010 * fs)).exp();
    let sub_rel = (-1.0 / (0.080 * fs)).exp();
    let mut sub_env = 0.0_f64;
    for (slot_l, slot_r) in bl[0].iter_mut().zip(br[0].iter_mut()) {
        let p = (0.5 * ((*slot_l) * (*slot_l) + (*slot_r) * (*slot_r))).sqrt();
        let c = if p > sub_env { sub_att } else { sub_rel };
        sub_env = flush_import_subnormal(c * sub_env + (1.0 - c) * p);
        if sub_env > max_healthy_sub_rms {
            let g = max_healthy_sub_rms / sub_env;
            *slot_l = flush_import_subnormal(*slot_l * g);
            *slot_r = flush_import_subnormal(*slot_r * g);
            summary.attenuated_sub_plosive_frames += 1;
        }
    }

    let mut heal_l = vec![0.0_f64; n];
    let mut heal_r = vec![0.0_f64; n];
    for (i, (dst_l, dst_r)) in heal_l.iter_mut().zip(heal_r.iter_mut()).enumerate() {
        *dst_l =
            flush_import_subnormal((bl[0][i] + bl[1][i] + bl[2][i] + bl[3][i]).clamp(-0.92, 0.92));
        *dst_r =
            flush_import_subnormal((br[0][i] + br[1][i] + br[2][i] + br[3][i]).clamp(-0.92, 0.92));
    }
    (heal_l, heal_r, summary)
}

/// Executes the upfront engineer-intent audio import gate, applying optional 4-band Rosetta fault
/// repair and optional Noise-Floor Decoupled Upward Compression ("Upward Body Lift") while
/// returning full diagnostic receipts.
pub fn execute_engineer_audio_import(
    wav: &UniversalWav,
    options: EngineerImportOptions,
    policy: IngestPolicy,
) -> EngineerImportResult {
    let route_receipt = route_incoming_audio_asset(wav, policy);
    let safe_sr = wav.sample_rate.clamp(8_000, 384_000);
    if wav.ch_data.is_empty() || wav.ch_data[0].is_empty() {
        return EngineerImportResult {
            route_receipt,
            intent: options.intent,
            applied_upward_body_lift: 0.0,
            input_lufs: -120.0,
            output_lufs: -120.0,
            body_gain_delta_lu: 0.0,
            output_true_peak_dbfs: -300.0,
            heal_summary: Heal4BandSummary::default(),
            healed_pre_lift_left: Vec::new(),
            healed_pre_lift_right: Vec::new(),
            wav: wav.clone(),
        };
    }

    let aligned_n = wav.ch_data.iter().map(Vec::len).min().unwrap_or(0);
    if aligned_n == 0 {
        let mut empty_wav = wav.clone();
        for ch in &mut empty_wav.ch_data {
            ch.clear();
        }
        return EngineerImportResult {
            route_receipt,
            intent: options.intent,
            applied_upward_body_lift: 0.0,
            input_lufs: -120.0,
            output_lufs: -120.0,
            body_gain_delta_lu: 0.0,
            output_true_peak_dbfs: -300.0,
            heal_summary: Heal4BandSummary::default(),
            healed_pre_lift_left: Vec::new(),
            healed_pre_lift_right: Vec::new(),
            wav: empty_wav,
        };
    }

    let is_mono = wav.ch_data.len() == 1;
    let raw_l = &wav.ch_data[0][..aligned_n];
    let raw_r = if is_mono {
        &wav.ch_data[0][..aligned_n]
    } else {
        &wav.ch_data[1][..aligned_n]
    };
    let input_lufs = measure_stereo_k_weighted_lufs(raw_l, raw_r, safe_sr);

    let needs_heal = options.repair_detected_faults
        && (route_receipt.mode == IngestMode::ForensicHeal
            || options.rosetta_sub_share_prior.is_some()
            || options.clip_rail_threshold < 0.98);
    let sub_prior = options.rosetta_sub_share_prior.unwrap_or(0.05);
    let (stage_l, stage_r, mut heal_summary) = if needs_heal {
        heal_4band_with_rosetta_prior(
            safe_sr,
            raw_l,
            raw_r,
            options.clip_rail_threshold,
            sub_prior,
        )
    } else {
        (
            raw_l.iter().map(|&v| flush_import_subnormal(v)).collect(),
            raw_r.iter().map(|&v| flush_import_subnormal(v)).collect(),
            Heal4BandSummary::default(),
        )
    };

    let safe_amt = if options.upward_body_lift_amount.is_finite() {
        options.upward_body_lift_amount.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (out_l, out_r) =
        apply_optional_4band_upward_body_lift(safe_sr, &stage_l, &stage_r, options);
    let output_lufs = measure_stereo_k_weighted_lufs(&out_l, &out_r, safe_sr);
    let mut peak_lin = out_l
        .iter()
        .zip(&out_r)
        .map(|(l, r)| l.abs().max(r.abs()))
        .fold(0.0_f64, f64::max);

    let mut out_wav = wav.clone();
    out_wav.sample_rate = safe_sr;
    if is_mono {
        out_wav.ch_data = vec![out_l];
    } else {
        let num_ch = wav.ch_data.len();
        let mut new_ch = Vec::with_capacity(num_ch);
        new_ch.push(out_l);
        new_ch.push(out_r);
        let mut ch_idx = 2_usize;
        while ch_idx < num_ch {
            let pair_a = &wav.ch_data[ch_idx][..aligned_n];
            let has_b = ch_idx + 1 < num_ch;
            let pair_b = if has_b {
                &wav.ch_data[ch_idx + 1][..aligned_n]
            } else {
                pair_a
            };
            let (st_a, st_b, extra_heal) = if needs_heal {
                heal_4band_with_rosetta_prior(
                    safe_sr,
                    pair_a,
                    pair_b,
                    options.clip_rail_threshold,
                    sub_prior,
                )
            } else {
                (
                    pair_a.iter().map(|&v| flush_import_subnormal(v)).collect(),
                    pair_b.iter().map(|&v| flush_import_subnormal(v)).collect(),
                    Heal4BandSummary::default(),
                )
            };
            heal_summary.repaired_dropout_spans += extra_heal.repaired_dropout_spans;
            heal_summary.declipped_plateaus += extra_heal.declipped_plateaus;
            heal_summary.attenuated_sub_plosive_frames += extra_heal.attenuated_sub_plosive_frames;
            let (lifted_a, lifted_b) =
                apply_optional_4band_upward_body_lift(safe_sr, &st_a, &st_b, options);
            for &v in &lifted_a {
                peak_lin = peak_lin.max(v.abs());
            }
            new_ch.push(lifted_a);
            if has_b {
                for &v in &lifted_b {
                    peak_lin = peak_lin.max(v.abs());
                }
                new_ch.push(lifted_b);
            }
            ch_idx += 2;
        }
        out_wav.ch_data = new_ch;
    }
    let output_true_peak_dbfs = import_amp_to_db(peak_lin);

    EngineerImportResult {
        route_receipt,
        intent: options.intent,
        applied_upward_body_lift: safe_amt,
        input_lufs,
        output_lufs,
        body_gain_delta_lu: output_lufs - input_lufs,
        output_true_peak_dbfs,
        heal_summary,
        healed_pre_lift_left: stage_l,
        healed_pre_lift_right: stage_r,
        wav: out_wav,
    }
}

/// Re-import-safe variant of `execute_engineer_audio_import` honoring `PriorCodecSignalState`
/// decoded from an incoming Dual-Codec `VCS1MSB1` bundle so already-lifted or already-healed
/// carriers receive only net incremental upward lift and skip redundant floor peeling or healing.
pub fn execute_idempotent_engineer_audio_import(
    wav: &UniversalWav,
    mut options: EngineerImportOptions,
    prior_codec_state: Option<PriorCodecSignalState>,
    policy: IngestPolicy,
) -> EngineerImportResult {
    if let Some(prior) = prior_codec_state {
        let prev_lift = if prior.already_upward_body_lift.is_finite() {
            prior.already_upward_body_lift.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let req_lift = if options.upward_body_lift_amount.is_finite() {
            options.upward_body_lift_amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
        options.upward_body_lift_amount = (req_lift - prev_lift).max(0.0);
        if prior.already_peeled_room_hiss {
            options.peel_passive_room_hiss = false;
        }
        if prior.already_healed_faults {
            options.repair_detected_faults = false;
        }
    }
    let mut res = execute_engineer_audio_import(wav, options, policy);
    if let Some(orig_lufs) = prior_codec_state.and_then(|p| p.original_source_lufs) {
        if orig_lufs.is_finite() {
            res.input_lufs = orig_lufs;
            res.body_gain_delta_lu = res.output_lufs - orig_lufs;
        }
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_hydrogen_install_ingest_intent_body_lift_and_4band_healer() {
        let sr = 44_100_u32;
        let fs = f64::from(sr);
        let n = 44_100_usize;

        let mut clean_l = vec![0.0_f64; n];
        let mut clean_r = vec![0.0_f64; n];
        for (i, (sl, sr_slot)) in clean_l.iter_mut().zip(clean_r.iter_mut()).enumerate() {
            let t = (i as f64) / fs;
            let accent = if t < 0.12 {
                0.72 * (-14.0 * t).exp() * (TAU * 220.0 * t).sin()
            } else {
                0.0
            };
            let sustain = 0.055
                * ((TAU * 196.0 * t).sin()
                    + 0.75 * (TAU * 392.0 * t).sin()
                    + 0.45 * (TAU * 1_174.66 * t).sin()
                    + 0.25 * (TAU * 4_698.63 * t).sin());
            *sl = (accent + sustain).clamp(-0.82, 0.82);
            *sr_slot = (0.90 * accent + 1.05 * sustain).clamp(-0.82, 0.82);
        }

        let stereo_wav = UniversalWav {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 24,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![clean_l.clone(), clean_r.clone()],
        };

        // 1. 0% Archival Pass-Through preserves exact LUFS and stays <= -1.00 dBFS
        let pass_res = execute_engineer_audio_import(
            &stereo_wav,
            EngineerImportOptions::archival_passthrough(UserImportIntent::PolyphonicFullTrack),
            IngestPolicy::default(),
        );
        assert!((pass_res.body_gain_delta_lu).abs() < 0.02);
        assert!(pass_res.output_true_peak_dbfs <= -0.99);

        // 2. +85% Upward Body Lift raises quiet inner musical sustain >= +3.5 dB while holding true peak <= -1.00 dBFS
        let mut lift_opts = EngineerImportOptions::with_upward_body_lift(
            UserImportIntent::PolyphonicFullTrack,
            0.85,
        );
        lift_opts.repair_detected_faults = false;
        let lift_res =
            execute_engineer_audio_import(&stereo_wav, lift_opts, IngestPolicy::default());
        let quiet_slice = 12_000..40_000;
        let rms_before = (stereo_wav.ch_data[0][quiet_slice.clone()]
            .iter()
            .map(|v| v * v)
            .sum::<f64>()
            / (quiet_slice.len() as f64))
            .sqrt();
        let rms_after = (lift_res.wav.ch_data[0][quiet_slice.clone()]
            .iter()
            .map(|v| v * v)
            .sum::<f64>()
            / (quiet_slice.len() as f64))
            .sqrt();
        let quiet_body_lift_db = 20.0 * (rms_after / rms_before.max(1.0e-12)).log10();
        assert!(
            quiet_body_lift_db >= 3.5,
            "Expected >= +3.5 dB upward body lift on quiet musical sustain, got {:+.2} dB",
            quiet_body_lift_db
        );
        assert!(
            lift_res.body_gain_delta_lu >= 0.9,
            "Expected positive integrated LUFS gain, got {:+.2} LU",
            lift_res.body_gain_delta_lu
        );
        assert!(
            lift_res.output_true_peak_dbfs <= -0.99,
            "True peak exceeded -1.00 dBFS ceiling: {:+.2} dBFS",
            lift_res.output_true_peak_dbfs
        );

        // 3. 4-Band + Rosetta Prior Healer repairs simultaneous 38 Hz plosive + -6 dBFS clip + 18-sample dropout
        let mut dmg_l = clean_l.clone();
        let mut dmg_r = clean_r.clone();
        for i in 8_000..24_000 {
            let u = ((i - 8_000) as f64) / 16_000.0;
            let boom = 0.28 * (PI * u).sin() * (TAU * 38.0 * ((i as f64) / fs)).sin();
            dmg_l[i] += boom;
            dmg_r[i] += boom;
        }
        let rail = 0.50_f64;
        for (sl, sr_slot) in dmg_l.iter_mut().zip(dmg_r.iter_mut()) {
            *sl = sl.clamp(-rail, rail);
            *sr_slot = sr_slot.clamp(-rail, rail);
        }
        for k in 0..18_usize {
            dmg_l[15_000 + k] = 0.0;
            dmg_r[15_000 + k] = 0.0;
        }

        let snr_db = |tl: &[f64], tr: &[f64]| -> f64 {
            let mut sig = 0.0_f64;
            let mut err = 0.0_f64;
            for i in 0..n {
                sig += clean_l[i] * clean_l[i] + clean_r[i] * clean_r[i];
                let dl = tl[i] - clean_l[i];
                let dr = tr[i] - clean_r[i];
                err += dl * dl + dr * dr;
            }
            10.0 * (sig / err.max(1.0e-18)).log10()
        };

        let before_snr = snr_db(&dmg_l, &dmg_r);
        let (healed_l, healed_r, heal_sum) =
            heal_4band_with_rosetta_prior(sr, &dmg_l, &dmg_r, rail, 0.002);
        let after_snr = snr_db(&healed_l, &healed_r);

        assert!(heal_sum.repaired_dropout_spans >= 2);
        assert!(heal_sum.declipped_plateaus >= 1);
        assert!(heal_sum.attenuated_sub_plosive_frames > 100);
        assert!(
            after_snr - before_snr >= 6.5,
            "Expected >= +6.5 dB 4-band Rosetta SNR recovery, got before={before_snr:.2} dB, after={after_snr:.2} dB"
        );

        // 4. Re-importing an already +85% lifted carrier with PriorCodecSignalState applies 0.0 double-lift
        let reimport_res = execute_idempotent_engineer_audio_import(
            &lift_res.wav,
            lift_opts,
            Some(PriorCodecSignalState {
                already_upward_body_lift: 0.85,
                already_peeled_room_hiss: true,
                already_healed_faults: true,
                original_source_lufs: Some(lift_res.input_lufs),
            }),
            IngestPolicy::default(),
        );
        assert!(reimport_res.applied_upward_body_lift.abs() < 1.0e-9);
        assert!((reimport_res.output_lufs - lift_res.output_lufs).abs() < 0.02);
    }

    #[test]
    fn adversarial_ingest_intent_body_lift_sanitizes_passthrough_nan_and_biquad() {
        // B12: ImportBiquad2::highpass & k_weight_high_shelf stay finite on NaN/zero params
        let mut hp = ImportBiquad2::highpass(f64::NAN, f64::NAN, f64::NAN);
        assert!(hp.step(0.5).is_finite());
        let mut hs = ImportBiquad2::k_weight_high_shelf(0.0);
        assert!(hs.step(0.5).is_finite());
        let lufs_huge = measure_stereo_k_weighted_lufs(&[1.0e200_f64; 64], &[0.0_f64; 64], 48_000);
        assert!(lufs_huge.is_finite());

        // B13: execute_engineer_audio_import with repair_detected_faults = false sanitizes NaN in healed_pre_lift_*
        let mut ch = vec![0.2_f64; 2048];
        ch[0] = f64::NAN;
        ch[1] = f64::INFINITY;
        let wav = UniversalWav {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 24,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![ch],
        };
        let mut opts =
            EngineerImportOptions::archival_passthrough(UserImportIntent::PolyphonicFullTrack);
        opts.repair_detected_faults = false;
        let res = execute_engineer_audio_import(&wav, opts, IngestPolicy::default());
        assert!(res.healed_pre_lift_left.iter().all(|v| v.is_finite()));
        assert!(res.healed_pre_lift_right.iter().all(|v| v.is_finite()));
        assert!(res.wav.ch_data[0].iter().all(|v| v.is_finite()));
        assert!(res.input_lufs.is_finite() && res.output_lufs.is_finite());
    }

    #[test]
    fn splice_4band_room_peel_normalizes_win_n_across_sample_rates() {
        // -90 dBFS deterministic broadband noise (amplitude ~ 3.16e-5), matching 0.341 s (32 hops) at both rates
        let n_48 = 16_384_usize;
        let n_384 = 131_072_usize;
        let make_noise = |len: usize| -> Vec<f64> {
            let mut state = 0x9E37_79B9_7F4A_7C15_u64;
            (0..len)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    let u = ((state >> 11) as f64) / ((1_u64 << 53) as f64);
                    (u * 2.0 - 1.0) * 3.16e-5
                })
                .collect()
        };
        let noise_48 = make_noise(n_48);
        let noise_384 = make_noise(n_384);

        let (peeled_48, _) = splice_stereo_4_speaker_bands(48_000, &noise_48, &noise_48, true);
        let (raw_48, _) = splice_stereo_4_speaker_bands(48_000, &noise_48, &noise_48, false);
        let (peeled_384, _) = splice_stereo_4_speaker_bands(384_000, &noise_384, &noise_384, true);
        let (raw_384, _) = splice_stereo_4_speaker_bands(384_000, &noise_384, &noise_384, false);

        let rms_mid_high = |bands: &[Vec<f64>; 4]| -> f64 {
            let e: f64 = bands[2]
                .iter()
                .zip(bands[3].iter())
                .map(|(&a, &b)| {
                    let s = a + b;
                    s * s
                })
                .sum();
            (e / (bands[2].len().max(1) as f64)).sqrt()
        };
        let ratio_48 = rms_mid_high(&peeled_48) / rms_mid_high(&raw_48).max(1.0e-18);
        let ratio_384 = rms_mid_high(&peeled_384) / rms_mid_high(&raw_384).max(1.0e-18);
        assert!(
            ratio_48 < 0.70 && ratio_384 < 0.70,
            "Expected -90 dBFS noise peeling at both 48 kHz ({ratio_48:.3}) and 384 kHz ({ratio_384:.3})"
        );
    }
}
