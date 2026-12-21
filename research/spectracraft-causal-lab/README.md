# SpectraCraft Track B — Causal Acoustic Physics Lab

Isolated, zero-dependency Rust research crate (`publish = false`) implementing Study 1–7 causal
physics laws, coupled-modal synthesis, and adversarial safety gates. Strictly isolated from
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
| `src/frontier.rs` | Study 6 Laws 8–10: complex AR(3) phasor recurrence, Rayleigh `7.516 dB` (`P98 - P50`) NR gate (`NaN`-filtered), heterodyned modal inpainting (`beta <= 0.50`), convex-hull leverage shrinkage. |
| `src/study7.rs` | Study 7 Laws 11–14: multi-note body tomography (`NaN`-filtered), room `RT60` thermodynamic gate, polyphonic complex ring-over subtraction, centered DTFT (`win_len=512`) neural phase-smear auditor. |
| `src/study8.rs` | Study 8 Laws 15–17: self-supervised track-internal sonority learning, 24-Bark psychoacoustic sonority corridor (anti-mud upward-masking ceiling & delayed timbral bloom), sub-masking coherent heterodyne phase recovery, inaudibility tiers & stiff-string physical comb fallback. |
| `src/study9.rs` | Study 9 Laws 20–22: continuous pluck tension-sag & micro-pitch carrier locking, upper harmonic PLV^3 confidence gating, organic polarization/breath envelope transfer, zero-label excitation family classification, dynamic de-fizz cutoff at 1.15 * m_max * f0, and conservative high-register blend. |
| `src/vector_engine.rs` | Sections 13–16: Constructive Vector Layer ($V_{\text{mid}}$, $V_{\text{side}}$), Faraday transformer comb, Kendall/Gerzon 4-stage diffusive early air, organic tail extrapolation, and 7-gate physical audit suite. |
| `src/community_benchmark.rs` | Zero-dependency native Rust community benchmark runner verifying 6 negative controls and 7 truth gates, and rendering 3-stage audition WAV. |
| `src/pipeline.rs` | Unified Laws 6–14 causal orchestrator enforcing priority ordering and Law 9 NR-erosion lockout inside `MultiNotePhrase`. |
| `src/bin/causal-lab-cli.rs` | Zero-dependency standalone CLI (`verify [--out PATH.json]`, `render-four-ontology --out PATH.wav`, `audit-vector-layer`, `community-benchmark [--out-dir DIR]`). |
| `tests/causal_lab_integration.rs` | External-API integration tests exercising public crate items, `NaN` resilience, Law 9+11 combined lockout, Study 8 laws 15–17, Study 9 laws 20–22, vector engine laws 18–24, and native community benchmark. |

## Verbatim Archived Reference Scripts (Do Not Modify)

- `spectracraft_frontier_lab.py` — SHA-256 archived reference accompanying `docs/bible/04_SPECTRACRAFT_FRONTIER_DISCOVERY_ADDENDUM.md`.
- `spectracraft_study7_lab.py` — SHA-256 archived reference accompanying `docs/bible/05_SPECTRACRAFT_STUDY7_MULTINOTE_ROOM_POLYPHONY_AND_AI_SMEAR.md`.
  - **Known archived bug (preserved verbatim):** lines 18–19 contain a duplicate `OUT_DIR.mkdir(...)` and an undefined `INTER_DIR.mkdir(...)` that triggers `NameError` if executed unmodified. Use `verify_study7_laws_11_14.py` for clean pure-stdlib execution.
- `spectracraft_study8_sonority_lab.py` — SHA-256 archived reference accompanying `docs/bible/06_SPECTRACRAFT_STUDY8_PSYCHOACOUSTIC_SONORITY_AND_TRACK_LEARNING.md`.
- `spectracraft_study9_real_samples_lab.py` — SHA-256 archived reference accompanying `docs/bible/07_SPECTRACRAFT_STUDY9_REAL_SAMPLE_LIBRARY_WOOD_VS_KEYBOARD.md`.

## Pure-Stdlib Python Verification Proofs (15 Total)

All verification scripts use only Python 3 standard library modules (always run with `python3 -B`):

1. `verify_causal_physics_math.py` → `lab-math-verification.json`
2. `verify_m2_auditor.py` → `m2-auditor-verification.json`
3. `verify_m3_inpainting.py` → `m3-inpainting-verification.json`
4. `verify_m4_four_ontology.py` → `m4-four-ontology-verification.json`
5. `verify_study1_5_disentangle.py` → `study1-5-disentangle-verification.json`
6. `verify_laws_8_9_10.py` → `laws-8-9-10-verification.json`
7. `verify_discovery4_passivity.py` → `discovery4-passivity-verification.json`
8. `verify_unified_pipeline.py` → `unified-pipeline-verification.json`
9. `verify_study7_laws_11_14.py` → `study7-laws-11-14-verification.json`
10. `verify_study8_sonority_laws_15_to_17.py` → `study8-sonority-laws-15-17-verification.json`
11. `verify_study9_real_samples_laws_20_to_22.py` → `study9-real-samples-laws-20-22-verification.json`
12. `verify_full_laws_6_to_14.py` → `full-laws-6-to-14-verification.json`
13. `verify_adversarial_edge_cases.py` → `adversarial-edge-cases-verification.json`
14. `verify_monte_carlo_laws_8_to_14.py` → `monte-carlo-laws-8-to-14-verification.json` (1,400 deterministic trials = 200 × 7 laws)
15. `verify_property_invariants.py` → `property-invariants-verification.json` (1,000 deterministic property & fuzz trials)

## Host & CI Commands

Automated in `.github/workflows/track-b-causal-lab.yml`:

```bash
cargo fmt --manifest-path research/spectracraft-causal-lab/Cargo.toml -- --check
cargo clippy --manifest-path research/spectracraft-causal-lab/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path research/spectracraft-causal-lab/Cargo.toml --locked
cargo run --manifest-path research/spectracraft-causal-lab/Cargo.toml --release --bin causal-lab-cli -- verify --out /tmp/causal-lab-cli-verify.json
cargo run --manifest-path research/spectracraft-causal-lab/Cargo.toml --release --bin causal-lab-cli -- render-four-ontology --out /tmp/four-ontology.wav
cargo run --manifest-path research/spectracraft-causal-lab/Cargo.toml --release --bin causal-lab-cli -- community-benchmark --out-dir ./community-showcase-out
```

## Honest Verification Boundaries (`NOT RUN` in Sandbox)

- `rustc` / `cargo` / `cargo clippy` / `cargo fmt` / `cargo test`: **`NOT RUN`** locally (Rust toolchain absent in container; validated via static lexical/hygiene audit and queued in CI).
- `numpy` / `scipy` execution of verbatim `spectracraft_frontier_lab.py`, `spectracraft_study7_lab.py`, and `spectracraft_study8_sonority_lab.py`: **`NOT RUN`** locally (absent packages; `spectracraft_study7_lab.py` also contains the archived `INTER_DIR` `NameError`).
- Real corpus WAV tests (`/tmp/spectracraft-corpus/`), perceptual listening tests (`M5`), and Track A `V18`: **`NOT RUN`**.
