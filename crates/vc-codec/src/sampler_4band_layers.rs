// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Deterministic 5-Layer Sampler Zone Splitter (`4` Zero-Phase Speaker Bands + Cycle-Safe Broadband
//! Attack Transient Layer) for `DecentSampler`, `SFZ`, `VectorSampleZone`, and `VCS1` Pockets.
//!
//! Splits any stereo or mono sample zone orthogonally without neural stem separation or narrowband
//! spectral-flux gating:
//! 1. `2x`-COLA Malvar-sine (`1,024`-window, `512`-hop) zero-phase crossover decomposition across
//!    `SubBassDriver` (`18-90 Hz`), `LowMidWoofer` (`90-320 Hz`), `VocalPresenceMid` (`320-3,200 Hz`),
//!    and `TrebleRibbonAir` (`3,200 Hz-Nyquist`), satisfying `sum_b M_b[k] == 1.0`.
//! 2. Cycle-safe broadband differential-envelope transient weight `w_trans[n] in [0.0, 1.0]` derived
//!    from `RMS_fast[n] / RMS_slow[n]` across `[2.5 dB, 9.0 dB]`, producing five phase-locked layers:
//!    `L_b[n] = (1 - w_trans[n]) * band_b[n]` (`b = 0..4`) and
//!    `L_4[n] = w_trans[n] * sum_b band_b[n]`.
//! 3. Summing all five layers at `0.0 dB` reproduces the original zone with archival null parity
//!    while giving `DecentSampler` and `SFZ` instruments independent musical control over sub-bass
//!    weight, low-mid warmth, midrange presence, treble air, and physical strike transient.

use std::f64::consts::PI;

use crate::containers::crc32_ieee;
use crate::full_song_band_splicer::{
    TransducerCrossoverBank, CROSSOVER_LOW_MID_VOCAL_HZ, CROSSOVER_SUB_LOW_MID_HZ,
    CROSSOVER_VOCAL_TREBLE_HZ, SPLICER_BINS, SPLICER_HOP_N, SPLICER_WIN_N, TRANSDUCER_BAND_COUNT,
};
use crate::sampler_bridge::{UnifiedZoneSpec, VectorSampleZone};
use crate::stream_decoder::CodecError;
use crate::wave_image_frame::{build_malvar_sine_window_1024, fft_radix2_f64_inplace};

/// Total orthogonal sampler layers per zone (`4` sustained speaker-band bodies + `1` broadband transient).
pub const SAMPLER_SPLIT_LAYER_COUNT: usize = 5;
/// Binary magic identifier for the `52-byte` Dual-Codec 5-layer sampler zone pocket (`VCS14BL1`).
pub const VCS1_4BAND_LAYER_MAGIC: [u8; 8] = *b"VCS14BL1";
/// Fixed wire byte length of a serialized `SamplerSplitLayerReceipt` pocket.
pub const VCS1_4BAND_LAYER_WIRE_LEN: usize = 52;

/// Five deterministic acoustic split layers exported per sampler zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SamplerSplitLayer {
    /// `18-90 Hz` sustained sub-bass body (`CC70`).
    SubBassBody = 0,
    /// `90-320 Hz` sustained low-mid warmth and wood resonance (`CC71`).
    LowMidBody = 1,
    /// `320-3,200 Hz` sustained vocal and harmonic core presence (`CC72`).
    VocalPresenceBody = 2,
    /// `3,200 Hz-Nyquist` sustained ribbon-air shimmer (`CC73`).
    TrebleAirBody = 3,
    /// Cycle-safe broadband pick, hammer, breath, or articulation attack transient (`CC74`).
    BroadbandAttackTransient = 4,
}

impl SamplerSplitLayer {
    /// Ordered list of all five sampler split layers.
    pub const ALL: [Self; SAMPLER_SPLIT_LAYER_COUNT] = [
        Self::SubBassBody,
        Self::LowMidBody,
        Self::VocalPresenceBody,
        Self::TrebleAirBody,
        Self::BroadbandAttackTransient,
    ];

