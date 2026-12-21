#!/usr/bin/env python3
"""Unit tests for Phase 2 continuation dynamic harmonic evolution & texture recovery."""

from __future__ import annotations

import importlib.util
import json
import pathlib
import unittest

SCRIPT_DIR = pathlib.Path(__file__).resolve().parent
_p2_spec = importlib.util.spec_from_file_location("phase2_dynamic_harmonics", SCRIPT_DIR / "phase2_dynamic_harmonics.py")
p2 = importlib.util.module_from_spec(_p2_spec)
assert _p2_spec.loader is not None
_p2_spec.loader.exec_module(p2)


class TestPhase2DynamicHarmonics(unittest.TestCase):
    def test_energy_and_identity_are_mathematically_independent(self) -> None:
        rate = 44100
        partials = [(1, 1.0, 0.15), (2, 0.65, 0.22), (3, 0.35, 0.35), (4, 0.15, 0.55)]
        sig = p2.synth_instrument(rate, 1.0, 0.06, 0.92, 440.0, partials, atk_s=0.04, rel_s=0.05)
        cues = p2.analyze_dynamic_performance_cues(sig, rate, 440.0, 0.06, 0.92)
        full = p2.render_dynamic_performance(cues, len(sig), enable_texture=False, gain_scale=1.0)
        quiet = p2.render_dynamic_performance(cues, len(sig), enable_texture=False, gain_scale=0.25)

        h_full = p2.rev20.measure_harmonic_stats(full, rate, 440.0, 0.06, 0.92)["rel_amps"]
        h_quiet = p2.rev20.measure_harmonic_stats(quiet, rate, 440.0, 0.06, 0.92)["rel_amps"]
        for a, b in zip(h_full, h_quiet):
            if a > 0.02 or b > 0.02:
                self.assertAlmostEqual(a, b, delta=1e-4)

        # Swapping harmonic distribution must preserve global RMS envelope shape
        bright_h = [0.2, 0.3, 0.5, 0.6] + [0.0] * (int(cues["max_k"]) - 4)
        l2 = sum(v * v for v in bright_h) ** 0.5
        bright_h = [v / l2 for v in bright_h]
        swapped = p2.render_dynamic_performance(cues, len(sig), enable_texture=False, rel_h_override=bright_h)
        env_r = p2.rev20.pearson_r(p2.rev20.rms_envelope(full, rate), p2.rev20.rms_envelope(swapped, rate))
        self.assertGreater(env_r, 0.999)

    def test_pure_tone_adds_zero_fake_noise_and_noisy_tone_recovers_hnr(self) -> None:
        rate = 44100
        partials = [(1, 1.0, 0.12), (2, 0.5, 0.18), (3, 0.25, 0.25)]
        clean = p2.synth_instrument(rate, 1.2, 0.06, 1.12, 440.0, partials, noise_level=0.0)
        c_clean = p2.analyze_dynamic_performance_cues(clean, rate, 440.0, 0.06, 1.12)
        d_clean = p2.render_dynamic_performance(c_clean, len(clean), enable_texture=True)
        ev_clean = p2.evaluate_extended(clean, d_clean, rate, 440.0, 0.06, 1.12)
        self.assertLess(ev_clean["mr_lsd_db"], 1.0)
        self.assertLess(abs(ev_clean["hnr_delta_db"]), 0.5)
        self.assertLess(ev_clean["interior_decay_mae_db_s"], 0.1)
        self.assertGreater(ev_clean["envelope_pearson_r"], 0.999)

        noisy = p2.synth_instrument(rate, 1.2, 0.06, 1.12, 440.0, partials, noise_level=0.04)
        c_noisy = p2.analyze_dynamic_performance_cues(noisy, rate, 440.0, 0.06, 1.12)
        d_noisy = p2.render_dynamic_performance(c_noisy, len(noisy), enable_texture=True)
        ev_noisy = p2.evaluate_extended(noisy, d_noisy, rate, 440.0, 0.06, 1.12)
        # 1-pole 4-band shaped stochastic synthesis matches HNR within ~4.5 dB variance
        self.assertLess(abs(ev_noisy["hnr_delta_db"]), 4.5)
        self.assertGreater(ev_noisy["envelope_pearson_r"], 0.998)
        self.assertEqual(ev_noisy["unintended_extra_harmonic_count"], 0)

    def test_sustained_vs_free_decay_regime_and_v04_determinism(self) -> None:
        rate = 44100
        bowed = p2.synth_instrument(rate, 1.4, 0.06, 1.32, 440.0, [(1, 1.0, 0.10), (2, 0.6, 0.15)])
        plucked = p2.synth_instrument(rate, 1.4, 0.06, 1.32, 220.0, [(1, 1.0, 1.2), (2, 0.8, 1.8), (3, 0.5, 2.5)], atk_s=0.006)
        cb = p2.analyze_dynamic_performance_cues(bowed, rate, 440.0, 0.06, 1.32)
        cp = p2.analyze_dynamic_performance_cues(plucked, rate, 220.0, 0.06, 1.32)
        self.assertEqual(cb["excitation_regime"], "continuously_excited")
        self.assertEqual(cp["excitation_regime"], "free_decay")

        # V04 JSON round-trip determinism
        r1 = p2.render_dynamic_performance(cb, len(bowed), enable_texture=True)
        r2 = p2.render_dynamic_performance(json.loads(json.dumps(cb)), len(bowed), enable_texture=True)
        self.assertEqual(p2._sha256_floats(r1), p2._sha256_floats(r2))


if __name__ == "__main__":
    unittest.main()
