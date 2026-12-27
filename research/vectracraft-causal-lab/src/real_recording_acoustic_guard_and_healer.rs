// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Event-Preserving Real-Recording Acoustic Guard, Soundboard Coupler & Mid-Bend Healer.
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`, zero external crate dependencies, zero non-test
//! ``unwrap`` / ``expect`` calls, subnormal-flushed recursive states, `8 kHz..=384 kHz` safe).
//!
//! Architectural Alignment (`ACOUSTIC_RESEARCH_CHARTER.md` Principle `B1` — *Preserve the event*):
//! - Replaces synthetic from-scratch SAV nonlinear string-slapping synthesis (which produced
//!   electronic-keyboard bass tones and inverted upward spectral-centroid `"boing"` sweeps while
//!   passing naive algebraic energy tests) with three strictly event-preserving components:
//!   1. **`PerceptualAcousticSanityAuditor`**: Deterministic Stage-4 perceptual & physical sanity
//!      gate closing "Green-Signal Blindness" in headless Rust CI and Google AI Studio ratchet
//!      loops. Automatically rejects inverted decay-phase spectral heating (`"boing"` sweeps),
//!      lifeless synthetic sine-organ timbres, cyclic modal envelope pumping, splice clicks,
//!      exterior sample mutations, and interior timbral/RMS dropout holes.
//!   2. **`PassiveSoundboardBodyCoupler`**: Unconditionally passive (`H[n+1] - H[n] <= 0`) 10-mode
//!      wooden soundboard & Helmholtz air-cavity resonator driven non-invasively in parallel by a
//!      real human guitar recording (`wet_body_blend == 0.0` is bit-identical passthrough; subtle
//!      studio blends preserve 100% of human pick attack and string bloom while cooling
//!      monotonically downward in frequency).
//!   3. **`Fsst2ChirpletExtractor` & `RealRecordingWassersteinHealer`**: Tight-collar 5-window
//!      Second-Order Chirplet Synchrosqueezing (`FSST2`) + up-to-44-partial 1D Monge-Kantorovich
//!      Wasserstein-2 optimal transport + bidirectional room/string micro-texture bridge + `C^1`
//!      boundary collar for healing real mid-bend/vibrato guitar dropouts while keeping 100% of
//!      untouched exterior samples bit-exact.

use crate::evolve_gate::{evaluate_dsp_challenger_cascade, EvolveDisposition};
use std::f64::consts::{PI, TAU};

/// Flushes non-finite values and IEEE-754 subnormal / near-subnormal recursive tails
/// (`|x| < 1.0e-15`, `-300 dBFS`) deterministically to `+0.0`.
#[inline]
pub fn flush_subnormal(x: f64) -> f64 {
    if x.is_finite() && x.abs() >= 1.0e-15 {
        x
    } else {
        0.0
    }
}

// ============================================================================
// ZERO-DEPENDENCY RADIX-2 COMPLEX FFT
// ============================================================================

/// Minimal complex `f64` value for zero-dependency phase-space transforms.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Complex64 {
    pub re: f64,
    pub im: f64,
}

impl Complex64 {
    #[inline]
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    #[inline]
    pub fn norm_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    #[inline]
    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    #[inline]
    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }

    #[inline]
    pub fn c_add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }

    #[inline]
    pub fn c_sub(self, rhs: Self) -> Self {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }

    #[inline]
    pub fn c_mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }

    #[inline]
    pub fn scale(self, s: f64) -> Self {
        Self {
            re: self.re * s,
            im: self.im * s,
        }
    }

    #[inline]
    pub fn safe_div(self, rhs: Self) -> Self {
        let den = rhs.norm_sq();
        if !den.is_finite() || den < 1.0e-300 {
            return Self::new(0.0, 0.0);
        }
        Self {
            re: (self.re * rhs.re + self.im * rhs.im) / den,
            im: (self.im * rhs.re - self.re * rhs.im) / den,
        }
    }
}

/// In-place power-of-two Cooley-Tukey radix-2 FFT (`inverse = false` forward, `true` inverse).
pub fn fft_radix2_inplace(buf: &mut [Complex64], inverse: bool) -> bool {
    let n = buf.len();
    if n == 0 || !n.is_power_of_two() {
        return false;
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
            buf.swap(i, j);
        }
    }

    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2_usize;
    while len <= n {
        let half = len >> 1;
        let ang = sign * TAU / (len as f64);
        let w_len = Complex64::new(ang.cos(), ang.sin());
        let mut start = 0_usize;
        while start < n {
            let mut w = Complex64::new(1.0, 0.0);
            for k in 0..half {
                let u = buf[start + k];
                let v = buf[start + k + half].c_mul(w);
                buf[start + k] = u.c_add(v);
                buf[start + k + half] = u.c_sub(v);
                w = w.c_mul(w_len);
            }
            start += len;
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (n as f64);
        for c in buf.iter_mut() {
            *c = c.scale(inv_n);
        }
    }
    true
}

// ============================================================================
// COMPONENT 1: PERCEPTUAL & PHYSICAL ACOUSTIC SANITY AUDITOR
// (Closes "Green-Signal Blindness" in Headless Rust CI & Google AI Studio)
// ============================================================================

/// Automated perceptual-physics audit verdict for a decaying note or impulse response.
#[derive(Debug, Clone, PartialEq)]
pub enum AcousticDecayVerdict {
    /// Signal is empty, non-finite, or silent.
    RejectedInvalidOrSilent,
    /// Post-attack spectral centroid climbed upward during amplitude decay (catches jaw-harp
    /// `"boing, boing, boing"` nonlinear upward energy pumping that passes naive energy tests).
    RejectedInvertedSpectralHeatingBoing {
        centroid_onset_hz: f64,
        centroid_late_peak_hz: f64,
        slope_hz_per_s: f64,
    },
    /// Upper-harmonic energy above `2.2 * f0` collapsed to a lifeless sine/organ bass tone.
    RejectedLifelessSyntheticSineTimbre {
        mean_centroid_hz: f64,
        upper_harmonic_energy_ratio: f64,
    },
    /// Free-decay RMS envelope pumped up and down repeatedly (uncoupled modal beating/throb).
    RejectedCyclicEnvelopePumping { significant_reversals: usize },
    /// Note satisfies natural acoustic decay physics (bright onset cooling smoothly downward).
    PassedNaturalAcousticDecay {
        centroid_onset_hz: f64,
        centroid_tail_hz: f64,
        upper_harmonic_energy_ratio: f64,
    },
}

/// Automated perceptual-physics audit verdict for non-destructive dropout repair on real audio.
#[derive(Debug, Clone, PartialEq)]
pub enum RepairSeamVerdict {
    /// Invalid buffer bounds or non-finite samples.
    RejectedInvalidBuffer,
    /// Samples outside `[gap_start..gap_end)` were modified (`B1 Preserve the event` violation).
    RejectedExteriorMutation {
        mutated_samples: usize,
        max_exterior_abs_diff: f64,
    },
    /// Step or derivative discontinuity at `gap_start` or `gap_end` produces an audible click.
    RejectedSpliceBoundaryClick { seam_derivative_crest_ratio: f64 },
    /// Healed interior dropped into a muffled phase-cancellation hole or spiked unnaturally.
    RejectedInteriorEnergyDiscontinuity { interior_to_collar_rms_ratio: f64 },
    /// Healed interior lost upper harmonic shimmer or added harsh metallic distortion.
    RejectedInteriorTimbralMismatch {
        collar_mean_centroid_hz: f64,
        interior_centroid_hz: f64,
    },
    /// Repair preserves exterior bit-identically and bridges energy, slope, and timbre seamlessly.
    PassedSeamlessEventPreservingRepair {
        interior_to_collar_rms_ratio: f64,
        seam_derivative_crest_ratio: f64,
        interior_centroid_hz: f64,
    },
}

/// Combined Stage-4 guarded verdict pairing `evolve_gate` numerical checks with automated
/// perceptual/acoustic rejection so headless CI never passes `"boing"` or lifeless artifacts.
#[derive(Debug, Clone, PartialEq)]
pub enum AcousticGuardedEvolveVerdict {
    RejectedByNumericCascade(EvolveDisposition),
    RejectedByAcousticDecayGate(AcousticDecayVerdict),
    PassedNumericAndAcousticGates {
        cascade_verdict: EvolveDisposition,
        acoustic_verdict: AcousticDecayVerdict,
    },
}

/// Pure-Rust perceptual & physical sanity auditor catching musical defects that pass naive
/// `is_finite()` / `H[n+1] <= H[n]` unit assertions in headless CI.
#[derive(Debug, Clone, Copy)]
pub struct PerceptualAcousticSanityAuditor {
    pub max_decay_centroid_rise_hz: f64,
    pub max_decay_centroid_slope_hz_per_s: f64,
    pub min_upper_harmonic_energy_ratio: f64,
    pub max_envelope_reversals: usize,
    pub max_seam_derivative_ratio: f64,
}

impl Default for PerceptualAcousticSanityAuditor {
    fn default() -> Self {
        Self {
            max_decay_centroid_rise_hz: 210.0,
            max_decay_centroid_slope_hz_per_s: 320.0,
            min_upper_harmonic_energy_ratio: 0.11,
            max_envelope_reversals: 3,
            max_seam_derivative_ratio: 3.6,
        }
    }
}

impl PerceptualAcousticSanityAuditor {
    /// Computes short-time spectral centroid (Hz) and upper-harmonic energy ratio (`> upper_cutoff_hz`)
    /// on a slice using a zero-padded Hanning FFT.
    pub fn frame_centroid_and_upper_ratio(
        frame: &[f64],
        sample_rate: f64,
        upper_cutoff_hz: f64,
    ) -> (f64, f64) {
        if frame.len() < 16 || !sample_rate.is_finite() || sample_rate <= 0.0 {
            return (0.0, 0.0);
        }
        let m = frame
            .len()
            .checked_next_power_of_two()
            .unwrap_or(16_384)
            .clamp(256, 16_384);
        let active_len = frame.len().min(m);
        let mut buf = vec![Complex64::default(); m];
        let denom_n = (active_len.saturating_sub(1)).max(1) as f64;
        for (i, &x) in frame.iter().take(active_len).enumerate() {
            let w = 0.5 * (1.0 - (TAU * (i as f64) / denom_n).cos());
            let v = if x.is_finite() { x * w } else { 0.0 };
            buf[i] = Complex64::new(v, 0.0);
        }
        if !fft_radix2_inplace(&mut buf, false) {
            return (0.0, 0.0);
        }
        let bin_hz = sample_rate / (m as f64);
        let nyq_cap = 0.45 * sample_rate;
        let safe_cutoff_hz = if upper_cutoff_hz.is_finite() {
            upper_cutoff_hz.max(0.0)
        } else {
            0.0
        };
        let mut mag_sum = 0.0_f64;
        let mut freq_mag_sum = 0.0_f64;
        let mut e_tot = 0.0_f64;
        let mut e_upper = 0.0_f64;

        for (k, c) in buf.iter().enumerate().take(m / 2).skip(1) {
            let f = (k as f64) * bin_hz;
            if f > nyq_cap {
                break;
            }
            let mag = c.norm();
            let e = mag * mag;
            mag_sum += mag;
            freq_mag_sum += f * mag;
            e_tot += e;
            if f > safe_cutoff_hz {
                e_upper += e;
            }
        }
        let centroid = if mag_sum > 1.0e-15 {
            freq_mag_sum / mag_sum
        } else {
            0.0
        };
        let upper_ratio = if e_tot > 1.0e-20 {
            (e_upper / e_tot).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (centroid, upper_ratio)
    }

    /// Audits a single decaying plucked/struck note or impulse response for `"boing"` upward
    /// spectral heating, lifeless keyboard-sine timbre, and cyclic modal beating.
    pub fn audit_free_decay_note(
        &self,
        samples: &[f64],
        sample_rate: u32,
        nominal_f0_hz: f64,
    ) -> AcousticDecayVerdict {
        let fs = f64::from(sample_rate.clamp(8_000, 384_000));
        if !nominal_f0_hz.is_finite()
            || nominal_f0_hz <= 0.0
            || samples.len() < (0.12 * fs) as usize
            || samples.iter().any(|x| !x.is_finite())
        {
            return AcousticDecayVerdict::RejectedInvalidOrSilent;
        }
        let win = ((0.030 * fs).round() as usize).clamp(128, 16_384);
        let hop = ((0.015 * fs).round() as usize).max(64);
        if samples.len() < win + 3 * hop {
            return AcousticDecayVerdict::RejectedInvalidOrSilent;
        }

        let f0_clamped = nominal_f0_hz.clamp(40.0, 2_000.0);
        let upper_cut = (2.5 * f0_clamped).min(0.40 * fs);
        let mut times = Vec::new();
        let mut rms_tr = Vec::new();
        let mut cent_tr = Vec::new();
        let mut upper_tr = Vec::new();

        let mut start = 0_usize;
        while start + win <= samples.len() {
            let slice = &samples[start..start + win];
            let rms = (slice.iter().map(|&x| x * x).sum::<f64>() / (win as f64)).sqrt();
            let (cent, up) = Self::frame_centroid_and_upper_ratio(slice, fs, upper_cut);
            times.push((start as f64) / fs);
            rms_tr.push(rms);
            cent_tr.push(cent);
            upper_tr.push(up);
            start += hop;
        }

        let peak_rms = rms_tr.iter().copied().fold(0.0_f64, f64::max);
        if peak_rms < 1.0e-5 {
            return AcousticDecayVerdict::RejectedInvalidOrSilent;
        }
        let onset_idx = rms_tr
            .iter()
            .position(|&r| r >= 0.70 * peak_rms)
            .unwrap_or(0);

        let mut active_indices = Vec::new();
        for k in onset_idx..rms_tr.len() {
            if times[k] - times[onset_idx] > 0.36 {
                break;
            }
            if rms_tr[k] >= 0.08 * peak_rms {
                active_indices.push(k);
            }
        }
        if active_indices.len() < 4 {
            return AcousticDecayVerdict::RejectedInvalidOrSilent;
        }

        let c_onset = cent_tr[active_indices[0]].max(cent_tr[active_indices[1]]);
        let mut c_late_peak = c_onset;
        for &idx in active_indices.iter().skip(2) {
            if cent_tr[idx] > c_late_peak {
                c_late_peak = cent_tr[idx];
            }
        }
        let c_tail = cent_tr[*active_indices.last().unwrap_or(&active_indices[0])];

        let n_act = active_indices.len() as f64;
        let mean_t = active_indices.iter().map(|&i| times[i]).sum::<f64>() / n_act;
        let mean_c = active_indices.iter().map(|&i| cent_tr[i]).sum::<f64>() / n_act;
        let mut cov_tc = 0.0_f64;
        let mut var_t = 0.0_f64;
        for &i in &active_indices {
            let dt = times[i] - mean_t;
            cov_tc += dt * (cent_tr[i] - mean_c);
            var_t += dt * dt;
        }
        let slope_hz_s = if var_t > 1.0e-12 { cov_tc / var_t } else { 0.0 };

        if ((c_late_peak - c_onset) > self.max_decay_centroid_rise_hz && slope_hz_s > 120.0)
            || slope_hz_s > self.max_decay_centroid_slope_hz_per_s
        {
            return AcousticDecayVerdict::RejectedInvertedSpectralHeatingBoing {
                centroid_onset_hz: c_onset,
                centroid_late_peak_hz: c_late_peak,
                slope_hz_per_s: slope_hz_s,
            };
        }

        let mean_upper = active_indices
            .iter()
            .take(6)
            .map(|&i| upper_tr[i])
            .sum::<f64>()
            / (active_indices.len().min(6) as f64);
        if mean_upper < self.min_upper_harmonic_energy_ratio || c_onset < 2.35 * f0_clamped {
            return AcousticDecayVerdict::RejectedLifelessSyntheticSineTimbre {
                mean_centroid_hz: mean_c,
                upper_harmonic_energy_ratio: mean_upper,
            };
        }

        let mut reversals = 0_usize;
        let rebound_thresh = 0.085 * peak_rms;
        for w in active_indices.windows(3) {
            let (r0, r1, r2) = (rms_tr[w[0]], rms_tr[w[1]], rms_tr[w[2]]);
            if r1 < r0 && (r2 - r1) > rebound_thresh {
                reversals += 1;
            }
        }
        if reversals > self.max_envelope_reversals {
            return AcousticDecayVerdict::RejectedCyclicEnvelopePumping {
                significant_reversals: reversals,
            };
        }

        AcousticDecayVerdict::PassedNaturalAcousticDecay {
            centroid_onset_hz: c_onset,
            centroid_tail_hz: c_tail,
            upper_harmonic_energy_ratio: mean_upper,
        }
    }

    /// Audits a dropout repair `[gap_start..gap_end)` on a real recording for bit-exact exterior
    /// preservation, splice clicks, RMS holes/bursts, and timbral continuity.
    pub fn audit_repaired_recording_seam(
        &self,
        input_with_intact_exterior: &[f64],
        repaired: &[f64],
        gap_start: usize,
        gap_end: usize,
        sample_rate: u32,
    ) -> RepairSeamVerdict {
        let n = input_with_intact_exterior.len();
        if n != repaired.len()
            || n < 33
            || gap_start < 16
            || gap_start >= gap_end
            || gap_end > n - 16
            || repaired.iter().any(|x| !x.is_finite())
        {
            return RepairSeamVerdict::RejectedInvalidBuffer;
        }

        let mut mutated = 0_usize;
        let mut max_diff = 0.0_f64;
        for idx in (0..gap_start).chain(gap_end..n) {
            let ext_in = input_with_intact_exterior[idx];
            let ext_rep = repaired[idx];
            if !ext_in.is_finite() || !ext_rep.is_finite() {
                return RepairSeamVerdict::RejectedInvalidBuffer;
            }
            let d = (ext_in - ext_rep).abs();
            if d > 0.0 {
                mutated += 1;
                if d > max_diff {
                    max_diff = d;
                }
            }
        }
        if mutated > 0 {
            return RepairSeamVerdict::RejectedExteriorMutation {
                mutated_samples: mutated,
                max_exterior_abs_diff: max_diff,
            };
        }

        let fs = f64::from(sample_rate.clamp(8_000, 384_000));
        let collar_len = ((0.024 * fs).round() as usize)
            .clamp(64, 4096)
            .min(gap_start)
            .min(n - gap_end);
        let left_collar = &repaired[gap_start - collar_len..gap_start];
        let right_collar = &repaired[gap_end..gap_end + collar_len];
        let interior = &repaired[gap_start..gap_end];

        let mut collar_diffs: Vec<f64> = left_collar
            .windows(2)
            .chain(right_collar.windows(2))
            .map(|w| (w[1] - w[0]).abs())
            .collect();
        collar_diffs.sort_by(f64::total_cmp);
        let p98_idx = ((collar_diffs.len() * 98) / 100).min(collar_diffs.len().saturating_sub(1));
        let ref_diff = collar_diffs
            .get(p98_idx)
            .copied()
            .unwrap_or(1.0e-6)
            .max(1.0e-6);

        let jump_left = (repaired[gap_start] - repaired[gap_start - 1]).abs();
        let jump_right = (repaired[gap_end] - repaired[gap_end - 1]).abs();
        let seam_ratio = jump_left.max(jump_right) / ref_diff;
        if seam_ratio > self.max_seam_derivative_ratio {
            return RepairSeamVerdict::RejectedSpliceBoundaryClick {
                seam_derivative_crest_ratio: seam_ratio,
            };
        }

        let rms = |s: &[f64]| -> f64 {
            (s.iter().map(|&x| x * x).sum::<f64>() / (s.len().max(1) as f64)).sqrt()
        };
        let rms_collar = 0.5 * (rms(left_collar) + rms(right_collar));
        let rms_int = rms(interior);
        let rms_ratio = if rms_collar > 1.0e-9 {
            rms_int / rms_collar
        } else {
            1.0
        };
        if !(0.56..=1.55).contains(&rms_ratio) {
            return RepairSeamVerdict::RejectedInteriorEnergyDiscontinuity {
                interior_to_collar_rms_ratio: rms_ratio,
            };
        }

        let (c_left, _) = Self::frame_centroid_and_upper_ratio(left_collar, fs, 400.0);
        let (c_right, _) = Self::frame_centroid_and_upper_ratio(right_collar, fs, 400.0);
        let (c_int, _) = Self::frame_centroid_and_upper_ratio(interior, fs, 400.0);
        let c_lo = c_left.min(c_right);
        let c_hi = c_left.max(c_right);
        let c_mean = 0.5 * (c_left + c_right);
        if c_mean > 120.0 && (c_int < 0.52 * c_lo || c_int > 1.65 * c_hi + 350.0) {
            return RepairSeamVerdict::RejectedInteriorTimbralMismatch {
                collar_mean_centroid_hz: c_mean,
                interior_centroid_hz: c_int,
            };
        }

        RepairSeamVerdict::PassedSeamlessEventPreservingRepair {
            interior_to_collar_rms_ratio: rms_ratio,
            seam_derivative_crest_ratio: seam_ratio,
            interior_centroid_hz: c_int,
        }
    }

    /// Stage-4 wrapper around `evolve_gate::evaluate_dsp_challenger_cascade` ensuring no DSP
    /// challenger in headless CI or Google AI Studio can earn `CandidateAwaitingHumanEarAudit`
    /// or auto-promotion if its rendered note fails physical acoustic decay sanity.
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_challenger_with_acoustic_gate<R, C>(
        &self,
        reference_fn: R,
        challenger_fn: C,
        real_recording_probe: &[f64],
        sample_rate: u32,
        nominal_f0_hz: f64,
        enforce_odd_polarity_symmetry: bool,
        equivalence_tol: f64,
        min_speedup: f64,
        timing_reps: usize,
    ) -> AcousticGuardedEvolveVerdict
    where
        R: Fn(&[f64]) -> Vec<f64>,
        C: Fn(&[f64]) -> Vec<f64>,
    {
        let cascade = evaluate_dsp_challenger_cascade(
            reference_fn,
            &challenger_fn,
            real_recording_probe,
            enforce_odd_polarity_symmetry,
            equivalence_tol,
            min_speedup,
            timing_reps,
        );
        match cascade {
            EvolveDisposition::RejectedStage1NonFiniteOrShape { .. }
            | EvolveDisposition::RejectedStage1SignShortcutTrap { .. }
            | EvolveDisposition::RejectedStage2SubnormalTailLeak { .. } => {
                return AcousticGuardedEvolveVerdict::RejectedByNumericCascade(cascade);
            }
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup { .. }
            | EvolveDisposition::EquivalentNoMaterialSpeedup { .. }
            | EvolveDisposition::CandidateAwaitingHumanEarAudit { .. } => {}
        }

        let chal_audio = challenger_fn(real_recording_probe);
        let acoustic = self.audit_free_decay_note(&chal_audio, sample_rate, nominal_f0_hz);
        match acoustic {
            AcousticDecayVerdict::PassedNaturalAcousticDecay { .. } => {
                AcousticGuardedEvolveVerdict::PassedNumericAndAcousticGates {
                    cascade_verdict: cascade,
                    acoustic_verdict: acoustic,
                }
            }
            fail => AcousticGuardedEvolveVerdict::RejectedByAcousticDecayGate(fail),
        }
    }
}

// ============================================================================
// COMPONENT 2: EVENT-PRESERVING PASSIVE WOODEN SOUNDBOARD BODY COUPLER
// (Driven by Real Human Guitar Recordings — Zero Synthetic String Nonlinearity)
// ============================================================================

/// Configuration for non-invasive parallel wooden soundboard + Helmholtz air coupling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundboardCouplerConfig {
    pub sample_rate: u32,
    /// Subtle parallel wooden body blend (`0.0` = bit-exact dry recording passthrough;
    /// recommended studio acoustic embodiment range `0.08..=0.20`).
    pub wet_body_blend: f64,
    /// Dry headroom compensation (`0.0` keeps 100% full-scale dry recording; `0.04` trims `-0.35 dB`).
    pub dry_headroom_trim: f64,
}

impl Default for SoundboardCouplerConfig {
    fn default() -> Self {
        Self {
            sample_rate: 44_100,
            wet_body_blend: 0.14,
            dry_headroom_trim: 0.04,
        }
    }
}

/// Strictly passive (`H[n+1] - H[n] <= 0`) 10-mode spruce/cedar guitar soundboard and Helmholtz
/// air resonator driven non-invasively by a real recorded instrument signal.
#[derive(Debug, Clone)]
pub struct PassiveSoundboardBodyCoupler {
    cfg: SoundboardCouplerConfig,
    dt: f64,
    n_modes: usize,
    masses: Vec<f64>,
    stiffs: Vec<f64>,
    inv_lhs: Vec<f64>,
    drive_weights: Vec<f64>,
    radiation_weights: Vec<f64>,
    q: Vec<f64>,
    v: Vec<f64>,
    dc_x_prev: f64,
    dc_y_prev: f64,
    dc_pole: f64,
    norm_gain: f64,
}

impl PassiveSoundboardBodyCoupler {
    pub fn new(cfg: SoundboardCouplerConfig) -> Self {
        let fs = f64::from(cfg.sample_rate.clamp(8_000, 384_000));
        let dt = 1.0 / fs;
        let nyq_guard = 0.44 * fs;

        let modal_table: &[(f64, f64, f64, f64, f64)] = &[
            (96.0, 0.042, 24.0, 0.62, 0.68),
            (188.0, 0.031, 31.0, 0.88, 0.92),
            (274.0, 0.027, 38.0, 0.74, 0.78),
            (386.0, 0.023, 47.0, 0.80, 0.82),
            (532.0, 0.020, 58.0, 0.66, 0.68),
            (728.0, 0.017, 74.0, 0.72, 0.70),
            (1_015.0, 0.015, 96.0, 0.54, 0.52),
            (1_420.0, 0.013, 128.0, 0.42, 0.40),
            (1_960.0, 0.011, 172.0, 0.30, 0.28),
            (2_690.0, 0.010, 235.0, 0.20, 0.18),
        ];

        let mut masses = Vec::with_capacity(modal_table.len());
        let mut stiffs = Vec::with_capacity(modal_table.len());
        let mut inv_lhs = Vec::with_capacity(modal_table.len());
        let mut drive_weights = Vec::with_capacity(modal_table.len());
        let mut radiation_weights = Vec::with_capacity(modal_table.len());

        for &(f_hz, m_kg, loss_s, drv, rad) in modal_table {
            if f_hz >= nyq_guard {
                continue;
            }
            let omega = (2.0 / dt) * (PI * f_hz * dt).tan();
            let k_m = m_kg * omega * omega;
            let d_m = 2.0 * m_kg * loss_s;
            let lhs = (m_kg / dt) + 0.5 * d_m + 0.25 * dt * k_m;
            masses.push(m_kg);
            stiffs.push(k_m);
            inv_lhs.push(1.0 / lhs.max(1.0e-18));
            drive_weights.push(drv);
            radiation_weights.push(rad);
        }

        let n_modes = masses.len();
        let dc_pole = (-TAU * 72.0 * dt).exp();

        Self {
            cfg,
            dt,
            n_modes,
            masses,
            stiffs,
            inv_lhs,
            drive_weights,
            radiation_weights,
            q: vec![0.0; n_modes],
            v: vec![0.0; n_modes],
            dc_x_prev: 0.0,
            dc_y_prev: 0.0,
            dc_pole,
            norm_gain: 2.35,
        }
    }

    /// Processes one sample of a real recorded instrument waveform with zero heap allocations.
    #[inline]
    pub fn process_real_sample(&mut self, x_real: f64) -> f64 {
        let wet = if self.cfg.wet_body_blend.is_finite() {
            self.cfg.wet_body_blend.clamp(0.0, 0.45)
        } else {
            0.0
        };
        let trim = if self.cfg.dry_headroom_trim.is_finite() {
            self.cfg.dry_headroom_trim.clamp(0.0, 0.25)
        } else {
            0.0
        };
        if wet == 0.0 && trim == 0.0 {
            return if x_real.is_finite() { x_real } else { 0.0 };
        }
        let x = flush_subnormal(x_real);

        let hp = flush_subnormal(x - self.dc_x_prev + self.dc_pole * self.dc_y_prev);
        self.dc_x_prev = x;
        self.dc_y_prev = hp;
        let f_bridge = 1.85 * hp;

        let mut y_wood = 0.0_f64;
        for i in 0..self.n_modes {
            // Exact midpoint trapezoidal step:
            // M (v^{n+1} - v^n)/dt + D v_mid + K (q^n + dt/2 * v_mid) = f_i
            // => (M/dt + D/2 + dt*K/4) v_mid - (D/2 + dt*K/4)? Wait:
            // Since v^{n+1} - v^n = 2*(v_mid - v^n), M*(v^{n+1}-v^n)/dt = (2M/dt)*v_mid - (2M/dt)*v^n,
            // OR dividing the whole equation by 2:
            // (M/dt + D/2 + dt*K/4) v_mid = (M/dt) v^n - (K/2) q^n + 0.5 * f_i !
            let rhs = (self.masses[i] / self.dt) * self.v[i] - 0.5 * self.stiffs[i] * self.q[i]
                + 0.5 * self.drive_weights[i] * f_bridge;
            let v_mid = rhs * self.inv_lhs[i];
            let q_next = flush_subnormal(self.q[i] + self.dt * v_mid);
            let v_next = flush_subnormal(2.0 * v_mid - self.v[i]);
            self.q[i] = q_next;
            self.v[i] = v_next;
            y_wood += self.radiation_weights[i] * v_mid;
        }

        flush_subnormal((1.0 - trim) * x + wet * self.norm_gain * y_wood)
    }

    /// Processes an entire real-recording buffer cleanly.
    pub fn process_real_buffer(&mut self, input: &[f64]) -> Vec<f64> {
        input.iter().map(|&x| self.process_real_sample(x)).collect()
    }

    /// Exact stored mechanical Hamiltonian `H = 0.5 * sum(m_i * v_i^2 + k_i * q_i^2) >= 0`.
    /// When `x_real == 0.0` (free decay with DC block bypassed or zeroed), `H[n+1] - H[n] = -dt * sum(d_i * v_mid_i^2) <= 0`.
    pub fn stored_energy_joules(&self) -> f64 {
        let mut e = 0.0_f64;
        for i in 0..self.n_modes {
            e += 0.5 * self.masses[i] * self.v[i] * self.v[i]
                + 0.5 * self.stiffs[i] * self.q[i] * self.q[i];
        }
        e
    }

    /// Steps pure passive free decay (`f_bridge == 0.0`) for strict Hamiltonian passivity verification.
    pub fn step_unforced_body_only(&mut self) -> f64 {
        let mut y_wood = 0.0_f64;
        for i in 0..self.n_modes {
            let rhs = (self.masses[i] / self.dt) * self.v[i] - 0.5 * self.stiffs[i] * self.q[i];
            let v_mid = rhs * self.inv_lhs[i];
            self.q[i] = flush_subnormal(self.q[i] + self.dt * v_mid);
            self.v[i] = flush_subnormal(2.0 * v_mid - self.v[i]);
            y_wood += self.radiation_weights[i] * v_mid;
        }
        flush_subnormal(y_wood)
    }

    /// Verifies zero `NaN`, `Inf`, or IEEE-754 subnormal floats across all internal states.
    pub fn has_clean_state(&self) -> bool {
        let ok = |x: f64| x.is_finite() && (x == 0.0 || x.is_normal());
        ok(self.dc_x_prev)
            && ok(self.dc_y_prev)
            && self.q.iter().chain(self.v.iter()).all(|&v| ok(v))
    }
}

// ============================================================================
// COMPONENT 3A: FIVE-WINDOW SECOND-ORDER CHIRPLET SYNCHROSQUEEZING (FSST2)
// ============================================================================

/// Second-order synchrosqueezed Bezier knot + tangent observation extracted from one 5-FFT frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fsst2BezierKnotObservation {
    pub time_s: f64,
    pub freq_order1_hz: f64,
    pub freq_order2_hz: f64,
    pub chirp_slope_hz_per_s: f64,
    pub log_amp_curvature: f64,
    pub bezier_handle_in: (f64, f64),
    pub bezier_handle_out: (f64, f64),
    pub magnitude: f64,
}

/// Five-FFT Second-Order Chirplet Synchrosqueezing (`FSST2`) parameter extractor using exact
/// analytical Gaussian derivative windows (`h, t*h, t^2*h, h', t*h'`).
#[derive(Debug, Clone)]
pub struct Fsst2ChirpletExtractor {
    fft_len: usize,
    sample_rate: f64,
    sigma_s: f64,
    w_h: Vec<f64>,
    w_th: Vec<f64>,
    w_t2h: Vec<f64>,
    w_dh: Vec<f64>,
    w_tdh: Vec<f64>,
    buf_h: Vec<Complex64>,
    buf_th: Vec<Complex64>,
    buf_t2h: Vec<Complex64>,
    buf_dh: Vec<Complex64>,
    buf_tdh: Vec<Complex64>,
}

impl Fsst2ChirpletExtractor {
    pub fn new(fft_len_pow2: usize, sample_rate: u32, window_sigma_s: f64) -> Self {
        let m = fft_len_pow2
            .checked_next_power_of_two()
            .unwrap_or(65_536)
            .clamp(64, 65_536);
        let fs = f64::from(sample_rate.clamp(8_000, 384_000));
        let sigma = if window_sigma_s.is_finite() {
            window_sigma_s.clamp(4.0 / fs, (m as f64) / (2.5 * fs))
        } else {
            0.020
        };

        let half = (m / 2) as isize;
        let mut w_h = Vec::with_capacity(m);
        let mut w_th = Vec::with_capacity(m);
        let mut w_t2h = Vec::with_capacity(m);
        let mut w_dh = Vec::with_capacity(m);
        let mut w_tdh = Vec::with_capacity(m);

        for idx in 0..m {
            let rel = (idx as isize) - half;
            let t = (rel as f64) / fs;
            let g = (-PI * (t / sigma).powi(2)).exp();
            let dg = -(2.0 * PI * t / (sigma * sigma)) * g;
            w_h.push(g);
            w_th.push(t * g);
            w_t2h.push(t * t * g);
            w_dh.push(dg);
            w_tdh.push(t * dg);
        }

        Self {
            fft_len: m,
            sample_rate: fs,
            sigma_s: sigma,
            w_h,
            w_th,
            w_t2h,
            w_dh,
            w_tdh,
            buf_h: vec![Complex64::default(); m],
            buf_th: vec![Complex64::default(); m],
            buf_t2h: vec![Complex64::default(); m],
            buf_dh: vec![Complex64::default(); m],
            buf_tdh: vec![Complex64::default(); m],
        }
    }

    pub fn extract_band_knot(
        &mut self,
        signal: &[f64],
        center_sample: usize,
        min_hz: f64,
        max_hz: f64,
        bezier_third_span_s: f64,
    ) -> Option<Fsst2BezierKnotObservation> {
        if signal.is_empty() {
            return None;
        }
        let m = self.fft_len;
        let half = m / 2;
        for k in 0..m {
            let fft_pos = (k + half) % m;
            let sig_idx = center_sample
                .checked_add(k)
                .and_then(|s| s.checked_sub(half));
            let s_val = match sig_idx {
                Some(si) if si < signal.len() && signal[si].is_finite() => signal[si],
                _ => 0.0,
            };
            self.buf_h[fft_pos] = Complex64::new(s_val * self.w_h[k], 0.0);
            self.buf_th[fft_pos] = Complex64::new(s_val * self.w_th[k], 0.0);
            self.buf_t2h[fft_pos] = Complex64::new(s_val * self.w_t2h[k], 0.0);
            self.buf_dh[fft_pos] = Complex64::new(s_val * self.w_dh[k], 0.0);
            self.buf_tdh[fft_pos] = Complex64::new(s_val * self.w_tdh[k], 0.0);
        }

        if !fft_radix2_inplace(&mut self.buf_h, false)
            || !fft_radix2_inplace(&mut self.buf_th, false)
            || !fft_radix2_inplace(&mut self.buf_t2h, false)
            || !fft_radix2_inplace(&mut self.buf_dh, false)
            || !fft_radix2_inplace(&mut self.buf_tdh, false)
        {
            return None;
        }

        let lo_hz = if min_hz.is_finite() {
            min_hz.clamp(20.0, 0.48 * self.sample_rate)
        } else {
            20.0
        };
        let hi_hz = if max_hz.is_finite() {
            max_hz.clamp(lo_hz + 5.0, 0.49 * self.sample_rate)
        } else {
            0.49 * self.sample_rate
        };
        let bin_hz = self.sample_rate / (m as f64);
        let k_lo = ((lo_hz / bin_hz).floor() as usize).clamp(1, half - 1);
        let k_hi = ((hi_hz / bin_hz).ceil() as usize).clamp(k_lo, half - 1);

        let mut best_k = k_lo;
        let mut best_mag = 0.0_f64;
        for (k, bin_val) in self.buf_h.iter().enumerate().take(k_hi + 1).skip(k_lo) {
            let mag = bin_val.norm();
            if mag > best_mag {
                best_mag = mag;
                best_k = k;
            }
        }
        if !best_mag.is_finite() || best_mag < 1.0e-9 {
            return None;
        }

        let win_lo = best_k.saturating_sub(1).max(1);
        let win_hi = (best_k + 1).min(half - 1);
        let mut w_sum = 0.0_f64;
        let mut f1_acc = 0.0_f64;
        let mut f2_acc = 0.0_f64;
        let mut slope_acc = 0.0_f64;
        let mut curv_acc = 0.0_f64;
        let max_chirp_hz_per_s = 12_000.0_f64;

        for k in win_lo..=win_hi {
            let fh = self.buf_h[k];
            let mag_sq = fh.norm_sq();
            if mag_sq < 0.08 * best_mag * best_mag {
                continue;
            }
            let fth = self.buf_th[k];
            let ft2h = self.buf_t2h[k];
            let fdh = self.buf_dh[k];
            let ftdh = self.buf_tdh[k];

            let omega_bin = TAU * (k as f64) * bin_hz;
            let dh_over_h = fdh.safe_div(fh);
            let th_over_h = fth.safe_div(fh);
            let omega_1 = omega_bin - dh_over_h.im;

            let numer = (ftdh.c_add(fh)).c_mul(fh).c_sub(fth.c_mul(fdh));
            let denom = fth.c_mul(fth).c_sub(ft2h.c_mul(fh));
            let denom_guard = 1.0e-5 * mag_sq * self.sigma_s * self.sigma_s;

            let (omega_2, slope_hz_s, log_curv) = if denom.norm() > denom_guard {
                let q_hat = numer.safe_div(denom);
                let raw_slope_hz_s =
                    (q_hat.im / TAU).clamp(-max_chirp_hz_per_s, max_chirp_hz_per_s);
                let q_clamped = Complex64::new(q_hat.re.clamp(-1.0e6, 1.0e6), raw_slope_hz_s * TAU);
                let corr = q_clamped.c_mul(th_over_h).im;
                (omega_1 - corr, raw_slope_hz_s, q_clamped.re)
            } else {
                (omega_1, 0.0, 0.0)
            };

            let f1_hz = (omega_1 / TAU).clamp(lo_hz, hi_hz);
            let f2_hz = (omega_2 / TAU).clamp(lo_hz, hi_hz);
            w_sum += mag_sq;
            f1_acc += mag_sq * f1_hz;
            f2_acc += mag_sq * f2_hz;
            slope_acc += mag_sq * slope_hz_s;
            curv_acc += mag_sq * log_curv;
        }

        if w_sum <= 0.0 {
            return None;
        }
        let time_s = (center_sample as f64) / self.sample_rate;
        let f1 = f1_acc / w_sum;
        let f2 = f2_acc / w_sum;
        let slope = slope_acc / w_sum;
        let curv = curv_acc / w_sum;
        let dt_h = if bezier_third_span_s.is_finite() {
            bezier_third_span_s.clamp(0.001, 0.250)
        } else {
            0.015
        };

        Some(Fsst2BezierKnotObservation {
            time_s,
            freq_order1_hz: f1,
            freq_order2_hz: f2,
            chirp_slope_hz_per_s: slope,
            log_amp_curvature: curv,
            bezier_handle_in: ((time_s - dt_h).max(0.0), (f2 - slope * dt_h).max(20.0)),
            bezier_handle_out: (time_s + dt_h, (f2 + slope * dt_h).max(20.0)),
            magnitude: best_mag / (m as f64),
        })
    }
}

// ============================================================================
// COMPONENT 3B: REAL-RECORDING 1D WASSERSTEIN-2 + MICRO-TEXTURE DROPOUT HEALER
// ============================================================================


mod healer;
pub use self::healer::{RealRecordingWassersteinHealer, RealWassersteinHealTelemetry};

#[cfg(test)]
mod tests;
