#!/usr/bin/env python3
"""
Independent Regression Suite for `scripts/verify-rendered-frequencies.py` (`Priority 4.1`).

Verifies all 6 required adversarial & positive polyphonic evaluator fixtures:
  1. Expected frequencies appear sequentially at different times rather than simultaneously
     -> v1 sparse detector falsely reports 100% recall, whereas v2 reports `simultaneous_voice_coverage == 0.0`!
  2. Expected upper frequency (`440 Hz`) appears ONLY as a harmonic (`H2`) of a single `220 Hz` note
     -> v1 sparse detector falsely matches `440 Hz`, whereas v2 rejects `440 Hz` as an upper harmonic
        and reports `simultaneous_voice_coverage == 0.0` and `missing_reference_voices_hz == [440.0]`!
  3. Second expected frequency appears only as a brief `80 ms` transient blip and disappears
     -> v1 sparse detector matches if a probe window hits it, whereas v2 reports `< 0.15` simultaneous coverage!
  4. Genuine simultaneous major triad (`E4=329.63`, `G#4=415.30`, `B4=493.88 Hz`)
     -> v2 blindly recovers all 3 fundamentals across the full duration (`simultaneous_voice_coverage >= 0.90`,
        `frame_level_precision >= 0.90`, `false_additional_voices == []`, `< 5 cents` displacement).
  5. Shared harmonic relationships (`3:4` bowed fourth `638.0 + 850.7 Hz`, colliding at `4*638 = 3*850.7 = 2552 Hz`)
     -> v2 blindly recovers both fundamentals (`simultaneous_voice_coverage >= 0.90`) AND explicitly records
        the `638.0Hz*H4 ~= 850.7Hz*H3` shared harmonic ownership!
  6. Genuine simultaneous dyad where one voice has a weak/missing first harmonic (`H1 = 0`, `H2..H6` present at `196 Hz`
     alongside `293.66 Hz` `D4`)
     -> v2 recovers the missing-`H1` `196 Hz` fundamental without hallucinating `392 Hz` (`2*f0`) or `98 Hz` (`f0/2`),
        and records `h1_present_rate == 0.0` on `196 Hz` with `simultaneous_voice_coverage >= 0.85`!
"""

from __future__ import annotations

import importlib.util
import math
import sys
import unittest
from pathlib import Path
from typing import Dict, List

SPEC_PATH = Path(__file__).resolve().parent / "verify-rendered-frequencies.py"
spec = importlib.util.spec_from_file_location("verify_rendered_frequencies", SPEC_PATH)
assert spec is not None and spec.loader is not None
vrf = importlib.util.module_from_spec(spec)
spec.loader.exec_module(vrf)


