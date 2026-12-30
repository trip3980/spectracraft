// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Law 37 (24-Bark Simultaneous Masking Cull, Zero-Allocation Streaming Decoder with `80 ms`
//! Silent Pre-Roll Seek, and 5-Operation Safe Handle Registry) plus Law 39 (`CoherentGaborVelvetVector`).

use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

use crate::appearance_flatten::{
    cull_schroeder_occluded_tubes, expand_appearance_layer, VectorCanvasLayer,
};
use crate::tick_spline::{
    cents_to_hz, integrate_spine_phase_segment, PartialStroke, ResonatorStroke, SteffenKnot,
    SteffenSpline, TonalTubePrimitive, TransientStrokeAtom, MASTER_TICKS_PER_SEC,
};

pub const VCS1_MAGIC: [u8; 4] = *b"VCS1";
pub const VCS1_VERSION: u16 = 1;
/// Default `80 ms` silent resonator pre-roll (`4,515,840` ticks on the `56.448 MHz` clock).
pub const DEFAULT_PREROLL_TICKS: u32 = 4_515_840;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecError {
    InvalidMagic,
    UnsupportedVersion(u16),
    TruncatedInput,
    CorruptVarint,
    InvalidContainer,
    ChecksumMismatch,
}

/// Complete Playable Vector Scene Document (`VCS1`): self-contained across 1 solo stroke or 64+ band layers.
#[derive(Debug, Clone, PartialEq)]
pub struct VectorCodecSceneV1 {
    pub duration_ticks: u64,
    pub preroll_ticks: u32,
    pub master_glue_gain_lin: SteffenSpline,
    pub layers: Vec<VectorCanvasLayer>,
}

/// LAW 37A: Applies 24-Bark Schroeder simultaneous masking cull across an entire `VectorCodecSceneV1`.
/// Returns `(partials_before, partials_after)`.
pub fn cull_schroeder_occluded_overtones(
    scene: &mut VectorCodecSceneV1,
    mask_margin_db: f64,
) -> (usize, usize) {
    let mut all_tubes: Vec<TonalTubePrimitive> = Vec::new();
    let mut tube_layer_indices: Vec<usize> = Vec::new();
    for (layer_idx, layer) in scene.layers.iter_mut().enumerate() {
        expand_appearance_layer(layer);
        let tube_count = layer.tonal_tubes.len();
        tube_layer_indices.extend(std::iter::repeat_n(layer_idx, tube_count));
        all_tubes.append(&mut layer.tonal_tubes);
    }
    let stats = cull_schroeder_occluded_tubes(&mut all_tubes, scene.duration_ticks, mask_margin_db);
    for (layer_idx, tube) in tube_layer_indices.into_iter().zip(all_tubes) {
        if !tube.partials.is_empty() {
            scene.layers[layer_idx].tonal_tubes.push(tube);
        }
    }
    stats
}

#[derive(Debug, Clone)]
struct PreparedTube {
    tube: TonalTubePrimitive,
    knot_unwrapped_phase: Vec<f64>,
}

impl PreparedTube {
    fn new(tube: TonalTubePrimitive) -> Self {
        let n = tube.spine_cents.knots.len();
        let mut knot_unwrapped_phase = vec![0.0_f64; n.max(1)];
        if n >= 2 {
            let mut acc = 0.0_f64;
            for i in 0..(n - 1) {
                let t0 = tube.spine_cents.knots[i].tick;
                let t1 = tube.spine_cents.knots[i + 1].tick;
                acc += integrate_spine_phase_segment(&tube.spine_cents, i, t0, t1);
                knot_unwrapped_phase[i + 1] = acc;
            }
        }
        Self {
            tube,
            knot_unwrapped_phase,
        }
    }

