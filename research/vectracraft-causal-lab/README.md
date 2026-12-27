# VectraCraft Track B — Causal Acoustic Physics Lab (100% Pure Native Rust)

Isolated, zero-dependency Rust research crate (`publish = false`, licensed under `VCSAL-1.0` / `LicenseRef-VectraCraft-Source-Available-1.0`) implementing Studies 1–9 and Laws 1–34 causal acoustic physics, Constructive Vector Re-Bodying, WAV-free `.scvec v2`, four-trait 204-instrument Rosetta v2 contracts, reference-free `MirrorReceiptV2` perceptual auditing, FSST2-$W_2$ healing, and the perceptual regression suite. Strictly isolated from Track A (`crates/vc-core`, `crates/vc-reperform`, `vectracraft-mono`) under `.agents/AGENTS.md` and `docs/MATH_SPEC.md`.

## Crate Layout

| File | Scope |
| --- | --- |
| `src/lib.rs` | Core dispersion laws, pluck/pickup spatial combs, Empirical-Bayes shrinkage, `CoupledModalResonator` (O(M) Sherman–Morrison), `FormantBiquad`, `FourOntologySynth`, `CausalMode`, `ResidualDecision` (`NaN`-guarded residual injection, coupling validation, excitation, biquad, and mix). |
| `src/auditor.rs` | Milestone M2 cross-mode curvature & synchronous-edge auditor (`NaN`-filtered `median_inplace`, `floor_gate_open`, and `rank2_smooth_r2`). |
| `src/disentangle.rs` | Studies 1, 2 & 5 Huber-robust joint fixed-pickup vs. pluck-position disentanglement (`NaN`-filtered Huber loops). |
| `src/inpainting.rs` | Milestone M3 asymmetric NR-erosion classifier & bit-identical masked modal deficit inpainting (`NaN`-safe). |
| `src/passivity.rs` | Study 6 Discovery 4 coupled mechanical energy passivity auditor & vowel-formant ontology helper (`NaN`-safe smoothing and interpolation). |
| `src/frontier.rs` | Study 6 Laws 8–10: complex AR(3) phasor recurrence, Rayleigh `7.5158 dB` (`P98 - P50`, `> 15.0 dB` erosion) NR gate, heterodyned `45 Hz` zero-phase LP + `55 ms` Hann unit-phasor time-domain inpainting (`beta_NR = 0.48`), three-term viscoelastic damping (`sigma_{-1}/f_m + sigma_0 + sigma_1 m^{1.65}`), and convex-hull leverage shrinkage. |
| `src/study7.rs` | Study 7 Laws 11–14: multi-note two-way bridge drawdown tomography with OLS slope `kappa >= 0.25`, room `RT60 <= 2.50 s` thermodynamic gate (`3.2 * (60 / RT60) + 85.0 dB/s`), polyphonic complex ring-over subtraction, and centered DTFT (`win_len=512`) 2nd circular phase-smear isolator. |
| `src/study8.rs` | Study 8 Laws 15–17: Tikhonov-regularized intra-track sonority learner, 24-Bark (`20 Hz..15.5 kHz`) level-dependent sonority corridor (`+7.0 dB` lift floor, `50 ms` forward temporal masking + Terhardt ATH, SPL-adaptive upward slope, delayed bloom), and sub-masking coherent heterodyne phase recovery (`C_coh >= 0.38`). |
| `src/study9.rs` | Study 9 Laws 20–22 & Multi-Instrument Priors: continuous pluck tension-sag & dispersive carrier accumulation, upper-harmonic `PLV^3` (`m >= 7`) chorus suppression, `[0.45, 2.20]` organic polarization/breath envelope transfer, dynamic de-fizz cutoff (`1.15 * m_max * f0`), and typed 5-family Multi-Instrument Physical-Prior Registry (`Strings` frozen first, plus Meyer formant priors for `Winds`, `Brass`, `Keys`, and `Vocals`). |
| `src/vector_engine.rs` | Laws 18, 19, 23, 24: auto-detected `50/60 Hz` Faraday transformer comb (`k=1..7`, overtone collision guard, `0.74 * f0_min` HP4, `380–570 Hz` boxiness relief), zero-phase first-order `VectorSonorityLayer` (`520 Hz` warmth, `1950 Hz` presence, `4.8–11.5 kHz` silk), Kendall/Gerzon 4-stage diffusive early air (`x_healed + 0.5 * v_mid`), pre-knee multi-harmonic organic tail extrapolation, and real-DSP 7-Gate perceptual audit suite. |
| `src/community_benchmark.rs` | Zero-dependency native Rust community benchmark runner verifying all 6 negative-control discoveries and 7 physical truth gates, rendering `constructive_rebodying_audition_3stage.wav`, `COMMUNITY_7GATE_CERTIFICATE.json`, and `COMMUNITY_BENCHMARK_SUMMARY.md`. |
| `src/evolve_gate.rs` | `EVOLVE-BLOCK` 5-Stage Cascade Evaluator enforcing numerical finiteness, subnormal-free silence tails, Chebyshev equivalence, energy passivity, and Stage-4 perceptual gates. |
| `src/rosetta_v2_contract.rs` | Law 33 four-trait `RosettaAcousticContract` (excitation regime, body Q, noise coupling law, dispersion branching) across all 9 `RosettaFamily` archetypes / `CATALOG_204` priors. |
| `src/scvec_v2_engine.rs` | Laws 31–34 WAV-free `.scvec v2` Steffen-spline encoding on the exact `56,448,000 Hz` (`8–384 kHz`) LCM integer tick clock, dual-window `-92 dB` valley peeling, chirp-rotor synthesis, and `MirrorReceiptV2` auditing. |
| `src/real_recording_acoustic_guard_and_healer.rs` | Law 31/34 `PerceptualAcousticSanityAuditor`, passive 10-mode `PassiveSoundboardBodyCoupler`, and event-preserving `RealRecordingWassersteinHealer` (`FSST2` + 1-D Wasserstein barycenter). |
| `src/pipeline.rs` | Unified Laws 6–14 causal orchestrator enforcing priority ordering and Law 9 NR-erosion lockout inside `MultiNotePhrase`. |
| `src/bin/causal-lab-cli.rs` | Zero-dependency standalone CLI (`verify [--out PATH.json]`, `render-four-ontology --out PATH.wav`, `audit-vector-layer [--out PATH.json]`, `community-benchmark [--out-dir DIR]`). |
| `examples/reproduce_six_discoveries.rs` | Self-contained textbook-tier native Rust example verifying all 6 foundational discoveries and emitting `COMMUNITY_7GATE_CERTIFICATE.json`. |
| `tests/causal_lab_integration.rs` | External-API integration, adversarial boundary threshold, and 1,000-trial deterministic property/Monte-Carlo passivity & `NaN`-immunity test suite. |
| `tests/adversarial_scvec_rosetta_fuzz.rs` | Lane-2 adversarial fuzz suite (`#![forbid(unsafe_code)]`) probing `ScvecDocumentV2::decode_binary` (malformed/OOM/overflow/bit-flips + 2,000 xorshift mutations), all 9 `RosettaFamily` archetypes, `8–384 kHz` micro-buffers, `NaN`/`±Inf`, 10k coupler tail, and bit-exact healer exteriors. |
| `tests/adversarial_evolve_and_dsp_fuzz.rs` | Lane-2 adversarial fuzz suite #2 (`#![forbid(unsafe_code)]`) probing all 5 `evolve_gate.rs` challengers across `0`/`1`/`63`/`64`/`65`-sample chunk boundaries, `10,000`-sample silence tails, and `passivity`/`frontier`/`vector_engine` extreme/non-finite inputs. |
| `tests/adversarial_studies_and_pipeline_fuzz.rs` | Lane-2 adversarial fuzz suite #3 (`#![forbid(unsafe_code)]`) completing full Track B module coverage across `auditor`, `disentangle`, `inpainting`, `study7`, `study8`, `study9`, `lib.rs` core DSP, and `pipeline.rs` on empty, mismatched, zero, negative, and `NaN`/`±Inf` inputs. |

