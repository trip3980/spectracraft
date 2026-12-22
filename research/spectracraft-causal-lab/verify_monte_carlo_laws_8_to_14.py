#!/usr/bin/env python3
"""Deterministic 1,400-trial Monte Carlo operating-curve proof for Track B Laws 8-14.

Pure Python 3 standard library only (zero NumPy/SciPy dependency).
Runs 200 seeded trials per law (7 laws = 1,400 total trials) matching the exact
decision boundaries in `research/spectracraft-causal-lab/src/{frontier,study7}.rs`.
"""

from __future__ import annotations

import argparse
import cmath
import json
import math
import random
import statistics
import time
from pathlib import Path

DEFAULT_OUT_PATH = Path(__file__).resolve().parent / "monte-carlo-laws-8-to-14-verification.json"
SEED = 20261222
TRIALS_PER_LAW = 200

RAYLEIGH_THEORY_DB = 10.0 * math.log10(math.log(1.0 - 0.98) / math.log(1.0 - 0.50))
VISCOELASTIC_EXP = 1.65
LAW11_MIN_LORENTZ_R = 0.78
LAW11_MIN_RESONANCE_PROX = 0.20
LAW11_MIN_TWO_WAY_LOAD_SHIFT = 0.18
LAW11_MIN_SHIMMER_ENERGY = 5.0e-4
LAW11_MAX_FREQ_REL_STD = 0.015
LAW12_BROADBAND_NOTCH_DB = 8.5
LAW12_THERMO_SAFETY_FACTOR = 3.2
LAW14_MAX_PHASE_ROUGHNESS = 0.06


def wrap_angle(angle: float) -> float:
    x = (angle + math.pi) % (2.0 * math.pi)
    if x < 0.0:
        x += 2.0 * math.pi
    return x - math.pi


def solve_3x3_complex(a: list[list[complex]], b: list[complex]) -> list[complex] | None:
    mat = [row[:] for row in a]
    rhs = b[:]
    for col in range(3):
        piv_row = max(range(col, 3), key=lambda r: abs(mat[r][col]) ** 2)
        if abs(mat[piv_row][col]) ** 2 <= 1.0e-30:
            return None
        if piv_row != col:
            mat[col], mat[piv_row] = mat[piv_row], mat[col]
            rhs[col], rhs[piv_row] = rhs[piv_row], rhs[col]
        piv = mat[col][col]
        for r in range(col + 1, 3):
            fac = mat[r][col] / piv
            mat[r][col] = 0j
            for k in range(col + 1, 3):
                mat[r][k] -= fac * mat[col][k]
            rhs[r] -= fac * rhs[col]
    x = [0j, 0j, 0j]
    for r in (2, 1, 0):
        s = rhs[r] - sum(mat[r][k] * x[k] for k in range(r + 1, 3))
        x[r] = s / mat[r][r]
    return x


def ar3_residual(z: list[complex]) -> float:
    n_rows = len(z) - 3
    xhx = [[0j, 0j, 0j], [0j, 0j, 0j], [0j, 0j, 0j]]
    xhy = [0j, 0j, 0j]
    y_norm_sq = 0.0
    for t in range(n_rows):
        row = (z[t + 2], z[t + 1], z[t])
        y = z[t + 3]
        y_norm_sq += y.real * y.real + y.imag * y.imag
        for i in range(3):
            ci = row[i].conjugate()
            xhy[i] += ci * y
            for j in range(3):
                xhx[i][j] += ci * row[j]
    if y_norm_sq <= 1.0e-24:
        return 0.0
    ridge = 1.0e-12 * max(y_norm_sq / n_rows, 1.0e-18)
    for i in range(3):
        xhx[i][i] += ridge
    coef = solve_3x3_complex(xhx, xhy)
    if coef is None:
        return 0.0
    err_sq = 0.0
    for t in range(n_rows):
        pred = coef[0] * z[t + 2] + coef[1] * z[t + 1] + coef[2] * z[t]
        d = z[t + 3] - pred
        err_sq += d.real * d.real + d.imag * d.imag
    return math.sqrt(err_sq / y_norm_sq)


