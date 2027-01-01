# VectraCraft — Cross-Platform Native Rust Architecture & Build Guide

VectraCraft is a 100% pure-Rust native audio program with strict per-surface boundaries: **`apps/vectracraft-native` (`egui 0.36` + `eframe 0.36` `glow`)** is the sole native desktop workstation across **Windows (`x86_64`), Linux (`x86_64` / `aarch64`), and macOS (`aarch64` / `x86_64`)**; and **`vectracraft-mono` (`--no-default-features --features plugin-ffi`)** paired with the unified **`crates/vx-*`** spine provides the headless core DSP engine, CLI tools, DAW plugin host C-ABI, and portable embedded/mobile core target checks. Zero Tauri, GPUI, WebView, browser, React, Express, Python, or TypeScript surfaces exist anywhere in this repository.

See [`docs/MATH_SPEC.md`](./docs/MATH_SPEC.md) for the canonical acoustic equations and invariants, [`DISCIPLINE.md`](./DISCIPLINE.md) for the creator discipline cartridge, and [`.agents/AGENTS.md`](./.agents/AGENTS.md) for permanent governance and Law 16 sandbox footprint rules.

## 0. Supported Platform & GitHub CI Matrix

| Target Platform / Surface | Supported Shell / Crate | Workspace & Dependency Boundary | GitHub CI Expectation (`.github/workflows/desktop-ci.yml`) |
| --- | --- | --- | --- |
| **Windows (`x86_64`)** | Sole Native Desktop: `apps/vectracraft-native` (`egui 0.36` + `eframe`, OpenGL/`glow`, WASAPI, Win32 COM `IFileDialog`) | Isolated standalone desktop manifest (`exclude = ["apps/vectracraft-native"]`, `Rust 1.100.0`); enables `vectracraft-mono` `playback` + `dialogs` features via `os-audio-dialogs` with zero WebView2 runtime | `native-egui-desktop` on `windows-latest`: `cargo check/test/clippy/fmt --manifest-path apps/vectracraft-native/Cargo.toml` |
| **Linux (`x86_64` / `aarch64`)** | Sole Native Desktop: `apps/vectracraft-native` (`egui 0.36` + `eframe`, Wayland/X11, ALSA, XDG Portal) | Isolated standalone desktop manifest (`exclude = ["apps/vectracraft-native"]`, `Rust 1.100.0`); enables `playback` + `dialogs` via `os-audio-dialogs` (or headless `--no-default-features` inside `< 4 GiB` cloud containers) | `native-egui-desktop` on `ubuntu-latest`: `cargo check/test/clippy/fmt --manifest-path apps/vectracraft-native/Cargo.toml` |
| **macOS (`aarch64` / `x86_64`)** | Sole Native Desktop: `apps/vectracraft-native` (`egui 0.36` + `eframe`, AppKit, CoreAudio) | Isolated standalone desktop manifest (`exclude = ["apps/vectracraft-native"]`, `Rust 1.100.0`); enables `playback` + `dialogs` via `os-audio-dialogs` | `native-egui-desktop` on `macos-latest`: `cargo check/test/clippy/fmt --manifest-path apps/vectracraft-native/Cargo.toml` |
| **DAW Plugin Host (VST3 / AU / AAX / CLAP wrappers)** | `vectracraft-mono` (`--no-default-features --features plugin-ffi`) + `include/vectracraft_plugin.h` | Default headless workspace core (`Rust 1.95+`, stable C99/C++11 ABI, zero UI/desktop/audio-device crates) | `rust-core-tests` on `ubuntu-latest`: `plugin-ffi` check + `plugin_host` tests + `cargo tree` isolation gate rejecting `gpui`, `gpui_platform`, `tauri`, `wry`, `eframe`, `egui`, `rodio`, and `rfd` |
| **Portable Embedded & Mobile Core (`aarch64-linux-android`, `aarch64-apple-ios`)** | `vectracraft-mono` (`--lib --no-default-features`) | Pure-Rust `std` + headless `storytold/craft-libs` pins; zero WebView or Tauri shell dependencies | `mobile-core-cross-check` on `ubuntu-latest` (`aarch64-linux-android`) and `macos-latest` (`aarch64-apple-ios`) |
| **Core CLI / QA (`vectracraft-mono`, `vectracraft-qa`, `vectracraft-cli`)** | Root `default-members` (`crates/vx-*`, `vectracraft-mono`) | Strictly UI-free (`Rust 1.95+`, pinned `storytold/craft-libs` commits) | `rust-core-tests` (`cargo test --locked`, `cargo fmt --all --check`, `craft-rig audit-footprint --enforce`) + `source-manifest-integrity` & `dependency-advisories-and-policy` |

## 1. Why `GPUI` and `Tauri` Are Permanently Retired (CraftRig Law 16 Sandbox Footprint Discipline)

AI-assisted coding environments operate under hard physical ceilings: `<= 24,576 B` (`24 KiB`) attention-safe Cassette bites, `400`-line proof-of-reading patrol rooms, `46,080 B` viewer byte cliffs, and `< 4 GiB` container RAM (`CARGO_BUILD_JOBS=1` on disk-backed `/var/tmp`).

