# SpectraCraft

A single-source audio workstation that regenerates a clean dry performance from a reference track, lets you surgically refine it, optionally places it in a chosen microphone and room environment, and exports standard audio/marker interchange bundles to external DAWs and audio editors.

Repository: <https://github.com/storytold/spectracraft>

## Authoritative Specification & Architecture Docs

- **[`SPECTRACRAFT_SPEC.md`](./SPECTRACRAFT_SPEC.md)** — Canonical Rust architecture, five-stage pipeline contract, acoustic mathematics, UI boundaries, Candidate review policy (Section 14), and verification requirements.
- **[`SPECTRACRAFT_BIBLE.md`](./SPECTRACRAFT_BIBLE.md)** — Expanded governing document (Sections 00–22, 40+ stable `SC-*` enforcement requirement IDs, Stage 4 platform/role decisions, Rust-first engine boundary, and Section 09 Security & Robustness Checklist).
- **[`AUDIT_PROGRESS.md`](./AUDIT_PROGRESS.md)** — Implementation and verification evidence ledger tracking all 33 baseline audit findings (`H1–H15`, `M1–M18`) with independent implementation and verification dimensions.
- **[`spectracraft-mono/source-qualification/PROTOCOL.md`](./spectracraft-mono/source-qualification/PROTOCOL.md)** — Recorded-source qualification protocol, versioned fixture manifest, frozen criteria, and generated 138-source coverage matrix.
- **[`GEMINI.md`](./GEMINI.md)** & **[`.agents/skills/security-robustness-check/SKILL.md`](./.agents/skills/security-robustness-check/SKILL.md)** — Repository guide and standing pre-export security & robustness checklist.
- **[`PLATFORM.md`](./PLATFORM.md)** — Cross-platform shell architecture & GitHub CI matrix (sole native GPUI desktop for Windows/Linux/macOS, Tauri 2 mobile-only shell for Android/iOS, GPUI-free `plugin-ffi` host, and optional secondary Browser/Express workbench).
- **[`PLUGIN_ARCHITECTURE.md`](./PLUGIN_ARCHITECTURE.md)** — UI-free `AudioPipelineEngine`, `DawPluginHost`, `PLUGIN_PARAMS`, zero-allocation `RealtimeStage5Processor`, C-ABI `--features plugin-ffi` (`include/spectracraft_plugin.h`), and thin DAW/editor interchange layer (`daw_bridge.rs`).
- **[`spectracraft-mono/DESIGN-CONTRACT.md`](./spectracraft-mono/DESIGN-CONTRACT.md)** — Historical dry-listening checklist & visual/audio separation notes; reconciled under [`SPECTRACRAFT_SPEC.md`](./SPECTRACRAFT_SPEC.md) §14 and `SC-GOV-04` so valid `Candidate` audition and stage export remain available without falsely claiming human listening approval.
- **[`CRAFT_LIBS_MAINTENANCE.md`](./CRAFT_LIBS_MAINTENANCE.md)** — Pinned `storytold/craft-libs` Git dependency policy and thin adapter isolation (`report_export.rs`, `settings_store.rs`, `update_manager.rs`).
- **[`docs/GPUI_INTEGRATION.md`](./docs/GPUI_INTEGRATION.md)** — Primary native GPUI desktop foundation (`apps/spectracraft-gpui/`), MSRV/workspace isolation, performance budgets, and verification ledger.
- **[`CONTRIBUTING.md`](./CONTRIBUTING.md)** & **[`SECURITY.md`](./SECURITY.md)** — Contributor verification workflow, invariant checklist, and private vulnerability reporting policy.
- **[`spectracraft-mono/THIRD-PARTY.md`](./spectracraft-mono/THIRD-PARTY.md)** — Third-party crate and reference attributions.

## Five-Stage Audio Pipeline

SpectraCraft processes a single-source track in this fixed, ordered pipeline (see [`SPECTRACRAFT_SPEC.md`](./SPECTRACRAFT_SPEC.md)):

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
- **Thin `craft-libs` adapters**: All `craft-pdf`, `craft-atomic`, and `craft-settings` calls stay isolated behind thin adapters (`report_export.rs`, `settings_store.rs`, `update_manager.rs`) pinned to explicit commits in `Cargo.lock`.
- **Independent stage bypass & display isolation**: Optional stages (3–5) default to bypassed (bit-identical to dry), and visual navigation/zooming never alters audio or render fingerprints.

