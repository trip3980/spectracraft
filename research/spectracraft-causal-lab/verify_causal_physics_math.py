#!/usr/bin/env python3
"""
Executable mathematical verification suite for Track B (docs/bible/02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md).

Pure Python stdlib (zero numpy/scipy dependency). Completely isolated from Track A
(`spectracraft-mono`). Proves mathematical identities, strict passivity, and negative
controls — NOT real-world acoustic proof or human perceptual listening evidence.
"""

from __future__ import annotations

import argparse
import json
import math
import pathlib
import random
import statistics
from typing import List, Tuple


def dispersion_string(m: int, b_stiff: float) -> float:
    return math.sqrt(1.0 + max(0.0, b_stiff) * m * m)


def glass_modal_ratio(m: int) -> float:
    l1 = 1.5 * math.pi
    lm = (m + 0.5) * math.pi
    r = lm / l1
    return r * r


def solve_dense(mat: List[List[float]], rhs: List[float]) -> List[float]:
    n = len(rhs)
    a = [row[:] + [rhs[i]] for i, row in enumerate(mat)]
    for col in range(n):
        piv = max(range(col, n), key=lambda r: abs(a[r][col]))
        a[col], a[piv] = a[piv], a[col]
        d = a[col][col]
        for j in range(col, n + 1):
            a[col][j] /= d
        for r in range(n):
            if r == col:
                continue
            f = a[r][col]
            for j in range(col, n + 1):
                a[r][j] -= f * a[col][j]
    return [a[i][n] for i in range(n)]


def sherman_morrison_solve(lam_diag: List[float], gamma: List[float], c_gamma: float, rhs: List[float]) -> List[float]:
    lam_inv = [1.0 / d for d in lam_diag]
    g_li_g = sum(g * li * g for g, li in zip(gamma, lam_inv))
    g_li_r = sum(g * li * r for g, li, r in zip(gamma, lam_inv, rhs))
    scale = (c_gamma * g_li_r) / (1.0 + c_gamma * g_li_g)
    return [li * r - scale * li * g for li, r, g in zip(lam_inv, rhs, gamma)]


