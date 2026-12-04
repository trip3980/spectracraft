# SpectraCraft Checkpoint 8 — Recovery, `A0`/`A1` Qualification & Engineer Workflow Completion Report

**Date**: December 4, 2026 (`record_revision: 14`)  
**Repository**: `https://github.com/trip3980/spectracraft`  
**Toolchain**: `rustc 1.100.0 (0ef1bc386 2026-11-09)` (`x86_64-unknown-linux-gnu` local + GitHub Actions multi-OS matrix)

---

## 1. Baseline & Commit Lineage (`SC-CRAFT-02` 10-Point GitHub Reconciliation)

| Milestone | Commit / Identity | Verification Outcome |
| :--- | :--- | :--- |
| Verified `Checkpoint7` baseline (`record_revision: 13`) | `e127d9c4fbcb3d609839d3cc615c92e01a694c83` | `spectracraft-mono` `177/177`, integration `64/64 + 1/1`, GPUI `14/14`, Tauri `10/10`; `121`-file inner evidence manifest `47ba62df13e0fd84c807f41a1b052c1712360dc7f788287fcd6d2033aab4662d` independently reproduced `121/121` byte-for-byte. |
| Broken initial `Checkpoint8` commit | `428295393c8dc7ca0a781448a718d39c66dd4c1d` | GitHub Actions Run `47226914333`: **`9/9` jobs failed** (`14` compile errors in `spectracraft-mono`, `5` Clippy `-D warnings` lints in `spectracraft-gpui`, stale `SOURCE-SHA256.json`, first-step abort in `cargo-deny`). |
| Published GitHub `main` repair commit | `5e4142b443ac96c341968dac20456bc62b135969` | GitHub Actions Run `47316889862`: **`6/10` jobs passed** (Linux core/CLI, Linux GPUI, Linux/macOS Tauri, Android/iOS cross-checks); `4` jobs failed (`SOURCE-SHA256` stale, macOS GPUI test `exit 101`, Windows GPUI test `exit 1`, `cargo-deny` upstream unmaintained advisories). |
| Verified post-`5e4142b` Checkpoint 8 workspace (`record_revision: 14`) | `5e4142b` + `docs/checkpoints/checkpoint8/post-5e4142b-fixes.patch` (`7d05e5be20a0ca679ccd1b717081c57d6b9838519c58b67f2f811688ea0553dd`) | Refreshed `spectracraft-mono/SOURCE-SHA256.json` (`046b207ccd2dd569698fc8e094464e2ca5db487df0317c910b9011906beae125`, `69/69`) and repaired macOS CoreAudio active-audition test assertion in `apps/spectracraft-gpui/src/app.rs:5403`; re-verified all 3 Rust crates + `22`-case `A0` & `A1` qualification. |

---

## 2. Preserved Lockfiles, Frozen Criteria & Changed Files

### Untouched Pins & Qualification Contracts
- `Cargo.lock`: `abca9566ce4d851bec2ffeda31a88ff0ce11815d1b92fd0d4329e211f0b036cc` (unchanged)
- `src-tauri/Cargo.lock`: `95da492dace7d38c75a1aa75e086471df8bf61386b75913f8006f0e89af88558` (unchanged)
- `spectracraft-mono/source-qualification/criteria.json`: `32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96` (frozen `v1.0.0`, untouched)
- `spectracraft-mono/source-qualification/manifest.json`: `3898076b169c4b0cfbffdd5d29291d5e45ad63ec396e1b171463aa00c4f4b2dd` (`v1.2.0`, `22` cases, untouched)
- `spectracraft-mono/source-qualification/coverage-matrix.json`: `d7cf379e9b2f6edfbff0734ecbbf41347d7e3e46b4fadfb401108f87f8341da6` (`138` catalog profiles, untouched)
- `spectracraft-mono/SOURCE-SHA256.json`: `046b207ccd2dd569698fc8e094464e2ca5db487df0317c910b9011906beae125` (`69/69` verified; file-digest consistency only)

