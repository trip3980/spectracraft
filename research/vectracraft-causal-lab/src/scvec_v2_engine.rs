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

pub fn bilateral_denoise_1d(
    values: &[f64],
    sigma_val: f64,
    radius: usize,
    passes: usize,
) -> Vec<f64> {
    if values.len() < 3 || !sigma_val.is_finite() || sigma_val <= 0.0 {
        return values
            .iter()
            .map(|&v| if v.is_finite() { v } else { 0.0 })
            .collect();
    }
    let mut cur: Vec<f64> = values
        .iter()
        .map(|&v| if v.is_finite() { v } else { 0.0 })
        .collect();
    let mut nxt = vec![0.0_f64; values.len()];
    let inv_sig = 1.0 / sigma_val;
    for _ in 0..passes {
        for i in 0..cur.len() {
            let center = cur[i];
            let lo = i.saturating_sub(radius);
            let hi = i.saturating_add(radius).min(cur.len() - 1);
            let mut w_sum = 0.0_f64;
            let mut v_sum = 0.0_f64;
            for (j, &vj) in cur.iter().enumerate().take(hi + 1).skip(lo) {
                if !vj.is_finite() {
                    continue;
                }
                let dt_idx = (i.abs_diff(j)) as f64;
                let w_space = 1.0 / (1.0 + 0.35 * dt_idx * dt_idx);
                let dv = (vj - center).abs() * inv_sig;
                let w_edge = if dv.is_finite() {
                    1.0 / (1.0 + dv * dv)
                } else {
                    0.0
                };
                let w = w_space * w_edge;
                let term = w * vj;
                if w.is_finite() && term.is_finite() {
                    w_sum += w;
                    v_sum += term;
                }
            }
            let out_v = if w_sum > 1.0e-15 {
                v_sum / w_sum
            } else {
                center
            };
            nxt[i] = if out_v.is_finite() { out_v } else { center };
        }
        cur.copy_from_slice(&nxt);
    }
    cur
}

/// Builds an overshoot-free M. Steffen (`Astron. Astrophys. 239:443-450, 1990`) monotone cubic
/// Hermite / Bezier curve across `selected` anchor indices (`Law 31`).
pub fn build_steffen_scvec_curve(
    ticks: &[u64],
    vals: &[f64],
    selected: &[(usize, AnchorKind)],
) -> ScvecCurve {
    let clamp_slope_f32 = |s: f64| -> f32 {
        if s.is_finite() {
            s.clamp(-1.0e18, 1.0e18) as f32
        } else {
            0.0
        }
    };
    let mut anchors: Vec<ScvecAnchor> = selected
        .iter()
        .filter_map(|&(idx, kind)| {
            let &tick = ticks.get(idx)?;
            let &v = vals.get(idx)?;
            let safe_v = if v.is_finite() {
                v.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32
            } else {
                0.0
            };
            Some(ScvecAnchor {
                tick,
                val: safe_v,
                slope_in: 0.0,
                slope_out: 0.0,
                kind,
            })
        })
        .collect();
    anchors.sort_by_key(|a| a.tick);
    anchors.dedup_by_key(|a| a.tick);
    let n = anchors.len();
    if n >= 2 {
        for i in 0..n {
            if i == 0 {
                let dt = ((anchors[1].tick.saturating_sub(anchors[0].tick)).max(1) as f64)
                    / (MASTER_TICKS_PER_SEC as f64);
                let sec =
                    clamp_slope_f32((f64::from(anchors[1].val) - f64::from(anchors[0].val)) / dt);
                anchors[0].slope_in = sec;
                anchors[0].slope_out = sec;
            } else if i == n - 1 {
                let dt = ((anchors[n - 1].tick.saturating_sub(anchors[n - 2].tick)).max(1) as f64)
                    / (MASTER_TICKS_PER_SEC as f64);
                let sec = clamp_slope_f32(
                    (f64::from(anchors[n - 1].val) - f64::from(anchors[n - 2].val)) / dt,
                );
                anchors[n - 1].slope_in = sec;
                anchors[n - 1].slope_out = sec;
            } else {
                let h0 = ((anchors[i].tick.saturating_sub(anchors[i - 1].tick)).max(1) as f64)
                    / (MASTER_TICKS_PER_SEC as f64);
                let h1 = ((anchors[i + 1].tick.saturating_sub(anchors[i].tick)).max(1) as f64)
                    / (MASTER_TICKS_PER_SEC as f64);
                let s0 = (f64::from(anchors[i].val) - f64::from(anchors[i - 1].val)) / h0;
                let s1 = (f64::from(anchors[i + 1].val) - f64::from(anchors[i].val)) / h1;
                if anchors[i].kind == AnchorKind::Corner {
                    anchors[i].slope_in = clamp_slope_f32(s0);
                    anchors[i].slope_out = clamp_slope_f32(s1);
                } else if !s0.is_finite() || !s1.is_finite() || s0 * s1 <= 0.0 {
                    anchors[i].slope_in = 0.0;
                    anchors[i].slope_out = 0.0;
                } else {
                    let p = (s0 * h1 + s1 * h0) / (h0 + h1);
                    let bound = 2.0 * s0.abs().min(s1.abs());
                    let m = clamp_slope_f32(p.signum() * p.abs().min(bound));
                    anchors[i].slope_in = m;
                    anchors[i].slope_out = m;
                }
            }
        }
    }
    ScvecCurve { anchors }
}

/// Simultaneous-masking greedy worst-violation adaptive curve fitter (`Law 31`).
pub fn fit_adaptive_scvec_curve(
    ticks: &[u64],
    raw_vals: &[f64],
    per_hop_tol: &[Option<f64>],
    sigma_denoise: f64,
    corner_jump_thresh: f64,
    max_anchors_cap: usize,
) -> ScvecCurve {
    let n = ticks.len().min(raw_vals.len()).min(per_hop_tol.len());
    if n == 0 {
        return ScvecCurve {
            anchors: Vec::new(),
        };
    }
    if n == 1 {
        return build_steffen_scvec_curve(ticks, raw_vals, &[(0, AnchorKind::Corner)]);
    }
    let cap = max_anchors_cap.max(2);
    let clean = bilateral_denoise_1d(&raw_vals[..n], sigma_denoise, 3, 6);
    let mut pts: Vec<(usize, AnchorKind)> =
        vec![(0, AnchorKind::Corner), (n - 1, AnchorKind::Corner)];

    let mut interior_corners: Vec<(usize, f64)> = Vec::new();
    for i in 1..(n - 1) {
        let d_left = (clean[i] - clean[i - 1]).abs();
        let d_right = (clean[i + 1] - clean[i]).abs();
        let turn = ((clean[i + 1] - clean[i]) - (clean[i] - clean[i - 1])).abs();
        let gate_edge = per_hop_tol[i].is_some() != per_hop_tol[i - 1].is_some();
        if (d_left.max(d_right) >= corner_jump_thresh && turn >= 0.75 * corner_jump_thresh)
            || gate_edge
        {
            let score = if gate_edge {
                f64::MAX
            } else {
                d_left.max(d_right) + turn
            };
            interior_corners.push((i, score));
        }
    }
    let interior_budget = cap.saturating_sub(2);
    if interior_corners.len() > interior_budget {
        interior_corners.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        interior_corners.truncate(interior_budget);
    }
    for (idx, _) in interior_corners {
        pts.push((idx, AnchorKind::Corner));
    }
    pts.sort_by_key(|p| p.0);
    pts.dedup_by_key(|p| p.0);

    loop {
        let curve = build_steffen_scvec_curve(ticks, &clean, &pts);
        if pts.len() >= cap {
            return curve;
        }
        let mut added: Vec<(usize, f64)> = Vec::new();
        for w in pts.windows(2) {
            let i0 = w[0].0;
            let i1 = w[1].0;
            if i1 <= i0 + 1 {
                continue;
            }
            let mut worst_ratio = 0.0_f64;
            let mut worst_idx = i0;
            for idx in (i0 + 1)..i1 {
                let Some(tol) = per_hop_tol[idx] else {
                    continue;
                };
                let pred = curve.eval_at_tick(ticks[idx]);
                let ratio = (clean[idx] - pred).abs() / tol.max(1.0e-6);
                if ratio > worst_ratio {
                    worst_ratio = ratio;
                    worst_idx = idx;
                }
            }
            if worst_ratio > 1.0 && worst_idx > i0 && worst_idx < i1 {
                added.push((worst_idx, worst_ratio));
            }
        }
        if added.is_empty() {
            return curve;
        }
        let room = cap.saturating_sub(pts.len());
        if added.len() > room {
            added.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            added.truncate(room);
        }
        for (idx, _) in added {
            pts.push((idx, AnchorKind::Smooth));
        }
        pts.sort_by_key(|p| p.0);
        pts.dedup_by_key(|p| p.0);
    }
}

