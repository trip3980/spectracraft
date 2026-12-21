#!/usr/bin/env python3
"""
Local Independent Replication of Stochastic Spectral Variance Mathematical Control
(EXP-EXT-STOCHASTIC-100, Charter Part C / STOCHASTIC_SPECTRAL_VARIANCE).

Pure Python stdlib (zero numpy/scipy). Synthetic mathematical control only —
NOT native Rust audio reconstruction evidence and NOT human listening evidence.

Measures independent realizations of identical PSD noise across:
- Window functions: Hann vs Rectangular
- Noise colors: white, pink (Voss-McCartney approximation), brown (leaky integrator)
- Durations: 0.25s vs 1.0s (at 8192 Hz sample rate for fast exact radix-2 FFTs)
- Modulation: unmodulated vs 20 Hz AM (comparing broad-band RMS diff, known-rate
  envelope contrast at 20 Hz, AND blind envelope-spectrum peak search across 4..60 Hz).
"""

from __future__ import annotations

import argparse
import json
import math
import pathlib
import random
import statistics
from typing import Callable, List, Sequence, Tuple


def fft_radix2(buf: List[complex]) -> List[complex]:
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
    length = 2
    while length <= n:
        ang = -2.0 * math.pi / length
        wlen = complex(math.cos(ang), math.sin(ang))
        half = length // 2
        for i in range(0, n, length):
            w = 1.0 + 0j
            for k in range(half):
                u = buf[i + k]
                v = buf[i + k + half] * w
                buf[i + k] = u + v
                buf[i + k + half] = u - v
                w *= wlen
        length <<= 1
    return buf


def make_window(name: str, n: int) -> List[float]:
    if name == "rect":
        return [1.0] * n
    if name == "hann":
        return [0.5 * (1.0 - math.cos(2.0 * math.pi * i / max(1, n - 1))) for i in range(n)]
    raise ValueError(name)


def gen_noise(rng: random.Random, n: int, color: str) -> List[float]:
    if color == "white":
        xs = [rng.gauss(0.0, 1.0) for _ in range(n)]
    elif color == "brown":
        y = 0.0
        xs = []
        for _ in range(n):
            y = 0.98 * y + rng.gauss(0.0, 1.0)
            xs.append(y)
    elif color == "pink":
        # 3-pole Paul Kellet pink filter approximation
        b0 = b1 = b2 = b3 = b4 = b5 = b6 = 0.0
        xs = []
        for _ in range(n):
            w = rng.gauss(0.0, 1.0)
            b0 = 0.99886 * b0 + w * 0.0555179
            b1 = 0.99332 * b1 + w * 0.0750759
            b2 = 0.96900 * b2 + w * 0.1538520
            b3 = 0.86650 * b3 + w * 0.3104856
            b4 = 0.55000 * b4 + w * 0.5329522
            b5 = -0.7616 * b5 - w * 0.0168980
            xs.append(b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362)
            b6 = w * 0.115926
    else:
        raise ValueError(color)
    mean = sum(xs) / n
    centered = [x - mean for x in xs]
    rms = math.sqrt(sum(x * x for x in centered) / n)
    return [x / max(rms, 1e-12) for x in centered]


def apply_am(xs: Sequence[float], sr: int, mod_hz: float, depth: float) -> List[float]:
    if mod_hz <= 0.0 or depth <= 0.0:
        return list(xs)
    out = [x * (1.0 + depth * math.cos(2.0 * math.pi * mod_hz * i / sr)) for i, x in enumerate(xs)]
    rms = math.sqrt(sum(v * v for v in out) / len(out))
    return [v / max(rms, 1e-12) for v in out]