### Rust, CI & Governance Files Modified Across Checkpoint 8 (`e127d9c4` -> `4282953` -> `5e4142b` -> `record_revision: 14`)
- **Core / CLI (`spectracraft-mono/`)**: `src/reperform.rs`, `src/voice_model.rs`, `src/source_qualification.rs`, `src/bin/spectracraft-qa.rs`, `src/app_session.rs`, `src/app_jobs.rs`, `src/settings_store.rs`, `src/visualization.rs`, `tests/audit_recovery_regressions.rs`, `SOURCE-SHA256.json`.
- **Native GPUI Desktop (`apps/spectracraft-gpui/`)**: `build.rs`, `src/app.rs` (including post-`5e4142b` macOS audition-stop fix), `src/audio_canvas.rs`, `src/bridge.rs`, `src/inspector.rs`, `src/transport.rs`.
- **CI & Governance**: `.github/workflows/desktop-ci.yml`, `GEMINI.md`, `SPECTRACRAFT_BIBLE.md`, `CRAFT_LIBS_MAINTENANCE.md`, `AUDIT_PROGRESS.md`, `docs/audio-integration/{RECALL.md,STATUS.json,VERIFICATION_MATRIX.md}`, `docs/checkpoints/checkpoint8/{UI_CAPABILITY_AUDIT.md,CHECKPOINT8_COMPLETION_REPORT.md,recovered-repaired-vs-4282953.patch,post-5e4142b-fixes.patch}`.

---

## 3. Compilation Errors, Clippy Lints & CI Bugs Repaired

1. **14 `spectracraft-mono` Errors in `4282953` (Repaired in `5e4142b`)**: Resolved mismatched `PitchInterpretationConfig` / `PitchPlacementMode` struct fields, `CandidateDryPreview` worker payload wiring in `app_jobs.rs` / `app_session.rs`, `SpectrogramTileKey` (`window_samples`, `hop_samples`, `floor_db_deci`) fields in `visualization.rs`, and `v2.1.0` `PitchCoverageMetrics` serialization in `source_qualification.rs` & `spectracraft-qa.rs`.
2. **5 `spectracraft-gpui` Strict Clippy Lints in `4282953` (Repaired in `5e4142b`)**: Resolved `too_many_arguments` and collapsible/unused lints across `apps/spectracraft-gpui/src/{app.rs,audio_canvas.rs,inspector.rs,transport.rs}` (`0` warnings under `--all-targets -- -D warnings`).
3. **CI `cargo-deny` Early-Exit Masking in `4282953` (Repaired in `5e4142b`)**: Split the three `cargo-deny` invocations (`root`, `spectracraft-mono --all-features`, `src-tauri`) into independent workflow steps in `.github/workflows/desktop-ci.yml` so all three graphs execute and report (`Job 144986119217`).
4. **Post-`5e4142b` Stale `SOURCE-SHA256.json` (`Job 144986119120` -> Repaired Locally)**: Regenerated `spectracraft-mono/SOURCE-SHA256.json` (`046b207c...`) and verified `69/69` match via both `node scripts/verify-source-manifest.mjs` and `spectracraft-qa verify-source`.
5. **Post-`5e4142b` macOS CoreAudio GPUI Test Failure (`Job 144986118674` `exit 101` -> Repaired Locally)**: In `apps/spectracraft-gpui/src/app.rs:5401-5412` (`gpui_priority6_explicit_targets_chord_editing_audition_and_cascading_menus`), `audition_selected_note_on` and `audition_selected_region` open virtual CoreAudio successfully on `macos-latest` (`is_playing() == true`), holding `cursor_secs` at `lo` while storing `0.42` in `saved_full_take_cursor_secs` until playback stops. Added `if app.transport.is_playing() { let _ = app.transport.stop(); }` before asserting `cursor_secs() == 0.42`, and re-verified `18/18` GPUI tests + Clippy + `rustfmt`.

---

## 4. ArtCraft-First Reuse Decisions (`SC-CRAFT-01`)

- **`storytold/craft-libs` (`e9331148a476be40bbef463848ad81d11f7d8913`)**:
  - **Reused**: `craft-atomic` (atomic WAV/project/preset/report writes), `craft-settings` (`SettingsStore` schema v2 with `WorkspacePrefs` & `ReconstructDefaults` + `PresetFolder` in `settings_store.rs` for `<settings_dir>/presets/reconstruct/`), `craft-midi`, `craft-pdf`, `craft-wordmodel`, and `craft-docx` (isolated behind `report_export.rs` & `settings_store.rs`).
  - **Inspected, Not Linked**: `craft-time`, `craft-tracked`, and `craft-geom` were inspected and deliberately not added to `Cargo.toml` so `Cargo.lock` (`abca9566...`) stays byte-identical; `craft-ui*`, `craft-window`, and `craft-timeline` UI crates remain excluded to preserve Zed GPUI (`apps/spectracraft-gpui`).
