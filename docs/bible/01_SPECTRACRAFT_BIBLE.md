# The SpectraCraft Bible: Canonical Architecture, Governance & Scientific Constitution

**Document ID**: `01_SPECTRACRAFT_BIBLE.md`\
**Status**: Canonical Constitutional Specification (v2.0)\
**Scope**: `spectracraft-mono` Production Engine + SpectraCraft Causal Acoustic Physics & Synthesis Lab

## 1. Core Thesis & Mission

SpectraCraft is built on a foundational scientific premise: **a computer cannot reliably restore, separate, or invent expressive musical sound merely by modeling what a spectrogram looks like; it must model how and why the physical system produced that sound.**

Across thousands of controlled experiments on real electric guitar recordings and multi-instrument acoustic sources (violin, soprano, oboe, flute, trumpet, organ), artificial digital contamination and intentional musical expression repeatedly produced observations that are indistinguishable to surface-level spectral energy metrics. Resolving that ambiguity—and unlocking zero-recording physical instrument invention—requires representing sound through **physical cause**:

1. **Excitation** (where, how hard, and with what contact geometry energy enters the system)
2. **Modal Vibration & Dispersion** (how tension, mass, stiffness, bore geometry, and boundary conditions organize harmonic frequencies)
3. **Mechanical Coupling & Resonance** (how connected vibrating bodies exchange energy conservatively and dissipatively)
4. **Thermodynamic Damping & Conservation of Energy** (how energy decays irreversibly forward in time)
5. **Continuous Expressive Control** (how ongoing human gestures—pitch bends, vibrato, slides, re-picks, muting—modulate an already-vibrating persistent physical state)
6. **Observation & Equipment Transfer** (how pickups, microphones, rooms, and digital signal chains filter or corrupt the underlying physical state)

This single mathematical language supports three unified capabilities:

* **Restoration**: Audit physical consistency, preserve confidently measured performance invariants, and locally reconstruct only damaged or eroded acoustic components without stripping human expression.
* **Prediction**: Predict how coupled partials evolve under pitch bends, vibrato, changed excitation placement, or altered equipment.
* **Creation**: Design playable, physically passive instruments that have never been recorded (such as `Twin String` or cross-ontology hybrids combining cello string modes, glass resonance dispersion, piano hammer excitation, and vocal formant responsiveness) purely from coupled physical equations.

## 2. Dual-Track Isolation Law (Production vs. Causal Physics Lab)

SpectraCraft enforces an ironclad boundary between the verified production engine and experimental scientific modules.

| Attribute | Track A: Production Engine (`spectracraft-mono`) | Track B: Causal Acoustic Physics & Synthesis Lab |
| :--- | :--- | :--- |
| **Primary Location** | `spectracraft-mono/src/` & `source-qualification/` | `research/` or isolated feature-gated lab crate/modules |
| **DSP Modification Policy** | Frozen unless promoting a fully gated milestone | Rapid hypothesis testing with mandatory negative controls |
| **Integrity Hash Gate** | `spectracraft-mono/SOURCE-SHA256.json` (`70/70` match) | Independent reproducible scripts, seeds, and result checksums |
| **Baseline Contract** | `baseline-repeatability-v1.json` (8 protected clean slots, 40/40 fixtures) | Explicit comparison against naive, time-reversed, and mismatched baselines |
| **Rust Safety Standard** | Zero `.unwrap()` / `.expect()`, `clippy -D warnings`, offline locked builds | Deterministic fixed-seed math, passivity assertions, zero silent NaNs |

**Constitutional Rule**: No experimental discovery from Track B may alter any production DSP path in `spectracraft-mono` until it passes all promotion gates in `03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md`, including multi-instrument generalization, zero untouched-recording degradation, model-mismatch safety, and human listening validation.

## 3. Production Governance & Baseline Repeatability Contract

### 3.1 Protected Clean-Family Baseline Slots (`40/40` Fixtures)

All 8 verified clean-family baseline reports on disk are classified as `verified_protected` inside `spectracraft-mono/source-qualification/baseline-repeatability-v1.json`:

| Slot ID | Instrument / Family Scope | Fixture Count | Protection Status |
| :--- | :--- | ---: | :--- |
| `CSB-STR-01` | Clean Strings Slot 01 | 5 | `verified_protected` |
| `CSB-STR-02` | Clean Strings Slot 02 | 5 | `verified_protected` |
| `CSB-STR-03` | Clean Strings Slot 03 | 5 | `verified_protected` |
| `CSB-STR-04` | Clean Strings Slot 04 | 5 | `verified_protected` |
| `CSB-WND-01` | Clean Winds Slot 01 | 5 | `verified_protected` |
| `CSB-BRS-01` | Clean Brass Slot 01 | 5 | `verified_protected` |
| `CSB-KEY-01` | Clean Keys Slot 01 | 5 | `verified_protected` |
| `CSB-VOC-01` | Clean Vocal Slot 01 | 5 | `verified_protected` |
| `CSB-S6-ROOM-MIKED-TEMPLATE` | Step S6 Room-Miked Qualification Template | Template | `pending_not_verified` |

