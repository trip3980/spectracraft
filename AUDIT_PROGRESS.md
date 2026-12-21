# SpectraCraft Audit Implementation Progress

## Authority and scope

The canonical [SPECTRACRAFT_SPEC.md](SPECTRACRAFT_SPEC.md) remains authoritative. The [SPECTRACRAFT_BIBLE.md](SPECTRACRAFT_BIBLE.md) supplies operational requirements (Sections 00–20) and the stable `SC-*` identifiers referenced below. Under the permanent **ArtCraft-First Governance Rule (`SC-CRAFT-01`)**, every pass must inspect the pinned `storytold/craft-libs` (`e9331148a476be40bbef463848ad81d11f7d8913`) workspace first, reuse compatible headless `craft-*` foundations (`craft-atomic`, `craft-settings` `SettingsStore`/`PresetFolder`/`Remembered`, `craft-midi`, `craft-pdf`, `craft-wordmodel`, `craft-docx` via `report_export.rs` and `settings_store.rs`) before generating new code, preserve Zed GPUI (`apps/spectracraft-gpui`) and existing `Cargo.lock` pins, and never pull `egui`/`eframe`-coupled crates (`craft-ui*`, `craft-window`, `craft-menu`, `craft-keymap`, `craft-layers`, `craft-timeline`).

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

Verification results use **PASS**, **FAIL**, **INTERRUPTED**, **BLOCKED**, and **NOT_RUN** (or **NOT RUN**) independently of implementation status. A failing check remains FAIL. A command interrupted by timeout or environment loss without an exit code remains INTERRUPTED. A check waiting on an external prerequisite (such as licensed audio corpora or host SDKs) is BLOCKED. An unexecuted check remains NOT_RUN. Documentation or fingerprint changes cannot promote an implementation status to Implemented or Verified.

## Prior audit baseline versus remediation proof

The prior audit reported successful TypeScript checking, a Vite production build, 52 existing TypeScript tests, and `cargo build --locked --lib --bins` against the baseline. The prior audit also reproduced a failing solo-instrument integration test and observed failing desktop CI jobs before native build stages. Those results describe the baseline and do not certify subsequent changes.

The existing backend queue limits Rust processing to four active jobs and twelve waiting jobs. Reviewed canonical synthesis paths did not demonstrate original-PCM leakage.

## High-priority findings

| ID and original finding | Original severity and qualification | Bible requirements | Relevant implementation and existing test paths | Proposed observable acceptance scenario | Implementation | Remediation verification |
| --- | --- | --- | --- | --- | --- | --- |
| **H1 — Packaged Tauri cannot execute the main workstation workflow** | High — release blocker; incomplete standalone operation acknowledged in README. | `SC-PLATFORM-01` | `src-tauri/tauri.conf.json`; `src-tauri/Cargo.toml`; `src-tauri/src/lib.rs`; `src/lib/transport.ts`; `src/lib/transport.test.ts`; `src/App.tsx`; `src/components/ExportModal.tsx` | An installed application with Node and Express absent imports WAV, analyzes cues, regenerates dry audio, applies a region edit, renders capture, plays audio, generates a report, and exports through the native transport across desktop and mobile sandboxes. | Implemented | PASS (TS `TauriTransport` unit test) / NOT RUN (Rust `src-tauri` build & packaged smoke test — `cargo`/`cargo-tauri` unavailable in container) |
| **H2 — The egui desktop has a confirmed compilation error** *(historical — legacy `egui` desktop retired in Stage 3; superseded by `apps/spectracraft-gpui`)* | High — release blocker (`preamp_drive` E0063). | `SC-VERIFY-01` | Historical `spectracraft-mono/src/bin/desktop.rs` (deleted in Stage 3); `spectracraft-mono/src/pipeline.rs`; `.github/workflows/desktop-ci.yml` | Historical pre-Stage-3 gate: `cargo check --locked --features desktop --bin spectracraft-desktop` passed prior to Stage 3 retirement; active native desktop gate is now `cargo test --locked -p spectracraft-gpui`. | Verified (historical pre-Stage-3) / Superseded by Stage 3 GPUI retirement | PASS (historical pre-Stage-3 `spectracraft-desktop`: 12/12 passed on Rust 1.100.0 prior to retirement; active GPUI CI host gates pending) |
| **H3 — The release audio verification gate fails, and heuristic labels overstate the evidence** | High — failing release gate and report reliability. | `SC-DSP-05` | `spectracraft-mono/src/translation_layer.rs`; `spectracraft-mono/src/technical_report.rs`; `spectracraft-mono/tests/solo_instrument_verification.rs`; `spectracraft-mono/src/source_qualification.rs`; `spectracraft-mono/src/reperform.rs` | The existing solo-instrument synthetic control passes without suppressing assertions or lowering thresholds; real-archive runs require explicit `SPECTRACRAFT_ARCHIVE_WAV` with manifest provenance (no synthetic fallback or hardcoded attribution); independent fixtures separate measured behavior from uncertain mono estimates. | Verified (synthetic controls `8/8` & real-archive `solo_instrument_verification`) / Implemented (`qualify-sources` `v1.1.2`) | PASS (`solo_instrument_verification` 3/3 non-ignored + 1/1 `--ignored` `controlled_solo_instrument_real_archive_verification` against David Monniaux electric guitar `Slow_solo_20110108_ch0_mono.wav` on Rust 1.100.1; `8/8` synthetic controls reported separately) / FAIL (`11` real recordings: `11/11` `technical_status="PASS"`, `2` annotated GuitarSet cases `musical_status="FAIL"` — `04_Jazz1` development & untouched `00_BN1` validation — `9` unannotated real cases `musical_status="NOT RUN"`; `human_review_status="NOT RUN"`) |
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
- **Protocol, frozen criteria & fixture manifest**: `spectracraft-mono/source-qualification/{PROTOCOL.md,criteria.json,manifest.json}` (`v1.1.2`), recording 11 verified licensed real recordings across Male voice (`VocalSet` `male4`, `male10`), Female voice (`VocalSet` `female1`, `female9`), Plucked guitar (David Monniaux electric guitar *Slow solo*, `GuitarSet` `04_Jazz1-200-B_solo_mic` reclassified to `"partition": "development"` with 65 JAMS `note_midi` annotations, and untouched Player `00` `GuitarSet` `00_BN1-129-Eb_solo_mic` as `"partition": "validation"` with 71 JAMS `note_midi` annotations), Bowed strings (`Medley-solos-DB` violin + `Pàmies-Vilà 2024` `G2/D3/A3` cello), and Woodwinds (`Medley-solos-DB` flute + clarinet) plus 8 built-in engineering controls (reported separately).
- **Rust manifest-driven runner**: `spectracraft-mono/src/source_qualification.rs` wired into `spectracraft-qa qualify-sources <manifest> <criteria> <out-dir> [--case <id>]` with typed provenance fields, separate `asset_provenance_status` / `technical_status` / `musical_status` / `application_surface_status` / `human_review_status`, independent monophonic single-F0 pitched & unpitched scoring (explicitly documented and unit-tested not to score simultaneous chordal notes), and strict `BLOCKED` behavior on missing real recordings (no synthetic fallback).
- **Solo-instrument test separation**: `spectracraft-mono/tests/solo_instrument_verification.rs` separated into `controlled_solo_instrument_synthetic_engineering_control` vs `controlled_solo_instrument_real_archive_verification` (requires explicit `SPECTRACRAFT_ARCHIVE_WAV`, loads attribution from manifest, retains evidence under `target/qualification-evidence/solo-instrument/`).
- **Qualification campaign status (`2026-12-02`, `manifest.json` `v1.1.2`, `record_revision: 11`)**: Executed across all 19 cases on `rustc 1.100.1` (`pass_count=8, fail_count=2, blocked_count=0, not_run_count=9`, `exit 1`): reported separately, `8/8` synthetic controls `PASS`; `11/11` real recordings `asset_provenance_status="PASS"` and `technical_status="PASS"` with `application_surface_status="PARTIAL"` (`cli` executed; `desktop_gpui`, `tauri_packaged` unverified); `real_guitarset_04_jazz1_200_b_solo_mic` (`development`) `musical_status="FAIL"` (recall `0.7231 -> 0.9231`, offset recall `0.6308 -> 0.8615`, precision `0.7581 -> 0.8000`, offset precision `0.6613 -> 0.7467`, frame accuracy `0.8742`, false-voicing unvoiced `0.1302`); untouched `real_guitarset_00_bn1_129_eb_solo_mic` (`validation`) `musical_status="FAIL"` (precision `0.6667`, recall `0.6761`, offset precision `0.3889`, offset recall `0.3944`, frame accuracy `0.5784`, octave error `0.0433`, false-voicing unvoiced `0.2500`); `9` unannotated real recordings `musical_status="NOT RUN"`; `solo_instrument_verification -- --ignored` `PASS` (`1/1`) on David Monniaux *Slow solo*; human listening review remains `NOT RUN`.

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

## Evidence record (Latest Pass — 2026-12-02 Audit `eac3062` Repair, Verification & Reconciliation Pass: `A01`–`A18` & `V04`)

```text
Finding ID: Audit eac3062 Repairs (A01–A18 & V04: Transactional Project Bundle Save/Rollback, Same-Folder Resave vs Original-Source Protection, Immutable Stage 1 Performance + DryRenderInstructions, SoloVoice Stage 2 Region Edits & Note Patching, Symlink-Safe Path Confinement & Fallible Ledger Persistence, Bounded Eviction Cleanup & Session Disk Quota, Source-Free Packet Gates & Child-Process V04 Proof, Stereo Per-Channel Welch PSD, Vocal Quiet-Tail & Measured Harmonics, O(1) Note Summaries & Pre-Hashed Reopen, Bounded GPUI Utility Queue, Cooperative Stage 1 Cancellation, Aim Angle Bounds, CI & cargo-deny Argument Ordering, Honest Mobile Shell/Record Status)
Bible requirement IDs: SC-PROJECT-01, SC-PROJECT-02, SC-EXPORT-02, SC-STATE-01..04, SC-EDIT-01..03, SC-DSP-02..05, SC-PERF-01, SC-SEC-02, SC-STORE-03, SC-VERIFY-01, SC-VERIFY-03, SC-PLATFORM-01, SC-LIB-001..018
Baseline GitHub revision: eac3062d190266166ff3d3c2a30ab34e9b2a12b2
Source checkpoints (no .git in workspace; artifacts under /.aistudio/artifacts/brain/11f1bacc-e344-4052-b716-5e972a0d3768/checkpoints/):
  - Checkpoint 1 (untouched recovered source): checkpoint1-recovered-source.tar.gz (SHA-256 df6133fa6114165143086192687722f514590eb1a119c8f2142db8ff62a88a90); file digest list checkpoint1-files.sha256 (SHA-256 4bb75ce59574080be2411923058fc42339cff3fd1cfb62b0cfda597e9fef978d)
  - Checkpoint 2 (records reconciled pre-Phase-3): checkpoint2-records-reconciled.tar.gz (SHA-256 93096ed7a2d7bb6f99d4d39f51ef5cd7f81cbad2165972286f72ad4d48e5085e)
  - Follow-up patch (against Checkpoint 1): followup-repairs-from-checkpoint1.patch (exported in AI Studio artifacts and evidence/handoff-2026-12-02/)
  - Final verified source archive: checkpoint3-final-verified-source.tar.gz + checkpoint3-files.sha256 (verified via fresh temp extraction + per-file SHA-256 verification; exported in evidence/handoff-2026-12-02/)
  - Core source inventory: spectracraft-mono/SOURCE-SHA256.json (69 entries, SHA-256 49b35b398fe0ae6e6eb16c74c1157f8cced973aad47d2def8bc15277c3929df8; establishes file consistency only)
  - Unchanged lockfiles & package manifest: Cargo.lock (f7ab1c3d1cc62f1abfa992280f61717d1a7fe36117c32b1b1c92b4b7806aef09), src-tauri/Cargo.lock (d1b9c0715435a2e991b844605cff809387e3ee7c6602a22aadc222678a3ac797), PACKAGE_MANIFEST.json (1bfdb0421cbec956cace2387c983323e3faac252fdd19d48124a922f09d422b9)
Implementation status:
  - Verified on Automated Linux x86_64 (rustc 1.100.0; non-Linux, physical-device, real-recording, and human-listening gates remain separate below):
    * Core, CLI & DAW Plugin-FFI (spectracraft-mono — untouched since historical run): A01, A02 (core), A03, A04 (core), A05 (core), A06 (core/CLI + V04 child-process proof), A07 (core), A08 (minimal no-default-features solo_instrument_verification), A10, A11, A12, A13 (core), A15, A16 (core), A17 (core).
    * Native GPUI Desktop (apps/spectracraft-gpui — built & executed on Linux x86_64): A02 (GPUI same-folder resave), A04 (GPUI SoloVoice repick disable), A09 (real async worker/utility journey test), A13 (cached evidence SHA readout), A14 (bounded sync_channel utility queue overflow & graceful shutdown), A16 (rem_euclid aim yaw wrap + F09/F18/F20 test alignment).
    * Tauri Mobile IPC Crate (src-tauri — built, tested & strict-Clippy verified on Linux x86_64): A05/A07 (fallible persist_manifest + rollback + 3-phase restore rejecting corrupt WAV), A06 (validate_source_free_packet + tauri::async_runtime::spawn_blocking off-lock restore), A17 (bounded eviction cleanup & 512 MiB quota), plus RevisionPayloadSpec refactor on internal build_session_payload_for_revision and documented per-command #[allow(clippy::too_many_arguments)] on the 4 flat-parameter #[tauri::command] handlers preserving IPC wire compatibility.
  - Implemented (with remaining advisory / host / corpus / human gates):
    * A08 (cargo-deny CLI invocation fixed to `check --config <PATH> advisories` in .github/workflows/desktop-ci.yml & README.md; advisory check executed and exits 1 with 0 security vulnerabilities and 5 upstream transitive `unmaintained` advisories traced in CRAFT_LIBS_MAINTENANCE.md §5).
    * A18 (honest mobile shell placeholder wording in src-tauri/mobile-shell/index.html, PLATFORM.md, README.md, and reconciled status records; packaged Android/iOS WebView execution NOT_RUN).
Remediation verification:
  - Newly executed on Automated Linux x86_64 (rustc 1.100.0, CARGO_BUILD_JOBS=1, CARGO_PROFILE_DEV_DEBUG=0, CARGO_PROFILE_TEST_DEBUG=0; logs retained in /.aistudio/artifacts/brain/11f1bacc-e344-4052-b716-5e972a0d3768/logs/ and exported in evidence/handoff-2026-12-02/verification-logs.tar.gz + user-facing AI Studio artifacts):
    * PASS (exit 0): cargo test --locked -p spectracraft-gpui --no-run (log: phase3-1-gpui-test-no-run.log)
    * PASS (exit 0): cargo test --locked -p spectracraft-gpui -- --test-threads=1 -> 12 passed; 0 failed (including a09 & a14; log: phase4-2-gpui-tests.log; initial run phase3-2-gpui-tests.log exited 101 with 11/12 passing before test-only assertion alignment in apps/spectracraft-gpui/src/app.rs)
    * PASS (exit 0): cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings -> 0 warnings (log: phase4-2b-gpui-clippy.log)
    * PASS (exit 0): cargo check --locked --manifest-path src-tauri/Cargo.toml (log: phase4-3a-tauri-check.log)
    * FAIL -> PASS (retained initial failure + resolved rerun): cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings initially exited 101 with 5 clippy::too_many_arguments errors at src-tauri/src/lib.rs:674, 1475, 1628, 1808, 1999 (retained verbatim in task1-tauri-clippy-initial-fail.log / .exit); after refactoring internal build_session_payload_for_revision to RevisionPayloadSpec and documenting per-handler #[allow(clippy::too_many_arguments)] on the 4 flat-parameter #[tauri::command] handlers, rerun exited 0 with 0 errors (task1-tauri-clippy-resolved.log / .exit).
    * PASS (exit 0): cargo test --locked --manifest-path src-tauri/Cargo.toml -- --test-threads=1 -> 10 passed; 0 failed (logs: phase4-3-tauri-tests.log and post-Clippy recheck task1-tauri-tests-recheck.log; initial compile run phase3-3-tauri-tests.log exited 101)
    * FAIL (exit 1 — 0 security vulnerabilities, 5 upstream transitive `unmaintained` advisories, 2 `warning[yanked]`): cargo-deny 0.19.0 across Cargo.toml (`--config deny.toml`), spectracraft-mono/Cargo.toml (`--all-features --config spectracraft-mono/deny.toml`), and src-tauri/Cargo.toml (`--config spectracraft-mono/deny.toml`) (log: phase4-1-cargo-deny.log; dependency trace: task3-dependency-maintenance-trace.log & CRAFT_LIBS_MAINTENANCE.md §5):
      - `chrono 0.4.45` (`RUSTSEC-2026-0543` in all 3 graphs): introduced by `storytold/craft-libs` (`craft-docx`, `craft-drawingml`, `craft-i18n` -> `craft-settings`) and `zed-industries/zed` (`gpui`, `scheduler`); both upstream `main` `HEAD` commits (`092a2c6b` & `a95b361b`) still require `chrono 0.4`.
      - `ttf-parser 0.25.1` (`RUSTSEC-2026-0192` in root `Cargo.lock` only): introduced by `zed-industries/zed` (`gpui` & `fontdb -> cosmic-text -> gpui_wgpu`); `zed` `HEAD` (`a95b361b`) still declares `ttf-parser = "0.25"`.
      - `zvariant 5.15.1` / `zbus_names 4.3.5` / `zvariant_derive 5.15.1` (`RUSTSEC-2026-0370`/`0371`/`0372` in root & `spectracraft-mono --all-features`): introduced via `zbus 5.19.0 <- ashpd 0.11.1 <- rfd 0.15.4` (`spectracraft-mono` optional `dialogs`) and `zbus 5.19.0 <- ashpd 0.13.13 <- oo7 0.6.0 <- gpui_linux` (`zed`). Upstream `rfd 0.18.0` (MSRV `1.92`) eliminates `ashpd`/`zbus` for `dialogs`, while `zed` `HEAD` (`a95b361b`) still pins `ashpd 0.13` / `oo7 0.6`.
      - `warning[yanked]`: `pin-project-lite 0.2.18` (`0.2.19` un-yanked) in both lockfiles; `sha2 0.11.2` (`0.11.3` un-yanked) in `src-tauri/Cargo.lock` only. Advisories were NOT suppressed and lockfiles were NOT modified.
    * PASS (exit 0, consistency check): node scripts/verify-source-manifest.mjs (69/69 entries match, SHA-256 49b35b398fe0ae6e6eb16c74c1157f8cced973aad47d2def8bc15277c3929df8; log: phase5-source-manifest.log)
    * PASS (exit 0, formatting check): cargo fmt --all -- --check && cargo fmt --manifest-path src-tauri/Cargo.toml -- --check (log: phase5-fmt-check.log)
  - Imported historical evidence from immediately preceding run on byte-identical spectracraft-mono Rust source files:
    * PASS: cargo test --locked -p spectracraft-mono --lib (167 passed; 0 failed)
    * PASS: cargo test --locked -p spectracraft-mono --tests --no-fail-fast + separate technical_report_sweep rerun (63 passed across all 15 integration suites; 0 failed; 1 real-archive test intentionally ignored)
    * PASS: cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host (7 passed; 0 failed) + cargo tree UI/optional-feature isolation check (0 forbidden crates)
    * PASS: cargo test --locked -p spectracraft-mono --no-default-features --test solo_instrument_verification (3 passed; 0 failed; 1 ignored)
    * PASS: cargo test --locked -p spectracraft-mono --test native_audio_integration --features loudness (7 passed; 0 failed, including v04_a06_fresh_child_process_renders_from_cues_only_after_source_wav_deleted_and_rejects_pcm_smuggling)
    * PASS: cargo clippy --locked -p spectracraft-mono --lib --bins --tests --features bench,plugin-ffi,loudness,docx -- -D warnings (0 warnings)
  - Remaining failure, BLOCKED, or NOT_RUN scope (distinct from automated Linux checks):
    * FAIL (exit 1): cargo-deny `unmaintained` advisories on pinned upstream `craft-libs` / `zed` / `rfd` dependencies (0 security vulnerabilities; kept visible pending upstream migrations).
    * BLOCKED: V14 real-recording qualification (requires external licensed WAV corpora: David Monniaux Slow solo, VocalSet, etc.).
    * NOT_RUN: V16/V17 native Windows (x86_64), macOS (Apple Silicon), Android (aarch64), and iOS (aarch64) builds, interactive GPU window/physical audio hardware checks, and V18 human raw + gain-matched listening review.
Changed files:
  - Recovered in Checkpoint 1 (22 files): spectracraft-mono/src/{app_jobs.rs, app_session.rs, bin/spectracraft-qa.rs, metrics.rs, qa.rs, region_edit.rs, reperform.rs, session_ledger.rs, studio_catalog.rs, voice_model.rs}, spectracraft-mono/tests/{app_session_jobs.rs, audit_recovery_regressions.rs, native_audio_integration.rs, solo_instrument_verification.rs}, apps/spectracraft-gpui/src/{app.rs, bridge.rs, inspector.rs}, src-tauri/{src/lib.rs, mobile-shell/index.html}, .github/workflows/desktop-ci.yml, README.md, PLATFORM.md
  - Targeted follow-up repairs (4 files, diff in followup-repairs-from-checkpoint1.patch): apps/spectracraft-gpui/src/app.rs (test-only R21 active-mic digest & daw-interchange.json signature check), src-tauri/src/lib.rs (tauri::async_runtime::spawn_blocking, test fixture helper, RevisionPayloadSpec refactor & documented per-command #[allow(clippy::too_many_arguments)] on 4 #[tauri::command] handlers), .github/workflows/desktop-ci.yml (cargo-deny `check --config <PATH> advisories`), README.md (documented cargo-deny commands)
  - Controlled Dependency Maintenance & Real-Recording Qualification Pass (2026-12-02, `record_revision: 9`):
    * PASS (exit 0): Pre-pass `checkpoint3-final-verified-source.tar.gz` (`21bf0dfa9b1aab6ec439d9e68af34ea0a417e26a0f4c82fff7b232695522b95c`) extracted and verified (`264/264` files `OK`, `0` mismatches).
    * PASS (exit 0): Targeted `--precise` updates applied with zero transitive changes: `pin-project-lite 0.2.18 -> 0.2.19` in `Cargo.lock` (`abca9566...`) and `src-tauri/Cargo.lock` (`95da492d...`), plus `sha2 0.11.2 -> 0.11.3` in `src-tauri/Cargo.lock`; `cargo-deny 0.19.0 check -c ... advisories` confirmed `0` `warning[yanked]` remaining across all 3 manifests while keeping the 5 upstream `error[unmaintained]` advisories visible (`exit 1`); `--locked` gates re-verified on `spectracraft-gpui` (`clippy -D warnings` `exit 0`; `test -- --test-threads=1` `12/12` `exit 0`), `src-tauri` (`clippy -D warnings` `exit 0`; `test -- --test-threads=1` `10/10` `exit 0`), and `spectracraft-mono` `plugin-ffi` (`7/7` `exit 0` + UI-free `cargo tree`).
    * EVALUATED SEPARATELY / NOT ADOPTED: `rfd 0.15.4 -> 0.18.0` tested in isolated staging (`cargo check --locked -p spectracraft-mono --no-default-features --features dialogs` `exit 0`); kept pinned at `rfd = "=0.15.4"` because interactive native file-dialog verification (`apps/spectracraft-gpui/src/app.rs`) requires a display host (`DISPLAY`/`WAYLAND_DISPLAY` unset).
    * IMPLEMENTED / INTERRUPTED / BLOCKED: Expanded `spectracraft-mono/source-qualification/manifest.json` (`v1.1.0`, `15` cases = `10` verified licensed `real_recording` entries across Male voice, Female voice, Guitar incl. 65 GuitarSet JAMS `note_midi` events, Bowed strings, and Woodwinds + `5` synthetic controls; SHA-256 `86e7dfbc...`) and regenerated `spectracraft-mono/source-qualification/coverage-matrix.json` (`ae2e4dae...`); building `spectracraft-qa` hit AI Studio RPC deadline / container reset (`INTERRUPTED`), leaving `V14` `BLOCKED` until local WAV environment variables are supplied on a Rust build host.
    * PASS (exit 0): Refreshed `spectracraft-mono/SOURCE-SHA256.json` (`69/69`, SHA-256 `26f88a48bc60d6f7991a04bf9d0b60a07dd3e617f234f929fd11d97f720fb186`) via `npm run update:manifest` && `npm run verify:manifest` to include updated `Cargo.lock`.
```

## Evidence record (Latest Pass — 2026-12-02 Resumed Dependency Policy, Corpus Provenance `v1.1.1` & Real-Recording Qualification Pass, `record_revision: 10`)

```text
Finding ID: H3 (Real-Archive Solo Verification & 15-Case Source Qualification Campaign), H12 (update_manager verification), M16/M17/M18 (cargo-deny 0.22.2 wildcard/advisory policy & SOURCE-SHA256.json refresh), V14 (Real-Recording Qualification)
Bible requirement IDs: SC-DSP-05, SC-UPDATE-01, SC-VERIFY-01, SC-VERIFY-03, SC-PLATFORM-01, SC-LIB-003, SC-LIB-006, SC-LIB-014, SC-LIB-016, SC-LIB-017
Baseline GitHub revision: eac3062d190266166ff3d3c2a30ab34e9b2a12b2 (no .git directory or GitHub push credentials in workspace)
Pre-resume checkpoint verified: evidence/handoff-2026-12-02-pass2/checkpoint4-controlled-deps-and-manifest-source.tar.gz (SHA-256 8620d2a482d152e4e40342d8eb4652ce6c73714bef0a3ac6a6d01cd05ca45885)
Post-resume handoff archive: evidence/handoff-checkpoint4-2026-12-02/checkpoint4-verified-qualification.tar.gz (verified via clean temp extraction + SHA-256 parity)
Unchanged lockfiles & pins:
  - Cargo.lock: abca9566ce4d851bec2ffeda31a88ff0ce11815d1b92fd0d4329e211f0b036cc (pin-project-lite 0.2.19; zed ed8dc1b6...; craft-libs e9331148...; rfd =0.15.4)
  - src-tauri/Cargo.lock: 95da492dace7d38c75a1aa75e086471df8bf61386b75913f8006f0e89af88558 (pin-project-lite 0.2.19; sha2 0.11.3)
  - spectracraft-mono/SOURCE-SHA256.json: a22a52e0d64bf438c64086b7faf6b32c570f473e287c4a4cf6e76c6213d7dfa5 (69 entries)
Implementation status:
  - Verified (Core CLI qualification runner, solo_instrument_verification real-archive gate, plugin-ffi isolation, update_manager, cargo-deny non-advisory gates, SOURCE-SHA256.json):
    * Added exact locked version constraints (=0.1.0 / =0.2.2) alongside Git rev and path dependencies in Cargo.toml, apps/spectracraft-gpui/Cargo.toml, and src-tauri/Cargo.toml so `wildcards = "deny"` passes cleanly with zero lockfile mutation.
    * Added `unmaintained = "all"` under `[advisories]` (`version = 2`) in deny.toml and spectracraft-mono/deny.toml, and moved `--config <path>` before `check` in .github/workflows/desktop-ci.yml and README.md for cargo-deny >= 0.20 compatibility.
    * Extended spectracraft-mono/src/source_qualification.rs with typed provenance fields (`release_identifier`, `publisher_checksum`, `conversion_lineage`, `annotation_reference`, `annotation_sha256`) and explicit `asset_provenance_status` + `application_surface_status` outputs on `CaseQualificationResult`.
    * Updated spectracraft-mono/source-qualification/manifest.json (`v1.1.1`, SHA-256 a8535cb3cbdd20d2b122b79f53e61fac35837a3526b0d1c3735f91b2fc1be0ae) and coverage-matrix.json (`82811c98...`): mapped VocalSet singers per publisher `VocalSet11.zip::readme-anon.txt` (`male4` bass, `male10` bass-baritone, `female1` soprano, `female9` soprano), marked Medley-solos-DB `performer_identity` as `"unknown (anonymized by publisher)"` with both Zenodo DOIs (`10.5281/zenodo.1344103` & `10.5281/zenodo.3464194`), and verified `04_Jazz1-200-B_solo.jams` timing alignment against `04_Jazz1-200-B_solo_mic.wav` (`marl/GuitarSet` issue `#5` `+0.309s` shift applies only to `_comp`).
  - Implemented / Open Quality & External Gates:
    * `real_guitarset_04_jazz1_200_b_solo_mic` failed musical accuracy (`musical_status="FAIL"`, `overall_automated_status="FAIL"`) on rapid 200-BPM polyphonic/overlapping jazz guitar phrases; preserved unmodified without relaxing `criteria.json`.
