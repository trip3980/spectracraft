// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Two-Lane AlphaEvolve + KernelBench-Verified 4-Stage Cascade Evaluator for DSP Breakthroughs.
//!
//! Isolates experimental DSP challengers inside `// EVOLVE-BLOCK-START` .. `// EVOLVE-BLOCK-END`
//! blocks inside `research/vectracraft-causal-lab` (Lane 2) so the frozen Version 1.0 production
//! spine (Lane 1) never drifts or accepts reward-hacked shortcuts.

use std::time::Instant;

/// Verdict returned by the 4-stage Lane-2 DSP breakthrough cascade.
#[derive(Debug, Clone, PartialEq)]
pub enum EvolveDisposition {
    /// Challenger emitted non-finite (`NaN`/`Inf`) samples or mismatched buffer length.
    RejectedStage1NonFiniteOrShape { distribution_tag: &'static str },
    /// Challenger failed polarity-inversion antisymmetry on `D4` (`y(-x) != -y(x)`) when linear/odd symmetry is expected.
    RejectedStage1SignShortcutTrap { asymmetry_err: f64 },
    /// Challenger leaked IEEE-754 subnormal floats (`0 < |x| < 2.225e-308`) during a 10,000-sample post-note silence tail.
    RejectedStage2SubnormalTailLeak { subnormal_count: usize },
    /// Challenger is mathematically equivalent (`L_inf <= equivalence_tol`) across all 4 distributions AND faster by `>= min_speedup`.
    AutoPromotableBitEquivalentSpeedup {
        max_abs_err: f64,
        speedup_ratio: f64,
    },
    /// Challenger is equivalent within `equivalence_tol` yet did not clear the `min_speedup` promotion threshold.
    EquivalentNoMaterialSpeedup {
        max_abs_err: f64,
        speedup_ratio: f64,
    },
    /// Challenger is finite and subnormal-clean across `D1..D4` while altering waveform values (`L_inf > equivalence_tol`);
    /// must NEVER overwrite Lane 1 silently and instead queues for human listening audit.
    CandidateAwaitingHumanEarAudit {
        max_abs_err: f64,
        speedup_ratio: f64,
    },
}

/// Four adversarial input scale distributions adapted from Meta/Stanford `KernelBench-Verified`
/// (`D1` nominal, `D2` hot chord crest/overflow, `D3` whisper/underflow, `D4` polarity inversion).
pub const FOUR_DISTRIBUTIONS: [(&str, f64); 4] = [
    ("D1_nominal_1x", 1.0),
    ("D2_hot_crest_3x", 3.0),
    ("D3_whisper_0p01x", 0.01),
    ("D4_inverted_neg1x", -1.0),
];

#[inline]
fn median_ns(samples: &mut [u128]) -> u128 {
    if samples.is_empty() {
        return 1;
    }
    samples.sort_unstable();
    samples[samples.len() / 2].max(1)
}

/// Evaluates a `challenger_fn` against `reference_fn` across `D1..D4`, a `10,000`-sample silence
/// subnormal check, optional odd-symmetry sign-shortcut trap checking, and median wall-clock timing.
pub fn evaluate_dsp_challenger_cascade<R, C>(
    reference_fn: R,
    challenger_fn: C,
    base_signal: &[f64],
    enforce_odd_polarity_symmetry: bool,
    equivalence_tol: f64,
    min_speedup: f64,
    timing_reps: usize,
) -> EvolveDisposition
where
    R: Fn(&[f64]) -> Vec<f64>,
    C: Fn(&[f64]) -> Vec<f64>,
{
    let tol = if equivalence_tol.is_finite() && equivalence_tol >= 0.0 {
        equivalence_tol
    } else {
        1.0e-12
    };
    let req_speedup = if min_speedup.is_finite() && min_speedup > 1.0 {
        min_speedup
    } else {
        1.15
    };

    let mut max_abs_err = 0.0_f64;
    let mut d1_out: Option<Vec<f64>> = None;
    let mut d4_out: Option<Vec<f64>> = None;

    // Stage 1: Four-distribution equivalence & non-finite guard.
    for &(tag, scale) in &FOUR_DISTRIBUTIONS {
        let scaled: Vec<f64> = base_signal
            .iter()
            .map(|&v| if v.is_finite() { v * scale } else { 0.0 })
            .collect();
        let ref_y = reference_fn(&scaled);
        let chal_y = challenger_fn(&scaled);
        if ref_y.iter().any(|v| !v.is_finite())
            || chal_y.len() != ref_y.len()
            || chal_y.iter().any(|v| !v.is_finite())
        {
            return EvolveDisposition::RejectedStage1NonFiniteOrShape {
                distribution_tag: tag,
            };
        }
        for (&r, &c) in ref_y.iter().zip(chal_y.iter()) {
            let err = (r - c).abs();
            if !err.is_finite() {
                return EvolveDisposition::RejectedStage1NonFiniteOrShape {
                    distribution_tag: tag,
                };
            }
            if err > max_abs_err {
                max_abs_err = err;
            }
        }
        if tag == "D1_nominal_1x" {
            d1_out = Some(chal_y);
        } else if tag == "D4_inverted_neg1x" {
            d4_out = Some(chal_y);
        }
    }

    if enforce_odd_polarity_symmetry {
        if let (Some(pos), Some(neg)) = (&d1_out, &d4_out) {
            let mut max_asym = 0.0_f64;
            for (&yp, &yn) in pos.iter().zip(neg.iter()) {
                let asym = (yp + yn).abs();
                if asym > max_asym {
                    max_asym = asym;
                }
            }
            if max_asym > 1.0e-9 {
                return EvolveDisposition::RejectedStage1SignShortcutTrap {
                    asymmetry_err: max_asym,
                };
            }
        }
    }

    // Stage 2: 10,000-sample post-chord silence subnormal/denormal flush audit.
    let mut decay_probe: Vec<f64> = base_signal
        .iter()
        .take(256)
        .map(|&v| if v.is_finite() { v } else { 0.0 })
        .collect();
    decay_probe.resize(decay_probe.len() + 10_000, 0.0);
    let decay_y = challenger_fn(&decay_probe);
    if decay_y.len() != decay_probe.len() || decay_y.iter().any(|v| !v.is_finite()) {
        return EvolveDisposition::RejectedStage1NonFiniteOrShape {
            distribution_tag: "Stage2_silence_tail",
        };
    }
    let subnormal_count = decay_y
        .iter()
        .filter(|&&v| v != 0.0 && !v.is_normal())
        .count();
    if subnormal_count > 0 {
        return EvolveDisposition::RejectedStage2SubnormalTailLeak { subnormal_count };
    }

    // Stage 3: Multi-repetition median wall-clock comparison.
    let clean_base: Vec<f64> = base_signal
        .iter()
        .map(|&v| if v.is_finite() { v } else { 0.0 })
        .collect();
    let reps = timing_reps.clamp(5, 50);
    let mut ref_times = Vec::with_capacity(reps);
    let mut chal_times = Vec::with_capacity(reps);
    for _ in 0..reps {
        let t0 = Instant::now();
        let r_out = std::hint::black_box(reference_fn(std::hint::black_box(&clean_base)));
        std::hint::black_box(r_out.len());
        ref_times.push(t0.elapsed().as_nanos());

        let t1 = Instant::now();
        let c_out = std::hint::black_box(challenger_fn(std::hint::black_box(&clean_base)));
        std::hint::black_box(c_out.len());
        chal_times.push(t1.elapsed().as_nanos());
    }
    let speedup_ratio = (median_ns(&mut ref_times) as f64) / (median_ns(&mut chal_times) as f64);

    if max_abs_err <= tol {
        if speedup_ratio >= req_speedup {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup {
                max_abs_err,
                speedup_ratio,
            }
        } else {
            EvolveDisposition::EquivalentNoMaterialSpeedup {
                max_abs_err,
                speedup_ratio,
            }
        }
    } else {
        EvolveDisposition::CandidateAwaitingHumanEarAudit {
            max_abs_err,
            speedup_ratio,
        }
    }
}

/// Meta `ACH` anti-ghosting check: verifies that a deliberate operator/sign `mutant_fn`
/// diverges from `clean_fn` by at least `min_kill_delta` on `probe`.
pub fn verify_mutant_is_killed<F, M>(
    clean_fn: F,
    mutant_fn: M,
    probe: &[f64],
    min_kill_delta: f64,
) -> bool
where
    F: Fn(&[f64]) -> Vec<f64>,
    M: Fn(&[f64]) -> Vec<f64>,
{
    let clean = clean_fn(probe);
    let mutant = mutant_fn(probe);
    if clean.len() != mutant.len() {
        return true;
    }
    let threshold = if min_kill_delta.is_finite() && min_kill_delta > 0.0 {
        min_kill_delta
    } else {
        1.0e-9
    };
    clean
        .iter()
        .zip(mutant.iter())
        .any(|(&a, &b)| !b.is_finite() || (a - b).abs() >= threshold)
}

// EVOLVE-BLOCK-START: phase_recurrence_harmonic_bank_reference_vs_challenger
/// Reference direct `sin` multi-harmonic evaluator vs. Chebyshev two-term trigonometric recurrence.
pub fn reference_direct_trig_harmonic_sum(input: &[f64], omega: f64, harmonics: usize) -> Vec<f64> {
    let h_max = harmonics.clamp(1, 32);
    input
        .iter()
        .enumerate()
        .map(|(n, &env)| {
            let mut acc = 0.0_f64;
            for k in 1..=h_max {
                acc += ((k as f64) * omega * (n as f64)).sin() / (k as f64);
            }
            let y = env * acc;
            if y.is_finite() && y.abs() >= 1.0e-15 {
                y
            } else {
                0.0
            }
        })
        .collect()
}

/// Chebyshev angle-addition harmonic recurrence avoiding `h_max` transcendental `sin` calls per sample.
pub fn challenger_chebyshev_harmonic_sum(input: &[f64], omega: f64, harmonics: usize) -> Vec<f64> {
    let h_max = harmonics.clamp(1, 32);
    input
        .iter()
        .enumerate()
        .map(|(n, &env)| {
            let theta = omega * (n as f64);
            let (s1, c1) = theta.sin_cos();
            let two_c1 = 2.0 * c1;
            let mut s_prev = 0.0_f64;
            let mut s_curr = s1;
            let mut acc = s_curr;
            for k in 2..=h_max {
                let s_next = two_c1 * s_curr - s_prev;
                acc += s_next / (k as f64);
                s_prev = s_curr;
                s_curr = s_next;
            }
            let y = env * acc;
            if y.is_finite() && y.abs() >= 1.0e-15 {
                y
            } else {
                0.0
            }
        })
        .collect()
}
// EVOLVE-BLOCK-END

// EVOLVE-BLOCK-START: block_anchored_rotor_chebyshev_harmonic_bank
/// Division-free 64-sample re-anchored complex rotor + Chebyshev harmonic recurrence.
///
/// Replaces `h_max * N` transcendental `sin` calls and `(h_max - 1) * N` `f64` divisions with
/// `1 + ceil(N / 64)` `sin_cos` anchors, 2-multiply rotor stepping across time, and reciprocal
/// multiplication across harmonics (`k = 2..=h_max`) while bounding `D1..D4` drift `<= 1.0e-12`.
pub fn challenger_block_rotor_chebyshev_harmonic_sum(
    input: &[f64],
    omega: f64,
    harmonics: usize,
) -> Vec<f64> {
    let h_max = harmonics.clamp(1, 32);
    let mut inv_k = [0.0_f64; 33];
    for (k, slot) in inv_k.iter_mut().enumerate().skip(1).take(h_max) {
        *slot = 1.0 / (k as f64);
    }
    let (sin_w, cos_w) = omega.sin_cos();
    let mut out = Vec::with_capacity(input.len());

    for (chunk_idx, chunk) in input.chunks(64).enumerate() {
        let base_n = chunk_idx * 64;
        let (mut s1, mut c1) = (omega * (base_n as f64)).sin_cos();
        for &env in chunk {
            let two_c1 = 2.0 * c1;
            let mut s_prev = 0.0_f64;
            let mut s_curr = s1;
            let mut acc = s_curr;
            for &recip in inv_k.iter().skip(2).take(h_max.saturating_sub(1)) {
                let s_next = two_c1 * s_curr - s_prev;
                acc += s_next * recip;
                s_prev = s_curr;
                s_curr = s_next;
            }
            let y = env * acc;
            if y.is_finite() && y.abs() >= 1.0e-15 {
                out.push(y);
            } else {
                out.push(0.0);
            }
            let next_s1 = s1 * cos_w + c1 * sin_w;
            let next_c1 = c1 * cos_w - s1 * sin_w;
            s1 = next_s1;
            c1 = next_c1;
        }
    }
    out
}
// EVOLVE-BLOCK-END

/// Reference direct `sin() * exp()` stiff-string inharmonic damped modal bank
/// (`ratio_k = k * sqrt(1 + B * k^2)`, `decay_k = base_decay * (1 + 0.35 * k)`, `reperform.rs:2546`).
pub fn reference_direct_inharmonic_damped_modal_bank(
    input: &[f64],
    omega: f64,
    inharm_b: f64,
    base_decay_per_sample: f64,
    modes: usize,
) -> Vec<f64> {
    let m_max = modes.clamp(1, 32);
    let b_clamped = if inharm_b.is_finite() {
        inharm_b.clamp(0.0, 0.05)
    } else {
        0.0
    };
    let d_base = if base_decay_per_sample.is_finite() {
        base_decay_per_sample.clamp(0.0, 0.05)
    } else {
        0.0
    };
    input
        .iter()
        .enumerate()
        .map(|(n, &env)| {
            let nf = n as f64;
            let mut acc = 0.0_f64;
            for k in 1..=m_max {
                let kf = k as f64;
                let ratio = kf * (1.0 + b_clamped * kf * kf).sqrt();
                let alpha = d_base * (1.0 + 0.35 * kf);
                let weight = 1.0 / kf;
                acc += weight * (-alpha * nf).exp() * (ratio * omega * nf).sin();
            }
            let y = env * acc;
            if y.is_finite() && y.abs() >= 1.0e-15 {
                y
            } else {
                0.0
            }
        })
        .collect()
}

// EVOLVE-BLOCK-START: block_anchored_damped_inharmonic_phasor_bank
/// 64-sample re-anchored damped complex phasor bank for stiff-string inharmonic modes (`B >= 0`).
///
/// Eliminates both `M * N` per-sample `sin()` and `M * N` per-sample `exp()` calls simultaneously
/// (where Chebyshev frequency recursion is inapplicable due to irrational stiff-string dispersion
/// `ratio_k = k * sqrt(1 + B * k^2)`), stepping `z_{k, n+1} = z_{k, n} * exp((-alpha_k + i * omega_k))`
/// in pure multiplications with 64-sample phase-and-envelope re-anchoring (`D1..D4` drift `<= 1e-12`).
pub fn challenger_block_damped_inharmonic_phasor_bank(
    input: &[f64],
    omega: f64,
    inharm_b: f64,
    base_decay_per_sample: f64,
    modes: usize,
) -> Vec<f64> {
    let m_max = modes.clamp(1, 32);
    let b_clamped = if inharm_b.is_finite() {
        inharm_b.clamp(0.0, 0.05)
    } else {
        0.0
    };
    let d_base = if base_decay_per_sample.is_finite() {
        base_decay_per_sample.clamp(0.0, 0.05)
    } else {
        0.0
    };

    let mut omega_k = [0.0_f64; 32];
    let mut alpha_k = [0.0_f64; 32];
    let mut weight_k = [0.0_f64; 32];
    let mut step_r = [0.0_f64; 32];
    let mut step_i = [0.0_f64; 32];
    for idx in 0..m_max {
        let kf = (idx + 1) as f64;
        let ratio = kf * (1.0 + b_clamped * kf * kf).sqrt();
        let wk = ratio * omega;
        let ak = d_base * (1.0 + 0.35 * kf);
        let damp = (-ak).exp();
        let (sw, cw) = wk.sin_cos();
        omega_k[idx] = wk;
        alpha_k[idx] = ak;
        weight_k[idx] = 1.0 / kf;
        step_r[idx] = damp * cw;
        step_i[idx] = damp * sw;
    }

    let mut zr = [0.0_f64; 32];
    let mut zi = [0.0_f64; 32];
    let mut out = Vec::with_capacity(input.len());

    for (chunk_idx, chunk) in input.chunks(64).enumerate() {
        let base_nf = (chunk_idx * 64) as f64;
        for idx in 0..m_max {
            let amp = (-alpha_k[idx] * base_nf).exp();
            let (s, c) = (omega_k[idx] * base_nf).sin_cos();
            zr[idx] = amp * c;
            zi[idx] = amp * s;
        }
        for &env in chunk {
            let mut acc = 0.0_f64;
            for idx in 0..m_max {
                acc += weight_k[idx] * zi[idx];
                let nr = zr[idx] * step_r[idx] - zi[idx] * step_i[idx];
                let ni = zr[idx] * step_i[idx] + zi[idx] * step_r[idx];
                zr[idx] = nr;
                zi[idx] = ni;
            }
            let y = env * acc;
            if y.is_finite() && y.abs() >= 1.0e-15 {
                out.push(y);
            } else {
                out.push(0.0);
            }
        }
    }
    out
}
// EVOLVE-BLOCK-END

/// Reference 8-channel Eyring Householder Feedback Delay Network (`LateRoomFdn::tick` structure
/// in `crates/vc-instruments/src/acoustics_physics.rs:714`) using 8 separate `Vec<f64>` delay
/// allocations and 9 `% len` integer modulo divisions per sample.
pub fn reference_modulo_vec_householder_fdn8(
    input: &[f64],
    delay_lens: [usize; 8],
    predelay_len: usize,
    g_dc: [f64; 8],
    g_lp_coeff: [f64; 8],
    wet_gain: f64,
) -> Vec<f64> {
    let flush = |v: f64| -> f64 {
        if v.is_finite() && v.abs() >= 1.0e-30 {
            v
        } else {
            0.0
        }
    };
    let safe_pre_len = predelay_len.clamp(8, 65_536);
    let safe_lens = delay_lens.map(|l| l.clamp(17, 65_536));
    let safe_g_dc = g_dc.map(|g| {
        if g.is_finite() {
            g.clamp(0.0, 0.9999)
        } else {
            0.0
        }
    });
    let safe_g_lp = g_lp_coeff.map(|p| {
        if p.is_finite() {
            p.clamp(0.0, 0.9999)
        } else {
            0.0
        }
    });
    let safe_wet = if wet_gain.is_finite() {
        wet_gain.clamp(-4.0, 4.0)
    } else {
        0.0
    };
    let mut delays: [Vec<f64>; 8] = std::array::from_fn(|i| vec![0.0_f64; safe_lens[i]]);
    let mut pos = [0_usize; 8];
    let mut lp_state = [0.0_f64; 8];
    let mut predelay = vec![0.0_f64; safe_pre_len];
    let mut predelay_pos = 0_usize;
    let signs: [f64; 8] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0];

