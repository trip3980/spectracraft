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
| `src/pipeline.rs` | Unified Laws 6–14 causal orchestrator enforcing priority ordering and Law 9 NR-erosion lockout inside `MultiNotePhrase`. |
| `src/bin/causal-lab-cli.rs` | Zero-dependency standalone CLI (`verify [--out PATH.json]`, `render-four-ontology --out PATH.wav`). |
| `tests/causal_lab_integration.rs` | External-API integration tests exercising public crate items, `NaN` resilience, Law 9+11 combined lockout, and free-decay passivity. |

## Verbatim Archived Reference Scripts (Do Not Modify)

- `spectracraft_frontier_lab.py` — SHA-256 archived reference accompanying `docs/bible/04_SPECTRACRAFT_FRONTIER_DISCOVERY_ADDENDUM.md`.
- `spectracraft_study7_lab.py` — SHA-256 archived reference accompanying `docs/bible/05_SPECTRACRAFT_STUDY7_MULTINOTE_ROOM_POLYPHONY_AND_AI_SMEAR.md`.
  - **Known archived bug (preserved verbatim):** lines 18–19 contain a duplicate `OUT_DIR.mkdir(...)` and an undefined `INTER_DIR.mkdir(...)` that triggers `NameError` if executed unmodified. Use `verify_study7_laws_11_14.py` for clean pure-stdlib execution.

## Pure-Stdlib Python Verification Proofs (13 Total)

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
10. `verify_full_laws_6_to_14.py` → `full-laws-6-to-14-verification.json`
11. `verify_adversarial_edge_cases.py` → `adversarial-edge-cases-verification.json`
12. `verify_monte_carlo_laws_8_to_14.py` → `monte-carlo-laws-8-to-14-verification.json` (1,400 deterministic trials = 200 × 7 laws)
13. `verify_property_invariants.py` → `property-invariants-verification.json` (1,000 deterministic property & fuzz trials)

## Host & CI Commands

Automated in `.github/workflows/track-b-causal-lab.yml`:

```bash
cargo fmt --manifest-path research/spectracraft-causal-lab/Cargo.toml -- --check
cargo clippy --manifest-path research/spectracraft-causal-lab/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path research/spectracraft-causal-lab/Cargo.toml --locked
cargo run --manifest-path research/spectracraft-causal-lab/Cargo.toml --release --bin causal-lab-cli -- verify --out /tmp/causal-lab-cli-verify.json
cargo run --manifest-path research/spectracraft-causal-lab/Cargo.toml --release --bin causal-lab-cli -- render-four-ontology --out /tmp/four-ontology.wav
```

## Honest Verification Boundaries (`NOT RUN` in Sandbox)

- `rustc` / `cargo` / `cargo clippy` / `cargo fmt` / `cargo test`: **`NOT RUN`** locally (Rust toolchain absent in container; validated via static lexical/hygiene audit and queued in CI).
- `numpy` / `scipy` execution of verbatim `spectracraft_frontier_lab.py` and `spectracraft_study7_lab.py`: **`NOT RUN`** locally (absent packages; `spectracraft_study7_lab.py` also contains the archived `INTER_DIR` `NameError`).
- Real corpus WAV tests (`/tmp/spectracraft-corpus/`), perceptual listening tests (`M5`), and Track A `V18`: **`NOT RUN`**.
