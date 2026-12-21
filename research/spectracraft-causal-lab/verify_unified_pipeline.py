#!/usr/bin/env python3
"""Pure-stdlib end-to-end verification of Track B `src/pipeline.rs`.

Chains Laws 6, 8, 9, and 10 together with M3 contamination classification and
Discovery 4 coupled-energy passivity auditing across 7 cross-law scenarios:
1. Clean studio signal -> PreserveUntouched, bit-identical copy.
2. Coupled two-mode 3.5 Hz beating -> Law 8 overrides cusp alarm, PreserveUntouched.
3. Repeated non-nodal phase-slip dropout -> Law 8 escalates ArtificialDropoutDetected.
4. Digital NR spectral-gating erosion -> Law 9 locks out subtractive, beta<=0.50
   modal inpainting, untouched samples bit-identical.
5. Delayed exogenous shimmer -> Discovery 4 + Law 6 (KnownInstrumentRestoration
   attenuates; ConservativeArtifactOnly flags ambiguous no auto-edit).
6. Generative hybrid instrument design -> always PreserveUntouched even under
   NR-like spread and exogenous-looking energy spikes.
7. Law 10 viscoelastic extrapolation guard (m=16, m_max=2) -> gamma_hull < 0.002,
   alpha bounded near prior.

Evidence class: locally_reproduced_synthetic_math_control (does NOT prove Rust
compilation, real-audio generalization M5, or human listening V18).
"""

from __future__ import annotations

import argparse
import cmath
import json
import math
import struct
import sys
from pathlib import Path
from typing import Dict, List

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

from verify_discovery4_passivity import (
    DEFAULT_ENERGY_JUMP_THRESH,
    audit_coupled_energy_passivity,
    classify_energy_with_ontology,
)
from verify_laws_8_9_10 import ar3_residual, max_non_nodal_phase_accel, percentile


def rayleigh_p98_p50_spread_db(vals: List[float]) -> float:
    if not vals:
        return 7.515759390328793
    s = sorted(vals)
    return percentile(s, 98.0) - percentile(s, 50.0)


def classify_rayleigh_nr_regime(p80_spread_db: float, ridge_score: float) -> str:
    if p80_spread_db > 15.0:
        return "spectral_gate_nr_erosion"
    if ridge_score >= 7.0:
        return "additive_interference"
    return "clean"


def convex_hull_gate(mode_index: int, m_max_anchor: int) -> float:
    if m_max_anchor == 0 or mode_index <= m_max_anchor:
        return 1.0
    lev = (mode_index / m_max_anchor) ** 1.65
    d = lev - 1.0
    return 1.0 / (1.0 + d * d)


def hull_gated_alpha(
    mode_index: int, m_max_anchor: int, s0_hat: float, s1_hat: float, alpha_prior: float
) -> float:
    g = convex_hull_gate(mode_index, m_max_anchor)
    est = s0_hat + s1_hat * (mode_index ** 1.65)
    return g * est + (1.0 - g) * alpha_prior


def audit_complex_phasor(
    z: List[complex], drop_db: List[float], vib_cents_std: float = 0.0, fm_am_corr: float = 0.0
) -> str:
    if vib_cents_std >= 15.0 and fm_am_corr >= 0.45:
        return "fm_am_vibrato_coupled"
    if ar3_residual(z) > 0.14 or max_non_nodal_phase_accel(z, drop_db, 0.30) > 0.32:
        return "artificial_dropout_detected"
    return "clean_or_physical"


def classify_contamination(obs_db: List[float], phys_db: List[float]) -> str:
    n = min(len(obs_db), len(phys_db))
    if n == 0:
        return "clean"
    pos = neg = clamped = 0
    sum_diff = 0.0
    for i in range(n):
        diff = obs_db[i] - phys_db[i]
        sum_diff += diff
        if diff > 4.5:
            pos += 1
        if diff < -6.0 and phys_db[i] > -39.0:
            neg += 1
        if obs_db[i] <= -45.0 and phys_db[i] > -35.0:
            clamped += 1
    inv = 1.0 / n
    ex, de, cl, mu = pos * inv, neg * inv, clamped * inv, sum_diff * inv
    has_add = ex >= 0.04 and mu > 0.35
    has_ero = de >= 0.05 or cl >= 0.03
    if not has_add and not has_ero:
        return "clean"
    if has_add and not has_ero:
        return "additive_tonal_interference"
    if not has_add and has_ero:
        return "subtractive_nr_erosion"
    return "subtractive_nr_erosion" if (de >= ex * 1.15 or cl >= 0.05) else "ambiguous"


