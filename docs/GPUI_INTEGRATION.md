# SpectraCraft Native GPUI Desktop Foundation

> **Status**: **Sole Native Desktop Foundation** (`apps/spectracraft-gpui/`).
> **Workspace & Legacy Status**: `apps/spectracraft-gpui/` is isolated in root `[workspace] exclude` (`exclude = ["apps/spectracraft-gpui", "src-tauri", "research/spectracraft-causal-lab"]`, `apps/spectracraft-gpui/rust-toolchain.toml` pinned to Rust `1.100.0`) so root `Cargo.lock`, core crates (`crates/sc-{core,reperform,instruments}`, `spectracraft-mono`), CLI, mobile (`src-tauri/`), and DAW plugin-host (`spectracraft-mono --no-default-features --features plugin-ffi`) dependency trees remain strictly GPUI-free (`SC-WORKSPACE-01`, 0 GPUI packages in root `Cargo.lock`). The legacy `egui`/`eframe` desktop (`spectracraft-desktop`) was retired in Stage 3; Tauri 2 (`src-tauri/`) remains mobile-only and excluded from the root workspace.
> **Honest Hardware Verification Note**: Headless GPUI logic, tile cache, and DAW bundle state round-trip tests are wired in `apps/spectracraft-gpui/` and enforced in `.github/workflows/desktop-ci.yml` across Linux, Windows, and macOS; physical GPU/display-server rendering and real OS audio-device audition remain `NOT RUN` inside this headless Linux container.

---

## 1. Phase 0 — Baseline Inspection & MSRV Reconciliation

### Working Tree State vs. Inspection Reference
- **Inspection reference SHA**: `9fbd775800b039f77cb6c9a901a458a0dadb715a` (published `main` baseline).
- **Historical Phase 0 baseline notes (pre-Stage-3)**:
  - Workspace has no `.git` metadata directory in this container; all unpushed audit corrections (`H1–H15`, `M1–M18`), `SPECTRACRAFT_BIBLE.md` Sections 00–20 (`SC-*`), `AUDIT_PROGRESS.md`, `GEMINI.md`, and `source_qualification.rs` were preserved intact (the legacy `desktop.rs` binary preserved during Phase 0/1/2 was subsequently retired in Stage 3).
  - Four pre-existing baseline Rust integration test failures observed prior to GPUI work (`audio_engineering_suite::test_01_white_noise_full_band`, `audio_engineering_suite::test_03_sine_sweep_20hz_to_20khz`, `solo_instrument_verification::known_geometry_ir_and_independent_snr_estimator_fixtures`, and `technical_report_sweep::mandatory_10s_sine_sweep_before_after_report_and_export`) were subsequently diagnosed and resolved without lowering safety gates (179 passed, 0 failed, 1 ignored across `spectracraft-mono` on Rust `1.100.0`).
  - Pre-existing `spectracraft-desktop` compile mismatches discovered during Phase 0 (`rig.validate(...)`, `LooseProfileLibrary.instrument_families`, 10-tuple `post_dry_fingerprint`, and `DryListeningChecklist` test fields) were repaired for Stage 1–2 continuity before the legacy `egui` desktop was retired in Stage 3.

### Toolchain & MSRV Reconciliation
| Component | Declared / Pinned Rust Version | Edition | Notes |
| --- | --- | --- | --- |
| Root workspace (`Cargo.toml`), `spectracraft-mono`, `src-tauri` | `rust-version = "1.95"` | 2021 | Core `spectracraft-mono` and Tauri shell align with pinned `craft-atomic` (`1.95`) and do NOT depend on Zed's GPUI toolchain. |
| Pinned `craft-libs` (`05b99ee5dcd64f2c954a693ef361301214ddc3c7`) | `craft-atomic` inherits `1.95` | 2021 | Preserved unchanged behind `report_export.rs` and `settings_store.rs`. |
| Sole Native GPUI Desktop (`apps/spectracraft-gpui/rust-toolchain.toml`) | `channel = "1.100.0"` | 2024 | Matches pinned Zed snapshot `ed8dc1b6ca115f3ce70117ebb448dfb61ea030bf` (`gpui 0.2.2`, `gpui_platform 0.1.0`, Apache-2.0). |