def max_non_nodal_phase_accel(z: list[complex], min_amp_ratio: float = 0.30) -> float:
    n = len(z)
    half_win = 12
    max_acc = 0.0
    for t in range(1, n - 1):
        lo = max(0, t - half_win)
        hi = min(n, t + half_win + 1)
        peak = max(abs(z[k]) for k in range(lo, hi))
        if peak <= 1.0e-12 or abs(z[t]) / peak < min_amp_ratio:
            continue
        d0 = cmath.phase(z[t] * z[t - 1].conjugate())
        d1 = cmath.phase(z[t + 1] * z[t].conjugate())
        acc = abs(wrap_angle(d1 - d0))
        if acc > max_acc:
            max_acc = acc
    return max_acc


def run_law8(rng: random.Random) -> dict:
    n = 160
    dt = 0.005
    fp = 0
    tp = 0
    half = TRIALS_PER_LAW // 2
    for _ in range(half):
        alpha = rng.uniform(0.4, 1.6)
        omega = rng.uniform(-12.0, 12.0)
        beat_hz = rng.uniform(2.0, 7.0)
        depth = rng.uniform(0.15, 0.75)
        phi2 = rng.uniform(0.0, 2.0 * math.pi)
        noise = rng.uniform(0.002, 0.015)
        z = []
        for t in range(n):
            s = t * dt
            env = math.exp(-alpha * s)
            base = cmath.exp(1j * omega * s) + depth * cmath.exp(
                1j * (omega + 2.0 * math.pi * beat_hz) * s + 1j * phi2
            )
            z.append(env * base + complex(rng.gauss(0.0, noise), rng.gauss(0.0, noise)))
        if ar3_residual(z) > 0.14 or max_non_nodal_phase_accel(z) > 0.32:
            fp += 1

    for _ in range(half):
        alpha = rng.uniform(0.4, 1.6)
        omega = rng.uniform(-8.0, 8.0)
        drop_scale = rng.uniform(0.40, 0.70)
        phase_jump = rng.uniform(0.8, 2.4)
        period = rng.randint(24, 40)
        noise = rng.uniform(0.002, 0.010)
        z = []
        for t in range(n):
            s = t * dt
            val = math.exp(-alpha * s) * cmath.exp(1j * omega * s)
            if (t % period) in (10, 11, 12):
                val *= drop_scale * cmath.exp(1j * phase_jump)
            z.append(val + complex(rng.gauss(0.0, noise), rng.gauss(0.0, noise)))
        if ar3_residual(z) > 0.14 or max_non_nodal_phase_accel(z) > 0.32:
            tp += 1

    fpr = fp / half
    tpr = tp / half
    return {
        "trials": TRIALS_PER_LAW,
        "physical_false_alarm_rate": round(fpr, 4),
        "dropout_detection_rate": round(tpr, 4),
        "passed": fpr <= 0.05 and tpr >= 0.95,
    }


def sorted_pct(vals: list[float], pct: float) -> float:
    pos = (pct / 100.0) * (len(vals) - 1)
    lo = int(math.floor(pos))
    hi = min(lo + 1, len(vals) - 1)
    frac = pos - lo
    return vals[lo] + frac * (vals[hi] - vals[lo])


def rayleigh_spread_db(vals: list[float]) -> float:
    finite = sorted(v for v in vals if math.isfinite(v))
    if not finite:
        return RAYLEIGH_THEORY_DB
    return sorted_pct(finite, 98.0) - sorted_pct(finite, 50.0)


