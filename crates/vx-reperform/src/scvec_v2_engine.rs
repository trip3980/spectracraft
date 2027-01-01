// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! WAV-Free `.scvec v2` (`SCV2`) Adaptive Psychoacoustic Spline & Dispersion-Branched Engine
//! Plus Reference-Free `MirrorReceiptV2` Perceptual Quality Gate (`Laws 31–34`).
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`, zero non-test ``unwrap``/``expect``, subnormal-safe
//! across `8 kHz..=384 kHz`, exact integer tick clock `56,448,000 Hz`).

use crate::real_recording_acoustic_guard_and_healer::{
    fft_radix2_inplace, flush_subnormal, AcousticDecayVerdict, Complex64,
    PerceptualAcousticSanityAuditor,
};
use crate::rosetta_v2_contract::{ExcitationRegime, NoiseCouplingLaw, RosettaPriorView};
use std::f64::consts::{LOG2_E, PI, TAU};

/// Exact integer tick clock `56,448,000 Hz = 2 * 28,224,000 Hz`:
/// Divides every studio rate from `8 kHz` (`7,056` ticks) through `44.1 kHz` (`1,280`),
/// `48 kHz` (`1,176`), `88.2 kHz` (`640`), `96 kHz` (`588`), `176.4 kHz` (`320`),
/// `192 kHz` (`294`), `352.8 kHz` (`160`), and `384 kHz` (`147` ticks) into exact integers!
pub const MASTER_TICKS_PER_SEC: u64 = 56_448_000;
/// Maximum `.scvec v2` document duration (`600 s` = `10` minutes at `56.448 MHz`) guarding binary
/// decode and out-gest synthesis against crafted `u64::MAX` OOM headers.
pub const MAX_SCVEC_DURATION_TICKS: u64 = 600 * MASTER_TICKS_PER_SEC;
pub const SCVEC_MAGIC: [u8; 4] = *b"SCV2";
pub const SCVEC_SCHEMA_VERSION: u16 = 2;

pub const NUM_BORE_OR_BODY_MODES: usize = 3;
pub const DEFAULT_SUB_MODE_WINDOWS_HZ: [(f64, f64); NUM_BORE_OR_BODY_MODES] =
    [(430.0, 720.0), (1020.0, 1380.0), (1450.0, 1940.0)];

pub const NUM_VALLEY_BANDS: usize = 5;
pub const DEFAULT_VALLEY_BAND_EDGES_HZ: [(f64, f64); NUM_VALLEY_BANDS] = [
    (2450.0, 4150.0),
    (4500.0, 6250.0),
    (6700.0, 8400.0),
    (8850.0, 10600.0),
    (11000.0, 18800.0),
];

pub const VALLEY_AUDIT_ZONES_HZ: [(f64, f64); 5] = [
    (300.0, 900.0),
    (2600.0, 3900.0),
    (4800.0, 6000.0),
    (7000.0, 8100.0),
    (9200.0, 10300.0),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorKind {
    Smooth = 0,
    Corner = 1,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScvecAnchor {
    pub tick: u64,
    pub val: f32,
    pub slope_in: f32,
    pub slope_out: f32,
    pub kind: AnchorKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScvecCurve {
    pub anchors: Vec<ScvecAnchor>,
}

impl ScvecCurve {
    /// Evaluates the M. Steffen (1990) monotone piecewise cubic Hermite / Bezier spline at `tick`.
    pub fn eval_at_tick(&self, tick: u64) -> f64 {
        if self.anchors.is_empty() {
            return 0.0;
        }
        let fin32 = |v: f32| if v.is_finite() { f64::from(v) } else { 0.0 };
        if tick <= self.anchors[0].tick {
            return fin32(self.anchors[0].val);
        }
        let last = self.anchors.len() - 1;
        if tick >= self.anchors[last].tick {
            return fin32(self.anchors[last].val);
        }
        let mut lo = 0_usize;
        let mut hi = last;
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.anchors[mid].tick <= tick {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let a0 = self.anchors[lo];
        let a1 = self.anchors[hi];
        let dt_ticks = (a1.tick.saturating_sub(a0.tick)).max(1) as f64;
        let dt_sec = dt_ticks / (MASTER_TICKS_PER_SEC as f64);
        let u = (((tick.saturating_sub(a0.tick)) as f64) / dt_ticks).clamp(0.0, 1.0);
        let p0 = fin32(a0.val);
        let p1 = p0 + (dt_sec / 3.0) * fin32(a0.slope_out);
        let p3 = fin32(a1.val);
        let p2 = p3 - (dt_sec / 3.0) * fin32(a1.slope_in);
        let om = 1.0 - u;
        let res =
            om * om * om * p0 + 3.0 * om * om * u * p1 + 3.0 * om * u * u * p2 + u * u * u * p3;
        if res.is_finite() {
            res
        } else {
            0.0
        }
    }

    /// Non-destructively transposes or offsets anchors inside `[tick_start..=tick_end]` in microseconds.
    pub fn offset_anchors_in_span(
        &mut self,
        tick_start: u64,
        tick_end: u64,
        delta_val: f32,
    ) -> usize {
        if !delta_val.is_finite() || tick_start > tick_end {
            return 0;
        }
        let mut edited = 0_usize;
        for anchor in &mut self.anchors {
            if (tick_start..=tick_end).contains(&anchor.tick) {
                let base = if anchor.val.is_finite() {
                    f64::from(anchor.val)
                } else {
                    0.0
                };
                let next =
                    (base + f64::from(delta_val)).clamp(f64::from(f32::MIN), f64::from(f32::MAX));
                anchor.val = next as f32;
                edited += 1;
            }
        }
        edited
    }
}

/// Compact onset micro-transient atom (`0.5–25 ms`) preserving sharp `"tuh"` flute tongue taps,
/// guitar pick snaps, and felt piano hammer strikes alongside the `46.4 ms` Blackman-Harris sustain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScvecTransientAtom {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub center_hz: f32,
    pub bandwidth_q: f32,
    pub peak_amp: f32,
}

/// Embedded reference-free perceptual contract (`112` bytes on disk) verifying any cold `.scvec v2`
/// render without requiring an external uncompressed WAV file (`Law 34`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MirrorReceiptV2 {
    pub source_sample_rate: u32,
    pub duration_ticks: u64,
    pub integrated_rms_dbfs: f32,
    pub vibrato_std_cents: f32,
    pub h3_mod_3_9hz_db: f32,
    pub harm_h2_h4_db: f32,
    pub valley_median_psd_db: [f32; 5],
    pub release_tail_hf_ratio: f32,
    pub note_spans_ticks: [(u64, u64); 2],
}

/// Unified Rosetta-aware perceptual verdict across both impulsive free-decay and continuous sustained regimes.
#[derive(Debug, Clone, PartialEq)]
pub enum RosettaMirrorVerdict {
    RejectedNonFiniteOrEmpty,
    RejectedFreeDecayGate(AcousticDecayVerdict),
    RejectedIntegratedLoudnessDrift {
        rendered_dbfs: f64,
        receipt_dbfs: f64,
    },
    RejectedOceanSurfValleyHissExcess {
        max_excess_db: f64,
        valley_excesses_db: [f64; 5],
    },
    RejectedReleaseTailHfSqueal {
        rendered_hf_share: f64,
        receipt_hf_share: f64,
    },
    RejectedCollapsedVibratoModulation {
        rendered_h3_mod_db: f64,
        receipt_h3_mod_db: f64,
    },
    PassedCleanPerceptualParity {
        rms_err_db: f64,
        max_valley_excess_db: f64,
        release_hf_share: f64,
    },
}

/// Complete WAV-free `.scvec v2` vector audio document (`0` raw PCM samples).
#[derive(Debug, Clone, PartialEq)]
pub struct ScvecDocumentV2 {
    pub receipt: MirrorReceiptV2,
    pub f0_cents: ScvecCurve,
    pub harm_db: Vec<ScvecCurve>,
    pub sub_mode_freq_hz: Vec<ScvecCurve>,
    pub sub_mode_db: Vec<ScvecCurve>,
    pub valley_noise_db: Vec<ScvecCurve>,
    pub transient_atoms: Vec<ScvecTransientAtom>,
}

fn push_varint_u64(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(((v as u8) & 0x7F) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn read_varint_u64(bytes: &[u8], pos: &mut usize) -> Result<u64, &'static str> {
    let mut result = 0_u64;
    let mut shift = 0_u32;
    loop {
        if *pos >= bytes.len() {
            return Err("EOF in SCV2 varint");
        }
        let b = bytes[*pos];
        *pos += 1;
        if shift >= 64 || (shift == 63 && b > 1) {
            return Err("SCV2 varint overflow");
        }
        result |= u64::from(b & 0x7F) << shift;
        if (b & 0x80) == 0 {
            return Ok(result);
        }
        shift += 7;
    }
}

fn read_f32_le(bytes: &[u8], pos: &mut usize) -> Result<f32, &'static str> {
    if *pos + 4 > bytes.len() {
        return Err("EOF reading SCV2 f32");
    }
    let v = f32::from_le_bytes([
        bytes[*pos],
        bytes[*pos + 1],
        bytes[*pos + 2],
        bytes[*pos + 3],
    ]);
    *pos += 4;
    if !v.is_finite() {
        return Err("non-finite f32 in SCV2 stream");
    }
    Ok(v)
}

fn read_u64_le(bytes: &[u8], pos: &mut usize) -> Result<u64, &'static str> {
    if *pos + 8 > bytes.len() {
        return Err("EOF reading SCV2 u64");
    }
    let v = u64::from_le_bytes([
        bytes[*pos],
        bytes[*pos + 1],
        bytes[*pos + 2],
        bytes[*pos + 3],
        bytes[*pos + 4],
        bytes[*pos + 5],
        bytes[*pos + 6],
        bytes[*pos + 7],
    ]);
    *pos += 8;
    Ok(v)
}

impl ScvecDocumentV2 {
    pub fn total_anchors(&self) -> usize {
        self.f0_cents.anchors.len()
            + self.harm_db.iter().map(|c| c.anchors.len()).sum::<usize>()
            + self
                .sub_mode_freq_hz
                .iter()
                .map(|c| c.anchors.len())
                .sum::<usize>()
            + self
                .sub_mode_db
                .iter()
                .map(|c| c.anchors.len())
                .sum::<usize>()
            + self
                .valley_noise_db
                .iter()
                .map(|c| c.anchors.len())
                .sum::<usize>()
    }

    pub fn encode_binary(&self) -> Vec<u8> {
        let fin_f32 = |v: f32| -> f32 {
            if v.is_finite() {
                v
            } else {
                0.0
            }
        };
        let mut out = Vec::with_capacity(24_576);
        out.extend_from_slice(&SCVEC_MAGIC);
        out.extend_from_slice(&SCVEC_SCHEMA_VERSION.to_le_bytes());
        out.extend_from_slice(&self.receipt.source_sample_rate.to_le_bytes());
        out.extend_from_slice(&self.receipt.duration_ticks.to_le_bytes());
        out.extend_from_slice(&fin_f32(self.receipt.integrated_rms_dbfs).to_le_bytes());
        out.extend_from_slice(&fin_f32(self.receipt.vibrato_std_cents).to_le_bytes());
        out.extend_from_slice(&fin_f32(self.receipt.h3_mod_3_9hz_db).to_le_bytes());
        out.extend_from_slice(&fin_f32(self.receipt.harm_h2_h4_db).to_le_bytes());
        for &v in &self.receipt.valley_median_psd_db {
            out.extend_from_slice(&fin_f32(v).to_le_bytes());
        }
        out.extend_from_slice(&fin_f32(self.receipt.release_tail_hf_ratio).to_le_bytes());
        for &(s, e) in &self.receipt.note_spans_ticks {
            out.extend_from_slice(&s.to_le_bytes());
            out.extend_from_slice(&e.to_le_bytes());
        }

        let encode_curve = |buf: &mut Vec<u8>, c: &ScvecCurve| {
            let mut sorted: Vec<ScvecAnchor> = c.anchors.iter().copied().take(65_536).collect();
            sorted.sort_by_key(|a| a.tick);
            sorted.dedup_by_key(|a| a.tick);
            let count = sorted.len();
            push_varint_u64(buf, count as u64);
            let mut prev_tick = 0_u64;
            for a in &sorted {
                let dt = a.tick.saturating_sub(prev_tick);
                prev_tick = a.tick;
                push_varint_u64(buf, dt);
                buf.push(a.kind as u8);
                buf.extend_from_slice(&fin_f32(a.val).to_le_bytes());
                buf.extend_from_slice(&fin_f32(a.slope_in).to_le_bytes());
                if a.kind == AnchorKind::Corner {
                    buf.extend_from_slice(&fin_f32(a.slope_out).to_le_bytes());
                }
            }
        };

        let n_harm = self.harm_db.len().min(255);
        let n_sub = self
            .sub_mode_freq_hz
            .len()
            .min(self.sub_mode_db.len())
            .min(255);
        let n_val = self.valley_noise_db.len().min(255);
        let n_atoms = self.transient_atoms.len().min(4096);
        out.push(n_harm as u8);
        out.push(n_sub as u8);
        out.push(n_val as u8);
        push_varint_u64(&mut out, n_atoms as u64);

        encode_curve(&mut out, &self.f0_cents);
        for c in self.harm_db.iter().take(n_harm) {
            encode_curve(&mut out, c);
        }
        for c in self.sub_mode_freq_hz.iter().take(n_sub) {
            encode_curve(&mut out, c);
        }
        for c in self.sub_mode_db.iter().take(n_sub) {
            encode_curve(&mut out, c);
        }
        for c in self.valley_noise_db.iter().take(n_val) {
            encode_curve(&mut out, c);
        }
        for atom in self.transient_atoms.iter().take(n_atoms) {
            push_varint_u64(&mut out, atom.start_tick);
            push_varint_u64(&mut out, atom.duration_ticks);
            out.extend_from_slice(&fin_f32(atom.center_hz).to_le_bytes());
            out.extend_from_slice(&fin_f32(atom.bandwidth_q).to_le_bytes());
            out.extend_from_slice(&fin_f32(atom.peak_amp).to_le_bytes());
        }
        out
    }

    pub fn decode_binary(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() < 90 || bytes[0..4] != SCVEC_MAGIC {
            return Err("invalid SCV2 magic or truncated header");
        }
        let ver = u16::from_le_bytes([bytes[4], bytes[5]]);
        if ver != SCVEC_SCHEMA_VERSION {
            return Err("unsupported SCV2 schema version");
        }
        let mut pos = 6_usize;
        if pos + 4 > bytes.len() {
            return Err("EOF reading sample rate");
        }
        let source_sample_rate =
            u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]);
        pos += 4;
        let duration_ticks = read_u64_le(bytes, &mut pos)?;
        if duration_ticks > MAX_SCVEC_DURATION_TICKS {
            return Err("SCV2 duration_ticks exceeds 600s safety ceiling");
        }
        let integrated_rms_dbfs = read_f32_le(bytes, &mut pos)?;
        let vibrato_std_cents = read_f32_le(bytes, &mut pos)?;
        let h3_mod_3_9hz_db = read_f32_le(bytes, &mut pos)?;
        let harm_h2_h4_db = read_f32_le(bytes, &mut pos)?;
        let mut valley_median_psd_db = [0.0_f32; 5];
        for slot in &mut valley_median_psd_db {
            *slot = read_f32_le(bytes, &mut pos)?;
        }
        let release_tail_hf_ratio = read_f32_le(bytes, &mut pos)?;
        let mut note_spans_ticks = [(0_u64, 0_u64); 2];
        for slot in &mut note_spans_ticks {
            let s = read_u64_le(bytes, &mut pos)?;
            let e = read_u64_le(bytes, &mut pos)?;
            *slot = (s, e);
        }
        if pos + 3 > bytes.len() {
            return Err("EOF reading curve counts");
        }
        let n_harm = bytes[pos] as usize;
        let n_sub = bytes[pos + 1] as usize;
        let n_val = bytes[pos + 2] as usize;
        pos += 3;
        let raw_n_atoms = read_varint_u64(bytes, &mut pos)?;
        if raw_n_atoms > 4096 {
            return Err("SCV2 transient atom count exceeds safety cap");
        }
        let n_atoms = raw_n_atoms as usize;

        let decode_curve = |pos: &mut usize| -> Result<ScvecCurve, &'static str> {
            let raw_count = read_varint_u64(bytes, pos)?;
            if raw_count > 65_536 {
                return Err("SCV2 curve anchor count exceeds safety cap");
            }
            let count = raw_count as usize;
            let max_possible = bytes.len().saturating_sub(*pos) / 10;
            if count > max_possible {
                return Err("truncated SCV2 curve anchor stream");
            }
            let mut anchors = Vec::with_capacity(count);
            let mut tick = 0_u64;
            for idx in 0..count {
                let dt = read_varint_u64(bytes, pos)?;
                if idx > 0 && dt == 0 {
                    return Err("duplicate anchor tick in SCV2 curve");
                }
                tick = tick.checked_add(dt).ok_or("anchor tick overflow")?;
                if *pos >= bytes.len() {
                    return Err("EOF reading AnchorKind");
                }
                let kind = match bytes[*pos] {
                    0 => AnchorKind::Smooth,
                    1 => AnchorKind::Corner,
                    _ => return Err("invalid AnchorKind byte"),
                };
                *pos += 1;
                let val = read_f32_le(bytes, pos)?;
                let slope_in = read_f32_le(bytes, pos)?;
                let slope_out = if kind == AnchorKind::Corner {
                    read_f32_le(bytes, pos)?
                } else {
                    slope_in
                };
                anchors.push(ScvecAnchor {
                    tick,
                    val,
                    slope_in,
                    slope_out,
                    kind,
                });
            }
            Ok(ScvecCurve { anchors })
        };

        let f0_cents = decode_curve(&mut pos)?;
        let mut harm_db = Vec::with_capacity(n_harm);
        for _ in 0..n_harm {
            harm_db.push(decode_curve(&mut pos)?);
        }
        let mut sub_mode_freq_hz = Vec::with_capacity(n_sub);
        for _ in 0..n_sub {
            sub_mode_freq_hz.push(decode_curve(&mut pos)?);
        }
        let mut sub_mode_db = Vec::with_capacity(n_sub);
        for _ in 0..n_sub {
            sub_mode_db.push(decode_curve(&mut pos)?);
        }
        let mut valley_noise_db = Vec::with_capacity(n_val);
        for _ in 0..n_val {
            valley_noise_db.push(decode_curve(&mut pos)?);
        }
        let max_possible_atoms = bytes.len().saturating_sub(pos) / 14;
        if n_atoms > max_possible_atoms {
            return Err("truncated SCV2 transient atom stream");
        }
        let mut transient_atoms = Vec::with_capacity(n_atoms);
        for _ in 0..n_atoms {
            let start_tick = read_varint_u64(bytes, &mut pos)?;
            let duration_ticks = read_varint_u64(bytes, &mut pos)?;
            let center_hz = read_f32_le(bytes, &mut pos)?;
            let bandwidth_q = read_f32_le(bytes, &mut pos)?;
            let peak_amp = read_f32_le(bytes, &mut pos)?;
            transient_atoms.push(ScvecTransientAtom {
                start_tick,
                duration_ticks,
                center_hz,
                bandwidth_q,
                peak_amp,
            });
        }
        if pos != bytes.len() {
            return Err("trailing bytes in SCV2 stream");
        }

        Ok(Self {
            receipt: MirrorReceiptV2 {
                source_sample_rate,
                duration_ticks,
                integrated_rms_dbfs,
                vibrato_std_cents,
                h3_mod_3_9hz_db,
                harm_h2_h4_db,
                valley_median_psd_db,
                release_tail_hf_ratio,
                note_spans_ticks,
            },
            f0_cents,
            harm_db,
            sub_mode_freq_hz,
            sub_mode_db,
            valley_noise_db,
            transient_atoms,
        })
    }
}

mod codec_and_dsp;
mod rosetta_outgest;
pub use self::codec_and_dsp::{
    amp_to_db, bilateral_denoise_1d, build_steffen_scvec_curve, cents_to_hz, db_to_amp,
    fit_adaptive_scvec_curve, hz_to_cents, measure_h3_vibrato_mod_db,
    measure_release_tail_hf_ratio, measure_valley_median_psds_db, median_in_place,
    parseval_invariant_bin_psd_v2_per_hz, scale_invariant_window_size,
};
use self::codec_and_dsp::{next_splitmix_gaussian, SteepValleyFilter, SubnormalSafeBiquad};
pub use self::rosetta_outgest::{audit_outgest_with_rosetta_receipt, outgest_with_rosetta_prior};

/// Rosetta-driven `.scvec v2` ingest (`Laws 31–33`):
/// - Tracks `f0` and dispersed/harmonic partials `f_k = r_k(B) * f0` continuously down to `-96 dBFS`.
/// - Extracts sub-fundamental/passive bore or body modes + `46.4 ms` 4-term Blackman-Harris (`-92 dB`)
///   unbiased `* LOG2_E` median valley whisper according to `prior.acoustic_contract()`.
/// - Extracts dedicated `onset_transient_window_ms` corner attack micro-transient atoms so pick
///   snaps, hammer strikes, and flutist `"tuh"` tongue clicks retain crisp sub-15ms articulation.
pub fn ingest_with_rosetta_prior(
    samples: &[f64],
    sample_rate: u32,
    prior: &RosettaPriorView<'_>,
) -> ScvecDocumentV2 {
    let sr = sample_rate.clamp(8_000, 384_000);
    let fs = f64::from(sr);
    let contract = prior.acoustic_contract();
    let ratios = prior.partial_frequency_ratios(9);
    let n_harm = ratios.len();

    let win_fast = ((0.0232 * fs).round() as usize)
        .next_power_of_two()
        .clamp(256, 8192);
    let win_deep = (win_fast * 2).clamp(512, 16_384);
    let hop = (win_fast / 8).max(32);
    let bin_fast = fs / (win_fast as f64);
    let bin_deep = fs / (win_deep as f64);
    let ticks_per_sample = (MASTER_TICKS_PER_SEC / u64::from(sr)).max(1);

    if samples.is_empty() {
        return ScvecDocumentV2 {
            receipt: MirrorReceiptV2 {
                source_sample_rate: sr,
                duration_ticks: 0,
                integrated_rms_dbfs: -120.0,
                vibrato_std_cents: 0.0,
                h3_mod_3_9hz_db: 0.0,
                harm_h2_h4_db: -120.0,
                valley_median_psd_db: [-120.0; 5],
                release_tail_hf_ratio: 0.0,
                note_spans_ticks: [(0, 0); 2],
            },
            f0_cents: ScvecCurve {
                anchors: Vec::new(),
            },
            harm_db: Vec::new(),
            sub_mode_freq_hz: Vec::new(),
            sub_mode_db: Vec::new(),
            valley_noise_db: Vec::new(),
            transient_atoms: Vec::new(),
        };
    }

    let mut hann_fast = vec![0.0_f64; win_fast];
    for (i, slot) in hann_fast.iter_mut().enumerate() {
        *slot = 0.5 * (1.0 - (TAU * (i as f64) / (win_fast as f64)).cos());
    }
    let coherent_fast: f64 = hann_fast.iter().sum::<f64>().max(1.0);
    let power_fast: f64 = hann_fast.iter().map(|w| w * w).sum::<f64>().max(1.0e-12);

    let mut bh_deep = vec![0.0_f64; win_deep];
    for (i, slot) in bh_deep.iter_mut().enumerate() {
        let ph = TAU * (i as f64) / (win_deep as f64);
        *slot =
            0.35875 - 0.48829 * ph.cos() + 0.14128 * (2.0 * ph).cos() - 0.01168 * (3.0 * ph).cos();
    }
    let power_deep: f64 = bh_deep.iter().map(|w| w * w).sum::<f64>().max(1.0e-12);

    let nyq_cap = 0.45 * fs;
    let raw_f0_lo = if prior.f0_range_hz.0.is_finite() {
        prior.f0_range_hz.0 * 0.80
    } else {
        25.0
    };
    let f0_min = raw_f0_lo.clamp(25.0, (nyq_cap - 20.0).max(25.0));
    let raw_f0_hi = if prior.f0_range_hz.1.is_finite() {
        prior.f0_range_hz.1 * 1.20
    } else {
        nyq_cap
    };
    let f0_max = raw_f0_hi.clamp(f0_min + 20.0, nyq_cap.max(f0_min + 20.0));

    let num_hops = samples.len().div_ceil(hop);
    let mut ticks = Vec::with_capacity(num_hops);
    let mut strong_pitch = vec![false; num_hops];
    let mut audible_tail = vec![false; num_hops];
    let mut hop_rms = vec![0.0_f64; num_hops];
    let mut raw_f0_hz = vec![0.5 * (f0_min + f0_max); num_hops];

    let mut fast_buf = vec![Complex64::default(); win_fast];
    for h_idx in 0..num_hops {
        let center = (h_idx * hop).min(samples.len() - 1);
        ticks.push((center as u64) * ticks_per_sample);
        let mut frame_sq = 0.0_f64;
        for i in 0..win_fast {
            let s_idx = (center + i).saturating_sub(win_fast / 2);
            let x = if center + i >= win_fast / 2
                && s_idx < samples.len()
                && samples[s_idx].is_finite()
            {
                samples[s_idx].clamp(-1.0e6, 1.0e6)
            } else {
                0.0
            };
            frame_sq += x * x * hann_fast[i];
            fast_buf[i] = Complex64::new(x * hann_fast[i], 0.0);
        }
        let rms = (frame_sq / coherent_fast).sqrt();
        hop_rms[h_idx] = rms;
        let _ = fft_radix2_inplace(&mut fast_buf, false);

        let k_lo = ((f0_min / bin_fast).floor() as usize).max(2);
        let k_hi = ((f0_max / bin_fast).ceil() as usize).min(win_fast / 2 - 3);
        let mut best_k = k_lo;
        let mut best_mag = 0.0_f64;
        if k_hi >= k_lo {
            for (k, c) in fast_buf.iter().enumerate().take(k_hi + 1).skip(k_lo) {
                let m = c.norm();
                if m > best_mag {
                    best_mag = m;
                    best_k = k;
                }
            }
        }
        let h1_est = 2.0 * best_mag / coherent_fast;
        audible_tail[h_idx] = rms > 0.0006 && h1_est > 0.0004;
        strong_pitch[h_idx] = rms > 0.012 && h1_est > 0.018;
        if strong_pitch[h_idx] && best_k >= 1 && best_k + 1 < win_fast / 2 {
            let ml = fast_buf[best_k - 1].norm();
            let mc = fast_buf[best_k].norm().max(1.0e-15);
            let mr = fast_buf[best_k + 1].norm();
            let delta = if mr >= ml {
                let a = mr / mc;
                ((2.0 * a - 1.0) / (a + 1.0)).clamp(0.0, 0.5)
            } else {
                let a = ml / mc;
                (-((2.0 * a - 1.0) / (a + 1.0))).clamp(-0.5, 0.0)
            };
            raw_f0_hz[h_idx] = ((best_k as f64) + delta) * bin_fast;
        }
    }

    // Nearest-strong-frame hold so pre-attack tails inherit the opening note pitch cleanly.
    let mut last_f = raw_f0_hz
        .iter()
        .zip(strong_pitch.iter())
        .find_map(|(&f, &s)| if s { Some(f) } else { None })
        .unwrap_or(440.0);
    for i in 0..num_hops {
        if strong_pitch[i] {
            last_f = raw_f0_hz[i];
        } else {
            raw_f0_hz[i] = last_f;
        }
    }
    let mut next_f = last_f;
    for i in (0..num_hops).rev() {
        if strong_pitch[i] {
            next_f = raw_f0_hz[i];
        } else if let Some(dist_fwd) = strong_pitch[i..].iter().position(|&b| b) {
            let dist_bwd = strong_pitch[..i]
                .iter()
                .rposition(|&b| b)
                .map_or(usize::MAX, |p| i - p);
            if dist_fwd < dist_bwd {
                raw_f0_hz[i] = next_f;
            }
        }
    }

    let emit_valley_noise = !matches!(
        contract.noise_law,
        NoiseCouplingLaw::SilentSustainOnsetContactOnly | NoiseCouplingLaw::ZeroSustainTurbulence
    );
    let raw_release_clamp_db = match contract.noise_law {
        NoiseCouplingLaw::CycleLockedAeroVelocity {
            release_clamp_below_h1_db,
            ..
        }
        | NoiseCouplingLaw::HelmholtzCornerStickSlip {
            release_clamp_below_h1_db,
            ..
        } => release_clamp_below_h1_db,
        _ => 36.0,
    };
    let release_clamp_db = if raw_release_clamp_db.is_finite() {
        raw_release_clamp_db.clamp(0.0, 96.0)
    } else {
        36.0
    };

    let mut f0_cents = Vec::with_capacity(num_hops);
    let mut harm_db = Vec::with_capacity(num_hops);
    let mut sub_hz = Vec::with_capacity(num_hops);
    let mut sub_db = Vec::with_capacity(num_hops);
    let mut val_db = Vec::with_capacity(num_hops);
    let mut deep_buf = vec![Complex64::default(); win_deep];
    let mut last_sub_hz = [570.0_f64, 1225.0_f64, 1600.0_f64];

    for h_idx in 0..num_hops {
        let center = (h_idx * hop).min(samples.len() - 1);
        let f0 = raw_f0_hz[h_idx];
        f0_cents.push(hz_to_cents(f0));

        for i in 0..win_fast {
            let s_idx = (center + i).saturating_sub(win_fast / 2);
            let x = if center + i >= win_fast / 2
                && s_idx < samples.len()
                && samples[s_idx].is_finite()
            {
                samples[s_idx].clamp(-1.0e6, 1.0e6)
            } else {
                0.0
            };
            fast_buf[i] = Complex64::new(x * hann_fast[i], 0.0);
        }
        let _ = fft_radix2_inplace(&mut fast_buf, false);

        let mut h_dbs = vec![-120.0_f64; n_harm];
        if audible_tail[h_idx] {
            for (h, &ratio) in ratios.iter().enumerate() {
                let tf = f0 * ratio;
                if tf >= 0.485 * fs {
                    continue;
                }
                let ck = (tf / bin_fast).round() as usize;
                let slo = ck.saturating_sub(2).max(2);
                let shi = (ck + 2).min(win_fast / 2 - 3);
                if shi < slo {
                    continue;
                }
                let mut pk = ck.clamp(slo, shi);
                let mut pm = 0.0_f64;
                for (k, c) in fast_buf.iter().enumerate().take(shi + 1).skip(slo) {
                    let m = c.norm();
                    if m > pm {
                        pm = m;
                        pk = k;
                    }
                }
                let mut lobe_sq = 0.0_f64;
                for c in fast_buf
                    .iter()
                    .take((pk + 2).min(win_fast / 2 - 1) + 1)
                    .skip(pk.saturating_sub(2))
                {
                    lobe_sq += c.norm_sq();
                }
                let amp = ((4.0 * lobe_sq) / ((win_fast as f64) * power_fast)).sqrt();
                h_dbs[h] = amp_to_db(amp);
            }
        }

        for i in 0..win_deep {
            let s_idx = (center + i).saturating_sub(win_deep / 2);
            let x = if center + i >= win_deep / 2
                && s_idx < samples.len()
                && samples[s_idx].is_finite()
            {
                samples[s_idx].clamp(-1.0e6, 1.0e6)
            } else {
                0.0
            };
            deep_buf[i] = Complex64::new(x * bh_deep[i], 0.0);
        }
        let _ = fft_radix2_inplace(&mut deep_buf, false);

        let mut b_hz = last_sub_hz;
        let mut b_db = [-120.0_f64; NUM_BORE_OR_BODY_MODES];
        if audible_tail[h_idx] && emit_valley_noise {
            for b in 0..NUM_BORE_OR_BODY_MODES {
                let (flo, fhi) = DEFAULT_SUB_MODE_WINDOWS_HZ[b];
                if fhi >= 0.85 * f0 || flo >= 0.45 * fs {
                    continue;
                }
                let klo = ((flo / bin_deep).ceil() as usize).max(3);
                let khi = ((fhi / bin_deep).floor() as usize).min(win_deep / 2 - 4);
                if khi < klo {
                    continue;
                }
                let mut pk = klo;
                let mut pm = 0.0_f64;
                for (k, c) in deep_buf.iter().enumerate().take(khi + 1).skip(klo) {
                    let m = c.norm();
                    if m > pm {
                        pm = m;
                        pk = k;
                    }
                }
                if strong_pitch[h_idx] {
                    b_hz[b] = (pk as f64) * bin_deep;
                    last_sub_hz[b] = b_hz[b];
                }
                let mut lobe_sq = 0.0_f64;
                for c in deep_buf
                    .iter()
                    .take((pk + 3).min(win_deep / 2 - 1) + 1)
                    .skip(pk.saturating_sub(3))
                {
                    lobe_sq += c.norm_sq();
                }
                let pipe_rms = ((2.0 * lobe_sq) / ((win_deep as f64) * power_deep)).sqrt();
                let h0_pipe = h_dbs.first().copied().unwrap_or(-120.0);
                b_db[b] = amp_to_db(pipe_rms).min(h0_pipe - 18.0);
            }
        }

        let mut j_db = [-120.0_f64; NUM_VALLEY_BANDS];
        if audible_tail[h_idx] && emit_valley_noise {
            let notch_bins = (250.0 / bin_deep).ceil() as usize;
            let mut harm_mask = vec![false; win_deep / 2];
            for &ratio in &ratios {
                if !ratio.is_finite() || ratio <= 0.0 {
                    continue;
                }
                let hf = f0 * ratio;
                if !hf.is_finite() || hf >= 0.49 * fs {
                    continue;
                }
                let ck = (hf / bin_deep).round() as usize;
                for slot in harm_mask
                    .iter_mut()
                    .take((ck + notch_bins).min(win_deep / 2 - 1) + 1)
                    .skip(ck.saturating_sub(notch_bins))
                {
                    *slot = true;
                }
            }
            let mut bin_psds = Vec::with_capacity(512);
            for (j_idx, &(flo, fhi)) in DEFAULT_VALLEY_BAND_EDGES_HZ.iter().enumerate() {
                if flo >= 0.44 * fs {
                    continue;
                }
                let klo = ((flo / bin_deep).ceil() as usize).max(2);
                let khi = ((fhi.min(0.46 * fs) / bin_deep).floor() as usize).min(win_deep / 2 - 2);
                if khi <= klo {
                    continue;
                }
                bin_psds.clear();
                for k in klo..=khi {
                    if !harm_mask[k] {
                        let bin_rms_sq =
                            (2.0 * deep_buf[k].norm_sq()) / ((win_deep as f64) * power_deep);
                        bin_psds.push(bin_rms_sq);
                    }
                }
                if bin_psds.len() >= 4 {
                    let med_bin_var = median_in_place(&mut bin_psds);
                    let total_band_bins = ((fhi.min(0.46 * fs) - flo) / bin_deep).max(1.0);
                    let true_band_rms = (med_bin_var * LOG2_E * total_band_bins).sqrt();
                    let raw_jet_db = amp_to_db(true_band_rms);
                    let h0_jet = h_dbs.first().copied().unwrap_or(-120.0);
                    j_db[j_idx] = if h0_jet < -22.0 {
                        raw_jet_db.min(h0_jet - release_clamp_db)
                    } else {
                        raw_jet_db.min(h0_jet - 18.0)
                    };
                }
            }
        }

        harm_db.push(h_dbs);
        sub_hz.push(b_hz);
        sub_db.push(b_db);
        val_db.push(j_db);
    }

    // Detect note spans & extract compact onset micro-transient atoms (`onset_transient_window_ms`)
    let mut note_spans = Vec::new();
    let mut idx = 0_usize;
    while idx < strong_pitch.len() {
        if strong_pitch[idx] {
            let s = idx;
            while idx < strong_pitch.len() && strong_pitch[idx] {
                idx += 1;
            }
            if idx - s >= 6 {
                note_spans.push((s, idx - 1));
            }
        } else {
            idx += 1;
        }
    }

    let safe_onset_ms = if contract.onset_transient_window_ms.is_finite() {
        contract.onset_transient_window_ms.clamp(0.5, 50.0)
    } else {
        12.0
    };
    let transient_samples = ((safe_onset_ms * 0.001 * fs).round() as usize).clamp(16, 2048);
    let mut transient_atoms = Vec::new();
    for &(s_hop, _) in note_spans.iter().take(16) {
        let s_frame = (s_hop * hop).saturating_sub(transient_samples / 3);
        let e_frame = (s_frame + transient_samples).min(samples.len());
        if e_frame > s_frame + 16 {
            let slice = &samples[s_frame..e_frame];
            let (cent, up_ratio) = PerceptualAcousticSanityAuditor::frame_centroid_and_upper_ratio(
                slice,
                fs,
                1.8 * raw_f0_hz[s_hop],
            );
            let burst_rms = (slice
                .iter()
                .map(|&x| if x.is_finite() { x * x } else { 0.0 })
                .sum::<f64>()
                / (slice.len() as f64))
                .sqrt();
            let transient_amp = (burst_rms * up_ratio.sqrt() * 0.35) as f32;
            if transient_amp.is_finite() && transient_amp > 1.0e-4 && cent.is_finite() {
                transient_atoms.push(ScvecTransientAtom {
                    start_tick: (s_frame as u64) * ticks_per_sample,
                    duration_ticks: ((e_frame - s_frame) as u64) * ticks_per_sample,
                    center_hz: cent.clamp(600.0, 0.42 * fs) as f32,
                    bandwidth_q: 2.4,
                    peak_amp: transient_amp,
                });
            }
        }
    }

    let (n1_center_sample, n1_span_samples, release_sample) =
        if let Some(&(s0, e0)) = note_spans.first() {
            let mid_sample = ((s0 + e0) / 2) * hop;
            let last_end = note_spans.last().map(|&(_, e)| e * hop).unwrap_or(e0 * hop);
            (Some(mid_sample), (s0 * hop, e0 * hop), last_end)
        } else {
            (None, (0, samples.len()), samples.len().saturating_sub(4096))
        };

    let mut n1_p = Vec::new();
    if let Some(&(s0, e0)) = note_spans.first() {
        let pad = ((e0 - s0) / 6).min(69);
        for &c in f0_cents.iter().take(e0.saturating_sub(pad)).skip(s0 + pad) {
            n1_p.push(c);
        }
    }
    let pm = if n1_p.is_empty() {
        let valid_cents: Vec<f64> = f0_cents
            .iter()
            .copied()
            .filter(|c| c.is_finite() && *c > 0.0)
            .collect();
        if !valid_cents.is_empty() {
            valid_cents.iter().sum::<f64>() / (valid_cents.len() as f64)
        } else {
            hz_to_cents(0.5 * (f0_min + f0_max))
        }
    } else {
        n1_p.iter().sum::<f64>() / (n1_p.len() as f64)
    };
    let vib_std = if n1_p.is_empty() {
        0.0
    } else {
        (n1_p.iter().map(|x| (x - pm) * (x - pm)).sum::<f64>() / (n1_p.len() as f64)).sqrt()
    };

    let src_rms = (samples
        .iter()
        .map(|&x| {
            if x.is_finite() {
                let c = x.clamp(-1.0e6, 1.0e6);
                c * c
            } else {
                0.0
            }
        })
        .sum::<f64>()
        / (samples.len() as f64))
        .sqrt();
    let valleys = measure_valley_median_psds_db(samples, sr, n1_center_sample);
    let mut valleys_f32 = [0.0_f32; 5];
    for (dst, &sv) in valleys_f32.iter_mut().zip(valleys.iter()) {
        *dst = if sv.is_finite() { sv as f32 } else { -120.0 };
    }
    let mut spans_ticks = [(0_u64, 0_u64); 2];
    for (k, &(s, e)) in note_spans.iter().take(2).enumerate() {
        spans_ticks[k] = (ticks[s], ticks[e]);
    }
    let nom_f0 = cents_to_hz(pm);
    let peak_hop_rms = hop_rms
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(0.0_f64, f64::max)
        .clamp(1.0e-6, 1.0e6);

    let receipt = MirrorReceiptV2 {
        source_sample_rate: sr,
        duration_ticks: ((samples.len() as u64).saturating_mul(ticks_per_sample))
            .min(MAX_SCVEC_DURATION_TICKS),
        integrated_rms_dbfs: amp_to_db(src_rms) as f32,
        vibrato_std_cents: if vib_std.is_finite() {
            vib_std as f32
        } else {
            0.0
        },
        h3_mod_3_9hz_db: measure_h3_vibrato_mod_db(samples, sr, nom_f0, n1_span_samples) as f32,
        harm_h2_h4_db: (peak_hop_rms.log10() * 20.0) as f32,
        valley_median_psd_db: valleys_f32,
        release_tail_hf_ratio: measure_release_tail_hf_ratio(samples, sr, release_sample) as f32,
        note_spans_ticks: spans_ticks,
    };

    let pitch_tol: Vec<Option<f64>> = strong_pitch
        .iter()
        .map(|&a| if a { Some(0.55) } else { None })
        .collect();
    let f0_curve = fit_adaptive_scvec_curve(&ticks, &f0_cents, &pitch_tol, 1.6, 18.0, 512);

    let mut h_curves = Vec::with_capacity(n_harm);
    for h in 0..n_harm {
        let col: Vec<f64> = harm_db.iter().map(|r| r[h]).collect();
        let h_tol: Vec<Option<f64>> = col
            .iter()
            .enumerate()
            .map(|(i, &db)| {
                if !audible_tail[i] || db < -92.0 {
                    None
                } else {
                    let drop = (harm_db[i][0] - db - 12.0).max(0.0);
                    Some((0.40 + 0.08 * drop).clamp(0.40, 4.20))
                }
            })
            .collect();
        h_curves.push(fit_adaptive_scvec_curve(
            &ticks, &col, &h_tol, 1.1, 7.0, 512,
        ));
    }

    let mut bf_curves = Vec::with_capacity(NUM_BORE_OR_BODY_MODES);
    let mut bd_curves = Vec::with_capacity(NUM_BORE_OR_BODY_MODES);
    for b in 0..NUM_BORE_OR_BODY_MODES {
        let f_col: Vec<f64> = sub_hz.iter().map(|r| r[b]).collect();
        let d_col: Vec<f64> = sub_db.iter().map(|r| r[b]).collect();
        let f_tol: Vec<Option<f64>> = strong_pitch
            .iter()
            .map(|&a| if a { Some(14.0) } else { None })
            .collect();
        let d_tol: Vec<Option<f64>> = d_col
            .iter()
            .map(|&db| if db > -90.0 { Some(2.2) } else { None })
            .collect();
        bf_curves.push(fit_adaptive_scvec_curve(
            &ticks, &f_col, &f_tol, 8.0, 40.0, 64,
        ));
        bd_curves.push(fit_adaptive_scvec_curve(
            &ticks, &d_col, &d_tol, 2.0, 8.0, 128,
        ));
    }

    let mut j_curves = Vec::with_capacity(NUM_VALLEY_BANDS);
    for j in 0..NUM_VALLEY_BANDS {
        let col: Vec<f64> = val_db.iter().map(|r| r[j]).collect();
        let j_tol: Vec<Option<f64>> = col
            .iter()
            .map(|&db| if db > -96.0 { Some(1.2) } else { None })
            .collect();
        j_curves.push(fit_adaptive_scvec_curve(
            &ticks, &col, &j_tol, 1.3, 5.0, 220,
        ));
    }

    ScvecDocumentV2 {
        receipt,
        f0_cents: f0_curve,
        harm_db: h_curves,
        sub_mode_freq_hz: bf_curves,
        sub_mode_db: bd_curves,
        valley_noise_db: j_curves,
        transient_atoms,
    }
}

#[cfg(test)]
mod tests;
