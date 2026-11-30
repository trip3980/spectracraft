# SpectraCraft — Cross-Platform Architecture & Build Guide

SpectraCraft uses a unified native Rust workspace with clear per-platform roles (locked in Stage 4): **GPUI (`apps/spectracraft-gpui`)** is the sole native desktop workstation across **Windows, Linux, and macOS**; **Tauri 2 (`src-tauri/`, excluded from the root workspace)** is the mobile-only packaging shell for **Android and iOS**; **core / CLI / DAW plugin-host (`spectracraft-mono --no-default-features --features plugin-ffi`)** stays strictly GPUI-free and UI-free; and the **Browser/Express workbench (`server.ts` + `src/`)** is an optional secondary surface.

See [`SPECTRACRAFT_SPEC.md`](./SPECTRACRAFT_SPEC.md) for the authoritative five-stage pipeline and invariants, and [`SPECTRACRAFT_BIBLE.md`](./SPECTRACRAFT_BIBLE.md) Section 22 for the Stage 4 decision record.

---

## 0. Supported Platform & GitHub CI Matrix (Stage 4 Locked Roles)

| Target Platform / Surface | Supported Shell / Crate | Workspace & Dependency Boundary | GitHub CI Expectation (`.github/workflows/desktop-ci.yml`) |
| --- | --- | --- | --- |
| **Windows (`x86_64`)** | Sole Native Desktop: `apps/spectracraft-gpui` (GPUI, DirectX 11/12, WASAPI) | Opt-in workspace member (`Rust 1.100.0`, single root `Cargo.lock`); enables `spectracraft-mono` `playback` + `dialogs` features | `native-gpui-desktop` on `windows-latest`: `cargo check/test/clippy/fmt --locked -p spectracraft-gpui` (live GPU/audio host smoke remains local) |
| **Linux (`x86_64` / `aarch64`)** | Sole Native Desktop: `apps/spectracraft-gpui` (GPUI, Vulkan/Wayland/X11, ALSA) | Opt-in workspace member (`Rust 1.100.0`, single root `Cargo.lock`); enables `playback` + `dialogs` | `native-gpui-desktop` on `ubuntu-latest`: `cargo check/test/clippy/fmt --locked -p spectracraft-gpui` |
| **macOS (`aarch64` / `x86_64`)** | Sole Native Desktop: `apps/spectracraft-gpui` (GPUI, Metal, CoreAudio) | Opt-in workspace member (`Rust 1.100.0`, single root `Cargo.lock`); enables `playback` + `dialogs` | `native-gpui-desktop` on `macos-latest`: `cargo check/test/clippy/fmt --locked -p spectracraft-gpui` |
| **Android (`aarch64`, `armv7`, `x86_64`)** | Mobile Packaging Only: `src-tauri/` (Tauri 2 Android) | Excluded from root workspace (`exclude = ["src-tauri"]`); links `spectracraft-mono` (`default-features = false`, strictly GPUI-free) | `mobile-core-cross-check` (`aarch64-linux-android` on `ubuntu-latest`) + `tauri-check` (`cargo check/test --locked --manifest-path src-tauri/Cargo.toml`); signed `.apk`/`.aab` & device audio tests run on local Android SDK/NDK host |
| **iOS (`aarch64`, simulator)** | Mobile Packaging Only: `src-tauri/` (Tauri 2 iOS) | Excluded from root workspace (`exclude = ["src-tauri"]`); links `spectracraft-mono` (`default-features = false`, strictly GPUI-free) | `mobile-core-cross-check` (`aarch64-apple-ios` on `macos-latest`) + `tauri-check` (`macos-latest`); signed `.ipa` & Xcode/AVAudioSession device tests run on local macOS/Xcode host |
| **DAW Plugin Host (VST3 / AU / AAX / CLAP wrappers later)** | `spectracraft-mono` (`--no-default-features --features plugin-ffi`) + `include/spectracraft_plugin.h` | Default workspace core (`Rust 1.95+`, unchanged C-ABI, zero UI/desktop/audio-device crates) | `rust-core-tests` on `ubuntu-latest`: `plugin-ffi` check + `plugin_host` tests + `cargo tree` isolation gate rejecting `gpui`, `gpui_platform`, `eframe`, `egui`, `rodio`, `rfd`; external SDK wrapper builds run out-of-repo |
| **Core CLI / QA (`spectracraft-mono`, `spectracraft-qa`)** | Root `default-members = ["spectracraft-mono"]` | Strictly GPUI-free (`Rust 1.95+`, `craft-libs` pins unchanged) | `rust-core-tests` (`cargo test --locked`, `cargo fmt --all --check`) + `source-manifest-and-advisories` (`SOURCE-SHA256.json`) |
| **Browser / Express Workbench (Optional Secondary Surface)** | `server.ts` + `src/` (React/Vite over local CLI binaries) | Optional decoupled surface; never replaces native Rust core or GPUI desktop | `frontend-checks` on `ubuntu-latest`: `npm ci`, `npm run lint`, TypeScript unit tests, `npm run build` |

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
- **Native GPUI Desktop (`apps/spectracraft-gpui`)**: Sole native desktop workstation across Linux, Windows, and macOS (legacy `egui`/`eframe` desktop retired in Stage 3). Built on pinned `gpui` / `gpui_platform` (Metal on macOS, DirectX 11/12 on Windows, Vulkan/Wayland/X11 on Linux) sharing `spectracraft-mono`'s `playback` (`rodio`/`cpal`), `dialogs` (`rfd`), `app_session`, `app_jobs`, `visualization`, and `daw_bridge` modules. Included as an opt-in workspace member (`default-members = ["spectracraft-mono"]`, `apps/spectracraft-gpui/rust-toolchain.toml` at Rust `1.100.0`) sharing the single root `Cargo.lock` while core, mobile (`src-tauri/`), and DAW plugin-host dependency trees stay strictly GPUI-free (`SC-WORKSPACE-01`).
- **Native Desktop Parity & Responsiveness Scope (Audit H13, M05, M06, H08)**:
  - **Stage 3/4 Scene & Multi-Mic Controls**: GPUI provides validated native numeric controls for room dimensions (`W`/`D`/`H`), source coordinates, up to 4 multi-mic slots (add/remove/select, `X`/`Y`/`Z` offset, polar pattern override), and 6-face surface material selection backed by `AppSession::set_rig` (`StudioRig::validate`). The interactive 2D/3D spatial room canvas remains a feature of the optional Browser/Express workbench (`src/components/StudioPlanCanvas.tsx`).
  - **Off-Thread Worker & Cache Refill**: All dialog WAV/Report/DAW/Preset exports and loads execute on `GpuiJobBridge`'s dedicated background utility worker (`UtilityOutcome`), overview visuals automatically refill on bounded LRU cache miss, and shorter excerpts map proportionally to their exact timeline sub-rectangle (`artifact_visible_subrect`) without horizontal stretching.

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
cargo test --locked -p spectracraft-gpui
cargo build --locked --release -p spectracraft-gpui
```

### Windows (`x86_64-pc-windows-msvc`)
Install the **Visual Studio Build Tools** ("Desktop development with C++") and the `x86_64-pc-windows-msvc` Rust toolchain (`1.100.0` for GPUI). WASAPI, Win32, COM `IFileDialog`, and DirectX come from the Windows SDK:

```powershell
cargo test --locked
cargo test --locked -p spectracraft-gpui
cargo build --locked --release -p spectracraft-gpui
```

Output executable: `target\release\spectracraft-gpui.exe` (and CLI binaries `spectracraft-mono.exe`, `spectracraft-qa.exe`).

### macOS (`aarch64-apple-darwin` / `x86_64-apple-darwin`)
Install **Xcode Command Line Tools** (`xcode-select --install`). CoreAudio, AppKit, Metal, and `NSOpenPanel`/`NSSavePanel` come from the macOS SDK:

```zsh
cargo test --locked
cargo test --locked -p spectracraft-gpui
cargo build --locked --release -p spectracraft-gpui
```

Output executable: `target/release/spectracraft-gpui` (plus `spectracraft-mono` and `spectracraft-qa`).

### Automated CI Matrix
See [`.github/workflows/desktop-ci.yml`](./.github/workflows/desktop-ci.yml) for the GitHub Actions workflow covering `ubuntu-latest`, `windows-latest`, and `macos-latest`.

---

## 3. Tauri 2 Mobile Shell (iOS & Android — Mobile-Only)

For mobile platforms where upstream `gpui_platform` does not provide a UIKit or Android surface backend, SpectraCraft retains **Tauri 2** under `src-tauri/` (excluded from the root Cargo workspace via `exclude = ["src-tauri"]`) on top of the unchanged `spectracraft-mono` core crate (`default-features = false`, strictly GPUI-free):

- **`src-tauri/Cargo.toml`**: Standalone excluded workspace declaring `rust-version = "1.95"` and `crate-type = ["staticlib", "cdylib", "rlib"]` for iOS and Android linking.
- **`src-tauri/src/lib.rs`**: Uses `#[cfg_attr(mobile, tauri::mobile_entry_point)]`, resolves OS-granted sandbox directories via `tauri::Manager` (`app.path().app_cache_dir()` and `app.path().app_data_dir()` so iOS and Android never touch unwritable `/tmp` or `/data/local/tmp`), enforces owner-only permissions (`0o700`/`0o600`/`0o400`), pins active dry revisions against LRU eviction and enforces strict pipeline-parent lineage (`ARTIFACT_LINEAGE_MISMATCH`), releases `Mutex<TauriAppState>` across all heavy DSP/IO operations (Audit H06, M05), routes DAW exports through `export_for_editor_protected`, and exposes `activate_dry_revision`, `restore_session`, and opaque `tauri-media://` handles across workstation IPC commands.
- **`src-tauri/tauri.conf.json`**: Configures mobile minimums (`iOS.minimumSystemVersion = "15.0"`, `android.minSdkVersion = 26`) and a restrictive CSP (`default-src 'self'`, `media-src 'self' blob: data:`).
- **Mobile & Touch WebView UX**: `index.html`, `src/index.css`, `src/App.tsx`, `src/components/MenuBar.tsx`, `src/components/AudioViewport.tsx`, `src/components/StudioPlanCanvas.tsx`, and `src/lib/useAudioEngine.ts` support `viewport-fit=cover`, `100dvh`, safe-area inset padding (`env(safe-area-inset-*)`), `touch-none` pointer gestures on all interactive audio/spatial canvases, a responsive slide-over drawer for the Right Tabbed Panel on `< 900px` phone screens, and iOS Safari/WKWebView `AudioContext.resume()` clock anchor resynchronization.
- **Automated CI**: `.github/workflows/desktop-ci.yml` verifies core + DAW `plugin-ffi` (with the strict GPUI/desktop isolation gate), native GPUI desktop on `ubuntu-latest`, `windows-latest`, and `macos-latest`, the excluded `src-tauri` crate, and mobile Rust core cross-compilation (`aarch64-linux-android` on Linux and `aarch64-apple-ios` on macOS).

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


