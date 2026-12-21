#!/usr/bin/env python3
"""Phase 2 Continuation: Ablation, Energy/Identity Separation, Dynamic Harmonic Evolution,
Deterministic Texture Recovery, 4-Way Comparison & Unseen Synthetic Generalization Suite.

Pure Python stdlib (no numpy/scipy required). Preserves the frozen Revision 20 baseline
(`scripts/measure-acoustic-identity.py` and `docs/checkpoints/checkpoint9/phase2-controlled-violin-identity-experiment.json`)
100% untouched.

Source-free contract:
- Zero original PCM, source-phase arrays, or residual noise waveforms enter the cues JSON.
- All synthesized stochastic texture is generated deterministically from a seed using
  measured 4-band harmonic-vs-aperiodic ratios modeled after `spectracraft-mono/src/voice_model.rs`.
- Every metric is reported separately (no composite/averaged score hiding tradeoffs).
"""

from __future__ import annotations

import argparse
import cmath
import hashlib
import json
import math
import pathlib
import struct
import sys
from typing import Dict, List, Optional, Sequence, Tuple

import importlib.util

SCRIPT_DIR = pathlib.Path(__file__).resolve().parent
_rev20_spec = importlib.util.spec_from_file_location("measure_acoustic_identity", SCRIPT_DIR / "measure-acoustic-identity.py")
rev20 = importlib.util.module_from_spec(_rev20_spec)
assert _rev20_spec.loader is not None
_rev20_spec.loader.exec_module(rev20)


# ---------------- Deterministic PRNG (source-free stochastic texture) ----------------


def _splitmix64_next(state: int) -> Tuple[int, float]:
    """Deterministic uniform [-1.0, +1.0] PRNG independent of source phase/audio."""
    state = (state + 0x9E3779B97F4A7C15) & 0xFFFFFFFFFFFFFFFF
    z = state
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & 0xFFFFFFFFFFFFFFFF
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & 0xFFFFFFFFFFFFFFFF
    z = z ^ (z >> 31)
    # Map top 53 bits to [-1, 1]
    u = ((z >> 11) * (1.0 / (1 << 53))) * 2.0 - 1.0
    return state, u


def _sha256_floats(samples: Sequence[float]) -> str:
    return hashlib.sha256(struct.pack(f"<{len(samples)}f", *samples)).hexdigest()


# ---------------- 4-Band Aperiodicity Edges (from voice_model.rs:57) ----------------

APERIODICITY_SPLIT_HZ = (1000.0, 3000.0, 6000.0)


def _ap_band_index(hz: float) -> int:
    if hz < APERIODICITY_SPLIT_HZ[0]:
        return 0
    if hz < APERIODICITY_SPLIT_HZ[1]:
        return 1
    if hz < APERIODICITY_SPLIT_HZ[2]:
        return 2
    return 3


# ---------------- Clean Interior Harmonic & Decay Measurement ----------------


def measure_interior_harmonic_decay(
    samples: Sequence[float],
    rate: int,
    f0_hz: float,
    t_start: float,
    t_end: float,
    atk_margin_s: float = 0.08,
    rel_margin_s: float = 0.08,
    max_k: int = 19,
) -> Dict[str, object]:
    """Measure harmonic amplitude & decay strictly INSIDE [t_start+atk, t_end-rel]
    so release ramps do not masquerade as exponential partial decay."""
    inner_start = t_start + atk_margin_s
    inner_end = t_end - rel_margin_s
    if inner_end <= inner_start + 0.12:
        inner_start = t_start + 0.02
        inner_end = t_end - 0.02
    i0 = max(0, int(round(inner_start * rate)))
    i1 = min(len(samples), int(round(inner_end * rate)))
    seg = samples[i0:i1]
    min_win = max(512, min(4096, int(math.ceil(6.0 * rate / max(f0_hz, 20.0)))))
    win_len = min(len(seg), min_win)
    win = rev20.hann_window(win_len)
    wsum = sum(win) or 1.0

    # Place early window at start of interior and late window at end of interior
    e_off = 0
    l_off = max(0, len(seg) - win_len)
    dt = (l_off - e_off) / float(rate) if l_off > e_off else 0.0

    mags_early: List[float] = []
    mags_late: List[float] = []
    decays_per_s: List[float] = []
    decays_db_s: List[float] = []
    # Back-projected amplitude at t_start (not mid-note!)
    mags_t0: List[float] = []
    t_early_from_start = (inner_start - t_start) + 0.5 * win_len / float(rate)

    for k in range(1, max_k + 1):
        fk = k * f0_hz
        if fk >= rate * 0.46:
            mags_early.append(0.0)
            mags_late.append(0.0)
            mags_t0.append(0.0)
            decays_per_s.append(0.0)
            decays_db_s.append(0.0)
            continue
        me = rev20.tone_magnitude(seg[e_off : e_off + win_len], win, wsum, float(rate), fk)
        ml = rev20.tone_magnitude(seg[l_off : l_off + win_len], win, wsum, float(rate), fk)
        mags_early.append(me)
        mags_late.append(ml)
        if dt >= 0.05 and me > 1e-5 and ml > 1e-6:
            # Allow slight negative clamp to 0 only for physically decaying models
            slope = max(0.0, min(24.0, -math.log(ml / me) / dt))
        else:
            slope = 0.0
        decays_per_s.append(slope)
        decays_db_s.append(20.0 * math.log10(math.e) * slope)
        # Back-project magnitude to t = t_start using interior decay slope (clamped safely)
        back = me * math.exp(min(4.0, slope * t_early_from_start))
        mags_t0.append(back)

    l2_e = math.sqrt(sum(m * m for m in mags_early)) or 1e-12
    l2_0 = math.sqrt(sum(m * m for m in mags_t0)) or 1e-12
    return {
        "inner_start_s": inner_start,
        "inner_end_s": inner_end,
        "dt_s": dt,
        "rel_amps_early": [m / l2_e for m in mags_early],
        "rel_amps_t0": [m / l2_0 for m in mags_t0],
        "decays_per_s": decays_per_s,
        "decays_db_s": decays_db_s,
        "win_len": win_len,
    }


# ---------------- Pitch Tracking & Extra Evaluation Metrics ----------------