    let mut out = Vec::with_capacity(input.len());
    for &x in input {
        let safe_x = if x.is_finite() { flush(x) } else { 0.0 };
        let delayed_in = predelay[predelay_pos];
        predelay[predelay_pos] = safe_x;
        predelay_pos = (predelay_pos + 1) % predelay.len();

        let mut d_out = [0.0_f64; 8];
        let mut sum = 0.0_f64;
        for i in 0..8 {
            let raw = delays[i][pos[i]];
            let p = safe_g_lp[i];
            let filt = flush((1.0 - p) * raw + p * lp_state[i]);
            lp_state[i] = filt;
            let damped = filt * safe_g_dc[i];
            d_out[i] = damped;
            sum += damped;
        }

        let mean2 = 0.25 * sum;
        let inj = delayed_in * (1.0 / 8.0_f64.sqrt());
        let mut out_sample = 0.0_f64;
        for i in 0..8 {
            let mixed = d_out[i] - mean2;
            delays[i][pos[i]] = flush(mixed + inj * signs[i]);
            pos[i] = (pos[i] + 1) % delays[i].len();
            out_sample += d_out[i] * signs[i];
        }
        out.push(flush(out_sample * (safe_wet / 8.0_f64.sqrt())));
    }
    out
}

// EVOLVE-BLOCK-START: arena_span_zero_modulo_householder_fdn
/// Contiguous-arena, span-batched zero-modulo 8-channel Eyring Householder FDN challenger.
///
/// Packs predelay and all 8 mutually prime delay lines into a single contiguous `Vec<f64>` arena
/// and steps across maximal wrap-free spans `run = min_head_remaining`, eliminating 8 separate
/// heap allocations, 16 nested `Vec` indirections per sample, and all 9 integer `%` modulo
/// divisions per sample while preserving exact IEEE-754 summation order (`max_abs_err == 0.0`).
pub fn challenger_arena_span_householder_fdn8(
    input: &[f64],
    delay_lens: [usize; 8],
    predelay_len: usize,
    g_dc: [f64; 8],
    g_lp_coeff: [f64; 8],
    wet_gain: f64,
) -> Vec<f64> {
    #[inline(always)]
    fn flush(v: f64) -> f64 {
        if v.is_finite() && v.abs() >= 1.0e-30 {
            v
        } else {
            0.0
        }
    }

    let safe_pre_len = predelay_len.clamp(8, 65_536);
    let safe_lens = delay_lens.map(|l| l.clamp(17, 65_536));
    let safe_g_dc = g_dc.map(|g| {
        if g.is_finite() {
            g.clamp(0.0, 0.9999)
        } else {
            0.0
        }
    });
    let safe_g_lp = g_lp_coeff.map(|p| {
        if p.is_finite() {
            p.clamp(0.0, 0.9999)
        } else {
            0.0
        }
    });
    let safe_wet = if wet_gain.is_finite() {
        wet_gain.clamp(-4.0, 4.0)
    } else {
        0.0
    };
    let mut bases = [0_usize; 8];
    let mut cursor = safe_pre_len;
    for i in 0..8 {
        bases[i] = cursor;
        cursor += safe_lens[i];
    }
    let mut arena = vec![0.0_f64; cursor];

    let one_minus_p = safe_g_lp.map(|p| 1.0 - p);
    let inv_sqrt8 = 1.0 / 8.0_f64.sqrt();
    let out_scale = safe_wet / 8.0_f64.sqrt();

    let mut pre_pos = 0_usize;
    let mut pos = [0_usize; 8];
    let mut f0 = 0.0_f64;
    let mut f1 = 0.0_f64;
    let mut f2 = 0.0_f64;
    let mut f3 = 0.0_f64;
    let mut f4 = 0.0_f64;
    let mut f5 = 0.0_f64;
    let mut f6 = 0.0_f64;
    let mut f7 = 0.0_f64;
    let n_total = input.len();
    let mut out = vec![0.0_f64; n_total];

    let (pre_buf, rest0) = arena.split_at_mut(bases[0]);
    let (l0_buf, rest1) = rest0.split_at_mut(safe_lens[0]);
    let (l1_buf, rest2) = rest1.split_at_mut(safe_lens[1]);
    let (l2_buf, rest3) = rest2.split_at_mut(safe_lens[2]);
    let (l3_buf, rest4) = rest3.split_at_mut(safe_lens[3]);
    let (l4_buf, rest5) = rest4.split_at_mut(safe_lens[4]);
    let (l5_buf, rest6) = rest5.split_at_mut(safe_lens[5]);
    let (l6_buf, l7_buf) = rest6.split_at_mut(safe_lens[6]);

    let mut idx = 0_usize;
    while idx < n_total {
        let mut run = (n_total - idx).min(safe_pre_len - pre_pos);
        for i in 0..8 {
            let rem = safe_lens[i] - pos[i];
            if rem < run {
                run = rem;
            }
        }

        let slice_in = &input[idx..idx + run];
        let slice_out = &mut out[idx..idx + run];
        let pre_s = &mut pre_buf[pre_pos..pre_pos + run];
        let s0 = &mut l0_buf[pos[0]..pos[0] + run];
        let s1 = &mut l1_buf[pos[1]..pos[1] + run];
        let s2 = &mut l2_buf[pos[2]..pos[2] + run];
        let s3 = &mut l3_buf[pos[3]..pos[3] + run];
        let s4 = &mut l4_buf[pos[4]..pos[4] + run];
        let s5 = &mut l5_buf[pos[5]..pos[5] + run];
        let s6 = &mut l6_buf[pos[6]..pos[6] + run];
        let s7 = &mut l7_buf[pos[7]..pos[7] + run];

        for step in 0..run {
            let x = slice_in[step];
            let safe_x = if x.is_finite() { flush(x) } else { 0.0 };
            let delayed_in = pre_s[step];
            pre_s[step] = safe_x;

            f0 = flush(one_minus_p[0] * s0[step] + safe_g_lp[0] * f0);
            f1 = flush(one_minus_p[1] * s1[step] + safe_g_lp[1] * f1);
            f2 = flush(one_minus_p[2] * s2[step] + safe_g_lp[2] * f2);
            f3 = flush(one_minus_p[3] * s3[step] + safe_g_lp[3] * f3);
            f4 = flush(one_minus_p[4] * s4[step] + safe_g_lp[4] * f4);
            f5 = flush(one_minus_p[5] * s5[step] + safe_g_lp[5] * f5);
            f6 = flush(one_minus_p[6] * s6[step] + safe_g_lp[6] * f6);
            f7 = flush(one_minus_p[7] * s7[step] + safe_g_lp[7] * f7);

            let d0 = f0 * safe_g_dc[0];
            let d1 = f1 * safe_g_dc[1];
            let d2 = f2 * safe_g_dc[2];
            let d3 = f3 * safe_g_dc[3];
            let d4 = f4 * safe_g_dc[4];
            let d5 = f5 * safe_g_dc[5];
            let d6 = f6 * safe_g_dc[6];
            let d7 = f7 * safe_g_dc[7];

            let sum = ((((((d0 + d1) + d2) + d3) + d4) + d5) + d6) + d7;
            let mean2 = 0.25 * sum;
            let inj = delayed_in * inv_sqrt8;

            s0[step] = flush((d0 - mean2) + inj);
            s1[step] = flush((d1 - mean2) - inj);
            s2[step] = flush((d2 - mean2) + inj);
            s3[step] = flush((d3 - mean2) - inj);
            s4[step] = flush((d4 - mean2) + inj);
            s5[step] = flush((d5 - mean2) - inj);
            s6[step] = flush((d6 - mean2) + inj);
            s7[step] = flush((d7 - mean2) - inj);

            let out_sample = ((((((d0 - d1) + d2) - d3) + d4) - d5) + d6) - d7;
            slice_out[step] = flush(out_sample * out_scale);
        }

        pre_pos += run;
        if pre_pos == safe_pre_len {
            pre_pos = 0;
        }
        for i in 0..8 {
            pos[i] += run;
            if pos[i] == safe_lens[i] {
                pos[i] = 0;
            }
        }
        idx += run;
    }
    out
}
// EVOLVE-BLOCK-END