1. **Why Zed `GPUI` Broke AI Development**: Pulling an unversioned Git monorepo (`zed-industries/zed`) demanded `6–12+ GiB` peak linker RSS, causing `SIGKILL` (`exit 137`) OOM kills inside `4 GiB` sandboxes and forcing a `MemTotal >= 12,000 MiB` compile lockout that blinded AI coding sessions to real desktop compiler feedback.
2. **Why `Tauri` Compounded That Failure**: Originally introduced solely as an AI-suggested Windows workaround when GPUI hit linker roadblocks, `src-tauri` combined a `0 MiB` headless feature clutch with GPUI's `12,000 MiB` lockout, magnetically funneling `4 GiB` Google AI Studio sessions into maintaining `5,331` lines of duplicate JSON IPC wrappers over a `26`-line static HTML placeholder. Tauri splits type-checking across Rust IPC strings, HTML/JS WebViews, and non-hermetic OS C/C++ packages (`webkit2gtk-4.1`, `gtk+-3.0`, Windows `WebView2`), defeating headless pure-Rust widget testing (`egui_kittest`) and breaking cross-platform CI.
3. **Why `apps/vectracraft-native` (`egui 0.36` + `eframe`) Solves Both**: Pure versioned `crates.io` safe Rust compiles under `< 1.9 GiB` peak RSS at `CARGO_BUILD_JOBS=1`, runs full headless `egui_kittest` widget verification inside `4 GiB` Linux containers via `--no-default-features`, and ships native Windows (`WASAPI` + Win32 COM `IFileDialog`, zero WebView2 dependency), Linux, and macOS binaries from one codebase. Under `craft-rig audit-footprint`, any future proposal to introduce WebView split-stacks, heavy Git-monorepo GUIs, or uncalibrated multi-parameter R&D is automatically deflected to a `craft-rig/CHAT_RND_ESCALATION_BRIEF.md` handoff so active coding shifts retain full momentum.

## 2. Engine vs. Platform Boundary

### OS-Independent Core Engine (`--no-default-features`)
All five audio stages and supporting math/catalog modules live in `vectracraft-mono` and `crates/vx-*` (`vx-codec`, `vx-core`, `vx-instruments`, `vx-qa`, `vx-reperform`, `vx-recorder`, `vx-stage-player`, `vx-stage-sync`, `vx-system-spine`, `vx-universal-capture`, `vx-universal-driver`, `vx-voice-oem`, `vx-workstation-spine`) using safe Rust `std` plus pure-Rust dependencies (`hound`, `rustfft`, `serde`, `serde_json`, `craft-atomic`, `craft-audio-dsp`):

| Stage / Subsystem | Modules (`vectracraft-mono/src/` & `crates/vx-*`) | OS-Specific Assumptions |
| --- | --- | --- |
| Stage 1 — Dry Regeneration | `reperform.rs`, `lib.rs`, `harmonic.rs`, `edge.rs`, `cue_passes.rs`, `reference_profiles.rs`, `shape_profile.rs`, `string_state.rs`, `attack_guard`, `continuation`, `masked.rs`, `dsp.rs` | None (pure safe Rust DSP) |
| Stage 2 — Surgical Region Editing (dry only) | `region_edit.rs`, `app_session/stereo_surgical_splice.rs` | None (pure safe Rust slice math, biharmonic bridging & crossfades) |
| Stage 3 — Optional Microphone | `capture.rs`, `studio_catalog.rs`, `acoustic_math.rs` | None (pure math; optional `SPECTRAL_SOURCE_CATALOG_PATH` env var via `std::path::Path`) |
| Stage 4 — Optional Space / Room | `capture.rs`, `studio_catalog.rs`, `acoustic_math.rs` | None (pure image-source & 6-band FIR/FDN room acoustics) |
| Stage 5 — Optional Plugin Slot, DAW Host & Atomic Saves | `pipeline.rs`, `plugin_host.rs`, `include/vectracraft_plugin.h`, `report_export.rs` (`craft-atomic`) | DSP and C-ABI DAW plugin host (`--features plugin-ffi`) are pure safe Rust; `craft-atomic` (pinned `storytold/craft-libs`) handles Linux/Unix (`fsync`/`rename`), macOS (`F_FULLFSYNC`), and Windows atomic rename retry backoff |
| Portable Paths & Host Metadata | `platform.rs` (non-feature section) | `std::env::temp_dir()`, OS-appropriate home/app-data paths, quote/tilde path normalization, host platform capability report |

