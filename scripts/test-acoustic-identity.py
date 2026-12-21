#!/usr/bin/env python3
"""Unit tests for scripts/measure-acoustic-identity.py (Phase 2 / Sections 6 & 7)."""

import importlib.util
import pathlib
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parent / "measure-acoustic-identity.py"
SPEC = importlib.util.spec_from_file_location("measure_acoustic_identity", SCRIPT)
MOD = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MOD)


class TestAcousticIdentityEvaluator(unittest.TestCase):
    def test_identical_signals_have_zero_spectral_and_harmonic_error(self):
        sr = 44100
        sig = MOD._synth_violin_controlled(
            sr, 1.2, 0.05, 1.15, 440.0, [(1, 1.0, 0.2), (2, 0.5, 0.3), (3, 0.25, 0.5)]
        )
        m = MOD.evaluate_reconstruction(sig, sig, sr, 440.0, 0.05, 1.15)
        self.assertEqual(m["mr_lsd_db"], 0.0)
        self.assertEqual(m["spectral_convergence"], 0.0)
        self.assertEqual(m["harmonic_amp_mae_db"], 0.0)
        self.assertEqual(m["harmonic_decay_mae_db_s"], 0.0)
        self.assertEqual(m["centroid_mae_hz"], 0.0)
        self.assertEqual(m["attack_10_90_err_ms"], 0.0)
        self.assertAlmostEqual(m["envelope_pearson_r"], 1.0, places=4)
        self.assertEqual(m["unintended_extra_harmonic_count"], 0)

    def test_controlled_violin_a_vs_b_experiment_proves_static_collapse_and_measured_separation(self):
        rep = MOD.run_controlled_experiment(None)
        self.assertTrue(rep["v04_cues_only_bit_identical"]["violin_a"])
        self.assertTrue(rep["v04_cues_only_bit_identical"]["violin_b"])
        # Static template gives identical timbre to both violins -> fails identity separation.
        self.assertFalse(rep["static_bowed_high_renderer"]["identity_preserved"])
        # Measured harmonic renderer preserves both violins' distinct identities and cuts LSD/MAE.
        self.assertTrue(rep["experimental_measured_harmonic_renderer"]["identity_preserved"])
        self.assertGreater(rep["improvement_summary"]["violin_a_lsd_reduction_db"], 3.0)
        self.assertGreater(rep["improvement_summary"]["violin_b_lsd_reduction_db"], 3.0)
        self.assertGreater(rep["improvement_summary"]["violin_a_harmonic_mae_reduction_db"], 5.0)
        self.assertGreater(rep["improvement_summary"]["violin_b_harmonic_mae_reduction_db"], 3.0)
        self.assertEqual(rep["perceptual_listening_status"], "NOT_RUN")

    def test_extra_upper_harmonic_is_detected(self):
        sr = 44100
        ref = MOD._synth_violin_controlled(sr, 1.2, 0.05, 1.15, 440.0, [(1, 1.0, 0.1), (2, 0.4, 0.1)])
        cand = MOD._synth_violin_controlled(
            sr, 1.2, 0.05, 1.15, 440.0, [(1, 1.0, 0.1), (2, 0.4, 0.1), (6, 0.35, 0.1), (7, 0.30, 0.1)]
        )
        m = MOD.evaluate_reconstruction(ref, cand, sr, 440.0, 0.05, 1.15)
        self.assertGreaterEqual(m["unintended_extra_harmonic_count"], 2)
        self.assertGreater(m["unintended_extra_harmonic_mean_db"], 10.0)


if __name__ == "__main__":
    unittest.main()
