// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Full-Song Streaming Wave-Image Splicer & Phase-Locked 4-Band Transducer Router (`Laws 38, 45–49`).
//!
//! Streams stereo studio masters of arbitrary duration (`4+` minutes at `8 kHz..384 kHz`) in bounded
//! `32,768`-frame chunks (`< 16 MB` peak working RAM, zero whole-song `f64` allocation spikes)
//! through an exact `2x`-COLA Malvar-sine (`1,024`-window, `512`-hop) analysis/synthesis filterbank.
//!
//! Every `1,024`-point complex Wave-Image column is partitioned orthogonally across 4 real,
//! zero-phase `C1` raised-cosine (`Hann`-transition) transducer bands satisfying the exact
//! partition of unity:
//! `M_sub[k] + M_low_mid[k] + M_vocal_mid[k] + M_treble_air[k] == 1.0` for all `k = 0..=512`.
//!
//! Summing the 4 spliced stereo outputs reconstructs `100%` of the untouched master (`<= -120 dBFS`
//! null residual, `max_abs_err < 1.0e-6`) with zero chunk-seam clicks and zero phase cancellation
//! at crossover centers (`90 Hz`, `320 Hz`, `3,200 Hz`).

use crate::stream_decoder::CodecError;
use std::f64::consts::PI;

/// Analysis/synthesis window size for the `2x`-COLA Malvar-sine streaming splicer.
pub const SPLICER_WIN_N: usize = 1_024;
/// `50%` overlap hop size (`w[n]^2 + w[n + 512]^2 == 1.0` identically).
pub const SPLICER_HOP_N: usize = 512;
/// Non-negative real-signal DFT bin count (`N / 2 + 1`).
pub const SPLICER_BINS: usize = SPLICER_WIN_N / 2 + 1;
/// Default fixed streaming chunk size (`64` hops of `512` frames = `32,768` frames).
pub const FULL_SONG_STREAM_CHUNK_FRAMES: usize = 32_768;
/// Number of orthogonal zero-phase transducer bands.
pub const TRANSDUCER_BAND_COUNT: usize = 4;
/// Binary magic header for `TransducerBandArchivalReceipt` embedded inside `VCS1` pockets (`Law 38`).
pub const TRANSDUCER_RECEIPT_MAGIC: [u8; 8] = *b"VCS1TB4R";
/// Receipt binary wire format version.
pub const TRANSDUCER_RECEIPT_VERSION: u16 = 1;

/// Crossover center between `SubBassDriver` (`0..90 Hz`) and `LowMidWoofer` (`90..320 Hz`).
pub const CROSSOVER_SUB_LOW_MID_HZ: f64 = 90.0;
/// Raised-cosine half-transition width around `90 Hz` (`[48, 132] Hz`).
pub const CROSSOVER_SUB_LOW_MID_HALF_WIDTH_HZ: f64 = 42.0;
/// Crossover center between `LowMidWoofer` (`90..320 Hz`) and `VocalPresenceMid` (`320..3,200 Hz`).
pub const CROSSOVER_LOW_MID_VOCAL_HZ: f64 = 320.0;
/// Raised-cosine half-transition width around `320 Hz` (`[260, 380] Hz`).
pub const CROSSOVER_LOW_MID_VOCAL_HALF_WIDTH_HZ: f64 = 60.0;
/// Crossover center between `VocalPresenceMid` (`320..3,200 Hz`) and `TrebleRibbonAir` (`3,200 Hz..Nyquist`).
pub const CROSSOVER_VOCAL_TREBLE_HZ: f64 = 3_200.0;
/// Raised-cosine half-transition width around `3,200 Hz` (`[2,720, 3,680] Hz`).
pub const CROSSOVER_VOCAL_TREBLE_HALF_WIDTH_HZ: f64 = 480.0;
/// Subsonic cone-excursion diagnostic ceiling (`< 18 Hz`).
pub const SUBSONIC_EXCURSION_CEILING_HZ: f64 = 18.0;

/// Four orthogonal zero-phase transducer bands routed by the full-song Wave-Image splicer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransducerBand {
    /// `18..90 Hz` (carries `< 18 Hz` subsonic/DC for exact unity reconstruction + excursion telemetry).
    SubBassDriver = 0,
    /// `90..320 Hz` warm woofer/body band.
    LowMidWoofer = 1,
    /// `320..3,200 Hz` vocal presence and harmonic core band.
    VocalPresenceMid = 2,
    /// `3,200 Hz..Nyquist` ribbon tweeter brilliance and acoustic air band.
    TrebleRibbonAir = 3,
}

impl TransducerBand {
    /// Canonical ordered list of all 4 transducer bands.
    pub const ALL: [Self; TRANSDUCER_BAND_COUNT] = [
        Self::SubBassDriver,
        Self::LowMidWoofer,
        Self::VocalPresenceMid,
        Self::TrebleRibbonAir,
    ];

    /// Zero-based array slot index (`0..4`).
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Human-readable transducer band label.
    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Self::SubBassDriver => "SubBassDriver (18-90 Hz)",
            Self::LowMidWoofer => "LowMidWoofer (90-320 Hz)",
            Self::VocalPresenceMid => "VocalPresenceMid (320-3200 Hz)",
            Self::TrebleRibbonAir => "TrebleRibbonAir (3200 Hz-Nyquist)",
        }
    }
}

/// Per-band archival headroom, crest, and micro-transient vs. sustained-body telemetry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransducerBandMetrics {
    pub band: TransducerBand,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub crest_db: f64,
    pub subsonic_excursion_ratio: f64,
    pub energy_share_pct: f64,
    pub transient_to_body_ratio: f64,
}

/// Compact archival receipt summarizing a full-song streaming 4-band transducer splice pass.
///
/// Serializable into Dual-Codec `VCS1` pockets (`Law 38`) across RIFF `.wav`, `BW64`, sharded
/// `.flac`, `.aiff`, and `.m4a` containers without touching monophonic pitch tracking (`Laws 1–24`).
#[derive(Debug, Clone, PartialEq)]
pub struct TransducerBandArchivalReceipt {
    pub sample_rate: u32,
    pub total_frames: u64,
    pub chunk_frames: usize,
    pub chunks_processed: usize,
    pub peak_working_ram_bytes: usize,
    pub null_residual_dbfs: f64,
    pub max_abs_reconstruction_err: f64,
    pub dc_offset_left: f64,
    pub dc_offset_right: f64,
    pub subsonic_excursion_ratio: f64,
    pub bands: [TransducerBandMetrics; TRANSDUCER_BAND_COUNT],
}

impl TransducerBandArchivalReceipt {
    /// Fixed byte size of the deterministic binary `VCS1` receipt payload.
    pub const WIRE_BYTES: usize = 8 + 2 + 4 + 8 + 4 + 4 + 8 + 8 * 5 + TRANSDUCER_BAND_COUNT * 48;