- **`storytold/craft-anything` (`43e0021289ee69ab641e5c24d32f6e13f21a1102`)**:
  - **Inspected, Excluded**: Inspected `crates/{ai,analysis,disasm,engine,engines,evidence,formats,js,mcp,platform,setup,testkit,ui-egui}` and `vendor/{egui-wgpu,wgpu-hal,winit}` — targets binary/format reverse-engineering + `egui` UI, so zero crates were imported into SpectraCraft.

---

## 5. Executed Verification Commands, Test Counts & CI Outcomes

### Local Linux `x86_64` (`rustc 1.100.0`, All Re-Verified After Last Edit)
- `cargo fmt --all -- --check` & `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` -> **`PASS` (`exit 0`)**
- `cargo clippy --locked -p spectracraft-mono --lib --bins --tests --features bench,plugin-ffi,loudness,docx -- -D warnings` -> **`PASS` (`exit 0`, `0` warnings)**
- `cargo test --locked -p spectracraft-mono --lib` -> **`PASS` (`182 passed; 0 failed`)**
- `cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host` -> **`PASS` (`7 passed; 0 failed`)** + UI-free `cargo tree` **`PASS`**
- `spectracraft-mono` **15/15** integration test targets -> **`PASS` (`64 passed; 0 failed; 1 ignored`)** + `native_audio_integration --features loudness` (**`7/7 PASS`**) + `solo_instrument_verification --no-default-features` (**`3/3 PASS`**) + `solo_instrument_verification -- --ignored` on real Monniaux WAV (**`1/1 PASS`**)
- **Fresh-Process Source-Free CLI Synthesis (`V04`)**: Extracted `cues.json` (`f4924fc0...`) + `dry_before_delete.wav` (`b305a44d...`) from real Medley-solos-DB flute WAV (`545c4006...`), deleted the copied input WAV (`test ! -e`), and ran fresh OS child process `spectracraft-qa render-dry-source` -> **`PASS` (`exit 0`, `original_audio_opened: false`, bit-identical `b305a44ddbc6880282a3ad5beca418e2e50939f92c86a912c0f633924a9c9273`, `131,072` samples)**
- `cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings` -> **`PASS` (`exit 0`, `0` warnings)**
- `cargo test --locked -p spectracraft-gpui` -> **`PASS` (`18 passed; 0 failed` post-macOS audition fix)**
- `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` & `cargo test --locked --manifest-path src-tauri/Cargo.toml` -> **`PASS` (`10 passed; 0 failed`, `0` warnings)**
- `node scripts/verify-source-manifest.mjs` & `spectracraft-qa verify-source` -> **`PASS` (`69/69` match)**

### GitHub Actions Run `47316889862` (`5e4142b`, 10 Jobs)
- **6 `PASS`**: `Rust Core Library, DAW Plugin Host, CLI & Verification Tests` (`144986119031`), `Sole Native GPUI Desktop (Linux x86_64)` (`144986118988`), `Tauri 2 Mobile-Only Shell (Linux)` (`144986119000`), `Tauri 2 Mobile-Only Shell (macOS Apple Silicon)` (`144986119023`), `Mobile Rust Core Cross-Check (Android aarch64)` (`144986119012`), `Mobile Rust Core Cross-Check (iOS aarch64)` (`144986119044`).
- **2 `FAIL` on `5e4142b` -> Fixed Locally**: `Source Integrity Manifest Check` (`144986119120`), `Sole Native GPUI Desktop (macOS Apple Silicon)` (`144986118674`, `cargo check` passed, `cargo test` failed `exit 101` before local CoreAudio stop fix).
- **2 `FAIL` Remaining**: `Sole Native GPUI Desktop (Windows x86_64)` (`144986119128`, `cargo check` passed, `cargo test` aborted `exit 1` despite `/STACK:8388608`), `cargo-deny` (`144986119217`, `exit 1` on `5/4/1` upstream `error[unmaintained]` advisories; `0` vulnerability advisories).

---

## 6. Per-Recording Acoustic & Voicing Coverage Results (`Checkpoint7` vs `Checkpoint8 A0` vs `Checkpoint8 A1`, Scorer `v2.1.0`)

