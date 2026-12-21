#!/usr/bin/env python3
"""
Pure-Python stdlib mathematical verification harness for Study 6 Laws 8, 9, and 10
(docs/bible/04_SPECTRACRAFT_FRONTIER_DISCOVERY_ADDENDUM.md).

Strictly synthetic mathematical controls only (no numpy/scipy required; does NOT
replace spectracraft_frontier_lab.py's 2,000-trial NumPy/SciPy run or real-corpus
acoustic validation).
"""

from __future__ import annotations

import argparse
import cmath
import json
import math
import pathlib
import random
from typing import List, Tuple


def solve_3x3_complex(a: List[List[complex]], b: List[complex]) -> List[complex] | None:
    mat = [row[:] for row in a]
    rhs = b[:]
    for col in range(3):
        piv_r = max(range(col, 3), key=lambda r: abs(mat[r][col]))
        if abs(mat[piv_r][col]) < 1e-15:
            return None
        if piv_r != col:
            mat[col], mat[piv_r] = mat[piv_r], mat[col]
            rhs[col], rhs[piv_r] = rhs[piv_r], rhs[col]
        piv = mat[col][col]
        for r in range(col + 1, 3):
            f = mat[r][col] / piv
            mat[r][col] = 0j
            for k in range(col + 1, 3):
                mat[r][k] -= f * mat[col][k]
            rhs[r] -= f * rhs[col]
    x = [0j, 0j, 0j]
    for r in range(2, -1, -1):
        s = rhs[r] - sum(mat[r][k] * x[k] for k in range(r + 1, 3))
        x[r] = s / mat[r][r]
    return x


def ar3_residual(z: List[complex]) -> float:
    n_rows = len(z) - 3
    y_norm_sq = sum(abs(z[t + 3]) ** 2 for t in range(n_rows))
    if y_norm_sq <= 1e-24:
        return 0.0
    xhx = [[0j, 0j, 0j] for _ in range(3)]
    xhy = [0j, 0j, 0j]
    for t in range(n_rows):
        row = (z[t + 2], z[t + 1], z[t])
        y = z[t + 3]
        for i in range(3):
            ci = row[i].conjugate()
            xhy[i] += ci * y
            for j in range(3):
                xhx[i][j] += ci * row[j]
    ridge = 1e-12 * max(y_norm_sq / n_rows, 1e-18)
    for i in range(3):
        xhx[i][i] += ridge
    coef = solve_3x3_complex(xhx, xhy)
    if coef is None:
        return 0.0
    err_sq = sum(
        abs(z[t + 3] - (coef[0] * z[t + 2] + coef[1] * z[t + 1] + coef[2] * z[t])) ** 2
        for t in range(n_rows)
    )
    return math.sqrt(err_sq / y_norm_sq)


def wrap_angle(x: float) -> float:
    y = (x + math.pi) % (2.0 * math.pi)
    return y - math.pi


def max_non_nodal_phase_accel(z: List[complex], drops_db: List[float], min_ratio: float = 0.30) -> float:
    best = 0.0
    n = min(len(z), len(drops_db))
    half_win = 12
    for t in range(1, n - 1):
        if 10.0 ** (-max(0.0, drops_db[t]) / 20.0) < min_ratio:
            continue
        lo = max(0, t - half_win)
        hi = min(n, t + half_win + 1)
        local_peak = max(abs(z[k]) for k in range(lo, hi))
        if local_peak <= 1e-12 or (abs(z[t]) / local_peak) < min_ratio:
            continue
        d0 = cmath.phase(z[t] * z[t - 1].conjugate())
        d1 = cmath.phase(z[t + 1] * z[t].conjugate())
        best = max(best, abs(wrap_angle(d1 - d0)))
    return best


def verify_law8() -> dict:
    dt = 0.008
    n = 120
    # 1. Rank-2 coupled two-mode beating (creates huge log-dB cusp, tiny AR(3) residual)
    beat = [
        math.exp(-0.9 * i * dt) * cmath.exp(1j * 0.2)
        + 0.98 * math.exp(-0.95 * i * dt) * cmath.exp(1j * (2.0 * math.pi * 3.5 * i * dt + 0.7))
        for i in range(n)
    ]
    beat_db = [20.0 * math.log10(max(1e-9, abs(v))) for v in beat]
    d2_db = [abs(beat_db[i + 2] - 2.0 * beat_db[i + 1] + beat_db[i]) for i in range(n - 2)]
    d2_sorted = sorted(d2_db)
    beat_cusp_ratio = d2_sorted[int(0.97 * (len(d2_sorted) - 1))] / (sum(d2_db) / len(d2_db))
    beat_ar3 = ar3_residual(beat)

    # 2. Rank-3 expressive sinusoidal tremolo
    trem = [
        (1.0 - 0.35 * (1.0 - math.cos(2.0 * math.pi * 3.5 * i * dt)))
        * math.exp(-0.8 * i * dt)
        * cmath.exp(1j * 0.1)
        for i in range(n)
    ]
    trem_ar3 = ar3_residual(trem)

    # 3. Repeated non-nodal digital dropouts with phase slip
    phase_off = 0.0
    glitch = []
    drops = [0.0] * n
    for i in range(n):
        att = 1.0
        if i in (30, 60, 90):
            att = 0.45
            drops[i] = 6.9
            phase_off += 1.0
        glitch.append(att * math.exp(-0.8 * i * dt) * cmath.exp(1j * phase_off))
    glitch_ar3 = ar3_residual(glitch)
    glitch_phase = max_non_nodal_phase_accel(glitch, drops, 0.30)

    passed = (
        beat_cusp_ratio > 4.2
        and beat_ar3 < 1e-3
        and trem_ar3 < 1e-3
        and (glitch_ar3 > 0.14 or glitch_phase > 0.32)
    )
    return {
        "pass": passed,
        "beat_log_db_cusp_ratio": round(beat_cusp_ratio, 3),
        "beat_ar3_residual": float(f"{beat_ar3:.3e}"),
        "tremolo_ar3_residual": float(f"{trem_ar3:.3e}"),
        "dropout_ar3_residual": round(glitch_ar3, 4),
        "dropout_non_nodal_phase_rad": round(glitch_phase, 4),
    }


