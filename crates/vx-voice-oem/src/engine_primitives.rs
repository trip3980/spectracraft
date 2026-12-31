//! VectraCraft Core Engine Primitives (`engine_primitives.rs`)
//! Harvested and generalized from `VX-Voice` v3.2 for universal music, instrument, stem, and voice
//! conditioning while preserving `VXD1` Partition-of-Unity (`65,535 == 1.0`) bit-honest invariants:
//!   1. `VxUniversalHermiteDeclipper`: Frequency- and sample-rate-invariant (`T * m0` dimensionless
//!      Hermite arch law, `128`-sample = `2.67 ms` @ `48 kHz` lookahead) full-scale (`0 dBFS` /
//!      `±1.0` -> `±1.48` float32 headroom) `C1` Cubic-Hermite crest repair + stereo-linked
//!      constant-scalar headroom trim (`0` mutations on unclipped full-scale music).
//!   2. `VxZeroPhaseCola512`: `512`-point Root-Hann (`w^2[n] + w^2[n + 256] = 1.0`) zero-phase
//!      spectral processor & exact two-way Partition-of-Unity (`stem + residual == input`,
//!      `< 1.0e-6` / `-120 dB` float error) splitter aligned directly with `VXD1`.
//!   3. `VxAcousticContentSensor`: Featherweight zero-AI classifier separating `MonophonicHumanVoice`,
//!      `PolyphonicInstrumentsOrMusic`, `PureSignalingOrSynthTone`, and `Silence` so vocal-tract
//!      stages never misfire on sustained musical chords.

use crate::oem_core::{
    vx_cos_f32, vx_sin_f32, vx_sqrt_f32, VX_FFT_HOP, VX_FFT_LEN, VX_SPECTRUM_BINS,
};
use core::f32::consts::PI;

/// Universal full-range music & voice de-clipper lookahead (`128` samples = `2.67 ms` @ `48 kHz`),
/// wide enough to span clipped bass and low-guitar half-cycles down to `110 Hz` as well as vocals.
pub const VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES: usize = 128;

// ============================================================================
// 1. Frequency-Invariant Full-Scale C1 Cubic-Hermite Crest De-Clipper
// ============================================================================

#[repr(C)]
#[derive(Clone, Debug)]
pub struct VxUniversalHermiteDeclipper {
    buf: [f32; VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES],
    write_idx: usize,
    cooldown: usize,
    local_rms_sq: f32,
    repaired_plateaus: u32,
    peak_abs_seen: f32,
}

impl Default for VxUniversalHermiteDeclipper {
    fn default() -> Self {
        Self::new()
    }
}