#[inline]
pub fn hz_to_cents(hz: f64) -> f64 {
    if !hz.is_finite() {
        return if hz.is_infinite() && hz.is_sign_positive() {
            16_000.0
        } else {
            0.0
        };
    }
    (6900.0 + 1200.0 * (hz.max(10.0) / 440.0).log2()).min(16_000.0)
}

#[inline]
pub fn cents_to_hz(cents: f64) -> f64 {
    if !cents.is_finite() {
        return 440.0;
    }
    440.0 * 2.0_f64.powf((cents.clamp(0.0, 16_000.0) - 6900.0) / 1200.0)
}

#[inline]
pub fn db_to_amp(db: f64) -> f64 {
    if !db.is_finite() || db <= -116.0 {
        0.0
    } else {
        10.0_f64.powf(db.min(24.0) / 20.0)
    }
}

#[inline]
pub fn amp_to_db(amp: f64) -> f64 {
    if !amp.is_finite() || amp <= 1.0e-6 {
        -120.0
    } else {
        20.0 * amp.log10()
    }
}

pub fn median_in_place(vals: &mut [f64]) -> f64 {
    if vals.is_empty() {
        return -120.0;
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    let mid = vals.len() / 2;
    if vals.len() % 2 == 1 {
        vals[mid]
    } else {
        0.5 * (vals[mid - 1] + vals[mid])
    }
}

/// `KINGPIN-01`: Sample-rate-invariant power-of-two STFT window sizing (`[256, 32768]`).
pub fn scale_invariant_window_size(base_48k_win: usize, sample_rate: u32) -> usize {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let scaled = ((base_48k_win.max(64)) as f64) * (f64::from(safe_sr) / 48_000.0);
    let pow2 = scaled.max(256.0).log2().round() as u32;
    1_usize << pow2.clamp(8, 15)
}

/// `KINGPIN-01`: Single-sided physical Parseval Power Spectral Density (`V^2 / Hz`),
/// invariant across `44.1 / 48 / 96 / 192 kHz`.
pub fn parseval_invariant_bin_psd_v2_per_hz(
    signal: &[f64],
    sample_rate: u32,
    target_hz: f64,
) -> f64 {
    if signal.is_empty() || sample_rate == 0 || !target_hz.is_finite() || target_hz < 0.0 {
        return 0.0;
    }
    let n_win = scale_invariant_window_size(2048, sample_rate).min(signal.len());
    if n_win == 0 {
        return 0.0;
    }
    let fs = f64::from(sample_rate);
    let (mut re, mut im, mut w2_sum) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (i, &raw) in signal.iter().take(n_win).enumerate() {
        let s = if raw.is_finite() { raw } else { 0.0 };
        let w = 0.5 * (1.0 - (TAU * (i as f64) / (n_win as f64)).cos());
        let x = s * w;
        let (sn, cs) = (TAU * target_hz * (i as f64) / fs).sin_cos();
        re += x * cs;
        im += x * sn;
        w2_sum += w * w;
    }
    2.0 * (re * re + im * im) / (fs * w2_sum.max(1.0e-15))
}

/// Measures 5 inter-harmonic valley median PSD floors (`dB(V^2/Hz)`, `KINGPIN-01`) on a
/// sample-rate-invariant Blackman window (`16,384` @ `48 kHz`, `32,768` @ `96 kHz`)
/// centered in the primary sustained interior (`Law 34` Ocean-Surf HNR Detector).
pub fn measure_valley_median_psds_db(
    sig: &[f64],
    sample_rate: u32,
    center_sample: Option<usize>,
) -> [f64; 5] {
    let fs = f64::from(sample_rate.clamp(8_000, 384_000));
    let target_m = scale_invariant_window_size(16_384, sample_rate);
    let max_pow2 = if sig.is_empty() {
        0
    } else if sig.len().is_power_of_two() {
        sig.len()
    } else {
        sig.len().checked_next_power_of_two().unwrap_or(0) >> 1
    };
    let m = target_m.min(max_pow2);
    if m < 512 || sig.len() < m {
        return [-120.0; 5];
    }
    let default_start = ((1.10 * fs) as usize).min(sig.len() - m);
    let i0 = center_sample
        .map(|c| c.saturating_sub(m / 2).min(sig.len() - m))
        .unwrap_or(default_start);

    let mut p_sum = 0.0_f64;
    let mut buf = vec![Complex64::default(); m];
    for (i, slot) in buf.iter_mut().enumerate() {
        let ph = TAU * (i as f64) / (m as f64);
        let w = 0.42 - 0.50 * ph.cos() + 0.08 * (2.0 * ph).cos();
        p_sum += w * w;
        let x = if sig[i0 + i].is_finite() {
            sig[i0 + i]
        } else {
            0.0
        };
        *slot = Complex64::new(x * w, 0.0);
    }
    let _ = fft_radix2_inplace(&mut buf, false);
    let bin_hz = fs / (m as f64);
    let mut out = [-120.0_f64; 5];
    for (z_idx, &(flo, fhi)) in VALLEY_AUDIT_ZONES_HZ.iter().enumerate() {
        if flo >= 0.45 * fs {
            continue;
        }
        let k0 = ((flo / bin_hz).ceil() as usize).max(1);
        let k1 = ((fhi.min(0.47 * fs) / bin_hz).floor() as usize).min(m / 2 - 1);
        if k1 < k0 {
            continue;
        }
        let mut bins_db = Vec::with_capacity(k1 - k0 + 1);
        for c in buf.iter().take(k1 + 1).skip(k0) {
            let psd = (2.0 * c.norm_sq()) / (fs * p_sum.max(1.0e-15));
            bins_db.push(10.0 * psd.max(1.0e-24).log10());
        }
        out[z_idx] = median_in_place(&mut bins_db);
    }
    out
}

/// Measures `> 4 kHz` energy share during the final release fade window (`Law 34` Release Squeal Detector).
pub fn measure_release_tail_hf_ratio(
    sig: &[f64],
    sample_rate: u32,
    release_start_sample: usize,
) -> f64 {
    let fs = f64::from(sample_rate.clamp(8_000, 384_000));
    let m = scale_invariant_window_size(4096, sample_rate);
    if sig.len() < m || 4200.0 >= 0.48 * fs {
        return 0.0;
    }
    let i0 = release_start_sample.min(sig.len() - m);
    let mut buf = vec![Complex64::default(); m];
    for (i, slot) in buf.iter_mut().enumerate() {
        let w = 0.5 * (1.0 - (TAU * (i as f64) / (m as f64)).cos());
        let x = if sig[i0 + i].is_finite() {
            sig[i0 + i]
        } else {
            0.0
        };
        *slot = Complex64::new(x * w, 0.0);
    }
    let _ = fft_radix2_inplace(&mut buf, false);
    let bin_hz = fs / (m as f64);
    let mut tot = 0.0_f64;
    let mut hf = 0.0_f64;
    for (k, c) in buf.iter().enumerate().take(m / 2).skip(1) {
        let f = (k as f64) * bin_hz;
        let e = c.norm_sq();
        tot += e;
        if f > 4000.0 {
            hf += e;
        }
    }
    if tot > 1.0e-18 {
        hf / tot
    } else {
        0.0
    }
}

/// Measures `3–9 Hz` vibrato amplitude modulation depth (in dB RMS) on the third partial band.
pub fn measure_h3_vibrato_mod_db(
    sig: &[f64],
    sample_rate: u32,
    nominal_f0_hz: f64,
    span_samples: (usize, usize),
) -> f64 {
    if !nominal_f0_hz.is_finite() || nominal_f0_hz <= 0.0 {
        return 0.0;
    }
    let fs = f64::from(sample_rate.clamp(8_000, 384_000));
    let h3_hz = 3.0 * nominal_f0_hz.max(40.0);
    if h3_hz >= 0.46 * fs || span_samples.1 <= span_samples.0 {
        return 0.0;
    }
    let s0 = span_samples.0.min(sig.len());
    let s1 = span_samples.1.min(sig.len());
    let win = ((0.0213 * fs).round() as usize)
        .next_power_of_two()
        .clamp(256, 8192);
    let hop = (win / 8).max(32);
    if s1.saturating_sub(s0) < win + 8 * hop {
        return 0.0;
    }
    let bin_hz = fs / (win as f64);
    let k_lo = (((0.94 * h3_hz) / bin_hz).floor() as usize).max(1);
    let k_hi = (((1.06 * h3_hz) / bin_hz).ceil() as usize).min(win / 2 - 1);
    if k_hi < k_lo {
        return 0.0;
    }

    let mut h3_trace = Vec::new();
    let mut buf = vec![Complex64::default(); win];
    let mut pos = s0;
    while pos + win <= s1 {
        for i in 0..win {
            let w = 0.5 * (1.0 - (TAU * (i as f64) / (win as f64)).cos());
            let x = if sig[pos + i].is_finite() {
                sig[pos + i]
            } else {
                0.0
            };
            buf[i] = Complex64::new(x * w, 0.0);
        }
        let _ = fft_radix2_inplace(&mut buf, false);
        let mut pk = 0.0_f64;
        for c in buf.iter().take(k_hi + 1).skip(k_lo) {
            pk = pk.max(c.norm());
        }
        h3_trace.push(20.0 * pk.max(1.0e-12).log10());
        pos += hop;
    }
    if h3_trace.len() < 8 {
        return 0.0;
    }
    let mean = h3_trace.iter().sum::<f64>() / (h3_trace.len() as f64);
    let m = h3_trace.len().next_power_of_two();
    let mut m_buf = vec![Complex64::default(); m];
    for (i, &v) in h3_trace.iter().enumerate() {
        m_buf[i] = Complex64::new(v - mean, 0.0);
    }
    let _ = fft_radix2_inplace(&mut m_buf, false);
    let mod_fs = fs / (hop as f64);
    let mod_bin = mod_fs / (m as f64);
    for (k, slot) in m_buf.iter_mut().enumerate() {
        let f = if k <= m / 2 {
            (k as f64) * mod_bin
        } else {
            ((m - k) as f64) * mod_bin
        };
        if !(3.0..=9.0).contains(&f) {
            *slot = Complex64::default();
        }
    }
    let _ = fft_radix2_inplace(&mut m_buf, true);
    let sq: f64 = m_buf.iter().take(h3_trace.len()).map(|c| c.re * c.re).sum();
    (sq / (h3_trace.len() as f64)).sqrt()
}

#[derive(Clone, Copy, Default)]
struct SubnormalSafeBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl SubnormalSafeBiquad {
    fn bandpass_q(fs: f64, fc_hz: f64, q: f64) -> Self {
        let fc = (if fc_hz.is_finite() { fc_hz } else { 440.0 }).clamp(30.0, (0.46 * fs).max(31.0));
        let q_safe = (if q.is_finite() { q } else { 1.0 }).clamp(0.4, 60.0);
        let w0 = TAU * fc / fs;
        let alpha = w0.sin() / (2.0 * q_safe);
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: (-2.0 * w0.cos()) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn lowpass_butter2(fs: f64, fc_hz: f64) -> Self {
        let fc = (if fc_hz.is_finite() { fc_hz } else { 440.0 }).clamp(30.0, (0.46 * fs).max(31.0));
        let w0 = TAU * fc / fs;
        let alpha = w0.sin() / 2.0_f64.sqrt();
        let cosw = w0.cos();
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cosw) * 0.5) / a0,
            b1: (1.0 - cosw) / a0,
            b2: ((1.0 - cosw) * 0.5) / a0,
            a1: (-2.0 * cosw) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn highpass_butter2(fs: f64, fc_hz: f64) -> Self {
        let fc = (if fc_hz.is_finite() { fc_hz } else { 440.0 }).clamp(30.0, (0.46 * fs).max(31.0));
        let w0 = TAU * fc / fs;
        let alpha = w0.sin() / 2.0_f64.sqrt();
        let cosw = w0.cos();
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cosw) * 0.5) / a0,
            b1: (-(1.0 + cosw)) / a0,
            b2: ((1.0 + cosw) * 0.5) / a0,
            a1: (-2.0 * cosw) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn step(&mut self, x: f64) -> f64 {
        let xc = if x.is_finite() { x } else { 0.0 };
        let y = flush_subnormal(self.b0 * xc + self.z1);
        self.z1 = flush_subnormal(self.b1 * xc - self.a1 * y + self.z2);
        self.z2 = flush_subnormal(self.b2 * xc - self.a2 * y);
        y
    }
}