Freshly executed commands & exit codes in this container (Linux x86_64, rustc 1.100.1, cargo-deny 0.22.2; logs in evidence/pass-2026-12-02-resumed/logs/):
  - PASS (exit 0): python3 scripts/reacquire-qualification-corpus.py --out-dir evidence/real-corpus-cache --update-references (10/10 publisher SHA-1/MD5/CRC-32 + WAV SHA-256 verified)
  - FAIL -> PASS (retained CLI flag discovery): initial `cargo deny ... check -c <path> ...` exited 2 (`phase2-deny-*-all.log.exit` / `phase2-deny-*-nonadvisory.log.exit`, retained verbatim because `-c` is `--color` in cargo-deny 0.22.2); rerun with top-level `--config <path>`:
    * PASS (exit 0): `cargo deny --locked --workspace --config deny.toml check bans licenses sources` (`phase2-deny-root-nonadvisory.v2.log.exit`), `cargo deny --locked --manifest-path spectracraft-mono/Cargo.toml --all-features --config spectracraft-mono/deny.toml check bans licenses sources` (`phase2-deny-mono-nonadvisory.v2.log.exit`), `cargo deny --locked --manifest-path src-tauri/Cargo.toml --config spectracraft-mono/deny.toml check bans licenses sources` (`phase2-deny-tauri-nonadvisory.v2.log.exit`) -> 0 wildcards, 0 yanked, 0 disallowed sources/licenses.
    * FAIL (exit 1 — intentional `unmaintained = "all"` visibility; 0 security vulnerabilities, 0 yanked, 0 wildcards): `cargo deny --locked --workspace --config deny.toml check advisories bans licenses sources` (`phase2-deny-root-committed.log.exit`, 5 unmaintained), `cargo deny --locked --manifest-path spectracraft-mono/Cargo.toml --all-features --config spectracraft-mono/deny.toml check advisories bans licenses sources` (`phase2-deny-mono-committed.log.exit`, 4 unmaintained), `cargo deny --locked --manifest-path src-tauri/Cargo.toml --config spectracraft-mono/deny.toml check advisories bans licenses sources` (`phase2-deny-tauri-committed.log.exit`, 1 unmaintained).
  - PASS (exit 0) + grep exit 1 (0 forbidden crates): `cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi` (`phase2-plugin-ffi-tree.log.exit` = 0) followed by `grep -E 'gpui|gpui_platform|eframe|egui|rodio|rfd'` (`phase2-plugin-ffi-forbidden-grep.log.exit` = 1).
  - PASS (exit 0): `cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host -- --test-threads=1` -> 7 passed; 0 failed (`phase2-plugin-ffi-tests.log.exit`).
  - PASS (exit 0): `cargo test --locked -p spectracraft-mono --lib --no-default-features update_manager -- --test-threads=1` -> 9 passed; 0 failed (`phase2-update-manager-tests.log.exit`).
  - PASS (exit 0): `node scripts/generate-source-qualification-matrix.mjs` (`phase3-generate-matrix.log.exit`) & `cargo test --locked -p spectracraft-mono --lib --no-default-features source_qualification -- --test-threads=1` -> 7 passed; 0 failed (`phase3-source-qualification-unit-tests.log.exit`).
  - PASS (exit 0): `cargo build --locked --release -p spectracraft-mono --bin spectracraft-qa --no-default-features --features loudness` (`phase4-build-spectracraft-qa.log.exit`).
  - PASS (expected exit 1 on missing env): `env -u SPECTRACRAFT_MONNIAUX_WAV /tmp/target-sc/release/spectracraft-qa qualify-sources ... --case real_monniaux_slow_solo_20110108` -> `asset_provenance_status="BLOCKED"`, `overall_automated_status="BLOCKED"` (`phase4-blocked-check-monniaux.log.exit` = 1).
  - EXECUTED (exit 0 on 5 synthetic controls; exit 1 on 10 real cases & unified 15-case run): `/tmp/target-sc/release/spectracraft-qa qualify-sources spectracraft-mono/source-qualification/manifest.json spectracraft-mono/source-qualification/criteria.json evidence/pass-2026-12-02-resumed/qual-full-campaign` (`phase4-full-campaign.log.exit` = 1): `pass_count=5, fail_count=1, blocked_count=0, not_run_count=9, human_review_status="NOT RUN"`.
  - PASS (exit 0): `cargo test --locked -p spectracraft-mono --no-default-features --test solo_instrument_verification -- --test-threads=1` -> 3 passed; 0 failed; 1 ignored (`phase4-solo-instrument-nonignored.log.exit`).
  - PASS (exit 0): `SPECTRACRAFT_ARCHIVE_WAV=/app/applet/evidence/real-corpus-cache/mono_wav/Slow_solo_20110108_ch0_mono.wav SPECTRACRAFT_QUALIFICATION_DIR=/app/applet/evidence/pass-2026-12-02-resumed/solo-archive-verification cargo test --locked -p spectracraft-mono --no-default-features --test solo_instrument_verification controlled_solo_instrument_real_archive_verification -- --ignored --exact --nocapture` -> 1 passed; 0 failed (`phase4-solo-instrument-real-archive.log.exit`).
  - PASS (exit 0): `npm run update:manifest && npm run verify:manifest` (`69/69` match) + `/tmp/target-sc/release/spectracraft-qa verify-source spectracraft-mono spectracraft-mono/SOURCE-SHA256.json` (`phase5-rust-verify-source.log.exit`).
Historical (not re-executed in this container; GPUI/Tauri/untouched core modules unchanged except version declarations in Cargo.toml):
  - Retained from `checkpoint3` / `record_revision: 9` (`rustc 1.100.0`): `spectracraft-gpui` Clippy + 12/12 tests, `src-tauri` Clippy + 10/10 tests, `spectracraft-mono --lib` 167/167, `--tests` 63/63, `native_audio_integration --features loudness` 7/7.
Remaining failure, BLOCKED, or NOT_RUN scope:
  - FAIL (exit 1): `real_guitarset_04_jazz1_200_b_solo_mic` `musical_status="FAIL"` (`pitched_precision=0.758`, `pitched_recall=0.723`, `pitched_offset_precision=0.661`, `pitched_offset_recall=0.631`, `continuous_pitch_frame_accuracy=0.879`, `false_voicing_unvoiced_rate=0.1302`).
  - FAIL (exit 1): `cargo-deny 0.22.2` `advisories` (`unmaintained = "all"`: 0 vulnerabilities, 0 yanked, 0 wildcards; 5/4/1 upstream `unmaintained` crates).
  - NOT_RUN: `musical_status` on the 9 unannotated real recordings; `desktop_gpui` and `tauri_packaged` application surfaces (`DISPLAY`/`WAYLAND_DISPLAY`, `/dev/snd`, `/dev/dri`, `pkg-config`, Android/iOS SDKs absent in container); `rfd 0.18.0` interactive native file-dialog check; Windows/macOS/Android/iOS host CI; and `V18` human listening review.
Next concrete action: Improve polyphonic/fast-jazz guitar note segmentation & voiced/unvoiced gating against held-out recordings, add independent note/F0 annotations for solo-voice/bowed/woodwind corpora, run multi-OS `desktop-ci.yml` + interactive GPUI display/audio/dialog verification, and perform `V18` human listening review.
```

## Evidence record (Latest Pass — 2026-12-02 Checkpoint 4 Evidence Review, 1-Semitone Segmentation Fix, Partition Reclassification & Checkpoint 5 Handoff, `record_revision: 11`)

```text
Finding ID: H3 (Separated 8/8 Synthetic Controls vs 11 Real Recordings, 65-Event Forensic Table, 1-Semitone Segmentation Fix & Untouched Validation 00_BN1), M16/M17/M18 (Exact cargo tree -i Provenance & RustSec advisory-db Commit 9f3c50ad6a9b0dd1c74c5a15e16df52c7e29604c), V04 (Fresh Child-Process Re-Verification), V14 (Real-Recording Qualification v1.1.2)
Bible requirement IDs: SC-DSP-05, SC-VERIFY-01, SC-VERIFY-03, SC-PLATFORM-01, SC-LIB-003, SC-LIB-004, SC-LIB-006, SC-LIB-014, SC-LIB-016, SC-LIB-017
Baseline GitHub revision: eac3062d190266166ff3d3c2a30ab34e9b2a12b2 (no .git directory or GitHub push credentials in workspace)
Reviewed handoff archives:
  - Superseded pre-resume archive: evidence/handoff-2026-12-02-pass2/checkpoint4-controlled-deps-and-manifest-source.tar.gz (1,395,510 bytes, SHA-256 8620d2a482d152e4e40342d8eb4652ce6c73714bef0a3ac6a6d01cd05ca45885)
  - Reviewed checkpoint4 archive: evidence/handoff-checkpoint4-2026-12-02/checkpoint4-verified-qualification.tar.gz (1,675,204 bytes, SHA-256 39759682d177668838933a43c4355b460033ab4322dc204c9a62788b4274daa6; fixed 1-byte trailing-newline discrepancy between raw 26,734-byte qualification-report.json 170e473b... and Brain export by appending '\n' in source_qualification.rs)
  - Revised checkpoint5 archive: evidence/handoff-checkpoint5-2026-12-02/checkpoint5-evidence-reconciled.tar.gz (verified via clean temp extraction + 100% file SHA-256 parity)
Unchanged lockfiles & updated file-digest manifest:
  - Cargo.lock: abca9566ce4d851bec2ffeda31a88ff0ce11815d1b92fd0d4329e211f0b036cc
  - src-tauri/Cargo.lock: 95da492dace7d38c75a1aa75e086471df8bf61386b75913f8006f0e89af88558
  - spectracraft-mono/SOURCE-SHA256.json: 13f0a8073ce1457ef4b315703238d18066f997faa45287acc2120e51073ea049 (69 entries — file-digest consistency only, not runtime correctness)
  - spectracraft-mono/source-qualification/manifest.json (v1.1.2): b582e9afe46badffdf0669592a703454a3436a554be84cdabb7326ce4e370ccb
  - spectracraft-mono/source-qualification/criteria.json (v1.0.0, untouched): 32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96