## Workspace Layout

```text
.
├── Cargo.toml                         # Root Rust workspace (members: spectracraft-mono, apps/spectracraft-gpui; default-members: spectracraft-mono; exclude: src-tauri)
├── Cargo.lock                         # Single unified workspace lockfile (core/plugin/mobile dependency trees stay strictly GPUI-free via SC-WORKSPACE-01)
├── include/
│   └── spectracraft_plugin.h          # C99/C++11 ABI header for VST3, AUv3, AAX, CLAP, and JUCE DAW plugin bridges
├── apps/spectracraft-gpui/            # Sole Native GPUI Desktop Workstation (Windows/Linux/macOS; opt-in member, Rust 1.100.0)
├── package.json                       # Optional secondary Browser/Express workbench + GPUI / Plugin / Tauri mobile scripts
├── server.ts                          # Optional secondary local Express + Vite dev/API workbench bridge (portable os.tmpdir paths)
├── src/                               # React + TypeScript UI (shared by Tauri mobile WebView and optional secondary browser workbench)
├── src-tauri/                         # Tauri 2 mobile-only packaging shell (Android & iOS; excluded from root Cargo workspace)
│   ├── Cargo.toml                     # Standalone crate linking spectracraft-mono (default-features = false)
│   ├── tauri.conf.json                # Mobile bundle config
│   ├── capabilities/default.json      # Tauri 2 ACL permissions
│   ├── icons/                         # App icons (32x32, 128x128, 512x512)
│   └── src/                           # Thin IPC bridge (lib.rs with mobile_entry_point + main.rs)
└── spectracraft-mono/                 # Native Rust DSP core, DAW plugin host, CLI, and QA engine
    ├── src/
    │   ├── lib.rs                     # Core DSP library & module exports
    │   ├── pipeline.rs                # 5-stage pipeline, AudioPipelineEngine, EngineStateSnapshot
    │   ├── plugin_host.rs             # DawPluginHost, PLUGIN_PARAMS (18 params), RealtimeStage5Processor, opt-in plugin-ffi
    │   ├── app_session.rs             # Framework-neutral session, provenance, Undo/Redo, EngineStateSnapshot bridge
    │   ├── daw_bridge.rs              # Thin DAW/editor interchange layer (Audition, Logic Pro, DAW, SoundCraft)
    │   ├── technical_report.rs        # Blind Before/After analyzer & stacked comparison plots
    │   ├── report_export.rs           # Thin adapter for craft-pdf & craft-atomic
    │   ├── settings_store.rs          # Thin adapter for craft-settings (config.toml)
    │   ├── update_manager.rs          # Non-blocking launch update check & 3-choice verification flow
    │   ├── platform.rs                # OS abstraction layer
    │   ├── main.rs                    # `spectracraft-mono` CLI
    │   └── bin/
    │       └── spectracraft-qa.rs     # `spectracraft-qa` verification, reporting & DAW export CLI
    └── tests/                         # Integration, invariant, sweep & solo-instrument verification suites
```

---

## Required Toolchains

| Target | Required Toolchains & System SDKs |
| --- | --- |
| **Core Rust CLI / QA / DAW Plugin Host** | **Rust 1.95+** (`rustup`, `cargo`, `rustfmt`, `clippy`). Zero Python, FFmpeg, or UI runtime dependencies. |
| **Native GPUI Desktop (Sole Native Desktop)** (`apps/spectracraft-gpui`) | **Rust 1.100.0** (pinned in `apps/spectracraft-gpui/rust-toolchain.toml`); on Linux: `pkg-config`, `libasound2-dev`, `libx11-dev`, `libxcb-*`, `libxkbcommon-*`, `libgl1-mesa-dev`, `libfontconfig1-dev`, `libwayland-dev`, `libvulkan-dev`, `libgtk-3-dev`; on Windows: Visual Studio C++ Build Tools; on macOS: Xcode Command Line Tools. |
| **Optional Secondary Browser/Express Workbench & Mobile WebView UI** | **Node.js 22.18+** (native TypeScript execution for `npm start`) and `npm` with `package-lock.json` (`npm ci`). |
| **Tauri 2 Mobile (iOS)** | macOS host, **Xcode 15+**, CocoaPods (`brew install cocoapods`), Tauri 2 CLI (`cargo install tauri-cli --version "^2"`), Rust targets `aarch64-apple-ios` & `aarch64-apple-ios-sim`, Apple Developer Team ID for device signing. |
| **Tauri 2 Mobile (Android)** | **Android Studio**, Android SDK (API 26+), Android NDK (`NDK_HOME`), Java 17 (`JAVA_HOME`), Tauri 2 CLI, Rust targets `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`, keystore for release signing. |