    /// Zero-based layer slot index (`0..5`).
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// File-stem suffix used when exporting split `.wav` layer assets for `.dspreset` or `.sfz`.
    #[inline]
    pub const fn file_suffix(self) -> &'static str {
        match self {
            Self::SubBassBody => "sub_bass",
            Self::LowMidBody => "low_mid",
            Self::VocalPresenceBody => "vocal_mid",
            Self::TrebleAirBody => "treble_air",
            Self::BroadbandAttackTransient => "attack_transient",
        }
    }

    /// Human-readable group title for `DecentSampler` UI and `SFZ` group headers.
    #[inline]
    pub const fn group_name(self) -> &'static str {
        match self {
            Self::SubBassBody => "SubBassBody_18_90Hz",
            Self::LowMidBody => "LowMidBody_90_320Hz",
            Self::VocalPresenceBody => "VocalPresenceBody_320_3200Hz",
            Self::TrebleAirBody => "TrebleAirBody_3200Hz_Air",
            Self::BroadbandAttackTransient => "BroadbandAttackTransient",
        }
    }

    /// Default MIDI Continuous Controller number (`CC70..CC74`) bound to layer gain.
    #[inline]
    pub const fn default_midi_cc(self) -> u8 {
        70 + (self as u8)
    }
}

/// Compact `52-byte` metadata receipt stored inside Dual-Codec `VCS1` containers (`VCS14BL1`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SamplerSplitLayerReceipt {
    pub sample_rate: u32,
    pub frames: u32,
    pub energy_shares: [f32; SAMPLER_SPLIT_LAYER_COUNT],
    pub crossover_hz: [f32; 3],
    pub payload_crc32: u32,
}

