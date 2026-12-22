# SpectraCraft — Cross-Platform Architecture & Build Guide

SpectraCraft is a native Rust program only with clear per-platform roles: **GPUI (`apps/spectracraft-gpui`)** is the sole native desktop workstation across **Windows, Linux, and macOS**; **Tauri 2 (`src-tauri/`, excluded from the root workspace)** is the mobile-only packaging shell for **Android and iOS**; and **core / CLI / DAW plugin-host (`spectracraft-mono --no-default-features --features plugin-ffi`)** stays strictly GPUI-free and UI-free. No browser, React, Express, or TypeScript surface is supported.

See [`docs/MATH_SPEC.md`](./docs/MATH_SPEC.md) for the canonical acoustic equations and invariants, and [`.agents/AGENTS.md`](./.agents/AGENTS.md) for the permanent governance and platform role rules.

---

## 0. Supported Platform & GitHub CI Matrix

| Target Platform / Surface | Supported Shell / Crate | Workspace & Dependency Boundary | GitHub CI Expectation (`.github/workflows/desktop-ci.yml`) |
| --- | --- | --- | --- |
| **Windows (`x86_64`)** | Sole Native Desktop: `apps/spectracraft-gpui` (GPUI, DirectX 11/12, WASAPI) | Isolated standalone desktop manifest (`exclude = ["apps/spectracraft-gpui"]`, `Rust 1.100.0`); enables `spectracraft-mono` `playback` + `dialogs` features | `native-gpui-desktop` on `windows-latest`: `cargo check/test/clippy/fmt --manifest-path apps/spectracraft-gpui/Cargo.toml` (live GPU/audio host smoke remains local) |
| **Linux (`x86_64` / `aarch64`)** | Sole Native Desktop: `apps/spectracraft-gpui` (GPUI, Vulkan/Wayland/X11, ALSA) | Isolated standalone desktop manifest (`exclude = ["apps/spectracraft-gpui"]`, `Rust 1.100.0`); enables `playback` + `dialogs` | `native-gpui-desktop` on `ubuntu-latest`: `cargo check/test/clippy/fmt --manifest-path apps/spectracraft-gpui/Cargo.toml` |
| **macOS (`aarch64` / `x86_64`)** | Sole Native Desktop: `apps/spectracraft-gpui` (GPUI, Metal, CoreAudio) | Isolated standalone desktop manifest (`exclude = ["apps/spectracraft-gpui"]`, `Rust 1.100.0`); enables `playback` + `dialogs` | `native-gpui-desktop` on `macos-latest`: `cargo check/test/clippy/fmt --manifest-path apps/spectracraft-gpui/Cargo.toml` |
| **Android (`aarch64`, `armv7`, `x86_64`)** | Mobile Packaging Backend: `src-tauri/` (Tauri 2 Android; static placeholder WebView UI) | Excluded from root workspace (`exclude = ["src-tauri"]`); links `spectracraft-mono` (`default-features = false`, strictly GPUI-free) | `mobile-core-cross-check` (`aarch64-linux-android` on `ubuntu-latest`) + `tauri-check` (`cargo check/test --locked --manifest-path src-tauri/Cargo.toml`); interactive mobile UI, signed `.apk`/`.aab`, and device audio tests remain unfinished / `NOT RUN` |
| **iOS (`aarch64`, simulator)** | Mobile Packaging Backend: `src-tauri/` (Tauri 2 iOS; static placeholder WebView UI) | Excluded from root workspace (`exclude = ["src-tauri"]`); links `spectracraft-mono` (`default-features = false`, strictly GPUI-free) | `mobile-core-cross-check` (`aarch64-apple-ios` on `macos-latest`) + `tauri-check` (`macos-latest`); interactive mobile UI, signed `.ipa`, and Xcode/`AVAudioSession` device tests remain unfinished / `NOT RUN` |
| **DAW Plugin Host (VST3 / AU / AAX / CLAP wrappers later)** | `spectracraft-mono` (`--no-default-features --features plugin-ffi`) + `include/spectracraft_plugin.h` | Default workspace core (`Rust 1.95+`, unchanged C-ABI, zero UI/desktop/audio-device crates) | `rust-core-tests` on `ubuntu-latest`: `plugin-ffi` check + `plugin_host` tests + `cargo tree` isolation gate rejecting `gpui`, `gpui_platform`, `eframe`, `egui`, `rodio`, `rfd`; external SDK wrapper builds run out-of-repo |
| **Core CLI / QA (`spectracraft-mono`, `spectracraft-qa`)** | Root `default-members = ["crates/sc-core", "crates/sc-reperform", "crates/sc-instruments", "spectracraft-mono"]` | Strictly GPUI-free (`Rust 1.95+`, `craft-libs` pins unchanged) | `rust-core-tests` (`cargo test --locked`, `cargo fmt --all --check`) + `source-manifest-integrity` & `dependency-advisories-and-policy` (`SOURCE-SHA256.json` + `cargo-deny`) |