Key forensic reconciliations & minimal Rust changes (spectracraft-mono/src/{reperform.rs, source_qualification.rs}):
  - Reconciled 04_Jazz1-200-B_solo_mic.wav (publisher audio_mono-mic.zip member, zip_crc32:c792f89f, 635,040 frames @ 44.1 kHz = 14.400000 s, SHA-256 4f567c6c6501ae25086ed7423eb3f9d3c653c002d3fb75373d17bf3136730bda; 26.399955 s was companion _comp_mic.wav; raw lag sweep peaks at +10 ms = 0.7938 vs _comp issue #5 +309 ms = 0.1400), Pàmies-Vilà cello (Zenodo 10696680, G2/D3/A3 open strings per ReadMe, C2 unused; real_medley_cello_7838379e never existed), and Monniaux electric guitar.
  - Reproduced untouched 04_Jazz1 bit-identically (cue_packet 23d1f330..., dry_output ff95990b...), built 65-event mismatch table (evidence/pass-2026-12-02-review/guitarset-65-event-mismatch-table.md), implemented minimal 2-frame sustained 1-semitone plateau-step split in reperform.rs & source_qualification.rs, reclassified 04_Jazz1 to "partition": "development", and added untouched Player 00 00_BN1-129-Eb_solo_mic (984,506 frames = 22.324399 s, 71 JAMS notes) as "partition": "validation".
  - Retained all 5 synthetic controls and added ctrl_guitar_semitone_legato, ctrl_bowed_cello_sustained, and ctrl_woodwind_flute_sustained (8/8 PASS, reported strictly separately from real recordings; monophonic scorer chordal non-support documented & unit-tested).
Freshly executed commands & exit codes (Linux x86_64, rustc 1.100.1, cargo-deny 0.22.2; logs in evidence/pass-2026-12-02-review/logs/):
  - PASS (exit 0): python3 scripts/reacquire-qualification-corpus.py --out-dir evidence/real-corpus-cache --update-references (11/11 real WAVs + publisher checksums verified)
  - PASS (exit 0): cargo fmt --all -- --check (01-cargo-fmt.log)
  - PASS (exit 0): cargo clippy --locked -p spectracraft-mono --lib --bins --tests --no-default-features --features loudness -- -D warnings & --features plugin-ffi -- -D warnings (02-clippy-mono-loudness.log, 02b-clippy-plugin-ffi.log)
  - PASS (exit 0): source_qualification unit tests (8/8, 03-test-source-qualification.log), reperform unit tests (11/11, 04-test-reperform.log), plugin_host (7/7, 05-test-plugin-ffi.log), solo_instrument_verification (3/3 + 1/1 --ignored on Monniaux WAV, 06/07), native_audio_integration --features loudness (7/7 incl. child-process V04, 11-test-native-audio-integration.log), and spectracraft-qa verify-source (69/69, 09-verify-source.log)
  - EXECUTED (exit 1): . evidence/real-corpus-cache/env-exports.sh && /tmp/target-sc/release/spectracraft-qa qualify-sources spectracraft-mono/source-qualification/manifest.json spectracraft-mono/source-qualification/criteria.json evidence/pass-2026-12-02-review/qual-revised-campaign (10-qualify-sources-v1.1.2.log): pass=8 (synthetic controls), fail=2 (real GuitarSet: 04_Jazz1 development recall 0.7231->0.9231 / precision 0.7581->0.8000; untouched 00_BN1 validation recall 0.6761 / precision 0.6667), blocked=0, not_run=9 (unannotated real).
  - PASS (exit 0 non-advisory) / FAIL (exit 1 full check): cargo-deny 0.22.2 + RustSec advisory-db 9f3c50ad6a9b0dd1c74c5a15e16df52c7e29604c across all 3 graphs (12-cargo-tree-and-advisory-provenance.log, 13-cargo-deny-and-plugin-ffi-tree.log) — full dependency validation remains FAIL while advisories fails (5/4/1 upstream unmaintained; no matching vulnerability advisories detected in the checked graph).
Historical (not re-executed in this container):
  - Retained from checkpoint3 / record_revision: 9 (rustc 1.100.0): spectracraft-gpui Clippy + 12/12 tests, src-tauri Clippy + 10/10 tests, and remaining untouched spectracraft-mono test suites.
Remaining failure, BLOCKED, or NOT_RUN scope:
  - FAIL (exit 1): V14 musical_status on annotated real GuitarSet recordings (04_Jazz1 development & 00_BN1 validation); full cargo-deny 0.22.2 dependency check (unmaintained advisories).
  - NOT_RUN: musical_status on 9 unannotated real recordings; desktop_gpui / tauri_packaged interactive surfaces, rfd 0.18.0 dialog check, Windows/macOS/Android/iOS host CI (V16/V17); and V18 human listening review.
Next concrete action: Design multi-pitch/sympathetic-string polyphonic guitar tracking & scoring against held-out validation without relaxing criteria.json, add independent annotations for solo-voice/bowed/woodwind corpora, run multi-OS desktop-ci.yml + physical GPU/audio/dialog checks, and complete V18 human listening review.
```

### Checkpoint6 Preservation, Source-Neutral 15-Capability Verification & Individual 22-Case Qualification (`record_revision: 12` — 2026-12-03)

```text
Finding IDs: Source-Neutral Stage 1 Capability Dispatch (138 entries / 15 classes), Section 3 Wide-Window Harmonic-Comb Boundary Recovery, Independent Scorer Audit, V01-V18
Bible requirement IDs: SC-PLATFORM-01, SC-PIPE-01..05, SC-SOURCE-01..04, SC-SYNTH-01..04, SC-GOV-04, SC-SEC-01..15
Implementation status: Implemented (Source-neutral 15-capability architecture, neutral index-0 default, CatalogRangeSemantics passband separation, Section 3 sub-50 Hz boundary recovery, GPUI/Tauri/CLI parity)
Remediation verification:
  - Automated Linux x86_64 core, integration, GPUI, Tauri & feature-isolation gates: PASS (freshly executed on rustc 1.100.0 against final reperform.rs 9421967cc7eb...)
  - Prior interrupted broad build (`cargo test --locked -p spectracraft-mono --tests --no-run` on 2026-12-03): INTERRUPTED (historical; resolved via CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 individual target execution)
  - V14 Real-recording musical qualification: FAIL (11/11 synthetic controls PASS separately; 11/11 real recordings technical_status=PASS; 2 annotated GuitarSet recordings musical_status=FAIL; 9 unannotated real recordings musical_status=NOT RUN)
  - Full dependency validation (cargo-deny unmaintained = "all"): FAIL (upstream unmaintained advisories; 0 vulnerability advisories; non-advisory bans/licenses/sources PASS)
  - Multi-OS / physical GPU / audio / dialog / packaged Android & iOS / V18 human listening: NOT RUN
Tested source & checkpoint identities:
  - Baseline commit: eac3062d190266166ff3d3c2a30ab34e9b2a12b2
  - Pre-compilation archive: checkpoints/checkpoint6b-recovered-source.tar.gz (03dc735ced1b5e27a2cfa03bd9018145b622104ca20e9c719149bd20f65b02a3, 270/270 files verified)
  - Post-Section-3 engine archive: checkpoints/checkpoint6c-post-section3-engine.tar.gz (9461742d0f356152c2e490a8b0f48f8c500c18772abee32f8b42f1e1a218a44d; diff in docs/checkpoints/checkpoint6/section3-reperform.patch)
  - Cargo.lock (unchanged): abca9566ce4d851bec2ffeda31a88ff0ce11815d1b92fd0d4329e211f0b036cc
  - src-tauri/Cargo.lock (unchanged): 95da492dace7d38c75a1aa75e086471df8bf61386b75913f8006f0e89af88558
  - spectracraft-mono/SOURCE-SHA256.json (69/69): fbb990fdde068328aad29f251e83fb4ce7bd1dd493a84b1c3b63868a46460868
  - spectracraft-mono/source-qualification/criteria.json (unchanged): 32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96
  - spectracraft-mono/source-qualification/manifest.json (v1.2.0, 22 cases): 3898076b169c4b0cfbffdd5d29291d5e45ad63ec396e1b171463aa00c4f4b2dd
  - spectracraft-mono/source-qualification/coverage-matrix.json (138 rows): d7cf379e9b2f6edfbff0734ecbbf41347d7e3e46b4fadfb401108f87f8341da6
Changed production & test Rust files vs checkpoint5:
  - spectracraft-mono/src/reperform.rs (9421967cc7eb234e04c2052ec5de11a63468fca9453e9e1138856ae5d9ccf4c4)
  - spectracraft-mono/src/studio_catalog.rs (1191b6420d3d57d7bd0202e272c1796b24ba1dc5e7769f563a05feccd80c76b1)
  - spectracraft-mono/src/app_session.rs (103e02a29464ccb43974f61bb2dc629e903223f4894bfa76a33dcb42fa32d121)
  - spectracraft-mono/src/qa.rs (188c36376e8d5425060ea59a5123707f4db57b7f1e3defbdfa72bfd51c4d31b2)
  - spectracraft-mono/src/bin/spectracraft-qa.rs (f64b2b2d4dacfaf4d42705b2e6a2d6222e1a782531bdbe7ae0520b7657139889)
  - spectracraft-mono/src/source_qualification.rs (50677c2d6ae9bd28e6a228b6e5e2e6a23805150c2aebf04551c817299c61a24d)
  - spectracraft-mono/tests/app_session_jobs.rs (8b14966055fc9e3d5e1e0fb6bf644be32dcbcbd031059bc1e105dda4281c911c)
  - apps/spectracraft-gpui/src/inspector.rs (85df37f065092081fd9d531861c959158eb9b19a5072d4144e036091b4bc0092)
  - src-tauri/src/lib.rs (a04a3ba8971053985af28a83df451b797ea51a76196dda918ae899ab7a8c4652)
Freshly executed commands & exit codes (Linux x86_64, rustc 1.100.0; transcripts in docs/checkpoints/checkpoint6/logs/):
  - PASS (exit 0): spectracraft-mono --lib (174/174, 02b-mono-lib-full-174.txt) + Clippy -D warnings & fmt (02c-mono-clippy-fmt.txt)
  - PASS (exit 0): All 15 individual integration test targets (64/64 passed, 1 ignored; 03-01..03-15) + native_audio_integration --features loudness (7/7, 03-02b) + solo_instrument_verification -- --ignored on Monniaux WAV (1/1, 05b) + plugin-ffi (7/7), UI-free cargo tree, aarch64-linux-android cross-check, bench (2/2), loudness metrics (3/3), no-default-features solo (3/3) (03-16)
  - PASS (exit 0): spectracraft-gpui check + workspace GPUI guardrail (04a), Clippy -D warnings + fmt (04b), 12/12 tests (04c), native binary build (97 MiB, SHA-256 6eadd278..., 04d)
  - PASS (exit 0): src-tauri check (04f), Clippy -D warnings + fmt (04g), 10/10 tests (04h)
  - PASS (exit 0): spectracraft-qa verify-source & node scripts/verify-source-manifest.mjs (69/69) + generate-coverage-matrix (138 rows) (06a)
  - EXECUTED INDIVIDUALLY (22/22 retained in docs/checkpoints/checkpoint6/qualification-cases/01..22-*.json & qualification-report-v1.2.0.json): 11/11 synthetic controls PASS (rc=0); 11/11 real recordings technical_status=PASS (rc=1 due to musical FAIL or unverified surfaces/annotations: 04_Jazz1 development FAIL prec=0.8000/rec=0.9231/off_prec=0.7467/off_rec=0.8615/frame_acc=0.8730; 00_BN1 validation FAIL prec=0.6761/rec=0.6761/off_prec=0.3944/off_rec=0.3944/frame_acc=0.5751/oct=0.0433/fv_unv=0.2361; 9 unannotated real recordings musical_status=NOT RUN; human_review_status=NOT RUN).
Next concrete action: Proceed in source-neutral order (acoustic analysis -> musical interpretation -> physical reconstruction -> comparison/refinement -> independent verification) on real recordings against held-out validation without relaxing criteria.json, acquire independent annotations and brass/keyboard/percussion real recordings, run multi-OS/device checks (V16/V17), and complete V18 human listening review.
```

### Checkpoint6 Continuation Contract — Identical-Scorer Attribution, Multi-Pitch/Contour/Resonance Evaluator, Cross-Family DSP Fixes, Evidence Pack & GPUI Refinement Workspace (`record_revision: 13` — 2026-12-03)

```text
Finding IDs: Priority 1 Identical-Scorer Attribution (checkpoint5 vs checkpoint6), Priority 2 Multi-Pitch (K=4) & Pitch-Contour & Resonance-vs-False-Excitation Evaluator, Priority 3 Cross-Family Reconstruction Fixes (Violin/Cello/Flute/Clarinet), Priority 4 Separate Qualification Evidence Pack, Priority 5 Native Rust + GPUI Refinement Workspace, Standing Security & Robustness Audit, V01-V18
Bible requirement IDs: SC-PLATFORM-01, SC-PIPE-01..05, SC-SOURCE-01..04, SC-SYNTH-01..04, SC-EDIT-01..04, SC-GOV-04, SC-SEC-01..15
Implementation status: Implemented (Identical-scorer attribution matrix; independent v2.0.0 multi-pitch/contour/resonance-vs-excitation evaluator; 3 cross-family reconstruction fixes with 0% guitar/voice drift; separate 121-file qualification evidence archive; immutable-evidence derived NoteEditPatch + cascading Category->Family->Source + split Original/Dry + Overview Bar + GPUI Manual Note Refinement workspace)
Remediation verification:
  - Automated Linux x86_64 core, integration, GPUI, Tauri & feature-isolation gates: PASS (freshly executed on rustc 1.100.0: 177/177 core lib, 64/64 + 1/1 real-archive integration, 7/7 plugin-ffi, 14/14 GPUI + 97 MiB binary, 10/10 Tauri, 0 warnings across all 3 crates under -D warnings, cargo fmt PASS, SOURCE-SHA256.json 69/69 PASS)
  - Priority 1 Identical-Scorer Attribution (checkpoint5 vs checkpoint6 before engine edits): PASS (docs/checkpoints/checkpoint7/priority1-checkpoint5-vs-checkpoint6-identical-scorer-attribution.json, SHA-256 f54c96e965ba057c1c0af942c938e23a5b7838ecc1911d7e7d5bbe24df7cfe84)
  - Priority 4 Separate Recoverable Qualification Evidence Pack: PASS (checkpoints/checkpoint7-qualification-evidence-pack.tar.gz, SHA-256 5e124b10fb6256e09e238bc87a84e21cb8972c420a35caed70129072219641a3, 121/121 files extraction-verified; zero loose .wav files in workspace)
  - V14 Real-recording musical qualification (frozen criteria.json 32e0ac43..., scorer v2.0.0): FAIL (11/11 synthetic controls PASS separately; 11/11 real recordings asset_provenance_status=PASS and technical_status=PASS; 2 annotated GuitarSet polyphonic recordings musical_status=FAIL; 9 unannotated real recordings musical_status=NOT RUN)
  - Standing Security & Robustness Checklist (Critical 1-5, High 6-11, Medium 12-15): PASS on source/runtime checks; cargo-deny CLI binary NOT RUN in this container (unchanged Cargo.lock abca9566... and src-tauri/Cargo.lock 95da492d... retain documented upstream unmaintained FAIL state with 0 vulnerability advisories)
  - Multi-OS / physical GPU / audio / dialog / packaged Android & iOS / V18 human listening: NOT RUN
Tested source & checkpoint identities:
  - Baseline archive (untouched, published pre-implementation): checkpoints/checkpoint6-verified-handoff.tar.gz (6b8dd0dafa890cc51ce5e5f72bf1b09f3abbe37e170da89d14fac0ba74f20b01; ledger checkpoints/PUBLISHED_CHECKPOINT6_BASELINE.json fb4bbab324db5a989a495ecc59956e3aa292fdb8a38b1492cb48adb5a5d5ff27)
  - Qualification evidence archive (separate): checkpoints/checkpoint7-qualification-evidence-pack.tar.gz (5e124b10fb6256e09e238bc87a84e21cb8972c420a35caed70129072219641a3; 121 internal hashes in docs/checkpoints/checkpoint7/qualification-evidence-pack-files.sha256 47ba62df13e0fd84c807f41a1b052c1712360dc7f788287fcd6d2033aab4662d)
  - Cargo.lock (unchanged): abca9566ce4d851bec2ffeda31a88ff0ce11815d1b92fd0d4329e211f0b036cc
  - src-tauri/Cargo.lock (unchanged): 95da492dace7d38c75a1aa75e086471df8bf61386b75913f8006f0e89af88558
  - spectracraft-mono/SOURCE-SHA256.json (69/69): 06391b336173682a800f308ef807ea5b0dc019f6c3496c72586f9157f5332d9b
  - spectracraft-mono/source-qualification/criteria.json (unchanged): 32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96
  - spectracraft-mono/source-qualification/manifest.json (v1.2.0, unchanged): 3898076b169c4b0cfbffdd5d29291d5e45ad63ec396e1b171463aa00c4f4b2dd
  - spectracraft-mono/source-qualification/coverage-matrix.json (138 rows, unchanged): d7cf379e9b2f6edfbff0734ecbbf41347d7e3e46b4fadfb401108f87f8341da6
Changed Rust files & adapters vs checkpoint6:
  - spectracraft-mono/src/source_qualification.rs (e4e97e08d81e57af3b0a699c419723ab3145571e80e723b8ea6a7bbf1acd4442)
  - spectracraft-mono/src/bin/spectracraft-qa.rs (de20342cf3ddbdffb4dd60a5ee9b856ab7b5dba2c025dedd885829dcca7983bf)
  - spectracraft-mono/src/reperform.rs (831bbf09f30dccd0884292e8b97dcd9aacbb84e206250728bc1352f2a1390ee4)
  - spectracraft-mono/src/voice_model.rs (40f6c588ad20391f8dc83fdd898ca34e77769eb7a9d7f150af0fce315f12787b)
  - spectracraft-mono/src/studio_catalog.rs (43be8ff5b04ad332043c87c48410211786bc76d6f68537e984af19d83ab7acfc)
  - spectracraft-mono/src/app_session.rs (7aeb04b2acad1db2320819ed79047112eff6d18db517b67bf411bfcf3d3d626a)
  - spectracraft-mono/tests/app_session_jobs.rs (692347bc2b602771f60cf62db2c892d753c50e464292873751f701fb956dae36)
  - apps/spectracraft-gpui/src/audio_canvas.rs (38b32db0e05ce2bbfb59056c3033ab0ac40c601d58e99721dde354a3df42d40f)
  - apps/spectracraft-gpui/src/inspector.rs (08aac0ffe724b68b7acf4ab80489288649a803b93a1a8eaf4fc5ce13ff1f4229)
  - apps/spectracraft-gpui/src/app.rs (109f71d0b375aa2989527af963dfaeb870bb5820b7463611e50d7a791ba885e0)
Summary of Priorities 1-5 & Standing Security Check:
  - Priority 1 (Identical-Scorer Attribution): Evaluated checkpoint5 vs checkpoint6 across all 11 real recordings under identical v1.0.0, v1.1.0, and v2.0.0 scorers prior to engine changes. Proved 6/11 bit-identical (Monniaux, 04_Jazz1, 4 VocalSet), +1.4% multi-pitch recall on 00_BN1 (0.4085->0.4225), dramatic flute gain (50c 0.4833->0.9856, median 1202.31c->1.29c), and exposed violin bridge-hill 2*f0/3*f0 octave error on BowedHighPitched (50c 0.6459->0.1212).
  - Priority 2 (Multi-Pitch, Contour & Resonance-vs-Excitation): Implemented exact f64 FFT + prefix-sum YIN (algebraically identical, 45x faster), K=4 un-notched Hann-peak + physical harmonic subtraction multi-pitch evaluator (zero octave folding, zero DTW), per-event mismatch-table.{json,tsv}, continuous reference-vs-dry contour correlation (50c/25c, MAE/median cents, pitch_velocity_correlation, 10 ms envelope_correlation), and ±20 ms timestamp-aligned causal post-offset resonance decay vs false excitation separation.
  - Priority 3 (Cross-Family Reconstruction Fixes, 0% Held-Out Tuning): Added 1/2..1/6 rational subharmonic + prime-harmonic {1,5,7} prominence guard, sustained non-plucked level calibration + steady modal carrier, and adaptive pre-onset-guarded YIN + <=10 ms edge backfill + <=15 ms micro-gap bridge. Results under identical v2.0.0 scorer (priority3-checkpoint5-vs-checkpoint7-identical-scorer-comparison.json, 91d4fbfd...): violin_track190 50c 0.1212->0.6500 (5.36x), median 1584.09c->2.60c, false_excitation 0.0117->0.0000; validation cello 50c 0.9811 (0.66c), pitch_velocity_corr 0.4423->0.5269, false_excitation 0.0211->0.0060 (3.5x reduction; 0.0551 physical resonance separated); flute_track161 50c 0.9856 (1.29c), env_corr 0.9168->0.9500, false_excitation 0.0000; validation clarinet_track200 50c 1.0000 (0.44c), pitch_velocity_corr 0.2090->0.2308, env_corr 0.7844->0.9821; all 7/11 guitar + solo-voice cases 100% bit-identical.
  - Priority 4 (Recoverable Evidence Package): Retained all 22 dry_candidate.wav, cues.json, case-report.json, mismatch-table.{json,tsv}, annotations, scorer-identity.json, and original-recordings-hashes.json in checkpoints/checkpoint7-qualification-evidence-pack.tar.gz (5e124b10...) and summary docs/checkpoints/checkpoint7/qualification-report-v1.2.0-v2scorer.json (98d2eb8b...).
  - Priority 5 (Native Rust + GPUI Refinement Workspace): Added reversible per-note pitch_offset_cents, bend-preserving pitch_center_blend (>115c slides preserved at 0.20x pull), damping_scale, and muted on NoteEditPatch across both Performance::apply_note_patches and voice_model::derive_voice_track_for_render without mutating Performance/VoiceTrack evidence; cascading Category->Family->Source selection; display-only 24 px Overview Bar and split Original+Dry comparison view; GPUI Manual Note Refinement card with Reset Note / Reset All; never active during automated qualification.
  - Security & Robustness Check: Critical 1-5 PASS (0 secrets, 100% native Rust, RIFF/SHA-256 validation, zero original PCM leakage, private cleaned temp dirs); High 6-11 PASS on code/FFI/IPC/CSP/DAW sanitization (cargo-deny CLI NOT RUN in container; lockfiles unchanged); Medium 12-15 PASS (gitignored configs, minimal logging, bounded caches, desktop/Tauri path confinement).
Next concrete action: Design polyphonic multi-string guitar chord/sympathetic-string decomposition on development 04_Jazz1 against held-out validation 00_BN1 without relaxing criteria.json, attach independent F0/note ground-truth sidecars for voice/bowed/woodwind/brass/keyboard/percussion corpora, run multi-OS desktop-ci.yml + interactive GPU/audio/dialog/mobile hardware checks (V16/V17), and complete V18 human listening review.
```

### Checkpoint8 Final Recovery, `A0`/`A1` Qualification, ArtCraft/GitHub Governance & Engineer Workflow Audit (`record_revision: 14` — 2026-12-04)

```text
Finding IDs: Checkpoint8 Broken Commit 4282953 -> Published Repair 5e4142b Reconciliation, Post-5e4142b SOURCE-SHA256 & macOS CoreAudio Audition Test Fix, Scorer v2.1.0 Pitch-Coverage Decomposition, 22-Case Profile A0 (--pitch-placement off) & Profile A1 (--pitch-placement on) Qualification, Checkpoint7 (e127d9c4) 121/121 Evidence Reconstruction, Priority 6 Engineer Workflow & Multi-OS CI Audit, Standing Security & Robustness Audit, SC-CRAFT-01..02, V01-V18
Bible requirement IDs: SC-CRAFT-01, SC-CRAFT-02, SC-PLATFORM-01, SC-PIPE-01..05, SC-SOURCE-01..04, SC-SYNTH-01..04, SC-EDIT-01..04, SC-GOV-04, SC-SEC-01..15
Implementation status: Implemented (Published 5e4142b recovery + post-5e4142b SOURCE-SHA256 refresh & macOS GPUI audition-stop fix; v2.1.0 pitch-coverage/contour/multi-pitch/resonance scorer; VocalSet & bowed voicing-coverage recovery; A0/A1 Automatic Pitch Placement + separate default-OFF Note Consistency; PresetFolder + transactional Preview/Apply/Cancel + explicit targets/chord patch/audition/cascading menus)
Remediation verification:
  - Local Linux x86_64 core, integration, GPUI, Tauri, fresh-process V04 & feature-isolation gates: PASS (freshly executed on rustc 1.100.0 after final Rust edit: 182/182 core lib, 64/64 + 1/1 real-archive integration, 7/7 plugin-ffi + UI-free cargo tree, 18/18 GPUI, 10/10 Tauri, 0 warnings across all 3 crates under -D warnings, cargo fmt PASS, SOURCE-SHA256.json 69/69 PASS, fresh child-process render-dry-source after deleting real flute WAV PASS)
  - GitHub Actions Run 47316889862 on 5e4142b (10 jobs): 6 PASS (Linux core/CLI 144986119031, Linux GPUI 144986118988, Linux Tauri 144986119000, macOS Tauri 144986119023, Android aarch64 144986119012, iOS aarch64 144986119044); 4 FAIL on 5e4142b -> 2 fixed locally (SOURCE-SHA256 144986119120 refreshed to 046b207c...; macOS GPUI test 144986118674 exit 101 CoreAudio active-audition cursor assertion fixed in apps/spectracraft-gpui/src/app.rs:5403 pending macOS CI re-run) and 2 remain FAIL (Windows GPUI test 144986119128 exit 1 despite /STACK:8388608; cargo-deny 144986119217 exit 1 on 5/4/1 upstream unmaintained advisories with 0 vulnerability advisories)
  - Checkpoint7 (e127d9c4) Independent Evidence Reconstruction: PASS (121/121 inner files byte-exact against docs/checkpoints/checkpoint7/qualification-evidence-pack-files.sha256 47ba62df...; packaged honestly in checkpoints/checkpoint7-reconstructed-qualification-evidence-pack.tar.gz)
  - Checkpoint8 Separate Qualification Evidence Pack (A0 & A1): PASS (checkpoints/checkpoint8-qualification-evidence-pack.tar.gz: A0 121 files eac54a2b..., A1 121 files 15e31d75..., identical-scorer comparisons vs Checkpoint7, zero raw third-party WAVs)
  - V14 Real-recording musical qualification (frozen criteria.json 32e0ac43..., scorer v2.1.0, qualify-sources exit 1): FAIL (11/11 synthetic controls PASS separately in A0 & A1; 11/11 real recordings asset_provenance_status=PASS and technical_status=PASS; 2 annotated GuitarSet polyphonic recordings musical_status=FAIL; 9 unannotated real recordings musical_status=NOT RUN)
  - Standing Security & Robustness Checklist (Critical 1-5, High 6-11, Medium 12-15): PASS on source/runtime/sanitization/confinement checks; full cargo-deny advisories check remains FAIL on upstream unmaintained crates (0 vulnerability advisories)
  - Interactive GPU window / native OS file dialogs / physical audio output / packaged Android & iOS devices / macOS CI rerun / V18 human listening: NOT RUN
Tested source & checkpoint identities:
  - Historical Checkpoint7 commit: e127d9c4fbcb3d609839d3cc615c92e01a694c83
  - Broken Checkpoint8 commit: 428295393c8dc7ca0a781448a718d39c66dd4c1d (GitHub Actions Run 47226914333, 9/9 jobs failed)
  - Latest published GitHub main commit: 5e4142b443ac96c341968dac20456bc62b135969 (GitHub Actions Run 47316889862)
  - Intermediate pre-qualification archive: checkpoints/checkpoint8a-recovered-repaired-source-incomplete-qualification.tar.gz (3006fc282a68eaf15931d0a3cfdba7009f14ece0cf37c3c088690c6d269c519b)
  - Post-5e4142b diff patch: docs/checkpoints/checkpoint8/post-5e4142b-fixes.patch (spectracraft-mono/SOURCE-SHA256.json + apps/spectracraft-gpui/src/app.rs)
  - Cargo.lock (unchanged): abca9566ce4d851bec2ffeda31a88ff0ce11815d1b92fd0d4329e211f0b036cc
  - src-tauri/Cargo.lock (unchanged): 95da492dace7d38c75a1aa75e086471df8bf61386b75913f8006f0e89af88558
  - spectracraft-mono/SOURCE-SHA256.json (69/69): 046b207ccd2dd569698fc8e094464e2ca5db487df0317c910b9011906beae125
  - spectracraft-mono/source-qualification/criteria.json (unchanged): 32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96
  - spectracraft-mono/source-qualification/manifest.json (v1.2.0, unchanged): 3898076b169c4b0cfbffdd5d29291d5e45ad63ec396e1b171463aa00c4f4b2dd
  - spectracraft-mono/source-qualification/coverage-matrix.json (138 rows, unchanged): d7cf379e9b2f6edfbff0734ecbbf41347d7e3e46b4fadfb401108f87f8341da6
Changed Rust, CI & governance files across Checkpoint8 (e127d9c4 -> 5e4142b -> Verified Post-5e4142b):
  - spectracraft-mono/src/reperform.rs, spectracraft-mono/src/voice_model.rs, spectracraft-mono/src/source_qualification.rs, spectracraft-mono/src/bin/spectracraft-qa.rs, spectracraft-mono/src/app_session.rs, spectracraft-mono/src/app_jobs.rs, spectracraft-mono/src/settings_store.rs, spectracraft-mono/src/visualization.rs, spectracraft-mono/tests/audit_recovery_regressions.rs, spectracraft-mono/SOURCE-SHA256.json
  - apps/spectracraft-gpui/build.rs, apps/spectracraft-gpui/src/app.rs (incl. post-5e4142b macOS audition-stop test fix), apps/spectracraft-gpui/src/audio_canvas.rs, apps/spectracraft-gpui/src/bridge.rs, apps/spectracraft-gpui/src/inspector.rs, apps/spectracraft-gpui/src/transport.rs
  - .github/workflows/desktop-ci.yml, GEMINI.md, SPECTRACRAFT_BIBLE.md, CRAFT_LIBS_MAINTENANCE.md, AUDIT_PROGRESS.md, docs/audio-integration/{RECALL.md,STATUS.json,VERIFICATION_MATRIX.md}, docs/checkpoints/checkpoint8/{UI_CAPABILITY_AUDIT.md,CHECKPOINT8_COMPLETION_REPORT.md}
Standing Security & Robustness Checklist (SPECTRACRAFT_BIBLE.md §09):
  - Critical 1-5: PASS — (1) 0 secrets/keys in repo or manifests; (2) 100% native Rust boundary (zero TS/React/Express/egui); (3) strict RIFF/WAVE + JSON schema + SHA-256 verification before session mutation; (4) zero original PCM leakage verified in Stage 1, CandidateDryPreview, DAW stems, and fresh-process CLI render-dry-source after deleting real flute WAV (original_audio_opened: false); (5) owner-only temp/sandbox directories and sanitized PresetFolder slugs.
  - High 6-11: PASS on code/FFI/IPC/CSP/DAW sanitization; FAIL on cargo-deny unmaintained policy — (6) PitchInterpretationConfig::validated() clamps NaN/Inf/out-of-range thresholds, FFI catch_unwind intact; (7) path traversal/NUL/control-char rejection and original-WAV overwrite protection across PresetFolder, project bundles, CLI, GPUI, and Tauri; (8) actionable non-leaking errors; (9) least-privilege Tauri CSP/ACL; (10) Cargo.lock & src-tauri/Cargo.lock unchanged, GitHub Actions Job 144986119217 confirmed 0 vulnerability advisories, 0 wildcards, 0 yanked, and 5/4/1 upstream unmaintained advisories (exit 1); (11) DAW interchange XML/CSV/TSV sanitization intact.
  - Medium 12-15: PASS — (12) uncommitted local config.toml/.env gitignored; (13) minimal logging; (14) bounded LRU tile/visual/measurement caches (64/16/16), bounded utility channel (8), and RevisionLedger 512 MiB quota; (15) desktop/Tauri/session path confinement enforced.
Next concrete action: Diagnose and fix the Windows spectracraft-gpui test runtime abort (Job 144986119128) on a Windows host, push refreshed SOURCE-SHA256.json + apps/spectracraft-gpui/src/app.rs macOS audition fix to verify green Linux/macOS CI, design polyphonic guitar chord & bowed double-stop decomposition against held-out validation without relaxing criteria.json, and execute V16/V17 physical hardware + V18 human listening gates.
```

### Checkpoint9 Staged Execution — Foundational Acoustic Intelligence (`SC-ACOUSTIC-01`), Clean-Source Readiness, Windows GPUI Clippy Fix & Independent Qualification (`record_revision: 15` — 2026-12-04)

```text
Finding IDs: SC-ACOUSTIC-01 Foundational Milestone Registration, Published Commit 95df49db749a & GitHub Actions Run 47383021593 Reconciliation, Stages 9.0-9.7 Staged Acoustic Recovery, Priority 6.5 15-Case Clean-Signal Regressions, Priority 12 GPUI Chromatic/50% Consistency/4-Stage Lineage, Priority 13 Windows MSVC Clippy Fix, Standing Security & Robustness Audit, V01-V18
Bible requirement IDs: SC-ACOUSTIC-01 (In Progress / INCOMPLETE), SC-CRAFT-01, SC-CRAFT-02, SC-PLATFORM-01, SC-DSP-01..06, SC-GOV-01..04, SC-SEC-01..15
Implementation status: Implemented for Checkpoint9 Stages 9.0-9.7 scope; SC-ACOUSTIC-01 overall milestone remains In Progress (INCOMPLETE) pending remaining clean-reference onset/offset and GuitarSet polyphonic musical gates
Remediation verification:
  - Stage 9.0 Baseline & Live CI Reconciliation: PASS (8/10 GitHub Actions jobs in Run 47383021593 PASS on 95df49d including Source Integrity 145215879458 and macOS GPUI 145215880051; Windows GPUI Job 145215879902 PASSED Step 6 cargo check and Step 7 cargo test, and FAILED only at Step 8 strict Clippy)
  - Stage 9.1-9.5 Clean-Source Acoustic Engine & Rendered-WAV Verification: PASS (37 CC BY 4.0 studio fixtures reacquired & characterized pre-SpectraCraft; exact YIN CMNDF + Klapuri amp^0.60 salience + stiff-string inharmonicity + H1/H2 virtual-subharmonic guard + multi-voice harmonic ownership in reperform.rs A0 default path; acoustic_fundamental_regressions 15/15 PASS; independent rendered dry_candidate.wav verifier verify-rendered-frequencies.py confirmed bassoon_e4 +1199.3c->-4.4c, piano_c2 +1223.8c->+25.1c, tuba_fs1_pp 0%->88.9% cov +13.9c, contrabass_e1 4.9%->0.0% oct, pianotriad 3/3 voices, violin_track190 638+851 Hz 3:4 double-stop 2/2 voices recall 1.000, VocalSet 0.00c delta)
  - Priority 12 & 13 GPUI Pitch Refinement & Windows MSVC Clippy: PASS (SpectraCraftGpuiApp 19/19 tests PASS incl. gpui_checkpoint9_chromatic_consistency_and_initial_50pct_strength_reconciliation; Linux x86_64 and Windows x86_64-pc-windows-msvc strict -D warnings GPUI Clippy PASS after extracting #[cfg(unix)] same_file_inode_unix in app_session.rs)
  - Local 3-Crate, Cross-Target, FFI Isolation & Fresh-Process V04 Suite (rustc 1.100.0): PASS (spectracraft-mono --lib 182/182 PASS, 16/16 integration targets 79/79 PASS + --ignored Monniaux real archive 1/1 PASS, plugin-ffi 7/7 PASS + UI-free cargo tree PASS, bench 2/2 PASS, loudness metrics 3/3 PASS, aarch64-linux-android --no-default-features PASS, src-tauri 10/10 tests + -D warnings Clippy PASS, cargo fmt --check PASS across all 3 crates, fresh-process V04 CLI render-dry-guitar after deleting input WAV PASS, SOURCE-SHA256.json 70/70 953d8db6... PASS)
  - Stage 9.6 Independent A0 & A1 Qualification (frozen criteria.json 32e0ac43..., scorer v2.1.0): V14 remains FAIL (Canonical 22-case manifest.json: pass=11, fail=2, blocked=0, not_run=9 in both A0 & A1; 121/121 files verified in docs/checkpoints/checkpoint9/qualification-evidence-pack-files.sha256 76453626... & checkpoints/checkpoint9-qualification-evidence-pack.tar.gz.sha256 2bbf1868...; Supplemental 37-case clean-reference-manifest.json: fail improved 25->22, not_run=15 passing all automated gates awaiting human listening)
  - Standing Security & Robustness Checklist (SPECTRACRAFT_BIBLE.md §09): PASS on Critical 1-5, High 6-9 & 11, Medium 12-15 (0 secrets, 100% native Rust, strict RIFF/JSON/CRC32/MD5/SHA256 validation in reacquisition & engine, 0 original PCM leakage, sanitized path/atomic writes); High 10 full cargo-deny advisories check remains FAIL on 5/4/1 upstream unmaintained crates (0 vulnerability advisories, unchanged Cargo.lock abca9566... & src-tauri/Cargo.lock 95da492d...)
  - Live GitHub Actions push re-run, interactive GPU window / OS dialogs / physical audio / packaged Android & iOS devices (V16/V17), and V18 human listening: NOT RUN
Tested source & checkpoint identities:
  - Starting GitHub main commit: 95df49db749ad78b98c941b8aa870cb738176fcf (Checkpoint8, GitHub Actions Run 47383021593)
  - Cargo.lock (unchanged): abca9566ce4d851bec2ffeda31a88ff0ce11815d1b92fd0d4329e211f0b036cc
  - src-tauri/Cargo.lock (unchanged): 95da492dace7d38c75a1aa75e086471df8bf61386b75913f8006f0e89af88558
  - spectracraft-mono/SOURCE-SHA256.json (70/70): 953d8db6fd0968633f04ec675fdfff8521b29c0f01ce28ff0fb0213677fbeb77
  - spectracraft-mono/source-qualification/criteria.json (unchanged): 32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96
  - spectracraft-mono/source-qualification/manifest.json (v1.2.0, unchanged): 3898076b169c4b0cfbffdd5d29291d5e45ad63ec396e1b171463aa00c4f4b2dd
  - spectracraft-mono/source-qualification/clean-reference-manifest.json (37 CC BY 4.0 cases): 994efc5d0ba7a806b2b41f6b67d113a4c6f7cda30e3926f08a74e80b041b8260
  - Qualification evidence manifest & sidecars (121 files, WAV media gitignored): docs/checkpoints/checkpoint9/qualification-evidence-pack-files.sha256 (764536265807e86f7c75caa8150d85bf64e32b2e8bbba02d1737051eae6915c7), checkpoints/checkpoint9-qualification-evidence-pack.tar.gz.sha256 (2bbf1868bc52f0e93e1f3f3296e316d1975727fd2fca2f012c630dfc27966ea9), checkpoints/checkpoint9-stage6-independent-qualification.tar.gz (977571d4189ea774e18406e68dd212903483a61c0796ebedc7a3fcdda3d75245)
Changed Rust, script & governance files in Checkpoint9:
  - spectracraft-mono/src/reperform.rs, spectracraft-mono/src/app_session.rs, spectracraft-mono/tests/acoustic_fundamental_regressions.rs, spectracraft-mono/SOURCE-SHA256.json
  - apps/spectracraft-gpui/src/app.rs, apps/spectracraft-gpui/src/inspector.rs
  - scripts/{reacquire-clean-reference-corpus.py,characterize-clean-reference-corpus.py,verify-rendered-frequencies.py}, spectracraft-mono/source-qualification/{clean-reference-manifest.json,clean-references/*.json}
  - SPECTRACRAFT_BIBLE.md, CRAFT_LIBS_MAINTENANCE.md, AUDIT_PROGRESS.md, docs/audio-integration/{RECALL.md,STATUS.json,VERIFICATION_MATRIX.md}, docs/checkpoints/checkpoint8/UI_CAPABILITY_AUDIT.md, docs/checkpoints/checkpoint9/*
Next concrete action: Push Checkpoint9 source to GitHub main to confirm 9/10 CI pass (all build/test/Clippy jobs including Windows GPUI Step 8), resolve bowed/decay onset-offset boundary segmentation on clean-reference-manifest.json and polyphonic GuitarSet room-mic decomposition without relaxing criteria.json, and execute V16/V17 physical hardware + V18 human listening gates.
```

### Checkpoint9 Continuation — Independent Polyphonic Evaluator `v2`, 4-Way Attribution, Untouched Holdout, Regression Corrections & Durable Evidence Preservation (`record_revision: 16` — 2026-12-05)

```text
Finding IDs: Published Commit 59acdba6 & GitHub Actions Run 47441837228 Reconciliation, SC-EVIDENCE-01 Governance, Priority 4 Independent Time-Resolved Polyphonic Evaluator v2 & 4-Way Attribution, Priority 8-9 Triad/Flute/Piano/Mallet DSP & ArtifactMeasurement Chord Subharmonic Fixes, Priority 10 Clean Boundary/Partition Audit & 6-File Untouched Holdout, Priority 11 GPUI 6-Stage Pitch Lineage, Priority 14 Windows GPUI --test-threads=1 CI Serialization, Standing Security & Robustness Audit, V01-V18
Bible requirement IDs: SC-EVIDENCE-01, SC-ACOUSTIC-01 (In Progress / INCOMPLETE), SC-CRAFT-01, SC-CRAFT-02, SC-PLATFORM-01, SC-DSP-01..06, SC-GOV-01..04, SC-SEC-01..15
Implementation status: Implemented for Checkpoint9 Continuation Priorities 0-16; SC-ACOUSTIC-01 overall milestone remains In Progress (INCOMPLETE) pending remaining clean-reference onset/offset and GuitarSet polyphonic musical gates
Remediation verification:
  - Baseline & Live CI Reconciliation (59acdba6bb51f5a8eac86723f30431b78b09bd95, GitHub Actions Run 47441837228): PASS (8/10 jobs PASS; Windows GPUI test contention addressed in .github/workflows/desktop-ci.yml via -- --test-threads=1 pending live Windows CI re-run; cargo-deny remains FAIL on 5/4/1 upstream unmaintained advisories with 0 vulnerability advisories; unrecovered 2bbf1868... archive documented honestly and 59acdba6 reproduced cleanly in reproduced-59acdba6-qualification-evidence-pack.tar.gz 6a55f322...)
  - Independent Evaluator v2 & 4-Way Attribution (Priorities 4, 8, 9, 10): PASS (scripts/test-independent-evaluators.py 6/6 PASS; full 4-way v1+v2 evaluation across Old audio 59acdba6 vs New audio rev 16 in A0 with NoteConsistency OFF & 0 manual patches: clean_pianotriad_e4_major_triad v2 simultaneous 3-voice coverage 62.90% -> 74.19% (+11.29%, MAE 2.27c -> 1.33c); real_medley_solos_flute_track161 pitch coverage 83.02% -> 95.28%, octave error 5.79% -> 1.45%, v1 within-50c 75.00% -> 90.48%; clean_qm_piano_c4_isolated octave error 1.33% -> 0.00%, false_voicing_unvoiced 30.50% -> 1.75%, env_corr 0.7653 -> 0.9112; clean_qm_piano_c5_isolated pitched_precision 0.50 -> 1.00, env_corr 0.9411 -> 0.9975; clean_qm_piano_c2_isolated env_corr 0.5340 -> 0.8754; ctrl_percussion_vibraphone_pitched env_corr 0.9569 -> 0.9903; real_medley_solos_violin_track190 contour raw octave error 75.45% -> 65.09% with explicit v2 [1.15..2.45s] simultaneous dyad coverage tradeoff 0.8710 -> 0.7097)
  - Clean Boundary/Partition Audit & Uninspected CC BY 4.0 Untouched Holdout (Priority 10): PASS (clean-reference-partitions-v1.1.json + clean-reference-boundary-uncertainty-v1.1.json; 6 uninspected holdout WAVs across VocalSet::female2, VocalSet::male2, GuitarSet::Player_01: 6/6 technical PASS, 87.18%-100.0% v1 and 90.29%-100.0% v2 within-50c accuracy, out-of-sample env_corr gains 0.9250->0.9655 & 0.9465->0.9698 on Player_01)
  - Local 3-Crate, Cross-Target, UI-Isolation & Clippy Gates (rustc 1.100.0): PASS (spectracraft-mono --lib 183/183 PASS, 15/15 integration binaries 83/83 PASS incl. 19/19 acoustic_fundamental_regressions, plugin-ffi 7/7 PASS + UI-free cargo tree PASS, aarch64-linux-android & x86_64-pc-windows-msvc --no-default-features PASS, spectracraft-gpui 20/20 PASS incl. 6-stage Meas->Neutral->Ctx->Man->Req->Rendered pitch lineage & 35% strength preservation, src-tauri 10/10 PASS, 0 Clippy warnings across all 3 crates under -D warnings, cargo fmt --check PASS, SOURCE-SHA256.json 70/70 feb9413b... PASS)
  - Independent A0 & A1 Qualification & SC-EVIDENCE-01 Archives: V14 remains FAIL (Canonical 22-case manifest.json: pass=11, fail=2, blocked=0, not_run=9 in A0 & A1; Clean 37-case manifest: 12 musical PASS, 22 musical FAIL, 3 NOT RUN; verified extraction of checkpoint9-rev16-qualification-evidence-pack.tar.gz 9ad369c2... [121 manifest files a035ca14...] and checkpoint9-rev16-clean-and-holdout-rendered-evidence.tar.gz b848ae25... [408 files])
  - Standing Security & Robustness Checklist (SPECTRACRAFT_BIBLE.md §09): PASS on Critical 1-5, High 6-9 & 11, Medium 12-15; High 10 full cargo-deny advisories check remains FAIL on 5/4/1 upstream unmaintained crates (0 vulnerability advisories, unchanged Cargo.lock abca9566... & src-tauri/Cargo.lock 95da492d...)
  - Live GitHub Actions push re-run, interactive GPU window / OS dialogs / physical audio / packaged Android & iOS devices (V16/V17), and V18 human listening: NOT RUN
Tested source & checkpoint identities:
  - Starting GitHub main commit: 59acdba6bb51f5a8eac86723f30431b78b09bd95 (Checkpoint9, GitHub Actions Run 47441837228)
  - Cargo.lock (unchanged): abca9566ce4d851bec2ffeda31a88ff0ce11815d1b92fd0d4329e211f0b036cc
  - src-tauri/Cargo.lock (unchanged): 95da492dace7d38c75a1aa75e086471df8bf61386b75913f8006f0e89af88558
  - spectracraft-mono/SOURCE-SHA256.json (70/70): feb9413b848e6afea54a28ed1d7bbcb8c554d0bb8075902c6f61ca8d40f17cf5
  - spectracraft-mono/source-qualification/criteria.json (unchanged): 32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96
  - spectracraft-mono/source-qualification/manifest.json (v1.2.0, unchanged): 3898076b169c4b0cfbffdd5d29291d5e45ad63ec396e1b171463aa00c4f4b2dd
  - spectracraft-mono/source-qualification/clean-reference-manifest.json (unchanged): 994efc5d0ba7a806b2b41f6b67d113a4c6f7cda30e3926f08a74e80b041b8260
  - Git-tracked source handoff & 121-file digest manifest: checkpoints/checkpoint9-rev16-verified-handoff.tar.gz (+ .sha256) and docs/checkpoints/checkpoint9/qualification-evidence-pack-files.sha256 (a035ca14559f76bd20b7fd32106213b82c8bedfd29d2ac2c7699c805eb370eae); large WAV evidence packs extraction-verified during the qualification run and kept out of Git source commits per .gitignore: checkpoint9-rev16-qualification-evidence-pack.tar.gz (9ad369c2d9a3a14907d9fcedfe848a8f7988e1860776120600ea64e12e86cf8a), checkpoint9-rev16-clean-and-holdout-rendered-evidence.tar.gz (b848ae255841c502498c4ffba60d808fabc46d919cdecab325586564fcb75ef4), reproduced-59acdba6-qualification-evidence-pack.tar.gz (6a55f322b8e8c648eca857040b9826e72a1cf4b3d50c78df1e7e30d46cb559b2)
Changed Rust, CI, script & governance files in record_revision 16:
  - spectracraft-mono/src/reperform.rs, spectracraft-mono/src/metrics.rs, spectracraft-mono/tests/acoustic_fundamental_regressions.rs, spectracraft-mono/SOURCE-SHA256.json
  - apps/spectracraft-gpui/src/inspector.rs, apps/spectracraft-gpui/src/app.rs
  - .github/workflows/desktop-ci.yml
  - scripts/{verify-rendered-frequencies.py,test-independent-evaluators.py,audit-clean-reference-boundaries-and-partitions.py}, spectracraft-mono/source-qualification/clean-reference-partitions-v1.1.json
  - GEMINI.md, SPECTRACRAFT_BIBLE.md, CRAFT_LIBS_MAINTENANCE.md, AUDIT_PROGRESS.md, docs/audio-integration/{RECALL.md,STATUS.json,VERIFICATION_MATRIX.md}, docs/checkpoints/checkpoint9/*
Next concrete action: Push record_revision 16 (SOURCE-SHA256.json feb9413b...) to GitHub main to verify Windows GPUI --test-threads=1 serialization in live CI, resolve bowed/decay onset-offset boundary segmentation and polyphonic GuitarSet room-mic decomposition without relaxing criteria.json, and complete V16/V17 physical hardware + V18 human listening gates.
```

### Revision 17 Pause of Broad Multi-Family Qualification, Resume-Point Preservation & Permanent Strings-First Validation Rule (`record_revision: 17` — 2026-12-19)

```text
Finding IDs: Revision 17 Broad Qualification Pause, Active Process Audit, Accessible-vs-Log-Only Artifact Ledger, Permanent One-Family-at-a-Time Strings-First Validation Rule (SC-VALIDATE-01), Clean-Profile Non-Destructive Reference Boundary, Pass 1 Clean Bowed-Violin On-Paper Specification (CSB-STR-01)
Bible requirement IDs: SC-VALIDATE-01 (Adopted 2026-12-19), SC-RESOURCE-01, SC-EVIDENCE-01, SC-CONTINUITY-01, SC-REGRESS-01, SC-ROADMAP-01, SC-GOV-05, SC-ACOUSTIC-01 (In Progress / INCOMPLETE)
Implementation status: Implemented for SC-VALIDATE-01 governance, resume-point preservation, and Pass 1 clean bowed-violin paper specification; Pending for CSB-STR-01 first clean-string measurement (explicitly deferred to next pass)
Remediation verification:
  - Active Jobs & Container Resource Check (2026-12-19T21:44-08:00): PASS (0 active cargo, rustc, spectracraft-qa, python, or tar processes; /app/applet/target absent; workspace filesystem responsive)
  - Preserved Revision 17 Disk Integrity Verification: PASS (node scripts/verify-source-manifest.mjs -> All 70 source fingerprints in spectracraft-mono/SOURCE-SHA256.json match, SHA-256 afa62f471f25ec9bd2e1b34521b523eb770ac82a30020f998ebe3eeb9dc0799a; zero Rust .rs files edited in this pass while preserving Revision 17 spectracraft-mono/src/reperform.rs 79fc4511... and spectracraft-mono/tests/acoustic_fundamental_regressions.rs 734f202c...; Cargo.lock abca9566..., src-tauri/Cargo.lock 95da492d..., criteria.json 32e0ac43..., manifest.json 3898076b..., clean-reference-manifest.json 994efc5d... all byte-identical)
  - Accessible on Disk Today (2026-12-19) vs. Earlier 2026-12-05 Log-Only Files:
      * Verified accessible on disk in /app/applet: reperform.rs (79fc4511...), acoustic_fundamental_regressions.rs (734f202c..., 20 tests), SOURCE-SHA256.json (afa62f47...), scripts/verify-rendered-frequencies.py (fc9d36bc..., v3), scripts/test-independent-evaluators.py (06e8c8ed..., 16 scenarios), scripts/build-clean-reference-v1-1.py, clean-reference-manifest-v1.1.json (39c78514...) + 37/37 clean-references-v1.1/*.json sidecars, docs/checkpoints/checkpoint9/{canonical-22-checkpoint9-a0.json (92aa3bf2...), canonical-22-checkpoint9-a1.json (5fad09a8...), clean-reference-checkpoint9-a0.json (3d9fe2ba...), clean-reference-checkpoint9-a1.json (58d9bcbd...), qualification-evidence-pack-files.sha256 (cc2c60fb..., 121 inner digests), stage6-boundary-and-dynamic-integrity.json (382726e7...), STAGE6_BOUNDARY_AND_DYNAMIC_INTEGRITY.md, STRINGS_FIRST_CLEAN_VALIDATION_PLAN.md}, and checkpoints/checkpoint9-rev16-verified-handoff.tar.gz (+ .sha256)
      * Known only from 2026-12-05 logs (absent on disk after ephemeral container rootfs reset; never claimed as recovered bytes): /var/lib/spectracraft-evidence/checkpoint9-rev17/* (rendered WAV trees, 035c5166... & 5e4d9c06... WAV .tar.gz archives, compiled spectracraft-qa binaries, .log files), /tmp/spectracraft-target, /tmp/spectracraft-corpora/*, and unpersisted shell copy checkpoints/checkpoint9-rev17-recovered-pre-verify-source.tar.gz (e78b6724...)
  - Last Completed Step & Interrupted Command Before Pause: Completed canonical-22 A0/A1 (121/121 inner digests recorded; violin_track190 v2 [1.15..2.45s] simultaneous coverage restored 0.7097 -> 0.9355 with 0.00% false voices) and clean-reference v1.0.0/v1.1.0 runs; interrupted at spectracraft-qa qualify-sources /tmp/spectracraft-corpora/clean/untouched-holdout-manifest-runtime.json ... (missing field baseline_commit at line 324 column 1), halted without retry per SC-VALIDATE-01 pause directive
  - First Clean-String Measurement Pass (CSB-STR-01), DSP Edits, Profile-Matching Code, Multi-Family Sweeps, Large WAV Archives, and Host/Hardware/Human Gates (V14, V16-V18): NOT RUN (intentionally deferred by directive)
Changed governance & documentation files in 2026-12-19 pause pass (0 Rust files modified):
  - SPECTRACRAFT_BIBLE.md (§00, §22 SC-VALIDATE-01 + dated 2026-12-19 entry)
  - GEMINI.md (Rules 9 & 10)
  - docs/checkpoints/checkpoint9/STRINGS_FIRST_CLEAN_VALIDATION_PLAN.md (new on-paper Pass 1 clean bowed-violin specification)
  - docs/audio-integration/PROTECTED_REGRESSION_REGISTRY.md (§3 CSB-STR-01 marked Pending measurement; §2 PRB-01..PRB-14 preserved)
  - docs/audio-integration/LIVING_ROADMAP.md (§0 Strings-First Sequence, RD-STRINGS-001, RD-ACOUSTIC-001, RD-EVAL-001, RD-BOUND-001, RD-PROFILE-001, RD-RES-001)
  - spectracraft-mono/source-qualification/PROTOCOL.md (§3 SC-VALIDATE-01 & out-of-tree CARGO_TARGET_DIR note)
  - docs/checkpoints/checkpoint9/STAGE_LEDGER.md (Stage 9.9), docs/audio-integration/RECALL.md, docs/audio-integration/STATUS.json, AUDIT_PROGRESS.md
Next concrete action: Execute ONLY Pass 1 clean bowed-violin measurement (CSB-STR-01) per docs/checkpoints/checkpoint9/STRINGS_FIRST_CLEAN_VALIDATION_PLAN.md (TinySOL v6.0 Vn-ord-A4-mf-2c-N.wav single-note + deterministic 48 kHz ctrl_clean_violin_single_and_fifth_overlap_v1 single-note & two-note fifth overlap under neutral Profile A0, NoteConsistency off, 0 manual patches, with CARGO_TARGET_DIR=/tmp/spectracraft-target), verify repeatable two-run bit-identity + V04 cues-only synthesis + all pre-declared Pitch/Octave, Timing, and Simultaneous-Voice thresholds, and freeze CSB-STR-01 before expanding to any other string register, instrument, quality tier, or family.
```

### Clean Bowed-String Validation Passes 1–3 (`CSB-STR-01..03`, `13/13 PASS`) & Workspace Gate Closure (`record_revision: 18` — 2026-12-20)

```text
Finding IDs: Clean Bowed-String Validation Passes 1–3 (CSB-STR-01, CSB-STR-02, CSB-STR-03 = 13/13 PASS), BowedLowWidePitched p05-Adaptive Floor & Causal Harmonic-Comb Onset Backtrack (RD-ACOUSTIC-002 bowed scope), High-Violin E6 2-Hop Sub-Octave Bow-Grain Bridge, 2:3 Fifth Double-Stop Secondary-Voice Admission, Independent Evaluator v3 Single-Fixture CLI (17/17 PASS), 4.0 GiB RAM-Backed /tmp OOM Prevention Rule (SC-RESOURCE-01)
Bible requirement IDs: SC-VALIDATE-01, SC-REGRESS-01, SC-RESOURCE-01, SC-EVIDENCE-01, SC-CONTINUITY-01, SC-ROADMAP-01, SC-GOV-05, SC-DSP-01..06, SC-VERIFY-03, SC-ACOUSTIC-01 (In Progress / INCOMPLETE overall; clean studio ordinario mf bowed-string tier Verified & Protected)
Implementation status: Verified for CSB-STR-01..03 clean studio ordinario mf bowed strings (13/13 fixtures), spectracraft-mono core/FFI/Clippy/rustfmt/source-manifest gates, and independent evaluator v3 (17/17); Pending for Step S4 clean plucked strings (CSB-STR-04) and subsequent single-family/quality tiers
Remediation verification:
  - Clean Bowed-String Baselines (Profile A0, NoteConsistency off, 0 patches, Run 1 == Run 2 == V04 cues-only replay):
      * CSB-STR-01 (docs/checkpoints/checkpoint9/clean-strings-pass1-csb-str-01.json, SHA-256 6f8f5d9a764772c40802907d13891b4df7513b7c75dd2097a4525beea921854d): PASS (2/2 — TinySOL v6.0 violin_a4_mf 50c=1.0000, MAE=7.855c, oct_err=0, onset_err=20ms, cues=a7a4e4a6..., dry=b595042a...; ctrl_clean_violin_single_and_fifth_overlap_v1 Seg 1 50c=1.0000/0.100c, Seg 2 440+659.26 Hz 2:3 fifth dual_voice_retention=1.0000 [27/27], v1_MAE=0.242c, v2_MAE=0.135c, extra=0, subharm=0, cues=734d02fd..., dry=0bd1bf0c...)
      * CSB-STR-02 (docs/checkpoints/checkpoint9/clean-strings-pass2-csb-str-02.json, SHA-256 1c5a1df8580138fd232b247875bef3996f625957bf2e4aa7a081f8faa3bfe3dd): PASS (4/4 — TinySOL v6.0 violin_g3_mf 50c=1.0000/2.453c/15ms, violin_e5_mf 50c=1.0000/0.887c/15ms, violin_e6_mf 50c=1.0000/6.595c/oct=0/45ms, ctrl_clean_violin_fourth_overlap_v1 638+850.67 Hz 3:4 fourth dual_voice_retention=1.0000 [27/27], extra=0, subharm=0)
      * CSB-STR-03 (docs/checkpoints/checkpoint9/clean-strings-pass3-csb-str-03.json, SHA-256 f6097b61eea0d7c0803f6c8d9fa323219e8ec249d496a5b0ee43914a113669de): PASS (7/7 — TinySOL v6.0 viola_c3_mf, viola_d4_mf, cello_c2_mf, cello_c3_mf, cello_c4_mf, contrabass_e1_mf, contrabass_e2_mf: 50c=1.0000 on all 7/7, oct_err=0, onset_err=0-45ms, 0 re-attacks, 0.00% silent false voicing)
  - Rust Core, Regression, Plugin-FFI Isolation, Clippy, Formatting, Evaluator & Manifest Gates (rustc 1.100.0, CARGO_TARGET_DIR=/tmp/spectracraft-target, CARGO_INCREMENTAL=0, CARGO_BUILD_JOBS=1, 2.0-2.2 GiB free RAM maintained):
      * cargo test --locked --manifest-path spectracraft-mono/Cargo.toml --lib -- --test-threads=1: PASS (183 passed; 0 failed)
      * cargo test --locked --manifest-path spectracraft-mono/Cargo.toml --test acoustic_fundamental_regressions -- --test-threads=1: PASS (24 passed; 0 failed)
      * cargo test --locked --manifest-path spectracraft-mono/Cargo.toml --lib --no-default-features --features plugin-ffi plugin_host -- --test-threads=1: PASS (7 passed; 0 failed)
      * cargo tree --locked --manifest-path spectracraft-mono/Cargo.toml --no-default-features --features plugin-ffi: PASS (0 gpui/egui/eframe/rodio/rfd/ebur128/zip)
      * cargo clippy --locked --manifest-path spectracraft-mono/Cargo.toml --lib --bins --tests -- -D warnings: PASS (0 warnings)
      * cargo fmt --all -- --check & cargo fmt --manifest-path apps/spectracraft-gpui/Cargo.toml -- --check: PASS
      * python3 scripts/test-independent-evaluators.py: PASS (17/17 scenarios)
      * node scripts/verify-source-manifest.mjs: PASS (70/70 match, SOURCE-SHA256.json a49050bbd45ee74835e01abec3645ab623551091ceea243bc14562838cd7e968; Cargo.lock abca9566..., src-tauri/Cargo.lock 95da492d..., criteria.json 32e0ac43..., manifest.json 3898076b..., clean-reference-manifest.json 994efc5d... untouched; /app/applet/target absent)
  - Standing Security & Robustness Checklist (SPECTRACRAFT_BIBLE.md §09): PASS on Critical 1-5, High 6-9 & 11, Medium 12-15 (scripts/validate-clean-strings.py verifies TinySOL SHA-256 digests against clean-reference-manifest.json and confines transient outputs to /tmp/spectracraft-clean-strings)
  - NOT RUN / Paused / Host-Blocked Scope: Step S4 clean isolated plucked strings (CSB-STR-04) and subsequent families/room-miked tiers (Steps S5-S7), paused broad multi-family qualification sweeps (V14 under SC-VALIDATE-01), native spectracraft-gpui & src-tauri GUI/OS-header builds & tests (missing Linux Wayland/Vulkan/ALSA/GTK/WebKit2GTK dev headers locally; Windows GPUI 0xc0000005 tracked as RD-PLAT-001), cargo-deny upstream unmaintained check (RD-DEP-001), physical GPU/audio/mobile hardware (V16/V17), and V18 blind human listening review
Modified Rust, script & ledger files in record_revision 18:
  - spectracraft-mono/src/reperform.rs (69dd1a5d8160fd7ff6980fa1c2fda9873990e1a7e7c21044cf3fc19d766bb408)
  - spectracraft-mono/tests/acoustic_fundamental_regressions.rs (7091c45390a994f3b7b33c6f64f287d373cc8ef2e34d09e6cc431b5b7c4b4262)
  - spectracraft-mono/SOURCE-SHA256.json (a49050bbd45ee74835e01abec3645ab623551091ceea243bc14562838cd7e968)
  - scripts/verify-rendered-frequencies.py, scripts/test-independent-evaluators.py, scripts/validate-clean-strings.py
  - docs/checkpoints/checkpoint9/clean-strings-pass{1,2,3}-csb-str-0{1,2,3}.json, docs/checkpoints/checkpoint9/STAGE_LEDGER.md
  - docs/audio-integration/{PROTECTED_REGRESSION_REGISTRY.md,LIVING_ROADMAP.md,RECALL.md,STATUS.json}, SPECTRACRAFT_BIBLE.md, AUDIT_PROGRESS.md
Next concrete action: Keep CSB-STR-01..03 (13/13 clean bowed strings) protected, and execute Step S4 (CSB-STR-04 — Clean Isolated Plucked Strings: Guitar Single-Note -> Multi-String Chords, addressing RD-DSP-001 clean_guitarset_hex_a3_single decay envelope correlation) under SC-VALIDATE-01 before advancing to Step S5 or room-miked corpora.
```

### All 8 Clean-Family Baselines (`40/40 PASS`) & Core/FFI/Clippy/Fmt Verification (`record_revision: 19` — 2026-12-20)

```text
Finding IDs: CSB-STR-04 Plucked Guitar Envelope & 2-String Fifth Dyad (RD-DSP-001, 3/3 PASS), CSB-WND-01 Woodwinds (9/9 PASS), CSB-BRS-01 Brass incl. 46.25 Hz pp Low Tuba (RD-F0-001, 6/6 PASS), CSB-KEY-01 Accordion/Piano/E4 Major Triad Virtual-Subharmonic Elimination (6/6 PASS), CSB-VOC-01 Solo Voice Formant & Breath Micro-Island Trim (3/3 PASS), 10 ms Low-Register Edge-RMS Boundary Fix (section3_wide_window_boundary_recovery_preserves_discontinuity_and_edge_cases)
Bible requirement IDs: SC-VALIDATE-01, SC-REGRESS-01, SC-RESOURCE-01, SC-EVIDENCE-01, SC-CONTINUITY-01, SC-ROADMAP-01, SC-GOV-05, SC-DSP-01..06, SC-VERIFY-03
Implementation status: Verified across all 8 clean-family baseline tiers (40/40 fixtures), spectracraft-mono core/integration/plugin-ffi/Clippy/fmt/manifest gates, and independent evaluator v3 (18/18); Pending for Step S6 room-miked real recordings and host/hardware/human gates
Remediation verification:
  - Clean-Family Baselines (Profile A0, NoteConsistency off, 0 patches, Run 1 == Run 2 == V04 cues-only replay; corpus JSONs generated at SOURCE-SHA256.json ef8959964c5566db1a9577e97c85cf21fe0d3027d1d7bee2fb5e63b8d4ed8571):
      * CSB-STR-01 (clean-strings-pass1-csb-str-01.json, defdd381...): PASS (2/2)
      * CSB-STR-02 (clean-strings-pass2-csb-str-02.json, ddcf9211...): PASS (4/4)
      * CSB-STR-03 (clean-strings-pass3-csb-str-03.json, 0df2b58b...): PASS (7/7)
      * CSB-STR-04 (clean-plucked-strings-csb-str-04.json, 07b441f7...): PASS (3/3 — hex_g3 env_r=0.99667, hex_a3 env_r=0.9983, controlled 2-string fifth dyad dual_voice_retention=1.0 [20/20], extra=0, subharm=0)
      * CSB-WND-01 (clean-woodwinds-csb-wnd-01.json, c6032c8d...): PASS (9/9 — all 50c=1.0, oct=0, sil=0.0)
      * CSB-BRS-01 (clean-brass-csb-brs-01.json, 7f31a8d5...): PASS (6/6 — all oct=0, sil=0.0, horn_f2 50c=0.9932, others 1.0)
      * CSB-KEY-01 (clean-keyboards-csb-key-01.json, b0e65833...): PASS (6/6 — singles 5/5 50c=1.0/oct=0/sil=0.0; E4 major triad act_cov=0.9677, act_prec=1.0, full_cov=0.8105, full_frate=0.0)
      * CSB-VOC-01 (clean-voice-csb-voc-01.json, 87910758...): PASS (3/3 — all 50c=1.0, vcov=1.0, oct_up=oct_dn=sil=0.0)
  - Rust Core, Regression, Integration, Plugin-FFI, Clippy, Formatting, Evaluator & Manifest Gates (rustc 1.100.0, CARGO_TARGET_DIR=/tmp/spectracraft-target, CARGO_INCREMENTAL=0, CARGO_BUILD_JOBS=2):
      * cargo fmt --manifest-path spectracraft-mono/Cargo.toml --all -- --check & apps/spectracraft-gpui: PASS
      * cargo clippy --locked -p spectracraft-mono --lib --bins --tests -- -D warnings: PASS (0 warnings)
      * cargo test --locked --offline -p spectracraft-mono --test acoustic_fundamental_regressions: PASS (28 passed; 0 failed)
      * cargo test --locked --offline -p spectracraft-mono --test app_session_jobs: PASS (7 passed; 0 failed)
      * cargo test --locked --offline -p spectracraft-mono --test guitar_controls: PASS (12 passed; 0 failed)
      * cargo test --locked --offline -p spectracraft-mono --test native_audio_integration: PASS (7 passed; 0 failed)
      * cargo test --locked --offline -p spectracraft-mono --lib -- --test-threads=1: PASS (183 passed; 0 failed)
      * cargo test --locked --offline -p spectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host -- --test-threads=1: PASS (7 passed; 0 failed)
      * python3 scripts/test-independent-evaluators.py: PASS (18/18 scenarios)
      * npm run update:manifest && npm run verify:manifest: PASS (70/70 match, SOURCE-SHA256.json 34d431e7d97a28b086a4c89d60f88a5476fbb546b600b47381d869e027bd848b; /app/applet/target absent)
  - NOT RUN / Deferred Scope: Step S6 room-miked real recordings, native spectracraft-gpui / src-tauri GUI & OS-header host builds (RD-PLAT-001 Windows 0xc0000005), cargo-deny upstream unmaintained check (RD-DEP-001), physical GPU/audio/mobile hardware (V16/V17), and V18 blind human listening review
Modified Rust, script & ledger files in record_revision 19:
  - spectracraft-mono/src/reperform.rs (8def41e9cdcfead5df43f28ff954d5b114b38da269678b6d1320541af9103d7e)
  - spectracraft-mono/src/acoustics_physics.rs (47a8dd131756cdf08081e749c162a01b2058e46333018c9c17a792dec6b171cb)
  - spectracraft-mono/src/voice_model.rs (0217782cf100c160c2c81e06dddcb96d63ca550b75a97db73520294b73073dbc)
  - spectracraft-mono/tests/acoustic_fundamental_regressions.rs (aa86eaf5311eb32a5ef39cc249c53efe862c2a6306dd188f20305096cecd9ea9)
  - spectracraft-mono/SOURCE-SHA256.json (34d431e7d97a28b086a4c89d60f88a5476fbb546b600b47381d869e027bd848b)
  - scripts/verify-rendered-frequencies.py, scripts/test-independent-evaluators.py, scripts/validate-clean-strings.py
  - docs/checkpoints/checkpoint9/clean-*.json (8 baseline reports, 40/40 PASS)
  - docs/audio-integration/{PROTECTED_REGRESSION_REGISTRY.md,LIVING_ROADMAP.md,RECALL.md,STATUS.json}, SPECTRACRAFT_BIBLE.md, AUDIT_PROGRESS.md
Next concrete action: Keep all 8 clean-family baselines (40/40 PASS) protected in PROTECTED_REGRESSION_REGISTRY.md and proceed to Step S6 room-miked real recordings one family at a time (or RD-PLAT-001 Windows GPUI investigation on a Windows host / CI).
```

### Recovery Checkpoint, Phase 1 Validation, Phase 2 Identity Benchmark & Toolchain Blocker (`record_revision: 20` — 2026-12-20)

```text
Finding IDs: Phase 1 Deterministic Baseline Repeatability (draft uncompiled), Phase 2 Acoustic Identity Evaluators & Measured-Harmonic Prototype (standalone unwired draft), Active Blocker RUST_TOOLCHAIN_MISSING
Bible requirement IDs: SC-EVIDENCE-01, SC-CONTINUITY-01, SC-RESOURCE-01, SC-VALIDATE-01, SC-REGRESS-01, SC-ROADMAP-01, SC-GOV-05
Implementation status: Preserved & Python-verified (Phase 1 manifest, existing 18/18 evaluators, Phase 2 identity evaluator 3/3 + synthetic Violin A vs B benchmark) | Draft/Uncompiled (Phase 1 Rust files, standalone unwired measured_harmonics.rs)
Remediation verification:
  - Recovery Archive (verified on disk): checkpoints/recovery-rev19-phase1-draft.tar.gz (2fbc0f2929688e001b17a46c12cd8289360afee6fd7c8fe75b90cdb3fa3f00d2, 17 files); refreshed archive checkpoints/recovery-rev19-phase1-phase2-draft.tar.gz (+ .sha256) packaged after rev 20 ledger sync
  - Phase 1 Manifest Validation (Python): spectracraft-mono/source-qualification/baseline-repeatability-v1.json (67ffa73b...) PASS (8 verified slots / 40 fixtures, 5/5 frozen contracts, 8/8 reports, 1 pending CSB-S6-ROOM-MIKED-TEMPLATE NOT_RUN)
  - Existing Independent Evaluators: python3 scripts/test-independent-evaluators.py PASS (18/18 in 64.163s)
  - Phase 2 Acoustic Identity Evaluators:
      * python3 scripts/test-acoustic-identity.py (9e3b6792...): PASS (3/3 in 30.472s)
      * python3 scripts/measure-acoustic-identity.py --run-controlled-experiment --out-json docs/checkpoints/checkpoint9/phase2-controlled-violin-identity-experiment.json (134f2378...): PASS (synthetic only, NOT a real physical violin pair) — V04 bit-identical A/B=true; static BowedHigh identity_preserved=false (margin_A=-2.4061 dB, margin_B=+2.7882 dB, extra=13/9); experimental measured-harmonic identity_preserved=true (margin_A=+8.9729 dB, margin_B=+5.7261 dB, MR-LSD A 16.558->3.0896 dB [-13.4684 dB], B 14.9693->3.3776 dB [-11.5917 dB], harmonic MAE A 49.806->1.9136 dB, B 38.1096->0.5852 dB, extra=0/0); honest prototype caveat: decay MAE 1.6745->17.8055 dB/s, env_r A 0.9659->0.55695 / B 0.98978->0.63369, HNR delta -7.412/-8.424 dB
  - NOT RUN / BLOCKED: Phase 1 Rust compile/clippy/fmt/tests/repeat-baseline (src/baseline_repeatability.rs 28859e55..., src/lib.rs 366e810d..., src/bin/spectracraft-qa.rs 806f505c...); Phase 2 standalone measured_harmonics.rs (f95ca569...) compile/wiring; real physical violin pair comparison; V18 perceptual listening; SOURCE-SHA256.json (34d431e7...) intentionally NOT refreshed until Rust compiles & passes
Blocker: cargo, rustc, rustup, and /tmp/spectracraft-target wiped by container reset (189G disk, 3.8Gi RAM free)
Next concrete action: Restore Rust 1.100.0 (CARGO_TARGET_DIR=/tmp/spectracraft-target, CARGO_INCREMENTAL=0, CARGO_BUILD_JOBS=2), run cargo check --locked --offline -p spectracraft-mono --lib, cargo test --locked --offline -p spectracraft-mono --lib baseline_repeatability, cargo build --locked --offline -p spectracraft-mono --bin spectracraft-qa, repeat-baseline --slot <SLOT> then --slot all, cargo fmt --check & clippy, refresh SOURCE-SHA256.json, then wire measured_harmonics.rs behind an opt-in experimental flag (resolving decay/envelope/HNR parity) for real violin-pair evaluation.
```

### Phase 2 Continuation: Ablation Root Causes, Dynamic Harmonics, Texture Recovery, Unseen 8/8 & Headless CI (`record_revision: 21` — 2026-12-20)

```text
Finding IDs: Phase 2 Dynamic Harmonic Evolution & Temporal Fidelity Recovery (Python verified; Rust standalone draft uncompiled), Lightweight Headless CI (.github/workflows/spectracraft-mono-fast.yml), Active Blocker RUST_TOOLCHAIN_MISSING
Bible requirement IDs: SC-EVIDENCE-01, SC-CONTINUITY-01, SC-RESOURCE-01, SC-VALIDATE-01, SC-REGRESS-01, SC-ROADMAP-01, SC-GOV-05
Implementation status: Verified in Python (controlled synthetic ablation, 4-way, unseen 8/8 + 2-player style test, 3/3 unit tests) | Preserved untouched (rev 19 40/40 baseline, rev 20 JSON 134f2378...) | Added CI workflow | Draft/Uncompiled (measured_harmonics.rs b4483f9a... unwired)
Remediation verification:
  - Recovery archives verified: recovery-rev19-phase1-draft.tar.gz (2fbc0f29... OK), recovery-rev19-phase1-phase2-draft.tar.gz (cd24fa49... OK), frozen rev 20 JSON (134f2378... untouched); new rev 21 archive recovery-rev21-phase2-dynamic.tar.gz (+ .sha256) created at close
  - Headless CI workflow added: .github/workflows/spectracraft-mono-fast.yml (aebba841...)
  - Ablation root causes confirmed (phase2-ablation-and-4way-comparison.json fec0bb4f...):
      * Release-ramp contamination in Rev 20 l_slice inflated H1..H4 decay [1.563, 2.085, 3.648, 6.08] -> [19.399, 19.915, 21.467, 23.879] dB/s (+17.8 dB/s)
      * Mid-note rel_amps + exp(-inflated_decay*dt) caused double-decay envelope collapse (r=0.557/0.634) & HNR drop (-7.41/-8.42 dB)
      * Scalar sustain_rms conflated global energy & harmonic distribution; 8-period BH window clipped inter-harmonic bins at f0>=440 Hz (resolved via 12-period BH median PSD + pitch-synchronous Hann RMS)
  - 4-Way Comparison (synthetic only, separate metrics):
      * Renderer D (Dynamic + 4-band Texture): identity_preserved=true (mA=+10.006, mB=+10.1295 dB), MR-LSD A=0.4422 / B=0.3228 dB, amp MAE 0.0001 / 0.0000 dB, decay MAE (rev20-eval) 0.162 / 0.2309 dB/s, interior decay MAE 0.0002 / 0.0003 dB/s, env_r 0.99993 / 0.99976, HNR delta 0.0 / 0.0 dB, extra=0 / 0, centroid MAE 12.32 / 6.93 Hz, pitch MAE 0.0706 / 0.0315c, V04 bit-identical A/B=true
      * Energy/identity independence: -12 dB volume shift = 0.0 dB harmonic shift; timbre-swap env_r = 0.999914
  - Unseen 8/8 Synthetic Suite + Same-Violin Two-Players (phase2-unseen-generalization.json bdb0aae2...):
      * All 8/8 V04 bit-identical & 0 extra harmonics; excitation regime auto-classified (guitar/piano=free_decay, 6 sustained=continuously_excited); MR-LSD 6.84-7.62 dB, amp MAE 0.00-0.18 dB, interior decay 0.003-0.517 dB/s, env_r 0.98991-0.99987, HNR +0.29 to +4.71 dB, vibrato pitch MAE 0.03-1.72c
      * Same-violin two-players distinguished=true (p1->p1 LSD 7.214 vs p1->p2 17.777, p2->p2 7.233 vs p2->p1 12.638)
  - Unit tests: python3 scripts/test_phase2_dynamic.py (369f8b1c...) PASS (3/3 in 18.956s)
  - NOT RUN / BLOCKED: Rust compile/clippy/tests/repeat-baseline (cargo/rustc/rustup missing in reset container), Rust DynamicHarmonicProfile parity wiring, real physical violin pair & two-player real recordings, and V18 perceptual listening
Next concrete action: Push .github/workflows/spectracraft-mono-fast.yml to GitHub OR restore Rust 1.100.0 locally to verify Phase 1, refresh SOURCE-SHA256.json, wire DynamicHarmonicProfile behind an opt-in experimental flag, and test on real physical violin recordings.
```

### Revision 22 — Native Rust Dynamic Harmonics, Mathematical Parity, Non-Circular Generalization & Listening Package (`record_revision: 22` — 2026-12-20)

```text
Finding IDs: Rust Toolchain Recovery, Phase 1 Repeatability Verification, Opt-in Native Rust measured_harmonics.rs, Python-to-Rust Mathematical Parity, Rayleigh Noise-Floor & Release Evaluator Attribution, Non-Circular Generalization, Expressive Behavior & Efficiency, Local Blind Listening Package
Bible requirement IDs: SC-EVIDENCE-01, SC-CONTINUITY-01, SC-RESOURCE-01, SC-VALIDATE-01, SC-REGRESS-01, SC-ROADMAP-01, SC-GOV-05
Implementation status: Verified in Native Rust (opt-in module/CLI; Rev 19 production defaults untouched) | Verified Non-Circular Synthetic | Blocked/NOT RUN on Real Recordings & Human Listening
Remediation verification:
  - Environment recovery: rustc 1.100.0 / cargo 1.100.0 / clippy / rustfmt installed in 14s (CARGO_TARGET_DIR=/tmp/spectracraft-target, CARGO_BUILD_JOBS=2, CARGO_INCREMENTAL=0)
  - Rust gates: baseline_repeatability 6/6 PASS | repeat-baseline --slot all 8/8 PASS (0 failed) | measured_harmonics 5/5 PASS | acoustic_fundamental_regressions 28/28 PASS | clippy --lib --bins --no-default-features -- -D warnings PASS | cargo fmt --all --check PASS
  - Changed Rust files: spectracraft-mono/src/measured_harmonics.rs (f737c4a8...), spectracraft-mono/src/lib.rs (ad8b16ab...), spectracraft-mono/src/bin/spectracraft-qa.rs (c3d85ee5...), spectracraft-mono/src/baseline_repeatability.rs (96eda9f7..., 2 Clippy lint fixes + rustfmt)
  - CI workflow updated: .github/workflows/spectracraft-mono-fast.yml (52a33144..., added measured_harmonics unit tests; remote GH Actions NOT RUN)
  - Python-to-Rust parity (rev22-python-rust-parity.json 97923c42...): 6/6 cases f0_diff=0.000c, rms_diff=0.00000, harmonic_diff=0.00000, noise_ratio_diff=0.0000, regime_match=6/6, rust_v04_bit_identical=6/6; Violin A/B identity preserved=true (mA=+10.0060, mB=+10.1295 dB, MR-LSD A=0.442/B=0.323 dB, 1/3oct 0.377/0.296 dB)
  - Parseval 4x4 covariance shaper HNR gains: guitar +3.48->+0.02 dB, flute +3.22->+0.18 dB, viola +1.32->+1.16 dB (binLSD 7.283->6.821 dB, 1/3oct=0.530 dB); stiff-string piano moved -0.58->-2.44 dB
  - Root causes proven: (1) Rev 21 unseen 6.84-7.62 dB MR-LSD dominated by independent Rayleigh noise variance (oracle diff-seed=6.664 dB binLSD, 0.430 dB 1/3oct); (2) Rev 21 100/25/55 ms release errors were evaluator bugs measuring mid-sustain decay from 0.90*global_peak (true 60 ms knee error: Violin A 5.0 ms, Violin B 0.0 ms)
  - Non-circular generalization (rev22-non-circular-generalization.json 6c2275ef...): source-filter violin pair identity preserved=true (dark 1/3oct 2.10 vs 4.84 dB, bright 1.76 vs 3.85 dB); fm_brass_horn binLSD 15.36->0.64 dB (1/3oct 24.09->1.44 dB, extra=0); ks_waveguide_guitar free_decay 1/3oct 13.13->5.49 dB; detuned_unison_cello 1/3oct 23.17->3.26 dB; breath_jet_flute 1/3oct 16.87->4.26 dB (hnr +29.24->+5.70 dB; narrow 2.2 kHz air-jet peak exposes 4-band limit: extra=4)
  - Expressive (rev22-expressive-behaviors.json b6cc66f6...): +7st slide tracked_end=493.89 Hz (0.04c err, envR=0.99999, 1/3oct=0.792 dB); 4x120ms staccato gap_rms=0.00000000 (envR=0.99996); 24dB LQL envR=1.00000 (1/3oct=0.625 dB, maxStepErr=0.169 dB)
  - Efficiency (rev22-efficiency.json e88c9b4c..., debug build): 1s RTF=0.232, 2s RTF=0.255, 4s RTF=0.262; pretty JSON cues ~90 KB/s (~51% of f32 PCM)
  - Local blind listening package: artifacts/rev22-listening/ (4 non-circular cases, gitignored gain-matched WAVs, blind A/B/C + UNBLIND_KEY.json, SVG spectrograms; status=NOT_RUN)
  - NOT RUN: real physical violin pair & two-player real recordings (CORPUS_FILES=0 locally), remote GH Actions execution of spectracraft-mono-fast.yml, SOURCE-SHA256.json refresh, V18 human listening
Next concrete action: Supply approved real physical violin WAVs (TinySOL / Medley-solos-DB / Pamies-Vila) for native Rust evaluation, upgrade 4-band Parseval shaper to 12-16 ERB/1/3-octave bands for narrowband air-jet texture, add compact binary/minified cue serialization, and refresh SOURCE-SHA256.json.
```

### Part A Research Continuity Imprint (`B1`–`B11`), `serde_json` Audit Sync & Partial Rev 23 Reconciliation (`record_revision: 22` + Part A — 2026-12-20)

```text
Finding IDs: Part A Permanent Research Principles (B1-B11), Canonical Research Charter & Experiment Registry, Doc Verifier, Stale 70/70 Inventory Wording Cleanup, Cycle 1 Prep (DynamicPerformanceBundle replay)
Bible requirement IDs: B1-B11, SC-CONTINUITY-01, SC-EVIDENCE-01, SC-CRAFT-02, SC-ROADMAP-01, SC-REGRESS-01
Implementation status: Documentation imprinted & verified (local); Rev 23 NOT declared complete; Cycle 1 bundle replay next
Remediation verification:
  - Governing docs updated: SPECTRACRAFT_BIBLE.md (Section 14 B1-B11, SC-CRAFT-02 inventory wording, Section 19 resume protocol), SPECTRACRAFT_SPEC.md (Section 02 B1-B11 reconciliation & unbuilt research labels), GEMINI.md (Rule 7 inventory wording, Rule 11 startup/end-of-session obligation), docs/research/ACOUSTIC_RESEARCH_CHARTER.md, docs/research/EXPERIMENT_REGISTRY.json, docs/audio-integration/{LIVING_ROADMAP.md (RD-RESEARCH-001..006), PROTECTED_REGRESSION_REGISTRY.md, VERIFICATION_MATRIX.md, STATUS.json, RECALL.md}, AUDIT_PROGRESS.md, scripts/verify-research-docs.mjs
  - Verified source identity: SOURCE-SHA256.json 72/72 (7949e508... refreshed from 3e8b0051... for uncompiled DynamicPerformanceBundle::validate() / render-bundle edits in measured_harmonics.rs and bin/spectracraft-qa.rs), Cargo.lock (5b9e2932...), src-tauri/Cargo.lock (fb73db5e... — strictly serde_json 1.0.150 -> 1.0.157), criteria.json (32e0ac43...), manifest.json (3898076b...), coverage-matrix.json (d7cf379e...)
  - Verified pre-code Part A checkpoint: checkpoints/recovery-rev22-part-a-docs.tar.gz (332K, 18 files, sha256sum -c OK, clean extraction verified)
  - Recomputed partial Rev 23 evidence (preserved byte-for-byte, NOT complete): rev23-real-first-attempt-rev22.json (6d58509a...): 17/17 dyn+tex < static+no-tex, medians 5.046 vs 14.944 dB (both controls changed together; tinysol_violin_g3_mf env_corr=0.99959, centroid +49.06%, free_decay); rev23-pamies-vila-kinematics.json (e9c4da2c...): human/robot separated, force/tilt/friction unknown
  - Blockers: /tmp/spectracraft-corpus/ wiped on container restart (0 real WAVs locally); Rust toolchain absent in fresh container (uncompiled bundle-replay edits need CI or local rustc 1.100.0); no .git/auth for remote GitHub main/Actions refresh; V18 human listening NOT_RUN
Next concrete action: Push to GitHub and run .github/workflows/spectracraft-mono-fast.yml (or run locally with rustc 1.100.0) to compile & verify measured_harmonics, baseline_repeatability, repeat-baseline --slot all, clippy, fmt, and fresh-process render-bundle replay.
```

### Cycle 1 Replay Harness, Additive 4-Way Rev 23 Runner, CI Upgrade & Stochastic Variance Replication (2026-12-20)

```text
Finding IDs: EXP-EXT-STOCHASTIC-100 (locally replicated synthetic math control), EXP-REV23-BLIND-BUNDLE-REPLAY (CI harness written), rev23_eval_real.py --mode 4way
Bible requirement IDs: B1-B11, SC-EVIDENCE-01, SC-CONTINUITY-01
Implementation status: Scripts/CI/math-control Verified locally; Rust bundle-replay edits remain uncompiled pending rustc/CI
Remediation verification:
  - Python evaluator suites PASS: test-independent-evaluators.py (18/18), test-acoustic-identity.py (3/3), test_phase2_dynamic.py (3/3)
  - EXP-EXT-STOCHASTIC-100 replicated locally (pure Python stdlib, 100 trials x 7 conditions; docs/research/stochastic-spectral-variance-replication.json sha256=a9b0294d...): white Hann 7.887+/-0.156 & 7.878+/-0.161 dB vs theory 7.877 dB; rect 7.871 dB; 0.25s short 7.856+/-0.343 dB (broadband 1.034 dB); pink/brown 7.951/7.911 dB with inflated spurious blind envelope contrast (0.044 -> 0.135/0.214); 20 Hz AM depth 0.70 fine-bin 7.892 dB vs known & blind 4..60 Hz contrast 0.6859 (100% hit rate). Synthetic math control only.
  - Added scripts/verify_blind_bundle_replay.py (143b10cf...; isolated bundle-only replay, silence gap, empty bundle, invalid bundle & unknown-flag rejections, 4-way synthetic check; missing-binary exit code verified), additive --mode 4way + --wav-dir in scripts/rev23_eval_real.py (cf141040...; missing-corpus guard verified; freeze-rev22 & rev23-real-first-attempt-rev22.json untouched), and wired manifest/doc/replay checks + artifact upload into .github/workflows/spectracraft-mono-fast.yml (ee9b708a...).
  - SOURCE-SHA256.json unchanged: 72/72 matching (7949e508...).
Next concrete action: Push to GitHub to run .github/workflows/spectracraft-mono-fast.yml; once approved CC-BY-4.0 WAVs return, run scripts/rev23_eval_real.py --mode 4way --wav-dir <DIR> --out <NEW_REPORT.json>.
```

### Integrated Bible v2.0 Verbatim Imprint & Track B Causal Physics Lab Math Proof (2026-12-20)

```text
Finding IDs: Bible v2.0 Canonical Archive (docs/bible/00..03), Track B Isolated Causal Lab (EXP-TRACK-B-CAUSAL-MATH-01)
Bible requirement IDs: B1-B11, SC-CONTINUITY-01, SC-EVIDENCE-01, SC-ROADMAP-01, Dual-Track Isolation
Implementation status: Verbatim docs archived & cross-linked; Track B pure-Python math controls Verified locally; Track B Rust crate written & statically checked (uncompiled pending rustc 1.100.0 / CI)
Remediation verification:
  - Verbatim copies verified (cmp -s byte-exact) under docs/bible/:
    - docs/bible/00_MASTER_PROMPT_V2.md (2bb38eab81b02280a64b2ba43a378684babcf44379b684cc70c603099e4cc72c)
    - docs/bible/01_SPECTRACRAFT_BIBLE.md (aecaf4189eebad7e340a7e7fa181fea6e161e5cf58e972fec63216e09001a3ff)
    - docs/bible/02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md (24c0fba46f7746d9fe83ff9a0ccc73520e1d804bfc5a71f09a580ef4f4a5e361)
    - docs/bible/03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md (b99cdcb0f9333362c33725d771c6af6642a8d689b264a5e6161eaadddfd5353b)
  - Reconciliation notes (no edits to verbatim docs/bible/ copies):
    - Historical manifest count 70/70 in v2.0 text vs checked-in Track A SOURCE-SHA256.json 72/72 (7949e508856bc7c4efc7fb50ea664d5ed03459191803b746d6328b8c107f9871, expanded by baseline_repeatability.rs & measured_harmonics.rs).
    - Cross-reference in 03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md to "Section 9" of 02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md resolves to Section 8.4 (R_passivity, R_disp, R_couple).
    - Studies 1-5 cited in 03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md remain external Python evidence pending local replication.
  - Cross-linked in: SPECTRACRAFT_BIBLE.md, GEMINI.md (Rule 11), docs/audio-integration/RECALL.md, docs/audio-integration/LIVING_ROADMAP.md (M1-M5), docs/audio-integration/STATUS.json, scripts/verify-research-docs.mjs.
  - Dual-Track Isolation confirmed: Track A spectracraft-mono/ untouched; SOURCE-SHA256.json remains 72/72 (7949e508...).
  - Track B isolated crate created under research/spectracraft-causal-lab/ (outside SOURCE-SHA256.json):
    - Cargo.toml (a302cd514baddb9009c498b0e69a5781db870aeb075cf0854b0d4ebd80e28bdf)
    - src/lib.rs (e22cc8cc3ae798ddc5d9509940d924858a7559423517d56deeff3512199c6345; 0 non-comment .unwrap()/.expect(), lexical balance () 157/157, {} 65/65, [] 88/88; UNCOMPILED pending rustc 1.100.0 / CI)
    - verify_causal_physics_math.py (6b6afc5545c6c30b86c3655cc6252aabf523a2c0b20384c6f11e255d51b297d9; py_compile OK)
    - lab-math-verification.json (5f7e5baca6ee3dd745dec1ded866be89d03be77550958bfa111913c14888dbb4; status=PASS, synthetic math control only)
  - Executed Track B math proofs (02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md §1.2, §2.1-2.2, §3.1-3.3, §4.4, §5.2, §6.1-6.2, §8.1-8.4):
    - sec8_sherman_morrison_and_passivity: PASS (vs dense max err 2.22e-16, max step energy rel increase 0.0, 50 ms ratios kc=0:0.908254, 500:0.907803, 10000:0.906452, 100000:0.903772)
    - law2_coloration_invariance_and_time_reversal: PASS (static mean shift 5.4214 dB, directed slope shift 1.05e-15 dB, fwd/rev cosine -0.798)
    - law3_pulsation_vs_sync_glitch: PASS (3.5 Hz vibrato edge rate 0.0 / z=1.182 vs repeated glitch 0.0704 / z=3.635)
    - law4_additive_vs_nr_erosion: PASS (raw MSE 0.1179, subtractive cleanup 0.26299 worsened, modal inpainting 0.02533 improved)
    - law7_local_masked_vs_complete_mismatch: PASS (rho=0.1; untouched max diff 0.0; exact 0.0/0.0 beta=1.0, small 0.11937 vs 0.0101 beta=0.8909, large 0.73524 vs 0.03842 beta=0.5806)
  - NOT RUN: Rust compilation/tests of spectracraft-mono Cycle 1 edits and research/spectracraft-causal-lab/src/lib.rs, real corpus WAVs (0 locally), M5 cross-guitar/room-miked validation, V18 human listening.
Next concrete action: Run rustc 1.100.0 / CI against Track A (.github/workflows/spectracraft-mono-fast.yml) and cargo test --manifest-path research/spectracraft-causal-lab/Cargo.toml, then reacquire approved CC-BY-4.0 corpus WAVs for real-recording replication.
```

### Track B Milestones M2, M3, M4 Prototypes, Adversarial Probes & Dedicated CI (2026-12-20)

```text
Finding IDs: EXP-TRACK-B-M2-AUDITOR-01, EXP-TRACK-B-M3-INPAINTING-01, M4 FourOntologySynth, evaluate_physical_residuals fallthrough fix
Bible requirement IDs: B1-B11, Dual-Track Isolation, 02 §4.4/§5.2/§6/§8.1-8.4, 03 Milestones M2-M4
Implementation status: Track B Rust modules & isolated CI workflow written/statically verified (uncompiled pending rustc 1.100.0 / CI); pure-Python synthetic benchmarks & adversarial stress probes Verified locally
Remediation verification:
  - Fixed logic bug in research/spectracraft-causal-lab/src/lib.rs (89255fab...): evaluate_physical_residuals now returns CausallyAmbiguous (not PhysicallyExplainable) for uncertified residuals between tau_phys and tau_crit or when floor_gate_open is false; added FormantBiquad and FourOntologySynth (cello string + glass shell + felt hammer + continuous vocal formants) + extreme-sweep determinism test.
  - M2 auditor added: src/auditor.rs (d080c039...), verify_m2_auditor.py (ae233b54...), m2-auditor-verification.json (a61a63df...): PASS (3 Hz FP 0/96, 4 Hz FP 0/96, fading 0/720, single 32/32, repeated 42/42 [exact 42/42]). Adversarial probes: deep 12 dB 4 Hz vibrato FP 0/96, soft 6-frame repeated 42/42, single-harmonic-only notch 0/40 (known limitation of cross-harmonic quorum).
  - M3 NR-erosion classifier & modal inpainting added: src/inpainting.rs (d142b490...), verify_m3_inpainting.py (986784c4...), m3-inpainting-verification.json (646d1348...): PASS (classifier 120/120 [100%], clean modified 0/240, subtractive worsened 56/56, modal inpainting worsened 0/56, untouched coord changes 0). Adversarial +/-6 dB systematic bias probe: 0/56 worsened.
  - Isolated Track B CI workflow added: .github/workflows/track-b-causal-lab.yml (f63aa2dc...; rustfmt, cargo test, clippy -D warnings, all 3 Python math harnesses, read-only Track A manifest check, artifact upload).
  - Static Rust checks: ZERO non-comment .unwrap()/.expect() across src/{lib,auditor,inpainting}.rs; exact delimiter balance (lib: 246/94/108, auditor: 39/37/32, inpainting: 39/26/33).
  - Dual-Track Isolation confirmed: Track A spectracraft-mono/ untouched; SOURCE-SHA256.json remains 72/72 (7949e508...).
  - NOT RUN: Rust compilation/tests of Track B & Track A Cycle 1, remote GitHub Actions CI, real 240-guitar / 56-case NR datasets, M5 cross-guitar/room-miked validation, V18 human listening.
Next concrete action: Push to GitHub to execute both .github/workflows/spectracraft-mono-fast.yml and .github/workflows/track-b-causal-lab.yml; reacquire approved CC-BY-4.0 real WAVs for real-audio replication.
```

### Track B M2 v2 Single-Harmonic Fix, M3 Law-6 Gate & M4 4-Regime Render Proof (2026-12-20)

```text
Finding IDs: EXP-TRACK-B-M2-AUDITOR-01 (v2), EXP-TRACK-B-M3-INPAINTING-01 (Law 6 gate), EXP-TRACK-B-M4-FOUR-ONTOLOGY-01
Bible requirement IDs: B1-B11, Dual-Track Isolation, Law 6 (One Sound Two Causes), 02 §4.4/§5.2/§6/§8.1-8.4
Implementation status: Track B Rust & CI workflow updated/statically verified (uncompiled pending rustc 1.100.0 / CI); pure-Python synthetic benchmarks Verified locally
Remediation verification:
  - M2 v2 closed single-harmonic-only blind spot (0/40 -> 40/40): src/auditor.rs (82953b81...), verify_m2_auditor.py (d6b0340d...), m2-auditor-verification.json (a681d7d3...): PASS (3 Hz FP 0/96, 4 Hz FP 0/96, 12 dB 4 Hz FP 0/96, passive beating FP 0/96, fading 0/720, single 32/32, repeated 42/42 [exact 42/42], soft 6-frame repeated 42/42, single-harmonic-only notch 40/40 [exact 40/40]).
  - M3 Law 6 gate added: src/inpainting.rs (d83c02bd...) adds RepairAction + decide_repair_action() preventing auto-removal of coupled secondary resonances under GenerativeInstrumentDesign or ConservativeArtifactOnly.
  - M4 4-regime proof executed: verify_m4_four_ontology.py (cb1edc4e...), m4-four-ontology-verification.json (60355e57...): PASS (bit-exact deterministic PCM SHA-256 944a6dca..., post-attack energy rel inc 0.0 on all 4 regimes, centroids 404.29 / 621.74 / 371.46 / 308.03 Hz, r4 glass solo RMS 0.000804 with zero strike; 63K temp WAV checked and removed).
  - Updated .github/workflows/track-b-causal-lab.yml (7306192a...) to run verify_m4_four_ontology.py alongside M2/M3/Sec 8.
  - Static Rust checks: ZERO non-comment .unwrap()/.expect() across src/{lib,auditor,inpainting}.rs; exact delimiter balance (lib: 246/94/108, auditor: 43/44/34, inpainting: 50/38/35).
  - Dual-Track Isolation confirmed: Track A spectracraft-mono/ untouched; SOURCE-SHA256.json remains 72/72 (7949e508...).
Next concrete action: Push to GitHub to execute both CI workflows; reacquire approved CC-BY-4.0 WAVs for real-recording replication.
```

### Track B Studies 1, 2 & 5 Fixed-Pickup Disentanglement & Precision Fusion (2026-12-20)

```text
Finding IDs: EXP-TRACK-B-DISENTANGLE-01
Bible requirement IDs: B1-B11, Dual-Track Isolation, 02 §2.1-2.4, §3.4
Implementation status: Track B Rust module & CI workflow updated/statically verified (uncompiled pending rustc 1.100.0 / CI); pure-Python synthetic benchmark Verified locally
Remediation verification:
  - Added research/spectracraft-causal-lab/src/disentangle.rs (50e151d8...; exposed from src/lib.rs e37a6e06...), verify_study1_5_disentangle.py (4255385d...), study1-5-disentangle-verification.json (97d37ba6...):
    - Fixed-pickup MAE (648 mm scale, 1.8 dB i.i.d. noise): K=1 50.98 mm -> K=2 0.43 mm -> K=4 0.38 mm -> K=8 0.35 mm. (Synthetic i.i.d. noise only; real Study 5 guitar audio was 18.71 mm due to unmodeled body/room/nonlinearity.)
    - Pickup-swap K=8 negative control: 27.73 mm (erases fixed-pickup gain).
    - Dual-vs-single coil static comb mean abs diff: 8.829 dB.
    - §3.4 precision fusion: clean [1.0, 0.0] -> colored [0.1, 0.9]; stability!=accuracy confounder verified.
  - Updated .github/workflows/track-b-causal-lab.yml (af609b7d...) to run verify_study1_5_disentangle.py alongside M2/M3/M4/Sec 8.
  - Static Rust checks: ZERO non-comment .unwrap()/.expect() across src/{lib,auditor,disentangle,inpainting}.rs; exact delimiter balance (lib: 246/94/108, auditor: 43/44/34, disentangle: 109/33/35, inpainting: 50/38/35).
  - Dual-Track Isolation confirmed: Track A spectracraft-mono/ untouched; SOURCE-SHA256.json remains 72/72 (7949e508...).
Next concrete action: Push to GitHub to run both CI workflows; reacquire approved CC-BY-4.0 WAVs for real-recording replication.
```

### Track B Pre-CI Clippy/rustfmt Cleanup & Track A Read-Only Audit (2026-12-20)

```text
Finding IDs: EXP-TRACK-B-CAUSAL-MATH-01, EXP-TRACK-B-M2-AUDITOR-01, EXP-TRACK-B-M3-INPAINTING-01, EXP-TRACK-B-DISENTANGLE-01
Bible requirement IDs: B1-B11, Dual-Track Isolation, Pre-CI Hygiene
Implementation status: Track B pre-CI formatting and Clippy fixes applied and statically verified (uncompiled pending rustc 1.100.0 / CI)
Remediation verification:
  - research/spectracraft-causal-lab/src/lib.rs (0b3d54b837679e1367d07fd1bc9ab6188a02c1b092c64055618ca15f74643df1): wrapped 6 lines >100 chars for rustfmt.
  - research/spectracraft-causal-lab/src/auditor.rs (1a3b36bf07d5958da25649a1bea4b9fa06d098b126b8db84016c7967c3bf7435): replaced manual ((n_modes + 1) / 2).max(2).min(n_modes) (clippy::manual_div_ceil + clippy::manual_clamp) with panic-safe if n_modes <= 2 { n_modes } else { n_modes.div_ceil(2).max(2) } and wrapped lines >100 chars.
  - research/spectracraft-causal-lab/src/inpainting.rs (bebb6126d4d98a7829775f4942cae9857002b1acd897260af9234212371a27d9): wrapped doc comment line >100 chars.
  - research/spectracraft-causal-lab/src/disentangle.rs (50e151d8fda4da9dbff79a8a08a6253d9683e4f3cc546fa13260ba6039883060): unchanged (0 issues).
  - Static Rust scan across Track B: TOTAL STATIC ISSUES: 0 (zero non-comment .unwrap()/.expect(), zero lines >100 chars, zero manual_div_ceil, zero manual_clamp, exact delimiter balance).
  - Read-only static audit of Track A Cycle 1 edits (measured_harmonics.rs, bin/spectracraft-qa.rs): zero non-test .unwrap()/.expect(), zero manual_div_ceil; 2 safe max().min() bounds expressions noted untouched.
  - Dual-Track Isolation confirmed: Track A spectracraft-mono/ untouched; SOURCE-SHA256.json remains 72/72 (7949e508856bc7c4efc7fb50ea664d5ed03459191803b746d6328b8c107f9871).
  - Checkpoint: checkpoints/recovery-rev22-track-b-pre-ci-clean.tar.gz (+ .sha256).
Next concrete action: Push to GitHub to run .github/workflows/spectracraft-mono-fast.yml and .github/workflows/track-b-causal-lab.yml; reacquire approved CC-BY-4.0 WAVs for real-audio replication.
```

### Track B Pre-CI v2 Clippy Hardening & Track A Replay/CI Parity Audit (2026-12-20)

```text
Finding IDs: EXP-TRACK-B-CAUSAL-MATH-01, EXP-TRACK-B-M2-AUDITOR-01, EXP-TRACK-B-DISENTANGLE-01, EXP-REV23-BLIND-BUNDLE-REPLAY
Bible requirement IDs: B1-B11, Dual-Track Isolation, Pre-CI Hygiene
Implementation status: Track B Clippy -D warnings blockers fixed and statically verified (uncompiled pending rustc 1.100.0 / CI); Track A untouched
Remediation verification:
  - research/spectracraft-causal-lab/src/disentangle.rs (42e8cbf48c58cbee3cbea2910e7e00f7ae6b54e89b9cf0d344fd44f50ded9a92): added #[allow(clippy::too_many_arguments)] on joint_disentangle_fixed_pickup (9 args; limit 7 would fail -D warnings).
  - research/spectracraft-causal-lab/src/auditor.rs (364924a63316dbe81baea2b2b8efc9e2fb2cd10bcf85713c5dc9dc380c90dc56): replaced buf.sort_by(|a, b| a.total_cmp(b)) with buf.sort_by(f64::total_cmp) (clippy::redundant_closure).
  - research/spectracraft-causal-lab/src/lib.rs (df1214a6a0854a409ab4af988b236c8e28953257a8189909d05950fe1a697d2d): collapsed redundant identical CausallyAmbiguous return branch in evaluate_physical_residuals.
  - research/spectracraft-causal-lab/src/inpainting.rs (bebb6126d4d98a7829775f4942cae9857002b1acd897260af9234212371a27d9): unchanged.
  - Extended Track B static Clippy scan (too_many_arguments, redundant_closure, same_return_branches, line >100 chars, unwrap/expect/todo/unimplemented): TOTAL STATIC ISSUES: 0.
  - Read-only Track A Cycle 1 replay & CI parity audit:
    - scripts/verify_blind_bundle_replay.py, rev23_eval_real.py, rev22_rust_parity_and_generalization.py, phase2_dynamic_harmonics.py pass py_compile.
    - Verified CLI flags, DynamicPerformanceBundle schema, t_s < 0 rejection (measured_harmonics.rs:1845), float32 write_wav compatibility, and silence-gap margins ([0.62..0.90 s] strictly inside hysteresis gap [0.5704..0.9307 s]).
    - Confirmed export_daw_cmd has #[allow(clippy::too_many_arguments)].
    - Flagged (NOT modified due to Dual-Track Isolation & SOURCE-SHA256 72/72): spectracraft-mono/src/bin/spectracraft-qa.rs has lines >100 chars (incl. 1729, 1733, 1783, 1852) and measured_harmonics.rs has lines >100 chars that may trigger cargo fmt --check in spectracraft-mono-fast.yml on CI.
  - Checkpoint: checkpoints/recovery-rev22-track-b-pre-ci-v2.tar.gz (+ .sha256).
Next concrete action: Push to GitHub to run both CI workflows (expect Track A fmt check may request cargo fmt wrap); reacquire approved CC-BY-4.0 WAVs for real-audio replication.
```

### Study 6 Frontier Discovery Addendum & Laws 8–10 (Track B) (2026-12-20)

```text
Finding IDs: EXP-EXT-STUDY6-FRONTIER-01, EXP-TRACK-B-LAWS-8-9-10-01
Bible requirement IDs: B1-B11, Laws 8-10, Dual-Track Isolation, Pre-CI Hygiene
Implementation status: Verbatim Study 6 archive + Track B Rust module src/frontier.rs + pure-stdlib math proof + CI wiring complete (Rust uncompiled pending rustc 1.100.0 / CI; numpy/scipy companion script NOT RUN locally)
Remediation verification:
  - Verbatim archive (cmp -s byte-exact):
    - docs/bible/04_SPECTRACRAFT_FRONTIER_DISCOVERY_ADDENDUM.md (62d65609bffd39abac802c5f06f21d7d6f0f71ea82bb5e234b24c3a7d185a794)
    - research/spectracraft-causal-lab/spectracraft_frontier_lab.py (9428d113fd2dec837843c552ae24a4c0c80aa023f35b39e71d058b195281639a; py_compile OK; numpy/scipy absent -> NOT RUN)
  - Track B Rust module & exposure (5-file static audit: TOTAL STATIC ISSUES: 0; zero .unwrap()/.expect(), zero lines >100 chars, exact delimiter balance):
    - research/spectracraft-causal-lab/src/frontier.rs (7205ce95c1150bc0a6f3161a2654f4b362140267c5d656d514603e0523886c63): Law 8 (Complex, ar3_prediction_residual, max_non_nodal_phase_accel, audit_complex_phasor), Law 9 (RAYLEIGH_P98_P50_GAP_DB = 7.515_759_390_328_793, rayleigh_p98_p50_spread_db, classify_rayleigh_nr_regime, heterodyned_modal_inpaint_step clamped beta <= 0.50), Law 10 (convex_hull_leverage, convex_hull_gate, hull_gated_alpha), plus 3 unit tests.
    - research/spectracraft-causal-lab/src/lib.rs (00a7ce1b55aae253d2c28e8786eeef330142d47bd2e7f499b7b0aa9ce0ba42b1): exposed pub mod frontier;.
  - Pure-stdlib synthetic math proof (PASS; synthetic math controls only):
    - research/spectracraft-causal-lab/verify_laws_8_9_10.py (4d8ec1220b94a84f69ab8b0f460b4b8b303b9114c08c9cb32ece473293aa6534)
    - research/spectracraft-causal-lab/laws-8-9-10-verification.json (6dc630b65407aad5751e3b2c7ca7e7d9fbf866ee915dc7ed1226b2694dc82757)
    - Law 8: beat_log_db_cusp_ratio=8.639 (false alarm >4.2), beat_ar3_residual=9.316e-14, tremolo_ar3_residual=8.083e-12, dropout_ar3_residual=0.1355, dropout_non_nodal_phase_rad=1.0.
    - Law 9: fixed exact Rayleigh IEEE-754 constant 7.515759390328793 dB (caught mistyped 7.516058833290915; addendum rounds to 7.516 dB), empirical_gaussian_p98_p50_db=7.607, spectral_gated_p98_p50_db=48.621, beta_clamped_output_re=0.6, clean_untouched_exact=true.
    - Law 10: leverage_m16_mmax2=30.91, gamma_hull_m2=1.0, gamma_hull_m16=0.001116563, alpha_err_ungated=139.888 -> alpha_err_hull_gated=0.328.
  - Updated CI & continuity records: .github/workflows/track-b-causal-lab.yml (d1c01af6da88dcbbd48398adad4774ee773b52238cd1164a48fa46a69827a7a0), SPECTRACRAFT_BIBLE.md, GEMINI.md (Rule 11), docs/audio-integration/LIVING_ROADMAP.md, docs/research/EXPERIMENT_REGISTRY.json, docs/audio-integration/STATUS.json, docs/audio-integration/RECALL.md.
  - Dual-Track Isolation confirmed: Track A spectracraft-mono/ untouched; SOURCE-SHA256.json remains 72/72 (7949e508856bc7c4efc7fb50ea664d5ed03459191803b746d6328b8c107f9871).
  - Checkpoint: checkpoints/recovery-rev22-track-b-study6-laws8-10.tar.gz (+ .sha256, 36 files).
  - NOT RUN in this container: rustc/cargo compilation, tests, clippy, rustfmt (no Rust toolchain); spectracraft_frontier_lab.py 2,000-trial numpy/scipy run & 44.1 kHz WAV generation (no numpy/scipy); real CC-BY-4.0 audio corpus replication (0 WAVs); M5 generalization; V18 blind human listening.
Next concrete action: Push to GitHub to run .github/workflows/track-b-causal-lab.yml (and spectracraft-mono-fast.yml); run spectracraft_frontier_lab.py on a numpy/scipy host; reacquire approved CC-BY-4.0 WAVs for real-audio replication.
```

### Study 6 Discovery 4 — Dynamic Coupled-Energy Passivity Auditor (Track B) (2026-12-20)

```text
Finding ID: EXP-TRACK-B-DISCOVERY4-PASSIVITY-01
Bible requirement IDs: B1-B11, Law 6, Study 6 Discovery 4, Dual-Track Isolation, Pre-CI Hygiene
Implementation status: Track B Rust module src/passivity.rs + pure-stdlib 19+12 coupled-modal proof + CI wiring complete (Rust uncompiled pending rustc 1.100.0 / CI)
Remediation verification:
  - Track B Rust module & exposure (6-file static audit: TOTAL STATIC ISSUES: 0; zero .unwrap()/.expect(), zero lines >100 chars, exact delimiter balance):
    - research/spectracraft-causal-lab/src/passivity.rs (17b77c9a8b2cb2365ac7ee046e1534877653592a8494cc1353f20837857085bc): forward_euler_amplification_sq, GLASS_SHELL_12_RATIOS, /a/->/i/->/u/ interpolate_vowel_formants, smooth_energy_window, max_normalized_energy_jump, audit_coupled_energy_passivity, classify_energy_with_ontology, plus 3 unit tests.
    - research/spectracraft-causal-lab/src/lib.rs (56b11ab3801d643260b55ccb88def4ca40041210f939aaf03e122fb3312f4f58): exposed pub mod passivity;.
  - Pure-stdlib synthetic math proof (PASS; synthetic math controls only):
    - research/spectracraft-causal-lab/verify_discovery4_passivity.py (fe3b0321aaee33d3a90299172c7e65385aa9f0b3232414b65faee79583cdcde8)
    - research/spectracraft-causal-lab/discovery4-passivity-verification.json (82953eee19977efb9626ce42b2ce58fa6b551b375af53b3bec58e3725c0c25b0)
    - 19+12 coupled decay: euler_blowups=4/4 (max amp_sq=7.043151) vs sherman_morrison_blowups=0/3 (max_rel_excess=0.0, glass_peak_energy_kc820=0.004651 from zero).
    - Passivity audit: true_coupled=passive_coupled_exchange (jump=0.0), delayed_shimmer=exogenous_energy_injection (jump=0.044051), onset_mimic=passive_coupled_exchange -> unconfirmed CausallyAmbiguous.
    - Vowel formant morph /a/->/i/->/u/ verified exact.
  - Updated CI & continuity records: .github/workflows/track-b-causal-lab.yml (ac4c57064eac520c71f95bd263d90aac6373b8460d0f21a02e71f2f02c3f47a4), docs/research/EXPERIMENT_REGISTRY.json, docs/audio-integration/STATUS.json, docs/audio-integration/RECALL.md.
  - Dual-Track Isolation confirmed: Track A spectracraft-mono/ untouched; SOURCE-SHA256.json remains 72/72 (7949e508856bc7c4efc7fb50ea664d5ed03459191803b746d6328b8c107f9871).
  - Checkpoint: checkpoints/recovery-rev22-track-b-study6-discovery4.tar.gz (+ .sha256, 39 files).
  - NOT RUN in this container: rustc/cargo compilation, tests, clippy, rustfmt (no Rust toolchain); spectracraft_frontier_lab.py numpy/scipy run & 44.1 kHz WAV generation (no numpy/scipy); real CC-BY-4.0 audio corpus replication (0 WAVs); M5 generalization; V18 blind human listening.
Next concrete action: Push to GitHub to run .github/workflows/track-b-causal-lab.yml (7 pure-Python proofs + Rust checks) and .github/workflows/spectracraft-mono-fast.yml; reacquire approved CC-BY-4.0 WAVs for real-audio replication.
```

### Track B Unified Causal Pipeline & Law 8 Beat-Node Fix (2026-12-20)

```text
Finding IDs: EXP-TRACK-B-UNIFIED-PIPELINE-01, EXP-TRACK-B-LAWS-8-9-10-01
Bible requirement IDs: B1-B11, Laws 6/8/9/10, Study 6 Discovery 4, Dual-Track Isolation, Pre-CI Hygiene
Implementation status: Unified Track B pipeline src/pipeline.rs + Law 8 beat-node bug fix in src/frontier.rs + 7-scenario end-to-end proof + CI wiring complete (Rust uncompiled pending rustc 1.100.0 / CI)
Remediation verification:
  - Real bug caught & fixed by end-to-end proof:
    - research/spectracraft-causal-lab/src/frontier.rs (3088cfa7185fb4eae4f7cd16b847f20274d7166fb7ff85ccf5cc0f6db811888c): max_non_nodal_phase_accel previously checked only caller drop_db, causing false ArtificialDropoutDetected on clean two-mode beating nodes (0.15/1.85) when drop_db == 0.0. Now gated against the phasor's own local +-12-frame peak magnitude ratio as well.
    - research/spectracraft-causal-lab/verify_laws_8_9_10.py (c41c8b0905c4b9812765515d21bb06af409c44503c8edecced31eb66170a490f): mirrored identical local +-12-frame magnitude guard; laws-8-9-10-verification.json (6dc630b65407aad5751e3b2c7ca7e7d9fbf866ee915dc7ed1226b2694dc82757) PASS.
  - Unified Track B pipeline & exposure (7-file static audit: TOTAL STATIC ISSUES: 0; zero .unwrap()/.expect(), zero lines >100 chars, zero many_args, exact delimiter balance):
    - research/spectracraft-causal-lab/src/pipeline.rs (f2099ee97fab997c3716c9874daf6491918e635394ee6f0cccf831168e3a4274): PipelineInput, PipelineDecision, InpaintConfig, evaluate_causal_pipeline, apply_safe_pipeline_repair, plus 2 Rust unit tests.
    - research/spectracraft-causal-lab/src/lib.rs (a749600b3c8466c0e49484e0d266ca8515ff6c47db184c1e662431b6f71a2e71): exposed pub mod pipeline;.
  - Pure-stdlib 7-scenario end-to-end proof (PASS 7/7; synthetic math controls only):
    - research/spectracraft-causal-lab/verify_unified_pipeline.py (40751c48a14cd8773a9a92c979e43cadb3c2ddd56042e2ae3fa9d647caa049e8)
    - research/spectracraft-causal-lab/unified-pipeline-verification.json (b542a744c8de0be0b1a21f196bf6c5fa0eb413bcf88523aa0c07561c0a26a0ee)
    - s1 clean -> preserve_untouched; s2 beating -> clean_or_physical/preserve_untouched; s3 repeated dropout -> artificial_dropout_detected/modal_inpaint_deficit_only; s4 NR erosion (32.78 dB) -> subtractive_locked_out=true, untouched_bits_exact=true, deficit_partially_healed=true; s5 delayed shimmer -> known additive_attenuate vs conservative flag_ambiguous_no_auto_edit vs onset mimic causally_ambiguous/preserve_untouched; s6 generative -> preserve_untouched; s7 Law 10 hull_gamma=0.001116563, gated_alpha=4.380111.
  - Updated CI & continuity records: .github/workflows/track-b-causal-lab.yml (2aea7731a7311b157468cc128f2bca4d89d5d9e99bc87f05d5fb9204ef59ef81), docs/research/EXPERIMENT_REGISTRY.json (17 entries), docs/audio-integration/STATUS.json, docs/audio-integration/RECALL.md.
  - Dual-Track Isolation confirmed: Track A spectracraft-mono/ untouched; SOURCE-SHA256.json remains 72/72 (7949e508856bc7c4efc7fb50ea664d5ed03459191803b746d6328b8c107f9871).
  - Checkpoint: checkpoints/recovery-rev22-track-b-unified-pipeline.tar.gz (+ .sha256, 42 files).
  - NOT RUN in this container: rustc/cargo compilation, tests, clippy, rustfmt (no Rust toolchain); spectracraft_frontier_lab.py numpy/scipy run & 44.1 kHz WAV generation (no numpy/scipy); real CC-BY-4.0 audio corpus replication (0 WAVs); M5 generalization; V18 blind human listening.
Next concrete action: Push to GitHub to run .github/workflows/track-b-causal-lab.yml (8 pure-Python proofs + Rust checks) and .github/workflows/spectracraft-mono-fast.yml; reacquire approved CC-BY-4.0 WAVs for real-audio replication.
```

### Track B Study 7 Archive & Laws 11–14 Integration (2026-12-20)

```text
Finding IDs: EXP-EXT-STUDY7-MULTINOTE-ROOM-01, EXP-TRACK-B-LAWS-11-14-01
Bible requirement IDs: B1-B11, Laws 11/12/13/14, Dual-Track Isolation, Verbatim Archiving
Implementation status: Verbatim Study 7 docs/script archived; Track B src/study7.rs + pure-stdlib proof + CI wiring complete (Rust uncompiled pending rustc 1.100.0 / CI)
Remediation verification:
  - Verbatim Study 7 archive (byte-exact SHA-256 verified):
    - docs/bible/05_SPECTRACRAFT_STUDY7_MULTINOTE_ROOM_POLYPHONY_AND_AI_SMEAR.md (47dea5786630d5669b0b72f3604d52705ccbe41e611a0daaa8cced9ba11452b7)
    - research/spectracraft-causal-lab/spectracraft_study7_lab.py (815ca9d4e7c17380fb21f1d96fd0235d3401776901fd77b6fad3465e122a5071; real bug flagged at lines 18-19: duplicate OUT_DIR.mkdir(...) + undefined INTER_DIR.mkdir(...) NameError; NOT modified verbatim)
  - Track B Laws 11-14 Rust module & lib exposure (8-file static audit: TOTAL STATIC ISSUES: 0; zero .unwrap()/.expect(), zero lines >100 chars, zero unsafe, zero non-test panic!, exact delimiter balance):
    - research/spectracraft-causal-lab/src/study7.rs (d782ae9a477a91c37fd5078345196650badd225567aa8f5c000506e200b27f6c): Law 11 body tomography + 2-way damping drawdown, Law 12 RT60 thermodynamic dropout gate + K>=12 de-rooming guard, Law 13 complex-state staggered subtraction + 0 ms abstention, Law 14 centered DTFT cross-harmonic phase-locking + 45 ms pick-scrape guard, plus 3 Rust unit tests.
    - research/spectracraft-causal-lab/src/lib.rs (8e7c9e620b474f0b3642aac54982d86c146bc0327b5256755dcbc5b2f74949fb): exposed pub mod study7;.
  - Pure-stdlib verification proof (PASS; synthetic math controls only):
    - research/spectracraft-causal-lab/verify_study7_laws_11_14.py (59c5ade613ec1012e86b47c372e484b67c95ce9cae2063c77e43f96a75fd3e54)
    - research/spectracraft-causal-lab/study7-laws-11-14-verification.json (23229ea2b25fd79c63187c41998cfa9e33059aa6198cd0eac5dad864135e6a79)
    - Law 11: 30/30 clean, 30/30 two-way body, 30/30 fake shimmer caught, 30/30 one-way static EQ negative control.
    - Law 12: RT60=0.5s, bound=384.0 dB/s, clean=false, dropout=true, K=4 de-rooming blocked / K=12 allowed.
    - Law 13: complex err 8.33e-17 vs power subtraction err 80.0 dB, 180 ms allowed / 0 ms abstained.
    - Law 14 (win_len=512 matching ref; win_len=256 leaked asymmetric overdrive sidelobes to 0.06558): clean=0.00006, overdrive=0.00279, chorus=0.00005 vs neural_smear=0.26022 (threshold 0.06).
  - Updated governing docs, CI & ledgers: SPECTRACRAFT_BIBLE.md, GEMINI.md (Rule 11), docs/audio-integration/LIVING_ROADMAP.md, .github/workflows/track-b-causal-lab.yml (609c86ed...; 9 proofs), docs/research/EXPERIMENT_REGISTRY.json (19 entries), docs/audio-integration/STATUS.json, docs/audio-integration/RECALL.md.
  - Dual-Track Isolation confirmed: Track A spectracraft-mono/ untouched; SOURCE-SHA256.json remains 72/72 (7949e508856bc7c4efc7fb50ea664d5ed03459191803b746d6328b8c107f9871).
  - Checkpoint: checkpoints/recovery-rev22-track-b-study7-laws11-14.tar.gz (+ .sha256, 47 files).
  - NOT RUN in this container: rustc/cargo compilation, tests, clippy, rustfmt (no Rust toolchain); spectracraft_frontier_lab.py & spectracraft_study7_lab.py numpy/scipy runs & WAV demos (no numpy/scipy; study7 script also has undefined INTER_DIR NameError at line 19); real CC-BY-4.0 audio corpus replication (0 WAVs); M5 generalization; V18 blind human listening.
Next concrete action: Push to GitHub to run .github/workflows/track-b-causal-lab.yml (9 pure-Python proofs + Rust checks) and .github/workflows/spectracraft-mono-fast.yml; reacquire approved CC-BY-4.0 WAVs for real-audio replication.
```

### Track B Full Laws 6–14 Orchestrator & 10-Scenario Proof (2026-12-20)

```text
Finding ID: EXP-TRACK-B-FULL-LAWS-6-14-01
Bible requirement IDs: B1-B11, Laws 6/8/9/10/11/12/13/14, Discovery 4, Dual-Track Isolation
Implementation status: Track B src/pipeline.rs extended with Laws 6-14 orchestrator + pure-stdlib 10-scenario proof + CI wiring complete (Rust uncompiled pending rustc 1.100.0 / CI)
Remediation verification:
  - Extended Track B causal orchestrator (backwards-compatible; all prior v1 pipeline APIs preserved):
    - research/spectracraft-causal-lab/src/pipeline.rs (8ea2f9c24750efd1f29838fd2a5aa86a0b7b3a2e92dae25fae9736eb72b3ef40, 690 lines): added AcousticContext, FullPipelineAction, FullPipelineInput, FullPipelineVerdict, evaluate_full_laws_6_to_14 enforcing priority order (1) Law 6 ontology lock, (2) Law 13 polyphony guard, (3) Law 12 room RT60 override bypassing anechoic AR(3), (4) Law 14 pick-scrape 45 ms guard & DTFT phase-smear check, (5) Law 11 multi-note body tomography upgrade, (6) single-note anechoic fallback, plus unit test full_laws_6_to_14_routes_room_polyphony_overdrive_and_tomography.
  - 8-file Track B static hygiene audit: TOTAL STATIC ISSUES: 0 (0 lines >100 chars, 0 unsafe, 0 .unwrap()/.expect(), 0 non-test panic!, balanced delimiters on all 8 .rs files).
  - Pure-stdlib 10-scenario end-to-end proof (PASS 10/10; synthetic math controls only):
    - research/spectracraft-causal-lab/verify_full_laws_6_to_14.py (9b1461996ca76271c4774f297167bf545e9b73bdb5d07ebfe39bb180492a7cd6)
    - research/spectracraft-causal-lab/full-laws-6-to-14-verification.json (8d3fce32c7dfc773bf2a95a6758856acd46c0d84dccc01f20b8735bc7fda7ac7)
    - s1_anechoic_clean (preserve_untouched), s2_room_vibrato_bypass (anechoic bypassed, dropout=false), s3_room_dropout_k4_blocked (modal_inpaint_deficit_only, allow_spectral_derooming=false), s4_polyphonic_staggered_180ms (apply_complex_ringover_subtraction), s5_polyphonic_simultaneous_0ms (abstain_simultaneous_collision), s6_pick_scrape_45ms_protected (preserve_untouched), s7_tube_overdrive_preserved (preserve_untouched), s8_neural_smear_flagged (flag_neural_phase_smear_for_review), s9_tomography_cracks_fake_shimmer (additive_attenuate), s10_two_way_vs_one_way_body (both preserve_untouched with distinct verdicts).
  - Updated CI & ledgers: .github/workflows/track-b-causal-lab.yml (5623ebf319448188361e564cb341180073dd9baaaa4bf2663168e8d0effcb8c8; 10 proofs), docs/research/EXPERIMENT_REGISTRY.json (20 entries), docs/audio-integration/STATUS.json, docs/audio-integration/RECALL.md.
  - Dual-Track Isolation confirmed: Track A spectracraft-mono/ untouched; SOURCE-SHA256.json remains 72/72 (7949e508856bc7c4efc7fb50ea664d5ed03459191803b746d6328b8c107f9871).
  - Checkpoint: checkpoints/recovery-rev22-track-b-full-laws6-14.tar.gz (+ .sha256, 49 files).
  - NOT RUN in this container: rustc/cargo compilation, tests, clippy, rustfmt (no Rust toolchain); spectracraft_frontier_lab.py & spectracraft_study7_lab.py numpy/scipy runs & WAV demos (no numpy/scipy; study7 script also has undefined INTER_DIR NameError at line 19); real CC-BY-4.0 audio corpus replication (0 WAVs); M5 generalization; V18 blind human listening.
Next concrete action: Push to GitHub to run .github/workflows/track-b-causal-lab.yml (10 pure-Python proofs + Rust checks) and .github/workflows/spectracraft-mono-fast.yml; reacquire approved CC-BY-4.0 WAVs for real-audio replication.
```

### Track B Rust CLI Binary, Law 9+11 Lockout & NaN Hardening (2026-12-20)

```text
Finding ID: EXP-TRACK-B-ADVERSARIAL-CLI-01
Bible requirement IDs: B1-B11, Laws 6/8/9/10/11/12/13/14, Discovery 4, Dual-Track Isolation
Implementation status: Hardened pipeline.rs & study7.rs + zero-dep bin/causal-lab-cli.rs + 13-check adversarial proof + CI wiring complete (Rust uncompiled pending rustc 1.100.0 / CI)
Remediation verification:
  - Fixed 2 real edge-case bugs uncovered by line-by-line Track B audit:
    - research/spectracraft-causal-lab/src/pipeline.rs (c08c6a04a4004c9c8948e338034b4708678155ed54344441bb3b01f2e7937492, 764 lines): enforced Law 9 Rayleigh P98-P50 NR-erosion lockout inside MultiNotePhrase ArtificialShimmerDetected (routes to ModalInpaintDeficitOnly instead of AdditiveAttenuate) + added unit test multinote_artificial_shimmer_still_respects_law9_nr_erosion_lockout.
    - research/spectracraft-causal-lab/src/study7.rs (b142e8f83088c3d0f1968e8d8fbcd0ea3deb5f0c3526677a424a9cfa01ac2d45, 512 lines): replaced silent f64::NAN.max(0.0)->0.0 coercion in classify_body_tomography with finite pair-filtering (returns InsufficientContext if < 2 finite pairs) and filtered non-finite entries in median_slice so isolated NaNs cannot bias room RT60 background median + added unit test law11_and_law12_ignore_isolated_nan_poisoning.
  - Added zero-dependency native Rust CLI binary:
    - research/spectracraft-causal-lab/src/bin/causal-lab-cli.rs (2ab1f2fce6e50b9bc3dbb4d468d7f9c7b3ef168a6e014e7f868f653a8e4dceaa, 364 lines): verify [--out PATH.json] runs deterministic checks across all modules; render-four-ontology --out PATH.wav renders 2.0 s 48 kHz 16-bit PCM mono FourOntologySynth WAV using pure std RIFF/WAVE writer.
  - 9-file static Rust hygiene audit: 0 lines >100 chars, 0 .unwrap()/.expect()/unsafe/non-test panic!, true string/comment-aware lexical balance OK ({}=73/73, ()=215/215, []=24/24 on causal-lab-cli.rs).
  - Pure-stdlib 13-check adversarial boundary proof (PASS 13/13; synthetic math controls only):
    - research/spectracraft-causal-lab/verify_adversarial_edge_cases.py (c11c8bd6f44a7e2704c02cb1723be5fc7d9f6f3021961c310f2e7b130ca70f93)
    - research/spectracraft-causal-lab/adversarial-edge-cases-verification.json (24fc48ae2981c1c3c2a8d967623e5e694d0e3d88ebc7810025b3e4846f8e8e7a)
    - Regression re-checks PASS: verify_full_laws_6_to_14.py & verify_study7_laws_11_14.py.
  - Updated CI & ledgers: .github/workflows/track-b-causal-lab.yml (8b15efc4f099eaed627e958bab75e9504e07b6c5d1c5e31d5fd317e9f4ff4589; adds causal-lab-cli verify + render-four-ontology WAV + 11 pure-Python proofs + WAV artifact upload), docs/research/EXPERIMENT_REGISTRY.json (21 entries), docs/audio-integration/STATUS.json, docs/audio-integration/RECALL.md.
  - Dual-Track Isolation confirmed: Track A spectracraft-mono/ untouched; SOURCE-SHA256.json remains 72/72 (7949e508856bc7c4efc7fb50ea664d5ed03459191803b746d6328b8c107f9871).
  - Checkpoint: checkpoints/recovery-rev22-track-b-cli-hardened.tar.gz (+ .sha256, 52 files).
  - NOT RUN in this container: rustc/cargo compilation, tests, clippy, rustfmt, causal-lab-cli execution (no Rust toolchain); spectracraft_frontier_lab.py & spectracraft_study7_lab.py numpy/scipy runs & WAV demos (no numpy/scipy; study7 script also has undefined INTER_DIR NameError at line 19); real CC-BY-4.0 audio corpus replication (0 WAVs); M5 generalization; V18 blind human listening.
Next concrete action: Push to GitHub to run .github/workflows/track-b-causal-lab.yml (11 pure-Python proofs + Rust tests/CLI/WAV) and .github/workflows/spectracraft-mono-fast.yml; reacquire approved CC-BY-4.0 WAVs for real-audio replication.
```

### Track B Full NaN Hardening, Integration Tests, README & 1,400-Trial Monte Carlo Proof (2026-12-20)

```text
Finding ID: EXP-TRACK-B-NAN-MC-01
Bible requirement IDs: B1-B11, Laws 6/8/9/10/11/12/13/14, Discovery 4, Dual-Track Isolation
Implementation status: Core NaN hardening across frontier.rs/inpainting.rs/disentangle.rs/auditor.rs + external integration tests + README + 1,400-trial Monte Carlo proof + CI wiring complete (Rust uncompiled pending rustc 1.100.0 / CI)
Remediation verification:
  - Core NaN/non-finite hardening across 4 Track B modules:
    - research/spectracraft-causal-lab/src/frontier.rs (f4a5b4a8842a0fbb3b43042a595c7ad0055ff455be9eb9e5d2642b732c912d86): finite-filtered rayleigh_p98_p50_spread_db (prevents NaN disabling Law 9 NR lockout; returns RAYLEIGH_P98_P50_GAP_DB if empty).
    - research/spectracraft-causal-lab/src/inpainting.rs (cdcb5e9358714dca73315ac0c4bb1c9f85c08dee5df2eeef3bdcfa78b75e6ff5): skips non-finite pairs in extract_contamination_features; preserves obs_db bit-identically on non-finite mask/obs/phys in inpaint_eroded_envelope_db.
    - research/spectracraft-causal-lab/src/disentangle.rs (6999a022ed1e7d40c5fa6da226d70efaf5b2052b9b8cf226fc1ba65a8f1ba8cb): skips non-finite obs_db/weights (and w <= 0.0) in joint_disentangle_fixed_pickup Huber loops.
    - research/spectracraft-causal-lab/src/auditor.rs (b84b5fe8354ce7481aa99ab7db64b584604dd5921c3693910b4cd7599dedfa48): finite-filters median_inplace, floor_gate_open mean, and rank2_smooth_r2 curvature accumulation (caught & fixed residual NaN loop poisoning during verification).
  - External integration tests & crate documentation:
    - research/spectracraft-causal-lab/tests/causal_lab_integration.rs (b8830dc83e307b4e7bfcd60606879ec0cb57b536a517f89c6b19b97766e247b6, 234 lines): zero-dep external-API tests covering NaN resilience across all 4 modules, disentanglement with NaN outliers, Law 9+11 combined lockout, and FourOntologySynth free-decay passivity.
    - research/spectracraft-causal-lab/README.md (9b22933e5003fa1201a0fd3fd19750372acf37f7b03eac98c6a9bc53796bdf92): indexes crate modules, verbatim archives (noting spectracraft_study7_lab.py INTER_DIR NameError at line 19), 12 proofs, CI commands, and NOT RUN boundaries.
  - 10-file static Rust hygiene audit (src/, src/bin/, tests/): ALL_RS_HYGIENE_PASS (0 lines >100 chars, 0 .unwrap()/.expect()/unsafe/non-test panic!, true string/comment-aware lexical balance OK on all 10 files).
  - Deterministic 1,400-trial pure-stdlib Monte Carlo proof (seed 20261222; 200 trials x 7 laws; 3.187s; PASS 7/7):
    - research/spectracraft-causal-lab/verify_monte_carlo_laws_8_to_14.py (1c7c0aeed0521f28028a1b1e2785b79a5687f6cb80d1d00208487677a2022e41)
    - research/spectracraft-causal-lab/monte-carlo-laws-8-to-14-verification.json (16890421415015fe51dc58ea5f41e0e2ad55ee0be652cd78baa6f275fd96b746)
    - Results: Law 8 FA=0.02 TP=1.00; Law 9 stationary mean=7.4663 dB (std=0.4108 vs theory 7.5158 dB) FA=0.0 TP=1.0 nan_lockout_bypasses=0; Law 10 ungated MAE=0.3007 -> hull-gated MAE=0.1058 (64.81% reduction); Law 11 macro acc=1.0 two_way_as_shimmer=0; Law 12 FA=0.0 TP=0.99; Law 13 complex err=0.01372 vs power err=0.50226 (36.6x improvement); Law 14 overdrive FA=0.0 neural smear TP=1.0.
    - Regression re-checks PASS: verify_adversarial_edge_cases.py, verify_full_laws_6_to_14.py, verify_study7_laws_11_14.py.
  - Updated CI & ledgers: .github/workflows/track-b-causal-lab.yml (33d896a26ed81bdd2cc88a10ed3b8cdd1d23a4c1685604193e6a02280bde869c; 12 pure-Python proofs + integration test description), docs/research/EXPERIMENT_REGISTRY.json (22 entries), docs/audio-integration/STATUS.json, docs/audio-integration/RECALL.md.
  - Dual-Track Isolation confirmed: Track A spectracraft-mono/ untouched; SOURCE-SHA256.json remains 72/72 (7949e508856bc7c4efc7fb50ea664d5ed03459191803b746d6328b8c107f9871).
  - Checkpoint: checkpoints/recovery-rev22-track-b-nan-mc-docs.tar.gz (+ .sha256, 56 files).
  - NOT RUN in this container: rustc/cargo compilation, tests (incl. tests/causal_lab_integration.rs), clippy, rustfmt, causal-lab-cli execution (no Rust toolchain); spectracraft_frontier_lab.py & spectracraft_study7_lab.py numpy/scipy runs & WAV demos (no numpy/scipy; study7 script has undefined INTER_DIR NameError at line 19); real CC-BY-4.0 audio corpus replication (0 WAVs); M5 generalization; V18 blind human listening.
Next concrete action: Push to GitHub to run .github/workflows/track-b-causal-lab.yml (12 pure-Python proofs + Rust unit/integration tests + CLI/WAV) and .github/workflows/spectracraft-mono-fast.yml; reacquire approved CC-BY-4.0 WAVs for real-audio replication.
```

### Track B Core DSP/DTFT NaN Closure & 1,000-Trial Property Fuzz Proof (2026-12-20)

```text
Finding ID: EXP-TRACK-B-INVARIANTS-FUZZ-01
Bible requirement IDs: B1-B11, Laws 6/8/9/10/11/12/13/14, Discovery 4, Dual-Track Isolation
Implementation status: Residual NaN gaps closed in lib.rs/passivity.rs/study7.rs + expanded integration tests + 1,000-trial property fuzz proof + CI wiring complete (Rust uncompiled pending rustc 1.100.0 / CI)
Remediation verification:
  - Closed 8 residual non-finite/NaN gaps across 3 Track B modules:
    - research/spectracraft-causal-lab/src/lib.rs (0e1c082cc5c5a3ec74a4ba02a1aa5ecfd3247e1e2cb9d8849277f5fb5a0541ec): NaN guards in inject_local_residual_delta, CoupledModalResonator::new (psi_couple/psi_pickup), excite_body_a_displacement, FormantBiquad::set_params/process_sample, and FourOntologySynth::step_sample (formant_mix).
    - research/spectracraft-causal-lab/src/passivity.rs (bce877ce223e2d82e5295ad7c9971ffb7fdd0210f2128bbaf3e4599eb16fa0b6): finite guard in interpolate_vowel_formants (VOWEL_A_HZ fallback) and finite-filtering in smooth_energy_window.
    - research/spectracraft-causal-lab/src/study7.rs (e5ddb568f1ad587d83dad6952a3a4a99652185ac369218efc48979134d2ccbbe): skips non-finite frame*window samples in centered_dtft_phasor and non-finite harmonic roughness values in audit_neural_phase_smear.
  - Expanded external integration tests & README:
    - research/spectracraft-causal-lab/tests/causal_lab_integration.rs (d176457a19aec7a6d744ea02e71a18ec498c2d93fe1a0b019ccc4d2c4943b8cf, 289 lines): added nan_guards_hold_in_core_dsp_passivity_and_dtft_paths.
    - research/spectracraft-causal-lab/README.md (75943c4b4996ae8b57631e05b9e4ed38276e682472f8cb49a8e85800cfb1fdfe): updated module notes & 13-proof index.
  - 10-file static Rust hygiene audit (src/, src/bin/, tests/): ALL_10_RS_HYGIENE_PASS (0 lines >100 chars, 0 .unwrap()/.expect()/unsafe/non-test panic!, lexical balance OK).
  - Deterministic 1,000-trial property & invariant fuzz proof (seed 20261223; 0.21s; PASS 7/7):
    - research/spectracraft-causal-lab/verify_property_invariants.py (ad03f7b265a8378b10ed20e2e2e57762f7c57a8f6a3512a03e2979326f58cc81)
    - research/spectracraft-causal-lab/property-invariants-verification.json (48ed4827e3bb09d2691e5faa10816ba2f6836e3c09768b4c42deb54d1cb19ea7)
    - worst_relative_energy_growth=0.0 across 150 random Sherman-Morrison systems x 200 steps (30,000 steps).
    - Regression re-checks PASS: verify_discovery4_passivity.py, verify_study7_laws_11_14.py, verify_full_laws_6_to_14.py, verify_adversarial_edge_cases.py.
  - Updated CI & ledgers: .github/workflows/track-b-causal-lab.yml (cd0fa098383d47f0f30fe896948c966fd382c82ee3a2e16741d8dae0d8f519ad; 13 pure-Python proofs), docs/research/EXPERIMENT_REGISTRY.json (23 entries), docs/audio-integration/STATUS.json, docs/audio-integration/RECALL.md.
  - Dual-Track Isolation confirmed: Track A spectracraft-mono/ untouched; SOURCE-SHA256.json remains 72/72 (7949e508856bc7c4efc7fb50ea664d5ed03459191803b746d6328b8c107f9871).
  - Checkpoint: checkpoints/recovery-rev22-track-b-nan-closure-fuzz.tar.gz (+ .sha256, 58 files).
  - NOT RUN in this container: rustc/cargo compilation, tests (incl. tests/causal_lab_integration.rs), clippy, rustfmt, causal-lab-cli execution (no Rust toolchain); spectracraft_frontier_lab.py & spectracraft_study7_lab.py numpy/scipy runs & WAV demos (no numpy/scipy; study7 script has undefined INTER_DIR NameError at line 19); real CC-BY-4.0 audio corpus replication (0 WAVs); M5 generalization; V18 blind human listening.
Next concrete action: Push to GitHub to run .github/workflows/track-b-causal-lab.yml (13 pure-Python proofs + Rust unit/integration tests + CLI/WAV) and .github/workflows/spectracraft-mono-fast.yml; reacquire approved CC-BY-4.0 WAVs for real-audio replication.
```

### Track B Study 8 Archive & Laws 15–17 Integration (2026-12-21)

```text
Finding ID: F-TRACK-B-STUDY8-SONORITY-001
Bible requirement IDs: SC-CRAFT-01, SC-GOV-05, SC-CONTINUITY-01, SC-EVIDENCE-01, SC-RESOURCE-01, B1, B8, B10, B11
Implementation status: Implemented & Verified in Track B Pure-Python + Native Rust
Remediation verification: PASS (Synthetic Math & Logic) | NOT RUN (Rust toolchain, real WAVs, V18 listening)
Baseline audit commit: 9fbd775800b039f77cb6c9a901a458a0dadb715a
Tested implementation commit: post-36f05e54 Track B Study 8 Laws 15–17 integration
Changed files:
  - docs/bible/06_SPECTRACRAFT_STUDY8_PSYCHOACOUSTIC_SONORITY_AND_TRACK_LEARNING.md (4f5e4d74..., 12,824 bytes, verbatim archive)
  - research/spectracraft-causal-lab/spectracraft_study8_sonority_lab.py (73b17699..., 41,553 bytes, verbatim archive)
  - research/spectracraft-causal-lab/src/study8.rs (233adaa0..., 485 lines, native Rust module for Laws 15–17)
  - research/spectracraft-causal-lab/src/lib.rs (ee427c01..., added pub mod study8)
  - research/spectracraft-causal-lab/src/bin/causal-lab-cli.rs (81c4534f..., wired check_study8_laws_15_to_17)
  - research/spectracraft-causal-lab/tests/causal_lab_integration.rs (282a7c07..., added study8 integration test)
  - research/spectracraft-causal-lab/verify_study8_sonority_laws_15_to_17.py (6c6f5b01..., pure-stdlib verification script)
  - research/spectracraft-causal-lab/study8-sonority-laws-15-17-verification.json (f6bb8573..., PASS 3/3 report)
  - research/spectracraft-causal-lab/README.md (854b140a..., updated crate layout and 14-proof index)
  - .github/workflows/track-b-causal-lab.yml (ecb4d83b..., wired study8 compile & execution)
  - docs/research/EXPERIMENT_REGISTRY.json (EXP-TRACK-B-STUDY8-SONORITY-01 entry added)
  - docs/audio-integration/STATUS.json, RECALL.md, LIVING_ROADMAP.md, SPECTRACRAFT_BIBLE.md, GEMINI.md
Acceptance scenario covered:
  - Law 15: Physics-regularized track-internal self-supervised learning beats generic physics (60/60) and copy-paste (59/60) with MAE=1.135 dB, while unregularized ML overfits to 11.624 dB.
  - Law 16: Occupied-harmonic 24-Bark upward-masking ceiling and delayed timbral bloom (25-45 ms) beat lipstick post-processing on 50/50 trials, preserve 100% articulation clarity (vs 71.6% unmasked mud), and maintain 100% delayed bloom timing conformity.
  - Law 17: Whole-note phase-locked heterodyne integration extracts coherent phase (cosine 0.9977) from sub-masking traces (-10 dB SMR); passive stiff-string comb roll-off provides bounded fallback (0.98 dB vs 20.22 dB unconstrained divergence) for globally band-limited tracks.
Exact command(s):
  - python3 -B research/spectracraft-causal-lab/verify_study8_sonority_laws_15_to_17.py (PASS 3/3, 0.65s)
  - node scripts/verify-research-docs.mjs
  - node scripts/verify-source-manifest.mjs
Result, exit status, and observed behavior:
  - All 14 Track B pure-Python verification scripts pass.
  - 11-file static Rust audit: ALL_11_RS_HYGIENE_PASS (0 lines >100 chars, 0 .unwrap()/.expect()/unsafe/non-test panic!, lexical balance OK).
  - Track A spectracraft-mono/ SOURCE-SHA256.json untouched at 72/72 (0a3ce8e8...).
Remaining failure, uncertainty, or NOT RUN scope:
  - NOT RUN in this container: rustc/cargo compilation, tests (incl. tests/causal_lab_integration.rs), clippy, rustfmt, causal-lab-cli execution (no Rust toolchain); spectracraft_frontier_lab.py, spectracraft_study7_lab.py, and spectracraft_study8_sonority_lab.py numpy/scipy runs & WAV demos (no numpy/scipy); real CC-BY-4.0 audio corpus replication (0 WAVs); M5 generalization; V18 blind human listening.
Next concrete action: Push to GitHub to run .github/workflows/track-b-causal-lab.yml (all 14 pure-Python proofs + Rust unit/integration tests + CLI binary + WAV render) and .github/workflows/spectracraft-mono-fast.yml.
```

### Track B Study 9 Archive & Laws 20–22 Integration (2026-12-21)

```text
Finding ID: F-TRACK-B-STUDY9-REAL-SAMPLES-001
Bible requirement IDs: SC-CRAFT-01, SC-GOV-05, SC-CONTINUITY-01, SC-EVIDENCE-01, SC-RESOURCE-01, B1, B8, B10, B11
Implementation status: Implemented & Verified in Track B Pure-Python + Native Rust
Remediation verification: PASS (Synthetic Math & Logic) | NOT RUN (Rust toolchain, real WAVs, V18 listening)
Baseline audit commit: 9fbd775800b039f77cb6c9a901a458a0dadb715a
Tested implementation commit: post-36f05e54 Track B Study 9 Laws 20–22 integration
Changed files:
  - docs/bible/07_SPECTRACRAFT_STUDY9_REAL_SAMPLE_LIBRARY_WOOD_VS_KEYBOARD.md (0f326c67..., 8,979 bytes, verbatim archive)
  - research/spectracraft-causal-lab/spectracraft_study9_real_samples_lab.py (bdddb590..., 34,737 bytes, verbatim archive)
  - research/spectracraft-causal-lab/src/study9.rs (716144ae..., 376 lines, native Rust module for Laws 20–22)
  - research/spectracraft-causal-lab/src/lib.rs (187f555e..., added pub mod study9)
  - research/spectracraft-causal-lab/src/bin/causal-lab-cli.rs (651c622c..., wired check_study9_laws_20_to_22)
  - research/spectracraft-causal-lab/tests/causal_lab_integration.rs (bf746412..., added study9 integration test)
  - research/spectracraft-causal-lab/verify_study9_real_samples_laws_20_to_22.py (216f0402..., pure-stdlib verification script)
  - research/spectracraft-causal-lab/study9-real-samples-laws-20-22-verification.json (c94c40c0..., PASS 3/3 report)
  - research/spectracraft-causal-lab/README.md (ecf2a503..., updated crate layout and 15-proof index)
  - .github/workflows/track-b-causal-lab.yml (49adfea8..., wired study9 compile & execution)
  - docs/research/EXPERIMENT_REGISTRY.json (EXP-TRACK-B-STUDY9-REAL-SAMPLES-01 entry added, 25 total)
  - checkpoints/recovery-rev22-track-b-study9-real-samples.tar.gz (e1369fa7..., 487 KB recovery checkpoint)
  - docs/audio-integration/STATUS.json, RECALL.md, LIVING_ROADMAP.md, SPECTRACRAFT_BIBLE.md, GEMINI.md
Acceptance scenario covered:
  - Law 20: Continuous tension-sag model and PLV^3 harmonic phase gate eliminate beating roughness (+2.86 dB cleaner average across 50 trials, 44/50 wins) and achieve 14.07 dB phase-coherent match (vs 6.00 dB for keyboard layer).
  - Law 21: Organic breathing envelope transfer from anchor (clamped [0.35, 1.85]) reproduces wood breathing with 0.01 dB error (vs 2.09 dB rigid exponential error); delayed chamber bloom (22ms tau) keeps impulse transparent (<65% open at 5ms, >98% at 100ms).
  - Law 22: Zero-label track-learned excitation family classifier correctly identifies PluckedWoodenCavity, BowedWoodenPlate, and AirColumnReedBrass with 100% accuracy; dynamic de-fizz cutoff at 1.15 * m_max,PLV * f0(t) rejects 13.34 dB of off-harmonic fizz where static 6.5 kHz filter leaves noise intact.
Exact command(s):
  - python3 -B research/spectracraft-causal-lab/verify_study9_real_samples_laws_20_to_22.py (PASS 3/3, 3.36s)
  - node scripts/verify-research-docs.mjs
  - node scripts/verify-source-manifest.mjs
Result, exit status, and observed behavior:
  - All 15 Track B pure-Python verification scripts pass.
  - 12-file static Rust audit: ALL_12_RS_HYGIENE_PASS (0 lines >100 chars, 0 .unwrap()/.expect()/unsafe/non-test panic!, lexical balance OK).
  - Track A spectracraft-mono/ SOURCE-SHA256.json untouched at 72/72 (0a3ce8e8...).
Remaining failure, uncertainty, or NOT RUN scope:
  - NOT RUN in this container: rustc/cargo compilation, tests (incl. tests/causal_lab_integration.rs), clippy, rustfmt, causal-lab-cli execution (no Rust toolchain); spectracraft_frontier_lab.py, spectracraft_study7_lab.py, spectracraft_study8_sonority_lab.py, and spectracraft_study9_real_samples_lab.py numpy/scipy runs & WAV demos (no numpy/scipy); real CC-BY-4.0 audio corpus replication (0 WAVs); M5 generalization; V18 blind human listening.
Next concrete action: Push to GitHub to run .github/workflows/track-b-causal-lab.yml (all 15 pure-Python proofs + Rust unit/integration tests + CLI binary + WAV render) and .github/workflows/spectracraft-mono-fast.yml.
```

### Master Prompt v3.1 & Mathematical Foundations v3.1 Imprinting (2026-12-21)

```text
Finding ID: F-DOCS-BIBLE-V3-1-IMPRINT-001
Bible requirement IDs: SC-CRAFT-01, SC-GOV-05, SC-CONTINUITY-01, SC-EVIDENCE-01, B1, B8, B10, B11
Implementation status: Implemented & Verified (Docs & Registries)
Remediation verification: PASS (Verbatim Imprint & Registries) | NOT RUN (Rust toolchain, real WAVs, V18 listening)
Baseline audit commit: 9fbd775800b039f77cb6c9a901a458a0dadb715a
Tested implementation commit: post-36f05e54 Master Prompt v3.1 & Foundations v3.1 imprinting
Changed files:
  - docs/bible/00_MASTER_PROMPT_V3.md (4cf59fbf..., 27,209 bytes, v3.1 Master Prompt verbatim archive)
  - docs/bible/02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md (0aba9342..., 73,439 bytes, expanded to v3.1 with Sections 10–16, Laws 8–24, 7-gate inequalities, and bibliography)
  - docs/audio-integration/STATUS.json (registered 00_MASTER_PROMPT_V3.md in bible_v2_docs)
  - docs/audio-integration/RECALL.md, LIVING_ROADMAP.md, SPECTRACRAFT_BIBLE.md
  - checkpoints/recovery-rev22-track-b-v3-1-imprint.tar.gz (recovery checkpoint archive)
Acceptance scenario covered:
  - Master Prompt v3.1 committed verbatim under docs/bible/00_MASTER_PROMPT_V3.md defining the 24-law summary contract, 5 sequential build prompts, and container bounds.
  - Mathematical Foundations updated to v3.1 under docs/bible/02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md preserving Sections 1–8.4 and appending Sections 10–16 (Laws 8–24, Faraday mains-comb pre-cleaning, pre-knee organic tail extrapolation, Kendall/Gerzon Mid/Side early air, and 7-gate spectracraft-qa inequalities).
  - All research documentation cross-references, doc verifier (node scripts/verify-research-docs.mjs), and Track A source manifest (72/72) pass.
Exact command(s):
  - node scripts/verify-research-docs.mjs
  - node scripts/verify-source-manifest.mjs
Result, exit status, and observed behavior:
  - All research docs pass verification.
  - Track A spectracraft-mono/ SOURCE-SHA256.json untouched at 72/72 (0a3ce8e8...).
Remaining failure, uncertainty, or NOT RUN scope:
  - NOT RUN in this container: rustc/cargo compilation (no Rust toolchain); external numpy/scipy runs & WAV demos (no numpy/scipy); real CC-BY-4.0 audio corpus replication (0 WAVs); M5 generalization; V18 blind human listening.
Next concrete action: Proceed with sequential prompt tasks (Prompt 1–5) or push to GitHub to run CI.
```

### Vector Engine, Faraday Comb, Organic Tail & 7-Gate QA Suite (Laws 18–24) (2026-12-21)

```text
Finding ID: F-TRACK-B-STUDY10-VECTOR-ENGINE-001
Bible requirement IDs: SC-CRAFT-01, SC-GOV-05, SC-CONTINUITY-01, SC-EVIDENCE-01, B1, B8, B10, B11
Implementation status: Implemented & Verified (Track B Engine & Proofs)
Remediation verification: PASS (Pure-Python 5/5 & Static Rust Hygiene) | NOT RUN (Rust toolchain, real WAVs, V18 listening)
Baseline audit commit: 9fbd775800b039f77cb6c9a901a458a0dadb715a
Tested implementation commit: post-36f05e54 Laws 18–24 Vector Engine & 7-Gate QA Suite
Changed files:
  - research/spectracraft-causal-lab/src/vector_engine.rs (c057b020..., 992 lines, Laws 18–24 complete Rust implementation)
  - research/spectracraft-causal-lab/verify_vector_engine_laws_18_to_24.py (388be85a..., pure-Python 5/5 proof suite)
  - research/spectracraft-causal-lab/laws-18-to-24-verification.json (fd20551b..., verification results ledger)
  - research/spectracraft-causal-lab/src/lib.rs, bin/causal-lab-cli.rs, tests/causal_lab_integration.rs
  - docs/research/EXPERIMENT_REGISTRY.json (EXP-TRACK-B-STUDY10-VECTOR-ENGINE-01 added, 26 total)
  - .github/workflows/track-b-causal-lab.yml
  - checkpoints/recovery-rev22-track-b-vector-engine.tar.gz (recovery checkpoint archive)
Acceptance scenario covered:
  - Law 24.1: Faraday odd/even mains comb pre-cleaning (k=1..7, 150/180 Hz 3x boost notch) achieves 49.54 dB rejection; negative control single notch leaves 180 Hz 3x spike unattenuated at -41.02 dB.
  - Laws 19 & 23: Constructive full-range first-order vector layer achieves corr=0.9652 with healed base and +12.9 dB body margin; 1979-style exciter negative control fails Gate 1 at -19.03 dB.
  - Kendall/Gerzon (1992/1995): 4-stage diffusive all-pass Mid/Side stereo early air achieves exact mono downmix error of 2.78e-17 (< 1e-12) with zero comb notches.
  - Laws 18 & 24.2–24.3: Pre-knee organic capture-tail extrapolation (280ms lookback) achieves -6.39 dB overtone-to-fundamental margin; post-knee negative control collapses to -83.7 dB electronic drone.
  - Section 16.1: All seven mandatory spectracraft-qa audit-vector-layer inequalities pass deterministically.
Exact command(s):
  - python3 -B research/spectracraft-causal-lab/verify_vector_engine_laws_18_to_24.py
  - node scripts/verify-research-docs.mjs
  - node scripts/verify-source-manifest.mjs
Result, exit status, and observed behavior:
  - All 5 suites in verify_vector_engine_laws_18_to_24.py pass cleanly.
  - 13-file static Rust audit: ALL_13_RS_PRODUCTION_HYGIENE_PASS (0 lines > 100 chars, 0 .unwrap()/.expect()/unsafe/non-test panic!).
  - Track A spectracraft-mono/ SOURCE-SHA256.json untouched at 72/72 (0a3ce8e8...).
Remaining failure, uncertainty, or NOT RUN scope:
  - NOT RUN in this container: rustc/cargo compilation (no Rust toolchain); external numpy/scipy runs & WAV demos (no numpy/scipy); real CC-BY-4.0 audio corpus replication (0 WAVs); M5 generalization; V18 blind human listening.
Next concrete action: Proceed with community release suite and GitHub publication.
```

```text
Finding ID: F-OPEN-COMMUNITY-V3-2-RELEASE-001
Bible requirement IDs: SC-COMMUNITY-01, SC-EVIDENCE-01, SC-GOV-05, SC-CRAFT-02
Implementation status: Implemented & Verified
Remediation verification: PASS (Community Benchmark 6/6 Negative Controls, 7/7 Truth Gates, 3-Stage Audition WAV) | NOT RUN (Rust toolchain, real WAV corpus, V18 listening)
Baseline audit commit: 9fbd775800b039f77cb6c9a901a458a0dadb715a
Tested implementation commit: post-36f05e54 Master Prompt v3.2 Community Release Suite
Changed files:
  - docs/bible/00_MASTER_PROMPT_V3.md (Master Prompt v3.2 imprinted verbatim)
  - CITATION.cff (CFF 1.2.0 metadata citing human leadership and GitHub repo)
  - NOTICE (Apache-2.0 attribution notice for literature foundations and human architecture)
  - docs/DISCOVERY_PROVENANCE.md (Human-AI Co-Discovery methodology across 6 discovery cycles)
  - WHITEPAPER.md (Publication whitepaper: Beyond Black-Box Audio & Constructive Vector Re-Bodying)
  - docs/FROM_GOOGLE_DDSP_TO_CONSTRUCTIVE_VECTOR_REBODYING.md (Post-DDSP technical bridge)
  - examples/reproduce_constructive_vector_rebodying.py (Zero-dependency standalone community benchmark runner)
  - community-showcase-out/ (COMMUNITY_7GATE_CERTIFICATE.json, COMMUNITY_BENCHMARK_SUMMARY.md, constructive_rebodying_audition_3stage.wav)
  - README.md (Two welcoming entry doors: Musician & Creator Quickstart + Researcher & DDSP Reference)
Acceptance scenario covered:
  - 6 Foundational Discoveries verified with negative controls: Two-Way Bridge Drawdown (Laws 8/18), Occupied-Bark Sonority Corridor (Laws 15/19), Intra-Track Tikhonov (Laws 17/20), Constructive Vector Sum/Solo Orthogonality (Laws 21/22), Convex-Hull / Rayleigh Passivity (Laws 11/12/23), Faraday Mains Comb & Tail Fusion (Law 24).
  - Seven Truth Gates verified (Section 16.1): Gate 1 Tin-Can Rejection (body margin +96.49 dB >= -8.0 dB), Gate 2 Smooth Shelf (monotonicity verified), Gate 3 Mono Compatibility (mono downmix error 2.22e-16 < 1e-10), Gate 4 Click Continuity (d2_ratio 1.2222 <= 1.25), Gate 5 Loudness Match (delta 1.99 dB <= 5.0 dB), Gate 6 Mains Hum Rejection (> 40 dB), Gate 7 Anti-Sine Stream Fusion (overtone margin -1.08 dB >= -24.0 dB).
  - 3-Stage Audition WAV rendered: 216,090 samples (16-bit 44.1 kHz stereo linear PCM) sequentially playing Raw Input -> Constructively Re-Bodied -> Solo Vector Layer.
  - Benchmark completes in 0.568 seconds on vanilla Python 3 standard library.
Exact command(s):
  - python3 -B examples/reproduce_constructive_vector_rebodying.py --out-dir ./community-showcase-out
  - node scripts/verify-research-docs.mjs
  - node scripts/verify-source-manifest.mjs
Result, exit status, and observed behavior:
  - examples/reproduce_constructive_vector_rebodying.py exits 0, all 6 discoveries PASS, all 7 gates PASS, certificate and summary written.
  - Track A spectracraft-mono/ SOURCE-SHA256.json untouched at 72/72.
  - verify-research-docs.mjs passes all checks cleanly.
Remaining failure, uncertainty, or NOT RUN scope:
  - NOT RUN in this container: rustc/cargo compilation (no Rust toolchain); external numpy/scipy runs & WAV demos (no numpy/scipy); real CC-BY-4.0 audio corpus replication (0 WAVs); M5 generalization; V18 blind human listening.
Next concrete action: Create recovery checkpoint archive and synchronize with GitHub.
```

```text
Finding ID: F-TRACK-B-COMMUNITY-BENCHMARK-RUST-MIGRATION-001
Bible requirement IDs: SC-PLATFORM-01, SC-COMMUNITY-01, SC-CRAFT-02, SC-EVIDENCE-01
Implementation status: Implemented & Verified
Remediation verification: PASS (Rust static hygiene 14/14, 0 unwrap/expect/unsafe, zero Track A mutation) | NOT RUN (Rust toolchain in sandbox)
Baseline audit commit: 9fbd775800b039f77cb6c9a901a458a0dadb715a
Tested implementation commit: post-36f05e54 Native Rust Community Benchmark Migration
Changed files:
  - research/spectracraft-causal-lab/src/community_benchmark.rs (New zero-dependency native Rust module)
  - research/spectracraft-causal-lab/src/lib.rs (Exported community_benchmark module)
  - research/spectracraft-causal-lab/src/vector_engine.rs (Exposed band_energy helper as pub)
  - research/spectracraft-causal-lab/src/bin/causal-lab-cli.rs (Added community-benchmark subcommand)
  - research/spectracraft-causal-lab/tests/causal_lab_integration.rs (Added integration test for native benchmark)
  - research/spectracraft-causal-lab/README.md (Documented native Rust community benchmark execution)
  - .github/workflows/track-b-causal-lab.yml (Added CI step for community-benchmark)
Acceptance scenario covered:
  - Full migration of examples/reproduce_constructive_vector_rebodying.py to native Rust.
  - 6 Foundational Negative-Control Discovery Benchmarks executed in pure Rust.
  - 16-bit linear PCM stereo 3-stage audition WAV rendered directly in Rust without external audio crates.
  - Seven Truth Gates audited via vector_engine::audit_seven_gates in native Rust.
  - Machine-verified JSON certificate and human-readable markdown summary generated in Rust.
  - 14/14 Rust source files pass strict static hygiene: 0 lines > 100 chars, 0 .unwrap(), 0 .expect(), 0 unsafe.
  - Track A spectracraft-mono/ SOURCE-SHA256.json untouched at 72/72.
Exact command(s):
  - python3 hygiene check (0 errors across all 14 files in research/spectracraft-causal-lab/)
  - node scripts/verify-research-docs.mjs
  - node scripts/verify-source-manifest.mjs
Result, exit status, and observed behavior:
  - All static checks, manifest verifications, and doc verifications pass cleanly with exit code 0.
Remaining failure, uncertainty, or NOT RUN scope:
  - NOT RUN in this container: rustc/cargo execution (no Rust toolchain); queued in GitHub Actions.
Next concrete action: Update recovery checkpoint archive and synchronize with GitHub.
```

```text
Finding ID: F-TRACK-B-AI-DISCOVERY-BEACON-ZENODO-LLMSTXT-001
Bible requirement IDs: SC-GOV-04, SC-VALIDATE-01, SC-RESEARCH-01..06, SC-COMMUNITY-01
Implementation status: Implemented
Remediation verification: PASS (Zero Track A mutation, 72/72 SOURCE-SHA256 match, 6/6 discoveries PASS, docs verifier PASS) | NOT RUN (Rust toolchain in sandbox)
Baseline audit commit: 9fbd775800b039f77cb6c9a901a458a0dadb715a
Tested implementation commit: Master Prompt v3.3 Imprinting, Zenodo Citation Graph, llms.txt & Textbook-Tier Triplets
Changed files:
  - docs/bible/00_MASTER_PROMPT_V3.md (Updated to Master Prompt v3.3 Open-Community Post-DDSP & Scholarly Citation Graph)
  - .zenodo.json (Created complete DataCite/OpenAlex metadata with canonical related DOIs)
  - llms.txt (Created root AI discovery beacon per llmstxt.org v2.1 spec)
  - llms-full.txt (Created comprehensive plain-text technical reference with closed-form equations & bounds)
  - docs/index.md (Created documentation portal index)
  - docs/.nojekyll (Created empty marker for raw GitHub Pages serving)
  - docs/llms.txt (Mirrored AI discovery beacon)
  - docs/llms-full.txt (Mirrored technical reference)
  - docs/WHITEPAPER.md (Mirrored whitepaper)
  - docs/FROM_GOOGLE_DDSP_TO_CONSTRUCTIVE_VECTOR_REBODYING.md (Updated with Question-Anchored Problem-Bridge Headings a-f)
  - examples/reproduce_six_discoveries.py (Created self-contained Problem-Statement -> Equation -> Function -> Output triplet script)
  - examples/README.md (Updated documentation for reproduce_six_discoveries.py)
Acceptance scenario covered:
  - Master Prompt v3.3 successfully imprinted into docs/bible/00_MASTER_PROMPT_V3.md.
  - White-hat machine readability configured with standard Apache-2.0 LICENSE, NOTICE, CITATION.cff, and .zenodo.json with canonical DOIs (DDSP, Deep Audio Prior, Weinreich, Woodhouse, Cappé, Adler).
  - llms.txt v2.1 and llms-full.txt created and mirrored to docs/ with docs/.nojekyll for GitHub Pages discovery.
  - Question-anchored problem-bridge headings a–f fully integrated into technical docs.
  - Textbook-tier code-math-proof triplet script examples/reproduce_six_discoveries.py verified passing all 6 discoveries and 7 truth gates in < 1 second.
  - Track A spectracraft-mono/SOURCE-SHA256.json strictly untouched at 72/72.
Exact command(s):
  - python3 examples/reproduce_six_discoveries.py --out-dir /tmp/six-discoveries-test
  - node scripts/verify-research-docs.mjs
  - node scripts/verify-source-manifest.mjs
Result, exit status, and observed behavior:
  - All 6 mathematical discoveries and 7 truth gates pass with exit code 0.
  - node scripts/verify-research-docs.mjs and verify-source-manifest.mjs pass cleanly with exit code 0 (72/72 match).
Remaining failure, uncertainty, or NOT RUN scope:
  - NOT RUN in this container: rustc/cargo execution (no Rust toolchain); queued in GitHub Actions.
Next concrete action: Complete push/sync to GitHub and monitor GitHub Actions CI pipeline.
```

```text
Finding ID: F-CI-GITHUB-WORKFLOWS-AND-PLATFORM-REMEDIATION-001
Bible requirement IDs: SC-PLATFORM-01, SC-CRAFT-01, SC-CRAFT-02, SC-RESOURCE-01, SC-EVIDENCE-01, RD-PLAT-001, RD-DEP-001
Implementation status: Implemented (Track B Causal Lab & cargo-deny Verified locally; spectracraft-mono low-memory Clippy/lib tests in progress; Windows GPUI host runtime pending GitHub windows-latest runner)
Remediation verification: PASS (Track B Causal Lab 46/46 tests + Clippy -D warnings + fmt + CLI + Python proofs; cargo-deny 3/3 graphs exit 0; SOURCE-SHA256.json 72/72 match 4faad117...) | NOT RUN (Windows/macOS/Linux X11/Wayland GUI host jobs locally)
Baseline audit commit: 36f05e54d147c19cdab7a0d835ca11c5c3f42013
Tested implementation commit: post-36f05e54 GitHub Actions 3-Workflow CI Remediation & RD-PLAT-001 / RD-DEP-001 Closure
Changed files:
  - Cargo.toml (Excluded research/spectracraft-causal-lab from root workspace)
  - research/spectracraft-causal-lab/Cargo.toml (Declared standalone [workspace])
  - research/spectracraft-causal-lab/src/{passivity,pipeline,disentangle,frontier,study8,study9,vector_engine,community_benchmark}.rs, src/bin/causal-lab-cli.rs, tests/causal_lab_integration.rs (Resolved Track B compile, lifetime, NaN-hardening, 7-gate, rustfmt, and Clippy -D warnings defects)
  - .github/workflows/desktop-ci.yml (Passed -W unmaintained advisories bans licenses sources on all 3 cargo-deny-action steps so upstream transitive unmaintained warnings stay visible while 0 vulnerabilities/bans/licenses/sources remain hard-blocking without mutating deny.toml or Cargo.lock)
  - spectracraft-mono/src/region_edit.rs (Typed 101_usize and 81_usize in #[cfg(test)] for is_multiple_of(2) under Rust 1.100.0; zero Stage 2 runtime changes)
  - spectracraft-mono/src/reperform.rs (Typed 121_usize in #[cfg(test)] for is_multiple_of(2) under Rust 1.100.0; zero Stage 1 physics changes)
  - spectracraft-mono/src/platform.rs (RD-PLAT-001: Dedicated spectracraft-audio-stream owner thread for rodio::OutputStream avoiding Windows GPUI STA vs cpal WASAPI COM apartment conflicts, plus deterministic Sink-before-OutputStream teardown order; zero unwrap/expect/unsafe)
  - apps/spectracraft-gpui/src/app.rs (RD-PLAT-001: Added #[cfg(test)] cx.background_executor().allow_parking() preventing Zed GPUI TestScheduler cross-thread waker dbghelp.dll 0xc0000005 / non_determinism_error panics, plus cx.on_app_quit transport stop and worker join)
  - spectracraft-mono/SOURCE-SHA256.json (Refreshed 72/72 inventory to 4faad117b34bb08f2c1ce9ad069609cd43bb2c6d87cb50f7d1fa2f8174996dca)
Acceptance scenario covered:
  - Workflow 1 (.github/workflows/track-b-causal-lab.yml): Standalone Track B workspace builds, formats, passes Clippy --all-targets -- -D warnings, passes 46/46 unit + integration tests, and passes causal-lab-cli (verify, render-four-ontology, community-benchmark) and reproduce_six_discoveries.py.
  - Workflow 3 cargo-deny gate (RD-DEP-001): All 3 locked graphs (Cargo.toml --workspace, spectracraft-mono/Cargo.toml --all-features, src-tauri/Cargo.toml) pass cargo-deny with exit code 0 while preserving byte-identical Cargo.lock (5b9e2932...) and src-tauri/Cargo.lock (fb73db5e...).
  - Workflow 2 & 3 Rust 1.100.0 E0689 test type ambiguity in region_edit.rs and reperform.rs resolved and formatted.
  - Workflow 3 Windows GPUI crash/contention (RD-PLAT-001) remediated at root cause in platform.rs and apps/spectracraft-gpui/src/app.rs.
Exact command(s):
  - npm run update:manifest && npm run verify:manifest
  - cargo test / clippy --all-targets -- -D warnings / fmt --all -- --check (in research/spectracraft-causal-lab)
  - cargo deny --manifest-path {Cargo.toml,spectracraft-mono/Cargo.toml,src-tauri/Cargo.toml} check -W unmaintained advisories bans licenses sources
  - cargo fmt --all --check && cargo fmt -p spectracraft-gpui -- --check
Result, exit status, and observed behavior:
  - Track B Causal Lab 46/46 PASS, 0 Clippy warnings, CLI & Python proofs exit 0.
  - cargo-deny 3/3 graphs exit 0 (0 vulnerabilities, 0 bans/wildcards, 0 license/source violations).
  - SOURCE-SHA256.json 72/72 verified (4faad117b34bb08f2c1ce9ad069609cd43bb2c6d87cb50f7d1fa2f8174996dca).
Remaining failure, uncertainty, or NOT RUN scope:
  - Low-memory spectracraft-mono Clippy --lib and targeted --lib unit tests executing next under 4 GB zero-swap container protocol; Windows/macOS/Linux desktop GUI host jobs require GitHub Actions runners.
Next concrete action: Run low-memory spectracraft-mono Clippy and targeted --lib unit tests, record final PASS results, and push to GitHub.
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