### Dependency Isolation (`SC-WORKSPACE-01`)
- Root `Cargo.toml` sets `members = ["crates/sc-core", "crates/sc-reperform", "crates/sc-instruments", "spectracraft-mono"]`, `default-members = ["crates/sc-core", "crates/sc-reperform", "crates/sc-instruments", "spectracraft-mono"]`, and `exclude = ["apps/spectracraft-gpui", "src-tauri", "research/spectracraft-causal-lab"]`, with `[workspace.dependencies]` as the single source of truth for shared headless crates (`craft-libs` pins, `hound`, `rustfft`, `serde`, `serde_json`).
- Root `Cargo.lock` contains **zero** GPUI/`wgpu`/`zed` packages so headless core/plugin/mobile builds never fetch GPUI Git packs; `apps/spectracraft-gpui/Cargo.toml` pins Zed snapshot `ed8dc1b6ca115f3ce70117ebb448dfb61ea030bf` (`gpui 0.2.2`, `gpui_platform 0.1.0`) directly and links `spectracraft-mono`, `sc-reperform`, and `sc-instruments` by path.
- Plain `cargo check`/`cargo test`/`cargo build` commands never pull GPUI. Build, test, and lint GPUI explicitly via `cargo ... --manifest-path apps/spectracraft-gpui/Cargo.toml` using `apps/spectracraft-gpui/rust-toolchain.toml` (`1.100.0`).
- CI enforces both the `cargo tree` isolation gate (`cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi`) and `cargo deny --manifest-path apps/spectracraft-gpui/Cargo.toml --config deny.toml check advisories bans licenses sources`, confirming zero `gpui`, `gpui_platform`, `eframe`, `egui`, `rodio`, or `rfd` across the entire core/plugin/mobile dependency tree.
- `spectracraft-mono/Cargo.toml` exposes fine-grained `playback = ["dep:rodio"]` and `dialogs = ["dep:rfd"]` features consumed by `apps/spectracraft-gpui`, while the retired `desktop` (`eframe`) feature and `egui_kittest` dev-dependency were removed in Stage 3.

---

## 2. Architecture & Non-Negotiable Boundaries

```
spectracraft-mono (framework-neutral Rust engine)
├── src/app_session.rs      # Authoritative AppSession, immutable Arc<AudioArtifact>,
│                           # SessionEpoch, CompletionGuard, DryReviewRecord (SC-GOV-04),
│                           # actual-audio Undo/Redo, atomic export & preset save/load
├── src/app_jobs.rs         # Bounded worker pool (1..=4 threads, bounded queue),
│                           # CancellationToken, preview coalescing, explicit shutdown/join
├── src/visualization.rs    # Canonical Peaks, to_dbfs, Spectrum, Visual, and bounded LRU
│                           # SpectrogramTileCache (zero UI framework types)
├── src/platform.rs         # Fine-grained features: playback (rodio), dialogs (rfd) (eframe removed in Stage 3)
├── src/report_export.rs    # Pinned craft-pdf / craft-atomic isolation layer (unchanged)
└── src/settings_store.rs   # Pinned craft-settings isolation layer (unchanged)

apps/spectracraft-gpui (sole native GPUI desktop in [workspace] exclude — Windows/Linux/macOS)
├── src/main.rs             # gpui_platform::application() bootstrap + window options
├── src/app.rs              # SpectraCraftGpuiApp entity, keyboard actions, WeakEntity worker wakeups, DAW target/bit-depth export + live EngineStateSnapshot
├── src/bridge.rs           # GpuiJobBridge wrapping JobRunner + 64-tile / 32 MiB SpectrogramTileCache
├── src/transport.rs        # TransportController wrapping rodio AudioPlayback (clock owned by audio)
├── src/audio_canvas.rs     # Custom GPUI canvas: cached RenderImage tiles + peaks + selection + playhead + Bezier pitch spine
├── src/inspector.rs        # Five-stage & HDR vector-stem inspector, SC-GOV-04 review checklist, DAW bundle & atomic export
├── src/help_about.rs       # Native F1 / Escape Help & About modal reference
└── src/theme.rs            # ArtCraft dark palette (#0b0c0e / #121417 / #171a1f) & tabular typography
```