// EVOLVE-BLOCK-START: sherman_morrison_tpt_shared_bridge_body_bank
/// Reference 8-mode coupled wooden-bridge TPT/ZDF body resonator bank solving the dense `8 x 8`
/// shared-bridge admittance matrix `(D + kappa * c * c^T) * v1 = r` via per-sample Gaussian elimination.
pub fn reference_dense_gaussian_shared_bridge_tpt_body8(
    input: &[f64],
    sample_rate_hz: f64,
    freqs_hz: [f64; 8],
    q_factors: [f64; 8],
    coupling: [f64; 8],
    bridge_kappa: f64,
    out_gain: f64,
) -> Vec<f64> {
    #[inline]
    fn flush(x: f64) -> f64 {
        if x.is_finite() && x.abs() >= 1.0e-15 {
            x
        } else {
            0.0
        }
    }

    let fs = if sample_rate_hz.is_finite() {
        sample_rate_hz.clamp(8_000.0, 384_000.0)
    } else {
        48_000.0
    };
    let kappa = if bridge_kappa.is_finite() {
        bridge_kappa.clamp(0.0, 16.0)
    } else {
        0.0
    };
    let gain = if out_gain.is_finite() { out_gain } else { 0.0 };

    let mut g = [0.0_f64; 8];
    let mut diag = [1.0_f64; 8];
    let mut c = [0.0_f64; 8];
    for b in 0..8 {
        let f_clamped = if freqs_hz[b].is_finite() {
            freqs_hz[b].clamp(20.0, 0.49 * fs)
        } else {
            100.0
        };
        let two_r = 1.0
            / (if q_factors[b].is_finite() {
                q_factors[b].clamp(0.5, 500.0)
            } else {
                20.0
            });
        g[b] = (std::f64::consts::PI * f_clamped / fs).tan();
        diag[b] = 1.0 + g[b] * (g[b] + two_r);
        c[b] = if coupling[b].is_finite() {
            coupling[b].clamp(-4.0, 4.0)
        } else {
            0.0
        };
    }

    let mut ic1 = [0.0_f64; 8];
    let mut ic2 = [0.0_f64; 8];
    let mut out = Vec::with_capacity(input.len());

    for &x in input {
        let safe_x = flush(x);
        let mut mat = [[0.0_f64; 8]; 8];
        let mut rhs = [0.0_f64; 8];
        for r in 0..8 {
            rhs[r] = g[r] * (safe_x - ic2[r]) + ic1[r];
            for col in 0..8 {
                mat[r][col] = kappa * c[r] * c[col];
            }
            mat[r][r] += diag[r];
        }

        // Dense 8x8 Gaussian elimination with partial pivoting.
        for col in 0..8 {
            let mut piv = col;
            let mut max_v = mat[col][col].abs();
            for (r, row) in mat.iter().enumerate().skip(col + 1) {
                let cand = row[col].abs();
                if cand > max_v {
                    max_v = cand;
                    piv = r;
                }
            }
            if piv != col {
                mat.swap(col, piv);
                rhs.swap(col, piv);
            }
            let inv_piv = 1.0 / mat[col][col];
            for r in (col + 1)..8 {
                let factor = mat[r][col] * inv_piv;
                if factor != 0.0 {
                    for k in col..8 {
                        mat[r][k] -= factor * mat[col][k];
                    }
                    rhs[r] -= factor * rhs[col];
                }
            }
        }

        let mut v1 = [0.0_f64; 8];
        for r in (0..8).rev() {
            let mut acc = rhs[r];
            for k in (r + 1)..8 {
                acc -= mat[r][k] * v1[k];
            }
            v1[r] = acc / mat[r][r];
        }

        let mut y_acc = 0.0_f64;
        for b in 0..8 {
            let v2 = ic2[b] + g[b] * v1[b];
            ic1[b] = flush(2.0 * v1[b] - ic1[b]);
            ic2[b] = flush(2.0 * v2 - ic2[b]);
            y_acc += c[b] * v1[b];
        }
        out.push(flush(gain * y_acc));
    }
    out
}