impl SamplerSplitLayerReceipt {
    /// Serializes the receipt into a `52-byte` little-endian `VCS14BL1` pocket protected by IEEE `CRC-32`.
    pub fn to_vcs1_layer_pocket_bytes(&self) -> [u8; VCS1_4BAND_LAYER_WIRE_LEN] {
        let mut out = [0_u8; VCS1_4BAND_LAYER_WIRE_LEN];
        out[0..8].copy_from_slice(&VCS1_4BAND_LAYER_MAGIC);
        out[8..12].copy_from_slice(&self.sample_rate.to_le_bytes());
        out[12..16].copy_from_slice(&self.frames.to_le_bytes());
        for (idx, &share) in self.energy_shares.iter().enumerate() {
            let clean = if share.is_finite() {
                share.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let off = 16 + idx * 4;
            out[off..off + 4].copy_from_slice(&clean.to_le_bytes());
        }
        for (idx, &fc) in self.crossover_hz.iter().enumerate() {
            let clean = if fc.is_finite() && fc > 0.0 { fc } else { 0.0 };
            let off = 36 + idx * 4;
            out[off..off + 4].copy_from_slice(&clean.to_le_bytes());
        }
        let crc = crc32_ieee(&out[0..48]);
        out[48..52].copy_from_slice(&crc.to_le_bytes());
        out
    }

    /// Decodes and validates a `52-byte` `VCS14BL1` Dual-Codec split-layer receipt pocket.
    pub fn from_vcs1_layer_pocket_bytes(bytes: &[u8]) -> Result<Self, CodecError> {
        if bytes.len() < VCS1_4BAND_LAYER_WIRE_LEN {
            return Err(CodecError::TruncatedInput);
        }
        if bytes[0..8] != VCS1_4BAND_LAYER_MAGIC {
            return Err(CodecError::InvalidMagic);
        }
        let expected_crc = crc32_ieee(&bytes[0..48]);
        let stored_crc = u32::from_le_bytes([bytes[48], bytes[49], bytes[50], bytes[51]]);
        if expected_crc != stored_crc {
            return Err(CodecError::ChecksumMismatch);
        }
        let sample_rate = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let frames = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        if !(8_000..=384_000).contains(&sample_rate) {
            return Err(CodecError::InvalidContainer);
        }
        let mut energy_shares = [0.0_f32; SAMPLER_SPLIT_LAYER_COUNT];
        for (idx, slot) in energy_shares.iter_mut().enumerate() {
            let off = 16 + idx * 4;
            let val =
                f32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
            if !val.is_finite() || !(0.0..=1.001).contains(&val) {
                return Err(CodecError::InvalidContainer);
            }
            *slot = val;
        }
        let mut crossover_hz = [0.0_f32; 3];
        for (idx, slot) in crossover_hz.iter_mut().enumerate() {
            let off = 36 + idx * 4;
            let val =
                f32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
            if !val.is_finite() || val <= 0.0 {
                return Err(CodecError::InvalidContainer);
            }
            *slot = val;
        }
        Ok(Self {
            sample_rate,
            frames,
            energy_shares,
            crossover_hz,
            payload_crc32: stored_crc,
        })
    }
}

/// Complete in-memory 5-layer split representation of a stereo sample zone.
#[derive(Debug, Clone)]
pub struct SamplerSplitLayerSet {
    pub sample_rate: u32,
    pub frames: usize,
    pub layers_left: [Vec<f32>; SAMPLER_SPLIT_LAYER_COUNT],
    pub layers_right: [Vec<f32>; SAMPLER_SPLIT_LAYER_COUNT],
    pub energy_shares: [f32; SAMPLER_SPLIT_LAYER_COUNT],
    pub peak_dbfs: [f32; SAMPLER_SPLIT_LAYER_COUNT],
    pub archival_null_residual_dbfs: f64,
}

impl SamplerSplitLayerSet {
    /// Mixes all five split layers using per-layer decibel trims (`0.0 dB` = unity archival sum).
    pub fn recombine_with_layer_gains_db(
        &self,
        layer_gains_db: &[f32; SAMPLER_SPLIT_LAYER_COUNT],
    ) -> (Vec<f32>, Vec<f32>) {
        let mut gains = [1.0_f64; SAMPLER_SPLIT_LAYER_COUNT];
        for (idx, &db) in layer_gains_db.iter().enumerate() {
            let safe_db = if db.is_finite() {
                f64::from(db).clamp(-96.0, 24.0)
            } else {
                0.0
            };
            gains[idx] = if safe_db <= -95.9 {
                0.0
            } else {
                10.0_f64.powf(safe_db / 20.0)
            };
        }
        let min_layer_len = self
            .layers_left
            .iter()
            .chain(self.layers_right.iter())
            .map(Vec::len)
            .min()
            .unwrap_or(0);
        let n = self.frames.min(min_layer_len);
        let mut out_l = vec![0.0_f32; n];
        let mut out_r = vec![0.0_f32; n];
        for (i, (dst_l, dst_r)) in out_l.iter_mut().zip(out_r.iter_mut()).enumerate() {
            let mut acc_l = 0.0_f64;
            let mut acc_r = 0.0_f64;
            for (layer_idx, &g) in gains.iter().enumerate() {
                let sl = self.layers_left[layer_idx][i];
                let sr = self.layers_right[layer_idx][i];
                if sl.is_finite() {
                    acc_l += f64::from(sl) * g;
                }
                if sr.is_finite() {
                    acc_r += f64::from(sr) * g;
                }
            }
            *dst_l = flush_subnormal_f32(if acc_l.is_finite() { acc_l as f32 } else { 0.0 });
            *dst_r = flush_subnormal_f32(if acc_r.is_finite() { acc_r as f32 } else { 0.0 });
        }
        (out_l, out_r)
    }