---

## Build Commands by Platform Target

### 1. Core Rust Binaries (CLI & QA)

```sh
cargo build --release --locked
```

This produces `target/release/spectracraft-mono` and `target/release/spectracraft-qa`. To launch the optional local React + Express workstation bridge against the compiled Rust binaries from a fresh clone:

```sh
npm install
npm run dev
```

### 2. Native Desktop Workstation (`apps/spectracraft-gpui` via GPUI — Sole Native Desktop)

SpectraCraft's sole native desktop workstation is `apps/spectracraft-gpui/` (Linux, Windows, macOS); the legacy `egui`/`eframe` desktop (`spectracraft-desktop`) was retired in Stage 3 of workspace unification. `apps/spectracraft-gpui/` is an opt-in member of the root Cargo workspace sharing the single root `Cargo.lock` and `[workspace.dependencies]` pins, while `default-members = ["spectracraft-mono"]` and the CI `cargo tree` isolation gate (`SC-WORKSPACE-01`) ensure plain `cargo` commands, mobile targets (`src-tauri/`), and DAW plugin hosts stay strictly GPUI-free. It shares `spectracraft-mono`'s authoritative session, background worker pool, spectrogram tile cache, `rodio` playback clock, blind PDF/Markdown reports, and DAW bundle exports:

```sh
# Check, test, run, or build the native GPUI desktop workstation (Rust 1.100.0)
npm run gpui:check    # cargo check --locked -p spectracraft-gpui
npm run gpui:test     # cargo test --locked -p spectracraft-gpui
npm run gpui:run -- [optional-input.wav]
npm run gpui:build    # cargo build --locked --release -p spectracraft-gpui
```

> **Packaging note:** `spectracraft-gpui` outputs standalone native executables (`target/release/spectracraft-gpui`). Use platform packagers (`cargo-deb`, `cargo-packager`, `cargo-bundle`, Inno Setup / WiX) for distributable desktop installers.

See [`docs/GPUI_INTEGRATION.md`](./docs/GPUI_INTEGRATION.md) for MSRV reconciliation, pinned Zed revision details, performance budgets, and verification ledger.

### 2c. DAW Plugin Host & C-ABI FFI Surface (`spectracraft-mono --features plugin-ffi`)

For **VST3**, **AU / AUv3**, **AAX**, **CLAP**, and **JUCE** plugin wrappers, `spectracraft-mono::plugin_host` exposes `DawPluginHost`, `PluginDescriptor`, the 18-parameter `PLUGIN_PARAMS` automation table, the zero-allocation `RealtimeStage5Processor` (with PDC `latency_samples()`), and the opt-in C99/C++11 FFI (`include/spectracraft_plugin.h`):

```sh
npm run plugin:check
npm run plugin:test
```

See [`PLUGIN_ARCHITECTURE.md`](./PLUGIN_ARCHITECTURE.md) for full lifecycle mapping, ARA2 vs. real-time callback boundaries, and C-ABI symbol contracts. Compiled `.vst3`/`.component`/`.aaxplugin`/`.clap` bundles are external SDK targets and are not committed binaries.

### 3. Tauri 2 Mobile Shell (iOS & Android — Mobile-Only)

`src-tauri/` remains excluded from the root Cargo workspace (`exclude = ["src-tauri"]`) and serves as SpectraCraft's **mobile-only** shell for iOS and Android over `spectracraft-mono` (`default-features = false`, GPUI-free). Desktop builds use native GPUI (`apps/spectracraft-gpui`). `src-tauri/src/lib.rs` wires the Stage 1–5 workstation workflow directly via native IPC (`#[cfg_attr(mobile, tauri::mobile_entry_point)]`) with a strict CSP (`src-tauri/tauri.conf.json`), least-privilege capability (`src-tauri/capabilities/default.json`), and Rust-owned `ScopedHandleRegistry` (`tauri-media://<id>`). Signing identities / keystores are intentionally not committed.