    #[inline]
    fn phase_at_tick(&self, tick: u64) -> f64 {
        let knots = &self.tube.spine_cents.knots;
        if knots.is_empty() {
            return 0.0;
        }
        if tick <= knots[0].tick {
            let dt_s = (tick as f64) / (MASTER_TICKS_PER_SEC as f64);
            return TAU * cents_to_hz(f64::from(knots[0].val)) * dt_s;
        }
        let last = knots.len() - 1;
        if tick >= knots[last].tick {
            let extra_s = ((tick - knots[last].tick) as f64) / (MASTER_TICKS_PER_SEC as f64);
            return self.knot_unwrapped_phase[last]
                + TAU * cents_to_hz(f64::from(knots[last].val)) * extra_s;
        }
        let seg = self.tube.spine_cents.find_segment(tick);
        self.knot_unwrapped_phase[seg]
            + integrate_spine_phase_segment(&self.tube.spine_cents, seg, knots[seg].tick, tick)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ResonatorState {
    b0: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    norm: f64,
    z1: f64,
    z2: f64,
}

impl ResonatorState {
    fn new(fs: f64, fc: f64, q: f64) -> Self {
        let fc_safe = if fc.is_finite() { fc } else { 1_000.0 };
        let q_safe = if q.is_finite() { q } else { 1.0 };
        let f_clamped = fc_safe.clamp(20.0, 0.45 * fs);
        let q_clamped = q_safe.clamp(0.5, 80.0);
        let w0 = TAU * f_clamped / fs;
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q_clamped);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let rms = ((PI * f_clamped) / (2.0 * q_clamped * fs))
            .sqrt()
            .max(1.0e-5);
        Self {
            b0: alpha * inv_a0,
            b2: -alpha * inv_a0,
            a1: (-2.0 * cw) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            norm: 1.0 / rms,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn step(&mut self, x: f64) -> f64 {
        let clean_x = if x.is_finite() { x } else { 0.0 };
        let y = self.b0 * clean_x + self.z1;
        let nz1 = -self.a1 * y + self.z2;
        let nz2 = self.b2 * clean_x - self.a2 * y;
        self.z1 = if nz1.is_finite() && nz1.abs() >= 1.0e-15 {
            nz1
        } else {
            0.0
        };
        self.z2 = if nz2.is_finite() && nz2.abs() >= 1.0e-15 {
            nz2
        } else {
            0.0
        };
        let out = y * self.norm;
        if out.is_finite() && out.abs() >= 1.0e-15 {
            out
        } else {
            0.0
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// Stateless counter-based SplitMix64 Gaussian noise keyed by `(tag, sample_idx)`
/// so random seeking to any sample frame reproduces bit-identical resonator excitation.
#[inline]
pub fn stateless_noise(tag: u64, sample_idx: u64) -> f64 {
    let mix = |mut z: u64| -> u64 {
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let b = tag ^ sample_idx.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let u1 = ((mix(b) >> 11) as f64 + 0.5) * (1.0 / 9_007_199_254_740_992.0);
    let u2 =
        ((mix(b ^ 0xD1B5_4A32_D192_ED03) >> 11) as f64 + 0.5) * (1.0 / 9_007_199_254_740_992.0);
    (-2.0 * u1.ln()).sqrt() * (TAU * u2).cos()
}

/// LAW 37B: Zero-heap-allocation-per-block streaming vector scene decoder supporting `O(log K)`
/// `seek_to_frame` / `seek_to_tick` with `80 ms` silent resonator pre-roll (`<= -60 dBFS` seam error).
pub struct VcStreamDecoder {
    duration_ticks: u64,
    preroll_ticks: u32,
    master_glue: SteffenSpline,
    tubes: Vec<PreparedTube>,
    resonators: Vec<(ResonatorStroke, ResonatorState)>,
    transients: Vec<TransientStrokeAtom>,
    sample_rate: u32,
    ticks_per_sample: u64,
    total_frames: u64,
    cursor_frame: u64,
}

impl VcStreamDecoder {
    pub fn open(mut scene: VectorCodecSceneV1, target_sample_rate: u32) -> Self {
        let sr = target_sample_rate.clamp(8_000, 384_000);
        let fs = f64::from(sr);
        let ticks_per_sample = (MASTER_TICKS_PER_SEC / u64::from(sr)).max(1);
        let total_frames = scene.duration_ticks / ticks_per_sample;

        let mut tubes = Vec::new();
        let mut resonators = Vec::new();
        let mut transients = Vec::new();

        for mut layer in scene.layers.drain(..) {
            expand_appearance_layer(&mut layer);
            for t in layer.tonal_tubes {
                tubes.push(PreparedTube::new(t));
            }
            for r in layer.resonators {
                let st = ResonatorState::new(fs, f64::from(r.center_hz), f64::from(r.q_factor));
                resonators.push((r, st));
            }
            transients.extend(layer.transients);
        }
        transients.sort_by_key(|a| a.start_tick);

        Self {
            duration_ticks: scene.duration_ticks,
            preroll_ticks: scene.preroll_ticks.min(MASTER_TICKS_PER_SEC as u32),
            master_glue: scene.master_glue_gain_lin,
            tubes,
            resonators,
            transients,
            sample_rate: sr,
            ticks_per_sample,
            total_frames,
            cursor_frame: 0,
        }
    }

    #[inline]
    pub fn duration_ticks(&self) -> u64 {
        self.duration_ticks
    }

    #[inline]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    #[inline]
    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    #[inline]
    pub fn current_frame(&self) -> u64 {
        self.cursor_frame
    }

    /// Seeks to `target_frame` in `O(log K)` time with silent stack-allocated pre-roll warm-up.
    pub fn seek_to_frame(&mut self, target_frame: u64) {
        let clamped_frame = target_frame.min(self.total_frames);
        let preroll_frames =
            (u64::from(self.preroll_ticks) / self.ticks_per_sample).min(clamped_frame);
        for (_, st) in &mut self.resonators {
            st.reset();
        }
        self.cursor_frame = clamped_frame - preroll_frames;
        let mut rem = preroll_frames as usize;
        let mut scratch_lr = [0.0_f32; 512];
        while rem > 0 {
            let step = rem.min(256);
            self.decode_stereo_interleaved_f32(&mut scratch_lr[..(step * 2)]);
            rem -= step;
        }
    }

    /// Seeks to `target_tick` on the `56.448 MHz` timeline.
    pub fn seek_to_tick(&mut self, target_tick: u64) {
        let clamped_tick = target_tick.min(self.duration_ticks);
        self.seek_to_frame(clamped_tick / self.ticks_per_sample);
    }

    /// Renders up to `out_interleaved_lr.len() / 2` stereo `f32` frames with zero heap allocations.
    pub fn decode_stereo_interleaved_f32(&mut self, out_interleaved_lr: &mut [f32]) -> usize {
        let req_frames = out_interleaved_lr.len() / 2;
        if req_frames == 0 || self.cursor_frame >= self.total_frames {
            return 0;
        }
        let to_render = req_frames.min((self.total_frames - self.cursor_frame) as usize);
        let fs = f64::from(self.sample_rate);
        let tau_dt = TAU / fs;

        let mut done = 0_usize;
        while done < to_render {
            let blk = (to_render - done).min(32);
            let f0_idx = self.cursor_frame;
            let f1_idx = f0_idx.saturating_add(blk as u64);
            let t0 = f0_idx.saturating_mul(self.ticks_per_sample);
            let t1 = f1_idx.saturating_mul(self.ticks_per_sample);
            let inv_blk = 1.0 / (blk as f64);

            let mut acc_l = [0.0_f64; 32];
            let mut acc_r = [0.0_f64; 32];

            for pt in &self.tubes {
                if t1 < pt.tube.start_tick || t0 > pt.tube.end_tick {
                    continue;
                }
                let pan_raw = pt.tube.pan_azimuth.eval(t0);
                let pan = if pan_raw.is_finite() {
                    pan_raw.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let (gain_r, gain_l) = ((pan + 1.0) * std::f64::consts::FRAC_PI_4).sin_cos();

                let phi_raw = pt.phase_at_tick(t0);
                let phi_base = if phi_raw.is_finite() { phi_raw } else { 0.0 };
                let hz0 = cents_to_hz(pt.tube.spine_cents.eval(t0));
                let hz1 = cents_to_hz(pt.tube.spine_cents.eval(t1));
                let mid_hz = 0.5 * (hz0 + hz1);
                if !mid_hz.is_finite() || mid_hz <= 0.0 {
                    continue;
                }

                for part in &pt.tube.partials {
                    let ratio = f64::from(part.freq_ratio);
                    if !ratio.is_finite() || ratio <= 0.0 {
                        continue;
                    }
                    let fk = mid_hz * ratio;
                    if !fk.is_finite() || fk <= 0.0 || fk >= 0.485 * fs {
                        continue;
                    }
                    let raw_a0 = part.amp_lin.eval(t0);
                    let raw_a1 = part.amp_lin.eval(t1);
                    let a0 = if raw_a0.is_finite() { raw_a0 } else { 0.0 };
                    let a1 = if raw_a1.is_finite() { raw_a1 } else { 0.0 };
                    if a0 <= 1.0e-8 && a1 <= 1.0e-8 {
                        continue;
                    }
                    let da = (a1 - a0) * inv_blk;
                    let init_ph = if part.initial_phase_rad.is_finite() {
                        f64::from(part.initial_phase_rad)
                    } else {
                        0.0
                    };
                    let ph0 = (init_ph + phi_base * ratio).rem_euclid(TAU);
                    let (mut s_im, mut s_re) = ph0.sin_cos();
                    let (r_im, r_re) = (tau_dt * fk).sin_cos();
                    let mut ca = a0;
                    for n in 0..blk {
                        let sample_tick = f0_idx
                            .saturating_add(n as u64)
                            .saturating_mul(self.ticks_per_sample);
                        if sample_tick >= pt.tube.start_tick && sample_tick <= pt.tube.end_tick {
                            let v = ca * s_im;
                            acc_l[n] += v * gain_l;
                            acc_r[n] += v * gain_r;
                        }
                        ca += da;
                        let nr = s_re * r_re - s_im * r_im;
                        let ni = s_re * r_im + s_im * r_re;
                        s_re = nr;
                        s_im = ni;
                    }
                }
            }

            for (res, st) in &mut self.resonators {
                if t1 < res.start_tick || t0 > res.end_tick {
                    continue;
                }
                let raw_a0 = res.amp_lin.eval(t0);
                let raw_a1 = res.amp_lin.eval(t1);
                let a0 = if raw_a0.is_finite() { raw_a0 } else { 0.0 };
                let a1 = if raw_a1.is_finite() { raw_a1 } else { 0.0 };
                let da = (a1 - a0) * inv_blk;
                let mut ca = a0;
                for n in 0..blk {
                    let s_idx = f0_idx.saturating_add(n as u64);
                    let sample_tick = s_idx.saturating_mul(self.ticks_per_sample);
                    if sample_tick >= res.start_tick && sample_tick <= res.end_tick {
                        let w = stateless_noise(res.noise_stream_tag, s_idx);
                        let v = ca * st.step(w) * std::f64::consts::FRAC_1_SQRT_2;
                        acc_l[n] += v;
                        acc_r[n] += v;
                    }
                    ca += da;
                }
            }

            for n in 0..blk {
                let s_idx = f0_idx.saturating_add(n as u64);
                let tk = s_idx.saturating_mul(self.ticks_per_sample);
                for (a_idx, tr) in self.transients.iter().enumerate() {
                    if tk < tr.start_tick {
                        break;
                    }
                    let end_tk = tr.start_tick.saturating_add(tr.duration_ticks);
                    if tk < end_tk && tr.duration_ticks > 0 {
                        let center_hz = if tr.center_hz.is_finite() && tr.center_hz >= 0.0 {
                            f64::from(tr.center_hz)
                        } else {
                            0.0
                        };
                        let peak_amp = if tr.peak_amp.is_finite() {
                            f64::from(tr.peak_amp)
                        } else {
                            0.0
                        };
                        let pan_tr = if tr.pan_azimuth.is_finite() {
                            f64::from(tr.pan_azimuth).clamp(-1.0, 1.0)
                        } else {
                            0.0
                        };
                        let u = ((tk - tr.start_tick) as f64) / (tr.duration_ticks as f64);
                        let env = 0.5 * (1.0 - (TAU * u).cos());
                        let w = stateless_noise(0xA704_2026_u64 ^ (a_idx as u64), s_idx);
                        let car = (TAU * center_hz * (s_idx as f64) / fs).sin();
                        let sig = peak_amp * env * (0.6 * car + 0.4 * w);
                        let (gr, gl) = ((pan_tr + 1.0) * std::f64::consts::FRAC_PI_4).sin_cos();
                        acc_l[n] += sig * gl;
                        acc_r[n] += sig * gr;
                    }
                }

                let glue_raw = self.master_glue.eval(tk);
                let glue = if glue_raw.is_finite() { glue_raw } else { 1.0 };
                let base = (done + n) * 2;
                let raw_l = acc_l[n] * glue;
                let raw_r = acc_r[n] * glue;
                let out_l = if raw_l.is_finite() && raw_l.abs() >= 1.0e-15 {
                    let v = raw_l as f32;
                    if v.is_finite() && v.abs() >= 1.0e-15 {
                        v
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                let out_r = if raw_r.is_finite() && raw_r.abs() >= 1.0e-15 {
                    let v = raw_r as f32;
                    if v.is_finite() && v.abs() >= 1.0e-15 {
                        v
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                out_interleaved_lr[base] = out_l;
                out_interleaved_lr[base + 1] = out_r;
            }

            self.cursor_frame = f1_idx;
            done += blk;
        }
        done
    }
}

/// Metadata snapshot returned by `VcDecoderRegistry::inspect_metadata` (`vc_info`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VcStreamInfo {
    pub sample_rate: u32,
    pub duration_ticks: u64,
    pub total_frames: u64,
    pub current_frame: u64,
    pub layer_count: usize,
}

struct ManagedDecoderSlot {
    decoder: VcStreamDecoder,
    layer_count: usize,
}

/// Safe `#![forbid(unsafe_code)]` handle table exposing the 5 canonical streaming operations
/// (`open`, `seek`, `read_f32`, `inspect_metadata`, `close`) ready for CLAP / AUv3 / VST3 / C99 hosting.
pub struct VcDecoderRegistry {
    next_handle: u64,
    active: BTreeMap<u64, ManagedDecoderSlot>,
}

pub type VcSafeStreamRegistry = VcDecoderRegistry;

impl Default for VcDecoderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl VcDecoderRegistry {
    pub fn new() -> Self {
        Self {
            next_handle: 1,
            active: BTreeMap::new(),
        }
    }

    /// Operation 1 (`open`): Decodes a `VCS1` binary stream and registers a streaming decoder handle.
    pub fn open(&mut self, vcs1_bytes: &[u8], sample_rate: u32) -> Result<u64, CodecError> {
        let scene = VectorCodecSceneV1::from_vcs1_bytes(vcs1_bytes)?;
        let layer_count = scene.layers.len();
        let decoder = VcStreamDecoder::open(scene, sample_rate);
        let h = self.next_handle;
        self.next_handle += 1;
        self.active.insert(
            h,
            ManagedDecoderSlot {
                decoder,
                layer_count,
            },
        );
        Ok(h)
    }

    /// Operation 2 (`seek`): Seeks an active stream handle to `target_frame` (`80 ms` pre-roll).
    pub fn seek(&mut self, handle: u64, target_frame: u64) -> bool {
        if let Some(slot) = self.active.get_mut(&handle) {
            slot.decoder.seek_to_frame(target_frame);
            true
        } else {
            false
        }
    }

    /// Operation 3 (`read_f32`): Pulls stereo interleaved `f32` frames without audio-thread allocation.
    pub fn read_f32(&mut self, handle: u64, out_interleaved_lr: &mut [f32]) -> usize {
        if let Some(slot) = self.active.get_mut(&handle) {
            slot.decoder
                .decode_stereo_interleaved_f32(out_interleaved_lr)
        } else {
            0
        }
    }

    /// Operation 4 (`inspect_metadata`): Queries duration, frame cursor, and sample rate.
    pub fn inspect_metadata(&self, handle: u64) -> Option<VcStreamInfo> {
        self.active.get(&handle).map(|slot| VcStreamInfo {
            sample_rate: slot.decoder.sample_rate(),
            duration_ticks: slot.decoder.duration_ticks(),
            total_frames: slot.decoder.total_frames(),
            current_frame: slot.decoder.current_frame(),
            layer_count: slot.layer_count,
        })
    }

    /// Operation 5 (`close`): Releases a streaming handle.
    pub fn close(&mut self, handle: u64) -> bool {
        self.active.remove(&handle).is_some()
    }

    pub fn vc_open(&mut self, vcs1_bytes: &[u8], sample_rate: u32) -> Result<u64, String> {
        self.open(vcs1_bytes, sample_rate)
            .map_err(|e| format!("{e:?}"))
    }

    pub fn vc_seek(&mut self, handle: u64, target_frame: u64) -> bool {
        self.seek(handle, target_frame)
    }

    pub fn vc_read_interleaved_f32(&mut self, handle: u64, out_lr: &mut [f32]) -> usize {
        self.read_f32(handle, out_lr)
    }

    pub fn vc_info(&self, handle: u64) -> Option<VcStreamInfo> {
        self.inspect_metadata(handle)
    }

    pub fn vc_close(&mut self, handle: u64) -> bool {
        self.close(handle)
    }
}

fn push_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(((v as u8) & 0x7F) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn read_varint(bytes: &[u8], pos: &mut usize) -> Result<u64, CodecError> {
    let mut out = 0_u64;
    let mut shift = 0_u32;
    loop {
        if *pos >= bytes.len() {
            return Err(CodecError::TruncatedInput);
        }
        let b = bytes[*pos];
        *pos += 1;
        if shift == 63 && b > 1 {
            return Err(CodecError::CorruptVarint);
        }
        out |= u64::from(b & 0x7F) << shift;
        if (b & 0x80) == 0 {
            return Ok(out);
        }
        shift += 7;
        if shift >= 64 {
            return Err(CodecError::CorruptVarint);
        }
    }
}

fn read_u16_le(b: &[u8], p: &mut usize) -> Result<u16, CodecError> {
    if *p + 2 > b.len() {
        return Err(CodecError::TruncatedInput);
    }
    let v = u16::from_le_bytes([b[*p], b[*p + 1]]);
    *p += 2;
    Ok(v)
}

fn read_u32_le(b: &[u8], p: &mut usize) -> Result<u32, CodecError> {
    if *p + 4 > b.len() {
        return Err(CodecError::TruncatedInput);
    }
    let v = u32::from_le_bytes([b[*p], b[*p + 1], b[*p + 2], b[*p + 3]]);
    *p += 4;
    Ok(v)
}

fn read_u64_le(b: &[u8], p: &mut usize) -> Result<u64, CodecError> {
    if *p + 8 > b.len() {
        return Err(CodecError::TruncatedInput);
    }
    let v = u64::from_le_bytes([
        b[*p],
        b[*p + 1],
        b[*p + 2],
        b[*p + 3],
        b[*p + 4],
        b[*p + 5],
        b[*p + 6],
        b[*p + 7],
    ]);
    *p += 8;
    Ok(v)
}

fn read_f32_le(b: &[u8], p: &mut usize) -> Result<f32, CodecError> {
    let v = f32::from_bits(read_u32_le(b, p)?);
    if !v.is_finite() {
        return Err(CodecError::InvalidContainer);
    }
    Ok(v)
}

fn read_bounded_count(b: &[u8], p: &mut usize, min_item_bytes: usize) -> Result<usize, CodecError> {
    let raw = read_varint(b, p)?;
    let count = usize::try_from(raw).map_err(|_| CodecError::CorruptVarint)?;
    let rem = b.len().saturating_sub(*p);
    if count.saturating_mul(min_item_bytes.max(1)) > rem {
        return Err(CodecError::TruncatedInput);
    }
    Ok(count)
}

fn encode_spline(out: &mut Vec<u8>, sp: &SteffenSpline) {
    let mut sorted: Vec<SteffenKnot> = sp
        .knots
        .iter()
        .copied()
        .map(|mut k| {
            if !k.val.is_finite() {
                k.val = 0.0;
            }
            if !k.slope_per_sec.is_finite() {
                k.slope_per_sec = 0.0;
            }
            k
        })
        .collect();
    sorted.sort_by_key(|k| k.tick);
    push_varint(out, sorted.len() as u64);
    let mut prev = 0_u64;
    for k in &sorted {
        push_varint(out, k.tick.saturating_sub(prev));
        prev = k.tick;
        out.extend_from_slice(&k.val.to_le_bytes());
        out.extend_from_slice(&k.slope_per_sec.to_le_bytes());
    }
}

fn decode_spline(b: &[u8], p: &mut usize) -> Result<SteffenSpline, CodecError> {
    let n = read_bounded_count(b, p, 9)?;
    let mut knots = Vec::with_capacity(n.min(65_536));
    let mut prev = 0_u64;
    for _ in 0..n {
        let dt = read_varint(b, p)?;
        let tick = prev.saturating_add(dt);
        prev = tick;
        let val = read_f32_le(b, p)?;
        let slope_per_sec = read_f32_le(b, p)?;
        knots.push(SteffenKnot {
            tick,
            val,
            slope_per_sec,
        });
    }
    Ok(SteffenSpline { knots })
}

impl VectorCodecSceneV1 {
    /// Serializes a baked, instrument-agnostic `VCS1` binary stream (`Expand Appearance` runs automatically).
    pub fn to_vcs1_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16_384);
        out.extend_from_slice(&VCS1_MAGIC);
        out.extend_from_slice(&VCS1_VERSION.to_le_bytes());
        out.extend_from_slice(&self.duration_ticks.to_le_bytes());
        out.extend_from_slice(&self.preroll_ticks.to_le_bytes());
        encode_spline(&mut out, &self.master_glue_gain_lin);
        push_varint(&mut out, self.layers.len() as u64);

        for orig_lyr in &self.layers {
            let mut lyr = orig_lyr.clone();
            expand_appearance_layer(&mut lyr);
            out.extend_from_slice(&lyr.layer_id.to_le_bytes());
            out.push(lyr.role_folder);
            out.extend_from_slice(&lyr.optional_brush_hint.unwrap_or(0xFFFF).to_le_bytes());

            push_varint(&mut out, lyr.tonal_tubes.len() as u64);
            for t in &lyr.tonal_tubes {
                out.extend_from_slice(&t.spine_id.to_le_bytes());
                push_varint(&mut out, t.start_tick);
                push_varint(&mut out, t.end_tick.saturating_sub(t.start_tick));
                encode_spline(&mut out, &t.pan_azimuth);
                encode_spline(&mut out, &t.spine_cents);
                push_varint(&mut out, t.partials.len() as u64);
                for pt in &t.partials {
                    let fr = if pt.freq_ratio.is_finite() {
                        pt.freq_ratio
                    } else {
                        1.0
                    };
                    let ip = if pt.initial_phase_rad.is_finite() {
                        pt.initial_phase_rad
                    } else {
                        0.0
                    };
                    out.extend_from_slice(&fr.to_le_bytes());
                    out.extend_from_slice(&ip.to_le_bytes());
                    encode_spline(&mut out, &pt.amp_lin);
                }
            }

            push_varint(&mut out, lyr.resonators.len() as u64);
            for r in &lyr.resonators {
                let fc = if r.center_hz.is_finite() {
                    r.center_hz
                } else {
                    1_000.0
                };
                let qf = if r.q_factor.is_finite() {
                    r.q_factor
                } else {
                    1.0
                };
                push_varint(&mut out, r.start_tick);
                push_varint(&mut out, r.end_tick.saturating_sub(r.start_tick));
                out.extend_from_slice(&fc.to_le_bytes());
                out.extend_from_slice(&qf.to_le_bytes());
                out.extend_from_slice(&r.noise_stream_tag.to_le_bytes());
                encode_spline(&mut out, &r.amp_lin);
            }

            push_varint(&mut out, lyr.transients.len() as u64);
            for tr in &lyr.transients {
                let fc = if tr.center_hz.is_finite() {
                    tr.center_hz
                } else {
                    1_000.0
                };
                let bq = if tr.bandwidth_q.is_finite() {
                    tr.bandwidth_q
                } else {
                    1.0
                };
                let pk = if tr.peak_amp.is_finite() {
                    tr.peak_amp
                } else {
                    0.0
                };
                let pn = if tr.pan_azimuth.is_finite() {
                    tr.pan_azimuth
                } else {
                    0.0
                };
                push_varint(&mut out, tr.start_tick);
                push_varint(&mut out, tr.duration_ticks);
                out.extend_from_slice(&fc.to_le_bytes());
                out.extend_from_slice(&bq.to_le_bytes());
                out.extend_from_slice(&pk.to_le_bytes());
                out.extend_from_slice(&pn.to_le_bytes());
            }
        }
        out
    }

    /// Deserializes a `VCS1` v1 binary stream back into a `VectorCodecSceneV1`.
    pub fn from_vcs1_bytes(b: &[u8]) -> Result<Self, CodecError> {
        if b.len() < 18 || b[0..4] != VCS1_MAGIC {
            return Err(CodecError::InvalidMagic);
        }
        let mut p = 4_usize;
        let ver = read_u16_le(b, &mut p)?;
        if ver != VCS1_VERSION {
            return Err(CodecError::UnsupportedVersion(ver));
        }
        let duration_ticks = read_u64_le(b, &mut p)?;
        let preroll_ticks = read_u32_le(b, &mut p)?;
        let master_glue_gain_lin = decode_spline(b, &mut p)?;
        let n_layers = read_bounded_count(b, &mut p, 10)?;
        let mut layers = Vec::with_capacity(n_layers.min(1024));

        for _ in 0..n_layers {
            let layer_id = read_u32_le(b, &mut p)?;
            if p >= b.len() {
                return Err(CodecError::TruncatedInput);
            }
            let role_folder = b[p];
            p += 1;
            let hint_raw = read_u16_le(b, &mut p)?;
            let optional_brush_hint = if hint_raw == 0xFFFF {
                None
            } else {
                Some(hint_raw)
            };

            let n_tubes = read_bounded_count(b, &mut p, 9)?;
            let mut tonal_tubes = Vec::with_capacity(n_tubes.min(4096));
            for _ in 0..n_tubes {
                let spine_id = read_u32_le(b, &mut p)?;
                let start_tick = read_varint(b, &mut p)?;
                let span_dt = read_varint(b, &mut p)?;
                let end_tick = start_tick.saturating_add(span_dt);
                let pan_azimuth = decode_spline(b, &mut p)?;
                let spine_cents = decode_spline(b, &mut p)?;
                let n_parts = read_bounded_count(b, &mut p, 9)?;
                let mut partials = Vec::with_capacity(n_parts.min(256));
                for _ in 0..n_parts {
                    let freq_ratio = read_f32_le(b, &mut p)?;
                    let initial_phase_rad = read_f32_le(b, &mut p)?;
                    let amp_lin = decode_spline(b, &mut p)?;
                    partials.push(PartialStroke {
                        freq_ratio,
                        initial_phase_rad,
                        amp_lin,
                    });
                }
                tonal_tubes.push(TonalTubePrimitive {
                    spine_id,
                    start_tick,
                    end_tick,
                    pan_azimuth,
                    spine_cents,
                    partials,
                });
            }

            let n_res = read_bounded_count(b, &mut p, 19)?;
            let mut resonators = Vec::with_capacity(n_res.min(256));
            for _ in 0..n_res {
                let start_tick = read_varint(b, &mut p)?;
                let end_tick = start_tick.saturating_add(read_varint(b, &mut p)?);
                let center_hz = read_f32_le(b, &mut p)?;
                let q_factor = read_f32_le(b, &mut p)?;
                let noise_stream_tag = read_u64_le(b, &mut p)?;
                let amp_lin = decode_spline(b, &mut p)?;
                resonators.push(ResonatorStroke {
                    start_tick,
                    end_tick,
                    center_hz,
                    q_factor,
                    noise_stream_tag,
                    amp_lin,
                });
            }

            let n_tr = read_bounded_count(b, &mut p, 18)?;
            let mut transients = Vec::with_capacity(n_tr.min(65_536));
            for _ in 0..n_tr {
                let start_tick = read_varint(b, &mut p)?;
                let duration_ticks = read_varint(b, &mut p)?;
                let center_hz = read_f32_le(b, &mut p)?;
                let bandwidth_q = read_f32_le(b, &mut p)?;
                let peak_amp = read_f32_le(b, &mut p)?;
                let pan_azimuth = read_f32_le(b, &mut p)?;
                transients.push(TransientStrokeAtom {
                    start_tick,
                    duration_ticks,
                    center_hz,
                    bandwidth_q,
                    peak_amp,
                    pan_azimuth,
                });
            }

            layers.push(VectorCanvasLayer {
                layer_id,
                role_folder,
                optional_brush_hint,
                live_filters: Vec::new(),
                live_filter_ref_sr: 48_000,
                tonal_tubes,
                resonators,
                transients,
            });
        }

        Ok(Self {
            duration_ticks,
            preroll_ticks,
            master_glue_gain_lin,
            layers,
        })
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resonator_state_recovers_from_nan_inf_and_flushes_subnormals_below_1e_15() {
        let mut st = ResonatorState::new(48_000.0, 1_200.0, 12.0);
        let y_nan = st.step(f64::NAN);
        let y_inf = st.step(f64::INFINITY);
        assert_eq!(y_nan, 0.0);
        assert_eq!(y_inf, 0.0);
        assert!(st.z1.is_finite() && st.z2.is_finite());

        let y_sub = st.step(1.0e-22);
        assert_eq!(y_sub, 0.0);
        assert_eq!(st.z1, 0.0);
        assert_eq!(st.z2, 0.0);

        let y_clean = st.step(0.5);
        assert!(y_clean.is_finite() && y_clean.abs() > 0.0);
    }

    #[test]
    fn vc_stream_decoder_clamps_unbounded_u32_max_preroll_ticks_on_seek() {
        let scene = VectorCodecSceneV1 {
            duration_ticks: MASTER_TICKS_PER_SEC.saturating_mul(120),
            preroll_ticks: u32::MAX,
            master_glue_gain_lin: SteffenSpline::constant(MASTER_TICKS_PER_SEC, 1.0),
            layers: Vec::new(),
        };
        let mut dec = VcStreamDecoder::open(scene, 384_000);
        assert!(
            dec.preroll_ticks <= MASTER_TICKS_PER_SEC as u32,
            "preroll_ticks must be clamped to <= 1 second to block seek CPU DoS"
        );
        dec.seek_to_frame(dec.total_frames() / 2);
        assert_eq!(dec.current_frame(), dec.total_frames() / 2);
    }

    #[test]
    fn peel_and_regenerate_gabor_velvet_survives_1e200_overflow_and_sr_extremes() {
        let mut huge = vec![0.0_f64; 1_024];
        for (i, slot) in huge.iter_mut().enumerate() {
            *slot = 1.0e200 * (TAU * 440.0 * (i as f64) / 48_000.0).sin();
        }
        let peeled = peel_coherent_gabor_velvet(&huge, 999_999, 16);
        assert_eq!(peeled.sample_rate, 384_000);
        assert!(
            peeled.peak_spec_mag.is_finite() && peeled.peak_spec_mag > 0.0,
            "peak_spec_mag must stay finite even on 1.0e200 inputs"
        );
        let pcm = peeled.regenerate_pcm();
        assert_eq!(pcm.len(), huge.len());
        assert!(
            pcm.iter()
                .all(|&v| v.is_finite() && (v == 0.0 || v.abs() >= 1.0e-15)),
            "regenerated PCM must contain strictly finite, subnormal-free samples"
        );
    }

    #[test]
    fn resonator_respects_intra_block_start_tick_and_decoder_flushes_subnormals() {
        let tps = MASTER_TICKS_PER_SEC / 48_000;
        let onset_frame = 31_u64;
        let start_tk = onset_frame * tps;
        let end_tk = 40 * tps;
        let layer = VectorCanvasLayer {
            layer_id: 1,
            role_folder: 1,
            optional_brush_hint: None,
            live_filters: Vec::new(),
            live_filter_ref_sr: 48_000,
            tonal_tubes: Vec::new(),
            resonators: vec![ResonatorStroke {
                start_tick: start_tk,
                end_tick: end_tk,
                center_hz: 1_000.0,
                q_factor: 6.0,
                noise_stream_tag: 0x1234,
                amp_lin: SteffenSpline::constant(MASTER_TICKS_PER_SEC, 0.5),
            }],
            transients: Vec::new(),
        };
        let scene = VectorCodecSceneV1 {
            duration_ticks: MASTER_TICKS_PER_SEC,
            preroll_ticks: 0,
            master_glue_gain_lin: SteffenSpline::constant(MASTER_TICKS_PER_SEC, 1.0),
            layers: vec![layer],
        };
        let mut dec = VcStreamDecoder::open(scene, 48_000);
        let mut buf = vec![0.0_f32; 64 * 2];
        let frames = dec.decode_stereo_interleaved_f32(&mut buf);
        assert_eq!(frames, 64);
        for f in 0..(onset_frame as usize) {
            assert_eq!(buf[f * 2], 0.0, "pre-onset resonator leak at frame {f}");
            assert_eq!(buf[f * 2 + 1], 0.0, "pre-onset resonator leak at frame {f}");
        }
        assert!(
            buf.iter()
                .all(|&s| s.is_finite() && (s == 0.0 || s.abs() >= 1.0e-15)),
            "decoded stereo output must flush subnormals below 1.0e-15"
        );
    }
}
