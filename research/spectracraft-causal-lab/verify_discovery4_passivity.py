#!/usr/bin/env python3
"""Pure-stdlib verification proof for Study 6 Discovery 4 & Track B `src/passivity.rs`.

Verifies mathematically without numpy/scipy:
1. Explicit Forward Euler instability (|1 + dt*(-alpha + i*omega)|^2 > 1.0) vs
   Sherman-Morrison Trapezoidal O(M_A + M_B) strict passivity across a 19-mode
   stiff cello string + 12-mode Chladni/Rayleigh glass shell (k_c = 200..4500).
2. Observable post-onset total-energy passivity audit ("One Sound, Two Causes"):
   - True passive string-to-glass energy exchange stays strictly passive
     (max_norm_jump <= 0.0045) even as secondary glass energy rises mid-decay.
   - Delayed exogenous shimmer triggers ExogenousEnergyInjection
     (max_norm_jump > 0.0045).
   - Onset-locked monotonically decaying exogenous tone passes passivity and
     MUST remain CausallyAmbiguous without confirmed ontology priors.
3. Continuous /a/ -> /i/ -> /u/ vocal-tract 3-formant linear interpolation.

Evidence class: locally_reproduced_synthetic_math_control (does NOT prove Rust
compilation, numpy/scipy 2,000-trial replication, or V18 human listening).
"""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
from typing import Dict, List, Tuple

GLASS_SHELL_12_RATIOS = [
    1.000, 2.281, 3.892, 5.795, 7.988, 9.140,
    10.47, 12.11, 13.84, 15.62, 17.55, 19.48,
]
VOWEL_A_HZ = (730.0, 1090.0, 2440.0)
VOWEL_I_HZ = (270.0, 2290.0, 3010.0)
VOWEL_U_HZ = (300.0, 870.0, 2240.0)
DEFAULT_ENERGY_JUMP_THRESH = 0.0045


def dispersion_string(mode_index: int, b_stiff: float) -> float:
    m = float(mode_index)
    return math.sqrt(1.0 + max(0.0, b_stiff) * m * m)


def forward_euler_amplification_sq(alpha: float, omega: float, dt: float) -> float:
    re = 1.0 - alpha * dt
    im = omega * dt
    return re * re + im * im


def interpolate_vowel_formants(pos: float) -> Tuple[float, float, float]:
    p = max(0.0, min(2.0, pos))
    if p <= 1.0:
        a, b, t = VOWEL_A_HZ, VOWEL_I_HZ, p
    else:
        a, b, t = VOWEL_I_HZ, VOWEL_U_HZ, p - 1.0
    return (
        (1.0 - t) * a[0] + t * b[0],
        (1.0 - t) * a[1] + t * b[1],
        (1.0 - t) * a[2] + t * b[2],
    )


def smooth_energy_window(xs: List[float], radius: int) -> List[float]:
    n = len(xs)
    if n == 0 or radius <= 0:
        return list(xs)
    out = [0.0] * n
    for i in range(n):
        lo = max(0, i - radius)
        hi = min(n, i + radius + 1)
        out[i] = sum(xs[lo:hi]) / float(hi - lo)
    return out


def max_normalized_energy_jump(energy: List[float]) -> float:
    if len(energy) < 6:
        return 0.0
    ref_e = sum(max(0.0, e) for e in energy[:5]) * 0.2
    if ref_e <= 1e-12:
        return 0.0
    max_diff = 0.0
    for i in range(len(energy) - 1):
        d = energy[i + 1] - energy[i]
        if d > max_diff:
            max_diff = d
    return max_diff / ref_e


def audit_coupled_energy_passivity(
    energy: List[float], thresh: float = DEFAULT_ENERGY_JUMP_THRESH
) -> Tuple[str, float]:
    if len(energy) < 6:
        return "insufficient_window", 0.0
    jump = max_normalized_energy_jump(energy)
    if jump > thresh:
        return "exogenous_energy_injection", jump
    return "passive_coupled_exchange", jump


def classify_energy_with_ontology(verdict: str, ontology_confirmed: bool) -> str:
    if verdict == "exogenous_energy_injection":
        return "credible_artificial_interference"
    if verdict == "insufficient_window":
        return "causally_ambiguous"
    return "physically_explainable" if ontology_confirmed else "causally_ambiguous"