```sh
# iOS (macOS + Xcode 15+ + CocoaPods required)
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
npm run tauri:ios:init
cargo tauri ios dev          # Simulator / connected device
npm run tauri:ios:build      # IPA / Xcode archive (configure Apple Team ID in Xcode or tauri.conf.json)

# Android (Android SDK API 26+ + Android NDK + Java 17 required)
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
npm run tauri:android:init
cargo tauri android dev      # Emulator / connected device
npm run tauri:android:build  # APK / AAB (configure release keystore before Play Store distribution)
```

### 4. Installer & Platform Build Status (Cloud Container vs. Local Host)

| Package / Target | Built in Cloud Container? | Output / Requirement |
| --- | --- | --- |
| **Linux x64 CLI/QA `.deb`** (`spectracraft-cli`) | **Built** (`dpkg-deb` present) | `dist-installers/spectracraft-cli_0.1.0_amd64.deb` (installs `/usr/bin/spectracraft-mono` & `/usr/bin/spectracraft-qa` from prebuilt Linux release binaries; CLI/QA only, not a GUI installer) |
| **Native GPUI Desktop** (Linux / Windows / macOS) | **Pending local host / CI** | Requires Rust `1.100.0` + OS graphics/audio headers; verified via `.github/workflows/desktop-ci.yml` (`native-gpui-desktop`) |
| **Tauri 2 Mobile** (`.ipa`, `.apk`/`.aab`) | **Pending local host** | Requires macOS + Xcode (iOS) or Android SDK/NDK + Java 17 (Android) + Rust targets + Tauri 2 CLI |

---

## Audio-Editor & DAW Interchange Layer

SpectraCraft includes a thin, extensible standard-interchange bridge (`spectracraft-mono/src/daw_bridge.rs`) behind `EditorInterchangeAdapter` so external editors receive lossless 24-bit TPDF or 32-bit float WAV stems, sample-accurate markers, and `EngineStateSnapshot` preset JSON (`spectracraft-state.json`):

| Target ID | External Editor | Exported Standard Artifacts |
| --- | --- | --- |
| `audition` | **Adobe Audition** | `stems/*.wav` + `audition-markers.csv` (Audition Markers Panel TSV) + `<session>.sesx` (Audition XML multitrack session) + `spectracraft-state.json` |
| `logic` | **Logic Pro** | `stems/*.wav` + `logic-markers.csv` (sample-accurate marker CSV) + `logic-interchange.json` (AU/ARA stem + marker + preset descriptor) + `spectracraft-state.json` |
| `daw` | **Standard DAW / Audio Editor** | `stems/*.wav` + `markers.csv` (RFC-4180 CSV) + `daw-interchange.json` + `spectracraft-state.json` |
| `soundcraft` | **ArtCraft SoundCraft** | `Audio Files/*.wav` + `<session>.scraft.json` (aligned with `craft-scraft-format` `Source`, `TrackKind::Audio`, and `MemoryLocation`) + `spectracraft-state.json` |

CLI usage:

```sh
target/release/spectracraft-qa export-daw audition   dry.wav final.wav out-audition/   cues.json "Session Title" 24
target/release/spectracraft-qa export-daw logic      dry.wav final.wav out-logic/      cues.json "Session Title" 24
target/release/spectracraft-qa export-daw daw        dry.wav final.wav out-daw/        cues.json "Session Title" 32
target/release/spectracraft-qa export-daw soundcraft dry.wav final.wav out-soundcraft/ cues.json "Session Title" 24
```

You can also trigger any of the four targets directly from the workstation **Export** dialog (`POST /api/sessions/:id/daw-export`) or the Tauri IPC command `export_daw_interchange`. See [`PLUGIN_ARCHITECTURE.md`](./PLUGIN_ARCHITECTURE.md) for the full adapter interface and future VST3/AU/AAX host boundary.

---

## Running Tests & Verification