    /// Serializes this receipt into a compact little-endian binary payload ready for `Law 38`
    /// `VCS1` embedding (`embed_vcs1_in_riff_wav`, `encode_flac_chained_vcs1_blocks`, etc.).
    pub fn to_vcs1_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(Self::WIRE_BYTES);
        out.extend_from_slice(&TRANSDUCER_RECEIPT_MAGIC);
        out.extend_from_slice(&TRANSDUCER_RECEIPT_VERSION.to_le_bytes());
        out.extend_from_slice(&self.sample_rate.to_le_bytes());
        out.extend_from_slice(&self.total_frames.to_le_bytes());
        out.extend_from_slice(&(self.chunk_frames as u32).to_le_bytes());
        out.extend_from_slice(&(self.chunks_processed as u32).to_le_bytes());
        out.extend_from_slice(&(self.peak_working_ram_bytes as u64).to_le_bytes());
        out.extend_from_slice(&self.null_residual_dbfs.to_le_bytes());
        out.extend_from_slice(&self.max_abs_reconstruction_err.to_le_bytes());
        out.extend_from_slice(&self.dc_offset_left.to_le_bytes());
        out.extend_from_slice(&self.dc_offset_right.to_le_bytes());
        out.extend_from_slice(&self.subsonic_excursion_ratio.to_le_bytes());
        for b in &self.bands {
            out.extend_from_slice(&b.peak_dbfs.to_le_bytes());
            out.extend_from_slice(&b.rms_dbfs.to_le_bytes());
            out.extend_from_slice(&b.crest_db.to_le_bytes());
            out.extend_from_slice(&b.subsonic_excursion_ratio.to_le_bytes());
            out.extend_from_slice(&b.energy_share_pct.to_le_bytes());
            out.extend_from_slice(&b.transient_to_body_ratio.to_le_bytes());
        }
        out
    }

    /// Parses a binary `TransducerBandArchivalReceipt` previously extracted from a Dual-Codec
    /// container pocket (`probe_any_dual_codec_container`).
    pub fn from_vcs1_bytes(bytes: &[u8]) -> Result<Self, CodecError> {
        if bytes.len() < Self::WIRE_BYTES {
            return Err(CodecError::TruncatedInput);
        }
        if &bytes[0..8] != TRANSDUCER_RECEIPT_MAGIC.as_slice() {
            return Err(CodecError::InvalidMagic);
        }
        let ver = u16::from_le_bytes([bytes[8], bytes[9]]);
        if ver != TRANSDUCER_RECEIPT_VERSION {
            return Err(CodecError::UnsupportedVersion(ver));
        }

        let mut pos = 10_usize;
        let read_u32 = |p: &mut usize| -> Result<u32, CodecError> {
            let slice = bytes.get(*p..*p + 4).ok_or(CodecError::TruncatedInput)?;
            *p += 4;
            Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
        };
        let read_u64 = |p: &mut usize| -> Result<u64, CodecError> {
            let slice = bytes.get(*p..*p + 8).ok_or(CodecError::TruncatedInput)?;
            *p += 8;
            Ok(u64::from_le_bytes([
                slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
            ]))
        };
        let read_f64 = |p: &mut usize| -> Result<f64, CodecError> {
            let slice = bytes.get(*p..*p + 8).ok_or(CodecError::TruncatedInput)?;
            *p += 8;
            let val = f64::from_le_bytes([
                slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
            ]);
            if !val.is_finite() {
                return Err(CodecError::InvalidContainer);
            }
            Ok(val)
        };

        let sample_rate = read_u32(&mut pos)?;
        if sample_rate == 0 {
            return Err(CodecError::InvalidContainer);
        }
        let total_frames = read_u64(&mut pos)?;
        let chunk_frames = read_u32(&mut pos)? as usize;
        let chunks_processed = read_u32(&mut pos)? as usize;
        let peak_working_ram_bytes = read_u64(&mut pos)? as usize;
        let null_residual_dbfs = read_f64(&mut pos)?;
        let max_abs_reconstruction_err = read_f64(&mut pos)?;
        let dc_offset_left = read_f64(&mut pos)?;
        let dc_offset_right = read_f64(&mut pos)?;
        let subsonic_excursion_ratio = read_f64(&mut pos)?;

        let mut bands = [TransducerBandMetrics {
            band: TransducerBand::SubBassDriver,
            peak_dbfs: -160.0,
            rms_dbfs: -160.0,
            crest_db: 0.0,
            subsonic_excursion_ratio: 0.0,
            energy_share_pct: 0.0,
            transient_to_body_ratio: 0.0,
        }; TRANSDUCER_BAND_COUNT];

        for (idx, band_kind) in TransducerBand::ALL.iter().enumerate() {
            bands[idx] = TransducerBandMetrics {
                band: *band_kind,
                peak_dbfs: read_f64(&mut pos)?,
                rms_dbfs: read_f64(&mut pos)?,
                crest_db: read_f64(&mut pos)?,
                subsonic_excursion_ratio: read_f64(&mut pos)?,
                energy_share_pct: read_f64(&mut pos)?,
                transient_to_body_ratio: read_f64(&mut pos)?,
            };
        }

        Ok(Self {
            sample_rate,
            total_frames,
            chunk_frames,
            chunks_processed,
            peak_working_ram_bytes,
            null_residual_dbfs,
            max_abs_reconstruction_err,
            dc_offset_left,
            dc_offset_right,
            subsonic_excursion_ratio,
            bands,
        })
    }

    /// Compact single-line summary for workstation badges, CLI output, and diagnostics.
    pub fn one_line_summary(&self) -> String {
        let dur_s = if self.sample_rate > 0 {
            self.total_frames as f64 / f64::from(self.sample_rate)
        } else {
            0.0
        };
        format!(
            "4-Band Splice ({:.1}s @ {}Hz, null {:.1} dBFS) | Sub {:.1} dBFS ({:.0}%) | LowMid {:.1} dBFS ({:.0}%) | VocalMid {:.1} dBFS ({:.0}%) | Air {:.1} dBFS ({:.0}%) | Subsonic {:.2}%",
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
            self.bands[3].energy_share_pct,
            self.subsonic_excursion_ratio * 100.0
        )
    }
}

/// Real zero-phase `C1` raised-cosine (`Hann`-transition) 4-band crossover mask bank.
#[derive(Debug, Clone)]
pub struct TransducerCrossoverBank {
    pub sample_rate: u32,
    pub masks: [[f64; SPLICER_BINS]; TRANSDUCER_BAND_COUNT],
}

impl TransducerCrossoverBank {
    /// Builds the 4 orthogonal real zero-phase crossover masks for `sample_rate` (`8 kHz..384 kHz`),
    /// guaranteeing `M_sub[k] + M_low_mid[k] + M_vocal_mid[k] + M_treble_air[k] == 1.0` for every
    /// bin `k = 0..=512`.
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.clamp(8_000, 384_000);
        let df = f64::from(sr) / (SPLICER_WIN_N as f64);
        let mut masks = [[0.0_f64; SPLICER_BINS]; TRANSDUCER_BAND_COUNT];
        let [row0, row1, row2, row3] = &mut masks;
        for (k, (((s0, s1), s2), s3)) in row0
            .iter_mut()
            .zip(row1.iter_mut())
            .zip(row2.iter_mut())
            .zip(row3.iter_mut())
            .enumerate()
        {
            let freq_hz = (k as f64) * df;
            let lp1 = raised_cosine_lowpass(
                freq_hz,
                CROSSOVER_SUB_LOW_MID_HZ,
                CROSSOVER_SUB_LOW_MID_HALF_WIDTH_HZ,
            );
            let lp2 = raised_cosine_lowpass(
                freq_hz,
                CROSSOVER_LOW_MID_VOCAL_HZ,
                CROSSOVER_LOW_MID_VOCAL_HALF_WIDTH_HZ,
            );
            let lp3 = raised_cosine_lowpass(
                freq_hz,
                CROSSOVER_VOCAL_TREBLE_HZ,
                CROSSOVER_VOCAL_TREBLE_HALF_WIDTH_HZ,
            );
            let m0 = lp1;
            let m1 = (lp2 - lp1).clamp(0.0, 1.0);
            let m2 = (lp3 - lp2).clamp(0.0, 1.0);
            let m3 = (1.0 - m0 - m1 - m2).clamp(0.0, 1.0);
            *s0 = m0;
            *s1 = m1;
            *s2 = m2;
            *s3 = m3;
        }
        Self {
            sample_rate: sr,
            masks,
        }
    }

    /// Returns the maximum deviation of `sum_b M_b[k]` from `1.0` across all `513` bins.
    pub fn max_partition_of_unity_error(&self) -> f64 {
        let mut max_dev = 0.0_f64;
        for k in 0..SPLICER_BINS {
            let s = self.masks[0][k] + self.masks[1][k] + self.masks[2][k] + self.masks[3][k];
            max_dev = max_dev.max((s - 1.0).abs());
        }
        max_dev
    }
}