    /// Builds the compact `52-byte` `VCS14BL1` Dual-Codec receipt describing this 5-layer zone.
    pub fn build_receipt(&self) -> SamplerSplitLayerReceipt {
        let mut receipt = SamplerSplitLayerReceipt {
            sample_rate: self.sample_rate,
            frames: u32::try_from(self.frames).unwrap_or(u32::MAX),
            energy_shares: self.energy_shares,
            crossover_hz: [
                CROSSOVER_SUB_LOW_MID_HZ as f32,
                CROSSOVER_LOW_MID_VOCAL_HZ as f32,
                CROSSOVER_VOCAL_TREBLE_HZ as f32,
            ],
            payload_crc32: 0,
        };
        let wire = receipt.to_vcs1_layer_pocket_bytes();
        receipt.payload_crc32 = u32::from_le_bytes([wire[48], wire[49], wire[50], wire[51]]);
        receipt
    }
}

#[inline]
fn flush_subnormal_f64(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < 1.0e-15 {
        0.0
    } else {
        x
    }
}

#[inline]
fn flush_subnormal_f32(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < 1.0e-15 {
        0.0
    } else {
        x
    }
}

#[inline]
fn amp_to_db_f32(amp: f64) -> f32 {
    if !amp.is_finite() || amp <= 1.0e-15 {
        -300.0
    } else {
        (20.0 * amp.log10()) as f32
    }
}

#[inline]
fn hann_ramp(x: f64, lo: f64, hi: f64) -> f64 {
    if x <= lo {
        0.0
    } else if x >= hi {
        1.0
    } else {
        0.5 * (1.0 - (PI * (x - lo) / (hi - lo)).cos())
    }
}

/// Decomposes a stereo sample zone into `4` phase-locked speaker-band bodies plus `1` cycle-safe
/// broadband attack transient layer (`5` layers total) with archival unity reconstruction.
pub fn split_stereo_zone_into_4band_and_transient_layers(
    sample_rate: u32,
    left: &[f32],
    right: &[f32],
) -> SamplerSplitLayerSet {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let n = left.len().min(right.len());
    if n == 0 {
        return SamplerSplitLayerSet {
            sample_rate: safe_sr,
            frames: 0,
            layers_left: std::array::from_fn(|_| Vec::new()),
            layers_right: std::array::from_fn(|_| Vec::new()),
            energy_shares: [0.0; SAMPLER_SPLIT_LAYER_COUNT],
            peak_dbfs: [-300.0; SAMPLER_SPLIT_LAYER_COUNT],
            archival_null_residual_dbfs: -300.0,
        };
    }

    let bank = TransducerCrossoverBank::new(safe_sr);
    let win = build_malvar_sine_window_1024();
    let pad = SPLICER_HOP_N;
    let num_hops = (n + SPLICER_HOP_N).div_ceil(SPLICER_HOP_N) + 1;
    let padded_len = num_hops * SPLICER_HOP_N + SPLICER_WIN_N;

    let mut pad_l = vec![0.0_f64; padded_len];
    let mut pad_r = vec![0.0_f64; padded_len];
    for (i, (&sl, &sr_val)) in left.iter().zip(right.iter()).take(n).enumerate() {
        pad_l[pad + i] = flush_subnormal_f64(f64::from(sl));
        pad_r[pad + i] = flush_subnormal_f64(f64::from(sr_val));
    }

    let mut ola_l: [Vec<f64>; TRANSDUCER_BAND_COUNT] =
        std::array::from_fn(|_| vec![0.0_f64; padded_len]);
    let mut ola_r: [Vec<f64>; TRANSDUCER_BAND_COUNT] =
        std::array::from_fn(|_| vec![0.0_f64; padded_len]);

    let mut re_l = [0.0_f64; SPLICER_WIN_N];
    let mut im_l = [0.0_f64; SPLICER_WIN_N];
    let mut re_r = [0.0_f64; SPLICER_WIN_N];
    let mut im_r = [0.0_f64; SPLICER_WIN_N];
    let mut tr_l = [0.0_f64; SPLICER_WIN_N];
    let mut ti_l = [0.0_f64; SPLICER_WIN_N];
    let mut tr_r = [0.0_f64; SPLICER_WIN_N];
    let mut ti_r = [0.0_f64; SPLICER_WIN_N];

    let mut pos = 0_usize;
    while pos + SPLICER_WIN_N <= padded_len {
        for (i, &w_val) in win.iter().enumerate() {
            re_l[i] = pad_l[pos + i] * w_val;
            im_l[i] = 0.0;
            re_r[i] = pad_r[pos + i] * w_val;
            im_r[i] = 0.0;
        }
        fft_radix2_f64_inplace(&mut re_l, &mut im_l, false);
        fft_radix2_f64_inplace(&mut re_r, &mut im_r, false);

        for b in 0..TRANSDUCER_BAND_COUNT {
            for k in 0..SPLICER_BINS {
                let m = bank.masks[b][k];
                tr_l[k] = re_l[k] * m;
                ti_l[k] = im_l[k] * m;
                tr_r[k] = re_r[k] * m;
                ti_r[k] = im_r[k] * m;
                if k > 0 && k < SPLICER_WIN_N / 2 {
                    let mk = SPLICER_WIN_N - k;
                    tr_l[mk] = tr_l[k];
                    ti_l[mk] = -ti_l[k];
                    tr_r[mk] = tr_r[k];
                    ti_r[mk] = -ti_r[k];
                }
            }
            fft_radix2_f64_inplace(&mut tr_l, &mut ti_l, true);
            fft_radix2_f64_inplace(&mut tr_r, &mut ti_r, true);
            for (i, &w_val) in win.iter().enumerate() {
                ola_l[b][pos + i] += tr_l[i] * w_val;
                ola_r[b][pos + i] += tr_r[i] * w_val;
            }
        }
        pos += SPLICER_HOP_N;
    }

    // Cycle-safe broadband differential-envelope transient weight w_trans[n] in [0, 1]
    let fs = f64::from(safe_sr);
    let fast_att = (-1.0 / (0.000_8 * fs)).exp();
    let fast_rel = (-1.0 / (0.006_0 * fs)).exp();
    let slow_att = (-1.0 / (0.024_0 * fs)).exp();
    let slow_rel = (-1.0 / (0.120_0 * fs)).exp();
    let smooth_c = (-1.0 / (0.002_5 * fs)).exp();

    let mut e_fast = 0.0_f64;
    let mut e_slow = 0.0_f64;
    let mut w_smooth = 0.0_f64;

    let mut layers_left: [Vec<f32>; SAMPLER_SPLIT_LAYER_COUNT] =
        std::array::from_fn(|_| vec![0.0_f32; n]);
    let mut layers_right: [Vec<f32>; SAMPLER_SPLIT_LAYER_COUNT] =
        std::array::from_fn(|_| vec![0.0_f32; n]);
    let mut layer_energy = [0.0_f64; SAMPLER_SPLIT_LAYER_COUNT];
    let mut layer_peak = [0.0_f64; SAMPLER_SPLIT_LAYER_COUNT];
    let mut max_null_err = 0.0_f64;

    for i in 0..n {
        let idx = pad + i;
        let b0_l = ola_l[0][idx];
        let b1_l = ola_l[1][idx];
        let b2_l = ola_l[2][idx];
        let b3_l = ola_l[3][idx];
        let b0_r = ola_r[0][idx];
        let b1_r = ola_r[1][idx];
        let b2_r = ola_r[2][idx];
        let b3_r = ola_r[3][idx];

        let sum_l = b0_l + b1_l + b2_l + b3_l;
        let sum_r = b0_r + b1_r + b2_r + b3_r;
        let p = 0.5 * (sum_l * sum_l + sum_r * sum_r);

        let cf = if p > e_fast { fast_att } else { fast_rel };
        e_fast = flush_subnormal_f64(cf * e_fast + (1.0 - cf) * p);
        let cs = if p > e_slow { slow_att } else { slow_rel };
        e_slow = flush_subnormal_f64(cs * e_slow + (1.0 - cs) * p);

        let crest_jump_db = 10.0 * ((e_fast + 1.0e-15) / (e_slow + 1.0e-15)).log10();
        let w_raw = hann_ramp(crest_jump_db, 2.5, 9.0);
        w_smooth = flush_subnormal_f64(smooth_c * w_smooth + (1.0 - smooth_c) * w_raw);
        let body_w = 1.0 - w_smooth;

        let vals_l = [
            body_w * b0_l,
            body_w * b1_l,
            body_w * b2_l,
            body_w * b3_l,
            w_smooth * sum_l,
        ];
        let vals_r = [
            body_w * b0_r,
            body_w * b1_r,
            body_w * b2_r,
            body_w * b3_r,
            w_smooth * sum_r,
        ];

        let mut recon_l_f32 = 0.0_f64;
        let mut recon_r_f32 = 0.0_f64;
        for layer_idx in 0..SAMPLER_SPLIT_LAYER_COUNT {
            let fl = flush_subnormal_f32(vals_l[layer_idx] as f32);
            let fr = flush_subnormal_f32(vals_r[layer_idx] as f32);
            layers_left[layer_idx][i] = fl;
            layers_right[layer_idx][i] = fr;
            let dl = f64::from(fl);
            let dr = f64::from(fr);
            recon_l_f32 += dl;
            recon_r_f32 += dr;
            layer_energy[layer_idx] += dl * dl + dr * dr;
            layer_peak[layer_idx] = layer_peak[layer_idx].max(dl.abs().max(dr.abs()));
        }
        let err_l = (recon_l_f32 - pad_l[idx]).abs();
        let err_r = (recon_r_f32 - pad_r[idx]).abs();
        max_null_err = max_null_err.max(err_l.max(err_r));
    }

    let tot_e = (layer_energy.iter().sum::<f64>()).max(1.0e-18);
    let mut energy_shares = [0.0_f32; SAMPLER_SPLIT_LAYER_COUNT];
    let mut peak_dbfs = [-300.0_f32; SAMPLER_SPLIT_LAYER_COUNT];
    for ((sh_dst, pk_dst), (&e_val, &p_val)) in energy_shares
        .iter_mut()
        .zip(peak_dbfs.iter_mut())
        .zip(layer_energy.iter().zip(layer_peak.iter()))
    {
        *sh_dst = (e_val / tot_e) as f32;
        *pk_dst = amp_to_db_f32(p_val);
    }
    let archival_null_residual_dbfs = if max_null_err <= 1.0e-15 {
        -300.0
    } else {
        20.0 * max_null_err.log10()
    };

    SamplerSplitLayerSet {
        sample_rate: safe_sr,
        frames: n,
        layers_left,
        layers_right,
        energy_shares,
        peak_dbfs,
        archival_null_residual_dbfs,
    }
}

/// Renders a `VectorSampleZone` and decomposes the resulting waveform into the 5 acoustic sampler layers.
pub fn split_vector_sample_zone_into_5_layers(zone: &VectorSampleZone) -> SamplerSplitLayerSet {
    let pcm16 = zone.render_clean_pcm16();
    let mono_f32: Vec<f32> = pcm16.into_iter().map(|s| f32::from(s) / 32_768.0).collect();
    split_stereo_zone_into_4band_and_transient_layers(zone.sample_rate, &mono_f32, &mono_f32)
}

fn escape_xml_attr(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Emits schema-clean `DecentSampler` `<groups>` XML containing 5 phase-locked `<group>` blocks
/// (`SubBassBody`, `LowMidBody`, `VocalPresenceBody`, `TrebleAirBody`, `BroadbandAttackTransient`)
/// for a split `UnifiedZoneSpec`.
pub fn emit_decent_sampler_5layer_groups_xml(
    base_zone: &UnifiedZoneSpec,
    stem_rel_prefix: &str,
) -> String {
    let clean_prefix = escape_xml_attr(stem_rel_prefix.trim_end_matches(".wav"));
    let safe_tuning = if base_zone.tuning_semitones.is_finite() {
        base_zone.tuning_semitones
    } else {
        0.0
    };
    let safe_vol = if base_zone.volume_db.is_finite() {
        base_zone.volume_db
    } else {
        0.0
    };
    let loop_flag = if base_zone.loop_enabled {
        "true"
    } else {
        "false"
    };
    let root = base_zone.root_midi.min(127);
    let lo_n = base_zone.lo_midi.min(127);
    let hi_n = base_zone.hi_midi.min(127);
    let lo_v = base_zone.lo_vel.min(127);
    let hi_v = base_zone.hi_vel.min(127);

    let mut xml = String::from("  <groups>\n");
    for layer in SamplerSplitLayer::ALL {
        let g_name = layer.group_name();
        let suffix = layer.file_suffix();
        xml.push_str(&format!(
            "    <group name=\"{g_name}\" volume=\"0.0000dB\">\n      <sample path=\"{clean_prefix}_{suffix}.wav\" rootNote=\"{root}\" loNote=\"{lo_n}\" hiNote=\"{hi_n}\" loVel=\"{lo_v}\" hiVel=\"{hi_v}\" tuning=\"{safe_tuning:.2}\" volume=\"{safe_vol:.4}dB\" loopEnabled=\"{loop_flag}\" loopStart=\"{}\" loopEnd=\"{}\" loopCrossfade=\"{}\"/>\n    </group>\n",
            base_zone.loop_start, base_zone.loop_end, base_zone.loop_crossfade_frames
        ));
    }
    xml.push_str("  </groups>\n");
    xml
}

/// Emits clean-room `SFZ` 5-layer `<group>` + `<region>` definitions binding MIDI `CC70..CC74`
/// (`amplitude_oncc70..74=100`) to the 5 orthogonal speaker-band and transient sample files.
pub fn emit_sfz_5layer_regions(base_zone: &UnifiedZoneSpec, stem_rel_prefix: &str) -> String {
    let clean_prefix = stem_rel_prefix.trim_end_matches(".wav");
    let root = base_zone.root_midi.min(127);
    let lo_n = base_zone.lo_midi.min(127);
    let hi_n = base_zone.hi_midi.min(127);
    let lo_v = base_zone.lo_vel.min(127);
    let hi_v = base_zone.hi_vel.min(127);
    let safe_vol = if base_zone.volume_db.is_finite() {
        base_zone.volume_db
    } else {
        0.0
    };

    let mut sfz = String::new();
    for layer in SamplerSplitLayer::ALL {
        let cc = layer.default_midi_cc();
        let g_name = layer.group_name();
        let suffix = layer.file_suffix();
        sfz.push_str(&format!(
            "// Layer: {g_name}\n<group> group_label={g_name} volume={safe_vol:.2} amplitude_oncc{cc}=100\n<region> sample={clean_prefix}_{suffix}.wav pitch_keycenter={root} lokey={lo_n} hikey={hi_n} lovel={lo_v} hivel={hi_v}\n\n"
        ));
    }
    sfz
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler_bridge::{
        import_and_validate_dspreset, import_clean_room_sfz, DsEngineVocabulary,
    };
    use std::f64::consts::TAU;

    #[test]
    fn verify_hydrogen_install_vc_codec_4band_sampler_layers() {
        let sr = 44_100_u32;
        let n = 16_384_usize;
        let fs = f64::from(sr);
        let mut left = vec![0.0_f32; n];
        let mut right = vec![0.0_f32; n];

        // Realistic plucked acoustic chord with crisp onset strike + sub, low-mid, vocal-mid, and treble harmonics
        for (i, (slot_l, slot_r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let t = (i as f64) / fs;
            let strike = if t >= 0.020 {
                let dt = t - 0.020;
                0.35 * (-dt / 0.002_2).exp() * (TAU * 2_450.0 * dt).sin()
            } else {
                0.0
            };
            let body = if t >= 0.020 {
                let dt = t - 0.020;
                let env = (1.0 - (-dt / 0.004).exp()) * (-2.4 * dt).exp();
                env * (0.20 * (TAU * 65.41 * dt).sin()
                    + 0.24 * (TAU * 196.00 * dt).sin()
                    + 0.22 * (TAU * 783.99 * dt).sin()
                    + 0.12 * (TAU * 4_978.03 * dt).sin())
            } else {
                0.0
            };
            *slot_l = (strike + body) as f32;
            *slot_r = (0.85 * strike + 0.95 * body) as f32;
        }

        let split = split_stereo_zone_into_4band_and_transient_layers(sr, &left, &right);
        assert_eq!(split.frames, n);
        assert!(
            split.archival_null_residual_dbfs <= -125.0,
            "5-layer unity sum residual must stay <= -125 dBFS in f32, got {:.2} dBFS",
            split.archival_null_residual_dbfs
        );

        let share_sum: f32 = split.energy_shares.iter().sum();
        assert!((share_sum - 1.0).abs() < 1.0e-3);
        for &share in &split.energy_shares {
            assert!(share > 0.000_5);
        }

        // Unity recombination matches original waveform within 1e-6 f32 precision
        let (rec_l, rec_r) = split.recombine_with_layer_gains_db(&[0.0; SAMPLER_SPLIT_LAYER_COUNT]);
        let max_diff = rec_l
            .iter()
            .zip(&left)
            .chain(rec_r.iter().zip(&right))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            max_diff < 1.0e-6,
            "max f32 unity recombination error {max_diff}"
        );

        // VCS14BL1 52-byte Dual-Codec pocket round-trip & CRC-32 corruption rejection
        let receipt = split.build_receipt();
        let mut wire = receipt.to_vcs1_layer_pocket_bytes();
        let decoded =
            SamplerSplitLayerReceipt::from_vcs1_layer_pocket_bytes(&wire).expect("valid VCS14BL1");
        assert_eq!(decoded, receipt);
        wire[20] ^= 0x40;
        assert_eq!(
            SamplerSplitLayerReceipt::from_vcs1_layer_pocket_bytes(&wire),
            Err(CodecError::ChecksumMismatch)
        );

        // Verify DecentSampler & SFZ 5-layer export round-trips cleanly through clean-room importers
        let spec = UnifiedZoneSpec {
            sample_path: String::from("Samples/guitar_c3.wav"),
            root_midi: 60,
            lo_midi: 58,
            hi_midi: 62,
            lo_vel: 1,
            hi_vel: 127,
            tuning_semitones: 0.0,
            volume_db: 0.0,
            pan: 0.0,
            one_shot: false,
            sample_start: 0,
            sample_end: 0,
            loop_enabled: false,
            loop_start: 0,
            loop_end: 0,
            loop_crossfade_frames: 0,
            seq_mode: String::from("always"),
            seq_position: 1,
            attack_sec: 0.001,
            release_sec: 0.25,
        };
        let ds_groups = emit_decent_sampler_5layer_groups_xml(&spec, "Samples/guitar_c3.wav");
        let ds_doc = format!("<DecentSampler minVersion=\"1.0.0\">\n{ds_groups}</DecentSampler>\n");
        let vocab = DsEngineVocabulary::default_embedded();
        let parsed_ds =
            import_and_validate_dspreset(&ds_doc, &vocab).expect("valid 5-layer dspreset");
        assert_eq!(parsed_ds.zones.len(), 5);

        let sfz_doc = emit_sfz_5layer_regions(&spec, "Samples/guitar_c3.wav");
        let parsed_sfz = import_clean_room_sfz(&sfz_doc).expect("valid 5-layer sfz");
        assert_eq!(parsed_sfz.zones.len(), 5);
    }

    #[test]
    fn recombine_with_layer_gains_db_survives_mismatched_lengths_and_non_finite_samples() {
        let malformed = SamplerSplitLayerSet {
            sample_rate: 48_000,
            frames: 512,
            layers_left: [
                vec![f32::NAN, 0.25, 1.0e-22, f32::INFINITY],
                vec![0.1, 0.2],
                vec![0.0; 8],
                vec![0.0; 8],
                vec![0.0; 8],
            ],
            layers_right: [
                vec![f32::NEG_INFINITY, -0.25, 0.0, 0.5],
                vec![0.1, 0.2, 0.3],
                vec![0.0; 8],
                vec![0.0; 8],
                vec![0.0; 8],
            ],
            energy_shares: [0.2; SAMPLER_SPLIT_LAYER_COUNT],
            peak_dbfs: [-12.0; SAMPLER_SPLIT_LAYER_COUNT],
            archival_null_residual_dbfs: -150.0,
        };
        let (out_l, out_r) =
            malformed.recombine_with_layer_gains_db(&[0.0, f32::NAN, f32::INFINITY, -96.0, 0.0]);
        assert_eq!(out_l.len(), 2);
        assert_eq!(out_r.len(), 2);
        assert!(out_l
            .iter()
            .chain(out_r.iter())
            .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)));
    }
}