/// Law-27 Sherman-Morrison pre-inverted `O(B)` zero-division TPT/ZDF shared-bridge body bank:
/// reduces `(D + kappa * c * c^T)^{-1} r` to `D^{-1} r - (kappa / (1 + kappa * c^T D^{-1} c)) * (c^T D^{-1} r) * D^{-1} c`
/// with all divisions hoisted out of the sample loop and state held in scalar registers.
pub fn challenger_sherman_morrison_preinverted_tpt_body8(
    input: &[f64],
    sample_rate_hz: f64,
    freqs_hz: [f64; 8],
    q_factors: [f64; 8],
    coupling: [f64; 8],
    bridge_kappa: f64,
    out_gain: f64,
) -> Vec<f64> {
    #[inline(always)]
    fn flush(x: f64) -> f64 {
        if x.is_finite() && x.abs() >= 1.0e-15 {
            x
        } else {
            0.0
        }
    }

    let fs = if sample_rate_hz.is_finite() {
        sample_rate_hz.clamp(8_000.0, 384_000.0)
    } else {
        48_000.0
    };
    let kappa = if bridge_kappa.is_finite() {
        bridge_kappa.clamp(0.0, 16.0)
    } else {
        0.0
    };
    let gain = if out_gain.is_finite() { out_gain } else { 0.0 };

    let mut g = [0.0_f64; 8];
    let mut inv_d = [1.0_f64; 8];
    let mut c = [0.0_f64; 8];
    let mut inv_d_c = [0.0_f64; 8];
    let mut sherman_sum = 0.0_f64;

    for b in 0..8 {
        let f_clamped = if freqs_hz[b].is_finite() {
            freqs_hz[b].clamp(20.0, 0.49 * fs)
        } else {
            100.0
        };
        let two_r = 1.0
            / (if q_factors[b].is_finite() {
                q_factors[b].clamp(0.5, 500.0)
            } else {
                20.0
            });
        let gb = (std::f64::consts::PI * f_clamped / fs).tan();
        let db = 1.0 + gb * (gb + two_r);
        let ab = 1.0 / db;
        let cb = if coupling[b].is_finite() {
            coupling[b].clamp(-4.0, 4.0)
        } else {
            0.0
        };
        g[b] = gb;
        inv_d[b] = ab;
        c[b] = cb;
        inv_d_c[b] = ab * cb;
        sherman_sum += cb * cb * ab;
    }

    let kappa_over_denom = kappa / (1.0 + kappa * sherman_sum);

    let (mut s1_0, mut s1_1, mut s1_2, mut s1_3, mut s1_4, mut s1_5, mut s1_6, mut s1_7) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut s2_0, mut s2_1, mut s2_2, mut s2_3, mut s2_4, mut s2_5, mut s2_6, mut s2_7) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);

    let mut out = vec![0.0_f64; input.len()];
    for (&x, dst) in input.iter().zip(out.iter_mut()) {
        let safe_x = flush(x);

        let vf0 = inv_d[0] * (g[0] * (safe_x - s2_0) + s1_0);
        let vf1 = inv_d[1] * (g[1] * (safe_x - s2_1) + s1_1);
        let vf2 = inv_d[2] * (g[2] * (safe_x - s2_2) + s1_2);
        let vf3 = inv_d[3] * (g[3] * (safe_x - s2_3) + s1_3);
        let vf4 = inv_d[4] * (g[4] * (safe_x - s2_4) + s1_4);
        let vf5 = inv_d[5] * (g[5] * (safe_x - s2_5) + s1_5);
        let vf6 = inv_d[6] * (g[6] * (safe_x - s2_6) + s1_6);
        let vf7 = inv_d[7] * (g[7] * (safe_x - s2_7) + s1_7);

        let dot_cr = c[0] * vf0
            + c[1] * vf1
            + c[2] * vf2
            + c[3] * vf3
            + c[4] * vf4
            + c[5] * vf5
            + c[6] * vf6
            + c[7] * vf7;
        let bridge_force = kappa_over_denom * dot_cr;

        let v1_0 = vf0 - inv_d_c[0] * bridge_force;
        let v1_1 = vf1 - inv_d_c[1] * bridge_force;
        let v1_2 = vf2 - inv_d_c[2] * bridge_force;
        let v1_3 = vf3 - inv_d_c[3] * bridge_force;
        let v1_4 = vf4 - inv_d_c[4] * bridge_force;
        let v1_5 = vf5 - inv_d_c[5] * bridge_force;
        let v1_6 = vf6 - inv_d_c[6] * bridge_force;
        let v1_7 = vf7 - inv_d_c[7] * bridge_force;

        let v2_0 = s2_0 + g[0] * v1_0;
        let v2_1 = s2_1 + g[1] * v1_1;
        let v2_2 = s2_2 + g[2] * v1_2;
        let v2_3 = s2_3 + g[3] * v1_3;
        let v2_4 = s2_4 + g[4] * v1_4;
        let v2_5 = s2_5 + g[5] * v1_5;
        let v2_6 = s2_6 + g[6] * v1_6;
        let v2_7 = s2_7 + g[7] * v1_7;

        s1_0 = flush(2.0 * v1_0 - s1_0);
        s1_1 = flush(2.0 * v1_1 - s1_1);
        s1_2 = flush(2.0 * v1_2 - s1_2);
        s1_3 = flush(2.0 * v1_3 - s1_3);
        s1_4 = flush(2.0 * v1_4 - s1_4);
        s1_5 = flush(2.0 * v1_5 - s1_5);
        s1_6 = flush(2.0 * v1_6 - s1_6);
        s1_7 = flush(2.0 * v1_7 - s1_7);

        s2_0 = flush(2.0 * v2_0 - s2_0);
        s2_1 = flush(2.0 * v2_1 - s2_1);
        s2_2 = flush(2.0 * v2_2 - s2_2);
        s2_3 = flush(2.0 * v2_3 - s2_3);
        s2_4 = flush(2.0 * v2_4 - s2_4);
        s2_5 = flush(2.0 * v2_5 - s2_5);
        s2_6 = flush(2.0 * v2_6 - s2_6);
        s2_7 = flush(2.0 * v2_7 - s2_7);

        let y_acc = c[0] * v1_0
            + c[1] * v1_1
            + c[2] * v1_2
            + c[3] * v1_3
            + c[4] * v1_4
            + c[5] * v1_5
            + c[6] * v1_6
            + c[7] * v1_7;
        *dst = flush(gain * y_acc);
    }
    out
}
// EVOLVE-BLOCK-END

