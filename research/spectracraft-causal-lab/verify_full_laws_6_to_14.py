#!/usr/bin/env python3
"""Pure-stdlib 10-scenario end-to-end proof for Track B Laws 6–14 orchestrator.

Mirrors `research/spectracraft-causal-lab/src/pipeline.rs::evaluate_full_laws_6_to_14`
directly with zero external dependencies (no numpy/scipy required).
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import verify_study7_laws_11_14 as s7  # noqa: E402
import verify_unified_pipeline as up  # noqa: E402


def evaluate_full_laws_6_to_14(
    *,
    context: str,
    mode: str,
    single_note_kwargs: dict | None = None,
    onset_lead_s: float = 0.0,
    room_broadband_db: list[float] | None = None,
    rt60_s: float = 0.5,
    hop_dt_s: float = 0.008,
    num_pitch_diverse_notes: int = 0,
    time_since_onset_s: float = 0.1,
    dtft_phase_roughness: list[float] | None = None,
    tomography_kwargs: dict | None = None,
) -> dict:
    if mode == "generative_instrument_design":
        return {
            "action": "preserve_untouched",
            "anechoic_bypassed": True,
            "allow_spectral_derooming": False,
        }

    if context == "polyphonic":
        poly = (
            "subtract_complex_state"
            if onset_lead_s >= s7.LAW13_MIN_PRE_ONSET_LEAD_S
            else "abstain_simultaneous_collision"
        )
        return {
            "action": (
                "apply_complex_ringover_subtraction"
                if poly == "subtract_complex_state"
                else "abstain_simultaneous_collision"
            ),
            "anechoic_bypassed": True,
            "polyphony_action": poly,
        }

    if context == "room_miked":
        dropout = s7.detect_post_mic_dropout(room_broadband_db or [], hop_dt_s, rt60_s)
        deroom_ok = num_pitch_diverse_notes >= s7.LAW12_MIN_DEROOMING_NOTES
        if dropout:
            action = (
                "modal_inpaint_deficit_only"
                if mode == "known_instrument"
                else "flag_ambiguous_no_auto_edit"
            )
        else:
            action = "preserve_untouched"
        return {
            "action": action,
            "anechoic_bypassed": True,
            "allow_spectral_derooming": deroom_ok,
            "room_dropout_detected": dropout,
        }

    if context == "electric_overdrive_or_pedal":
        if 0.0 <= time_since_onset_s <= s7.LAW14_PICK_SCRAPE_PROTECT_S:
            return {
                "action": "preserve_untouched",
                "anechoic_bypassed": True,
                "pick_scrape_protected": True,
                "neural_phase_smear": False,
            }
        rough = dtft_phase_roughness or []
        smear = bool(rough) and (sum(rough) / len(rough)) > s7.LAW14_MAX_PHASE_ROUGHNESS
        return {
            "action": "flag_neural_phase_smear_for_review" if smear else "preserve_untouched",
            "anechoic_bypassed": True,
            "pick_scrape_protected": False,
            "neural_phase_smear": smear,
        }

    if context == "multi_note_phrase" and tomography_kwargs is not None:
        tv = s7.classify_tomography(**tomography_kwargs)
        deroom_ok = num_pitch_diverse_notes >= s7.LAW12_MIN_DEROOMING_NOTES
        if tv == "artificial_shimmer_detected":
            action = (
                "additive_attenuate"
                if mode == "known_instrument"
                else "flag_ambiguous_no_auto_edit"
            )
        elif tv == "insufficient_context":
            base = up.evaluate_pipeline(**(single_note_kwargs or {}))
            return {
                "action": base["action"],
                "anechoic_bypassed": False,
                "allow_spectral_derooming": deroom_ok,
                "tomography_verdict": tv,
            }
        else:
            action = "preserve_untouched"
        return {
            "action": action,
            "anechoic_bypassed": True,
            "allow_spectral_derooming": deroom_ok,
            "tomography_verdict": tv,
        }

    base = up.evaluate_pipeline(**(single_note_kwargs or {}))
    return {
        "action": base["action"],
        "anechoic_bypassed": False,
        "allow_spectral_derooming": False,
        "single_note": base,
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--out",
        default="research/spectracraft-causal-lab/full-laws-6-to-14-verification.json",
    )
    args = parser.parse_args()

    import cmath
    import math

    clean_bins = [-40.0, -39.0, -38.0, -37.0, -36.0, -35.0, -34.0, -33.0]
    clean_room = [-20.0 - 0.12 * i for i in range(60)]
    drop_room = list(clean_room)
    for i in range(30, 34):
        drop_room[i] -= 18.0
    phasor_clean = [
        math.exp(-0.9 * (i * 0.008))
        + 0.85 * math.exp(-0.95 * (i * 0.008)) * cmath.exp(1j * (2.0 * math.pi * 3.5 * (i * 0.008) + 0.5))
        for i in range(48)
    ]
    drops_zero = [0.0] * 48
    passive_e = [math.exp(-0.04 * i) for i in range(32)]
    phys = [-12.0] * 24

    base_clean = dict(
        mode="known_instrument",
        off_harmonic_db=clean_bins,
        ridge_score=1.0,
        phasor=phasor_clean,
        drop_db=drops_zero,
        energy=passive_e,
        is_periodic=False,
        is_coupled_body=False,
        obs_db=phys,
        phys_db=phys,
        target_mode=4,
        m_max_anchor=8,
        sigma0_hat=1.8,
        sigma1_hat=0.05,
        alpha_prior=2.3,
    )

    freqs_stable = [350.0, 550.0, 840.0] * 6
    exp_e = [0.02, 0.05, 0.12, 0.25, 0.04, 0.18, 0.30, 0.09, 0.15]
    fake_obs = [0.30, 0.01, 0.22, 0.02, 0.28, 0.01, 0.03, 0.29, 0.01]
    prox = [0.05, 0.45, 0.62, 0.03]

    s1 = evaluate_full_laws_6_to_14(
        context="anechoic_single_note", mode="known_instrument", single_note_kwargs=base_clean
    )
    s2 = evaluate_full_laws_6_to_14(
        context="room_miked",
        mode="known_instrument",
        room_broadband_db=clean_room,
        rt60_s=0.5,
        hop_dt_s=0.008,
        num_pitch_diverse_notes=12,
    )
    s3 = evaluate_full_laws_6_to_14(
        context="room_miked",
        mode="known_instrument",
        room_broadband_db=drop_room,
        rt60_s=0.5,
        hop_dt_s=0.008,
        num_pitch_diverse_notes=4,
    )
    s4 = evaluate_full_laws_6_to_14(
        context="polyphonic", mode="known_instrument", onset_lead_s=0.180
    )
    s5 = evaluate_full_laws_6_to_14(
        context="polyphonic", mode="known_instrument", onset_lead_s=0.0
    )
    s6 = evaluate_full_laws_6_to_14(
        context="electric_overdrive_or_pedal",
        mode="known_instrument",
        time_since_onset_s=0.025,
        dtft_phase_roughness=[0.40, 0.42],
    )
    s7_od = evaluate_full_laws_6_to_14(
        context="electric_overdrive_or_pedal",
        mode="known_instrument",
        time_since_onset_s=0.120,
        dtft_phase_roughness=[0.0028, 0.0030, 0.0025, 0.0029],
    )
    s8_ai = evaluate_full_laws_6_to_14(
        context="electric_overdrive_or_pedal",
        mode="known_instrument",
        time_since_onset_s=0.120,
        dtft_phase_roughness=[0.24, 0.27, 0.26, 0.28],
    )
    s9_fake = evaluate_full_laws_6_to_14(
        context="multi_note_phrase",
        mode="known_instrument",
        num_pitch_diverse_notes=12,
        tomography_kwargs=dict(
            num_notes=12,
            max_shimmer_energy=0.30,
            shimmer_freqs_hz=freqs_stable,
            obs_energies=fake_obs,
            lorentz_expected=exp_e,
            string_decay_excess=[0.01, 0.02, -0.01, 0.0],
            resonance_proximities=prox,
        ),
    )
    s10_two_way = evaluate_full_laws_6_to_14(
        context="multi_note_phrase",
        mode="known_instrument",
        num_pitch_diverse_notes=12,
        tomography_kwargs=dict(
            num_notes=12,
            max_shimmer_energy=0.30,
            shimmer_freqs_hz=freqs_stable,
            obs_energies=exp_e,
            lorentz_expected=exp_e,
            string_decay_excess=[0.01, 0.65, 0.80, 0.02],
            resonance_proximities=prox,
        ),
    )
    s10_one_way = evaluate_full_laws_6_to_14(
        context="multi_note_phrase",
        mode="known_instrument",
        num_pitch_diverse_notes=12,
        tomography_kwargs=dict(
            num_notes=12,
            max_shimmer_energy=0.30,
            shimmer_freqs_hz=freqs_stable,
            obs_energies=exp_e,
            lorentz_expected=exp_e,
            string_decay_excess=[0.01, 0.02, -0.01, 0.0],
            resonance_proximities=prox,
        ),
    )

    checks = {
        "s1_anechoic_clean": s1["action"] == "preserve_untouched" and not s1["anechoic_bypassed"],
        "s2_room_vibrato_bypass": (
            s2["action"] == "preserve_untouched"
            and s2["anechoic_bypassed"]
            and s2["allow_spectral_derooming"]
        ),
        "s3_room_dropout_k4_blocked": (
            s3["action"] == "modal_inpaint_deficit_only"
            and s3["room_dropout_detected"] is True
            and not s3["allow_spectral_derooming"]
        ),
        "s4_polyphonic_staggered_180ms": s4["action"] == "apply_complex_ringover_subtraction",
        "s5_polyphonic_simultaneous_0ms": s5["action"] == "abstain_simultaneous_collision",
        "s6_pick_scrape_45ms_protected": (
            s6["action"] == "preserve_untouched" and s6["pick_scrape_protected"] is True
        ),
        "s7_tube_overdrive_preserved": (
            s7_od["action"] == "preserve_untouched" and s7_od["neural_phase_smear"] is False
        ),
        "s8_neural_smear_flagged": (
            s8_ai["action"] == "flag_neural_phase_smear_for_review"
            and s8_ai["neural_phase_smear"] is True
        ),
        "s9_tomography_cracks_fake_shimmer": (
            s9_fake["tomography_verdict"] == "artificial_shimmer_detected"
            and s9_fake["action"] == "additive_attenuate"
        ),
        "s10_two_way_vs_one_way_body": (
            s10_two_way["tomography_verdict"] == "two_way_mechanical_body_confirmed"
            and s10_one_way["tomography_verdict"] == "consistent_one_way_resonator"
            and s10_two_way["action"] == "preserve_untouched"
            and s10_one_way["action"] == "preserve_untouched"
        ),
    }

    payload = {
        "status": "PASS" if all(checks.values()) else "FAIL",
        "passed_count": sum(checks.values()),
        "total_checks": len(checks),
        "checks": checks,
        "scenarios": {
            "s1": s1,
            "s2": s2,
            "s3": s3,
            "s4": s4,
            "s5": s5,
            "s6": s6,
            "s7_od": s7_od,
            "s8_ai": s8_ai,
            "s9_fake": s9_fake,
            "s10_two_way": s10_two_way,
            "s10_one_way": s10_one_way,
        },
    }
    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"status": payload["status"], "checks": checks}, indent=2))
    return 0 if payload["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
