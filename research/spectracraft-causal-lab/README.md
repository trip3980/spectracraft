# SpectraCraft Track B — Causal Acoustic Physics Lab

Isolated, zero-dependency Rust research crate (`publish = false`) implementing Studies 1–9
(Laws 1–24) causal acoustic physics, Constructive Vector Re-Bodying, the 5-family Multi-Instrument
Physical-Prior Registry, and the 7-Gate perceptual regression suite. Strictly isolated from
Track A (`spectracraft-mono/`) under `docs/bible/01_SPECTRACRAFT_BIBLE.md` Section 2 (Dual-Track
Isolation Law). Track A's `SOURCE-SHA256.json` (`72/72`) and lockfiles remain untouched.

## Crate Layout

| File | Scope |
| --- | --- |
| `src/lib.rs` | Core dispersion laws, pluck/pickup spatial combs, Empirical-Bayes shrinkage, `CoupledModalResonator`, `FormantBiquad`, `FourOntologySynth`, `CausalMode`, `ResidualDecision` (`NaN`-guarded residual injection, coupling validation, excitation, biquad, and mix). |
| `src/auditor.rs` | Milestone M2 cross-mode curvature & synchronous-edge auditor (`NaN`-filtered `median_inplace`, `floor_gate_open`, and `rank2_smooth_r2`). |
| `src/disentangle.rs` | Studies 1, 2 & 5 Huber-robust joint fixed-pickup vs. pluck-position disentanglement (`NaN`-filtered Huber loops). |
| `src/inpainting.rs` | Milestone M3 asymmetric NR-erosion classifier & bit-identical masked modal deficit inpainting (`NaN`-safe). |
| `src/passivity.rs` | Study 6 Discovery 4 coupled mechanical energy passivity auditor & vowel-formant ontology helper (`NaN`-safe smoothing and interpolation). |
| `src/frontier.rs` | Study 6 Laws 8–10: complex AR(3) phasor recurrence, Rayleigh `7.5158 dB` (`P98 - P50`, `> 15.0 dB` erosion) NR gate, heterodyned `45 Hz` zero-phase LP + `55 ms` Hann unit-phasor time-domain inpainting (`beta_NR = 0.48`), three-term viscoelastic damping (`sigma_{-1}/f_m + sigma_0 + sigma_1 m^{1.65}`), and convex-hull leverage shrinkage. |
| `src/study7.rs` | Study 7 Laws 11–14: multi-note two-way bridge drawdown tomography with OLS slope `kappa >= 0.25`, room `RT60 <= 2.50 s` thermodynamic gate (`3.2 * (60 / RT60) + 85.0 dB/s`), polyphonic complex ring-over subtraction, and centered DTFT (`win_len=512`) 2nd circular phase-smear isolator. |
| `src/study8.rs` | Study 8 Laws 15–17: Tikhonov-regularized intra-track sonority learner, 24-Bark (`20 Hz..15.5 kHz`) level-dependent sonority corridor (`+7.0 dB` lift floor, `50 ms` forward temporal masking + Terhardt ATH, SPL-adaptive upward slope, delayed bloom), and sub-masking coherent heterodyne phase recovery (`C_coh >= 0.38`). |
| `src/study9.rs` | Study 9 Laws 20–22 & Multi-Instrument Priors: continuous pluck tension-sag & dispersive carrier accumulation, upper-harmonic `PLV^3` (`m >= 7`) chorus suppression, `[0.45, 2.20]` organic polarization/breath envelope transfer, dynamic de-fizz cutoff (`1.15 * m_max * f0`), and typed 5-family Multi-Instrument Physical-Prior Registry (`Strings` frozen first per `SC-VALIDATE-01`, plus Meyer formant priors for `Winds`, `Brass`, `Keys`, and `Vocals`). |
| `src/vector_engine.rs` | Sections 13–16 (Laws 18, 19, 23, 24): auto-detected `50/60 Hz` Faraday transformer comb (`k=1..7`, overtone collision guard, `0.74 * f0_min` HP4, `380–570 Hz` boxiness relief), zero-phase first-order `VectorSonorityLayer` (`520 Hz` warmth, `1950 Hz` presence, `4.8–11.5 kHz` silk), Kendall/Gerzon 4-stage diffusive early air (`x_healed + 0.5 * v_mid`), pre-knee multi-harmonic organic tail extrapolation, and real-DSP 7-Gate perceptual audit suite. |
| `src/community_benchmark.rs` | Zero-dependency native Rust community benchmark runner verifying all 6 negative-control discoveries and 7 physical truth gates, and rendering the 3-stage audition WAV. |
| `src/pipeline.rs` | Unified Laws 6–14 causal orchestrator enforcing priority ordering and Law 9 NR-erosion lockout inside `MultiNotePhrase`. |
| `src/bin/causal-lab-cli.rs` | Zero-dependency standalone CLI (`verify [--out PATH.json]`, `render-four-ontology --out PATH.wav`, `audit-vector-layer [--out PATH.json]`, `community-benchmark [--out-dir DIR]`). |
| `tests/causal_lab_integration.rs` | External-API integration tests exercising public crate items, `NaN` resilience, Law 9+11 combined lockout, Study 8 Laws 15–17, Study 9 Laws 20–22 + multi-instrument priors, vector engine Laws 18–24, and native community benchmark. |

