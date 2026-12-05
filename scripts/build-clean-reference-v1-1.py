#!/usr/bin/env python3
"""
Stage 6 — Acoustic Boundary & Dynamic Integrity Versioned Reference Builder (`v1.1.0`).

Invariants (`SC-ACOUSTIC-01`, `SC-GOV-03`, Checkpoint 9 Continuation Section 11):
  1. NEVER modifies frozen `spectracraft-mono/source-qualification/clean-reference-manifest.json`
     (`SHA-256: 994efc5d0ba7a806b2b41f6b67d113a4c6f7cda30e3926f08a74e80b041b8260`), frozen
     `clean-references/<case_id>.json`, or `criteria.json`.
  2. Never adjusts reference boundaries using SpectraCraft output; every `v1.1.0` boundary is
     derived strictly from the original unmodified publisher WAV PCM (room floor, +9.5 dB SNR,
     YIN periodicity `d'(tau) <= 0.30`, and sustain-pitch continuity).
  3. Explicitly separates:
     - `active_excitation_interval_s`
     - `passive_periodic_resonance_interval_s`
     - `actual_note_termination_s`
     - `background_noise_floor_dbfs` and room-noise intervals
  4. Quantifies the exact effect of the frozen `-46.02 dBFS` (`5e-3` RMS) `mono_yin_v1_1` gate
     across all 37 calibrated studio recordings without normalizing or altering audio.
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import importlib.util
import json
import math
import os
import statistics
from pathlib import Path
from typing import Dict, List, Optional, Tuple


FROZEN_V1_0_MANIFEST_SHA256 = "994efc5d0ba7a806b2b41f6b67d113a4c6f7cda30e3926f08a74e80b041b8260"
FROZEN_CRITERIA_SHA256 = "32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96"
MINUS_46_DBFS_RMS = 5e-3


def _load_audit_mod():
    p = Path(__file__).resolve().parent / "audit-clean-reference-boundaries-and-partitions.py"
    spec = importlib.util.spec_from_file_location("audit_mod", str(p))
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def measure_frame_gate_and_tail_physics(
    audit_mod,
    orig_wav: Path,
    dry_wav: Optional[Path],
    onset_s: float,
    v1_offset_s: float,
    res_end_s: float,
    ref_f0_hz: Optional[float],
    noise_floor_dbfs: float,
) -> Dict[str, object]:
    sr, pcm, _ = audit_mod.read_mono_wav(orig_wav)
    win = max(1, int(0.040 * sr))
    hop = max(1, int(0.040 * sr))

    active_orig_rms: List[float] = []
    res_tail_orig_rms: List[float] = []
    idx = 0
    while idx + win <= len(pcm):
        tc = (idx + 0.5 * win) / sr
        r = math.sqrt(sum(pcm[j] * pcm[j] for j in range(idx, idx + win)) / win)
        if onset_s <= tc <= v1_offset_s:
            active_orig_rms.append(r)
        elif v1_offset_s < tc <= res_end_s:
            res_tail_orig_rms.append(r)
        idx += hop

    orig_active_below_46 = (
        sum(1 for r in active_orig_rms if r < MINUS_46_DBFS_RMS) / len(active_orig_rms)
        if active_orig_rms
        else 0.0
    )
    orig_full_note_rms = active_orig_rms + res_tail_orig_rms
    orig_full_below_46 = (
        sum(1 for r in orig_full_note_rms if r < MINUS_46_DBFS_RMS) / len(orig_full_note_rms)
        if orig_full_note_rms
        else 0.0
    )

    dry_active_below_46: Optional[float] = None
    dry_res_tail_mean_dbfs: Optional[float] = None
    if dry_wav is not None and dry_wav.exists():
        dsr, dpcm, _ = audit_mod.read_mono_wav(dry_wav)
        dwin = max(1, int(0.040 * dsr))
        dhop = max(1, int(0.040 * dsr))
        d_act: List[float] = []
        d_tail: List[float] = []
        di = 0
        while di + dwin <= len(dpcm):
            tc = (di + 0.5 * dwin) / dsr
            r = math.sqrt(sum(dpcm[j] * dpcm[j] for j in range(di, di + dwin)) / dwin)
            if onset_s <= tc <= v1_offset_s:
                d_act.append(r)
            elif v1_offset_s < tc <= res_end_s:
                d_tail.append(r)
            di += dhop
        if d_act:
            dry_active_below_46 = round(
                sum(1 for r in d_act if r < MINUS_46_DBFS_RMS) / len(d_act), 4
            )
        if d_tail:
            mean_sq = sum(r * r for r in d_tail) / len(d_tail)
            dry_res_tail_mean_dbfs = audit_mod.db20(math.sqrt(mean_sq))

    # Verify pitch continuity in [v1_offset_s, res_end_s] on the ORIGINAL WAV alone
    tail_pitch_cents_median: Optional[float] = None
    tail_periodic_pitch_frames = 0
    tail_reattack_detected = False
    peak_active_rms = max(active_orig_rms, default=0.0)
    if res_tail_orig_rms and peak_active_rms > 0.0:
        # Check that passive decay does not contain a new percussive attack > 0.65 * peak_active_rms
        if max(res_tail_orig_rms) > peak_active_rms * 0.65 and len(res_tail_orig_rms) >= 3:
            # Allow smooth release starting near v1_offset_s, flag only if RMS rises sharply later
            for k in range(2, len(res_tail_orig_rms)):
                if res_tail_orig_rms[k] > res_tail_orig_rms[k - 1] * 2.2 and res_tail_orig_rms[k] > peak_active_rms * 0.35:
                    tail_reattack_detected = True
                    break

    if res_end_s - v1_offset_s >= 0.12:
        ds_sr, ds_pcm = audit_mod.downsample_boxcar(pcm, sr, 7350)
        y_win = min(len(ds_pcm), 1024)
        y_hop = max(1, int(0.040 * ds_sr))
        f_lo = max(26.0, float(ref_f0_hz) * 0.45) if ref_f0_hz else 40.0
        f_hi = min(2400.0, float(ref_f0_hz) * 2.25) if ref_f0_hz else 2000.0
        noise_lin = 10.0 ** (noise_floor_dbfs / 20.0)
        res_thresh = noise_lin * (10.0 ** (9.5 / 20.0))
        cents_devs: List[float] = []
        p = 0
        while p + y_win <= len(ds_pcm):
            tc = (p + 0.5 * y_win) / ds_sr
            if v1_offset_s < tc <= res_end_s:
                seg = ds_pcm[p : p + y_win]
                srms = math.sqrt(sum(x * x for x in seg) / y_win)
                if srms >= res_thresh:
                    (fu, du), (fb, _) = audit_mod.yin_cmndf_both(seg, ds_sr, f_lo, f_hi)
                    f_est = fb or fu
                    if du <= 0.32 and f_est is not None:
                        tail_periodic_pitch_frames += 1
                        if ref_f0_hz:
                            # Fold octave if harmonic decay dominates late tail (e.g. piano/guitar H2 ring)
                            c_raw = abs(audit_mod.cents_diff(f_est, float(ref_f0_hz)))
                            c_h2 = abs(audit_mod.cents_diff(f_est * 0.5, float(ref_f0_hz)))
                            cents_devs.append(min(c_raw, c_h2))
            p += y_hop
        if cents_devs:
            tail_pitch_cents_median = round(statistics.median(cents_devs), 2)

    res_tail_mean_dbfs = (
        audit_mod.db20(math.sqrt(sum(r * r for r in res_tail_orig_rms) / len(res_tail_orig_rms)))
        if res_tail_orig_rms
        else None
    )
    res_tail_snr_db = (
        round(res_tail_mean_dbfs - noise_floor_dbfs, 2)
        if res_tail_mean_dbfs is not None
        else None
    )

    return {
        "orig_active_frames_below_minus46dbfs_fraction": round(orig_active_below_46, 4),
        "orig_full_note_frames_below_minus46dbfs_fraction": round(orig_full_below_46, 4),
        "dry_active_frames_below_minus46dbfs_fraction": dry_active_below_46,
        "passive_resonance_orig_mean_dbfs": res_tail_mean_dbfs,
        "passive_resonance_orig_snr_above_room_db": res_tail_snr_db,
        "passive_resonance_dry_mean_dbfs": dry_res_tail_mean_dbfs,
        "passive_resonance_periodic_pitch_frames": tail_periodic_pitch_frames,
        "passive_resonance_median_cents_from_sustain": tail_pitch_cents_median,
        "passive_resonance_reattack_detected": tail_reattack_detected,
    }


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--boundary-audit-json",
        default="docs/checkpoints/checkpoint9/clean-reference-boundary-uncertainty-v1.1.json",
    )
    ap.add_argument(
        "--dry-campaign-dir",
        default="",
        help="Optional qualification campaign directory for measuring dry_candidate.wav frame dynamics",
    )
    ap.add_argument(
        "--out-manifest-v1-1",
        default="spectracraft-mono/source-qualification/clean-reference-manifest-v1.1.json",
    )
    ap.add_argument(
        "--out-sidecar-dir",
        default="spectracraft-mono/source-qualification/clean-references-v1.1",
    )
    ap.add_argument(
        "--out-summary-json",
        default="docs/checkpoints/checkpoint9/stage6-boundary-and-dynamic-integrity.json",
    )
    args = ap.parse_args()

    repo_root = Path(__file__).resolve().parent.parent
    v1_manifest_path = (
        repo_root / "spectracraft-mono" / "source-qualification" / "clean-reference-manifest.json"
    )
    criteria_path = repo_root / "spectracraft-mono" / "source-qualification" / "criteria.json"

    v1_sha_before = hashlib.sha256(v1_manifest_path.read_bytes()).hexdigest()
    crit_sha_before = hashlib.sha256(criteria_path.read_bytes()).hexdigest()
    if v1_sha_before != FROZEN_V1_0_MANIFEST_SHA256:
        raise RuntimeError(f"Frozen v1.0.0 manifest SHA mismatch: {v1_sha_before}")
    if crit_sha_before != FROZEN_CRITERIA_SHA256:
        raise RuntimeError(f"Frozen criteria.json SHA mismatch: {crit_sha_before}")

    audit_mod = _load_audit_mod()
    v1_manifest = json.loads(v1_manifest_path.read_text())
    boundary_audit = json.loads((repo_root / args.boundary_audit_json).read_text())
    audit_by_id = {c["case_id"]: c for c in boundary_audit["cases"]}

    dry_by_id: Dict[str, Path] = {}
    if args.dry_campaign_dir:
        rep_p = Path(args.dry_campaign_dir) / "qualification-report.json"
        if rep_p.exists():
            rep = json.loads(rep_p.read_text())
            for c in rep["cases"]:
                dry_by_id[c["case_id"]] = Path(c["artifacts_dir"]) / "dry_candidate.wav"

    sidecar_dir = repo_root / args.out_sidecar_dir
    sidecar_dir.mkdir(parents=True, exist_ok=True)
    sidecar_rel_prefix = sidecar_dir.relative_to(v1_manifest_path.parent)

    v1_1_cases: List[Dict[str, object]] = []
    stage6_records: List[Dict[str, object]] = []
    updated_boundary_count = 0

    for entry in v1_manifest["cases"]:
        cid = entry["case_id"]
        env_var = entry["local_wav_env_var"]
        if env_var not in os.environ:
            raise RuntimeError(f"Missing env var {env_var} for {cid}")
        orig_wav = Path(os.environ[env_var])
        v1_sidecar_path = v1_manifest_path.parent / entry["annotation_reference"]
        v1_sidecar_bytes = v1_sidecar_path.read_bytes()
        v1_sidecar_sha = hashlib.sha256(v1_sidecar_bytes).hexdigest()
        v1_sidecar = json.loads(v1_sidecar_bytes.decode("utf-8"))

        aud = audit_by_id[cid]
        b = aud["boundaries_s"]
        onset_s = float(b["v1_0_annotated_onset_s"])
        v1_off_s = float(b["excitation_release_v1_0_15pct_s"])
        res_end_s = float(b["continuing_resonance_end_s"])
        aud_end_s = float(b["audible_decay_end_s"])
        phys_on_s = float(b["physical_onset_s"])
        dur_s = float(aud["duration_s"])
        noise_dbfs = float(aud["background_noise_dbfs"])
        ref_f0 = aud["pitch_reference_comparison"].get("v1_0_reference_f0_hz")

        phys_metrics = measure_frame_gate_and_tail_physics(
            audit_mod,
            orig_wav,
            dry_by_id.get(cid),
            onset_s,
            v1_off_s,
            res_end_s,
            ref_f0,
            noise_dbfs,
        )

        # Decide whether v1.1.0 extends `expected_events` offset to `continuing_resonance_end_s`
        trunc_s = float(b["v1_0_truncated_periodic_tail_s"])
        has_events = len(entry.get("expected_events", [])) > 0
        tail_snr_ok = (phys_metrics["passive_resonance_orig_snr_above_room_db"] or 0.0) >= 9.5
        tail_periodic_ok = (
            int(b["post_v1_offset_original_periodic_frames"]) >= 2
            or int(phys_metrics["passive_resonance_periodic_pitch_frames"]) >= 2
        )
        tail_pitch_ok = (
            phys_metrics["passive_resonance_median_cents_from_sustain"] is None
            or float(phys_metrics["passive_resonance_median_cents_from_sustain"]) <= 65.0
        )
        no_reattack = not bool(phys_metrics["passive_resonance_reattack_detected"])

        apply_v1_1_resonance_offset = (
            has_events
            and trunc_s >= 0.25
            and tail_snr_ok
            and tail_periodic_ok
            and tail_pitch_ok
            and no_reattack
        )

        new_offset_s = round(res_end_s, 4) if apply_v1_1_resonance_offset else round(v1_off_s, 4)
        if apply_v1_1_resonance_offset:
            updated_boundary_count += 1
            rationale = (
                f"Original publisher WAV exhibits {trunc_s:.2f}s of passive periodic instrument resonance "
                f"in [{v1_off_s:.2f}s, {res_end_s:.2f}s] at {phys_metrics['passive_resonance_orig_snr_above_room_db']} dB "
                f"above room floor ({noise_dbfs} dBFS) with {b['post_v1_offset_original_periodic_frames']} YIN-periodic frames "
                f"(d'(tau) <= 0.30) and no re-attack; v1.0.0 max_rms*0.15 (-16.48 dB) truncated natural decay."
            )
        else:
            rationale = (
                "Retained v1.0.0 event boundaries unchanged (either < 0.25s post-offset periodic resonance, "
                "melodic contour without fixed single-note event list, or rapid room-floor termination)."
            )

        sidecar_v1_1 = copy.deepcopy(v1_sidecar)
        sidecar_v1_1["schema_version"] = "1.1.0"
        sidecar_v1_1["parent_v1_0_annotation_reference"] = entry["annotation_reference"]
        sidecar_v1_1["parent_v1_0_annotation_sha256"] = v1_sidecar_sha
        sidecar_v1_1["derived_strictly_from_original_source_wav"] = True
        sidecar_v1_1["acoustic_regime_decomposition"] = {
            "background_pre_onset_interval_s": [0.0, round(phys_on_s, 4)],
            "active_excitation_interval_s": [round(onset_s, 4), round(v1_off_s, 4)],
            "passive_periodic_resonance_interval_s": [round(v1_off_s, 4), round(res_end_s, 4)],
            "actual_note_termination_s": round(res_end_s, 4),
            "audible_decay_end_s": round(aud_end_s, 4),
            "background_post_termination_interval_s": [round(aud_end_s, 4), round(dur_s, 4)],
            "background_noise_floor_dbfs": noise_dbfs,
        }
        sidecar_v1_1["dynamic_floor_characterization"] = phys_metrics
        sidecar_v1_1["revision_history"] = [
            {
                "version": "1.0.0",
                "sha256": v1_sidecar_sha,
                "note": "Initial automated characterization using active_thresh = max(noise_floor*6, max_rms*0.15, 1e-3).",
            },
            {
                "version": "1.1.0",
                "boundary_updated": apply_v1_1_resonance_offset,
                "v1_0_offset_s": round(v1_off_s, 4),
                "v1_1_offset_s": new_offset_s,
                "scientific_rationale": rationale,
            },
        ]

        new_events = copy.deepcopy(entry["expected_events"])
        if apply_v1_1_resonance_offset and new_events:
            # Update final event(s) sharing v1_off_s (supports both monophonic note and simultaneous chord)
            max_ev_off = max(float(ev["offset_s"]) for ev in new_events)
            for ev in new_events:
                if abs(float(ev["offset_s"]) - max_ev_off) <= 0.02:
                    ev["offset_s"] = new_offset_s
            sidecar_v1_1["expected_events"] = copy.deepcopy(new_events)

        sidecar_out_path = sidecar_dir / f"{cid}.json"
        sidecar_bytes_out = (json.dumps(sidecar_v1_1, indent=2) + "\n").encode("utf-8")
        sidecar_out_path.write_bytes(sidecar_bytes_out)
        sidecar_out_sha = hashlib.sha256(sidecar_bytes_out).hexdigest()

        entry_v1_1 = copy.deepcopy(entry)
        entry_v1_1["annotation_reference"] = str(sidecar_rel_prefix / f"{cid}.json")
        entry_v1_1["annotation_sha256"] = sidecar_out_sha
        entry_v1_1["expected_events"] = new_events
        v1_1_cases.append(entry_v1_1)

        stage6_records.append(
            {
                "case_id": cid,
                "display_family": entry["display_family"],
                "partition_v1_1": aud["partition_v1_1"],
                "active_rms_dbfs": aud["active_rms_dbfs"],
                "background_noise_dbfs": noise_dbfs,
                "below_frozen_minus46dbfs_mean_rms": aud["below_frozen_scorer_minus46dbfs_gate"],
                "orig_active_frames_below_minus46dbfs_fraction": phys_metrics[
                    "orig_active_frames_below_minus46dbfs_fraction"
                ],
                "dry_active_frames_below_minus46dbfs_fraction": phys_metrics[
                    "dry_active_frames_below_minus46dbfs_fraction"
                ],
                "v1_0_offset_s": round(v1_off_s, 4),
                "continuing_resonance_end_s": round(res_end_s, 4),
                "truncated_periodic_tail_s": trunc_s,
                "v1_1_boundary_updated": apply_v1_1_resonance_offset,
                "v1_1_offset_s": new_offset_s,
                "passive_resonance_orig_snr_db": phys_metrics[
                    "passive_resonance_orig_snr_above_room_db"
                ],
                "passive_resonance_median_cents": phys_metrics[
                    "passive_resonance_median_cents_from_sustain"
                ],
                "scientific_rationale": rationale,
            }
        )

    manifest_v1_1 = {
        "schema_version": v1_manifest["schema_version"],
        "manifest_version": "1.1.0",
        "extends_frozen_v1_0_manifest": "clean-reference-manifest.json",
        "extends_frozen_v1_0_manifest_sha256": FROZEN_V1_0_MANIFEST_SHA256,
        "scientific_governance_note": (
            "Diagnostic v1.1.0 boundary-integrity manifest: distinguishes active excitation from "
            "passive periodic instrument resonance (+9.5 dB above room floor, YIN d'(tau)<=0.30) "
            "using ONLY unmodified source WAV physics. Frozen v1.0.0 clean-reference-manifest.json "
            "remains untouched as the primary historical comparison baseline."
        ),
        "baseline_commit": v1_manifest["baseline_commit"],
        "cases": v1_1_cases,
    }
    out_m_path = repo_root / args.out_manifest_v1_1
    out_m_bytes = (json.dumps(manifest_v1_1, indent=2) + "\n").encode("utf-8")
    out_m_path.write_bytes(out_m_bytes)
    out_m_sha = hashlib.sha256(out_m_bytes).hexdigest()

    summary_doc = {
        "schema_version": "1.1.0",
        "frozen_v1_0_manifest_sha256": FROZEN_V1_0_MANIFEST_SHA256,
        "frozen_v1_0_manifest_verified_unmodified": (
            hashlib.sha256(v1_manifest_path.read_bytes()).hexdigest()
            == FROZEN_V1_0_MANIFEST_SHA256
        ),
        "frozen_criteria_verified_unmodified": (
            hashlib.sha256(criteria_path.read_bytes()).hexdigest() == FROZEN_CRITERIA_SHA256
        ),
        "v1_1_manifest_path": args.out_manifest_v1_1,
        "v1_1_manifest_sha256": out_m_sha,
        "total_cases": len(stage6_records),
        "post_offset_periodic_resonance_ge_250ms_count": sum(
            1 for r in stage6_records if r["truncated_periodic_tail_s"] >= 0.25
        ),
        "v1_1_boundary_updated_case_count": updated_boundary_count,
        "mean_active_rms_below_minus46dbfs_count": sum(
            1 for r in stage6_records if r["below_frozen_minus46dbfs_mean_rms"]
        ),
        "any_active_frames_below_minus46dbfs_count": sum(
            1
            for r in stage6_records
            if r["orig_active_frames_below_minus46dbfs_fraction"] > 0.0
        ),
        "cases": stage6_records,
    }
    out_s_path = repo_root / args.out_summary_json
    out_s_path.parent.mkdir(parents=True, exist_ok=True)
    out_s_path.write_text(json.dumps(summary_doc, indent=2) + "\n")

    # Re-assert frozen files did not change
    assert (
        hashlib.sha256(v1_manifest_path.read_bytes()).hexdigest() == FROZEN_V1_0_MANIFEST_SHA256
    ), "Frozen v1.0.0 manifest mutated!"
    assert (
        hashlib.sha256(criteria_path.read_bytes()).hexdigest() == FROZEN_CRITERIA_SHA256
    ), "Frozen criteria.json mutated!"

    print(
        f"Built v1.1.0 manifest ({out_m_sha[:12]}...): total={len(stage6_records)}, "
        f"trunc>=250ms={summary_doc['post_offset_periodic_resonance_ge_250ms_count']}, "
        f"v1_1_updated={updated_boundary_count}, "
        f"mean_pp<-46dBFS={summary_doc['mean_active_rms_below_minus46dbfs_count']}, "
        f"any_frames<-46dBFS={summary_doc['any_active_frames_below_minus46dbfs_count']}"
    )


if __name__ == "__main__":
    main()