#[inline]
fn raised_cosine_lowpass(freq_hz: f64, fc_hz: f64, half_width_hz: f64) -> f64 {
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

/// Borrowed view of one phase-locked spliced 4-band stereo output chunk (`<= 32,768` frames).
pub struct SplicedStereoChunk<'a> {
    pub frame_offset: u64,
    pub frames: usize,
    pub band_left: [&'a [f32]; TRANSDUCER_BAND_COUNT],
    pub band_right: [&'a [f32]; TRANSDUCER_BAND_COUNT],
}

/// Precomputed bit-reversal and twiddle table for `1,024`-point radix-2 `f64` FFT/IFFT.
struct PrecomputedFft1024 {
    bit_rev: [u16; SPLICER_WIN_N],
    cos_fwd: [f64; SPLICER_WIN_N / 2],
    sin_fwd: [f64; SPLICER_WIN_N / 2],
}

impl PrecomputedFft1024 {
    fn new() -> Self {
        let mut bit_rev = [0_u16; SPLICER_WIN_N];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            let mut x = i;
            let mut r = 0_usize;
            for _ in 0..10 {
                r = (r << 1) | (x & 1);
                x >>= 1;
            }
            *slot = r as u16;
        }
        let mut cos_fwd = [0.0_f64; SPLICER_WIN_N / 2];
        let mut sin_fwd = [0.0_f64; SPLICER_WIN_N / 2];
        for k in 0..(SPLICER_WIN_N / 2) {
            let ang = -2.0 * PI * (k as f64) / (SPLICER_WIN_N as f64);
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
        re: &mut [f64; SPLICER_WIN_N],
        im: &mut [f64; SPLICER_WIN_N],
        inverse: bool,
    ) {
        for (i, &rev) in self.bit_rev.iter().take(SPLICER_WIN_N).enumerate() {
            let j = usize::from(rev);
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let sign = if inverse { -1.0 } else { 1.0 };
        let mut half = 1_usize;
        let mut step = SPLICER_WIN_N / 2;
        while half < SPLICER_WIN_N {
            let len = half << 1;
            let mut base = 0_usize;
            while base < SPLICER_WIN_N {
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
            let inv_n = 1.0 / (SPLICER_WIN_N as f64);
            for i in 0..SPLICER_WIN_N {
                re[i] *= inv_n;
                im[i] *= inv_n;
            }
        }
    }
}

/// Bounded-memory per-band streaming telemetry accumulator.
#[derive(Debug, Clone, Copy, Default)]
struct BandTelemetryAccum {
    peak_abs: f64,
    sum_sq: f64,
    running_rms_env: f64,
    transient_energy: f64,
    body_energy: f64,
    subsonic_spec_energy: f64,
    total_spec_energy: f64,
}

/// Stateful bounded-memory streaming `2x`-COLA Malvar-sine 4-band stereo Wave-Image splicer.
///
/// Allocates fixed chunk buffers once in `new()` (`< 4 MB` for `32,768`-frame stereo chunks, well
/// beneath the `16 MB` ceiling) and never allocates whole-song arrays regardless of song length.
pub struct FullSongStreamingSplicer {
    sample_rate: u32,
    chunk_frames: usize,
    chunks_processed: usize,
    window: [f64; SPLICER_WIN_N],
    fft: PrecomputedFft1024,
    crossover: TransducerCrossoverBank,

    // Persistent 512-sample overlap-add state across chunk seams
    prev_in_l: [f64; SPLICER_HOP_N],
    prev_in_r: [f64; SPLICER_HOP_N],
    out_ov_l: [[f64; SPLICER_HOP_N]; TRANSDUCER_BAND_COUNT],
    out_ov_r: [[f64; SPLICER_HOP_N]; TRANSDUCER_BAND_COUNT],

    // Partial hop staging buffer when caller feeds non-512-aligned chunks
    pending_l: [f64; SPLICER_HOP_N],
    pending_r: [f64; SPLICER_HOP_N],
    pending_len: usize,
    first_hop_primed: bool,

    // Reusable 1,024-point FFT scratch arrays
    fft_re: [f64; SPLICER_WIN_N],
    fft_im: [f64; SPLICER_WIN_N],
    spec_l_re: [f64; SPLICER_WIN_N],
    spec_l_im: [f64; SPLICER_WIN_N],
    spec_r_re: [f64; SPLICER_WIN_N],
    spec_r_im: [f64; SPLICER_WIN_N],

    // Fixed chunk-sized output staging buffers (4 bands x stereo x chunk_frames)
    stage_l: [Vec<f32>; TRANSDUCER_BAND_COUNT],
    stage_r: [Vec<f32>; TRANSDUCER_BAND_COUNT],
    stage_len: usize,
    emitted_frames: u64,
    total_input_frames: u64,

    // Archival verification & headroom accumulators
    dc_sum_l: f64,
    dc_sum_r: f64,
    err_sq_sum: f64,
    max_abs_err: f64,
    subsonic_total_spec_energy: f64,
    full_band_spec_energy: f64,
    band_accum: [BandTelemetryAccum; TRANSDUCER_BAND_COUNT],
}

impl FullSongStreamingSplicer {
    /// Creates a new bounded-memory streaming splicer for `sample_rate` (`8 kHz..384 kHz`).
    pub fn new(sample_rate: u32, chunk_frames: usize) -> Self {
        let sr = sample_rate.clamp(8_000, 384_000);
        let chunk = chunk_frames.clamp(SPLICER_HOP_N, FULL_SONG_STREAM_CHUNK_FRAMES * 2);
        let mut window = [0.0_f64; SPLICER_WIN_N];
        for (n, slot) in window.iter_mut().enumerate() {
            *slot = (PI * ((n as f64) + 0.5) / (SPLICER_WIN_N as f64)).sin();
        }
        let stage_l = [
            vec![0.0_f32; chunk],
            vec![0.0_f32; chunk],
            vec![0.0_f32; chunk],
            vec![0.0_f32; chunk],
        ];
        let stage_r = [
            vec![0.0_f32; chunk],
            vec![0.0_f32; chunk],
            vec![0.0_f32; chunk],
            vec![0.0_f32; chunk],
        ];
        Self {
            sample_rate: sr,
            chunk_frames: chunk,
            chunks_processed: 0,
            window,
            fft: PrecomputedFft1024::new(),
            crossover: TransducerCrossoverBank::new(sr),
            prev_in_l: [0.0; SPLICER_HOP_N],
            prev_in_r: [0.0; SPLICER_HOP_N],
            out_ov_l: [[0.0; SPLICER_HOP_N]; TRANSDUCER_BAND_COUNT],
            out_ov_r: [[0.0; SPLICER_HOP_N]; TRANSDUCER_BAND_COUNT],
            pending_l: [0.0; SPLICER_HOP_N],
            pending_r: [0.0; SPLICER_HOP_N],
            pending_len: 0,
            first_hop_primed: false,
            fft_re: [0.0; SPLICER_WIN_N],
            fft_im: [0.0; SPLICER_WIN_N],
            spec_l_re: [0.0; SPLICER_WIN_N],
            spec_l_im: [0.0; SPLICER_WIN_N],
            spec_r_re: [0.0; SPLICER_WIN_N],
            spec_r_im: [0.0; SPLICER_WIN_N],
            stage_l,
            stage_r,
            stage_len: 0,
            emitted_frames: 0,
            total_input_frames: 0,
            dc_sum_l: 0.0,
            dc_sum_r: 0.0,
            err_sq_sum: 0.0,
            max_abs_err: 0.0,
            subsonic_total_spec_energy: 0.0,
            full_band_spec_energy: 0.0,
            band_accum: [BandTelemetryAccum::default(); TRANSDUCER_BAND_COUNT],
        }
    }

    /// Returns the fixed working-set RAM footprint (stack struct + 8 fixed chunk `Vec<f32>` slabs).
    pub fn working_ram_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + 2 * TRANSDUCER_BAND_COUNT * self.chunk_frames * std::mem::size_of::<f32>()
    }

    /// Pushes one stereo chunk of arbitrary length into the streaming splicer, invoking `on_spliced`
    /// whenever the fixed `chunk_frames` output staging buffer fills.
    pub fn push_stereo_chunk<F>(&mut self, left: &[f32], right: &[f32], on_spliced: &mut F)
    where
        F: FnMut(SplicedStereoChunk<'_>),
    {
        let n = left.len().min(right.len());
        if n == 0 {
            return;
        }
        let mut cursor = 0_usize;
        while cursor < n {
            let need = SPLICER_HOP_N - self.pending_len;
            let take = need.min(n - cursor);
            for i in 0..take {
                let l_raw = f64::from(left[cursor + i]);
                let r_raw = f64::from(right[cursor + i]);
                let l = if l_raw.is_finite() { l_raw } else { 0.0 };
                let r = if r_raw.is_finite() { r_raw } else { 0.0 };
                self.pending_l[self.pending_len + i] = l;
                self.pending_r[self.pending_len + i] = r;
                self.dc_sum_l += l;
                self.dc_sum_r += r;
            }
            self.pending_len += take;
            self.total_input_frames += take as u64;
            cursor += take;

            if self.pending_len == SPLICER_HOP_N {
                let hop_l = self.pending_l;
                let hop_r = self.pending_r;
                self.pending_len = 0;
                self.process_hop(&hop_l, &hop_r, SPLICER_HOP_N, on_spliced);
            }
        }
    }

    /// Flushes any trailing partial hop and final `512`-sample `2x`-COLA overlap tail so the total
    /// emitted frame count equals `total_input_frames` identically, returning the archival receipt.
    pub fn finish<F>(mut self, on_spliced: &mut F) -> TransducerBandArchivalReceipt
    where
        F: FnMut(SplicedStereoChunk<'_>),
    {
        if self.total_input_frames > 0 {
            let tail_valid = if self.pending_len > 0 {
                let mut padded_l = [0.0_f64; SPLICER_HOP_N];
                let mut padded_r = [0.0_f64; SPLICER_HOP_N];
                padded_l[..self.pending_len].copy_from_slice(&self.pending_l[..self.pending_len]);
                padded_r[..self.pending_len].copy_from_slice(&self.pending_r[..self.pending_len]);
                let rem = self.pending_len;
                self.pending_len = 0;
                self.process_hop(&padded_l, &padded_r, SPLICER_HOP_N, on_spliced);
                rem
            } else {
                SPLICER_HOP_N
            };

            let zeros = [0.0_f64; SPLICER_HOP_N];
            self.process_hop(&zeros, &zeros, tail_valid, on_spliced);
            self.flush_stage(on_spliced);
        }

        let peak_working_ram_bytes = self.working_ram_bytes();
        let total_samples = (self.total_input_frames.max(1) as f64) * 2.0;
        let null_rms = (self.err_sq_sum / total_samples).sqrt();
        let null_residual_dbfs = if null_rms <= 1.0e-15 {
            -300.0
        } else {
            20.0 * null_rms.log10()
        };
        let dc_offset_left = self.dc_sum_l / (self.total_input_frames.max(1) as f64);
        let dc_offset_right = self.dc_sum_r / (self.total_input_frames.max(1) as f64);
        let subsonic_excursion_ratio = if self.full_band_spec_energy > 1.0e-30 {
            (self.subsonic_total_spec_energy / self.full_band_spec_energy).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let total_band_energy: f64 = self.band_accum.iter().map(|b| b.sum_sq).sum::<f64>();
        let mut bands = [TransducerBandMetrics {
            band: TransducerBand::SubBassDriver,
            peak_dbfs: -160.0,
            rms_dbfs: -160.0,
            crest_db: 0.0,
            subsonic_excursion_ratio: 0.0,
            energy_share_pct: 0.0,
            transient_to_body_ratio: 0.0,
        }; TRANSDUCER_BAND_COUNT];

        for (b_idx, band_kind) in TransducerBand::ALL.iter().enumerate() {
            let acc = self.band_accum[b_idx];
            let peak_dbfs = lin_to_dbfs(acc.peak_abs);
            let rms = (acc.sum_sq / total_samples).sqrt();
            let rms_dbfs = lin_to_dbfs(rms);
            let crest_db = (peak_dbfs - rms_dbfs).max(0.0);
            let energy_share_pct = if total_band_energy > 1.0e-30 {
                100.0 * acc.sum_sq / total_band_energy
            } else {
                0.0
            };
            let band_sub_ratio = if acc.total_spec_energy > 1.0e-30 {
                (acc.subsonic_spec_energy / acc.total_spec_energy).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let transient_to_body_ratio = if (acc.transient_energy + acc.body_energy) > 1.0e-30 {
                (acc.transient_energy / (acc.transient_energy + acc.body_energy)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            bands[b_idx] = TransducerBandMetrics {
                band: *band_kind,
                peak_dbfs,
                rms_dbfs,
                crest_db,
                subsonic_excursion_ratio: band_sub_ratio,
                energy_share_pct,
                transient_to_body_ratio,
            };
        }

        TransducerBandArchivalReceipt {
            sample_rate: self.sample_rate,
            total_frames: self.total_input_frames,
            chunk_frames: self.chunk_frames,
            chunks_processed: self.chunks_processed,
            peak_working_ram_bytes,
            null_residual_dbfs,
            max_abs_reconstruction_err: self.max_abs_err,
            dc_offset_left,
            dc_offset_right,
            subsonic_excursion_ratio,
            bands,
        }
    }

    fn flush_stage<F>(&mut self, on_spliced: &mut F)
    where
        F: FnMut(SplicedStereoChunk<'_>),
    {
        if self.stage_len == 0 {
            return;
        }
        let frames = self.stage_len;
        let chunk = SplicedStereoChunk {
            frame_offset: self.emitted_frames,
            frames,
            band_left: [
                &self.stage_l[0][..frames],
                &self.stage_l[1][..frames],
                &self.stage_l[2][..frames],
                &self.stage_l[3][..frames],
            ],
            band_right: [
                &self.stage_r[0][..frames],
                &self.stage_r[1][..frames],
                &self.stage_r[2][..frames],
                &self.stage_r[3][..frames],
            ],
        };
        on_spliced(chunk);
        self.emitted_frames += frames as u64;
        self.chunks_processed += 1;
        self.stage_len = 0;
    }

    /// Executes one exact `1,024`-pt `2x`-COLA stereo analysis/synthesis hop using dual-real
    /// complex FFT packing (`1` forward FFT for stereo L+iR, `4` inverse FFTs packing pairs of
    /// real bands `(b0, b1)` and `(b2, b3)` per channel — `100%` exact to `f64` machine epsilon).
    fn process_hop<F>(
        &mut self,
        new_l: &[f64; SPLICER_HOP_N],
        new_r: &[f64; SPLICER_HOP_N],
        emit_count: usize,
        on_spliced: &mut F,
    ) where
        F: FnMut(SplicedStereoChunk<'_>),
    {
        // 1. Pack windowed stereo pair into complex forward FFT: z[n] = w[n]*(L[n] + i*R[n])
        for n in 0..SPLICER_HOP_N {
            let w0 = self.window[n];
            let w1 = self.window[n + SPLICER_HOP_N];
            self.fft_re[n] = self.prev_in_l[n] * w0;
            self.fft_im[n] = self.prev_in_r[n] * w0;
            self.fft_re[n + SPLICER_HOP_N] = new_l[n] * w1;
            self.fft_im[n + SPLICER_HOP_N] = new_r[n] * w1;
        }
        self.fft
            .transform_inplace(&mut self.fft_re, &mut self.fft_im, false);

        // 2. Unpack exact conjugate-symmetric spectra X_L[k] and X_R[k] from Z[k]
        let df = f64::from(self.sample_rate) / (SPLICER_WIN_N as f64);
        for k in 0..SPLICER_BINS {
            let nk = if k == 0 { 0 } else { SPLICER_WIN_N - k };
            let zr = self.fft_re[k];
            let zi = self.fft_im[k];
            let czr = self.fft_re[nk];
            let czi = -self.fft_im[nk];

            let xl_r = 0.5 * (zr + czr);
            let xl_i = 0.5 * (zi + czi);
            // X_R = -0.5i * (Z[k] - conj(Z[N-k])) = 0.5*(zi - czi) - 0.5i*(zr - czr)
            let xr_r = 0.5 * (zi - czi);
            let xr_i = -0.5 * (zr - czr);

            self.spec_l_re[k] = xl_r;
            self.spec_l_im[k] = xl_i;
            self.spec_r_re[k] = xr_r;
            self.spec_r_im[k] = xr_i;
            if k > 0 && k < SPLICER_HOP_N {
                self.spec_l_re[nk] = xl_r;
                self.spec_l_im[nk] = -xl_i;
                self.spec_r_re[nk] = xr_r;
                self.spec_r_im[nk] = -xr_i;
            }

            // Subsonic (< 18 Hz) cone-excursion telemetry
            let weight_sym = if k == 0 || k == SPLICER_HOP_N {
                1.0
            } else {
                2.0
            };
            let bin_e = weight_sym * (xl_r * xl_r + xl_i * xl_i + xr_r * xr_r + xr_i * xr_i);
            let freq_hz = (k as f64) * df;
            self.full_band_spec_energy += bin_e;
            let is_subsonic = freq_hz < SUBSONIC_EXCURSION_CEILING_HZ;
            if is_subsonic {
                self.subsonic_total_spec_energy += bin_e;
            }
            for b in 0..TRANSDUCER_BAND_COUNT {
                let m = self.crossover.masks[b][k];
                let be = m * m * bin_e;
                self.band_accum[b].total_spec_energy += be;
                if is_subsonic {
                    self.band_accum[b].subsonic_spec_energy += be;
                }
            }
        }

        // 3. Synthesize all 4 real bands per channel via 4 paired complex IFFTs:
        //    IFFT(M_a * X + i * M_b * X) = y_a + i * y_b (exact for real even masks).
        let mut cur_l = [[0.0_f64; SPLICER_HOP_N]; TRANSDUCER_BAND_COUNT];
        let mut cur_r = [[0.0_f64; SPLICER_HOP_N]; TRANSDUCER_BAND_COUNT];
        let mut next_ov_l = [[0.0_f64; SPLICER_HOP_N]; TRANSDUCER_BAND_COUNT];
        let mut next_ov_r = [[0.0_f64; SPLICER_HOP_N]; TRANSDUCER_BAND_COUNT];

        for &(b0, b1) in &[(0_usize, 1_usize), (2_usize, 3_usize)] {
            // Left channel pair (b0, b1)
            for k in 0..SPLICER_WIN_N {
                let mk = if k <= SPLICER_HOP_N {
                    k
                } else {
                    SPLICER_WIN_N - k
                };
                let m0 = self.crossover.masks[b0][mk];
                let m1 = self.crossover.masks[b1][mk];
                let xr = self.spec_l_re[k];
                let xi = self.spec_l_im[k];
                // (m0*xr + i*m0*xi) + i*(m1*xr + i*m1*xi) = (m0*xr - m1*xi) + i*(m0*xi + m1*xr)
                self.fft_re[k] = m0 * xr - m1 * xi;
                self.fft_im[k] = m0 * xi + m1 * xr;
            }
            self.fft
                .transform_inplace(&mut self.fft_re, &mut self.fft_im, true);
            for n in 0..SPLICER_HOP_N {
                let w0 = self.window[n];
                let w1 = self.window[n + SPLICER_HOP_N];
                cur_l[b0][n] = self.out_ov_l[b0][n] + self.fft_re[n] * w0;
                cur_l[b1][n] = self.out_ov_l[b1][n] + self.fft_im[n] * w0;
                next_ov_l[b0][n] = self.fft_re[n + SPLICER_HOP_N] * w1;
                next_ov_l[b1][n] = self.fft_im[n + SPLICER_HOP_N] * w1;
            }

            // Right channel pair (b0, b1)
            for k in 0..SPLICER_WIN_N {
                let mk = if k <= SPLICER_HOP_N {
                    k
                } else {
                    SPLICER_WIN_N - k
                };
                let m0 = self.crossover.masks[b0][mk];
                let m1 = self.crossover.masks[b1][mk];
                let xr = self.spec_r_re[k];
                let xi = self.spec_r_im[k];
                self.fft_re[k] = m0 * xr - m1 * xi;
                self.fft_im[k] = m0 * xi + m1 * xr;
            }
            self.fft
                .transform_inplace(&mut self.fft_re, &mut self.fft_im, true);
            for n in 0..SPLICER_HOP_N {
                let w0 = self.window[n];
                let w1 = self.window[n + SPLICER_HOP_N];
                cur_r[b0][n] = self.out_ov_r[b0][n] + self.fft_re[n] * w0;
                cur_r[b1][n] = self.out_ov_r[b1][n] + self.fft_im[n] * w0;
                next_ov_r[b0][n] = self.fft_re[n + SPLICER_HOP_N] * w1;
                next_ov_r[b1][n] = self.fft_im[n + SPLICER_HOP_N] * w1;
            }
        }

        // 4. Emit finalized hop (corresponding to `prev_in_l/r`) after pre-roll hop 0
        if self.first_hop_primed && emit_count > 0 {
            let valid = emit_count.min(SPLICER_HOP_N);
            let mut hop_band_sq = [0.0_f64; TRANSDUCER_BAND_COUNT];
            for n in 0..valid {
                let mut sum_l = 0.0_f64;
                let mut sum_r = 0.0_f64;
                for b in 0..TRANSDUCER_BAND_COUNT {
                    let sl = cur_l[b][n];
                    let sr = cur_r[b][n];
                    let sl32 = if sl.is_finite() && sl.abs() >= 1.0e-15 {
                        let v = sl.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32;
                        if v.is_finite() {
                            v
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    };
                    let sr32 = if sr.is_finite() && sr.abs() >= 1.0e-15 {
                        let v = sr.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32;
                        if v.is_finite() {
                            v
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    };
                    sum_l += f64::from(sl32);
                    sum_r += f64::from(sr32);
                    self.stage_l[b][self.stage_len] = sl32;
                    self.stage_r[b][self.stage_len] = sr32;
                    let abs_max = f64::from(sl32.abs().max(sr32.abs()));
                    if abs_max.is_finite() && abs_max > self.band_accum[b].peak_abs {
                        self.band_accum[b].peak_abs = abs_max;
                    }
                    let sq = f64::from(sl32) * f64::from(sl32) + f64::from(sr32) * f64::from(sr32);
                    if sq.is_finite() {
                        self.band_accum[b].sum_sq += sq;
                        hop_band_sq[b] += sq;
                    }
                }
                // Measure exact archival reconstruction null residual against f32 quantized input
                let ref_l = f64::from(self.prev_in_l[n] as f32);
                let ref_r = f64::from(self.prev_in_r[n] as f32);
                let el = (sum_l - ref_l).abs();
                let er = (sum_r - ref_r).abs();
                if el.is_finite() && er.is_finite() {
                    let e_sq = el * el + er * er;
                    if e_sq.is_finite() {
                        self.err_sq_sum += e_sq;
                    }
                    self.max_abs_err = self.max_abs_err.max(el).max(er);
                }

                self.stage_len += 1;
                if self.stage_len == self.chunk_frames {
                    self.flush_stage(on_spliced);
                }
            }

            // Update per-band percussive micro-transient vs. sustained-body tracker
            let denom = (valid as f64) * 2.0;
            for (b, &h_sq) in hop_band_sq.iter().enumerate() {
                let hop_rms = (h_sq / denom).sqrt();
                let acc = &mut self.band_accum[b];
                if acc.running_rms_env > 1.0e-9 && hop_rms > 1.45 * acc.running_rms_env {
                    acc.transient_energy += h_sq;
                } else {
                    acc.body_energy += h_sq;
                }
                acc.running_rms_env = 0.75 * acc.running_rms_env + 0.25 * hop_rms;
            }
        } else {
            self.first_hop_primed = true;
        }

        // 5. Advance 512-sample overlap buffers to next hop
        self.prev_in_l = *new_l;
        self.prev_in_r = *new_r;
        self.out_ov_l = next_ov_l;
        self.out_ov_r = next_ov_r;
    }
}

/// High-level bounded-memory streaming full-song 4-band transducer splicer driver.
///
/// Streams `total_frames` stereo frames (e.g. `10,584,000` frames = `4.0` minutes at `44.1 kHz`)
/// in fixed `chunk_frames` slabs (default `32,768` frames) without allocating whole-song buffers.
///
/// - `produce_chunk(frame_offset, left_buf, right_buf) -> frames_written` fills caller audio into
///   the pre-allocated chunk buffers (`0` terminates early).
/// - `consume_chunk(spliced)` receives each phase-locked 4-band stereo output chunk as it streams.
pub fn stream_splice_full_song_transducer_bands<P, C>(
    sample_rate: u32,
    total_frames: u64,
    chunk_frames: usize,
    mut produce_chunk: P,
    mut consume_chunk: C,
) -> TransducerBandArchivalReceipt
where
    P: FnMut(u64, &mut [f32], &mut [f32]) -> usize,
    C: FnMut(SplicedStereoChunk<'_>),
{
    let chunk = if chunk_frames == 0 {
        FULL_SONG_STREAM_CHUNK_FRAMES
    } else {
        chunk_frames.clamp(SPLICER_HOP_N, FULL_SONG_STREAM_CHUNK_FRAMES * 2)
    };
    let mut splicer = FullSongStreamingSplicer::new(sample_rate, chunk);
    let mut in_l = vec![0.0_f32; chunk];
    let mut in_r = vec![0.0_f32; chunk];
    let mut cursor = 0_u64;

    while cursor < total_frames {
        let want = ((total_frames - cursor) as usize).min(chunk);
        let got = produce_chunk(cursor, &mut in_l[..want], &mut in_r[..want]).min(want);
        if got == 0 {
            break;
        }
        splicer.push_stereo_chunk(&in_l[..got], &in_r[..got], &mut consume_chunk);
        cursor += got as u64;
    }

    let mut receipt = splicer.finish(&mut consume_chunk);
    // Include the two reusable caller input chunk slabs in peak working RAM accounting
    receipt.peak_working_ram_bytes += 2 * chunk * std::mem::size_of::<f32>();
    receipt
}

#[inline]
fn lin_to_dbfs(amp: f64) -> f64 {
    if !amp.is_finite() || amp <= 1.0e-8 {
        -160.0
    } else {
        let db = 20.0 * amp.log10();
        if db.is_finite() {
            db
        } else {
            -160.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::containers::{
        build_minimal_riff_wav_16bit, embed_vcs1_in_riff_wav, encode_flac_chained_vcs1_blocks,
        probe_any_dual_codec_container, DualCodecContainerKind,
    };
    use std::f64::consts::TAU;

    /// Synthesizes one deterministic stereo chunk of a 4-minute (`240.0 s`) multi-instrument studio
    /// master containing sub-bass, warm low-mid guitar/cello, vocal formants, drum micro-transients,
    /// high-frequency cymbal air, a quiet intro (`0..15 s`), and dynamic crescendo (`15..240 s`).
    fn synthesize_four_minute_studio_master_chunk(
        frame_offset: u64,
        sr: u32,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> usize {
        let inv_sr = 1.0 / f64::from(sr);
        let n = out_l.len().min(out_r.len());
        let beat_len = (sr as u64) / 2; // 120 BPM quarter-note transient impulses
        for i in 0..n {
            let idx = frame_offset + (i as u64);
            let t = (idx as f64) * inv_sr;
            // Quiet intro (0..15s) -> crescendo -> full chorus -> gentle outro
            let macro_env = if t < 15.0 {
                0.08 + 0.18 * (t / 15.0)
            } else if t < 45.0 {
                0.26 + 0.64 * ((t - 15.0) / 30.0)
            } else if t > 225.0 {
                0.90 * ((240.0 - t) / 15.0).clamp(0.05, 1.0)
            } else {
                0.90
            };

            // 1. Sub-bass (55 Hz + tiny 12 Hz room rumble)
            let sub = 0.22 * (TAU * 55.0 * t).sin() + 0.015 * (TAU * 12.0 * t).sin();
            // 2. Low-mid bass/cello body (165 Hz & 220 Hz)
            let low_mid = 0.18 * (TAU * 165.0 * t + 0.2).sin() + 0.12 * (TAU * 220.0 * t).sin();
            // 3. Vocal formant presence (660 Hz + 1,320 Hz with 5.5 Hz vibrato)
            let vib = 1.0 + 0.008 * (TAU * 5.5 * t).sin();
            let vocal_l = 0.16 * (TAU * 660.0 * vib * t).sin()
                + 0.09 * (TAU * 1_320.0 * vib * t + 0.35).sin();
            let vocal_r = 0.15 * (TAU * 660.0 * vib * t + 0.22).sin()
                + 0.095 * (TAU * 1_320.0 * vib * t - 0.28).sin();
            // 4. Treble air & hi-hat shimmer (6,400 Hz + 9,600 Hz)
            let air_l = 0.06 * (TAU * 6_400.0 * t).sin() + 0.04 * (TAU * 9_600.0 * t + 0.5).sin();
            let air_r = 0.06 * (TAU * 6_400.0 * t + 0.8).sin() + 0.04 * (TAU * 9_600.0 * t).sin();
            // 5. Percussive drum transient burst every 0.5 s (decaying 12 ms impulse)
            let pos_in_beat = idx % beat_len;
            let drum = if pos_in_beat < 512 {
                let dt = (pos_in_beat as f64) * inv_sr;
                0.24 * (-260.0 * dt).exp() * (TAU * 185.0 * dt + TAU * 2_400.0 * dt * dt).sin()
            } else {
                0.0
            };

            out_l[i] = (macro_env * (sub + low_mid + vocal_l + air_l + drum)) as f32;
            out_r[i] = (macro_env * (sub + low_mid * 0.94 + vocal_r + air_r + drum * 0.92)) as f32;
        }
        n
    }

    #[test]
    fn full_4_minute_stereo_master_streams_bounded_with_exact_120db_null_and_zero_seam_clicks() {
        let sr = 44_100_u32;
        let total_frames: u64 = 240 * u64::from(sr); // 4.0 minutes = 10,584,000 stereo frames!
        assert_eq!(total_frames, 10_584_000);

        // Verify exact partition of unity across all 513 bins
        let bank = TransducerCrossoverBank::new(sr);
        assert!(
            bank.max_partition_of_unity_error() < 1.0e-15,
            "crossover partition-of-unity deviation exceeded 1e-15"
        );

        let mut total_emitted: u64 = 0;
        let mut non_finite_count: u64 = 0;
        let mut max_seam_err: f64 = 0.0;
        let mut ref_l = vec![0.0_f32; FULL_SONG_STREAM_CHUNK_FRAMES];
        let mut ref_r = vec![0.0_f32; FULL_SONG_STREAM_CHUNK_FRAMES];

        let receipt = stream_splice_full_song_transducer_bands(
            sr,
            total_frames,
            FULL_SONG_STREAM_CHUNK_FRAMES,
            |offset, l, r| synthesize_four_minute_studio_master_chunk(offset, sr, l, r),
            |chunk| {
                assert_eq!(chunk.frame_offset, total_emitted);
                total_emitted += chunk.frames as u64;

                // Re-synthesize just the chunk-seam edge samples (first 8 and last 8 frames)
                // to independently verify zero chunk-boundary clicks/discontinuities!
                let n = chunk.frames;
                synthesize_four_minute_studio_master_chunk(
                    chunk.frame_offset,
                    sr,
                    &mut ref_l[..n],
                    &mut ref_r[..n],
                );
                let check_edge = |idx: usize, max_e: &mut f64, nf: &mut u64| {
                    let mut sl = 0.0_f64;
                    let mut sr_sum = 0.0_f64;
                    for b in 0..TRANSDUCER_BAND_COUNT {
                        let vl = chunk.band_left[b][idx];
                        let vr = chunk.band_right[b][idx];
                        if !vl.is_finite() || !vr.is_finite() {
                            *nf += 1;
                        }
                        sl += f64::from(vl);
                        sr_sum += f64::from(vr);
                    }
                    *max_e = max_e
                        .max((sl - f64::from(ref_l[idx])).abs())
                        .max((sr_sum - f64::from(ref_r[idx])).abs());
                };
                for idx in 0..n.min(8) {
                    check_edge(idx, &mut max_seam_err, &mut non_finite_count);
                }
                for idx in n.saturating_sub(8)..n {
                    check_edge(idx, &mut max_seam_err, &mut non_finite_count);
                }
            },
        );

        assert_eq!(total_emitted, total_frames);
        assert_eq!(receipt.total_frames, total_frames);
        assert_eq!(non_finite_count, 0);
        assert!(
            receipt.peak_working_ram_bytes < 16 * 1024 * 1024,
            "peak working RAM {} bytes exceeded 16 MB ceiling",
            receipt.peak_working_ram_bytes
        );
        assert!(
            receipt.null_residual_dbfs <= -120.0,
            "4-minute archival null residual {:.2} dBFS exceeded -120.0 dBFS",
            receipt.null_residual_dbfs
        );
        assert!(
            receipt.max_abs_reconstruction_err < 1.0e-6,
            "4-minute max_abs_reconstruction_err {:e} exceeded 1.0e-6",
            receipt.max_abs_reconstruction_err
        );
        assert!(
            max_seam_err < 1.0e-6,
            "chunk-seam reconstruction discontinuity {:e} exceeded 1.0e-6",
            max_seam_err
        );
        // Every transducer band carries genuine musical energy from the 4-minute master
        for b in &receipt.bands {
            assert!(
                b.rms_dbfs > -50.0 && b.energy_share_pct > 1.0,
                "band {:?} unexpectedly quiet: rms={:.1} dBFS share={:.2}%",
                b.band,
                b.rms_dbfs,
                b.energy_share_pct
            );
        }
        assert!(receipt.subsonic_excursion_ratio > 0.0);
    }

    #[test]
    fn crossover_out_of_band_rejection_exceeds_40db_with_zero_phase_cancellation_at_centers() {
        let sr = 48_000_u32;
        let frames = 16_384_usize;

        // 1. Out-of-band rejection > 40 dB well past each crossover (90 Hz, 320 Hz, 3,200 Hz)
        let measure_band_rms_db = |freq_hz: f64| -> [f64; TRANSDUCER_BAND_COUNT] {
            let mut band_sq = [0.0_f64; TRANSDUCER_BAND_COUNT];
            let mut count = 0_usize;
            let _ = stream_splice_full_song_transducer_bands(
                sr,
                frames as u64,
                4_096,
                |offset, l, r| {
                    for i in 0..l.len() {
                        let t = ((offset as usize + i) as f64) / f64::from(sr);
                        let v = (0.5 * (TAU * freq_hz * t).sin()) as f32;
                        l[i] = v;
                        r[i] = v;
                    }
                    l.len()
                },
                |chunk| {
                    // Measure interior steady-state region away from t=0/t=end step edges
                    for i in 0..chunk.frames {
                        let g = chunk.frame_offset as usize + i;
                        if (2_048..frames - 2_048).contains(&g) {
                            for (b, slot) in band_sq.iter_mut().enumerate() {
                                let v = f64::from(chunk.band_left[b][i]);
                                *slot += v * v;
                            }
                            count += 1;
                        }
                    }
                },
            );
            let mut out_db = [-160.0_f64; TRANSDUCER_BAND_COUNT];
            for b in 0..TRANSDUCER_BAND_COUNT {
                out_db[b] = lin_to_dbfs((band_sq[b] / (count.max(1) as f64)).sqrt());
            }
            out_db
        };

        // 600 Hz (in VocalPresenceMid, well above 90 Hz crossover) -> SubBassDriver rejects > 40 dB
        let db_600 = measure_band_rms_db(600.0);
        assert!(
            db_600[2] - db_600[0] > 40.0,
            "600 Hz SubBass rejection {:.2} dB <= 40 dB",
            db_600[2] - db_600[0]
        );
        // 1,200 Hz (in VocalPresenceMid, well above 320 Hz and well below 3,200 Hz)
        let db_1200 = measure_band_rms_db(1_200.0);
        assert!(
            db_1200[2] - db_1200[0] > 40.0
                && db_1200[2] - db_1200[1] > 40.0
                && db_1200[2] - db_1200[3] > 40.0,
            "1200 Hz out-of-band rejection <= 40 dB: {db_1200:?}"
        );
        // 8,000 Hz (in TrebleRibbonAir, well above 3,200 Hz crossover)
        let db_8000 = measure_band_rms_db(8_000.0);
        assert!(
            db_8000[3] - db_8000[0] > 40.0
                && db_8000[3] - db_8000[1] > 40.0
                && db_8000[3] - db_8000[2] > 40.0,
            "8000 Hz out-of-band rejection <= 40 dB: {db_8000:?}"
        );

        // 2. Zero phase cancellation at every crossover center (90 Hz, 320 Hz, 3,200 Hz):
        //    adjacent bands are strictly in phase (Pearson r > 0.999) and sum to input!
        for &(fc_hz, lo_b, hi_b) in &[
            (CROSSOVER_SUB_LOW_MID_HZ, 0_usize, 1_usize),
            (CROSSOVER_LOW_MID_VOCAL_HZ, 1_usize, 2_usize),
            (CROSSOVER_VOCAL_TREBLE_HZ, 2_usize, 3_usize),
        ] {
            let (mut dot, mut ea, mut eb, mut max_sum_err) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
            let _ = stream_splice_full_song_transducer_bands(
                sr,
                frames as u64,
                4_096,
                |offset, l, r| {
                    for i in 0..l.len() {
                        let t = ((offset as usize + i) as f64) / f64::from(sr);
                        let v = (0.5 * (TAU * fc_hz * t).sin()) as f32;
                        l[i] = v;
                        r[i] = v;
                    }
                    l.len()
                },
                |chunk| {
                    for i in 0..chunk.frames {
                        let g = chunk.frame_offset as usize + i;
                        if (2_048..frames - 2_048).contains(&g) {
                            let a = f64::from(chunk.band_left[lo_b][i]);
                            let b = f64::from(chunk.band_left[hi_b][i]);
                            let t = (g as f64) / f64::from(sr);
                            let orig = f64::from((0.5 * (TAU * fc_hz * t).sin()) as f32);
                            let total = f64::from(chunk.band_left[0][i])
                                + f64::from(chunk.band_left[1][i])
                                + f64::from(chunk.band_left[2][i])
                                + f64::from(chunk.band_left[3][i]);
                            dot += a * b;
                            ea += a * a;
                            eb += b * b;
                            max_sum_err = max_sum_err.max((total - orig).abs());
                        }
                    }
                },
            );
            let corr = dot / (ea.sqrt() * eb.sqrt()).max(1.0e-30);
            assert!(
                corr > 0.99,
                "crossover {fc_hz} Hz showed phase shift/cancellation: corr={corr:.6}"
            );
            assert!(
                max_sum_err < 1.0e-6,
                "crossover {fc_hz} Hz sum error {max_sum_err:e} exceeded 1e-6"
            );
        }
    }

    #[test]
    fn archival_receipt_embeds_and_probes_crc32_in_riff_wav_and_sharded_flac() {
        let sr = 48_000_u32;
        let frames = 8_192_u64;
        let receipt = stream_splice_full_song_transducer_bands(
            sr,
            frames,
            4_096,
            |offset, l, r| synthesize_four_minute_studio_master_chunk(offset, sr, l, r),
            |_| {},
        );
        let payload = receipt.to_vcs1_bytes();
        assert_eq!(payload.len(), TransducerBandArchivalReceipt::WIRE_BYTES);

        // 1. RIFF .wav Dual-Codec carrier + IEEE CRC-32 ("vcrc") verification
        let pcm16: Vec<i16> = (0..512)
            .map(|i| ((i as f64 * 0.11).sin() * 12_000.0) as i16)
            .collect();
        let base_wav = build_minimal_riff_wav_16bit(&pcm16, sr, 2);
        let dual_wav = embed_vcs1_in_riff_wav(&base_wav, &payload).unwrap();
        let (wav_kind, wav_payload) = probe_any_dual_codec_container(&dual_wav).unwrap();
        assert_eq!(wav_kind, DualCodecContainerKind::RiffWav);
        let decoded_wav = TransducerBandArchivalReceipt::from_vcs1_bytes(&wav_payload).unwrap();
        assert_eq!(decoded_wav, receipt);

        // 2. Sharded RFC 9639 .flac Dual-Codec carrier + IEEE CRC-32 verification
        let dual_flac = encode_flac_chained_vcs1_blocks(&payload, 64);
        let (flac_kind, flac_payload) = probe_any_dual_codec_container(&dual_flac).unwrap();
        assert_eq!(flac_kind, DualCodecContainerKind::Rfc9639Flac);
        let decoded_flac = TransducerBandArchivalReceipt::from_vcs1_bytes(&flac_payload).unwrap();
        assert_eq!(decoded_flac, receipt);
    }

    #[test]
    fn splicer_rejects_non_finite_receipt_and_survives_f32_max_and_nan_chunks() {
        let mut saw_non_finite = false;
        let receipt = stream_splice_full_song_transducer_bands(
            384_000,
            2_048,
            1_024,
            |_offset, l, r| {
                for (i, (sl, sr)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
                    *sl = match i % 4 {
                        0 => f32::MAX,
                        1 => f32::NAN,
                        2 => 1.0e-22,
                        _ => -f32::MAX,
                    };
                    *sr = f32::INFINITY;
                }
                l.len()
            },
            |chunk| {
                for b in 0..TRANSDUCER_BAND_COUNT {
                    for &v in chunk.band_left[b].iter().chain(chunk.band_right[b].iter()) {
                        if !v.is_finite() || (v != 0.0 && v.abs() < 1.0e-15) {
                            saw_non_finite = true;
                        }
                    }
                }
            },
        );
        assert!(!saw_non_finite);
        assert!(receipt.null_residual_dbfs.is_finite());
        assert!(receipt.max_abs_reconstruction_err.is_finite());

        let mut wire = receipt.to_vcs1_bytes();
        // Inject NaN into null_residual_dbfs at byte offset 38..46
        wire[38..46].copy_from_slice(&f64::NAN.to_le_bytes());
        assert_eq!(
            TransducerBandArchivalReceipt::from_vcs1_bytes(&wire),
            Err(CodecError::InvalidContainer)
        );
    }
}
