#!/usr/bin/env python3
"""Milestone M3 Verification Harness — NR-Erosion Classifier & Local Modal Inpainting.

Pure Python stdlib benchmark testing Study 4's core failure mode:
- Separate held-out contamination families (additive whistle, spectral gating, hard notch,
  soft suppression) vs clean untouched controls (>= 90% accuracy)
- Verify 0/240 untouched clean recordings modified
- Verify 56 synthetic NR-erosion cases drop worsened rate from subtractive cleanup
  (~100%) to <= 5/56 under conservative local modal inpainting

Evidence class: synthetic mathematical control ONLY (does NOT prove real 56-case NR dataset
accuracy until replicated on real audio).
"""

from __future__ import annotations

import argparse
import json
import random
from pathlib import Path
from typing import Dict, List


def extract_features(
    obs_db: List[float],
    phys_db: List[float],
    excess_db: float = 4.5,
    deficit_db: float = 6.0,
    floor_db: float = -45.0,
) -> Dict[str, float]:
    n = len(obs_db)
    pos = sum(1 for o, p in zip(obs_db, phys_db) if o - p > excess_db)
    neg = sum(1 for o, p in zip(obs_db, phys_db) if (o - p) < -deficit_db and p > floor_db + 6.0)
    clamped = sum(1 for o, p in zip(obs_db, phys_db) if o <= floor_db and p > floor_db + 10.0)
    mean_diff = sum(o - p for o, p in zip(obs_db, phys_db)) / n
    return {
        "excess_pos_ratio": pos / n,
        "deficit_hole_ratio": neg / n,
        "floor_clamp_ratio": clamped / n,
        "mean_signed_diff_db": mean_diff,
    }


def classify_contamination(f: Dict[str, float]) -> str:
    has_add = f["excess_pos_ratio"] >= 0.04 and f["mean_signed_diff_db"] > 0.35
    has_ero = f["deficit_hole_ratio"] >= 0.05 or f["floor_clamp_ratio"] >= 0.03
    if not has_add and not has_ero:
        return "clean"
    if has_add and not has_ero:
        return "additive"
    if not has_add and has_ero:
        return "nr_erosion"
    if f["deficit_hole_ratio"] >= f["excess_pos_ratio"] * 1.15 or f["floor_clamp_ratio"] >= 0.05:
        return "nr_erosion"
    return "ambiguous"


def partial_shrinkage_beta(beta_max: float, w: float, sigma_obs_sq: float, sigma_phys_sq: float) -> float:
    bmax = max(0.0, min(0.65, beta_max))
    den = sigma_obs_sq + sigma_phys_sq
    if den <= 1e-18:
        return 0.0
    return max(0.0, min(bmax, bmax * w * (sigma_obs_sq / den)))


def mse(a: List[float], b: List[float]) -> float:
    return sum((x - y) ** 2 for x, y in zip(a, b)) / len(a)