## Verbatim Archived Reference Scripts (Do Not Modify)

- `spectracraft_frontier_lab.py` — SHA-256 archived reference accompanying `docs/bible/04_SPECTRACRAFT_FRONTIER_DISCOVERY_ADDENDUM.md`.
- `spectracraft_study7_lab.py` — SHA-256 archived reference accompanying `docs/bible/05_SPECTRACRAFT_STUDY7_MULTINOTE_ROOM_POLYPHONY_AND_AI_SMEAR.md`.
  - **Known archived bug (preserved verbatim):** lines 18–19 contain a duplicate `OUT_DIR.mkdir(...)` and an undefined `INTER_DIR.mkdir(...)` that triggers `NameError` if executed unmodified. Use `verify_study7_laws_11_14.py` for clean pure-stdlib execution.
- `spectracraft_study8_sonority_lab.py` — SHA-256 archived reference accompanying `docs/bible/06_SPECTRACRAFT_STUDY8_PSYCHOACOUSTIC_SONORITY_AND_TRACK_LEARNING.md`.
- `spectracraft_study9_real_samples_lab.py` — SHA-256 archived reference accompanying `docs/bible/07_SPECTRACRAFT_STUDY9_REAL_SAMPLE_LIBRARY_WOOD_VS_KEYBOARD.md`.

## Pure-Stdlib Python Verification Proofs (15 Total)

All verification scripts use only Python 3 standard library modules (always run with `python3 -B`; pass `--out /tmp/...` or clean up generated `*-verification.json` outputs after local runs):

1. `verify_causal_physics_math.py`
2. `verify_m2_auditor.py`
3. `verify_m3_inpainting.py`
4. `verify_m4_four_ontology.py`
5. `verify_study1_5_disentangle.py`
6. `verify_laws_8_9_10.py`
7. `verify_discovery4_passivity.py`
8. `verify_unified_pipeline.py`
9. `verify_study7_laws_11_14.py`
10. `verify_study8_sonority_laws_15_to_17.py`
11. `verify_study9_real_samples_laws_20_to_22.py`
12. `verify_full_laws_6_to_14.py`
13. `verify_adversarial_edge_cases.py`
14. `verify_monte_carlo_laws_8_to_14.py` (1,400 deterministic trials = 200 × 7 laws; supports `--out <PATH>`)
15. `verify_property_invariants.py` (1,000 deterministic property & fuzz trials; supports `--out <PATH>`)

## Host & CI Commands

Automated in `.github/workflows/track-b-causal-lab.yml`:

```bash
cargo fmt --manifest-path research/spectracraft-causal-lab/Cargo.toml --all -- --check
cargo clippy --manifest-path research/spectracraft-causal-lab/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path research/spectracraft-causal-lab/Cargo.toml --locked
cargo run --manifest-path research/spectracraft-causal-lab/Cargo.toml --bin causal-lab-cli -- verify --out /tmp/causal-lab-cli-verify.json
cargo run --manifest-path research/spectracraft-causal-lab/Cargo.toml --bin causal-lab-cli -- audit-vector-layer --out /tmp/vector-layer-7gate.json
cargo run --manifest-path research/spectracraft-causal-lab/Cargo.toml --bin causal-lab-cli -- render-four-ontology --out /tmp/four-ontology.wav
cargo run --manifest-path research/spectracraft-causal-lab/Cargo.toml --bin causal-lab-cli -- community-benchmark --out-dir /tmp/community-showcase-out
```

## Honest Verification Boundaries (`NOT RUN` in Sandbox)

- `numpy` / `scipy` execution of verbatim archived scripts (`spectracraft_frontier_lab.py`, `spectracraft_study7_lab.py`, `spectracraft_study8_sonority_lab.py`, `spectracraft_study9_real_samples_lab.py`): **`NOT RUN`** locally (absent packages; `spectracraft_study7_lab.py` also preserves the historical `INTER_DIR` `NameError`).
- Real CC-BY-4.0 corpus WAV generalization (`/tmp/spectracraft-corpus/`, `CORPUS_FILES = 0`), perceptual human listening (`M5`), and Track A `V18`: **`NOT RUN`**.