def run_law9(rng: random.Random) -> dict:
    half = TRIALS_PER_LAW // 2
    clean_spreads = []
    eroded_detected = 0
    clean_fp = 0
    nan_lockout_bypasses = 0
    for i in range(half):
        bins = []
        for _ in range(512):
            re = rng.gauss(0.0, 1.0)
            im = rng.gauss(0.0, 1.0)
            bins.append(10.0 * math.log10(max(re * re + im * im, 1.0e-12)))
        if i % 2 == 0:
            bins[rng.randrange(512)] = float("nan")
        sp = rayleigh_spread_db(bins)
        clean_spreads.append(sp)
        if sp > 15.0:
            clean_fp += 1

    for i in range(half):
        bins = []
        for _ in range(512):
            re = rng.gauss(0.0, 1.0)
            im = rng.gauss(0.0, 1.0)
            bins.append(10.0 * math.log10(max(re * re + im * im, 1.0e-12)))
        frac = rng.uniform(0.56, 0.84)
        cut_db = rng.uniform(20.0, 36.0)
        n_cut = int(512 * frac)
        for k in range(n_cut):
            bins[k] -= cut_db
        sp_clean = rayleigh_spread_db(bins)
        inject_nan = i % 2 == 0
        if inject_nan:
            bins[511] = float("nan")
            sp = rayleigh_spread_db(bins)
            if (sp_clean > 15.0) != (sp > 15.0):
                nan_lockout_bypasses += 1
        else:
            sp = sp_clean
        if sp > 15.0:
            eroded_detected += 1

    mean_sp = statistics.fmean(clean_spreads)
    std_sp = statistics.pstdev(clean_spreads)
    fpr = clean_fp / half
    tpr = eroded_detected / half
    return {
        "trials": TRIALS_PER_LAW,
        "stationary_mean_db": round(mean_sp, 4),
        "stationary_std_db": round(std_sp, 4),
        "theoretical_rayleigh_db": round(RAYLEIGH_THEORY_DB, 4),
        "false_nr_alarm_rate": round(fpr, 4),
        "nr_erosion_detection_rate": round(tpr, 4),
        "nan_lockout_bypasses": nan_lockout_bypasses,
        "passed": (
            7.0 <= mean_sp <= 8.1
            and fpr <= 0.02
            and tpr >= 0.98
            and nan_lockout_bypasses == 0
        ),
    }


def run_law10(rng: random.Random) -> dict:
    ungated_errs = []
    gated_errs = []
    for _ in range(TRIALS_PER_LAW):
        sigma0 = rng.uniform(0.25, 0.65)
        sigma1 = rng.uniform(0.015, 0.055)
        m_max = rng.randint(4, 7)
        noise_std = rng.uniform(0.04, 0.14)
        xs = [float(m) ** VISCOELASTIC_EXP for m in range(1, m_max + 1)]
        ys = [sigma0 + sigma1 * x + rng.gauss(0.0, noise_std) for x in xs]
        mx = statistics.fmean(xs)
        my = statistics.fmean(ys)
        denom = sum((x - mx) ** 2 for x in xs)
        s1_hat = sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / max(denom, 1.0e-12)
        s0_hat = my - s1_hat * mx
        prior_bias = rng.uniform(0.90, 1.10)
        for m in (10, 11, 12):
            true_a = sigma0 + sigma1 * (m ** VISCOELASTIC_EXP)
            prior_a = true_a * prior_bias
            est_raw = s0_hat + s1_hat * (m ** VISCOELASTIC_EXP)
            lev = (m / m_max) ** VISCOELASTIC_EXP
            gamma = 1.0 / (1.0 + (lev - 1.0) ** 2)
            est_gated = gamma * est_raw + (1.0 - gamma) * prior_a
            ungated_errs.append(abs(est_raw - true_a))
            gated_errs.append(abs(est_gated - true_a))

    mae_raw = statistics.fmean(ungated_errs)
    mae_gated = statistics.fmean(gated_errs)
    reduction = (mae_raw - mae_gated) / max(mae_raw, 1.0e-12)
    return {
        "trials": TRIALS_PER_LAW,
        "ungated_mae": round(mae_raw, 4),
        "hull_gated_mae": round(mae_gated, 4),
        "relative_error_reduction": round(reduction, 4),
        "passed": reduction >= 0.30,
    }


def pearson_corr(xs: list[float], ys: list[float]) -> float:
    pairs = [(x, y) for x, y in zip(xs, ys) if math.isfinite(x) and math.isfinite(y)]
    if len(pairs) < 2:
        return 0.0
    mx = statistics.fmean(x for x, _ in pairs)
    my = statistics.fmean(y for _, y in pairs)
    num = sum((x - mx) * (y - my) for x, y in pairs)
    den = math.sqrt(sum((x - mx) ** 2 for x, _ in pairs) * sum((y - my) ** 2 for _, y in pairs))
    return 0.0 if den <= 1.0e-12 else num / den