## Host & CI Commands (100% Pure Native Rust)

Automated in `.github/workflows/track-b-causal-lab.yml`:

```bash
cargo fmt --manifest-path research/vectracraft-causal-lab/Cargo.toml --all -- --check
cargo clippy --manifest-path research/vectracraft-causal-lab/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path research/vectracraft-causal-lab/Cargo.toml
cargo run --manifest-path research/vectracraft-causal-lab/Cargo.toml --bin causal-lab-cli -- verify --out /tmp/causal-lab-cli-verify.json
cargo run --manifest-path research/vectracraft-causal-lab/Cargo.toml --bin causal-lab-cli -- audit-vector-layer --out /tmp/vector-layer-7gate.json
cargo run --manifest-path research/vectracraft-causal-lab/Cargo.toml --bin causal-lab-cli -- render-four-ontology --out /tmp/four-ontology.wav
cargo run --manifest-path research/vectracraft-causal-lab/Cargo.toml --bin causal-lab-cli -- community-benchmark --out-dir /tmp/community-showcase-out
cargo run --manifest-path research/vectracraft-causal-lab/Cargo.toml --example reproduce_six_discoveries -- --out-dir /tmp/community-showcase-out
```

## Honest Verification Boundaries (`NOT RUN` in Sandbox)

- Real CC-BY-4.0 corpus WAV generalization (`/tmp/vectracraft-corpus/`, `CORPUS_FILES = 0`), perceptual human listening (`M5`), and Track A `V18`: **`NOT RUN`**.