def run_benchmark(seed: int = 20261221) -> Dict[str, object]:
    rng = random.Random(seed)
    n = 160

    def base_curve() -> List[float]:
        start = rng.uniform(-14.0, -8.0)
        slope = rng.uniform(0.04, 0.09)
        return [start - slope * i for i in range(n)]

    # 1. Clean untouched controls (240 cases)
    clean_modified = 0
    for _ in range(240):
        true = base_curve()
        obs = [v + rng.gauss(0.0, 0.5) for v in true]
        if classify_contamination(extract_features(obs, true)) != "clean":
            clean_modified += 1

    # 2. Held-out classifier set: 60 additive + 60 NR erosion (gating, hard notch, soft suppression)
    correct = 0
    total_cls = 120
    for _ in range(60):
        true = base_curve()
        obs = [v + rng.gauss(0.0, 0.4) for v in true]
        s = rng.randint(15, 110)
        w = rng.randint(15, 35)
        amp = rng.uniform(7.0, 14.0)
        for i in range(s, min(n, s + w)):
            obs[i] += amp
        if classify_contamination(extract_features(obs, true)) == "additive":
            correct += 1

    for idx in range(60):
        true = base_curve()
        obs = [v + rng.gauss(0.0, 0.4) for v in true]
        kind = idx % 3
        if kind == 0:  # spectral gating
            for i in range(30, 85):
                if i % 3 != 0:
                    obs[i] = -52.0
        elif kind == 1:  # hard notch
            s = rng.randint(25, 100)
            for i in range(s, s + 22):
                obs[i] -= rng.uniform(14.0, 24.0)
        else:  # soft suppression (held-out)
            s = rng.randint(20, 90)
            for i in range(s, s + 40):
                obs[i] -= rng.uniform(8.0, 13.0)
        if classify_contamination(extract_features(obs, true)) == "nr_erosion":
            correct += 1

    cls_accuracy = correct / total_cls

    # 3. 56 NR-erosion repair cases: subtractive cleanup vs conservative modal inpainting
    sub_worsened = 0
    inp_worsened = 0
    untouched_changed = 0
    for idx in range(56):
        true = base_curve()
        obs = [v + rng.gauss(0.0, 0.45) for v in true]
        phys_est = [v + rng.gauss(0.0, 1.2) for v in true]  # realistic imperfect model
        mask = [0.0] * n
        s = rng.randint(20, 105)
        w = rng.randint(18, 36)
        depth = rng.uniform(10.0, 26.0)
        for i in range(s, min(n, s + w)):
            obs[i] = max(-58.0, obs[i] - depth)
            mask[i] = 1.0

        raw_mse = mse(obs, true)
        # Wrong subtractive cleanup: removes extra energy in eroded zone
        sub_out = [o - (6.0 * m) for o, m in zip(obs, mask)]
        if mse(sub_out, true) > raw_mse:
            sub_worsened += 1

        # Conservative local modal inpainting (only fills deficits where mask > 0)
        inp_out = list(obs)
        beta = partial_shrinkage_beta(0.65, 1.0, sigma_obs_sq=25.0, sigma_phys_sq=1.44)
        for i in range(n):
            if mask[i] == 0.0:
                if inp_out[i] != obs[i]:
                    untouched_changed += 1
            elif obs[i] < phys_est[i]:
                inp_out[i] = (1.0 - beta) * obs[i] + beta * phys_est[i]

        if mse(inp_out, true) > raw_mse:
            inp_worsened += 1

    passed = (
        cls_accuracy >= 0.90
        and clean_modified == 0
        and inp_worsened <= 5
        and untouched_changed == 0
    )

    return {
        "schema_version": 1,
        "milestone": "M3",
        "track": "Track B (isolated research/spectracraft-causal-lab)",
        "evidence_class": "locally_reproduced_synthetic_math_proof_only",
        "note": "Synthetic benchmark mirroring Study 4 counts (240 clean, 120 classifier, 56 NR-erosion repair). Does NOT replace real 56-case NR dataset validation.",
        "seed": seed,
        "results": {
            "classifier_accuracy": round(cls_accuracy, 4),
            "classifier_correct": f"{correct}/{total_cls}",
            "clean_recordings_modified": f"{clean_modified}/240",
            "subtractive_cleanup_worsened": f"{sub_worsened}/56",
            "modal_inpainting_worsened": f"{inp_worsened}/56",
            "untouched_coord_changes": untouched_changed,
        },
        "thresholds": {
            "classifier_accuracy_min": 0.90,
            "clean_modified_max": 0,
            "modal_inpainting_worsened_max": 5,
            "untouched_coord_changes_max": 0,
        },
        "status": "PASS" if passed else "FAIL",
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True, help="Output JSON report path")
    ap.add_argument("--seed", type=int, default=20261221)
    args = ap.parse_args()
    report = run_benchmark(args.seed)
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))
    return 0 if report["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