### Sole Native Desktop (`apps/vectracraft-native` via `egui 0.36` + `eframe`)
- **Native `egui 0.36` Workstation (`apps/vectracraft-native`)**: Sole desktop workstation across Windows, Linux, and macOS following `storytold/artcraft` three-pane desktop craft discipline (`Menu Bar + Left Rail + Center Canvas + Right Inspector`) and `craft-keymap` / `craft-quit` / `craft-settings` / `craft-tracked` primitives. Shares `vectracraft-mono` `playback` (`rodio`/`cpal`), `dialogs` (`rfd`), `app_session`, `app_jobs`, `visualization`, and `daw_bridge` directly in-process with zero WebView serialization overhead. Maintained as an isolated standalone workspace (`exclude = ["apps/vectracraft-native"]` in root `Cargo.toml`) using `--manifest-path apps/vectracraft-native/Cargo.toml` so root `Cargo.lock` and DAW `plugin-ffi` dependency trees remain 100% UI-free (`VX-WORKSPACE-01`).
- **Headless 4 GB Sandbox Clutch (`--no-default-features`)**: `apps/vectracraft-native/Cargo.toml` gates OS audio device and native dialog linkers behind default feature `os-audio-dialogs = ["vectracraft-mono/playback", "vectracraft-mono/dialogs"]`, enabling `egui_kittest` headless UI tests and strict `-D warnings` Clippy verification inside `4 GB` cloud containers without ALSA or desktop audio hardware.

| Capability | Adapter / Crate | Linux Backend | Windows Backend | macOS Backend |
| --- | --- | --- | --- | --- |
| Native File Dialogs | `platform::dialogs::*` (`rfd`, feature `dialogs`) | XDG Desktop Portal (`ashpd`) | Win32 COM `IFileDialog` | AppKit `NSOpenPanel` / `NSSavePanel` |
| Audio Output Device | `platform::AudioPlayback` (`rodio` / `cpal`, feature `playback`) | ALSA (`libasound2`) | WASAPI (`windows`) | CoreAudio (`coreaudio-rs`) |
| Windowing & GPU | `egui 0.36` / `eframe 0.36` (`glow`, `accesskit`) | Wayland / X11 + OpenGL | Win32 + OpenGL (`glow`) | AppKit + OpenGL / Metal angle |
| Paths & Keymaps | `platform::{temp_dir, app_data_dir, normalize_user_path}` + `craft-keymap` | `$XDG_DATA_HOME` / `~/.local/share/vectracraft`, `Ctrl+Z` | `%APPDATA%\VectraCraft`, quote stripping, `Ctrl+Z` | `~/Library/Application Support/VectraCraft`, `Cmd+Z` |

## 3. Building and Testing on Windows, Linux, and macOS

Core CLI, QA, and DAW plugin host builds require **Rust 1.95+** (`rustup`). Native desktop builds (`apps/vectracraft-native`) use **Rust 1.100.0** in CI (compatible with current stable/nightly `edition = "2024"` toolchains).

### Windows (`x86_64-pc-windows-msvc`)
Install **Visual Studio Build Tools** ("Desktop development with C++") and the `x86_64-pc-windows-msvc` Rust toolchain. WASAPI, Win32 windowing, COM `IFileDialog`, and OpenGL link directly against the standard Windows SDK with zero WebView2 installer bootstrapper required:

```powershell
cargo test --locked
cargo test --manifest-path apps/vectracraft-native/Cargo.toml -- --test-threads=1
cargo build --manifest-path apps/vectracraft-native/Cargo.toml --release
```

Output executable: `apps\vectracraft-native\target\release\vectracraft-native.exe` (plus headless CLI binaries `target\release\vectracraft-mono.exe`, `target\release\vectracraft-cli.exe`, and `target\release\vectracraft-qa.exe`).

### Linux (`x86_64-unknown-linux-gnu`)
Install system headers required by `cpal` (ALSA) and `eframe` (Wayland/X11/OpenGL/fontconfig):

```bash
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  pkg-config \
  libasound2-dev \
  libx11-dev \
  libxcb-render0-dev \
  libxcb-shape0-dev \
  libxcb-xfixes0-dev \
  libxkbcommon-dev \
  libxkbcommon-x11-dev \
  libgl1-mesa-dev \
  libfontconfig1-dev \
  libwayland-dev \
  libgtk-3-dev

cargo test --locked
cargo test --manifest-path apps/vectracraft-native/Cargo.toml -- --test-threads=1
cargo build --manifest-path apps/vectracraft-native/Cargo.toml --release
```

Output executable: `apps/vectracraft-native/target/release/vectracraft-native`.

### macOS (`aarch64-apple-darwin` / `x86_64-apple-darwin`)
Install **Xcode Command Line Tools** (`xcode-select --install`). CoreAudio, AppKit, and `NSOpenPanel`/`NSSavePanel` link directly against the macOS SDK:

```zsh
cargo test --locked
cargo test --manifest-path apps/vectracraft-native/Cargo.toml -- --test-threads=1
cargo build --manifest-path apps/vectracraft-native/Cargo.toml --release
```

Output executable: `apps/vectracraft-native/target/release/vectracraft-native`.

### Automated CI Matrix
See [`.github/workflows/desktop-ci.yml`](./.github/workflows/desktop-ci.yml) for the GitHub Actions workflow verifying `rust-core-tests` (including `craft-rig audit-footprint --enforce`), `native-egui-desktop` across `windows-latest`, `ubuntu-latest`, and `macos-latest`, `mobile-core-cross-check` (`aarch64-linux-android` and `aarch64-apple-ios` headless core checks), `source-manifest-integrity`, and `dependency-advisories-and-policy` (`cargo-deny`).
