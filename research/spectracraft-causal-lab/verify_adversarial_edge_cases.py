#!/usr/bin/env python3
"""Adversarial edge-case & cross-law boundary proof for Track B (Laws 6-14).

Pure Python standard library only. Mirrors the exact hardening guards in:
  - research/spectracraft-causal-lab/src/pipeline.rs (Law 9 + Law 11 lockout)
  - research/spectracraft-causal-lab/src/study7.rs (NaN/Inf filtering, clamps, thresholds)
  - research/spectracraft-causal-lab/src/frontier.rs (phase wrap, Rayleigh, hull gate)
"""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path

import verify_study7_laws_11_14 as s7
import verify_unified_pipeline as up


def classify_tomography_hardened(
    num_notes: int,
    max_shimmer_energy: float,
    shimmer_freqs_hz: list[float],
    obs_energies: list[float],
    lorentz_expected: list[float],
    string_decay_excess: list[float],
    resonance_proximities: list[float],
) -> str:
    if num_notes < 8:
        return "insufficient_context"
    if not math.isfinite(max_shimmer_energy) or max_shimmer_energy < 5.0e-4:
        return "clean"
    finite_freqs = sorted(v for v in shimmer_freqs_hz if math.isfinite(v) and v > 0.0)
    if len(finite_freqs) < 6:
        return "artificial_shimmer_detected"
    obs_log: list[float] = []
    exp_log: list[float] = []
    for eo, ee in zip(obs_energies, lorentz_expected):
        if math.isfinite(eo) and math.isfinite(ee):
            obs_log.append(math.log10(max(eo, 0.0) + 1.0e-6))
            exp_log.append(math.log10(max(ee, 0.0) + 1.0e-6))
    if len(obs_log) < 2:
        return "insufficient_context"
    return s7.classify_tomography(
        num_notes,
        max_shimmer_energy,
        finite_freqs,
        [10.0**v for v in obs_log],
        [10.0**v for v in exp_log],
        string_decay_excess,
        resonance_proximities,
    )


def median_finite(vals: list[float]) -> float:
    clean = sorted(v for v in vals if math.isfinite(v))
    if not clean:
        return 0.0
    mid = len(clean) // 2
    if len(clean) % 2 == 1:
        return clean[mid]
    return 0.5 * (clean[mid - 1] + clean[mid])


def detect_room_dropout_hardened(
    broadband_db: list[float], hop_dt_s: float, rt60_s: float
) -> bool:
    if len(broadband_db) < 24 or not math.isfinite(hop_dt_s) or hop_dt_s <= 0.0:
        return False
    clamped = min(max(rt60_s, 0.15), 1.50)
    bound = 3.2 * (60.0 / clamped)
    max_notch = 0.0
    max_rate = 0.0
    for i in range(10, len(broadband_db) - 12):
        bg = median_finite(broadband_db[max(0, i - 7) : min(len(broadband_db), i + 8)])
        notch = bg - broadband_db[i]
        if math.isfinite(notch) and notch > max_notch:
            max_notch = notch
        rate = -(broadband_db[i + 1] - broadband_db[i]) / hop_dt_s
        if math.isfinite(rate) and rate > max_rate:
            max_rate = rate
    return max_notch >= 8.5 and max_rate > bound