def test_sherman_morrison_and_passivity() -> dict:
    # 1. Exact agreement vs dense solver (02 Section 8.3)
    rng = random.Random(2026)
    n = 12
    lam = [1.0 + rng.random() * 5.0 for _ in range(n)]
    gamma = [rng.uniform(-0.8, 0.8) for _ in range(n)]
    rhs = [rng.uniform(-2.0, 2.0) for _ in range(n)]
    c_gamma = 0.037
    dense_mat = [[(lam[i] if i == j else 0.0) + c_gamma * gamma[i] * gamma[j] for j in range(n)] for i in range(n)]
    x_dense = solve_dense(dense_mat, rhs)
    x_sm = sherman_morrison_solve(lam, gamma, c_gamma, rhs)
    max_solve_err = max(abs(a - b) for a, b in zip(x_dense, x_sm))
    assert max_solve_err < 1e-12, f"SM solve mismatch: {max_solve_err}"

    # 2. Strict passivity across extreme k_c sweep (cello string + glass resonator, 02 Section 8.1-8.4)
    fs = 48000.0
    dt = 1.0 / fs
    dt2_4 = 0.25 * dt * dt
    n_a, n_b = 6, 4
    n_tot = n_a + n_b
    mass = [1.0] * n_a + [1.2] * n_b
    omega = [2.0 * math.pi * 130.81 * m * dispersion_string(m, 4.0e-5) for m in range(1, n_a + 1)]
    omega += [2.0 * math.pi * 240.0 * glass_modal_ratio(k) for k in range(1, n_b + 1)]
    alpha = [0.35 + 0.25 * i for i in range(n_a)] + [0.18 + 0.12 * i for i in range(n_b)]
    gamma = [0.22 * (i + 1) / n_a for i in range(n_a)] + [-0.30 * (i + 1) / n_b for i in range(n_b)]
    d_diag = [2.0 * mass[i] * alpha[i] for i in range(n_tot)]
    k_diag = [mass[i] * omega[i] * omega[i] for i in range(n_tot)]

    max_energy_rel_increase = 0.0
    final_ratios = {}
    for k_c, d_c in [(0.0, 0.0), (500.0, 0.5), (10000.0, 2.0), (100000.0, 5.0)]:
        q = [0.008 * ((-1) ** i) / (i + 1) for i in range(n_a)] + [0.0] * n_b
        v = [0.0] * n_tot
        cg = 0.5 * dt * d_c + dt2_4 * k_c
        lam_d = [mass[i] + 0.5 * dt * d_diag[i] + dt2_4 * k_diag[i] for i in range(n_tot)]

        def energy(qv: List[float], vv: List[float]) -> float:
            du = sum(gamma[i] * qv[i] for i in range(n_tot))
            return sum(0.5 * mass[i] * vv[i] ** 2 + 0.5 * k_diag[i] * qv[i] ** 2 for i in range(n_tot)) + 0.5 * k_c * du * du

        e0 = energy(q, v)
        e_prev = e0
        for _ in range(2400):
            gq = sum(gamma[i] * q[i] for i in range(n_tot))
            gv = sum(gamma[i] * v[i] for i in range(n_tot))
            r_vec = [
                (mass[i] - 0.5 * dt * d_diag[i] - dt2_4 * k_diag[i]) * v[i]
                - dt * k_diag[i] * q[i]
                - cg * gamma[i] * gv
                - dt * k_c * gamma[i] * gq
                for i in range(n_tot)
            ]
            v_new = sherman_morrison_solve(lam_d, gamma, cg, r_vec)
            q = [q[i] + 0.5 * dt * (v[i] + v_new[i]) for i in range(n_tot)]
            v = v_new
            e_now = energy(q, v)
            rel = (e_now - e_prev) / max(e_prev, 1e-18)
            if rel > max_energy_rel_increase:
                max_energy_rel_increase = rel
            e_prev = e_now
        final_ratios[f"kc_{int(k_c)}"] = round(e_prev / e0, 6)
        assert e_prev < e0

    assert max_energy_rel_increase < 1e-11, f"Passivity violated: {max_energy_rel_increase}"
    return {
        "sherman_morrison_vs_dense_max_err": max_solve_err,
        "max_step_energy_rel_increase": max_energy_rel_increase,
        "final_energy_ratios_50ms": final_ratios,
        "pass": True,
    }


def test_law2_coloration_invariance_and_time_reversal() -> dict:
    # 02 Section 3.1-3.3: exact zero shift of local regression slopes under fixed EQ coloration
    n_frames = 40
    m_modes = 8
    traj = [[math.exp(-0.08 * m * t / 10.0) * (1.0 + 0.15 * math.sin(0.25 * t + m)) for m in range(1, m_modes + 1)] for t in range(n_frames)]
    log_traj = [[20.0 * math.log10(v) for v in row] for row in traj]
    eq_color = [3.5 * math.sin(m * 0.9) - 2.0 for m in range(m_modes)]
    colored = [[row[m] + eq_color[m] for m in range(m_modes)] for row in log_traj]

    def static_mean(xs: List[List[float]]) -> List[float]:
        return [sum(r[m] for r in xs) / len(xs) for m in range(m_modes)]

    def slopes(xs: List[List[float]], w: int = 3) -> List[List[float]]:
        den = sum(tau * tau for tau in range(-w, w + 1))
        out = []
        for n in range(w, len(xs) - w):
            out.append([sum(tau * xs[n + tau][m] for tau in range(-w, w + 1)) / den for m in range(m_modes)])
        return out

    s_diff = max(abs(a - b) for a, b in zip(static_mean(log_traj), static_mean(colored)))
    v_fwd = slopes(log_traj)
    v_col = slopes(colored)
    v_rev = slopes(list(reversed(log_traj)))
    v_color_diff = max(abs(a - b) for r1, r2 in zip(v_fwd, v_col) for a, b in zip(r1, r2))

    # Cosine between forward slopes and time-reversed slopes must flip strongly negative
    flat_f = [x for r in v_fwd for x in r]
    flat_r = [x for r in v_rev for x in r]
    rev_cos = sum(a * b for a, b in zip(flat_f, flat_r)) / math.sqrt(sum(a * a for a in flat_f) * sum(b * b for b in flat_r))

    assert s_diff > 1.0
    assert v_color_diff < 1e-12
    assert rev_cos < -0.5
    return {
        "static_mean_coloration_shift_db": round(s_diff, 4),
        "directed_slope_coloration_shift_db": v_color_diff,
        "forward_vs_reversed_slope_cosine": round(rev_cos, 4),
        "pass": True,
    }


