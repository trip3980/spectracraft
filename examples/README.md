# VectraCraft Community Benchmarks & Pure Native Rust Examples

VectraCraft enforces a **100% Pure Native Rust Policy** under `VCSAL-1.0` (`SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0`): all community benchmarks, closed-form physical acoustic proofs, and 7-Gate perceptual verification harnesses run as zero-dependency, panic-free compiled Rust targets inside `research/vectracraft-causal-lab`.

## Benchmark 1: Constructive Vector Re-Bodying Community Benchmark (`causal-lab-cli`)

Implements the six foundational negative-control benchmarks (Laws 8–24; see also Track B's `Laws 31–34` adversarial suites in `research/vectracraft-causal-lab/tests/`), audits the Seven Truth Gates (`docs/MATH_SPEC.md` Section 16.1), and renders a 3-stage audition WAV (`constructive_rebodying_audition_3stage.wav`):
- **Stage 1**: Raw Input (thin dry synthetic/DI string)
- **Stage 2**: Constructively Re-Bodied (full wood soundboard + Kendall/Gerzon diffusive stereo air)
- **Stage 3**: Soloed Full-Range Vector Layer (isolated acoustic contribution)

```bash
cargo run --manifest-path research/vectracraft-causal-lab/Cargo.toml \
  --bin causal-lab-cli -- community-benchmark \
  --out-dir artifacts/community-benchmark-out
```

Produces:
- `artifacts/community-benchmark-out/COMMUNITY_7GATE_CERTIFICATE.json`
- `artifacts/community-benchmark-out/COMMUNITY_BENCHMARK_SUMMARY.md`
- `artifacts/community-benchmark-out/constructive_rebodying_audition_3stage.wav`

---

## Benchmark 2: Textbook-Tier Code-Math-Proof Triplets (`reproduce_six_discoveries.rs`)

`research/vectracraft-causal-lab/examples/reproduce_six_discoveries.rs` structures each of the six foundational physical acoustic discoveries as a self-contained **Problem Statement -> Closed-Form Equation -> Zero-Warning Runnable Rust Function -> Deterministic Output** triplet under `VCSAL-1.0`:

```bash
cargo run --manifest-path research/vectracraft-causal-lab/Cargo.toml \
  --example reproduce_six_discoveries -- \
  --out-dir artifacts/community-benchmark-out
```

Audits:
1. Two-Way Bridge Drawdown Tomography (Law 11)
2. Level-Dependent 24-Bark Occupied-Harmonic Sonority Corridor (Law 16)
3. Physics-Regularized Intra-Track Self-Supervised Learner (Law 15)
4. Constructive Vector Sum-and-Solo Orthogonality (Laws 19, 23, 24.4)
5. Complex AR(3), Convex-Hull Damping, Rayleigh `7.5158 dB` Circuit-Breaker & 2nd Circular Phase (Laws 8, 9, 10, 14)
6. Faraday Mains-Comb Pre-Cleaning & Pre-Knee Multi-Harmonic Tail Extrapolation (Laws 18, 24)

---

## Track A Blind Multi-Event Bundle Replay (`vectracraft-qa`)

Verify fresh-process source-free `DynamicPerformanceBundle` replay, 9 negative schema/safety rejections, and 4-way (`static/dynamic x texture off/on`) synthetic controls directly via `vectracraft-qa`:

```bash
cargo run --locked -p vectracraft-mono --no-default-features --bin vectracraft-qa -- \
  verify-blind-bundle-replay --json-out artifacts/repeat-baseline/blind-bundle-replay.json
```