### 3.2 Two-Tier Repeatability CLI (`spectracraft-qa repeat-baseline`)

Implemented in `spectracraft-mono/src/baseline_repeatability.rs` (exported via `spectracraft-mono/src/lib.rs`) and wired in `spectracraft-mono/src/bin/spectracraft-qa.rs`:

* **CLI Signature**: `spectracraft-qa repeat-baseline --slot <SLOT|all> [--manifest PATH] [--corpus-dir DIR] [--json-out PATH]`
* **Tier 1 (Zero-Download Deterministic Physics + V04 Cues-Only Replay)**: Verifies manifest schema integrity, frozen contract SHA-256 digests, deterministic resonator physics invariants, and V04 cues-only replay repeatability without requiring external audio downloads.
* **Tier 2 (`--corpus-dir` Real-WAV SHA-256 Verification)**: Verifies cryptographic SHA-256 identity of real corpus WAV inputs and deterministic pipeline outputs against frozen slot contracts.

### 3.3 Container-Safe Build & Phase 1 Recovery Sequence

Whenever running in cloud/applet containers (such as Google AI Studio Build / Gemini Helium), Cargo must run single-job and non-incrementally so compilation never triggers `RPC::DEADLINE_EXCEEDED` or filesystem detachment:

1. Verify `baseline-repeatability-v1.json`, `src/baseline_repeatability.rs`, `src/lib.rs`, and `src/bin/spectracraft-qa.rs` are intact on disk.
2. Execute targeted unit tests first: `PATH="/tmp/cargo/bin:$PATH" CARGO_HOME=/tmp/cargo RUSTUP_HOME=/tmp/rustup CARGO_TARGET_DIR=/tmp/spectracraft-target CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo test --locked --offline -p spectracraft-mono --lib baseline_repeatability -- --nocapture`
3. Execute strict lint gate: `PATH="/tmp/cargo/bin:$PATH" CARGO_HOME=/tmp/cargo RUSTUP_HOME=/tmp/rustup CARGO_TARGET_DIR=/tmp/spectracraft-target CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo clippy --locked --offline -p spectracraft-mono --lib --bins --tests -- -D warnings`
4. Execute full slot repeatability audit: `PATH="/tmp/cargo/bin:$PATH" CARGO_HOME=/tmp/cargo RUSTUP_HOME=/tmp/rustup CARGO_TARGET_DIR=/tmp/spectracraft-target CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo run --locked --offline -p spectracraft-mono --bin spectracraft-qa -- repeat-baseline --slot all`
5. Reconcile rev 19 (40/40 clean baseline reports) + Phase 1 rev 20 repeatability outputs into `STATUS.json`, `RECALL.md`, `LIVING_ROADMAP.md`, and `AUDIT_PROGRESS.md`, refresh `spectracraft-mono/SOURCE-SHA256.json`, and run `npm run verify:manifest`.

## 4. The Four Orthogonal Measurement Dimensions

No code comment, JSON report, or user-facing summary may collapse these four dimensions into a single "pass/quality" score:

1. **`deterministic_repeatability`**: Does running the exact same code and inputs produce the exact same outputs and contract hashes? *(Proves engineering determinism; says nothing about sound quality.)*
2. **`acoustic_accuracy`**: What is the quantitative physical or signal error (harmonic error in dB, frequency prediction error in cents, pluck-position error in mm, waveform SNR in dB)? *(Proves mathematical fit on a test set; says nothing about human perception.)*
3. **`perceptual_fidelity`**: Do blind or structured human listening evaluations confirm naturalness, preserved musician expression, and absence of musical artifacts? *(Currently `UNVERIFIED` across Track B Python experiments; must be explicitly labeled as open until listening tests execute.)*
4. **`generalization`**: Does the estimator or restoration operator hold across unseen instruments, swapped pickups, room acoustics, microphones, and complex non-additive processing (such as digital noise reduction)? *(Must be tested explicitly with out-of-distribution negative controls.)*

## 5. Architectural Design Laws Derived from Experimental Falsification

Every design decision in SpectraCraft's next-generation causal engine is constrained by seven empirical discoveries established in Studies 1–5:

### Law 1: Persistent Physical State Over Frame-by-Frame Copying

Performance gestures (note timing, relative accents, bends, slides, vibrato, re-picks, ring-over) drive a persistent physical resonator state (such as the 19-mode persistent-state complex resonator in single-string modeling or the coupled two-system `Twin String` modal state). Pitch bends continuously shift modal frequencies $\omega_m(t)$ of an already-ringing complex phasor state without phase reset; re-picks inject fresh impulse momentum into existing modal vibration rather than overwriting prior energy.

### Law 2: Separate Musician Invariants from Equipment Invariants

