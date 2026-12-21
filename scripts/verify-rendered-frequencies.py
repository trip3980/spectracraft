#!/usr/bin/env python3
"""
Independent Rendered-Audio Frequency & Time-Resolved Multi-Pitch Comparator
(`SC-ACOUSTIC-01`, Priorities 4.1 & 4.3).

Independently analyzes actual rendered `dry_candidate.wav` waveforms against
pre-SpectraCraft acoustic ground-truth characterizations (`clean-references/<case_id>.json`),
without consulting SpectraCraft's internal `cues.json` or sharing `reperform.rs` code.

Evaluator versions:
  - `v1` (`sparse_expected_peak_presence_v1` + `mono_yin_100ms_v1`):
    Retained strictly for historical comparability with published Checkpoint9 (`record_revision: 15`).
    Note: the `v1` polyphonic helper tests local spectral-peak prominence (`prom >= 4.0`,
    `spec >= 0.035 * max_spec`) across 3 probe windows around `expected_hzs`; it does NOT check `H2`
    and does NOT prove simultaneous full-timeline voice reconstruction.
  - `v2` (`blind_time_resolved_harmonic_comb_v2` + `mono_yin_40ms_v2`):
    Extracts candidate fundamentals blindly across ALL time frames (`40 ms` hop) via compressed
    harmonic salience + unshared-partial harmonic ownership subtraction without assuming expected
    fundamentals exist. Reports time-resolved candidates, simultaneous voice coverage, candidate-specific
    harmonic support, shared harmonic ownership, false additional voices, missing reference voices,
    frame-level precision & recall, absolute pitch displacement (cents), and reference uncertainty.
  - `v3` (`blind_time_resolved_harmonic_comb_v3` + `mono_fullband_yin_comb_40ms_v3`):
    Operates directly at native sample rate (`44.1/48 kHz`, zero boxcar downsampling or Nyquist aliasing)
    across `32..3500 Hz` fundamentals (`<= 16 kHz` harmonics), disambiguates formant-dominated `H2 >> H1`
    tones without octave jumps, tracks quiet `pp` (`-48 dBFS`) and exponential decay tails via noise-floor-aware
    gating, recovers `-12 dB` unequal-amplitude simultaneous voices, and rejects `2:3` / `3:4` / `4:5:6` /
    `10:12:15` virtual subharmonics while preserving `v1` and `v2` intact for 4-way attribution.
"""

from __future__ import annotations

import argparse
import array
import hashlib
import json
import math
import os
import statistics
import struct
from pathlib import Path
from typing import Dict, List, Optional, Tuple


def read_riff_wav_mono(path: Path) -> Tuple[int, List[float], str]:
    raw_bytes = path.read_bytes()
    sha256 = hashlib.sha256(raw_bytes).hexdigest()
    if len(raw_bytes) < 44 or raw_bytes[:4] != b"RIFF" or raw_bytes[8:12] != b"WAVE":
        raise ValueError(f"Not a valid RIFF WAVE file: {path}")
    pos = 12
    fmt_tag = channels = sample_rate = bits = sub_tag = 0
    pcm = b""
    while pos + 8 <= len(raw_bytes):
        cid = raw_bytes[pos : pos + 4]
        csz = struct.unpack_from("<I", raw_bytes, pos + 4)[0]
        body = raw_bytes[pos + 8 : pos + 8 + csz]
        if cid == b"fmt ":
            fmt_tag, channels, sample_rate, _, _, bits = struct.unpack_from(
                "<HHIIHH", body, 0
            )
            if fmt_tag == 0xFFFE and len(body) >= 26:
                sub_tag = struct.unpack_from("<H", body, 24)[0]
        elif cid == b"data":
            pcm = body
            break
        pos += 8 + csz + (csz & 1)
    eff_tag = sub_tag if fmt_tag == 0xFFFE else fmt_tag
    if eff_tag == 1 and bits == 16:
        arr = array.array("h")
        arr.frombytes(pcm)
        vals = [v / 32768.0 for v in arr]
    elif eff_tag == 1 and bits == 24:
        vals = [
            int.from_bytes(pcm[i : i + 3], "little", signed=True) / 8388608.0
            for i in range(0, len(pcm) - (len(pcm) % 3), 3)
        ]
    elif eff_tag == 1 and bits == 32:
        arr = array.array("i")
        arr.frombytes(pcm)
        vals = [v / 2147483648.0 for v in arr]
    elif eff_tag == 3 and bits == 32:
        arr = array.array("f")
        arr.frombytes(pcm)
        vals = list(arr)
    else:
        raise ValueError(f"Unsupported WAV encoding tag={eff_tag} bits={bits} in {path}")
    if channels > 1:
        vals = [
            sum(vals[i : i + channels]) / channels
            for i in range(0, len(vals) - (len(vals) % channels), channels)
        ]
    return sample_rate, vals, sha256


_TWIDDLE_FWD: Dict[int, List[List[complex]]] = {}


def _get_twiddles(n: int) -> List[List[complex]]:
    if n in _TWIDDLE_FWD:
        return _TWIDDLE_FWD[n]
    stages: List[List[complex]] = []
    length = 2
    while length <= n:
        half = length >> 1
        ang = -2.0 * math.pi / length
        stages.append([complex(math.cos(ang * k), math.sin(ang * k)) for k in range(half)])
        length <<= 1
    _TWIDDLE_FWD[n] = stages
    return stages


def fft_radix2_inplace(buf: List[complex]) -> None:
    n = len(buf)
    j = 0
    for i in range(1, n):
        bit = n >> 1
        while j & bit:
            j ^= bit
            bit >>= 1
        j ^= bit
        if i < j:
            buf[i], buf[j] = buf[j], buf[i]
    stages = _get_twiddles(n)
    length = 2
    for tw in stages:
        half = length >> 1
        for i in range(0, n, length):
            for k in range(half):
                u = buf[i + k]
                v = buf[i + k + half] * tw[k]
                buf[i + k] = u + v
                buf[i + k + half] = u - v
        length <<= 1


def downsample_boxcar(
    samples: List[float], sr: int, target_sr: int = 12000
) -> Tuple[int, List[float]]:
    factor = max(1, round(sr / target_sr))
    if factor <= 1:
        return sr, samples
    eff_sr = sr // factor
    out = [
        sum(samples[i : i + factor]) / factor
        for i in range(0, len(samples) - factor + 1, factor)
    ]
    return eff_sr, out


def independent_yin_f0_frame(
    seg: List[float], sr: int, min_hz: float = 34.0, max_hz: float = 2200.0
) -> Optional[float]:
    w = len(seg) // 2
    tau_min = max(2, int(sr / max_hz))
    tau_max = min(w - 1, int(math.ceil(sr / min_hz)))
    if tau_max <= tau_min + 2:
        return None
    nfft = 1
    while nfft < len(seg) + w:
        nfft <<= 1
    fa = [complex(seg[i], 0.0) if i < w else 0j for i in range(nfft)]
    fb = [complex(seg[i], 0.0) if i < len(seg) else 0j for i in range(nfft)]
    fft_radix2_inplace(fa)
    fft_radix2_inplace(fb)
    fc_conj = [(fb[k] * fa[k].conjugate()).conjugate() for k in range(nfft)]
    fft_radix2_inplace(fc_conj)
    inv_n = 1.0 / nfft

    prefix_sq = [0.0] * (len(seg) + 1)
    acc = 0.0
    for idx, x in enumerate(seg):
        acc += x * x
        prefix_sq[idx + 1] = acc
    e0 = prefix_sq[w]

    cmndf = [1.0] * (tau_max + 1)
    running = 0.0
    for tau in range(1, tau_max + 1):
        etau = prefix_sq[tau + w] - prefix_sq[tau]
        corr = fc_conj[tau].real * inv_n
        d = max(0.0, e0 + etau - 2.0 * corr)
        running += d
        cmndf[tau] = (d * tau / running) if running > 1e-18 else 1.0

    best_tau = None
    thresh = 0.20
    tau = tau_min
    while tau < tau_max:
        if cmndf[tau] < thresh:
            while tau + 1 <= tau_max and cmndf[tau + 1] <= cmndf[tau]:
                tau += 1
            best_tau = tau
            break
        tau += 1
    if best_tau is None:
        best_tau = min(range(tau_min, tau_max + 1), key=lambda t: cmndf[t])
        if cmndf[best_tau] > 0.34:
            return None
    if tau_min < best_tau < tau_max:
        s0, s1, s2 = cmndf[best_tau - 1], cmndf[best_tau], cmndf[best_tau + 1]
        denom = 2.0 * (2.0 * s1 - s2 - s0)
        tau_ref = best_tau + ((s2 - s0) / denom if abs(denom) > 1e-12 else 0.0)
    else:
        tau_ref = float(best_tau)
    return sr / tau_ref if tau_ref > 0 else None


def cents_diff(a_hz: float, b_hz: float) -> float:
    return 1200.0 * math.log2(a_hz / b_hz)


def pearson_corr(xs: List[float], ys: List[float]) -> Optional[float]:
    n = min(len(xs), len(ys))
    if n < 4:
        return None
    mx = sum(xs[:n]) / n
    my = sum(ys[:n]) / n
    num = sum((xs[i] - mx) * (ys[i] - my) for i in range(n))
    dx = math.sqrt(sum((xs[i] - mx) ** 2 for i in range(n)))
    dy = math.sqrt(sum((ys[i] - my) ** 2 for i in range(n)))
    if dx <= 1e-12 or dy <= 1e-12:
        return None
    return max(-1.0, min(1.0, num / (dx * dy)))