def classify_tomo(
    max_e: float,
    freqs: list[float],
    obs: list[float],
    lor: list[float],
    excess: list[float],
    prox: list[float],
) -> str:
    if max_e < LAW11_MIN_SHIMMER_ENERGY:
        return "Clean"
    valid_f = [f for f in freqs if math.isfinite(f) and f > 0.0]
    if len(valid_f) < 3:
        return "InsufficientContext"
    med_f = statistics.median(valid_f)
    mean_f = statistics.fmean(valid_f)
    rel_std = statistics.pstdev(valid_f) / max(mean_f, 1.0e-9)
    if med_f <= 0.0 or rel_std > LAW11_MAX_FREQ_REL_STD:
        return "ArtificialShimmerDetected"
    if pearson_corr(obs, lor) < LAW11_MIN_LORENTZ_R:
        return "ArtificialShimmerDetected"
    valid_load = [
        (d, p) for d, p in zip(excess, prox) if math.isfinite(d) and math.isfinite(p)
    ]
    if len(valid_load) < 2:
        return "InsufficientContext"
    prox_vals = [d for d, p in valid_load if p >= LAW11_MIN_RESONANCE_PROX]
    if prox_vals and statistics.median(prox_vals) >= LAW11_MIN_TWO_WAY_LOAD_SHIFT:
        return "TwoWayMechanicalBodyConfirmed"
    return "ConsistentOneWayResonator"


def run_law11(rng: random.Random) -> dict:
    correct = 0
    two_way_as_shimmer = 0
    per_class = TRIALS_PER_LAW // 4
    n = 10
    for idx in range(TRIALS_PER_LAW):
        bucket = idx // per_class
        if bucket == 0:
            truth = "Clean"
            max_e = rng.uniform(0.0, 2.0e-4)
            freqs = [220.0 + rng.gauss(0.0, 0.5) for _ in range(n)]
            lor = [rng.uniform(0.1, 0.9) for _ in range(n)]
            obs = lor[:]
            excess = [0.0] * n
            prox = [0.3] * n
        elif bucket == 1:
            truth = "TwoWayMechanicalBodyConfirmed"
            max_e = rng.uniform(0.05, 0.25)
            freqs = [195.0 + rng.gauss(0.0, 0.8) for _ in range(n)]
            lor = [rng.uniform(0.1, 0.95) for _ in range(n)]
            obs = [max(0.0, x + rng.gauss(0.0, 0.04)) for x in lor]
            excess = [rng.uniform(0.24, 0.45) for _ in range(n)]
            prox = [rng.uniform(0.25, 0.90) for _ in range(n)]
        elif bucket == 2:
            truth = "ConsistentOneWayResonator"
            max_e = rng.uniform(0.05, 0.25)
            freqs = [210.0 + rng.gauss(0.0, 0.8) for _ in range(n)]
            lor = [rng.uniform(0.1, 0.95) for _ in range(n)]
            obs = [max(0.0, x + rng.gauss(0.0, 0.04)) for x in lor]
            excess = [rng.uniform(0.0, 0.06) for _ in range(n)]
            prox = [rng.uniform(0.25, 0.90) for _ in range(n)]
        else:
            truth = "ArtificialShimmerDetected"
            max_e = rng.uniform(0.08, 0.30)
            if idx % 2 == 0:
                freqs = [rng.uniform(160.0, 900.0) for _ in range(n)]
                lor = [rng.uniform(0.1, 0.95) for _ in range(n)]
                obs = [rng.uniform(0.1, 0.95) for _ in range(n)]
            else:
                freqs = [220.0 + rng.gauss(0.0, 0.8) for _ in range(n)]
                lor = [0.95, 0.15, 0.90, 0.20, 0.85, 0.10, 0.88, 0.18, 0.92, 0.12]
                obs = [0.20, 0.85, 0.25, 0.80, 0.15, 0.90, 0.30, 0.78, 0.18, 0.86]
            excess = [rng.uniform(0.0, 0.03) for _ in range(n)]
            prox = [rng.uniform(0.25, 0.80) for _ in range(n)]
        if idx % 5 == 0 and truth != "Clean":
            obs[0] = float("nan")
        pred = classify_tomo(max_e, freqs, obs, lor, excess, prox)
        if pred == truth:
            correct += 1
        if truth == "TwoWayMechanicalBodyConfirmed" and pred == "ArtificialShimmerDetected":
            two_way_as_shimmer += 1

    acc = correct / TRIALS_PER_LAW
    return {
        "trials": TRIALS_PER_LAW,
        "macro_accuracy": round(acc, 4),
        "two_way_misclassified_as_shimmer": two_way_as_shimmer,
        "passed": acc >= 0.96 and two_way_as_shimmer == 0,
    }