#[derive(Clone, Copy, Default)]
struct SteepValleyFilter {
    hp1: SubnormalSafeBiquad,
    hp2: SubnormalSafeBiquad,
    lp1: SubnormalSafeBiquad,
    lp2: SubnormalSafeBiquad,
    norm_gain: f64,
}

impl SteepValleyFilter {
    fn new_calibrated(fs: f64, f_lo: f64, f_hi: f64, seed: u64) -> Self {
        if !fs.is_finite()
            || fs <= 0.0
            || !f_lo.is_finite()
            || !f_hi.is_finite()
            || f_lo + 120.0 >= 0.45 * fs
        {
            return Self::default();
        }
        let hi_safe = f_hi.min(0.45 * fs).max(f_lo + 120.0);
        let make = || {
            (
                SubnormalSafeBiquad::highpass_butter2(fs, f_lo),
                SubnormalSafeBiquad::highpass_butter2(fs, f_lo),
                SubnormalSafeBiquad::lowpass_butter2(fs, hi_safe),
                SubnormalSafeBiquad::lowpass_butter2(fs, hi_safe),
            )
        };
        let (mut h1, mut h2, mut l1, mut l2) = make();
        let mut rng = seed;
        let mut sq = 0.0_f64;
        for i in 0..8_192 {
            let w = next_splitmix_gaussian(&mut rng);
            let y = l2.step(l1.step(h2.step(h1.step(w))));
            if i >= 1_024 {
                sq += y * y;
            }
        }
        let rms = (sq / (8_192.0 - 1_024.0)).sqrt().max(1.0e-6);
        let (hp1, hp2, lp1, lp2) = make();
        Self {
            hp1,
            hp2,
            lp1,
            lp2,
            norm_gain: 1.0 / rms,
        }
    }