All `11/11` synthetic engineering controls (`ctrl_*`) evaluated **`PASS`** separately in both `A0` and `A1`. All `11/11` real recordings evaluated `asset_provenance_status = PASS` and `technical_status = PASS` (`qualify-sources` overall CLI exit code `1` because `2` annotated GuitarSet polyphonic cases are `musical_status = FAIL` and `9` unannotated real recordings are `musical_status = NOT RUN`):

| Real Recording Case (`partition`) | Rev | `dry` SHA-256 | Ref Voiced | Rec Voiced | Joint / Correct | Missed / False | `cov50` (Total Ref) | `cond50` (Joint) | Med `\|c\|` | Env Corr | Res / False Exc |
| :--- | :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `real_monniaux_slow_solo` (`dev`) | `C7` / `A0` | `3c2c814474ed` | `3280/4026` | `3289` | `3111 / 2794` | `169 / 178` | `0.8518` | `0.8981` | `1.34c` | `0.8746` | `0.0670 / 0.1716` |
| | `A1` | `c60c9574a2f2` | `3280/4026` | `3298` | `3120 / 2687` | `160 / 178` | `0.8192` | `0.8612` | `8.01c` | `0.8915` | `0.0684 / 0.1702` |
| `real_guitarset_04_jazz1` (`dev`, 65 JAMS) | `C7` / `A0` | `b64d6c64e353` | `918/1435` | `975` | `858 / 757` | `60 / 117` | `0.8246` | `0.8823` | `10.49c` | `0.9434` | `0.0512 / 0.0930` |
| *(JAMS mono `0.8000/0.9231` A0, `0.7895/0.9231` A1; K=4 MP `0.7536/0.8000` A0 -> `0.7794/0.8154` A1; **`FAIL`**)* | `A1` | `5906551d20cf` | `918/1435` | `979` | `860 / 760` | `58 / 119` | `0.8279` | `0.8837` | `11.43c` | `0.9433` | `0.0512 / 0.0930` |
| `real_guitarset_00_bn1` (`val`, 71 JAMS) | `C7` / `A0` | `f12d3d9dc609` | `1854/2227` | `1863` | `1726 / 1305` | `128 / 137` | `0.7039` | `0.7561` | `12.47c` | `0.9367` | `0.0000 / 0.2361` |
| *(JAMS mono `0.6761/0.6761` A0 -> `0.6857/0.6761` A1; K=4 MP `0.5873/0.5211` A0 -> `0.6129/0.5352` A1; **`FAIL`**)* | `A1` | `ecf86a127b5c` | `1854/2227` | `1861` | `1724 / 1302` | `130 / 137` | `0.7023` | `0.7552` | `12.57c` | `0.9369` | `0.0000 / 0.2361` |
| `real_vocalset_male4_caro_straight` (`dev`) | `C7` | `085d5ef291f8` | `2710/3246` | `2498` | `2492 / 2476` | `218 / 6` | `0.9137` | `0.9936` | `1.35c` | `0.9920` | `0.0112 / 0.0000` |
| | `A0` | `b8137a58d551` | `2710/3246` | `2652` | `2624 / 2607` | `86 / 28` | **`0.9620`** | `0.9935` | `1.41c` | `0.9954` | `0.0410 / 0.0112` |
| | `A1` | `23179ae53fe6` | `2710/3246` | `2645` | `2621 / 2607` | `89 / 24` | **`0.9620`** | **`0.9947`** | `3.34c` | `0.9951` | `0.0373 / 0.0075` |
| `real_vocalset_male10_dona_vibrato` (`val`) | `C7` | `44671facf782` | `1269/1991` | `626` | `626 / 595` | `643 / 0` | `0.4689` | `0.9505` | `4.94c` | `0.9736` | `0.0000 / 0.0000` |
| | `A0` | `0c8e60799188` | `1269/1991` | `1198` | `1112 / 1077` | `157 / 86` | **`0.8487`** | **`0.9685`** | `7.43c` | `0.9846` | `0.0956 / 0.0235` |
| | `A1` | `deb1530239d5` | `1269/1991` | `1199` | `1123 / 1084` | `146 / 76` | **`0.8542`** | `0.9653` | `8.22c` | `0.9845` | `0.0873 / 0.0180` |
| `real_vocalset_female1_caro_vibrato` (`dev`) | `C7` | `91ad5102af6f` | `2719/3458` | `2065` | `2055 / 1981` | `664 / 10` | `0.7286` | `0.9640` | `11.42c` | `0.9894` | `0.0068 / 0.0068` |
| | `A0` | `45732225c495` | `2719/3458` | `2613` | `2591 / 2498` | `128 / 22` | **`0.9187`** | `0.9641` | `15.09c` | `0.9975` | `0.0244 / 0.0054` |
| | `A1` | `c5f3e29678ae` | `2719/3458` | `2615` | `2588 / 2495` | `131 / 27` | `0.9176` | `0.9641` | `16.46c` | `0.9975` | `0.0284 / 0.0081` |
| `real_vocalset_female9_dona_straight` (`val`) | `C7` | `1c5a715f0873` | `1411/1964` | `1327` | `1317 / 1264` | `94 / 10` | `0.8958` | `0.9598` | `3.27c` | `0.9840` | `0.0163 / 0.0018` |
| | `A0` | `c56c0b1b106e` | `1411/1964` | `1351` | `1348 / 1300` | `63 / 3` | **`0.9213`** | **`0.9644`** | **`2.64c`** | `0.9945` | `0.0036 / 0.0018` |
| | `A1` | `17e2c0be7b40` | `1411/1964` | `1354` | `1350 / 1282` | `61 / 4` | `0.9086` | `0.9496` | `5.04c` | `0.9947` | `0.0054 / 0.0018` |
| `real_medley_solos_violin_track190` (`dev`) | `C7` | `47f05e4b9312` | `121/292` | `20` | `20 / 13` | `101 / 0` | `0.1074` | `0.6500` | `2.60c` | `0.3151` | `0.0000 / 0.0000` |
| | `A0` | `2a81b2ebcb2b` | `121/292` | **`127`** | `116 / 20` | **`5 / 11`** | **`0.1653`** | `0.1724` | `1201.82c` | **`0.9800`** | `0.0058 / 0.0585` |
| | `A1` | `3962956d41c3` | `121/292` | **`121`** | `113 / 20` | `8 / 8` | **`0.1653`** | `0.1770` | `1200.07c` | **`0.9800`** | `0.0117 / 0.0351` |
| `real_pamies_vila_cello_human_player` (`val`) | `C7` / `A0` | `142fe51a2568` | `5471/6795` | `5057` | `4976 / 4882` | `495 / 81` | `0.8923` | `0.9811` | `0.66c` | `0.9371` | `0.0551 / 0.0060` |
| | `A1` | `0c941ec683f9` | `5471/6795` | `5057` | `4975 / 4881` | `496 / 82` | `0.8922` | `0.9811` | `2.50c` | `0.9372` | `0.0566 / 0.0053` |
| `real_medley_solos_flute_track161` (`dev`) | `C7` | `2fff70f29244` | `212/292` | `208` | `208 / 205` | `4 / 0` | `0.9670` | `0.9856` | `1.29c` | `0.9500` | `0.0000 / 0.0000` |
| | `A0` | `a8ce66e6c88d` | `212/292` | `204` | `204 / 202` | `8 / 0` | `0.9528` | **`0.9902`** | `1.28c` | **`0.9570`** | `0.0000 / 0.0000` |
| | `A1` | `69f6c7d24ac6` | `212/292` | `204` | `204 / 202` | `8 / 0` | `0.9528` | **`0.9902`** | `3.01c` | `0.9566` | `0.0000 / 0.0000` |
| `real_medley_solos_clarinet_track200` (`val`) | `C7` / `A0` | `72d029c86fd8` | `151/289` | `152` | `150 / 150` | `1 / 2` | `0.9934` | `1.0000` | `0.44c` | `0.9821` | `0.0072 / 0.0072` |
| | `A1` | `e76f0f16fcba` | `151/289` | `152` | `150 / 149` | `1 / 2` | `0.9868` | `0.9933` | `0.75c` | `0.9818` | `0.0072 / 0.0072` |

