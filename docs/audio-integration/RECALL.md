# SpectraCraft native Rust integration: restart context

Updated: December 1, 2026. Record revision: 5. Package: 1.0.0.

## Objective

Build meaningful measurement, analysis, and fresh resynthesis directly in SpectraCraft's existing Rust engine. SpectraCraft is permanently a **native Rust program only** (`apps/spectracraft-gpui` sole desktop, `src-tauri` mobile-only, `spectracraft-mono` UI-free core/CLI/plugin-host; `SC-PLATFORM-01`). All legacy React, Express, and TypeScript web workstation files have been permanently removed. Google AI Studio must explicitly read repository records when resuming; automatic document discovery and permanent conversation memory are not assumed.

## Standing decisions

Keep new domain algorithms in owned Rust modules under `spectracraft-mono`. Preserve existing low-level Rust primitives and `craft-libs` foundations (`PACKAGE_MANIFEST.json` SHA-256 `1bfdb0421cbec956cace2387c983323e3faac252fdd19d48124a922f09d422b9` untouched). External projects provide method or product references. WORLD/Essentia C++ integration, Python runtimes, browser/TypeScript surfaces, plugin-host substitution, subprocess DSP, wholesale vendoring, and empty wrapper modules are outside the plan.

Preserve the canonical five stages, one-source contract, immutable evidence, generated dry before downstream work, dry-only surgical editing, independent bypass, uncertainty, and revision-bound approval. A single source may contain chords and overlapping ringing. Synthesis-facing data excludes original PCM, original phase, sampled attacks, copied residuals, encoded source fragments, and source-opening capabilities.

Use the shared Rust session/ledger/jobs architecture (`AppSession` + `JobRunner` on GPUI desktop, `RevisionLedger` on Tauri mobile). Keep heavy processing outside GPUI callbacks. Keep measurement displays observational.

## Current progress (`record_revision: 5` — Native-Rust-Only Unification & GPUI/Tauri Verification)

- **P1–P3 (Shared Rust route, measurements & solo-voice reconstruction — IMPLEMENTED / PASS in native Rust)**: `Performance::{evidence_sha256, reusable_analysis_capability, validate_source_free_packet, apply_note_patches, summarize_notes}`, `ArtifactMeasurement` (`metrics.rs`, narrow `loudness` feature), and `voice_model.rs` (`D07`, 18 solo-voice profiles routed to `SoloVoice`, 5 multi-source ensembles blocked as `Unsupported`) are unified across `spectracraft-mono`, `spectracraft-qa`, `apps/spectracraft-gpui`, and `src-tauri`.
- **P5 & Native-Rust-Only Unification (`SC-PLATFORM-01`)**:
  - Consolidated multi-revision ledger/lineage/CAS/restore into `spectracraft-mono/src/session_ledger.rs` (`RevisionLedger`); added atomic native project save/reopen (`NativeProjectManifest`, `project.json`, `SaveKind::FullSession`), session close, and Stage 1 per-note cue patching (`begin_note_patch_dry_request`) to `AppSession` and `apps/spectracraft-gpui`.
  - Removed the entire legacy TypeScript/React/Express surface (`52` files across `server.ts`, `src/`, `vite.config.ts`, `tsconfig.json`, `index.html`, `package-lock.json`, `public/`) and `frontend-checks` CI job; pointed `src-tauri/tauri.conf.json` to static `src-tauri/mobile-shell`.
  - **Verified PASS on Linux native toolchain (`rustc 1.100.1`)**: `cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi`, `cargo tree` `plugin-ffi` isolation (`0` UI/`ebur128` crates), `cargo check --locked -p spectracraft-gpui`, `cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings` (`0` warnings), `gpui_full_standalone_journey_import_generate_edit_undo_export_save_close_reopen_play` (`1/1 PASS`), `cargo check --locked --manifest-path src-tauri/Cargo.toml` (`0` warnings), and `SOURCE-SHA256.json` (`69/69`, SHA-256 `01d6780479c0a0540cf39f08e8ec68a6b65b9c856fdfe13f0a78b3fe2b32c744`).

## Unresolved matters

Physical GPU/audio hardware interactive runs, Windows/macOS/Android/iOS native host builds, licensed real-recording qualification (`VocalSet`, `Monniaux Slow solo`, `GuitarSet`, `Iowa MIS`, `URMP` for `V14`), P4 non-voice family expansions, and human raw + gain-matched listening review (`V18`) remain open.

## Next action

Run GitHub Actions `desktop-ci.yml` across Linux/Windows/macOS/Android/iOS runners, stage licensed solo-voice and guitar WAV corpora locally for `spectracraft-qa qualify-sources` (`V14`), and conduct revision-bound raw and gain-matched human listening review (`V18`) before starting P4 instrument increments.