### Enforced Invariants
1. **Single-source five-stage order**: `Stage 1 Dry -> Stage 2 Surgical (dry only) -> Stage 3 Mic -> Stage 4 Room -> Stage 5 Plugin`.
2. **Source-free synthesis**: Stages 1–5 never open or blend original PCM; bypassing Mic/Room/Plugin never substitutes original PCM (verified bit-identical to dry when all bypassed).
3. **Immutable `Arc<AudioArtifact>` provenance**: Every buffer carries `id`, `origin`, `sample_rate`, `channels`, `frames`, `sha256`, `parent_id`, and `config_digest`.
4. **Validated publication boundary**: Every async completion carries a `CompletionGuard` (`session_id`, `epoch`, `request_seq`, `expected_parent_id`, `config_digest`) validated before mutating `AppSession`.
5. **Thread discipline**: All DSP, FFT, WAV decoding, hashing, and disk writes run in `JobRunner` off UI callbacks; GPUI and blocking I/O never enter audio render callbacks.
6. **Revision-bound listening review (`SC-GOV-04`)**: Approval binds to exact `dry.sha256` and clears on source swap, dry regeneration, Stage 2 edit, or settings-only preset load.
7. **Display isolation**: `DisplayState` (`take`, `view_range`, `display_max_hz`, `scale`) is isolated from audio buffers, `SessionEpoch`, and transport clock.
8. **Honest persistence & export**: Settings-only JSON saves are labeled `SaveKind::SettingsPreset`; stale post-dry captures are blocked from `ExportTarget::CurrentCapture`; overwriting the original source WAV is refused.

---

## 3. Explicit Performance Budgets (Defined Before Measurement)

| Metric | Target Budget | Measurement Status |
| --- | --- | --- |
| Playhead-only redraw FFT executions | **0 FFTs** (100% tile cache hit) | **VERIFIED** in headless unit tests (`tile_cache_does_zero_ffts_on_playhead_redraw_and_enforces_lru_eviction`) |
| Bounded spectrogram tile cache memory | **<= 64 tiles / <= 32 MiB** | **VERIFIED** structurally & in LRU eviction unit test |
| Background worker threads | **2 workers (clamped 1..=4)**, joined on Drop/shutdown | **VERIFIED** in `runner_bounds_concurrency_coalesces_previews_and_shuts_down_cleanly` |
| Bounded pending job queue | **<= 16 pending**, preview coalescing on `PostDry` & `OverviewVisual` | **VERIFIED** in `app_session_jobs` integration test |
| Live GPU frame time / 60 fps scrolling & scrubbing | **<= 16.6 ms p95** | **NOT RUN** (headless container lacks GPU/display server) |
| Live OS audio output latency / underruns | **0 audible glitches** | **NOT RUN** (headless container lacks audio hardware) |

---

## 4. Verification Ledger (Stage 3 — Single Unified `Cargo.lock`)

**Toolchain**: `rustc 1.100.0 (0ef1bc386 2026-11-09)`, `cargo 1.100.0`, `node v22.23.5`, `tsc`, `vite`.
**Unified Lockfile Audit**:
- Single root `Cargo.lock` (Stage 3 re-locked after retiring `eframe`/`egui`/`egui_kittest`; unused `[dev-dependencies] png` removed from `spectracraft-mono` in post-Stage-3 dead-weight pass; `apps/spectracraft-gpui/Cargo.lock` deleted in Stage 2).
- All 3 `storytold/craft-libs` pins preserved at `05b99ee5dcd64f2c954a693ef361301214ddc3c7`; `gpui` / `gpui_platform` pinned to Zed rev `ed8dc1b6ca115f3ce70117ebb448dfb61ea030bf` (Apache-2.0); all 7 Git sources match root `/deny.toml` 1:1.
- Full `cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi` contains **zero** `gpui`, `gpui_platform`, `eframe`, `egui`, `rodio`, or `rfd` crates.

