# SpectraCraft Audit Implementation Progress

## Authority and scope

The canonical [SPECTRACRAFT_SPEC.md](SPECTRACRAFT_SPEC.md) remains authoritative. The [SPECTRACRAFT_BIBLE.md](SPECTRACRAFT_BIBLE.md) supplies operational requirements (Sections 00–20) and the stable `SC-*` identifiers referenced below.

This ledger preserves the original **33 audit findings: H1–H15 and M1–M18**. The original audit reviewed commit [`9fbd775800b039f77cb6c9a901a458a0dadb715a`](https://github.com/trip3980/spectracraft/tree/9fbd775800b039f77cb6c9a901a458a0dadb715a) on November 26, 2026. No Critical exploit was confirmed. High findings include release blockers, data-integrity failures, and explicitly qualified network exposure.

All implementation paths below are repository-relative. Historical container toolchain note (pre-Stage-3 through Stage 3): `node v22.23.5`, `npm`, `tsx`, `tsc`, `vite`, headless Chromium (`playwright-cli`), and a temporary `/tmp` Rust `1.100.0` toolchain (`cargo`, `rustc`, `rustfmt`, `clippy`, Linux ALSA/X11/Wayland/Vulkan/GTK3 `-dev` headers) were executed for TypeScript/Express/UI/manifest, core `spectracraft-mono` (`--lib`, `--test app_session_jobs`, and historical pre-Stage-3 `--features desktop --bin spectracraft-desktop`), and native `apps/spectracraft-gpui` verification (sole native desktop after Stage 3). `cargo-tauri` / WebKit2GTK packaging, `cargo-audit`, physical GPU/display/audio hardware, macOS/Windows native builds, and licensed real-recording corpora remain unavailable in this headless Linux container and stay honestly marked `NOT RUN` or `BLOCKED`.

## Status definitions

| Implementation status | Required meaning |
| --- | --- |
| Pending | Remediation has not begun or no implementation evidence has been recorded. |
| In Progress | Remediation work has begun; the record identifies the current change and next action. |
| Implemented | Relevant code changes exist in the working tree, but required acceptance evidence remains incomplete or host-toolchain-blocked. |
| Verified | The required acceptance scenarios passed for the identified implementation, platform, and artifact scope. |
| Blocked | A concrete dependency, access limitation, unavailable environment, or unresolved behavior prevents progress; the record identifies the blocker and next action. |

Verification results use **PASS**, **FAIL**, and **NOT RUN** independently of implementation status. A failing check remains FAIL. An unavailable or unexecuted check remains NOT RUN. Documentation changes cannot promote an implementation status to Implemented or Verified.

## Prior audit baseline versus remediation proof

The prior audit reported successful TypeScript checking, a Vite production build, 52 existing TypeScript tests, and `cargo build --locked --lib --bins` against the baseline. The prior audit also reproduced a failing solo-instrument integration test and observed failing desktop CI jobs before native build stages. Those results describe the baseline and do not certify subsequent changes.

The existing backend queue limits Rust processing to four active jobs and twelve waiting jobs. Reviewed canonical synthesis paths did not demonstrate original-PCM leakage.

## High-priority findings

| ID and original finding | Original severity and qualification | Bible requirements | Relevant implementation and existing test paths | Proposed observable acceptance scenario | Implementation | Remediation verification |
| --- | --- | --- | --- | --- | --- | --- |
| **H1 — Packaged Tauri cannot execute the main workstation workflow** | High — release blocker; incomplete standalone operation acknowledged in README. | `SC-PLATFORM-01` | `src-tauri/tauri.conf.json`; `src-tauri/Cargo.toml`; `src-tauri/src/lib.rs`; `src/lib/transport.ts`; `src/lib/transport.test.ts`; `src/App.tsx`; `src/components/ExportModal.tsx` | An installed application with Node and Express absent imports WAV, analyzes cues, regenerates dry audio, applies a region edit, renders capture, plays audio, generates a report, and exports through the native transport across desktop and mobile sandboxes. | Implemented | PASS (TS `TauriTransport` unit test) / NOT RUN (Rust `src-tauri` build & packaged smoke test — `cargo`/`cargo-tauri` unavailable in container) |
| **H2 — The egui desktop has a confirmed compilation error** *(historical — legacy `egui` desktop retired in Stage 3; superseded by `apps/spectracraft-gpui`)* | High — release blocker (`preamp_drive` E0063). | `SC-VERIFY-01` | Historical `spectracraft-mono/src/bin/desktop.rs` (deleted in Stage 3); `spectracraft-mono/src/pipeline.rs`; `.github/workflows/desktop-ci.yml` | Historical pre-Stage-3 gate: `cargo check --locked --features desktop --bin spectracraft-desktop` passed prior to Stage 3 retirement; active native desktop gate is now `cargo test --locked -p spectracraft-gpui`. | Verified (historical pre-Stage-3) / Superseded by Stage 3 GPUI retirement | PASS (historical pre-Stage-3 `spectracraft-desktop`: 12/12 passed on Rust 1.100.0 prior to retirement; active GPUI CI host gates pending) |
| **H3 — The release audio verification gate fails, and heuristic labels overstate the evidence** | High — failing release gate and report reliability. | `SC-DSP-05` | `spectracraft-mono/src/translation_layer.rs`; `spectracraft-mono/src/technical_report.rs`; `spectracraft-mono/tests/solo_instrument_verification.rs`; `spectracraft-mono/src/source_qualification.rs` | The existing solo-instrument synthetic control passes without suppressing assertions or lowering thresholds; real-archive runs require explicit `SPECTRACRAFT_ARCHIVE_WAV` with manifest provenance (no synthetic fallback or hardcoded attribution); independent fixtures separate measured behavior from uncertain mono estimates. | Verified (synthetic control) / Blocked (real-archive recording) | PASS (`solo_instrument_verification` 3 passed / 1 ignored requiring real archive recording on Rust 1.100.0 prior to container `/tmp` reset; real-archive recording NOT RUN / BLOCKED) |
| **H4 — Asynchronous completions can overwrite a different session or dry revision** | High — cross-session state corruption. | `SC-STATE-02` | `src/lib/sessionState.ts`; `src/lib/sessionState.test.ts`; `src/App.tsx`; `spectracraft-mono/src/app_session.rs`; `spectracraft-mono/tests/app_session_jobs.rs`; `spectracraft-mono/src/bin/desktop.rs` | A delayed job for source A cannot publish audio, metadata, or IDs after source B opens, the session closes, or a consuming revision changes; accepted work commits only against captured dependencies. | Verified (Web/TS, shared Rust `AppSession` & `desktop.rs`) | PASS (TS `sessionState.test.ts` + Rust `app_session_jobs` 4/4 + `spectracraft-desktop` 12/12) |
| **H5 — Exports, reports, and approval can refer to wrong audio revision** | High — incorrect deliverables and invalid review state. | `SC-STATE-03`; `SC-STATE-04`; `SC-GOV-04` | `server.ts`; `src/App.tsx`; `src/components/ExportModal.tsx`; `src/lib/contract.ts`; `src/lib/contract.test.ts`; `src/lib/sessionState.ts`; `spectracraft-mono/src/app_session.rs`; `spectracraft-mono/src/bin/desktop.rs`; `src-tauri/src/lib.rs` | Unknown/expired nonempty selectors fail explicitly (`404`/`410`); stale capture cannot export as current; changed dry audio loses prior approval; `contract.ts` & `contract.test.ts` reconciled with canonical Section 14 Candidate policy (`SC-GOV-04`). | Verified (Web/TS, Express, shared Rust & `egui`) / Implemented (Tauri) | PASS (TS + live HTTP `404` + Rust `app_session_jobs` & `desktop` tests) / NOT RUN (Tauri build) |
| **H6 — Saved native sessions cannot restore the audio project** | High — work preservation and misleading session restoration. | `SC-PROJECT-01`; `SC-PROJECT-02` | `spectracraft-mono/src/app_session.rs`; `spectracraft-mono/src/bin/desktop.rs`; `src/lib/sessionState.ts`; `src/lib/sessionState.test.ts`; `src/App.tsx` | Save an edited project, restart, reopen, and recover verified source/cue identities, effective settings, accepted edits, history, and revision-bound review; legacy control-only files import as presets without unbound approval. | Verified (Web/TS, shared Rust & `egui` desktop) | PASS (TS `sessionState.test.ts` + Rust `app_session_jobs` & `desktop` tests) |
| **H7 — “Undo Dry Region Edit” does not undo committed audio, and editing remains available on processed views** | High — destructive editing semantics. | `SC-EDIT-01`; `SC-EDIT-02` | `src/lib/sessionState.ts`; `src/lib/sessionState.test.ts`; `src/App.tsx`; `spectracraft-mono/src/region_edit.rs`; `spectracraft-mono/src/app_session.rs` | Apply, Undo, and Redo restore exact dry revisions; Stage 2 bypass returns Stage 1 base; selection history stays independent; processed/difference/layer views block dry-edit submission. | Verified (Web/TS & shared Rust `AppSession`) | PASS (TS `sessionState.test.ts` + Rust `app_session_jobs` + GPUI `#[gpui::test]`) |
| **H8 — Browser visualization uses the wrong sample rate after decoding** | High — incorrect timeline and frequency coordinates. | `SC-MEDIA-01` | `src/lib/audioCanvas.ts`; `src/lib/audioCanvas.test.ts`; `src/components/AudioViewport.tsx`; `src/App.tsx`; `spectracraft-mono/src/visualization.rs` | Sources at 8, 44.1, 48, and 96 kHz decoded into different playback-context rates retain correct impulse times, tone labels, and edit bounds. | Verified | PASS (TS `audioCanvas.test.ts` + Rust `visualization::tests` 3/3) |
| **H9 — The Express bridge exposes privileged operations without authentication** | High when reachable from another machine. | `SC-SEC-01` | `src/lib/serverSecurity.ts`; `src/lib/serverSecurity.test.ts`; `server.ts`; `.env.example` | Default startup binds loopback `127.0.0.1`; remote/non-loopback mode enforces Bearer auth; forged `X-Forwarded-Host` cannot bypass Origin validation; admin maintenance gated & disabled in production. | Verified | PASS (TS `serverSecurity.test.ts` + live HTTP `403 FORBIDDEN_ORIGIN`) |
| **H10 — Starting a second server deletes the first server’s active work** | High — destructive lifecycle race. | `SC-STORE-01` | `src/lib/serverSecurity.ts`; `src/lib/serverSecurity.test.ts`; `server.ts` | Exclusive `.server-owner.lock` + per-PID isolation ensure a second live server performs zero destructive cleanup of the first server's storage. | Verified | PASS (TS `serverSecurity.test.ts`) |
| **H11 — A missing media file can crash the entire Express process** | High — availability failure. | `SC-STORE-02` | `src/lib/serverSecurity.ts`; `src/lib/serverSecurity.test.ts`; `server.ts` | `ArtifactLeaseManager` + `fs.promises.open` + `fd.stat()` + error-handled `stream.pipeline` prevent crashes on missing files, read faults, or disconnects across all write/read routes. | Verified | PASS (TS `serverSecurity.test.ts` + live HTTP `404 ARTIFACT_NOT_FOUND`) |
| **H12 — Dependency updates can leave a partially modified workspace despite promised rollback** | High — workspace integrity. | `SC-UPDATE-01` | `spectracraft-mono/src/update_manager.rs` | Exclusive RAII `.spectracraft-update.lock`, isolated temp `StagedWorkspace`, subprocess timeout + kill, atomic publish, and SHA-256 verified-bytes rollback + 6 Rust unit tests. | Verified | PASS (`cargo test --locked -p spectracraft-mono --lib update_manager::` 6/6) |
| **H13 — Malformed microphone state can panic the native engine** | High — imported-state and IPC reliability. | `SC-API-01` | `spectracraft-mono/src/studio_catalog.rs`; `spectracraft-mono/src/pipeline.rs`; `spectracraft-mono/src/capture.rs`; `spectracraft-mono/src/bin/spectracraft-qa.rs`; `src-tauri/src/lib.rs` | Fallible `StudioRig::validate`, panic-free `active_mic`, explicit `"all_mics_disabled"` silence, validated CLI/Tauri/engine inputs + Rust unit tests. | Verified (Core Rust) / Implemented (Tauri) | PASS (`spectracraft-mono --lib` 129/129) / NOT RUN (Tauri build) |
| **H14 — Capture exports truncate room decay** | High — exported-audio correctness. | `SC-DSP-03` | `spectracraft-mono/src/pipeline.rs`; `spectracraft-mono/src/capture.rs`; `spectracraft-mono/src/acoustics_physics.rs`; `spectracraft-mono/src/bin/spectracraft-qa.rs`; `spectracraft-mono/tests/technical_report_sweep.rs` | Dynamic FDN decay tail drains to `-90 dB` (up to `10.0 s`), multi-mic max-length buffer, separate offline export vs fixed-block `run_post_dry_pipeline_fixed_block` + concrete room tail & 10 s sweep tests. | Verified (Core Rust) | PASS (`pipeline::tests` + `technical_report_sweep` 1/1 passed on Rust 1.100.0 prior to `/tmp` reset) |
| **H15 — Physical distance controls do not produce physical direct-path timing or attenuation** | High — mismatch with acoustic contract. | `SC-DSP-02` | `spectracraft-mono/src/studio_catalog.rs`; `spectracraft-mono/src/capture.rs`; `spectracraft-mono/src/pipeline.rs`; `spectracraft-mono/src/bin/spectracraft-qa.rs`; `spectracraft-mono/tests/audio_engineering_suite.rs` | Calibrated `1/r` pressure spreading (`DIRECT_REF_DISTANCE_M = 0.40 m`) + `Timing::Physical` in canonical capture/export; separate `Timing::AlignDirect` for fixed-block audition + full `audio_engineering_suite`. | Verified (Core Rust) | PASS (`studio_catalog::tests` + `audio_engineering_suite` 8/8 passed on Rust 1.100.0 prior to `/tmp` reset) |

### H5 policy reconciliation within the original finding (`SC-GOV-04`)

Canonical specification Section 14 permits valid `Candidate` audition and stage export without claiming human approval. `src/lib/contract.ts` and `src/lib/contract.test.ts` have been reconciled so `isCandidateStageExportPermitted` permits Candidate audition/export once dry audio exists, `resolveDryReviewLabel` distinguishes `'candidate'` from revision-bound `'approved'`, and `computePipelineStage` distinguishes `'dry_candidate'` from `'dry_approved'`.

## Medium-priority findings

| ID and original finding | Original severity and qualification | Bible requirements | Relevant implementation and existing test paths | Proposed observable acceptance scenario | Implementation | Remediation verification |
| --- | --- | --- | --- | --- | --- | --- |
| **M1 — Source-specific procedural noise has a negative-only distribution** | Medium. | `SC-DSP-04` | `spectracraft-mono/src/reperform.rs` | 32-bit centered `next_centered_white_noise` spanning `[-1.0, +1.0]` with near-zero mean & determinism unit test. | Verified | PASS (`reperform::source_regen_tests::procedural_noise_is_centered_deterministic_and_finite`) |
| **M2 — Zero-strength edits modify audio, and frequency masks extend outside the requested band** | Medium. | `SC-EDIT-03` | `spectracraft-mono/src/region_edit.rs` | Bit-identical zero-strength fast-path, continuous strength scaling without hidden floors, raised-cosine taper strictly inside `[lo, hi]` + unit tests. | Verified | PASS (`region_edit::tests` 4/4) |
| **M3 — Spectrogram work repeats on every playback frame** | Medium — performance. | `SC-PERF-01` | `src/lib/audioCanvas.ts`; `src/lib/audioCanvas.test.ts`; `src/components/AudioViewport.tsx`; `spectracraft-mono/src/visualization.rs` | LRU `SpectrogramTileCache` executes **0 FFTs** across playhead-only redraws. | Verified | PASS (TS `audioCanvas.test.ts` + Rust `visualization::tests::tile_cache_does_zero_ffts_on_playhead_redraw_and_enforces_lru_eviction`) |
| **M4 — Native controls perform expensive synthesis on the GUI thread** | Medium. | `SC-PERF-01` | `spectracraft-mono/src/bin/desktop.rs`; `spectracraft-mono/src/app_jobs.rs`; `apps/spectracraft-gpui/src/bridge.rs` | Off-UI-thread background post-dry worker with monotonic `post_dry_job_rev` coalescing & playhead preservation. | Verified (Linux headless tests) | PASS (`spectracraft-desktop` 12/12 + `app_session_jobs` 4/4 + `spectracraft-gpui` 2/2) |
| **M5 — Geometry history loses drag origins, and region identifiers can collide** | Medium. | `SC-EDIT-02` | `src/lib/dryRegions.ts`; `src/lib/dryRegions.test.ts`; `src/components/AudioViewport.tsx` | Single gesture transaction (`begin/preview/commit/cancel`) and monotonic unique region IDs. | Verified | PASS (TS `dryRegions.test.ts`) |
| **M6 — Unicode filenames can prevent upload before the request starts** | Medium. | `SC-MEDIA-02` | `src/lib/transport.ts`; `src/lib/transport.test.ts`; `src/lib/serverSecurity.ts`; `src/lib/serverSecurity.test.ts`; `server.ts` | Client `X-Filename-Encoded` + ASCII fallback; server UTF-8 decode & sanitization. | Verified | PASS (TS `transport.test.ts`, `serverSecurity.test.ts`) |
| **M7 — Layer analysis rejects WAV formats accepted by upload** | Medium. | `SC-MEDIA-02` | `src/lib/workbench.ts`; `src/lib/workbench.test.ts`; `server.ts` | `sliceMonoWavBuffer` handles full `8–96 kHz` × `PCM 8/16/24/32` + `float32` + `WAVE_FORMAT_EXTENSIBLE` matrix without resampling. | Verified | PASS (TS `workbench.test.ts`) |
| **M8 — Session limits do not bound actual disk consumption** | Medium. | `SC-STORE-03` | `src/lib/serverSecurity.ts`; `src/lib/serverSecurity.test.ts`; `server.ts` | Private temp job dirs, guaranteed failure cleanup, real byte/file quotas, cached report exports. | Verified | PASS (TS `serverSecurity.test.ts`) |
| **M9 — “Download later” does not stage the requested dependency update correctly** | Medium. | `SC-UPDATE-02` | `spectracraft-mono/src/update_manager.rs`; `src/lib/settingsAndUpdates.ts`; `src/lib/settingsAndUpdates.test.ts` | Structured `StagedTarget { pin, kind, display_label }`; isolated staged fetch of selected target + lockfile. | Verified | PASS (TS `settingsAndUpdates.test.ts` + Rust `update_manager::tests::m9_staged_target_roundtrips_raw_legacy_and_json_formats`) |
| **M10 — DAW bundles contain a default engine snapshot unrelated to the rendered stems** | Medium — reproducibility. | `SC-EXPORT-01` | `spectracraft-mono/src/bin/spectracraft-qa.rs`; `src-tauri/src/lib.rs`; `server.ts`; `spectracraft-mono/src/daw_bridge.rs` | `export-daw` accepts real `engine_state_json` or omits fabricated default engine state cleanly. | Verified (`daw_bridge`) / Implemented (Tauri) | PASS (`daw_bridge::tests`) / NOT RUN (Tauri build) |
| **M11 — Ordinary native WAV export changes gain and can leave partial files** | Medium. | `SC-EXPORT-02` | `spectracraft-mono/src/lib.rs` | `write_wav` preserves float32 samples (`gain = 1.0`) via atomic temp + no-overwrite `hard_link`; explicit `write_wav_normalized`. | Verified | PASS (`tests::write_wav_preserves_float32_samples_atomically_without_auto_normalization`) |
| **M12 — Playback switches use stale animation time and stale duration** | Medium. | `SC-MEDIA-03` | `src/lib/useAudioEngine.ts`; `src/lib/useAudioEngine.test.ts` | `AudioContext.currentTime` anchor math + `activeDurationSRef` across dry-to-tail switches. | Verified | PASS (TS `useAudioEngine.test.ts`) |
| **M13 — Import, synthesis, and export capabilities disagree on duration and channels** | Medium. | `SC-MEDIA-02` | `spectracraft-mono/src/bin/desktop.rs`; `src/lib/workbench.ts`; `README.md` | Explicit stereo-to-mono fold status in `desktop.rs`; aligned `workbench.ts` WAV matrix and docs. | Verified | PASS (TS `workbench.test.ts` + Rust `spectracraft-desktop` 12/12) |
| **M14 — API failures can return HTML and internal development details** | Medium. | `SC-API-02` | `src/lib/serverSecurity.ts`; `src/lib/serverSecurity.test.ts`; `server.ts` | `Map`-backed `HELP_DOCS` + terminal JSON error boundary for malformed/oversized bodies and async route errors. | Verified | PASS (TS `serverSecurity.test.ts` + live HTTP `400 INVALID_JSON` & `404 DOC_NOT_FOUND`) |
| **M15 — The Tauri shell lacks a meaningful content and filesystem capability boundary** | Medium. | `SC-SEC-02` | `src-tauri/tauri.conf.json`; `src-tauri/capabilities/default.json`; `src-tauri/src/lib.rs` | Restrictive CSP, least-privilege `main` capability, Rust `ScopedHandleRegistry` rejecting raw paths. | Implemented | NOT RUN (missing `cargo`/`cargo-tauri`) |
| **M16 — Dependency reproducibility and CI coverage do not match the shipped surfaces** | Medium. | `SC-VERIFY-01`; `SC-VERIFY-03`; `SC-PLATFORM-02` | `package.json`; `package-lock.json`; `.github/workflows/desktop-ci.yml`; `README.md` | Committed `package-lock.json`, declared Node `>=22.6.0`, split CI into 5 independent jobs. | Verified (npm/workflow) / Blocked (`src-tauri/Cargo.lock` requires host `cargo`) | PASS (`npm run lint`, `npm run build`, `npm run test:ts`) / NOT RUN (CI host jobs) |
| **M17 — The published source-integrity manifest is stale and targets the wrong lockfile location** | Medium. | `SC-VERIFY-03` | `spectracraft-mono/SOURCE-SHA256.json`; `scripts/verify-source-manifest.mjs`; `package.json`; `.github/workflows/desktop-ci.yml` | Regenerated manifest matching `migration::source_inventory` root/lockfile rules + automated verifier script. | Verified | PASS (`node scripts/verify-source-manifest.mjs`) |
| **M18 — An optional pinned dependency has a published advisory requiring scoped review** | Medium. | `SC-VERIFY-03` | `spectracraft-mono/src/bench.rs`; `CRAFT_LIBS_MAINTENANCE.md` | Documented non-reachability of `ZipArchive::extract` (`RUSTSEC-2026-0429`), enforced `MAX_ARCHIVE_ENTRIES = 4096` and `Read::take` caps (`64 MiB`/`256 MiB`). | Implemented | NOT RUN (`cargo audit` / `cargo test --features bench` missing `cargo`) |

## Recorded-Source Qualification Infrastructure (Added per Qualification Prompt)

- **Generated 138-source coverage matrix**: `spectracraft-mono/source-qualification/coverage-matrix.json` (138 catalog rows, 11 display families, 17 `SourceRegenKind` renderer classes) generated directly from `spectracraft-mono/capture-reference/source-profiles-138.json` via `scripts/generate-source-qualification-matrix.mjs`.
- **Protocol, frozen criteria & fixture manifest**: `spectracraft-mono/source-qualification/{PROTOCOL.md,criteria.json,manifest.json}` (`v1.0.0`), recording David Monniaux *Slow solo* upstream provenance (`85157aae1d4c34861d18113622efd17fb84beee8d698863ef700c44727cf455d`) plus built-in engineering controls.
- **Rust manifest-driven runner**: `spectracraft-mono/src/source_qualification.rs` wired into `spectracraft-qa qualify-sources <manifest> <criteria> <out-dir> [--case <id>]` with technical gates, independent pitched/unpitched scoring, and strict `BLOCKED` behavior on missing real recordings (no synthetic fallback).
- **Solo-instrument test separation**: `spectracraft-mono/tests/solo_instrument_verification.rs` separated into `controlled_solo_instrument_synthetic_engineering_control` vs `controlled_solo_instrument_real_archive_verification` (requires explicit `SPECTRACRAFT_ARCHIVE_WAV`, loads attribution from manifest, retains evidence under `target/qualification-evidence/solo-instrument/`).
- **Qualification campaign status**: Synthetic controls & real-recording campaign are **NOT RUN / BLOCKED** in this container due to absent `cargo`/`rustc` and unacquired local third-party audio corpora; human listening review remains **NOT RUN**.

## Evidence record (Latest Container Verification — 2026-11-28 Cleanup, Security & 5-Platform Pass)

```text
Finding ID: H1 (5-platform sandbox), H3, H4, H5, H6, H7, H8, H9, H10, H11, H14, H15, M3, M5, M6, M7, M8, M9, M12, M13, M14, M15 (Tauri hardening), M16 (5-platform CI), M17
Bible requirement IDs: SC-GOV-04, SC-STATE-02, SC-STATE-03, SC-STATE-04, SC-PROJECT-01, SC-PROJECT-02, SC-EDIT-01, SC-EDIT-02, SC-MEDIA-01, SC-MEDIA-02, SC-MEDIA-03, SC-PERF-01, SC-API-02, SC-SEC-01, SC-SEC-02, SC-STORE-01, SC-STORE-02, SC-STORE-03, SC-PLATFORM-01, SC-PLATFORM-02, SC-VERIFY-03
Implementation status: Verified (Web/TS/Express/Manifest/Desktop+Mobile Chromium UI) | Implemented (latest platform.rs & src-tauri/src/lib.rs 5-platform/security edits)
Remediation verification: PASS (82/82 TS tests, Vite build, lint, manifest, Desktop 1440x900 & Mobile 390x844 UI) | NOT RUN (re-compiling latest Rust edits after container /tmp reset removed cargo; Tauri/mobile native packaging)
Baseline audit commit: 9fbd775800b039f77cb6c9a901a458a0dadb715a
Tested implementation commit: working tree (no .git directory in container)
Key changes in 2026-11-28 pass:
  - Removed dead legacy Express routes (/capture, /prompt-render) and dead TS symbols (WORKFLOW_CAPABILITIES, setTransportForTesting).
  - Extended ArtifactLeaseManager + checkDiskQuotaAdmission (507) + finite-number checks to /render-cues, /regenerate-source, /layers, /repair-gap, and /variants in server.ts.
  - Hardened src-tauri/src/lib.rs: OS-sandboxed app_cache_dir/app_data_dir via tauri::Manager (fixes iOS/Android EACCES), owner-only ensure_private_dir across all 7 artifact dirs, bounded report_order retention, 256 MiB read_scoped_media cap, finite input checks, panic-free source lookup, mobile update guards, help doc parity, and aligned src-tauri MSRV to 1.95.
  - Added SPECTRACRAFT_DATA_DIR override to spectracraft-mono/src/platform.rs::app_data_dir().
  - Added mobile safe-area insets (viewport-fit=cover, 100dvh, env(safe-area-inset-*)), touch-none canvas gestures, responsive MenuBar & slide-over Right Tabbed Panel drawer (<900px), and iOS AudioContext resume anchor resync.
  - Expanded .github/workflows/desktop-ci.yml with 3-OS Tauri matrix (Linux/Windows/macOS) + Android/iOS Rust core cross-checks.
Exact command(s):
  npm run update:manifest && npm run verify:manifest
  npx --yes tsx --test src/lib/*.test.ts (82/82 PASS)
  npm run lint && npm run build
  playwright-cli desktop (1440x900) & mobile (390x844) verification
Platform, architecture, toolchain: Linux container, Node.js v22.23.5, npm, Vite, tsc, headless Chromium (cargo unavailable after /tmp reset; prior Rust 1.100.0 pass recorded 179/179 passed, 1 ignored across spectracraft-mono)
Remaining failure, uncertainty, or NOT RUN scope:
  - cargo test --locked --manifest-path spectracraft-mono/Cargo.toml --lib --tests (NOT RUN on latest platform.rs edit — cargo unavailable after /tmp reset)
  - cargo check/test --manifest-path src-tauri/Cargo.toml (NOT RUN — cargo/WebKit2GTK/Tauri SDK unavailable)
  - iOS Xcode / Android NDK native mobile builds & on-device audio checks (NOT RUN — requires macOS+Xcode and Android SDK/NDK)
  - cargo audit & cargo test --features bench (NOT RUN — cargo unavailable)
  - spectracraft-qa qualify-sources campaign & human listening review (NOT RUN / BLOCKED — requires Rust host + local licensed recordings + human reviewer)
Next concrete action: Run cargo test --locked --offline, cargo clippy, cargo fmt --check, src-tauri/Cargo.toml checks, and mobile/desktop CI workflows on a prepared Rust 1.95+ host.
```

## Evidence record (Latest Container Pass — 2026-11-28 Native GPUI Promotion, DAW Plugin Host & GitHub Readiness)

```text
Finding ID: M10 (GPUI DAW state export wiring), M16 (GitHub CI & repo readiness), M17 (source manifest refresh), DAW Plugin Readiness & Native GPUI Promotion
Bible requirement IDs: SC-EXPORT-01, SC-VERIFY-01, SC-VERIFY-03, SC-PLATFORM-01, SC-PLATFORM-02
Implementation status: Implemented (Rust DAW plugin host + GPUI native promotion & wiring) | Verified (source manifest, TS unit tests, Vite build & lint)
Remediation verification: PASS (manifest verify, 82/82 TS tests, tsc --noEmit, Vite build) | NOT RUN (cargo check/test/clippy/fmt on latest Rust edits — cargo unavailable in container; live GPU/audio hardware & external DAW host loading)
Baseline audit commit: 9fbd775800b039f77cb6c9a901a458a0dadb715a
Tested implementation commit: working tree (no .git directory in container)
Key changes:
  - Rust Core DAW Plugin Host: Added spectracraft-mono/src/plugin_host.rs (DawPluginHost, PluginDescriptor, 18-parameter PLUGIN_PARAMS table, zero-allocation RealtimeStage5Processor with PDC latency_samples(), opt-in C-ABI #[cfg(feature = "plugin-ffi")] pub mod ffi with null/finite/catch_unwind guards), matching include/spectracraft_plugin.h, pipeline.rs helpers (source_count, mic_count, process_post_dry_stereo_buffer), app_session.rs EngineStateSnapshot round-trip helpers, lib.rs export, and zero-dep plugin-ffi feature in spectracraft-mono/Cargo.toml (Cargo.lock untouched).
  - Primary Native GPUI Desktop Promotion & Wiring: Promoted apps/spectracraft-gpui/ from experimental spike to primary native desktop foundation (keeping its isolated workspace so root Cargo.lock stays 100% GPUI-free); fixed apps/spectracraft-gpui/src/app.rs export_daw_bundle_to_dir to embed live EngineStateSnapshot + selectable daw_target/daw_bit_depth; wired Stage 5 amount & ceiling_dbfs controls in app.rs & inspector.rs; extended GPUI E2E test to verify spectracraft-state.json round-trips into DawPluginHost.
  - GitHub Readiness: Promoted native-gpui-desktop (Linux/Windows/macOS) + plugin-ffi verification into .github/workflows/desktop-ci.yml, deleted superseded .github/workflows/gpui-spike.yml, added gpui:* and plugin:* scripts to package.json, added CONTRIBUTING.md, SECURITY.md, .github/PULL_REQUEST_TEMPLATE.md, .github/ISSUE_TEMPLATE/bug_report.md, and updated README.md, PLATFORM.md, PLUGIN_ARCHITECTURE.md, docs/GPUI_INTEGRATION.md, and GEMINI.md. Root LICENSE file intentionally left for repository owner selection.
Remaining failure, uncertainty, or NOT RUN scope:
  - cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host (NOT RUN — cargo unavailable in container)
  - cargo test --locked --manifest-path apps/spectracraft-gpui/Cargo.toml & clippy/fmt (NOT RUN — cargo unavailable in container)
  - Live GPUI GPU/audio hardware audition & compiled VST3/AU/AAX/CLAP external SDK host wrappers (NOT RUN — requires physical host & external DAW SDKs)
Next concrete action: Run npm run plugin:test, npm run gpui:test, cargo test --locked, and commit a chosen root LICENSE file before publishing publicly on GitHub.
```

## Evidence record (Latest Container Pass — 2026-11-28 Deep Rust Engine Audit & Hardening Pass)

```text
Finding ID: Deep Rust Engine Audit (FFI memory/aliasing safety, Stage 2–5 DSP/numerical stability, WAV decode bounds, worker lifecycle, DAW export integrity)
Bible requirement IDs: SC-API-01, SC-DSP-03, SC-EDIT-01, SC-EXPORT-01, SC-EXPORT-02, SC-MEDIA-02, SC-PERF-01, SC-VERIFY-03
Implementation status: Implemented (13 Rust engine modules + C-ABI header hardened with focused unit tests; Stage 1 persistent-state physics and blind reporting untouched) | Verified (source manifest, TS unit tests, Vite build & lint)
Remediation verification: PASS (npm run update:manifest && npm run verify:manifest, 82/82 TS tests, tsc --noEmit, Vite build) | NOT RUN (cargo test/clippy/fmt on latest Rust engine edits — cargo/rustc unavailable in container)
Baseline audit commit: 9fbd775800b039f77cb6c9a901a458a0dadb715a
Tested implementation commit: working tree (no .git directory in container)
Changed files:
  - spectracraft-mono/src/plugin_host.rs
  - include/spectracraft_plugin.h
  - spectracraft-mono/src/pipeline.rs
  - spectracraft-mono/src/region_edit.rs
  - spectracraft-mono/src/app_jobs.rs
  - spectracraft-mono/src/app_session.rs
  - spectracraft-mono/src/capture.rs
  - spectracraft-mono/src/acoustics_physics.rs
  - spectracraft-mono/src/studio_catalog.rs
  - spectracraft-mono/src/lib.rs
  - spectracraft-mono/src/gap.rs
  - spectracraft-mono/src/dsp.rs
  - spectracraft-mono/src/daw_bridge.rs
  - spectracraft-mono/SOURCE-SHA256.json
Key fixes:
  - FFI & DAW Plugin Host (plugin_host.rs, spectracraft_plugin.h): Replaced Vec::shrink_to_fit + Vec::from_raw_parts FFI heap free with Box<[u8]> (into_boxed_slice / Box::from_raw); added safe in-place buffer handling (in == out) and partial-overlap rejection (SC_ERR_INVALID_ARG) across mono and new stereo realtime Stage 5 FFI entry points; added MAX_FFI_F32_FRAMES & isize::MAX length guards; aligned PLUGIN_PARAMS[MicCatalogIndex] max to 971 (972 embedded mics); always reset EQ/envelope/limiter state on sample-rate prepare() and plugin switches; added stereo-linked PhaseLimiter gain reduction (realtime & offline).
  - Pipeline, Session & Region Edit Validation (pipeline.rs, app_session.rs, region_edit.rs): Added PluginSlotConfig::validate(), valid sample-rate guards on all 4 atomic WAV writers, finite checks on preset/engine-state/session setters and Stage 2 inputs, and fixed a potential OOB panic in region_edit.rs when note.hz and note.level_steps lengths differ.
  - Worker Pool Lifecycle (app_jobs.rs): cancel_all_pending() now emits SpectrogramTileCancelled + wake notification for dropped tiles, and worker_loop uses an RAII InFlightGuard + catch_unwind so a job panic cannot leak in_flight counts or silently kill the worker.
  - Decode Bounds, DSP Stability & Export Safety (lib.rs, gap.rs, capture.rs, acoustics_physics.rs, studio_catalog.rs, dsp.rs, daw_bridge.rs): Enforced hard frame/sample caps inside WAV decode loops to resist crafted headers; aligned stereo mic drain tail with mono in capture.rs; added non-finite and degenerate-denominator guards across biquad/shelf/bandpass/FDN/proximity/preamp/directivity primitives with subnormal flushing on preamp sag; deduplicated colliding stem slugs in DAW interchange exports and clamped non-finite marker times.
Remaining failure, uncertainty, or NOT RUN scope:
  - cargo test --locked --offline --manifest-path spectracraft-mono/Cargo.toml (NOT RUN — cargo unavailable in container)
  - cargo test --locked --offline -p spectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host (NOT RUN — cargo unavailable in container)
  - cargo clippy --locked --offline --lib --bins --tests && cargo fmt --all --check (NOT RUN — cargo unavailable in container)
Next concrete action: Run the full Rust test, plugin-ffi test, clippy, and rustfmt gates on a prepared Rust 1.95+ host to promote the hardened engine modules from Implemented to Verified.
```

## Evidence record (Latest Container Pass — 2026-11-29 Apache-2.0 License & Workspace Unification Stage 1)

```text
Finding ID: Workspace Unification Stage 1 (Tooling & CI Isolation Gate) + Apache-2.0 Licensing
Bible requirement IDs: SC-UPDATE-01, SC-UPDATE-02, SC-VERIFY-01, SC-VERIFY-03, SC-WORKSPACE-01
Implementation status: Implemented (Apache-2.0 license committed; Stage 1 update_manager workspace support, root deny.toml policy, CI cargo tree isolation gate, and SPECTRACRAFT_BIBLE.md §21 added; Cargo.lock untouched) | Blocked (Stage 1 Rust verification & Stage 2 lockfile regeneration require Rust 1.95 + 1.100.0 host)
Remediation verification: PASS (manifest verify, 82/82 TS tests, tsc --noEmit, Vite build) | NOT RUN / BLOCKED (cargo test --locked -p spectracraft-mono --lib update_manager:: and cargo tree isolation gate — cargo/rustc unavailable in container)
Baseline audit commit: 9fbd775800b039f77cb6c9a901a458a0dadb715a
Tested implementation commit: working tree (no .git directory in container)
Changed files:
  - LICENSE (Apache-2.0, Copyright 2026 Robert Malcolm Sawin III)
  - Cargo.toml, spectracraft-mono/Cargo.toml, apps/spectracraft-gpui/Cargo.toml, src-tauri/Cargo.toml, package.json, README.md, CONTRIBUTING.md
  - spectracraft-mono/src/update_manager.rs
  - deny.toml, spectracraft-mono/deny.toml
  - .github/workflows/desktop-ci.yml
  - SPECTRACRAFT_BIBLE.md
  - spectracraft-mono/SOURCE-SHA256.json
Remaining failure, uncertainty, or NOT RUN scope:
  - cargo test --locked -p spectracraft-mono --lib update_manager:: (NOT RUN — cargo unavailable in container)
  - cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi (NOT RUN — cargo unavailable in container)
  - Stage 2 (unifying apps/spectracraft-gpui into root Cargo.toml & regenerating single root Cargo.lock) is BLOCKED until Stage 1 passes on a Rust 1.95 + 1.100.0 host.
Next concrete action: Run the Stage 1 cargo test and cargo tree commands on a prepared Rust host; once green, proceed to Stage 2 lockfile unification.
```

## Evidence record (Latest Container Pass — 2026-11-29 Workspace Unification Stage 2 & Bun Install Recovery)

```text
Finding ID: Workspace Unification Stage 2 (Unified Root Workspace & Single Cargo.lock)
Bible requirement IDs: SC-UPDATE-01, SC-UPDATE-02, SC-VERIFY-01, SC-VERIFY-03, SC-WORKSPACE-01, SC-WORKSPACE-02
Implementation status: Implemented (apps/spectracraft-gpui unified into root Cargo.toml with [workspace.dependencies], single root Cargo.lock regenerated on Rust 1.100.0, apps/spectracraft-gpui/Cargo.lock deleted, CI/scripts/docs/SOURCE-SHA256.json updated) | Verified (core plugin-ffi on Rust 1.95 & 1.100, cargo tree isolation gate, Android mobile target check, update_manager 9/9, manifest, bun install, 82/82 TS tests, lint, Vite build)
Remediation verification: PASS (core/plugin-ffi/mobile/isolation/manifest/bun/TS/Vite) | NOT RUN (full cargo test --locked re-run after region_edit.rs test fix, cargo test/clippy/fmt -p spectracraft-gpui interrupted by container reset)
Baseline audit commit: 9fbd775800b039f77cb6c9a901a458a0dadb715a
Tested implementation commit: working tree (no .git directory in container)
Changed files:
  - Cargo.toml, spectracraft-mono/Cargo.toml, apps/spectracraft-gpui/Cargo.toml
  - Cargo.lock (unified on Rust 1.100.0, 818 packages, 7 exact Git sources matching root deny.toml)
  - apps/spectracraft-gpui/Cargo.lock (deleted)
  - spectracraft-mono/src/region_edit.rs (unit test assertion aligned with Stage 1 validate_dry_note Err behavior on mismatched cue lengths)
  - package.json, .github/workflows/desktop-ci.yml, .github/PULL_REQUEST_TEMPLATE.md
  - docs/GPUI_INTEGRATION.md, CONTRIBUTING.md, README.md, PLATFORM.md, GEMINI.md, SPECTRACRAFT_BIBLE.md, AUDIT_PROGRESS.md
  - spectracraft-mono/SOURCE-SHA256.json
Remaining failure, uncertainty, or NOT RUN scope:
  - cargo test --locked (re-run after 1-line region_edit.rs test fix — NOT RUN after container reset)
  - cargo test --locked -p spectracraft-gpui, cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings, cargo fmt -p spectracraft-gpui -- --check (INTERRUPTED / NOT RUN due to container memory reset during GPUI/wgpu compile)
  - Stages 3 and 4 intentionally not started.
Next concrete action: Run cargo test --locked, cargo test --locked -p spectracraft-gpui, cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings, and cargo fmt -p spectracraft-gpui -- --check on a Rust 1.100.0 host.
```

## Evidence record (Latest Container Pass — 2026-11-29 Workspace Unification Stage 3 & Health/Hygiene/Platform Sweep)

```text
Finding ID: Workspace Unification Stage 3 (Retire Legacy egui Desktop; GPUI Sole Native Desktop)
Bible requirement IDs: SC-VERIFY-01, SC-VERIFY-03, SC-WORKSPACE-01, SC-WORKSPACE-02
Implementation status: Implemented (legacy desktop.rs deleted; eframe, desktop feature, spectracraft-desktop bin, egui_kittest, FrontendShell::EguiDesktop, and run_native_window removed; preflight.rs updated to GPUI; root Cargo.lock re-locked 818 -> 695 packages; CI, docs, package.json, and SOURCE-SHA256.json updated) | Verified (Step A pre-removal core 140/140, plugin-ffi 141/141, update_manager 9/9, integration 12/12, Android target check; post-removal Cargo.lock 695-pkg re-lock & 7/7 deny.toml Git source parity, manifest 66/66, bun install, 82/82 TS tests, tsc --noEmit, Vite build, hygiene grep)
Remediation verification: PASS (Step A core/plugin-ffi/mobile + Stage 3 lockfile/manifest/bun/TS/Vite/hygiene) | INTERRUPTED / NOT RUN (post-removal cargo check/tree/test batch interrupted by container restart; full cargo test --locked, cargo test/clippy -p spectracraft-gpui, cargo deny, Windows/macOS/iOS/Android host builds)
Baseline audit commit: 9fbd775800b039f77cb6c9a901a458a0dadb715a
Tested implementation commit: working tree (no .git directory in container)
Changed files:
  - Deleted: spectracraft-mono/src/bin/desktop.rs
  - Rust manifests & sources: spectracraft-mono/Cargo.toml, Cargo.lock (818 -> 695 pkgs), spectracraft-mono/src/platform.rs, spectracraft-mono/src/preflight.rs, spectracraft-mono/src/visualization.rs, spectracraft-mono/src/app_session.rs, spectracraft-mono/src/app_jobs.rs, spectracraft-mono/src/report_export.rs
  - CI, config & docs: .github/workflows/desktop-ci.yml, package.json, README.md, PLATFORM.md, docs/GPUI_INTEGRATION.md, CONTRIBUTING.md, PLUGIN_ARCHITECTURE.md, SPECTRACRAFT_BIBLE.md, AUDIT_PROGRESS.md, spectracraft-mono/SOURCE-SHA256.json
Remaining failure, uncertainty, or NOT RUN scope:
  - Post-removal cargo check/test/tree on spectracraft-mono (plugin-ffi, playback+dialogs, full isolation tree, update_manager::, platform::, preflight::, plugin_host::) — INTERRUPTED by container restart; re-run on Rust 1.95+ / 1.100.0 host.
  - Full cargo test --locked, cargo test --locked -p spectracraft-gpui, cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings, cargo fmt --all --check, cargo deny check, cargo audit, and Windows/macOS/iOS/Android builds — NOT RUN / host-required.
  - Stage 4 (Tauri mobile-only & browser bridge role finalization) intentionally not started.
Next concrete action: Run the post-removal core/plugin-ffi/isolation checks, full cargo test --locked, GPUI tests/clippy/fmt, and cargo deny on a local Rust 1.95+ / 1.100.0 host or GitHub Actions CI.
```

## Evidence record (Latest Pass — 2026-11-30 Reliability Recovery for Audit `f2bda0e`, Phases 0–6)

```text
Finding ID: Audit f2bda0e Reliability Recovery (Phases 0–6: H01–H13, M01–M09, L01)
Bible requirement IDs: SC-STATE-02, SC-STATE-03, SC-STATE-04, SC-PROJECT-01, SC-PROJECT-02, SC-EDIT-01, SC-EDIT-02, SC-EDIT-03, SC-DSP-03, SC-DSP-05, SC-MEDIA-01, SC-PERF-01, SC-SEC-01, SC-SEC-02, SC-STORE-02, SC-STORE-03, SC-EXPORT-01, SC-EXPORT-02, SC-VERIFY-01, SC-VERIFY-03
Implementation status:
  - Verified (Rust Core + TS/Express/Security): H01 (core Clippy/CI), H02 (canonical/symlink/hardlink/DAW-staged overwrite protection), H03 (epoch/load_seq guard + Undo/Preset race fix), H04 (producing dry/post-dry metadata snapshot), H05 (pinned stage1BasesById, no unrelated fallback), H06 (server active-dry pin & unconditional pipeline parent lineage), H07 (ProjectFileV2 nested validation + unresolved when no open session + server restore), H08 (common-span comparison in technical_report), H09 (low-register bass & unpitched percussion analyzers), H10 (strict qualification WAV/capability/offset/surface gates), H11 (tracked Rust child registry + shutdown wait), H12 (Cloud Run fail-closed auth), M01 (Smooth/ReduceNoise mode-weight delta), M02 (GentleEq biquad tail drain + tail_complete/tail_capped), M03 (DiskQuotaReservationManager + active-session pins), M04 (in-memory-only Bearer/admin unlock & /api/media transport routing), M07 (honest PluginDescriptor::canonical + Stage 5 block-partition/offline parity), M08 (focused audit_recovery_regressions + auditRecovery.test.ts), M09 (cargo-deny + --locked in CI), L01 (UTF-16 surrogate-safe truncation & RFC 6266 Content-Disposition).
  - Implemented (Host-Toolchain-Blocked in headless container): GPUI desktop Phase 4 edits (H02, H04, H08 proportional artifact sub-rect, H13 native numeric Stage 3/4 scene & multi-mic controls, M05 off-thread utility worker, M06 overview visual cache-miss refill) and Tauri mobile Phase 4 edits (H02, H06 active-dry/lineage/restore, M05 Mutex release across heavy DSP/IO).
Remediation verification:
  - PASS: node --import tsx --test src/lib/*.test.ts (88/88 passed, 0 failed)
  - PASS: cargo fmt --all --check && cargo fmt --manifest-path src-tauri/Cargo.toml --check (Rust 1.100.0)
  - PASS: cargo clippy --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi -- -D warnings (0 warnings)
  - PASS: cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host (7/7 passed)
  - PASS: cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi source_qualification (6/6 passed)
  - PASS: cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi region_edit (6/6 passed)
  - PASS: cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi pipeline (12/12 passed)
  - PASS: cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi technical_report (3/3 passed)
  - PASS: cargo test --locked -p spectracraft-mono --test audit_recovery_regressions (11/11 passed)
  - PASS (honest gate behavior): cargo run --locked -p spectracraft-mono --bin spectracraft-qa -- qualify-sources spectracraft-mono/source-qualification/manifest.json spectracraft-mono/source-qualification/criteria.json /tmp/sc-qual-out -> pass=5 (synthetic controls incl. bass & percussion), fail=0, blocked=1 (missing external real recording, non-CLI surfaces explicitly reported unverified), not_run=0
  - PASS: npm run update:manifest && npm run verify:manifest, npm run lint (tsc --noEmit), npm run build (Vite production build)
  - NOT RUN / BLOCKED:
    * cargo test/clippy --locked -p spectracraft-gpui — blocked in headless Linux container (missing pkg-config, libwayland-dev, libxcb*, libxkbcommon-dev, libasound2-dev, libfontconfig1-dev, libvulkan-dev; verified exact error in wayland-sys v0.31.11 build script).
    * cargo check/test --locked --manifest-path src-tauri/Cargo.toml — blocked in headless Linux container (missing pkg-config, libgtk-3-dev, libwebkit2gtk-4.1-dev, libsoup-3.0-dev).
    * cargo deny check & cargo audit — binaries not installed in container (wired in GitHub Actions CI).
    * Real-recording qualification & human listening review, Windows/macOS/Android/iOS native builds, physical GPU/audio hardware tests, and external DAW SDK wrappers — require external host/corpus/human reviewer.
Baseline audit commit: f2bda0e60fbcb7ba02c7200c85496c13c13345d2
Tested implementation commit: working tree (no .git directory in container)
```

## Evidence record (Latest Pass — 2026-12-01 Follow-Up Audit `3dfce5e` Repair Plan, Phases 0–5: F01–F20)

```text
Finding ID: Audit 3dfce5e Follow-Up Repair Plan (Phases 0–5: F01–F20)
Bible requirement IDs: SC-VERIFY-01, SC-VERIFY-03, SC-DSP-02, SC-DSP-03, SC-DSP-05, SC-STATE-02, SC-STATE-03, SC-STATE-04, SC-PROJECT-01, SC-PROJECT-02, SC-EDIT-01, SC-EDIT-02, SC-EXPORT-01, SC-EXPORT-02, SC-PERF-01, SC-STORE-03, SC-PLATFORM-01, SC-PLATFORM-02
Baseline audit commit: 3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e
Tested implementation commit: working tree (no .git directory in container)
Implementation status:
  - Verified (Rust Core + TS + Live Express Routes + Manifest):
    * F02 (Source-aware analyzer dispatch via reperform::analyze_for_source across pipeline.rs, app_jobs.rs, qa.rs, spectracraft-qa, server.ts; Implemented in src-tauri/src/lib.rs)
    * F03 (ProjectFileV2 strict nested validator rejecting empty mics / invalid fields + NoteEditPatch schema alignment + collectReachableDryRunIds + initAudioHistoryFromProject in sessionState.ts)
    * F04 (Persisted manifest v2 including slow-solo-work + strict exact-revision GET /api/sessions/:id/restore + serverWorkflow.test.ts restart-restore proof; Implemented in src-tauri/src/lib.rs)
    * F05 (Monotonic headGeneration CAS returning 409 REVISION_SUPERSEDED across /activate-dry, /cues, /regenerate-source, /dry-region-edit + client sync; Implemented in src-tauri/src/lib.rs)
    * F06 (Retained undo/redo dry revision pinning via syncRetainedDryPins + MAX_RUN_ENTRIES_PER_SESSION = 36 + Tauri parity)
    * F07 (Post-verify actual disk quota check returning 507 DISK_QUOTA_EXCEEDED + workDir cleanup + SPECTRACRAFT_BIN_DIR override)
    * F08 (Transactional staged DAW bundle commit with sibling backup & rollback on failure in daw_bridge.rs)
    * F11 (Per-artifact/max_hz overview visual coalescing + OverviewVisualCancelled in app_jobs.rs; GPUI bridge parity implemented)
    * F12 (Dedicated BowedLowWidePitched analyzer reperform::analyze_bowed_low for Viola/Cello 50–1600 Hz, 40 Hz HPF, 12 kHz YIN)
    * F13 (Frame-0 unpitched percussion onset detection in reperform.rs & source_qualification.rs)
    * F14 (Unconditional mono-channel gate & true per-channel frame count in source_qualification.rs)
    * F15 (HouseholderFdn unbounded_tail_seconds / residual_peak & CaptureTailStatus propagation through mono/stereo pipeline summaries)
    * F16 (Upgraded bench-only zip = "=9.9.0" in spectracraft-mono/Cargo.toml + root Cargo.lock; expanded desktop-ci.yml advisories to root, spectracraft-mono --all-features, and src-tauri)
    * F17 (Shared cumulative read_entry_bounded archive decompression budget + MAX_ARCHIVE_ENTRIES in bench.rs + bench CI gate)
    * F19 (Pinned packageManager "npm@10.9.9" & engines in package.json + documented in PLATFORM.md)
  - Implemented (Host-Toolchain-Blocked in headless container; verified against pinned Zed GPUI crate source + rustfmt):
    * F01 (audio_canvas.rs f32/f64 clamp + bridge.rs JobOutcome::Failed { guard, error })
    * F09 (Epoch + monotonic preset_request_seq guard on off-thread GPUI preset load in app.rs)
    * F10 (Non-blocking begin_shutdown + owned BridgeShutdownHandle joined outside GPUI event loop in app_jobs.rs, bridge.rs, app.rs, main.rs; live cancel token in src-tauri/src/lib.rs)
    * F11 GPUI side (bridge.rs per-artifact in_flight_visuals + OverviewVisualCancelled + unit test)
    * F18 (Validated native GPUI source Y/Z & active mic Yaw/Pitch controls in app.rs, inspector.rs + PLATFORM.md)
    * F20 (GPUI DAW bundle source_signature_note bound to dry_producing_config.source_id in app.rs)
    * Tauri mobile parity for F02, F04, F05, F06, F10 in src-tauri/src/lib.rs
Remediation verification:
  - PASS: cargo test --locked (spectracraft-mono --lib: 150 passed, 0 failed; all 14 integration test targets: 54 passed, 0 failed, 1 intentional ignored real-archive test -> 204 passed, 0 failed, 1 ignored total)
  - PASS: cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi (0 warnings)
  - PASS: cargo clippy --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi -- -D warnings (0 warnings)
  - PASS: cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host (7/7 passed)
  - PASS: cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi isolation gate (0 gpui/gpui_platform/eframe/egui/rodio/rfd)
  - PASS: cargo test --locked -p spectracraft-mono --lib --features bench bench::tests (2/2 passed)
  - PASS: cargo build --locked --release -p spectracraft-mono --bins (clean release binaries)
  - PASS: cargo fmt --all --check && cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
  - PASS: SPECTRACRAFT_BIN_DIR=/tmp/target-sc/release npx --yes tsx --test src/lib/*.test.ts (92/92 passed, 0 failed, 0 skipped — includes live Express HTTP 507/409/restart-restore E2E!)
  - PASS (honest gate behavior): /tmp/target-sc/release/spectracraft-qa qualify-sources spectracraft-mono/source-qualification/manifest.json spectracraft-mono/source-qualification/criteria.json /tmp/sc-qual-3dfce5e -> pass=5, fail=0, blocked=1 (external real recording absent), not_run=0
  - PASS: npm run update:manifest && npm run verify:manifest (66/66 entries) + /tmp/target-sc/release/spectracraft-qa verify-source spectracraft-mono spectracraft-mono/SOURCE-SHA256.json
  - PASS: npm run lint (tsc --noEmit) & npm run build (Vite production build)
  - NOT RUN / BLOCKED:
    * cargo test/clippy --locked -p spectracraft-gpui — blocked in headless Linux container (missing pkg-config + Wayland/XCB/XKB/Vulkan/ALSA/Fontconfig dev packages; macOS/Windows cross-checks blocked by missing libclang.so & mingw windres).
    * cargo check/test --locked --manifest-path src-tauri/Cargo.toml — blocked in headless Linux container (missing pkg-config + libgtk-3-dev + libwebkit2gtk-4.1-dev).
    * cargo deny check advisories (root, spectracraft-mono --all-features, src-tauri) — cargo-deny binary not present in container (wired in .github/workflows/desktop-ci.yml).
    * External real-recording qualification, human listening review, Windows/macOS/Android/iOS native builds, physical GPU/audio hardware testing, and external VST3/AU/AAX/CLAP wrappers.
Next concrete action: Run GitHub Actions desktop-ci.yml (or native Linux/Windows/macOS Rust 1.100.0 + Tauri + cargo-deny hosts) on this revision to promote GPUI (F01, F09, F10, F11, F18, F20), Tauri (F02, F04–F06, F10), and all-features/src-tauri advisory gates from Implemented to Verified.
```

## Follow-Up Evidence Record — Native Rust Audio Integration & Full-Repository Integrity Check (`docs/audio-integration/` Phases P0–P3, P5 + 4-Surface UI Parity)

```text
Finding ID: Native Rust Audio Integration & Full-Surface Integrity Check (P0, P1, P2, P3, P5; SC-LIB-001 through SC-LIB-018)
Bible requirement IDs: SC-ENGINE-01, SC-STAGE1-01..07, SC-STAGE2-01..04, SC-STAGE345-01..05, SC-GOV-04, SC-WORKSPACE-01, SC-LIB-001..018
Implementation status:
  - Verified (Rust Core + CLI + Express Bridge + TypeScript + Live Chromium Web Workstation UI):
    * P0: Extracted 12-file handoff package byte-exact (PACKAGE_MANIFEST.json SHA-256 1bfdb0421cbec956cace2387c983323e3faac252fdd19d48124a922f09d422b9 preserved untouched); reconciled against local F01-F20 shared routing; cross-linked in GEMINI.md, README.md, and SPECTRACRAFT_BIBLE.md.
    * P1 (Shared route & capability-aware immutable evidence reuse): Added Performance::evidence_sha256(), Performance::reusable_analysis_capability(), and Performance::validate_source_free_packet() (reperform.rs, qa.rs, pipeline.rs); wired DryJobSpec::existing_evidence, AppSession::evidence_sha256, AppSession::evidence_capability (app_session.rs, app_jobs.rs), spectracraft-qa render-dry-source cues_sha256/analysis_capability/analyzer_label, server.ts POST /api/sessions/:id/regenerate-source (evidenceReused, cuesSha256), and StudioInspector.tsx ("Ev <sha> · Evidence reused" vs "Fresh analysis").
    * P2 (Observational native measurements): Added narrow optional loudness = ["dep:ebur128"] feature in spectracraft-mono/Cargo.toml (keeping default and plugin-ffi 100% ebur128-free); implemented ArtifactMeasurement and compute_artifact_measurement (metrics.rs), JobRequest::ComputeMeasurement (app_jobs.rs), spectracraft-qa measure INPUT (spectracraft-qa.rs),confined read-only GET /api/sessions/:id/measurement (server.ts), transport.getTakeMeasurement (transport.ts), and compact read-only Signal Measurements strip in StudioInspector.tsx (LUFS, TP dBTP, LRA, validity).
    * P3 (Owned Rust solo-voice reconstruction & single-source ensemble boundary): Recorded Decision D07 in docs/audio-integration/DEPENDENCY_DECISIONS.md and implemented spectracraft-mono/src/voice_model.rs (gender-agnostic 60-1100 Hz YIN CMNDF, explicit Voiced/Unvoiced/Uncertain/Silence states, 24-band Bark/ERB relative-dB spectral envelope, 4-band harmonic/aperiodicity ratio, band-limited < 0.45 * fs harmonic oscillator bank + seeded overlap-add shaped noise). Routed all 18 single solo-voice catalog profiles (VoiceMale 0..7, VoiceFemale 8..15, Child / Treble Voice 131, Non-Binary / Androgynous Voice 132) to SourceAnalysisCapability::SoloVoice and all 5 multi-source ensembles (133..137: Vocal Duo, A Cappella Quartet, Chamber Choir, String Quartet, Small Acoustic Combo) to SourceAnalysisCapability::Unsupported across Rust, coverage-matrix.json (138/138), localCatalogLoader.ts, studioRig.ts, and StudioInspector.tsx ("Ensemble Unsupported" disabled button + scope notice + Help topics solo-voice-stage1 & signal-measurements).
  - Implemented (Host-Toolchain-Blocked in headless container; rustfmt verified):
    * GPUI Desktop parity in apps/spectracraft-gpui/{Cargo.toml, src/bridge.rs, src/app.rs, src/inspector.rs}: off-thread measurement cache (GpuiJobBridge::get_or_request_measurement), read-only Signal Measurements card, Stage 1 capability + "Dry <sha> · Ev <sha>" readout, and "Ensemble Unsupported" disablement.
    * Tauri Mobile parity in src-tauri/src/lib.rs: capability metadata in get_studio_catalogs, capability-aware reuse + Unsupported rejection in regenerate_source, get_take_measurement IPC command, and "audio-integration" help doc alignment.
  - Pending / Gated:
    * P4 non-voice family expansions (woodwinds, brass, keyboards/pitched percussion) — gated behind P3 real-recording and human listening review per docs/audio-integration/IMPLEMENTATION_PLAN.md.
Remediation verification:
  - PASS: cargo test --locked -p spectracraft-mono --lib --features loudness (154 passed, 0 failed)
  - PASS: cargo test --locked -p spectracraft-mono --test native_audio_integration --features loudness (6 passed, 0 failed; V01-V15)
  - PASS: cargo test --locked -p spectracraft-mono --test app_session_jobs --test audit_recovery_regressions --test boundaries --features loudness (17 passed, 0 failed)
  - PASS: cargo check/clippy (-D warnings)/test (plugin_host 7/7)/tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi (0 warnings, 0 gpui/rodio/rfd/ebur128/zip/quick-xml/claxon)
  - PASS: cargo clippy --locked -p spectracraft-mono --lib --bins --tests --features loudness (0 errors, 0 warnings in touched modules)
  - PASS: cargo test --locked -p spectracraft-mono --lib --features bench bench::tests (2/2 passed)
  - PASS: cargo build --locked --release -p spectracraft-mono --bins --features loudness + spectracraft-qa measure JSON verification (-14.65 LUFS / -4.03 dBTP on vocal control; null dB/LUFS on digital silence)
  - PASS (engineering controls) / BLOCKED (absent external real WAV): spectracraft-qa qualify-sources -> pass=5, fail=0, blocked=1, not_run=0 (ctrl_vocal_sustained_vowel 1.0 precision/recall/frame-accuracy, 0.0 octave/false-voicing error via voice_model)
  - PASS: cargo fmt --all --check && cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
  - PASS: node scripts/generate-source-qualification-matrix.mjs (138/138 entries) + npm run update:manifest && npm run verify:manifest (68/68 entries, SOURCE-SHA256.json SHA-256 a28eb9b176e1f6e6d3903e6004a97150ea4f8e4399b0711795ed4d260ceeac1e) + spectracraft-qa verify-source
  - PASS: SPECTRACRAFT_BIN_DIR=/tmp/target-sc/release npx --yes tsx --test src/lib/*.test.ts (94/94 passed, 0 failed — including 1:1 138-entry Rust/TS catalog parity & live Express HTTP P1/P2/P3 E2E in audioIntegrationParity.test.ts)
  - PASS: Live Chromium browser verification via playwright-cli (1440x900, 2 rounds, .playwright-cli/r2-desktop-verified.png: 0 console/HTTP errors, Female Soprano Voice Fresh analysis -> Analog / Warm Evidence reused with identical Ev c1f02b47ac, observational Signal Measurements LUFS -20.8 / TP -3.7 dBTP / LRA 1.1 LU / Valid, and Vocal Duo Ensemble Unsupported disabled state)
  - PASS: npm run lint (tsc --noEmit) & npm run build (Vite production build)
  - NOT RUN / BLOCKED:
    * V14 licensed real-recording solo-voice and electric-guitar qualification (BLOCKED pending external VocalSet / Monniaux WAV corpora).
    * V16 / V17 native spectracraft-gpui and src-tauri compilation & interactive window checks (BLOCKED in headless Linux container lacking Wayland/XCB/Vulkan/ALSA/GTK3/WebKit2GTK dev packages).
    * cargo deny check advisories (NOT RUN in container — cargo-deny binary absent; wired in GitHub Actions desktop-ci.yml).
    * V18 human raw and gain-matched listening review (NOT RUN).
Next concrete action: See docs/audio-integration/RECALL.md and docs/audio-integration/STATUS.json (record_revision 4) — run native desktop GPUI and Tauri checks on Linux/Windows/macOS, stage licensed solo-voice + guitar corpora for V14, and record human listening verdicts for V18 before starting P4.
```

```text
Audit / Reinforcement pass: Cross-Stack Reinforcement, CI Compile-Blocker Remediation & Zero-Warning Hardening (2026-12-01)
Bible requirement IDs: SC-ARCH-01..04, SC-STG-01, SC-GOV-01..04, SC-LIB-001..018
Implementation status: Implemented
Remediation verification: PASS (core, CLI, Express, Web Workstation UI & strict Clippy); BLOCKED (native GPUI/Tauri host compile & external real recordings); NOT RUN (human listening review & cargo-deny binary)
Uncommitted changes / source identity: spectracraft-mono/SOURCE-SHA256.json SHA-256 fb39c727520f7b4ac5d1adb19a1c13eebeb81bd4ec9d5a4291ab2f62816ff142 (PACKAGE_MANIFEST.json SHA-256 1bfdb0421cbec956cace2387c983323e3faac252fdd19d48124a922f09d422b9 untouched)
Changed files:
  - apps/spectracraft-gpui/src/inspector.rs (fixed E0599 CI compile blocker on Performance::evidence_sha256() Result<String, _> unwrap; aligned Multi-Source Ensemble copy across all 5 ensembles)
  - src-tauri/src/lib.rs (fixed regenerate_source !Send / !Serialize Result<String, Box<dyn Error>> CI compile blocker on perf.evidence_sha256(); upgraded render_cues to resolve cues_run_id and synthesize with source_index + VoicingControls)
  - .github/workflows/desktop-ci.yml (added --features bench,loudness check + metrics/native_audio_integration --features loudness tests, strict cargo clippy --features bench,plugin-ffi,loudness -- -D warnings gate, and ebur128/zip/quick-xml/claxon exclusion check on plugin-ffi)
  - spectracraft-mono/src/{gap.rs,studio_catalog.rs,translation_layer.rs,source_qualification.rs,reperform.rs,pipeline.rs,room_bench.rs,qa.rs,bin/spectracraft-qa.rs} & spectracraft-mono/tests/{audio_engineering_suite.rs,solo_instrument_verification.rs,audit_recovery_regressions.rs,technical_report_sweep.rs} (eliminated all 18 Clippy lints across lib, bins, and tests with zero DSP/behavioral changes)
  - server.ts, src/lib/transport.ts, src/App.tsx, src/lib/transport.test.ts, src/lib/audioIntegrationParity.test.ts (dynamic Rust binary resolution in runRust/health/audit, bounded 64-entry LRU measurementCache pruned on eviction, and source/voicing/cuesRunId preservation in Stage 1 cue edits)
Verification results:
  - PASS: cargo clippy --locked --offline -p spectracraft-mono --lib --bins --tests --features bench,plugin-ffi,loudness -- -D warnings (0 warnings, 0 errors)
  - PASS: cargo fmt --all --check + rustfmt --check --edition 2021 src-tauri/src/lib.rs + rustfmt --check --edition 2024 apps/spectracraft-gpui/src/*.rs
  - PASS: cargo test --locked --offline -p spectracraft-mono --lib --features loudness (154/154), --test native_audio_integration --features loudness (6/6), --test native_audio_integration (6/6), --lib --no-default-features --features plugin-ffi plugin_host (7/7)
  - PASS: cargo build --locked --offline --release -p spectracraft-mono --bins --features loudness + npm run verify:manifest (68/68) + spectracraft-qa verify-source
  - PASS: SPECTRACRAFT_BIN_DIR=/tmp/target-sc/release npx --yes tsx --test src/lib/*.test.ts (94/94 passed, including cached measurement parity & Solo Voice Stage 1 cue edit preservation)
  - PASS: Live Chromium verification (.playwright-cli/reinforce-r1-desktop.png & .playwright-cli/reinforce-r1-loaded.png: 0 console/HTTP errors, LUFS -21.1 / TP -1.5 dBTP / LRA 1.2 LU / Valid readout) + npm run lint + npm run build
```

## Evidence record (Latest Pass — 2026-12-01 Shared Rust Unification & Permanent Native-Rust-Only Migration)

```text
Finding ID: Shared Rust Unification + Permanent Native-Rust-Only Migration (Stages 1–5; H1, H6, M16, M17, SC-PLATFORM-01)
Bible requirement IDs: SC-GOV-01, SC-GOV-04, SC-STATE-01, SC-STATE-02, SC-PROJECT-01, SC-PROJECT-02, SC-EDIT-01, SC-PLATFORM-01, SC-WORKSPACE-01, SC-VERIFY-01, SC-VERIFY-03
Implementation status: Verified (Core plugin-ffi, cargo tree isolation, native GPUI desktop check/clippy/standalone 9-step journey test, Tauri mobile crate check, SOURCE-SHA256.json 69/69, TypeScript/Express/React removal) | Host-Blocked (Windows/macOS/Android/iOS builds, physical GPU/audio devices, real-recording corpora, human listening review)
Remediation verification:
  - PASS: cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi (0 errors, 0 warnings)
  - PASS: cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi (0 gpui/gpui_platform/eframe/egui/rodio/rfd/ebur128/zip/quick-xml/claxon/craft-docx/craft-wordmodel crates)
  - PASS: cargo check --locked -p spectracraft-gpui & cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings (0 errors, 0 warnings)
  - PASS: cargo test --locked -p spectracraft-gpui --bin spectracraft-gpui app::tests::gpui_full_standalone_journey_import_generate_edit_undo_export_save_close_reopen_play -- --exact (1 passed; 0 failed)
  - PASS: cargo check --locked --manifest-path src-tauri/Cargo.toml (0 errors, 0 warnings over static src-tauri/mobile-shell/index.html)
  - PASS: node scripts/verify-source-manifest.mjs (69/69 match, SHA-256 01d6780479c0a0540cf39f08e8ec68a6b65b9c856fdfe13f0a78b3fe2b32c744) & active TypeScript file count = 0
  - INTERRUPTED: src-tauri --exact unit test task-711 (container reset before scripts/preview-status.mjs port-3000 responder was wired)
Changed files:
  - Added: spectracraft-mono/src/session_ledger.rs, src-tauri/mobile-shell/index.html, scripts/preview-status.mjs
  - Updated Rust: spectracraft-mono/src/{lib.rs,platform.rs,reperform.rs,qa.rs,pipeline.rs,app_session.rs,bin/spectracraft-qa.rs}, apps/spectracraft-gpui/src/{bridge.rs,inspector.rs,app.rs}, src-tauri/src/lib.rs, src-tauri/tauri.conf.json
  - Removed legacy web/TypeScript surface (52 files): server.ts, vite.config.ts, tsconfig.json, index.html, package-lock.json, public/, and entire src/ directory
  - Updated docs/CI/scripts: SPECTRACRAFT_BIBLE.md, README.md, PLATFORM.md, CONTRIBUTING.md, GEMINI.md, SECURITY.md, CRAFT_LIBS_MAINTENANCE.md, docs/GPUI_INTEGRATION.md, .github/workflows/desktop-ci.yml, .github/PULL_REQUEST_TEMPLATE.md, .github/ISSUE_TEMPLATE/bug_report.md, package.json, .env.example, spectracraft-mono/SOURCE-SHA256.json
```

## Evidence record template (For Host Follow-Up Runs)

```text
Finding ID:
Bible requirement IDs:
Implementation status: Pending | In Progress | Implemented | Verified | Blocked
Remediation verification: PASS | FAIL | NOT RUN
Baseline audit commit: 9fbd775800b039f77cb6c9a901a458a0dadb715a
Tested implementation commit:
Uncommitted changes or patch identity, when applicable:
Changed files:
Acceptance scenario covered:
Existing test extended or proposed/new test implemented:
Exact command(s):
Platform, architecture, toolchain, and relevant dependency versions:
Result, exit status, and observed behavior:
Artifact/log path and durable reference or checksum:
Original/input, cue, configuration, and output identities, when applicable:
Remaining failure, uncertainty, or NOT RUN scope:
Blocker and dependency, when applicable:
Next concrete action:
```

## Resumable work sequence (Host Follow-Up)

1. **Execute native Rust compilation & unit/integration gates on a Rust 1.95+ / 1.100.0 host (Linux, Windows, macOS)**: Run `cargo test --locked -p spectracraft-mono --lib --tests`, `cargo test --locked -p spectracraft-mono --features bench`, `cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi`, and `cargo test --locked -p spectracraft-gpui` (plus `cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings` on Rust `1.100.0`) to verify core, plugin-ffi, and sole native GPUI desktop gates (H3, H12–H15, M1, M2, M4, M9–M11, M13, M18; legacy `--features desktop --bin spectracraft-desktop` retired in Stage 3).
2. **Generate `src-tauri/Cargo.lock` and execute Tauri 2 mobile-only Android/iOS builds & device smoke tests** (`src-tauri/` stays excluded from root workspace): Run `cargo check/test --manifest-path src-tauri/Cargo.toml`, `npm run tauri:android:build` (Android SDK/NDK host), and `npm run tauri:ios:build` (macOS/Xcode host) to verify H1 and M15 end-to-end without Node/Express.
3. **Run `spectracraft-qa qualify-sources`**: Execute synthetic controls first, then acquire licensed real recordings (David Monniaux *Slow solo*, GuitarSet, VocalSet, Iowa MIS, URMP) into local manifest paths, update `coverage-matrix.json` from measured outputs, and perform explicit human listening review on exact output hashes.
4. **Finalize `cargo audit`, `cargo deny check`, external DAW plugin wrapper checks, and release manifest**: Run `cargo audit` and `cargo deny check` on the locked graph, validate out-of-repo VST3/AU/AAX/CLAP wrapper compilation against `include/spectracraft_plugin.h`, and re-verify `npm run verify:manifest` after any final Rust edits.