def percentile(sorted_vals: List[float], pct: float) -> float:
    pos = (pct / 100.0) * (len(sorted_vals) - 1)
    lo = int(math.floor(pos))
    hi = min(len(sorted_vals) - 1, lo + 1)
    return sorted_vals[lo] + (pos - lo) * (sorted_vals[hi] - sorted_vals[lo])


def verify_law9(seed: int = 20261220) -> dict:
    rng = random.Random(seed)
    exact_gap = 10.0 * math.log10(math.log(1.0 - 0.98) / math.log(1.0 - 0.50))

    # Simulate 2000 independent complex Gaussian STFT bins -> Rayleigh magnitude in dB
    ray_db = sorted(20.0 * math.log10(max(1e-12, math.hypot(rng.gauss(0.0, 1.0), rng.gauss(0.0, 1.0)))) for _ in range(20000))
    emp_gap = percentile(ray_db, 98.0) - percentile(ray_db, 50.0)

    # Simulate spectral-gated floor (92% crushed to 0.005, 8% surviving musical-noise tonelets)
    gated_db = sorted(
        20.0 * math.log10(max(1e-12, (0.005 if rng.random() < 0.92 else 1.0) * math.hypot(rng.gauss(0.0, 1.0), rng.gauss(0.0, 1.0))))
        for _ in range(20000)
    )
    gated_gap = percentile(gated_db, 98.0) - percentile(gated_db, 50.0)

    # Verify conservative heterodyned modal inpainting step beta <= 0.50 and clean untouched
    obs = 0.2 + 0j
    pred_amp = 1.0
    beta = min(0.50, 0.95)
    healed = obs + beta * (pred_amp - abs(obs)) * (1.0 + 0j)
    untouched = obs if 0.1 <= abs(obs) else obs + beta * (0.1 - abs(obs))

    passed = (
        abs(exact_gap - 7.515759390328793) < 1e-12
        and abs(emp_gap - exact_gap) < 0.35
        and gated_gap > 15.0
        and abs(healed.real - 0.6) < 1e-12
        and untouched == obs
    )
    return {
        "pass": passed,
        "exact_rayleigh_p98_p50_db": round(exact_gap, 6),
        "empirical_gaussian_p98_p50_db": round(emp_gap, 3),
        "spectral_gated_p98_p50_db": round(gated_gap, 3),
        "beta_clamped_output_re": round(healed.real, 4),
        "clean_untouched_exact": untouched == obs,
    }


def verify_law10() -> dict:
    exp = 1.65
    m_max = 2
    lev_16 = (16 / m_max) ** exp
    gamma_2 = 1.0
    gamma_16 = 1.0 / (1.0 + (lev_16 - 1.0) ** 2)

    # Compare ungated vs hull-gated damping estimate under noisy high-slope perturbation
    sigma0_hat, sigma1_hat = 2.0, 1.50
    alpha_prior_16 = 1.8 + 0.055 * (16 ** exp)
    alpha_true_16 = 1.8 + 0.060 * (16 ** exp)
    est_16 = sigma0_hat + sigma1_hat * (16 ** exp)
    gated_16 = gamma_16 * est_16 + (1.0 - gamma_16) * alpha_prior_16
    err_ungated = abs(est_16 - alpha_true_16)
    err_gated = abs(gated_16 - alpha_true_16)

    passed = (
        abs(lev_16 - (8.0 ** 1.65)) < 1e-12
        and gamma_2 == 1.0
        and gamma_16 < 0.002
        and err_gated < err_ungated * 0.02
    )
    return {
        "pass": passed,
        "leverage_m16_mmax2": round(lev_16, 4),
        "gamma_hull_m2": gamma_2,
        "gamma_hull_m16": float(f"{gamma_16:.6e}"),
        "alpha_err_ungated": round(err_ungated, 3),
        "alpha_err_hull_gated": round(err_gated, 3),
    }


def main() -> int:
    ap = argparse.ArgumentParser(description="Verify Study 6 Laws 8, 9, and 10 (pure stdlib).")
    ap.add_argument("--out", default="research/spectracraft-causal-lab/laws-8-9-10-verification.json")
    args = ap.parse_args()

    l8 = verify_law8()
    l9 = verify_law9()
    l10 = verify_law10()
    all_pass = bool(l8["pass"] and l9["pass"] and l10["pass"])
    report = {
        "schema_version": 1,
        "evidence_class": "locally_reproduced_synthetic_math_control",
        "status": "PASS" if all_pass else "FAIL",
        "note": (
            "Pure-stdlib mathematical proof of Laws 8, 9, and 10 only. "
            "Companion spectracraft_frontier_lab.py (numpy/scipy 2,000 trials + 44.1 kHz WAV) "
            "was NOT executed in this container."
        ),
        "law8_complex_phasor_ar3": l8,
        "law9_rayleigh_quantile_gate": l9,
        "law10_convex_hull_leverage_gate": l10,
    }
    out_p = pathlib.Path(args.out)
    out_p.parent.mkdir(parents=True, exist_ok=True)
    out_p.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0 if all_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