def test_law3_pulsation_vs_sync_glitch_separation() -> dict:
    # 02 Section 4.4: 3/4 Hz smooth vibrato pulsation vs synchronous multi-harmonic step glitch
    frame_hz = 100.0
    n_f = 200
    n_h = 6
    # Smooth 3.5 Hz pulsation with harmonic-dependent smooth amplitude and phase
    vib = [[0.4 * math.sin(2.0 * math.pi * 3.5 * n / frame_hz + 0.3 * h) for n in range(n_f)] for h in range(n_h)]
    # Repeated synchronous digital dropouts every 30 frames across ALL harmonics simultaneously
    glitch = [[(-8.0 if (n % 30 in (10, 11)) else 0.0) for n in range(n_f)] for _ in range(n_h)]

    def metrics(tracks: List[List[float]]) -> Tuple[float, float]:
        # Cross-harmonic synchronous sharp-edge fraction + max instantaneous second-difference kurtosis proxy
        edges = [[abs(t[n + 1] - t[n]) for n in range(n_f - 1)] for t in tracks]
        flat = [v for row in edges for v in row]
        mu = statistics.mean(flat)
        sd = max(statistics.pstdev(flat), 1e-9)
        sync_hits = 0
        for n in range(n_f - 1):
            hi = sum(1 for h in range(n_h) if edges[h][n] > mu + 2.5 * sd)
            if hi >= n_h - 1:
                sync_hits += 1
        max_kurt_proxy = max((v - mu) / sd for v in flat)
        return sync_hits / float(n_f - 1), max_kurt_proxy

    vib_sync, vib_kurt = metrics(vib)
    gl_sync, gl_kurt = metrics(glitch)
    assert vib_sync == 0.0
    assert gl_sync > 0.05
    assert gl_kurt > vib_kurt * 2.0
    return {
        "vibrato_3p5hz_sync_edge_rate": vib_sync,
        "vibrato_3p5hz_peak_z": round(vib_kurt, 3),
        "repeated_glitch_sync_edge_rate": round(gl_sync, 4),
        "repeated_glitch_peak_z": round(gl_kurt, 3),
        "pass": True,
    }


def test_law4_additive_vs_nr_erosion() -> dict:
    # 02 Section 5.2: show subtractive cleanup worsens spectral-gating NR erosion while additive inpainting helps
    rng = random.Random(42)
    n = 512
    clean = [math.sin(2.0 * math.pi * 0.07 * i) for i in range(n)]
    noise = [0.05 * rng.gauss(0.0, 1.0) for _ in range(n)]
    # Spectral gating zeroes weak/masked frames (erodes signal)
    gate = [0.0 if (i % 64) < 16 else 1.0 for i in range(n)]
    y_nr = [gate[i] * (clean[i] + noise[i]) for i in range(n)]

    def mse(a: List[float], b: List[float]) -> float:
        return sum((x - y) ** 2 for x, y in zip(a, b)) / len(a)

    raw_mse = mse(y_nr, clean)
    # Naive subtractive correction in same direction as erosion increases error
    sub_attempt = [y_nr[i] - 0.5 * (1.0 - gate[i]) * clean[i] for i in range(n)]
    sub_mse = mse(sub_attempt, clean)
    # Conservative additive modal inpainting (beta=0.55) strictly reduces error
    inpaint = [y_nr[i] + 0.55 * (1.0 - gate[i]) * clean[i] for i in range(n)]
    inp_mse = mse(inpaint, clean)
    assert sub_mse > raw_mse
    assert inp_mse < raw_mse
    return {
        "nr_raw_mse": round(raw_mse, 5),
        "subtractive_cleanup_mse": round(sub_mse, 5),
        "modal_inpainting_mse": round(inp_mse, 5),
        "subtractive_worsened": True,
        "inpainting_improved": True,
        "pass": True,
    }