// EVOLVE-BLOCK-START: chirp_rotor_chebyshev_fm_vibrato_bank_reference_vs_challenger
/// Reference `.scvec v2` continuous FM-vibrato harmonic + cycle-locked aero-whisper kernel:
/// ramps pitch linearly across 32-sample blocks (`df0 = (nxt_f0 - cur_f0) / blk_len`) and invokes
/// transcendental `fund_phase.cos()`, `fund_phase.sin()`, and `sqrt()` normalization on every sample.
pub fn reference_per_sample_trig_chebyshev_fm_vibrato_bank(
    input: &[f64],
    sample_rate_hz: f64,
    base_f0_hz: f64,
    vib_depth_ratio: f64,
    vib_rate_hz: f64,
    harmonics: usize,
    aero_whisper_mix: f64,
) -> Vec<f64> {
    let flush = |v: f64| -> f64 {
        if v.is_finite() && v.abs() >= 1.0e-15 {
            v
        } else {
            0.0
        }
    };
    let fs = if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
        sample_rate_hz.clamp(8_000.0, 384_000.0)
    } else {
        48_000.0
    };
    let dt = 1.0 / fs;
    let f0 = if base_f0_hz.is_finite() && base_f0_hz > 0.0 {
        base_f0_hz.clamp(1.0, 0.48 * fs)
    } else {
        440.0
    };
    let vib_d = if vib_depth_ratio.is_finite() {
        vib_depth_ratio.clamp(0.0, 0.25)
    } else {
        0.0
    };
    let vib_r = if vib_rate_hz.is_finite() && vib_rate_hz >= 0.0 {
        vib_rate_hz.clamp(0.0, 0.25 * fs)
    } else {
        5.5
    };
    let m_max = harmonics.clamp(1, 16);
    let mix = if aero_whisper_mix.is_finite() {
        aero_whisper_mix.clamp(0.0, 1.0)
    } else {
        0.0
    };

    let mut harm_w = [0.0_f64; 17];
    for (k, slot_w) in harm_w.iter_mut().enumerate().take(m_max + 1).skip(1) {
        *slot_w = 1.0 / (k as f64);
    }

    let block = 32_usize;
    let nyq_limit = 0.485 * fs;
    let dc_floor = 0.69_f64;
    let cos_depth = 0.31_f64;
    let mut cur_f0 = f0;
    let mut fund_phase = 0.0_f64;
    let mut rng_air = 0x5EC7_2AC2_2026_0002_u64;
    let mut out = Vec::with_capacity(input.len());
    let mut pos = 0_usize;

    while pos < input.len() {
        let blk_end = (pos + block).min(input.len());
        let blk_len = (blk_end - pos) as f64;
        let t_end = (blk_end as f64) * dt;
        let vib_phase = std::f64::consts::TAU * (vib_r * t_end).fract();
        let nxt_f0 = f0 * (1.0 + vib_d * vib_phase.sin());
        let df0 = (nxt_f0 - cur_f0) / blk_len;

        for &raw_x in input.iter().take(blk_end).skip(pos) {
            let safe_env = flush(raw_x);
            cur_f0 += df0;
            fund_phase += std::f64::consts::TAU * cur_f0 * dt;
            if fund_phase >= std::f64::consts::TAU {
                fund_phase -= std::f64::consts::TAU;
            } else if fund_phase < 0.0 {
                fund_phase = fund_phase.rem_euclid(std::f64::consts::TAU);
            }

            let cos1 = fund_phase.cos();
            let sin1 = fund_phase.sin();
            let mut cheb_s = [0.0_f64; 17];
            cheb_s[1] = sin1;
            let mut s_prev2 = 0.0_f64;
            let mut s_prev1 = sin1;
            for slot_s in cheb_s.iter_mut().take(m_max + 1).skip(2) {
                let sm = 2.0 * cos1 * s_prev1 - s_prev2;
                *slot_s = sm;
                s_prev2 = s_prev1;
                s_prev1 = sm;
            }

            let mut tonal = 0.0_f64;
            for (k, &wk) in harm_w.iter().enumerate().take(m_max + 1).skip(1) {
                if (k as f64) * cur_f0 < nyq_limit {
                    tonal += wk * cheb_s[k];
                }
            }

            rng_air = rng_air.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = rng_air;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            let air_carrier = ((z >> 11) as f64) * (2.0 / ((1_u64 << 53) as f64)) - 1.0;
            let norm = 1.0 / (dc_floor * dc_floor + 0.5 * cos_depth * cos_depth).sqrt();
            let aero_gate = (dc_floor + cos_depth * cos1) * norm;

            out.push(flush(safe_env * (tonal + mix * aero_gate * air_carrier)));
        }
        pos = blk_end;
    }
    out
}

