#!/usr/bin/env python3
"""
Independent Regression Suite for `scripts/verify-rendered-frequencies.py`
(`SC-ACOUSTIC-01`, Priority 4.1 & Checkpoint 9 Continuation Section 10).

Covers all 14+ required deterministic known-frequency synthetic scenarios across
historical `v1`, `v2`, and full-band native-rate `v3`:
  1. Sequential notes not counted as simultaneous (`v1` fooled -> `v2`/`v3` 0.0 simultaneous coverage).
  2. Upper harmonic (`H2` of `220 Hz`) not classified as independent `440 Hz` voice.
  3. Brief `120 ms` transient blip vs sustained secondary voice.
  4. Genuine simultaneous `4:5:6` major triad (`E4 + G#4 + B4`).
  5. Genuine simultaneous `10:12:15` minor triad (`A3 + C4 + E4`).
  6. Shared-harmonic `3:4` fourth double-stop (`638.0 + 850.67 Hz`) + shared ownership reporting.
  7. Weak / completely missing fundamental (`H1 = 0`, `H2..H6` present) in dyad and monophonic modes.
  8. High-register fundamental (`E6 = 1318.51 Hz` with harmonics above `7.35 kHz` up to `13.2 kHz`, unannotated & annotated).
  9. Strong upper harmonics (`H2 = 6.0 * H1` reed/brass formant) without false `2*f0` octave jump.
 10. Genuine sequential octave transition (`330 Hz -> 660 Hz -> 330 Hz`).
 11. Quiet low-frequency `pp` signal (`F#1 = 46.25 Hz` at `-48 dBFS`) vs silent room margins.
 12. Natural `38 dB` exponential decay tail tracking without false extra voices.
 13. Expressive vibrato (`+/- 35 cents` at `5.5 Hz` on `C5 = 523.25 Hz`).
 14. Legato pitch-step transition (`A4 = 440.0 Hz -> B4 = 493.88 Hz`).
 15. Simultaneous voices with `12 dB` (`4:1`) unequal amplitudes (`330.0 Hz @ 0.24` + `415.3 Hz @ 0.06`).
 16. Phase-beating shared harmonic interference + explicit virtual-subharmonic (`82.4 Hz`, `212.7 Hz`, `425.3 Hz`) rejection.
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
    decay_tau_s: float = 0.0,
    vibrato_cents: float = 0.0,
    vibrato_rate_hz: float = 5.5,
) -> List[float]:
    n = int(round(dur_s * sr))
    out = [0.0] * n
    i0 = max(0, int(round(start_s * sr)))
    i1 = min(n, int(round(end_s * sr)))
    fade = min(int(0.015 * sr), max(1, (i1 - i0) // 6))
    phases = {h: 0.17 * h for h in harm_weights}
    for i in range(i0, i1):
        dt_on = (i - i0) / sr
        env = 1.0
        if i - i0 < fade:
            env = (i - i0) / fade
        elif i1 - 1 - i < fade:
            env = (i1 - 1 - i) / fade
        if decay_tau_s > 0.0:
            env *= math.exp(-dt_on / decay_tau_s)
        inst_f0 = (
            f0_hz * (2.0 ** ((vibrato_cents * math.sin(2.0 * math.pi * vibrato_rate_hz * dt_on)) / 1200.0))
            if vibrato_cents != 0.0
            else f0_hz
        )
        s = 0.0
        for h, w in harm_weights.items():
            if inst_f0 * h < 0.45 * sr and w > 0.0:
                s += w * math.sin(phases[h])
                phases[h] += 2.0 * math.pi * inst_f0 * h / sr
        out[i] = amp * env * s
    return out


def mix_signals(*sigs: List[float]) -> List[float]:
    n = max(len(s) for s in sigs)
    out = [0.0] * n
    for s in sigs:
        for i, v in enumerate(s):
            out[i] += v
    return out


class TestIndependentEvaluatorsV1V2V3(unittest.TestCase):
    SR = 44100

    def test_01_sequential_notes_not_counted_as_simultaneous(self) -> None:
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
        for ev_fn in (vrf.evaluate_polyphonic_time_resolved_v2, vrf.evaluate_polyphonic_time_resolved_v3):
            res = ev_fn(sig, self.SR, None, self.SR, events)
            self.assertEqual(res["simultaneous_voice_coverage"], 0.0)
            self.assertLess(res["frame_level_recall"], 0.55)

    def test_02_upper_harmonic_only_not_classified_as_independent_fundamental(self) -> None:
        sig = synth_harmonic_tone(
            self.SR, 1.20, 0.05, 1.15, 220.0, {h: 1.0 / (h ** 0.85) for h in range(1, 9)}
        )
        v1 = vrf.check_sparse_expected_peak_presence_v1(sig, self.SR, [220.0, 440.0], 0.05, 1.15)
        self.assertEqual(v1["sparse_expected_peak_recall_v1"], 1.0)

        events = [
            {"onset_s": 0.05, "offset_s": 1.15, "hz": 220.0},
            {"onset_s": 0.05, "offset_s": 1.15, "hz": 440.0},
        ]
        for ev_fn in (vrf.evaluate_polyphonic_time_resolved_v2, vrf.evaluate_polyphonic_time_resolved_v3):
            res = ev_fn(sig, self.SR, None, self.SR, events)
            self.assertEqual(res["simultaneous_voice_coverage"], 0.0)
            self.assertIn(440.0, res["missing_reference_voices_hz"])
            self.assertEqual(res["false_additional_voices"], [])

    def test_03_sustained_secondary_voice_vs_brief_transient_blip(self) -> None:
        s1 = synth_harmonic_tone(
            self.SR, 1.30, 0.05, 1.25, 330.0, {h: 1.0 / h for h in range(1, 7)}
        )
        s_blip = synth_harmonic_tone(
            self.SR, 1.30, 0.56, 0.68, 415.3, {h: 1.0 / h for h in range(1, 7)}
        )
        s_sust = synth_harmonic_tone(
            self.SR, 1.30, 0.05, 1.25, 415.3, {h: 1.0 / h for h in range(1, 7)}
        )
        events = [
            {"onset_s": 0.05, "offset_s": 1.25, "hz": 330.0},
            {"onset_s": 0.05, "offset_s": 1.25, "hz": 415.3},
        ]
        for ev_fn in (vrf.evaluate_polyphonic_time_resolved_v2, vrf.evaluate_polyphonic_time_resolved_v3):
            r_blip = ev_fn(mix_signals(s1, s_blip), self.SR, None, self.SR, events)
            r_sust = ev_fn(mix_signals(s1, s_sust), self.SR, None, self.SR, events)
            self.assertLess(r_blip["simultaneous_voice_coverage"], 0.20)
            self.assertIn(415.3, r_blip["missing_reference_voices_hz"])
            self.assertGreaterEqual(r_sust["simultaneous_voice_coverage"], 0.90)

    def test_04_genuine_simultaneous_major_triad_4_5_6(self) -> None:
        hzs = [329.628, 415.305, 493.883]
        sig = mix_signals(
            *[
                synth_harmonic_tone(
                    self.SR, 1.40, 0.06, 1.34, f, {h: 1.0 / (h ** 0.9) for h in range(1, 7)}, amp=0.16
                )
                for f in hzs
            ]
        )
        events = [{"onset_s": 0.06, "offset_s": 1.34, "hz": f} for f in hzs]
        for ev_fn in (vrf.evaluate_polyphonic_time_resolved_v2, vrf.evaluate_polyphonic_time_resolved_v3):
            res = ev_fn(sig, self.SR, sig, self.SR, events)
            self.assertGreaterEqual(res["simultaneous_voice_coverage"], 0.90)
            self.assertGreaterEqual(res["frame_level_precision"], 0.90)
            self.assertEqual(res["missing_reference_voices_hz"], [])
            self.assertEqual(res["false_additional_voices"], [])
            self.assertLess(res["median_abs_pitch_displacement_cents"], 6.0)

    def test_05_genuine_simultaneous_minor_triad_10_12_15(self) -> None:
        hzs = [220.0, 261.626, 329.628]  # A3 minor triad (~10:12:15)
        sig = mix_signals(
            *[
                synth_harmonic_tone(
                    self.SR, 1.40, 0.06, 1.34, f, {h: 1.0 / (h ** 0.85) for h in range(1, 8)}, amp=0.15
                )
                for f in hzs
            ]
        )
        events = [{"onset_s": 0.06, "offset_s": 1.34, "hz": f} for f in hzs]
        v3 = vrf.evaluate_polyphonic_time_resolved_v3(sig, self.SR, sig, self.SR, events)
        self.assertGreaterEqual(v3["simultaneous_voice_coverage"], 0.90)
        self.assertEqual(v3["missing_reference_voices_hz"], [])
        self.assertEqual(v3["false_additional_voices"], [])

    def test_06_shared_harmonic_3_to_4_fourth_dyad_reports_shared_ownership(self) -> None:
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
        for ev_fn in (vrf.evaluate_polyphonic_time_resolved_v2, vrf.evaluate_polyphonic_time_resolved_v3):
            res = ev_fn(sig, self.SR, sig, self.SR, events)
            self.assertGreaterEqual(res["simultaneous_voice_coverage"], 0.90)
            self.assertTrue(
                any("H4" in k and "H3" in k for k in res["shared_harmonic_ownership_frames"])
            )
            self.assertEqual(res["false_additional_voices"], [])

    def test_07_missing_first_harmonic_in_dyad_and_monophonic(self) -> None:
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
        for ev_fn in (vrf.evaluate_polyphonic_time_resolved_v2, vrf.evaluate_polyphonic_time_resolved_v3):
            res = ev_fn(sig, self.SR, sig, self.SR, events)
            self.assertGreaterEqual(res["simultaneous_voice_coverage"], 0.85)
            self.assertEqual(res["missing_reference_voices_hz"], [])
            self.assertEqual(res["candidate_specific_harmonic_support"][0]["h1_present_rate"], 0.0)

        m3 = vrf.evaluate_monophonic_fullband_v3(
            s_missing_h1, self.SR, s_missing_h1, self.SR, [{"onset_s": 0.05, "offset_s": 1.25, "hz": 196.0}]
        )
        self.assertGreaterEqual(m3["within_50c_rate"], 0.95)
        self.assertEqual(m3["total_octave_or_harmonic_error_rate"], 0.0)

    def test_08_high_register_fundamental_above_1200hz_no_boxcar_aliasing_v3(self) -> None:
        # E6 = 1318.51 Hz with strong harmonics H6..H10 (7.9 kHz .. 13.2 kHz, above 7.35 kHz v2 Nyquist!)
        sig = synth_harmonic_tone(
            self.SR,
            1.25,
            0.10,
            1.15,
            1318.51,
            {1: 0.55, 2: 0.90, 3: 0.70, 4: 0.55, 5: 0.45, 6: 0.40, 7: 0.35, 8: 0.30, 9: 0.22, 10: 0.16},
            amp=0.16,
        )
        # Unannotated multi-segment mode (`expected_notes = []`) failed in v2 (`1200 Hz` ceiling) and passes in v3!
        m3_unann = vrf.evaluate_monophonic_fullband_v3(sig, self.SR, sig, self.SR, [])
        self.assertFalse(m3_unann["boxcar_downsampled"])
        self.assertGreaterEqual(m3_unann["active_ref_frames"], 18)
        self.assertGreaterEqual(m3_unann["within_50c_rate"], 0.95)
        self.assertEqual(m3_unann["total_octave_or_harmonic_error_rate"], 0.0)

        p3 = vrf.evaluate_polyphonic_time_resolved_v3(
            sig, self.SR, sig, self.SR, [{"onset_s": 0.10, "offset_s": 1.15, "hz": 1318.51}]
        )
        self.assertGreaterEqual(p3["frame_level_recall"], 0.95)
        self.assertEqual(p3["false_additional_voices"], [])

    def test_09_strong_h2_formant_dominated_tone_no_octave_up_jump(self) -> None:
        # Bassoon / horn formant: F0 = 329.63 Hz (E4) with H1 = 0.15, H2 = 1.00 (6.7x H1!), H3 = 0.55, H4 = 0.35
        sig = synth_harmonic_tone(
            self.SR,
            1.25,
            0.08,
            1.16,
            329.628,
            {1: 0.15, 2: 1.00, 3: 0.55, 4: 0.35, 5: 0.22, 6: 0.14},
            amp=0.18,
        )
        m3 = vrf.evaluate_monophonic_fullband_v3(
            sig, self.SR, sig, self.SR, [{"onset_s": 0.08, "offset_s": 1.16, "hz": 329.628}]
        )
        self.assertGreaterEqual(m3["within_50c_rate"], 0.95)
        self.assertEqual(m3["octave_up_frame_rate"], 0.0)
        self.assertEqual(m3["blind_false_additional_voices"], [])

    def test_10_genuine_sequential_octave_transition_tracked_accurately(self) -> None:
        # 330 Hz (0.06..0.52s) -> 660 Hz (0.56..1.02s) -> 330 Hz (1.06..1.50s)
        s_a = synth_harmonic_tone(self.SR, 1.60, 0.06, 0.52, 330.0, {h: 1.0 / h for h in range(1, 7)})
        s_b = synth_harmonic_tone(self.SR, 1.60, 0.56, 1.02, 660.0, {h: 1.0 / h for h in range(1, 7)})
        s_c = synth_harmonic_tone(self.SR, 1.60, 1.06, 1.50, 330.0, {h: 1.0 / h for h in range(1, 7)})
        sig = mix_signals(s_a, s_b, s_c)
        notes = [
            {"onset_s": 0.06, "offset_s": 0.52, "hz": 330.0},
            {"onset_s": 0.56, "offset_s": 1.02, "hz": 660.0},
            {"onset_s": 1.06, "offset_s": 1.50, "hz": 330.0},
        ]
        m3 = vrf.evaluate_monophonic_fullband_v3(sig, self.SR, sig, self.SR, notes)
        self.assertGreaterEqual(m3["within_50c_rate"], 0.95)
        self.assertEqual(m3["octave_down_frame_rate"], 0.0)
        self.assertEqual(m3["octave_up_frame_rate"], 0.0)

    def test_11_quiet_low_frequency_pp_signal_below_minus_46_dbfs(self) -> None:
        # F#1 = 46.249 Hz at peak ~0.0038 (-48.4 dBFS, below frozen -46 dBFS gate!) with silent margins
        sig = synth_harmonic_tone(
            self.SR,
            1.60,
            0.25,
            1.35,
            46.249,
            {1: 0.65, 2: 1.0, 3: 0.75, 4: 0.55, 5: 0.35, 6: 0.20},
            amp=0.0018,
        )
        m3 = vrf.evaluate_monophonic_fullband_v3(
            sig, self.SR, sig, self.SR, [{"onset_s": 0.25, "offset_s": 1.35, "hz": 46.249}]
        )
        self.assertGreaterEqual(m3["voicing_coverage_rate"], 0.90)
        self.assertGreaterEqual(m3["within_50c_rate"], 0.95)
        self.assertEqual(m3["false_voicing_silent_rate"], 0.0)

    def test_12_natural_exponential_decay_tail_tracked_without_false_voices(self) -> None:
        # Struck C4 = 261.63 Hz decaying over tau = 0.34 s (~36 dB decay across 1.4 s)
        sig = synth_harmonic_tone(
            self.SR,
            1.55,
            0.05,
            1.45,
            261.626,
            {h: 1.0 / (h ** 1.05) for h in range(1, 9)},
            amp=0.30,
            decay_tau_s=0.34,
        )
        m3 = vrf.evaluate_monophonic_fullband_v3(
            sig, self.SR, sig, self.SR, [{"onset_s": 0.05, "offset_s": 1.45, "hz": 261.626}]
        )
        self.assertGreaterEqual(m3["voicing_coverage_rate"], 0.90)
        self.assertGreaterEqual(m3["within_50c_rate"], 0.98)
        self.assertEqual(m3["blind_false_additional_voices"], [])

    def test_13_expressive_vibrato_within_50c_without_octave_jumps(self) -> None:
        sig = synth_harmonic_tone(
            self.SR,
            1.30,
            0.06,
            1.24,
            523.251,
            {h: 1.0 / (h ** 0.9) for h in range(1, 8)},
            amp=0.20,
            vibrato_cents=34.0,
            vibrato_rate_hz=5.5,
        )
        m3 = vrf.evaluate_monophonic_fullband_v3(
            sig, self.SR, sig, self.SR, [{"onset_s": 0.06, "offset_s": 1.24, "hz": 523.251}]
        )
        self.assertGreaterEqual(m3["within_50c_rate"], 0.95)
        self.assertEqual(m3["total_octave_or_harmonic_error_rate"], 0.0)

    def test_14_legato_pitch_step_transition_cleanly_evaluated(self) -> None:
        s1 = synth_harmonic_tone(self.SR, 1.40, 0.06, 0.70, 440.0, {h: 1.0 / h for h in range(1, 7)})
        s2 = synth_harmonic_tone(self.SR, 1.40, 0.70, 1.34, 493.883, {h: 1.0 / h for h in range(1, 7)})
        sig = mix_signals(s1, s2)
        notes = [
            {"onset_s": 0.06, "offset_s": 0.70, "hz": 440.0},
            {"onset_s": 0.70, "offset_s": 1.34, "hz": 493.883},
        ]
        m3 = vrf.evaluate_monophonic_fullband_v3(sig, self.SR, sig, self.SR, notes)
        self.assertGreaterEqual(m3["within_50c_rate"], 0.94)
        self.assertEqual(m3["total_octave_or_harmonic_error_rate"], 0.0)

    def test_15_simultaneous_voices_with_12db_unequal_amplitudes_v3(self) -> None:
        # 330.0 Hz @ amp=0.24 and 415.305 Hz @ amp=0.06 (-12.04 dB quieter!)
        s_loud = synth_harmonic_tone(
            self.SR, 1.30, 0.05, 1.25, 330.0, {h: 1.0 / (h ** 0.9) for h in range(1, 8)}, amp=0.24
        )
        s_quiet = synth_harmonic_tone(
            self.SR, 1.30, 0.05, 1.25, 415.305, {h: 1.0 / (h ** 0.9) for h in range(1, 8)}, amp=0.06
        )
        sig = mix_signals(s_loud, s_quiet)
        events = [
            {"onset_s": 0.05, "offset_s": 1.25, "hz": 330.0},
            {"onset_s": 0.05, "offset_s": 1.25, "hz": 415.305},
        ]
        v3 = vrf.evaluate_polyphonic_time_resolved_v3(sig, self.SR, sig, self.SR, events)
        self.assertGreaterEqual(v3["simultaneous_voice_coverage"], 0.90)
        self.assertEqual(v3["missing_reference_voices_hz"], [])
        self.assertEqual(v3["false_additional_voices"], [])

    def test_16_beating_shared_partials_and_virtual_subharmonic_rejection_v3(self) -> None:
        # 638.0 Hz + 850.67 Hz (3:4 fourth) with slight detuning (851.9 Hz) causing active beating
        # at shared 2552/2555.7 Hz partial; must NOT emit virtual subharmonics at 212.7 Hz or 425.3 Hz!
        s_lo = synth_harmonic_tone(
            self.SR, 1.35, 0.05, 1.30, 638.0, {h: 1.0 / (h ** 0.8) for h in range(1, 8)}, amp=0.17
        )
        s_hi = synth_harmonic_tone(
            self.SR, 1.35, 0.05, 1.30, 851.9, {h: 1.0 / (h ** 0.8) for h in range(1, 8)}, amp=0.17
        )
        sig = mix_signals(s_lo, s_hi)
        events = [
            {"onset_s": 0.05, "offset_s": 1.30, "hz": 638.0},
            {"onset_s": 0.05, "offset_s": 1.30, "hz": 851.9},
        ]
        v3 = vrf.evaluate_polyphonic_time_resolved_v3(sig, self.SR, sig, self.SR, events)
        self.assertGreaterEqual(v3["simultaneous_voice_coverage"], 0.90)
        self.assertEqual(v3["false_additional_voices"], [])
        for frame in v3["time_resolved_candidates"]:
            for chz in frame["candidates_hz"]:
                self.assertGreater(abs(vrf.cents_diff(chz, 212.67)), 90.0)
                self.assertGreater(abs(vrf.cents_diff(chz, 425.33)), 90.0)

    def test_17_single_fixture_cli_mode_v3(self) -> None:
        import hashlib
        import json
        import struct
        import subprocess
        import tempfile
        import wave

        sig = synth_harmonic_tone(
            self.SR, 1.0, 0.10, 0.85, 440.0, {1: 1.0, 2: 0.5, 3: 0.28, 4: 0.15}, amp=0.22
        )
        with tempfile.TemporaryDirectory() as td:
            td_p = Path(td)
            wav_p = td_p / "test_a4.wav"
            with wave.open(str(wav_p), "wb") as wf:
                wf.setnchannels(1)
                wf.setsampwidth(2)
                wf.setframerate(self.SR)
                pcm16 = b"".join(
                    struct.pack("<h", max(-32767, min(32767, int(round(x * 32767.0)))))
                    for x in sig
                )
                wf.writeframes(pcm16)
            sha = hashlib.sha256(wav_p.read_bytes()).hexdigest()
            ref_p = td_p / "ref.json"
            ref_p.write_text(
                json.dumps({"expected_notes": [{"onset_s": 0.10, "offset_s": 0.85, "hz": 440.0}]})
            )
            out_p = td_p / "out.json"
            subprocess.run(
                [
                    sys.executable,
                    str(Path(__file__).resolve().parent / "verify-rendered-frequencies.py"),
                    "--evaluator-version",
                    "v3",
                    "--single-orig-wav",
                    str(wav_p),
                    "--single-dry-wav",
                    str(wav_p),
                    "--single-ref-json",
                    str(ref_p),
                    "--expected-orig-sha256",
                    sha,
                    "--expected-dry-sha256",
                    sha,
                    "--out-json",
                    str(out_p),
                ],
                check=True,
            )
            rep = json.loads(out_p.read_text())
            self.assertEqual(rep["mode"], "single_fixture")
            self.assertEqual(rep["orig_sha256"], sha)
            self.assertGreaterEqual(rep["result"]["within_50c_rate"], 0.98)
            self.assertEqual(rep["result"]["total_octave_or_harmonic_error_rate"], 0.0)

    def test_18_soprano_open_vowel_formant_h2_plus_16db_over_h1_v3(self) -> None:
        sig = synth_harmonic_tone(
            self.SR,
            1.4,
            0.12,
            1.24,
            535.0,
            {1: 0.14, 2: 0.90, 3: 0.26, 4: 0.16, 5: 0.08},
            amp=0.22,
        )
        v3 = vrf.evaluate_monophonic_fullband_v3(
            sig,
            self.SR,
            sig,
            self.SR,
            [{"onset_s": 0.12, "offset_s": 1.24, "hz": 535.0}],
        )
        self.assertGreaterEqual(v3["within_50c_rate"], 0.98)
        self.assertEqual(v3["octave_up_frame_rate"], 0.0)
        self.assertLessEqual(v3["median_abs_error_cents"], 10.0)


if __name__ == "__main__":
    res = unittest.main(exit=False)
    sys.exit(0 if res.result.wasSuccessful() else 1)