def check_sparse_expected_peak_presence_v1(
    dry_samples: List[float],
    sr: int,
    expected_hzs: List[float],
    start_s: float,
    end_s: float,
) -> Dict[str, object]:
    """
    Historical v1 sparse expected-frequency spectral-peak prominence detector.
    Probes 3 FFT windows (`22%`, `50%`, `65%` of `[start_s, end_s]`) and tests
    whether a single local spectral peak near each `expected_hzs` exceeds
    `prom >= 4.0` and `0.035 * max_spec`.
    NOTE: Does NOT verify H2 or harmonic series ownership, does NOT detect false
    extra voices, and does NOT establish simultaneous full-timeline voice presence.
    """
    nfft = 16384
    mid_s = 0.5 * (start_s + end_s)
    probe_times = [
        max(0.0, start_s + 0.22 * (end_s - start_s)),
        max(0.0, mid_s),
        max(0.0, start_s + 0.65 * (end_s - start_s)),
    ]
    matched_per_target = [False] * len(expected_hzs)
    detected_cents_err: List[Optional[float]] = [None] * len(expected_hzs)
    hann = [0.5 * (1.0 - math.cos(2.0 * math.pi * i / (nfft - 1))) for i in range(nfft)]

    for t0 in probe_times:
        i0 = int(t0 * sr)
        if i0 + nfft > len(dry_samples):
            i0 = max(0, len(dry_samples) - nfft)
        if len(dry_samples) < 1024:
            break
        buf = [
            complex((dry_samples[i0 + i] if i0 + i < len(dry_samples) else 0.0) * hann[i], 0.0)
            for i in range(nfft)
        ]
        fft_radix2_inplace(buf)
        spec = [abs(buf[k]) for k in range(nfft // 2 + 1)]
        max_spec = max(spec[1:]) if len(spec) > 1 else 0.0
        if max_spec <= 1e-9:
            continue
        df = sr / nfft
        for idx, target_hz in enumerate(expected_hzs):
            lo_bin = max(2, int(round(target_hz * (2.0 ** (-65.0 / 1200.0)) / df)))
            hi_bin = min(nfft // 2 - 2, int(round(target_hz * (2.0 ** (65.0 / 1200.0)) / df)))
            best_k = max(range(lo_bin, hi_bin + 1), key=lambda k: spec[k])
            # Local spectral-peak prominence test only (does NOT check H2 or harmonic ownership)
            ann_lo = max(1, best_k - 35)
            ann_hi = min(nfft // 2, best_k + 35)
            ann = sorted(spec[k] for k in range(ann_lo, ann_hi + 1) if abs(k - best_k) > 5)
            floor = ann[len(ann) // 2] if ann else 1e-12
            prom = spec[best_k] / max(floor, 1e-12)
            if spec[best_k] >= max_spec * 0.035 and prom >= 4.0:
                matched_per_target[idx] = True
                err = cents_diff(best_k * df, target_hz)
                if detected_cents_err[idx] is None or abs(err) < abs(detected_cents_err[idx]):
                    detected_cents_err[idx] = round(err, 2)

    recall = sum(1 for m in matched_per_target if m) / max(1, len(expected_hzs))
    return {
        "method": "sparse_expected_peak_presence_v1",
        "method_scope_note": "3-window neighborhood spectral-peak prominence check; does not verify H2, harmonic ownership, or simultaneous full-timeline coverage.",
        "expected_fundamentals_hz": [round(f, 3) for f in expected_hzs],
        "matched_flags": matched_per_target,
        "best_cents_errors": detected_cents_err,
        "sparse_expected_peak_recall_v1": round(recall, 4),
        "polyphonic_voice_recall": round(recall, 4),
    }


# Keep legacy alias for external callers while exposing accurate method metadata inside
check_polyphonic_rendered_fundamentals = check_sparse_expected_peak_presence_v1


def _blind_extract_frame_multipitch(
    frame_samples: List[float],
    sr: int,
    hann: List[float],
    nfft: int,
    f0_grid: List[float],
    min_hz: float = 45.0,
    max_hz: float = 2200.0,
    max_voices: int = 5,
) -> List[Dict[str, object]]:
    """
    Blind single-frame multi-pitch estimator (Klapuri 2006 compressed harmonic summation
    + Pertusa/Inesta smooth rolloff harmonic subtraction).
    Never receives or assumes `expected_hzs`.
    """
    win_len = len(hann)
    buf = [0j] * nfft
    mean = sum(frame_samples[:win_len]) / max(1, win_len)
    for i in range(min(win_len, len(frame_samples))):
        buf[i] = complex((frame_samples[i] - mean) * hann[i], 0.0)
    fft_radix2_inplace(buf)
    half = nfft // 2
    df = sr / nfft
    max_eval_hz = min(0.46 * sr, max(6000.0, max_hz * 5.0))
    max_bin = min(half - 2, int(max_eval_hz / df))

    mags = [abs(buf[k]) for k in range(max_bin + 2)]
    init_max = max(mags[2 : max_bin + 1], default=0.0)
    if init_max < 1e-6:
        return []

    # Spectral flatness / tonal concentration check to ignore broadband noise
    sorted_m = sorted(mags[2 : max_bin + 1], reverse=True)
    med_m = sorted_m[len(sorted_m) // 2] if sorted_m else 1e-12
    if init_max / max(med_m, 1e-12) < 5.5:
        return []

    min_pk = init_max * 0.025
    main_lobe_hz = 2.1 * sr / max(1, win_len)
    peaks: List[List[float]] = []  # [hz, orig_amp, residual_amp, claimed_by_count]
    for b in range(2, max_bin):
        m = mags[b]
        if m >= min_pk and m > mags[b - 1] and m >= mags[b + 1]:
            ann_lo = max(1, b - 24)
            ann_hi = min(max_bin, b + 24)
            ann = sorted(mags[k] for k in range(ann_lo, ann_hi + 1) if abs(k - b) > 3)
            fl = ann[len(ann) // 2] if ann else 1e-12
            if m / max(fl, 1e-12) >= 3.2:
                y0 = math.log(max(mags[b - 1], 1e-15))
                y1 = math.log(max(m, 1e-15))
                y2 = math.log(max(mags[b + 1], 1e-15))
                denom = 2.0 * (2.0 * y1 - y0 - y2)
                delta = max(-0.5, min(0.5, (y2 - y0) / denom)) if abs(denom) > 1e-12 else 0.0
                pk_hz = (b + delta) * df
                if min_hz * 0.85 <= pk_hz <= max_eval_hz:
                    peaks.append([pk_hz, m, m, 0.0])

    if not peaks:
        return []

    init_power = sum(p[1] * p[1] for p in peaks)
    selected: List[Dict[str, object]] = []
    first_sal = 0.0

    for v_idx in range(max_voices):
        res_power = sum(p[2] * p[2] for p in peaks)
        res_max = max((p[2] for p in peaks), default=0.0)
        if res_power < init_power * 0.035 or res_max < init_max * 0.065:
            break

        # Build candidate pool from grid + peak subharmonics (1..5) so exact frequencies off-grid are included
        cand_pool = list(f0_grid)
        for pk_hz, _, res_a, _ in peaks:
            if res_a >= init_max * 0.06:
                for div in (1, 2, 3, 4):
                    chz = pk_hz / div
                    if min_hz <= chz <= max_hz:
                        cand_pool.append(chz)

        best_cand: Optional[Tuple[float, float, List[Tuple[int, int, float, float]], bool]] = None
        for cand_f0 in cand_pool:
            if any(abs(cents_diff(cand_f0, float(s["hz"]))) < 75.0 for s in selected):
                continue

            # Check whether cand_f0 is an integer overtone of an already selected lower voice
            overtone_parents: List[Tuple[Dict[str, object], int]] = []
            for s in selected:
                shz = float(s["hz"])
                if cand_f0 > shz * 1.4:
                    ratio = cand_f0 / shz
                    m_int = round(ratio)
                    if 2 <= m_int <= 8 and abs(cents_diff(cand_f0, shz * m_int)) <= 36.0:
                        overtone_parents.append((s, m_int))

            max_h = min(10, max(1, int(max_eval_hz / cand_f0)))
            matched_h: List[Tuple[int, int, float, float]] = []  # (h, pk_idx, pk_hz, res_amp)
            orig_matched_h: List[Tuple[int, float, float]] = []  # (h, pk_hz, orig_amp) including shared bins
            odd_sal = 0.0
            even_sal = 0.0
            orig_odd_sal = 0.0
            orig_even_sal = 0.0
            unshared_hits = 0
            h_present = set()
            orig_h_present = set()

            for h in range(1, max_h + 1):
                target = cand_f0 * h
                hz_tol = max(main_lobe_hz * 0.65, target * 0.021)
                best_pi = -1
                best_pa = 0.0
                best_orig_pi = -1
                best_orig_pa = 0.0
                for pi, (pk_hz, orig_a, res_a, _) in enumerate(peaks):
                    if abs(pk_hz - target) <= hz_tol and abs(cents_diff(pk_hz, target)) <= 35.0:
                        if orig_a >= min_pk and orig_a > best_orig_pa:
                            best_orig_pa = orig_a
                            best_orig_pi = pi
                        if res_a >= min_pk * 0.65 and res_a > best_pa:
                            best_pa = res_a
                            best_pi = pi
                if best_orig_pi >= 0:
                    pk_hz_o, orig_a_o, _, _ = peaks[best_orig_pi]
                    orig_matched_h.append((h, pk_hz_o, orig_a_o))
                    orig_h_present.add(h)
                    wo = (orig_a_o ** 0.65) / (h ** 0.55)
                    if h % 2 == 1:
                        orig_odd_sal += wo
                    else:
                        orig_even_sal += wo
                if best_pi >= 0:
                    pk_hz, orig_a, res_a, claimed = peaks[best_pi]
                    matched_h.append((h, best_pi, pk_hz, res_a))
                    h_present.add(h)
                    w = 1.0 / (h ** 0.55)
                    sal = (res_a ** 0.65) * w
                    if h % 2 == 1:
                        odd_sal += sal
                    else:
                        even_sal += sal
                    if claimed == 0.0:
                        unshared_hits += 1

            if not matched_h:
                continue

            h1_res = next((ra for (h, _, _, ra) in matched_h if h == 1), 0.0)
            h2_res = next((ra for (h, _, _, ra) in matched_h if h == 2), 0.0)
            h3_res = next((ra for (h, _, _, ra) in matched_h if h == 3), 0.0)

            num_f = sum(
                (pk_hz / h) * ((ra ** 0.9) / h) * (4.0 if peaks[pi][3] == 0.0 else 0.5)
                for (h, pi, pk_hz, ra) in matched_h
            )
            den_f = sum(
                ((ra ** 0.9) / h) * (4.0 if peaks[pi][3] == 0.0 else 0.5)
                for (h, pi, _, ra) in matched_h
            )
            refined_hz = (num_f / den_f) if den_f > 1e-12 else cand_f0
            if not (min_hz <= refined_hz <= max_hz):
                continue

            # Inter-harmonic tuning coherence on unshared partials H2..H6 (falling back to all matched H2..H6):
            # Shared partials near another voice's overtone can undergo beat-null phase pulling (~9-12c),
            # whereas unshared partials of a true single oscillator remain tightly harmonic (<= 10.0c)
            # and an equal-tempered 4:5:6 chord's virtual subharmonic has ~13.7c spread across 4:5:6.
            unshared_upper_devs = [
                abs(cents_diff(pk_hz_m, refined_hz * h))
                for (h, pi, pk_hz_m, _) in matched_h
                if 2 <= h <= 6 and peaks[pi][3] == 0.0
            ]
            upper_cents_devs = (
                unshared_upper_devs
                if len(unshared_upper_devs) >= 2
                else [
                    abs(cents_diff(pk_hz_o, refined_hz * h))
                    for (h, pk_hz_o, _) in orig_matched_h
                    if 2 <= h <= 6
                ]
            )
            max_upper_dev_cents = max(upper_cents_devs) if upper_cents_devs else 99.0
            has_coherent_prime_upper = (
                (5 in h_present or 7 in h_present) and max_upper_dev_cents <= 10.0
            )

            has_consecutive_harmonics = any(
                (h in orig_h_present and (h + 1) in orig_h_present)
                for h in range(2, 7)
            )
            orig_odd_share = orig_odd_sal / max(orig_odd_sal + orig_even_sal, 1e-12)
            has_missing_h1_series = (
                h1_res < init_max * 0.045
                and len(matched_h) >= 3
                and unshared_hits >= 2
                and has_consecutive_harmonics
                and has_coherent_prime_upper
                and orig_odd_share >= 0.14
                and (h2_res >= init_max * 0.08 or h3_res >= init_max * 0.08)
            )
            has_strong_pure_tone = (
                v_idx == 0
                and len(matched_h) == 1
                and h1_res >= init_max * 0.75
                and sum(p[1] * p[1] for p in peaks) <= (h1_res * h1_res) * 1.18
            )

            if not has_strong_pure_tone:
                if len(matched_h) < 2:
                    continue
                if h1_res < init_max * 0.045 and not has_missing_h1_series:
                    continue

            # Reject upper harmonic masquerading as an independent voice
            if overtone_parents:
                excess_harms = sum(
                    1 for (_, pi, _, ra) in matched_h if ra >= max(init_max * 0.14, peaks[pi][1] * 0.52)
                )
                if excess_harms < 2 or h1_res < init_max * 0.16:
                    continue

            if v_idx > 0 and not overtone_parents and unshared_hits < 1:
                continue

            total_sal = odd_sal + even_sal
            eff_odd_share = (
                max(odd_sal / max(total_sal, 1e-12), orig_odd_share)
                if has_missing_h1_series
                else (odd_sal / max(total_sal, 1e-12))
            )
            if has_missing_h1_series and has_coherent_prime_upper:
                subharm_factor = 0.88 if eff_odd_share >= 0.14 else 0.25
            else:
                subharm_factor = (
                    0.14 if eff_odd_share < 0.18 else (0.62 if eff_odd_share < 0.26 else 1.0)
                )

            # Octave-up guard: check unexplained residual odd half-harmonics (0.5, 1.5, 2.5, 3.5 * cand_f0)
            half_odd_sal = 0.0
            max_unshared_half_a = 0.0
            if cand_f0 * 0.5 >= min_hz:
                for hh in (0.5, 1.5, 2.5, 3.5):
                    thz = cand_f0 * hh
                    if thz > max_eval_hz:
                        break
                    best_ha = 0.0
                    for pk_hz, _, res_a, claimed in peaks:
                        if res_a >= min_pk * 0.75 and abs(cents_diff(pk_hz, thz)) <= 34.0:
                            if res_a > best_ha:
                                best_ha = res_a
                            if claimed == 0.0 and res_a > max_unshared_half_a:
                                max_unshared_half_a = res_a
                    if best_ha > 0.0:
                        half_odd_sal += (best_ha ** 0.65) / ((2.0 * hh) ** 0.55)
            oct_up_factor = (
                0.12
                if (
                    half_odd_sal > total_sal * 0.20
                    or (half_odd_sal > total_sal * 0.10 and max_unshared_half_a >= max(min_pk * 1.8, h1_res * 0.16))
                )
                else 1.0
            )

            support_bonus = 1.0 + 0.04 * min(5, len(matched_h) - 1)
            score = total_sal * subharm_factor * oct_up_factor * support_bonus

            if best_cand is None or score > best_cand[1]:
                best_cand = (refined_hz, score, matched_h, h1_res >= init_max * 0.045)

        if best_cand is None:
            break
        win_hz, win_score, win_matched, h1_ok = best_cand
        min_sal = (init_max ** 0.65) * (0.24 if v_idx == 0 else 0.30)
        if win_score < min_sal or (v_idx > 0 and win_score < first_sal * 0.22):
            break
        if v_idx == 0:
            first_sal = win_score

        # Estimate smooth spectral rolloff envelope from winner's matched partials so
        # harmonic subtraction removes explained upper partials without destroying genuine
        # louder octave/interval voices.
        # Predict E(h) = ref_a / h^alpha fitted from h=1..4 (especially odd harmonics).
        odd_pairs = [(h, peaks[pi][2]) for (h, pi, _, _) in win_matched if h % 2 == 1]
        if len(odd_pairs) >= 2:
            h_a, a_a = odd_pairs[0]
            h_b, a_b = odd_pairs[-1]
            if a_a > 1e-9 and a_b > 1e-9 and h_b > h_a:
                alpha = max(0.25, min(2.2, math.log(a_a / a_b) / math.log(h_b / h_a)))
            else:
                alpha = 0.85
            base_a = a_a * (h_a ** alpha)
        else:
            alpha = 0.85
            h0, pi0, _, _ = win_matched[0]
            base_a = peaks[pi0][2] * (h0 ** alpha)

        shared_bins: List[float] = []
        unshared_count = 0
        matched_pi_map = {h: pi for (h, pi, _, _) in win_matched}
        for h in range(1, 13):
            fh = win_hz * h
            if fh > max_eval_hz * 1.02:
                break
            for pi, (pk_hz, orig_a, res_a, claimed) in enumerate(peaks):
                if abs(pk_hz - fh) <= max(main_lobe_hz * 0.85, fh * 0.023) or abs(cents_diff(pk_hz, fh)) <= 38.0:
                    if claimed > 0.0:
                        shared_bins.append(round(pk_hz, 2))
                    elif h in matched_pi_map:
                        unshared_count += 1
                    if h == 1:
                        peaks[pi][2] = 0.0
                    else:
                        explained = 1.22 * base_a / (h ** alpha)
                        peaks[pi][2] = max(0.0, res_a - explained)
                    peaks[pi][3] += 1.0

        h_amps = {f"H{h}": round(peaks[pi][1], 6) for (h, pi, _, _) in win_matched if h <= 6}
        selected.append(
            {
                "hz": round(win_hz, 3),
                "salience": round(win_score, 5),
                "harmonic_support_count": len(win_matched),
                "h1_present": h1_ok,
                "unshared_harmonic_count": unshared_count,
                "shared_harmonic_peaks_hz": shared_bins,
                "harmonic_amplitudes": h_amps,
            }
        )

    selected.sort(key=lambda d: float(d["hz"]))
    return selected


def evaluate_polyphonic_time_resolved_v2(
    dry_samples: List[float],
    dry_sr: int,
    orig_samples: Optional[List[float]],
    orig_sr: int,
    expected_events: List[Dict[str, object]],
    min_hz: float = 45.0,
    max_hz: float = 2200.0,
    hop_s: float = 0.040,
    pitch_tol_cents: float = 50.0,
) -> Dict[str, object]:
    """
    Version 2.0 Independent Time-Resolved Blind Multi-Pitch Evaluator (`Priority 4.1`).

    Evaluates EVERY frame (`40 ms` hop) across the audio timeline without assuming
    `expected_events` are present during candidate extraction.
    """
    if dry_sr > 16000:
        dry_sr, dry_samples = downsample_boxcar(dry_samples, dry_sr, 14700)
    if orig_samples is not None and orig_sr > 16000:
        orig_sr, orig_samples = downsample_boxcar(orig_samples, orig_sr, 14700)
    win_len = min(max(512, int(round(0.0929 * dry_sr))), 4096)
    nfft = 4096 if win_len <= 2048 else (8192 if win_len <= 4096 else 16384)
    hann = [0.5 * (1.0 - math.cos(2.0 * math.pi * i / max(1, win_len - 1))) for i in range(win_len)]

    f0_grid: List[float] = []
    g = min_hz
    step_r = 2.0 ** (25.0 / 1200.0)
    while g <= max_hz:
        f0_grid.append(g)
        g *= step_r

    if expected_events:
        eval_start = max(0.0, min(float(e["onset_s"]) for e in expected_events))
        eval_end = min(len(dry_samples) / max(1, dry_sr), max(float(e["offset_s"]) for e in expected_events))
    else:
        eval_start = 0.0
        eval_end = len(dry_samples) / max(1, dry_sr)

    # Pre-scan frame RMS for adaptive floor
    frame_centers: List[float] = []
    frame_rms_list: List[float] = []
    t = eval_start + 0.04
    while t <= eval_end - 0.04:
        c = int(round(t * dry_sr))
        lo = max(0, c - win_len // 2)
        hi = min(len(dry_samples), lo + win_len)
        if hi - lo >= win_len // 2:
            rms = math.sqrt(sum(x * x for x in dry_samples[lo:hi]) / max(1, hi - lo))
            frame_centers.append(round(t, 4))
            frame_rms_list.append(rms)
        t += hop_s

    peak_rms = max(frame_rms_list, default=0.0)
    rms_gate = max(1e-4, peak_rms * 0.035)

    total_frames = len(frame_centers)
    total_ref_instances = 0
    total_pred_instances = 0
    total_tp_instances = 0
    simultaneous_expected_frames = 0
    simultaneous_all_matched_frames = 0
    false_voice_frames = 0

    all_abs_cents: List[float] = []
    per_event_expected_frames = [0] * len(expected_events)
    per_event_matched_frames = [0] * len(expected_events)
    per_event_cents: List[List[float]] = [[] for _ in expected_events]
    per_event_harm_counts: List[List[int]] = [[] for _ in expected_events]
    per_event_h1_flags: List[List[bool]] = [[] for _ in expected_events]
    per_event_unshared_counts: List[List[int]] = [[] for _ in expected_events]

    unmatched_pred_hzs: List[float] = []
    shared_collisions_summary: Dict[str, int] = {}
    time_series_compact: List[Dict[str, object]] = []

    for fi, tc in enumerate(frame_centers):
        c = int(round(tc * dry_sr))
        lo = max(0, c - win_len // 2)
        hi = min(len(dry_samples), lo + win_len)
        cands = (
            _blind_extract_frame_multipitch(
                dry_samples[lo:hi], dry_sr, hann, nfft, f0_grid, min_hz, max_hz
            )
            if frame_rms_list[fi] >= rms_gate
            else []
        )

        # Record shared harmonic relationships among blind candidates in this frame
        for i_a in range(len(cands)):
            for i_b in range(i_a + 1, len(cands)):
                fa = float(cands[i_a]["hz"])
                fb = float(cands[i_b]["hz"])
                for ha in range(1, 9):
                    for hb in range(1, 9):
                        if abs(cents_diff(fa * ha, fb * hb)) <= 35.0:
                            key = f"{round(fa,1)}Hz*H{ha} ~= {round(fb,1)}Hz*H{hb} ({round(0.5*(fa*ha+fb*hb),1)}Hz)"
                            shared_collisions_summary[key] = shared_collisions_summary.get(key, 0) + 1
                            break

        active_ref_indices = [
            ei
            for ei, ev in enumerate(expected_events)
            if (float(ev["onset_s"]) + 0.03) <= tc <= (float(ev["offset_s"]) - 0.03)
        ]
        for ei in active_ref_indices:
            per_event_expected_frames[ei] += 1

        # Greedy closest-cents one-to-one matching within `pitch_tol_cents` (no octave folding)
        used_cand = [False] * len(cands)
        used_ref = [False] * len(active_ref_indices)
        pairs: List[Tuple[float, int, int]] = []
        for r_pos, ei in enumerate(active_ref_indices):
            rhz = float(expected_events[ei]["hz"])
            for ci, cd in enumerate(cands):
                err_abs = abs(cents_diff(float(cd["hz"]), rhz))
                if err_abs <= pitch_tol_cents:
                    pairs.append((err_abs, r_pos, ci))
        pairs.sort(key=lambda x: x[0])

        matched_this_frame = 0
        for err_abs, r_pos, ci in pairs:
            if used_ref[r_pos] or used_cand[ci]:
                continue
            used_ref[r_pos] = True
            used_cand[ci] = True
            matched_this_frame += 1
            ei = active_ref_indices[r_pos]
            cd = cands[ci]
            per_event_matched_frames[ei] += 1
            per_event_cents[ei].append(err_abs)
            per_event_harm_counts[ei].append(int(cd["harmonic_support_count"]))
            per_event_h1_flags[ei].append(bool(cd["h1_present"]))
            per_event_unshared_counts[ei].append(int(cd["unshared_harmonic_count"]))
            all_abs_cents.append(err_abs)

        total_ref_instances += len(active_ref_indices)
        total_pred_instances += len(cands)
        total_tp_instances += matched_this_frame

        if len(active_ref_indices) >= 2:
            simultaneous_expected_frames += 1
            if matched_this_frame == len(active_ref_indices):
                simultaneous_all_matched_frames += 1

        extra_this_frame = [float(cands[ci]["hz"]) for ci in range(len(cands)) if not used_cand[ci]]
        if extra_this_frame:
            false_voice_frames += 1
            unmatched_pred_hzs.extend(extra_this_frame)

        time_series_compact.append(
            {
                "t_s": tc,
                "candidates_hz": [float(cd["hz"]) for cd in cands],
                "harmonic_counts": [int(cd["harmonic_support_count"]) for cd in cands],
            }
        )

    # Cluster unmatched candidate frequencies to report persistent false additional voices
    unmatched_pred_hzs.sort()
    false_clusters: List[List[float]] = []
    for fhz in unmatched_pred_hzs:
        if not false_clusters or abs(cents_diff(fhz, statistics.median(false_clusters[-1]))) > 70.0:
            false_clusters.append([fhz])
        else:
            false_clusters[-1].append(fhz)
    min_persist_frames = max(2, int(math.ceil(total_frames * 0.10)))
    persistent_false_voices = [
        {
            "median_hz": round(statistics.median(cl), 2),
            "frame_count": len(cl),
            "frame_fraction": round(len(cl) / max(1, total_frames), 4),
        }
        for cl in false_clusters
        if len(cl) >= min_persist_frames
    ]

    per_voice_reports: List[Dict[str, object]] = []
    missing_voices: List[float] = []
    for ei, ev in enumerate(expected_events):
        ehz = float(ev["hz"])
        exp_f = per_event_expected_frames[ei]
        mat_f = per_event_matched_frames[ei]
        rec = (mat_f / exp_f) if exp_f > 0 else 0.0
        if rec < 0.50:
            missing_voices.append(round(ehz, 3))
        per_voice_reports.append(
            {
                "expected_hz": round(ehz, 3),
                "expected_frames": exp_f,
                "matched_frames": mat_f,
                "frame_recall": round(rec, 4),
                "median_abs_displacement_cents": round(statistics.median(per_event_cents[ei]), 2)
                if per_event_cents[ei]
                else None,
                "mean_harmonic_support_count": round(
                    sum(per_event_harm_counts[ei]) / len(per_event_harm_counts[ei]), 2
                )
                if per_event_harm_counts[ei]
                else 0.0,
                "h1_present_rate": round(
                    sum(1 for b in per_event_h1_flags[ei] if b) / len(per_event_h1_flags[ei]), 4
                )
                if per_event_h1_flags[ei]
                else 0.0,
                "mean_unshared_harmonic_count": round(
                    sum(per_event_unshared_counts[ei]) / len(per_event_unshared_counts[ei]), 2
                )
                if per_event_unshared_counts[ei]
                else 0.0,
            }
        )

    # Independent reference uncertainty check on original WAV (when provided)
    ref_uncertainty: Dict[str, object] = {"evaluated": False}
    if orig_samples is not None and len(orig_samples) >= win_len and expected_events:
        o_win = min(max(1024, int(round(0.0929 * orig_sr))), 8192)
        o_nfft = 16384 if o_win <= 8192 else 32768
        o_hann = [0.5 * (1.0 - math.cos(2.0 * math.pi * i / max(1, o_win - 1))) for i in range(o_win)]
        o_sim_exp = 0
        o_sim_ok = 0
        o_ambig = 0
        o_cents: List[float] = []
        o_peak_rms = 0.0
        o_rms_vals: List[float] = []
        for tc in frame_centers:
            oc = int(round(tc * orig_sr))
            olo = max(0, oc - o_win // 2)
            ohi = min(len(orig_samples), olo + o_win)
            orms = math.sqrt(sum(x * x for x in orig_samples[olo:ohi]) / max(1, ohi - olo))
            o_rms_vals.append(orms)
            if orms > o_peak_rms:
                o_peak_rms = orms
        o_gate = max(1e-4, o_peak_rms * 0.035)
        for fi, tc in enumerate(frame_centers):
            act = [
                float(ev["hz"])
                for ev in expected_events
                if (float(ev["onset_s"]) + 0.03) <= tc <= (float(ev["offset_s"]) - 0.03)
            ]
            if not act:
                continue
            oc = int(round(tc * orig_sr))
            olo = max(0, oc - o_win // 2)
            ohi = min(len(orig_samples), olo + o_win)
            ocands = (
                _blind_extract_frame_multipitch(
                    orig_samples[olo:ohi], orig_sr, o_hann, o_nfft, f0_grid, min_hz, max_hz
                )
                if o_rms_vals[fi] >= o_gate
                else []
            )
            matched_o = 0
            for rhz in act:
                best_e = min(
                    (abs(cents_diff(float(cd["hz"]), rhz)) for cd in ocands),
                    default=9999.0,
                )
                if best_e <= pitch_tol_cents:
                    matched_o += 1
                    o_cents.append(best_e)
            if len(act) >= 2:
                o_sim_exp += 1
                if matched_o == len(act):
                    o_sim_ok += 1
                else:
                    o_ambig += 1
        orig_sim_cov = (o_sim_ok / o_sim_exp) if o_sim_exp > 0 else 1.0
        ref_uncertainty = {
            "evaluated": True,
            "original_blind_simultaneous_coverage": round(orig_sim_cov, 4),
            "original_ambiguous_frame_fraction": round(o_ambig / max(1, o_sim_exp), 4),
            "original_vs_expected_median_abs_cents": round(statistics.median(o_cents), 2)
            if o_cents
            else None,
            "high_reference_uncertainty": orig_sim_cov < 0.65,
        }

    frame_prec = (total_tp_instances / total_pred_instances) if total_pred_instances > 0 else 1.0
    frame_rec = (total_tp_instances / total_ref_instances) if total_ref_instances > 0 else 0.0
    sim_cov = (
        simultaneous_all_matched_frames / simultaneous_expected_frames
        if simultaneous_expected_frames > 0
        else frame_rec
    )

    return {
        "evaluator_version": "2.0.0",
        "method": "blind_time_resolved_harmonic_comb_v2",
        "evaluated_frame_count": total_frames,
        "hop_s": hop_s,
        "simultaneous_expected_frames": simultaneous_expected_frames,
        "simultaneous_all_voices_matched_frames": simultaneous_all_matched_frames,
        "simultaneous_voice_coverage": round(sim_cov, 4),
        "frame_level_precision": round(frame_prec, 4),
        "frame_level_recall": round(frame_rec, 4),
        "mean_abs_pitch_displacement_cents": round(sum(all_abs_cents) / len(all_abs_cents), 2)
        if all_abs_cents
        else None,
        "median_abs_pitch_displacement_cents": round(statistics.median(all_abs_cents), 2)
        if all_abs_cents
        else None,
        "false_voice_frame_rate": round(false_voice_frames / max(1, total_frames), 4),
        "false_additional_voices": persistent_false_voices,
        "missing_reference_voices_hz": missing_voices,
        "candidate_specific_harmonic_support": per_voice_reports,
        "shared_harmonic_ownership_frames": shared_collisions_summary,
        "reference_uncertainty": ref_uncertainty,
        "time_resolved_candidates": time_series_compact,
    }


def independent_f0_frame_v3(
    seg: List[float], sr: int, min_hz: float = 32.0, max_hz: float = 3500.0
) -> Optional[float]:
    """
    Full-band native-rate (`44.1/48 kHz`) YIN + harmonic-comb disambiguator (`v3`).
    Eliminates `downsample_boxcar` aliasing above `7.35 kHz`, supports fundamentals up to
    `3500 Hz` (high violin `E6 = 1318.5 Hz`, piccolo `D6+`), and resolves `H2 >> H1` formant
    dominance or missing-`H1` monophonic tones without seeding from nominal MIDI.
    """
    w = len(seg) // 2
    tau_min = max(2, int(sr / max_hz))
    tau_max = min(w - 1, int(math.ceil(sr / min_hz)))
    if tau_max <= tau_min + 2:
        return None
    nfft = 1
    while nfft < len(seg) + w:
        nfft <<= 1
    fa = [complex(seg[i], 0.0) if i < w else 0j for i in range(nfft)]
    fb = [complex(seg[i], 0.0) if i < len(seg) else 0j for i in range(nfft)]
    fft_radix2_inplace(fa)
    fft_radix2_inplace(fb)
    fc_conj = [(fb[k] * fa[k].conjugate()).conjugate() for k in range(nfft)]
    fft_radix2_inplace(fc_conj)
    inv_n = 1.0 / nfft

    prefix_sq = [0.0] * (len(seg) + 1)
    acc = 0.0
    for idx, x in enumerate(seg):
        acc += x * x
        prefix_sq[idx + 1] = acc
    e0 = prefix_sq[w]
    if e0 <= 1e-16:
        return None

    cmndf = [1.0] * (tau_max + 1)
    running = 0.0
    for tau in range(1, tau_max + 1):
        etau = prefix_sq[tau + w] - prefix_sq[tau]
        corr = fc_conj[tau].real * inv_n
        d = max(0.0, e0 + etau - 2.0 * corr)
        running += d
        cmndf[tau] = (d * tau / running) if running > 1e-18 else 1.0

    best_tau = None
    thresh = 0.16
    tau = tau_min
    while tau < tau_max:
        if cmndf[tau] < thresh:
            while tau + 1 <= tau_max and cmndf[tau + 1] <= cmndf[tau]:
                tau += 1
            best_tau = tau
            break
        tau += 1
    if best_tau is None:
        best_tau = min(range(tau_min, tau_max + 1), key=lambda t: cmndf[t])
        if cmndf[best_tau] > 0.34:
            return None

    # Check if `2 * best_tau` (sub-octave `f0 / 2`) is the true fundamental when a strong H2/H3
    # formant created a secondary dip at `best_tau` (`T0 / 2`).
    chosen_tau = best_tau
    double_tau = best_tau * 2
    if double_tau <= tau_max:
        lo_t = max(tau_min, double_tau - max(2, int(round(double_tau * 0.04))))
        hi_t = min(tau_max, double_tau + max(2, int(round(double_tau * 0.04))))
        sub_tau = min(range(lo_t, hi_t + 1), key=lambda t: cmndf[t])
        if cmndf[sub_tau] <= max(0.24, cmndf[best_tau] + 0.08):
            # Confirm odd harmonic energy of `sr / sub_tau` in Hann spectrum
            spec_n = 1
            while spec_n < len(seg):
                spec_n <<= 1
            spec_n = max(spec_n, 4096)
            win_n = min(len(seg), spec_n)
            mean_s = sum(seg[:win_n]) / max(1, win_n)
            sbuf = [
                complex(
                    (seg[i] - mean_s)
                    * 0.5
                    * (1.0 - math.cos(2.0 * math.pi * i / max(1, win_n - 1))),
                    0.0,
                )
                if i < win_n
                else 0j
                for i in range(spec_n)
            ]
            fft_radix2_inplace(sbuf)
            df = sr / spec_n
            f_sub = sr / sub_tau
            odd_e = 0.0
            even_e = 0.0
            for h in range(1, 8):
                fh = f_sub * h
                if fh >= 0.46 * sr:
                    break
                bk = int(round(fh / df))
                tol_b = max(2, int(round(fh * 0.025 / df)))
                lo_b = max(1, bk - tol_b)
                hi_b = min(spec_n // 2 - 1, bk + tol_b)
                pk = max((abs(sbuf[k]) for k in range(lo_b, hi_b + 1)), default=0.0)
                if h % 2 == 1:
                    odd_e += pk * pk
                else:
                    even_e += pk * pk
            yin_proves_half_period = (
                cmndf[best_tau] >= 0.038
                and cmndf[sub_tau] < 0.06
                and cmndf[sub_tau] < cmndf[best_tau] * 0.25
                and cmndf[sub_tau] + 0.030 < cmndf[best_tau]
            )
            min_odd_share = 0.008 if yin_proves_half_period else 0.04
            if odd_e >= (odd_e + even_e) * min_odd_share:
                chosen_tau = sub_tau

    if tau_min < chosen_tau < tau_max:
        s0, s1, s2 = cmndf[chosen_tau - 1], cmndf[chosen_tau], cmndf[chosen_tau + 1]
        denom = 2.0 * (2.0 * s1 - s2 - s0)
        tau_ref = chosen_tau + ((s2 - s0) / denom if abs(denom) > 1e-12 else 0.0)
    else:
        tau_ref = float(chosen_tau)
    return sr / tau_ref if tau_ref > 0 else None


def _blind_extract_frame_multipitch_v3(
    frame_samples: List[float],
    sr: int,
    hann: List[float],
    nfft: int,
    f0_grid: List[float],
    min_hz: float = 34.0,
    max_hz: float = 3200.0,
    max_voices: int = 5,
) -> List[Dict[str, object]]:
    """
    Version 3.0 Full-Band Blind Multi-Pitch Estimator (`Section 10`).
    Runs at native sample rate (`44.1/48 kHz`) up to `16 kHz` harmonics without boxcar
    downsampling, rejects `2:3` / `3:4` / `4:5:6` / `10:12:15` virtual subharmonics,
    handles `H1 = 0` missing-fundamental voices and `H2 >> H1` formants, and recovers
    simultaneous voices with up to `12-15 dB` amplitude imbalance.
    """
    win_len = len(hann)
    buf = [0j] * nfft
    mean = sum(frame_samples[:win_len]) / max(1, win_len)
    for i in range(min(win_len, len(frame_samples))):
        buf[i] = complex((frame_samples[i] - mean) * hann[i], 0.0)
    fft_radix2_inplace(buf)
    half = nfft // 2
    df = sr / nfft
    max_eval_hz = min(0.46 * sr, max(12000.0, min(16800.0, max_hz * 6.0)))
    max_bin = min(half - 2, int(max_eval_hz / df))

    mags = [abs(buf[k]) for k in range(max_bin + 2)]
    init_max = max(mags[2 : max_bin + 1], default=0.0)
    if init_max < 2e-6:
        return []

    sorted_m = sorted(mags[2 : max_bin + 1], reverse=True)
    med_m = sorted_m[len(sorted_m) // 2] if sorted_m else 1e-12
    if init_max / max(med_m, 1e-12) < 5.2:
        return []

    min_pk = init_max * 0.015
    main_lobe_hz = 2.1 * sr / max(1, win_len)
    peaks: List[List[float]] = []  # [hz, orig_amp, residual_amp, claimed_by_count]
    ann_rad = max(24, int(round(130.0 / max(df, 1.0))))
    guard_rad = max(3, int(round(18.0 / max(df, 1.0))))
    for b in range(2, max_bin):
        m = mags[b]
        if m >= min_pk and m > mags[b - 1] and m >= mags[b + 1]:
            ann_lo = max(1, b - ann_rad)
            ann_hi = min(max_bin, b + ann_rad)
            ann = sorted(mags[k] for k in range(ann_lo, ann_hi + 1) if abs(k - b) > guard_rad)
            fl = ann[len(ann) // 2] if ann else 1e-12
            if m / max(fl, 1e-12) >= 3.2:
                y0 = math.log(max(mags[b - 1], 1e-15))
                y1 = math.log(max(m, 1e-15))
                y2 = math.log(max(mags[b + 1], 1e-15))
                denom = 2.0 * (2.0 * y1 - y0 - y2)
                delta = max(-0.5, min(0.5, (y2 - y0) / denom)) if abs(denom) > 1e-12 else 0.0
                pk_hz = (b + delta) * df
                if min_hz * 0.85 <= pk_hz <= max_eval_hz:
                    peaks.append([pk_hz, m, m, 0.0])

    if not peaks:
        return []

    init_power = sum(p[1] * p[1] for p in peaks)
    selected: List[Dict[str, object]] = []
    first_sal = 0.0

    for v_idx in range(max_voices):
        res_power = sum(p[2] * p[2] for p in peaks)
        res_max = max((p[2] for p in peaks), default=0.0)
        if res_power < init_power * 0.010 or res_max < init_max * 0.028:
            break

        cand_pool = list(f0_grid)
        for pk_hz, _, res_a, _ in peaks:
            if res_a >= init_max * 0.028:
                for div in (1, 2, 3, 4, 5):
                    chz = pk_hz / div
                    if min_hz <= chz <= max_hz:
                        cand_pool.append(chz)

        best_cand: Optional[Tuple[float, float, List[Tuple[int, int, float, float]], bool]] = None
        for cand_f0 in cand_pool:
            if any(abs(cents_diff(cand_f0, float(s["hz"]))) < 75.0 for s in selected):
                continue

            overtone_parents: List[Tuple[Dict[str, object], int]] = []
            for s in selected:
                shz = float(s["hz"])
                if cand_f0 > shz * 1.4:
                    ratio = cand_f0 / shz
                    m_int = round(ratio)
                    if 2 <= m_int <= 12 and abs(cents_diff(cand_f0, shz * m_int)) <= 38.0:
                        overtone_parents.append((s, m_int))

            max_h = min(12, max(1, int(max_eval_hz / cand_f0)))
            matched_h: List[Tuple[int, int, float, float]] = []
            orig_matched_h: List[Tuple[int, float, float]] = []
            odd_sal = 0.0
            even_sal = 0.0
            orig_odd_sal = 0.0
            orig_even_sal = 0.0
            coprime6_orig_pw = 0.0
            total_orig_pw = 0.0
            unshared_hits = 0
            h_present = set()
            orig_h_present = set()

            for h in range(1, max_h + 1):
                target = cand_f0 * h
                hz_tol = max(main_lobe_hz * 0.65, target * 0.021)
                best_pi = -1
                best_pa = 0.0
                best_orig_pi = -1
                best_orig_pa = 0.0
                for pi, (pk_hz, orig_a, res_a, _) in enumerate(peaks):
                    if abs(pk_hz - target) <= hz_tol and abs(cents_diff(pk_hz, target)) <= 35.0:
                        if orig_a >= min_pk and orig_a > best_orig_pa:
                            best_orig_pa = orig_a
                            best_orig_pi = pi
                        if res_a >= min_pk * 0.65 and res_a > best_pa:
                            best_pa = res_a
                            best_pi = pi
                if best_orig_pi >= 0:
                    pk_hz_o, orig_a_o, _, _ = peaks[best_orig_pi]
                    orig_matched_h.append((h, pk_hz_o, orig_a_o))
                    orig_h_present.add(h)
                    pw_o = orig_a_o * orig_a_o
                    total_orig_pw += pw_o
                    if math.gcd(h, 6) == 1:
                        coprime6_orig_pw += pw_o
                    wo = (orig_a_o ** 0.65) / (h ** 0.55)
                    if h % 2 == 1:
                        orig_odd_sal += wo
                    else:
                        orig_even_sal += wo
                if best_pi >= 0:
                    pk_hz, orig_a, res_a, claimed = peaks[best_pi]
                    matched_h.append((h, best_pi, pk_hz, res_a))
                    h_present.add(h)
                    w = 1.0 / (h ** 0.55)
                    sal = (res_a ** 0.65) * w
                    if h % 2 == 1:
                        odd_sal += sal
                    else:
                        even_sal += sal
                    if claimed == 0.0:
                        unshared_hits += 1

            if not matched_h:
                continue

            h1_res = next((ra for (h, _, _, ra) in matched_h if h == 1), 0.0)
            h2_res = next((ra for (h, _, _, ra) in matched_h if h == 2), 0.0)
            h3_res = next((ra for (h, _, _, ra) in matched_h if h == 3), 0.0)

            num_f = sum(
                (pk_hz / h) * ((ra ** 0.9) / h) * (4.0 if peaks[pi][3] == 0.0 else 0.5)
                for (h, pi, pk_hz, ra) in matched_h
            )
            den_f = sum(
                ((ra ** 0.9) / h) * (4.0 if peaks[pi][3] == 0.0 else 0.5)
                for (h, pi, _, ra) in matched_h
            )
            refined_hz = (num_f / den_f) if den_f > 1e-12 else cand_f0
            if not (min_hz <= refined_hz <= max_hz):
                continue

            # Reject 2:3 / 3:4 virtual subharmonics (`2u` under `3u + 4u`) where `1.5*f0` (`3u`)
            # is a prominent non-harmonic peak and harmonics coprime to 6 carry negligible power.
            if h1_res < init_max * 0.030 and coprime6_orig_pw < total_orig_pw * 0.035:
                three_halves = 1.5 * refined_hz
                has_three_halves = any(
                    abs(cents_diff(pk_hz, three_halves)) <= 35.0 and orig_a >= init_max * 0.04
                    for (pk_hz, orig_a, _, _) in peaks
                )
                if has_three_halves:
                    continue

            unshared_upper_devs = [
                abs(cents_diff(pk_hz_m, refined_hz * h))
                for (h, pi, pk_hz_m, _) in matched_h
                if 2 <= h <= 7 and peaks[pi][3] == 0.0
            ]
            upper_cents_devs = (
                unshared_upper_devs
                if len(unshared_upper_devs) >= 2
                else [
                    abs(cents_diff(pk_hz_o, refined_hz * h))
                    for (h, pk_hz_o, _) in orig_matched_h
                    if 2 <= h <= 7
                ]
            )
            max_upper_dev_cents = max(upper_cents_devs) if upper_cents_devs else 99.0
            has_coherent_prime_upper = (
                max_upper_dev_cents <= 9.5
                and any(
                    h_p in (5, 7) and abs(cents_diff(pk_hz_m, refined_hz * h_p)) <= 9.5
                    for (h_p, _, pk_hz_m, _) in matched_h
                )
            )
            has_consecutive_harmonics = any(
                (h in orig_h_present and (h + 1) in orig_h_present)
                for h in range(2, 7)
            )
            orig_odd_share = orig_odd_sal / max(orig_odd_sal + orig_even_sal, 1e-12)
            has_missing_h1_series = (
                h1_res < init_max * 0.030
                and len(matched_h) >= 3
                and unshared_hits >= 2
                and has_consecutive_harmonics
                and has_coherent_prime_upper
                and orig_odd_share >= 0.14
                and (h2_res >= init_max * 0.06 or h3_res >= init_max * 0.06)
            )
            has_strong_pure_tone = (
                v_idx == 0
                and len(matched_h) == 1
                and h1_res >= init_max * 0.75
                and sum(p[1] * p[1] for p in peaks) <= (h1_res * h1_res) * 1.18
            )

            if not has_strong_pure_tone:
                if len(matched_h) < 2:
                    continue
                if h1_res < init_max * 0.030 and not has_missing_h1_series:
                    continue

            if overtone_parents:
                excess_harms = sum(
                    1
                    for (_, pi, _, ra) in matched_h
                    if ra >= max(init_max * 0.12, peaks[pi][1] * 0.52)
                )
                if excess_harms < 2 or h1_res < init_max * 0.14:
                    continue

            if v_idx > 0 and not overtone_parents:
                if unshared_hits < 1:
                    continue
                if h1_res < init_max * 0.08 and (unshared_hits < 2 or max_upper_dev_cents > 12.0):
                    continue

            total_sal = odd_sal + even_sal
            eff_odd_share = (
                max(odd_sal / max(total_sal, 1e-12), orig_odd_share)
                if has_missing_h1_series
                else (odd_sal / max(total_sal, 1e-12))
            )
            if has_missing_h1_series and has_coherent_prime_upper:
                subharm_factor = 0.88 if eff_odd_share >= 0.14 else 0.22
            elif h1_res >= init_max * 0.035 and 2 in orig_h_present and max_upper_dev_cents <= 11.0:
                # Formant-dominated real fundamental (e.g. H2 >> H1 reed/brass) where H1 IS present
                subharm_factor = 0.90 if eff_odd_share >= 0.06 else 0.55
            else:
                subharm_factor = (
                    0.14 if eff_odd_share < 0.18 else (0.62 if eff_odd_share < 0.26 else 1.0)
                )

            # Octave-up guard with 3:4 partner protection (do not mistake 0.75*f0's H2/H6 at
            # 1.5*f0 / 4.5*f0 for odd harmonics of 0.5*f0 when 0.5, 2.5, 3.5*f0 are absent)
            half_odd_sal = 0.0
            half_coprime3_hits = 0
            max_unshared_half_a = 0.0
            if refined_hz * 0.5 >= min_hz:
                for hh in (0.5, 1.5, 2.5, 3.5):
                    thz = refined_hz * hh
                    if thz > max_eval_hz:
                        break
                    best_ha = 0.0
                    for pk_hz, _, res_a, claimed in peaks:
                        if res_a >= min_pk * 0.75 and abs(cents_diff(pk_hz, thz)) <= 34.0:
                            if res_a > best_ha:
                                best_ha = res_a
                            if claimed == 0.0 and res_a > max_unshared_half_a:
                                max_unshared_half_a = res_a
                    if best_ha > 0.0:
                        half_odd_sal += (best_ha ** 0.65) / ((2.0 * hh) ** 0.55)
                        if hh in (0.5, 2.5, 3.5):
                            half_coprime3_hits += 1
                if half_coprime3_hits == 0:
                    partner_hz = 0.75 * refined_hz
                    if any(
                        abs(cents_diff(pk_hz, partner_hz)) <= 35.0 and orig_a >= init_max * 0.05
                        for (pk_hz, orig_a, _, _) in peaks
                    ):
                        half_odd_sal = 0.0
                        max_unshared_half_a = 0.0

            oct_up_factor = (
                0.12
                if (
                    half_odd_sal > total_sal * 0.20
                    or (
                        half_odd_sal > total_sal * 0.10
                        and max_unshared_half_a >= max(min_pk * 1.8, h1_res * 0.16)
                    )
                )
                else 1.0
            )

            support_bonus = 1.0 + 0.04 * min(6, len(matched_h) - 1)
            score = total_sal * subharm_factor * oct_up_factor * support_bonus

            if best_cand is None or score > best_cand[1]:
                best_cand = (refined_hz, score, matched_h, h1_res >= init_max * 0.030)

        if best_cand is None:
            break
        win_hz, win_score, win_matched, h1_ok = best_cand
        min_sal = (init_max ** 0.65) * (0.20 if v_idx == 0 else 0.13)
        if win_score < min_sal or (v_idx > 0 and win_score < first_sal * 0.11):
            break
        if v_idx == 0:
            first_sal = win_score

        odd_pairs = [(h, peaks[pi][2]) for (h, pi, _, _) in win_matched if h % 2 == 1]
        if len(odd_pairs) >= 2:
            h_a, a_a = odd_pairs[0]
            h_b, a_b = odd_pairs[-1]
            if a_a > 1e-9 and a_b > 1e-9 and h_b > h_a:
                alpha = max(0.25, min(2.2, math.log(a_a / a_b) / math.log(h_b / h_a)))
            else:
                alpha = 0.85
            base_a = a_a * (h_a ** alpha)
        else:
            alpha = 0.85
            h0, pi0, _, _ = win_matched[0]
            base_a = peaks[pi0][2] * (h0 ** alpha)

        shared_bins: List[float] = []
        unshared_count = 0
        matched_pi_map = {h: pi for (h, pi, _, _) in win_matched}
        for h in range(1, 15):
            fh = win_hz * h
            if fh > max_eval_hz * 1.02:
                break
            for pi, (pk_hz, orig_a, res_a, claimed) in enumerate(peaks):
                if abs(pk_hz - fh) <= max(main_lobe_hz * 0.85, fh * 0.023) or abs(
                    cents_diff(pk_hz, fh)
                ) <= 38.0:
                    if claimed > 0.0:
                        shared_bins.append(round(pk_hz, 2))
                    elif h in matched_pi_map:
                        unshared_count += 1
                    if h == 1:
                        peaks[pi][2] = 0.0
                    else:
                        explained = 1.22 * base_a / (h ** alpha)
                        peaks[pi][2] = max(0.0, res_a - explained)
                    peaks[pi][3] += 1.0

        h_amps = {f"H{h}": round(peaks[pi][1], 6) for (h, pi, _, _) in win_matched if h <= 6}
        selected.append(
            {
                "hz": round(win_hz, 3),
                "salience": round(win_score, 5),
                "harmonic_support_count": len(win_matched),
                "h1_present": h1_ok,
                "unshared_harmonic_count": unshared_count,
                "shared_harmonic_peaks_hz": shared_bins,
                "harmonic_amplitudes": h_amps,
            }
        )

    selected.sort(key=lambda d: float(d["hz"]))
    return selected


def evaluate_polyphonic_time_resolved_v3(
    dry_samples: List[float],
    dry_sr: int,
    orig_samples: Optional[List[float]],
    orig_sr: int,
    expected_events: List[Dict[str, object]],
    min_hz: float = 34.0,
    max_hz: float = 3200.0,
    hop_s: float = 0.040,
    pitch_tol_cents: float = 50.0,
) -> Dict[str, object]:
    """
    Version 3.0 Full-Band Native-Rate Time-Resolved Blind Multi-Pitch Evaluator (`Section 10`).
    Evaluates every `40 ms` frame at native sample rate without boxcar downsampling.
    """
    win_len = min(max(1024, int(round(0.0929 * dry_sr))), 8192)
    nfft = 1
    while nfft < win_len * 2:
        nfft <<= 1
    nfft = max(4096, min(nfft, 16384))
    hann = [0.5 * (1.0 - math.cos(2.0 * math.pi * i / max(1, win_len - 1))) for i in range(win_len)]

    f0_grid: List[float] = []
    g = min_hz
    step_r = 2.0 ** (25.0 / 1200.0)
    while g <= max_hz:
        f0_grid.append(g)
        g *= step_r

    if expected_events:
        eval_start = max(0.0, min(float(e["onset_s"]) for e in expected_events))
        eval_end = min(
            len(dry_samples) / max(1, dry_sr), max(float(e["offset_s"]) for e in expected_events)
        )
    else:
        eval_start = 0.0
        eval_end = len(dry_samples) / max(1, dry_sr)

    frame_centers: List[float] = []
    frame_rms_list: List[float] = []
    t = eval_start + 0.04
    while t <= eval_end - 0.04:
        c = int(round(t * dry_sr))
        lo = max(0, c - win_len // 2)
        hi = min(len(dry_samples), lo + win_len)
        if hi - lo >= win_len // 2:
            rms = math.sqrt(sum(x * x for x in dry_samples[lo:hi]) / max(1, hi - lo))
            frame_centers.append(round(t, 4))
            frame_rms_list.append(rms)
        t += hop_s

    peak_rms = max(frame_rms_list, default=0.0)
    sorted_rms = sorted(frame_rms_list)
    p05_rms = sorted_rms[max(0, len(sorted_rms) // 20)] if sorted_rms else 0.0
    rms_gate = max(3.5e-5, min(peak_rms * 0.018, max(p05_rms * 3.0, peak_rms * 0.008)))

    total_frames = len(frame_centers)
    total_ref_instances = 0
    total_pred_instances = 0
    total_tp_instances = 0
    simultaneous_expected_frames = 0
    simultaneous_all_matched_frames = 0
    false_voice_frames = 0

    all_abs_cents: List[float] = []
    per_event_expected_frames = [0] * len(expected_events)
    per_event_matched_frames = [0] * len(expected_events)
    per_event_cents: List[List[float]] = [[] for _ in expected_events]
    per_event_harm_counts: List[List[int]] = [[] for _ in expected_events]
    per_event_h1_flags: List[List[bool]] = [[] for _ in expected_events]
    per_event_unshared_counts: List[List[int]] = [[] for _ in expected_events]

    unmatched_pred_hzs: List[float] = []
    shared_collisions_summary: Dict[str, int] = {}
    time_series_compact: List[Dict[str, object]] = []

    for fi, tc in enumerate(frame_centers):
        c = int(round(tc * dry_sr))
        lo = max(0, c - win_len // 2)
        hi = min(len(dry_samples), lo + win_len)
        cands = (
            _blind_extract_frame_multipitch_v3(
                dry_samples[lo:hi], dry_sr, hann, nfft, f0_grid, min_hz, max_hz
            )
            if frame_rms_list[fi] >= rms_gate
            else []
        )

        for i_a in range(len(cands)):
            for i_b in range(i_a + 1, len(cands)):
                fa = float(cands[i_a]["hz"])
                fb = float(cands[i_b]["hz"])
                for ha in range(1, 9):
                    for hb in range(1, 9):
                        if abs(cents_diff(fa * ha, fb * hb)) <= 35.0:
                            key = f"{round(fa,1)}Hz*H{ha} ~= {round(fb,1)}Hz*H{hb} ({round(0.5*(fa*ha+fb*hb),1)}Hz)"
                            shared_collisions_summary[key] = (
                                shared_collisions_summary.get(key, 0) + 1
                            )
                            break

        active_ref_indices = [
            ei
            for ei, ev in enumerate(expected_events)
            if (float(ev["onset_s"]) + 0.03) <= tc <= (float(ev["offset_s"]) - 0.03)
        ]
        for ei in active_ref_indices:
            per_event_expected_frames[ei] += 1

        used_cand = [False] * len(cands)
        used_ref = [False] * len(active_ref_indices)
        pairs: List[Tuple[float, int, int]] = []
        for r_pos, ei in enumerate(active_ref_indices):
            rhz = float(expected_events[ei]["hz"])
            for ci, cd in enumerate(cands):
                err_abs = abs(cents_diff(float(cd["hz"]), rhz))
                if err_abs <= pitch_tol_cents:
                    pairs.append((err_abs, r_pos, ci))
        pairs.sort(key=lambda x: x[0])

        matched_this_frame = 0
        for err_abs, r_pos, ci in pairs:
            if used_ref[r_pos] or used_cand[ci]:
                continue
            used_ref[r_pos] = True
            used_cand[ci] = True
            matched_this_frame += 1
            ei = active_ref_indices[r_pos]
            cd = cands[ci]
            per_event_matched_frames[ei] += 1
            per_event_cents[ei].append(err_abs)
            per_event_harm_counts[ei].append(int(cd["harmonic_support_count"]))
            per_event_h1_flags[ei].append(bool(cd["h1_present"]))
            per_event_unshared_counts[ei].append(int(cd["unshared_harmonic_count"]))
            all_abs_cents.append(err_abs)

        total_ref_instances += len(active_ref_indices)
        total_pred_instances += len(cands)
        total_tp_instances += matched_this_frame

        if len(active_ref_indices) >= 2:
            simultaneous_expected_frames += 1
            if matched_this_frame == len(active_ref_indices):
                simultaneous_all_matched_frames += 1

        extra_this_frame = [float(cands[ci]["hz"]) for ci in range(len(cands)) if not used_cand[ci]]
        if extra_this_frame:
            false_voice_frames += 1
            unmatched_pred_hzs.extend(extra_this_frame)

        time_series_compact.append(
            {
                "t_s": tc,
                "candidates_hz": [float(cd["hz"]) for cd in cands],
                "harmonic_counts": [int(cd["harmonic_support_count"]) for cd in cands],
            }
        )

    unmatched_pred_hzs.sort()
    false_clusters: List[List[float]] = []
    for fhz in unmatched_pred_hzs:
        if not false_clusters or abs(cents_diff(fhz, statistics.median(false_clusters[-1]))) > 70.0:
            false_clusters.append([fhz])
        else:
            false_clusters[-1].append(fhz)
    min_persist_frames = max(2, int(math.ceil(total_frames * 0.10)))
    persistent_false_voices = [
        {
            "median_hz": round(statistics.median(cl), 2),
            "frame_count": len(cl),
            "frame_fraction": round(len(cl) / max(1, total_frames), 4),
        }
        for cl in false_clusters
        if len(cl) >= min_persist_frames
    ]

    per_voice_reports: List[Dict[str, object]] = []
    missing_voices: List[float] = []
    for ei, ev in enumerate(expected_events):
        ehz = float(ev["hz"])
        exp_f = per_event_expected_frames[ei]
        mat_f = per_event_matched_frames[ei]
        rec = (mat_f / exp_f) if exp_f > 0 else 0.0
        if rec < 0.50:
            missing_voices.append(round(ehz, 3))
        per_voice_reports.append(
            {
                "expected_hz": round(ehz, 3),
                "expected_frames": exp_f,
                "matched_frames": mat_f,
                "frame_recall": round(rec, 4),
                "median_abs_displacement_cents": round(statistics.median(per_event_cents[ei]), 2)
                if per_event_cents[ei]
                else None,
                "mean_harmonic_support_count": round(
                    sum(per_event_harm_counts[ei]) / len(per_event_harm_counts[ei]), 2
                )
                if per_event_harm_counts[ei]
                else 0.0,
                "h1_present_rate": round(
                    sum(1 for b in per_event_h1_flags[ei] if b) / len(per_event_h1_flags[ei]), 4
                )
                if per_event_h1_flags[ei]
                else 0.0,
                "mean_unshared_harmonic_count": round(
                    sum(per_event_unshared_counts[ei]) / len(per_event_unshared_counts[ei]), 2
                )
                if per_event_unshared_counts[ei]
                else 0.0,
            }
        )

    ref_uncertainty: Dict[str, object] = {"evaluated": False}
    if orig_samples is not None and len(orig_samples) >= win_len and expected_events:
        o_win = min(max(1024, int(round(0.0929 * orig_sr))), 8192)
        o_nfft = 1
        while o_nfft < o_win * 2:
            o_nfft <<= 1
        o_nfft = max(4096, min(o_nfft, 16384))
        o_hann = [
            0.5 * (1.0 - math.cos(2.0 * math.pi * i / max(1, o_win - 1))) for i in range(o_win)
        ]
        o_sim_exp = 0
        o_sim_ok = 0
        o_ambig = 0
        o_cents: List[float] = []
        o_rms_vals: List[float] = []
        for tc in frame_centers:
            oc = int(round(tc * orig_sr))
            olo = max(0, oc - o_win // 2)
            ohi = min(len(orig_samples), olo + o_win)
            orms = math.sqrt(sum(x * x for x in orig_samples[olo:ohi]) / max(1, ohi - olo))
            o_rms_vals.append(orms)
        o_peak_rms = max(o_rms_vals, default=0.0)
        o_gate = max(3.5e-5, o_peak_rms * 0.018)
        for fi, tc in enumerate(frame_centers):
            act = [
                float(ev["hz"])
                for ev in expected_events
                if (float(ev["onset_s"]) + 0.03) <= tc <= (float(ev["offset_s"]) - 0.03)
            ]
            if not act:
                continue
            oc = int(round(tc * orig_sr))
            olo = max(0, oc - o_win // 2)
            ohi = min(len(orig_samples), olo + o_win)
            ocands = (
                _blind_extract_frame_multipitch_v3(
                    orig_samples[olo:ohi], orig_sr, o_hann, o_nfft, f0_grid, min_hz, max_hz
                )
                if o_rms_vals[fi] >= o_gate
                else []
            )
            matched_o = 0
            for rhz in act:
                best_e = min(
                    (abs(cents_diff(float(cd["hz"]), rhz)) for cd in ocands),
                    default=9999.0,
                )
                if best_e <= pitch_tol_cents:
                    matched_o += 1
                    o_cents.append(best_e)
            if len(act) >= 2:
                o_sim_exp += 1
                if matched_o == len(act):
                    o_sim_ok += 1
                else:
                    o_ambig += 1
        orig_sim_cov = (o_sim_ok / o_sim_exp) if o_sim_exp > 0 else 1.0
        ref_uncertainty = {
            "evaluated": True,
            "original_blind_simultaneous_coverage": round(orig_sim_cov, 4),
            "original_ambiguous_frame_fraction": round(o_ambig / max(1, o_sim_exp), 4),
            "original_vs_expected_median_abs_cents": round(statistics.median(o_cents), 2)
            if o_cents
            else None,
            "high_reference_uncertainty": orig_sim_cov < 0.65,
        }

    frame_prec = (total_tp_instances / total_pred_instances) if total_pred_instances > 0 else 1.0
    frame_rec = (total_tp_instances / total_ref_instances) if total_ref_instances > 0 else 0.0
    sim_cov = (
        simultaneous_all_matched_frames / simultaneous_expected_frames
        if simultaneous_expected_frames > 0
        else frame_rec
    )

    return {
        "evaluator_version": "3.0.0",
        "method": "blind_time_resolved_harmonic_comb_v3",
        "evaluated_frame_count": total_frames,
        "hop_s": hop_s,
        "native_sample_rate_hz": dry_sr,
        "boxcar_downsampled": False,
        "simultaneous_expected_frames": simultaneous_expected_frames,
        "simultaneous_all_voices_matched_frames": simultaneous_all_matched_frames,
        "simultaneous_voice_coverage": round(sim_cov, 4),
        "frame_level_precision": round(frame_prec, 4),
        "frame_level_recall": round(frame_rec, 4),
        "mean_abs_pitch_displacement_cents": round(sum(all_abs_cents) / len(all_abs_cents), 2)
        if all_abs_cents
        else None,
        "median_abs_pitch_displacement_cents": round(statistics.median(all_abs_cents), 2)
        if all_abs_cents
        else None,
        "false_voice_frame_rate": round(false_voice_frames / max(1, total_frames), 4),
        "false_additional_voices": persistent_false_voices,
        "missing_reference_voices_hz": missing_voices,
        "candidate_specific_harmonic_support": per_voice_reports,
        "shared_harmonic_ownership_frames": shared_collisions_summary,
        "reference_uncertainty": ref_uncertainty,
        "time_resolved_candidates": time_series_compact,
    }


def evaluate_monophonic_fullband_v3(
    orig_pcm: List[float],
    orig_sr: int,
    dry_pcm: List[float],
    dry_sr: int,
    expected_notes: List[Dict[str, object]],
    pitch_hop_s: float = 0.040,
) -> Dict[str, object]:
    """
    Version 3.0 Full-Band Monophonic Evaluator (`Section 10`).
    Evaluates native-rate audio (`32..3500 Hz`, zero boxcar aliasing) with formant-safe
    YIN+comb reference extraction and noise-floor-aware quiet `pp`/decay gating.
    """
    n_pitch_frames = min(
        int(len(orig_pcm) / (orig_sr * pitch_hop_s)),
        int(len(dry_pcm) / (dry_sr * pitch_hop_s)),
    )
    win_dry = min(max(2048, int(round(0.0929 * dry_sr))), 8192)
    win_orig = min(max(2048, int(round(0.0929 * orig_sr))), 8192)
    rms_half_dry = max(256, int(round(0.008 * dry_sr)))
    rms_half_orig = max(256, int(round(0.008 * orig_sr)))

    frame_dry_rms: List[float] = []
    frame_orig_rms: List[float] = []
    for fi in range(n_pitch_frames):
        tc = (fi + 0.5) * pitch_hop_s
        c = int(tc * dry_sr)
        lo = max(0, c - rms_half_dry)
        hi = min(len(dry_pcm), c + rms_half_dry)
        frame_dry_rms.append(math.sqrt(sum(x * x for x in dry_pcm[lo:hi]) / max(1, hi - lo)))

        oc = int(tc * orig_sr)
        olo = max(0, oc - rms_half_orig)
        ohi = min(len(orig_pcm), oc + rms_half_orig)
        frame_orig_rms.append(math.sqrt(sum(x * x for x in orig_pcm[olo:ohi]) / max(1, ohi - olo)))

    dry_max_rms = max(frame_dry_rms, default=0.0)
    orig_max_rms = max(frame_orig_rms, default=0.0)
    sorted_dry = sorted(frame_dry_rms)
    p02_dry = sorted_dry[max(0, len(sorted_dry) // 50)] if sorted_dry else 0.0
    dry_gate = max(3.5e-5, min(dry_max_rms * 0.020, max(p02_dry * 3.0, dry_max_rms * 0.006)))

    is_multi_segment = len(expected_notes) == 0
    signed_errs: List[float] = []
    abs_errs: List[float] = []
    active_ref_frames = 0
    voiced_on_active = 0
    correct_50c_frames = 0
    silent_ref_frames = 0
    false_voiced_on_silent = 0
    oct_up_frames = 0
    oct_down_frames = 0
    harm_partial_frames = 0

    for fi in range(n_pitch_frames):
        t = (fi + 0.5) * pitch_hop_s
        cd = int(t * dry_sr)
        dlo = cd - win_dry // 2
        dhi = dlo + win_dry
        co = int(t * orig_sr)
        olo = co - win_orig // 2
        ohi = olo + win_orig
        if dlo < 0 or dhi > len(dry_pcm) or olo < 0 or ohi > len(orig_pcm):
            continue

        ref_hz: Optional[float] = None
        is_ref_silent = False
        if not is_multi_segment:
            matching = [
                n
                for n in expected_notes
                if (float(n["onset_s"]) + 0.05) <= t <= (float(n["offset_s"]) - 0.05)
            ]
            if matching:
                ref_hz = float(matching[0]["hz"])
            elif all(
                t < float(n["onset_s"]) - 0.08 or t > float(n["offset_s"]) + 0.20
                for n in expected_notes
            ) and frame_orig_rms[fi] < max(3.5e-5, orig_max_rms * 0.03):
                is_ref_silent = True
        else:
            if frame_orig_rms[fi] >= max(7.0e-5, orig_max_rms * 0.06):
                ref_hz = independent_f0_frame_v3(orig_pcm[olo:ohi], orig_sr, 32.0, 3500.0)
            elif frame_orig_rms[fi] < max(3.5e-5, orig_max_rms * 0.025):
                is_ref_silent = True

        dry_voiced = frame_dry_rms[fi] >= dry_gate
        dry_hz = (
            independent_f0_frame_v3(dry_pcm[dlo:dhi], dry_sr, 32.0, 3500.0)
            if dry_voiced
            else None
        )

        if is_ref_silent:
            silent_ref_frames += 1
            if dry_hz is not None:
                false_voiced_on_silent += 1
        elif ref_hz is not None and ref_hz > 0.0:
            active_ref_frames += 1
            if dry_hz is not None:
                voiced_on_active += 1
                err = cents_diff(dry_hz, ref_hz)
                signed_errs.append(err)
                abs_errs.append(abs(err))
                if abs(err) <= 50.0:
                    correct_50c_frames += 1
                if 1080.0 <= err <= 1320.0:
                    oct_up_frames += 1
                elif -1320.0 <= err <= -1080.0:
                    oct_down_frames += 1
                elif abs(err) >= 1750.0:
                    harm_partial_frames += 1

    n_comp = len(signed_errs)
    out: Dict[str, object] = {
        "evaluator_version": "3.0.0",
        "method": "mono_fullband_yin_comb_40ms_v3",
        "native_sample_rate_hz": dry_sr,
        "boxcar_downsampled": False,
        "active_ref_frames": active_ref_frames,
        "compared_voiced_frames": n_comp,
        "voicing_coverage_rate": round(voiced_on_active / active_ref_frames, 4)
        if active_ref_frames > 0
        else None,
        "correct_reference_pitch_coverage": round(correct_50c_frames / active_ref_frames, 4)
        if active_ref_frames > 0
        else None,
        "silent_ref_frames": silent_ref_frames,
        "false_voicing_silent_rate": round(false_voiced_on_silent / silent_ref_frames, 4)
        if silent_ref_frames > 0
        else 0.0,
        "mean_signed_error_cents": round(sum(signed_errs) / n_comp, 2) if n_comp > 0 else None,
        "median_signed_error_cents": round(statistics.median(signed_errs), 2)
        if n_comp > 0
        else None,
        "mean_abs_error_cents": round(sum(abs_errs) / n_comp, 2) if n_comp > 0 else None,
        "median_abs_error_cents": round(statistics.median(abs_errs), 2) if n_comp > 0 else None,
        "within_50c_rate": round(sum(1 for e in abs_errs if e <= 50.0) / n_comp, 4)
        if n_comp > 0
        else 0.0,
        "within_25c_rate": round(sum(1 for e in abs_errs if e <= 25.0) / n_comp, 4)
        if n_comp > 0
        else 0.0,
        "octave_up_frame_rate": round(oct_up_frames / n_comp, 4) if n_comp > 0 else 0.0,
        "octave_down_frame_rate": round(oct_down_frames / n_comp, 4) if n_comp > 0 else 0.0,
        "harmonic_partial_error_rate": round(harm_partial_frames / n_comp, 4)
        if n_comp > 0
        else 0.0,
        "total_octave_or_harmonic_error_rate": round(
            (oct_up_frames + oct_down_frames + harm_partial_frames) / n_comp, 4
        )
        if n_comp > 0
        else 0.0,
    }
    if expected_notes:
        poly_check = evaluate_polyphonic_time_resolved_v3(
            dry_pcm, dry_sr, orig_pcm, orig_sr, list(expected_notes), hop_s=0.160
        )
        out["blind_false_extra_voice_rate"] = poly_check["false_voice_frame_rate"]
        out["blind_false_additional_voices"] = poly_check["false_additional_voices"]
        out["blind_frame_precision"] = poly_check["frame_level_precision"]
        out["blind_frame_recall"] = poly_check["frame_level_recall"]
    return out


def evaluate_rendered_wav(
    orig_wav: Path,
    dry_wav: Path,
    ref_json: Optional[Dict[str, object]],
    explicit_poly_targets: Optional[Tuple[List[float], float, float]] = None,
    evaluator_version: str = "both",
    expected_orig_sha256: Optional[str] = None,
    expected_dry_sha256: Optional[str] = None,
) -> Dict[str, object]:
    orig_sr, orig_pcm, orig_sha = read_riff_wav_mono(orig_wav)
    dry_sr, dry_pcm, dry_sha = read_riff_wav_mono(dry_wav)
    dry_pcm_sha = hashlib.sha256(
        struct.pack(f"<{len(dry_pcm)}f", *dry_pcm) if dry_pcm else b""
    ).hexdigest()
    if expected_orig_sha256 and orig_sha != expected_orig_sha256:
        raise ValueError(
            f"Original WAV SHA-256 mismatch for {orig_wav}: expected {expected_orig_sha256}, got {orig_sha}"
        )
    if expected_dry_sha256 and expected_dry_sha256 not in (dry_sha, dry_pcm_sha):
        raise ValueError(
            f"Dry WAV SHA-256 mismatch for {dry_wav}: expected {expected_dry_sha256}, got wav={dry_sha} pcm={dry_pcm_sha}"
        )

    peak_abs = max((abs(x) for x in dry_pcm), default=0.0)
    rms_all = math.sqrt(sum(x * x for x in dry_pcm) / max(1, len(dry_pcm)))

    hop_s = 0.020
    n_frames = min(int(len(orig_pcm) / (orig_sr * hop_s)), int(len(dry_pcm) / (dry_sr * hop_s)))
    orig_env_db: List[float] = []
    dry_env_db: List[float] = []
    for fi in range(n_frames):
        o0 = int(fi * hop_s * orig_sr)
        o1 = min(len(orig_pcm), int((fi + 1) * hop_s * orig_sr))
        d0 = int(fi * hop_s * dry_sr)
        d1 = min(len(dry_pcm), int((fi + 1) * hop_s * dry_sr))
        orms = math.sqrt(sum(x * x for x in orig_pcm[o0:o1]) / max(1, o1 - o0))
        drms = math.sqrt(sum(x * x for x in dry_pcm[d0:d1]) / max(1, d1 - d0))
        orig_env_db.append(20.0 * math.log10(max(orms, 1e-6)))
        dry_env_db.append(20.0 * math.log10(max(drms, 1e-6)))
    env_corr = pearson_corr(orig_env_db, dry_env_db)

    if explicit_poly_targets is not None:
        exp_hzs, s0, s1 = explicit_poly_targets
        exp_events = [{"onset_s": s0, "offset_s": s1, "hz": h} for h in exp_hzs]
        res: Dict[str, object] = {
            "mode": "polyphonic",
            "orig_sha256": orig_sha,
            "dry_sha256": dry_sha,
            "nonzero_pcm": peak_abs > 1e-4,
            "sha256_differs_from_original": orig_sha != dry_sha,
            "dry_peak_abs": round(peak_abs, 5),
            "dry_rms": round(rms_all, 5),
            "envelope_correlation": round(env_corr, 4) if env_corr is not None else None,
        }
        if evaluator_version in ("v1", "both", "all"):
            res["polyphonic"] = check_sparse_expected_peak_presence_v1(
                dry_pcm, dry_sr, exp_hzs, s0, s1
            )
        if evaluator_version in ("v2", "both", "all"):
            v2_poly = evaluate_polyphonic_time_resolved_v2(
                dry_pcm, dry_sr, orig_pcm, orig_sr, exp_events
            )
            # Omit bulky per-frame array from top-level summary unless single-case inspection
            v2_summary = {k: v for k, v in v2_poly.items() if k != "time_resolved_candidates"}
            res["polyphonic_v2"] = v2_summary
        if evaluator_version in ("v3", "all"):
            v3_poly = evaluate_polyphonic_time_resolved_v3(
                dry_pcm, dry_sr, orig_pcm, orig_sr, exp_events
            )
            res["polyphonic_v3"] = {
                k: v for k, v in v3_poly.items() if k != "time_resolved_candidates"
            }
        return res

    expected_notes = (
        ref_json.get("expected_events", ref_json.get("expected_notes", []))
        if ref_json is not None
        else []
    )
    f0_char = (
        ref_json.get("independent_f0_characterization", {})
        if ref_json is not None
        else {}
    )
    is_poly = len(expected_notes) > 1 and (
        any(n.get("overlaps_simultaneous_note", False) for n in expected_notes)
        or f0_char.get("mode")
        in ("chord", "dyad", "triad", "polyphonic", "polyphonic_triad", "simultaneous_chord")
        or abs(float(expected_notes[0]["onset_s"]) - float(expected_notes[1]["onset_s"])) < 0.15
    )
    if is_poly and expected_notes:
        exp_hzs = [float(n["hz"]) for n in expected_notes]
        s0 = min(float(n["onset_s"]) for n in expected_notes)
        s1 = max(float(n["offset_s"]) for n in expected_notes)
        res = {
            "mode": "polyphonic",
            "orig_sha256": orig_sha,
            "dry_sha256": dry_sha,
            "nonzero_pcm": peak_abs > 1e-4,
            "sha256_differs_from_original": orig_sha != dry_sha,
            "dry_peak_abs": round(peak_abs, 5),
            "dry_rms": round(rms_all, 5),
            "envelope_correlation": round(env_corr, 4) if env_corr is not None else None,
        }
        if evaluator_version in ("v1", "both", "all"):
            res["polyphonic"] = check_sparse_expected_peak_presence_v1(
                dry_pcm, dry_sr, exp_hzs, s0, s1
            )
        if evaluator_version in ("v2", "both", "all"):
            v2_poly = evaluate_polyphonic_time_resolved_v2(
                dry_pcm, dry_sr, orig_pcm, orig_sr, list(expected_notes)
            )
            res["polyphonic_v2"] = {
                k: v for k, v in v2_poly.items() if k != "time_resolved_candidates"
            }
        if evaluator_version in ("v3", "all"):
            v3_poly = evaluate_polyphonic_time_resolved_v3(
                dry_pcm, dry_sr, orig_pcm, orig_sr, list(expected_notes)
            )
            res["polyphonic_v3"] = {
                k: v for k, v in v3_poly.items() if k != "time_resolved_candidates"
            }
        return res

    # Monophonic v1 (100 ms hop) + v2 (40 ms hop + blind false-extra-voice check)
    ds_sr, ds_dry = downsample_boxcar(dry_pcm, dry_sr, 14700)
    ds_osr, ds_orig = downsample_boxcar(orig_pcm, orig_sr, 14700)
    win_len = 1360

    def _eval_mono_hop(pitch_hop_s: float) -> Dict[str, object]:
        n_pitch_frames = min(
            int(len(orig_pcm) / (orig_sr * pitch_hop_s)),
            int(len(dry_pcm) / (dry_sr * pitch_hop_s)),
        )
        dry_max_rms = 0.0
        frame_dry_rms: List[float] = []
        frame_orig_rms: List[float] = []
        for fi in range(n_pitch_frames):
            c = int((fi + 0.5) * pitch_hop_s * ds_sr)
            lo = max(0, c - 120)
            hi = min(len(ds_dry), c + 120)
            r = math.sqrt(sum(x * x for x in ds_dry[lo:hi]) / max(1, hi - lo))
            frame_dry_rms.append(r)
            if r > dry_max_rms:
                dry_max_rms = r
            oc = int((fi + 0.5) * pitch_hop_s * ds_osr)
            olo = max(0, oc - 120)
            ohi = min(len(ds_orig), oc + 120)
            or_val = math.sqrt(sum(x * x for x in ds_orig[olo:ohi]) / max(1, ohi - olo))
            frame_orig_rms.append(or_val)

        orig_max_rms = max(frame_orig_rms, default=0.0)
        dry_gate = max(1e-4, dry_max_rms * 0.04)

        is_multi_segment = len(expected_notes) == 0
        signed_errs: List[float] = []
        abs_errs: List[float] = []
        active_ref_frames = 0
        voiced_on_active = 0
        correct_50c_frames = 0
        silent_ref_frames = 0
        false_voiced_on_silent = 0
        oct_up_frames = 0
        oct_down_frames = 0
        harm_partial_frames = 0

        for fi in range(n_pitch_frames):
            t = (fi + 0.5) * pitch_hop_s
            c = int(t * ds_sr)
            lo = c - win_len // 2
            hi = lo + win_len
            if lo < 0 or hi > len(ds_dry):
                continue

            ref_hz: Optional[float] = None
            is_ref_silent = False
            if not is_multi_segment:
                matching = [
                    n
                    for n in expected_notes
                    if (float(n["onset_s"]) + 0.06) <= t <= (float(n["offset_s"]) - 0.06)
                ]
                if matching:
                    ref_hz = float(matching[0]["hz"])
                elif all(
                    t < float(n["onset_s"]) - 0.08 or t > float(n["offset_s"]) + 0.20
                    for n in expected_notes
                ) and frame_orig_rms[fi] < orig_max_rms * 0.05:
                    is_ref_silent = True
            else:
                if frame_orig_rms[fi] >= orig_max_rms * 0.10 and hi <= len(ds_orig):
                    ref_hz = independent_yin_f0_frame(ds_orig[lo:hi], ds_osr, 75.0, 1200.0)
                elif frame_orig_rms[fi] < orig_max_rms * 0.03:
                    is_ref_silent = True

            dry_voiced = frame_dry_rms[fi] >= dry_gate
            dry_hz = (
                independent_yin_f0_frame(ds_dry[lo:hi], ds_sr, 34.0, 2200.0)
                if dry_voiced
                else None
            )

            if is_ref_silent:
                silent_ref_frames += 1
                if dry_hz is not None:
                    false_voiced_on_silent += 1
            elif ref_hz is not None and ref_hz > 0.0:
                active_ref_frames += 1
                if dry_hz is not None:
                    voiced_on_active += 1
                    err = cents_diff(dry_hz, ref_hz)
                    signed_errs.append(err)
                    abs_errs.append(abs(err))
                    if abs(err) <= 50.0:
                        correct_50c_frames += 1
                    if 1080.0 <= err <= 1320.0:
                        oct_up_frames += 1
                    elif -1320.0 <= err <= -1080.0:
                        oct_down_frames += 1
                    elif abs(err) >= 1750.0:
                        harm_partial_frames += 1

        n_comp = len(signed_errs)
        return {
            "active_ref_frames": active_ref_frames,
            "compared_voiced_frames": n_comp,
            "voicing_coverage_rate": round(voiced_on_active / active_ref_frames, 4)
            if active_ref_frames > 0
            else None,
            "correct_reference_pitch_coverage": round(correct_50c_frames / active_ref_frames, 4)
            if active_ref_frames > 0
            else None,
            "silent_ref_frames": silent_ref_frames,
            "false_voicing_silent_rate": round(false_voiced_on_silent / silent_ref_frames, 4)
            if silent_ref_frames > 0
            else 0.0,
            "mean_signed_error_cents": round(sum(signed_errs) / n_comp, 2) if n_comp > 0 else None,
            "median_signed_error_cents": round(statistics.median(signed_errs), 2)
            if n_comp > 0
            else None,
            "mean_abs_error_cents": round(sum(abs_errs) / n_comp, 2) if n_comp > 0 else None,
            "median_abs_error_cents": round(statistics.median(abs_errs), 2) if n_comp > 0 else None,
            "within_50c_rate": round(sum(1 for e in abs_errs if e <= 50.0) / n_comp, 4)
            if n_comp > 0
            else 0.0,
            "within_25c_rate": round(sum(1 for e in abs_errs if e <= 25.0) / n_comp, 4)
            if n_comp > 0
            else 0.0,
            "octave_up_frame_rate": round(oct_up_frames / n_comp, 4) if n_comp > 0 else 0.0,
            "octave_down_frame_rate": round(oct_down_frames / n_comp, 4) if n_comp > 0 else 0.0,
            "harmonic_partial_error_rate": round(harm_partial_frames / n_comp, 4)
            if n_comp > 0
            else 0.0,
            "total_octave_or_harmonic_error_rate": round(
                (oct_up_frames + oct_down_frames + harm_partial_frames) / n_comp, 4
            )
            if n_comp > 0
            else 0.0,
        }

    base: Dict[str, object] = {
        "mode": "monophonic",
        "orig_sha256": orig_sha,
        "dry_sha256": dry_sha,
        "nonzero_pcm": peak_abs > 1e-4,
        "sha256_differs_from_original": orig_sha != dry_sha,
        "dry_peak_abs": round(peak_abs, 5),
        "dry_rms": round(rms_all, 5),
        "envelope_correlation": round(env_corr, 4) if env_corr is not None else None,
    }
    if evaluator_version in ("v1", "both", "all"):
        base.update(_eval_mono_hop(0.100))
    if evaluator_version in ("v2", "both", "all"):
        m2 = _eval_mono_hop(0.040)
        if expected_notes:
            poly_check = evaluate_polyphonic_time_resolved_v2(
                dry_pcm, dry_sr, orig_pcm, orig_sr, list(expected_notes), hop_s=0.160
            )
            m2["blind_false_extra_voice_rate"] = poly_check["false_voice_frame_rate"]
            m2["blind_false_additional_voices"] = poly_check["false_additional_voices"]
            m2["blind_frame_precision"] = poly_check["frame_level_precision"]
            m2["blind_frame_recall"] = poly_check["frame_level_recall"]
        if evaluator_version == "v2":
            base.update(m2)
        else:
            base["monophonic_v2"] = m2
    if evaluator_version in ("v3", "all"):
        m3 = evaluate_monophonic_fullband_v3(
            orig_pcm, orig_sr, dry_pcm, dry_sr, list(expected_notes), pitch_hop_s=0.040
        )
        if evaluator_version == "v3":
            base.update(m3)
        else:
            base["monophonic_v3"] = m3
    return base


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--manifest", default="")
    ap.add_argument("--c8-dir", default="", help="Baseline / Old audio campaign directory")
    ap.add_argument("--c9-dir", default="", help="Candidate / New audio campaign directory")
    ap.add_argument("--v190-c8-dir", default="")
    ap.add_argument("--v190-c9-dir", default="")
    ap.add_argument("--v190-orig-wav", default="")
    ap.add_argument("--single-orig-wav", default="")
    ap.add_argument("--single-dry-wav", default="")
    ap.add_argument("--single-ref-json", default="")
    ap.add_argument(
        "--single-poly-targets",
        default="",
        help="Optional JSON array of {onset_s, offset_s, hz} for single-fixture polyphonic evaluation",
    )
    ap.add_argument("--expected-orig-sha256", default="")
    ap.add_argument("--expected-dry-sha256", default="")
    ap.add_argument(
        "--evaluator-version",
        choices=["v1", "v2", "v3", "both", "all"],
        default="both",
    )
    ap.add_argument("--out-json", required=True)
    args = ap.parse_args()

    if args.single_orig_wav or args.single_dry_wav:
        if not (args.single_orig_wav and args.single_dry_wav):
            raise SystemExit("Both --single-orig-wav and --single-dry-wav are required in single-fixture mode")
        orig_path = Path(args.single_orig_wav)
        dry_path = Path(args.single_dry_wav)
        orig_sr, orig_pcm, orig_sha = read_riff_wav_mono(orig_path)
        dry_sr, dry_pcm, dry_sha = read_riff_wav_mono(dry_path)
        if args.expected_orig_sha256 and orig_sha.lower() != args.expected_orig_sha256.lower():
            raise SystemExit(
                f"Original WAV SHA-256 mismatch: expected {args.expected_orig_sha256}, got {orig_sha}"
            )
        if args.expected_dry_sha256 and dry_sha.lower() != args.expected_dry_sha256.lower():
            raise SystemExit(
                f"Dry WAV SHA-256 mismatch: expected {args.expected_dry_sha256}, got {dry_sha}"
            )

        if args.single_poly_targets:
            events = json.loads(args.single_poly_targets)
            if args.evaluator_version in ("v3", "all"):
                result: Dict[str, object] = evaluate_polyphonic_time_resolved_v3(
                    dry_pcm, dry_sr, orig_pcm, orig_sr, events
                )
            else:
                result = evaluate_polyphonic_time_resolved_v2(
                    dry_pcm, dry_sr, orig_pcm, orig_sr, events
                )
        else:
            expected_notes: List[Dict[str, object]] = []
            if args.single_ref_json:
                ref_obj = json.loads(Path(args.single_ref_json).read_text())
                if "acoustic_regime_decomposition" in ref_obj:
                    reg = ref_obj["acoustic_regime_decomposition"]
                    f0_char = (
                        ref_obj.get("independent_f0_characterization")
                        or ref_obj.get("f0_and_harmonic_characterization")
                        or {}
                    )
                    comb_hz = float(f0_char.get("spectral_comb_f0_hz") or 440.0)
                    yin_hz = float(f0_char.get("independent_yin_unrestricted_median_hz") or comb_hz)
                    f_ref = yin_hz if comb_hz < 180.0 and yin_hz > 0.0 else comb_hz
                    iv = reg["active_excitation_interval_s"]
                    expected_notes = [{"onset_s": float(iv[0]), "offset_s": float(iv[1]), "hz": f_ref}]
                elif "expected_notes" in ref_obj:
                    expected_notes = list(ref_obj["expected_notes"])
            result = evaluate_monophonic_fullband_v3(
                orig_pcm, orig_sr, dry_pcm, dry_sr, expected_notes, pitch_hop_s=0.040
            )

        out_payload = {
            "mode": "single_fixture",
            "evaluator_version": args.evaluator_version,
            "orig_wav": str(orig_path),
            "dry_wav": str(dry_path),
            "orig_sha256": orig_sha,
            "dry_sha256": dry_sha,
            "result": result,
        }
        out_p = Path(args.out_json)
        out_p.parent.mkdir(parents=True, exist_ok=True)
        out_p.write_text(json.dumps(out_payload, indent=2) + "\n")
        return

    if not (args.manifest and args.c8_dir and args.c9_dir):
        raise SystemExit("--manifest, --c8-dir, and --c9-dir are required in batch mode")

    manifest_path = Path(args.manifest)
    manifest_dir = manifest_path.parent
    manifest = json.loads(manifest_path.read_text())

    c8_rep = json.loads((Path(args.c8_dir) / "qualification-report.json").read_text())
    c9_rep = json.loads((Path(args.c9_dir) / "qualification-report.json").read_text())
    c8_by_id = {c["case_id"]: c for c in c8_rep["cases"]}
    c9_by_id = {c["case_id"]: c for c in c9_rep["cases"]}

    comparisons: List[Dict[str, object]] = []
    c8_oct_cases_v1 = 0
    c9_oct_cases_v1 = 0
    c8_within50_v1 = 0
    c9_within50_v1 = 0
    c8_within50_v2 = 0
    c9_within50_v2 = 0
    c8_within50_v3 = 0
    c9_within50_v3 = 0

    for entry in manifest["cases"]:
        cid = entry["case_id"]
        env_var = entry.get("local_wav_env_var")
        if not env_var or env_var not in os.environ:
            continue
        orig_wav = Path(os.environ[env_var])
        exp_orig_sha = entry.get("expected_wav_sha256")
        ann_rel = entry.get("annotation_reference")
        ref_json: Optional[Dict[str, object]] = None
        if ann_rel:
            ref_path = manifest_dir / ann_rel
            if ref_path.suffix == ".json" and ref_path.exists():
                loaded = json.loads(ref_path.read_text())
                if "expected_events" in loaded or "expected_notes" in loaded:
                    ref_json = loaded
        dry8 = Path(c8_by_id[cid]["artifacts_dir"]) / "dry_candidate.wav"
        dry9 = Path(c9_by_id[cid]["artifacts_dir"]) / "dry_candidate.wav"
        exp_dry8_sha = c8_by_id[cid].get("dry_output_sha256")
        exp_dry9_sha = c9_by_id[cid].get("dry_output_sha256")

        m8 = evaluate_rendered_wav(
            orig_wav,
            dry8,
            ref_json,
            evaluator_version=args.evaluator_version,
            expected_orig_sha256=exp_orig_sha,
            expected_dry_sha256=exp_dry8_sha,
        )
        if exp_dry8_sha and exp_dry8_sha == exp_dry9_sha:
            # Verify dry9 file/PCM SHA-256 integrity on disk before reusing identical waveform evaluation
            _, d9_pcm, d9_sha = read_riff_wav_mono(dry9)
            d9_pcm_sha = hashlib.sha256(
                struct.pack(f"<{len(d9_pcm)}f", *d9_pcm) if d9_pcm else b""
            ).hexdigest()
            if exp_dry9_sha not in (d9_sha, d9_pcm_sha):
                raise ValueError(
                    f"Dry WAV SHA-256 mismatch for {dry9}: expected {exp_dry9_sha}, got wav={d9_sha} pcm={d9_pcm_sha}"
                )
            m9 = dict(m8)
            m9["dry_sha256"] = d9_sha
        else:
            m9 = evaluate_rendered_wav(
                orig_wav,
                dry9,
                ref_json,
                evaluator_version=args.evaluator_version,
                expected_orig_sha256=exp_orig_sha,
                expected_dry_sha256=exp_dry9_sha,
            )

        if m8["mode"] == "monophonic":
            if args.evaluator_version in ("v1", "both", "all"):
                if (m8["total_octave_or_harmonic_error_rate"] or 0.0) > 0.02 or (
                    m8["voicing_coverage_rate"] or 0.0
                ) < 0.25:
                    c8_oct_cases_v1 += 1
                if (m9["total_octave_or_harmonic_error_rate"] or 0.0) > 0.02 or (
                    m9["voicing_coverage_rate"] or 0.0
                ) < 0.25:
                    c9_oct_cases_v1 += 1
                if (m8["within_50c_rate"] or 0.0) >= 0.85 and (
                    m8["voicing_coverage_rate"] or 0.0
                ) >= 0.70:
                    c8_within50_v1 += 1
                if (m9["within_50c_rate"] or 0.0) >= 0.85 and (
                    m9["voicing_coverage_rate"] or 0.0
                ) >= 0.70:
                    c9_within50_v1 += 1
            if args.evaluator_version in ("v2", "both", "all"):
                s8 = m8.get("monophonic_v2", m8)
                s9 = m9.get("monophonic_v2", m9)
                if (s8["within_50c_rate"] or 0.0) >= 0.85 and (
                    s8["voicing_coverage_rate"] or 0.0
                ) >= 0.70:
                    c8_within50_v2 += 1
                if (s9["within_50c_rate"] or 0.0) >= 0.85 and (
                    s9["voicing_coverage_rate"] or 0.0
                ) >= 0.70:
                    c9_within50_v2 += 1
            if args.evaluator_version in ("v3", "all"):
                s8_3 = m8.get("monophonic_v3", m8)
                s9_3 = m9.get("monophonic_v3", m9)
                if (s8_3["within_50c_rate"] or 0.0) >= 0.85 and (
                    s8_3["voicing_coverage_rate"] or 0.0
                ) >= 0.70:
                    c8_within50_v3 += 1
                if (s9_3["within_50c_rate"] or 0.0) >= 0.85 and (
                    s9_3["voicing_coverage_rate"] or 0.0
                ) >= 0.70:
                    c9_within50_v3 += 1

        comparisons.append(
            {
                "case_id": cid,
                "display_family": entry["display_family"],
                "source_catalog_id": entry["source_catalog_id"],
                "baseline_a0": m8,
                "candidate_a0": m9,
                # Legacy aliases preserved for backward compatibility
                "checkpoint8_a0": m8,
                "checkpoint9_a0": m9,
            }
        )

    v190_summary = None
    if args.v190_c8_dir and args.v190_c9_dir and args.v190_orig_wav:
        v8_rep = json.loads((Path(args.v190_c8_dir) / "qualification-report.json").read_text())
        v9_rep = json.loads((Path(args.v190_c9_dir) / "qualification-report.json").read_text())
        v8_case = next(
            (c for c in v8_rep["cases"] if c["case_id"] == "real_medley_solos_violin_track190"),
            v8_rep["cases"][0],
        )
        v9_case = next(
            (c for c in v9_rep["cases"] if c["case_id"] == "real_medley_solos_violin_track190"),
            v9_rep["cases"][0],
        )
        dry_v8 = Path(v8_case["artifacts_dir"]) / "dry_candidate.wav"
        dry_v9 = Path(v9_case["artifacts_dir"]) / "dry_candidate.wav"
        orig_v = Path(args.v190_orig_wav)
        v190_summary = {
            "case_id": "real_medley_solos_violin_track190",
            "hypothesis_dyad_hz": [638.0, 850.6],
            "baseline_a0": evaluate_rendered_wav(
                orig_v,
                dry_v8,
                None,
                ([638.0, 850.6], 1.15, 2.45),
                evaluator_version=args.evaluator_version,
                expected_dry_sha256=v8_case.get("dry_output_sha256"),
            ),
            "candidate_a0": evaluate_rendered_wav(
                orig_v,
                dry_v9,
                None,
                ([638.0, 850.6], 1.15, 2.45),
                evaluator_version=args.evaluator_version,
                expected_dry_sha256=v9_case.get("dry_output_sha256"),
            ),
        }

    out = {
        "schema_version": "3.0.0" if args.evaluator_version in ("v3", "all") else "2.0.0",
        "evaluator_version": args.evaluator_version,
        "verifier": "scripts/verify-rendered-frequencies.py (v1 sparse-peak/100ms + v2 blind 40ms/14.7kHz + v3 full-band blind 40ms/native-SR)",
        "pitch_placement_mode": "off (A0)",
        "total_clean_cases": len(comparisons),
        "monophonic_cases_with_octave_or_dropout_failure_c8": c8_oct_cases_v1,
        "monophonic_cases_with_octave_or_dropout_failure_c9": c9_oct_cases_v1,
        "monophonic_cases_passing_within50c_and_70pct_coverage_v1_baseline": c8_within50_v1,
        "monophonic_cases_passing_within50c_and_70pct_coverage_v1_candidate": c9_within50_v1,
        "monophonic_cases_passing_within50c_and_70pct_coverage_v2_baseline": c8_within50_v2,
        "monophonic_cases_passing_within50c_and_70pct_coverage_v2_candidate": c9_within50_v2,
        "monophonic_cases_passing_within50c_and_70pct_coverage_v3_baseline": c8_within50_v3,
        "monophonic_cases_passing_within50c_and_70pct_coverage_v3_candidate": c9_within50_v3,
        "violin_track190_dyad_verification": v190_summary,
        "cases": comparisons,
    }
    out_path = Path(args.out_json)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(out, indent=2) + "\n")
    print(
        f"Rendered WAV verification ({args.evaluator_version}) complete: "
        f"v1 within50c+70%cov={c8_within50_v1}->{c9_within50_v1}; "
        f"v2 within50c+70%cov={c8_within50_v2}->{c9_within50_v2}; "
        f"v3 within50c+70%cov={c8_within50_v3}->{c9_within50_v3}"
    )


if __name__ == "__main__":
    main()
