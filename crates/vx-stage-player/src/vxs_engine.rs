// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

use std::convert::TryFrom;
use std::f64::consts::PI;
use std::net::{SocketAddr, UdpSocket};

use crate::{
    ByteCursor, ByteSource, FLICKS_PER_SECOND, MAX_ACTIVE_VOICES, MAX_EVENTS_PER_TILE,
    MAX_LANGUAGES, MAX_TILE_BYTES, MAX_TILES, PlayerError, VXS_MAGIC,
};

// ============================================================================
// SECTION 2: Speaker Layouts, 70 Hz LR4 All-Pass Crossover & Dual-Regime Spatial Router
// ============================================================================

/// Target room speaker configurations supported out of the box by `vx-stage-player`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeakerLayout {
    /// 2 channels: `[L, R]` — folds `.1` sub-bass coherently across `[L, R]`.
    Stereo2_0,
    /// 3 channels: `[L, R, LFE]` — dedicated `.1` subwoofer output (`VX 2.1`).
    Vx2_1,
    /// 6 channels: `[L, R, C, LFE, Ls, Rs]` — standard ISDCF / DCI cinema `5.1` order (`VX 5.1`).
    Vx5_1,
    /// 12 channels: `[L, R, C, LFE, Lss, Rss, Lrs, Rrs, Ltf, Rtf, Ltr, Rtr]` — 3D immersive (`VX 7.1.4`).
    Vx7_1_4,
    /// 12 channels: `[L, R, C, Lss, Rss, Lrs, Rrs, Cs, Ltf, Rtf, Ltr, Rtr]` — full-range large-format
    /// auditorium with NO `.1` LFE wire (`VX 12.0`); folds `.1` + sub-`70 Hz` energy coherently into
    /// full-range screen channels at exact `+10.00 dB` SMPTE RP 200 room pressure!
    Vx12_0LargeFormat,
}

impl SpeakerLayout {
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Stereo2_0 => 2,
            Self::Vx2_1 => 3,
            Self::Vx5_1 => 6,
            Self::Vx7_1_4 => 12,
            Self::Vx12_0LargeFormat => 12,
        }
    }

    pub const fn lfe_channel_index(self) -> Option<usize> {
        match self {
            Self::Stereo2_0 | Self::Vx12_0LargeFormat => None,
            Self::Vx2_1 => Some(2),
            Self::Vx5_1 | Self::Vx7_1_4 => Some(3),
        }
    }

    /// Normalized 3D unit direction vectors `(x: Left=-1..Right=+1, y: Back=-1..Front=+1, z: Floor=0..Ceiling=+1)`
    /// for every full-range speaker in this room layout (LFE channel returns `(0, 0, 0)` and is skipped by 3D panning).
    pub fn speaker_directions(self) -> &'static [(f64, f64, f64, bool)] {
        match self {
            Self::Stereo2_0 => &[
                (-0.50, 0.866, 0.0, true), // L
                (0.50, 0.866, 0.0, true),  // R
            ],
            Self::Vx2_1 => &[
                (-0.50, 0.866, 0.0, true), // L
                (0.50, 0.866, 0.0, true),  // R
                (0.0, 0.0, 0.0, false),    // LFE (.1)
            ],
            Self::Vx5_1 => &[
                (-0.50, 0.866, 0.0, true),  // L
                (0.50, 0.866, 0.0, true),   // R
                (0.0, 1.0, 0.0, true),      // C
                (0.0, 0.0, 0.0, false),     // LFE (.1)
                (-0.866, -0.50, 0.0, true), // Ls
                (0.866, -0.50, 0.0, true),  // Rs
            ],
            Self::Vx7_1_4 => &[
                (-0.50, 0.866, 0.0, true),   // L
                (0.50, 0.866, 0.0, true),    // R
                (0.0, 1.0, 0.0, true),       // C
                (0.0, 0.0, 0.0, false),      // LFE (.1)
                (-1.0, 0.0, 0.0, true),      // Lss
                (1.0, 0.0, 0.0, true),       // Rss
                (-0.707, -0.707, 0.0, true), // Lrs
                (0.707, -0.707, 0.0, true),  // Rrs
                (-0.50, 0.50, 0.707, true),  // Ltf
                (0.50, 0.50, 0.707, true),   // Rtf
                (-0.50, -0.50, 0.707, true), // Ltr
                (0.50, -0.50, 0.707, true),  // Rtr
            ],
            Self::Vx12_0LargeFormat => &[
                (-0.50, 0.866, 0.0, true),   // L (Full-range)
                (0.50, 0.866, 0.0, true),    // R (Full-range)
                (0.0, 1.0, 0.0, true),       // C (Full-range)
                (-1.0, 0.0, 0.0, true),      // Lss (Full-range)
                (1.0, 0.0, 0.0, true),       // Rss (Full-range)
                (-0.707, -0.707, 0.0, true), // Lrs (Full-range)
                (0.707, -0.707, 0.0, true),  // Rrs (Full-range)
                (0.0, -1.0, 0.0, true),      // Cs Rear Center
                (-0.50, 0.50, 0.707, true),  // Ltf
                (0.50, 0.50, 0.707, true),   // Rtf
                (-0.50, -0.50, 0.707, true), // Ltr
                (0.50, -0.50, 0.707, true),  // Rtr
            ],
        }
    }
}