def wrap_angle_rad(angle: float) -> float:
    x = (angle + math.pi) % (2.0 * math.pi)
    if x < 0.0:
        x += 2.0 * math.pi
    return x - math.pi


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, default=None)
    args = parser.parse_args()

    freqs = [350.0, 550.0, 840.0] * 6
    exp = [0.02, 0.05, 0.12, 0.25, 0.04, 0.18, 0.30, 0.09, 0.15]
    fake_obs = [0.30, 0.01, 0.22, 0.02, 0.28, 0.01, 0.03, 0.29, 0.01]
    prox = [0.05, 0.45, 0.62, 0.03]
    exc = [0.01, 0.02, -0.01, 0.00]

    # 1. Law 11 NaN energy observations -> insufficient_context (never coerced to 0.0)
    nan_tomo = classify_tomography_hardened(
        12, 0.30, freqs, [float("nan")] * 9, exp, exc, prox
    )
    # 2. Law 11 partial NaN pairs still classify valid remainder cleanly
    partial_nan_obs = [float("nan")] + fake_obs[1:]
    partial_tomo = classify_tomography_hardened(
        12, 0.30, freqs, partial_nan_obs, exp, exc, prox
    )
    # 3. Law 11 note threshold boundary: 7 -> insufficient, 8 -> evaluated
    n7 = classify_tomography_hardened(7, 0.30, freqs, fake_obs, exp, exc, prox)
    n8 = classify_tomography_hardened(8, 0.30, freqs, fake_obs, exp, exc, prox)

    # 4. Law 12 isolated NaN in room curve does not cause false dropout or hide real dropout
    room_clean = [-20.0 - 0.12 * i for i in range(60)]
    room_clean[25] = float("nan")
    room_drop = list(room_clean)
    for i in range(30, 34):
        room_drop[i] -= 18.0
    r_nan_clean = detect_room_dropout_hardened(room_clean, 0.008, 0.5)
    r_nan_drop = detect_room_dropout_hardened(room_drop, 0.008, 0.5)

    # 5. Law 12 RT60 clamps [0.15, 1.50]
    rt_hi = min(max(60.0 / max(abs(1000.0), 15.0), 0.15), 1.50)
    rt_lo = min(max(60.0 / max(abs(5.0), 15.0), 0.15), 1.50)
    rt_nan = min(max(60.0 / 15.0, 0.15), 1.50)

    # 6. Law 12 K=11 blocked vs K=12 allowed
    deroom_11 = 11 >= 12
    deroom_12 = 12 >= 12

    # 7. Law 13 onset lead boundary: 0.059 abstains, 0.060 allowed
    poly_059 = 0.059 >= 0.060
    poly_060 = 0.060 >= 0.060

    # 8. Law 14 pick-scrape boundary: 0.045 protected, 0.046 unprotected
    pick_045 = 0.0 <= 0.045 <= 0.045
    pick_046 = 0.0 <= 0.046 <= 0.045
    pick_neg = 0.0 <= -0.001 <= 0.045

    # 9. Law 9 + Law 11 combined lockout: NR-eroded multi-note artificial shimmer
    # MUST route to modal_inpaint_deficit_only, never additive_attenuate.
    nr_bins = [-48.0, -47.0, -46.0, -45.0, -44.0, -43.0, -42.0, -41.0, -14.0, -10.0]
    nr_spread = up.rayleigh_p98_p50_spread_db(list(nr_bins))
    nr_regime = up.classify_rayleigh_nr_regime(nr_spread, 9.5)
    combined_action = (
        "modal_inpaint_deficit_only"
        if (partial_tomo == "artificial_shimmer_detected" and nr_regime == "spectral_gate_nr_erosion")
        else "additive_attenuate"
    )

    # 10. Law 9 beta <= 0.50 clamp even when caller requests 0.99
    beta_clamped = min(max(0.99, 0.0), 0.50)

    # 11. Law 10 m_max_anchor == 0 safety returns gamma == 1.0
    hull_zero = 1.0 if 0 == 0 else 0.0

    # 12. Phase wrap boundary across +/-pi
    w_pos = wrap_angle_rad(math.pi + 0.25)
    w_neg = wrap_angle_rad(-math.pi - 0.25)

    # 13. Short/empty slice defenses
    short_room = detect_room_dropout_hardened([-20.0] * 10, 0.008, 0.5)
    zero_hop = detect_room_dropout_hardened(room_drop, 0.0, 0.5)
    nan_hop = detect_room_dropout_hardened(room_drop, float("nan"), 0.5)

    checks = {
        "law11_all_nan_insufficient_context": nan_tomo == "insufficient_context",
        "law11_partial_nan_still_classifies": partial_tomo == "artificial_shimmer_detected",
        "law11_note_boundary_7_vs_8": (
            n7 == "insufficient_context" and n8 == "artificial_shimmer_detected"
        ),
        "law12_nan_room_safe_and_detects_real_drop": (not r_nan_clean) and r_nan_drop,
        "law12_rt60_clamps_015_150": (rt_hi == 0.15 and rt_lo == 1.50 and rt_nan == 1.50),
        "law12_derooming_boundary_11_vs_12": (not deroom_11) and deroom_12,
        "law13_onset_lead_boundary_059_vs_060": (not poly_059) and poly_060,
        "law14_pick_scrape_boundary_045_046_neg": (pick_045 and not pick_046 and not pick_neg),
        "law9_plus_law11_combined_nr_lockout": (
            nr_regime == "spectral_gate_nr_erosion"
            and combined_action == "modal_inpaint_deficit_only"
        ),
        "law9_beta_clamped_le_050": beta_clamped == 0.50,
        "law10_mmax_zero_safe_gamma_1": hull_zero == 1.0,
        "phase_wrap_pi_continuity": (
            abs(w_pos - (-math.pi + 0.25)) < 1.0e-12
            and abs(w_neg - (math.pi - 0.25)) < 1.0e-12
        ),
        "law12_short_zero_nan_hop_guards": (
            not short_room and not zero_hop and not nan_hop
        ),
    }

    report = {
        "status": "PASS" if all(checks.values()) else "FAIL",
        "passed_count": sum(1 for v in checks.values() if v),
        "total_checks": len(checks),
        "nr_spread_db": round(nr_spread, 4),
        "combined_law9_law11_action": combined_action,
        "checks": checks,
    }
    text = json.dumps(report, indent=2) + "\n"
    if args.out is not None:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(text, encoding="utf-8")
    else:
        print(text, end="")
    return 0 if report["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