---

## 1. Engine vs. Platform Boundary

### OS-Independent Core Engine (`--no-default-features`)
All five audio stages and their supporting math/catalog modules use only Rust `std` plus pure-Rust dependencies (`hound`, `rustfft`, `serde`, `serde_json`, `craft-atomic`):

| Stage / Subsystem | Modules (`spectracraft-mono/src/`) | OS-Specific Assumptions |
| --- | --- | --- |
| Stage 1 — Dry Regeneration | `reperform.rs`, `lib.rs`, `harmonic.rs`, `edge.rs`, `cue_passes.rs`, `reference_profiles.rs`, `shape_profile.rs`, `string_state.rs`, `attack_guard.rs`, `continuation.rs`, `masked.rs`, `dsp.rs` | None (pure Rust DSP) |
| Stage 2 — Surgical Region Editing (dry only) | `region_edit.rs` | None (pure Rust slice math & crossfades) |
| Stage 3 — Optional Microphone | `capture.rs`, `studio_catalog.rs`, `acoustic_math.rs` | None (pure math; optional `SPECTRAL_SOURCE_CATALOG_PATH` env var via `std::path::Path`) |
| Stage 4 — Optional Space / Room | `capture.rs`, `studio_catalog.rs`, `acoustic_math.rs` | None (pure image-source & 6-band FIR math) |
| Stage 5 — Optional Plugin Slot, DAW Host & Atomic Saves | `pipeline.rs`, `plugin_host.rs`, `include/spectracraft_plugin.h`, `report_export.rs` (`craft-atomic`) | DSP and C-ABI DAW plugin host (`--features plugin-ffi`) are pure Rust; `craft-atomic` (pinned `storytold/craft-libs`) encapsulates Linux/Unix (`fsync`/`rename`), macOS (`F_FULLFSYNC` via `rustix`), and Windows (retry backoff for sharing/lock violations) |
| Portable Paths & Host Metadata | `platform.rs` (non-feature section) | `std::env::temp_dir()`, OS-appropriate home/app-data paths, quote/tilde path normalization, 5-platform capability descriptor |