def simulate_cello19_glass12_free_decay(
    fs: float = 16000.0,
    dur_s: float = 0.45,
    f0_hz: float = 146.83,
    k_couple: float = 820.0,
    d_couple: float = 0.18,
) -> Dict[str, object]:
    """Run exact O(19 + 12) Sherman-Morrison Trapezoidal free decay."""
    dt = 1.0 / fs
    dt2_4 = 0.25 * dt * dt
    ma, mb = 19, 12
    n_tot = ma + mb
    n_steps = int(fs * dur_s)

    mass = [0.012] * ma + [0.008] * mb
    omega_a = [
        min(2.0 * math.pi * 0.44 * fs, 2.0 * math.pi * f0_hz * m * dispersion_string(m, 1.8e-4))
        for m in range(1, ma + 1)
    ]
    omega_b = [
        min(2.0 * math.pi * 0.44 * fs, 2.0 * math.pi * (f0_hz * 2.0) * r)
        for r in GLASS_SHELL_12_RATIOS
    ]
    alpha_a = [0.65 + 0.028 * (m ** 1.72) for m in range(1, ma + 1)]
    alpha_b = [0.22 + 0.014 * (k ** 1.15) for k in range(1, mb + 1)]
    omega = omega_a + omega_b
    alpha = alpha_a + alpha_b
    d_diag = [2.0 * m * a for m, a in zip(mass, alpha)]
    k_diag = [m * w * w for m, w in zip(mass, omega)]
    psi_a = [math.sin(m * math.pi * 0.09) for m in range(1, ma + 1)]
    psi_b = [math.sin((k + 0.35) * math.pi * 0.27) for k in range(1, mb + 1)]
    gamma = psi_a + [-x for x in psi_b]

    c_gamma = 0.5 * dt * d_couple + dt2_4 * k_couple
    lam_inv = [
        1.0 / (mass[i] + 0.5 * dt * d_diag[i] + dt2_4 * k_diag[i]) for i in range(n_tot)
    ]
    lam_inv_gamma = [lam_inv[i] * gamma[i] for i in range(n_tot)]
    denom = 1.0 + c_gamma * sum(gamma[i] * lam_inv_gamma[i] for i in range(n_tot))

    # Pluck excitation on cello string A only (zero initial energy in glass shell B)
    q = [0.004 * math.sin(m * math.pi * 0.19) / (m * m) for m in range(1, ma + 1)] + [0.0] * mb
    v = [0.0] * n_tot

    def energies() -> Tuple[float, float, float]:
        ea = sum(0.5 * mass[i] * v[i] * v[i] + 0.5 * k_diag[i] * q[i] * q[i] for i in range(ma))
        eb = sum(
            0.5 * mass[i] * v[i] * v[i] + 0.5 * k_diag[i] * q[i] * q[i]
            for i in range(ma, n_tot)
        )
        du = sum(gamma[i] * q[i] for i in range(n_tot))
        et = ea + eb + 0.5 * k_couple * du * du
        return ea, eb, et

    ea0, eb0, e_prev = energies()
    max_excess = 0.0
    max_eb = eb0
    e_hist: List[float] = []
    stride = 64

    for n in range(n_steps):
        gq = sum(gamma[i] * q[i] for i in range(n_tot))
        gv = sum(gamma[i] * v[i] for i in range(n_tot))
        rhs = [
            (mass[i] - 0.5 * dt * d_diag[i] - dt2_4 * k_diag[i]) * v[i]
            - dt * k_diag[i] * q[i]
            - c_gamma * gamma[i] * gv
            - dt * k_couple * gamma[i] * gq
            for i in range(n_tot)
        ]
        g_li_r = sum(gamma[i] * lam_inv[i] * rhs[i] for i in range(n_tot))
        scale = (c_gamma * g_li_r) / denom
        v_new = [lam_inv[i] * rhs[i] - scale * lam_inv_gamma[i] for i in range(n_tot)]
        for i in range(n_tot):
            q[i] += 0.5 * dt * (v[i] + v_new[i])
            v[i] = v_new[i]
        ea, eb, et = energies()
        if eb > max_eb:
            max_eb = eb
        if e_prev > 1e-12:
            excess = (et - e_prev) / e_prev
            if excess > max_excess:
                max_excess = excess
        e_prev = et
        if n % stride == 0:
            e_hist.append(et)

    return {
        "ea_initial": ea0,
        "eb_initial": eb0,
        "eb_peak_transferred": max_eb,
        "max_energy_rel_excess": max_excess,
        "e_hist": e_hist,
    }