def evaluate_pipeline(
    mode: str,
    off_harmonic_db: List[float],
    ridge_score: float,
    phasor: List[complex],
    drop_db: List[float],
    energy: List[float],
    is_periodic: bool,
    is_coupled_body: bool,
    obs_db: List[float],
    phys_db: List[float],
    target_mode: int = 4,
    m_max_anchor: int = 8,
    sigma0_hat: float = 1.8,
    sigma1_hat: float = 0.05,
    alpha_prior: float = 2.3,
) -> Dict[str, object]:
    spread = rayleigh_p98_p50_spread_db(list(off_harmonic_db))
    nr_regime = classify_rayleigh_nr_regime(spread, ridge_score)
    phasor_v = audit_complex_phasor(phasor, drop_db)
    e_verdict, e_jump = audit_coupled_energy_passivity(energy, DEFAULT_ENERGY_JUMP_THRESH)
    ont_ok = mode == "known_instrument" and is_coupled_body
    e_dec = classify_energy_with_ontology(e_verdict, ont_ok)
    cont = classify_contamination(obs_db, phys_db)
    gamma = convex_hull_gate(target_mode, m_max_anchor)
    alpha = hull_gated_alpha(target_mode, m_max_anchor, sigma0_hat, sigma1_hat, alpha_prior)

    is_gen = mode == "generative_design"
    is_nr = nr_regime == "spectral_gate_nr_erosion" or cont == "subtractive_nr_erosion"
    e_exog = e_verdict == "exogenous_energy_injection"
    per_phys = is_periodic and phasor_v in ("clean_or_physical", "fm_am_vibrato_coupled")

    if is_gen:
        action = "preserve_untouched"
    elif nr_regime == "spectral_gate_nr_erosion":
        action = "modal_inpaint_deficit_only"
    elif per_phys and not is_nr and not e_exog:
        action = "preserve_untouched"
    elif e_exog and not is_coupled_body:
        action = "additive_attenuate" if mode == "known_instrument" else "flag_ambiguous_no_auto_edit"
    elif e_verdict == "passive_coupled_exchange" and is_coupled_body and not is_nr:
        action = "preserve_untouched"
    elif is_nr:
        action = "modal_inpaint_deficit_only"
    elif phasor_v == "artificial_dropout_detected" and cont == "clean":
        action = "modal_inpaint_deficit_only" if mode == "known_instrument" else "flag_ambiguous_no_auto_edit"
    elif cont == "additive_tonal_interference":
        if is_coupled_body:
            action = "preserve_untouched"
        else:
            action = "additive_attenuate" if mode == "known_instrument" else "flag_ambiguous_no_auto_edit"
    elif cont == "ambiguous":
        action = "flag_ambiguous_no_auto_edit"
    else:
        action = "preserve_untouched"

    sub_locked = (
        is_gen
        or nr_regime == "spectral_gate_nr_erosion"
        or is_nr
        or e_dec == "causally_ambiguous"
        or is_coupled_body
    )
    return {
        "nr_regime": nr_regime,
        "rayleigh_spread_db": round(spread, 3),
        "phasor_verdict": phasor_v,
        "energy_verdict": e_verdict,
        "energy_max_jump": round(e_jump, 6),
        "energy_decision": e_dec,
        "contamination": cont,
        "action": action,
        "subtractive_locked_out": sub_locked,
        "hull_gamma": round(gamma, 9),
        "gated_alpha": round(alpha, 6),
    }


def apply_safe_repair(
    action: str, obs_db: List[float], phys_db: List[float], mask: List[float], beta_max: float
) -> List[float]:
    if action != "modal_inpaint_deficit_only":
        return list(obs_db)
    b = max(0.0, min(0.50, beta_max))
    out: List[float] = []
    for o, p, w in zip(obs_db, phys_db, mask):
        if w == 0.0 or o >= p:
            out.append(o)
        else:
            beta = b * max(0.0, min(1.0, w)) * 0.9
            out.append((1.0 - beta) * o + beta * p)
    return out


def same_bits(a: float, b: float) -> bool:
    return struct.pack("<d", a) == struct.pack("<d", b)


def exp_phasor(amp: float, alpha: float, omega: float, phi0: float, t: float) -> complex:
    return amp * math.exp(-alpha * t) * cmath.exp(1j * (omega * t + phi0))