### Sole Native Desktop (`apps/spectracraft-gpui` via GPUI)
- **Native GPUI Desktop (`apps/spectracraft-gpui`)**: Sole native desktop workstation across Linux, Windows, and macOS (legacy `egui`/`eframe` desktop retired in Stage 3). Built on pinned `gpui` / `gpui_platform` (Metal on macOS, DirectX 11/12 on Windows, Vulkan/Wayland/X11 on Linux) with ArtCraft brutalist tokens ported into `apps/spectracraft-gpui/src/theme.rs` (zero `egui`/`craft-theme` deps), sharing `spectracraft-mono`'s `playback` (`rodio`/`cpal`), `dialogs` (`rfd`), `app_session`, `app_jobs`, `visualization`, and `daw_bridge` modules. Maintained as an isolated standalone workspace (`exclude = ["apps/spectracraft-gpui"]` in root `Cargo.toml`, `apps/spectracraft-gpui/rust-toolchain.toml` at Rust `1.100.0`) using `--manifest-path apps/spectracraft-gpui/Cargo.toml` so root `Cargo.lock`, mobile (`src-tauri/`), and DAW plugin-host dependency trees stay strictly GPUI-free (`SC-WORKSPACE-01`).
- **Native Desktop Scope & Responsiveness (Audit H13, M05, M06, H08, F18)**:
  - **Stage 1–4 Controls & Project Bundles**: GPUI provides per-note Stage 1 cue patching (`<`/`>`/`Lvl-`/`Lvl+`/`Re-Pick`), Stage 2 surgical dry region editing, validated native numeric controls for room dimensions (`W`/`D`/`H`), full 3D source coordinates (`X`/`Y`/`Z`), up to 4 multi-mic slots (add/remove/select, `X`/`Y`/`Z` offset, manual `Yaw`/`Pitch` aim override, polar pattern override), 6-face surface material selection backed by `AppSession::set_rig` (`StudioRig::validate`), and atomic `SaveKind::FullSession` project directory save/reopen (`project.json`).
  - **Off-Thread Worker & Cache Refill**: All dialog WAV/Report/DAW/Project/Preset exports and loads execute on `GpuiJobBridge`'s dedicated background utility worker (`UtilityOutcome`), overview visuals automatically refill on bounded LRU cache miss, and shorter excerpts map proportionally to their exact timeline sub-rectangle (`artifact_visible_subrect`) without horizontal stretching.

| Capability | Adapter / Crate | Linux Backend | Windows Backend | macOS Backend |
| --- | --- | --- | --- | --- |
| Native File Dialogs | `platform::dialogs::*` (`rfd = 0.15.4`, feature `dialogs`) | XDG Desktop Portal (`ashpd`) | Win32 COM `IFileDialog` | AppKit `NSOpenPanel` / `NSSavePanel` |
| Audio Output Device | `platform::AudioPlayback` (`rodio = 0.20.1` / `cpal`, feature `playback`) | ALSA (`libasound2`) | WASAPI (`windows`) | CoreAudio (`coreaudio-rs`) |
| Windowing & GPU | `gpui` / `gpui_platform` (`apps/spectracraft-gpui`) | Vulkan + Wayland / X11 | DirectX 11/12 + Win32 | Metal + AppKit |
| Paths & Keymaps | `platform::{temp_dir, app_data_dir, normalize_user_path}` + GPUI native keymaps | `$XDG_DATA_HOME` / `~/.local/share/spectracraft`, `Ctrl+Z` | `%APPDATA%\SpectraCraft`, quote stripping, `Ctrl+Z` | `~/Library/Application Support/SpectraCraft`, `Cmd+Z` |

---

## 2. Building and Testing on Linux, Windows, and macOS

Core CLI, QA, and DAW plugin host builds require **Rust 1.95+** (`rustup`). Native GPUI desktop builds (`apps/spectracraft-gpui`) use **Rust 1.100.0** (pinned in `apps/spectracraft-gpui/rust-toolchain.toml`).

### Linux (`x86_64-unknown-linux-gnu`)
Install system build headers required by `cpal` (ALSA) and `gpui_platform` (Vulkan/Wayland/X11/fontconfig/GTK):

```bash
sudo apt-get update
sudo apt-get install -y \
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
  libvulkan-dev \
  libgtk-3-dev

cargo test --locked
cargo test --manifest-path apps/spectracraft-gpui/Cargo.toml --locked
cargo build --manifest-path apps/spectracraft-gpui/Cargo.toml --locked --release
```

### Windows (`x86_64-pc-windows-msvc`)
Install the **Visual Studio Build Tools** ("Desktop development with C++") and the `x86_64-pc-windows-msvc` Rust toolchain (`1.100.0` for GPUI). WASAPI, Win32, COM `IFileDialog`, and DirectX come from the Windows SDK:

```powershell
cargo test --locked
cargo test --manifest-path apps/spectracraft-gpui/Cargo.toml --locked
cargo build --manifest-path apps/spectracraft-gpui/Cargo.toml --locked --release
```

Output executable: `apps\spectracraft-gpui\target\release\spectracraft-gpui.exe` (and CLI binaries `target\release\spectracraft-mono.exe`, `target\release\spectracraft-qa.exe`).