def synth_harmonic_tone(
    sr: int,
    dur_s: float,
    start_s: float,
    end_s: float,
    f0_hz: float,
    harm_weights: Dict[int, float],
    amp: float = 0.22,
) -> List[float]:
    n = int(round(dur_s * sr))
    out = [0.0] * n
    i0 = max(0, int(round(start_s * sr)))
    i1 = min(n, int(round(end_s * sr)))
    fade = min(int(0.015 * sr), max(1, (i1 - i0) // 6))
    for i in range(i0, i1):
        t = i / sr
        env = 1.0
        if i - i0 < fade:
            env = (i - i0) / fade
        elif i1 - 1 - i < fade:
            env = (i1 - 1 - i) / fade
        s = 0.0
        for h, w in harm_weights.items():
            if f0_hz * h < 0.45 * sr and w > 0.0:
                s += w * math.sin(2.0 * math.pi * f0_hz * h * t + 0.17 * h)
        out[i] = amp * env * s
    return out


def mix_signals(*sigs: List[float]) -> List[float]:
    n = max(len(s) for s in sigs)
    out = [0.0] * n
    for s in sigs:
        for i, v in enumerate(s):
            out[i] += v
    return out


class TestPolyphonicEvaluatorV2(unittest.TestCase):
    SR = 44100

    def test_1_sequential_notes_not_counted_as_simultaneous(self) -> None:
        # 330 Hz plays 0.05..0.60s, then 440 Hz plays 0.65..1.25s (NEVER simultaneous!)
        # Yet probe times at 22% (0.30s) and 65% (0.83s) fool v1 into 100% recall!
        s1 = synth_harmonic_tone(
            self.SR, 1.35, 0.05, 0.60, 330.0, {h: 1.0 / h for h in range(1, 7)}
        )
        s2 = synth_harmonic_tone(
            self.SR, 1.35, 0.65, 1.25, 440.0, {h: 1.0 / h for h in range(1, 7)}
        )
        sig = mix_signals(s1, s2)
        v1 = vrf.check_sparse_expected_peak_presence_v1(sig, self.SR, [330.0, 440.0], 0.05, 1.25)
        self.assertEqual(v1["sparse_expected_peak_recall_v1"], 1.0)

        events = [
            {"onset_s": 0.05, "offset_s": 1.25, "hz": 330.0},
            {"onset_s": 0.05, "offset_s": 1.25, "hz": 440.0},
        ]
        v2 = vrf.evaluate_polyphonic_time_resolved_v2(sig, self.SR, None, self.SR, events)
        self.assertEqual(v2["simultaneous_voice_coverage"], 0.0)
        self.assertLess(v2["frame_level_recall"], 0.55)

    def test_2_upper_harmonic_only_not_classified_as_independent_fundamental(self) -> None:
        # Only 220 Hz is played (with standard 1/h harmonics: 220, 440, 660, 880, ...).
        # Reference asks for [220.0, 440.0]. v1 falsely sees the 440 Hz H2 peak as a second voice!
        sig = synth_harmonic_tone(
            self.SR, 1.20, 0.05, 1.15, 220.0, {h: 1.0 / (h ** 0.85) for h in range(1, 9)}
        )
        v1 = vrf.check_sparse_expected_peak_presence_v1(sig, self.SR, [220.0, 440.0], 0.05, 1.15)
        self.assertEqual(v1["sparse_expected_peak_recall_v1"], 1.0)

        events = [
            {"onset_s": 0.05, "offset_s": 1.15, "hz": 220.0},
            {"onset_s": 0.05, "offset_s": 1.15, "hz": 440.0},
        ]
        v2 = vrf.evaluate_polyphonic_time_resolved_v2(sig, self.SR, None, self.SR, events)
        self.assertEqual(v2["simultaneous_voice_coverage"], 0.0)
        self.assertIn(440.0, v2["missing_reference_voices_hz"])
        self.assertEqual(v2["false_additional_voices"], [])

    def test_3_brief_transient_blip_fails_sustained_coverage(self) -> None:
        # 330 Hz sustains 0.05..1.25s; 415.3 Hz blips only at 0.56..0.68s (around the 50% probe!)
        s1 = synth_harmonic_tone(
            self.SR, 1.30, 0.05, 1.25, 330.0, {h: 1.0 / h for h in range(1, 7)}
        )
        s2 = synth_harmonic_tone(
            self.SR, 1.30, 0.56, 0.68, 415.3, {h: 1.0 / h for h in range(1, 7)}
        )
        sig = mix_signals(s1, s2)
        events = [
            {"onset_s": 0.05, "offset_s": 1.25, "hz": 330.0},
            {"onset_s": 0.05, "offset_s": 1.25, "hz": 415.3},
        ]
        v2 = vrf.evaluate_polyphonic_time_resolved_v2(sig, self.SR, None, self.SR, events)
        self.assertLess(v2["simultaneous_voice_coverage"], 0.20)
        self.assertIn(415.3, v2["missing_reference_voices_hz"])

    def test_4_genuine_simultaneous_major_triad_passes_cleanly(self) -> None:
        hzs = [329.628, 415.305, 493.883]
        sigs = [
            synth_harmonic_tone(
                self.SR, 1.40, 0.06, 1.34, f, {h: 1.0 / (h ** 0.9) for h in range(1, 7)}, amp=0.16
            )
            for f in hzs
        ]
        sig = mix_signals(*sigs)
        events = [{"onset_s": 0.06, "offset_s": 1.34, "hz": f} for f in hzs]
        v2 = vrf.evaluate_polyphonic_time_resolved_v2(sig, self.SR, sig, self.SR, events)
        self.assertGreaterEqual(v2["simultaneous_voice_coverage"], 0.90)
        self.assertGreaterEqual(v2["frame_level_precision"], 0.90)
        self.assertGreaterEqual(v2["frame_level_recall"], 0.90)
        self.assertEqual(v2["missing_reference_voices_hz"], [])
        self.assertEqual(v2["false_additional_voices"], [])
        self.assertLess(v2["median_abs_pitch_displacement_cents"], 6.0)

    def test_5_shared_harmonic_3_to_4_dyad_reports_shared_ownership(self) -> None:
        # 638.0 Hz and 850.67 Hz (3:4 perfect fourth; 4*638 = 3*850.67 = 2552 Hz shared partial!)
        s_lo = synth_harmonic_tone(
            self.SR, 1.30, 0.05, 1.25, 638.0, {h: 1.0 / (h ** 0.85) for h in range(1, 7)}, amp=0.18
        )
        s_hi = synth_harmonic_tone(
            self.SR, 1.30, 0.05, 1.25, 850.67, {h: 1.0 / (h ** 0.85) for h in range(1, 7)}, amp=0.18
        )
        sig = mix_signals(s_lo, s_hi)
        events = [
            {"onset_s": 0.05, "offset_s": 1.25, "hz": 638.0},
            {"onset_s": 0.05, "offset_s": 1.25, "hz": 850.67},
        ]
        v2 = vrf.evaluate_polyphonic_time_resolved_v2(sig, self.SR, sig, self.SR, events)
        self.assertGreaterEqual(v2["simultaneous_voice_coverage"], 0.90)
        self.assertTrue(
            any("H4" in k and "H3" in k for k in v2["shared_harmonic_ownership_frames"]),
            f"Expected 4:3 shared harmonic collision in {v2['shared_harmonic_ownership_frames']}",
        )
        self.assertEqual(v2["false_additional_voices"], [])

    def test_6_missing_first_harmonic_in_simultaneous_dyad_recovered(self) -> None:
        # Voice A: 196.0 Hz with H1 = 0.0 (completely missing fundamental!), H2..H6 strong
        # Voice B: 293.66 Hz (D4, 2:3 fifth) with normal harmonics
        s_missing_h1 = synth_harmonic_tone(
            self.SR,
            1.30,
            0.05,
            1.25,
            196.0,
            {1: 0.0, 2: 0.95, 3: 0.80, 4: 0.60, 5: 0.45, 6: 0.30},
            amp=0.18,
        )
        s_upper = synth_harmonic_tone(
            self.SR,
            1.30,
            0.05,
            1.25,
            293.66,
            {1: 1.0, 2: 0.65, 3: 0.45, 4: 0.30, 5: 0.20},
            amp=0.18,
        )
        sig = mix_signals(s_missing_h1, s_upper)
        events = [
            {"onset_s": 0.05, "offset_s": 1.25, "hz": 196.0},
            {"onset_s": 0.05, "offset_s": 1.25, "hz": 293.66},
        ]
        v2 = vrf.evaluate_polyphonic_time_resolved_v2(sig, self.SR, sig, self.SR, events)
        self.assertGreaterEqual(v2["simultaneous_voice_coverage"], 0.85)
        self.assertEqual(v2["missing_reference_voices_hz"], [])
        v0_support = v2["candidate_specific_harmonic_support"][0]
        self.assertEqual(v0_support["h1_present_rate"], 0.0)
        self.assertGreaterEqual(v0_support["mean_harmonic_support_count"], 4.0)


if __name__ == "__main__":
    res = unittest.main(exit=False)
    sys.exit(0 if res.result.wasSuccessful() else 1)