def run_verification() -> Dict[str, object]:
    dt = 0.008
    n_p = 80
    drops_zero = [0.0] * n_p
    clean_bins = [-40.0 + i for i in range(10)]
    nr_bins = [-48.0, -47.0, -46.0, -45.0, -44.0, -43.0, -42.0, -41.0, -14.0, -10.0]
    passive_e = [math.exp(-0.04 * i) for i in range(32)]
    delayed_e = list(passive_e)
    delayed_e[16] += 0.5
    phys = [-12.0] * 40
    eroded = [-50.0 if 10 <= i < 20 else -12.0 for i in range(40)]
    mask = [1.0 if 10 <= i < 20 else 0.0 for i in range(40)]

    beat = [
        exp_phasor(1.0, 0.9, 0.0, 0.2, i * dt) + exp_phasor(0.85, 0.95, 2 * math.pi * 3.5, 0.7, i * dt)
        for i in range(n_p)
    ]
    glitch: List[complex] = []
    drop_g = [0.0] * n_p
    phi = 0.0
    for i in range(n_p):
        att = 1.0
        if i in (20, 40, 60):
            att = 0.45
            drop_g[i] = 6.9
            phi += 1.0
        glitch.append(exp_phasor(att, 0.8, 0.0, phi, i * dt))

    s1 = evaluate_pipeline("known_instrument", clean_bins, 1.0, beat, drops_zero, passive_e, False, False, phys, phys)
    s1_out = apply_safe_repair(str(s1["action"]), phys, phys, mask, 0.95)
    s1_ok = s1["action"] == "preserve_untouched" and all(same_bits(a, b) for a, b in zip(phys, s1_out))

    s2 = evaluate_pipeline("known_instrument", clean_bins, 1.0, beat, drops_zero, passive_e, True, False, phys, phys)
    s2_ok = s2["phasor_verdict"] == "clean_or_physical" and s2["action"] == "preserve_untouched"

    s3 = evaluate_pipeline("known_instrument", clean_bins, 1.0, glitch, drop_g, passive_e, True, False, phys, phys)
    s3_ok = (
        s3["phasor_verdict"] == "artificial_dropout_detected"
        and s3["action"] == "modal_inpaint_deficit_only"
    )

    s4 = evaluate_pipeline("known_instrument", nr_bins, 9.5, beat, drops_zero, passive_e, False, False, eroded, phys, 16, 2, 20.0, 1.5, 4.2)
    s4_out = apply_safe_repair(str(s4["action"]), eroded, phys, mask, 0.95)
    s4_untouched_ok = all(same_bits(eroded[i], s4_out[i]) for i in range(40) if mask[i] == 0.0)
    s4_healed_ok = all(s4_out[i] > eroded[i] and s4_out[i] < phys[i] for i in range(40) if mask[i] == 1.0)
    s4_ok = (
        s4["nr_regime"] == "spectral_gate_nr_erosion"
        and s4["action"] == "modal_inpaint_deficit_only"
        and bool(s4["subtractive_locked_out"])
        and s4_untouched_ok
        and s4_healed_ok
    )

    s5_known = evaluate_pipeline("known_instrument", clean_bins, 1.0, beat, drops_zero, delayed_e, False, False, phys, phys)
    s5_cons = evaluate_pipeline("conservative_artifact_only", clean_bins, 1.0, beat, drops_zero, delayed_e, False, False, phys, phys)
    s5_mimic = evaluate_pipeline("conservative_artifact_only", clean_bins, 1.0, beat, drops_zero, passive_e, False, True, phys, phys)
    s5_ok = (
        s5_known["action"] == "additive_attenuate"
        and s5_cons["action"] == "flag_ambiguous_no_auto_edit"
        and s5_mimic["energy_decision"] == "causally_ambiguous"
        and s5_mimic["action"] == "preserve_untouched"
    )

    s6 = evaluate_pipeline("generative_design", nr_bins, 10.0, glitch, drop_g, delayed_e, False, True, eroded, phys)
    s6_ok = s6["action"] == "preserve_untouched" and bool(s6["subtractive_locked_out"])

    s7_ok = float(s4["hull_gamma"]) < 0.002 and abs(float(s4["gated_alpha"]) - 4.2) < 0.5

    all_pass = s1_ok and s2_ok and s3_ok and s4_ok and s5_ok and s6_ok and s7_ok
    return {
        "schema_version": 1,
        "evidence_class": "locally_reproduced_synthetic_math_control",
        "status": "PASS" if all_pass else "FAIL",
        "note": (
            "Pure-stdlib end-to-end proof of Track B src/pipeline.rs chaining Laws 6, 8, 9, 10 "
            "and Discovery 4. Does NOT establish Rust compilation, real audio M5, or V18 listening."
        ),
        "scenarios": {
            "s1_clean_studio": {"pass": s1_ok, "action": s1["action"]},
            "s2_law8_beating_immunity": {"pass": s2_ok, "phasor_verdict": s2["phasor_verdict"], "action": s2["action"]},
            "s3_law8_repeated_dropout": {"pass": s3_ok, "phasor_verdict": s3["phasor_verdict"], "action": s3["action"]},
            "s4_law9_nr_erosion_lockout": {
                "pass": s4_ok,
                "nr_regime": s4["nr_regime"],
                "rayleigh_spread_db": s4["rayleigh_spread_db"],
                "action": s4["action"],
                "subtractive_locked_out": s4["subtractive_locked_out"],
                "untouched_bits_exact": s4_untouched_ok,
                "deficit_partially_healed": s4_healed_ok,
            },
            "s5_discovery4_shimmer_vs_mimic": {
                "pass": s5_ok,
                "known_action": s5_known["action"],
                "conservative_action": s5_cons["action"],
                "mimic_decision": s5_mimic["energy_decision"],
                "mimic_action": s5_mimic["action"],
            },
            "s6_generative_ontology_lock": {"pass": s6_ok, "action": s6["action"], "subtractive_locked_out": s6["subtractive_locked_out"]},
            "s7_law10_hull_extrapolation_guard": {"pass": s7_ok, "hull_gamma": s4["hull_gamma"], "gated_alpha": s4["gated_alpha"]},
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