```sh
# Rust core, CLI, DAW interchange, blind report 20 Hz–20 kHz sweep, and solo-instrument tests
cargo test --locked
cargo fmt --all --check
cargo clippy --locked --lib --bins --tests
cargo audit

# Native GPUI desktop tests & lint (Rust 1.100.0)
cargo test --locked -p spectracraft-gpui
cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings
cargo fmt -p spectracraft-gpui -- --check

# Source integrity fingerprint verification (regenerate after Rust source edits)
npm run verify:manifest
target/release/spectracraft-qa verify-source spectracraft-mono spectracraft-mono/SOURCE-SHA256.json

# Frontend TypeScript check, unit tests, and production bundle
npm ci
npm run lint
npm run test:ts
npm run build
```

## Express Bridge Security & Capability Alignment

When running the optional browser bridge (`server.ts`):
- **Loopback by default**: binds to `127.0.0.1` unless `--host <addr>` or `SPECTRACRAFT_HOST` is explicitly supplied.
- **Remote & maintenance protection**: non-loopback binds or `SPECTRACRAFT_REMOTE_MODE=1` require `SPECTRACRAFT_AUTH_TOKEN` (`Authorization: Bearer ...`); privileged maintenance endpoints support `SPECTRACRAFT_ADMIN_TOKEN`; `/api/updates/action` is disabled in `NODE_ENV=production` unless `SPECTRACRAFT_ENABLE_DEV_UPDATES=1`.
- **Origin & proxy hardening**: mutating requests validate full `scheme://host:port` origins and ignore `X-Forwarded-Host` unless `SPECTRACRAFT_TRUST_PROXY=1`; configure explicit origins with `SPECTRACRAFT_ALLOWED_ORIGINS`.
- **Concurrent server safety**: session storage acquires an exclusive `.server-owner.lock`; a second live instance isolates itself in a per-PID directory without deleting the first instance's artifacts.

| Workflow | Channels | Sample Rates | Max Duration | Formats / Notes |
| --- | --- | --- | --- | --- |
| **Web Upload & Stage 1–5** | Mono only | 8–96 kHz | 90 s | PCM 8/16/24/32-bit, IEEE Float 32-bit, `WAVE_FORMAT_EXTENSIBLE` (zero implicit resampling) |
| **Editable Layers Slicer** | Mono only | 8–96 kHz | 29.5 s window | Matches full upload WAV matrix; emits conversion provenance (`sourceEncoding`, `convertedToFloat32`) |
| **Native GPUI Desktop** (`apps/spectracraft-gpui`) | Mono or stereo (explicitly folded to mono) | 8–96 kHz | 600 s import / 30 s Stage 1 excerpt | Bounded background worker renders Stages 1–5 & spectrogram tiles off the UI thread; dry review binds to `dry.sha256` |

## CLI Quick Reference

```sh
# Stage 1: Analyze cues and render a fresh dry take (no source PCM blended)
target/release/spectracraft-mono analyze-guitar input.wav cues.json
target/release/spectracraft-mono render-dry-guitar cues.json dry.wav

# Verification, blind technical reporting, DAW interchange & settings
target/release/spectracraft-qa guitar-verify input.wav verify-out/
target/release/spectracraft-qa technical-report raw.wav final.wav report.json
target/release/spectracraft-qa export-report report.json report.pdf pdf
target/release/spectracraft-qa export-daw soundcraft dry.wav final.wav out-soundcraft/
target/release/spectracraft-qa check-craft-libs --online
target/release/spectracraft-qa update-check . --online
target/release/spectracraft-qa settings-get
```

## Scope, Limits & Publishing Notes

- Virtual microphone and room models are idealized synthesis/capture choices, not forensic recovery of historical recording gear or rooms.
- Rendered outputs are candidates until reviewed by a human listener.
- Mobile targets (iOS and Android) are configured via Tauri 2 (`src-tauri/`) with signing credentials intentionally excluded from version control.
- Compiled DAW plugin host wrappers (`.vst3`, `.component`, `.aaxplugin`, `.clap`) depend on external host SDKs and consume `spectracraft-mono::plugin_host` / `include/spectracraft_plugin.h`.

## License

Copyright 2026 Robert Malcolm Sawin III

Licensed under the Apache License, Version 2.0 (the "License"); you may not use this project except in compliance with the License. You may obtain a copy of the License in [`LICENSE`](./LICENSE) or at <http://www.apache.org/licenses/LICENSE-2.0>.

Third-party crate and reference attributions are maintained in [`spectracraft-mono/THIRD-PARTY.md`](./spectracraft-mono/THIRD-PARTY.md).
