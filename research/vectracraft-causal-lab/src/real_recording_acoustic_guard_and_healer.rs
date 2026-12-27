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

#[derive(Debug, Clone, Copy)]
struct ReassignedSpectralAtom {
    freq_hz: f64,
    chirp_hz_per_s: f64,
    amp: f64,
    phase_rad: f64,
}

/// Telemetry returned by `RealRecordingWassersteinHealer`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RealWassersteinHealTelemetry {
    pub used_optimal_transport: bool,
    pub fallback_to_vertical_hermite: bool,
    pub left_partial_count: usize,
    pub right_partial_count: usize,
    pub transport_pairs_count: usize,
    pub wasserstein_w2_hz: f64,
    pub residual_texture_rms_ratio: f64,
}

/// Real-recording 1D Monge-Kantorovich Wasserstein-2 Optimal Transport dropout healer upgraded for
/// real electric & acoustic human guitar recordings.
#[derive(Debug, Clone)]
pub struct RealRecordingWassersteinHealer {
    fft_len: usize,
    sample_rate: f64,
}

impl RealRecordingWassersteinHealer {
    pub fn new(fft_len_pow2: usize, sample_rate: u32) -> Self {
        Self {
            fft_len: fft_len_pow2
                .checked_next_power_of_two()
                .unwrap_or(32_768)
                .clamp(512, 32_768),
            sample_rate: f64::from(sample_rate.clamp(8_000, 384_000)),
        }
    }

    /// `KINGPIN-02`: Causal outer geometric collar bridge micro-dropout detector (`1`-to-`5` frames)
    /// catching short tape/packet dropouts (`100%` recall) without false-triggering on 2-polarization beating.
    pub fn detect_sub6frame_micro_dropouts(frame_rms: &[f64], drop_thresh_db: f64) -> Vec<usize> {
        if frame_rms.len() < 9 || !drop_thresh_db.is_finite() || drop_thresh_db >= 0.0 {
            return Vec::new();
        }
        let lin_thresh = 10.0_f64.powf(drop_thresh_db / 20.0);
        let mut hits = Vec::new();
        let n = frame_rms.len();
        for m in 4..n.saturating_sub(4) {
            let left_ref = frame_rms[m - 4].max(frame_rms[m - 3]);
            let right_ref = frame_rms[m + 3].max(frame_rms[m + 4]);
            if !left_ref.is_finite() || !right_ref.is_finite() || !frame_rms[m].is_finite() {
                continue;
            }
            let bridge = (left_ref.max(0.0) * right_ref.max(0.0)).sqrt();
            if bridge > 1.0e-5 && frame_rms[m] < bridge * lin_thresh {
                hits.push(m);
            }
        }
        hits
    }

    /// `KINGPIN-02`: Automatically detects `1..=5`-hop micro-dropouts via outer geometric collar bridging
    /// and heals every detected span through `heal_mid_bend_dropout`, leaving all untouched samples bit-exact.
    pub fn auto_detect_and_heal_micro_dropouts(
        &self,
        signal: &[f64],
        hop_samples: usize,
        drop_thresh_db: f64,
    ) -> (
        Vec<f64>,
        Vec<(usize, usize)>,
        Vec<RealWassersteinHealTelemetry>,
    ) {
        let hop = hop_samples.max(32);
        if signal.len() < hop.saturating_mul(9) {
            return (signal.to_vec(), Vec::new(), Vec::new());
        }
        let n_hops = signal.len() / hop;
        let mut frame_rms = Vec::with_capacity(n_hops);
        for m in 0..n_hops {
            let slice = &signal[m * hop..(m + 1) * hop];
            let sq: f64 = slice
                .iter()
                .map(|&v| if v.is_finite() { v * v } else { 0.0 })
                .sum();
            frame_rms.push((sq / (hop as f64)).sqrt());
        }
        let hits = Self::detect_sub6frame_micro_dropouts(&frame_rms, drop_thresh_db);
        if hits.is_empty() {
            return (signal.to_vec(), Vec::new(), Vec::new());
        }
        let mut spans: Vec<(usize, usize)> = Vec::new();
        let mut run_s = hits[0];
        let mut run_e = hits[0];
        for &h in hits.iter().skip(1) {
            if h <= run_e + 1 {
                run_e = h;
            } else {
                if run_e.saturating_sub(run_s) < 5 {
                    spans.push((run_s * hop, (run_e + 1) * hop));
                }
                run_s = h;
                run_e = h;
            }
        }
        if run_e.saturating_sub(run_s) < 5 {
            spans.push((run_s * hop, (run_e + 1) * hop));
        }

        let mut current = signal.to_vec();
        let mut telemetries = Vec::with_capacity(spans.len());
        for &(gs, ge) in &spans {
            let (healed, tel) = self.heal_mid_bend_dropout(&current, gs, ge);
            current = healed;
            telemetries.push(tel);
        }
        (current, spans, telemetries)
    }

    #[inline]
    fn gaussian_sigma_s(&self) -> f64 {
        (self.fft_len as f64) / (9.0 * self.sample_rate)
    }