| Verification Target | Exact Command | Result |
| --- | --- | --- |
| Core lib + DAW `plugin-ffi` check | `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` | **PASS** |
| Core & `plugin-ffi` full `cargo tree` isolation gate | `cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi` | **PASS (0 forbidden crates)** |
| Workspace `update_manager` unit tests | `cargo test --locked -p spectracraft-mono --lib update_manager:: -- --test-threads=1` | **PASS (9/9)** |
| Core unit tests (pre-removal Step A snapshot) | `cargo test --locked -p spectracraft-mono --lib` | **PASS (140/140)** |
| Core `plugin-ffi` unit tests (pre-removal Step A snapshot) | `cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi` | **PASS (141/141)** |
| Mobile Android core cross-check (Step A snapshot) | `cargo check --locked -p spectracraft-mono --lib --no-default-features --target aarch64-linux-android` | **PASS** |
| Native GPUI headless tests & strict Clippy | `cargo test --manifest-path apps/spectracraft-gpui/Cargo.toml` / `cargo clippy --manifest-path apps/spectracraft-gpui/Cargo.toml --all-targets -- -D warnings` | **CI ENFORCED** across Linux, Windows, and macOS in `.github/workflows/desktop-ci.yml` (`apps/spectracraft-gpui` standalone manifest) |
| Source integrity manifest | `node scripts/verify-source-manifest.mjs` | **PASS** |
| Live GPU / Wayland / X11 interactive GPUI window | *(requires physical display server + GPU driver)* | **NOT RUN** |
| Live OS audio output hardware audition | *(requires physical ALSA/CoreAudio/WASAPI audio device)* | **NOT RUN** |
| Windows, macOS, iOS, Android native builds & `cargo deny` | *(covered by `.github/workflows/desktop-ci.yml` / real host)* | **NOT RUN** |

---

## 5. Workspace Exclude Isolation Guarantee (`SC-WORKSPACE-01`)

`apps/spectracraft-gpui/` is isolated in root `[workspace] exclude` (`exclude = ["apps/spectracraft-gpui", "src-tauri", "research/spectracraft-causal-lab"]`):

1. **Zero GPUI leakage into core/mobile/DAW dependency trees**: `crates/sc-{core,reperform,instruments}`, `spectracraft-mono --no-default-features`, `spectracraft-mono --no-default-features --features plugin-ffi`, and `src-tauri/` (iOS/Android mobile-only) never depend on `gpui` or `gpui_platform`, and root `Cargo.lock` contains zero GPUI packages.
2. **Unified CI enforcement**: `.github/workflows/desktop-ci.yml` enforces the full `cargo tree` isolation gate in `rust-core-tests`, runs `native-gpui-desktop` (`cargo ... --manifest-path apps/spectracraft-gpui/Cargo.toml`) across Linux, Windows, and macOS, and validates `cargo deny --manifest-path apps/spectracraft-gpui/Cargo.toml --config deny.toml`.
3. **Deliberate pin-bump discipline (`SC-WORKSPACE-02`)**: Any future bump of the pinned `gpui` / `gpui_platform` revision in `apps/spectracraft-gpui/Cargo.toml` must be accompanied by a matching `/deny.toml` update and verified across Linux, Windows, and macOS on Rust `1.100.0`.
4. **Permanent native-Rust-only surface roles (`SC-PLATFORM-01`)**: `apps/spectracraft-gpui` is the sole native desktop workstation (Windows, Linux, macOS); `src-tauri/` remains excluded from the root workspace and mobile-only (Android, iOS, backed by `spectracraft_mono::session_ledger::RevisionLedger`); `spectracraft-mono` owns all DSP, CLI/QA, `AppSession`/`JobRunner`, and GPUI-free DAW plugin-host (`plugin-ffi`) state (`spectracraft-state.json`). Zero browser, React, Express, or TypeScript surfaces are supported.