def run_verification() -> Dict[str, object]:
    # 1. Explicit Forward-Euler blow-up sweep vs Sherman-Morrison 19+12 coupled decay
    euler_cases = [
        (110.0, 22050.0),
        (220.0, 22050.0),
        (330.0, 22050.0),
        (440.0, 22050.0),
    ]
    euler_blowups = 0
    max_amp_sq = 0.0
    for f0, fs in euler_cases:
        w_max = min(2.0 * math.pi * 0.44 * fs, 2.0 * math.pi * f0 * 19.0 * dispersion_string(19, 1.8e-4))
        alpha_hi = 0.65 + 0.028 * (19.0 ** 1.72)
        amp_sq = forward_euler_amplification_sq(alpha_hi, w_max, 1.0 / fs)
        max_amp_sq = max(max_amp_sq, amp_sq)
        if amp_sq > 1.0001:
            euler_blowups += 1

    kc_sweep = [200.0, 820.0, 4500.0]
    trap_blowups = 0
    max_trap_excess = 0.0
    nominal_run = None
    for kc in kc_sweep:
        sim = simulate_cello19_glass12_free_decay(fs=16000.0, dur_s=0.35, f0_hz=146.83, k_couple=kc)
        exc = float(sim["max_energy_rel_excess"])
        max_trap_excess = max(max_trap_excess, exc)
        if exc > 1e-10:
            trap_blowups += 1
        if kc == 820.0:
            nominal_run = sim

    assert nominal_run is not None
    glass_transferred = float(nominal_run["eb_peak_transferred"]) > float(nominal_run["eb_initial"]) + 1e-9
    e_true = list(nominal_run["e_hist"])
    v_true, j_true = audit_coupled_energy_passivity(e_true)

    # 2. Delayed exogenous shimmer vs onset-locked passive mimic negative control
    n_pts = len(e_true)
    e_ref0 = max(1e-12, e_true[0])
    e_delayed = [
        e_true[i] + 0.35 * e_ref0 * math.exp(-((i - n_pts // 2) / 6.0) ** 2)
        for i in range(n_pts)
    ]
    e_delayed_sm = smooth_energy_window(e_delayed, 1)
    v_delayed, j_delayed = audit_coupled_energy_passivity(e_delayed_sm)

    e_onset_mimic = [e_true[i] + 0.25 * e_ref0 * math.exp(-0.08 * i) for i in range(n_pts)]
    v_mimic, j_mimic = audit_coupled_energy_passivity(e_onset_mimic)
    dec_mimic_unconfirmed = classify_energy_with_ontology(v_mimic, False)
    dec_true_confirmed = classify_energy_with_ontology(v_true, True)
    dec_delayed = classify_energy_with_ontology(v_delayed, True)

    # 3. Continuous vocal-tract vowel formant morph /a/ -> /i/ -> /u/
    f_a = interpolate_vowel_formants(0.0)
    f_mid = interpolate_vowel_formants(0.5)
    f_i = interpolate_vowel_formants(1.0)
    f_u = interpolate_vowel_formants(2.0)
    vowel_ok = (
        f_a == VOWEL_A_HZ
        and f_i == VOWEL_I_HZ
        and f_u == VOWEL_U_HZ
        and abs(f_mid[0] - 500.0) < 1e-12
        and abs(f_mid[1] - 1690.0) < 1e-12
        and abs(f_mid[2] - 2725.0) < 1e-12
    )

    p_stability = euler_blowups == len(euler_cases) and trap_blowups == 0 and glass_transferred
    p_audit = (
        v_true == "passive_coupled_exchange"
        and dec_true_confirmed == "physically_explainable"
        and v_delayed == "exogenous_energy_injection"
        and dec_delayed == "credible_artificial_interference"
        and v_mimic == "passive_coupled_exchange"
        and dec_mimic_unconfirmed == "causally_ambiguous"
    )
    passed = p_stability and p_audit and vowel_ok

    return {
        "schema_version": 1,
        "evidence_class": "locally_reproduced_synthetic_math_control",
        "status": "PASS" if passed else "FAIL",
        "note": (
            "Pure-stdlib proof of Study 6 Discovery 4 & Track B src/passivity.rs only. "
            "Companion spectracraft_frontier_lab.py (numpy/scipy 2,000 trials + 44.1 kHz WAV) "
            "was NOT executed in this container."
        ),
        "stability_19_plus_12_coupled": {
            "pass": p_stability,
            "euler_blowups": f"{euler_blowups}/{len(euler_cases)}",
            "euler_max_amp_sq": round(max_amp_sq, 6),
            "sherman_morrison_blowups": f"{trap_blowups}/{len(kc_sweep)}",
            "sherman_morrison_max_rel_excess": float(f"{max_trap_excess:.3e}"),
            "glass_energy_transferred_from_zero": glass_transferred,
            "glass_peak_energy_kc820": float(f"{nominal_run['eb_peak_transferred']:.3e}"),
        },
        "coupled_energy_passivity_audit": {
            "pass": p_audit,
            "true_coupled_verdict": v_true,
            "true_coupled_max_jump": round(j_true, 10),
            "delayed_shimmer_verdict": v_delayed,
            "delayed_shimmer_max_jump": round(j_delayed, 6),
            "onset_mimic_verdict": v_mimic,
            "onset_mimic_unconfirmed_decision": dec_mimic_unconfirmed,
        },
        "vowel_formant_morph": {
            "pass": vowel_ok,
            "a_hz": list(f_a),
            "mid_ai_hz": list(f_mid),
            "i_hz": list(f_i),
            "u_hz": list(f_u),
        },
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True, help="Output JSON report path")
    args = ap.parse_args()
    report = run_verification()
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))
    return 0 if report["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