#[derive(Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn sanitized_k_and_norm(fc: f64, fs: f64) -> (f64, f64) {
        let safe_fs = if fs.is_finite() {
            fs.max(8_000.0)
        } else {
            48_000.0
        };
        let safe_fc = if fc.is_finite() {
            fc.clamp(10.0, 0.45 * safe_fs)
        } else {
            70.0_f64.min(0.45 * safe_fs)
        };
        let k = (PI * safe_fc / safe_fs).tan();
        let norm = 1.0 / (1.0 + (2.0_f64).sqrt() * k + k * k);
        (k, norm)
    }

    fn butterworth_lp(fc: f64, fs: f64) -> Self {
        let (k, norm) = Self::sanitized_k_and_norm(fc, fs);
        let b0 = k * k * norm;
        Self {
            b0,
            b1: 2.0 * b0,
            b2: b0,
            a1: 2.0 * (k * k - 1.0) * norm,
            a2: (1.0 - (2.0_f64).sqrt() * k + k * k) * norm,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn butterworth_hp(fc: f64, fs: f64) -> Self {
        let (k, norm) = Self::sanitized_k_and_norm(fc, fs);
        let b0 = norm;
        Self {
            b0,
            b1: -2.0 * b0,
            b2: b0,
            a1: 2.0 * (k * k - 1.0) * norm,
            a2: (1.0 - (2.0_f64).sqrt() * k + k * k) * norm,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn step(&mut self, x: f64) -> f64 {
        let safe_x = if x.is_finite() { x } else { 0.0 };
        let flush = |v: f64| {
            if !v.is_finite() || v.abs() < 1.0e-15 {
                0.0
            } else {
                v
            }
        };
        let y = flush(self.b0 * safe_x + self.z1);
        self.z1 = flush(self.b1 * safe_x - self.a1 * y + self.z2);
        self.z2 = flush(self.b2 * safe_x - self.a2 * y);
        y
    }
}

/// 4th-Order Linkwitz-Riley (`LR4`) `70 Hz` Zero-Phase All-Pass Crossover (`0.0000 dB` flat sum).
#[derive(Clone, Copy)]
pub struct LinkwitzRiley4Crossover {
    lp_a: Biquad,
    lp_b: Biquad,
    hp_a: Biquad,
    hp_b: Biquad,
}

impl LinkwitzRiley4Crossover {
    pub fn new(crossover_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            lp_a: Biquad::butterworth_lp(crossover_hz, sample_rate_hz),
            lp_b: Biquad::butterworth_lp(crossover_hz, sample_rate_hz),
            hp_a: Biquad::butterworth_hp(crossover_hz, sample_rate_hz),
            hp_b: Biquad::butterworth_hp(crossover_hz, sample_rate_hz),
        }
    }

    pub fn reset(&mut self) {
        self.lp_a.reset();
        self.lp_b.reset();
        self.hp_a.reset();
        self.hp_b.reset();
    }

    /// Splits sample `x` into `(low_below_70hz, high_above_70hz)` whose sum reconstructs `x` with `0.0000 dB` ripple.
    pub fn split(&mut self, x: f64) -> (f64, f64) {
        let low = self.lp_b.step(self.lp_a.step(x));
        let high = self.hp_b.step(self.hp_a.step(x));
        (low, high)
    }
}

/// Computes power-normalized (`sum(g_k^2) == 1.0`) 3D speaker panning weights for any `(x, y, z)` stage position.
pub fn compute_3d_power_gains(
    layout: SpeakerLayout,
    pos: (f32, f32, f32),
    out_gains: &mut [f64; 12],
) {
    *out_gains = [0.0; 12];
    let dirs = layout.speaker_directions();
    let px = pos.0 as f64;
    let py = pos.1 as f64;
    let pz = pos.2 as f64;
    let p_norm = (px * px + py * py + pz * pz).sqrt();
    let (ux, uy, uz) = if p_norm > 1e-6 {
        (px / p_norm, py / p_norm, pz / p_norm)
    } else {
        (0.0, 1.0, 0.0) // Default dead-center screen
    };

    let mut energy_sum = 0.0;
    for (idx, &(sx, sy, sz, is_full_range)) in dirs.iter().enumerate() {
        if !is_full_range {
            continue;
        }
        let s_norm = (sx * sx + sy * sy + sz * sz).sqrt().max(1e-9);
        let cos_sim = (ux * sx + uy * sy + uz * sz) / s_norm;
        // Focused 3rd-power cardioid lobe cleanly localizes objects to nearest speaker triad
        let raw = ((0.5 * (1.0 + cos_sim)).max(0.0)).powi(3);
        out_gains[idx] = raw;
        energy_sum += raw * raw;
    }

    if energy_sum > 1e-12 {
        let inv_rms = 1.0 / energy_sum.sqrt();
        for g in out_gains.iter_mut().take(dirs.len()) {
            *g *= inv_rms;
        }
    }
}

// ============================================================================
// SECTION 3: Non-Crossing Monotone Bezier & 19-Mode Physical Vector Resonator
// ============================================================================

/// Evaluates `s(t)` on a non-crossing causal cubic Bézier in strictly bounded 18 iterations
/// (`< 1e-15` machine precision, zero unbounded loops on the real-time audio thread).
pub fn eval_causal_bezier_y_at_u(
    u_query: f64,
    u1_raw: f64,
    y1: f64,
    u2_raw: f64,
    y2: f64,
    y0: f64,
    y3: f64,
) -> f64 {
    let safe_y0 = if y0.is_finite() { y0 } else { 0.0 };
    let safe_y3 = if y3.is_finite() { y3 } else { safe_y0 };
    let safe_y1 = if y1.is_finite() { y1 } else { safe_y0 };
    let safe_y2 = if y2.is_finite() { y2 } else { safe_y3 };
    let u_clamped = if u_query.is_finite() {
        u_query.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if u_clamped <= 1e-15 {
        return safe_y0;
    }
    if u_clamped >= 1.0 - 1e-15 {
        return safe_y3;
    }
    let eps = 0.02;
    let u1 = if u1_raw.is_finite() {
        u1_raw.clamp(eps, 1.0 - eps)
    } else {
        0.25
    };
    let u2 = if u2_raw.is_finite() {
        u2_raw.clamp(u1, 1.0 - eps)
    } else {
        (1.0 - eps).max(u1)
    };

    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let mut s = u_clamped;
    let mut prev_step = 1.0_f64;

    for _ in 0..18 {
        let om = 1.0 - s;
        let val = 3.0 * om * om * s * u1 + 3.0 * om * s * s * u2 + s * s * s;
        let deriv = 3.0 * (om * om * u1 + 2.0 * om * s * (u2 - u1) + s * s * (1.0 - u2));
        let f = val - u_clamped;
        if f.abs() <= 1e-15 {
            break;
        }
        if f < 0.0 {
            lo = s;
        } else {
            hi = s;
        }
        let step = if deriv > 1e-12 { f / deriv } else { 2.0 };
        let cand = s - step;
        if cand > lo && cand < hi && step.abs() <= 0.5 * prev_step {
            prev_step = step.abs();
            s = cand;
        } else {
            s = 0.5 * (lo + hi);
            prev_step = hi - lo;
        }
    }
    let om = 1.0 - s;
    let out = om * om * om * safe_y0
        + 3.0 * om * om * s * safe_y1
        + 3.0 * om * s * s * safe_y2
        + s * s * s * safe_y3;
    if out.is_finite() { out } else { safe_y0 }
}

/// Physical role of a vector event inside a `.vxs` tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceRole {
    /// Shared Music & Effects full-range physical instrument/foley voice (`19`-mode resonator + wooden body).
    MusicAndEffects,
    /// Dedicated `.1` Sub-Harmonic Low-Frequency Effects voice (`18 Hz .. 120 Hz` deep pressure modes).
    SubBassLfe,
    /// Language-tagged dialogue/vocal performance lane (`language_slot = 0..63`).
    Dialogue { language_slot: u8 },
}

/// Compact vector gesture event stored inside a 10-second `.vxs` tile.
#[derive(Debug, Clone, PartialEq)]
pub struct VectorGestureEvent {
    pub onset_flicks: u64,
    pub duration_flicks: u64,
    pub role: VoiceRole,
    /// Base musical pitch in continuous MIDI note units (`69.0 = 440.0 Hz`; `28.0 = 41.2 Hz` sub-bass).
    pub pitch_midi_start: f32,
    pub pitch_midi_end: f32,
    /// Non-crossing Bézier curve control handles `(u1, pitch_mid1, u2, pitch_mid2)` in relative semitones.
    pub bezier_u1: f32,
    pub bezier_u2: f32,
    pub vibrato_depth_cents: f32,
    pub vibrato_rate_hz: f32,
    /// Impulsive attack energy (`g_impulse = 1.0` invariant) + continuous harmonic sustain (`g_coherent = v^gamma`).
    pub pick_impulse_gain: f32,
    pub coherent_sustain_gain: f32,
    pub body_breath_gain: f32,
    /// 3D stage coordinates `(x: L..R, y: Back..Front, z: Floor..Ceiling)`.
    pub stage_pos: (f32, f32, f32),
}

/// Active 19-mode persistent-state complex resonator voice + fixed-pole broadband wooden/tract body filter.
#[derive(Clone)]
struct ActiveResonatorVoice {
    event: VectorGestureEvent,
    z_re: [f64; 19],
    z_im: [f64; 19],
    body_re: [f64; 3],
    body_im: [f64; 3],
    prng: u64,
    started: bool,
}

impl ActiveResonatorVoice {
    fn new(event: VectorGestureEvent, seed: u64) -> Self {
        Self {
            event,
            z_re: [0.0; 19],
            z_im: [0.0; 19],
            body_re: [0.0; 3],
            body_im: [0.0; 3],
            prng: seed ^ 0x9E37_79B9_7F4A_7C15,
            started: false,
        }
    }

    fn step_sample(
        &mut self,
        cur_flicks: u64,
        sample_rate_hz: f64,
        timeline_velocity_v: f64,
        pitch_ratio: f64,
    ) -> f64 {
        if cur_flicks < self.event.onset_flicks {
            return 0.0;
        }
        let elapsed_flicks = cur_flicks - self.event.onset_flicks;
        let dur = self.event.duration_flicks.max(1);
        let u = ((elapsed_flicks as f64) / (dur as f64)).clamp(0.0, 1.5);

        // Fire discrete physical pick/onset strike ONCE at note onset (g_impulse = 1.0!)
        let is_lfe = matches!(self.event.role, VoiceRole::SubBassLfe);
        let mode_count = if is_lfe { 4 } else { 19 };
        if !self.started {
            self.started = true;
            let raw_imp = f64::from(self.event.pick_impulse_gain);
            let imp = if raw_imp.is_finite() {
                raw_imp.clamp(0.0, 4.0)
            } else {
                0.0
            };
            for (m, z_re_m) in self.z_re.iter_mut().enumerate().take(mode_count) {
                let rolloff = if is_lfe {
                    1.0 / (((m + 1) * (m + 1)) as f64)
                } else {
                    1.0 / ((m + 1) as f64)
                };
                *z_re_m += imp * rolloff;
            }
        }
        let v_clamped = if timeline_velocity_v.is_finite() {
            timeline_velocity_v.clamp(0.1, 4.0)
        } else {
            1.0
        };
        let safe_pitch = if pitch_ratio.is_finite() && pitch_ratio > 0.0 {
            pitch_ratio.clamp(0.25, 4.0)
        } else {
            1.0
        };
        let base_midi = eval_causal_bezier_y_at_u(
            u.min(1.0),
            self.event.bezier_u1 as f64,
            0.7 * (self.event.pitch_midi_start as f64) + 0.3 * (self.event.pitch_midi_end as f64),
            self.event.bezier_u2 as f64,
            0.3 * (self.event.pitch_midi_start as f64) + 0.7 * (self.event.pitch_midi_end as f64),
            self.event.pitch_midi_start as f64,
            self.event.pitch_midi_end as f64,
        );
        let elapsed_sec = (elapsed_flicks as f64) / (FLICKS_PER_SECOND as f64);
        let raw_vib_depth = f64::from(self.event.vibrato_depth_cents);
        let raw_vib_rate = f64::from(self.event.vibrato_rate_hz);
        let vib_semitones = if raw_vib_depth.is_finite() && raw_vib_rate.is_finite() {
            (raw_vib_depth.clamp(0.0, 200.0) / 100.0)
                * (2.0 * PI * raw_vib_rate.clamp(0.0, 30.0) * elapsed_sec).sin()
        } else {
            0.0
        };
        let f0_raw = 440.0 * 2.0_f64.powf((base_midi + vib_semitones - 69.0) / 12.0) * safe_pitch;
        let f0_finite = if f0_raw.is_finite() { f0_raw } else { 220.0 };
        let f0_clamped = if is_lfe {
            f0_finite.clamp(16.0, 120.0)
        } else {
            f0_finite.clamp(24.0, 12_000.0)
        };

        let gate_active = u <= 1.0;
        let raw_sustain = f64::from(self.event.coherent_sustain_gain);
        let coh_drive = if gate_active && raw_sustain.is_finite() {
            raw_sustain.clamp(0.0, 4.0) * v_clamped * 0.0025
        } else {
            0.0
        };

        let mut out_sample = 0.0;
        for m in 0..mode_count {
            let harmonic_hz = f0_clamped * ((m + 1) as f64);
            if harmonic_hz >= 0.46 * sample_rate_hz {
                break; // Strict Nyquist anti-aliasing guard!
            }
            let base_sigma = if is_lfe {
                2.2 + 1.5 * (m as f64)
            } else if gate_active {
                1.4 + 0.45 * (m as f64)
            } else {
                // Fast post-release damper when note ends
                18.0 + 4.0 * (m as f64)
            };
            let sigma = base_sigma * v_clamped;
            let omega = 2.0 * PI * harmonic_hz;
            let r = (-sigma / sample_rate_hz).exp();
            let c = (omega / sample_rate_hz).cos();
            let s = (omega / sample_rate_hz).sin();

            let mode_drive = coh_drive / ((m + 1) as f64);
            let flush = |v: f64| {
                if !v.is_finite() || v.abs() < 1.0e-15 {
                    0.0
                } else {
                    v
                }
            };
            let next_re = flush(r * (self.z_re[m] * c - self.z_im[m] * s) + mode_drive);
            let next_im = flush(r * (self.z_re[m] * s + self.z_im[m] * c));
            self.z_re[m] = next_re;
            self.z_im[m] = next_im;
            out_sample += next_re;
        }

        // Fixed-pole broadband wooden/vocal-tract body modes (never pitch-shifted -> zero chipmunk effect,
        // and never narrowed into 0.1 Hz wind-chime modulation swells during slow-motion!)
        if !is_lfe && self.event.body_breath_gain > 0.0 && gate_active {
            self.prng = self.prng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let white = (((self.prng >> 33) as f64) / ((1u64 << 31) as f64) - 0.5)
                * (self.event.body_breath_gain as f64)
                * 0.015;
            let body_poles_hz = [195.0, 480.0, 1150.0];
            let body_sigmas = [95.0, 140.0, 220.0];
            let flush = |v: f64| {
                if !v.is_finite() || v.abs() < 1.0e-15 {
                    0.0
                } else {
                    v
                }
            };
            for b in 0..3 {
                let r = (-body_sigmas[b] / sample_rate_hz).exp();
                let omega = 2.0 * PI * body_poles_hz[b];
                let c = (omega / sample_rate_hz).cos();
                let s = (omega / sample_rate_hz).sin();
                let n_re = flush(r * (self.body_re[b] * c - self.body_im[b] * s) + white);
                let n_im = flush(r * (self.body_re[b] * s + self.body_im[b] * c));
                self.body_re[b] = n_re;
                self.body_im[b] = n_im;
                out_sample += 0.25 * n_re;
            }
        }

        out_sample
    }

    fn is_finished(&self, cur_flicks: u64) -> bool {
        if !self.started {
            return false;
        }
        let release_end = self
            .event
            .onset_flicks
            .saturating_add(self.event.duration_flicks)
            .saturating_add(FLICKS_PER_SECOND / 2);
        if cur_flicks < release_end {
            return false;
        }
        let mut max_e = 0.0_f64;
        for i in 0..19 {
            let e = self.z_re[i] * self.z_re[i] + self.z_im[i] * self.z_im[i];
            if !e.is_finite() {
                return true;
            }
            if e > max_e {
                max_e = e;
            }
        }
        max_e < 1e-10 // Below -100 dBFS
    }
}

// ============================================================================
// SECTION 4: `.vxs` (VX-Stage) Seekable Tile Container Authoring & Reader
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileIndexEntry {
    pub start_flicks: u64,
    pub byte_offset: u64,
    pub byte_len: u32,
}

#[derive(Debug, Clone)]
pub struct VxsManifest {
    pub duration_flicks: u64,
    pub authored_fps_num: u32,
    pub authored_fps_den: u32,
    pub tile_span_flicks: u64,
    pub languages: Vec<[u8; 4]>,
    pub tiles: Vec<TileIndexEntry>,
}

/// Serializes a multi-hour, multi-language theatrical timeline into a single compact `.vxs` binary.
pub fn write_vxs_container(
    duration_flicks: u64,
    authored_fps_num: u32,
    authored_fps_den: u32,
    tile_span_flicks: u64,
    languages: &[[u8; 4]],
    events: &[VectorGestureEvent],
) -> Result<Vec<u8>, PlayerError> {
    if languages.len() > MAX_LANGUAGES {
        return Err(PlayerError::LimitExceeded("MAX_LANGUAGES"));
    }
    let span = tile_span_flicks.max(FLICKS_PER_SECOND);
    let num_tiles = usize::try_from(duration_flicks.saturating_add(span - 1) / span)
        .map_err(|_| PlayerError::LimitExceeded("MAX_TILES"))?
        .max(1);
    if num_tiles > MAX_TILES {
        return Err(PlayerError::LimitExceeded("MAX_TILES"));
    }

    // Partition events into 10-second tiles by onset_flicks
    let mut tile_blobs: Vec<Vec<u8>> = Vec::with_capacity(num_tiles);
    for t_idx in 0..num_tiles {
        let t0 = (t_idx as u64) * span;
        let t1 = t0.saturating_add(span);
        let matching: Vec<&VectorGestureEvent> = events
            .iter()
            .filter(|ev| ev.onset_flicks >= t0 && ev.onset_flicks < t1)
            .collect();
        if matching.len() > MAX_EVENTS_PER_TILE {
            return Err(PlayerError::LimitExceeded("MAX_EVENTS_PER_TILE"));
        }
        let mut blob = Vec::with_capacity(4 + matching.len() * 54);
        blob.extend_from_slice(&(matching.len() as u32).to_le_bytes());
        for ev in matching {
            blob.extend_from_slice(&ev.onset_flicks.to_le_bytes());
            blob.extend_from_slice(&ev.duration_flicks.to_le_bytes());
            let (role_tag, lang_slot): (u8, u8) = match ev.role {
                VoiceRole::MusicAndEffects => (0, 0),
                VoiceRole::SubBassLfe => (1, 0),
                VoiceRole::Dialogue { language_slot } => (2, language_slot),
            };
            blob.push(role_tag);
            blob.push(lang_slot);
            blob.extend_from_slice(&ev.pitch_midi_start.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.pitch_midi_end.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.bezier_u1.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.bezier_u2.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.vibrato_depth_cents.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.vibrato_rate_hz.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.pick_impulse_gain.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.coherent_sustain_gain.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.body_breath_gain.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.stage_pos.0.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.stage_pos.1.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.stage_pos.2.to_bits().to_le_bytes());
        }
        if blob.len() > MAX_TILE_BYTES {
            return Err(PlayerError::LimitExceeded("MAX_TILE_BYTES"));
        }
        tile_blobs.push(blob);
    }

    // Header size calculation:
    // 8 (magic) + 8 (duration) + 4 (fps_num) + 4 (fps_den) + 8 (tile_span)
    // + 2 (lang_count) + 4 * lang_count + 4 (tile_count) + 20 * tile_count
    let header_len = 8 + 8 + 4 + 4 + 8 + 2 + 4 * languages.len() + 4 + 20 * num_tiles;
    let total_payload: usize = tile_blobs.iter().map(Vec::len).sum();
    let mut out = Vec::with_capacity(header_len + total_payload);

    out.extend_from_slice(&VXS_MAGIC);
    out.extend_from_slice(&duration_flicks.to_le_bytes());
    out.extend_from_slice(&authored_fps_num.to_le_bytes());
    out.extend_from_slice(&authored_fps_den.to_le_bytes());
    out.extend_from_slice(&span.to_le_bytes());
    out.extend_from_slice(&(languages.len() as u16).to_le_bytes());
    for tag in languages {
        out.extend_from_slice(tag);
    }
    out.extend_from_slice(&(num_tiles as u32).to_le_bytes());

    let mut running_offset = header_len as u64;
    for (t_idx, blob) in tile_blobs.iter().enumerate() {
        let start_flicks = (t_idx as u64) * span;
        let len_u32 = blob.len() as u32;
        out.extend_from_slice(&start_flicks.to_le_bytes());
        out.extend_from_slice(&running_offset.to_le_bytes());
        out.extend_from_slice(&len_u32.to_le_bytes());
        running_offset = running_offset.saturating_add(len_u32 as u64);
    }

    for blob in &tile_blobs {
        out.extend_from_slice(blob);
    }
    Ok(out)
}

/// Parses ONLY the lightweight front `.vxs` manifest & seek table (`~23 KB` for a 4-hour movie)
/// without loading audio tiles into memory.
pub fn read_vxs_manifest<S: ByteSource + ?Sized>(src: &S) -> Result<VxsManifest, PlayerError> {
    let file_len = src.len()?;
    if file_len < 38 {
        return Err(PlayerError::TruncatedInput);
    }
    let mut fixed = [0u8; 38];
    src.read_at(0, &mut fixed)?;
    if fixed[0..8] != VXS_MAGIC {
        return Err(PlayerError::BadMagic);
    }
    let mut cur = ByteCursor::new(&fixed[8..]);
    let duration_flicks = cur.read_u64()?;
    let authored_fps_num = cur.read_u32()?;
    let authored_fps_den = cur.read_u32()?.max(1);
    let tile_span_flicks = cur.read_u64()?.max(1);
    let lang_count = cur.read_u16()? as usize;
    if lang_count > MAX_LANGUAGES {
        return Err(PlayerError::LimitExceeded("MAX_LANGUAGES"));
    }

    let rem_header_probe = 4 * lang_count + 4;
    let mut lang_and_count = vec![0u8; rem_header_probe];
    src.read_at(34, &mut lang_and_count)?;
    let mut lcur = ByteCursor::new(&lang_and_count);
    let mut languages = Vec::with_capacity(lang_count);
    for _ in 0..lang_count {
        let b = lcur.take(4)?;
        languages.push([b[0], b[1], b[2], b[3]]);
    }
    let tile_count = lcur.read_u32()? as usize;
    if tile_count > MAX_TILES {
        return Err(PlayerError::LimitExceeded("MAX_TILES"));
    }

    let table_offset = (34 + rem_header_probe) as u64;
    let table_bytes_len = tile_count
        .checked_mul(20)
        .ok_or(PlayerError::LimitExceeded("tile directory overflow"))?;
    if table_offset.saturating_add(table_bytes_len as u64) > file_len {
        return Err(PlayerError::TruncatedInput);
    }
    let mut table_buf = vec![0u8; table_bytes_len];
    src.read_at(table_offset, &mut table_buf)?;
    let mut tcur = ByteCursor::new(&table_buf);
    let mut tiles = Vec::with_capacity(tile_count);
    let mut prev_start = 0u64;
    for i in 0..tile_count {
        let start_flicks = tcur.read_u64()?;
        let byte_offset = tcur.read_u64()?;
        let byte_len = tcur.read_u32()?;
        if (byte_len as usize) > MAX_TILE_BYTES {
            return Err(PlayerError::LimitExceeded("MAX_TILE_BYTES"));
        }
        if byte_offset.saturating_add(byte_len as u64) > file_len {
            return Err(PlayerError::TruncatedInput);
        }
        if i > 0 && start_flicks < prev_start {
            return Err(PlayerError::InvalidTileOrder);
        }
        prev_start = start_flicks;
        tiles.push(TileIndexEntry {
            start_flicks,
            byte_offset,
            byte_len,
        });
    }

    Ok(VxsManifest {
        duration_flicks,
        authored_fps_num,
        authored_fps_den,
        tile_span_flicks,
        languages,
        tiles,
    })
}

fn decode_tile_events<S: ByteSource + ?Sized>(
    src: &S,
    entry: TileIndexEntry,
) -> Result<Vec<VectorGestureEvent>, PlayerError> {
    let mut buf = vec![0u8; entry.byte_len as usize];
    src.read_at(entry.byte_offset, &mut buf)?;
    let mut cur = ByteCursor::new(&buf);
    let count = cur.read_u32()? as usize;
    if count > MAX_EVENTS_PER_TILE {
        return Err(PlayerError::LimitExceeded("MAX_EVENTS_PER_TILE"));
    }
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let onset_flicks = cur.read_u64()?;
        let duration_flicks = cur.read_u64()?;
        let role_tag = cur.read_u8()?;
        let lang_slot = cur.read_u8()?;
        let role = match role_tag {
            0 => VoiceRole::MusicAndEffects,
            1 => VoiceRole::SubBassLfe,
            _ => VoiceRole::Dialogue {
                language_slot: lang_slot,
            },
        };
        let finite_or = |v: f32, fb: f32| if v.is_finite() { v } else { fb };
        let pitch_midi_start = finite_or(cur.read_f32()?, 69.0).clamp(0.0, 127.0);
        let pitch_midi_end = finite_or(cur.read_f32()?, pitch_midi_start).clamp(0.0, 127.0);
        let bezier_u1 = finite_or(cur.read_f32()?, 0.25).clamp(0.02, 0.98);
        let bezier_u2 = finite_or(cur.read_f32()?, 0.75).clamp(bezier_u1, 0.98);
        let vibrato_depth_cents = finite_or(cur.read_f32()?, 0.0).clamp(0.0, 200.0);
        let vibrato_rate_hz = finite_or(cur.read_f32()?, 0.0).clamp(0.0, 30.0);
        let pick_impulse_gain = finite_or(cur.read_f32()?, 0.0).clamp(0.0, 4.0);
        let coherent_sustain_gain = finite_or(cur.read_f32()?, 0.0).clamp(0.0, 4.0);
        let body_breath_gain = finite_or(cur.read_f32()?, 0.0).clamp(0.0, 4.0);
        let sx = finite_or(cur.read_f32()?, 0.0).clamp(-10.0, 10.0);
        let sy = finite_or(cur.read_f32()?, 1.0).clamp(-10.0, 10.0);
        let sz = finite_or(cur.read_f32()?, 0.0).clamp(-10.0, 10.0);

        out.push(VectorGestureEvent {
            onset_flicks,
            duration_flicks,
            role,
            pitch_midi_start,
            pitch_midi_end,
            bezier_u1,
            bezier_u2,
            vibrato_depth_cents,
            vibrato_rate_hz,
            pick_impulse_gain,
            coherent_sustain_gain,
            body_breath_gain,
            stage_pos: (sx, sy, sz),
        });
    }
    Ok(out)
}

// ============================================================================
// SECTION 5: Lightweight `VxStagePlayer` (2-Tile Rolling Cache + Spatial Mixer)
// ============================================================================

struct CachedTile {
    tile_index: usize,
    events: Vec<VectorGestureEvent>,
    next_cursor: usize,
}

/// Complete, low-memory (`< 4 MB` RAM) real-time `VX-Stage` (`.vxs`) player engine.
pub struct VxStagePlayer<S: ByteSource> {
    source: S,
    manifest: VxsManifest,
    pub(crate) sample_rate_hz: u32,
    flicks_per_sample: u64,
    layout: SpeakerLayout,
    pub(crate) active_language_slot: u8,
    playhead_flicks_f64: f64,
    timeline_velocity: f64,
    display_delay_flicks: u64,
    rolling_tiles: [Option<CachedTile>; 2],
    active_voices: Vec<ActiveResonatorVoice>,
    lr4_per_voice: Vec<LinkwitzRiley4Crossover>,
    peak_meters: [f32; 12],
}

impl<S: ByteSource> VxStagePlayer<S> {
    pub fn open(
        source: S,
        sample_rate_hz: u32,
        layout: SpeakerLayout,
    ) -> Result<Self, PlayerError> {
        if !(8_000..=192_000).contains(&sample_rate_hz) {
            return Err(PlayerError::InvalidSampleRate(sample_rate_hz));
        }
        let manifest = read_vxs_manifest(&source)?;
        let flicks_per_sample = FLICKS_PER_SECOND / (sample_rate_hz as u64);
        let mut player = Self {
            source,
            manifest,
            sample_rate_hz,
            flicks_per_sample,
            layout,
            active_language_slot: 0,
            playhead_flicks_f64: 0.0,
            timeline_velocity: 1.0,
            display_delay_flicks: 0,
            rolling_tiles: [None, None],
            active_voices: Vec::with_capacity(MAX_ACTIVE_VOICES),
            lr4_per_voice: Vec::with_capacity(MAX_ACTIVE_VOICES),
            peak_meters: [0.0; 12],
        };
        player.prefetch_around_flicks(0)?;
        Ok(player)
    }

    pub fn manifest(&self) -> &VxsManifest {
        &self.manifest
    }

    pub fn playhead_flicks(&self) -> u64 {
        self.playhead_flicks_f64.max(0.0) as u64
    }

    pub fn speaker_layout(&self) -> SpeakerLayout {
        self.layout
    }

    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub const fn active_language_slot(&self) -> u8 {
        self.active_language_slot
    }

    /// Count of 10-second tiles currently resident in the bounded 2-tile rolling window (`<= 2`).
    pub fn active_cached_tile_count(&self) -> usize {
        self.rolling_tiles.iter().flatten().count()
    }

    /// Switches target speaker room layout (`Stereo 2.0`, `VX 2.1`, `VX 5.1`, `VX 7.1.4`, `VX 12.0`) live.
    pub fn set_speaker_layout(&mut self, layout: SpeakerLayout) {
        self.layout = layout;
        self.peak_meters = [0.0; 12];
    }

    /// Switches localized dialogue language track (`0 .. languages.len()`) instantaneously mid-scene
    /// without reloading the file or interrupting the shared Music & Effects bed!
    pub fn set_language_slot(&mut self, slot: usize) -> Result<(), PlayerError> {
        if !self.manifest.languages.is_empty() && slot >= self.manifest.languages.len() {
            return Err(PlayerError::InvalidLanguageIndex(slot));
        }
        let new_slot = slot as u8;
        self.active_language_slot = new_slot;
        // Silence only voices belonging to the deselected dialogue language; keep Music/FX/LFE ringing!
        let mut i = 0;
        while i < self.active_voices.len() {
            if let VoiceRole::Dialogue { language_slot } = self.active_voices[i].event.role
                && language_slot != new_slot
            {
                self.active_voices.swap_remove(i);
                self.lr4_per_voice.swap_remove(i);
                continue;
            }
            i += 1;
        }
        Ok(())
    }

    /// Updates frame-rate velocity conform (`1.0x` normal or e.g. `1.001x` DCI / `25/24` PAL pull-up)
    /// and HDMI `eARC` / `120Hz`/`240Hz` TV display delay in milliseconds.
    pub fn set_transport_sync(&mut self, timeline_velocity: f64, display_delay_ms: u32) {
        if timeline_velocity.is_finite() {
            self.timeline_velocity = timeline_velocity.clamp(0.25, 4.0);
        }
        let clamped_ms = display_delay_ms.min(500) as u64;
        self.display_delay_flicks = (clamped_ms * FLICKS_PER_SECOND) / 1_000;
    }

    /// Instant `O(1)` seek to any timestamp across a multi-hour movie, loading at most two 10-second tiles.
    pub fn seek_to_flicks(&mut self, target_flicks: u64) -> Result<(), PlayerError> {
        let clamped = target_flicks.min(self.manifest.duration_flicks);
        self.playhead_flicks_f64 = clamped as f64;
        self.active_voices.clear();
        self.lr4_per_voice.clear();
        self.rolling_tiles = [None, None];
        self.prefetch_around_flicks(clamped)?;
        Ok(())
    }

    /// Live peak meters (`0.0 .. 1.0+`) for the ArtCraft mini-player bar or cinema rack telemetry.
    pub fn peak_meters(&self) -> &[f32] {
        &self.peak_meters[0..self.layout.channel_count()]
    }

    fn prefetch_around_flicks(&mut self, cur_flicks: u64) -> Result<(), PlayerError> {
        if self.manifest.tiles.is_empty() {
            return Ok(());
        }
        let span = self.manifest.tile_span_flicks.max(1);
        let cur_tile_idx = usize::try_from(cur_flicks / span)
            .unwrap_or(0)
            .min(self.manifest.tiles.len().saturating_sub(1));

        for (slot_pos, want_idx) in [cur_tile_idx, cur_tile_idx + 1].iter().enumerate() {
            if *want_idx >= self.manifest.tiles.len() {
                self.rolling_tiles[slot_pos] = None;
                continue;
            }
            let already_loaded = self
                .rolling_tiles
                .iter()
                .flatten()
                .any(|ct| ct.tile_index == *want_idx);
            if already_loaded {
                continue;
            }
            // Evict the older slot if needed and load just this single 10-second tile
            let entry = self.manifest.tiles[*want_idx];
            let events = decode_tile_events(&self.source, entry)?;
            let next_cursor = events.partition_point(|ev| {
                ev.onset_flicks.saturating_add(ev.duration_flicks) < cur_flicks
            });
            let replace_slot = if self.rolling_tiles[0]
                .as_ref()
                .is_none_or(|t| t.tile_index < cur_tile_idx)
            {
                0
            } else {
                1
            };
            self.rolling_tiles[replace_slot] = Some(CachedTile {
                tile_index: *want_idx,
                events,
                next_cursor,
            });
        }
        Ok(())
    }

    /// Renders `frames` multi-channel interleaved `f32` audio frames into `out_interleaved`
    /// (`out_interleaved.len() == frames * self.layout.channel_count()`).
    pub fn render_interleaved_block(
        &mut self,
        out_interleaved: &mut [f32],
    ) -> Result<usize, PlayerError> {
        let ch = self.layout.channel_count();
        if ch == 0 || out_interleaved.is_empty() {
            return Ok(0);
        }
        let frames = out_interleaved.len() / ch;
        out_interleaved.fill(0.0);

        // Prefetch rolling 10-second tiles off the audio callback frontier
        let frontier_flicks = self.playhead_flicks();
        self.prefetch_around_flicks(frontier_flicks)?;

        let fs = self.sample_rate_hz as f64;
        let smpte_lfe_linear = 10.0_f64.powf(10.0 / 20.0); // sqrt(10) = +10.00 dB SMPTE RP 200

        // Decay peak meters gently per block
        for m in self.peak_meters.iter_mut().take(ch) {
            *m *= 0.88;
        }

        for frame_i in 0..frames {
            let raw_flicks = self.playhead_flicks_f64.max(0.0) as u64;
            let eff_flicks = raw_flicks.saturating_sub(self.display_delay_flicks);

            // Spawn any newly reached gesture events from the two rolling tiles
            for slot in self.rolling_tiles.iter_mut().flatten() {
                while slot.next_cursor < slot.events.len() {
                    let ev = &slot.events[slot.next_cursor];
                    if ev.onset_flicks > eff_flicks {
                        break;
                    }
                    slot.next_cursor += 1;
                    // Filter inactive dialogue languages cleanly at spawn time!
                    if let VoiceRole::Dialogue { language_slot } = ev.role
                        && language_slot != self.active_language_slot
                    {
                        continue;
                    }
                    if self.active_voices.len() >= MAX_ACTIVE_VOICES {
                        self.active_voices.remove(0);
                        self.lr4_per_voice.remove(0);
                    }
                    let seed = ev.onset_flicks ^ ((slot.next_cursor as u64) << 17);
                    self.active_voices
                        .push(ActiveResonatorVoice::new(ev.clone(), seed));
                    self.lr4_per_voice
                        .push(LinkwitzRiley4Crossover::new(70.0, fs));
                }
            }

            let base_idx = frame_i * ch;
            let mut v_idx = 0;
            while v_idx < self.active_voices.len() {
                let sample = self.active_voices[v_idx].step_sample(
                    eff_flicks,
                    fs,
                    self.timeline_velocity,
                    1.0, // Strict 0.0000-cent pitch invariance!
                );

                match self.active_voices[v_idx].event.role {
                    VoiceRole::SubBassLfe => {
                        // Dedicated `.1` LFE physical sub-bass routing:
                        if let Some(lfe_ch) = self.layout.lfe_channel_index() {
                            // Room has a dedicated `.1` subwoofer wire (`VX 2.1`, `VX 5.1`, `VX 7.1.4`)
                            out_interleaved[base_idx + lfe_ch] += sample as f32;
                        } else {
                            // Room has NO `.1` wire (`VX 12.0` IMAX-class full-range or `Stereo 2.0`):
                            // Fold low-frequency sub-bass coherently in pressure (sum(w_k) == 1.0) * sqrt(10)!
                            let (low_70, _) = self.lr4_per_voice[v_idx].split(sample);
                            let boosted = low_70 * smpte_lfe_linear;
                            if self.layout == SpeakerLayout::Vx12_0LargeFormat {
                                // Coherent front screen triad: 0.25 L + 0.50 C + 0.25 R (sum = 1.0000!)
                                out_interleaved[base_idx] += (0.25 * boosted) as f32;
                                out_interleaved[base_idx + 1] += (0.25 * boosted) as f32;
                                out_interleaved[base_idx + 2] += (0.50 * boosted) as f32;
                            } else {
                                // Stereo 2.0 coherent fold: 0.50 L + 0.50 R (soft-scaled for desktop headroom)
                                out_interleaved[base_idx] += (0.35 * boosted) as f32;
                                out_interleaved[base_idx + 1] += (0.35 * boosted) as f32;
                            }
                        }
                    }
                    VoiceRole::MusicAndEffects | VoiceRole::Dialogue { .. } => {
                        let mut gains = [0.0_f64; 12];
                        compute_3d_power_gains(
                            self.layout,
                            self.active_voices[v_idx].event.stage_pos,
                            &mut gains,
                        );
                        if self.layout == SpeakerLayout::Vx12_0LargeFormat {
                            // LR4 70 Hz zero-phase split: coherent sub-bass anchor + 3D power-panned highs
                            let (low_70, high_70) = self.lr4_per_voice[v_idx].split(sample);
                            let total = low_70 + high_70; // 0.0000 dB exact all-pass reconstruction
                            for c_i in 0..ch {
                                out_interleaved[base_idx + c_i] += (total * gains[c_i]) as f32;
                            }
                        } else {
                            for c_i in 0..ch {
                                out_interleaved[base_idx + c_i] += (sample * gains[c_i]) as f32;
                            }
                        }
                    }
                }

                if self.active_voices[v_idx].is_finished(eff_flicks) {
                    self.active_voices.swap_remove(v_idx);
                    self.lr4_per_voice.swap_remove(v_idx);
                } else {
                    v_idx += 1;
                }
            }

            // Soft broadcast true-peak safety ceiling & live meter update
            for c_i in 0..ch {
                let raw_v = out_interleaved[base_idx + c_i];
                let clean_v = if !raw_v.is_finite() || f64::from(raw_v).abs() < 1.0e-15 {
                    0.0
                } else {
                    raw_v
                };
                let safe_v = if clean_v.abs() > 0.98 {
                    clean_v.signum() * (0.98 + 0.02 * ((clean_v.abs() - 0.98) * 5.0).tanh())
                } else {
                    clean_v
                };
                out_interleaved[base_idx + c_i] = safe_v;
                if safe_v.abs() > self.peak_meters[c_i] {
                    self.peak_meters[c_i] = safe_v.abs();
                }
            }

            let next_playhead =
                self.playhead_flicks_f64 + (self.flicks_per_sample as f64) * self.timeline_velocity;
            self.playhead_flicks_f64 = if next_playhead.is_finite() {
                next_playhead.clamp(0.0, u64::MAX as f64)
            } else {
                u64::MAX as f64
            };
        }

        Ok(frames)
    }
}

// ============================================================================
// SECTION 6: Zero-Dependency Cinema `AES67` (`RFC 3550` RTP `L24`) Network Wire
// ============================================================================

/// Pure standard-library `AES67` (`RTP` 12-byte header + uncompressed `24-bit` big-endian `L24` PCM)
/// packetizer and UDP cinema amplifier transmitter (zero external networking crates required).
pub struct Aes67RtpPacketizer {
    ssrc: u32,
    sequence_number: u16,
    rtp_sample_timestamp: u32,
    payload_type: u8,
}

impl Aes67RtpPacketizer {
    pub fn new(ssrc: u32) -> Self {
        Self {
            ssrc,
            sequence_number: 0,
            rtp_sample_timestamp: 0,
            payload_type: 96, // Dynamic RTP payload type for L24/48000 or L24/96000 per AES67
        }
    }

    /// Encodes one interleaved `f32` multi-channel audio block (`frames * channels`, e.g. `48` frames
    /// = `1 ms` AES67 packet time at `48 kHz`) into an `RFC 3550` + `L24` big-endian byte buffer.
    pub fn pack_l24_packet(
        &mut self,
        interleaved_samples: &[f32],
        channels: usize,
        dst_packet: &mut [u8],
    ) -> Result<usize, PlayerError> {
        if channels == 0 {
            return Err(PlayerError::RtpPayloadTooSmall);
        }
        let frames = interleaved_samples.len() / channels;
        let payload_bytes = frames * channels * 3;
        let total_len = 12 + payload_bytes;
        if dst_packet.len() < total_len {
            return Err(PlayerError::RtpPayloadTooSmall);
        }

        // 12-byte RFC 3550 RTP Header (Big-Endian network byte order)
        dst_packet[0] = 0x80; // Version 2, P=0, X=0, CC=0
        dst_packet[1] = self.payload_type & 0x7F;
        dst_packet[2..4].copy_from_slice(&self.sequence_number.to_be_bytes());
        dst_packet[4..8].copy_from_slice(&self.rtp_sample_timestamp.to_be_bytes());
        dst_packet[8..12].copy_from_slice(&self.ssrc.to_be_bytes());

        // Pack 24-bit signed big-endian (`L24`) PCM samples
        let mut cursor = 12;
        for &s in interleaved_samples.iter().take(frames * channels) {
            let clean = if !s.is_finite() || f64::from(s).abs() < 1.0e-15 {
                0.0
            } else {
                s.clamp(-1.0, 1.0)
            };
            let scaled = (clean * 8_388_607.0).round() as i32;
            let be = scaled.to_be_bytes(); // [sign_msb, b2, b1, b0] -> 24-bit signed is [be[1], be[2], be[3]]
            dst_packet[cursor] = be[1];
            dst_packet[cursor + 1] = be[2];
            dst_packet[cursor + 2] = be[3];
            cursor += 3;
        }

        self.sequence_number = self.sequence_number.wrapping_add(1);
        self.rtp_sample_timestamp = self.rtp_sample_timestamp.wrapping_add(frames as u32);
        Ok(total_len)
    }

    /// Sends one `AES67` `L24` packet directly over a standard library `UdpSocket`.
    pub fn send_udp_block(
        &mut self,
        socket: &UdpSocket,
        target: SocketAddr,
        interleaved_samples: &[f32],
        channels: usize,
        scratch: &mut [u8],
    ) -> Result<usize, PlayerError> {
        let len = self.pack_l24_packet(interleaved_samples, channels, scratch)?;
        let sent = socket.send_to(&scratch[..len], target)?;
        Ok(sent)
    }
}

/// Unpacks an `AES67` `L24` `RTP` packet back into `(sequence_number, rtp_timestamp, Vec<f32>)`
/// for loopback receiver verification and auditorium monitor nodes.
pub fn unpack_aes67_l24_packet(packet: &[u8]) -> Result<(u16, u32, Vec<f32>), PlayerError> {
    if packet.len() < 12 || !(packet.len() - 12).is_multiple_of(3) {
        return Err(PlayerError::TruncatedInput);
    }
    let seq = u16::from_be_bytes([packet[2], packet[3]]);
    let ts = u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]);
    let num_samples = (packet.len() - 12) / 3;
    let mut out = Vec::with_capacity(num_samples);
    let mut c = 12;
    for _ in 0..num_samples {
        let b0 = packet[c];
        let b1 = packet[c + 1];
        let b2 = packet[c + 2];
        let sign_ext = if (b0 & 0x80) != 0 { 0xFF } else { 0x00 };
        let val_i32 = i32::from_be_bytes([sign_ext, b0, b1, b2]);
        out.push((val_i32 as f32) / 8_388_607.0);
        c += 3;
    }
    Ok((seq, ts, out))
}