def detect_room_dropout(broadband_db: list[float], hop_dt_s: float, rt60_s: float) -> bool:
    bound = (60.0 / rt60_s) * LAW12_THERMO_SAFETY_FACTOR
    max_allowed_step = bound * hop_dt_s
    for i in range(1, len(broadband_db) - 1):
        drop = broadband_db[i - 1] - broadband_db[i]
        if drop >= LAW12_BROADBAND_NOTCH_DB and drop > max_allowed_step:
            return True
    return False


def run_law12(rng: random.Random) -> dict:
    half = TRIALS_PER_LAW // 2
    hop = 0.02
    fp = 0
    tp = 0
    for _ in range(half):
        rt60 = rng.uniform(0.20, 1.20)
        slope = -60.0 / rt60
        vib_amp = rng.uniform(1.0, 3.8)
        vib_hz = rng.uniform(3.5, 6.0)
        sig = [
            slope * (t * hop) + vib_amp * math.sin(2.0 * math.pi * vib_hz * t * hop)
            for t in range(40)
        ]
        if detect_room_dropout(sig, hop, rt60):
            fp += 1
    for _ in range(half):
        rt60 = rng.uniform(0.20, 1.20)
        slope = -60.0 / rt60
        sig = [slope * (t * hop) for t in range(40)]
        cut_t = rng.randint(10, 28)
        notch = rng.uniform(12.0, 24.0)
        sig[cut_t] -= notch
        sig[cut_t + 1] -= notch * 0.7
        if detect_room_dropout(sig, hop, rt60):
            tp += 1
    fpr = fp / half
    tpr = tp / half
    return {
        "trials": TRIALS_PER_LAW,
        "false_alarm_rate": round(fpr, 4),
        "dropout_detection_rate": round(tpr, 4),
        "passed": fpr <= 0.02 and tpr >= 0.98,
    }


def run_law13(rng: random.Random) -> dict:
    complex_errs = []
    power_errs = []
    for _ in range(TRIALS_PER_LAW):
        a1 = rng.uniform(0.35, 1.20)
        a2 = rng.uniform(0.45, 1.20)
        p1 = rng.uniform(0.0, 2.0 * math.pi)
        p2 = rng.uniform(0.0, 2.0 * math.pi)
        z1 = a1 * cmath.exp(1j * p1)
        z2 = a2 * cmath.exp(1j * p2)
        z_mix = z1 + z2
        jit = rng.uniform(0.005, 0.025)
        z1_pred = z1 * (1.0 + rng.gauss(0.0, jit)) * cmath.exp(1j * rng.gauss(0.0, jit))
        c_err = abs((z_mix - z1_pred) - z2) / max(abs(z2), 1.0e-12)
        mag_est = math.sqrt(max(abs(z_mix) ** 2 - abs(z1_pred) ** 2, 0.0))
        p_err = abs(mag_est - abs(z2)) / max(abs(z2), 1.0e-12)
        complex_errs.append(c_err)
        power_errs.append(p_err)

    med_c = statistics.median(complex_errs)
    med_p = statistics.median(power_errs)
    ratio = med_p / max(med_c, 1.0e-12)
    return {
        "trials": TRIALS_PER_LAW,
        "median_complex_rel_error": round(med_c, 5),
        "median_power_rel_error": round(med_p, 5),
        "improvement_factor": round(ratio, 2),
        "passed": med_c < 0.05 and ratio >= 5.0,
    }


def centered_dtft(frame: list[float], win: list[float], fs: float, freq_hz: float) -> complex:
    half = (len(frame) - 1) * 0.5
    ang_step = -2.0 * math.pi * freq_hz / fs
    re = 0.0
    im = 0.0
    for i, (s, w) in enumerate(zip(frame, win)):
        ang = ang_step * (i - half)
        sw = s * w
        re += sw * math.cos(ang)
        im += sw * math.sin(ang)
    return complex(re, im)


def rel_unit_phasor(zm: complex, z1: complex, m: int) -> complex:
    a1 = abs(z1)
    if a1 <= 1.0e-12:
        return 0j
    u1 = z1 / a1
    q = zm / (u1 ** m)
    aq = abs(q)
    return 0j if aq <= 1.0e-12 else q / aq