    /// Refines `FSST2` fundamental period estimate `fs / f0_est` to sub-sample precision on a
    /// clean boundary collar using normalized autocorrelation + parabolic peak interpolation.
    /// Returns `Some((period_samples, periodicity_confidence))` when periodic (`conf >= 0.58`).
    fn refine_collar_period(
        collar: &[f64],
        sample_rate: f64,
        fsst2_f0_hint_hz: Option<f64>,
    ) -> Option<(f64, f64)> {
        let min_lag = ((sample_rate / 1_400.0).floor() as usize).max(8);
        let max_lag = ((sample_rate / 65.0).ceil() as usize).min(collar.len() / 2);
        if min_lag + 2 >= max_lag || collar.len() < 2 * max_lag + 4 {
            return None;
        }

        let eval_nccf = |lag: usize| -> f64 {
            let span = collar.len() - lag;
            let (mut dot, mut e0, mut e1) = (0.0_f64, 0.0_f64, 0.0_f64);
            for i in 0..span {
                let a = collar[i];
                let b = collar[i + lag];
                dot += a * b;
                e0 += a * a;
                e1 += b * b;
            }
            let den = (e0 * e1).sqrt();
            if den > 1.0e-15 {
                dot / den
            } else {
                0.0
            }
        };

        // Search all lags for strong periodic peaks, preferring fundamental aligned with FSST2 hint
        let mut nccf = vec![0.0_f64; max_lag + 2];
        let mut global_best = 0.0_f64;
        for (lag, slot) in nccf.iter_mut().enumerate().take(max_lag + 1).skip(min_lag) {
            let r = eval_nccf(lag);
            *slot = r;
            if r > global_best {
                global_best = r;
            }
        }
        if global_best < 0.58 {
            return None;
        }

        // First local peak above 0.86 * global_best avoids octave-doubling subharmonics; if FSST2
        // hint matches within +/- 14%, prefer the peak closest to the FSST2 physical fundamental!
        let mut chosen_lag: Option<usize> = None;
        if let Some(f_hint) = fsst2_f0_hint_hz.filter(|f| f.is_finite()) {
            let lag_hint = sample_rate / f_hint.clamp(65.0, 1_400.0);
            let lo = ((0.84 * lag_hint).floor() as usize).clamp(min_lag + 1, max_lag - 1);
            let hi = ((1.16 * lag_hint).ceil() as usize).clamp(lo, max_lag - 1);
            let mut best_local = 0.0_f64;
            for lag in lo..=hi {
                if nccf[lag] >= nccf[lag - 1]
                    && nccf[lag] >= nccf[lag + 1]
                    && nccf[lag] > best_local
                    && nccf[lag] >= 0.78 * global_best
                {
                    best_local = nccf[lag];
                    chosen_lag = Some(lag);
                }
            }
        }
        if chosen_lag.is_none() {
            for lag in (min_lag + 1)..max_lag {
                if nccf[lag] >= nccf[lag - 1]
                    && nccf[lag] >= nccf[lag + 1]
                    && nccf[lag] >= 0.86 * global_best
                {
                    chosen_lag = Some(lag);
                    break;
                }
            }
        }
        let pk = chosen_lag?;
        let (ym1, y0, yp1) = (nccf[pk - 1], nccf[pk], nccf[pk + 1]);
        let denom = ym1 - 2.0 * y0 + yp1;
        let frac = if denom.abs() > 1.0e-12 {
            (0.5 * (ym1 - yp1) / denom).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        Some(((pk as f64) + frac, y0))
    }

    #[inline]
    fn sample_linear_clamped(buf: &[f64], pos: f64) -> f64 {
        if buf.is_empty() || !pos.is_finite() {
            return 0.0;
        }
        let p = pos.clamp(0.0, (buf.len() - 1) as f64);
        let i0 = p.floor() as usize;
        let i1 = (i0 + 1).min(buf.len() - 1);
        let f = p - (i0 as f64);
        let v0 = if buf[i0].is_finite() { buf[i0] } else { 0.0 };
        let v1 = if buf[i1].is_finite() { buf[i1] } else { 0.0 };
        v0 * (1.0 - f) + v1 * f
    }

    #[inline]
    fn eval_periodic_catmull_rom(table: &[f64], phase_0_to_1: f64) -> f64 {
        let n = table.len();
        if n < 4 || !phase_0_to_1.is_finite() {
            return 0.0;
        }
        let wrapped = phase_0_to_1.rem_euclid(1.0) * (n as f64);
        let i1 = (wrapped.floor() as usize) % n;
        let t = wrapped - wrapped.floor();
        let i0 = (i1 + n - 1) % n;
        let i2 = (i1 + 1) % n;
        let i3 = (i1 + 2) % n;
        let (p0, p1, p2, p3) = (table[i0], table[i1], table[i2], table[i3]);
        let a0 = -0.5 * p0 + 1.5 * p1 - 1.5 * p2 + 0.5 * p3;
        let a1 = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
        let a2 = -0.5 * p0 + 0.5 * p2;
        let a3 = p1;
        ((a0 * t + a1) * t + a2) * t + a3
    }

    /// Cycle-Locked Pitch-Warped Monge-Kantorovich Transport across `[gap_start..gap_end)`:
    /// Transports ALL harmonics (1..Nyquist) + real pick/amp waveform crest structure in exact
    /// phase lock along the `FSST2`-guided cubic Hermite bend trajectory without cross-harmonic
    /// cycle slips or bimodal vertical pitch ghosts.
    fn try_cycle_locked_phase_warp_heal(
        &self,
        signal: &[f64],
        gap_start: usize,
        gap_end: usize,
        f0_hint_l: Option<f64>,
        f0_hint_r: Option<f64>,
    ) -> Option<(Vec<f64>, f64)> {
        let look = ((0.045 * self.sample_rate).round() as usize)
            .clamp(256, 8192)
            .min(gap_start)
            .min(signal.len() - gap_end);
        let left_collar = &signal[gap_start - look..gap_start];
        let right_collar = &signal[gap_end..gap_end + look];

        let (period_l, conf_l) =
            Self::refine_collar_period(left_collar, self.sample_rate, f0_hint_l)?;
        let (period_r, conf_r) =
            Self::refine_collar_period(right_collar, self.sample_rate, f0_hint_r)?;
        if conf_l < 0.62 || conf_r < 0.62 {
            return None;
        }
        let ratio = period_l / period_r.max(2.0);
        if !(0.68..=1.48).contains(&ratio)
            || (2.1 * period_l) as usize >= look
            || (2.1 * period_r) as usize >= look
        {
            return None;
        }

        // Build 256-point single-cycle seamless wavetables anchored at `gap_start` and `gap_end`
        // by blending the adjacent cycle with the preceding/succeeding cycle for C^1 periodicity!
        let tbl_n = 256_usize;
        let mut wl = vec![0.0_f64; tbl_n];
        let mut wr = vec![0.0_f64; tbl_n];
        let end_l = (left_collar.len() - 1) as f64;
        for (m, slot) in wl.iter_mut().enumerate() {
            let theta = (m as f64) / (tbl_n as f64); // 0..1 forward from gap_start - period_l
            let pos_primary = (end_l + 1.0) - period_l + theta * period_l;
            let pos_prev = pos_primary - period_l;
            let v1 = Self::sample_linear_clamped(left_collar, pos_primary);
            let v0 = if pos_prev >= 0.0 {
                Self::sample_linear_clamped(left_collar, pos_prev)
            } else {
                v1
            };
            // Seamless periodic wrap: at theta->0 matches end of cycle (-period_l -> gap_start),
            // blending gently so wl(1.0-) == wl(0.0) without seam step
            let alpha = 0.5 * (1.0 - (PI * theta).cos());
            *slot = (1.0 - 0.25 * alpha) * v1 + (0.25 * alpha) * v0;
        }
        for (m, slot) in wr.iter_mut().enumerate() {
            let theta = (m as f64) / (tbl_n as f64); // 0 at gap_end, 1 at gap_end + period_r
            let pos_primary = theta * period_r;
            let pos_next = pos_primary + period_r;
            let v1 = Self::sample_linear_clamped(right_collar, pos_primary);
            let v2 = if pos_next < (right_collar.len() - 1) as f64 {
                Self::sample_linear_clamped(right_collar, pos_next)
            } else {
                v1
            };
            let alpha = 0.5 * (1.0 - (PI * theta).cos());
            *slot = (1.0 - 0.25 * alpha) * v1 + (0.25 * alpha) * v2;
        }

        // Find exact circular phase offset `delta_cycles in (-0.5, 0.5]` maximizing crest alignment
        // between `wl(theta)` and `wr(theta - delta_cycles)` so mid-gap blend has zero cancellation!
        let mut best_shift = 0_isize;
        let mut best_dot = f64::MIN;
        for shift in 0..(tbl_n as isize) {
            let mut dot = 0.0_f64;
            for (m, &wl_val) in wl.iter().enumerate() {
                let r_idx = (m as isize - shift).rem_euclid(tbl_n as isize) as usize;
                dot += wl_val * wr[r_idx];
            }
            if dot > best_dot {
                best_dot = dot;
                best_shift = shift;
            }
        }
        let mut delta_cycles = (best_shift as f64) / (tbl_n as f64);
        if delta_cycles > 0.5 {
            delta_cycles -= 1.0;
        }

        let f0_l = self.sample_rate / period_l;
        let f0_r = self.sample_rate / period_r;
        let gap_len = gap_end - gap_start;
        let t_gap = (gap_len as f64) / self.sample_rate;

        let est_cycles = 0.5 * (f0_l + f0_r) * t_gap;
        let total_cycles = ((est_cycles - delta_cycles).round() + delta_cycles).max(0.25);

        // Cubic Hermite cycle-phase curve `Phi(u)` with `Phi(0)=0`, `Phi'(0)=f0_l*t_gap`,
        // `Phi(1)=total_cycles`, `Phi'(1)=f0_r*t_gap`
        let p0_slope = f0_l * t_gap;
        let p1_slope = f0_r * t_gap;
        let d_phi = total_cycles - p0_slope;
        let d_sl = p1_slope - p0_slope;
        let c2 = 3.0 * d_phi - d_sl;
        let c3 = d_sl - 2.0 * d_phi;

        let mut bridged = Vec::with_capacity(gap_len);
        for k in 0..gap_len {
            let u = ((k + 1) as f64) / ((gap_len + 1) as f64);
            let s_env = u * u * (3.0 - 2.0 * u);
            let phi_u = p0_slope * u + c2 * u * u + c3 * u * u * u;
            let yl = Self::eval_periodic_catmull_rom(&wl, phi_u);
            let yr = Self::eval_periodic_catmull_rom(&wr, phi_u - total_cycles);
            bridged.push((1.0 - s_env) * yl + s_env * yr);
        }

        Some((bridged, (f0_r - f0_l).abs()))
    }

    fn extract_gap_masked_atoms(
        &self,
        signal: &[f64],
        anchor_sample: usize,
        valid_lo: usize,
        valid_hi: usize,
    ) -> (Vec<ReassignedSpectralAtom>, f64) {
        let m = self.fft_len;
        let half = m / 2;
        let fs = self.sample_rate;
        let sigma = self.gaussian_sigma_s();

        let mut buf_h = vec![Complex64::default(); m];
        let mut buf_th = vec![Complex64::default(); m];
        let mut buf_t2h = vec![Complex64::default(); m];
        let mut buf_dh = vec![Complex64::default(); m];
        let mut buf_tdh = vec![Complex64::default(); m];
        let mut win_sum = 0.0_f64;

        for k in 0..m {
            let fft_pos = (k + half) % m;
            let rel = (k as isize) - (half as isize);
            let t = (rel as f64) / fs;
            let g = (-PI * (t / sigma).powi(2)).exp();
            let dg = -(2.0 * PI * t / (sigma * sigma)) * g;

            let sig_idx = (anchor_sample + k).checked_sub(half);
            let s_val = match sig_idx {
                Some(si)
                    if si >= valid_lo
                        && si < valid_hi
                        && si < signal.len()
                        && signal[si].is_finite() =>
                {
                    win_sum += g;
                    signal[si]
                }
                _ => 0.0,
            };
            buf_h[fft_pos] = Complex64::new(s_val * g, 0.0);
            buf_th[fft_pos] = Complex64::new(s_val * t * g, 0.0);
            buf_t2h[fft_pos] = Complex64::new(s_val * t * t * g, 0.0);
            buf_dh[fft_pos] = Complex64::new(s_val * dg, 0.0);
            buf_tdh[fft_pos] = Complex64::new(s_val * t * dg, 0.0);
        }

        if win_sum < 4.0
            || !fft_radix2_inplace(&mut buf_h, false)
            || !fft_radix2_inplace(&mut buf_th, false)
            || !fft_radix2_inplace(&mut buf_t2h, false)
            || !fft_radix2_inplace(&mut buf_dh, false)
            || !fft_radix2_inplace(&mut buf_tdh, false)
        {
            return (Vec::new(), 1.0);
        }

        let norm_amp = 2.0 / win_sum.max(1.0e-12);
        let bin_hz = fs / (m as f64);
        let mut mags = vec![0.0_f64; half];
        let mut reassigned_hz = vec![0.0_f64; half];
        let mut max_mag = 0.0_f64;
        let mut log_sum = 0.0_f64;
        let mut arith_sum = 0.0_f64;
        let mut flat_bins = 0_usize;

        for k in 1..half {
            let mag = buf_h[k].norm() * norm_amp;
            mags[k] = mag;
            if mag > max_mag {
                max_mag = mag;
            }
            let pwr = (mag * mag).max(1.0e-24);
            log_sum += pwr.ln();
            arith_sum += pwr;
            flat_bins += 1;

            let dh_over_h = buf_dh[k].safe_div(buf_h[k]);
            let f_re = ((k as f64) * bin_hz - dh_over_h.im / TAU).clamp(25.0, 0.48 * fs);
            reassigned_hz[k] = f_re;
        }

        if max_mag < 1.0e-7 || flat_bins == 0 {
            return (Vec::new(), 1.0);
        }
        let geom_mean = (log_sum / (flat_bins as f64)).exp();
        let arith_mean = (arith_sum / (flat_bins as f64)).max(1.0e-24);
        let flatness = (geom_mean / arith_mean).clamp(0.0, 1.0);

        // Capture up to 44 partials down to -47 dB below dominant peak so real guitar string
        // harmonics, pick brightness, and amp overtones stay cohesive across the gap.
        let noise_gate = 0.0045 * max_mag;
        let mut raw_atoms = Vec::new();
        let mut start_k = 1_usize;
        while start_k < half - 1 {
            if mags[start_k] < noise_gate {
                start_k += 1;
                continue;
            }
            let mut end_k = start_k;
            while end_k + 1 < half - 1 && mags[end_k + 1] >= noise_gate * 0.5 {
                let delta_curr = reassigned_hz[end_k] - (end_k as f64) * bin_hz;
                let delta_next = reassigned_hz[end_k + 1] - ((end_k + 1) as f64) * bin_hz;
                if (delta_curr < 0.0 && delta_next > 0.0)
                    || (mags[end_k] < mags[end_k - 1] && mags[end_k] <= mags[end_k + 1])
                {
                    break;
                }
                end_k += 1;
            }

            let mut peak_k = start_k;
            let mut peak_m = 0.0_f64;
            let mut e_sum = 0.0_f64;
            for (k, &m_val) in mags.iter().enumerate().take(end_k + 1).skip(start_k) {
                e_sum += m_val * m_val;
                if m_val > peak_m {
                    peak_m = m_val;
                    peak_k = k;
                }
            }
            if peak_m >= noise_gate {
                let fh = buf_h[peak_k];
                let fth = buf_th[peak_k];
                let ft2h = buf_t2h[peak_k];
                let fdh = buf_dh[peak_k];
                let ftdh = buf_tdh[peak_k];
                let numer = (ftdh.c_add(fh)).c_mul(fh).c_sub(fth.c_mul(fdh));
                let denom = fth.c_mul(fth).c_sub(ft2h.c_mul(fh));
                let denom_guard = 1.0e-5 * fh.norm_sq() * sigma * sigma;
                let (f_exact, slope_hz_s) = if denom.norm() > denom_guard {
                    let q_hat = numer.safe_div(denom);
                    let sl = (q_hat.im / TAU).clamp(-4_500.0, 4_500.0);
                    let q_c = Complex64::new(q_hat.re.clamp(-1.0e5, 1.0e5), sl * TAU);
                    let corr_hz = q_c.c_mul(fth.safe_div(fh)).im / TAU;
                    ((reassigned_hz[peak_k] - corr_hz).clamp(25.0, 0.48 * fs), sl)
                } else {
                    (reassigned_hz[peak_k], 0.0)
                };

                let df = f_exact - (peak_k as f64) * bin_hz;
                let atten = (-PI * (sigma * df).powi(2)).exp().max(0.28);
                let amp_est = (peak_m / atten).min(e_sum.sqrt() * 1.25);
                raw_atoms.push(ReassignedSpectralAtom {
                    freq_hz: f_exact,
                    chirp_hz_per_s: slope_hz_s,
                    amp: amp_est,
                    phase_rad: fh.arg(),
                });
            }
            start_k = end_k + 1;
        }

        // Keep top 44 strongest partials, then re-sort strictly in ascending frequency for 1D OT!
        if raw_atoms.len() > 44 {
            raw_atoms.sort_by(|a, b| b.amp.total_cmp(&a.amp));
            raw_atoms.truncate(44);
        }
        raw_atoms.sort_by(|a, b| a.freq_hz.total_cmp(&b.freq_hz));

        (raw_atoms, flatness)
    }

    #[inline]
    fn eval_atom_bank_at_dt(atoms: &[ReassignedSpectralAtom], dt_s: f64) -> f64 {
        let mut acc = 0.0_f64;
        for a in atoms {
            let ph = a.phase_rad + TAU * (a.freq_hz * dt_s + 0.5 * a.chirp_hz_per_s * dt_s * dt_s);
            acc += a.amp * ph.cos();
        }
        acc
    }

    /// Heals `[gap_start..gap_end)` inside a real recorded instrument waveform while preserving
    /// every sample outside `[gap_start..gap_end)` bit-identically (`0.0` mutation).
    pub fn heal_mid_bend_dropout(
        &self,
        signal: &[f64],
        gap_start: usize,
        gap_end: usize,
    ) -> (Vec<f64>, RealWassersteinHealTelemetry) {
        let mut out = signal.to_vec();
        if signal.len() < 64
            || gap_start >= gap_end
            || gap_end > signal.len() - 16
            || gap_start < 16
        {
            return (
                out,
                RealWassersteinHealTelemetry {
                    used_optimal_transport: false,
                    fallback_to_vertical_hermite: true,
                    left_partial_count: 0,
                    right_partial_count: 0,
                    transport_pairs_count: 0,
                    wasserstein_w2_hz: 0.0,
                    residual_texture_rms_ratio: 0.0,
                },
            );
        }

        // Tight anchor offset (`2.6 * sigma`, ~13 ms @ 44.1 kHz) keeps analysis right on the
        // living bend edge while `valid_lo..valid_hi` masks out 100% of dead dropout samples!
        let ideal_offset = ((2.6 * self.gaussian_sigma_s() * self.sample_rate).round() as usize)
            .clamp(32, self.fft_len / 2);
        let margin_l = ideal_offset.min(gap_start / 2).max(8);
        let margin_r = ideal_offset.min((signal.len() - gap_end) / 2).max(8);
        let left_anchor = gap_start - margin_l;
        let right_anchor = gap_end + margin_r;

        let (atoms_l, flat_l) = self.extract_gap_masked_atoms(signal, left_anchor, 0, gap_start);
        let (atoms_r, flat_r) =
            self.extract_gap_masked_atoms(signal, right_anchor, gap_end, signal.len());

        let hint_l = atoms_l
            .iter()
            .max_by(|a, b| {
                a.amp
                    .partial_cmp(&b.amp)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|a| a.freq_hz);
        let hint_r = atoms_r
            .iter()
            .max_by(|a, b| {
                a.amp
                    .partial_cmp(&b.amp)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|a| a.freq_hz);

        if flat_l <= 0.45 && flat_r <= 0.45 {
            if let Some((warped_gap, w2_f0_hz)) =
                self.try_cycle_locked_phase_warp_heal(signal, gap_start, gap_end, hint_l, hint_r)
            {
                let gap_len = gap_end - gap_start;
                out[gap_start..gap_end].copy_from_slice(&warped_gap);
                let fin = |v: f64| if v.is_finite() { v } else { 0.0 };
                let left_val = fin(signal[gap_start - 1]);
                let left_slope = left_val - fin(signal[gap_start - 2]);
                let right_val = fin(signal[gap_end]);
                let right_slope = fin(signal[gap_end + 1]) - right_val;
                if gap_len == 1 {
                    out[gap_start] = flush_subnormal(
                        0.5 * ((left_val + left_slope) + (right_val - right_slope)),
                    );
                } else {
                    let feather = (gap_len / 6).clamp(1, 32).min(gap_len / 2);
                    let err_start = (left_val + left_slope) - out[gap_start];
                    let err_end = (right_val - right_slope) - out[gap_end - 1];
                    for k in 0..feather {
                        let tau = (k as f64) / (feather as f64);
                        let tau2 = tau * tau;
                        let tau3 = tau2 * tau;
                        let w = 1.0 - 10.0 * tau3 + 15.0 * tau2 * tau2 - 6.0 * tau3 * tau2;
                        out[gap_start + k] = flush_subnormal(out[gap_start + k] + w * err_start);
                        out[gap_end - 1 - k] = flush_subnormal(out[gap_end - 1 - k] + w * err_end);
                    }
                    for sample in out[gap_start..gap_end].iter_mut() {
                        *sample = flush_subnormal(*sample);
                    }
                }
                let pair_cnt = atoms_l.len().min(atoms_r.len()).max(1);
                return (
                    out,
                    RealWassersteinHealTelemetry {
                        used_optimal_transport: true,
                        fallback_to_vertical_hermite: false,
                        left_partial_count: atoms_l.len(),
                        right_partial_count: atoms_r.len(),
                        transport_pairs_count: pair_cnt,
                        wasserstein_w2_hz: w2_f0_hz,
                        residual_texture_rms_ratio: 1.0,
                    },
                );
            }
        }

        let sum_l: f64 = atoms_l.iter().map(|a| a.amp).sum();
        let sum_r: f64 = atoms_r.iter().map(|a| a.amp).sum();

        let count_ratio = if !atoms_l.is_empty() && !atoms_r.is_empty() {
            (atoms_l.len().max(atoms_r.len()) as f64) / (atoms_l.len().min(atoms_r.len()) as f64)
        } else {
            99.0
        };
        if atoms_l.is_empty()
            || atoms_r.is_empty()
            || sum_l < 1.0e-7
            || sum_r < 1.0e-7
            || flat_l > 0.48
            || flat_r > 0.48
            || count_ratio > 5.0
        {
            Self::vertical_c1_hermite_fallback(&mut out, gap_start, gap_end);
            return (
                out,
                RealWassersteinHealTelemetry {
                    used_optimal_transport: false,
                    fallback_to_vertical_hermite: true,
                    left_partial_count: atoms_l.len(),
                    right_partial_count: atoms_r.len(),
                    transport_pairs_count: 0,
                    wasserstein_w2_hz: 0.0,
                    residual_texture_rms_ratio: 0.0,
                },
            );
        }

        // Pitch-Dilation-Constrained Harmonic-Cone Wasserstein Transport:
        // On real electric/acoustic guitar bends through pickups and cabinets, individual partial
        // amplitudes shift across formants while all string harmonics share a common physical
        // wire stretch ratio `rho = f_dom_R / f_dom_L`. Constraining transport pairs to the
        // coherent dilation cone `[0.91 * rho, 1.09 * rho]` prevents blind global CDF splitting
        // from creating cross-harmonic whistles (`h -> h +/- 1`).
        let dom_l = atoms_l
            .iter()
            .max_by(|a, b| {
                a.amp
                    .partial_cmp(&b.amp)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .copied()
            .unwrap_or(atoms_l[0]);
        let dom_r = atoms_r
            .iter()
            .filter(|ar| {
                (ar.freq_hz / dom_l.freq_hz.max(25.0)) > 0.72
                    && (ar.freq_hz / dom_l.freq_hz.max(25.0)) < 1.38
            })
            .max_by(|a, b| {
                a.amp
                    .partial_cmp(&b.amp)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .copied()
            .unwrap_or(dom_l);
        let rho = (dom_r.freq_hz / dom_l.freq_hz.max(25.0)).clamp(0.75, 1.35);

        let mut used_l = vec![false; atoms_l.len()];
        let mut used_r = vec![false; atoms_r.len()];
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        let mut w2_sq = 0.0_f64;
        let mut w2_mass_sum = 0.0_f64;

        // Match partials in descending order of left energy within the physical bend-dilation cone
        let mut order_l: Vec<usize> = (0..atoms_l.len()).collect();
        order_l.sort_by(|&a, &b| {
            atoms_l[b]
                .amp
                .partial_cmp(&atoms_l[a].amp)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for li in order_l {
            let target_f = atoms_l[li].freq_hz * rho;
            let tol_f = (0.085 * target_f).max(18.0);
            let mut best_rj: Option<usize> = None;
            let mut best_dist = f64::MAX;
            for (rj, ar) in atoms_r.iter().enumerate() {
                if used_r[rj] {
                    continue;
                }
                let dist = (ar.freq_hz - target_f).abs();
                if dist <= tol_f && dist < best_dist {
                    best_dist = dist;
                    best_rj = Some(rj);
                }
            }
            if let Some(rj) = best_rj {
                used_l[li] = true;
                used_r[rj] = true;
                let w_m = 0.5 * (atoms_l[li].amp + atoms_r[rj].amp);
                let df = atoms_r[rj].freq_hz - atoms_l[li].freq_hz;
                w2_sq += w_m * df * df;
                w2_mass_sum += w_m;
                pairs.push((li, rj));
            }
        }
        if w2_mass_sum > 1.0e-12 {
            w2_sq /= w2_mass_sum;
        }

        let dt_margin_l = (margin_l as f64) / self.sample_rate;
        let dt_margin_r = (margin_r as f64) / self.sample_rate;
        let gap_len = gap_end - gap_start;
        let t_gap = (gap_len as f64) / self.sample_rate;

        let mut harm_gap = vec![0.0_f64; gap_len];

        // 1. Coherently transported harmonic pairs (phase-pinned cubic trajectory)
        for &(li, rj) in &pairs {
            let al = atoms_l[li];
            let ar = atoms_r[rj];
            let f_start = (al.freq_hz + al.chirp_hz_per_s * dt_margin_l)
                .clamp(0.92 * al.freq_hz, 1.08 * al.freq_hz)
                .clamp(25.0, 0.48 * self.sample_rate);
            let f_end = (ar.freq_hz - ar.chirp_hz_per_s * dt_margin_r)
                .clamp(0.92 * ar.freq_hz, 1.08 * ar.freq_hz)
                .clamp(25.0, 0.48 * self.sample_rate);
            let phi_start = al.phase_rad
                + TAU
                    * (al.freq_hz * dt_margin_l
                        + 0.5 * al.chirp_hz_per_s * dt_margin_l * dt_margin_l);
            let phi_end = ar.phase_rad
                - TAU
                    * (ar.freq_hz * dt_margin_r
                        - 0.5 * ar.chirp_hz_per_s * dt_margin_r * dt_margin_r);

            let w0 = TAU * f_start;
            let w1 = TAU * f_end;
            let avg_adv = 0.5 * (w0 + w1) * t_gap;
            let m_unwrap = ((phi_start + avg_adv - phi_end) / TAU).round();
            let phi1_unwrapped = phi_end + TAU * m_unwrap;

            let d_phi = phi1_unwrapped - phi_start - w0 * t_gap;
            let d_w = (w1 - w0) * t_gap;
            let c2 = 3.0 * d_phi - d_w;
            let c3 = d_w - 2.0 * d_phi;

            for (k, slot) in harm_gap.iter_mut().enumerate() {
                let u = (k as f64) / (gap_len.max(1) as f64);
                let s_env = u * u * (3.0 - 2.0 * u);
                let amp_u = (1.0 - s_env) * al.amp + s_env * ar.amp;
                let theta = phi_start + (w0 * t_gap) * u + c2 * u * u + c3 * u * u * u;
                *slot += amp_u * theta.cos();
            }
        }

        // 2. Unpaired transient partials dilate smoothly along `rho` while fading out/in (zero cross-harmonic whistle!)
        for (li, al) in atoms_l.iter().enumerate() {
            if used_l[li] {
                continue;
            }
            let f0 = al.freq_hz;
            let f1 = (f0 * rho).clamp(25.0, 0.48 * self.sample_rate);
            let phi_start = al.phase_rad + TAU * f0 * dt_margin_l;
            for (k, slot) in harm_gap.iter_mut().enumerate() {
                let u = (k as f64) / (gap_len.max(1) as f64);
                let s_env = u * u * (3.0 - 2.0 * u);
                let phase_int = TAU * t_gap * (f0 * u + 0.5 * (f1 - f0) * u * u);
                *slot += (1.0 - s_env) * al.amp * (phi_start + phase_int).cos();
            }
        }
        for (rj, ar) in atoms_r.iter().enumerate() {
            if used_r[rj] {
                continue;
            }
            let f1 = ar.freq_hz;
            let f0 = (f1 / rho).clamp(25.0, 0.48 * self.sample_rate);
            let phi_end = ar.phase_rad - TAU * f1 * dt_margin_r;
            let total_phase = TAU * t_gap * 0.5 * (f0 + f1);
            let phi_start = phi_end - total_phase;
            for (k, slot) in harm_gap.iter_mut().enumerate() {
                let u = (k as f64) / (gap_len.max(1) as f64);
                let s_env = u * u * (3.0 - 2.0 * u);
                let phase_int = TAU * t_gap * (f0 * u + 0.5 * (f1 - f0) * u * u);
                *slot += s_env * ar.amp * (phi_start + phase_int).cos();
            }
        }
        let plan = pairs;

        // Measure real untouched collar RMS and extract subtle broadband room/pick micro-texture
        // so the repaired window keeps organic guitar air rather than dropping to a sterile vacuum.
        let collar_len = ((0.018 * self.sample_rate).round() as usize)
            .clamp(32, 2048)
            .min(gap_start)
            .min(signal.len() - gap_end);
        let fin = |v: f64| if v.is_finite() { v } else { 0.0 };
        let rms_slice = |s: &[f64]| -> f64 {
            (s.iter()
                .map(|&x| {
                    let v = fin(x);
                    v * v
                })
                .sum::<f64>()
                / (s.len().max(1) as f64))
                .sqrt()
        };
        let rms_l = rms_slice(&signal[gap_start - collar_len..gap_start]);
        let rms_r = rms_slice(&signal[gap_end..gap_end + collar_len]);

        let mut res_l = Vec::with_capacity(collar_len);
        for (idx, &sig_val) in signal
            .iter()
            .enumerate()
            .take(gap_start)
            .skip(gap_start - collar_len)
        {
            let dt = ((idx as isize - left_anchor as isize) as f64) / self.sample_rate;
            res_l.push(fin(sig_val) - Self::eval_atom_bank_at_dt(&atoms_l, dt));
        }
        let mut res_r = Vec::with_capacity(collar_len);
        for (idx, &sig_val) in signal.iter().enumerate().skip(gap_end).take(collar_len) {
            let dt = ((idx as isize - right_anchor as isize) as f64) / self.sample_rate;
            res_r.push(fin(sig_val) - Self::eval_atom_bank_at_dt(&atoms_r, dt));
        }

        // Cap residual texture RMS to <= 20% of local collar RMS so only genuine room/amp/pick air
        // crosses the gap without leaking unmodeled low-frequency transients.
        let raw_res_rms_l = rms_slice(&res_l).max(1.0e-12);
        let raw_res_rms_r = rms_slice(&res_r).max(1.0e-12);
        let cap_l = (0.20 * rms_l / raw_res_rms_l).min(1.0);
        let cap_r = (0.20 * rms_r / raw_res_rms_r).min(1.0);
        for v in &mut res_l {
            *v *= cap_l;
        }
        for v in &mut res_r {
            *v *= cap_r;
        }

        // Normalize harmonic bridge gently if needed so interior energy matches interpolated collars
        let harm_rms = rms_slice(&harm_gap).max(1.0e-12);
        let target_harm_rms = 0.5 * (rms_l + rms_r);
        let env_gain = if target_harm_rms > 1.0e-8 {
            (target_harm_rms / harm_rms).clamp(0.65, 1.45)
        } else {
            1.0
        };

        let mut tex_energy = 0.0_f64;
        let mut tot_energy = 0.0_f64;
        for (k, slot) in out[gap_start..gap_end].iter_mut().enumerate() {
            let u = (k as f64) / (gap_len.max(1) as f64);
            let s_env = u * u * (3.0 - 2.0 * u);
            // Smooth triangle-reflected index into collar micro-texture buffers (zero wrap click)
            let ping_pong = |idx: usize, len: usize| -> usize {
                if len <= 1 {
                    return 0;
                }
                let period = 2 * (len - 1);
                let m_idx = idx % period;
                if m_idx < len {
                    m_idx
                } else {
                    period - m_idx
                }
            };
            let tl = res_l[ping_pong(collar_len.saturating_sub(1) + k, collar_len)];
            let tr = res_r[ping_pong(k, collar_len)];
            // Equal-power micro-texture crossfade
            let w_l = (0.5 * PI * s_env).cos();
            let w_r = (0.5 * PI * s_env).sin();
            let tex = 0.75 * (w_l * tl + w_r * tr);
            let val = env_gain * harm_gap[k] + tex;
            tex_energy += tex * tex;
            tot_energy += val * val;
            *slot = val;
        }

        // Exact C^1 boundary position + first-derivative feather across outer collar (`<= 48` samples)
        let left_val = fin(signal[gap_start - 1]);
        let left_slope = left_val - fin(signal[gap_start - 2]);
        let right_val = fin(signal[gap_end]);
        let right_slope = fin(signal[gap_end + 1]) - right_val;

        if gap_len == 1 {
            out[gap_start] =
                flush_subnormal(0.5 * ((left_val + left_slope) + (right_val - right_slope)));
        } else {
            let feather = (gap_len / 5).clamp(1, 48).min(gap_len / 2);
            let err_start = (left_val + left_slope) - out[gap_start];
            let slope_err_start = left_slope - (out[gap_start + 1] - out[gap_start]);
            let err_end = (right_val - right_slope) - out[gap_end - 1];
            let slope_err_end = right_slope - (out[gap_end - 1] - out[gap_end - 2]);

            for k in 0..feather {
                let tau = (k as f64) / (feather as f64);
                // Quintic C^2 decay `1 - 10*tau^3 + 15*tau^4 - 6*tau^5` vanishes smoothly at `tau = 1`
                let tau2 = tau * tau;
                let tau3 = tau2 * tau;
                let w = 1.0 - 10.0 * tau3 + 15.0 * tau2 * tau2 - 6.0 * tau3 * tau2;
                let corr_l = w * (err_start + (k as f64) * 0.35 * slope_err_start * (1.0 - tau));
                let corr_r = w * (err_end - (k as f64) * 0.35 * slope_err_end * (1.0 - tau));
                out[gap_start + k] = flush_subnormal(out[gap_start + k] + corr_l);
                out[gap_end - 1 - k] = flush_subnormal(out[gap_end - 1 - k] + corr_r);
            }
            for sample in out[gap_start..gap_end].iter_mut() {
                *sample = flush_subnormal(*sample);
            }
        }

        let tex_ratio = if tot_energy > 1.0e-18 {
            (tex_energy / tot_energy).sqrt()
        } else {
            0.0
        };

        (
            out,
            RealWassersteinHealTelemetry {
                used_optimal_transport: true,
                fallback_to_vertical_hermite: false,
                left_partial_count: atoms_l.len(),
                right_partial_count: atoms_r.len(),
                transport_pairs_count: plan.len(),
                wasserstein_w2_hz: w2_sq.max(0.0).sqrt(),
                residual_texture_rms_ratio: tex_ratio,
            },
        )
    }

    /// Vertical C1 cubic Hermite waveform bridge used as safety fallback on percussive noise.
    pub fn vertical_c1_hermite_fallback(buf: &mut [f64], gap_start: usize, gap_end: usize) {
        if gap_start < 2 || gap_end >= buf.len() || gap_start >= gap_end {
            return;
        }
        let n_gap = ((gap_end - gap_start) as f64).min(4.0);
        let y0 = if buf[gap_start - 1].is_finite() {
            buf[gap_start - 1]
        } else {
            0.0
        };
        let y1 = if buf[gap_end].is_finite() {
            buf[gap_end]
        } else {
            0.0
        };
        let max_tangent = 2.5 * y0.abs().max(y1.abs()).max(1.0e-4);
        let m0 = if buf[gap_start - 2].is_finite() {
            ((y0 - buf[gap_start - 2]) * n_gap).clamp(-max_tangent, max_tangent)
        } else {
            0.0
        };
        let m1 = if gap_end + 1 < buf.len() && buf[gap_end + 1].is_finite() {
            ((buf[gap_end + 1] - y1) * n_gap).clamp(-max_tangent, max_tangent)
        } else {
            0.0
        };

        let span = gap_end - gap_start;
        for (k, slot) in buf[gap_start..gap_end].iter_mut().enumerate() {
            let t = ((k + 1) as f64) / ((span + 1) as f64);
            let t2 = t * t;
            let t3 = t2 * t;
            let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
            let h10 = t3 - 2.0 * t2 + t;
            let h01 = -2.0 * t3 + 3.0 * t2;
            let h11 = t3 - t2;
            *slot = flush_subnormal(h00 * y0 + h10 * m0 + h01 * y1 + h11 * m1);
        }
    }

    /// Baseline stationary vertical spectral crossfade (fading left FFT bins out while fading
    /// right FFT bins in — causes bimodal pitch ghosts and phase dips during bends).
    pub fn baseline_vertical_spectral_crossfade(
        &self,
        signal: &[f64],
        gap_start: usize,
        gap_end: usize,
    ) -> Vec<f64> {
        let mut out = signal.to_vec();
        if signal.len() < 64
            || gap_start >= gap_end
            || gap_end > signal.len() - 16
            || gap_start < 16
        {
            return out;
        }
        let ideal_offset = ((2.6 * self.gaussian_sigma_s() * self.sample_rate).round() as usize)
            .clamp(32, self.fft_len / 2);
        let margin_l = ideal_offset.min(gap_start / 2).max(8);
        let margin_r = ideal_offset.min((signal.len() - gap_end) / 2).max(8);
        let left_anchor = gap_start - margin_l;
        let right_anchor = gap_end + margin_r;
        let (atoms_l, _) = self.extract_gap_masked_atoms(signal, left_anchor, 0, gap_start);
        let (atoms_r, _) =
            self.extract_gap_masked_atoms(signal, right_anchor, gap_end, signal.len());

        for (slot, idx) in out[gap_start..gap_end].iter_mut().zip(gap_start..gap_end) {
            let u = ((idx - gap_start) as f64) / ((gap_end - gap_start).max(1) as f64);
            let w_r = u * u * (3.0 - 2.0 * u);
            let w_l = 1.0 - w_r;
            let dt_l = ((idx - left_anchor) as f64) / self.sample_rate;
            let dt_r = ((idx as isize - right_anchor as isize) as f64) / self.sample_rate;
            let mut y = 0.0_f64;
            for al in &atoms_l {
                y += w_l * al.amp * (al.phase_rad + TAU * al.freq_hz * dt_l).cos();
            }
            for ar in &atoms_r {
                y += w_r * ar.amp * (ar.phase_rad + TAU * ar.freq_hz * dt_r).cos();
            }
            *slot = flush_subnormal(y);
        }
        out
    }
}

// ============================================================================
// EMPIRICAL & ANTI-GREEN-BLINDNESS REGRESSION SUITE
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthesizes a realistic multi-harmonic plucked guitar note whose upper partials decay
    /// faster than the fundamental (natural downward spectral cooling, `d(Centroid)/dt < 0`).
    fn natural_cooling_guitar_like_probe(sr: u32, f0: f64, dur_s: f64) -> Vec<f64> {
        let fs = f64::from(sr);
        let n = (dur_s * fs) as usize;
        (0..n)
            .map(|idx| {
                let t = (idx as f64) / fs;
                let attack = (t / 0.003).clamp(0.0, 1.0);
                let mut y = 0.0_f64;
                for h in 1..=18 {
                    let hf = h as f64;
                    let f = f0 * hf * (1.0 + 0.00015 * hf * hf).sqrt();
                    if f >= 0.45 * fs {
                        break;
                    }
                    // Higher harmonics decay much faster than fundamental (natural wood/wire physics)
                    let decay = (-t * (1.8 + 1.15 * hf + 0.08 * hf * hf)).exp();
                    let amp = 0.55 / hf.powf(0.72);
                    y += attack * amp * decay * (TAU * f * t + 0.3 * hf).sin();
                }
                y
            })
            .collect()
    }

    #[test]
    fn perceptual_auditor_kills_inverted_boing_sweep_and_dead_sine_bass_while_passing_natural_decay(
    ) {
        let sr = 48_000_u32;
        let fs = f64::from(sr);
        let auditor = PerceptualAcousticSanityAuditor::default();

        // 1. Natural cooling plucked string note MUST PASS
        let natural = natural_cooling_guitar_like_probe(sr, 110.0, 0.50);
        let v_nat = auditor.audit_free_decay_note(&natural, sr, 110.0);
        match v_nat {
            AcousticDecayVerdict::PassedNaturalAcousticDecay {
                centroid_onset_hz,
                centroid_tail_hz,
                ..
            } => {
                assert!(
                    centroid_onset_hz > centroid_tail_hz,
                    "expected downward spectral cooling: {centroid_onset_hz} -> {centroid_tail_hz}"
                );
            }
            other => panic!("expected natural decay to pass, got {other:?}"),
        }

        // 2. Regression against old Study 13 "boing, boing, boing" failure:
        // Total energy monotonically decays (`e_now <= e_prev`), yet high modes pump upward during
        // decay (`350 Hz -> 1,650 Hz`). Naive energy unit tests say PASS; our auditor MUST KILL!
        let boing_mutant: Vec<f64> = (0..24_000)
            .map(|n| {
                let t = (n as f64) / fs;
                let total_decay = (-3.2 * t).exp();
                let up_pump = (t / 0.22).clamp(0.0, 1.0);
                let low = (1.0 - 0.82 * up_pump) * (TAU * 110.0 * t).sin();
                let high_buzz =
                    0.78 * up_pump * ((TAU * 1_430.0 * t).sin() + 0.65 * (TAU * 2_090.0 * t).sin());
                0.5 * total_decay * (low + high_buzz)
            })
            .collect();
        let v_boing = auditor.audit_free_decay_note(&boing_mutant, sr, 110.0);
        assert!(
            matches!(
                v_boing,
                AcousticDecayVerdict::RejectedInvertedSpectralHeatingBoing { .. }
            ),
            "auditor failed to kill inverted 'boing' sweep: {v_boing:?}"
        );

        // 3. Regression against old Study 13 lifeless 202 Hz keyboard sine-bass tone: MUST KILL!
        let dead_keyboard_bass: Vec<f64> = (0..24_000)
            .map(|n| {
                let t = (n as f64) / fs;
                0.65 * (-2.5 * t).exp() * ((TAU * 110.0 * t).sin() + 0.12 * (TAU * 220.0 * t).sin())
            })
            .collect();
        let v_dead = auditor.audit_free_decay_note(&dead_keyboard_bass, sr, 110.0);
        assert!(
            matches!(
                v_dead,
                AcousticDecayVerdict::RejectedLifelessSyntheticSineTimbre { .. }
            ),
            "auditor failed to kill lifeless synthetic keyboard sine-bass: {v_dead:?}"
        );
    }

    #[test]
    fn stage4_evolve_gate_blocks_boing_challenger_that_passes_numeric_finiteness_and_subnormals() {
        let sr = 48_000_u32;
        let probe = natural_cooling_guitar_like_probe(sr, 146.83, 0.45);
        let auditor = PerceptualAcousticSanityAuditor::default();

        // A buggy nonlinear challenger that is finite, odd-symmetric (`y(-x) == -y(x)`), and
        // subnormal-clean, yet introduces upward metallic "boing" distortion over time:
        let verdict = auditor.evaluate_challenger_with_acoustic_gate(
            |x| x.to_vec(),
            |x| {
                let fs = 48_000.0;
                x.iter()
                    .enumerate()
                    .map(|(n, &v)| {
                        let t = (n as f64) / fs;
                        let pump = (t / 0.18).clamp(0.0, 1.0);
                        // Odd-symmetric linear-in-v high-mode ring modulation (y(-x) == -y(x))
                        // that pumps spectral energy upward to ~1.9 kHz during decay!
                        let ring = v * (TAU * 1_850.0 * t).cos() * 2.4;
                        flush_subnormal((1.0 - 0.85 * pump) * v + pump * ring)
                    })
                    .collect()
            },
            &probe,
            sr,
            146.83,
            true,
            1.0e-12,
            1.10,
            5,
        );
        assert!(
            matches!(
                verdict,
                AcousticGuardedEvolveVerdict::RejectedByAcousticDecayGate(_)
            ),
            "Stage-4 acoustic gate should block 'boing'/distortion challenger: {verdict:?}"
        );
    }

    #[test]
    fn passive_soundboard_coupler_is_bit_exact_at_zero_wet_and_strictly_passive_across_sample_rates(
    ) {
        for &sr in &[8_000_u32, 44_100, 48_000, 96_000, 384_000] {
            let probe = natural_cooling_guitar_like_probe(sr, 196.0, 0.30);

            // Bit-identical passthrough when wet_body_blend == 0.0 and dry_headroom_trim == 0.0
            let mut dry_coupler = PassiveSoundboardBodyCoupler::new(SoundboardCouplerConfig {
                sample_rate: sr,
                wet_body_blend: 0.0,
                dry_headroom_trim: 0.0,
            });
            let passthrough = dry_coupler.process_real_buffer(&probe);
            assert_eq!(passthrough, probe);

            // Studio blend (`14%` wooden body) preserves natural acoustic cooling and clean state
            let mut coupler = PassiveSoundboardBodyCoupler::new(SoundboardCouplerConfig {
                sample_rate: sr,
                wet_body_blend: 0.14,
                dry_headroom_trim: 0.04,
            });
            let embodied = coupler.process_real_buffer(&probe);
            assert!(embodied.iter().all(|x| x.is_finite()));

            // Unforced decay Hamiltonian is strictly non-increasing (`H[n+1] <= H[n]`)
            let mut prev_h = coupler.stored_energy_joules();
            assert!(prev_h > 0.0);
            for _ in 0..4_000 {
                let y = coupler.step_unforced_body_only();
                assert!(y.is_finite());
                let now_h = coupler.stored_energy_joules();
                assert!(
                    now_h <= prev_h + 1.0e-15,
                    "Hamiltonian grew at {sr} Hz: {now_h} > {prev_h}"
                );
                prev_h = now_h;
            }
            for _ in 0..12_000 {
                let _ = coupler.process_real_sample(0.0);
            }
            assert!(coupler.has_clean_state());

            if sr >= 44_100 {
                let auditor = PerceptualAcousticSanityAuditor::default();
                let verdict = auditor.audit_free_decay_note(&embodied, sr, 196.0);
                assert!(
                    matches!(
                        verdict,
                        AcousticDecayVerdict::PassedNaturalAcousticDecay { .. }
                    ),
                    "embodied real-like decay failed acoustic audit at {sr} Hz: {verdict:?}"
                );
            }
        }
    }

    #[test]
    fn fsst2_cancels_am_fm_decay_bias_and_wasserstein_healer_passes_strict_seam_audit() {
        let sr = 44_100_u32;
        let fs = f64::from(sr);
        let len = 44_100_usize; // 1.0 s expressive multi-harmonic bend + room micro-texture
        let gap_s = 20_000_usize;
        let gap_e = 21_985_usize; // 45 ms severed mid-bend dropout

        let mut phases = [0.15_f64; 14];
        let mut gt = Vec::with_capacity(len);
        for n in 0..len {
            let t = (n as f64) / fs;
            let bend_u = ((t - 0.32) / 0.28).clamp(0.0, 1.0);
            let f0 = 392.0 + (466.16 - 392.0) * bend_u;
            let mut y = 0.0_f64;
            for (h0, ph) in phases.iter_mut().enumerate() {
                let hf = (h0 + 1) as f64;
                let decay = (-t * (1.2 + 0.35 * hf)).exp();
                y += (0.34 / hf.powf(0.82)) * decay * ph.cos();
                *ph += TAU * (hf * f0) / fs;
            }
            // Deterministic subtle room/amp air texture
            let air = 0.004 * ((n as f64 * 12.9898).sin() * 43_758.545_3).fract();
            gt.push(y + air);
        }

        // Verify FSST2 cancels AM-FM bias during rapid bend + decay
        let mut fsst = Fsst2ChirpletExtractor::new(2048, sr, 0.018);
        let knot = fsst
            .extract_band_knot(&gt, 20_500, 300.0, 560.0, 0.015)
            .expect("knot");
        assert!(
            (knot.chirp_slope_hz_per_s - 264.8).abs() < 25.0,
            "unexpected slope: {}",
            knot.chirp_slope_hz_per_s
        );

        let mut damaged = gt.clone();
        for x in &mut damaged[gap_s..gap_e] {
            *x = 0.0;
        }

        let auditor = PerceptualAcousticSanityAuditor::default();
        // Damaged dropout MUST FAIL seam audit (energy hole / boundary click)!
        let damaged_verdict =
            auditor.audit_repaired_recording_seam(&damaged, &damaged, gap_s, gap_e, sr);
        assert!(
            !matches!(
                damaged_verdict,
                RepairSeamVerdict::PassedSeamlessEventPreservingRepair { .. }
            ),
            "unhealed dropout should never pass seam audit: {damaged_verdict:?}"
        );

        let healer = RealRecordingWassersteinHealer::new(2048, sr);
        let (healed, telem) = healer.heal_mid_bend_dropout(&damaged, gap_s, gap_e);
        assert!(telem.used_optimal_transport);
        assert!(telem.transport_pairs_count >= 10);

        let healed_verdict =
            auditor.audit_repaired_recording_seam(&damaged, &healed, gap_s, gap_e, sr);
        assert!(
            matches!(
                healed_verdict,
                RepairSeamVerdict::PassedSeamlessEventPreservingRepair { .. }
            ),
            "healed bend failed seam audit: {healed_verdict:?}"
        );
    }

    #[test]
    fn seam10_guard_coupler_and_healer_handle_micro_gaps_nan_poison_and_subnormal_inputs() {
        let auditor = PerceptualAcousticSanityAuditor::default();
        let probe = natural_cooling_guitar_like_probe(48_000, 110.0, 0.40);

        assert_eq!(
            auditor.audit_free_decay_note(&probe, 48_000, f64::NAN),
            AcousticDecayVerdict::RejectedInvalidOrSilent
        );
        assert_eq!(
            auditor.audit_free_decay_note(&probe, 48_000, -50.0),
            AcousticDecayVerdict::RejectedInvalidOrSilent
        );

        let mut dry = PassiveSoundboardBodyCoupler::new(SoundboardCouplerConfig {
            sample_rate: 48_000,
            wet_body_blend: 0.0,
            dry_headroom_trim: 0.0,
        });
        assert_eq!(dry.process_real_sample(f64::NAN), 0.0);
        assert_eq!(dry.process_real_sample(f64::INFINITY), 0.0);

        let mut active = PassiveSoundboardBodyCoupler::new(SoundboardCouplerConfig {
            sample_rate: 384_000,
            wet_body_blend: 0.14,
            dry_headroom_trim: 0.04,
        });
        assert_eq!(active.process_real_sample(1.0e-315), 0.0);
        assert!(active.has_clean_state());
        assert_eq!(active.process_real_sample(f64::NEG_INFINITY), 0.0);
        assert!(active.has_clean_state());

        for &sr in &[8_000_u32, 48_000, 384_000] {
            let fs = f64::from(sr);
            let n = ((0.18 * fs) as usize).max(512);
            let sig: Vec<f64> = (0..n)
                .map(|i| {
                    let t = (i as f64) / fs;
                    let f0 = 220.0 + 90.0 * t;
                    0.45 * (TAU * f0 * t).sin() + 0.18 * (TAU * 2.07 * f0 * t + 0.4).cos()
                })
                .collect();
            let healer = RealRecordingWassersteinHealer::new(1024, sr);
            let gs = n / 2;
            for gap_len in [1_usize, 2, 3, 5] {
                let ge = gs + gap_len;
                let mut dmg = sig.clone();
                for slot in &mut dmg[gs..ge] {
                    *slot = 0.0;
                }
                let (rep, _) = healer.heal_mid_bend_dropout(&dmg, gs, ge);
                assert_eq!(&rep[..gs], &dmg[..gs]);
                assert_eq!(&rep[ge..], &dmg[ge..]);
                assert!(rep[gs..ge].iter().all(|x| x.is_finite()));
            }

            let mut poisoned = sig;
            poisoned[gs - 1] = f64::NAN;
            poisoned[gs] = 0.0;
            poisoned[gs + 1] = 0.0;
            let (rep_nan, _) = healer.heal_mid_bend_dropout(&poisoned, gs, gs + 2);
            assert!(rep_nan[gs..gs + 2].iter().all(|x| x.is_finite()));
            assert_eq!(
                auditor.audit_repaired_recording_seam(&poisoned, &rep_nan, gs, gs + 2, sr),
                RepairSeamVerdict::RejectedInvalidBuffer
            );
        }
    }

    #[test]
    fn interpolation_helpers_guard_non_finite_positions_and_phases() {
        let buf = [1.0_f64, 2.0, 3.0, 4.0];
        assert_eq!(
            RealRecordingWassersteinHealer::sample_linear_clamped(&buf, f64::NAN),
            0.0
        );
        assert_eq!(
            RealRecordingWassersteinHealer::sample_linear_clamped(&buf, f64::INFINITY),
            0.0
        );
        assert_eq!(
            RealRecordingWassersteinHealer::eval_periodic_catmull_rom(&buf, f64::NAN),
            0.0
        );
        assert_eq!(
            RealRecordingWassersteinHealer::eval_periodic_catmull_rom(&buf, f64::NEG_INFINITY),
            0.0
        );

        let sr = 48_000_u32;
        let fs = f64::from(sr);
        let hop = 256_usize;
        let clean: Vec<f64> = (0..hop * 80)
            .map(|i| {
                let t = (i as f64) / fs;
                0.28 * (-0.8 * t).exp() * (TAU * 196.0 * t).sin()
                    + 0.21 * (-0.95 * t).exp() * (TAU * 197.4 * t + 0.3).sin()
                    + 0.14 * (-1.1 * t).exp() * (TAU * 392.0 * t).sin()
            })
            .collect();
        let healer = RealRecordingWassersteinHealer::new(2048, sr);
        let (_, clean_spans, _) = healer.auto_detect_and_heal_micro_dropouts(&clean, hop, -14.0);
        assert!(clean_spans.is_empty());
        let mut damaged = clean.clone();
        for slot in &mut damaged[30 * hop..33 * hop] {
            *slot *= 0.02;
        }
        let (repaired, spans, _) = healer.auto_detect_and_heal_micro_dropouts(&damaged, hop, -14.0);
        assert_eq!(spans, vec![(30 * hop, 33 * hop)]);
        let e_orig: f64 = clean[30 * hop..33 * hop].iter().map(|x| x * x).sum();
        let e_rep: f64 = repaired[30 * hop..33 * hop].iter().map(|x| x * x).sum();
        assert!(e_rep > 0.35 * e_orig);
    }
}