---

## 7. Violin `640 / 850 / 1277 Hz` Double-Stop & Scorer Diagnosis (`Priority 7`)

- **Why `Checkpoint7` reported `0.6500` while dropping `83.5%` of the phrase**: In `Checkpoint7`, `reconstructed_voiced_frames` collapsed to `20 / 121` (`missed_reference_voicing = 101`, `envelope_correlation = 0.3151`), so `conditional_pitch_accuracy = 13/20 = 0.6500` masked a `0.1074` (`13/121`) total pitch coverage failure.
- **What `Checkpoint8` changed & exposed**: `v2.1.0` separates `conditional_pitch_accuracy` (`correct / jointly_voiced`) from `correct_reference_pitch_coverage` (`correct / reference_voiced`, explicit `null` when denominator is zero). Checkpoint8's bowed sustain recovery restored `reconstructed_voiced_frames` to `127` (`jointly_voiced = 116/121`, `missed = 5`, `envelope_correlation = 0.9800`) and lifted true `correct_reference_pitch_coverage` by `+53.9%` relative (`0.1074 -> 0.1653`).
- **Acoustic cause of the remaining `+1201.82c` offset**: `violin_track190` contains a sustained bowed two-voice fourth/double-stop (`~640 Hz` + `~850 Hz` with strong `~1277 Hz` partial and `~212–424 Hz` Tartini/combination period). Monophonic `BowedHighPitched` tracks the `1277 Hz` upper harmonic while monophonic reference YIN tracks `~640 Hz` / `~424 Hz`, confirming that polyphonic bowed double-stop decomposition (and external human/ground-truth F0 annotation) is required rather than monophonic threshold tuning.