def roughness(us: list[complex]) -> float:
    if len(us) < 3:
        return 0.0
    d1 = [us[i] * us[i - 1].conjugate() for i in range(1, len(us))]
    d2 = [d1[i] * d1[i - 1].conjugate() for i in range(1, len(d1))]
    return 1.0 - statistics.fmean(z.real for z in d2)


def run_law14(rng: random.Random) -> dict:
    fs = 16000.0
    win_len = 512
    hop = 128
    n_frames = 12
    win = [0.5 - 0.5 * math.cos(2.0 * math.pi * i / (win_len - 1)) for i in range(win_len)]
    w_sum = sum(win)
    win = [w / w_sum for w in win]
    centers = [win_len // 2 + hop * k for k in range(n_frames)]
    half = TRIALS_PER_LAW // 2
    fp = 0
    tp = 0
    for idx in range(TRIALS_PER_LAW):
        is_smear = idx >= half
        f0 = rng.uniform(180.0, 310.0)
        vib_cents = rng.uniform(8.0, 26.0)
        vib_hz = rng.uniform(4.5, 6.2)
        drive = rng.uniform(2.0, 3.6)
        bias = rng.uniform(0.16, 0.30)
        phase_jit = [rng.uniform(-0.8, 0.8) for _ in range(5)]
        per_harm: dict[int, list[complex]] = {m: [] for m in (2, 3, 4, 5)}
        for ci, c in enumerate(centers):
            start = c - win_len // 2
            frame = []
            for i in range(win_len):
                t = (start + i) / fs
                inst_phi = (
                    2.0 * math.pi * f0 * t
                    + (f0 * (2.0 ** (vib_cents / 1200.0) - 1.0) / vib_hz)
                    * math.sin(2.0 * math.pi * vib_hz * t)
                )
                if not is_smear:
                    frame.append(math.tanh(drive * (math.sin(inst_phi) + bias)))
                else:
                    s = math.sin(inst_phi)
                    for m in (2, 3, 4, 5):
                        drift = rng.uniform(-1.1, 1.1)
                        s += (0.40 / m) * math.sin(m * inst_phi + phase_jit[m - 1] + drift * ci)
                    frame.append(s)
            z1 = centered_dtft(frame, win, fs, f0)
            for m in (2, 3, 4, 5):
                zm = centered_dtft(frame, win, fs, m * f0)
                per_harm[m].append(rel_unit_phasor(zm, z1, m))
        r_vals = [roughness(per_harm[m]) for m in (2, 3, 4, 5)]
        flagged = statistics.fmean(r_vals) > LAW14_MAX_PHASE_ROUGHNESS
        if not is_smear and flagged:
            fp += 1
        elif is_smear and flagged:
            tp += 1

    fpr = fp / half
    tpr = tp / half
    return {
        "trials": TRIALS_PER_LAW,
        "overdrive_false_smear_rate": round(fpr, 4),
        "neural_smear_detection_rate": round(tpr, 4),
        "passed": fpr <= 0.05 and tpr >= 0.95,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description="1,400-trial Monte Carlo proof for Laws 8-14")
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT_PATH)
    args = parser.parse_args()

    t0 = time.perf_counter()
    rng = random.Random(SEED)
    results = {
        "law8_complex_ar3_phasor": run_law8(rng),
        "law9_rayleigh_nr_lockout_and_nan": run_law9(rng),
        "law10_convex_hull_leverage_gate": run_law10(rng),
        "law11_multinote_body_tomography": run_law11(rng),
        "law12_room_rt60_thermodynamic_gate": run_law12(rng),
        "law13_polyphonic_complex_subtraction": run_law13(rng),
        "law14_centered_dtft_phase_smear": run_law14(rng),
    }
    elapsed_s = round(time.perf_counter() - t0, 3)
    all_passed = all(section["passed"] for section in results.values())
    report = {
        "suite": "track_b_monte_carlo_laws_8_to_14",
        "seed": SEED,
        "trials_per_law": TRIALS_PER_LAW,
        "total_trials": TRIALS_PER_LAW * len(results),
        "elapsed_seconds": elapsed_s,
        "status": "PASS" if all_passed else "FAIL",
        "results": results,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))
    if not all_passed:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