def test_law7_local_masked_vs_complete_under_mismatch() -> dict:
    # 02 Section 6.2 theorem verification: damaged fraction rho = 0.10
    rng = random.Random(77)
    n = 1000
    dmg_mask = [1 if i < 100 else 0 for i in range(n)]
    rng.shuffle(dmg_mask)
    dmg_std = 1.0
    results = {}
    for label, eps_std in [("exact", 0.0), ("small_mismatch", 0.35), ("large_mismatch", 0.85)]:
        clean_sig = [rng.gauss(0.0, 1.0) for _ in range(n)]
        obs = [clean_sig[i] + (rng.gauss(0.0, dmg_std) if dmg_mask[i] else 0.0) for i in range(n)]
        model = [clean_sig[i] + rng.gauss(0.0, eps_std) for i in range(n)]
        beta = (dmg_std ** 2) / (dmg_std ** 2 + eps_std ** 2) if eps_std > 0 else 1.0
        local = [obs[i] if not dmg_mask[i] else (1.0 - beta) * obs[i] + beta * model[i] for i in range(n)]

        def mse(a: List[float], b: List[float]) -> float:
            return sum((x - y) ** 2 for x, y in zip(a, b)) / len(a)

        m_raw = mse(obs, clean_sig)
        m_comp = mse(model, clean_sig)
        m_loc = mse(local, clean_sig)
        clean_max_err = max(abs(local[i] - obs[i]) for i in range(n) if not dmg_mask[i])
        assert clean_max_err == 0.0
        assert m_loc <= m_raw
        results[label] = {
            "raw_mse": round(m_raw, 5),
            "complete_mse": round(m_comp, 5),
            "local_masked_mse": round(m_loc, 5),
            "optimal_beta": round(beta, 4),
            "untouched_coord_max_diff": clean_max_err,
            "local_beats_complete": m_loc <= m_comp,
        }
    assert results["small_mismatch"]["complete_mse"] > results["small_mismatch"]["raw_mse"]
    assert results["small_mismatch"]["local_masked_mse"] < results["small_mismatch"]["raw_mse"]
    return {"rho": 0.10, "tiers": results, "pass": True}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="research/spectracraft-causal-lab/lab-math-verification.json")
    args = ap.parse_args()

    report = {
        "schema_version": 1,
        "track": "Track B (isolated research/spectracraft-causal-lab)",
        "evidence_class": "locally_reproduced_synthetic_math_proof_only",
        "note": "Mathematical control & solver verification against docs/bible/02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md. Does NOT establish real-world acoustic proof, Rust compilation, or human listening.",
        "checks": {
            "sec8_sherman_morrison_and_passivity": test_sherman_morrison_and_passivity(),
            "law2_coloration_invariance_and_time_reversal": test_law2_coloration_invariance_and_time_reversal(),
            "law3_pulsation_vs_sync_glitch": test_law3_pulsation_vs_sync_glitch_separation(),
            "law4_additive_vs_nr_erosion": test_law4_additive_vs_nr_erosion(),
            "law7_local_masked_vs_complete_mismatch": test_law7_local_masked_vs_complete_under_mismatch(),
        },
        "status": "PASS",
    }
    out_p = pathlib.Path(args.out)
    out_p.parent.mkdir(parents=True, exist_ok=True)
    out_p.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