def spectrum_mag_db(xs: Sequence[float], win: Sequence[float], n_fft: int) -> List[float]:
    buf = [complex(xs[i] * win[i], 0.0) for i in range(n_fft)]
    sp = fft_radix2(buf)
    return [20.0 * math.log10(max(abs(sp[k]), 1e-9)) for k in range(1, n_fft // 2)]


def broadband_band_diffs_db(
    a_db: Sequence[float], b_db: Sequence[float], n_bands: int = 8
) -> float:
    n = len(a_db)
    sq = 0.0
    for bi in range(n_bands):
        lo = (bi * n) // n_bands
        hi = max(lo + 1, ((bi + 1) * n) // n_bands)
        pa = sum(10.0 ** (v / 10.0) for v in a_db[lo:hi]) / (hi - lo)
        pb = sum(10.0 ** (v / 10.0) for v in b_db[lo:hi]) / (hi - lo)
        d = 10.0 * math.log10(max(pa, 1e-12) / max(pb, 1e-12))
        sq += d * d
    return math.sqrt(sq / n_bands)


def env_mod_contrast(xs: Sequence[float], sr: int, target_hz: float | None = 20.0) -> Tuple[float, float]:
    """Return (contrast_at_target_or_peak, detected_peak_hz) from 200 Hz RMS envelope."""
    hop = max(1, sr // 200)
    env = [
        math.sqrt(sum(v * v for v in xs[i : i + hop]) / hop)
        for i in range(0, len(xs) - hop + 1, hop)
    ]
    env_rate = sr / float(hop)
    mean = sum(env) / max(1, len(env))
    ac = [v - mean for v in env]
    dc = max(mean, 1e-9)

    def amp_at(hz: float) -> float:
        re = sum(ac[i] * math.cos(2.0 * math.pi * hz * i / env_rate) for i in range(len(ac)))
        im = sum(ac[i] * math.sin(2.0 * math.pi * hz * i / env_rate) for i in range(len(ac)))
        return (2.0 * math.hypot(re, im) / max(1, len(ac))) / dc

    if target_hz is not None:
        return amp_at(target_hz), target_hz

    best_hz = 0.0
    best_a = -1.0
    for hz in range(4, 61, 2):
        a = amp_at(float(hz))
        if a > best_a:
            best_a = a
            best_hz = float(hz)
    return best_a, best_hz


def run_condition(
    trials: int,
    seed: int,
    sr: int,
    n_fft: int,
    window_name: str,
    color: str,
    mod_hz: float = 0.0,
    mod_depth: float = 0.0,
) -> dict:
    rng = random.Random(seed)
    win = make_window(window_name, n_fft)
    bin_diffs = []
    band_diffs = []
    known_mod = []
    blind_mod_hz = []
    blind_mod_amp = []
    for _ in range(trials):
        a = apply_am(gen_noise(rng, n_fft, color), sr, mod_hz, mod_depth)
        b = apply_am(gen_noise(rng, n_fft, color), sr, mod_hz, mod_depth)
        sa = spectrum_mag_db(a, win, n_fft)
        sb = spectrum_mag_db(b, win, n_fft)
        bin_rms = math.sqrt(sum((x - y) ** 2 for x, y in zip(sa, sb)) / len(sa))
        bin_diffs.append(bin_rms)
        band_diffs.append(broadband_band_diffs_db(sa, sb, 8))
        ka, _ = env_mod_contrast(b, sr, target_hz=20.0)
        ba, bhz = env_mod_contrast(b, sr, target_hz=None)
        known_mod.append(ka)
        blind_mod_amp.append(ba)
        blind_mod_hz.append(bhz)
    return {
        "window": window_name,
        "color": color,
        "n_fft": n_fft,
        "duration_s": round(n_fft / float(sr), 3),
        "mod_hz": mod_hz,
        "mod_depth": mod_depth,
        "trials": trials,
        "seed": seed,
        "fine_bin_rms_diff_db_mean": round(statistics.mean(bin_diffs), 3),
        "fine_bin_rms_diff_db_sd": round(statistics.pstdev(bin_diffs), 3),
        "broadband_8band_rms_diff_db_mean": round(statistics.mean(band_diffs), 3),
        "known_20hz_env_contrast_mean": round(statistics.mean(known_mod), 4),
        "blind_peak_env_contrast_mean": round(statistics.mean(blind_mod_amp), 4),
        "blind_peak_20hz_hit_rate": round(sum(1 for h in blind_mod_hz if abs(h - 20.0) <= 2.0) / trials, 3),
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--trials", type=int, default=100)
    ap.add_argument("--out", default="docs/research/stochastic-spectral-variance-replication.json")
    args = ap.parse_args()

    sr = 4096
    conditions = [
        run_condition(args.trials, 1001, sr, 4096, "hann", "white", 0.0, 0.0),
        run_condition(args.trials, 1002, sr, 4096, "rect", "white", 0.0, 0.0),
        run_condition(args.trials, 1003, sr, 4096, "hann", "pink", 0.0, 0.0),
        run_condition(args.trials, 1004, sr, 4096, "hann", "brown", 0.0, 0.0),
        run_condition(args.trials, 1005, sr, 1024, "hann", "white", 0.0, 0.0),
        run_condition(args.trials, 1006, sr, 4096, "hann", "white", 20.0, 0.70),
        run_condition(args.trials, 1007, sr, 4096, "hann", "white", 0.0, 0.0),
    ]
    # Theoretical exponential-power / Rayleigh magnitude log-difference RMS:
    # Var[ln(Exp(1))] = pi^2/6 => std[20/ln(10) * (ln X - ln Y) / 2] = (10/ln(10))*sqrt(pi^2/3) = 7.8788 dB
    theory_db = (10.0 / math.log(10.0)) * math.sqrt((math.pi ** 2) / 3.0)
    report = {
        "schema_version": 1,
        "experiment_id": "EXP-EXT-STOCHASTIC-100",
        "evidence_class": "locally_reproduced_synthetic_math_control",
        "sample_rate_hz": sr,
        "theoretical_iid_white_bin_diff_db": round(theory_db, 3),
        "note": "Independent local pure-Python replication across windows, noise colors, duration, known 20 Hz modulation, and blind 4..60 Hz modulation search. Synthetic mathematical control only; not acoustic reconstruction proof.",
        "conditions": conditions,
    }
    out_p = pathlib.Path(args.out)
    out_p.parent.mkdir(parents=True, exist_ok=True)
    out_p.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
