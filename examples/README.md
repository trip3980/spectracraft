# SpectraCraft Community Benchmarks & Examples

This directory provides community reproducibility scripts and negative-control benchmarks for the SpectraCraft physical acoustic engine and Constructive Vector Re-Bodying pipeline.

## Benchmark 1: Constructive Vector Re-Bodying Benchmark

Implements the six foundational negative-control benchmarks across the physical discoveries, audits the Seven Truth Gates (Section 16.1), and renders a 3-stage audition WAV (`constructive_rebodying_audition_3stage.wav`):
- **Stage 1**: Raw Input (thin dry synthetic/DI string)
- **Stage 2**: Constructively Re-Bodied (full wood soundboard + Kendall-Gerzon stereo air)
- **Stage 3**: Soloed Full-Range Vector Layer (isolated acoustic contribution)

### Dual-Execution: Native Rust or Standalone Python

#### 1. High-Performance Native Rust Execution (Recommended)
The complete benchmark and audio rendering pipeline is fully executable in native Rust in Track B (`research/spectracraft-causal-lab`):

```bash
# Run benchmark, truth gate audit, and WAV generation
cargo run --manifest-path research/spectracraft-causal-lab/Cargo.toml --bin causal-lab-cli -- community-benchmark --out-dir artifacts/track-b
```

Produces:
- `artifacts/community-benchmark-out/COMMUNITY_7GATE_CERTIFICATE.json`
- `artifacts/community-benchmark-out/COMMUNITY_BENCHMARK_SUMMARY.md`
- `artifacts/community-benchmark-out/constructive_rebodying_audition_3stage.wav`

#### 2. Standalone Python Standard Library Execution
For environments without a Rust toolchain, a standalone Python 3.8+ script requiring zero third-party dependencies (no numpy, no scipy; standard library only) is provided:

```bash
python3 examples/reproduce_constructive_vector_rebodying.py --out-dir artifacts/community-benchmark-out
```

---

## Benchmark 2: Textbook-Tier Code-Math-Proof Triplets

`examples/reproduce_six_discoveries.py` structures each of the six foundational physical acoustic discoveries as a self-contained **Problem Statement -> Closed-Form Equation -> Zero-Warning Runnable Function -> Deterministic Unit-Test Output** triplet:

```bash
python3 examples/reproduce_six_discoveries.py --out-dir artifacts/community-benchmark-out
```

Audits:
1. Two-Way Bridge Drawdown Tomography (Law 11)
2. Level-Dependent 24-Bark Occupied-Harmonic Sonority Corridor (Law 16)
3. Physics-Regularized Intra-Track Self-Supervised Learner (Law 15)
4. Constructive Vector Sum-and-Solo Orthogonality (Laws 19, 23, 24.4)
5. Complex AR(3), Convex-Hull Damping, Rayleigh 7.5158 dB Circuit-Breaker & 2nd Circular Phase (Laws 8, 9, 10, 14)
6. Faraday Mains-Comb Pre-Cleaning & Pre-Knee Multi-Harmonic Tail Extrapolation (Laws 18, 24)

Outputs `COMMUNITY_7GATE_CERTIFICATE.json` upon passing all tests.