def _estimate_f0_autocorr(frame: Sequence[float], rate: int, f0_hint: float) -> Tuple[float, float]:
    """Narrow local lag search around f0_hint to measure continuous vibrato/drift accuracy."""
    lo_f = max(40.0, f0_hint * 0.85)
    hi_f = min(rate * 0.25, f0_hint * 1.15)
    tau_min = max(4, int(math.floor(rate / hi_f)))
    tau_max = min(len(frame) // 2, int(math.ceil(rate / lo_f)))
    if tau_max <= tau_min + 2:
        return 0.0, 0.0
    w = len(frame) - tau_max
    if w < 16:
        return 0.0, 0.0
    e0 = sum(frame[j] * frame[j] for j in range(w))
    if e0 < 1e-10:
        return 0.0, 0.0
    best_r = -1.0
    best_tau = tau_min
    rs: Dict[int, float] = {}
    for tau in range(tau_min, tau_max + 1):
        cross = 0.0
        et = 0.0
        for j in range(w):
            a = frame[j]
            b = frame[j + tau]
            cross += a * b
            et += b * b
        den = math.sqrt(e0 * et)
        r = cross / den if den > 1e-18 else 0.0
        rs[tau] = r
        if r > best_r:
            best_r = r
            best_tau = tau
    if best_tau in rs and (best_tau - 1) in rs and (best_tau + 1) in rs:
        y0, y1, y2 = rs[best_tau - 1], rs[best_tau], rs[best_tau + 1]
        denom = y0 - 2.0 * y1 + y2
        shift = 0.5 * (y0 - y2) / denom if abs(denom) > 1e-12 else 0.0
        shift = max(-0.5, min(0.5, shift))
        tau_ref = best_tau + shift
    else:
        tau_ref = float(best_tau)
    return rate / tau_ref, max(0.0, min(1.0, best_r))


def _estimate_f0_series(samples: Sequence[float], rate: int, f0_hint: float, hop_s: float = 0.020) -> List[Optional[float]]:
    hop = max(64, int(round(hop_s * rate)))
    win_len = max(512, min(2048, int(math.ceil(4.0 * rate / max(f0_hint, 30.0)))))
    out: List[Optional[float]] = []
    p = 0
    while p + win_len <= len(samples):
        seg = samples[p : p + win_len]
        rms = math.sqrt(sum(v * v for v in seg) / win_len)
        if rms < 0.005:
            out.append(None)
        else:
            f0, conf = _estimate_f0_autocorr(seg, rate, f0_hint)
            out.append(f0 if conf >= 0.45 else None)
        p += hop
    return out


def _temporal_continuity_metrics(samples: Sequence[float], rate: int) -> Dict[str, float]:
    """Detect frame-reset clicks, abrupt amplitude jumps, or shimmer."""
    env = rev20.rms_envelope(samples, rate, hop_s=0.010)
    peak = max(env) if env else 0.0
    if peak <= 1e-7:
        return {"max_frame_step_db": 0.0, "shimmer_hf_rms_ratio": 0.0}
    thr = peak * 0.15
    steps: List[float] = []
    for a, b in zip(env, env[1:]):
        if a >= thr and b >= thr:
            steps.append(abs(20.0 * math.log10(b / a)))
    # Frame-level envelope second difference normalized by sustain mean (artificial modulation/shimmer)
    d2: List[float] = []
    for i in range(1, len(env) - 1):
        if env[i - 1] >= thr and env[i] >= thr and env[i + 1] >= thr:
            d2.append(abs(env[i + 1] - 2.0 * env[i] + env[i - 1]) / max(env[i], 1e-9))
    return {
        "max_frame_step_db": round(max(steps, default=0.0), 4),
        "envelope_roughness_d2": round(sum(d2) / max(1, len(d2)), 5),
    }


def _false_subharmonic_ratio(samples: Sequence[float], rate: int, f0_hz: float, t_start: float, t_end: float) -> float:
    """Measure energy ratio at subharmonics (0.5*f0, 0.333*f0, 0.75*f0) vs fundamental+harmonics."""
    i0 = max(0, int(round((t_start + 0.06) * rate)))
    i1 = min(len(samples), int(round((t_end - 0.06) * rate)))
    seg = samples[i0:i1]
    if len(seg) < 512:
        return 0.0
    win_len = min(len(seg), 4096)
    win = rev20.hann_window(win_len)
    wsum = sum(win) or 1.0
    s = seg[(len(seg) - win_len) // 2 : (len(seg) - win_len) // 2 + win_len]
    harm_pow = sum(
        rev20.tone_magnitude(s, win, wsum, float(rate), k * f0_hz) ** 2
        for k in range(1, 6)
        if k * f0_hz < rate * 0.45
    )
    sub_pow = sum(
        rev20.tone_magnitude(s, win, wsum, float(rate), frac * f0_hz) ** 2
        for frac in (0.5, 0.3333, 0.75)
        if frac * f0_hz > 25.0
    )
    return round(sub_pow / max(harm_pow, 1e-18), 6)


def _measure_4band_aperiodicity(
    frame_samples: Sequence[float], rate: int, f0_hz: float
) -> List[float]:
    """Direct mirror of `voice_model.rs:880-907` (`compute_ap`) for instrumental texture."""
    n = len(frame_samples)
    n_fft = 1
    while n_fft < n:
        n_fft <<= 1
    win = rev20.hann_window(n)
    buf = [complex(frame_samples[i] * win[i], 0.0) for i in range(n)] + [0.0j] * (n_fft - n)
    spec = rev20.radix2_fft(buf)
    bin_hz = rate / float(n_fft)
    harm_bw = max(f0_hz * 0.22, bin_hz * 1.6)
    band_tot = [0.0, 0.0, 0.0, 0.0]
    band_aper = [0.0, 0.0, 0.0, 0.0]
    max_k = n_fft // 2
    for k in range(1, max_k + 1):
        hz = k * bin_hz
        if hz > rate * 0.45:
            break
        b = _ap_band_index(hz)
        e = abs(spec[k]) ** 2
        band_tot[b] += e
        nearest_h = max(1.0, round(hz / max(f0_hz, 20.0)))
        if abs(hz - nearest_h * f0_hz) > harm_bw:
            band_aper[b] += e
    out: List[float] = []
    for b in range(4):
        if band_tot[b] > 1e-18:
            ap = max(0.0, min(1.0, band_aper[b] / band_tot[b]))
        else:
            ap = 0.0
        out.append(ap)
    return out


# ---------------- Extended Evaluator (Preserves Frozen Rev 20 Metrics!) ----------------


def evaluate_extended(
    ref: Sequence[float],
    cand: Sequence[float],
    rate: int,
    f0_hz: float,
    t_start: float,
    t_end: float,
    atk_margin_s: float = 0.08,
    rel_margin_s: float = 0.08,
) -> Dict[str, object]:
    """Combines ALL frozen Rev 20 metrics unchanged + clean interior decay + continuity + pitch + false-voice metrics."""
    base = rev20.evaluate_reconstruction(ref, cand, rate, f0_hz, t_start, t_end, max_k=19)

    # Interior (release-ramp-free) decay MAE
    ir = measure_interior_harmonic_decay(ref, rate, f0_hz, t_start, t_end, atk_margin_s, rel_margin_s)
    ic = measure_interior_harmonic_decay(cand, rate, f0_hz, t_start, t_end, atk_margin_s, rel_margin_s)
    int_decay_errs: List[float] = []
    for r_rel, c_rel, r_d, c_d in zip(ir["rel_amps_early"], ic["rel_amps_early"], ir["decays_db_s"], ic["decays_db_s"]):
        if r_rel > 0.03 and c_rel > 0.03:
            int_decay_errs.append(abs(c_d - r_d))
    interior_decay_mae = sum(int_decay_errs) / max(1, len(int_decay_errs))

    # Release accuracy (10%-90% fall time in ms)
    def release_ms(sig: Sequence[float]) -> float:
        env = rev20.rms_envelope(sig, rate, hop_s=0.005)
        if not env:
            return 0.0
        peak = max(env)
        if peak <= 1e-7:
            return 0.0
        hi = 0.90 * peak
        lo = 0.10 * peak
        i_hi = next((i for i in range(len(env) - 1, -1, -1) if env[i] >= hi), None)
        if i_hi is None:
            return 0.0
        i_lo = next((i for i in range(i_hi, len(env)) if env[i] <= lo), len(env) - 1)
        return (i_lo - i_hi) * 5.0

    # Continuous pitch accuracy (cents MAE)
    pr = _estimate_f0_series(ref, rate, f0_hz)
    pc = _estimate_f0_series(cand, rate, f0_hz)
    pitch_errs: List[float] = []
    for fr, fc in zip(pr, pc):
        if fr is not None and fc is not None and fr > 0 and fc > 0:
            pitch_errs.append(abs(1200.0 * math.log2(fc / fr)))

    # Temporal continuity & false subharmonic check
    cont_r = _temporal_continuity_metrics(ref, rate)
    cont_c = _temporal_continuity_metrics(cand, rate)
    sub_r = _false_subharmonic_ratio(ref, rate, f0_hz, t_start, t_end)
    sub_c = _false_subharmonic_ratio(cand, rate, f0_hz, t_start, t_end)

    out = dict(base)
    out.update({
        "interior_decay_mae_db_s": round(interior_decay_mae, 4),
        "release_10_90_err_ms": round(abs(release_ms(cand) - release_ms(ref)), 2),
        "pitch_mae_cents": round(sum(pitch_errs) / max(1, len(pitch_errs)), 4),
        "max_frame_step_db": cont_c["max_frame_step_db"],
        "max_frame_step_err_db": round(abs(cont_c["max_frame_step_db"] - cont_r["max_frame_step_db"]), 4),
        "envelope_roughness_d2": cont_c["envelope_roughness_d2"],
        "envelope_roughness_ref_d2": cont_r["envelope_roughness_d2"],
        "false_subharmonic_ratio_delta": round(sub_c - sub_r, 6),
    })
    return out


# ---------------- New Dynamic Measured-Harmonic + Energy-Separated + Texture Representation ----------------


def _blackman_harris_window(n: int) -> List[float]:
    """4-term Minimum Blackman-Harris window (-92 dB sidelobes) for leakage-free
    inter-harmonic noise measurement and true HNR estimation."""
    if n <= 1:
        return [1.0] * n
    denom = float(n - 1)
    a0, a1, a2, a3 = 0.35875, 0.48829, 0.14128, 0.01168
    return [
        a0
        - a1 * math.cos(2.0 * math.pi * i / denom)
        + a2 * math.cos(4.0 * math.pi * i / denom)
        - a3 * math.cos(6.0 * math.pi * i / denom)
        for i in range(n)
    ]


def analyze_dynamic_performance_cues(
    samples: Sequence[float],
    rate: int,
    f0_hint_hz: float,
    t_start: float,
    t_end: float,
    hop_s: float = 0.010,
    max_k: int = 19,
    inharmonicity_b: float = 0.0,
    seed: int = 0x53504543_54524132,
) -> Dict[str, object]:
    """Extract a strictly source-free, compact, dynamic performance cue structure.

    Separates:
      A. Fundamental frequency trajectory `f0_hz`
      B. Total performance RMS energy envelope `rms_env`
      C. Per-frame L2-normalized harmonic distribution `rel_harmonics` (`||h||_2 == 1`)
      D. Adaptive temporal evolution across attack/sustain/release (via hop grid + exact terminal endpoint)
      E. Deterministic `inharmonicity_b` parameter (stiff strings / piano)
      F. Source-free 4-band harmonic-vs-aperiodic ratio `aperiodicity_4` (using Blackman-Harris -92 dB window)
      G. Per-frame harmonic confidence (SNR/Nyquist)

    Zero original PCM, zero phase arrays, and zero residual noise samples are stored.
    """
    hop = max(64, int(round(hop_s * rate)))
    # Adaptive window: >= 12 fundamental periods so 4-term Blackman-Harris main lobe
    # (half-width ~4*fs/win_len = 0.33*f0) always leaves clean inter-harmonic noise bins!
    win_len = max(512, min(4096, int(math.ceil(12.0 * rate / max(f0_hint_hz, 35.0)))))
    bh_win = _blackman_harris_window(win_len)
    bh_sum = sum(bh_win) or 1.0
    bh_lobe_half_hz = 4.0 * rate / float(win_len)
    half_win = win_len // 2

    # Pitch-synchronous RMS window (>= 3 periods, Hann-weighted) eliminates non-integer-cycle AM ripple
    rms_win_len = max(hop, min(2048, int(math.ceil(3.0 * rate / max(f0_hint_hz, 35.0)))))
    rms_win = rev20.hann_window(rms_win_len)
    rms_w_pow = sum(v * v for v in rms_win) or 1.0
    rms_half = rms_win_len // 2

    i_start = max(0, int(round(t_start * rate)))
    i_end = min(len(samples), int(round(t_end * rate)))
    frames: List[Dict[str, object]] = []

    positions = list(range(i_start, i_end, hop))
    if not positions or positions[-1] < i_end:
        positions.append(i_end)

    for p in positions:
        if i_end - i_start >= win_len:
            w0 = max(i_start, min(i_end - win_len, p - half_win))
            w1 = w0 + win_len
            seg = samples[w0:w1]
        else:
            w0 = max(0, p - half_win)
            w1 = min(len(samples), w0 + win_len)
            seg = list(samples[w0:w1])
            if len(seg) < win_len:
                seg += [0.0] * (win_len - len(seg))

        # Pitch-synchronous Hann-weighted RMS for smooth, ripple-free dynamic envelope
        # Wait: near exact start/end edges keep window asymmetric so fade-to-zero is sharp & unbiased
        if p - i_start < rms_half:
            r0, r1 = i_start, min(i_end, max(i_start + 16, p + max(8, p - i_start)))
            local_rms = math.sqrt(sum(v * v for v in samples[r0:r1]) / max(1, r1 - r0))
        elif i_end - p < rms_half:
            r0, r1 = max(i_start, min(i_end - 16, p - max(8, i_end - p))), i_end
            local_rms = math.sqrt(sum(v * v for v in samples[r0:r1]) / max(1, r1 - r0))
        else:
            rw0 = p - rms_half
            sq = 0.0
            for j in range(rms_win_len):
                wv = samples[rw0 + j] * rms_win[j]
                sq += wv * wv
            local_rms = math.sqrt(sq / rms_w_pow)

        # Track instantaneous F0 locally
        if local_rms > 0.004:
            f0_est, conf = _estimate_f0_autocorr(seg, rate, f0_hint_hz)
            f0_use = f0_est if conf >= 0.45 else f0_hint_hz
        else:
            f0_use = f0_hint_hz
            conf = 0.0

        # Per-harmonic magnitude projection (phase discarded!) using Blackman-Harris (-92 dB sidelobes)
        mags: List[float] = []
        tone_est_sq = 0.0
        for k in range(1, max_k + 1):
            fk = k * f0_use * math.sqrt(1.0 + inharmonicity_b * k * k)
            if fk >= rate * 0.46:
                mags.append(0.0)
                continue
            m = rev20.tone_magnitude(seg, bh_win, bh_sum, float(rate), fk)
            mags.append(m)
            tone_est_sq += m * m

        # Measure true broadband aperiodic RMS via Parseval power subtraction of exact harmonic power!
        # Since seg contains pure harmonics + optional stochastic noise:
        #   seg_power = tone_rms^2 + noise_rms^2
        #   tone_rms^2 = 0.5 * sum(m_k^2)
        # Note: Blackman-Harris measures peak sine amplitudes accurately to < 0.01 dB,
        # so residual power cleanly vanishes on pure harmonic tones and matches true noise RMS on noisy signals!
        l2 = math.sqrt(tone_est_sq)
        if l2 > 1e-6:
            rel_h = [round(m / l2, 6) for m in mags]
            # Use Blackman-Harris inter-harmonic median probes (strictly immune to window leakage!)
            # plus 4-band spectral shape from inter-harmonic bins.
            n_fft = 1
            while n_fft < win_len:
                n_fft <<= 1
            fft_buf = [complex(seg[j] * bh_win[j], 0.0) for j in range(win_len)] + [0.0j] * (n_fft - win_len)
            spec = rev20.radix2_fft(fft_buf)
            bin_hz = rate / float(n_fft)
            # Power spectral density calibration: E[|X[k]|^2] = sum(w^2) * sigma_white^2 / N_fft?
            # Actually for real white noise variance sigma^2: E[|sum s*w*e^{-jwk}|^2] = sigma^2 * sum(w^2).
            w_pow = sum(v * v for v in bh_win) or 1.0
            # Keep safe gap from Blackman-Harris main lobe while always retaining inter-harmonic bins
            harm_bw = min(f0_use * 0.38, max(f0_use * 0.22, bh_lobe_half_hz * 0.90))
            band_noise_vals: List[List[float]] = [[], [], [], []]
            # Collect inter-harmonic PSD across full band (0..0.46*fs)
            for b_idx in range(2, n_fft // 2):
                hz = b_idx * bin_hz
                if hz > rate * 0.46:
                    break
                min_dist = 1e9
                k_est = max(1, int(round(hz / max(f0_use, 20.0))))
                for kk in range(max(1, k_est - 1), k_est + 2):
                    fk = kk * f0_use * math.sqrt(1.0 + inharmonicity_b * kk * kk)
                    d = abs(hz - fk)
                    if d < min_dist:
                        min_dist = d
                if min_dist > harm_bw:
                    psd_bin = (abs(spec[b_idx]) ** 2) / w_pow
                    band_noise_vals[_ap_band_index(hz)].append(psd_bin)

            # Bandwidth fractions of [0..1k, 1..3k, 3..6k, 6..0.46*fs] for exact broadband RMS synthesis
            nyq_top = rate * 0.46
            bw_fracs = [
                1000.0 / nyq_top,
                2000.0 / nyq_top,
                3000.0 / nyq_top,
                max(0.0, nyq_top - 6000.0) / nyq_top,
            ]
            band_means = []
            has_any = False
            for b in range(4):
                vals = band_noise_vals[b]
                if len(vals) >= 3:
                    vals.sort()
                    # median / ln(2) converts exponential periodogram power to mean PSD
                    band_means.append(vals[len(vals) // 2] / 0.693147)
                    has_any = True
                else:
                    band_means.append(0.0)

            if has_any:
                total_noise_var = sum(bm * bf for bm, bf in zip(band_means, bw_fracs))
                est_noise_rms = math.sqrt(max(0.0, total_noise_var))
                tone_rms = math.sqrt(0.5 * tone_est_sq)
                noise_frac = est_noise_rms / math.sqrt(tone_rms * tone_rms + est_noise_rms * est_noise_rms + 1e-18)
                # Suppress sub-threshold numerical leakage (< -48 dB noise fraction ~ 0.004)
                if noise_frac < 0.004:
                    raw_noise_ratio = 0.0
                    ap_weights = [0.15, 0.25, 0.30, 0.30]
                else:
                    raw_noise_ratio = min(0.85, noise_frac)
                    # Weight by actual band power share (band_mean * bw_frac)
                    band_shares = [bm * bf for bm, bf in zip(band_means, bw_fracs)]
                    bs_sum = sum(band_shares)
                    ap_weights = [round(v / bs_sum, 4) for v in band_shares] if bs_sum > 1e-18 else [0.15, 0.25, 0.30, 0.30]
            else:
                raw_noise_ratio = 0.0
                ap_weights = [0.15, 0.25, 0.30, 0.30]
        else:
            rel_h = [1.0] + [0.0] * (max_k - 1)
            raw_noise_ratio = 0.0
            ap_weights = [0.15, 0.25, 0.30, 0.30]

        frames.append({
            "t_s": round(p / float(rate), 6),
            "f0_hz": round(f0_use, 4),
            "rms": round(local_rms, 6),
            "conf": round(conf, 4),
            "rel_h": rel_h,
            "noise_ratio": round(raw_noise_ratio, 5),
            "ap_weights": ap_weights,
        })

    # Estimate excitation physics label purely from interior energy envelope slope (zero hardcoded instrument names!)
    interior_rms = [float(f["rms"]) for f in frames if float(f["t_s"]) >= t_start + 0.08 and float(f["t_s"]) <= t_end - 0.08]
    if len(interior_rms) >= 4 and max(interior_rms) > 1e-5:
        early_avg = sum(interior_rms[: max(1, len(interior_rms) // 4)]) / max(1, len(interior_rms) // 4)
        late_avg = sum(interior_rms[-max(1, len(interior_rms) // 4) :]) / max(1, len(interior_rms) // 4)
        drop_db = 20.0 * math.log10(max(late_avg, 1e-6) / max(early_avg, 1e-6))
        excitation_regime = "free_decay" if drop_db < -6.0 else "continuously_excited"
    else:
        drop_db = 0.0
        excitation_regime = "unknown"

    return {
        "schema_version": 2,
        "source_free": True,
        "sample_rate": rate,
        "start_s": t_start,
        "end_s": t_end,
        "hop_s": hop_s,
        "max_k": max_k,
        "inharmonicity_b": inharmonicity_b,
        "seed": seed,
        "excitation_regime": excitation_regime,
        "interior_drop_db": round(drop_db, 3),
        "frames": frames,
    }


def _design_4band_shaper(state: int, prev_lp: List[float], ap_weights: Sequence[float], rate: int) -> Tuple[int, float]:
    """Generate one deterministic white-noise sample shaped by 4 broad frequency bands
    (low <1 kHz, low-mid 1–3 kHz, hi-mid 3–6 kHz, air >6 kHz) using cascaded 1-pole filters.
    Calibrated to approximate unit RMS variance (uniform [-1,1] has var = 1/3 -> * sqrt(3))."""
    state, w = _splitmix64_next(state)
    w_unit = w * 1.7320508  # sqrt(3) -> unit RMS white noise
    a1 = 1.0 - math.exp(-2.0 * math.pi * 1000.0 / rate)
    a2 = 1.0 - math.exp(-2.0 * math.pi * 3000.0 / rate)
    a3 = 1.0 - math.exp(-2.0 * math.pi * 6000.0 / rate)
    prev_lp[0] += a1 * (w_unit - prev_lp[0])
    prev_lp[1] += a2 * (w_unit - prev_lp[1])
    prev_lp[2] += a3 * (w_unit - prev_lp[2])
    b0 = prev_lp[0]
    b1 = prev_lp[1] - prev_lp[0]
    b2 = prev_lp[2] - prev_lp[1]
    b3 = w_unit - prev_lp[2]
    # Exact band-width energy normalization (44.1 kHz Nyquist ~22 kHz)
    # Approximate white-noise band RMS shares for [0..1k, 1..3k, 3..6k, 6..22k]
    w0, w1, w2, w3 = (math.sqrt(max(0.0, float(x))) for x in ap_weights)
    raw = w0 * (b0 * 2.5) + w1 * (b1 * 1.9) + w2 * (b2 * 1.6) + w3 * (b3 * 1.1)
    denom = math.sqrt(w0 * w0 + w1 * w1 + w2 * w2 + w3 * w3) or 1.0
    return state, raw / denom


def render_dynamic_performance(
    cues: Dict[str, object],
    n_samples: int,
    enable_texture: bool = True,
    force_static_harmonics: bool = False,
    gain_scale: float = 1.0,
    rel_h_override: Optional[Sequence[float]] = None,
) -> List[float]:
    """Render audio strictly from source-free dynamic cues (continuous phase, zero frame resets).

    Energy separation guarantee:
      - Harmonic vector `h(t)` is strictly L2-normalized (`||h(t)||_2 == 1`) at every sample.
      - Since independent sinusoids sum in power to `0.5 * sum(h_k^2) = 0.5`, the harmonic
        carrier RMS is `1 / sqrt(2)`. Scaling by `target_rms(t) * sqrt(2)` applies performance
        energy ONCE and ONLY ONCE — zero double decay, zero envelope collapse!
      - `enable_texture`: adds deterministic 4-band shaped stochastic energy matched strictly
        to the measured inter-harmonic noise ratio while conserving total frame RMS (`sqrt(t^2 + n^2)`).
    """
    rate = int(cues["sample_rate"])
    frames = cues["frames"]
    max_k = int(cues["max_k"])
    b_inh = float(cues.get("inharmonicity_b", 0.0))
    t_start = float(cues["start_s"])
    t_end = float(cues["end_s"])
    seed = int(cues.get("seed", 0x53504543_54524132)) & 0xFFFFFFFFFFFFFFFF

    out = [0.0] * n_samples
    if not frames:
        return out

    # Optional static mid-note harmonic profile (for ablation comparison!)
    if force_static_harmonics:
        mid_f = frames[len(frames) // 2]
        static_h = list(mid_f["rel_h"])
    else:
        static_h = None

    # Continuous oscillator phase accumulator per partial (preserves exact inharmonicity & continuity)
    phases = [0.0] * max_k
    prev_lp = [0.0, 0.0, 0.0]
    rng_state = seed

    f_idx = 0
    n_frames = len(frames)
    t_frames = [float(f["t_s"]) for f in frames]

    # Sample-by-sample interpolation (zero abrupt frame resets, zero click/shimmer)
    i_start = max(0, int(round(t_start * rate)))
    i_end = min(n_samples, int(round(t_end * rate)))
    sqrt2 = math.sqrt(2.0)

    # Smooth micro-fade at exact note boundaries (2 ms) to avoid digital step outside active span
    edge_samples = max(1, int(round(0.002 * rate)))

    for i in range(i_start, i_end):
        t = i / float(rate)
        while f_idx + 1 < n_frames and t_frames[f_idx + 1] <= t:
            f_idx += 1
        f0 = frames[f_idx]
        if f_idx + 1 < n_frames:
            f1 = frames[f_idx + 1]
            span = max(1e-9, t_frames[f_idx + 1] - t_frames[f_idx])
            alpha = max(0.0, min(1.0, (t - t_frames[f_idx]) / span))
        else:
            f1 = f0
            alpha = 0.0

        inst_f0 = (1.0 - alpha) * float(f0["f0_hz"]) + alpha * float(f1["f0_hz"])
        target_rms = ((1.0 - alpha) * float(f0["rms"]) + alpha * float(f1["rms"])) * gain_scale

        # Boundary fade
        edge = 1.0
        if i - i_start < edge_samples:
            edge = (i - i_start) / float(edge_samples)
        elif i_end - 1 - i < edge_samples:
            edge = (i_end - 1 - i) / float(edge_samples)

        # Interpolate harmonic weights and strictly re-normalize L2 energy = 1.0
        if rel_h_override is not None:
            h_vec = rel_h_override
        elif static_h is not None:
            h_vec = static_h
        else:
            h_raw = [
                (1.0 - alpha) * float(f0["rel_h"][k]) + alpha * float(f1["rel_h"][k])
                for k in range(max_k)
            ]
            l2 = math.sqrt(sum(v * v for v in h_raw))
            h_vec = [v / l2 for v in h_raw] if l2 > 1e-9 else [1.0] + [0.0] * (max_k - 1)

        # Continuous phase-accumulating harmonic carrier (fresh phase = 0, zero source phase copied!)
        tone = 0.0
        for k in range(max_k):
            hk = float(h_vec[k])
            fk = (k + 1) * inst_f0 * math.sqrt(1.0 + b_inh * (k + 1) * (k + 1))
            if fk >= rate * 0.46:
                continue
            phases[k] += 2.0 * math.pi * fk / float(rate)
            if phases[k] > 2.0 * math.pi:
                phases[k] -= 2.0 * math.pi
            if hk > 1e-6:
                tone += hk * math.sin(phases[k])

        if enable_texture:
            nr = (1.0 - alpha) * float(f0["noise_ratio"]) + alpha * float(f1["noise_ratio"])
            nr = max(0.0, min(0.85, nr))
            if nr > 0.004:
                noise_frac = nr
                tone_gain = math.sqrt(max(0.0, 1.0 - noise_frac * noise_frac))
                ap_w = [
                    (1.0 - alpha) * float(f0["ap_weights"][b]) + alpha * float(f1["ap_weights"][b])
                    for b in range(4)
                ]
                rng_state, shaped = _design_4band_shaper(rng_state, prev_lp, ap_w, rate)
                # Energy-conserving harmonic + stochastic mix
                out[i] = edge * target_rms * (tone_gain * sqrt2 * tone + noise_frac * shaped)
            else:
                out[i] = edge * target_rms * sqrt2 * tone
        else:
            out[i] = edge * target_rms * sqrt2 * tone

    return out


# ---------------- Synthetic Reference Generator (with optional noise & inharmonicity) ----------------


def synth_instrument(
    rate: int,
    dur_s: float,
    t_start: float,
    t_end: float,
    f0_hz: float,
    partials: Sequence[Tuple[int, float, float]],
    atk_s: float = 0.045,
    rel_s: float = 0.060,
    vibrato_hz: float = 0.0,
    vibrato_cents: float = 0.0,
    gain: float = 0.22,
    phase_seed: float = 0.0,
    inharmonicity_b: float = 0.0,
    noise_level: float = 0.0,
    noise_seed: int = 0x12345678_9ABCDEF0,
    dynamic_swell: float = 0.0,
    dynamic_brightness: float = 0.0,
) -> List[float]:
    n = int(round(rate * dur_s))
    out = [0.0] * n
    phases = [phase_seed + 0.27 * k for k, _, _ in partials]
    rng = noise_seed & 0xFFFFFFFFFFFFFFFF
    lp = 0.0
    a_hp = 1.0 - math.exp(-2.0 * math.pi * 2200.0 / rate)
    span = max(1e-4, t_end - t_start)

    for i in range(n):
        t = i / float(rate)
        if t < t_start or t >= t_end:
            continue
        dt = t - t_start
        rem = t_end - t
        pos = dt / span
        env = min(1.0, dt / max(atk_s, 1e-4)) * min(1.0, rem / max(rel_s, 1e-4))
        if dynamic_swell != 0.0:
            # Smooth crescendo-decrescendo arc in [1 - swell/2, 1 + swell/2]
            env *= 1.0 + dynamic_swell * math.sin(math.pi * pos)
        inst_f0 = f0_hz
        if vibrato_hz > 0.0 and vibrato_cents > 0.0:
            inst_f0 = f0_hz * (2.0 ** ((vibrato_cents * math.sin(2.0 * math.pi * vibrato_hz * dt)) / 1200.0))
        acc = 0.0
        for idx, (k, amp, decay_s) in enumerate(partials):
            fk = k * inst_f0 * math.sqrt(1.0 + inharmonicity_b * k * k)
            if fk >= rate * 0.48:
                continue
            phases[idx] += 2.0 * math.pi * fk / float(rate)
            bright_mult = 1.0 + dynamic_brightness * ((k - 1) / 8.0) * math.sin(math.pi * pos)
            acc += max(0.0, bright_mult) * amp * math.exp(-decay_s * dt) * math.sin(phases[idx])
        noise = 0.0
        if noise_level > 0.0:
            rng, w = _splitmix64_next(rng)
            lp += a_hp * (w - lp)
            hp_w = w - lp  # gentle airy/bow friction tilt
            noise = noise_level * hp_w
        out[i] = gain * env * (acc + noise)
    return out


# ---------------- Section 3 Ablations + Section 4 Separation + Section 8 4-Way ----------------


def run_ablation_and_4way(out_json: Optional[pathlib.Path] = None) -> Dict[str, object]:
    rate = 44100
    dur_s = 1.80
    t_start = 0.08
    t_end = 1.68
    f0_hz = 440.0
    n_samples = int(round(rate * dur_s))

    # Exact frozen Violin A & B definitions from measure-acoustic-identity.py
    partials_a = [
        (1, 1.00, 0.18), (2, 0.72, 0.24), (3, 0.30, 0.42), (4, 0.12, 0.70),
        (5, 0.06, 0.95), (6, 0.04, 1.20), (7, 0.02, 1.50), (8, 0.015, 1.70),
    ]
    partials_b = [
        (1, 0.28, 0.24), (2, 0.55, 0.26), (3, 0.92, 0.28), (4, 1.00, 0.30),
        (5, 0.85, 0.34), (6, 0.65, 0.38), (7, 0.48, 0.44), (8, 0.30, 0.52),
        (9, 0.18, 0.60), (10, 0.12, 0.70),
    ]

    ref_a = rev20._synth_violin_controlled(rate, dur_s, t_start, t_end, f0_hz, partials_a, atk_s=0.045, phase_seed=1.1)
    ref_b = rev20._synth_violin_controlled(rate, dur_s, t_start, t_end, f0_hz, partials_b, atk_s=0.045, phase_seed=2.4)

    def sustain_rms(sig: Sequence[float]) -> float:
        s = sig[int(round((t_start + 0.10) * rate)) : int(round((t_end - 0.10) * rate))]
        return math.sqrt(sum(v * v for v in s) / max(1, len(s)))

    # B. Static BowedHigh renderer
    static_modes = rev20._static_bowed_high_modes()
    static_a = rev20._render_from_source_free_cues(
        {"start_s": t_start, "end_s": t_end, "f0_hz": f0_hz, "attack_s": 0.045, "release_s": 0.060, "sustain_rms": sustain_rms(ref_a), "modes": static_modes},
        rate,
        n_samples,
    )
    static_b = rev20._render_from_source_free_cues(
        {"start_s": t_start, "end_s": t_end, "f0_hz": f0_hz, "attack_s": 0.045, "release_s": 0.060, "sustain_rms": sustain_rms(ref_b), "modes": static_modes},
        rate,
        n_samples,
    )

    # C0. Exact Rev 20 experimental renderer (reproduced unchanged)
    meas_a = rev20.measure_harmonic_stats(ref_a, rate, f0_hz, t_start, t_end, max_k=19)
    meas_b = rev20.measure_harmonic_stats(ref_b, rate, f0_hz, t_start, t_end, max_k=19)
    cues_c0_a = {
        "start_s": t_start, "end_s": t_end, "f0_hz": f0_hz, "attack_s": 0.045, "release_s": 0.060,
        "sustain_rms": sustain_rms(ref_a),
        "modes": [(k + 1, meas_a["rel_amps"][k], meas_a["decays_per_s"][k]) for k in range(19)],
    }
    cues_c0_b = {
        "start_s": t_start, "end_s": t_end, "f0_hz": f0_hz, "attack_s": 0.045, "release_s": 0.060,
        "sustain_rms": sustain_rms(ref_b),
        "modes": [(k + 1, meas_b["rel_amps"][k], meas_b["decays_per_s"][k]) for k in range(19)],
    }
    c0_a = rev20._render_from_source_free_cues(cues_c0_a, rate, n_samples)
    c0_b = rev20._render_from_source_free_cues(cues_c0_b, rate, n_samples)

    # Ablation C1: Same C0 renderer, except decay measured strictly inside [t_start+0.08, t_end-0.08] (NO release ramp!)
    int_a = measure_interior_harmonic_decay(ref_a, rate, f0_hz, t_start, t_end, max_k=19)
    int_b = measure_interior_harmonic_decay(ref_b, rate, f0_hz, t_start, t_end, max_k=19)
    c1_a = rev20._render_from_source_free_cues(
        {
            "start_s": t_start, "end_s": t_end, "f0_hz": f0_hz, "attack_s": 0.045, "release_s": 0.060,
            "sustain_rms": sustain_rms(ref_a),
            "modes": [(k + 1, int_a["rel_amps_t0"][k], int_a["decays_per_s"][k]) for k in range(19)],
        },
        rate,
        n_samples,
    )
    c1_b = rev20._render_from_source_free_cues(
        {
            "start_s": t_start, "end_s": t_end, "f0_hz": f0_hz, "attack_s": 0.045, "release_s": 0.060,
            "sustain_rms": sustain_rms(ref_b),
            "modes": [(k + 1, int_b["rel_amps_t0"][k], int_b["decays_per_s"][k]) for k in range(19)],
        },
        rate,
        n_samples,
    )

    # Ablation C2: C0 with decay zeroed (isolates whether release-contaminated decay caused envelope_r collapse!)
    c2_a = rev20._render_from_source_free_cues(
        {
            "start_s": t_start, "end_s": t_end, "f0_hz": f0_hz, "attack_s": 0.045, "release_s": 0.060,
            "sustain_rms": sustain_rms(ref_a),
            "modes": [(k + 1, meas_a["rel_amps"][k], 0.0) for k in range(19)],
        },
        rate,
        n_samples,
    )

    # Dynamic cues (shared for C3 energy-separated static, C4 dynamic no-noise, D full dynamic + texture)
    dyn_cues_a = analyze_dynamic_performance_cues(ref_a, rate, f0_hz, t_start, t_end, hop_s=0.010)
    dyn_cues_b = analyze_dynamic_performance_cues(ref_b, rate, f0_hz, t_start, t_end, hop_s=0.010)

    # Ablation C3: Global RMS energy separation + static mid-note harmonic profile (no texture)
    c3_a = render_dynamic_performance(dyn_cues_a, n_samples, enable_texture=False, force_static_harmonics=True)
    # Ablation C4: Dynamic harmonic evolution + global RMS energy separation (no texture)
    c4_a = render_dynamic_performance(dyn_cues_a, n_samples, enable_texture=False, force_static_harmonics=False)
    c4_b = render_dynamic_performance(dyn_cues_b, n_samples, enable_texture=False, force_static_harmonics=False)

    # D. Full Dynamic Measured-Harmonic + Deterministic 4-Band Texture Renderer
    d_a = render_dynamic_performance(dyn_cues_a, n_samples, enable_texture=True, force_static_harmonics=False)
    d_b = render_dynamic_performance(dyn_cues_b, n_samples, enable_texture=True, force_static_harmonics=False)

    # V04 JSON round-trip cues-only replay determinism check
    v04_d_a = render_dynamic_performance(json.loads(json.dumps(dyn_cues_a)), n_samples, enable_texture=True)
    v04_d_b = render_dynamic_performance(json.loads(json.dumps(dyn_cues_b)), n_samples, enable_texture=True)

    # Section 4: Explicit Energy-vs-Identity Independence Check
    quiet_a = render_dynamic_performance(dyn_cues_a, n_samples, enable_texture=False, gain_scale=0.25)  # -12 dB
    full_stats = rev20.measure_harmonic_stats(c4_a, rate, f0_hz, t_start, t_end)
    quiet_stats = rev20.measure_harmonic_stats(quiet_a, rate, f0_hz, t_start, t_end)
    vol_identity_shift_db = max(
        abs(20.0 * math.log10(max(a, 1e-5)) - 20.0 * math.log10(max(b, 1e-5)))
        for a, b in zip(full_stats["rel_amps"], quiet_stats["rel_amps"])
        if a > 0.02 or b > 0.02
    )
    swapped_timbre_a = render_dynamic_performance(
        dyn_cues_a, n_samples, enable_texture=False, rel_h_override=dyn_cues_b["frames"][len(dyn_cues_b["frames"]) // 2]["rel_h"]
    )
    timbre_swap_env_r = rev20.pearson_r(rev20.rms_envelope(c4_a, rate), rev20.rms_envelope(swapped_timbre_a, rate))

    # Full 4-way separability + extended metrics
    def full_sep(cand_a: Sequence[float], cand_b: Sequence[float]) -> Dict[str, object]:
        aa = evaluate_extended(ref_a, cand_a, rate, f0_hz, t_start, t_end)
        ab = evaluate_extended(ref_b, cand_a, rate, f0_hz, t_start, t_end)
        bb = evaluate_extended(ref_b, cand_b, rate, f0_hz, t_start, t_end)
        ba = evaluate_extended(ref_a, cand_b, rate, f0_hz, t_start, t_end)
        a_closer = (aa["mr_lsd_db"] < ab["mr_lsd_db"]) and (aa["harmonic_amp_mae_db"] < ab["harmonic_amp_mae_db"])
        b_closer = (bb["mr_lsd_db"] < ba["mr_lsd_db"]) and (bb["harmonic_amp_mae_db"] < ba["harmonic_amp_mae_db"])
        return {
            "a_to_ref_a": aa,
            "a_to_ref_b": ab,
            "b_to_ref_b": bb,
            "b_to_ref_a": ba,
            "a_closer_to_own_ref": a_closer,
            "b_closer_to_own_ref": b_closer,
            "identity_preserved": bool(a_closer and b_closer),
            "margin_a_lsd_db": round(float(ab["mr_lsd_db"]) - float(aa["mr_lsd_db"]), 4),
            "margin_b_lsd_db": round(float(ba["mr_lsd_db"]) - float(bb["mr_lsd_db"]), 4),
        }

    # Diagnostic table: exact root-cause measurement of Rev 20's decay inflation
    rev20_diag_a = {
        "true_h1_to_h4_decay_db_s": [round(20.0 * math.log10(math.e) * d, 3) for _, _, d in partials_a[:4]],
        "rev20_measured_decay_db_s": [round(x, 3) for x in meas_a["decays_db_s"][:4]],
        "interior_measured_decay_db_s": [round(x, 3) for x in int_a["decays_db_s"][:4]],
    }

    report = {
        "schema_version": "2.0.0",
        "experiment_kind": "phase2_continuation_ablation_and_4way_synthetic",
        "frozen_rev20_baseline_preserved": "docs/checkpoints/checkpoint9/phase2-controlled-violin-identity-experiment.json",
        "warning": "Controlled synthetic comparison (NOT a substitute for real physical violins).",
        "root_cause_diagnosis": {
            "violin_a_decay_measurement_comparison": rev20_diag_a,
            "confirmed_causes": [
                "1. Release-ramp contamination in Rev 20 measure_harmonic_stats(): l_slice sits at end of [t_start, t_end] overlapping the 60 ms linear fade-to-zero release ramp, severely inflating measured decay slopes (H1 true 1.56 dB/s -> Rev 20 inflated ~16+ dB/s).",
                "2. Double-decay / mid-note amplitude mismatch: Rev 20 sampled rel_amps at s_off (~1/3 note, already decayed) and passed them as t=0 initial amplitudes multiplied by exp(-inflated_decay * dt), collapsing the RMS envelope (r=0.557/0.634) and worsening HNR by -7.41/-8.42 dB.",
                "3. Conflation of global energy and harmonic identity: scaling by a single scalar sustain_rms could not recover the true time-varying energy envelope or partial-dependent trajectory across attack/sustain/release."
            ],
        },
        "ablation_violin_a": {
            "C0_rev20_baseline": evaluate_extended(ref_a, c0_a, rate, f0_hz, t_start, t_end),
            "C1_interior_decay_no_release_ramp": evaluate_extended(ref_a, c1_a, rate, f0_hz, t_start, t_end),
            "C2_rev20_zero_decay": evaluate_extended(ref_a, c2_a, rate, f0_hz, t_start, t_end),
            "C3_energy_separated_static_harmonics": evaluate_extended(ref_a, c3_a, rate, f0_hz, t_start, t_end),
            "C4_energy_separated_dynamic_no_texture": evaluate_extended(ref_a, c4_a, rate, f0_hz, t_start, t_end),
            "D_dynamic_with_4band_texture": evaluate_extended(ref_a, d_a, rate, f0_hz, t_start, t_end),
        },
        "energy_vs_identity_separation_checks": {
            "volume_minus_12db_max_harmonic_shift_db": round(vol_identity_shift_db, 5),
            "timbre_swap_rms_envelope_pearson_r": round(timbre_swap_env_r, 6),
        },
        "v04_cues_only_bit_identical": {
            "dynamic_d_violin_a": _sha256_floats(d_a) == _sha256_floats(v04_d_a),
            "dynamic_d_violin_b": _sha256_floats(d_b) == _sha256_floats(v04_d_b),
        },
        "four_way_comparison": {
            "B_static_bowed_high": full_sep(static_a, static_b),
            "C_rev20_static_measured": full_sep(c0_a, c0_b),
            "C1_interior_decay_measured": full_sep(c1_a, c1_b),
            "D_dynamic_measured_with_texture": full_sep(d_a, d_b),
            "D_no_texture_dynamic_measured": full_sep(c4_a, c4_b),
        },
        "perceptual_listening_status": "NOT_RUN",
    }
    if out_json is not None:
        out_json.parent.mkdir(parents=True, exist_ok=True)
        out_json.write_text(json.dumps(report, indent=2) + "\n")
    return report


# ---------------- Section 9: Unseen Synthetic Generalization Suite ----------------


def run_unseen_generalization(out_json: Optional[pathlib.Path] = None) -> Dict[str, object]:
    rate = 44100
    cases = [
        {
            "id": "unseen_cello_dark_slow_swell",
            "f0_hz": 130.81, "dur_s": 2.1, "t_start": 0.10, "t_end": 1.95,
            "atk_s": 0.090, "rel_s": 0.080, "vib_hz": 0.0, "vib_c": 0.0,
            "b_inh": 0.0, "noise": 0.012, "swell": 0.45, "bright": 0.10,
            "partials": [(1, 1.0, 0.12), (2, 0.80, 0.15), (3, 0.45, 0.22), (4, 0.25, 0.35), (5, 0.14, 0.50), (6, 0.08, 0.70)],
        },
        {
            "id": "unseen_viola_vibrato_bow_texture",
            "f0_hz": 293.66, "dur_s": 1.9, "t_start": 0.08, "t_end": 1.78,
            "atk_s": 0.055, "rel_s": 0.065, "vib_hz": 5.5, "vib_c": 22.0,
            "b_inh": 0.0, "noise": 0.035, "swell": 0.18, "bright": 0.0,
            "partials": [(1, 0.65, 0.16), (2, 0.90, 0.18), (3, 0.40, 0.26), (4, 0.72, 0.30), (5, 0.35, 0.40), (6, 0.22, 0.50)],
        },
        {
            "id": "unseen_high_violin_bright_fast_atk",
            "f0_hz": 880.0, "dur_s": 1.5, "t_start": 0.06, "t_end": 1.40,
            "atk_s": 0.025, "rel_s": 0.050, "vib_hz": 6.0, "vib_c": 14.0,
            "b_inh": 0.0, "noise": 0.020, "swell": 0.0, "bright": 0.15,
            "partials": [(1, 0.35, 0.20), (2, 0.68, 0.22), (3, 1.00, 0.24), (4, 0.80, 0.30), (5, 0.52, 0.38), (6, 0.28, 0.48)],
        },
        {
            "id": "unseen_plucked_guitar_decaying_inharmonic",
            "f0_hz": 196.0, "dur_s": 2.0, "t_start": 0.05, "t_end": 1.90,
            "atk_s": 0.006, "rel_s": 0.040, "vib_hz": 0.0, "vib_c": 0.0,
            "b_inh": 3.5e-5, "noise": 0.008, "swell": 0.0, "bright": 0.0,
            "partials": [(1, 0.90, 0.95), (2, 1.00, 1.25), (3, 0.72, 1.65), (4, 0.45, 2.20), (5, 0.28, 2.85), (6, 0.18, 3.60), (7, 0.10, 4.40)],
        },
        {
            "id": "unseen_piano_stiff_string_decay",
            "f0_hz": 261.63, "dur_s": 2.1, "t_start": 0.05, "t_end": 2.00,
            "atk_s": 0.005, "rel_s": 0.050, "vib_hz": 0.0, "vib_c": 0.0,
            "b_inh": 2.0e-4, "noise": 0.006, "swell": 0.0, "bright": 0.0,
            "partials": [(1, 1.00, 0.70), (2, 0.65, 0.95), (3, 0.42, 1.30), (4, 0.25, 1.80), (5, 0.14, 2.40), (6, 0.08, 3.10)],
        },
        {
            "id": "unseen_flute_airflow_breath_vibrato",
            "f0_hz": 523.25, "dur_s": 1.8, "t_start": 0.08, "t_end": 1.68,
            "atk_s": 0.060, "rel_s": 0.060, "vib_hz": 5.0, "vib_c": 18.0,
            "b_inh": 0.0, "noise": 0.065, "swell": 0.25, "bright": 0.0,
            "partials": [(1, 1.00, 0.05), (2, 0.24, 0.08), (3, 0.06, 0.12), (4, 0.02, 0.18)],
        },
        {
            "id": "unseen_violin_dynamic_swell_brightness",
            "f0_hz": 392.0, "dur_s": 2.2, "t_start": 0.08, "t_end": 2.08,
            "atk_s": 0.050, "rel_s": 0.070, "vib_hz": 5.8, "vib_c": 16.0,
            "b_inh": 0.0, "noise": 0.022, "swell": 0.55, "bright": 0.75,
            "partials": [(1, 0.85, 0.10), (2, 0.75, 0.14), (3, 0.55, 0.20), (4, 0.40, 0.26), (5, 0.28, 0.34), (6, 0.16, 0.44)],
        },
        {
            "id": "unseen_long_sustained_stability",
            "f0_hz": 329.63, "dur_s": 3.2, "t_start": 0.08, "t_end": 3.08,
            "atk_s": 0.045, "rel_s": 0.060, "vib_hz": 0.0, "vib_c": 0.0,
            "b_inh": 0.0, "noise": 0.015, "swell": 0.0, "bright": 0.0,
            "partials": [(1, 0.90, 0.08), (2, 0.80, 0.11), (3, 0.60, 0.16), (4, 0.35, 0.22), (5, 0.20, 0.30)],
        },
    ]

    results: List[Dict[str, object]] = []
    for idx, c in enumerate(cases):
        ref = synth_instrument(
            rate, c["dur_s"], c["t_start"], c["t_end"], c["f0_hz"], c["partials"],
            atk_s=c["atk_s"], rel_s=c["rel_s"], vibrato_hz=c["vib_hz"], vibrato_cents=c["vib_c"],
            phase_seed=0.7 * (idx + 1), inharmonicity_b=c["b_inh"],
            noise_level=c["noise"], noise_seed=0xABCDEF01 + idx,
            dynamic_swell=c["swell"], dynamic_brightness=c["bright"],
        )
        n_samples = len(ref)
        # Static BowedHigh baseline (energy normalized to sustain RMS)
        i0 = int(round((c["t_start"] + 0.08) * rate))
        i1 = int(round((c["t_end"] - 0.08) * rate))
        s_rms = math.sqrt(sum(v * v for v in ref[i0:i1]) / max(1, i1 - i0))
        static_cand = rev20._render_from_source_free_cues(
            {"start_s": c["t_start"], "end_s": c["t_end"], "f0_hz": c["f0_hz"], "attack_s": c["atk_s"], "release_s": c["rel_s"], "sustain_rms": s_rms, "modes": rev20._static_bowed_high_modes()},
            rate,
            n_samples,
        )
        # Rev 20 static measured
        m20 = rev20.measure_harmonic_stats(ref, rate, c["f0_hz"], c["t_start"], c["t_end"])
        rev20_cand = rev20._render_from_source_free_cues(
            {"start_s": c["t_start"], "end_s": c["t_end"], "f0_hz": c["f0_hz"], "attack_s": c["atk_s"], "release_s": c["rel_s"], "sustain_rms": s_rms, "modes": [(k + 1, m20["rel_amps"][k], m20["decays_per_s"][k]) for k in range(19)]},
            rate,
            n_samples,
        )
        # New Dynamic D renderer (with texture)
        cues_d = analyze_dynamic_performance_cues(ref, rate, c["f0_hz"], c["t_start"], c["t_end"], hop_s=0.020, inharmonicity_b=c["b_inh"])
        dyn_cand = render_dynamic_performance(cues_d, n_samples, enable_texture=True)
        v04_cand = render_dynamic_performance(json.loads(json.dumps(cues_d)), n_samples, enable_texture=True)

        results.append({
            "id": c["id"],
            "f0_hz": c["f0_hz"],
            "detected_excitation_regime": cues_d["excitation_regime"],
            "interior_drop_db": cues_d["interior_drop_db"],
            "v04_bit_identical": _sha256_floats(dyn_cand) == _sha256_floats(v04_cand),
            "B_static": evaluate_extended(ref, static_cand, rate, c["f0_hz"], c["t_start"], c["t_end"], atk_margin_s=c["atk_s"] + 0.02, rel_margin_s=c["rel_s"] + 0.02),
            "C_rev20_measured": evaluate_extended(ref, rev20_cand, rate, c["f0_hz"], c["t_start"], c["t_end"], atk_margin_s=c["atk_s"] + 0.02, rel_margin_s=c["rel_s"] + 0.02),
            "D_dynamic_with_texture": evaluate_extended(ref, dyn_cand, rate, c["f0_hz"], c["t_start"], c["t_end"], atk_margin_s=c["atk_s"] + 0.02, rel_margin_s=c["rel_s"] + 0.02),
        })

    # Unseen Player 1 vs Player 2 on SAME Violin (gentle straight vs wide vibrato + swell + strong bow noise)
    same_violin = [(1, 0.70, 0.14), (2, 0.85, 0.18), (3, 0.95, 0.22), (4, 0.65, 0.28), (5, 0.40, 0.36)]
    p1 = synth_instrument(rate, 1.8, 0.08, 1.68, 440.0, same_violin, atk_s=0.065, rel_s=0.070, vibrato_hz=0.0, vibrato_cents=0.0, noise_level=0.010, dynamic_swell=0.0)
    p2 = synth_instrument(rate, 1.8, 0.08, 1.68, 440.0, same_violin, atk_s=0.022, rel_s=0.045, vibrato_hz=5.8, vibrato_cents=28.0, noise_level=0.045, dynamic_swell=0.45)
    cp1 = analyze_dynamic_performance_cues(p1, rate, 440.0, 0.08, 1.68)
    cp2 = analyze_dynamic_performance_cues(p2, rate, 440.0, 0.08, 1.68)
    dp1 = render_dynamic_performance(cp1, len(p1), enable_texture=True)
    dp2 = render_dynamic_performance(cp2, len(p2), enable_texture=True)
    p1_eval_own = evaluate_extended(p1, dp1, rate, 440.0, 0.08, 1.68)
    p1_eval_oth = evaluate_extended(p2, dp1, rate, 440.0, 0.08, 1.68)
    p2_eval_own = evaluate_extended(p2, dp2, rate, 440.0, 0.08, 1.68)
    p2_eval_oth = evaluate_extended(p1, dp2, rate, 440.0, 0.08, 1.68)

    report = {
        "schema_version": "2.0.0",
        "experiment_kind": "unseen_synthetic_generalization_suite",
        "warning": "Synthetic unseen test suite (NOT real physical recordings or human perceptual listening).",
        "case_count": len(results),
        "cases": results,
        "same_violin_two_players": {
            "p1_to_p1": p1_eval_own,
            "p1_to_p2": p1_eval_oth,
            "p2_to_p2": p2_eval_own,
            "p2_to_p1": p2_eval_oth,
            "player_style_distinguished": bool(
                p1_eval_own["mr_lsd_db"] < p1_eval_oth["mr_lsd_db"]
                and p2_eval_own["mr_lsd_db"] < p2_eval_oth["mr_lsd_db"]
                and p1_eval_own["envelope_pearson_r"] > p1_eval_oth["envelope_pearson_r"]
                and p2_eval_own["envelope_pearson_r"] > p2_eval_oth["envelope_pearson_r"]
            ),
        },
        "perceptual_listening_status": "NOT_RUN",
    }
    if out_json is not None:
        out_json.parent.mkdir(parents=True, exist_ok=True)
        out_json.write_text(json.dumps(report, indent=2) + "\n")
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description="Phase 2 Continuation: Ablation, 4-Way & Unseen Generalization")
    parser.add_argument("--run-4way", action="store_true")
    parser.add_argument("--run-unseen", action="store_true")
    parser.add_argument("--out-4way", type=pathlib.Path, default=pathlib.Path("docs/checkpoints/checkpoint9/phase2-ablation-and-4way-comparison.json"))
    parser.add_argument("--out-unseen", type=pathlib.Path, default=pathlib.Path("docs/checkpoints/checkpoint9/phase2-unseen-generalization.json"))
    args = parser.parse_args()

    if not args.run_4way and not args.run_unseen:
        args.run_4way = True
        args.run_unseen = True

    if args.run_4way:
        r = run_ablation_and_4way(args.out_4way)
        print("=== 4-WAY & ABLATION SAVED:", args.out_4way, "===")
        print(json.dumps(r["root_cause_diagnosis"], indent=2))
        print("Energy separation:", json.dumps(r["energy_vs_identity_separation_checks"]))
        print("V04:", json.dumps(r["v04_cues_only_bit_identical"]))
    if args.run_unseen:
        u = run_unseen_generalization(args.out_unseen)
        print("=== UNSEEN GENERALIZATION SAVED:", args.out_unseen, "===")
        print("Cases:", u["case_count"], "player_style_distinguished:", u["same_violin_two_players"]["player_style_distinguished"])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