---

## 8. Automatic Pitch Placement (`A0` vs `A1`) & Separate Note Consistency

- **Immutable Evidence**: `cue_packet_sha256` is **100% identical** between `A0` (`--pitch-placement off`) and `A1` (`--pitch-placement on`) across all `22/22` cases; `A1` operates purely on derived rendering instructions.
- **Expressive Preservation**: Notes with `EvidenceStatus::Uncertain`, confidence `< 0.55`, or `macro_span_cents > 85.0c` (expressive bends, slides, portamento, wide vibrato) are skipped with explicit skip reasons; manual `NoteEditPatch` overrides take precedence in both `A0` and `A1`.
- **Strict Separation from `Note Consistency`**: `note_consistency_enabled` defaults to `false` and remained **`false`** across every `A0` and `A1` qualification run.

---

## 9. Engineer Workflow & UI Capability Statuses (`Items 1–13`)

Full per-surface audit and parameter reconciliation tables are recorded in [`UI_CAPABILITY_AUDIT.md`](UI_CAPABILITY_AUDIT.md):
- **Linux `x86_64` Headless Automated (`VERIFIED` — `18/18` GPUI tests, `182/182` core tests, `10/10` Tauri tests)**: Rich import inspection, Wave/Spec blend, cursor `t/frame/Hz/MIDI+cents/dBFS` readout (`> Nyquist` guarded), `Lin/Log/Mel` + FFT resolution (`1024/2048/4096`) + `Floor/Ceil dB`, dedicated `Render / Reconstruct Settings` with `PresetFolder`, transactional `Preview / Apply / Cancel`, `A0/A1` + bounded `PitchInterpretationConfig`, explicit `MIDI`/`Hz` targets & simultaneous chord patch, default-`OFF` `Note Consistency`, note/region audition cursor restoration, and 8-menu cascading command bar.
- **Partial / Unverified / Failing Surfaces**: Interactive GPU window (`DISPLAY`/`WAYLAND_DISPLAY`), native OS file dialogs (`rfd`), physical audio output (`rodio`/`cpal`), and packaged Android/iOS mobile devices remain **`NOT RUN`**; published `5e4142b` macOS GPUI test (`exit 101`) is fixed locally pending macOS CI re-run; Windows `x86_64` GPUI test runtime remains **`FAIL`** (`exit 1` in GitHub Actions Job `144986119128`); `5` multi-source ensemble profiles (`133..137`) remain **`UNSUPPORTED`**.

---

## 10. Standing Security & Robustness Audit (`SPECTRACRAFT_BIBLE.md` §09)

- **Critical (`1–5`) — `PASS`**: Zero secrets/API keys; 100% native Rust (`0` TS/React/Express/`egui` files); RIFF/WAVE + JSON schema + SHA-256 checks before state mutation; zero original-PCM leakage (`original_audio_opened: false` verified in fresh child-process CLI `render-dry-source` after deleting real flute WAV); owner-only temp/sandbox directories and sanitized `PresetFolder` filenames.
- **High (`6–11`) — `PASS` on Code/FFI/IPC/Sanitization, `FAIL` on `cargo-deny` Unmaintained**: `PitchInterpretationConfig::validated()` clamps NaN/Inf/out-of-range inputs; path traversal (`..`, NUL, control chars) and original-WAV overwrite protection enforced; C-ABI `catch_unwind` intact; Tauri CSP/ACL least-privilege; DAW XML/CSV/TSV sanitization intact; `cargo-deny` (`Job 144986119217`) confirmed `0` vulnerability advisories, `0` wildcards, `0` yanked, and `5/4/1` upstream `error[unmaintained]` advisories (`exit 1`).
- **Medium (`12–15`) — `PASS`**: Uncommitted `config.toml`/`.env` gitignored; minimal logging; bounded LRU caches (`64` tiles, `16` visuals, `16` measurements), bounded utility channel (`8`), and `512 MiB` `RevisionLedger` quota.

