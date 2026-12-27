# VectraCraft

[![License: VCSAL-1.0](https://img.shields.io/badge/License-VCSAL--1.0-blue.svg)](./LICENSE)

> **VectraCraft is a native Rust program only; no web or TypeScript surface is supported.** (See [`.agents/AGENTS.md`](./.agents/AGENTS.md) and [`docs/MATH_SPEC.md`](./docs/MATH_SPEC.md).)

**Start Here:** [User Guide & Studio Reference](docs/HELP.md) · [About VectraCraft & Scientific Lineage](docs/ABOUT.md)

A native Rust single-source audio workstation that regenerates a clean dry performance from a reference track, lets you surgically refine it, optionally places it in a chosen microphone and room environment, and exports standard audio/marker interchange bundles to external DAWs and audio editors.

Repository: <https://github.com/trip3980/vectracraft-vx>

## 🚪 Choose Your Entry Door

VectraCraft is designed with two clear paths depending on whether you are crafting music or researching acoustic DSP:

---

### Door 1: 🎸 Musician & Creator Quickstart

> **"Make my DI guitar and flat synthetic tracks sound like real wood, air, and room — with zero black-box AI artifacts, zero phase cancellation, and 100% human control."**

#### What is Constructive Vector Re-Bodying?
When you record an electric guitar via direct-injection (DI), track a budget piezo pickup, or generate synthetic plucks, the sound lacks physical body: the vibrating string exists, but the instrument's resonant wooden soundboard, internal air cavity, and room reflections were never captured.

Unlike neural audio models that hallucinate unpredictable textures or "remaster" your performance into a robotic mush, VectraCraft's **Constructive Vector Re-Bodying** applies exact physical acoustic equations:
- **Resonant Wood Soundboard ($V_{\text{mid}}$)**: Dynamically injects natural wooden cavity resonance and 520 Hz body warmth calibrated to your performance velocity without muddying the mix.
- **Diffusive Stereo Air ($V_{\text{side}}$)**: Spreads authentic 3D acoustic air using orthogonal Kendall/Gerzon all-pass diffusion, providing glorious stereo width that folds down to mono with **zero phase cancellation** (mathematically verified < $10^{-12}$).
- **Solo Vector Audition**: With one click, audition the *pure acoustic contribution* in isolation so you hear exactly what physical wood and room you added.

#### The Visual Truth Gauges
VectraCraft replaces ambiguous "AI confidence" bars with **Seven Physical Truth Gauges**:
- 🛡️ **Anti-Tin-Can Gauge**: Guarantees warm low-mid body energy so your track never sounds like a metallic tin can.
- 📐 **Mono-Compatibility Gauge**: Confirms bit-accurate phase safety in mono club/phone playback.
- ⚡ **Boundary Click Meter**: Ensures sample-accurate C1 continuity across edits without clicks or pops.
- 🎚️ **Mastering Headroom Meter**: Enforces calibrated loudness matching with preserved dynamic range.

#### Try the 3-Stage Audition Track
Hear the transformation immediately in your terminal or DAW using pure native Rust:
```sh
# Generate the 3-stage audition WAV (Raw DI -> Re-Bodied Wood -> Soloed Acoustic Vector)
cargo run --manifest-path research/vectracraft-causal-lab/Cargo.toml --bin causal-lab-cli -- community-benchmark --out-dir ./community-showcase-out
```
Open `./community-showcase-out/constructive_rebodying_audition_3stage.wav` to listen!

---

### Door 2: 🔬 Researcher & DDSP / DSP Engineer Reference

> **"Beyond Black-Box Neural Audio: Solving DDSP Pitch Divergence, Transfer Inversion, and Comb Filtering through Causal Acoustic Physics."**

VectraCraft bridges Google Magenta's Differentiable Digital Signal Processing (DDSP) line of inquiry into real-time, zero-hallucination causal physics:

1. **Failure of Pitch Trackers on Polyphony & Bleed $\to$ Deterministic Multi-Harmonic Tomography**:
   DDSP $f_0$ pitch estimators (CREPE/SPICE) catastrophically fail on microtonal bends, polyphony, and bleed. VectraCraft employs complex AR(3) phasor recurrence (`Law 8`) and two-way coupled string-bridge admittance tomography (`Law 11`) with closed-form analytic solutions.
2. **Single-Clip ML Divergence $\to$ Intra-Track Tikhonov Physical Self-Supervision**:
   Replaces fragile supervised neural training with self-supervised Tikhonov regularized physical residual learning (`Law 15`) achieving $< 1.0\text{ dB}$ MAE on sparse gapped clips without external corpora.
3. **One-Way EQ Filters $\to$ Bidirectional Bridge Decay-Drawdown**:
   Captures the non-linear double-exponential split and OLS decay-acceleration slope ($\kappa \ge 0.25$) between prompt attack and aftersound sustain (Weinreich 1977; `Law 11`).
4. **HAAS Delay Comb Filtering $\to$ 4-Stage Orthogonal Kendall/Gerzon Diffusive All-Pass Air**:
   Guarantees $\frac{1}{2}(L + R) \equiv x_{\text{healed}} + g_{\text{vec}} \cdot v_{\text{mid}}$ (`Laws 19, 23 & 24.4`; Section 14.3) with zero spectral comb notch attenuation ($< 10^{-12}$ mono downmix error).

5. **Unified Dual-Mode Acoustic Vector Architecture (`Laws 1–49` & Polyphonic Volume V)**:
   Unifies **Mode A: Constructive Vector Re-Bodying (`Laws 1–24`)**, **Mode B: Zero-Passthrough 3-Exposure HDR Gabor Peeling, Tandem Bezier Strokes, Rosetta Biharmonic Healing, DaVinci Log Grading & Anchor-Locked Multi-Pass Touch-Ups (`Laws 25–30`)**, **WAV-Free `.scvec v2` (`56,448,000 Hz` tick clock), Four-Trait Rosetta v2 & `MirrorReceiptV2` (`Laws 31–34`)**, **Open-Foundation `crates/vc-codec` (`VCSAL-1.0`), WKB Filter Baking, Jacobi–Anger FM Lowering, `1.38 MB` `RSB1` Swatches & Sub-Haas Four-Layer Triangulation (`Laws 35–44`)**, **Zero-Handle `0.381 ms` Wave-Image Mounting & Universal `-16.0 LUFS` Equal-Depth `24-Bit` Studio Canvas (`Laws 45–49`)**, and **Source-Agnostic `147.7x` Real-Time 4-Band Polyphonic Streaming, Optional Noise-Decoupled Upward Body Lift (`< 0.25 dB` reversible `VCS1MSB1` pocket), `17,960 B` `RSB2` 3-Stage 4-Band Healing (`+8.38 dB` over single-band), 24-Family Clean-Room Codec / `PendingUserOptIn` Library Auto-Discovery, and Non-Destructive Multi-Thousand-File Mirrored Vector Shadow Folders + Six-Container (`WAV/BW64/FLAC/AIFF/M4A/MP3`) Dual-Codec Archiving**.

#### Core Literature & Research Treatises
- **[`WHITEPAPER.md`](./WHITEPAPER.md)** — *From Constructive Vector Re-Bodying to Zero-Passthrough Acoustic Solids: Causal Instrument Physics, Cross-Domain Operators, and Real-Time Sound Grading* (Unified Technical White Paper covering Volumes I–V, `Laws 1–49`; Zenodo Monograph DOI `10.5281/zenodo.25549024`, Concept DOI `10.5281/zenodo.25549023`; embedded directly in GPUI Help Tab 6).
- **[`docs/POLYPHONIC_FULL_SONG_AND_HYBRID_DUAL_CODEC_WHITEPAPER.md`](./docs/POLYPHONIC_FULL_SONG_AND_HYBRID_DUAL_CODEC_WHITEPAPER.md)** — *From Single-Source Acoustic Vectors to Agnostic Polyphonic Masters: Zero-Phase Four-Band Streaming, Reversible Noise-Decoupled Dynamic Lift, and Non-Disruptive Hybrid Dual-Codec Containers*.
- **[`docs/FROM_GOOGLE_DDSP_TO_CONSTRUCTIVE_VECTOR_REBODYING.md`](./docs/FROM_GOOGLE_DDSP_TO_CONSTRUCTIVE_VECTOR_REBODYING.md)** — Technical bridge comparing DDSP neural bottlenecks against VectraCraft's physical solutions.
- **[`docs/MATH_SPEC.md`](./docs/MATH_SPEC.md)** — Rigorous mathematical formulations for `Laws 1–49`, six-container synchsafe/unsync carrier involution, shadow-tree bijection, and the perceptual QA suite.
- **[`docs/DISCOVERY_PROVENANCE.md`](./docs/DISCOVERY_PROVENANCE.md)** — Human-AI Co-Discovery methodology, empirical falsification ledger, and simulation history.
- **[`CITATION.cff`](./CITATION.cff)**, **[`LICENSE`](./LICENSE)** & **[`NOTICE`](./NOTICE)** — Canonical academic citation, `VCSAL-1.0` license, and attribution records.

#### One-Command Community Reproducibility Harness (100% Pure Native Rust)
Verify all 6 foundational discoveries, negative controls, and 7 physical truth gates in compiled Rust:
```sh
cargo run --manifest-path research/vectracraft-causal-lab/Cargo.toml --bin causal-lab-cli -- community-benchmark --out-dir ./community-showcase-out
cargo run --manifest-path research/vectracraft-causal-lab/Cargo.toml --example reproduce_six_discoveries -- --out-dir ./community-showcase-out
```
Emits:
- `COMMUNITY_7GATE_CERTIFICATE.json` (Machine-verified cryptographic pass certificate)
- `COMMUNITY_BENCHMARK_SUMMARY.md` (Human-readable verification report)
- `constructive_rebodying_audition_3stage.wav` (16-bit 44.1 kHz linear PCM stereo test audio)

#### Academic Citation
```bibtex
@software{vectracraft2026,
  author = {Sawin, Robert Malcolm, III},
  title = {VectraCraft: From Constructive Vector Re-Bodying to Polyphonic Wave-Image Solids (Laws 1--49)},
  year = {2026},
  publisher = {Zenodo / GitHub},
  doi = {10.5281/zenodo.25549024},
  url = {https://github.com/trip3980/vectracraft-vx}
}
```

---

## Authoritative Specification & Architecture Docs

- **[`.agents/AGENTS.md`](./.agents/AGENTS.md)** & **[`GEMINI.md`](./GEMINI.md)** — Canonical native-Rust governance, Four-Rung Peon-to-Kingpin Graduation Ladder (`Hydrogen -> Helium -> Neon -> Carbon`), warm multi-core build rules, and `VCSAL-1.0` policy.
- **[`docs/FLEET_BATON.json`](./docs/FLEET_BATON.json)** & **[`scripts/fleet-relay.mjs`](./scripts/fleet-relay.mjs)** — Machine-checked `537`-block (`400`-line) proof-of-reading patrol board, 3-tier defect queues, and `3×` zero-bug endpoint referee (`node scripts/fleet-relay.mjs status`).
- **[`docs/MATH_SPEC.md`](./docs/MATH_SPEC.md)** — Canonical acoustic mathematics (`Laws 1–49`, Volume V six-container involution, Sherman–Morrison solver, and perceptual QA inequalities).
- **[`STATE.json`](./STATE.json)** — Live workspace topology, `fleet_relay_and_depletion_protocol`, and 4-axis orthogonal verification ledger.
- **[`docs/CARBON_WORKSPACE_MAP.md`](./docs/CARBON_WORKSPACE_MAP.md)** — Line-range index for `> 1,500`-line monoliths, `Slice 4: crates/vc-qa` multi-wave blueprints, and twin-file drift report.
- **[`docs/HELIUM_SAFE_LANE_PROTOCOL.md`](./docs/HELIUM_SAFE_LANE_PROTOCOL.md)** — Four-Rung Peon-to-Kingpin Graduation Protocol (`Hydrogen -> Helium -> Neon -> Carbon`) and stop-and-handoff contract.
- **[`vectracraft-mono/source-qualification/PROTOCOL.md`](./vectracraft-mono/source-qualification/PROTOCOL.md)** — Recorded-source qualification protocol, versioned fixture manifest, frozen criteria, and generated 138-source coverage matrix.
- **[`PLATFORM.md`](./PLATFORM.md)** — Cross-platform shell architecture & GitHub CI matrix (sole native GPUI desktop for Windows/Linux/macOS, Tauri 2 mobile-only shell for Android/iOS, and GPUI-free `plugin-ffi` host).
- **[`PLUGIN_ARCHITECTURE.md`](./PLUGIN_ARCHITECTURE.md)** — UI-free `AudioPipelineEngine`, `DawPluginHost`, `PLUGIN_PARAMS`, zero-allocation `RealtimeStage5Processor`, C-ABI `--features plugin-ffi` (`include/vectracraft_plugin.h`), and thin DAW/editor interchange layer (`daw_bridge.rs`).
- **[`vectracraft-mono/DESIGN-CONTRACT.md`](./vectracraft-mono/DESIGN-CONTRACT.md)** — Historical dry-listening checklist & visual/audio separation notes; valid `Candidate` audition and stage export remain available without falsely claiming human listening approval.
- **[`CRAFT_LIBS_MAINTENANCE.md`](./CRAFT_LIBS_MAINTENANCE.md)** — Pinned `storytold/craft-libs` Git dependency policy and thin adapter isolation (`report_export.rs`, `settings_store.rs`, `update_manager.rs`).
- **[`docs/GPUI_INTEGRATION.md`](./docs/GPUI_INTEGRATION.md)** — Primary native GPUI desktop foundation (`apps/vectracraft-gpui/`), MSRV/workspace isolation, performance budgets, and verification ledger.
- **[`docs/audio-integration/README.md`](./docs/audio-integration/README.md)** — Native Rust audio integration specification (`SC-LIB-*`), phased implementation plan, dependency decisions, and verification matrix.
- **[`CONTRIBUTING.md`](./CONTRIBUTING.md)** & **[`SECURITY.md`](./SECURITY.md)** — Contributor verification workflow, invariant checklist, and private vulnerability reporting policy.
- **[`vectracraft-mono/THIRD-PARTY.md`](./vectracraft-mono/THIRD-PARTY.md)** — Third-party crate and reference attributions.

## Five-Stage Audio Pipeline

VectraCraft processes a single-source track in this fixed, ordered pipeline:

1. **Stage 1 — Dry Regeneration** *(always available, cached)*: Extracts performance shape cues and resynthesizes a completely dry signal using persistent-state physics, additive re-pick, and continuous pitch bends with newly synthesized samples only.
2. **Stage 2 — Surgical Region Editing** *(dry take only)*: Applies localized time-range or rectangular time+frequency marquee fixes to the cached dry take and blends them back with short crossfades. Audio outside the selection remains bit-identical.
3. **Stage 3 — Optional Microphone** *(off / bypassed by default)*: Applies virtual microphone model, polar pattern, position, and aim to the dry take.
4. **Stage 4 — Optional Space / Room** *(off / bypassed by default)*: Applies room dimensions, 6-face surface absorption profiles, and air temperature reflections.
5. **Stage 5 — Optional Plugin Slot** *(off / bypassed by default)*: Applies optional post-capture processing (`GentleEq`, `SoftDynamics`, `NoiseControl`, `PhaseLimiter`) before final output.

## Protected Invariants (Must Stay Intact)

Any packaging, UI, or DAW-interchange work **must** preserve these core guarantees:

- **Stage 1 physics unchanged**: Persistent-state physics, additive re-pick, and continuous-bend behavior remain strictly intact.
- **Zero original PCM in Stage 1–5 outputs**: Regenerated stages never blend original PCM, source phase, or copied residuals into processed outputs.
- **Blind Before/After reporting isolation**: Before and After analyzers inspect only their own single WAV input; comparison summaries are computed strictly from numeric deltas.
- **Thin `craft-libs` adapters**: All `17` headless pure-Rust `storytold/craft-libs` crates (`craft-pdf`, `craft-atomic`, `craft-docpath`, `craft-naming`, `craft-audio`, `craft-media`, `craft-sf2`, `craft-sniff`, `craft-zip`, `craft-settings`, etc., pinned to explicit commit `4557d965` in `Cargo.lock`) stay isolated behind explicit workspace feature gates (`multi-codec`) and thin adapters (`report_export.rs`, `settings_store.rs`, `update_manager.rs`).
- **Independent stage bypass & display isolation**: Optional stages (3–5) default to bypassed (bit-identical to dry), and visual navigation/zooming never alters audio or render fingerprints.

## Workspace Layout

```text
.
├── Cargo.toml                         # Root Rust workspace (members: vc-codec, vc-core, vc-reperform, vc-instruments, vc-qa, vectracraft-mono; exclude: apps/vectracraft-gpui, src-tauri, research/vectracraft-causal-lab)
├── Cargo.lock                         # Headless workspace lockfile (strictly GPUI-free via SC-WORKSPACE-01)
├── crates/
│   ├── vc-codec/                      # Open-foundation (MIT OR Apache-2.0) VCS1/VCS1MSB1 codec, 6-container Dual-Codec (WAV/BW64/FLAC/AIFF/M4A/MP3), 4-band streamer & zero-handle wave-image mount
│   ├── vc-core/                       # Acyclic core DSP, SHA-256 digests, attack/continuation primitives
│   ├── vc-reperform/                  # Stage 1–2 physics, .scvec v2, 4-layer triangulation, equal-depth 24-bit canvas & upward body lift
│   ├── vc-instruments/                # 204-instrument RSB2 bank, 972-mic catalog, 24-codec/opt-in library auto-discovery & non-destructive batch shadow-folder mirror
│   └── vc-qa/                         # Perceptual metrics, vector auditing & research diagnostics
├── include/
│   └── vectracraft_plugin.h          # C99/C++11 ABI header for VST3, AUv3, AAX, CLAP, and JUCE DAW plugin bridges
├── apps/vectracraft-gpui/            # Sole Native GPUI Desktop Workstation (Windows/Linux/macOS; standalone manifest in exclude, Rust 1.100.0)
├── research/vectracraft-causal-lab/  # Isolated Track B Causal Acoustic Physics & Two-Lane Breakthrough Proving Ground (Laws 1–49 + evolve_gate.rs; standalone workspace)
├── package.json                       # Zero-dependency Cargo & SOURCE-SHA256.json task helper scripts (no web or TypeScript build)
├── src-tauri/                         # Tauri 2 mobile-only packaging shell (Android & iOS; excluded from root Cargo workspace)
│   ├── Cargo.toml                     # Standalone crate linking vectracraft-mono (default-features = false)
│   ├── tauri.conf.json                # Mobile bundle config
│   ├── mobile-shell/                  # Minimal static mobile placeholder shell (interactive mobile UI unfinished; zero TypeScript/React/Express)
│   ├── capabilities/default.json      # Tauri 2 ACL permissions
│   ├── icons/                         # App icons (32x32, 128x128, 512x512)
│   └── src/                           # Thin Rust IPC bridge (lib.rs with mobile_entry_point + main.rs)
└── vectracraft-mono/                 # Native Rust DSP core, DAW plugin host, CLI, and QA engine
    ├── src/
    │   ├── lib.rs                     # Core DSP library & module exports
    │   ├── pipeline.rs                # 5-stage pipeline, AudioPipelineEngine, EngineStateSnapshot
    │   ├── plugin_host.rs             # DawPluginHost, PLUGIN_PARAMS (22 params), RealtimeStage5Processor, opt-in plugin-ffi
    │   ├── app_session.rs             # Framework-neutral session, project save/load, provenance, Undo/Redo, EngineStateSnapshot bridge
    │   ├── session_ledger.rs          # Disk-backed multi-revision ledger & all-or-nothing restore contract
    │   ├── daw_bridge.rs              # Thin DAW/editor interchange layer (Audition, Logic Pro, DAW, SoundCraft)
    │   ├── technical_report.rs        # Blind Before/After analyzer & stacked comparison plots
    │   ├── report_export.rs           # Thin adapter for craft-pdf, craft-docx, craft-midi & craft-atomic
    │   ├── settings_store.rs          # Thin adapter for craft-settings (config.toml)
    │   ├── update_manager.rs          # Non-blocking launch update check & 3-choice verification flow
    │   ├── platform.rs                # OS abstraction layer
    │   ├── main.rs                    # `vectracraft-mono` CLI
    │   └── bin/
    │       └── vectracraft-qa.rs     # `vectracraft-qa` verification, reporting & DAW export CLI
    └── tests/                         # Integration, invariant, sweep & solo-instrument verification suites
```

---

## Required Toolchains

| Target | Required Toolchains & System SDKs |
| --- | --- |
| **Core Rust CLI / QA / DAW Plugin Host** | **Rust 1.95+** (`rustup`, `cargo`, `rustfmt`, `clippy`). Zero Python, FFmpeg, or UI runtime dependencies. |
| **Native GPUI Desktop (Sole Native Desktop)** (`apps/vectracraft-gpui`) | **Rust 1.100.0** (pinned in `apps/vectracraft-gpui/rust-toolchain.toml`); on Linux: `pkg-config`, `libasound2-dev`, `libx11-dev`, `libxcb-*`, `libxkbcommon-*`, `libgl1-mesa-dev`, `libfontconfig1-dev`, `libwayland-dev`, `libvulkan-dev`, `libgtk-3-dev`; on Windows: Visual Studio C++ Build Tools; on macOS: Xcode Command Line Tools. |
| **Tauri 2 Mobile (iOS)** | macOS host, **Xcode 15+**, CocoaPods (`brew install cocoapods`), Tauri 2 CLI (`cargo install tauri-cli --version "^2"`), Rust targets `aarch64-apple-ios` & `aarch64-apple-ios-sim`, Apple Developer Team ID for device signing. |
| **Tauri 2 Mobile (Android)** | **Android Studio**, Android SDK (API 26+), Android NDK (`NDK_HOME`), Java 17 (`JAVA_HOME`), Tauri 2 CLI, Rust targets `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`, keystore for release signing. |

---

## Build Commands by Platform Target

### 1. Core Rust Binaries (CLI & QA)

```sh
cargo build --release --locked
```

This produces `target/release/vectracraft-mono` and `target/release/vectracraft-qa`.

### 2. Native Desktop Workstation (`apps/vectracraft-gpui` via GPUI — Sole Native Desktop)

VectraCraft's sole native desktop workstation is `apps/vectracraft-gpui/` (Linux, Windows, macOS). `apps/vectracraft-gpui/` is isolated in root `[workspace] exclude` (pinned to Rust `1.100.0` via `apps/vectracraft-gpui/rust-toolchain.toml`) so the root headless `Cargo.lock`, mobile targets (`src-tauri/`), and DAW plugin hosts stay strictly GPUI-free (`SC-WORKSPACE-01`). It links `vectracraft-mono` (`playback`, `dialogs`), `vc-reperform`, and `vc-instruments` directly by path, sharing `AppSession`, native project save/reopen (`.scproj` / `project.json`), background worker pool (`JobRunner`), spectrogram tile cache, `rodio` playback clock, blind PDF/DOCX/Markdown reports, and DAW bundle exports:

```sh
# Check, test, run, or build the native GPUI desktop workstation (Rust 1.100.0)
cargo check --manifest-path apps/vectracraft-gpui/Cargo.toml
cargo test --manifest-path apps/vectracraft-gpui/Cargo.toml
cargo run --manifest-path apps/vectracraft-gpui/Cargo.toml -- [optional-input.wav]
cargo build --release --manifest-path apps/vectracraft-gpui/Cargo.toml
```

> **Packaging note:** `vectracraft-gpui` outputs standalone native executables (`apps/vectracraft-gpui/target/release/vectracraft-gpui`). Use platform packagers (`cargo-deb`, `cargo-packager`, `cargo-bundle`, Inno Setup / WiX) for distributable desktop installers.

See [`docs/GPUI_INTEGRATION.md`](./docs/GPUI_INTEGRATION.md) for MSRV reconciliation, pinned Zed revision details, performance budgets, and verification ledger.

### 3. DAW Plugin Host & C-ABI FFI Surface (`vectracraft-mono --features plugin-ffi`)

For **VST3**, **AU / AUv3**, **AAX**, **CLAP**, and **JUCE** plugin wrappers, `vectracraft-mono::plugin_host` exposes `DawPluginHost`, `PluginDescriptor`, the 22-parameter `PLUGIN_PARAMS` automation table, the zero-allocation `RealtimeStage5Processor` (with PDC `latency_samples()`) and Law-29 vector stem block mixer, and the opt-in C99/C++11 FFI (`include/vectracraft_plugin.h`):

```sh
cargo check --locked -p vectracraft-mono --lib --no-default-features --features plugin-ffi
cargo test --locked -p vectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host
```

See [`PLUGIN_ARCHITECTURE.md`](./PLUGIN_ARCHITECTURE.md) for full lifecycle mapping, ARA2 vs. real-time callback boundaries, and C-ABI symbol contracts. Compiled `.vst3`/`.component`/`.aaxplugin`/`.clap` bundles are external SDK targets and are not committed binaries.

### 4. Tauri 2 Mobile Shell (iOS & Android — Mobile-Only)

`src-tauri/` remains excluded from the root Cargo workspace (`exclude = ["src-tauri"]`) and serves as VectraCraft's **mobile-only** packaging backend for iOS and Android over `vectracraft-mono` (`default-features = false`, GPUI-free). Desktop builds use native GPUI (`apps/vectracraft-gpui`). `src-tauri/src/lib.rs` wires the Stage 1–5 workstation IPC commands directly in native Rust (`#[cfg_attr(mobile, tauri::mobile_entry_point)]`) backed by `vectracraft_mono::session_ledger::RevisionLedger`, with a strict CSP (`src-tauri/tauri.conf.json`), least-privilege capability (`src-tauri/capabilities/default.json`), and Rust-owned `ScopedHandleRegistry` (`tauri-media://<id>`). Note: `src-tauri/mobile-shell/index.html` is currently a static packaging placeholder — interactive mobile controls and signed Android/iOS device runs remain unfinished (`NOT RUN`). Signing identities / keystores are intentionally not committed.

```sh
# iOS (macOS + Xcode 15+ + CocoaPods required)
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cargo tauri ios init
cargo tauri ios dev          # Simulator / connected device
cargo tauri ios build        # IPA / Xcode archive (configure Apple Team ID in Xcode or tauri.conf.json)

# Android (Android SDK API 26+ + Android NDK + Java 17 required)
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo tauri android init
cargo tauri android dev      # Emulator / connected device
cargo tauri android build    # APK / AAB (configure release keystore before Play Store distribution)
```

### 5. Installer & Platform Build Status (Source Tree vs. Local Host / CI)

| Package / Target | Status | Output / Requirement |
| --- | --- | --- |
| **Core CLI / QA** (`vectracraft-mono`, `vectracraft-qa`) | **Built from source** | `cargo build --release --locked` outputs `target/release/vectracraft-mono` & `target/release/vectracraft-qa` (installers/packages are not committed to Git) |
| **Native GPUI Desktop** (Linux / Windows / macOS) | **Local host / CI** | Requires Rust `1.100.0` + OS graphics/audio headers; verified via `.github/workflows/desktop-ci.yml` (`native-gpui-desktop`) |
| **Tauri 2 Mobile** (`.ipa`, `.apk`/`.aab`) | **Local host / CI** | Requires macOS + Xcode (iOS) or Android SDK/NDK + Java 17 (Android) + Rust targets + Tauri 2 CLI (`mobile-core-cross-check` & `tauri-check` run in CI) |

---

## Audio-Editor & DAW Interchange Layer

VectraCraft includes a thin, extensible standard-interchange bridge (`vectracraft-mono/src/daw_bridge.rs`) behind `EditorInterchangeAdapter` so external editors receive lossless 24-bit TPDF or 32-bit float WAV stems, sample-accurate markers, and `EngineStateSnapshot` preset JSON (`vectracraft-state.json`):

| Target ID | External Editor | Exported Standard Artifacts |
| --- | --- | --- |
| `audition` | **Adobe Audition** | `stems/*.wav` + `audition-markers.csv` (Audition Markers Panel TSV) + `<session>.sesx` (Audition XML multitrack session) + `vectracraft-state.json` |
| `logic` | **Logic Pro** | `stems/*.wav` + `logic-markers.csv` (sample-accurate marker CSV) + `logic-interchange.json` (AU/ARA stem + marker + preset descriptor) + `vectracraft-state.json` |
| `daw` | **Standard DAW / Audio Editor** | `stems/*.wav` + `markers.csv` (RFC-4180 CSV) + `daw-interchange.json` + `vectracraft-state.json` |
| `soundcraft` | **ArtCraft SoundCraft** | `Audio Files/*.wav` + `<session>.scraft.json` (aligned with `craft-scraft-format` `Source`, `TrackKind::Audio`, and `MemoryLocation`) + `vectracraft-state.json` |

CLI usage:

```sh
target/release/vectracraft-qa export-daw audition   dry.wav final.wav out-audition/   cues.json "Session Title" 24
target/release/vectracraft-qa export-daw logic      dry.wav final.wav out-logic/      cues.json "Session Title" 24
target/release/vectracraft-qa export-daw daw        dry.wav final.wav out-daw/        cues.json "Session Title" 32
target/release/vectracraft-qa export-daw soundcraft dry.wav final.wav out-soundcraft/ cues.json "Session Title" 24
```

You can also trigger any of the four targets directly from the native GPUI **Export, Project & Preset** inspector card or the Tauri mobile IPC command `export_daw_interchange`. See [`PLUGIN_ARCHITECTURE.md`](./PLUGIN_ARCHITECTURE.md) for the full adapter interface and VST3/AU/AAX host boundary.

---

## Running Tests & Verification

```sh
# Rust core, CLI, DAW interchange, blind report 20 Hz–20 kHz sweep, and solo-instrument tests
cargo test --locked
cargo fmt --all --check
cargo clippy --locked --lib --bins --tests -- -D warnings
cargo deny --locked --workspace --config deny.toml check advisories bans licenses sources
cargo deny --locked --manifest-path vectracraft-mono/Cargo.toml --all-features --config vectracraft-mono/deny.toml check advisories bans licenses sources
cargo deny --locked --manifest-path src-tauri/Cargo.toml --config vectracraft-mono/deny.toml check advisories bans licenses sources
cargo deny --manifest-path apps/vectracraft-gpui/Cargo.toml --config deny.toml check advisories bans licenses sources

# Native GPUI desktop tests & lint (Rust 1.100.0)
cargo test --manifest-path apps/vectracraft-gpui/Cargo.toml
cargo clippy --manifest-path apps/vectracraft-gpui/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path apps/vectracraft-gpui/Cargo.toml -- --check

# Tauri 2 mobile Rust crate checks
cargo check --locked --manifest-path src-tauri/Cargo.toml
cargo test --locked --manifest-path src-tauri/Cargo.toml

# Source integrity, Zero-Python governance & GPUI/mirror hygiene checks
node scripts/verify-source-manifest.mjs
node scripts/verify-research-docs.mjs
node scripts/verify-gpui-and-mirror-hygiene.mjs
target/release/vectracraft-qa verify-source vectracraft-mono vectracraft-mono/SOURCE-SHA256.json
```

## Native Capability & Input Matrix

| Surface | Channels | Sample Rates | Max Duration | Formats / Notes |
| --- | --- | --- | --- | --- |
| **Native GPUI Desktop** (`apps/vectracraft-gpui`) | Mono or stereo (explicitly folded to mono) | 8–96 kHz | 600 s import / 30 s Stage 1 excerpt | Bounded background worker renders Stages 1–5, spectrogram tiles, and native `project.json` bundles off the UI thread; dry review binds to `dry.sha256` |
| **Tauri 2 Mobile IPC** (`src-tauri`) | Mono or stereo (explicitly folded to mono) | 8–96 kHz | 90 s mobile session budget | Sandboxed `app_cache_dir`/`app_data_dir`, owner-only permissions (`0o700`/`0o600`), `RevisionLedger` CAS & all-or-nothing restore |
| **Core CLI / QA & DSP Resonators** (`vectracraft-mono`, `vectracraft-qa`, `vc-instruments`) | Mono (or explicit mono conversion) | 8–384 kHz | Unbounded offline file I/O | Deterministic WAV/JSON/PDF/DOCX/MIDI/DAW export via `craft-atomic`; `PassiveMonoSympatheticBody`, HDR Gabor peeler, and cepstral report analyzers hardened up to `384 kHz` with recursive subnormal flush (`|x| < 1.0e-15 -> 0.0`) |

## CLI Quick Reference

```sh
# Stage 1: Analyze cues and render a fresh dry take (no source PCM blended)
target/release/vectracraft-mono analyze-guitar input.wav cues.json
target/release/vectracraft-mono render-dry-guitar cues.json dry.wav

# Verification, blind technical reporting, DAW interchange & settings
target/release/vectracraft-qa guitar-verify input.wav verify-out/
target/release/vectracraft-qa technical-report raw.wav final.wav report.json
target/release/vectracraft-qa export-report report.json report.pdf pdf
target/release/vectracraft-qa export-daw soundcraft dry.wav final.wav out-soundcraft/
target/release/vectracraft-qa check-craft-libs --online
target/release/vectracraft-qa update-check . --online
target/release/vectracraft-qa settings-get
```

## Scope, Limits & Publishing Notes

- Virtual microphone and room models are idealized synthesis/capture choices, not forensic recovery of historical recording gear or rooms.
- Rendered outputs are candidates until reviewed by a human listener.
- Mobile targets (iOS and Android) are configured via Tauri 2 (`src-tauri/`) with signing credentials intentionally excluded from version control.
- Compiled DAW plugin host wrappers (`.vst3`, `.component`, `.aaxplugin`, `.clap`) depend on external host SDKs and consume `vectracraft-mono::plugin_host` / `include/vectracraft_plugin.h`.

## License

Copyright (c) 2026 Robert Malcolm Sawin III

Licensed under the **MIT + NO CLAUDE License (`VCSAL-1.0`, `SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0`)** for studio, DSP, and research crates—excluding open-foundation [`crates/vc-codec`](./crates/vc-codec) which is dual-licensed under **`MIT OR Apache-2.0`** (`0` `VCSAL-1.0` dependencies)—subject to the terms and Sections 1–4 (`Free Human Creator Grant`, `Paid Commercial VX & Derivative-Work Boundary`, `No Claude Exclusion`, and `U.S. Export & Sanctions Compliance`) in [`LICENSE`](./LICENSE) (<https://github.com/trip3980/vectracraft-vx/blob/main/LICENSE>).

Third-party crate and reference attributions are maintained in [`NOTICE`](./NOTICE) and [`vectracraft-mono/THIRD-PARTY.md`](./vectracraft-mono/THIRD-PARTY.md).