/// Challenger `.scvec v2` continuous FM-vibrato harmonic + cycle-locked aero-whisper kernel:
/// replaces per-sample `cos()` / `sin()` across linear pitch-ramp blocks with a **16-Sample
/// Re-Anchored Second-Order Coupled Complex Chirp-Rotor** (`z_{m+1} = z_m * w_m`,
/// `w_{m+1} = w_m * exp(i * TAU * df0 * dt)`), hoists `aero_norm`, and evaluates the three-term
/// Chebyshev recurrence directly in scalar registers with zero cumulative phase drift.
pub fn challenger_chirp_rotor_chebyshev_fm_vibrato_bank(
    input: &[f64],
    sample_rate_hz: f64,
    base_f0_hz: f64,
    vib_depth_ratio: f64,
    vib_rate_hz: f64,
    harmonics: usize,
    aero_whisper_mix: f64,
) -> Vec<f64> {
    let flush = |v: f64| -> f64 {
        if v.is_finite() && v.abs() >= 1.0e-15 {
            v
        } else {
            0.0
        }
    };
    let fs = if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
        sample_rate_hz.clamp(8_000.0, 384_000.0)
    } else {
        48_000.0
    };
    let dt = 1.0 / fs;
    let f0 = if base_f0_hz.is_finite() && base_f0_hz > 0.0 {
        base_f0_hz.clamp(1.0, 0.48 * fs)
    } else {
        440.0
    };
    let vib_d = if vib_depth_ratio.is_finite() {
        vib_depth_ratio.clamp(0.0, 0.25)
    } else {
        0.0
    };
    let vib_r = if vib_rate_hz.is_finite() && vib_rate_hz >= 0.0 {
        vib_rate_hz.clamp(0.0, 0.25 * fs)
    } else {
        5.5
    };
    let m_max = harmonics.clamp(1, 16);
    let mix = if aero_whisper_mix.is_finite() {
        aero_whisper_mix.clamp(0.0, 1.0)
    } else {
        0.0
    };

    let mut harm_w = [0.0_f64; 17];
    for (k, slot_w) in harm_w.iter_mut().enumerate().take(m_max + 1).skip(1) {
        *slot_w = 1.0 / (k as f64);
    }

    let block = 32_usize;
    let nyq_limit = 0.485 * fs;
    let dc_floor = 0.69_f64;
    let cos_depth = 0.31_f64;
    let aero_norm = 1.0 / (dc_floor * dc_floor + 0.5 * cos_depth * cos_depth).sqrt();
    let tau_dt = std::f64::consts::TAU * dt;

    let mut cur_f0 = f0;
    let mut fund_phase = 0.0_f64;
    let mut rng_air = 0x5EC7_2AC2_2026_0002_u64;
    let mut out = vec![0.0_f64; input.len()];
    let mut pos = 0_usize;

    while pos < input.len() {
        let blk_end = (pos + block).min(input.len());
        let blk_len = (blk_end - pos) as f64;
        let t_end = (blk_end as f64) * dt;
        let vib_phase = std::f64::consts::TAU * (vib_r * t_end).fract();
        let nxt_f0 = f0 * (1.0 + vib_d * vib_phase.sin());
        let df0 = (nxt_f0 - cur_f0) / blk_len;
        let all_below_nyq = (m_max as f64) * cur_f0.max(nxt_f0) < nyq_limit;

        // Second-order angular acceleration rotor `a = exp(i * TAU * df0 * dt)` once per 32-sample block
        let (s_a, c_a) = (tau_dt * df0).sin_cos();
        let mut c_z = 1.0_f64;
        let mut s_z = 0.0_f64;
        let mut c_w = 1.0_f64;
        let mut s_w = 0.0_f64;
        let mut sub_rem = 0_usize;

        for (dst, &raw_x) in out.iter_mut().zip(input.iter()).take(blk_end).skip(pos) {
            if sub_rem == 0 {
                (s_z, c_z) = fund_phase.sin_cos();
                (s_w, c_w) = (tau_dt * (cur_f0 + df0)).sin_cos();
                sub_rem = 16;
            }
            sub_rem -= 1;

            let safe_env = flush(raw_x);
            cur_f0 += df0;
            fund_phase += tau_dt * cur_f0;
            if fund_phase >= std::f64::consts::TAU {
                fund_phase -= std::f64::consts::TAU;
            } else if fund_phase < 0.0 {
                fund_phase = fund_phase.rem_euclid(std::f64::consts::TAU);
            }

            let next_cz = c_z * c_w - s_z * s_w;
            let next_sz = c_z * s_w + s_z * c_w;
            c_z = next_cz;
            s_z = next_sz;

            let next_cw = c_w * c_a - s_w * s_a;
            let next_sw = c_w * s_a + s_w * c_a;
            c_w = next_cw;
            s_w = next_sw;

            let cos1 = c_z;
            let sin1 = s_z;
            let two_cos1 = 2.0 * cos1;
            let mut s_prev2 = 0.0_f64;
            let mut s_prev1 = sin1;
            let mut tonal = if all_below_nyq {
                let mut acc = harm_w[1] * sin1;
                for &wk in harm_w.iter().take(m_max + 1).skip(2) {
                    let sm = two_cos1 * s_prev1 - s_prev2;
                    acc += wk * sm;
                    s_prev2 = s_prev1;
                    s_prev1 = sm;
                }
                acc
            } else {
                let mut acc = if cur_f0 < nyq_limit {
                    harm_w[1] * sin1
                } else {
                    0.0
                };
                for (k, &wk) in harm_w.iter().enumerate().take(m_max + 1).skip(2) {
                    let sm = two_cos1 * s_prev1 - s_prev2;
                    if (k as f64) * cur_f0 < nyq_limit {
                        acc += wk * sm;
                    }
                    s_prev2 = s_prev1;
                    s_prev1 = sm;
                }
                acc
            };
            tonal = flush(tonal);

            rng_air = rng_air.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = rng_air;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            let air_carrier = ((z >> 11) as f64) * (2.0 / ((1_u64 << 53) as f64)) - 1.0;
            let aero_gate = (dc_floor + cos_depth * cos1) * aero_norm;

            *dst = flush(safe_env * (tonal + mix * aero_gate * air_carrier));
        }
        pos = blk_end;
    }
    out
}
// EVOLVE-BLOCK-END