impl VxUniversalHermiteDeclipper {
    pub const fn new() -> Self {
        Self {
            buf: [0.0; VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES],
            write_idx: 0,
            cooldown: 0,
            local_rms_sq: 0.04,
            repaired_plateaus: 0,
            peak_abs_seen: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.buf.fill(0.0);
        self.write_idx = 0;
        self.cooldown = 0;
        self.local_rms_sq = 0.04;
        self.repaired_plateaus = 0;
        self.peak_abs_seen = 0.0;
    }

    pub const fn repaired_plateau_count(&self) -> u32 {
        self.repaired_plateaus
    }

    pub const fn peak_abs_output(&self) -> f32 {
        self.peak_abs_seen
    }

    /// Push one `f32` PCM sample and pop one sample delayed by
    /// `VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES` (`128` samples = `2.67 ms` @ `48 kHz`).
    pub fn tick(&mut self, raw_in: f32) -> f32 {
        let raw_in = if raw_in.is_finite() {
            raw_in.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let next_rms = 0.9992 * self.local_rms_sq + 0.0008 * raw_in * raw_in;
        self.local_rms_sq = if next_rms.is_finite() {
            next_rms.max(1.0e-6)
        } else {
            0.04
        };
        let rms_amp = vx_sqrt_f32(self.local_rms_sq);

        let oldest_idx = self.write_idx;
        let out_sample = self.buf[oldest_idx];
        self.buf[oldest_idx] = raw_in;
        self.write_idx = (self.write_idx + 1) % VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES;

        let out_abs = out_sample.abs();
        if out_abs > self.peak_abs_seen {
            self.peak_abs_seen = out_abs;
        }

        if self.cooldown > 0 {
            self.cooldown -= 1;
            return out_sample;
        }

        let base = self.write_idx;
        let at = |buf: &[f32; VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES], offset: usize| -> f32 {
            buf[(base + offset) % VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES]
        };

        // Anchor candidate plateau start at raw index 3 (`at(2)` is last pre-rail sample, `at(3)` is first rail sample).
        let r3 = at(&self.buf, 3);
        let sgn = r3.signum();
        let min_rail = (rms_amp * 1.38).clamp(0.26, 0.86);

        // Two-step entry slope `m0` leading into `at(3)` (frequency-tolerant down to 80 Hz @ 48/96 kHz).
        let m0 = 0.5 * (r3 - at(&self.buf, 1));
        if r3.abs() >= min_rail && m0 * sgn > 0.0025 {
            let rail_ref = r3;
            let flat_tol = (0.018 * rail_ref.abs()).max(0.008);
            let max_flat_step = (0.22 * m0.abs()).max(0.0035);

            let mut run_len = 0usize;
            let mut interior_curv_sum = 0.0f32;

            for k in 3..(VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES - 6) {
                let cur = at(&self.buf, k);
                let nxt = at(&self.buf, k + 1);
                if cur.signum() == sgn
                    && (cur - rail_ref).abs() <= flat_tol
                    && (nxt - cur).abs() <= max_flat_step
                {
                    run_len += 1;
                    if k > 3 {
                        let prv = at(&self.buf, k - 1);
                        interior_curv_sum += (nxt - 2.0 * cur + prv).abs();
                    }
                } else {
                    break;
                }
            }

            // `run_len >= 3` means at least 4 consecutive samples sit flat on `rail_ref` (`at(3)..=at(3 + run_len)`).
            if (3..=(VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES - 8)).contains(&run_len) {
                let last_rail = 3 + run_len;
                let post_rail = last_rail + 1;
                // Two-step exit slope leaving `last_rail` into `at(last_rail + 2)`.
                let m1 = 0.5 * (at(&self.buf, last_rail + 2) - at(&self.buf, last_rail));

                // Corner kink curvature at entry (`k = 3`) and exit (`k = last_rail`) vs flat interior curvature:
                // An unclipped rounded sine/instrument peak has maximum curvature right across the crest and
                // zero sharp kink at the shoulders, whereas a clipped plateau has sharp shoulder kinks and
                // near-zero interior curvature (`mean_interior_curv < 0.16 * corner_curv`).
                let entry_kink =
                    (at(&self.buf, 4) - 2.0 * at(&self.buf, 3) + at(&self.buf, 2)).abs();
                let exit_kink = (at(&self.buf, last_rail + 1) - 2.0 * at(&self.buf, last_rail)
                    + at(&self.buf, last_rail - 1))
                .abs();
                let corner_curv = 0.5 * (entry_kink + exit_kink);
                let mean_interior_curv =
                    interior_curv_sum / ((run_len.saturating_sub(1)).max(1) as f32);

                if m1 * sgn < -0.0025
                    && corner_curv > 0.0020
                    && mean_interior_curv < 0.16 * corner_curv
                {
                    // Interpolate smoothly from pre-corner anchor `n0 = 2` to post-corner anchor `n1 = post_rail`
                    // using outer untamed slopes `m0_outer` and `m1_outer` measured just outside the rail corners!
                    let m0_outer = at(&self.buf, 2) - at(&self.buf, 1);
                    let m1_outer = at(&self.buf, post_rail + 1) - at(&self.buf, post_rail);
                    let use_m0 = if m0_outer * sgn > m0 * sgn {
                        m0_outer
                    } else {
                        m0
                    };
                    let use_m1 = if m1_outer * sgn < m1 * sgn {
                        m1_outer
                    } else {
                        m1
                    };

                    let steps = post_rail - 2;
                    let span_t = steps as f32;
                    let raw_y0 = at(&self.buf, 2);
                    let raw_y1 = at(&self.buf, post_rail);
                    let y_mid_actual = at(&self.buf, 2 + steps / 2);

                    // Frequency- and sample-rate-invariant Hermite midpoint arch (`omega` cancels out of `T * m`!):
                    let hermite_mid = 0.5 * (raw_y0 + raw_y1) + 0.125 * span_t * (use_m0 - use_m1);
                    let arch_excess = (hermite_mid - y_mid_actual) * sgn;

                    if arch_excess > 0.022 * rail_ref.abs() {
                        let arch_cap =
                            (1.15 * arch_excess / (rail_ref.abs() + 1.0e-6)).clamp(0.06, 0.48);
                        let max_peak = (rail_ref.abs() * (1.0 + arch_cap)).min(1.48);
                        let peak_mag = hermite_mid.abs();
                        let tangent_scale = if peak_mag > max_peak {
                            ((max_peak - 0.5 * (raw_y0.abs() + raw_y1.abs())).max(0.01)
                                / (0.125 * span_t * (use_m0 - use_m1).abs() + 1.0e-6))
                                .clamp(0.08, 1.0)
                        } else {
                            1.0
                        };
                        let tm0 = span_t * use_m0 * tangent_scale;
                        let tm1 = span_t * use_m1 * tangent_scale;

                        for step in 1..steps {
                            let u = (step as f32) / span_t;
                            let u2 = u * u;
                            let u3 = u2 * u;
                            let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
                            let h10 = u3 - 2.0 * u2 + u;
                            let h01 = -2.0 * u3 + 3.0 * u2;
                            let h11 = u3 - u2;
                            let restored = (h00 * raw_y0 + h10 * tm0 + h01 * raw_y1 + h11 * tm1)
                                .clamp(-1.48, 1.48);
                            let slot = (base + 2 + step) % VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES;
                            self.buf[slot] = restored;
                        }
                        self.repaired_plateaus = self.repaired_plateaus.saturating_add(1);
                        self.cooldown = steps;
                    }
                }
            }
        }

        out_sample
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VxDeclipReport {
    pub repaired_plateaus: u32,
    pub true_peak_before_trim: f32,
    pub stereo_linked_headroom_gain: f32,
}

/// Probe a mono buffer with `VxUniversalHermiteDeclipper` (including the 128-sample lookahead flush)
/// to count brick-wall clipped plateaus without allocating an output waveform.
pub fn count_clipped_plateaus(samples: &[f32]) -> u32 {
    if samples.is_empty() {
        return 0;
    }
    let mut probe = VxUniversalHermiteDeclipper::new();
    for &s in samples {
        let _ = probe.tick(s);
    }
    for _ in 0..VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES {
        let _ = probe.tick(0.0);
    }
    probe.repaired_plateau_count()
}

pub fn declip_mono_latency_aligned(mono_in: &[f32], ceiling: f32) -> (Vec<f32>, VxDeclipReport) {
    if mono_in.is_empty() {
        return (
            Vec::new(),
            VxDeclipReport {
                repaired_plateaus: 0,
                true_peak_before_trim: 0.0,
                stereo_linked_headroom_gain: 1.0,
            },
        );
    }
    let safe_ceil = if ceiling.is_finite() {
        ceiling.clamp(0.50, 1.00)
    } else {
        0.985
    };
    let mut dec = VxUniversalHermiteDeclipper::new();
    let mut out = Vec::with_capacity(mono_in.len());
    let mut tick_idx = 0usize;

    for &s in mono_in {
        let y = dec.tick(s);
        if tick_idx >= VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES {
            out.push(y);
        }
        tick_idx += 1;
    }
    for _ in 0..VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES {
        let y = dec.tick(0.0);
        if tick_idx >= VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES {
            out.push(y);
        }
        tick_idx += 1;
    }

    let mut max_abs = 0.0f32;
    for &v in &out {
        if v.abs() > max_abs {
            max_abs = v.abs();
        }
    }

    let gain = if dec.repaired_plateau_count() > 0 && max_abs > safe_ceil {
        safe_ceil / max_abs
    } else {
        1.0
    };
    if gain < 1.0 {
        for v in &mut out {
            *v *= gain;
        }
    }

    (
        out,
        VxDeclipReport {
            repaired_plateaus: dec.repaired_plateau_count(),
            true_peak_before_trim: max_abs,
            stereo_linked_headroom_gain: gain,
        },
    )
}

pub fn declip_stereo_interleaved_latency_aligned(
    stereo_in: &[f32],
    ceiling: f32,
) -> (Vec<f32>, VxDeclipReport) {
    let frames = stereo_in.len() / 2;
    if frames == 0 {
        return (
            Vec::new(),
            VxDeclipReport {
                repaired_plateaus: 0,
                true_peak_before_trim: 0.0,
                stereo_linked_headroom_gain: 1.0,
            },
        );
    }
    let safe_ceil = if ceiling.is_finite() {
        ceiling.clamp(0.50, 1.00)
    } else {
        0.985
    };
    let mut dec_l = VxUniversalHermiteDeclipper::new();
    let mut dec_r = VxUniversalHermiteDeclipper::new();
    let mut out = Vec::with_capacity(frames * 2);

    let mut tick_idx = 0usize;
    for idx in 0..frames {
        let yl = dec_l.tick(stereo_in[idx * 2]);
        let yr = dec_r.tick(stereo_in[idx * 2 + 1]);
        if tick_idx >= VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES {
            out.push(yl);
            out.push(yr);
        }
        tick_idx += 1;
    }
    for _ in 0..VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES {
        let yl = dec_l.tick(0.0);
        let yr = dec_r.tick(0.0);
        if tick_idx >= VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES {
            out.push(yl);
            out.push(yr);
        }
        tick_idx += 1;
    }

    let total_repairs = dec_l
        .repaired_plateau_count()
        .saturating_add(dec_r.repaired_plateau_count());
    let mut max_abs = 0.0f32;
    for &v in &out {
        if v.abs() > max_abs {
            max_abs = v.abs();
        }
    }

    let gain = if total_repairs > 0 && max_abs > safe_ceil {
        safe_ceil / max_abs
    } else {
        1.0
    };
    if gain < 1.0 {
        for v in &mut out {
            *v *= gain;
        }
    }

    (
        out,
        VxDeclipReport {
            repaired_plateaus: total_repairs,
            true_peak_before_trim: max_abs,
            stereo_linked_headroom_gain: gain,
        },
    )
}

// ============================================================================
// 2. Zero-Phase 512-Point Root-Hann COLA Partition-of-Unity Splitter (`VXD1` Spine)
// ============================================================================

fn radix2_fft_512_exact(re: &mut [f32; VX_FFT_LEN], im: &mut [f32; VX_FFT_LEN], inverse: bool) {
    let mut j = 0usize;
    for i in 1..VX_FFT_LEN {
        let mut bit = VX_FFT_LEN >> 1;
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

    let sign = if inverse { 1.0f32 } else { -1.0f32 };
    let mut len = 2usize;
    while len <= VX_FFT_LEN {
        let half = len / 2;
        let base_ang = sign * 2.0 * PI / (len as f32);
        for k in 0..half {
            let ang = base_ang * (k as f32);
            let w_re = vx_cos_f32(ang);
            let w_im = vx_sin_f32(ang);
            let mut start = 0usize;
            while start < VX_FFT_LEN {
                let u_re = re[start + k];
                let u_im = im[start + k];
                let v_re = re[start + k + half] * w_re - im[start + k + half] * w_im;
                let v_im = re[start + k + half] * w_im + im[start + k + half] * w_re;
                re[start + k] = u_re + v_re;
                im[start + k] = u_im + v_im;
                re[start + k + half] = u_re - v_re;
                im[start + k + half] = u_im - v_im;
                start += len;
            }
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (VX_FFT_LEN as f32);
        for k in 0..VX_FFT_LEN {
            re[k] *= inv_n;
            im[k] *= inv_n;
        }
    }
}

#[repr(C)]
#[derive(Clone, Debug)]
pub struct VxZeroPhaseCola512 {
    sine_win: [f32; VX_FFT_LEN],
    in_ring: [f32; VX_FFT_LEN],
    prim_accum: [f32; VX_FFT_LEN],
    resid_accum: [f32; VX_FFT_LEN],
    prim_fifo: [f32; VX_FFT_HOP],
    resid_fifo: [f32; VX_FFT_HOP],
    pos: usize,
}

impl Default for VxZeroPhaseCola512 {
    fn default() -> Self {
        Self::new()
    }
}

impl VxZeroPhaseCola512 {
    pub fn new() -> Self {
        let mut sine_win = [0.0f32; VX_FFT_LEN];
        for (n, slot) in sine_win.iter_mut().enumerate() {
            *slot = vx_sin_f32(PI * ((n as f32) + 0.5) / (VX_FFT_LEN as f32));
        }
        Self {
            sine_win,
            in_ring: [0.0; VX_FFT_LEN],
            prim_accum: [0.0; VX_FFT_LEN],
            resid_accum: [0.0; VX_FFT_LEN],
            prim_fifo: [0.0; VX_FFT_HOP],
            resid_fifo: [0.0; VX_FFT_HOP],
            pos: 0,
        }
    }

    pub fn tick_partition_of_unity<F>(&mut self, x: f32, mut mask_fn: F) -> (f32, f32)
    where
        F: FnMut(&[f32; VX_SPECTRUM_BINS], &mut [f32; VX_SPECTRUM_BINS]),
    {
        let x = if x.is_finite() {
            x.clamp(-1.0e4, 1.0e4)
        } else {
            0.0
        };
        let hop_idx = self.pos % VX_FFT_HOP;
        let out_prim =
            if self.prim_fifo[hop_idx].is_finite() && self.prim_fifo[hop_idx].abs() >= 1.0e-15 {
                self.prim_fifo[hop_idx]
            } else {
                0.0
            };
        let out_resid =
            if self.resid_fifo[hop_idx].is_finite() && self.resid_fifo[hop_idx].abs() >= 1.0e-15 {
                self.resid_fifo[hop_idx]
            } else {
                0.0
            };

        self.in_ring[self.pos] = x;
        self.pos = (self.pos + 1) % VX_FFT_LEN;

        if self.pos.is_multiple_of(VX_FFT_HOP) {
            let mut re_p = [0.0f32; VX_FFT_LEN];
            let mut im_p = [0.0f32; VX_FFT_LEN];
            for k in 0..VX_FFT_LEN {
                let idx = (self.pos + k) % VX_FFT_LEN;
                re_p[k] = self.in_ring[idx] * self.sine_win[k];
            }
            radix2_fft_512_exact(&mut re_p, &mut im_p, false);

            let mut psd = [0.0f32; VX_SPECTRUM_BINS];
            for k in 0..VX_SPECTRUM_BINS {
                psd[k] = re_p[k] * re_p[k] + im_p[k] * im_p[k];
            }
            let mut raw_mask = [1.0f32; VX_SPECTRUM_BINS];
            mask_fn(&psd, &mut raw_mask);
            for slot in &mut raw_mask {
                *slot = if slot.is_finite() {
                    slot.clamp(0.0, 1.0)
                } else {
                    1.0
                };
            }

            let mut re_r = [0.0f32; VX_FFT_LEN];
            let mut im_r = [0.0f32; VX_FFT_LEN];

            for k in 0..VX_SPECTRUM_BINS {
                let m_sm = if k == 0 {
                    raw_mask[0]
                } else {
                    (0.25 * raw_mask[k - 1]
                        + 0.50 * raw_mask[k]
                        + 0.25 * raw_mask[(k + 1).min(VX_SPECTRUM_BINS - 1)])
                    .clamp(0.0, 1.0)
                };
                let r_sm = 1.0 - m_sm;

                let orig_re = re_p[k];
                let orig_im = im_p[k];
                re_p[k] = orig_re * m_sm;
                im_p[k] = orig_im * m_sm;
                re_r[k] = orig_re * r_sm;
                im_r[k] = orig_im * r_sm;

                if k > 0 && k < VX_SPECTRUM_BINS - 1 {
                    let mirror = VX_FFT_LEN - k;
                    re_p[mirror] = re_p[k];
                    im_p[mirror] = -im_p[k];
                    re_r[mirror] = re_r[k];
                    im_r[mirror] = -im_r[k];
                }
            }
            im_p[0] = 0.0;
            im_p[VX_SPECTRUM_BINS - 1] = 0.0;
            im_r[0] = 0.0;
            im_r[VX_SPECTRUM_BINS - 1] = 0.0;

            radix2_fft_512_exact(&mut re_p, &mut im_p, true);
            radix2_fft_512_exact(&mut re_r, &mut im_r, true);

            for k in 0..VX_FFT_LEN {
                let w = self.sine_win[k];
                self.prim_accum[k] += re_p[k] * w;
                self.resid_accum[k] += re_r[k] * w;
            }
            self.prim_fifo
                .copy_from_slice(&self.prim_accum[0..VX_FFT_HOP]);
            self.resid_fifo
                .copy_from_slice(&self.resid_accum[0..VX_FFT_HOP]);
            for k in 0..VX_FFT_HOP {
                self.prim_accum[k] = self.prim_accum[k + VX_FFT_HOP];
                self.prim_accum[k + VX_FFT_HOP] = 0.0;
                self.resid_accum[k] = self.resid_accum[k + VX_FFT_HOP];
                self.resid_accum[k + VX_FFT_HOP] = 0.0;
            }
        }

        (out_prim, out_resid)
    }
}

// ============================================================================
// 3. Featherweight Zero-AI Acoustic Content Sensor (`VxAcousticContentSensor`)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxDetectedAudioClass {
    Silence,
    PureSignalingOrSynthTone,
    MonophonicHumanVoice,
    PolyphonicInstrumentsOrMusic,
}

impl VxDetectedAudioClass {
    pub const fn badge_label(self) -> &'static str {
        match self {
            Self::Silence => "SILENCE",
            Self::PureSignalingOrSynthTone => "SIGNALING TONE",
            Self::MonophonicHumanVoice => "VOICE",
            Self::PolyphonicInstrumentsOrMusic => "POLYPHONIC MUSIC",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VxContentAnalysisReport {
    pub detected_class: VxDetectedAudioClass,
    pub active_frames: u32,
    pub dual_tone_frame_ratio: f32,
    pub sustained_chord_persistence: f32,
    pub syllabic_modulation_depth: f32,
    pub harmonic_comb_regularity: f32,
    pub recommend_universal_declipper: bool,
    pub allow_vocal_stroke_rescue: bool,
}

pub fn analyze_audio_clip_for_engine_routing(
    samples: &[f32],
    sample_rate_hz: u32,
) -> VxContentAnalysisReport {
    let safe_sr = sample_rate_hz.clamp(8_000, 96_000) as f32;
    let bin_hz = safe_sr / (VX_FFT_LEN as f32);

    let mut sine_win = [0.0f32; VX_FFT_LEN];
    for (n, slot) in sine_win.iter_mut().enumerate() {
        *slot = vx_sin_f32(PI * ((n as f32) + 0.5) / (VX_FFT_LEN as f32));
    }

    let mut probe_declip = VxUniversalHermiteDeclipper::new();
    for &s in samples {
        let _ = probe_declip.tick(s);
    }
    for _ in 0..VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES {
        let _ = probe_declip.tick(0.0);
    }
    let has_clipping = probe_declip.repaired_plateau_count() > 0;

    let k_lo = ((95.0 / bin_hz) as usize).clamp(1, 12);
    let k_tone_lo = ((280.0 / bin_hz) + 0.5) as usize;
    let k_tone_lo = k_tone_lo.clamp(3, VX_SPECTRUM_BINS - 8);
    let k_2200 = ((2_200.0 / bin_hz) as usize).clamp(k_tone_lo + 4, VX_SPECTRUM_BINS - 5);
    let k_3400 = ((3_400.0 / bin_hz) as usize).clamp(k_2200 + 2, VX_SPECTRUM_BINS - 3);

    let mut active_frames = 0u32;
    let mut tone_frames = 0u32;
    let mut comb_regular_sum = 0.0f32;
    let mut frame_energies: Vec<f32> = Vec::new();
    let mut min_bin_96 = [f32::MAX; VX_SPECTRUM_BINS];
    let mut mean_bin = [0.0f32; VX_SPECTRUM_BINS];
    let mut sustain_window_frames = 0u32;

    let mut start = 0usize;
    while start + VX_FFT_LEN <= samples.len() {
        let mut frame_sq = 0.0f32;
        let mut re = [0.0f32; VX_FFT_LEN];
        let mut im = [0.0f32; VX_FFT_LEN];
        for k in 0..VX_FFT_LEN {
            let raw_s = samples[start + k];
            let s = if raw_s.is_finite() {
                raw_s.clamp(-1.0e4, 1.0e4)
            } else {
                0.0
            };
            frame_sq += s * s;
            re[k] = s * sine_win[k];
        }
        let rms = vx_sqrt_f32(frame_sq / (VX_FFT_LEN as f32));
        if rms > 0.008 {
            active_frames += 1;
            frame_energies.push(rms);
            radix2_fft_512_exact(&mut re, &mut im, false);

            let mut psd = [0.0f32; VX_SPECTRUM_BINS];
            for k in 0..VX_SPECTRUM_BINS {
                psd[k] = re[k] * re[k] + im[k] * im[k];
            }

            sustain_window_frames += 1;
            for k in k_lo..=k_3400 {
                mean_bin[k] += psd[k];
                if psd[k] < min_bin_96[k] {
                    min_bin_96[k] = psd[k];
                }
            }

            let mut p1_bin = k_tone_lo;
            let mut p1_val = 0.0f32;
            let mut tot_band = 0.0f32;
            for (k, &pk) in psd.iter().enumerate().take(k_3400 + 1).skip(1) {
                tot_band += pk;
                if (k_tone_lo..=k_2200).contains(&k) && pk > p1_val {
                    p1_val = pk;
                    p1_bin = k;
                }
            }
            let mut p2_bin = k_tone_lo;
            let mut p2_val = 0.0f32;
            for (k, &pk) in psd.iter().enumerate().take(k_2200 + 1).skip(k_tone_lo) {
                if k.abs_diff(p1_bin) >= 2 && pk > p2_val {
                    p2_val = pk;
                    p2_bin = k;
                }
            }
            let mut c12 = 0.0f32;
            for &pk in &psd[p1_bin.saturating_sub(1)..=(p1_bin + 1).min(k_2200)] {
                c12 += pk;
            }
            if p2_val > p1_val * 0.05 {
                for (k, &pk) in psd
                    .iter()
                    .enumerate()
                    .take((p2_bin + 1).min(k_2200) + 1)
                    .skip(p2_bin.saturating_sub(1))
                {
                    if k.abs_diff(p1_bin) > 1 {
                        c12 += pk;
                    }
                }
            }
            let mut p3_val = 0.0f32;
            for (k, &pk) in psd.iter().enumerate().take(k_3400 + 1).skip(2) {
                let out1 = k.abs_diff(p1_bin) > 2;
                let out2 = p2_val <= p1_val * 0.05 || k.abs_diff(p2_bin) > 2;
                if out1 && out2 && pk > p3_val {
                    p3_val = pk;
                }
            }
            if c12 > 0.94 * (tot_band + 1.0e-9) && p3_val < 0.012 * p1_val {
                tone_frames += 1;
            }

            let mut band_peak_sum = 0.0f32;
            for k in (k_lo + 1)..k_2200 {
                if psd[k] > psd[k - 1] && psd[k] >= psd[k + 1] {
                    band_peak_sum += psd[k];
                }
            }

            let mut best_comb_capture = 0.0f32;
            let mut cand_f0 = 88.0f32;
            while cand_f0 <= 270.0 {
                let mut captured = 0.0f32;
                let mut h_idx = 1u32;
                while (h_idx as f32) * cand_f0 <= 2_200.0 {
                    let center_bin =
                        (((h_idx as f32) * cand_f0 / bin_hz).round() as usize).clamp(1, k_2200);
                    let b_lo = center_bin.saturating_sub(1);
                    let b_hi = (center_bin + 1).min(k_2200);
                    let mut local_max = 0.0f32;
                    for &pk in &psd[b_lo..=b_hi] {
                        if pk > local_max {
                            local_max = pk;
                        }
                    }
                    captured += local_max;
                    h_idx += 1;
                }
                let score = captured / (band_peak_sum + 1.0e-9);
                if score > best_comb_capture {
                    best_comb_capture = score;
                }
                cand_f0 += 6.0;
            }
            comb_regular_sum += best_comb_capture.clamp(0.0, 1.0);
        }
        start += VX_FFT_HOP;
    }

    if active_frames == 0 {
        return VxContentAnalysisReport {
            detected_class: VxDetectedAudioClass::Silence,
            active_frames: 0,
            dual_tone_frame_ratio: 0.0,
            sustained_chord_persistence: 0.0,
            syllabic_modulation_depth: 0.0,
            harmonic_comb_regularity: 0.0,
            recommend_universal_declipper: false,
            allow_vocal_stroke_rescue: false,
        };
    }

    let af = active_frames as f32;
    let tone_ratio = (tone_frames as f32) / af;
    let comb_reg = comb_regular_sum / af;

    let mut e_mean = 0.0f32;
    for &e in &frame_energies {
        e_mean += e;
    }
    e_mean /= frame_energies.len().max(1) as f32;
    let mut e_var = 0.0f32;
    for &e in &frame_energies {
        let d = e - e_mean;
        e_var += d * d;
    }
    let syll_mod = vx_sqrt_f32(e_var / (frame_energies.len().max(1) as f32)) / (e_mean + 1.0e-6);

    let mut min_sum = 0.0f32;
    let mut avg_sum = 0.0f32;
    if sustain_window_frames >= 8 {
        let inv_sf = 1.0 / (sustain_window_frames as f32);
        for k in k_lo..=k_3400 {
            if min_bin_96[k] < f32::MAX {
                min_sum += min_bin_96[k];
            }
            avg_sum += mean_bin[k] * inv_sf;
        }
    }
    let sustain_persist = (min_sum / (avg_sum + 1.0e-9)).clamp(0.0, 1.0);

    let detected_class = if tone_ratio > 0.60 {
        VxDetectedAudioClass::PureSignalingOrSynthTone
    } else if sustain_persist > 0.16 || (comb_reg < 0.64 && syll_mod < 0.28) {
        VxDetectedAudioClass::PolyphonicInstrumentsOrMusic
    } else {
        VxDetectedAudioClass::MonophonicHumanVoice
    };

    VxContentAnalysisReport {
        detected_class,
        active_frames,
        dual_tone_frame_ratio: tone_ratio,
        sustained_chord_persistence: sustain_persist,
        syllabic_modulation_depth: syll_mod,
        harmonic_comb_regularity: comb_reg,
        recommend_universal_declipper: has_clipping,
        allow_vocal_stroke_rescue: matches!(
            detected_class,
            VxDetectedAudioClass::MonophonicHumanVoice
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth_syllabic_voice(sr: u32, f0_base: f32) -> Vec<f32> {
        let n_tot = (sr as usize) * 2;
        let mut out = Vec::with_capacity(n_tot);
        let mut phase = 0.0f32;
        for n in 0..n_tot {
            let t = (n as f32) / (sr as f32);
            // Syllabic speech cadence with consonant micro-closures so syllabic modulation matches human speech.
            let gate = ((PI * 3.2 * t).sin().max(0.0)).powf(0.8);
            let f0 = f0_base * (1.0 + 0.05 * (2.0 * PI * 1.4 * t).sin());
            phase = (phase + f0 / (sr as f32)).fract();
            let mut s = 0.0f32;
            let mut h = 1u32;
            while (h as f32) * f0 <= 3_200.0 && h <= 20 {
                s += (0.32 / (h as f32).powf(0.85)) * (2.0 * PI * (h as f32) * phase).sin();
                h += 1;
            }
            out.push(s * gate);
        }
        out
    }

    #[test]
    fn unclipped_full_scale_music_passes_with_exact_bit_identity() {
        let sr = 48_000.0f32;
        let mut mix = Vec::with_capacity(9_600);
        for n in 0..9_600 {
            let t = (n as f32) / sr;
            let env = (-3.5 * (t % 0.25)).exp();
            let s = 0.30 * (2.0 * PI * 110.0 * t).sin()
                + 0.24 * (2.0 * PI * 277.18 * t).sin()
                + 0.20 * (2.0 * PI * 329.63 * t).sin()
                + 0.20 * env * (2.0 * PI * 880.0 * t).sin();
            mix.push(s.clamp(-0.95, 0.95));
        }
        let (out, rep) = declip_mono_latency_aligned(&mix, 0.985);
        assert_eq!(rep.repaired_plateaus, 0);
        assert_eq!(rep.stereo_linked_headroom_gain, 1.0);
        assert_eq!(out.len(), mix.len());
        for (a, b) in mix.iter().zip(out.iter()) {
            assert!(
                (a - b).abs() < 1.0e-7,
                "Expected exact sample identity, got {a} vs {b}"
            );
        }
    }

    #[test]
    fn zero_dbfs_brickwall_clipped_music_recovers_crests_and_cuts_distortion_over_6db() {
        let sr = 48_000.0f32;
        let mut true_master = Vec::with_capacity(36_000);
        let mut clipped_master = Vec::with_capacity(36_000);
        for n in 0..36_000 {
            let t = (n as f32) / sr;
            let beat = ((PI * 6.0 * t).sin().abs()).powf(1.8);
            let s = beat
                * (0.92 * (2.0 * PI * 196.0 * t).sin()
                    - 0.26 * (2.0 * PI * 392.0 * t).cos()
                    - 0.14 * (2.0 * PI * 588.0 * t).sin());
            true_master.push(s);
            clipped_master.push(s.clamp(-0.98, 0.98));
        }

        let mut dec = VxUniversalHermiteDeclipper::new();
        let mut raw_reconstructed = Vec::with_capacity(clipped_master.len());
        for (idx, &s) in clipped_master.iter().enumerate() {
            let y = dec.tick(s);
            if idx >= VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES {
                raw_reconstructed.push(y);
            }
        }
        for _ in 0..VX_UNIVERSAL_DECLIP_LOOKAHEAD_SAMPLES {
            raw_reconstructed.push(dec.tick(0.0));
        }
        assert!(
            dec.repaired_plateau_count() >= 10,
            "Expected >= 10 repaired 0 dBFS plateaus, got {}",
            dec.repaired_plateau_count()
        );
        assert!(
            dec.peak_abs_output() > 1.08,
            "Expected true peak > 1.08 above 0.98 rail, got {}",
            dec.peak_abs_output()
        );
        assert_eq!(
            count_clipped_plateaus(&clipped_master),
            dec.repaired_plateau_count()
        );

        let mut mse_clipped = 0.0f64;
        let mut mse_reconstructed = 0.0f64;
        for i in 200..35_500 {
            let err_c = f64::from(true_master[i] - clipped_master[i]);
            let err_r = f64::from(true_master[i] - raw_reconstructed[i]);
            mse_clipped += err_c * err_c;
            mse_reconstructed += err_r * err_r;
        }
        let improvement_db = 10.0 * (mse_clipped / mse_reconstructed.max(1.0e-12)).log10();
        assert!(
            improvement_db > 6.0,
            "Expected > 6.0 dB clipping-error reduction on 0 dBFS music, got {improvement_db:.2} dB"
        );

        let (trimmed, rep) = declip_mono_latency_aligned(&clipped_master, 0.985);
        assert!(rep.stereo_linked_headroom_gain < 1.0);
        for &v in &trimmed {
            assert!(v.abs() <= 0.98501);
        }
    }

    #[test]
    fn stereo_interleaved_declipper_locks_lr_balance_with_zero_image_shift() {
        let frames = 6_000usize;
        let sr = 48_000.0f32;
        let mut stereo = Vec::with_capacity(frames * 2);
        for n in 0..frames {
            let t = (n as f32) / sr;
            let l_raw = 1.28 * (2.0 * PI * 220.0 * t).sin();
            let r_raw = 0.25 * (2.0 * PI * 330.0 * t).sin();
            stereo.push(l_raw.clamp(-0.98, 0.98));
            stereo.push(r_raw);
        }
        let (out, rep) = declip_stereo_interleaved_latency_aligned(&stereo, 0.985);
        assert!(rep.repaired_plateaus > 5);
        assert!(rep.stereo_linked_headroom_gain < 1.0);

        let g = rep.stereo_linked_headroom_gain;
        for n in 200..(frames - 200) {
            let r_in = stereo[n * 2 + 1];
            let r_out = out[n * 2 + 1];
            assert!(
                (r_out - r_in * g).abs() < 1.0e-6,
                "Stereo link broken at frame {n}: {r_out} vs {}",
                r_in * g
            );
        }
    }

    #[test]
    fn zero_phase_cola_512_preserves_exact_vxd1_partition_of_unity() {
        let sr = 48_000.0f32;
        let n_tot = 12_000usize;
        let mut input = Vec::with_capacity(n_tot);
        for n in 0..n_tot {
            let t = (n as f32) / sr;
            let transient = if (n % 1700) < 24 { 0.45 } else { 0.0 };
            let s = 0.25 * (2.0 * PI * 145.0 * t).sin()
                + 0.18 * (2.0 * PI * 1_120.0 * t).sin()
                + 0.12 * (2.0 * PI * 4_600.0 * t).cos()
                + transient;
            input.push(s);
        }

        let mut cola = VxZeroPhaseCola512::new();
        let mut hop_counter = 0u32;
        let mut max_sum_err = 0.0f32;

        for (idx, &x) in input.iter().enumerate() {
            let (prim, resid) = cola.tick_partition_of_unity(x, |_psd, mask| {
                hop_counter += 1;
                let sweep = ((hop_counter as f32) * 0.37).sin() * 0.5 + 0.5;
                for (k, m) in mask.iter_mut().enumerate() {
                    *m = ((k as f32 / 256.0) * sweep + 0.15).clamp(0.0, 1.0);
                }
            });
            if idx >= VX_FFT_LEN + VX_FFT_HOP {
                let expected = input[idx - VX_FFT_LEN];
                let err = (prim + resid - expected).abs();
                if err > max_sum_err {
                    max_sum_err = err;
                }
            }
        }
        assert!(
            max_sum_err < 1.0e-6,
            "Partition-of-Unity error exceeded IEEE-754 floor: {max_sum_err}"
        );
    }

    #[test]
    fn acoustic_content_sensor_separates_real_speech_sustained_chords_and_selcal_tones() {
        let male = synth_syllabic_voice(48_000, 118.0);
        let fem = synth_syllabic_voice(48_000, 216.0);
        let rep_m = analyze_audio_clip_for_engine_routing(&male, 48_000);
        let rep_f = analyze_audio_clip_for_engine_routing(&fem, 48_000);
        assert_eq!(
            rep_m.detected_class,
            VxDetectedAudioClass::MonophonicHumanVoice
        );
        assert!(rep_m.allow_vocal_stroke_rescue);
        assert_eq!(rep_m.detected_class.badge_label(), "VOICE");
        assert_eq!(
            rep_f.detected_class,
            VxDetectedAudioClass::MonophonicHumanVoice
        );
        assert!(rep_f.allow_vocal_stroke_rescue);

        let sr = 48_000u32;
        let mut chord = Vec::with_capacity(48_000);
        for n in 0..48_000 {
            let t = (n as f32) / (sr as f32);
            let s = 0.16 * (2.0 * PI * 220.0 * t).sin()
                + 0.15 * (2.0 * PI * 277.18 * t).sin()
                + 0.14 * (2.0 * PI * 329.63 * t).sin()
                + 0.10 * (2.0 * PI * 554.37 * t).sin()
                + 0.08 * (2.0 * PI * 659.25 * t).sin()
                + 0.06 * (2.0 * PI * 830.61 * t).sin();
            chord.push(s);
        }
        let rep_chord = analyze_audio_clip_for_engine_routing(&chord, sr);
        assert_eq!(
            rep_chord.detected_class,
            VxDetectedAudioClass::PolyphonicInstrumentsOrMusic
        );
        assert!(!rep_chord.allow_vocal_stroke_rescue);
        assert_eq!(rep_chord.detected_class.badge_label(), "POLYPHONIC MUSIC");

        let mut selcal = Vec::with_capacity(24_000);
        for n in 0..24_000 {
            let t = (n as f32) / (sr as f32);
            selcal.push(0.25 * (2.0 * PI * 312.6 * t).sin() + 0.25 * (2.0 * PI * 716.1 * t).sin());
        }
        let rep_tone = analyze_audio_clip_for_engine_routing(&selcal, sr);
        assert_eq!(
            rep_tone.detected_class,
            VxDetectedAudioClass::PureSignalingOrSynthTone
        );
        assert!(!rep_tone.allow_vocal_stroke_rescue);
        assert_eq!(rep_tone.detected_class.badge_label(), "SIGNALING TONE");
    }

    #[test]
    fn short_sub_128_frame_buffers_flush_full_lookahead_without_zero_wipe() {
        let mut short_sine = [0.0_f32; 64];
        for (n, slot) in short_sine.iter_mut().enumerate() {
            *slot = 0.75 * (2.0 * PI * 750.0 * ((n + 4) as f32) / 48_000.0).sin();
        }
        let (out_m, rep_m) = declip_mono_latency_aligned(&short_sine, 0.985);
        assert_eq!(out_m.len(), 64);
        assert_eq!(rep_m.repaired_plateaus, 0);
        for (a, b) in short_sine.iter().zip(out_m.iter()) {
            assert!((a - b).abs() < 1.0e-7);
        }

        let short_plateau = [0.75_f32; 64];
        assert_eq!(count_clipped_plateaus(&short_plateau), 1);
        let (out_p, rep_p) = declip_mono_latency_aligned(&short_plateau, 0.985);
        assert_eq!(out_p.len(), 64);
        assert_eq!(rep_p.repaired_plateaus, 1);
        assert!(out_p[32] > 0.75);

        let mut short_stereo = Vec::with_capacity(128);
        for &s in &short_sine {
            short_stereo.push(s);
            short_stereo.push(-0.6 * s);
        }
        let (out_s, rep_s) = declip_stereo_interleaved_latency_aligned(&short_stereo, 0.985);
        assert_eq!(out_s.len(), 128);
        assert_eq!(rep_s.repaired_plateaus, 0);
        assert!((out_s[0] - short_sine[0]).abs() < 1.0e-7);
        assert!((out_s[1] + 0.6 * short_sine[0]).abs() < 1.0e-7);
    }
}