### macOS (`aarch64-apple-darwin` / `x86_64-apple-darwin`)
Install **Xcode Command Line Tools** (`xcode-select --install`). CoreAudio, AppKit, Metal, and `NSOpenPanel`/`NSSavePanel` come from the macOS SDK:

```zsh
cargo test --locked
cargo test --manifest-path apps/spectracraft-gpui/Cargo.toml --locked
cargo build --manifest-path apps/spectracraft-gpui/Cargo.toml --locked --release
```

Output executable: `target/release/spectracraft-gpui` (plus `spectracraft-mono` and `spectracraft-qa`).

### Automated CI Matrix
See [`.github/workflows/desktop-ci.yml`](./.github/workflows/desktop-ci.yml) for the GitHub Actions workflow covering `ubuntu-latest`, `windows-latest`, and `macos-latest`.

---

## 3. Tauri 2 Mobile Shell (iOS & Android — Mobile-Only)

For mobile platforms where upstream `gpui_platform` does not provide a UIKit or Android surface backend, SpectraCraft retains **Tauri 2** under `src-tauri/` (excluded from the root Cargo workspace via `exclude = ["src-tauri"]`) on top of the unchanged `spectracraft-mono` core crate (`default-features = false`, strictly GPUI-free):

- **`src-tauri/Cargo.toml`**: Standalone excluded workspace declaring `rust-version = "1.95"` and `crate-type = ["staticlib", "cdylib", "rlib"]` for iOS and Android linking.
- **`src-tauri/src/lib.rs`**: Uses `#[cfg_attr(mobile, tauri::mobile_entry_point)]`, resolves OS-granted sandbox directories via `tauri::Manager` (`app.path().app_cache_dir()` and `app.path().app_data_dir()` so iOS and Android never touch unwritable `/tmp` or `/data/local/tmp`), enforces owner-only permissions (`0o700`/`0o600`/`0o400`), pins active dry revisions against LRU eviction and enforces strict pipeline-parent lineage (`ARTIFACT_LINEAGE_MISMATCH`), releases `Mutex<TauriAppState>` across all heavy DSP/IO operations (Audit H06, M05), routes DAW exports through `export_for_editor_protected`, and exposes `activate_dry_revision`, `restore_session`, and opaque `tauri-media://` handles across workstation IPC commands.
- **`src-tauri/tauri.conf.json`**: Configures mobile minimums (`iOS.minimumSystemVersion = "15.0"`, `android.minSdkVersion = "26"`), points `frontendDist` to the committed static `src-tauri/mobile-shell` placeholder directory (requiring zero Node, Vite, React, or TypeScript build; interactive mobile controls remain unfinished while the native Rust IPC backend is compiled and unit-tested), and enforces a restrictive CSP (`default-src 'self'`, `media-src 'self' blob: data:`).
- **Automated CI**: `.github/workflows/desktop-ci.yml` verifies core + DAW `plugin-ffi` (with the strict GPUI/desktop isolation gate), native GPUI desktop on `ubuntu-latest`, `windows-latest`, and `macos-latest`, the excluded `src-tauri` Rust IPC crate, and mobile Rust core cross-compilation (`aarch64-linux-android` on Linux and `aarch64-apple-ios` on macOS).

### Mobile Tauri 2 Targets (iOS & Android)

Mobile scaffolds (`src-tauri/gen/apple` and `src-tauri/gen/android`) are generated on demand and intentionally git-ignored so signing certificates, Apple Team IDs, and Android keystores never enter version control:

```bash
# iOS (macOS + Xcode 15+ required)
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cargo tauri ios init
cargo tauri ios build

# Android (Android SDK API 26+ + NDK + JDK 17 required)
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo tauri android init
cargo tauri android build
```

Remaining mobile store-release prerequisites before App Store / Play Store distribution:
1. **Signing & Provisioning**: Configure Apple Developer Team ID / provisioning profiles for iOS and a release keystore for Android.
2. **Native Device Testing**: Verify on-device `AVAudioSession` (iPhone/iPad) and `AAudio`/`Oboe` + Storage Access Framework file import (Android) using Xcode and Android Studio.