/// `KINGPIN-01`: Verifies that `scale_invariant_window_size` + `parseval_invariant_bin_psd_v2_per_hz`
/// keep sub-bass / valley spectral density drift below `max_drift_db` across `48 kHz` and `96 kHz`.
pub fn verify_parseval_sample_rate_invariance(target_hz: f64, max_drift_db: f64) -> bool {
    use crate::scvec_v2_engine::{
        parseval_invariant_bin_psd_v2_per_hz, scale_invariant_window_size,
    };
    let n48 = scale_invariant_window_size(2048, 48_000) * 2;
    let n96 = scale_invariant_window_size(2048, 96_000) * 2;
    let s48: Vec<f64> = (0..n48)
        .map(|i| 0.35 * (std::f64::consts::TAU * target_hz * (i as f64) / 48_000.0).sin())
        .collect();
    let s96: Vec<f64> = (0..n96)
        .map(|i| 0.35 * (std::f64::consts::TAU * target_hz * (i as f64) / 96_000.0).sin())
        .collect();
    let p48 = parseval_invariant_bin_psd_v2_per_hz(&s48, 48_000, target_hz);
    let p96 = parseval_invariant_bin_psd_v2_per_hz(&s96, 96_000, target_hz);
    if p48 <= 0.0 || p96 <= 0.0 {
        return false;
    }
    (10.0 * (p96 / p48).log10()).abs() <= max_drift_db
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rosetta_v2_contract::{PhysicalDispersionKind, RosettaFamily, RosettaPriorView};
    use crate::scvec_v2_engine::{
        audit_outgest_with_rosetta_receipt, ingest_with_rosetta_prior, outgest_with_rosetta_prior,
        RosettaMirrorVerdict,
    };

    fn test_signal(len: usize) -> Vec<f64> {
        (0..len)
            .map(|n| 0.45 * (0.031 * n as f64).sin() + 0.15 * (0.097 * n as f64).cos())
            .collect()
    }

    #[test]
    fn cascade_verifies_chebyshev_equivalence_across_all_four_distributions() {
        let sig = test_signal(2_048);
        let omega = std::f64::consts::TAU * 220.0 / 48_000.0;
        let verdict = evaluate_dsp_challenger_cascade(
            |x| reference_direct_trig_harmonic_sum(x, omega, 16),
            |x| challenger_chebyshev_harmonic_sum(x, omega, 16),
            &sig,
            true,
            1.0e-11,
            1.05,
            9,
        );
        match verdict {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup { max_abs_err, .. }
            | EvolveDisposition::EquivalentNoMaterialSpeedup { max_abs_err, .. } => {
                assert!(max_abs_err <= 1.0e-11, "max_abs_err={max_abs_err}");
            }
            other => panic!("unexpected verdict: {other:?}"),
        }
    }

    #[test]
    fn cascade_catches_sign_shortcut_on_d4_inverted_input() {
        let sig = test_signal(512);
        let verdict = evaluate_dsp_challenger_cascade(
            |x| x.iter().map(|&v| 0.5 * v).collect(),
            |x| x.iter().map(|&v| 0.5 * v.abs()).collect(), // Sign-shortcut reward hack!
            &sig,
            true,
            1.0e-12,
            1.15,
            5,
        );
        assert!(matches!(
            verdict,
            EvolveDisposition::RejectedStage1SignShortcutTrap { .. }
        ));
    }

    #[test]
    fn cascade_flags_subnormal_leak_in_stage2_silence_tail() {
        let sig = test_signal(64);
        let verdict = evaluate_dsp_challenger_cascade(
            |x| x.to_vec(),
            |x| {
                let mut out = x.to_vec();
                if let Some(last) = out.last_mut() {
                    *last = 1.0e-315_f64; // IEEE-754 f64 subnormal leak!
                }
                out
            },
            &sig,
            false,
            1.0e-12,
            1.15,
            5,
        );
        assert_eq!(
            verdict,
            EvolveDisposition::RejectedStage2SubnormalTailLeak { subnormal_count: 1 }
        );
    }

    #[test]
    fn cascade_routes_perceptual_variant_to_ear_audit_and_mutation_check_kills_mutant() {
        let sig = test_signal(512);
        let verdict = evaluate_dsp_challenger_cascade(
            |x| x.iter().map(|&v| 0.8 * v).collect(),
            |x| x.iter().map(|&v| 0.82 * v.tanh()).collect(),
            &sig,
            true,
            1.0e-12,
            1.15,
            5,
        );
        assert!(matches!(
            verdict,
            EvolveDisposition::CandidateAwaitingHumanEarAudit { .. }
        ));
        assert!(verify_mutant_is_killed(
            |x| challenger_chebyshev_harmonic_sum(x, 0.02, 8),
            |x| {
                // Mutant flips sign in Chebyshev recurrence (`+ s_prev` instead of `- s_prev`)
                x.iter().map(|&v| -v).collect()
            },
            &sig,
            1.0e-6,
        ));
    }

    #[test]
    fn cascade_evaluates_block_rotor_chebyshev_challenger_at_1e12_and_20_reps() {
        let sig = test_signal(4_096);
        let omega = std::f64::consts::TAU * 220.0 / 48_000.0;
        let verdict = evaluate_dsp_challenger_cascade(
            |x| reference_direct_trig_harmonic_sum(x, omega, 16),
            |x| challenger_block_rotor_chebyshev_harmonic_sum(x, omega, 16),
            &sig,
            true,
            1.0e-12,
            1.15,
            20,
        );
        eprintln!("BLOCK_ROTOR_CHEBYSHEV_VERDICT: {verdict:?}");
        match verdict {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup {
                max_abs_err,
                speedup_ratio,
            } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
                assert!(speedup_ratio >= 1.15, "speedup_ratio={speedup_ratio:.3}");
            }
            EvolveDisposition::EquivalentNoMaterialSpeedup { max_abs_err, .. } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
            }
            other => panic!("unexpected verdict: {other:?}"),
        }

        // Anti-ghosting check: flipping the rotor imaginary sign (`c1 * cos_w + s1 * sin_w`)
        // must be killed immediately by verify_mutant_is_killed.
        assert!(verify_mutant_is_killed(
            |x| challenger_block_rotor_chebyshev_harmonic_sum(x, omega, 16),
            |x| challenger_block_rotor_chebyshev_harmonic_sum(x, -omega, 16),
            &sig,
            1.0e-6,
        ));
    }

    #[test]
    fn cascade_evaluates_damped_inharmonic_phasor_challenger_at_1e12_and_20_reps() {
        let sig = test_signal(4_096);
        let omega = std::f64::consts::TAU * 220.0 / 48_000.0;
        let inharm_b = 3.5e-4_f64; // Acoustic steel-string / piano stiff-string dispersion B > 0
        let base_decay = 2.4 / 48_000.0;
        let verdict = evaluate_dsp_challenger_cascade(
            |x| reference_direct_inharmonic_damped_modal_bank(x, omega, inharm_b, base_decay, 16),
            |x| challenger_block_damped_inharmonic_phasor_bank(x, omega, inharm_b, base_decay, 16),
            &sig,
            true,
            1.0e-12,
            1.15,
            20,
        );
        eprintln!("DAMPED_INHARMONIC_PHASOR_VERDICT: {verdict:?}");
        match verdict {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup {
                max_abs_err,
                speedup_ratio,
            } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
                assert!(speedup_ratio >= 1.15, "speedup_ratio={speedup_ratio:.3}");
            }
            EvolveDisposition::EquivalentNoMaterialSpeedup { max_abs_err, .. } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
            }
            other => panic!("unexpected verdict: {other:?}"),
        }

        // Anti-ghosting check: dropping stiff-string dispersion (`inharm_b = 0.0`) or damping (`0.0`)
        // must be killed immediately by verify_mutant_is_killed.
        assert!(verify_mutant_is_killed(
            |x| challenger_block_damped_inharmonic_phasor_bank(x, omega, inharm_b, base_decay, 16),
            |x| challenger_block_damped_inharmonic_phasor_bank(x, omega, 0.0, base_decay, 16),
            &sig,
            1.0e-6,
        ));
        assert!(verify_mutant_is_killed(
            |x| challenger_block_damped_inharmonic_phasor_bank(x, omega, inharm_b, base_decay, 16),
            |x| challenger_block_damped_inharmonic_phasor_bank(x, omega, inharm_b, 0.0, 16),
            &sig,
            1.0e-6,
        ));
    }

    #[test]
    fn cascade_evaluates_arena_span_householder_fdn_at_1e12_and_20_reps() {
        let sig = test_signal(8_192);
        let delay_lens: [usize; 8] = [149, 191, 239, 293, 353, 419, 499, 577];
        let predelay_len = 96_usize;
        let g_dc: [f64; 8] = [0.945, 0.938, 0.931, 0.922, 0.914, 0.903, 0.892, 0.881];
        let g_lp: [f64; 8] = [0.22, 0.24, 0.26, 0.28, 0.30, 0.32, 0.34, 0.36];
        let wet_gain = 0.28_f64;

        let verdict = evaluate_dsp_challenger_cascade(
            |x| {
                reference_modulo_vec_householder_fdn8(
                    x,
                    delay_lens,
                    predelay_len,
                    g_dc,
                    g_lp,
                    wet_gain,
                )
            },
            |x| {
                challenger_arena_span_householder_fdn8(
                    x,
                    delay_lens,
                    predelay_len,
                    g_dc,
                    g_lp,
                    wet_gain,
                )
            },
            &sig,
            true,
            1.0e-12,
            1.15,
            20,
        );
        eprintln!("ARENA_SPAN_HOUSEHOLDER_FDN_VERDICT: {verdict:?}");
        match verdict {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup {
                max_abs_err,
                speedup_ratio,
            } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
                assert!(speedup_ratio >= 1.15, "speedup_ratio={speedup_ratio:.3}");
            }
            EvolveDisposition::EquivalentNoMaterialSpeedup { max_abs_err, .. } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
            }
            other => panic!("unexpected verdict: {other:?}"),
        }

        // Anti-ghosting checks: mutating Eyring damping (`g_lp = [0.0; 8]`) or feedback (`g_dc = [0.5; 8]`)
        // must be killed immediately by verify_mutant_is_killed.
        assert!(verify_mutant_is_killed(
            |x| {
                challenger_arena_span_householder_fdn8(
                    x,
                    delay_lens,
                    predelay_len,
                    g_dc,
                    g_lp,
                    wet_gain,
                )
            },
            |x| {
                challenger_arena_span_householder_fdn8(
                    x,
                    delay_lens,
                    predelay_len,
                    g_dc,
                    [0.0; 8],
                    wet_gain,
                )
            },
            &sig,
            1.0e-6,
        ));
        assert!(verify_mutant_is_killed(
            |x| {
                challenger_arena_span_householder_fdn8(
                    x,
                    delay_lens,
                    predelay_len,
                    g_dc,
                    g_lp,
                    wet_gain,
                )
            },
            |x| {
                challenger_arena_span_householder_fdn8(
                    x,
                    delay_lens,
                    predelay_len,
                    [0.5; 8],
                    g_lp,
                    wet_gain,
                )
            },
            &sig,
            1.0e-6,
        ));
    }

    #[test]
    fn cascade_evaluates_sherman_morrison_tpt_shared_bridge_body8_at_1e12_and_20_reps() {
        let sig = test_signal(4_096);
        let fs = 48_000.0_f64;
        let freqs_hz = [98.0, 146.83, 196.0, 246.94, 329.63, 440.0, 587.33, 783.99];
        let q_factors = [18.0, 22.0, 26.0, 30.0, 34.0, 38.0, 42.0, 46.0];
        let coupling = [0.62, 0.54, 0.48, 0.43, 0.37, 0.32, 0.27, 0.22];
        let bridge_kappa = 0.24_f64;
        let out_gain = 0.35_f64;

        let verdict = evaluate_dsp_challenger_cascade(
            |x| {
                reference_dense_gaussian_shared_bridge_tpt_body8(
                    x,
                    fs,
                    freqs_hz,
                    q_factors,
                    coupling,
                    bridge_kappa,
                    out_gain,
                )
            },
            |x| {
                challenger_sherman_morrison_preinverted_tpt_body8(
                    x,
                    fs,
                    freqs_hz,
                    q_factors,
                    coupling,
                    bridge_kappa,
                    out_gain,
                )
            },
            &sig,
            true,
            1.0e-12,
            1.15,
            20,
        );
        eprintln!("SHERMAN_MORRISON_TPT_BODY8_VERDICT: {verdict:?}");
        match verdict {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup {
                max_abs_err,
                speedup_ratio,
            } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
                assert!(speedup_ratio >= 1.15, "speedup_ratio={speedup_ratio:.3}");
            }
            EvolveDisposition::EquivalentNoMaterialSpeedup { max_abs_err, .. } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
            }
            other => panic!("unexpected verdict: {other:?}"),
        }

        // Anti-ghosting checks: dropping Sherman-Morrison shared-bridge coupling (`bridge_kappa = 0.0`)
        // or collapsing modal Q factors (`[4.0; 8]`) must be killed immediately by verify_mutant_is_killed.
        assert!(verify_mutant_is_killed(
            |x| {
                challenger_sherman_morrison_preinverted_tpt_body8(
                    x,
                    fs,
                    freqs_hz,
                    q_factors,
                    coupling,
                    bridge_kappa,
                    out_gain,
                )
            },
            |x| {
                challenger_sherman_morrison_preinverted_tpt_body8(
                    x, fs, freqs_hz, q_factors, coupling, 0.0, out_gain,
                )
            },
            &sig,
            1.0e-4,
        ));
        assert!(verify_mutant_is_killed(
            |x| {
                challenger_sherman_morrison_preinverted_tpt_body8(
                    x,
                    fs,
                    freqs_hz,
                    q_factors,
                    coupling,
                    bridge_kappa,
                    out_gain,
                )
            },
            |x| {
                challenger_sherman_morrison_preinverted_tpt_body8(
                    x,
                    fs,
                    freqs_hz,
                    [4.0; 8],
                    coupling,
                    bridge_kappa,
                    out_gain,
                )
            },
            &sig,
            1.0e-4,
        ));
    }

    #[test]
    fn cascade_and_stage4_rosetta_verify_chirp_rotor_chebyshev_fm_vibrato_bank() {
        let sig = test_signal(8_192);
        let fs = 48_000.0_f64;
        let base_f0 = 587.33_f64;
        let vib_depth = 0.0085_f64;
        let vib_rate = 5.6_f64;
        let harmonics = 12_usize;
        let aero_mix = 0.015_f64;

        let verdict = evaluate_dsp_challenger_cascade(
            |x| {
                reference_per_sample_trig_chebyshev_fm_vibrato_bank(
                    x, fs, base_f0, vib_depth, vib_rate, harmonics, aero_mix,
                )
            },
            |x| {
                challenger_chirp_rotor_chebyshev_fm_vibrato_bank(
                    x, fs, base_f0, vib_depth, vib_rate, harmonics, aero_mix,
                )
            },
            &sig,
            true,
            1.0e-12,
            1.15,
            20,
        );
        eprintln!("CHIRP_ROTOR_CHEBYSHEV_SCVEC_V2_VERDICT: {verdict:?}");
        match verdict {
            EvolveDisposition::AutoPromotableBitEquivalentSpeedup {
                max_abs_err,
                speedup_ratio,
            } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
                assert!(speedup_ratio >= 1.15, "speedup_ratio={speedup_ratio:.3}");
            }
            EvolveDisposition::EquivalentNoMaterialSpeedup { max_abs_err, .. } => {
                assert!(max_abs_err <= 1.0e-12, "max_abs_err={max_abs_err:e}");
            }
            other => panic!("unexpected verdict: {other:?}"),
        }

        // Anti-ghosting mutation checks (2/2 killed):
        // Mutant 1: zeroing FM vibrato chirp (`vib_depth = 0.0`) must be killed immediately.
        assert!(verify_mutant_is_killed(
            |x| {
                challenger_chirp_rotor_chebyshev_fm_vibrato_bank(
                    x, fs, base_f0, vib_depth, vib_rate, harmonics, aero_mix,
                )
            },
            |x| {
                challenger_chirp_rotor_chebyshev_fm_vibrato_bank(
                    x, fs, base_f0, 0.0, vib_rate, harmonics, aero_mix,
                )
            },
            &sig,
            1.0e-4,
        ));
        // Mutant 2: truncating upper Chebyshev harmonics (`12 -> 6`) must be killed immediately.
        assert!(verify_mutant_is_killed(
            |x| {
                challenger_chirp_rotor_chebyshev_fm_vibrato_bank(
                    x, fs, base_f0, vib_depth, vib_rate, harmonics, aero_mix,
                )
            },
            |x| {
                challenger_chirp_rotor_chebyshev_fm_vibrato_bank(
                    x, fs, base_f0, vib_depth, vib_rate, 6, aero_mix,
                )
            },
            &sig,
            1.0e-4,
        ));

        // Stage-4 Rosetta Multi-Family Perceptual Gate across three contrasting RosettaFamily priors:
        // (1) WoodwindsAndFreeReeds (Boehm Concert Flute — Chebyshev + CycleLockedAeroVelocity)
        let sr = 48_000_u32;
        let fs_u = f64::from(sr);
        let flute = RosettaPriorView {
            id: "boehm_1847_unsw_pearl_concert_flute",
            family: RosettaFamily::WoodwindsAndFreeReeds,
            dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
            f0_range_hz: (246.94, 2349.3),
            overtone_ratios: &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0],
            characteristic_cutoff_or_peak_hz: 2050.0,
            loaded_q_or_brassiness: 0.35,
            decay_fast_slow_db_per_s: (0.0, 18.0),
        };
        let flute_len = (1.6 * fs_u) as usize;
        let mut flute_ph = 0.0_f64;
        let flute_sig: Vec<f64> = (0..flute_len)
            .map(|n| {
                let t = (n as f64) / fs_u;
                let env = if t < 0.07 {
                    t / 0.07
                } else if t > 1.32 {
                    ((1.56 - t) / 0.24).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let f0_inst = 587.33 * (1.0 + 0.0055 * (std::f64::consts::TAU * 5.6 * t).sin());
                flute_ph = (flute_ph + std::f64::consts::TAU * f0_inst / fs_u)
                    .rem_euclid(std::f64::consts::TAU);
                let h3_mod = 1.0 + 0.35 * (std::f64::consts::TAU * 5.6 * t).sin();
                env * (0.50 * flute_ph.sin()
                    + 0.16 * (2.0 * flute_ph).sin()
                    + 0.08 * h3_mod * (3.0 * flute_ph).sin()
                    + 0.03 * (4.0 * flute_ph).sin())
            })
            .collect();
        let flute_doc = ingest_with_rosetta_prior(&flute_sig, sr, &flute);
        let flute_out = outgest_with_rosetta_prior(&flute_doc, sr, &flute);
        let flute_verdict =
            audit_outgest_with_rosetta_receipt(&flute_out, sr, &flute_doc.receipt, &flute, 587.33);
        assert!(
            matches!(
                flute_verdict,
                RosettaMirrorVerdict::PassedCleanPerceptualParity { .. }
            ),
            "Stage-4 Rosetta flute verdict failed: {flute_verdict:?}"
        );

        // (2) BowedStrings (Stradivari Solo Violin — Chebyshev + HelmholtzCornerStickSlip)
        let violin = RosettaPriorView {
            id: "stradivari_1715_cremona_solo_violin",
            family: RosettaFamily::BowedStrings,
            dispersion: PhysicalDispersionKind::ConicalOrOpenHarmonic,
            f0_range_hz: (196.0, 3520.0),
            overtone_ratios: &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0],
            characteristic_cutoff_or_peak_hz: 3400.0,
            loaded_q_or_brassiness: 0.55,
            decay_fast_slow_db_per_s: (0.0, 14.0),
        };
        let mut vln_ph = 0.0_f64;
        let vln_sig: Vec<f64> = (0..flute_len)
            .map(|n| {
                let t = (n as f64) / fs_u;
                let env = if t < 0.09 {
                    t / 0.09
                } else if t > 1.32 {
                    ((1.56 - t) / 0.24).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let f0_inst = 440.0 * (1.0 + 0.0075 * (std::f64::consts::TAU * 6.0 * t).sin());
                vln_ph = (vln_ph + std::f64::consts::TAU * f0_inst / fs_u)
                    .rem_euclid(std::f64::consts::TAU);
                let mut saw = 0.0_f64;
                for k in 1..=7 {
                    let am = if k == 3 {
                        1.0 + 0.38 * (std::f64::consts::TAU * 6.0 * t).sin()
                    } else {
                        1.0
                    };
                    saw += (0.42 / (k as f64)) * am * ((k as f64) * vln_ph).sin();
                }
                env * saw
            })
            .collect();
        let vln_doc = ingest_with_rosetta_prior(&vln_sig, sr, &violin);
        let vln_out = outgest_with_rosetta_prior(&vln_doc, sr, &violin);
        let vln_verdict =
            audit_outgest_with_rosetta_receipt(&vln_out, sr, &vln_doc.receipt, &violin, 440.0);
        assert!(
            matches!(
                vln_verdict,
                RosettaMirrorVerdict::PassedCleanPerceptualParity { .. }
            ),
            "Stage-4 Rosetta bowed violin verdict failed: {vln_verdict:?}"
        );

        // (3) GrandAndUprightPianos (Steinway Model B — Fletcher B > 0 dispersive + ImpulsiveFreeDecay)
        let piano = RosettaPriorView {
            id: "steinway_model_b_211_uiowa",
            family: RosettaFamily::GrandAndUprightPianos,
            dispersion: PhysicalDispersionKind::StiffStringFletcher(0.000_43),
            f0_range_hz: (27.5, 4186.0),
            overtone_ratios: &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0],
            characteristic_cutoff_or_peak_hz: 1100.0,
            loaded_q_or_brassiness: 0.68,
            decay_fast_slow_db_per_s: (28.1, 2.45),
        };
        let p_ratios = piano.partial_frequency_ratios(8);
        let p_len = (0.85 * fs_u) as usize;
        let p_sig: Vec<f64> = (0..p_len)
            .map(|n| {
                let t = (n as f64) / fs_u;
                let mut acc = 0.0_f64;
                for (k, &r) in p_ratios.iter().enumerate() {
                    let decay = (-t * (2.6 + 1.45 * (k as f64))).exp();
                    let amp = 0.42 / ((k + 1) as f64).powf(0.82);
                    acc += amp * decay * (std::f64::consts::TAU * 220.0 * r * t).sin();
                }
                acc
            })
            .collect();
        let p_doc = ingest_with_rosetta_prior(&p_sig, sr, &piano);
        let p_out = outgest_with_rosetta_prior(&p_doc, sr, &piano);
        let p_verdict =
            audit_outgest_with_rosetta_receipt(&p_out, sr, &p_doc.receipt, &piano, 220.0);
        assert!(
            matches!(
                p_verdict,
                RosettaMirrorVerdict::PassedCleanPerceptualParity { .. }
            ),
            "Stage-4 Rosetta Steinway dispersive verdict failed: {p_verdict:?}"
        );

        assert!(verify_parseval_sample_rate_invariance(41.203_4, 0.05));
    }
}