    #[inline]
    fn step(&mut self, x: f64) -> f64 {
        if self.norm_gain == 0.0 {
            return 0.0;
        }
        flush_subnormal(
            self.lp2
                .step(self.lp1.step(self.hp2.step(self.hp1.step(x))))
                * self.norm_gain,
        )
    }
}

#[inline]
fn next_splitmix_gaussian(state: &mut u64) -> f64 {
    let mut next_u = || -> f64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 11) as f64) * (1.0 / ((1_u64 << 53) as f64))
    };
    2.0 * ((next_u() - 0.5) + (next_u() - 0.5) + (next_u() - 0.5))
}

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
                samples[s_idx]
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
                samples[s_idx]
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
                samples[s_idx]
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
        .map(|&x| if x.is_finite() { x * x } else { 0.0 })
        .sum::<f64>()
        / (samples.len() as f64))
        .sqrt();
    let valleys = measure_valley_median_psds_db(samples, sr, n1_center_sample);
    let mut valleys_f32 = [0.0_f32; 5];
    for (dst, &sv) in valleys_f32.iter_mut().zip(valleys.iter()) {
        *dst = sv as f32;
    }
    let mut spans_ticks = [(0_u64, 0_u64); 2];
    for (k, &(s, e)) in note_spans.iter().take(2).enumerate() {
        spans_ticks[k] = (ticks[s], ticks[e]);
    }
    let nom_f0 = cents_to_hz(pm);

    let receipt = MirrorReceiptV2 {
        source_sample_rate: sr,
        duration_ticks: ((samples.len() as u64).saturating_mul(ticks_per_sample))
            .min(MAX_SCVEC_DURATION_TICKS),
        integrated_rms_dbfs: amp_to_db(src_rms) as f32,
        vibrato_std_cents: vib_std as f32,
        h3_mod_3_9hz_db: measure_h3_vibrato_mod_db(samples, sr, nom_f0, n1_span_samples) as f32,
        harm_h2_h4_db: hop_rms
            .iter()
            .copied()
            .fold(0.0_f64, f64::max)
            .max(1.0e-6)
            .log10() as f32
            * 20.0,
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

/// Rosetta-driven `.scvec v2` out-gest (`Law 33`):
/// - Automatically branches between **Three-Term Chebyshev Harmonic Recurrence** (for strictly
///   integer-harmonic wind pipes, vocals, and tonewheels) and **Dispersion-Warped Block Rotor
///   Accumulators** (for Fletcher stiff piano/guitar strings `B > 0`, Rhodes cantilever tines,
///   marimba bars, timpani kettles, and carillon bells).
/// - Synthesizes sub-fundamental/passive resonances at `contract.sub_fundamental_or_body_q`,
///   couples inter-harmonic valley texture via `contract.noise_law`, and injects micro-transient
///   corner attack atoms at any target studio sample rate (`8 kHz..=384 kHz`).
pub fn outgest_with_rosetta_prior(
    doc: &ScvecDocumentV2,
    target_sample_rate: u32,
    prior: &RosettaPriorView<'_>,
) -> Vec<f64> {
    let sr = target_sample_rate.clamp(8_000, 384_000);
    let fs = f64::from(sr);
    let dt = 1.0 / fs;
    let ticks_per_sample = (MASTER_TICKS_PER_SEC / u64::from(sr)).max(1);
    let safe_duration_ticks = doc.receipt.duration_ticks.min(MAX_SCVEC_DURATION_TICKS);
    let num_samples = (safe_duration_ticks / ticks_per_sample) as usize;
    if num_samples == 0 || doc.harm_db.is_empty() {
        return Vec::new();
    }

    let contract = prior.acoustic_contract();
    let ratios = prior.partial_frequency_ratios(doc.harm_db.len());
    let n_harm = ratios.len().min(doc.harm_db.len());
    let use_chebyshev = prior
        .dispersion
        .supports_integer_chebyshev_recurrence(&ratios);
    let int_multipliers: Vec<usize> = ratios
        .iter()
        .map(|&r| r.round().max(1.0) as usize)
        .collect();
    let max_cheb_order = int_multipliers.iter().copied().max().unwrap_or(1).min(32);

    let emit_valley_noise = !matches!(
        contract.noise_law,
        NoiseCouplingLaw::SilentSustainOnsetContactOnly | NoiseCouplingLaw::ZeroSustainTurbulence
    );

    let mut valley_filters = [SteepValleyFilter::default(); NUM_VALLEY_BANDS];
    if emit_valley_noise {
        for (j, &(flo, fhi)) in DEFAULT_VALLEY_BAND_EDGES_HZ.iter().enumerate() {
            valley_filters[j] = SteepValleyFilter::new_calibrated(
                fs,
                flo,
                fhi,
                0xA1B2_C3D4_u64 + (j as u64) * 7919,
            );
        }
    }

    let n_sub_active = doc
        .sub_mode_freq_hz
        .len()
        .min(doc.sub_mode_db.len())
        .min(NUM_BORE_OR_BODY_MODES);
    let sub_q = contract.sub_fundamental_or_body_q.clamp(0.5, 60.0);
    let mut sub_resonators = [SubnormalSafeBiquad::default(); NUM_BORE_OR_BODY_MODES];
    let mut sub_norm = [0.0_f64; NUM_BORE_OR_BODY_MODES];
    if emit_valley_noise {
        for b in 0..n_sub_active {
            let fc0 = doc.sub_mode_freq_hz[b]
                .eval_at_tick(0)
                .clamp(60.0, 0.44 * fs);
            sub_resonators[b] = SubnormalSafeBiquad::bandpass_q(fs, fc0, sub_q);
            let analytic_rms = ((PI * fc0) / (2.0 * sub_q * fs)).sqrt().max(1.0e-5);
            sub_norm[b] = 1.0 / analytic_rms;
        }
    }

    let block = 32_usize;
    let mut out = vec![0.0_f64; num_samples];
    let mut fund_phase = 0.0_f64;
    // Per-partial dispersion-warped rotor state `z_k = (cos phi_k, sin phi_k)` for inharmonic families
    let mut partial_phases = vec![0.0_f64; n_harm];

    let mut rng_val = 0x5EC7_2AC2_2026_0002_u64;
    let mut rng_sub = 0xB02E_F107_E000_0084_u64;

    let mut cur_f0 = cents_to_hz(doc.f0_cents.eval_at_tick(0));
    let mut cur_h = vec![0.0_f64; n_harm];
    for (h, slot) in cur_h.iter_mut().enumerate() {
        *slot = db_to_amp(doc.harm_db[h].eval_at_tick(0));
    }
    let mut cur_b = [0.0_f64; NUM_BORE_OR_BODY_MODES];
    for (b, slot) in cur_b.iter_mut().enumerate().take(n_sub_active) {
        *slot = db_to_amp(doc.sub_mode_db[b].eval_at_tick(0));
    }
    let mut cur_j = [0.0_f64; NUM_VALLEY_BANDS];
    for (j, slot) in cur_j
        .iter_mut()
        .enumerate()
        .take(doc.valley_noise_db.len().min(NUM_VALLEY_BANDS))
    {
        *slot = db_to_amp(doc.valley_noise_db[j].eval_at_tick(0));
    }

    let aero_norm = match contract.noise_law {
        NoiseCouplingLaw::CycleLockedAeroVelocity {
            dc_floor,
            cos_depth,
            ..
        } => {
            1.0 / (dc_floor * dc_floor + 0.5 * cos_depth * cos_depth)
                .sqrt()
                .max(1.0e-6)
        }
        _ => 1.0,
    };
    let need_fund_trig = use_chebyshev || emit_valley_noise;
    let tau_dt = TAU * dt;

    let mut pos = 0_usize;
    let mut dh = vec![0.0_f64; n_harm];
    let mut rotor_re = vec![1.0_f64; n_harm];
    let mut rotor_im = vec![0.0_f64; n_harm];
    let mut state_re = vec![1.0_f64; n_harm];
    let mut state_im = vec![0.0_f64; n_harm];

    while pos < num_samples {
        let blk_end = (pos + block).min(num_samples);
        let blk_len = (blk_end - pos) as f64;
        let next_tick = (blk_end as u64) * ticks_per_sample;

        let nxt_f0 = cents_to_hz(doc.f0_cents.eval_at_tick(next_tick));
        let mid_f0 = 0.5 * (cur_f0 + nxt_f0);
        let df0 = (nxt_f0 - cur_f0) / blk_len;

        for h in 0..n_harm {
            let nh = db_to_amp(doc.harm_db[h].eval_at_tick(next_tick));
            dh[h] = (nh - cur_h[h]) / blk_len;
            if !use_chebyshev {
                let fk = mid_f0 * ratios[h];
                if fk < 0.485 * fs {
                    let dphi = tau_dt * fk;
                    rotor_re[h] = dphi.cos();
                    rotor_im[h] = dphi.sin();
                    state_re[h] = partial_phases[h].cos();
                    state_im[h] = partial_phases[h].sin();
                } else {
                    rotor_re[h] = 1.0;
                    rotor_im[h] = 0.0;
                    state_re[h] = 0.0;
                    state_im[h] = 0.0;
                }
            }
        }

        let mut db_step = [0.0_f64; NUM_BORE_OR_BODY_MODES];
        if emit_valley_noise {
            for b in 0..n_sub_active {
                let fc = doc.sub_mode_freq_hz[b]
                    .eval_at_tick(next_tick)
                    .clamp(60.0, 0.44 * fs);
                let z1_keep = sub_resonators[b].z1;
                let z2_keep = sub_resonators[b].z2;
                let mut updated = SubnormalSafeBiquad::bandpass_q(fs, fc, sub_q);
                updated.z1 = z1_keep;
                updated.z2 = z2_keep;
                sub_resonators[b] = updated;
                let analytic_rms = ((PI * fc) / (2.0 * sub_q * fs)).sqrt().max(1.0e-5);
                sub_norm[b] = 1.0 / analytic_rms;
                let nb = db_to_amp(doc.sub_mode_db[b].eval_at_tick(next_tick));
                db_step[b] = (nb - cur_b[b]) / blk_len;
            }
        }

        let mut dj = [0.0_f64; NUM_VALLEY_BANDS];
        if emit_valley_noise {
            for j in 0..doc.valley_noise_db.len().min(NUM_VALLEY_BANDS) {
                let nj = db_to_amp(doc.valley_noise_db[j].eval_at_tick(next_tick));
                dj[j] = (nj - cur_j[j]) / blk_len;
            }
        }

        // 16-sample re-anchored second-order coupled complex chirp-rotor (`EXP-EVOLVE-CHIRP-ROTOR-CHEBYSHEV-SCVEC-V2`)
        let (s_a, c_a) = if need_fund_trig {
            (tau_dt * df0).sin_cos()
        } else {
            (0.0, 1.0)
        };
        let mut c_z = 1.0_f64;
        let mut s_z = 0.0_f64;
        let mut c_w = 1.0_f64;
        let mut s_w = 0.0_f64;
        let mut sub_rem = 0_usize;

        for slot in out.iter_mut().take(blk_end).skip(pos) {
            let (cos1, sin1) = if need_fund_trig {
                if sub_rem == 0 {
                    (s_z, c_z) = fund_phase.sin_cos();
                    (s_w, c_w) = (tau_dt * (cur_f0 + df0)).sin_cos();
                    sub_rem = 16;
                }
                sub_rem -= 1;

                cur_f0 += df0;
                fund_phase += tau_dt * cur_f0;
                if fund_phase >= TAU {
                    fund_phase -= TAU;
                } else if fund_phase < 0.0 {
                    fund_phase = fund_phase.rem_euclid(TAU);
                }

                let next_cz = c_z * c_w - s_z * s_w;
                let next_sz = c_z * s_w + s_z * c_w;
                c_z = next_cz;
                s_z = next_sz;

                let next_cw = c_w * c_a - s_w * s_a;
                let next_sw = c_w * s_a + s_w * c_a;
                c_w = next_cw;
                s_w = next_sw;

                (c_z, s_z)
            } else {
                cur_f0 += df0;
                fund_phase += tau_dt * cur_f0;
                if fund_phase >= TAU {
                    fund_phase -= TAU;
                } else if fund_phase < 0.0 {
                    fund_phase = fund_phase.rem_euclid(TAU);
                }
                (1.0, 0.0)
            };

            let mut tonal = 0.0_f64;
            if use_chebyshev {
                // Three-term Chebyshev sine recurrence: `S_k = 2 cos(theta) S_{k-1} - S_{k-2}`
                let two_cos1 = 2.0 * cos1;
                let mut s_prev2 = 0.0_f64;
                let mut s_prev1 = sin1;
                let mut cheb_s = [0.0_f64; 33];
                cheb_s[1] = sin1;
                for slot_s in cheb_s.iter_mut().take(max_cheb_order + 1).skip(2) {
                    let sm = two_cos1 * s_prev1 - s_prev2;
                    *slot_s = sm;
                    s_prev2 = s_prev1;
                    s_prev1 = sm;
                }
                for h in 0..n_harm {
                    cur_h[h] += dh[h];
                    let mult = int_multipliers[h].min(32);
                    if (mult as f64) * cur_f0 < 0.485 * fs {
                        tonal += cur_h[h] * cheb_s[mult];
                    }
                }
            } else {
                // Dispersion-warped block complex rotor `z_k <- z_k * exp(i * dphi_k)`
                for h in 0..n_harm {
                    cur_h[h] += dh[h];
                    let fk = cur_f0 * ratios[h];
                    if fk < 0.485 * fs {
                        tonal += cur_h[h] * state_im[h];
                        let next_re = state_re[h] * rotor_re[h] - state_im[h] * rotor_im[h];
                        let next_im = state_re[h] * rotor_im[h] + state_im[h] * rotor_re[h];
                        state_re[h] = next_re;
                        state_im[h] = next_im;
                    }
                }
            }

            let mut sub_sum = 0.0_f64;
            let mut val_sum = 0.0_f64;
            if emit_valley_noise {
                let w_sub = next_splitmix_gaussian(&mut rng_sub);
                for b in 0..n_sub_active {
                    cur_b[b] += db_step[b];
                    if cur_b[b] > 1.0e-7 {
                        sub_sum += cur_b[b] * sub_resonators[b].step(w_sub) * sub_norm[b];
                    }
                }

                let gate = match contract.noise_law {
                    NoiseCouplingLaw::CycleLockedAeroVelocity {
                        dc_floor,
                        cos_depth,
                        ..
                    } => {
                        let safe_dc = if dc_floor.is_finite() {
                            dc_floor.clamp(0.0, 2.0)
                        } else {
                            0.0
                        };
                        let safe_depth = if cos_depth.is_finite() {
                            cos_depth.clamp(-2.0, 2.0)
                        } else {
                            0.0
                        };
                        let g = (safe_dc + safe_depth * cos1) * aero_norm;
                        if g.is_finite() {
                            g.max(0.0)
                        } else {
                            0.0
                        }
                    }
                    NoiseCouplingLaw::HelmholtzCornerStickSlip {
                        pulse_sharpness, ..
                    } => {
                        let safe_sharp = if pulse_sharpness.is_finite() {
                            pulse_sharpness.clamp(0.1, 16.0)
                        } else {
                            1.0
                        };
                        let raw = (0.5 * (1.0 + cos1)).clamp(0.0, 1.0).powf(safe_sharp);
                        raw * 2.15
                    }
                    _ => 0.0,
                };
                let w_val = next_splitmix_gaussian(&mut rng_val);
                for j in 0..doc.valley_noise_db.len().min(NUM_VALLEY_BANDS) {
                    cur_j[j] += dj[j];
                    if cur_j[j] > 1.0e-7 {
                        val_sum += cur_j[j] * valley_filters[j].step(w_val) * gate;
                    }
                }
            }

            *slot = flush_subnormal(tonal + sub_sum + val_sum);
        }

        if !use_chebyshev {
            for h in 0..n_harm {
                partial_phases[h] =
                    (partial_phases[h] + TAU * mid_f0 * ratios[h] * dt * blk_len).rem_euclid(TAU);
            }
        }
        pos = blk_end;
    }

    // Superimpose short onset micro-transient atoms (`0.5–25 ms`) with raised-cosine Hann envelope
    let mut atom_rng = 0x72A4_51E4_7A70_0001_u64;
    for atom in &doc.transient_atoms {
        if !atom.center_hz.is_finite()
            || !atom.bandwidth_q.is_finite()
            || !atom.peak_amp.is_finite()
            || atom.center_hz <= 0.0
        {
            continue;
        }
        let s_idx = (atom.start_tick / ticks_per_sample) as usize;
        let len = ((atom.duration_ticks / ticks_per_sample) as usize).clamp(8, 4096);
        if s_idx >= num_samples {
            continue;
        }
        let end_idx = (s_idx + len).min(num_samples);
        let safe_center_hz = f64::from(atom.center_hz).clamp(20.0, 0.45 * fs);
        let safe_q = f64::from(atom.bandwidth_q).clamp(0.5, 64.0);
        let mut bp = SubnormalSafeBiquad::bandpass_q(fs, safe_center_hz, safe_q);
        let analytic_rms = ((PI * safe_center_hz) / (2.0 * safe_q * fs))
            .sqrt()
            .max(1.0e-5);
        let norm = 1.0 / analytic_rms;
        for (k, slot) in out.iter_mut().take(end_idx).skip(s_idx).enumerate() {
            let env = 0.5 * (1.0 - (TAU * (k as f64) / (len as f64)).cos());
            let burst = bp.step(next_splitmix_gaussian(&mut atom_rng)) * norm;
            *slot = flush_subnormal(*slot + f64::from(atom.peak_amp) * env * burst);
        }
    }

    out
}

/// Reference-free headless perceptual quality audit driven by `RosettaPriorView` and embedded
/// `MirrorReceiptV2` (`Law 34` — eliminates "Green-Signal Blindness" across all 9 families).
pub fn audit_outgest_with_rosetta_receipt(
    rendered: &[f64],
    render_sample_rate: u32,
    receipt: &MirrorReceiptV2,
    prior: &RosettaPriorView<'_>,
    nominal_f0_hz: f64,
) -> RosettaMirrorVerdict {
    if rendered.is_empty()
        || !nominal_f0_hz.is_finite()
        || nominal_f0_hz <= 0.0
        || !receipt.integrated_rms_dbfs.is_finite()
        || !receipt.vibrato_std_cents.is_finite()
        || !receipt.h3_mod_3_9hz_db.is_finite()
        || !receipt.harm_h2_h4_db.is_finite()
        || !receipt.release_tail_hf_ratio.is_finite()
        || receipt.valley_median_psd_db.iter().any(|v| !v.is_finite())
        || rendered.iter().any(|x| !x.is_finite())
    {
        return RosettaMirrorVerdict::RejectedNonFiniteOrEmpty;
    }
    let sr = render_sample_rate.clamp(8_000, 384_000);
    let contract = prior.acoustic_contract();
    let ticks_per_sample = (MASTER_TICKS_PER_SEC / u64::from(sr)).max(1);

    // 1. Impulsive free-decay families must pass cutoff-aware monotonic cooling & boing rejection.
    if contract.excitation == ExcitationRegime::ImpulsiveFreeDecay {
        let auditor = PerceptualAcousticSanityAuditor {
            min_upper_harmonic_energy_ratio: prior
                .expected_min_upper_harmonic_ratio(nominal_f0_hz, sr),
            ..PerceptualAcousticSanityAuditor::default()
        };
        let decay_verdict = auditor.audit_free_decay_note(rendered, sr, nominal_f0_hz);
        if !matches!(
            decay_verdict,
            AcousticDecayVerdict::PassedNaturalAcousticDecay { .. }
        ) {
            return RosettaMirrorVerdict::RejectedFreeDecayGate(decay_verdict);
        }
    }

    // 2. Integrated loudness parity check against embedded MirrorReceiptV2.
    let rend_rms = (rendered.iter().map(|&x| x * x).sum::<f64>() / (rendered.len() as f64)).sqrt();
    let rend_dbfs = amp_to_db(rend_rms);
    let rms_err_db = rend_dbfs - f64::from(receipt.integrated_rms_dbfs);
    if rms_err_db.abs() > 1.8 {
        return RosettaMirrorVerdict::RejectedIntegratedLoudnessDrift {
            rendered_dbfs: rend_dbfs,
            receipt_dbfs: f64::from(receipt.integrated_rms_dbfs),
        };
    }

    // 3. 16,384-point Blackman Inter-Harmonic Valley Median PSD Ocean-Surf Gate (`<= max_allowed_valley_excess_db`).
    let (s0_tick, e0_tick) = receipt.note_spans_ticks[0];
    let center_sample = if e0_tick > s0_tick {
        let mid_tick = s0_tick + (e0_tick - s0_tick) / 2;
        Some((mid_tick / ticks_per_sample) as usize)
    } else {
        None
    };
    let rend_valleys = measure_valley_median_psds_db(rendered, sr, center_sample);
    let max_valley_thresh = if contract.max_allowed_valley_excess_db.is_finite() {
        contract.max_allowed_valley_excess_db.max(0.0)
    } else {
        2.0
    };
    let mut excesses = [0.0_f64; 5];
    let mut max_excess = f64::NEG_INFINITY;
    for z in 0..5 {
        let ref_v = f64::from(receipt.valley_median_psd_db[z]);
        if ref_v > -118.0 {
            excesses[z] = rend_valleys[z] - ref_v;
            if excesses[z] > max_excess {
                max_excess = excesses[z];
            }
        } else if rend_valleys[z] > -102.0 {
            excesses[z] = rend_valleys[z] - ref_v.max(-120.0);
            if excesses[z] > max_excess {
                max_excess = excesses[z];
            }
        }
    }
    if max_excess.is_finite() && max_excess > max_valley_thresh {
        return RosettaMirrorVerdict::RejectedOceanSurfValleyHissExcess {
            max_excess_db: max_excess,
            valley_excesses_db: excesses,
        };
    }

    // 4. Release-Tail `> 4 kHz` Pinch/Squeal Gate.
    let last_end_tick = if receipt.note_spans_ticks[1].1 > 0 {
        receipt.note_spans_ticks[1].1
    } else {
        receipt.note_spans_ticks[0].1
    };
    let rel_win = scale_invariant_window_size(4096, sr);
    let rel_sample = if last_end_tick > 0 {
        ((last_end_tick / ticks_per_sample) as usize).min(rendered.len().saturating_sub(rel_win))
    } else {
        rendered.len().saturating_sub(rel_win)
    };
    let rend_hf = measure_release_tail_hf_ratio(rendered, sr, rel_sample);
    let ref_hf = f64::from(receipt.release_tail_hf_ratio);
    let max_hf_excess = if contract.max_release_hf_excess_share.is_finite() {
        contract.max_release_hf_excess_share.max(0.0)
    } else {
        0.05
    };
    if rend_hf > ref_hf + max_hf_excess {
        return RosettaMirrorVerdict::RejectedReleaseTailHfSqueal {
            rendered_hf_share: rend_hf,
            receipt_hf_share: ref_hf,
        };
    }

    // 5. Sustained vibrato upper-harmonic modulation depth check (`H3` 3-9 Hz modulation).
    if matches!(
        contract.excitation,
        ExcitationRegime::ContinuousAeroAcousticJetOrReed
            | ExcitationRegime::ContinuousStickSlipBowed
    ) && receipt.h3_mod_3_9hz_db > 1.5
    {
        let span = (
            (s0_tick / ticks_per_sample) as usize,
            (e0_tick / ticks_per_sample) as usize,
        );
        let rend_mod = measure_h3_vibrato_mod_db(rendered, sr, nominal_f0_hz, span);
        if rend_mod < 0.55 * f64::from(receipt.h3_mod_3_9hz_db) {
            return RosettaMirrorVerdict::RejectedCollapsedVibratoModulation {
                rendered_h3_mod_db: rend_mod,
                receipt_h3_mod_db: f64::from(receipt.h3_mod_3_9hz_db),
            };
        }
    }

    RosettaMirrorVerdict::PassedCleanPerceptualParity {
        rms_err_db,
        max_valley_excess_db: if max_excess.is_finite() {
            max_excess
        } else {
            0.0
        },
        release_hf_share: rend_hf,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rosetta_v2_contract::{PhysicalDispersionKind, RosettaFamily};

    fn boehm_flute_prior() -> RosettaPriorView<'static> {
        RosettaPriorView {
            id: "boehm_1847_unsw_pearl_concert_flute",
            family: RosettaFamily::WoodwindsAndFreeReeds,
            dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
            f0_range_hz: (246.94, 2349.3),
            overtone_ratios: &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0],
            characteristic_cutoff_or_peak_hz: 2050.0,
            loaded_q_or_brassiness: 0.35,
            decay_fast_slow_db_per_s: (0.0, 18.0),
        }
    }

    fn steinway_b_prior() -> RosettaPriorView<'static> {
        RosettaPriorView {
            id: "steinway_model_b_211_uiowa",
            family: RosettaFamily::GrandAndUprightPianos,
            dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_43),
            f0_range_hz: (27.5, 4186.0),
            overtone_ratios: &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0],
            characteristic_cutoff_or_peak_hz: 1100.0,
            loaded_q_or_brassiness: 0.68,
            decay_fast_slow_db_per_s: (28.1, 2.45),
        }
    }

    #[test]
    fn master_clock_divides_every_studio_rate_8khz_to_384khz_exactly() {
        let rates = [
            8_000_u64, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 88_200, 96_000, 176_400,
            192_000, 352_800, 384_000,
        ];
        for r in rates {
            assert_eq!(
                MASTER_TICKS_PER_SEC % r,
                0,
                "MASTER_TICKS_PER_SEC must divide {r} Hz into exact integer ticks"
            );
        }
    }

    #[test]
    fn rosetta_branches_chebyshev_for_flute_and_fletcher_rotors_for_steinway() {
        let flute = boehm_flute_prior();
        let piano = steinway_b_prior();
        let flute_ratios = flute.partial_frequency_ratios(8);
        let piano_ratios = piano.partial_frequency_ratios(8);
        assert!(flute
            .dispersion
            .supports_integer_chebyshev_recurrence(&flute_ratios));
        assert!(!piano
            .dispersion
            .supports_integer_chebyshev_recurrence(piano.overtone_ratios));
        assert!(!piano
            .dispersion
            .supports_integer_chebyshev_recurrence(&piano_ratios));
        assert!(
            piano_ratios[7] > 8.0 * 1.012,
            "Steinway 8th partial must exhibit Fletcher stiffness stretch"
        );
        // Cutoff-aware upper harmonic threshold prevents false rejection on C7 (2150 Hz > 2050 Hz cutoff)
        assert!(flute.expected_min_upper_harmonic_ratio(2150.0, 44_100) <= 0.001);
        assert!(piano.expected_min_upper_harmonic_ratio(220.0, 44_100) >= 0.10);
    }

    #[test]
    fn scvec_v2_roundtrips_binary_and_auditor_rejects_ocean_surf_and_tail_squeal() {
        let sr = 44_100_u32;
        let fs = f64::from(sr);
        let prior = boehm_flute_prior();
        let len = (2.2 * fs) as usize;
        // Realistic sustained C7 flute signal with 5.5 Hz vibrato + subtle cycle-locked air
        let mut rng = 0x1234_5678_9ABC_DEF0_u64;
        let mut ph = 0.0_f64;
        let sig: Vec<f64> = (0..len)
            .map(|n| {
                let t = (n as f64) / fs;
                let env = if t < 0.08 {
                    t / 0.08
                } else if t > 1.85 {
                    ((2.15 - t) / 0.30).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let vib = 1.0 + 0.0033 * (TAU * 5.5 * t).sin();
                let f0 = 2150.0 * vib;
                ph = (ph + TAU * f0 / fs).rem_euclid(TAU);
                let h3_am = 1.0 + 0.45 * (TAU * 5.5 * t).sin();
                let tone =
                    0.55 * ph.sin() + 0.045 * (2.0 * ph).sin() + 0.022 * h3_am * (3.0 * ph).sin();
                let air = 0.0005 * (0.69 + 0.31 * ph.cos()) * next_splitmix_gaussian(&mut rng);
                env * (tone + air)
            })
            .collect();

        let doc = ingest_with_rosetta_prior(&sig, sr, &prior);
        let bytes = doc.encode_binary();
        let decoded = ScvecDocumentV2::decode_binary(&bytes).expect("valid SCV2 roundtrip");
        assert_eq!(decoded.total_anchors(), doc.total_anchors());

        let clean_render = outgest_with_rosetta_prior(&decoded, sr, &prior);
        let clean_verdict =
            audit_outgest_with_rosetta_receipt(&clean_render, sr, &decoded.receipt, &prior, 2150.0);
        assert!(
            matches!(
                clean_verdict,
                RosettaMirrorVerdict::PassedCleanPerceptualParity { .. }
            ),
            "clean render failed MirrorReceiptV2: {clean_verdict:?}"
        );

        // Inject +8 dB stationary white ocean-surf hiss -> must be REJECTED headlessly!
        let mut surf_rng = 0xBAD5_02F0_u64;
        let surf_render: Vec<f64> = clean_render
            .iter()
            .map(|&x| x + 0.012 * next_splitmix_gaussian(&mut surf_rng))
            .collect();
        let surf_verdict =
            audit_outgest_with_rosetta_receipt(&surf_render, sr, &decoded.receipt, &prior, 2150.0);
        assert!(
            matches!(
                surf_verdict,
                RosettaMirrorVerdict::RejectedOceanSurfValleyHissExcess { .. }
            ),
            "auditor failed to catch ocean surf: {surf_verdict:?}"
        );

        // Inject >4 kHz high-frequency release squeal in tail -> must be REJECTED headlessly!
        let mut squeal_render = clean_render.clone();
        let tail_start = ((decoded.receipt.note_spans_ticks[0].1
            / (MASTER_TICKS_PER_SEC / u64::from(sr))) as usize)
            .min(squeal_render.len().saturating_sub(4096));
        for (k, slot) in squeal_render
            .iter_mut()
            .take((tail_start + 4096).min(len))
            .skip(tail_start)
            .enumerate()
        {
            let t = (k as f64) / fs;
            *slot += 0.015 * (TAU * 7200.0 * t).sin();
        }
        let squeal_verdict = audit_outgest_with_rosetta_receipt(
            &squeal_render,
            sr,
            &decoded.receipt,
            &prior,
            2150.0,
        );
        assert!(
            matches!(
                squeal_verdict,
                RosettaMirrorVerdict::RejectedReleaseTailHfSqueal { .. }
            ),
            "auditor failed to catch release-tail HF squeal: {squeal_verdict:?}"
        );
    }

    #[test]
    fn steinway_fletcher_dispersive_free_decay_passes_and_emits_zero_valley_surf() {
        let sr = 48_000_u32;
        let fs = f64::from(sr);
        let piano = steinway_b_prior();
        let ratios = piano.partial_frequency_ratios(8);
        let len = (0.85 * fs) as usize;
        let sig: Vec<f64> = (0..len)
            .map(|n| {
                let t = (n as f64) / fs;
                let mut s = 0.0_f64;
                for (k, &r) in ratios.iter().enumerate() {
                    let fk = 220.0 * r;
                    // Higher partials decay faster -> natural downward spectral cooling
                    let decay = (-t * (2.6 + 1.45 * (k as f64))).exp();
                    let amp = 0.42 / ((k + 1) as f64).powf(0.82);
                    s += amp * decay * (TAU * fk * t).sin();
                }
                s
            })
            .collect();

        let doc = ingest_with_rosetta_prior(&sig, sr, &piano);
        // SilentSustainOnsetContactOnly guarantees valley noise curves stay at -120 dBFS floor!
        for curve in &doc.valley_noise_db {
            assert!(curve.anchors.iter().all(|a| a.val <= -119.0));
        }
        let rendered = outgest_with_rosetta_prior(&doc, sr, &piano);
        let verdict =
            audit_outgest_with_rosetta_receipt(&rendered, sr, &doc.receipt, &piano, 220.0);
        assert!(
            matches!(
                verdict,
                RosettaMirrorVerdict::PassedCleanPerceptualParity { .. }
            ),
            "Steinway dispersive render failed Rosetta audit: {verdict:?}"
        );
    }

    #[test]
    fn seam10_scvec_v2_rejects_oom_headers_nan_receipts_and_handles_micro_buffers_8k_to_384k() {
        let flute = boehm_flute_prior();
        let piano = steinway_b_prior();

        for &sr in &[8_000_u32, 44_100, 384_000] {
            let empty_doc = ingest_with_rosetta_prior(&[], sr, &flute);
            assert!(outgest_with_rosetta_prior(&empty_doc, sr, &flute).is_empty());

            let one_doc = ingest_with_rosetta_prior(&[0.25], sr, &flute);
            let one_bytes = one_doc.encode_binary();
            let one_dec = ScvecDocumentV2::decode_binary(&one_bytes).expect("1-sample decode");
            let one_out = outgest_with_rosetta_prior(&one_dec, sr, &flute);
            assert_eq!(one_out.len(), 1);
            assert!(one_out[0].is_finite());

            let mut micro_poison: Vec<f64> = (0..512)
                .map(|i| 0.35 * (TAU * 440.0 * (i as f64) / f64::from(sr)).sin())
                .collect();
            micro_poison[3] = f64::NAN;
            micro_poison[19] = f64::INFINITY;
            micro_poison[47] = f64::NEG_INFINITY;
            let p_doc = ingest_with_rosetta_prior(&micro_poison, sr, &flute);
            let p_bytes = p_doc.encode_binary();
            let p_dec = ScvecDocumentV2::decode_binary(&p_bytes).expect("poisoned input roundtrip");
            let p_out = outgest_with_rosetta_prior(&p_dec, sr, &flute);
            assert_eq!(p_out.len(), micro_poison.len());
            assert!(p_out.iter().all(|x| x.is_finite()));
        }

        let valid_doc = ingest_with_rosetta_prior(&[0.2; 128], 48_000, &piano);
        let mut oom_bytes = valid_doc.encode_binary();
        oom_bytes[10..18].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(ScvecDocumentV2::decode_binary(&oom_bytes).is_err());

        let mut mismatched = ingest_with_rosetta_prior(&[0.15; 256], 48_000, &flute);
        mismatched.sub_mode_freq_hz.truncate(1);
        let mm_bytes = mismatched.encode_binary();
        let mm_dec = ScvecDocumentV2::decode_binary(&mm_bytes).expect("mismatched sub_mode decode");
        assert_eq!(mm_dec.sub_mode_freq_hz.len(), 1);
        assert_eq!(mm_dec.sub_mode_db.len(), 1);
        let mm_out = outgest_with_rosetta_prior(&mismatched, 48_000, &flute);
        assert_eq!(mm_out.len(), 256);
        assert!(mm_out.iter().all(|x| x.is_finite()));

        let mut nan_receipt = mm_dec.receipt;
        nan_receipt.integrated_rms_dbfs = f32::NAN;
        assert_eq!(
            audit_outgest_with_rosetta_receipt(&mm_out, 48_000, &nan_receipt, &flute, 440.0),
            RosettaMirrorVerdict::RejectedNonFiniteOrEmpty
        );
        assert_eq!(
            audit_outgest_with_rosetta_receipt(&mm_out, 48_000, &mm_dec.receipt, &flute, f64::NAN),
            RosettaMirrorVerdict::RejectedNonFiniteOrEmpty
        );

        let silence_doc = ingest_with_rosetta_prior(&vec![0.0; 10_000], 48_000, &flute);
        let silence_out = outgest_with_rosetta_prior(&silence_doc, 48_000, &flute);
        assert_eq!(silence_out.len(), 10_000);
        assert!(silence_out
            .iter()
            .all(|&x| x.is_finite() && (x == 0.0 || x.is_normal())));
    }

    #[test]
    fn decode_binary_rejects_nan_header_and_cents_helpers_stay_finite() {
        let valid_doc = ingest_with_rosetta_prior(&[0.2; 128], 48_000, &steinway_b_prior());
        let mut nan_bytes = valid_doc.encode_binary();
        // Bytes 18..22 store receipt.integrated_rms_dbfs (f32 LE).
        nan_bytes[18..22].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(ScvecDocumentV2::decode_binary(&nan_bytes).is_err());

        let mut inf_bytes = valid_doc.encode_binary();
        inf_bytes[18..22].copy_from_slice(&f32::INFINITY.to_le_bytes());
        assert!(ScvecDocumentV2::decode_binary(&inf_bytes).is_err());

        assert!(hz_to_cents(f64::INFINITY).is_finite());
        assert!(hz_to_cents(f64::NAN).is_finite());
        assert!(cents_to_hz(f64::NAN).is_finite());
        assert!(cents_to_hz(f64::INFINITY).is_finite());

        // KINGPIN-01 48 kHz vs 96 kHz Parseval PSD density drift < 0.05 dB
        let sig_48: Vec<f64> = (0..4096)
            .map(|i| 0.35 * (TAU * 41.203_4 * (i as f64) / 48_000.0).sin())
            .collect();
        let sig_96: Vec<f64> = (0..8192)
            .map(|i| 0.35 * (TAU * 41.203_4 * (i as f64) / 96_000.0).sin())
            .collect();
        let p48 = parseval_invariant_bin_psd_v2_per_hz(&sig_48, 48_000, 41.203_4);
        let p96 = parseval_invariant_bin_psd_v2_per_hz(&sig_96, 96_000, 41.203_4);
        assert!((10.0 * (p96 / p48).log10()).abs() < 0.05);
    }
}