---

## 11. Remaining Limitations, `FAIL` & `NOT RUN` Gates

1. **`V14` Real-Recording Musical Qualification (`FAIL`)**: Annotated GuitarSet polyphonic recordings (`04_Jazz1` development, `00_BN1` validation) remain `musical_status = FAIL` under frozen `criteria.json` (`>= 0.95`); `9` unannotated real recordings remain `musical_status = NOT RUN`; `0` real recordings yet for brass, keyboards, or percussion.
2. **Windows `spectracraft-gpui` Runtime Test (`FAIL`)**: GitHub Actions Job `144986119128` compiled cleanly (`cargo check` `PASS`) but failed `cargo test` (`exit 1`) despite `/STACK:8388608` + `RUST_MIN_STACK=8388608`.
3. **macOS CI Re-Verification (`NOT RUN` on macOS Post-Fix)**: Local CoreAudio active-audition stop fix in `apps/spectracraft-gpui/src/app.rs` passed Linux `18/18` tests and awaits a macOS runner re-run.
4. **Full `cargo-deny` Unmaintained Policy (`FAIL`)**: `5` root / `4` `spectracraft-mono` / `1` `src-tauri` upstream `unmaintained` advisories (`0` vulnerability advisories) remain blocked upstream in `craft-libs` and `zed`.
5. **Physical Display, Dialog, Audio, Mobile Device & Human Listening Gates (`NOT RUN`)**: Interactive GPU window, native `rfd` dialogs, physical `cpal`/`rodio` playback, packaged Android/iOS device runs (`V16`/`V17`), and `V18` raw + gain-matched human listening review remain `NOT RUN`.

---

## 12. Recoverable Archive Locations & SHA-256 Digests

*(All archives exclude restricted third-party original WAV corpora and have been clean-extraction verified; copies are mirrored in `.aistudio/artifacts/brain/e0c13e9e-fe8d-4a5e-b19e-9d0c5b2f4a2c/`.)*

| Archive / Artifact Path | Inner Verification | Outer SHA-256 Digest |
| :--- | :--- | :--- |
| `checkpoints/checkpoint8a-recovered-repaired-source-incomplete-qualification.tar.gz` | Pre-qualification intermediate repaired source snapshot | `3006fc282a68eaf15931d0a3cfdba7009f14ece0cf37c3c088690c6d269c519b` |
| `checkpoints/checkpoint7-reconstructed-qualification-evidence-pack.tar.gz` (`51 MiB`) | **`121/121` inner files match historical `47ba62df...` byte-for-byte** (newly compressed outer `.tar.gz` wrapper; historical `5e124b10...` `.sha256` sidecar preserved untouched) | `7f6ddaa3ec85a46e5b429f080589d56f9974bdcf0719d87d0b7bacbd47abfb97` |
| `checkpoints/checkpoint8-qualification-evidence-pack.tar.gz` (`101 MiB`) | **`249/249` inner files verified** (`a0/` `121` files `eac54a2b...`, `a1/` `121` files `15e31d75...`, `comparisons/`, `source-identity/`, `0` original third-party WAVs; manifest `85a4126dde03d55cf123abe5b1a8246cc4d88da089aa7cf8d583aa363ca9fce3`) | `c01195c8304534f2dd329de12e7b280306c30f53ba3aaaf0a30bb34a19c630df` |
| `checkpoints/checkpoint8-verified-handoff.tar.gz` | Clean-extracted & verified (`69/69` `SOURCE-SHA256.json`, `0` `.wav` files, all crates, lockfiles, patches, and `record_revision: 14` docs); outer SHA-256 recorded in `checkpoints/checkpoint8-verified-handoff.tar.gz.sha256` | See `checkpoints/checkpoint8-verified-handoff.tar.gz.sha256` |