A single recording mixes excitation geometry with pickup/microphone placement and signal-chain coloration. Disentanglement requires observing what **varies** across notes (pluck position $x_{p,k}$, pitch $f_{0,k}$, strike velocity $v_{0,k}$) versus what **remains constant** across a session (pickup coordinate $x_u$, coil configuration, mic/preamp transfer function $H_{\text{chain}}(\omega)$). Static mean subtraction must never be applied blindly without conditioning on pickup topology, because while it removes dual-pickup static comb interference (`32/96 -> 41/96`), it strips away single-pickup spatial-comb identification cues.

### Law 3: Fuse Static and Directed-Time Representations by Noise/Channel Regime

* **Directed harmonic trajectories** $\Delta \tilde{\mathbf{L}}(t)$ encode thermodynamic arrow-of-time gesture information (`103/240` forward vs. `30/240` reversed), are invariant to static EQ/harmonic coloration (`0/240` shifts), and strongly resist echo (`10/240` shifts vs. `84/240` static), making them the primary invariant for distorted/colored/reverberant channels.
* **Time-averaged harmonic profiles** $\bar{\mathbf{L}}$ suppress zero-mean additive broadband noise (`3/240` shifts vs. `27/240` trajectory shifts), making them the primary anchor in low-SNR noisy passages.
* Fusion weights must be driven dynamically by estimated harmonic SNR and channel coloration variance—never assuming estimator agreement equals ground-truth accuracy.

### Law 4: Detect Damage via Joint Energy-Phase-Physics Consistency, Never Amplitude Alone

Instantaneous missing energy fails (`0/96`). Detection must combine bidirectional energy excursion, phase-cycle prediction residual, noise-floor uncertainty gating (`0` false alarms on `720` fading sections), and **cross-mode physical consistency** (passivity, energy balance, and dispersion co-modulation) so periodic digital defects are separated from `3–4 Hz` intentional musical pulsation without blinding the detector to repeated glitches.

### Law 5: Match Reconstruction Physics to Contamination Mechanism

* **Isolated additive artifacts** (whistles, uncorrelated shimmers, moving narrowband tones) are repaired via high-precision out-of-manifold subtraction (`298/298` six-instrument wins; `208/208` guitar wins; `0/240` untouched altered).
* **Subtractive/multiplicative digital damage** (spectral-gating noise reduction, codec holes, packet loss) erodes true harmonic energy (`50/56` worsened under additive correction) and must be repaired via **phase-coherent physical modal inpainting**, never subtraction.

### Law 6: Explicit Causal Ontology Prior (`One Sound, Two Causes`)

Because an added coupled resonance can represent either contamination (`+16.4 dB` gain when removed) or an intentional instrument design property (destructive loss when removed), SpectraCraft must never apply autonomous "cleanup" without an explicit **Causal Mode / Instrument Prior**:

* `Mode::KnownInstrumentRestoration(InstrumentOntology)` — enforces physical bounds of the declared instrument (e.g., standard 6-string electric guitar without sympathetic strings).
* `Mode::ConservativeArtifactOnly` — touches only physically impossible phase/energy discontinuities that violate passivity ($d\mathcal{E}/dt > P_{\text{in}}$).
* `Mode::GenerativeInstrumentDesign(CoupledTopology)` — treats coupled secondary resonators and cross-ontology modal laws as first-class creative architecture.

### Law 7: Local Masked Conditional Shrinkage Over Complete Resynthesis

Under realistic physical model mismatch, complete signal resynthesis destroys untouched performance nuance (`118/120 -> 36/120 -> 6/120`), whereas local reconstruction conditioned on surviving harmonics degrades gracefully (`120/120 -> 84/120 -> 53/120`), and conservative partial shrinkage (`237/237` improved, `0` worsened) strictly outperforms full interpolation (`236/237` improved, `1` worsened). **Never overwrite confidently measured clean harmonics with imperfect model predictions.**

## 6. Scientific Honesty & Claims Discipline

Every prompt response, commit message, status ledger, and documentation update must uphold strict scientific accountability:

1. State sample sizes, dataset boundaries (e.g., "240 recordings from one guitar" vs. "6 orchestral/vocal sample classes"), and exact failure counts alongside every positive metric.
2. Always pair new estimators with **competing explanations and negative controls**:
   * Time-reversal control ($\mathcal{R}: t \mapsto T - t$)
   * Equipment-swap control (changing pickup/channel mid-evaluation)
   * Untouched-audio specificity control (`0` modifications target on clean recordings)
   * Periodic expression vs. periodic defect control (`3–4 Hz` modulation vs. repeated dropouts)
   * Physical model-mismatch stress test (exact vs. small vs. large parameter error)
   * Non-additive damage control (real digital noise-reduction processing)
3. Explicitly note when human listening tests, real-world AI-music artifact benchmarks, native Rust port parity, or broader scientific novelty remain unverified.